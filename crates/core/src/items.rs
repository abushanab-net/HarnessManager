//! MCP servers, skills and prompts, managed once and written into every harness in its own format.
//! A write ledger records what Harness Manager wrote, and only those entries are ever removed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::apps::same_file;
use crate::harness;
use crate::registry::{McpServer, Prompt, Registry, Skill, SkillRepo, Target};
use crate::util::{read_json, valid_name, write_atomic};
use crate::Ctx;

#[derive(Debug, Default, Serialize)]
pub struct SyncReport {
    pub written: Vec<String>,
    pub removed: Vec<String>,
    /// Entries skipped because a different, hand-made entry with that name already exists.
    pub conflicts: Vec<String>,
    pub skipped: Vec<String>,
}

// ---------- MCP ----------

fn to_claude(s: &McpServer) -> Value {
    match s.transport.as_str() {
        "stdio" => {
            let mut v = json!({"type": "stdio", "command": s.command.clone().unwrap_or_default(), "args": s.args});
            if !s.env.is_empty() { v["env"] = json!(s.env); }
            v
        }
        t => {
            let mut v = json!({"type": t, "url": s.url.clone().unwrap_or_default()});
            if !s.headers.is_empty() { v["headers"] = json!(s.headers); }
            v
        }
    }
}

/// Copilot CLI: Claude's entry plus the tools it may call, all of them (only a new entry gets it: a list set in the
/// tool stays, as it is not an owned key).
fn to_copilot(s: &McpServer) -> Value {
    let mut v = to_claude(s);
    v["tools"] = json!(["*"]);
    v
}

fn to_opencode(s: &McpServer) -> Value {
    if s.transport == "stdio" {
        let mut cmd = vec![s.command.clone().unwrap_or_default()];
        cmd.extend(s.args.iter().cloned());
        let mut v = json!({"type": "local", "command": cmd, "enabled": true});
        if !s.env.is_empty() { v["environment"] = json!(s.env); }
        v
    } else {
        let mut v = json!({"type": "remote", "url": s.url.clone().unwrap_or_default(), "enabled": true});
        if !s.headers.is_empty() { v["headers"] = json!(s.headers); }
        v
    }
}

fn to_agy(s: &McpServer) -> Option<Value> {
    match s.transport.as_str() {
        "stdio" => {
            let mut v = json!({"command": s.command.clone().unwrap_or_default(), "args": s.args});
            if !s.env.is_empty() { v["env"] = json!(s.env); }
            Some(v)
        }
        "http" => {
            let mut v = json!({"serverUrl": s.url.clone().unwrap_or_default()});
            if !s.headers.is_empty() { v["headers"] = json!(s.headers); }
            Some(v)
        }
        _ => None, // Antigravity has no SSE transport
    }
}

/// A server as a TOML entry: Codex's, or Grok's, which names the headers as the others do and takes an SSE server.
fn to_toml(format: &str, s: &McpServer) -> toml_edit::Table {
    use toml_edit::{value, Array, InlineTable};
    let mut t = toml_edit::Table::new();
    if s.transport == "stdio" {
        t["command"] = value(s.command.clone().unwrap_or_default());
        let mut a = Array::new();
        for x in &s.args { a.push(x.as_str()); }
        t["args"] = value(a);
        if !s.env.is_empty() {
            let mut e = InlineTable::new();
            for (k, v) in &s.env { e.insert(k, v.as_str().into()); }
            t["env"] = value(e);
        }
    } else {
        t["url"] = value(s.url.clone().unwrap_or_default());
        if !s.headers.is_empty() {
            let mut h = InlineTable::new();
            for (k, v) in &s.headers { h.insert(k, v.as_str().into()); }
            t[if format == "codex-toml" { "http_headers" } else { "headers" }] = value(h);
        }
        if format == "grok-toml" && s.transport == "sse" { t["type"] = value("sse"); }
    }
    t
}

/// One entry of a tool's config as the neutral server (a TOML entry comes here through `toml_json`). Env and headers
/// are read from any table form; a value that is not text reads as empty.
fn from_entry(format: &str, name: &str, v: &Value) -> McpServer {
    let strs = |x: &Value| -> Vec<String> { x.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() };
    let map = |x: &Value| -> BTreeMap<String, String> { x.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default() };
    let url = v["url"].as_str().or(v["serverUrl"].as_str()).map(String::from);
    let by_url = if url.is_some() { "http" } else { "stdio" };
    let mut s = McpServer { name: name.into(), command: v["command"].as_str().map(String::from), args: strs(&v["args"]), env: map(&v["env"]), url, headers: map(&v["headers"]), ..Default::default() };
    match format {
        "opencode-json" => {
            if let Some((c, rest)) = strs(&v["command"]).split_first() { s.command = Some(c.clone()); s.args = rest.to_vec(); }
            s.env = map(&v["environment"]);
            s.transport = if v["type"] == "remote" { "http" } else { "stdio" }.into();
        }
        "codex-toml" => { s.headers = map(&v["http_headers"]); s.transport = by_url.into(); }
        // Copilot's own name for a stdio server
        "copilot-json" if v["type"] == "local" => s.transport = "stdio".into(),
        _ => s.transport = v["type"].as_str().unwrap_or(by_url).into(),
    }
    s
}

/// A TOML entry as JSON for `from_entry`: tables in either form (inline, or a table of their own), arrays and text.
fn toml_json(i: &toml_edit::Item) -> Value {
    if let Some(t) = i.as_table_like() { return Value::Object(t.iter().map(|(k, v)| (k.to_string(), toml_json(v))).collect()); }
    if let Some(a) = i.as_array() { return a.iter().map(|v| v.as_str().map(Value::from).unwrap_or(Value::Null)).collect(); }
    i.as_str().map(Value::from).unwrap_or(Value::Null)
}

/// A config whose servers are `[mcp_servers.<name>]` tables.
fn is_toml(format: &str) -> bool { matches!(format, "codex-toml" | "grok-toml") }

/// The keys of a tool's entry that Harness Manager writes. Every other key in an entry is the tool's or the user's
/// (a timeout, a switch that turns the server off, ...) and stays as it is.
fn owned_keys(format: &str) -> &'static [&'static str] {
    match format {
        "codex-toml" => &["command", "args", "env", "url", "http_headers"],
        "grok-toml" => &["command", "args", "env", "url", "headers", "type"],
        "opencode-json" => &["type", "command", "environment", "url", "headers"],
        "agy-json" => &["command", "args", "env", "serverUrl", "url", "headers"],
        _ => &["type", "command", "args", "env", "url", "headers"],
    }
}

/// The server as this computer writes it into a tool's entry `cur`: a value not set here (empty) is the entry's own,
/// and is left out when the entry has none. So an empty value never replaces one a tool has.
// shortcut: a value meant to be empty reaches only the tools whose entry already has its key; mark "empty on purpose" in the list if someone needs it
fn localized(s: &McpServer, cur: Option<&McpServer>) -> McpServer {
    let (mut s, none) = (s.clone(), McpServer::default());
    let cur = cur.unwrap_or(&none);
    s.fill_unset(cur);
    s.env.retain(|k, v| !v.is_empty() || cur.env.contains_key(k));
    s.headers.retain(|k, v| !v.is_empty() || cur.headers.contains_key(k));
    s
}

/// Bring the owned keys of a JSON entry in step with `new`. A map goes key by key: an empty value keeps what the entry has.
fn merge_json(e: &mut Map<String, Value>, new: &Value, keys: &[&str]) {
    for k in keys {
        match (new.get(*k), e.get_mut(*k)) {
            (None, _) => { e.shift_remove(*k); }
            (Some(Value::Object(want)), Some(Value::Object(cur))) => {
                cur.retain(|k, _| want.contains_key(k));
                for (k, v) in want { if v != "" || !cur.contains_key(k) { cur.insert(k.clone(), v.clone()); } }
            }
            (Some(v), _) => { e.insert(k.to_string(), v.clone()); }
        }
    }
}

