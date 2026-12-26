//! Switch at a limit: a session `hrm run` started that stops at its account's limit is resumed under the next
//! account of the same tool that has room. The reading, the choice and the resume were there ("Use next" in
//! `recommend`, `transcripts::resume_as`); this is the trigger. `hrm run` watches the log of its own session while
//! the tool runs, so a session started elsewhere is never touched. Opt-in (`Settings::switch_at_limit`), the same
//! tool only, never to an account that pays per use, and every switch is said: in the terminal, in the app, in the
//! events, and on the session ("continued from account …").
//!
//! How a limit is told, per tool (neither exits at a limit, so the exit code says nothing):
//! - Claude Code writes the refusal into the session's log as its last message: a synthetic assistant entry with
//!   `isApiErrorMessage`, `error: "rate_limit"` and Anthropic's `quotaLimits` (`status: "rejected"`, `resetsAt`).
//!   The hooks Harness Manager starts it with say that a turn ended, never why, so the run's state cannot say it.
//! - Codex writes the account's `rate_limits` into the session's rollout after each answer (the reading its limits
//!   come from): the newest one of this run, with a window used up that has not reset yet.
//! - Grok ends the turn with `stop_reason: "rate_limit"` for a busy moment and for a plan used up alike: only the words of
//!   its error tell the second. They give no reset; the account's own limits do.
//!
//! No loops: an account at its limit is not chosen again before its reset, an account that took a session over
//! hands none on for `COOLDOWN`, and one `hrm run` switches once.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use rusqlite::OptionalExtension;
use serde_json::{json, Map, Value};

use crate::harness::{self, parse::ts_ms};
use crate::registry::Profile;
use crate::service::ProfileView;
use crate::util::now_ms;
use crate::Ctx;

/// The tools whose limit can be told from the session's own log.
pub const TOOLS: [&str; 3] = ["claude", "codex", "grok"];
/// An account that took a session over hands none on this soon: its reading said it had room, so a limit now means
/// the reading was wrong, and the next one may be too.
pub const COOLDOWN: i64 = 15 * 60_000;
/// How much of a log's end is read: the refusal and the lines the tool adds after it are small.
const TAIL: u64 = 256 * 1024;

/// A limit a session stopped at: when its log said so, and when the account's limit resets, where the tool says.
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    pub at: i64,
    pub resets_at: Option<i64>,
}

/// The limit the end of a session's log (`tail`) says the session stopped at, written since `since` (a copy resumed
/// under another account ends with the first account's refusal, which is not this run's).
pub fn limit_in(tool: &str, tail: &str, since: i64, now: i64) -> Option<Limit> {
    let mut lines = tail.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    match tool {
        "claude" => {
            // the last thing said: a prompt or an answer after the refusal means the session went on
            let v = lines.find(|v| matches!(v["type"].as_str(), Some("assistant" | "user")))?;
            let q = &v["quotaLimits"];
            let refused = v["isApiErrorMessage"] == true && v["error"] == "rate_limit" && (q["status"] == "rejected" || v["apiError"] == "usage_limit_reached");
            let at = ts_ms(v["timestamp"].as_str().unwrap_or(""));
            (refused && at >= since).then(|| Limit { at, resets_at: q["resetsAt"].as_i64().map(|s| s * 1000) })
        }
        "codex" => {
            let v = lines.find(|v| v["payload"]["rate_limits"].is_object())?;
            let at = ts_ms(v["timestamp"].as_str().unwrap_or(""));
            // used up as Use next counts it (`recommend::acct`), in a window that is still open
            let full = harness::codex::parse_rate_limits(&v["payload"]["rate_limits"], at).tiers.into_iter()
                .filter(|t| t.used.round() >= 100.0).filter_map(|t| t.resets_at).filter(|r| *r > now).max();
            full.filter(|_| at >= since).map(|r| Limit { at, resets_at: Some(r) })
        }
        "grok" => {
            let v = lines.find(|v| matches!(v["params"]["update"]["sessionUpdate"].as_str(), Some("turn_completed" | "user_message_chunk" | "agent_message_chunk" | "tool_call")))?;
            let u = &v["params"]["update"];
            let said = u["error"].to_string().to_lowercase();
            let used_up = ["spending-limit", "spending limit", "free-usage-exhausted", "out of credits", "usage balance exhausted", "usage limit reached"].iter().any(|w| said.contains(w));
            let at = v["params"]["_meta"]["agentTimestampMs"].as_i64().or(v["timestamp"].as_i64().map(|s| s * 1000)).unwrap_or(0);
            (u["sessionUpdate"] == "turn_completed" && u["stop_reason"] == "rate_limit" && used_up && at >= since).then_some(Limit { at, resets_at: None })
        }
        _ => None,
    }
}

