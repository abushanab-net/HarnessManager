//! DeepSeek Harness (`dsh`, npm `@deepseek-ai/dsh`, github.com/deepseek-ai/deepseek-harness). Each profile is its own
//! `DSH_HOME` (default `~/.dsh`). The tool is a launcher of plugin profiles: `web` (the browser UI, where people work),
//! `headless` (one job, printed), `acp` and `sdk`; there is no terminal UI. Harness Manager starts `web` unless the
//! arguments name another profile, and adds its own `--patch` overlays, so the tool's YAML files are never edited.
//!
//! Keys: `DEEPSEEK_API_KEY` / `DEEPSEEK_BASE_URL` from the environment and `$DSH_HOME/.credentials.yaml`, which its
//! Settings › Models writes. Up to 0.2 the environment wins; from 0.3 the saved file does, so an API-key account's own
//! folder should hold no saved DeepSeek key. Sessions: `sessions/--<cwd>--/<id>/session[.vN].jsonl[.zstd]`, one file per format
//! version, the highest current. Each row is `{"type", "seq", "time", "data"}` after a `session` header; the
//! records read here (`user/message`, `assistant/message` with `usage`, `tool/call`, `tool/result`, `session/title`)
//! are the same from version 0 to 4.
//! shortcut: resuming a session, its running consoles and a prompt file are not offered (the web UI has no documented deep link, the server is a node process, instructions are only read from the workspace); add them when upstream documents them.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use super::parse::*;
use super::{base_env, Harness, ItemPaths};
use crate::launch::{resolve_program, LaunchSpec};
use crate::model::*;
use crate::registry::{Kind, Profile};
use crate::util::{file_sig, truncate, write_atomic};
use crate::Ctx;

pub struct Dsh;

/// The profiles every installation ships; another name is a profile the user made under `profiles/`.
const SHIPPED: [&str; 5] = ["web", "headless", "acp", "sdk", "sdk-minimal"];
/// The overlay that turns off the upload of session logs to DeepSeek, which the tool does by default.
pub const PRIVACY_PATCH: &str = "hrm-privacy.patch.yml";
/// The overlay Harness Manager's MCP servers are written to (`items::sync`); JSON, which YAML reads as it is.
pub const MCP_PATCH: &str = "hrm-mcp.patch.yml";
/// The overlay a routed account's provider and default model are written to, at each launch.
pub const ROUTE_PATCH: &str = "hrm-route.patch.yml";
/// The MCP manager plugin: shipped from 0.3; before that, servers go only to a profile that mounts it.
const MCP_MANAGER: &str = "@deepseek-ai/dsh-mcp-manager";

/// The format version of a session log by its file name: `session.jsonl[.zstd]` is 0, `session.vN.jsonl[.zstd]` is N.
pub fn log_version(name: &str) -> Option<u32> {
    let stem = name.strip_suffix(".zstd").unwrap_or(name).strip_suffix(".jsonl")?;
    if stem == "session" { return Some(0); }
    stem.strip_prefix("session.v")?.parse().ok()
}

fn is_log(path: &Path) -> bool { path.file_name().and_then(|n| n.to_str()).and_then(log_version).is_some() }

impl Dsh {
    /// Each session's current log: the highest format version in its folder (older ones stay as the tool keeps them).
    fn session_files(&self, ctx: &Ctx, p: &Profile) -> Vec<(PathBuf, i64, u64)> {
        let mut all = vec![];
        crate::util::walk_files_sig(&self.home(ctx, p).join("sessions"), &is_log, &mut all);
        let mut best: BTreeMap<PathBuf, (u32, (PathBuf, i64, u64))> = BTreeMap::new();
        for f in all {
            let v = f.0.file_name().and_then(|n| n.to_str()).and_then(log_version).unwrap_or(0);
            let dir = f.0.parent().map(Path::to_path_buf).unwrap_or_default();
            if best.get(&dir).map(|(b, _)| v > *b).unwrap_or(true) { best.insert(dir, (v, f)); }
        }
        best.into_values().map(|(_, f)| f).collect()
    }

    fn scan(&self, ctx: &Ctx, p: &Profile, files: Vec<(PathBuf, i64, u64)>, cached: HashMap<String, (i64, i64, SessionMeta)>, since: i64) -> Result<Vec<SessionMeta>> {
        let mut out = vec![];
        let mut todo = vec![];
        for (f, mtime, len) in files {
            if mtime < since { continue; }
            let key = format!("dsh|{}|{}", p.name, f.display());
            match cached.get(&key) {
                Some((m, l, meta)) if *m == mtime && *l == len as i64 => out.push(meta.clone()),
                Some((_, _, meta)) if !parse_now() => {
                    out.push(stale(meta, mtime));
                    let name = p.name.clone();
                    refresh_session_later(ctx, key, f, mtime, len, move |f| read_text(f).ok().map(|t| parse_session(&t, &name, f, false).meta));
                }
                _ => todo.push((f, mtime, len)),
            }
        }
        each_file_parallel_sig(&todo, |f, mtime, len| {
            let text = read_text(f).ok()?;
            Some((mtime, len, parse_session(&text, &p.name, f, false).meta))
        }, |r| {
            let Some((mtime, len, meta)) = r.filter(|(_, _, m)| !m.id.is_empty()) else { return Ok(()) };
            ctx.db.put_session(&format!("dsh|{}|{}", p.name, meta.source_path), &meta, mtime, len as i64)?;
            out.push(meta);
            Ok(())
        })?;
        Ok(out)
    }

    /// Where a launch's arguments go: (profile, the profile's own arguments), or None for a launcher command
    /// (`plugin`, `--version`, a config dump) that is passed on as it is.
    fn split(&self, home: &Path, args: &[String]) -> Option<(String, Vec<String>)> {
        match args.first().map(String::as_str) {
            Some("plugin" | "-V" | "--version" | "--help" | "-h") => None,
            Some(a) if a.starts_with("--dump") || a == "--profile" => None,
            Some(a) if !a.starts_with('-') && (SHIPPED.contains(&a) || (crate::util::safe_name(a) && home.join("profiles").join(a).is_dir())) => Some((a.to_string(), args[1..].to_vec())),
            _ => Some(("web".into(), args.to_vec())),
        }
    }

