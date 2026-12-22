//! The direct connection's client: this computer's certificate shown, the peer's pinned as the only one accepted
//! (so a name or an address that changes does not matter), and the pull of every origin a peer holds.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use rusqlite::params;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, Error, SignatureScheme};
use serde_json::Value;

use super::{identity, mdns, store};
use crate::journal::{self, Peer};
use crate::util::{body_capped, now_ms};
use crate::Ctx;

/// Accepts exactly one certificate: the paired computer's.
#[derive(Debug)]
struct Pinned {
    der: Vec<u8>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(&self, end_entity: &CertificateDer<'_>, _intermediates: &[CertificateDer<'_>], _server_name: &ServerName<'_>, _ocsp: &[u8], _now: UnixTime) -> Result<ServerCertVerified, Error> {
        if end_entity.as_ref() == self.der.as_slice() { Ok(ServerCertVerified::assertion()) } else { Err(Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure)) }
    }

    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.provider.signature_verification_algorithms.supported_schemes() }
}

/// `Pinned`, noting whether the server proved it holds that certificate's key (its handshake signature checked).
#[derive(Debug)]
struct Proven {
    pinned: Pinned,
    proven: std::sync::atomic::AtomicBool,
}

impl Proven {
    fn note(&self, cert: &CertificateDer<'_>, r: Result<HandshakeSignatureValid, Error>) -> Result<HandshakeSignatureValid, Error> {
        if r.is_ok() && cert.as_ref() == self.pinned.der.as_slice() { self.proven.store(true, std::sync::atomic::Ordering::SeqCst); }
        r
    }
}

impl ServerCertVerifier for Proven {
    fn verify_server_cert(&self, end_entity: &CertificateDer<'_>, intermediates: &[CertificateDer<'_>], server_name: &ServerName<'_>, ocsp: &[u8], now: UnixTime) -> Result<ServerCertVerified, Error> {
        self.pinned.verify_server_cert(end_entity, intermediates, server_name, ocsp, now)
    }

    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.note(cert, self.pinned.verify_tls12_signature(message, cert, dss))
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.note(cert, self.pinned.verify_tls13_signature(message, cert, dss))
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.pinned.supported_verify_schemes() }
}

/// Whether what listens on `addr` is this computer's own listener: it shows this computer's certificate and proves
/// it holds its key. The handshake goes only that far (this side shows no certificate, so the listener then refuses
/// it); anything else on the port, TLS or not, answers false.
pub fn is_own_listener(id: &identity::Identity, addr: std::net::SocketAddr) -> bool {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let v = Arc::new(Proven { pinned: Pinned { der: id.cert_der.clone(), provider: provider.clone() }, proven: false.into() });
    let probe = || -> Result<()> {
        let cfg = rustls::ClientConfig::builder_with_provider(provider.clone()).with_safe_default_protocol_versions()?
            .dangerous().with_custom_certificate_verifier(v.clone()).with_no_client_auth();
        let mut conn = rustls::ClientConnection::new(Arc::new(cfg), ServerName::try_from("localhost")?.to_owned())?;
        let mut sock = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
        sock.set_read_timeout(Some(Duration::from_secs(2)))?;
        sock.set_write_timeout(Some(Duration::from_secs(2)))?;
        conn.complete_io(&mut sock)?;
        Ok(())
    };
    let _ = probe();
    v.proven.load(std::sync::atomic::Ordering::SeqCst)
}

pub struct Client {
    http: reqwest::blocking::Client,
    base: String,
}

