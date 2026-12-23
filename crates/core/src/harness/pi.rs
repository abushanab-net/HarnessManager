//! Pi (`pi`, npm `@earendil-works/pi-coding-agent`) and the parser for its version-3 session log, which
//! Oh My Pi (`omp.rs`) shares: one `PiLike` per tool, differing in names, folders and the resume flag.
//! Each profile is its own `PI_CODING_AGENT_DIR` (both tools honour it).
//!
//! Session files: `<home>/sessions/<encoded cwd>/<timestamp>_<uuid>.jsonl`. The folder name is the cwd with
//! `/`, `\` and `:` replaced by `-` and wrapped in `--` (`D:\Projects\x` is `--D--Projects-x--`; Oh My Pi
//! writes `-<relative>` for folders under home). It is never decoded here: the header carries the cwd.
//! Line 1 is the header `{"type":"session","version":3,"id","timestamp","cwd","parentSession"?}`; Oh My Pi
//! puts a 256-byte `{"type":"title",...}` slot before it. Entries carry `id`, `parentId` and an ISO
//! `timestamp`; a `message` entry holds the user, assistant or toolResult message, an assistant one with
//! `provider`, `model`, `usage` (`input`, `output`, `cacheRead`, `cacheWrite`, `cost`) and its own ms
//! `timestamp`. `usage` (Pi) and `model_usage` (Oh My Pi) entries are model calls outside the transcript.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use super::parse::*;
use super::{base_env, Harness, ItemPaths};
use crate::launch::{resolve_program, LaunchSpec};
use crate::model::*;
use crate::registry::{Kind, Profile};
use crate::util::{file_sig, read_json, truncate, write_atomic};
use crate::Ctx;

pub struct PiLike {
    pub id: &'static str,
    pub label: &'static str,
    pub binary: &'static str,
    /// The tool's own home under the user's home: `.pi/agent`, `.omp/agent`.
    pub home_dir: &'static str,
    pub resume_flag: &'static str,
    pub caps: Caps,
}

pub static PI: PiLike = PiLike {
    id: "pi",
    label: "Pi",
    binary: "pi",
    home_dir: ".pi/agent",
    resume_flag: "--session",
    // /login offers OAuth subscriptions (Anthropic, OpenAI Codex, GitHub Copilot, ...) and API keys; mcp.json
    // and models.json (compatible endpoints) are documented; no limits are written anywhere
    caps: Caps { parallel_accounts: true, api_key: true, quota: false, usage: true, sessions: true, mcp: true, skills: true, prompts: true, routable: true },
};

impl PiLike {
    fn session_files(&self, ctx: &Ctx, p: &Profile) -> Vec<(PathBuf, i64, u64)> {
        let mut out = vec![];
        crate::util::walk_files_sig(&self.home(ctx, p).join("sessions"), &|f: &Path| f.extension().map(|e| e == "jsonl").unwrap_or(false), &mut out);
        out
    }

    /// The sessions of `files` (each with its time and size), from their cached records where a file is as it was.
    fn scan(&self, ctx: &Ctx, p: &Profile, files: Vec<(PathBuf, i64, u64)>, cached: HashMap<String, (i64, i64, SessionMeta)>, since: i64) -> Result<Vec<SessionMeta>> {
        let mut out = vec![];
        let mut todo = vec![];
        for (f, mtime, len) in files {
            if mtime < since { continue; }
            let key = format!("{}|{}|{}", self.id, p.name, f.display());
            match cached.get(&key) {
                Some((m, l, meta)) if *m == mtime && *l == len as i64 => out.push(meta.clone()),
                // a session still being written: its last record now, the file parsed again in the background
                Some((_, _, meta)) if !parse_now() => {
                    out.push(stale(meta, mtime));
                    let (id, name) = (self.id, p.name.clone());
                    refresh_session_later(ctx, key, f, mtime, len, move |f| crate::harness::parse::read_text(f).ok().map(|t| parse_session(&t, id, &name, f, false).meta));
                }
                _ => todo.push((f, mtime, len)),
            }
        }
        each_file_parallel_sig(&todo, |f, mtime, len| {
            let text = crate::harness::parse::read_text(f).ok()?;
            Some((mtime, len, parse_session(&text, self.id, &p.name, f, false).meta))
        }, |r| {
            let Some((mtime, len, meta)) = r.filter(|(_, _, m)| !m.id.is_empty()) else { return Ok(()) };
            ctx.db.put_session(&format!("{}|{}|{}", self.id, p.name, meta.source_path), &meta, mtime, len as i64)?;
            out.push(meta);
            Ok(())
        })?;
        Ok(out)
    }