/// The same for a TOML entry; a map the entry keeps as a table of its own stays in that form.
fn merge_toml(e: &mut dyn toml_edit::TableLike, new: &toml_edit::Table, keys: &[&str]) {
    for k in keys {
        let Some(v) = new.get(k) else { e.remove(k); continue };
        if e.get(k).map(toml_json) == Some(toml_json(v)) { continue; }
        if let (Some(cur), Some(want)) = (e.get_mut(k).and_then(|c| c.as_table_like_mut()), v.as_table_like()) {
            let gone: Vec<String> = cur.iter().map(|(k, _)| k.to_string()).filter(|k| !want.contains_key(k)).collect();
            for k in gone { cur.remove(&k); }
            for (k, v) in want.iter() { if v.as_str() != Some("") || !cur.contains_key(k) { cur.insert(k, v.clone()); } }
            continue;
        }
        e.insert(k, v.clone());
    }
}

/// A TOML config. The parser's own error text quotes the line it stopped at, which can hold a server's secret, and
/// errors here are kept (the last import, in backups too): only the line's number and the reason are told.
fn toml_doc(text: &str, path: &Path) -> Result<toml_edit::DocumentMut> {
    text.parse().map_err(|e: toml_edit::TomlError| {
        let line = e.span().map(|s| format!(" (line {})", text.bytes().take(s.start).filter(|b| *b == b'\n').count() + 1)).unwrap_or_default();
        anyhow::anyhow!("{} is not valid TOML{line}: {}; left unchanged", path.display(), e.message())
    })
}

/// DeepSeek Harness: the overlay is Harness Manager's alone (`harness::dsh`), so it is written whole from the list.
fn write_dsh_patch(ctx: &Ctx, path: &Path, wanted: &[&McpServer], rep: &mut SyncReport) -> Result<()> {
    let target = path.display().to_string();
    let owned: BTreeSet<String> = ctx.db.ledger(&target, "mcp")?.into_iter().collect();
    if wanted.is_empty() && owned.is_empty() && !path.exists() { return Ok(()); }
    let (rows, skipped) = harness::dsh::mcp_rows(wanted);
    for n in &skipped { rep.skipped.push(format!("{}: {n} (SSE is not supported there)", path.display())); }
    let out = serde_json::to_string_pretty(&rows)?;
    if std::fs::read_to_string(path).ok().as_deref() != Some(out.as_str()) {
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
        crate::util::write_atomic_private(path, out.as_bytes())?;
    } else { crate::util::make_private(path); }
    let written: BTreeSet<String> = wanted.iter().map(|s| s.name.clone()).filter(|n| !skipped.contains(n)).collect();
    for n in &written { ctx.db.ledger_set(&target, "mcp", n, true)?; rep.written.push(format!("{}: {n}", path.display())); }
    for n in owned.difference(&written) { ctx.db.ledger_set(&target, "mcp", n, false)?; rep.removed.push(format!("{}: {n}", path.display())); }
    Ok(())
}

/// Write `wanted` into one MCP config file, removing only entries the ledger says are ours.
fn write_mcp_file(ctx: &Ctx, path: &Path, format: &str, wanted: &[&McpServer], rep: &mut SyncReport) -> Result<()> {
    if format == "dsh-patch" { return write_dsh_patch(ctx, path, wanted, rep); }
    let target = path.display().to_string();
    let owned: BTreeSet<String> = ctx.db.ledger(&target, "mcp")?.into_iter().collect();
    // Codex reads a `url` as streamable HTTP: an SSE server never connects there, so one written before leaves
    let no_sse = |s: &McpServer| format == "codex-toml" && s.transport == "sse";
    let wanted_names: BTreeSet<String> = wanted.iter().filter(|s| !no_sse(s)).map(|s| s.name.clone()).collect();
    if wanted.is_empty() && owned.is_empty() { return Ok(()); }
    // ownership changes wait until the file is written: a failed write must not forget a server still in it
    let mut ledger: Vec<(String, bool)> = vec![];
    let commit = |ledger: Vec<(String, bool)>| -> Result<()> {
        for (n, on) in ledger { ctx.db.ledger_set(&target, "mcp", &n, on)?; }
        Ok(())
    };
    let sig = crate::util::file_sig(path);
    let text = crate::util::read_or_empty(path)?;
    let (was_written, was_removed) = (rep.written.len(), rep.removed.len());
    // per server: the entry the tool has now, read as the neutral server, and whether `new` read the same way says the same
    let same = |cur: &Option<McpServer>, new: &Value, name: &str| cur.as_ref().map(|c| to_claude(c) == to_claude(&from_entry(format, name, new)));
    let out = if is_toml(format) {
        let mut doc = toml_doc(&text, path)?;
        // as it prints untouched, to tell a change from a file with Windows line ends, which prints with plain ones
        let before = doc.to_string();
        if !doc.contains_key("mcp_servers") {
            let mut t = toml_edit::Table::new();
            t.set_implicit(true);
            doc["mcp_servers"] = toml_edit::Item::Table(t);
        }
        let servers = doc["mcp_servers"].as_table_like_mut().context("mcp_servers is not a table")?;
        for s in wanted {
            if no_sse(s) { rep.skipped.push(format!("{}: {} (SSE is not supported there)", path.display(), s.name)); continue; }
            let cur = servers.get(&s.name).map(|e| from_entry(format, &s.name, &toml_json(e)));
            let new = to_toml(format, &localized(s, cur.as_ref()));
            match same(&cur, &toml_json(&toml_edit::Item::Table(new.clone())), &s.name) {
                Some(false) if !owned.contains(&s.name) => { rep.conflicts.push(format!("{}: {}", path.display(), s.name)); continue; }
                // the entry already says the same: left exactly as the tool has it
                Some(true) => {}
                _ => match servers.get_mut(&s.name).and_then(|e| e.as_table_like_mut()) {
                    Some(e) => merge_toml(e, &new, owned_keys(format)),
                    None => { servers.insert(&s.name, toml_edit::Item::Table(new)); }
                },
            }
            ledger.push((s.name.clone(), true));
            rep.written.push(format!("{}: {}", path.display(), s.name));
        }
        for n in owned.difference(&wanted_names) {
            servers.remove(n);
            ledger.push((n.clone(), false));
            rep.removed.push(format!("{}: {}", path.display(), n));
        }
        Some(doc.to_string()).filter(|out| out != &before)
    } else {
        let mut root = if text.trim().is_empty() { json!({}) } else {
            serde_json::from_str::<Value>(&text).with_context(|| format!("{} is not valid JSON; left unchanged", path.display()))?
        };
        let key = if format == "opencode-json" { "mcp" } else { "mcpServers" };
        let obj = root.as_object_mut().context("config is not a JSON object")?;
        let before = match obj.get(key) { Some(v) => v.as_object().cloned().context("server list is not an object")?, None => Map::new() };
        let mut servers = before.clone();
        for s in wanted {
            let cur = servers.get(&s.name).map(|e| from_entry(format, &s.name, e));
            let s = &localized(s, cur.as_ref());
            let new = match format {
                "opencode-json" => to_opencode(s),
                "copilot-json" => to_copilot(s),
                "agy-json" => match to_agy(s) { Some(v) => v, None => { rep.skipped.push(format!("{}: {} (SSE is not supported there)", path.display(), s.name)); continue; } },
                _ => to_claude(s),
            };
            match same(&cur, &new, &s.name) {
                Some(false) if !owned.contains(&s.name) => { rep.conflicts.push(format!("{}: {}", path.display(), s.name)); continue; }
                Some(true) => {}
                _ => match servers.get_mut(&s.name).and_then(|e| e.as_object_mut()) {
                    Some(e) => merge_json(e, &new, owned_keys(format)),
                    None => { servers.insert(s.name.clone(), new); }
                },
            }
            ledger.push((s.name.clone(), true));
            rep.written.push(format!("{}: {}", path.display(), s.name));
        }
        for n in owned.difference(&wanted_names) {
            servers.shift_remove(n);
            ledger.push((n.clone(), false));
            rep.removed.push(format!("{}: {}", path.display(), n));
        }
        if servers == before { None } else {
            obj.insert(key.into(), Value::Object(servers));
            Some(serde_json::to_string_pretty(&root)?)
        }
    };
    // nothing to change: the file is not written, so a tool that is rewriting it at this moment loses nothing to us
    if let Some(out) = out {
        // the tool wrote it since it was read here: this sync leaves it, the next one starts from the new file
        if crate::util::file_sig(path) != sig {
            rep.written.truncate(was_written);
            rep.removed.truncate(was_removed);
            crate::log::info(&format!("{} changed while its MCP servers were being written; left for the next sync", path.display()));
            return Ok(());
        }
        crate::util::write_atomic_config(path, out.as_bytes())?;
    }
    commit(ledger)
}

