//! DeepSeek Harness's part of messaging (`Messaging`), from version 0.3. `hrm run` keeps the address and launch
//! token its web server prints at start (`harness::dsh::run_web`), and Harness Manager talks to that server's API:
//! `/connect` trades the token for a cookie, then `POST /api/<method>` with `{"type":"client-request", ...}`.
//! A message is queued in the session (`session/prompt`, mode `queue`): a session at work takes it when its run
//! ends, one that waits starts a run with it. The same API renames a session and reports its state.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use super::{Capabilities, Delivery, Mail, Messaging, Outcome};
use crate::registry::Profile;
use crate::Ctx;

pub struct Dsh;

pub const ROOM: usize = 9000;

/// The key a run's web server is kept under (`{"url", "token"}`).
pub fn kv_key(run: &str) -> String { format!("dsh:web:{run}") }

/// The address and token in the web server's startup line, `dsh web: <root>/?token=<token>`.
pub fn startup(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix("dsh web:")?.trim();
    let (root, token) = rest.split_once("?token=")?;
    let token = token.split(['&', ' ']).next()?.to_string();
    (!token.is_empty() && root.starts_with("http")).then(|| (root.trim_end_matches('/').to_string(), token))
}

/// One web server of an account, signed in once and reused.
pub struct Web { url: String, token: String, cookie: Option<String>, client: reqwest::blocking::Client }

impl Web {
    pub fn new(url: &str, token: &str) -> Result<Web> {
        let client = reqwest::blocking::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(std::time::Duration::from_secs(15)).build()?;
        Ok(Web { url: url.trim_end_matches('/').into(), token: token.into(), cookie: None, client })
    }

    /// The server a run of `hrm run` started, when it has printed its address.
    pub fn of_run(ctx: &Ctx, run: &str) -> Option<Web> {
        let v: Value = serde_json::from_str(&ctx.db.kv_get(&kv_key(run)).ok()??).ok()?;
        Web::new(v["url"].as_str()?, v["token"].as_str()?).ok()
    }

    fn connect(&mut self) -> Result<()> {
        // the token as the startup line printed it, already in URL form
        let r = self.client.get(format!("{}/connect?token={}&interactions=none", self.url, self.token)).send()?;
        let cookie: Vec<String> = r.headers().get_all(reqwest::header::SET_COOKIE).iter()
            .filter_map(|v| v.to_str().ok()?.split(';').next().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect();
        if cookie.is_empty() { bail!("the DeepSeek Harness server refused its launch token (HTTP {})", r.status()); }
        self.cookie = Some(cookie.join("; "));
        Ok(())
    }

    /// One API method with its `request`: the `value` of a successful answer.
    pub fn call(&mut self, method: &str, request: Value) -> Result<Value> {
        for attempt in 0..2 {
            if self.cookie.is_none() { self.connect()?; }
            let body = json!({"type": "client-request", "rpcId": crate::util::uuid4(), "method": method, "payload": {"args": {"request": request}}});
            let r = self.client.post(format!("{}/api/{method}", self.url)).header("Cookie", self.cookie.clone().unwrap_or_default()).json(&body).send()?;
            // a cookie the server no longer takes: signed in again once
            if r.status() == reqwest::StatusCode::UNAUTHORIZED && attempt == 0 { self.cookie = None; continue; }
            let v: Value = r.json().with_context(|| format!("{method}: the answer is not JSON"))?;
            if v["result"]["ok"] == true { return Ok(v["result"]["value"].clone()); }
            bail!("{method}: {}", v["result"]["error"]["message"].as_str().unwrap_or("refused"));
        }
        bail!("{method}: not signed in")
    }
}

/// The web servers of `profile` that `hrm run` keeps now.
fn servers(ctx: &Ctx, profile: &str) -> Vec<Web> {
    let runs = crate::hooks::runs(ctx).unwrap_or_default();
    runs.iter().filter(|r| r.harness == "dsh" && r.profile == profile).filter_map(|r| Web::of_run(ctx, &r.run)).collect()
}

/// Rename a session through a web server of its account, which appends the name to the session's log itself.
pub fn rename(ctx: &Ctx, profile: &str, session: &str, title: &str) -> Result<()> {
    let mut last = None;
    for mut w in servers(ctx, profile) {
        match w.call("session/rename", json!({"sessionId": session, "title": title})) { Ok(_) => return Ok(()), Err(e) => last = Some(e) }
    }
    match last {
        Some(e) => Err(e),
        None => bail!("a DeepSeek Harness session is renamed through its web server: start this account from Harness Manager, then rename it"),
    }
}

impl Messaging for Dsh {
    /// Nothing on the command line: `hrm run` keeps the server's address (`harness::dsh::run_web`).
    fn attach(&self, _ctx: &Ctx, _p: &Profile, _args: &[String]) -> Result<Vec<String>> { Ok(vec![]) }

