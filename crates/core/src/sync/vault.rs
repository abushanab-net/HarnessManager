//! Key sync (issue #3): account API keys and router provider keys, carried between the owner's computers that turn
//! it on. Each computer keeps one snapshot, `vault.bin` in its data folder: every item it knows, sealed with the
//! **vault key** and bound to the computer that sealed it. The vault key is its own recovery key, made on the first
//! computer and typed on each other one; pairing never carries it, so turning key sync on is the opt-in. The same
//! sealed bytes travel on every transport: `GET /v1/vault` on the direct connection, one slot per computer on the
//! hub, `devices/<id>/vault.bin` in the shared folder. A computer without the vault key sees ciphertext.
//!
//! Items merge by counter, not by clock: the higher `(n, by)` wins, and a deleted key stays as a marker (`val`
//! None), so a computer that was away deletes it too and an older snapshot cannot bring it back. A key that a computer
//! only had when it turned key sync on counts 0: it gives way to every key set since, and of two such the first to
//! join holds. Each computer
//! publishes what it merged, so keys also reach a computer through any other one. Received keys go into this
//! computer's credential store, where the router and the tools read them as before. Logins stay out. An MCP server's
//! env and header values come in only for a server the owner shares (`sync::accounts`), as `mcp:<server>:<env|header>:<key>`,
//! and are written only on a computer where that server is shared too.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{anyhow, bail, Context, Result};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::registry::{Kind, McpServer, Profile, Registry};
use crate::sync::hub;
use crate::util::now_ms;
use crate::{secrets, Ctx};

const FILE: &str = "vault.bin";
/// The snapshot's format; a newer one is refused, never half read.
const FORMAT: u32 = 1;
/// No more than this is read of another computer's snapshot.
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;
/// The key id that leads every sealed snapshot: 8 hex characters of the key's own hash.
const KID: usize = 8;

/// One key as the vault knows it: its counter, the computer that set it, when (shown only), and the value, or None
/// once deleted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub n: u64,
    pub by: String,
    pub at: i64,
    pub val: Option<String>,
}

/// Items by name: `key:<account>#<created_at>` or `provider:<id>`. The account's `created_at` keeps two accounts that
/// share a name on computers without a shared account list apart, and an account made again under an old name.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Snapshot {
    v: u32,
    items: BTreeMap<String, Item>,
}

pub(super) fn key_target(device_id: &str) -> String { format!("{}:vault-key:{device_id}", secrets::prefix()) }

fn seed(ctx: &Ctx) -> Option<String> {
    secrets::read(&key_target(&ctx.settings.device_id)).map(|(_, b)| String::from_utf8_lossy(&b).trim().to_string()).filter(|s| s.len() == 32)
}

/// The vault key, or None where there never was one. One that was here (its snapshot is) and does not read just now
/// is an error, never a reason to make another: the snapshot sealed with it would open no more.
fn kept_seed(ctx: &Ctx) -> Result<Option<String>> {
    match secrets::lookup(&key_target(&ctx.settings.device_id)).map(|r| r.map(|(_, b)| String::from_utf8_lossy(&b).trim().to_string()).filter(|s| s.len() == 32)) {
        Ok(Some(s)) => Ok(Some(s)),
        Ok(None) if !path(ctx).exists() => Ok(None),
        _ => bail!("this computer's vault key cannot be read just now: unlock its credential store and restart Harness Manager, or enter the vault key shown on another computer"),
    }
}

/// The vault key for a computer approved onto the hub, made now when this one has none. Key sync itself stays as it is
/// on both: each owner turns it on.
pub(super) fn seed_to_give(ctx: &Ctx) -> Result<String> {
    if let Some(s) = kept_seed(ctx)? { return Ok(s); }
    let s = hub::new_seed()?;
    set_seed(ctx, &s)?;
    Ok(s)
}

pub fn has_key(ctx: &Ctx) -> bool { seed(ctx).is_some() }

fn key(ctx: &Ctx) -> Result<[u8; 32]> {
    hub::seed_key(&seed(ctx).context("no vault key on this computer: turn key sync on, or enter the key shown on the computer that turned it on first")?)
}

fn kid(key: &[u8; 32]) -> String { hex::encode(&Sha256::digest(key)[..KID / 2]) }

/// Sealed in as associated data: a snapshot opens only as the one `origin` sealed with this key, in this format.
fn aad(origin: &str, kid: &str) -> Vec<u8> { format!("hrm-vault\n{FORMAT}\n{origin}\n{kid}").into_bytes() }

/// `kid ++ nonce ++ ciphertext`.
fn seal(key: &[u8; 32], origin: &str, s: &Snapshot) -> Result<Vec<u8>> {
    let k = kid(key);
    Ok([k.as_bytes(), &hub::seal(key, &serde_json::to_vec(s)?, &aad(origin, &k))?].concat())
}

enum Opened {
    Snapshot(Snapshot),
    /// Sealed with another vault key, by this id.
    OtherKey(String),
}

/// Never without the associated data: unlike the hub's `decrypt`, no fallback for blobs sealed before it was bound.
fn open(key: &[u8; 32], origin: &str, bytes: &[u8]) -> Result<Opened> {
    if bytes.len() < KID + 12 + 16 { bail!("the vault of {origin} is too short to be one"); }
    let (k, rest) = bytes.split_at(KID);
    let k = String::from_utf8_lossy(k).into_owned();
    if k != kid(key) { return Ok(Opened::OtherKey(k)); }
    let (nonce, ct) = rest.split_at(12);
    let plain = ChaCha20Poly1305::new_from_slice(key)?.decrypt(&Nonce::from(<[u8; 12]>::try_from(nonce)?), Payload { msg: ct, aad: &aad(origin, &k) })
        .map_err(|_| anyhow!("the vault of {origin} does not open: it was sealed as another computer's, or changed on the way"))?;
    let s: Snapshot = serde_json::from_slice(&plain).with_context(|| format!("the vault of {origin}"))?;
    if s.v != FORMAT { bail!("the vault of {origin} is format {}, this version reads {FORMAT}: update Harness Manager", s.v); }
    Ok(Opened::Snapshot(s))
}

