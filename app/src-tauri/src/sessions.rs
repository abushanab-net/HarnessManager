//! Sessions and Projects: the lists, one transcript, resuming, tags, project names and pins.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use hrm_core::service::{self, SessionFilter};
use hrm_core::Ctx;
use serde_json::{json, Value};

use crate::{opt, s, AppState};

pub fn sessions(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let mut f: SessionFilter = serde_json::from_value(a["filter"].clone()).unwrap_or_default();
    f.scope = f.scope.or_else(|| opt(a, "scope"));
    // one family graph for the groups and both counts (KL-8)
    let g = service::family_graph(ctx)?;
    Ok(json!({"groups": service::grouped_sessions_in(ctx, &f, a["group"].as_str().unwrap_or("project"), Some(&g))?, "total": service::sessions_total_in(ctx, &f, Some(&g))?,
        "tools": service::sessions_by_tool_in(ctx, &f, Some(&g))?}))
}

// with `device` another computer's: its fetched transcript (phase 3)
pub fn transcript(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let t = match opt(a, "device").filter(|d| d != &ctx.db.device) {
        Some(d) => hrm_core::transcripts::remote_transcript(ctx, &d, &s(a, "profile")?, &s(a, "id")?)?,
        None => service::transcript(ctx, &s(a, "profile")?, &s(a, "id")?)?,
    };
    // brief: only that many of the last turns whole, and those from number `from` on; an open session is read again at every change
    Ok(json!(match a["brief"].as_u64() { Some(n) => t.brief(n as usize, a["from"].as_u64().map(|n| n as usize)), None => t }))
}

// size and time only: an open session's page polls it and re-reads the transcript when it changes
pub fn file_stamp(_: &AppState, _: &Ctx, a: &Value) -> Result<Value> {
    let m = std::fs::metadata(s(a, "path")?)?;
    Ok(json!([m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64)]))
}

/// `code`: resume in VS Code instead of a terminal; `closed`: the owner says the folder's window is closed.
fn in_code(a: &Value) -> Option<bool> { (a["code"] == true).then(|| a["closed"] == true) }

pub fn resume(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let (profile, id) = (s(a, "profile")?, s(a, "id")?);
    // the folder is the one the session's row names, not one typed: gone, it is left out, where `hrm resume --cwd` is refused
    let cwd = opt(a, "cwd").map(PathBuf::from).filter(|p| p.is_dir());
    if let Some(closed) = in_code(a) { return service::resume_in_code(ctx, &profile, &id, cwd, closed); }
    service::resume(ctx, &profile, &id, cwd)?;
    Ok(json!(true))
}

/// An archived session back in its tool, in the folder chosen (`cwd`, else its own), resumed when `resume`.
pub fn archive_restore(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let (profile, id) = (s(a, "profile")?, s(a, "id")?);
    let cwd = opt(a, "cwd").map(PathBuf::from);
    hrm_core::archive::restore(ctx, &profile, &id, cwd.as_deref(), a["resume"] == true)
}

pub fn export_markdown(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let out = hrm_core::transcripts::markdown(&service::transcript(ctx, &s(a, "profile")?, &s(a, "id")?)?);
    // whole or not at all: a reader (or a test) never sees it half written
    hrm_core::util::write_atomic(std::path::Path::new(&s(a, "path")?), out.as_bytes())?;
    Ok(json!(true))
}

pub fn show_window(_: &AppState, _: &Ctx, a: &Value) -> Result<Value> {
    if !cfg!(windows) { bail!("showing a console window is not available on this system; switch to its terminal"); }
    Ok(json!(focus_console(a["hwnd"].as_i64().unwrap_or(0), a["pid"].as_u64().context("pid")? as u32)))
}

/// Best effort: the console window `hrm run` recorded (`hwnd`), or the window that owns it (Windows Terminal owns
/// the hidden one its tabs have; the window comes forward, not the tab); else the window of process `pid`.
pub fn focus_console(hwnd: i64, pid: u32) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetAncestor, IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, ShowWindow, GA_ROOTOWNER, SW_RESTORE};
        let h = hwnd as windows_sys::Win32::Foundation::HWND;
        if !h.is_null() && IsWindow(h) != 0 {
            let top = GetAncestor(h, GA_ROOTOWNER);
            let top = if top.is_null() { h } else { top };
            if IsWindowVisible(top) != 0 {
                if IsIconic(top) != 0 { ShowWindow(top, SW_RESTORE); }
                if SetForegroundWindow(top) != 0 { return true; }
            }
        }
    }
    let _ = hwnd;
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-Command", &format!("(New-Object -ComObject WScript.Shell).AppActivate({pid})")]);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // CREATE_NO_WINDOW
    c.output().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "True").unwrap_or(false)
}

