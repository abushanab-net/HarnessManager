//! Across computers: this computer's changes go to an append-only outbox, are published as immutable, signed
//! chunk files in the local journal store (mirrored to the sync folder, served to paired computers), and every
//! other computer's journal is merged into this database. Usage rows keep their request id, so a merge never
//! double counts; a chunk that cannot be read yet (a OneDrive placeholder, a half-copied file) is tried again
//! next round. Nothing here is fatal to the app.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::db::{quota_point_in, upsert_session, upsert_usage};
use crate::model::{SessionMeta, UsageRow};
use crate::sync::peer::{identity, store};
use crate::sync::{folder, peer};
use crate::util::{now_ms, safe_name, sha256_hex};
use crate::Ctx;

/// Chunks stay under this many bytes, so a cloud drive moves each in one go.
const CHUNK_BYTES: usize = 1_000_000;
/// This computer's newest chunks stay as they were cut, one whenever a tick finds news; the older ones are joined.
const SMALL_KEPT: usize = 100;
/// No more than this is read of a chunk another computer sends: four times the size they are cut at, as one long
/// entry may run over it.
pub const MAX_CHUNK_READ: u64 = 4 * 1024 * 1024;
/// And of a JSON answer (a chunk list, presence, the hub's devices).
pub const MAX_JSON_BYTES: u64 = 32 * 1024 * 1024;
/// A peer whose `hello` answered within this long is connected.
pub const CONNECTED_MS: i64 = 30_000;

/// One change, as a line of the journal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub seq: i64,
    pub ts: i64,
    pub op: String,
    pub key: String,
    pub data: Value,
}

/// Another computer, as this one last saw it.
#[derive(Debug, Clone, Serialize)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub os: String,
    pub app_version: String,
    pub incarnation: String,
    pub last_seen: Option<i64>,
    pub last_seq: i64,
    pub applied_seq: i64,
    pub transport: String,
    pub presence: Value,
    /// When that presence was written, by this computer's clock; `presence.at` is by the other computer's.
    pub presence_seen: Option<i64>,
    pub address: String,
    pub port: u16,
    pub cert_pem: String,
    pub pubkey: String,
    pub paired_at: Option<i64>,
    pub last_pull: Option<i64>,
    pub path: String,
    /// When the last `hello` answered.
    pub connected: Option<i64>,
    pub relayed_by: String,
    /// Why the last attempt to reach it failed; empty once one succeeds.
    pub last_error: String,
    /// The `host:port` it last answered at.
    pub last_good: String,
    /// Entries of its journal that were passed because the list read did not hold them, `{incarnation, from, to}`,
    /// or null: one range, so after several holes it may name more than is missing.
    pub gap: Value,
}

/// Append one change to the outbox, inside the writer's own transaction.
pub fn record(c: &Connection, op: &str, key: &str, data: &Value) -> rusqlite::Result<()> { record_at(c, now_ms(), op, key, data) }

/// `record` for a change whose time the merge compares (a tag list): the entry carries the time kept here.
pub fn record_at(c: &Connection, ts: i64, op: &str, key: &str, data: &Value) -> rusqlite::Result<()> {
    c.execute("insert into outbox(ts, op, key, data) values(?,?,?,?)", params![ts, op, key, data.to_string()])?;
    Ok(())
}

