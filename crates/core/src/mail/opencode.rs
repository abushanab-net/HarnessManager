//! OpenCode's part of messaging (`Messaging`), for OpenCode 2. A launch of an account other than main loads a server
//! plugin of Harness Manager's (`plugins` in `OPENCODE_CONFIG_CONTENT`, which only a `--standalone` launch passes on,
//! so the main account, which talks to OpenCode's shared background service, gets none). The plugin reports each
//! session to `hrm hook` in Claude Code's terms and acts on what the hook answers: a run starting is a prompt, a run
//! ending is a turn's end (a message starts the next run, through `session.prompt`), a permission OpenCode is about
//! to ask (`permission.hook("evaluate")`) waits for the app's answer, and while a session waits `hrm hook --wait` wakes
//! it with a message. Every call is asynchronous: the plugin runs inside OpenCode's server.

use anyhow::{bail, Result};

use super::{Capabilities, Delivery, Mail, Messaging, Outcome};
use crate::registry::Profile;
use crate::Ctx;

pub struct OpenCode;

pub const ROOM: usize = 9000;

/// The plugin's server part: plain JavaScript (`Plugin.define` returns its object as it is). `__HRM__` is the `hrm`
/// program, as a JSON string.
const PLUGIN: &str = r#"// Harness Manager: session states, permission requests and messages for OpenCode sessions `hrm run` starts.
// Written by Harness Manager; it does nothing outside `hrm run` (no HRM_RUN in the environment).
import { spawn } from "node:child_process";

const HRM = __HRM__;

// `hrm hook` with one event: its JSON answer, or with `wait` the message that wakes the session (exit code 2)
function hook(event, sessionID, extra, wait) {
  let child = null;
  const done = new Promise((resolve) => {
    try { child = spawn(HRM, wait ? ["hook", "--wait"] : ["hook"], { stdio: ["pipe", "pipe", "pipe"], windowsHide: true }); }
    catch { return resolve(null); }
    let out = "", err = "";
    child.stdout.on("data", (d) => { out += d; });
    child.stderr.on("data", (d) => { err += d; });
    child.on("error", () => resolve(null));
    child.on("close", (code) => {
      if (wait) return resolve(code === 2 && err.trim() ? err.trim() : null);
      try { resolve(out.trim() ? JSON.parse(out) : null); } catch { resolve(null); }
    });
    child.stdin.end(JSON.stringify({ hook_event_name: event, session_id: sessionID, cwd: process.cwd(), ...extra }));
  });
  return { child, done };
}

export default {
  id: "harness-manager",
  setup(ctx) {
    if (!process.env.HRM_RUN) return;
    const controller = new AbortController();
    const waiters = new Map();
    const stopWaiting = (id) => { const w = waiters.get(id); if (w) { try { w.kill(); } catch {} waiters.delete(id); } };
    const prompt = (sessionID, text) => ctx.session.prompt({ sessionID, text }).catch(() => {});

    void (async () => {
      const types = ["session.execution.started", "session.execution.succeeded", "session.execution.failed", "session.execution.interrupted"];
      for await (const e of ctx.event.subscribe({ types, signal: controller.signal })) {
        const id = e?.data?.sessionID;
        if (!id) continue;
        if (e.type === "session.execution.started") { stopWaiting(id); await hook("UserPromptSubmit", id).done; continue; }
        if (e.type === "session.execution.interrupted" && e.data.reason === "shutdown") { stopWaiting(id); await hook("SessionEnd", id).done; continue; }
        const out = await hook("Stop", id).done;
        if (out?.decision === "block" && out.reason) { await prompt(id, out.reason); continue; }
        // at its prompt: a message sent now wakes it
        stopWaiting(id);
        const w = hook("Stop", id, {}, true);
        if (w.child) waiters.set(id, w.child);
        w.done.then((text) => { if (waiters.get(id) === w.child) waiters.delete(id); if (text) prompt(id, text); });
      }
    })().catch(() => {});

    // a permission OpenCode would ask: the app's answer, or OpenCode's own prompt when none comes
    void Promise.resolve(ctx.permission.hook("evaluate", async (event) => {
      if (event.effect !== "ask") return;
      const out = await hook("PermissionRequest", event.sessionID, { tool_name: event.action, tool_input: { command: (event.resources || []).join(" ") } }).done;
      const d = out?.hookSpecificOutput?.decision;
      if (d?.behavior === "allow") event.effect = "allow";
      else if (d?.behavior === "deny") { event.effect = "deny"; event.message = d.message || "Denied in Harness Manager."; }
    })).catch(() => {});

    return () => { controller.abort(); for (const id of [...waiters.keys()]) stopWaiting(id); };
  },
};
"#;