    /// The file a custom provider goes in: Pi's `models.json`; Oh My Pi's `models.yml`, or its `models.yaml` when
    /// only that one exists (it reads the first it finds, as YAML, which takes JSON as it is).
    fn models_file(&self, home: &Path) -> PathBuf {
        if self.id != "omp" { return home.join("models.json"); }
        let (yml, yaml) = (home.join("models.yml"), home.join("models.yaml"));
        if !yml.exists() && yaml.exists() { yaml } else { yml }
    }

    /// The `hrm` provider in the profile's models file: an endpoint the tool talks to with the key it finds in
    /// `HRM_PI_KEY` at launch, so no key is written to disk. Pi names it `$HRM_PI_KEY`; Oh My Pi takes the bare name
    /// (and would send `$HRM_PI_KEY` itself as the key).
    fn write_provider(&self, home: &Path, base_url: &str, api: &str, model: &str) -> Result<()> {
        let path = self.models_file(home);
        // the user's own providers are in this file: one that cannot be read or is not what Pi writes is left as it is, as the MCP writer leaves a config
        let text = crate::util::read_or_empty(&path)?;
        let mut v: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(&text).with_context(|| format!("{} is not valid JSON; left unchanged", path.display()))? };
        if !v.is_object() || v.get("providers").is_some_and(|p| !p.is_object() && !p.is_null()) { bail!("{} is not a list of providers; left unchanged", path.display()); }
        // an Oh My Pi file in YAML proper fails to parse as JSON above and is left as it is
        let key = if self.id == "omp" { "HRM_PI_KEY" } else { "$HRM_PI_KEY" };
        v["providers"]["hrm"] = json!({"baseUrl": base_url, "api": api, "apiKey": key, "models": [{"id": model}]});
        write_atomic(&path, serde_json::to_string_pretty(&v)?.as_bytes())
    }
}

#[cfg(test)]
mod provider_tests {
    use super::*;

    #[test]
    fn a_models_file_that_does_not_parse_is_left_as_it_is() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("models.json");
        // caught mid-write, or with a mistake in it: the user's own provider is in there
        let broken = r#"{"providers": {"mine": {"baseUrl": "https://llm.example.com/v1"}"#;
        std::fs::write(&path, broken).unwrap();
        assert!(PI.write_provider(t.path(), "http://127.0.0.1:1", "anthropic-messages", "m").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
        std::fs::write(&path, format!("{broken}}}}}")).unwrap();
        PI.write_provider(t.path(), "http://127.0.0.1:1", "anthropic-messages", "m").unwrap();
        let v = read_json(&path).unwrap();
        assert!(v["providers"]["mine"].is_object() && v["providers"]["hrm"]["models"][0]["id"] == "m", "{v}");
    }

    #[test]
    fn oh_my_pi_gets_its_provider_in_models_yml_written_as_json_and_a_yaml_file_is_left_alone() {
        let t = tempfile::tempdir().unwrap();
        super::super::omp::OMP.write_provider(t.path(), "http://127.0.0.1:1", "anthropic-messages", "m").unwrap();
        let v = read_json(&t.path().join("models.yml")).unwrap();
        assert_eq!(v["providers"]["hrm"]["apiKey"], "HRM_PI_KEY", "Oh My Pi reads a bare variable name");
        // the user's own YAML: not JSON, so never rewritten; and models.yaml is the file when only it exists
        let u = tempfile::tempdir().unwrap();
        let yaml = "providers:\n  mine:\n    baseUrl: https://llm.example.com\n";
        std::fs::write(u.path().join("models.yaml"), yaml).unwrap();
        assert!(super::super::omp::OMP.write_provider(u.path(), "http://127.0.0.1:1", "anthropic-messages", "m").is_err());
        assert_eq!(std::fs::read_to_string(u.path().join("models.yaml")).unwrap(), yaml);
        assert!(!u.path().join("models.yml").exists(), "a models.yml would hide the user's models.yaml");
    }
}

