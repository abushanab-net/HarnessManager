//! Codex's part of messaging (`Messaging`). A launch gets the MCP server, and each of its calls names the thread it
//! comes from. A message goes to `codex queue`, a Codex process of its own, and Codex takes it at the session's next
//! turn: a working session when its turn ends, one that waits at its prompt starts a turn with it (known limit KL-23
//! has the test), a closed one when it is resumed. Codex runs without Harness Manager's hooks, so nothing reaches a
//! session in the middle of a turn.

use anyhow::{bail, Context, Result};

use super::{Capabilities, Delivery, Mail, Messaging, Outcome};
use crate::registry::Profile;
use crate::Ctx;

pub struct Codex;

/// The way a message went, as its row says it.
const ROUTE: &str = "codex queue";

impl Messaging for Codex {
    fn attach(&self, ctx: &Ctx, _p: &Profile, args: &[String]) -> Result<Vec<String>> {
        // not for Codex's own commands that take no MCP servers
        if !ctx.settings.session_hooks || matches!(args.first().map(String::as_str), Some("queue" | "login" | "logout" | "mcp" | "completion" | "debug" | "apply" | "app-server" | "help")) { return Ok(vec![]); }
        Ok(overrides().into_iter().flat_map(|o| ["-c".to_string(), o]).collect())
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

    /// `codex queue --thread <session> --message <text>`, under the session's account, for 30 seconds at most.
    fn deliver(&self, ctx: &Ctx, m: &Mail, profile: &str, session: &str) -> Delivery {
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

    /// A session `hrm run` started has the server to send with. One that Harness Manager does not run takes a
    /// message the same way while it is open, which nothing here can tell.
    fn capabilities(&self, run: Option<&crate::hooks::Run>) -> Capabilities {
        let on = run.is_some();
        Capabilities { mid_turn: false, turn_end: on, idle_wake: on, can_send: on }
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
        assert_eq!(Codex.capabilities(Some(&run)), Capabilities { mid_turn: false, turn_end: true, idle_wake: true, can_send: true });
        // session hooks off, or one of Codex's own commands: no server
        let p: Profile = serde_json::from_value(serde_json::json!({"name": "b", "harness": "codex", "kind": "subscription"})).unwrap();
        assert_eq!(Codex.attach(&ctx, &p, &["exec".into(), "hi".into()]).unwrap().len(), 8, "four overrides, each behind its -c");
        assert!(Codex.attach(&ctx, &p, &["queue".into()]).unwrap().is_empty());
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
