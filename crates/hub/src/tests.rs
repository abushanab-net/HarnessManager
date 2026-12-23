//! The service in-process on a loopback port, driven with reqwest; two signing computers A and B.

use ed25519_dalek::{Signer, SigningKey};
use futures_util::StreamExt;
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

use super::{b64, Config};

const ADMIN: &str = "admin-secret";

struct Hub {
    url: String,
    _dir: tempfile::TempDir,
    _handle: axum_server::Handle<std::net::SocketAddr>,
}

async fn start(retain_mb: u64) -> Hub { start_with(retain_mb, ADMIN).await }

async fn start_with(retain_mb: u64, admin: &str) -> Hub {
    let dir = tempfile::tempdir().unwrap();
    let cfg = Config { data_dir: dir.path().to_path_buf(), admin_token: admin.into(), bind: "127.0.0.1:0".parse().unwrap(), max_blob_mb: 4, retain_mb };
    let (addr, handle) = super::serve(cfg).await.unwrap();
    Hub { url: format!("http://{addr}"), _dir: dir, _handle: handle }
}

struct Dev {
    id: String,
    key: SigningKey,
    token: String,
}

impl Dev {
    fn new(id: &str) -> Dev {
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw).unwrap();
        Dev { id: id.into(), key: SigningKey::from_bytes(&raw), token: String::new() }
    }

    fn record(&self) -> Value { self.record_at(1) }

    fn record_at(&self, updated_at: i64) -> Value {
        let mut v = json!({"id": self.id, "name": format!("pc-{}", self.id), "os": "windows", "app_version": "1.5.0", "incarnation": "inc1", "roots": {}, "updated_at": updated_at});
        v["pubkey"] = json!(b64(&self.key.verifying_key().to_bytes()));
        let sig = self.key.sign(v.to_string().as_bytes());
        v["sig"] = json!(b64(&sig.to_bytes()));
        v
    }

    async fn join(&mut self, hub: &Hub, how: Value) -> StatusCode {
        let mut body = how;
        body["device"] = self.record();
        let r = Client::new().post(format!("{}/v1/join", hub.url)).json(&body).send().await.unwrap();
        let status = r.status();
        if status == StatusCode::OK {
            let v: Value = r.json().await.unwrap();
            self.token = v["token"].as_str().unwrap().into();
        }
        status
    }

    fn req(&self, method: reqwest::Method, hub: &Hub, path: &str) -> reqwest::RequestBuilder { Client::new().request(method, format!("{}{path}", hub.url)).bearer_auth(&self.token) }

    async fn put_chunk(&self, hub: &Hub, origin: &str, file: &str, from: i64, to: i64, body: Vec<u8>) -> StatusCode {
        self.req(reqwest::Method::PUT, hub, &format!("/v1/chunks/{origin}/{file}")).header("X-From", from).header("X-To", to).header("X-Sha256", format!("sha-{file}")).header("X-Sig", format!("sig-{file}")).body(body).send().await.unwrap().status()
    }

    async fn chunks(&self, hub: &Hub, origin: &str, since: i64) -> Value {
        self.req(reqwest::Method::GET, hub, &format!("/v1/chunks/{origin}?since={since}")).send().await.unwrap().json().await.unwrap()
    }
}