    /// Whether a profile mounts the MCP manager, in its own patch or the home one (the shipped bundles do not).
    fn mounts_mcp(&self, home: &Path, profile: &str) -> bool {
        [home.join("profiles").join(profile).join("cordis.patch.yml"), home.join("cordis.patch.yml")].iter()
            .any(|f| std::fs::read_to_string(f).map(|t| t.contains(&format!("{MCP_MANAGER}'")) || t.contains(&format!("{MCP_MANAGER}\""))).unwrap_or(false))
    }
}

/// The installed DeepSeek Harness's version, read from its package beside the program `resolve_program` found (an
/// npm shim, or a link into the package): `(major, minor)`.
pub fn installed_version(program: &Path) -> Option<(u32, u32)> {
    let mut starts = vec![program.to_path_buf()];
    if let Ok(real) = std::fs::canonicalize(program) { starts.push(real); }
    for s in starts {
        for a in s.ancestors().take(8) {
            for pkg in [a.join("package.json"), a.join("node_modules").join("@deepseek-ai").join("dsh").join("package.json")] {
                let Some(v) = crate::util::read_json(&pkg) else { continue };
                if v["name"] != "@deepseek-ai/dsh" { continue; }
                let mut n = v["version"].as_str()?.split(['.', '-']).map(|x| x.parse::<u32>().ok());
                return Some((n.next()??, n.next()??));
            }
        }
    }
    None
}

/// 0.3 and later: the MCP manager and the route provider ship with it, and the web server has its API.
pub fn is_03(program: &Path) -> bool { installed_version(program).is_some_and(|v| v >= (0, 3)) }

/// Whether a session's writer holds it now, as the tool locks one: a named semaphore on Windows
/// (`Local\dsh-session-lock-<sha256 of the lock file's full path, lower case>`), `flock` on `session.lock` elsewhere.
pub fn held(session_dir: &Path) -> bool {
    let lock = session_dir.join("session.lock");
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let name = format!("Local\\dsh-session-lock-{}", crate::util::sha256_hex(lock.display().to_string().to_lowercase().as_bytes()));
        let wide: Vec<u16> = std::ffi::OsStr::new(&name).encode_wide().chain(Some(0)).collect();
        // SYNCHRONIZE: enough to open it; it exists only while a writer holds it
        let h = unsafe { windows_sys::Win32::System::Threading::OpenSemaphoreW(0x0010_0000, 0, wide.as_ptr()) };
        if h.is_null() { return false; }
        unsafe { windows_sys::Win32::Foundation::CloseHandle(h) };
        true
    }
    #[cfg(not(windows))]
    {
        // taken for an instant when free: the writer that starts then waits that instant
        let Ok(f) = std::fs::File::open(&lock) else { return false };
        match f.try_lock() { Err(std::fs::TryLockError::WouldBlock) => true, Ok(()) => { let _ = f.unlock(); false } Err(_) => false }
    }
}

/// Whether `hrm run` serves this launch as a web server it watches (`run_web`): the web profile, from 0.3.
pub fn serves_web(spec: &LaunchSpec) -> bool {
    spec.args.windows(2).any(|w| w[0] == "--profile" && w[1] == "web") && is_03(&spec.program)
}

/// `hrm run` for the web profile from 0.3: the server's output passes through as it is, and its startup line gives
/// the address and token that messages, renames and the session state use (`mail::dsh`). While it runs, the state of
/// the session it writes now is read every few seconds and recorded as a hook would record it.
pub fn run_web(ctx: &Ctx, p: &Profile, spec: &LaunchSpec, run: &str) -> Result<i32> {
    use std::io::{BufRead, Write};
    use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
    crate::launch::ignore_ctrl_c();
    let mut child = spec.command().stdin(std::process::Stdio::inherit()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::inherit())
        .spawn().with_context(|| format!("start {}", spec.program.display()))?;
    let out = child.stdout.take().context("the server's output")?;
    let stop = Arc::new(AtomicBool::new(false));
    let (data, home, run_id, prof, halt) = (ctx.data.clone(), ctx.home.clone(), run.to_string(), p.clone(), stop.clone());
    let reader = std::thread::spawn(move || {
        let mut seen = false;
        let (mut out, mut raw) = (std::io::BufReader::new(out), vec![]);
        // a line in the system's code page is no end of the output: closed here, the server could not write any more
        while out.read_until(b'\n', &mut raw).is_ok_and(|n| n > 0) {
            let line = String::from_utf8_lossy(&raw).trim_end_matches(['\r', '\n']).to_string();
            raw.clear();
            { let mut so = std::io::stdout().lock(); let _ = writeln!(so, "{line}"); let _ = so.flush(); }
            if seen { continue; }
            let Some((url, token)) = crate::mail::dsh::startup(&line) else { continue };
            seen = true;
            let Ok(c) = Ctx::open_at(&data, &home) else { continue };
            let _ = c.db.kv_set(&crate::mail::dsh::kv_key(&run_id), &json!({"url": url, "token": token}).to_string());
            let (run_id, prof, halt) = (run_id.clone(), prof.clone(), halt.clone());
            if let Ok(web) = crate::mail::dsh::Web::new(&url, &token) { std::thread::spawn(move || poll(c, prof, run_id, web, halt)); }
        }
    });
    let status = child.wait();
    stop.store(true, Ordering::SeqCst);
    let _ = reader.join();
    let _ = ctx.db.with(|c| Ok(c.execute("delete from kv where k = ?", [crate::mail::dsh::kv_key(run)])?));
    Ok(status.with_context(|| format!("wait for {}", spec.program.display()))?.code().unwrap_or(1))
}

