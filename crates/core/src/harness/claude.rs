//! Claude Code. Each profile is its own `CLAUDE_CONFIG_DIR`; logins stay where Claude Code keeps them.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Result};
use reqwest::blocking::Client;
use serde_json::Value;

use super::parse::*;
use super::{base_env, Harness, ItemPaths};
use crate::launch::{resolve_program, LaunchSpec};
use crate::model::*;
use crate::registry::{Kind, Profile};
use crate::util::{now_ms, read_json, truncate};
use crate::Ctx;

pub struct Claude;

/// Variables that would point Claude Code at another login or endpoint than the profile's: cleared at a launch, and
/// never mirrored from the main account's settings (`shared::sync_claude`).
pub(crate) const CONFLICTING: &[&str] = &[
    "CLAUDE_CONFIG_DIR", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "ANTHROPIC_MODEL",
    "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_OAUTH_TOKEN",
];
/// Set by a running Claude Code for its own children. Inherited (Harness Manager started from a Claude Code
/// terminal), they make the account a child of that session: transcripts off, its messaging token visible.
pub(crate) const SESSION_MARKERS: &[&str] = &[
    "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_CHILD_SESSION", "CLAUDE_CODE_SESSION_ID", "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_CODE_SESSION_ATTENDED", "CLAUDE_CODE_MESSAGING_SOCKET", "CLAUDE_CODE_MESSAGING_TOKEN", "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_SSE_PORT", "CLAUDE_PID", "CLAUDE_EFFORT", "CLAUDE_PLUGIN_DATA",
];

impl Claude {
    pub fn claude_json(&self, ctx: &Ctx, p: &Profile) -> PathBuf {
        if p.main { ctx.home.join(".claude.json") } else { self.home(ctx, p).join(".claude.json") }
    }

    fn creds(&self, ctx: &Ctx, p: &Profile) -> Option<Value> { read_json(&self.home(ctx, p).join(".credentials.json")) }

    /// The login and the cached limits out of `.claude.json`, read once per state of the file: it is megabytes of
    /// per-project history, and an account view asked for it twice.
    fn account_doc(&self, ctx: &Ctx, p: &Profile) -> Option<AccountDoc> {
        // shortcut: a rewrite that leaves the file's size and its time as they were is not seen; none is known, Claude Code replaces the file
        type Read = HashMap<PathBuf, ((Option<std::time::SystemTime>, u64), Option<AccountDoc>)>;
        static READ: std::sync::Mutex<Option<Read>> = std::sync::Mutex::new(None);
        let path = self.claude_json(ctx, p);
        let sig = std::fs::metadata(&path).ok().map(|m| (m.modified().ok(), m.len()))?;
        if let Some((s, doc)) = READ.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).get(&path) {
            if *s == sig { return doc.clone(); }
        }
        let doc = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<AccountDoc>(&t).ok());
        READ.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(path, (sig, doc.clone()));
        doc
    }
}

/// Claude Code renews its access token once it has less than this left.
const RENEWED_BEFORE_MS: i64 = 5 * 60_000;
/// How long after it ran out an open session is still expected to renew it by itself.
const SESSION_RENEWS_MS: i64 = 10 * 60_000;

/// Whether the access token runs out within `ms` from now; negative: ran out at least that long ago. A login without a date has.
fn expires_within(creds: &Value, ms: i64) -> bool { i64_at(creds, &["claudeAiOauth", "expiresAt"]) < now_ms() + ms }

/// The parts of `.claude.json` the account views read; the rest is skipped unparsed.
#[derive(Clone, Default, serde::Deserialize)]
struct AccountDoc {
    #[serde(default, rename = "oauthAccount")]
    account: Value,
    #[serde(default, rename = "cachedUsageUtilization")]
    usage: Value,
    #[serde(default, rename = "unusedLimitResetStatusCache")]
    unused_reset: Value,
}

impl AccountDoc {
    fn uuid(&self) -> Option<&str> { self.account["accountUuid"].as_str().filter(|id| !id.is_empty()) }

    fn matches(&self, cache: &Value) -> bool {
        self.uuid().is_some_and(|id| cache["accountUuid"].as_str() == Some(id))
    }

    fn unused_reset(&self) -> Option<UnusedReset> {
        let cache = &self.unused_reset;
        if !self.matches(cache) { return None; }
        let checked_at = cache["checkedAt"].as_i64()?;
        let valid_until = cache["validUntil"].as_i64()?;
        (checked_at > 0 && valid_until > checked_at).then_some(UnusedReset {
            holds_unused_reset: cache["holdsUnusedReset"].as_bool()?, checked_at, valid_until,
        })
    }
}

/// When Anthropic last refused an account's login (epoch ms).
fn rejected_key(p: &Profile) -> String { format!("login:refused:{}", p.name) }

impl Claude {

