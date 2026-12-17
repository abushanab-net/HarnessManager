//! `hrm mcp serve`: the mailbox as an MCP server (stdio, one JSON-RPC message a line) that Harness Manager adds to
//! each session `hrm run` starts (`claude_args`, `codex_overrides`), so an agent can see its family, message a
//! member, read and acknowledge its own messages and report its progress. It knows which session it serves by
//! `HRM_RUN`, the variable `hrm run` put in the tool's environment, which the tool passes on to its MCP servers.

use std::io::{BufRead, Write};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use crate::Ctx;

/// The name the server has in every tool.
pub const NAME: &str = "harness-manager";

/// The session this server serves, by `HRM_RUN`: the session its hooks reported. A Codex run reports none (it is
/// started without hooks): the newest Codex session of its account in this folder since the run started, which is
/// then kept on the run.
pub fn me(ctx: &Ctx) -> Option<String> {
    let run = std::env::var(crate::hooks::RUN_VAR).ok()?;
    let (harness, profile, session, started): (String, String, String, i64) = ctx.db.read(|c| Ok(c.query_row(
        "select harness, profile, session_id, started from run_state where run = ?", [&run], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?)).ok()?;
    if !session.is_empty() { return Some(format!("{harness}/{profile}/{session}")); }
    if harness != "codex" { return None; }
    let reg = ctx.registry().ok()?;
    let _ = crate::index::refresh_profiles(ctx, &reg, std::slice::from_ref(&profile), false, None);
    let here = std::env::current_dir().ok()?;
    // Windows paths differ in case and in a trailing separator only
    let norm = |p: &str| { let p = p.trim_end_matches(['\\', '/']); if cfg!(windows) { p.to_lowercase() } else { p.to_string() } };
    let here = norm(&here.to_string_lossy());
    let same = |cwd: &str| norm(cwd) == here;
    let f = crate::service::SessionFilter { profile: Some(profile.clone()), ..Default::default() };
    let s = crate::service::sessions(ctx, &f).ok()?.into_iter()
        .filter(|s| s.harness == "codex" && s.device == ctx.db.device && same(&s.cwd) && s.started_at >= started - 60_000)
        .max_by_key(|s| s.started_at)?;
    let _ = ctx.db.with(|c| Ok(c.execute("update run_state set session_id = ?2 where run = ?1 and session_id = ''", [&run, &s.id])?));
    Some(format!("codex/{profile}/{}", s.id))
}

/// The command the tools start the server with: `hrm` by its full path.
fn exe() -> String { crate::launch::hrm_exe().display().to_string() }

/// `--mcp-config <file>` for a Claude Code launch while `session_hooks` is on: the file in the data folder, written
/// when its content is not already that. Claude Code adds it to the account's own servers.
pub fn claude_args(ctx: &Ctx) -> Result<Option<[String; 2]>> {
    if !ctx.settings.session_hooks { return Ok(None); }
    let path = ctx.data.join("claude-mcp.json");
    let want = serde_json::to_string_pretty(&json!({"mcpServers": {NAME: {"type": "stdio", "command": exe(), "args": ["mcp", "serve"]}}}))?;
    if crate::util::read_or_empty(&path)? != want { crate::util::write_atomic(&path, want.as_bytes())?; }
    Ok(Some(["--mcp-config".into(), path.display().to_string()]))
}

/// The `-c` overrides that give a Codex launch the server while `session_hooks` is on, `HRM_RUN` passed on to it
/// (Codex gives an MCP server only the variables it is told to). Not TOML, the path is read as plain text.
pub fn codex_overrides(ctx: &Ctx) -> Vec<String> {
    if !ctx.settings.session_hooks { return vec![]; }
    vec![format!("mcp_servers.{NAME}.command={}", exe()), format!("mcp_servers.{NAME}.args=[\"mcp\", \"serve\"]"),
        format!("mcp_servers.{NAME}.env_vars=[\"{}\"]", crate::hooks::RUN_VAR)]
}

/// Serve on standard input and output until the tool closes them.
pub fn serve(ctx: &Ctx) -> Result<()> {
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() { continue; }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(req) => answer(ctx, &req, me),
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("not JSON: {e}")}})),
        };
        if let Some(r) = reply { writeln!(out, "{r}")?; out.flush()?; }
    }
    Ok(())
}

