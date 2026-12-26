//! Local input for a run that owns its terminal.

use std::path::Path;

use anyhow::Result;

#[cfg(windows)]
mod control;
#[cfg_attr(not(windows), allow(dead_code))]
mod screen;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::run;
#[cfg(windows)]
#[doc(hidden)]
pub use windows::{run_shim, SHIM_COMMAND};

/// Submit a single line to a local run, by run ID or by the session ID reported by its hooks.
pub fn reply(data: &Path, run: &str, text: &str) -> Result<()> {
    #[cfg(windows)]
    {
        return control::send(data, run, control::Action::Reply(text));
    }
    #[cfg(not(windows))]
    {
        let _ = (data, run, text);
        anyhow::bail!("owned terminals are only available on Windows")
    }
}

/// Whether the screen of a local run asks for permission for the call that says `about`. An error: it does not, or it
/// cannot be read (only a run started to be read, `LaunchSpec::screen`, can).
pub fn asks(data: &Path, run: &str, about: &str) -> Result<()> { keyed(data, run, b'q', about) }

/// Approve or refuse, once, the call that says `about` at the permission prompt a local run shows now.
pub fn choose(data: &Path, run: &str, allow: bool, about: &str) -> Result<()> { keyed(data, run, if allow { b'y' } else { b'n' }, about) }

/// Type a message at a local run's prompt and send it, only while that prompt is empty.
pub fn message(data: &Path, run: &str, text: &str) -> Result<()> { keyed(data, run, b'm', text) }

fn keyed(data: &Path, run: &str, what: u8, text: &str) -> Result<()> {
    #[cfg(windows)]
    {
        return control::send(data, run, match what {
            b'm' => control::Action::Message(text),
            b'q' => control::Action::Asks(text),
            k => control::Action::Choose(k == b'y', text),
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (data, run, what, text);
        anyhow::bail!("owned terminals are only available on Windows")
    }
}

/// Send Ctrl+C to a local run, by run ID or by the session ID reported by its hooks.
pub fn stop(data: &Path, run: &str) -> Result<()> {
    #[cfg(windows)]
    {
        control::send(data, run, control::Action::Stop)?;
        stopped(data, run);
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let _ = (data, run);
        anyhow::bail!("owned terminals are only available on Windows")
    }
}

/// After Stop the session is at its prompt, and no hook says so (Claude Code fires no Stop event after an interrupt):
/// mark it done and close its requests, so Stop is not offered again, where another Ctrl+C would exit the tool.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn stopped(data: &Path, run: &str) {
    let r = rusqlite::Connection::open(data.join("hm.db")).and_then(|c| {
        c.busy_timeout(std::time::Duration::from_secs(2))?;
        let runs = "select run from run_state where run = ?1 or session_id = ?1";
        c.execute(&format!("update run_ask set state = 'closed' where state = 'open' and run in ({runs})"), [run])?;
        c.execute("update run_state set state = 'done', reason = '', ts = ?2 where run = ?1 or session_id = ?1", rusqlite::params![run, crate::util::now_ms()])
    });
    if let Err(e) = r { crate::log::info(&format!("stop: marking {run} done: {e:#}")); }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn after_stop_the_session_is_done_and_its_request_closed() {
        let t = tempfile::tempdir().unwrap();
        let ctx = crate::Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        ctx.db.with(|c| {
            c.execute("insert into run_state(run, pid, started, profile, harness, session_id, state) values('1:2', 1, 2, 'p', 'claude', 's-1', 'waiting')", [])?;
            c.execute("insert into run_ask(id, run, kind, tool, created, expires) values('a', '1:2', 'permission', 'Bash', 0, 9999999999999)", [])?;
            Ok(())
        }).unwrap();
        super::stopped(&ctx.data, "s-1"); // by session id, as the app and `hrm stop <session>` name it
        let (state, ask): (String, String) = ctx.db.read(|c| Ok(c.query_row("select (select state from run_state), (select state from run_ask)", [], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
        assert_eq!((state.as_str(), ask.as_str()), ("done", "closed"));
    }
}
