//! Grok's part of messaging (`Messaging`). Grok takes no hooks and no MCP server on its command line, so an account
//! gets both in its home when Harness Manager launches it: `hooks/harness-manager.json`, whose command does nothing
//! outside `hrm run`, and an `harness-manager` entry in `config.toml`, which lists no tools there. Both leave when
//! `session_hooks` is off. Grok's hooks are Claude Code's in shape, with names of its own in what they are given
//! (`event` brings them to Claude Code's), and with two gaps:
//! - a hook can refuse a tool call and cannot approve one, and nothing it answers reaches the permission prompt. The
//!   answer given in the app is typed at that prompt instead: the key that stands beside yes or no, once, read from the
//!   screen of a terminal Harness Manager owns (`terminal::screen`), and only while the screen shows that very call;
//! - no hook wakes a session that waits: a message is typed at its empty prompt, in the same terminal.
//! Without an owned terminal (on macOS and Linux) a permission is answered in the terminal, and a message waits for
//! the next step. A question needs neither: refusing the tool call with the answers as the reason gives them to the
//! model, everywhere.
//! Tested against Grok Build 1.0.116 on 26 Dec 2026.

use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use super::{Capabilities, Delivery, Mail, Messaging, Outcome};
use crate::registry::Profile;
use crate::Ctx;

pub struct Grok;

/// How much of an added context Grok gives its model is not documented; what Claude Code takes, as for Codex.
const ROOM: usize = 9000;
/// The events registered. PreToolUse is every call: the permission prompt names none, so the last ones are kept.
const EVENTS: [&str; 10] = ["UserPromptSubmit", "PreToolUse", "PostToolUse", "PostToolUseFailure", "PermissionDenied", "Notification", "Stop", "StopFailure", "StopCancelled", "SessionEnd"];

impl Messaging for Grok {
    /// The hook file and the server entry, brought up to date; the arguments let the server's tools run without a prompt,
    /// which would hold a `send` (issue 28).
    fn attach(&self, ctx: &Ctx, p: &Profile, args: &[String]) -> Result<Vec<String>> {
        if crate::harness::grok::is_command(args) { return Ok(vec![]); }
        let home = crate::harness::Harness::home(&crate::harness::grok::Grok, ctx, p);
        if let Err(e) = install(ctx, &home) {
            crate::log::warn(&format!("{}: Harness Manager's hooks and MCP server were skipped: {e:#}", p.name));
            return Ok(vec![]);
        }
        Ok(if ctx.settings.session_hooks { vec!["--allow".into(), format!("MCPTool({}__*)", super::mcp::NAME)] } else { vec![] })
    }

    /// The session the run's hooks reported, whatever the call says.
    fn identify(&self, recorded: &str, _thread: Option<&str>) -> Result<String> {
        if recorded.is_empty() { bail!(super::mcp::NOT_YET); }
        Ok(recorded.into())
    }

    /// A session at its prompt is given it there, typed as one line. Any other takes it through its hook.
    fn deliver(&self, ctx: &Ctx, m: &Mail, profile: &str, session: &str) -> Delivery {
        let run = crate::hooks::runs(ctx).unwrap_or_default().into_iter().find(|r| r.harness == "grok" && r.profile == profile && r.session_id == session);
        let note = match run {
            Some(r) if r.terminal && r.state == "done" => match crate::terminal::message(&ctx.data, &r.run, &line(&self.render(std::slice::from_ref(m)))) {
                Ok(()) => return Delivery { outcome: Outcome::Delivered, route: "terminal", note: String::new() },
                Err(e) => { crate::log::info(&format!("mail: {}: {e:#}", m.id)); "The session takes it at its next step: its prompt holds text of yours, or did not take it." }
            },
            Some(_) => "The session takes it at its next step.",
            None => "It goes in when Harness Manager next runs this session.",
        };
        Delivery { outcome: Outcome::Waiting, route: "hook", note: note.into() }
    }

    /// Typing it waits for the terminal's answer.
    fn quick(&self) -> bool { false }

