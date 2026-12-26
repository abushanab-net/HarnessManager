//! Operations shared by the CLI and the desktop app. Everything returns plain serializable views.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::harness::{self, Harness};
use crate::model::*;
use crate::projects::Resolver;
use crate::registry::{Kind, McpServer, Profile, Provider, Registry, Route};
use crate::util::{now_ms, valid_name};
use crate::Ctx;

#[derive(Debug, Clone, Serialize)]
pub struct HarnessView {
    pub id: String,
    pub label: String,
    pub installed: bool,
    pub caps: Caps,
}

pub fn harnesses() -> Vec<HarnessView> {
    // every look at the state asked for all six programs, each lookup trying every folder of PATH with every extension
    // shortcut: a tool installed or removed shows here up to five seconds late (the Apps page and a start look for themselves); look each time if that is ever in the way
    static FOUND: Mutex<Option<(std::time::Instant, Vec<bool>)>> = Mutex::new(None);
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    let installed = match found.as_ref() {
        Some((at, v)) if at.elapsed().as_secs() < 5 => v.clone(),
        _ => found.insert((std::time::Instant::now(), harness::all().iter().map(|h| crate::launch::resolve_program(h.id(), h.binary()).is_ok()).collect())).1.clone(),
    };
    harness::all().iter().zip(installed).map(|(h, installed)| HarnessView { id: h.id().into(), label: h.label().into(), installed, caps: h.caps() }).collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileView {
    pub name: String,
    /// The name to show: the label, or the id.
    pub label: String,
    pub harness: String,
    pub harness_label: String,
    pub kind: Kind,
    pub main: bool,
    pub expected_email: Option<String>,
    pub identity: Identity,
    /// The typed email does not match the account that is logged in.
    pub email_mismatch: bool,
    pub quota: Option<Quota>,
    pub running: Vec<RunningConsole>,
    pub tokens_7d: i64,
    pub days_7d: Vec<i64>,
    pub sessions_7d: i64,
    pub last_used: Option<i64>,
    pub home: String,
    pub caps: Caps,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub route: Option<String>,
    pub daily_cap_usd: Option<f64>,
    pub intro: Option<String>,
    pub remote_control: bool,
    pub chrome: bool,
    pub created_at: i64,
}

/// The last `n` calendar days (at least today), oldest first, as "YYYY-MM-DD".
pub fn last_days(n: i64) -> Vec<String> {
    let today = chrono::Local::now().date_naive();
    (0..n.max(1)).rev().map(|i| (today - chrono::Duration::days(i)).format("%Y-%m-%d").to_string()).collect()
}

pub fn profile_view(ctx: &Ctx, p: &Profile) -> ProfileView {
    let h = harness::of(p);
    let identity = h.identity(ctx, p);
    let days = last_days(7);
    let (tokens_7d, days_7d, sessions_7d, last_used) = ctx.db.read(|c| {
        let mut per = vec![0i64; 7];
        let mut st = c.prepare("select day, sum(input+output) from usage_day where profile=? and day>=? group by day")?;
        for r in st.query_map(rusqlite::params![p.name, days[0]], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?.flatten() {
            if let Some(i) = days.iter().position(|d| *d == r.0) { per[i] = r.1; }
        }
        let sessions: i64 = c.query_row("select count(distinct session_id) from usage where profile=? and day>=?", rusqlite::params![p.name, days[0]], |r| r.get(0))?;
        let last: Option<i64> = c.query_row("select max(ts) from usage where profile=?", [&p.name], |r| r.get(0))?;
        Ok((per.iter().sum(), per, sessions, last))
    }).unwrap_or((0, vec![0; 7], 0, None));
    let email_mismatch = match (&p.expected_email(), &identity.email) {
        (Some(want), Some(got)) => !want.eq_ignore_ascii_case(got),
        _ => false,
    };
    // a login that worked and now needs renewing is worth an event, once per change
    if p.kind == Kind::Subscription {
        let now_state = if identity.needs_login { "expired" } else if identity.logged_in { "ok" } else { "out" };
        let key = format!("login:{}", p.name);
        let before = ctx.db.kv_get(&key).ok().flatten();
        if before.as_deref() != Some(now_state) {
            if before.as_deref() == Some("ok") && now_state != "ok" {
                let _ = ctx.db.event("bad", "login", &format!("{}'s login {}. Log in again to use it.", p.label.as_deref().unwrap_or(&p.name), if now_state == "expired" { "expired" } else { "is gone" }));
            }
            let _ = ctx.db.kv_set(&key, now_state);
        }
    }
    let quota = h.quota(ctx, p);
    // every reading is kept (once), for the burn-down and the forecast on Overview
    if let Some(at) = quota.as_ref().and_then(|q| q.fetched_at) {
        for t in &quota.as_ref().unwrap().tiers { let _ = ctx.db.quota_point_of(&p.name, &t.id, t.used, t.resets_at, at, identity.email.as_deref()); }
    }
    let quota = newer_elsewhere(ctx, &p.name, identity.email.as_deref(), quota);
    ProfileView {
        name: p.name.clone(),
        label: p.label.clone().unwrap_or_else(|| p.name.clone()),
        harness: p.harness.clone(),
        harness_label: h.label().into(),
        kind: p.kind,
        main: p.main,
        expected_email: p.email.clone(),
        email_mismatch,
        quota: quota.map(|q| q.as_of(now_ms())),
        running: h.running(ctx, p),
        identity,
        tokens_7d,
        days_7d,
        sessions_7d,
        last_used,
        home: h.home(ctx, p).display().to_string(),
        caps: h.caps(),
        base_url: p.base_url.clone(),
        model: p.model.clone(),
        route: p.route.clone(),
        daily_cap_usd: p.daily_cap_usd,
        intro: p.intro.clone(),
        remote_control: p.remote_control,
        chrome: p.chrome,
        created_at: p.created_at,
    }
}

impl Profile {
    fn expected_email(&self) -> Option<String> { self.email.clone().filter(|e| !e.is_empty()) }
}

/// The account's limits as the newest reading anyone has of them: an account used on another computer was read
/// there later than here, and limits are the account's, not the computer's. Only readings taken for the same login
/// (`account`, its email) count: the same profile name is often another account on another computer.
pub fn newer_elsewhere(ctx: &Ctx, profile: &str, account: Option<&str>, here: Option<Quota>) -> Option<Quota> {
    let Some(account) = account.filter(|a| !a.is_empty()) else { return here };
    let since = here.as_ref().and_then(|q| q.fetched_at).unwrap_or(0);
    let rows: Vec<(String, f64, Option<i64>, i64)> = ctx.db.read(|c| {
        let mut st = c.prepare("select tier, used, resets_at, ts from quota_hist where profile = ?1 and lower(account) = lower(?3) and ts > ?2
            and ts = (select max(ts) from quota_hist where profile = ?1 and lower(account) = lower(?3)) order by rowid")?;
        let v = st.query_map(rusqlite::params![profile, since, account], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }).unwrap_or_default();
    let Some(at) = rows.first().map(|r| r.3) else { return here };
    // the labels this computer gives the same limits; one it has never read gets a plain one
    let label = |id: &str| here.as_ref().and_then(|q| q.tier(id)).map(|t| t.label.clone())
        .unwrap_or_else(|| match id { "session" => "5-hour session".into(), "week" => "Week".into(), other => other.into() });
    Some(Quota { tiers: rows.iter().map(|(id, used, resets_at, _)| QuotaTier { id: id.clone(), label: label(id), used: *used, resets_at: *resets_at }).collect(),
        fetched_at: Some(at), source: "elsewhere".into(), ..here.unwrap_or_default() })
}

pub fn list_views(ctx: &Ctx) -> Result<Vec<ProfileView>> {
    let reg = ctx.registry()?;
    // side by side: each account looks for its running processes and session files
    Ok(std::thread::scope(|s| {
        let views: Vec<_> = reg.profiles.iter().map(|p| s.spawn(move || profile_view(ctx, p))).collect();
        views.into_iter().map(|h| h.join().expect("profile view thread panicked")).collect()
    }))
}

/// Import new usage for every profile. Returns the number of new rows.
pub fn import_usage(ctx: &Ctx) -> Result<usize> {
    // the day's price list first, here in the round: the reads that price something take what is stored
    crate::pricing::refresh(ctx);
    let reg = ctx.registry()?;
    // accounts side by side (each also reads its files on all cores): a first run reads gigabytes of logs
    let results: Vec<(String, Result<usize>)> = std::thread::scope(|s| {
        let running: Vec<_> = reg.profiles.iter().map(|p| s.spawn(move || (p.name.clone(), harness::of(p).import_usage(ctx, p)))).collect();
        running.into_iter().map(|h| h.join().unwrap_or_else(|_| (String::new(), Err(anyhow::anyhow!("import thread panicked"))))).collect()
    });
    let mut n = 0;
    for (name, r) in results {
        match r {
            Ok(k) => n += k,
            Err(e) => crate::log::warn(&format!("usage import for {name}: {e:#}")),
        }
    }
    // rows from before costs were frozen, or whose model the catalog did not know yet, get their price now
    if let Err(e) = ctx.db.price_unpriced(&crate::pricing::load(ctx)) { crate::log::warn(&format!("pricing usage rows: {e:#}")); }
    Ok(n)
}

/// Refresh limits live where the user opted in (Claude, Grok) and the cached numbers are old.
pub fn refresh_quotas(ctx: &Ctx, force: bool) -> Vec<(String, String)> {
    let mut errors = vec![];
    let Ok(reg) = ctx.registry() else { return errors };
    let max_age = ctx.settings.quota_max_age_minutes as i64 * 60_000;
    for p in reg.profiles.iter().filter(|p| matches!(p.harness.as_str(), "claude" | "grok") && p.kind == Kind::Subscription) {
        let (h, grok) = (harness::of(p), p.harness == "grok");
        // an account that was never signed in has nothing to ask with
        if grok && !h.identity(ctx, p).logged_in { continue; }
        let fresh = h.quota(ctx, p).and_then(|q| q.fetched_at).map(|t| now_ms() - t < max_age).unwrap_or(false);
        if fresh && !force { continue; }
        if !force && !ctx.db.kv_get("live_quota").ok().flatten().map(|v| v == "1").unwrap_or(false) { continue; }
        if let Err(e) = if grok { harness::grok::Grok.live_quota(ctx, p) } else { harness::claude::Claude.live_quota(ctx, p) } {
            // the background round drops what this returns: the log is where a stale account says why
            crate::log::warn(&format!("{} limits for {}: {e:#}", h.label(), p.name));
            errors.push((p.name.clone(), format!("{e:#}")));
        }
    }
    // DeepSeek API-key accounts: the prepaid balance, from DeepSeek with the key Harness Manager holds; it costs nothing
    let ds = harness::dsh::Dsh;
    for p in reg.profiles.iter().filter(|p| p.harness == "dsh" && p.kind == Kind::ApiKey && p.base_url.is_none()) {
        if !force && ds.quota(ctx, p).and_then(|q| q.fetched_at).map(|t| now_ms() - t < max_age).unwrap_or(false) { continue; }
        if let Err(e) = ds.live_balance(ctx, p) {
            crate::log::warn(&format!("DeepSeek balance for {}: {e:#}", p.name));
            errors.push((p.name.clone(), format!("{e:#}")));
        }
    }
    // Antigravity answers /usage itself, locally and at no cost, so it needs no opt-in; only the signed-in account can be
    // read. It runs a program that can take seconds, so on its own thread, one at a time: the refresh round never waits.
    static AGY_READING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let agy = harness::agy::Agy;
    let due = reg.profiles.into_iter().find(|p| p.harness == "agy" && p.kind == Kind::Subscription && agy.owns(ctx, p) && agy.signed_in()
        && (force || !agy.quota(ctx, p).and_then(|q| q.fetched_at).map(|t| now_ms() - t < max_age).unwrap_or(false)));
    if let Some(p) = due.filter(|_| !AGY_READING.swap(true, std::sync::atomic::Ordering::SeqCst)) {
        let (data, home) = (ctx.data.clone(), ctx.home.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| Ctx::open_at(&data, &home).and_then(|c| agy.live_quota(&c, &p)));
            if let Ok(Err(e)) = r { crate::log::warn(&format!("Antigravity limits for {}: {e:#}", p.name)); }
            AGY_READING.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }
    errors
}

/// One account's limits read now, by the tools that can be asked: Claude from Anthropic with the login Claude Code
/// saved, Antigravity from its own program. The reading is kept like every other.
pub fn quota_live(ctx: &Ctx, name: &str) -> Result<Quota> {
    let reg = ctx.registry()?;
    let p = reg.get(name)?;
    match (p.harness.as_str(), p.kind) {
        ("claude", Kind::Subscription) => harness::claude::Claude.live_quota(ctx, p),
        ("agy", Kind::Subscription) => harness::agy::Agy.live_quota(ctx, p),
        ("grok", Kind::Subscription) => harness::grok::Grok.live_quota(ctx, p),
        ("dsh", Kind::ApiKey) => harness::dsh::Dsh.live_balance(ctx, p),
        _ => bail!("live limits are only available for Claude, Grok and Antigravity subscription accounts, and DeepSeek API-key accounts (their balance)"),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddRequest {
    pub name: String,
    pub harness: String,
    pub kind: Kind,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub route: Option<String>,
    /// A routed account without a route: the providers it uses, in the order they are tried. It gets a route of its own.
    #[serde(default)]
    pub connections: Vec<String>,
    /// Those of `connections` that are not saved yet, saved with the account or not at all.
    #[serde(default)]
    pub new_connections: Vec<NewConnection>,
    /// See `Profile::intro`: absent keeps the tool's own line, empty removes it, a text replaces it.
    #[serde(default)]
    pub intro: Option<String>,
    #[serde(default)]
    pub main: bool,
}

/// A provider to save, with the key typed for it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewConnection {
    #[serde(flatten)]
    pub provider: Provider,
    #[serde(default)]
    pub key: Option<String>,
}

/// Add an account, with the connections it brings. All of it is saved, or none: a refusal or a failure on the way
/// leaves no provider, route, account or key behind.
pub fn add_profile(ctx: &Ctx, req: AddRequest) -> Result<ProfileView> {
    let h = harness::by_id(&req.harness).context("unknown harness")?;
    let caps = h.caps();
    match req.kind {
        Kind::ApiKey if !caps.api_key => bail!("{} does not take API keys", h.label()),
        Kind::Routed if !caps.routable => bail!("{} cannot be routed", h.label()),
        Kind::ApiKey if req.api_key.as_deref().unwrap_or("").trim().is_empty() => bail!("enter the API key"),
        Kind::Routed if req.route.is_none() && req.connections.is_empty() => bail!("choose a route"),
        Kind::Routed if req.route.is_some() && !req.connections.is_empty() => bail!("choose a route or connections, not both"),
        k if k != Kind::Routed && !(req.connections.is_empty() && req.new_connections.is_empty()) => bail!("only a routed account uses connections"),
        Kind::Subscription if req.intro.is_some() => bail!("{}", NO_INTRO),
        _ => {}
    }
    let _lock = ctx.lock_registry_to_change()?;
    let mut reg = ctx.registry()?;
    if let Some(r) = &req.route {
        if !reg.routes.iter().any(|x| &x.id == r) { bail!("no route named '{r}'"); }
    }
    // the main account (found at the first start, where Antigravity is installed) is the only one that can run
    if req.harness == "agy" && !req.main && !harness::agy::can_swap() {
        bail!("Antigravity keeps one sign-in for the whole computer, and Harness Manager switches it between accounts on Windows only. On this computer Antigravity has one account: its own, {}.",
            reg.profiles.iter().find(|p| p.harness == "agy" && p.main).map(|p| p.name.as_str()).unwrap_or("agy-main"));
    }
    let model = req.model.map(|m| m.trim().to_string()).filter(|m| !m.is_empty());
    // the keys to save, each with where it goes
    let mut keys: Vec<(String, String)> = vec![];
    for c in req.new_connections {
        let (mut pv, key) = (c.provider, c.key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()));
        provider_check(&pv.id, &pv.format, &pv.base_url)?;
        if !req.connections.contains(&pv.id) { bail!("the new connection '{}' is not one the account uses", pv.id); }
        if reg.providers.iter().any(|x| x.id.eq_ignore_ascii_case(&pv.id)) { bail!("a connection named '{}' is already saved", pv.id); }
        pv.models = models_of(&pv.models);
        match key {
            Some(k) => { pv.no_key = false; keys.push((pv.id.clone(), k)); }
            None if pv.no_key => {}
            None => bail!("enter the key of {}", pv.name),
        }
        reg.providers.push(pv);
    }
    let mut route = req.route;
    if !req.connections.is_empty() {
        for (i, id) in req.connections.iter().enumerate() {
            if req.connections[..i].contains(id) { bail!("'{id}' is chosen twice"); }
            if !reg.providers.iter().any(|x| &x.id == id) { bail!("no connection named '{id}'"); }
            if let Some(m) = model.as_ref().filter(|_| i == 0) { list_model(&mut reg, id, m); }
        }
        // a random end: account names repeat between computers, and a synced account finds its route by this id
        let id = format!("{}-{}", req.name.trim(), &random_token()[..8]);
        reg.routes.push(Route { id: id.clone(), mode: "failover".into(), providers: req.connections, default_provider: None, auto: true });
        route = Some(id);
    }
    let p = Profile {
        name: req.name.trim().into(), label: None, harness: req.harness.clone(), kind: req.kind,
        email: req.email.map(|e| e.trim().to_string()).filter(|e| !e.is_empty()),
        main: req.main, base_url: req.base_url.filter(|s| !s.is_empty()), model,
        route, daily_cap_usd: None, intro: req.intro.map(|t| t.trim().to_string()), remote_control: false, chrome: false, created_at: 0,
    };
    reg.add_profile(p.clone())?;
    let own_key = req.api_key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
    let targets: Vec<(String, &str)> = keys.iter().map(|(id, k)| (crate::secrets::provider_target(id), k.as_str()))
        .chain(own_key.iter().map(|k| (crate::secrets::key_target(&p.name), k.as_str()))).collect();
    let before: Vec<Option<String>> = targets.iter().map(|(target, _)| crate::secrets::get_key(target)).collect();
    let saved = (|| {
        for (target, k) in &targets { crate::secrets::set_key(target, k)?; }
        h.prepare(ctx, &p)?;
        ctx.save_registry(&reg)
    })();
    if let Err(e) = saved {
        for ((target, _), was) in targets.iter().zip(&before) { let _ = match was { Some(k) => crate::secrets::set_key(target, k), None => crate::secrets::delete(target) }; }
        return Err(e);
    }
    // as the list keeps it: `add_profile` stamps its creation time, which the vault item is named by
    if let Some(k) = &own_key { crate::sync::vault::note_account(ctx, reg.get(&p.name)?, Some(k)); }
    for (id, k) in &keys { crate::sync::vault::note_provider(ctx, id, Some(k)); }
    Ok(profile_view(ctx, &p))
}

/// The router sends a provider only the models it lists (with none listed, any): the one an account chose joins the list.
fn list_model(reg: &mut Registry, provider: &str, model: &str) {
    if let Some(p) = reg.providers.iter_mut().find(|p| p.id == provider && !p.models.is_empty() && !p.models.iter().any(|m| m == model)) { p.models.push(model.into()); }
}

/// Remove a profile from the registry; `delete_home` also deletes its folder (never a main profile's).
pub fn remove_profile(ctx: &Ctx, name: &str, delete_home: bool) -> Result<()> {
    let _lock = ctx.lock_registry_to_change()?;
    let mut reg = ctx.registry()?;
    let p = reg.remove_profile(name)?;
    // the folder first: deleting it can fail (a console still open), and then the key and login must still be there
    if delete_home && !p.main {
        let home = harness::of(&p).home(ctx, &p);
        if home.exists() {
            // links first, so the main profile's folders behind them are never touched
            for d in crate::shared::LINKED {
                let l = home.join(d);
                if crate::shared::is_link(&l) { crate::shared::remove_link(&l)?; }
            }
            std::fs::remove_dir_all(&home).with_context(|| format!("delete {} (close its consoles and try again)", home.display()))?;
        }
    }
    ctx.save_registry(&reg)?;
    if let Err(e) = crate::secrets::delete(&crate::secrets::key_target(name)) { crate::log::warn(&format!("removed {name}, but its API key stays in {}: {e:#}", crate::secrets::store().name)); }
    else if p.kind == Kind::ApiKey { crate::sync::vault::note_account(ctx, &p, None); }
    // the main profile's saved login is the user's own Antigravity login: never deleted from here
    if p.harness == "agy" && !p.main {
        if let Err(e) = harness::agy::Agy.forget(ctx, name) { crate::log::warn(&format!("removed {name}, but its saved Antigravity login stays: {e:#}")); }
    }
    if let Err(e) = ctx.db.forget_profile(name) { crate::log::warn(&format!("removed {name}, but its usage history stays: {e:#}")); }
    Ok(())
}

/// Why a subscription account has no intro setting.
const NO_INTRO: &str = "a subscription login never passes through the router, so the line its tool names itself with cannot be changed";

/// `intro`: None leaves it as it is; Some(None) goes back to the tool's own line, Some("") removes the line, a text replaces it.
pub fn update_profile(ctx: &Ctx, name: &str, email: Option<String>, base_url: Option<String>, model: Option<String>, intro: Option<Option<String>>) -> Result<()> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    let p = reg.profiles.iter_mut().find(|p| p.name == name).context("no such profile")?;
    if let Some(e) = email { p.email = Some(e).filter(|e| !e.is_empty()); }
    if let Some(u) = base_url { p.base_url = Some(u).filter(|e| !e.is_empty()); }
    if let Some(m) = model { p.model = Some(m).filter(|e| !e.is_empty()); }
    if let Some(i) = intro {
        if i.is_some() && p.kind == Kind::Subscription { bail!("{}", NO_INTRO); }
        p.intro = i.map(|t| t.trim().to_string());
    }
    let (route, model) = (p.route.clone(), p.model.clone());
    let first = reg.routes.iter().find(|r| r.auto && Some(&r.id) == route.as_ref()).and_then(|r| r.providers.first().cloned());
    if let (Some(first), Some(m)) = (first, model) { list_model(&mut reg, &first, &m); }
    ctx.save_registry(&reg)
}

/// Claude Code's `--remote-control` at every start of a Claude subscription account, so the session can be
/// followed in Anthropic's own app.
pub fn set_remote_control(ctx: &Ctx, name: &str, on: bool) -> Result<()> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    let p = reg.profiles.iter_mut().find(|p| p.name == name).context("no such profile")?;
    if on && !(p.harness == "claude" && p.kind == Kind::Subscription) { bail!("Remote Control is for Claude Code accounts that sign in with a subscription"); }
    p.remote_control = on;
    ctx.save_registry(&reg)
}

/// Claude Code's `--chrome` at every start of a Claude subscription account (Claude in Chrome); one start opts out
/// with `--no-chrome`. Claude Code keeps it off for an API key or a setup token, so those cannot turn it on.
pub fn set_chrome(ctx: &Ctx, name: &str, on: bool) -> Result<()> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    let p = reg.profiles.iter_mut().find(|p| p.name == name).context("no such profile")?;
    if on && !(p.harness == "claude" && p.kind == Kind::Subscription) { bail!("Claude in Chrome is for Claude Code accounts that sign in with a subscription"); }
    p.chrome = on;
    ctx.save_registry(&reg)
}

/// A routed account's daily spend cap in US dollars; None or 0 removes it.
pub fn set_daily_cap(ctx: &Ctx, name: &str, cap: Option<f64>) -> Result<()> {
    if let Some(c) = cap { if !c.is_finite() || c < 0.0 { bail!("the cap is an amount in dollars, 0 or more"); } }
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    let p = reg.profiles.iter_mut().find(|p| p.name == name).context("no such profile")?;
    if p.kind != Kind::Routed { bail!("only routed accounts go through the router, so only they can have a cap"); }
    p.daily_cap_usd = cap.filter(|c| *c > 0.0);
    ctx.save_registry(&reg)
}

/// Rename an account in the app. Only the shown name changes: the folder, key and `hrm run <id>` keep the id,
/// so a registry shared with another computer still finds that computer's folders. Empty goes back to the id.
pub fn set_label(ctx: &Ctx, name: &str, label: &str) -> Result<()> {
    let label = label.trim();
    if label.chars().count() > 60 { bail!("keep the name under 60 characters"); }
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    let shown = |p: &Profile| p.label.clone().unwrap_or_else(|| p.name.clone());
    if let Some(o) = reg.profiles.iter().find(|p| p.name != name && (shown(p).eq_ignore_ascii_case(label) || p.name.eq_ignore_ascii_case(label))) {
        bail!("{} already uses the name '{label}'", o.name);
    }
    let p = reg.profiles.iter_mut().find(|p| p.name == name).context("no such profile")?;
    p.label = Some(label.to_string()).filter(|l| !l.is_empty() && l != name);
    ctx.save_registry(&reg)
}

pub fn set_api_key(ctx: &Ctx, name: &str, key: &str) -> Result<()> {
    let reg = ctx.registry()?;
    let p = reg.get(name)?;
    if p.kind != Kind::ApiKey { bail!("'{name}' is not an API-key profile"); }
    crate::secrets::set_key(&crate::secrets::key_target(name), key.trim())?;
    crate::sync::vault::note_account(ctx, p, Some(key.trim()));
    Ok(())
}

/// Delete an account's saved key; with key sync on, the other computers delete their copy too.
pub fn delete_api_key(ctx: &Ctx, name: &str) -> Result<()> {
    crate::secrets::delete(&crate::secrets::key_target(name))?;
    if let Some(p) = ctx.registry()?.profiles.iter().find(|p| p.name == name) { crate::sync::vault::note_account(ctx, p, None); }
    Ok(())
}

/// Spec for running a profile, after making it the active login where the harness needs that.
pub fn launch_spec(ctx: &Ctx, name: &str, args: &[String]) -> Result<crate::launch::LaunchSpec> {
    let reg = ctx.registry()?;
    let p = reg.get(name)?;
    let h = harness::of(p);
    h.prepare(ctx, p)?;
    if !h.caps().parallel_accounts {
        h.activate(ctx, p)?;
    }
    h.launch(ctx, p, args)
}

/// Open a terminal running `hrm run <profile>` (optionally in a folder, with extra args for the harness).
pub fn start(ctx: &Ctx, name: &str, cwd: Option<PathBuf>, extra: &[String]) -> Result<()> { start_as(ctx, name, cwd, extra, None) }

/// `start`, with the owner's choice for this session: permission prompts skipped or asked, whatever the setting says;
/// None: as `Settings::bypass_permissions` says.
pub fn start_as(ctx: &Ctx, name: &str, cwd: Option<PathBuf>, extra: &[String], skip_permissions: Option<bool>) -> Result<()> {
    let reg = ctx.registry()?;
    let p = reg.get(name)?;
    // say so here, not in the terminal that `hrm run` would open and fail in
    if p.harness == "agy" { harness::agy::Agy.check_switch(ctx, p)?; }
    let mut extra = extra.to_vec();
    if let Some(f) = bypass_flag(&p.harness).filter(|f| skip_permissions.unwrap_or(ctx.settings.bypass_permissions) && !extra.iter().any(|a| a == f)) { extra.insert(0, f.into()); }
    let mut args = vec!["run".to_string(), name.to_string()];
    if !extra.is_empty() {
        args.push("--".into());
        args.extend(extra);
    }
    let title = format!("{} · {}", harness::of(p).label(), name);
    crate::launch::open_terminal(&ctx.settings.terminal, &title, &args, cwd.as_deref())
}

/// The tool's own flag that skips its permission prompts, for `Settings::bypass_permissions`; None: the tool has none.
pub fn bypass_flag(harness: &str) -> Option<&'static str> {
    match harness {
        "claude" => Some("--dangerously-skip-permissions"),
        "codex" => Some("--dangerously-bypass-approvals-and-sandbox"),
        "copilot" => Some("--allow-all"),
        "agy" => Some("--dangerously-skip-permissions"),
        // OpenCode 2's flag: it approves what no rule denies
        "opencode" => Some("--auto"),
        "grok" => Some("--always-approve"),
        _ => None,
    }
}