impl Client {
    /// A client for one peer: our identity, its certificate pinned.
    pub fn connect(id: &identity::Identity, peer_cert_pem: &str, host: &str, port: u16) -> Result<Client> {
        let der = identity::pem_to_der(peer_cert_pem)?;
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let cfg = rustls::ClientConfig::builder_with_provider(provider.clone()).with_safe_default_protocol_versions()?
            .dangerous().with_custom_certificate_verifier(Arc::new(Pinned { der, provider }))
            .with_client_auth_cert(vec![CertificateDer::from(id.cert_der.clone())], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(id.key_der.clone())))?;
        let http = reqwest::blocking::Client::builder().no_proxy().use_preconfigured_tls(cfg).connect_timeout(Duration::from_secs(3)).timeout(Duration::from_secs(60)).build()?;
        let host = if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host.to_string() };
        Ok(Client { http, base: format!("https://{host}:{port}") })
    }

    /// A JSON answer; `None` when the peer has nothing under that path.
    pub fn json(&self, path: &str) -> Result<Option<Value>> {
        let r = self.http.get(format!("{}{path}", self.base)).send()?;
        if r.status() == reqwest::StatusCode::NOT_FOUND { return Ok(None); }
        if !r.status().is_success() { bail!("{path} answered {}", r.status()); }
        Ok(Some(serde_json::from_slice(&body_capped(r, journal::MAX_JSON_BYTES, path)?)?))
    }

    /// A JSON body posted, its JSON answer; a refusal is an error with the peer's words.
    pub fn post_json(&self, path: &str, body: &Value) -> Result<Value> {
        let r = self.http.post(format!("{}{path}", self.base)).json(body).send()?;
        if !r.status().is_success() {
            let status = r.status();
            bail!("{status}: {}", crate::util::truncate(r.text().unwrap_or_default().trim(), 300));
        }
        Ok(serde_json::from_slice(&body_capped(r, journal::MAX_JSON_BYTES, path)?)?)
    }

    /// The receipts of the messages `ids` in one request (`mail::exchange`); `None` from a computer of a version
    /// before it (1.23.1 and earlier), which knows that path only as one message's receipt and refuses the POST.
    pub fn mail_receipts(&self, ids: &[&str]) -> Result<Option<Value>> {
        let path = "/v1/mail/receipts";
        let r = self.http.post(format!("{}{path}", self.base)).json(&serde_json::json!({"ids": ids})).send()?;
        if matches!(r.status(), reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::METHOD_NOT_ALLOWED) { return Ok(None); }
        if !r.status().is_success() { bail!("{path} answered {}", r.status()); }
        Ok(Some(serde_json::from_slice(&body_capped(r, journal::MAX_JSON_BYTES, path)?)?))
    }

    /// An answer's bytes, when they are no more than `max`.
    pub fn bytes(&self, path: &str, max: u64) -> Result<Vec<u8>> {
        let r = self.http.get(format!("{}{path}", self.base)).send()?;
        if !r.status().is_success() { bail!("{path} answered {}", r.status()); }
        body_capped(r, max, path)
    }

    /// `bytes`, unless they are still the ones whose sha256 is `have` (None then). A peer from before this was asked
    /// for sends them all, as it did.
    pub fn bytes_unless(&self, path: &str, have: &str, max: u64) -> Result<Option<Vec<u8>>> {
        let r = self.http.get(format!("{}{path}?have={have}", self.base)).send()?;
        if r.status() == reqwest::StatusCode::NOT_MODIFIED { return Ok(None); }
        if !r.status().is_success() { bail!("{path} answered {}", r.status()); }
        body_capped(r, max, path).map(Some)
    }
}

/// `host` or `host:port` (an IPv6 literal in brackets) as the owner or the pairing gave it; without a port, the
/// one learned at pairing.
pub fn address_of(p: &Peer) -> Option<(String, u16)> {
    let a = p.address.trim();
    if a.is_empty() { return None; }
    let split = match a.rsplit_once(':') {
        Some((h, port)) if (!h.contains(':') || h.ends_with(']')) => port.parse::<u16>().ok().map(|port| (h.trim_matches(['[', ']']).to_string(), port)),
        _ => None,
    };
    split.or_else(|| (p.port > 0).then(|| (a.trim_matches(['[', ']']).to_string(), p.port)))
}