    /// Live limits from Anthropic, using the access token Claude Code saved on this computer. Opt-in.
    /// The token lasts about 8 hours; an expired one is renewed by Claude Code itself (`renew`):
    /// Harness Manager never refreshes, copies or stores it.
    pub fn live_quota(&self, ctx: &Ctx, p: &Profile) -> Result<Quota> {
        let account_uuid = self.account_doc(ctx, p).and_then(|doc| doc.uuid().map(str::to_owned));
        let mut creds = self.creds(ctx, p).ok_or_else(|| anyhow::anyhow!("not logged in"))?;
        if expires_within(&creds, 60_000) {
            // an open session renews it by itself around then: a second renewal beside it can sign the account out
            if !expires_within(&creds, -SESSION_RENEWS_MS) && crate::hooks::is_open(ctx, &p.name) {
                bail!("an open session of {} is about to renew its login; the limits are read after that, or in 10 minutes", p.name);
            }
            let renewed = self.renew(ctx, p, 60_000);
            creds = self.creds(ctx, p).ok_or_else(|| anyhow::anyhow!("not logged in"))?;
            if expires_within(&creds, 60_000) {
                bail!("Claude Code's login on this computer has expired and Claude Code could not renew it{}: start the account or log in again",
                    renewed.err().map(|e| format!(" ({e:#})")).unwrap_or_default());
            }
        }
        let token = str_at(&creds, &["claudeAiOauth", "accessToken"]).ok_or_else(|| anyhow::anyhow!("not logged in"))?;
        let url = crate::testenv::var("HRM_ANTHROPIC_USAGE_URL").unwrap_or_else(|| "https://api.anthropic.com/api/oauth/usage".into());
        // Use IPv4 for Anthropic's usage endpoint to avoid intermittent TLS resets over IPv6.
        let client = Client::builder()
            .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()?;
        let response = client.get(url)
            .bearer_auth(token)
            .header("anthropic-beta", "oauth-2025-04-20")
            .send();
        let r = response.map_err(|e| {
            if e.is_connect() || e.is_timeout() {
                crate::log::warn(&format!("Claude limits for {}: {:?}", p.name, e.without_url()));
                anyhow::anyhow!("Could not reach Anthropic to refresh Claude limits. Try again in a moment.")
            } else {
                e.without_url().into()
            }
        })?;
        // a refused login is gone (signed out or revoked elsewhere) though its dates look fine: `identity` says so until Claude Code saves a new one
        if r.status() == reqwest::StatusCode::UNAUTHORIZED {
            ctx.db.kv_set(&rejected_key(p), &now_ms().to_string())?;
            bail!("Anthropic refused this account's login: log in again");
        }
        let v: Value = r.error_for_status()?.json()?;
        let mut q = parse_utilization(&v, Some(now_ms()), "live");
        if let Some(c) = &mut q.credits {
            c.account_uuid = account_uuid.filter(|id| self.account_doc(ctx, p).is_some_and(|doc| doc.uuid() == Some(id)));
        }
        ctx.db.put_quota(&p.name, &q)?;
        if let Some(c) = &mut q.credits { c.account_uuid = None; }
        Ok(q)
    }

    /// Claude Code renews an expired access token with the saved refresh token when it starts: `-p /usage` is a local
    /// command (no model turn, nothing spent) and `--no-session-persistence` leaves no session behind.
    /// `claude auth status` only reports the login: it never renews the token. One renewal of an account at a time,
    /// and none when the one waited for left a login good for longer than `margin`.
    fn renew(&self, ctx: &Ctx, p: &Profile, margin: i64) -> Result<()> {
        let one = crate::util::NamedLock::take(&format!("claude-login-{}", &crate::util::sha256_hex(self.home(ctx, p).to_string_lossy().as_bytes())[..16]));
        if !one.held() { bail!("another Harness Manager process is renewing it"); }
        if !self.creds(ctx, p).is_some_and(|c| expires_within(&c, margin)) { return Ok(()); }
        let args = vec!["-p".to_string(), "/usage".into(), "--no-session-persistence".into()];
        let mut spec = self.launch(ctx, p, &args)?;
        spec.args = args;
        let mut c = spec.command();
        c.current_dir(ctx.quiet_dir()?).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
        let mut child = c.spawn()?;
        let start = std::time::Instant::now();
        while child.try_wait()?.is_none() {
            if start.elapsed() > std::time::Duration::from_secs(30) { let _ = child.kill(); bail!("no answer within 30 s"); }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Ok(())
    }

    /// Before a background job starts: a login that Claude Code would renew at once is renewed here first, so jobs
    /// started together find a fresh one instead of each renewing it.
    pub fn login_ready(&self, ctx: &Ctx, p: &Profile) {
        if p.kind != Kind::Subscription || !self.creds(ctx, p).is_some_and(|c| expires_within(&c, RENEWED_BEFORE_MS)) { return; }
        if let Err(e) = self.renew(ctx, p, RENEWED_BEFORE_MS) { crate::log::info(&format!("the login of {} was not renewed before its job: {e:#}", p.name)); }
    }

    /// The session files, and with `related_claude_subagents` the sub-agents' logs in `<id>/subagents/` beside them.
    fn session_files(&self, ctx: &Ctx, p: &Profile) -> Vec<(PathBuf, i64, u64)> {
        let mut out = vec![];
        let root = self.home(ctx, p).join("projects");
        let Ok(rd) = std::fs::read_dir(&root) else { return out };
        let push = |out: &mut Vec<_>, f: std::fs::DirEntry| if let Ok(m) = f.metadata() {
            let mtime = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
            out.push((f.path(), mtime, m.len()));
        };
        let jsonl = |p: &Path| p.extension().map(|e| e == "jsonl").unwrap_or(false);
        for d in rd.flatten() {
            if let Ok(files) = std::fs::read_dir(d.path()) {
                for f in files.flatten() {
                    let path = f.path();
                    if jsonl(&path) { push(&mut out, f); continue; }
                    if !ctx.settings.related_claude_subagents || !f.file_type().is_ok_and(|t| t.is_dir()) { continue; }
                    for s in std::fs::read_dir(path.join("subagents")).into_iter().flatten().flatten() {
                        if jsonl(&s.path()) && sub_agent(&s.path()).is_some() { push(&mut out, s); }
                    }
                }
            }
        }
        out
    }

    /// The sessions of `files` (each with its time and size), from their cached records where a file is as it was.
    fn scan(&self, ctx: &Ctx, p: &Profile, files: Vec<(PathBuf, i64, u64)>, cached: HashMap<String, (i64, i64, SessionMeta)>, since: i64) -> Result<Vec<SessionMeta>> {
        let mut out = vec![];
        let mut todo = vec![];
        for (f, mtime, len) in files {
            if mtime < since { continue; }
            let key = format!("claude|{}|{}", p.name, f.display());
            match cached.get(&key) {
                Some((m, l, meta)) if *m == mtime && *l == len as i64 => out.push(meta.clone()),
                // a session still being written: its last record now, the file parsed again in the background
                Some((_, _, meta)) if !parse_now() => {
                    out.push(stale(meta, mtime));
                    let name = p.name.clone();
                    refresh_session_later(ctx, key, f, mtime, len, move |f| crate::harness::parse::read_text(f).ok().map(|t| parse_session(&t, &name, f, false).meta));
                }
                _ => todo.push((f, mtime, len)),
            }
        }
        each_file_parallel_sig(&todo, |f, mtime, len| {
            let text = crate::harness::parse::read_text(f).ok()?;
            Some((mtime, len, parse_session(&text, &p.name, f, false).meta))
        }, |r| {
            let Some((mtime, len, meta)) = r.filter(|(_, _, m)| m.started_at != 0) else { return Ok(()) };
            ctx.db.put_session(&format!("claude|{}|{}", p.name, meta.source_path), &meta, mtime, len as i64)?;
            out.push(meta);
            Ok(())
        })?;
        Ok(out)
    }
}

pub fn plan_label(sub: Option<&str>, tier: Option<&str>, org_type: Option<&str>, seat: Option<&str>) -> Option<String> {
    let tier = tier.unwrap_or("");
    let sub = sub.or_else(|| org_type.map(|o| o.trim_start_matches("claude_"))).unwrap_or("");
    let seat = seat.map(|s| {
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    });
    let label = if tier.contains("20x") {
        "Max 20x".to_string()
    } else if tier.contains("5x") {
        "Max 5x".to_string()
    } else {
        match sub {
            "max" => "Max".into(),
            "pro" => "Pro".into(),
            "team" => seat.map(|s| format!("Team {s}")).unwrap_or_else(|| "Team".into()),
            "enterprise" => "Enterprise".into(),
            "" => return None,
            other => other.to_string(),
        }
    };
    Some(label)
}

/// Claude's usage document (`cachedUsageUtilization.utilization`, or the live endpoint) to tiers.
pub fn parse_utilization(v: &Value, fetched_at: Option<i64>, source: &str) -> Quota {
    let mut tiers = vec![];
    let mut add = |id: String, label: String, w: &Value| {
        if w.is_null() || w.get("utilization").is_none() || tiers.iter().any(|t: &QuotaTier| t.id == id) {
            return;
        }
        tiers.push(QuotaTier {
            id,
            label,
            used: w.get("utilization").and_then(|u| u.as_f64()).unwrap_or(0.0),
            resets_at: w.get("resets_at").and_then(|r| r.as_str()).map(ts_ms).filter(|t| *t > 0),
        });
    };
    add("session".into(), "5-hour session".into(), &v["five_hour"]);
    add("week".into(), "Week".into(), &v["seven_day"]);
    add("week:opus".into(), "Week · Opus".into(), &v["seven_day_opus"]);
    add("week:sonnet".into(), "Week · Sonnet".into(), &v["seven_day_sonnet"]);
    if let Some(limits) = v.get("limits").and_then(|l| l.as_array()) {
        for l in limits {
            if l["kind"] == "weekly_scoped" {
                if let Some(name) = str_at(l, &["scope", "model", "display_name"]) {
                    let w = serde_json::json!({"utilization": l["percent"], "resets_at": l["resets_at"]});
                    add(format!("week:{}", name.to_lowercase()), format!("Week · {name}"), &w);
                }
            }
        }
    }
    let credits = v["extra_usage"]["is_enabled"].as_bool().map(|enabled| UsageCredits {
        enabled: Some(enabled), fetched_at, source: source.into(), ..Default::default()
    });
    Quota { tiers, fetched_at, source: source.into(), credits, ..Default::default() }
}

impl Harness for Claude {
    fn id(&self) -> &'static str { "claude" }
    fn label(&self) -> &'static str { "Claude Code" }
    fn messaging(&self) -> Option<&'static dyn crate::mail::Messaging> { Some(&crate::mail::claude::Claude) }
    fn caps(&self) -> Caps {
        Caps { parallel_accounts: true, api_key: true, quota: true, usage: true, sessions: true, mcp: true, skills: true, prompts: true, routable: true }
    }
    fn binary(&self) -> &'static str { "claude" }
    fn default_home(&self, ctx: &Ctx) -> PathBuf { ctx.home.join(".claude") }
    fn dir_prefix(&self) -> &'static str { "claude" }

