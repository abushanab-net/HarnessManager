//! The hub: a small plain-HTTP service every computer pushes its journal to and pulls the others' from (phase 5
//! of `docs/plans/across-computers/PLAN.md`). Caddy terminates TLS in front of it. SQLite at `<data>/hub.db`
//! holds the signed device records, the chunk index, presence, transcripts and rendezvous addresses; the bytes
//! live under `<data>/blobs/<origin>/`. Every request carries `Authorization: Bearer <token>`: the admin token
//! from the environment, or a per-computer token minted at join and stored hashed. Chunks, presence and
//! transcripts arrive encrypted by the ring key, each computer's key vault by the vault key, and the accounts each
//! computer shares by the ring key; the hub never sees a key.
//!
//! Phones reach the hub too, but only their own mailbox (`docs/plans/mobile/PLAN.md`, "the hub, for phones"): a
//! joined computer invites one (`/v1/phones/invite`), the phone redeems the code for a phone token
//! (`/v1/phones/join`), and the two leave each other numbered messages (`/v1/mail/{phone}/up|down/{seq}`), sealed to
//! the recipient, so the hub sees their sizes and times only. A phone token is unknown to every other route.

// a handler's Err is the HTTP answer itself, the same size as its Ok
#![allow(clippy::result_large_err)]

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path as FsPath, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use axum::body::{Bytes, HttpBody};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::{broadcast, Semaphore};

mod door;

const MB: u64 = 1024 * 1024;
const INVITE_MS: i64 = 10 * 60 * 1000;
/// Phone invites one computer holds open at once: an owner shows one at a time.
const INVITES_OPEN: i64 = 5;
/// Wrong join attempts a minute from one address, and from everyone together: at this pace a phone's six-digit code
/// holds for its ten minutes (at most 600 tries of a million). Past it a code waits for the minute's end; a flood can delay a
/// join by code, not guess one, and never delays a join with a strong admin token.
const JOIN_FAILS_A_MINUTE: u32 = 10;
const JOIN_FAILS_A_MINUTE_ALL: u32 = 60;
/// An admin token this long cannot be guessed (`openssl rand -hex 32` gives 64). A shorter one still works, so a hub
/// already set up with one keeps running, but every guess at it is limited: on a join with the codes' budget, as a
/// bearer token to this many unknown tokens a minute.
const STRONG_TOKEN: usize = 32;
const WEAK_TOKEN_GUESSES_A_MINUTE: u32 = 30;
/// The joins are the only requests read before anyone is known: a small body (a computer's record lists its project
/// folders, a knock and a phone's join a few short fields), that arrives in time, and only so many of them at once.
const JOIN_BODY_MAX: usize = 256 * 1024;
const PHONE_JOIN_BODY_MAX: usize = 4 * 1024;
const JOIN_BODY_TIME: Duration = Duration::from_secs(15);
const JOINS_AT_ONCE: usize = 256;
/// "Last seen" is written at most this often per token, so not every request writes the database.
const SEEN_EVERY_MS: i64 = 20_000;
/// The least room a computer's transcripts get, whatever `retain_mb` says: the app itself carries up to 200 MB.
const TRANSCRIPTS_MIN_MB: u64 = 256;
/// A mailbox message is kept a week; one is 1 byte to 1 MiB (refused while it is read, past that), and one direction
/// of a mailbox holds at most 16 MiB and 1000 messages (the oldest go first, the newest always stays). A listing
/// gives at most 100 at a time. Message numbers run from 1 to 2^53, which every JSON reader holds exactly.
const MAIL_KEPT_MS: i64 = 7 * 24 * 3_600_000;
const MAIL_MAX: usize = 1024 * 1024;
const MAILBOX_MAX: i64 = 16 * 1024 * 1024;
const MAILBOX_ROWS: i64 = 1000;
const LIST_PAGE: i64 = 100;
const MAX_SEQ: i64 = 1 << 53;

pub struct Config {
    pub data_dir: PathBuf,
    pub admin_token: String,
    pub bind: SocketAddr,
    pub max_blob_mb: u64,
    pub retain_mb: u64,
}

/// Wrong attempts in the current minute: when it began (the monotonic clock: a wall clock set back would stretch it),
/// how many, and which minute that is (numbered, so two minutes starting at the same instant are still two), and of
/// them how many came from each address.
#[derive(Default)]
struct Attempts { began: Option<Instant>, all: u32, minute: u64, by: HashMap<String, u32> }

/// Whether a minute that began at `began` (never, for `None`) is over.
fn minute_over(began: Option<Instant>) -> bool { began.is_none_or(|b| b.elapsed() >= Duration::from_secs(60)) }

/// What the hub keeps. One lock around the database; the bytes of a chunk or a transcript are written before it is
/// taken, and only moved into place under it.
struct Hub {
    cfg: Config,
    admin_hash: String,
    db: Mutex<Connection>,
    events: broadcast::Sender<String>,
    /// Join attempts that did not succeed (or are under way).
    join_fails: Mutex<Attempts>,
    /// Unknown bearer tokens this minute (when it began, how many): counted only against a short admin token.
    guesses: Mutex<(Option<Instant>, u32)>,
    joins: Semaphore,
    /// The computer adding another one now, if any.
    door: Mutex<Option<door::Door>>,
}

type St = State<Arc<Hub>>;
type Reply = Result<Response, Response>;

/// Test seam: a write that authenticated waits here, for the hub with this data folder, until the test lets it go.
#[cfg(test)]
type Pause = (PathBuf, tokio::sync::oneshot::Sender<()>, tokio::sync::oneshot::Receiver<()>);
#[cfg(test)]
static AFTER_AUTH: Mutex<Vec<Pause>> = Mutex::new(Vec::new());

#[cfg_attr(not(test), allow(clippy::unused_async))]
async fn after_auth(_hub: &Hub) {
    #[cfg(test)]
    {
        let mine = { let mut p = AFTER_AUTH.lock().unwrap_or_else(|e| e.into_inner()); p.iter().position(|p| p.0 == _hub.cfg.data_dir).map(|i| p.remove(i)) };
        if let Some((_, told, go)) = mine { let _ = told.send(()); let _ = go.await; }
    }
}

const SCHEMA: &str = "
create table if not exists devices(id text primary key, record text not null, token_hash text not null, joined_at integer not null, last_seen integer not null default 0);
drop table if exists invites;
create table if not exists chunks(origin text not null, file text not null, incarnation text not null, from_seq integer not null, to_seq integer not null,
  sha256 text not null, sig text not null, bytes integer not null, at integer not null, primary key(origin, file));
create table if not exists presence(id text primary key, at integer not null, blob blob not null);
create table if not exists transcripts(origin text not null, key text not null, sha256 text not null, bytes integer not null, at integer not null, stored integer not null default 0, primary key(origin, key));
create table if not exists rendezvous(id text primary key, addresses text not null, at integer not null);
create table if not exists phones(id text primary key, device text not null, code text not null, expires_at integer not null, token_hash text,
  joined_at integer, last_seen integer not null default 0, up_max integer not null default 0, down_max integer not null default 0);
