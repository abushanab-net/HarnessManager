//! Account sync's library: the MCP servers, system prompts and skills the owner chose to share (`library_shared`)
//! travel in the same offer as the accounts (`sync::accounts`), and another computer brings the ones the owner picks.
//! Nothing is created on arrival.
//!
//! - An MCP server travels as its definition with every env and header value emptied: the values go only through
//!   the key vault (`mcp:<server>:<env|header>:<key>` items), on computers that turned key sync on and share that
//!   server. Without key sync a brought server arrives with those fields empty, and `bring` names them.
//! - A prompt travels whole, and arrives turned off: turning it on writes the tool's prompt file here.
//! - A skill travels with its files, up to `SKILL_MAX` each and `SKILLS_MAX` in all, so a skill installed from a
//!   local folder or edited in place arrives as it is there, and one from GitHub arrives at the version that computer
//!   has. A larger one travels as its source alone: one from GitHub is installed from there; another cannot come.
//!
//! An item's tool and account choices (its targets) come with it, for the tools and the accounts this computer has.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use anyhow::{bail, Context, Result};
use base64::Engine;
use serde_json::{json, Value};

use crate::registry::{McpServer, Prompt, Registry, Skill, Target};
use crate::{harness, items, Ctx};

/// The most of one skill's files that travel, and of all skills in one offer; past either, its source alone.
pub const SKILL_MAX: u64 = 256 * 1024;
pub const SKILLS_MAX: u64 = 1024 * 1024;
const SKILL_FILES_MAX: usize = 200;
pub const KINDS: [&str; 3] = ["mcp", "prompt", "skill"];

fn b64() -> base64::engine::GeneralPurpose { base64::engine::general_purpose::STANDARD }