    fn prepare(&self, ctx: &Ctx, p: &Profile) -> Result<()> {
        let home = self.home(ctx, p);
        std::fs::create_dir_all(&home)?;
        if !p.main {
            // the mirror is a convenience: when it fails the account starts with the settings it has
            if let Err(e) = crate::shared::sync_claude(&self.default_home(ctx), &ctx.home.join(".claude.json"), &home) {
                crate::log::warn(&format!("{}: the main account's settings were not mirrored: {e:#}", p.name));
            }
        }
        if p.kind == Kind::ApiKey {
            if let Some(key) = crate::secrets::get_key(&crate::secrets::key_target(&p.name)) {
                crate::shared::approve_claude_key(&self.claude_json(ctx, p), &key)?;
            }
        }
        Ok(())
    }

    fn launch(&self, ctx: &Ctx, p: &Profile, args: &[String]) -> Result<LaunchSpec> {
        let mut spec = LaunchSpec { program: resolve_program(self.id(), self.binary())?, args: args.to_vec(), ..Default::default() };
        // Top-level commands from `claude --help`, including aliases and older CLI commands.
        let subcommand = matches!(args.first().map(String::as_str), Some(
            "agents" | "attach" | "auth" | "auto-mode" | "config" | "doctor" | "gateway" | "import" |
            "install" | "kill" | "logs" | "mcp" | "migrate-installer" | "plugin" | "plugins" | "purge" |
            "respawn" | "rm" | "setup-token" | "stop" | "ultrareview" | "update" | "upgrade"
        ));
        if !subcommand {
            // the hooks, and with them the mailbox for agents (mail/claude.rs)
            match crate::mail::Messaging::attach(&crate::mail::claude::Claude, ctx, p, args) {
                Ok(ours) => { spec.args.splice(0..0, ours); }
                Err(e) => crate::log::warn(&format!("{}: Claude Code hooks were skipped: {e:#}", p.name)),
            }
        }
        spec.env_unset = CONFLICTING.iter().chain(SESSION_MARKERS).map(|s| s.to_string()).collect();
        base_env(ctx, &mut spec);
        if !p.main {
            spec.env_set.push(("CLAUDE_CONFIG_DIR".into(), self.home(ctx, p).display().to_string()));
        }
        match p.kind {
            // last: `--remote-control [name]` would take a prompt after it as the session's name
            Kind::Subscription if !subcommand => {
                // first, before a prompt; a start that names --chrome or --no-chrome itself keeps its own choice
                if p.chrome && !args.iter().any(|a| a == "--chrome" || a == "--no-chrome") { spec.args.insert(0, "--chrome".into()); }
                if p.remote_control { spec.args.push("--remote-control".into()); }
            }
            Kind::Subscription => {}
            Kind::ApiKey if !p.own_route() => {
                let key = crate::secrets::get_key(&crate::secrets::key_target(&p.name))
                    .ok_or_else(|| anyhow::anyhow!("no API key saved for '{}'. Run `hrm key set {}`.", p.name, p.name))?;
                spec.env_set.push(("ANTHROPIC_API_KEY".into(), key));
                if let Some(u) = &p.base_url { spec.env_set.push(("ANTHROPIC_BASE_URL".into(), u.clone())); }
                if let Some(m) = &p.model { spec.env_set.push(("ANTHROPIC_MODEL".into(), m.clone())); }
            }
            // routed, or an API key that goes through the router by itself: the router holds the key
            Kind::Routed | Kind::ApiKey => {
                let (url, token) = crate::service::router_endpoint(ctx, p)?;
                spec.env_set.push(("ANTHROPIC_BASE_URL".into(), url));
                spec.env_set.push(("ANTHROPIC_AUTH_TOKEN".into(), token));
                // a model Claude Code does not know is taken to have a million tokens of context: the endpoint's own number, when it gives one
                let (model, window) = crate::service::launch_model(ctx, p);
                if let Some(n) = window { spec.env_set.push(("CLAUDE_CODE_MAX_CONTEXT_TOKENS".into(), n.to_string())); }
                if let Some(m) = model { spec.env_set.push(("ANTHROPIC_MODEL".into(), m)); }
            }
        }
        Ok(spec)
    }

