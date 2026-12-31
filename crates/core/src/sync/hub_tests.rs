//! Two or three computers in temp folders against a hub in this process. `fake::start` stands in for the hub
//! crate's `hub::serve(Config) -> (SocketAddr, Handle)` with the contract's routes and shapes, in memory; when
//! `crates/hub` is in the workspace, `start_hub` below is the one function to point at it.

use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::*;
use crate::model::{SessionMeta, UsageRow};
use crate::pricing::Prices;
use crate::sync::peer::identity;

mod fake {
    use super::*;
    use axum::extract::ws::{Message, WebSocketUpgrade};
    use axum::extract::{Path, Query, State};
    use axum::http::{HeaderMap, StatusCode};
    use axum::response::{IntoResponse, Response};
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use base64::Engine;

    pub struct Hub {
        admin: String,
        tokens: Mutex<HashMap<String, String>>,
        pub devices: Mutex<BTreeMap<String, Value>>,
        pub chunks: Mutex<HashMap<String, Vec<Value>>>,
        pub blobs: Mutex<HashMap<String, Vec<u8>>>,
        pub presence: Mutex<HashMap<String, (i64, String)>>,
        pub vaults: Mutex<HashMap<String, (i64, String)>>,
        pub accounts: Mutex<HashMap<String, (i64, String)>>,
        pub transcripts: Mutex<HashMap<String, Vec<u8>>>,
        /// What was read, in order: "accounts", or the computer whose chunk it was.
        pub reads: Mutex<Vec<String>>,
        rendezvous: Mutex<HashMap<String, Value>>,
        pub events: tokio::sync::broadcast::Sender<String>,
        pub handle: axum_server::Handle<SocketAddr>,
    }

    type S = State<Arc<Hub>>;

    fn who(s: &Hub, h: &HeaderMap) -> Result<String, StatusCode> {
        let t = h.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or("");
        s.tokens.lock().unwrap().get(t).cloned().ok_or(StatusCode::UNAUTHORIZED)
    }

    fn emit(s: &Hub, kind: &str, id: &str) { let _ = s.events.send(json!({"kind": kind, "id": id}).to_string()); }

    async fn join(State(s): S, Json(a): Json<Value>) -> Response {
        let ok = a["admin_token"].as_str() == Some(&s.admin);
        if !ok { return (StatusCode::FORBIDDEN, Json(json!({"error": "the code or token is not known"}))).into_response(); }
        let Some(id) = a["device"]["id"].as_str().map(String::from) else { return StatusCode::BAD_REQUEST.into_response() };
        let token = crate::util::uuid4();
        s.tokens.lock().unwrap().insert(token.clone(), id.clone());
        s.devices.lock().unwrap().insert(id.clone(), a["device"].clone());
        emit(&s, "device", &id);
        Json(json!({"token": token, "devices": s.devices.lock().unwrap().values().cloned().collect::<Vec<_>>()})).into_response()
    }

