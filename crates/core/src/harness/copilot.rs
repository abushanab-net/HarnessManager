//! GitHub Copilot CLI (`copilot`). Each profile is its own `COPILOT_HOME` (default `~/.copilot`), which holds
//! `config.json` (JSON with `//` comment lines: the signed-in accounts), `mcp-config.json` (`mcpServers`, Claude's
//! entry shape plus `tools`, with `local` as another name for `stdio`), `skills/`, `copilot-instructions.md` and
//! `session-state/<id>/`: `events.jsonl` (one `{type, id, parentId, timestamp, data, agentId?}` per line),
//! `workspace.yaml` (flat keys: `id`, `cwd`, `name`, `user_named`, `created_at`, `updated_at`, ...) and, while a
//! process has the session open, `inuse.<pid>.lock`. The sign-in token is in the system credential store.
//!
//! Limits: the premium-request quota of each GitHub login, from the CLI's own cache (`copilot-user-cache.json` in
//! `COPILOT_CACHE_HOME`), which every `COPILOT_HOME` shares; as fresh as the last Copilot run, no request is made.
//! API-key and routed accounts use Copilot's own custom provider (`COPILOT_PROVIDER_*`), which needs no GitHub sign-in.
//! shortcut: a sub-agent's events stay inside its parent's log (top-level `agentId`) and are left out of the transcript; show them as a family when someone needs it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde_json::Value;

use super::parse::*;
use super::{base_env, Harness, ItemPaths};
use crate::launch::{resolve_program, LaunchSpec};
use crate::model::*;
use crate::registry::{Kind, Profile};
use crate::util::{file_sig, truncate};
use crate::Ctx;

pub struct Copilot;

/// The tokens Copilot prefers over its stored sign-in, in its own order.
const TOKEN_VARS: [&str; 3] = ["COPILOT_GITHUB_TOKEN", "GH_TOKEN", "GITHUB_TOKEN"];
/// Copilot's custom provider; set for API-key and routed accounts, cleared for the others.
const PROVIDER_VARS: [&str; 6] = ["COPILOT_PROVIDER_TYPE", "COPILOT_PROVIDER_BASE_URL", "COPILOT_PROVIDER_API_KEY", "COPILOT_PROVIDER_BEARER_TOKEN", "COPILOT_PROVIDER_WIRE_API", "COPILOT_MODEL"];

/// A file of Copilot's read past its `//` comment lines; None when it is missing or does not parse.
fn jsonc(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    let body: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    serde_json::from_str(&body).ok()
}

fn config(home: &Path) -> Option<Value> { jsonc(&home.join("config.json")) }

/// Where the CLI keeps its cache, which holds each login's quota: `COPILOT_CACHE_HOME`, else the system's cache folder.
fn cache_dir(ctx: &Ctx) -> PathBuf {
    if let Some(d) = std::env::var_os("COPILOT_CACHE_HOME").filter(|d| !d.is_empty()) { return PathBuf::from(d); }
    if cfg!(windows) { return std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| ctx.home.join("AppData").join("Local")).join("copilot"); }
    if cfg!(target_os = "macos") { return ctx.home.join("Library").join("Caches").join("copilot"); }
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| ctx.home.join(".cache")).join("copilot")
}

/// The premium-request quota of `login` from the cache's newest entry for it: one monthly window.
pub fn premium_quota(cache: &Value, login: &str) -> Option<Quota> {
    let entry = cache["copilotUserCache"].as_object()?.values()
        .filter(|e| e["response"]["login"].as_str().is_some_and(|l| l.eq_ignore_ascii_case(login)))
        .max_by_key(|e| e["retrievedAt"].as_str().map(ts_ms).unwrap_or(0))?;
    let r = &entry["response"];
    let q = &r["quota_snapshots"]["premium_interactions"];
    let at = entry["retrievedAt"].as_str().map(ts_ms).filter(|t| *t > 0);
    let left = q["percent_remaining"].as_f64()?;
    // the reset is a date (`quota_reset_date`, midnight UTC) or a time; `quota_reset_at` is written as 0
    let reset = r["quota_reset_date"].as_str().and_then(|d| {
        let t = ts_ms(d);
        if t > 0 { Some(t) } else { chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0).map(|t| t.and_utc().timestamp_millis()) }
    });
    let tiers = if q["unlimited"] == true { vec![] } else { vec![QuotaTier { id: "month".into(), label: "Premium requests".into(), used: (100.0 - left).clamp(0.0, 100.0), resets_at: reset }] };
    Some(Quota { tiers, fetched_at: at, source: "copilot-cache".into(), ..Default::default() })
}

