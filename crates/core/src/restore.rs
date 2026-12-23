//! Restore is a merge: the history in a backup zip, or in a sync folder (every computer's journal, the backups and
//! the archive kept there), goes into this database by the rules the sync merge uses, so restoring twice, or over a
//! live database, adds nothing. With `adopt`, this computer takes the restored computer's id and name and carries
//! on with a new incarnation; without it, the restored computer stays a separate past computer.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

use crate::db::{quota_point_in, upsert_session, upsert_usage};
use crate::journal::Entry;
use crate::model::{SessionMeta, UsageRow};
use crate::util::{now_ms, walk_files, write_atomic};
use crate::Ctx;

/// A backup zip, or a sync folder.
#[derive(Debug, Clone)]
pub enum Source { Zip(PathBuf), Folder(PathBuf) }

impl Source {
    /// `{zip?, folder?}` as the window gives it: the path either names, checked and told apart by `of_path`.
    pub fn parse(a: &Value) -> Result<Source> {
        let path = |k: &str| a[k].as_str().filter(|s| !s.is_empty());
        Source::of_path(Path::new(path("zip").or(path("folder")).context("give a backup zip or a sync folder")?))
    }

    /// A path: a folder, or a zip file.
    pub fn of_path(p: &Path) -> Result<Source> {
        if p.is_dir() { Ok(Source::Folder(p.to_path_buf())) }
        else if p.is_file() { Ok(Source::Zip(p.to_path_buf())) }
        else { bail!("{} is not a folder or a zip", p.display()) }
    }
}

/// One limit reading, with the computer it was read on and the login it was read for where the source says them.
struct Reading { profile: String, tier: String, used: f64, resets_at: Option<i64>, at: i64, device: Option<String>, account: Option<String> }

/// One computer's journal in a folder: how far it was read, and its entries that are no rows of their own (tags, links,
/// transcripts, removals), the last one of each thing, for the merge's own `journal::apply`.
struct Journal { device: String, incarnation: String, last: i64, entries: BTreeMap<String, Entry> }

/// Everything a source holds, keyed so that reading it twice (a journal and the backup of the same computer) keeps one.
#[derive(Default)]
struct History {
    /// request_id -> the row with `device`, `cost_usd`, `price_rev`.
    usage: HashMap<String, Value>,
    /// journal key -> (meta, device); the newest `last_active_at` wins.
    sessions: HashMap<String, (SessionMeta, String)>,
    quotas: Vec<Reading>,
    /// "kind/key" -> tags
    tags: HashMap<String, Vec<String>>,
    peers: Vec<Value>,
    /// (id, name) of every computer the source describes
    devices: Vec<(String, String)>,
    /// rows of the `archived` table: {key, harness, profile, id, device, json, path, bytes, at}
    archived: HashMap<String, Value>,
    /// the zip's account list
    profiles: Vec<Value>,
    /// Every journal read from a folder.
    journals: Vec<Journal>,
    /// (zip, entry, device) of every `transcripts/<harness>/<profile>/<id>.jsonl.zst` a backup holds; read when merged
    transcripts: Vec<(PathBuf, String, String)>,
    /// Lines of the backups that are not a row, passed over.
    skipped: usize,
    /// What did not read and was passed over (a backup in a sync folder, a transcript), each with why.
    unreadable: Vec<String>,
    /// Encrypted backups opened for this read, removed with it.
    opened: Vec<crate::sync::sealed::Opened>,
}

impl History {
    fn usage(&mut self, row: Value) {
        if let Some(id) = row["request_id"].as_str() { self.usage.insert(id.to_string(), row); }
    }
    fn session(&mut self, key: &str, m: SessionMeta, device: &str) {
        match self.sessions.get(key) {
            Some((old, _)) if old.last_active_at >= m.last_active_at => {}
            _ => { self.sessions.insert(key.to_string(), (m, device.to_string())); }
        }
    }
    /// One row per session: a copy this computer can reach wins over one it cannot (a backup's row can name a
    /// folder that moved since), else the first.
    fn archived(&mut self, row: Value) {
        let Some(k) = row["key"].as_str() else { return };
        let reachable = |r: &Value| Path::new(r["path"].as_str().unwrap_or("")).is_file();
        match self.archived.get(k) {
            Some(old) if reachable(old) || !reachable(&row) => {}
            _ => { self.archived.insert(k.to_string(), row); }
        }
    }
    /// All of a source read on its own, so one that fails half way leaves nothing here.
    fn add(&mut self, o: History) {
        for row in o.usage.into_values() { self.usage(row); }
        for (key, (m, device)) in o.sessions { self.session(&key, m, &device); }
        for (key, tags) in o.tags { self.tags.entry(key).or_default().extend(tags); }
        for row in o.archived.into_values() { self.archived(row); }
        for (id, name) in &o.devices { self.device(id, name); }
        self.quotas.extend(o.quotas);
        self.peers.extend(o.peers);
        self.profiles.extend(o.profiles);
        self.journals.extend(o.journals);
        self.transcripts.extend(o.transcripts);
        self.unreadable.extend(o.unreadable);
        self.opened.extend(o.opened);
        self.skipped += o.skipped;
    }
    fn device(&mut self, id: &str, name: &str) {
        if !id.is_empty() && !self.devices.iter().any(|(i, _)| i == id) { self.devices.push((id.to_string(), name.to_string())); }
    }
}

type Zip = zip::ZipArchive<std::fs::File>;

/// The rows of one of a zip's `.jsonl` entries, a line at a time; returns how many lines are not a row. No such entry:
/// no rows. One that is there and does not read to its end (its checksum is compared there) fails: with nothing
/// said, a damaged backup passed for an empty one.
fn rows(z: &mut Zip, name: &str, mut f: impl FnMut(Value)) -> Result<usize> {
    let Some(e) = crate::backup::entry(z, name)? else { return Ok(0) };
    let (mut e, mut line, mut skipped) = (std::io::BufReader::new(e), vec![], 0);
    loop {
        line.clear();
        if e.read_until(b'\n', &mut line).with_context(|| crate::backup::damaged(name))? == 0 { return Ok(skipped); }
        match serde_json::from_slice(&line) {
            Ok(v) => f(v),
            Err(_) if line.trim_ascii().is_empty() => {}
            Err(_) => skipped += 1,
        }
    }
}

/// A session row as the sync merge takes another computer's (`journal::foreign_session`), whoever the source says it
/// is of: a zip can name any computer. This computer's own keeps its archived mark. None: not to be kept.
fn session_row(ctx: &Ctx, key: &str, m: SessionMeta, device: &str) -> Option<SessionMeta> {
    let archived = m.archived && device == ctx.settings.device_id;
    crate::journal::foreign_session(key, m).map(|m| SessionMeta { archived, ..m })
}

/// An archived row whose copy names a server is kept only in one of this computer's archive locations or the folder
/// read (`root`): any other is never looked at, since on Windows a look signs in there.
fn archived_ok(ctx: &Ctx, root: Option<&Path>, path: &str) -> bool {
    if !crate::journal::names_server(path) { return true; }
    let s = &ctx.settings;
    let shared = (!s.sync_folder.is_empty()).then(|| Path::new(&s.sync_folder).join("archive"));
    crate::archive::roots(ctx).into_iter().chain(shared).chain(root.map(Path::to_path_buf)).any(|r| Path::new(path).starts_with(r))
}