    async fn devices(State(s): S, h: HeaderMap) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        let chunks = s.chunks.lock().unwrap();
        // the contract's "records with their last_seen and last_seq": the record under `device`, so its signature stands
        let v: Vec<Value> = s.devices.lock().unwrap().iter().map(|(id, d)| json!({"device": d, "last_seen": crate::util::now_ms(),
            "last_seq": chunks.get(id).and_then(|c| c.last()).and_then(|c| c["to"].as_i64()).unwrap_or(0)})).collect();
        Json(v).into_response()
    }

    async fn put_device(State(s): S, h: HeaderMap, Path(id): Path<String>, body: String) -> Response {
        if who(&s, &h).ok().as_deref() != Some(&id) { return StatusCode::FORBIDDEN.into_response(); }
        let Ok(v) = serde_json::from_str::<Value>(&body) else { return StatusCode::BAD_REQUEST.into_response() };
        s.devices.lock().unwrap().insert(id.clone(), v);
        emit(&s, "device", &id);
        StatusCode::OK.into_response()
    }

    async fn delete_device(State(s): S, h: HeaderMap, Path(id): Path<String>) -> Response {
        if who(&s, &h).ok().as_deref() != Some(&id) { return StatusCode::FORBIDDEN.into_response(); }
        s.devices.lock().unwrap().remove(&id);
        s.tokens.lock().unwrap().retain(|_, d| d != &id);
        StatusCode::OK.into_response()
    }

    #[derive(serde::Deserialize)]
    pub struct Since { since: Option<i64> }

    fn inc_of(file: &str) -> String { file.trim_end_matches(".jsonl").rsplitn(3, '-').last().unwrap_or("").to_string() }

    async fn chunks(State(s): S, h: HeaderMap, Path(origin): Path<String>, Query(q): Query<Since>) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        let all = s.chunks.lock().unwrap();
        let Some(list) = all.get(&origin) else { return StatusCode::NOT_FOUND.into_response() };
        let inc = list.last().map(|c| inc_of(c["file"].as_str().unwrap_or(""))).unwrap_or_default();
        let since = q.since.unwrap_or(0);
        let chunks: Vec<Value> = list.iter().filter(|c| inc_of(c["file"].as_str().unwrap_or("")) == inc && c["to"].as_i64().unwrap_or(0) > since).cloned().collect();
        Json(json!({"origin": origin, "incarnation": inc, "last_seq": list.last().and_then(|c| c["to"].as_i64()).unwrap_or(0), "chunks": chunks})).into_response()
    }

    async fn put_chunk(State(s): S, h: HeaderMap, Path((origin, file)): Path<(String, String)>, body: axum::body::Bytes) -> Response {
        if who(&s, &h).ok().as_deref() != Some(&origin) { return StatusCode::FORBIDDEN.into_response(); }
        let hv = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let entry = json!({"file": file, "from": hv("x-from").parse::<i64>().unwrap_or(0), "to": hv("x-to").parse::<i64>().unwrap_or(0), "sha256": hv("x-sha256"), "sig": hv("x-sig"), "bytes": body.len(), "enc": true});
        let mut all = s.chunks.lock().unwrap();
        let list = all.entry(origin.clone()).or_default();
        list.retain(|c| c["file"] != entry["file"]);
        list.push(entry);
        list.sort_by_key(|c| c["to"].as_i64().unwrap_or(0));
        s.blobs.lock().unwrap().insert(format!("{origin}/{file}"), body.to_vec());
        drop(all);
        emit(&s, "chunks", &origin);
        StatusCode::OK.into_response()
    }

    async fn chunk(State(s): S, h: HeaderMap, Path((origin, file)): Path<(String, String)>) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        s.reads.lock().unwrap().push(origin.clone());
        match s.blobs.lock().unwrap().get(&format!("{origin}/{file}")) { Some(b) => (StatusCode::OK, b.clone()).into_response(), None => StatusCode::NOT_FOUND.into_response() }
    }

    async fn put_presence(State(s): S, h: HeaderMap, body: axum::body::Bytes) -> Response {
        let Ok(id) = who(&s, &h) else { return StatusCode::UNAUTHORIZED.into_response() };
        s.presence.lock().unwrap().insert(id.clone(), (crate::util::now_ms(), base64::engine::general_purpose::STANDARD.encode(&body)));
        emit(&s, "presence", &id);
        StatusCode::OK.into_response()
    }

    async fn put_vault(State(s): S, h: HeaderMap, body: axum::body::Bytes) -> Response {
        let Ok(id) = who(&s, &h) else { return StatusCode::UNAUTHORIZED.into_response() };
        s.vaults.lock().unwrap().insert(id.clone(), (crate::util::now_ms(), base64::engine::general_purpose::STANDARD.encode(&body)));
        emit(&s, "vault", &id);
        StatusCode::NO_CONTENT.into_response()
    }

    async fn vaults(State(s): S, h: HeaderMap) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        let m: serde_json::Map<String, Value> = s.vaults.lock().unwrap().iter().map(|(id, (at, blob))| (id.clone(), json!({"at": at, "blob": blob}))).collect();
        Json(Value::Object(m)).into_response()
    }

    async fn put_accounts(State(s): S, h: HeaderMap, body: axum::body::Bytes) -> Response {
        let Ok(id) = who(&s, &h) else { return StatusCode::UNAUTHORIZED.into_response() };
        s.accounts.lock().unwrap().insert(id.clone(), (crate::util::now_ms(), base64::engine::general_purpose::STANDARD.encode(&body)));
        emit(&s, "accounts", &id);
        StatusCode::NO_CONTENT.into_response()
    }

    async fn accounts(State(s): S, h: HeaderMap) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        s.reads.lock().unwrap().push("accounts".into());
        let m: serde_json::Map<String, Value> = s.accounts.lock().unwrap().iter().map(|(id, (at, blob))| (id.clone(), json!({"at": at, "blob": blob}))).collect();
        Json(Value::Object(m)).into_response()
    }

    async fn presence(State(s): S, h: HeaderMap) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        let m: serde_json::Map<String, Value> = s.presence.lock().unwrap().iter().map(|(id, (at, blob))| (id.clone(), json!({"at": at, "blob": blob}))).collect();
        Json(Value::Object(m)).into_response()
    }

    async fn put_transcript(State(s): S, h: HeaderMap, Path((origin, key)): Path<(String, String)>, body: axum::body::Bytes) -> Response {
        if who(&s, &h).ok().as_deref() != Some(&origin) { return StatusCode::FORBIDDEN.into_response(); }
        s.transcripts.lock().unwrap().insert(format!("{origin}/{key}"), body.to_vec());
        StatusCode::OK.into_response()
    }

    async fn get_transcript(State(s): S, h: HeaderMap, Path((origin, key)): Path<(String, String)>) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        match s.transcripts.lock().unwrap().get(&format!("{origin}/{key}")) { Some(b) => (StatusCode::OK, b.clone()).into_response(), None => StatusCode::NOT_FOUND.into_response() }
    }

    async fn delete_transcript(State(s): S, h: HeaderMap, Path((origin, key)): Path<(String, String)>) -> Response {
        if who(&s, &h).ok().as_deref() != Some(&origin) { return StatusCode::FORBIDDEN.into_response(); }
        s.transcripts.lock().unwrap().remove(&format!("{origin}/{key}"));
        StatusCode::OK.into_response()
    }

    async fn rendezvous(State(s): S, h: HeaderMap) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        Json(Value::Object(s.rendezvous.lock().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect())).into_response()
    }

    async fn put_rendezvous(State(s): S, h: HeaderMap, Json(a): Json<Value>) -> Response {
        let Ok(id) = who(&s, &h) else { return StatusCode::UNAUTHORIZED.into_response() };
        s.rendezvous.lock().unwrap().insert(id, json!({"addresses": a["addresses"], "at": crate::util::now_ms()}));
        StatusCode::OK.into_response()
    }

    async fn events(State(s): S, h: HeaderMap, ws: WebSocketUpgrade) -> Response {
        if who(&s, &h).is_err() { return StatusCode::UNAUTHORIZED.into_response(); }
        let mut rx = s.events.subscribe();
        ws.on_upgrade(move |mut sock| async move {
            while let Ok(m) = rx.recv().await { if sock.send(Message::Text(m.into())).await.is_err() { break; } }
        }).into_response()
    }

    /// The hub on loopback at a free port, with its admin token.
    pub fn start(rt: &tokio::runtime::Handle, admin: &str) -> (SocketAddr, Arc<Hub>) {
        let (tx, _) = tokio::sync::broadcast::channel(64);
        let hub = Arc::new(Hub { admin: admin.into(), tokens: Mutex::new(HashMap::new()), devices: Mutex::new(BTreeMap::new()), chunks: Mutex::new(HashMap::new()),
            blobs: Mutex::new(HashMap::new()), presence: Mutex::new(HashMap::new()), vaults: Mutex::new(HashMap::new()), accounts: Mutex::new(HashMap::new()), transcripts: Mutex::new(HashMap::new()), reads: Mutex::new(vec![]), rendezvous: Mutex::new(HashMap::new()), events: tx, handle: axum_server::Handle::new() });
        let app = Router::new()
            .route("/v1/join", post(join))
            .route("/v1/devices", get(devices)).route("/v1/devices/{id}", axum::routing::put(put_device).delete(delete_device))
            .route("/v1/chunks/{origin}", get(chunks)).route("/v1/chunks/{origin}/{file}", axum::routing::put(put_chunk)).route("/v1/chunk/{origin}/{file}", get(chunk))
            .route("/v1/presence", get(presence).put(put_presence))
            .route("/v1/vault", get(vaults).put(put_vault))
            .route("/v1/accounts", get(accounts).put(put_accounts))
            .route("/v1/transcripts/{origin}/{*key}", get(get_transcript).put(put_transcript).delete(delete_transcript))
            .route("/v1/rendezvous", get(rendezvous).put(put_rendezvous))
            .route("/v1/events", get(events))
            .with_state(hub.clone());
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        let addr = l.local_addr().unwrap();
        let _in = rt.enter();
        let server = axum_server::from_tcp(l).unwrap().handle(hub.handle.clone());
        rt.spawn(async move { let _ = server.serve(app.into_make_service()).await; });
        (addr, hub)
    }
}

/// The hub for a test: the fake today; `hub::serve(hub::Config { data_dir, admin_token, bind, max_blob_mb, retain_mb })` once the crate is merged.
fn start_hub(rt: &tokio::runtime::Handle, admin: &str) -> (String, Arc<fake::Hub>) {
    let (addr, h) = fake::start(rt, admin);
    (format!("http://{addr}"), h)
}

struct Computer { ctx: Ctx }

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = crate::secrets::delete(&identity::target(&self.ctx.settings.device_id));
        for t in keys_of(&self.ctx) { let _ = crate::secrets::delete(&t); }
    }
}

fn computer(dir: &Path, name: &str) -> Computer {
    std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
    let data = dir.join(name);
    let mut ctx = Ctx::open_at(&data, &dir.join(format!("home-{name}"))).unwrap();
    ctx.settings.device_name = name.into();
    ctx.save_settings().unwrap();
    Computer { ctx: Ctx::open_at(&data, &dir.join(format!("home-{name}"))).unwrap() }
}

fn row(id: &str, ts: i64) -> UsageRow {
    UsageRow { request_id: id.into(), profile: "work".into(), harness: "claude".into(), ts, model: "claude-opus-5-5".into(), project: "C:\\p".into(),
        session_id: "s1".into(), input: 100, output: 10, cache_read: 50, cache_write: 0, ttft_ms: Some(900), gen_ms: None }
}

