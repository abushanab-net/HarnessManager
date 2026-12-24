//! The encrypted sync folder. A marker in the folder (`encrypted.json`) says that everything in it is sealed, and
//! with which recovery key, so every computer that syncs through it seals too. One that does not hold that key
//! stops there: it never writes a readable file into an encrypted folder, nor takes one from another computer.
//!
//! A sealed file is `HMFOLD1\n`, the length of a small header, the header (`{"id", "name"}`: a random id and the
//! file's place in the folder) and the content in blocks of 1 MiB, each sealed with the ring key and bound to the
//! header, its number and whether it is the last. So a file opens only where it was written, whole and in order.
//! Archive copies keep the archive's own seal (`archive::seal_copy`), and what is sealed with the vault key stays as it is.
//! File and folder names stay readable: the archive's name the project, the account and the month.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::folder::Folder;
use super::hub;
use crate::util::{now_ms, read_json, walk_files, write_atomic};
use crate::Ctx;

const MARKER: &str = "encrypted.json";
const MAGIC: &[u8] = b"HMFOLD1\n";
const BLOCK: usize = 1 << 20;
/// What sealing adds to a block: the nonce and the tag.
const EXTRA: usize = 28;
/// The encrypted folder this computer syncs through, `{folder, kid}`: a marker that vanishes does not make it readable again.
const KEPT: &str = "folder:sealed";
/// The last pass over the folder's files, `{at, left}`: `left` were still readable after it.
const PASS: &str = "folder:sealed_pass";
/// How long one round spends on sealing what was there before; the next round goes on.
const BUDGET: Duration = Duration::from_secs(45);

/// Names a key without giving anything of it away.
fn kid(key: &[u8; 32]) -> String { hex::encode(&Sha256::digest([b"hrm-folder-key".as_slice(), key].concat())[..8]) }

pub(crate) fn is_sealed(head: &[u8]) -> bool { head.starts_with(MAGIC) }

pub(super) fn sealed_file(p: &Path) -> bool {
    let mut b = [0u8; MAGIC.len()];
    std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut b)).is_ok() && is_sealed(&b)
}

/// The key this folder is sealed with, None for a readable folder. An error when it is sealed and the key is not
/// here, or when that cannot be told: the caller then writes nothing.
pub(crate) fn key(ctx: &Ctx, root: &Path) -> Result<Option<[u8; 32]>> {
    let here = root.display().to_string();
    let kept = ctx.db.kv_get(KEPT)?.and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|k| k["folder"] == here);
    let marker: Option<Value> = match std::fs::read(root.join(MARKER)) {
        Ok(b) => Some(serde_json::from_slice(&b).with_context(|| format!("{MARKER} in the sync folder does not read yet (waiting for the sync service?)"))?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("read {MARKER} in the sync folder")),
    };
    let Some(want) = marker.as_ref().or(kept.as_ref()).map(|m| m["kid"].as_str().unwrap_or("").to_string()) else {
        // the sync service may bring the other computers' files before the marker
        if super::folder::others(ctx, root).iter().any(|(_, d)| sealed_file(&d.join("device.json"))) { bail!("the sync folder is encrypted, and its {MARKER} is not here yet (waiting for the sync service?)"); }
        return Ok(None);
    };
    let keys = hub::ring_keys(ctx);
    let Some(key) = keys.iter().find(|k| kid(k) == want) else {
        if keys.is_empty() { bail!("the sync folder is encrypted: enter the recovery key shown on another computer (hrm ring enter)"); }
        bail!("the sync folder is encrypted with another recovery key than this computer's: enter that one (hrm ring enter)");
    };
    if marker.is_none() { write_marker(root, &want, &ctx.settings.device_id)?; }
    if kept.is_none_or(|k| k["kid"] != want) { keep(ctx, root, &want)?; }
    Ok(Some(*key))
}

fn keep(ctx: &Ctx, root: &Path, kid: &str) -> Result<()> {
    ctx.db.kv_set(KEPT, &json!({"folder": root.display().to_string(), "kid": kid}).to_string())?;
    ctx.db.kv_set(PASS, "")
}

/// `by`: the computer that also seals what computers that are gone left there.
fn write_marker(root: &Path, kid: &str, by: &str) -> Result<()> {
    write_atomic(&root.join(MARKER), serde_json::to_string_pretty(&json!({"v": 1, "kid": kid, "by": by,
        "note": "Harness Manager encrypts the files in this folder with your recovery key."}))?.as_bytes())
}

// ---------- one file ----------

fn bound(head: &[u8], n: u64, last: bool) -> Vec<u8> { [b"hrm-folder\n", head, &n.to_le_bytes(), &[last as u8]].concat() }