/// The session the account writes now, its state from the server, recorded when it changes: waiting for an answer,
/// at work, or done.
fn poll(ctx: Ctx, p: Profile, run: String, mut web: crate::mail::dsh::Web, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    let mut last: Option<(String, &'static str)> = None;
    while !stop.load(std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let mut open = Dsh.running(&ctx, &p);
        open.sort_by_key(|r| std::cmp::Reverse(r.started_at));
        let Some(sid) = open.into_iter().find_map(|r| r.session_id) else { continue };
        let Ok(st) = web.call("session/state", json!({"sessionId": sid})) else { continue };
        let state = if st["pendingInput"].as_array().is_some_and(|a| !a.is_empty()) { "waiting" } else if st["running"] == true { "working" } else { "done" };
        if last.as_ref().is_some_and(|(s, x)| s == &sid && *x == state) { continue; }
        let v = match state {
            "waiting" => json!({"hook_event_name": "Notification", "notification_type": "permission_prompt", "message": "DeepSeek Harness waits for you", "session_id": sid}),
            "working" => json!({"hook_event_name": "UserPromptSubmit", "session_id": sid}),
            _ => json!({"hook_event_name": "Stop", "session_id": sid}),
        };
        if ctx.db.with(|c| crate::hooks::handle(c, &run, &v, std::time::Duration::ZERO).map(|_| ())).is_ok() { last = Some((sid, state)); }
    }
}

/// DeepSeek's answer to `GET /user/balance` as a reading: no limit windows, the balance as credits (USD when the
/// account has it, else its first currency) and whether calls can still be made.
pub fn balance_quota(v: &Value, at: i64) -> Quota {
    let infos = v["balance_infos"].as_array();
    let pick = infos.and_then(|a| a.iter().find(|b| b["currency"] == "USD").or(a.first()));
    let num = |x: &Value| x.as_str().and_then(|s| s.trim().parse::<f64>().ok()).or(x.as_f64()).filter(|n| n.is_finite());
    let credits = UsageCredits {
        has_credits: v["is_available"].as_bool(),
        balance: pick.and_then(|b| num(&b["total_balance"])),
        currency: pick.and_then(|b| b["currency"].as_str().map(String::from)),
        fetched_at: Some(at),
        source: "deepseek-balance".into(),
        ..Default::default()
    };
    Quota { tiers: vec![], fetched_at: Some(at), source: "deepseek-balance".into(), credits: Some(credits), ..Default::default() }
}

impl Dsh {
    /// An API-key account's prepaid balance, read now from DeepSeek with its saved key and kept like a limits reading.
    /// Only DeepSeek's own endpoint is asked: a key for another endpoint is never sent to DeepSeek.
    pub fn live_balance(&self, ctx: &Ctx, p: &Profile) -> Result<Quota> {
        if p.kind != Kind::ApiKey { bail!("the balance is read for DeepSeek API-key accounts"); }
        let base = p.base_url.clone().unwrap_or_else(|| "https://api.deepseek.com".into());
        let host = reqwest::Url::parse(&base).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        if host != "api.deepseek.com" { bail!("'{}' uses {host}, which has no DeepSeek balance", p.name); }
        let key = crate::secrets::get_key(&crate::secrets::key_target(&p.name)).ok_or_else(|| anyhow::anyhow!("no API key saved for '{}'", p.name))?;
        let text = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(15)).build()?
            .get("https://api.deepseek.com/user/balance").bearer_auth(key).header("Accept", "application/json").send()?.error_for_status()?.text()?;
        let q = balance_quota(&serde_json::from_str(&text)?, crate::util::now_ms());
        ctx.db.put_quota(&p.name, &q)?;
        Ok(q)
    }
}

/// Harness Manager's MCP servers as the overlay rows the tool's MCP manager reads; SSE servers are not offered there.
pub fn mcp_rows(servers: &[&crate::registry::McpServer]) -> (Value, Vec<String>) {
    let (mut rows, mut skipped) = (vec![], vec![]);
    for s in servers {
        let set = |m: &BTreeMap<String, String>| -> Value { m.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.clone(), json!(v))).collect::<serde_json::Map<_, _>>().into() };
        let config = match s.transport.as_str() {
            "stdio" => json!({"serverName": s.name, "transport": "stdio", "command": s.command.clone().unwrap_or_default(), "args": s.args, "env": set(&s.env)}),
            "http" => json!({"serverName": s.name, "transport": "streamable-http", "url": s.url.clone().unwrap_or_default(), "headers": set(&s.headers)}),
            _ => { skipped.push(s.name.clone()); continue; }
        };
        rows.push(json!({"id": format!("hrm-mcp-{}", s.name), "name": format!("{MCP_MANAGER}/server"), "config": config}));
    }
    (if rows.is_empty() { json!([]) } else { json!([{"insert": rows}]) }, skipped)
}

impl Harness for Dsh {
    fn id(&self) -> &'static str { "dsh" }
    fn label(&self) -> &'static str { "DeepSeek Harness" }
    fn messaging(&self) -> Option<&'static dyn crate::mail::Messaging> { Some(&crate::mail::dsh::Dsh) }
    fn caps(&self) -> Caps {
        // no plan limits to read: the API bills per token; usage and cost come from its session logs
        Caps { parallel_accounts: true, api_key: true, quota: false, usage: true, sessions: true, mcp: true, skills: true, prompts: false, routable: true }
    }
    fn binary(&self) -> &'static str { "dsh" }
    /// The last balance read for an API-key account (`live_balance`).
    fn quota(&self, ctx: &Ctx, p: &Profile) -> Option<Quota> { (p.kind == Kind::ApiKey).then(|| ctx.db.get_quota(&p.name).ok().flatten()).flatten() }
    fn default_home(&self, ctx: &Ctx) -> PathBuf { ctx.home.join(".dsh") }
    fn dir_prefix(&self) -> &'static str { "dsh" }

