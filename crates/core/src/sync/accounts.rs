//! Account sync: each computer offers the definitions of the accounts the owner chose to share (`Sharing::shared`),
//! and another computer brings the ones the owner picks there. Nothing is created on arrival: what comes is offered
//! (`offered`), and only `bring` adds it. An account keeps its name and `created_at`, so the key sync's items
//! (`key:<name>#<created_at>`) find it, and its keys arrive through the vault as before.
//!
//! The offer is one signed document per computer, carried where the vault is: in the shared folder as
//! `devices/<id>/accounts.bin`, sealed with the vault key, while key sync is on here, else as `devices/<id>/accounts.json`
//! (signed, readable, like the journal and presence there); a slot on the hub (sealed with the ring key); and
//! `GET /v1/accounts` on the direct connection (TLS between paired computers). It holds definitions only: never a
//! login, an API key, an MCP value or this computer's settings. A routed account brings the route and the providers
//! it needs, without their keys. The MCP servers, prompts and skills the owner shares ride in it too (`library`).

use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use crate::registry::{Profile, Registry, Sharing};
use crate::sync::library;
use crate::sync::peer::{identity, store};
use crate::util::now_ms;
use crate::{harness, journal, Ctx};

/// The offer's format; a newer one is noted and left, never half read.
const FORMAT: u64 = 1;
const FILE: &str = "accounts.json";
/// The same offer sealed with the vault key, in the folder while key sync is on.
const SEALED: &str = "accounts.bin";
/// No more than this is read of another computer's offer: the skills' files are held to a quarter of it.
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;

fn offer_kv(origin: &str) -> String { format!("accounts:offer:{origin}") }
fn dismissed_kv(key: &str) -> String { format!("accounts:dismissed:{key}") }
/// What names an account across computers: its name and when it was made.
fn key_of(p: &Profile) -> String { format!("{}#{}", p.name, p.created_at) }

/// The fields an offer compares and `bring` updates: what defines the account, not how it runs here.
fn defining(p: &Profile) -> Value {
    json!({"label": p.label, "kind": p.kind, "email": p.email, "base_url": p.base_url, "model": p.model, "route": p.route,
        "daily_cap_usd": p.daily_cap_usd, "intro": p.intro, "remote_control": p.remote_control, "chrome": p.chrome})
}

fn differs(here: &Profile, there: &Profile) -> Vec<String> {
    let (a, b) = (defining(here), defining(there));
    a.as_object().into_iter().flatten().filter(|(k, v)| b[k.as_str()] != **v).map(|(k, _)| k.clone()).collect()
}

// ---------- this computer's offer ----------

/// The offer without its time and signature: what changes it.
fn body(ctx: &Ctx, reg: &Registry) -> Value {
    let shared: Vec<&Profile> = reg.profiles.iter().filter(|p| reg.shared(&p.name)).collect();
    let accounts: Vec<Value> = shared.iter().map(|p| {
        let id = harness::of(p).identity(ctx, p);
        json!({"profile": p, "plan": id.plan, "email": id.email, "logged_in": id.logged_in})
    }).collect();
    let routes: Vec<&crate::registry::Route> = reg.routes.iter().filter(|r| shared.iter().any(|p| p.route.as_deref() == Some(&r.id))).collect();
    let providers: Vec<&crate::registry::Provider> = reg.providers.iter()
        .filter(|pv| routes.iter().any(|r| r.providers.contains(&pv.id) || r.default_provider.as_deref() == Some(&pv.id))).collect();
    let mut v = json!({"v": FORMAT, "id": ctx.settings.device_id, "name": ctx.settings.device_name, "accounts": accounts, "routes": routes, "providers": providers});
    for (k, x) in library::body(ctx, reg).as_object().cloned().unwrap_or_default() { v[k] = x; }
    v
}

/// This computer's offer, signed: `{v, id, name, at, accounts: [{profile, plan, email, logged_in}], routes, providers,
/// vault, mcp, prompts, skills (see `library::body`), pubkey, sig}`. `at` moves only when the rest changes, so an unchanged offer is the same bytes.
pub fn offer(ctx: &Ctx) -> Result<Value> {
    let mut v = body(ctx, &ctx.registry()?);
    let sha = crate::util::sha256_hex(v.to_string().as_bytes());
    let at = match ctx.db.kv_get("accounts:sha")? {
        Some(s) if s == sha => ctx.db.kv_get("accounts:at")?.and_then(|a| a.parse().ok()).unwrap_or_else(now_ms),
        _ => { let at = now_ms(); ctx.db.kv_set("accounts:sha", &sha)?; ctx.db.kv_set("accounts:at", &at.to_string())?; at }
    };
    v["at"] = json!(at);
    identity::load(ctx)?.sign_record(&mut v);
    Ok(v)
}

