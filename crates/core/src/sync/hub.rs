//! The "hub" transport: a small service the owner hosts (`crates/hub`, behind Caddy) that every computer pushes
//! its journal chunks to and pulls the others' from, with presence fan-out
//! and the transcripts. The hub never sees a key: chunks, presence and transcripts go up encrypted
//! with the **ring key**, a 32-byte secret shared by the owner's computers (carried in the pairing payload, or
//! typed as the recovery key). Only the signed device records are plaintext, by design.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce};
use rusqlite::params;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::sync::folder;
use crate::sync::peer::store;
use crate::util::{body_capped, now_ms};
use crate::{journal, secrets, Ctx};

// ---------- the ring key ----------

/// The recovery key is 20 random bytes: 32 base32 characters, shown as 8 groups of 4. The ring key is its SHA-256.
const SEED_BYTES: usize = 20;

/// The credentials carry the device id so two data folders on one computer (tests, `HRM_HOME`) stay apart.
pub(crate) fn ring_target(device_id: &str) -> String { format!("{}:ring-key:{device_id}", secrets::prefix()) }
/// Where a version before tokens were kept per hub kept this computer's one hub token.
pub(crate) fn token_target(device_id: &str) -> String { format!("{}:hub-token:{device_id}", secrets::prefix()) }

/// The token hub `hub` gave this computer, kept under that hub's own address: one write holds the token and the hub
/// it belongs to, so a context for one hub never reads another's.
pub(crate) fn token_target_for(device_id: &str, hub: &str) -> String { format!("{}:hub-token:{device_id}:{}", secrets::prefix(), &crate::util::sha256_hex(hub.as_bytes())[..16]) }

/// A file name no version kept a token in: the per-hub tokens have no file to move from.
const NO_FILE: &str = "hub.token.per-hub";

/// `file`: where a version before the credential store on macOS and Linux kept this secret, in the data folder.
fn read_secret(ctx: &Ctx, target: &str, file: &str) -> Option<String> {
    secrets::read_moving(target, &ctx.data.join(file)).ok().flatten().map(|b| String::from_utf8_lossy(&b).trim().to_string()).filter(|s| !s.is_empty())
}

/// The store takes the new value, and the file an earlier version kept the one before it in goes.
fn write_secret(ctx: &Ctx, target: &str, file: &str, value: &str) -> Result<()> {
    secrets::write(target, "hrm", value.as_bytes())?;
    let _ = std::fs::remove_file(ctx.data.join(file));
    Ok(())
}

/// The seed as stored: 32 base32 characters, or None when this computer has no ring key.
fn ring_seed(ctx: &Ctx) -> Option<String> {
    read_secret(ctx, &ring_target(&ctx.settings.device_id), "ring.key").filter(|s| s.len() == 32)
}

pub fn has_ring(ctx: &Ctx) -> bool { ring_seed(ctx).is_some() }

/// The recovery form: "ABCD EFGH IJKL MNOP QRST UVWX YZ23 4567".
pub fn ring_display(seed: &str) -> String { seed.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ") }

/// The recovery key to show the owner, once, or when asked again behind a confirm; marks it shown.
pub fn ring_show(ctx: &Ctx) -> Result<String> {
    let seed = ring_seed(ctx).context("no ring key on this computer yet: join a hub, pair with a computer that has one, or enter the recovery key")?;
    ctx.db.kv_set("ring:shown", "1")?;
    Ok(ring_display(&seed))
}

/// The 32-byte key the hub's blobs are sealed with.
pub fn ring_key(ctx: &Ctx) -> Result<[u8; 32]> {
    seed_key(&ring_seed(ctx).context("no ring key on this computer: enter the recovery key on the Computers page")?)
}

/// The 32-byte key a seed stands for: the SHA-256 of its 20 bytes. The vault key (`sync::vault`) is made the same way.
pub(crate) fn seed_key(seed: &str) -> Result<[u8; 32]> {
    let raw = data_encoding::BASE32_NOPAD.decode(seed.as_bytes()).context("the key kept here is not valid")?;
    Ok(Sha256::digest(&raw).into())
}

/// A new seed: 20 random bytes as 32 base32 characters.
pub(crate) fn new_seed() -> Result<String> {
    let mut s = [0u8; SEED_BYTES];
    getrandom::fill(&mut s).map_err(|e| anyhow!("random bytes: {e}"))?;
    Ok(data_encoding::BASE32_NOPAD.encode(&s))
}

/// A recovery key as typed: spaces, dashes and case do not matter.
pub(crate) fn parse_seed(key: &str) -> Result<String> {
    let seed: String = key.to_ascii_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| match c { '0' => 'O', '1' => 'I', '8' => 'B', c => c }).collect();
    if seed.len() != 32 || data_encoding::BASE32_NOPAD.decode(seed.as_bytes()).is_err() { bail!("the recovery key is 8 groups of 4 letters and digits (A to Z, 2 to 7)"); }
    Ok(seed)
}

/// The ring keys this computer had before the one it has now, newest first: a new one never makes the archive copies
/// sealed under an earlier one unreadable.
fn old_target(device_id: &str) -> String { format!("{}:ring-old:{device_id}", secrets::prefix()) }

/// Every ring seed this computer holds, the one in use first.
pub(super) fn ring_seeds(ctx: &Ctx) -> Vec<String> {
    let old = read_secret(ctx, &old_target(&ctx.settings.device_id), NO_FILE).unwrap_or_default();
    ring_seed(ctx).into_iter().chain(old.lines().map(String::from)).collect()
}

/// The keys of `ring_seeds`.
pub(crate) fn ring_keys(ctx: &Ctx) -> Vec<[u8; 32]> { ring_seeds(ctx).iter().filter_map(|s| seed_key(s).ok()).collect() }

/// `seeds[0]` is the ring key from now on; the others, and those this computer had, stay for what they sealed.
pub(super) fn ring_take(ctx: &Ctx, seeds: &[String]) -> Result<()> {
    let seeds = seeds.iter().map(|s| parse_seed(s)).collect::<Result<Vec<_>>>()?;
    let Some(new) = seeds.first() else { bail!("no recovery key was given") };
    let mut old: Vec<String> = vec![];
    for s in seeds.iter().cloned().chain(ring_seeds(ctx)) { if s != *new && !old.contains(&s) { old.push(s); } }
    // the old ones first: stopped half way, none is lost
    if !old.is_empty() { write_secret(ctx, &old_target(&ctx.settings.device_id), NO_FILE, &old.join("\n"))?; }
    write_secret(ctx, &ring_target(&ctx.settings.device_id), "ring.key", new)?;
    ctx.db.kv_set("ring:shown", "1")
}

fn store_seed(ctx: &Ctx, seed: &str) -> Result<()> { ring_take(ctx, &[seed.to_string()]) }

/// A new ring key, on the first computer that turns the hub on. Returns the recovery form.
pub fn ring_make(ctx: &Ctx) -> Result<String> {
    let seed = new_seed()?;
    store_seed(ctx, &seed)?;
    ctx.db.kv_set("ring:shown", "0")?;
    crate::log::info("hub: a ring key was made on this computer");
    Ok(ring_display(&seed))
}