/// Reopen a session in a new terminal, in its own account, in the folder `resume_cwd` gives.
pub fn resume(ctx: &Ctx, profile: &str, session_id: &str, cwd: Option<PathBuf>) -> Result<()> {
    let reg = ctx.registry()?;
    let p = reg.get(profile)?;
    let args = harness::of(p).resume_args(session_id);
    if args.is_empty() { bail!("{} cannot resume sessions", harness::of(p).label()); }
    let cwd = resumed_in(ctx, &reg, profile, session_id, cwd)?;
    start(ctx, profile, cwd, &args)
}

/// `resume`, in VS Code instead of a terminal: `vscode::open_session` says what is answered, and what `closed` is.
pub fn resume_in_code(ctx: &Ctx, profile: &str, session_id: &str, cwd: Option<PathBuf>, closed: bool) -> Result<serde_json::Value> {
    let cwd = resumed_in(ctx, &ctx.registry()?, profile, session_id, cwd)?.context("the session's folder is not on this computer any more, and VS Code opens a session in its folder")?;
    crate::vscode::open_session(ctx, profile, session_id, &cwd, closed)
}

/// The folder a session is resumed in (`resume_cwd`), once it can be resumed here at all.
fn resumed_in(ctx: &Ctx, reg: &Registry, profile: &str, session_id: &str, cwd: Option<PathBuf>) -> Result<Option<PathBuf>> {
    if crate::archive::is_archived(ctx, profile, session_id) { bail!("{}", crate::archive::REFUSAL); }
    // a session only another computer has: its tool here does not know it, and would open an empty terminal
    if let Ok(s) = session_row(ctx, reg, profile, session_id) { ran_here(ctx, &s)?; }
    resume_cwd(ctx, reg, profile, session_id, cwd)
}

/// Refuses the row of a session that ran on another computer: its log file and its tool's record are there.
fn ran_here(ctx: &Ctx, s: &SessionMeta) -> Result<()> {
    if s.archived || s.device.is_empty() || s.device == ctx.db.device { return Ok(()); }
    bail!("this session ran on {}, not on this computer: open it from Sessions, which reads it from there and offers Resume here", s.device_name)
}

/// Where a resumed session's terminal opens: `cwd`, which must be a folder here; without one, the folder the
/// session ran in on this computer while that is still there (else wherever a terminal opens).
fn resume_cwd(ctx: &Ctx, reg: &Registry, profile: &str, session_id: &str, cwd: Option<PathBuf>) -> Result<Option<PathBuf>> {
    Ok(match cwd {
        Some(c) if c.is_dir() => Some(c),
        Some(c) => bail!("{} is not a folder on this computer", c.display()),
        None => session_row(ctx, reg, profile, session_id).ok().filter(|s| s.device == ctx.db.device).map(|s| PathBuf::from(s.cwd)).filter(|c| c.is_dir()),
    })
}

// ---------- usage ----------

#[derive(Debug, Clone, Serialize)]
pub struct UsageSummary {
    pub days: Vec<String>,
    /// profile -> tokens per day (input + output)
    pub by_profile: BTreeMap<String, Vec<i64>>,
    /// profile -> every token per day (input, output, cache reads and cache writes), as the breakdowns count them:
    /// the Usage page's chart by day adds up to its totals with these
    pub all_by_profile: BTreeMap<String, Vec<i64>>,
    pub by_model: Vec<(String, i64)>,
    pub by_project: Vec<(String, i64)>,
    pub total: i64,
    pub cache_read: i64,
    pub cache_write: i64,
}

pub fn usage_summary(ctx: &Ctx, days_back: i64, profile: Option<&str>) -> Result<UsageSummary> { usage_summary_in(ctx, days_back, profile, None) }

/// `usage_summary` of one computer (`scope`: "here" or its id; none or "all" for every computer). `days_back` of 0 or
/// less is all time: every day from the first with usage to today.
pub fn usage_summary_in(ctx: &Ctx, days_back: i64, profile: Option<&str>, scope: Option<&str>) -> Result<UsageSummary> {
    let dv = scope_device(ctx, scope).unwrap_or("").to_string();
    let days_back = if days_back > 0 { days_back } else {
        let first: Option<String> = ctx.db.read(|c| Ok(c.query_row("select min(day) from usage_day where (?1 is null or profile = ?1) and (?2 = '' or device = ?2)", rusqlite::params![profile, dv], |r| r.get(0))?))?;
        let today = chrono::Local::now().date_naive();
        first.and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()).map(|d| (today - d).num_days() + 1).unwrap_or(1).clamp(1, 3660)
    };
    let days = last_days(days_back);
    let from = days[0].clone();
    ctx.db.read(|c| {
        let pf = profile; // NULL means every profile; an exact match, so `dev_1` never counts `dev-1`
        let mut by_profile: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut all_by_profile: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut st = c.prepare("select profile, day, sum(input+output), sum(input+output+cache_read+cache_write) from usage_day where day>=?1 and (?2 is null or profile = ?2) and (?3 = '' or device = ?3) group by profile, day")?;
        for r in st.query_map(rusqlite::params![from, pf, dv], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))?.flatten() {
            let Some(i) = days.iter().position(|d| *d == r.1) else { continue };
            by_profile.entry(r.0.clone()).or_insert_with(|| vec![0; days.len()])[i] += r.2;
            all_by_profile.entry(r.0).or_insert_with(|| vec![0; days.len()])[i] += r.3;
        }
        let pairs = |sql: &str| -> rusqlite::Result<Vec<(String, i64)>> {
            let mut st = c.prepare(sql)?;
            let v = st.query_map(rusqlite::params![from, pf, dv], |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
            v
        };
        let by_model = pairs("select model, sum(input+output) t from usage_day where day>=?1 and (?2 is null or profile = ?2) and (?3 = '' or device = ?3) group by model order by t desc")?;
        let by_project = pairs("select project, sum(input+output) t from usage_day where day>=?1 and (?2 is null or profile = ?2) and (?3 = '' or device = ?3) group by project order by t desc limit 20")?;
        let (total, cr, cw): (i64, i64, i64) = c.query_row("select coalesce(sum(input+output),0), coalesce(sum(cache_read),0), coalesce(sum(cache_write),0) from usage_day where day>=?1 and (?2 is null or profile = ?2) and (?3 = '' or device = ?3)", rusqlite::params![from, pf, dv], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(UsageSummary { days: days.clone(), by_profile, all_by_profile, by_model, by_project, total, cache_read: cr, cache_write: cw })
    })
}

/// Tokens per project for one profile over the last `days_back` days.
pub fn profile_projects(ctx: &Ctx, profile: &str, days_back: i64) -> Result<Vec<(String, String, i64)>> {
    let reg = ctx.registry()?;
    let s = usage_summary(ctx, days_back, Some(profile))?;
    let mut res = Resolver::of(ctx, &reg.projects);
    let mut merged: BTreeMap<String, (String, i64)> = BTreeMap::new();
    for (dir, t) in s.by_project {
        let info = res.resolve(&dir);
        let e = merged.entry(info.key).or_insert((info.name, 0));
        e.1 += t;
    }
    let mut v: Vec<(String, String, i64)> = merged.into_iter().map(|(k, (n, t))| (k, n, t)).collect();
    v.sort_by(|a, b| b.2.cmp(&a.2));
    Ok(v)
}

// ---------- sessions ----------
// The pages read the index (the `sessions` table, kept by `index::refresh`); nothing here touches the tools' folders.

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionFilter {
    #[serde(default)]
    pub harness: Option<String>,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub days: Option<i64>,
    #[serde(default)]
    pub query: Option<String>,
    /// The query is also looked for in what was said: the session files of this computer are read (`text_hits`).
    #[serde(default)]
    pub text: Option<bool>,
    /// Only sessions a console is working in now.
    #[serde(default)]
    pub open: Option<bool>,
    /// Only sessions of one project, by its key.
    #[serde(default)]
    pub project: Option<String>,
    /// Only sessions carrying this tag, their own or their project's.
    #[serde(default)]
    pub tag: Option<String>,
    /// "all" (every computer, the default), "here" (sessions that ran on this one) or one computer's id.
    #[serde(default)]
    pub scope: Option<String>,
    /// One other computer, by its id.
    #[serde(default)]
    pub device: Option<String>,
    /// Sessions last active on one calendar day ("YYYY-MM-DD" in this computer's zone): a date group's rows.
    #[serde(default)]
    pub day: Option<String>,
    /// One session by its id.
    #[serde(default)]
    pub id: Option<String>,
    /// Paging: `per` rows of page `page` (from 0); without `per`, every row.
    #[serde(default)]
    pub per: Option<i64>,
    #[serde(default)]
    pub page: Option<i64>,
    /// Related sessions: "nested" (each under the session that started it, paged by the top ones), "flat" (every
    /// row as before) or "hidden" (only the sessions no other started). None: nested while `related_group` is on, else flat.
    #[serde(default)]
    pub subagents: Option<String>,
}

/// The computer a `scope` keeps to: none for every computer ("all", or no scope), this one for "here", else the
/// computer whose id it is.
pub fn scope_device<'a>(ctx: &'a Ctx, scope: Option<&'a str>) -> Option<&'a str> {
    match scope {
        None | Some("") | Some("all") => None,
        Some("here") => Some(ctx.db.device.as_str()),
        Some(id) => Some(id),
    }
}

/// The SQL that keeps a usage query to the computer of `scope` (`scope_device`), as parameter `?n`.
fn device_clause(ctx: &Ctx, scope: Option<&str>, n: usize) -> (String, String) {
    match scope_device(ctx, scope) {
        Some(d) => (format!("device = ?{n}"), d.to_string()),
        None => (format!("?{n} = ?{n}"), String::new()),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectGroup {
    pub key: String,
    pub name: String,
    pub root: String,
    pub remote: Option<String>,
    pub tokens: i64,
    pub last_active_at: i64,
    pub sessions: Vec<SessionMeta>,
    /// Sessions of the group in the whole filter (`sessions` holds the page's).
    pub total: usize,
}

/// The index as the pages read it: this computer's rows (the scans' cache rows), the other computers' (merged
/// journal rows) and the archived ones, with the promoted columns. `rid` is the rowid the search table knows.
/// Parameter 1 is this computer's id.
const ROWS: &str = "select rowid as rid, key, device, profile, harness, id, title, cwd, started_at, last_active_at, tokens, project_key, project_name, open, 0 as archived, json_extract(json, '$.link') as link, json
      from sessions where device <> ?1 or instr(key, '|') > 0
    union all
    select 0, key, device, profile, harness, id, coalesce(json_extract(json, '$.title'), ''), coalesce(json_extract(json, '$.cwd'), ''), coalesce(json_extract(json, '$.started_at'), 0),
      coalesce(json_extract(json, '$.last_active_at'), 0), coalesce(json_extract(json, '$.tokens'), 0), coalesce(json_extract(json, '$.project_key'), ''), coalesce(json_extract(json, '$.project_name'), ''), 0, 1,
      json_extract(json, '$.link'), json
      from archived";

/// The FTS5 query for a search string: each word as a prefix, all required; empty when there is no word.
fn fts_query(q: &str) -> String {
    q.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(|t| format!("\"{t}\"*")).collect::<Vec<_>>().join(" ")
}

struct Q { w: Vec<String>, p: Vec<rusqlite::types::Value> }
impl Q {
    fn arg(&mut self, v: impl Into<rusqlite::types::Value>) -> String { self.p.push(v.into()); format!("?{}", self.p.len()) }
}

/// The where clause of a filter over `ROWS` and its parameters (the first is this computer's id).
fn filter_sql(ctx: &Ctx, f: &SessionFilter) -> (String, Vec<rusqlite::types::Value>) {
    let mut q = Q { w: vec![], p: vec![ctx.db.device.clone().into()] };
    if let Some(d) = f.days { let a = q.arg(now_ms() - d * 86_400_000); q.w.push(format!("last_active_at >= {a}")); }
    for (col, v) in [("harness", &f.harness), ("profile", &f.profile), ("project_key", &f.project), ("id", &f.id)] {
        if let Some(v) = v { let a = q.arg(v.clone()); q.w.push(format!("{col} = {a}")); }
    }
    if let Some(d) = scope_device(ctx, f.scope.as_deref()) { let a = q.arg(d.to_string()); q.w.push(format!("device = {a}")); }
    else if let Some(d) = &f.device { let a = q.arg(d.clone()); q.w.push(format!("device = {a}")); }
    // open here by the column, open on another computer by its presence (its rows never carry the column)
    if f.open == Some(true) {
        let far: Vec<String> = crate::journal::open_elsewhere(&crate::journal::peers(ctx).unwrap_or_default(), now_ms()).into_iter().collect();
        let a = q.arg(serde_json::to_string(&far).unwrap_or_default());
        q.w.push(format!("(open = 1 or (device <> ?1 and id in (select value from json_each({a}))))"));
    }
    if let Some(t) = &f.tag {
        let (a, b) = (q.arg(t.clone()), q.arg(t.clone()));
        q.w.push(format!("((profile || '/' || id) in (select key from tags where kind = 'session' and tag = {a}) or project_key in (select key from tags where kind = 'project' and tag = {b}))"));
    }
    if let Some(d) = &f.day { let a = q.arg(d.clone()); q.w.push(format!("date(last_active_at / 1000, 'unixepoch', 'localtime') = {a}")); }
    // with families off (and no choice in the filter), OpenCode's child sessions stay out, as they did before (KL-9)
    if f.subagents.is_none() && !ctx.settings.related_group { q.w.push("not (harness = 'opencode' and coalesce(json_extract(link, '$.source'), '') = 'tool')".into()); }
    if let Some(s) = f.query.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        let (a, b) = (q.arg(s.clone()), q.arg(s.clone()));
        let mut parts = vec![format!("instr(lower(title), {a}) > 0"), format!("instr(lower(id), {b}) > 0")];
        let fts = fts_query(&s);
        if !fts.is_empty() { let c = q.arg(fts); parts.push(format!("rid in (select rowid from sessions_fts where sessions_fts match {c})")); }
        if f.text == Some(true) {
            let d = q.arg(serde_json::to_string(&text_hits(ctx, f, &s)).unwrap_or_default());
            parts.push(format!("key in (select value from json_each({d}))"));
        }
        q.w.push(format!("({})", parts.join(" or ")));
    }
    (if q.w.is_empty() { "1".into() } else { q.w.join(" and ") }, q.p)
}

/// Tools whose sessions are one text file each, which the conversation search reads.
const TEXT_TOOLS: &str = "'claude', 'codex', 'pi', 'omp', 'dsh', 'copilot', 'grok'";

/// What the conversation search found for the text last searched: index key -> its file holds it. One search reads
/// the sessions a few times (its rows, its total, each tool's count): each file is read once, and again after a minute.
static TEXT_SEEN: std::sync::Mutex<Option<(String, std::time::Instant, HashMap<String, bool>)>> = std::sync::Mutex::new(None);

/// The index keys of this computer's sessions, among those the filter's other choices leave, whose file holds
/// `needle` (lower case). The tools' files are only read, and nothing they say is kept beyond the search: no copy of
/// a conversation (a password typed in one, say) goes into the index.
fn text_hits(ctx: &Ctx, f: &SessionFilter, needle: &str) -> Vec<String> {
    let rest = SessionFilter { query: None, text: None, per: None, page: None, ..f.clone() };
    let (w, p) = filter_sql(ctx, &rest);
    let keys: Vec<String> = ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select key from ({ROWS}) where {w} and device = ?1 and archived = 0 and instr(key, '|') > 0 and harness in ({TEXT_TOOLS})"))?;
        let v = st.query_map(rusqlite::params_from_iter(p), |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }).unwrap_or_default();
    let mut seen = TEXT_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !matches!(&*seen, Some((n, at, _)) if n == needle && at.elapsed() < std::time::Duration::from_secs(60)) { *seen = Some((needle.into(), std::time::Instant::now(), HashMap::new())); }
    let Some((_, _, known)) = seen.as_mut() else { return vec![] };
    // `<harness>|<profile>|<path>`: the file is the key's third part
    let todo: HashMap<PathBuf, String> = keys.iter().filter(|k| !known.contains_key(*k)).filter_map(|k| Some((PathBuf::from(k.splitn(3, '|').nth(2)?), k.clone()))).collect();
    let files: Vec<PathBuf> = todo.keys().cloned().collect();
    let found = files_holding(&files, needle);
    for (f, k) in todo { known.insert(k, found.contains(&f)); }
    keys.into_iter().filter(|k| known.get(k) == Some(&true)).collect()
}