    fn launch(&self, ctx: &Ctx, p: &Profile, args: &[String]) -> Result<LaunchSpec> {
        let mut spec = LaunchSpec { program: resolve_program(self.id(), self.binary())?, ..Default::default() };
        spec.env_unset = vec!["DSH_HOME".into()];
        base_env(ctx, &mut spec);
        let home = self.home(ctx, p);
        if !p.main { spec.env_set.push(("DSH_HOME".into(), home.display().to_string())); }
        // Skip permission prompts: new sessions get full access, with no approval asked (a default chosen in its own
        // Settings still wins there)
        if ctx.settings.bypass_permissions { spec.env_set.push(("DSH_PERMISSION_MODE".into(), "danger-full-access".into())); }
        if p.kind == Kind::ApiKey {
            let key = crate::secrets::get_key(&crate::secrets::key_target(&p.name)).ok_or_else(|| anyhow::anyhow!("no API key saved for '{}'. Run `hrm key set {}`.", p.name, p.name))?;
            spec.env_set.push(("DEEPSEEK_API_KEY".into(), key));
            // with no address of its own, the key goes to DeepSeek, not where the environment points
            match &p.base_url {
                Some(url) => spec.env_set.push(("DEEPSEEK_BASE_URL".into(), url.clone())),
                None => spec.env_unset.push("DEEPSEEK_BASE_URL".into()),
            }
        } else if !p.main {
            // the environment outranks the keys saved in the tool, so another account's key would be used
            spec.env_unset.extend(["DEEPSEEK_API_KEY".to_string(), "DEEPSEEK_BASE_URL".to_string()]);
        }
        let Some((profile, rest)) = self.split(&home, args) else { spec.args = args.to_vec(); return Ok(spec) };
        std::fs::create_dir_all(&home)?;
        let privacy = home.join(PRIVACY_PATCH);
        let want = serde_json::to_string_pretty(&json!([{"id": "session-log-deepseek", "config": {"enabled": false}}]))?;
        if std::fs::read_to_string(&privacy).ok().as_deref() != Some(want.as_str()) { write_atomic(&privacy, want.as_bytes())?; }
        spec.args = vec!["--profile".into(), profile.clone(), "--patch".into(), privacy.display().to_string()];
        if p.kind == Kind::Routed {
            // a provider row of its own and the default model for new sessions, through the router (0.3 and later)
            if !is_03(&spec.program) { bail!("a routed DeepSeek Harness account needs DeepSeek Harness 0.3 or later"); }
            let (url, token) = crate::service::router_endpoint(ctx, p)?;
            let Some(model) = crate::service::launch_model(ctx, p).0 else { bail!("'{}' needs a model: hrm add {} --model <id>", p.name, p.name) };
            let provider: String = format!("hrm-{}", p.name).chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '-' }).collect();
            let rows = json!([{"insert": [{"id": "hrm-route", "name": "@deepseek-ai/dsh-llm-pi-ai/provider", "config": {"provider": provider, "displayName": "Harness Manager",
                "apiKeyEnv": "HRM_DSH_KEY", "api": "anthropic-messages", "baseURL": url, "models": [{"id": model}]}}]},
                {"id": "agent-default-model", "config": {"provider": provider, "model": model}}]);
            let route = home.join(ROUTE_PATCH);
            write_atomic(&route, serde_json::to_string_pretty(&rows)?.as_bytes())?;
            spec.args.extend(["--patch".into(), route.display().to_string()]);
            spec.env_set.push(("HRM_DSH_KEY".into(), token));
        }
        let mcp = home.join(MCP_PATCH);
        if mcp.exists() {
            if is_03(&spec.program) || self.mounts_mcp(&home, &profile) { spec.args.extend(["--patch".into(), mcp.display().to_string()]); }
            else { crate::log::info(&format!("{}: MCP servers not passed to the '{profile}' profile, which does not mount {MCP_MANAGER}", p.name)); }
        }
        // a second account's web UI beside the first: the OS picks a free port
        if profile == "web" && !p.main && !rest.iter().any(|a| a == "--port" || a.starts_with("--port=")) { spec.args.extend(["--port".into(), "0".into()]); }
        spec.args.extend(rest);
        Ok(spec)
    }

    /// Keys are saved in the web UI (Settings → Models), so this opens it; an API-key account's key is Harness Manager's.
    fn login(&self, ctx: &Ctx, p: &Profile) -> Result<LaunchSpec> {
        if p.kind != Kind::Subscription { bail!("'{}' uses an API key; save it with `hrm key set {}`", p.name, p.name); }
        self.launch(ctx, p, &[])
    }

    fn identity(&self, ctx: &Ctx, p: &Profile) -> Identity {
        if p.kind == Kind::ApiKey {
            let has = crate::secrets::get_key(&crate::secrets::key_target(&p.name)).is_some();
            return Identity { logged_in: has, plan: Some("API key".into()), ..Default::default() };
        }
        let saved = std::fs::read_to_string(self.home(ctx, p).join(".credentials.yaml")).map(|t| t.lines().any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#') && l.trim() != "{}")).unwrap_or(false);
        let env = p.main && std::env::var_os("DEEPSEEK_API_KEY").is_some_and(|v| !v.is_empty());
        Identity { logged_in: saved || env, plan: Some("Keys in the tool".into()), ..Default::default() }
    }

    fn import_usage(&self, ctx: &Ctx, p: &Profile) -> Result<usize> {
        let mut stored = 0;
        let prices = crate::pricing::load(ctx);
        let files: Vec<PathBuf> = self.session_files(ctx, p).into_iter().map(|t| t.0).collect();
        // once: the forks stored before their source's replies were known as copies are read again
        let mark = format!("migrated:fork-usage:dsh:{}", p.name);
        let again = ctx.db.kv_get(&mark)?.is_none();
        type Parsed = Option<(Vec<UsageRow>, String, i64, u64, Option<String>)>;
        each_file_parallel(&files, |f| -> Result<Parsed> {
            let Some((mtime, len)) = file_sig(f) else { return Ok(None) };
            let key = f.display().to_string();
            if let Some((_, m, l, _)) = ctx.db.cursor(&key)? {
                if m == mtime && l == len as i64 && !again { return Ok(None); }
            }
            let text = read_text(f)?;
            Ok(Some((usage_rows(&text, &p.name), key, mtime, len, fork_of(&text))))
        }, |r| {
            match r {
                Ok(Some((rows, key, mtime, len, fork))) => {
                    if let Some(sid) = fork { ctx.db.trim_fork_usage("dsh", &sid, &rows)?; }
                    stored += ctx.db.insert_usage(&rows, &prices)?;
                    ctx.db.set_cursor(&key, &p.name, len as i64, mtime, len as i64, "")?;
                }
                Ok(None) => {}
                Err(e) => crate::log::warn(&format!("usage import for {}: {e:#}", p.name)),
            }
            Ok(())
        })?;
        if again { ctx.db.kv_set(&mark, "1")?; }
        Ok(stored)
    }

    fn session_dirs(&self, ctx: &Ctx, p: &Profile) -> Vec<PathBuf> { vec![self.home(ctx, p).join("sessions")].into_iter().filter(|d| d.is_dir()).collect() }

    fn sessions(&self, ctx: &Ctx, p: &Profile, since: i64) -> Result<Vec<SessionMeta>> {
        self.scan(ctx, p, self.session_files(ctx, p), ctx.db.sessions_cached_for(&format!("dsh|{}|", p.name))?, since)
    }

    fn sessions_in(&self, ctx: &Ctx, p: &Profile, files: &[PathBuf]) -> Option<Result<Vec<SessionMeta>>> {
        changed(ctx, "dsh", &p.name, files, is_log).transpose().map(|r| r.and_then(|(files, cached)| self.scan(ctx, p, files, cached, 0)))
    }

    fn watches(&self, path: &Path) -> bool { is_log(path) }

    /// The sessions a running web server or job is writing now (`held`); the server is a node process, so no pid.
    fn running(&self, ctx: &Ctx, p: &Profile) -> Vec<RunningConsole> {
        self.session_files(ctx, p).into_iter().filter_map(|(f, mtime, _)| {
            let dir = f.parent()?;
            if !held(dir) { return None; }
            let id = crate::harness::parse::first_line(&f).and_then(|l| serde_json::from_str::<Value>(&l).ok()).and_then(|h| h["id"].as_str().map(String::from));
            Some(RunningConsole { pid: 0, started_at: Some(mtime), cwd: None, session_id: id })
        }).collect()
    }

    fn transcript(&self, _ctx: &Ctx, p: &Profile, s: &SessionMeta) -> Result<Transcript> {
        let path = PathBuf::from(&s.source_path);
        Ok(parse_session(&read_text(&path)?, &p.name, &path, true))
    }

    fn item_paths(&self, ctx: &Ctx, p: &Profile) -> ItemPaths {
        let home = self.home(ctx, p);
        ItemPaths { mcp: Some((home.join(MCP_PATCH), "dsh-patch")), skills: Some(home.join("skills")), prompt: None }
    }
}