    fn identify(&self, recorded: &str, _thread: Option<&str>) -> Result<String> {
        if recorded.is_empty() { bail!(super::mcp::NOT_YET); }
        Ok(recorded.into())
    }

    /// Queued in the session by a web server of its account; any of them can reach it.
    fn deliver(&self, ctx: &Ctx, m: &Mail, profile: &str, session: &str) -> Delivery {
        let all = servers(ctx, profile);
        if all.is_empty() {
            return Delivery { outcome: Outcome::Failed, route: "dsh web", note: "No DeepSeek Harness web server of this account runs from Harness Manager now: start it there, then send again.".into() };
        }
        let text = self.render(std::slice::from_ref(m));
        let mut last = String::new();
        for mut w in all {
            let req = json!({"requestId": crate::util::uuid4(), "sessionId": session, "mode": "queue", "content": [{"type": "text", "text": text}]});
            match w.call("session/prompt", req) {
                Ok(v) if v["accepted"] == true => return Delivery { outcome: Outcome::Accepted, route: "dsh web", note: "Queued in the session: it takes it when its run ends, or at once if it waits.".into() },
                Ok(v) => last = format!("not accepted: {v}"),
                Err(e) => last = format!("{e:#}"),
            }
        }
        Delivery { outcome: Outcome::Failed, route: "dsh web", note: format!("The web server did not take it: {last}") }
    }

    fn quick(&self) -> bool { false }

    fn render(&self, mail: &[Mail]) -> String { super::for_model(mail) }

    fn room(&self) -> usize { ROOM }

    fn capabilities(&self, run: Option<&crate::hooks::Run>) -> Capabilities {
        let on = run.is_some();
        Capabilities { mid_turn: false, turn_end: on, idle_wake: on, can_send: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_startup_line_gives_the_address_and_the_token() {
        assert_eq!(startup("dsh web: http://127.0.0.1:34454/?token=abc-123_x"), Some(("http://127.0.0.1:34454".into(), "abc-123_x".into())));
        assert_eq!(startup("dsh web: https://box.example/app/?token=t&x=1"), Some(("https://box.example/app".into(), "t".into())));
        assert_eq!(startup("dsh web: opening the default browser; pass --no-open to disable"), None);
        assert_eq!(startup("something else"), None);
    }

    #[test]
    fn a_message_for_an_account_with_no_web_server_fails_at_once_with_the_reason() {
        let (_d, ctx) = crate::mail::tests::ctx();
        let id = crate::mail::tests::queue(&ctx, "dsh/ds/s-1", "hello");
        let m = crate::mail::get(&ctx, &id).unwrap().unwrap();
        let d = Dsh.deliver(&ctx, &m, "ds", "s-1");
        assert!(d.outcome == Outcome::Failed && d.note.contains("start it there"), "{d:?}");
        assert!(rename(&ctx, "ds", "s-1", "x").unwrap_err().to_string().contains("start this account from Harness Manager"));
    }
}