/// A ring key where there was never one; its recovery form when it was made now. One that was here and does not read
/// (a locked keychain) is never replaced: what it sealed would open no more.
pub fn ring_first(ctx: &Ctx) -> Result<Option<String>> {
    if has_ring(ctx) { return Ok(None); }
    if ctx.db.kv_get("ring:shown")?.is_some() { bail!("this computer's recovery key cannot be read just now: unlock its credential store and restart Harness Manager, or enter the recovery key (hrm ring enter)"); }
    ring_make(ctx).map(Some)
}

/// The recovery key as typed: spaces, dashes and case do not matter.
pub fn ring_enter(ctx: &Ctx, key: &str) -> Result<()> {
    let seed = parse_seed(key)?;
    store_seed(ctx, &seed)?;
    ctx.db.kv_set("ring:shown", "1")?;
    Ok(())
}

/// What the pairing payload carries, so a paired computer shares the ring at once.
pub fn ring_for_pairing(ctx: &Ctx) -> Value { ring_seed(ctx).map(Value::String).unwrap_or(Value::Null) }

/// A ring that came with a pairing payload: taken when this computer has none, else kept as it is.
pub fn ring_adopt(ctx: &Ctx, seed: &Value) {
    let Some(s) = seed.as_str().filter(|s| s.len() == 32 && data_encoding::BASE32_NOPAD.decode(s.as_bytes()).is_ok()) else { return };
    match ring_seed(ctx) {
        None => { if store_seed(ctx, s).is_ok() { let _ = ctx.db.kv_set("ring:shown", "1"); crate::log::info("hub: the ring key came with the pairing"); } }
        Some(mine) if mine != s => crate::log::warn("hub: the paired computer has another ring key; this computer keeps its own (enter its recovery key here to use that one)"),
        _ => {}
    }
}

/// What a sealed blob belongs to: the computer, the kind (`chunk`, `presence`, `transcript`) and the name it is
/// kept under. Sealed in as associated data, a blob opens only as that: the hub cannot hand one computer's out
/// under another's name.
fn bound(origin: &str, kind: &str, name: &str) -> Vec<u8> { format!("{origin}\n{kind}\n{name}").into_bytes() }

pub(crate) fn seal(key: &[u8; 32], plain: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).map_err(|e| anyhow!("random bytes: {e}"))?;
    let ct = ChaCha20Poly1305::new_from_slice(key)?.encrypt(&Nonce::from(nonce), Payload { msg: plain, aad }).map_err(|_| anyhow!("seal"))?;
    Ok([nonce.as_slice(), &ct].concat())
}

/// `nonce ++ ciphertext`, bound to what it belongs to (`bound`). Versions from 1.11.3 on open it; 1.11.2 and earlier
/// open only an unbound one, and stop at the first chunk of this version until they are updated.
pub fn encrypt(key: &[u8; 32], plain: &[u8], aad: &[u8]) -> Result<Vec<u8>> { seal(key, plain, aad) }

/// A blob bound to `aad`, and no other: one sealed for another computer, kind or name, or for none, does not open.
pub fn decrypt(key: &[u8; 32], bytes: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() < 12 { bail!("short blob"); }
    ChaCha20Poly1305::new_from_slice(key)?.decrypt(&Nonce::from(<[u8; 12]>::try_from(&bytes[..12])?), Payload { msg: &bytes[12..], aad })
        .map_err(|_| anyhow!("the blob does not open with this ring key"))
}

/// `decrypt` for a journal chunk or a transcript, which may also be one sealed without a name: versions up to 1.27
/// wrote those, they are never written again, and the hub keeps them until it needs the room. Only for what the
/// caller checks once it is open: a chunk against its computer's signature, a transcript against the journal's hash.
fn decrypt_checked_after(key: &[u8; 32], bytes: &[u8], aad: &[u8]) -> Result<Vec<u8>> { decrypt(key, bytes, aad).or_else(|e| decrypt(key, bytes, b"").map_err(|_| e)) }

// ---------- the client ----------

pub fn normalize_url(u: &str) -> Result<String> {
    let u = u.trim().trim_end_matches('/');
    let u = if u.contains("://") || u.is_empty() { u.to_string() } else { format!("https://{u}") };
    if !(u.starts_with("https://") || u.starts_with("http://")) || u.len() < 10 { bail!("the hub address starts with https:// (or http:// on a private network)"); }
    Ok(u)
}

/// The token of the hub these settings name, and of no other.
pub fn token(ctx: &Ctx) -> Option<String> {
    let base = normalize_url(&ctx.settings.hub_url).ok()?;
    if let Some(t) = read_secret(ctx, &token_target_for(&ctx.settings.device_id, &base), NO_FILE) { return Some(t); }
    // one from before tokens were kept per hub is used only for the hub it is known to be for: the settings may name
    // another hub by now (1.13 did not keep the token's hub at all), so with nothing known, or nothing readable, there
    // is no token, and a join gets this hub's own
    let legacy = read_secret(ctx, &token_target(&ctx.settings.device_id), "hub.token")?;
    match ctx.db.kv_get(TOKEN_OF) { Ok(Some(of)) if !of.is_empty() && of == base => Some(legacy), _ => None }
}

/// The hub the stored token was given by.
const TOKEN_OF: &str = "hub:token_of";

/// What the hub status and the CLI say to a computer whose only token is one an earlier version kept without its hub.
pub const REJOIN: &str = "Join your hub again to keep syncing";

/// The computer has a token from an earlier version (kept under the computer alone, its hub not known) and none it
/// may use: it joins its hub once more.
pub fn needs_rejoin(ctx: &Ctx) -> bool {
    token(ctx).is_none() && (secrets::read(&token_target(&ctx.settings.device_id)).is_some() || ctx.data.join("hub.token").exists())
}

#[cfg(test)]
thread_local! {
    /// Test seam: runs during a join, just after its credential is written.
    pub(crate) static JOIN_SEAM: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = std::cell::RefCell::new(None);
}

/// The hub does not know the token it was shown.
#[derive(Debug)]
struct Refused(String);
impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "the hub refused this computer ({}); join it again", self.0) }
}
impl std::error::Error for Refused {}

/// The hub (its address) that answered this computer's token as unknown: it was removed there, or the hub started over.
const REFUSED: &str = "hub:refused";
const REFUSED_TEXT: &str = "Your hub no longer knows this computer. Join it again with a code from a computer that is on it";

fn refused(ctx: &Ctx) -> bool { !ctx.settings.hub_url.is_empty() && ctx.db.kv_get(REFUSED).ok().flatten().is_some_and(|b| b == ctx.settings.hub_url) }

pub struct Hub {
    http: reqwest::blocking::Client,
    pub base: String,
    token: String,
}

