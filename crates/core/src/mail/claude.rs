//! Claude Code's part of messaging (`Messaging`). A launch gets `hrm hook` and the MCP server, and a session takes
//! its messages itself, through that hook: beside its next tool result or prompt, at its turn's end as the reason it
//! goes on, and one that waits is woken by the hook that has run in the background since its last turn ended.

use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use super::{Capabilities, Delivery, Mail, Messaging, Outcome};
use crate::registry::Profile;
use crate::util::now_ms;
use crate::Ctx;

pub struct Claude;

/// What one hand-over holds at most: over 10,000 characters Claude Code cuts a hook's text to a preview.
pub const ROOM: usize = 9000;

impl Messaging for Claude {
    fn attach(&self, ctx: &Ctx, p: &Profile, args: &[String]) -> Result<Vec<String>> {
        // the server only with the hooks: they tell it which session it serves
        let Some(hooks) = crate::hooks::settings_args(ctx, args)? else { return Ok(vec![]) };
        // in front: `--mcp-config` takes every value up to the next option
        let mut v = match mcp_args(ctx) {
            Ok(m) => m.to_vec(),
            Err(e) => { crate::log::warn(&format!("{}: the Harness Manager MCP server was skipped: {e:#}", p.name)); vec![] }
        };
        v.extend(hooks);
        Ok(v)
    }

    /// The session the run's hooks reported, whatever the call says.
    fn identify(&self, recorded: &str, _thread: Option<&str>) -> Result<String> {
        if recorded.is_empty() { bail!(super::mcp::NOT_YET); }
        Ok(recorded.into())
    }

    /// Nothing to carry: the session's hook takes the message from the table (`hook`, `wait_on`).
    fn deliver(&self, ctx: &Ctx, _m: &Mail, profile: &str, session: &str) -> Delivery {
        let note = if super::has_run(ctx, "claude", profile, session) { "The session takes it at its next step, or at once if it waits for you." }
            else { "It goes in when Harness Manager next runs this session." };
        Delivery { outcome: Outcome::Waiting, route: "hook", note: note.into() }
    }

    fn quick(&self) -> bool { true }

    fn render(&self, mail: &[Mail]) -> String { super::for_model(mail) }

    fn room(&self) -> usize { ROOM }

    /// Only a session `hrm run` started has the hooks. In plan mode Claude Code refuses Harness Manager's tools at
    /// once (an allow rule changes nothing, tested 17 Dec 2026): the session takes a message, and cannot answer.
    fn capabilities(&self, run: Option<&crate::hooks::Run>) -> Capabilities {
        let on = run.is_some();
        Capabilities { mid_turn: on, turn_end: on, idle_wake: on, can_send: run.is_some_and(|r| r.mode != "plan") }
    }
}

/// `--mcp-config <file>` for a launch: the file in the data folder, written when its content is not already that.
/// Claude Code adds it to the account's own servers.
fn mcp_args(ctx: &Ctx) -> Result<[String; 2]> {
    let path = ctx.data.join("claude-mcp.json");
    let want = serde_json::to_string_pretty(&json!({"mcpServers": {super::mcp::NAME: {"type": "stdio", "command": super::mcp::exe(), "args": ["mcp", "serve"]}}}))?;
    if crate::util::read_or_empty(&path)? != want { crate::util::write_atomic(&path, want.as_bytes())?; }
    Ok(["--mcp-config".into(), path.display().to_string()])
}

/// `hrm hook`, after it recorded event `v` of run `run`: the messages waiting for the session, handed over. At a
/// tool call or a prompt beside it as context, at the turn's end as the reason it goes on. Each is taken once;
/// Claude Code itself ends a chain of eight turn ends carried on by hooks. Codex's hooks take the same answers
/// (`codex`), so its sessions are handed their messages here too.
pub fn hook(c: &Connection, run: &str, v: &Value) -> Result<Option<Value>> {
    let event = v["hook_event_name"].as_str().unwrap_or("");
    if !matches!(event, "PostToolUse" | "UserPromptSubmit" | "Stop") { return Ok(None); }
    // a sub-agent's event names its parent's session, and what is handed over here would land in the sub-agent's
    // context: the message is the parent's to take, at its own next step
    if v["agent_id"].as_str().is_some_and(|a| !a.is_empty()) { return Ok(None); }
    let Some(key) = crate::hooks::session_key(c, run, v)? else { return Ok(None) };
    if !super::waiting(c, &key)? {
        // a delivery that saw the session at work just before this turn's end still holds its message, and lets go
        // at once (`Messaging::deliver` answers waiting): without this look, a session nothing wakes would miss it
        if event != "Stop" { return Ok(None); }
        let end = Instant::now() + Duration::from_secs(1);
        while super::held(c, &key)? && Instant::now() < end { std::thread::sleep(Duration::from_millis(50)); }
        if !super::waiting(c, &key)? { return Ok(None); }
    }
    let mail = super::take(c, &key, "hook")?;
    if mail.is_empty() { return Ok(None); }
    let text = super::render(&key, &mail);
    if event == "Stop" {
        // the turn goes on: the session works again
        c.execute("update run_state set version = version + 1, state = 'working', reason = '', ts = ?2 where run = ?1", params![run, now_ms()])?;
        return Ok(Some(json!({"decision": "block", "reason": text})));
    }
    Ok(Some(json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}})))
}