/// The session's name in its `workspace.yaml` (flat `key: value` lines), when it has one.
// shortcut: reads only the one-line `name:` value (plain or quoted); a YAML block scalar there is taken as no name.
fn workspace_name(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("workspace.yaml")).ok()?;
    let v = text.lines().find_map(|l| l.strip_prefix("name:"))?.trim();
    let v = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')).or_else(|| v.strip_prefix('\'').and_then(|x| x.strip_suffix('\''))).unwrap_or(v);
    Some(v.replace("\\\"", "\"")).filter(|s| !s.is_empty() && !matches!(s.as_str(), "|" | ">" | "null" | "~"))
}

impl Copilot {
    fn session_files(&self, ctx: &Ctx, p: &Profile) -> Vec<(PathBuf, i64, u64)> {
        let mut out = vec![];
        crate::util::walk_files_sig(&self.home(ctx, p).join("session-state"), &is_log, &mut out);
        out
    }

    fn scan(&self, ctx: &Ctx, p: &Profile, files: Vec<(PathBuf, i64, u64)>, cached: HashMap<String, (i64, i64, SessionMeta)>, since: i64) -> Result<Vec<SessionMeta>> {
        let mut out = vec![];
        let mut todo = vec![];
        for (f, mtime, len) in files {
            if mtime < since { continue; }
            let key = format!("copilot|{}|{}", p.name, f.display());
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
            ctx.db.put_session(&format!("copilot|{}|{}", p.name, meta.source_path), &meta, mtime, len as i64)?;
            out.push(meta);
            Ok(())
        })?;
        Ok(out)
    }
}

fn is_log(path: &Path) -> bool { path.file_name().is_some_and(|n| n == "events.jsonl") }

impl Harness for Copilot {
    fn id(&self) -> &'static str { "copilot" }
    fn label(&self) -> &'static str { "GitHub Copilot" }
    fn messaging(&self) -> Option<&'static dyn crate::mail::Messaging> { Some(&crate::mail::copilot::Copilot) }
    fn caps(&self) -> Caps {
        Caps { parallel_accounts: true, api_key: true, quota: true, usage: true, sessions: true, mcp: true, skills: true, prompts: true, routable: true }
    }
    fn binary(&self) -> &'static str { "copilot" }
    fn default_home(&self, ctx: &Ctx) -> PathBuf { ctx.home.join(".copilot") }
    fn dir_prefix(&self) -> &'static str { "copilot" }

