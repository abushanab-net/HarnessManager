//! The local router: `http://127.0.0.1:<port>/r/<route>/<profile>`. API-key providers only; subscription
//! logins never pass through it. Requests carry the launch token; failover uses a circuit breaker per
//! provider; aggregate routes pick the provider from a `hm-<provider>--<model>` id and never fall back.
//! Claude Code and Pi send Anthropic Messages (converted for an OpenAI-format provider); Codex sends OpenAI
//! Responses, passed on as they are. An API-key account with an endpoint of its own is the route `~`.

pub mod convert;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use anyhow::Result;
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use hrm_core::registry::{Provider, Route, OWN_ROUTE};
use hrm_core::{service, Ctx};
use serde_json::{json, Value};

const FAILS_TO_OPEN: u32 = 3;
const OPEN_FOR: Duration = Duration::from_secs(60);

#[derive(Default, Clone)]
struct Breaker {
    failures: u32,
    open_until: Option<Instant>,
}

pub struct AppState {
    ctx: Arc<Ctx>,
    client: reqwest::Client,
    breakers: Mutex<HashMap<String, Breaker>>,
    /// One breaker change is written at a time, in the order they were made.
    saving: Mutex<()>,
    /// What each capped account's unfinished requests cost at least, in dollars.
    running: Mutex<HashMap<String, f64>>,
}

/// One unfinished request in `AppState::running`; it leaves when this is dropped.
struct Running { st: Arc<AppState>, profile: String, usd: f64 }

impl Running {
    /// Also what the account's requests before this one cost.
    fn new(st: Arc<AppState>, profile: String, usd: f64) -> (f64, Running) {
        let mut map = st.running.lock().unwrap();
        let sum = map.entry(profile.clone()).or_default();
        let before = *sum;
        *sum += usd;
        drop(map);
        (before, Running { st, profile, usd })
    }
}

impl Drop for Running {
    fn drop(&mut self) { if let Some(sum) = self.st.running.lock().unwrap().get_mut(&self.profile) { *sum = (*sum - self.usd).max(0.0); } }
}

/// The database and the credential store are read and written off the async threads: a write waits up to ten seconds for
/// another program's, and every answer would stop with it.
async fn off_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> { tokio::task::spawn_blocking(f).await.ok() }

impl AppState {
    fn allowed(&self, provider: &str) -> bool {
        let mut map = self.breakers.lock().unwrap();
        let Some(b) = map.get_mut(provider) else { return true };
        match b.open_until {
            // half-open: this request is the one probe; others skip the provider until it reports back
            Some(t) if Instant::now() >= t => { b.open_until = Some(Instant::now() + OPEN_FOR); true }
            Some(_) => false,
            None => true,
        }
    }

    fn report(&self, provider: &str, ok: bool) {
        let _saving = self.saving.lock().unwrap();
        let (b, was_open) = {
            let mut map = self.breakers.lock().unwrap();
            let b = map.entry(provider.into()).or_default();
            let was_open = b.open_until.is_some();
            if ok { *b = Breaker::default(); } else {
                b.failures += 1;
                if b.failures >= FAILS_TO_OPEN { b.open_until = Some(Instant::now() + OPEN_FOR); }
            }
            (b.clone(), was_open)
        };
        if ok && was_open { let _ = self.ctx.db.event("ok", "router", &format!("{provider} answers again; the router uses it once more.")); }
        if !ok && b.failures == FAILS_TO_OPEN { let _ = self.ctx.db.event("bad", "router", &format!("{provider} paused after {FAILS_TO_OPEN} failures in a row.")); }
        let open = b.open_until.map(|t| Instant::now() < t).unwrap_or(false);
        // when it is tried again, as a time Harness Manager can show
        let retry_at = b.open_until.map(|t| hrm_core::util::now_ms() + t.saturating_duration_since(Instant::now()).as_millis() as i64);
        let _ = self.ctx.db.kv_set(&format!("breaker:{provider}"), &json!({"state": if open { "open" } else { "closed" }, "failures": b.failures, "retry_at": retry_at}).to_string());
    }

    /// A streamed answer began: the provider is no longer skipped, but its failures are forgotten only when an answer
    /// also ends well (`report`), so one that always breaks off half way is paused in the end.
    fn begun(&self, provider: &str) {
        let _saving = self.saving.lock().unwrap();
        let failures = {
            let mut map = self.breakers.lock().unwrap();
            let Some(b) = map.get_mut(provider).filter(|b| b.open_until.is_some()) else { return };
            b.open_until = None;
            b.failures
        };
        let _ = self.ctx.db.event("ok", "router", &format!("{provider} answers again; the router uses it once more."));
        let _ = self.ctx.db.kv_set(&format!("breaker:{provider}"), &json!({"state": "closed", "failures": failures, "retry_at": null}).to_string());
    }