/// Write every enabled MCP server and skill into every profile of every harness.
pub fn sync(ctx: &Ctx, reg: &Registry) -> Result<SyncReport> {
    let mut rep = SyncReport::default();
    let mut done_mcp: BTreeSet<PathBuf> = BTreeSet::new();
    let mut done_skills: BTreeSet<PathBuf> = BTreeSet::new();
    for p in &reg.profiles {
        let h = harness::of(p);
        let paths = h.item_paths(ctx, p);
        let applies = |t: &&Target, kind: &str| t.kind == kind && t.harness == p.harness && t.profile.as_deref().map(|x| x == p.name).unwrap_or(true);
        if let Some((file, fmt)) = paths.mcp {
            // Claude profiles other than main follow main through the shared layer, unless targeted directly
            let direct = reg.targets.iter().any(|t| t.kind == "mcp" && t.profile.as_deref() == Some(p.name.as_str()));
            let follows_main = p.harness == "claude" && !p.main && !direct;
            if !follows_main && done_mcp.insert(file.clone()) {
                let wanted: Vec<&McpServer> = reg.mcp.iter().filter(|s| reg.targets.iter().any(|t| applies(&t, "mcp") && t.item == s.name)).collect();
                if let Err(e) = write_mcp_file(ctx, &file, fmt, &wanted, &mut rep) { rep.skipped.push(format!("{e:#}")); }
            }
        }
        if let Some(dir) = paths.skills {
            let follows_main = p.harness == "claude" && !p.main && crate::shared::is_link(&dir);
            if !follows_main && done_skills.insert(dir.clone()) {
                let wanted: Vec<&Skill> = reg.skills.iter().filter(|s| reg.targets.iter().any(|t| applies(&t, "skill") && t.item == s.name)).collect();
                if let Err(e) = sync_skills_dir(ctx, &dir, &wanted, &mut rep) { rep.skipped.push(format!("{}: {e:#}", dir.display())); }
            }
        }
        if p.harness == "claude" && !p.main {
            let main = harness::claude::Claude;
            if let Err(e) = crate::shared::sync_claude(&harness::Harness::default_home(&main, ctx), &ctx.home.join(".claude.json"), &harness::Harness::home(&main, ctx, p)) {
                rep.skipped.push(format!("{}: shared settings not updated: {e:#}", p.name));
            }
        }
    }
    // the hrm block follows its setting in every prompt file (a new account gets it here)
    match apply_hint(ctx, reg) {
        Ok(files) => { let to = if ctx.settings.agent_hint { &mut rep.written } else { &mut rep.removed }; to.extend(files.into_iter().map(|f| format!("{f}: the hrm block"))); }
        Err(e) => rep.skipped.push(format!("the hrm block: {e:#}")),
    }
    // for Overview: whether the tools are in step with the shared MCP servers and skills
    let _ = ctx.db.kv_set("sync:last", &json!({"at": crate::util::now_ms(), "written": rep.written.len(), "removed": rep.removed.len(),
        "conflicts": rep.conflicts.len(), "skipped": rep.skipped.len()}).to_string());
    let text = if rep.conflicts.is_empty() && rep.skipped.is_empty() { "MCP servers and skills are in step across the tools.".to_string() }
        else { format!("MCP servers and skills synced; {} left alone (a hand-made entry or an error).", rep.conflicts.len() + rep.skipped.len()) };
    let _ = ctx.db.event(if rep.conflicts.is_empty() && rep.skipped.is_empty() { "ok" } else { "warn" }, "sync", &text);
    Ok(rep)
}

/// `sync` after values were changed or removed on purpose: an empty value otherwise keeps the one a tool's file has.
/// `changed(server, "env" | "header", key)`: those that are empty now leave the tools' files.
pub fn sync_cleared(ctx: &Ctx, reg: &Registry, changed: impl Fn(&str, &str, &str) -> bool) -> Result<SyncReport> {
    let mut reg = reg.clone();
    for McpServer { name, env, headers, .. } in &mut reg.mcp {
        env.retain(|k, v| !v.is_empty() || !changed(name, "env", k));
        headers.retain(|k, v| !v.is_empty() || !changed(name, "header", k));
    }
    sync(ctx, &reg)
}

/// Bring existing MCP servers of a harness's main profile under management.
/// Import the main profile's MCP servers: (added, kept). A server whose name the library already uses for a
/// different definition is kept as the tool's own: no target, no ownership, so sync never overwrites it.
pub fn import_mcp(ctx: &Ctx, reg: &mut Registry, harness_id: &str) -> Result<(Vec<String>, Vec<String>)> {
    let Some(main) = reg.profiles.iter().find(|p| p.harness == harness_id && p.main).cloned() else { bail!("no main {harness_id} profile") };
    import_mcp_from(ctx, reg, &main)
}

/// One account's MCP servers into the list. A main profile's are turned on for its tool; another account's
/// only for that account, so they do not spill into the tool's other accounts. The sync after the list is saved
/// records them as Harness Manager's: owned before that, a save that fails had the next sync remove them.
pub fn import_mcp_from(ctx: &Ctx, reg: &mut Registry, prof: &crate::registry::Profile) -> Result<(Vec<String>, Vec<String>)> {
    let harness_id = prof.harness.as_str();
    let h = harness::of(prof);
    let Some((file, fmt)) = h.item_paths(ctx, prof).mcp else { return Ok((vec![], vec![])) };
    // Harness Manager's own overlay: nothing in it is the tool's to bring in (its own servers are in YAML, not read here)
    if fmt == "dsh-patch" { return Ok((vec![], vec![])); }
    let entries = if is_toml(fmt) {
        let doc = toml_doc(&std::fs::read_to_string(&file).unwrap_or_default(), &file)?;
        toml_json(doc.as_item())["mcp_servers"].take()
    } else {
        read_json(&file).unwrap_or(Value::Null)[if fmt == "opencode-json" { "mcp" } else { "mcpServers" }].take()
    };
    let found: Vec<McpServer> = entries.as_object().into_iter().flatten().filter(|(_, v)| v.is_object()).map(|(name, v)| from_entry(fmt, name, v))
        // Harness Manager's own entry (`mail::grok::install`) is not a server of the user's
        .filter(|s| !(fmt == "grok-toml" && s.name == crate::mail::mcp::NAME)).collect();
    let (mut added, mut kept) = (vec![], vec![]);
    for s in found {
        match reg.mcp.iter().find(|m| m.name == s.name) {
            // a value not set on this computer is no difference: the tool's own value is its to keep
            Some(m) if to_claude(&localized(m, Some(&s))) != to_claude(&s) => { kept.push(s.name); continue; }
            Some(_) => {}
            None => reg.mcp.push(s.clone()),
        }
        let t = Target { kind: "mcp".into(), item: s.name.clone(), harness: harness_id.into(), profile: (!prof.main).then(|| prof.name.clone()) };
        // a server the whole tool has already needs no account tick
        let whole = reg.targets.iter().any(|x| x.kind == "mcp" && x.item == s.name && x.harness == harness_id && x.profile.is_none());
        if !reg.targets.contains(&t) && !(t.profile.is_some() && whole) { reg.targets.push(t); }
        added.push(s.name);
    }
    Ok((added, kept))
}

