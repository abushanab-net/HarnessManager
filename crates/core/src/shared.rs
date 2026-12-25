//! The shared layer: a Claude profile uses the main profile's skills, plugins, rules, CLAUDE.md, settings and
//! MCP servers, while its login, history and usage stay its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::util::{write_atomic, write_atomic_config, write_atomic_private};

/// Folders linked to the main profile. `projects/` is deliberately not linked, so usage stays per account.
pub const LINKED: &[&str] = &["skills", "commands", "agents", "plugins", "rules", "output-styles"];

/// Settings that point at a login; never mirrored into a profile, nor is any variable in `claude::CONFLICTING`.
const STRIP_KEYS: &[&str] = &["apiKeyHelper", "forceLoginMethod", "forceLoginOrgUUID"];

#[derive(Default, Serialize, Deserialize)]
struct MirrorState {
    /// Each setting last mirrored, as its `sum`: a setting or a server's config can hold a key, so no value is kept.
    #[serde(default)]
    settings_sum: BTreeMap<String, String>,
    #[serde(default)]
    mcp: Vec<String>,
    /// The config last mirrored for each of `mcp`: a server whose config differs now was changed by the profile.
    #[serde(default)]
    mcp_sum: BTreeMap<String, String>,
    /// What earlier versions kept, the values themselves: read once (`moved_over`), not written again.
    #[serde(default, skip_serializing)]
    settings: Map<String, Value>,
    #[serde(default, skip_serializing)]
    mcp_cfg: Map<String, Value>,
}

impl MirrorState {
    fn moved_over(mut self) -> MirrorState {
        for (k, v) in std::mem::take(&mut self.settings) { self.settings_sum.entry(k).or_insert(sum(&v)); }
        for (k, v) in std::mem::take(&mut self.mcp_cfg) { self.mcp_sum.entry(k).or_insert(sum(&v)); }
        self
    }
}

/// The SHA-256 of a value, the same in whatever order its keys were written.
fn sum(v: &Value) -> String {
    let mut v = v.clone();
    v.sort_all_objects();
    crate::util::sha256_hex(v.to_string().as_bytes())
}

pub fn link_dir(src: &Path, dst: &Path) -> Result<()> {
    #[cfg(windows)]
    { junction::create(src, dst)?; }
    #[cfg(unix)]
    { std::os::unix::fs::symlink(src, dst)?; }
    Ok(())
}

pub fn is_link(p: &Path) -> bool {
    #[cfg(windows)]
    { junction::exists(p).unwrap_or(false) || std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false) }
    #[cfg(unix)]
    { std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false) }
}

pub fn remove_link(p: &Path) -> Result<()> {
    #[cfg(windows)]
    { if junction::exists(p).unwrap_or(false) { junction::delete(p)?; } std::fs::remove_dir(p).or_else(|_| std::fs::remove_file(p))?; }
    #[cfg(unix)]
    { std::fs::remove_file(p)?; }
    Ok(())
}

fn strip(settings: &Map<String, Value>) -> Map<String, Value> {
    let mut s = settings.clone();
    for k in STRIP_KEYS { s.remove(*k); }
    if let Some(Value::Object(env)) = s.get_mut("env") {
        for k in crate::harness::claude::CONFLICTING { env.remove(*k); }
    }
    s
}