/// The files that hold `needle` (lower case), ASCII letters in any case, as typed or as JSON writes it (quotes,
/// backslashes and line breaks escaped). Read in parallel, in blocks: a session file can be hundreds of MB; a `.zst`
/// one is read through zstd.
fn files_holding(files: &[PathBuf], needle: &str) -> std::collections::HashSet<PathBuf> {
    use std::io::Read;
    let json = serde_json::to_string(needle).unwrap_or_default();
    let mut forms = vec![needle.as_bytes().to_vec()];
    if let Some(j) = json.get(1..json.len().saturating_sub(1)).filter(|j| *j != needle) { forms.push(j.as_bytes().to_vec()); }
    let finders: Vec<memchr::memmem::Finder> = forms.iter().map(|n| memchr::memmem::Finder::new(n)).collect();
    let longest = forms.iter().map(Vec::len).max().unwrap_or(0);
    let holds = |path: &Path| -> bool {
        let Ok(file) = std::fs::File::open(path) else { return false };
        // Codex compresses its older rollouts, DeepSeek Harness all its logs
        let mut file: Box<dyn Read> = if crate::harness::parse::is_zst(path) { match zstd::Decoder::new(file) { Ok(d) => Box::new(d), Err(_) => return false } } else { Box::new(file) };
        let mut buf = vec![0u8; (4 << 20).max(longest * 2)];
        let mut keep = 0;
        loop {
            let n = match file.read(&mut buf[keep..]) { Ok(0) | Err(_) => return false, Ok(n) => n };
            let end = keep + n;
            buf[keep..end].make_ascii_lowercase();
            if finders.iter().any(|x| x.find(&buf[..end]).is_some()) { return true; }
            // a match across two blocks: the tail of this one starts the next
            keep = longest.saturating_sub(1).min(end);
            buf.copy_within(end - keep..end, 0);
        }
    };
    let mut out = std::collections::HashSet::new();
    let _ = crate::harness::parse::each_file_parallel(files, |f| holds(f).then(|| f.to_path_buf()), |hit| { out.extend(hit); Ok(()) });
    out
}

/// A row of the index without its JSON: enough to group, count, sum and tie to its parent. `key` is the row's own.
#[derive(Debug, Clone)]
struct Lite { key: String, device: String, profile: String, harness: String, id: String, project_key: String, project_name: String, tokens: i64, started_at: i64, last_active_at: i64,
    open: bool, archived: bool, link: Option<Link> }

impl Lite {
    /// Its session key, as links name it.
    fn skey(&self) -> String { format!("{}/{}/{}", self.harness, self.profile, self.id) }
}

/// The rows a filter matches, newest first, paged when the filter says so; the JSON only when asked for.
fn rows(ctx: &Ctx, f: &SessionFilter, with_json: bool) -> Result<Vec<(Lite, String)>> {
    let (w, p) = filter_sql(ctx, f);
    let (limit, offset) = (f.per.unwrap_or(-1), f.per.map(|per| per * f.page.unwrap_or(0).max(0)).unwrap_or(0));
    rows_where(ctx, &format!("{w} order by last_active_at desc, archived, key limit {limit} offset {offset}"), p, with_json)
}

/// The rows a where clause over `ROWS` leaves (`p`: its parameters, the first this computer's id).
fn rows_where(ctx: &Ctx, w: &str, p: Vec<rusqlite::types::Value>, with_json: bool) -> Result<Vec<(Lite, String)>> {
    let json = if with_json { "json" } else { "''" };
    ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select device, profile, harness, id, project_key, project_name, tokens, last_active_at, open, archived, {json}, key, started_at, link from ({ROWS}) where {w}"))?;
        let v = st.query_map(rusqlite::params_from_iter(p), |r| Ok((Lite { device: r.get(0)?, profile: r.get(1)?, harness: r.get(2)?, id: r.get(3)?, project_key: r.get(4)?, project_name: r.get(5)?,
            tokens: r.get(6)?, last_active_at: r.get(7)?, open: r.get::<_, i64>(8)? != 0, archived: r.get::<_, i64>(9)? != 0, key: r.get(11)?, started_at: r.get(12)?,
            link: r.get::<_, Option<String>>(13)?.and_then(|l| serde_json::from_str(&l).ok()) }, r.get::<_, String>(10)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })
}

/// How a filter lists related sessions: its own `subagents`, else nested while `related_group` is on.
fn mode(ctx: &Ctx, f: &SessionFilter) -> Result<&'static str> {
    Ok(match f.subagents.as_deref() {
        None => if ctx.settings.related_group { "nested" } else { "flat" },
        Some("nested") => "nested",
        Some("flat") => "flat",
        Some("hidden") => "hidden",
        Some(m) => bail!("subagents is nested, flat or hidden, not {m}"),
    })
}

/// Every session's link and family, over the whole index (whatever the filter: a family is counted whole).
/// The family graph of the whole index, built once by a read that lists, counts and groups (the app's `sessions`).
pub fn family_graph(ctx: &Ctx) -> Result<crate::links::Graph> { ensure_index(ctx)?; graph(ctx) }

#[cfg(test)]
thread_local! {
    /// Test seam: how many times this thread read the whole index for the family graph.
    pub(crate) static GRAPHS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn graph(ctx: &Ctx) -> Result<crate::links::Graph> {
    #[cfg(test)]
    GRAPHS.with(|n| n.set(n.get() + 1));
    let me = ctx.db.device.clone();
    let all = rows(ctx, &SessionFilter::default(), false)?;
    let open: std::collections::HashSet<String> = all.iter().filter(|(l, _)| l.open && !l.archived).map(|(l, _)| l.skey()).collect();
    let nodes = all.into_iter().map(|(l, _)| crate::links::Node {
        key: l.skey(), local: l.device == me && !l.archived, tokens: l.tokens, started: l.started_at,
        open: !l.archived && (l.open || crate::links::sub_agent_running(&l.key, l.link.as_ref(), l.last_active_at, &open)), link: l.link }).collect();
    Ok(crate::links::Graph::new(ctx, nodes))
}

/// The rows in the order a nested list shows them, each with the position of its family's top row (its own when it is
/// one): a row whose parent is not among them is a top row, followed by the rows below it, depth first in start order.
/// `hidden`: the rows that have no parent at all, each its own top.
fn arrange(all: Vec<Lite>, hidden: bool, g: &crate::links::Graph) -> Vec<(Lite, usize)> {
    if hidden { return all.into_iter().filter(|l| g.parent(&l.skey()).is_none()).enumerate().map(|(i, l)| (l, i)).collect(); }
    let keys: Vec<String> = all.iter().map(|l| l.skey()).collect();
    let at: HashMap<&str, usize> = keys.iter().enumerate().rev().map(|(i, k)| (k.as_str(), i)).collect();
    let up = |i: usize| g.parent(&keys[i]).and_then(|p| at.get(p).copied()).filter(|&p| p != i);
    let mut kids: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..all.len() { if let Some(p) = up(i) { kids.entry(p).or_default().push(i); } }
    for v in kids.values_mut() { v.sort_by_key(|&i| (all[i].started_at, i)); }
    let (mut done, mut order) = (vec![false; all.len()], Vec::with_capacity(all.len()));
    for i in 0..all.len() {
        if done[i] { continue; }
        // a top row: none of its parents is listed, or its parents come round to it (a loop shows from its first row)
        let (mut k, mut seen) = (i, std::collections::HashSet::new());
        let top = loop {
            match up(k) { None => break k == i, Some(p) if p == i => break true, Some(p) if !seen.insert(p) => break false, Some(p) => k = p }
        };
        if !top { continue; }
        let (head, mut stack) = (order.len(), vec![i]);
        while let Some(k) = stack.pop() {
            if std::mem::replace(&mut done[k], true) { continue; }
            order.push((k, head));
            stack.extend(kids.get(&k).into_iter().flatten().rev().filter(|&&c| !done[c]));
        }
    }
    let mut all: Vec<Option<Lite>> = all.into_iter().map(Some).collect();
    order.into_iter().filter_map(|(i, r)| Some((all[i].take()?, r))).collect()
}

/// The rows a filter lists, in order, each with the position of its family's top row in the list (its own when it is
/// one), with the JSON when asked. Flat pages in SQL as before; nested and hidden page by the top rows, so a family is
/// never cut and the rows below a top row do not count.
fn listed(ctx: &Ctx, f: &SessionFilter, g: &crate::links::Graph, with_json: bool) -> Result<Vec<(Lite, String, usize)>> {
    let m = mode(ctx, f)?;
    if m == "flat" { return Ok(rows(ctx, f, with_json)?.into_iter().enumerate().map(|(i, (l, j))| (l, j, i)).collect()); }
    let all: Vec<Lite> = rows(ctx, &SessionFilter { per: None, page: None, ..f.clone() }, false)?.into_iter().map(|(l, _)| l).collect();
    let order = arrange(all, m == "hidden", g);
    let tops: Vec<usize> = order.iter().enumerate().filter(|(i, (_, r))| i == r).map(|(i, _)| i).collect();
    let (from, to) = match f.per {
        Some(per) => {
            let a = (per.max(0) * f.page.unwrap_or(0).max(0)) as usize;
            (tops.get(a).copied().unwrap_or(order.len()), tops.get(a + per.max(0) as usize).copied().unwrap_or(order.len()))
        }
        None => (0, order.len()),
    };
    let page: Vec<(Lite, usize)> = order.into_iter().skip(from).take(to - from).map(|(l, r)| (l, r - from)).collect();
    let mut json: HashMap<(String, bool), String> = HashMap::new();
    if with_json && !page.is_empty() {
        let keys = serde_json::to_string(&page.iter().map(|(l, _)| &l.key).collect::<Vec<_>>())?;
        json = ctx.db.read(|c| {
            let mut st = c.prepare(&format!("select key, archived, json from ({ROWS}) where key in (select value from json_each(?2))"))?;
            let v = st.query_map(rusqlite::params![ctx.db.device, keys], |r| Ok(((r.get(0)?, r.get::<_, i64>(1)? != 0), r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
            Ok(v)
        })?;
    }
    Ok(page.into_iter().map(|(l, r)| { let j = json.remove(&(l.key.clone(), l.archived)).unwrap_or_default(); (l, j, r) }).collect())
}

/// The top rows of a filter (its paging apart): what a nested or hidden list counts.
fn top_rows(ctx: &Ctx, f: &SessionFilter, g: Option<&crate::links::Graph>) -> Result<Vec<Lite>> {
    let own;
    let g = match g { Some(g) => g, None => { own = graph(ctx)?; &own } };
    Ok(listed(ctx, &SessionFilter { per: None, page: None, ..f.clone() }, g, false)?.into_iter().enumerate().filter(|(i, (_, _, r))| i == r).map(|(_, (l, _, _))| l).collect())
}

/// How many sessions a filter matches (its paging apart); nested and hidden count the top rows.
pub fn sessions_total(ctx: &Ctx, f: &SessionFilter) -> Result<i64> { sessions_total_in(ctx, f, None) }
/// `sessions_total` with the family graph a read already built (`family_graph`), so one read builds it once (KL-8).
pub fn sessions_total_in(ctx: &Ctx, f: &SessionFilter, g: Option<&crate::links::Graph>) -> Result<i64> {
    if mode(ctx, f)? != "flat" { return Ok(top_rows(ctx, f, g)?.len() as i64); }
    let (w, p) = filter_sql(ctx, f);
    ctx.db.read(|c| Ok(c.query_row(&format!("select count(*) from ({ROWS}) where {w}"), rusqlite::params_from_iter(p), |r| r.get(0))?))
}

/// How many sessions a filter matches for each tool, the filter's own tool apart: the counts beside the tools of
/// Sessions' tool filter, which say what choosing another tool would list. Nested and hidden count the top rows.
pub fn sessions_by_tool(ctx: &Ctx, f: &SessionFilter) -> Result<std::collections::BTreeMap<String, i64>> { sessions_by_tool_in(ctx, f, None) }
/// `sessions_by_tool` with the family graph a read already built.
pub fn sessions_by_tool_in(ctx: &Ctx, f: &SessionFilter, g: Option<&crate::links::Graph>) -> Result<std::collections::BTreeMap<String, i64>> {
    let f = SessionFilter { harness: None, per: None, page: None, ..f.clone() };
    if mode(ctx, &f)? != "flat" {
        let mut by = BTreeMap::new();
        for l in top_rows(ctx, &f, g)? { *by.entry(l.harness).or_insert(0) += 1; }
        return Ok(by);
    }
    let (w, p) = filter_sql(ctx, &f);
    ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select harness, count(*) from ({ROWS}) where {w} group by harness"))?;
        let v = st.query_map(rusqlite::params_from_iter(p), |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })
}

/// A first launch with an empty index reads the folders now; after that the background refresh keeps it.
fn ensure_index(ctx: &Ctx) -> Result<()> {
    if ctx.db.kv_get("index:refreshed_at")?.is_none() { crate::index::refresh(ctx, crate::index::Scope::All)?; }
    Ok(())
}

/// The project table the refresh keeps: key to (name, root, remote).
type ProjectIndex = HashMap<String, (String, String, Option<String>)>;
fn project_index(ctx: &Ctx) -> Result<ProjectIndex> {
    ctx.db.read(|c| {
        let mut st = c.prepare("select key, name, root, remote from project_index")?;
        let m = st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?.flatten().collect();
        Ok(m)
    })
}

/// The rows as the pages show them: tags, the computer's name, what is open here or elsewhere, whether a session
/// from another computer can be resumed here, the archived mark, and the link and family that hold. A row whose JSON
/// does not read is None, so the rows keep their places.
/// `roots`: `transcripts::roots_here`, worked out at most once for all the lists of one read (Projects decorates one per card).
fn decorate(ctx: &Ctx, reg: &Registry, list: Vec<(Lite, String)>, g: &crate::links::Graph, roots: &std::cell::OnceCell<HashMap<String, String>>) -> Result<Vec<Option<SessionMeta>>> {
    let stags = ctx.db.tags_of("session").unwrap_or_default();
    let peers = crate::journal::peers(ctx).unwrap_or_default();
    let elsewhere = crate::journal::open_elsewhere(&peers, now_ms());
    let names = crate::journal::device_names(ctx);
    let forks = crate::transcripts::forks(ctx);
    let me = &ctx.db.device;
    let none = HashMap::new();
    let roots = if list.iter().any(|(l, _)| l.device != *me && !l.archived) { roots.get_or_init(|| crate::transcripts::roots_here(ctx).unwrap_or_default()) } else { &none };
    let mut out = Vec::with_capacity(list.len());
    for (l, json) in list {
        let Ok(mut m) = serde_json::from_str::<SessionMeta>(&json) else { out.push(None); continue };
        let key = l.skey();
        m.link = g.link(&key);
        m.children = g.children(&key);
        m.device = l.device;
        m.device_name = names.get(&m.device).cloned().unwrap_or_else(|| m.device.clone());
        if !l.project_key.is_empty() { m.project_key = l.project_key; m.project_name = l.project_name; }
        m.tags = stags.get(&format!("{}/{}", m.profile, m.id)).cloned().unwrap_or_default();
        m.open = (l.open || g.is_open(&key)) && !l.archived;
        m.open_elsewhere = !l.archived && elsewhere.contains(&m.id);
        if l.archived {
            m.archived = true;
            // null: Restore puts it back here (its copy is reachable and its account is here); else why not
            m.resumable = crate::archive::unrestorable(reg, &m).map(|w| serde_json::json!(w));
        } else if m.device != *me {
            m.resumable = Some(crate::transcripts::resumable(&m, roots, reg));
        } else {
            // from another computer: its name; from another account here: that account's
            m.continued_from = forks.get(&crate::db::session_key(&m)).and_then(|d| match d.strip_prefix("account:") {
                Some(a) => Some(format!("account {}", reg.profiles.iter().find(|p| p.name == a).and_then(|p| p.label.clone()).unwrap_or_else(|| a.to_string()))),
                None => names.get(d).cloned(),
            });
        }
        // a Claude Code sub-agent runs inside its parent's session and has none of its own to resume
        if m.harness == "claude" && m.id.contains(".agent-") { m.resumable = Some(serde_json::json!(false)); }
        out.push(Some(m));
    }
    Ok(out)
}

/// The sessions a filter matches, newest first (the page's when the filter pages); nested, each family together.
pub fn sessions(ctx: &Ctx, f: &SessionFilter) -> Result<Vec<SessionMeta>> {
    ensure_index(ctx)?;
    sessions_in(ctx, f, &graph(ctx)?)
}

/// `sessions` with the family graph a read already built, so one call reads the whole index once. A caller that only
/// names sessions (their tool, computer, title) gives an empty graph: the rows then carry no link or family.
pub fn sessions_in(ctx: &Ctx, f: &SessionFilter, g: &crate::links::Graph) -> Result<Vec<SessionMeta>> {
    ensure_index(ctx)?;
    let reg = ctx.registry()?;
    let list = listed(ctx, f, g, true)?.into_iter().map(|(l, j, _)| (l, j)).collect();
    Ok(decorate(ctx, &reg, list, g, &Default::default())?.into_iter().flatten().collect())
}

/// The rows of the sessions `keys` name (`<harness>/<profile>/<id>`), by key: one read through the index on the id for
/// them all, where a `sessions` call for each scanned the whole index. This computer's own copy of a session first,
/// as `session_row`.
pub fn sessions_of(ctx: &Ctx, reg: &Registry, g: &crate::links::Graph, keys: &[String]) -> Result<HashMap<String, SessionMeta>> {
    let ids = serde_json::to_string(&keys.iter().filter_map(|k| k.splitn(3, '/').nth(2)).collect::<Vec<_>>())?;
    let list = rows_where(ctx, "id in (select value from json_each(?2)) order by last_active_at desc, archived, key", vec![ctx.db.device.clone().into(), ids.into()], true)?
        .into_iter().filter(|(l, _)| keys.contains(&l.skey())).collect();
    let mut out: HashMap<String, SessionMeta> = HashMap::new();
    for s in decorate(ctx, reg, list, g, &Default::default())?.into_iter().flatten() {
        let k = crate::db::session_key(&s);
        if !out.contains_key(&k) || (s.device == ctx.db.device && out[&k].device != ctx.db.device) { out.insert(k, s); }
    }
    Ok(out)
}

/// The latest `per` sessions of each pinned project, of every computer, by the project's key: what the Projects page
/// lists on its cards. One read of the family graph serves them all (a `sessions` call per card built it each time).
pub fn pinned_recent(ctx: &Ctx, per: i64) -> Result<HashMap<String, Vec<SessionMeta>>> {
    ensure_index(ctx)?;
    let g = graph(ctx)?;
    let roots = Default::default();
    let mut out = HashMap::new();
    let aliases = ctx.registry()?.projects;
    for key in ctx.settings.pinned_projects.iter().map(|k| crate::projects::merged(&aliases, k)) {
        let f = SessionFilter { project: Some(key.clone()), per: Some(per), page: Some(0), ..Default::default() };
        let rows: Vec<SessionMeta> = grouped_in(ctx, &f, "date", Some(&g), &roots)?.into_iter().flat_map(|g| g.sessions).take(per.max(0) as usize).collect();
        out.insert(key, rows);
    }
    Ok(out)
}

/// A session's whole family, for the timeline: `{root, members: [...]}`, the top session first and then everything
/// below it, depth first in start order. `key`: any session of the family, `<harness>/<profile>/<id>`.
pub fn session_family(ctx: &Ctx, key: &str) -> Result<serde_json::Value> {
    ensure_index(ctx)?;
    let g = graph(ctx)?;
    if !g.knows(key) { bail!("no session {key} in the index"); }
    let root = g.root(key);
    let members: Vec<(String, u32)> = std::iter::once((root.clone(), 0)).chain(g.below(&root)).collect();
    let keys = serde_json::to_string(&members.iter().map(|(k, _)| k).collect::<Vec<_>>())?;
    // a session archived and here again has two rows, and so has one continued here from another computer: the one here wins
    let rows: HashMap<String, serde_json::Value> = ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select harness || '/' || profile || '/' || id, title, harness, profile, started_at, last_active_at, open and not archived, tokens,
            coalesce(json_extract(json, '$.messages'), 0), device, archived from ({ROWS}) where (harness || '/' || profile || '/' || id) in (select value from json_each(?2)) order by archived desc, device = ?1"))?;
        let v = st.query_map(rusqlite::params![ctx.db.device, keys], |r| Ok((r.get::<_, String>(0)?, serde_json::json!({"title": r.get::<_, String>(1)?, "harness": r.get::<_, String>(2)?,
            "profile": r.get::<_, String>(3)?, "started_at": r.get::<_, i64>(4)?, "last_active_at": r.get::<_, i64>(5)?, "open": r.get::<_, i64>(6)? != 0, "tokens": r.get::<_, i64>(7)?,
            "messages": r.get::<_, i64>(8)?, "device": r.get::<_, String>(9)?, "archived": r.get::<_, i64>(10)? != 0}))))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })?;
    let members: Vec<serde_json::Value> = members.into_iter().filter_map(|(k, depth)| {
        let mut m = rows.get(&k)?.clone();
        let l = g.link(&k);
        for (f, v) in [("kind", l.as_ref().map(|l| serde_json::json!(l.kind))), ("source", l.as_ref().map(|l| serde_json::json!(l.source))), ("label", l.as_ref().and_then(|l| l.label.clone()).map(serde_json::Value::from)),
            ("task", l.as_ref().and_then(|l| l.task.clone()).map(serde_json::Value::from)), ("parent", l.as_ref().map(|l| serde_json::json!(l.parent))),
            ("tool_use_id", l.as_ref().and_then(|l| l.tool_use_id.clone()).map(serde_json::Value::from))] {
            m[f] = v.unwrap_or(serde_json::Value::Null);
        }
        if g.is_open(&k) { m["open"] = serde_json::json!(true); }
        m["key"] = serde_json::json!(k);
        m["depth"] = serde_json::json!(depth);
        Some(m)
    }).collect();
    Ok(serde_json::json!({"root": root, "members": members}))
}

/// Tie one session to another by your hand (`<harness>/<profile>/<id>` both): refused for itself, a session not in
/// the index, or one below it (a loop). It holds over what the tools and Harness Manager say.
pub fn session_link_set(ctx: &Ctx, child: &str, parent: &str) -> Result<()> {
    ensure_index(ctx)?;
    graph(ctx)?.set(ctx, child, parent)
}

/// Rename one of this computer's Claude Code or Codex sessions with the record its tool's own rename writes, so the
/// tool's resume list shows the name too: Claude Code's `/rename` line at the end of the session's log, Codex's line
/// in `session_index.jsonl` of its home. Refused while the session is open (its tool is writing that log).
pub fn rename_session(ctx: &Ctx, profile: &str, session_id: &str, name: &str) -> Result<()> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() { bail!("the name is empty"); }
    if name.chars().count() > 200 { bail!("the name is longer than 200 characters"); }
    let reg = ctx.registry()?;
    let p = reg.get(profile)?;
    let s = session_row(ctx, &reg, profile, session_id)?;
    if s.device != ctx.db.device || s.archived { bail!("only a session of this computer that is not archived can be renamed"); }
    // by its file: a link moved by hand no longer says sub-agent
    if p.harness == "claude" && crate::harness::claude::sub_agent(Path::new(&s.source_path)).is_some() { bail!("a sub-agent has no name of its own in its tool; rename the session that started it"); }
    // DeepSeek Harness: through its web server, which writes the name into the session's log itself, open or not
    if p.harness == "dsh" {
        crate::mail::dsh::rename(ctx, profile, &s.id, &name)?;
        let key = format!("dsh|{profile}|{}", s.source_path);
        if let Some((mtime, len, mut meta)) = ctx.db.sessions_cached_for(&key)?.remove(&key) { meta.title = name.clone(); ctx.db.put_session(&key, &meta, mtime, len)?; }
        crate::log::info(&format!("sessions: {profile}/{session_id} renamed"));
        return Ok(());
    }
    if s.open { bail!("the session is open: rename it once it is closed, or with /rename inside it"); }
    // Grok keeps the name in the session's summary, not in its log
    if p.harness == "grok" {
        let log = PathBuf::from(&s.source_path);
        harness::grok::rename(&log, &name)?;
        let key = format!("grok|{profile}|{}", s.source_path);
        if let Some((mtime, len, mut meta)) = ctx.db.sessions_cached_for(&key)?.remove(&key) { meta.title = name.clone(); ctx.db.put_session(&key, &meta, mtime, len)?; }
        crate::log::info(&format!("sessions: {profile}/{session_id} renamed"));
        return Ok(());
    }
    let (file, line) = match p.harness.as_str() {
        "claude" => (PathBuf::from(&s.source_path), serde_json::json!({"type": "custom-title", "customTitle": name, "sessionId": s.id})),
        "codex" => (harness::of(p).home(ctx, p).join("session_index.jsonl"),
            serde_json::json!({"id": s.id, "thread_name": name, "updated_at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true)})),
        // Pi names a session with an entry chained to the last one, as its /name writes it
        "pi" => {
            let file = PathBuf::from(&s.source_path);
            let last = crate::harness::parse::read_text(&file)?.lines().rev().find_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()?["id"].as_str().map(String::from));
            let id: String = crate::util::uuid4().chars().filter(|c| c.is_ascii_hexdigit()).take(8).collect();
            (file, serde_json::json!({"type": "session_info", "id": id, "parentId": last, "timestamp": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true), "name": name}))
        }
        _ => bail!("{} sessions cannot be renamed; Claude Code, Codex, Grok and Pi ones can", harness::of(p).label()),
    };
    // appended, as the tools do: a last line without its end gets one first
    let mut f = std::fs::OpenOptions::new().create(true).read(true).append(true).open(&file).with_context(|| format!("open {}", file.display()))?;
    let mut last = [b'\n'];
    if f.metadata()?.len() > 0 { f.seek(SeekFrom::End(-1))?; f.read_exact(&mut last)?; }
    let ends = last[0] == b'\n';
    f.write_all(format!("{}{line}\n", if ends { "" } else { "\n" }).as_bytes())?;
    // the index row now; the next scan reads the same name from the tool's record
    let key = format!("{}|{profile}|{}", p.harness, s.source_path);
    if let Some((mtime, len, mut meta)) = ctx.db.sessions_cached_for(&key)?.remove(&key) {
        meta.title = name.clone();
        ctx.db.put_session(&key, &meta, mtime, len)?;
    }
    crate::log::info(&format!("sessions: {profile}/{session_id} renamed"));
    Ok(())
}

/// Untie a session by your hand: it stands alone whatever the tools and Harness Manager say, until tied again.
pub fn session_link_clear(ctx: &Ctx, child: &str) -> Result<()> {
    ensure_index(ctx)?;
    if !graph(ctx)?.knows(child) { bail!("no session {child} in the index"); }
    crate::links::clear(ctx, child)
}

/// The group keys of a row: one, or one per tag (its own and its project's; none is "untagged").
fn group_keys(by: &str, l: &Lite, stags: &HashMap<String, Vec<String>>, ptags: &HashMap<String, Vec<String>>, pindex: &ProjectIndex) -> Vec<(String, String, String, Option<String>)> {
    match by {
        "tag" => {
            let mut tags: Vec<String> = stags.get(&format!("{}/{}", l.profile, l.id)).into_iter().flatten().chain(ptags.get(&l.project_key).into_iter().flatten()).cloned().collect();
            tags.sort();
            tags.dedup();
            if tags.is_empty() { tags.push(String::new()); }
            tags.into_iter().map(|t| (t.clone(), if t.is_empty() { "untagged".to_string() } else { t }, String::new(), None)).collect()
        }
        "date" => {
            let d = chrono::DateTime::from_timestamp_millis(l.last_active_at).map(|d| d.with_timezone(&chrono::Local));
            vec![(d.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(), d.map(|d| d.format("%A %-d %B %Y").to_string()).unwrap_or_default(), String::new(), None)]
        }
        "account" => vec![(l.profile.clone(), l.profile.clone(), String::new(), None)],
        "tool" => vec![(l.harness.clone(), harness::by_id(&l.harness).map(|h| h.label().to_string()).unwrap_or_default(), String::new(), None)],
        _ => match pindex.get(&l.project_key) {
            Some((name, root, remote)) => vec![(l.project_key.clone(), name.clone(), root.clone(), remote.clone())],
            None => vec![(l.project_key.clone(), if l.project_name.is_empty() { l.project_key.clone() } else { l.project_name.clone() }, String::new(), None)],
        },
    }
}

/// Sessions grouped by "project" (default), "date", "account", "tool" or "tag", most recently active group first.
/// With paging, the groups of the page's rows, each with the whole filter's count and tokens in `total`/`tokens`.
/// Nested, a row below another goes in its top row's groups, and `total` counts the top rows.
pub fn grouped_sessions(ctx: &Ctx, f: &SessionFilter, by: &str) -> Result<Vec<ProjectGroup>> { grouped_sessions_in(ctx, f, by, None) }
/// `grouped_sessions` with the family graph a read already built.
pub fn grouped_sessions_in(ctx: &Ctx, f: &SessionFilter, by: &str, g: Option<&crate::links::Graph>) -> Result<Vec<ProjectGroup>> { grouped_in(ctx, f, by, g, &Default::default()) }
fn grouped_in(ctx: &Ctx, f: &SessionFilter, by: &str, g: Option<&crate::links::Graph>, roots: &std::cell::OnceCell<HashMap<String, String>>) -> Result<Vec<ProjectGroup>> {
    ensure_index(ctx)?;
    let reg = ctx.registry()?;
    let own;
    let graph = match g { Some(g) => g, None => { own = graph(ctx)?; &own } };
    let page = listed(ctx, f, &graph, true)?;
    let pindex = project_index(ctx)?;
    let (stags, ptags) = (ctx.db.tags_of("session").unwrap_or_default(), ctx.db.tags_of("project").unwrap_or_default());
    // the whole filter's rows for the groups' totals; without paging the page is the whole filter
    let whole: Vec<(Lite, usize)> = match f.per {
        Some(_) => listed(ctx, &SessionFilter { per: None, page: None, ..f.clone() }, &graph, false)?.into_iter().map(|(l, _, r)| (l, r)).collect(),
        None => page.iter().map(|(l, _, r)| (l.clone(), *r)).collect(),
    };
    let mut groups: Vec<ProjectGroup> = vec![];
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, (l, top)) in whole.iter().enumerate() {
        for (key, name, root, remote) in group_keys(by, &whole[*top].0, &stags, &ptags, &pindex) {
            let gi = *index.entry(key.clone()).or_insert_with(|| { groups.push(ProjectGroup { key, name, root, remote, tokens: 0, last_active_at: 0, sessions: vec![], total: 0 }); groups.len() - 1 });
            let g = &mut groups[gi];
            g.tokens += l.tokens;
            g.last_active_at = g.last_active_at.max(l.last_active_at);
            g.total += (i == *top) as usize;
        }
    }
    let keys: Vec<_> = page.iter().map(|(_, _, top)| group_keys(by, &page[*top].0, &stags, &ptags, &pindex)).collect();
    let list = decorate(ctx, &reg, page.into_iter().map(|(l, j, _)| (l, j)).collect(), &graph, roots)?;
    for (s, keys) in list.into_iter().zip(keys) {
        let Some(s) = s else { continue };
        for (key, ..) in keys {
            if let Some(&gi) = index.get(&key) { groups[gi].sessions.push(s.clone()); }
        }
    }
    groups.retain(|g| !g.sessions.is_empty());
    groups.sort_by_key(|g| std::cmp::Reverse(g.last_active_at));
    Ok(groups)
}