    fn render(&self, mail: &[Mail]) -> String { super::for_model(mail) }

    fn room(&self) -> usize { ROOM }

    fn capabilities(&self, run: Option<&crate::hooks::Run>) -> Capabilities {
        let on = run.is_some();
        Capabilities { mid_turn: on, turn_end: on, idle_wake: run.is_some_and(|r| r.terminal), can_send: on }
    }
}

/// Text as one line of typing: no line break, which would send it, and no control character, which would be a key.
fn line(text: &str) -> String {
    text.split(|c: char| c.is_control()).map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The hook file and the server's entry of one account, written when they are not already that; both gone when
/// `session_hooks` is off. Nothing else in either place is touched.
pub(crate) fn install(ctx: &Ctx, home: &std::path::Path) -> Result<()> {
    let file = home.join("hooks").join(format!("{}.json", super::mcp::NAME));
    let on = ctx.settings.session_hooks;
    if on {
        let command = crate::hooks::entry_command(ctx);
        // a permission waits for its answer as long as Claude Code's does (`hooks::settings`), a question as long as its own
        let held = ctx.settings.request_seconds.saturating_add(30);
        let timeout = |e: &str| match e { "Notification" => held, "PreToolUse" => crate::phones::QUESTION_WITH_PHONE + 10, _ => 10 };
        let hooks: Map<String, Value> = EVENTS.iter().map(|e| (e.to_string(), json!([{"hooks": [{"type": "command", "command": command, "timeout": timeout(e)}]}]))).collect();
        let want = serde_json::to_string_pretty(&json!({"hooks": hooks}))?;
        if crate::util::read_or_empty(&file)? != want {
            std::fs::create_dir_all(file.parent().context("no folder")?)?;
            crate::util::write_atomic(&file, want.as_bytes())?;
        }
    } else if file.is_file() { std::fs::remove_file(&file)?; }
    crate::harness::grok::edit_config(home, |doc| {
        if !on {
            if let Some(t) = doc.get_mut("mcp_servers").and_then(|t| t.as_table_like_mut()) { t.remove(super::mcp::NAME); }
            return Ok(());
        }
        let exe = super::mcp::exe();
        let servers = crate::harness::grok::table(doc, "mcp_servers")?;
        let args = |i: &toml_edit::Item| i.as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>());
        if servers.get(super::mcp::NAME).is_some_and(|e| e.get("command").and_then(|c| c.as_str()) == Some(exe.as_str()) && e.get("args").and_then(args).as_deref() == Some(&["mcp".into(), "serve".into()][..])) { return Ok(()); }
        let mut t = toml_edit::Table::new();
        t["command"] = toml_edit::value(exe);
        t["args"] = toml_edit::value(["mcp", "serve"].into_iter().collect::<toml_edit::Array>());
        servers.insert(super::mcp::NAME, toml_edit::Item::Table(t));
        Ok(())
    })
}

/// Grok's names for its tools as Claude Code's, so a request reads alike everywhere and says what it leaves out.
fn tool_name(name: &str) -> String {
    match name {
        "run_terminal_command" => "Bash".into(),
        "search_replace" => "Edit".into(),
        "write" => "Write".into(),
        "ask_user_question" => "AskUserQuestion".into(),
        n if n.contains("__") && !n.starts_with("mcp__") => format!("mcp__{n}"),
        n => n.into(),
    }
}

