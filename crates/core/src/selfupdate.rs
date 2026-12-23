//! Harness Manager's own update: what the versions since the last one changed (CHANGELOG.md, which the app carries
//! inside it), and whether an automatic install may run now. An install closes the app and replaces the `hrm`
//! beside it, so it waits while anything uses either one. Nothing is ever stopped to make room for it.

use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};

use crate::Ctx;

/// One version of CHANGELOG.md: a `## 1.24.0 - 2026-12-17` line, then groups (`### Changes`, `### Fixes`) of
/// one-line `- ` items. Items before any group line are a group with no title.
#[derive(Debug, PartialEq, Serialize)]
pub struct Release {
    pub version: String,
    pub date: String,
    pub groups: Vec<(String, Vec<String>)>,
}

/// The versions of a changelog, in the file's order (newest first). A `## ` line that is not `X.Y.Z` (the text on
/// top, `## Unreleased`) and everything under it is left out.
pub fn releases(changelog: &str) -> Vec<Release> {
    let is_version = |v: &str| v.split('.').count() == 3 && v.split('.').all(|p| p.parse::<u32>().is_ok());
    let mut out: Vec<Release> = vec![];
    let mut open = false;
    for line in changelog.lines().map(str::trim_end) {
        if let Some(head) = line.strip_prefix("## ") {
            let (version, date) = head.split_once(" - ").unwrap_or((head, ""));
            open = is_version(version.trim());
            if open { out.push(Release { version: version.trim().into(), date: date.trim().into(), groups: vec![] }); }
            continue;
        }
        let Some(r) = out.last_mut().filter(|_| open) else { continue };
        if let Some(title) = line.strip_prefix("### ") { r.groups.push((title.trim().into(), vec![])); }
        else if let Some(item) = line.strip_prefix("- ") {
            if r.groups.is_empty() { r.groups.push((String::new(), vec![])); }
            r.groups.last_mut().unwrap().1.push(item.trim().into());
        }
    }
    out
}

/// What changed after version `from`, up to and including `to`: every version between them, so one that was never
/// installed is listed too.
pub fn since(changelog: &str, from: &str, to: &str) -> Vec<Release> {
    use crate::apps::newer;
    releases(changelog).into_iter().filter(|r| newer(&r.version, from) && !newer(&r.version, to)).collect()
}

/// The version whose changes the reader has seen: set when What's new is closed.
const SEEN: &str = "whatsnew:seen";

/// At every start, before the update check runs: a data folder with no seen version gets one. A copy from before
/// this record existed left the version it ran in its last update check; a new installation has neither, and
/// starts at the version running now, so it is shown nothing.
pub fn remember_version(ctx: &Ctx, current: &str) -> Result<()> {
    if ctx.db.kv_get(SEEN)?.is_some() { return Ok(()); }
    let before = ctx.db.kv_get("self:latest")?.and_then(|v| serde_json::from_str::<Value>(&v).ok()).and_then(|v| v["current"].as_str().map(String::from));
    ctx.db.kv_set(SEEN, before.as_deref().unwrap_or(current))
}

/// What's new for the reader of version `current`: the versions after the one they saw last, or null when there
/// are none (the same version, an older one after a downgrade, or versions the changelog does not have).
pub fn whats_new(ctx: &Ctx, changelog: &str, current: &str) -> Result<Value> {
    let Some(seen) = ctx.db.kv_get(SEEN)? else { return Ok(Value::Null) };
    let list = since(changelog, &seen, current);
    Ok(if list.is_empty() { Value::Null } else { json!({"from": seen, "to": current, "releases": list}) })
}

/// What's new was read and closed: it is not shown again for this version.
pub fn whats_new_seen(ctx: &Ctx, current: &str) -> Result<()> { ctx.db.kv_set(SEEN, current) }