impl Hub {
    /// This computer's hub, with its token: the one that hub gave, read under that hub's address, so a context still
    /// naming another hub (a pairing begun before this computer joined a new one) only ever sends that hub its own.
    pub fn open(ctx: &Ctx) -> Result<Hub> {
        let base = normalize_url(&ctx.settings.hub_url).context("no hub address")?;
        let token = match token(ctx) {
            Some(t) => t,
            None if needs_rejoin(ctx) => bail!("{REJOIN}: Join with a code… on the Computers page (hrm hub join)"),
            None => bail!("this computer has not joined the hub yet: Join with a code… on the Computers page"),
        };
        Hub::at(&base, &token)
    }

    pub(super) fn at(base: &str, token: &str) -> Result<Hub> {
        let http = reqwest::blocking::Client::builder().connect_timeout(Duration::from_secs(5)).timeout(Duration::from_secs(120)).build()?;
        Ok(Hub { http, base: base.into(), token: token.into() })
    }

    fn req(&self, m: reqwest::Method, path: &str) -> reqwest::blocking::RequestBuilder {
        let r = self.http.request(m, format!("{}{path}", self.base));
        if self.token.is_empty() { r } else { r.bearer_auth(&self.token) }
    }

    fn checked(r: reqwest::blocking::Response, path: &str) -> Result<reqwest::blocking::Response> {
        let st = r.status();
        if st.is_success() { return Ok(r); }
        let body = body_capped(r, 65_536, path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let msg = serde_json::from_str::<Value>(&body).ok().and_then(|v| v["error"].as_str().map(String::from)).unwrap_or(body);
        match st.as_u16() {
            401 => Err(Refused(msg).into()),
            403 => bail!("the hub refused this computer ({msg}); join it again"),
            410 | 429 if !msg.trim().is_empty() => bail!("{}", crate::util::truncate(msg.trim(), 200)),
            _ => bail!("{path} answered {st}{}", if msg.trim().is_empty() { String::new() } else { format!(": {}", crate::util::truncate(msg.trim(), 200)) }),
        }
    }

    /// A JSON answer; `None` when the hub has nothing under that path.
    pub fn get_json(&self, path: &str) -> Result<Option<Value>> {
        let r = self.req(reqwest::Method::GET, path).send().with_context(|| format!("could not reach the hub at {}", self.base))?;
        if r.status() == reqwest::StatusCode::NOT_FOUND { return Ok(None); }
        Ok(Some(serde_json::from_slice(&body_capped(Self::checked(r, path)?, journal::MAX_JSON_BYTES, path)?)?))
    }

    /// An answer's bytes, when they are no more than `max`.
    pub fn get_bytes(&self, path: &str, max: u64) -> Result<Vec<u8>> {
        let r = self.req(reqwest::Method::GET, path).send().with_context(|| format!("could not reach the hub at {}", self.base))?;
        body_capped(Self::checked(r, path)?, max, path)
    }

    /// An answer's bytes, at most `max`; `None` when the hub has nothing under that path.
    pub fn get_opt_bytes(&self, path: &str, max: u64) -> Result<Option<Vec<u8>>> {
        let r = self.req(reqwest::Method::GET, path).send().with_context(|| format!("could not reach the hub at {}", self.base))?;
        if r.status() == reqwest::StatusCode::NOT_FOUND { return Ok(None); }
        Ok(Some(body_capped(Self::checked(r, path)?, max, path)?))
    }

    pub fn put(&self, path: &str, body: Vec<u8>, headers: &[(&str, String)]) -> Result<()> {
        let mut r = self.req(reqwest::Method::PUT, path).body(body);
        for (k, v) in headers { r = r.header(*k, v); }
        Self::checked(r.send().with_context(|| format!("could not reach the hub at {}", self.base))?, path).map(|_| ())
    }

    pub fn post_json(&self, path: &str, body: &Value) -> Result<Value> {
        let r = self.req(reqwest::Method::POST, path).json(body).send().with_context(|| format!("could not reach the hub at {}", self.base))?;
        Ok(serde_json::from_slice(&body_capped(Self::checked(r, path)?, journal::MAX_JSON_BYTES, path)?)?)
    }

    /// As `get_json`, `None` when it is over (410) or was never there.
    pub(super) fn get_live(&self, path: &str) -> Result<Option<Value>> {
        let r = self.req(reqwest::Method::GET, path).send().with_context(|| format!("could not reach the hub at {}", self.base))?;
        if matches!(r.status().as_u16(), 404 | 410) { return Ok(None); }
        Ok(Some(serde_json::from_slice(&body_capped(Self::checked(r, path)?, journal::MAX_JSON_BYTES, path)?)?))
    }

    /// A POST whose answer has no body.
    pub(super) fn post(&self, path: &str, body: &Value) -> Result<()> {
        Self::checked(self.req(reqwest::Method::POST, path).json(body).send().with_context(|| format!("could not reach the hub at {}", self.base))?, path).map(|_| ())
    }

    pub(super) fn put_json(&self, path: &str, body: &Value) -> Result<()> { self.put(path, body.to_string().into_bytes(), &[("Content-Type", "application/json".into())]) }

    pub fn delete(&self, path: &str) -> Result<()> {
        let r = self.req(reqwest::Method::DELETE, path).send().with_context(|| format!("could not reach the hub at {}", self.base))?;
        if r.status() == reqwest::StatusCode::NOT_FOUND { return Ok(()); }
        Self::checked(r, path).map(|_| ())
    }
}

// ---------- joining ----------

/// Join the hub at `url` with its admin token (the setup key): the first computer, or one coming back when no other is
/// left to approve it. The first makes the ring key. Every other computer joins by `sync::door`. Returns the context to
/// go on with.
pub fn join(ctx: &Ctx, url: &str, admin_token: &str) -> Result<Ctx> {
    let base = normalize_url(url)?;
    let admin = admin_token.trim();
    if admin.is_empty() { bail!("give the hub's setup key"); }
    let r = Hub::at(&base, "")?.post_json("/v1/join", &json!({"device": folder::device_record(ctx)?, "admin_token": admin})).map_err(setup_refused)?;
    // with a ring of its own beside computers already there it could read nothing of theirs, nor they of it
    let others = r["devices"].as_array().into_iter().flatten().any(|d| split_device(d).0["id"].as_str().is_some_and(|i| i != ctx.settings.device_id));
    let fresh = joined(ctx, &base, &r)?;
    if !others { ring_first(ctx)?; return Ok(fresh); }
    ctx.db.kv_set(RING_UNSEEN, &base)?;
    // the next round looks again, and says what is missing
    if let Err(e) = Hub::open(&fresh).and_then(|h| sealing_key(&fresh, &h)) { crate::log::warn(&format!("hub: {e:#}")); }
    Ok(fresh)
}

/// The hub this computer joined beside others without being given their ring key, until one it holds opened what they
/// sealed there: until then it sends nothing, which nobody could open.
const RING_UNSEEN: &str = "hub:ring_unseen";

fn ring_unseen(ctx: &Ctx) -> bool { ctx.db.kv_get(RING_UNSEEN).ok().flatten().is_some_and(|b| !b.is_empty() && normalize_url(&ctx.settings.hub_url).is_ok_and(|u| u == b)) }

/// The ring key for what goes to `hub`; an earlier one of this computer that is the others' becomes the one in use.
fn sealing_key(ctx: &Ctx, hub: &Hub) -> Result<[u8; 32]> {
    let key = ring_key(ctx)?;
    if !ring_unseen(ctx) { return Ok(key); }
    let me = &ctx.settings.device_id;
    let all = hub.get_json("/v1/presence")?.unwrap_or(Value::Null);
    let mut there: Vec<(i64, Vec<u8>, Vec<u8>)> = all.as_object().into_iter().flatten().filter(|(id, _)| *id != me)
        .filter_map(|(id, v)| Some((v["at"].as_i64().unwrap_or(0), base64::engine::general_purpose::STANDARD.decode(v["blob"].as_str()?).ok()?, bound(id, "presence", "")))).collect();
    // presence may be off on all of them: the newest chunk of each
    if there.is_empty() {
        for d in hub.get_json("/v1/devices")?.unwrap_or(Value::Null).as_array().into_iter().flatten().map(|d| split_device(d).0) {
            let Some(id) = d["id"].as_str().filter(|i| i != me && !i.contains(['/', '\\'])) else { continue };
            let list = hub.get_json(&format!("/v1/chunks/{id}?since=0&incarnation={}", d["incarnation"].as_str().unwrap_or("")))?.unwrap_or(Value::Null);
            let Some(file) = list["chunks"].as_array().and_then(|c| c.last()).and_then(|c| c["file"].as_str()).filter(|f| super::peer::store::safe_file(f)) else { continue };
            there.push((d["updated_at"].as_i64().unwrap_or(0), hub.get_bytes(&format!("/v1/chunk/{id}/{file}"), journal::MAX_CHUNK_READ)?, bound(id, "chunk", file)));
        }
    }
    there.sort_by_key(|(at, ..)| std::cmp::Reverse(*at));
    let seeds = ring_seeds(ctx);
    let opens = |s: &&String| seed_key(s).is_ok_and(|k| there.iter().any(|(_, b, name)| decrypt(&k, b, name).is_ok()));
    match seeds.iter().find(opens) {
        Some(s) if *s != seeds[0] => { ring_take(ctx, std::slice::from_ref(s))?; crate::log::info("hub: an earlier recovery key of this computer is the one of the computers there; it is in use again"); }
        None if !there.is_empty() => bail!("the computers on this hub use another recovery key than this one: enter the recovery key shown on one of them (hrm ring enter)"),
        _ => {}
    }
    ctx.db.kv_set(RING_UNSEEN, "")?;
    ring_key(ctx)
}

fn setup_refused(e: anyhow::Error) -> anyhow::Error { if e.chain().any(|c| c.is::<Refused>()) { anyhow!("the hub did not accept the setup key; check it and try again") } else { e } }

/// The hub at `base` took this computer in with `r` (`{token, devices}`): the token is kept in the credential store and
/// the settings switch to the hub.
pub(super) fn joined(ctx: &Ctx, base: &str, r: &Value) -> Result<Ctx> {
    let tok = r["token"].as_str().filter(|t| !t.is_empty()).context("the hub answered without a token")?;
    write_secret(ctx, &token_target_for(&ctx.settings.device_id, base), NO_FILE, tok)?;
    #[cfg(test)]
    if let Some(f) = JOIN_SEAM.with(|s| s.borrow_mut().take()) { f(); }
    // the one token of a version before is not this hub's to send any more; the hub it was for is forgotten only once
    // it is really gone, so a token left behind is never taken for another hub's
    let legacy = token_target(&ctx.settings.device_id);
    let _ = secrets::delete(&legacy);
    let _ = std::fs::remove_file(ctx.data.join("hub.token"));
    if secrets::read(&legacy).is_none() && !ctx.data.join("hub.token").exists() { let _ = ctx.db.kv_set(TOKEN_OF, ""); }
    // joined again: this computer is on that hub by its own choice, and leaving it is a fresh removal
    set_owed(ctx, base, None);
    ctx.db.kv_set(REFUSED, "")?;
    // a hub with nothing of this computer's (new, or started over) gets again what does not check for itself
    let mine = r["devices"].as_array().into_iter().flatten().map(split_device).find(|(d, ..)| d["id"] == ctx.settings.device_id.as_str());
    if mine.and_then(|(_, _, seq)| seq).unwrap_or(0) == 0 {
        for k in [MAIL_SENT, "hub:presence_at", "hub:device_sent"] { ctx.db.kv_set(k, "")?; }
        super::transcripts::carry_again(ctx)?;
    }
    crate::log::info(&format!("hub: joined {base} ({} computers there)", r["devices"].as_array().map(|d| d.len()).unwrap_or(0)));
    journal::configure(&ctx.data, &ctx.home, &json!({"sync_mode": "hub", "hub_url": base}))
}

/// Empty the hub of every computer and all it holds, make a new ring key, and set the hub up again from here. What was
/// merged stays on each computer, which joins again with a code.
pub fn start_over(ctx: &Ctx, admin_token: &str) -> Result<Ctx> {
    let base = normalize_url(&ctx.settings.hub_url).context("this computer is on no hub")?;
    let admin = admin_token.trim();
    if admin.is_empty() { bail!("give the hub's setup key"); }
    let h = Hub::at(&base, admin)?;
    // an earlier hub has no such call, and answers it like a wrong address
    let r = h.req(reqwest::Method::DELETE, "/v1/devices").send().with_context(|| format!("could not reach the hub at {base}"))?;
    if matches!(r.status().as_u16(), 404 | 405) { bail!("this hub runs an earlier version that cannot start over: update the hub, then try again"); }
    Hub::checked(r, "/v1/devices").map_err(setup_refused)?;
    crate::log::info(&format!("hub: {base} was started over from this computer"));
    ring_make(ctx)?;
    join(ctx, &base, admin)
}

/// A one-use code for a phone to join through the hub, and the phone's mailbox there: `{code, phone_id, expires_at}`.
pub fn phone_invite(ctx: &Ctx) -> Result<Value> {
    if !ctx.settings.phones_via_hub { bail!("phones through the hub are off (experimental): pair the phone directly, or turn on phones_via_hub"); }
    Hub::open(ctx)?.post_json("/v1/phones/invite", &json!({}))
}

/// A phone's token and mailbox gone from the hub (already gone counts).
pub fn delete_phone(ctx: &Ctx, mailbox: &str) -> Result<()> { Hub::open(ctx)?.delete(&format!("/v1/phones/{mailbox}")) }

/// A removal from a hub that `leave` could not make or confirm, one key per hub (`hub:leave_owed:<hub url>`, holding
/// what leave said), each kept until a removal or a join on that very hub settles it: one hub's never settles
/// another's, and two writers on two hubs never overwrite each other.
pub(crate) fn owed_key(base: &str) -> String { format!("hub:leave_owed:{base}") }

/// What is owed on hub `base` now: the text, or None to settle it.
fn set_owed(ctx: &Ctx, base: &str, text: Option<&str>) { let _ = ctx.db.kv_set(&owed_key(base), text.unwrap_or("")); }

/// What an earlier leave said about the hub these settings name possibly still listing this computer; None when
/// nothing is owed there.
pub fn leave_owed(ctx: &Ctx) -> Option<String> {
    let base = normalize_url(&ctx.settings.hub_url).ok()?;
    ctx.db.kv_get(&owed_key(&base)).ok().flatten().filter(|t| !t.is_empty())
}

/// Leave the hub: this computer's record and token go there, the token here; the settings fall back to off.
/// Answers the fresh context, and when the hub may still list this computer, what to say about it, never a success:
/// the hub refused the removal, did not answer (not confirmed), or was not asked because the only token is one an
/// earlier version kept without its hub (never sent). That stays owed: leaving again says it again.
pub fn leave(ctx: &Ctx) -> Result<(Ctx, Option<String>)> {
    let url = &ctx.settings.hub_url;
    // the hub's own list is the one that counts: the computers' lists are what each one last merged, and keep a
    // computer that left; neither the app nor the CLI reads the hub's list, so its admin token is the way to see it
    let id = &ctx.settings.device_id;
    let how = format!("To remove it, join that hub again (a code from a computer on it) and leave once more, or delete it there with the hub's admin token (DELETE {url}/v1/devices/{id}); only this computer or the admin may remove it.");
    let check = format!("To check, list the hub's own computers with its admin token (GET {url}/v1/devices, with Authorization: Bearer <admin token>): if this computer ({id}) is still there, join that hub again (a code from a computer on it) and leave once more, or delete it with the admin token (DELETE {url}/v1/devices/{id}).");
    let (removed, still) = match Hub::open(ctx) {
        Ok(h) => match h.delete(&format!("/v1/devices/{}", ctx.settings.device_id)) {
            Ok(()) => (true, None),
            // it does not know this computer any more: nothing of it is left to remove
            Err(e) if e.chain().any(|c| c.is::<Refused>()) => (true, None),
            // the request never got its answer: removed or not, nobody knows
            Err(e) if e.chain().any(|c| c.downcast_ref::<reqwest::Error>().is_some()) =>
                (false, Some(format!("No answer from the hub at {url} ({e:#}), so its removal of this computer is not confirmed. {check}"))),
            Err(e) => (false, Some(format!("The hub at {url} did not remove this computer ({e:#}), so it still lists it. {how}"))),
        },
        Err(_) if needs_rejoin(ctx) => (false, Some(format!("The hub at {url} still lists this computer: its token comes from an earlier version that did not record which hub gave it, so it was not sent. {how}"))),
        // nothing to send the removal with: one an earlier leave could not make is still owed, and said again
        Err(_) => (false, leave_owed(ctx)),
    };
    if let Ok(base) = normalize_url(url) {
        if removed { set_owed(ctx, &base, None); }
        if let Some(text) = &still { set_owed(ctx, &base, Some(text)); crate::log::warn(&format!("hub: leaving: {text}")); }
    }
    if let Ok(base) = normalize_url(&ctx.settings.hub_url) { let _ = secrets::delete(&token_target_for(&ctx.settings.device_id, &base)); }
    let _ = secrets::delete(&token_target(&ctx.settings.device_id));
    let _ = ctx.db.kv_set(TOKEN_OF, "");
    let _ = std::fs::remove_file(ctx.data.join("hub.token"));
    Ok((journal::configure(&ctx.data, &ctx.home, &json!({"sync_mode": "off"}))?, still))
}

// ---------- the round ----------

/// The hub as a source: the chunk lists it keeps, each chunk and presence blob opened with the ring key.
struct Sealed<'a> {
    hub: &'a Hub,
    key: &'a [u8; 32],
    me: &'a str,
}

