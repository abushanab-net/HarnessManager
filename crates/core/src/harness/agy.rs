//! Google Antigravity CLI (`agy`). It keeps one login in the OS credential store, so profiles cannot run
//! side by side: starting a profile swaps the saved login in, after saving the current one back.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use super::{base_env, Harness, ItemPaths};
use crate::launch::{resolve_program, LaunchSpec};
use crate::model::*;
use crate::registry::{Kind, Profile};
use crate::util::{file_sig, truncate};
use crate::Ctx;

pub struct Agy;

/// Credential Antigravity kept its login in before 1.6.4; that one keeps it in `unified_target`. `HRM_AGY_CRED` lets
/// tests use their own.
pub fn live_target() -> String { crate::testenv::var("HRM_AGY_CRED").unwrap_or_else(|| "gemini:antigravity".into()) }

fn unified_target() -> String { format!("{}-unified", live_target()) }

/// The login in Antigravity's slot, by whichever name it is kept: (user, login).
fn read_live() -> Option<(String, Vec<u8>)> { crate::secrets::read(&unified_target()).or_else(|| crate::secrets::read(&live_target())) }

/// Put a login in the slot by the name its form belongs to, and leave none by the other: it would be another account's.
fn write_live(user: &str, blob: &[u8]) -> Result<()> {
    let unified = serde_json::from_slice::<Value>(blob).is_ok_and(|v| v["unified"] == true);
    let (at, other) = if unified { (unified_target(), live_target()) } else { (live_target(), unified_target()) };
    crate::secrets::write(&at, user, blob)?;
    crate::secrets::delete(&other)
}

fn clear_live() -> Result<()> { crate::secrets::delete(&unified_target())?; crate::secrets::delete(&live_target()) }

fn snapshot_target(profile: &str) -> String { format!("{}:agy:{profile}", crate::secrets::prefix()) }

/// Harness Manager can swap Antigravity's login between accounts: where it knows the credential Antigravity keeps it in.
// shortcut: Windows only. Where Antigravity keeps its login on macOS and Linux is not known, so there one account runs on Antigravity's own login; answer true here once `live_target` names that place
pub fn can_swap() -> bool { cfg!(windows) }

/// Without the swap nothing is saved or put in place: the main account is Antigravity's own login, as it is, and
/// another account (one that came with a shared account list) has no login on this computer.
fn unswapped(p: &Profile) -> Result<()> {
    if p.main { return Ok(()); }
    bail!("'{}' cannot start here: Harness Manager switches Antigravity's login between accounts on Windows only. On this computer Antigravity runs as its main account.", p.name)
}

const ACTIVE_KEY: &str = "agy:active";
/// Stored while a sign-in runs: the slot holds a login nobody owns yet. If the sign-in never finishes
/// (cancelled, app closed), that login must not be filed under the main profile.
const UNOWNED: &str = "-";
/// The process Harness Manager runs to read the limits, and the `hrm` that last put a login in the slot to start
/// Antigravity with it: each "<pid>:<start ms>", which a pid given to another program does not match.
const READING_KEY: &str = "agy:reading";
const STARTER_KEY: &str = "agy:starter";

/// Held by whoever looks at the slot to swap, file or empty the login in it: of two starts at one moment the second
/// would file the first one's login under the wrong account. Never held while Antigravity runs.
fn slot_lock() -> Result<crate::util::NamedLock> {
    // one lock for each slot: a test's own slot is not held up by another's
    let l = crate::util::NamedLock::take(&format!("agy-login-{}", &crate::util::sha256_hex(live_target().as_bytes())[..16]));
    if !l.held() { bail!("another start or sign-in is using Antigravity's login; try again in a moment"); }
    Ok(l)
}

impl Agy {
    fn root(&self, ctx: &Ctx) -> PathBuf { ctx.home.join(".gemini") }

    pub fn active(&self, ctx: &Ctx) -> Option<String> { ctx.db.kv_get(ACTIVE_KEY).ok().flatten().filter(|s| !s.is_empty() && s != UNOWNED) }