create table if not exists mail(phone text not null, dir text not null, seq integer not null, at integer not null, bytes integer not null, body blob not null, primary key(phone, dir, seq));
create index if not exists mail_at on mail(at);
create table if not exists vaults(id text primary key, at integer not null, blob blob not null);
create table if not exists accounts(id text primary key, at integer not null, blob blob not null);
";

/// Bind `cfg.bind` (port 0: any free one; the one taken is in the result) and serve from the current tokio
/// runtime. `handle.shutdown()` stops it.
/// Remove `*.hub-tmp` files an hour old or more under `dir`: nothing is written for that long.
fn sweep_tmp(dir: &FsPath, depth: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() { if depth > 0 { sweep_tmp(&e.path(), depth - 1); } continue; }
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|a| a.as_secs() >= 3600).unwrap_or(false);
        if ft.is_file() && old && e.path().extension().map(|x| x == "hub-tmp").unwrap_or(false) { let _ = std::fs::remove_file(e.path()); }
    }
}

pub async fn serve(cfg: Config) -> Result<(SocketAddr, axum_server::Handle<SocketAddr>)> {
    if cfg.admin_token.is_empty() { return Err(anyhow!("HUB_ADMIN_TOKEN is empty")); }
    std::fs::create_dir_all(cfg.data_dir.join("blobs"))?;
    // a write the hub did not finish (it stopped between the write and the rename) left its temporary file
    sweep_tmp(&cfg.data_dir.join("blobs"), 3);
    if cfg.admin_token.len() < STRONG_TOKEN { eprintln!("hrm-hub: HUB_ADMIN_TOKEN is shorter than {STRONG_TOKEN} characters; make a longer one with `openssl rand -hex 32`"); }
    let db = Connection::open(cfg.data_dir.join("hub.db"))?;
    // a commit appends to one file instead of rewriting two; where the disk cannot do it SQLite keeps its old way
    let _ = db.query_row("pragma journal_mode = wal", [], |_| Ok(()));
    db.execute_batch(SCHEMA)?;
    // a database the first mailbox version made has no `bytes`: it is added and filled from the bodies, at once
    if !db.prepare("select 1 from pragma_table_info('mail') where name = 'bytes'")?.exists([])? {
        db.execute_batch("begin; alter table mail add column bytes integer not null default 0; update mail set bytes = length(body); commit;")?;
    }
    // a database from before the transcripts' quota does not know what each takes on the disk: read once from there
    if !db.prepare("select 1 from pragma_table_info('transcripts') where name = 'stored'")?.exists([])? {
        db.execute_batch("begin; alter table transcripts add column stored integer not null default 0")?;
        let rows: Vec<(String, String)> = db.prepare("select origin, key from transcripts")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        for (origin, key) in rows {
            let n = std::fs::metadata(blob_dir(&cfg.data_dir, &origin).join("transcripts").join(sha_hex(key.as_bytes()))).map(|m| m.len() as i64).unwrap_or(0);
            db.execute("update transcripts set stored = ? where origin = ? and key = ?", params![n, origin, key])?;
        }
        db.execute_batch("commit")?;
    }
    let l = std::net::TcpListener::bind(cfg.bind)?;
    l.set_nonblocking(true)?;
    let addr = l.local_addr()?;
    let handle = axum_server::Handle::new();
    let server = axum_server::from_tcp(l)?.handle(handle.clone());
    let limit = (cfg.max_blob_mb * MB) as usize;
    let hub = Arc::new(Hub { admin_hash: sha_hex(cfg.admin_token.as_bytes()), cfg, db: Mutex::new(db), events: broadcast::channel(64).0, join_fails: Mutex::default(), guesses: Mutex::default(), joins: Semaphore::new(JOINS_AT_ONCE), door: Mutex::default() });
    let open = Router::new()
        .route("/v1/join", post(join).layer(DefaultBodyLimit::max(JOIN_BODY_MAX)))
        .route("/v1/join/knock", post(door::knock).layer(DefaultBodyLimit::max(PHONE_JOIN_BODY_MAX)))
        .route("/v1/join/knock/{id}", get(door::knocked).put(door::show).delete(door::walk_away).layer(DefaultBodyLimit::max(JOIN_BODY_MAX)))
        .route("/v1/phones/join", post(phone_join).layer(DefaultBodyLimit::max(PHONE_JOIN_BODY_MAX)))
        .route_layer(from_fn_with_state(hub.clone(), join_gate));
    let app = Router::new()
        .route("/v1/invite", post(old_invite))
        .route("/v1/door", post(door::open))
        .route("/v1/door/{id}", get(door::look).delete(door::close))
        .route("/v1/door/{id}/{knock}", post(door::say))
        .route("/v1/devices", get(devices).delete(start_over))
        .route("/v1/devices/{id}", put(put_device).delete(delete_device))
        .route("/v1/chunks/{origin}", get(chunks))
        .route("/v1/chunks/{origin}/{file}", put(put_chunk))
        .route("/v1/chunk/{origin}/{file}", get(chunk))
        .route("/v1/presence", get(presence).put(put_presence))
        .route("/v1/transcripts/{origin}/{*key}", put(put_transcript).get(transcript).delete(delete_transcript))
        .route("/v1/rendezvous", get(rendezvous).put(put_rendezvous))
        .route("/v1/vault", get(vaults).put(put_vault))
        .route("/v1/accounts", get(accounts).put(put_accounts))
        .route("/v1/events", get(events))
        .route("/v1/phones/invite", post(phone_invite))
        .route("/v1/phones/{id}", delete(delete_phone))
        .route("/v1/mail/{id}/{dir}", get(mail_list))
        // a message's own limit while its body is read, not after the server-wide one buffered it
        .route("/v1/mail/{id}/{dir}/{seq}", put(put_mail).get(mail).layer(DefaultBodyLimit::max(MAIL_MAX)))
        .route_layer(from_fn_with_state(hub.clone(), gate))
        .merge(open)
        .route("/health", get(|| async { "ok" }))
        .layer(DefaultBodyLimit::max(limit))
        .with_state(hub);
    tokio::spawn(async move {
        if let Err(e) = server.serve(app.into_make_service_with_connect_info::<SocketAddr>()).await { eprintln!("hrm-hub: the server stopped: {e}"); }
    });
    Ok((addr, handle))
}

/// Every route but the joins and `/health`: a token the hub knows, before any of the body is read. What that token may
/// do stays the handler's question. A refused sender's body is read on for a moment and thrown away, so a removed
/// computer in the middle of an upload reads its 401 instead of a dropped connection.
async fn gate(State(hub): St, req: Request, next: Next) -> Response {
    // a mailbox is a phone's too, whose token no other route knows
    let phones = req.uri().path().starts_with("/v1/mail/");
    let refused = match hub.knows(req.headers(), phones) { Ok(()) => return next.run(req).await, Err(r) => r };
    let mut body = req.into_body();
    if !body.is_end_stream() {
        tokio::spawn(tokio::time::timeout(Duration::from_secs(10), async move {
            while let Some(Ok(_)) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {}
        }));
    }
    refused
}

/// The joins, which anyone may call: only so many at once, and none that takes its time. The handlers wait for
/// nothing after the body, so time running out never cuts one half way.
async fn join_gate(State(hub): St, req: Request, next: Next) -> Response {
    let Ok(_place) = hub.joins.try_acquire() else { return fail(StatusCode::SERVICE_UNAVAILABLE, "too many computers and phones are joining; try again in a moment") };
    tokio::time::timeout(JOIN_BODY_TIME, next.run(req)).await.unwrap_or_else(|_| fail(StatusCode::REQUEST_TIMEOUT, "the request took too long to arrive"))
}