    fn launch(&self, ctx: &Ctx, p: &Profile, args: &[String]) -> Result<LaunchSpec> {
        let mut spec = LaunchSpec { program: resolve_program(self.id(), self.binary())?, args: args.to_vec(), ..Default::default() };
        // Harness Manager's plugin for this run: its hooks and MCP server (none for Copilot's own commands)
        spec.args.splice(0..0, crate::mail::Messaging::attach(&crate::mail::copilot::Copilot, ctx, p, args)?);
        spec.env_unset = vec!["COPILOT_HOME".into()];
        spec.env_unset.extend(PROVIDER_VARS.iter().map(|v| v.to_string()));
        base_env(ctx, &mut spec);
        // a resumed session stays in the folder Harness Manager starts it in, not the one its log recorded (which may
        // be another computer's)
        if args.iter().any(|a| a == "--resume" || a.starts_with("--resume=") || a == "-r") { spec.env_set.push(("COPILOT_DISABLE_RESUME_AUTO_CD".into(), "1".into())); }
        if !p.main {
            spec.env_set.push(("COPILOT_HOME".into(), self.home(ctx, p).display().to_string()));
            // a token in the environment wins over the sign-in, so every account would run as that one
            spec.env_unset.extend(TOKEN_VARS.iter().map(|v| v.to_string()));
        }
        // Copilot's custom provider: an Anthropic Messages endpoint (Anthropic's own, or the local router), or with a
        // base URL ending in /v1 an OpenAI-compatible one; it runs with no GitHub sign-in
        let (kind, url, key, model) = match p.kind {
            Kind::Subscription => return Ok(spec),
            Kind::ApiKey => {
                let key = crate::secrets::get_key(&crate::secrets::key_target(&p.name)).ok_or_else(|| anyhow::anyhow!("no API key saved for '{}'. Run `hrm key set {}`.", p.name, p.name))?;
                let url = p.base_url.clone().unwrap_or_else(|| "https://api.anthropic.com".into());
                let kind = if url.trim_end_matches('/').ends_with("/v1") { "openai" } else { "anthropic" };
                (kind, url, key, p.model.clone())
            }
            Kind::Routed => {
                let (url, token) = crate::service::router_endpoint(ctx, p)?;
                ("anthropic", url, token, crate::service::launch_model(ctx, p).0)
            }
        };
        let Some(model) = model else { bail!("'{}' needs a model for GitHub Copilot: hrm add {} --model <id>", p.name, p.name) };
        spec.env_set.push(("COPILOT_PROVIDER_TYPE".into(), kind.into()));
        spec.env_set.push(("COPILOT_PROVIDER_BASE_URL".into(), url));
        // the router takes either header; a bearer token is sent as both for an Anthropic endpoint
        spec.env_set.push((if p.kind == Kind::Routed { "COPILOT_PROVIDER_BEARER_TOKEN" } else { "COPILOT_PROVIDER_API_KEY" }.into(), key));
        spec.env_set.push(("COPILOT_MODEL".into(), model));
        Ok(spec)
    }

    fn login(&self, ctx: &Ctx, p: &Profile) -> Result<LaunchSpec> {
        if p.kind != Kind::Subscription { bail!("'{}' uses an API key; save it with `hrm key set {}`", p.name, p.name); }
        let mut spec = self.launch(ctx, p, &[])?;
        spec.args = vec!["login".into()];
        Ok(spec)
    }

    fn identity(&self, ctx: &Ctx, p: &Profile) -> Identity {
        if p.kind != Kind::Subscription {
            let has = p.kind == Kind::Routed || crate::secrets::get_key(&crate::secrets::key_target(&p.name)).is_some();
            return Identity { logged_in: has, plan: Some(if p.kind == Kind::Routed { "Routed".into() } else { "API key".into() }), ..Default::default() };
        }
        let c = config(&self.home(ctx, p)).unwrap_or(Value::Null);
        let user = &c["lastLoggedInUser"];
        let Some(login) = user["login"].as_str().filter(|s| !s.is_empty()) else { return Identity::default() };
        // the host shows only for GitHub Enterprise, where it tells accounts apart
        let host = user["host"].as_str().filter(|h| !h.trim_end_matches('/').ends_with("://github.com")).map(String::from);
        // the plan, as the quota cache last saw this login
        let plan = jsonc(&cache_dir(ctx).join("copilot-user-cache.json")).and_then(|v| v["copilotUserCache"].as_object().and_then(|o| o.values()
            .find(|e| e["response"]["login"].as_str().is_some_and(|l| l.eq_ignore_ascii_case(login)))
            .and_then(|e| e["response"]["copilot_plan"].as_str().map(|s| format!("Copilot {s}")))));
        Identity { logged_in: true, name: Some(login.into()), org: host, plan: Some(plan.unwrap_or_else(|| "Copilot".into())), ..Default::default() }
    }

