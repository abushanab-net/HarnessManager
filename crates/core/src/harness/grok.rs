//! Grok Build, xAI's official CLI (`grok`). Each profile is its own `GROK_HOME` (default `~/.grok`), which holds
//! `auth.json` (one login per scope: the token, `email`, `team_name`, `expires_at`), `config.toml` (`[mcp_servers]`,
//! `[models]`, `[model.<name>]`), `AGENTS.md`, `skills/`, `hooks/*.json`, `trusted_folders.toml`, `active_sessions.json`
//! and `sessions/<the folder, percent-encoded>/<id>/`: `updates.jsonl` (what the screen showed, one `{timestamp, method,
//! params: {update: {sessionUpdate, ...}}}` a line), `chat_history.jsonl` (what the model is sent) and `summary.json`
//! (title, folder, model, parent). Read from Grok Build 1.0.116, 26 Dec 2026.
//!
//! A copied session needs all three: with `updates.jsonl` alone Grok opens it, shows the earlier turns, and the model
//! knows none of them. So a session travels as one file (`bundle`): `updates.jsonl` followed by the other two as lines
//! that no reader of updates takes for one.
//!
//! Limits: the share of the plan's credits, from xAI with the login Grok saved (`live_quota`, where live limits are on),
//! and without a request from Grok's own log, which keeps every answer it got (`logs/unified.jsonl`).
//! API-key accounts give Grok the key (`XAI_API_KEY`); routed ones and those with an endpoint of their own use a model
//! entry of Grok's (`[model.hrm]`) that points at the router.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use super::parse::*;
use super::{base_env, Harness, ItemPaths};
use crate::launch::{resolve_program, LaunchSpec};
use crate::model::*;
use crate::registry::{Kind, Profile};
use crate::util::{file_sig, now_ms, read_json, truncate};
use crate::Ctx;

pub struct Grok;

/// The variable the router's token is given in, and the model entry that reads it.
const KEY_VAR: &str = "HRM_GROK_KEY";
const MODEL: &str = "hrm";
/// Grok's own commands: they start no session, so they get neither hooks nor a model.
const COMMANDS: [&str; 24] = ["agent", "clone", "completions", "dashboard", "doctor", "du", "disk-usage", "export", "help", "inspect", "leader", "login", "logout", "mcp",
    "memory", "models", "plugin", "sessions", "setup", "trace", "update", "usage", "version", "worktree"];
/// The lines `bundle` adds to a session's updates.
const CHAT: &str = "{\"method\":\"hrm/chat\",\"params\":";
const SUMMARY: &str = "{\"method\":\"hrm/summary\",\"params\":";
/// How much of the end of Grok's log is read for the last limits it was given.
const LOG_TAIL: u64 = 1024 * 1024;

/// Whether these arguments are one of Grok's own commands, which start no session.
pub(crate) fn is_command(args: &[String]) -> bool { args.first().is_some_and(|a| COMMANDS.contains(&a.as_str()) || matches!(a.as_str(), "-h" | "--help" | "-v" | "--version" | "wrap" | "worker")) }

fn is_log(path: &Path) -> bool { path.file_name().is_some_and(|n| n == "updates.jsonl") }

/// A session's time and size: its updates and its summary together, since a new title changes the summary alone.
fn sig(log: &Path, (mtime, len): (i64, u64)) -> (i64, u64) {
    let (m, l) = file_sig(&log.with_file_name("summary.json")).unwrap_or((0, 0));
    (mtime.max(m), len + l)
}

/// `text` as Grok names a session folder's parent: every byte but letters, digits and `-_.~` percent-encoded.
fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The folder a session of `cwd` goes into. A name too long for a file system gets a short one and `.cwd` beside the
/// sessions, as Grok does; it looks a session up by its id in every folder, so the name need not be the one it makes.
fn cwd_dir(home: &Path, cwd: &str) -> Result<PathBuf> {
    let (root, name) = (home.join("sessions"), encoded(cwd));
    if name.len() <= 255 { return Ok(root.join(name)); }
    let dir = root.join(format!("hrm-{}", &crate::util::sha256_hex(cwd.as_bytes())[..16]));
    std::fs::create_dir_all(&dir)?;
    crate::util::write_atomic(&dir.join(".cwd"), cwd.as_bytes())?;
    Ok(dir)
}

/// The login in `auth.json`: of several scopes the one that ends last.
fn login_of(home: &Path) -> Option<Value> {
    read_json(&home.join("auth.json"))?.as_object()?.values().filter(|v| v["key"].as_str().is_some_and(|k| !k.is_empty()))
        .max_by_key(|v| v["expires_at"].as_str().map(ts_ms).unwrap_or(i64::MAX)).cloned()
}

fn tier_key(p: &Profile) -> String { format!("grok:tier:{}", p.name) }
fn rejected_key(p: &Profile) -> String { format!("login:refused:{}", p.name) }

/// The limits in xAI's answer about a plan's credits (`config`, as Grok's own `/usage` reads it): the share used of
/// the current week or month, and what was paid in advance. A number that is zero is left out of the answer.
pub fn parse_billing(v: &Value, at: i64, source: &str) -> Option<Quota> {
    let c = v.get("config").filter(|c| c.is_object())?;
    let cents = |k: &str| c.get(k).filter(|x| x.is_object()).map(|x| x["val"].as_f64().unwrap_or(0.0));
    let period = &c["currentPeriod"];
    // the older answer: an amount used of a monthly one
    let old = cents("monthlyLimit").filter(|l| *l > 0.0).map(|l| cents("used").unwrap_or(0.0) / l * 100.0);
    let used = c["creditUsagePercent"].as_f64().or(old).or(period.is_object().then_some(0.0))?;
    let week = period["type"].as_str().is_some_and(|t| t.contains("WEEK"));
    let resets_at = period["end"].as_str().or(c["billingPeriodEnd"].as_str()).map(ts_ms).filter(|t| *t > 0);
    let tiers = vec![QuotaTier { id: if week { "week" } else { "month" }.into(), label: if week { "Week" } else { "Month" }.into(), used: used.clamp(0.0, 100.0), resets_at }];
    let credits = cents("prepaidBalance").map(|b| UsageCredits { has_credits: Some(b > 0.0), balance: Some(b / 100.0), currency: Some("USD".into()), enabled: v["onDemandEnabled"].as_bool(),
        fetched_at: Some(at), source: source.into(), ..Default::default() });
    Some(Quota { tiers, fetched_at: Some(at), source: source.into(), credits, ..Default::default() })
}