impl journal::Source for Sealed<'_> {
    fn manifest(&self, origin: &str, incarnation: &str, since: i64) -> Result<Option<Value>> { self.hub.get_json(&format!("/v1/chunks/{origin}?since={since}&incarnation={incarnation}")) }

    fn read(&self, origin: &str, file: &str) -> Result<Vec<u8>> { decrypt_checked_after(self.key, &self.hub.get_bytes(&format!("/v1/chunk/{origin}/{file}"), journal::MAX_CHUNK_READ)?, &bound(origin, "chunk", file)) }

    fn refills(&self, _: &str) -> Option<&'static str> { Some("hub") }

    /// `{<id>: {at, blob}}`, each blob sealed by its computer with the same ring.
    fn presence(&self) -> Result<Vec<(String, Value)>> {
        let Some(p) = self.hub.get_json("/v1/presence")? else { return Ok(vec![]) };
        Ok(p.as_object().into_iter().flatten().filter(|(id, _)| *id != self.me).filter_map(|(id, v)| {
            let blob = v["blob"].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())?;
            let Ok(plain) = decrypt(self.key, &blob, &bound(id, "presence", "")) else { crate::log::warn(&format!("hub: the presence of {id} does not open with this ring key")); return None };
            Some((id.clone(), serde_json::from_slice(&plain).ok()?))
        }).collect())
    }
}