fn count(ctx: &Ctx, sql: &str) -> i64 { ctx.db.with(|c| Ok(c.query_row(sql, [], |r| r.get(0))?)).unwrap() }

fn peer<'a>(st: &'a Value, id: &str) -> &'a Value { st["peers"].as_array().unwrap().iter().find(|p| p["id"] == id).expect("peer in status") }

/// A joins with the admin token and makes the ring, B after it, with A's recovery key typed in (`door_tests` has B
/// approved by A).
fn joined(dir: &Path, url: &str) -> (Computer, Computer) {
    let (mut a, mut b) = (computer(dir, "A"), computer(dir, "B"));
    a.ctx = join(&a.ctx, url, "admin-secret").unwrap();
    b.ctx = join(&b.ctx, url, "admin-secret").unwrap();
    ring_enter(&b.ctx, &ring_show(&a.ctx).unwrap()).unwrap();
    (a, b)
}

fn runtime() -> tokio::runtime::Runtime { tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap() }

#[test]
fn the_ring_key_has_a_recovery_form_that_round_trips_and_seals_blobs() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    assert!(!has_ring(&a.ctx) && ring_key(&a.ctx).unwrap_err().to_string().contains("enter the recovery key"));
    let shown = ring_make(&a.ctx).unwrap();
    let groups: Vec<&str> = shown.split(' ').collect();
    assert_eq!(groups.len(), 8, "{shown}");
    assert!(groups.iter().all(|g| g.len() == 4 && g.chars().all(|c| c.is_ascii_uppercase() || ('2'..='7').contains(&c))), "{shown}");
    assert_eq!(status(&a.ctx)["ring_shown"], false, "made, not yet shown");
    assert_eq!(ring_show(&a.ctx).unwrap(), shown);
    assert_eq!(status(&a.ctx)["ring_shown"], true);
    // typed on B with dashes, lower case and the usual mistakes: the same key
    ring_enter(&b.ctx, &shown.to_lowercase().replace(' ', "-").replace('o', "0")).unwrap();
    assert_eq!(ring_key(&b.ctx).unwrap(), ring_key(&a.ctx).unwrap());
    assert!(ring_enter(&b.ctx, "ABCD").unwrap_err().to_string().contains("8 groups of 4"));
    let sealed = encrypt(&ring_key(&a.ctx).unwrap(), b"hello", b"").unwrap();
    assert_eq!(decrypt(&ring_key(&b.ctx).unwrap(), &sealed, b"").unwrap(), b"hello");
    let other = ring_key(&computer(t.path(), "C").ctx).err();
    assert!(other.is_some());
    let mut bad = sealed.clone();
    bad[20] ^= 1;
    assert!(decrypt(&ring_key(&a.ctx).unwrap(), &bad, b"").is_err());
    // the pairing payload carries it, and a computer without one takes it
    let c = computer(t.path(), "C");
    ring_adopt(&c.ctx, &ring_for_pairing(&a.ctx));
    assert_eq!(ring_key(&c.ctx).unwrap(), ring_key(&a.ctx).unwrap());
    assert_eq!(ring_for_pairing(&computer(t.path(), "D").ctx), Value::Null);
}