/// The waiting hook (`hooks::wait`): it looks for a message for the session `every` so often, for `max` at most, and
/// answers the text that wakes the session. It steps aside when the session starts its next turn, when its run ends,
/// or when a later turn's end started another.
pub fn wait_on(c: &Connection, run: &str, v: &Value, max: Duration, every: Duration) -> Result<Option<String>> {
    let Some(key) = crate::hooks::session_key(c, run, v)? else { return Ok(None) };
    let (me, slot) = (format!("{}:{}", std::process::id(), crate::util::uuid4()), format!("mail:waiter:{run}"));
    c.execute("insert or replace into kv(k, v) values(?1, ?2)", [&slot, &me])?;
    let turn: Option<i64> = c.query_row("select turn from run_state where run = ?", [run], |r| r.get(0)).optional()?;
    let end = Instant::now() + max;
    while Instant::now() < end {
        std::thread::sleep(every);
        // a busy database is waited out: the next look comes a second later
        let Ok(now) = c.query_row("select (select turn from run_state where run = ?1), (select v from kv where k = ?2)", [run, &slot],
            |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<String>>(1)?))) else { continue };
        if now.0.is_none() || now.0 != turn || now.1.as_deref() != Some(&me) { return Ok(None); }
        if !super::waiting(c, &key).unwrap_or(false) { continue; }
        let mail = super::take(c, &key, "wake")?;
        if !mail.is_empty() { return Ok(Some(Claude.render(&mail))); }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::{for_model, get, take, tests::{ctx, queue}, waiting, MAX_CHARS};

    /// Fix 7: what Claude Code brings: its session is the one its hooks reported, a message waits for the hook, and a
    /// session can send unless it is in plan mode.
    #[test]
    fn a_claude_code_session_is_the_one_its_hooks_reported_and_takes_its_messages_itself() {
        let (_d, ctx) = ctx();
        assert_eq!(Claude.identify("s-1", Some("t-9")).unwrap(), "s-1", "whatever a call says");
        assert!(Claude.identify("", None).unwrap_err().to_string().contains("try again after this turn"));
        let pid = std::process::id();
        ctx.db.with(|c| Ok(c.execute("insert into run_state(run, pid, started, profile, harness, session_id, state, mode) values(?1, ?2, ?3, 'a', 'claude', 's-1', 'working', 'plan')",
            params![format!("{pid}:1"), pid, crate::procs::start_ms(pid).unwrap_or(0)])?)).unwrap();
        let m = get(&ctx, &queue(&ctx, "claude/a/s-1", "use the v2 schema")).unwrap().unwrap();
        let d = Claude.deliver(&ctx, &m, "a", "s-1");
        assert!(d.outcome == Outcome::Waiting && d.route == "hook" && d.note.contains("at its next step"), "{d:?}");
        let d = Claude.deliver(&ctx, &m, "a", "closed");
        assert!(d.outcome == Outcome::Waiting && d.note.contains("next runs this session"), "{d:?}");
        let run = crate::hooks::runs(&ctx).unwrap().remove(0);
        assert_eq!(Claude.capabilities(Some(&run)), Capabilities { mid_turn: true, turn_end: true, idle_wake: true, can_send: false }, "plan mode: it takes, and cannot answer");
        assert!(Claude.capabilities(Some(&crate::hooks::Run { mode: "default".into(), ..run })).can_send);
        assert_eq!(Claude.capabilities(None), Capabilities::default(), "no run, no hooks");
    }

    /// Fix 3c: what one hook hands Claude Code stays under 9,000 characters, and what does not fit waits whole.
    #[test]
    fn a_batch_for_claude_code_stays_under_nine_thousand_characters_and_the_others_wait() {
        let (_d, ctx) = ctx();
        let c = Connection::open(ctx.data.join("hm.db")).unwrap();
        let ids: Vec<String> = ["a", "b", "c"].iter().enumerate().map(|(i, l)| {
            let id = queue(&ctx, "claude/a/s-1", &l.repeat(4000));
            c.execute("update mail set created = ?2 where id = ?1", params![id, now_ms() + i as i64]).unwrap();
            id
        }).collect();
        let first = take(&c, "claude/a/s-1", "hook").unwrap();
        assert_eq!(first.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [&ids[0], &ids[1]], "the oldest two fit");
        let text = for_model(&first);
        assert!(text.chars().count() <= ROOM && text.contains(&"a".repeat(4000)) && text.contains(&"b".repeat(4000)), "{} characters", text.chars().count());
        assert!(waiting(&c, "claude/a/s-1").unwrap(), "the third waits for the next step");
        assert_eq!(get(&ctx, &ids[2]).unwrap().unwrap().state, "queued");
        let second = take(&c, "claude/a/s-1", "hook").unwrap();
        assert_eq!(second.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [&ids[2]]);
        assert!(take(&c, "claude/a/s-1", "hook").unwrap().is_empty());
        // the longest message allowed goes alone and whole
        let long = "d".repeat(MAX_CHARS);
        queue(&ctx, "claude/a/s-1", &long);
        let next = queue(&ctx, "claude/a/s-1", &"e".repeat(1000));
        c.execute("update mail set created = created + 1 where id = ?", [&next]).unwrap();
        let got = take(&c, "claude/a/s-1", "hook").unwrap();
        assert_eq!(got.len(), 1);
        assert!(for_model(&got).contains(&long) && for_model(&got).chars().count() <= ROOM);
    }
}