/// A backup zip's `history/*` and its account list. `sealed_as`: its place in an encrypted sync folder, where only one
/// sealed for that place counts; `root`: that folder.
fn read_zip(ctx: &Ctx, path: &Path, sealed_as: Option<&str>, root: Option<&Path>, h: &mut History) -> Result<()> {
    let opened = crate::sync::sealed::open_backup(ctx, path, sealed_as)?;
    let zip = opened.as_ref().map(|o| o.0.clone());
    h.opened.extend(opened);
    let path = zip.as_deref().unwrap_or(path);
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).with_context(|| format!("open {}", path.display()))?).context("not a Harness Manager backup (not a zip)")?;
    let json = |z: &mut Zip, name: &str| -> Result<Value> {
        match crate::backup::entry_text(z, name)?.filter(|s| !s.trim().is_empty()) { Some(s) => serde_json::from_str(&s).with_context(|| crate::backup::damaged(name)), None => Ok(Value::Null) }
    };
    let dev = json(&mut z, "history/device.json")?;
    if dev.is_null() && crate::backup::entry(&mut z, "history/usage.jsonl")?.is_none() { bail!("{} holds no history (a backup from before 1.6 only carries settings and the account list)", path.display()); }
    h.device(dev["id"].as_str().unwrap_or(""), dev["name"].as_str().unwrap_or(""));
    let me = dev["id"].as_str().unwrap_or("").to_string();
    let mut skipped = rows(&mut z, "history/usage.jsonl", |row| h.usage(row))?;
    let mut no_session = 0;
    skipped += rows(&mut z, "history/sessions.jsonl", |row| {
        // the scan's cache rows (key with '|') name the file on that computer; restored under their journal key, as sessions of it
        let Ok(m) = serde_json::from_str::<SessionMeta>(row["json"].as_str().unwrap_or("")) else { no_session += 1; return };
        if m.id.is_empty() { return; }
        let device = row["device"].as_str().filter(|d| !d.is_empty()).unwrap_or(&me).to_string();
        let key = crate::db::session_key(&m);
        match session_row(ctx, &key, m, &device) { Some(m) => h.session(&key, m, &device), None => no_session += 1 }
    })?;
    skipped += rows(&mut z, "history/quota_hist.jsonl", |row| {
        // one without a computer is that computer's own, from before readings said so; a backup of 1.27.0 or older
        // names none at all, and whose each was is not known
        let device = row.get("device").map(|d| d.as_str().unwrap_or(&me).to_string()).filter(|d| !d.is_empty());
        h.quotas.push(Reading { profile: row["profile"].as_str().unwrap_or("").into(), tier: row["tier"].as_str().unwrap_or("").into(), used: row["used"].as_f64().unwrap_or(0.0),
            resets_at: row["resets_at"].as_i64(), at: row["ts"].as_i64().unwrap_or(0), device, account: row["account"].as_str().map(String::from) });
    })?;
    skipped += rows(&mut z, "history/tags.jsonl", |row| {
        h.tags.entry(format!("{}/{}", row["kind"].as_str().unwrap_or(""), row["key"].as_str().unwrap_or(""))).or_default().push(row["tag"].as_str().unwrap_or("").into());
    })?;
    skipped += rows(&mut z, "history/archived.jsonl", |row| if archived_ok(ctx, root, row["path"].as_str().unwrap_or("")) { h.archived(row) } else { no_session += 1 })?;
    h.skipped += skipped + no_session;
    if h.skipped > 0 { crate::log::warn(&format!("restore: {}: {} lines are not rows and were passed over", path.display(), h.skipped)); }
    if let Value::Array(p) = json(&mut z, "history/peers.json")? {
        for peer in p { if let Some(n) = peer["name"].as_str() { h.device(peer["device_id"].as_str().unwrap_or(""), n); } h.peers.push(peer); }
    }
    h.profiles.extend(json(&mut z, "profiles.json")?["profiles"].as_array().cloned().unwrap_or_default());
    let names: Vec<String> = z.file_names().flatten().map(|n| n.to_string()).filter(|n| n.starts_with("transcripts/") && n.ends_with(".jsonl.zst")).collect();
    for name in names { h.transcripts.push((path.to_path_buf(), name, me.clone())); }
    Ok(())
}

/// A backup's transcripts of sessions the tool no longer has come back as archived sessions: kept compressed in
/// `<data>/transcripts/from-backup/<device>/...` with a sidecar like the archive's, listed, readable, and put back in
/// the tool by `archive::restore`. A session whose file is still where the tool keeps it is left alone. Returns how
/// many, and what did not read: a damaged one does not hold the others back.
fn restore_transcripts(ctx: &Ctx, h: &History) -> Result<(usize, Vec<String>)> {
    let (mut n, mut unreadable) = (0, vec![]);
    // a zip's transcripts follow each other: it is opened once, since each opening reads its whole directory
    let mut open: Option<(&PathBuf, Zip)> = None;
    for (zip, entry, device) in &h.transcripts {
        let parts: Vec<&str> = entry.trim_end_matches(".jsonl.zst").split('/').collect();
        let [_, harness_id, profile, id] = parts[..] else { continue };
        if crate::harness::by_id(harness_id).is_none() || !crate::util::safe_name(profile) || !crate::util::safe_name(id) || !crate::sync::peer::store::safe_origin(device) { continue; }
        let key = format!("{harness_id}/{profile}/{id}");
        let Some((m, _)) = h.sessions.get(&key) else { continue };
        // a path that names a server is never looked at: the transcript is left in the zip
        if crate::journal::names_server(&m.source_path) || Path::new(&m.source_path).is_file() { continue; }
        let known = ctx.db.with(|c| { crate::archive::tables(c)?; Ok(c.prepare("select 1 from archived where key=?")?.exists([&key])?) })?;
        if known { continue; }
        let z = match &mut open {
            Some((of, z)) if *of == zip => z,
            o => &mut o.insert((zip, zip::ZipArchive::new(std::fs::File::open(zip)?)?)).1,
        };
        let mut packed = vec![];
        if let Err(e) = crate::backup::entry(z, entry).and_then(|f| f.context("it is not there")?.read_to_end(&mut packed).with_context(|| crate::backup::damaged(entry))) {
            crate::log::warn(&format!("restore: {}: {e:#}", zip.display()));
            unreadable.push(format!("{e:#}"));
            continue;
        }
        // a sealed one opens with the ring key and is kept open here: the data folder is this computer's own
        let packed = match crate::archive::unseal_copy(ctx, packed) { Ok(p) => p, Err(e) => { crate::log::warn(&format!("restore: {entry}: {e:#}")); continue } };
        let Ok(plain) = zstd::decode_all(&packed[..]) else { crate::log::warn(&format!("restore: {entry} does not open")); continue };
        let copy = ctx.data.join("transcripts").join("from-backup").join(device).join(harness_id).join(profile).join(format!("{id}.jsonl.zst"));
        write_atomic(&copy, &packed)?;
        let mut meta = m.clone();
        meta.archived = true;
        meta.open = false;
        meta.open_elsewhere = false;
        meta.source_path = copy.display().to_string();
        let info = json!({"session": meta, "sha256": crate::util::sha256_hex(&packed), "source_sha256": crate::util::sha256_hex(&plain), "source_bytes": plain.len(), "bytes": packed.len(),
            "archived_at": now_ms(), "device": device, "original": m.source_path, "from_backup": zip});
        write_atomic(&crate::archive::sidecar(&copy), serde_json::to_string_pretty(&info)?.as_bytes())?;
        ctx.db.with(|c| {
            c.execute("insert or ignore into archived(key, harness, profile, id, device, json, path, bytes, at) values(?,?,?,?,?,?,?,?,?)",
                params![key, harness_id, profile, id, device, serde_json::to_string(&meta)?, meta.source_path, packed.len() as i64, now_ms()])?;
            // listed once: as the archived session it now is, not also as the journal's row of another computer, nor
            // as the scan's cache row of the file that is gone
            c.execute("delete from sessions where key=? and device=? and instr(key, '|') = 0 and device <> ?", params![key, device, ctx.db.device])?;
            c.execute("delete from sessions where key=?", [format!("{harness_id}|{profile}|{}", m.source_path)])?;
            Ok(())
        })?;
        n += 1;
    }
    Ok((n, unreadable))
}