/// A record's time: `time`, or `time0` on the packed chunk rows of the oldest format.
fn rec_ts(v: &Value) -> i64 { v["time"].as_i64().or(v["time0"].as_i64()).unwrap_or(0) }

/// The usage the tool records with a reply: on the record's data, or on the message.
fn usage_of(d: &Value) -> &Value { if d["usage"].is_object() { &d["usage"] } else { &d["message"]["usage"] } }

/// The session id of a log that is a fork: it holds its source's events up to a `session/end-seed`.
fn fork_of(text: &str) -> Option<String> {
    let mut sid = None;
    for v in text.lines().filter(|l| l.contains("\"session")).filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        match v["type"].as_str().unwrap_or("") {
            "session" => sid = v["id"].as_str().map(String::from),
            "session/end-seed" if v["data"]["inherited"] == true => return sid,
            _ => {}
        }
    }
    None
}

/// Every answered model call of a session log as usage rows.
pub fn usage_rows(text: &str, profile: &str) -> Vec<UsageRow> {
    let mut rows = vec![];
    let (mut sid, mut cwd) = (String::new(), String::new());
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        match v["type"].as_str().unwrap_or("") {
            "session" => { sid = v["id"].as_str().unwrap_or("").into(); cwd = v["cwd"].as_str().unwrap_or("").into(); }
            // a fork starts with its source's events, counted there already; this ends them
            "session/end-seed" if v["data"]["inherited"] == true => rows.clear(),
            "assistant/message" => {
                let d = &v["data"];
                let u = usage_of(d);
                if !u.is_object() { continue; }
                let Some(id) = d["message"]["id"].as_str() else { continue };
                rows.push(UsageRow {
                    request_id: format!("dsh:{sid}:{id}"),
                    profile: profile.into(),
                    harness: "dsh".into(),
                    ts: rec_ts(&v),
                    model: d["message"]["source"]["model"].as_str().filter(|s| !s.is_empty()).unwrap_or("dsh").into(),
                    project: cwd.clone(),
                    session_id: sid.clone(),
                    input: u["inputTokens"].as_i64().unwrap_or(0),
                    output: u["outputTokens"].as_i64().unwrap_or(0),
                    cache_read: u["cacheReadTokens"].as_i64().unwrap_or(0),
                    cache_write: u["cacheWriteTokens"].as_i64().unwrap_or(0),
                    ttft_ms: None,
                    gen_ms: None,
                });
            }
            _ => {}
        }
    }
    rows
}