    fn login(&self, ctx: &Ctx, p: &Profile) -> Result<LaunchSpec> {
        if p.kind != Kind::Subscription {
            bail!("'{}' uses an API key; save it with `hrm key set {}`", p.name, p.name);
        }
        let mut args = vec!["auth".into(), "login".into(), "--claudeai".into()];
        if let Some(e) = &p.email {
            args.push("--email".into());
            args.push(e.clone());
        }
        let mut spec = self.launch(ctx, p, &args)?;
        spec.args = args;
        Ok(spec)
    }

    fn identity(&self, ctx: &Ctx, p: &Profile) -> Identity {
        if p.kind != Kind::Subscription {
            let has = crate::secrets::get_key(&crate::secrets::key_target(&p.name)).is_some() || p.kind == Kind::Routed;
            return Identity { logged_in: has, plan: Some(if p.kind == Kind::Routed { "Routed".into() } else { "API key".into() }), ..Default::default() };
        }
        let acc = &self.account_doc(ctx, p).unwrap_or_default().account;
        let creds = self.creds(ctx, p).unwrap_or(Value::Null);
        let oauth = &creds["claudeAiOauth"];
        let logged_in = oauth.get("accessToken").is_some() || (cfg!(target_os = "macos") && acc.is_object());
        let refresh_exp = oauth.get("refreshTokenExpiresAt").and_then(|v| v.as_i64());
        // refused by Anthropic after the login was saved: a new login (or Claude Code's own refresh) rewrites the file
        let saved = std::fs::metadata(self.home(ctx, p).join(".credentials.json")).and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
        let refused = ctx.db.kv_get(&rejected_key(p)).ok().flatten().and_then(|v| v.parse::<i64>().ok()).is_some_and(|t| t > saved);
        Identity {
            logged_in,
            email: str_at(acc, &["emailAddress"]).map(String::from),
            name: str_at(acc, &["displayName"]).map(String::from),
            org: str_at(acc, &["organizationName"]).map(String::from),
            role: str_at(acc, &["organizationRole"]).map(String::from),
            plan: plan_label(str_at(oauth, &["subscriptionType"]), str_at(oauth, &["rateLimitTier"]).or(str_at(acc, &["organizationRateLimitTier"])),
                str_at(acc, &["organizationType"]), str_at(acc, &["seatTier"])),
            needs_login: logged_in && (refused || refresh_exp.map(|t| t < now_ms()).unwrap_or(false)),
        }
    }

    fn quota(&self, ctx: &Ctx, p: &Profile) -> Option<Quota> {
        if p.kind != Kind::Subscription {
            return None;
        }
        let doc = self.account_doc(ctx, p)?;
        let cache = &doc.usage;
        let mut q = if doc.matches(cache) {
            Some(parse_utilization(&cache["utilization"], cache["fetchedAtMs"].as_i64(), "claude-code"))
        } else {
            None
        };
        if let Ok(Some(mut live)) = ctx.db.get_quota(&p.name) {
            if live.fetched_at > q.as_ref().and_then(|q| q.fetched_at) {
                if let Some(c) = &mut live.credits {
                    if c.account_uuid.take().as_deref().is_none_or(|id| doc.uuid() != Some(id)) { live.credits = None; }
                }
                q = Some(live);
            }
        }
        if let Some(reset) = doc.unused_reset() {
            q.get_or_insert_with(|| Quota { source: "claude-reset".into(), ..Default::default() }).unused_reset = Some(reset);
        }
        q
    }