/// A project as the Projects page shows it: its sessions, tokens, cost at list prices, accounts, activity and a day series.
#[derive(Debug, Clone, Serialize)]
pub struct ProjectStat {
    pub key: String,
    pub name: String,
    pub root: String,
    pub remote: Option<String>,
    pub sessions: usize,
    /// Tokens of its sessions, as the Sessions page counts them.
    pub tokens: i64,
    /// API list-price cost of its requests in range; None when no model's price is known.
    pub cost: Option<f64>,
    /// Share of its request tokens that had a price.
    pub priced_share: f64,
    pub accounts: Vec<String>,
    pub last_active_at: i64,
    pub live: usize,
    /// Request tokens per calendar day, oldest first, for the range (all time: its last 30 days).
    pub series: Vec<i64>,
    /// Every token of its requests in the range, cache reads and writes included: what Usage shares out.
    pub used: i64,
    pub pinned: bool,
    /// Its place among the pinned projects, in the order they were pinned: the shelf and the cards keep this order,
    /// whatever ran last.
    pub pin: Option<usize>,
    pub tags: Vec<String>,
    /// The computers its sessions ran on: `{id, name, sessions, tokens}` each.
    pub devices: Vec<serde_json::Value>,
    /// A session of it ran on this computer.
    pub here: bool,
}

/// Every project with sessions in the last `days` days (None: all time), busiest first, and every pinned one, also with
/// none; `scope` "here" keeps to this computer, a computer's id to that one.
pub fn projects(ctx: &Ctx, days: Option<i64>, scope: Option<&str>) -> Result<Vec<ProjectStat>> {
    ensure_index(ctx)?;
    let reg = ctx.registry()?;
    let f = SessionFilter { days, scope: scope.map(String::from), ..Default::default() };
    let lites: Vec<Lite> = rows(ctx, &f, false)?.into_iter().map(|(l, _)| l).collect();
    let pindex = project_index(ctx)?;
    let names = crate::journal::device_names(ctx);
    let elsewhere = crate::journal::open_elsewhere(&crate::journal::peers(ctx).unwrap_or_default(), now_ms());
    // the sessions by project, in the order of their latest activity
    let mut groups: Vec<(String, Vec<Lite>)> = vec![];
    let mut index: HashMap<String, usize> = HashMap::new();
    for l in lites {
        let gi = *index.entry(l.project_key.clone()).or_insert_with(|| { groups.push((l.project_key.clone(), vec![])); groups.len() - 1 });
        groups[gi].1.push(l);
    }
    // cost (as frozen per request) and the day series come from the request log
    let span = days.unwrap_or(30).clamp(1, 53 * 7);
    let day_list = last_days(span);
    let from = from_day(days);
    let dev = scope_device(ctx, scope);
    // (another computer's project, this computer's folder, day, tokens, cost, priced tokens)
    type Used = (Option<String>, String, String, i64, Option<f64>, i64);
    let rows: Vec<Used> = ctx.db.read(|c| {
        let used = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?));
        let mut st = c.prepare("select null, project, day, sum(input + output + cache_read + cache_write), sum(cost), coalesce(sum(priced_tokens), 0) from usage_day where day >= ?1 and device = ?2 group by project, day")?;
        let mut v: Vec<Used> = if dev.is_none() || dev == Some(ctx.db.device.as_str()) { st.query_map(rusqlite::params![from, ctx.db.device], used)?.collect::<rusqlite::Result<_>>()? } else { vec![] };
        if dev != Some(ctx.db.device.as_str()) {
            // another computer's folder is not on this disk, or is another repository here: its requests go by the project
            // its session row carries (the journal key). Only computers with usage are read, from two days before the range
            // (the index's start; the day decides, and it was this computer's local day when the row arrived)
            let since = days.map(|d| now_ms() - (d.max(1) + 2) * 86_400_000).unwrap_or(0);
            let mut st = c.prepare("select s.project_key, '', u.day, sum(u.input + u.output + u.cache_read + u.cache_write), sum(u.cost_usd),
                coalesce(sum(case when u.cost_usd is null then 0 else u.input + u.output + u.cache_read + u.cache_write end), 0)
                from usage u join sessions s on s.key = u.harness || '/' || u.profile || '/' || u.session_id
                where u.day >= ?1 and u.ts >= ?3 and u.device in (select device from usage_day where device <> ?2) and (?4 = '' or u.device = ?4) group by s.project_key, u.day")?;
            for r in st.query_map(rusqlite::params![from, ctx.db.device, since, dev.unwrap_or("")], used)? { v.push(r?); }
        }
        Ok(v)
    })?;
    let mut res = Resolver::of(ctx, &reg.projects);
    let mut by_key: HashMap<String, (Option<f64>, i64, i64, Vec<i64>)> = HashMap::new(); // cost, priced tokens, all tokens, series
    for (theirs, dir, day, tokens, cost, priced) in rows {
        let key = theirs.unwrap_or_else(|| res.resolve(&dir).key);
        let e = by_key.entry(key).or_insert_with(|| (None, 0, 0, vec![0; day_list.len()]));
        e.2 += tokens;
        if let Some(c) = cost { e.0 = Some(e.0.unwrap_or(0.0) + c); e.1 += priced; }
        if let Some(di) = day_list.iter().position(|d| *d == day) { e.3[di] += tokens; }
    }
    // a pinned project merged into another pins that one
    let pins: Vec<String> = ctx.settings.pinned_projects.iter().map(|k| crate::projects::merged(&reg.projects, k)).collect();
    // a pinned one stays on the shelves after a quiet month, with nothing counted
    for k in &pins { if !index.contains_key(k) { index.insert(k.clone(), groups.len()); groups.push((k.clone(), vec![])); } }
    let ptags = ctx.db.tags_of("project").unwrap_or_default();
    let mut out: Vec<ProjectStat> = groups.into_iter().map(|(key, ss)| {
        let (cost, priced, all, series) = by_key.remove(&key).unwrap_or((None, 0, 0, vec![0; day_list.len()]));
        let (name, root, remote) = pindex.get(&key).cloned().unwrap_or_else(|| (ss.iter().map(|s| s.project_name.clone()).find(|n| !n.is_empty()).unwrap_or_else(|| key.clone()), String::new(), None));
        let mut accounts: Vec<String> = ss.iter().map(|s| s.profile.clone()).collect();
        accounts.sort();
        accounts.dedup();
        let mut devices: Vec<(String, usize, i64)> = vec![];
        for s in &ss {
            match devices.iter_mut().find(|d| d.0 == s.device) {
                Some(d) => { d.1 += 1; d.2 += s.tokens; }
                None => devices.push((s.device.clone(), 1, s.tokens)),
            }
        }
        let here = devices.iter().any(|d| d.0 == ctx.db.device);
        let devices = devices.into_iter().map(|(id, sessions, tokens)| serde_json::json!({"id": id, "name": names.get(&id).cloned().unwrap_or_else(|| id.clone()), "sessions": sessions, "tokens": tokens})).collect();
        ProjectStat { pinned: pins.contains(&key), pin: pins.iter().position(|k| k == &key), tags: ptags.get(&key).cloned().unwrap_or_default(), name, root, remote, sessions: ss.len(), tokens: ss.iter().map(|s| s.tokens).sum(), cost,
            priced_share: if all > 0 { priced as f64 / all as f64 } else { 0.0 }, used: all, accounts, last_active_at: ss.iter().map(|s| s.last_active_at).max().unwrap_or(0),
            live: ss.iter().filter(|s| !s.archived && (s.open || elsewhere.contains(&s.id))).count(), series, devices, here, key }
    }).collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.last_active_at));
    Ok(out)
}

/// One session's row in the index.
pub(crate) fn session_row(ctx: &Ctx, reg: &Registry, profile: &str, session_id: &str) -> Result<SessionMeta> { session_row_in(ctx, reg, profile, session_id, None) }

/// `session_row` with the family graph a read already built (an empty one for a caller that only names the session).
pub(crate) fn session_row_in(ctx: &Ctx, reg: &Registry, profile: &str, session_id: &str, g: Option<&crate::links::Graph>) -> Result<SessionMeta> {
    let f = SessionFilter { profile: Some(profile.into()), id: Some(session_id.into()), ..Default::default() };
    // this computer's own copy first: a session continued from another computer shares its id with the row from there
    let find = || -> Result<Option<SessionMeta>> {
        let list = match g { Some(g) => sessions_in(ctx, &f, g)?, None => sessions(ctx, &f)? };
        Ok(list.iter().find(|s| s.device == ctx.db.device).or_else(|| list.first()).cloned())
    };
    match find()? {
        Some(s) => Ok(s),
        // a session the index has not seen yet (its file was just written): its account's folders are read now
        None => { crate::index::refresh_profiles(ctx, reg, &[profile.to_string()], false, None)?; find()?.context("session not found") }
    }
}

pub fn transcript(ctx: &Ctx, profile: &str, session_id: &str) -> Result<Transcript> {
    let reg = ctx.registry()?;
    reg.get(profile)?;
    transcript_of(ctx, &reg, session_row(ctx, &reg, profile, session_id)?)
}

/// The transcript of a row already read (`sessions_of`), without a second look for it.
pub(crate) fn transcript_of(ctx: &Ctx, reg: &Registry, s: SessionMeta) -> Result<Transcript> {
    if s.archived { return crate::archive::transcript(ctx, &s); }
    ran_here(ctx, &s)?;
    let p = reg.get(&s.profile)?;
    let mut t = harness::of(p).transcript(ctx, p, &s)?;
    t.meta = s;
    Ok(t)
}

pub fn alias_project(ctx: &Ctx, key: &str, name: Option<String>, merge_into: Option<String>) -> Result<()> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    if let Some(into) = &merge_into {
        if into.is_empty() { bail!("choose the project to merge into"); }
        if crate::projects::merged(&reg.projects, into) == key { bail!("{into} is merged into this project already"); }
    }
    let was = reg.projects.iter().position(|a| a.key == key).map(|i| reg.projects.remove(i));
    let (was_into, was_at) = was.map(|a| (a.merge_into, a.merged_at)).unwrap_or_default();
    // the other computers take the later change of a merge; one taken off stays in the list for them to learn of
    let merged_at = if merge_into == was_into { was_at } else { now_ms().max(was_at.saturating_add(1)) };
    if name.is_some() || merge_into.is_some() || merged_at > 0 {
        reg.projects.push(crate::registry::ProjectAlias { key: key.into(), name, merge_into, merged_at });
    }
    ctx.save_registry(&reg)?;
    // the index carries the project of every session: resolved again with the new names and merges
    crate::index::refresh(ctx, crate::index::Scope::All)?;
    Ok(())
}

/// Replace the tags of a session ("session", key profile/id) or a project ("project", the project key); none
/// clears them.
pub fn tag_set(ctx: &Ctx, kind: &str, key: &str, tags: &[String]) -> Result<()> {
    if kind != "project" && kind != "session" { bail!("the kind is session or project"); }
    let tags: Vec<String> = tags.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    ctx.db.tag_set(kind, key, &tags)
}

// ---------- shared setup ----------

/// Folders the old PowerShell launcher copied into each Claude account, replaced with links to the main profile's:
/// one "account: folders" line per account changed.
pub fn relink(ctx: &Ctx) -> Result<Vec<String>> {
    let reg = ctx.registry()?;
    let mut relinked = vec![];
    let c = harness::claude::Claude;
    for p in reg.profiles.iter().filter(|p| p.harness == "claude" && !p.main) {
        let done = crate::shared::relink_copies(&Harness::default_home(&c, ctx), &Harness::home(&c, ctx, p))?;
        if !done.is_empty() { relinked.push(format!("{}: {}", p.name, done.join(", "))); }
    }
    Ok(relinked)
}

/// The accounts of the old claude-accounts.ps1 launcher (its list at `path`, or where it kept it), added and their
/// folders prepared.
pub fn import_powershell(ctx: &Ctx, path: Option<PathBuf>) -> Result<crate::import::ImportReport> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    let mut rep = crate::import::ImportReport::default();
    let path = path.unwrap_or_else(|| crate::import::default_ps_registry(ctx));
    crate::import::import_powershell(&mut reg, &path, &mut rep)?;
    ctx.save_registry(&reg)?;
    for p in reg.profiles.iter().filter(|p| rep.keys.contains(&p.name)) {
        crate::sync::vault::note_account(ctx, p, crate::secrets::get_key(&crate::secrets::key_target(&p.name)).as_deref());
    }
    for p in &reg.profiles { let _ = harness::of(p).prepare(ctx, p); }
    Ok(rep)
}