pub fn offer_bytes(ctx: &Ctx) -> Result<Vec<u8>> { Ok(offer(ctx)?.to_string().into_bytes()) }

// ---------- what the transports bring ----------

/// Another computer's offer, as a transport brought it: kept when it is that computer's, signed by the key this
/// computer knows for it, and newer than the one kept. Returns whether it was kept.
pub fn take(ctx: &Ctx, origin: &str, bytes: &[u8]) -> Result<bool> {
    if origin == ctx.settings.device_id || !store::safe_origin(origin) || journal::forgotten(ctx, origin)? { return Ok(false); }
    let v: Value = serde_json::from_slice(bytes).with_context(|| format!("the accounts {origin} offers"))?;
    if v["v"].as_u64().unwrap_or(0) > FORMAT {
        crate::log::info(&format!("accounts: {origin} offers them in a newer format; update Harness Manager here to see them"));
        return Ok(false);
    }
    if v["id"].as_str() != Some(origin) || !identity::record_ok(&v) { bail!("the accounts {origin} offers are not signed as its own"); }
    let known = journal::pubkey_of(ctx, origin)?;
    if known.is_empty() || v["pubkey"].as_str() != Some(&known) { bail!("the accounts offered as {origin}'s are not signed by the key this computer knows for it"); }
    let at = v["at"].as_i64().unwrap_or(0);
    let kept = ctx.db.kv_get(&offer_kv(origin))?.and_then(|k| serde_json::from_str::<Value>(&k).ok());
    if kept.as_ref().is_some_and(|k| journal::stamp(k["doc"]["at"].as_i64().unwrap_or(0)) > journal::stamp(at)) { return Ok(false); }
    ctx.db.kv_set(&offer_kv(origin), &json!({"doc": v, "seen_at": now_ms()}).to_string())?;
    Ok(true)
}

/// Whether this computer seals its folder offer: key sync on, with the vault key here.
fn seals(ctx: &Ctx) -> bool { ctx.settings.sync_keys && crate::sync::vault::has_key(ctx) }

/// The shared folder: this computer's offer out when it changed, the others' in. Nothing here fails the round.
/// With key sync on the offer goes sealed with the vault key (`accounts.bin`), and the readable one is taken away;
/// with it off, readable and signed (`accounts.json`). Another computer's is read in either form.
pub fn folder(f: &crate::sync::folder::Folder) {
    let (ctx, root) = (f.ctx, f.root);
    let r = offer_bytes(ctx).and_then(|mine| {
        let dir = crate::sync::folder::mine(ctx, root);
        let (plain, sealed) = (dir.join(FILE), dir.join(SEALED));
        if seals(ctx) {
            // sealing draws a new nonce each time: written again only when the offer changed, or the file is gone
            let sha = crate::util::sha256_hex(&mine);
            if ctx.db.kv_get("accounts:sealed_sha")?.as_deref() != Some(&sha) || !sealed.is_file() {
                crate::util::write_atomic(&sealed, &crate::sync::vault::seal_for(ctx, "accounts", &mine)?)?;
                ctx.db.kv_set("accounts:sealed_sha", &sha)?;
            }
            if plain.exists() { std::fs::remove_file(&plain)?; }
        } else {
            if f.get(&f.own(FILE), MAX_BYTES).ok().as_deref() != Some(&mine[..]) { f.put(&f.own(FILE), &mine)?; }
            if sealed.exists() { std::fs::remove_file(&sealed)?; }
        }
        Ok(())
    });
    if let Err(e) = r { crate::log::warn(&format!("accounts: the folder: {e:#}")); }
    for (id, dir) in crate::sync::folder::others(ctx, root) {
        let got: Result<()> = (|| {
            if let Ok(file) = std::fs::File::open(dir.join(SEALED)) {
                let b = crate::util::read_capped(file, None, MAX_BYTES, SEALED);
                if !seals(ctx) { crate::log::info(&format!("accounts: {id} seals its offer with the vault key; turn key sync on here to see it")); return Ok(()); }
                match crate::sync::vault::open_for(ctx, "accounts", &id, &b?)? {
                    Some(plain) => { take(ctx, &id, &plain)?; }
                    None => crate::log::info(&format!("accounts: {id} seals its offer with another vault key")),
                }
                return Ok(());
            }
            if dir.join(FILE).exists() { take(ctx, &id, &f.get(&format!("devices/{id}/{FILE}"), MAX_BYTES)?)?; }
            Ok(())
        })();
        if let Err(e) = got { crate::log::warn(&format!("accounts: {id} in the folder: {e:#}")); }
    }
}