#[test]
fn two_computers_join_a_pushes_and_b_pulls_and_applies_once() {
    let rt = runtime();
    let (url, _hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (mut a, mut b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    // a wrong token is refused; the right one joins and switches the settings to the hub
    assert!(join(&a.ctx, &url, "wrong").is_err());
    assert_eq!(normalize_url(" hub.example.com/ ").unwrap(), "https://hub.example.com");
    assert!(normalize_url("ftp://hub.example.com").is_err());
    a.ctx = join(&a.ctx, &url, "admin-secret").unwrap();
    assert_eq!((a.ctx.settings.sync_mode.as_str(), a.ctx.settings.hub_url.as_str()), ("hub", url.as_str()));
    assert!(has_ring(&a.ctx), "the first computer makes the ring");
    let st = status(&a.ctx);
    assert_eq!((st["joined"].as_bool(), st["ring"].as_bool(), st["ring_shown"].as_bool(), st["devices"].as_i64()), (Some(true), Some(true), Some(false), Some(1)), "{st}");
    b.ctx = join(&b.ctx, &url, "admin-secret").unwrap();
    assert!(!has_ring(&b.ctx), "a second computer makes no ring of its own");
    // A's rows go up sealed; B cannot read without the ring and is told so
    let prices: Prices = [("claude-opus-5-5".to_string(), crate::pricing::Price { input: 10.0, output: 10.0, cache_read: 1.0, cache_write: 1.0 })].into_iter().collect();
    assert_eq!(a.ctx.db.insert_usage(&[row("claude:1", 1_000), row("claude:2", 2_000)], &prices).unwrap(), 2, "hub mode: the journal records");
    a.ctx.db.tag_set("project", "github.com/o/r", &["release".into()]).unwrap();
    let st = journal::round(&a.ctx).unwrap();
    assert_eq!((st["error"].as_str(), st["this"]["published_seq"].as_i64()), (None, Some(3)), "{st}");
    assert!(status(&a.ctx)["last_push"].is_i64());
    let blobs = _hub.blobs.lock().unwrap().clone();
    assert_eq!(blobs.len(), 1);
    assert!(!String::from_utf8_lossy(blobs.values().next().unwrap()).contains("claude:1"), "the hub holds ciphertext");
    let st = journal::round(&b.ctx).unwrap();
    assert!(st["error"].as_str().unwrap_or("").contains("enter the recovery key"), "{st}");
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 0);
    assert_eq!(st["hub"]["ring"], false);
    // with A's recovery key typed in, B reads A: rows, cost, tag, the device learned with its key, once
    ring_enter(&b.ctx, &ring_show(&a.ctx).unwrap()).unwrap();
    let st = journal::round(&b.ctx).unwrap();
    assert_eq!(st["error"], Value::Null, "{st}");
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 2);
    let (dev, cost): (String, f64) = b.ctx.db.with(|c| Ok(c.query_row("select device, cost_usd from usage where request_id='claude:1'", [], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
    assert_eq!(dev, a.ctx.settings.device_id);
    assert!((cost - 0.00115).abs() < 1e-9);
    assert_eq!(b.ctx.db.tags_of("project").unwrap()["github.com/o/r"], vec!["release".to_string()]);
    let pa = peer(&st, &a.ctx.settings.device_id);
    assert_eq!((pa["name"].as_str(), pa["transport"].as_str(), pa["applied_seq"].as_i64(), pa["last_seq"].as_i64(), pa["direct"].as_bool()), (Some("A"), Some("hub"), Some(3), Some(3), Some(false)), "{st}");
    assert!(pa["last_pull"].is_i64() && pa["last_seen"].is_i64());
    assert_eq!(journal::pubkey_of(&b.ctx, &a.ctx.settings.device_id).unwrap(), identity::pubkey(&a.ctx), "A's key came in its signed record");
    assert_eq!((st["hub"]["joined"].as_bool(), st["hub"]["devices"].as_i64(), st["hub"]["ws"].as_bool()), (Some(true), Some(2), Some(false)));
    // B keeps A's chunk for relay; another round adds nothing and nothing bounces back
    assert_eq!(store::manifest(&b.ctx, &a.ctx.settings.device_id).unwrap()["chunks"].as_array().unwrap().len(), 1);
    journal::round(&b.ctx).unwrap();
    assert_eq!((count(&b.ctx, "select count(*) from usage"), count(&b.ctx, "select count(*) from cursors2"), count(&b.ctx, "select count(*) from outbox")), (2, 1, 0));
    // the other way: B's row reaches A
    b.ctx.db.insert_usage(&[row("claude:b1", 3_000)], &prices).unwrap();
    journal::round(&b.ctx).unwrap();
    journal::round(&a.ctx).unwrap();
    assert_eq!(count(&a.ctx, "select count(*) from usage"), 3);
    assert_eq!(crate::service::overview(&a.ctx, None, None, Some("here")).unwrap().requests, 2);
    // leaving: the token goes and the mode falls back to off
    a.ctx = leave(&a.ctx).unwrap().0;
    assert_eq!((a.ctx.settings.sync_mode.as_str(), token(&a.ctx).is_none(), status(&a.ctx)["joined"].as_bool()), ("off", true, Some(false)));
}

#[test]
fn presence_round_trips_through_the_hub() {
    let rt = runtime();
    let (url, _hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    journal::round(&a.ctx).unwrap();
    journal::round(&b.ctx).unwrap();
    let st = journal::round(&a.ctx).unwrap();
    let pb = peer(&st, &b.ctx.settings.device_id);
    assert!(pb["presence_at"].as_i64().unwrap() > 0, "{st}");
    let p: String = a.ctx.db.with(|c| Ok(c.query_row("select presence from peers where device_id=?", [&b.ctx.settings.device_id], |r| r.get(0))?)).unwrap();
    let p: Value = serde_json::from_str(&p).unwrap();
    assert!(p["accounts"].is_object() && p["tps_5m"].is_number() && p["running"].is_array(), "{p}");
    // the minute tick pushes presence alone
    journal::presence_tick(&b.ctx).unwrap();
    let st = journal::round(&a.ctx).unwrap();
    assert!(peer(&st, &b.ctx.settings.device_id)["presence_at"].as_i64().unwrap() >= p["at"].as_i64().unwrap());
}

/// The hub hands A's blobs out as B's, and what a version up to 1.27 sealed without a name: neither is taken as B's.
/// The offer and the messages such a version sent are sent once more, though they did not change.
#[test]
fn what_the_hub_gives_out_under_another_name_or_none_is_not_taken() {
    let b64 = base64::engine::general_purpose::STANDARD;
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    for c in [&a, &b, &a] { journal::round(&c.ctx).unwrap(); }
    let (ida, idb, key) = (a.ctx.settings.device_id.clone(), b.ctx.settings.device_id.clone(), ring_key(&a.ctx).unwrap());
    let h = Hub::open(&a.ctx).unwrap();
    let src = Sealed { hub: &h, key: &key, me: &ida };
    let of_b = || journal::Source::presence(&src).unwrap().into_iter().any(|(id, _)| id == idb);
    assert!(of_b());
    let good = hub.presence.lock().unwrap()[&idb].clone();
    let mine = hub.presence.lock().unwrap()[&ida].clone();
    hub.presence.lock().unwrap().insert(idb.clone(), mine);
    assert!(!of_b(), "A's presence under B's name");
    let plain = decrypt(&key, &b64.decode(&good.1).unwrap(), &bound(&idb, "presence", "")).unwrap();
    hub.presence.lock().unwrap().insert(idb.clone(), (good.0, b64.encode(seal(&key, &plain, b"").unwrap())));
    assert!(!of_b(), "a presence sealed without a name");
    // B as it is after the update: the hub holds its offer and post sealed without a name, noted under the old names
    let post = transcript_path(&idb, MAIL_KEY).trim_start_matches("/v1/transcripts/").to_string();
    let offer = hub.accounts.lock().unwrap()[&idb].clone();
    let plain = decrypt(&key, &b64.decode(&offer.1).unwrap(), &bound(&idb, "accounts", "")).unwrap();
    hub.accounts.lock().unwrap().insert(idb.clone(), (offer.0, b64.encode(seal(&key, &plain, b"").unwrap())));
    let mail = hub.transcripts.lock().unwrap().get(&post).cloned().expect("B's post on the hub");
    let plain = decrypt(&key, &mail, &bound(&idb, "mail", "")).unwrap();
    hub.transcripts.lock().unwrap().insert(post.clone(), seal(&key, &plain, b"").unwrap());
    for (old, new) in [("hub:accounts_sent", ACCOUNTS_SENT), ("hub:mail_sent", MAIL_SENT)] {
        b.ctx.db.with(|c| Ok(c.execute("update kv set k=?1 where k=?2", params![old, new])?)).unwrap();
    }
    journal::round(&b.ctx).unwrap();
    assert!(decrypt(&key, &b64.decode(&hub.accounts.lock().unwrap()[&idb].1).unwrap(), &bound(&idb, "accounts", "")).is_ok());
    assert!(decrypt(&key, &hub.transcripts.lock().unwrap()[&post], &bound(&idb, "mail", "")).is_ok());
}

/// A chunk that a version up to 1.27 left on the hub is still read; its signature is what says whose it is.
#[test]
fn a_chunk_sealed_without_a_name_is_still_read() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    a.ctx.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
    journal::round(&a.ctx).unwrap();
    let key = ring_key(&a.ctx).unwrap();
    for (name, blob) in hub.blobs.lock().unwrap().iter_mut() {
        let file = name.rsplit('/').next().unwrap();
        let plain = decrypt(&key, blob, &bound(&a.ctx.settings.device_id, "chunk", file)).unwrap();
        *blob = seal(&key, &plain, b"").unwrap();
    }
    journal::round(&b.ctx).unwrap();
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 1);
}

#[test]
fn a_tampered_chunk_on_the_hub_is_skipped() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    a.ctx.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
    journal::round(&a.ctx).unwrap();
    let (name, good) = hub.blobs.lock().unwrap().iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
    let mut bad = good.clone();
    bad[30] ^= 0x55;
    hub.blobs.lock().unwrap().insert(name.clone(), bad);
    let st = journal::round(&b.ctx).unwrap();
    assert_eq!(st["error"], Value::Null, "a bad chunk is not an error, it is retried: {st}");
    assert_eq!((count(&b.ctx, "select count(*) from usage"), count(&b.ctx, "select count(*) from cursors2")), (0, 0));
    hub.blobs.lock().unwrap().insert(name, good);
    journal::round(&b.ctx).unwrap();
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 1);
    journal::round(&b.ctx).unwrap();
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 1);
}