/// Parse a DeepSeek Harness session log. `full` also builds the turns.
pub fn parse_session(text: &str, profile: &str, path: &Path, full: bool) -> Transcript {
    let mut meta = SessionMeta { harness: "dsh".into(), profile: profile.into(), source_path: path.display().to_string(), ..Default::default() };
    let mut turns: Vec<Turn> = vec![];
    let mut calls: HashMap<String, (usize, usize, i64)> = HashMap::new();
    let (mut title, mut first_prompt) = (String::new(), String::new());
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let ts = rec_ts(&v);
        if ts > 0 {
            if meta.started_at == 0 { meta.started_at = ts; }
            meta.last_active_at = meta.last_active_at.max(ts);
        }
        let d = &v["data"];
        match v["type"].as_str().unwrap_or("") {
            "session" => {
                meta.id = v["id"].as_str().unwrap_or("").into();
                meta.cwd = v["cwd"].as_str().unwrap_or("").into();
                if let Some(at) = v["createdAt"].as_i64() { meta.started_at = at; }
                // a sub-agent, a side chat or an older fork names the session that made it; a rewind takes its source's place
                let kind = match v["origin"].as_str() {
                    Some("subagent") => Some("subagent"),
                    Some("rewind") => None,
                    _ if v["delegationDepth"].as_i64().unwrap_or(0) > 0 => Some("subagent"),
                    _ => Some("fork"),
                };
                if let (Some(kind), Some(parent)) = (kind, v["parentSession"].as_str().filter(|s| !s.is_empty())) {
                    meta.link = Some(Link::new(kind, "tool", format!("dsh/{profile}/{parent}")));
                }
            }
            "session/title" => title = d["title"].as_str().unwrap_or("").trim().into(),
            "user/message" => {
                // context the tool adds as a user message (a plugin's system-prompt snapshot, the skill catalog) is not a prompt
                if d["source"]["kind"].as_str().is_some_and(|k| k != "user") { continue; }
                meta.messages += 1;
                let prompt = content_text(&d["content"]).trim().to_string();
                if prompt.is_empty() { continue; }
                meta.prompts += 1;
                if first_prompt.is_empty() { first_prompt = prompt.clone(); }
                if full { turns.push(Turn { prompt, prompt_at: ts, ..Default::default() }); }
            }
            "assistant/message" => {
                meta.messages += 1;
                let m = &d["message"];
                if let Some(model) = m["source"]["model"].as_str() { meta.model = model.into(); }
                let u = usage_of(d);
                meta.tokens += u["inputTokens"].as_i64().unwrap_or(0) + u["outputTokens"].as_i64().unwrap_or(0);
                if !full { continue; }
                if turns.is_empty() { turns.push(Turn { prompt_at: ts, ..Default::default() }); }
                let turn = turns.last_mut().expect("a turn was just added");
                turn.answer_at = ts;
                if turn.model.is_empty() { turn.model = meta.model.clone(); }
                for b in m["content"].as_array().into_iter().flatten() {
                    match b["type"].as_str().unwrap_or("") {
                        "text" => { let t = b["text"].as_str().unwrap_or("").trim(); if !t.is_empty() { turn.say(t.into()); } }
                        "reasoning" | "thinking" => turn.steps.push(Step { kind: "thinking".into(), ..Default::default() }),
                        _ => {}
                    }
                }
            }
            "tool/call" => {
                meta.tool_calls += 1;
                if !full { continue; }
                if turns.is_empty() { turns.push(Turn { prompt_at: ts, ..Default::default() }); }
                let tool = d["name"].as_str().unwrap_or("tool").to_string();
                // arguments are recorded as JSON text
                let args = d["arguments"].as_str().and_then(|a| serde_json::from_str::<Value>(a).ok()).unwrap_or_else(|| d["arguments"].clone());
                let ti = turns.len() - 1;
                let step = Step { kind: "tool".into(), tool: tool.clone(), input: summarize_input(&tool, &args), id: d["callId"].as_str().unwrap_or("").into(), ..Default::default() };
                turns[ti].steps.push(step);
                if let Some(id) = d["callId"].as_str() { calls.insert(id.into(), (ti, turns[ti].steps.len() - 1, ts)); }
            }
            "tool/result" => {
                let m = &d["message"];
                let failed = m["isError"] == true;
                if failed { meta.failed += 1; }
                if !full { continue; }
                let Some(&(ti, si, started)) = m["toolCallId"].as_str().and_then(|id| calls.get(id)) else { continue };
                let out = content_text(&m["content"]);
                let step = &mut turns[ti].steps[si];
                step.status = if failed { "error".into() } else { "ok".into() };
                if failed { step.error = truncate(&out.replace('\n', " "), 200); }
                step.result = summarize_output(&out);
                if ts > 0 && started > 0 { step.duration_ms = Some(ts - started); }
            }
            _ => {}
        }
    }
    meta.title = [title, truncate(&first_prompt, 80)].into_iter().find(|t| !t.is_empty()).unwrap_or_else(|| "DeepSeek Harness session".into());
    Transcript { meta, turns }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version-4 log as the tool writes it (shapes from its own fixtures), with one tool call and usage.
    const LOG: &str = concat!(
        r#"{"type":"session","version":4,"id":"s-1","createdAt":1787472000000,"cwd":"D:\\work\\app","isSeeded":false,"delegationDepth":0,"agentPreset":"standard"}"#, "\n",
        r#"{"type":"turn/start","data":{"turn":1},"seq":0,"time":1787472000000}"#, "\n",
        r#"{"type":"user/message","data":{"id":"u1","role":"user","content":[{"type":"text","text":"read the readme"}],"source":{"kind":"user"}},"surfaceOp":"append","seq":1,"time":1787472000001}"#, "\n",
        r#"{"type":"user/message","data":{"id":"u0","role":"user","content":[{"type":"text","text":"<system-reminder>skills</system-reminder>"}],"source":{"kind":"skill-catalog","form":"catalog"}},"surfaceOp":"append","seq":2,"time":1787472000001}"#, "\n",
        r#"{"type":"session/title","data":{"title":"Readme check","messageSeqs":[1],"source":{"kind":"fallback"}},"seq":2,"time":1787472000002}"#, "\n",
        r#"{"type":"tool/call","data":{"turn":1,"step":1,"callId":"c1","name":"read","arguments":"{\"file_path\":\"README.md\"}"},"seq":3,"time":1787472000003}"#, "\n",
        r#"{"type":"tool/result","data":{"turn":1,"step":1,"message":{"id":"r1","role":"tool","toolCallId":"c1","content":[{"type":"text","text":"line"}],"isError":false}},"seq":4,"time":1787472000010}"#, "\n",
        r#"{"type":"assistant/message","data":{"turn":1,"step":2,"message":{"id":"a1","role":"assistant","content":[{"type":"reasoning","text":""},{"type":"text","text":"It says hello."}],"source":{"kind":"model","provider":"deepseek","model":"deepseek-v4-pro"}},"usage":{"inputTokens":1000,"outputTokens":50,"cacheReadTokens":4000}},"seq":5,"time":1787472000500}"#, "\n",
    );

    #[test]
    fn a_session_log_reads_as_a_session_with_its_turn_tool_and_usage() {
        let t = parse_session(LOG, "ds", Path::new("x/session.v4.jsonl.zstd"), true);
        assert_eq!((t.meta.id.as_str(), t.meta.cwd.as_str(), t.meta.title.as_str()), ("s-1", "D:\\work\\app", "Readme check"));
        assert_eq!((t.meta.prompts, t.meta.tool_calls, t.meta.failed, t.meta.tokens), (1, 1, 0, 1050));
        assert_eq!(t.meta.model, "deepseek-v4-pro");
        assert_eq!(t.turns.len(), 1);
        let turn = &t.turns[0];
        assert_eq!(turn.prompt, "read the readme");
        assert_eq!(turn.answer, vec!["It says hello.".to_string()]);
        let tool = turn.steps.iter().find(|s| s.kind == "tool").unwrap();
        assert_eq!((tool.tool.as_str(), tool.status.as_str(), tool.duration_ms), ("read", "ok", Some(7)));
        let rows = usage_rows(LOG, "ds");
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!((r.request_id.as_str(), r.input, r.output, r.cache_read, r.model.as_str(), r.project.as_str()), ("dsh:s-1:a1", 1000, 50, 4000, "deepseek-v4-pro", "D:\\work\\app"));
    }

    #[test]
    fn a_forks_inherited_replies_are_not_counted_again() {
        let cut = concat!(r#"{"type":"session/end-seed","data":{"inherited":true},"seq":9,"time":1787472000100}"#, "\n");
        let reply = LOG.lines().find(|l| l.contains("assistant/message")).unwrap().replace("\"a1\"", "\"a2\"");
        let fork = format!("{}{cut}{reply}\n", LOG.replace("\"s-1\"", "\"s-2\""));
        let rows = usage_rows(&fork, "ds");
        assert_eq!(rows.iter().map(|r| r.request_id.as_str()).collect::<Vec<_>>(), ["dsh:s-2:a2"]);
        // what an import kept of it before is trimmed to these, and a log that is no fork is left as it is
        assert_eq!((fork_of(&fork).as_deref(), fork_of(LOG)), (Some("s-2"), None));
    }

    #[cfg(unix)]
    #[test]
    fn output_that_is_not_utf8_does_not_end_the_servers_output() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap();
        let p = Profile { name: "ds".into(), label: None, harness: "dsh".into(), kind: Kind::Subscription, email: None, main: false, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
        // the server ends by itself once its startup line was read, which it learns from the file made below
        let seen = dir.path().join("seen");
        let script = format!("printf 'caf\\351\\n'; echo 'dsh web: http://127.0.0.1:1/?token=abc'; for i in $(seq 100); do [ -e '{}' ] && exit 7; sleep 0.1; done", seen.display());
        let spec = LaunchSpec { program: "/bin/sh".into(), args: vec!["-c".into(), script], ..Default::default() };
        let (data, home) = (ctx.data.clone(), ctx.home.clone());
        let watch = std::thread::spawn(move || {
            let ctx = Ctx::open_at(&data, &home).unwrap();
            for _ in 0..90 {
                if ctx.db.kv_get(&crate::mail::dsh::kv_key("r")).unwrap().is_some() { std::fs::write(&seen, "").unwrap(); return; }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        });
        assert_eq!(run_web(&ctx, &p, &spec, "r").unwrap(), 7);
        watch.join().unwrap();
    }

    #[test]
    fn a_key_account_with_no_address_does_not_take_one_from_the_environment() {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        std::env::set_var("HRM_BIN_DSH", "dsh-test-bin");
        let dir = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap();
        let p = Profile { name: "ds-key-test".into(), label: None, harness: "dsh".into(), kind: Kind::ApiKey, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
        let target = crate::secrets::key_target(&p.name);
        crate::secrets::set_key(&target, "sk-test").unwrap();
        let own = Dsh.launch(&ctx, &p, &[]);
        let custom = Dsh.launch(&ctx, &Profile { base_url: Some("https://proxy.example".into()), ..p }, &[]);
        let _ = crate::secrets::delete_prefix(&target);
        assert!(own.unwrap().env_unset.iter().any(|k| k == "DEEPSEEK_BASE_URL"));
        assert!(custom.unwrap().env_set.iter().any(|(k, v)| k == "DEEPSEEK_BASE_URL" && v == "https://proxy.example"));
    }

    #[test]
    fn the_current_log_is_the_highest_format_version_in_its_folder() {
        assert_eq!(log_version("session.jsonl.zstd"), Some(0));
        assert_eq!(log_version("session.v4.jsonl"), Some(4));
        assert_eq!(log_version("session.1.jsonl"), None);
        assert_eq!(log_version("workspace.json"), None);
        let dir = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap();
        let p = Profile { name: "ds".into(), label: None, harness: "dsh".into(), kind: Kind::Subscription, email: None, main: false, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
        let s = Dsh.home(&ctx, &p).join("sessions").join("--D-work-app--").join("s-1");
        std::fs::create_dir_all(&s).unwrap();
        std::fs::write(s.join("session.jsonl.zstd"), zstd::encode_all(LOG.as_bytes(), 3).unwrap()).unwrap();
        std::fs::write(s.join("session.v4.jsonl.zstd"), zstd::encode_all(LOG.as_bytes(), 3).unwrap()).unwrap();
        let files = Dsh.session_files(&ctx, &p);
        assert_eq!(files.len(), 1);
        assert!(files[0].0.ends_with("session.v4.jsonl.zstd"));
        // compressed logs are read like any other
        assert_eq!(parse_session(&read_text(&files[0].0).unwrap(), "ds", &files[0].0, false).meta.id, "s-1");
    }

    #[test]
    fn a_launch_opens_the_web_ui_with_uploads_off_and_its_own_key() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap();
        let p = Profile { name: "ds".into(), label: None, harness: "dsh".into(), kind: Kind::Subscription, email: None, main: false, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
        std::env::set_var("HRM_BIN_DSH", "dsh-test-bin");
        let home = Dsh.home(&ctx, &p);
        let spec = Dsh.launch(&ctx, &p, &[]).unwrap();
        let privacy = home.join(PRIVACY_PATCH).display().to_string();
        assert_eq!(spec.args, vec!["--profile", "web", "--patch", privacy.as_str(), "--port", "0"]);
        assert!(std::fs::read_to_string(home.join(PRIVACY_PATCH)).unwrap().contains("\"session-log-deepseek\""));
        assert!(spec.env_set.iter().any(|(k, v)| k == "DSH_HOME" && v == &home.display().to_string()));
        assert!(spec.env_unset.iter().any(|k| k == "DEEPSEEK_API_KEY"), "the environment's key would outrank this account's own");
        // another profile and its arguments; a launcher command is passed on as it is
        let spec = Dsh.launch(&ctx, &p, &["headless".into(), "run the tests".into()]).unwrap();
        assert_eq!(&spec.args[..2], &["--profile", "headless"]);
        assert_eq!(spec.args.last().unwrap(), "run the tests");
        assert!(!spec.args.contains(&"--port".to_string()));
        assert_eq!(Dsh.launch(&ctx, &p, &["plugin".into(), "--profile".into(), "web".into(), "list".into()]).unwrap().args, vec!["plugin", "--profile", "web", "list"]);
        // MCP servers go only to a profile that mounts the manager
        std::fs::write(home.join(MCP_PATCH), "[]").unwrap();
        assert!(!Dsh.launch(&ctx, &p, &[]).unwrap().args.iter().any(|a| a.ends_with(MCP_PATCH)));
        std::fs::create_dir_all(home.join("profiles").join("web")).unwrap();
        std::fs::write(home.join("profiles").join("web").join("cordis.patch.yml"), "- id: mcp\n  name: '@deepseek-ai/dsh-mcp-manager'\n").unwrap();
        assert!(Dsh.launch(&ctx, &p, &[]).unwrap().args.iter().any(|a| a.ends_with(MCP_PATCH)));
        assert!(Dsh.launch(&ctx, &Profile { kind: Kind::Routed, ..p }, &[]).is_err());
    }

    #[test]
    fn the_balance_answer_reads_as_credits_in_its_currency() {
        let v = json!({"is_available": true, "balance_infos": [{"currency": "CNY", "total_balance": "110.00"}, {"currency": "USD", "total_balance": "12.50", "granted_balance": "0.00", "topped_up_balance": "12.50"}]});
        let c = balance_quota(&v, 5).credits.unwrap();
        assert_eq!((c.balance, c.currency.as_deref(), c.has_credits, c.fetched_at), (Some(12.5), Some("USD"), Some(true), Some(5)));
        let c = balance_quota(&json!({"is_available": false, "balance_infos": [{"currency": "CNY", "total_balance": "0.00"}]}), 5).credits.unwrap();
        assert_eq!((c.balance, c.currency.as_deref(), c.has_credits), (Some(0.0), Some("CNY"), Some(false)));
        assert_eq!(balance_quota(&json!({}), 5).credits.unwrap().balance, None);
    }

    #[cfg(unix)]
    #[test]
    fn a_session_is_open_while_its_writer_holds_the_lock() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!held(dir.path()), "no lock file: no writer");
        std::fs::write(dir.path().join("session.lock"), "").unwrap();
        assert!(!held(dir.path()));
        let w = std::fs::File::open(dir.path().join("session.lock")).unwrap();
        w.lock().unwrap();
        assert!(held(dir.path()));
        w.unlock().unwrap();
        assert!(!held(dir.path()));
    }

    #[test]
    fn mcp_servers_become_inserted_server_rows() {
        let s = |name: &str, transport: &str| crate::registry::McpServer { name: name.into(), transport: transport.into(), command: Some("npx".into()), args: vec!["-y".into(), "x".into()], url: Some("https://m.example/mcp".into()), ..Default::default() };
        let (a, b, c) = (s("gh", "stdio"), s("docs", "http"), s("old", "sse"));
        let (rows, skipped) = mcp_rows(&[&a, &b, &c]);
        assert_eq!(skipped, vec!["old".to_string()]);
        let ins = &rows[0]["insert"];
        assert_eq!(ins[0]["id"], "hrm-mcp-gh");
        assert_eq!(ins[0]["name"], "@deepseek-ai/dsh-mcp-manager/server");
        assert_eq!(ins[0]["config"]["transport"], "stdio");
        assert_eq!(ins[1]["config"]["transport"], "streamable-http");
        assert_eq!(ins[1]["config"]["serverName"], "docs");
        assert_eq!(mcp_rows(&[]).0, json!([]));
    }
}