    /// With the main account the only one, a login in the slot is its own, whichever way it came there.
    fn unowned(&self, ctx: &Ctx) -> bool {
        ctx.db.kv_get(ACTIVE_KEY).ok().flatten().as_deref() == Some(UNOWNED)
            && !ctx.registry().is_ok_and(|r| r.profiles.iter().filter(|p| p.harness == "agy").all(|p| p.main))
    }

    /// Antigravity has one login slot. Swapping it while Antigravity runs would hand the running console the
    /// other account's login, and its token refreshes would be saved under the wrong account.
    pub fn check_switch(&self, ctx: &Ctx, p: &Profile) -> Result<()> {
        if !can_swap() { return unswapped(p); }
        let owner = self.owner(ctx);
        if owner.as_deref() == Some(p.name.as_str()) || !self.open(ctx) { return Ok(()); }
        bail!("Antigravity is open for '{}'. Close it before starting '{}': both use the same sign-in, so switching while it runs mixes the two accounts.",
            owner.unwrap_or_else(|| "another account".into()), p.name)
    }

    /// Running Antigravity consoles: processes of the agy program Harness Manager launches, without the one it runs
    /// itself to read the limits.
    fn consoles(&self, ctx: &Ctx) -> Vec<(u32, i64, Option<String>)> {
        let reading = self.process(ctx, READING_KEY);
        crate::procs::by_name(&["agy"], resolve_program("agy", "agy").ok().as_deref()).into_iter().filter(|(pid, _, _)| Some(*pid) != reading).collect()
    }

    /// A console is open, or another start has put its login in and its Antigravity is not up yet.
    fn open(&self, ctx: &Ctx) -> bool { !self.consoles(ctx).is_empty() || self.process(ctx, STARTER_KEY).is_some_and(|pid| pid != std::process::id()) }

    /// The process recorded under `key`, while it runs.
    fn process(&self, ctx: &Ctx, key: &str) -> Option<u32> {
        let v = ctx.db.kv_get(key).ok().flatten()?;
        let (pid, start) = v.split_once(':')?;
        let pid = pid.parse().ok()?;
        (crate::procs::alive(pid) && crate::procs::start_ms(pid)?.to_string() == start).then_some(pid)
    }

    fn record(&self, ctx: &Ctx, key: &str, pid: u32) -> Result<()> { ctx.db.kv_set(key, &format!("{pid}:{}", crate::procs::start_ms(pid).unwrap_or(0))) }

    /// This process goes on to run Antigravity with the login in the slot: no other start may swap it from now on,
    /// though no console is open yet. It ends with the process.
    pub fn starting(&self, ctx: &Ctx) -> Result<()> { self.record(ctx, STARTER_KEY, std::process::id()) }