    fn quota(&self, ctx: &Ctx, p: &Profile) -> Option<Quota> {
        if p.kind != Kind::Subscription { return None; }
        let login = self.identity(ctx, p).name?;
        premium_quota(&jsonc(&cache_dir(ctx).join("copilot-user-cache.json"))?, &login)
    }

    fn import_usage(&self, ctx: &Ctx, p: &Profile) -> Result<usize> {
        let mut stored = 0;
        let prices = crate::pricing::load(ctx);
        let files: Vec<PathBuf> = self.session_files(ctx, p).into_iter().map(|t| t.0).collect();
        type Parsed = Option<(Vec<UsageRow>, String, i64, u64)>;
        each_file_parallel(&files, |f| -> Result<Parsed> {
            let Some((mtime, len)) = file_sig(f) else { return Ok(None) };
            let key = f.display().to_string();
            if let Some((_, m, l, _)) = ctx.db.cursor(&key)? {
                if m == mtime && l == len as i64 { return Ok(None); }
            }
            Ok(Some((usage_rows(&read_text(f)?, &p.name), key, mtime, len)))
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

    fn session_dirs(&self, ctx: &Ctx, p: &Profile) -> Vec<PathBuf> { vec![self.home(ctx, p).join("session-state")].into_iter().filter(|d| d.is_dir()).collect() }

    fn sessions(&self, ctx: &Ctx, p: &Profile, since: i64) -> Result<Vec<SessionMeta>> {
        self.scan(ctx, p, self.session_files(ctx, p), ctx.db.sessions_cached_for(&format!("copilot|{}|", p.name))?, since)
    }

    fn sessions_in(&self, ctx: &Ctx, p: &Profile, files: &[PathBuf]) -> Option<Result<Vec<SessionMeta>>> {
        // a renamed session changes its workspace.yaml: its log is what is read again
        let files: Vec<PathBuf> = files.iter().map(|f| if f.file_name().is_some_and(|n| n == "workspace.yaml") { f.with_file_name("events.jsonl") } else { f.clone() }).collect();
        changed(ctx, "copilot", &p.name, &files, is_log).transpose().map(|r| r.and_then(|(files, cached)| self.scan(ctx, p, files, cached, 0)))
    }

    /// The log and the session's name: `workspace.yaml` holds the title, which the log does not.
    fn watches(&self, path: &Path) -> bool { is_log(path) || path.file_name().is_some_and(|n| n == "workspace.yaml") }

    fn transcript(&self, _ctx: &Ctx, p: &Profile, s: &SessionMeta) -> Result<Transcript> {
        let path = PathBuf::from(&s.source_path);
        Ok(parse_session(&read_text(&path)?, &p.name, &path, true))
    }

    fn resume_args(&self, id: &str) -> Vec<String> { vec![format!("--resume={id}")] }

    /// The log under `session-state/<id>/` of this account, with a `workspace.yaml` naming this folder when there is
    /// none: a session is its folder (`session-store.db` is only Copilot's search index). The original stays as it is.
    fn materialize(&self, ctx: &Ctx, p: &Profile, local_root: &Path, t: &crate::transcripts::FetchedTranscript) -> Result<crate::transcripts::Materialized> {
        if t.id.is_empty() || !t.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { bail!("the session id is not one Copilot writes"); }
        let dir = self.home(ctx, p).join("session-state").join(&t.id);
        crate::transcripts::place(&t.path, &dir.join("events.jsonl"), t.replace)?;
        let ws = dir.join("workspace.yaml");
        // JSON strings are YAML strings: the folder goes in whole, backslashes and all
        if !ws.exists() { crate::util::write_atomic(&ws, format!("id: {}\ncwd: {}\n", t.id, serde_json::to_string(&local_root.display().to_string())?).as_bytes())?; }
        Ok(crate::transcripts::Materialized { launch_args: self.resume_args(&t.id), cwd: local_root.to_path_buf(), note: "GitHub Copilot resumes the copied session in this folder; the original stays as it is.".into() })
    }
    fn resumes_elsewhere(&self) -> bool { true }

    /// A session a process has open: its folder holds `inuse.<pid>.lock` for a pid that runs.
    fn running(&self, ctx: &Ctx, p: &Profile) -> Vec<RunningConsole> {
        let Ok(rd) = std::fs::read_dir(self.home(ctx, p).join("session-state")) else { return vec![] };
        let mut out = vec![];
        for dir in rd.flatten().map(|e| e.path()).filter(|d| d.is_dir()) {
            let Ok(files) = std::fs::read_dir(&dir) else { continue };
            for f in files.flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                let Some(pid) = name.strip_prefix("inuse.").and_then(|n| n.strip_suffix(".lock")).and_then(|n| n.parse::<u32>().ok()) else { continue };
                if !crate::procs::alive(pid) { continue; }
                let started = f.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                out.push(RunningConsole { pid, started_at: started, cwd: None, session_id: dir.file_name().map(|n| n.to_string_lossy().into_owned()) });
            }
        }
        out
    }

    fn item_paths(&self, ctx: &Ctx, p: &Profile) -> ItemPaths {
        let home = self.home(ctx, p);
        ItemPaths { mcp: Some((home.join("mcp-config.json"), "copilot-json")), skills: Some(home.join("skills")), prompt: Some(home.join("copilot-instructions.md")) }
    }
}

/// Every model call in a session log (`session.usage_record`) as usage rows. Copilot's input count includes the
/// cached tokens, which are rows of their own here.
pub fn usage_rows(text: &str, profile: &str) -> Vec<UsageRow> {
    let mut rows = vec![];
    let (mut sid, mut cwd) = (String::new(), String::new());
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        match v["type"].as_str().unwrap_or("") {
            "session.start" => { sid = v["data"]["sessionId"].as_str().unwrap_or("").into(); cwd = v["data"]["context"]["cwd"].as_str().unwrap_or("").into(); }
            "session.usage_record" => {
                let u = &v["data"]["usage"];
                let Some(id) = u["apiCallId"].as_str().or(v["id"].as_str()) else { continue };
                let n = |k: &str| u[k].as_i64().unwrap_or(0);
                let (cr, cw) = (n("cacheReadTokens"), n("cacheWriteTokens"));
                let took = u["duration"].as_i64();
                rows.push(UsageRow {
                    request_id: format!("copilot:{sid}:{id}"),
                    profile: profile.into(),
                    harness: "copilot".into(),
                    ts: v["timestamp"].as_str().map(ts_ms).unwrap_or(0),
                    model: u["model"].as_str().filter(|s| !s.is_empty()).unwrap_or("copilot").into(),
                    project: cwd.clone(),
                    session_id: sid.clone(),
                    input: (n("inputTokens") - cr - cw).max(0),
                    output: n("outputTokens"),
                    cache_read: cr,
                    cache_write: cw,
                    ttft_ms: u["timeToFirstTokenMs"].as_i64(),
                    gen_ms: took.zip(u["timeToFirstTokenMs"].as_i64()).map(|(d, t)| (d - t).max(0)),
                });
            }
            _ => {}
        }
    }
    rows
}

/// Parse a Copilot session log; the title comes from the session's `workspace.yaml`. `full` also builds the turns.
pub fn parse_session(text: &str, profile: &str, path: &Path, full: bool) -> Transcript {
    let mut meta = SessionMeta { harness: "copilot".into(), profile: profile.into(), source_path: path.display().to_string(), ..Default::default() };
    let mut turns: Vec<Turn> = vec![];
    let mut calls: HashMap<String, (usize, usize, i64)> = HashMap::new();
    let mut first_prompt = String::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let ts = v["timestamp"].as_str().map(ts_ms).unwrap_or(0);
        if ts > 0 {
            if meta.started_at == 0 { meta.started_at = ts; }
            meta.last_active_at = meta.last_active_at.max(ts);
        }
        let d = &v["data"];
        // a sub-agent's events sit in its parent's log; its work is the parent's tool call
        let sub = v.get("agentId").is_some_and(|a| !a.is_null());
        match v["type"].as_str().unwrap_or("") {
            "session.start" => {
                meta.id = d["sessionId"].as_str().unwrap_or("").into();
                meta.cwd = d["context"]["cwd"].as_str().unwrap_or("").into();
                if let Some(m) = d["selectedModel"].as_str() { meta.model = m.into(); }
            }
            "session.model_change" => if let Some(m) = d["newModel"].as_str().or(d["model"].as_str()) { meta.model = m.into() },
            "user.message" if !sub => {
                meta.messages += 1;
                let prompt = d["content"].as_str().unwrap_or("").trim().to_string();
                if prompt.is_empty() { continue; }
                meta.prompts += 1;
                if first_prompt.is_empty() { first_prompt = prompt.clone(); }
                if full { turns.push(Turn { prompt, prompt_at: ts, ..Default::default() }); }
            }
            "assistant.message" if !sub => {
                meta.messages += 1;
                if let Some(m) = d["model"].as_str() { meta.model = m.into(); }
                if !full { continue; }
                if turns.is_empty() { turns.push(Turn { prompt_at: ts, ..Default::default() }); }
                let turn = turns.last_mut().expect("a turn was just added");
                turn.answer_at = ts;
                if turn.model.is_empty() { turn.model = meta.model.clone(); }
                if d["reasoningText"].as_str().is_some_and(|r| !r.is_empty()) { turn.steps.push(Step { kind: "thinking".into(), ..Default::default() }); }
                let t = d["content"].as_str().unwrap_or("").trim();
                if !t.is_empty() { turn.say(t.into()); }
            }
            "session.usage_record" => {
                let u = &d["usage"];
                meta.tokens += u["inputTokens"].as_i64().unwrap_or(0) + u["outputTokens"].as_i64().unwrap_or(0);
            }
            "tool.execution_start" if !sub => {
                meta.tool_calls += 1;
                if !full { continue; }
                if turns.is_empty() { turns.push(Turn { prompt_at: ts, ..Default::default() }); }
                let tool = d["toolName"].as_str().unwrap_or("tool").to_string();
                let args = d["arguments"].as_str().and_then(|a| serde_json::from_str::<Value>(a).ok()).unwrap_or_else(|| d["arguments"].clone());
                let ti = turns.len() - 1;
                turns[ti].steps.push(Step { kind: "tool".into(), tool: tool.clone(), input: summarize_input(&tool, &args), id: d["toolCallId"].as_str().unwrap_or("").into(), ..Default::default() });
                if let Some(id) = d["toolCallId"].as_str() { calls.insert(id.into(), (ti, turns[ti].steps.len() - 1, ts)); }
            }
            "tool.execution_complete" if !sub => {
                let failed = d["success"] == false;
                if failed { meta.failed += 1; }
                if !full { continue; }
                let Some(&(ti, si, started)) = d["toolCallId"].as_str().and_then(|id| calls.get(id)) else { continue };
                let out = d["result"]["content"].as_str().map(String::from).unwrap_or_else(|| content_text(&d["result"]["content"]));
                let step = &mut turns[ti].steps[si];
                step.status = if failed { "error".into() } else { "ok".into() };
                if failed { step.error = truncate(&out.replace('\n', " "), 200); }
                step.result = summarize_output(&out);
                if ts > 0 && started > 0 { step.duration_ms = Some(ts - started); }
            }
            _ => {}
        }
    }
    if meta.id.is_empty() { meta.id = path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); }
    let named = path.parent().and_then(workspace_name).unwrap_or_default();
    meta.title = [named, truncate(&first_prompt, 80)].into_iter().find(|t| !t.is_empty()).unwrap_or_else(|| "GitHub Copilot session".into());
    Transcript { meta, turns }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn profile(name: &str, kind: Kind, main: bool) -> Profile {
        Profile { name: name.into(), label: None, harness: "copilot".into(), kind, email: None, main, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }
    }

    #[test]
    fn an_account_runs_in_its_own_home_signed_in_as_the_account_its_config_names() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap();
        let p = profile("work", Kind::Subscription, false);
        let home = Copilot.home(&ctx, &p);
        assert_eq!(home, ctx.home.join(".copilot-work"));
        std::fs::create_dir_all(&home).unwrap();
        assert!(!Copilot.identity(&ctx, &p).logged_in, "no config yet");
        std::fs::write(home.join("config.json"), "// User settings belong in settings.json.\n// This file is managed automatically.\n{\n  \"lastLoggedInUser\": { \"host\": \"https://github.com\", \"login\": \"octo\" }\n}\n").unwrap();
        let id = Copilot.identity(&ctx, &p);
        assert!(id.logged_in);
        assert_eq!(id.name.as_deref(), Some("octo"));
        assert_eq!(id.org, None, "github.com is not shown");

        std::env::set_var("HRM_BIN_COPILOT", "copilot-test-bin");
        let spec = Copilot.launch(&ctx, &p, &["-p".into(), "hi".into()]).unwrap();
        assert!(spec.env_set.iter().any(|(k, v)| k == "COPILOT_HOME" && v == &home.display().to_string()));
        assert!(TOKEN_VARS.iter().all(|t| spec.env_unset.iter().any(|k| k == t)), "a token in the environment would sign every account in as one");
        assert!(!spec.env_set.iter().any(|(k, _)| k.starts_with("COPILOT_PROVIDER")));
        assert_eq!(Copilot.login(&ctx, &p).unwrap().args, vec!["login".to_string()]);
        let main = Profile { main: true, ..p.clone() };
        let spec = Copilot.launch(&ctx, &main, &[]).unwrap();
        assert!(!spec.env_set.iter().any(|(k, _)| k == "COPILOT_HOME") && !spec.env_unset.iter().any(|k| k == "GH_TOKEN"), "the main account runs as the tool does");
    }

    #[test]
    fn an_api_key_account_runs_on_copilots_own_provider_with_its_model() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap();
        std::env::set_var("HRM_BIN_COPILOT", "copilot-test-bin");
        let p = Profile { model: Some("claude-sonnet-5-5".into()), ..profile("cp-key", Kind::ApiKey, false) };
        // no key saved: said at once
        assert!(Copilot.launch(&ctx, &p, &[]).err().unwrap().to_string().contains("hrm key set"));
        assert!(Copilot.login(&ctx, &p).is_err());
        assert!(!Copilot.identity(&ctx, &p).logged_in);
    }

    #[test]
    fn the_premium_quota_is_the_newest_cache_entry_of_the_login() {
        let cache = json!({"copilotUserCache": {
            "v1:a": {"retrievedAt": "2026-12-01T10:00:00.000Z", "response": {"login": "octo", "quota_reset_date": "2027-01-01", "quota_snapshots": {"premium_interactions": {"percent_remaining": 90, "unlimited": false}}}},
            "v1:b": {"retrievedAt": "2026-12-20T10:00:00.000Z", "response": {"login": "Octo", "copilot_plan": "individual", "quota_reset_date": "2027-01-01", "quota_snapshots": {"premium_interactions": {"percent_remaining": 25, "unlimited": false}}}},
            "v1:c": {"retrievedAt": "2026-12-21T10:00:00.000Z", "response": {"login": "other", "quota_snapshots": {"premium_interactions": {"percent_remaining": 1}}}}}});
        let q = premium_quota(&cache, "octo").unwrap();
        assert_eq!(q.tiers.len(), 1);
        assert_eq!((q.tiers[0].id.as_str(), q.tiers[0].used), ("month", 75.0));
        assert_eq!(q.tiers[0].resets_at, Some(chrono::NaiveDate::from_ymd_opt(2027, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis()));
        assert_eq!(q.fetched_at, Some(ts_ms("2026-12-20T10:00:00.000Z")));
        assert!(premium_quota(&cache, "nobody").is_none());
    }

    const LOG: &str = concat!(
        r#"{"type":"session.start","id":"e1","parentId":null,"timestamp":"2026-12-20T10:00:00.000Z","data":{"sessionId":"s-9","startTime":"2026-12-20T10:00:00.000Z","selectedModel":"claude-sonnet-5","context":{"cwd":"D:\\work\\api"}}}"#, "\n",
        r#"{"type":"user.message","id":"e2","parentId":"e1","timestamp":"2026-12-20T10:00:01.000Z","data":{"content":"fix the test","transformedContent":"<ctx>fix the test","messageId":"m1"}}"#, "\n",
        r#"{"type":"assistant.message","id":"e3","parentId":"e2","timestamp":"2026-12-20T10:00:02.000Z","data":{"content":"","model":"claude-sonnet-5","messageId":"m2","toolRequests":[{"toolCallId":"t1","name":"bash"}]}}"#, "\n",
        r#"{"type":"tool.execution_start","id":"e4","parentId":"e3","timestamp":"2026-12-20T10:00:02.500Z","data":{"toolCallId":"t1","toolName":"bash","arguments":{"command":"cargo test"}}}"#, "\n",
        r#"{"type":"tool.execution_complete","id":"e5","parentId":"e4","timestamp":"2026-12-20T10:00:04.500Z","data":{"toolCallId":"t1","success":false,"result":{"content":"1 failed"}}}"#, "\n",
        r#"{"type":"session.usage_record","id":"e6","parentId":"e5","timestamp":"2026-12-20T10:00:05.000Z","data":{"usage":{"apiCallId":"call-1","model":"claude-sonnet-5","inputTokens":5000,"outputTokens":200,"cacheReadTokens":4000,"cacheWriteTokens":0,"duration":1500,"timeToFirstTokenMs":500}}}"#, "\n",
        r#"{"type":"user.message","id":"e7","agentId":"sub-1","parentId":"e6","timestamp":"2026-12-20T10:00:06.000Z","data":{"content":"a sub-agent's task"}}"#, "\n",
        r#"{"type":"assistant.message","id":"e8","parentId":"e7","timestamp":"2026-12-20T10:00:07.000Z","data":{"content":"The test passes now.","model":"claude-sonnet-5"}}"#, "\n",
    );

    #[test]
    fn a_session_log_reads_as_a_session_with_its_turn_tool_and_usage() {
        let dir = tempfile::tempdir().unwrap();
        let s = dir.path().join("s-9");
        std::fs::create_dir_all(&s).unwrap();
        std::fs::write(s.join("workspace.yaml"), "id: s-9\ncwd: D:\\work\\api\nname: \"Fix the failing test\"\nuser_named: true\n").unwrap();
        let t = parse_session(LOG, "cp", &s.join("events.jsonl"), true);
        assert_eq!((t.meta.id.as_str(), t.meta.cwd.as_str(), t.meta.title.as_str()), ("s-9", "D:\\work\\api", "Fix the failing test"));
        assert_eq!((t.meta.prompts, t.meta.tool_calls, t.meta.failed, t.meta.tokens), (1, 1, 1, 5200), "the sub-agent's prompt is not the session's");
        assert_eq!(t.turns.len(), 1);
        assert_eq!(t.turns[0].prompt, "fix the test", "what was typed, not the text with injected context");
        assert_eq!(t.turns[0].answer, vec!["The test passes now.".to_string()]);
        let step = &t.turns[0].steps[0];
        assert_eq!((step.tool.as_str(), step.status.as_str(), step.duration_ms), ("bash", "error", Some(2000)));
        let rows = usage_rows(LOG, "cp");
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!((r.request_id.as_str(), r.input, r.output, r.cache_read, r.ttft_ms, r.gen_ms), ("copilot:s-9:call-1", 1000, 200, 4000, Some(500), Some(1000)));
        // with no name, the first prompt
        std::fs::write(s.join("workspace.yaml"), "id: s-9\nuser_named: false\n").unwrap();
        assert_eq!(parse_session(LOG, "cp", &s.join("events.jsonl"), false).meta.title, "fix the test");
    }
}
