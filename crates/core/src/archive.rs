//! The archive: a session of this computer older than `archive_days`, not open anywhere, whose transcript the
//! tool keeps as a file (Claude Code, Codex, Pi, Oh My Pi, Grok), has that file compressed into every enabled archive
//! location (`<sync_folder>/archive/<device_id>/` and a folder of the owner's choice), each copy checked by its
//! sha256, and only then deleted from the tool's folder. The session stays listed with its numbers, readable from
//! the archive; `restore` puts it back where the tool looks, and it resumes from there. Usage rows are never touched.
//! A backup's transcripts come back here too (`restore::run`): a session the tool lost is listed as archived.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::harness;
use crate::model::{SessionMeta, Transcript};
use crate::projects::Resolver;
use crate::registry::Registry;
use crate::util::{now_ms, sha256_hex, walk_files, write_atomic};
use crate::Ctx;

/// What Resume says on an archived session.
pub const REFUSAL: &str = "archived: restore it first, then resume it";

/// The archived sessions, made on first use: the journal key, the session's meta (`source_path` = the first copy),
/// where that copy is and how big.
pub fn tables(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch("create table if not exists archived(key text primary key, harness text not null, profile text not null, id text not null,
        device text not null, json text not null, path text not null, bytes integer not null, at integer not null);
        create index if not exists archived_id on archived(id);")
}

/// The enabled locations: the sync folder's `archive/<device_id>`, then the chosen folder.
pub fn roots(ctx: &Ctx) -> Vec<PathBuf> {
    let s = &ctx.settings;
    let mut v = vec![];
    if s.archive_in_sync_folder && s.sync_mode == "folder" && !s.sync_folder.is_empty() && Path::new(&s.sync_folder).is_dir() {
        v.push(Path::new(&s.sync_folder).join("archive").join(&s.device_id));
    }
    if !s.archive_dir.is_empty() { v.push(PathBuf::from(&s.archive_dir)); }
    v
}

/// A folder or file name from a project name, account or id: nothing a file system refuses.
fn safe(s: &str) -> String {
    let t: String = s.trim().chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '-' } else { c }).collect();
    let t = t.trim_matches(['.', ' ', '-']).to_string();
    if t.is_empty() { "no-folder".into() } else { t }
}

/// `<project name or no-folder>/<YYYY-MM>/<harness>-<profile>-<id>.jsonl.zst` under a root; the month is the
/// session's last activity in this computer's zone.
fn rel_path(s: &SessionMeta) -> PathBuf {
    let month = chrono::DateTime::from_timestamp_millis(s.last_active_at).unwrap_or_default().with_timezone(&chrono::Local).format("%Y-%m").to_string();
    let project = if s.cwd.trim().is_empty() { "no-folder".to_string() } else { safe(&s.project_name) };
    PathBuf::from(project).join(month).join(format!("{}-{}-{}.jsonl.zst", s.harness, safe(&s.profile), safe(&s.id)))
}

/// Tools that keep a transcript as a file the archive can move.
fn archivable(harness: &str) -> bool { matches!(harness, "claude" | "codex" | "pi" | "omp" | "grok") }

/// One session into every root, verified, then out of the tool's folder and into the table. Returns the bytes of a copy.
/// The file's size and time: unchanged between reading it and deleting it, or the tool wrote to it meanwhile.
fn stamp(p: &Path) -> Option<(u64, std::time::SystemTime)> { std::fs::metadata(p).ok().and_then(|m| Some((m.len(), m.modified().ok()?))) }

/// The JSON beside an archived copy: `<harness>-<profile>-<id>.json` for `<...>.jsonl.zst`.
pub fn sidecar(copy: &Path) -> PathBuf {
    let name = copy.file_name().and_then(|n| n.to_str()).unwrap_or("");
    copy.with_file_name(format!("{}.json", name.strip_suffix(".jsonl.zst").unwrap_or(name)))
}

/// The first bytes of a sealed copy or sidecar; `nonce ++ ciphertext` under the ring key follows.
const SEALED: &[u8] = b"HMSEAL1\n";
/// What a sealed copy is bound to: it opens only as an archive copy.
const AAD: &[u8] = b"hrm-archive-copy";

/// What goes into an archive location or a backup: the compressed copy, sealed with the ring key when
/// `archive_seal` is on.
pub(crate) fn seal_copy(ctx: &Ctx, packed: Vec<u8>) -> Result<Vec<u8>> {
    if !ctx.settings.archive_seal { return Ok(packed); }
    seal_with(&crate::sync::hub::ring_key(ctx).context("sealing archive copies needs the ring key")?, &packed)
}

fn seal_with(key: &[u8; 32], packed: &[u8]) -> Result<Vec<u8>> { Ok([SEALED, &crate::sync::hub::seal(key, packed, AAD)?].concat()) }

/// What a copy at `path` is sealed with: the key of an encrypted sync folder it is in, else the ring key when
/// `archive_seal` is on.
fn seal_key(ctx: &Ctx, path: &Path) -> Result<Option<[u8; 32]>> {
    let s = &ctx.settings;
    if s.sync_mode == "folder" && !s.sync_folder.is_empty() && path.starts_with(&s.sync_folder) {
        if let Some(k) = crate::sync::sealed::key(ctx, Path::new(&s.sync_folder))? { return Ok(Some(k)); }
    }
    s.archive_seal.then(|| crate::sync::hub::ring_key(ctx).context("sealing archive copies needs the ring key")).transpose()
}

/// Whether an archive copy or a sidecar is sealed.
pub(crate) fn is_sealed(path: &Path) -> bool {
    if path.extension().is_some_and(|x| x == "json") { return crate::util::read_json(path).is_some_and(|v| v["sealed"].is_string()); }
    let mut b = [0u8; SEALED.len()];
    std::fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).is_ok() && b == SEALED
}

/// Whether a sealed copy or sidecar was sealed with `key`.
pub(crate) fn opens_with(path: &Path, key: &[u8; 32]) -> Result<bool> {
    use base64::Engine;
    let raw = if path.extension().is_some_and(|x| x == "json") {
        base64::engine::general_purpose::STANDARD.decode(crate::util::read_json(path).context("it does not read")?["sealed"].as_str().unwrap_or(""))?
    } else { std::fs::read(path)? };
    Ok(raw.strip_prefix(SEALED).is_some_and(|b| crate::sync::hub::decrypt(key, b, AAD).is_ok()))
}

/// A copy in an encrypted sync folder that is readable, or sealed with an earlier key, sealed where it is with `key`,
/// then its sidecar with the sealed copy's hash; or a sidecar alone. Stopped between the two, the
/// copy still opens to what the sidecar says it was made from.
pub(crate) fn seal_in_place(ctx: &Ctx, path: &Path, key: &[u8; 32]) -> Result<()> {
    if path.extension().is_some_and(|x| x == "json") {
        let copy = path.with_extension("jsonl.zst");
        let mut info = read_sidecar(ctx, path).context("it does not read")?;
        if copy.is_file() {
            // the copy first: a sealed sidecar beside a readable copy would never be looked at again
            if !is_sealed(&copy) { bail!("its copy is not encrypted yet"); }
            let stored = std::fs::read(&copy)?;
            let plain = zstd::decode_all(&unseal_copy(ctx, stored.clone())?[..])?;
            if info["source_sha256"].as_str().is_some_and(|sha| sha256_hex(&plain) != sha) { bail!("its copy is not what was archived"); }
            (info["sha256"], info["bytes"], info["sealed"]) = (json!(sha256_hex(&stored)), json!(stored.len()), json!(true));
        }
        return write_sidecar_with(Some(key), path, &info);
    }
    let stored = std::fs::read(path)?;
    let side = sidecar(path);
    if side.is_file() && read_sidecar(ctx, &side).context("its sidecar does not read")?["sha256"].as_str().is_some_and(|sha| sha256_hex(&stored) != sha) { bail!("it is not what was archived (a partial sync?)"); }
    let raw = unseal_copy(ctx, stored)?;
    // it may be the only copy of the session: the sealed one is read back and opened before it takes its place
    let tmp = path.with_extension("zst.part");
    let done = (|| -> Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        std::io::Write::write_all(&mut f, &seal_with(key, &raw)?)?;
        f.sync_all()?;
        drop(f);
        if unseal_copy(ctx, std::fs::read(&tmp)?)? != raw { bail!("the encrypted copy does not read back as written"); }
        Ok(std::fs::rename(&tmp, path)?)
    })();
    if done.is_err() { let _ = std::fs::remove_file(&tmp); }
    done?;
    if side.is_file() { seal_in_place(ctx, &side, key)?; }
    Ok(())
}