    /// The provider answered: a failover that got here is told.
    fn served(&self, provider: &str, profile: &str, tried: &[String]) {
        if !tried.is_empty() {
            let _ = self.ctx.db.event("warn", "router", &format!("{profile} failed over from {} to {provider}. No request lost.", tried.join(" and ")));
        }
    }
}

/// Redirects within the provider's own host only (a path, or http to https): the key goes along with each, and no other
/// host may have it.
fn same_host() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|a| {
        let same = a.previous().last().is_some_and(|from| from.host_str() == a.url().host_str() && (from.scheme() == a.url().scheme() || a.url().scheme() == "https"));
        if same && a.previous().len() <= 5 { a.follow() } else { a.stop() }
    })
}

pub fn router(ctx: Arc<Ctx>) -> Router {
    let state = Arc::new(AppState { ctx, client: reqwest::Client::builder().connect_timeout(Duration::from_secs(10)).read_timeout(Duration::from_secs(300)).redirect(same_host()).build().unwrap(), breakers: Default::default(), saving: Default::default(), running: Default::default() });
    Router::new()
        .route("/r/{route}/{profile}/v1/messages", post(messages))
        .route("/r/{route}/{profile}/v1/responses", post(responses))
        .route("/r/{route}/{profile}/v1/messages/count_tokens", post(count_tokens))
        .route("/r/{route}/{profile}/v1/models", get(models))
        // before the body is read: 64 MB from anyone would fill the memory
        .route_layer(from_fn_with_state(state.clone(), token_only))
        .route("/health", get(health))
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .with_state(state)
}

/// Serve on 127.0.0.1 only: the router injects keys, so it must never listen on the network.
pub async fn serve(ctx: Arc<Ctx>, port: u16) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    service::router_started(&ctx, port)?;
    serve_on(ctx, listener).await
}

pub async fn serve_on(ctx: Arc<Ctx>, listener: tokio::net::TcpListener) -> Result<()> {
    axum::serve(listener, router(ctx)).await?;
    Ok(())
}

fn err(status: StatusCode, kind: &str, msg: impl Into<String>) -> Response {
    (status, Json(json!({"type": "error", "error": {"type": kind, "message": msg.into()}}))).into_response()
}

/// A provider's refusal as the tool should see it: the provider's status, the Anthropic error type for it and
/// its `retry-after`, so a limit is waited out and a refused key is not retried.
fn upstream_err(status: StatusCode, retry_after: Option<&HeaderValue>, msg: String) -> Response {
    let kind = match status.as_u16() {
        400 | 422 => "invalid_request_error",
        401 => "authentication_error",
        403 => "permission_error",
        404 => "not_found_error",
        413 => "request_too_large",
        429 => "rate_limit_error",
        529 => "overloaded_error",
        _ => "api_error",
    };
    let mut r = err(status, kind, msg);
    if let Some(v) = retry_after { r.headers_mut().insert("retry-after", v.clone()); }
    r
}

fn authorized(st: &AppState, headers: &HeaderMap) -> bool {
    let Ok(Some(token)) = st.ctx.db.kv_get("router:token") else { return false };
    let bearer = headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim);
    let key = headers.get("x-api-key").and_then(|v| v.to_str().ok());
    bearer == Some(token.as_str()) || key == Some(token.as_str())
}

async fn token_only(State(st): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    if !authorized(&st, req.headers()) { return err(StatusCode::UNAUTHORIZED, "authentication_error", "missing or wrong router token"); }
    next.run(req).await
}

/// "ok" for anyone; for the token's holder also which program serves, and its version, so Harness Manager can replace a
/// router from another build. The path names the user's folder, so a caller without the token does not get it.
async fn health(State(st): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if !authorized(&st, &headers) { return "ok".into_response(); }
    ([(service::ROUTER_VERSION_HEADER, service::ROUTER_VERSION)], format!("ok\n{}", std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default())).into_response()
}

/// Model a provider should receive: the requested one if it serves it, else its first model.
fn model_for(p: &Provider, requested: &str) -> String {
    if p.models.is_empty() || p.models.iter().any(|m| m == requested) { requested.into() } else { p.models[0].clone() }
}