/// This computer's chunks the hub lacks, sealed, with the plaintext's sha256 and this computer's signature.
fn push_chunks(ctx: &Ctx, hub: &Hub, key: &[u8; 32]) -> Result<usize> {
    let me = &ctx.settings.device_id;
    let Some(man) = store::manifest(ctx, me) else { return Ok(0) };
    let inc = man["incarnation"].as_str().unwrap_or("");
    let there = hub.get_json(&format!("/v1/chunks/{me}?since=0&incarnation={inc}"))?.unwrap_or(Value::Null);
    // up to its newest chunk the hub has them, or dropped them by its retention: chunks go up in order, so a gap
    // below that is its choice, and sending those again would push out others, round after round
    let top = if there["incarnation"].as_str() == Some(inc) { there["chunks"].as_array().into_iter().flatten().filter_map(|c| c["to"].as_i64()).max().unwrap_or(0) } else { 0 };
    let mut n = 0;
    for ch in man["chunks"].as_array().into_iter().flatten() {
        let file = ch["file"].as_str().unwrap_or("");
        if file.is_empty() || ch["to"].as_i64().unwrap_or(0) <= top { continue; }
        let bytes = store::chunk(ctx, me, file)?;
        hub.put(&format!("/v1/chunks/{me}/{file}"), encrypt(key, &bytes, &bound(me, "chunk", file))?, &[("X-From", ch["from"].to_string()), ("X-To", ch["to"].to_string()),
            ("X-Sha256", ch["sha256"].as_str().unwrap_or("").into()), ("X-Sig", ch["sig"].as_str().unwrap_or("").into())])?;
        n += 1;
    }
    Ok(n)
}

/// A hub device entry as `[{...device.json, last_seen, last_seq}]` or `{device, last_seen, last_seq}`: the signed
/// record alone, and what the hub added.
fn split_device(d: &Value) -> (Value, Option<i64>, Option<i64>) {
    if d["device"].is_object() { return (d["device"].clone(), d["last_seen"].as_i64(), d["last_seq"].as_i64()); }
    let mut rec = d.clone();
    let (seen, seq) = (rec["last_seen"].as_i64(), rec["last_seq"].as_i64());
    if !crate::sync::peer::identity::record_ok(&rec) { if let Some(o) = rec.as_object_mut() { o.remove("last_seen"); o.remove("last_seq"); } }
    (rec, seen, seq)
}