fn path(ctx: &Ctx) -> PathBuf { ctx.data.join(FILE) }

fn empty() -> Snapshot { Snapshot { v: FORMAT, items: BTreeMap::new() } }

/// This computer's snapshot; none yet is an empty one.
fn load(ctx: &Ctx, key: &[u8; 32]) -> Result<Snapshot> {
    let bytes = match std::fs::read(path(ctx)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(empty()),
        Err(e) => return Err(e).with_context(|| format!("read {}", path(ctx).display())),
    };
    match open(key, &ctx.settings.device_id, &bytes)? {
        Opened::Snapshot(s) => Ok(s),
        Opened::OtherKey(_) => bail!("{} was sealed with another vault key", path(ctx).display()),
    }
}

fn save(ctx: &Ctx, key: &[u8; 32], s: &Snapshot) -> Result<()> { crate::util::write_atomic_private(&path(ctx), &seal(key, &ctx.settings.device_id, s)?) }

/// Load, change and save under the lock every Harness Manager process shares; saved only when `f` says it changed.
fn change(ctx: &Ctx, key: &[u8; 32], f: impl FnOnce(&mut Snapshot) -> Result<bool>) -> Result<()> {
    let _lock = crate::util::NamedLock::take("vault");
    let mut s = load(ctx, key)?;
    if f(&mut s)? { save(ctx, key, &s)?; }
    Ok(())
}

fn applied_kv(name: &str) -> String { format!("vault:applied:{name}") }
fn error_kv(name: &str) -> String { format!("vault:error:{name}") }
/// The item last written to (or deleted from) this computer's store: its `(n, by)`. A marker of a version before
/// 1.18 holds the counter alone, read as `(n, "")`: an item of that counter by any computer is newer, and is written
/// again once (the same value, or the one a tie gave it).
fn applied(ctx: &Ctx, name: &str) -> (u64, String) {
    let v = ctx.db.kv_get(&applied_kv(name)).ok().flatten().unwrap_or_default();
    let (n, by) = v.split_once(' ').unwrap_or((&v, ""));
    (n.parse().unwrap_or(0), by.to_string())
}
fn mark_applied(ctx: &Ctx, name: &str, it: &Item) -> Result<()> { ctx.db.kv_set(&applied_kv(name), &format!("{} {}", it.n, it.by)) }
/// The item, or one that wins over it, is already in this computer's store. The counter alone would miss a tie that
/// another computer's item won: its value would never be written here.
fn is_applied(ctx: &Ctx, name: &str, it: &Item) -> bool {
    let (n, by) = applied(ctx, name);
    // two that count 0 are decided by their time, which the marker does not hold
    if (it.n, n) == (0, 0) { it.by == by } else { (it.n, &it.by) <= (n, &by) }
}

/// The higher counter wins; of two equal ones, the higher computer id, so every computer picks the same. Of two that
/// count 0, the one that joined the vault first.
fn wins(a: &Item, b: &Item) -> bool {
    if (a.n, b.n) == (0, 0) { (a.at, &a.by) < (b.at, &b.by) } else { (a.n, &a.by) > (b.n, &b.by) }
}

/// `theirs` into `mine`: how many items changed. Items of kinds this version does not apply are kept, so they
/// travel on to computers that do.
fn merge(mine: &mut Snapshot, theirs: Snapshot) -> usize {
    let mut n = 0;
    for (k, it) in theirs.items {
        if mine.items.get(&k).is_none_or(|m| wins(&it, m)) { mine.items.insert(k, it); n += 1; }
    }
    n
}

pub fn account_item(p: &Profile) -> String { format!("key:{}#{}", p.name, p.created_at) }
pub fn mcp_item(server: &str, kind: &str, key: &str) -> String { format!("mcp:{server}:{kind}:{key}") }

/// The values of the MCP servers shared here, into the vault, as this computer has them. Run before each apply, so a
/// change reaches the others at the next round. An empty value is never noted: a server brought here has its values
/// empty until the vault fills them, and noting that would delete them everywhere (`note_mcp_edit` notes a removal).
/// Nor is a value whose item from another computer waits to be applied: the older one here would undo it everywhere.
fn note_mcp(ctx: &Ctx) {
    if !ctx.settings.sync_keys { return; }
    let (Ok(reg), Ok(vault)) = (ctx.registry(), key(ctx).and_then(|k| load(ctx, &k))) else { return };
    for m in reg.mcp.iter().filter(|m| reg.item_shared("mcp", &m.name)) {
        for (kind, map) in [("env", &m.env), ("header", &m.headers)] {
            for (k, v) in map.iter().filter(|(_, v)| !v.is_empty()) {
                let name = mcp_item(&m.name, kind, k);
                if vault.items.get(&name).is_none_or(|it| is_applied(ctx, &name, it)) { note_from(ctx, &name, Some(v), 0); }
            }
        }
    }
}

/// The owner's edit of a shared MCP server, at once: the values it set, and those it emptied or took off as removals.
pub fn note_mcp_edit(ctx: &Ctx, old: &McpServer, new: &McpServer) {
    for (kind, was, now) in [("env", &old.env, &new.env), ("header", &old.headers, &new.headers)] {
        let set = |m: &BTreeMap<String, String>, k: &str| m.get(k).filter(|v| !v.is_empty()).cloned();
        for k in was.keys().chain(now.keys().filter(|k| !was.contains_key(*k))) {
            let v = set(now, k);
            if set(was, k) != v { note(ctx, &mcp_item(&new.name, kind, k), v.as_deref()); }
        }
    }
}
pub fn provider_item(id: &str) -> String { format!("provider:{id}") }

