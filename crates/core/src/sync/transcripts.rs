//! Transcripts through the folder: on every publish round this computer's changed session files go to
//! `devices/<id>/transcripts/<harness>/<profile>/<session id>.<ext>.zst` with a `transcript` journal entry;
//! the other computers store the entry on merge and fetch the file only when they read or resume the session.

use std::path::Path;
use std::process::Stdio;

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::harness::{self, Harness};
use crate::journal::{record, Entry};
use crate::transcripts::{tables, unpack, CAP_BYTES, MAX_FETCH_BYTES, MAX_PLAIN_BYTES, MAX_TRANSCRIPT_BYTES};
use crate::util::{now_ms, read_capped, sha256_hex};
use crate::Ctx;

/// The source of one session's transcript: its bytes, where the tool keeps it, and a stamp that changes
/// with it (the file's mtime; for OpenCode the session's last activity).
struct Source { bytes: Vec<u8>, ext: &'static str, source_rel: String, stamp: i64 }

/// What this computer would carry for one of its sessions, or None when the tool has nothing to copy.
fn source(ctx: &Ctx, h: &dyn Harness, p: &crate::registry::Profile, meta: &Value, limit: u64) -> Result<Option<Source>> {
    let home = h.home(ctx, p);
    let rel = |path: &Path| path.strip_prefix(&home).unwrap_or(path).display().to_string().replace('\\', "/");
    match h.id() {
        "claude" | "codex" | "pi" | "omp" | "copilot" => {
            let path = Path::new(meta["source_path"].as_str().unwrap_or(""));
            let Some((mtime, len)) = crate::util::file_sig(path) else { return Ok(None) };
            if len > limit { bail!("too big"); }
            let raw = read_capped(std::fs::File::open(path)?, Some(len), limit, "the transcript")?;
            // Codex keeps older rollouts compressed: carried plain, so every copy is zstd of the log itself
            let bytes = if path.extension().is_some_and(|e| e == "zst") {
                let plain = unpack(&raw)?;
                String::from_utf8(plain).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()).into_bytes()
            } else { raw };
            if bytes.len() as u64 > MAX_PLAIN_BYTES { bail!("the decoded transcript is too big"); }
            Ok(Some(Source { bytes, ext: "jsonl", source_rel: rel(path), stamp: mtime }))
        }
        // a session in several files goes as one
        "grok" => {
            let path = Path::new(meta["source_path"].as_str().unwrap_or(""));
            let Some((mtime, len)) = crate::util::file_sig(path) else { return Ok(None) };
            let all = len + h.session_parts(path).iter().filter_map(|f| crate::util::file_sig(f)).map(|(_, l)| l).sum::<u64>();
            if all > limit { bail!("too big"); }
            Ok(Some(Source { bytes: h.session_bytes(path)?, ext: "jsonl", source_rel: rel(path), stamp: mtime }))
        }
        "opencode" => {
            let id = meta["id"].as_str().unwrap_or("");
            let stamp = meta["last_active_at"].as_i64().unwrap_or(0);
            // the export of the installed version: 2.x `session export`, 1.x `export`
            let mut out = None;
            for args in [vec!["session", "export", id], vec!["export", id]] {
                let mut c = h.launch(ctx, p, &args.iter().map(|s| s.to_string()).collect::<Vec<_>>())?.command();
                c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
                #[cfg(windows)]
                { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
                let mut child = c.spawn()?;
                let output = read_capped(child.stdout.take().context("read OpenCode export")?, None, limit, "the OpenCode export");
                if output.is_err() { let _ = child.kill(); }
                let status = child.wait()?;
                let bytes = output?;
                if status.success() && serde_json::from_slice::<Value>(&bytes).is_ok() { out = Some(bytes); break; }
            }
            let Some(bytes) = out else { bail!("opencode export gave no session JSON") };
            Ok(Some(Source { bytes, ext: "json", source_rel: format!("export/{id}.json"), stamp }))
        }
        _ => Ok(None),
    }
}

/// This computer's changed transcripts into the folder, each with its journal entry, then the oldest out
/// when the folder holds more than the cap.
pub fn carry(f: &super::folder::Folder) -> Result<()> { carry_with_cap(f, CAP_BYTES) }

pub fn carry_with_cap(f: &super::folder::Folder, cap: i64) -> Result<()> {
    if !f.ctx.settings.sync_transcripts { return Ok(()); }
    carry_into(f.ctx, &f.root.display().to_string())?;
    carry_to(f.ctx, cap, &|_, file, bytes| f.put(&f.own(file), bytes), &|_, file| Ok(std::fs::remove_file(f.root.join(f.own(file)))?))
}

/// The compressed bytes of one of this computer's own transcripts, as it is carried (the same zstd level, so
/// the sha256 of the journal entry matches while the session is unchanged); for the peer transcript route.
pub fn own_zst(ctx: &Ctx, harness_id: &str, profile: &str, id: &str) -> Result<Vec<u8>> {
    let reg = ctx.registry()?;
    let key = format!("{harness_id}/{profile}/{id}");
    let json: String = ctx.db.with(|c| Ok(c.query_row("select json from sessions where key=? and device=?", [&key, &ctx.db.device], |r| r.get(0))?))?;
    let meta: Value = serde_json::from_str(&json)?;
    let (h, p) = (harness::by_id(harness_id).context("tool")?, reg.profiles.iter().find(|p| p.name == profile).context("account")?);
    let src = source(ctx, h, p, &meta, MAX_FETCH_BYTES)?.context("nothing to carry")?;
    let packed = zstd::encode_all(&src.bytes[..], 3)?;
    if packed.len() as u64 > MAX_FETCH_BYTES { bail!("the compressed transcript is too big"); }
    Ok(packed)
}

/// One of this computer's own transcripts, plain, as a tool on this computer can read it: `(bytes, ext, source_rel)`.
/// For a session resumed with another account (`transcripts::resume_as`); no size cap, nothing leaves the computer.
pub(crate) fn own_plain(ctx: &Ctx, h: &dyn Harness, p: &crate::registry::Profile, meta: &crate::model::SessionMeta) -> Result<(Vec<u8>, &'static str, String)> {
    if h.id() == "grok" {
        let path = Path::new(&meta.source_path);
        return Ok((h.session_bytes(path).with_context(|| format!("read {}", path.display()))?, "jsonl", path.strip_prefix(h.home(ctx, p)).unwrap_or(path).display().to_string().replace('\\', "/")));
    }
    // a log file: read whole, whatever its size (the carry's cap is for the shared folder)
    if matches!(h.id(), "claude" | "codex" | "pi" | "omp" | "copilot") {
        let path = Path::new(&meta.source_path);
        let bytes = if path.extension().map(|e| e == "zst").unwrap_or(false) { harness::parse::read_text(path)?.into_bytes() } else { std::fs::read(path).with_context(|| format!("read {}", path.display()))? };
        let home = h.home(ctx, p);
        return Ok((bytes, "jsonl", path.strip_prefix(&home).unwrap_or(path).display().to_string().replace('\\', "/")));
    }
    let src = source(ctx, h, p, &serde_json::to_value(meta)?, MAX_TRANSCRIPT_BYTES)?.with_context(|| format!("{} keeps no transcript to copy", h.label()))?;
    Ok((src.bytes, src.ext, src.source_rel))
}

/// The place transcripts go to has none of them (any more): the next carry sends each again.
pub(super) fn carry_again(ctx: &Ctx) -> Result<()> {
    ctx.db.with(|c| { tables(c)?; c.execute("delete from transcripts_out where skipped is null", [])?; Ok(()) })
}

/// Another folder or hub than the last carry went to has none of them: each is sent again.
pub(super) fn carry_into(ctx: &Ctx, dest: &str) -> Result<()> {
    const DEST: &str = "transcripts:dest";
    let was = ctx.db.kv_get(DEST)?;
    if was.as_deref() == Some(dest) { return Ok(()); }
    if was.is_some() { carry_again(ctx)?; }
    ctx.db.kv_set(DEST, dest)
}

/// The carry with any destination: `put(key, file, bytes)` stores a compressed transcript, `remove(key, file)` drops
/// one at the cap (`key` is the journal key, `file` the path under this computer's folder).
#[allow(clippy::type_complexity)]
pub fn carry_to(ctx: &Ctx, cap: i64, put: &dyn Fn(&str, &str, &[u8]) -> Result<()>, remove: &dyn Fn(&str, &str) -> Result<()>) -> Result<()> {
    if !ctx.settings.sync_transcripts { return Ok(()); }
    let reg = ctx.registry()?;
    // this computer's sessions as the journal knows them, with what was carried of each
    type Row = (String, String, Option<i64>, Option<String>);
    let rows: Vec<Row> = ctx.db.with(|c| {
        tables(c)?;
        let mut st = c.prepare("select s.key, s.json, t.mtime, t.skipped from sessions s left join transcripts_out t on t.key = s.key where s.device = ? and instr(s.key, '|') = 0")?;
        let v = st.query_map([&ctx.db.device], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })?;
    let (mut n, mut pruned) = (0, 0);
    for (key, json, carried_stamp, _) in rows {
        let meta: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
        let (Some(h), Some(p)) = (harness::by_id(meta["harness"].as_str().unwrap_or("")), reg.profiles.iter().find(|p| p.name == meta["profile"].as_str().unwrap_or(""))) else { continue };
        let (harness_id, profile, id) = (h.id(), p.name.clone(), meta["id"].as_str().unwrap_or("").to_string());
        if id.is_empty() || id.contains(['/', '\\']) { continue; }
        // unchanged since it was carried, skipped or removed at the cap: nothing to do until it changes
        let stamp = match h.id() {
            "opencode" => meta["last_active_at"].as_i64().unwrap_or(0),
            "claude" | "codex" | "pi" | "omp" | "copilot" | "grok" => match crate::util::file_sig(Path::new(meta["source_path"].as_str().unwrap_or(""))) { Some((m, _)) => m, None => continue },
            _ => continue,
        };
        if carried_stamp == Some(stamp) { continue; }
        let src = match source(ctx, h, p, &meta, MAX_TRANSCRIPT_BYTES) {
            Ok(Some(s)) => s,
            Ok(None) => continue,
            Err(e) => {
                let why = format!("{e:#}");
                crate::log::warn(&format!("transcripts: {key} not carried: {why}"));
                ctx.db.with(|c| {
                    c.execute("insert or replace into transcripts_out(key, file, mtime, bytes, sha256, skipped, at) values(?,'',?,0,'',?,?)", params![key, stamp, why, now_ms()])?;
                    record(c, "transcript", &key, &json!({"skipped": why}))?;
                    Ok(())
                })?;
                continue;
            }
        };
        let file = format!("transcripts/{harness_id}/{profile}/{id}.{}.zst", src.ext);
        let packed = zstd::encode_all(&src.bytes[..], 3).context("compress the transcript")?;
        put(&key, &file, &packed)?;
        let data = json!({"file": file, "bytes": packed.len(), "sha256": sha256_hex(&packed), "mtime": src.stamp, "source_rel": src.source_rel});
        ctx.db.with(|c| {
            c.execute("insert or replace into transcripts_out(key, file, mtime, bytes, sha256, skipped, at) values(?,?,?,?,?,null,?)", params![key, file, src.stamp, packed.len() as i64, data["sha256"].as_str(), now_ms()])?;
            record(c, "transcript", &key, &data)?;
            Ok(())
        })?;
        n += 1;
    }
    // the cap: the oldest by mtime go first, never the newest one
    loop {
        let victim: Option<(String, String)> = ctx.db.with(|c| {
            let (total, count): (i64, i64) = c.query_row("select coalesce(sum(bytes), 0), count(*) from transcripts_out where skipped is null", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if total <= cap || count <= 1 { return Ok(None); }
            Ok(c.query_row("select key, file from transcripts_out where skipped is null order by mtime, at, key limit 1", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
        })?;
        let Some((key, file)) = victim else { break };
        if let Err(e) = remove(&key, &file) { crate::log::warn(&format!("transcripts: removing {file}: {e}")); }
        ctx.db.with(|c| {
            // the row stays, marked: the file is not carried again until the session changes
            c.execute("update transcripts_out set skipped='at the cap', bytes=0 where key=?", [&key])?;
            record(c, "tombstone", &format!("transcript/{key}"), &json!({}))?;
            Ok(())
        })?;
        pruned += 1;
    }
    if n > 0 || pruned > 0 { crate::log::info(&format!("transcripts: {n} carried, {pruned} removed at the cap")); }
    Ok(())
}

/// A carried transcript's place under its computer's folder, as every version writes it:
/// `transcripts/<tool>/<account>/<file>`, each part a plain name.
pub(crate) fn safe_rel(file: &str) -> bool {
    let p: Vec<&str> = file.split('/').collect();
    p.len() == 4 && p[0] == "transcripts" && p.iter().all(|s| crate::sync::peer::store::safe_file(s))
}

/// A `transcript` entry of another computer's journal: stored, fetched later when needed. A skipped one
/// (too big there) replaces nothing and removes what was known of it.
pub fn apply(tx: &Connection, device: &str, e: &Entry) -> Result<()> {
    tables(tx)?;
    if !crate::journal::session_key_ok(&e.key) { bail!("transcript entry with names that cannot be used here"); }
    if e.data.get("skipped").is_some() || e.data["file"].as_str().unwrap_or("").is_empty() {
        tx.execute("delete from transcripts where device=? and key=?", [device, &e.key])?;
        return Ok(());
    }
    let file = e.data["file"].as_str().context("transcript file")?;
    if !safe_rel(file) { bail!("transcript entry with a path that cannot be used here"); }
    // the same file again keeps the copy already fetched
    tx.execute("insert into transcripts(device, key, file, bytes, sha256, mtime, source_rel, fetched_at) values(?,?,?,?,?,?,?,null)
        on conflict(device, key) do update set fetched_at=case when file=excluded.file and sha256=excluded.sha256 then fetched_at end,
        file=excluded.file, bytes=excluded.bytes, sha256=excluded.sha256, mtime=excluded.mtime, source_rel=excluded.source_rel",
        params![device, e.key, file, e.data["bytes"].as_i64().unwrap_or(0), e.data["sha256"].as_str().unwrap_or(""), e.data["mtime"].as_i64().unwrap_or(0), e.data["source_rel"].as_str().unwrap_or("")])?;
    Ok(())
}

/// The origin removed a transcript from the folder: the entry goes. shortcut: a fetched copy under
/// `<data>/transcripts` stays as a stray file (the merge has no data folder at hand); clear it when it matters.
pub fn tombstone(tx: &Connection, device: &str, key: &str) -> Result<()> {
    tables(tx)?;
    tx.execute("delete from transcripts where device=? and key=?", [device, key])?;
    Ok(())
}