/// This computer's presence, sealed, to the hub.
pub fn push_presence(ctx: &Ctx) -> Result<()> {
    if !ctx.settings.sync_presence { return Ok(()); }
    let hub = Hub::open(ctx)?;
    hub.put("/v1/presence", encrypt(&sealing_key(ctx, &hub)?, folder::presence(ctx)?.to_string().as_bytes(), &bound(&ctx.settings.device_id, "presence", ""))?, &[])?;
    note(ctx, "hub:presence_at");
    Ok(())
}

/// The record up when it says something new (its time and signature change with every making). Each write to the
/// hub is an event to every computer, and each answers an event with a round: a round that always writes never ends.
fn push_device(ctx: &Ctx, hub: &Hub) -> Result<()> {
    let rec = folder::device_record(ctx)?;
    let mut said = rec.clone();
    if let Some(o) = said.as_object_mut() { o.remove("updated_at"); o.remove("sig"); }
    let said = crate::util::sha256_hex(said.to_string().as_bytes());
    if ctx.db.kv_get("hub:device_sent")?.as_deref() == Some(&said) { return Ok(()); }
    hub.put(&format!("/v1/devices/{}", ctx.settings.device_id), rec.to_string().into_bytes(), &[("Content-Type", "application/json".into())])?;
    ctx.db.kv_set("hub:device_sent", &said)
}

/// A round's presence: at most once in a while, for the same reason. The minute's tick in the app keeps it fresh.
const PRESENCE_EVERY_MS: i64 = 55_000;
fn presence_due(ctx: &Ctx) -> bool {
    now_ms() - ctx.db.kv_get("hub:presence_at").ok().flatten().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) >= PRESENCE_EVERY_MS
}

fn note(ctx: &Ctx, k: &str) { let _ = ctx.db.kv_set(k, &now_ms().to_string()); }

/// One hub round: this computer's new chunks and record up; every device's record learned and its chunks
/// down; presence both ways.
pub fn round(ctx: &Ctx) -> Result<()> {
    let r = exchange(ctx);
    match &r {
        Ok(()) if refused(ctx) => ctx.db.kv_set(REFUSED, "")?,
        Err(e) if e.chain().any(|c| c.is::<Refused>()) => ctx.db.kv_set(REFUSED, &ctx.settings.hub_url)?,
        // any other failure says nothing about it
        _ => {}
    }
    r
}

fn exchange(ctx: &Ctx) -> Result<()> {
    let hub = Hub::open(ctx)?;
    let key = sealing_key(ctx, &hub)?;
    let me = ctx.settings.device_id.clone();
    let n = push_chunks(ctx, &hub, &key)?;
    push_device(ctx, &hub)?;
    if ctx.settings.sync_presence && presence_due(ctx) {
        hub.put("/v1/presence", encrypt(&key, folder::presence(ctx)?.to_string().as_bytes(), &bound(&me, "presence", ""))?, &[])?;
        note(ctx, "hub:presence_at");
    }
    note(ctx, "hub:last_push");
    if n > 0 { crate::log::info(&format!("hub: {n} chunks pushed")); }
    // every other computer on the hub: the record of each first, then what is small, then the journals. A computer that
    // just joined reads the others' journals for hours, and no computer, account or key waits for that
    let devices = hub.get_json("/v1/devices")?.unwrap_or(json!([]));
    let list: Vec<Value> = match &devices { Value::Array(a) => a.clone(), Value::Object(o) => o.values().cloned().collect(), _ => vec![] };
    let src = Sealed { hub: &hub, key: &key, me: &me };
    let ids: Vec<&str> = list.iter().filter_map(|d| d["id"].as_str().or(d["device"]["id"].as_str())).collect();
    // a list without this computer is not the whole one: nothing is read from who is missing in it
    if ids.contains(&me.as_str()) {
        journal::back_on_hub(ctx, &hub.base, &list.iter().map(|d| split_device(d).0).collect::<Vec<_>>())?;
    }
    let mut known: Vec<(bool, String)> = vec![];
    for d in &list {
        let (rec, seen, last_seq) = split_device(d);
        let Some(id) = rec["id"].as_str().map(String::from).filter(|i| *i != me && !i.contains(['/', '\\'])) else { continue };
        if journal::forgotten(ctx, &id)? { continue; }
        if !journal::learn_device(ctx, &id, &rec)? { crate::log::warn(&format!("hub: the record of {id} is not signed by its key; skipped")); continue; }
        let seen = [seen, rec["updated_at"].as_i64()].into_iter().flatten().max();
        ctx.db.with(|c| {
            c.execute("update peers set transport='hub', last_seen=max(coalesce(?1, 0), coalesce(last_seen, 0)), last_seq=max(coalesce(?2, 0), coalesce(last_seq, 0)) where device_id=?3", params![seen, last_seq, id])?;
            Ok(())
        })?;
        known.push((!rec["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&ctx.settings.device_name)), id));
    }
    if ctx.settings.sync_keys { if let Err(e) = vault_round(ctx, &hub) { crate::log::warn(&format!("key sync: the hub: {e:#}")); } }
    if let Err(e) = accounts_round(ctx, &hub, &key) { crate::log::warn(&format!("accounts: the hub: {e:#}")); }
    // one with this computer's name is most likely this computer before it was reinstalled: its history comes first
    known.sort_by_key(|(other, _)| *other);
    {
        let _pulling = Pulling::start(&me);
        for (_, id) in &known {
            if let Err(e) = journal::pull_noted(ctx, &src, id) { crate::log::warn(&format!("hub: pulling {id}: {e:#}")); }
        }
    }
    journal::take_presence(ctx, &src)?;
    if let Err(e) = mail_round(ctx, &hub, &key) { crate::log::warn(&format!("mail: the hub: {e:#}")); }
    note(ctx, "hub:last_pull");
    Ok(())
}

/// The computers (one, but in tests) whose round takes the others' journals now, in this process.
static PULLING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);
struct Pulling(String);
impl Pulling {
    fn list() -> std::sync::MutexGuard<'static, Vec<String>> { PULLING.lock().unwrap_or_else(|e| e.into_inner()) }
    fn start(me: &str) -> Pulling { Pulling::list().push(me.into()); Pulling(me.into()) }
    fn now(me: &str) -> bool { Pulling::list().iter().any(|d| d == me) }
}
impl Drop for Pulling {
    fn drop(&mut self) { let mut l = Pulling::list(); if let Some(i) = l.iter().position(|d| *d == self.0) { l.remove(i); } }
}

/// The minute's tick while a round takes the journals: an account shared on another computer meanwhile is offered
/// here within the minute, not when the last journal is in. Without such a round, the rounds see to it.
pub fn accounts_tick(ctx: &Ctx) -> Result<()> {
    if !Pulling::now(&ctx.settings.device_id) { return Ok(()); }
    let hub = Hub::open(ctx)?;
    accounts_round(ctx, &hub, &sealing_key(ctx, &hub)?)
}

/// Key sync on the hub: this computer's sealed snapshot up when it changed (each write is an event to every
/// computer), every other one's down. A hub of a version before key sync answers 404 and is left alone.
fn vault_round(ctx: &Ctx, hub: &Hub) -> Result<()> {
    let Some(all) = hub.get_json("/v1/vault")? else {
        crate::log::info("key sync: this hub does not carry keys yet; update it to sync keys through it");
        return Ok(());
    };
    let me = &ctx.settings.device_id;
    if let Some(mine) = crate::sync::vault::sealed(ctx) {
        let sha = crate::util::sha256_hex(&mine);
        // also when the hub has none of this computer's (joined again, or a hub that lost its data)
        if ctx.db.kv_get("hub:vault_sent")?.as_deref() != Some(&sha) || all.get(me).is_none() {
            hub.put("/v1/vault", mine, &[])?;
            ctx.db.kv_set("hub:vault_sent", &sha)?;
        }
    }
    for (id, v) in all.as_object().into_iter().flatten().filter(|(id, _)| *id != me) {
        let Some(blob) = v["blob"].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()) else { continue };
        if let Err(e) = crate::sync::vault::take(ctx, id, &blob) { crate::log::warn(&format!("key sync: {id} on the hub: {e:#}")); }
    }
    Ok(())
}

/// Account sync on the hub: this computer's offer up, sealed with the ring key, when it changed; every other one's
/// down. A hub of a version before account sync answers 404 and is left alone.
fn accounts_round(ctx: &Ctx, hub: &Hub, key: &[u8; 32]) -> Result<()> {
    let Some(all) = hub.get_json("/v1/accounts")? else {
        crate::log::info("accounts: this hub does not carry accounts yet; update it to share accounts through it");
        return Ok(());
    };
    let me = &ctx.settings.device_id;
    let mine = crate::sync::accounts::offer_bytes(ctx)?;
    let sha = crate::util::sha256_hex(&mine);
    if ctx.db.kv_get(ACCOUNTS_SENT)?.as_deref() != Some(&sha) || all.get(me).is_none() {
        hub.put("/v1/accounts", encrypt(key, &mine, &bound(me, "accounts", ""))?, &[])?;
        ctx.db.kv_set(ACCOUNTS_SENT, &sha)?;
    }
    for (id, v) in all.as_object().into_iter().flatten().filter(|(id, _)| *id != me) {
        let Some(blob) = v["blob"].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()) else { continue };
        if let Err(e) = decrypt(key, &blob, &bound(id, "accounts", "")).and_then(|b| crate::sync::accounts::take(ctx, id, &b)) { crate::log::warn(&format!("accounts: {id} on the hub: {e:#}")); }
    }
    Ok(())
}