/// Providers to try, in order, each with the model to send.
fn candidates(reg: &hrm_core::Registry, route: &Route, model: &str) -> Result<Vec<(Provider, String)>, Response> {
    let find = |id: &str| reg.providers.iter().find(|p| p.id == id).cloned();
    if route.mode == "aggregate" {
        if let Some(rest) = model.strip_prefix("hm-") {
            let Some((pid, m)) = rest.split_once("--") else { return Err(err(StatusCode::NOT_FOUND, "not_found_error", format!("unknown model {model}"))) };
            if !route.providers.iter().any(|x| x == pid) {
                return Err(err(StatusCode::NOT_FOUND, "not_found_error", format!("provider {pid} is not in route {}", route.id)));
            }
            let p = find(pid).ok_or_else(|| err(StatusCode::NOT_FOUND, "not_found_error", format!("unknown provider {pid}")))?;
            return Ok(vec![(p, m.to_string())]);
        }
        let pid = route.default_provider.clone().or_else(|| route.providers.first().cloned()).unwrap_or_default();
        let p = find(&pid).ok_or_else(|| err(StatusCode::NOT_FOUND, "not_found_error", "route has no default provider"))?;
        let m = model_for(&p, model);
        return Ok(vec![(p, m)]);
    }
    Ok(route.providers.iter().filter_map(|id| find(id)).map(|p| { let m = model_for(&p, model); (p, m) }).collect())
}

type Tokens = (i64, i64, i64, i64);

/// One request to one provider, as the log has it.
#[derive(Clone)]
struct Ask { route: String, profile: String, provider: String, model: String, started: Instant }

impl Ask {
    /// It ended: logged, and with `ok` the provider's breaker is told how it went.
    async fn ended(&self, st: &Arc<AppState>, status: u16, first: Option<i64>, tokens: Tokens, ok: Option<bool>) {
        let (st, a, ms) = (st.clone(), self.clone(), self.started.elapsed().as_millis() as i64);
        off_thread(move || {
            if let Some(ok) = ok { st.report(&a.provider, ok); }
            let _ = st.ctx.db.log_route(&a.route, &a.profile, &a.provider, &a.model, status as i64, ms, first, tokens);
        }).await;
    }
}

/// About how many tokens a request is: 4 characters each, a picture or a file as 1,500.
fn rough_tokens(v: &Value) -> i64 {
    fn chars(v: &Value) -> usize {
        match v {
            Value::String(s) if s.starts_with("data:") => 6000,
            Value::String(s) => s.len(),
            Value::Array(a) => a.iter().map(chars).sum(),
            Value::Object(o) if o.get("type").is_some_and(|t| t == "base64") => 6000,
            Value::Object(o) => o.iter().map(|(k, v)| k.len() + chars(v)).sum(),
            _ => 4,
        }
    }
    chars(v) as i64 / 4
}

/// The tokens of an answer that broke off. The provider bills them, but says how many only at the end: what it did not
/// say is estimated, `asked` the request's and `unmetered` the bytes of the answer since its last numbers.
fn cut_off(t: Tokens, asked: i64, unmetered: usize) -> Tokens {
    (if t.0 + t.2 + t.3 == 0 { asked } else { t.0 }, t.1.max(unmetered as i64 / 4), t.2, t.3)
}

/// A `usage` as (input, output, cache read, cache write): each apart, as they are priced. The Responses API
/// counts cached input inside `input_tokens`, the Messages API beside it.
fn tokens_of(u: &Value) -> Tokens {
    let n = |k: &str| u[k].as_i64().unwrap_or(0);
    let cached = u["input_tokens_details"]["cached_tokens"].as_i64().unwrap_or(0);
    (n("input_tokens") - cached, n("output_tokens"), n("cache_read_input_tokens") + cached, n("cache_creation_input_tokens"))
}

/// The registry as one account's requests see it: an API-key account that goes through the router by itself
/// has a route of its own (`~`) to one provider, its endpoint. A name that is no account (one removed, or made up to get
/// past a cap) gets nothing.
async fn registry_for(st: &Arc<AppState>, profile: &str) -> Result<hrm_core::Registry, Response> {
    let ctx = st.ctx.clone();
    let mut reg = off_thread(move || hrm_core::Registry::load_bare(&ctx.registry_path())).await.unwrap_or_else(|| Err(anyhow::anyhow!("the account list could not be read")))
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, "api_error", e.to_string()))?;
    if !reg.profiles.iter().any(|p| p.name == profile) { return Err(err(StatusCode::NOT_FOUND, "not_found_error", format!("no account {profile}"))); }
    if let Some(p) = reg.profiles.iter().find(|p| p.name == profile && p.own_route()).map(|p| p.own_provider()) {
        reg.routes.push(Route { id: OWN_ROUTE.into(), mode: "failover".into(), providers: vec![p.id.clone()], default_provider: None, auto: false });
        reg.providers.push(p);
    }
    Ok(reg)
}

/// A provider's key, "" when it takes none; an account's own endpoint (`~<account>`) has the account's.
async fn key_of(p: &Provider) -> Option<String> {
    let p = p.clone();
    off_thread(move || match p.id.strip_prefix(OWN_ROUTE) { Some(account) => hrm_core::secrets::get_key(&hrm_core::secrets::key_target(account)), None => service::provider_key(&p) }).await.flatten()
}