/// The sessions hrm run started, as their hooks last reported (see `hrm_core::hooks`).
pub fn needs(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { Ok(json!(hrm_core::hooks::runs(ctx)?)) }

/// The answer to a request a session's hook holds (`{id, behavior}` or `{id, answers}`); false: it was no longer
/// open (answered in the terminal, or expired), and the answer was dropped.
pub fn answer(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { Ok(json!(hrm_core::hooks::answer(ctx, &s(a, "id")?, a)?)) }

/// One line typed into a session that owns its terminal (`{run, text}`); a text of several lines is refused there.
pub fn reply(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::terminal::reply(&ctx.data, &s(a, "run")?, &s(a, "text")?)?; Ok(json!(true)) }

/// Ctrl+C in a session that owns its terminal (`{run}`).
pub fn stop(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::terminal::stop(&ctx.data, &s(a, "run")?)?; Ok(json!(true)) }

pub fn session_stats(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::dash::session_stats(ctx, &s(a, "profile")?, &s(a, "id")?) }

// resume here (phase 3): a session from another computer as a fork in this computer's clone
pub fn session_resume_here(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    hrm_core::transcripts::resume_here(ctx, &s(a, "device")?, &s(a, "harness")?, &s(a, "profile")?, &s(a, "id")?, opt(a, "cwd").map(PathBuf::from).as_deref(), in_code(a))
}

// one of this computer's sessions continued with another account of the same tool
pub fn session_resume_as(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    hrm_core::transcripts::resume_as(ctx, &s(a, "profile")?, &s(a, "id")?, &s(a, "as")?, opt(a, "cwd").map(PathBuf::from).as_deref(), in_code(a))
}

// a name in the tool's own record (Claude Code's /rename line, Codex's session index), so the tool shows it too
pub fn session_rename(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { service::rename_session(ctx, &s(a, "profile")?, &s(a, "id")?, &s(a, "name")?)?; Ok(json!(true)) }

pub fn transcripts_status(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { hrm_core::transcripts::status(ctx) }

// Tell: a message to a session from you (`to`: <tool>/<account>/<id>, with <computer>/ in front for another computer)
pub fn session_tell(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let to = hrm_core::mail::resolve(ctx, &s(a, "to")?)?;
    Ok(json!(hrm_core::mail::send(ctx, &to, &s(a, "text")?, &hrm_core::mail::Sender::you())?))
}

// how a session's family is doing (`key`: <tool>/<account>/<id>), and the messages of the last day to and from it
pub fn family_status(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let f = hrm_core::mail::family(ctx, &s(a, "key")?)?;
    let keys: Vec<&str> = f["members"].as_array().into_iter().flatten().filter_map(|m| m["key"].as_str()).collect();
    // the family's messages: to or from any of its members
    let mail: Vec<_> = hrm_core::mail::list(ctx, None)?.into_iter().filter(|m| keys.contains(&m.to.as_str()) || keys.contains(&m.from.as_str())).collect();
    Ok(json!({"family": f, "mail": mail}))
}

// tags: free text on sessions ("session", key profile/id) and projects ("project", the project key)
pub fn tag_set(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let tags: Vec<String> = a["tags"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
    service::tag_set(ctx, &s(a, "kind")?, &s(a, "key")?, &tags)?;
    Ok(json!(true))
}

// related sessions: a tie of yours (`{child, parent}`, session keys `<harness>/<profile>/<id>`), an untie (`{child}`), and a family for the timeline (`{key}`)
pub fn session_link_set(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { service::session_link_set(ctx, &s(a, "child")?, &s(a, "parent")?)?; Ok(json!(true)) }

pub fn session_link_clear(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { service::session_link_clear(ctx, &s(a, "child")?)?; Ok(json!(true)) }

pub fn session_family(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { service::session_family(ctx, &s(a, "key")?) }

pub fn tag_list(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    Ok(json!(ctx.db.tag_list()?.into_iter().map(|(t, s, p)| json!({"tag": t, "sessions": s, "projects": p})).collect::<Vec<_>>()))
}

pub fn projects(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { Ok(json!(service::projects(ctx, a["days"].as_i64(), a["scope"].as_str())?)) }
/// The latest sessions of every pinned project at once (the cards of Projects): `{key: [session…]}`.
pub fn pinned_recent(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { Ok(json!(service::pinned_recent(ctx, a["per"].as_i64().unwrap_or(3))?)) }

pub fn project_alias(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { service::alias_project(ctx, &s(a, "key")?, opt(a, "name"), opt(a, "merge_into"))?; Ok(json!(true)) }

// pin or unpin a project in the sidebar
pub fn project_pin(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let key = s(a, "key")?;
    let aliases = ctx.registry()?.projects;
    hrm_core::ctx::change_settings(&ctx.data, |s| {
        s.pinned_projects.retain(|k| hrm_core::projects::merged(&aliases, k) != key);
        if a["on"] == true { s.pinned_projects.push(key); }
        Ok(())
    })?;
    let fresh = Ctx::open_at(&ctx.data, &ctx.home)?;
    *state.ctx.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(fresh);
    *state.settings_mtime.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(json!(true))
}