/// Messages between computers through the hub, with no route of their own: each computer's post is a blob in its
/// own transcript space (`/v1/transcripts/<id>/hrm-mail`, which every hub version keeps), sealed with the ring key.
/// Written when it changed; every other computer's read.
const MAIL_KEY: &str = "hrm-mail";
/// What the hub was last sent of each. Not the names up to 1.28 (`hub:accounts_sent`, `hub:mail_sent`): what those
/// say is there may be sealed without a name, which no computer opens now, so each is sent once more.
const ACCOUNTS_SENT: &str = "hub:accounts_sent_bound";
const MAIL_SENT: &str = "hub:mail_sent_bound";
fn mail_round(ctx: &Ctx, hub: &Hub, key: &[u8; 32]) -> Result<()> {
    let me = &ctx.settings.device_id;
    let post = crate::mail::post(ctx)?.to_string().into_bytes();
    let sha = crate::util::sha256_hex(&post);
    if ctx.db.kv_get(MAIL_SENT)?.as_deref() != Some(&sha) {
        hub.put(&transcript_path(me, MAIL_KEY), encrypt(key, &post, &bound(me, "mail", ""))?, &[("X-Sha256", sha.clone()), ("X-Bytes", post.len().to_string())])?;
        ctx.db.kv_set(MAIL_SENT, &sha)?;
    }
    for id in journal::device_names(ctx).into_keys().filter(|id| id != me && !id.contains(['/', '\\'])) {
        let Some(blob) = hub.get_opt_bytes(&transcript_path(&id, MAIL_KEY), journal::MAX_JSON_BYTES)? else { continue };
        match decrypt(key, &blob, &bound(&id, "mail", "")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            Some(p) => crate::mail::take_post(ctx, &id, &p),
            None => crate::log::warn(&format!("mail: the post of {id} on the hub does not open with this ring key")),
        }
    }
    Ok(())
}

/// The minute's tick: messages between computers through the hub.
pub fn mail_tick(ctx: &Ctx) -> Result<()> {
    let hub = Hub::open(ctx)?;
    mail_round(ctx, &hub, &sealing_key(ctx, &hub)?)
}

// ---------- transcripts ----------

fn transcript_path(origin: &str, key: &str) -> String { format!("/v1/transcripts/{origin}/{key}") }

/// Phase 3's carry with the hub as its destination: each compressed transcript sealed, with the sha256 and size
/// of what was sealed, so the receiver checks the journal entry against what it opens.
pub fn carry(ctx: &Ctx) -> Result<()> {
    if !ctx.settings.sync_transcripts { return Ok(()); }
    let hub = Hub::open(ctx)?;
    let key = sealing_key(ctx, &hub)?;
    let me = ctx.settings.device_id.clone();
    super::transcripts::carry_into(ctx, &hub.base)?;
    super::transcripts::carry_to(ctx, crate::transcripts::CAP_BYTES,
        &|k, _, bytes| hub.put(&transcript_path(&me, k), encrypt(&key, bytes, &bound(&me, "transcript", k))?, &[("X-Sha256", crate::util::sha256_hex(bytes)), ("X-Bytes", bytes.len().to_string())]),
        &|k, _| hub.delete(&transcript_path(&me, k)))
}

/// A transcript of another computer from the hub, opened with the ring key (still compressed).
pub fn fetch_transcript(ctx: &Ctx, origin: &str, key: &str) -> Result<Vec<u8>> {
    decrypt_checked_after(&ring_key(ctx)?, &Hub::open(ctx)?.get_bytes(&transcript_path(origin, key), crate::transcripts::MAX_FETCH_BYTES)?, &bound(origin, "transcript", key))
}

// ---------- status ----------