fn block(r: &mut dyn Read, size: usize) -> std::io::Result<Vec<u8>> {
    let mut b = Vec::new();
    r.take(size as u64).read_to_end(&mut b)?;
    Ok(b)
}

/// Every block with its number and whether it is the last; an empty source has one, empty.
fn blocks(r: &mut dyn Read, size: usize, mut f: impl FnMut(u64, bool, &[u8]) -> Result<()>) -> Result<()> {
    let (mut now, mut n) = (block(r, size)?, 0);
    loop {
        let next = if now.len() < size { vec![] } else { block(r, size)? };
        f(n, next.is_empty(), &now)?;
        if next.is_empty() { return Ok(()); }
        (now, n) = (next, n + 1);
    }
}

pub(super) fn seal_to(key: &[u8; 32], name: &str, r: &mut dyn Read, w: &mut dyn Write) -> Result<()> {
    let head = json!({"id": crate::util::uuid4(), "name": name}).to_string().into_bytes();
    w.write_all(MAGIC)?;
    w.write_all(&(head.len() as u32).to_le_bytes())?;
    w.write_all(&head)?;
    blocks(r, BLOCK, |n, last, b| Ok(w.write_all(&hub::seal(key, b, &bound(&head, n, last))?)?))
}

fn header(r: &mut dyn Read) -> Result<Vec<u8>> {
    let mut start = [0u8; MAGIC.len() + 4];
    r.read_exact(&mut start).context("the encrypted file is cut short")?;
    if !is_sealed(&start) { bail!("not an encrypted file"); }
    let len = u32::from_le_bytes(start[MAGIC.len()..].try_into()?) as usize;
    if len > 4096 { bail!("the encrypted file is damaged"); }
    let mut head = vec![0u8; len];
    r.read_exact(&mut head).context("the encrypted file is cut short")?;
    Ok(head)
}

/// Whether the sealed file at `p` was sealed with `key`: its first block says so.
pub(super) fn opens_with(key: &[u8; 32], p: &Path) -> Result<bool> {
    let mut r = std::fs::File::open(p)?;
    let head = header(&mut r)?;
    let b = block(&mut r, BLOCK + EXTRA)?;
    let last = block(&mut r, 1)?.is_empty();
    Ok(hub::decrypt(key, &b, &bound(&head, 0, last)).is_ok())
}

/// `name`: the place it must have been sealed for; None for a file taken out of the folder (a backup, chosen by hand).
pub(super) fn open_to(keys: &[[u8; 32]], name: Option<&str>, r: &mut dyn Read, w: &mut dyn Write) -> Result<()> {
    let head = header(r)?;
    if let Some(name) = name {
        let of = serde_json::from_slice::<Value>(&head).context("the encrypted file is damaged")?;
        if of["name"] != name { bail!("the file at {name} was written for another place in the folder; not taken"); }
    }
    let mut key: Option<&[u8; 32]> = None;
    blocks(r, BLOCK + EXTRA, |n, last, b| {
        let aad = bound(&head, n, last);
        let found = match key { Some(k) => hub::decrypt(k, b, &aad).ok().map(|p| (k, p)), None => keys.iter().find_map(|k| Some((k, hub::decrypt(k, b, &aad).ok()?))) };
        let Some((k, plain)) = found else { bail!("the encrypted file is damaged, or this computer's recovery key is not the one it was sealed with") };
        key = Some(k);
        Ok(w.write_all(&plain)?)
    })
}

/// How big a sealed file of `plain` bytes at most is.
fn sealed_size(plain: u64) -> u64 { plain + (plain / BLOCK as u64 + 1) * EXTRA as u64 + 4096 + 12 }