/// A hook event of Grok's in Claude Code's words. None: one that says nothing about the session (the stop Grok reports
/// when it exits, and a sub-agent's own turn, whose session is not the run's).
pub fn event(v: &Value) -> Option<Value> {
    let name = v["hook_event_name"].as_str()?;
    let sub = v["subagentType"].as_str().filter(|s| !s.is_empty());
    let name = match name {
        "Stop" if v["reason"] == "shutdown" => return None,
        // the turn ended without an answer: at a limit, or stopped by the user
        "StopFailure" | "StopCancelled" => "SessionEnd",
        n => n,
    };
    if sub.is_some() && matches!(name, "Stop" | "SessionEnd" | "UserPromptSubmit") { return None; }
    let mut out = json!({"hook_event_name": name, "session_id": if sub.is_some() { "" } else { v["session_id"].as_str().or(v["sessionId"].as_str()).unwrap_or("") },
        "cwd": v["cwd"], "permission_mode": v["permission_mode"].as_str().or(v["permissionMode"].as_str()).unwrap_or("")});
    if let Some(s) = sub { out["agent_id"] = json!(s); }
    if let Some(t) = v["toolName"].as_str().or(v["tool_name"].as_str()) {
        let mut input = v.get("toolInput").or(v.get("tool_input")).cloned().unwrap_or(Value::Null);
        for q in input["questions"].as_array_mut().into_iter().flatten() { if let Some(m) = q["multi_select"].as_bool() { q["multiSelect"] = json!(m); } }
        (out["tool_name"], out["tool_input"]) = (json!(tool_name(t)), input);
        out["tool_use_id"] = json!(v["toolUseId"].as_str().or(v["tool_use_id"].as_str()).unwrap_or(""));
        if v["toolInputTruncated"] == true { out["cut"] = json!(true); }
    }
    for (from, to) in [("notificationType", "notification_type"), ("message", "message")] { if let Some(s) = v[from].as_str() { out[to] = json!(s); } }
    Some(out)
}

fn call_key(run: &str, id: &str) -> String { format!("grok:call:{run}:{id}") }

/// The calls of a run that began and have not ended, for the permission prompt, which names none.
fn calls(c: &Connection, run: &str) -> rusqlite::Result<Vec<Value>> {
    let prefix = call_key(run, "");
    let mut st = c.prepare("select v from kv where substr(k, 1, length(?1)) = ?1 order by rowid")?;
    let v = st.query_map([&prefix], |r| r.get::<_, String>(0))?.flatten().filter_map(|v| serde_json::from_str(&v).ok()).collect();
    Ok(v)
}

/// The run is over: what was kept of its calls goes.
pub(crate) fn forget(c: &Connection, run: &str) -> rusqlite::Result<usize> {
    c.execute("delete from kv where substr(k, 1, length(?1)) = ?1", [call_key(run, "")])
}

/// What the screen shows of a call: its command, the file's name, or the tool.
fn shown(call: &Value) -> String {
    let i = &call["tool_input"];
    if let Some(c) = i["command"].as_str() { return c.into(); }
    if let Some(f) = i["file_path"].as_str() { return f.rsplit(['/', '\\']).next().unwrap_or(f).into(); }
    call["tool_name"].as_str().unwrap_or("").rsplit("__").next().unwrap_or("").into()
}

/// `hrm hook` for a Grok session: the event recorded, a question held for the app and answered through the refusal of
/// its call, a permission held for the app and answered at Grok's own prompt, and messages handed over.
pub fn hook(c: &Connection, data: &std::path::Path, run: &str, v: &Value, wait: Duration, question: Duration) -> Result<Option<Value>> {
    let Some(v) = event(v) else { return Ok(None) };
    let (name, id) = (v["hook_event_name"].as_str().unwrap_or(""), v["tool_use_id"].as_str().unwrap_or(""));
    match name {
        "PreToolUse" if v["tool_name"] != "AskUserQuestion" => {
            if !id.is_empty() { c.execute("insert or replace into kv(k, v) values(?1, ?2)", params![call_key(run, id), v.to_string()])?; }
            return Ok(None);
        }
        "PostToolUse" | "PostToolUseFailure" | "PermissionDenied" => { c.execute("delete from kv where k = ?", [call_key(run, id)])?; }
        "Notification" if v["notification_type"] == "permission_prompt" => return permission(c, data, run, v, wait),
        "UserPromptSubmit" | "Stop" | "SessionEnd" => { forget(c, run)?; }
        _ => {}
    }
    // a call that failed is a step like any other: the session works on
    let mut recorded = v.clone();
    if name == "PostToolUseFailure" { recorded["hook_event_name"] = json!("PostToolUse"); }
    if let Some(d) = crate::hooks::handle_asking(c, run, &recorded, wait, question)? { return Ok(Some(answered(&d))); }
    // Grok drops what a prompt's hook answers, and what a failed call's does is not known: no message is handed over there
    if !matches!(name, "PostToolUse" | "Stop") { return Ok(None); }
    super::claude::hook(c, run, &v)
}