    /// Before the slot changes (its lock held): a limits reading that runs finishes, or is ended after 5 s. It uses
    /// the login in the slot, and may write a renewed one there.
    fn end_reading(&self, ctx: &Ctx) {
        let start = std::time::Instant::now();
        let mut ended = false;
        while let Some(pid) = self.process(ctx, READING_KEY) {
            if start.elapsed() > std::time::Duration::from_secs(7) { return; }
            if !ended && start.elapsed() > std::time::Duration::from_secs(5) { let _ = crate::procs::kill(pid); ended = true; }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// Who the login in the slot belongs to: the active profile, or with nothing recorded yet the main one
    /// (the same rule `identity` uses).
    fn owner(&self, ctx: &Ctx) -> Option<String> {
        if self.unowned(ctx) { return None; }
        self.active(ctx).or_else(|| ctx.registry().ok()?.profiles.into_iter().find(|p| p.harness == "agy" && p.main).map(|p| p.name))
    }

    /// The login in Antigravity's slot is this profile's.
    pub fn owns(&self, ctx: &Ctx, p: &Profile) -> bool { self.owner(ctx).as_deref() == Some(p.name.as_str()) }

    /// A login is in Antigravity's slot: without one, running agy would start a sign-in.
    pub fn signed_in(&self) -> bool { read_live().is_some() }

    /// Save the login currently in Antigravity's slot to the profile that owns it.
    fn save_current(&self, ctx: &Ctx) -> Result<()> {
        if let (Some(owner), Some((user, blob))) = (self.owner(ctx), read_live()) {
            crate::secrets::write(&snapshot_target(&owner), &user, &blob)?;
        }
        Ok(())
    }

    /// A removed profile: its saved login goes, and it no longer owns the slot.
    pub fn forget(&self, ctx: &Ctx, name: &str) -> Result<()> {
        let _slot = if can_swap() { Some(slot_lock()?) } else { None };
        self.end_reading(ctx);
        crate::secrets::delete(&snapshot_target(name))?;
        if self.active(ctx).as_deref() != Some(name) { return Ok(()); }
        // its login is still in the slot: hand the slot back to the main profile, or empty it, so the
        // removed login is never saved under another profile
        let main = ctx.registry()?.profiles.into_iter().find(|p| p.harness == "agy" && p.main && p.name != name).map(|p| p.name);
        match main.as_ref().and_then(|m| crate::secrets::read(&snapshot_target(m))) {
            Some((user, blob)) => {
                write_live(&user, &blob)?;
                ctx.db.kv_set(ACTIVE_KEY, main.as_deref().unwrap_or(""))
            }
            None => {
                clear_live()?;
                ctx.db.kv_set(ACTIVE_KEY, "")
            }
        }
    }

    /// Before a fresh login: park the current login with its owner and empty the slot.
    pub fn prepare_login(&self, ctx: &Ctx) -> Result<()> {
        if !can_swap() { return Ok(()); }
        let _slot = slot_lock()?;
        if self.open(ctx) { bail!("Close Antigravity before signing in: the sign-in replaces the login it is using."); }
        self.end_reading(ctx);
        self.save_current(ctx)?;
        clear_live()?;
        ctx.db.kv_set(ACTIVE_KEY, UNOWNED)
    }

    /// After a login finished: the slot now belongs to `p`.
    pub fn finish_login(&self, ctx: &Ctx, p: &Profile) -> Result<bool> {
        if !can_swap() { return Ok(true); }
        let _slot = slot_lock()?;
        match read_live() {
            Some((user, blob)) => {
                crate::secrets::write(&snapshot_target(&p.name), &user, &blob)?;
                ctx.db.kv_set(ACTIVE_KEY, &p.name)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Limits as Antigravity reports them: `agy -p /usage --output-format json` answers from its own login without
    /// starting a turn, spending quota or leaving a conversation. It reads the login in the slot, so only the account
    /// that owns it is measured; the others keep their last reading.
    pub fn live_quota(&self, ctx: &Ctx, p: &Profile) -> Result<Quota> {
        use std::io::Read;
        // the slot stays as it is until the reading is on record: a start waits for it from there (`end_reading`)
        let slot = if can_swap() { Some(slot_lock()?) } else { None };
        if !self.owns(ctx, p) { bail!("Antigravity reads the limits of the account signed in now; start '{}' to read its limits", p.name); }
        if !self.signed_in() { bail!("Antigravity is not signed in"); }
        let mut c = self.launch(ctx, p, &["-p".into(), "/usage".into(), "--output-format".into(), "json".into()])?.command();
        c.current_dir(ctx.quiet_dir()?).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
        let mut child = c.spawn()?;
        if let Err(e) = self.record(ctx, READING_KEY, child.id()) { let _ = child.kill(); return Err(e); }
        drop(slot);
        let mut out = child.stdout.take().expect("piped");
        let reader = std::thread::spawn(move || { let mut s = String::new(); let _ = out.read_to_string(&mut s); s });
        // a sign-in prompt or a stuck network must not hang the refresh
        let start = std::time::Instant::now();
        while child.try_wait()?.is_none() {
            if start.elapsed() > std::time::Duration::from_secs(30) { let _ = child.kill(); bail!("Antigravity did not report its limits within 30 s"); }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let text = reader.join().unwrap_or_default();
        let v: Value = serde_json::from_str(text.trim()).map_err(|_| anyhow::anyhow!("Antigravity did not report its limits: {}", truncate(text.trim(), 200)))?;
        let q = parse_usage(&v["command"]["data"], crate::util::now_ms());
        if q.tiers.is_empty() { bail!("Antigravity reported no limits"); }
        ctx.db.put_quota(&p.name, &q)?;
        Ok(q)
    }

    fn conversations(&self, ctx: &Ctx) -> Vec<PathBuf> {
        let dir = self.root(ctx).join("antigravity-cli").join("conversations");
        std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "db").unwrap_or(false)).collect()).unwrap_or_default()
    }
}

impl Harness for Agy {
    fn id(&self) -> &'static str { "agy" }
    fn label(&self) -> &'static str { "Antigravity" }
    fn caps(&self) -> Caps {
        Caps { parallel_accounts: false, api_key: false, quota: true, usage: false, sessions: true, mcp: true, skills: true, prompts: true, routable: false }
    }
    fn binary(&self) -> &'static str { "agy" }
    fn default_home(&self, ctx: &Ctx) -> PathBuf { self.root(ctx) }
    fn dir_prefix(&self) -> &'static str { "agy" }

    fn prepare(&self, ctx: &Ctx, p: &Profile) -> Result<()> {
        if p.main && self.active(ctx).is_none() && !self.unowned(ctx) && read_live().is_some() {
            ctx.db.kv_set(ACTIVE_KEY, &p.name)?;
        }
        Ok(())
    }

    fn activate(&self, ctx: &Ctx, p: &Profile) -> Result<()> {
        if !can_swap() { return unswapped(p); }
        let _slot = slot_lock()?;
        if self.active(ctx).as_deref() == Some(p.name.as_str()) { return self.starting(ctx); }
        self.check_switch(ctx, p)?;
        let Some((user, blob)) = crate::secrets::read(&snapshot_target(&p.name)) else {
            bail!("'{}' has no saved Antigravity login yet; run `hrm login {}`", p.name, p.name);
        };
        self.end_reading(ctx);
        self.save_current(ctx)?;
        let previous = read_live();
        write_live(&user, &blob)?;
        // the slot and its owner change together: if the owner cannot be recorded, the old login goes back,
        // so it is never later saved under the wrong account
        if let Err(e) = ctx.db.kv_set(ACTIVE_KEY, &p.name) {
            let _ = match previous {
                Some((u, b)) => write_live(&u, &b),
                None => clear_live(),
            };
            return Err(e);
        }
        self.starting(ctx)
    }

    fn launch(&self, ctx: &Ctx, _p: &Profile, args: &[String]) -> Result<LaunchSpec> {
        let mut spec = LaunchSpec { program: resolve_program(self.id(), self.binary())?, args: args.to_vec(), ..Default::default() };
        base_env(ctx, &mut spec);
        Ok(spec)
    }

    fn login(&self, ctx: &Ctx, p: &Profile) -> Result<LaunchSpec> {
        if p.kind != Kind::Subscription { bail!("Antigravity only supports Google sign-in"); }
        self.launch(ctx, p, &[])
    }

    fn identity(&self, ctx: &Ctx, p: &Profile) -> Identity {
        let saved = crate::secrets::read(&snapshot_target(&p.name));
        // with nothing recorded yet, the login in the slot belongs to the main profile
        let active = self.active(ctx).as_deref() == Some(p.name.as_str()) || (p.main && self.active(ctx).is_none() && !self.unowned(ctx));
        let blob = if active { read_live() } else { saved };
        match blob {
            Some((_, b)) => {
                let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
                let email = v["email"].as_str().or(v["account"]["email"].as_str()).or(v["id_token_email"].as_str()).map(String::from);
                Identity { logged_in: true, email, plan: Some(if active { "Google · active".into() } else { "Google".into() }), ..Default::default() }
            }
            None => Identity::default(),
        }
    }

    fn quota(&self, ctx: &Ctx, p: &Profile) -> Option<Quota> { ctx.db.get_quota(&p.name).ok().flatten() }

    fn session_dirs(&self, ctx: &Ctx, p: &Profile) -> Vec<PathBuf> {
        if !p.main { return vec![]; }
        [self.root(ctx).join("antigravity-cli"), self.root(ctx).join("antigravity")].into_iter().filter(|d| d.is_dir()).collect()
    }

    // conversations and their summaries are databases (each with its log); nothing else in these folders is a session
    fn watches(&self, path: &Path) -> bool { path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".db") || n.ends_with(".db-wal")) }

    fn sessions(&self, ctx: &Ctx, p: &Profile, since: i64) -> Result<Vec<SessionMeta>> {
        // conversations are shared by every Antigravity profile; they are listed under the main one
        if !p.main { return Ok(vec![]); }
        let mut sums = summaries(&self.root(ctx).join("antigravity-cli").join("conversation_summaries.db"));
        sums.extend(summaries(&self.root(ctx).join("antigravity").join("conversation_summaries.db")));
        let mut out = vec![];
        // shortcut: what was read of a conversation (its first prompt, its prompts, its steps) is remembered in this process by the
        // size and time of its database and that one's log, both still for two seconds (`still`); a clock set back can hide a write until the next one
        type Read = std::collections::HashMap<PathBuf, ([Option<(i64, u64)>; 2], (String, u32, u32))>;
        static READ: std::sync::Mutex<Option<Read>> = std::sync::Mutex::new(None);
        let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
        let read = read.get_or_insert_with(Default::default);
        for f in self.conversations(ctx) {
            let id = f.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let sig = [file_sig(&f), file_sig(&f.with_extension("db-wal"))];
            let (mtime, _) = sig[0].unwrap_or((0, 0));
            // new steps are in the log until a checkpoint moves them
            let last = sig[1].map_or(mtime, |(m, _)| m.max(mtime));
            if last < since { continue; }
            let s = sums.iter().find(|s| s.0 == id);
            let (first_user, prompts, messages) = match read.get(&f) {
                Some((was, r)) if *was == sig => r.clone(),
                _ => {
                    let steps = read_steps(&f);
                    let r = (steps.iter().find(|(t, _)| *t == 14).and_then(|(_, txt)| txt.first().cloned()).unwrap_or_default(), steps.iter().filter(|(t, _)| *t == 14).count() as u32, steps.len() as u32);
                    if sig.iter().all(|s| crate::util::still(*s)) { read.insert(f.clone(), (sig, r.clone())); }
                    r
                }
            };
            let title = s.map(|s| if s.1.is_empty() { s.2.clone() } else { s.1.clone() }).filter(|t| !t.is_empty()).unwrap_or(first_user);
            // the database's time moves at every checkpoint; it was made when the conversation began
            let born = std::fs::metadata(&f).and_then(|m| m.created()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
            out.push(SessionMeta {
                harness: "agy".into(), profile: p.name.clone(), id,
                title: truncate(&title, 80),
                cwd: s.map(|s| s.3.clone()).unwrap_or_default(),
                started_at: born.map_or(mtime, |b| b.min(mtime)), last_active_at: last,
                prompts,
                messages,
                source_path: f.display().to_string(),
                ..Default::default()
            });
        }
        Ok(out)
    }

    fn transcript(&self, _ctx: &Ctx, _p: &Profile, s: &SessionMeta) -> Result<Transcript> {
        let mut turns: Vec<Turn> = vec![];
        for (ty, texts) in read_steps(Path::new(&s.source_path)) {
            if ty == 14 {
                turns.push(Turn { prompt: texts.first().cloned().unwrap_or_default(), prompt_at: s.started_at, ..Default::default() });
            } else if let Some(t) = turns.last_mut() {
                let body: Vec<String> = texts.into_iter().filter(|x| x.len() > 3).collect();
                if !body.is_empty() { t.say(body.join("\n\n")); }
            }
        }
        Ok(Transcript { meta: s.clone(), turns })
    }

    fn resume_args(&self, id: &str) -> Vec<String> { vec!["--conversation".into(), id.into()] }

    fn running(&self, ctx: &Ctx, p: &Profile) -> Vec<RunningConsole> {
        if self.active(ctx).as_deref() != Some(p.name.as_str()) { return vec![]; }
        self.consoles(ctx).into_iter().map(|(pid, start, cwd)| RunningConsole { pid, started_at: Some(start), cwd, session_id: None }).collect()
    }

    fn item_paths(&self, ctx: &Ctx, _p: &Profile) -> ItemPaths {
        let c = self.root(ctx).join("config");
        ItemPaths { mcp: Some((c.join("mcp_config.json"), "agy-json")), skills: Some(c.join("skills")), prompt: Some(c.join("AGENTS.md")) }
    }
}

/// Antigravity's `/usage` payload to tiers. Each model group has a weekly and a 5-hour bucket: the first group's are
/// the account's "week" and "session", the others are scoped by group name.
pub fn parse_usage(data: &Value, fetched_at: i64) -> Quota {
    let mut tiers = vec![];
    for (i, g) in data["groups"].as_array().into_iter().flatten().enumerate() {
        let group = g["name"].as_str().unwrap_or("");
        for b in g["buckets"].as_array().into_iter().flatten() {
            let Some(left) = b["remaining_fraction"].as_f64() else { continue };
            let (base, label) = match b["window"].as_str().unwrap_or("") {
                "weekly" => ("week", "Week"),
                "5h" => ("session", "5-hour session"),
                w => (w, b["name"].as_str().unwrap_or(w)),
            };
            let (id, label) = if i == 0 { (base.to_string(), label.to_string()) } else { (format!("{base}:{}", group.to_lowercase()), format!("{label} · {group}")) };
            if tiers.iter().any(|t: &QuotaTier| t.id == id) { continue; }
            tiers.push(QuotaTier { id, label, used: ((1.0 - left) * 100.0).clamp(0.0, 100.0), resets_at: b["reset_time"].as_str().map(super::parse::ts_ms).filter(|t| *t > 0) });
        }
    }
    Quota { tiers, fetched_at: Some(fetched_at), source: "agy /usage".into(), ..Default::default() }
}

/// (id, title, preview, first workspace folder) from Antigravity's summaries database.
fn summaries(path: &Path) -> Vec<(String, String, String, String)> {
    let Ok(db) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else { return vec![] };
    let Ok(mut st) = db.prepare("select conversation_id, coalesce(title,''), coalesce(preview,''), coalesce(workspace_uris,'[]') from conversation_summaries") else { return vec![] };
    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)))
        .map(|it| it.flatten().map(|(a, b, c, w): (String, String, String, String)| {
            let ws = serde_json::from_str::<Vec<String>>(&w).ok().and_then(|v| v.into_iter().next()).unwrap_or_default();
            let ws = reqwest::Url::parse(&ws).ok().and_then(|u| u.to_file_path().ok()).map(|p| p.display().to_string())
                .unwrap_or_else(|| ws.trim_start_matches("file:///").replace('/', "\\"));
            (a, b, c, ws)
        }).collect())
        .unwrap_or_default()
}