/// `{url, joined, devices, last_push, last_pull, ws, error, ring, ring_shown}`.
pub fn status(ctx: &Ctx) -> Value {
    let kv = |k: &str| ctx.db.kv_get(k).ok().flatten();
    let devices: i64 = ctx.db.read(|c| Ok(c.query_row("select count(*) from peers where transport='hub'", [], |r| r.get(0))?)).unwrap_or(0);
    let refused = refused(ctx);
    let joined = token(ctx).is_some() && !ctx.settings.hub_url.is_empty() && !refused;
    let last = kv("computers:last").and_then(|v| serde_json::from_str::<Value>(&v).ok()).unwrap_or(Value::Null);
    let rejoin = ctx.settings.sync_mode == "hub" && (refused || needs_rejoin(ctx));
    json!({"url": ctx.settings.hub_url, "joined": joined, "rejoin": rejoin, "rejoin_text": if rejoin { json!(if refused { REFUSED_TEXT } else { REJOIN }) } else { Value::Null }, "leave_owed": if joined { None } else { leave_owed(ctx) }, "devices": if joined { devices + 1 } else { 0 },
        "last_push": kv("hub:last_push").and_then(|v| v.parse::<i64>().ok()), "last_pull": kv("hub:last_pull").and_then(|v| v.parse::<i64>().ok()),
        "ws": kv("hub:ws").as_deref() == Some("1"), "error": if ctx.settings.sync_mode == "hub" { last["error"].clone() } else { Value::Null },
        "ring": has_ring(ctx) && !ring_unseen(ctx), "ring_shown": kv("ring:shown").as_deref() != Some("0")})
}

// ---------- the events socket ----------

pub type CtxOf = Arc<dyn Fn() -> Arc<Ctx> + Send + Sync>;
pub type OnStatus = Arc<dyn Fn(Value) + Send + Sync>;

/// A hub event about another computer; one about this computer is the echo of its own write. Mail is not a change
/// of any computer's.
fn from_another(event: &str, me: &str) -> bool { serde_json::from_str::<Value>(event).map(|v| v["kind"] != "mail" && v["id"].as_str() != Some(me)).unwrap_or(true) }

/// A phone this computer invited has left it mail: the mailbox pass looks at once.
fn mail_for_me(event: &str, me: &str) -> bool {
    let mine = serde_json::from_str::<Value>(event).is_ok_and(|v| v["kind"] == "mail" && v["to"].as_str() == Some(me));
    if mine { crate::companion::mailbox::wake(); }
    mine
}

/// One connection to `/v1/events`: another computer's message runs a round (what changed is pulled, and what is
/// new here goes up), a burst of them one round, told to `on_status`. Returns when the socket closes or fails.
async fn listen(ctx: &Ctx, base: &str, token: &str, ctx_of: &CtxOf, on_status: &OnStatus) -> Result<()> {
    use futures_util::StreamExt;
    // the socket's TLS takes the process default, and panics without one when two providers are built in (ring comes with
    // a dependency); set already is fine
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let url = format!("{}/v1/events", base.replacen("http", "ws", 1));
    let mut req = tokio_tungstenite::tungstenite::client::IntoClientRequest::into_client_request(url.as_str())?;
    req.headers_mut().insert("Authorization", format!("Bearer {token}").parse()?);
    let (mut ws, _) = tokio::time::timeout(Duration::from_secs(10), tokio_tungstenite::connect_async(req)).await.context("the hub's events socket did not answer")??;
    ctx.db.kv_set("hub:ws", "1")?;
    crate::log::info("hub: live events on");
    let mut quiet = 0;
    loop {
        // the hub says what changed (presence, chunks, a device); a quiet socket is checked with a ping
        match tokio::time::timeout(Duration::from_secs(60), ws.next()).await {
            Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(t)))) => {
                quiet = 0;
                if mail_for_me(t.as_str(), &ctx.settings.device_id) || !from_another(t.as_str(), &ctx.settings.device_id) { continue; }
                // what else arrives in the next second goes with this round
                let settle = tokio::time::Instant::now() + Duration::from_secs(1);
                while let Ok(m) = tokio::time::timeout_at(settle, ws.next()).await {
                    match m {
                        Some(Ok(tokio_tungstenite::tungstenite::Message::Close(_))) | None => bail!("the hub closed the events socket"),
                        Some(Err(e)) => bail!("events socket: {e}"),
                        Some(Ok(tokio_tungstenite::tungstenite::Message::Text(t))) => { mail_for_me(t.as_str(), &ctx.settings.device_id); }
                        Some(Ok(_)) => {}
                    }
                }
                let ctx = ctx_of();
                let (c2, o2) = (ctx.clone(), on_status.clone());
                let _ = tokio::task::spawn_blocking(move || { if let Ok(v) = journal::round(&c2) { o2(v); } }).await;
            }
            Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Close(_)))) | Ok(None) => bail!("the hub closed the events socket"),
            Ok(Some(Ok(_))) => {}
            Ok(Some(Err(e))) => bail!("events socket: {e}"),
            Err(_) => {
                use futures_util::SinkExt;
                quiet += 1;
                if quiet > 2 { bail!("the events socket went quiet"); }
                ws.send(tokio_tungstenite::tungstenite::Message::Ping(vec![].into())).await?;
            }
        }
    }
}

/// Whether the events socket is up, for the status: written when it changes, not every two seconds by a computer
/// that is not on a hub.
fn set_ws(ctx: &Ctx, v: &str) {
    if ctx.db.kv_get("hub:ws").ok().flatten().as_deref() != Some(v) { let _ = ctx.db.kv_set("hub:ws", v); }
}

/// Keeps the events socket open while the app runs, on its own thread; without it, a round every 30 s is the
/// fallback. Nothing happens while the hub is not this computer's transport. The phones paired through the hub are
/// served beside it (`companion::mailbox::watch`).
pub fn watch(ctx_of: CtxOf, on_status: OnStatus) {
    crate::companion::mailbox::watch(ctx_of.clone());
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio");
        // after a failure the next try comes soon, then later: 1, 2, 4 ... 30 seconds
        let mut fails: u32 = 0;
        loop {
            let ctx = ctx_of();
            if ctx.settings.sync_mode != "hub" || token(&ctx).is_none() {
                set_ws(&ctx, "0");
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            // the blocking client is made outside the runtime: reqwest's own runtime must not be dropped inside it
            let r = Hub::open(&ctx).and_then(|hub| rt.block_on(listen(&ctx, &hub.base, &hub.token, &ctx_of, &on_status)));
            let wait = match &r { Err(e) => { fails += 1; crate::log::info(&format!("hub: {e:#}; trying again")); (1u64 << fails.min(5)).min(30) } Ok(_) => { fails = 0; 1 } };
            set_ws(&ctx, "0");
            std::thread::sleep(Duration::from_secs(wait));
            let ctx = ctx_of();
            if ctx.settings.sync_mode == "hub" { if let Ok(v) = journal::round(&ctx) { on_status(v); } }
        }
    });
}

#[cfg(test)]
pub(crate) fn keys_of(ctx: &Ctx) -> Vec<String> { vec![ring_target(&ctx.settings.device_id), old_target(&ctx.settings.device_id), token_target(&ctx.settings.device_id), token_target_of(ctx)] }

/// Tests: where the token of `ctx`'s hub is kept.
#[cfg(test)]
pub(crate) fn token_target_of(ctx: &Ctx) -> String { token_target_for(&ctx.settings.device_id, &normalize_url(&ctx.settings.hub_url).unwrap_or_default()) }

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