/// `key` as a bearer token; nothing for a server that takes no key.
fn bearer(b: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder { if key.is_empty() { b } else { b.bearer_auth(key) } }

/// A call to an Anthropic-format provider, with its key and the tool's version and beta headers. `plain`: the
/// account's intro is changed, so the beta that only says "Claude Code" is not passed on either.
fn anthropic_call(st: &AppState, p: &Provider, key: &str, path: &str, headers: &HeaderMap, plain: bool) -> reqwest::RequestBuilder {
    let base = p.base_url.trim_end_matches('/');
    let mut b = st.client.post(format!("{base}{path}")).header("anthropic-version",
        headers.get("anthropic-version").and_then(|v| v.to_str().ok()).unwrap_or("2023-06-01"));
    // a gateway may read the key as a bearer token only (MirbadLLM does); Anthropic takes a bearer for a login, never for a key
    if !base.contains("anthropic.com") { b = bearer(b, key); }
    if !key.is_empty() { b = b.header("x-api-key", key); }
    let beta = headers.get("anthropic-beta").and_then(|v| v.to_str().ok()).unwrap_or("");
    let beta: Vec<&str> = beta.split(',').map(str::trim).filter(|t| !t.is_empty() && !(plain && t.starts_with("claude-code"))).collect();
    if !beta.is_empty() { b = b.header("anthropic-beta", beta.join(",")); }
    b
}
const NO_TOKENS: Tokens = (0, 0, 0, 0);

async fn messages(State(st): State<Arc<AppState>>, Path((route_id, profile)): Path<(String, String)>, headers: HeaderMap, body: Bytes) -> Response {
    answer(st, route_id, profile, headers, body, false).await
}

/// Codex's requests: OpenAI Responses, passed to an OpenAI-format provider and back as they are.
async fn responses(State(st): State<Arc<AppState>>, Path((route_id, profile)): Path<(String, String)>, headers: HeaderMap, body: Bytes) -> Response {
    answer(st, route_id, profile, headers, body, true).await
}

/// `relay` in a task of its own: this one ends when the client leaves, and what the provider bills is logged even so.
async fn answer(st: Arc<AppState>, route_id: String, profile: String, headers: HeaderMap, body: Bytes, responses: bool) -> Response {
    let here = Arc::new(());
    let client = Arc::downgrade(&here);
    tokio::spawn(relay(st, route_id, profile, headers, body, responses, client)).await
        .unwrap_or_else(|e| err(StatusCode::INTERNAL_SERVER_ERROR, "api_error", format!("the router failed: {e}")))
}

/// One request to the first provider of the route that answers. `responses`: it is in the Responses shape. `client`: gone
/// when the client is.
async fn relay(st: Arc<AppState>, route_id: String, profile: String, headers: HeaderMap, body: Bytes, responses: bool, client: Weak<()>) -> Response {
    let Ok(mut req) = serde_json::from_slice::<Value>(&body) else { return err(StatusCode::BAD_REQUEST, "invalid_request_error", "body is not JSON") };
    let reg = match registry_for(&st, &profile).await { Ok(r) => r, Err(r) => return r };
    let Some(route) = reg.routes.iter().find(|r| r.id == route_id).cloned() else { return err(StatusCode::NOT_FOUND, "not_found_error", format!("no route {route_id}")) };
    let intro = reg.profiles.iter().find(|p| p.name == profile).and_then(|p| p.intro.clone());
    if let Some(i) = &intro { convert::scrub(&mut req, i); }
    let requested = req["model"].as_str().unwrap_or("").to_string();
    let list = match candidates(&reg, &route, &requested) { Ok(l) => l, Err(r) => return r };
    let asked = rough_tokens(&req);
    // a daily spend cap: nothing more goes out today once it is reached
    let mut running = None;
    if let Some(cap) = reg.profiles.iter().find(|p| p.name == profile).and_then(|p| p.daily_cap_usd) {
        let (st2, who, model) = (st.clone(), profile.clone(), list.first().map(|(_, m)| m.clone()).unwrap_or_default());
        let read = off_thread(move || {
            let prices = hrm_core::pricing::load(&st2.ctx);
            let price = hrm_core::pricing::find(&prices, &model);
            if price.is_none() { let _ = st2.ctx.db.event("warn", "cap", &format!("{who} has a daily cap, but {model} has no list price: what it costs is not counted.")); }
            // the requests still running count too, by what they asked; before the spend is read, so that one ending meanwhile is not missed
            let (before, own) = Running::new(st2.clone(), who.clone(), price.map_or(0.0, |p| p.cost(asked, 0, 0, 0)));
            hrm_core::dash::spent_today(&st2.ctx, &who).map(|spent| (spent, before, own))
        }).await;
        let Some(Ok((spent, before, own))) = read else {
            return err(StatusCode::SERVICE_UNAVAILABLE, "api_error", format!("{profile} has a daily cap, and what it spent today could not be read; try again"));
        };
        if spent >= cap {
            let (st2, text) = (st.clone(), format!("{profile} reached its ${cap:.2} daily cap. The router stops for it until midnight."));
            off_thread(move || st2.ctx.db.event("warn", "cap", &text)).await;
            return err(StatusCode::TOO_MANY_REQUESTS, "rate_limit_error", format!("{profile} reached its daily cap of ${cap:.2} (${spent:.2} spent today); it resets at midnight"));
        }
        if spent + before >= cap {
            return err(StatusCode::TOO_MANY_REQUESTS, "rate_limit_error", format!("{profile} may reach its daily cap of ${cap:.2} with the requests still running (${spent:.2} spent today); try again when they are done"));
        }
        running = Some(own);
    }
    let stream = req["stream"] == true;
    let mut last_error = String::from("no provider is available");
    let failover = route.mode == "failover";
    // providers that failed this request, for the failover event
    let mut tried: Vec<String> = vec![];
    // the last refusal a provider answered with: what the tool gets when every provider failed
    let mut refused: Option<Response> = None;
    for (p, model) in list {
        // nobody waits for the next provider's answer
        if client.strong_count() == 0 { break; }
        if failover && !st.allowed(&p.id) {
            last_error = format!("{} is paused after repeated failures", p.id);
            continue;
        }
        let ask = Ask { route: route_id.clone(), profile: profile.clone(), provider: p.id.clone(), model: model.clone(), started: Instant::now() };
        // an aggregate route never skips a provider, so it does not pause one for failover routes either
        let failed = failover.then_some(false);
        // the registry syncs between computers, the keys do not
        let Some(key) = key_of(&p).await else {
            last_error = format!("no key for {} is saved on this computer; add it in Library › Connections", p.id);
            continue;
        };
        let base = p.base_url.trim_end_matches('/');
        // the request in its own shape, with the model this provider serves
        let own_shape = || {
            let mut body = req.clone();
            body["model"] = json!(model);
            // shortcut: an account's own endpoint that is not the vendor's gets no effort, neither Claude Code's
            // `output_config` nor Codex's `reasoning.effort`: the values are the vendor's, and MirbadLLM answers 500
            // and 400 to "high", which both tools send. The endpoint then uses its own default. Make this a setting
            // of the endpoint when one wants the field.
            if p.id.starts_with(OWN_ROUTE) && !base.contains("anthropic.com") && !base.contains("openai.com") {
                if let Some(o) = body.as_object_mut() {
                    o.remove("output_config");
                    if let Some(r) = o.get_mut("reasoning").and_then(Value::as_object_mut) { r.remove("effort"); }
                }
            }
            body
        };
        if responses && p.format != "openai" {
            last_error = format!("{} takes the Anthropic format; Codex needs an OpenAI-format provider that serves /responses", p.id);
            continue;
        }
        let chat = p.format == "openai" && !responses;
        let mut own = if chat { Value::Null } else { own_shape() };
        // Anthropic signs its thinking and refuses any other, so what another provider thought does not go there
        if base.contains("anthropic.com") { convert::drop_thinking(&mut own, true); }
        let (mut limit, mut reasoning, mut thinking) = (service::max_tokens_name(base), base.contains("deepseek.com"), true);
        let sent = loop {
            let rb = if responses {
                bearer(st.client.post(format!("{base}/responses")), &key).json(&own)
            } else if chat {
                bearer(st.client.post(format!("{base}/chat/completions")), &key).json(&convert::anthropic_to_openai(&req, &model, limit, reasoning))
            } else {
                anthropic_call(&st, &p, &key, "/v1/messages", &headers, intro.is_some()).json(&own)
            };
            let resp = match rb.send().await { Ok(r) => r, Err(e) => break Err(e) };
            let status = resp.status();
            if status.is_success() { break Ok(Ok(resp)); }
            let retry_after = resp.headers().get("retry-after").cloned();
            let text = resp.text().await.unwrap_or_default();
            // servers differ in these three, and each names the one it misses: asked once more the way it wants
            // shortcut: found out again at each request; keep it per provider when the second round trip is felt
            if status == StatusCode::BAD_REQUEST {
                if chat && limit == "max_tokens" && text.contains("max_completion_tokens") { limit = "max_completion_tokens"; continue; }
                if chat && !reasoning && text.contains("reasoning_content") { reasoning = true; continue; }
                if !chat && !responses && thinking && text.contains("signature") { thinking = false; if convert::drop_thinking(&mut own, false) { continue; } }
            }
            break Ok(Err((status, retry_after, text)));
        };
        let resp = match sent {
            Ok(Ok(r)) => r,
            Err(e) => {
                tried.push(p.id.clone());
                ask.ended(&st, 0, None, NO_TOKENS, failed).await;
                last_error = format!("{}: {e}", p.id);
                if failover { continue } else { break }
            }
            Ok(Err((status, retry_after, text))) => {
                let code = status.as_u16();
                // the next provider would reject the same request; do not fail over on these
                if matches!(code, 400 | 413 | 422) {
                    ask.ended(&st, code, None, NO_TOKENS, Some(true)).await;
                    return upstream_err(status, None, format!("{}: {}", p.id, hrm_core::util::truncate(&text, 400)));
                }
                ask.ended(&st, code, None, NO_TOKENS, failed).await;
                tried.push(p.id.clone());
                last_error = format!("{} answered {code}: {}", p.id, hrm_core::util::truncate(&text, 200));
                // a redirect not followed is the provider's fault, not something the tool can act on
                refused = Some(upstream_err(if status.is_redirection() { StatusCode::BAD_GATEWAY } else { status }, retry_after.as_ref(), last_error.clone()));
                if failover { continue } else { break }
            }
        };
        if stream {
            // nothing goes back before the first event: until then the next provider can still answer
            let mut upstream = resp.bytes_stream().boxed();
            match first_event(&mut upstream, chat).await {
                Ok(head) => {
                    let first = ask.started.elapsed().as_millis() as i64;
                    let (st2, id, who) = (st.clone(), p.id.clone(), profile.clone());
                    off_thread(move || { st2.begun(&id); st2.served(&id, &who, &tried); }).await;
                    let upstream = futures_util::stream::iter(head.into_iter().map(Ok)).chain(upstream).boxed();
                    return stream_back(st, upstream, ask, chat, first, failover, asked, running);
                }
                Err(why) => {
                    tried.push(p.id.clone());
                    ask.ended(&st, 502, None, NO_TOKENS, failed).await;
                    last_error = format!("{} answered with an error: {}", p.id, hrm_core::util::truncate(&why, 200));
                    if failover { continue } else { break }
                }
            }
        }
        // a 200 whose body is no answer (not JSON, or an error) is a failure like any other
        let answer = match resp.json::<Value>().await {
            Err(e) => Err(format!("sent a reply that is not JSON: {e}")),
            Ok(v) if chat => match convert::failure(&v) { Some(why) => Err(format!("answered with an error: {why}")), None => Ok(convert::openai_to_anthropic(&v, &model)) },
            // an answer of either format has no error, or a null one
            Ok(v) if !v["error"].is_null() => Err(format!("answered with an error: {}", v["error"]["message"].as_str().map(String::from).unwrap_or_else(|| v["error"].to_string()))),
            Ok(v) => Ok(v),
        };
        let out = match answer {
            Ok(out) => out,
            Err(why) => {
                tried.push(p.id.clone());
                ask.ended(&st, 502, None, NO_TOKENS, failed).await;
                last_error = format!("{} {}", p.id, hrm_core::util::truncate(&why, 200));
                if failover { continue } else { break }
            }
        };
        // not streamed: the first chunk is the whole answer
        let ms = ask.started.elapsed().as_millis() as i64;
        ask.ended(&st, if client.strong_count() == 0 { 499 } else { 200 }, Some(ms), tokens_of(&out["usage"]), Some(true)).await;
        off_thread(move || st.served(&p.id, &profile, &tried)).await;
        return Json(out).into_response();
    }
    refused.unwrap_or_else(|| err(StatusCode::BAD_GATEWAY, "api_error", last_error))
}

type Upstream = futures_util::stream::BoxStream<'static, reqwest::Result<Bytes>>;

/// Read a stream up to its first event: the bytes read, or why this is no answer. A provider can refuse with status
/// 200 too: with an error as the first event, with plain JSON in place of a stream, or with nothing. `chat`: the
/// OpenAI chunks, whose [DONE] with nothing before it is an empty answer.
async fn first_event(upstream: &mut Upstream, chat: bool) -> Result<Vec<Bytes>, String> {
    let (mut head, mut text) = (vec![], Vec::<u8>::new());
    loop {
        let chunk = match upstream.next().await { Some(Ok(c)) => Some(c), Some(Err(e)) => return Err(e.to_string()), None => None };
        let ended = chunk.is_none();
        if let Some(c) = chunk { text.extend_from_slice(&c); head.push(c); }
        // whole lines only, until the end
        let whole = if ended { text.len() } else { text.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1) };
        let lines = String::from_utf8_lossy(&text[..whole]);
        if let Some(data) = lines.lines().filter_map(|l| l.trim().strip_prefix("data:")).map(str::trim).find(|d| !d.is_empty()) {
            if chat && data == "[DONE]" { return Err("the reply is empty".into()); }
            let v = serde_json::from_str::<Value>(data).unwrap_or(Value::Null);
            // the Responses API puts the message beside the type
            let why = convert::stream_error(&v).or_else(|| match v["type"].as_str() {
                Some("error") => Some(&v["message"]),
                Some("response.failed") => Some(&v["response"]["error"]["message"]),
                _ => None,
            }.map(|m| m.as_str().unwrap_or("the provider reported an error").to_string()));
            return why.map_or(Ok(head), Err);
        }
        if ended {
            let v = serde_json::from_slice::<Value>(&text).unwrap_or(Value::Null);
            return Err(convert::stream_error(&v).unwrap_or_else(|| if text.is_empty() { "the reply is empty".into() } else { "the reply is not a stream".into() }));
        }
        // comments only, for this long: whatever it is, the tool may judge it
        if text.len() > 256 * 1024 { return Ok(head); }
    }
}