/// The permission prompt is on the screen. With an owned terminal, and once its screen shows one of the calls that
/// are under way, the app is asked about that call, and its answer is typed. Else the session only says that it waits.
fn permission(c: &Connection, data: &std::path::Path, run: &str, mut v: Value, wait: Duration) -> Result<Option<Value>> {
    let owned = c.query_row("select terminal_port is not null from run_state where run = ?", [run], |r| r.get::<_, bool>(0)).optional()?.unwrap_or(false);
    let open = calls(c, run)?;
    let what = |call: &Value| crate::util::truncate(&format!("{}: {}", call["tool_name"].as_str().unwrap_or(""), shown(call)), 120);
    if let [one] = &open[..] { v["message"] = json!(what(one)); }
    crate::hooks::handle_asking(c, run, &v, Duration::ZERO, Duration::ZERO)?;
    if !owned || wait.is_zero() { return Ok(None); }
    // the hook starts as the prompt is drawn
    let end = Instant::now() + Duration::from_secs(4);
    let call = loop {
        let mut on: Vec<&Value> = open.iter().filter(|o| o["cut"] != true && crate::terminal::asks(data, run, &shown(o)).is_ok()).collect();
        if on.len() == 1 { break on.remove(0); }
        // two calls that say the same cannot be told apart
        if on.len() > 1 || Instant::now() >= end { return Ok(None); }
        std::thread::sleep(Duration::from_millis(200));
    };
    let mut ask = call.clone();
    (ask["hook_event_name"], ask["session_id"]) = (json!("PermissionRequest"), v["session_id"].clone());
    let Some(d) = crate::hooks::handle_asking(c, run, &ask, wait, Duration::ZERO)? else { return Ok(None) };
    let allow = d["hookSpecificOutput"]["decision"]["behavior"] == "allow";
    if let Err(e) = crate::terminal::choose(data, run, allow, &shown(call)) {
        crate::log::warn(&format!("grok: the answer to {} was not taken by its terminal: {e:#}", what(call)));
        v["message"] = json!(format!("{} (answer it in its terminal)", what(call)));
        crate::hooks::handle_asking(c, run, &v, Duration::ZERO, Duration::ZERO)?;
    }
    Ok(None)
}