/// A sync folder: every computer's journal in manifest order, the newest backup of each, and the archive's metas.
fn read_folder(ctx: &Ctx, root: &Path, h: &mut History) -> Result<()> {
    let devices = root.join("devices");
    let f = crate::sync::folder::Folder::open(ctx, root)?;
    if !devices.is_dir() && !root.join("backups").is_dir() && !root.join("archive").is_dir() { bail!("{} is not a sync folder (no devices, backups or archive in it)", root.display()); }
    for e in std::fs::read_dir(&devices).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
        let id = e.file_name().to_string_lossy().to_string();
        let dev = f.get_json(&format!("devices/{id}/device.json")).unwrap_or(Value::Null);
        h.device(&id, dev["name"].as_str().unwrap_or(""));
        let Some(man) = f.get_json(&format!("devices/{id}/manifest.json")) else { continue };
        let inc = man["incarnation"].as_str().unwrap_or("").to_string();
        // how far the sync merge need not go again: up to the first chunk not read here, which it must still fetch
        let (mut last, mut gap) = (0, false);
        // on its own first: what it removed is only ever its own, not another computer's session of the same key
        let (mut one, mut entries) = (History::default(), BTreeMap::new());
        for ch in man["chunks"].as_array().into_iter().flatten() {
            let file = ch["file"].as_str().unwrap_or("");
            if file.is_empty() || file.contains(['/', '\\']) { continue; }
            // a OneDrive placeholder, a half-copied file: not this chunk, by what its manifest says of it
            let bytes = f.get(&format!("devices/{id}/journal/{file}"), crate::journal::MAX_CHUNK_READ).ok().filter(|b| crate::util::sha256_hex(b) == ch["sha256"].as_str().unwrap_or(""));
            let Some(text) = bytes.and_then(|b| String::from_utf8(b).ok()) else {
                crate::log::warn(&format!("restore: {file} of {id} could not be read yet; the next sync rounds bring it"));
                gap = true;
                continue;
            };
            for e in text.lines().filter_map(|l| serde_json::from_str::<Entry>(l).ok()) {
                let removed = e.key.split_once('/').filter(|_| e.op == "tombstone");
                // a kind this version does not know waits, with all after it, for the merge of one that does
                gap |= match removed { Some((kind, _)) => !matches!(kind, "session" | "tag" | "transcript"), None => !matches!(e.op.as_str(), "usage" | "session" | "quota" | "tag" | "transcript" | "link") };
                if !gap { last = last.max(e.seq); }
                match e.op.as_str() {
                    "usage" => { let mut d = e.data; d["device"] = json!(id); one.usage(d); }
                    "session" => {
                        entries.remove(&format!("session/{}", e.key));
                        if let Some(m) = serde_json::from_value::<SessionMeta>(e.data).ok().and_then(|m| session_row(ctx, &e.key, m, &id)) { one.session(&e.key, m, &id); }
                    }
                    "quota" => { if let Some((p, t)) = e.key.split_once('/') { one.quotas.push(Reading { profile: p.into(), tier: t.into(), used: e.data["used"].as_f64().unwrap_or(0.0), resets_at: e.data["resets_at"].as_i64(),
                        at: e.data["at"].as_i64().unwrap_or(e.ts), device: Some(id.clone()), account: e.data["account"].as_str().map(String::from) }); } }
                    "tag" | "transcript" | "link" => { entries.insert(format!("{}/{}", e.op, e.key), e); }
                    "tombstone" => {
                        if let Some(k) = e.key.strip_prefix("session/") { one.sessions.remove(k); }
                        entries.insert(e.key.clone(), e);
                    }
                    _ => {}
                }
            }
        }
        h.add(one);
        if !inc.is_empty() { h.journals.push(Journal { device: id, incarnation: inc, last, entries }); }
    }
    for e in std::fs::read_dir(root.join("backups")).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
        // the newest backup of each computer: what it had before sync, its limit history and its archive table
        let mut zips: Vec<PathBuf> = std::fs::read_dir(e.path()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().map(|x| x == "zip").unwrap_or(false)).collect();
        zips.sort();
        // one that does not read gives way to the one made before it
        for z in zips.iter().rev() {
            let mut one = History::default();
            let place = f.key.map(|_| format!("backups/{}/{}", e.file_name().to_string_lossy(), z.file_name().unwrap_or_default().to_string_lossy()));
            match read_zip(ctx, z, place.as_deref(), Some(root), &mut one) {
                Ok(()) => { h.add(one); break; }
                Err(err) => {
                    crate::log::warn(&format!("restore: {}: {err:#}", z.display()));
                    h.unreadable.push(format!("{}: {err:#}", z.file_name().unwrap_or_default().to_string_lossy()));
                }
            }
        }
    }
    // the journals know these tags and removals later than any backup: what was taken off since stays off
    let journals = std::mem::take(&mut h.journals);
    h.tags.retain(|k, _| !journals.iter().any(|j| j.entries.contains_key(&format!("tag/{k}"))));
    h.sessions.retain(|k, (_, d)| !journals.iter().any(|j| j.device == *d && j.entries.contains_key(&format!("session/{k}"))));
    h.journals = journals;
    let mut metas = vec![];
    walk_files(&root.join("archive"), &|f| f.extension().map(|e| e == "json").unwrap_or(false), &mut metas);
    for m in metas {
        // in an encrypted folder a readable one is not the owner's word
        if f.key.is_some() && !crate::archive::is_sealed(&m) { continue; }
        // a sealed one opens with the ring key; without it, the session is not listed from here
        let Some(v) = crate::archive::read_sidecar(ctx, &m) else { continue };
        let copy = m.with_extension("jsonl.zst");
        let Ok(mut m) = serde_json::from_value::<SessionMeta>(v["session"].clone()) else { continue };
        // put back in the tool since: not archived any more (until it is archived again, after that)
        if v["restored_at"].as_i64().unwrap_or(0) > v["archived_at"].as_i64().unwrap_or(0) { continue; }
        if m.id.is_empty() || !copy.is_file() { continue; }
        m.source_path = copy.display().to_string();
        m.archived = true;
        let key = crate::db::session_key(&m);
        h.archived(json!({"key": key, "harness": m.harness, "profile": m.profile, "id": m.id, "device": v["device"].as_str().unwrap_or(""), "json": serde_json::to_string(&m).unwrap_or_default(),
            "path": m.source_path, "bytes": v["bytes"].as_i64().unwrap_or(0), "at": v["archived_at"].as_i64().unwrap_or(0)}));
    }
    Ok(())
}

fn read(ctx: &Ctx, src: &Source) -> Result<History> {
    let mut h = History::default();
    match src {
        Source::Zip(p) => read_zip(ctx, p, None, None, &mut h)?,
        Source::Folder(p) => read_folder(ctx, p, &mut h)?,
    }
    Ok(h)
}

/// The record in the source that is this computer's past self: another id with this computer's name. A record
/// with this computer's own id is this computer as it is (it writes one into the folder the moment it is chosen).
fn this_computer(ctx: &Ctx, h: &History) -> Option<(String, String)> {
    h.devices.iter().find(|(id, n)| *id != ctx.settings.device_id && n.eq_ignore_ascii_case(&ctx.settings.device_name)).cloned()
}

fn counts(ctx: &Ctx, h: &History, src: &Source) -> Value {
    let mut per: HashMap<&str, (i64, i64)> = HashMap::new();
    for r in h.usage.values() { per.entry(r["device"].as_str().unwrap_or("")).or_default().0 += 1; }
    for (_, d) in h.sessions.values() { per.entry(d.as_str()).or_default().1 += 1; }
    let computers: Vec<Value> = h.devices.iter().map(|(id, name)| { let c = per.get(id.as_str()).copied().unwrap_or_default(); json!({"id": id, "name": name, "requests": c.0, "sessions": c.1}) }).collect();
    let tokens: i64 = h.usage.values().map(|r| ["input", "output", "cache_read", "cache_write"].iter().map(|k| r[k].as_i64().unwrap_or(0)).sum::<i64>()).sum();
    let mut accounts: Vec<&str> = h.quotas.iter().map(|q| q.profile.as_str()).collect();
    accounts.sort();
    accounts.dedup();
    let newest = h.usage.values().filter_map(|r| r["ts"].as_i64()).chain(h.sessions.values().map(|(m, _)| m.last_active_at)).max();
    let (kind, path) = match src { Source::Zip(p) => ("zip", p), Source::Folder(p) => ("folder", p) };
    json!({"source": kind, "path": path, "computers": computers, "requests": h.usage.len(), "tokens": tokens, "sessions": h.sessions.len(), "accounts": accounts.len(),
        "archived": h.archived.len(), "transcripts": h.transcripts.len(), "newest": newest, "this": this_computer(ctx, h).map(|(id, name)| json!({"id": id, "name": name, "can_adopt": crate::sync::peer::identity::has_key(&id)})),
        "skipped": h.skipped, "unreadable": h.unreadable,
        "empty": h.usage.is_empty() && h.sessions.is_empty() && h.archived.is_empty() && h.quotas.is_empty()})
}