/// Relay a streaming answer. `chat`: OpenAI chunks, converted to Anthropic events on the fly; any other goes back as it
/// comes, in whole events. `asked`: about how many tokens the request was.
#[allow(clippy::too_many_arguments)]
fn stream_back(st: Arc<AppState>, mut upstream: Upstream, ask: Ask, chat: bool, first: i64, failover: bool, asked: i64, running: Option<Running>) -> Response {
    let s = async_stream_like(move |tx| async move {
        let _running = running;
        // bytes, cut at line ends only: a line, or a multi-byte character, split across chunks waits for its rest
        let mut buf: Vec<u8> = Vec::new();
        let mut conv = convert::StreamConv::new(&ask.model);
        // passed on as it comes: the event not whole yet, and the whole ones to send
        let (mut part, mut whole) = (Vec::<u8>::new(), Vec::<u8>::new());
        // Anthropic format: the input and cache numbers come with message_start, the output grows with message_delta
        let (mut tokens, mut unmetered) = (NO_TOKENS, 0);
        let mut broken = None;
        let first = Some(first);
        // an error event passed on in the provider's own words, and whether the request was at fault, not the provider
        let (mut told, mut ours) = (false, false);
        // the answer's last event came
        let mut stopped = false;
        let mut ended = false;
        while !ended {
            // the last line may come without its line end
            let chunk = match upstream.next().await { Some(Ok(c)) => c, Some(Err(e)) => { broken = Some(e.to_string()); break } None => { ended = true; if buf.is_empty() { break } Bytes::from_static(b"\n") } };
            buf.extend_from_slice(&chunk);
            let mut events: Vec<String> = vec![];
            while let Some(i) = buf.iter().position(|b| *b == b'\n') {
                let raw: Vec<u8> = buf.drain(..=i).collect();
                let line = String::from_utf8_lossy(&raw);
                if !chat {
                    part.extend_from_slice(&raw);
                    if line.trim().is_empty() { whole.append(&mut part); }
                }
                let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else { continue };
                if chat {
                    events.extend(if data == "[DONE]" { conv.finish() } else { serde_json::from_str::<Value>(data).map(|v| conv.feed(&v)).unwrap_or_default() });
                    continue;
                }
                // read on the way for the numbers and the end
                stopped |= data == "[DONE]";
                let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
                stopped |= matches!(v["type"].as_str(), Some("message_stop" | "response.completed" | "response.incomplete")) || v["delta"]["stop_reason"].is_string();
                told |= matches!(v["type"].as_str(), Some("error" | "response.failed"));
                ours |= matches!(v["response"]["error"]["code"].as_str(), Some("context_length_exceeded" | "invalid_prompt"));
                let d = &v["delta"];
                unmetered += [d, &d["text"], &d["thinking"], &d["partial_json"]].iter().find_map(|t| t.as_str()).map_or(0, str::len);
                if v["message"]["usage"].is_object() { tokens = tokens_of(&v["message"]["usage"]); }
                if let Some(o) = v["usage"]["output_tokens"].as_i64() {
                    // a gateway may know the input only now
                    let now = tokens_of(&v["usage"]);
                    let or = |new: i64, old: i64| if new > 0 { new } else { old };
                    tokens = (or(now.0, tokens.0), o, or(now.2, tokens.2), or(now.3, tokens.3));
                    unmetered = 0;
                }
                // Responses: the numbers come once, with the last event
                if v["response"]["usage"].is_object() { tokens = tokens_of(&v["response"]["usage"]); unmetered = 0; }
            }
            if chat { (tokens, unmetered) = ((conv.input_tokens - conv.cache_read, conv.output_tokens, conv.cache_read, 0), conv.unmetered); }
            let out = events.into_iter().map(Bytes::from).chain((!whole.is_empty()).then(|| Bytes::from(std::mem::take(&mut whole))));
            for e in out.collect::<Vec<_>>() {
                if tx.send(Ok(e)).await.is_err() {
                    // 499: the client went away (Esc in Claude Code); the tokens so far were still used
                    ask.ended(&st, 499, first, cut_off(tokens, asked, unmetered), None).await;
                    return;
                }
            }
        }
        // the connection may break after the last event, or after the provider's own error: nothing is missing then
        if !chat && (stopped || told) { broken = None; }
        // an end with neither a reason nor [DONE] is a cut-off (a proxy between closed it), not a finished answer
        else if broken.is_none() && conv.error.is_none() && !(chat && conv.stopped) {
            broken = Some("the stream ended before the answer did".to_string());
        }
        if broken.is_some() { tokens = cut_off(tokens, asked, unmetered); }
        if let Some(e) = broken.or_else(|| conv.error.take()) {
            // never end a cut-off answer as if it were complete; the half event before it is dropped
            let ev = json!({"type": "error", "error": {"type": "api_error", "message": format!("{} stopped mid-answer: {e}", ask.provider)}});
            let _ = tx.send(Ok(Bytes::from(format!("event: error\ndata: {ev}\n\n")))).await;
            ask.ended(&st, 502, first, tokens, failover.then_some(false)).await;
            return;
        }
        if chat {
            for e in conv.finish() { let _ = tx.send(Ok(Bytes::from(e))).await; }
        }
        // the last event may come without its blank line
        else if !part.is_empty() { let _ = tx.send(Ok(Bytes::from(part))).await; }
        let ok = if told && !ours { failover.then_some(false) } else { Some(true) };
        ask.ended(&st, if told { 502 } else { 200 }, first, tokens, ok).await;
    });
    Response::builder().header("content-type", "text/event-stream").header("cache-control", "no-cache").body(Body::from_stream(s)).unwrap()
}

