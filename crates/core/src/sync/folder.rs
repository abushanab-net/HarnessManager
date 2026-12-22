//! The "folder" transport: a shared folder (OneDrive, Google Drive, SMB, a NAS) holding one folder per
//! computer: its journal chunks and manifest, what it knows (`device.json`) and what runs on it (`presence.json`).
//! Nothing in it is encrypted: the folder is the owner's. What another computer acts on (chunks, device records,
//! messages) is signed all the same.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde_json::{json, Value};

use crate::projects::Resolver;
use crate::util::{now_ms, read_json, write_atomic};
use crate::{harness, Ctx};

/// The sync folder, checked to be there: a drive that is not mounted must not look like an empty one.
pub fn root(ctx: &Ctx) -> Result<PathBuf> {
    let p = PathBuf::from(&ctx.settings.sync_folder);
    if ctx.settings.sync_folder.is_empty() || !p.is_absolute() { bail!("choose the folder to sync through on the Computers page"); }
    if !p.is_dir() { bail!("the sync folder {} is not reachable", p.display()); }
    Ok(p)
}

/// This computer's folder in it.
pub fn mine(ctx: &Ctx, root: &Path) -> PathBuf { root.join("devices").join(&ctx.settings.device_id) }

/// Every other computer's folder: (device id, folder).
pub fn others(ctx: &Ctx, root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(root.join("devices")) else { return vec![] };
    let mut v: Vec<(String, PathBuf)> = rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| {
        let id = e.file_name().to_str()?.to_string();
        (id != ctx.settings.device_id).then(|| (id, e.path()))
    }).collect();
    v.sort();
    v
}

/// The folder as a source: each computer's own manifest, chunk files and `presence.json`, as it wrote them.
pub struct Folder<'a> {
    pub ctx: &'a Ctx,
    pub root: &'a Path,
}

impl crate::journal::Source for Folder<'_> {
    fn manifest(&self, origin: &str, _incarnation: &str, _since: i64) -> Result<Option<Value>> { Ok(read_manifest(&self.root.join("devices").join(origin))) }

    fn read(&self, origin: &str, file: &str) -> Result<Vec<u8>> {
        crate::util::read_capped(std::fs::File::open(self.root.join("devices").join(origin).join("journal").join(file))?, None, crate::journal::MAX_CHUNK_READ, file)
    }

    fn presence(&self) -> Result<Vec<(String, Value)>> {
        Ok(others(self.ctx, self.root).into_iter().filter_map(|(id, dir)| Some((id, read_json(&dir.join("presence.json"))?))).collect())
    }

    fn needs_key(&self) -> bool { false }

    fn refills(&self, _: &str) -> Option<&'static str> { Some("folder") }
}

pub fn write_chunk(dir: &Path, name: &str, bytes: &[u8]) -> Result<()> { write_atomic(&dir.join("journal").join(name), bytes) }

pub fn read_manifest(dir: &Path) -> Option<Value> { read_json(&dir.join("manifest.json")) }

pub fn write_manifest(dir: &Path, m: &Value) -> Result<()> { write_atomic(&dir.join("manifest.json"), serde_json::to_string_pretty(m)?.as_bytes()) }

/// The folders this computer worked in, from the usage added up by day: a few thousand rows, where the requests
/// themselves are over a million, read at every round.
pub(crate) const FOLDERS_HERE: &str = "select distinct project from usage_day where device = ? and project <> '' order by project";