/// What a source holds, before anything is merged.
pub fn preview(ctx: &Ctx, src: &Source) -> Result<Value> { Ok(counts(ctx, &read(ctx, src)?, src)) }

/// Another computer answers to this id now: heard from or connected within five minutes.
fn live_peer(ctx: &Ctx, id: &str) -> Result<bool> {
    let seen: Option<i64> = ctx.db.with(|c| Ok(c.query_row("select max(coalesce(connected, 0), coalesce(last_seen, 0)) from peers where device_id=?", [id], |r| r.get(0)).ok()))?;
    Ok(seen.map(|t| now_ms() - t < 300_000).unwrap_or(false))
}

/// How long one batch of a restore holds the database's write lock, and the pause after it, in which whoever waits
/// for the lock gets it: a hook waits 2 seconds for it at most, any other process 10.
const BATCH: std::time::Duration = std::time::Duration::from_millis(100);
const PAUSE: std::time::Duration = std::time::Duration::from_millis(25);

/// `f` on every item, in as many short transactions as it takes: hundreds of thousands of rows in one held the lock
/// for minutes. A restore that stops half way is run again: what is there already is not added twice.
fn in_batches<T>(ctx: &Ctx, items: impl IntoIterator<Item = T>, mut f: impl FnMut(&Connection, T) -> Result<()>) -> Result<()> {
    let mut items = items.into_iter().peekable();
    while items.peek().is_some() {
        ctx.db.with(|c| {
            let tx = c.transaction()?;
            let at = std::time::Instant::now();
            for x in items.by_ref() {
                f(&tx, x)?;
                if at.elapsed() >= BATCH { break; }
            }
            Ok(tx.commit()?)
        })?;
        if items.peek().is_some() { std::thread::sleep(PAUSE); }
    }
    Ok(())
}

/// The merge. Returns what was added: `{usage, sessions, quota, tags, peers, archived, profiles, adopted, device}`.
pub fn run(ctx: &Ctx, src: &Source, adopt: bool) -> Result<Value> {
    let mut h = read(ctx, src)?;
    let me = ctx.settings.device_id.clone();
    let this = this_computer(ctx, &h);
    let adopted = if adopt {
        let (id, name) = this.clone().context("no record of this computer's name in it: restore as a new computer instead")?;
        if live_peer(ctx, &id)? { bail!("another computer uses this identity"); }
        // the key is not in any backup: under a new one every other computer would refuse this one for good
        if !crate::sync::peer::identity::has_key(&id) { bail!("this computer does not hold the signing key of {name}, so the other computers would not accept it as {name}: restore as a new computer instead"); }
        Some((id, name))
    } else { None };
    // of the same moment, one that says whose it is first: the other then adds nothing
    h.quotas.sort_by_key(|q| (q.at, q.device.is_none(), q.account.is_none()));
    let mut n = [0usize; 6];
    // every row is read before the first is written: one that does not fit fails the restore with nothing changed
    let usage = std::mem::take(&mut h.usage).into_values().map(|r| {
        let (device, cost, rev) = (r["device"].as_str().unwrap_or("").to_string(), r["cost_usd"].as_f64(), r["price_rev"].as_str().map(String::from));
        Ok((serde_json::from_value::<UsageRow>(r).context("usage row")?, device, cost, rev))
    }).collect::<Result<Vec<_>>>()?;
    in_batches(ctx, usage, |tx, (row, device, cost, rev)| { n[0] += upsert_usage(tx, &row, &device, cost, rev.as_deref())?; Ok(()) })?;
    in_batches(ctx, &h.sessions, |tx, (key, (m, device))| {
        // a session this computer holds as its own (one continued here) is never another computer's to take over
        if device != &me && tx.prepare_cached("select 1 from sessions where key=? and device=?")?.exists([key.as_str(), me.as_str()])? { return Ok(()); }
        n[1] += upsert_session(tx, key, m, device)?;
        Ok(())
    })?;
    in_batches(ctx, &h.quotas, |tx, q| { if quota_point_in(tx, &q.profile, &q.tier, q.used, q.resets_at, q.at, q.device.as_deref(), q.account.as_deref())? { n[2] += 1; } Ok(()) })?;
    in_batches(ctx, &h.tags, |tx, (kk, tags)| {
        let Some((kind, key)) = kk.split_once('/') else { return Ok(()) };
        if tx.prepare("select 1 from tags where kind=? and key=?")?.exists([kind, key])? { return Ok(()); }
        for t in tags { n[3] += tx.execute("insert or ignore into tags values(?,?,?)", [kind, key, t.as_str()])?; }
        Ok(())
    })?;
    // the rest of the journals by the merge's own rules, before the cursors say it is here
    h.journals.retain(|j| !crate::journal::forgotten(ctx, &j.device).unwrap_or(false));
    let aliases = ctx.registry()?.projects;
    let tags = |ctx: &Ctx| ctx.db.with(|c| Ok(c.query_row("select count(*) from tags", [], |r| r.get::<_, i64>(0))?));
    let before = tags(ctx)?;
    for j in &h.journals {
        let own = j.device == me || adopted.as_ref().is_some_and(|(a, _)| *a == j.device);
        let merged: i64 = ctx.db.with(|c| Ok(c.query_row("select coalesce(max(seq), 0) from cursors2 where device_id=? and incarnation=?", params![j.device, j.incarnation], |r| r.get(0))?))?;
        in_batches(ctx, &j.entries, |tx, (k, e)| {
            // tags and links carry their time; the others only their place, so none goes over what was merged after it
            if !k.starts_with("tag/") && e.op != "link" && (own || merged > j.last) { return Ok(()); }
            if let Err(err) = crate::journal::apply(tx, &j.device, &me, &aliases, e) { crate::log::warn(&format!("restore: entry {} of {} skipped: {err:#}", e.seq, j.device)); }
            Ok(())
        })?;
    }
    n[3] += (tags(ctx)? - before).max(0) as usize;
    ctx.db.with(|c| Ok(crate::archive::tables(c)?))?;
    in_batches(ctx, h.archived.values(), |tx, r| {
        n[5] += tx.execute("insert or ignore into archived(key, harness, profile, id, device, json, path, bytes, at) values(?,?,?,?,?,?,?,?,?)",
            params![r["key"].as_str(), r["harness"].as_str(), r["profile"].as_str(), r["id"].as_str(), r["device"].as_str().unwrap_or(""), r["json"].as_str(), r["path"].as_str(), r["bytes"].as_i64().unwrap_or(0), r["at"].as_i64().unwrap_or(0)])?;
        Ok(())
    })?;
    // the few rows left, the cursors with them: they say the history before them is here, so they come last
    let mut added = ctx.db.with(|c| {
        let tx = c.transaction()?;
        for p in &h.peers {
            let id = p["device_id"].as_str().unwrap_or("");
            if id.is_empty() || id == me || adopted.as_ref().map(|(a, _)| a == id).unwrap_or(false) { continue; }
            // a past computer, not a pairing: a zip's word for whose certificate and key to trust is not the owner's
            n[4] += tx.execute("insert or ignore into peers(device_id, name, os, transport) select ?1,?2,?3,'folder' where not exists (select 1 from forgotten where device_id=?1)",
                params![id, p["name"].as_str(), p["os"].as_str()])?;
        }
        for (id, name) in &h.devices {
            if id == &me || adopted.as_ref().map(|(a, _)| a == id).unwrap_or(false) { continue; }
            n[4] += tx.execute("insert or ignore into peers(device_id, name, transport) select ?1,?2,'folder' where not exists (select 1 from forgotten where device_id=?1)", params![id, name])?;
        }
        // the sync merge need not apply again what came in here
        for j in &h.journals {
            if j.device != me { tx.execute("insert into cursors2 values(?,?,?) on conflict(device_id, incarnation) do update set seq=max(seq, excluded.seq)", params![j.device, j.incarnation, j.last])?; }
        }
        tx.commit()?;
        Ok(json!({"usage": n[0], "sessions": n[1], "quota": n[2], "tags": n[3], "peers": n[4], "archived": n[5]}))
    })?;
    // a backup's transcripts of sessions the tool lost: listed as archived, so they can be read and restored
    let (from_zip, damaged) = restore_transcripts(ctx, &h)?;
    h.unreadable.extend(damaged);
    added["archived"] = json!(added["archived"].as_u64().unwrap_or(0) + from_zip as u64);
    added["transcripts"] = json!(from_zip);
    // said only when something was passed over
    if h.skipped > 0 { added["skipped"] = json!(h.skipped); }
    if !h.unreadable.is_empty() { added["unreadable"] = json!(h.unreadable); }
    // the account list: accounts not here by name come back (no keys or logins: each asks to log in when first used)
    let mut profiles = 0;
    if !h.profiles.is_empty() {
        // the caller holds the registry lock, as for every command that changes the list
        let mut reg = ctx.registry()?;
        for p in &h.profiles {
            let Ok(p) = serde_json::from_value::<crate::registry::Profile>(p.clone()) else { continue };
            if reg.profiles.iter().any(|q| q.name == p.name) || crate::harness::by_id(&p.harness).is_none() { continue; }
            if reg.add_profile(p).is_ok() { profiles += 1; }
        }
        if profiles > 0 { ctx.save_registry(&reg)?; }
    }
    added["profiles"] = json!(profiles);
    added["adopted"] = json!(adopted.is_some());
    added["device"] = this.map(|(id, name)| json!({"id": id, "name": name})).unwrap_or(Value::Null);
    if let Some((id, name)) = adopted {
        // this computer's own usage in short steps, as above; the last transaction takes what was added meanwhile
        while ctx.db.with(|c| Ok(c.execute("update usage set device=?1 where rowid in (select rowid from usage where device=?2 limit 500)", [&id, &me])?))? > 0 { std::thread::sleep(PAUSE); }
        ctx.db.with(|c| {
            for t in ["usage", "sessions", "archived", "quota_hist"] { c.execute(&format!("update {t} set device=?1 where device=?2"), [&id, &me])?; }
            c.execute("delete from peers where device_id=?", [&id])?;
            c.execute("delete from kv where k in ('device:pubkey', 'journal:published_seq')", [])?;
            // the sequence starts again under the new incarnation, so the others see a continuation
            c.execute("insert or replace into kv values('journal:backfilled', '0')", [])?;
            Ok(())
        })?;
        let s = crate::ctx::change_settings(&ctx.data, |s| {
            (s.device_id, s.device_name, s.incarnation) = (id.clone(), name.clone(), crate::util::uuid4());
            Ok(())
        })?;
        crate::log::info(&format!("restore: this computer continues as {name} ({id}), incarnation {}", s.incarnation));
    }
    crate::log::info(&format!("restore: {added}"));
    let _ = ctx.db.event("ok", "restore", &format!("Restored: {} requests, {} sessions and {} archived transcripts added.", added["usage"], added["sessions"], added["archived"]));
    if h.skipped > 0 || !h.unreadable.is_empty() {
        let _ = ctx.db.event("warn", "restore", &format!("The restore passed over what did not read: {} damaged {} and {} lines. The log names them; an earlier backup may hold them.", h.unreadable.len(), if h.unreadable.len() == 1 { "file" } else { "files" }, h.skipped));
    }
    // a restore answers what Welcome back asks at the first launch, from the window or from `hrm restore`
    welcome_done(ctx)?;
    Ok(added)
}