async fn joined(hub: &Hub) -> (Dev, Dev) {
    let (mut a, mut b) = (Dev::new("aaaa"), Dev::new("bbbb"));
    assert_eq!(a.join(hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    assert_eq!(b.join(hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    (a, b)
}

#[tokio::test]
async fn only_the_admin_token_joins_directly() {
    let hub = start(2048).await;
    let mut a = Dev::new("aaaa");
    assert_eq!(a.join(&hub, json!({"admin_token": "nope"})).await, StatusCode::UNAUTHORIZED);
    assert_eq!(a.join(&hub, json!({})).await, StatusCode::UNAUTHORIZED);
    assert_eq!(a.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    // an unsigned record is refused
    let mut rec = a.record();
    rec["name"] = json!("tampered");
    let r = Client::new().post(format!("{}/v1/join", hub.url)).json(&json!({"admin_token": ADMIN, "device": rec})).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);

    // a code from a version up to 1.28 is told to update, never tried
    assert_eq!(a.req(reqwest::Method::POST, &hub, "/v1/invite").send().await.unwrap().status(), StatusCode::GONE);
    let mut b = Dev::new("bbbb");
    assert_eq!(b.join(&hub, json!({"code": "000000"})).await, StatusCode::GONE);
    assert_eq!(b.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);

    let list: Value = b.req(reqwest::Method::GET, &hub, "/v1/devices").send().await.unwrap().json().await.unwrap();
    let ids: Vec<&str> = list.as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["aaaa", "bbbb"]);
    assert_eq!(list[0]["last_seq"], 0);
    assert!(list[0]["last_seen"].as_i64().unwrap() > 0);
    // no token, or a made-up one
    assert_eq!(Client::new().get(format!("{}/v1/devices", hub.url)).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    assert_eq!(Client::new().get(format!("{}/v1/devices", hub.url)).bearer_auth("made-up").send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
}

async fn json_of(r: reqwest::RequestBuilder) -> (StatusCode, Value) {
    let r = r.send().await.unwrap();
    (r.status(), r.json().await.unwrap_or(Value::Null))
}

/// A knock at `host`'s door for the computer named in `record`, admitted at once: the hub's answer.
async fn admitted(hub: &Hub, host: &Dev, record: Value) -> StatusCode {
    let door = json_of(host.req(reqwest::Method::POST, hub, "/v1/door")).await.1["door"].as_str().unwrap().to_string();
    let knock = json_of(Client::new().post(format!("{}/v1/join/knock", hub.url)).json(&json!({"device": record["id"], "msg": "m"}))).await.1["knock"].as_str().unwrap().to_string();
    json_of(host.req(reqwest::Method::POST, hub, &format!("/v1/door/{door}/{knock}")).json(&json!({"device": record, "payload": "sealed"}))).await.0
}

/// The door: only the computer that opened it sees who knocks and lets one in; the new computer's token works, and only
/// for what the door's computer admitted.
#[tokio::test]
async fn a_knock_is_answered_and_admitted_by_the_door_s_computer_alone() {
    use reqwest::Method;
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    let post = |path: String, v: Value| Client::new().post(format!("{}{path}", hub.url)).json(&v);
    let get = |path: String| Client::new().get(format!("{}{path}", hub.url));
    assert_eq!(json_of(post("/v1/join/knock".into(), json!({"device": "cccc", "msg": "m"}))).await.0, StatusCode::GONE, "no door open");
    assert_eq!(json_of(post("/v1/door".into(), json!({}))).await.0, StatusCode::UNAUTHORIZED);
    let door = json_of(a.req(Method::POST, &hub, "/v1/door")).await.1["door"].as_str().unwrap().to_string();
    assert_eq!(json_of(post("/v1/join/knock".into(), json!({"device": "../x", "msg": "m"}))).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(json_of(post("/v1/join/knock".into(), json!({"device": "c".repeat(81), "msg": "m"}))).await.0, StatusCode::BAD_REQUEST);
    let knock = json_of(post("/v1/join/knock".into(), json!({"device": "cccc", "msg": "m"}))).await.1["knock"].as_str().unwrap().to_string();
    let (at, says) = (format!("/v1/join/knock/{knock}"), format!("/v1/door/{door}/{knock}"));
    // another computer on the hub neither looks nor speaks at A's door
    assert_eq!(json_of(b.req(Method::GET, &hub, &format!("/v1/door/{door}"))).await.0, StatusCode::GONE);
    let c = Dev::new("cccc");
    assert_eq!(json_of(b.req(Method::POST, &hub, &says).json(&json!({"device": c.record(), "payload": "p"}))).await.0, StatusCode::GONE);
    assert_eq!(json_of(get(at.clone())).await.1, json!({"state": "waiting", "answer": null}));
    assert_eq!(json_of(a.req(Method::POST, &hub, &says).json(&json!({"answer": "back"}))).await.0, StatusCode::NO_CONTENT);
    assert_eq!(json_of(get(at.clone())).await.1["answer"], "back");
    // the first payload stays: what the owner is asked about cannot change
    for p in ["one", "two"] { assert_eq!(json_of(Client::new().put(format!("{}{at}", hub.url)).json(&json!({"payload": p}))).await.0, StatusCode::NO_CONTENT); }
    assert_eq!(json_of(a.req(Method::GET, &hub, &format!("/v1/door/{door}"))).await.1[0]["payload"], "one");
    // a record that is not the knocking computer's is not let in
    assert_eq!(json_of(a.req(Method::POST, &hub, &says).json(&json!({"device": Dev::new("dddd").record(), "payload": "p"}))).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(json_of(a.req(Method::POST, &hub, &says).json(&json!({"device": c.record(), "payload": "p"}))).await.0, StatusCode::NO_CONTENT);
    let end = json_of(get(at.clone())).await.1;
    assert_eq!((end["state"].as_str(), end["payload"].as_str(), end["devices"].as_array().unwrap().len()), (Some("approved"), Some("p"), 3));
    assert_eq!(as_token(Method::GET, &hub, end["token"].as_str().unwrap(), "/v1/devices").send().await.unwrap().status(), StatusCode::OK);
    // the code let one computer in: the door takes no more knocks, and what ended is still told
    assert_eq!(json_of(post("/v1/join/knock".into(), json!({"device": "eeee", "msg": "m"}))).await.0, StatusCode::GONE);
    assert_eq!(json_of(get(at)).await.1["state"], "approved");
}

/// Starting over takes the admin token, and leaves nothing: no computer's token works and no byte is kept.
#[tokio::test]
async fn starting_over_empties_the_hub() {
    let hub = start(2048).await;
    let (mut a, b) = joined(&hub).await;
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-1-2.zst", 1, 2, vec![7; 9]).await.is_success(), true);
    let (_, phone_token) = phone(&hub, &a).await;
    assert_eq!(json_of(a.req(reqwest::Method::DELETE, &hub, "/v1/devices")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(as_token(reqwest::Method::DELETE, &hub, ADMIN, "/v1/devices").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    for t in [&a.token, &b.token, &phone_token] { assert_eq!(as_token(reqwest::Method::GET, &hub, t, "/v1/devices").send().await.unwrap().status(), StatusCode::UNAUTHORIZED); }
    assert_eq!(std::fs::read_dir(hub._dir.path().join("blobs")).unwrap().count(), 0);
    // set up again, it takes the same chunk as new
    assert_eq!(a.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    assert_eq!(a.chunks(&hub, "aaaa", 0).await["chunks"], json!([]));
    assert!(a.put_chunk(&hub, "aaaa", "inc1-1-2.zst", 1, 2, vec![7; 9]).await.is_success());
}

/// Forgetting a computer takes a computer's id, never a path: its folder is the only one removed.
#[tokio::test]
async fn forgetting_a_computer_takes_only_an_id() {
    let hub = start(2048).await;
    let outside = tempfile::tempdir().unwrap();
    let id = outside.path().to_str().unwrap().replace('/', "%2F").replace('\\', "%5C");
    assert_eq!(as_token(reqwest::Method::DELETE, &hub, ADMIN, &format!("/v1/devices/{id}")).send().await.unwrap().status(), StatusCode::BAD_REQUEST);
    assert!(outside.path().exists());
}

#[tokio::test]
async fn a_code_does_not_take_over_a_computer_already_here() {
    let hub = start(2048).await;
    let mut a = Dev::new("aaaa");
    assert_eq!(a.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    // another key under its id, then its own record sent again (every computer here can read that one): refused
    let thief = Dev::new("aaaa");
    let mut b = Dev::new("bbbb");
    assert_eq!(b.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    assert_eq!(admitted(&hub, &b, thief.record_at(99)).await, StatusCode::FORBIDDEN);
    assert_eq!(admitted(&hub, &b, a.record()).await, StatusCode::FORBIDDEN);
    let alive = a.req(reqwest::Method::GET, &hub, "/v1/devices").send().await.unwrap().status();
    assert_eq!(alive, StatusCode::OK, "its token still works");
    // the computer itself, with a record only its key can have signed just now
    assert_eq!(admitted(&hub, &b, a.record_at(2)).await, StatusCode::NO_CONTENT);
    // and the admin can always put a computer back
    let mut again = Dev::new("aaaa");
    assert_eq!(again.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
}

#[tokio::test]
async fn wrong_join_attempts_are_held_up() {
    let hub = start(2048).await;
    let mut a = Dev::new("aaaa");
    assert_eq!(a.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    let mut b = Dev::new("bbbb");
    for _ in 0..super::JOIN_FAILS_A_MINUTE { assert_eq!(b.join(&hub, json!({"admin_token": "nope"})).await, StatusCode::UNAUTHORIZED); }
    // a knock counts with them
    let r = Client::new().post(format!("{}/v1/join/knock", hub.url)).json(&json!({"device": "bbbb", "msg": "m"})).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(b.join(&hub, json!({"admin_token": "nope"})).await, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_token_is_tied_to_its_computer() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    assert_eq!(a.put_chunk(&hub, "bbbb", "inc1-1-2.jsonl", 1, 2, b"x".to_vec()).await, StatusCode::FORBIDDEN);
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-1-2.jsonl", 1, 2, b"x".to_vec()).await, StatusCode::NO_CONTENT);
    let r = a.req(reqwest::Method::PUT, &hub, "/v1/devices/bbbb").json(&b.record()).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    let r = a.req(reqwest::Method::PUT, &hub, "/v1/devices/aaaa").json(&a.record()).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::NO_CONTENT);
    let r = a.req(reqwest::Method::PUT, &hub, "/v1/transcripts/bbbb/claude/p/s1").header("X-Sha256", "s").header("X-Bytes", "1").body("t").send().await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    // the admin token is nobody's: it cannot put
    let r = Client::new().put(format!("{}/v1/chunks/aaaa/inc1-3-4.jsonl", hub.url)).bearer_auth(ADMIN).header("X-From", 3).header("X-To", 4).header("X-Sha256", "s").header("X-Sig", "g").body("x").send().await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn chunks_round_trip_with_their_headers() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-1-5.jsonl", 1, 5, b"encrypted-one".to_vec()).await, StatusCode::NO_CONTENT);
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-6-9.jsonl", 6, 9, b"encrypted-two".to_vec()).await, StatusCode::NO_CONTENT);
    let r = a.req(reqwest::Method::PUT, &hub, "/v1/chunks/aaaa/inc1-10-11.jsonl").header("X-From", 10).body("x").send().await.unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST, "missing headers");
    // a name that decodes to a path (`sub/x`) never reaches the disk
    assert_eq!(a.put_chunk(&hub, "aaaa", "sub%2Fx", 1, 2, b"x".to_vec()).await, StatusCode::BAD_REQUEST);

    let list = b.chunks(&hub, "aaaa", 0).await;
    assert_eq!(list["origin"], "aaaa");
    assert_eq!(list["incarnation"], "inc1");
    assert_eq!(list["chunks"], json!([
        {"file": "inc1-1-5.jsonl", "from": 1, "to": 5, "sha256": "sha-inc1-1-5.jsonl", "sig": "sig-inc1-1-5.jsonl", "bytes": 13, "enc": true},
        {"file": "inc1-6-9.jsonl", "from": 6, "to": 9, "sha256": "sha-inc1-6-9.jsonl", "sig": "sig-inc1-6-9.jsonl", "bytes": 13, "enc": true}]));
    assert_eq!(b.chunks(&hub, "aaaa", 5).await["chunks"].as_array().unwrap().len(), 1);
    assert_eq!(b.chunks(&hub, "aaaa", 9).await["chunks"].as_array().unwrap().len(), 0);
    assert_eq!(b.req(reqwest::Method::GET, &hub, "/v1/chunks/zzzz").send().await.unwrap().status(), StatusCode::NOT_FOUND);
    let bytes = b.req(reqwest::Method::GET, &hub, "/v1/chunk/aaaa/inc1-6-9.jsonl").send().await.unwrap().bytes().await.unwrap();
    assert_eq!(&bytes[..], b"encrypted-two");
    assert_eq!(b.req(reqwest::Method::GET, &hub, "/v1/chunk/aaaa/inc1-0-0.jsonl").send().await.unwrap().status(), StatusCode::NOT_FOUND);
    let list: Value = b.req(reqwest::Method::GET, &hub, "/v1/devices").send().await.unwrap().json().await.unwrap();
    assert_eq!(list[0]["last_seq"], 9);

    // a transcript too: bytes back with its headers, then gone
    let r = a.req(reqwest::Method::PUT, &hub, "/v1/transcripts/aaaa/claude/p/s1").header("X-Sha256", "tsha").header("X-Bytes", "4096").body("enc-transcript").send().await.unwrap();
    assert_eq!(r.status(), StatusCode::NO_CONTENT);
    let r = b.req(reqwest::Method::GET, &hub, "/v1/transcripts/aaaa/claude/p/s1").send().await.unwrap();
    assert_eq!(r.headers()["x-sha256"], "tsha");
    assert_eq!(r.headers()["x-bytes"], "4096");
    assert_eq!(&r.bytes().await.unwrap()[..], b"enc-transcript");
    assert_eq!(b.req(reqwest::Method::DELETE, &hub, "/v1/transcripts/aaaa/claude/p/s1").send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(a.req(reqwest::Method::DELETE, &hub, "/v1/transcripts/aaaa/claude/p/s1").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(b.req(reqwest::Method::GET, &hub, "/v1/transcripts/aaaa/claude/p/s1").send().await.unwrap().status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn presence_and_rendezvous_round_trip() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    assert_eq!(a.req(reqwest::Method::PUT, &hub, "/v1/presence").body(b"enc-presence".to_vec()).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let p: Value = b.req(reqwest::Method::GET, &hub, "/v1/presence").send().await.unwrap().json().await.unwrap();
    assert_eq!(p["aaaa"]["blob"], b64(b"enc-presence"));
    assert!(p["aaaa"]["at"].as_i64().unwrap() > 0);
    assert!(p.get("bbbb").is_none());

    assert_eq!(a.req(reqwest::Method::PUT, &hub, "/v1/rendezvous").json(&json!({"addresses": ["10.0.0.5:4711", "pc-a.vpn:4711"]})).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let r: Value = b.req(reqwest::Method::GET, &hub, "/v1/rendezvous").send().await.unwrap().json().await.unwrap();
    assert_eq!(r["aaaa"]["addresses"], json!(["10.0.0.5:4711", "pc-a.vpn:4711"]));
    assert!(r["aaaa"]["at"].as_i64().unwrap() > 0);
}

#[tokio::test]
async fn retention_drops_the_oldest_chunk_but_never_the_newest() {
    let hub = start(1).await;
    let (a, _b) = joined(&hub).await;
    let big = vec![7u8; 700 * 1024];
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-1-1.jsonl", 1, 1, big.clone()).await, StatusCode::NO_CONTENT);
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-2-2.jsonl", 2, 2, big.clone()).await, StatusCode::NO_CONTENT);
    let files = |v: &Value| v["chunks"].as_array().unwrap().iter().map(|c| c["file"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(files(&a.chunks(&hub, "aaaa", 0).await), ["inc1-2-2.jsonl"]);
    assert_eq!(a.req(reqwest::Method::GET, &hub, "/v1/chunk/aaaa/inc1-1-1.jsonl").send().await.unwrap().status(), StatusCode::NOT_FOUND);
    // one chunk over the cap by itself still stays
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-3-3.jsonl", 3, 3, vec![1u8; 1100 * 1024]).await, StatusCode::NO_CONTENT);
    assert_eq!(files(&a.chunks(&hub, "aaaa", 0).await), ["inc1-3-3.jsonl"]);
    // over max_blob_mb (4) is refused: 413, or the connection cut while the body is still being sent
    let r = a.req(reqwest::Method::PUT, &hub, "/v1/chunks/aaaa/inc1-4-4.jsonl").header("X-From", 4).header("X-To", 4).header("X-Sha256", "s").header("X-Sig", "g").body(vec![1u8; 5 * 1024 * 1024]).send().await;
    assert!(r.map(|r| r.status() == StatusCode::PAYLOAD_TOO_LARGE).unwrap_or(true));
    assert_eq!(files(&a.chunks(&hub, "aaaa", 0).await), ["inc1-3-3.jsonl"]);
}

#[tokio::test]
async fn the_websocket_tells_of_a_chunk_put() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    let mut req = format!("{}/v1/events", hub.url.replace("http://", "ws://")).into_client_request().unwrap();
    req.headers_mut().insert("Authorization", format!("Bearer {}", b.token).parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-1-2.jsonl", 1, 2, b"x".to_vec()).await, StatusCode::NO_CONTENT);
    let msg = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(serde_json::from_str::<Value>(msg.to_text().unwrap()).unwrap(), json!({"kind": "chunks", "id": "aaaa"}));
    assert_eq!(a.req(reqwest::Method::PUT, &hub, "/v1/presence").body("p").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let msg = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(serde_json::from_str::<Value>(msg.to_text().unwrap()).unwrap(), json!({"kind": "presence", "id": "aaaa"}));
    // without a token the upgrade is refused
    let req = format!("{}/v1/events", hub.url.replace("http://", "ws://")).into_client_request().unwrap();
    assert!(tokio_tungstenite::connect_async(req).await.is_err());
}

#[tokio::test]
async fn delete_a_device_by_its_owner_and_by_the_admin() {
    let hub = start(2048).await;
    let (mut a, b) = joined(&hub).await;
    assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-1-2.jsonl", 1, 2, b"x".to_vec()).await, StatusCode::NO_CONTENT);
    assert_eq!(b.req(reqwest::Method::DELETE, &hub, "/v1/devices/aaaa").send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(a.req(reqwest::Method::DELETE, &hub, "/v1/devices/aaaa").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(a.req(reqwest::Method::GET, &hub, "/v1/devices").send().await.unwrap().status(), StatusCode::UNAUTHORIZED, "the token is gone");
    assert_eq!(b.req(reqwest::Method::GET, &hub, "/v1/chunks/aaaa").send().await.unwrap().status(), StatusCode::NOT_FOUND);
    assert_eq!(b.req(reqwest::Method::GET, &hub, "/v1/chunk/aaaa/inc1-1-2.jsonl").send().await.unwrap().status(), StatusCode::NOT_FOUND);
    let list: Value = b.req(reqwest::Method::GET, &hub, "/v1/devices").send().await.unwrap().json().await.unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);

    assert_eq!(a.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    let r = Client::new().delete(format!("{}/v1/devices/aaaa", hub.url)).bearer_auth(ADMIN).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::NO_CONTENT);
    let list: Value = b.req(reqwest::Method::GET, &hub, "/v1/devices").send().await.unwrap().json().await.unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
}

// ---------- phones and their mailboxes ----------

/// A phone redeemed with an invite from `by`: (its id on the hub, its token).
async fn phone(hub: &Hub, by: &Dev) -> (String, String) {
    let inv: Value = by.req(reqwest::Method::POST, hub, "/v1/phones/invite").send().await.unwrap().json().await.unwrap();
    let r = Client::new().post(format!("{}/v1/phones/join", hub.url)).json(&json!({"code": inv["code"]})).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let v: Value = r.json().await.unwrap();
    assert_eq!((v["phone_id"].as_str(), v["computer"]["id"].as_str(), v["computer"]["name"].as_str()), (inv["phone_id"].as_str(), Some(by.id.as_str()), Some(format!("pc-{}", by.id).as_str())));
    (v["phone_id"].as_str().unwrap().into(), v["token"].as_str().unwrap().into())
}

fn as_token(method: reqwest::Method, hub: &Hub, token: &str, path: &str) -> reqwest::RequestBuilder { Client::new().request(method, format!("{}{path}", hub.url)).bearer_auth(token) }

#[tokio::test]
async fn a_phone_invite_is_a_computers_and_is_redeemed_once() {
    let hub = start(2048).await;
    let (a, _b) = joined(&hub).await;
    // the admin owns nothing, and nobody without a token invites
    assert_eq!(Client::new().post(format!("{}/v1/phones/invite", hub.url)).bearer_auth(ADMIN).send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(Client::new().post(format!("{}/v1/phones/invite", hub.url)).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    let inv: Value = a.req(reqwest::Method::POST, &hub, "/v1/phones/invite").send().await.unwrap().json().await.unwrap();
    assert_eq!(inv["code"].as_str().unwrap().len(), 6);
    assert!(inv["phone_id"].as_str().unwrap().starts_with("ph-") && inv["expires_at"].as_i64().unwrap() > 0);
    let join = |code: Value| { let url = format!("{}/v1/phones/join", hub.url); async move { Client::new().post(url).json(&json!({"code": code})).send().await.unwrap().status() } };
    let wrong = if inv["code"] == "000000" { "000001" } else { "000000" };
    assert_eq!(join(json!(wrong)).await, StatusCode::UNAUTHORIZED, "a wrong code");
    assert_eq!(join(inv["code"].clone()).await, StatusCode::OK);
    assert_eq!(join(inv["code"].clone()).await, StatusCode::UNAUTHORIZED, "a used code");
}

#[tokio::test]
async fn a_phone_token_reaches_only_its_own_mailbox() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    let (p1, t1) = phone(&hub, &a).await;
    let (_p2, t2) = phone(&hub, &a).await;
    // nothing of the computers' routes
    for path in ["/v1/devices", "/v1/presence", "/v1/rendezvous", "/v1/chunks/aaaa", "/v1/chunk/aaaa/x", "/v1/transcripts/aaaa/k", "/v1/vault"] {
        assert_eq!(as_token(reqwest::Method::GET, &hub, &t1, path).send().await.unwrap().status(), StatusCode::UNAUTHORIZED, "{path}");
    }
    assert_eq!(as_token(reqwest::Method::POST, &hub, &t1, "/v1/door").send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    assert_eq!(as_token(reqwest::Method::POST, &hub, &t1, "/v1/phones/invite").send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    assert_eq!(as_token(reqwest::Method::PUT, &hub, &t1, "/v1/presence").body("x").send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    assert_eq!(as_token(reqwest::Method::PUT, &hub, &t1, "/v1/vault").body("x").send().await.unwrap().status(), StatusCode::UNAUTHORIZED, "no key vault for a phone");
    let mut req = format!("{}/v1/events", hub.url.replace("http://", "ws://")).into_client_request().unwrap();
    req.headers_mut().insert("Authorization", format!("Bearer {t1}").parse().unwrap());
    assert!(tokio_tungstenite::connect_async(req).await.is_err(), "no events for a phone");
    // its own up, read back by the computer that invited it
    assert_eq!(as_token(reqwest::Method::PUT, &hub, &t1, &format!("/v1/mail/{p1}/up/1")).body("sealed-1").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let r = a.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p1}/up/1")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert!(r.headers()["x-at"].to_str().unwrap().parse::<i64>().unwrap() > 0);
    assert_eq!(&r.bytes().await.unwrap()[..], b"sealed-1");
    // never another phone's mailbox, and never the other side's direction
    assert_eq!(as_token(reqwest::Method::GET, &hub, &t2, &format!("/v1/mail/{p1}/up/1")).send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(as_token(reqwest::Method::PUT, &hub, &t2, &format!("/v1/mail/{p1}/up/2")).body("x").send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(as_token(reqwest::Method::PUT, &hub, &t1, &format!("/v1/mail/{p1}/down/1")).body("x").send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(a.req(reqwest::Method::PUT, &hub, &format!("/v1/mail/{p1}/up/2")).body("x").send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(as_token(reqwest::Method::DELETE, &hub, &t1, &format!("/v1/phones/{p1}")).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    // another computer on the hub is not the one that invited it
    assert_eq!(b.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p1}/up/1")).send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(b.req(reqwest::Method::PUT, &hub, &format!("/v1/mail/{p1}/down/1")).body("x").send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(b.req(reqwest::Method::DELETE, &hub, &format!("/v1/phones/{p1}")).send().await.unwrap().status(), StatusCode::FORBIDDEN);
    // the computer's down, read by the phone; an unknown direction or phone is nothing
    assert_eq!(a.req(reqwest::Method::PUT, &hub, &format!("/v1/mail/{p1}/down/1")).body("sealed-d1").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(&as_token(reqwest::Method::GET, &hub, &t1, &format!("/v1/mail/{p1}/down/1")).send().await.unwrap().bytes().await.unwrap()[..], b"sealed-d1");
    assert_eq!(as_token(reqwest::Method::GET, &hub, &t1, &format!("/v1/mail/{p1}/sideways/1")).send().await.unwrap().status(), StatusCode::NOT_FOUND);
    assert_eq!(a.req(reqwest::Method::GET, &hub, "/v1/mail/ph-nobody/up/1").send().await.unwrap().status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn mail_is_numbered_once_capped_and_kept_a_week() {
    let hub = start(2048).await;
    let (a, _b) = joined(&hub).await;
    let (p, t) = phone(&hub, &a).await;
    let put = |seq: i64, body: Vec<u8>| as_token(reqwest::Method::PUT, &hub, &t, &format!("/v1/mail/{p}/up/{seq}")).body(body).send();
    assert_eq!(put(1, b"one".to_vec()).await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(put(3, b"three".to_vec()).await.unwrap().status(), StatusCode::NO_CONTENT);
    // a number already used, or below the highest, is refused: nothing is overwritten or slipped in before
    let r = put(3, b"again".to_vec()).await.unwrap();
    assert_eq!(r.status(), StatusCode::CONFLICT);
    assert_eq!(r.json::<Value>().await.unwrap()["max"], 3);
    assert_eq!(put(2, b"two".to_vec()).await.unwrap().status(), StatusCode::CONFLICT);
    let list: Value = a.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p}/up")).send().await.unwrap().json().await.unwrap();
    assert_eq!(list["max"], 3);
    assert_eq!(list["mail"].as_array().unwrap().iter().map(|m| (m["seq"].as_i64().unwrap(), m["bytes"].as_i64().unwrap())).collect::<Vec<_>>(), [(1, 3), (3, 5)]);
    let after: Value = a.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p}/up?after=1")).send().await.unwrap().json().await.unwrap();
    assert_eq!(after["mail"].as_array().unwrap().len(), 1);
    // one message is at most 1 MiB
    let r = put(4, vec![0u8; super::MAIL_MAX + 1]).await;
    assert!(r.map(|r| r.status() == StatusCode::PAYLOAD_TOO_LARGE).unwrap_or(true));
    // one direction holds at most 16 MiB: the oldest go, the newest stays
    for seq in 10..28 { assert_eq!(put(seq, vec![1u8; super::MAIL_MAX]).await.unwrap().status(), StatusCode::NO_CONTENT); }
    let list: Value = a.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p}/up")).send().await.unwrap().json().await.unwrap();
    let seqs: Vec<i64> = list["mail"].as_array().unwrap().iter().map(|m| m["seq"].as_i64().unwrap()).collect();
    assert_eq!((seqs.first().copied(), seqs.last().copied(), seqs.len()), (Some(12), Some(27), 16));
    // a message a week old is gone, read or not; its number stays used
    let db = rusqlite::Connection::open(hub._dir.path().join("hub.db")).unwrap();
    db.execute("update mail set at = at - ?1 where seq = 27", [super::MAIL_KEPT_MS + 1]).unwrap();
    assert_eq!(a.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p}/up/27")).send().await.unwrap().status(), StatusCode::NOT_FOUND);
    assert_eq!(put(27, b"x".to_vec()).await.unwrap().status(), StatusCode::CONFLICT);
    assert_eq!(put(28, b"x".to_vec()).await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(db.query_row("select count(*) from mail where seq = 27", [], |r| r.get::<_, i64>(0)).unwrap(), 0, "swept at the next put");
}

#[tokio::test]
async fn the_computer_is_told_of_its_phones_mail_and_a_phone_goes_with_its_revocation() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    let (p, t) = phone(&hub, &a).await;
    let mut req = format!("{}/v1/events", hub.url.replace("http://", "ws://")).into_client_request().unwrap();
    req.headers_mut().insert("Authorization", format!("Bearer {}", a.token).parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    assert_eq!(as_token(reqwest::Method::PUT, &hub, &t, &format!("/v1/mail/{p}/up/1")).body("x").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let msg = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(serde_json::from_str::<Value>(msg.to_text().unwrap()).unwrap(), json!({"kind": "mail", "id": p, "to": "aaaa"}));
    // revoked: the token and the mailbox go; the phone reads as unknown from then on
    assert_eq!(a.req(reqwest::Method::DELETE, &hub, &format!("/v1/phones/{p}")).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(as_token(reqwest::Method::GET, &hub, &t, &format!("/v1/mail/{p}/up/1")).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    assert_eq!(a.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p}/up/1")).send().await.unwrap().status(), StatusCode::NOT_FOUND);
    assert_eq!(a.req(reqwest::Method::DELETE, &hub, &format!("/v1/phones/{p}")).send().await.unwrap().status(), StatusCode::NOT_FOUND);
    // the admin can remove any phone; a computer leaving takes its phones with it
    let (p2, _) = phone(&hub, &b).await;
    assert_eq!(Client::new().delete(format!("{}/v1/phones/{p2}", hub.url)).bearer_auth(ADMIN).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let (p3, t3) = phone(&hub, &b).await;
    assert_eq!(b.req(reqwest::Method::DELETE, &hub, "/v1/devices/bbbb").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(as_token(reqwest::Method::GET, &hub, &t3, &format!("/v1/mail/{p3}/down")).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
}

// ---------- the review's findings on the hub ----------

/// #6: a message's limit applies while its body is read: a body over 1 MiB is refused before anything else looks at
/// the request (before, it was buffered up to the server-wide limit).
#[tokio::test]
async fn a_mail_body_over_its_limit_is_refused_while_it_is_read() {
    let hub = start(2048).await;
    let (a, _b) = joined(&hub).await;
    let (p, t) = phone(&hub, &a).await;
    let r = as_token(reqwest::Method::PUT, &hub, &t, &format!("/v1/mail/{p}/up/1")).body(vec![0u8; 2 * super::MAIL_MAX]).send().await;
    assert!(r.map(|r| r.status() == StatusCode::PAYLOAD_TOO_LARGE).unwrap_or(true));
    let r = as_token(reqwest::Method::PUT, &hub, &t, &format!("/v1/mail/{p}/up/1")).body(vec![0u8; super::MAIL_MAX + 1]).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::PAYLOAD_TOO_LARGE, "refused at extraction");
    let r = as_token(reqwest::Method::PUT, &hub, "nobody", &format!("/v1/mail/{p}/up/1")).body(vec![0u8; super::MAIL_MAX + 1]).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED, "an unknown token is refused before any body is read");
}

/// #6 and #13: an empty message, or a number outside 1..=2^53, is refused; a direction keeps at most 1000 messages
/// whatever their size, and a listing gives at most 100 at a time.
#[tokio::test]
async fn mail_rows_are_capped_numbers_bounded_and_listings_paged() {
    let hub = start(2048).await;
    let (a, _b) = joined(&hub).await;
    let (p, t) = phone(&hub, &a).await;
    let put = |seq: i64, body: &'static [u8]| as_token(reqwest::Method::PUT, &hub, &t, &format!("/v1/mail/{p}/up/{seq}")).body(body).send();
    assert_eq!(put(1, b"").await.unwrap().status(), StatusCode::BAD_REQUEST, "empty");
    assert_eq!(put(0, b"x").await.unwrap().status(), StatusCode::BAD_REQUEST);
    assert_eq!(put(i64::MAX, b"x").await.unwrap().status(), StatusCode::BAD_REQUEST, "no number left after it");
    assert_eq!(put(super::MAX_SEQ + 1, b"x").await.unwrap().status(), StatusCode::BAD_REQUEST);
    for seq in 1..=1005 { assert_eq!(put(seq, b"x").await.unwrap().status(), StatusCode::NO_CONTENT); }
    let db = rusqlite::Connection::open(hub._dir.path().join("hub.db")).unwrap();
    let (n, first): (i64, i64) = db.query_row("select count(*), min(seq) from mail where phone = ?", [&p], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((n, first), (super::MAILBOX_ROWS, 6));
    let page: Value = a.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p}/up")).send().await.unwrap().json().await.unwrap();
    assert_eq!((page["mail"].as_array().unwrap().len() as i64, page["more"].as_bool(), page["max"].as_i64()), (super::LIST_PAGE, Some(true), Some(1005)));
    let last: Value = a.req(reqwest::Method::GET, &hub, &format!("/v1/mail/{p}/up?after=1000&limit=3")).send().await.unwrap().json().await.unwrap();
    assert_eq!(last["mail"].as_array().unwrap().iter().map(|m| m["seq"].as_i64().unwrap()).collect::<Vec<_>>(), [1001, 1002, 1003]);
    assert_eq!(last["more"], true);
}

/// #14: a phone whose computer is no longer on the hub is gone too, even if its own row was left behind.
#[tokio::test]
async fn a_phone_whose_computer_is_gone_is_refused() {
    let hub = start(2048).await;
    let (a, _b) = joined(&hub).await;
    let (p, t) = phone(&hub, &a).await;
    let db = rusqlite::Connection::open(hub._dir.path().join("hub.db")).unwrap();
    db.execute("delete from devices where id = 'aaaa'", []).unwrap();
    assert_eq!(as_token(reqwest::Method::GET, &hub, &t, &format!("/v1/mail/{p}/down")).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
}

/// #12: six digits a live phone invite holds are never another's.
#[test]
fn an_invite_code_is_unique() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch(super::SCHEMA).unwrap();
    let later = super::now_ms() + 60_000;
    db.execute("insert into phones(id, device, code, expires_at) values('ph-0', 'aaaa', '123456', ?)", [later]).unwrap();
    db.execute("insert into phones(id, device, code, expires_at) values('ph-1', 'aaaa', '222222', ?)", [later]).unwrap();
    let mut draws = vec![123456u32, 222222, 333333].into_iter();
    assert_eq!(super::fresh_code(&db, || Ok(draws.next().unwrap())).unwrap(), "333333");
    // every draw taken: an answer in bounded time, not a loop under the lock
    assert_eq!(super::fresh_code(&db, || Ok(123456)).unwrap_err().status(), StatusCode::SERVICE_UNAVAILABLE);
}

/// A computer holds only a handful of phone invites open at once: a new one replaces its oldest, so invites it could
/// not cancel never block the next.
#[tokio::test]
async fn a_computer_holds_few_phone_invites_open() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    let invite = |d: &Dev| { let r = d.req(reqwest::Method::POST, &hub, "/v1/phones/invite").send(); async move { r.await.unwrap().json::<Value>().await.unwrap() } };
    let mut codes = vec![];
    for _ in 0..=super::INVITES_OPEN { codes.push(invite(&a).await["code"].as_str().unwrap().to_string()); }
    let open = |code: String| { let url = format!("{}/v1/phones/join", hub.url); async move { Client::new().post(url).json(&json!({"code": code})).send().await.unwrap().status() } };
    assert_eq!(open(codes[0].clone()).await, StatusCode::UNAUTHORIZED, "the oldest made room");
    for c in &codes[1..] { assert_eq!(open(c.clone()).await, StatusCode::OK); }
    assert!(invite(&b).await["code"].is_string(), "another computer's are its own");
}

/// #12: wrong joins at once, all released together by a barrier on several threads, are counted as they are let in:
/// no more than the minute's budget gets through.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wrong_joins_at_once_do_not_pass_the_budget_together() {
    let hub = start(2048).await;
    let gate = std::sync::Arc::new(tokio::sync::Barrier::new(30));
    let tries: Vec<_> = (0..30).map(|_| {
        let (url, gate) = (format!("{}/v1/phones/join", hub.url), gate.clone());
        tokio::spawn(async move { gate.wait().await; Client::new().post(url).json(&json!({"code": "999999"})).send().await.unwrap().status() })
    }).collect();
    let mut wrong = 0;
    for t in tries { if t.await.unwrap() == StatusCode::UNAUTHORIZED { wrong += 1; } }
    assert!(wrong <= super::JOIN_FAILS_A_MINUTE, "{wrong} wrong attempts got through");
}

/// P2: a join that succeeds gives its place back to the minute it was let in, not to a later one.
#[test]
fn a_success_gives_back_only_its_own_minutes_place() {
    let hub = super::Hub { cfg: Config { data_dir: std::env::temp_dir(), admin_token: ADMIN.into(), bind: "127.0.0.1:0".parse().unwrap(), max_blob_mb: 4, retain_mb: 4 },
        admin_hash: String::new(), db: std::sync::Mutex::new(rusqlite::Connection::open_in_memory().unwrap()), events: tokio::sync::broadcast::channel(4).0, join_fails: Default::default(), guesses: Default::default(), door: Default::default(), joins: tokio::sync::Semaphore::new(1) };
    let first = hub.join_admit("a").unwrap();
    // that minute ends; a wrong attempt is the first of the next one
    hub.join_fails.lock().unwrap().began = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(61));
    let _wrong = hub.join_admit("a").unwrap();
    hub.join_ok(first, "a");
    let f = hub.join_fails.lock().unwrap();
    assert_eq!((f.all, f.by["a"]), (1, 1), "the late success took a place of the new minute's");
}

/// P1: a hub whose database the first mailbox version made (its mail table has no `bytes`) still lists, takes and
/// trims mail, the messages it held included.
#[tokio::test]
async fn a_hub_upgraded_from_the_first_mailbox_version_keeps_its_mail() {
    let hub = start(2048).await;
    let (a, _b) = joined(&hub).await;
    let (p, t) = phone(&hub, &a).await;
    assert_eq!(as_token(reqwest::Method::PUT, &hub, &t, &format!("/v1/mail/{p}/up/1")).body("aaaa").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    hub._handle.shutdown();
    let db = rusqlite::Connection::open(hub._dir.path().join("hub.db")).unwrap();
    // the mail table as b7f7c50 made it, holding what it held
    db.execute_batch("create table mail_old(phone text not null, dir text not null, seq integer not null, at integer not null, body blob not null, primary key(phone, dir, seq));
        insert into mail_old select phone, dir, seq, at, body from mail; drop table mail; alter table mail_old rename to mail; drop index if exists mail_at;").unwrap();
    db.execute("insert into mail(phone, dir, seq, at, body) values(?1, 'up', 2, ?2, x'0102'), (?1, 'up', 3, ?2, x'010203')", rusqlite::params![p, super::now_ms()]).unwrap();
    db.execute("update phones set up_max = 3 where id = ?", [&p]).unwrap();
    drop(db);
    let cfg = Config { data_dir: hub._dir.path().to_path_buf(), admin_token: ADMIN.into(), bind: "127.0.0.1:0".parse().unwrap(), max_blob_mb: 4, retain_mb: 2048 };
    let (addr, handle) = super::serve(cfg).await.unwrap();
    let again = Hub { url: format!("http://{addr}"), _dir: hub._dir, _handle: handle };
    let list: Value = a.req(reqwest::Method::GET, &again, &format!("/v1/mail/{p}/up")).send().await.unwrap().json().await.unwrap();
    assert_eq!(list["mail"].as_array().unwrap().iter().map(|m| (m["seq"].as_i64().unwrap(), m["bytes"].as_i64().unwrap())).collect::<Vec<_>>(), [(1, 4), (2, 2), (3, 3)]);
    assert_eq!(&as_token(reqwest::Method::GET, &again, &t, &format!("/v1/mail/{p}/up/1")).send().await.unwrap().bytes().await.unwrap()[..], b"aaaa");
    for seq in 4..20 { assert_eq!(as_token(reqwest::Method::PUT, &again, &t, &format!("/v1/mail/{p}/up/{seq}")).body(vec![1u8; super::MAIL_MAX]).send().await.unwrap().status(), StatusCode::NO_CONTENT); }
    let list: Value = a.req(reqwest::Method::GET, &again, &format!("/v1/mail/{p}/up")).send().await.unwrap().json().await.unwrap();
    let total: i64 = list["mail"].as_array().unwrap().iter().map(|m| m["bytes"].as_i64().unwrap()).sum();
    assert!(total <= super::MAILBOX_MAX, "trimmed to the cap, old messages counted: {total}");
}

#[tokio::test]
async fn each_computer_keeps_one_vault_slot_and_deleting_the_computer_takes_it() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    assert_eq!(a.req(reqwest::Method::PUT, &hub, "/v1/vault").body(b"sealed-a1".to_vec()).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(a.req(reqwest::Method::PUT, &hub, "/v1/vault").body(b"sealed-a2".to_vec()).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(b.req(reqwest::Method::PUT, &hub, "/v1/vault").body(b"sealed-b".to_vec()).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let v: Value = b.req(reqwest::Method::GET, &hub, "/v1/vault").send().await.unwrap().json().await.unwrap();
    assert_eq!((&v["aaaa"]["blob"], &v["bbbb"]["blob"]), (&json!(b64(b"sealed-a2")), &json!(b64(b"sealed-b"))), "the newer write replaces its own slot, never another's");
    assert_eq!(reqwest::Client::new().get(format!("{}/v1/vault", hub.url)).send().await.unwrap().status(), StatusCode::UNAUTHORIZED, "{v}");
    assert_eq!(a.req(reqwest::Method::DELETE, &hub, "/v1/devices/aaaa").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let v: Value = b.req(reqwest::Method::GET, &hub, "/v1/vault").send().await.unwrap().json().await.unwrap();
    assert!(v.get("aaaa").is_none() && v.get("bbbb").is_some(), "{v}");
}

#[tokio::test]
async fn each_computer_keeps_one_accounts_slot_beside_its_vault_and_deleting_the_computer_takes_it() {
    let hub = start(2048).await;
    let (a, b) = joined(&hub).await;
    assert_eq!(a.req(reqwest::Method::PUT, &hub, "/v1/accounts").body(b"sealed-a1".to_vec()).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(a.req(reqwest::Method::PUT, &hub, "/v1/accounts").body(b"sealed-a2".to_vec()).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(b.req(reqwest::Method::PUT, &hub, "/v1/vault").body(b"vault-b".to_vec()).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let v: Value = b.req(reqwest::Method::GET, &hub, "/v1/accounts").send().await.unwrap().json().await.unwrap();
    assert_eq!((&v["aaaa"]["blob"], v.get("bbbb")), (&json!(b64(b"sealed-a2")), None), "its own slot, apart from the vault: {v}");
    assert_eq!(reqwest::Client::new().get(format!("{}/v1/accounts", hub.url)).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    assert_eq!(a.req(reqwest::Method::DELETE, &hub, "/v1/devices/aaaa").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    let v: Value = b.req(reqwest::Method::GET, &hub, "/v1/accounts").send().await.unwrap().json().await.unwrap();
    assert!(v.get("aaaa").is_none(), "{v}");
}

/// A vault upload or a phone invite that authenticated just before its computer was deleted writes nothing after
/// the deletion: no vault slot and no phone come back for a computer that is gone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_that_authenticated_before_its_computer_was_deleted_brings_nothing_back() {
    let hub = start(2048).await;
    let (_a, b) = joined(&hub).await;
    for (method, path) in [(reqwest::Method::PUT, "/v1/vault"), (reqwest::Method::POST, "/v1/phones/invite")] {
        let mut dev = Dev::new(if path == "/v1/vault" { "cccc" } else { "dddd" });
        assert_eq!(dev.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
        let (told, told_rx) = tokio::sync::oneshot::channel();
        let (go, go_rx) = tokio::sync::oneshot::channel();
        super::AFTER_AUTH.lock().unwrap().push((hub._dir.path().to_path_buf(), told, go_rx));
        let write = tokio::spawn(dev.req(method, &hub, path).body(b"sealed".to_vec()).send());
        told_rx.await.unwrap();
        assert_eq!(dev.req(reqwest::Method::DELETE, &hub, &format!("/v1/devices/{}", dev.id)).send().await.unwrap().status(), StatusCode::NO_CONTENT);
        go.send(()).unwrap();
        assert_eq!(write.await.unwrap().unwrap().status(), StatusCode::UNAUTHORIZED, "{path}");
    }
    let v: Value = b.req(reqwest::Method::GET, &hub, "/v1/vault").send().await.unwrap().json().await.unwrap();
    assert!(v.get("cccc").is_none(), "{v}");
    let db = rusqlite::Connection::open(hub._dir.path().join("hub.db")).unwrap();
    let orphans: i64 = db.query_row("select count(*) from phones where device not in (select id from devices)", [], |r| r.get(0)).unwrap();
    assert_eq!(orphans, 0);
}

/// The same with the computer deleted and joined again under its id before the write goes on: the write showed the
/// old token, so it takes nothing from the new enrollment.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_authenticated_by_a_token_replaced_since_brings_nothing() {
    let hub = start(2048).await;
    let (_a, b) = joined(&hub).await;
    for (method, path) in [(reqwest::Method::PUT, "/v1/vault"), (reqwest::Method::POST, "/v1/phones/invite")] {
        let mut dev = Dev::new(if path == "/v1/vault" { "eeee" } else { "ffff" });
        assert_eq!(dev.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
        let (told, told_rx) = tokio::sync::oneshot::channel();
        let (go, go_rx) = tokio::sync::oneshot::channel();
        super::AFTER_AUTH.lock().unwrap().push((hub._dir.path().to_path_buf(), told, go_rx));
        let write = tokio::spawn(dev.req(method, &hub, path).body(b"sealed-old".to_vec()).send());
        told_rx.await.unwrap();
        assert_eq!(dev.req(reqwest::Method::DELETE, &hub, &format!("/v1/devices/{}", dev.id)).send().await.unwrap().status(), StatusCode::NO_CONTENT);
        assert_eq!(dev.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK, "joined again, same id, a new token");
        go.send(()).unwrap();
        assert_eq!(write.await.unwrap().unwrap().status(), StatusCode::UNAUTHORIZED, "{path}");
    }
    let v: Value = b.req(reqwest::Method::GET, &hub, "/v1/vault").send().await.unwrap().json().await.unwrap();
    assert!(v.get("eeee").is_none(), "{v}");
    let db = rusqlite::Connection::open(hub._dir.path().join("hub.db")).unwrap();
    assert_eq!(db.query_row("select count(*) from phones where device = 'ffff'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

const STRONG: &str = "0123456789abcdef0123456789abcdef";

async fn health(hub: &Hub) -> String { Client::new().get(format!("{}/health", hub.url)).send().await.unwrap().text().await.unwrap() }

/// F01: a deeply nested body around serde_json's private raw-value key once ended the whole process. It is a bad
/// request like any other, and a join's body is small.
#[tokio::test]
async fn a_nested_join_body_is_refused_and_the_hub_goes_on() {
    let hub = start(2048).await;
    for layers in [0, 5, 20, 40, 60, 80] {
        let mut v = "1".to_string();
        for _ in 0..layers {
            let inner = format!("{}{v}{}", "[".repeat(120), "]".repeat(120)).replace('\\', "\\u005c").replace('"', "\\u0022");
            v = format!("{{\"$serde_json::private::RawValue\":\"{inner}\"}}");
        }
        for (path, max) in [("/v1/join", super::JOIN_BODY_MAX), ("/v1/join/knock", super::PHONE_JOIN_BODY_MAX), ("/v1/phones/join", super::PHONE_JOIN_BODY_MAX)] {
            let body = format!("{{\"device\":{v}}}");
            let long = body.len() > max;
            match Client::new().post(format!("{}{path}", hub.url)).header("content-type", "application/json").body(body).send().await {
                Ok(r) => assert!(r.status().is_client_error(), "{path}, {layers} layers: {}", r.status()),
                // refused by its length alone: the hub may close before all of it is sent
                Err(e) => assert!(long, "{path}, {layers} layers: {e:?}"),
            }
        }
        assert_eq!(health(&hub).await, "ok");
    }
    for (path, max) in [("/v1/join", super::JOIN_BODY_MAX), ("/v1/join/knock", super::PHONE_JOIN_BODY_MAX)] {
        if let Ok(r) = Client::new().post(format!("{}{path}", hub.url)).header("content-type", "application/json").body(vec![b' '; max + 1]).send().await {
            assert_eq!(r.status(), StatusCode::PAYLOAD_TOO_LARGE, "{path}");
        }
    }
    assert_eq!(health(&hub).await, "ok");
}

/// F06: a token the hub does not know is refused on the headers alone, and a removed computer half way through an
/// upload still reads the 401 rather than a dropped connection.
#[tokio::test]
async fn an_unknown_token_is_refused_before_the_body() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let hub = start(2048).await;
    for path in ["/v1/chunks/aaaa/inc1-1-2.jsonl", "/v1/vault", "/v1/mail/ph-x/up/1"] {
        let mut c = tokio::net::TcpStream::connect(hub.url.trim_start_matches("http://")).await.unwrap();
        c.write_all(format!("PUT {path} HTTP/1.1\r\nHost: hub\r\nAuthorization: Bearer nobody\r\nContent-Length: 1000000\r\n\r\n").as_bytes()).await.unwrap();
        let mut b = [0u8; 12];
        tokio::time::timeout(std::time::Duration::from_secs(5), c.read_exact(&mut b)).await.expect("answered without the body").unwrap();
        assert_eq!(&b, b"HTTP/1.1 401", "{path}");
    }
    let (a, _b) = joined(&hub).await;
    assert_eq!(a.req(reqwest::Method::DELETE, &hub, "/v1/devices/aaaa").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    for _ in 0..5 { assert_eq!(a.put_chunk(&hub, "aaaa", "inc1-1-2.jsonl", 1, 2, vec![0; 3 << 20]).await, StatusCode::UNAUTHORIZED); }
}

/// F38: wrong codes from one address hold up neither the admin nor another address; everyone's together have a limit too.
#[tokio::test]
async fn wrong_codes_hold_up_only_whoever_sends_them() {
    let hub = start_with(2048, STRONG).await;
    let guess = |from: String| { let url = format!("{}/v1/phones/join", hub.url); async move { Client::new().post(url).header("x-forwarded-for", format!("10.9.9.9, {from}")).json(&json!({"code": "nope"})).send().await.unwrap().status() } };
    for _ in 0..super::JOIN_FAILS_A_MINUTE { assert_eq!(guess("203.0.113.1".into()).await, StatusCode::UNAUTHORIZED); }
    assert_eq!(guess("203.0.113.1".into()).await, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(guess("203.0.113.2".into()).await, StatusCode::UNAUTHORIZED, "the address the proxy saw, not the ones it was told of");
    for i in 0..super::JOIN_FAILS_A_MINUTE_ALL { guess(format!("198.51.100.{i}")).await; }
    assert_eq!(guess("203.0.113.3".into()).await, StatusCode::TOO_MANY_REQUESTS);
    let mut a = Dev::new("aaaa");
    assert_eq!(a.join(&hub, json!({"admin_token": STRONG})).await, StatusCode::OK);
    assert_eq!(a.join(&hub, json!({"admin_token": "nope"})).await, StatusCode::TOO_MANY_REQUESTS);
}

/// The header counts only from a proxy near the hub: from the internet it is the sender's own word.
#[test]
fn a_forwarded_address_is_believed_from_a_private_one_only() {
    let mut h = axum::http::HeaderMap::new();
    h.insert("x-forwarded-for", "1.1.1.1, 2.2.2.2".parse().unwrap());
    assert_eq!(super::client("172.18.0.2:1".parse().unwrap(), &h), "2.2.2.2");
    assert_eq!(super::client("8.8.8.8:1".parse().unwrap(), &h), "8.8.8.8");
    h.insert("x-forwarded-for", "2001:db8:1:2:3::4".parse().unwrap());
    assert_eq!(super::client("[::ffff:127.0.0.1]:1".parse().unwrap(), &h), "20010db800010002", "one IPv6 host has a whole /64");
}

/// F39: a short admin token goes on working, but it cannot be guessed at as a bearer token without limit; computers
/// are not held up, and a long one never is.
#[tokio::test]
async fn a_short_admin_token_is_not_guessed_at_without_limit() {
    for (admin, after) in [(ADMIN, StatusCode::UNAUTHORIZED), (STRONG, StatusCode::OK)] {
        let hub = start_with(2048, admin).await;
        let mut a = Dev::new("aaaa");
        assert_eq!(a.join(&hub, json!({"admin_token": admin})).await, StatusCode::OK);
        assert_eq!(as_token(reqwest::Method::GET, &hub, admin, "/v1/devices").send().await.unwrap().status(), StatusCode::OK);
        for i in 0..super::WEAK_TOKEN_GUESSES_A_MINUTE { assert_eq!(as_token(reqwest::Method::GET, &hub, &format!("guess-{i}"), "/v1/devices").send().await.unwrap().status(), StatusCode::UNAUTHORIZED); }
        assert_eq!(as_token(reqwest::Method::GET, &hub, admin, "/v1/devices").send().await.unwrap().status(), after);
        assert_eq!(a.req(reqwest::Method::GET, &hub, "/v1/devices").send().await.unwrap().status(), StatusCode::OK);
    }
}

/// F40: a computer's transcripts have a quota by what they take on the hub: past it the oldest go, the newest stays.
/// A hub from before the quota counts the ones it holds.
#[tokio::test]
async fn transcripts_have_a_quota_and_those_of_an_older_hub_count() {
    let hub = start(1).await;
    let (a, _b) = joined(&hub).await;
    let put = |hub: &Hub, key: &str| a.req(reqwest::Method::PUT, hub, &format!("/v1/transcripts/aaaa/{key}")).header("X-Sha256", "s").header("X-Bytes", "1").body(vec![7u8; 5000]).send();
    for key in ["one", "two"] { assert_eq!(put(&hub, key).await.unwrap().status(), StatusCode::NO_CONTENT); }
    hub._handle.shutdown();
    let db = rusqlite::Connection::open(hub._dir.path().join("hub.db")).unwrap();
    db.execute_batch("alter table transcripts drop column stored").unwrap();
    let cfg = Config { data_dir: hub._dir.path().to_path_buf(), admin_token: ADMIN.into(), bind: "127.0.0.1:0".parse().unwrap(), max_blob_mb: 4, retain_mb: 1 };
    let (addr, handle) = super::serve(cfg).await.unwrap();
    let hub = Hub { url: format!("http://{addr}"), _dir: hub._dir, _handle: handle };
    let stored = |db: &rusqlite::Connection| -> Vec<(String, i64)> { db.prepare("select key, stored from transcripts order by key").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect() };
    assert_eq!(stored(&db), [("one".into(), 5000), ("two".into(), 5000)], "read from the files");
    // the first takes the whole quota
    db.execute("update transcripts set stored = ?, at = 1 where key = 'one'", [(super::TRANSCRIPTS_MIN_MB * super::MB) as i64]).unwrap();
    assert_eq!(put(&hub, "three").await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(stored(&db), [("three".into(), 5000), ("two".into(), 5000)]);
    assert_eq!(std::fs::read_dir(hub._dir.path().join("blobs/aaaa/transcripts")).unwrap().count(), 2, "its file went too");
}

/// F41: a chunk's or a transcript's bytes are written before the database is locked, so others are answered
/// meanwhile; a computer deleted in that time leaves neither a row nor a file.
#[tokio::test]
async fn a_blob_write_holds_nobody_up_and_brings_nothing_back() {
    let hub = start(2048).await;
    let (_a, b) = joined(&hub).await;
    for path in ["/v1/chunks/cccc/inc1-1-2.jsonl", "/v1/transcripts/cccc/claude/p/s1"] {
        let mut dev = Dev::new("cccc");
        assert_eq!(dev.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
        let (told, told_rx) = tokio::sync::oneshot::channel();
        let (go, go_rx) = tokio::sync::oneshot::channel();
        super::AFTER_AUTH.lock().unwrap().push((hub._dir.path().to_path_buf(), told, go_rx));
        let write = tokio::spawn(dev.req(reqwest::Method::PUT, &hub, path).header("X-From", 1).header("X-To", 2).header("X-Sha256", "s").header("X-Sig", "g").header("X-Bytes", 6).body("sealed").send());
        told_rx.await.unwrap();
        assert_eq!(b.req(reqwest::Method::GET, &hub, "/v1/devices").send().await.unwrap().status(), StatusCode::OK);
        assert_eq!(dev.req(reqwest::Method::DELETE, &hub, "/v1/devices/cccc").send().await.unwrap().status(), StatusCode::NO_CONTENT);
        assert_eq!(dev.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK, "joined again, same id, a new token");
        go.send(()).unwrap();
        assert_eq!(write.await.unwrap().unwrap().status(), StatusCode::UNAUTHORIZED, "{path}");
        assert!(!hub._dir.path().join("blobs/cccc").exists());
    }
    let db = rusqlite::Connection::open(hub._dir.path().join("hub.db")).unwrap();
    assert_eq!(db.query_row("select (select count(*) from chunks) + (select count(*) from transcripts)", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

/// F42: the events socket of a computer that is removed, or joined again under a new token, closes; its own record
/// changing does not close it, and the others' stay open.
#[tokio::test]
async fn a_removed_computers_events_socket_closes() {
    let hub = start(2048).await;
    let (a, mut b) = joined(&hub).await;
    let open = |token: &str| {
        let mut req = format!("{}/v1/events", hub.url.replacen("http", "ws", 1)).into_client_request().unwrap();
        req.headers_mut().insert("Authorization", format!("Bearer {token}").parse().unwrap());
        async move { tokio_tungstenite::connect_async(req).await.unwrap().0 }
    };
    let (mut wa, mut wb) = (open(&a.token).await, open(&b.token).await);
    // the next text, or None once it closed
    macro_rules! next { ($ws:expr) => { tokio::time::timeout(std::time::Duration::from_secs(5), $ws.next()).await.expect("it neither spoke nor closed").and_then(|m| m.ok()).filter(|m| m.is_text()).map(|m| m.to_string()) } }
    assert_eq!(b.req(reqwest::Method::PUT, &hub, "/v1/devices/bbbb").json(&b.record_at(2)).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert!(next!(wa).is_some() && next!(wb).is_some(), "its own record changed: still open");
    // a computer's post for the others is told at once; a transcript is not
    for key in ["claude", "hrm-mail"] {
        assert_eq!(b.req(reqwest::Method::PUT, &hub, &format!("/v1/transcripts/bbbb/{key}")).header("X-Sha256", "x").header("X-Bytes", "1").body("x").send().await.unwrap().status(), StatusCode::NO_CONTENT);
    }
    for ws in [&mut wa, &mut wb] { assert!(next!(ws).is_some_and(|m| m.contains("post") && m.contains("bbbb"))); }
    assert_eq!(b.join(&hub, json!({"admin_token": ADMIN})).await, StatusCode::OK);
    assert!(next!(wa).is_some());
    assert_eq!(next!(wb), None, "its token was replaced");
    let mut wb = open(&b.token).await;
    assert_eq!(Client::new().delete(format!("{}/v1/devices/bbbb", hub.url)).bearer_auth(ADMIN).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(next!(wb), None, "it was removed");
    assert!(next!(wa).is_some_and(|m| m.contains("bbbb")), "the others hear of it");
}