#[test]
fn transcripts_go_to_the_hub_sealed_and_are_fetched_on_demand() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    let mut reg = a.ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    a.ctx.save_registry(&reg).unwrap();
    let cwd = t.path().join("app");
    std::fs::create_dir_all(&cwd).unwrap();
    let f = a.ctx.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(&cwd)).join("s1.jsonl");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, format!("{}\n", json!({"type": "user", "sessionId": "s1", "cwd": cwd, "timestamp": "2026-11-05T10:00:00.000Z", "message": {"role": "user", "content": "fix the build"}}))).unwrap();
    let ts = crate::harness::parse::ts_ms("2026-11-05T10:00:00.000Z");
    a.ctx.db.journal_session(&SessionMeta { harness: "claude".into(), profile: "claude-main".into(), id: "s1".into(), title: "fix the build".into(), cwd: cwd.display().to_string(), started_at: ts, last_active_at: ts,
        project_key: "k".into(), project_name: "r".into(), source_path: f.display().to_string(), ..Default::default() }).unwrap();
    journal::round(&a.ctx).unwrap();
    assert_eq!(crate::transcripts::status(&a.ctx).unwrap()["carried"], 1);
    // each computer's mail post sits beside the transcripts: those are the rest
    let stored: HashMap<String, Vec<u8>> = hub.transcripts.lock().unwrap().iter().filter(|(k, _)| !k.ends_with("/hrm-mail")).map(|(k, v)| (k.clone(), v.clone())).collect();
    assert_eq!(stored.len(), 1);
    assert!(stored.keys().next().unwrap().ends_with("/claude/claude-main/s1"), "{:?}", stored.keys());
    assert!(zstd::decode_all(&stored.values().next().unwrap()[..]).is_err(), "sealed, not plain zstd");
    journal::round(&b.ctx).unwrap();
    assert_eq!(count(&b.ctx, "select count(*) from transcripts"), 1);
    let fetched = crate::transcripts::fetch(&b.ctx, &a.ctx.settings.device_id, "claude", "claude-main", "s1").unwrap();
    assert_eq!(std::fs::read(&fetched.path).unwrap(), std::fs::read(&f).unwrap());
    assert_eq!(crate::transcripts::status(&b.ctx).unwrap()["fetched"], 1);
}

#[test]
fn a_round_with_nothing_new_writes_nothing_so_the_computers_do_not_keep_each_other_going() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, _b) = joined(t.path(), &url);
    journal::round(&a.ctx).unwrap();
    let mut events = hub.events.subscribe();
    journal::round(&a.ctx).unwrap();
    assert!(events.try_recv().is_err(), "nothing changed, nothing told");
    // what is new still goes up, and the others hear of it
    a.ctx.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
    journal::round(&a.ctx).unwrap();
    let told = |events: &mut tokio::sync::broadcast::Receiver<String>| std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>().join(" ");
    assert!(told(&mut events).contains("\"chunks\""));
    // the minute's presence too, by the app's tick
    push_presence(&a.ctx).unwrap();
    assert!(told(&mut events).contains("\"presence\""));
}