pub fn set_target(reg: &mut Registry, kind: &str, item: &str, harness_id: &str, profile: Option<&str>, on: bool) -> Result<()> {
    if harness::by_id(harness_id).is_none() { bail!("unknown harness '{harness_id}'"); }
    let exists = match kind { "mcp" => reg.mcp.iter().any(|m| m.name == item), "skill" => reg.skills.iter().any(|s| s.name == item), _ => false };
    if !exists { bail!("no {kind} named '{item}'"); }
    let t = Target { kind: kind.into(), item: item.into(), harness: harness_id.into(), profile: profile.map(String::from) };
    reg.targets.retain(|x| x != &t);
    if on { reg.targets.push(t); }
    Ok(())
}

/// Import the MCP servers of every account (main profiles first), each config file once: per file, which
/// account and part of it was read, and what was added or kept.
pub fn import_mcp_all(ctx: &Ctx, reg: &mut Registry) -> Vec<Value> {
    let mut out = vec![];
    // "added" from import includes servers already in the list; the report tells new ones apart
    let known: BTreeSet<String> = reg.mcp.iter().map(|m| m.name.clone()).collect();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut profiles: Vec<_> = reg.profiles.iter().filter(|p| harness::of(p).caps().mcp).cloned().collect();
    profiles.sort_by_key(|p| (!p.main, harness::all().iter().position(|h| h.id() == p.harness)));
    for p in profiles {
        let h = harness::of(&p);
        let Some((file, fmt)) = h.item_paths(ctx, &p).mcp else { continue };
        if fmt == "dsh-patch" || !seen.insert(file.clone()) { continue; }
        let part = match fmt { "codex-toml" | "grok-toml" => "[mcp_servers]", "opencode-json" => "\"mcp\"", _ => "top-level mcpServers" };
        let shown = file.strip_prefix(&ctx.home).map(|r| format!("~\\{}", r.display())).unwrap_or_else(|_| file.display().to_string());
        let label = if p.main { h.label().to_string() } else { format!("{} · {}", h.label(), p.label.clone().unwrap_or_else(|| p.name.clone())) };
        let base = json!({"harness": h.id(), "label": label, "profile": p.name, "file": shown, "part": part, "exists": file.exists()});
        let mut v = base.clone();
        match import_mcp_from(ctx, reg, &p) {
            Ok((added, kept)) => {
                let new: Vec<&String> = added.iter().filter(|n| !known.contains(*n)).collect();
                v["new"] = json!(new); v["added"] = json!(added); v["kept"] = json!(kept);
            }
            Err(e) => v["error"] = json!(format!("{e:#}")),
        }
        out.push(v);
    }
    out
}

pub fn add_mcp(reg: &mut Registry, s: McpServer) -> Result<()> {
    if !valid_name(&s.name) { bail!("'{}' is not a valid name", s.name); }
    if !matches!(s.transport.as_str(), "stdio" | "http" | "sse") { bail!("transport must be stdio, http or sse"); }
    if s.transport == "stdio" && s.command.as_deref().unwrap_or("").is_empty() { bail!("a stdio server needs a command"); }
    if s.transport != "stdio" && s.url.as_deref().unwrap_or("").is_empty() { bail!("an {} server needs a URL", s.transport); }
    reg.replace_mcp(s);
    Ok(())
}

pub fn remove_item(reg: &mut Registry, kind: &str, name: &str) -> Result<()> {
    let known = match kind {
        "mcp" => reg.mcp.iter().any(|m| m.name == name),
        "skill" => reg.skills.iter().any(|s| s.name == name),
        _ => bail!("unknown item kind '{kind}'"),
    };
    if !known { bail!("no {kind} named '{name}'"); }
    reg.mcp.retain(|m| !(kind == "mcp" && m.name == name));
    reg.skills.retain(|s| !(kind == "skill" && s.name == name));
    reg.targets.retain(|t| !(t.kind == kind && t.item == name));
    Ok(())
}

/// Delete a removed skill's folder in the store, and the copies a stopped replacement left beside it, which the
/// cleanup would move back in. The name must be a plain name, so `..` or a full path can never point the delete
/// outside the store.
pub fn delete_skill_files(ctx: &Ctx, name: &str) -> Result<()> {
    if !valid_name(name) { bail!("'{name}' is not a skill name; its folder was left alone"); }
    for d in [name.to_string(), format!(".{name}.new"), format!(".{name}.old")].map(|n| skill_store(ctx).join(n)) {
        if d.exists() { std::fs::remove_dir_all(&d).with_context(|| format!("delete {}", d.display()))?; }
    }
    Ok(())
}

// ---------- skills ----------

/// One store all harnesses link to.
pub fn skill_store(ctx: &Ctx) -> PathBuf { ctx.home.join(".agents").join("skills") }

/// A tool's own copy of a skill (a real folder where the store's link should be) is moved into `.hrm-backup`
/// beside it, so the next sync links the store's copy. Only skills ticked for that tool, and only the names
/// given (every ticked skill when none). Returns "<folder>: <name>" for each copy moved.
pub fn takeover_skills(ctx: &Ctx, reg: &Registry, names: &[String]) -> Result<Vec<String>> {
    let store = skill_store(ctx);
    let mut done = vec![];
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    for p in &reg.profiles {
        let Some(dir) = harness::of(p).item_paths(ctx, p).skills else { continue };
        if (p.harness == "claude" && !p.main && crate::shared::is_link(&dir)) || !seen.insert(dir.clone()) { continue; }
        let applies = |t: &&Target| t.kind == "skill" && t.harness == p.harness && t.profile.as_deref().map(|x| x == p.name).unwrap_or(true);
        for s in reg.skills.iter().filter(|s| (names.is_empty() || names.contains(&s.name)) && reg.targets.iter().any(|t| applies(&t) && t.item == s.name)) {
            let dst = dir.join(&s.name);
            // (what is the store's own copy, seen through a link, is no copy of the tool's)
            if !dst.exists() || crate::shared::is_link(&dst) || !store.join(&s.name).is_dir() || same_file(&dst, &store.join(&s.name)) { continue; }
            set_aside(&dir, &s.name)?;
            done.push(format!("{}: {}", dir.display(), s.name));
        }
    }
    Ok(done)
}

/// Move the folder `name` in `dir` into `.hrm-backup` beside it; answers where it is now.
fn set_aside(dir: &Path, name: &str) -> Result<PathBuf> {
    let backup = dir.join(".hrm-backup");
    std::fs::create_dir_all(&backup)?;
    let mut target = backup.join(name);
    if target.exists() { target = backup.join(format!("{name}-{}", crate::util::now_ms())); }
    let from = dir.join(name);
    std::fs::rename(&from, &target).with_context(|| format!("move {} aside (is a file in it open?)", from.display()))?;
    Ok(target)
}