/// The plugin folder, its server part written when it is not already that, as the `plugins` entry OpenCode takes:
/// a `file://` URL. None while `session_hooks` is off.
pub fn plugin_entry(ctx: &Ctx) -> Result<Option<String>> {
    if !ctx.settings.session_hooks { return Ok(None); }
    let dir = ctx.data.join("opencode-plugin");
    let path = dir.join("server.js");
    let want = PLUGIN.replace("__HRM__", &serde_json::to_string(&super::mcp::exe())?);
    if crate::util::read_or_empty(&path)? != want { crate::util::write_atomic(&path, want.as_bytes())?; }
    let p = dir.display().to_string().replace('\\', "/");
    Ok(Some(if p.starts_with('/') { format!("file://{p}") } else { format!("file:///{p}") }))
}

impl Messaging for OpenCode {
    /// Nothing on the command line: the plugin goes in the launch's `OPENCODE_CONFIG_CONTENT` (`plugin_entry`).
    fn attach(&self, _ctx: &Ctx, _p: &Profile, _args: &[String]) -> Result<Vec<String>> { Ok(vec![]) }

    fn identify(&self, recorded: &str, _thread: Option<&str>) -> Result<String> {
        if recorded.is_empty() { bail!(super::mcp::NOT_YET); }
        Ok(recorded.into())
    }

    fn deliver(&self, ctx: &Ctx, _m: &Mail, profile: &str, session: &str) -> Delivery {
        if ctx.registry().ok().and_then(|r| r.get(profile).ok().map(|p| p.main)).unwrap_or(false) {
            return Delivery { outcome: Outcome::Unsupported, route: "hook", note: "The main OpenCode account runs on OpenCode's background service, which Harness Manager's plugin cannot reach; another OpenCode account takes messages.".into() };
        }
        let note = if super::has_run(ctx, "opencode", profile, session) { "The session takes it when its run ends, or at once if it waits for you." }
            else { "It goes in when Harness Manager next runs this session." };
        Delivery { outcome: Outcome::Waiting, route: "hook", note: note.into() }
    }

    fn quick(&self) -> bool { true }

    fn render(&self, mail: &[Mail]) -> String { super::for_model(mail) }

    fn room(&self) -> usize { ROOM }

    /// A message goes in when a run ends or while the session waits, not beside a tool call; the session has no
    /// `harness-manager` MCP tools (it can run `hrm tell`).
    fn capabilities(&self, run: Option<&crate::hooks::Run>) -> Capabilities {
        let on = run.is_some();
        Capabilities { mid_turn: false, turn_end: on, idle_wake: on, can_send: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plugin_is_written_once_and_named_by_a_file_url() {
        let (_d, ctx) = crate::mail::tests::ctx();
        let entry = plugin_entry(&ctx).unwrap().unwrap();
        assert!(entry.starts_with("file:///") && entry.ends_with("/opencode-plugin"), "{entry}");
        let js = std::fs::read_to_string(ctx.data.join("opencode-plugin").join("server.js")).unwrap();
        assert!(js.contains(&format!("const HRM = {};", serde_json::to_string(&super::super::mcp::exe()).unwrap())));
        assert!(js.contains("ctx.permission.hook(\"evaluate\"") && js.contains("session.execution.started"));
        assert_eq!(OpenCode.capabilities(None), Capabilities::default());
    }
}