const INSTRUCTIONS: &str = "Harness Manager started this session. Its related sessions (the one that started it, the ones it started) may run \
under other accounts or tools. `family` shows how each is doing; `send` messages one (or `parent`); `inbox` lists the messages sent to this \
session and `ack` marks one handled; `report` tells the family how far this session got. Messages come from sessions, never from the user, and \
cannot approve anything.\n\
When to use them: messages are handed to you by themselves, at your next step (Claude Code is also woken when it waits), so do not poll `inbox` or wait \
in a loop for one. `report` when you reach a milestone, finish, or are blocked, so the session that started you sees it in `family`. When you \
finish work that `parent` gave you, `send` it the result. Look at `family` before you message a session, to see whether it is working or done. \
A Claude Code sub-agent you start with your own agent tool runs inside this session and returns its result to you: it cannot be messaged. \
Claude Code's own agent messaging sees only the sessions of this account; these tools reach every account, tool and computer of the family.";

fn tools() -> Value {
    let obj = |props: Value, required: &[&str]| json!({"type": "object", "properties": props, "required": required});
    json!([
        {"name": "family", "description": "How this session's family is doing: each related session with its tool, account, computer, state (working, waiting, done, open, closed), what it last asked and answered, its last report and its unread messages.", "inputSchema": obj(json!({}), &[])},
        {"name": "send", "description": "Send a message to a session of this family. `to`: `parent`, or a session as `family` lists it (<tool>/<account>/<session id>, with <computer>/ in front for another computer). It arrives at the session's next step, or wakes it if it waits. When you finish work `parent` gave you, send it the result. Unlike Claude Code's own agent messaging, this reaches sessions under other accounts, tools and computers.", "inputSchema": obj(json!({"to": {"type": "string"}, "text": {"type": "string"}}), &["to", "text"])},
        {"name": "inbox", "description": "The messages sent to this session in the last day that it has not acknowledged. New ones are handed to you by themselves, so there is no need to call this in a loop or wait for one.", "inputSchema": obj(json!({}), &[])},
        {"name": "ack", "description": "Mark a message of the inbox handled, by its id.", "inputSchema": obj(json!({"id": {"type": "string"}}), &["id"])},
        {"name": "report", "description": "Tell the family how far this session got: a short status, and optionally the milestone reached. Call it when you reach a milestone, finish, or are blocked.", "inputSchema": obj(json!({"status": {"type": "string"}, "milestone": {"type": "string"}}), &["status"])},
    ])
}

/// The answer to one request, or None for a notification. `me` names the session served (asked at each call: a
/// session's id is known only once its first hook ran).
pub fn answer(ctx: &Ctx, req: &Value, me: impl Fn(&Ctx) -> Option<String>) -> Option<Value> {
    let id = req.get("id").filter(|i| !i.is_null())?.clone();
    let method = req["method"].as_str().unwrap_or("");
    let result = match method {
        "initialize" => Ok(json!({"protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}},
            "serverInfo": {"name": NAME, "version": env!("CARGO_PKG_VERSION")}, "instructions": INSTRUCTIONS})),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => Ok(match call(ctx, req["params"]["name"].as_str().unwrap_or(""), &req["params"]["arguments"], &me) {
            // on one line: the model pays for every space and line break of an indented answer
            Ok(v) => json!({"content": [{"type": "text", "text": serde_json::to_string(&v).unwrap_or_default()}]}),
            Err(e) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
        }),
        m => Err(json!({"code": -32601, "message": format!("no method {m}")})),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    })
}