/// Welcome back: a sync folder is set and nothing has been published from here yet (`journal:backfilled` absent) and
/// the question was not answered before: the folder's preview when it holds history, else null.
pub fn welcome(ctx: &Ctx) -> Result<Value> {
    let s = &ctx.settings;
    if s.sync_mode != "folder" || s.sync_folder.is_empty() || !Path::new(&s.sync_folder).is_dir() { return Ok(Value::Null); }
    if ctx.db.kv_get("journal:backfilled")?.is_some() || ctx.db.kv_get("welcome:done")?.is_some() { return Ok(Value::Null); }
    // encrypted, and the recovery key is not here yet: the round says so, and this is asked once it is
    if crate::sync::sealed::key(ctx, Path::new(&s.sync_folder)).is_err() { return Ok(Value::Null); }
    let p = preview(ctx, &Source::Folder(PathBuf::from(&s.sync_folder)))?;
    Ok(if p["empty"] == true { Value::Null } else { p })
}

/// The question was answered (restored or not): not asked again at launch.
pub fn welcome_done(ctx: &Ctx) -> Result<()> { ctx.db.kv_set("welcome:done", "1") }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pricing::Prices;

    fn count(ctx: &Ctx, sql: &str) -> i64 { ctx.db.with(|c| { crate::archive::tables(c)?; Ok(c.query_row(sql, [], |r| r.get(0))?) }).unwrap() }

    fn row(id: &str, ts: i64) -> UsageRow {
        UsageRow { request_id: id.into(), profile: "work".into(), harness: "claude".into(), ts, model: "claude-opus-5-5".into(), project: "C:\\p".into(),
            session_id: "s1".into(), input: 100, output: 10, cache_read: 50, cache_write: 0, ttft_ms: Some(900), gen_ms: None }
    }

    /// A computer named `name` with two requests, one session, a tag, two limit readings and an archived session.
    fn computer(dir: &Path, name: &str) -> Ctx {
        let mut ctx = Ctx::open_at(&dir.join(name), &dir.join("home")).unwrap();
        ctx.settings.device_name = name.into();
        ctx.save_settings().unwrap();
        let ctx = Ctx::open_at(&dir.join(name), &dir.join("home")).unwrap();
        let prices: Prices = [("claude-opus-5-5".to_string(), crate::pricing::Price { input: 10.0, output: 10.0, cache_read: 1.0, cache_write: 1.0 })].into_iter().collect();
        ctx.db.insert_usage(&[row("claude:1", 1_000), row("claude:2", 2_000)], &prices).unwrap();
        let m = SessionMeta { harness: "claude".into(), profile: "work".into(), id: "s1".into(), title: "fix the build".into(), cwd: "C:\\p".into(), started_at: 1, last_active_at: 5, source_path: "C:\\p\\s1.jsonl".into(), ..Default::default() };
        ctx.db.put_session("claude|work|C:\\p\\s1.jsonl", &m, 5, 10).unwrap();
        ctx.db.tag_set("project", "github.com/o/r", &["release".into()]).unwrap();
        ctx.db.quota_point("work", "session", 40.0, Some(9_000), 1_500).unwrap();
        ctx.db.quota_point("work", "session", 50.0, Some(9_000), 2_500).unwrap();
        let old = SessionMeta { id: "old".into(), title: "an old one".into(), source_path: "C:\\a\\old.jsonl.zst".into(), archived: true, ..m.clone() };
        ctx.db.with(|c| {
            crate::archive::tables(c)?;
            c.execute("insert into archived values('claude/work/old', 'claude', 'work', 'old', ?, ?, 'C:\\a\\old.jsonl.zst', 12, 1)", params![ctx.db.device, serde_json::to_string(&old).unwrap()])?;
            Ok(())
        }).unwrap();
        let mut reg = ctx.registry().unwrap();
        reg.add_profile(crate::registry::Profile { name: "work".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
        ctx.save_registry(&reg).unwrap();
        ctx
    }

    #[test]
    fn a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing() {
        let t = tempfile::tempdir().unwrap();
        let a = computer(t.path(), "A");
        let zip = crate::backup::dir(&a).join(crate::backup::create(&a, "Manual").unwrap().name);
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        let src = Source::Zip(zip);
        let p = preview(&b, &src).unwrap();
        assert_eq!((p["requests"].as_i64(), p["tokens"].as_i64(), p["sessions"].as_i64(), p["accounts"].as_i64(), p["archived"].as_i64(), p["newest"].as_i64()), (Some(2), Some(320), Some(1), Some(1), Some(1), Some(2_000)), "{p}");
        assert_eq!(p["computers"][0]["name"], "A");
        assert_eq!(p["this"], Value::Null, "B is not named in A's backup");
        let r = run(&b, &src, false).unwrap();
        assert_eq!((r["usage"].as_i64(), r["sessions"].as_i64(), r["quota"].as_i64(), r["tags"].as_i64(), r["peers"].as_i64(), r["archived"].as_i64(), r["profiles"].as_i64()), (Some(2), Some(1), Some(2), Some(1), Some(1), Some(1), Some(1)), "{r}");
        let (dev, cost): (String, f64) = b.db.with(|c| Ok(c.query_row("select device, cost_usd from usage where request_id='claude:1'", [], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
        assert_eq!(dev, a.settings.device_id);
        assert!((cost - 0.00115).abs() < 1e-9, "the cost is the one frozen on A ({cost})");
        assert_eq!(count(&b, "select count(*) from quota_hist"), 2);
        assert_eq!(b.db.quota_points("work", "session", 0).unwrap().len(), 2);
        assert_eq!(b.db.tags_of("project").unwrap()["github.com/o/r"], vec!["release".to_string()]);
        // the restored computer is a past computer with A's name; its session is listed as A's, archived rows too
        let list = crate::service::sessions(&b, &Default::default()).unwrap();
        assert_eq!(list.iter().map(|s| (s.id.as_str(), s.device_name.as_str(), s.archived)).collect::<Vec<_>>(), vec![("s1", "A", false), ("old", "A", true)]);
        assert!(b.registry().unwrap().profiles.iter().any(|p| p.name == "work"));
        // again: nothing
        let r = run(&b, &src, false).unwrap();
        assert_eq!(r, json!({"usage": 0, "sessions": 0, "quota": 0, "tags": 0, "peers": 0, "archived": 0, "transcripts": 0, "profiles": 0, "adopted": false, "device": null}), "{r}");
        assert_eq!((count(&b, "select count(*) from usage"), count(&b, "select count(*) from sessions"), count(&b, "select count(*) from quota_hist"), count(&b, "select count(*) from archived")), (2, 1, 2, 1));
    }

    /// A zip with these entries: a backup as another version, or a bad disk, left it.
    fn zip_of(path: &Path, entries: &[(&str, &str)]) {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, text) in entries {
            z.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn a_backups_sessions_and_archived_rows_are_checked_as_the_sync_merge_checks_them() {
        let t = tempfile::tempdir().unwrap();
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        let me = b.settings.device_id.clone();
        let s = |id: &str, path: &str, at: i64| SessionMeta { harness: "claude".into(), profile: "work".into(), id: id.into(), last_active_at: at, source_path: path.into(), archived: true, ..Default::default() };
        b.db.with(|c| { upsert_session(c, "claude/work/mine", &s("mine", "C:\\p\\mine.jsonl", 5), &me)?; Ok(()) }).unwrap();
        // another computer's: one that names a server, one whose id is no plain name, one of this computer's own sessions
        let sessions: String = [s("unc", "\\\\host\\share\\unc.jsonl", 9), s("../up", "C:\\up.jsonl", 9), s("mine", "C:\\far\\mine.jsonl", 100)].iter()
            .map(|m| format!("{}\n", json!({"device": "far", "json": serde_json::to_string(m).unwrap()}))).collect();
        let archived: String = ["\\\\host\\share\\a0.jsonl.zst", "C:\\a\\a1.jsonl.zst"].iter().enumerate()
            .map(|(i, p)| format!("{}\n", json!({"key": format!("claude/work/a{i}"), "harness": "claude", "profile": "work", "id": format!("a{i}"), "device": "far", "json": "{}", "path": p, "bytes": 1, "at": 1}))).collect();
        let zip = t.path().join("far.zip");
        zip_of(&zip, &[("history/device.json", r#"{"id": "far", "name": "Far"}"#), ("history/sessions.jsonl", &sessions), ("history/archived.jsonl", &archived)]);
        let p = preview(&b, &Source::Zip(zip.clone())).unwrap();
        assert_eq!((p["sessions"].as_i64(), p["archived"].as_i64()), (Some(2), Some(1)), "{p}");
        run(&b, &Source::Zip(zip), false).unwrap();
        let got = |key: &str| b.db.with(|c| Ok(c.query_row("select device, path, json from sessions where key=?", [key], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?)).unwrap();
        let (dev, path, j) = got("claude/work/unc");
        assert_eq!((dev.as_str(), path.as_str(), serde_json::from_str::<SessionMeta>(&j).unwrap().archived), ("far", "host\\share\\unc.jsonl", false));
        assert_eq!(got("claude/work/mine").0, me, "this computer's own stays its own");
        assert_eq!((count(&b, "select count(*) from sessions"), count(&b, "select count(*) from archived where id = 'a1'"), count(&b, "select count(*) from archived")), (2, 1, 1));
    }

    #[test]
    fn a_backup_brings_the_other_computers_names_and_never_a_pairing() {
        let t = tempfile::tempdir().unwrap();
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        let zip = t.path().join("far.zip");
        zip_of(&zip, &[("history/device.json", r#"{"id": "far", "name": "Far"}"#), ("history/usage.jsonl", ""),
            ("history/peers.json", r#"[{"device_id": "third", "name": "Third", "os": "linux", "incarnation": "i", "address": "192.0.2.1", "port": 4321, "cert_pem": "PEM", "pubkey": "KEY", "roots": "{}"}]"#)]);
        run(&b, &Source::Zip(zip), false).unwrap();
        assert_eq!(count(&b, "select count(*) from peers where device_id = 'third' and name = 'Third' and os = 'linux'"), 1);
        assert_eq!(count(&b, "select count(*) from peers where coalesce(cert_pem, pubkey, address, port, incarnation) is not null"), 0);
    }

    #[test]
    fn a_large_restore_lets_the_other_processes_write_and_open() {
        let t = tempfile::tempdir().unwrap();
        let n = 10_000;
        let rows: String = (0..n).map(|i| { let mut v = serde_json::to_value(row(&format!("claude:{i}"), 1_790_000_000_000 + i * 60_000)).unwrap(); v["device"] = json!("dev-a"); format!("{v}\n") }).collect();
        let zip = t.path().join("big.zip");
        zip_of(&zip, &[("history/device.json", r#"{"id": "dev-a", "name": "A"}"#), ("history/usage.jsonl", &rows)]);
        let (data, home) = (t.path().join("B"), t.path().join("home-b"));
        let b = Ctx::open_at(&data, &home).unwrap();
        // what a hook or the router is: another connection to the same file. The longest one of its writes waited is
        // the longest the restore kept the lock from it
        let done = std::sync::atomic::AtomicBool::new(false);
        let start = std::time::Instant::now();
        let (writes, longest) = std::thread::scope(|s| {
            let other = s.spawn(|| {
                let other = rusqlite::Connection::open(data.join("hm.db")).unwrap();
                other.busy_timeout(std::time::Duration::from_secs(60)).unwrap();
                let (mut writes, mut longest) = (0, std::time::Duration::ZERO);
                while !done.load(std::sync::atomic::Ordering::Relaxed) {
                    let at = std::time::Instant::now();
                    other.execute("insert or replace into kv values('other', '1')", []).unwrap();
                    longest = longest.max(at.elapsed());
                    writes += 1;
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                (writes, longest)
            });
            let r = run(&b, &Source::Zip(zip.clone()), false);
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            let other = other.join().unwrap();
            assert_eq!(r.unwrap()["usage"], n);
            other
        });
        // by the restore's own time, as the computer that runs this may be busy: in one transaction it is nearly all of it
        assert!(writes > 5 && longest < start.elapsed() / 2, "{writes} writes beside the restore, the longest waited {longest:?} of {:?}", start.elapsed());
        assert_eq!(count(&b, "select sum(requests) from usage_day"), n);
        assert_eq!(run(&b, &Source::Zip(zip), false).unwrap()["usage"], 0, "again: nothing");
    }

    /// One byte of the file changed, inside `text` (once in it, and not compressed): a bad sector.
    fn damage(path: &Path, text: &str) {
        let mut b = std::fs::read(path).unwrap();
        let at: Vec<usize> = b.windows(text.len()).enumerate().filter(|(_, w)| *w == text.as_bytes()).map(|(i, _)| i).collect();
        assert_eq!(at.len(), 1, "{text}");
        b[at[0] + text.len() - 1] ^= 1;
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn a_damaged_backup_is_refused_by_name_and_changes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        let usage = |id: &str| { let mut v = serde_json::to_value(row(id, 1_000)).unwrap(); v["device"] = json!("dev-a"); format!("{v}\n") };
        let zip = t.path().join("a.zip");
        let dev = r#"{"id": "dev-a", "name": "A"}"#;
        for (name, text, mark) in [("history/usage.jsonl", usage("claude:mark"), "claude:mark"), ("history/sessions.jsonl", "{\"key\": \"mark\"}\n".into(), "mark"), ("history/tags.jsonl", "{\"kind\": \"mark\"}\n".into(), "mark")] {
            zip_of(&zip, &[("history/device.json", dev), (name, &text)]);
            assert!(preview(&b, &Source::Zip(zip.clone())).is_ok(), "whole, it reads");
            damage(&zip, mark);
            for r in [preview(&b, &Source::Zip(zip.clone())), run(&b, &Source::Zip(zip.clone()), false)] {
                let e = format!("{:#}", r.unwrap_err());
                assert!(e.contains(name) && e.contains("damaged"), "{e}");
            }
        }
        assert_eq!((count(&b, "select count(*) from usage"), b.db.kv_get("welcome:done").unwrap()), (0, None), "nothing came in, and the question is still open");
        // a line that is not a row does not hold the rest back, and is counted
        zip_of(&zip, &[("history/device.json", dev), ("history/usage.jsonl", &format!("{}{{half a li\n{}", usage("claude:1"), usage("claude:2")))]);
        let p = preview(&b, &Source::Zip(zip.clone())).unwrap();
        assert_eq!((p["requests"].as_i64(), p["skipped"].as_i64()), (Some(2), Some(1)), "{p}");
        let r = run(&b, &Source::Zip(zip), false).unwrap();
        assert_eq!((r["usage"].as_i64(), r["skipped"].as_i64()), (Some(2), Some(1)), "{r}");
    }

    #[test]
    fn a_damaged_backup_in_a_sync_folder_gives_way_to_the_one_before_it_and_a_damaged_transcript_to_the_others() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        let dir = shared.join("backups").join("dev-a");
        std::fs::create_dir_all(&dir).unwrap();
        let session = |id: &str| { let m = SessionMeta { harness: "claude".into(), profile: "work".into(), id: id.into(), last_active_at: 5, source_path: format!("C:\\gone\\{id}.jsonl"), ..Default::default() };
            format!("{}\n", json!({"key": crate::db::session_key(&m), "device": "dev-a", "json": serde_json::to_string(&m).unwrap()})) };
        let packed = |text: &str| zstd::encode_all(text.as_bytes(), 3).unwrap();
        let make = |path: &Path, sessions: &str| {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            for (name, bytes) in [("history/device.json", br#"{"id": "dev-a", "name": "A"}"#.to_vec()), ("history/sessions.jsonl", sessions.as_bytes().to_vec()),
                ("transcripts/claude/work/s1.jsonl.zst", packed("one")), ("transcripts/claude/work/s2.jsonl.zst", packed("two"))] {
                z.start_file(name, opts).unwrap();
                z.write_all(&bytes).unwrap();
            }
            z.finish().unwrap();
        };
        let (old, new) = (dir.join("2026-12-01 10.00.00 Automatic.zip"), dir.join("2026-12-02 10.00.00 Automatic.zip"));
        make(&old, &(session("s1") + &session("s2")));
        make(&new, &(session("s1") + &session("s3")));
        damage(&new, "C:\\\\\\\\gone\\\\\\\\s3");
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        // the transcript of s2 is damaged in the older one
        damage(&old, "two");
        let src = Source::Folder(shared.clone());
        let p = preview(&b, &src).unwrap();
        assert_eq!((p["sessions"].as_i64(), p["unreadable"].as_array().map(|u| u.len())), (Some(2), Some(1)), "the backup before it, whole, and nothing of the damaged one: {p}");
        assert!(p["unreadable"][0].as_str().unwrap().contains("2026-12-02 10.00.00 Automatic.zip"), "{p}");
        let r = run(&b, &src, false).unwrap();
        assert_eq!((r["sessions"].as_i64(), r["transcripts"].as_i64(), r["unreadable"].as_array().map(|u| u.len())), (Some(2), Some(1), Some(2)), "{r}");
        assert!(crate::archive::is_archived(&b, "work", "s1") && !crate::archive::is_archived(&b, "work", "s2"));
    }

    #[test]
    fn a_limit_reading_keeps_its_computer_and_login_through_a_backup() {
        let t = tempfile::tempdir().unwrap();
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let a = Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap();
        let me = a.settings.device_id.clone();
        a.db.quota_point_of("work", "week", 10.0, None, 1_000, Some("me@here")).unwrap();
        a.db.with(|c| {
            quota_point_in(c, "work", "week", 20.0, None, 2_000, Some("far"), Some("me@there"))?;
            // from before readings said which computer: this one's, as everywhere
            quota_point_in(c, "work", "week", 30.0, None, 3_000, None, None)?;
            Ok(())
        }).unwrap();
        let zip = crate::backup::dir(&a).join(crate::backup::create(&a, "Manual").unwrap().name);
        let kept = |ctx: &Ctx| -> Vec<(i64, Option<String>, Option<String>)> {
            ctx.db.with(|c| Ok(c.prepare("select ts, device, account from quota_hist order by ts")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)).unwrap()
        };
        let s = |v: &str| Some(v.to_string());
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        run(&b, &Source::Zip(zip.clone()), false).unwrap();
        assert_eq!(kept(&b), [(1_000, s(&me), s("me@here")), (2_000, s("far"), s("me@there")), (3_000, s(&me), None)]);
        // none of them is B's to publish
        crate::journal::backfill(&b).unwrap();
        assert_eq!(count(&b, "select count(*) from outbox where op = 'quota'"), 0);
        // a backup of a version that did not write them says nothing of either
        let old = t.path().join("old.zip");
        zip_of(&old, &[("history/device.json", r#"{"id": "dev-a", "name": "A"}"#), ("history/quota_hist.jsonl", "{\"ts\": 1000, \"profile\": \"work\", \"tier\": \"week\", \"used\": 10.0, \"resets_at\": null}\n")]);
        let c = Ctx::open_at(&t.path().join("C"), &t.path().join("home-c")).unwrap();
        run(&c, &Source::Zip(old), false).unwrap();
        assert_eq!(kept(&c), [(1_000, None, None)]);
        // a computer that continues as A takes A's readings, and brings those it read under its own id
        crate::sync::peer::identity::load(&a).unwrap();
        let mut d = Ctx::open_at(&t.path().join("D"), &t.path().join("home-d")).unwrap();
        d.settings.device_name = a.settings.device_name.clone();
        d.db.quota_point("work", "week", 40.0, None, 4_000).unwrap();
        run(&d, &Source::Zip(zip), true).unwrap();
        assert_eq!(kept(&d).into_iter().map(|k| k.1).collect::<Vec<_>>(), [s(&me), s("far"), s(&me), s(&me)]);
        let _ = crate::secrets::delete(&crate::sync::peer::identity::target(&me));
    }

    #[test]
    fn a_source_must_be_there_and_a_restore_answers_the_welcome_back_question() {
        let t = tempfile::tempdir().unwrap();
        // the command line checked the path; the window took its word and failed later with the system's text
        let gone = t.path().join("gone.zip");
        for k in ["zip", "folder"] { assert_eq!(Source::parse(&json!({k: gone})).unwrap_err().to_string(), format!("{} is not a folder or a zip", gone.display())); }
        assert_eq!(Source::parse(&json!({"zip": ""})).unwrap_err().to_string(), "give a backup zip or a sync folder");
        assert!(matches!(Source::parse(&json!({"zip": t.path()})).unwrap(), Source::Folder(_)), "what it is, not what it was called");
        let a = computer(t.path(), "A");
        let src = Source::parse(&json!({"zip": crate::backup::dir(&a).join(crate::backup::create(&a, "Manual").unwrap().name)})).unwrap();
        assert!(matches!(src, Source::Zip(_)));
        // the window marked the question answered after its restore; after `hrm restore` the next launch asked again
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        assert!(run(&b, &src, true).is_err(), "B is not named in A's backup");
        assert_eq!(b.db.kv_get("welcome:done").unwrap(), None, "a restore that was refused answers nothing");
        run(&b, &src, false).unwrap();
        assert_eq!(b.db.kv_get("welcome:done").unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let mut a = computer(t.path(), "A");
        a.settings.sync_mode = "folder".into();
        a.settings.sync_folder = shared.display().to_string();
        a.settings.archive_dir = t.path().join("chosen").display().to_string();
        a.save_settings().unwrap();
        let a = Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap();
        crate::journal::round(&a).unwrap();
        crate::backup::create(&a, "Automatic").unwrap();
        let _ = crate::secrets::delete(&crate::sync::peer::identity::target(&a.settings.device_id));
        assert!(shared.join("backups").join(&a.settings.device_id).read_dir().unwrap().count() == 1, "the backup went beside the journal");
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        let src = Source::Folder(shared.clone());
        let p = preview(&b, &src).unwrap();
        assert_eq!((p["requests"].as_i64(), p["accounts"].as_i64(), p["archived"].as_i64()), (Some(2), Some(1), Some(1)), "{p}");
        let r = run(&b, &src, false).unwrap();
        assert_eq!((r["usage"].as_i64(), r["quota"].as_i64(), r["archived"].as_i64()), (Some(2), Some(2), Some(1)), "{r}");
        let cur: i64 = b.db.with(|c| Ok(c.query_row("select seq from cursors2 where device_id=?", [&a.settings.device_id], |r| r.get(0))?)).unwrap();
        assert!(cur >= 4, "the sync merge starts after what came in here ({cur})");
        assert_eq!(run(&b, &src, false).unwrap()["usage"], 0);
    }

    #[test]
    fn a_chunk_not_read_yet_is_left_for_the_sync_merge() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let mut a = computer(t.path(), "A");
        a.settings.sync_mode = "folder".into();
        a.settings.sync_folder = shared.display().to_string();
        a.save_settings().unwrap();
        let a = Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap();
        crate::journal::round(&a).unwrap();
        // a second chunk, then the first as a placeholder that cannot be read yet
        a.db.insert_usage(&[row("claude:3", 3_000)], &Prices::new()).unwrap();
        crate::journal::round(&a).unwrap();
        let dir = shared.join("devices").join(&a.settings.device_id);
        let man = crate::util::read_json(&dir.join("manifest.json")).unwrap();
        let (first, second) = (man["chunks"][0].clone(), man["chunks"][1].clone());
        let path = dir.join("journal").join(first["file"].as_str().unwrap());
        let good = std::fs::read(&path).unwrap();
        std::fs::write(&path, "not yet").unwrap();
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        let r = run(&b, &Source::Folder(shared.clone()), false).unwrap();
        assert_eq!(r["usage"], 1, "the chunk it could read came in: {r}");
        assert_eq!(count(&b, "select count(*) from cursors2"), 1);
        assert_eq!(count(&b, "select seq from cursors2"), 0, "the cursor waits before the gap");
        // once the file is there, the merge brings it, and the later chunk adds nothing twice
        std::fs::write(&path, good).unwrap();
        let cur = crate::journal::apply_manifest(&b, &a.settings.device_id, &man, &|f| Ok(std::fs::read(dir.join("journal").join(f))?)).unwrap();
        assert_eq!(cur, second["to"].as_i64().unwrap());
        assert_eq!(count(&b, "select count(*) from usage"), 3);
        let _ = crate::secrets::delete(&crate::sync::peer::identity::target(&a.settings.device_id));
    }

    #[test]
    fn adopt_needs_the_signing_key_of_that_computer() {
        let t = tempfile::tempdir().unwrap();
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let a = computer(t.path(), "A");
        let zip = crate::backup::dir(&a).join(crate::backup::create(&a, "Manual").unwrap().name);
        let src = Source::Zip(zip);
        let _ = crate::secrets::delete(&crate::sync::peer::identity::target(&a.settings.device_id));
        // a reinstalled computer with A's name: the backup is here, the key is not
        let mut b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        b.settings.device_name = "A".into();
        b.save_settings().unwrap();
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        assert_eq!(preview(&b, &src).unwrap()["this"]["can_adopt"], false);
        let id = b.settings.device_id.clone();
        assert!(run(&b, &src, true).unwrap_err().to_string().contains("signing key of A"));
        assert_eq!(Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap().settings.device_id, id, "it stays itself");
        // as a new computer the same backup is fine
        assert_eq!(run(&b, &src, false).unwrap()["usage"], 2);
    }

    #[test]
    fn adopt_takes_the_id_and_a_new_incarnation_and_is_refused_for_a_live_peers_id() {
        let t = tempfile::tempdir().unwrap();
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let a = computer(t.path(), "A");
        crate::sync::peer::identity::load(&a).unwrap();
        let zip = crate::backup::dir(&a).join(crate::backup::create(&a, "Manual").unwrap().name);
        let src = Source::Zip(zip);
        // a fresh computer with A's name
        let mut b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        b.settings.device_name = "a".into();
        b.save_settings().unwrap();
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        let (old_id, old_inc) = (b.settings.device_id.clone(), b.settings.incarnation.clone());
        assert_eq!(preview(&b, &src).unwrap()["this"]["name"], "A");
        // refused while another computer answers to that id
        b.db.with(|c| { c.execute("insert into peers(device_id, name, last_seen) values(?, 'A', ?)", params![a.settings.device_id, now_ms()])?; Ok(()) }).unwrap();
        assert_eq!(run(&b, &src, true).unwrap_err().to_string(), "another computer uses this identity");
        b.db.with(|c| { c.execute("update peers set last_seen = 1", [])?; Ok(()) }).unwrap();
        let r = run(&b, &src, true).unwrap();
        assert_eq!((r["adopted"].as_bool(), r["usage"].as_i64()), (Some(true), Some(2)));
        let b = Ctx::open_at(&t.path().join("B"), &t.path().join("home-b")).unwrap();
        assert_eq!((b.settings.device_id.as_str(), b.settings.device_name.as_str()), (a.settings.device_id.as_str(), "A"));
        assert!(b.settings.incarnation != old_inc && b.settings.incarnation != a.settings.incarnation, "a new incarnation");
        assert_eq!(count(&b, &format!("select count(*) from usage where device = '{old_id}'")), 0, "nothing is left under the old id");
        assert_eq!(count(&b, "select count(*) from peers"), 0, "the adopted id is not a peer");
        assert_eq!(b.db.kv_get("journal:backfilled").unwrap().as_deref(), Some("0"), "the journal starts again");
        // its history is this computer's now
        assert_eq!(crate::service::overview(&b, None, None, Some("here")).unwrap().requests, 2);
        // a fresh computer with another name cannot adopt
        let c = Ctx::open_at(&t.path().join("C"), &t.path().join("home-c")).unwrap();
        assert!(run(&c, &src, true).unwrap_err().to_string().starts_with("no record of this computer's name"));
        let _ = crate::secrets::delete(&crate::sync::peer::identity::target(&a.settings.device_id));
    }
}