impl Folder<'_> {
    /// A file at `rel` (`devices/<id>/manifest.json`), sealed when the folder is.
    pub fn put(&self, rel: &str, bytes: &[u8]) -> Result<()> {
        let Some(key) = &self.key else { return write_atomic(&self.root.join(rel), bytes) };
        let mut out = Vec::with_capacity(bytes.len() + 512);
        seal_to(key, rel, &mut &bytes[..], &mut out)?;
        write_atomic(&self.root.join(rel), &out)
    }

    /// The file at `rel`, opened. In an encrypted folder a readable one counts only when it is this computer's own,
    /// not sealed yet: from any other computer it is an old version's, or not the owner's.
    pub fn get(&self, rel: &str, max: u64) -> Result<Vec<u8>> {
        let raw = crate::util::read_capped(std::fs::File::open(self.root.join(rel))?, None, sealed_size(max), rel)?;
        if !is_sealed(&raw) {
            if self.key.is_some() && rel.split('/').nth(1) != Some(&self.ctx.settings.device_id) { bail!("{rel} is not encrypted, and this sync folder is; not taken"); }
            return Ok(raw);
        }
        let Some(key) = self.key else { bail!("{rel} is encrypted") };
        let mut out = Vec::with_capacity(raw.len());
        open_to(&[key], Some(rel), &mut &raw[..], &mut out)?;
        Ok(out)
    }

    pub fn get_json(&self, rel: &str) -> Option<Value> {
        self.get(rel, 64 << 20).and_then(|b| Ok(serde_json::from_slice(&b)?))
            .map_err(|e| if self.root.join(rel).exists() { crate::log::info(&format!("sync folder: {rel}: {e:#}")) }).ok()
    }

    /// `from`, a backup, to `rel`: a block at a time, since one with transcripts is over a gigabyte. Read back before it counts.
    pub fn put_file(&self, from: &Path, rel: &str) -> Result<()> {
        let to = self.root.join(rel);
        if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
        let tmp = to.with_file_name(format!("{}.part", to.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
        let done = (|| -> Result<()> {
            let Some(key) = &self.key else { std::fs::copy(from, &tmp)?; return Ok(std::fs::rename(&tmp, &to)?) };
            let mut src = Hashing { inner: std::io::BufReader::new(std::fs::File::open(from)?), sha: Sha256::new() };
            let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
            seal_to(key, rel, &mut src, &mut out)?;
            out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
            let mut back = Hashing { inner: std::io::sink(), sha: Sha256::new() };
            open_to(&[*key], Some(rel), &mut std::io::BufReader::new(std::fs::File::open(&tmp)?), &mut back)?;
            if back.sha.finalize() != src.sha.finalize() { bail!("the encrypted copy of {rel} does not read back as written"); }
            Ok(std::fs::rename(&tmp, &to)?)
        })();
        if done.is_err() { let _ = std::fs::remove_file(&tmp); }
        done
    }
}

struct Hashing<T> { inner: T, sha: Sha256 }
impl<T: Read> Read for Hashing<T> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = self.inner.read(b)?; self.sha.update(&b[..n]); Ok(n) }
}
impl<T: Write> Write for Hashing<T> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { let n = self.inner.write(b)?; self.sha.update(&b[..n]); Ok(n) }
    fn flush(&mut self) -> std::io::Result<()> { self.inner.flush() }
}

/// A sealed file opened into this computer's own data folder for as long as it is read.
#[derive(Debug)]
pub(crate) struct Opened(pub PathBuf);
impl Drop for Opened { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }

/// `zip` opened when it is a sealed one, else None. `name`: the place in an encrypted folder it must be sealed for.
pub(crate) fn open_backup(ctx: &Ctx, zip: &Path, name: Option<&str>) -> Result<Option<Opened>> {
    if !sealed_file(zip) {
        if let Some(n) = name { bail!("{n} is not encrypted, and this sync folder is; not taken"); }
        return Ok(None);
    }
    let keys = hub::ring_keys(ctx);
    if keys.is_empty() { bail!("this backup is encrypted: enter your recovery key first (hrm ring enter)"); }
    let dir = ctx.data.join("restore-open");
    std::fs::create_dir_all(&dir)?;
    let out = Opened(dir.join(format!("{}.zip", crate::util::uuid4())));
    let mut w = std::io::BufWriter::new(std::fs::File::create(&out.0)?);
    open_to(&keys, name, &mut std::io::BufReader::new(std::fs::File::open(zip)?), &mut w)?;
    w.flush()?;
    Ok(Some(out))
}

// ---------- turning it on ----------

/// The computers in the folder that would write readable files into an encrypted one: their version does not say it
/// seals (`folder_seal` in its record). Forgotten ones do not count.
fn waiting_for(ctx: &Ctx, root: &Path) -> Vec<String> {
    let names = crate::journal::device_names(ctx);
    super::folder::others(ctx, root).into_iter().filter(|(id, d)| !crate::journal::forgotten(ctx, id).unwrap_or(false) && !sealed_file(&d.join("device.json"))).filter_map(|(id, d)| {
        let dev = read_json(&d.join("device.json")).unwrap_or(Value::Null);
        (dev["folder_seal"] != true).then(|| dev["name"].as_str().map(String::from).or_else(|| names.get(&id).cloned()).unwrap_or(id))
    }).collect()
}

/// Encrypt the sync folder: from now on every file written there is sealed, and this and the next rounds seal what is
/// there. Returns the recovery key when it was made here, to be shown once.
pub fn turn_on(ctx: &Ctx) -> Result<Option<String>> {
    if ctx.settings.sync_mode != "folder" { bail!("this computer does not sync through a folder"); }
    let root = super::folder::root(ctx)?;
    if key(ctx, &root)?.is_some() { return Ok(None); }
    let old = waiting_for(ctx, &root);
    if !old.is_empty() { bail!("update Harness Manager on {} first, then let it sync once; forget a computer you no longer use", old.join(", ")); }
    let made = hub::ring_first(ctx)?;
    let kid = kid(&hub::ring_key(ctx)?);
    write_marker(&root, &kid, &ctx.settings.device_id)?;
    keep(ctx, &root, &kid)?;
    crate::log::info("sync folder: encrypted from now on");
    Ok(made)
}