fn sync_skills_dir(ctx: &Ctx, dir: &Path, wanted: &[&Skill], rep: &mut SyncReport) -> Result<()> {
    let target = dir.display().to_string();
    let owned: BTreeSet<String> = ctx.db.ledger(&target, "skill")?.into_iter().collect();
    if wanted.is_empty() && owned.is_empty() { return Ok(()); }
    std::fs::create_dir_all(dir)?;
    let store = skill_store(ctx);
    // the tool's folder is the store itself, by a link the user made: it has every skill, and what is in it is the store's
    if same_file(dir, &store) { return Ok(()); }
    let names: BTreeSet<String> = wanted.iter().map(|s| s.name.clone()).collect();
    for s in wanted {
        let src = store.join(&s.name);
        let dst = dir.join(&s.name);
        if !src.is_dir() { rep.skipped.push(format!("{}: skill {} is missing from the store", dir.display(), s.name)); continue; }
        let link = crate::shared::is_link(&dst);
        if link || dst.exists() {
            let points_here = link && std::fs::canonicalize(&dst).ok() == std::fs::canonicalize(&src).ok();
            if points_here { ctx.db.ledger_set(&target, "skill", &s.name, true)?; continue; }
            // our own link that now points elsewhere or nowhere is replaced; anything else is the user's
            if !(link && owned.contains(&s.name)) { rep.conflicts.push(format!("{}: {}", dir.display(), s.name)); continue; }
            crate::shared::remove_link(&dst)?;
        }
        crate::shared::link_dir(&src, &dst)?;
        ctx.db.ledger_set(&target, "skill", &s.name, true)?;
        rep.written.push(format!("{}: {}", dir.display(), s.name));
    }
    for n in owned.difference(&names) {
        let p = dir.join(n);
        // only a link to the store's copy: the user may have put their own link there since
        let to_store = std::fs::canonicalize(&p).ok() == std::fs::canonicalize(store.join(n)).ok();
        if crate::shared::is_link(&p) && (to_store || !p.exists()) { crate::shared::remove_link(&p)?; }
        ctx.db.ledger_set(&target, "skill", n, false)?;
        rep.removed.push(format!("{}: {}", dir.display(), n));
    }
    Ok(())
}

pub fn dir_hash(dir: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut files = vec![];
    crate::util::walk_files(dir, &|_| true, &mut files);
    files.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for f in files {
        f.strip_prefix(dir).unwrap_or(&f).to_string_lossy().replace('\\', "/").hash(&mut h);
        std::fs::read(&f).unwrap_or_default().hash(&mut h);
    }
    format!("{:016x}", h.finish())
}

/// The most a repository's archive may be, and what it or a skill may hold unpacked: files and folders, bytes.
const ARCHIVE_MAX: u64 = 256 << 20;
const UNPACKED_MAX: (u64, u64) = (100_000, 1 << 30);

/// Copy a skill's folder, links followed. `left` is what it may still hold: a folder link that leads back up would
/// have the same files copied over and over.
fn copy_dir(src: &Path, dst: &Path, left: &mut (u64, u64)) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let from = e?.path();
        let to = dst.join(from.file_name().unwrap_or_default());
        let m = std::fs::metadata(&from).with_context(|| format!("read {}", from.display()))?;
        let size = if m.is_dir() { 0 } else { m.len() };
        let (Some(files), Some(bytes)) = (left.0.checked_sub(1), left.1.checked_sub(size)) else { bail!("{} is too large for a skill, or a link in it leads back to a folder it is in", src.display()) };
        *left = (files, bytes);
        if m.is_dir() { copy_dir(&from, &to, left)?; } else { std::fs::copy(&from, to).with_context(|| format!("copy {}", from.display()))?; }
    }
    Ok(())
}

/// A copy of `folder` beside where the store keeps the skill `name`, to be renamed into place: a copy that fails
/// halfway is never taken for the skill.
fn copy_beside(store: &Path, name: &str, folder: &Path) -> Result<PathBuf> {
    let fresh = store.join(format!(".{name}.new"));
    if fresh.exists() { std::fs::remove_dir_all(&fresh)?; }
    if let Err(e) = copy_dir(folder, &fresh, &mut UNPACKED_MAX.clone()) {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(e.context(format!("copy {}; the store is unchanged", folder.display())));
    }
    Ok(fresh)
}

/// A skill ready to go into the store: its folder on this computer, downloaded when it came from GitHub. Dropping it
/// deletes the download.
pub struct StagedSkill { name: String, source: String, folder: PathBuf, _repos: Repos }

/// Get a skill from a local folder or a GitHub URL (`https://github.com/owner/repo` or `.../tree/<branch>/<path>`),
/// for `install_staged`. It downloads, so it is called before the account list's lock is taken, never under it.
pub fn stage_skill(ctx: &Ctx, source: &str, name: Option<&str>) -> Result<StagedSkill> {
    let mut repos = Repos::new(ctx.data.join("skill-staging"));
    let (folder, called) = if source.starts_with("https://github.com/") {
        fetch_github_dir(source, &mut repos)?
    } else {
        let p = PathBuf::from(source);
        if !p.join("SKILL.md").exists() { bail!("{} has no SKILL.md", p.display()); }
        let called = p.file_name().and_then(|n| n.to_str()).unwrap_or("skill").to_string();
        (p, called)
    };
    let name = name.map(String::from).unwrap_or(called);
    if !valid_name(&name) { bail!("'{name}' is not a valid skill name"); }
    Ok(StagedSkill { name, source: source.into(), folder, _repos: repos })
}

/// `stage_skill` and `install_staged` in one, for a source that is not downloaded or a caller with no lock to hold.
pub fn install_skill(ctx: &Ctx, reg: &mut Registry, source: &str, name: Option<&str>) -> Result<Skill> {
    install_staged(ctx, reg, stage_skill(ctx, source, name)?)
}

/// Put a staged skill into the store and into `reg` (saved by the caller, who holds the list's lock). A different
/// skill of that name that the list does not manage (written by hand, put there by another tool) goes to
/// `.hrm-backup` in the store.
pub fn install_staged(ctx: &Ctx, reg: &mut Registry, staged: StagedSkill) -> Result<Skill> {
    let store = skill_store(ctx);
    std::fs::create_dir_all(&store)?;
    let (name, folder) = (&staged.name, &staged.folder);
    let dst = store.join(name);
    // the source may be the installed copy itself, or a link to it: replacing it would lose it
    if dst.exists() && std::fs::canonicalize(folder).ok() == std::fs::canonicalize(&dst).ok() { bail!("{} is the installed copy of '{name}' already", folder.display()); }
    // copy beside the installed version, then swap: a copy that fails halfway leaves the old skill working
    let fresh = copy_beside(&store, name, folder)?;
    let mut old = store.join(format!(".{name}.old"));
    if old.exists() { std::fs::remove_dir_all(&old)?; }
    // a managed one is updated in place, whatever folder its new files came from (one brought from another computer)
    let keep = dst.exists() && !reg.skills.iter().any(|s| &s.name == name) && dir_hash(&dst) != dir_hash(folder);
    if keep { old = set_aside(&store, name)?; }
    else if dst.exists() { std::fs::rename(&dst, &old).with_context(|| format!("replace {} (is a file in it open?)", dst.display()))?; }
    if let Err(e) = std::fs::rename(&fresh, &dst) {
        if old.exists() { let _ = std::fs::rename(&old, &dst); }
        return Err(anyhow::Error::from(e).context(format!("install {}", dst.display())));
    }
    if keep { let _ = ctx.db.event("warn", "skills", &format!("The skill {name} took the place of a different one with its name, which is kept in {}.", old.display())); }
    else if old.exists() { let _ = std::fs::remove_dir_all(&old); }
    let skill = Skill { name: name.clone(), source: staged.source.clone() };
    reg.skills.retain(|s| &s.name != name);
    reg.skills.push(skill.clone());
    Ok(skill)
}