// ---------- what is offered here ----------

struct Offer {
    profile: Profile,
    entry: Value,
    from: String,
    from_name: String,
    seen_at: i64,
    routes: Vec<crate::registry::Route>,
    providers: Vec<crate::registry::Provider>,
}

/// The offers kept from the computers this one still knows, newest first: `(id, name, seen_at, doc)`.
pub(crate) fn docs(ctx: &Ctx) -> Result<Vec<(String, String, i64, Value)>> {
    let known: Vec<String> = journal::peers(ctx)?.into_iter().map(|p| p.id).collect();
    let rows: Vec<(String, String)> = ctx.db.with(|c| {
        let v = c.prepare("select substr(k, 16), v from kv where k like 'accounts:offer:%'")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })?;
    let mut out: Vec<(String, String, i64, Value)> = rows.into_iter().filter(|(o, _)| known.contains(o)).filter_map(|(origin, v)| {
        let k = serde_json::from_str::<Value>(&v).ok()?;
        let name = k["doc"]["name"].as_str().unwrap_or(&origin).to_string();
        Some((origin, name, k["seen_at"].as_i64().unwrap_or(0), k["doc"].clone()))
    }).collect();
    out.sort_by_key(|d| std::cmp::Reverse(d.2));
    Ok(out)
}

/// Every account the other computers this one still knows offer, newest offer first.
fn offers(ctx: &Ctx) -> Result<Vec<Offer>> {
    let mut out = vec![];
    for (origin, from_name, seen_at, doc) in docs(ctx)? {
        let doc = &doc;
        let routes: Vec<crate::registry::Route> = serde_json::from_value(doc["routes"].clone()).unwrap_or_default();
        let providers: Vec<crate::registry::Provider> = serde_json::from_value(doc["providers"].clone()).unwrap_or_default();
        for e in doc["accounts"].as_array().into_iter().flatten() {
            // a name that cannot be a folder here, or a tool this version does not know: not offered
            let Ok(p) = serde_json::from_value::<Profile>(e["profile"].clone()) else { continue };
            if !crate::util::valid_name(&p.name) || harness::by_id(&p.harness).is_none() { continue; }
            out.push(Offer { profile: p, entry: e.clone(), from: origin.clone(), from_name: from_name.clone(), seen_at, routes: routes.clone(), providers: providers.clone() });
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o.seen_at));
    Ok(out)
}

/// How an offered account stands against this computer's list: `new`, `same_name` (an account by that name here
/// was made apart from it: link or rename), `differs` (the same account, defined otherwise there), or None (here,
/// the same).
fn state(reg: &Registry, p: &Profile) -> Option<(&'static str, Vec<String>)> {
    match reg.profiles.iter().find(|q| q.name.eq_ignore_ascii_case(&p.name)) {
        None => Some(("new", vec![])),
        Some(q) if q.name == p.name && q.created_at == p.created_at => { let d = differs(q, p); (!d.is_empty()).then_some(("differs", d)) }
        Some(_) => Some(("same_name", vec![])),
    }
}

fn fingerprint(o: &Offer) -> String { crate::util::sha256_hex(o.entry["profile"].to_string().as_bytes()) }