impl Harness for PiLike {
    fn id(&self) -> &'static str { self.id }
    fn label(&self) -> &'static str { self.label }
    fn caps(&self) -> Caps { self.caps.clone() }
    fn messaging(&self) -> Option<&'static dyn crate::mail::Messaging> { Some(&crate::mail::pi::Pi) }
    fn binary(&self) -> &'static str { self.binary }
    fn default_home(&self, ctx: &Ctx) -> PathBuf { ctx.home.join(self.home_dir) }
    fn dir_prefix(&self) -> &'static str { self.id }

    fn launch(&self, ctx: &Ctx, p: &Profile, args: &[String]) -> Result<LaunchSpec> {
        let mut spec = LaunchSpec { program: resolve_program(self.id, self.binary)?, args: args.to_vec(), ..Default::default() };
        // Harness Manager's extension for this run: session states and messages (`mail::pi`), told which tool it is in
        spec.args.splice(0..0, crate::mail::Messaging::attach(&crate::mail::pi::Pi, ctx, p, args)?);
        spec.env_set.push(("HRM_PI_TOOL".into(), self.id.into()));
        // Oh My Pi honours PI_CODING_AGENT_DIR only for its default profile
        spec.env_unset = vec!["PI_CODING_AGENT_DIR".into(), "HRM_PI_KEY".into(), "OMP_PROFILE".into(), "PI_PROFILE".into()];
        base_env(ctx, &mut spec);
        let home = self.home(ctx, p);
        if !p.main { spec.env_set.push(("PI_CODING_AGENT_DIR".into(), home.display().to_string())); }
        if p.kind == Kind::Subscription { return Ok(spec); }
        // a custom provider needs its model listed: a profile without one has nothing to run
        let Some(model) = p.model.clone() else { bail!("'{}' needs a model: hrm add {} --model <id>", p.name, p.name) };
        let (url, key, api) = if p.kind == Kind::Routed {
            let (url, token) = crate::service::router_endpoint(ctx, p)?;
            (url, token, "anthropic-messages")
        } else {
            let key = crate::secrets::get_key(&crate::secrets::key_target(&p.name)).ok_or_else(|| anyhow::anyhow!("no API key saved for '{}'. Run `hrm key set {}`.", p.name, p.name))?;
            let Some(url) = p.base_url.clone() else { bail!("'{}' needs the endpoint's base URL (--base-url)", p.name) };
            (url, key, "openai-completions")
        };
        self.write_provider(&home, &url, api, &model)?;
        spec.env_set.push(("HRM_PI_KEY".into(), key));
        spec.args.splice(0..0, ["--model".to_string(), format!("hrm/{model}")]);
        Ok(spec)
    }

    /// Pi logs in from inside its UI (`/login`), so this opens the tool for the user to do that.
    fn login(&self, ctx: &Ctx, p: &Profile) -> Result<LaunchSpec> {
        if p.kind != Kind::Subscription { bail!("'{}' uses an API key; save it with `hrm key set {}`", p.name, p.name); }
        self.launch(ctx, p, &[])
    }