/// What a limit led to, for `hrm run` to say.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The account the session continues under; None: it stays where it is.
    pub to: Option<String>,
    pub text: String,
}

/// What `choose` answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Next { to: String, why: String },
    NoRoom,
    /// The account took a session over this many minutes ago.
    TooSoon(i64),
}

fn limit_key(profile: &str) -> String { format!("switch:limit:{profile}") }
fn took_key(profile: &str) -> String { format!("switch:took:{profile}") }
fn note_prefix(profile: &str) -> String { format!("switch:note:{profile}/") }
fn kv_ms(ctx: &Ctx, k: &str) -> Option<i64> { ctx.db.kv_get(k).ok().flatten().and_then(|v| v.parse().ok()) }

/// The account a session of `from` goes to at limit `l`: Use next's choice (`recommend::recommended_for`) among the
/// other accounts of the tool whose limits were read and have room. An account that pays per use is never chosen
/// (Use next falls back to one), nor one this rule saw at its limit before its reset. `from` is kept as at its
/// limit until its reset, or for the cooldown when the tool does not say when.
pub fn choose(ctx: &Ctx, views: &[ProfileView], from: &Profile, l: &Limit, now: i64) -> Result<Choice> {
    ctx.db.kv_set(&limit_key(&from.name), &l.resets_at.filter(|r| *r > now).unwrap_or(now + COOLDOWN).to_string())?;
    if let Some(took) = kv_ms(ctx, &took_key(&from.name)).filter(|t| (0..COOLDOWN).contains(&(now - t))) { return Ok(Choice::TooSoon((now - took) / 60_000)); }
    let forecast = Map::new();
    let accts: Vec<crate::recommend::Acct> = views.iter().filter(|v| v.harness == from.harness && v.name != from.name && kv_ms(ctx, &limit_key(&v.name)).is_none_or(|until| until <= now))
        .map(|v| crate::recommend::acct(v, &forecast, now)).filter(|a| !a.no_plan).collect();
    Ok(match crate::recommend::recommended_for(&accts, &from.harness, crate::recommend::five_hour_first(ctx)) {
        Some((a, why)) => Choice::Next { to: a.p.name.clone(), why },
        None => Choice::NoRoom,
    })
}

/// A session of `profile` stopped at limit `l`: the choice, the resume as that account in a new terminal
/// (`transcripts::resume_as`, which keeps "continued from account …" on the session), and the record of it: an
/// event, a log line, and the line the new terminal starts with (`note_for`). Never fails: what went wrong is the text.
pub fn at_limit(ctx: &Ctx, profile: &str, id: &str, l: &Limit) -> Outcome {
    let now = now_ms();
    let name = |reg: &crate::Registry, p: &str| reg.get(p).ok().and_then(|p| p.label.clone()).unwrap_or_else(|| p.to_string());
    let run = || -> Result<Outcome> {
        let reg = ctx.registry()?;
        let from = reg.get(profile)?;
        let (who, tool) = (name(&reg, profile), harness::of(from).label());
        let limit = format!("{who} reached its limit{}", l.resets_at.filter(|r| *r > now).map(|r| format!(" (resets {})", crate::recommend::day_of(r, now))).unwrap_or_default());
        // the choice is made on what the accounts have now: Codex's limits are the reading its usage import kept, so
        // what the logs gained is read first; Claude's are asked for where the owner turned live limits on
        if from.harness == "codex" { for p in reg.profiles.iter().filter(|p| p.harness == "codex") { let _ = harness::of(p).import_usage(ctx, p); } }
        crate::service::refresh_quotas(ctx, false);
        // Grok says no reset: the end of the week or month its account is in
        let l = &if from.harness == "grok" { Limit { resets_at: l.resets_at.or_else(|| harness::of(from).quota(ctx, from)?.tiers.iter().filter_map(|t| t.resets_at).max()), ..l.clone() } } else { l.clone() };
        Ok(match choose(ctx, &crate::service::list_views(ctx)?, from, l, now)? {
            Choice::TooSoon(min) => Outcome { to: None, text: format!("{limit}, {min} min after it took a session over. Harness Manager does not switch again within {} minutes, so session {id} stays with {who}.", COOLDOWN / 60_000) },
            Choice::NoRoom => Outcome { to: None, text: format!("{limit}. No other {tool} account has room, so session {id} stays with {who}.") },
            Choice::Next { to, why } => {
                // the session may be minutes old and not in the index yet
                if let Err(e) = crate::index::refresh_profiles(ctx, &reg, &[profile.to_string()], false, None) { crate::log::info(&format!("switch: index of {profile}: {e:#}")); }
                let next = name(&reg, &to);
                match crate::transcripts::resume_as(ctx, profile, id, &to, None, None) {
                    Ok(_) => {
                        ctx.db.kv_set(&took_key(&to), &now.to_string())?;
                        ctx.db.kv_set(&format!("{}{id}", note_prefix(&to)), &json!({"at": now, "text": format!("Continued from {who}, which reached its limit. This session now runs as {next}.")}).to_string())?;
                        Outcome { to: Some(to), text: format!("{limit}. Session {id} continues as {next} in a new terminal. {why}.") }
                    }
                    Err(e) => Outcome { to: None, text: format!("{limit}. The switch of session {id} to {next} failed: {e:#}") },
                }
            }
        })
    };
    let o = run().unwrap_or_else(|e| Outcome { to: None, text: format!("{profile} reached its limit, and the switch could not be worked out: {e:#}") });
    let _ = ctx.db.event(if o.to.is_some() { "ok" } else { "warn" }, "switch", &o.text);
    crate::log::info(&format!("switch: {}", o.text));
    o
}