/// A main profile added for each tool found on this computer that has none yet.
pub fn detect(ctx: &Ctx) -> Result<crate::import::ImportReport> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    let mut rep = crate::import::ImportReport::default();
    crate::import::detect_main_profiles(ctx, &mut reg, &mut rep);
    ctx.save_registry(&reg)?;
    Ok(rep)
}

/// An MCP server or a skill out of the list and out of every tool; a skill's files leave the store after the
/// tools' links to them.
pub fn item_remove(ctx: &Ctx, kind: &str, name: &str) -> Result<crate::items::SyncReport> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    crate::items::remove_item(&mut reg, kind, name)?;
    ctx.save_registry(&reg)?;
    let rep = crate::items::sync(ctx, &reg)?;
    if kind == "skill" { crate::items::delete_skill_files(ctx, name)?; }
    Ok(rep)
}

/// An MCP server into the list, or in the place of the one with its name, and every tool brought in step. Without
/// `replace` a name the list has is refused. A transport left empty is "http" with a URL, else "stdio". `tools`:
/// the tools it is on for, every other tool off; None leaves its ticks as they are.
pub fn mcp_save(ctx: &Ctx, mut server: McpServer, replace: bool, tools: Option<&[String]>) -> Result<crate::items::SyncReport> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    if !replace && reg.mcp.iter().any(|m| m.name == server.name) { bail!("a server named '{}' already exists", server.name); }
    if server.transport.is_empty() { server.transport = if server.url.is_some() { "http" } else { "stdio" }.into(); }
    let (name, new) = (server.name.clone(), server.clone());
    let old = reg.mcp.iter().find(|m| m.name == name).cloned().unwrap_or_default();
    crate::items::add_mcp(&mut reg, server)?;
    if let Some(on) = tools {
        for h in harness::all().iter().filter(|h| h.caps().mcp) {
            crate::items::set_target(&mut reg, "mcp", &name, h.id(), None, on.iter().any(|t| t == h.id()))?;
        }
    }
    ctx.save_registry(&reg)?;
    if reg.item_shared("mcp", &name) { crate::sync::vault::note_mcp_edit(ctx, &old, &new); }
    let had = |m: &std::collections::BTreeMap<String, String>, k: &str| m.get(k).is_some_and(|v| !v.is_empty());
    crate::items::sync_cleared(ctx, &reg, |s, kind, k| s == name && had(if kind == "env" { &old.env } else { &old.headers }, k))
}

/// A tool's own skill folders (its main profile's) moved into the store and linked back, then every tool brought
/// in step, so the tool's other accounts have them at once: the names imported, the names left alone because the
/// store has a different skill by that name, and what the sync did.
pub fn skill_import(ctx: &Ctx, harness_id: &str) -> Result<(Vec<String>, Vec<String>, crate::items::SyncReport)> {
    let _lock = ctx.lock_registry_to_change()?;
    let mut reg = ctx.registry()?;
    let (added, kept) = crate::items::import_skills(ctx, &mut reg, harness_id)?;
    ctx.save_registry(&reg)?;
    Ok((added, kept, crate::items::sync(ctx, &reg)?))
}

/// A skill installed into the store from a folder or a GitHub link, ticked for the tools in `enable`, saved, and
/// every tool brought in step. The sync's own result comes back beside the skill: the skill is installed and
/// saved by then, whatever a link did.
pub fn skill_install(ctx: &Ctx, source: &str, name: Option<&str>, enable: &[String]) -> Result<(crate::registry::Skill, Result<crate::items::SyncReport>)> {
    // before anything is copied: refused at its tick, the skill was in the store and not in the list
    if let Some(h) = enable.iter().find(|h| harness::by_id(h).is_none()) { bail!("unknown harness '{h}'"); }
    // downloaded first: a slow one held the list's lock past the time the others wait for it
    let staged = crate::items::stage_skill(ctx, source, name)?;
    let _lock = ctx.lock_registry_to_change()?;
    let mut reg = ctx.registry()?;
    let skill = crate::items::install_staged(ctx, &mut reg, staged)?;
    for h in enable { crate::items::set_target(&mut reg, "skill", &skill.name, h, None, true)?; }
    ctx.save_registry(&reg)?;
    Ok((skill, crate::items::sync(ctx, &reg)))
}

/// A skill installed again from where it came from; its ticks stay.
pub fn skill_update(ctx: &Ctx, name: &str) -> Result<crate::registry::Skill> {
    let src = ctx.registry()?.skills.iter().find(|x| x.name == name).map(|x| x.source.clone()).context("no such skill")?;
    if !src.starts_with("https://github.com/") && !Path::new(&src).is_dir() { bail!("{name} has no source to update from ({src})"); }
    let staged = crate::items::stage_skill(ctx, &src, Some(name))?;
    let _lock = ctx.lock_registry_to_change()?;
    let mut reg = ctx.registry()?;
    // removed while its download ran: not brought back
    if !reg.skills.iter().any(|x| x.name == name) { bail!("no such skill"); }
    let skill = crate::items::install_staged(ctx, &mut reg, staged)?;
    ctx.save_registry(&reg)?;
    Ok(skill)
}

// ---------- in-app login ----------

#[derive(Debug, Clone, Default, Serialize)]
pub struct LoginStatus {
    pub id: String,
    pub profile: String,
    /// "waiting", "done", "failed"
    pub state: String,
    pub url: Option<String>,
    pub message: String,
    pub email: Option<String>,
    pub email_mismatch: bool,
}

struct Flow {
    child: Child,
    status: Arc<Mutex<LoginStatus>>,
    at: i64,
}

static FLOWS: std::sync::OnceLock<Mutex<HashMap<String, Flow>>> = std::sync::OnceLock::new();

fn flows() -> &'static Mutex<HashMap<String, Flow>> { FLOWS.get_or_init(|| Mutex::new(HashMap::new())) }

/// Sign-ins started here in the last half hour whose tool still runs: it waits for the code the browser gives.
pub fn logins_open() -> usize {
    flows().lock().unwrap().values_mut().filter(|f| now_ms() - f.at < 1_800_000).filter_map(|f| f.child.try_wait().ok()).filter(Option::is_none).count()
}

/// Start a login for a profile with its output captured; the authorize link is picked out for the UI.
/// For harnesses whose login is a full-screen prompt, the caller opens a terminal instead.
pub fn login_start(ctx: &Ctx, name: &str) -> Result<LoginStatus> {
    let reg = ctx.registry()?;
    let p = reg.get(name)?.clone();
    let h = harness::of(&p);
    h.prepare(ctx, &p)?;
    if p.harness == "agy" { harness::agy::Agy.prepare_login(ctx)?; }
    let spec = h.login(ctx, &p)?;
    let mut cmd = spec.command();
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); } // no console window
    let mut child = cmd.spawn().with_context(|| format!("start {}", spec.program.display()))?;
    let id = format!("login-{}-{}", name, now_ms());
    let status = Arc::new(Mutex::new(LoginStatus { id: id.clone(), profile: name.into(), state: "waiting".into(), message: "Waiting for the sign-in link…".into(), ..Default::default() }));
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        let st = status.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                if let Some(u) = line.split_whitespace().find(|w| w.starts_with("https://")) {
                    let mut s = st.lock().unwrap();
                    if s.url.is_none() {
                        s.url = Some(u.trim_end_matches(['.', ',', ')']).to_string());
                        s.message = "Finish signing in in your browser. If it does not return here, paste the code it shows.".into();
                    }
                }
            }
        });
    }
    let snapshot = status.lock().unwrap().clone();
    flows().lock().unwrap().insert(id, Flow { child, status, at: now_ms() });
    Ok(snapshot)
}

/// Paste a code or callback URL when the browser cannot hand the login back by itself.
pub fn login_submit(id: &str, code: &str) -> Result<()> {
    let mut map = flows().lock().unwrap();
    let f = map.get_mut(id).context("this sign-in has ended")?;
    let stdin = f.child.stdin.as_mut().context("this sign-in does not accept a code")?;
    writeln!(stdin, "{}", code.trim())?;
    stdin.flush()?;
    Ok(())
}

pub fn login_poll(ctx: &Ctx, id: &str) -> Result<LoginStatus> {
    let mut map = flows().lock().unwrap();
    let f = map.get_mut(id).context("unknown sign-in")?;
    if let Some(code) = f.child.try_wait()? {
        let mut s = f.status.lock().unwrap();
        if s.state == "waiting" {
            let reg = ctx.registry()?;
            let p = reg.get(&s.profile)?.clone();
            if p.harness == "agy" { let _ = harness::agy::Agy.finish_login(ctx, &p); }
            let ident = harness::of(&p).identity(ctx, &p);
            if code.success() && ident.logged_in {
                s.state = "done".into();
                s.email = ident.email.clone();
                s.email_mismatch = matches!((&p.email, &ident.email), (Some(w), Some(g)) if !w.eq_ignore_ascii_case(g));
                s.message = match (&ident.email, s.email_mismatch) {
                    (Some(e), true) => format!("Signed in as {e}, which is not the email you entered."),
                    (Some(e), false) => format!("Signed in as {e}."),
                    _ => "Signed in.".into(),
                };
            } else {
                s.state = "failed".into();
                s.message = format!("Sign-in did not finish (exit code {}).", code.code().unwrap_or(-1));
            }
        }
        return Ok(s.clone());
    }
    let s = f.status.lock().unwrap().clone();
    Ok(s)
}

fn login_key(name: &str) -> String { format!("login:window:{name}") }

/// How the sign-in in a terminal window goes (`hrm login`), for the dialog that waits for it: "waiting", "done" or
/// "failed" with why. A window that did not get there does not speak over a newer one.
pub fn login_mark(ctx: &Ctx, name: &str, state: &str, message: &str) -> Result<()> {
    let me = std::process::id();
    let id = format!("{me}:{}", crate::procs::start_ms(me).unwrap_or(0));
    if state == "failed" && login_state(ctx, name)["id"] != serde_json::json!(id) { return Ok(()); }
    ctx.db.kv_set(&login_key(name), &serde_json::json!({"id": id, "state": state, "message": message}).to_string())
}

/// The last sign-in window of an account: its id, and "waiting", "done", "failed", or "closed" when it went away
/// without a word. Null before the first one.
pub fn login_state(ctx: &Ctx, name: &str) -> serde_json::Value {
    let mut v: serde_json::Value = ctx.db.kv_get(&login_key(name)).ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or(serde_json::Value::Null);
    let runs = v["id"].as_str().and_then(|id| id.split_once(':')).is_some_and(|(pid, start)| pid.parse().ok().and_then(crate::procs::start_ms).unwrap_or(0).to_string() == start);
    if v["state"] == "waiting" && !runs { v["state"] = serde_json::json!("closed"); }
    v
}

pub fn login_cancel(id: &str) {
    if let Some(mut f) = flows().lock().unwrap().remove(id) {
        let _ = f.child.kill();
    }
}

// ---------- routing ----------

/// The router address and launch token for a routed profile; starts the router if it is not running.
pub fn router_endpoint(ctx: &Ctx, p: &Profile) -> Result<(String, String)> {
    let route = if p.own_route() { crate::registry::OWN_ROUTE.to_string() } else { p.route.clone().context("this profile has no route")? };
    let token = router_token(ctx)?;
    let port = ctx.settings.router_port;
    ensure_router(ctx)?;
    Ok((format!("http://127.0.0.1:{port}/r/{route}/{}", p.name), token))
}

/// The context window an account's own endpoint reports for the account's model, in tokens: `GET <base>/models`,
/// the entry with the model's id, its `max_model_len` (vLLM, MirbadLLM), `context_length` (OpenRouter) or
/// `context_window`. None when the endpoint does not say, or does not answer in three seconds: the tool then
/// assumes a window of its own (Claude Code a million tokens for a model it does not know).
pub fn endpoint_context(p: &Profile) -> Option<u64> {
    let (base, model) = (p.base_url.as_deref()?, p.model.as_deref()?);
    let key = crate::secrets::get_key(&crate::secrets::key_target(&p.name))?;
    // Claude Code's base URL stops before /v1, Codex's has it
    context_at(&format!("{}{}/models", base.trim_end_matches('/'), if p.harness == "codex" || (p.harness == "grok" && p.own_provider().format == "openai") { "" } else { "/v1" }), &key, model)
}

/// Redirects within the provider's own host only (a path, or http to https): the key goes along with each, and no other
/// host may have it.
pub fn same_host() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|a| {
        let same = a.previous().last().is_some_and(|from| from.host_str() == a.url().host_str() && (from.scheme() == a.url().scheme() || a.url().scheme() == "https"));
        if same && a.previous().len() <= 5 { a.follow() } else { a.stop() }
    })
}

/// The context window a model list at `url` gives for `model`, when it answers in three seconds and says.
fn context_at(url: &str, key: &str, model: &str) -> Option<u64> {
    let v: serde_json::Value = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(3)).redirect(same_host()).build().ok()?
        .get(url).headers(key_headers(key, true, true)).send().ok()?.error_for_status().ok()?.json().ok()?;
    let m = v["data"].as_array()?.iter().find(|m| m["id"] == model)?;
    ["max_model_len", "context_length", "context_window"].iter().find_map(|k| m[*k].as_u64())
}

/// What a routed account's requests reach first: the provider, the model it is sent, and the name the tool asks
/// by. As the router picks them: the account's own model when the provider serves it (or `hm-<provider>--<model>`
/// on a route with one model list), else the provider's first model.
fn route_model(ctx: &Ctx, p: &Profile) -> Option<(Provider, String, String)> {
    let reg = ctx.registry().ok()?;
    let route = reg.routes.iter().find(|r| Some(&r.id) == p.route.as_ref())?;
    let find = |id: &str| reg.providers.iter().find(|x| x.id == id).cloned();
    let asked = p.model.clone().filter(|m| !m.is_empty());
    let aggregate = route.mode == "aggregate";
    if let Some((pid, m)) = asked.as_deref().filter(|_| aggregate).and_then(|m| m.strip_prefix("hm-")).and_then(|r| r.split_once("--")) {
        return Some((find(pid)?, m.to_string(), asked.clone()?));
    }
    let prov = find(route.default_provider.as_ref().filter(|_| aggregate).or(route.providers.first())?)?;
    let sent = match &asked { Some(m) if prov.models.is_empty() || prov.models.contains(m) => m.clone(), _ => prov.models.first()?.clone() };
    Some((prov, sent.clone(), asked.unwrap_or(sent)))
}

/// The model a tool is started with through the router, and that model's context window when its endpoint says.
/// A routed account with no model of its own is given the one its route serves first: the tool then names the
/// model that answers, where it would name its own default and assume that one's window.
pub fn launch_model(ctx: &Ctx, p: &Profile) -> (Option<String>, Option<u64>) {
    if p.kind != Kind::Routed { return (p.model.clone(), endpoint_context(p)); }
    let Some((prov, sent, named)) = route_model(ctx, p) else { return (p.model.clone(), None) };
    let window = provider_key(&prov)
        .and_then(|key| context_at(&format!("{}{}/models", prov.base_url.trim_end_matches('/'), if prov.format == "anthropic" { "/v1" } else { "" }), &key, &sent));
    (Some(named), window)
}

pub fn router_token(ctx: &Ctx) -> Result<String> {
    if let Some(t) = ctx.db.kv_get("router:token")? { return Ok(t); }
    // two processes can both find none: the first one written stays, and both use it
    ctx.db.with(|c| Ok(c.execute("insert or ignore into kv values('router:token', ?)", [random_token()])?))?;
    ctx.db.kv_get("router:token")?.context("the router token was not saved")
}

/// 64 hex characters from the system's random source.
pub fn random_token() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the system's random source");
    hex::encode(b)
}

pub fn router_running(ctx: &Ctx) -> bool { router_answer(ctx).and_then(|r| health(&r).map(|_| ())).is_some() }

/// A router's `/health` answer: `Some(program file)` when it is a router ("" from one before 1.9.6, and from any
/// router asked without its token), None otherwise.
fn health(answer: &str) -> Option<String> {
    let body = answer.split_once("\r\n\r\n")?.1;
    let rest = body.strip_prefix("ok")?;
    (rest.is_empty() || rest.starts_with('\n')).then(|| rest.trim().to_string())
}

/// The header a router names its version in to the token's holder; the body stays as older versions read it.
pub const ROUTER_VERSION_HEADER: &str = "x-hrm-version";
pub const ROUTER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A router's answer comes from an older version than this one: an update in place keeps the program's path while the
/// old process goes on. A newer one is left alone, or an app still open from before an update would end it.
fn is_older(answer: &str) -> bool {
    let head = answer.split("\r\n\r\n").next().unwrap_or("");
    head.lines().filter_map(|l| l.split_once(": ")).find(|(k, _)| k.eq_ignore_ascii_case(ROUTER_VERSION_HEADER))
        .is_none_or(|(_, v)| crate::apps::newer(ROUTER_VERSION, v.trim()))
}

/// The router this app would start: the same program file (an older install or a dev build is another).
fn router_is_ours(exe: &str) -> bool {
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).ok().map(|c| c.display().to_string().to_lowercase());
    // a file that is not there is nobody's: two missing paths are not the same program
    canon(std::path::Path::new(exe)).is_some_and(|c| Some(c) == canon(&crate::launch::hrm_exe()))
}

/// What answers `GET /health` on the router port, if anything listens there at all.
fn router_answer(ctx: &Ctx) -> Option<String> {
    use std::io::{Read, Write};
    let addr: std::net::SocketAddr = format!("127.0.0.1:{}", ctx.settings.router_port).parse().ok()?;
    // nothing listens when the port is free; asking a closed port on Windows waits out the whole timeout
    if std::net::TcpListener::bind(addr).is_ok() { return None; }
    let ask = |auth: &str| {
        let t = std::time::Duration::from_millis(500);
        let mut s = std::net::TcpStream::connect_timeout(&addr, t).ok()?;
        s.set_read_timeout(Some(t)).ok()?;
        s.write_all(format!("GET /health HTTP/1.0\r\nHost: 127.0.0.1\r\n{auth}\r\n").as_bytes()).ok()?;
        let mut out = String::new();
        let _ = s.take(4096).read_to_string(&mut out);
        Some(out)
    };
    let plain = ask("")?;
    // a router names its program only to the token's holder. The token goes out after a bare "ok" alone, so a
    // program that does not answer as a router is never sent it
    if health(&plain).as_deref() != Some("") { return Some(plain); }
    let Ok(token) = router_token(ctx) else { return Some(plain) };
    ask(&format!("Authorization: Bearer {token}\r\n")).or(Some(plain))
}

/// What a router notes once it listens: its process and when that started, by port. One left on a port that was changed
/// since keeps its note, so it can still be stopped.
pub fn router_started(ctx: &Ctx, port: u16) -> Result<()> {
    let pid = std::process::id();
    ctx.db.kv_set(&format!("router:pid:{port}"), &format!("{pid}:{}", crate::procs::start_ms(pid).unwrap_or(0)))?;
    // the one note older versions know
    ctx.db.kv_set("router:pid", &pid.to_string())
}