/// A question's answers as the refusal of its call, whose reason the model is given.
fn answered(d: &Value) -> Value {
    let said: Vec<String> = d["hookSpecificOutput"]["updatedInput"]["answers"].as_object().into_iter().flatten().map(|(q, a)| format!("{q} {}", a.as_str().unwrap_or(""))).collect();
    json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
        "permissionDecisionReason": format!("The user answered in Harness Manager. {}. This is their answer, not a refusal: go on with it, and do not ask again.", said.join(". "))}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::{get, tests::{ctx, queue}};

    fn run_of(ctx: &Ctx, state: &str) -> String {
        let pid = std::process::id();
        let run = format!("{pid}:1");
        ctx.db.with(|c| Ok(c.execute("insert into run_state(run, pid, started, profile, harness, session_id, state) values(?1, ?2, ?3, 'g', 'grok', 's-1', ?4)",
            params![run, pid, crate::procs::start_ms(pid).unwrap_or(0), state])?)).unwrap();
        run
    }
    fn state(ctx: &Ctx) -> (String, String, String) { let r = crate::hooks::runs(ctx).unwrap().remove(0); (r.state, r.reason, r.session_id) }
    fn pre(id: &str, tool: &str, input: Value) -> Value { json!({"hookEventName": "pre_tool_use", "hook_event_name": "PreToolUse", "sessionId": "s-1", "session_id": "s-1", "cwd": "/w", "toolName": tool, "toolUseId": id, "toolInput": input, "permissionMode": "default"}) }

    #[test]
    fn an_account_gets_the_hooks_and_the_server_beside_what_it_has_and_loses_both_with_the_setting() {
        let (_d, mut ctx) = ctx();
        let p: Profile = serde_json::from_value(json!({"name": "g", "harness": "grok", "kind": "subscription"})).unwrap();
        let home = crate::harness::Harness::home(&crate::harness::grok::Grok, &ctx, &p);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("config.toml"), "# mine\n[cli]\nauto_update = false\n\n[mcp_servers.docs]\nurl = \"https://x\"\n").unwrap();
        assert_eq!(Grok.attach(&ctx, &p, &["hi".into()]).unwrap(), ["--allow", "MCPTool(harness-manager__*)"]);
        let config = || std::fs::read_to_string(home.join("config.toml")).unwrap();
        let first = config();
        assert!(first.starts_with("# mine\n[cli]") && first.contains("[mcp_servers.docs]") && first.contains("[mcp_servers.harness-manager]") && first.contains("args = [\"mcp\", \"serve\"]"), "{first}");
        let file = home.join("hooks").join("harness-manager.json");
        let h: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(h["hooks"]["Notification"][0]["hooks"][0]["timeout"], ctx.settings.request_seconds + 30);
        assert_eq!(h["hooks"].as_object().unwrap().len(), EVENTS.len());
        Grok.attach(&ctx, &p, &[]).unwrap();
        assert_eq!(config(), first, "written once");
        assert!(Grok.attach(&ctx, &p, &["login".into()]).unwrap().is_empty());
        ctx.settings.session_hooks = false;
        assert!(Grok.attach(&ctx, &p, &[]).unwrap().is_empty());
        assert!(!file.exists() && !config().contains("harness-manager") && config().contains("[mcp_servers.docs]"), "{}", config());
    }

    #[test]
    fn groks_events_read_as_claude_codes_and_the_ones_that_say_nothing_are_left() {
        let e = event(&pre("c1", "run_terminal_command", json!({"command": "ls"}))).unwrap();
        assert_eq!((e["tool_name"].as_str(), e["tool_input"]["command"].as_str(), e["session_id"].as_str(), e["permission_mode"].as_str()), (Some("Bash"), Some("ls"), Some("s-1"), Some("default")));
        assert_eq!(event(&pre("c1", "box__run", json!({}))).unwrap()["tool_name"], "mcp__box__run");
        let q = event(&pre("c1", "ask_user_question", json!({"questions": [{"question": "Which?", "multi_select": true}]}))).unwrap();
        assert_eq!((q["tool_name"].as_str(), q["tool_input"]["questions"][0]["multiSelect"].as_bool()), (Some("AskUserQuestion"), Some(true)));
        let ev = |n: &str, more: Value| { let mut v = json!({"hook_event_name": n, "session_id": "s-1"}); for (k, x) in more.as_object().unwrap() { v[k] = x.clone(); } event(&v) };
        assert!(ev("Stop", json!({"reason": "shutdown"})).is_none(), "Grok exits: the turn had ended before");
        assert_eq!(ev("StopCancelled", json!({"reason": "user_interrupt"})).unwrap()["hook_event_name"], "SessionEnd");
        assert!(ev("Stop", json!({"reason": "end_turn", "subagentType": "explore"})).is_none(), "the parent works on");
        let sub = ev("PostToolUse", json!({"subagentType": "explore", "toolName": "grep"})).unwrap();
        assert_eq!((sub["agent_id"].as_str(), sub["session_id"].as_str()), (Some("explore"), Some("")), "its session never takes the run's place");
    }

    /// A turn through the hook: what the session is said to do at each step, a question answered through the refusal
    /// of its call, and a permission without an owned terminal, which only says what waits.
    #[test]
    fn a_turn_is_followed_and_a_question_is_answered_through_the_refusal_of_its_call() {
        let (_d, ctx) = ctx();
        let run = run_of(&ctx, "done");
        let conn = || { let c = Connection::open(ctx.data.join("hm.db")).unwrap(); c.busy_timeout(Duration::from_secs(5)).unwrap(); c };
        let c = conn();
        let go = |v: Value| hook(&c, &ctx.data, &run, &v, Duration::from_secs(20), Duration::from_secs(20)).unwrap();
        crate::hooks::heartbeat(&ctx).unwrap();
        go(json!({"hook_event_name": "UserPromptSubmit", "session_id": "s-2"}));
        assert_eq!(state(&ctx), ("working".into(), String::new(), "s-2".into()));
        assert_eq!(go(pre("c1", "run_terminal_command", json!({"command": "npm test"}))), None);
        go(json!({"hook_event_name": "Notification", "session_id": "s-1", "notificationType": "permission_prompt", "message": "Tool permission requested"}));
        assert_eq!(state(&ctx), ("waiting".into(), "Bash: npm test".into(), "s-1".into()));
        assert!(crate::hooks::runs(&ctx).unwrap()[0].ask.is_none(), "nothing the app could carry out is offered");
        // the user approved in the terminal; the call ends, and a message goes in beside its result
        queue(&ctx, "grok/g/s-1", "use the v2 schema");
        let mut post = pre("c1", "run_terminal_command", json!({"command": "npm test"}));
        post["hook_event_name"] = json!("PostToolUse");
        assert!(go(post).unwrap()["hookSpecificOutput"]["additionalContext"].as_str().unwrap().contains("use the v2 schema"));
        assert!(calls(&c, &run).unwrap().is_empty() && state(&ctx).0 == "working");

        let ask = pre("c2", "ask_user_question", json!({"questions": [{"question": "Which color?", "options": [{"label": "Red"}, {"label": "Blue"}], "multi_select": false}]}));
        let (c2, data, run2) = (conn(), ctx.data.clone(), run.clone());
        let held = std::thread::spawn(move || hook(&c2, &data, &run2, &ask, Duration::from_secs(20), Duration::from_secs(20)).unwrap());
        let end = Instant::now() + Duration::from_secs(5);
        let a = loop {
            crate::hooks::heartbeat(&ctx).unwrap();
            if let Some(a) = crate::hooks::runs(&ctx).unwrap().remove(0).ask { break a; }
            assert!(Instant::now() < end, "the question never showed");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(a.kind, "question");
        assert!(crate::hooks::answer(&ctx, &a.id, &json!({"answers": {"Which color?": ["Blue"]}})).unwrap());
        let said = held.join().unwrap().unwrap();
        assert_eq!(said["hookSpecificOutput"]["permissionDecision"], "deny");
        assert!(said["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap().contains("Which color? Blue"), "{said}");
        // at a limit the turn ends with no answer
        go(json!({"hook_event_name": "StopFailure", "session_id": "s-1", "error": "rate_limit"}));
        assert_eq!(state(&ctx).0, "done");
    }

    #[test]
    fn a_session_takes_its_messages_from_its_hook_where_nothing_can_be_typed() {
        let (_d, ctx) = ctx();
        run_of(&ctx, "done");
        let m = get(&ctx, &queue(&ctx, "grok/g/s-1", "bump argo\nthen tag")).unwrap().unwrap();
        let d = Grok.deliver(&ctx, &m, "g", "s-1");
        assert!(d.outcome == Outcome::Waiting && d.note.contains("next step"), "{d:?}");
        assert!(Grok.deliver(&ctx, &m, "g", "closed").note.contains("next runs this session"));
        assert_eq!(line("a\r\n\n b\u{1b}[201~c\t"), "a b [201~c", "no key but text is typed");
        let run = crate::hooks::runs(&ctx).unwrap().remove(0);
        assert!(!Grok.capabilities(Some(&run)).idle_wake);
        assert!(Grok.capabilities(Some(&crate::hooks::Run { terminal: true, ..run })).idle_wake);
        assert_eq!(Grok.capabilities(None), Capabilities::default());
    }
}
