//! Resume here: a session that ran on another computer is read and resumed on this one as a fork. The
//! transcripts travel through the sync folder (`sync::transcripts`); here they are fetched when needed,
//! copied where the tool looks for them (`Harness::materialize`) and launched. The original is never written.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::harness;
use crate::model::{SessionMeta, Step, Transcript, Turn};
use crate::projects::Resolver;
use crate::registry::Registry;
use crate::sync::folder;
use crate::util::{now_ms, read_capped, safe_name, sha256_hex, write_atomic};
use crate::Ctx;

/// A transcript over this many bytes is not carried.
pub const MAX_TRANSCRIPT_BYTES: u64 = 20 * 1024 * 1024;
/// No more than this is read of a transcript another computer sends (compressed): the hub's own limit for one.
pub const MAX_FETCH_BYTES: u64 = 64 * 1024 * 1024;
/// And no more than this of what it opens to: the carried limit with room for a rollout Codex kept compressed,
/// which is measured there before it is opened.
pub const MAX_PLAIN_BYTES: u64 = 8 * MAX_TRANSCRIPT_BYTES;
/// The folder holds at most this much of this computer's transcripts; the oldest go first.
pub const CAP_BYTES: i64 = 200 * 1024 * 1024;

/// The tables of this module, made on first use: what this computer carried out, and what it knows of the others'.
pub fn tables(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch("create table if not exists transcripts(device text not null, key text not null, file text not null, bytes integer not null,
        sha256 text not null, mtime integer not null, source_rel text not null, fetched_at integer, primary key(device, key));
        create table if not exists transcripts_out(key text primary key, file text not null, mtime integer not null, bytes integer not null,
        sha256 text not null, skipped text, at integer not null);")
}

/// A transcript a tool is about to take, readable in this computer's data folder.
#[derive(Debug, Clone)]
pub struct FetchedTranscript {
    pub device: String,
    pub harness: String,
    pub profile: String,
    pub id: String,
    pub path: PathBuf,
    /// Where the tool kept it there, relative to the tool's home.
    pub source_rel: String,
    pub bytes: u64,
    /// A copy already where the tool looks is replaced when this one continues it (`place`), so a session handed
    /// to another account again later carries what was added since. Resume here keeps the copy it made.
    pub replace: bool,
    /// Set for one from another computer: it is kept sealed, and `path` is a copy opened until this is dropped.
    pub(crate) _opened: Option<std::sync::Arc<crate::sync::sealed::Opened>>,
}

/// What a tool needs to resume a materialized transcript: the arguments after `hrm run <profile> --`, the
/// folder to open in, and a line for the user.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Materialized {
    pub launch_args: Vec<String>,
    pub cwd: PathBuf,
    pub note: String,
}

/// Copy a transcript to where a tool looks for it. A copy already there is kept, unless `replace` and the new one
/// continues it (the copy is where it starts): then the new one wins. A copy that went its own way is never
/// overwritten: it may hold turns of its own.
pub(crate) fn place(src: &Path, dest: &Path, replace: bool) -> Result<()> {
    if dest.exists() {
        if !replace { return Ok(()); }
        let (old, new) = (std::fs::read(dest)?, std::fs::read(src)?);
        if old.starts_with(&new) { return Ok(()); }
        if !new.starts_with(&old) { bail!("{} already holds another copy of this session that was continued there: resume that one", dest.display()); }
    }
    std::fs::create_dir_all(dest.parent().context("no folder")?)?;
    // through a temporary file, so a tool never reads half a copy
    let tmp = dest.with_extension("hrm-tmp");
    std::fs::copy(src, &tmp).with_context(|| format!("copy the transcript to {}", dest.display()))?;
    std::fs::rename(&tmp, dest).with_context(|| format!("copy the transcript to {}", dest.display()))?;
    // every caller indexes the copy before it returns: the watcher need not read it again after that
    crate::watch::quiet(dest);
    Ok(())
}

/// Where a fetched copy lives: `<data>/transcripts/<origin>/<harness>/<profile>/<file without .zst>`.
pub(crate) fn local_path(ctx: &Ctx, device: &str, harness: &str, profile: &str, file: &str) -> Result<PathBuf> {
    transcript_path(&ctx.data.join("transcripts"), device, harness, profile, file)
}

fn transcript_path(root: &Path, device: &str, harness: &str, profile: &str, file: &str) -> Result<PathBuf> {
    let name = Path::new(file).file_name().and_then(|n| n.to_str()).unwrap_or("transcript");
    // the names came from another computer, and a row merged before they were checked may hold any text
    if !crate::sync::peer::store::safe_origin(device) || harness::by_id(harness).is_none() || !safe_name(profile) || !safe_name(name) { bail!("this transcript's names cannot be used as a path on this computer"); }
    Ok(root.join(device).join(harness).join(profile).join(name.strip_suffix(".zst").unwrap_or(name)))
}

/// A carried transcript opened, read up to the limit: a few kilobytes can open to any size.
pub(crate) fn unpack(raw: &[u8]) -> Result<Vec<u8>> {
    zstd::Decoder::new(raw).map_err(anyhow::Error::from).and_then(|d| read_capped(d, None, MAX_PLAIN_BYTES, "the transcript, opened,")).context("decompress the transcript")
}

/// The transcript of a session from another computer, fetched from the folder the first time (or again after
/// a newer entry), then kept until the entry is tombstoned.
pub fn fetch(ctx: &Ctx, device: &str, harness: &str, profile: &str, id: &str) -> Result<FetchedTranscript> {
    let (plain, source_rel, path) = fetch_plain(ctx, device, harness, profile, id, false)?;
    let opened = crate::sync::kept::open_copy(ctx, &path, &plain)?;
    Ok(FetchedTranscript { device: device.into(), harness: harness.into(), profile: profile.into(), id: id.into(), path: opened.0.clone(), source_rel,
        bytes: plain.len() as u64, replace: false, _opened: Some(std::sync::Arc::new(opened)) })
}

/// Its bytes, where the tool kept it there (`FetchedTranscript::source_rel`), and where the sealed copy lives here.
type Fetched = (Vec<u8>, String, PathBuf);