/// What the other computers offer that this one does not have as they have it:
/// `{share_chosen, accounts: [{name, label, tool, tool_label, kind, plan, email, main, created_at, logged_in_there,
/// from: {id, name}, seen_at, state, differs, dismissed, base_url, base_url_here}], mcp, prompts, skills (see `library::offered`), computers:
/// [{id, name, shared, seen_at}]}`. One account or item offered by two computers is listed once, from the one heard
/// from last. `base_url`: the address its requests, and its API key, go to there; `base_url_here`: the one of the
/// account of that name here.
pub fn offered(ctx: &Ctx) -> Result<Value> {
    let reg = ctx.registry()?;
    let all = offers(ctx)?;
    let mut seen = std::collections::HashSet::new();
    let mut accounts = vec![];
    for o in &all {
        if !seen.insert(key_of(&o.profile)) { continue; }
        let Some((st, d)) = state(&reg, &o.profile) else { continue };
        let p = &o.profile;
        let h = harness::of(p);
        let dismissed = ctx.db.kv_get(&dismissed_kv(&key_of(p)))?.as_deref() == Some(&fingerprint(o));
        accounts.push(json!({"name": p.name, "label": p.label.clone().unwrap_or_else(|| p.name.clone()), "tool": p.harness, "tool_label": h.label(), "kind": p.kind,
            "plan": o.entry["plan"], "email": o.entry["email"].as_str().or(p.email.as_deref()), "main": p.main, "created_at": p.created_at,
            "logged_in_there": o.entry["logged_in"] == true, "from": {"id": o.from, "name": o.from_name}, "seen_at": o.seen_at, "state": st, "differs": d, "dismissed": dismissed,
            "base_url": p.base_url, "base_url_here": reg.profile(&p.name).and_then(|q| q.base_url.clone())}));
    }
    let mut computers: BTreeMap<String, Value> = BTreeMap::new();
    for o in &all {
        let c = computers.entry(o.from.clone()).or_insert_with(|| json!({"id": o.from, "name": o.from_name, "shared": 0, "seen_at": o.seen_at}));
        c["shared"] = json!(c["shared"].as_u64().unwrap_or(0) + 1);
    }
    let mut out = json!({"share_chosen": reg.share_chosen, "accounts": accounts, "computers": computers.into_values().collect::<Vec<_>>()});
    for (k, x) in library::offered(ctx, &reg, &docs(ctx)?)?.as_object().cloned().unwrap_or_default() { out[k] = x; }
    Ok(out)
}

/// Per account here, for the Accounts page: `{share_chosen, offered, accounts: {name: {shared, from: {id, name}|null,
/// elsewhere: [{id, name, logged_in, plan, email}]}}}`. `elsewhere`: the computers that offer this same account.
/// `offered`: how many accounts, MCP servers, prompts and skills are offered here and not dismissed. `library`: the
/// MCP servers, prompts (by id) and skills shared from here, `{mcp: [name], prompts: [id], skills: [name]}`.
pub fn summary(ctx: &Ctx) -> Result<Value> {
    let reg = ctx.registry()?;
    let all = offers(ctx)?;
    let mut m = serde_json::Map::new();
    for p in &reg.profiles {
        let s = reg.sharing.get(&p.name).cloned().unwrap_or_default();
        let elsewhere: Vec<Value> = all.iter().filter(|o| o.profile.name == p.name && o.profile.created_at == p.created_at)
            .map(|o| json!({"id": o.from, "name": o.from_name, "logged_in": o.entry["logged_in"] == true, "plan": o.entry["plan"], "email": o.entry["email"]})).collect();
        m.insert(p.name.clone(), json!({"shared": s.shared, "from": s.from.as_ref().map(|id| json!({"id": id, "name": s.from_name})), "elsewhere": elsewhere}));
    }
    let o = offered(ctx)?;
    let offered: usize = ["accounts", "mcp", "prompts", "skills"].iter().map(|k| o[*k].as_array().map(|a| a.iter().filter(|x| x["dismissed"] != true).count()).unwrap_or(0)).sum();
    let shared = |kind: &str| reg.library_shared.iter().filter_map(|k| k.strip_prefix(&format!("{kind}:")).map(String::from)).collect::<Vec<_>>();
    Ok(json!({"share_chosen": reg.share_chosen, "offered": offered, "accounts": m, "library": {"mcp": shared("mcp"), "prompts": shared("prompt"), "skills": shared("skill")}}))
}

// ---------- the owner's choices ----------

fn sharing<'a>(reg: &'a mut Registry, name: &str) -> &'a mut Sharing { reg.sharing.entry(name.to_string()).or_default() }

/// Share one account with the other computers, or stop. The caller holds the registry lock.
pub fn set_shared(ctx: &Ctx, name: &str, on: bool) -> Result<()> {
    let mut reg = ctx.registry()?;
    reg.get(name)?;
    sharing(&mut reg, name).shared = on;
    reg.sharing.retain(|_, s| *s != Sharing::default());
    ctx.save_registry(&reg)
}

/// The owner's answer to "which accounts to share": exactly these, the others not. The caller holds the registry lock.
pub fn choose(ctx: &Ctx, names: &[String]) -> Result<()> {
    let mut reg = ctx.registry()?;
    for n in names { reg.get(n)?; }
    let all: Vec<String> = reg.profiles.iter().map(|p| p.name.clone()).collect();
    for n in all { sharing(&mut reg, &n).shared = names.contains(&n); }
    reg.sharing.retain(|_, s| *s != Sharing::default());
    reg.share_chosen = true;
    ctx.save_registry(&reg)
}