/// `device.json`: who this computer is, where its projects live (so "resume here" can map them later), and its
/// key, signed by it so the record stands alone wherever it travels.
pub fn device_record(ctx: &Ctx) -> Result<Value> {
    let reg = ctx.registry()?;
    let dirs: Vec<String> = ctx.db.read(|c| {
        let mut st = c.prepare(FOLDERS_HERE)?;
        let v = st.query_map([&ctx.db.device], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })?;
    let mut res = Resolver::of(ctx, &reg.projects);
    // in one order every time: the record is sent again when its text changes
    let roots: std::collections::BTreeMap<String, String> = crate::projects::roots_by_key(dirs.iter().map(|d| res.resolve(d)).filter(|i| !i.remembered)).into_iter().collect();
    let me = crate::sync::peer::identity::load(ctx)?;
    let merges = crate::projects::merges(&reg);
    let proof = crate::projects::merges_proof(ctx, &ctx.settings.device_id, &me.pubkey(), &merges);
    let mut v = json!({"id": ctx.settings.device_id, "name": ctx.settings.device_name, "os": std::env::consts::OS, "app_version": env!("CARGO_PKG_VERSION"),
        "incarnation": ctx.settings.incarnation, "roots": roots, "merges": merges, "merges_proof": proof, "updated_at": now_ms()});
    me.sign_record(&mut v);
    Ok(v)
}

pub fn write_device(ctx: &Ctx, root: &Path) -> Result<()> {
    write_atomic(&mine(ctx, root).join("device.json"), serde_json::to_string_pretty(&device_record(ctx)?)?.as_bytes())
}

/// What runs here now and the last five minutes' pace, for the other computers' live views.
pub fn presence(ctx: &Ctx) -> Result<Value> {
    let reg = ctx.registry()?;
    let mut res = Resolver::of(ctx, &reg.projects);
    // each account looks for its consoles side by side, as the account list does
    let found: Vec<(&crate::registry::Profile, Vec<crate::RunningConsole>)> = std::thread::scope(|s| {
        let hs: Vec<_> = reg.profiles.iter().map(|p| s.spawn(move || (p, harness::of(p).running(ctx, p)))).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let running: Vec<Value> = found.iter().flat_map(|(p, rs)| rs.iter().map(|r| {
        let info = res.resolve(r.cwd.as_deref().unwrap_or(""));
        json!({"profile": p.name, "harness": p.harness, "project": info.key, "project_name": info.name, "session_id": r.session_id, "cwd": r.cwd, "started_at": r.started_at})
    }).collect::<Vec<_>>()).collect();
    let now = now_ms();
    let (accounts, total) = ctx.db.with(|c| {
        let mut st = c.prepare("select profile, sum(input + output + cache_read + cache_write), count(*) from usage where ts >= ? and device = ? group by profile")?;
        let mut total = 0i64;
        let accounts: serde_json::Map<String, Value> = st.query_map(rusqlite::params![now - 300_000, ctx.db.device], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))?
            .flatten().map(|(p, t, n)| { total += t; (p, json!({"tokens_5m": t, "requests_5m": n})) }).collect();
        Ok((accounts, total))
    })?;
    Ok(json!({"at": now, "app_version": env!("CARGO_PKG_VERSION"), "running": running, "accounts": accounts, "tps_5m": total as f64 / 300.0}))
}

/// Messages between computers through the folder: this computer's post (`mail.json`), signed, written when it changed;
/// every other computer's read, and taken when it is signed as that computer's (`mail::take_folder_post`).
pub fn mail(ctx: &Ctx, root: &Path) -> Result<()> {
    let file = mine(ctx, root).join("mail.json");
    let post = crate::mail::signed_post(ctx)?;
    if std::fs::read(&file).ok().as_deref() != Some(&post[..]) { write_atomic(&file, &post)?; }
    for (id, dir) in others(ctx, root) {
        if let Some(p) = read_json(&dir.join("mail.json")) {
            if let Err(e) = crate::mail::take_folder_post(ctx, &id, &p) { crate::log::warn(&format!("mail: {id} in the folder: {e:#}")); }
        }
    }
    Ok(())
}

pub fn write_presence(ctx: &Ctx, root: &Path) -> Result<()> {
    if !ctx.settings.sync_presence { return Ok(()); }
    write_atomic(&mine(ctx, root).join("presence.json"), presence(ctx)?.to_string().as_bytes())
}