    fn import_usage(&self, ctx: &Ctx, p: &Profile) -> Result<usize> {
        let mut files = vec![];
        crate::util::walk_files_sig(&self.home(ctx, p).join("projects"), &|f: &Path| f.extension().map(|e| e == "jsonl").unwrap_or(false), &mut files);
        let mut stored = 0;
        let prices = crate::pricing::load(ctx);
        // every cursor of the account in one query, and each file's size and time from the directory listing:
        // a file that did not change is never opened (opening 8,000 files was most of a refresh)
        let cursors = ctx.db.cursors_for(&p.name)?;
        each_file_parallel_sig(&files, |f, mtime, len| {
            let mut rows = vec![];
            // reply timing: each part of an answer is logged when it completes, under one message id; the request
            // went out at the last user line (prompt or tool result). shortcut: an answer cut by a refresh mid-reply
            // has no start in the second read and shows no timing.
            let (mut sent, mut parts): (i64, std::collections::HashMap<String, (i64, i64, i64)>) = (0, Default::default());
            let cursor = for_new_lines_sig(&p.name, f, mtime, len, cursors.get(&f.display().to_string()).cloned(), |line| {
                if !line.contains("\"usage\"") {
                    if line.contains("\"type\":\"user\"") { sent = crate::harness::parse::line_ts(line).unwrap_or(sent); }
                    return;
                }
                let Ok(v) = serde_json::from_str::<Value>(line) else { return };
                if v["type"] != "assistant" { return; }
                let m = &v["message"];
                let model = m["model"].as_str().unwrap_or("");
                if model.is_empty() || model.starts_with('<') { return; }
                let Some(id) = m["id"].as_str().or(v["requestId"].as_str()) else { return };
                let ts = ts_ms(v["timestamp"].as_str().unwrap_or(""));
                let e = parts.entry(id.to_string()).or_insert((sent, ts, ts));
                e.2 = e.2.max(ts);
                let (start, first, last) = *e;
                let u = &m["usage"];
                rows.push(UsageRow {
                    request_id: format!("claude:{id}"),
                    profile: p.name.clone(),
                    harness: "claude".into(),
                    // every part carries the answer's first time, so the copies compare on output alone
                    ts: first,
                    model: model.into(),
                    project: v["cwd"].as_str().unwrap_or("").into(),
                    // a sub-agent's line names its parent's session and its own agent: its spend is the sub-agent's
                    // session's (`<parent id>.agent-<agentId>`, as the index lists it), not the parent's (KL-11)
                    session_id: match v["agentId"].as_str().filter(|a| v["isSidechain"] == true && !a.is_empty()) {
                        Some(a) => format!("{}.agent-{a}", v["sessionId"].as_str().unwrap_or("")),
                        None => v["sessionId"].as_str().unwrap_or("").into(),
                    },
                    input: u["input_tokens"].as_i64().unwrap_or(0),
                    output: u["output_tokens"].as_i64().unwrap_or(0),
                    cache_read: u["cache_read_input_tokens"].as_i64().unwrap_or(0),
                    cache_write: u["cache_creation_input_tokens"].as_i64().unwrap_or(0),
                    ttft_ms: (start > 0 && start <= first).then(|| first - start),
                    gen_ms: (start > 0 && last > first).then(|| last - first),
                });
            })?;
            Ok((rows, cursor))
        }, |r: Result<(Vec<UsageRow>, Option<crate::harness::parse::NewCursor>)>| {
            match r {
                Ok((rows, cursor)) => {
                    // a sub-agent's request stored before under its parent's id (an earlier version) is filed under its own;
                    // only the session id moves, so the account, project and day totals stay as they are
                    if rows.iter().any(|r| r.session_id.contains(".agent-")) { ctx.db.with(|c| {
                        for r in rows.iter().filter(|r| r.session_id.contains(".agent-")) {
                            c.prepare_cached("update usage set session_id = ?1 where request_id = ?2 and session_id <> ?1")?.execute(rusqlite::params![r.session_id, r.request_id])?;
                        }
                        Ok(())
                    })?; }
                    stored += ctx.db.insert_usage(&rows, &prices)?;
                    if let Some(c) = cursor { c.save(ctx)?; }
                }
                // one unreadable file (locked by another program) does not stop the rest; it is read next time
                Err(e) => crate::log::warn(&format!("usage import for {}: {e:#}", p.name)),
            }
            Ok(())
        })?;
        Ok(stored)
    }

    fn session_dirs(&self, ctx: &Ctx, p: &Profile) -> Vec<PathBuf> { vec![self.home(ctx, p).join("projects")].into_iter().filter(|d| d.is_dir()).collect() }

    fn sessions(&self, ctx: &Ctx, p: &Profile, since: i64) -> Result<Vec<SessionMeta>> {
        self.scan(ctx, p, self.session_files(ctx, p), ctx.db.sessions_cached_for(&format!("claude|{}|", p.name))?, since)
    }

    fn sessions_in(&self, ctx: &Ctx, p: &Profile, files: &[PathBuf]) -> Option<Result<Vec<SessionMeta>>> {
        // a session's file sits in a folder of `projects`; what lies deeper is none (tool results), but a sub-agent's log
        // at `<folder>/<id>/subagents/` is one of its own while `related_claude_subagents` is on
        let root = self.home(ctx, p).join("projects");
        let subs = ctx.settings.related_claude_subagents;
        let keep = |f: &Path| f.extension().map(|e| e == "jsonl").unwrap_or(false)
            && (f.parent().and_then(|d| d.parent()) == Some(root.as_path()) || (subs && sub_agent(f).is_some() && f.ancestors().nth(4) == Some(root.as_path())));
        changed(ctx, "claude", &p.name, files, keep).transpose().map(|r| r.and_then(|(files, cached)| self.scan(ctx, p, files, cached, 0)))
    }

    fn transcript(&self, _ctx: &Ctx, p: &Profile, s: &SessionMeta) -> Result<Transcript> {
        let path = PathBuf::from(&s.source_path);
        read_session(&path, &p.name)
    }

    fn resume_args(&self, id: &str) -> Vec<String> { vec!["--resume".into(), id.into()] }

    /// One copy under `projects/<this clone's folder, encoded>/<id>.jsonl` (reused when there), resumed by its
    /// path as a fork, so neither the copy nor the original is written.
    fn materialize(&self, ctx: &Ctx, p: &Profile, local_root: &Path, t: &crate::transcripts::FetchedTranscript) -> Result<crate::transcripts::Materialized> {
        // the id came from another computer and names the copy
        if !crate::util::safe_name(&t.id) { bail!("this session's id cannot be used as a file name here"); }
        let dest = self.home(ctx, p).join("projects").join(project_dir_name(local_root)).join(format!("{}.jsonl", t.id));
        crate::transcripts::place(&t.path, &dest, t.replace)?;
        Ok(crate::transcripts::Materialized { launch_args: vec!["--resume".into(), dest.display().to_string(), "--fork-session".into()], cwd: local_root.to_path_buf(),
            note: "Claude Code opens a new session that continues from the transcript; the copy and the original stay as they are.".into() })
    }
    fn resumes_elsewhere(&self) -> bool { true }