/// Every router noted: (port, process id, start time).
pub(crate) fn router_notes(ctx: &Ctx) -> Result<Vec<(u16, u32, i64)>> {
    let notes: Vec<(String, String)> = ctx.db.read(|c| Ok(c.prepare("select substr(k, 12), v from kv where k like 'router:pid:%'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?))?;
    Ok(notes.iter().filter_map(|(port, v)| { let (pid, at) = v.split_once(':')?; Some((port.parse().ok()?, pid.parse().ok()?, at.parse().ok()?)) }).collect())
}

/// Stop the background router, also one still on a port used before. Returns false when none was running.
pub fn router_stop(ctx: &Ctx) -> Result<bool> { stop_routers(ctx, None) }

/// Whether a process is an `hrm router serve`, by its command line. Linux counts a start time from the boot time, which
/// moves when the clock is set, so a router's no longer is the noted one then.
fn serves_router(pid: u32) -> bool {
    if !cfg!(target_os = "linux") { return false; }
    let line = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let mut args = line.split(|b| *b == 0);
    let exe = args.next().unwrap_or_default().rsplit(|b| *b == b'/').next().unwrap_or_default();
    exe.starts_with(b"hrm") && args.next() == Some(b"router") && args.next() == Some(b"serve")
}

/// Stop the routers noted, or the one on `port` alone. After a crash or a reboot another program may have a noted process
/// id, so its start time must be the noted one too.
fn stop_routers(ctx: &Ctx, port: Option<u16>) -> Result<bool> {
    let notes = router_notes(ctx)?;
    let mut stopped = false;
    for (at, pid, started) in notes.iter().filter(|(at, ..)| port.is_none_or(|p| p == *at)) {
        if crate::procs::start_ms(*pid) == Some(*started) || serves_router(*pid) { crate::procs::kill(*pid)?; stopped = true; }
        ctx.db.with(|c| Ok(c.execute("delete from kv where k = ?", [format!("router:pid:{at}")])?))?;
    }
    // an older version noted its process id alone: that must still be an `hrm` process
    let old = ctx.db.kv_get("router:pid")?.and_then(|p| p.parse::<u32>().ok()).filter(|p| !notes.iter().any(|(_, pid, _)| pid == p));
    if let Some(p) = old.filter(|p| crate::procs::by_name(&["hrm"], None).iter().any(|(q, _, _)| q == p)) { crate::procs::kill(p)?; stopped = true; }
    ctx.db.kv_set("router:pid", "")?;
    Ok(stopped)
}

/// Start `hrm router serve` in the background when nothing listens on the router port yet.
pub fn ensure_router(ctx: &Ctx) -> Result<()> {
    let ours = |ctx: &Ctx| router_answer(ctx).and_then(|a| health(&a)).map(|exe| router_is_ours(&exe)).unwrap_or(false);
    match router_answer(ctx).map(|a| (health(&a), is_older(&a))) {
        Some((Some(exe), false)) if router_is_ours(&exe) => return Ok(()),
        // a router from another build (an older version, a dev build) on the live data: this build's replaces it
        Some((Some(exe), _)) => {
            crate::log::info(&format!("router: replacing the one from {}", if exe.is_empty() { "an older version" } else { &exe }));
            stop_routers(ctx, Some(ctx.settings.router_port))?;
            for _ in 0..50 { if router_answer(ctx).is_none() { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }
            if router_answer(ctx).is_some() { bail!("a router from another build runs on port {} and could not be stopped; end it in Task Manager", ctx.settings.router_port); }
        }
        // something else answers on the port: a router started now could not bind it, and the tools' requests
        // (with the router token) would go to that program
        Some((None, _)) => bail!("another program is using port {}; choose another router port in Settings", ctx.settings.router_port),
        None => {}
    }
    let mut c = std::process::Command::new(crate::launch::hrm_exe());
    c.args(["router", "serve"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    let started = without_inherited_std(|| crate::launch::spawn_apart(&mut c, 0x0800_0000 | 0x0000_0008)); // no window, detached
    #[cfg(not(windows))]
    let started = without_inherited_std(|| c.spawn());
    started.context("start the router")?;
    for _ in 0..150 { // fifteen seconds: a loaded computer (the CI runner tests two suites at once) starts a process slowly
        if ours(ctx) { return Ok(()); }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    bail!("the router did not start on port {}", ctx.settings.router_port)
}

/// Spawn with this process's console handles marked non-inheritable: Windows hands every inheritable handle
/// to a child, and a long-lived router holding our stdout would keep whoever reads it waiting forever.
#[cfg(windows)]
pub(crate) fn without_inherited_std<T>(f: impl FnOnce() -> T) -> T {
    use windows_sys::Win32::Foundation::{GetHandleInformation, SetHandleInformation, HANDLE_FLAG_INHERIT};
    use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};
    let hs: Vec<_> = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].iter().map(|k| unsafe { GetStdHandle(*k) }).collect();
    let mut prev = vec![];
    for h in &hs {
        let mut flags = 0u32;
        unsafe { GetHandleInformation(*h, &mut flags); SetHandleInformation(*h, HANDLE_FLAG_INHERIT, 0); }
        prev.push(flags);
    }
    let r = f();
    for (h, flags) in hs.iter().zip(prev) { unsafe { SetHandleInformation(*h, HANDLE_FLAG_INHERIT, flags & HANDLE_FLAG_INHERIT); } }
    r
}

#[cfg(not(windows))]
pub(crate) fn without_inherited_std<T>(f: impl FnOnce() -> T) -> T { f() }

/// The key a provider is asked with: the saved one, "" for a server that takes none, None when it is missing here
/// (the list syncs between computers, the keys do not).
pub fn provider_key(p: &Provider) -> Option<String> {
    crate::secrets::get_key(&crate::secrets::provider_target(&p.id)).or_else(|| p.no_key.then(String::new))
}

/// The headers that carry `key`; none for a server that takes no key.
fn key_headers(key: &str, x_api_key: bool, bearer: bool) -> reqwest::header::HeaderMap {
    let mut h = reqwest::header::HeaderMap::new();
    if key.is_empty() { return h; }
    if let Some(v) = key.parse().ok().filter(|_| x_api_key) { h.insert("x-api-key", v); }
    if let Some(v) = format!("Bearer {key}").parse().ok().filter(|_| bearer) { h.insert("authorization", v); }
    h
}

fn models_of(list: &[String]) -> Vec<String> { list.iter().map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect() }

/// What an address answered when it was asked for its models.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Served {
    /// The address as a provider keeps it: with the `/v1` that was missing.
    pub base_url: String,
    pub format: String,
    pub models: Vec<String>,
    /// It is there, and wants a key (or another one).
    pub needs_key: bool,
}

/// Ask an address which models it serves. `format` "" finds out: an address typed without its `/v1` is tried with it
/// first, and the OpenAI format before the Anthropic one, whose model list looks the same.
pub fn provider_models(base_url: &str, format: &str, key: &str) -> Result<Served> {
    let base = base_url.trim().trim_end_matches('/');
    provider_check("x", if format.is_empty() { "openai" } else { format }, base)?;
    let http = reqwest::blocking::Client::builder().connect_timeout(std::time::Duration::from_secs(4)).timeout(std::time::Duration::from_secs(15)).redirect(same_host()).build()?;
    let with_v1 = format!("{base}/v1");
    let bases: Vec<&str> = if format.is_empty() && !base.ends_with("/v1") { vec![&with_v1, base] } else { vec![base] };
    let mut why = String::new();
    let mut wants_key = None;
    for b in bases {
        let anthropic = format == "anthropic" || b.contains("anthropic");
        let url = format!("{b}{}/models{}", if anthropic && !b.ends_with("/v1") { "/v1" } else { "" }, if anthropic { "?limit=1000" } else { "" });
        let mut req = http.get(&url).headers(key_headers(key, anthropic, !(anthropic && b.contains("anthropic.com"))));
        if anthropic { req = req.header("anthropic-version", "2023-06-01"); }
        let served = |models: Vec<String>, needs_key| Served { base_url: if anthropic { b.trim_end_matches("/v1") } else { b }.into(), format: if anthropic { "anthropic" } else { "openai" }.into(), models, needs_key };
        let r = match req.send() {
            Ok(r) => r,
            // nothing listens there: the same host would refuse the next path too
            Err(e) => bail!("could not reach {base}: {}", if e.is_timeout() { "no answer in time" } else { "the connection failed" }),
        };
        let status = r.status();
        if matches!(status.as_u16(), 401 | 403) { wants_key.get_or_insert_with(|| served(vec![], true)); continue; }
        let list = r.json::<serde_json::Value>().ok().filter(|_| status.is_success())
            .and_then(|v| v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect::<Vec<_>>()));
        match list {
            Some(models) => return Ok(served(models, false)),
            None => why = format!("{url} answered {}, not a list of models", status.as_u16()),
        }
    }
    wants_key.with_context(|| why)
}

/// What a provider must be before its key is asked for or saved.
pub fn provider_check(id: &str, format: &str, base_url: &str) -> Result<()> {
    if !valid_name(id) { bail!("'{id}' is not a valid id: use letters, digits, - and _"); }
    if !matches!(format, "anthropic" | "openai") { bail!("format must be anthropic or openai"); }
    if !base_url.starts_with("http") { bail!("the base URL must start with http:// or https://"); }
    Ok(())
}

/// Ask a provider for a few tokens the way the router would (same address, same headers), so a wrong address, key
/// or model name shows before an account depends on it. With no model named it asks for the model list instead.
/// `key` is the one typed; without it the saved one is used. Answers what replied and how fast.
pub fn provider_test(p: &Provider, key: Option<&str>) -> Result<String> { provider_try(p, key).map(|(said, _)| said) }

/// `provider_test` for the tool that will use it: Codex speaks only the Responses API, so an endpoint without it fails.
pub fn provider_test_for(p: &Provider, key: Option<&str>, harness: &str) -> Result<String> {
    if harness == "codex" && p.format == "anthropic" { bail!("Codex cannot use this service: it takes the Anthropic format, and Codex needs the OpenAI Responses API"); }
    match provider_try(p, key)? {
        (_, Some(false)) if harness == "codex" => bail!("It answers, but Codex cannot use it: it does not serve the OpenAI Responses API"),
        (said, _) => Ok(said),
    }
}

/// The name an OpenAI-format server takes the answer's limit by. OpenAI's reasoning models refuse `max_tokens`; many other
/// servers know nothing else.
pub fn max_tokens_name(base_url: &str) -> &'static str { if base_url.contains("api.openai.com") { "max_completion_tokens" } else { "max_tokens" } }

/// What `provider_test` says, and whether `/responses` is served (None when that was not asked).
fn provider_try(p: &Provider, key: Option<&str>) -> Result<(String, Option<bool>)> {
    provider_check(&p.id, &p.format, &p.base_url)?;
    let key = key.map(str::trim).filter(|k| !k.is_empty()).map(String::from)
        .or_else(|| provider_key(p)).context("enter the provider's key")?;
    let (base, anthropic) = (p.base_url.trim_end_matches('/'), p.format == "anthropic");
    let model = p.models.iter().map(|m| m.trim()).find(|m| !m.is_empty());
    // a local server may load the model on the first request, so the answer is given time; the connection is not
    let http = reqwest::blocking::Client::builder().connect_timeout(std::time::Duration::from_secs(5)).timeout(std::time::Duration::from_secs(60)).redirect(same_host()).build()?;
    let url = format!("{base}{}", match (anthropic, model.is_some()) { (true, true) => "/v1/messages", (true, false) => "/v1/models", (false, true) => "/chat/completions", (false, false) => "/models" });
    let ask = |limit: &str| {
        let mut req = match model {
            Some(m) => http.post(&url).json(&serde_json::json!({"model": m, limit: 16, "messages": [{"role": "user", "content": "Reply with: ok"}]})),
            None => http.get(&url),
        };
        if anthropic { req = req.header("anthropic-version", "2023-06-01"); }
        // as the router sends it: Anthropic takes a bearer for a login, never for a key
        req = req.headers(key_headers(&key, anthropic, !anthropic || !base.contains("anthropic.com")));
        let r = req.send().map_err(|e| anyhow::anyhow!("could not reach {url}: {}", if e.is_timeout() { "no answer in time" } else if e.is_connect() { "the connection failed" } else { "the request failed" }))?;
        let status = r.status();
        anyhow::Ok((status, if status.is_success() { String::new() } else { r.text().unwrap_or_default() }))
    };
    let t = std::time::Instant::now();
    let limit = if anthropic { "max_tokens" } else { max_tokens_name(base) };
    let (mut status, mut body) = ask(limit)?;
    // as the router does when a server names the other field
    if status.as_u16() == 400 && limit == "max_tokens" && body.contains("max_completion_tokens") { (status, body) = ask("max_completion_tokens")?; }
    if !status.is_success() {
        let body: String = body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(240).collect();
        bail!("{url} answered {}{}", status.as_u16(), if body.is_empty() { String::new() } else { format!(": {body}") });
    }
    let Some(m) = model else { return Ok(("The endpoint answered; no model was tried, since none is listed".into(), None)) };
    let said = format!("{m} answered in {:.1} s", t.elapsed().as_secs_f32());
    if anthropic { return Ok((said, None)); }
    // Claude Code goes through Chat Completions, Codex through /responses, which many OpenAI-format providers lack
    let codex = http.post(format!("{base}/responses")).headers(key_headers(&key, false, true))
        .json(&serde_json::json!({"model": m, "max_output_tokens": 16, "input": "Reply with: ok"})).send()
        .is_ok_and(|r| r.status().is_success());
    Ok((format!("{said}; {}", if codex { "it also serves /responses, so Codex can use it" } else { "it does not serve /responses, so Codex cannot use it (Claude Code can)" }), Some(codex)))
}

/// Add a router provider, or replace the one with its id. `key` goes to the credential store; without one the key
/// saved before stays, and a provider that never had one is refused, unless it is one that takes none (`no_key`).
pub fn provider_add(ctx: &Ctx, mut p: Provider, key: Option<&str>) -> Result<()> {
    provider_check(&p.id, &p.format, &p.base_url)?;
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    p.models = models_of(&p.models);
    let (id, target) = (p.id.clone(), crate::secrets::provider_target(&p.id));
    let before = crate::secrets::get_key(&target);
    let mut changed = None;
    if let Some(k) = key.map(str::trim).filter(|k| !k.is_empty()) {
        p.no_key = false;
        crate::secrets::set_key(&target, k)?;
        changed = Some(Some(k));
    }
    // a key saved before is not sent to a server that takes none
    else if p.no_key {
        if before.is_some() {
            crate::secrets::delete(&target)?;
            changed = Some(None);
        }
    }
    else if before.is_none() { bail!("enter the provider's key"); }
    reg.providers.retain(|x| x.id != p.id);
    reg.providers.push(p);
    if let Err(e) = ctx.save_registry(&reg) {
        // the list stays as it was, and so does the key it goes with
        if changed.is_some() { let _ = match &before { Some(k) => crate::secrets::set_key(&target, k), None => crate::secrets::delete(&target) }; }
        return Err(e);
    }
    if let Some(k) = changed { crate::sync::vault::note_provider(ctx, &id, k); }
    Ok(())
}

/// Remove a provider and its saved key; refused while a route uses it.
pub fn provider_remove(ctx: &Ctx, id: &str) -> Result<()> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    reg.remove_provider(id)?;
    // the list first: one that cannot be saved keeps the provider, and so its key, here and on the other computers
    ctx.save_registry(&reg)?;
    crate::secrets::delete(&crate::secrets::provider_target(id))?;
    crate::sync::vault::note_provider(ctx, id, None);
    Ok(())
}

/// Add a route, or replace the one with its id: "failover" tries its providers in order, "aggregate" offers one
/// model list across them.
pub fn route_add(ctx: &Ctx, r: Route) -> Result<()> {
    if !valid_name(&r.id) { bail!("'{}' is not a valid id", r.id); }
    if !matches!(r.mode.as_str(), "failover" | "aggregate") { bail!("mode must be failover or aggregate"); }
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    if r.providers.is_empty() { bail!("choose at least one provider"); }
    for p in &r.providers { if !reg.providers.iter().any(|x| &x.id == p) { bail!("no provider named '{p}'"); } }
    reg.routes.retain(|x| x.id != r.id);
    reg.routes.push(r);
    ctx.save_registry(&reg)
}

/// Remove a route; refused while an account is routed through it.
pub fn route_remove(ctx: &Ctx, id: &str) -> Result<()> {
    let _lock = ctx.lock_registry();
    let mut reg = ctx.registry()?;
    reg.remove_route(id)?;
    ctx.save_registry(&reg)
}

/// One setting changed and saved, for `hrm settings` and the window; the context comes back with it. The keys the
/// sync's own checks guard are refused, and a value of the wrong type is reported, never saved. A new place for
/// the account list gets the list before the setting points at it.
pub fn settings_set(ctx: &Ctx, key: &str, value: serde_json::Value) -> Result<Ctx> {
    // direct_connection too: like the mode it turns the journal on, which `computers set` follows with a fresh backfill
    if matches!(key, "device_id" | "incarnation" | "sync_mode" | "sync_folder" | "hub_url" | "direct_connection" | "sync_keys") {
        bail!("{key} is not changed here: the mode, the folder and the direct connection go through `hrm computers set`, a hub through `hrm hub join`, key sync through `hrm computers keys`, and this computer's ids are made once");
    }
    if key == "text_size" && !matches!(value.as_str(), Some("compact" | "comfortable" | "large")) { bail!("text_size is compact, comfortable or large"); }
    // a list saved at the old place while it is copied to the new one would be left behind
    let _list = if key == "registry_path" { Some(ctx.lock_registry_to_change()?) } else { None };
    crate::ctx::change_settings(&ctx.data, |s| {
        let mut v = serde_json::to_value(&*s)?;
        if v.get(key).is_none() { bail!("no setting named {key}"); }
        // choosing an age is what turns the archive on (Never turns it off): it is never on by a default alone
        if key == "archive_days" { v["archive_on"] = serde_json::json!(value.as_u64().map(|d| d > 0).unwrap_or(false)); }
        v[key] = value;
        let from = s.registry_path(&ctx.data);
        *s = serde_json::from_value(v).with_context(|| format!("that value does not fit {key}"))?;
        if key == "push_relay_url" && !s.push_relay_url.is_empty() { crate::companion::push::wake_url(&s.push_relay_url)?; }
        if key == "registry_path" {
            let to = s.registry_path(&ctx.data);
            if !(s.registry_path.is_empty() || to.is_absolute()) { bail!("give the account list's full path, ending in the file's name (profiles.json)"); }
            if to.is_dir() { bail!("{} is a folder: give the file's path, for example {}", to.display(), to.join("profiles.json").display()); }
            // a list already there is kept (a second computer joins a shared one that way); else this one goes along
            if to.exists() { Registry::load(&to)?; } else { Registry::load(&from)?.save(&to).with_context(|| format!("could not put the account list at {}; it stays where it was", to.display()))?; }
        }
        // sealing needs the ring key: the first computer to turn it on makes one (the window then shows its recovery key)
        if key == "archive_seal" && s.archive_seal { crate::sync::hub::ring_first(ctx)?; }
        Ok(())
    })?;
    let fresh = Ctx::open_at(&ctx.data, &ctx.home)?;
    // the block goes into every prompt file, or out of it, with the switch
    if key == "agent_hint" { crate::items::apply_hint(&fresh, &fresh.registry()?)?; }
    // Claude Code's sub-agent logs come into the list, or leave it, with the switch: the index is read again at once (KL-12)
    if key == "related_claude_subagents" && fresh.settings.related_claude_subagents != ctx.settings.related_claude_subagents {
        crate::index::refresh(&fresh, crate::index::Scope::All)?;
    }
    Ok(fresh)
}

/// The Computers settings changed and saved, for `hrm computers set` and the window: `{device_name?, sync_mode?,
/// sync_folder?, sync_transcripts?, sync_presence?, direct_connection?, messages_from_computers?, listen_port?}`; the context comes back with
/// them. Any other key (a hub's address is set by joining it) and a value of the wrong type are refused: the
/// journal passes over both, and the change would be reported as saved.
pub fn computers_set(ctx: &Ctx, a: &serde_json::Value) -> Result<Ctx> {
    for (k, v) in a.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
        let fits = match k.as_str() {
            "device_name" | "sync_mode" | "sync_folder" => v.is_string(),
            "sync_transcripts" | "sync_presence" | "direct_connection" | "messages_from_computers" => v.is_boolean(),
            "listen_port" => v.is_i64(),
            _ => bail!("{k} is not one of the Computers settings"),
        };
        if !fits { bail!("that value does not fit {k}"); }
    }
    let new = crate::journal::configure(&ctx.data, &ctx.home, a)?;
    let moved = new.settings.sync_mode == "folder" && (ctx.settings.sync_mode != "folder" || ctx.settings.sync_folder != new.settings.sync_folder);
    if moved && crate::sync::sealed::fresh(std::path::Path::new(&new.settings.sync_folder)) {
        // never on to a readable folder instead
        if let Err(e) = crate::sync::sealed::turn_on(&new) {
            crate::journal::configure(&ctx.data, &ctx.home, &serde_json::json!({"sync_mode": "off"}))?;
            return Err(e.context("the new sync folder could not be encrypted, so syncing stays off"));
        }
    }
    Ok(new)
}

/// What a change of the Computers settings ends with and answers: a round now while anything syncs (a folder, a
/// hub, the direct connection), else the status alone.
pub fn computers_round(ctx: &Ctx) -> Result<serde_json::Value> {
    if crate::journal::on(ctx) { crate::journal::round(ctx) } else { crate::journal::status(ctx) }
}

// ---------- home: totals, heatmap, request log ----------

#[derive(Debug, Clone, Serialize)]
pub struct HeatDay {
    pub day: String,
    pub tokens: i64,
    pub requests: i64,
    pub cost: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    /// API list-price cost of the tokens in range; None when no model's price is known.
    pub cost: Option<f64>,
    pub requests: i64,
    /// Every token processed: input, output, cache reads and cache writes.
    pub tokens: i64,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    /// Share of prompt tokens served from cache.
    pub cache_hit_rate: f64,
    pub today_cost: Option<f64>,
    pub today_tokens: i64,
    /// Share of tokens whose model has a known price.
    pub priced_share: f64,
    /// The last 53 weeks, oldest first, ending today.
    pub heatmap: Vec<HeatDay>,
}

fn harness_clause(h: Option<&str>) -> (&'static str, String) {
    match h {
        Some(h) if !h.is_empty() => ("harness = ?2", h.to_string()),
        _ => ("?2 = ?2", String::new()),
    }
}

/// First calendar day of the last `days` days (None: all time). Every Home number uses it, so "today" is the same day everywhere.
fn from_day(days: Option<i64>) -> String {
    let today = chrono::Local::now().date_naive();
    days.map(|d| (today - chrono::Duration::days(d.max(1) - 1)).format("%Y-%m-%d").to_string()).unwrap_or_else(|| "0000".into())
}

/// Totals for the last `days` days (None: all time) and a 53-week heatmap, optionally for one tool; `scope` "here"
/// keeps to this computer. Cost is the sum of what each request was valued at when it was read.
pub fn overview(ctx: &Ctx, days: Option<i64>, harness: Option<&str>, scope: Option<&str>) -> Result<Overview> {
    let today = chrono::Local::now().date_naive();
    let from = from_day(days);
    let heat_days = last_days(53 * 7);
    let (hc, hv) = harness_clause(harness);
    let (dc, dv) = device_clause(ctx, scope, 3);
    ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select day, sum(requests), sum(input), sum(output), sum(cache_read), sum(cache_write), sum(cost),
            coalesce(sum(priced_tokens), 0) from usage_day where day >= ?1 and {hc} and {dc} group by day"))?;
        let earliest = if from < heat_days[0] { from.clone() } else { heat_days[0].clone() };
        type Row = (String, i64, i64, i64, i64, i64, Option<f64>, i64);
        let rows: Vec<Row> = st.query_map(rusqlite::params![earliest, hv, dv], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?.collect::<rusqlite::Result<_>>()?;
        let today_s = today.format("%Y-%m-%d").to_string();
        let mut o = Overview { cost: None, requests: 0, tokens: 0, input: 0, output: 0, cache_read: 0, cache_write: 0, cache_hit_rate: 0.0, today_cost: None, today_tokens: 0, priced_share: 0.0,
            heatmap: heat_days.iter().map(|d| HeatDay { day: d.clone(), tokens: 0, requests: 0, cost: 0.0 }).collect() };
        let mut priced_tokens = 0i64;
        for (day, n, i, out, cr, cw, cost, priced) in rows {
            let tokens = i + out + cr + cw;
            if let Some(h) = o.heatmap.iter_mut().find(|h| h.day == day) {
                h.tokens += tokens;
                h.requests += n;
                h.cost += cost.unwrap_or(0.0);
            }
            if day == today_s {
                o.today_tokens += tokens;
                if let Some(x) = cost { o.today_cost = Some(o.today_cost.unwrap_or(0.0) + x); }
            }
            if day < from { continue; }
            o.requests += n;
            o.input += i;
            o.output += out;
            o.cache_read += cr;
            o.cache_write += cw;
            o.tokens += tokens;
            if let Some(x) = cost { o.cost = Some(o.cost.unwrap_or(0.0) + x); priced_tokens += priced; }
        }
        let prompt = o.input + o.cache_read + o.cache_write;
        o.cache_hit_rate = if prompt > 0 { o.cache_read as f64 / prompt as f64 } else { 0.0 };
        o.priced_share = if o.tokens > 0 { priced_tokens as f64 / o.tokens as f64 } else { 0.0 };
        Ok(o)
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct RequestRow {
    pub ts: i64,
    pub harness: String,
    pub profile: String,
    pub model: String,
    pub project: String,
    pub session_id: String,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub cost: Option<f64>,
    pub ttft_ms: Option<i64>,
    pub gen_ms: Option<i64>,
    /// The computer it ran on.
    pub device: String,
}

/// Every model response, newest first: (total count, one page of rows).
pub fn request_log(ctx: &Ctx, days: Option<i64>, harness: Option<&str>, limit: i64, offset: i64) -> Result<(i64, Vec<RequestRow>)> {
    request_log_since(ctx, days, None, harness, None, limit, offset)
}

/// The same, from `since_ms` (epoch ms) when given instead of whole calendar days; `scope` "here" keeps to this computer.
pub fn request_log_since(ctx: &Ctx, days: Option<i64>, since_ms: Option<i64>, harness: Option<&str>, scope: Option<&str>, limit: i64, offset: i64) -> Result<(i64, Vec<RequestRow>)> {
    let since = from_day(days);
    let since_ms = since_ms.unwrap_or(0);
    let (hc, hv) = harness_clause(harness);
    let (dc4, dv) = device_clause(ctx, scope, 4);
    let (dc6, _) = device_clause(ctx, scope, 6);
    ctx.db.read(|c| {
        let total: i64 = c.query_row(&format!("select count(*) from usage where day >= ?1 and {hc} and ts >= ?3 and {dc4}"), rusqlite::params![since, hv, since_ms, dv], |r| r.get(0))?;
        let mut st = c.prepare(&format!("select ts, harness, profile, model, project, session_id, input, output, cache_read, cache_write, ttft_ms, gen_ms, cost_usd, device from usage where day >= ?1 and {hc} and ts >= ?5 and {dc6} order by ts desc limit ?3 offset ?4"))?;
        let rows = st.query_map(rusqlite::params![since, hv, limit, offset, since_ms, dv], |r| {
            Ok(RequestRow { ts: r.get(0)?, harness: r.get(1)?, profile: r.get(2)?, model: r.get(3)?, project: r.get(4)?, session_id: r.get(5)?, input: r.get(6)?, output: r.get(7)?,
                cache_read: r.get(8)?, cache_write: r.get(9)?, cost: r.get(12)?, ttft_ms: r.get(10)?, gen_ms: r.get(11)?, device: r.get(13)? })
        })?.collect::<rusqlite::Result<_>>()?;
        Ok((total, rows))
    })
}

/// Tokens per calendar day over the last 53 weeks, split by computer: `{days: [{day, tokens, by_device: {id: tokens}}]}`.
pub fn activity(ctx: &Ctx, harness: Option<&str>, scope: Option<&str>) -> Result<serde_json::Value> {
    let days = last_days(53 * 7);
    let (hc, hv) = harness_clause(harness);
    let (dc, dv) = device_clause(ctx, scope, 3);
    let mut out: Vec<serde_json::Value> = days.iter().map(|d| serde_json::json!({"day": d, "tokens": 0, "by_device": {}})).collect();
    ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select day, device, sum(input + output + cache_read + cache_write) from usage_day where day >= ?1 and {hc} and {dc} group by day, device"))?;
        for r in st.query_map(rusqlite::params![days[0], hv, dv], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?.flatten() {
            if let Some(i) = days.iter().position(|d| *d == r.0) {
                out[i]["tokens"] = serde_json::json!(out[i]["tokens"].as_i64().unwrap_or(0) + r.2);
                out[i]["by_device"][r.1] = serde_json::json!(r.2);
            }
        }
        Ok(())
    })?;
    Ok(serde_json::json!({"days": out}))
}

#[derive(Debug, Clone, Serialize)]
pub struct Breakdown {
    pub key: String,
    pub harness: String,
    pub requests: i64,
    pub tokens: i64,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cost: Option<f64>,
    pub cache_hit_rate: f64,
}

/// Requests, tokens and cost per account ("profile") or per model, biggest first.
pub fn breakdown(ctx: &Ctx, by: &str, days: Option<i64>, harness: Option<&str>) -> Result<Vec<Breakdown>> { breakdown_of(ctx, by, days, harness, None) }

/// `breakdown`, kept to one account when `profile` is given.
pub fn breakdown_of(ctx: &Ctx, by: &str, days: Option<i64>, harness: Option<&str>, profile: Option<&str>) -> Result<Vec<Breakdown>> { breakdown_in(ctx, by, days, harness, profile, None) }

/// `breakdown_of` of one computer (`scope`: "here" or its id; none or "all" for every computer).
pub fn breakdown_in(ctx: &Ctx, by: &str, days: Option<i64>, harness: Option<&str>, profile: Option<&str>, scope: Option<&str>) -> Result<Vec<Breakdown>> {
    let since = from_day(days);
    let (dc, dv) = device_clause(ctx, scope, 4);
    let (hc, hv) = harness_clause(harness);
    let (pc, pv) = match profile { Some(p) if !p.is_empty() => ("profile = ?3", p.to_string()), _ => ("?3 = ?3", String::new()) };
    let key = if by == "model" { "model" } else { "profile" };
    ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select {key}, max(harness), sum(requests), sum(input), sum(output), sum(cache_read), sum(cache_write), sum(cost) from usage_day where day >= ?1 and {hc} and {pc} and {dc} group by {key}"))?;
        let mut map: BTreeMap<String, Breakdown> = BTreeMap::new();
        let mut prompt: HashMap<String, (i64, i64)> = HashMap::new();
        for r in st.query_map(rusqlite::params![since, hv, pv, dv], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?, r.get::<_, i64>(6)?, r.get::<_, Option<f64>>(7)?)))?.flatten() {
            let (k, h, n, i, o, cr, cw, cost) = r;
            let e = map.entry(k.clone()).or_insert(Breakdown { key: k.clone(), harness: h, requests: 0, tokens: 0, input: 0, output: 0, cache_read: 0, cost: None, cache_hit_rate: 0.0 });
            e.requests += n;
            e.input += i;
            e.output += o;
            e.cache_read += cr;
            e.tokens += i + o + cr + cw;
            if let Some(c) = cost { e.cost = Some(e.cost.unwrap_or(0.0) + c); }
            let pe = prompt.entry(k).or_insert((0, 0));
            pe.0 += cr;
            pe.1 += i + cr + cw;
        }
        let mut v: Vec<Breakdown> = map.into_values().map(|mut b| { let (cr, all) = prompt[&b.key]; b.cache_hit_rate = if all > 0 { cr as f64 / all as f64 } else { 0.0 }; b }).collect();
        v.sort_by(|a, b| b.tokens.cmp(&a.tokens));
        Ok(v)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(t: &tempfile::TempDir) -> Ctx { Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap() }

    fn refused(r: Result<impl Sized>) -> String { format!("{:#}", r.err().expect("refused")) }

    #[test]
    fn a_project_costs_what_its_sessions_cost_on_every_computer_whatever_their_folders_are_here() {
        let t = tempfile::tempdir().unwrap();
        let ctx = crate::index::tests::computer(t.path());
        let other = "0b1c2d3e-aaaa-4bbb-8ccc-1234567890ab";
        // two repositories on this disk, each with a session of this computer
        let repo = |dir: &str, name: &str| { let d = ctx.home.join(dir); std::fs::create_dir_all(d.join(".git")).unwrap(); std::fs::write(d.join(".git").join("config"), format!("[remote \"origin\"]\n\turl = git@github.com:example/{name}.git\n")).unwrap(); d.display().to_string() };
        let (app, billing) = (repo("work", "app"), repo("billing", "billing"));
        let at = chrono::Utc::now().to_rfc3339();
        crate::index::tests::claude_file(&ctx, "s-app", "one", &at);
        std::fs::write(ctx.home.join(".claude").join("projects").join("p").join("s-billing.jsonl"), format!("{}\n", serde_json::json!({"type": "user", "sessionId": "s-billing", "cwd": billing, "timestamp": at, "message": {"role": "user", "content": "two"}}))).unwrap();
        crate::index::refresh(&ctx, crate::index::Scope::All).unwrap();
        // the other computer's sessions as the journal merged them: one of the same repository in a folder that is not on this disk,
        // one in a folder that is `billing` here, one of a project only that computer has
        let theirs = [("r-app", "/home/alex/src/app", "github.com/example/app", 0.5), ("r-app-2", billing.as_str(), "github.com/example/app", 0.125), ("r-docs", "/home/alex/src/docs", "github.com/example/docs", 0.25)];
        let now = now_ms();
        let used = |id: &str, session: &str, folder: &str| UsageRow { request_id: id.into(), profile: "claude-main".into(), harness: "claude".into(), ts: now, model: "m".into(), project: folder.into(), session_id: session.into(),
            input: 100, output: 10, cache_read: 0, cache_write: 0, ttft_ms: None, gen_ms: None };
        ctx.db.with(|c| {
            crate::db::upsert_usage(c, &used("u1", "s-app", &app), &ctx.db.device, Some(1.0), Some("t"))?;
            crate::db::upsert_usage(c, &used("u2", "s-billing", &billing), &ctx.db.device, Some(2.0), Some("t"))?;
            for (id, cwd, key, cost) in theirs {
                let m = SessionMeta { harness: "claude".into(), profile: "claude-main".into(), id: id.into(), cwd: cwd.into(), started_at: now, last_active_at: now, tokens: 110, project_key: key.into(), project_name: key.rsplit('/').next().unwrap().into(), ..Default::default() };
                crate::db::upsert_session(c, &crate::db::session_key(&m), &m, other)?;
                crate::db::upsert_usage(c, &used(&format!("u-{id}"), id, cwd), other, Some(cost), Some("t"))?;
            }
            Ok(())
        }).unwrap();
        let cost = |scope: Option<&str>| { let mut v: Vec<(String, Option<f64>, i64)> = projects(&ctx, None, scope).unwrap().into_iter().map(|p| (p.key, p.cost, p.series.iter().sum())).collect(); v.sort_by(|a, b| a.0.cmp(&b.0)); v };
        assert_eq!(cost(None), vec![("github.com/example/app".to_string(), Some(1.625), 330), ("github.com/example/billing".to_string(), Some(2.0), 110), ("github.com/example/docs".to_string(), Some(0.25), 110)]);
        assert_eq!(cost(Some("here")), vec![("github.com/example/app".to_string(), Some(1.0), 110), ("github.com/example/billing".to_string(), Some(2.0), 110)]);
        // one other computer, by its id: its sessions and its requests alone, in Projects and in Usage
        assert_eq!(cost(Some(other)), vec![("github.com/example/app".to_string(), Some(0.625), 220), ("github.com/example/docs".to_string(), Some(0.25), 110)]);
        assert!(projects(&ctx, None, None).unwrap().iter().all(|p| p.used == p.series.iter().sum::<i64>()), "every token of the range beside the series");
        let tokens = |scope: Option<&str>| breakdown_in(&ctx, "profile", None, None, None, scope).unwrap().iter().map(|b| b.tokens).sum::<i64>();
        assert_eq!([tokens(None), tokens(Some("all")), tokens(Some("here")), tokens(Some(other))], [550, 550, 220, 330]);
        // all time (0 days) starts at the first day with usage: here it is today
        let all = usage_summary_in(&ctx, 0, None, Some(other)).unwrap();
        assert_eq!((all.days.len(), all.total), (1, 330));
    }

    #[test]
    fn the_usage_summary_counts_every_token_of_a_day_for_each_account_beside_its_input_and_output() {
        let t = tempfile::tempdir().unwrap();
        let ctx = crate::index::tests::computer(t.path());
        let now = now_ms();
        let used = |id: &str, profile: &str, ts: i64, cache_read: i64, cache_write: i64| UsageRow { request_id: id.into(), profile: profile.into(), harness: "claude".into(), ts, model: "m".into(), project: String::new(), session_id: "s".into(),
            input: 100, output: 10, cache_read, cache_write, ttft_ms: None, gen_ms: None };
        ctx.db.with(|c| {
            crate::db::upsert_usage(c, &used("a1", "claude-main", now, 1000, 50), &ctx.db.device, Some(1.0), Some("t"))?;
            crate::db::upsert_usage(c, &used("a2", "claude-main", now, 2000, 0), &ctx.db.device, Some(1.0), Some("t"))?;
            crate::db::upsert_usage(c, &used("b1", "work", now, 0, 0), &ctx.db.device, None, None)?;
            Ok(())
        }).unwrap();
        let s = usage_summary(&ctx, 7, None).unwrap();
        assert_eq!(s.days.len(), 7);
        // today is the last day: input and output alone in `by_profile`, every token in `all_by_profile`
        assert_eq!((s.by_profile["claude-main"][6], s.all_by_profile["claude-main"][6]), (220, 3270));
        assert_eq!((s.by_profile["work"][6], s.all_by_profile["work"][6]), (110, 110));
        assert_eq!(s.all_by_profile["claude-main"][..6].iter().sum::<i64>(), 0, "nothing on the days before");
        // and they add up to what the breakdown by account counts
        let by: BTreeMap<String, i64> = breakdown(&ctx, "profile", Some(7), None).unwrap().into_iter().map(|b| (b.key, b.tokens)).collect();
        for (k, v) in &s.all_by_profile { assert_eq!(v.iter().sum::<i64>(), by[k], "{k}"); }
        // one account alone
        let one = usage_summary(&ctx, 7, Some("work")).unwrap();
        assert_eq!(one.all_by_profile.keys().collect::<Vec<_>>(), vec!["work"]);
    }

    #[test]
    fn the_tool_list_names_every_tool_and_whether_its_program_is_found_the_same_at_every_ask() {
        let found: Vec<(String, bool)> = harness::all().iter().map(|h| (h.id().to_string(), crate::launch::resolve_program(h.id(), h.binary()).is_ok())).collect();
        for _ in 0..2 { assert_eq!(harnesses().into_iter().map(|h| (h.id, h.installed)).collect::<Vec<_>>(), found); }
    }

    #[test]
    fn a_pinned_project_is_listed_without_a_session_in_the_range() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let ctx = settings_set(&ctx, "pinned_projects", serde_json::json!(["github.com/example/quiet"])).unwrap();
        let p = projects(&ctx, Some(7), None).unwrap();
        assert_eq!(p.iter().map(|p| (p.key.as_str(), p.pinned, p.sessions)).collect::<Vec<_>>(), [("github.com/example/quiet", true, 0)]);
    }

    #[test]
    fn a_provider_whose_list_cannot_be_saved_keeps_its_key() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let id = format!("keep{}", std::process::id());
        let p = Provider { id: id.clone(), name: "Keep".into(), base_url: "https://keep.example".into(), format: "openai".into(), models: vec![], no_key: false };
        let key = || crate::secrets::get_key(&crate::secrets::provider_target(&id));
        provider_add(&ctx, p.clone(), Some("k1")).unwrap();
        // a list a newer version wrote is not saved from here: the key stays as it was
        let (path, text) = (ctx.registry_path(), std::fs::read_to_string(ctx.registry_path()).unwrap());
        std::fs::write(&path, text.replacen("\"version\": 2", "\"version\": 99", 1)).unwrap();
        assert!(refused(provider_remove(&ctx, &id)).contains("newer"));
        assert!(refused(provider_add(&ctx, p, Some("k2"))).contains("newer"));
        assert_eq!(key().as_deref(), Some("k1"));
        std::fs::write(&path, text).unwrap();
        provider_remove(&ctx, &id).unwrap();
        assert_eq!(key(), None);
    }

    #[test]
    fn a_route_is_checked_the_same_for_the_window_and_the_command_line() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let mut reg = ctx.registry().unwrap();
        reg.providers.push(Provider { id: "one".into(), name: "One".into(), base_url: "https://one.example".into(), format: "openai".into(), models: vec![], no_key: false });
        ctx.save_registry(&reg).unwrap();
        let route = |id: &str, mode: &str, providers: &[&str]| Route { id: id.into(), mode: mode.into(), providers: providers.iter().map(|p| p.to_string()).collect(), default_provider: None, auto: false };
        assert!(refused(route_add(&ctx, route("r", "both", &["one"]))).contains("mode must be failover or aggregate"));
        assert!(refused(route_add(&ctx, route("r r", "failover", &["one"]))).contains("not a valid id"));
        assert!(refused(route_add(&ctx, route("r", "failover", &[]))).contains("at least one provider"));
        assert!(refused(route_add(&ctx, route("r", "failover", &["two"]))).contains("no provider named 'two'"));
        assert!(ctx.registry().unwrap().routes.is_empty(), "a refused route is not saved");
        route_add(&ctx, route("r", "failover", &["one"])).unwrap();
        route_add(&ctx, route("r", "aggregate", &["one"])).unwrap();
        let routes = ctx.registry().unwrap().routes;
        assert_eq!((routes.len(), routes[0].mode.as_str()), (1, "aggregate"), "the same id replaces the route");
        // refused before its key is looked for or saved
        let p = Provider { id: "two".into(), name: "Two".into(), base_url: "ftp://two.example".into(), format: "openai".into(), models: vec![], no_key: false };
        assert!(refused(provider_add(&ctx, p, Some("k"))).contains("http://"));

        // tried as the router would ask it: the address and headers of its format, the first model, the key typed
        let serve_all = |statuses: &[&'static str]| {
            let statuses = statuses.to_vec();
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            let t = std::thread::spawn(move || statuses.into_iter().map(|status| {
                use std::io::{Read, Write};
                let (mut s, _) = l.accept().unwrap();
                let (mut got, mut buf) = (String::new(), [0u8; 4096]);
                // the head, then the body its content-length names
                loop {
                    let n = s.read(&mut buf).unwrap();
                    got.push_str(&String::from_utf8_lossy(&buf[..n]));
                    let Some(end) = got.find("\r\n\r\n") else { continue };
                    let len = got.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                    if n == 0 || got.len() >= end + 4 + len { break; }
                }
                let body = if status.starts_with("400") { r#"{"error": "Use 'max_completion_tokens' instead."}"# } else { r#"{"error": "said  no"}"# };
                write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
                got.to_lowercase()
            }).collect::<Vec<_>>().join("\n--\n"));
            (port, t)
        };
        let serve = |status: &'static str| serve_all(&[status]);
        let prov = |format: &str, port: u16, tail: &str, models: &[&str]| Provider { id: "t".into(), name: "T".into(), base_url: format!("http://127.0.0.1:{port}{tail}"), format: format.into(), models: models.iter().map(|m| m.to_string()).collect(), no_key: false };
        let (port, t) = serve("200 OK");
        assert!(provider_test(&prov("anthropic", port, "", &[" m-one ", "m-two"]), Some("sk-typed")).unwrap().starts_with("m-one answered in "));
        let got = t.join().unwrap();
        assert!(got.starts_with("post /v1/messages ") && got.contains("x-api-key: sk-typed") && got.contains("anthropic-version: 2023-06-01") && got.contains(r#""model":"m-one""#), "{got}");
        let (port, t) = serve("401 Unauthorized");
        let said = refused(provider_test(&prov("openai", port, "/v1/", &["gpt"]), Some("sk-typed")));
        assert_eq!(said, format!(r#"http://127.0.0.1:{port}/v1/chat/completions answered 401: {{"error": "said no"}}"#));
        let got = t.join().unwrap();
        assert!(got.starts_with("post /v1/chat/completions ") && got.contains("authorization: bearer sk-typed") && !got.contains("x-api-key"), "{got}");
        // an OpenAI-format provider is also asked for /responses: whether Codex can use it, not a failure when it cannot
        let (port, t) = serve_all(&["200 OK", "404 Not Found"]);
        assert!(provider_test(&prov("openai", port, "/v1", &["gpt"]), Some("k")).unwrap().ends_with("it does not serve /responses, so Codex cannot use it (Claude Code can)"));
        assert!(t.join().unwrap().contains("post /v1/responses "));
        let (port, t) = serve_all(&["200 OK", "200 OK"]);
        assert!(provider_test(&prov("openai", port, "/v1", &["gpt"]), Some("k")).unwrap().ends_with("it also serves /responses, so Codex can use it"));
        t.join().unwrap();
        // a server whose model refuses `max_tokens` by naming the other field is asked again with that one
        let (port, t) = serve_all(&["400 Bad Request", "200 OK", "200 OK"]);
        assert!(provider_test(&prov("openai", port, "/v1", &["gpt"]), Some("k")).unwrap().starts_with("gpt answered in "));
        let got = t.join().unwrap();
        let sent: Vec<&str> = got.split("\n--\n").collect();
        assert!(sent[0].contains(r#""max_tokens":16"#) && sent[1].contains(r#""max_completion_tokens":16"#) && !sent[1].contains("max_tokens"), "{got}");
        assert_eq!((max_tokens_name("https://api.openai.com/v1"), max_tokens_name("https://openrouter.ai/api/v1")), ("max_completion_tokens", "max_tokens"));
        // no model listed: the model list is asked for, and the answer says no model was tried
        let (port, t) = serve("200 OK");
        assert!(provider_test(&prov("openai", port, "/v1", &[]), Some("k")).unwrap().contains("no model was tried"));
        assert!(t.join().unwrap().starts_with("get /v1/models "));
        // nothing listening there, and no key typed or saved
        let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(refused(provider_test(&prov("openai", dead, "/v1", &["gpt"]), Some("k"))).contains("the connection failed"));
        assert!(refused(provider_test(&prov("openai", dead, "/v1", &["gpt"]), None)).contains("enter the provider's key"));
        assert_eq!(ctx.registry().unwrap().providers.len(), 1);
        // a server that takes no key is asked without one
        let (port, t) = serve("200 OK");
        assert!(provider_test(&Provider { no_key: true, ..prov("anthropic", port, "", &["m"]) }, None).is_ok());
        let got = t.join().unwrap();
        assert!(!got.contains("authorization") && !got.contains("x-api-key"), "{got}");
        // for Codex, an endpoint without /responses fails
        let (port, t) = serve_all(&["200 OK", "404 Not Found"]);
        assert!(refused(provider_test_for(&prov("openai", port, "/v1", &["gpt"]), Some("k"), "codex")).contains("Codex cannot use it"));
        t.join().unwrap();
    }

    /// Answers each request in turn with (status, body) and gives back the request lines and headers.
    fn answers(list: Vec<(&'static str, &'static str)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        (at, std::thread::spawn(move || list.into_iter().map(|(status, body)| {
            let (mut s, _) = l.accept().unwrap();
            let (mut got, mut buf) = (String::new(), [0u8; 4096]);
            while !got.contains("\r\n\r\n") { let n = s.read(&mut buf).unwrap(); got.push_str(&String::from_utf8_lossy(&buf[..n])); }
            write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
            got.to_lowercase()
        }).collect()))
    }

    #[test]
    fn a_check_of_a_provider_takes_its_key_to_no_other_host() {
        let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        other.set_nonblocking(true).unwrap();
        let away: &'static str = Box::leak(format!("307 Temporary Redirect\r\nlocation: http://localhost:{}/v1/models", other.local_addr().unwrap().port()).into_boxed_str());
        let (at, t) = answers(vec![(away, "{}"); 3]);
        assert_eq!(context_at(&format!("{at}/v1/models"), "k", "m"), None);
        assert!(provider_models(&at, "anthropic", "k").is_err());
        let p = Provider { id: "x".into(), name: "x".into(), base_url: at, format: "anthropic".into(), models: vec!["m".into()], no_key: false };
        assert!(provider_try(&p, Some("k")).is_err());
        assert!(t.join().unwrap().iter().all(|r| r.contains("x-api-key: k")));
        assert!(other.accept().is_err(), "nothing was sent there");
    }

    #[test]
    fn an_address_is_asked_for_its_models_and_says_whether_it_wants_a_key() {
        let list = r#"{"data": [{"id": "qwen"}, {"id": "llama"}]}"#;
        let (at, t) = answers(vec![("200 OK", list)]);
        let s = provider_models(&format!("{at}/"), "", "").unwrap();
        assert_eq!((s.base_url, s.format.as_str(), s.models, s.needs_key), (format!("{at}/v1"), "openai", vec!["qwen".to_string(), "llama".into()], false));
        assert!(!t.join().unwrap()[0].contains("authorization"));
        // not under /v1: the address as it was typed
        let (at, t) = answers(vec![("404 Not Found", "{}"), ("200 OK", list)]);
        assert_eq!(provider_models(&at, "", "").unwrap().base_url, at);
        t.join().unwrap();
        let (at, t) = answers(vec![("401 Unauthorized", "{}"), ("404 Not Found", "{}")]);
        let s = provider_models(&at, "", "").unwrap();
        assert!(s.needs_key && s.base_url == format!("{at}/v1"));
        t.join().unwrap();
        let (at, t) = answers(vec![("200 OK", list)]);
        assert_eq!(provider_models(&at, "anthropic", "k").unwrap().base_url, at);
        let got = t.join().unwrap();
        assert!(got[0].starts_with("get /v1/models?limit=1000 ") && got[0].contains("x-api-key: k"), "{got:?}");
        let (at, t) = answers(vec![("200 OK", "<html>"), ("200 OK", "<html>")]);
        assert!(refused(provider_models(&at, "", "")).contains("not a list of models"));
        t.join().unwrap();
    }

    #[test]
    fn an_account_is_added_with_its_connections_or_not_at_all() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        // keys go to the store by id: this test's own
        let (a, b) = (format!("a{}", &random_token()[..12]), format!("b{}", &random_token()[..12]));
        let new = |id: &str, key: Option<&str>, no_key: bool| NewConnection { provider: Provider { id: id.into(), name: id.into(), base_url: "http://127.0.0.1:9/v1".into(), format: "openai".into(), models: vec!["m1".into()], no_key }, key: key.map(String::from) };
        let req = |name: &str, model: &str, connections: &[&str], new_connections: Vec<NewConnection>| AddRequest { name: name.into(), harness: "claude".into(), kind: Kind::Routed, email: None, api_key: None, base_url: None, model: Some(model.into()), route: None,
            connections: connections.iter().map(|c| c.to_string()).collect(), new_connections, intro: None, main: false };
        let key = |id: &str| crate::secrets::get_key(&crate::secrets::provider_target(id));
        let clean = |ctx: &Ctx| { let r = ctx.registry().unwrap(); r.providers.is_empty() && r.routes.is_empty() && r.profiles.is_empty() };
        assert!(refused(add_profile(&ctx, req("one", "m1", &[&a], vec![new(&a, None, false)]))).contains("enter the key"));
        assert!(refused(add_profile(&ctx, req("bad name", "m1", &[&a], vec![new(&a, Some("k"), false)]))).contains("not a valid name"));
        assert!(refused(add_profile(&ctx, req("one", "m1", &["nobody"], vec![]))).contains("no connection named"));
        assert!(clean(&ctx) && key(&a).is_none(), "a refused account leaves nothing");
        // the folder cannot be made, after the key was saved: the key goes too
        let home = crate::harness::by_id("claude").unwrap().home(&ctx, &Profile { name: "one".into(), label: None, harness: "claude".into(), kind: Kind::Routed, email: None, main: false, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 });
        std::fs::create_dir_all(home.parent().unwrap()).unwrap();
        std::fs::write(&home, "a file in the way").unwrap();
        assert!(add_profile(&ctx, req("one", "m1", &[&a], vec![new(&a, Some("k"), false)])).is_err());
        assert!(clean(&ctx) && key(&a).is_none(), "a failed account leaves nothing");
        // a key that was under that name before is there again
        crate::secrets::set_key(&crate::secrets::provider_target(&a), "older").unwrap();
        assert!(add_profile(&ctx, req("one", "m1", &[&a], vec![new(&a, Some("k"), false)])).is_err());
        assert_eq!(key(&a).as_deref(), Some("older"));
        crate::secrets::delete(&crate::secrets::provider_target(&a)).unwrap();
        std::fs::remove_file(&home).unwrap();

        add_profile(&ctx, req("one", "m1", &[&a, &b], vec![new(&a, Some(" k "), false), new(&b, None, true)])).unwrap();
        assert_eq!((key(&a).as_deref(), key(&b)), (Some("k"), None));
        // a saved connection is used again, with another model; its key is never replaced by an add
        add_profile(&ctx, req("two", "m2", &[&a], vec![])).unwrap();
        assert!(refused(add_profile(&ctx, req("three", "m1", &[&a], vec![new(&a, Some("other"), false)]))).contains("already saved"));
        let reg = ctx.registry().unwrap();
        assert_eq!(key(&a).as_deref(), Some("k"));
        assert_eq!(reg.providers.iter().find(|p| p.id == a).unwrap().models, ["m1", "m2"]);
        // the model changed later is served too
        update_profile(&ctx, "two", None, None, Some("m3".into()), None).unwrap();
        assert_eq!(ctx.registry().unwrap().providers.iter().find(|p| p.id == a).unwrap().models, ["m1", "m2", "m3"]);
        let of = |n: &str| reg.routes.iter().find(|r| Some(&r.id) == reg.get(n).unwrap().route.as_ref()).unwrap().clone();
        assert_eq!((of("one").providers, of("two").providers, of("one").auto), (vec![a.clone(), b.clone()], vec![a.clone()], true));
        // removed: the accounts' own routes go with them, the connections stay until they are removed
        assert!(refused(provider_remove(&ctx, &a)).contains("account one still uses"));
        for n in ["one", "two"] { remove_profile(&ctx, n, false).unwrap(); }
        assert!(ctx.registry().unwrap().routes.is_empty());
        for id in [&a, &b] { provider_remove(&ctx, id).unwrap(); }
        assert!(clean(&ctx) && key(&a).is_none());
    }

    #[test]
    fn live_limits_are_refused_for_accounts_no_tool_reads_them_for() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let mut reg = ctx.registry().unwrap();
        for (name, harness, kind) in [("codex-1", "codex", Kind::Subscription), ("claude-key", "claude", Kind::ApiKey)] {
            reg.add_profile(Profile { name: name.into(), label: None, harness: harness.into(), kind, email: None, main: false, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
        }
        ctx.save_registry(&reg).unwrap();
        for name in ["codex-1", "claude-key"] { assert!(refused(quota_live(&ctx, name)).contains("only available for Claude, Grok and Antigravity subscription accounts"), "{name}"); }
        assert!(quota_live(&ctx, "nobody").is_err());
    }

    /// A row named by its id is found through the index on it, in the index's rows and the archived ones: the
    /// family's lookups and every `session_row` then cost a few pages, where each scanned every session.
    #[test]
    fn a_session_named_by_its_id_is_read_through_the_index_on_it_not_by_a_scan() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        for w in ["profile = ?2 and id = ?3", "id in (select value from json_each(?3)) and ?2 = ?2"] {
            let plan: Vec<String> = ctx.db.read(|c| {
                let mut st = c.prepare(&format!("explain query plan select key, json from ({ROWS}) where {w} order by last_active_at desc, archived, key"))?;
                let v = st.query_map(rusqlite::params![ctx.db.device, "work", "[\"s-1\"]"], |r| r.get::<_, String>(3))?.collect::<rusqlite::Result<_>>()?;
                Ok(v)
            }).unwrap();
            assert!(plan.iter().any(|l| l.contains("SEARCH sessions USING INDEX sessions_id")) && plan.iter().any(|l| l.contains("SEARCH archived USING INDEX archived_id")), "{w}: {plan:#?}");
            assert!(!plan.iter().any(|l| l.contains("SCAN sessions") || l.contains("SCAN archived")), "{w}: {plan:#?}");
        }
    }

    #[test]
    fn tags_are_cleaned_and_only_sessions_and_projects_take_them() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        assert!(refused(tag_set(&ctx, "account", "a", &["x".into()])).contains("session or project"));
        tag_set(&ctx, "project", "p", &[" release ".into(), "".into(), "  ".into()]).unwrap();
        assert_eq!(ctx.db.tag_list().unwrap(), vec![("release".to_string(), 0, 1)]);
        tag_set(&ctx, "project", "p", &[]).unwrap();
        assert!(ctx.db.tag_list().unwrap().is_empty());
    }

    #[test]
    fn an_mcp_server_is_saved_by_one_rule_for_the_window_and_the_command_line() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let server = |name: &str, transport: &str, command: Option<&str>, url: Option<&str>| McpServer { name: name.into(), transport: transport.into(), command: command.map(String::from), url: url.map(String::from), ..Default::default() };
        let on_for = |name: &str| ctx.registry().unwrap().targets.iter().filter(|t| t.kind == "mcp" && t.item == name).map(|t| t.harness.clone()).collect::<Vec<_>>();
        // no transport named: by what was given (the command line's rule)
        mcp_save(&ctx, server("fs", "", Some("npx"), None), false, None).unwrap();
        mcp_save(&ctx, server("docs", "", None, Some("https://mcp.example.com/mcp")), false, Some(&["codex".into(), "claude".into()])).unwrap();
        assert_eq!(ctx.registry().unwrap().mcp.iter().map(|m| (m.name.clone(), m.transport.clone())).collect::<Vec<_>>(), vec![("fs".to_string(), "stdio".to_string()), ("docs".to_string(), "http".to_string())]);
        assert_eq!((on_for("fs"), on_for("docs")), (vec![], vec!["claude".to_string(), "codex".to_string()]), "the tools named, and no tick without them");
        // a name the list has is refused unless it is an edit (the window's check)
        assert!(refused(mcp_save(&ctx, server("fs", "stdio", Some("node"), None), false, None)).contains("a server named 'fs' already exists"));
        assert_eq!(ctx.registry().unwrap().mcp[0].command.as_deref(), Some("npx"));
        // an edit without tools keeps its ticks (the command line's replace); with them, every other tool goes off
        mcp_save(&ctx, server("docs", "http", None, Some("https://mcp.example.com/v2")), true, None).unwrap();
        assert_eq!((ctx.registry().unwrap().mcp[1].url.as_deref(), on_for("docs").len()), (Some("https://mcp.example.com/v2"), 2));
        mcp_save(&ctx, server("docs", "http", None, Some("https://mcp.example.com/v2")), true, Some(&["codex".into()])).unwrap();
        assert_eq!(on_for("docs"), vec!["codex".to_string()]);
        // what the list refuses is not saved
        assert!(refused(mcp_save(&ctx, server("no name", "", Some("npx"), None), false, None)).contains("not a valid name"));
        assert!(refused(mcp_save(&ctx, server("web", "http", None, None), false, None)).contains("needs a URL"));
        assert_eq!(ctx.registry().unwrap().mcp.len(), 2);
    }

    /// A Codex main profile and a second account, saved; their skills folders.
    fn two_codex_accounts(ctx: &Ctx) -> (PathBuf, PathBuf) {
        let mut reg = ctx.registry().unwrap();
        for (name, main) in [("codex-main", true), ("codex-work", false)] {
            reg.add_profile(Profile { name: name.into(), label: None, harness: "codex".into(), kind: Kind::Subscription, email: None, main, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
        }
        ctx.save_registry(&reg).unwrap();
        let skills = |name: &str| { let p = reg.get(name).unwrap(); harness::of(p).item_paths(ctx, p).skills.unwrap() };
        (skills("codex-main"), skills("codex-work"))
    }

    #[test]
    fn imported_skills_reach_the_tools_other_accounts_at_once() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let (main, work) = two_codex_accounts(&ctx);
        std::fs::create_dir_all(main.join("notes")).unwrap();
        std::fs::write(main.join("notes").join("SKILL.md"), "---\nname: notes\n---\n").unwrap();
        let (added, kept, sync) = skill_import(&ctx, "codex").unwrap();
        assert_eq!((added, kept), (vec!["notes".to_string()], vec![]));
        assert!(crate::shared::is_link(&main.join("notes")) && crate::items::skill_store(&ctx).join("notes").join("SKILL.md").is_file(), "moved to the store and linked back");
        // the command line synced after its import; the window left the other accounts for the next sync
        assert!(crate::shared::is_link(&work.join("notes")) && work.join("notes").join("SKILL.md").is_file(), "{sync:?}");
        assert!(refused(skill_import(&ctx, "opencode")).contains("no main opencode profile"));
    }

    #[test]
    fn a_skill_is_installed_ticked_and_linked_in_one_step_and_an_unknown_tool_is_refused_first() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let (main, work) = two_codex_accounts(&ctx);
        let src = t.path().join("notes");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("SKILL.md"), "---\nname: notes\n---\n").unwrap();
        let (src, store) = (src.display().to_string(), crate::items::skill_store(&ctx));
        // the window refused it at the tick, with the skill's files already in the store
        assert!(refused(skill_install(&ctx, &src, None, &["codex".into(), "nope".into()])).contains("unknown harness 'nope'"));
        assert!(!store.join("notes").exists(), "nothing was copied");
        // no tools (the command line): installed and listed, ticked nowhere
        let (sk, sync) = skill_install(&ctx, &src, None, &[]).unwrap();
        assert!(sync.is_ok() && sk.name == "notes" && store.join("notes").join("SKILL.md").is_file() && !main.join("notes").exists());
        // with tools (the window's Install into): every account of the tool has it now
        skill_install(&ctx, &src, Some("notes-2"), &["codex".into()]).unwrap().1.unwrap();
        assert!(crate::shared::is_link(&main.join("notes-2")) && crate::shared::is_link(&work.join("notes-2")));
        let reg = ctx.registry().unwrap();
        assert_eq!(reg.skills.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["notes", "notes-2"]);
        assert_eq!(reg.targets.iter().map(|t| (t.item.as_str(), t.harness.as_str())).collect::<Vec<_>>(), [("notes-2", "codex")]);
    }

    #[test]
    fn a_session_resumes_in_the_folder_given_or_its_own_and_a_folder_that_is_not_there_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        two_codex_accounts(&ctx);
        let (own, other, gone) = (t.path().join("own"), t.path().join("other"), t.path().join("gone"));
        for d in [&own, &other] { std::fs::create_dir_all(d).unwrap(); }
        let row = |id: &str, cwd: &std::path::Path| {
            let m = SessionMeta { harness: "codex".into(), profile: "codex-main".into(), id: id.into(), cwd: cwd.display().to_string(), last_active_at: 5, ..Default::default() };
            ctx.db.put_session(&format!("codex|codex-main|{id}.jsonl"), &m, 5, 10).unwrap();
        };
        // an index already walked: the first walk would drop rows that have no file
        ctx.db.kv_set("index:refreshed_at", "1").unwrap();
        row("c1", &own);
        row("c2", &gone);
        let reg = ctx.registry().unwrap();
        let at = |id: &str, cwd: Option<&PathBuf>| resume_cwd(&ctx, &reg, "codex-main", id, cwd.cloned());
        // the window left such a folder out; the command line handed it to the terminal as it was
        assert!(refused(at("c1", Some(&gone))).ends_with("is not a folder on this computer"));
        assert_eq!(at("c1", Some(&other)).unwrap(), Some(other.clone()));
        // none given: the session's own (the command line's rule, which the window left to its page)
        assert_eq!(at("c1", None).unwrap(), Some(own.clone()));
        assert_eq!(at("c2", None).unwrap(), None, "its folder is gone: wherever a terminal opens");
        assert_eq!(at("c9", None).unwrap(), None, "a session the index does not have");
    }

    #[test]
    fn a_session_only_another_computer_has_is_neither_read_nor_resumed_as_if_it_ran_here() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        two_codex_accounts(&ctx);
        ctx.db.kv_set("index:refreshed_at", "1").unwrap();
        let m = SessionMeta { harness: "codex".into(), profile: "codex-main".into(), id: "far".into(), title: "Far".into(), source_path: "C:\\laptop\\far.jsonl".into(), last_active_at: 5, ..Default::default() };
        ctx.db.put_session("codex|codex-main|far.jsonl", &m, 5, 10).unwrap();
        ctx.db.with(|c| { c.execute("update sessions set device = 'laptop-id' where id = 'far'", [])?; Ok(()) }).unwrap();
        let said = "this session ran on laptop-id, not on this computer";
        assert!(refused(transcript(&ctx, "codex-main", "far")).starts_with(said));
        assert!(refused(resume(&ctx, "codex-main", "far", None)).starts_with(said));
        // its family names the computer, so a link to it can too
        assert_eq!(session_family(&ctx, "codex/codex-main/far").unwrap()["members"][0]["device"], "laptop-id");
    }

    #[test]
    fn the_computers_settings_take_their_own_keys_only_and_values_of_the_right_type() {
        use serde_json::json;
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        // the command line has no flag for a hub's address; the window passed any key on
        assert!(refused(computers_set(&ctx, &json!({"sync_presence": false, "hub_url": "https://hub.example"}))).contains("hub_url is not one of the Computers settings"));
        // its flags are typed; the window's values were passed over when they were not, and the change reported as saved
        for a in [json!({"sync_presence": "off"}), json!({"listen_port": "4100"}), json!({"listen_port": 4100.5}), json!({"device_name": 7, "sync_transcripts": false})] {
            assert!(refused(computers_set(&ctx, &a)).contains("that value does not fit"), "{a}");
        }
        let s = self::ctx(&t).settings;
        assert_eq!((s.hub_url.as_str(), s.sync_presence, s.sync_transcripts, s.listen_port), ("", true, true, 0), "a refused change saves nothing");
        let fresh = computers_set(&ctx, &json!({"device_name": " desk ", "sync_presence": false, "listen_port": 4100, "sync_folder": null})).unwrap();
        assert_eq!((fresh.settings.device_name.as_str(), fresh.settings.sync_presence, fresh.settings.listen_port), ("desk", false, 4100));
    }

    #[test]
    fn a_change_of_the_computers_settings_ends_with_a_round_whenever_anything_syncs() {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        assert!(computers_round(&ctx).unwrap()["last_run"].is_null(), "nothing syncs: the status alone");
        // the command line ran a round for the folder only
        let fresh = computers_set(&ctx, &serde_json::json!({"direct_connection": true})).unwrap();
        let st = computers_round(&fresh).unwrap();
        let _ = crate::secrets::delete(&crate::sync::peer::identity::target(&fresh.settings.device_id));
        assert!(st["last_run"].is_i64() && st["error"].is_null(), "{st}");
    }
}