/// A stored copy opened to its compressed bytes: a sealed one with this computer's ring key.
pub(crate) fn unseal_copy(ctx: &Ctx, stored: Vec<u8>) -> Result<Vec<u8>> {
    match stored.strip_prefix(SEALED) {
        None => Ok(stored),
        Some(b) => {
            let now = crate::sync::hub::ring_key(ctx).context("this copy is sealed with the ring key, which this computer does not hold: enter the recovery key on the Computers page")?;
            // sealed before the ring key changed: an earlier one opens it
            crate::sync::hub::decrypt(&now, b, AAD).or_else(|e| crate::sync::hub::ring_keys(ctx).iter().skip(1).find_map(|k| crate::sync::hub::decrypt(k, b, AAD).ok()).ok_or(e)).context("this copy does not open with this computer's ring key")
        }
    }
}

/// A sidecar written as the setting says: plain JSON, or `{"sealed": "<base64 of the sealed JSON>"}`.
pub(crate) fn write_sidecar(ctx: &Ctx, path: &Path, info: &Value) -> Result<()> {
    write_sidecar_with(seal_key(ctx, path)?.as_ref(), path, info)
}

fn write_sidecar_with(key: Option<&[u8; 32]>, path: &Path, info: &Value) -> Result<()> {
    let text = serde_json::to_string_pretty(info)?;
    let Some(key) = key else { return write_atomic(path, text.as_bytes()) };
    use base64::Engine;
    let sealed = seal_with(key, text.as_bytes())?;
    write_atomic(path, serde_json::to_string(&json!({"sealed": base64::engine::general_purpose::STANDARD.encode(sealed)}))?.as_bytes())
}

/// A sidecar read back, opened when sealed; None when it is not there or does not open here.
pub(crate) fn read_sidecar(ctx: &Ctx, path: &Path) -> Option<Value> {
    let v = crate::util::read_json(path)?;
    let Some(b64) = v["sealed"].as_str() else { return Some(v) };
    use base64::Engine;
    let opened = base64::engine::general_purpose::STANDARD.decode(b64).ok()
        .and_then(|b| unseal_copy(ctx, b).map_err(|e| crate::log::warn(&format!("archive: {}: {e:#}", path.display()))).ok())?;
    serde_json::from_slice(&opened).ok()
}

/// A copy already at `out` may be written over only by the same session gone on: its log begins with all the copy
/// holds. Any other file of the same id would take the place of a session whose own file is gone.
fn may_replace(ctx: &Ctx, tool: &dyn harness::Harness, out: &Path, plain: &[u8], source: &str) -> bool {
    if !out.exists() { return true; }
    match open_copy(ctx, out) {
        Ok((held, _)) => tool.goes_on(plain, &held),
        // half written by a run that stopped: only this same file, still here, was being copied
        Err(_) => read_sidecar(ctx, &sidecar(out)).is_none_or(|v| v["original"].as_str() == Some(source)),
    }
}

fn archive_one(ctx: &Ctx, s: &SessionMeta, roots: &[PathBuf]) -> Result<i64> {
    let src = PathBuf::from(&s.source_path);
    let before = stamp(&src).context("the session file is gone")?;
    // Codex keeps older rollouts compressed already: every archive copy is zstd of the log itself, byte for byte,
    // so a restore puts back exactly what the tool wrote
    let tool = harness::by_id(&s.harness).context("tool")?;
    let plain = tool.session_bytes(&src)?;
    let source_sha = sha256_hex(&plain);
    let packed = zstd::encode_all(&plain[..], 3).context("compress the transcript")?;
    if zstd::decode_all(&packed[..]).map(|b| sha256_hex(&b) != source_sha).unwrap_or(true) { bail!("the compressed copy does not open to the session file"); }
    let rel = rel_path(s);
    let mut meta = s.clone();
    meta.archived = true;
    meta.open = false;
    meta.open_elsewhere = false;
    if let Some(root) = roots.iter().find(|r| !may_replace(ctx, tool, &r.join(&rel), &plain, &s.source_path)) { bail!("another session with this id is archived at {}", root.join(&rel).display()); }
    let mut first: Option<(PathBuf, i64)> = None;
    for root in roots {
        let out = root.join(&rel);
        let key = seal_key(ctx, &out)?;
        let stored = match &key { Some(k) => seal_with(k, &packed)?, None => packed.clone() };
        let sha = sha256_hex(&stored);
        write_atomic(&out, &stored)?;
        // read back before anything is deleted: a copy that does not match is not a copy
        if sha256_hex(&std::fs::read(&out)?) != sha { bail!("the copy at {} does not read back as written", out.display()); }
        let info = json!({"session": meta, "sha256": sha, "source_sha256": source_sha, "source_bytes": plain.len(), "bytes": stored.len(), "sealed": key.is_some(), "archived_at": now_ms(),
            "device": ctx.db.device, "device_name": ctx.settings.device_name, "original": s.source_path});
        write_sidecar(ctx, &sidecar(&out), &info)?;
        first.get_or_insert((out, stored.len() as i64));
    }
    let (first, size) = first.context("no archive location")?;
    meta.source_path = first.display().to_string();
    let key = crate::db::session_key(s);
    // the tool wrote to it while it was copied: the copies stay, the file stays, the next run tries again
    if stamp(&src) != Some(before) { bail!("the session changed while it was copied; it stays where it is"); }
    // the row first: once the file is gone, the archive must already know where its copy is
    ctx.db.with(|c| {
        tables(c)?;
        c.execute("insert or replace into archived(key, harness, profile, id, device, json, path, bytes, at) values(?,?,?,?,?,?,?,?,?)",
            params![key, s.harness, s.profile, s.id, ctx.db.device, serde_json::to_string(&meta)?, meta.source_path, size, now_ms()])?;
        Ok(())
    })?;
    if let Err(e) = std::fs::remove_file(&src) {
        // still in the tool's folder: not archived after all, or it would be listed twice
        ctx.db.with(|c| { c.execute("delete from archived where key=?", [&key])?; Ok(()) })?;
        return Err(e).with_context(|| format!("remove {}", src.display()));
    }
    // the copy holds these too; without the log they are no session to the tool
    for f in tool.session_parts(&src) { if let Err(e) = std::fs::remove_file(&f) { crate::log::warn(&format!("archive: remove {}: {e}", f.display())); } }
    // the scan's cache row of the file that is gone
    ctx.db.with(|c| { c.execute("delete from sessions where key=?", [format!("{}|{}|{}", s.harness, s.profile, s.source_path)])?; Ok(()) })?;
    Ok(plain.len() as i64)
}