/// The last limits Grok wrote into its log, and the plan's name beside them.
fn logged_billing(text: &str) -> Option<(Quota, Option<String>)> {
    text.lines().rev().filter(|l| l.contains("billing: fetched credits config")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let q = parse_billing(&v["ctx"], ts_ms(v["ts"].as_str()?), "grok-log")?;
        Some((q, v["ctx"]["subscriptionTier"].as_str().filter(|t| !t.is_empty()).map(String::from)))
    })
}

fn tail_of(path: &Path, most: u64) -> Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(most)))?;
    let mut b = vec![];
    f.take(most).read_to_end(&mut b)?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}

/// A session as one file: its updates, then the lines of its chat and its summary. What a copy, an archive and
/// another computer get.
pub fn bundle(log: &Path) -> Result<Vec<u8>> {
    let mut out = std::fs::read(log)?;
    if out.last().is_some_and(|b| *b != b'\n') { out.push(b'\n'); }
    let chat = crate::util::read_or_empty(&log.with_file_name("chat_history.jsonl"))?;
    for l in chat.lines().filter(|l| !l.trim().is_empty()) { out.extend_from_slice(format!("{CHAT}{l}}}\n").as_bytes()); }
    if let Some(s) = read_json(&log.with_file_name("summary.json")) { out.extend_from_slice(format!("{SUMMARY}{s}}}\n").as_bytes()); }
    Ok(out)
}

/// A bundle taken apart again: the updates, the chat's lines, the summary.
pub fn unbundle(text: &str) -> (String, String, Option<Value>) {
    let (mut updates, mut chat, mut summary) = (String::new(), String::new(), None);
    for l in text.split_inclusive('\n') {
        let line = l.trim_end_matches(['\r', '\n']);
        let inner = |mark: &str| line.strip_prefix(mark).and_then(|r| r.strip_suffix('}'));
        if let Some(c) = inner(CHAT) { chat.push_str(c); chat.push('\n'); }
        else if let Some(s) = inner(SUMMARY) { summary = serde_json::from_str(s).ok(); }
        else { updates.push_str(l); }
    }
    (updates, chat, summary)
}

/// Before a session of `p` starts in `folder`: the trust another Grok account here already gave that folder or one
/// above it. Grok keeps it per account, and a session nobody watches waits at the question. The home folder and
/// what is above it never count.
pub fn carry_trust(ctx: &Ctx, p: &Profile, folder: &Path) {
    if p.harness != "grok" { return; }
    let done = || -> Result<()> {
        let key = |p: &str| { let n = crate::projects::normalize(p); PathBuf::from(if cfg!(windows) { n.to_lowercase() } else { n }) };
        let (dir, home) = (key(&folder.to_string_lossy()), key(&ctx.home.to_string_lossy()));
        if !dir.is_absolute() || home.starts_with(&dir) { return Ok(()); }
        let file = |o: &Profile| Grok.home(ctx, o).join("trusted_folders.toml");
        let read = |path: &Path| -> Result<toml_edit::DocumentMut> { Ok(crate::util::read_or_empty(path)?.parse()?) };
        let trusts = |d: &toml_edit::DocumentMut| d.get("folders").and_then(|f| f.as_table_like()).is_some_and(|t| t.iter().any(|(k, v)| {
            let k = key(k);
            v.get("trusted").and_then(|t| t.as_bool()) == Some(true) && k.is_absolute() && dir.starts_with(&k) && !home.starts_with(&k)
        }));
        let own = file(p);
        let mut doc = read(&own)?;
        if trusts(&doc) { return Ok(()); }
        // another account's file that does not read just now says nothing
        if !ctx.registry()?.profiles.iter().any(|o| o.harness == "grok" && o.name != p.name && read(&file(o)).is_ok_and(|d| trusts(&d))) { return Ok(()); }
        let folders = doc.entry("folders").or_insert_with(|| { let mut t = toml_edit::Table::new(); t.set_implicit(true); toml_edit::Item::Table(t) });
        let mut t = toml_edit::Table::new();
        t["trusted"] = toml_edit::value(true);
        t["decided_at"] = toml_edit::value(now_ms() / 1000);
        folders.as_table_like_mut().context("folders is not a table")?.insert(&crate::projects::normalize(&folder.to_string_lossy()), toml_edit::Item::Table(t));
        crate::util::write_atomic_config(&own, doc.to_string().as_bytes())
    };
    if let Err(e) = done() { crate::log::warn(&format!("{}: the folder's trust was not carried over: {e:#}", p.name)); }
}

/// Change `config.toml` of an account, everything else in it left as it is; written only when `edit` changed it.
pub(crate) fn edit_config(home: &Path, edit: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<()>) -> Result<()> {
    let path = home.join("config.toml");
    let text = crate::util::read_or_empty(&path)?;
    // the parser's error quotes the line it stopped at, which can hold a key
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| anyhow::anyhow!("{} is not valid TOML: {}", path.display(), e.message()))?;
    let before = doc.to_string();
    edit(&mut doc)?;
    if doc.to_string() == before { return Ok(()); }
    std::fs::create_dir_all(home)?;
    crate::util::write_atomic_config(&path, doc.to_string().as_bytes())
}

/// The table `name` of `doc`, made (without a header of its own) when it is not there.
pub(crate) fn table<'a>(doc: &'a mut toml_edit::DocumentMut, name: &str) -> Result<&'a mut dyn toml_edit::TableLike> {
    if !doc.contains_key(name) { let mut t = toml_edit::Table::new(); t.set_implicit(true); doc[name] = toml_edit::Item::Table(t); }
    doc[name].as_table_like_mut().with_context(|| format!("{name} is not a table"))
}

/// Name a session: the title Grok's own `/rename` keeps in its summary.
pub fn rename(log: &Path, name: &str) -> Result<()> {
    let path = log.with_file_name("summary.json");
    let mut v = read_json(&path).with_context(|| format!("read {}", path.display()))?;
    (v["generated_title"], v["title_is_manual"]) = (json!(name), json!(true));
    crate::util::write_atomic(&path, serde_json::to_string_pretty(&v)?.as_bytes())
}

impl Grok {
    fn session_files(&self, ctx: &Ctx, p: &Profile) -> Vec<(PathBuf, i64, u64)> {
        let mut out = vec![];
        crate::util::walk_files_sig(&self.home(ctx, p).join("sessions"), &is_log, &mut out);
        out.into_iter().map(|(f, m, l)| { let (m, l) = sig(&f, (m, l)); (f, m, l) }).collect()
    }