/// Downloaded repositories, one download per repository and branch while checking or listing many skills.
pub struct Repos { dir: PathBuf, got: std::collections::HashMap<String, std::result::Result<PathBuf, String>> }
impl Repos {
    /// Downloads go to a folder of their own under `dir`: two installs, checks or listings can run at the same time.
    pub fn new(dir: PathBuf) -> Repos {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = dir.join(format!("{}-{}", std::process::id(), SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        Repos { dir, got: Default::default() }
    }
    /// The extracted top folder of `owner/repo` at `branch` ("HEAD": the default branch).
    pub fn top(&mut self, owner: &str, repo: &str, branch: &str) -> Result<PathBuf> {
        let key = format!("{owner}/{repo}@{branch}");
        if !self.got.contains_key(&key) {
            let into = self.dir.join(self.got.len().to_string());
            let r = download_repo(owner, repo, branch, &into).map_err(|e| format!("{e:#}"));
            self.got.insert(key.clone(), r);
        }
        self.got[&key].clone().map_err(anyhow::Error::msg)
    }
}
impl Drop for Repos {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        // the folder all downloads share, when this was the last one in it
        if let Some(d) = self.dir.parent() { let _ = std::fs::remove_dir(d); }
    }
}

fn download_repo(owner: &str, repo: &str, branch: &str, into: &Path) -> Result<PathBuf> {
    // HRM_GITHUB_CODELOAD points the download at a mock server in tests
    let base = crate::testenv::var("HRM_GITHUB_CODELOAD").unwrap_or_else(|| "https://codeload.github.com".into());
    let zip_url = format!("{base}/{owner}/{repo}/zip/{}", if branch == "HEAD" { "HEAD".to_string() } else { format!("refs/heads/{branch}") });
    let answer = reqwest::blocking::Client::new().get(&zip_url).header("User-Agent", "Harness Manager").send()?.error_for_status()?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(crate::util::body_capped(answer, ARCHIVE_MAX, &format!("the archive of {owner}/{repo}"))?))?;
    let mut size = 0u64;
    for i in 0..zip.len() { size = size.saturating_add(zip.by_index_raw(i)?.size()); }
    if zip.len() as u64 > UNPACKED_MAX.0 || size > UNPACKED_MAX.1 { bail!("{owner}/{repo} holds {} files of {} MB in all; too large to install from", zip.len(), size >> 20); }
    std::fs::create_dir_all(into)?;
    // a symbolic link that cannot be made (it needs a right most Windows users lack) or that leads out of the
    // repository: links are then files that name their target, as Git for Windows writes them
    if zip.extract(into).is_err() {
        std::fs::remove_dir_all(into)?;
        zip.extract_with_options(into, zip::read::ExtractOptions::default().symlink_action(zip::read::SymlinkExtractAction::ExtractAsFile))?;
    }
    std::fs::read_dir(into)?.flatten().find(|e| e.path().is_dir()).map(|e| e.path()).context("empty archive")
}

/// The skill's folder behind a GitHub link, and the name it has there: at the top of a repository the repository's,
/// as the folder there is the archive's (`repo-main`).
fn fetch_github_dir(url: &str, repos: &mut Repos) -> Result<(PathBuf, String)> {
    let rest = url.trim_start_matches("https://github.com/").trim_end_matches('/');
    let parts: Vec<&str> = rest.split('/').collect();
    // an empty part, `..` or a drive would lead the folder out of the download, to one of this computer's
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains([':', '\\'])) { bail!("not a GitHub repository URL: {url}"); }
    let (owner, repo) = (parts[0], parts[1].trim_end_matches(".git"));
    // `tree/release/v2/skills/x`: the branch may be `release` or `release/v2`, so each split is tried in turn
    let splits: Vec<(String, String)> = if parts.len() >= 4 && parts[2] == "tree" {
        (4..=parts.len()).map(|k| (parts[3..k].join("/"), parts[k..].join("/"))).collect()
    } else {
        vec![("HEAD".into(), String::new())]
    };
    let mut first_err = None;
    for (branch, sub) in splits {
        match fetch_github_ref(owner, repo, &branch, &sub, repos) {
            Ok(dir) => return Ok((dir, sub.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(repo).to_string())),
            Err(e) => { first_err.get_or_insert(e); }
        }
    }
    Err(first_err.unwrap().context(format!("could not fetch a skill from {url}")))
}

fn fetch_github_ref(owner: &str, repo: &str, branch: &str, sub: &str, repos: &mut Repos) -> Result<PathBuf> {
    let top = repos.top(owner, repo, branch)?;
    let dir = if sub.is_empty() { top } else { top.join(sub.replace('/', std::path::MAIN_SEPARATOR_STR)) };
    if !dir.join("SKILL.md").exists() { bail!("no SKILL.md in branch {branch} at {}", if sub.is_empty() { "the top" } else { sub }); }
    Ok(dir)
}

/// Skills whose source changed since install (GitHub sources are fetched again; local folders re-hashed).
pub fn check_skill_updates(ctx: &Ctx, reg: &Registry) -> Vec<(String, Option<bool>)> {
    let mut out = vec![];
    let mut repos = Repos::new(ctx.data.join("skill-check"));
    for s in &reg.skills {
        let fresh = if s.source.starts_with("https://github.com/") {
            fetch_github_dir(&s.source, &mut repos).map(|(d, _)| dir_hash(&d)).ok()
        } else {
            let p = PathBuf::from(&s.source);
            p.is_dir().then(|| dir_hash(&p))
        };
        let installed = dir_hash(&skill_store(ctx).join(&s.name));
        out.push((s.name.clone(), fresh.map(|h| h != installed)));
    }
    out
}

/// Skill folders in the store that the list does not have yet (put there by hand, another tool, or a list that
/// lost them), with the tools whose main profile already links to each.
pub fn unmanaged_skills(ctx: &Ctx, reg: &Registry) -> Vec<(String, Vec<String>)> {
    let store = skill_store(ctx);
    let Ok(rd) = std::fs::read_dir(&store) else { return vec![] };
    let mut names: Vec<String> = rd.flatten().filter(|e| e.path().join("SKILL.md").is_file())
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .filter(|n| !n.starts_with('.') && valid_name(n) && !reg.skills.iter().any(|s| &s.name == n)).collect();
    names.sort();
    let dirs = linked_dirs(ctx, reg);
    names.into_iter().map(|n| {
        let target = std::fs::canonicalize(store.join(&n)).ok();
        let linked = dirs.iter().filter(|(_, d)| { let p = d.join(&n); crate::shared::is_link(&p) && std::fs::canonicalize(&p).ok() == target })
            .map(|(h, _)| h.clone()).collect();
        (n, linked)
    }).collect()
}

/// Each tool's main skills folder (the folder a tick of that tool writes to).
fn linked_dirs(ctx: &Ctx, reg: &Registry) -> Vec<(String, PathBuf)> {
    reg.profiles.iter().filter(|p| p.main).filter_map(|p| harness::of(p).item_paths(ctx, p).skills.map(|d| (p.harness.clone(), d))).collect()
}

/// Add store folders to the list. A tool that already links to one gets its tick, and with the sync after the list
/// is saved that link becomes Harness Manager's to keep in step (unticking removes it, as for any skill installed here).
pub fn adopt_skills(ctx: &Ctx, reg: &mut Registry, names: &[String]) -> Result<Vec<String>> {
    let found = unmanaged_skills(ctx, reg);
    let mut done = vec![];
    for (name, linked) in found.into_iter().filter(|(n, _)| names.is_empty() || names.contains(n)) {
        reg.skills.push(Skill { name: name.clone(), source: "store".into() });
        for h in &linked {
            let t = Target { kind: "skill".into(), item: name.clone(), harness: h.clone(), profile: None };
            if !reg.targets.contains(&t) { reg.targets.push(t); }
        }
        done.push(name);
    }
    Ok(done)
}

/// The `name` and `description` in a SKILL.md's front matter (YAML between `---` lines; folded values joined).
pub fn skill_front(text: &str) -> (Option<String>, Option<String>) {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") { return (None, None); }
    let body: Vec<&str> = lines.take_while(|l| l.trim() != "---").collect();
    let field = |key: &str| -> Option<String> {
        let i = body.iter().position(|l| l.starts_with(&format!("{key}:")))?;
        let first = body[i][key.len() + 1..].trim();
        let v = if first.is_empty() || first == ">" || first == "|" || first == ">-" || first == "|-" {
            body[i + 1..].iter().take_while(|l| l.starts_with(' ') || l.starts_with('\t')).map(|l| l.trim()).collect::<Vec<_>>().join(" ")
        } else { first.to_string() };
        let v = v.trim_matches(|c| c == '"' || c == '\'').trim().to_string();
        (!v.is_empty()).then_some(v)
    };
    (field("name"), field("description"))
}