/// The switches and refusals since `since`, oldest first, as `(ts, level, text)`: the app shows each as a message.
pub fn notices(ctx: &Ctx, since: i64) -> Result<Vec<(i64, String, String)>> {
    ctx.db.read(|c| {
        let mut st = c.prepare("select ts, level, text from events where kind = 'switch' and ts > ? order by ts")?;
        let v = st.query_map([since], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })
}

/// `hrm run`, before the tool starts: the line for a session that was just switched to this account, when the
/// arguments resume that very session. Said once; a note nobody took in five minutes is dropped.
pub fn note_for(ctx: &Ctx, profile: &str, args: &[String]) -> Option<String> {
    if !args.iter().any(|a| a.contains("resume")) { return None; }
    let prefix = note_prefix(profile);
    let rows: Vec<(String, String)> = ctx.db.read(|c| {
        let mut st = c.prepare("select k, v from kv where substr(k, 1, length(?1)) = ?1")?;
        let v = st.query_map([&prefix], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }).ok()?;
    let mut said = None;
    for (k, v) in rows {
        let v: Value = serde_json::from_str(&v).unwrap_or_default();
        let fresh = (0..5 * 60_000).contains(&(now_ms() - v["at"].as_i64().unwrap_or(0)));
        let mine = fresh && said.is_none() && args.iter().any(|a| a.contains(&k[prefix.len()..]));
        if mine { said = v["text"].as_str().map(String::from); }
        if mine || !fresh { let _ = ctx.db.with(|c| Ok(c.execute("delete from kv where k = ?", [&k])?)); }
    }
    said
}

/// A run that has no terminal session to continue (`claude -p`, `codex exec`): its caller gets the exit code and
/// decides, and a terminal opened for it would wait for nobody.
fn headless(args: &[String]) -> bool { args.iter().any(|a| matches!(a.as_str(), "-p" | "--print" | "--single" | "exec" | "e")) }

/// The session a run was asked to resume by its id (`--resume <id>`, `resume <id>`): the log to watch before any
/// hook names it. Empty for a path, `--last` or a fork, which gets an id of its own.
fn asked(args: &[String]) -> String {
    if args.iter().any(|a| a == "--fork-session") { return String::new(); }
    args.windows(2).find(|w| matches!(w[0].as_str(), "resume" | "--resume" | "-r")).map(|w| w[1].clone()).filter(|id| crate::util::safe_name(id)).unwrap_or_default()
}

/// The log of a run's session and the session's id: by `id` when it is known, else the newest log of the account
/// written since the run started (`since`) in the run's folder (Claude Code names a folder's logs after it, a Codex
/// rollout says its folder in its first line).
fn session_log(ctx: &Ctx, p: &Profile, id: &str, cwd: &Path, since: i64) -> Option<(PathBuf, String)> {
    let h = harness::of(p);
    let newest = |files: Vec<(PathBuf, i64, u64)>| files.into_iter().max_by_key(|f| f.1).map(|f| f.0);
    // Windows paths differ in case and in a trailing separator only
    let norm = |p: &str| { let p = p.trim_end_matches(['\\', '/']); if cfg!(windows) { p.to_lowercase() } else { p.to_string() } };
    if p.harness == "claude" {
        let projects = h.home(ctx, p).join("projects");
        if !id.is_empty() {
            return std::fs::read_dir(&projects).ok()?.flatten().map(|d| d.path().join(format!("{id}.jsonl"))).find(|f| f.is_file()).map(|f| (f, id.to_string()));
        }
        // the folder's own files only: a sub-agent's log lies deeper, under its session's id
        let mut files = vec![];
        for e in std::fs::read_dir(projects.join(harness::claude::project_dir_name(cwd))).ok()?.flatten() {
            let (f, at) = (e.path(), e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0));
            if at >= since && f.extension().is_some_and(|x| x == "jsonl") { files.push((f, at, 0)); }
        }
        let f = newest(files)?;
        let id = f.file_stem()?.to_str()?.to_string();
        return Some((f, id));
    }
    if p.harness == "grok" {
        let mut files = vec![];
        for d in h.session_dirs(ctx, p) { crate::util::walk_files_sig(&d, &|f: &Path| f.file_name().is_some_and(|n| n == "updates.jsonl"), &mut files); }
        let id_of = |f: &Path| f.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned());
        if !id.is_empty() { files.retain(|(f, _, _)| id_of(f).as_deref() == Some(id)); }
        else {
            let here = norm(&cwd.to_string_lossy());
            files.retain(|(f, at, _)| *at >= since && crate::util::read_json(&f.with_file_name("summary.json")).is_some_and(|s| norm(s["info"]["cwd"].as_str().unwrap_or("")) == here && !s["session_kind"].as_str().is_some_and(|k| k.starts_with("subagent"))));
        }
        let f = newest(files)?;
        let id = id_of(&f)?;
        return Some((f, id));
    }
    let mut files = vec![];
    for d in h.session_dirs(ctx, p) { crate::util::walk_files_sig(&d, &|f: &Path| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rollout-") && n.ends_with(".jsonl")), &mut files); }
    let meta = |f: &Path| -> Option<Value> {
        use std::io::BufRead;
        let mut line = String::new();
        std::io::BufReader::new(std::fs::File::open(f).ok()?).read_line(&mut line).ok()?;
        serde_json::from_str::<Value>(&line).ok().map(|v| v["payload"].clone())
    };
    if !id.is_empty() {
        files.retain(|(f, _, _)| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.contains(id)));
        return newest(files).map(|f| (f, id.to_string()));
    }
    let here = norm(&cwd.to_string_lossy());
    files.retain(|(f, at, _)| *at >= since && meta(f).is_some_and(|m| norm(m["cwd"].as_str().unwrap_or("")) == here));
    let f = newest(files)?;
    let id = meta(&f)?["id"].as_str().filter(|i| !i.is_empty())?.to_string();
    Some((f, id))
}

/// Whether the last thing said in a Claude Code session is that the person interrupted it (Esc or Ctrl+C in its
/// terminal), after `since`, the last event its hooks gave: no hook reports an interrupt, so the run still reads as
/// working while it is at its prompt.
pub(crate) fn interrupted(ctx: &Ctx, profile: &str, session: &str, since: i64) -> bool {
    let Some(p) = ctx.registry().ok().and_then(|r| r.profile(profile).cloned()).filter(|p| p.harness == "claude" && !session.is_empty()) else { return false };
    let Some((log, _)) = session_log(ctx, &p, session, Path::new(""), 0) else { return false };
    let text = tail(&log);
    let last = text.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| matches!(v["type"].as_str(), Some("user" | "assistant")) && v["isSidechain"] != true);
    last.is_some_and(|v| {
        let c = &v["message"]["content"];
        let said = c.as_str().or_else(|| c.as_array().and_then(|a| a.iter().find_map(|b| b["text"].as_str()))).unwrap_or("");
        // (the hook of what was interrupted may end a moment after it)
        v["type"] == "user" && said.starts_with("[Request interrupted by user") && harness::parse::ts_ms(v["timestamp"].as_str().unwrap_or("")) + 2000 >= since
    })
}