/// The sessions the step would move: every session of this computer older than `days` by its last activity, or
/// bigger than `archive_big_mb` and idle for a day, not open here or elsewhere, of a tool that keeps transcripts as
/// files, with its project named.
fn due(ctx: &Ctx, days: u32) -> Result<Vec<SessionMeta>> {
    let reg = ctx.registry()?;
    let mut res = Resolver::of(ctx, &reg.projects);
    let cutoff = now_ms() - days as i64 * 86_400_000;
    let (big, idle) = (ctx.settings.archive_big_mb as u64 * 1_048_576, now_ms() - 86_400_000);
    let large = |s: &SessionMeta| big > 0 && s.last_active_at < idle && std::fs::metadata(&s.source_path).map(|m| m.len() >= big).unwrap_or(false);
    let elsewhere = crate::journal::open_elsewhere(&crate::journal::peers(ctx).unwrap_or_default(), now_ms());
    let mut out = vec![];
    for p in reg.profiles.iter().filter(|p| archivable(&p.harness) && !ctx.settings.archive_exclude.contains(&p.name)) {
        let h = harness::of(p);
        let list = match h.sessions(ctx, p, 0) {
            Ok(l) => l,
            Err(e) => { crate::log::warn(&format!("archive: sessions for {}: {e:#}", p.name)); continue; }
        };
        // open: a console names it, or it is among the newest for consoles that name none (as the session list reckons)
        let running = h.running(ctx, p);
        let mut recent: Vec<&SessionMeta> = list.iter().collect();
        recent.sort_by_key(|s| std::cmp::Reverse(s.last_active_at));
        let open: Vec<String> = running.iter().filter_map(|r| r.session_id.clone())
            .chain(recent.iter().take(running.iter().filter(|r| r.session_id.is_none()).count()).map(|s| s.id.clone())).collect();
        // two files of one id: the archive names a session by its id, so both stay where they are
        let mut files: std::collections::HashMap<String, usize> = Default::default();
        for s in &list { *files.entry(s.id.clone()).or_default() += 1; }
        for mut s in list {
            if files.get(&s.id).is_some_and(|n| *n > 1) { continue; }
            if (s.last_active_at >= cutoff && !large(&s)) || s.id.is_empty() || open.contains(&s.id) || elsewhere.contains(&s.id) { continue; }
            let info = res.resolve(&s.cwd);
            s.project_key = info.key;
            s.project_name = info.name;
            out.push(s);
        }
    }
    Ok(out)
}

/// The step: every session `due` moves into the archive. Returns `{archived, bytes}` (the bytes freed in the tools'
/// folders), and `why` when nothing could run.
pub fn run(ctx: &Ctx, days: u32) -> Result<Value> {
    if days == 0 { return Ok(json!({"archived": 0, "bytes": 0, "why": "archiving is off"})); }
    let roots = roots(ctx);
    if roots.is_empty() { return Ok(json!({"archived": 0, "bytes": 0, "why": "no archive location: turn on the sync folder or choose a folder"})); }
    let (mut n, mut bytes, mut failed) = (0usize, 0i64, 0usize);
    for s in due(ctx, days)? {
        match archive_one(ctx, &s, &roots) {
            Ok(b) => { n += 1; bytes += b; }
            Err(e) => { failed += 1; crate::log::warn(&format!("archive: {}/{}/{}: {e:#}", s.harness, s.profile, s.id)); }
        }
    }
    ctx.db.kv_set("archive:last", &json!({"at": now_ms(), "archived": n, "bytes": bytes, "failed": failed}).to_string())?;
    if failed > 0 { let _ = ctx.db.event("warn", "archive", &format!("{failed} {} could not be archived and stay where they are; the log says why.", if failed == 1 { "session" } else { "sessions" })); }
    if n > 0 {
        crate::log::info(&format!("archive: {n} sessions moved ({:.1} MB)", bytes as f64 / 1_048_576.0));
        let _ = ctx.db.event("ok", "archive", &format!("{n} {} older than {days} days moved to the archive.", if n == 1 { "session" } else { "sessions" }));
    }
    Ok(json!({"archived": n, "bytes": bytes, "failed": failed}))
}

/// What the step would move at `days` (when None: the age chosen, even while the archive is off; 30 if none), nothing
/// moved: `{days, sessions, bytes, list: [{profile, harness, id, title, project, last_active_at, bytes}]}`, the
/// list the oldest first and at most 200 long; `bytes` is what the tools' folders would free.
pub fn preview(ctx: &Ctx, days: Option<u32>) -> Result<Value> {
    let days = days.unwrap_or(match (self::days(ctx), ctx.settings.archive_days) { (0, 0) => 30, (0, d) | (d, _) => d });
    let mut list = due(ctx, days)?;
    list.sort_by_key(|s| s.last_active_at);
    let size = |s: &SessionMeta| std::fs::metadata(&s.source_path).map(|m| m.len()).unwrap_or(0);
    let bytes: u64 = list.iter().map(size).sum();
    let rows: Vec<Value> = list.iter().take(200).map(|s| json!({"profile": s.profile, "harness": s.harness, "id": s.id, "title": s.title, "project": s.project_name, "last_active_at": s.last_active_at, "bytes": size(s)})).collect();
    Ok(json!({"days": days, "sessions": list.len(), "bytes": bytes, "list": rows, "on": self::days(ctx) > 0, "has_location": !roots(ctx).is_empty()}))
}

/// Archive now, with the setting's age.
pub fn archive_now(ctx: &Ctx) -> Result<Value> { run(ctx, days(ctx)) }

/// The age the archive works with: the setting's, once the owner turned it on; else 0 (never).
pub fn days(ctx: &Ctx) -> u32 { if ctx.settings.archive_on { ctx.settings.archive_days } else { 0 } }

/// The daily step: once a day while the app runs, with the setting's age; 0 means never. Then the copies past
/// `archive_keep_days` go, once a day too: also those archived by hand while the automatic archive is off.
pub fn daily(ctx: &Ctx) -> Result<()> {
    let last = ctx.db.kv_get("archive:last")?.and_then(|v| serde_json::from_str::<Value>(&v).ok()).and_then(|v| v["at"].as_i64()).unwrap_or(0);
    // a stamp from the future was written while the clock was wrong and says nothing
    const DAY: i64 = 86_400_000;
    if days(ctx) > 0 && !(0..DAY).contains(&(now_ms() - last)) { run(ctx, days(ctx))?; }
    let expired = ctx.db.kv_get("archive:expired")?.and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let since = now_ms() - expired;
    if (0..DAY).contains(&since) { return Ok(()); }
    ctx.db.kv_set("archive:expired", &now_ms().to_string())?;
    // days after the last time, or before it: the app was closed, or the clock is wrong, and what goes now is gone for good
    if !(0..4 * DAY).contains(&since) { return Ok(()); }
    expire(ctx).map(|_| ())
}

