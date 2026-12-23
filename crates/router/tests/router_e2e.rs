//! The router end to end: real HTTP into the router, mock upstream providers behind it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use hrm_core::registry::{Provider, Route};
use hrm_core::Ctx;
use serde_json::{json, Value};

#[derive(Default)]
struct Hits {
    fail: AtomicUsize,
    anth: AtomicUsize,
    oai: AtomicUsize,
}

async fn fail(State(h): State<Arc<Hits>>) -> Response {
    h.fail.fetch_add(1, Ordering::SeqCst);
    (StatusCode::INTERNAL_SERVER_ERROR, "boom").into_response()
}

async fn bad() -> Response { (StatusCode::BAD_REQUEST, "prompt is too long").into_response() }

async fn limited() -> Response { (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "7")], "slow down").into_response() }

async fn denied() -> Response { (StatusCode::UNAUTHORIZED, "the key is not valid").into_response() }

/// A failure the way some OpenAI-format providers send it: status 200, an `error` and no `choices`.
async fn oai_err() -> Response { Json(json!({"error": {"message": "the model is overloaded", "code": 503}})).into_response() }

/// The same in a stream: the first event is the error, given as a string.
async fn sse_err() -> Response { ([("content-type", "text/event-stream")], ": waiting\n\ndata: {\"error\":\"overloaded\"}\n\n").into_response() }

/// An Anthropic-format stream that starts well and then reports an error.
async fn anth_broken() -> Response {
    ([("content-type", "text/event-stream")], "event: message_start\ndata: {\"type\":\"message_start\"}\n\nevent: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"busy\"}}\n\n").into_response()
}

/// Sends the caller on: to the same host, or to the same server under another host's name.
async fn moved(axum::extract::Path(to): axum::extract::Path<String>, headers: HeaderMap) -> Response {
    let port = headers.get("host").unwrap().to_str().unwrap().rsplit(':').next().unwrap().to_string();
    let host = if to == "same" { "127.0.0.1" } else { "localhost" };
    (StatusCode::TEMPORARY_REDIRECT, [("location", format!("http://{host}:{port}/anth/v1/messages"))]).into_response()
}

async fn anth(State(h): State<Arc<Hits>>, headers: HeaderMap, Json(req): Json<Value>) -> Response {
    h.anth.fetch_add(1, Ordering::SeqCst);
    assert_eq!(headers.get("x-api-key").unwrap(), "key-anth", "the provider key is injected");
    Json(json!({"id": "msg_a", "type": "message", "role": "assistant", "model": req["model"], "content": [{"type": "text", "text": "from anthropic"}],
        "stop_reason": "end_turn", "usage": {"input_tokens": 11, "output_tokens": 3}})).into_response()
}

async fn oai(State(h): State<Arc<Hits>>, headers: HeaderMap, Json(req): Json<Value>) -> Response {
    h.oai.fetch_add(1, Ordering::SeqCst);
    assert_eq!(headers.get("authorization").unwrap(), "Bearer key-oai");
    assert_eq!(req["messages"][0]["role"], "system", "converted to Chat Completions");
    if req["stream"] == true {
        let body = [
            json!({"id": "c", "choices": [{"delta": {"content": "Hel"}}]}),
            json!({"id": "c", "choices": [{"delta": {"content": "lo"}, "finish_reason": "stop"}]}),
            json!({"id": "c", "choices": [], "usage": {"prompt_tokens": 9, "completion_tokens": 2}}),
        ].iter().map(|c| format!("data: {c}\n\n")).collect::<String>() + "data: [DONE]\n\n";
        return ([("content-type", "text/event-stream")], body).into_response();
    }
    Json(json!({"id": "c1", "model": req["model"], "choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": format!("from openai {}", req["model"].as_str().unwrap())}}],
        "usage": {"prompt_tokens": 5, "completion_tokens": 4}})).into_response()
}