/// The end of a log, as text.
fn tail(f: &Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(f) else { return String::new() };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut bytes = vec![];
    if file.seek(SeekFrom::Start(len.saturating_sub(TAIL))).is_err() || file.read_to_end(&mut bytes).is_err() { return String::new(); }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// What the watcher said, for `hrm run` to print once the tool has left the terminal.
pub type Said = Arc<Mutex<Vec<String>>>;

/// `hrm run`, as the tool starts: watch this run's session for a limit, on a thread with a context of its own, and
/// switch it once. None: the setting is off, the tool is not one of `TOOLS`, or the run is `headless`.
pub fn watch(ctx: &Ctx, run: &str, p: &Profile, args: &[String]) -> Option<Said> {
    if !ctx.settings.switch_at_limit || !TOOLS.contains(&p.harness.as_str()) || headless(args) { return None; }
    let cwd = std::env::current_dir().ok()?;
    let said = Said::default();
    let (data, home, run, p, asked, out, since) = (ctx.data.clone(), ctx.home.clone(), run.to_string(), p.clone(), asked(args), said.clone(), now_ms());
    // HRM_SWITCH_POLL_MS: the tests look more often than every five seconds
    let every = crate::testenv::var("HRM_SWITCH_POLL_MS").and_then(|v| v.parse().ok()).unwrap_or(5000i64);
    std::thread::spawn(move || {
        let Ok(ctx) = Ctx::open_at(&data, &home) else { return };
        let (mut handled, mut seen) = (0i64, (0i64, 0u64));
        // the log last found, for the session asked: (asked, log, id), and how many looks there were
        let (mut found, mut looks) = (None::<(String, PathBuf, String)>, 0u32);
        loop {
            std::thread::sleep(Duration::from_millis(every as u64));
            let mut done = false;
            crate::log::round("switch at a limit", || {
                // the run's row is gone with the run; a busy database is looked at again next time
                let Ok(row) = ctx.db.read(|c| Ok(c.query_row("select session_id from run_state where run = ?", [&run], |r| r.get::<_, String>(0)).optional()?)) else { return };
                let Some(known) = row else { done = true; return };
                let want = if known.is_empty() { asked.clone() } else { known };
                looks += 1;
                // a log stays where it is while its run lives: walked for again (thousands of Codex rollouts) only when it is
                // gone or another session is asked, and, when only its folder named it, every twelfth look for a newer one
                let kept = found.as_ref().filter(|(w, f, _)| *w == want && f.is_file() && (!want.is_empty() || looks % 12 != 0)).map(|(_, f, i)| (f.clone(), i.clone()));
                let Some((log, id)) = kept.or_else(|| session_log(&ctx, &p, &want, &cwd, since)) else { return };
                found = Some((want, log.clone(), id.clone()));
                let Ok(m) = std::fs::metadata(&log) else { return };
                let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
                // quiet for two looks: a turn that goes on (a retry, another model) writes again, and is left alone
                if (at, m.len()) == seen || now_ms() - at < 2 * every { return; }
                seen = (at, m.len());
                let Some(l) = limit_in(&p.harness, &tail(&log), since, now_ms()).filter(|l| l.at > handled) else { return };
                handled = l.at;
                // the setting as it is now: turned off since this session started, nothing is switched
                let Ok(fresh) = Ctx::open_at(&data, &home) else { return };
                if !fresh.settings.switch_at_limit { return; }
                let o = at_limit(&fresh, &p.name, &id, &l);
                out.lock().unwrap_or_else(|e| e.into_inner()).push(o.text);
                done = o.to.is_some();
            });
            if done { return; }
        }
    });
    Some(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Identity, Quota, QuotaTier};
    use crate::registry::Kind;

    const NOW: i64 = 1_800_000_000_000;
    const H: i64 = 3_600_000;

    fn iso(ms: i64) -> String { chrono::DateTime::from_timestamp_millis(ms).unwrap().to_rfc3339_opts(chrono::SecondsFormat::Millis, true) }

    /// The refusal as Claude Code 2.1.3xx writes it (the fields of a real entry, its text shortened).
    fn refusal(at: i64) -> Value {
        json!({"type": "assistant", "sessionId": "s1", "timestamp": iso(at), "isApiErrorMessage": true, "error": "rate_limit", "apiError": "usage_limit_reached", "apiErrorStatus": 429,
            "quotaLimits": {"status": "rejected", "resetsAt": (NOW + 2 * H) / 1000, "rateLimitType": "five_hour"},
            "message": {"model": "<synthetic>", "role": "assistant", "content": [{"type": "text", "text": "You've hit your limit"}]}})
    }

    fn lines(v: &[Value]) -> String { v.iter().map(|l| l.to_string() + "\n").collect() }

    #[test]
    fn claude_code_stopped_at_a_limit_when_its_refusal_is_the_last_thing_said_in_this_run() {
        let prompt = json!({"type": "user", "timestamp": iso(NOW - 5000), "message": {"role": "user", "content": "go on"}});
        let log = lines(&[prompt.clone(), refusal(NOW - 1000), json!({"type": "system", "subtype": "turn_duration"})]);
        assert_eq!(limit_in("claude", &log, NOW - H, NOW), Some(Limit { at: NOW - 1000, resets_at: Some(NOW + 2 * H) }));
        // a copy resumed under another account ends with the first account's refusal: older than this run
        assert_eq!(limit_in("claude", &log, NOW, NOW), None);
        // the session went on after it (the reset passed, another model answered)
        assert_eq!(limit_in("claude", &lines(&[refusal(NOW - 1000), prompt]), NOW - H, NOW), None);
        // other failed turns are not a limit: a dropped connection, a login to renew, a request limit of the API
        for (error, extra) in [("server_error", json!({})), ("authentication_failed", json!({})), ("rate_limit", json!({"apiErrorStatus": 429}))] {
            let mut v = json!({"type": "assistant", "timestamp": iso(NOW - 1000), "isApiErrorMessage": true, "error": error, "message": {"model": "<synthetic>", "content": []}});
            v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            assert_eq!(limit_in("claude", &lines(&[v]), NOW - H, NOW), None, "{error}");
        }
        // the end of a log cut inside a line, and a tool no log tells a limit for
        assert_eq!(limit_in("claude", &format!("\"cut\": 1}}\n{}", refusal(NOW - 1000)), NOW - H, NOW).map(|l| l.at), Some(NOW - 1000));
        assert_eq!(limit_in("pi", &log, NOW - H, NOW), None);
    }

    #[test]
    fn codex_stopped_at_a_limit_when_its_newest_reading_has_a_window_used_up_that_has_not_reset() {
        let reading = |at: i64, used: f64, resets: i64| json!({"type": "event_msg", "timestamp": iso(at), "payload": {"type": "token_count",
            "rate_limits": {"primary": {"used_percent": used, "window_minutes": 300, "resets_at": resets / 1000}, "secondary": {"used_percent": 40.0, "window_minutes": 10080, "resets_at": (NOW + 90 * H) / 1000}}}});
        let said = json!({"type": "event_msg", "timestamp": iso(NOW - 500), "payload": {"type": "agent_message", "message": "done"}});
        assert_eq!(limit_in("codex", &lines(&[reading(NOW - 9000, 80.0, NOW + H), reading(NOW - 1000, 100.0, NOW + H), said]), NOW - H, NOW), Some(Limit { at: NOW - 1000, resets_at: Some(NOW + H) }));
        assert_eq!(limit_in("codex", &lines(&[reading(NOW - 1000, 99.6, NOW + H)]), NOW - H, NOW).map(|l| l.at), Some(NOW - 1000), "used up as the meters round it");
        assert_eq!(limit_in("codex", &lines(&[reading(NOW - 9000, 100.0, NOW + H), reading(NOW - 1000, 3.0, NOW + 5 * H)]), NOW - H, NOW), None, "the newest reading holds");
        assert_eq!(limit_in("codex", &lines(&[reading(NOW - 1000, 100.0, NOW - 1)]), NOW - H, NOW), None, "the window has reset");
        assert_eq!(limit_in("codex", &lines(&[reading(NOW - 1000, 100.0, NOW + H)]), NOW, NOW), None, "a reading from before this run");
    }

    fn view(name: &str, tool: &str, kind: Kind, week_used: Option<f64>) -> ProfileView {
        let tiers = week_used.map(|u| vec![QuotaTier { id: "week".into(), label: "Week".into(), used: u, resets_at: Some(NOW + 50 * H) }]).unwrap_or_default();
        ProfileView { name: name.into(), label: name.to_uppercase(), harness: tool.into(), harness_label: tool.into(), kind, main: false, expected_email: None,
            identity: Identity { logged_in: true, ..Default::default() }, email_mismatch: false, quota: Some(Quota { tiers, ..Default::default() }).filter(|q| !q.tiers.is_empty()),
            running: vec![], tokens_7d: 0, days_7d: vec![], sessions_7d: 0, last_used: None, home: String::new(), caps: crate::harness::all()[0].caps(), base_url: None,
            model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }
    }

    fn profile(name: &str, tool: &str) -> Profile {
        Profile { name: name.into(), label: None, harness: tool.into(), kind: Kind::Subscription, email: None, main: false, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }
    }

    #[test]
    fn the_next_account_is_use_nexts_among_the_tools_other_accounts_with_room_and_never_one_that_pays_per_use() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let l = Limit { at: NOW, resets_at: Some(NOW + 2 * H) };
        let next = |views: &[ProfileView], from: &str| choose(&ctx, views, &profile(from, "claude"), &l, NOW).unwrap();
        let views = [view("a", "claude", Kind::Subscription, Some(10.0)), view("b", "claude", Kind::Subscription, Some(60.0)), view("c", "claude", Kind::Subscription, Some(30.0)),
            view("x", "codex", Kind::Subscription, Some(0.0)), view("key", "claude", Kind::ApiKey, None), view("unread", "claude", Kind::Subscription, None)];
        // a's own reading still shows room (it is older than the refusal): a is never its own next
        assert_eq!(next(&views, "a"), Choice::Next { to: "c".into(), why: "Most room: 70% of its week left".into() });
        // c reaches its limit next: a is at its limit until its reset, so b; then nobody, whatever a's old reading says
        assert_eq!(next(&views, "c"), Choice::Next { to: "b".into(), why: "Most room: 40% of its week left".into() });
        assert_eq!(next(&views, "b"), Choice::NoRoom, "not the other tool's account, not the API key, not the one never read");
        // once a's limit has reset it is chosen again
        assert_eq!(choose(&ctx, &views, &profile("b", "claude"), &l, NOW + 3 * H).unwrap(), Choice::Next { to: "a".into(), why: "Most room: 90% of its week left".into() });
        // a used-up account, and one whose login must be renewed, have no room
        let mut out = view("out", "claude", Kind::Subscription, Some(5.0));
        out.identity.needs_login = true;
        assert_eq!(next(&[view("full", "claude", Kind::Subscription, Some(100.0)), out], "z"), Choice::NoRoom);
    }

    #[test]
    fn an_account_that_just_took_a_session_over_hands_none_on_and_a_limit_without_a_reset_holds_for_the_cooldown() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let views = [view("a", "claude", Kind::Subscription, Some(10.0)), view("b", "claude", Kind::Subscription, Some(20.0))];
        let l = Limit { at: NOW, resets_at: None };
        ctx.db.kv_set(&took_key("b"), &(NOW - 4 * 60_000).to_string()).unwrap();
        assert_eq!(choose(&ctx, &views, &profile("b", "claude"), &l, NOW).unwrap(), Choice::TooSoon(4));
        // a's limit said no reset: a is left out for the cooldown, then counted by its reading again
        assert_eq!(choose(&ctx, &views, &profile("a", "claude"), &l, NOW).unwrap(), Choice::NoRoom, "b is at its limit");
        assert_eq!(choose(&ctx, &views, &profile("b", "claude"), &l, NOW + COOLDOWN).unwrap(), Choice::Next { to: "a".into(), why: "Most room: 90% of its week left".into() });
    }

    /// As Grok 1.0.116 wrote it on 26 Dec 2026: the same stop reason for a busy moment and for credits used up.
    #[test]
    fn a_grok_turn_that_ended_on_used_up_credits_is_a_limit_and_a_busy_moment_is_not() {
        let turn = |reason: &str, error: &str| json!({"timestamp": NOW / 1000, "params": {"update": {"sessionUpdate": "turn_completed", "stop_reason": reason, "error": {"code": -32003, "message": "Rate limited", "data": error}}, "_meta": {"agentTimestampMs": NOW}}}).to_string();
        let hook = json!({"params": {"update": {"sessionUpdate": "hook_execution"}}}).to_string();
        let out = turn("rate_limit", "API error (status 429 Too Many Requests): personal-team-blocked:spending-limit: You ran out of credits");
        let of = |lines: &[&str], since: i64| limit_in("grok", &lines.join("\n"), since, NOW);
        assert_eq!(of(&[&out, &hook], 0), Some(Limit { at: NOW, resets_at: None }));
        assert!(of(&[&turn("rate_limit", "status 429: subscription:free-usage-exhausted")], 0).is_some());
        assert_eq!(of(&[&turn("rate_limit", "API error (status 429 Too Many Requests): slow down")], 0), None);
        assert_eq!(of(&[&turn("end_turn", "")], 0), None);
        assert_eq!(of(&[&out], NOW + 1), None, "before this run");
        let again = json!({"params": {"update": {"sessionUpdate": "user_message_chunk"}}}).to_string();
        assert_eq!(of(&[&out, &again], 0), None, "the user went on");
    }

    #[test]
    fn only_a_terminal_session_is_watched_and_a_resume_by_id_names_its_log() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(headless(&a(&["-p", "hi"])) && headless(&a(&["--model", "x", "--print"])) && headless(&a(&["exec", "hi"])));
        assert!(!headless(&a(&[])) && !headless(&a(&["--resume", "s1"])) && !headless(&a(&["resume", "c1"])));
        assert_eq!(asked(&a(&["--dangerously-skip-permissions", "--resume", "s1"])), "s1");
        assert_eq!(asked(&a(&["-C", "D:/w", "resume", "c1"])), "c1");
        assert_eq!(asked(&a(&["--resume", "C:/h/projects/x/s1.jsonl", "--fork-session"])), "", "a fork gets an id of its own");
        assert_eq!(asked(&a(&["resume", "--last"])), "");
        // off: nothing is watched, whatever the tool
        let t = tempfile::tempdir().unwrap();
        let mut ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        assert!(watch(&ctx, "1:1", &profile("a", "claude"), &[]).is_none());
        ctx.settings.switch_at_limit = true;
        assert!(watch(&ctx, "1:1", &profile("a", "pi"), &[]).is_none() && watch(&ctx, "1:1", &profile("a", "claude"), &a(&["-p", "hi"])).is_none());
    }

    #[test]
    fn the_log_of_a_runs_session_is_found_by_its_id_or_as_the_newest_one_written_in_the_runs_folder() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let (cwd, other) = (t.path().join("app"), t.path().join("other"));
        let write = |f: &Path, text: &str| { std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, text).unwrap(); };
        // Claude Code: <home>/projects/<the folder, encoded>/<id>.jsonl
        let c = profile("work", "claude");
        let projects = harness::of(&c).home(&ctx, &c).join("projects");
        let (mine, far) = (projects.join(harness::claude::project_dir_name(&cwd)).join("s1.jsonl"), projects.join(harness::claude::project_dir_name(&other)).join("s2.jsonl"));
        write(&mine, "{}\n");
        write(&far, "{}\n");
        write(&mine.with_extension("").join("subagents").join("agent-1.jsonl"), "{}\n");
        assert_eq!(session_log(&ctx, &c, "s2", &cwd, 0), Some((far, "s2".into())), "by the id its hooks reported, wherever it runs");
        assert_eq!(session_log(&ctx, &c, "", &cwd, 0), Some((mine, "s1".into())), "else the newest of the folder");
        assert_eq!(session_log(&ctx, &c, "", &cwd, now_ms() + H), None, "written before this run");
        // Grok: a folder per session, whose summary says where it ran; a sub-agent's is not the run's
        let g = profile("g", "grok");
        let sessions = harness::of(&g).home(&ctx, &g).join("sessions").join("x");
        for (id, dir, kind) in [("g1", &cwd, "interactive"), ("g2", &other, "interactive"), ("g3", &cwd, "subagent_fork")] {
            write(&sessions.join(id).join("summary.json"), &json!({"info": {"id": id, "cwd": dir}, "session_kind": kind}).to_string());
            write(&sessions.join(id).join("updates.jsonl"), "{}\n");
        }
        let log = |id: &str| Some((sessions.join(id).join("updates.jsonl"), id.to_string()));
        assert_eq!((session_log(&ctx, &g, "g2", &cwd, 0), session_log(&ctx, &g, "", &cwd, 0)), (log("g2"), log("g1")));
        // Codex: a rollout says its id and folder in its first line
        let x = profile("cx", "codex");
        let day = harness::of(&x).home(&ctx, &x).join("sessions").join("2026").join("12").join("17");
        let meta = |id: &str, cwd: &Path| json!({"type": "session_meta", "payload": {"id": id, "cwd": cwd}}).to_string() + "\n";
        let (here, there) = (day.join("rollout-2026-12-17T10-00-00-c1.jsonl"), day.join("rollout-2026-12-17T11-00-00-c2.jsonl"));
        write(&here, &meta("c1", &cwd));
        write(&there, &meta("c2", &other));
        assert_eq!(session_log(&ctx, &x, "", &cwd, 0), Some((here, "c1".into())));
        assert_eq!(session_log(&ctx, &x, "c2", &cwd, now_ms() + H), Some((there, "c2".into())), "a resumed rollout is found by its id, however old");
    }

    #[test]
    fn the_new_terminal_says_once_where_its_session_came_from() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        ctx.db.kv_set(&format!("{}s1", note_prefix("spare")), &json!({"at": now_ms(), "text": "Continued from Work."}).to_string()).unwrap();
        ctx.db.kv_set(&format!("{}old", note_prefix("spare")), &json!({"at": now_ms() - H, "text": "stale"}).to_string()).unwrap();
        assert_eq!(note_for(&ctx, "spare", &a(&["--model", "x"])), None, "not a resume");
        assert_eq!(note_for(&ctx, "other", &a(&["--resume", "s1"])), None, "another account");
        assert_eq!(note_for(&ctx, "spare", &a(&["--resume", "s9"])), None, "another session");
        assert_eq!(note_for(&ctx, "spare", &a(&["--resume", "C:/h/projects/x/s1.jsonl", "--fork-session"])).as_deref(), Some("Continued from Work."));
        assert_eq!(note_for(&ctx, "spare", &a(&["--resume", "s1"])), None, "said once");
        assert_eq!(ctx.db.kv_get(&format!("{}old", note_prefix("spare"))).unwrap(), None, "a note nobody took is dropped");
    }

    #[test]
    fn what_happened_at_a_limit_is_kept_as_an_event_the_app_reads() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let mut reg = ctx.registry().unwrap();
        reg.add_profile(Profile { label: Some("Work".into()), ..profile("work", "claude") }).unwrap();
        ctx.save_registry(&reg).unwrap();
        let before = now_ms() - 1;
        // no other account: the session stays, and that is said and kept
        let o = at_limit(&ctx, "work", "s1", &Limit { at: now_ms(), resets_at: None });
        assert_eq!((o.to.as_deref(), o.text.as_str()), (None, "Work reached its limit. No other Claude Code account has room, so session s1 stays with Work."));
        let said = notices(&ctx, before).unwrap();
        assert_eq!(said.iter().map(|(_, level, text)| (level.as_str(), text.as_str())).collect::<Vec<_>>(), vec![("warn", o.text.as_str())]);
        assert!(notices(&ctx, said[0].0).unwrap().is_empty(), "each is read once");
    }
}