/// A key set (`Some`) or deleted (`None`) on this computer, into the vault when key sync is on. Never fails the
/// change it follows: a vault that cannot take it says so in the log, and the next turn-on seeds it.
fn note(ctx: &Ctx, name: &str, val: Option<&str>) { note_from(ctx, name, val, 1) }

/// `first`: the count of an item the vault does not know yet, 0 for a value that was only found here.
fn note_from(ctx: &Ctx, name: &str, val: Option<&str>, first: u64) {
    if !ctx.settings.sync_keys { return; }
    let r = key(ctx).and_then(|key| change(ctx, &key, |s| {
        let n = match s.items.get(name) {
            Some(i) if i.val.as_deref() == val => return Ok(false),
            Some(i) => i.n + 1,
            None if val.is_none() => return Ok(false),
            None => first,
        };
        let it = Item { n, by: ctx.settings.device_id.clone(), at: now_ms(), val: val.map(String::from) };
        // this computer's store holds it already
        mark_applied(ctx, name, &it)?;
        s.items.insert(name.into(), it);
        Ok(true)
    }));
    if let Err(e) = r { crate::log::warn(&format!("key sync: the change to {name} did not reach the vault: {e:#}")); }
}

pub fn note_account(ctx: &Ctx, p: &Profile, val: Option<&str>) { note(ctx, &account_item(p), val) }
pub fn note_provider(ctx: &Ctx, id: &str, val: Option<&str>) { note(ctx, &provider_item(id), val) }

/// The keys this computer holds that the vault does not know yet, added as its own: run at each turn-on, before the
/// other computers' vaults came in, so they count 0 and a key another computer already set keeps its value.
fn seed_here(ctx: &Ctx, key: &[u8; 32]) -> Result<usize> {
    let reg = ctx.registry()?;
    let mut found: Vec<(String, String)> = reg.profiles.iter().filter(|p| p.kind == Kind::ApiKey)
        .filter_map(|p| secrets::get_key(&secrets::key_target(&p.name)).map(|v| (account_item(p), v))).collect();
    found.extend(reg.providers.iter().filter_map(|p| secrets::get_key(&secrets::provider_target(&p.id)).map(|v| (provider_item(&p.id), v))));
    let mut added = 0;
    change(ctx, key, |s| {
        for (name, val) in found {
            if s.items.contains_key(&name) { continue; }
            let it = Item { n: 0, by: ctx.settings.device_id.clone(), at: now_ms(), val: Some(val) };
            mark_applied(ctx, &name, &it)?;
            s.items.insert(name.clone(), it);
            added += 1;
        }
        Ok(added > 0)
    })?;
    Ok(added)
}

/// What an item means here.
enum Here {
    /// Write or delete this credential.
    Apply(String),
    /// Its account or provider is not here (yet): kept, and tried again each round.
    Wait,
    /// An account by that name is here, made apart from the one the key belongs to (another `created_at`): never
    /// written, and never marked done, so it applies once the two are linked (`sync::accounts::link`). Shown.
    Other,
    /// Nothing to do here, ever: a kind a newer version applies, or an MCP value whose name cannot be one.
    Skip,
}

fn here(reg: &Registry, name: &str, deleted: bool) -> Here {
    if let Some(rest) = name.strip_prefix("key:") {
        let Some((acct, made)) = rest.rsplit_once('#') else { return Here::Skip };
        // Windows keeps one credential for names that differ only in case: an account so named here owns it
        let mine = reg.profiles.iter().find(|p| p.name.eq_ignore_ascii_case(acct));
        return match mine {
            Some(p) if p.name == acct && p.created_at.to_string() == made => if deleted || p.kind == Kind::ApiKey { Here::Apply(secrets::key_target(acct)) } else { Here::Wait },
            Some(_) if deleted => Here::Skip,
            Some(_) => Here::Other,
            // a deleted key of an account that is not here: whatever this computer kept of it goes too
            None if deleted => Here::Apply(secrets::key_target(acct)),
            None => Here::Wait,
        };
    }
    if let Some(rest) = name.strip_prefix("mcp:") {
        let mut it = rest.splitn(3, ':');
        let (Some(server), Some(kind), Some(key)) = (it.next(), it.next(), it.next()) else { return Here::Skip };
        if !matches!(kind, "env" | "header") { return Here::Skip; }
        // only into a server shared here too: one of this computer's own by that name keeps its own values
        let ours = reg.item_shared("mcp", server) && reg.mcp.iter().any(|m| m.name == server && (if kind == "env" { &m.env } else { &m.headers }).contains_key(key));
        return if ours { Here::Apply(secrets::mcp_target(server, kind, key)) } else if deleted { Here::Skip } else { Here::Wait };
    }
    if let Some(id) = name.strip_prefix("provider:") {
        let other_case = reg.providers.iter().any(|p| p.id != id && p.id.eq_ignore_ascii_case(id));
        return if reg.providers.iter().any(|p| p.id == id) || (deleted && !other_case) { Here::Apply(secrets::provider_target(id)) } else if deleted { Here::Skip } else { Here::Wait };
    }
    // a kind a newer version applies
    Here::Skip
}