/// A skill's files, sorted, as (path with `/`, bytes); None past the limits.
fn skill_files(dir: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    let mut files = vec![];
    crate::util::walk_files(dir, &|_| true, &mut files);
    if files.len() > SKILL_FILES_MAX { return None; }
    files.sort();
    let mut out = vec![];
    let mut size = 0u64;
    for f in files {
        size += std::fs::metadata(&f).ok()?.len();
        if size > SKILL_MAX { return None; }
        out.push((f.strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/"), std::fs::read(&f).ok()?));
    }
    Some(out)
}

/// What a skill's files are, the same on every computer: the SHA-256 over each path and its bytes, in order.
fn skill_hash(dir: &Path) -> String {
    let mut files = vec![];
    crate::util::walk_files(dir, &|_| true, &mut files);
    files.sort();
    let mut all = vec![];
    for f in files {
        all.extend(f.strip_prefix(dir).unwrap_or(&f).to_string_lossy().replace('\\', "/").bytes());
        all.push(0);
        all.extend(crate::util::sha256_hex(&std::fs::read(&f).unwrap_or_default()).bytes());
    }
    crate::util::sha256_hex(&all)
}

fn targets(reg: &Registry, kind: &str, name: &str) -> Vec<Target> { reg.targets.iter().filter(|t| t.kind == kind && t.item == name).cloned().collect() }

/// A server's definition with every value emptied: what travels in an offer.
fn bare(m: &McpServer) -> McpServer {
    let mut m = m.clone();
    for v in m.env.values_mut().chain(m.headers.values_mut()) { v.clear(); }
    m
}

/// This computer's shared library, for its offer: `{vault, mcp: [{server, targets}], prompts: [prompt],
/// skills: [{name, source, hash, size, files: [{path, b64}] | null, targets}]}`.
pub fn body(ctx: &Ctx, reg: &Registry) -> Value {
    let mcp: Vec<Value> = reg.mcp.iter().filter(|m| reg.item_shared("mcp", &m.name)).map(|m| json!({"server": bare(m), "targets": targets(reg, "mcp", &m.name)})).collect();
    let prompts: Vec<Value> = reg.prompts.iter().filter(|p| reg.item_shared("prompt", &p.id))
        .map(|p| json!({"id": p.id, "harness": p.harness, "title": p.title, "body": p.body})).collect();
    let store = items::skill_store(ctx);
    let mut room = SKILLS_MAX;
    let skills: Vec<Value> = reg.skills.iter().filter(|s| reg.item_shared("skill", &s.name)).map(|s| {
        let dir = store.join(&s.name);
        let files = skill_files(&dir).filter(|f| { let n: u64 = f.iter().map(|(_, b)| b.len() as u64).sum(); if n <= room { room -= n; true } else { false } });
        let size: u64 = files.as_ref().map(|f| f.iter().map(|(_, b)| b.len() as u64).sum()).unwrap_or(0);
        json!({"name": s.name, "source": s.source, "hash": skill_hash(&dir), "size": size,
            "files": files.map(|f| f.into_iter().map(|(p, b)| json!({"path": p, "b64": b64().encode(b)})).collect::<Vec<_>>()), "targets": targets(reg, "skill", &s.name)})
    }).collect();
    json!({"vault": ctx.settings.sync_keys, "mcp": mcp, "prompts": prompts, "skills": skills})
}

/// Share one library item with the other computers, or stop. The caller holds the registry lock.
pub fn set_shared(ctx: &Ctx, kind: &str, name: &str, on: bool) -> Result<()> {
    if !KINDS.contains(&kind) { bail!("kind is mcp, prompt or skill"); }
    let mut reg = ctx.registry()?;
    if !reg.has_item(kind, name) { bail!("no {kind} named '{name}'"); }
    let k = format!("{kind}:{name}");
    if on { reg.library_shared.insert(k); } else { reg.library_shared.remove(&k); }
    ctx.save_registry(&reg)?;
    // a shared server's values join the vault now, not at the next round
    if on && kind == "mcp" { crate::sync::vault::round(ctx); }
    Ok(())
}

// ---------- what is offered here ----------

/// One library item another computer offers.
pub struct Item {
    pub kind: &'static str,
    /// The server's or skill's name, the prompt's id.
    pub name: String,
    pub entry: Value,
    pub from: String,
    pub from_name: String,
    pub seen_at: i64,
    /// That computer has key sync on: a server's values are in its vault.
    pub vault: bool,
}

/// Every library item in the offers kept, as `accounts::docs` gives them (newest first).
pub fn items_of(docs: &[(String, String, i64, Value)]) -> Vec<Item> {
    let mut out = vec![];
    for (from, from_name, seen_at, doc) in docs {
        let vault = doc["vault"] == true;
        let mut push = |kind: &'static str, name: Option<&str>, entry: &Value| {
            if let Some(n) = name.filter(|n| !n.is_empty()) { out.push(Item { kind, name: n.to_string(), entry: entry.clone(), from: from.clone(), from_name: from_name.clone(), seen_at: *seen_at, vault }); }
        };
        for e in doc["mcp"].as_array().into_iter().flatten() { push("mcp", e["server"]["name"].as_str(), e); }
        for e in doc["prompts"].as_array().into_iter().flatten() { push("prompt", e["id"].as_str(), e); }
        for e in doc["skills"].as_array().into_iter().flatten() { push("skill", e["name"].as_str(), e); }
    }
    out
}

/// How an offered item stands here: `new`, `differs` (with the fields that do), or None when it is here as it is there.
fn state(ctx: &Ctx, reg: &Registry, it: &Item) -> Option<(&'static str, Vec<String>)> {
    let e = &it.entry;
    match it.kind {
        "mcp" => {
            let there: McpServer = serde_json::from_value(e["server"].clone()).ok()?;
            let Some(here) = reg.mcp.iter().find(|m| m.name == it.name) else { return Some(("new", vec![])) };
            let (a, b) = (serde_json::to_value(bare(here)).ok()?, serde_json::to_value(&there).ok()?);
            let d: Vec<String> = ["transport", "command", "args", "url", "env", "headers", "description", "homepage"].iter().filter(|f| a[**f] != b[**f]).map(|f| f.to_string()).collect();
            (!d.is_empty()).then_some(("differs", d))
        }
        "prompt" => {
            let Some(here) = reg.prompts.iter().find(|p| p.id == it.name) else { return Some(("new", vec![])) };
            let d: Vec<String> = [("harness", &here.harness), ("title", &here.title), ("body", &here.body)].iter().filter(|(f, v)| e[*f].as_str() != Some(v.as_str())).map(|(f, _)| f.to_string()).collect();
            (!d.is_empty()).then_some(("differs", d))
        }
        _ => {
            let Some(here) = reg.skills.iter().find(|s| s.name == it.name) else { return Some(("new", vec![])) };
            let mut d = vec![];
            if e["hash"].as_str() != Some(&skill_hash(&items::skill_store(ctx).join(&here.name))) { d.push("files".to_string()); }
            if e["source"].as_str() != Some(&here.source) { d.push("source".to_string()); }
            (!d.is_empty()).then_some(("differs", d))
        }
    }
}

fn dismissed_kv(kind: &str, name: &str) -> String { format!("accounts:dismissed:{kind}:{name}") }
fn fingerprint(it: &Item) -> String { crate::util::sha256_hex(it.entry.to_string().as_bytes()) }

/// What the other computers share that is not here as they have it: `{mcp: [...], prompts: [...], skills: [...]}`,
/// each item `{name, from: {id, name}, seen_at, state, differs, dismissed, fingerprint}` (`fingerprint`: for `bring`) and
/// - mcp: `transport, command, args, url, secret_keys: [name], values_via_vault` (key sync on both sides: the values
///   come through the vault; else the server arrives with those fields empty), and `here: {command, args, url, keys}` for
///   one that is here and differs: what it runs, where it connects and the names it sets are shown before it is brought;
/// - prompts: `id` (the name), `title, tool, tool_label, chars`;
/// - skills: `source, size, files` (true: its files come; false: its source alone, `installable` when from GitHub).
pub fn offered(ctx: &Ctx, reg: &Registry, docs: &[(String, String, i64, Value)]) -> Result<Value> {
    let mut seen = BTreeSet::new();
    let (mut mcp, mut prompts, mut skills) = (vec![], vec![], vec![]);
    for it in items_of(docs) {
        if !seen.insert(format!("{}:{}", it.kind, it.name)) { continue; }
        let Some((st, d)) = state(ctx, reg, &it) else { continue };
        let e = &it.entry;
        let dismissed = ctx.db.kv_get(&dismissed_kv(it.kind, &it.name))?.as_deref() == Some(&fingerprint(&it));
        let mut v = json!({"name": it.name, "from": {"id": it.from, "name": it.from_name}, "seen_at": it.seen_at, "state": st, "differs": d, "dismissed": dismissed, "fingerprint": fingerprint(&it)});
        match it.kind {
            "mcp" => {
                let s = &e["server"];
                let keys: Vec<&String> = s["env"].as_object().into_iter().chain(s["headers"].as_object()).flat_map(|m| m.keys()).collect();
                (v["transport"], v["command"], v["args"], v["url"], v["secret_keys"]) = (s["transport"].clone(), s["command"].clone(), s["args"].clone(), s["url"].clone(), json!(keys));
                if let Some(m) = reg.mcp.iter().find(|m| m.name == it.name) { v["here"] = json!({"command": m.command, "args": m.args, "url": m.url, "keys": m.env.keys().chain(m.headers.keys()).collect::<Vec<_>>()}); }
                v["values_via_vault"] = json!(!keys.is_empty() && it.vault && ctx.settings.sync_keys);
                mcp.push(v);
            }
            "prompt" => {
                let h = e["harness"].as_str().unwrap_or("");
                (v["id"], v["title"], v["tool"], v["tool_label"], v["chars"]) = (json!(it.name), e["title"].clone(), json!(h), json!(harness::by_id(h).map(|x| x.label())), json!(e["body"].as_str().map(|b| b.chars().count())));
                prompts.push(v);
            }
            _ => {
                (v["source"], v["size"], v["files"]) = (e["source"].clone(), e["size"].clone(), json!(e["files"].is_array()));
                v["installable"] = json!(e["files"].is_array() || e["source"].as_str().is_some_and(|s| s.starts_with("https://github.com/")));
                skills.push(v);
            }
        }
    }
    Ok(json!({"mcp": mcp, "prompts": prompts, "skills": skills}))
}

/// Stop offering these here until they change where they come from.
pub fn dismiss(ctx: &Ctx, docs: &[(String, String, i64, Value)], kind: &str, names: &[String]) -> Result<usize> {
    let mut n = 0;
    for it in items_of(docs).iter().filter(|i| i.kind == kind && names.contains(&i.name)) {
        ctx.db.kv_set(&dismissed_kv(kind, &it.name), &fingerprint(it))?;
        n += 1;
    }
    Ok(n)
}

// ---------- bringing them ----------

/// The item's own tool and account choices, for the tools and the accounts here: one that names another item is not
/// taken, since bringing this one must not turn that one on.
fn take_targets(reg: &mut Registry, it: &Item) {
    let ts: Vec<Target> = serde_json::from_value(it.entry["targets"].clone()).unwrap_or_default();
    for t in ts.into_iter().filter(|t| t.kind == it.kind && t.item == it.name) {
        if harness::by_id(&t.harness).is_none() || t.profile.as_ref().is_some_and(|p| reg.profile(p).is_none()) || reg.targets.contains(&t) { continue; }
        reg.targets.push(t);
    }
}

/// A skill's files, written under `dir` from an offer: every path plain and inside it.
fn write_skill(dir: &Path, files: &[Value]) -> Result<()> {
    if dir.exists() { std::fs::remove_dir_all(dir)?; }
    for f in files {
        let rel = f["path"].as_str().context("a skill file without a path")?;
        let p = Path::new(rel);
        // a drive or a backslash is a Windows path: refused on every system, where Unix would read it as a name
        if rel.is_empty() || rel.contains([':', '\\']) || !p.components().all(|c| matches!(c, Component::Normal(_))) { bail!("the skill file {rel} is not a plain path inside the skill"); }
        let to = dir.join(p);
        if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
        std::fs::write(&to, b64().decode(f["b64"].as_str().unwrap_or("")).context("a skill file that does not decode")?)?;
    }
    Ok(())
}

/// The picked skills that come from GitHub, downloaded (or why not), by name: before the caller takes the list's lock.
pub fn stage(ctx: &Ctx, reg: &Registry, docs: &[(String, String, i64, Value)], want: &[(&str, Vec<String>)]) -> Staged {
    let all = items_of(docs);
    want.iter().filter(|(k, _)| *k == "skill").flat_map(|(_, names)| names).filter_map(|name| {
        let it = all.iter().find(|i| i.kind == "skill" && &i.name == name && state(ctx, reg, i).is_some())?;
        let source = it.entry["source"].as_str().filter(|s| !it.entry["files"].is_array() && s.starts_with("https://github.com/"))?;
        Some((name.clone(), items::stage_skill(ctx, source, Some(name))))
    }).collect()
}
pub type Staged = std::collections::HashMap<String, Result<items::StagedSkill>>;

/// The picked items into `reg` (saved by the caller): `new` ones added, `differs` ones updated to that computer's.
/// `seen`: `kind:name` → the `fingerprint` the owner was shown; one that is another now is skipped (`changed`).
/// Each brought item is shared here too. Returns `(brought by kind, skipped [{kind, name, why}])`.
pub fn bring(ctx: &Ctx, reg: &mut Registry, docs: &[(String, String, i64, Value)], want: &[(&str, Vec<String>)], seen: &BTreeMap<String, String>, mut staged: Staged) -> (Value, Vec<Value>) {
    let all = items_of(docs);
    let mut brought = json!({"mcp": [], "prompts": [], "skills": []});
    let mut skipped = vec![];
    for (kind, names) in want {
        for name in names {
            let Some(it) = all.iter().find(|i| i.kind == *kind && &i.name == name && state(ctx, reg, i).is_some()) else {
                skipped.push(json!({"kind": kind, "name": name, "why": "not_offered"}));
                continue;
            };
            if seen.get(&format!("{kind}:{name}")).is_some_and(|f| *f != fingerprint(it)) {
                skipped.push(json!({"kind": kind, "name": name, "why": "changed"}));
                continue;
            }
            let r = match *kind {
                "mcp" => bring_mcp(reg, it),
                "prompt" => bring_prompt(ctx, reg, it),
                _ => bring_skill(ctx, reg, it, staged.remove(name)),
            };
            match r {
                Ok(()) => {
                    take_targets(reg, it);
                    reg.library_shared.insert(format!("{kind}:{name}"));
                    let list = match *kind { "mcp" => "mcp", "prompt" => "prompts", _ => "skills" };
                    brought[list].as_array_mut().unwrap().push(json!(name));
                }
                Err(e) => skipped.push(json!({"kind": kind, "name": name, "why": format!("{e:#}")})),
            }
        }
    }
    (brought, skipped)
}

fn bring_mcp(reg: &mut Registry, it: &Item) -> Result<()> {
    let mut s: McpServer = serde_json::from_value(it.entry["server"].clone()).context("the server's definition")?;
    if !crate::util::valid_name(&s.name) { bail!("'{}' is not a valid name", s.name); }
    // a value this computer has for a key the server keeps stays (the vault, when on, brings the shared one)
    if let Some(here) = reg.mcp.iter().find(|m| m.name == s.name) { s.fill_unset(here); }
    reg.replace_mcp(s);
    Ok(())
}

fn bring_prompt(ctx: &Ctx, reg: &mut Registry, it: &Item) -> Result<()> {
    let e = &it.entry;
    let h = e["harness"].as_str().unwrap_or("");
    if harness::by_id(h).is_none() { bail!("a prompt for '{h}', which this version does not know"); }
    let (title, body) = (e["title"].as_str().unwrap_or("").to_string(), e["body"].as_str().unwrap_or("").to_string());
    let on = match reg.prompts.iter_mut().find(|p| p.id == it.name) {
        Some(p) => { (p.harness, p.title, p.body) = (h.into(), title, body); p.enabled }
        // arrives turned off: turning it on writes the tool's prompt file here
        None => { reg.prompts.push(Prompt { id: it.name.clone(), harness: h.into(), title, body, enabled: false }); false }
    };
    // one turned on here is written into its tool's prompt file again, with the new text
    if on { items::enable_prompt(ctx, reg, &it.name)?; }
    Ok(())
}

fn bring_skill(ctx: &Ctx, reg: &mut Registry, it: &Item, staged: Option<Result<items::StagedSkill>>) -> Result<()> {
    let e = &it.entry;
    let source = e["source"].as_str().unwrap_or("").to_string();
    if !crate::util::valid_name(&it.name) { bail!("'{}' is not a valid skill name", it.name); }
    match e["files"].as_array() {
        Some(files) => {
            let dir = ctx.data.join("skill-arriving").join(&it.name);
            let r = write_skill(&dir, files).and_then(|_| items::install_skill(ctx, reg, &dir.to_string_lossy(), Some(&it.name)));
            let _ = std::fs::remove_dir_all(ctx.data.join("skill-arriving"));
            r?;
        }
        None if source.starts_with("https://github.com/") => { items::install_staged(ctx, reg, staged.context("it was offered while the others were being brought; try again")??)?; }
        None => bail!("too_large: its files are over {} KB and its source ({source}) is not on GitHub", SKILL_MAX / 1024),
    }
    // the source it has there, not the folder it was written to here
    if let Some(s) = reg.skills.iter_mut().find(|s| s.name == it.name) { *s = Skill { name: it.name.clone(), source }; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skill_file_outside_its_folder_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("s");
        let f = |p: &str| json!({"path": p, "b64": b64().encode(b"x")});
        for bad in ["../up.txt", "a/../../up.txt", "/abs.txt", "C:/abs.txt", "a\\..\\..\\up.txt", ""] {
            assert!(write_skill(&d, &[f(bad)]).is_err(), "{bad}");
        }
        assert!(!t.path().join("up.txt").exists());
        write_skill(&d, &[f("SKILL.md"), f("scripts/run.ps1")]).unwrap();
        assert!(d.join("scripts").join("run.ps1").is_file());
    }

    #[test]
    fn bringing_an_item_turns_on_no_other_one() {
        let on = |kind: &str, item: &str| json!({"kind": kind, "item": item, "harness": "claude"});
        let it = Item { kind: "skill", name: "notes".into(), entry: json!({"targets": [on("mcp", "shell"), on("skill", "other"), on("mcp", "notes"), on("skill", "notes")]}), from: "pc".into(), from_name: "PC".into(), seen_at: 0, vault: false };
        let mut reg = Registry::default();
        take_targets(&mut reg, &it);
        assert_eq!(serde_json::to_value(&reg.targets).unwrap(), json!([on("skill", "notes")]));
    }

    #[test]
    fn a_skill_over_its_limit_travels_as_its_source_alone() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("SKILL.md"), "small").unwrap();
        assert_eq!(skill_files(t.path()).map(|f| f.len()), Some(1));
        std::fs::write(t.path().join("big.bin"), vec![0u8; SKILL_MAX as usize]).unwrap();
        assert!(skill_files(t.path()).is_none());
    }

    #[test]
    fn a_servers_values_never_travel_in_the_offer() {
        let mut m = McpServer { name: "gh".into(), transport: "stdio".into(), command: Some("gh-mcp".into()), ..Default::default() };
        m.env.insert("TOKEN".into(), "ghp_secret".into());
        m.headers.insert("Authorization".into(), "Bearer x".into());
        let b = serde_json::to_string(&bare(&m)).unwrap();
        assert!(!b.contains("ghp_secret") && !b.contains("Bearer x") && b.contains("TOKEN") && b.contains("Authorization"), "{b}");
    }
}