/// A folder in use is encrypted without being asked, by the app's round, once every computer in it can: by the one with
/// the lowest id, so two never make a key each. Not while a computer known through the folder is missing from it: the
/// sync service may still be bringing its files. Whether it was turned on now.
pub fn by_default(ctx: &Ctx) -> Result<bool> {
    if ctx.settings.sync_mode != "folder" { return Ok(false); }
    let root = super::folder::root(ctx)?;
    // sealed already, or with a key this computer lacks (the round says so)
    if !matches!(key(ctx, &root), Ok(None)) || !root.join("devices").join(&ctx.settings.device_id).join("device.json").exists() { return Ok(false); }
    let there: Vec<String> = super::folder::others(ctx, &root).into_iter().map(|(id, _)| id).filter(|id| !crate::journal::forgotten(ctx, id).unwrap_or(false)).collect();
    let known: Vec<String> = ctx.db.with(|c| Ok(c.prepare("select device_id from peers where transport = 'folder' and device_id not in (select device_id from forgotten)")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?))?;
    if there.iter().any(|id| *id < ctx.settings.device_id) || known.iter().any(|id| !there.contains(id)) || !waiting_for(ctx, &root).is_empty() { return Ok(false); }
    turn_on(ctx)?;
    ctx.db.event("warn", "computers", "The sync folder is now encrypted. Your other computers need the recovery key: Computers › ⋯ beside the folder › Show the recovery key…")?;
    Ok(true)
}

/// A folder nothing was written to yet: it is encrypted from the start.
pub(crate) fn fresh(root: &Path) -> bool { !root.join(MARKER).exists() && ["devices", "archive", "backups"].iter().all(|d| !root.join(d).exists()) }

/// `{on, key, left, waiting_for}`: whether the folder is encrypted, whether this computer can open it, how many files
/// are still readable (null until the first pass ends), and the computers whose version does not encrypt: they are updated
/// before it can be turned on, and what one that came later writes is not taken.
pub fn status(ctx: &Ctx) -> Value {
    let Some(root) = (ctx.settings.sync_mode == "folder").then(|| super::folder::root(ctx).ok()).flatten() else { return Value::Null };
    let k = key(ctx, &root);
    let on = !matches!(k, Ok(None));
    let pass: Value = ctx.db.kv_get(PASS).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    json!({"on": on, "key": k.is_ok_and(|k| k.is_some()), "left": if on { pass["left"].clone() } else { Value::Null }, "waiting_for": waiting_for(ctx, &root)})
}

/// What is readable in an encrypted folder, or sealed with an earlier key than the folder's, sealed in place: this
/// computer's own files, and, on the computer that turned it on, those of computers that are gone. A pass that found
/// nothing left is made again a day later, and at once when the folder's key changed.
pub(crate) fn seal_old(f: &Folder) -> Result<()> { seal_old_within(f, BUDGET) }