/// Who a join counts against: the address the proxy in front of the hub saw (the last it added to X-Forwarded-For),
/// believed only from a private address, where that proxy is; else the connection's own. An IPv6 host has a whole /64.
fn client(peer: SocketAddr, headers: &HeaderMap) -> String {
    let near = match peer.ip().to_canonical() {
        IpAddr::V4(a) => a.is_loopback() || a.is_private(),
        IpAddr::V6(a) => a.is_loopback() || (a.segments()[0] & 0xfe00) == 0xfc00,
    };
    let told = headers.get_all("x-forwarded-for").iter().next_back().and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit(',').next()).and_then(|v| v.trim().parse::<IpAddr>().ok());
    match told.filter(|_| near).unwrap_or(peer.ip()).to_canonical() {
        IpAddr::V4(a) => a.to_string(),
        IpAddr::V6(a) => hex::encode(&a.octets()[..8]),
    }
}

fn blob_dir(data: &FsPath, origin: &str) -> PathBuf { data.join("blobs").join(origin) }

fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
fn sha_hex(b: &[u8]) -> String { hex::encode(Sha256::digest(b)) }
fn b64(b: &[u8]) -> String { base64::engine::general_purpose::STANDARD.encode(b) }
fn unb64(s: &str) -> Option<Vec<u8>> { base64::engine::general_purpose::STANDARD.decode(s.trim()).ok() }
fn fail(status: StatusCode, msg: impl Into<String>) -> Response { (status, Json(json!({"error": msg.into()}))).into_response() }
fn internal(e: impl std::fmt::Display) -> Response { fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

/// A device record that carries its own `pubkey` and a `sig` by it over its canonical JSON without `sig`.
fn record_ok(v: &Value) -> bool {
    let (Some(pk), Some(sig)) = (v["pubkey"].as_str(), v["sig"].as_str()) else { return false };
    let Some(pk) = unb64(pk).and_then(|b| <[u8; 32]>::try_from(b).ok()).and_then(|b| VerifyingKey::from_bytes(&b).ok()) else { return false };
    let Some(sig) = unb64(sig).and_then(|b| Signature::from_slice(&b).ok()) else { return false };
    let mut c = v.clone();
    c.as_object_mut().map(|o| o.remove("sig"));
    pk.verify(c.to_string().as_bytes(), &sig).is_ok()
}

/// Ids and chunk file names are path segments on disk: letters, digits, `.`, `-`, `_`, not starting with a dot.
fn safe_name(s: &str) -> bool { !s.is_empty() && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_') }

/// A valid signed record whose id is a safe name: `(id, record)`.
fn checked_record(v: &Value) -> Result<(String, Value), Response> {
    let id = v["id"].as_str().unwrap_or("").to_string();
    if !safe_name(&id) { return Err(fail(StatusCode::BAD_REQUEST, "the device record needs an id")); }
    if !record_ok(v) { return Err(fail(StatusCode::BAD_REQUEST, "the device record is not signed by its pubkey")); }
    Ok((id, v.clone()))
}

/// Bytes on the disk under a name of their own, not yet where they belong; dropped without `keep`, they are removed.
struct Staged { tmp: PathBuf, path: PathBuf }

impl Staged {
    fn write(path: PathBuf, bytes: &[u8]) -> std::io::Result<Staged> {
        static N: AtomicU64 = AtomicU64::new(0);
        let name = format!("{}.{}.hub-tmp", path.file_name().unwrap_or_default().to_string_lossy(), N.fetch_add(1, Ordering::Relaxed));
        std::fs::create_dir_all(path.parent().unwrap())?;
        let s = Staged { tmp: path.with_file_name(name), path };
        std::fs::write(&s.tmp, bytes)?;
        Ok(s)
    }
    fn keep(self) -> Result<(), Response> { std::fs::rename(&self.tmp, &self.path).map_err(internal) }
}

impl Drop for Staged {
    fn drop(&mut self) { let _ = std::fs::remove_file(&self.tmp); }
}

/// Write `bytes` beside `path`, off the async threads and without the database lock.
async fn stage(path: PathBuf, bytes: Bytes) -> Result<Staged, Response> {
    tokio::task::spawn_blocking(move || Staged::write(path, &bytes)).await.map_err(internal)?.map_err(internal)
}

/// Read an open file to its end, off the async threads.
async fn read_all(mut f: std::fs::File) -> Result<Vec<u8>, Response> {
    tokio::task::spawn_blocking(move || { let mut b = vec![]; std::io::Read::read_to_end(&mut f, &mut b).map(|_| b) }).await.map_err(internal)?.map_err(internal)
}

/// Whether computer `id` is still on the hub under the token a request showed: asked under the lock by a write that
/// waited since it authenticated.
fn still(db: &Connection, id: &str, token_hash: &str) -> Result<(), Response> {
    let there = db.query_row("select 1 from devices where id = ? and token_hash = ?", [id, token_hash], |_| Ok(())).optional().map_err(internal)?;
    there.ok_or_else(|| fail(StatusCode::UNAUTHORIZED, "unknown token"))
}

enum Who { Admin, Device(String) }

#[derive(PartialEq)]
enum Side { Phone, Computer }

impl Hub {
    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> { self.db.lock().unwrap_or_else(|e| e.into_inner()) }

    fn who(&self, headers: &HeaderMap) -> Result<Who, Response> {
        let token = headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim).unwrap_or("");
        if token.is_empty() { return Err(fail(StatusCode::UNAUTHORIZED, "a bearer token is needed")); }
        let h = sha_hex(token.as_bytes());
        if h == self.admin_hash && self.guess_allowed(false) { return Ok(Who::Admin); }
        let db = self.lock();
        let row: Option<(String, i64)> = db.query_row("select id, last_seen from devices where token_hash = ?", [&h], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(internal)?;
        // the right admin token past the budget reads as unknown too: a guess must not be told apart
        let Some((id, seen)) = row else { self.guess_allowed(true); return Err(fail(StatusCode::UNAUTHORIZED, "unknown token")) };
        if (now_ms() - seen).abs() >= SEEN_EVERY_MS { db.execute("update devices set last_seen = ? where id = ?", params![now_ms(), id]).map_err(internal)?; }
        Ok(Who::Device(id))
    }

    fn strong_admin(&self) -> bool { self.cfg.admin_token.len() >= STRONG_TOKEN }

    /// Whether a short admin token may still be shown this minute; `wrong` counts one unknown token. A strong one always may.
    fn guess_allowed(&self, wrong: bool) -> bool {
        if self.strong_admin() { return true; }
        let mut g = self.guesses.lock().unwrap_or_else(|e| e.into_inner());
        if minute_over(g.0) { *g = (Some(Instant::now()), 0); }
        if wrong { g.1 = g.1.saturating_add(1); }
        g.1 < WEAK_TOKEN_GUESSES_A_MINUTE
    }

    /// A token of the admin, a computer or, with `phones`, a phone. Else the answer the handlers give an unknown one.
    fn knows(&self, headers: &HeaderMap, phones: bool) -> Result<(), Response> {
        if phones && self.lock().query_row("select 1 from phones where token_hash = ?", [Self::token_hash(headers)], |_| Ok(())).optional().map_err(internal)?.is_some() { return Ok(()); }
        self.who(headers).map(|_| ())
    }

    /// The hash of the bearer token a request shows: a write names it, so a computer deleted, or joined again under the
    /// same id, since the request authenticated takes nothing from it.
    fn token_hash(headers: &HeaderMap) -> String {
        sha_hex(headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim).unwrap_or("").as_bytes())
    }

    /// The caller's own id, or 403: the admin owns nothing.
    fn own(&self, headers: &HeaderMap, id: &str) -> Result<String, Response> {
        match self.who(headers)? {
            Who::Device(me) if me == id => Ok(me),
            _ => Err(fail(StatusCode::FORBIDDEN, "own only")),
        }
    }

    fn emit(&self, kind: &str, id: &str) { let _ = self.events.send(json!({"kind": kind, "id": id}).to_string()); }

    /// The computer that invited phone `id` has mail from it.
    fn emit_mail(&self, id: &str, to: &str) { let _ = self.events.send(json!({"kind": "mail", "id": id, "to": to}).to_string()); }

    /// Who may use mailbox `id`: the phone holding its token, or the computer that invited it. Any other phone's
    /// token is refused, and a token the hub does not know is 401, so a phone removed reads as removed.
    fn mail_side(&self, headers: &HeaderMap, id: &str) -> Result<(Side, String), Response> {
        let token = headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim).unwrap_or("");
        if token.is_empty() { return Err(fail(StatusCode::UNAUTHORIZED, "a bearer token is needed")); }
        let h = sha_hex(token.as_bytes());
        let db = self.lock();
        // a phone whose computer is gone is gone too
        let row: Option<(String, Option<String>, i64)> = db.query_row("select p.device, p.token_hash, p.last_seen from phones p join devices d on d.id = p.device where p.id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional().map_err(internal)?;
        if let Some((device, Some(th), seen)) = &row {
            if *th == h {
                if (now_ms() - seen).abs() >= SEEN_EVERY_MS { db.execute("update phones set last_seen = ? where id = ?", params![now_ms(), id]).map_err(internal)?; }
                return Ok((Side::Phone, device.clone()));
            }
        }
        if db.query_row("select 1 from phones p join devices d on d.id = p.device where p.token_hash = ?", [&h], |_| Ok(())).optional().map_err(internal)?.is_some() { return Err(fail(StatusCode::FORBIDDEN, "own mailbox only")); }
        let dev: Option<String> = db.query_row("select id from devices where token_hash = ?", [&h], |r| r.get(0)).optional().map_err(internal)?;
        let Some(dev) = dev else { return Err(fail(StatusCode::UNAUTHORIZED, "unknown token")) };
        match row {
            None => Err(fail(StatusCode::NOT_FOUND, "no such phone")),
            Some((device, ..)) if device != dev => Err(fail(StatusCode::FORBIDDEN, "only the computer that invited this phone")),
            Some((device, ..)) => Ok((Side::Computer, device)),
        }
    }

    /// A join attempt is let in only while the minute's budget lasts, and counted as it is let in, so attempts at
    /// once cannot all pass before any is counted; one that succeeds gives its place back to the minute it was let in
    /// (`join_ok` with what this returned), never to a later one.
    fn join_admit(&self, from: &str) -> Result<u64, Response> {
        let mut f = self.join_fails.lock().unwrap_or_else(|e| e.into_inner());
        if minute_over(f.began) { *f = Attempts { began: Some(Instant::now()), minute: f.minute + 1, ..Default::default() }; }
        // only an attempt let in is remembered, so the addresses held are at most as many as those
        if f.all >= JOIN_FAILS_A_MINUTE_ALL || f.by.get(from).is_some_and(|n| *n >= JOIN_FAILS_A_MINUTE) {
            return Err(fail(StatusCode::TOO_MANY_REQUESTS, "too many wrong attempts; try again in a minute"));
        }
        f.all += 1;
        *f.by.entry(from.into()).or_default() += 1;
        Ok(f.minute)
    }

    fn join_ok(&self, minute: u64, from: &str) {
        let mut f = self.join_fails.lock().unwrap_or_else(|e| e.into_inner());
        if f.minute != minute { return; }
        f.all = f.all.saturating_sub(1);
        if let Some(n) = f.by.get_mut(from) { *n = n.saturating_sub(1); }
    }

    fn device_list(&self, db: &Connection) -> rusqlite::Result<Vec<Value>> {
        let mut st = db.prepare("select d.record, d.last_seen, coalesce((select max(to_seq) from chunks c where c.origin = d.id), 0) from devices d order by d.joined_at")?;
        let rows = st.query_map([], |r| {
            let (rec, seen, seq): (String, i64, i64) = (r.get(0)?, r.get(1)?, r.get(2)?);
            let mut v: Value = serde_json::from_str(&rec).unwrap_or(Value::Null);
            v["last_seen"] = json!(seen);
            v["last_seq"] = json!(seq);
            Ok(v)
        })?;
        rows.collect()
    }

    /// Computer `id` is on the hub from here on, under `token`: every device known, itself included.
    fn admit(&self, db: &Connection, id: &str, record: &Value, token: &str) -> rusqlite::Result<Vec<Value>> {
        db.execute("insert into devices(id, record, token_hash, joined_at, last_seen) values(?, ?, ?, ?, ?) on conflict(id) do update set record = excluded.record, token_hash = excluded.token_hash, last_seen = excluded.last_seen",
            params![id, record.to_string(), sha_hex(token.as_bytes()), now_ms(), now_ms()])?;
        self.device_list(db)
    }

    fn blobs(&self, origin: &str) -> PathBuf { blob_dir(&self.cfg.data_dir, origin) }

    /// Drop an origin's oldest transcripts until they fit its quota (what they take here, not what the sender says
    /// they hold); the newest one always stays. The computer still has them: only the copy others open is gone.
    fn retain_transcripts(&self, db: &Connection, origin: &str) -> rusqlite::Result<()> {
        let cap = (self.cfg.retain_mb.max(TRANSCRIPTS_MIN_MB) * MB) as i64;
        loop {
            let (n, total): (i64, i64) = db.query_row("select count(*), coalesce(sum(stored), 0) from transcripts where origin = ?", [origin], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if n <= 1 || total <= cap { return Ok(()); }
            let key: String = db.query_row("select key from transcripts where origin = ? order by at, rowid limit 1", [origin], |r| r.get(0))?;
            db.execute("delete from transcripts where origin = ? and key = ?", params![origin, key])?;
            let _ = std::fs::remove_file(transcript_path(self, origin, &key));
        }
    }

    /// Drop an origin's oldest chunks until it holds at most `retain_mb`; the newest one always stays.
    fn retain(&self, db: &Connection, origin: &str) -> rusqlite::Result<()> {
        let cap = (self.cfg.retain_mb * MB) as i64;
        loop {
            let (n, total): (i64, i64) = db.query_row("select count(*), coalesce(sum(bytes), 0) from chunks where origin = ?", [origin], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if n <= 1 || total <= cap { return Ok(()); }
            let file: String = db.query_row("select file from chunks where origin = ? order by at, to_seq limit 1", [origin], |r| r.get(0))?;
            db.execute("delete from chunks where origin = ? and file = ?", params![origin, file])?;
            let _ = std::fs::remove_file(self.blobs(origin).join(&file));
        }
    }
}

/// A code does not take over a computer already here: its key must be the one the hub holds, and the record newer
/// than the one held, since that one is readable by every computer on the hub and could be sent again.
fn known_ok(known: Option<&str>, record: &Value) -> bool {
    let Some(k) = known.and_then(|k| serde_json::from_str::<Value>(k).ok()) else { return known.is_none() };
    k["pubkey"] == record["pubkey"] && record["updated_at"].as_i64().unwrap_or(0) > k["updated_at"].as_i64().unwrap_or(0)
}

#[derive(Deserialize)]
struct JoinBody {
    code: Option<String>,
    admin_token: Option<String>,
    device: Value,
}

/// With the admin token: mint a token for the record's id and answer with every device known. A second join by the
/// same computer replaces its token. Every other computer comes in by the door.
async fn join(State(hub): St, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(body): Json<JoinBody>) -> Reply {
    let (id, record) = checked_record(&body.device)?;
    let from = client(peer, &headers);
    // the right admin token, when it cannot be guessed, waits for nobody's wrong attempts
    let admin = body.admin_token.as_deref().is_some_and(|t| sha_hex(t.as_bytes()) == hub.admin_hash);
    let counted = if admin && hub.strong_admin() { None } else { Some(hub.join_admit(&from)?) };
    if !admin {
        // versions up to 1.28 send the code itself
        if body.code.is_some() && body.admin_token.is_none() { return Err(fail(StatusCode::GONE, UPDATE)); }
        return Err(fail(StatusCode::UNAUTHORIZED, "wrong admin token"));
    }
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(internal)?;
    let token = hex::encode(raw);
    let devices = hub.admit(&hub.lock(), &id, &record, &token).map_err(internal)?;
    if let Some(minute) = counted { hub.join_ok(minute, &from); }
    hub.emit("device", &id);
    Ok(Json(json!({"token": token, "devices": devices})).into_response())
}

const UPDATE: &str = "computers now join with an approval: update Harness Manager on this computer, then try again";

/// What versions up to 1.28 call for a code.
async fn old_invite() -> Response { fail(StatusCode::GONE, UPDATE) }

/// Six digits no live phone invite holds, in a bounded number of draws: the database lock is held meanwhile.
fn fresh_code(db: &Connection, mut draw: impl FnMut() -> Result<u32, Response>) -> Result<String, Response> {
    let now = now_ms();
    for _ in 0..100 {
        let c = format!("{:06}", draw()? % 1_000_000);
        let taken = db.query_row("select exists(select 1 from phones where code = ?1 and token_hash is null and expires_at > ?2)",
            params![c, now], |r| r.get::<_, bool>(0)).map_err(internal)?;
        if !taken { return Ok(c); }
    }
    Err(fail(StatusCode::SERVICE_UNAVAILABLE, "too many phone invites are open; try again in a few minutes"))
}

fn draw() -> Result<u32, Response> { getrandom::u32().map_err(internal) }

async fn devices(State(hub): St, headers: HeaderMap) -> Reply {
    hub.who(&headers)?;
    let list = hub.device_list(&hub.lock()).map_err(internal)?;
    Ok(Json(Value::Array(list)).into_response())
}

async fn put_device(State(hub): St, headers: HeaderMap, Path(id): Path<String>, Json(v): Json<Value>) -> Reply {
    hub.own(&headers, &id)?;
    let (rid, record) = checked_record(&v)?;
    if rid != id { return Err(fail(StatusCode::BAD_REQUEST, "the record's id is not the path's")); }
    hub.lock().execute("update devices set record = ? where id = ?", params![record.to_string(), id]).map_err(internal)?;
    hub.emit("device", &id);
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Forget a computer: its token, record, chunks, presence, transcripts, addresses and the phones it invited. Own, or
/// the admin.
async fn delete_device(State(hub): St, headers: HeaderMap, Path(id): Path<String>) -> Reply {
    if !safe_name(&id) { return Err(fail(StatusCode::BAD_REQUEST, "not a computer's id")); }
    match hub.who(&headers)? {
        Who::Admin => {}
        Who::Device(me) if me == id => {}
        _ => return Err(fail(StatusCode::FORBIDDEN, "own only, or the admin")),
    }
    let mut db = hub.lock();
    // one transaction: a hub stopping half way never leaves its phones' tokens behind it
    let tx = db.transaction().map_err(internal)?;
    for t in ["devices", "presence", "rendezvous", "vaults", "accounts"] { tx.execute(&format!("delete from {t} where id = ?"), [&id]).map_err(internal)?; }
    for t in ["chunks", "transcripts"] { tx.execute(&format!("delete from {t} where origin = ?"), [&id]).map_err(internal)?; }
    // the phones it invited go with it: no other computer may read their mailboxes
    tx.execute("delete from mail where phone in (select id from phones where device = ?)", [&id]).map_err(internal)?;
    tx.execute("delete from phones where device = ?", [&id]).map_err(internal)?;
    tx.commit().map_err(internal)?;
    let _ = std::fs::remove_dir_all(hub.blobs(&id));
    drop(db);
    hub.emit("device", &id);
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// The owner starts the hub over: every computer, phone and byte on it goes. The admin token only.
async fn start_over(State(hub): St, headers: HeaderMap) -> Reply {
    let Who::Admin = hub.who(&headers)? else { return Err(fail(StatusCode::FORBIDDEN, "the admin token is needed")) };
    // before the database's lock: an approval takes the two in this order
    door::shut(&hub);
    let mut db = hub.lock();
    let ids: Vec<String> = db.prepare("select id from devices").and_then(|mut st| st.query_map([], |r| r.get(0))?.collect()).map_err(internal)?;
    let tx = db.transaction().map_err(internal)?;
    for t in ["devices", "presence", "rendezvous", "vaults", "accounts", "chunks", "transcripts", "mail", "phones"] { tx.execute(&format!("delete from {t}"), []).map_err(internal)?; }
    tx.commit().map_err(internal)?;
    // under the lock, so nothing a computer sends after joining again is caught by it
    std::fs::remove_dir_all(hub.cfg.data_dir.join("blobs")).and_then(|()| std::fs::create_dir_all(hub.cfg.data_dir.join("blobs"))).map_err(internal)?;
    drop(db);
    for id in ids { hub.emit("device", &id); }
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
struct Since { since: Option<i64> }

/// An origin's chunks after `since`, of its record's incarnation (an older incarnation's chunks stay until
/// retention drops them, but are not listed).
async fn chunks(State(hub): St, headers: HeaderMap, Path(origin): Path<String>, Query(q): Query<Since>) -> Reply {
    hub.who(&headers)?;
    let db = hub.lock();
    let rec: Option<String> = db.query_row("select record from devices where id = ?", [&origin], |r| r.get(0)).optional().map_err(internal)?;
    let Some(rec) = rec else { return Err(fail(StatusCode::NOT_FOUND, "unknown origin")) };
    let inc = serde_json::from_str::<Value>(&rec).ok().and_then(|v| v["incarnation"].as_str().map(String::from)).unwrap_or_default();
    let mut st = db.prepare("select file, from_seq, to_seq, sha256, sig, bytes from chunks where origin = ? and incarnation = ? and to_seq > ? order by from_seq").map_err(internal)?;
    let list: Vec<Value> = st.query_map(params![origin, inc, q.since.unwrap_or(0)], |r| {
        Ok(json!({"file": r.get::<_, String>(0)?, "from": r.get::<_, i64>(1)?, "to": r.get::<_, i64>(2)?, "sha256": r.get::<_, String>(3)?, "sig": r.get::<_, String>(4)?, "bytes": r.get::<_, i64>(5)?, "enc": true}))
    }).map_err(internal)?.collect::<rusqlite::Result<_>>().map_err(internal)?;
    Ok(Json(json!({"origin": origin, "incarnation": inc, "chunks": list})).into_response())
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str, Response> {
    headers.get(name).and_then(|v| v.to_str().ok()).filter(|s| !s.is_empty()).ok_or_else(|| fail(StatusCode::BAD_REQUEST, format!("header {name} is needed")))
}

/// `<incarnation>-<from>-<to>.<ext>`: the incarnation in the name, else the origin's current one.
fn incarnation_of(file: &str, db: &Connection, origin: &str) -> String {
    let stem = file.split('.').next().unwrap_or("");
    let mut parts = stem.rsplitn(3, '-');
    if let (Some(to), Some(from), Some(inc)) = (parts.next(), parts.next(), parts.next()) {
        if to.parse::<i64>().is_ok() && from.parse::<i64>().is_ok() && !inc.is_empty() { return inc.to_string(); }
    }
    db.query_row("select record from devices where id = ?", [origin], |r| r.get::<_, String>(0)).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v["incarnation"].as_str().map(String::from)).unwrap_or_default()
}

async fn put_chunk(State(hub): St, headers: HeaderMap, Path((origin, file)): Path<(String, String)>, body: Bytes) -> Reply {
    hub.own(&headers, &origin)?;
    if !safe_name(&file) { return Err(fail(StatusCode::BAD_REQUEST, "bad chunk name")); }
    let from: i64 = header(&headers, "x-from")?.parse().map_err(|_| fail(StatusCode::BAD_REQUEST, "X-From is not a number"))?;
    let to: i64 = header(&headers, "x-to")?.parse().map_err(|_| fail(StatusCode::BAD_REQUEST, "X-To is not a number"))?;
    let sha = header(&headers, "x-sha256")?.to_string();
    let sig = header(&headers, "x-sig")?.to_string();
    let n = body.len() as i64;
    let blob = stage(hub.blobs(&origin).join(&file), body).await?;
    after_auth(&hub).await;
    let db = hub.lock();
    still(&db, &origin, &Hub::token_hash(&headers))?;
    let inc = incarnation_of(&file, &db, &origin);
    blob.keep()?;
    db.execute("insert or replace into chunks(origin, file, incarnation, from_seq, to_seq, sha256, sig, bytes, at) values(?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![origin, file, inc, from, to, sha, sig, n, now_ms()]).map_err(internal)?;
    hub.retain(&db, &origin).map_err(internal)?;
    drop(db);
    hub.emit("chunks", &origin);
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn chunk(State(hub): St, headers: HeaderMap, Path((origin, file)): Path<(String, String)>) -> Reply {
    hub.who(&headers)?;
    if !safe_name(&origin) || !safe_name(&file) { return Err(fail(StatusCode::BAD_REQUEST, "bad name")); }
    match std::fs::File::open(hub.blobs(&origin).join(&file)) {
        Ok(f) => Ok(read_all(f).await?.into_response()),
        Err(_) => Err(fail(StatusCode::NOT_FOUND, "no such chunk")),
    }
}

async fn put_presence(State(hub): St, headers: HeaderMap, body: Bytes) -> Reply {
    let Who::Device(id) = hub.who(&headers)? else { return Err(fail(StatusCode::FORBIDDEN, "a computer's token is needed")) };
    hub.lock().execute("insert or replace into presence(id, at, blob) values(?, ?, ?)", params![id, now_ms(), body.as_ref()]).map_err(internal)?;
    hub.emit("presence", &id);
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `{<id>: {at, blob}}`, the blob as base64 of the encrypted bytes put.
/// A computer's key vault, sealed by it with the vault key: one slot each, so no computer overwrites another's.
async fn put_vault(State(hub): St, headers: HeaderMap, body: Bytes) -> Reply { put_slot(&hub, &headers, &body, "vaults", "vault").await }
async fn vaults(State(hub): St, headers: HeaderMap) -> Reply { slots(&hub, &headers, "vaults") }
/// The accounts a computer shares, sealed by it with the ring key: one slot each, as the vault.
async fn put_accounts(State(hub): St, headers: HeaderMap, body: Bytes) -> Reply { put_slot(&hub, &headers, &body, "accounts", "accounts").await }
async fn accounts(State(hub): St, headers: HeaderMap) -> Reply { slots(&hub, &headers, "accounts") }

/// A computer's own slot in `table` (one of the fixed names above), and the event `kind` that says it changed.
async fn put_slot(hub: &Arc<Hub>, headers: &HeaderMap, body: &Bytes, table: &str, kind: &str) -> Reply {
    let Who::Device(id) = hub.who(headers)? else { return Err(fail(StatusCode::FORBIDDEN, "a computer's token is needed")) };
    after_auth(hub).await;
    // only while the computer is still on the hub under the token this write showed: one that authenticated before its
    // deletion (or before it joined again) never brings a slot back
    let n = hub.lock().execute(&format!("insert or replace into {table}(id, at, blob) select ?1, ?2, ?3 where exists (select 1 from devices where id = ?1 and token_hash = ?4)"),
        params![id, now_ms(), body.as_ref(), Hub::token_hash(headers)]).map_err(internal)?;
    if n == 0 { return Err(fail(StatusCode::UNAUTHORIZED, "unknown token")); }
    hub.emit(kind, &id);
    Ok(StatusCode::NO_CONTENT.into_response())
}
fn slots(hub: &Arc<Hub>, headers: &HeaderMap, table: &str) -> Reply {
    hub.who(headers)?;
    let db = hub.lock();
    let mut st = db.prepare(&format!("select id, at, blob from {table}")).map_err(internal)?;
    let mut out = serde_json::Map::new();
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?))).map_err(internal)? {
        let (id, at, blob) = r.map_err(internal)?;
        out.insert(id, json!({"at": at, "blob": b64(&blob)}));
    }
    Ok(Json(Value::Object(out)).into_response())
}
async fn presence(State(hub): St, headers: HeaderMap) -> Reply {
    hub.who(&headers)?;
    let db = hub.lock();
    let mut st = db.prepare("select id, at, blob from presence").map_err(internal)?;
    let mut out = serde_json::Map::new();
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?))).map_err(internal)? {
        let (id, at, blob) = r.map_err(internal)?;
        out.insert(id, json!({"at": at, "blob": b64(&blob)}));
    }
    Ok(Json(Value::Object(out)).into_response())
}

fn transcript_path(hub: &Hub, origin: &str, key: &str) -> PathBuf { hub.blobs(origin).join("transcripts").join(sha_hex(key.as_bytes())) }

async fn put_transcript(State(hub): St, headers: HeaderMap, Path((origin, key)): Path<(String, String)>, body: Bytes) -> Reply {
    hub.own(&headers, &origin)?;
    let sha = header(&headers, "x-sha256")?.to_string();
    let bytes: i64 = header(&headers, "x-bytes")?.parse().map_err(|_| fail(StatusCode::BAD_REQUEST, "X-Bytes is not a number"))?;
    let stored = body.len() as i64;
    let blob = stage(transcript_path(&hub, &origin, &key), body).await?;
    after_auth(&hub).await;
    let db = hub.lock();
    still(&db, &origin, &Hub::token_hash(&headers))?;
    blob.keep()?;
    db.execute("insert or replace into transcripts(origin, key, sha256, bytes, at, stored) values(?, ?, ?, ?, ?, ?)", params![origin, key, sha, bytes, now_ms(), stored]).map_err(internal)?;
    hub.retain_transcripts(&db, &origin).map_err(internal)?;
    // a computer's post (its messages for the others): they look at once
    if key == "hrm-mail" { hub.emit("post", &origin); }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn transcript(State(hub): St, headers: HeaderMap, Path((origin, key)): Path<(String, String)>) -> Reply {
    hub.who(&headers)?;
    // the file is opened under the lock, so it is the one its row describes, and read after it
    let found = {
        let db = hub.lock();
        let meta: Option<(String, i64)> = db.query_row("select sha256, bytes from transcripts where origin = ? and key = ?", params![origin, key], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(internal)?;
        meta.and_then(|m| std::fs::File::open(transcript_path(&hub, &origin, &key)).ok().map(|f| (m, f)))
    };
    let Some(((sha, bytes), file)) = found else { return Err(fail(StatusCode::NOT_FOUND, "no such transcript")) };
    let body = read_all(file).await?;
    Ok(([("x-sha256", sha), ("x-bytes", bytes.to_string())], body).into_response())
}

async fn delete_transcript(State(hub): St, headers: HeaderMap, Path((origin, key)): Path<(String, String)>) -> Reply {
    hub.own(&headers, &origin)?;
    hub.lock().execute("delete from transcripts where origin = ? and key = ?", params![origin, key]).map_err(internal)?;
    let _ = std::fs::remove_file(transcript_path(&hub, &origin, &key));
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
struct Addresses { addresses: Vec<String> }

async fn put_rendezvous(State(hub): St, headers: HeaderMap, Json(a): Json<Addresses>) -> Reply {
    let Who::Device(id) = hub.who(&headers)? else { return Err(fail(StatusCode::FORBIDDEN, "a computer's token is needed")) };
    hub.lock().execute("insert or replace into rendezvous(id, addresses, at) values(?, ?, ?)", params![id, json!(a.addresses).to_string(), now_ms()]).map_err(internal)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn rendezvous(State(hub): St, headers: HeaderMap) -> Reply {
    hub.who(&headers)?;
    let db = hub.lock();
    let mut st = db.prepare("select id, addresses, at from rendezvous").map_err(internal)?;
    let mut out = serde_json::Map::new();
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))).map_err(internal)? {
        let (id, addrs, at) = r.map_err(internal)?;
        out.insert(id, json!({"addresses": serde_json::from_str::<Value>(&addrs).unwrap_or(json!([])), "at": at}));
    }
    Ok(Json(Value::Object(out)).into_response())
}

/// One text message per change: `{kind: "presence" | "chunks" | "device", id}`.
async fn events(State(hub): St, headers: HeaderMap, ws: WebSocketUpgrade) -> Reply {
    // listening starts before the token is checked: a computer removed in between is heard of by `pump`
    let rx = hub.events.subscribe();
    let me = match hub.who(&headers)? { Who::Device(id) => Some((id, Hub::token_hash(&headers))), Who::Admin => None };
    Ok(ws.on_upgrade(move |socket| pump(socket, rx, hub, me)))
}

/// `me`: the computer listening and the hash of the token it showed. Once it is removed, or joined again under
/// another token, it hears nothing more and the socket closes.
async fn pump(mut socket: WebSocket, mut rx: broadcast::Receiver<String>, hub: Arc<Hub>, me: Option<(String, String)>) {
    let gone = |msg: Option<&str>| me.as_ref().is_some_and(|(id, token)| {
        // only a change of this computer's own record can mean that, or messages missed
        let about_me = msg.is_none_or(|m| serde_json::from_str::<Value>(m).is_ok_and(|v| v["kind"] == "device" && v["id"] == id.as_str()));
        about_me && still(&hub.lock(), id, token).is_err()
    });
    loop {
        tokio::select! {
            ev = rx.recv() => match ev {
                Ok(msg) => {
                    if gone(Some(&msg)) { let _ = socket.send(Message::Close(None)).await; return; }
                    if socket.send(Message::Text(msg.into())).await.is_err() { return; }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => { if gone(None) { return; } }
                Err(_) => return,
            },
            in_ = socket.recv() => match in_ {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                _ => {}
            },
        }
    }
}

// ---------- phones: an invite, its redemption, the mailbox ----------

/// A joined computer invites a phone: a one-use six-digit code (ten minutes) and the phone's id on this hub, whose
/// mailbox the code opens. The code alone grants nothing on the computer: the owner still approves the phone.
async fn phone_invite(State(hub): St, headers: HeaderMap) -> Reply {
    let Who::Device(device) = hub.who(&headers)? else { return Err(fail(StatusCode::FORBIDDEN, "a computer's token is needed")) };
    after_auth(&hub).await;
    let db = hub.lock();
    db.execute("delete from phones where token_hash is null and expires_at < ?", [now_ms()]).map_err(internal)?;
    let open: i64 = db.query_row("select count(*) from phones where device = ? and token_hash is null", [&device], |r| r.get(0)).map_err(internal)?;
    // a computer shows one invite at a time: its oldest, one it could not cancel (stopped by Ctrl+C), makes room
    if open >= INVITES_OPEN {
        db.execute("delete from phones where id = (select id from phones where device = ? and token_hash is null order by expires_at limit 1)", [&device]).map_err(internal)?;
    }
    db.execute("delete from mail where phone not in (select id from phones)", []).map_err(internal)?;
    let code = fresh_code(&db, draw)?;
    let mut raw = [0u8; 16];
    getrandom::fill(&mut raw).map_err(internal)?;
    let id = format!("ph-{}", hex::encode(raw));
    let expires_at = now_ms() + INVITE_MS;
    // under the same lock as the check: a computer deleted (or joined again) since it authenticated invites nobody
    let n = db.execute("insert into phones(id, device, code, expires_at) select ?1, ?2, ?3, ?4 where exists (select 1 from devices where id = ?2 and token_hash = ?5)",
        params![id, device, code, expires_at, Hub::token_hash(&headers)]).map_err(internal)?;
    if n == 0 { return Err(fail(StatusCode::UNAUTHORIZED, "unknown token")); }
    Ok(Json(json!({"code": code, "phone_id": id, "expires_at": expires_at})).into_response())
}

#[derive(Deserialize)]
struct PhoneJoin { code: String }

/// A phone redeems its code, once: a token for its own mailbox, and the computer that invited it. Wrong codes count
/// with the computers' wrong joins.
async fn phone_join(State(hub): St, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(body): Json<PhoneJoin>) -> Reply {
    let from = client(peer, &headers);
    let minute = hub.join_admit(&from)?;
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(internal)?;
    let token = hex::encode(raw);
    let db = hub.lock();
    let row: Option<(String, String, i64)> = db.query_row("update phones set token_hash = ?1, joined_at = ?2, last_seen = ?2 where code = ?3 and token_hash is null and expires_at > ?2 returning id, device, expires_at",
        params![sha_hex(token.as_bytes()), now_ms(), body.code.trim()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional().map_err(internal)?;
    let Some((id, device, expires_at)) = row else { return Err(fail(StatusCode::UNAUTHORIZED, "the code is wrong, used or expired")) };
    hub.join_ok(minute, &from);
    let name = db.query_row("select record from devices where id = ?", [&device], |r| r.get::<_, String>(0)).ok()
        .and_then(|r| serde_json::from_str::<Value>(&r).ok()).and_then(|v| v["name"].as_str().map(String::from)).unwrap_or_default();
    drop(db);
    hub.emit_mail(&id, &device);
    Ok(Json(json!({"phone_id": id, "token": token, "computer": {"id": device, "name": name}, "expires_at": expires_at})).into_response())
}

/// Forget a phone: its token and its mailbox. The computer that invited it, or the admin.
async fn delete_phone(State(hub): St, headers: HeaderMap, Path(id): Path<String>) -> Reply {
    let who = hub.who(&headers)?;
    let db = hub.lock();
    let device: Option<String> = db.query_row("select device from phones where id = ?", [&id], |r| r.get(0)).optional().map_err(internal)?;
    match (who, device) {
        (_, None) => return Err(fail(StatusCode::NOT_FOUND, "no such phone")),
        (Who::Device(me), Some(d)) if me != d => return Err(fail(StatusCode::FORBIDDEN, "only the computer that invited this phone, or the admin")),
        _ => {}
    }
    db.execute("delete from phones where id = ?", [&id]).map_err(internal)?;
    db.execute("delete from mail where phone = ?", [&id]).map_err(internal)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `up` (the phone writes) or `down` (the computer writes).
fn dir_of(dir: &str) -> Result<&'static str, Response> {
    match dir { "up" => Ok("up"), "down" => Ok("down"), _ => Err(fail(StatusCode::NOT_FOUND, "a mailbox is up or down")) }
}

/// A message in: numbered above every one before it in that direction (a number is never used twice, even after the
/// message it held expired), 1 byte to `MAIL_MAX`. The week's expiry and the direction's caps are applied here.
async fn put_mail(State(hub): St, headers: HeaderMap, Path((id, dir, seq)): Path<(String, String, i64)>, body: Bytes) -> Reply {
    let dir = dir_of(&dir)?;
    let (side, device) = hub.mail_side(&headers, &id)?;
    if (dir == "up") != (side == Side::Phone) { return Err(fail(StatusCode::FORBIDDEN, if dir == "up" { "up is the phone's to write" } else { "down is the computer's to write" })); }
    if body.is_empty() { return Err(fail(StatusCode::BAD_REQUEST, "a message is not empty")); }
    if !(1..=MAX_SEQ).contains(&seq) { return Err(fail(StatusCode::BAD_REQUEST, format!("a message is numbered 1 to {MAX_SEQ}"))); }
    let now = now_ms();
    let mut db = hub.lock();
    let tx = db.transaction().map_err(internal)?;
    let max: i64 = tx.query_row(&format!("select {dir}_max from phones where id = ?"), [&id], |r| r.get(0)).map_err(internal)?;
    if seq <= max { return Err((StatusCode::CONFLICT, Json(json!({"error": format!("the next message is numbered above {max}"), "max": max}))).into_response()); }
    tx.execute("insert into mail(phone, dir, seq, at, bytes, body) values(?, ?, ?, ?, ?, ?)", params![id, dir, seq, now, body.len() as i64, body.as_ref()]).map_err(internal)?;
    tx.execute(&format!("update phones set {dir}_max = ? where id = ?"), params![seq, id]).map_err(internal)?;
    tx.execute("delete from mail where at < ?", [now - MAIL_KEPT_MS]).map_err(internal)?;
    loop {
        let (n, total): (i64, i64) = tx.query_row("select count(*), coalesce(sum(bytes), 0) from mail where phone = ? and dir = ?", params![id, dir], |r| Ok((r.get(0)?, r.get(1)?))).map_err(internal)?;
        if n <= 1 || (total <= MAILBOX_MAX && n <= MAILBOX_ROWS) { break; }
        tx.execute("delete from mail where phone = ?1 and dir = ?2 and seq = (select min(seq) from mail where phone = ?1 and dir = ?2)", params![id, dir]).map_err(internal)?;
    }
    tx.commit().map_err(internal)?;
    drop(db);
    if dir == "up" { hub.emit_mail(&id, &device); }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn mail(State(hub): St, headers: HeaderMap, Path((id, dir, seq)): Path<(String, String, i64)>) -> Reply {
    let dir = dir_of(&dir)?;
    hub.mail_side(&headers, &id)?;
    let row: Option<(i64, Vec<u8>)> = hub.lock().query_row("select at, body from mail where phone = ? and dir = ? and seq = ? and at >= ?", params![id, dir, seq, now_ms() - MAIL_KEPT_MS],
        |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(internal)?;
    let Some((at, body)) = row else { return Err(fail(StatusCode::NOT_FOUND, "no such message")) };
    Ok(([("x-at", at.to_string())], body).into_response())
}

#[derive(Deserialize)]
struct After { after: Option<i64>, limit: Option<i64> }

/// `{max, mail: [{seq, bytes, at}], more}`: the messages kept in one direction after `after`, the first `limit` of
/// them (at most 100), and the highest number used; `more` when the page did not hold them all.
async fn mail_list(State(hub): St, headers: HeaderMap, Path((id, dir)): Path<(String, String)>, Query(q): Query<After>) -> Reply {
    let dir = dir_of(&dir)?;
    hub.mail_side(&headers, &id)?;
    let db = hub.lock();
    let max: i64 = db.query_row(&format!("select {dir}_max from phones where id = ?"), [&id], |r| r.get(0)).map_err(internal)?;
    let limit = q.limit.unwrap_or(LIST_PAGE).clamp(1, LIST_PAGE);
    let mut st = db.prepare("select seq, bytes, at from mail where phone = ? and dir = ? and seq > ? and at >= ? order by seq limit ?").map_err(internal)?;
    let mut list: Vec<Value> = st.query_map(params![id, dir, q.after.unwrap_or(0), now_ms() - MAIL_KEPT_MS, limit + 1], |r| Ok(json!({"seq": r.get::<_, i64>(0)?, "bytes": r.get::<_, i64>(1)?, "at": r.get::<_, i64>(2)?})))
        .map_err(internal)?.collect::<rusqlite::Result<_>>().map_err(internal)?;
    let more = list.len() as i64 > limit;
    list.truncate(limit as usize);
    Ok(Json(json!({"max": max, "mail": list, "more": more})).into_response())
}

#[cfg(test)]
mod tests;