    fn running(&self, ctx: &Ctx, p: &Profile) -> Vec<RunningConsole> {
        let dir = self.home(ctx, p).join("sessions");
        let Ok(rd) = std::fs::read_dir(&dir) else { return vec![] };
        let mut out = vec![];
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().map(|x| x != "json").unwrap_or(true) { continue; }
            let Some(pid) = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u32>().ok()) else { continue };
            if !crate::procs::alive(pid) { continue; }
            let v = read_json(&path).unwrap_or(Value::Null);
            // Claude Code 2.1 writes startedAt (ms) and procStart; older versions procStartFt (FILETIME, 100 ns since 1601
            // on Windows; elsewhere the system's own count, which says nothing in ms)
            let ft = v["procStart"].as_str().or(v["procStartFt"].as_str()).and_then(|s| s.parse::<i64>().ok()).filter(|_| cfg!(windows)).map(|ft| ft / 10_000 - 11_644_473_600_000);
            // the pid now belongs to another program: one started at another time, or after the file was written
            let reused = match (ft, v["startedAt"].as_i64(), crate::procs::start_ms(pid)) {
                (Some(f), _, Some(real)) => (f - real).abs() > 2_000,
                (None, Some(at), Some(real)) => real > at + 5_000,
                _ => false,
            };
            if reused { continue; }
            let started = v["startedAt"].as_i64().or(ft);
            let cwd = v["cwd"].as_str().map(String::from).or_else(|| crate::procs::cwd_of(pid));
            let session_id = v["sessionId"].as_str().filter(|s| !s.is_empty()).map(String::from);
            out.push(RunningConsole { pid, started_at: started, cwd, session_id });
        }
        out
    }

    fn item_paths(&self, ctx: &Ctx, p: &Profile) -> ItemPaths {
        let home = self.home(ctx, p);
        ItemPaths { mcp: Some((self.claude_json(ctx, p), "claude-json")), skills: Some(home.join("skills")), prompt: Some(home.join("CLAUDE.md")) }
    }
}