/// Steps of a conversation as (step type, readable strings). Payloads are protobuf without a published
/// schema, so text is recovered by walking the wire format and keeping UTF-8 strings.
fn read_steps(path: &Path) -> Vec<(i64, Vec<String>)> {
    let Ok(db) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else { return vec![] };
    let Ok(mut st) = db.prepare("select step_type, step_payload from steps order by idx") else { return vec![] };
    st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<Vec<u8>>>(1)?)))
        .map(|it| it.flatten().map(|(t, b)| {
            let mut out = vec![];
            proto_strings(&b.unwrap_or_default(), 0, &mut out);
            out.retain(|s| !looks_like_id(s));
            out.dedup();
            (t, out)
        }).collect())
        .unwrap_or_default()
}

/// Ids and references, not text: hex runs and anything carrying a UUID.
fn looks_like_id(s: &str) -> bool {
    (s.len() >= 8 && s.chars().all(|c| c.is_ascii_hexdigit())) || has_uuid(s)
}

fn has_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.windows(36).any(|w| w.iter().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { *c == b'-' } else { c.is_ascii_hexdigit() }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_conversation_is_read_again_when_its_database_moved_also_when_it_was_remembered() {
        use crate::harness::Harness;
        let t = tempfile::tempdir().unwrap();
        let ctx = crate::Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let p = crate::registry::Profile { name: "agy-main".into(), label: None, harness: "agy".into(), kind: crate::registry::Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
        let file = ctx.home.join(".gemini").join("antigravity-cli").join("conversations").join("conv-1.db");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let step = |idx: i64, kind: i64, text: &str| { let mut pb = vec![0x0a, text.len() as u8]; pb.extend_from_slice(text.as_bytes());
            let db = rusqlite::Connection::open(&file).unwrap();
            db.execute_batch("create table if not exists steps(idx integer, step_type integer, status integer, step_payload blob)").unwrap();
            db.execute("insert into steps values(?,?,3,?)", rusqlite::params![idx, kind, pb]).unwrap(); };
        step(0, 14, "Explain the release script");
        step(1, 15, "It builds the installer.");
        let read = || super::Agy.sessions(&ctx, &p, 0).unwrap().into_iter().map(|s| (s.id, s.title, s.prompts, s.messages)).collect::<Vec<_>>();
        // written a while ago: what was read is remembered, and asked again it is the same
        let aged = || std::fs::File::options().write(true).open(&file).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
        aged();
        for _ in 0..2 { assert_eq!(read(), [("conv-1".to_string(), "Explain the release script".to_string(), 1, 2)]); }
        // a new step moves the file's time: the conversation is read again, at once and at every look while the write is fresh
        step(2, 14, "And the signing?");
        assert_eq!(read()[0].2, 2);
        step(3, 15, "It signs with the release key.");
        assert_eq!((read()[0].2, read()[0].3), (2, 4));
        // steps that are only in the log yet count as activity
        aged();
        let wal = file.with_extension("db-wal");
        std::fs::write(&wal, "").unwrap();
        let at = crate::util::file_sig(&wal).unwrap().0;
        assert_eq!(super::Agy.sessions(&ctx, &p, at).unwrap()[0].last_active_at, at);
        // a checkpoint days later moves the database's time, not when the conversation began
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(3 * 86_400);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
        assert!(super::Agy.sessions(&ctx, &p, 0).unwrap()[0].started_at < crate::util::file_sig(&file).unwrap().0 - 86_400_000);
        // the watcher takes the databases and their logs, and leaves the rest of Antigravity's folders
        use std::path::Path;
        assert!(super::Agy.watches(&file) && super::Agy.watches(Path::new("conversation_summaries.db-wal")));
        assert!(!super::Agy.watches(Path::new("conv-1.db-shm")) && !super::Agy.watches(Path::new("cli.log")) && !super::Agy.watches(file.parent().unwrap()));
    }

    #[test]
    fn usage_groups_become_limits() {
        // trimmed from a real `agy -p /usage --output-format json`
        let v: serde_json::Value = serde_json::from_str(r#"{"groups":[
            {"name":"Gemini Models","buckets":[{"id":"gemini-weekly","window":"weekly","remaining_fraction":1,"reset_time":"2026-11-20T13:40:04Z"},{"id":"gemini-5h","window":"5h","remaining_fraction":0.25,"reset_time":"2026-11-13T18:40:04Z"}]},
            {"name":"Claude and GPT models","buckets":[{"id":"3p-weekly","window":"weekly","remaining_fraction":0.5,"reset_time":"2026-11-20T13:40:04Z"}]},
            {"name":"Gemini 4 Argon","buckets":[{"id":"argon","window":"weekly","remaining_fraction":0.9717,"reset_time":"2026-11-20T13:30:42Z"},{"id":"bad","window":"weekly"}]}]}"#).unwrap();
        let q = super::parse_usage(&v, 1);
        let ids: Vec<_> = q.tiers.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["week", "session", "week:claude and gpt models", "week:gemini 4 argon"]);
        assert_eq!(q.tier("session").unwrap().used, 75.0);
        assert_eq!(q.tier("week:claude and gpt models").unwrap().label, "Week · Claude and GPT models");
        assert!(q.tier("week").unwrap().resets_at.unwrap() > 0);
        assert!(super::parse_usage(&serde_json::Value::Null, 1).tiers.is_empty());
    }

    /// Off Windows there is no swap: the main account starts on Antigravity's own login, and a second one is refused.
    #[cfg(not(windows))]
    #[test]
    fn unix_antigravity_runs_as_its_main_account_alone() {
        use crate::harness::Harness;
        use crate::registry::{Kind, Profile};
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::Ctx::open_at(&d.path().join("data"), &d.path().join("home")).unwrap();
        let acct = |name: &str, main| Profile { name: name.into(), label: None, harness: "agy".into(), kind: Kind::Subscription, email: None, main, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
        // no login was ever saved here, and the start is not held up by a swap
        super::Agy.activate(&ctx, &acct("agy-main", true)).unwrap();
        assert!(super::Agy.activate(&ctx, &acct("second", false)).unwrap_err().to_string().contains("on Windows only"));
        // a sign-in parks nothing and leaves no login without an owner behind
        super::Agy.prepare_login(&ctx).unwrap();
        assert!(super::Agy.finish_login(&ctx, &acct("agy-main", true)).unwrap() && !super::Agy.unowned(&ctx));
        super::Agy.check_switch(&ctx, &acct("agy-main", true)).unwrap();
        let add = crate::service::add_profile(&ctx, crate::service::AddRequest { name: "second".into(), harness: "agy".into(), kind: Kind::Subscription, email: None, api_key: None, base_url: None, model: None, route: None, connections: vec![], new_connections: vec![], intro: None, main: false });
        assert!(add.err().unwrap().to_string().contains("on Windows only"));
        assert!(ctx.registry().unwrap().profiles.is_empty());
    }

    #[test]
    fn ids_are_not_text() {
        assert!(super::looks_like_id("$520e7190-198c-47f4-b9f1-988213c43b61\"$c75c1e05"));
        assert!(super::looks_like_id("c75c1e05994c48bf"));
        assert!(!super::looks_like_id("exit"));
        assert!(!super::looks_like_id("Explain the release script"));
    }

    #[test]
    fn corrupt_files_do_not_crash_the_parser() {
        // a length field of 2^64-1 and one of 2^63, then a truncated one
        let huge = [0x0a, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 0x41];
        let half = [0x12, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
        for b in [&huge[..], &half[..], &[0x0a, 0x05, 0x41][..]] {
            let mut out = vec![];
            super::proto_strings(b, 0, &mut out);
            assert!(out.is_empty());
            let mut wrapped = vec![0x0a, b.len() as u8];
            wrapped.extend_from_slice(b);
            super::proto_strings(&wrapped, 0, &mut out);
        }
    }
}

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *b.get(*i)?;
        *i += 1;
        v |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 { return Some(v); }
    }
    None
}

