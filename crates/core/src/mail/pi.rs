//! Pi's and Oh My Pi's part of messaging (`Messaging`). A launch loads an extension of Harness Manager's
//! (`-e <file>`), which reports the session to `hrm hook` in Claude Code's terms and hands it what the hook answers:
//! a run starting is a prompt (the session works), a tool finishing is a tool call (a message goes in as a steer),
//! the run settling is a turn's end (it is done, or a message starts the next turn). While the session waits at its
//! prompt, `hrm hook --wait` runs beside it and wakes it with a message (`claude::wait_on`), as Claude Code's
//! waiting hook does. Pi asks no permission, so there is no request to answer.

use anyhow::{bail, Result};

use super::{Capabilities, Delivery, Mail, Messaging, Outcome};
use crate::registry::Profile;
use crate::Ctx;

pub struct Pi;

/// What one hand-over holds at most: a user message, kept under Claude Code's size so `render` is the same.
pub const ROOM: usize = 9000;

/// The extension: plain JavaScript (ESM), which both tools load. `__HRM__` is the `hrm` program, as a JSON string.
const EXTENSION: &str = r#"// Harness Manager: session states and messages for Pi and Oh My Pi sessions `hrm run` starts.
// Written by Harness Manager; it does nothing outside `hrm run` (no HRM_RUN in the environment).
import { spawn, spawnSync } from "node:child_process";

const HRM = __HRM__;
// Pi settles a run with agent_settled; Oh My Pi ends it with agent_end
const END = process.env.HRM_PI_TOOL === "omp" ? "agent_end" : "agent_settled";
let waiter = null;

function input(event, ctx, extra) {
  let sessionId = "";
  try { sessionId = ctx?.sessionManager?.getSessionId?.() ?? ""; } catch {}
  return JSON.stringify({ hook_event_name: event, session_id: sessionId, cwd: process.cwd(), ...extra });
}

function hook(event, ctx, extra) {
  if (!process.env.HRM_RUN) return null;
  const r = spawnSync(HRM, ["hook"], { input: input(event, ctx, extra), encoding: "utf8", timeout: 15000, windowsHide: true });
  if (r.status !== 0 || !r.stdout || !r.stdout.trim()) return null;
  try { return JSON.parse(r.stdout); } catch { return null; }
}

function stopWaiting() { if (waiter) { try { waiter.kill(); } catch {} waiter = null; } }

export default function (pi) {
  if (!process.env.HRM_RUN) return;
  pi.on("agent_start", async (_event, ctx) => { stopWaiting(); hook("UserPromptSubmit", ctx); });
  pi.on("tool_execution_end", async (event, ctx) => {
    const out = hook("PostToolUse", ctx, { tool_name: event?.toolName ?? "" });
    const text = out?.hookSpecificOutput?.additionalContext;
    if (text) pi.sendUserMessage(text, { deliverAs: "steer" });
  });
  pi.on(END, async (_event, ctx) => {
    const out = hook("Stop", ctx);
    if (out?.decision === "block" && out.reason) { pi.sendUserMessage(out.reason, { deliverAs: "followUp" }); return; }
    // at its prompt: a message sent now wakes it
    stopWaiting();
    const w = spawn(HRM, ["hook", "--wait"], { stdio: ["pipe", "ignore", "pipe"], windowsHide: true });
    waiter = w;
    let text = "";
    w.stderr.on("data", (d) => { text += d; });
    w.on("close", (code) => {
      if (waiter === w) waiter = null;
      if (code === 2 && text.trim()) pi.sendUserMessage(text.trim(), { deliverAs: "followUp" });
    });
    w.stdin.end(input("Stop", ctx));
  });
  pi.on("session_shutdown", async (_event, ctx) => { stopWaiting(); hook("SessionEnd", ctx); });
}
"#;

impl Messaging for Pi {
    fn attach(&self, ctx: &Ctx, _p: &Profile, args: &[String]) -> Result<Vec<String>> {
        // not for the tools' own commands, nor a run that is not a session in a terminal
        let own = matches!(args.first().map(String::as_str), Some("install" | "remove" | "uninstall" | "update" | "list" | "config" | "session" | "usage" | "-h" | "--help" | "-v" | "--version"));
        let headless = args.iter().any(|a| a == "--mode" || a.starts_with("--mode=") || a == "-p" || a == "--print" || a == "--no-tools");
        if !ctx.settings.session_hooks || own || headless { return Ok(vec![]); }
        let path = ctx.data.join("hrm-pi-extension.js");
        let want = EXTENSION.replace("__HRM__", &serde_json::to_string(&super::mcp::exe())?);
        if crate::util::read_or_empty(&path)? != want { crate::util::write_atomic(&path, want.as_bytes())?; }
        Ok(vec!["-e".into(), path.display().to_string()])
    }

    /// The session the run's extension reported, whatever the call says.
    fn identify(&self, recorded: &str, _thread: Option<&str>) -> Result<String> {
        if recorded.is_empty() { bail!(super::mcp::NOT_YET); }
        Ok(recorded.into())
    }

    fn deliver(&self, ctx: &Ctx, _m: &Mail, profile: &str, session: &str) -> Delivery {
        let open = ["pi", "omp"].iter().any(|h| super::has_run(ctx, h, profile, session));
        let note = if open { "The session takes it at its next step, or at once if it waits for you." } else { "It goes in when Harness Manager next runs this session." };
        Delivery { outcome: Outcome::Waiting, route: "hook", note: note.into() }
    }

    fn quick(&self) -> bool { true }

    fn render(&self, mail: &[Mail]) -> String { super::for_model(mail) }

    fn room(&self) -> usize { ROOM }

    /// The extension takes messages at every moment; the session has no `harness-manager` MCP tools to answer with
    /// (it can run `hrm tell`).
    fn capabilities(&self, run: Option<&crate::hooks::Run>) -> Capabilities {
        let on = run.is_some();
        Capabilities { mid_turn: on, turn_end: on, idle_wake: on, can_send: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_launch_loads_the_extension_and_the_tools_own_commands_do_not() {
        let (_d, ctx) = crate::mail::tests::ctx();
        let p: Profile = serde_json::from_value(serde_json::json!({"name": "p", "harness": "pi", "kind": "subscription"})).unwrap();
        let a = Pi.attach(&ctx, &p, &[]).unwrap();
        assert_eq!(a[0], "-e");
        let js = std::fs::read_to_string(&a[1]).unwrap();
        assert!(js.contains(&format!("const HRM = {};", serde_json::to_string(&super::super::mcp::exe()).unwrap())), "the hrm program, quoted");
        assert!(js.contains("\"UserPromptSubmit\"") && js.contains("\"PostToolUse\"") && js.contains("\"Stop\"") && js.contains("[\"hook\", \"--wait\"]"));
        for own in [vec!["update".to_string()], vec!["--mode".into(), "rpc".into()], vec!["-p".into(), "hi".into()]] {
            assert!(Pi.attach(&ctx, &p, &own).unwrap().is_empty(), "{own:?}");
        }
        assert_eq!(Pi.capabilities(None), Capabilities::default());
    }
}