    fn scan(&self, ctx: &Ctx, p: &Profile, files: Vec<(PathBuf, i64, u64)>, cached: HashMap<String, (i64, i64, SessionMeta)>, since: i64) -> Result<Vec<SessionMeta>> {
        let mut out = vec![];
        let mut todo = vec![];
        for (f, mtime, len) in files {
            if mtime < since { continue; }
            let key = format!("grok|{}|{}", p.name, f.display());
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
            ctx.db.put_session(&format!("grok|{}|{}", p.name, meta.source_path), &meta, mtime, len as i64)?;
            out.push(meta);
            Ok(())
        })?;
        Ok(out)
    }

    /// The limits Grok's own log holds, kept when they are newer than the ones known.
    fn read_log(&self, ctx: &Ctx, p: &Profile) -> Result<()> {
        if p.kind != Kind::Subscription { return Ok(()); }
        let log = self.home(ctx, p).join("logs").join("unified.jsonl");
        let Some((mtime, len)) = file_sig(&log) else { return Ok(()) };
        let key = log.display().to_string();
        if ctx.db.cursor(&key)?.is_some_and(|(_, m, l, _)| m == mtime && l == len as i64) { return Ok(()); }
        if let Some((q, tier)) = logged_billing(&tail_of(&log, LOG_TAIL)?) {
            ctx.db.put_quota_if_newer(&p.name, &q)?;
            if let Some(t) = tier { ctx.db.kv_set(&tier_key(p), &t)?; }
        }
        ctx.db.set_cursor(&key, &p.name, len as i64, mtime, len as i64, "")
    }

    /// Live limits from xAI, with the login Grok saved on this computer: the request Grok's own `/usage` makes. Opt-in
    /// (live limits). An expired login is renewed by Grok itself (`grok models`, which spends nothing): Harness Manager
    /// never refreshes, copies or stores it.
    pub fn live_quota(&self, ctx: &Ctx, p: &Profile) -> Result<Quota> {
        let home = self.home(ctx, p);
        let expired = |v: &Value| v["expires_at"].as_str().map(ts_ms).is_some_and(|t| t > 0 && t < now_ms() + 60_000);
        let mut login = login_of(&home).context("not logged in")?;
        if expired(&login) {
            let renewed = self.renew(ctx, p);
            login = login_of(&home).context("not logged in")?;
            if expired(&login) {
                bail!("Grok's login on this computer has expired and Grok could not renew it{}: start the account or log in again", renewed.err().map(|e| format!(" ({e:#})")).unwrap_or_default());
            }
        }
        let url = crate::testenv::var("HRM_GROK_USAGE_URL").unwrap_or_else(|| "https://cli-chat-proxy.grok.com/v1/billing?format=credits".into());
        let r = reqwest::blocking::Client::builder().connect_timeout(std::time::Duration::from_secs(5)).timeout(std::time::Duration::from_secs(15)).build()?
            .get(url).bearer_auth(login["key"].as_str().unwrap_or(""))
            .header("X-XAI-Token-Auth", "xai-grok-cli").header("x-userid", login["user_id"].as_str().unwrap_or("")).header("x-grok-client-mode", "interactive")
            .send().map_err(|e| {
                crate::log::warn(&format!("Grok limits for {}: {:?}", p.name, e.without_url()));
                anyhow::anyhow!("Could not reach xAI to refresh Grok limits. Try again in a moment.")
            })?;
        if r.status() == reqwest::StatusCode::UNAUTHORIZED {
            ctx.db.kv_set(&rejected_key(p), &now_ms().to_string())?;
            bail!("xAI refused this account's login: log in again");
        }
        let v: Value = r.error_for_status().map_err(|e| e.without_url())?.json().map_err(|e| e.without_url())?;
        let q = parse_billing(&v, now_ms(), "live").context("xAI's answer gave no limits for this account")?;
        ctx.db.put_quota(&p.name, &q)?;
        Ok(q)
    }

    fn renew(&self, ctx: &Ctx, p: &Profile) -> Result<()> {
        let mut c = self.launch(ctx, p, &["models".to_string()])?.command();
        c.current_dir(ctx.quiet_dir()?).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
        let mut child = c.spawn()?;
        let start = std::time::Instant::now();
        while child.try_wait()?.is_none() {
            if start.elapsed() > std::time::Duration::from_secs(30) { let _ = child.kill(); let _ = child.wait(); bail!("no answer within 30 s"); }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Ok(())
    }
}

impl Harness for Grok {
    fn id(&self) -> &'static str { "grok" }
    fn label(&self) -> &'static str { "Grok" }
    fn messaging(&self) -> Option<&'static dyn crate::mail::Messaging> { Some(&crate::mail::grok::Grok) }
    fn caps(&self) -> Caps {
        Caps { parallel_accounts: true, api_key: true, quota: true, usage: true, sessions: true, mcp: true, skills: true, prompts: true, routable: true }
    }
    fn binary(&self) -> &'static str { "grok" }
    fn default_home(&self, ctx: &Ctx) -> PathBuf { ctx.home.join(".grok") }
    fn dir_prefix(&self) -> &'static str { "grok" }

    /// A new account starts with the main one's instructions, as Codex's do.
    fn prepare(&self, ctx: &Ctx, p: &Profile) -> Result<()> {
        let home = self.home(ctx, p);
        std::fs::create_dir_all(&home)?;
        let (from, to) = (self.default_home(ctx).join("AGENTS.md"), home.join("AGENTS.md"));
        if !p.main && from.is_file() && !to.exists() { std::fs::copy(from, to)?; }
        Ok(())
    }