pub fn proto_strings(b: &[u8], depth: u32, out: &mut Vec<String>) {
    let mut i = 0;
    while i < b.len() {
        let Some(key) = varint(b, &mut i) else { return };
        match key & 7 {
            0 => { if varint(b, &mut i).is_none() { return } }
            1 => i = i.saturating_add(8),
            5 => i = i.saturating_add(4),
            2 => {
                // a corrupt length must not overflow or run past the end
                let Some(end) = varint(b, &mut i).and_then(|l| usize::try_from(l).ok()).and_then(|l| i.checked_add(l)).filter(|e| *e <= b.len()) else { return };
                let chunk = &b[i..end];
                // a nested message parses cleanly; otherwise keep it as text if it is readable UTF-8
                let mut nested = vec![];
                if depth < 12 && looks_nested(chunk) {
                    proto_strings(chunk, depth + 1, &mut nested);
                    out.extend(nested);
                } else if let Ok(s) = std::str::from_utf8(chunk) {
                    if s.chars().count() >= 2 && s.chars().all(|c| !c.is_control() || c == '\n' || c == '\t' || c == '\r') {
                        out.push(s.trim().to_string());
                    }
                }
                i = end;
            }
            _ => return,
        }
    }
}

fn looks_nested(b: &[u8]) -> bool {
    if b.is_empty() { return false; }
    if std::str::from_utf8(b).map(|s| s.chars().all(|c| !c.is_control() || c == '\n' || c == '\t' || c == '\r')).unwrap_or(false) { return false; }
    let mut i = 0;
    while i < b.len() {
        let Some(key) = varint(b, &mut i) else { return false };
        if key >> 3 == 0 { return false; }
        match key & 7 {
            0 => { if varint(b, &mut i).is_none() { return false } }
            1 => i = i.saturating_add(8),
            5 => i = i.saturating_add(4),
            2 => { let Some(n) = varint(b, &mut i).and_then(|l| usize::try_from(l).ok()).and_then(|l| i.checked_add(l)) else { return false }; i = n; }
            _ => return false,
        }
    }
    i == b.len()
}