    fn identity(&self, ctx: &Ctx, p: &Profile) -> Identity {
        if p.kind != Kind::Subscription {
            let has = crate::secrets::get_key(&crate::secrets::key_target(&p.name)).is_some() || p.kind == Kind::Routed;
            return Identity { logged_in: has, plan: Some(if p.kind == Kind::Routed { "Routed".into() } else { "API key".into() }), ..Default::default() };
        }
        let home = self.home(ctx, p);
        // Pi: one key per provider in auth.json; Oh My Pi: rows in agent.db
        let mut providers: Vec<String> = read_json(&home.join("auth.json")).and_then(|v| v.as_object().map(|o| o.keys().cloned().collect())).unwrap_or_default();
        let db = home.join("agent.db");
        if db.exists() {
            if let Ok(c) = rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX) {
                if let Ok(mut st) = c.prepare("select distinct provider from auth_credentials") {
                    for id in st.query_map([], |r| r.get::<_, String>(0)).map(|r| r.flatten().collect::<Vec<_>>()).unwrap_or_default() {
                        if !providers.contains(&id) { providers.push(id); }
                    }
                }
            }
        }
        Identity { logged_in: !providers.is_empty(), plan: (!providers.is_empty()).then(|| providers.join(", ")), ..Default::default() }
    }

    fn import_usage(&self, ctx: &Ctx, p: &Profile) -> Result<usize> {
        let mut stored = 0;
        let prices = crate::pricing::load(ctx);
        let files: Vec<PathBuf> = self.session_files(ctx, p).into_iter().map(|t| t.0).collect();
        // once: the forks stored before their parent's replies were known as copies are read again
        let mark = format!("migrated:fork-usage:{}:{}", self.id, p.name);
        let again = ctx.db.kv_get(&mark)?.is_none();
        // whole files, as Codex: the header (session id, cwd) is on line 1 and the files are small
        type Parsed = Option<(Vec<UsageRow>, String, i64, u64, Option<String>)>;
        each_file_parallel(&files, |f| -> Result<Parsed> {
            let Some((mtime, len)) = file_sig(f) else { return Ok(None) };
            let key = f.display().to_string();
            if let Some((_, m, l, _)) = ctx.db.cursor(&key)? {
                if m == mtime && l == len as i64 && !again { return Ok(None); }
            }
            let fork = header(f).filter(|h| h["parentSession"].is_string()).and_then(|h| h["id"].as_str().map(String::from));
            Ok(Some((usage_rows(&crate::harness::parse::read_text(f)?, self.id, &p.name), key, mtime, len, fork)))
        }, |r| {
            match r {
                Ok(Some((rows, key, mtime, len, fork))) => {
                    if let Some(sid) = fork { ctx.db.trim_fork_usage(self.id, &sid, &rows)?; }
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
        self.scan(ctx, p, self.session_files(ctx, p), ctx.db.sessions_cached_for(&format!("{}|{}|", self.id, p.name))?, since)
    }

    fn sessions_in(&self, ctx: &Ctx, p: &Profile, files: &[PathBuf]) -> Option<Result<Vec<SessionMeta>>> {
        changed(ctx, self.id, &p.name, files, |f| f.extension().map(|e| e == "jsonl").unwrap_or(false)).transpose().map(|r| r.and_then(|(files, cached)| self.scan(ctx, p, files, cached, 0)))
    }

    fn transcript(&self, _ctx: &Ctx, p: &Profile, s: &SessionMeta) -> Result<Transcript> {
        let path = PathBuf::from(&s.source_path);
        Ok(parse_session(&crate::harness::parse::read_text(&path)?, self.id, &p.name, &path, true))
    }

    fn resume_args(&self, id: &str) -> Vec<String> { vec![self.resume_flag.into(), id.into()] }

    /// The log under `sessions/<this clone's folder, encoded the tool's way>/<its original name>`; Pi resumes
    /// by path, Oh My Pi by id.
    fn materialize(&self, ctx: &Ctx, p: &Profile, local_root: &Path, t: &crate::transcripts::FetchedTranscript) -> Result<crate::transcripts::Materialized> {
        let name = Path::new(&t.source_rel).file_name().and_then(|n| n.to_str()).filter(|n| n.ends_with(".jsonl") && crate::util::safe_name(n)).unwrap_or("");
        if name.is_empty() { bail!("the session log's name is unknown") }
        let dest = self.home(ctx, p).join("sessions").join(session_dir_name(local_root, (self.id == "omp").then_some(ctx.home.as_path()))).join(name);
        crate::transcripts::place(&t.path, &dest, t.replace)?;
        let args = if self.id == "pi" { vec![self.resume_flag.into(), dest.display().to_string()] } else { self.resume_args(&t.id) };
        Ok(crate::transcripts::Materialized { launch_args: args, cwd: local_root.to_path_buf(), note: format!("{} resumes the copied log in this folder; the original stays as it is.", self.label) })
    }
    fn resumes_elsewhere(&self) -> bool { true }

    fn running(&self, ctx: &Ctx, p: &Profile) -> Vec<RunningConsole> {
        // no pid file: a process of the tool plus a session file written in the last two minutes counts as open
        let procs = crate::procs::by_name(&[self.binary], None);
        if procs.is_empty() { return vec![]; }
        let now = crate::util::now_ms();
        let norm = |s: &str| crate::projects::normalize(s).to_lowercase();
        let mut recent: Vec<(i64, PathBuf)> = self.session_files(ctx, p).into_iter().map(|(f, m, _)| (m, f)).filter(|(m, _)| now - m < 120_000).collect();
        recent.sort_by_key(|r| std::cmp::Reverse(r.0));
        let mut out = vec![];
        for (m, f) in recent {
            let Some(h) = header(&f) else { continue };
            let cwd = h["cwd"].as_str().unwrap_or("");
            let id = h["id"].as_str().unwrap_or("").to_string();
            let free = |pid: &u32, c: &Option<String>| !out.iter().any(|r: &RunningConsole| r.pid == *pid) && c.as_deref().map(|c| norm(c) == norm(cwd)).unwrap_or(false);
            if let Some((pid, start, pcwd)) = procs.iter().find(|(pid, _, c)| free(pid, c)) {
                out.push(RunningConsole { pid: *pid, started_at: Some((*start).min(m)), cwd: pcwd.clone(), session_id: Some(id) });
            }
        }
        out
    }

    fn item_paths(&self, ctx: &Ctx, p: &Profile) -> ItemPaths {
        let home = self.home(ctx, p);
        // mcp.json holds a `mcpServers` map in Claude Code's shape (Pi's docs say to copy that entry over)
        ItemPaths { mcp: self.caps.mcp.then(|| (home.join("mcp.json"), "claude-json")), skills: Some(home.join("skills")), prompt: Some(home.join("AGENTS.md")) }
    }
}

/// The folder a working directory's sessions sit in: `/`, `\` and `:` become `-`, wrapped in `--`; with
/// `home` given (Oh My Pi), a folder under it is `-<relative>` instead.
pub fn session_dir_name(cwd: &Path, home: Option<&Path>) -> String {
    let enc = |s: &str| s.replace(['/', '\\', ':'], "-");
    if let Some(rel) = home.and_then(|h| cwd.strip_prefix(h).ok()).filter(|r| !r.as_os_str().is_empty()) {
        return format!("-{}", enc(&rel.display().to_string()));
    }
    format!("--{}--", enc(cwd.display().to_string().trim_start_matches(['/', '\\'])))
}

/// The session header: line 1, or line 2 behind Oh My Pi's title slot.
fn header(path: &Path) -> Option<Value> {
    use std::io::BufRead;
    let f = std::fs::File::open(path).ok()?;
    std::io::BufReader::new(f).lines().take(2).filter_map(|l| serde_json::from_str::<Value>(&l.ok()?).ok()).find(|v| v["type"] == "session")
}

/// Entry time: the ISO `timestamp` of the entry.
fn entry_ts(v: &Value) -> i64 { v["timestamp"].as_str().map(ts_ms).unwrap_or(0) }

/// Every model call in a session log as usage rows: assistant messages, plus `usage` / `model_usage` entries.
pub fn usage_rows(text: &str, harness: &str, profile: &str) -> Vec<UsageRow> {
    let mut rows = vec![];
    let (mut sid, mut cwd, mut forked) = (String::new(), String::new(), 0);
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let kind = v["type"].as_str().unwrap_or("");
        if kind == "session" {
            // a fork starts with its parent's entries as they were, counted there already
            if v["parentSession"].is_string() { forked = entry_ts(&v); }
            sid = v["id"].as_str().unwrap_or("").into();
            cwd = v["cwd"].as_str().unwrap_or("").into();
            continue;
        }
        let (m, usage) = match kind {
            "message" if v["message"]["role"] == "assistant" => (&v["message"], &v["message"]["usage"]),
            "usage" | "model_usage" => (&v, &v["usage"]),
            _ => continue,
        };
        if !usage.is_object() { continue; }
        let Some(id) = v["id"].as_str() else { continue };
        let ts = entry_ts(&v);
        if ts > 0 && ts < forked { continue; }
        // the message's own ms timestamp is when the reply began; the entry's is when it was written
        let began = m["timestamp"].as_i64().unwrap_or(0);
        rows.push(UsageRow {
            request_id: format!("{harness}:{sid}:{id}"),
            profile: profile.into(),
            harness: harness.into(),
            ts: if began > 0 { began } else { ts },
            model: m["model"].as_str().filter(|s| !s.is_empty()).unwrap_or(harness).into(),
            project: cwd.clone(),
            session_id: sid.clone(),
            input: usage["input"].as_i64().unwrap_or(0),
            output: usage["output"].as_i64().unwrap_or(0),
            cache_read: usage["cacheRead"].as_i64().unwrap_or(0),
            cache_write: usage["cacheWrite"].as_i64().unwrap_or(0),
            ttft_ms: None,
            gen_ms: (began > 0 && ts > began).then(|| ts - began),
        });
    }
    rows
}

/// Parse a Pi or Oh My Pi session log. `full` also builds the turns.
pub fn parse_session(text: &str, harness: &str, profile: &str, path: &Path, full: bool) -> Transcript {
    let mut meta = SessionMeta { harness: harness.into(), profile: profile.into(), source_path: path.display().to_string(), ..Default::default() };
    let mut turns: Vec<Turn> = vec![];
    let mut calls: HashMap<String, (usize, usize, i64)> = HashMap::new();
    let (mut title, mut named, mut first_prompt) = (String::new(), String::new(), String::new());
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let ts = entry_ts(&v);
        if ts > 0 {
            if meta.started_at == 0 { meta.started_at = ts; }
            meta.last_active_at = meta.last_active_at.max(ts);
        }
        match v["type"].as_str().unwrap_or("") {
            "session" => {
                meta.id = v["id"].as_str().unwrap_or("").into();
                meta.cwd = v["cwd"].as_str().unwrap_or("").into();
                // a fork names its source's file, `<timestamp>_<id>.jsonl`, by a path of the computer that wrote it
                let parent = v["parentSession"].as_str().and_then(|f| f.rsplit(['/', '\\']).next()?.trim_end_matches(".jsonl").rsplit('_').next().map(String::from));
                meta.link = parent.filter(|id| !id.is_empty()).map(|id| Link::new("fork", "tool", format!("{harness}/{profile}/{id}")));
            }
            "title" => title = v["title"].as_str().unwrap_or("").trim().into(),
            "session_info" => named = v["name"].as_str().unwrap_or("").trim().into(),
            "model_change" => if let Some(m) = v["modelId"].as_str() { meta.model = m.into() },
            "message" => {
                let m = &v["message"];
                match m["role"].as_str().unwrap_or("") {
                    "user" => {
                        meta.messages += 1;
                        let prompt = content_text(&m["content"]).trim().to_string();
                        if prompt.is_empty() { continue; }
                        meta.prompts += 1;
                        if first_prompt.is_empty() { first_prompt = prompt.clone(); }
                        if full { turns.push(Turn { prompt, prompt_at: ts, ..Default::default() }); }
                    }
                    "assistant" => {
                        meta.messages += 1;
                        if let Some(model) = m["model"].as_str() { meta.model = model.into(); }
                        meta.tokens += m["usage"]["input"].as_i64().unwrap_or(0) + m["usage"]["output"].as_i64().unwrap_or(0);
                        for b in m["content"].as_array().into_iter().flatten() {
                            if b["type"] == "toolCall" { meta.tool_calls += 1; }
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
                                "thinking" => turn.steps.push(Step { kind: "thinking".into(), ..Default::default() }),
                                "toolCall" => {
                                    let tool = b["name"].as_str().unwrap_or("tool").to_string();
                                    let args = &b["arguments"];
                                    let mut step = Step { kind: "tool".into(), tool: tool.clone(), input: summarize_input(&tool, args), ..Default::default() };
                                    if tool == "edit" || tool == "write" {
                                        let old = args["oldText"].as_str().unwrap_or("");
                                        let new = args["newText"].as_str().or(args["content"].as_str()).unwrap_or("");
                                        let diff: String = old.lines().map(|l| format!("-{l}\n")).chain(new.lines().map(|l| format!("+{l}\n"))).collect();
                                        let (a, r) = diff_counts(&diff);
                                        step.change = Some(Change { path: step.input.clone(), added: a, removed: r, diff });
                                        step.result = format!("+{a} −{r}");
                                    }
                                    turn.steps.push(step);
                                    if let Some(id) = b["id"].as_str() { calls.insert(id.into(), (ti, turn.steps.len() - 1, ts)); }
                                }
                                _ => {}
                            }
                        }
                    }
                    "toolResult" => {
                        let failed = m["isError"] == true;
                        if failed { meta.failed += 1; }
                        if !full { continue; }
                        let Some(&(ti, si, started)) = m["toolCallId"].as_str().and_then(|id| calls.get(id)) else { continue };
                        let out = content_text(&m["content"]);
                        let step = &mut turns[ti].steps[si];
                        step.status = if failed { "error".into() } else { "ok".into() };
                        if failed { step.error = truncate(&out.replace('\n', " "), 200); }
                        if step.change.is_none() { step.result = summarize_output(&out); }
                        if ts > 0 && started > 0 { step.duration_ms = Some(ts - started); }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    meta.title = [title, named, truncate(&first_prompt, 80)].into_iter().find(|t| !t.is_empty()).unwrap_or_else(|| format!("{} session", if harness == "omp" { "Oh My Pi" } else { "Pi" }));
    Transcript { meta, turns }
}