    fn launch(&self, ctx: &Ctx, p: &Profile, args: &[String]) -> Result<LaunchSpec> {
        let mut spec = LaunchSpec { program: resolve_program(self.id(), self.binary())?, args: args.to_vec(), ..Default::default() };
        // a config from the environment would be laid over every account's own
        spec.env_unset = ["GROK_HOME", "XAI_API_KEY", KEY_VAR, "GROK_CONFIG", "GROK_CONFIG_PATH"].iter().map(|v| v.to_string()).collect();
        base_env(ctx, &mut spec);
        spec.screen = ctx.settings.session_hooks && !is_command(args) && !args.iter().any(|a| matches!(a.as_str(), "-p" | "--single"));
        if !p.main { spec.env_set.push(("GROK_HOME".into(), self.home(ctx, p).display().to_string())); }
        if !is_command(args) { spec.args.splice(0..0, crate::mail::Messaging::attach(&crate::mail::grok::Grok, ctx, p, args)?); }
        if p.kind == Kind::Routed || p.own_route() {
            let (url, token) = crate::service::router_endpoint(ctx, p)?;
            let (model, window) = crate::service::launch_model(ctx, p);
            edit_config(&self.home(ctx, p), |doc| {
                let entry = table(doc, "model")?;
                if entry.get(MODEL).is_none() { entry.insert(MODEL, toml_edit::Item::Table(toml_edit::Table::new())); }
                let m = entry.get_mut(MODEL).and_then(|m| m.as_table_like_mut()).context("model.hrm is not a table")?;
                let mut set = |k: &str, v: toml_edit::Item| if m.get(k).map(|c| c.to_string().trim().to_string()) != Some(v.to_string().trim().to_string()) { m.insert(k, v); };
                set("model", toml_edit::value(model.as_deref().unwrap_or("grok-4.6")));
                set("base_url", toml_edit::value(format!("{url}/v1")));
                set("env_key", toml_edit::value(KEY_VAR));
                // the one the router serves from every provider, whatever its format
                set("api_backend", toml_edit::value("messages"));
                match window { Some(n) => set("context_window", toml_edit::value(n as i64)), None => { m.remove("context_window"); } }
                // the model Grok starts with, and uses for a session's title; another choice of the user's stays
                let models = table(doc, "models")?;
                if models.get("default").is_none() { models.insert("default", toml_edit::value(MODEL)); }
                Ok(())
            })?;
            if !is_command(args) && !args.iter().any(|a| matches!(a.as_str(), "-m" | "--model") || a.starts_with("--model=")) { spec.args.splice(0..0, ["-m".to_string(), MODEL.into()]); }
            spec.env_set.push((KEY_VAR.into(), token));
        } else if p.kind == Kind::ApiKey {
            let key = crate::secrets::get_key(&crate::secrets::key_target(&p.name)).ok_or_else(|| anyhow::anyhow!("no API key saved for '{}'. Run `hrm key set {}`.", p.name, p.name))?;
            spec.env_set.push(("XAI_API_KEY".into(), key));
            if let Some(m) = p.model.as_ref().filter(|_| !is_command(args) && !args.iter().any(|a| matches!(a.as_str(), "-m" | "--model") || a.starts_with("--model="))) { spec.args.splice(0..0, ["-m".to_string(), m.clone()]); }
        }
        Ok(spec)
    }

    fn login(&self, ctx: &Ctx, p: &Profile) -> Result<LaunchSpec> {
        if p.kind != Kind::Subscription { bail!("'{}' uses an API key; save it with `hrm key set {}`", p.name, p.name); }
        self.launch(ctx, p, &["login".into()])
    }

    fn identity(&self, ctx: &Ctx, p: &Profile) -> Identity {
        if p.kind != Kind::Subscription {
            let has = p.kind == Kind::Routed || crate::secrets::get_key(&crate::secrets::key_target(&p.name)).is_some();
            return Identity { logged_in: has, plan: Some(if p.kind == Kind::Routed { "Routed".into() } else { "API key".into() }), ..Default::default() };
        }
        let home = self.home(ctx, p);
        let Some(v) = login_of(&home) else { return Identity::default() };
        let s = |k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        // refused by xAI since this login was saved (signed out elsewhere)
        let refused = ctx.db.kv_get(&rejected_key(p)).ok().flatten().and_then(|t| t.parse::<i64>().ok());
        if refused.is_some_and(|at| file_sig(&home.join("auth.json")).is_some_and(|(m, _)| m <= at)) { return Identity { email: s("email"), ..Default::default() }; }
        let name = [s("first_name"), s("last_name")].into_iter().flatten().collect::<Vec<_>>().join(" ");
        let plan = ctx.db.kv_get(&tier_key(p)).ok().flatten().unwrap_or_else(|| "Grok".into());
        Identity { logged_in: true, email: s("email"), name: Some(name).filter(|n| !n.is_empty()), org: s("team_name").or(s("organization_name")), plan: Some(plan), ..Default::default() }
    }

    /// The reading kept by `live_quota` or by the import of Grok's log, whichever is newer.
    fn quota(&self, ctx: &Ctx, p: &Profile) -> Option<Quota> {
        if p.kind != Kind::Subscription { return None; }
        if let Err(e) = self.read_log(ctx, p) { crate::log::info(&format!("{}: Grok's log: {e:#}", p.name)); }
        ctx.db.get_quota(&p.name).ok().flatten()
    }

    fn import_usage(&self, ctx: &Ctx, p: &Profile) -> Result<usize> {
        let mut stored = 0;
        let prices = crate::pricing::load(ctx);
        let files: Vec<PathBuf> = self.session_files(ctx, p).into_iter().map(|t| t.0).collect();
        type Parsed = Option<(Vec<UsageRow>, String, i64, u64)>;
        each_file_parallel(&files, |f| -> Result<Parsed> {
            let Some((mtime, len)) = file_sig(f) else { return Ok(None) };
            let key = f.display().to_string();
            if ctx.db.cursor(&key)?.is_some_and(|(_, m, l, _)| m == mtime && l == len as i64) { return Ok(None); }
            Ok(Some((usage_rows(&read_text(f)?, &p.name, f), key, mtime, len)))
        }, |r| {
            match r {
                Ok(Some((rows, key, mtime, len))) => {
                    stored += ctx.db.insert_usage(&rows, &prices)?;
                    ctx.db.set_cursor(&key, &p.name, len as i64, mtime, len as i64, "")?;
                }
                Ok(None) => {}
                Err(e) => crate::log::warn(&format!("usage import for {}: {e:#}", p.name)),
            }
            Ok(())
        })?;
        Ok(stored)
    }

    fn session_dirs(&self, ctx: &Ctx, p: &Profile) -> Vec<PathBuf> { vec![self.home(ctx, p).join("sessions")].into_iter().filter(|d| d.is_dir()).collect() }

    fn sessions(&self, ctx: &Ctx, p: &Profile, since: i64) -> Result<Vec<SessionMeta>> {
        self.scan(ctx, p, self.session_files(ctx, p), ctx.db.sessions_cached_for(&format!("grok|{}|", p.name))?, since)
    }

    fn sessions_in(&self, ctx: &Ctx, p: &Profile, files: &[PathBuf]) -> Option<Result<Vec<SessionMeta>>> {
        // a title changes the summary alone: the session's log is what is read again
        let mut files: Vec<PathBuf> = files.iter().map(|f| if f.file_name().is_some_and(|n| n == "summary.json") { f.with_file_name("updates.jsonl") } else { f.clone() }).collect();
        files.sort();
        files.dedup();
        changed(ctx, "grok", &p.name, &files, is_log).transpose().map(|r| r.and_then(|(files, cached)| {
            self.scan(ctx, p, files.into_iter().map(|(f, m, l)| { let (m, l) = sig(&f, (m, l)); (f, m, l) }).collect(), cached, 0)
        }))
    }

    fn watches(&self, path: &Path) -> bool { is_log(path) || path.file_name().is_some_and(|n| n == "summary.json") }

    fn transcript(&self, _ctx: &Ctx, p: &Profile, s: &SessionMeta) -> Result<Transcript> {
        let path = PathBuf::from(&s.source_path);
        Ok(parse_session(&read_text(&path)?, &p.name, &path, true))
    }

