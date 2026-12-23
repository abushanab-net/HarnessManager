use super::*;
use companion_proto::push::Kind;
use reqwest::{Client, Method};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

struct FakeProvider(Arc<AtomicUsize>);
impl Provider for FakeProvider {
    async fn send(&self, _: Platform, token: &str, _: Kind, _: &str) -> Result<Delivery> {
        self.0.fetch_add(1, Ordering::SeqCst);
        match token {
            "gone" => Ok(Delivery::InvalidToken),
            "unavailable" => anyhow::bail!("unavailable"),
            _ => Ok(Delivery::Sent),
        }
    }

    async fn check(&self, _: Platform, token: &str) -> Result<Delivery> {
        match token {
            t if t.starts_with("made-up") => Ok(Delivery::InvalidToken),
            "unchecked" => anyhow::bail!("unavailable"),
            _ => Ok(Delivery::Sent),
        }
    }
}

struct Server {
    http: Client,
    url: String,
    sends: Arc<AtomicUsize>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let sends = Arc::new(AtomicUsize::new(0));
        let relay = Relay::new(Connection::open_in_memory().unwrap(), [17; 32], FakeProvider(sends.clone())).unwrap();
        let task = tokio::spawn(async move { axum::serve(listener, router(relay).into_make_service_with_connect_info::<SocketAddr>()).await.unwrap() });
        Self { url, http: Client::new(), sends, task }
    }

    async fn register(&self, token: &str) -> Registration {
        let response = self
            .http
            .post(format!("{}/v1/register", self.url))
            .json(&json!({"platform":"android","token":token}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        response.json().await.unwrap()
    }

    fn wake(&self, r: &Registration, collapse: &str, ts: u64) -> reqwest::RequestBuilder {
        let body = json!({"relay_handle":r.relay_handle,"kind":"needs","collapse_id":collapse}).to_string();
        self.signed(r, Method::POST, push::WAKE_PATH, ts, &body)
    }

    fn signed(&self, r: &Registration, method: Method, path: &str, ts: u64, body: &str) -> reqwest::RequestBuilder {
        let mut key = [0; 32];
        hex::decode_to_slice(&r.secret, &mut key).unwrap();
        self.http
            .request(method.clone(), format!("{}{path}", self.url))
            .header(push::TIMESTAMP, ts)
            .header(push::SIGNATURE, push::signature(&key, method.as_str(), path, ts, body.as_bytes()))
            .body(body.to_owned())
    }
}

/// The address a direct call comes from.
fn here() -> ConnectInfo<SocketAddr> {
    ConnectInfo("127.0.0.1:1".parse().unwrap())
}

async fn status(req: reqwest::RequestBuilder) -> StatusCode {
    req.send().await.unwrap().status()
}

#[tokio::test]
async fn authentication_binds_the_body_method_and_time_and_rejects_concurrent_replay() {
    let s = Server::start().await;
    let r = s.register("phone").await;
    let ts = now_ms();
    assert_eq!(
        status(
            s.wake(&r, "a", ts)
                .body(json!({"relay_handle":r.relay_handle,"kind":"live","collapse_id":"a"}).to_string())
        )
        .await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(status(s.wake(&r, "a", ts - WINDOW_MS)).await, StatusCode::UNAUTHORIZED);
    assert_eq!(status(s.wake(&r, "a", ts + WINDOW_MS)).await, StatusCode::UNAUTHORIZED);
    let (a, b) = tokio::join!(status(s.wake(&r, "a", ts)), status(s.wake(&r, "a", ts)));
    assert!([a, b].contains(&StatusCode::NO_CONTENT) && [a, b].contains(&StatusCode::CONFLICT));
    let path = format!("/v1/register/{}", r.relay_handle);
    assert_eq!(status(s.http.delete(format!("{}{path}", s.url))).await, StatusCode::UNAUTHORIZED);
    assert_eq!(status(s.signed(&r, Method::DELETE, &path, now_ms(), "")).await, StatusCode::NO_CONTENT);
    assert_eq!(status(s.wake(&r, "b", now_ms())).await, StatusCode::NOT_FOUND);
    assert_eq!(s.sends.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn rate_limit_is_per_handle_and_leaves_unregistration_available() {
    let s = Server::start().await;
    let r = s.register("one").await;
    for n in 0..WAKES_PER_MINUTE {
        assert_eq!(status(s.wake(&r, &n.to_string(), now_ms())).await, StatusCode::NO_CONTENT);
    }
    assert_eq!(status(s.wake(&r, "over", now_ms())).await, StatusCode::TOO_MANY_REQUESTS);
    let other = s.register("two").await;
    assert_eq!(status(s.wake(&other, "ok", now_ms())).await, StatusCode::NO_CONTENT);
    let path = format!("/v1/register/{}", r.relay_handle);
    assert_eq!(status(s.signed(&r, Method::DELETE, &path, now_ms(), "")).await, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn only_permanent_token_rejection_removes_the_registration() {
    let s = Server::start().await;
    let gone = s.register("gone").await;
    assert_eq!(status(s.wake(&gone, "first", now_ms())).await, StatusCode::GONE);
    assert_eq!(status(s.wake(&gone, "second", now_ms())).await, StatusCode::NOT_FOUND);
    let temporary = s.register("unavailable").await;
    for id in ["first", "second"] {
        assert_eq!(status(s.wake(&temporary, id, now_ms())).await, StatusCode::SERVICE_UNAVAILABLE);
    }
    assert_eq!(s.sends.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn a_fast_sender_cannot_replay_when_its_rate_limit_slot_expires() {
    let relay = Relay::new(Connection::open_in_memory().unwrap(), [0; 32], FakeProvider(Arc::new(AtomicUsize::new(0))))
        .unwrap();
    let (_, Json(r)) =
        register(State(relay.clone()), here(), HeaderMap::new(), Json(Register { platform: Platform::Ios, token: "a1b2".into() })).await.unwrap();
    let mut key = [0; 32];
    hex::decode_to_slice(&r.secret, &mut key).unwrap();
    // It arrived 61 seconds ago from a sender three seconds ahead of the relay.
    let ts = now_ms() - WINDOW_MS + 2000;
    let body = Bytes::from(json!({"relay_handle":r.relay_handle,"kind":"live","collapse_id":"opaque"}).to_string());
    let mut h = HeaderMap::new();
    h.insert(push::TIMESTAMP, ts.to_string().parse().unwrap());
    h.insert(push::SIGNATURE, push::signature(&key, "POST", push::WAKE_PATH, ts, &body).parse().unwrap());
    assert_eq!(wake(State(relay.clone()), h.clone(), body.clone()).await, Ok(StatusCode::NO_CONTENT));
    relay.db.lock().unwrap().execute("update accepted set received = ?", [(now_ms() - WINDOW_MS - 1) as i64]).unwrap();
    assert_eq!(wake(State(relay), h, body).await, Err(StatusCode::CONFLICT));
}

#[tokio::test]
async fn rotating_a_device_token_invalidates_the_old_handle_and_keeps_its_budget() {
    let s = Server::start().await;
    let old = s.register("phone").await;
    for n in 0..WAKES_PER_MINUTE {
        assert_eq!(status(s.wake(&old, &n.to_string(), now_ms())).await, StatusCode::NO_CONTENT);
    }
    let new = s.register("phone").await;
    assert_ne!(new.relay_handle, old.relay_handle);
    assert_ne!(new.secret, old.secret);
    assert_eq!(status(s.wake(&old, "old", now_ms())).await, StatusCode::NOT_FOUND);
    assert_eq!(status(s.wake(&new, "new", now_ms())).await, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn legacy_duplicates_and_capacity_still_allow_rotating_an_existing_token() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "create table registrations(handle text primary key, platform text, token text);
        insert into registrations values ('first','ios','AB'),('second','ios','ab');",
    )
    .unwrap();
    let relay = Relay::new(db, [9; 32], FakeProvider(Arc::default())).unwrap();
    {
        let db = relay.db.lock().unwrap();
        assert_eq!(db.query_row("select handle from registrations", [], |r| r.get::<_, String>(0)).unwrap(), "second");
        // every place a phone in use, so none can be given up
        db.execute("update registrations set woken=1", []).unwrap();
        db.execute(
            "with recursive n(i) as (values(1) union all select i+1 from n where i+1<?)
            insert into registrations(handle,platform,token,created,woken) select 'h'||i,'android','t'||i,9000000000000,1 from n",
            [MAX_REGISTRATIONS],
        )
        .unwrap();
    }
    let extra = Register { platform: Platform::Android, token: "over-cap".into() };
    assert_eq!(register(State(relay.clone()), here(), HeaderMap::new(), Json(extra)).await.err(), Some(StatusCode::TOO_MANY_REQUESTS));
    assert!(register(State(relay.clone()), here(), HeaderMap::new(), Json(Register { platform: Platform::Ios, token: "AB".into() }))
        .await
        .is_ok());
    assert_eq!(
        relay.db.lock().unwrap().query_row("select count(*) from registrations", [], |r| r.get::<_, i64>(0)).unwrap(),
        MAX_REGISTRATIONS
    );
}

#[tokio::test]
async fn a_full_relay_gives_the_oldest_place_never_used_to_a_new_phone() {
    let relay = Relay::new(Connection::open_in_memory().unwrap(), [0; 32], FakeProvider(Arc::default())).unwrap();
    let fill = |woken: &str| {
        let db = relay.db.lock().unwrap();
        db.execute("delete from registrations", []).unwrap();
        db.execute(
                &format!(
                    "with recursive n(i) as (values(1) union all select i+1 from n where i<?1)
                    insert or replace into registrations select 'h'||i,'android','t'||i,?2,{woken} from n"
                ),
                params![MAX_REGISTRATIONS, now_ms() as i64 - 1000],
            )
            .unwrap();
    };
    let new = |token: &str| {
        register(State(relay.clone()), here(), HeaderMap::new(), Json(Register { platform: Platform::Android, token: token.into() }))
    };
    // made just now, as a flood of made-up tokens would be: a new phone still gets in
    fill("case when i=1 then 1 end");
    assert!(new("phone").await.is_ok());
    let left = |token: &str| -> bool {
        let db = relay.db.lock().unwrap();
        db.query_row("select exists(select 1 from registrations where token=?)", [token], |r| r.get(0)).unwrap()
    };
    assert!(left("t1") && left("phone") && !left("t2") && left("t3"), "the oldest never used goes; a phone a push reached keeps its place");
    // a phone registering again counts as new: the next to go is the oldest after it
    assert!(new("t3").await.is_ok());
    assert!(new("phone-2").await.is_ok());
    assert!(left("t3") && !left("t4"), "the phone that registered again kept its place");
    fill("1");
    assert_eq!(new("other").await.err(), Some(StatusCode::TOO_MANY_REQUESTS), "every place is a phone in use");
}

/// A flood from one address, or from many, gets only the minute's registrations; a phone elsewhere still registers.
#[tokio::test]
async fn registrations_are_limited_per_address_and_in_all() {
    let relay = Relay::new(Connection::open_in_memory().unwrap(), [0; 32], FakeProvider(Arc::default())).unwrap();
    let from = |ip: &str, token: String| {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", ip.parse().unwrap());
        // the proxy in front, on a private address
        register(State(relay.clone()), ConnectInfo("172.18.0.2:4000".parse().unwrap()), h, Json(Register { platform: Platform::Android, token }))
    };
    for n in 0..REGISTERS_PER_MINUTE {
        assert!(from("203.0.113.7", format!("flood-{n}")).await.is_ok());
    }
    assert_eq!(from("203.0.113.7", "flood-x".into()).await.err(), Some(StatusCode::TOO_MANY_REQUESTS));
    assert!(from("198.51.100.1", "phone".into()).await.is_ok(), "another address has its own budget");
    let spread = |n: u32| format!("203.0.{}.{}", 1 + n / 200, n % 200);
    // tokens the provider does not know take no place and leave everyone's budget to real phones
    for n in 0..REGISTERS_PER_MINUTE_ALL {
        assert_eq!(from(&spread(n), format!("made-up-{n}")).await.err(), Some(StatusCode::BAD_REQUEST));
    }
    assert!(from("198.51.100.2", "phone-2".into()).await.is_ok(), "made-up tokens spent nothing of the minute's budget for all");
    assert!(from("198.51.100.3", "unchecked".into()).await.is_ok(), "a token that cannot be checked now is let in");
    for n in 0..REGISTERS_PER_MINUTE_ALL {
        let _ = from(&spread(n), format!("spread-{n}")).await;
    }
    assert_eq!(from("198.51.100.4", "late".into()).await.err(), Some(StatusCode::TOO_MANY_REQUESTS), "the minute's budget for all is spent");
    assert_eq!(relay.db.lock().unwrap().query_row("select count(*) from registrations where token like 'made-up%'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[tokio::test]
async fn a_push_that_arrived_marks_the_registration_as_used() {
    let relay = Relay::new(Connection::open_in_memory().unwrap(), [17; 32], FakeProvider(Arc::default())).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = router(relay.clone());
    let task = tokio::spawn(async move { axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap() });
    let s = Server { url, http: Client::new(), sends: Arc::default(), task };
    let woken = |token: &str| -> Option<i64> {
        relay
            .db
            .lock()
            .unwrap()
            .query_row("select woken from registrations where token=?", [token], |r| r.get(0))
            .unwrap()
    };
    for (token, reached) in [("phone", true), ("unavailable", false)] {
        let r = s.register(token).await;
        status(s.wake(&r, "a", now_ms())).await;
        assert_eq!(woken(token).is_some(), reached, "{token}");
    }
}

#[tokio::test]
async fn bad_auth_is_limited_across_wakes_and_deletes() {
    let s = Server::start().await;
    let r = s.register("phone").await;
    let path = format!("/v1/register/{}", r.relay_handle);
    for _ in 0..AUTH_FAILURES_PER_MINUTE {
        assert_eq!(status(s.http.delete(format!("{}{path}", s.url))).await, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(status(s.wake(&r, "bad", now_ms() - WINDOW_MS)).await, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(s.sends.load(Ordering::SeqCst), 0);
    // others' failures hold up no one who signs rightly
    assert_eq!(status(s.wake(&r, "wake", now_ms())).await, StatusCode::NO_CONTENT);
    assert_eq!(status(s.signed(&r, Method::DELETE, &path, now_ms(), "")).await, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_phone_registers_as_the_app_does_and_its_computer_wakes_it_for_each_kind() {
    let s = Server::start().await;
    // the app's own call (companion-proto, through the bridge), not this file's helper
    let r = push::register(&s.url, "android", "fcm-token").await.unwrap();
    assert_eq!((r.relay_handle.len(), r.secret.len()), (48, 64));
    for (n, kind) in ["needs", "low", "reset", "switch", "live"].into_iter().enumerate() {
        let body = json!({"relay_handle":r.relay_handle,"kind":kind,"collapse_id":format!("c{n}")}).to_string();
        assert_eq!(status(s.signed(&r, Method::POST, push::WAKE_PATH, now_ms(), &body)).await, StatusCode::NO_CONTENT);
    }
    assert_eq!(s.sends.load(Ordering::SeqCst), 5);
    let body = json!({"relay_handle":r.relay_handle,"kind":"finished","collapse_id":"x"}).to_string();
    assert_eq!(status(s.signed(&r, Method::POST, push::WAKE_PATH, now_ms(), &body)).await, StatusCode::BAD_REQUEST);
    assert!(push::register("http://example.com", "android", "t").await.is_err(), "plain HTTP goes only to a private address");
    assert!(push::register(&s.url, "windows", "t").await.is_err());
}
