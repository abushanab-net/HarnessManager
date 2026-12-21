//! Codex's part of messaging (`Messaging`). A launch gets the MCP server, whose calls name the thread they come
//! from, and `hrm hook` for four events, trusted for that launch alone (`hook_overrides`). A session whose hook
//! reported it at work takes a message through that hook, at its next tool call or when its turn ends
//! (`claude::hook`: Codex's hooks take Claude Code's answers). Any other session gets it through `codex queue`, a
//! Codex process of its own: one that waits at its prompt starts a turn with it (known limit KL-23 has the test), a
//! closed one takes it when it is resumed.

use anyhow::{bail, Context, Result};

use super::{Capabilities, Delivery, Mail, Messaging, Outcome};
use crate::registry::Profile;
use crate::Ctx;

pub struct Codex;

/// The way a message went, as its row says it.
const ROUTE: &str = "codex queue";

/// The events Codex reports to `hrm hook`: a prompt (the session works), a tool call, the turn's end (it is done),
/// which are the three moments a message is handed over, and an approval Codex is about to ask for, which waits for
/// an answer in the app (Codex's `PermissionRequest` takes Claude Code's `decision`; no answer shows Codex's own
/// prompt). With each, the name Codex keys it by, and whether its answer goes in as context beside something.
const EVENTS: [(&str, &str, bool); 4] = [("UserPromptSubmit", "user_prompt_submit", true), ("PostToolUse", "post_tool_use", true), ("Stop", "stop", false), ("PermissionRequest", "permission_request", false)];

/// Seconds a hook entry may run. `hrm hook` answers in well under one, and waits a second at most at a turn's end.
const TIMEOUT: u32 = 10;

impl Messaging for Codex {
    fn attach(&self, ctx: &Ctx, _p: &Profile, args: &[String]) -> Result<Vec<String>> {
        // not for Codex's own commands that take no MCP servers
        if !ctx.settings.session_hooks || matches!(args.first().map(String::as_str), Some("queue" | "login" | "logout" | "mcp" | "completion" | "debug" | "apply" | "app-server" | "help")) { return Ok(vec![]); }
        Ok(overrides().into_iter().chain(hook_overrides(ctx)).flat_map(|o| ["-c".to_string(), o]).collect())
    }

    /// The thread the call names (`_meta.threadId`, set in `core/src/mcp_tool_call.rs` of Codex 0.178.0): one run can
    /// hold several threads, and no hook reports any. A call without it is refused: a guess (the newest session of
    /// the folder) put a run under the wrong one.
    fn identify(&self, _recorded: &str, thread: Option<&str>) -> Result<String> {
        // it becomes part of the session's key: nothing but what a thread id holds
        let Some(thread) = thread.filter(|t| !t.is_empty() && t.len() <= 64 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) else {
            bail!("Codex did not name the thread that made this call (`_meta.threadId`), so Harness Manager cannot tell which session this is and does not guess. \
                Codex 0.178.0 names it: update Codex, then start the session again.")
        };
        Ok(thread.into())
    }