/// The repositories Discover lists: the user's, or these when they have none.
pub fn skill_repos(reg: &Registry) -> Vec<SkillRepo> {
    if !reg.skill_repos.is_empty() { return reg.skill_repos.clone(); }
    [("anthropics", "skills"), ("ComposioHQ", "awesome-claude-skills"), ("cexll", "myclaude")]
        .iter().map(|(o, n)| SkillRepo { owner: (*o).into(), name: (*n).into(), branch: "HEAD".into() }).collect()
}

/// Every skill in a repository: each folder with a SKILL.md, with its name, description and install URL.
pub fn repo_skills(repos: &mut Repos, r: &SkillRepo) -> Result<Vec<Value>> {
    // from a link into one of its folders (`main/skills/pdf`): the branch is the longest start that is one
    let mut branch = r.branch.as_str();
    let top = loop {
        match (repos.top(&r.owner, &r.name, branch), branch.rsplit_once('/')) {
            (Err(_), Some((shorter, _))) => branch = shorter,
            (top, _) => break top?,
        }
    };
    let mut files = vec![];
    crate::util::walk_files(&top, &|f: &Path| f.file_name().map(|n| n == "SKILL.md").unwrap_or(false), &mut files);
    let mut out = vec![];
    for f in files {
        let dir = f.parent().unwrap_or(&top);
        let sub = dir.strip_prefix(&top).unwrap_or(Path::new("")).to_string_lossy().replace('\\', "/");
        let (name, desc) = skill_front(&std::fs::read_to_string(&f).unwrap_or_default());
        let folder = sub.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(&r.name).to_string();
        // the folder name is what it installs as; the front matter's name is only shown
        let url = if sub.is_empty() { format!("https://github.com/{}/{}", r.owner, r.name) } else { format!("https://github.com/{}/{}/tree/{branch}/{sub}", r.owner, r.name) };
        out.push(json!({"folder": folder, "name": name.unwrap_or_else(|| folder.clone()), "description": desc, "path": sub, "url": url}));
    }
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(out)
}

/// Move a harness's own skill folders into the store and link them back, so they can be shared; each original stays
/// in `.hrm-backup` beside its link. The sync after the list is saved makes the links Harness Manager's.
/// Returns the imported names, and the names left alone because the store has a different skill by that name.
pub fn import_skills(ctx: &Ctx, reg: &mut Registry, harness_id: &str) -> Result<(Vec<String>, Vec<String>)> {
    let Some(main) = reg.profiles.iter().find(|p| p.harness == harness_id && p.main).cloned() else { bail!("no main {harness_id} profile") };
    let Some(dir) = harness::of(&main).item_paths(ctx, &main).skills else { return Ok((vec![], vec![])) };
    let store = skill_store(ctx);
    std::fs::create_dir_all(&store)?;
    let (mut added, mut kept) = (vec![], vec![]);
    for e in std::fs::read_dir(&dir).map(|r| r.flatten().collect::<Vec<_>>()).unwrap_or_default() {
        let p = e.path();
        if !p.is_dir() || crate::shared::is_link(&p) || !p.join("SKILL.md").exists() { continue; }
        let name = e.file_name().to_string_lossy().to_string();
        if !valid_name(&name) { continue; }
        let dst = store.join(&name);
        // the store's own copy, seen through a link above it (the whole skills folder linked to the store, or the store's entry to it)
        if same_file(&p, &dst) { continue; }
        if dst.exists() && dir_hash(&dst) != dir_hash(&p) {
            kept.push(name); // never replace the harness's own version with a different one
            continue;
        }
        if !dst.exists() { std::fs::rename(copy_beside(&store, &name, &p)?, &dst).with_context(|| format!("put {name} into the store"))?; }
        let original = set_aside(&dir, &name)?;
        if let Err(e) = crate::shared::link_dir(&dst, &p) {
            let _ = std::fs::rename(&original, &p);
            return Err(e.context(format!("link {}; it is as it was", p.display())));
        }
        if !reg.skills.iter().any(|s| s.name == name) {
            reg.skills.push(Skill { name: name.clone(), source: "imported".into() });
        }
        let t = Target { kind: "skill".into(), item: name.clone(), harness: harness_id.into(), profile: None };
        if !reg.targets.contains(&t) { reg.targets.push(t); }
        added.push(name);
    }
    Ok((added, kept))
}

// ---------- prompts ----------

fn prompt_files(ctx: &Ctx, reg: &Registry, harness_id: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = vec![];
    let file = |p: &crate::registry::Profile| harness::of(p).item_paths(ctx, p).prompt;
    let main = reg.profiles.iter().find(|p| p.harness == harness_id && p.main).and_then(file);
    for p in reg.profiles.iter().filter(|p| p.harness == harness_id) {
        if let Some(f) = file(p) {
            // a Claude profile whose CLAUDE.md is an import of the main one (and a line at most) follows it; an import of anything else is its own text
            let follows = harness_id == "claude" && !p.main && main.as_ref().is_some_and(|m| std::fs::read_to_string(&f).is_ok_and(|t| t.lines().count() <= 2 && t.trim_start().lines().next().and_then(|l| l.trim_end().strip_prefix('@')).is_some_and(|to| {
                let to = to.strip_prefix("~/").map(|r| ctx.home.join(r)).unwrap_or_else(|| f.with_file_name(to));
                &to == m || std::fs::canonicalize(&to).is_ok_and(|t| std::fs::canonicalize(m).is_ok_and(|m| t == m))
            })));
            if !follows && !files.contains(&f) { files.push(f); }
        }
    }
    files
}

/// Enable a prompt. Every prompt file it replaces is saved into the library first unless the library
/// already holds that text or Harness Manager wrote it itself, so no edit and no account's own file is lost: the list
/// is saved with those texts before the first file is written.
pub fn enable_prompt(ctx: &Ctx, reg: &mut Registry, id: &str) -> Result<()> {
    let harness_id = reg.prompts.iter().find(|p| p.id == id).map(|p| p.harness.clone()).context("no such prompt")?;
    let files = prompt_files(ctx, reg, &harness_id);
    if files.is_empty() { bail!("no {harness_id} account here has a prompt file to write"); }
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    for (n, f) in files.iter().enumerate() {
        // (the hrm block is Harness Manager's own: it is never part of a prompt, saved or compared)
        let live = strip_hint(&crate::util::read_or_empty(f)?);
        let wrote = ctx.db.kv_get(&format!("prompt:{}", f.display()))?;
        if live.trim().is_empty() || wrote.as_deref() == Some(live.as_str()) || reg.prompts.iter().any(|p| p.harness == harness_id && p.body == live) { continue; }
        // an edit made outside the app, in a file that was given the enabled prompt: the first one updates that prompt,
        // unless it is the one being written. Any other text is an account's own
        match reg.prompts.iter_mut().find(|p| p.harness == harness_id && p.enabled && p.id != id && wrote.as_deref() == Some(p.body.as_str())) {
            Some(cur) => cur.body = live,
            None => reg.prompts.push(Prompt { id: format!("saved-{}-{n}", crate::util::now_ms()), harness: harness_id.clone(),
                title: format!("Saved {stamp} from {}", f.display()), body: live, enabled: false }),
        }
    }
    let body = reg.prompts.iter().find(|p| p.id == id).map(|p| p.body.clone()).unwrap();
    let out = if ctx.settings.agent_hint { with_hint(&body, &harness_id) } else { body.clone() };
    ctx.save_registry(reg)?;
    for f in &files {
        write_atomic(f, out.as_bytes())?;
        ctx.db.kv_set(&format!("prompt:{}", f.display()), &body)?;
    }
    for p in reg.prompts.iter_mut().filter(|p| p.harness == harness_id) { p.enabled = p.id == id; }
    Ok(())
}