/// Items newer than what this computer applied, into its credential store: `(applied, waiting, the MCP items among the
/// applied)`. A store that refuses one keeps it waiting with the reason (never the value), tried again next round.
fn apply(ctx: &Ctx, s: &Snapshot) -> Result<(usize, usize, Vec<String>)> {
    let reg = ctx.registry()?;
    let (mut done, mut waiting, mut mcp) = (0, 0, vec![]);
    for (name, it) in &s.items {
        if is_applied(ctx, name, it) { continue; }
        let target = match here(&reg, name, it.val.is_none()) {
            Here::Apply(t) => t,
            Here::Wait | Here::Other => { waiting += 1; continue; }
            Here::Skip => { mark_applied(ctx, name, it)?; continue; }
        };
        let r = match &it.val { Some(v) => secrets::set_key(&target, v), None => secrets::delete(&target) };
        match r {
            Ok(()) => {
                mark_applied(ctx, name, it)?;
                ctx.db.with(|c| { c.execute("delete from kv where k = ?", [error_kv(name)])?; Ok(()) })?;
                done += 1;
                if name.starts_with("mcp:") { mcp.push(name.clone()); }
            }
            Err(e) => { waiting += 1; ctx.db.kv_set(&error_kv(name), &format!("{e:#}"))?; }
        }
    }
    Ok((done, waiting, mcp))
}

// ---------- the transports ----------

/// This computer's sealed snapshot as it is published, when key sync is on.
pub fn sealed(ctx: &Ctx) -> Option<Vec<u8>> { if ctx.settings.sync_keys { std::fs::read(path(ctx)).ok() } else { None } }

/// Another computer's snapshot, as a transport brought it, merged into this one's: how many items changed. One
/// sealed with another vault key is noted for the status and changes nothing.
pub fn take(ctx: &Ctx, origin: &str, bytes: &[u8]) -> Result<usize> {
    if !ctx.settings.sync_keys || origin == ctx.settings.device_id || crate::journal::forgotten(ctx, origin)? { return Ok(0); }
    let key = key(ctx)?;
    let theirs = match open(&key, origin, bytes)? {
        Opened::Snapshot(s) => s,
        Opened::OtherKey(k) => { ctx.db.kv_set(&format!("vault:other:{origin}"), &k)?; return Ok(0); }
    };
    ctx.db.with(|c| { c.execute("delete from kv where k = ?", [format!("vault:other:{origin}")])?; Ok(()) })?;
    let mut n = 0;
    change(ctx, &key, |s| { n = merge(s, theirs); Ok(n > 0) })?;
    Ok(n)
}

/// The shared folder: this computer's snapshot out, the others' in. Nothing here fails the round.
pub fn folder(ctx: &Ctx, root: &std::path::Path) {
    let Some(mine) = sealed(ctx) else { return };
    let dir = crate::sync::folder::mine(ctx, root);
    if std::fs::read(dir.join(FILE)).ok().as_deref() != Some(&mine[..]) {
        if let Err(e) = crate::util::write_atomic(&dir.join(FILE), &mine) { crate::log::warn(&format!("key sync: the folder: {e:#}")); }
    }
    for (id, dir) in crate::sync::folder::others(ctx, root) {
        let Ok(f) = std::fs::File::open(dir.join(FILE)) else { continue };
        if let Err(e) = crate::util::read_capped(f, None, MAX_BYTES, FILE).and_then(|b| take(ctx, &id, &b)) { crate::log::warn(&format!("key sync: {id} in the folder: {e:#}")); }
    }
}

/// The end of a sync round: what the transports brought, into the credential store.
pub fn round(ctx: &Ctx) {
    if !ctx.settings.sync_keys { return; }
    // an edit of the list saves it and notes its values in two steps: never read between them
    let _reg = ctx.lock_registry();
    note_mcp(ctx);
    let r = key(ctx).and_then(|key| { let _lock = crate::util::NamedLock::take("vault"); apply(ctx, &load(ctx, &key)?) });
    let last = match r {
        Ok((done, waiting, mcp)) => {
            // the tools keep these values in files of their own
            if !mcp.is_empty() {
                if let Err(e) = ctx.registry().and_then(|reg| crate::items::sync_cleared(ctx, &reg, |server, kind, k| mcp.contains(&mcp_item(server, kind, k)))) { crate::log::warn(&format!("key sync: the MCP values into the tools: {e:#}")); }
            }
            if done > 0 { crate::log::info(&format!("key sync: {done} keys applied here")); }
            json!({"at": now_ms(), "applied": done, "waiting": waiting, "error": null})
        }
        Err(e) => { crate::log::warn(&format!("key sync: {e:#}")); json!({"at": now_ms(), "error": format!("{e:#}")}) }
    };
    let _ = ctx.db.kv_set("vault:last", &last.to_string());
}

/// Another document sealed with the vault key, for `purpose` (bound in, with the computer that sealed it, so a
/// vault cannot be handed out as an offer nor one computer's as another's): `kid ++ nonce ++ ciphertext`.
pub fn seal_for(ctx: &Ctx, purpose: &str, plain: &[u8]) -> Result<Vec<u8>> {
    let key = key(ctx)?;
    let k = kid(&key);
    Ok([k.as_bytes(), &hub::seal(&key, plain, &aad_for(purpose, &ctx.settings.device_id, &k))?].concat())
}

/// A document `origin` sealed with `seal_for`: None when it was sealed with another vault key.
pub fn open_for(ctx: &Ctx, purpose: &str, origin: &str, bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let key = key(ctx)?;
    if bytes.len() < KID + 12 + 16 { bail!("too short to be sealed"); }
    let (k, rest) = bytes.split_at(KID);
    let k = String::from_utf8_lossy(k).into_owned();
    if k != kid(&key) { return Ok(None); }
    let (nonce, ct) = rest.split_at(12);
    ChaCha20Poly1305::new_from_slice(&key)?.decrypt(&Nonce::from(<[u8; 12]>::try_from(nonce)?), Payload { msg: ct, aad: &aad_for(purpose, origin, &k) })
        .map(Some).map_err(|_| anyhow!("the {purpose} of {origin} does not open: sealed as another computer's, or changed on the way"))
}