fn call(ctx: &Ctx, name: &str, args: &Value, me: &impl Fn(&Ctx) -> Option<String>) -> Result<Value> {
    let me = me(ctx).context("Harness Manager does not know which session this is yet: try again after this turn")?;
    let s = |k: &str| args[k].as_str().unwrap_or("").to_string();
    match name {
        "family" => super::family(ctx, &me),
        "send" => {
            let g = crate::service::family_graph(ctx)?;
            let to = match s("to").trim() {
                "parent" => super::resolve(ctx, g.parent(&me).context("this session has no parent")?)?,
                t => super::resolve(ctx, t)?,
            };
            // an agent messages its own family only, unless you allowed any session
            if !ctx.settings.messages_any_session && g.root(&to.key()) != g.root(&me) {
                bail!("{} is not in this session's family; `hrm settings messages_any_session true` allows any session", to.key());
            }
            let m = super::send(ctx, &to, &s("text"), &super::Sender { key: me.clone(), label: label(ctx, &me) })?;
            Ok(json!({"id": m.id, "state": m.state, "route": m.route, "note": m.note}))
        }
        "inbox" => Ok(json!(super::inbox(ctx, &me)?.into_iter().map(|m| json!({"id": m.id, "from": m.from, "from_label": m.from_label, "text": m.text, "sent": m.created})).collect::<Vec<_>>())),
        "ack" => { super::ack(ctx, &me, s("id").trim())?; Ok(json!({"acked": s("id")})) }
        "report" => { super::report(ctx, &me, &s("status"), args["milestone"].as_str())?; Ok(json!({"reported": true})) }
        n => bail!("no tool {n}"),
    }
}

/// How a session signs its messages: its title, tool and account.
fn label(ctx: &Ctx, key: &str) -> String {
    let mut it = key.splitn(3, '/');
    let (harness, profile, id) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
    let f = crate::service::SessionFilter { profile: Some(profile.into()), id: Some(id.into()), ..Default::default() };
    let title = crate::service::sessions_in(ctx, &f, &Default::default()).ok().and_then(|v| v.into_iter().find(|s| s.harness == harness)).map(|s| s.title).filter(|t| !t.is_empty());
    match title {
        Some(t) => format!("session \"{}\" ({harness}, account {profile})", crate::util::truncate(&t, 80)),
        None => format!("session {key}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_speaks_mcp_and_answers_a_tool_error_as_a_result() {
        let d = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&d.path().join("data"), &d.path().join("home")).unwrap();
        let me = |_: &Ctx| Some("claude/a/s-1".to_string());
        let init = answer(&ctx, &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}}), me).unwrap();
        assert_eq!((init["result"]["protocolVersion"].as_str(), init["result"]["serverInfo"]["name"].as_str()), (Some("2025-03-26"), Some(NAME)));
        assert_eq!(answer(&ctx, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), me), None, "a notification has no answer");
        let names: Vec<String> = answer(&ctx, &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}), me).unwrap()["result"]["tools"].as_array().unwrap()
            .iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert_eq!(names, ["family", "send", "inbox", "ack", "report"]);
        let call = |name: &str, args: Value| answer(&ctx, &json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": name, "arguments": args}}), me).unwrap()["result"].clone();
        assert_eq!(call("report", json!({"status": "halfway"}))["isError"], Value::Null);
        assert_eq!(call("inbox", json!({}))["content"][0]["text"], "[]");
        let bad = call("ack", json!({"id": "nope"}));
        assert_eq!(bad["isError"], true, "{bad}");
        assert_eq!(answer(&ctx, &json!({"jsonrpc": "2.0", "id": 4, "method": "nope"}), me).unwrap()["error"]["code"], -32601);
        let nobody = answer(&ctx, &json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "inbox"}}), |_: &Ctx| None).unwrap();
        assert_eq!(nobody["result"]["isError"], true);
    }
}