// ---------- the hrm block: how an agent uses the accounts, at the end of every prompt file ----------

const HINT_START: &str = "<!-- hrm:accounts:start -->";
const HINT_END: &str = "<!-- hrm:accounts:end -->";
/// What the block says. `hrm list --json` gives each limit as the share used, which is why the block says so.
const HINT_BODY: &str = "<!-- Written by Harness Manager; `hrm settings agent_hint false` removes it. -->\n\
## Accounts (Harness Manager)\n\
- When asked which account has room, run `hrm list --refresh --json` and compare the limit windows for the requested tool. The percentages are the share used, not left, and a missing limit means unknown, not free.\n\
- Run work under another account only when the user has authorized that account for the task. See `hrm help run` for how to invoke it.";
/// The last line, for a tool whose sessions Harness Manager starts with its MCP tools (`Harness::messaging`).
const HINT_MCP: &str = "- Sessions Harness Manager starts have its `harness-manager` MCP tools: `family` shows how the related sessions (the one that started this one, the ones it started) are doing, `send` messages one of them, `inbox` and `ack` read the messages sent to you, `report` tells the family how far you got. Without them: `hrm family <session>` and `hrm tell <session> <text>`.";
/// The last line for a tool whose sessions take messages through Harness Manager's hook or extension, with no MCP tools.
const HINT_TAKES: &str = "- `hrm family <session>` shows how the related sessions (the one that started this one, the ones it started) are doing, and `hrm tell <session> <text>` messages one of them. Messages sent to this session arrive by themselves; it has no `harness-manager` MCP tools, so answer with `hrm tell`.";
/// The last line for the other tools, which get no MCP tools and take no messages (KL-26).
const HINT_CLI: &str = "- `hrm family <session>` shows how the related sessions (the one that started this one, the ones it started) are doing, and `hrm tell <session> <text>` messages one of them that takes messages. This tool's sessions get no `harness-manager` MCP tools and take no messages.";
/// The tools whose launches carry the `harness-manager` MCP server.
const MCP_TOOLS: [&str; 4] = ["claude", "codex", "copilot", "grok"];

/// The block's text for one tool.
fn hint_body(harness_id: &str) -> String {
    let takes = harness::by_id(harness_id).and_then(|h| h.messaging()).is_some();
    format!("{HINT_BODY}\n{}", if MCP_TOOLS.contains(&harness_id) { HINT_MCP } else if takes { HINT_TAKES } else { HINT_CLI })
}

/// A prompt file's text without the hrm block: the text as its owner wrote it, to the byte. The block goes with
/// the blank line put before it and the line end after it. A start mark whose end is gone is no block: what stands
/// between it and the next block is the owner's.
pub fn strip_hint(text: &str) -> String {
    let Some(first) = text.find(HINT_START) else { return text.to_string() };
    let Some(len) = text[first..].find(HINT_END) else { return text.to_string() };
    let (mut start, mut end) = (text[..first + len].rfind(HINT_START).unwrap_or(first), first + len + HINT_END.len());
    if text[end..].starts_with("\r\n") { end += 2; } else if text[end..].starts_with('\n') { end += 1; }
    for _ in 0..2 {
        if text[..start].ends_with("\r\n") { start -= 2; } else if text[..start].ends_with('\n') { start -= 1; }
    }
    format!("{}{}", &text[..start], &text[end..])
}

/// `base` (a text with no hrm block) with the block for `harness_id` after it, a blank line between. `strip_hint`
/// undoes it exactly.
pub fn with_hint(base: &str, harness_id: &str) -> String {
    let body = hint_body(harness_id);
    if base.is_empty() { format!("{HINT_START}\n{body}\n{HINT_END}\n") } else { format!("{base}\n\n{HINT_START}\n{body}\n{HINT_END}\n") }
}

/// Put every account's prompt file in step with the `agent_hint` setting: on, the file ends with the block (added,
/// or replaced where an older wording stands); off, the block is taken out. Nothing outside the marks changes, and
/// a file that is already right is not written. Answers the files it changed. A file that held only the block is
/// removed with it; an account whose folder is not made yet, a file that cannot be read, and (while the setting is
/// on) one with a start mark whose end is gone are left alone.
pub fn apply_hint(ctx: &Ctx, reg: &Registry) -> Result<Vec<String>> {
    let (mut changed, mut seen) = (vec![], BTreeSet::new());
    for h in reg.profiles.iter().map(|p| p.harness.as_str()).collect::<BTreeSet<_>>() {
        for f in prompt_files(ctx, reg, h) {
            // two tools whose files are links to one (a dotfiles setup) share it: it takes the first one's block
            let file = if cfg!(unix) { std::fs::canonicalize(&f).unwrap_or_else(|_| f.clone()) } else { f.clone() };
            if !seen.insert(file) || !f.parent().map(|d| d.is_dir()).unwrap_or(false) { continue; }
            let live = match crate::util::read_or_empty(&f) { Ok(t) => t, Err(e) => { crate::log::info(&format!("the hrm block: {e:#}")); continue; } };
            let base = strip_hint(&live);
            if ctx.settings.agent_hint && base.contains(HINT_START) {
                crate::log::warn(&format!("the hrm block: {} has a start mark ({HINT_START}) with no end; left alone. Delete that line to get the block again", f.display()));
                continue;
            }
            let want = if ctx.settings.agent_hint { with_hint(&base, h) } else { base };
            if want == live { continue; }
            if want.is_empty() && !crate::shared::is_link(&f) { std::fs::remove_file(&f).with_context(|| format!("could not remove {}", f.display()))?; } else { write_atomic(&f, want.as_bytes())?; }
            changed.push(f.display().to_string());
        }
    }
    Ok(changed)
}

pub fn add_prompt(reg: &mut Registry, harness_id: &str, title: &str, body: &str) -> Result<String> {
    if harness::by_id(harness_id).is_none() { bail!("unknown harness '{harness_id}'"); }
    let id = format!("p{}", crate::util::now_ms());
    reg.prompts.push(Prompt { id: id.clone(), harness: harness_id.into(), title: title.into(), body: body.into(), enabled: false });
    Ok(id)
}

#[cfg(test)]
mod hint_tests {
    #[test]
    fn the_block_promises_mcp_tools_only_to_the_tools_that_get_them() {
        assert!(super::with_hint("", "claude").contains("have its `harness-manager` MCP tools: "));
        let oc = super::with_hint("rules", "opencode");
        assert!(oc.contains("arrive by themselves; it has no `harness-manager` MCP tools") && !oc.contains("have its `harness-manager` MCP tools"), "{oc}");
        assert_eq!(super::strip_hint(&oc), "rules");
        assert!(super::with_hint("", "agy").contains("take no messages"));
    }
}

#[cfg(test)]
mod copy_tests {
    #[cfg(unix)]
    #[test]
    fn unix_a_folder_link_that_leads_back_up_ends_the_copy() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("skill");
        std::fs::create_dir(&src).unwrap();
        std::fs::write(src.join("SKILL.md"), "x").unwrap();
        // a link to a folder beside it is copied with what it holds
        std::fs::create_dir(t.path().join("shared")).unwrap();
        std::fs::write(t.path().join("shared").join("a.txt"), "a").unwrap();
        std::os::unix::fs::symlink("../shared", src.join("shared")).unwrap();
        super::copy_dir(&src, &t.path().join("ok"), &mut (3, 2)).unwrap();
        assert!(t.path().join("ok").join("shared").join("a.txt").is_file());
        assert!(super::copy_dir(&src, &t.path().join("bytes"), &mut (3, 1)).is_err());
        for n in ["up", "again"] { std::os::unix::fs::symlink(".", src.join(n)).unwrap(); }
        assert!(super::copy_dir(&src, &t.path().join("loop"), &mut (20, 1000)).unwrap_err().to_string().contains("leads back"));
    }
}