#[cfg(test)]
mod text_search_tests {
    #[test]
    fn a_file_holds_the_text_in_any_case_as_json_writes_it_and_across_blocks() {
        let t = tempfile::tempdir().unwrap();
        let w = |n: &str, b: &[u8]| { let p = t.path().join(n); std::fs::write(&p, b).unwrap(); p };
        let case = w("case.jsonl", br#"{"message":"My name is Samy KABU"}"#);
        let quoted = w("quoted.jsonl", br#"{"message":"say \"hi there\" now"}"#);
        let mut big = vec![b'x'; (4 << 20) - 3];
        big.extend_from_slice(b"secret-word");
        let across = w("across.jsonl", &big);
        let none = w("none.jsonl", b"nothing here");
        let packed = w("packed.jsonl.zst", &zstd::encode_all(&br#"{"text":"Bumped."}"#[..], 3).unwrap());
        assert_eq!(super::files_holding(&[packed.clone(), none.clone()], "bumped"), [packed].into(), "a compressed rollout");
        let found = |needle: &str| super::files_holding(&[case.clone(), quoted.clone(), across.clone(), none.clone()], needle);
        assert_eq!(found("samy kabu"), [case.clone()].into(), "any case");
        assert_eq!(found("\"hi there\""), [quoted.clone()].into(), "quotes as JSON escapes them");
        assert_eq!(found("secret-word"), [across.clone()].into(), "a match across two blocks");
        assert!(found("absent").is_empty());
    }
}