    /// A session at work takes it through its hook. Else `codex queue --thread <session> --message <text>`, under
    /// the session's account, for 30 seconds at most.
    fn deliver(&self, ctx: &Ctx, m: &Mail, profile: &str, session: &str) -> Delivery {
        // "working" is only ever written by a hook event of that run, so the hook runs there; at the turn's end it
        // looks once more for a message this answer has not let go of yet (`claude::hook`)
        if crate::hooks::runs(ctx).unwrap_or_default().iter().any(|r| r.harness == "codex" && r.profile == profile && r.session_id == session && r.state == "working") {
            return Delivery { outcome: Outcome::Waiting, route: "hook", note: "The session takes it at its next step.".into() };
        }
        let args: Vec<String> = ["queue", "--thread", session, "--message", &self.render(std::slice::from_ref(m))].iter().map(|s| s.to_string()).collect();
        let out = crate::service::launch_spec(ctx, profile, &args).and_then(|mut s| {
            // a batch file takes no line break in an argument (issue 28): skip npm's shim, else keep the text on one line
            if !s.unwrap_npm_shim() && crate::launch::is_batch(&s.program) {
                for a in &mut s.args { *a = a.replace(['\r', '\n'], " "); }
            }
            let mut c = s.command();
            c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
            #[cfg(windows)]
            { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
            #[cfg(unix)]
            { use std::os::unix::process::CommandExt; c.process_group(0); } // so the timeout ends what it started too
            let mut child = c.spawn().with_context(|| format!("start {}", s.program.display()))?;
            // a Codex that does not answer must not hold up `hrm tell` or the delivery behind the MCP `send`
            let start = std::time::Instant::now();
            while child.try_wait()?.is_none() {
                if start.elapsed() > std::time::Duration::from_secs(30) { kill_tree(&mut child); bail!("codex queue did not finish within 30 seconds"); }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Ok(child.wait_with_output()?)
        });
        let (outcome, note) = match out {
            // Codex's queue has it, the session not yet
            Ok(o) if o.status.success() => (Outcome::Accepted, "Codex takes it at the session's next turn.".to_string()),
            Ok(o) => (Outcome::Failed, crate::util::truncate(String::from_utf8_lossy(&o.stderr).trim(), 300)),
            Err(e) => (Outcome::Failed, crate::util::truncate(&format!("{e:#}"), 300)),
        };
        Delivery { outcome, route: ROUTE, note }
    }

    fn quick(&self) -> bool { false }

    fn render(&self, mail: &[Mail]) -> String { super::for_model(mail) }

    /// `codex queue` carries one message a call; this holds what `inbox` takes at once, as it did before each tool
    /// had its file. How much of a long tool answer Codex shows its model is not measured.
    fn room(&self) -> usize { 9000 }

    /// A session `hrm run` started has the hook and the server to send with (`run` is one whose hook reported). One
    /// that Harness Manager does not run takes a message from Codex's queue while it is open, which nothing here
    /// can tell.
    fn capabilities(&self, run: Option<&crate::hooks::Run>) -> Capabilities {
        let on = run.is_some();
        Capabilities { mid_turn: on, turn_end: on, idle_wake: on, can_send: on }
    }
}

/// The `-c` overrides that give a launch the server, `HRM_RUN` passed on to it (Codex gives an MCP server only the
/// variables it is told to). Not TOML, the path is read as plain text. Its tools run without an approval prompt,
/// which would hold a `send` as it did in Claude Code (issue 28): `approve` is one of auto, prompt, writes and
/// approve in Codex 0.178.0, which refuses a launch with a value it does not know.
fn overrides() -> Vec<String> {
    let (name, exe) = (super::mcp::NAME, super::mcp::exe());
    vec![format!("mcp_servers.{name}.command={exe}"), format!("mcp_servers.{name}.args=[\"mcp\", \"serve\"]"),
        format!("mcp_servers.{name}.env_vars=[\"{}\"]", crate::hooks::RUN_VAR), format!("mcp_servers.{name}.default_tools_approval_mode=approve")]
}

/// The `-c` overrides that give a launch `hrm hook` for `EVENTS`, and trust for these entries alone. Codex runs a
/// hook from the command line only when its `hooks.state.<key>.trusted_hash` is the hash of the entry as it stands,
/// and reads that state from the user's config and from the command line (`hook_states_from_stack` in its 0.178.0
/// source). Given here, it holds for this launch and for nothing but our entries: a project's own hooks, and the
/// user's, are reviewed by Codex as before. `--dangerously-bypass-hook-trust` would run them all unreviewed.
/// `additionalContextLimit=0`: a long message goes in whole, where Codex would cut context to a preview (it warns
/// about the key on an event without context, so the turn's end has none).
fn hook_overrides(ctx: &Ctx) -> Vec<String> {
    // a JSON string is a TOML string as well
    let command = serde_json::to_string(&crate::hooks::entry_command(ctx)).unwrap_or_default();
    // where Codex says an entry from the command line comes from (`config_toml_source_path`), which starts its key
    let source = if cfg!(windows) { r"C:\<session-flags>\config.toml" } else { "/<session-flags>/config.toml" };
    // an approval waits for its answer in the app, as Claude Code's does (`hooks::settings`)
    let timeout = |event: &str| if event == "PermissionRequest" { ctx.settings.request_seconds.saturating_add(30) } else { TIMEOUT };
    let mut v: Vec<String> = EVENTS.iter().map(|(event, _, context)| format!("hooks.{event}=[{{hooks=[{{type=\"command\",command={command},timeout={}{}}}]}}]", timeout(event), if *context { ",additionalContextLimit=0" } else { "" })).collect();
    let trusted: Vec<String> = EVENTS.iter().map(|(event, label, context)| format!("'{source}:{label}:0:0'={{trusted_hash=\"{}\"}}", trusted_hash(label, &command, *context, timeout(event)))).collect();
    v.push(format!("hooks.state={{{}}}", trusted.join(",")));
    v
}

/// The hash Codex gives one of our entries (`hook_hash` and `version_for_toml` in its source): SHA-256 of the entry
/// as JSON with its keys in order. `command`: the command as a JSON string. A Codex that hashes another way finds
/// the entry untrusted: it does not run it and asks to review it, and messages go through `codex queue` as before.
fn trusted_hash(label: &str, command: &str, context: bool, timeout: u32) -> String {
    let limit = if context { "\"additionalContextLimit\":0," } else { "" };
    let entry = format!("{{\"event_name\":\"{label}\",\"hooks\":[{{{limit}\"async\":false,\"command\":{command},\"timeout\":{timeout},\"type\":\"command\"}}]}}");
    format!("sha256:{}", crate::util::sha256_hex(entry.as_bytes()))
}

/// Stop `child` and every process it started: node behind npm's shim starts `codex.exe`, which would outlive it.
fn kill_tree(child: &mut std::process::Child) {
    let pid = child.id().to_string();
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; let _ = std::process::Command::new("taskkill").args(["/PID", &pid, "/T", "/F"]).creation_flags(0x0800_0000).output(); }
    #[cfg(unix)]
    { let _ = std::process::Command::new("kill").args(["-s", "KILL", "--", &format!("-{pid}")]).output(); }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::{get, tests::{ctx, queue}};

    /// Fix 7: what Codex brings: its session is the thread the call names, a message goes to its queue (here no
    /// account `b` exists to start Codex for, so it fails), and nothing reaches a session in the middle of a turn.
    #[test]
    fn a_codex_session_is_the_thread_its_call_names_and_takes_its_messages_from_codex_queue() {
        let (_d, ctx) = ctx();
        assert_eq!(Codex.identify("t-1", Some("t-2")).unwrap(), "t-2", "the call, whatever the run last kept");
        for bad in [None, Some(""), Some("a/b"), Some("x y")] { assert!(Codex.identify("t-1", bad).unwrap_err().to_string().contains("does not guess"), "{bad:?}"); }
        let m = get(&ctx, &queue(&ctx, "codex/b/t-1", "bump argo")).unwrap().unwrap();
        let d = Codex.deliver(&ctx, &m, "b", "t-1");
        assert!(d.outcome == Outcome::Failed && d.route == "codex queue" && !d.note.is_empty(), "{d:?}");
        assert!(!Codex.quick(), "a Codex process of its own: the MCP `send` does not wait for it");
        assert_eq!(Codex.capabilities(None), Capabilities::default());
        let run = crate::hooks::Run { run: "r".into(), pid: 1, hwnd: 0, profile: "b".into(), harness: "codex".into(), session_id: "t-1".into(), cwd: String::new(), state: "working".into(),
            reason: String::new(), ts: 0, version: 0, terminal: false, mode: String::new(), ask: None };
        assert_eq!(Codex.capabilities(Some(&run)), Capabilities { mid_turn: true, turn_end: true, idle_wake: true, can_send: true });
        // one of Codex's own commands gets no server and no hook
        let p: Profile = serde_json::from_value(serde_json::json!({"name": "b", "harness": "codex", "kind": "subscription"})).unwrap();
        assert_eq!(Codex.attach(&ctx, &p, &["exec".into(), "hi".into()]).unwrap().len(), 18, "four overrides for the server, four hooks and their trust, each behind its -c");
        assert!(Codex.attach(&ctx, &p, &["queue".into()]).unwrap().is_empty());
    }

    /// Fix 8: a session whose hook reported it at work takes a message through that hook; any other goes to
    /// `codex queue` (which fails here: no account `b` exists to start Codex for).
    #[test]
    fn a_codex_session_at_work_takes_its_message_through_the_hook_and_any_other_from_codex_queue() {
        let (_d, ctx) = ctx();
        let pid = std::process::id();
        let run = format!("{pid}:1");
        ctx.db.with(|c| Ok(c.execute("insert into run_state(run, pid, started, profile, harness, session_id, state) values(?1, ?2, ?3, 'b', 'codex', 't-1', 'done')",
            rusqlite::params![run, pid, crate::procs::start_ms(pid).unwrap_or(0)])?)).unwrap();
        let m = get(&ctx, &queue(&ctx, "codex/b/t-1", "bump argo")).unwrap().unwrap();
        assert_eq!(Codex.deliver(&ctx, &m, "b", "t-1").route, "codex queue", "it waits at its prompt: Codex's queue starts its turn");
        ctx.db.with(|c| Ok(c.execute("update run_state set state = 'working'", [])?)).unwrap();
        assert_eq!(Codex.deliver(&ctx, &m, "b", "t-2").route, "codex queue", "another session of the account");
        let d = Codex.deliver(&ctx, &m, "b", "t-1");
        assert_eq!((d.outcome, d.route), (Outcome::Waiting, "hook"), "{d:?}");
        // its hook hands it over beside the next tool result, as Codex's PostToolUse takes it
        let c = rusqlite::Connection::open(ctx.data.join("hm.db")).unwrap();
        let out = crate::mail::claude::hook(&c, &run, &serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "t-1", "tool_name": "shell"})).unwrap().unwrap();
        assert!(out["hookSpecificOutput"]["hookEventName"] == "PostToolUse" && out["hookSpecificOutput"]["additionalContext"].as_str().unwrap().contains("bump argo"), "{out}");
        // a sub-agent's tool call names the same session: nothing is handed into its context
        queue(&ctx, "codex/b/t-1", "for the parent");
        let ev = |agent: serde_json::Value| serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "t-1", "agent_id": agent});
        assert_eq!(crate::mail::claude::hook(&c, &run, &ev("a-7".into())).unwrap(), None);
        assert!(crate::mail::claude::hook(&c, &run, &ev(serde_json::Value::Null)).unwrap().is_some());
    }

    /// Fix 8: the hash that trusts an entry is the one Codex gives it. These three were read from Codex 0.178.0
    /// (`hooks/list` of its app-server, 17 Dec 2026) for entries with this command and a timeout of 10.
    #[test]
    fn the_trusted_hash_of_a_hook_entry_is_the_one_codex_gives_it() {
        let command = "\"C:/x/hrm.exe hook\"";
        assert_eq!(trusted_hash("user_prompt_submit", command, true, 10), "sha256:888be846ec14af968e95990c6d7dda941c7d9db2e29c275c5b2fc698e7861160");
        assert_eq!(trusted_hash("post_tool_use", command, true, 10), "sha256:18d62268c782fdba0138502effcbab0c8f3901f785cc1bf05d9c09c0cb2e6527");
        assert_eq!(trusted_hash("stop", command, false, 10), "sha256:376061bb6e120a72b57706d2cfa70209ba0e68fc741460d756029f89b3ad6e7d");
        let (_d, ctx) = ctx();
        let over = hook_overrides(&ctx);
        assert!(over[1].starts_with("hooks.PostToolUse=[{hooks=[{type=\"command\",command=\"") && over[1].ends_with("hook\",timeout=10,additionalContextLimit=0}]}]"), "{}", over[1]);
        assert!(over[2].ends_with("timeout=10}]}]") && over[4].starts_with("hooks.state={'") && over[4].matches("trusted_hash=\"sha256:").count() == 4, "{over:?}");
        // an approval waits for the app's answer as long as Claude Code's does
        let held = ctx.settings.request_seconds.saturating_add(30);
        assert!(over[3].starts_with("hooks.PermissionRequest=[") && over[3].ends_with(&format!("timeout={held}}}]}}]")), "{}", over[3]);
        assert!(over[4].contains(&trusted_hash("permission_request", &serde_json::to_string(&crate::hooks::entry_command(&ctx)).unwrap(), false, held)));
    }

    /// The timeout of `codex queue` ends what the child started too: node behind npm's shim starts `codex.exe`.
    #[test]
    fn kill_tree_ends_the_grandchild_too() {
        use std::io::BufRead;
        #[cfg(windows)]
        let mut c = { let mut c = std::process::Command::new("powershell");
            c.args(["-NoProfile", "-Command", "$p = Start-Process ping.exe -ArgumentList '-n','60','127.0.0.1' -PassThru -WindowStyle Hidden; $p.Id; $p.WaitForExit()"]); c };
        #[cfg(unix)]
        let mut c = { use std::os::unix::process::CommandExt; let mut c = std::process::Command::new("sh"); c.args(["-c", "sleep 60 & echo $!; wait"]).process_group(0); c };
        let mut child = c.stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let grandchild = line.trim().to_string();
        let alive = |pid: &str| if cfg!(windows) {
            String::from_utf8_lossy(&std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().unwrap().stdout).contains(pid)
        } else { std::process::Command::new("kill").args(["-0", pid]).status().unwrap().success() };
        assert!(alive(&grandchild), "the grandchild {grandchild} runs");
        kill_tree(&mut child);
        let start = std::time::Instant::now();
        while alive(&grandchild) && start.elapsed() < std::time::Duration::from_secs(5) { std::thread::sleep(std::time::Duration::from_millis(100)); }
        assert!(!alive(&grandchild), "the grandchild {grandchild} was left running");
    }
}