/// A JSON object file, None when it is missing or empty. Claude Code rewrites these files while it runs, so a
/// half-written file is read again for a moment; if it stays broken this fails instead of rebuilding the file
/// from scratch, which would lose the login and settings in it.
fn read_obj(path: &Path) -> Result<Option<Map<String, Value>>> {
    for _ in 0..10 {
        let text = crate::util::read_or_empty(path)?;
        if !text.trim().is_empty() {
            if let Ok(Value::Object(m)) = serde_json::from_str(&text) { return Ok(Some(m)); }
        } else if !path.exists() {
            return Ok(None);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let text = crate::util::read_or_empty(path)?;
    if text.trim().is_empty() { return Ok(None); }
    anyhow::bail!("{} is not a valid JSON object; left unchanged", path.display())
}

/// Bring one Claude profile home in step with the main profile. Safe to run again at any time.
pub fn sync_claude(main_home: &Path, main_json: &Path, prof: &Path) -> Result<()> {
    std::fs::create_dir_all(prof)?;

    for d in LINKED {
        let src = main_home.join(d);
        let dst = prof.join(d);
        if !src.is_dir() || is_link(&dst) {
            continue;
        }
        let empty = std::fs::read_dir(&dst).map(|mut r| r.next().is_none()).unwrap_or(false);
        // a folder the profile already has with its own content: left alone
        if dst.exists() && !empty {
            continue;
        }
        if empty { std::fs::remove_dir(&dst)?; }
        link_dir(&src, &dst)?;
    }

    // CLAUDE.md: one import line, unless the profile wrote its own
    let main_md = main_home.join("CLAUDE.md");
    let own_md = prof.join("CLAUDE.md");
    // (a link to the main file follows it already, and writing the import through it would replace the main text)
    if main_md.exists() && !(cfg!(unix) && is_link(&own_md)) {
        let import = format!("@{}\n", main_md.display());
        let own = std::fs::read_to_string(&own_md);
        let main_text = std::fs::read_to_string(&main_md).unwrap_or_default();
        // a file that is there but does not read (saved as UTF-16, held by another program) is the profile's own: left alone
        if matches!(&own, Err(e) if e.kind() == std::io::ErrorKind::NotFound) || own.is_ok_and(|o| o == main_text) {
            write_atomic(&own_md, import.as_bytes())?;
        }
    }

    let state_path = prof.join(".mirror-state.json");
    let mut state: MirrorState = match read_obj(&state_path)? {
        Some(m) => serde_json::from_value::<MirrorState>(Value::Object(m)).with_context(|| format!("{} is damaged; left unchanged", state_path.display()))?.moved_over(),
        None => MirrorState::default(),
    };

    // settings.json: per-key three-way merge; keys the profile changed itself win
    let main_settings = read_obj(&main_home.join("settings.json"))?.map(|m| strip(&m)).unwrap_or_default();
    let own_path = prof.join("settings.json");
    // the account's settings are a link to the main ones: they follow by themselves, and what is taken out for an
    // account must not be taken out of the main file through it
    let own_linked = cfg!(unix) && is_link(&own_path) && std::fs::canonicalize(&own_path).ok() == std::fs::canonicalize(main_home.join("settings.json")).ok();
    let own_sig = crate::util::file_sig(&own_path);
    let mut own = read_obj(&own_path)?.unwrap_or_default();
    let mut keys: Vec<String> = main_settings.keys().cloned().collect();
    keys.extend(state.settings_sum.keys().cloned());
    keys.sort();
    keys.dedup();
    let mut changed = false;
    for k in keys {
        let base = state.settings_sum.get(&k);
        let cur = own.get(&k);
        let fresh = cur.is_none() && base.is_none();
        if cur.map(sum).as_ref() != base && !fresh { continue; }
        match main_settings.get(&k) {
            Some(v) => { if cur != Some(v) { own.insert(k.clone(), v.clone()); changed = true; } }
            None => { if own.remove(&k).is_some() { changed = true; } }
        }
    }
    let unchanged_since_read = !own_linked && crate::util::file_sig(&own_path) == own_sig;
    if (changed || !own_path.exists() && !own.is_empty()) && unchanged_since_read {
        write_atomic_config(&own_path, serde_json::to_string_pretty(&Value::Object(own))?.as_bytes())?;
    }
    if unchanged_since_read {
        state.settings_sum = main_settings.iter().map(|(k, v)| (k.clone(), sum(v))).collect();
        // #100: saved now, so a failure in the MCP part below cannot leave these keys unsynced for good
        write_atomic_private(&state_path, serde_json::to_string_pretty(&state)?.as_bytes())?;
    }

    // MCP servers: mirror the main list; remove only names this mirror wrote before
    let main_mcp = read_obj(main_json)?.and_then(|v| v.get("mcpServers").and_then(|m| m.as_object().cloned())).unwrap_or_default();
    let pj_path = prof.join(".claude.json");
    let pj_sig = crate::util::file_sig(&pj_path);
    let pj_read = read_obj(&pj_path)?;
    // an existing file that reads as empty may be one Claude Code is about to write again: leave it this time
    if pj_read.is_none() && pj_path.exists() { return Ok(()); }
    let mut pj = pj_read.unwrap_or_else(|| {
        let mut m = Map::new();
        m.insert("hasCompletedOnboarding".into(), Value::Bool(true));
        m
    });
    let mut servers = pj.get("mcpServers").and_then(|m| m.as_object().cloned()).unwrap_or_default();
    let before = servers.clone();
    // ours: this mirror wrote it and the profile has not changed it since (older states kept no configs)
    let ours = |name: &str, cur: &Value| state.mcp.iter().any(|n| n == name) && state.mcp_sum.get(name).map(|l| *l == sum(cur)).unwrap_or(true);
    let mut written = vec![];
    let mut written_sum = BTreeMap::new();
    for (name, cfg) in &main_mcp {
        match servers.get(name) {
            // the profile's own server with that name, or its own copy of the same one: never claimed
            Some(existing) if !ours(name, existing) => continue,
            _ => {
                servers.insert(name.clone(), cfg.clone());
                written.push(name.clone());
                written_sum.insert(name.clone(), sum(cfg));
            }
        }
    }
    for name in &state.mcp {
        if !main_mcp.contains_key(name) && servers.get(name).map(|cur| ours(name, cur)).unwrap_or(false) { servers.remove(name); }
    }
    if crate::util::file_sig(&pj_path) != pj_sig { return Ok(()); } // Claude Code wrote it meanwhile: next time
    if servers != before || !pj_path.exists() {
        pj.insert("mcpServers".into(), Value::Object(servers));
        write_atomic_config(&pj_path, serde_json::to_string_pretty(&Value::Object(pj))?.as_bytes())?;
    }
    state.mcp = written;
    state.mcp_sum = written_sum;
    write_atomic_private(&state_path, serde_json::to_string_pretty(&state)?.as_bytes())?;
    Ok(())
}

/// Claude Code uses an API key from the environment only when the key's last 20 characters are listed under
/// `customApiKeyResponses.approved` in `.claude.json`. Otherwise it asks, "No" is the default answer, and a
/// declined key means its login screen at every start. The account was added to use this key, so approve it.
pub fn approve_claude_key(pj_path: &Path, key: &str) -> Result<()> {
    let key = key.trim();
    let tail = Value::from(key.get(key.len().saturating_sub(20)..).unwrap_or(key));
    let sig = crate::util::file_sig(pj_path);
    let mut pj = match read_obj(pj_path)? {
        Some(m) => m,
        None if pj_path.exists() => return Ok(()), // Claude Code is about to write it again: next launch
        None => Map::from_iter([("hasCompletedOnboarding".to_string(), Value::Bool(true))]),
    };
    let list = |k: &str| pj.get("customApiKeyResponses").and_then(|r| r.get(k)).and_then(|a| a.as_array().cloned()).unwrap_or_default();
    let (mut approved, mut rejected) = (list("approved"), list("rejected"));
    if approved.contains(&tail) { return Ok(()); }
    rejected.retain(|v| v != &tail);
    approved.push(tail);
    pj.insert("customApiKeyResponses".into(), serde_json::json!({"approved": approved, "rejected": rejected}));
    if crate::util::file_sig(pj_path) != sig { return Ok(()); } // Claude Code wrote it meanwhile: next launch
    write_atomic_config(pj_path, serde_json::to_string_pretty(&Value::Object(pj))?.as_bytes())
}

/// Claude Code keeps the folders it was told to trust per account, so a folder trusted under one account is asked about
/// again under the next, and a session nobody watches waits there. When one of the `others` trusts `folder` or a folder
/// above it (Claude Code's own rule), the account at `own` takes that answer. A folder never trusted still asks.
/// The home folder and what is above it never count: Claude Code trusts those for one session only.
pub fn carry_claude_trust(own: &Path, others: &[PathBuf], folder: &Path, home: &Path) -> Result<bool> {
    let key = |p: &str| {
        let n = crate::projects::normalize(p);
        PathBuf::from(if cfg!(windows) { n.to_lowercase() } else { n })
    };
    let (dir, home) = (key(&folder.to_string_lossy()), key(&home.to_string_lossy()));
    if !dir.is_absolute() || home.starts_with(&dir) { return Ok(false); }
    let trusts = |doc: &Map<String, Value>| doc.get("projects").and_then(Value::as_object).is_some_and(|m| m.iter().any(|(k, v)| {
        let k = key(k);
        v["hasTrustDialogAccepted"] == true && k.is_absolute() && dir.starts_with(&k) && !home.starts_with(&k)
    }));
    let sig = crate::util::file_sig(own);
    let Some(mut doc) = read_obj(own)? else { return Ok(false) };
    if trusts(&doc) { return Ok(false); }
    // another account's file that does not read just now says nothing
    if !others.iter().any(|f| read_obj(f).ok().flatten().is_some_and(|d| trusts(&d))) { return Ok(false); }
    let name = crate::projects::normalize(&folder.to_string_lossy());
    let name = if cfg!(windows) { name.replace('\\', "/") } else { name }; // as Claude Code writes it
    let Some(projects) = doc.entry("projects").or_insert_with(|| Value::Object(Map::new())).as_object_mut() else { return Ok(false) };
    let Some(entry) = projects.entry(name).or_insert_with(|| Value::Object(Map::new())).as_object_mut() else { return Ok(false) };
    entry.insert("hasTrustDialogAccepted".into(), Value::Bool(true));
    if crate::util::file_sig(own) != sig { return Ok(false); } // Claude Code wrote it meanwhile: next launch
    write_atomic_config(own, serde_json::to_string_pretty(&Value::Object(doc))?.as_bytes())?;
    Ok(true)
}

/// Replace folders the old PowerShell launcher copied into a profile with links to the main profile.
/// Copies are moved to `<profile>/.hrm-backup/<name>` first.
pub fn relink_copies(main_home: &Path, prof: &Path) -> Result<Vec<String>> {
    let mut done = vec![];
    for d in LINKED {
        let src = main_home.join(d);
        let dst = prof.join(d);
        if !src.is_dir() || !dst.exists() || is_link(&dst) { continue; }
        let backup = prof.join(".hrm-backup");
        std::fs::create_dir_all(&backup)?;
        let mut target = backup.join(d);
        if target.exists() { target = backup.join(format!("{d}-{}", crate::util::now_ms())); }
        std::fs::rename(&dst, &target)?;
        link_dir(&src, &dst)?;
        done.push(d.to_string());
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_folder_trusted_under_one_claude_account_is_trusted_under_the_next() {
        let t = tempfile::tempdir().unwrap();
        let (root, own, other) = (t.path(), t.path().join("own.json"), t.path().join("other.json"));
        let home = root.join("home");
        let key = |p: &Path| p.to_string_lossy().replace('\\', "/");
        let trust = |p: &Path, yes: bool| std::fs::write(&other, json!({"projects": {key(p): {"hasTrustDialogAccepted": yes}}}).to_string()).unwrap();
        let carry = |dir: &Path| carry_claude_trust(&own, std::slice::from_ref(&other), dir, &home).unwrap();
        let (work, app) = (root.join("work"), root.join("work").join("app"));

        trust(&work, true);
        assert!(!carry(&app) && !own.exists(), "an account without its file is left to Claude Code");

        let before = json!({"oauthAccount": {"accountUuid": "u1"}, "projects": {key(&app): {"history": ["one"], "hasTrustDialogAccepted": false}}}).to_string();
        std::fs::write(&own, &before).unwrap();
        for (dir, yes) in [(&work, false), (&root.join("work2"), true), (&app.join("sub"), true), (&home, true), (&root.to_path_buf(), true)] {
            trust(dir, yes);
            assert!(!carry(&app), "{}", dir.display());
        }
        // what is above the home folder, or the home folder itself, trusts nothing
        assert_eq!(std::fs::read_to_string(&own).unwrap(), before);
        trust(&home, true);
        assert!(!carry(&home) && !carry(&home.join("x")) && !carry(root));

        trust(&work, true);
        assert!(carry(&app));
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(&own).unwrap()).unwrap();
        assert_eq!(doc, json!({"oauthAccount": {"accountUuid": "u1"}, "projects": {key(&app): {"history": ["one"], "hasTrustDialogAccepted": true}}}));
        assert!(!carry(&app), "nothing to write the second time");
        std::fs::write(&other, "{half").unwrap();
        assert!(!carry(&root.join("work3")));
    }
}