/// Retention: this computer's archived sessions archived more than `archive_keep_days` ago (0: kept for good) are
/// deleted for good: every copy Harness Manager wrote of each (in each archive location, or the data folder's copies
/// from a backup), its sidecar and its row. A copy anywhere else is never touched. While a location is out of reach
/// (a drive unplugged) or a copy cannot be removed, the row stays, so the next run goes on with what is left. Returns
/// how many sessions went; each is named in the log, and the count in the events.
pub fn expire(ctx: &Ctx) -> Result<usize> {
    let keep = ctx.settings.archive_keep_days;
    if keep == 0 { return Ok(0); }
    let before = now_ms() - keep as i64 * 86_400_000;
    let rows: Vec<(String, String, String)> = ctx.db.with(|c| {
        tables(c)?;
        let mut st = c.prepare("select key, path, id from archived where device = ? and at < ?")?;
        let v = st.query_map(params![ctx.db.device, before], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })?;
    // every location that is set, also one that is away now, which `roots` leaves out: a copy may be in it
    let s = &ctx.settings;
    let mut rs = roots(ctx);
    if s.archive_in_sync_folder && s.sync_mode == "folder" && !s.sync_folder.is_empty() && !Path::new(&s.sync_folder).is_dir() {
        rs.push(Path::new(&s.sync_folder).join("archive").join(&s.device_id));
    }
    let away: Vec<&str> = [(&s.sync_folder, s.archive_in_sync_folder && s.sync_mode == "folder"), (&s.archive_dir, true)].into_iter()
        .filter(|(d, on)| *on && !d.is_empty() && !Path::new(d).is_dir()).map(|(d, _)| d.as_str()).collect();
    let ours: Vec<PathBuf> = rs.iter().cloned().chain([ctx.data.join("transcripts").join("from-backup")]).collect();
    let mut n = 0;
    for (key, path, id) in rows {
        let copy = PathBuf::from(&path);
        let Some(rel) = ours.iter().find_map(|r| copy.strip_prefix(r).ok().map(Path::to_path_buf)) else {
            crate::log::warn(&format!("archive: {id} is past its keep but its copy {path} is not in an archive location; left as it is"));
            continue;
        };
        let mut left = !away.is_empty();
        for c in rs.iter().map(|r| r.join(&rel)).chain([copy.clone()]) {
            for f in [sidecar(&c), c.clone()] {
                match std::fs::remove_file(&f) {
                    Ok(()) => crate::log::info(&format!("archive: past its keep, removed {}", f.display())),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => { left = true; crate::log::warn(&format!("archive: remove {}: {e}", f.display())); }
                }
            }
        }
        if left {
            crate::log::warn(&format!("archive: {id} is past its keep, but a copy may be left{}; tried again at the next run", if away.is_empty() { String::new() } else { format!(" in {}, which is out of reach", away.join(" and ")) }));
            continue;
        }
        ctx.db.with(|c| { c.execute("delete from archived where key=?", [&key])?; Ok(()) })?;
        n += 1;
    }
    if n > 0 { let _ = ctx.db.event("ok", "archive", &format!("{n} archived {} older than {keep} days deleted for good, as Keep archived sessions says.", if n == 1 { "session" } else { "sessions" })); }
    Ok(n)
}

/// A session of this account and id is in the archive.
pub fn is_archived(ctx: &Ctx, profile: &str, id: &str) -> bool {
    ctx.db.with(|c| { tables(c)?; Ok(c.prepare("select 1 from archived where profile=? and id=?")?.exists([profile, id])?) }).unwrap_or(false)
}

/// The archived copy, through the same parser the tool's own sessions use.
pub fn transcript(ctx: &Ctx, s: &SessionMeta) -> Result<Transcript> {
    let path = Path::new(&s.source_path);
    let stored = std::fs::read(path).with_context(|| format!("read the archived copy {}", path.display()))?;
    let plain = zstd::decode_all(&unseal_copy(ctx, stored)?[..]).context("open the archived copy")?;
    let text = String::from_utf8(plain).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    let mut t = match s.harness.as_str() {
        "claude" => harness::claude::parse_session(&text, &s.profile, path, true),
        "codex" => harness::codex::parse_rollout(&text, &s.profile, path, true),
        "pi" | "omp" => harness::pi::parse_session(&text, &s.harness, &s.profile, path, true),
        "grok" => harness::grok::parse_session(&text, &s.profile, path, true),
        other => bail!("archived sessions are not readable for {other}"),
    };
    t.meta = s.clone();
    Ok(t)
}

/// Why an archived session cannot be put back on this computer; None when it can.
pub fn unrestorable(reg: &Registry, s: &SessionMeta) -> Option<String> {
    if !Path::new(&s.source_path).is_file() { return Some("archived: its copy is not reachable from this computer".into()); }
    match reg.profiles.iter().find(|p| p.name == s.profile) {
        None => Some(format!("archived: there is no account {} here to restore it to", s.profile)),
        Some(p) if p.harness != s.harness => Some(format!("archived: {} is not a {} account here", s.profile, s.harness)),
        _ => None,
    }
}

/// An archived copy opened and checked against its sidecar: the bytes the tool wrote, and where it kept them.
/// A copy without a sidecar (or from before the sidecar held the source's hash) is taken as it opens.
fn open_copy(ctx: &Ctx, copy: &Path) -> Result<(Vec<u8>, String)> {
    let raw = std::fs::read(copy).with_context(|| format!("read the archived copy {}", copy.display()))?;
    let side = read_sidecar(ctx, &sidecar(copy)).unwrap_or(Value::Null);
    if side["sha256"].as_str().is_some_and(|sha| sha256_hex(&raw) != sha) { bail!("the archived copy at {} is not what was archived (a partial sync?)", copy.display()); }
    let plain = zstd::decode_all(&unseal_copy(ctx, raw)?[..]).context("open the archived copy")?;
    if side["source_sha256"].as_str().is_some_and(|sha| sha256_hex(&plain) != sha) { bail!("the archived copy at {} does not open to the session that was archived", copy.display()); }
    Ok((plain, side["original"].as_str().unwrap_or("").to_string()))
}

/// Restore: an archived session's copy goes back where its tool looks for it, in its own account, opened in `cwd`
/// (the session's own folder when None). A file already there is kept, never overwritten. The archive's copies
/// stay; their sidecars are marked restored so a restore from the folder does not list the session as archived
/// again. With `resume`, a terminal opens on it. Returns `{ok, cwd, args, note}`.
pub fn restore(ctx: &Ctx, profile: &str, id: &str, cwd: Option<&Path>, resume: bool) -> Result<Value> {
    let reg = ctx.registry()?;
    let row: Option<(String, String)> = ctx.db.with(|c| {
        tables(c)?;
        Ok(c.query_row("select key, json from archived where profile=? and id=? order by at desc limit 1", [profile, id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    })?;
    let (key, json) = row.with_context(|| format!("no archived session {id} of {profile}"))?;
    let s: SessionMeta = serde_json::from_str(&json).context("the archived row")?;
    if let Some(why) = unrestorable(&reg, &s) { bail!("{why}"); }
    let p = reg.get(profile)?;
    let h = harness::of(p);
    let root = match cwd {
        Some(c) if c.is_dir() => c.to_path_buf(),
        Some(c) => bail!("{} is not a folder on this computer", c.display()),
        None => Some(PathBuf::from(&s.cwd)).filter(|c| !s.cwd.is_empty() && c.is_dir()).with_context(|| format!("the session's folder {} is not here any more: choose a folder", s.cwd))?,
    };
    let copy = PathBuf::from(&s.source_path);
    let (plain, original) = open_copy(ctx, &copy)?;
    // the tools take only the file's name from where it was (Codex's dated rollout name, Pi's log name)
    let original = if original.is_empty() { format!("{}.jsonl", s.id) } else { original.replace('\\', "/") };
    let tmp = ctx.data.join("transcripts").join("restored").join(h.id()).join(safe(profile)).join(format!("{}.jsonl", safe(id)));
    write_atomic(&tmp, &plain)?;
    let t = crate::transcripts::FetchedTranscript { device: ctx.db.device.clone(), harness: h.id().into(), profile: profile.into(), id: id.into(), path: tmp.clone(),
        source_rel: original, bytes: plain.len() as u64, replace: false };
    let placed = h.materialize(ctx, p, &root, &t);
    let _ = std::fs::remove_file(&tmp);
    let m = placed?;
    ctx.db.with(|c| { c.execute("delete from archived where key=?", [&key])?; Ok(()) })?;
    mark_restored(ctx, &copy);
    if let Err(e) = crate::index::refresh_profiles(ctx, &reg, &[profile.to_string()], false, None) { crate::log::warn(&format!("index after restore: {e:#}")); }
    crate::log::info(&format!("archive: {}/{profile}/{id} restored", h.id()));
    let _ = ctx.db.event("ok", "archive", &format!("Session {id} of {profile} restored from the archive."));
    if resume { crate::service::start(ctx, profile, Some(m.cwd.clone()), &m.launch_args)?; }
    Ok(json!({"ok": true, "cwd": m.cwd, "args": m.launch_args, "note": m.note}))
}

/// Every copy of one archived session (the same place under each root) has its sidecar say it was restored.
fn mark_restored(ctx: &Ctx, copy: &Path) {
    let rs = roots(ctx);
    let rel = rs.iter().find_map(|r| copy.strip_prefix(r).ok().map(Path::to_path_buf));
    let copies: Vec<PathBuf> = match rel { Some(rel) => rs.iter().map(|r| r.join(&rel)).collect(), None => vec![copy.to_path_buf()] };
    for c in copies {
        let side = sidecar(&c);
        let Some(mut v) = read_sidecar(ctx, &side) else { continue };
        v["restored_at"] = json!(now_ms());
        if let Err(e) = write_sidecar(ctx, &side, &v) { crate::log::warn(&format!("archive: mark {} restored: {e:#}", side.display())); }
    }
}

/// Claude Code deletes transcripts older than `cleanupPeriodDays` (30 unless the account's settings.json says
/// otherwise) when it starts. Per Claude account whose sessions nothing here copies before that happens:
/// `[{profile, keeps_days, why}]`. Covered: the archive on, with a location, at an age below the tool's; or
/// automatic backups with transcripts, made more often than the tool deletes.
pub fn cleanup_risks(ctx: &Ctx) -> Vec<Value> {
    let Ok(reg) = ctx.registry() else { return vec![] };
    let s = &ctx.settings;
    let (age, has_root) = (days(ctx) as u64, !roots(ctx).is_empty());
    // a left-out account is the owner's choice: nothing to warn about
    reg.profiles.iter().filter(|p| p.harness == "claude" && !s.archive_exclude.contains(&p.name)).filter_map(|p| {
        let keeps = crate::util::read_json(&harness::of(p).home(ctx, p).join("settings.json")).and_then(|v| v["cleanupPeriodDays"].as_u64()).unwrap_or(30);
        let backed_up = s.backup_transcripts && s.backup_hours > 0 && (s.backup_hours as u64) < keeps * 24;
        if backed_up || (age > 0 && has_root && age < keeps) { return None; }
        let why = if age == 0 { "the archive is off and backups do not include transcripts".to_string() }
            else if !has_root { "the archive has no location".to_string() }
            else { format!("the archive waits {age} days, and Claude Code deletes after {keeps}") };
        Some(json!({"profile": p.name, "keeps_days": keeps, "why": why}))
    }).collect()
}

/// `{days, archived, bytes, last: {at, archived, bytes} | null, locations: [{path, kind, sessions, bytes}], cleanup: [..], times: [ms]}`:
/// each location counted from its files, so both say what they hold; `times` is when each session `expire` looks at was archived.
pub fn status(ctx: &Ctx) -> Result<Value> {
    let last = ctx.db.kv_get("archive:last")?.and_then(|v| serde_json::from_str::<Value>(&v).ok()).unwrap_or(Value::Null);
    let (n, bytes): (i64, i64) = ctx.db.with(|c| { tables(c)?; Ok(c.query_row("select count(*), coalesce(sum(bytes), 0) from archived", [], |r| Ok((r.get(0)?, r.get(1)?)))?) })?;
    let times: Vec<i64> = ctx.db.with(|c| Ok(c.prepare("select at from archived where device = ?")?.query_map([&ctx.db.device], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?))?;
    let s = &ctx.settings;
    let sync = (s.sync_mode == "folder" && !s.sync_folder.is_empty()).then(|| Path::new(&s.sync_folder).join("archive").join(&s.device_id));
    let locations: Vec<Value> = [(sync, "sync_folder", s.archive_in_sync_folder), ((!s.archive_dir.is_empty()).then(|| PathBuf::from(&s.archive_dir)), "folder", true)].into_iter()
        .filter_map(|(p, kind, on)| {
            let p = p?;
            let mut files = vec![];
            walk_files(&p, &|f| f.extension().map(|e| e == "zst").unwrap_or(false), &mut files);
            let bytes: u64 = files.iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum();
            Some(json!({"path": p, "kind": kind, "on": on, "sessions": files.len(), "bytes": bytes}))
        }).collect();
    Ok(json!({"days": days(ctx), "archived": n, "bytes": bytes, "last": last, "locations": locations, "cleanup": cleanup_risks(ctx), "ring": crate::sync::hub::has_ring(ctx), "times": times}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{Kind, Profile};

    fn profile(name: &str, harness: &str) -> Profile {
        Profile { name: name.into(), label: None, harness: harness.into(), kind: Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }
    }

    /// A Claude Code session file in the main home, last active at `stamp`.
    fn claude_session(ctx: &Ctx, id: &str, cwd: &Path, stamp: &str) -> PathBuf {
        let f = ctx.home.join(".claude").join("projects").join(harness::claude::project_dir_name(cwd)).join(format!("{id}.jsonl"));
        let lines = [json!({"type": "user", "sessionId": id, "cwd": cwd, "timestamp": stamp, "message": {"role": "user", "content": format!("fix the build in {id}")}}),
            json!({"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": stamp, "message": {"id": format!("m-{id}"), "model": "claude-opus-5-5", "usage": {"input_tokens": 10, "output_tokens": 5}, "content": [{"type": "text", "text": "done"}]}})];
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        f
    }

    #[test]
    fn the_archive_moves_only_old_closed_sessions_into_both_locations_keeps_them_listed_and_readable_and_respects_never() {
        let t = tempfile::tempdir().unwrap();
        let (shared, chosen) = (t.path().join("shared"), t.path().join("chosen"));
        std::fs::create_dir_all(&shared).unwrap();
        let mut ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        ctx.settings.sync_mode = "folder".into();
        ctx.settings.sync_folder = shared.display().to_string();
        ctx.settings.archive_dir = chosen.display().to_string();
        ctx.settings.archive_days = 0;
        ctx.save_settings().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let mut reg = ctx.registry().unwrap();
        reg.add_profile(profile("claude-main", "claude")).unwrap();
        ctx.save_registry(&reg).unwrap();
        let cwd = t.path().join("app");
        std::fs::create_dir_all(&cwd).unwrap();
        let old = claude_session(&ctx, "old", &cwd, "2026-01-10T10:00:00.000Z");
        let fresh = claude_session(&ctx, "fresh", &cwd, &chrono::Utc::now().to_rfc3339());
        // never: nothing moves
        assert_eq!(archive_now(&ctx).unwrap()["archived"], 0);
        assert!(old.exists() && fresh.exists());
        // 30 days: the old one goes, the fresh one stays
        let r = run(&ctx, 30).unwrap();
        assert_eq!(r["archived"], 1, "{r}");
        assert!(!old.exists() && fresh.exists());
        let rel = Path::new("app").join("2026-01").join("claude-claude-main-old.jsonl.zst");
        let (a, b) = (shared.join("archive").join(&ctx.settings.device_id).join(&rel), chosen.join(&rel));
        assert!(a.is_file() && b.is_file(), "both locations hold the copy");
        assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
        assert!(a.with_file_name("claude-claude-main-old.json").is_file(), "the meta sits beside it");
        assert!(zstd::decode_all(&std::fs::read(&a).unwrap()[..]).unwrap().starts_with(b"{\"type\":\"user\""));
        // listed, archived, with its numbers; readable; not resumable
        let list = crate::service::sessions(&ctx, &Default::default()).unwrap();
        let s = list.iter().find(|s| s.id == "old").expect("still listed");
        assert!(s.archived && s.prompts == 1 && s.source_path == a.display().to_string(), "{s:?}");
        assert!(!list.iter().find(|s| s.id == "fresh").unwrap().archived);
        let tr = crate::service::transcript(&ctx, "claude-main", "old").unwrap();
        assert_eq!((tr.turns.len(), tr.turns[0].prompt.as_str(), tr.meta.archived), (1, "fix the build in old", true));
        assert_eq!(crate::service::resume(&ctx, "claude-main", "old", None).unwrap_err().to_string(), REFUSAL);
        let st = status(&ctx).unwrap();
        assert_eq!((st["archived"].as_i64(), st["locations"][0]["sessions"].as_i64(), st["locations"][1]["sessions"].as_i64()), (Some(1), Some(1), Some(1)), "{st}");
        assert!(st["times"].as_array().is_some_and(|v| v.len() == 1 && now_ms() - v[0].as_i64().unwrap() < 600_000), "when it was archived: {st}");
        // again: nothing more to move
        assert_eq!(run(&ctx, 30).unwrap()["archived"], 0);
    }

    /// A temp computer with one Claude account and a project folder.
    fn setup(t: &Path) -> (Ctx, PathBuf) {
        let ctx = Ctx::open_at(&t.join("data"), &t.join("home")).unwrap();
        let mut reg = ctx.registry().unwrap();
        reg.add_profile(profile("claude-main", "claude")).unwrap();
        ctx.save_registry(&reg).unwrap();
        let cwd = t.join("app");
        std::fs::create_dir_all(&cwd).unwrap();
        (ctx, cwd)
    }

    #[test]
    fn two_files_of_one_session_id_never_share_a_copy_and_a_session_gone_on_replaces_its_own() {
        let t = tempfile::tempdir().unwrap();
        let mut ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        ctx.settings.archive_dir = t.path().join("arch").display().to_string();
        let mut reg = ctx.registry().unwrap();
        reg.add_profile(profile("claude-main", "claude")).unwrap();
        ctx.save_registry(&reg).unwrap();
        // two folders of one name, as two worktrees are, each with a file of the same id
        let (one, two) = (t.path().join("a").join("app"), t.path().join("b").join("app"));
        for d in [&one, &two] { std::fs::create_dir_all(d).unwrap(); }
        let f1 = claude_session(&ctx, "same", &one, "2026-01-10T10:00:00.000Z");
        let f2 = claude_session(&ctx, "same", &two, "2026-01-11T10:00:00.000Z");
        let text1 = std::fs::read(&f1).unwrap();
        assert_eq!(run(&ctx, 30).unwrap()["archived"], 0, "both stay while there are two");
        assert!(f1.exists() && f2.exists());
        // another appears in a third folder after the first was archived: its copy would take the first one's place
        std::fs::remove_file(&f2).unwrap();
        assert_eq!(run(&ctx, 30).unwrap()["archived"], 1);
        let three = t.path().join("c").join("app");
        std::fs::create_dir_all(&three).unwrap();
        let f3 = claude_session(&ctx, "same", &three, "2026-01-11T10:00:00.000Z");
        let r = run(&ctx, 30).unwrap();
        assert_eq!((r["archived"].as_i64(), r["failed"].as_i64()), (Some(0), Some(1)), "{r}");
        assert!(f3.exists(), "it stays where it is");
        let copy = t.path().join("arch").join("app").join("2026-01").join("claude-claude-main-same.jsonl.zst");
        assert_eq!(open_copy(&ctx, &copy).unwrap().0, text1, "the first copy is untouched");
        // the first session itself, restored and gone on, is archived over its older copy
        std::fs::remove_file(&f3).unwrap();
        let on = [&text1[..], b"{\"type\":\"user\"}\n"].concat();
        std::fs::write(&f1, &on).unwrap();
        assert_eq!(run(&ctx, 30).unwrap()["archived"], 1);
        assert_eq!(open_copy(&ctx, &copy).unwrap().0, on);
    }

    #[test]
    fn the_archive_waits_for_the_owner_to_turn_it_on_and_choosing_an_age_does() {
        let t = tempfile::tempdir().unwrap();
        let (mut ctx, cwd) = setup(t.path());
        ctx.settings.archive_dir = t.path().join("chosen").display().to_string();
        ctx.save_settings().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let old = claude_session(&ctx, "old", &cwd, "2026-01-10T10:00:00.000Z");
        // the default age is 30 days, but nobody chose it: nothing is deleted
        assert_eq!((ctx.settings.archive_days, ctx.settings.archive_on), (30, false));
        assert_eq!(archive_now(&ctx).unwrap()["archived"], 0);
        assert!(old.exists());
        // the preview says what an age would move, and moves nothing
        let p = preview(&ctx, None).unwrap();
        assert_eq!((p["days"].as_u64(), p["sessions"].as_u64(), p["on"].as_bool(), p["list"][0]["id"].as_str()), (Some(30), Some(1), Some(false), Some("old")), "{p}");
        assert_eq!(p["bytes"].as_u64(), Some(std::fs::metadata(&old).unwrap().len()));
        assert!(old.exists());
        // a left-out account: nothing of it would move, and a backup leaves its transcripts out
        let ctx = crate::service::settings_set(&ctx, "archive_exclude", json!(["claude-main"])).unwrap();
        assert_eq!(preview(&ctx, None).unwrap()["sessions"], 0);
        assert!(cleanup_risks(&ctx).is_empty(), "the owner's choice: no warning");
        let (b, _) = crate::backup::create_now(&ctx, None, Some(true)).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(crate::backup::dir(&ctx).join(&b.name)).unwrap()).unwrap();
        assert!(!z.file_names().flatten().any(|n| n.starts_with("transcripts/")));
        assert!(z.by_name("history/sessions.jsonl").is_ok());
        let ctx = crate::service::settings_set(&ctx, "archive_exclude", json!([])).unwrap();
        let ctx = crate::service::settings_set(&ctx, "archive_days", json!(30)).unwrap();
        assert!(ctx.settings.archive_on);
        assert_eq!(archive_now(&ctx).unwrap()["archived"], 1);
        assert!(!old.exists());
        let ctx = crate::service::settings_set(&ctx, "archive_days", json!(0)).unwrap();
        assert!(!ctx.settings.archive_on);
    }

    #[test]
    fn an_archived_session_is_restored_byte_for_byte_where_the_tool_looks_and_resumes_as_usual() {
        let t = tempfile::tempdir().unwrap();
        let (mut ctx, cwd) = setup(t.path());
        ctx.settings.archive_dir = t.path().join("chosen").display().to_string();
        ctx.save_settings().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let file = claude_session(&ctx, "old", &cwd, "2026-01-10T10:00:00.000Z");
        // a byte that is not UTF-8 in a tool output: the copy keeps it as it is
        let mut original = std::fs::read(&file).unwrap();
        original.extend_from_slice(b"{\"type\":\"system\",\"timestamp\":\"2026-01-10T10:00:01.000Z\",\"content\":\"\xff\xfe raw\"}\n");
        std::fs::write(&file, &original).unwrap();
        assert_eq!(run(&ctx, 30).unwrap()["archived"], 1);
        assert!(!file.exists());
        let s = crate::service::sessions(&ctx, &Default::default()).unwrap().into_iter().find(|s| s.id == "old").unwrap();
        assert!(s.archived && s.resumable.is_none(), "restorable: {s:?}");
        let copy = PathBuf::from(&s.source_path);
        let side = crate::util::read_json(&sidecar(&copy)).unwrap();
        assert_eq!(side["source_sha256"].as_str().unwrap(), sha256_hex(&original));
        // a copy that does not match its sidecar is refused, and nothing changes
        let good = std::fs::read(&copy).unwrap();
        std::fs::write(&copy, zstd::encode_all(&b"{}\n"[..], 3).unwrap()).unwrap();
        assert!(restore(&ctx, "claude-main", "old", None, false).unwrap_err().to_string().contains("not what was archived"));
        assert!(is_archived(&ctx, "claude-main", "old") && !file.exists());
        std::fs::write(&copy, &good).unwrap();
        let r = restore(&ctx, "claude-main", "old", None, false).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), original, "back where it was, byte for byte: {r}");
        assert!(!is_archived(&ctx, "claude-main", "old"));
        assert!(copy.is_file(), "the archive keeps its copy");
        assert!(crate::util::read_json(&sidecar(&copy)).unwrap()["restored_at"].as_i64().is_some());
        let s = crate::service::sessions(&ctx, &Default::default()).unwrap().into_iter().find(|s| s.id == "old").unwrap();
        assert!(!s.archived && s.source_path == file.display().to_string(), "{s:?}");
        // restoring again: nothing archived any more
        assert!(restore(&ctx, "claude-main", "old", None, false).is_err());
        // archived again later, the newer copy replaces it and the session is archived once more
        assert_eq!(run(&ctx, 30).unwrap()["archived"], 1);
        assert!(is_archived(&ctx, "claude-main", "old"));
    }

    #[test]
    fn a_claude_account_is_flagged_while_nothing_copies_its_sessions_before_claude_code_deletes_them() {
        let t = tempfile::tempdir().unwrap();
        let (ctx, _) = setup(t.path());
        let why = |ctx: &Ctx| cleanup_risks(ctx).first().map(|r| (r["keeps_days"].as_u64().unwrap(), r["why"].as_str().unwrap().to_string()));
        // the defaults: archive off, backups without transcripts
        assert_eq!(why(&ctx).unwrap().0, 30);
        assert!(why(&ctx).unwrap().1.contains("archive is off"));
        let ctx = crate::service::settings_set(&ctx, "archive_dir", json!(t.path().join("chosen").display().to_string())).unwrap();
        let ctx = crate::service::settings_set(&ctx, "archive_days", json!(30)).unwrap();
        assert!(why(&ctx).unwrap().1.contains("waits 30 days"), "the same age as the tool's is too late");
        let ctx = crate::service::settings_set(&ctx, "archive_days", json!(14)).unwrap();
        assert_eq!(why(&ctx), None);
        // the account keeps only a week: 14 days is too late again
        let settings = ctx.home.join(".claude").join("settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"cleanupPeriodDays": 7}"#).unwrap();
        assert_eq!(why(&ctx).unwrap().0, 7);
        // daily backups with transcripts cover it whatever the archive does
        let ctx = crate::service::settings_set(&ctx, "backup_transcripts", json!(true)).unwrap();
        assert_eq!(why(&ctx), None);
        assert_eq!(status(&ctx).unwrap()["cleanup"], json!([]));
    }

    #[test]
    fn a_session_the_tool_lost_comes_back_from_a_backup_with_its_transcript_and_restores() {
        let t = tempfile::tempdir().unwrap();
        let (ctx, cwd) = setup(t.path());
        let file = claude_session(&ctx, "lost", &cwd, &chrono::Utc::now().to_rfc3339());
        let kept = claude_session(&ctx, "kept", &cwd, &chrono::Utc::now().to_rfc3339());
        let original = std::fs::read(&file).unwrap();
        assert_eq!(crate::service::sessions(&ctx, &Default::default()).unwrap().len(), 2);
        let (b, with) = crate::backup::create_now(&ctx, None, Some(true)).unwrap();
        assert!(with);
        // the tool deletes it (Claude Code's cleanupPeriodDays, say)
        std::fs::remove_file(&file).unwrap();
        let r = crate::restore::run(&ctx, &crate::restore::Source::Zip(crate::backup::dir(&ctx).join(&b.name)), false).unwrap();
        assert_eq!(r["transcripts"], 1, "only the lost one comes back: {r}");
        let list = crate::service::sessions(&ctx, &Default::default()).unwrap();
        let lost = list.iter().find(|s| s.id == "lost").expect("listed");
        assert!(lost.archived && lost.resumable.is_none(), "{lost:?}");
        assert!(!list.iter().find(|s| s.id == "kept").unwrap().archived);
        assert_eq!(list.iter().filter(|s| s.id == "lost").count(), 1, "listed once");
        let tr = crate::service::transcript(&ctx, "claude-main", "lost").unwrap();
        assert_eq!(tr.turns[0].prompt, "fix the build in lost");
        restore(&ctx, "claude-main", "lost", None, false).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), original);
        assert!(kept.is_file());
        // a second restore of the same zip adds nothing: the session is in the tool again
        let r = crate::restore::run(&ctx, &crate::restore::Source::Zip(crate::backup::dir(&ctx).join(&b.name)), false).unwrap();
        assert_eq!(r["transcripts"], 0, "{r}");
    }

    /// A temp computer with the archive on at `days` into a chosen folder.
    fn archiving(t: &Path, days: u32) -> (Ctx, PathBuf, PathBuf) {
        let (ctx, cwd) = setup(t);
        let chosen = t.join("chosen");
        let ctx = crate::service::settings_set(&ctx, "archive_dir", json!(chosen.display().to_string())).unwrap();
        let ctx = crate::service::settings_set(&ctx, "archive_days", json!(days)).unwrap();
        (ctx, cwd, chosen)
    }

    #[test]
    fn a_big_session_idle_for_a_day_is_archived_before_its_age_and_a_small_one_is_not() {
        let t = tempfile::tempdir().unwrap();
        let (ctx, cwd, _) = archiving(t.path(), 30);
        let two_days = (chrono::Utc::now() - chrono::Duration::days(2)).to_rfc3339();
        let big = claude_session(&ctx, "big", &cwd, &two_days);
        let small = claude_session(&ctx, "small", &cwd, &two_days);
        let today = claude_session(&ctx, "today", &cwd, &chrono::Utc::now().to_rfc3339());
        // over a megabyte of tool output in the big one and the one of today
        for f in [&big, &today] {
            let mut text = std::fs::read_to_string(f).unwrap();
            text.push_str(&format!("{}\n", json!({"type": "system", "timestamp": two_days, "content": "x".repeat(1_200_000)})));
            std::fs::write(f, text).unwrap();
        }
        assert_eq!(archive_now(&ctx).unwrap()["archived"], 0, "nothing is 30 days old");
        let ctx = crate::service::settings_set(&ctx, "archive_big_mb", json!(1)).unwrap();
        let p = preview(&ctx, None).unwrap();
        assert_eq!(p["list"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect::<Vec<_>>(), ["big"], "{p}");
        assert_eq!(archive_now(&ctx).unwrap()["archived"], 1);
        assert!(!big.exists() && small.exists() && today.exists(), "the big idle one only; today's is still in use");
    }

    #[test]
    fn retention_deletes_only_this_computers_copies_past_their_keep_from_the_archive_locations() {
        let t = tempfile::tempdir().unwrap();
        let (ctx, cwd, chosen) = archiving(t.path(), 30);
        claude_session(&ctx, "old", &cwd, "2026-01-10T10:00:00.000Z");
        claude_session(&ctx, "older", &cwd, "2026-01-09T10:00:00.000Z");
        assert_eq!(archive_now(&ctx).unwrap()["archived"], 2);
        assert_eq!(expire(&ctx).unwrap(), 0, "kept for good by default");
        let ctx = crate::service::settings_set(&ctx, "archive_keep_days", json!(90)).unwrap();
        // one was archived 100 days ago, the other now; a third row is another computer's
        ctx.db.with(|c| {
            c.execute("update archived set at = ? where id = 'older'", [now_ms() - 100 * 86_400_000])?;
            c.execute("insert into archived values('claude/claude-main/far', 'claude', 'claude-main', 'far', 'another-computer', '{}', 'X:\\\\far.jsonl.zst', 1, 0)", [])?;
            Ok(())
        }).unwrap();
        let copy = |id: &str| { let mut f = vec![]; walk_files(&chosen, &|p| p.to_string_lossy().contains(&format!("-{id}.")), &mut f); f.len() };
        assert_eq!((copy("older"), copy("old")), (2, 2), "a copy and its sidecar each");
        // the daily step deletes them also while the automatic archive is set to Never
        let ctx = crate::service::settings_set(&ctx, "archive_days", json!(0)).unwrap();
        // not when the clock jumped since the last time: it is looked at again the next day
        for days in [-300, 300] {
            ctx.db.kv_set("archive:expired", &(now_ms() - days * 86_400_000).to_string()).unwrap();
            daily(&ctx).unwrap();
            daily(&ctx).unwrap();
            assert_eq!((copy("older"), copy("old")), (2, 2), "{days}");
        }
        ctx.db.kv_set("archive:expired", &(now_ms() - 86_400_000).to_string()).unwrap();
        daily(&ctx).unwrap();
        assert_eq!((copy("older"), copy("old")), (0, 2));
        assert!(!is_archived(&ctx, "claude-main", "older") && is_archived(&ctx, "claude-main", "old") && is_archived(&ctx, "claude-main", "far"));
    }

    #[test]
    fn retention_keeps_after_a_copy_it_could_not_reach_until_it_is_gone_too() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (mut ctx, cwd, chosen) = archiving(t.path(), 30);
        ctx.settings.sync_mode = "folder".into();
        ctx.settings.sync_folder = shared.display().to_string();
        ctx.settings.archive_keep_days = 90;
        ctx.save_settings().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let copies = |d: &Path| { let mut f = vec![]; walk_files(d, &|_| true, &mut f); f.len() };
        let archived = |id: &str, stamp: &str| {
            claude_session(&ctx, id, &cwd, stamp);
            assert_eq!(archive_now(&ctx).unwrap()["archived"], 1);
            ctx.db.with(|c| Ok(c.execute("update archived set at = ?", [now_ms() - 100 * 86_400_000])?)).unwrap();
            assert_eq!((copies(&shared.join("archive")), copies(&chosen)), (2, 2));
        };
        // each location in turn is away: a drive that is unplugged, a sync folder that is not mounted
        for (id, stamp, root) in [("one", "2026-01-10T10:00:00.000Z", &chosen), ("two", "2026-01-11T10:00:00.000Z", &shared)] {
            archived(id, stamp);
            let away = t.path().join("away");
            std::fs::rename(root, &away).unwrap();
            assert_eq!(expire(&ctx).unwrap(), 0, "{id}: not deleted for good yet");
            assert!(is_archived(&ctx, "claude-main", id), "{id}: known, so the next run goes on");
            assert_eq!(copies(if root == &chosen { &shared } else { &chosen }), 0, "{id}: the copy in reach is gone");
            std::fs::rename(&away, root).unwrap();
            assert_eq!(expire(&ctx).unwrap(), 1, "{id}");
            assert!(!is_archived(&ctx, "claude-main", id) && copies(root) == 0, "{id}");
        }
    }

    #[test]
    fn sealed_copies_hold_nothing_readable_and_still_list_read_restore_and_come_back_from_a_backup() {
        // the ring key goes into the credential store: under the tests' prefix, as every test that writes there sets it
        // (one that sets it while this runs would otherwise move this test's key away mid-way)
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let t = tempfile::tempdir().unwrap();
        let (ctx, cwd, chosen) = archiving(t.path(), 30);
        assert!(!crate::sync::hub::has_ring(&ctx));
        let ctx = crate::service::settings_set(&ctx, "archive_seal", json!(true)).unwrap();
        assert!(crate::sync::hub::has_ring(&ctx), "turning it on made a ring key");
        let file = claude_session(&ctx, "old", &cwd, "2026-01-10T10:00:00.000Z");
        let original = std::fs::read(&file).unwrap();
        assert_eq!(archive_now(&ctx).unwrap()["archived"], 1);
        let mut files = vec![];
        walk_files(&chosen, &|_| true, &mut files);
        assert_eq!(files.len(), 2);
        for f in &files {
            let b = std::fs::read(f).unwrap();
            assert!(!String::from_utf8_lossy(&b).contains("fix the build"), "{} holds the prompt in the clear", f.display());
        }
        let copy = files.iter().find(|f| f.to_string_lossy().ends_with(".zst")).unwrap();
        assert!(std::fs::read(copy).unwrap().starts_with(SEALED));
        // listed, readable, restorable with the key
        let tr = crate::service::transcript(&ctx, "claude-main", "old").unwrap();
        assert_eq!(tr.turns[0].prompt, "fix the build in old");
        // and still after the ring key changed (a hub started over)
        let first = crate::sync::hub::ring_show(&ctx).unwrap();
        crate::sync::hub::ring_make(&ctx).unwrap();
        assert_eq!(crate::service::transcript(&ctx, "claude-main", "old").unwrap().turns[0].prompt, "fix the build in old");
        crate::sync::hub::ring_enter(&ctx, &first).unwrap();
        // another computer reading the folder: without the ring key the sealed sidecar lists nothing; with it, the session
        let shared = t.path().join("shared");
        std::fs::create_dir_all(shared.join("archive").join("this-computer")).unwrap();
        for f in &files { std::fs::copy(f, shared.join("archive").join("this-computer").join(f.file_name().unwrap())).unwrap(); }
        let (other, _) = setup(&t.path().join("other"));
        let folder = crate::restore::Source::Folder(shared);
        assert_eq!(crate::restore::preview(&other, &folder).unwrap()["archived"], 0);
        crate::sync::hub::ring_enter(&other, &crate::sync::hub::ring_show(&ctx).unwrap()).unwrap();
        assert_eq!(crate::restore::preview(&other, &folder).unwrap()["archived"], 1);
        restore(&ctx, "claude-main", "old", None, false).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), original);
        // a backup's transcripts are sealed too, and a restore opens them
        let (b, _) = crate::backup::create_now(&ctx, None, Some(true)).unwrap();
        let zip_path = crate::backup::dir(&ctx).join(&b.name);
        let mut z = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
        let mut entry = vec![];
        std::io::Read::read_to_end(&mut z.by_name("transcripts/claude/claude-main/old.jsonl.zst").unwrap(), &mut entry).unwrap();
        assert!(entry.starts_with(SEALED));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(crate::restore::run(&ctx, &crate::restore::Source::Zip(zip_path), false).unwrap()["transcripts"], 1);
        restore(&ctx, "claude-main", "old", None, false).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), original);
        for c in [&ctx, &other] { for t in crate::sync::hub::keys_of(c) { let _ = crate::secrets::delete(&t); } }
    }
}