/// Where a paired computer may answer, in the order tried: mDNS, then the address
/// the owner or the pairing gave; each as `(host, port, path)`. The one it last answered at comes first: each that
/// does not answer costs the connect timeout, in every tick.
pub(super) fn candidates(p: &Peer) -> Vec<(String, u16, &'static str)> {
    let mut v: Vec<(String, u16, &'static str)> = vec![];
    if let Some((ip, port)) = mdns::lookup(&p.id) { v.push((ip.to_string(), port, "mdns")); }
    if let Some((h, port)) = address_of(p) { v.push((h, port, "address")); }
    v.sort_by_key(|(h, port, _)| format!("{h}:{port}") != p.last_good);
    v
}

/// A paired computer greeted at the first place that answers: the client, its `hello` and how it was reached.
fn reach(ctx: &Ctx, id: &identity::Identity, p: &Peer) -> Option<(Client, Value, &'static str)> {
    let mut why = String::new();
    for (host, port, path) in candidates(p) {
        match Client::connect(id, &p.cert_pem, &host, port).and_then(|c| c.json("/v1/hello")?.context("no answer").map(|h| (c, h))) {
            Ok((c, h)) => {
                let at = format!("{host}:{port}");
                if at != p.last_good { let _ = ctx.db.with(|db| { db.execute("update peers set last_good=?1 where device_id=?2", params![at, p.id])?; Ok(()) }); }
                return Some((c, h, path));
            }
            Err(e) => { why = format!("{host}:{port}: {e:#}"); crate::log::info(&format!("computers: {} at {host}:{port} did not answer: {e:#}", p.name)); }
        }
    }
    // kept on the peer, so the card (and a failing test) can say why
    if !why.is_empty() { let _ = ctx.db.with(|db| { db.execute("update peers set last_error=?1 where device_id=?2", params![why.chars().take(300).collect::<String>(), p.id])?; Ok(()) }); }
    None
}

/// Another computer's transcript from any paired computer that answers and holds it (the origin itself, or one
/// that fetched it): the compressed bytes when their sha256 is the journal entry's. Without an entry (`sha`
/// None) only the origin is asked, for its current copy.
pub fn transcript_from_peers(ctx: &Ctx, origin: &str, harness: &str, profile: &str, session: &str, sha: Option<&str>) -> Option<Vec<u8>> {
    if !super::direct(ctx) { return None; }
    let id = identity::load(ctx).ok()?;
    let peers = journal::peers(ctx).ok()?;
    // the origin first, then the rest
    let mut order: Vec<&Peer> = peers.iter().filter(|p| !p.cert_pem.is_empty()).collect();
    order.sort_by_key(|p| p.id != origin);
    for p in order.into_iter().filter(|p| sha.is_some() || p.id == origin) {
        let Some((c, _, _)) = reach(ctx, &id, p) else { continue };
        match c.bytes(&format!("/v1/transcript/{origin}/{harness}/{profile}/{session}"), crate::transcripts::MAX_FETCH_BYTES) {
            Ok(b) if sha.is_none_or(|s| crate::util::sha256_hex(&b) == s) => { crate::log::info(&format!("transcripts: {harness}/{profile}/{session} came from {}", p.name)); return Some(b); }
            Ok(_) => crate::log::info(&format!("transcripts: {} holds another version of {harness}/{profile}/{session}", p.name)),
            Err(_) => {}
        }
    }
    None
}

/// The transcript of a session as the paired computer it ran on has it now (compressed); None when it still is the one
/// whose sha256 is `have`. An open session's page asks every few seconds.
pub fn transcript_now(ctx: &Ctx, origin: &str, harness: &str, profile: &str, session: &str, have: &str) -> Result<Option<Vec<u8>>> {
    reach_device(ctx, origin)?.bytes_unless(&format!("/v1/transcript/{origin}/{harness}/{profile}/{session}"), have, crate::transcripts::MAX_FETCH_BYTES)
}

/// A paired computer, greeted.
fn reach_device(ctx: &Ctx, device: &str) -> Result<Client> {
    if !super::direct(ctx) { bail!("this computer does not use the direct connection"); }
    let id = identity::load(ctx)?;
    let p = journal::peers(ctx)?.into_iter().find(|p| p.id == device && !p.cert_pem.is_empty()).context("that computer is not paired over the direct connection")?;
    reach(ctx, &id, &p).map(|(c, _, _)| c).with_context(|| format!("{} does not answer", p.name))
}

/// A message offered to a paired computer at once, on a connection of its own (`mail::push`): its receipt.
pub fn send_mail(ctx: &Ctx, device: &str, env: &Value) -> Result<Value> { reach_device(ctx, device)?.post_json("/v1/mail", env) }

/// A connected paired computer (`id`) as a source: what it holds of any origin, and its own presence.
struct Via<'a> {
    c: &'a Client,
    id: &'a str,
}