/// The folder Claude Code keeps a working directory's sessions in: every character that is not a letter or
/// digit becomes `-` (`C:\Users\sam\src\my.app` is `C--Users-sam-src-my-app`, `/home/sam` is `-home-sam`).
pub fn project_dir_name(cwd: &Path) -> String {
    cwd.display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// A sub-agent's log, `<parent id>/subagents/agent-<agentId>.jsonl`: (the parent session's id, `agent-<agentId>`).
pub fn sub_agent(path: &Path) -> Option<(String, String)> {
    let stem = path.file_stem()?.to_str().filter(|s| s.starts_with("agent-"))?;
    let dir = path.parent().filter(|d| d.file_name().is_some_and(|n| n == "subagents"))?;
    Some((dir.parent()?.file_name()?.to_str()?.to_string(), stem.to_string()))
}

/// Parse a Claude Code session log. `full` also builds the turns (the reading view needs them; the list does not).
/// A sub-agent's log is a session of its own: `<parent id>.agent-<agentId>` (a plain name, as the journal's keys
/// need), every line of it (all are its sidechain), tied to its parent with the type and task its `.meta.json` gives.
pub fn parse_session(text: &str, profile: &str, path: &Path, full: bool) -> Transcript {
    let mut p = Parser::new(profile, path, full);
    for line in text.lines() { p.line(line); }
    p.done()
}

/// The logs of the sessions that are open, read on from where they were left (`Followed`).
static FOLLOWED: crate::harness::parse::Followed<Parser> = crate::harness::parse::Followed::new();

/// A session's log with its turns; one read before that only grew is read on from there.
pub fn read_session(path: &Path, profile: &str) -> Result<Transcript> {
    if crate::harness::parse::is_zst(path) { return Ok(parse_session(&crate::harness::parse::read_text(path)?, profile, path, true)); }
    FOLLOWED.read(path, profile, || Ok(Parser::new(profile, path, true))).map(|(t, _)| t)
}

/// A session's log as far as it was read.
#[derive(Clone)]
struct Parser {
    meta: SessionMeta,
    side: bool,
    full: bool,
    turns: Vec<Turn>,
    tool_index: HashMap<String, (usize, usize, i64)>,
    seen_usage: HashSet<String>,
    title: String,
    /// The name given with /rename (or Harness Manager's Rename), over the title Claude Code made up.
    custom: String,
    first_prompt: String,
}

impl Parser {
    fn new(profile: &str, path: &Path, full: bool) -> Parser {
        let sub = sub_agent(path);
        let mut meta = SessionMeta {
            harness: "claude".into(),
            profile: profile.into(),
            id: match &sub { Some((parent, agent)) => format!("{parent}.{agent}"), None => path.file_stem().and_then(|s| s.to_str()).unwrap_or("").into() },
            source_path: path.display().to_string(),
            ..Default::default()
        };
        if let Some((parent, _)) = &sub {
            let m = read_json(&path.with_extension("meta.json")).unwrap_or(Value::Null);
            let s = |k: &str| m[k].as_str().filter(|s| !s.is_empty()).map(String::from);
            meta.link = Some(Link { label: s("agentType"), task: s("description"), depth: m["spawnDepth"].as_u64().unwrap_or(1) as u32, tool_use_id: s("toolUseId"), ..Link::new("subagent", "tool", format!("claude/{profile}/{parent}")) });
        }
        let side = sub.is_some();
        Parser { meta, side, full, turns: vec![], tool_index: HashMap::new(), seen_usage: HashSet::new(), title: String::new(), custom: String::new(), first_prompt: String::new() }
    }
}

impl crate::harness::parse::LogParser for Parser {
    fn line(&mut self, line: &str) -> bool {
        let Parser { meta, side, full, turns, tool_index, seen_usage, title, custom, first_prompt } = self;
        let (side, full) = (*side, *full);
        let Ok(v) = serde_json::from_str::<Value>(line) else { return true };
        let ts = v["timestamp"].as_str().map(ts_ms).unwrap_or(0);
        if ts > 0 {
            if meta.started_at == 0 { meta.started_at = ts; }
            meta.last_active_at = meta.last_active_at.max(ts);
        }
        if meta.cwd.is_empty() {
            if let Some(c) = v["cwd"].as_str() { meta.cwd = c.into(); }
        }
        match v["type"].as_str().unwrap_or("") {
            "custom-title" => if let Some(t) = v["customTitle"].as_str().filter(|t| !t.trim().is_empty()) { *custom = t.into() },
            "ai-title" => if let Some(t) = v["aiTitle"].as_str() { *title = t.into() },
            "summary" => if title.is_empty() { if let Some(t) = v["summary"].as_str() { *title = t.into() } },
            "user" if side || v["isSidechain"] != true => {
                meta.messages += 1;
                let content = &v["message"]["content"];
                let results: Vec<&Value> = content.as_array().map(|a| a.iter().filter(|b| b["type"] == "tool_result").collect()).unwrap_or_default();
                if !results.is_empty() {
                    meta.failed += results.iter().filter(|r| r["is_error"] == true).count() as u32;
                    if !full { return true; }
                    for r in results {
                        let id = r["tool_use_id"].as_str().unwrap_or("");
                        let Some(&(ti, si, started)) = tool_index.get(id) else { continue };
                        let out = content_text(&r["content"]);
                        let step = &mut turns[ti].steps[si];
                        let is_err = r["is_error"] == true;
                        step.status = if is_err { "error".into() } else { "ok".into() };
                        if is_err { step.error = truncate(&out.replace('\n', " "), 200); }
                        if !is_err { step.result = summarize_output(&out); }
                        if ts > 0 && started > 0 { step.duration_ms = Some(ts - started); }
                        let tur = &v["toolUseResult"];
                        if let Some(hunks) = tur["structuredPatch"].as_array() {
                            let mut diff = String::new();
                            for h in hunks {
                                diff.push_str(&format!("@@ -{},{} +{},{} @@\n", h["oldStart"], h["oldLines"], h["newStart"], h["newLines"]));
                                for l in h["lines"].as_array().into_iter().flatten() {
                                    diff.push_str(l.as_str().unwrap_or(""));
                                    diff.push('\n');
                                }
                            }
                            let (a, d) = diff_counts(&diff);
                            step.change = Some(Change { path: tur["filePath"].as_str().unwrap_or(&step.input).into(), added: a, removed: d, diff });
                        } else if tur["type"] == "create" {
                            let body = tur["content"].as_str().unwrap_or("");
                            let diff: String = body.lines().map(|l| format!("+{l}\n")).collect();
                            step.change = Some(Change { path: tur["filePath"].as_str().unwrap_or(&step.input).into(), added: body.lines().count() as u32, removed: 0, diff });
                        }
                        if let Some(c) = &step.change { step.result = format!("+{} −{}", c.added, c.removed); }
                    }
                    return true;
                }
                if v["isMeta"] == true { return true; }
                let raw = content_text(content);
                let Some(prompt) = clean_prompt(&raw) else { return true };
                meta.prompts += 1;
                if first_prompt.is_empty() { *first_prompt = prompt.clone(); }
                if full { turns.push(Turn { prompt, prompt_at: ts, ..Default::default() }); }
            }
            "assistant" if side || v["isSidechain"] != true => {
                meta.messages += 1;
                let m = &v["message"];
                if let Some(model) = m["model"].as_str() {
                    if !model.starts_with('<') { meta.model = model.into(); }
                }
                if let Some(id) = m["id"].as_str() {
                    if seen_usage.insert(id.to_string()) {
                        meta.tokens += m["usage"]["input_tokens"].as_i64().unwrap_or(0) + m["usage"]["output_tokens"].as_i64().unwrap_or(0);
                    }
                }
                for b in m["content"].as_array().into_iter().flatten() {
                    if b["type"] == "tool_use" { meta.tool_calls += 1; }
                    if !full { continue; }
                    if turns.is_empty() { turns.push(Turn { prompt_at: ts, ..Default::default() }); }
                    let ti = turns.len() - 1;
                    let turn = &mut turns[ti];
                    turn.answer_at = ts;
                    if turn.model.is_empty() { turn.model = meta.model.clone(); }
                    match b["type"].as_str().unwrap_or("") {
                        "text" => {
                            let t = b["text"].as_str().unwrap_or("").trim();
                            if !t.is_empty() { turn.say(t.into()); }
                        }
                        "thinking" | "redacted_thinking" => turn.steps.push(Step { kind: "thinking".into(), ..Default::default() }),
                        "tool_use" => {
                            let tool = b["name"].as_str().unwrap_or("tool").to_string();
                            let input = summarize_input(&tool, &b["input"]);
                            let mut step = Step { kind: "tool".into(), tool: tool.clone(), input, id: b["id"].as_str().unwrap_or("").into(), ..Default::default() };
                            if matches!(tool.as_str(), "Edit" | "MultiEdit") {
                                // the result carries the real patch; until then show the requested edit
                                let old = b["input"]["old_string"].as_str().unwrap_or("");
                                let new = b["input"]["new_string"].as_str().unwrap_or("");
                                let diff: String = old.lines().map(|l| format!("-{l}\n")).chain(new.lines().map(|l| format!("+{l}\n"))).collect();
                                let (a, d) = diff_counts(&diff);
                                step.change = Some(Change { path: step.input.clone(), added: a, removed: d, diff });
                            }
                            turn.steps.push(step);
                            if let Some(id) = b["id"].as_str() { tool_index.insert(id.into(), (ti, turn.steps.len() - 1, ts)); }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        true
    }

    fn done(self) -> Transcript {
        let Parser { mut meta, turns, title, custom, first_prompt, .. } = self;
        let task = meta.link.as_ref().and_then(|l| l.task.clone());
        meta.title = if !custom.is_empty() { custom } else if !title.is_empty() { title } else { task.unwrap_or_else(|| truncate(&first_prompt, 80)) };
        Transcript { meta, turns }
    }
}

/// The prompt as the user typed it: slash commands shown as `/name args`, harness-injected text skipped.
fn clean_prompt(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() || t.starts_with("<local-command") || t.starts_with("<system-reminder>") || t.starts_with("Caveat:") {
        return None;
    }
    if t.starts_with("<command-") {
        let grab = |tag: &str| t.split(&format!("<{tag}>")).nth(1).and_then(|s| s.split(&format!("</{tag}>")).next()).map(|s| s.trim().to_string());
        let name = grab("command-name")?;
        let args = grab("command-args").unwrap_or_default();
        return Some(if args.is_empty() { name } else { format!("{name} {args}") });
    }
    if t.starts_with('[') && t.contains("Request interrupted") {
        return None;
    }
    Some(t.to_string())
}

#[cfg(test)]
mod account_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_given_with_rename_is_the_title_whatever_claude_code_titled_it_after() {
        let line = |v: Value| v.to_string() + "\n";
        let named = line(json!({"type": "custom-title", "customTitle": "Mine", "sessionId": "s"}));
        let ai = line(json!({"type": "ai-title", "aiTitle": "Made up", "sessionId": "s"}));
        let title = |text: &str| parse_session(text, "p", Path::new("s.jsonl"), false).meta.title;
        assert_eq!(title(&format!("{named}{ai}")), "Mine");
        assert_eq!(title(&format!("{ai}{named}")), "Mine");
        assert_eq!(title(&format!("{ai}{named}{}", line(json!({"type": "custom-title", "customTitle": "Renamed", "sessionId": "s"})))), "Renamed", "the last name holds");
        assert_eq!(title(&ai), "Made up");
    }

    #[test]
    fn a_log_that_grew_is_read_on_from_where_it_was_left_and_reads_as_the_whole_would() {
        use std::io::Write;
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("s1.jsonl");
        let line = |v: Value| v.to_string() + "\n";
        let ask = |n: usize| line(json!({"type": "user", "timestamp": "2026-11-05T10:00:00.000Z", "message": {"role": "user", "content": format!("prompt {n}")}}));
        let call = |n: usize| line(json!({"type": "assistant", "timestamp": "2026-11-05T10:00:01.000Z", "message": {"id": format!("m{n}"), "model": "claude-opus-5-5", "usage": {"input_tokens": 10, "output_tokens": 5}, "content": [{"type": "tool_use", "id": format!("t{n}"), "name": "Bash", "input": {"command": "ls"}}]}}));
        let result = |n: usize| line(json!({"type": "user", "timestamp": "2026-11-05T10:00:02.000Z", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": format!("t{n}"), "content": "café"}]}}));
        let logs = crate::harness::parse::Followed::<Parser>::new();
        let read = || logs.read(&f, "p", || Ok(Parser::new("p", &f, true))).unwrap();
        let same = |got: &Transcript| assert_eq!(serde_json::to_value(got).unwrap(), serde_json::to_value(parse_session(&crate::harness::parse::read_text(&f).unwrap(), "p", &f, true)).unwrap());
        let add = |s: &str| std::fs::OpenOptions::new().append(true).open(&f).unwrap().write_all(s.as_bytes()).unwrap();
        let first: String = (0..50).map(|n| ask(n) + &call(n) + &result(n)).collect::<String>() + &ask(50) + &call(50);
        std::fs::write(&f, &first).unwrap();
        let (got, n) = read();
        same(&got);
        assert_eq!(n, first.len() as u64);
        // the result of a step read before, then a line still being written: the new bytes alone are read
        let half = ask(51);
        add(&result(50)); add(&half[..20]);
        let (got, n) = read();
        same(&got);
        assert_eq!((n, got.turns[50].steps[0].status.as_str(), got.turns.len()), ((result(50).len() + 20) as u64, "ok", 51));
        add(&half[20..]);
        let (got, n) = read();
        same(&got);
        assert_eq!((n, got.turns.len()), (half.len() as u64, 52), "the half line is read again, whole");
        assert_eq!(read().1, 0, "nothing new, nothing read");
        // written anew, shorter or longer: read from its start
        for s in [ask(7), (100..300).map(ask).collect::<String>()] {
            std::fs::write(&f, &s).unwrap();
            let (got, n) = read();
            same(&got);
            assert_eq!(n, s.len() as u64);
        }
    }

    #[test]
    fn usage_credit_status_comes_only_from_an_explicit_usage_boolean() {
        let parse = |v| parse_utilization(&v, Some(42), "claude-code").credits;
        for enabled in [true, false] {
            let c = parse(json!({"extra_usage":{"is_enabled":enabled,"used_credits":82,"monthly_limit":500}})).unwrap();
            assert_eq!((c.enabled, c.balance, c.fetched_at, c.source.as_str()), (Some(enabled), None, Some(42), "claude-code"));
        }
        for payload in [json!({}), json!({"extra_usage":null}), json!({"extra_usage":{"is_enabled":"false"}})] {
            assert!(parse(payload).is_none());
        }
    }

    #[test]
    fn the_unused_reset_flag_requires_a_matching_account_and_valid_times() {
        let read = |uuid, holds, checked, valid| AccountDoc {
            account: json!({"accountUuid":"correct"}),
            unused_reset: json!({"accountUuid":uuid,"holdsUnusedReset":holds,"checkedAt":checked,"validUntil":valid}),
            ..Default::default()
        }.unused_reset();
        let r = read("correct", json!(true), 50, 100).unwrap();
        assert!(r.holds_unused_reset && r.is_fresh(99));
        assert!(!r.is_fresh(100) && !r.is_fresh(49), "stale or future-dated readings cannot imply current availability");
        assert!(!read("correct", json!(false), 50, 100).unwrap().holds_unused_reset);
        assert!(read("wrong", json!(true), 50, 100).is_none());
        assert!(read("correct", json!(null), 50, 100).is_none());
        assert!(read("correct", json!("true"), 50, 100).is_none());
        assert!(read("correct", json!(true), 100, 100).is_none());
        assert!(AccountDoc::default().unused_reset().is_none());
    }

    #[test]
    fn the_login_and_the_cached_limits_follow_the_account_file_as_it_changes() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let p = Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
        let file = Claude.claude_json(&ctx, &p);
        let doc = |uuid: &str, email: &str| json!({"projects": {"C:\\work": {"history": ["one", "two"]}}, "oauthAccount": {"accountUuid": uuid, "emailAddress": email},
            "cachedUsageUtilization": {"accountUuid": "u1", "fetchedAtMs": 5, "utilization": {"seven_day": {"utilization": 12.0}}}}).to_string();
        let read = || (Claude.identity(&ctx, &p).email, Claude.quota(&ctx, &p).map(|q| (q.tier("week").unwrap().used, q.fetched_at, q.source)));
        assert_eq!(read(), (None, None), "no file yet");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, doc("u1", "alex@example.com")).unwrap();
        for _ in 0..2 { assert_eq!(read(), (Some("alex@example.com".into()), Some((12.0, Some(5), "claude-code".into())))); }
        // another account signed in: the limits Claude Code cached are the first one's, so none are shown
        std::fs::write(&file, doc("u2", "sam@example.com")).unwrap();
        assert_eq!(read(), (Some("sam@example.com".into()), None));
        // caught half written, then gone
        std::fs::write(&file, "{\"oauthAccount\": {").unwrap();
        assert_eq!(read(), (None, None));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(read(), (None, None));
    }
}
