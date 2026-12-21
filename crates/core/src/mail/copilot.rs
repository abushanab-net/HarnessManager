//! GitHub Copilot's part of messaging (`Messaging`). A launch gets a plugin of Harness Manager's for that run alone
//! (`--plugin-dir`): `hrm hook` on Copilot's Claude-compatible events, whose input has Claude Code's names, and the
//! MCP server, whose tools run without a prompt (`--allow-tool`). A session takes its messages through the hook,
//! beside its next tool result or at its turn's end as the reason it goes on; Copilot answers a hook in plain
//! top-level fields, so Claude Code's answers are put in that form (`answer`). A permission request waits for the
//! app's answer; with none, Copilot asks in its terminal.
//! shortcut: a session that waits at its prompt takes a message only at its next turn (Copilot has no hook that wakes it); add one if Copilot gets it.

use anyhow::{bail, Result};
use serde_json::{json, Value};

use super::{Capabilities, Delivery, Mail, Messaging, Outcome};
use crate::registry::Profile;
use crate::Ctx;

pub struct Copilot;

/// Copilot caps what hooks add to a tool result at 10 KB.
pub const ROOM: usize = 9000;

/// The events registered, in Copilot's Claude-compatible names. A prompt is not a moment to hand a message over:
/// Copilot drops what a prompt hook answers, so it is only recorded (`hooks::hook`).
const EVENTS: [&str; 6] = ["UserPromptSubmit", "PermissionRequest", "Notification", "PostToolUse", "Stop", "SessionEnd"];

impl Messaging for Copilot {
    fn attach(&self, ctx: &Ctx, _p: &Profile, args: &[String]) -> Result<Vec<String>> {
        // not for Copilot's own commands, which start no session
        if !ctx.settings.session_hooks || matches!(args.first().map(String::as_str), Some("login" | "logout" | "help" | "update" | "plugin" | "mcp" | "sessions" | "init" | "app" | "version")) { return Ok(vec![]); }
        let dir = plugin(ctx)?;
        Ok(vec!["--plugin-dir".into(), dir.display().to_string(), format!("--allow-tool={}", super::mcp::NAME)])
    }

    /// The session the run's hooks reported, whatever the call says.
    fn identify(&self, recorded: &str, _thread: Option<&str>) -> Result<String> {
        if recorded.is_empty() { bail!(super::mcp::NOT_YET); }
        Ok(recorded.into())
    }

    fn deliver(&self, ctx: &Ctx, _m: &Mail, profile: &str, session: &str) -> Delivery {
        let note = if super::has_run(ctx, "copilot", profile, session) { "The session takes it at its next step." }
            else { "It goes in when Harness Manager next runs this session." };
        Delivery { outcome: Outcome::Waiting, route: "hook", note: note.into() }
    }

    fn quick(&self) -> bool { true }

    fn render(&self, mail: &[Mail]) -> String { super::for_model(mail) }

    fn room(&self) -> usize { ROOM }

    fn capabilities(&self, run: Option<&crate::hooks::Run>) -> Capabilities {
        let on = run.is_some();
        Capabilities { mid_turn: on, turn_end: on, idle_wake: false, can_send: on }
    }
}

/// The plugin folder in the data folder, its files written when they are not already that: `plugin.json`,
/// `hooks.json` and `.mcp.json`.
fn plugin(ctx: &Ctx) -> Result<std::path::PathBuf> {
    let dir = ctx.data.join("copilot-plugin");
    let command = crate::hooks::entry_command(ctx);
    // a permission request waits for its answer as long as Claude Code's does (`hooks::settings`)
    let held = ctx.settings.request_seconds.saturating_add(30);
    let hooks: serde_json::Map<String, Value> = EVENTS.iter().map(|e| (e.to_string(), json!([{"type": "command", "command": command, "timeoutSec": if *e == "PermissionRequest" { held } else { 10 }}]))).collect();
    let files = [
        ("plugin.json", json!({"name": super::mcp::NAME, "description": "Harness Manager: session states, permission requests and messages for sessions it starts."})),
        ("hooks.json", json!({"version": 1, "hooks": hooks})),
        (".mcp.json", json!({"mcpServers": {super::mcp::NAME: {"type": "stdio", "command": super::mcp::exe(), "args": ["mcp", "serve"], "tools": ["*"]}}})),
    ];
    for (name, v) in files {
        let path = dir.join(name);
        let want = serde_json::to_string_pretty(&v)?;
        if crate::util::read_or_empty(&path)? != want { crate::util::write_atomic(&path, want.as_bytes())?; }
    }
    Ok(dir)
}

/// A hook's answer in Copilot's form: Claude Code's `hookSpecificOutput` carries the permission decision or the
/// added context, which Copilot reads at the top level; the turn's-end answer (`decision`, `reason`) is the same.
pub fn answer(out: Value) -> Value {
    let h = &out["hookSpecificOutput"];
    if let Some(d) = h.get("decision").filter(|d| d.is_object()) { return d.clone(); }
    if let Some(c) = h.get("additionalContext") { return json!({"additionalContext": c}); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_gets_the_plugin_and_claude_code_answers_are_put_in_copilots_form() {
        let (_d, ctx) = crate::mail::tests::ctx();
        let p: Profile = serde_json::from_value(json!({"name": "c", "harness": "copilot", "kind": "subscription"})).unwrap();
        let a = Copilot.attach(&ctx, &p, &[]).unwrap();
        assert_eq!(a[0], "--plugin-dir");
        assert_eq!(a[2], "--allow-tool=harness-manager");
        let dir = std::path::PathBuf::from(&a[1]);
        let hooks: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("hooks.json")).unwrap()).unwrap();
        assert_eq!(hooks["version"], 1);
        assert_eq!(hooks["hooks"]["PermissionRequest"][0]["timeoutSec"], ctx.settings.request_seconds + 30);
        assert_eq!(hooks["hooks"]["Stop"][0]["timeoutSec"], 10);
        assert!(serde_json::from_str::<Value>(&std::fs::read_to_string(dir.join(".mcp.json")).unwrap()).unwrap()["mcpServers"]["harness-manager"]["args"] == json!(["mcp", "serve"]));
        assert!(Copilot.attach(&ctx, &p, &["login".into()]).unwrap().is_empty());

        let allow = json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}});
        assert_eq!(answer(allow), json!({"behavior": "allow"}));
        assert_eq!(answer(json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": "a message"}})), json!({"additionalContext": "a message"}));
        assert_eq!(answer(json!({"decision": "block", "reason": "a message"})), json!({"decision": "block", "reason": "a message"}));
        assert_eq!(Copilot.capabilities(None), Capabilities::default());
    }
}