/// What an install would cut short, as counted now.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Busy {
    /// Sessions `hrm run` started that are still open. Each one runs from the `hrm` beside the app for as long as
    /// its tool runs (so does its MCP server), its hooks start that file again at every step, and a request it
    /// holds open is answered in this window or from a phone through this app.
    pub sessions: usize,
    /// Other `hrm` processes running from that file (a sign-in in a terminal, a command), the router aside.
    pub commands: usize,
    /// A phone's action that was claimed and has no outcome yet: ended there, its receipt reads "unknown" for good.
    pub phone_actions: usize,
    /// Rounds and changes the app is in the middle of: a refresh or sync round, a backup, a change asked in the window.
    pub working: usize,
    /// The window is in front, so somebody is reading or typing in it.
    pub window_in_use: bool,
    /// Sign-ins and pairings under way in the window: the code the browser gives, or the other device, is on its way.
    pub pairings: usize,
}

/// Whether a pairing, as its status says (`{expires_at, state?, fetched?}`), is under way: its code still shown, or
/// its answer not yet fetched by the other device.
pub fn open(status: &Value) -> bool {
    status["expires_at"].as_i64().is_some_and(|t| t > crate::util::now_ms()) && status["fetched"] != true
        && !matches!(status["state"].as_str(), Some("failed" | "expired" | "cancelled" | "refused"))
}

/// A pending phone action older than this is one whose process ended on the way (`companion::actions`), not one in flight.
const PHONE_ACTION_MS: i64 = 120_000;

/// The part of `Busy` the database knows: the open sessions and the phone actions in flight.
pub fn busy(ctx: &Ctx) -> Result<Busy> {
    // every `hrm run` that is alive, also one whose tool has no hooks to report a state (`hooks::runs` lists those
    // with one); the start time tells it from a later process given the same pid
    let rows: Vec<(u32, i64)> = ctx.db.read(|c| Ok(c.prepare("select pid, started from run_state")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?))?;
    let sessions = rows.iter().filter(|(pid, started)| crate::procs::start_ms(*pid).is_some_and(|s| *started == 0 || s == *started)).count();
    let phone_actions = ctx.db.read(|c| Ok(c.query_row("select count(*) from phone_actions where status = 'pending' and at >= ?", [crate::util::now_ms() - PHONE_ACTION_MS], |r| r.get::<_, i64>(0))?))? as usize;
    Ok(Busy { sessions, phone_actions, ..Default::default() })
}

/// `hrm` processes running from the file beside the app, the router aside: the installer does not stop it (on
/// Windows a running `hrm.exe` is moved aside, see installer-hooks.nsh), and counted it would hold the install off for good.
pub fn hrm_commands(ctx: &Ctx) -> usize {
    let mut routers: Vec<u32> = crate::service::router_notes(ctx).unwrap_or_default().into_iter().map(|(_, pid, _)| pid).collect();
    routers.extend(ctx.db.kv_get("router:pid").ok().flatten().and_then(|p| p.parse::<u32>().ok()));
    crate::procs::by_name(&["hrm"], Some(&crate::launch::hrm_exe())).iter().filter(|(pid, _, _)| !routers.contains(pid)).count()
}

/// Why an automatic install waits, each reason as the window says it after "Waiting:"; empty when nothing is in the way.
pub fn blockers(b: &Busy) -> Vec<String> {
    let mut why = vec![];
    match b.sessions {
        // (their hooks and MCP servers are `hrm` processes too: counted once, as the sessions they belong to)
        0 if b.commands > 0 => why.push("hrm is running in a terminal".to_string()),
        0 => {}
        1 => why.push("1 session started here is still open".into()),
        n => why.push(format!("{n} sessions started here are still open")),
    }
    if b.phone_actions > 0 { why.push("a phone's action is being delivered".into()); }
    if b.working > 0 { why.push("Harness Manager is saving or syncing".into()); }
    if b.window_in_use { why.push("this window is in front".into()); }
    if b.pairings > 0 { why.push("a sign-in or a pairing is under way".into()); }
    why
}