impl journal::Source for Via<'_> {
    fn manifest(&self, origin: &str, incarnation: &str, since: i64) -> Result<Option<Value>> { self.c.json(&format!("/v1/chunks/{origin}?since={since}&incarnation={incarnation}")) }

    fn read(&self, origin: &str, file: &str) -> Result<Vec<u8>> { self.c.bytes(&format!("/v1/chunk/{origin}/{file}"), journal::MAX_CHUNK_READ) }

    fn presence(&self) -> Result<Vec<(String, Value)>> { Ok(self.c.json("/v1/presence")?.map(|v| (self.id.to_string(), v)).into_iter().collect()) }

    fn live(&self) -> bool { true }

    fn refills(&self, origin: &str) -> Option<&'static str> { (origin == self.id).then_some("itself") }
}

/// Every paired computer, now: found by mDNS or its address, greeted, its journal and presence taken and the
/// messages between the two settled, then whatever it holds of computers this one cannot reach (relay). Nothing here
/// fails the caller: each is logged.
pub fn pull_all(ctx: &Ctx) {
    if !super::direct(ctx) { return; }
    let id = match identity::load(ctx) { Ok(i) => i, Err(e) => { crate::log::warn(&format!("computers: no identity: {e:#}")); return } };
    let peers = journal::peers(ctx).unwrap_or_default();
    let me = ctx.settings.device_id.as_str();
    let mut via: Vec<(&Peer, Client, Value)> = vec![];
    for p in peers.iter().filter(|p| !p.cert_pem.is_empty()) {
        let Some((c, h, path)) = reach(ctx, &id, p) else { continue };
        let _ = ctx.db.with(|db| {
            db.execute("update peers set connected=?1, last_seen=?1, path=?2, relayed_by='', last_error='', name=coalesce(?3, name), incarnation=coalesce(?4, incarnation), last_seq=max(coalesce(last_seq, 0), coalesce(?5, 0)), app_version=coalesce(?6, app_version) where device_id=?7",
                params![now_ms(), path, h["name"].as_str(), h["incarnation"].as_str(), h["last_seq"].as_i64(), h["app_version"].as_str(), p.id])?;
            Ok(())
        });
        via.push((p, c, h));
    }
    for (p, c, _) in &via {
        let src = Via { c, id: &p.id };
        if let Err(e) = journal::pull_noted(ctx, &src, &p.id) { crate::log::warn(&format!("computers: pulling {}: {e:#}", p.name)); }
        if let Err(e) = journal::take_presence(ctx, &src) { crate::log::info(&format!("computers: presence of {}: {e:#}", p.name)); }
        // its key vault: a computer with key sync off, or of a version before it, has none to give
        if ctx.settings.sync_keys {
            if let Ok(b) = c.bytes("/v1/vault", crate::sync::vault::MAX_BYTES) {
                if let Err(e) = crate::sync::vault::take(ctx, &p.id, &b) { crate::log::warn(&format!("key sync: {}: {e:#}", p.name)); }
            }
        }
        // the accounts it shares: a computer of a version before account sync has none to give
        if let Ok(b) = c.bytes("/v1/accounts", crate::sync::accounts::MAX_BYTES) {
            if let Err(e) = crate::sync::accounts::take(ctx, &p.id, &b) { crate::log::warn(&format!("accounts: {}: {e:#}", p.name)); }
        }
        // the messages open for it, on this connection: a connection for each, every ten seconds, was the cost before
        crate::mail::exchange(ctx, &p.id, c);
    }
    let connected: HashSet<&str> = via.iter().map(|v| v.0.id.as_str()).collect();
    let mut known: BTreeSet<String> = peers.iter().map(|p| p.id.clone()).collect();
    for (_, _, h) in &via { known.extend(h["origins"].as_array().into_iter().flatten().filter_map(|o| o.as_str().filter(|o| store::safe_origin(o)).map(String::from))); }
    for origin in known.iter().filter(|o| o.as_str() != me && !connected.contains(o.as_str())) {
        for (p, c, _) in &via {
            match journal::pull_noted(ctx, &Via { c, id: &p.id }, origin) {
                Ok(true) => {
                    let _ = ctx.db.with(|db| { db.execute("update peers set path='relay', relayed_by=?1 where device_id=?2", params![p.id, origin])?; Ok(()) });
                    break;
                }
                Ok(false) => {}
                Err(e) => crate::log::info(&format!("computers: {origin} through {}: {e:#}", p.name)),
            }
        }
    }
}