fn fetch_plain(ctx: &Ctx, device: &str, harness: &str, profile: &str, id: &str, live: bool) -> Result<Fetched> {
    let key = format!("{harness}/{profile}/{id}");
    // they go on into paths, requests and the tool's arguments
    if !crate::journal::session_key_ok(&key) || !crate::sync::peer::store::safe_origin(device) { bail!("this session's names cannot be used on this computer"); }
    let row: Option<(String, i64, String, String, Option<i64>)> = ctx.db.with(|c| {
        tables(c)?;
        Ok(c.query_row("select file, bytes, sha256, source_rel, fetched_at from transcripts where device=? and key=?", [device, &key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).optional()?)
    })?;
    let name = crate::journal::device_names(ctx).get(device).cloned().unwrap_or_else(|| device.to_string());
    if live {
        match fetch_direct(ctx, device, &name, harness, profile, id) {
            result if result.is_ok() || row.is_none() => return result,
            _ => {} // A disconnected or older origin can still have a carried copy.
        }
    }
    let Some((file, _, sha, source_rel, fetched_at)) = row else { return fetch_direct(ctx, device, &name, harness, profile, id) };
    if !crate::sync::transcripts::safe_rel(&file) { bail!("transcript entry names a path outside the folder"); }
    let path = local_path(ctx, device, harness, profile, &file)?;
    // one that does not open (its key is gone from the credential store) is fetched again
    let kept = fetched_at.and_then(|_| crate::sync::kept::get(ctx, &path).ok());
    let plain = if let Some(plain) = kept { plain } else {
        // a connected computer first (phase 2's route), then the hub or the folder
        let raw = match crate::sync::peer::client::transcript_from_peers(ctx, device, harness, profile, id, Some(&sha)) {
            Some(b) => b,
            None if ctx.settings.sync_mode == "hub" => crate::sync::hub::fetch_transcript(ctx, device, &key).context("fetch the transcript from the hub")?,
            None => {
                let root = folder::root(ctx)?;
                let rel = format!("devices/{device}/{file}");
                folder::Folder::open(ctx, &root)?.get(&rel, MAX_FETCH_BYTES).with_context(|| format!("read {} (waiting for the sync service?)", root.join(&rel).display()))?
            }
        };
        if sha256_hex(&raw) != sha { bail!("the transcript in the folder does not match its journal entry yet; try again after the next sync"); }
        let plain = unpack(&raw)?;
        let kept = crate::sync::kept::put(ctx, &path, &plain);
        ctx.db.with(|c| { c.execute("update transcripts set fetched_at=? where device=? and key=?", params![kept.then(now_ms), device, key])?; Ok(()) })?;
        crate::log::info(&format!("transcripts: fetched {key} from {name} ({} bytes)", plain.len()));
        plain
    };
    Ok((plain, source_rel, path))
}

/// A transcript with no entry: computers paired directly carry none (only the folder and the hub do), so the
/// computer it ran on is asked for its current copy, which it sends only when it is not the one sent last.
fn fetch_direct(ctx: &Ctx, device: &str, name: &str, harness: &str, profile: &str, id: &str) -> Result<Fetched> {
    let ext = if harness == "opencode" { "json" } else { "jsonl" };
    // A live snapshot has no journal hash and must not replace the verified copy used for resume.
    let path = transcript_path(&ctx.data.join("transcripts-direct"), device, harness, profile, &format!("{id}.{ext}.zst"))?;
    // the snapshot read a moment ago, when the other computer says that it still is the current one
    let have = SNAPSHOTS.lock().unwrap_or_else(|e| e.into_inner()).get(&path).cloned().and_then(|sha| Some((sha, crate::sync::kept::get(ctx, &path).ok()?)));
    let raw = match have.as_ref().map(|(h, _)| crate::sync::peer::client::transcript_now(ctx, device, harness, profile, id, h)) {
        Some(Ok(None)) => None,
        Some(Ok(new)) => new,
        _ => Some(crate::sync::peer::client::transcript_from_peers(ctx, device, harness, profile, id, None)
        .with_context(|| format!("could not get this session's transcript from {name}: it is not connected now, or the transcript exceeds its size limit; it also comes through a sync folder or a hub"))?),
    };
    let plain = if let Some(raw) = &raw {
        let plain = unpack(raw)?;
        let kept = crate::sync::kept::put(ctx, &path, &plain);
        if kept { SNAPSHOTS.lock().unwrap_or_else(|e| e.into_inner()).insert(path.clone(), sha256_hex(raw)); }
        crate::log::info(&format!("transcripts: {harness}/{profile}/{id} came straight from {name} ({} bytes)", plain.len()));
        plain
    } else { have.context("no copy of the transcript is here")?.1 };
    // the file's name where it ran is all the tools need of it (Codex and Pi keep it)
    let key = format!("{harness}/{profile}/{id}");
    let src: String = ctx.db.read(|c| Ok(c.query_row("select coalesce(json_extract(json, '$.source_path'), '') from sessions where device=? and key=?", [device, &key], |r| r.get(0)).optional()?))?.unwrap_or_default();
    let source_rel = src.rsplit(['/', '\\']).next().unwrap_or("").trim_end_matches(".zst").to_string();
    Ok((plain, source_rel, path))
}

/// The live snapshots this process wrote, by file: the sha256 of each as it came (compressed), so an unchanged one is not sent again.
static SNAPSHOTS: std::sync::Mutex<std::collections::BTreeMap<PathBuf, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The repositories this computer has, by project key: the root of every folder its usage and sessions name.
pub fn roots_here(ctx: &Ctx) -> Result<HashMap<String, String>> {
    let reg = ctx.registry()?;
    let dirs: Vec<String> = ctx.db.read(|c| {
        let mut st = c.prepare("select distinct project from usage where device = ?1 and project <> '' union select distinct cwd from sessions where device = ?1 and instr(key, '|') > 0 and cwd <> ''")?;
        let v = st.query_map([&ctx.db.device], |r| r.get::<_, Option<String>>(0))?.flatten().flatten().collect();
        Ok(v)
    })?;
    let mut res = Resolver::of(ctx, &reg.projects);
    Ok(crate::projects::roots_by_key(dirs.iter().map(|d| res.resolve(d)).filter(|i| !i.root.is_empty() && Path::new(&i.root).is_dir())))
}

/// `true`, or why a session from another computer cannot be resumed here, from what this computer knows.
pub fn resumable(s: &SessionMeta, roots: &HashMap<String, String>, reg: &Registry) -> Value {
    let label = harness::by_id(&s.harness).map(|h| h.label()).unwrap_or(&s.harness);
    if !roots.contains_key(&s.project_key) { return json!(format!("not cloned here: open {} once on this computer", s.project_name)); }
    if !reg.profiles.iter().any(|p| p.name == s.profile && p.harness == s.harness) { return json!(format!("no account {} for {label} on this computer", s.profile)); }
    if s.open_elsewhere { return json!(format!("running on {}: wait until it ends", s.device_name)); }
    if !harness::by_id(&s.harness).map(|h| h.resumes_elsewhere()).unwrap_or(false) { return json!(format!("resuming elsewhere is not available for {label}")); }
    json!(true)
}

/// Sessions this computer continued from another computer or another account: journal key -> the computer it
/// came from, or `account:<name>` for one continued from another account here.
pub fn forks(ctx: &Ctx) -> HashMap<String, String> {
    ctx.db.read(|c| {
        let mut st = c.prepare("select k, v from kv where k like 'forked:%'")?;
        let v = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.flatten()
            .filter_map(|(k, v)| {
                let v = serde_json::from_str::<Value>(&v).ok()?;
                let from = v["from"].as_str().map(String::from).or_else(|| v["account"].as_str().map(|a| format!("account:{a}")))?;
                Some((k[7..].to_string(), from))
            }).collect();
        Ok(v)
    }).unwrap_or_default()
}

/// Fetch, materialize and launch a session from another computer as a fork, in this computer's clone of its
/// repository. Returns `{ok, cwd, args, note}`.
/// `cwd`: the folder chosen to open it in; None: this computer's clone of the session's repository.
pub fn resume_here(ctx: &Ctx, device: &str, harness_id: &str, profile: &str, id: &str, cwd: Option<&Path>) -> Result<Value> {
    let (_, s) = ctx.db.remote_sessions()?.into_iter().find(|(d, m)| d == device && m.harness == harness_id && m.profile == profile && m.id == id).context("session not found")?;
    let names = crate::journal::device_names(ctx);
    let reg = ctx.registry()?;
    let root = match cwd {
        Some(c) if c.is_dir() => c.to_path_buf(),
        Some(c) => bail!("{} is not a folder on this computer", c.display()),
        None => PathBuf::from(roots_here(ctx)?.get(&crate::projects::merged(&reg.projects, &s.project_key)).with_context(|| format!("not cloned here: open {} once on this computer", s.project_name))?),
    };
    let h = harness::by_id(harness_id).context("unknown harness")?;
    let p = reg.profiles.iter().find(|p| p.name == profile && p.harness == harness_id).with_context(|| format!("no account {profile} for {} on this computer", h.label()))?;
    if crate::journal::open_elsewhere(&crate::journal::peers(ctx)?, now_ms()).contains(id) {
        bail!("running on {}: wait until it ends", names.get(device).cloned().unwrap_or_else(|| device.into()));
    }
    let t = fetch(ctx, device, harness_id, profile, id)?;
    let m = h.materialize(ctx, p, &root, &t)?;
    crate::service::start(ctx, profile, Some(m.cwd.clone()), &m.launch_args)?;
    if let Err(e) = crate::index::refresh_profiles(ctx, &reg, &[profile.to_string()], false, None) { crate::log::warn(&format!("index after resume here: {e:#}")); }
    let key = format!("forked:{harness_id}/{profile}/{id}");
    ctx.db.kv_set(&key, &json!({"from": device, "at": now_ms()}).to_string())?;
    Ok(json!({"ok": true, "cwd": m.cwd, "args": m.launch_args, "note": m.note}))
}

/// Copy one of this computer's sessions into another account of the same tool and say how to resume it there.
/// Nothing is launched (`resume_as` does). `cwd`: the folder to open it in; None: the session's own folder.
pub fn prepare_resume_as(ctx: &Ctx, profile: &str, id: &str, as_profile: &str, cwd: Option<&Path>) -> Result<Materialized> {
    let reg = ctx.registry()?;
    let from = reg.get(profile)?;
    let to = reg.get(as_profile)?;
    let h = harness::of(from);
    if to.harness != from.harness { bail!("{as_profile} is a {} account: a {} session resumes only with another {} account", harness::of(to).label(), h.label(), h.label()); }
    if to.name == from.name { bail!("the session is already {profile}'s: resume it as it is"); }
    if !h.resumes_elsewhere() { bail!("resuming with another account is not available for {}", h.label()); }
    if crate::archive::is_archived(ctx, profile, id) { bail!("{}", crate::archive::REFUSAL); }
    let f = crate::service::SessionFilter { profile: Some(profile.into()), ..Default::default() };
    let s = crate::service::sessions(ctx, &f)?.into_iter().find(|s| s.id == id && s.device == ctx.db.device).context("session not found")?;
    let root = open_in(cwd, &s.cwd)?;
    // a plain copy in this computer's data folder: the tool's own file is only read
    let (bytes, ext, source_rel) = crate::sync::transcripts::own_plain(ctx, h, from, &s)?;
    let path = ctx.data.join("transcripts").join("accounts").join(h.id()).join(profile).join(format!("{id}.{ext}"));
    write_atomic(&path, &bytes)?;
    let t = FetchedTranscript { device: ctx.db.device.clone(), harness: h.id().into(), profile: profile.into(), id: id.into(), path, source_rel, bytes: bytes.len() as u64, replace: true, _opened: None };
    h.materialize(ctx, to, &root, &t)
}

/// Where a session continued here opens: `cwd`, which must be a folder here; else the session's own folder.
fn open_in(cwd: Option<&Path>, session_cwd: &str) -> Result<PathBuf> {
    match cwd {
        Some(c) if c.is_dir() => Ok(c.to_path_buf()),
        Some(c) => bail!("{} is not a folder on this computer", c.display()),
        None => Some(PathBuf::from(session_cwd)).filter(|c| !session_cwd.is_empty() && c.is_dir()).with_context(|| format!("the session's folder {session_cwd} is not here any more: choose a folder")),
    }
}

/// Tools a session of another tool can be handed to: each takes a first prompt on its command line (`handoff_args`).
pub const HANDOFF_TO: [&str; 7] = ["claude", "codex", "copilot", "opencode", "agy", "pi", "omp"];

/// The arguments that start `harness` with `prompt` as its first message, in an interactive session.
fn handoff_args(harness: &str, prompt: String) -> Vec<String> {
    match harness {
        "copilot" | "agy" => vec!["-i".into(), prompt],
        "opencode" => vec!["--prompt".into(), prompt],
        _ => vec![prompt],
    }
}

/// A transcript as Markdown: each prompt, the tool steps, the answers (Export as Markdown, and a handoff's file).
pub fn markdown(t: &Transcript) -> String {
    let mut out = format!("# {}\n\n{} · {} · {}\n\n", t.meta.title, t.meta.harness, t.meta.profile, t.meta.cwd);
    for turn in &t.turns {
        if !turn.prompt.is_empty() { out.push_str(&format!("## You\n\n{}\n\n", turn.prompt)); }
        for st in turn.steps.iter().filter(|x| x.kind == "tool") {
            out.push_str(&format!("- `{}` {} {}\n", st.tool, st.input, if st.status == "error" { "(failed)" } else { "" }));
        }
        for a in &turn.answer { out.push_str(&format!("\n{a}\n\n")); }
    }
    out
}

/// Hand one of this computer's sessions to an account of another tool (Claude Code to Codex, say): the tools keep
/// their sessions in formats the other cannot resume, so the conversation is written out as Markdown and the other
/// tool starts in the session's folder, told to read it and carry on. A new session; the original stays as it is.
fn handoff(ctx: &Ctx, profile: &str, id: &str, as_profile: &str, cwd: Option<&Path>) -> Result<Value> {
    let reg = ctx.registry()?;
    let (from, to) = (reg.get(profile)?, reg.get(as_profile)?);
    if !HANDOFF_TO.contains(&to.harness.as_str()) { bail!("a session continues in another tool only with a Claude Code, Codex, GitHub Copilot, OpenCode, Antigravity, Pi or Oh My Pi account; {as_profile} is a {} account", harness::of(to).label()); }
    if crate::archive::is_archived(ctx, profile, id) { bail!("{}", crate::archive::REFUSAL); }
    let t = crate::service::transcript(ctx, profile, id)?;
    if t.meta.device != ctx.db.device { bail!("session not found"); }
    let root = open_in(cwd, &t.meta.cwd)?;
    let stem: String = format!("{}-{profile}-{id}", from.harness).chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let path = ctx.data.join("transcripts").join("handoff").join(format!("{stem}.md"));
    write_atomic(&path, markdown(&t).as_bytes())?;
    // one argument, plain words: it crosses a terminal's command line
    let prompt = format!("You are continuing a {} session that ran in this folder. Its conversation so far is in the file {} so read all of it first, then carry on from where it stopped.", harness::of(from).label(), path.display());
    let args = handoff_args(&to.harness, prompt);
    crate::service::start(ctx, as_profile, Some(root.clone()), &args)?;
    crate::log::info(&format!("transcripts: {profile}/{id} handed to {as_profile}"));
    Ok(json!({"ok": true, "profile": as_profile, "cwd": root, "args": args, "note": format!("{} reads the conversation from {}", harness::of(to).label(), path.display())}))
}

/// Resume one of this computer's sessions with another account, in a new terminal. Of the same tool: copied into
/// that account's folder and continued there (as a fork where the tool can). Of another tool: handed over (`handoff`).
/// The original stays as it is. Returns `{ok, profile, cwd, args, note}`.
pub fn resume_as(ctx: &Ctx, profile: &str, id: &str, as_profile: &str, cwd: Option<&Path>) -> Result<Value> {
    let reg = ctx.registry()?;
    if reg.get(as_profile)?.harness != reg.get(profile)?.harness { return handoff(ctx, profile, id, as_profile, cwd); }
    let m = prepare_resume_as(ctx, profile, id, as_profile, cwd)?;
    crate::service::start(ctx, as_profile, Some(m.cwd.clone()), &m.launch_args)?;
    if let Err(e) = crate::index::refresh_profiles(ctx, &reg, &[as_profile.to_string()], false, None) { crate::log::warn(&format!("index after resume as: {e:#}")); }
    record_account_fork(ctx, &reg.get(as_profile)?.harness, profile, as_profile, id)?;
    crate::log::info(&format!("transcripts: {profile}/{id} resumed as {as_profile}"));
    Ok(json!({"ok": true, "profile": as_profile, "cwd": m.cwd, "args": m.launch_args, "note": m.note}))
}

/// The session `id` of `as_profile` continues one of `profile`: the Sessions page says "continued from account …".
fn record_account_fork(ctx: &Ctx, harness_id: &str, profile: &str, as_profile: &str, id: &str) -> Result<()> {
    ctx.db.kv_set(&format!("forked:{harness_id}/{as_profile}/{id}"), &json!({"account": profile, "at": now_ms()}).to_string())
}

/// `{carried, bytes, cap_bytes, skipped: [{key, why}], remote, fetched}`.
pub fn status(ctx: &Ctx) -> Result<Value> {
    ctx.db.with(|c| {
        tables(c)?;
        let (carried, bytes): (i64, i64) = c.query_row("select count(*), coalesce(sum(bytes), 0) from transcripts_out where skipped is null", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let skipped: Vec<Value> = c.prepare("select key, skipped from transcripts_out where skipped is not null order by key")?
            .query_map([], |r| Ok(json!({"key": r.get::<_, String>(0)?, "why": r.get::<_, String>(1)?})))?.collect::<rusqlite::Result<_>>()?;
        let (remote, fetched): (i64, i64) = c.query_row("select count(*), coalesce(sum(fetched_at is not null), 0) from transcripts", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(json!({"carried": carried, "bytes": bytes, "cap_bytes": CAP_BYTES, "skipped": skipped, "remote": remote, "fetched": fetched}))
    })
}

/// The transcript of a session from another computer, through the same parser the tool's own sessions use.
pub fn remote_transcript(ctx: &Ctx, device: &str, profile: &str, id: &str) -> Result<Transcript> {
    let f = crate::service::SessionFilter { profile: Some(profile.into()), id: Some(id.into()), ..Default::default() };
    let s = crate::service::sessions(ctx, &f)?.into_iter().find(|s| s.device == device).context("session not found")?;
    let (plain, _, path) = fetch_plain(ctx, device, &s.harness, profile, id, s.open_elsewhere && !s.archived)?;
    let text = String::from_utf8_lossy(&plain);
    let mut out = match s.harness.as_str() {
        "claude" => harness::claude::parse_session(&text, profile, &path, true),
        "codex" => harness::codex::parse_rollout(&text, profile, &path, true),
        "pi" | "omp" => harness::pi::parse_session(&text, &s.harness, profile, &path, true),
        "opencode" => Transcript { meta: s.clone(), turns: opencode_export_turns(&serde_json::from_str(&text).context("OpenCode export")?) },
        other => bail!("sessions from another computer are not readable for {other}"),
    };
    out.meta = s;
    Ok(out)
}

/// The turns of an `opencode session export`: `{messages: [{info: {role, ...}, parts: [...]}]}`.
fn opencode_export_turns(v: &Value) -> Vec<Turn> {
    let mut turns: Vec<Turn> = vec![];
    for m in v["messages"].as_array().into_iter().flatten() {
        let (info, parts) = (&m["info"], m["parts"].as_array().cloned().unwrap_or_default());
        let text = |ps: &[Value]| ps.iter().filter(|x| x["type"] == "text" && x["synthetic"] != true).filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n");
        if info["role"] == "user" {
            turns.push(Turn { prompt: text(&parts).trim().into(), prompt_at: info["time"]["created"].as_i64().unwrap_or(0), ..Default::default() });
            continue;
        }
        if turns.is_empty() { turns.push(Turn::default()); }
        let t = turns.last_mut().unwrap();
        t.answer_at = info["time"]["completed"].as_i64().unwrap_or(t.answer_at);
        if t.model.is_empty() { t.model = info["modelID"].as_str().unwrap_or("").into(); }
        for x in &parts {
            match x["type"].as_str().unwrap_or("") {
                "text" => { let tx = x["text"].as_str().unwrap_or("").trim(); if !tx.is_empty() { t.say(tx.into()); } }
                "reasoning" => t.steps.push(Step { kind: "thinking".into(), ..Default::default() }),
                "tool" => {
                    let (tool, st) = (x["tool"].as_str().unwrap_or("tool").to_string(), &x["state"]);
                    let failed = st["status"] == "error";
                    t.steps.push(Step { kind: "tool".into(), input: harness::parse::summarize_input(&tool, &st["input"]), tool, status: if failed { "error".into() } else { "ok".into() },
                        error: if failed { crate::util::truncate(st["error"].as_str().unwrap_or(""), 200) } else { String::new() }, result: harness::parse::summarize_output(st["output"].as_str().unwrap_or("")), ..Default::default() });
                }
                _ => {}
            }
        }
    }
    turns
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::Harness;
    use crate::registry::{Kind, Profile};
    use crate::sync::transcripts as out;

    fn computer(dir: &Path, name: &str, shared: &Path, transcripts: bool) -> Ctx {
        let data = dir.join(name);
        let mut ctx = Ctx::open_at(&data, &dir.join(format!("home-{name}"))).unwrap();
        ctx.settings.device_name = name.into();
        ctx.settings.sync_mode = "folder".into();
        ctx.settings.sync_folder = shared.display().to_string();
        ctx.settings.sync_transcripts = transcripts;
        ctx.save_settings().unwrap();
        Ctx::open_at(&data, &dir.join(format!("home-{name}"))).unwrap()
    }

    fn profile(name: &str, harness: &str) -> Profile {
        Profile { name: name.into(), label: None, harness: harness.into(), kind: Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }
    }

    fn add_profile(ctx: &Ctx, name: &str, harness: &str) {
        let mut reg = ctx.registry().unwrap();
        reg.add_profile(profile(name, harness)).unwrap();
        ctx.save_registry(&reg).unwrap();
    }

    /// A Claude Code session file of `len` bytes in A's main home, listed as A's session with the project `key`.
    fn claude_session(a: &Ctx, id: &str, cwd: &Path, key: &str, pad: usize) -> PathBuf {
        let f = a.home.join(".claude").join("projects").join(harness::claude::project_dir_name(cwd)).join(format!("{id}.jsonl"));
        let line = json!({"type": "user", "sessionId": id, "cwd": cwd, "timestamp": "2026-11-05T10:00:00.000Z", "message": {"role": "user", "content": format!("fix the build {}", "x".repeat(pad))}});
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, format!("{line}\n")).unwrap();
        // the times the parser reads from the file, so a copy listed here later is the same session, not a newer one
        let ts = harness::parse::ts_ms("2026-11-05T10:00:00.000Z");
        let m = SessionMeta { harness: "claude".into(), profile: "claude-main".into(), id: id.into(), title: "fix the build".into(), cwd: cwd.display().to_string(), started_at: ts, last_active_at: ts,
            project_key: key.into(), project_name: "r".into(), source_path: f.display().to_string(), ..Default::default() };
        a.db.journal_session(&m).unwrap();
        f
    }

    fn count(ctx: &Ctx, sql: &str) -> i64 { ctx.db.with(|c| { tables(c)?; Ok(c.query_row(sql, [], |r| r.get(0))?) }).unwrap() }

    /// A repository folder with a remote, so both computers resolve it to the same key.
    fn repo(dir: &Path, name: &str) -> PathBuf {
        let r = dir.join(name);
        std::fs::create_dir_all(r.join(".git")).unwrap();
        std::fs::write(r.join(".git").join("config"), "[remote \"origin\"]\n\turl = git@github.com:example/app.git\n").unwrap();
        r
    }

    #[test]
    fn transcripts_are_carried_on_publish_and_fetched_once_on_demand() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared, true), computer(t.path(), "B", &shared, true));
        add_profile(&a, "claude-main", "claude");
        let cwd_a = repo(t.path(), "app-on-a");
        let src = claude_session(&a, "s1", &cwd_a, "github.com/example/app", 0);
        crate::journal::round(&a).unwrap();
        // the compressed copy and its entry
        let dir = shared.join("devices").join(&a.settings.device_id);
        let carried = dir.join("transcripts").join("claude").join("claude-main").join("s1.jsonl.zst");
        assert!(carried.exists(), "the transcript sits beside the journal");
        assert_eq!(zstd::decode_all(&std::fs::read(&carried).unwrap()[..]).unwrap(), std::fs::read(&src).unwrap());
        let entry: Value = a.db.with(|c| Ok(c.query_row("select data from outbox where op='transcript'", [], |r| r.get::<_, String>(0))?)).map(|s| serde_json::from_str(&s).unwrap()).unwrap();
        assert_eq!(entry["file"], "transcripts/claude/claude-main/s1.jsonl.zst");
        assert_eq!(entry["sha256"], sha256_hex(&std::fs::read(&carried).unwrap()));
        assert_eq!(entry["source_rel"], format!("projects/{}/s1.jsonl", harness::claude::project_dir_name(&cwd_a)).replace('\\', "/"));
        assert_eq!(a.db.kv_get("journal:published_seq").unwrap().as_deref(), Some("2"), "the session and its transcript went out in the same round");
        // unchanged: not carried again
        crate::journal::round(&a).unwrap();
        assert_eq!(count(&a, "select count(*) from outbox where op='transcript'"), 1);
        assert_eq!(status(&a).unwrap()["carried"], 1);
        // B stores the entry on merge and fetches the file only when asked, once
        crate::journal::round(&b).unwrap();
        assert_eq!(count(&b, "select count(*) from transcripts"), 1);
        assert_eq!(count(&b, "select count(*) from transcripts where fetched_at is not null"), 0);
        let f = fetch(&b, &a.settings.device_id, "claude", "claude-main", "s1").unwrap();
        assert!(f.path.starts_with(b.data.join(crate::sync::kept::OPEN)));
        assert_eq!(std::fs::read(&f.path).unwrap(), std::fs::read(&src).unwrap());
        assert_eq!(status(&b).unwrap()["fetched"], 1);
        // the copy B keeps is not readable on its disk, and the one opened for a tool goes with it
        let (kept, opened) = (local_path(&b, &a.settings.device_id, "claude", "claude-main", "s1.jsonl.zst").unwrap(), f.path.clone());
        assert!(!std::fs::read(&kept).unwrap().windows(11).any(|w| w == b"\"sessionId\""));
        drop(f);
        assert!(kept.is_file() && !opened.exists());
        std::fs::remove_dir_all(&shared).unwrap();
        assert!(fetch(&b, &a.settings.device_id, "claude", "claude-main", "s1").is_ok(), "the second read is from the fetched copy, not the folder");
        // the transcript read of a remote row goes through Claude Code's parser
        let tr = remote_transcript(&b, &a.settings.device_id, "claude-main", "s1").unwrap();
        assert_eq!((tr.turns.len(), tr.turns[0].prompt.as_str(), tr.meta.device_name.as_str()), (1, "fix the build", "A"));
    }

    #[test]
    fn a_move_to_another_folder_takes_the_carried_transcripts_along() {
        let t = tempfile::tempdir().unwrap();
        let (x, y) = (t.path().join("x"), t.path().join("y"));
        for d in [&x, &y] { std::fs::create_dir_all(d).unwrap(); }
        let (mut a, mut b) = (computer(t.path(), "A", &x, true), computer(t.path(), "B", &x, true));
        add_profile(&a, "claude-main", "claude");
        claude_session(&a, "s1", &repo(t.path(), "app-on-a"), "github.com/example/app", 0);
        for c in [&a, &b] { crate::journal::round(c).unwrap(); }
        for c in [&mut a, &mut b] { c.settings.sync_folder = y.display().to_string(); c.save_settings().unwrap(); }
        for c in [&a, &b] { crate::journal::round(c).unwrap(); }
        let carried = y.join("devices").join(&a.settings.device_id).join("transcripts/claude/claude-main/s1.jsonl.zst");
        assert!(carried.exists(), "a session that did not change is in the new folder too");
        crate::journal::round(&a).unwrap();
        assert_eq!(count(&a, "select count(*) from outbox where op='transcript'"), 2, "once more, not every round");
    }

    #[test]
    fn a_folder_restore_takes_transcripts_ties_and_removals_and_a_second_one_changes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let a = computer(t.path(), "A", &shared, true);
        add_profile(&a, "claude-main", "claude");
        let cwd = repo(t.path(), "app-on-a");
        for id in ["s1", "s2", "gone"] { claude_session(&a, id, &cwd, "github.com/example/app", 0); }
        a.db.tag_set("project", "p-gone", &["old".into()]).unwrap();
        a.db.tag_set("project", "p-kept", &["yes".into()]).unwrap();
        crate::journal::round(&a).unwrap();
        // the backup knows the tag and the session that go after it
        crate::backup::create(&a, "Automatic").unwrap();
        a.db.tag_set("project", "p-gone", &[]).unwrap();
        crate::links::put_yours(&a, "claude/claude-main/s2", "claude/claude-main/s1").unwrap();
        a.db.with(|c| { crate::journal::record(c, "tombstone", "session/claude/claude-main/gone", &json!({}))?; crate::journal::record(c, "tombstone", "transcript/claude/claude-main/gone", &json!({}))?; Ok(()) }).unwrap();
        // a session of the same key on another computer, which removed only its own
        let c = computer(t.path(), "C", &shared, true);
        c.db.with(|x| { crate::journal::record(x, "tombstone", "session/claude/claude-main/s1", &json!({}))?; Ok(()) }).unwrap();
        for x in [&a, &c] { crate::journal::publish(x).unwrap(); crate::journal::round(x).unwrap(); }

        let b = computer(t.path(), "B", &shared, true);
        let src = crate::restore::Source::Folder(shared.clone());
        crate::restore::run(&b, &src, false).unwrap();
        let state = || -> Vec<String> {
            b.db.with(|c| Ok(["select key || device from sessions order by 1", "select kind || key || tag from tags order by 1", "select child || parent || at || device from session_link order by 1",
                "select device || key || sha256 || coalesce(fetched_at, '') from transcripts order by 1", "select device_id || incarnation || seq from cursors2 order by 1"].iter()
                .map(|q| Ok(c.prepare(q)?.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?.join("\n"))).collect::<rusqlite::Result<_>>()?)).unwrap()
        };
        let me = &a.settings.device_id;
        assert_eq!(state()[0], format!("claude/claude-main/s1{me}\nclaude/claude-main/s2{me}"));
        assert_eq!(state()[1], "projectp-keptyes", "a tag taken off stays off, whatever the backup says");
        assert!(state()[2].starts_with("claude/claude-main/s2claude/claude-main/s1"), "{:?}", state());
        assert_eq!(count(&b, "select count(*) from transcripts"), 2);
        fetch(&b, me, "claude", "claude-main", "s1").unwrap();
        let before = state();
        let again = crate::restore::run(&b, &src, false).unwrap();
        assert_eq!((again["sessions"].as_i64(), again["tags"].as_i64()), (Some(0), Some(0)), "{again}");
        assert_eq!(state(), before, "and the fetched copy is kept");
        crate::journal::round(&b).unwrap();
        assert_eq!(state(), before, "nothing was left for the merge");

        // a kind of a newer version is left for the merge of one, with what follows it
        a.db.with(|c| { crate::journal::record(c, "from-the-future", "x", &json!({}))?; Ok(()) }).unwrap();
        a.db.tag_set("project", "p-late", &["late".into()]).unwrap();
        crate::journal::round(&a).unwrap();
        let d = computer(t.path(), "D", &shared, true);
        crate::restore::run(&d, &src, false).unwrap();
        let (at, future): (i64, i64) = (d.db.with(|c| Ok(c.query_row("select seq from cursors2 where device_id=?", [me], |r| r.get(0))?)).unwrap(),
            a.db.with(|c| Ok(c.query_row("select seq from outbox where op='from-the-future'", [], |r| r.get(0))?)).unwrap());
        assert_eq!(at, future - 1);
    }

    #[test]
    fn a_transcript_over_the_cap_is_skipped_and_the_folder_is_pruned_at_the_cap_with_tombstones() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared, true), computer(t.path(), "B", &shared, true));
        add_profile(&a, "claude-main", "claude");
        let cwd = repo(t.path(), "app");
        claude_session(&a, "big", &cwd, "k", MAX_TRANSCRIPT_BYTES as usize + 1);
        claude_session(&a, "old", &cwd, "k", 100);
        claude_session(&a, "new", &cwd, "k", 100);
        out::carry_with_cap(&folder::Folder::open(&a, &shared).unwrap(), 1).unwrap();
        let st = status(&a).unwrap();
        assert_eq!(st["skipped"][0]["key"], "claude/claude-main/big", "{st}");
        assert_eq!(st["skipped"][0]["why"], "too big", "{st}");
        assert_eq!(st["carried"], 1, "a 1-byte cap keeps only the newest: {st}");
        let entries: Vec<(String, String, String)> = a.db.with(|c| Ok(c.prepare("select op, key, data from outbox order by seq")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)).unwrap();
        let ops: Vec<&str> = entries.iter().filter(|e| e.0 != "session").map(|e| e.0.as_str()).collect();
        assert_eq!(ops, ["transcript", "transcript", "transcript", "tombstone"], "{entries:?}");
        let big = entries.iter().find(|e| e.0 == "transcript" && e.1 == "claude/claude-main/big").unwrap();
        assert_eq!(serde_json::from_str::<Value>(&big.2).unwrap()["skipped"], "too big");
        let dir = shared.join("devices").join(&a.settings.device_id).join("transcripts").join("claude").join("claude-main");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "the pruned file is gone from the folder");
        // B: the skipped one is never stored, the pruned one is stored then removed by its tombstone
        crate::journal::round(&a).unwrap();
        crate::journal::round(&b).unwrap();
        let keys: Vec<String> = b.db.with(|c| Ok(c.prepare("select key from transcripts order by key")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)).unwrap();
        assert_eq!(keys.len(), 1, "{keys:?}");
    }

    #[test]
    fn materialize_claude_codex_pi_omp_opencode_and_the_antigravity_default() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let root = t.path().join("home").join("Projects").join("app");
        std::fs::create_dir_all(&root).unwrap();
        let src = t.path().join("fetched.jsonl");
        std::fs::write(&src, "{}\n").unwrap();
        let fetched = |harness: &str, id: &str, rel: &str| FetchedTranscript { device: "dev".into(), harness: harness.into(), profile: "main".into(), id: id.into(), path: src.clone(), source_rel: rel.into(), bytes: 3, replace: false, _opened: None };
        // Claude Code: one copy under the encoded folder, resumed by path as a fork
        assert_eq!(harness::claude::project_dir_name(Path::new("C:\\Users\\sam\\src\\my.app")), "C--Users-sam-src-my-app");
        assert_eq!(harness::claude::project_dir_name(Path::new("/home/sam/src/app")), "-home-sam-src-app");
        let f = fetched("claude", "abc", "projects/C--laptop-app/abc.jsonl");
        let m = harness::claude::Claude.materialize(&ctx, &profile("main", "claude"), &root, &f).unwrap();
        let copy = t.path().join("home").join(".claude").join("projects").join(harness::claude::project_dir_name(&root)).join("abc.jsonl");
        assert!(copy.exists());
        assert_eq!(m.launch_args, vec!["--resume".to_string(), copy.display().to_string(), "--fork-session".into()]);
        assert_eq!(m.cwd, root);
        std::fs::write(&src, "{\"changed\":1}\n").unwrap();
        harness::claude::Claude.materialize(&ctx, &profile("main", "claude"), &root, &f).unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "{}\n", "the copy is reused, never a second one");
        // Codex: the date folder from the rollout's name, resumed with -C
        let f = fetched("codex", "cx-1", "sessions/2026/11/01/rollout-2026-11-01T10-00-00-cx-1.jsonl.zst");
        let m = harness::codex::Codex.materialize(&ctx, &profile("main", "codex"), &root, &f).unwrap();
        assert!(t.path().join("home").join(".codex").join("sessions").join("2026").join("11").join("01").join("rollout-2026-11-01T10-00-00-cx-1.jsonl").exists());
        assert_eq!(m.launch_args, vec!["-C".to_string(), root.display().to_string(), "resume".into(), "cx-1".into()]);
        // Pi and Oh My Pi: the tool's encoded folder, the original name
        let f = fetched("pi", "pi-1", "sessions/--C--laptop-app--/2026-11-05T10-00-00_pi-1.jsonl");
        let m = harness::pi::PI.materialize(&ctx, &profile("main", "pi"), &root, &f).unwrap();
        let pi_copy = harness::pi::PI.home(&ctx, &profile("main", "pi")).join("sessions").join(harness::pi::session_dir_name(&root, None)).join("2026-11-05T10-00-00_pi-1.jsonl");
        assert!(pi_copy.exists(), "{}", pi_copy.display());
        assert!(harness::pi::session_dir_name(&root, None).starts_with("--") && harness::pi::session_dir_name(&root, None).ends_with("-Projects-app--"));
        assert_eq!(m.launch_args, vec!["--session".to_string(), pi_copy.display().to_string()]);
        let m = harness::omp::OMP.materialize(&ctx, &profile("main", "omp"), &root, &f).unwrap();
        assert_eq!(harness::pi::session_dir_name(&root, Some(&ctx.home)), "-Projects-app", "Oh My Pi names a folder under home by its relative path");
        assert!(harness::omp::OMP.home(&ctx, &profile("main", "omp")).join("sessions").join("-Projects-app").join("2026-11-05T10-00-00_pi-1.jsonl").exists());
        assert_eq!(m.launch_args, vec!["--resume".to_string(), "pi-1".into()]);
        // OpenCode: the import command, version 2 first, then version 1; resumed by id
        assert_eq!(harness::opencode::import_args(true, Path::new("x.json"), &root), vec!["session", "import", "x.json", "--directory", &root.display().to_string()]);
        assert_eq!(harness::opencode::import_args(false, Path::new("x.json"), &root), vec!["import", "x.json"]);
        assert!(harness::opencode::OpenCode.resumes_elsewhere());
        // GitHub Copilot: the session's own folder under session-state, with a workspace.yaml naming this folder
        let f = fetched("copilot", "0193a7e2-5b1c-7f00-8c5e-1a2b3c4d5e6f", "session-state/0193a7e2-5b1c-7f00-8c5e-1a2b3c4d5e6f/events.jsonl");
        let m = harness::copilot::Copilot.materialize(&ctx, &profile("main", "copilot"), &root, &f).unwrap();
        let dir = harness::copilot::Copilot.home(&ctx, &profile("main", "copilot")).join("session-state").join("0193a7e2-5b1c-7f00-8c5e-1a2b3c4d5e6f");
        assert!(dir.join("events.jsonl").exists());
        assert!(std::fs::read_to_string(dir.join("workspace.yaml")).unwrap().contains(&serde_json::to_string(&root.display().to_string()).unwrap()));
        assert_eq!(m.launch_args, vec!["--resume=0193a7e2-5b1c-7f00-8c5e-1a2b3c4d5e6f".to_string()]);
        assert!(harness::copilot::Copilot.materialize(&ctx, &profile("main", "copilot"), &root, &fetched("copilot", "../x", "")).is_err());
        // Antigravity: the default
        let err = harness::agy::Agy.materialize(&ctx, &profile("main", "agy"), &root, &fetched("agy", "c1", "")).unwrap_err().to_string();
        assert_eq!(err, "resuming elsewhere is not available for Antigravity");
        assert!(!harness::agy::Agy.resumes_elsewhere());
    }

    #[test]
    fn resume_here_names_its_three_errors_then_launches_each_tool_in_the_local_clone() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared, true), computer(t.path(), "B", &shared, true));
        add_profile(&a, "claude-main", "claude");
        let cwd_a = repo(t.path(), "app-on-a");
        claude_session(&a, "s1", &cwd_a, "github.com/example/app", 0);
        crate::journal::round(&a).unwrap();
        crate::journal::round(&b).unwrap();
        let dev = a.settings.device_id.clone();
        let list = || crate::service::sessions(&b, &Default::default()).unwrap();
        // not cloned here
        let err = resume_here(&b, &dev, "claude", "claude-main", "s1", None).unwrap_err().to_string();
        assert_eq!(err, "not cloned here: open r once on this computer");
        assert_eq!(list()[0].resumable, Some(json!(err)));
        // cloned: B has usage in its own clone of the same repository
        let cwd_b = repo(&t.path().join("b-side"), "app");
        b.db.insert_usage(&[crate::model::UsageRow { request_id: "claude:b1".into(), profile: "claude-main".into(), harness: "claude".into(), ts: 1, model: "m".into(), project: cwd_b.display().to_string(),
            session_id: "x".into(), input: 1, output: 1, cache_read: 0, cache_write: 0, ttft_ms: None, gen_ms: None }], &Default::default()).unwrap();
        let err = resume_here(&b, &dev, "claude", "claude-main", "s1", None).unwrap_err().to_string();
        assert_eq!(err, "no account claude-main for Claude Code on this computer");
        assert_eq!(list()[0].resumable, Some(json!(err)));
        add_profile(&b, "claude-main", "claude");
        // running on A: A's presence says so
        b.db.with(|c| { c.execute("update peers set presence=? where device_id=?", params![json!({"at": now_ms(), "running": [{"session_id": "s1"}]}).to_string(), dev])?; Ok(()) }).unwrap();
        let err = resume_here(&b, &dev, "claude", "claude-main", "s1", None).unwrap_err().to_string();
        assert_eq!(err, "running on A: wait until it ends");
        assert_eq!(list()[0].resumable, Some(json!(err)));
        b.db.with(|c| { c.execute("update peers set presence=null where device_id=?", [&dev])?; Ok(()) }).unwrap();
        assert_eq!(list()[0].resumable, Some(json!(true)));
        // launched: the terminal record carries hrm run <profile> -- <the tool's args>, in the clone
        let log = t.path().join("terminal.jsonl");
        std::env::set_var("HRM_TERMINAL_LOG", &log);
        let r = resume_here(&b, &dev, "claude", "claude-main", "s1", None).unwrap();
        let rec: Value = serde_json::from_str(std::fs::read_to_string(&log).unwrap().lines().last().unwrap()).unwrap();
        let copy = b.home.join(".claude").join("projects").join(harness::claude::project_dir_name(&cwd_b)).join("s1.jsonl");
        assert_eq!(rec["args"], json!(["run", "claude-main", "--", "--dangerously-skip-permissions", "--resume", copy.display().to_string(), "--fork-session"]));
        assert_eq!(rec["cwd"], json!(cwd_b.display().to_string()));
        assert_eq!(r["cwd"], json!(cwd_b.display().to_string()));
        assert_eq!(b.db.kv_get("forked:claude/claude-main/s1").unwrap().map(|v| serde_json::from_str::<Value>(&v).unwrap()["from"].clone()), Some(json!(dev)));
        // the local copy is listed as this computer's session, continued from A; a second Resume here reuses it
        let local = list().into_iter().find(|s| s.device == b.db.device && s.id == "s1").expect("the copy is a session here");
        assert_eq!(local.continued_from.as_deref(), Some("A"));
        resume_here(&b, &dev, "claude", "claude-main", "s1", None).unwrap();
        assert_eq!(std::fs::read_dir(copy.parent().unwrap()).unwrap().count(), 1);
        // a folder chosen in the dialog wins over the clone the index knows, and one that is not here says so
        let chosen = t.path().join("worktree");
        std::fs::create_dir_all(&chosen).unwrap();
        let r = resume_here(&b, &dev, "claude", "claude-main", "s1", Some(&chosen)).unwrap();
        assert_eq!(r["cwd"], json!(chosen.display().to_string()));
        let rec: Value = serde_json::from_str(std::fs::read_to_string(&log).unwrap().lines().last().unwrap()).unwrap();
        assert_eq!(rec["cwd"], json!(chosen.display().to_string()));
        let gone = t.path().join("not-here");
        assert!(resume_here(&b, &dev, "claude", "claude-main", "s1", Some(&gone)).unwrap_err().to_string().ends_with("is not a folder on this computer"));
        std::env::remove_var("HRM_TERMINAL_LOG");
    }

    #[test]
    fn a_row_whose_names_are_not_plain_names_is_not_fetched_or_materialized() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        // as a version before this check merged it: the account climbs out of its computer's folder, to a file that is there
        let stray = ctx.data.join("transcripts").join("x").join("s1.jsonl");
        for d in [stray.parent().unwrap().to_path_buf(), ctx.data.join("transcripts").join("dev1").join("claude")] { std::fs::create_dir_all(d).unwrap(); }
        std::fs::write(&stray, "{}\n").unwrap();
        ctx.db.with(|c| { tables(c)?; c.execute("insert into transcripts values('dev1', 'claude/../../x/s1', 'transcripts/claude/x/s1.jsonl.zst', 1, 'x', 1, 'projects/p/s1.jsonl', 1)", [])?; Ok(()) }).unwrap();
        assert!(fetch(&ctx, "dev1", "claude", "../../x", "s1").is_err());
        let root = t.path().join("home").join("app");
        std::fs::create_dir_all(&root).unwrap();
        let src = t.path().join("fetched.jsonl");
        std::fs::write(&src, "{}\n").unwrap();
        let fetched = |harness: &str, id: &str, rel: &str| FetchedTranscript { device: "dev".into(), harness: harness.into(), profile: "main".into(), id: id.into(), path: src.clone(), source_rel: rel.into(), bytes: 3, replace: false, _opened: None };
        // Claude Code names the copy by the id
        assert!(harness::claude::Claude.materialize(&ctx, &profile("main", "claude"), &root, &fetched("claude", "../../evil", "")).is_err());
        assert!(!t.path().join("home").join(".claude").join("evil.jsonl").exists());
        // Codex is given the id as an argument, and cuts the date out of the rollout's name
        let rollout = "sessions/2026/11/01/rollout-2026-11-01T10-00-00-cx-1.jsonl";
        assert!(harness::codex::Codex.materialize(&ctx, &profile("main", "codex"), &root, &fetched("codex", "--config=x", rollout)).is_err());
        assert!(harness::codex::Codex.materialize(&ctx, &profile("main", "codex"), &root, &fetched("codex", "cx-1", "sessions/rollout-2026-11-0é.jsonl")).is_err(), "an error, not a panic");
        assert!(harness::codex::Codex.materialize(&ctx, &profile("main", "codex"), &root, &fetched("codex", "cx-1", "sessions/rollout-2026.jsonl")).is_err());
        // Pi and Oh My Pi name the copy as the log was named
        assert!(harness::pi::PI.materialize(&ctx, &profile("main", "pi"), &root, &fetched("pi", "pi-1", "sessions/x/-rf.jsonl")).is_err());
        // and the names the tools do give still work
        assert!(harness::codex::Codex.materialize(&ctx, &profile("main", "codex"), &root, &fetched("codex", "cx-1", rollout)).is_ok());
    }

    #[test]
    fn a_transcript_that_opens_to_more_than_the_limit_is_refused() {
        use std::io::Read;
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let b = computer(t.path(), "B", &shared, true);
        // a few kilobytes as it travels, one byte over the limit once opened
        let mut packed = vec![];
        zstd::stream::copy_encode(std::io::repeat(0).take(MAX_PLAIN_BYTES + 1), &mut packed, 3).unwrap();
        assert!(packed.len() < 100_000);
        let file = "transcripts/claude/work/s1.jsonl.zst";
        let at = shared.join("devices").join("dev1").join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, &packed).unwrap();
        b.db.with(|c| { tables(c)?; c.execute("insert into transcripts values('dev1', 'claude/work/s1', ?, ?, ?, 1, 'projects/p/s1.jsonl', null)", params![file, packed.len() as i64, sha256_hex(&packed)])?; Ok(()) }).unwrap();
        let e = fetch(&b, "dev1", "claude", "work", "s1").unwrap_err();
        assert!(format!("{e:#}").contains(" MB"), "{e:#}");
        assert!(!b.data.join("transcripts").join("dev1").exists(), "nothing of it is kept");
    }

    #[test]
    fn a_session_resumes_with_another_account_of_its_tool_and_carries_what_was_added_since() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let a = computer(t.path(), "A", &shared, false);
        add_profile(&a, "claude-main", "claude");
        let mut reg = a.registry().unwrap();
        reg.add_profile(Profile { main: false, label: Some("Work".into()), ..profile("work", "claude") }).unwrap();
        reg.add_profile(Profile { main: false, ..profile("cx", "codex") }).unwrap();
        a.save_registry(&reg).unwrap();
        let cwd = repo(t.path(), "app");
        let orig = claude_session(&a, "s1", &cwd, "github.com/example/app", 0);
        let before = std::fs::read(&orig).unwrap();
        // another tool, the same account, a folder that is not here: each says so
        assert_eq!(prepare_resume_as(&a, "claude-main", "s1", "cx").unwrap_err().to_string(), "cx is a Codex account: a Claude Code session resumes only with another Claude Code account");
        assert_eq!(prepare_resume_as(&a, "claude-main", "s1", "claude-main").unwrap_err().to_string(), "the session is already claude-main's: resume it as it is");
        assert!(prepare_resume_as_in(&a, "claude-main", "s1", "work", &t.path().join("gone")).unwrap_err().to_string().ends_with("is not a folder on this computer"));
        assert_eq!(prepare_resume_as(&a, "claude-main", "nope", "work").unwrap_err().to_string(), "session not found");
        // copied into work's folder for the session's own folder, resumed as a fork; the original is untouched
        let m = prepare_resume_as(&a, "claude-main", "s1", "work").unwrap();
        let copy = a.home.join(".claude-work").join("projects").join(harness::claude::project_dir_name(&cwd)).join("s1.jsonl");
        assert_eq!(m.launch_args, vec!["--resume".to_string(), copy.display().to_string(), "--fork-session".into()]);
        assert_eq!(m.cwd, cwd);
        assert_eq!(std::fs::read(&copy).unwrap(), before);
        assert_eq!(std::fs::read(&orig).unwrap(), before);
        // the original went on: handed over again, the copy carries the new turn
        let more = format!("{}{}\n", String::from_utf8(before.clone()).unwrap(), json!({"type": "user", "sessionId": "s1", "message": {"role": "user", "content": "and the tests"}}));
        std::fs::write(&orig, &more).unwrap();
        prepare_resume_as(&a, "claude-main", "s1", "work").unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), more);
        // a copy that went its own way is never overwritten
        std::fs::write(&copy, "something else\n").unwrap();
        assert!(prepare_resume_as(&a, "claude-main", "s1", "work").unwrap_err().to_string().contains("already holds another copy of this session"));
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "something else\n");
        std::fs::write(&copy, &more).unwrap();
        // the copy is listed as work's session, continued from the account it came from
        crate::index::refresh_profiles(&a, &a.registry().unwrap(), &["work".to_string()], false, None).unwrap();
        record_account_fork(&a, "claude", "claude-main", "work", "s1").unwrap();
        let mut reg = a.registry().unwrap();
        reg.profiles.iter_mut().find(|p| p.name == "claude-main").unwrap().label = Some("Personal".into());
        a.save_registry(&reg).unwrap();
        let list = crate::service::sessions(&a, &crate::service::SessionFilter { profile: Some("work".into()), ..Default::default() }).unwrap();
        assert_eq!(list.iter().find(|s| s.id == "s1").expect("listed under work").continued_from.as_deref(), Some("account Personal"));
    }

    fn prepare_resume_as_in(ctx: &Ctx, profile: &str, id: &str, as_profile: &str, cwd: &Path) -> Result<Materialized> {
        super::prepare_resume_as(ctx, profile, id, as_profile, Some(cwd))
    }

    fn prepare_resume_as(ctx: &Ctx, profile: &str, id: &str, as_profile: &str) -> Result<Materialized> {
        super::prepare_resume_as(ctx, profile, id, as_profile, None)
    }

    #[test]
    fn place_keeps_a_copy_unless_the_new_one_continues_it() {
        let t = tempfile::tempdir().unwrap();
        let (src, dest) = (t.path().join("src"), t.path().join("d").join("dest"));
        std::fs::write(&src, "ab").unwrap();
        place(&src, &dest, false).unwrap();
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "ab");
        std::fs::write(&src, "abc").unwrap();
        place(&src, &dest, false).unwrap();
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "ab", "resume here keeps its copy");
        place(&src, &dest, true).unwrap();
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "abc");
        std::fs::write(&src, "ab").unwrap();
        place(&src, &dest, true).unwrap();
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "abc", "a copy that has more is kept");
        std::fs::write(&src, "xy").unwrap();
        assert!(place(&src, &dest, true).is_err());
        assert!(!dest.with_extension("hrm-tmp").exists());
    }
}