#[test]
fn an_event_about_this_computer_is_the_echo_of_its_own_write() {
    assert!(!from_another(r#"{"kind":"presence","id":"me"}"#, "me"));
    assert!(from_another(r#"{"kind":"chunks","id":"you"}"#, "me"));
    assert!(from_another("something this version does not know", "me"), "when in doubt, look");
}

#[test]
fn a_chunk_the_hub_dropped_is_not_sent_again() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, _b) = joined(t.path(), &url);
    let id = a.ctx.settings.device_id.clone();
    let held = || hub.chunks.lock().unwrap().get(&id).map(|c| c.len()).unwrap_or(0);
    for (i, r) in ["claude:1", "claude:2"].iter().enumerate() {
        a.ctx.db.insert_usage(&[row(r, 1_000 + i as i64)], &Prices::new()).unwrap();
        journal::round(&a.ctx).unwrap();
    }
    assert_eq!(held(), 2);
    hub.chunks.lock().unwrap().get_mut(&id).unwrap().remove(0);
    journal::round(&a.ctx).unwrap();
    assert_eq!(held(), 1, "retention dropped it; another upload would only push out the next one");
    // and a new one still goes up
    a.ctx.db.insert_usage(&[row("claude:3", 3_000)], &Prices::new()).unwrap();
    journal::round(&a.ctx).unwrap();
    assert_eq!(held(), 2);
}

#[test]
fn a_second_computer_with_the_admin_token_does_not_make_a_ring_of_its_own() {
    let rt = runtime();
    let (url, _hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (mut a, mut b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    a.ctx = join(&a.ctx, &url, "admin-secret").unwrap();
    assert_eq!(status(&a.ctx)["ring"], true, "the first computer makes it");
    b.ctx = join(&b.ctx, &url, "admin-secret").unwrap();
    assert_eq!(status(&b.ctx)["ring"], false, "the second asks for it, and says so");
    let st = journal::round(&b.ctx).unwrap();
    assert!(st["error"].as_str().unwrap_or("").contains("enter the recovery key"), "{st}");
    ring_enter(&b.ctx, &ring_show(&a.ctx).unwrap()).unwrap();
    assert_eq!(journal::round(&b.ctx).unwrap()["error"], Value::Null);
}

/// Joining beside others with a recovery key of its own, an earlier one, or the right one.
#[test]
fn a_computer_that_joins_with_another_recovery_key_asks_for_the_one_in_use_there() {
    let rt = runtime();
    let (url, _hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (mut a, mut b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    a.ctx.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
    a.ctx = join(&a.ctx, &url, "admin-secret").unwrap();
    // presence off: a chunk tells as well
    crate::ctx::change_settings(&a.ctx.data, |s| { s.sync_presence = false; Ok(()) }).unwrap();
    a.ctx = Ctx::open_at(&a.ctx.data, &a.ctx.home).unwrap();
    journal::round(&a.ctx).unwrap();
    let theirs = ring_show(&a.ctx).unwrap();
    ring_make(&b.ctx).unwrap();
    b.ctx = join(&b.ctx, &url, "admin-secret").unwrap();
    assert_eq!(status(&b.ctx)["ring"], false, "the window asks for the recovery key");
    let st = journal::round(&b.ctx).unwrap();
    assert!(st["error"].as_str().unwrap_or("").contains("another recovery key"), "{st}");
    journal::round(&a.ctx).unwrap();
    assert_eq!(count(&a.ctx, "select count(*) from cursors2"), 0, "nothing was sent that nobody can open");
    ring_enter(&b.ctx, &theirs).unwrap();
    assert_eq!(journal::round(&b.ctx).unwrap()["error"], Value::Null);
    assert_eq!((status(&b.ctx)["ring"].as_bool(), count(&b.ctx, "select count(*) from usage")), (Some(true), 1));
    // it was started over, or paired, meanwhile: the key of the others is among its earlier ones
    ring_make(&b.ctx).unwrap();
    b.ctx = join(&b.ctx, &url, "admin-secret").unwrap();
    assert_eq!((status(&b.ctx)["ring"].as_bool(), ring_show(&b.ctx).unwrap()), (Some(true), theirs));
}

#[test]
fn an_event_from_the_hub_runs_a_round_on_the_other_computer() {
    let rt = runtime();
    let (url, _hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    journal::round(&b.ctx).unwrap();
    let (data, home) = (b.ctx.data.clone(), b.ctx.home.clone());
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    watch(Arc::new(move || Arc::new(Ctx::open_at(&data, &home).unwrap())), Arc::new(move |v| s2.lock().unwrap().push(v)));
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < until && status(&b.ctx)["ws"] != true { std::thread::sleep(std::time::Duration::from_millis(100)); }
    assert_eq!(status(&b.ctx)["ws"], true, "the events socket is open");
    a.ctx.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
    journal::round(&a.ctx).unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while std::time::Instant::now() < until && count(&b.ctx, "select count(*) from usage") == 0 { std::thread::sleep(std::time::Duration::from_millis(100)); }
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 1, "the chunk event made B pull");
    // the status callback comes after the round that applied the chunk
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < until && seen.lock().unwrap().is_empty() { std::thread::sleep(std::time::Duration::from_millis(100)); }
    assert!(!seen.lock().unwrap().is_empty(), "the status was told");
}

#[test]
fn an_answer_from_the_hub_longer_than_the_asker_allows_is_not_read() {
    let rt = runtime();
    let (url, _hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    a.ctx.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
    journal::round(&a.ctx).unwrap();
    let me = &a.ctx.settings.device_id;
    let man = store::manifest(&a.ctx, me).unwrap();
    let path = format!("/v1/chunk/{me}/{}", man["chunks"][0]["file"].as_str().unwrap());
    let hub = Hub::open(&b.ctx).unwrap();
    let sealed = hub.get_bytes(&path, journal::MAX_CHUNK_READ).unwrap().len() as u64;
    assert!(sealed > man["chunks"][0]["bytes"].as_u64().unwrap(), "sealed: a little longer than the chunk");
    assert!(hub.get_bytes(&path, sealed).is_ok());
    let e = hub.get_bytes(&path, sealed - 1).unwrap_err();
    assert!(format!("{e:#}").contains("not taken"), "one byte over: {e:#}");
}

#[test]
fn the_sockets_state_is_written_when_it_changes_and_not_while_it_stays() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap();
    ctx.db.with(|c| Ok(c.execute_batch("create table writes(n); create trigger ws_writes after insert on kv when new.k = 'hub:ws' begin insert into writes values(1); end;")?)).unwrap();
    // as the watch thread does every two seconds on a computer that is not on a hub
    for _ in 0..5 { set_ws(&ctx, "0"); }
    assert_eq!(count(&ctx, "select count(*) from writes"), 1);
    for _ in 0..2 { set_ws(&ctx, "1"); }
    set_ws(&ctx, "0");
    assert_eq!((count(&ctx, "select count(*) from writes"), ctx.db.kv_get("hub:ws").unwrap().as_deref()), (3, Some("0")));
}

#[test]
fn a_blob_sealed_for_one_computer_opens_under_no_other_name_and_one_sealed_without_a_name_only_where_it_is_checked_after() {
    let key = [7u8; 32];
    let mine = bound("WORKSTATION", "chunk", "i-1-5.jsonl");
    let sealed = seal(&key, b"entries", &mine).unwrap();
    assert_eq!(decrypt(&key, &sealed, &mine).unwrap(), b"entries");
    // another computer, another kind, another name, or no name at all: it does not open
    for other in [bound("LAPTOP", "chunk", "i-1-5.jsonl"), bound("WORKSTATION", "presence", "i-1-5.jsonl"), bound("WORKSTATION", "chunk", "i-6-9.jsonl"), vec![]] {
        assert!(decrypt(&key, &sealed, &other).is_err(), "{}", String::from_utf8_lossy(&other));
    }
    // what versions up to 1.27 wrote, with no name sealed in: read only as a chunk or a transcript, which are checked
    // after, and one bound to another name is not read there either
    let before = seal(&key, b"entries", b"").unwrap();
    assert!(decrypt(&key, &before, &mine).is_err());
    assert_eq!(decrypt_checked_after(&key, &before, &mine).unwrap(), b"entries");
    assert_eq!(decrypt_checked_after(&key, &sealed, &mine).unwrap(), b"entries");
    assert!(decrypt_checked_after(&key, &sealed, &bound("LAPTOP", "chunk", "i-1-5.jsonl")).is_err());
    // and this version writes the bound form: it opens as what it is, and as nothing else
    let now = encrypt(&key, b"entries", &mine).unwrap();
    assert_eq!(decrypt(&key, &now, &mine).unwrap(), b"entries");
    assert!(decrypt(&key, &now, &bound("LAPTOP", "chunk", "i-1-5.jsonl")).is_err() && decrypt(&key, &now, b"").is_err());
}

#[test]
fn entries_the_hub_dropped_are_passed_at_once_and_stay_on_the_card() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    let id = a.ctx.settings.device_id.clone();
    for r in ["claude:1", "claude:2"] {
        a.ctx.db.insert_usage(&[row(r, 1_000)], &Prices::new()).unwrap();
        journal::round(&a.ctx).unwrap();
    }
    // its retention dropped the first chunk before B first asked
    hub.chunks.lock().unwrap().get_mut(&id).unwrap().remove(0);
    let st = journal::round(&b.ctx).unwrap();
    assert_eq!(st["error"], Value::Null, "{st}");
    let pa = peer(&st, &id);
    assert_eq!((count(&b.ctx, "select count(*) from usage"), pa["applied_seq"].as_i64()), (1, Some(2)), "what the hub holds is taken in the same round: {st}");
    assert_eq!(pa["gap"], json!({"from": 1, "to": 1}), "{st}");
    assert_eq!(peer(&journal::round(&b.ctx).unwrap(), &id)["gap"], json!({"from": 1, "to": 1}), "and the card goes on saying so");
}

#[test]
fn a_key_travels_through_the_hub_sealed_and_a_replaced_one_wins() {
    use crate::sync::vault;
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (mut a, mut b) = joined(t.path(), &url);
    let shown;
    (a.ctx, shown) = vault::turn_on(&a.ctx, None).unwrap();
    (b.ctx, _) = vault::turn_on(&b.ctx, shown.as_deref()).unwrap();
    let id = format!("or-{}", crate::util::uuid4());
    let p = crate::registry::Provider { id: id.clone(), name: id.clone(), base_url: "https://openrouter.ai/api/v1".into(), format: "openai".into(), models: vec![], no_key: false };
    crate::service::provider_add(&a.ctx, p.clone(), Some("pk-hub-one")).unwrap();
    journal::round(&a.ctx).unwrap();
    let (_, blob) = hub.vaults.lock().unwrap().get(&a.ctx.settings.device_id).cloned().expect("A's vault on the hub");
    let raw = base64::engine::general_purpose::STANDARD.decode(blob).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("pk-hub") && !String::from_utf8_lossy(&raw).contains(&id), "the hub sees ciphertext only");
    journal::round(&b.ctx).unwrap();
    let st = vault::status(&b.ctx);
    assert_eq!(st["items"][0]["name"], json!(id), "{st}");
    // a round with nothing new does not write A's vault again (each write is an event to every computer)
    let at = hub.vaults.lock().unwrap()[&a.ctx.settings.device_id].0;
    journal::round(&a.ctx).unwrap();
    assert_eq!(hub.vaults.lock().unwrap()[&a.ctx.settings.device_id].0, at);
    // a hub that lost A's slot gets it again at A's next round
    hub.vaults.lock().unwrap().remove(&a.ctx.settings.device_id);
    journal::round(&a.ctx).unwrap();
    assert!(hub.vaults.lock().unwrap().contains_key(&a.ctx.settings.device_id));
    // B replaces the key; A takes the newer one
    let mut reg = b.ctx.registry().unwrap();
    reg.providers.push(p.clone());
    b.ctx.save_registry(&reg).unwrap();
    crate::service::provider_add(&b.ctx, p, Some("pk-hub-two")).unwrap();
    journal::round(&b.ctx).unwrap();
    journal::round(&a.ctx).unwrap();
    let st = vault::status(&a.ctx);
    assert_eq!((st["items"][0]["by"].as_str(), st["items"][0]["applied"].as_bool()), (Some(b.ctx.settings.device_id.as_str()), Some(true)), "{st}");
    // A's blob handed out under B's name does not open
    let a_blob = hub.vaults.lock().unwrap()[&a.ctx.settings.device_id].1.clone();
    assert!(vault::take(&b.ctx, "someone-else", &base64::engine::general_purpose::STANDARD.decode(a_blob).unwrap()).is_err());
    let _ = crate::secrets::delete(&crate::secrets::provider_target(&id));
    for x in [&a.ctx, &b.ctx] { let _ = crate::secrets::delete(&format!("{}:vault-key:{}", crate::secrets::prefix(), x.settings.device_id)); }
}

#[test]
fn shared_accounts_travel_through_the_hub_sealed() {
    use crate::sync::accounts;
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    let name = format!("hub-acct-{}", std::process::id());
    let mut reg = a.ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: name.clone(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: Some("owner@example.com".into()),
        main: false, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    a.ctx.save_registry(&reg).unwrap();
    accounts::set_shared(&a.ctx, &name, true).unwrap();
    journal::round(&a.ctx).unwrap();
    let (_, blob) = hub.accounts.lock().unwrap().get(&a.ctx.settings.device_id).cloned().expect("A's accounts on the hub");
    let raw = String::from_utf8_lossy(&base64::engine::general_purpose::STANDARD.decode(blob).unwrap()).into_owned();
    assert!(!raw.contains(&name) && !raw.contains("owner@example.com"), "the hub sees ciphertext only");
    journal::round(&b.ctx).unwrap();
    let o = accounts::offered(&b.ctx).unwrap();
    assert_eq!((o["accounts"][0]["name"].as_str(), o["accounts"][0]["email"].as_str()), (Some(name.as_str()), Some("owner@example.com")), "{o}");
    // an unchanged offer is not written again (each write is an event to every computer)
    let at = hub.accounts.lock().unwrap()[&a.ctx.settings.device_id].0;
    journal::round(&a.ctx).unwrap();
    assert_eq!(hub.accounts.lock().unwrap()[&a.ctx.settings.device_id].0, at);
}

/// A computer that joins reads the others' journals for hours: the accounts they share are offered before that, one
/// shared meanwhile within the minute, and the journal of a computer with its own name (itself before a reinstall) first.
#[test]
fn shared_accounts_do_not_wait_for_the_journals_and_the_namesakes_journal_is_read_first() {
    use crate::sync::accounts;
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    let share = |name: &str| {
        let mut reg = a.ctx.registry().unwrap();
        reg.add_profile(crate::registry::Profile { name: name.into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None,
            main: false, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
        a.ctx.save_registry(&reg).unwrap();
        accounts::set_shared(&a.ctx, name, true).unwrap();
        journal::round(&a.ctx).unwrap();
    };
    // the offers are matched by name against the accounts here, so the names are this test's own
    let (first, second) = (format!("early-{}", std::process::id()), format!("later-{}", std::process::id()));
    for (c, id) in [(&a, "claude:a"), (&b, "claude:b")] { c.ctx.db.insert_usage(&[row(id, 1_000)], &Prices::default()).unwrap(); journal::round(&c.ctx).unwrap(); }
    share(&first);
    // B again after a reinstall: a new id, the same name
    let mut again = Computer { ctx: Ctx::open_at(&t.path().join("B2"), &t.path().join("home-B2")).unwrap() };
    again.ctx.settings.device_name = "b".into();
    again.ctx.save_settings().unwrap();
    again.ctx = join(&again.ctx, &url, "admin-secret").unwrap();
    ring_enter(&again.ctx, &ring_show(&a.ctx).unwrap()).unwrap();
    // (the join looked at the hub too; the round's own reads are what counts)
    hub.reads.lock().unwrap().clear();
    journal::round(&again.ctx).unwrap();
    let (ida, idb) = (a.ctx.settings.device_id.clone(), b.ctx.settings.device_id.clone());
    let mut order: Vec<String> = hub.reads.lock().unwrap().clone();
    order.dedup();
    assert_eq!(order, ["accounts".to_string(), idb, ida], "the accounts, then the namesake, then the rest");
    let offered = || accounts::offered(&again.ctx).unwrap()["accounts"].as_array().unwrap().iter().filter_map(|x| x["name"].as_str().map(String::from)).collect::<Vec<_>>();
    assert_eq!(offered(), [first.clone()]);
    // shared while the journals are read: the tick brings it; without such a round it leaves the hub alone
    share(&second);
    accounts_tick(&again.ctx).unwrap();
    assert_eq!(offered(), [first.clone()]);
    {
        let _pulling = Pulling::start(&again.ctx.settings.device_id);
        accounts_tick(&again.ctx).unwrap();
    }
    let mut now = offered();
    now.sort();
    assert_eq!(now, [first, second]);
    assert!(!Pulling::now(&again.ctx.settings.device_id));
}

/// A computer upgraded from 1.15.0 holds a token kept under the computer alone, its hub not recorded. Leaving never
/// sends it (it may be another hub's), and says the hub still lists the computer instead of reporting it left.
#[test]
fn leaving_with_a_token_of_unknown_hub_says_the_hub_still_lists_this_computer() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    // B's token as 1.15.0 kept it: under the computer alone, with no hub recorded
    let tok = token(&b.ctx).unwrap();
    secrets::delete(&token_target_of(&b.ctx)).unwrap();
    secrets::write(&token_target(&b.ctx.settings.device_id), "hrm", tok.as_bytes()).unwrap();
    let (off, still) = leave(&b.ctx).unwrap();
    let still = still.expect("not a success: the hub was not asked to remove it");
    assert!(still.contains("still lists this computer") && still.contains("admin token"), "{still}");
    assert_eq!(off.settings.sync_mode, "off", "syncing stops here all the same");
    assert!(hub.devices.lock().unwrap().contains_key(&b.ctx.settings.device_id), "the hub still has it, as said");
    // leaving again (the token is gone by now) says the same, and so does the status, until a join settles it
    assert_eq!(leave(&off).unwrap().1.as_deref(), Some(still.as_str()));
    assert_eq!(status(&off)["leave_owed"].as_str(), Some(still.as_str()));
    // with its own hub's token, leaving removes it there and says nothing more
    let (_, still) = leave(&a.ctx).unwrap();
    assert_eq!(still, None);
    assert!(!hub.devices.lock().unwrap().contains_key(&a.ctx.settings.device_id));
}

/// A removal the hub refused, and one it never answered, are each said as what they are; neither is a success.
#[test]
fn leaving_tells_a_refused_removal_from_an_unanswered_one() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, b) = joined(t.path(), &url);
    // A's token no longer the hub's: the hub answers, and refuses
    write_secret(&a.ctx, &token_target_of(&a.ctx), NO_FILE, "not-a-token").unwrap();
    let still = leave(&a.ctx).unwrap().1.expect("refused is not a success");
    assert!(still.contains("did not remove this computer") && still.contains("still lists it"), "{still}");
    assert!(hub.devices.lock().unwrap().contains_key(&a.ctx.settings.device_id));
    // B's hub gone quiet (nothing listens at its address any more): no answer, so not confirmed either way
    let dead = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); format!("http://{}", l.local_addr().unwrap()) };
    let mut gone = Ctx::open_at(&b.ctx.data, &b.ctx.home).unwrap();
    gone.settings.hub_url = dead.clone();
    gone.save_settings().unwrap();
    let gone = Ctx::open_at(&b.ctx.data, &b.ctx.home).unwrap();
    write_secret(&gone, &token_target_of(&gone), NO_FILE, &token(&b.ctx).unwrap()).unwrap();
    let still = leave(&gone).unwrap().1.expect("no answer is not a success");
    assert!(still.starts_with(&format!("No answer from the hub at {dead}")) && still.contains("not confirmed") && still.contains("To check"), "{still}");
    assert!(!still.contains("still lists it") && !still.contains("did not remove"), "unconfirmed, never said as certain: {still}");
    // the check is the hub's own list (its admin token), not a computer's merged one
    assert!(still.contains(&format!("GET {dead}/v1/devices")) && still.contains("admin token") && !still.contains("computers peers"), "{still}");
    let _ = secrets::delete(&token_target_of(&gone));
}

/// What is owed on one hub is kept for that hub: leaving or joining another hub settles only its own.
#[test]
fn a_removal_owed_on_one_hub_stays_when_another_hub_is_left_or_joined() {
    let rt = runtime();
    let (url_a, _hub_a) = start_hub(rt.handle(), "admin-secret");
    let (url_b, _hub_b) = start_hub(rt.handle(), "admin-b");
    let t = tempfile::tempdir().unwrap();
    let (_a, b) = joined(t.path(), &url_a);
    // B owes a removal on hub A (its token of unknown hub, never sent)
    let tok = token(&b.ctx).unwrap();
    secrets::delete(&token_target_of(&b.ctx)).unwrap();
    secrets::write(&token_target(&b.ctx.settings.device_id), "hrm", tok.as_bytes()).unwrap();
    let (off, owed_a) = leave(&b.ctx).unwrap();
    let owed_a = owed_a.unwrap();
    // B joins hub B, and leaves it for good
    let on_b = join(&off, &url_b, "admin-b").unwrap();
    let (off_b, none) = leave(&on_b).unwrap();
    assert_eq!(none, None);
    assert_eq!(leave_owed(&off_b), None, "nothing owed on hub B");
    // what is owed on hub A is still owed, and said there
    let mut back = Ctx::open_at(&off_b.data, &off_b.home).unwrap();
    back.settings.hub_url = url_a.clone();
    back.save_settings().unwrap();
    let back = Ctx::open_at(&off_b.data, &off_b.home).unwrap();
    assert_eq!(leave_owed(&back).as_deref(), Some(owed_a.as_str()));
    assert_eq!(status(&back)["leave_owed"].as_str(), Some(owed_a.as_str()));
    // kept under hub A's own key, so writers on two hubs never overwrite each other's
    assert_eq!(back.db.kv_get(&owed_key(&url_a)).unwrap().as_deref(), Some(owed_a.as_str()));
    let (c1, c2) = (Ctx::open_at(&back.data, &back.home).unwrap(), Ctx::open_at(&back.data, &back.home).unwrap());
    std::thread::scope(|s| {
        s.spawn(|| for n in 0..50 { set_owed(&c1, "https://one.example", Some(&format!("one {n}"))); });
        s.spawn(|| for n in 0..50 { set_owed(&c2, "https://two.example", Some(&format!("two {n}"))); });
    });
    assert_eq!((c1.db.kv_get(&owed_key("https://one.example")).unwrap().as_deref(), c1.db.kv_get(&owed_key("https://two.example")).unwrap().as_deref()), (Some("one 49"), Some("two 49")));
    assert_eq!(leave_owed(&back).as_deref(), Some(owed_a.as_str()), "hub A's untouched");
}

/// Two computers on the hub that never connect directly: a message for B's session goes up in A's post, sealed with
/// the ring key in A's own space on the hub, reaches B once, and its receipt comes back to A the same way.
#[test]
fn a_message_between_computers_goes_through_the_hub_sealed_when_they_never_connect_directly() {
    let rt = runtime();
    let (url, hub) = start_hub(rt.handle(), "admin-secret");
    let t = tempfile::tempdir().unwrap();
    let (a, mut b) = joined(t.path(), &url);
    let mut s = Ctx::open_at(&b.ctx.data, &b.ctx.home).unwrap();
    s.settings.messages_from_computers = true;
    s.save_settings().unwrap();
    b.ctx = Ctx::open_at(&b.ctx.data, &b.ctx.home).unwrap();
    let mut reg = b.ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "work".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true,
        base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    b.ctx.save_registry(&reg).unwrap();
    let cwd = t.path().join("app");
    let f = b.ctx.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(&cwd)).join("s-9.jsonl");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, format!("{}\n", json!({"type": "user", "sessionId": "s-9", "cwd": cwd, "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": "user", "content": "build it"}}))).unwrap();
    for c in [&a.ctx, &b.ctx, &a.ctx] { journal::round(c).unwrap(); }
    let m = crate::mail::send(&a.ctx, &crate::mail::resolve(&a.ctx, "B/claude/work/s-9").unwrap(), "stop and commit", &crate::mail::Sender::you()).unwrap();
    // sent at once, without waiting for the minute's tick
    let up = hub.transcripts.lock().unwrap().get(&format!("{}/hrm-mail", a.ctx.settings.device_id)).cloned().expect("A's post on the hub");
    assert!(!String::from_utf8_lossy(&up).contains("stop and commit"), "the hub holds ciphertext");
    journal::presence_tick(&b.ctx).unwrap();
    journal::presence_tick(&b.ctx).unwrap();
    let on_b = crate::mail::get(&b.ctx, &m.id).unwrap().expect("kept on B");
    assert_eq!((on_b.state.as_str(), on_b.from_label.as_str()), ("queued", "you, through Harness Manager on A"));
    assert_eq!(count(&b.ctx, "select count(*) from mail"), 1, "kept once");
    journal::presence_tick(&a.ctx).unwrap();
    assert_eq!(crate::mail::get(&a.ctx, &m.id).unwrap().unwrap().route, "B: hook", "the receipt came back");
}

/// The events socket of an https hub picks its TLS by itself: with two providers built in, that was a panic, which
/// ended the thread that keeps the socket.
#[test]
fn the_events_socket_of_an_https_hub_fails_with_an_error_not_a_panic() {
    let d = tempfile::tempdir().unwrap();
    let c = computer(d.path(), "a");
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("https://{}", l.local_addr().unwrap());
    std::thread::spawn(move || drop(l.accept()));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let ctx_of: CtxOf = Arc::new(|| unreachable!());
    assert!(rt.block_on(listen(&c.ctx, &base, "t", &ctx_of, &(Arc::new(|_| {}) as OnStatus))).is_err());
}