fn aad_for(purpose: &str, origin: &str, kid: &str) -> Vec<u8> { format!("hrm-{purpose}
1
{origin}
{kid}").into_bytes() }

// ---------- turning it on and off ----------

/// A vault key for this computer: the snapshot kept here is sealed again with it (or starts empty), and the notes
/// about other computers' keys go, as they were about the old one.
pub(super) fn set_seed(ctx: &Ctx, seed: &str) -> Result<()> {
    let new = hub::seed_key(seed)?;
    let _lock = crate::util::NamedLock::take("vault");
    let old = key(ctx).ok().and_then(|k| load(ctx, &k).ok()).unwrap_or_else(empty);
    secrets::write(&key_target(&ctx.settings.device_id), "hrm", seed.as_bytes()).context("the vault key could not be saved")?;
    save(ctx, &new, &old)?;
    ctx.db.with(|c| { c.execute("delete from kv where k like 'vault:other:%'", [])?; Ok(()) })
}

/// Turn key sync on here. `key`: the recovery key shown on another computer; without one this computer keeps its
/// vault key, or makes one, which is returned once in its recovery form. Then the keys held here join the vault.
pub fn turn_on(ctx: &Ctx, key: Option<&str>) -> Result<(Ctx, Option<String>)> {
    let shown = match key.map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) => { set_seed(ctx, &hub::parse_seed(k)?)?; None }
        None if kept_seed(ctx)?.is_some() => None,
        None => { let s = hub::new_seed()?; set_seed(ctx, &s)?; Some(hub::ring_display(&s)) }
    };
    let fresh = crate::journal::configure(&ctx.data, &ctx.home, &json!({"sync_keys": true}))?;
    let added = seed_here(&fresh, &self::key(&fresh)?)?;
    note_mcp(&fresh);
    crate::log::info(&format!("key sync: on; {added} keys of this computer joined the vault"));
    Ok((fresh, shown))
}

/// Turn key sync off here: nothing is published, fetched or applied from now on. The keys already here stay, and
/// so do the vault key and the snapshot, sealed, for turning it on again.
pub fn turn_off(ctx: &Ctx) -> Result<Ctx> { crate::journal::configure(&ctx.data, &ctx.home, &json!({"sync_keys": false})) }

/// The vault key in its recovery form, for another computer.
pub fn show(ctx: &Ctx) -> Result<String> {
    Ok(hub::ring_display(&seed(ctx).context("no vault key on this computer: turn key sync on first")?))
}

/// A new vault key, for when a computer that had the old one is lost: the snapshot here is sealed with the new one,
/// and every other computer that keeps key sync needs it typed in. Returns its recovery form.
pub fn rotate(ctx: &Ctx) -> Result<String> {
    if !has_key(ctx) { bail!("no vault key on this computer: turn key sync on first"); }
    let s = hub::new_seed()?;
    set_seed(ctx, &s)?;
    crate::log::info("key sync: a new vault key was made on this computer");
    Ok(hub::ring_display(&s))
}

// ---------- status ----------