fn seal_old_within(f: &Folder, budget: Duration) -> Result<()> {
    let (Some(key), ctx) = (&f.key, f.ctx) else { return Ok(()) };
    let pass: Value = ctx.db.kv_get(PASS)?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    // the key every sealed file was last seen to open with
    let (now, checked) = (json!(kid(key)), &pass["kid"]);
    if pass["left"] == 0 && *checked == now && now_ms() - pass["at"].as_i64().unwrap_or(0) < 86_400_000 { return Ok(()); }
    let by_me = read_json(&f.root.join(MARKER)).is_some_and(|m| m["by"] == ctx.settings.device_id);
    let mut files: Vec<PathBuf> = vec![];
    for part in ["devices", "archive", "backups"] {
        for e in std::fs::read_dir(f.root.join(part)).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
            let id = e.file_name().to_string_lossy().to_string();
            let gone = || !f.root.join("devices").join(&id).join("device.json").exists() || crate::journal::forgotten(ctx, &id).unwrap_or(false);
            if id != ctx.settings.device_id && !(by_me && gone()) { continue; }
            // an archive copy before its sidecar: sealing the copy writes the sidecar again
            let mut here = vec![];
            walk_files(&e.path(), &|p| matches!(p.extension().and_then(|x| x.to_str()), Some("json" | "jsonl" | "zst" | "zip")), &mut here);
            here.sort_by_key(|p| p.extension().is_some_and(|x| x == "json"));
            files.extend(here);
        }
    }
    let (start, mut done, mut left) = (Instant::now(), 0, 0);
    for p in files {
        let Some(rel) = p.strip_prefix(f.root).ok().and_then(|r| r.to_str()).map(|r| r.replace('\\', "/")) else { continue };
        let archive = rel.starts_with("archive/");
        let sealed = if archive { crate::archive::is_sealed(&p) } else { sealed_file(&p) };
        if sealed && *checked == now { continue; }
        if start.elapsed() > budget { left += 1; continue; }
        if sealed && (if archive { crate::archive::opens_with(&p, key) } else { opens_with(key, &p) }).unwrap_or(false) { continue; }
        let r = if archive { crate::archive::seal_in_place(ctx, &p, key) } else {
            open_backup(ctx, &p, sealed.then_some(&rel)).and_then(|o| f.put_file(o.as_ref().map_or(&p, |o| &o.0), &rel))
        };
        match r {
            Ok(()) => done += 1,
            Err(e) if sealed => crate::log::warn(&format!("sync folder: {rel} stays sealed with another recovery key: {e:#}")),
            Err(e) => { left += 1; crate::log::warn(&format!("sync folder: {rel} is still readable: {e:#}")); }
        }
    }
    if done > 0 || left > 0 { crate::log::info(&format!("sync folder: {done} files encrypted, {left} still to do")); }
    ctx.db.kv_set(PASS, &json!({"at": now_ms(), "left": left, "kid": if left == 0 { &now } else { checked }}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::round;

    const PROMPT: &str = "rotate the staging certificates";

    fn computer(dir: &Path, name: &str, shared: &Path) -> Ctx {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let data = dir.join(name);
        let mut ctx = Ctx::open_at(&data, &dir.join(format!("home-{name}"))).unwrap();
        ctx.settings.device_name = name.into();
        ctx.settings.sync_mode = "folder".into();
        ctx.settings.sync_folder = shared.display().to_string();
        ctx.save_settings().unwrap();
        Ctx::open_at(&data, &dir.join(format!("home-{name}"))).unwrap()
    }

    /// Takes the computers' keys out of the credential store when the test ends.
    struct Keys(Vec<String>);
    impl Drop for Keys {
        fn drop(&mut self) {
            for id in &self.0 { for t in [super::super::peer::identity::target(id), hub::ring_target(id)] { let _ = crate::secrets::delete(&t); } }
        }
    }

    /// Computers A and B on one folder, A with a tagged project that says `PROMPT`.
    fn two(t: &Path) -> (PathBuf, Ctx, Ctx, Keys) {
        let shared = t.join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t, "A", &shared), computer(t, "B", &shared));
        let k = Keys(vec![a.settings.device_id.clone(), b.settings.device_id.clone()]);
        a.db.tag_set("project", "github.com/o/r", &[PROMPT.into()]).unwrap();
        (shared, a, b, k)
    }

    fn files(d: &Path) -> Vec<PathBuf> { let mut f = vec![]; walk_files(d, &|_| true, &mut f); f }

    /// Everything but the marker is sealed one way or the other, and nothing shows the text or a computer's name.
    fn nothing_readable(shared: &Path) {
        for f in files(shared) {
            if f.ends_with(MARKER) { continue; }
            let b = std::fs::read(&f).unwrap();
            assert!(sealed_file(&f) || crate::archive::is_sealed(&f), "{} is readable", f.display());
            for t in [PROMPT, "\"incarnation\"", "github.com/o/r"] { assert!(!b.windows(t.len()).any(|w| w == t.as_bytes()), "{} holds {t}", f.display()); }
        }
    }

    fn tags(c: &Ctx) -> i64 { c.db.with(|d| Ok(d.query_row("select count(*) from tags where tag = ?", [PROMPT], |r| r.get(0))?)).unwrap() }

    #[test]
    fn a_file_opens_only_whole_with_its_key_and_at_its_place() {
        let (key, other) = ([7u8; 32], [8u8; 32]);
        for n in [0, 1, BLOCK - 1, BLOCK, BLOCK + 1, 2 * BLOCK + 5] {
            let plain: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
            let mut s = vec![];
            seal_to(&key, "devices/a/x.json", &mut &plain[..], &mut s).unwrap();
            assert!(s.len() as u64 <= sealed_size(n as u64));
            let open = |keys: &[[u8; 32]], name: Option<&str>, s: &[u8]| { let mut o = vec![]; open_to(keys, name, &mut &s[..], &mut o).map(|_| o) };
            assert_eq!(open(&[other, key], Some("devices/a/x.json"), &s).unwrap(), plain, "{n}");
            assert_eq!(open(&[key], None, &s).unwrap(), plain);
            assert!(open(&[other], None, &s).is_err(), "a wrong key");
            assert!(open(&[key], Some("devices/b/x.json"), &s).is_err(), "another computer's place");
            // the name in the header is not enough: the header is sealed in
            let at = s.windows(9).position(|w| w == b"devices/a").unwrap();
            let mut forged = s.clone();
            forged[at + 8] = b'b';
            assert!(open(&[key], Some("devices/b/x.json"), &forged).is_err());
            assert!(open(&[key], None, &s[..s.len() - 1]).is_err(), "cut short");
            if n > BLOCK { assert!(open(&[key], None, &s[..s.len() - (n % BLOCK) - EXTRA]).is_err(), "its last block gone"); }
        }
    }

    #[test]
    fn turned_on_nothing_in_the_folder_is_readable_and_the_other_computer_goes_on_with_the_key() {
        let t = tempfile::tempdir().unwrap();
        let (shared, a, b, _k) = two(t.path());
        for c in [&a, &b] { round(c).unwrap(); }
        // a backup from before, on each
        let zip = crate::backup::create(&a, "Manual").unwrap();
        assert!(files(&shared).len() > 5 && !sealed_file(&shared.join("backups").join(&a.settings.device_id).join(&zip.name)));
        let made = turn_on(&a).unwrap().expect("the recovery key made here");
        assert_eq!(round(&a).unwrap()["folder_sealed"], json!({"on": true, "key": true, "left": 0, "waiting_for": []}));

        // without the key B stops, and writes nothing
        let before: Vec<_> = files(&shared.join("devices").join(&b.settings.device_id)).iter().map(|f| std::fs::read(f).unwrap()).collect();
        b.db.tag_set("project", "github.com/o/b", &["b's".into()]).unwrap();
        let st = round(&b).unwrap();
        assert!(st["error"].as_str().unwrap().contains("enter the recovery key"), "{st}");
        assert_eq!((&st["folder_sealed"]["on"], &st["folder_sealed"]["key"]), (&json!(true), &json!(false)));
        crate::backup::create(&b, "Manual").unwrap();
        assert!(!shared.join("backups").join(&b.settings.device_id).exists(), "no readable backup either");
        assert_eq!(files(&shared.join("devices").join(&b.settings.device_id)).iter().map(|f| std::fs::read(f).unwrap()).collect::<Vec<_>>(), before);
        // nor with another key
        hub::ring_make(&b).unwrap();
        assert!(round(&b).unwrap()["error"].as_str().unwrap().contains("another recovery key"));

        hub::ring_enter(&b, &made).unwrap();
        let st = round(&b).unwrap();
        assert_eq!((&st["error"], &st["folder_sealed"]["left"]), (&Value::Null, &json!(0)), "{st}");
        nothing_readable(&shared);
        a.db.tag_set("project", "github.com/o/two", &[PROMPT.into()]).unwrap();
        for c in [&a, &b] { round(c).unwrap(); }
        assert_eq!(tags(&b), 2, "what A writes sealed arrives");
        nothing_readable(&shared);
        // the sealed backup, read from the folder and taken out of it
        let src = shared.join("backups").join(&a.settings.device_id).join(&zip.name);
        let out = t.path().join("taken out.zip");
        std::fs::copy(&src, &out).unwrap();
        for s in [crate::restore::Source::Zip(out), crate::restore::Source::Folder(shared.clone())] {
            let p = crate::restore::preview(&b, &s).unwrap();
            assert!(p["unreadable"].as_array().is_none_or(|u| u.is_empty()), "{p}");
        }
        assert_eq!(files(&b.data.join("restore-open")).len(), 0, "the opened copy goes with the read");
    }

    /// Two computers each made a key for the same folder; the one that goes on with the other's brings its files along.
    #[test]
    fn files_sealed_with_an_earlier_key_are_sealed_again_with_the_folders() {
        let t = tempfile::tempdir().unwrap();
        let (shared, a, b, _k) = two(t.path());
        turn_on(&a).unwrap();
        round(&a).unwrap();
        let zip = crate::backup::create(&a, "Manual").unwrap();
        let me = &a.settings.device_id;
        let copy = shared.join("archive").join(me).join("r").join("2026-01").join("s.jsonl.zst");
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::write(&copy, zstd::encode_all(PROMPT.as_bytes(), 3).unwrap()).unwrap();
        let side = crate::archive::sidecar(&copy);
        crate::archive::write_sidecar(&a, &side, &json!({"source_sha256": crate::util::sha256_hex(PROMPT.as_bytes())})).unwrap();
        crate::archive::seal_in_place(&a, &copy, &hub::ring_key(&a).unwrap()).unwrap();
        // the sync service keeps the marker of B, which found the folder empty
        let made = hub::ring_make(&b).unwrap();
        write_marker(&shared, &kid(&hub::ring_key(&b).unwrap()), &b.settings.device_id).unwrap();
        assert!(round(&a).unwrap()["error"].as_str().unwrap().contains("another recovery key"));
        hub::ring_enter(&a, &made).unwrap();
        let st = round(&a).unwrap();
        assert_eq!((&st["error"], &st["folder_sealed"]["left"]), (&Value::Null, &json!(0)), "{st}");
        round(&b).unwrap();
        assert_eq!(tags(&b), 1, "the history of A arrives");
        // B holds the folder's key alone
        let key = hub::ring_key(&b).unwrap();
        for f in files(&shared.join("devices").join(me)) { assert!(opens_with(&key, &f).unwrap(), "{}", f.display()); }
        open_backup(&b, &shared.join("backups").join(me).join(&zip.name), None).unwrap().unwrap();
        let info = crate::archive::read_sidecar(&b, &side).unwrap();
        assert_eq!(info["sha256"], crate::util::sha256_hex(&std::fs::read(&copy).unwrap()));
        assert_eq!(zstd::decode_all(&crate::archive::unseal_copy(&b, std::fs::read(&copy).unwrap()).unwrap()[..]).unwrap(), PROMPT.as_bytes());
    }

    #[test]
    fn a_recovery_key_that_does_not_read_just_now_is_not_replaced() {
        let t = tempfile::tempdir().unwrap();
        let (shared, a, _b, _k) = two(t.path());
        round(&a).unwrap();
        hub::ring_make(&a).unwrap();
        let (target, was) = (hub::ring_target(&a.settings.device_id), hub::ring_key(&a).unwrap());
        let (user, kept) = crate::secrets::read(&target).unwrap();
        crate::secrets::delete(&target).unwrap(); // a locked keychain reads the same
        assert!(turn_on(&a).unwrap_err().to_string().contains("cannot be read just now"));
        assert!(!hub::has_ring(&a) && !shared.join(MARKER).exists(), "no new key, and the folder stays as it was");
        crate::secrets::write(&target, &user, &kept).unwrap();
        assert!(turn_on(&a).unwrap().is_none(), "with the key back, it is the one used");
        assert_eq!(hub::ring_key(&a).unwrap(), was);
    }

    #[test]
    fn another_computers_file_that_is_swapped_or_readable_is_not_taken() {
        let t = tempfile::tempdir().unwrap();
        let (shared, a, b, _k) = two(t.path());
        for c in [&a, &b] { round(c).unwrap(); }
        let made = turn_on(&a).unwrap().unwrap();
        hub::ring_enter(&b, &made).unwrap();
        for c in [&a, &b] { round(c).unwrap(); }
        let root = shared.clone();
        let f = Folder::open(&b, &root).unwrap();
        let (ra, rb) = (format!("devices/{}/device.json", a.settings.device_id), format!("devices/{}/device.json", b.settings.device_id));
        assert_eq!(f.get_json(&ra).unwrap()["name"], "A");
        std::fs::copy(shared.join(&rb), shared.join(&ra)).unwrap();
        assert!(f.get(&ra, 1 << 20).unwrap_err().to_string().contains("another place"));
        std::fs::write(shared.join(&ra), json!({"name": "not A"}).to_string()).unwrap();
        assert!(f.get(&ra, 1 << 20).unwrap_err().to_string().contains("not encrypted"));
        // the marker taken away does not make the folder readable again
        std::fs::remove_file(shared.join(MARKER)).unwrap();
        round(&b).unwrap();
        assert!(shared.join(MARKER).exists() && sealed_file(&shared.join(&rb)));
        // a computer that never saw it, before the marker arrives: it waits
        std::fs::remove_file(shared.join(MARKER)).unwrap();
        let c = computer(t.path(), "C", &shared);
        let _kc = Keys(vec![c.settings.device_id.clone()]);
        assert!(round(&c).unwrap()["error"].as_str().unwrap().contains("not here yet"));
        assert!(!shared.join("devices").join(&c.settings.device_id).exists());
    }

    #[test]
    fn it_waits_for_a_computer_on_an_older_version_and_names_it() {
        let t = tempfile::tempdir().unwrap();
        let (shared, a, b, _k) = two(t.path());
        for c in [&a, &b] { round(c).unwrap(); }
        let old = shared.join("devices").join("old-1");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("device.json"), json!({"id": "old-1", "name": "LAPTOP"}).to_string()).unwrap();
        assert!(turn_on(&a).unwrap_err().to_string().contains("update Harness Manager on LAPTOP"));
        assert!(!shared.join(MARKER).exists() && !hub::has_ring(&a));
        std::fs::remove_dir_all(&old).unwrap();
        turn_on(&a).unwrap();
        // one that comes later is named still
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("device.json"), json!({"id": "old-1", "name": "LAPTOP"}).to_string()).unwrap();
        assert_eq!(status(&a)["waiting_for"], json!(["LAPTOP"]));
    }

    #[test]
    fn a_conversion_that_is_stopped_goes_on_and_a_gone_computers_files_are_sealed_too() {
        let t = tempfile::tempdir().unwrap();
        let (shared, a, _b, _k) = two(t.path());
        round(&a).unwrap();
        // an archive copy and its sidecar of this computer, and a gone one's; one is damaged
        let copy = zstd::encode_all(PROMPT.as_bytes(), 3).unwrap();
        let put = |id: &str, name: &str, sha: &str| {
            let d = shared.join("archive").join(id).join("r").join("2026-01");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(format!("{name}.jsonl.zst")), &copy).unwrap();
            std::fs::write(d.join(format!("{name}.json")), json!({"sha256": sha, "source_sha256": crate::util::sha256_hex(PROMPT.as_bytes()), "title": PROMPT}).to_string()).unwrap();
            d.join(format!("{name}.jsonl.zst"))
        };
        let good = crate::util::sha256_hex(&copy);
        let (mine, gone, bad) = (put(&a.settings.device_id, "s", &good), put("gone-1", "s", &good), put("gone-1", "bad", "00"));
        turn_on(&a).unwrap();
        let f = Folder::open(&a, &shared).unwrap();
        seal_old_within(&f, Duration::ZERO).unwrap();
        assert!(status(&a)["left"].as_i64().unwrap() > 5, "no time, nothing done, and it is counted");
        // stopped between a copy and its sidecar
        let key = f.key.unwrap();
        crate::archive::seal_in_place(&a, &mine, &key).unwrap();
        std::fs::write(mine.with_extension("").with_extension("json"), json!({"sha256": good, "source_sha256": crate::util::sha256_hex(PROMPT.as_bytes())}).to_string()).unwrap();
        seal_old(&f).unwrap();
        assert_eq!(status(&a)["left"], 2, "the damaged copy and its sidecar are left as they are");
        assert!(!crate::archive::is_sealed(&bad));
        for c in [&mine, &gone] {
            let side = crate::archive::read_sidecar(&a, &c.with_extension("").with_extension("json")).unwrap();
            let now = std::fs::read(c).unwrap();
            assert!(crate::archive::is_sealed(c) && side["sha256"] == crate::util::sha256_hex(&now), "{side}");
        }
        std::fs::remove_dir_all(bad.parent().unwrap()).unwrap();
        seal_old(&f).unwrap();
        nothing_readable(&shared);
    }

    #[test]
    fn a_folder_in_use_is_encrypted_by_one_computer_once_all_are_there_and_can() {
        let t = tempfile::tempdir().unwrap();
        let (shared, a, b, _k) = two(t.path());
        assert!(!by_default(&a).unwrap(), "nothing of it is there yet");
        for c in [&a, &b, &a] { round(c).unwrap(); }
        let (first, second) = if a.settings.device_id < b.settings.device_id { (&a, &b) } else { (&b, &a) };
        assert!(!by_default(second).unwrap(), "the other one does it");
        let old = shared.join("devices").join("zz-old");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("device.json"), json!({"id": "zz-old", "name": "LAPTOP"}).to_string()).unwrap();
        assert!(!by_default(first).unwrap(), "an older version is there");
        std::fs::remove_dir_all(&old).unwrap();
        let (dir, away) = (shared.join("devices").join(&second.settings.device_id), t.path().join("away"));
        std::fs::rename(&dir, &away).unwrap();
        assert!(!by_default(first).unwrap(), "one it knows is not there yet");
        std::fs::rename(&away, &dir).unwrap();
        assert!(!hub::has_ring(first) && by_default(first).unwrap() && !by_default(first).unwrap());
        round(first).unwrap();
        assert_eq!(status(first)["left"], 0);
        assert!(!by_default(second).unwrap() && !hub::has_ring(second), "it waits for the key, and makes none");
    }

    #[test]
    fn a_new_folder_is_encrypted_from_the_start_and_one_in_use_is_left_as_it_is() {
        let t = tempfile::tempdir().unwrap();
        let (shared, a, b, _k) = two(t.path());
        round(&a).unwrap();
        let new = t.path().join("new");
        std::fs::create_dir_all(&new).unwrap();
        let set = |c: &Ctx, d: &Path| crate::service::computers_set(c, &json!({"sync_mode": "folder", "sync_folder": d.display().to_string()})).unwrap();
        let a = set(&a, &new);
        round(&a).unwrap();
        assert_eq!(status(&a)["on"], true);
        nothing_readable(&new);
        let other = t.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        let b = set(&set(&b, &other), &shared);
        assert_eq!(status(&b)["on"], false, "the folder A used stays readable until its owner says so");
    }
}