/// A small channel-backed stream, so the relay above can be written as a plain loop.
fn async_stream_like<F, Fut>(f: F) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>>
where
    F: FnOnce(tokio::sync::mpsc::Sender<Result<Bytes, std::io::Error>>) -> Fut,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    tokio::spawn(f(tx));
    futures_util::stream::poll_fn(move |cx| rx.poll_recv(cx))
}

async fn count_tokens(State(st): State<Arc<AppState>>, Path((route_id, profile)): Path<(String, String)>, headers: HeaderMap, body: Bytes) -> Response {
    let reg = match registry_for(&st, &profile).await { Ok(r) => r, Err(r) => return r };
    let mut req: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let intro = reg.profiles.iter().find(|p| p.name == profile).and_then(|p| p.intro.clone());
    if let Some(i) = &intro { convert::scrub(&mut req, i); }
    let model = req["model"].as_str().unwrap_or("").to_string();
    // the first provider the route would send this model to, with that provider's own model id (aggregate
    // routes name models `hm-<provider>--<model>`, which no provider knows)
    let first = reg.routes.iter().find(|r| r.id == route_id).and_then(|r| candidates(&reg, r, &model).ok()).and_then(|c| c.into_iter().next());
    if let Some((p, m)) = first.filter(|(p, _)| p.format == "anthropic") {
        req["model"] = json!(m);
        if p.base_url.contains("anthropic.com") { convert::drop_thinking(&mut req, true); }
        let key = key_of(&p).await.unwrap_or_default();
        if let Ok(r) = anthropic_call(&st, &p, &key, "/v1/messages/count_tokens", &headers, intro.is_some()).json(&req).send().await {
            if r.status().is_success() {
                if let Ok(v) = r.json::<Value>().await { return Json(v).into_response(); }
            }
        }
    }
    // shortcut: rough estimate (4 characters a token) when the provider cannot count
    Json(json!({"input_tokens": body.len() / 4})).into_response()
}

async fn models(State(st): State<Arc<AppState>>, Path((route_id, profile)): Path<(String, String)>) -> Response {
    let reg = match registry_for(&st, &profile).await { Ok(r) => r, Err(r) => return r };
    let Some(route) = reg.routes.iter().find(|r| r.id == route_id) else { return err(StatusCode::NOT_FOUND, "not_found_error", "no such route") };
    Json(json!({"data": model_list(&reg, route), "has_more": false})).into_response()
}

/// The models a route offers. Aggregate routes prefix each with its provider so every id names one provider.
pub fn model_list(reg: &hrm_core::Registry, route: &Route) -> Vec<Value> {
    let mut out = vec![];
    for pid in &route.providers {
        let Some(p) = reg.providers.iter().find(|p| &p.id == pid) else { continue };
        for m in &p.models {
            let id = if route.mode == "aggregate" { format!("hm-{}--{m}", p.id) } else { m.clone() };
            out.push(json!({"type": "model", "id": id, "display_name": format!("{m} ({})", p.name)}));
        }
    }
    out
}