/// `{on, key, kid, items: [{kind, name, deleted, at, by, applied, other_account, error}], waiting, other_keys: [id], last}`.
/// `other_account`: an account by that name is here but was made apart from this key's (link the two). Every
/// item, deleted ones too, is a key a computer that had the vault may hold: the list to revoke at the providers
/// when one is lost. Never a value.
pub fn status(ctx: &Ctx) -> Value {
    let kv = |k: &str| ctx.db.kv_get(k).ok().flatten();
    let key = key(ctx).ok();
    let snap = key.as_ref().and_then(|k| load(ctx, k).ok());
    let reg = ctx.registry().ok();
    let mut waiting = 0;
    let items: Vec<Value> = snap.iter().flat_map(|s| s.items.iter()).map(|(name, it)| {
        let (kind, shown) = match name.split_once(':') {
            Some(("key", rest)) => ("account", rest.rsplit_once('#').map(|(a, _)| a).unwrap_or(rest)),
        // the server and the value's name, never the value
        Some(("mcp", rest)) => ("mcp", rest),
            Some((k, rest)) => (k, rest),
            None => ("", name.as_str()),
        };
        let done = is_applied(ctx, name, it);
        let h = reg.as_ref().map(|r| here(r, name, it.val.is_none()));
        if !done && !matches!(h, Some(Here::Skip) | None) { waiting += 1; }
        json!({"kind": kind, "name": shown, "deleted": it.val.is_none(), "at": it.at, "by": it.by, "applied": done, "other_account": !done && matches!(h, Some(Here::Other)),
            "error": kv(&error_kv(name))})
    }).collect();
    let other_keys: Vec<String> = ctx.db.with(|c| {
        let v = c.prepare("select substr(k, 13) from kv where k like 'vault:other:%'")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }).unwrap_or_default();
    json!({"on": ctx.settings.sync_keys, "key": key.is_some(), "kid": key.as_ref().map(kid), "items": items, "waiting": waiting, "other_keys": other_keys,
        "last": kv("vault:last").and_then(|v| serde_json::from_str::<Value>(&v).ok())})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(n: u64, by: &str, val: Option<&str>) -> Item { Item { n, by: by.into(), at: 0, val: val.map(String::from) } }
    fn snap(items: &[(&str, Item)]) -> Snapshot { Snapshot { v: FORMAT, items: items.iter().map(|(k, i)| (k.to_string(), i.clone())).collect() } }

    #[test]
    fn merging_ends_the_same_in_any_order_and_an_older_snapshot_never_undoes_a_deletion() {
        let a = snap(&[("key:w#1", it(2, "A", Some("sk-a"))), ("provider:p", it(1, "A", Some("pa")))]);
        let b = snap(&[("key:w#1", it(2, "B", Some("sk-b"))), ("provider:p", it(2, "B", None))]);
        let (mut ab, mut ba) = (empty(), empty());
        merge(&mut ab, snap(&[("key:w#1", a.items["key:w#1"].clone()), ("provider:p", a.items["provider:p"].clone())]));
        merge(&mut ab, b);
        merge(&mut ba, snap(&[("key:w#1", it(2, "B", Some("sk-b"))), ("provider:p", it(2, "B", None))]));
        merge(&mut ba, a);
        assert_eq!(ab.items, ba.items, "the same whatever came first");
        assert_eq!(ab.items["key:w#1"].val.as_deref(), Some("sk-b"), "equal counters: the higher computer id");
        assert_eq!(ab.items["provider:p"].val, None, "the deletion is newer");
        // replayed: A's first snapshot again changes nothing
        assert_eq!(merge(&mut ab, snap(&[("provider:p", it(1, "A", Some("pa")))])), 0);
        assert_eq!(ab.items["provider:p"].val, None);
        // a key set again after its deletion counts past it
        assert_eq!(merge(&mut ab, snap(&[("provider:p", it(3, "A", Some("pa2")))])), 1);
        // kinds this version does not apply are kept to pass on
        assert_eq!(merge(&mut ab, snap(&[("login:x", it(1, "C", Some("t")))])), 1);
    }

    #[test]
    fn a_snapshot_opens_only_as_its_own_computers_and_only_with_its_key() {
        let k1 = hub::seed_key(&hub::new_seed().unwrap()).unwrap();
        let k2 = hub::seed_key(&hub::new_seed().unwrap()).unwrap();
        let s = snap(&[("key:w#1", it(1, "A", Some("sk-secret")))]);
        let b = seal(&k1, "A", &s).unwrap();
        assert!(!String::from_utf8_lossy(&b).contains("sk-secret"), "sealed");
        assert!(matches!(open(&k1, "A", &b).unwrap(), Opened::Snapshot(o) if o.items == s.items));
        assert!(open(&k1, "B", &b).is_err(), "handed out as B's, it does not open");
        assert!(matches!(open(&k2, "A", &b).unwrap(), Opened::OtherKey(k) if k == kid(&k1)), "another key is told apart, not an error");
        let mut bent = b.clone();
        *bent.last_mut().unwrap() ^= 1;
        assert!(open(&k1, "A", &bent).is_err(), "changed on the way");
        assert!(open(&k1, "A", &b[..20]).is_err());
    }

    #[test]
    fn an_item_applies_only_to_its_own_account_and_a_deletion_of_one_not_here_still_clears() {
        let mut reg = Registry::default();
        let p = |name: &str, kind: Kind, at: i64| Profile { name: name.into(), label: None, harness: "claude".into(), kind, email: None, main: false, base_url: None, model: None,
            route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: at };
        reg.profiles = vec![p("work", Kind::ApiKey, 5), p("sub", Kind::Subscription, 7)];
        assert!(matches!(here(&reg, "key:work#5", false), Here::Apply(t) if t == secrets::key_target("work")));
        assert!(matches!(here(&reg, "key:work#9", false), Here::Other), "another account named work: shown, not dropped");
        assert!(matches!(here(&reg, "key:work#9", true), Here::Skip), "nor is its key deleted");
        assert!(matches!(here(&reg, "key:new#3", false), Here::Wait), "not on the account list yet");
        assert!(matches!(here(&reg, "key:gone#3", true), Here::Apply(_)));
        assert!(matches!(here(&reg, "key:sub#7", false), Here::Wait), "not an API-key account here");
        assert!(matches!(here(&reg, "provider:or", false), Here::Wait));
        assert!(matches!(here(&reg, "provider:or", true), Here::Apply(_)));
        // names that differ only in case are one credential on Windows: a deletion never reaches this computer's own
        assert!(matches!(here(&reg, "key:Work#3", true), Here::Skip));
        assert!(matches!(here(&reg, "key:Work#5", false), Here::Other));
        reg.providers = vec![crate::registry::Provider { id: "OR".into(), name: "OR".into(), base_url: "https://or.example".into(), format: "openai".into(), models: vec![], no_key: false }];
        assert!(matches!(here(&reg, "provider:or", true), Here::Skip));
        assert!(matches!(here(&reg, "provider:OR", true), Here::Apply(_)));
        assert!(matches!(here(&reg, "login:x", false), Here::Skip));
        // an MCP value goes only into a server shared here, never into one of this computer's own by that name
        let mut gh = crate::registry::McpServer { name: "gh".into(), transport: "stdio".into(), command: Some("x".into()), ..Default::default() };
        gh.env.insert("TOKEN".into(), String::new());
        reg.mcp = vec![gh];
        assert!(matches!(here(&reg, "mcp:gh:env:TOKEN", false), Here::Wait), "not shared here");
        reg.library_shared.insert("mcp:gh".into());
        assert!(matches!(here(&reg, "mcp:gh:env:TOKEN", false), Here::Apply(t) if t == secrets::mcp_target("gh", "env", "TOKEN")));
        assert!(matches!(here(&reg, "mcp:gh:env:OTHER", false), Here::Wait), "a key the server does not have");
        assert!(matches!(here(&reg, "mcp:gh:file:TOKEN", false), Here::Skip));
    }

    /// A computer of its own, in a temporary folder, with key sync on and its own credential namespace.
    fn computer(t: &std::path::Path, name: &str) -> Ctx {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let ctx = Ctx::open_at(&t.join(name), &t.join("home")).unwrap();
        turn_on(&ctx, None).unwrap().0
    }

    fn account(ctx: &Ctx, name: &str, at: i64) -> Profile {
        let mut reg = ctx.registry().unwrap();
        reg.add_profile(Profile { name: name.into(), label: None, harness: "claude".into(), kind: Kind::ApiKey, email: None, main: false, base_url: None, model: None,
            route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: at }).unwrap();
        ctx.save_registry(&reg).unwrap();
        reg.get(name).unwrap().clone()
    }

    fn cleanup(ctx: &Ctx, names: &[&str]) {
        for n in names { let _ = secrets::delete(&secrets::key_target(n)); }
        let _ = secrets::delete(&key_target(&ctx.settings.device_id));
    }

    #[test]
    fn a_vault_key_that_does_not_read_just_now_is_not_replaced() {
        let t = tempfile::tempdir().unwrap();
        let ctx = computer(t.path(), "locked");
        let (target, was) = (key_target(&ctx.settings.device_id), key(&ctx).unwrap());
        let (user, kept) = secrets::read(&target).unwrap();
        secrets::delete(&target).unwrap(); // a locked keychain reads the same
        assert!(turn_on(&ctx, None).err().unwrap().to_string().contains("cannot be read just now"));
        assert!(seed_to_give(&ctx).is_err() && !has_key(&ctx), "no new key");
        secrets::write(&target, &user, &kept).unwrap();
        assert!(turn_on(&ctx, None).unwrap().1.is_none(), "with the key back, it is the one used");
        assert_eq!(key(&ctx).unwrap(), was);
        cleanup(&ctx, &[]);
    }

    #[test]
    fn a_key_for_an_account_made_apart_under_the_same_name_is_shown_as_not_here_and_never_marked_applied() {
        let t = tempfile::tempdir().unwrap();
        let ctx = computer(t.path(), "notebook");
        let name = format!("work{}", std::process::id());
        // made by hand here: another created_at than the desktop's
        account(&ctx, &name, 5);
        let k = key(&ctx).unwrap();
        let theirs = snap(&[(&format!("key:{name}#9"), it(1, "desktop", Some("sk-desktop")))]);
        assert_eq!(take(&ctx, "desktop", &seal(&k, "desktop", &theirs).unwrap()).unwrap(), 1);
        round(&ctx);
        assert_eq!(secrets::get_key(&secrets::key_target(&name)), None, "never written over the account made here");
        let st = status(&ctx);
        let item = &st["items"][0];
        assert_eq!(item["applied"], false, "not 'Here': the key is not in this computer's store {st}");
        assert_eq!(item["other_account"], true, "{st}");
        cleanup(&ctx, &[&name]);
    }

    #[test]
    fn a_tie_another_computer_won_is_written_here_too() {
        let t = tempfile::tempdir().unwrap();
        let ctx = computer(t.path(), "a");
        let name = format!("team{}", std::process::id());
        let p = account(&ctx, &name, 7);
        secrets::set_key(&secrets::key_target(&name), "sk-here").unwrap();
        note_account(&ctx, &p, Some("sk-here"));
        // another computer changed the same key to the same counter before the two met; its id is higher, so it wins
        let k = key(&ctx).unwrap();
        let theirs = snap(&[(&account_item(&p), it(1, "zzzz-other", Some("sk-there")))]);
        assert_eq!(take(&ctx, "zzzz-other", &seal(&k, "zzzz-other", &theirs).unwrap()).unwrap(), 1, "it wins the merge");
        round(&ctx);
        assert_eq!(secrets::get_key(&secrets::key_target(&name)).as_deref(), Some("sk-there"), "the store holds what the vault says");
        assert_eq!(status(&ctx)["items"][0]["applied"], true);
        cleanup(&ctx, &[&name]);
    }

    #[test]
    fn a_computer_that_turns_key_sync_on_later_takes_the_keys_of_the_others_and_brings_only_those_they_lack() {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        // whichever of the two ids is the higher one
        for (late, by) in [("m-late", "a-first"), ("m-late", "z-first")] {
            for n in [0, 1] {
                let t = tempfile::tempdir().unwrap();
                let mut ctx = Ctx::open_at(&t.path().join("late"), &t.path().join("home")).unwrap();
                ctx.settings.device_id = late.into();
                ctx.save_settings().unwrap();
                let ctx = Ctx::open_at(&t.path().join("late"), &t.path().join("home")).unwrap();
                let (both, only) = (format!("both{}", crate::util::uuid4()), format!("only{}", crate::util::uuid4()));
                let (p, q) = (account(&ctx, &both, 7), account(&ctx, &only, 8));
                secrets::set_key(&secrets::key_target(&both), "sk-old").unwrap();
                secrets::set_key(&secrets::key_target(&only), "sk-only").unwrap();
                let mut reg = ctx.registry().unwrap();
                let mut m = McpServer { name: format!("gh-{}", crate::util::uuid4()), transport: "stdio".into(), command: Some("npx".into()), ..Default::default() };
                m.env.insert("TOKEN".into(), "tok-old".into());
                reg.mcp.push(m.clone());
                reg.library_shared.insert(format!("mcp:{}", m.name));
                ctx.save_registry(&reg).unwrap();
                let ctx = turn_on(&ctx, None).unwrap().0;
                let (k, tok) = (key(&ctx).unwrap(), mcp_item(&m.name, "env", "TOKEN"));
                // on the other computer since before this one: set there (1), or there when it turned key sync on (0)
                let theirs = snap(&[(&account_item(&p), it(n, by, Some("sk-new"))), (&tok, it(n, by, Some("tok-new")))]);
                take(&ctx, by, &seal(&k, by, &theirs).unwrap()).unwrap();
                round(&ctx);
                round(&ctx);
                assert_eq!((in_vault(&ctx, &account_item(&p)).val.as_deref(), secrets::get_key(&secrets::key_target(&both)).as_deref()), (Some("sk-new"), Some("sk-new")), "{by} {n}");
                assert_eq!((in_vault(&ctx, &tok).val.as_deref(), secrets::get_key(&secrets::mcp_target(&m.name, "env", "TOKEN")).as_deref()), (Some("tok-new"), Some("tok-new")), "{by} {n}");
                // the other computer: its own stays, and the key it never had comes in
                let mut other = theirs;
                assert_eq!(merge(&mut other, load(&ctx, &k).unwrap()), 1, "{by} {n}");
                assert_eq!((other.items[&account_item(&p)].val.as_deref(), other.items[&account_item(&q)].val.as_deref()), (Some("sk-new"), Some("sk-only")));
                let _ = secrets::delete(&secrets::mcp_target(&m.name, "env", "TOKEN"));
                cleanup(&ctx, &[&both, &only]);
            }
        }
    }

    /// A computer with one MCP server, shared, whose `TOKEN` is "old" in the store, the vault and Claude Code's file.
    fn with_server(t: &std::path::Path) -> (Ctx, McpServer, String) {
        let ctx = computer(t, "a");
        let mut reg = ctx.registry().unwrap();
        if !reg.profiles.iter().any(|p| p.harness == "claude" && p.main) {
            reg.add_profile(Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: Kind::Subscription, email: None, main: true, base_url: None, model: None,
                route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 1 }).unwrap();
        }
        let mut m = McpServer { name: format!("gh-{}", crate::util::uuid4()), transport: "stdio".into(), command: Some("npx".into()), ..Default::default() };
        m.env.insert("TOKEN".into(), "tok-old".into());
        reg.mcp.push(m.clone());
        crate::items::set_target(&mut reg, "mcp", &m.name, "claude", None, true).unwrap();
        reg.library_shared.insert(format!("mcp:{}", m.name));
        ctx.save_registry(&reg).unwrap();
        crate::items::sync(&ctx, &reg).unwrap();
        round(&ctx);
        assert!(tool_file(&ctx).contains("tok-old"));
        let item = mcp_item(&m.name, "env", "TOKEN");
        assert_eq!(in_vault(&ctx, &item).val.as_deref(), Some("tok-old"));
        (ctx, m, item)
    }

    fn tool_file(ctx: &Ctx) -> String { std::fs::read_to_string(ctx.home.join(".claude.json")).unwrap() }
    fn in_vault(ctx: &Ctx, item: &str) -> Item { load(ctx, &key(ctx).unwrap()).unwrap().items[item].clone() }

    #[test]
    fn an_mcp_value_changed_or_removed_on_another_computer_is_changed_or_removed_here_and_in_the_tools() {
        let t = tempfile::tempdir().unwrap();
        let (ctx, m, item) = with_server(t.path());
        let (k, target) = (key(&ctx).unwrap(), secrets::mcp_target(&m.name, "env", "TOKEN"));
        let comes = |i: Item| { take(&ctx, "other", &seal(&k, "other", &snap(&[(&item, i)])).unwrap()).unwrap(); round(&ctx); round(&ctx); };
        // the older value here is not noted over the newer one that came
        comes(it(2, "other", Some("tok-new")));
        assert_eq!((secrets::get_key(&target).as_deref(), in_vault(&ctx, &item)), (Some("tok-new"), it(2, "other", Some("tok-new"))));
        assert!(tool_file(&ctx).contains("tok-new") && !tool_file(&ctx).contains("tok-old"));
        comes(it(3, "other", None));
        assert_eq!((secrets::get_key(&target), in_vault(&ctx, &item)), (None, it(3, "other", None)));
        assert!(tool_file(&ctx).contains(&m.name) && !tool_file(&ctx).contains("tok-"), "{}", tool_file(&ctx));
        // the removal of a value whose server is not here waits for nothing
        let gone = mcp_item("not-here", "env", "TOKEN");
        take(&ctx, "other", &seal(&k, "other", &snap(&[(&gone, it(1, "other", None))])).unwrap()).unwrap();
        round(&ctx);
        assert_eq!(status(&ctx)["waiting"], 0);
        cleanup(&ctx, &[]);
    }

    #[test]
    fn an_mcp_value_emptied_here_goes_to_the_other_computers_as_a_removal_and_leaves_the_tools() {
        let t = tempfile::tempdir().unwrap();
        let (ctx, mut m, item) = with_server(t.path());
        m.env.insert("TOKEN".into(), String::new());
        crate::service::mcp_save(&ctx, m.clone(), true, None).unwrap();
        round(&ctx);
        assert_eq!((in_vault(&ctx, &item).n, in_vault(&ctx, &item).val), (1, None));
        assert!(tool_file(&ctx).contains(&m.name) && !tool_file(&ctx).contains("tok-old"), "{}", tool_file(&ctx));
        // set again, then taken off the definition
        m.env.insert("TOKEN".into(), "tok-again".into());
        crate::service::mcp_save(&ctx, m.clone(), true, None).unwrap();
        assert_eq!(in_vault(&ctx, &item).val.as_deref(), Some("tok-again"));
        assert!(tool_file(&ctx).contains("tok-again"));
        m.env.clear();
        crate::service::mcp_save(&ctx, m, true, None).unwrap();
        assert_eq!((in_vault(&ctx, &item).n, in_vault(&ctx, &item).val), (3, None));
        cleanup(&ctx, &[]);
    }
}