    fn session_bytes(&self, path: &Path) -> Result<Vec<u8>> { bundle(path) }

    /// The updates only grow; the chat after them is written anew when Grok shortens it.
    fn goes_on(&self, new: &[u8], old: &[u8]) -> bool {
        let updates = |b: &[u8]| unbundle(&String::from_utf8_lossy(b)).0;
        updates(new).starts_with(&updates(old))
    }

    fn session_parts(&self, path: &Path) -> Vec<PathBuf> { ["chat_history.jsonl", "summary.json"].iter().map(|n| path.with_file_name(n)).filter(|f| f.is_file()).collect() }

    fn resume_args(&self, id: &str) -> Vec<String> { vec!["--resume".into(), id.into()] }

    /// The bundle taken apart into the session's folder in this account, its summary naming this folder. A session
    /// already here is replaced only by itself gone on.
    fn materialize(&self, ctx: &Ctx, p: &Profile, local_root: &Path, t: &crate::transcripts::FetchedTranscript) -> Result<crate::transcripts::Materialized> {
        if t.id.is_empty() || !t.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { bail!("the session id is not one Grok writes"); }
        let home = self.home(ctx, p);
        let (updates, chat, summary) = unbundle(&read_text(&t.path)?);
        let here = std::fs::read_dir(home.join("sessions")).into_iter().flatten().flatten().map(|d| d.path().join(&t.id)).find(|d| d.join("updates.jsonl").is_file());
        let cwd = local_root.display().to_string();
        let dir = match here { Some(d) => d, None => cwd_dir(&home, &cwd)?.join(&t.id) };
        let log = dir.join("updates.jsonl");
        let done = crate::transcripts::Materialized { launch_args: self.resume_args(&t.id), cwd: local_root.to_path_buf(), note: "Grok resumes the copied session in this folder; the original stays as it is.".into() };
        if log.exists() {
            if !t.replace { return Ok(done); }
            let old = read_text(&log)?;
            if old.starts_with(&updates) { return Ok(done); }
            if !updates.starts_with(&old) { bail!("{} already holds another copy of this session that was continued there: resume that one", log.display()); }
        }
        std::fs::create_dir_all(&dir)?;
        let mut s = summary.filter(Value::is_object).unwrap_or_else(|| json!({"session_summary": "", "current_model_id": MODEL}));
        s["info"] = json!({"id": t.id, "cwd": cwd});
        // without these two Grok shows the earlier turns and does not give them to the model
        (s["chat_format_version"], s["num_chat_messages"]) = (s["chat_format_version"].as_u64().unwrap_or(1).into(), chat.lines().count().into());
        let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true);
        for k in ["created_at", "updated_at"] { if !s[k].is_string() { s[k] = json!(now); } }
        // the other account's own
        for k in ["grok_home", "git_root_dir", "agent_id", "attempt_id"] { s.as_object_mut().expect("checked above").shift_remove(k); }
        crate::util::write_atomic(&dir.join("chat_history.jsonl"), chat.as_bytes())?;
        crate::util::write_atomic(&dir.join("summary.json"), serde_json::to_string_pretty(&s)?.as_bytes())?;
        // last: the session is there once its log is
        crate::util::write_atomic(&log, updates.as_bytes())?;
        crate::watch::quiet(&log);
        Ok(done)
    }
    fn resumes_elsewhere(&self) -> bool { true }

    /// The sessions `active_sessions.json` lists whose process runs.
    fn running(&self, ctx: &Ctx, p: &Profile) -> Vec<RunningConsole> {
        let Some(Value::Array(v)) = read_json(&self.home(ctx, p).join("active_sessions.json")) else { return vec![] };
        v.iter().filter_map(|s| {
            let pid = s["pid"].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| crate::procs::alive(*n))?;
            Some(RunningConsole { pid, started_at: s["opened_at"].as_str().map(ts_ms).filter(|t| *t > 0), cwd: s["cwd"].as_str().map(String::from), session_id: s["session_id"].as_str().map(String::from) })
        }).collect()
    }

    fn item_paths(&self, ctx: &Ctx, p: &Profile) -> ItemPaths {
        let home = self.home(ctx, p);
        ItemPaths { mcp: Some((home.join("config.toml"), "grok-toml")), skills: Some(home.join("skills")), prompt: Some(home.join("AGENTS.md")) }
    }
}

/// When an update was made, in ms.
fn at(v: &Value) -> i64 { v["params"]["_meta"]["agentTimestampMs"].as_i64().or(v["timestamp"].as_i64().map(|s| s * 1000)).unwrap_or(0) }

/// Every finished turn of a session as usage rows, one per model. Grok's input count includes the cached tokens,
/// which are rows of their own here. A sub-agent's session gives none: Grok adds its use to its parent's turn.
pub fn usage_rows(text: &str, profile: &str, path: &Path) -> Vec<UsageRow> {
    let summary = read_json(&path.with_file_name("summary.json")).unwrap_or(Value::Null);
    if summary["session_kind"].as_str().is_some_and(|k| k.starts_with("subagent")) { return vec![]; }
    let mut rows = vec![];
    let cwd = summary["info"]["cwd"].as_str().unwrap_or("");
    // reply timing: from the prompt to the first stream of the turn's answer
    let (mut asked, mut first) = (0, None);
    for line in text.lines() {
        if !line.contains("\"turn_completed\"") && !line.contains("\"user_message_chunk\"") && !(first.is_none() && line.contains("\"streamStartMs\"")) { continue; }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let u = &v["params"]["update"];
        if u["sessionUpdate"] == "user_message_chunk" { (asked, first) = (at(&v), None); continue; }
        if u["sessionUpdate"] != "turn_completed" { if first.is_none() { first = v["params"]["_meta"]["streamStartMs"].as_i64(); } continue; }
        let sid = v["params"]["sessionId"].as_str().unwrap_or("");
        let ttft = first.take().filter(|f| asked > 0 && *f >= asked).map(|f| f - asked);
        let Some(models) = u["usage"]["modelUsage"].as_object() else { continue };
        for (model, m) in models {
            let n = |k: &str| m[k].as_i64().unwrap_or(0);
            let (cr, cw) = (n("cachedReadTokens"), n("cacheCreationTokens"));
            if n("inputTokens") + n("outputTokens") == 0 { continue; }
            // one call: what it took after its first token; the time of several says nothing about one answer
            let one = n("modelCalls") == 1 && models.len() == 1;
            rows.push(UsageRow {
                request_id: format!("grok:{sid}:{}:{model}", u["prompt_id"].as_str().or(v["params"]["_meta"]["eventId"].as_str()).unwrap_or("")),
                profile: profile.into(), harness: "grok".into(), ts: at(&v), model: model.clone(), project: cwd.into(), session_id: sid.into(),
                input: (n("inputTokens") - cr - cw).max(0), output: n("outputTokens"), cache_read: cr, cache_write: cw,
                ttft_ms: ttft.filter(|_| one), gen_ms: ttft.filter(|_| one).map(|t| (n("apiDurationMs") - t).max(0)).filter(|g| *g > 0),
            });
        }
    }
    rows
}