/// A downloaded update installs at the second look in a row that finds nothing in the way: the first one is said in
/// the window ("installs in about a minute"), so the app never closes without that notice shown first.
pub fn install_now(why: &[String], clear_last_time: bool) -> bool { why.is_empty() && clear_last_time }

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "# Changelog\n\nHow this file is kept.\n- not an item\n\n## Unreleased\n- not out yet\n\n## 1.10.0 - 2026-12-17\n### Changes\n- A new page.\n- A new setting.\n### Fixes\n- A crash.\n\n## 1.9.1 - 2026-12-01\r\n- Only a fix.\r\n\n## 1.9.0\n### Changes\n- Older.\n";

    fn ctx() -> (tempfile::TempDir, Ctx) {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        (t, ctx)
    }

    #[test]
    fn the_changelog_is_read_by_version_group_and_item() {
        let all = releases(LOG);
        assert_eq!(all.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(), ["1.10.0", "1.9.1", "1.9.0"], "the text on top and Unreleased are left out");
        assert_eq!(all[0], Release { version: "1.10.0".into(), date: "2026-12-17".into(), groups: vec![("Changes".into(), vec!["A new page.".into(), "A new setting.".into()]), ("Fixes".into(), vec!["A crash.".into()])] });
        assert_eq!(all[1].groups, [(String::new(), vec!["Only a fix.".to_string()])], "items with no group line, and Windows line ends");
        assert_eq!(all[2].date, "");
    }

    #[test]
    fn whats_new_lists_every_version_after_the_one_seen() {
        let v = |from: &str, to: &str| since(LOG, from, to).into_iter().map(|r| r.version).collect::<Vec<_>>();
        assert_eq!(v("1.9.1", "1.10.0"), ["1.10.0"]);
        assert_eq!(v("1.8.4", "1.10.0"), ["1.10.0", "1.9.1", "1.9.0"], "skipped versions are listed too, and 1.10 is after 1.9");
        assert_eq!(v("1.9.0", "1.9.1"), ["1.9.1"], "nothing newer than the version running");
        assert!(v("1.10.0", "1.10.0").is_empty() && v("1.10.0", "1.9.1").is_empty(), "the same version, and a downgrade");
    }

    #[test]
    fn a_new_installation_is_shown_nothing_and_an_updated_one_what_it_missed() {
        let (_t, c) = ctx();
        remember_version(&c, "1.10.0").unwrap();
        assert_eq!(whats_new(&c, LOG, "1.10.0").unwrap(), Value::Null, "a first start has nothing to compare with");
        // the next version starts on the same data folder
        assert_eq!(whats_new(&c, LOG, "1.10.1").unwrap(), Value::Null, "a version the changelog does not have");
        let (_t, c) = ctx();
        // a copy from before the record existed: its last update check names the version that ran it
        c.db.kv_set("self:latest", r#"{"at": 1, "current": "1.9.0", "version": "1.10.0"}"#).unwrap();
        remember_version(&c, "1.10.0").unwrap();
        // the check of the version now running writes its own record; what was seen is already kept
        c.db.kv_set("self:latest", r#"{"at": 2, "current": "1.10.0", "version": null}"#).unwrap();
        remember_version(&c, "1.10.0").unwrap();
        let v = whats_new(&c, LOG, "1.10.0").unwrap();
        assert_eq!((v["from"].as_str(), v["to"].as_str()), (Some("1.9.0"), Some("1.10.0")));
        assert_eq!(v["releases"].as_array().unwrap().iter().map(|r| r["version"].as_str().unwrap()).collect::<Vec<_>>(), ["1.10.0", "1.9.1"]);
        assert_eq!(v["releases"][0]["groups"][1], json!(["Fixes", ["A crash."]]));
        // closed: not shown again, at this start or the next
        whats_new_seen(&c, "1.10.0").unwrap();
        assert_eq!(whats_new(&c, LOG, "1.10.0").unwrap(), Value::Null);
    }

    #[test]
    fn an_install_waits_for_everything_it_would_cut_short() {
        assert!(blockers(&Busy::default()).is_empty());
        let one = |b: Busy| { let w = blockers(&b); assert_eq!(w.len(), 1, "{w:?}"); w[0].clone() };
        assert_eq!(one(Busy { sessions: 1, commands: 3, ..Default::default() }), "1 session started here is still open", "a session's own hrm processes are not a second reason");
        assert_eq!(one(Busy { sessions: 2, ..Default::default() }), "2 sessions started here are still open");
        assert_eq!(one(Busy { commands: 1, ..Default::default() }), "hrm is running in a terminal");
        assert_eq!(one(Busy { phone_actions: 1, ..Default::default() }), "a phone's action is being delivered");
        assert_eq!(one(Busy { working: 2, ..Default::default() }), "Harness Manager is saving or syncing");
        assert_eq!(one(Busy { window_in_use: true, ..Default::default() }), "this window is in front");
        assert_eq!(one(Busy { pairings: 1, ..Default::default() }), "a sign-in or a pairing is under way");
        assert_eq!(blockers(&Busy { sessions: 1, commands: 1, phone_actions: 1, working: 1, window_in_use: true, pairings: 2 }).len(), 5);
        let soon = crate::util::now_ms() + 60_000;
        for (st, open_now) in [(json!({"expires_at": soon}), true), (json!({"expires_at": soon, "state": "confirm"}), true), (json!({"expires_at": soon, "state": "paired", "fetched": false}), true),
            (json!({"expires_at": soon, "state": "paired", "fetched": true}), false), (json!({"expires_at": soon, "state": "expired"}), false), (json!({"expires_at": 1, "state": "waiting"}), false)] {
            assert_eq!(open(&st), open_now, "{st}");
        }
    }

    #[test]
    fn automatic_updates_are_off_until_turned_on() {
        let (_t, c) = ctx();
        assert!(!c.settings.auto_update, "off by default");
        // a settings file written before the setting existed reads as off
        std::fs::write(c.data.join("settings.json"), r#"{"terminal": "console"}"#).unwrap();
        assert!(!Ctx::open_at(&c.data, &c.home).unwrap().settings.auto_update);
        assert!(crate::service::settings_set(&c, "auto_update", json!(true)).unwrap().settings.auto_update);
        assert!(Ctx::open_at(&c.data, &c.home).unwrap().settings.auto_update, "saved");
        assert!(crate::service::settings_set(&c, "auto_update", json!("soon")).is_err(), "on or off only");
    }

    #[test]
    fn an_install_needs_two_clear_looks_in_a_row() {
        let waiting = vec!["this window is in front".to_string()];
        assert!(!install_now(&[], false), "the first clear look is only announced");
        assert!(install_now(&[], true));
        assert!(!install_now(&waiting, true), "something started in the minute between: it waits again");
    }

    #[test]
    fn open_sessions_and_phone_actions_in_flight_are_read_from_the_database() {
        let (_t, c) = ctx();
        assert_eq!(busy(&c).unwrap(), Busy::default());
        let (pid, now) = (std::process::id(), crate::util::now_ms());
        c.db.with(|d| {
            // a session whose `hrm run` is alive (this process), and one whose terminal was closed
            d.execute("insert into run_state(run, pid, started, profile, harness, session_id, state) values(?1, ?2, ?3, 'p', 'opencode', '', '')", rusqlite::params![format!("{pid}:1"), pid, crate::procs::start_ms(pid).unwrap_or(0)])?;
            d.execute("insert into run_state(run, pid, started, profile, harness, session_id, state) values('4294967294:1', 4294967294, 1, 'p', 'claude', 's-2', 'working')", [])?;
            // an action a phone sent a moment ago, one that got its outcome, and one whose process ended on the way
            for (id, status, at) in [("a", "pending", now), ("b", "accepted", now), ("c", "pending", now - 10 * 60_000)] {
                d.execute("insert into phone_actions(action_id, phone_id, generation, kind, target, status, detail, at) values(?1, 'ph', 'g', 'reply', '{}', ?2, '', ?3)", rusqlite::params![id, status, at])?;
            }
            Ok(())
        }).unwrap();
        let b = busy(&c).unwrap();
        assert_eq!((b.sessions, b.phone_actions), (1, 1), "a session whose tool reports no state still counts; a closed one does not");
        assert_eq!(blockers(&b), ["1 session started here is still open", "a phone's action is being delivered"]);
    }
}