/// A session's record, unless the last thing the journal said of that session is this very record: the index can be
/// made again, and every session of it is new to it then, but not to the other computers. A removal said since
/// counts: they dropped the session, so it is said again.
pub(crate) fn record_session(c: &Connection, key: &str, m: &SessionMeta) -> Result<()> {
    let data = serde_json::to_value(m)?;
    let last: Option<(String, String)> = c.query_row("select op, data from outbox where (op = 'session' and key = ?1) or (op = 'tombstone' and key = 'session/' || ?1) order by seq desc limit 1", [key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if last.is_some_and(|(op, was)| op == "session" && serde_json::from_str::<Value>(&was).is_ok_and(|was| was == data)) { return Ok(()); }
    Ok(record(c, "session", key, &data)?)
}

/// Everything this computer has that its outbox does not, in one transaction: once when sync is turned on,
/// and again should the outbox be found empty beside a full usage table. Returns how many entries were added.
pub fn backfill(ctx: &Ctx) -> Result<usize> { record_missing(ctx, true) }

/// The backfill's work. The limit readings only when asked: `quota_point` journals each with its row, so later
/// the only rows without an entry are other computers' merged ones, which are not this computer's to publish.
/// Usage rows are only ever added, so the catch-up (not the backfill) looks at those added since the last look:
/// `journal:usage_mark` is the row it reached. A row below the mark becomes this computer's in two places only:
/// the stamp at the start, which removes the mark with it, and a restore that adopts a computer, which asks for
/// the backfill.
fn record_missing(ctx: &Ctx, quota: bool) -> Result<usize> {
    let n = ctx.db.with(|c| {
        let tx = c.transaction()?;
        let now = now_ms();
        let dev = &ctx.db.device;
        let top: i64 = tx.query_row("select coalesce(max(rowid), 0) from usage", [], |r| r.get(0))?;
        let mark: i64 = if quota { 0 } else { tx.query_row("select v from kv where k = 'journal:usage_mark'", [], |r| r.get::<_, String>(0)).optional()?.and_then(|v| v.parse().ok()).filter(|m| *m <= top).unwrap_or(0) };
        let mut n = tx.execute("insert into outbox(ts, op, key, data) select ?1, 'usage', request_id,
            json_object('request_id', request_id, 'profile', profile, 'harness', harness, 'ts', ts, 'model', model, 'project', project,
                'session_id', session_id, 'input', input, 'output', output, 'cache_read', cache_read, 'cache_write', cache_write,
                'ttft_ms', ttft_ms, 'gen_ms', gen_ms, 'cost_usd', cost_usd, 'price_rev', price_rev)
            from usage u where u.rowid > ?3 and device = ?2 and not exists (select 1 from outbox o where o.op = 'usage' and o.key = u.request_id)", params![now, dev, mark])?;
        tx.execute("insert or replace into kv values('journal:usage_mark', ?)", [top.to_string()])?;
        // sessions as the journal knows them (resolved, keyed harness/profile/id); the per-file cache rows have a '|' key
        n += tx.execute("insert into outbox(ts, op, key, data) select ?1, 'session', key, json from sessions s
            where device = ?2 and instr(key, '|') = 0 and not exists (select 1 from outbox o where o.op = 'session' and o.key = s.key)", params![now, dev])?;
        // `not in`, one lookup per reading: a correlated `not exists` parsed the JSON of every entry of that limit for each row
        if quota {
            n += tx.execute("insert into outbox(ts, op, key, data) select ?1, 'quota', profile || '/' || tier, json_object('used', used, 'resets_at', resets_at, 'at', ts, 'account', account)
                from (select distinct profile, tier, used, resets_at, ts, account from quota_hist where coalesce(device, ?2) = ?2)
                where (profile || '/' || tier, ts) not in (select key, coalesce(json_extract(data, '$.at'), 0) from outbox where op = 'quota')", params![now, dev])?;
        }
        // a tag list journaled late carries the time of its change, so it never passes for a newer one
        tx.execute("insert or ignore into tag_times select kind, key, ?1, ?2 from tags t
            group by kind, key having not exists (select 1 from outbox o where o.op = 'tag' and o.key = t.kind || '/' || t.key)", params![now, dev])?;
        n += tx.execute("insert into outbox(ts, op, key, data) select (select ts from tag_times x where x.kind = t.kind and x.key = t.key), 'tag', kind || '/' || key, json_object('tags', json_group_array(tag)) from tags t
            group by kind, key having not exists (select 1 from outbox o where o.op = 'tag' and o.key = t.kind || '/' || t.key)", [])?;
        // ties and unties made here by hand (a row from before the column says no computer: it is this one's)
        n += tx.execute("insert into outbox(ts, op, key, data) select at, 'link', child, json_object('parent', parent) from session_link l
            where source = 'you' and device in ('', ?1) and not exists (select 1 from outbox o where o.op = 'link' and o.key = l.child)", [dev])?;
        tx.execute("insert or replace into kv values('journal:backfilled', '1')", [])?;
        tx.commit()?;
        Ok(n)
    })?;
    if n > 0 { crate::log::info(&format!("journal: {n} entries written from what this computer already had")); }
    Ok(n)
}

/// Whether the outbox is empty beside usage of this computer. Its own rows: merged ones must not trigger a backfill
/// (which would journal merged tags as ours). Each looks for one row: a count read every entry, at every round.
const LOST_OUTBOX: &str = "select not exists(select 1 from outbox) and exists(select 1 from usage where device = ?)";

fn backfill_if_needed(ctx: &Ctx) -> Result<()> {
    let done = ctx.db.kv_get("journal:backfilled")?.as_deref() == Some("1");
    if !done || ctx.db.read(|c| Ok(c.query_row(LOST_OUTBOX, [&ctx.db.device], |r| r.get::<_, bool>(0))?))? { backfill(ctx)?; }
    Ok(())
}

/// The outbox's entries after `after` up to `upto`, in order.
fn outbox(ctx: &Ctx, after: i64, upto: i64) -> Result<Vec<Entry>> { outbox_page(ctx, after, upto, i64::MAX) }

/// The first `most` of them.
fn outbox_page(ctx: &Ctx, after: i64, upto: i64, most: i64) -> Result<Vec<Entry>> {
    ctx.db.with(|c| {
        let mut st = c.prepare("select seq, ts, op, key, data from outbox where seq > ? and seq <= ? order by seq limit ?")?;
        let v = st.query_map([after, upto, most], |r| Ok(Entry { seq: r.get(0)?, ts: r.get(1)?, op: r.get(2)?, key: r.get(3)?,
            data: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null) }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })
}

/// An entry as its line of a chunk file.
fn line(e: &Entry) -> String { format!("{}\n", serde_json::to_string(e).unwrap_or_default()) }

/// How many entries between two sequence numbers, both left out, were taken off by `trim`.
fn trimmed_between(ctx: &Ctx, after: i64, before: i64) -> Result<i64> { ctx.db.with(|c| Ok(c.query_row("select count(*) from outbox_trimmed where seq > ? and seq < ?", [after, before], |r| r.get(0))?)) }

/// The entries `from` to `to` as a chunk's bytes; None when one is missing that `trim` did not take off.
fn cut_again(ctx: &Ctx, from: i64, to: i64) -> Option<Vec<u8>> {
    let es = outbox(ctx, from - 1, to).ok()?;
    if es.len() as i64 + trimmed_between(ctx, from - 1, to + 1).ok()? != to - from + 1 { return None; }
    // all of them taken off: a blank line, which every reader skips, so the range still has its file and shows no gap
    Some(if es.is_empty() { "\n".into() } else { es.iter().map(line).collect::<String>() }.into_bytes())
}

/// The most entries `trim` takes off in one publish: a long history is worked off over some rounds, not under one lock.
const TRIM: i64 = 5_000;

/// Take off this computer's session records that a later record of the same session replaces, once both are published
/// (up to `published`): a session is recorded whole each time it moves, and only the last record counts. The later one
/// has to be a record too, not a removal: `record_missing` looks for one of every session here. What was taken off is
/// kept by its number, so a chunk cut again says that nothing is missing (`cut_outbox`, `cut_again`).
fn trim(ctx: &Ctx, published: i64) -> Result<usize> {
    ctx.db.with(|c| {
        let tx = c.transaction()?;
        let old: Vec<i64> = tx.prepare_cached("select o.seq from outbox o where o.op = 'session' and o.seq < ?1
            and exists (select 1 from outbox n where n.op = 'session' and n.key = o.key and n.seq > o.seq and n.seq <= ?1) limit ?2")?
            .query_map([published, TRIM], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for seq in &old {
            tx.prepare_cached("insert or ignore into outbox_trimmed values(?)")?.execute([seq])?;
            tx.prepare_cached("delete from outbox where seq = ?")?.execute([seq])?;
        }
        tx.commit()?;
        Ok(old.len())
    })
}

/// How many entries are read from the outbox at a time: the first publish of a long history has over a million.
const PAGE: i64 = 2_000;

/// The entries after `after` cut into chunks, each handed to `keep(from, to, bytes)` as soon as it is full: no more
/// than a page of entries and one chunk is held, and the database is free between two pages. Answers the last entry
/// kept and how many there were. When `keep` fails, what it took before stays published, and the next publish goes
/// on from there.
fn cut_outbox(ctx: &Ctx, after: i64, page: i64, keep: &mut dyn FnMut(i64, i64, &[u8]) -> Result<()>) -> Result<(i64, usize)> {
    let (mut last, mut n) = (after, 0);
    let mut open: Option<(i64, i64, Vec<u8>)> = None;
    loop {
        let entries = outbox_page(ctx, last, i64::MAX, page)?;
        if entries.is_empty() { break; }
        for e in &entries {
            let line = line(e);
            // what `trim` took off just before this entry is in its chunk's range: a reader sees no gap. Entries lost
            // in another way still show as one
            let from = if e.seq > last + 1 && trimmed_between(ctx, last, e.seq)? == e.seq - last - 1 { last + 1 } else { e.seq };
            match &mut open {
                Some((_, to, bytes)) if bytes.len() + line.len() <= CHUNK_BYTES => { *to = e.seq; bytes.extend_from_slice(line.as_bytes()); }
                _ => { if let Some((from, to, bytes)) = open.replace((from, e.seq, line.into_bytes())) { keep(from, to, &bytes)?; } }
            }
            last = e.seq;
            n += 1;
        }
    }
    if let Some((from, to, bytes)) = open { keep(from, to, &bytes)?; }
    Ok((last, n))
}

/// Unpublished entries as signed chunk files in the local store, then its manifest: readers only ever see whole
/// chunks. The store's manifest is the water line; a store lost with the data folder is simply made again.
pub fn publish(ctx: &Ctx) -> Result<()> {
    // the refresh round, the 10 s tick and the hub's events thread all publish: one at a time
    let one = crate::util::NamedLock::take(&format!("journal-{}", ctx.settings.device_id));
    let me = &ctx.settings.device_id;
    let inc = &ctx.settings.incarnation;
    // a list that could not be read is not an empty one: publishing from it would start the journal over
    let published = store::read_list(ctx, me).context("this computer's chunk list could not be read; nothing is published this time")?
        .filter(|m| m["incarnation"].as_str() == Some(inc)).and_then(|m| m["last_seq"].as_i64()).unwrap_or(0);
    if outbox_page(ctx, published, i64::MAX, 1)?.is_empty() {
        if store::manifest(ctx, me).is_none() { store::put_manifest_empty(ctx, me, inc)?; }
        ctx.db.kv_set("journal:published_seq", &published.to_string())?;
        return Ok(());
    }
    let id = identity::load(ctx)?;
    let mut chunks = 0;
    let (last, n) = cut_outbox(ctx, published, PAGE, &mut |from, to, bytes| {
        let (file, sha) = (format!("{inc}-{from}-{to}.jsonl"), sha256_hex(bytes));
        let sig = id.sign(identity::chunk_message(inc, from, to, &sha).as_bytes());
        chunks += 1;
        store::put_chunk(ctx, me, inc, &json!({"file": file, "from": from, "to": to, "sha256": sha, "sig": sig, "bytes": bytes.len()}), bytes)
    })?;
    // not beside another publisher: after its 10 s wait this one goes on without the lock, and then only adds its chunks
    if one.held() {
        let sign = |from: i64, to: i64, sha: &str| id.sign(identity::chunk_message(inc, from, to, sha).as_bytes());
        let cut = |from: i64, to: i64| cut_again(ctx, from, to);
        if let Err(e) = store::mend(ctx, &cut, &sign).and_then(|_| store::join_old(ctx, SMALL_KEPT, CHUNK_BYTES, &sign)) { crate::log::warn(&format!("journal: joining old chunks: {e:#}")); }
        if let Err(e) = trim(ctx, last) { crate::log::warn(&format!("journal: taking off replaced records: {e:#}")); }
    }
    ctx.db.kv_set("journal:published_seq", &last.to_string())?;
    crate::log::info(&format!("journal: published {n} entries in {chunks} chunks (to seq {last})"));
    Ok(())
}

/// The local store into this computer's folder in the sync folder: chunks the folder lacks, then the manifest.
fn mirror(f: &folder::Folder) -> Result<()> {
    let ctx = f.ctx;
    let me = &ctx.settings.device_id;
    let Some(man) = store::manifest(ctx, me) else { return Ok(()) };
    let dir = folder::mine(ctx, f.root);
    let there = f.get_json(&f.own("manifest.json"));
    if there.as_ref().map(|t| t["incarnation"] == man["incarnation"] && t["last_seq"] == man["last_seq"] && t["chunks"] == man["chunks"]).unwrap_or(false) { return Ok(()); }
    // a file there counts as this chunk unless the list there gives that name another content (a chunk cut again)
    // a list there that does not open: what is beside it was sealed with another key too
    let unread = there.is_none() && dir.join("manifest.json").is_file();
    let other = |ch: &Value| unread || there.iter().flat_map(|t| t["chunks"].as_array().into_iter().flatten()).any(|c| c["file"] == ch["file"] && c["sha256"] != ch["sha256"]);
    for ch in man["chunks"].as_array().into_iter().flatten() {
        let file = ch["file"].as_str().unwrap_or("");
        if dir.join("journal").join(file).is_file() && !other(ch) { continue; }
        f.put(&f.own(&format!("journal/{file}")), &store::chunk(ctx, me, file)?)?;
    }
    f.put(&f.own("manifest.json"), serde_json::to_string_pretty(&man)?.as_bytes())?;
    // what the folder's list named and this one no longer does: chunks joined since, or of an earlier incarnation
    let listed = |m: &Value, f: &Value| m["chunks"].as_array().into_iter().flatten().any(|c| c["file"] == *f);
    for f in there.iter().flat_map(|t| t["chunks"].as_array().into_iter().flatten()).map(|c| &c["file"]).filter(|f| !listed(&man, f)) {
        if let Some(f) = f.as_str().filter(|f| store::safe_file(f)) { let _ = std::fs::remove_file(dir.join("journal").join(f)); }
    }
    Ok(())
}

/// A path that names a server (`\\host\share`, `//host/share`): on Windows a mere look at it signs in there.
pub(crate) fn names_server(path: &str) -> bool { path.bytes().take(2).filter(|b| matches!(b, b'\\' | b'/')).count() == 2 }

/// Another computer's session as this one may keep it, the same for the sync merge and a restore: its path is that
/// computer's, never opened here, and one that names a server loses its leading slashes; an archived copy is only
/// ever one of this computer's. None: its key is not its plain names.
pub(crate) fn foreign_session(key: &str, mut m: SessionMeta) -> Option<SessionMeta> {
    if names_server(&m.source_path) { m.source_path = m.source_path.trim_start_matches(['\\', '/']).to_string(); }
    m.archived = false;
    (session_key_ok(key) && key == crate::db::session_key(&m)).then_some(m)
}

/// A session's journal key, `<tool>/<account>/<id>`, as another computer may send it: the three become path parts
/// and arguments here, so the tool is one this version knows and the other two are plain names.
pub(crate) fn session_key_ok(key: &str) -> bool {
    let mut p = key.splitn(3, '/');
    matches!((p.next(), p.next(), p.next()), (Some(h), Some(a), Some(i)) if crate::harness::by_id(h).is_some() && safe_name(a) && safe_name(i))
}

/// On a computer's card while an entry of a kind this version does not know holds its journal back.
const UPDATE_HERE: &str = "it sent a kind of entry this version does not know: update Harness Manager on this computer to take the rest of its journal";

/// Whether a change to an item's tags made at `ts` on `device` is later than the last one kept for it, and then it
/// is the one kept. Two computers that changed the same item apart both end with the later change; the
/// computer's id decides between equal times.
fn tag_newer(tx: &Connection, kind: &str, key: &str, ts: i64, device: &str) -> Result<bool> {
    Ok(tx.execute("insert into tag_times values(?1, ?2, ?3, ?4) on conflict(kind, key) do update set ts = ?3, device = ?4 where ?3 > ts or (?3 = ts and ?4 > device)", params![kind, key, ts, device])? > 0)
}

/// The latest time a change is taken to have (the year 2100), the same on every computer so that they agree. A change
/// made after another carries its time plus one, and past the largest number there would be none.
pub(crate) const LATEST: i64 = 4_102_444_800_000;

/// A time another computer wrote on a document of its own, to tell the newer of two. One more than a day ahead of this
/// computer's clock was written while that computer's was wrong: any other comes after it.
pub(crate) fn stamp(at: i64) -> (bool, i64) { (at <= now_ms() + 86_400_000, at) }

/// One entry of another computer's (`device`) journal into this database, on the computer `here`. `Ok(false)`:
/// its kind is one this version does not know (a newer version wrote it), and nothing was done.
pub(crate) fn apply(tx: &Connection, device: &str, here: &str, aliases: &[crate::registry::ProjectAlias], e: &Entry) -> Result<bool> {
    let at = e.ts.min(LATEST);
    match e.op.as_str() {
        "usage" => {
            let r: UsageRow = serde_json::from_value(e.data.clone()).context("usage entry")?;
            // a response this computer spent is its own row, however another one counts it (it may hold a copy of the
            // session); between two other computers the fuller copy counts
            if tx.prepare_cached("select 1 from usage where request_id = ? and device = ?")?.exists([r.request_id.as_str(), here])? { return Ok(true); }
            upsert_usage(tx, &r, device, e.data["cost_usd"].as_f64(), e.data["price_rev"].as_str())?;
        }
        "session" => {
            let m: SessionMeta = serde_json::from_value(e.data.clone()).context("session entry")?;
            let Some(m) = foreign_session(&e.key, m) else { bail!("session entry with names that cannot be used here") };
            // a session this computer holds as its own (one continued here) is never another computer's to take over
            if tx.query_row("select 1 from sessions where key=? and device=?", [e.key.as_str(), here], |_| Ok(())).optional()?.is_some() { bail!("session entry for a session of this computer"); }
            upsert_session(tx, &e.key, &m, device)?;
            // filed by this computer's merges; the JSON keeps the project it came with
            let to = crate::projects::merged(aliases, &m.project_key);
            if to != m.project_key { tx.execute("update sessions set project_key=? where key=? and device=?", [to.as_str(), e.key.as_str(), device])?; }
        }
        "quota" => {
            let (profile, tier) = e.key.split_once('/').context("quota key")?;
            quota_point_in(tx, profile, tier, e.data["used"].as_f64().unwrap_or(0.0), e.data["resets_at"].as_i64(), e.data["at"].as_i64().unwrap_or(e.ts), Some(device), e.data["account"].as_str())?;
        }
        "tag" => {
            let (kind, key) = e.key.split_once('/').context("tag key")?;
            if !matches!(kind, "session" | "project") { bail!("tag kind {kind}"); }
            if !tag_newer(tx, kind, key, at, device)? { return Ok(true); }
            tx.execute("delete from tags where kind=? and key=?", [kind, key])?;
            for t in e.data["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str()) {
                tx.execute("insert or ignore into tags values(?,?,?)", [kind, key, t])?;
            }
        }
        // never a usage row: what was spent was spent; and of the sessions, only that computer's own
        "tombstone" => match e.key.split_once('/').context("tombstone key")? {
            ("session", k) => { tx.execute("delete from sessions where key=? and device=?", [k, device])?; }
            ("tag", k) => { let (kind, key) = k.split_once('/').context("tag key")?; if tag_newer(tx, kind, key, at, device)? { tx.execute("delete from tags where kind=? and key=?", [kind, key])?; } }
            ("transcript", k) => crate::sync::transcripts::tombstone(tx, device, k)?,
            _ => return Ok(false),
        },
        // phase 3: the entry is stored, the file fetched when the session is read or resumed here
        "transcript" => crate::sync::transcripts::apply(tx, device, e)?,
        // a tie or untie set by hand there (KL-3): the later one holds, as with tags
        "link" => {
            let parent = e.data["parent"].as_str().context("link entry")?;
            if !session_key_ok(&e.key) || !(parent.is_empty() || session_key_ok(parent)) { bail!("link entry with names that cannot be used here"); }
            crate::links::apply_journal(tx, device, &e.key, parent, at)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// The public key this computer knows for an origin, "" when none yet.
pub fn pubkey_of(ctx: &Ctx, id: &str) -> Result<String> {
    ctx.db.with(|c| Ok(c.query_row("select coalesce(pubkey, '') from peers where device_id=?", [id], |r| r.get(0)).optional()?.unwrap_or_default()))
}

/// Entries passed because the list read did not hold them, kept on the computer's row for its card: one range,
/// widened by each hole passed in the same incarnation; one passed in another incarnation starts it anew.
/// It is taken off by `refill`, once a source lists everything in it, or by forgetting the computer.
fn note_gap(ctx: &Ctx, id: &str, inc: &str, from: i64, to: i64) -> Result<()> {
    ctx.db.with(|c| {
        let kept: Option<String> = c.query_row("select gap from peers where device_id=?", [id], |r| r.get::<_, Option<String>>(0)).optional()?.flatten();
        let kept = kept.and_then(|g| serde_json::from_str::<Value>(&g).ok()).filter(|g| g["incarnation"] == inc);
        let (from, to) = (kept.as_ref().and_then(|g| g["from"].as_i64()).unwrap_or(from).min(from), kept.as_ref().and_then(|g| g["to"].as_i64()).unwrap_or(to).max(to));
        c.execute("update peers set gap=?1 where device_id=?2", params![json!({"incarnation": inc, "from": from, "to": to}).to_string(), id])?;
        Ok(())
    })
}

/// One computer's new chunks, in manifest order, each read through `read`, checked against its sha256 and (when
/// the origin's key is known) its signature, kept in the local store for relay, and applied in one transaction
/// with the cursor. Stops at the first chunk that cannot be read or checked: order matters, and the next round
/// tries again. Stops too at the first entry of a kind this version does not know, with the cursor just before
/// it, and says so on that computer's row: the entry and all after it are taken once this computer is updated.
/// A list that starts beyond the cursor has lost entries (a relay and the hub drop their oldest chunks): what it
/// holds is taken all the same, as every version did, and the entries passed are kept on that computer's row.
/// Returns the sequence applied up to.
pub fn apply_manifest(ctx: &Ctx, id: &str, man: &Value, read: &dyn Fn(&str) -> Result<Vec<u8>>) -> Result<i64> {
    if !store::safe_origin(id) { bail!("{id} is not a computer's id"); }
    let _reading = Reading::start(&ctx.settings.device_id, id);
    let inc = man["incarnation"].as_str().context("manifest without incarnation")?;
    let pubkey = pubkey_of(ctx, id)?;
    let aliases = ctx.registry().map(|r| r.projects).unwrap_or_default();
    let mut cur: i64 = ctx.db.with(|c| Ok(c.query_row("select seq from cursors2 where device_id=? and incarnation=?", [id, inc], |r| r.get(0)).optional()?))?.unwrap_or(0);
    let (mut newer, mut through) = (false, false);
    // by where each starts, the longest first: a relay lists the small chunks it took beside a joined one that
    // covers them, and entries are missing only when no chunk left in the list reaches back to the cursor
    let mut chunks: Vec<&Value> = man["chunks"].as_array().into_iter().flatten().collect();
    chunks.sort_by_key(|c| (c["from"].as_i64().unwrap_or(0), std::cmp::Reverse(c["to"].as_i64().unwrap_or(0))));
    for ch in chunks {
        let (file, from, to) = (ch["file"].as_str().unwrap_or(""), ch["from"].as_i64().unwrap_or(0), ch["to"].as_i64().unwrap_or(0));
        if to <= cur || !store::safe_file(file) { continue; }
        let missing = (from > cur + 1).then_some((cur + 1, from - 1));
        let bytes = match read(file) {
            Ok(b) => b,
            Err(e) => { crate::log::info(&format!("journal: {file} from {id} is waiting for the sync service ({e:#})")); break; }
        };
        let sha = sha256_hex(&bytes);
        if sha != ch["sha256"].as_str().unwrap_or("") {
            crate::log::warn(&format!("journal: {file} from {id} does not match its manifest yet; tried again next round"));
            break;
        }
        if !pubkey.is_empty() && !identity::verify(&pubkey, identity::chunk_message(inc, from, to, &sha).as_bytes(), ch["sig"].as_str().unwrap_or("")) {
            crate::log::warn(&format!("journal: {file} from {id} is not signed by that computer; skipped"));
            break;
        }
        let text = String::from_utf8_lossy(&bytes);
        let (mut n, mut bad, mut upto) = (0, 0, to);
        ctx.db.with(|c| {
            let tx = c.transaction()?;
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                let Ok(e) = serde_json::from_str::<Entry>(line) else { bad += 1; continue };
                if e.seq <= cur { continue; }
                match apply(&tx, id, &ctx.db.device, &aliases, &e) {
                    Ok(true) => n += 1,
                    // skipped, it would be lost for good: it and all after it wait, the cursor just before it
                    Ok(false) => { upto = e.seq - 1; newer = true; break; }
                    Err(err) => { bad += 1; crate::log::warn(&format!("journal: entry {} of {file} from {id} skipped: {err:#}", e.seq)); }
                }
            }
            tx.execute("insert or replace into cursors2 values(?,?,?)", params![id, inc, upto])?;
            tx.commit()?;
            Ok(())
        })?;
        if let Err(e) = store::put_chunk(ctx, id, inc, ch, &bytes) { crate::log::warn(&format!("journal: keeping {file} from {id} for relay: {e:#}")); }
        if let Some((a, b)) = missing {
            crate::log::warn(&format!("journal: entries {a} to {b} of {id} were not in the list read; its journal goes on after them"));
            if let Err(e) = note_gap(ctx, id, inc, a, b) { crate::log::warn(&format!("journal: noting the entries of {id} that were passed: {e:#}")); }
        }
        cur = upto;
        if newer {
            crate::log::warn(&format!("journal: entry {} of {file} from {id} is of a kind this version does not know; it and what follows wait until Harness Manager is updated on this computer", upto + 1));
            break;
        }
        crate::log::info(&format!("journal: {n} entries from {id} applied ({file}{})", if bad > 0 { format!(", {bad} skipped") } else { String::new() }));
        through = true;
    }
    // said on that computer's card while it waits, and taken off once a chunk is read through again (after the update)
    ctx.db.with(|c| { c.execute("update peers set last_error = case when ?1 then ?2 else '' end where device_id = ?3 and (?1 or (?4 and last_error = ?2))", params![newer, UPDATE_HERE, id, through])?; Ok(()) })?;
    Ok(cur)
}

/// Whose journal is being taken now, for the progress the app shows: (this computer, the other one). In memory: a read
/// that was cut off leaves nothing behind.
static READING: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(vec![]);
struct Reading(String, String);
impl Reading {
    fn list() -> std::sync::MutexGuard<'static, Vec<(String, String)>> { READING.lock().unwrap_or_else(|e| e.into_inner()) }
    fn start(me: &str, id: &str) -> Reading { Reading::list().push((me.into(), id.into())); Reading(me.into(), id.into()) }
    /// The computer whose journal `me` takes now, in this process.
    fn now(me: &str) -> Option<String> { Reading::list().iter().rev().find(|r| r.0 == me).map(|r| r.1.clone()) }
}
impl Drop for Reading {
    fn drop(&mut self) { let mut l = Reading::list(); if let Some(i) = l.iter().rposition(|r| r.0 == self.0 && r.1 == self.1) { l.remove(i); } }
}

/// Where another computer's journal and presence are read: the sync folder, a paired computer or the hub.
pub trait Source {
    /// The origin's chunk list after `since`, of `incarnation` where the source tells them apart; `None` when it
    /// holds nothing of the origin.
    fn manifest(&self, origin: &str, incarnation: &str, since: i64) -> Result<Option<Value>>;
    /// One chunk's bytes, as the origin published them.
    fn read(&self, origin: &str, file: &str) -> Result<Vec<u8>>;
    /// What runs on the computers this source speaks for, each as `(id, presence)`.
    fn presence(&self) -> Result<Vec<(String, Value)>>;
    /// The origin's key must be known before anything of it is taken; not in the folder, which is the owner's.
    fn needs_key(&self) -> bool { true }
    /// A name for this source when it may hold entries of the origin that were passed (`refill`): the origin itself,
    /// the folder, the hub. None for a relay, which keeps the newest part only.
    fn refills(&self, _origin: &str) -> Option<&'static str> { None }
    /// Its presence is made as it is asked for, so it replaces what is held; a stored copy only when no older.
    fn live(&self) -> bool { false }
}

/// One origin's journal from a source: its chunk list since this computer's cursor (asked again when the source
/// names another incarnation than the one known here), its device record learned when the list carries one, and
/// every chunk checked and applied. `None` when the source holds nothing of the origin; else the list and the
/// sequence applied up to.
pub fn pull(ctx: &Ctx, src: &dyn Source, origin: &str) -> Result<Option<(Value, i64)>> {
    if forgotten(ctx, origin)? { return Ok(None); }
    let known: String = ctx.db.with(|c| Ok(c.query_row("select coalesce(incarnation, '') from peers where device_id=?", [origin], |r| r.get(0)).unwrap_or_default()))?;
    let cursor = |inc: &str| -> i64 { ctx.db.with(|c| Ok(c.query_row("select seq from cursors2 where device_id=? and incarnation=?", [origin, inc], |r| r.get(0)).unwrap_or(0))).unwrap_or(0) };
    let Some(mut man) = src.manifest(origin, &known, cursor(&known))? else { return Ok(None) };
    let inc = man["incarnation"].as_str().unwrap_or("").to_string();
    if inc != known && !inc.is_empty() { man = src.manifest(origin, &inc, cursor(&inc))?.context("the origin vanished")?; }
    if man["device"].is_object() { learn_device(ctx, origin, &man["device"])?; }
    if src.needs_key() && pubkey_of(ctx, origin)?.is_empty() { bail!("no key is known for {origin} yet; nothing of it is taken"); }
    if let Some(whole) = refill(ctx, src, origin, man["incarnation"].as_str().unwrap_or(""))? { man = whole; }
    let applied = apply_manifest(ctx, origin, &man, &|file| src.read(origin, file))?;
    Ok(Some((man, applied)))
}

/// The entries of an origin that were passed (`note_gap`), when this source lists them all: the cursor goes back to
/// just before them and the list from there is answered, so they and what follows are applied again in order, as
/// they would have been. Applying an entry twice changes nothing, and applying old ones after new ones would.
fn refill(ctx: &Ctx, src: &dyn Source, origin: &str, inc: &str) -> Result<Option<Value>> {
    let Some(source) = src.refills(origin) else { return Ok(None) };
    let gap: Option<String> = ctx.db.with(|c| Ok(c.query_row("select gap from peers where device_id=?", [origin], |r| r.get::<_, Option<String>>(0)).optional()?.flatten()))?;
    let Some(gap) = gap.and_then(|g| serde_json::from_str::<Value>(&g).ok()).filter(|g| g["incarnation"].as_str() == Some(inc)) else { return Ok(None) };
    let (Some(from), Some(to)) = (gap["from"].as_i64(), gap["to"].as_i64()) else { return Ok(None) };
    // the list may be long, and what a hub dropped it never has again: each source is asked once an hour
    let (tried, now) = (format!("journal:refill:{source}:{origin}"), now_ms());
    if ctx.db.kv_get(&tried)?.and_then(|v| v.parse::<i64>().ok()).is_some_and(|at| now - at < 3_600_000) { return Ok(None); }
    ctx.db.kv_set(&tried, &now.to_string())?;
    let Some(man) = src.manifest(origin, inc, from - 1)?.filter(|m| m["incarnation"].as_str() == Some(inc)) else { return Ok(None) };
    let mut spans: Vec<(i64, i64)> = man["chunks"].as_array().into_iter().flatten().map(|c| (c["from"].as_i64().unwrap_or(0), c["to"].as_i64().unwrap_or(0))).collect();
    spans.sort();
    let mut reached = from - 1;
    for (a, b) in spans { if a <= reached + 1 { reached = reached.max(b); } }
    if reached < to { return Ok(None); }
    ctx.db.with(|c| {
        let tx = c.transaction()?;
        tx.execute("update cursors2 set seq=min(seq, ?3) where device_id=?1 and incarnation=?2", params![origin, inc, from - 1])?;
        tx.execute("update peers set gap=null where device_id=?", [origin])?;
        tx.commit()?;
        Ok(())
    })?;
    crate::log::info(&format!("journal: entries {from} to {to} of {origin}, passed before, are there now; its journal is read again from them"));
    Ok(Some(man))
}

/// `pull` through a paired computer or the hub, and what it brought kept on the origin's row. `Ok(false)` when
/// the source holds nothing of the origin.
pub fn pull_noted(ctx: &Ctx, src: &dyn Source, origin: &str) -> Result<bool> {
    let Some((man, applied)) = pull(ctx, src, origin)? else { return Ok(false) };
    let last = man["last_seq"].as_i64().or_else(|| man["chunks"].as_array().and_then(|c| c.last()).and_then(|c| c["to"].as_i64())).unwrap_or(0);
    ctx.db.with(|c| {
        c.execute("update peers set incarnation=case when ?1 <> '' then ?1 else incarnation end, last_seq=max(coalesce(last_seq, 0), ?2), applied_seq=?3, last_pull=?4 where device_id=?5",
            params![man["incarnation"].as_str().unwrap_or(""), last, applied, now_ms(), origin])?;
        Ok(())
    })?;
    Ok(true)
}

/// What a source says runs on the other computers, kept on their rows. A presence not held yet is stamped with
/// when it was written by this computer's clock: the other computer's own time when that lies between the last
/// look and now, else the nearer of the two. The clocks of two computers are never compared after that.
pub fn take_presence(ctx: &Ctx, src: &dyn Source) -> Result<()> {
    for (id, p) in src.presence()? {
        ctx.db.with(|c| {
            c.execute("update peers set presence_seen=case when (?3 or coalesce(json_extract(?1, '$.at'), 0) >= coalesce(json_extract(presence, '$.at'), 0)) and json_extract(?1, '$.at') is not json_extract(presence, '$.at')
                    then min(?4, max(coalesce(json_extract(?1, '$.at'), 0), coalesce(presence_checked, 0))) else presence_seen end,
                presence=case when ?3 or coalesce(json_extract(?1, '$.at'), 0) >= coalesce(json_extract(presence, '$.at'), 0) then ?1 else presence end, presence_checked=?4,
                last_seen=max(coalesce(last_seen, 0), coalesce(json_extract(?1, '$.at'), 0)) where device_id=?2", params![p.to_string(), id, src.live(), now_ms()])?;
            Ok(())
        })?;
    }
    Ok(())
}

/// Whether the owner forgot this computer (`peer::forget`). It is still named in the folder, on the hub and by the
/// computers that relay it, so nothing of it is taken until the owner lets it back: by pairing with it
/// (`pairing::store_peer`), by a new join on the hub after it was removed there (`back_on_hub`) or by hand (`remember`).
pub fn forgotten(ctx: &Ctx, id: &str) -> Result<bool> { ctx.db.with(|c| Ok(c.prepare_cached("select 1 from forgotten where device_id = ?")?.exists([id])?)) }

/// A forgotten computer let back: the next round meets it as a new one.
pub fn remember(ctx: &Ctx, id: &str) -> Result<()> {
    if ctx.db.with(|c| Ok(c.execute("delete from forgotten where device_id = ?", [id])?))? == 0 { bail!("no forgotten computer has the id {id}"); }
    crate::log::info(&format!("computers: {id} is let back"));
    Ok(())
}

/// A hub's list (`listed`: the record of each computer on hub `base`) against the forgotten computers: one that was gone
/// from that hub since and is on it again with a record signed after it was forgotten joined anew, with a code from a
/// computer there, so it is let back. Signed with the key known when it was forgotten: any other is not that computer's
/// (without one known, the owner lets it back by hand). One that never left the hub stays forgotten, and so does one the
/// hub merely lists again (a hub put back from a backup made before it was removed).
pub fn back_on_hub(ctx: &Ctx, base: &str, listed: &[Value]) -> Result<()> {
    let gone: Vec<(String, String, String, i64)> = ctx.db.with(|c| { let v = c.prepare("select device_id, left_hub, pubkey, max(at, signed) from forgotten")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?; Ok(v) })?;
    for (id, left, key, at) in gone {
        match (listed.iter().find(|rec| rec["id"] == id.as_str()), left == base) {
            (Some(rec), true) if !key.is_empty() && rec["pubkey"] == key.as_str() && identity::record_ok(rec) && rec["updated_at"].as_i64().unwrap_or(0) > at => remember(ctx, &id)?,
            (None, false) => { ctx.db.with(|c| Ok(c.execute("update forgotten set left_hub = ?2 where device_id = ?1", [id.as_str(), base])?))?; }
            _ => {}
        }
    }
    Ok(())
}

/// What another computer says about itself (a `device.json`, from the folder or a peer), when it is signed by
/// the key it carries: its name, incarnation, roots and key are kept, the record is cached for relay. The key
/// is learned once and never replaced by a record.
pub fn learn_device(ctx: &Ctx, id: &str, dev: &Value) -> Result<bool> {
    if !store::safe_origin(id) || dev["id"].as_str() != Some(id) || !identity::record_ok(dev) || forgotten(ctx, id)? { return Ok(false); }
    let known = pubkey_of(ctx, id)?;
    if !known.is_empty() && dev["pubkey"].as_str() != Some(&known) {
        crate::log::warn(&format!("computers: {id} presents another key than the one paired; its record is ignored"));
        return Ok(false);
    }
    // that computer's own record too, from before the one kept (a relay's copy from before a rename or a restore):
    // it says nothing new, and taking it would set the name and the incarnation back
    if !known.is_empty() && store::device(ctx, id).is_some_and(|kept| stamp(kept["updated_at"].as_i64().unwrap_or(0)) > stamp(dev["updated_at"].as_i64().unwrap_or(0))) { return Ok(true); }
    ctx.db.with(|c| {
        c.execute("insert into peers(device_id, name, os, app_version, incarnation, roots, pubkey, transport) select ?1,?2,?3,?4,?5,?6,?7,'relay' where not exists (select 1 from forgotten where device_id=?1)
            on conflict(device_id) do update set name=coalesce(?2, name), os=coalesce(?3, os), app_version=coalesce(?4, app_version), incarnation=coalesce(?5, incarnation),
            roots=coalesce(?6, roots), pubkey=?7",
            params![id, dev["name"].as_str(), dev["os"].as_str(), dev["app_version"].as_str(), dev["incarnation"].as_str(), dev["roots"].is_object().then(|| dev["roots"].to_string()), dev["pubkey"].as_str()])?;
        Ok(())
    })?;
    store::put_device(ctx, id, dev)?;
    if crate::projects::merges_trusted(ctx, id, dev) { take_merges(ctx, id, dev); }
    Ok(true)
}

fn take_merges(ctx: &Ctx, id: &str, dev: &Value) {
    if let Err(e) = crate::projects::take_merges(ctx, &dev["merges"]) { crate::log::warn(&format!("projects: the merges of {id}: {e:#}")); }
}

/// Every other computer's journal, and what each says about itself, into this database. Per computer: an
/// error is logged and the next one is tried.
fn merge(src: &folder::Folder) -> Result<()> {
    let ctx = src.ctx;
    for (id, _) in folder::others(ctx, src.root) {
        if forgotten(ctx, &id)? { continue; }
        let mut dev = src.get_json(&format!("devices/{id}/device.json")).unwrap_or(Value::Null);
        let learned = dev.is_object() && learn_device(ctx, &id, &dev).unwrap_or_else(|e| { crate::log::warn(&format!("journal: the record of {id}: {e:#}")); false });
        // the folder is the owner's own: its records' merges need no proof under the ring key
        if learned { take_merges(ctx, &id, &dev); }
        // of a computer whose key is known only what it signed counts, and that is kept by now; a record without a
        // key (a version before keys) is still read for a computer that has shown none
        let keyed = !pubkey_of(ctx, &id)?.is_empty();
        if keyed { dev = if learned { json!({"updated_at": dev["updated_at"]}) } else { Value::Null }; }
        let pulled = pull(ctx, src, &id).unwrap_or_else(|e| { crate::log::warn(&format!("journal: merging {id}: {e:#}")); None });
        let (man, applied) = (pulled.as_ref().map(|p| &p.0), pulled.as_ref().map(|p| p.1));
        ctx.db.with(|c| {
            c.execute("insert into peers(device_id, name, os, app_version, incarnation, last_seen, last_seq, applied_seq, roots, transport, last_pull) select ?1,?2,?3,?4,?5,?6,?7,?8,?9,'folder',?10 where not exists (select 1 from forgotten where device_id=?1)
                on conflict(device_id) do update set name=coalesce(?2, name), os=coalesce(?3, os), app_version=coalesce(?4, app_version), incarnation=coalesce(?5, incarnation),
                last_seen=max(coalesce(?6, 0), coalesce(last_seen, 0)), last_seq=max(coalesce(?7, 0), coalesce(last_seq, 0)), applied_seq=max(coalesce(?8, 0), coalesce(applied_seq, 0)), roots=coalesce(?9, roots), transport='folder', last_pull=coalesce(?10,last_pull)",
                params![id, dev["name"].as_str(), dev["os"].as_str(), dev["app_version"].as_str(), dev["incarnation"].as_str().or(man.filter(|_| !keyed).and_then(|m| m["incarnation"].as_str())),
                    dev["updated_at"].as_i64(), man.and_then(|m| m["last_seq"].as_i64()), applied, dev["roots"].is_object().then(|| dev["roots"].to_string()), applied.map(|_| now_ms())])?;
            Ok(())
        })?;
    }
    take_presence(ctx, src)
}

/// Sync in any form: through the folder or straight to paired computers.
pub fn on(ctx: &Ctx) -> bool { ctx.settings.sync_mode != "off" || ctx.settings.direct_connection }

/// One round: what this computer has, out; what the others have, in (through the folder, then from the paired
/// computers). What happened is kept for the status.
pub fn round(ctx: &Ctx) -> Result<Value> {
    let r = (|| -> Result<()> {
        if !on(ctx) { bail!("sync is off"); }
        // first of all: a folder this computer cannot open stops the round before anything counts as published
        let root = if ctx.settings.sync_mode == "folder" { Some(folder::root(ctx)?) } else { None };
        let shared = root.as_deref().map(|r| folder::Folder::open(ctx, r)).transpose()?;
        backfill_if_needed(ctx)?;
        // and, now and then, rows that reached the database without being recorded (the backfill adds nothing twice)
        let last: i64 = ctx.db.kv_get("journal:catchup_at")?.and_then(|v| v.parse().ok()).unwrap_or(0);
        if now_ms() - last > 600_000 {
            let n = record_missing(ctx, false)?;
            if n > 0 { crate::log::info(&format!("journal: {n} entries caught up")); }
            ctx.db.kv_set("journal:catchup_at", &now_ms().to_string())?;
        }
        // phase 3: changed transcripts go into the folder with their entries, in this round's chunks
        if let Some(f) = &shared { if let Err(e) = crate::sync::transcripts::carry(f) { crate::log::warn(&format!("transcripts: {e:#}")); } }
        // phase 5: the same carry, to the hub
        if ctx.settings.sync_mode == "hub" { if let Err(e) = crate::sync::hub::carry(ctx) { crate::log::warn(&format!("transcripts: {e:#}")); } }
        publish(ctx)?;
        if let Some(f) = &shared {
            mirror(f)?;
            folder::write_device(f)?;
            folder::write_presence(f)?;
            merge(f)?;
            crate::sync::vault::folder(ctx, f.root);
            crate::sync::accounts::folder(f);
            if let Err(e) = folder::mail(f) { crate::log::warn(&format!("mail: the folder: {e:#}")); }
            if let Err(e) = crate::sync::sealed::seal_old(f) { crate::log::warn(&format!("sync folder: {e:#}")); }
        }
        if ctx.settings.sync_mode == "hub" { crate::sync::hub::round(ctx)?; }
        if ctx.settings.direct_connection { peer::pull_all(ctx); }
        Ok(())
    })();
    // what the transports brought of the keys goes in even when one of them failed
    crate::sync::vault::round(ctx);
    let error = r.err().map(|e| format!("{e:#}"));
    if let Some(e) = &error { crate::log::warn(&format!("computers: {e}")); }
    ctx.db.kv_set("computers:last", &json!({"at": now_ms(), "error": error}).to_string())?;
    status(ctx)
}

/// `presence.json` and the messages between computers, once a minute while the app runs.
pub fn presence_tick(ctx: &Ctx) -> Result<()> {
    match ctx.settings.sync_mode.as_str() {
        // and the messages between computers the direct connection does not carry, within the minute
        "folder" => {
            let root = folder::root(ctx)?;
            let f = folder::Folder::open(ctx, &root)?;
            if let Err(e) = folder::mail(&f) { crate::log::warn(&format!("mail: the folder: {e:#}")); }
            folder::write_presence(&f)
        }
        "hub" => {
            if let Err(e) = crate::sync::hub::mail_tick(ctx) { crate::log::warn(&format!("mail: the hub: {e:#}")); }
            if let Err(e) = crate::sync::hub::accounts_tick(ctx) { crate::log::warn(&format!("accounts: the hub: {e:#}")); }
            crate::sync::hub::push_presence(ctx)
        }
        _ => Ok(()),
    }
}

/// The other computers. `applied_seq` moves with every chunk, also while a pull that takes hours is under way.
pub fn peers(ctx: &Ctx) -> Result<Vec<Peer>> {
    ctx.db.read(|c| {
        let mut st = c.prepare("select device_id, name, os, app_version, last_seen, last_seq,
            max(coalesce(applied_seq, 0), coalesce((select seq from cursors2 k where k.device_id = peers.device_id and k.incarnation = peers.incarnation), 0)),
            transport, presence, incarnation, address, port, cert_pem, pubkey, paired_at, last_pull, path, connected, relayed_by, last_error, gap, presence_seen, last_good
            from peers order by name, device_id")?;
        let s = |r: &rusqlite::Row, i: usize| -> rusqlite::Result<String> { Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default()) };
        let v = st.query_map([], |r| Ok(Peer { id: r.get(0)?, name: s(r, 1)?, os: s(r, 2)?, app_version: s(r, 3)?, last_seen: r.get(4)?, last_seq: r.get::<_, Option<i64>>(5)?.unwrap_or(0),
            applied_seq: r.get::<_, Option<i64>>(6)?.unwrap_or(0), transport: s(r, 7)?,
            presence: r.get::<_, Option<String>>(8)?.and_then(|p| serde_json::from_str(&p).ok()).unwrap_or(Value::Null), presence_seen: r.get(21)?, incarnation: s(r, 9)?,
            address: s(r, 10)?, port: r.get::<_, Option<i64>>(11)?.unwrap_or(0) as u16, cert_pem: s(r, 12)?, pubkey: s(r, 13)?, paired_at: r.get(14)?, last_pull: r.get(15)?,
            path: s(r, 16)?, connected: r.get(17)?, relayed_by: s(r, 18)?, last_error: s(r, 19)?, last_good: s(r, 22)?,
            gap: r.get::<_, Option<String>>(20)?.and_then(|g| serde_json::from_str(&g).ok()).unwrap_or(Value::Null) }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })
}

/// Every computer's name by id, this one included; an unknown id shows as itself.
pub fn device_names(ctx: &Ctx) -> HashMap<String, String> {
    let mut m: HashMap<String, String> = peers(ctx).unwrap_or_default().into_iter().map(|p| (p.id.clone(), if p.name.is_empty() { p.id } else { p.name })).collect();
    m.insert(ctx.db.device.clone(), ctx.settings.device_name.clone());
    m
}

/// A peer's presence written in the last five minutes by this computer's clock: what it says runs there still
/// counts. One kept by a version that did not stamp it goes by its own time until the next arrives.
pub(crate) fn fresh(p: &Peer, now: i64) -> bool { p.presence_seen.or_else(|| p.presence["at"].as_i64()).map(|t| now - t < 300_000).unwrap_or(false) }

/// A session id a peer's presence says is open there, by presence seen in the last five minutes.
pub fn open_elsewhere(peers: &[Peer], now: i64) -> std::collections::HashSet<String> {
    peers.iter().filter(|p| fresh(p, now))
        .flat_map(|p| p.presence["running"].as_array().into_iter().flatten().filter_map(|r| r["session_id"].as_str().map(String::from)).collect::<Vec<_>>()).collect()
}

/// The Computers page: this computer, the last round, and the others.
pub fn status(ctx: &Ctx) -> Result<Value> {
    let s = &ctx.settings;
    let now = now_ms();
    let last_seq: i64 = ctx.db.read(|c| Ok(c.query_row("select coalesce(max(seq), 0) from outbox", [], |r| r.get(0))?))?;
    let published: i64 = ctx.db.kv_get("journal:published_seq")?.and_then(|s| s.parse().ok()).unwrap_or(0);
    let last = ctx.db.kv_get("computers:last")?.and_then(|v| serde_json::from_str::<Value>(&v).ok()).unwrap_or(Value::Null);
    let pairing = ctx.db.kv_get("pairing:current")?.and_then(|v| serde_json::from_str::<Value>(&v).ok()).filter(|p| p["expires_at"].as_i64().unwrap_or(0) > now).unwrap_or(Value::Null);
    let peers: Vec<Value> = peers(ctx)?.into_iter().map(|p| json!({"id": p.id, "name": p.name, "os": p.os, "app_version": p.app_version, "last_seen": p.last_seen,
        "last_seq": p.last_seq, "applied_seq": p.applied_seq, "transport": p.transport, "presence_at": p.presence["at"], "running": if fresh(&p, now) { p.presence["running"].as_array().cloned().unwrap_or_default() } else { vec![] },
        "address": p.address, "path": p.path, "connected": p.connected.map(|t| now - t < CONNECTED_MS).unwrap_or(false), "last_pull": p.last_pull, "paired_at": p.paired_at,
        "relayed_by": p.relayed_by, "direct": !p.cert_pem.is_empty(), "mail_held": crate::mail::held_in_folder(ctx, &p.id), "error": p.last_error, "gap": if p.gap.is_object() { json!({"from": p.gap["from"], "to": p.gap["to"]}) } else { Value::Null }})).collect();
    let gone: Vec<Value> = ctx.db.read(|c| { let v = c.prepare("select device_id, name, at from forgotten order by name, device_id")?.query_map([], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "at": r.get::<_, i64>(2)?})))?.collect::<rusqlite::Result<_>>()?; Ok(v) })?;
    Ok(json!({"reading": Reading::now(&s.device_id), "forgotten": gone, "mode": s.sync_mode, "folder": s.sync_folder, "direct_connection": s.direct_connection,
        "this": {"id": s.device_id, "name": s.device_name, "incarnation": s.incarnation, "last_seq": last_seq, "published_seq": published, "port": s.listen_port, "pubkey": identity::pubkey(ctx), "pairing": pairing},
        "last_run": last["at"], "error": last["error"], "peers": peers, "folder_sealed": crate::sync::sealed::status(ctx), "hub": crate::sync::hub::status(ctx), "keys": crate::sync::vault::status(ctx)}))
}

/// Change the Computers settings from `{device_name?, sync_mode?, sync_folder?, sync_transcripts?, sync_presence?,
/// direct_connection?, phones_via_hub?, listen_port?, sync_keys?}`, saved and reopened so the journal follows the mode; turning sync on queues
/// a backfill for the next round.
pub fn configure(data: &Path, home: &Path, a: &Value) -> Result<Ctx> {
    let mut ctx = Ctx::open_at(data, home)?;
    let (mut before, mut takes) = (false, false);
    crate::ctx::change_settings(data, |s| {
        before = s.sync_mode != "off" || s.direct_connection;
        if let Some(n) = a["device_name"].as_str() {
            let n = n.trim();
            if n.is_empty() || n.chars().count() > 60 { bail!("give this computer a name of up to 60 characters"); }
            s.device_name = n.into();
        }
        if let Some(f) = a["sync_folder"].as_str() { s.sync_folder = f.trim().trim_end_matches(['/', '\\']).into(); }
        if let Some(u) = a["hub_url"].as_str() { s.hub_url = if u.trim().is_empty() { String::new() } else { crate::sync::hub::normalize_url(u)? }; }
        if let Some(m) = a["sync_mode"].as_str() {
            match m {
                "off" | "folder" | "hub" => s.sync_mode = m.into(),
                _ => bail!("the mode is off, folder or hub"),
            }
        }
        if let Some(b) = a["sync_transcripts"].as_bool() { s.sync_transcripts = b; }
        if let Some(b) = a["sync_presence"].as_bool() { s.sync_presence = b; }
        if let Some(b) = a["direct_connection"].as_bool() { s.direct_connection = b; }
        let took = s.messages_from_computers;
        if let Some(b) = a["messages_from_computers"].as_bool() { s.messages_from_computers = b; }
        takes = s.messages_from_computers && !took;
        if let Some(b) = a["phones_via_hub"].as_bool() { s.phones_via_hub = b; }
        if let Some(b) = a["sync_keys"].as_bool() { s.sync_keys = b; }
        if let Some(p) = a["listen_port"].as_i64() {
            if !(0..=65535).contains(&p) { bail!("the port is a number up to 65535, or 0 to pick one"); }
            s.listen_port = p as u16;
        }
        if s.sync_mode == "folder" {
            let p = Path::new(&s.sync_folder);
            if s.sync_folder.is_empty() || !p.is_absolute() || !p.is_dir() { bail!("choose an existing folder (its full path) to sync through"); }
        }
        // the hub's token and the vault's key are looked up for the settings as they will be
        ctx.settings = s.clone();
        if s.sync_mode == "hub" && (s.hub_url.is_empty() || crate::sync::hub::token(&ctx).is_none()) { bail!("join a hub first: Join with a code… on the hub card"); }
        if s.sync_keys && !crate::sync::vault::has_key(&ctx) { bail!("key sync needs the vault key: turn it on with `hrm computers keys on`"); }
        Ok(())
    })?;
    if takes { crate::mail::turned_on(&ctx)?; }
    if on(&ctx) != before { ctx.db.kv_set("journal:backfilled", "0")?; }
    Ctx::open_at(data, home)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::pricing::Prices;

    /// A computer with sync on through `shared`, its data in `dir/<name>`; its device key under the test prefix,
    /// deleted when the context is dropped.
    fn computer(dir: &Path, name: &str, shared: &Path) -> Ctx {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let data = dir.join(name);
        let mut ctx = Ctx::open_at(&data, &dir.join("home")).unwrap();
        ctx.settings.device_name = name.into();
        ctx.settings.sync_mode = "folder".into();
        ctx.settings.sync_folder = shared.display().to_string();
        ctx.save_settings().unwrap();
        Ctx::open_at(&data, &dir.join("home")).unwrap()
    }

    fn row(id: &str, ts: i64) -> UsageRow {
        UsageRow { request_id: id.into(), profile: "work".into(), harness: "claude".into(), ts, model: "claude-opus-5-5".into(), project: "C:\\p".into(),
            session_id: "s1".into(), input: 100, output: 10, cache_read: 50, cache_write: 0, ttft_ms: Some(900), gen_ms: None }
    }

    fn count(ctx: &Ctx, sql: &str) -> i64 { ctx.db.with(|c| Ok(c.query_row(sql, [], |r| r.get(0))?)).unwrap() }

    /// A row for each of `seqs`, the next entries of this computer's journal, each cut as its own chunk the way
    /// the ten-second tick cuts them. The key is loaded once by the caller: a publish per chunk reads the
    /// credential store hundreds of times, beside every other test that reads it.
    fn cut_each(a: &Ctx, id: &identity::Identity, seqs: std::ops::RangeInclusive<i64>) {
        let (me, inc) = (&a.settings.device_id, &a.settings.incarnation);
        for i in seqs {
            a.db.insert_usage(&[row(&format!("claude:{i}"), 1_000 + i)], &Prices::new()).unwrap();
            let bytes = line(&outbox(a, i - 1, i).unwrap()[0]).into_bytes();
            let sha = sha256_hex(&bytes);
            store::put_chunk(a, me, inc, &json!({"file": format!("{inc}-{i}-{i}.jsonl"), "from": i, "to": i, "sha256": sha, "sig": id.sign(identity::chunk_message(inc, i, i, &sha).as_bytes()), "bytes": bytes.len()}), &bytes).unwrap();
        }
    }

    /// Deletes the computers' device keys from the credential store when the test ends.
    struct Keys(Vec<String>);
    impl Drop for Keys {
        fn drop(&mut self) { for id in &self.0 { let _ = crate::secrets::delete(&identity::target(id)); } }
    }
    fn keys(ctxs: &[&Ctx]) -> Keys { Keys(ctxs.iter().map(|c| c.settings.device_id.clone()).collect()) }

    #[test]
    fn what_a_records_b_merges_once_with_a_as_its_device() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        let prices: Prices = [("claude-opus-5-5".to_string(), crate::pricing::Price { input: 10.0, output: 10.0, cache_read: 1.0, cache_write: 1.0 })].into_iter().collect();
        assert_eq!(a.db.insert_usage(&[row("claude:1", 1_000), row("claude:2", 2_000)], &prices).unwrap(), 2);
        a.db.tag_set("project", "github.com/o/r", &["release".into()]).unwrap();
        a.db.quota_point("work", "session", 40.0, Some(9_000), 1_500).unwrap();
        assert_eq!(count(&a, "select count(*) from outbox"), 4);
        let st = round(&a).unwrap();
        assert_eq!(st["this"]["published_seq"], 4, "{st}");
        assert!(shared.join("devices").join(&a.settings.device_id).join("manifest.json").exists());

        let st = round(&b).unwrap();
        assert_eq!(st["error"], Value::Null, "{st}");
        assert_eq!(st["peers"][0]["name"], "A");
        assert_eq!(st["peers"][0]["applied_seq"], 4);
        assert!(st["peers"][0]["last_pull"].is_i64());
        assert_eq!(count(&b, "select count(*) from usage"), 2);
        let (dev, cost, rev): (String, f64, String) = b.db.with(|c| Ok(c.query_row("select device, cost_usd, price_rev from usage where request_id='claude:1'", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?)).unwrap();
        assert_eq!(dev, a.settings.device_id);
        assert!((cost - 0.00115).abs() < 1e-9, "the cost is the one frozen on A ({cost})");
        assert_eq!(rev, crate::pricing::rev(&prices));
        assert_eq!(b.db.tags_of("project").unwrap()["github.com/o/r"], vec!["release".to_string()]);
        assert_eq!(b.db.quota_points("work", "session", 0).unwrap(), vec![(1_500, 40.0, Some(9_000))]);
        // the views: all computers, or this one
        assert_eq!(crate::service::overview(&b, None, None, None).unwrap().requests, 2);
        assert_eq!(crate::service::overview(&b, None, None, Some("here")).unwrap().requests, 0);
        let home = crate::dash::dashboard(&b, 24 * 365 * 60, None, None).unwrap();
        assert_eq!(home["tiles"]["requests"]["by_device"][0], json!({"id": a.settings.device_id, "name": "A", "value": 2}), "{}", home["tiles"]);
        // B's own outbox stays B's: nothing merged bounces back
        assert_eq!(count(&b, "select count(*) from outbox"), 0);

        // merging again adds nothing
        round(&b).unwrap();
        assert_eq!(count(&b, "select count(*) from usage"), 2);
        assert_eq!(count(&b, "select count(*) from quota_hist"), 1);
        assert_eq!(count(&b, "select count(*) from cursors2"), 1);
    }

    /// A long history goes out a page and a chunk at a time, and a publish that is stopped goes on where it was.
    #[test]
    fn a_long_history_is_cut_a_page_at_a_time_and_a_stopped_publish_goes_on() {
        let t = tempfile::tempdir().unwrap();
        let a = computer(t.path(), "A", t.path());
        let _k = keys(&[&a]);
        let add = |n: usize| a.db.with(|c| { let tx = c.transaction()?; for i in 0..n { record(&tx, "tag", &format!("project/k{i}"), &json!({"tags": ["x".repeat(900)]}))?; } tx.commit()?; Ok(()) }).unwrap();
        add(3_000);
        // the first chunk is handed over before the rest is read: what is added then is still cut in the same go
        let mut spans: Vec<(i64, i64, usize)> = vec![];
        let (last, n) = cut_outbox(&a, 0, 100, &mut |from, to, bytes| { if spans.is_empty() { add(1); } spans.push((from, to, bytes.len())); Ok(()) }).unwrap();
        assert_eq!((last, n), (3_001, 3_001));
        assert!(spans.len() >= 3 && spans.iter().all(|s| s.2 <= CHUNK_BYTES), "{spans:?}");
        assert!(spans[0].0 == 1 && spans.windows(2).all(|w| w[1].0 == w[0].1 + 1) && spans.last().unwrap().1 == 3_001, "in order, with none left out: {spans:?}");
        // stopped after the first chunk: the ones before stay, and the publish after it adds the rest only
        let (me, inc, id) = (&a.settings.device_id, &a.settings.incarnation, identity::load(&a).unwrap());
        let stopped = cut_outbox(&a, 0, 100, &mut |from, to, bytes| {
            if from > 1 { bail!("the app was closed"); }
            let sha = sha256_hex(bytes);
            store::put_chunk(&a, me, inc, &json!({"file": format!("{inc}-{from}-{to}.jsonl"), "from": from, "to": to, "sha256": sha, "sig": id.sign(identity::chunk_message(inc, from, to, &sha).as_bytes()), "bytes": bytes.len()}), bytes)
        });
        assert!(stopped.is_err());
        publish(&a).unwrap();
        let man = store::manifest(&a, me).unwrap();
        let listed: Vec<(i64, i64)> = man["chunks"].as_array().unwrap().iter().map(|c| (c["from"].as_i64().unwrap(), c["to"].as_i64().unwrap())).collect();
        assert_eq!(listed[0], (1, spans[0].1));
        assert!(listed.windows(2).all(|w| w[1].0 == w[0].1 + 1) && listed.last().unwrap().1 == 3_001, "{listed:?}");
    }

    #[test]
    fn a_record_in_the_folder_changed_after_it_was_signed_renames_nothing() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        a.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
        for c in [&a, &b] { round(c).unwrap(); }
        let file = shared.join("devices").join(&a.settings.device_id).join("device.json");
        let mut dev = crate::util::read_json(&file).unwrap();
        (dev["name"], dev["incarnation"], dev["updated_at"]) = (json!("B's phone"), json!("another"), json!(now_ms() + 1_000_000));
        std::fs::write(&file, dev.to_string()).unwrap();
        a.db.insert_usage(&[row("claude:2", 2_000)], &Prices::new()).unwrap();
        publish(&a).unwrap();
        mirror(&folder::Folder::open(&a, &shared).unwrap()).unwrap();
        round(&b).unwrap();
        let p = peers(&b).unwrap().remove(0);
        assert_eq!((p.name.as_str(), p.incarnation.as_str()), ("A", a.settings.incarnation.as_str()));
        assert_eq!(count(&b, "select count(*) from usage"), 2, "its journal, which it signed, is still read");
        // signed by it, a new name is taken
        let mut a = a;
        a.settings.device_name = "A2".into();
        folder::write_device(&folder::Folder::open(&a, &shared).unwrap()).unwrap();
        round(&b).unwrap();
        assert_eq!(peers(&b).unwrap()[0].name, "A2");
    }

    #[test]
    fn a_forgotten_computer_does_not_come_back_from_the_folder() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        a.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
        for c in [&a, &b] { round(c).unwrap(); }
        assert_eq!(count(&b, "select count(*) from peers"), 1);
        peer::forget(&b, "A").unwrap();
        a.db.insert_usage(&[row("claude:2", 2_000)], &Prices::new()).unwrap();
        for c in [&a, &b] { round(c).unwrap(); }
        assert_eq!((count(&b, "select count(*) from peers"), count(&b, "select count(*) from usage")), (0, 1));
        peer::remember(&b, "A").unwrap();
        round(&b).unwrap();
        assert_eq!((count(&b, "select count(*) from peers"), count(&b, "select count(*) from usage")), (1, 2));
    }

    #[test]
    fn a_session_the_journal_already_holds_as_it_is_is_not_written_again() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        let m = |at: i64| SessionMeta { harness: "claude".into(), profile: "work".into(), id: "s1".into(), title: "fix".into(), source_path: "C:\\p\\s1.jsonl".into(), last_active_at: at, project_key: "k".into(), ..Default::default() };
        // written, whether `trim` has since taken it off or not
        let entries = || count(&a, "select (select count(*) from outbox where op = 'session') + (select count(*) from outbox_trimmed)");
        a.db.journal_sessions(&[m(5)]).unwrap();
        round(&a).unwrap();
        // the index was made again (an update does that): the row is new here, and says nothing new to the others
        let reread = || a.db.with(|c| Ok(c.execute("delete from sessions", [])?)).unwrap();
        reread();
        a.db.journal_sessions(&[m(5)]).unwrap();
        reread();
        a.db.journal_session(&m(5)).unwrap();
        assert_eq!((entries(), count(&a, "select count(*) from sessions")), (1, 1), "in the index, and in the journal once");
        // one that moved is written, and one the others were told to drop is written though it did not move
        a.db.journal_sessions(&[m(6)]).unwrap();
        assert_eq!(entries(), 2);
        a.db.forget_profile("work").unwrap();
        round(&a).unwrap();
        round(&b).unwrap();
        assert_eq!(count(&b, "select count(*) from sessions"), 0);
        a.db.journal_sessions(&[m(6)]).unwrap();
        assert_eq!(entries(), 3);
        round(&a).unwrap();
        round(&b).unwrap();
        assert_eq!(count(&b, "select last_active_at from sessions"), 6, "the account was added again: its session is back");
    }

    #[test]
    fn a_round_with_nothing_new_reads_no_whole_index_and_still_finds_what_a_backfill_must_write() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let a = computer(t.path(), "A", &shared);
        let _k = keys(&[&a]);
        a.db.insert_usage(&[row("claude:1", 1_000), UsageRow { project: String::new(), ..row("claude:2", 2_000) }], &Prices::new()).unwrap();
        // another computer's row, in a folder this one never worked in
        a.db.with(|c| Ok(upsert_usage(c, &UsageRow { project: "D:\\theirs".into(), ..row("claude:3", 3_000) }, "far", None, None)?)).unwrap();
        let folders = |sql: &str| -> Vec<String> { a.db.read(|c| Ok(c.prepare(sql)?.query_map([&a.db.device], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)).unwrap() };
        assert_eq!(folders(folder::FOLDERS_HERE), ["C:\\p"]);
        let plan: Vec<String> = a.db.read(|c| Ok(c.prepare(&format!("explain query plan {}", folder::FOLDERS_HERE))?.query_map([&a.db.device], |r| r.get(3))?.collect::<rusqlite::Result<_>>()?)).unwrap();
        assert!(!plan.iter().any(|p| p.split(' ').any(|w| w == "usage")), "the usage of each day, not of every request: {plan:?}");
        // an outbox found empty beside this computer's usage is filled again; beside another computer's only, it is not
        backfill_if_needed(&a).unwrap();
        let n = count(&a, "select count(*) from outbox");
        a.db.with(|c| Ok(c.execute("delete from outbox", [])?)).unwrap();
        backfill_if_needed(&a).unwrap();
        assert_eq!(count(&a, "select count(*) from outbox"), n);
        a.db.with(|c| Ok(c.execute_batch("delete from outbox; delete from usage where device <> 'far'")?)).unwrap();
        backfill_if_needed(&a).unwrap();
        assert_eq!(count(&a, "select count(*) from outbox"), 0);
    }

    #[test]
    fn two_computers_that_tag_the_same_item_before_syncing_end_with_the_same_tags() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        let sync = || for c in [&a, &b, &a, &b] { round(c).unwrap(); };
        let tags = |c: &Ctx, kind: &str, key: &str| c.db.tags_of(kind).unwrap().remove(key).unwrap_or_default();
        // B's change is the later one: it stays on both, whichever entry each applies last
        a.db.tag_set("session", "work/s1", &["from-a".into()]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        b.db.tag_set("session", "work/s1", &["from-b".into()]).unwrap();
        sync();
        assert_eq!((tags(&a, "session", "work/s1"), tags(&b, "session", "work/s1")), (vec!["from-b".to_string()], vec!["from-b".to_string()]));
        // made in the same millisecond: the computer's id decides, the same way on both
        a.db.tag_set("project", "k", &["from-a".into()]).unwrap();
        b.db.tag_set("project", "k", &["from-b".into()]).unwrap();
        for c in [&a, &b] { c.db.with(|x| Ok(x.execute_batch("update outbox set ts = 5000 where key = 'project/k'; update tag_times set ts = 5000 where key = 'k';")?)).unwrap(); }
        sync();
        let winner = if a.settings.device_id > b.settings.device_id { "from-a" } else { "from-b" };
        assert_eq!((tags(&a, "project", "k"), tags(&b, "project", "k")), (vec![winner.to_string()], vec![winner.to_string()]));
        // a change made here after one from a computer whose clock runs ahead is still the later one everywhere
        a.db.with(|x| Ok(x.execute_batch("update outbox set ts = ts + 3600000 where key = 'session/work/s1'; update tag_times set ts = ts + 3600000 where key = 'work/s1';")?)).unwrap();
        a.db.tag_set("session", "work/s1", &["ahead".into()]).unwrap();
        sync();
        b.db.tag_set("session", "work/s1", &["after".into()]).unwrap();
        sync();
        assert_eq!((tags(&a, "session", "work/s1"), tags(&b, "session", "work/s1")), (vec!["after".to_string()], vec!["after".to_string()]));
    }

    #[test]
    fn what_runs_on_another_computer_goes_by_when_its_presence_came_not_by_its_clock() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (mut a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        // A's presence is written below, as its own clock would stamp it: `off` away from B's
        a.settings.sync_presence = false;
        let _k = keys(&[&a, &b]);
        round(&a).unwrap();
        let says = |off: i64, session: &str| std::fs::write(shared.join("devices").join(&a.settings.device_id).join("presence.json"), json!({"at": now_ms() + off, "running": [{"session_id": session}]}).to_string()).unwrap();
        let running = |at: i64| open_elsewhere(&peers(&b).unwrap(), at).into_iter().collect::<Vec<_>>();
        // written an hour before B first looks: not news
        says(-3_600_000, "s1");
        round(&b).unwrap();
        assert_eq!(running(now_ms()), Vec::<String>::new());
        // ten minutes behind, and heard a moment after B last looked: busy
        says(-600_000, "s2");
        round(&b).unwrap();
        assert_eq!(running(now_ms()), ["s2"]);
        // an hour ahead: busy now, and no longer six minutes after its last word, however often B looks
        says(3_600_000, "s3");
        round(&b).unwrap();
        assert_eq!(running(now_ms()), ["s3"]);
        round(&b).unwrap();
        assert_eq!(running(now_ms() + 360_000), Vec::<String>::new(), "it stopped: its clock does not keep it busy");
    }

    #[test]
    fn this_computers_old_chunks_are_joined_and_a_reader_that_holds_some_takes_the_rest() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        let me = &a.settings.device_id;
        let id = identity::load(&a).unwrap();
        let chunks = || store::manifest(&a, me).unwrap()["chunks"].as_array().unwrap().clone();
        cut_each(&a, &id, 1..=5);
        round(&a).unwrap();
        round(&b).unwrap();
        assert_eq!((chunks().len(), count(&b, "select count(*) from usage")), (5, 5), "B holds the first five small chunks");
        let all = 2 * SMALL_KEPT + 5;
        cut_each(&a, &id, 6..=all as i64 - 1);
        assert_eq!(chunks().len(), all - 1);
        // the publish of one more row joins the old ones
        a.db.insert_usage(&[row("claude:last", 9_000)], &Prices::new()).unwrap();
        publish(&a).unwrap();
        let list = chunks();
        assert!(list.len() <= SMALL_KEPT + 5, "{} files for {all} chunks", list.len());
        assert_eq!((list[0]["from"].as_i64(), list[0]["file"].as_str()), (Some(1), Some(format!("{}-1-{}.jsonl", a.settings.incarnation, list[0]["to"]).as_str())));
        assert!(list[0]["to"].as_i64().unwrap() > 5 && list[0]["bytes"].as_u64().unwrap() <= CHUNK_BYTES as u64, "the joined file starts before B's cursor and ends after it: {}", list[0]);
        assert_eq!(list.last().unwrap()["to"], all as i64);
        let files = |dir: PathBuf| std::fs::read_dir(dir.join("journal")).unwrap().count();
        assert_eq!(files(store::dir(&a, me)), list.len(), "the small files it replaced are gone");
        // the folder follows; B takes what it lacks of the joined file, signed by A like any chunk; C reads it whole
        round(&a).unwrap();
        assert_eq!(files(shared.join("devices").join(me)), list.len());
        let c = computer(t.path(), "C", &shared);
        let _kc = keys(&[&c]);
        for x in [&b, &c] {
            let st = round(x).unwrap();
            assert_eq!(count(x, "select count(*) from usage"), all as i64, "{st}");
            assert_eq!(st["peers"].as_array().unwrap().iter().find(|p| p["id"] == me.as_str()).map(|p| (p["applied_seq"].as_i64(), &p["gap"])), Some((Some(all as i64), &Value::Null)));
        }
    }

    #[test]
    fn a_join_gives_way_to_a_publisher_that_changed_the_list_meanwhile_and_a_listed_file_that_is_gone_is_cut_again() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        let (me, id) = (&a.settings.device_id, identity::load(&a).unwrap());
        let tick = |i: usize| { a.db.insert_usage(&[row(&format!("claude:{i}"), 1_000 + i as i64)], &Prices::new()).unwrap(); publish(&a).unwrap(); };
        let sign = |from: i64, to: i64, sha: &str| id.sign(identity::chunk_message(&a.settings.incarnation, from, to, sha).as_bytes());
        let list = || store::manifest(&a, me).unwrap()["chunks"].as_array().unwrap().iter().map(|c| (c["from"].as_i64().unwrap(), c["to"].as_i64().unwrap())).collect::<Vec<_>>();
        let whole = || store::manifest(&a, me).unwrap()["chunks"].as_array().unwrap().iter().all(|c| store::chunk(&a, me, c["file"].as_str().unwrap()).map(|b| sha256_hex(&b) == c["sha256"].as_str().unwrap()).unwrap_or(false));
        (1..=6).for_each(tick);
        let one = store::manifest(&a, me).unwrap()["chunks"][0]["bytes"].as_u64().unwrap() as usize;
        // one run a call, however many could be joined: the lock a publisher holds meanwhile stays short
        store::join_old(&a, 2, 2 * one, &sign).unwrap();
        assert_eq!(list(), [(1, 2), (3, 3), (4, 4), (5, 5), (6, 6)]);
        // T1 has read the list and the files of its run when T2 publishes a chunk and joins a run of its own
        let met = std::cell::Cell::new(false);
        store::join_old(&a, 2, CHUNK_BYTES, &|from, to, sha| {
            if !met.replace(true) {
                tick(7);
                store::join_old(&a, 2, CHUNK_BYTES, &sign).unwrap();
                assert_eq!(list(), [(1, 5), (6, 6), (7, 7)], "T2's join");
            }
            sign(from, to, sha)
        }).unwrap();
        assert!(met.get());
        assert_eq!(list(), [(1, 5), (6, 6), (7, 7)], "T1 wrote nothing from the list it read before: T2's chunk is listed");
        assert!(whole(), "and every listed file is there");
        assert_eq!(std::fs::read_dir(store::dir(&a, me).join("journal")).unwrap().count(), 3, "no file but the listed ones");
        // a listed file that is gone is cut again from the outbox at the next publish, with the same bytes
        let first = store::manifest(&a, me).unwrap()["chunks"][0].clone();
        std::fs::remove_file(store::dir(&a, me).join("journal").join(first["file"].as_str().unwrap())).unwrap();
        tick(8);
        assert!(whole());
        assert_eq!(store::manifest(&a, me).unwrap()["chunks"][0], first, "the same entries, so the same hash and signature");
        // and when the outbox no longer holds its entries it leaves the list: a reader says what is missing and goes on
        std::fs::remove_file(store::dir(&a, me).join("journal").join(first["file"].as_str().unwrap())).unwrap();
        a.db.with(|c| Ok(c.execute("delete from outbox where seq = 3", [])?)).unwrap();
        tick(9);
        assert_eq!(list(), [(6, 6), (7, 7), (8, 8), (9, 9)]);
        round(&a).unwrap();
        let st = round(&b).unwrap();
        // the row whose entry left the outbox is journaled again by A's backfill, as entry 10
        assert_eq!(count(&b, "select count(*) from usage"), 5, "{st}");
        assert_eq!((st["peers"][0]["applied_seq"].as_i64(), st["peers"][0]["gap"]["from"].as_i64(), st["peers"][0]["gap"]["to"].as_i64()), (Some(10), Some(1), Some(5)), "{st}");
    }

    #[test]
    fn threads_that_add_join_and_mend_at_once_leave_a_whole_list() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let a = computer(t.path(), "A", &shared);
        let _k = keys(&[&a]);
        const N: i64 = 120;
        a.db.insert_usage(&(1..=N).map(|i| row(&format!("claude:{i}"), 1_000 + i)).collect::<Vec<_>>(), &Prices::new()).unwrap();
        let (me, inc, id) = (&a.settings.device_id, &a.settings.incarnation, identity::load(&a).unwrap());
        let sign = |from: i64, to: i64, sha: &str| id.sign(identity::chunk_message(inc, from, to, sha).as_bytes());
        let cut = |from: i64, to: i64| outbox(&a, from - 1, to).ok().filter(|es| es.len() as i64 == to - from + 1).map(|es| es.iter().map(line).collect::<String>().into_bytes());
        let (one, done) = (cut(1, 1).unwrap().len(), std::sync::atomic::AtomicUsize::new(0));
        std::thread::scope(|s| {
            // two publishers, each cutting a chunk per entry of its half, with a breath between two: a join gives
            // way whenever the list changed under it
            for half in 0..2 {
                let (a, cut, sign, done) = (&a, &cut, &sign, &done);
                s.spawn(move || {
                    for i in (1..=N).filter(|i| i % 2 == half) {
                        std::thread::sleep(std::time::Duration::from_millis(30));
                        let bytes = cut(i, i).unwrap();
                        let sha = sha256_hex(&bytes);
                        store::put_chunk(a, me, inc, &json!({"file": format!("{inc}-{i}-{i}.jsonl"), "from": i, "to": i, "sha256": sha, "sig": sign(i, i, &sha), "bytes": bytes.len()}), &bytes).unwrap();
                    }
                    done.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                });
            }
            // a third joins and mends all the while, as the publish of another process does
            s.spawn(|| {
                while done.load(std::sync::atomic::Ordering::SeqCst) < 2 {
                    store::join_old(&a, 2, 6 * one, &sign).unwrap();
                    store::mend(&a, &cut, &sign).unwrap();
                }
            });
        });
        // on a machine where every join gave way to the writers, one more now that they rest: whether a join won
        // the race meanwhile is a matter of timing, what the list must hold is not
        store::join_old(&a, 2, 6 * one, &sign).unwrap();
        let man = store::manifest(&a, me).unwrap();
        let (mut cur, mut lines) = (0, vec![]);
        for c in man["chunks"].as_array().unwrap() {
            assert_eq!(c["from"], cur + 1, "the list goes on without a hole or a chunk twice: {}", man["chunks"]);
            let bytes = store::chunk(&a, me, c["file"].as_str().unwrap()).expect("every listed file is there");
            assert_eq!(sha256_hex(&bytes), c["sha256"].as_str().unwrap(), "with the listed hash");
            lines.extend(String::from_utf8(bytes).unwrap().lines().map(String::from));
            cur = c["to"].as_i64().unwrap();
        }
        assert_eq!((cur, man["last_seq"].as_i64()), (N, Some(N)));
        assert!(man["chunks"].as_array().unwrap().len() < N as usize, "and chunks were joined: {}", man["chunks"].as_array().unwrap().len());
        assert_eq!(lines, outbox(&a, 0, i64::MAX).unwrap().iter().map(|e| line(e).trim_end().to_string()).collect::<Vec<_>>(), "no entry lost against the outbox");
    }

    #[test]
    fn this_computers_list_is_not_started_over_when_it_cannot_be_read() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let a = computer(t.path(), "A", &shared);
        let _k = keys(&[&a]);
        let tick = |i: usize| { a.db.insert_usage(&[row(&format!("claude:{i}"), 1_000 + i as i64)], &Prices::new()).unwrap(); publish(&a) };
        let me = &a.settings.device_id;
        tick(1).unwrap();
        tick(2).unwrap();
        let (list, files) = (store::dir(&a, me).join("manifest.json"), || std::fs::read_dir(store::dir(&a, me).join("journal")).unwrap().count());
        // the list cannot be read (a folder stands where it was, as a lock or a disk error would answer)
        let kept = std::fs::read(&list).unwrap();
        std::fs::remove_file(&list).unwrap();
        std::fs::create_dir(&list).unwrap();
        let e = tick(3).unwrap_err();
        assert!(format!("{e:#}").contains("could not be read"), "{e:#}");
        assert_eq!(files(), 2, "nothing was written, and no chunk was removed");
        // readable again: the entry that waited in the outbox goes out, after the two that were there
        std::fs::remove_dir(&list).unwrap();
        std::fs::write(&list, &kept).unwrap();
        publish(&a).unwrap();
        let chunks: Vec<(i64, i64)> = store::manifest(&a, me).unwrap()["chunks"].as_array().unwrap().iter().map(|c| (c["from"].as_i64().unwrap(), c["to"].as_i64().unwrap())).collect();
        assert_eq!(chunks, [(1, 1), (2, 2), (3, 3)]);
        // a list that reads but is not one starts over, and the same publish cuts the whole outbox again
        std::fs::write(&list, b"not a list").unwrap();
        tick(4).unwrap();
        let man = store::manifest(&a, me).unwrap();
        assert_eq!((man["chunks"][0]["from"].as_i64(), man["last_seq"].as_i64(), files()), (Some(1), Some(4), 1), "{man}");
    }

    #[test]
    fn a_publisher_that_could_not_take_the_lock_adds_its_chunk_and_joins_nothing() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let a = computer(t.path(), "A", &shared);
        let _k = keys(&[&a]);
        let tick = |i: usize| { a.db.insert_usage(&[row(&format!("claude:t{i}"), 1_000 + i as i64)], &Prices::new()).unwrap(); publish(&a).unwrap(); };
        let chunks = || store::manifest(&a, &a.settings.device_id).unwrap()["chunks"].as_array().unwrap().len();
        cut_each(&a, &identity::load(&a).unwrap(), 1..=2 * SMALL_KEPT as i64);
        assert_eq!(chunks(), 2 * SMALL_KEPT, "one more and the old ones are joined");
        // another publisher holds the lock for longer than this one waits
        let (names, (taken, told), (done, wait)) = ([format!("journal-{}", a.settings.device_id), format!("journal-list-{}", a.settings.device_id)], std::sync::mpsc::channel::<()>(), std::sync::mpsc::channel::<()>());
        let holder = std::thread::spawn(move || {
            let _publishing = crate::util::NamedLock::take(&names[0]);
            taken.send(()).unwrap();
            let _ = wait.recv();
            let _list = crate::util::NamedLock::take(&names[1]);
            taken.send(()).unwrap();
            let _ = wait.recv();
        });
        told.recv().unwrap();
        tick(2 * SMALL_KEPT);
        assert_eq!(chunks(), 2 * SMALL_KEPT + 1, "its chunk is listed, nothing was joined beside the holder");
        // and while the other is at the list itself, this one writes nothing: the entry waits in the outbox
        done.send(()).unwrap();
        told.recv().unwrap();
        a.db.insert_usage(&[row("claude:waits", 1_000)], &Prices::new()).unwrap();
        let e = publish(&a).unwrap_err();
        assert!(format!("{e:#}").contains("held by another publisher"), "{e:#}");
        assert_eq!(chunks(), 2 * SMALL_KEPT + 1);
        done.send(()).unwrap();
        holder.join().unwrap();
        tick(2 * SMALL_KEPT + 1);
        let list = store::manifest(&a, &a.settings.device_id).unwrap();
        assert!(chunks() <= SMALL_KEPT + 3, "with the locks, the join: {}", chunks());
        assert_eq!(list["last_seq"].as_i64(), Some(2 * SMALL_KEPT as i64 + 3), "and the entry that waited went out with the next");
    }

    #[test]
    fn the_catch_up_looks_at_the_usage_rows_added_since_its_last_look() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let a = computer(t.path(), "A", &shared);
        let _k = keys(&[&a]);
        a.db.insert_usage(&[row("claude:1", 1_000), row("claude:2", 2_000)], &Prices::new()).unwrap();
        round(&a).unwrap();
        let mark = || a.db.kv_get("journal:usage_mark").unwrap();
        assert_eq!(mark().as_deref(), Some("2"));
        // rows that reach the database without an entry: a process that still had sync off wrote them
        let quiet = crate::db::Db::open(&a.data.join("hm.db"), &a.settings.device_id, false).unwrap();
        quiet.insert_usage(&[row("claude:3", 3_000)], &Prices::new()).unwrap();
        let journaled = |id: &str| count(&a, &format!("select count(*) from outbox where op = 'usage' and key = '{id}'"));
        let catch_up = || { a.db.kv_set("journal:catchup_at", "0").unwrap(); round(&a).unwrap(); };
        catch_up();
        assert_eq!((journaled("claude:3"), mark().as_deref()), (1, Some("3")), "the new row is caught up, and the mark moves past it");
        // a row before the mark is not looked at again by the catch-up; the backfill still looks at all
        a.db.with(|c| Ok(c.execute("delete from outbox where key in ('claude:1', 'claude:2')", [])?)).unwrap();
        catch_up();
        assert_eq!((journaled("claude:1"), journaled("claude:2")), (0, 0));
        assert_eq!((backfill(&a).unwrap(), journaled("claude:1"), journaled("claude:2")), (2, 1, 1));
        // a row before the mark that becomes this computer's when the database is next opened takes the mark away with its stamp
        a.db.with(|c| Ok(c.execute_batch("delete from outbox where key = 'claude:1'; update usage set device = '' where request_id = 'claude:1';")?)).unwrap();
        let again = Ctx::open_at(&a.data, &a.home).unwrap();
        assert_eq!((count(&again, "select count(*) from usage where device = ''"), again.db.kv_get("journal:usage_mark").unwrap()), (0, None));
        again.db.kv_set("journal:catchup_at", "0").unwrap();
        round(&again).unwrap();
        assert_eq!(journaled("claude:1"), 1, "so the catch-up looks at it");
    }

    #[test]
    fn a_chunk_file_the_list_no_longer_names_is_removed_at_the_next_publish() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let a = computer(t.path(), "A", &shared);
        let _k = keys(&[&a]);
        let tick = |i: usize| { a.db.insert_usage(&[row(&format!("claude:{i}"), 1_000 + i as i64)], &Prices::new()).unwrap(); publish(&a).unwrap(); };
        (1..=2).for_each(tick);
        // as a join leaves them when it is stopped after its list was written and before the small files went
        let dir = store::dir(&a, &a.settings.device_id).join("journal");
        let (left, young) = (dir.join(format!("{}-0-0.jsonl", a.settings.incarnation)), dir.join(format!("{}-9-9.jsonl", a.settings.incarnation)));
        std::fs::write(&left, b"{}\n").unwrap();
        std::fs::File::options().write(true).open(&left).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(600)).unwrap();
        // one written a moment ago may be another publisher's, whose list is not written yet
        std::fs::write(&young, b"{}\n").unwrap();
        std::fs::write(dir.join("notes.txt"), b"not a chunk").unwrap();
        tick(3);
        assert!(!left.exists() && young.exists(), "the chunk file no list names is gone once it is old, and not before");
        std::fs::remove_file(&young).unwrap();
        let names: Vec<String> = { let mut v: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
        let listed: Vec<String> = store::manifest(&a, &a.settings.device_id).unwrap()["chunks"].as_array().unwrap().iter().map(|c| c["file"].as_str().unwrap().to_string()).collect();
        assert_eq!(names.iter().filter(|n| n.ends_with(".jsonl")).cloned().collect::<Vec<_>>(), { let mut l = listed.clone(); l.sort(); l }, "the listed ones stay");
        assert!(names.contains(&"notes.txt".to_string()), "and what is not a chunk file is left alone");
    }

    /// A source that only says what runs on one computer: `(id, presence, live)`.
    struct Says(&'static str, Value, bool);
    impl Source for Says {
        fn manifest(&self, _: &str, _: &str, _: i64) -> Result<Option<Value>> { Ok(None) }
        fn read(&self, _: &str, _: &str) -> Result<Vec<u8>> { bail!("no chunks") }
        fn presence(&self) -> Result<Vec<(String, Value)>> { Ok(vec![(self.0.to_string(), self.1.clone())]) }
        fn live(&self) -> bool { self.2 }
    }

    #[test]
    fn a_presence_asked_for_live_is_taken_after_the_other_clock_was_set_back_and_an_older_stored_copy_is_not() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap();
        ctx.db.with(|c| Ok(c.execute("insert into peers(device_id, name) values('peer-1', 'P')", [])?)).unwrap();
        let says = |off: i64, session: &str, live: bool| take_presence(&ctx, &Says("peer-1", json!({"at": now_ms() + off, "running": [{"session_id": session}]}), live)).unwrap();
        let running = |at: i64| open_elsewhere(&peers(&ctx).unwrap(), at).into_iter().collect::<Vec<_>>();
        // asked of the computer itself, whose clock is an hour ahead
        says(3_600_000, "s1", true);
        assert_eq!(running(now_ms()), ["s1"]);
        // its clock is set right, an hour back: what it says now replaces what is held, and counts from now
        says(0, "s2", true);
        assert_eq!((running(now_ms()), running(now_ms() + 360_000)), (vec!["s2".to_string()], vec![]));
        // the folder's or the hub's copy from before that is older by the computer's own clock: not taken
        says(-60_000, "s3", false);
        assert_eq!(running(now_ms()), ["s2"]);
        // a later one is
        says(1_000, "s4", false);
        assert_eq!(running(now_ms()), ["s4"]);
    }

    #[test]
    fn a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        a.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
        round(&a).unwrap();
        let dir = shared.join("devices").join(&a.settings.device_id);
        let mut man = crate::util::read_json(&dir.join("manifest.json")).unwrap();
        let good = man["chunks"][0]["sha256"].clone();
        man["chunks"][0]["sha256"] = json!("0000");
        crate::util::write_atomic(&dir.join("manifest.json"), man.to_string().as_bytes()).unwrap();
        let st = round(&b).unwrap();
        assert_eq!(st["error"], Value::Null, "a bad chunk is not an error, it is retried: {st}");
        assert_eq!(count(&b, "select count(*) from usage"), 0);
        assert_eq!(st["peers"][0]["applied_seq"], 0);
        man["chunks"][0]["sha256"] = good;
        crate::util::write_atomic(&dir.join("manifest.json"), man.to_string().as_bytes()).unwrap();
        round(&b).unwrap();
        assert_eq!(count(&b, "select count(*) from usage"), 1);
        round(&b).unwrap();
        assert_eq!(count(&b, "select count(*) from usage"), 1);
    }

    #[test]
    fn backfill_writes_what_was_there_before_sync_once() {
        let t = tempfile::tempdir().unwrap();
        // sync off: rows are stored, nothing is journaled
        let ctx = Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap();
        assert!(!ctx.db.journal);
        ctx.db.insert_usage(&[row("claude:1", 1_000), row("claude:2", 2_000)], &Prices::new()).unwrap();
        ctx.db.tag_set("session", "work/s1", &["x".into(), "y".into()]).unwrap();
        ctx.db.quota_point("work", "week", 10.0, None, 1_000).unwrap();
        ctx.db.quota_point("work", "week", 12.0, None, 2_000).unwrap();
        assert_eq!(count(&ctx, "select count(*) from outbox"), 0);
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let ctx = computer(t.path(), "A", &shared);
        let _k = keys(&[&ctx]);
        ctx.db.insert_usage(&[row("claude:3", 3_000)], &Prices::new()).unwrap();
        assert_eq!(count(&ctx, "select count(*) from outbox"), 1, "sync on: the new row is journaled as it comes");
        assert_eq!(backfill(&ctx).unwrap(), 5, "two usage rows, one tag list, two readings");
        assert_eq!(count(&ctx, "select count(*) from outbox"), 6);
        assert_eq!(backfill(&ctx).unwrap(), 0);
        let tags: String = ctx.db.with(|c| Ok(c.query_row("select data from outbox where op='tag'", [], |r| r.get(0))?)).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&tags).unwrap()["tags"], json!(["x", "y"]));
    }

    #[test]
    fn a_limit_reading_goes_round_the_computers_once() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        let readings = |c: &Ctx| count(c, "select count(*) from quota_hist where tier = 'week'");
        // the account a reading was taken for goes with it to the other computer
        a.db.quota_point_of("work", "session", 10.0, Some(9_000), 500, Some("me@work.com")).unwrap();
        round(&a).unwrap();
        round(&b).unwrap();
        assert_eq!(count(&b, "select count(*) from quota_hist where tier = 'session' and account = 'me@work.com'"), 1);
        // the same account on both: each keeps offering its own cached reading on every page open
        a.db.quota_point("work", "week", 40.0, Some(9_000), 1_000).unwrap();
        b.db.quota_point("work", "week", 50.0, Some(9_000), 2_000).unwrap();
        for _ in 0..3 {
            round(&a).unwrap();
            round(&b).unwrap();
            a.db.quota_point("work", "week", 40.0, Some(9_000), 1_000).unwrap();
            b.db.quota_point("work", "week", 50.0, Some(9_000), 2_000).unwrap();
            // the ten-minute catch-up is due each time
            a.db.kv_set("journal:catchup_at", "0").unwrap();
            b.db.kv_set("journal:catchup_at", "0").unwrap();
        }
        assert_eq!((readings(&a), readings(&b)), (2, 2), "each computer holds the two readings, once");
        let outbox = |c: &Ctx| count(c, "select count(*) from outbox where op = 'quota' and key like '%/week'");
        assert_eq!((outbox(&a), outbox(&b)), (1, 1), "each journals its own reading only");
        // a new reading is still a new point, and one back to an earlier value too
        a.db.quota_point("work", "week", 60.0, Some(9_000), 3_000).unwrap();
        a.db.quota_point("work", "week", 40.0, Some(9_000), 4_000).unwrap();
        assert_eq!(readings(&a), 4);
    }

    #[test]
    fn a_quota_login_backfill_matches_the_original_device_and_reset_window() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        a.db.quota_point("work", "week", 58.0, Some(9_000), 1_000).unwrap();
        b.db.quota_point_of("work", "week", 58.0, Some(20_000), 10_000, Some("other@example.com")).unwrap();
        round(&b).unwrap();
        round(&a).unwrap();
        round(&b).unwrap();

        a.db.quota_point_of("work", "week", 58.0, Some(20_000), 10_000, Some("me@example.com")).unwrap();
        a.db.quota_point_of("work", "week", 58.0, Some(20_000), 1_000, Some("me@example.com")).unwrap();
        assert_eq!(count(&a, "select count(*) from quota_hist where ts=1000 and resets_at=9000 and account is null"), 1);
        let outbox = |c: &Ctx| count(c, "select count(*) from outbox where op='quota' and json_extract(data,'$.account')='me@example.com'");
        assert_eq!(outbox(&a), 1, "the sample with a distinct reset time was inserted");

        for _ in 0..2 { a.db.quota_point_of("work", "week", 58.0, Some(9_000), 1_000, Some("me@example.com")).unwrap(); }
        a.db.quota_point_of("work", "week", 58.0, Some(9_000), 1_000, Some("someone-else@example.com")).unwrap();
        round(&a).unwrap();
        round(&b).unwrap();
        for c in [&a, &b] {
            assert_eq!(count(c, "select count(*) from quota_hist where ts=1000 and resets_at=9000 and account='me@example.com'"), 1);
        }
        assert_eq!(outbox(&a), 2, "the existing sample's login was sent once");
    }

    #[test]
    fn an_idle_accounts_old_reading_is_stored_once_while_the_others_move_on() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap();
        let (now, day) = (now_ms(), 86_400_000);
        let old = now - 61 * day;
        let n = |sql: &str| count(&ctx, sql);
        // what a page open does for the idle account, with the other account's readings coming in between
        for i in 0..4 {
            ctx.db.quota_point("idle", "week", 40.0, None, old).unwrap();
            ctx.db.quota_point("busy", "week", i as f64, None, now + i).unwrap();
        }
        assert_eq!(n("select count(*) from quota_hist where profile = 'idle'"), 1, "kept, not dropped and stored again");
        // the same account read elsewhere long since: this computer's stale reading is not news to anyone
        ctx.db.quota_point("idle", "week", 90.0, None, now).unwrap();
        ctx.db.quota_point("idle", "week", 40.0, None, old).unwrap();
        ctx.db.quota_point("idle", "week", 41.0, None, old - day).unwrap();
        assert_eq!(ctx.db.quota_points("idle", "week", 0).unwrap().len(), 1, "only the newest is left of that limit: {:?}", ctx.db.quota_points("idle", "week", 0).unwrap());
    }

    #[test]
    fn an_account_read_later_on_another_computer_shows_that_reading() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap();
        let tier = |id: &str, used: f64| crate::model::QuotaTier { id: id.into(), label: "Week here".into(), used, resets_at: Some(9_000) };
        let here = crate::model::Quota { tiers: vec![tier("week", 0.0)], fetched_at: Some(1_000), source: "codex".into(), ..Default::default() };
        let me = Some("me@work.com");
        let ours = |c: &rusqlite::Connection, used: f64, at: i64, account: Option<&str>| crate::db::quota_point_in(c, "work", "week", used, Some(9_500), at, Some("other"), account);
        // nothing newer anywhere: this computer's own reading
        assert_eq!(crate::service::newer_elsewhere(&ctx, "work", me, Some(here.clone())).unwrap().source, "codex");
        // the same profile name on the other computer, signed in to another account: its limits are not this one's
        ctx.db.with(|c| Ok(ours(c, 13.0, 2_500, Some("someone@else.com"))?)).unwrap();
        // and a reading from a version that did not say whose it was: not taken either
        ctx.db.with(|c| Ok(ours(c, 14.0, 2_600, None)?)).unwrap();
        assert_eq!(crate::service::newer_elsewhere(&ctx, "work", me, Some(here.clone())).unwrap().source, "codex", "another account's limits never show here");
        // the other computer read this account later (the email in any case)
        ctx.db.with(|c| Ok(ours(c, 66.0, 2_000, Some("Me@Work.com"))?)).unwrap();
        let q = crate::service::newer_elsewhere(&ctx, "work", me, Some(here.clone())).unwrap();
        assert_eq!((q.tiers[0].used, q.tiers[0].resets_at, q.fetched_at, q.tiers[0].label.as_str()), (66.0, Some(9_500), Some(2_000), "Week here"), "its numbers, this computer's label");
        // a computer that never read it locally still shows it
        assert_eq!(crate::service::newer_elsewhere(&ctx, "work", me, None).unwrap().tiers[0].label, "Week");
        // without knowing which login this is, nothing from elsewhere
        assert_eq!(crate::service::newer_elsewhere(&ctx, "work", None, Some(here.clone())).unwrap().source, "codex");
        // read again here, later: this computer's reading again
        let later = crate::model::Quota { fetched_at: Some(3_000), ..here };
        assert_eq!(crate::service::newer_elsewhere(&ctx, "work", me, Some(later)).unwrap().fetched_at, Some(3_000));
    }

    #[test]
    fn turning_sync_off_and_on_publishes_this_computers_readings_only() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        a.db.quota_point("work", "week", 40.0, None, 1_000).unwrap();
        round(&a).unwrap();
        round(&b).unwrap();
        b.db.quota_point("work", "week", 50.0, None, 2_000).unwrap();
        assert_eq!(count(&b, "select count(*) from quota_hist"), 2, "A's reading merged, and B's own");
        b.db.with(|c| Ok(c.execute("delete from outbox", [])?)).unwrap();
        assert_eq!(backfill(&b).unwrap(), 1, "B's own reading, not A's");
        let at: String = b.db.with(|c| Ok(c.query_row("select data from outbox where op = 'quota'", [], |r| r.get(0))?)).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&at).unwrap()["at"], 2_000);
    }

    #[test]
    fn a_name_with_a_path_in_it_is_no_computers_id() {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap();
        let evil = "..\\..\\evil";
        let id = identity::load(&ctx).unwrap();
        let mut rec = json!({"id": evil, "name": "x"});
        id.sign_record(&mut rec);
        assert!(identity::record_ok(&rec), "signed by the key it carries");
        assert!(!learn_device(&ctx, evil, &rec).unwrap());
        assert!(apply_manifest(&ctx, evil, &json!({"incarnation": "i", "chunks": []}), &|_| Ok(vec![])).is_err());
        assert!(!t.path().join("evil").exists() && !t.path().join("A").join("evil").exists());
        assert!(!store::dir(&ctx, evil).starts_with(t.path().join("evil")) && store::dir(&ctx, evil).starts_with(ctx.data.join("journal-cache")), "and the store stays in its folder");
        let _ = crate::secrets::delete(&identity::target(&ctx.settings.device_id));
    }

    #[test]
    fn readings_copied_many_times_are_kept_once_at_the_next_start() {
        let t = tempfile::tempdir().unwrap();
        let (data, home) = (t.path().join("A"), t.path().join("home"));
        let ctx = Ctx::open_at(&data, &home).unwrap();
        ctx.db.with(|c| {
            c.execute_batch("insert into quota_hist(ts, profile, tier, used, resets_at) values(1000, 'work', 'week', 40.0, 9000), (1000, 'work', 'week', 40.0, 9000), (2000, 'work', 'week', 50.0, 9000),
                (1000, 'work', 'week', 40.0, 9000), (1000, 'home', 'week', 40.0, 9000); delete from kv where k = 'migrated:quota-once';")?;
            Ok(())
        }).unwrap();
        drop(ctx);
        let ctx = Ctx::open_at(&data, &home).unwrap();
        assert_eq!(ctx.db.quota_points("work", "week", 0).unwrap(), vec![(1000, 40.0, Some(9000)), (2000, 50.0, Some(9000))]);
        assert_eq!(ctx.db.quota_points("home", "week", 0).unwrap().len(), 1);
    }

    #[test]
    fn a_database_from_before_gets_its_columns_and_this_computers_stamp() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("A");
        std::fs::create_dir_all(&data).unwrap();
        {
            let c = Connection::open(data.join("hm.db")).unwrap();
            c.execute_batch("create table usage(request_id text primary key, profile text not null, harness text not null, ts integer not null,
                day text not null, model text not null, project text not null, session_id text not null,
                input integer not null, output integer not null, cache_read integer not null, cache_write integer not null, ttft_ms integer, gen_ms integer);
                create table sessions(key text primary key, profile text not null, harness text not null, path text not null, mtime integer not null, len integer not null, json text not null);
                create table kv(k text primary key, v text not null);
                insert into kv values('migrated:session-failed', '1');
                insert into usage values('claude:old', 'work', 'claude', 1000, '2026-01-01', 'm', 'C:\\p', 's', 1, 1, 0, 0, null, null);
                insert into sessions values('claude|work|C:\\p\\s.jsonl', 'work', 'claude', 'C:\\p\\s.jsonl', 1, 1, '{}');").unwrap();
        }
        let ctx = Ctx::open_at(&data, &t.path().join("home")).unwrap();
        assert!(!ctx.settings.device_id.is_empty() && !ctx.settings.incarnation.is_empty() && !ctx.settings.device_name.is_empty());
        let (dev, cost): (String, Option<f64>) = ctx.db.with(|c| Ok(c.query_row("select device, cost_usd from usage", [], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
        assert_eq!(dev, ctx.settings.device_id);
        assert_eq!(cost, None);
        assert_eq!(count(&ctx, "select count(*) from sessions where device <> ''"), 1);
        // the ids stay the same when opened again
        let again = Ctx::open_at(&data, &t.path().join("home")).unwrap();
        assert_eq!((again.settings.device_id, again.settings.incarnation), (ctx.settings.device_id.clone(), ctx.settings.incarnation.clone()));
        // old rows priced once a table is known
        let prices: Prices = [("m".to_string(), crate::pricing::Price { input: 1.0, output: 1.0, cache_read: 1.0, cache_write: 1.0 })].into_iter().collect();
        assert_eq!(ctx.db.price_unpriced(&prices).unwrap(), 1);
        assert_eq!(ctx.db.price_unpriced(&prices).unwrap(), 0);
    }

    #[test]
    fn two_processes_that_add_the_same_columns_at_once_both_open_the_database() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("A");
        std::fs::create_dir_all(&data).unwrap();
        // the peers table as 1.11 left it, seen by two processes before either changed it
        let old = "create table peers(device_id text primary key, name text, os text, app_version text, incarnation text, last_seen integer, last_seq integer, applied_seq integer, roots text, transport text, presence text,
            address text, last_error text, port integer, cert_pem text, pubkey text, paired_at integer, last_pull integer, path text, connected integer, relayed_by text);";
        let (first, second) = (Connection::open(data.join("hm.db")).unwrap(), Connection::open(data.join("hm.db")).unwrap());
        first.execute_batch(old).unwrap();
        let missing = |c: &Connection, col: &str| !c.prepare("select 1 from pragma_table_info('peers') where name = ?").unwrap().exists([col]).unwrap();
        let new = ["gap", "presence_seen", "presence_checked", "last_good"];
        assert!(new.iter().all(|col| missing(&first, col) && missing(&second, col)), "both looked, and both found them missing");
        for c in [&first, &second] {
            for col in new { crate::db::add_column(c, "peers", col, "text").unwrap(); }
        }
        assert!(new.iter().all(|col| !missing(&second, col)));
        assert!(crate::db::add_column(&first, "nowhere", "gap", "text").is_err(), "any other failure is still one");
        drop((first, second));
        let ctx = Ctx::open_at(&data, &t.path().join("home")).unwrap();
        assert!(peers(&ctx).unwrap().is_empty());
    }

    #[test]
    fn a_merged_session_and_its_tombstone() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        let m = SessionMeta { harness: "codex".into(), profile: "work".into(), id: "abc".into(), title: "fix the build".into(), cwd: "C:\\p".into(), started_at: 1, last_active_at: 5,
            project_key: "github.com/o/r".into(), project_name: "r".into(), source_path: "C:\\p\\abc.jsonl".into(), ..Default::default() };
        a.db.journal_session(&m).unwrap();
        a.db.journal_session(&m).unwrap();
        assert_eq!(count(&a, "select count(*) from outbox"), 1, "the same session again is not journaled twice");
        round(&a).unwrap();
        round(&b).unwrap();
        let remote = b.db.remote_sessions().unwrap();
        assert_eq!(remote.len(), 1);
        assert_eq!((remote[0].0.as_str(), remote[0].1.title.as_str(), remote[0].1.project_key.as_str()), (a.settings.device_id.as_str(), "fix the build", "github.com/o/r"));
        let list = crate::service::sessions(&b, &crate::service::SessionFilter::default()).unwrap();
        assert_eq!((list.len(), list[0].device_name.as_str(), list[0].open_elsewhere), (1, "A", false));
        let live = crate::service::SessionFilter { open: Some(true), ..Default::default() };
        assert!(crate::service::sessions(&b, &live).unwrap().is_empty());
        // A's presence names it: B's Live now lists it
        let p = json!({"at": crate::util::now_ms(), "running": [{"session_id": "abc"}]}).to_string();
        b.db.with(|c| Ok(c.execute("update peers set presence = ?1 where device_id = ?2", rusqlite::params![p, a.settings.device_id])?)).unwrap();
        let list = crate::service::sessions(&b, &live).unwrap();
        assert_eq!((list.len(), list[0].open_elsewhere), (1, true));
        assert_eq!(status(&b).unwrap()["peers"][0]["running"].as_array().map(|r| r.len()), Some(1));
        // presence older than five minutes: A's console no longer counts anywhere
        let p = json!({"at": crate::util::now_ms() - 600_000, "running": [{"session_id": "abc"}]}).to_string();
        b.db.with(|c| Ok(c.execute("update peers set presence = ?1, presence_seen = json_extract(?1, '$.at') where device_id = ?2", rusqlite::params![p, a.settings.device_id])?)).unwrap();
        assert!(crate::service::sessions(&b, &live).unwrap().is_empty());
        assert_eq!(status(&b).unwrap()["peers"][0]["running"].as_array().map(|r| r.len()), Some(0));
        assert!(crate::service::sessions(&b, &crate::service::SessionFilter { scope: Some("here".into()), ..Default::default() }).unwrap().is_empty());
        let projects = crate::service::projects(&b, None, None).unwrap();
        assert_eq!((projects.len(), projects[0].here, projects[0].devices[0]["name"].as_str()), (1, false, Some("A")));
        a.db.forget_profile("work").unwrap();
        round(&a).unwrap();
        round(&b).unwrap();
        assert!(b.db.remote_sessions().unwrap().is_empty());
    }

    /// The project each computer files session `id` under.
    fn filed(ctx: &Ctx, id: &str) -> String {
        let f = crate::service::SessionFilter { id: Some(id.into()), ..Default::default() };
        crate::service::sessions(ctx, &f).unwrap().remove(0).project_key
    }

    #[test]
    fn a_session_filed_under_another_project_is_so_on_every_computer_without_moving() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared));
        let _k = keys(&[&a, &b]);
        let m = |key: &str, file: &str| SessionMeta { harness: "claude".into(), profile: "work".into(), id: "s1".into(), last_active_at: 5, project_key: key.into(), project_name: "r".into(), source_path: file.into(), ..Default::default() };
        let sent = || count(&a, "select count(*) from outbox");
        a.db.journal_sessions(&[m("c:\\folder", "f1")]).unwrap();
        round(&a).unwrap();
        round(&b).unwrap();
        assert_eq!(filed(&b, "s1"), "c:\\folder");
        a.db.journal_sessions(&[m("github.com/o/r", "f1")]).unwrap();
        a.db.journal_sessions(&[m("github.com/o/r", "f1")]).unwrap();
        assert_eq!(sent(), 2, "sent once more, and not again");
        // a second file of the same session in another folder does not take turns with the first
        a.db.journal_sessions(&[m("c:\\copy", "f2")]).unwrap();
        assert_eq!(sent(), 2);
        round(&a).unwrap();
        round(&b).unwrap();
        assert_eq!(filed(&b, "s1"), "github.com/o/r");
    }

    #[test]
    fn a_merge_made_on_one_computer_holds_on_all_and_so_does_taking_it_off() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (mut a, b, c) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared), computer(t.path(), "C", &shared));
        let _k = keys(&[&a, &b, &c]);
        let (folder, repo) = ("c:\\codex\\r", "github.com/o/r");
        let m = |id: &str, at: i64| SessionMeta { harness: "claude".into(), profile: "work".into(), id: id.into(), last_active_at: at, project_key: folder.into(), project_name: "r".into(), source_path: id.into(), ..Default::default() };
        a.settings.pinned_projects = vec![folder.into()];
        // C's sessions reach both others
        c.db.journal_sessions(&[m("s1", 5)]).unwrap();
        for x in [&c, &a, &b] { round(x).unwrap(); }
        // A merges the project of sessions that are not its own; B learns of it
        crate::service::alias_project(&a, folder, None, Some(repo.into())).unwrap();
        assert_eq!(filed(&a, "s1"), repo, "at once where it was made");
        assert!(crate::service::projects(&a, None, None).unwrap().iter().any(|p| p.key == repo && p.pinned), "the pin follows");
        assert!(crate::service::alias_project(&a, repo, None, Some(folder.into())).is_err(), "not both ways");
        for x in [&a, &b] { round(x).unwrap(); }
        assert_eq!(filed(&b, "s1"), repo);
        // a session that comes after the merge is filed by it as it arrives
        c.db.journal_sessions(&[m("s2", 6)]).unwrap();
        for x in [&c, &b] { round(x).unwrap(); }
        assert_eq!(filed(&b, "s2"), repo);
        // B takes it off: A follows, though its own list had the merge, and C never brings it back
        std::thread::sleep(std::time::Duration::from_millis(3));
        crate::service::alias_project(&b, folder, None, None).unwrap();
        for x in [&b, &a, &c, &b] { round(x).unwrap(); }
        assert_eq!([&a, &b].map(|x| filed(x, "s1")), [folder, folder]);
        // and nothing more is news
        let (at, _) = (a.registry().unwrap().projects, round(&a).unwrap());
        assert_eq!(at.iter().map(|p| (p.merged_at, p.merge_into.clone())).collect::<Vec<_>>(), a.registry().unwrap().projects.iter().map(|p| (p.merged_at, p.merge_into.clone())).collect::<Vec<_>>());
    }

    #[test]
    fn replaced_session_records_leave_the_journal_and_no_reader_misses_anything() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b, c) = (computer(t.path(), "A", &shared), computer(t.path(), "B", &shared), computer(t.path(), "C", &shared));
        let _k = keys(&[&a, &b, &c]);
        let m = |id: &str, at: i64| SessionMeta { harness: "claude".into(), profile: "work".into(), id: id.into(), last_active_at: at, tokens: at, source_path: id.into(), ..Default::default() };
        let moved = |from: i64, to: i64| for at in from..=to { a.db.journal_sessions(&[m("s1", at)]).unwrap(); if at % 10 == 0 { a.db.journal_sessions(&[m("s2", at)]).unwrap(); } };
        let sent = |x: &Ctx| count(x, "select count(*) from outbox where op = 'session'");
        let at = |x: &Ctx, id: &str| count(x, &format!("select json_extract(json, '$.last_active_at') from sessions where key = 'claude/work/{id}'"));
        let whole = |x: &Ctx, what: &str| {
            assert_eq!((at(x, "s1"), at(x, "s2")), (at(&a, "s1"), at(&a, "s2")), "{what}");
            assert_eq!(count(x, "select count(*) from peers where gap is not null"), 0, "{what}: nothing is said to be missing");
        };
        // B follows from the start, and is half way when the records are taken off
        moved(1, 50);
        round(&a).unwrap(); round(&b).unwrap();
        whole(&b, "the first part");
        moved(51, 100);
        let top = count(&a, "select max(seq) from outbox");
        round(&a).unwrap();
        assert_eq!((sent(&a), count(&a, "select count(*) from outbox_trimmed")), (2, 108), "the last record of each session");
        assert_eq!(count(&a, "select max(seq) from outbox"), top, "the newest number stays");
        round(&b).unwrap();
        whole(&b, "a reader half way");
        // nothing is written again for what was taken off, and nothing is news
        assert_eq!(backfill(&a).unwrap(), 0);
        // a chunk file that is lost, then the whole list, then a new incarnation: all cut again from what is left
        let own = store::dir(&a, &a.settings.device_id);
        let read_anew = |x: &Ctx, what: &str| {
            x.db.with(|d| Ok(d.execute_batch("delete from cursors2; delete from sessions; update peers set gap = null;")?)).unwrap();
            round(x).unwrap();
            whole(x, what);
        };
        for f in std::fs::read_dir(own.join("journal")).unwrap().flatten() { std::fs::remove_file(f.path()).unwrap(); }
        moved(101, 101);
        round(&a).unwrap();
        read_anew(&c, "lost chunk files");
        std::fs::remove_dir_all(&own).unwrap();
        moved(102, 102);
        round(&a).unwrap();
        read_anew(&c, "a lost list");
        read_anew(&b, "a lost list, for one that had read it all");
        crate::ctx::change_settings(&a.data, |s| { s.incarnation = "another".into(); Ok(()) }).unwrap();
        let a2 = Ctx::open_at(&a.data, &a.home).unwrap();
        round(&a2).unwrap();
        read_anew(&c, "a new incarnation");
        // an entry lost in any other way still shows
        a2.db.with(|d| Ok(d.execute("delete from outbox_trimmed where seq = 5", [])?)).unwrap();
        assert!(cut_again(&a2, 1, 50).is_none());
    }

    #[test]
    fn merges_from_a_computer_nobody_vouches_for_change_nothing_and_a_time_far_ahead_is_never_taken() {
        let t = tempfile::tempdir().unwrap();
        let (mut a, mut b) = (Ctx::open_at(&t.path().join("A"), &t.path().join("home")).unwrap(), Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap());
        (a.settings.device_id, b.settings.device_id) = ("dev-a".into(), "dev-b".into());
        let _k = keys(&[&a, &b]);
        crate::sync::hub::ring_make(&a).unwrap();
        crate::sync::hub::ring_enter(&b, &crate::sync::hub::ring_show(&a).unwrap()).unwrap();
        let aliases = || a.registry().unwrap().projects.len();
        // made up by a hub: signed by the key it carries, and by nothing the owner has
        let stranger = identity::load(&b).unwrap();
        let rec = |id: &str, at: i64, merges: Value, proof: Value| { let mut r = json!({"id": id, "name": "PC", "incarnation": "i", "updated_at": at, "merges": merges, "merges_proof": proof}); stranger.sign_record(&mut r); r };
        let m = |at: i64| json!([{"key": "c:\\x", "into": "github.com/o/r", "at": at}]);
        assert!(learn_device(&a, "made-up", &rec("made-up", 1, m(5), Value::Null)).unwrap());
        assert_eq!(aliases(), 0, "no proof");
        // a real computer's proof does not serve another id
        let good = crate::projects::merges_proof(&b, "dev-b", &stranger.pubkey(), &m(5));
        assert!(learn_device(&a, "other", &rec("other", 1, m(5), good.clone())).unwrap());
        assert_eq!(aliases(), 0, "another computer's proof");
        let far = m(i64::MAX);
        learn_device(&a, "dev-b", &rec("dev-b", 1, far.clone(), crate::projects::merges_proof(&b, "dev-b", &stranger.pubkey(), &far))).unwrap();
        assert_eq!(aliases(), 0, "a time far ahead");
        learn_device(&a, "dev-b", &rec("dev-b", 2, m(5), good)).unwrap();
        assert_eq!(a.registry().unwrap().projects[0].merge_into.as_deref(), Some("github.com/o/r"), "the owner's own computer");
        // the record a computer sends proves its own merges, and says the same twice
        let own = |x: &Ctx| { let mut r = crate::sync::folder::device_record(x).unwrap(); r.as_object_mut().map(|o| { o.remove("updated_at"); o.remove("sig") }); r };
        assert!(crate::projects::merges_trusted(&b, "dev-a", &own(&a)));
        assert_eq!(own(&a), own(&a));
    }

    /// What another computer publishes, merged here: `entries` as one chunk of `id`'s journal. No key is known for
    /// it, so nothing is checked against a signature. Returns the sequence applied up to.
    fn merge_from(ctx: &Ctx, id: &str, entries: &[Value]) -> i64 {
        let bytes = entries.iter().map(|e| format!("{e}\n")).collect::<String>().into_bytes();
        let to = entries.last().and_then(|e| e["seq"].as_i64()).unwrap_or(0);
        let man = json!({"incarnation": "i", "chunks": [{"file": format!("i-1-{to}.jsonl"), "from": 1, "to": to, "sha256": sha256_hex(&bytes), "bytes": bytes.len()}]});
        apply_manifest(ctx, id, &man, &|_| Ok(bytes.clone())).unwrap()
    }

    fn entry(seq: i64, op: &str, key: &str, data: Value) -> Value { json!({"seq": seq, "ts": 1, "op": op, "key": key, "data": data}) }

    #[test]
    fn a_record_older_than_the_one_kept_does_not_set_a_computers_name_and_incarnation_back() {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap();
        let id = identity::load(&ctx).unwrap();
        let record = |name: &str, inc: &str, at: i64| { let mut r = json!({"id": "peer-1", "name": name, "incarnation": inc, "updated_at": at}); id.sign_record(&mut r); r };
        let kept = || -> (String, String) { ctx.db.with(|c| Ok(c.query_row("select name, incarnation from peers where device_id='peer-1'", [], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap() };
        assert!(learn_device(&ctx, "peer-1", &record("LAPTOP", "i1", 1_000)).unwrap());
        assert!(learn_device(&ctx, "peer-1", &record("LAPTOP-2", "i2", 2_000)).unwrap());
        // a relay still hands out the first one: it is that computer's, and it changes nothing
        assert!(learn_device(&ctx, "peer-1", &record("LAPTOP", "i1", 1_000)).unwrap());
        assert_eq!(kept(), ("LAPTOP-2".to_string(), "i2".to_string()));
        assert_eq!(store::device(&ctx, "peer-1").unwrap()["updated_at"], 2_000);
        assert!(learn_device(&ctx, "peer-1", &record("LAPTOP-3", "i2", 3_000)).unwrap());
        assert_eq!(kept().0, "LAPTOP-3");
        // written while its clock ran a year ahead: what it says once the clock is right counts
        assert!(learn_device(&ctx, "peer-1", &record("AHEAD", "i2", now_ms() + 365 * 86_400_000)).unwrap());
        assert!(learn_device(&ctx, "peer-1", &record("LAPTOP-4", "i2", now_ms())).unwrap());
        assert_eq!(kept().0, "LAPTOP-4");
        let _ = crate::secrets::delete(&identity::target(&ctx.settings.device_id));
    }

    #[test]
    fn the_status_names_the_computer_whose_journal_is_read_while_it_is_read() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap();
        let reading = || status(&ctx).unwrap()["reading"].clone();
        assert_eq!(reading(), Value::Null);
        let seen = std::cell::RefCell::new(vec![]);
        let man = json!({"incarnation": "i1", "chunks": [{"file": "1-5.jsonl.zst", "from": 1, "to": 5, "sha256": "x"}]});
        // the read fails, as one does when the hub is gone: nothing stays behind
        apply_manifest(&ctx, "peer-1", &man, &|_| { seen.borrow_mut().push(reading()); bail!("gone") }).unwrap();
        assert_eq!((seen.into_inner(), reading()), (vec![json!("peer-1")], Value::Null));
    }

    #[test]
    fn a_list_that_names_a_small_chunk_before_the_joined_one_that_covers_it_has_no_gap() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap();
        ctx.db.with(|c| Ok(c.execute("insert into peers(device_id, name) values('peer-1', 'P')", [])?)).unwrap();
        let usage = |seq: i64| entry(seq, "usage", &format!("claude:{seq}"), serde_json::to_value(row(&format!("claude:{seq}"), 1_000)).unwrap());
        let bytes = |seqs: std::ops::RangeInclusive<i64>| seqs.map(|s| format!("{}\n", usage(s))).collect::<String>().into_bytes();
        let chunk = |from: i64, to: i64| json!({"file": format!("i-{from}-{to}.jsonl"), "from": from, "to": to, "sha256": sha256_hex(&bytes(from..=to)), "bytes": bytes(from..=to).len()});
        // as a relay's store keeps them, by where each ends: the small chunk it took first, then the joined one
        let man = json!({"incarnation": "i", "chunks": [chunk(4, 4), chunk(1, 5)]});
        let read = |file: &str| -> Result<Vec<u8>> { let mut p = file.trim_end_matches(".jsonl").split('-').skip(1).map(|n| n.parse::<i64>().unwrap()); Ok(bytes(p.next().unwrap()..=p.next().unwrap())) };
        assert_eq!(apply_manifest(&ctx, "peer-1", &man, &read).unwrap(), 5);
        assert_eq!(count(&ctx, "select count(*) from usage"), 5, "the joined chunk held what the small one seemed to skip");
        assert_eq!(count(&ctx, "select count(*) from peers where gap is not null"), 0);
    }

    fn session(harness: &str, profile: &str, id: &str, title: &str, at: i64) -> Value {
        serde_json::to_value(SessionMeta { harness: harness.into(), profile: profile.into(), id: id.into(), title: title.into(), last_active_at: at, ..Default::default() }).unwrap()
    }

    fn keys_of(ctx: &Ctx, table: &str) -> Vec<String> {
        ctx.db.with(|c| { crate::transcripts::tables(c)?; Ok(c.prepare(&format!("select key from {table} order by key"))?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?) }).unwrap()
    }

    #[test]
    fn a_session_or_transcript_whose_names_are_not_plain_names_is_not_merged() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap();
        let s = |seq: i64, h: &str, p: &str, id: &str| entry(seq, "session", &format!("{h}/{p}/{id}"), session(h, p, id, "t", 5));
        let tr = |seq: i64, key: &str| entry(seq, "transcript", key, json!({"file": "transcripts/claude/work/s1.jsonl.zst", "bytes": 1, "sha256": "x", "mtime": 1, "source_rel": "projects/p/s1.jsonl"}));
        let long = "a".repeat(200);
        let entries = [
            // a path, an option, a letter outside ASCII, nothing, a drive, a tool this version does not know, a name too long
            s(1, "claude", "work", "..\\..\\evil"), s(2, "claude", "work", "../evil"), s(3, "claude", "work", "--dangerously-skip-permissions"), s(4, "claude", "work", "é"),
            s(5, "claude", "work", ""), s(6, "claude", "..", "s1"), s(7, "claude", "C:work", "s1"), s(8, "nope", "work", "s1"), s(9, "claude", "work", &long), s(10, "claude", "work", ".hidden"),
            // the key names one session, the entry another
            entry(11, "session", "claude/work/s1", session("claude", "work", "..\\evil", "t", 5)),
            tr(12, "claude/work/..\\..\\evil"), tr(13, "claude/../s1"), tr(14, "nope/work/s1"), tr(15, "claude/work/-x"), tr(16, "claude/work"),
            // and the names the tools do give
            s(17, "claude", "work", "0b1c2d3e-aaaa-bbbb-cccc-1234567890ab"), s(18, "opencode", "oc_main", "ses_5f3a.1"), tr(19, "claude/work/s1"),
        ];
        assert_eq!(merge_from(&ctx, "peer-1", &entries), 19);
        assert_eq!(keys_of(&ctx, "sessions"), ["claude/work/0b1c2d3e-aaaa-bbbb-cccc-1234567890ab", "opencode/oc_main/ses_5f3a.1"]);
        assert_eq!(keys_of(&ctx, "transcripts"), ["claude/work/s1"]);
    }

    #[test]
    fn a_file_name_from_another_computer_that_is_not_a_plain_name_is_never_opened() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap();
        // most of them without a slash: a hidden file, an option, a parent folder, a drive, a stream, a device, a name too long
        let long = "a".repeat(200);
        let asked = std::cell::RefCell::new(Vec::<String>::new());
        for name in [".i-1-1.jsonl", "-i-1-1.jsonl", "..", "../up.jsonl", "C:evil.jsonl", "i-1-1.jsonl:stream", "NUL", "nul.jsonl", long.as_str()] {
            let man = json!({"incarnation": "i", "chunks": [{"file": name, "from": 1, "to": 1, "sha256": sha256_hex(b""), "bytes": 0}]});
            assert_eq!(apply_manifest(&ctx, "peer-1", &man, &|f| { asked.borrow_mut().push(f.to_string()); bail!("not read") }).unwrap(), 0, "{name}");
            assert!(store::chunk(&ctx, "peer-1", name).is_err(), "{name}");
            assert!(store::put_chunk(&ctx, "peer-1", "i", &json!({"file": name, "from": 1, "to": 1, "bytes": 0}), b"").is_err(), "{name}");
        }
        assert_eq!(*asked.borrow(), Vec::<String>::new(), "none was asked for");
        assert!(!store::dir(&ctx, "peer-1").join("up.jsonl").exists() && store::manifest(&ctx, "peer-1").is_none(), "and none was kept");
        // a transcript's place in its computer's folder is transcripts/<tool>/<account>/<file>, each a plain name
        let tr = |file: &str| entry(1, "transcript", "claude/work/s1", json!({"file": file, "bytes": 1, "sha256": "x", "mtime": 1, "source_rel": "projects/p/s1.jsonl"}));
        for (i, file) in ["C:evil.zst", "transcripts/claude/work/C:evil.zst", "transcripts/claude/work/s1.jsonl.zst:stream", "transcripts\\claude\\work\\s1.jsonl.zst",
            "transcripts/claude/work/sub/s1.jsonl.zst", "elsewhere/claude/work/s1.jsonl.zst", "transcripts/claude/-work/s1.jsonl.zst"].into_iter().enumerate() {
            assert_eq!(merge_from(&ctx, &format!("peer-{}", i + 2), &[tr(file)]), 1);
        }
        assert_eq!(keys_of(&ctx, "transcripts"), Vec::<String>::new());
        merge_from(&ctx, "peer-9", &[tr("transcripts/claude/work/s1.jsonl.zst")]);
        assert_eq!(keys_of(&ctx, "transcripts"), ["claude/work/s1"]);
    }

    #[test]
    fn the_log_path_of_another_computers_session_never_names_a_server_here() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        for (i, (sent, kept)) in [(r"\\evil\share\s.jsonl", r"evil\share\s.jsonl"), ("//evil/share/s.jsonl", "evil/share/s.jsonl"), (r"\/evil\s.jsonl", r"evil\s.jsonl"), (r"C:\p\s.jsonl", r"C:\p\s.jsonl"), ("/home/me/s.jsonl", "/home/me/s.jsonl")].iter().enumerate() {
            let id = format!("s{i}");
            let mut data = session("claude", "work", &id, "t", 5);
            (data["source_path"], data["archived"]) = (json!(sent), json!(true));
            merge_from(&ctx, "peer-1", &[entry(i as i64 + 1, "session", &format!("claude/work/{id}"), data)]);
            let got = ctx.db.with(|c| Ok(c.query_row("select path, json_extract(json, '$.source_path'), json_extract(json, '$.archived') from sessions where id = ?", [&id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<bool>>(2)?)))?)).unwrap();
            assert_eq!((got.0.as_str(), got.1.as_str(), got.2.unwrap_or(false)), (*kept, *kept, false), "{sent}");
        }
    }

    #[test]
    fn a_change_dated_at_the_end_of_time_does_not_lock_the_item_it_names() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let (child, parent) = ("claude/work/s1", "claude/work/top");
        let late = |seq: i64, op: &str, key: &str, data: Value| json!({"seq": seq, "ts": i64::MAX, "op": op, "key": key, "data": data});
        let entries = [late(1, "link", child, json!({"parent": parent})), late(2, "tag", "session/work/s1", json!({"tags": ["theirs"]}))];
        assert_eq!(merge_from(&ctx, "peer-1", &entries), 2);
        assert_eq!(ctx.db.tags_of("session").unwrap()["work/s1"], ["theirs"]);
        let mine = || {
            ctx.db.tag_set("session", "work/s1", &["mine".into()]).unwrap();
            crate::links::put_yours(&ctx, child, "").unwrap();
            assert_eq!(ctx.db.tags_of("session").unwrap()["work/s1"], ["mine"]);
            ctx.db.with(|c| Ok(c.query_row("select parent, at from session_link where child = ?", [child], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?)).unwrap()
        };
        assert_eq!(mine(), (String::new(), LATEST + 1), "later than the one it replaces, here and on every other computer");
        // one an earlier version kept with such a time is freed the same way
        ctx.db.with(|c| Ok(c.execute_batch("update session_link set at = 9223372036854775807; update tag_times set ts = 9223372036854775807")?)).unwrap();
        mine();
    }

    #[test]
    fn another_computers_entry_never_changes_what_this_computer_spent() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        ctx.db.insert_usage(&[row("claude:mine", 1_000)], &Prices::new()).unwrap();
        ctx.db.with(|c| Ok(c.execute("update usage set cost_usd = 0.5", [])?)).unwrap();
        let theirs = |id: &str, output: i64| { let mut v = serde_json::to_value(UsageRow { output, profile: "other".into(), ..row(id, 1_000) }).unwrap(); v["cost_usd"] = json!(99.0); v };
        assert_eq!(merge_from(&ctx, "peer-1", &[entry(1, "usage", "claude:mine", theirs("claude:mine", 9_999)), entry(2, "usage", "claude:theirs", theirs("claude:theirs", 5))]), 2);
        let read = |id: &str| ctx.db.with(|c| Ok(c.query_row("select device, profile, output, cost_usd from usage where request_id = ?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, f64>(3)?)))?)).unwrap();
        assert_eq!(read("claude:mine"), (ctx.db.device.clone(), "work".into(), 10, 0.5));
        assert_eq!(read("claude:theirs"), ("peer-1".into(), "other".into(), 5, 99.0));
        // two other computers that hold the same response: the fuller copy counts, whichever came first
        merge_from(&ctx, "peer-2", &[entry(1, "usage", "claude:theirs", theirs("claude:theirs", 7))]);
        assert_eq!((read("claude:theirs").0.as_str(), read("claude:theirs").2), ("peer-2", 7));
    }

    #[test]
    fn another_computers_entry_never_takes_or_removes_a_session_that_is_not_its_own() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap();
        let mine: SessionMeta = serde_json::from_value(session("codex", "work", "abc", "mine", 5)).unwrap();
        ctx.db.with(|c| Ok(upsert_session(c, "codex/work/abc", &mine, &ctx.db.device)?)).unwrap();
        let row = |key: &str| -> Option<(String, String)> { ctx.db.with(|c| Ok(c.query_row("select device, title from sessions where key=?", [key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)).unwrap() };
        // the same session, newer, as another computer's; then its removal
        merge_from(&ctx, "peer-1", &[entry(1, "session", "codex/work/abc", session("codex", "work", "abc", "theirs", 9)), entry(2, "session", "codex/work/other", session("codex", "work", "other", "theirs", 9)),
            entry(3, "tombstone", "session/codex/work/abc", json!({}))]);
        assert_eq!(row("codex/work/abc"), Some((ctx.db.device.clone(), "mine".to_string())), "this computer's session stays its own, and stays");
        assert_eq!(row("codex/work/other"), Some(("peer-1".to_string(), "theirs".to_string())));
        // a third computer cannot remove the second's; the second can
        merge_from(&ctx, "peer-2", &[entry(1, "tombstone", "session/codex/work/other", json!({}))]);
        assert!(row("codex/work/other").is_some());
        merge_from(&ctx, "peer-1", &[entry(4, "tombstone", "session/codex/work/other", json!({}))]);
        assert_eq!(row("codex/work/other"), None);
    }

    #[test]
    fn an_entry_of_a_kind_this_version_does_not_know_waits_for_the_update_with_all_that_follows() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("B"), &t.path().join("home")).unwrap();
        ctx.db.with(|c| Ok(c.execute("insert into peers(device_id, name) values('peer-1', 'P')", [])?)).unwrap();
        let usage = |seq: i64| entry(seq, "usage", &format!("claude:{seq}"), serde_json::to_value(row(&format!("claude:{seq}"), 1_000)).unwrap());
        let error = || -> String { ctx.db.with(|c| Ok(c.query_row("select coalesce(last_error, '') from peers where device_id='peer-1'", [], |r| r.get(0))?)).unwrap() };
        let newer = [usage(1), entry(2, "hologram", "k", json!({})), usage(3)];
        for _ in 0..2 {
            assert_eq!(merge_from(&ctx, "peer-1", &newer), 1, "it stops before the entry it cannot read");
            assert_eq!((count(&ctx, "select count(*) from usage"), count(&ctx, "select seq from cursors2 where device_id='peer-1'")), (1, 1));
            assert!(error().contains("update Harness Manager"), "said on that computer's card: {}", error());
        }
        // a broken entry of a kind it does know is skipped, as before, and what follows is taken
        assert_eq!(merge_from(&ctx, "peer-2", &[entry(1, "quota", "no-slash", json!({})), usage(7)]), 7);
        assert_eq!(count(&ctx, "select count(*) from usage"), 2);
        // updated (the kind is one it reads now): that entry and the one after it come in, and the card is clear
        assert_eq!(merge_from(&ctx, "peer-1", &[usage(1), usage(2), usage(3)]), 3);
        assert_eq!(count(&ctx, "select count(*) from usage"), 4);
        assert_eq!(error(), "");
    }
}