/// The edit a tool call asks for or made, as a diff.
fn change(path: &str, old: &str, new: &str) -> Change {
    let diff: String = old.lines().map(|l| format!("-{l}\n")).chain(new.lines().map(|l| format!("+{l}\n"))).collect();
    let (added, removed) = diff_counts(&diff);
    Change { path: path.into(), added, removed, diff }
}

/// The text of a tool result: what the model was given of it, else what the screen showed.
fn output_of(u: &Value) -> String {
    u["rawOutput"]["output_for_prompt"].as_str().map(String::from)
        .unwrap_or_else(|| u["content"].as_array().into_iter().flatten().filter_map(|c| c["content"]["text"].as_str()).collect::<Vec<_>>().join("\n"))
}

/// Parse a Grok session's updates; its title, folder, model and parent come from `summary.json` beside them (or from
/// the bundle's own line). `full` also builds the turns.
pub fn parse_session(text: &str, profile: &str, path: &Path, full: bool) -> Transcript {
    let mut meta = SessionMeta { harness: "grok".into(), profile: profile.into(), source_path: path.display().to_string(), ..Default::default() };
    let mut summary = read_json(&path.with_file_name("summary.json")).filter(|_| is_log(path)).unwrap_or(Value::Null);
    let mut turns: Vec<Turn> = vec![];
    let mut calls: HashMap<String, (usize, usize, i64)> = HashMap::new();
    let mut first_prompt = String::new();
    // the prompt and the stream the last text belonged to: Grok writes both in pieces
    let (mut prompt_of, mut stream_of): (Option<i64>, Option<(String, i64)>) = (None, None);
    for line in text.lines() {
        if line.starts_with(CHAT) { continue; }
        if let Some(s) = line.strip_prefix(SUMMARY).and_then(|r| r.strip_suffix('}')) { if summary.is_null() { summary = serde_json::from_str(s).unwrap_or(Value::Null); } continue; }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let ts = at(&v);
        if ts > 0 {
            if meta.started_at == 0 { meta.started_at = ts; }
            meta.last_active_at = meta.last_active_at.max(ts);
        }
        if meta.id.is_empty() { meta.id = v["params"]["sessionId"].as_str().unwrap_or("").into(); }
        let u = &v["params"]["update"];
        let kind = u["sessionUpdate"].as_str().unwrap_or("");
        if kind != "user_message_chunk" { prompt_of = None; }
        let piece = matches!(kind, "agent_message_chunk" | "agent_thought_chunk").then(|| (kind.to_string(), v["params"]["_meta"]["streamStartMs"].as_i64().unwrap_or(0)));
        let goes_on = piece.is_some() && piece == stream_of;
        if kind != "hook_execution" { stream_of = piece; }
        match kind {
            "user_message_chunk" => {
                if let Some(m) = u["_meta"]["modelId"].as_str() { meta.model = m.into(); }
                let said = u["content"]["text"].as_str().unwrap_or("").trim().to_string();
                let index = Some(u["_meta"]["promptIndex"].as_i64().unwrap_or(-1));
                if index == prompt_of && !said.is_empty() {
                    if let Some(t) = turns.last_mut() { t.prompt = [t.prompt.as_str(), said.as_str()].join("\n").trim().to_string(); }
                    if first_prompt.is_empty() { first_prompt = said; }
                    continue;
                }
                prompt_of = index;
                meta.messages += 1;
                meta.prompts += 1;
                if first_prompt.is_empty() { first_prompt = said.clone(); }
                if full { turns.push(Turn { prompt: said, prompt_at: ts, model: meta.model.clone(), ..Default::default() }); }
            }
            "agent_message_chunk" | "agent_thought_chunk" => {
                if kind == "agent_message_chunk" && !goes_on { meta.messages += 1; }
                if !full { continue; }
                if turns.is_empty() { turns.push(Turn { prompt_at: ts, ..Default::default() }); }
                let turn = turns.last_mut().expect("a turn was just added");
                turn.answer_at = ts;
                let said = u["content"]["text"].as_str().unwrap_or("");
                if kind == "agent_thought_chunk" { if !goes_on { turn.steps.push(Step { kind: "thinking".into(), ..Default::default() }); } }
                else if goes_on && !turn.answer.is_empty() { turn.answer.last_mut().expect("checked").push_str(said); }
                else if !said.trim().is_empty() { turn.say(said.trim_start().into()); }
                else { stream_of = None; }
            }
            "tool_call" => {
                meta.tool_calls += 1;
                if !full { continue; }
                if turns.is_empty() { turns.push(Turn { prompt_at: ts, ..Default::default() }); }
                let tool = u["_meta"]["x.ai/tool"]["name"].as_str().or(u["title"].as_str()).unwrap_or("tool").to_string();
                let (ti, input) = (turns.len() - 1, &u["rawInput"]);
                let change = match tool.as_str() {
                    "search_replace" => Some(change(input["file_path"].as_str().unwrap_or(""), input["old_string"].as_str().unwrap_or(""), input["new_string"].as_str().unwrap_or(""))),
                    "write" => Some(change(input["file_path"].as_str().unwrap_or(""), "", input["content"].as_str().or(input["contents"].as_str()).unwrap_or(""))),
                    _ => None,
                };
                let id = u["toolCallId"].as_str().unwrap_or("").to_string();
                turns[ti].steps.push(Step { kind: "tool".into(), input: summarize_input(&tool, input), tool, id: id.clone(), change, ..Default::default() });
                if !id.is_empty() { calls.insert(id, (ti, turns[ti].steps.len() - 1, ts)); }
            }
            "tool_call_update" => {
                let status = u["status"].as_str().unwrap_or("");
                if !matches!(status, "completed" | "failed") { continue; }
                let failed = status == "failed" || u["rawOutput"]["exit_code"].as_i64().is_some_and(|c| c != 0);
                if failed { meta.failed += 1; }
                if !full { continue; }
                let Some(&(ti, si, started)) = u["toolCallId"].as_str().and_then(|id| calls.get(id)) else { continue };
                let (step, out) = (&mut turns[ti].steps[si], output_of(u));
                step.status = if failed { "error" } else { "ok" }.into();
                if failed { step.error = truncate(&out.replace('\n', " "), 200); step.change = None; }
                step.result = match &step.change { Some(c) => format!("+{} −{}", c.added, c.removed), None => summarize_output(&out) };
                if ts > 0 && started > 0 { step.duration_ms = Some(ts - started); }
            }
            "turn_completed" => meta.tokens += u["usage"]["totalTokens"].as_i64().unwrap_or(0),
            _ => {}
        }
    }
    let s = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    if let Some(id) = s(&summary["info"]["id"]) { meta.id = id; }
    if meta.id.is_empty() && is_log(path) { meta.id = path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); }
    meta.cwd = s(&summary["info"]["cwd"]).unwrap_or_default();
    if meta.model.is_empty() { meta.model = s(&summary["current_model_id"]).unwrap_or_default(); }
    meta.title = [s(&summary["generated_title"]), s(&summary["session_summary"]), Some(truncate(&first_prompt, 80))].into_iter().flatten().find(|t| !t.is_empty()).unwrap_or_else(|| "Grok session".into());
    if let Some(parent) = s(&summary["parent_session_id"]) {
        let sub = summary["session_kind"].as_str().is_some_and(|k| k.starts_with("subagent"));
        meta.link = Some(Link::new(if sub { "subagent" } else { "fork" }, "tool", format!("grok/{profile}/{parent}")));
    }
    Transcript { meta, turns }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcripts::FetchedTranscript;

    fn ctx() -> (tempfile::TempDir, Ctx) {
        let d = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&d.path().join("data"), &d.path().join("home")).unwrap();
        (d, ctx)
    }
    const ID: &str = "01a2b0aa-da5c-7170-9186-65da927ae7f5";
    fn update(ts: i64, u: Value, more: Value) -> String {
        let mut m = json!({"eventId": format!("{ID}-{ts}"), "agentTimestampMs": ts});
        for (k, v) in more.as_object().into_iter().flatten() { m[k] = v.clone(); }
        json!({"timestamp": ts / 1000, "method": "session/update", "params": {"sessionId": ID, "update": u, "_meta": m}}).to_string() + "\n"
    }
    /// One turn with a call, in the lines Grok 1.0.116 writes.
    fn turn(t: i64, n: i64) -> String {
        [update(t, json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": "make a file"}, "_meta": {"modelId": "grok-build", "promptIndex": n}}), json!({})),
            update(t + 300, json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Let me "}}), json!({"streamStartMs": t + 250})),
            update(t + 310, json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "look."}}), json!({"streamStartMs": t + 250})),
            update(t + 400, json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "run", "rawInput": {"command": "npm test"}, "_meta": {"x.ai/tool": {"name": "run_terminal_command"}}}), json!({})),
            update(t + 900, json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "rawOutput": {"exit_code": 1, "output_for_prompt": "2 failed"}}), json!({})),
            update(t + 1000, json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "All done."}}), json!({"streamStartMs": t + 950})),
            update(t + 1100, json!({"sessionUpdate": "turn_completed", "prompt_id": format!("p-{n}"), "stop_reason": "end_turn", "usage": {"totalTokens": 1250,
                "modelUsage": {"grok-build": {"inputTokens": 1200, "cachedReadTokens": 1000, "outputTokens": 50, "modelCalls": 2, "apiDurationMs": 700}}}}), json!({}))].concat()
    }
    fn account(name: &str, kind: &str) -> Profile { serde_json::from_value(json!({"name": name, "harness": "grok", "kind": kind})).unwrap() }
    fn session(home: &Path, cwd: &str, text: &str) -> PathBuf {
        let dir = cwd_dir(home, cwd).unwrap().join(ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("updates.jsonl"), text).unwrap();
        std::fs::write(dir.join("chat_history.jsonl"), "{\"type\":\"system\",\"content\":\"x\"}\n{\"type\":\"user\",\"content\":\"make a file\"}\n").unwrap();
        std::fs::write(dir.join("summary.json"), json!({"info": {"id": ID, "cwd": cwd}, "session_summary": "make a file", "generated_title": "A file", "current_model_id": "grok-build", "chat_format_version": 1, "grok_home": "/other"}).to_string()).unwrap();
        dir.join("updates.jsonl")
    }

    #[test]
    fn a_session_reads_as_turns_steps_and_usage() {
        let (_d, ctx) = ctx();
        let p = account("g", "subscription");
        let log = session(&Grok.home(&ctx, &p), "/w/app", &(turn(1_798_260_317_000, 0) + &turn(1_798_260_417_000, 1)));
        let text = std::fs::read_to_string(&log).unwrap();
        let t = parse_session(&text, "g", &log, true);
        let m = &t.meta;
        assert_eq!((m.id.as_str(), m.cwd.as_str(), m.title.as_str(), m.model.as_str()), (ID, "/w/app", "A file", "grok-build"));
        assert_eq!((m.prompts, m.tool_calls, m.failed, m.tokens, m.started_at, m.last_active_at), (2, 2, 2, 2500, 1_798_260_317_000, 1_798_260_418_100));
        assert_eq!((t.turns.len(), t.turns[0].prompt.as_str(), &t.turns[0].answer), (2, "make a file", &vec!["Let me look.".to_string(), "All done.".into()]));
        let s = t.turns[0].steps.iter().find(|s| s.kind == "tool").unwrap();
        assert_eq!((s.input.as_str(), s.status.as_str(), s.error.as_str(), s.duration_ms), ("npm test", "error", "2 failed", Some(500)));
        let rows = usage_rows(&text, "g", &log);
        assert_eq!((rows.len(), rows[0].input, rows[0].cache_read, rows[0].output, rows[0].project.as_str()), (2, 200, 1000, 50, "/w/app"));
        assert_ne!(rows[0].request_id, rows[1].request_id);
        assert_eq!((Grok.import_usage(&ctx, &p).unwrap(), Grok.import_usage(&ctx, &p).unwrap()), (2, 0), "read once");
        // Grok adds a sub-agent's use to its parent's turn
        let summary = log.with_file_name("summary.json");
        let mut v = read_json(&summary).unwrap();
        (v["session_kind"], v["parent_session_id"]) = (json!("subagent"), json!("p-1"));
        std::fs::write(&summary, v.to_string()).unwrap();
        assert!(usage_rows(&text, "g", &log).is_empty());
        assert_eq!(parse_session(&text, "g", &log, false).meta.link.unwrap().parent, "grok/g/p-1");
        rename(&log, "Tidy up").unwrap();
        assert_eq!(parse_session(&text, "g", &log, false).meta.title, "Tidy up");
    }

    #[test]
    fn a_session_travels_whole_and_is_replaced_only_by_itself_gone_on() {
        let (d, ctx) = ctx();
        let (from, to) = (account("a", "subscription"), account("b", "subscription"));
        let one = turn(1_798_260_317_000, 0);
        let log = session(&Grok.home(&ctx, &from), "/w/app", &one);
        let whole = Grok.session_bytes(&log).unwrap();
        let (updates, chat, summary) = unbundle(std::str::from_utf8(&whole).unwrap());
        assert_eq!((updates.as_str(), chat.lines().count(), summary.unwrap()["info"]["id"].as_str()), (one.as_str(), 2, Some(ID)));
        // the bundle reads as the session does, wherever its file lies
        let t = parse_session(std::str::from_utf8(&whole).unwrap(), "a", Path::new("/archive/x.jsonl.zst"), true);
        assert_eq!((t.meta.id.as_str(), t.meta.title.as_str(), t.turns.len()), (ID, "A file", 1));

        let root = d.path().join("clone");
        std::fs::create_dir_all(&root).unwrap();
        let give = |bytes: &[u8], replace: bool| {
            let path = d.path().join("given.jsonl");
            std::fs::write(&path, bytes).unwrap();
            Grok.materialize(&ctx, &to, &root, &FetchedTranscript { device: "d".into(), harness: "grok".into(), profile: "a".into(), id: ID.into(), path, source_rel: String::new(), bytes: 0, replace })
        };
        assert_eq!(give(&whole, false).unwrap().launch_args, ["--resume", ID]);
        let there = cwd_dir(&Grok.home(&ctx, &to), &root.display().to_string()).unwrap().join(ID);
        let s = read_json(&there.join("summary.json")).unwrap();
        assert_eq!((s["info"]["cwd"].as_str(), s["num_chat_messages"].as_i64(), s.get("grok_home")), (Some(root.to_str().unwrap()), Some(2), None));
        assert_eq!(std::fs::read_to_string(there.join("chat_history.jsonl")).unwrap(), chat);
        // gone on in the first account: the copy follows, by hand of the same call
        std::fs::write(&log, one.clone() + &turn(1_798_260_417_000, 1)).unwrap();
        let longer = Grok.session_bytes(&log).unwrap();
        assert!(Grok.goes_on(&longer, &whole) && !Grok.goes_on(&whole, &longer));
        give(&longer, true).unwrap();
        assert_eq!(std::fs::read(there.join("updates.jsonl")).unwrap(), std::fs::read(&log).unwrap());
        // gone its own way: never overwritten
        std::fs::write(there.join("updates.jsonl"), one + &turn(1_798_270_000_000, 1)).unwrap();
        assert!(give(&longer, true).unwrap_err().to_string().contains("continued there"));
        assert_eq!(Grok.session_parts(&log).len(), 2);
    }

    #[test]
    fn the_login_and_the_limits_are_read_from_groks_own_files() {
        let (_d, ctx) = ctx();
        let p = account("g", "subscription");
        let home = Grok.home(&ctx, &p);
        assert!(!Grok.identity(&ctx, &p).logged_in);
        std::fs::create_dir_all(home.join("logs")).unwrap();
        std::fs::write(home.join("auth.json"), json!({"https://auth.x.ai::1": {"key": "k", "email": "a@example.com", "first_name": "A", "last_name": "B", "expires_at": "2099-01-01T00:00:00Z"}}).to_string()).unwrap();
        let i = Grok.identity(&ctx, &p);
        assert_eq!((i.logged_in, i.email.as_deref(), i.name.as_deref(), i.plan.as_deref()), (true, Some("a@example.com"), Some("A B"), Some("Grok")));
        let config = json!({"currentPeriod": {"type": "USAGE_PERIOD_TYPE_WEEKLY", "end": "2099-01-05T10:00:00Z"}, "creditUsagePercent": 41.5, "prepaidBalance": {"val": 1250}});
        std::fs::write(home.join("logs").join("unified.jsonl"), format!("{{\"msg\":\"other\"}}\n{}\n", json!({"ts": "2026-12-26T04:45:16Z", "msg": "billing: fetched credits config", "ctx": {"config": config, "subscriptionTier": "SuperGrok", "onDemandEnabled": false}}))).unwrap();
        let q = Grok.quota(&ctx, &p).unwrap();
        assert_eq!((q.tiers[0].id.as_str(), q.tiers[0].label.as_str(), q.tiers[0].used, q.tiers[0].resets_at), ("week", "Week", 41.5, Some(ts_ms("2099-01-05T10:00:00Z"))));
        assert_eq!(q.credits.unwrap().balance, Some(12.5));
        assert_eq!(Grok.identity(&ctx, &p).plan.as_deref(), Some("SuperGrok"));
        // a share that is zero is left out; the older answer gives amounts
        assert_eq!(parse_billing(&json!({"config": {"currentPeriod": {"type": "MONTHLY"}}}), 1, "x").unwrap().tiers[0].used, 0.0);
        assert_eq!(parse_billing(&json!({"config": {"monthlyLimit": {"val": 200}, "used": {"val": 50}}}), 1, "x").unwrap().tiers[0].used, 25.0);
        assert!(parse_billing(&json!({"config": {}}), 1, "x").is_none() && parse_billing(&json!({}), 1, "x").is_none());
    }

    #[test]
    fn a_folder_trusted_in_one_account_is_trusted_in_the_next_and_the_home_folder_never() {
        let (d, ctx) = ctx();
        let mut reg = ctx.registry().unwrap();
        for n in ["a", "b"] { reg.add_profile(account(n, "subscription")).unwrap(); }
        ctx.save_registry(&reg).unwrap();
        let (a, b) = (account("a", "subscription"), account("b", "subscription"));
        let work = d.path().join("w").join("app");
        let trust = |p: &Profile, f: &Path| { let h = Grok.home(&ctx, p); std::fs::create_dir_all(&h).unwrap(); std::fs::write(h.join("trusted_folders.toml"), format!("[folders.'{}']\ntrusted = true\n", f.display())).unwrap(); };
        let of = |p: &Profile| std::fs::read_to_string(Grok.home(&ctx, p).join("trusted_folders.toml")).unwrap_or_default();
        carry_trust(&ctx, &b, &work);
        assert_eq!(of(&b), "", "nobody trusted it");
        trust(&a, work.parent().unwrap());
        carry_trust(&ctx, &b, &work);
        assert!(of(&b).contains("trusted = true") && of(&b).contains("app"), "{}", of(&b));
        let was = of(&b);
        carry_trust(&ctx, &b, &work);
        assert_eq!(of(&b), was);
        trust(&a, &ctx.home);
        carry_trust(&ctx, &b, &ctx.home.join("other"));
        assert_eq!(of(&b), was);
    }
}