/// Answers with what arrived, so a test sees what the router sent on. A streamed Responses answer ends with its usage.
async fn echo(headers: HeaderMap, Json(req): Json<Value>) -> Response {
    let h = |k: &str| headers.get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let usage = json!({"input_tokens": 100, "output_tokens": 7, "input_tokens_details": {"cached_tokens": 60}});
    if req["stream"] == true {
        let done = json!({"type": "response.completed", "response": {"id": "resp_1", "usage": usage}});
        return ([("content-type", "text/event-stream")], format!("event: response.created
data: {{\"type\":\"response.created\"}}

event: response.completed
data: {done}

")).into_response();
    }
    Json(json!({"usage": usage, "got": req, "auth": h("authorization"), "x_api_key": h("x-api-key"), "beta": h("anthropic-beta"), "agent": h("user-agent")})).into_response()
}

/// A server whose models want `max_completion_tokens`, and the reasoning of every earlier answer: it says so, one at a time.
async fn picky(Json(req): Json<Value>) -> Response {
    let no = |why: &str| (StatusCode::BAD_REQUEST, Json(json!({"error": {"message": why}}))).into_response();
    if req.get("max_tokens").is_some() { return no("Unsupported parameter: 'max_tokens' is not supported with this model. Use 'max_completion_tokens' instead."); }
    if req["messages"].as_array().unwrap().iter().any(|m| m["role"] == "assistant" && !m["reasoning_content"].is_string()) { return no("The reasoning_content in the thinking mode must be passed back to the API."); }
    Json(json!({"choices": [{"finish_reason": "stop", "message": {"content": format!("limit {}, thought {}", req["max_completion_tokens"], req["messages"][2]["reasoning_content"])}}]})).into_response()
}

/// An Anthropic-format server that refuses thinking it did not sign.
async fn signer(Json(req): Json<Value>) -> Response {
    if req.to_string().contains("signature") { return (StatusCode::BAD_REQUEST, "messages.1.content.0: Invalid `signature` in `thinking` block").into_response(); }
    Json(json!({"type": "message", "content": [], "usage": {"input_tokens": 1, "output_tokens": 1}})).into_response()
}

/// An answer that takes its time.
async fn slow(State(h): State<Arc<Hits>>) -> Response {
    h.anth.fetch_add(1, Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    Json(json!({"type": "message", "content": [], "usage": {"input_tokens": 11, "output_tokens": 3}})).into_response()
}

/// An Anthropic-format error with status 200.
async fn anth_err() -> Response { Json(json!({"type": "error", "error": {"type": "overloaded_error", "message": "busy"}})).into_response() }

/// The tests share one credential namespace (an environment variable) and clear it when done: one at a time.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Setup {
    _serial: tokio::sync::MutexGuard<'static, ()>,
    _dir: tempfile::TempDir,
    base: String,
    token: String,
    hits: Arc<Hits>,
    ctx: Arc<Ctx>,
}

/// Test keys go even when a test fails, while this test still holds the turn.
impl Drop for Setup {
    fn drop(&mut self) { let _ = hrm_core::secrets::delete_prefix(&hrm_core::secrets::prefix()); }
}

async fn setup() -> Setup {
    let serial = SERIAL.lock().await;
    let dir = tempfile::tempdir().unwrap();
    // one credential namespace for the whole test binary; cleaned at the end of each test
    std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-router-{}", std::process::id()));
    let ctx = Arc::new(Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap());

    let hits = Arc::new(Hits::default());
    let mock = Router::new()
        .route("/fail/v1/messages", post(fail))
        .route("/bad/v1/messages", post(bad))
        .route("/limited/v1/messages", post(limited))
        .route("/denied/v1/messages", post(denied))
        .route("/oaierr/chat/completions", post(oai_err))
        .route("/moved/{to}/v1/messages", post(moved))
        .route("/sseerr/chat/completions", post(sse_err))
        .route("/broken/v1/messages", post(anth_broken))
        .route("/anth/v1/messages", post(anth))
        .route("/oai/chat/completions", post(oai))
        .route("/picky/chat/completions", post(picky))
        .route("/signer/v1/messages", post(signer))
        .route("/slow/v1/messages", post(slow))
        .route("/antherr/v1/messages", post(anth_err))
        .route("/own/v1/messages", post(echo))
        .route("/own/responses", post(echo))
        .with_state(hits.clone());
    let ml = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let up = format!("http://{}", ml.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(ml, mock).await.unwrap() });

    let mut reg = ctx.registry().unwrap();
    let prov = |id: &str, path: &str, format: &str, models: &[&str]| Provider { id: id.into(), name: id.into(), base_url: format!("{up}/{path}"), format: format.into(), models: models.iter().map(|s| s.to_string()).collect(), no_key: false };
    reg.providers = vec![
        prov("p-fail", "fail", "anthropic", &[]),
        prov("p-bad", "bad", "anthropic", &[]),
        prov("p-anth", "anth", "anthropic", &["claude-sonnet-5-5"]),
        prov("p-oai", "oai", "openai", &["gpt-6", "gpt-6-mini"]),
        prov("p-limited", "limited", "anthropic", &[]),
        prov("p-denied", "denied", "anthropic", &[]),
        prov("p-oaierr", "oaierr", "openai", &[]),
        // a server of the user's own that takes no key, and one whose key is not on this computer
        Provider { no_key: true, ..prov("p-open", "own", "anthropic", &[]) },
        prov("p-keyless", "own", "anthropic", &[]),
    ];
    reg.profiles = vec![hrm_core::registry::Profile { name: "acct".into(), label: None, harness: "claude".into(), kind: hrm_core::registry::Kind::Routed, email: None, main: false,
        base_url: None, model: None, route: Some("fo".into()), daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }];
    reg.routes = vec![
        Route { id: "fo".into(), mode: "failover".into(), providers: vec!["p-fail".into(), "p-anth".into()], default_provider: None, auto: false },
        Route { id: "bad".into(), mode: "failover".into(), providers: vec!["p-bad".into(), "p-anth".into()], default_provider: None, auto: false },
        Route { id: "oai".into(), mode: "failover".into(), providers: vec!["p-oai".into()], default_provider: None, auto: false },
        Route { id: "agg".into(), mode: "aggregate".into(), providers: vec!["p-anth".into(), "p-oai".into()], default_provider: Some("p-anth".into()), auto: false },
        Route { id: "limited".into(), mode: "failover".into(), providers: vec!["p-fail".into(), "p-limited".into()], default_provider: None, auto: false },
        Route { id: "denied".into(), mode: "aggregate".into(), providers: vec!["p-denied".into()], default_provider: None, auto: false },
        Route { id: "oaierr".into(), mode: "failover".into(), providers: vec!["p-oaierr".into(), "p-anth".into()], default_provider: None, auto: false },
        Route { id: "open".into(), mode: "failover".into(), providers: vec!["p-open".into()], default_provider: None, auto: false },
        Route { id: "keyless".into(), mode: "failover".into(), providers: vec!["p-keyless".into()], default_provider: None, auto: false },
        Route { id: "oaierr1".into(), mode: "failover".into(), providers: vec!["p-oaierr".into()], default_provider: None, auto: false },
    ];
    ctx.save_registry(&reg).unwrap();
    hrm_core::secrets::set_key(&hrm_core::secrets::provider_target("p-anth"), "key-anth").unwrap();
    hrm_core::secrets::set_key(&hrm_core::secrets::provider_target("p-oai"), "key-oai").unwrap();
    for id in ["p-fail", "p-bad", "p-limited", "p-denied", "p-oaierr"] { hrm_core::secrets::set_key(&hrm_core::secrets::provider_target(id), "x").unwrap(); }
    let token = hrm_core::service::router_token(&ctx).unwrap();

    let rl = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", rl.local_addr().unwrap());
    let c2 = ctx.clone();
    tokio::spawn(async move { hrm_router::serve_on(c2, rl).await.unwrap() });
    Setup { _serial: serial, _dir: dir, base, token, hits, ctx }
}

fn body(model: &str, stream: bool) -> Value {
    json!({"model": model, "max_tokens": 50, "stream": stream, "system": "be brief", "messages": [{"role": "user", "content": "hi"}]})
}

async fn post_msg(s: &Setup, route: &str, b: &Value, token: Option<&str>) -> reqwest::Response {
    let mut r = reqwest::Client::new().post(format!("{}/r/{route}/acct/v1/messages", s.base)).json(b);
    if let Some(t) = token { r = r.bearer_auth(t); }
    r.send().await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn router_end_to_end() {
    let s = setup().await;

    // 1. the launch token is required
    assert_eq!(post_msg(&s, "fo", &body("claude-sonnet-5-5", false), None).await.status(), 401);
    let r = post_msg(&s, "fo", &body("claude-sonnet-5-5", false), Some("wrong")).await;
    assert_eq!(r.status(), 401);
    assert_eq!(r.json::<Value>().await.unwrap()["error"]["type"], "authentication_error");

    // 2. failover: p-fail answers 500, p-anth serves the request
    let r = post_msg(&s, "fo", &body("claude-sonnet-5-5", false), Some(&s.token)).await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["content"][0]["text"], "from anthropic");
    assert_eq!(s.hits.fail.load(Ordering::SeqCst), 1);

    // 3. after three failures the breaker pauses p-fail: no more requests reach it
    for _ in 0..4 {
        assert_eq!(post_msg(&s, "fo", &body("claude-sonnet-5-5", false), Some(&s.token)).await.status(), 200);
    }
    assert_eq!(s.hits.fail.load(Ordering::SeqCst), 3, "paused after three failures");
    let breaker: Value = serde_json::from_str(&s.ctx.db.kv_get("breaker:p-fail").unwrap().unwrap()).unwrap();
    assert_eq!(breaker["state"], "open");

    // 4. a request the provider rejects as invalid is not failed over
    let r = post_msg(&s, "bad", &body("claude-sonnet-5-5", false), Some(&s.token)).await;
    assert_eq!(r.status(), 400);
    assert_eq!(r.json::<Value>().await.unwrap()["error"]["type"], "invalid_request_error");
    let anth_before = s.hits.anth.load(Ordering::SeqCst);
    assert_eq!(anth_before, 5);

    // 5. OpenAI-format provider: converted both ways; the provider's own model is used
    let v: Value = post_msg(&s, "oai", &body("claude-sonnet-5-5", false), Some(&s.token)).await.json().await.unwrap();
    assert_eq!(v["type"], "message");
    assert_eq!(v["content"][0]["text"], "from openai gpt-6");
    assert_eq!(v["usage"]["output_tokens"], 4);

    // a server that takes no key is asked without one; a key that is only missing here is said to be missing
    let v: Value = post_msg(&s, "open", &body("claude-sonnet-5-5", false), Some(&s.token)).await.json().await.unwrap();
    assert_eq!((v["auth"].as_str(), v["x_api_key"].as_str()), (Some(""), Some("")), "{v}");
    let said = post_msg(&s, "keyless", &body("claude-sonnet-5-5", false), Some(&s.token)).await.text().await.unwrap();
    assert!(said.contains("no key for p-keyless is saved on this computer"), "{said}");

    // 6. streaming conversion produces Anthropic events
    let text = post_msg(&s, "oai", &body("claude-sonnet-5-5", true), Some(&s.token)).await.text().await.unwrap();
    let events: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("event: ")).collect();
    assert_eq!(events, vec!["message_start", "content_block_start", "content_block_delta", "content_block_delta", "content_block_stop", "message_delta", "message_stop"]);
    assert!(text.contains("\"text\":\"Hel\"") && text.contains("\"output_tokens\":2"));

    // 7. aggregate: the id names the provider; unknown providers fail instead of falling back
    let v: Value = post_msg(&s, "agg", &body("hm-p-oai--gpt-6-mini", false), Some(&s.token)).await.json().await.unwrap();
    assert_eq!(v["content"][0]["text"], "from openai gpt-6-mini");
    let v: Value = post_msg(&s, "agg", &body("claude-sonnet-5-5", false), Some(&s.token)).await.json().await.unwrap();
    assert_eq!(v["content"][0]["text"], "from anthropic", "no prefix goes to the default provider");
    assert_eq!(post_msg(&s, "agg", &body("hm-p-fail--x", false), Some(&s.token)).await.status(), 404);
    let r = post_msg(&s, "agg", &body("hm-nope--x", false), Some(&s.token)).await;
    assert_eq!(r.status(), 404);
    assert_eq!(r.json::<Value>().await.unwrap()["error"]["type"], "not_found_error");

    // 8. model list for the picker
    let m: Value = reqwest::Client::new().get(format!("{}/r/agg/acct/v1/models", s.base)).bearer_auth(&s.token).send().await.unwrap().json().await.unwrap();
    let ids: Vec<&str> = m["data"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["hm-p-anth--claude-sonnet-5-5", "hm-p-oai--gpt-6", "hm-p-oai--gpt-6-mini"]);

    // 9. every request is logged with its profile and provider
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let log = s.ctx.db.route_log(100).unwrap();
    assert!(log.iter().any(|r| r["provider"] == "p-fail" && r["status"] == 500));
    assert!(log.iter().any(|r| r["provider"] == "p-oai" && r["output"] == 2), "stream usage recorded");
    assert!(log.iter().all(|r| r["profile"] == "acct"));

}

/// F43: a provider's key follows a redirect within its own host only.
#[tokio::test(flavor = "multi_thread")]
async fn a_redirect_to_another_host_does_not_get_the_key() {
    let s = setup().await;
    let mut reg = s.ctx.registry().unwrap();
    let up = reg.providers.iter().find(|p| p.id == "p-oai").unwrap().base_url.trim_end_matches("/oai").to_string();
    for to in ["same", "other"] {
        reg.providers.push(Provider { id: to.into(), name: to.into(), base_url: format!("{up}/moved/{to}"), format: "anthropic".into(), models: vec![], no_key: false });
        reg.routes.push(Route { id: to.into(), mode: "failover".into(), providers: vec![to.into()], default_provider: None, auto: false });
        hrm_core::secrets::set_key(&hrm_core::secrets::provider_target(to), "key-anth").unwrap();
    }
    s.ctx.save_registry(&reg).unwrap();
    assert_eq!(post_msg(&s, "same", &body("m", false), Some(&s.token)).await.status(), 200);
    assert_eq!(s.hits.anth.load(Ordering::SeqCst), 1);
    let r = post_msg(&s, "other", &body("m", false), Some(&s.token)).await;
    assert_eq!(r.status(), 502);
    assert!(r.text().await.unwrap().contains("other answered 307"));
    assert_eq!(s.hits.anth.load(Ordering::SeqCst), 1, "the other host was asked");
}

/// F09: a streamed request whose provider refuses with status 200 goes to the next one, and three refusals, or three
/// answers broken off, pause the provider.
#[tokio::test(flavor = "multi_thread")]
async fn a_stream_that_begins_with_an_error_fails_over_and_counts() {
    let s = setup().await;
    let mut reg = s.ctx.registry().unwrap();
    let up = reg.providers.iter().find(|p| p.id == "p-oai").unwrap().base_url.trim_end_matches("/oai").to_string();
    for (id, path, format) in [("p-sseerr", "sseerr", "openai"), ("p-broken", "broken", "anthropic")] {
        reg.providers.push(Provider { id: id.into(), name: id.into(), base_url: format!("{up}/{path}"), format: format.into(), models: vec![], no_key: true });
    }
    for id in ["p-oaierr", "p-sseerr", "p-broken"] {
        reg.routes.push(Route { id: id.into(), mode: "failover".into(), providers: vec![id.into(), "p-oai".into()], default_provider: None, auto: false });
    }
    s.ctx.save_registry(&reg).unwrap();
    let paused = |id: &str| s.ctx.db.kv_get(&format!("breaker:{id}")).unwrap().is_some_and(|b| b.contains("\"open\""));
    for id in ["p-oaierr", "p-sseerr"] {
        for n in 0..3 {
            assert!(!paused(id), "{id} after {n}");
            let r = post_msg(&s, id, &body("m", true), Some(&s.token)).await;
            assert_eq!(r.status(), 200);
            let text = r.text().await.unwrap();
            assert!(text.contains("\"text\":\"Hel\"") && text.contains("message_stop") && !text.contains("event: error"), "{id}: {text}");
        }
        assert!(paused(id), "{id}");
    }
    // one that begins cannot be taken over by another provider: its error is passed on, and counted
    for _ in 0..3 {
        let text = post_msg(&s, "p-broken", &body("m", true), Some(&s.token)).await.text().await.unwrap();
        assert!(text.contains("message_start") && text.contains("overloaded_error"), "{text}");
    }
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(paused("p-broken"));
    let text = post_msg(&s, "p-broken", &body("m", true), Some(&s.token)).await.text().await.unwrap();
    assert!(text.contains("\"text\":\"Hel\""), "{text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn failures_through_an_aggregate_route_do_not_pause_the_provider_for_failover_routes() {
    let s = setup().await;
    for _ in 0..4 { assert_eq!(post_msg(&s, "denied", &body("hm-p-denied--x", false), Some(&s.token)).await.status(), 401); }
    let open = s.ctx.db.kv_get("breaker:p-denied").unwrap().is_some_and(|b| b.contains("\"open\""));
    assert!(!open, "an aggregate route never skips a provider, so its failures pause it for no one");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_providers_error_keeps_its_status_its_type_and_its_retry_after() {
    let s = setup().await;

    // every provider failed: the last refusal comes back with its retry-after, where it was a 502 a tool retries at once
    let r = post_msg(&s, "limited", &body("m", false), Some(&s.token)).await;
    assert_eq!((r.status().as_u16(), r.headers().get("retry-after").and_then(|v| v.to_str().ok())), (429, Some("7")));
    let v: Value = r.json().await.unwrap();
    assert_eq!((v["type"].as_str(), v["error"]["type"].as_str()), (Some("error"), Some("rate_limit_error")), "{v}");
    assert!(v["error"]["message"].as_str().unwrap().contains("p-limited answered 429"), "{v}");

    // a key the provider refuses is an authentication error, and no retry-after is made up for it
    let r = post_msg(&s, "denied", &body("m", false), Some(&s.token)).await;
    assert_eq!((r.status().as_u16(), r.headers().get("retry-after")), (401, None));
    assert_eq!(r.json::<Value>().await.unwrap()["error"]["type"], "authentication_error");

    // an OpenAI-format error with status 200 is a failure: the next provider answers
    let before = s.hits.anth.load(Ordering::SeqCst);
    let r = post_msg(&s, "oaierr", &body("m", false), Some(&s.token)).await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.json::<Value>().await.unwrap()["content"][0]["text"], "from anthropic");
    assert_eq!(s.hits.anth.load(Ordering::SeqCst), before + 1);

    // with no other provider it is an error with the provider's reason, never an empty answer marked complete
    let r = post_msg(&s, "oaierr1", &body("m", false), Some(&s.token)).await;
    assert_eq!(r.status(), 502);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["error"]["type"], "api_error");
    assert!(v["error"]["message"].as_str().unwrap().contains("the model is overloaded"), "{v}");
    // streamed too: nothing went back yet, so it is a status the tool can act on
    let r = post_msg(&s, "oaierr1", &body("m", true), Some(&s.token)).await;
    assert_eq!(r.status(), 502);
    let text = r.text().await.unwrap();
    assert!(text.contains("the model is overloaded") && !text.contains("message_stop"), "{text}");

    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let log = s.ctx.db.route_log(100).unwrap();
    assert!(log.iter().any(|r| r["provider"] == "p-limited" && r["status"] == 429), "{log:?}");
    assert!(!log.iter().any(|r| r["provider"] == "p-oaierr" && r["status"] == 200), "a failure is not logged as an answer: {log:?}");
}

/// Providers that need no key, each with a route of its own name to it: (id, address, format).
fn add(s: &Setup, list: &[(&str, String, &str)]) {
    let mut reg = s.ctx.registry().unwrap();
    for (id, base_url, format) in list {
        reg.providers.push(Provider { id: id.to_string(), name: id.to_string(), base_url: base_url.clone(), format: format.to_string(), models: vec![], no_key: true });
        reg.routes.push(Route { id: id.to_string(), mode: "failover".into(), providers: vec![id.to_string()], default_provider: None, auto: false });
    }
    s.ctx.save_registry(&reg).unwrap();
}

/// The address of the mock providers.
fn up(s: &Setup) -> String { s.ctx.registry().unwrap().providers.iter().find(|p| p.id == "p-oai").unwrap().base_url.trim_end_matches("/oai").to_string() }

/// The newest log row of a provider, once there is one.
async fn logged(s: &Setup, provider: &str) -> Value {
    for _ in 0..50 {
        if let Some(r) = s.ctx.db.route_log(100).unwrap().into_iter().find(|r| r["provider"] == provider) { return json!(r); }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("{provider} is not in the log");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_names_what_it_misses_is_asked_again_the_way_it_wants() {
    let s = setup().await;
    add(&s, &[("picky", format!("{}/picky", up(&s)), "openai"), ("signer", format!("{}/signer", up(&s)), "anthropic")]);
    let mut b = body("m", false);
    b["messages"] = json!([{"role": "user", "content": "go"},
        {"role": "assistant", "content": [{"type": "thinking", "thinking": "list first", "signature": "theirs"}, {"type": "tool_use", "id": "t", "name": "ls", "input": {}}]},
        {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t", "content": "a"}]}]);
    let v: Value = post_msg(&s, "picky", &b, Some(&s.token)).await.json().await.unwrap();
    assert_eq!(v["content"][0]["text"], "limit 50, thought \"list first\"", "{v}");
    assert_eq!(post_msg(&s, "signer", &b, Some(&s.token)).await.status(), 200);
    assert_eq!(s.ctx.db.route_log(10).unwrap().len(), 2, "one row for each request");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_that_breaks_off_is_a_failure_in_every_format() {
    let s = setup().await;
    let raw = raw_provider().await;
    add(&s, &[("halfway", format!("{raw}/halfway"), "anthropic"), ("failed", format!("{raw}/failed"), "openai"), ("antherr", format!("{}/antherr", up(&s)), "anthropic"), ("late", format!("{raw}/late"), "anthropic")]);
    let text = post_msg(&s, "halfway", &body("m", true), Some(&s.token)).await.text().await.unwrap();
    assert!(text.contains("as it happens\"}}\n\nevent: error\ndata: ") && !text.contains("content_bl\"") && !text.contains("content_blevent"), "the half line is dropped: {text}");
    let row = logged(&s, "halfway").await;
    assert_eq!((&row["status"], &row["input"], &row["output"]), (&json!(502), &json!(10), &json!(10)), "{row}");

    let ask = || reqwest::Client::new().post(format!("{}/r/failed/acct/v1/responses", s.base)).bearer_auth(&s.token).json(&json!({"model": "m", "stream": true, "input": "hi"})).send();
    for _ in 0..3 {
        let text = ask().await.unwrap().text().await.unwrap();
        assert!(text.contains("response.failed") && !text.contains("event: error"), "told in the provider's own words: {text}");
    }
    assert_eq!(logged(&s, "failed").await["status"], 502);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(s.ctx.db.kv_get("breaker:failed").unwrap().is_some_and(|b| b.contains("\"open\"")));

    let r = post_msg(&s, "antherr", &body("m", false), Some(&s.token)).await;
    assert_eq!(r.status(), 502);
    assert!(r.text().await.unwrap().contains("busy"));

    // a finished answer whose input is known only at the end
    let text = post_msg(&s, "late", &body("m", true), Some(&s.token)).await.text().await.unwrap();
    assert!(text.contains("message_stop") && !text.contains("event: error"), "{text}");
    let row = logged(&s, "late").await;
    assert_eq!((&row["status"], &row["input"], &row["output"]), (&json!(200), &json!(100), &json!(8)), "{row}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_whose_client_leaves_is_logged_with_about_what_it_used() {
    let s = setup().await;
    let raw = raw_provider().await;
    add(&s, &[("slow", format!("{}/slow", up(&s)), "anthropic"), ("endless", format!("{raw}/endless"), "openai")]);
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_millis(300)).build().unwrap();
    let post = |route: &str, b: Value| http.post(format!("{}/r/{route}/acct/v1/messages", s.base)).bearer_auth(&s.token).json(&b).send();
    assert!(post("slow", body("m", false)).await.is_err(), "the client gave up");
    let row = logged(&s, "slow").await;
    assert_eq!((&row["status"], &row["input"], &row["output"]), (&json!(499), &json!(11), &json!(3)), "{row}");

    let mut b = body("m", true);
    b["messages"][0]["content"] = json!("x".repeat(4000));
    let r = post("endless", b).await.unwrap();
    assert!(r.text().await.is_err(), "the client gave up");
    let row = logged(&s, "endless").await;
    assert!(row["status"] == 499 && (1000..1100).contains(&row["input"].as_i64().unwrap()) && row["output"].as_i64().unwrap() >= 10, "{row}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cap_counts_running_requests_and_never_guesses_a_spend() {
    let s = setup().await;
    s.ctx.db.kv_set("pricing:catalog", &json!({"anthropic": {"models": {"claude-sonnet-5-5": {"cost": {"input": 1_000_000.0, "output": 1_000_000.0}}}}}).to_string()).unwrap();
    s.ctx.db.kv_set("pricing:at", &hrm_core::util::now_ms().to_string()).unwrap();
    add(&s, &[("slow", format!("{}/slow", up(&s)), "anthropic")]);
    let mut reg = s.ctx.registry().unwrap();
    reg.profiles[0].daily_cap_usd = Some(15.0);
    s.ctx.save_registry(&reg).unwrap();
    // each asks for more than $15 of input by itself: one goes out, those beside it wait for their turn
    let b = body("claude-sonnet-5-5", false);
    let all = futures_util::future::join_all((0..5).map(|_| post_msg(&s, "slow", &b, Some(&s.token)))).await;
    let mut codes: Vec<u16> = all.iter().map(|r| r.status().as_u16()).collect();
    codes.sort();
    assert_eq!(codes, vec![200, 429, 429, 429, 429]);
    assert_eq!(s.hits.anth.load(Ordering::SeqCst), 1);
    // it is over, and cost $14 of the $15: the next one goes out
    assert_eq!(post_msg(&s, "slow", &b, Some(&s.token)).await.status(), 200);

    // a model without a list price is said not to be counted
    reg.profiles[0].daily_cap_usd = Some(1000.0);
    s.ctx.save_registry(&reg).unwrap();
    assert_eq!(post_msg(&s, "slow", &body("gateway-model", false), Some(&s.token)).await.status(), 200);
    assert!(s.ctx.db.events(5).unwrap().iter().any(|e| e["text"].as_str().unwrap().contains("gateway-model has no list price")));

    // a spend that cannot be read is not nothing
    s.ctx.db.with(|c| Ok(c.execute_batch("alter table router_log rename to gone")?)).unwrap();
    let before = s.hits.anth.load(Ordering::SeqCst);
    assert_eq!(post_msg(&s, "slow", &b, Some(&s.token)).await.status(), 503);
    assert_eq!(s.hits.anth.load(Ordering::SeqCst), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_that_is_no_account_is_refused_and_no_body_is_read_without_the_token() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let s = setup().await;
    for path in ["v1/messages", "v1/messages/count_tokens"] {
        let r = reqwest::Client::new().post(format!("{}/r/oai/removed/{path}", s.base)).bearer_auth(&s.token).json(&body("m", false)).send().await.unwrap();
        assert_eq!(r.status(), 404, "{path}");
    }
    assert_eq!(s.hits.oai.load(Ordering::SeqCst), 0);
    // a body that never comes: the answer does not wait for it
    let mut c = tokio::net::TcpStream::connect(s.base.trim_start_matches("http://")).await.unwrap();
    c.write_all(b"POST /r/oai/acct/v1/messages HTTP/1.1\r\nhost: x\r\ncontent-length: 60000000\r\n\r\n{").await.unwrap();
    let mut buf = [0u8; 64];
    let n = tokio::time::timeout(std::time::Duration::from_secs(5), c.read(&mut buf)).await.expect("answered at once").unwrap();
    assert!(String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 401"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_router_answers_while_another_program_holds_the_database() {
    let s = setup().await;
    let other = Ctx::open_at(&s._dir.path().join("data"), &s._dir.path().join("home")).unwrap();
    other.db.with(|c| Ok(c.execute_batch("begin immediate")?)).unwrap();
    // more requests to write about than there are async threads
    let (base, token) = (s.base.clone(), s.token.clone());
    let jobs: Vec<_> = (0..200).map(|_| tokio::spawn(reqwest::Client::new().post(format!("{base}/r/denied/acct/v1/messages")).bearer_auth(&token).json(&body("m", false)).send())).collect();
    let end = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(4)); other.db.with(|c| Ok(c.execute_batch("commit")?)).unwrap(); });
    std::thread::sleep(std::time::Duration::from_secs(2));
    let t = std::time::Instant::now();
    assert_eq!(reqwest::Client::new().get(format!("{}/health", s.base)).send().await.unwrap().text().await.unwrap(), "ok");
    assert!(t.elapsed() < std::time::Duration::from_secs(1), "{:?}", t.elapsed());
    for j in jobs { assert_eq!(j.await.unwrap().unwrap().status(), 401); }
    end.join().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn health_names_the_program_only_to_the_tokens_holder() {
    let s = setup().await;
    let get = |token: Option<&str>| { let mut r = reqwest::Client::new().get(format!("{}/health", s.base)); if let Some(t) = token { r = r.bearer_auth(t); } r.send() };
    assert_eq!(get(None).await.unwrap().text().await.unwrap(), "ok");
    assert_eq!(get(Some("wrong")).await.unwrap().text().await.unwrap(), "ok");
    let named = get(Some(&s.token)).await.unwrap();
    assert_eq!(named.headers().get("x-hrm-version").unwrap(), env!("CARGO_PKG_VERSION"));
    assert!(get(Some("wrong")).await.unwrap().headers().get("x-hrm-version").is_none());
    let named = named.text().await.unwrap();
    assert!(named.strip_prefix("ok\n").is_some_and(|exe| !exe.is_empty()), "the program file follows for the caller with the token");
}

const STOP: &[u8] = b"event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";

/// A provider that answers with a chunked stream cut exactly where the test says, by request path:
/// `/split/...` and `/usage/...` split a line (and a character) across two chunks, `/drop/...` closes mid-answer.
async fn raw_provider() -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                // read the whole request (headers, then content-length bytes of body)
                let mut req = Vec::new();
                let mut buf = [0u8; 8192];
                loop {
                    let n = s.read(&mut buf).await.unwrap();
                    req.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&req).to_string();
                    if let Some(h) = text.find("\r\n\r\n") {
                        let len = text[..h].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                        if req.len() >= h + 4 + len { break; }
                    }
                    if n == 0 { return; }
                }
                let path = String::from_utf8_lossy(&req).split_whitespace().nth(1).unwrap_or("").to_string();
                let word = "مرحبا".as_bytes();
                let (parts, finish): (Vec<Vec<u8>>, bool) = if path.starts_with("/split") {
                    let a = [br#"data: {"id":"c","choices":[{"delta":{"content":""#.as_slice(), &word[..3]].concat();
                    let b = [&word[3..], br#""}}]}

data: {"id":"c","choices":[],"usage":{"prompt_tokens":3,"completion_tokens":5}}

data: [DONE]

"#.as_slice()].concat();
                    (vec![a, b], true)
                } else if path.starts_with("/cached") {
                    (vec![b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":10,\"cache_read_input_tokens\":1000,\"cache_creation_input_tokens\":100,\"output_tokens\":1}}}\n\n".to_vec(),
                        b"event: message_delta\ndata: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":5}}\n\n".to_vec(), STOP.to_vec()], true)
                } else if path.starts_with("/late") {
                    // a gateway that knows the input only at the end
                    (vec![b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":0,\"output_tokens\":0}}}\n\n".to_vec(),
                        b"data: {\"type\":\"message_delta\",\"usage\":{\"input_tokens\":30,\"cache_read_input_tokens\":70,\"output_tokens\":8}}\n\n".to_vec(), STOP.to_vec()], true)
                } else if path.starts_with("/halfway") {
                    // closed cleanly in the middle of a line
                    (vec![b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":10,\"output_tokens\":1}}}\n\n".to_vec(),
                        b"data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"a line of forty characters, as it happens\"}}\n\ndata: {\"type\":\"content_bl".to_vec()], true)
                } else if path.starts_with("/endless") {
                    let more = b"data: {\"id\":\"c\",\"choices\":[{\"delta\":{\"content\":\"forty characters of an answer, every time\"}}]}\n\n".to_vec();
                    (vec![more; 40], true)
                } else if path.starts_with("/failed") {
                    (vec![b"data: {\"type\":\"response.created\"}\n\n".to_vec(), b"data: {\"type\":\"response.failed\",\"response\":{\"error\":{\"code\":\"server_error\",\"message\":\"busy\"}}}\n\n".to_vec()], true)
                } else if path.starts_with("/done") {
                    // finished, then dropped (`/done`), or first held open for six seconds (`/done-held`)
                    let end = if path.starts_with("/done-held") { "data: [DONE]\n\n" } else { "" };
                    let mut parts = vec![format!("data: {{\"id\":\"c\",\"choices\":[{{\"delta\":{{\"content\":\"all\"}},\"finish_reason\":\"stop\"}}]}}\n\n{end}").into_bytes()];
                    if !end.is_empty() { parts.extend(vec![b": still here\n\n".to_vec(); 40]); }
                    (parts, false)
                } else if path.starts_with("/usage") {
                    (vec![b"event: message_delta\ndata: {\"type\":\"message_delta\",\"usage\":{\"output_t".to_vec(), b"okens\":42}}\n\n".to_vec(), STOP.to_vec()], true)
                } else {
                    // `/drop` vanishes, `/cut` ends cleanly: neither finished its answer
                    (vec![br#"data: {"id":"c","choices":[{"delta":{"content":"half"}}]}

"#.to_vec()], path.starts_with("/cut"))
                };
                s.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\n\r\n").await.unwrap();
                for p in parts {
                    let part = [format!("{:x}\r\n", p.len()).as_bytes(), &p, b"\r\n"].concat();
                    // the router has heard enough
                    if s.write_all(&part).await.is_err() { return; }
                    s.flush().await.unwrap();
                    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                }
                if finish { s.write_all(b"0\r\n\r\n").await.unwrap(); }
                // dropping the socket without the last chunk is the provider vanishing mid-answer
            });
        }
    });
    base
}

#[tokio::test(flavor = "multi_thread")]
async fn streams_survive_split_chunks_and_report_a_dropped_provider() {
    let s = setup().await;
    let raw = raw_provider().await;
    let mut reg = s.ctx.registry().unwrap();
    for (id, path, format) in [("p-split", "split", "openai"), ("p-drop", "drop", "openai"), ("p-cut", "cut", "openai"), ("p-usage", "usage", "anthropic")] {
        reg.providers.push(Provider { id: id.into(), name: id.into(), base_url: format!("{raw}/{path}"), format: format.into(), models: vec![], no_key: false });
        reg.routes.push(Route { id: path.into(), mode: "failover".into(), providers: vec![id.into()], default_provider: None, auto: false });
        hrm_core::secrets::set_key(&hrm_core::secrets::provider_target(id), "k").unwrap();
    }
    s.ctx.save_registry(&reg).unwrap();

    // a character split across two chunks arrives whole
    let text = post_msg(&s, "split", &body("m", true), Some(&s.token)).await.text().await.unwrap();
    assert!(text.contains("مرحبا"), "{text}");
    assert!(text.contains("event: message_stop"));

    // a usage line split across two chunks is still counted
    post_msg(&s, "usage", &body("m", true), Some(&s.token)).await.text().await.unwrap();

    // a provider that drops mid-answer, or ends without saying it finished, ends in an error event, not a normal finish
    for route in ["drop", "cut"] {
        let text = post_msg(&s, route, &body("m", true), Some(&s.token)).await.text().await.unwrap();
        assert!(text.contains("event: error") && text.contains("stopped mid-answer"), "{route}: {text}");
        assert!(!text.contains("message_stop"), "{route}: {text}");
    }

    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let log = s.ctx.db.route_log(100).unwrap();
    assert!(log.iter().any(|r| r["provider"] == "p-usage" && r["output"] == 42), "{log:?}");
    assert!(log.iter().any(|r| r["provider"] == "p-drop" && r["status"] == 502), "{log:?}");
    assert!(log.iter().any(|r| r["provider"] == "p-split" && r["output"] == 5 && r["status"] == 200), "{log:?}");

}

#[tokio::test(flavor = "multi_thread")]
async fn a_converted_answer_that_ended_is_whole_however_its_connection_ends() {
    let s = setup().await;
    let raw = raw_provider().await;
    add(&s, &[("done", format!("{raw}/done"), "openai"), ("done-held", format!("{raw}/done-held"), "openai")]);
    for route in ["done", "done-held"] {
        let at = std::time::Instant::now();
        let text = post_msg(&s, route, &body("m", true), Some(&s.token)).await.text().await.unwrap();
        assert!(text.contains("message_stop") && !text.contains("event: error"), "{route}: {text}");
        assert!(at.elapsed() < std::time::Duration::from_secs(4), "{route}: {:?}", at.elapsed());
        assert_eq!(logged(&s, route).await["status"], 200, "{route}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_not_counted_by_its_size_when_the_provider_cannot_count() {
    let s = setup().await;
    let mut b = body("m", false);
    b["messages"] = json!([{"role": "user", "content": [{"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "A".repeat(1_400_000)}}]}]);
    let r = reqwest::Client::new().post(format!("{}/r/oai/acct/v1/messages/count_tokens", s.base)).bearer_auth(&s.token).json(&b).send().await.unwrap();
    let n = r.json::<Value>().await.unwrap()["input_tokens"].as_i64().unwrap();
    assert!((1_000..3_000).contains(&n), "{n}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend() {
    let s = setup().await;
    let raw = raw_provider().await;
    // a dollar a token; cached reads at a tenth and cache writes at a quarter more, as the catalog's defaults
    s.ctx.db.kv_set("pricing:catalog", &json!({"anthropic": {"models": {"claude-sonnet-5-5": {"cost": {"input": 1_000_000.0, "output": 1_000_000.0}}}}}).to_string()).unwrap();
    s.ctx.db.kv_set("pricing:at", &hrm_core::util::now_ms().to_string()).unwrap();
    let mut reg = s.ctx.registry().unwrap();
    reg.providers.push(Provider { id: "p-cached".into(), name: "p-cached".into(), base_url: format!("{raw}/cached"), format: "anthropic".into(), models: vec![], no_key: false });
    reg.routes.push(Route { id: "cached".into(), mode: "failover".into(), providers: vec!["p-cached".into()], default_provider: None, auto: false });
    hrm_core::secrets::set_key(&hrm_core::secrets::provider_target("p-cached"), "k").unwrap();
    s.ctx.save_registry(&reg).unwrap();
    post_msg(&s, "cached", &body("claude-sonnet-5-5", true), Some(&s.token)).await.text().await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let log = s.ctx.db.route_log(10).unwrap();
    assert!(log.iter().any(|r| r["provider"] == "p-cached" && r["input"] == 1110 && r["output"] == 5), "the log shows every token: {log:?}");
    // 10 in + 5 out + 1000 read at $0.10 + 100 written at $1.25
    let spent = hrm_core::dash::spent_today(&s.ctx, "acct").unwrap();
    assert!((spent - 240.0).abs() < 1e-6, "{spent}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daily_cap_stops_a_routed_account_for_the_day() {
    let s = setup().await;
    // a dollar a token in and out, so one answer (11 in, 3 out) costs $14
    s.ctx.db.kv_set("pricing:catalog", &json!({"anthropic": {"models": {"claude-sonnet-5-5": {"cost": {"input": 1_000_000.0, "output": 1_000_000.0}}}}}).to_string()).unwrap();
    s.ctx.db.kv_set("pricing:at", &hrm_core::util::now_ms().to_string()).unwrap();
    let mut reg = s.ctx.registry().unwrap();
    reg.profiles[0].daily_cap_usd = Some(10.0);
    s.ctx.save_registry(&reg).unwrap();
    // under the cap: it goes through
    assert_eq!(post_msg(&s, "fo", &body("claude-sonnet-5-5", false), Some(&s.token)).await.status(), 200);
    assert!((hrm_core::dash::spent_today(&s.ctx, "acct").unwrap() - 14.0).abs() < 1e-6);
    // over it: stopped, said why, and nothing reaches a provider
    let before = s.hits.anth.load(Ordering::SeqCst);
    let r = post_msg(&s, "fo", &body("claude-sonnet-5-5", false), Some(&s.token)).await;
    assert_eq!(r.status(), 429);
    assert!(r.text().await.unwrap().contains("daily cap of $10.00"));
    assert_eq!(s.hits.anth.load(Ordering::SeqCst), before);
    assert!(s.ctx.db.events(5).unwrap().iter().any(|e| e["kind"] == "cap"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_api_key_account_with_its_own_endpoint_is_its_own_route_for_claude_code_and_for_codex() {
    use hrm_core::registry::{Kind, Profile};
    let s = setup().await;
    let mut reg = s.ctx.registry().unwrap();
    let up = reg.providers[0].base_url.trim_end_matches("/fail").to_string();
    let acct = |name: &str, harness: &str, model: Option<&str>, intro: Option<&str>| Profile { name: name.into(), label: None, harness: harness.into(), kind: Kind::ApiKey, email: None, main: false,
        base_url: Some(format!("{up}/own")), model: model.map(String::from), route: None, daily_cap_usd: None, intro: intro.map(String::from), remote_control: false, chrome: false, created_at: 0 };
    reg.profiles.push(acct("mine", "claude", Some("local-m"), Some("You are the team's assistant.")));
    reg.profiles.push(acct("cdx", "codex", None, Some("")));
    reg.profiles.push(acct("asis", "claude", None, None));
    s.ctx.save_registry(&reg).unwrap();
    for n in ["mine", "cdx", "asis"] { hrm_core::secrets::set_key(&hrm_core::secrets::key_target(n), &format!("key-{n}")).unwrap(); }
    let post = |path: &str, b: Value| reqwest::Client::new().post(format!("{}/r/{path}", s.base)).bearer_auth(&s.token)
        .header("anthropic-beta", "claude-code-20250219,interleaved-thinking-2025-05-14").header("user-agent", "claude-cli/2.1.329 (external, cli)").json(&b).send();
    let claude = json!({"model": "claude-haiku-5-5", "max_tokens": 9, "output_config": {"effort": "high"}, "metadata": {"user_id": "device"}, "messages": [{"role": "user", "content": "hi"}], "system": [
        {"type": "text", "text": "x-anthropic-billing-header: cc_version=2.1.329; cc_entrypoint=cli;"},
        {"type": "text", "text": "You are Claude Code, Anthropic's official CLI for Claude."}, {"type": "text", "text": "Use the tools."}]});

    // Claude Code: the account's endpoint, key (both ways: a gateway may take a bearer only) and model; its intro replaced, its own ids gone
    let v: Value = post("~/mine/v1/messages", claude.clone()).await.unwrap().json().await.unwrap();
    assert_eq!((v["auth"].as_str(), v["x_api_key"].as_str()), (Some("Bearer key-mine"), Some("key-mine")), "{v}");
    assert_eq!(v["got"]["model"], "local-m", "its own endpoint knows its own model only");
    assert_eq!(v["got"]["system"], json!([{"type": "text", "text": "You are the team's assistant."}, {"type": "text", "text": "Use the tools."}]));
    assert!(v["got"].get("output_config").is_none(), "a field an endpoint of one's own may refuse: {v}");
    assert!(v["got"].get("metadata").is_none() && v["beta"] == "interleaved-thinking-2025-05-14" && !v["agent"].as_str().unwrap().contains("claude"), "{v}");

    // no intro setting: the request goes on as the tool wrote it
    let v: Value = post("~/asis/v1/messages", claude.clone()).await.unwrap().json().await.unwrap();
    assert_eq!((&v["got"]["system"], &v["got"]["metadata"], v["beta"].as_str()), (&claude["system"], &claude["metadata"], Some("claude-code-20250219,interleaved-thinking-2025-05-14")));

    // Codex: Responses, passed on as they are; "" removes the intro
    let codex = |stream: bool| json!({"model": "qwen", "stream": stream, "reasoning": {"effort": "high", "summary": "auto"}, "client_metadata": {"x-codex-installation-id": "i"}, "instructions": "You are Codex, based on GPT-5.
Be exact.", "input": [
        {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "hi"}]}]});
    let v: Value = post("~/cdx/v1/responses", codex(false)).await.unwrap().json().await.unwrap();
    assert_eq!((v["auth"].as_str(), v["got"]["model"].as_str(), v["got"]["instructions"].as_str()), (Some("Bearer key-cdx"), Some("qwen"), Some("Be exact.")), "{v}");
    assert!(v["got"].get("client_metadata").is_none() && v["got"]["input"] == codex(false)["input"], "{v}");
    assert_eq!(v["got"]["reasoning"], json!({"summary": "auto"}), "the vendor's effort values are not an endpoint's own");
    let text = post("~/cdx/v1/responses", codex(true)).await.unwrap().text().await.unwrap();
    assert!(text.starts_with("event: response.created") && text.contains("event: response.completed"), "the events come back as they were sent: {text}");

    // an account without an endpoint of its own has no such route, and Codex cannot ask an Anthropic-format provider
    assert_eq!(post("~/acct/v1/messages", claude.clone()).await.unwrap().status(), 404);
    let r = post("fo/acct/v1/responses", codex(false)).await.unwrap();
    assert_eq!(r.status(), 502);
    assert!(r.text().await.unwrap().contains("Codex needs an OpenAI-format provider"));

    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let log = s.ctx.db.route_log(100).unwrap();
    assert!(log.iter().any(|r| r["provider"] == "~mine" && r["model"] == "local-m" && r["status"] == 200), "{log:?}");
    assert_eq!(log.iter().filter(|r| r["provider"] == "~cdx" && r["input"] == 100 && r["output"] == 7).count(), 2, "plain and streamed: {log:?}");
}