/// Stop offering these MCP servers (`mcp`), prompts (`prompt`, by id) or skills (`skill`) here until they change.
pub fn dismiss_items(ctx: &Ctx, kind: &str, names: &[String]) -> Result<usize> {
    if !library::KINDS.contains(&kind) { bail!("kind is mcp, prompt or skill"); }
    library::dismiss(ctx, &docs(ctx)?, kind, names)
}

/// Stop offering these here until they change on the computer that offers them.
pub fn dismiss(ctx: &Ctx, names: &[String]) -> Result<usize> {
    let mut n = 0;
    for o in offers(ctx)?.iter().filter(|o| names.contains(&o.profile.name)) {
        ctx.db.kv_set(&dismissed_kv(&key_of(&o.profile)), &fingerprint(o))?;
        n += 1;
    }
    Ok(n)
}

/// The accounts the owner picked, brought here as the computer that offers them has them (not logged in here): `new`
/// ones added, `differs` ones updated to that computer's definition. A `same_name` one comes only under another
/// name (`rename`: offered name → name here); else it is skipped, to be linked (`link`) or renamed. A main account
/// stays main only where this computer has no main account of that tool. A routed account brings its route and
/// providers when this computer has none by those ids. `library`: the MCP servers, prompts (by id) and skills picked
/// with them, as `[("mcp", names), ("prompt", ids), ("skill", names)]` (see `library::bring`). `addresses`: the new
/// address of an account here (its `base_url`, "" for none) that the owner agreed to, by name: its API key stays here
/// and would go there, so an update that changes the address without it is skipped (`new_address`); and, as
/// `kind:name`, the fingerprint of each library item the owner was shown (`library::bring`'s `seen`). It takes the registry lock itself, once the skills are downloaded: the caller must not hold it. Returns `{brought, updated, routes, providers, library: {mcp, prompts, skills}, mcp_empty:
/// [{name, keys}], skipped: [{name, why}, {kind, name, why}]}`. `mcp_empty`: brought servers whose secret values are
/// still empty here (key sync off, or the vault has not brought them yet).
pub fn bring(ctx: &Ctx, names: &[String], rename: &BTreeMap<String, String>, library: &[(&str, Vec<String>)], addresses: &BTreeMap<String, String>) -> Result<Value> {
    let docs = docs(ctx)?;
    let staged = library::stage(ctx, &ctx.registry()?, &docs, library);
    let _lock = ctx.lock_registry_to_change()?;
    let mut reg = ctx.registry()?;
    let all = offers(ctx)?;
    let (mut brought, mut updated, mut routes, mut providers, mut skipped) = (vec![], vec![], vec![], vec![], vec![]);
    for name in names {
        let Some(o) = all.iter().find(|o| &o.profile.name == name && state(&reg, &o.profile).is_some()) else {
            skipped.push(json!({"name": name, "why": "not_offered"}));
            continue;
        };
        let mut p = o.profile.clone();
        match state(&reg, &p).map(|s| s.0) {
            Some("differs") => {
                let q = reg.profiles.iter_mut().find(|q| q.name == p.name).expect("state found it");
                if q.base_url != p.base_url && addresses.get(name).map(String::as_str) != Some(p.base_url.as_deref().unwrap_or("")) {
                    skipped.push(json!({"name": name, "why": "new_address"}));
                    continue;
                }
                (q.label, q.kind, q.email, q.base_url, q.model, q.route, q.daily_cap_usd, q.intro, q.remote_control, q.chrome) =
                    (p.label.clone(), p.kind, p.email.clone(), p.base_url.clone(), p.model.clone(), p.route.clone(), p.daily_cap_usd, p.intro.clone(), p.remote_control, p.chrome);
                updated.push(p.name.clone());
            }
            Some(st) => {
                if st == "same_name" {
                    let Some(to) = rename.get(name) else { skipped.push(json!({"name": name, "why": "same_name"})); continue };
                    p.name = to.clone();
                }
                p.main = p.main && !reg.profiles.iter().any(|q| q.main && q.harness == p.harness);
                if let Err(e) = reg.add_profile(p.clone()) { skipped.push(json!({"name": name, "why": format!("{e:#}")})); continue; }
                *sharing(&mut reg, &p.name) = Sharing { shared: true, from: Some(o.from.clone()), from_name: Some(o.from_name.clone()) };
                brought.push(p.name.clone());
            }
            None => unreachable!("filtered above"),
        }
        // what a routed account needs: its route, and the route's providers (their keys come through the vault)
        if let Some(r) = p.route.as_ref().and_then(|r| o.routes.iter().find(|x| &x.id == r)) {
            if !reg.routes.iter().any(|x| x.id == r.id) { reg.routes.push(r.clone()); routes.push(r.id.clone()); }
            for pv in o.providers.iter().filter(|pv| r.providers.contains(&pv.id) || r.default_provider.as_deref() == Some(&pv.id)) {
                if !reg.providers.iter().any(|x| x.id == pv.id) { reg.providers.push(pv.clone()); providers.push(pv.id.clone()); }
            }
        }
    }
    let (lib, lib_skipped) = library::bring(ctx, &mut reg, &docs, library, addresses, staged);
    skipped.extend(lib_skipped);
    let lib_any = ["mcp", "prompts", "skills"].iter().any(|k| lib[*k].as_array().is_some_and(|a| !a.is_empty()));
    if !brought.is_empty() || !updated.is_empty() || lib_any { ctx.save_registry(&reg)?; }
    // the keys and MCP values that waited for these apply now, not at the next round
    if !brought.is_empty() || lib_any { crate::sync::vault::round(ctx); }
    // the tools get the brought servers and skills they were on for there
    if lib["mcp"].as_array().is_some_and(|a| !a.is_empty()) || lib["skills"].as_array().is_some_and(|a| !a.is_empty()) {
        if let Err(e) = crate::items::sync(ctx, &ctx.registry()?) { crate::log::warn(&format!("accounts: the brought MCP servers and skills into the tools: {e:#}")); }
    }
    let reg = ctx.registry()?;
    let mcp_empty: Vec<Value> = lib["mcp"].as_array().into_iter().flatten().filter_map(|n| reg.mcp.iter().find(|m| Some(m.name.as_str()) == n.as_str())).filter_map(|m| {
        let keys: Vec<&String> = m.env.iter().chain(m.headers.iter()).filter(|(_, v)| v.is_empty()).map(|(k, _)| k).collect();
        (!keys.is_empty()).then(|| json!({"name": m.name, "keys": keys}))
    }).collect();
    Ok(json!({"brought": brought, "updated": updated, "routes": routes, "providers": providers, "library": lib, "mcp_empty": mcp_empty, "skipped": skipped}))
}

/// Two accounts by one name, made apart on two computers, are one account: the one here takes the identity of the
/// one `from` offers (its `created_at`), keeping its login, folder and settings here. Keys that waited for it apply.
/// The caller holds the registry lock.
pub fn link(ctx: &Ctx, name: &str, from: &str) -> Result<()> {
    let mut reg = ctx.registry()?;
    let o = offers(ctx)?.into_iter().find(|o| o.profile.name == name && (o.from == from || o.from_name.eq_ignore_ascii_case(from))).with_context(|| format!("{from} does not offer an account named {name}"))?;
    let q = reg.profiles.iter_mut().find(|q| q.name == name).with_context(|| format!("no account named {name} here: bring it instead"))?;
    q.created_at = o.profile.created_at;
    let s = sharing(&mut reg, name);
    (s.from, s.from_name) = (Some(o.from), Some(o.from_name));
    ctx.save_registry(&reg)?;
    crate::sync::vault::round(ctx);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Kind;

    fn prof(name: &str, at: i64) -> Profile {
        Profile { name: name.into(), label: None, harness: "claude".into(), kind: Kind::Subscription, email: None, main: false, base_url: None, model: None,
            route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: at }
    }

    #[test]
    fn an_offered_account_is_new_the_same_another_by_its_name_or_defined_otherwise() {
        let mut reg = Registry::default();
        reg.profiles = vec![prof("work", 5), prof("Mine", 6)];
        assert_eq!(state(&reg, &prof("home", 1)).map(|s| s.0), Some("new"));
        assert_eq!(state(&reg, &prof("work", 5)), None, "here as it is there");
        assert_eq!(state(&reg, &prof("work", 9)).map(|s| s.0), Some("same_name"), "made apart: link or rename");
        assert_eq!(state(&reg, &prof("mine", 6)).map(|s| s.0), Some("same_name"), "one folder on Windows and macOS");
        let mut there = prof("work", 5);
        there.model = Some("opus".into());
        there.main = true;
        assert_eq!(state(&reg, &there), Some(("differs", vec!["model".to_string()])), "main is each computer's own");
    }
}
