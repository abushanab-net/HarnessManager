//! Per-computer SQLite database: usage rows, import cursors, cached quotas, session index, write ledger.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};

use crate::model::{Quota, SessionMeta, UsageRow};

pub struct Db {
    conn: Mutex<Connection>,
    path: PathBuf,
    /// Read-only connections, opened on first use: the pages read side by side, and never wait behind a write
    /// or the watcher's import (WAL lets readers run while one connection writes).
    readers: [OnceLock<Option<Mutex<Connection>>>; 3],
    version_conn: OnceLock<Option<Mutex<Connection>>>,
    /// This computer's id: every row written here carries it.
    pub device: String,
    /// Sync is on: every change is also written to the outbox for the other computers.
    pub journal: bool,
}

const SCHEMA: &str = r#"
create table if not exists usage(
  request_id text primary key, profile text not null, harness text not null, ts integer not null,
  day text not null, model text not null, project text not null, session_id text not null,
  input integer not null, output integer not null, cache_read integer not null, cache_write integer not null);
create index if not exists usage_profile_day on usage(profile, day);
create table if not exists cursors(path text primary key, profile text not null, offset integer not null,
  mtime integer not null, len integer not null, tail text not null);
create table if not exists quota(profile text primary key, json text not null, updated_at integer not null);
create table if not exists sessions(key text primary key, profile text not null, harness text not null,
  path text not null, mtime integer not null, len integer not null, json text not null);
create table if not exists ledger(target text not null, kind text not null, item text not null,
  primary key(target, kind, item));
create table if not exists kv(k text primary key, v text not null);
create table if not exists router_log(ts integer not null, route text not null, profile text not null, provider text not null,
  model text not null, status integer not null, ms integer not null, input integer not null, output integer not null);
create table if not exists events(ts integer not null, level text not null, kind text not null, text text not null);
create index if not exists events_ts on events(ts);
create table if not exists quota_hist(ts integer not null, profile text not null, tier text not null, used real not null, resets_at integer);
create index if not exists quota_hist_p on quota_hist(profile, tier, ts);
create table if not exists tags(kind text not null, key text not null, tag text not null, primary key(kind, key, tag));
create table if not exists tag_times(kind text not null, key text not null, ts integer not null, device text not null, primary key(kind, key));
create table if not exists outbox(seq integer primary key autoincrement, ts integer not null, op text not null, key text not null, data text not null);
create index if not exists outbox_key on outbox(op, key);
create table if not exists outbox_trimmed(seq integer primary key);
create table if not exists peers(device_id text primary key, name text, os text, app_version text, incarnation text, last_seen integer,
  last_seq integer, applied_seq integer, roots text, transport text, presence text);
create table if not exists forgotten(device_id text primary key, name text not null, at integer not null, left_hub text not null default '');
create table if not exists cursors2(device_id text not null, incarnation text not null, seq integer not null, primary key(device_id, incarnation));
create table if not exists phones(phone_id text primary key, name text, platform text, cert_pem text, pubkey text, x25519 text,
  grants text, paired_at integer, last_seen integer, revoked_at integer, relay_handle text);
create table if not exists phone_actions(action_id text primary key, phone_id text not null, kind text not null, target text not null,
  status text not null, detail text not null, at integer not null);
create table if not exists phone_hub_deletes(hub_url text not null, mailbox text not null, phone_id text not null, generation text not null, at integer not null,
  primary key(hub_url, mailbox));
drop table if exists phone_mail_in;
create table if not exists phone_mail_seen(generation text not null, mailbox text not null, seq integer not null, at integer not null, reply text, sent integer not null default 0,
  primary key(generation, mailbox, seq));
create table if not exists phone_mail_lease(generation text not null, mailbox text not null, owner text not null, expires_at integer not null, primary key(generation, mailbox));
create table if not exists phone_hub_invites(hub_url text not null, mailbox text primary key, expires_at integer not null);
create table if not exists session_link(child text primary key, parent text not null, kind text not null, source text not null, at integer not null);
"#;

/// A usage row's insert: the same request from two logs (a resumed session repeats earlier messages) keeps the
/// copy with the most output, then the earliest, so the result is the same whichever file is read first. An
/// equal copy with a longer timed reply (a later part of the same answer) brings its timings.
const USAGE_UPSERT: &str = "insert into usage(request_id, profile, harness, ts, day, model, project, session_id, input, output,
    cache_read, cache_write, ttft_ms, gen_ms, device, cost_usd, price_rev) values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?) on conflict(request_id) do update set
    profile=excluded.profile, harness=excluded.harness, ts=excluded.ts, day=excluded.day, model=excluded.model,
    project=excluded.project, session_id=excluded.session_id, input=excluded.input, output=excluded.output,
    cache_read=excluded.cache_read, cache_write=excluded.cache_write, ttft_ms=excluded.ttft_ms, gen_ms=excluded.gen_ms,
    device=excluded.device, cost_usd=excluded.cost_usd, price_rev=excluded.price_rev
    where (-excluded.output, excluded.ts, excluded.session_id) < (-usage.output, usage.ts, usage.session_id)
       or (excluded.output = usage.output and excluded.ts = usage.ts and coalesce(excluded.gen_ms, -1) > coalesce(usage.gen_ms, -1))";

/// The calendar day of an instant in this computer's zone: every computer buckets a row by its own clock.
pub fn local_day(ts: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ts).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()).unwrap_or_default()
}

/// Store one usage row (ours or a merged one) with its frozen cost; 1 when it was written, 0 when an equal or better copy was there.
pub fn upsert_usage(c: &Connection, r: &UsageRow, device: &str, cost: Option<f64>, rev: Option<&str>) -> rusqlite::Result<usize> {
    c.execute(USAGE_UPSERT, params![r.request_id, r.profile, r.harness, r.ts, local_day(r.ts), r.model, r.project, r.session_id,
        r.input, r.output, r.cache_read, r.cache_write, r.ttft_ms, r.gen_ms, device, cost, rev])
}

/// The history already says this about that moment: the reading is there, or the one in force then is the same.
/// Not compared with the newest: another computer's later reading would make every older one look new, and
/// each page open and each merge stored and journaled it again, between the computers, without end.
fn quota_known(c: &Connection, profile: &str, tier: &str, used: f64, resets_at: Option<i64>, at: i64) -> rusqlite::Result<bool> {
    if c.prepare_cached("select 1 from quota_hist where profile=? and tier=? and ts=? and used=? and resets_at is ?")?.exists(params![profile, tier, at, used, resets_at])? { return Ok(true); }
    // older than the history keeps: stored it would only be dropped again, and offered as new again, from a computer that sits idle
    let newest: Option<i64> = c.query_row("select max(ts) from quota_hist where profile=? and tier=?", params![profile, tier], |r| r.get(0))?;
    if newest.is_some_and(|n| at < n - QUOTA_KEEP_MS) { return Ok(true); }
    let before: Option<(f64, Option<i64>)> = c.query_row("select used, resets_at from quota_hist where profile=? and tier=? and ts<=? order by ts desc limit 1",
        params![profile, tier, at], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    Ok(before == Some((used, resets_at)))
}

/// A replay of the original sample can add its login. Device-less legacy rows belong to the local history.
fn quota_unclaimed(c: &Connection, profile: &str, tier: &str, used: f64, resets_at: Option<i64>, at: i64, device: Option<&str>) -> rusqlite::Result<Option<i64>> {
    c.prepare_cached("select rowid from quota_hist where profile=? and tier=? and ts=? and used=? and resets_at is ? and device is ? and account is null limit 1")?
        .query_row(params![profile, tier, at, used, resets_at, device], |r| r.get(0)).optional()
}

/// How far back one limit's history goes, from its newest reading.
const QUOTA_KEEP_MS: i64 = 60 * 86_400_000;

/// How long a request the router handled stays in its log.
const ROUTER_LOG_KEEP_MS: i64 = 30 * 86_400_000;

/// A limit reading into the history; true when added or given a login. `device`:
/// the computer it was read on; `account`: the login it was read for (a profile name can be another account on
/// another computer); either None when not known (a restore, an older version).
#[allow(clippy::too_many_arguments)]
pub fn quota_point_in(c: &Connection, profile: &str, tier: &str, used: f64, resets_at: Option<i64>, at: i64, device: Option<&str>, account: Option<&str>) -> rusqlite::Result<bool> {
    if quota_known(c, profile, tier, used, resets_at, at)? {
        if let Some(account) = account.filter(|a| !a.is_empty()) {
            if let Some(row) = quota_unclaimed(c, profile, tier, used, resets_at, at, device)? {
                return Ok(c.execute("update quota_hist set account=? where rowid=? and account is null", params![account, row])? > 0);
            }
        }
        return Ok(false);
    }
    c.execute("insert into quota_hist(ts, profile, tier, used, resets_at, device, account) values(?,?,?,?,?,?,?)", params![at, profile, tier, used, resets_at, device, account])?;
    // this limit's own old readings only: an idle account's last reading stays while the others move on
    c.execute("delete from quota_hist where profile=? and tier=? and ts < ?", params![profile, tier, at - QUOTA_KEEP_MS])?;
    Ok(true)
}

/// The upper bound of the keys starting with `prefix` (its last byte, always an ASCII `|` here, stepped up): a
/// range the primary key answers, where `like` would scan every row.
pub fn prefix_end(prefix: &str) -> String {
    let mut b = prefix.as_bytes().to_vec();
    if let Some(l) = b.last_mut() { *l += 1; }
    String::from_utf8_lossy(&b).into_owned()
}

/// The journal key of a session: `<harness>/<profile>/<id>`.
pub fn session_key(m: &SessionMeta) -> String { format!("{}/{}/{}", m.harness, m.profile, m.id) }

/// A session as the other computers know it: by its journal key, newest `last_active_at` wins. One that did not move
/// is taken again when its computer files it under another project; by the same file, as two copies of a session in
/// two folders would take turns.
pub fn upsert_session(c: &Connection, key: &str, m: &SessionMeta, device: &str) -> rusqlite::Result<usize> {
    c.execute(&format!("insert into sessions(key, profile, harness, path, mtime, len, json, device, {COLS}) values(?,?,?,?,?,0,?,?,?,?,?,?,?,?,?,?)
        on conflict(key) do update set profile=excluded.profile, harness=excluded.harness, path=excluded.path, mtime=excluded.mtime, json=excluded.json, device=excluded.device,
        id=excluded.id, title=excluded.title, cwd=excluded.cwd, started_at=excluded.started_at, last_active_at=excluded.last_active_at, tokens=excluded.tokens,
        project_key=excluded.project_key, project_name=excluded.project_name
        where excluded.mtime > sessions.mtime or (excluded.mtime = sessions.mtime and excluded.device = sessions.device and excluded.path = sessions.path
            and (excluded.project_key <> sessions.project_key or excluded.project_name <> sessions.project_name))"),
        params![key, m.profile, m.harness, m.source_path, m.last_active_at, serde_json::to_string(m).unwrap_or_default(), device,
            m.id, m.title, m.cwd, m.started_at, m.last_active_at, m.tokens, m.project_key, m.project_name])
}

/// The columns of `sessions` the pages filter and sort on, promoted out of the JSON (the index, WP-10).
pub const COLS: &str = "id, title, cwd, started_at, last_active_at, tokens, project_key, project_name";

/// The promoted columns of every row from its JSON: once at the migration, and for rows written before it.
pub fn promote_columns(c: &Connection) -> rusqlite::Result<usize> {
    c.execute("update sessions set id = coalesce(json_extract(json, '$.id'), ''), title = coalesce(json_extract(json, '$.title'), ''), cwd = coalesce(json_extract(json, '$.cwd'), ''),
        started_at = coalesce(json_extract(json, '$.started_at'), 0), last_active_at = coalesce(json_extract(json, '$.last_active_at'), 0), tokens = coalesce(json_extract(json, '$.tokens'), 0),
        project_key = coalesce(json_extract(json, '$.project_key'), ''), project_name = coalesce(json_extract(json, '$.project_name'), '') where last_active_at = 0", [])
}

/// Usage added up per day, computer, account, tool, model and project: the Overview, its heatmap and the account
/// and project totals read these few thousand rows instead of every response. Triggers keep it in step with
/// `usage` whoever writes it (import, merge from other computers, restore, pricing); it is never synced, each
/// computer adds up the rows it has. `cost` is null while none of the rows is priced, as `sum(cost_usd)` was.
const USAGE_DAY: &str = r#"
create table if not exists usage_day(day text not null, device text not null, profile text not null, harness text not null,
  model text not null, project text not null, requests integer not null, input integer not null, output integer not null,
  cache_read integer not null, cache_write integer not null, cost real, priced_n integer not null, priced_tokens integer not null,
  primary key(day, device, profile, harness, model, project));
create trigger if not exists usage_day_ins after insert on usage begin
  insert into usage_day values(new.day, new.device, new.profile, new.harness, new.model, new.project, 1, new.input, new.output,
    new.cache_read, new.cache_write, new.cost_usd, new.cost_usd is not null,
    case when new.cost_usd is null then 0 else new.input + new.output + new.cache_read + new.cache_write end)
  on conflict(day, device, profile, harness, model, project) do update set requests = requests + 1, input = input + excluded.input,
    output = output + excluded.output, cache_read = cache_read + excluded.cache_read, cache_write = cache_write + excluded.cache_write,
    cost = case when excluded.cost is null then cost else coalesce(cost, 0) + excluded.cost end,
    priced_n = priced_n + excluded.priced_n, priced_tokens = priced_tokens + excluded.priced_tokens;
end;
create trigger if not exists usage_day_del after delete on usage begin
  update usage_day set requests = requests - 1, input = input - old.input, output = output - old.output, cache_read = cache_read - old.cache_read,
    cache_write = cache_write - old.cache_write,
    cost = case when old.cost_usd is null then cost when priced_n <= 1 then null else cost - old.cost_usd end,
    priced_n = priced_n - (old.cost_usd is not null),
    priced_tokens = priced_tokens - (case when old.cost_usd is null then 0 else old.input + old.output + old.cache_read + old.cache_write end)
  where day = old.day and device = old.device and profile = old.profile and harness = old.harness and model = old.model and project = old.project;
  delete from usage_day where day = old.day and device = old.device and profile = old.profile and harness = old.harness and model = old.model
    and project = old.project and requests <= 0;
end;
create trigger if not exists usage_day_upd after update of day, device, profile, harness, model, project, input, output, cache_read, cache_write, cost_usd on usage begin
  update usage_day set requests = requests - 1, input = input - old.input, output = output - old.output, cache_read = cache_read - old.cache_read,
    cache_write = cache_write - old.cache_write,
    cost = case when old.cost_usd is null then cost when priced_n <= 1 then null else cost - old.cost_usd end,
    priced_n = priced_n - (old.cost_usd is not null),
    priced_tokens = priced_tokens - (case when old.cost_usd is null then 0 else old.input + old.output + old.cache_read + old.cache_write end)
  where day = old.day and device = old.device and profile = old.profile and harness = old.harness and model = old.model and project = old.project;
  delete from usage_day where day = old.day and device = old.device and profile = old.profile and harness = old.harness and model = old.model
    and project = old.project and requests <= 0;
  insert into usage_day values(new.day, new.device, new.profile, new.harness, new.model, new.project, 1, new.input, new.output,
    new.cache_read, new.cache_write, new.cost_usd, new.cost_usd is not null,
    case when new.cost_usd is null then 0 else new.input + new.output + new.cache_read + new.cache_write end)
  on conflict(day, device, profile, harness, model, project) do update set requests = requests + 1, input = input + excluded.input,
    output = output + excluded.output, cache_read = cache_read + excluded.cache_read, cache_write = cache_write + excluded.cache_write,
    cost = case when excluded.cost is null then cost else coalesce(cost, 0) + excluded.cost end,
    priced_n = priced_n + excluded.priced_n, priced_tokens = priced_tokens + excluded.priced_tokens;
end;
"#;

/// The totals from every row, once (and again if they are ever found missing): in one write transaction, so
/// a row another process adds meanwhile is counted by its trigger or by this, never both.
const USAGE_DAY_FILL: &str = "begin immediate;
delete from usage_day;
insert into usage_day select day, device, profile, harness, model, project, count(*), sum(input), sum(output), sum(cache_read), sum(cache_write),
  sum(cost_usd), count(cost_usd), coalesce(sum(case when cost_usd is null then 0 else input + output + cache_read + cache_write end), 0)
  from usage group by day, device, profile, harness, model, project;
insert or replace into kv values('migrated:usage_day', '1');
commit;";

/// The index's search table and the triggers that keep it in step with `sessions` (external content: it holds
/// only the words, by rowid; `insert or replace` elsewhere is safe because `recursive_triggers` is on).
const INDEX_SCHEMA: &str = r#"
create index if not exists sessions_dev_active on sessions(device, last_active_at);
create index if not exists sessions_proj_active on sessions(project_key, last_active_at);
create index if not exists sessions_id on sessions(id);
create index if not exists usage_device_project on usage(device, project);
create index if not exists usage_day_project on usage(day, project);
-- the dashboard and the live strip read by time: without it each read scanned every usage row
create index if not exists usage_ts on usage(ts);
-- an account's last use (max(ts) per profile, on every account list): one index step, not every row of the account
create index if not exists usage_profile_ts on usage(profile, ts);
-- the live strip (this computer's last five minutes): device alone matched nearly every row
create index if not exists usage_device_ts on usage(device, ts);
-- one session's requests (its numbers on its page, its last model at an import): by its id, not every row of its account
create index if not exists usage_session on usage(session_id);
-- the router's readers ask for the last minutes, the last day or the newest rows: each scanned the whole log
create index if not exists router_log_ts on router_log(ts);
create table if not exists project_index(key text primary key, name text not null, root text not null, remote text);
-- the repository each folder was last seen in: a session of a worktree removed since stays in its project
create table if not exists folder_repo(folder text primary key, root text not null, remote text not null);
create virtual table if not exists sessions_fts using fts5(title, cwd, profile, content='sessions', content_rowid='rowid');
"#;

/// The triggers that keep the search table in step; made after the first build of the table.
const INDEX_TRIGGERS: &str = r#"
create trigger if not exists sessions_fts_ai after insert on sessions begin
  insert into sessions_fts(rowid, title, cwd, profile) values (new.rowid, new.title, new.cwd, new.profile); end;
create trigger if not exists sessions_fts_ad after delete on sessions begin
  insert into sessions_fts(sessions_fts, rowid, title, cwd, profile) values ('delete', old.rowid, old.title, old.cwd, old.profile); end;
create trigger if not exists sessions_fts_au after update of title, cwd, profile on sessions begin
  insert into sessions_fts(sessions_fts, rowid, title, cwd, profile) values ('delete', old.rowid, old.title, old.cwd, old.profile);
  insert into sessions_fts(rowid, title, cwd, profile) values (new.rowid, new.title, new.cwd, new.profile); end;
"#;

/// A column for a table of an earlier version. The app and `hrm` can open the database at the same moment after
/// an update and both find it missing: the one that comes second is told it is there, which is all it wanted.
pub(crate) fn add_column(conn: &Connection, table: &str, col: &str, ty: &str) -> rusqlite::Result<()> {
    match conn.execute_batch(&format!("alter table {table} add column {col} {ty};")) {
        Err(e) if e.to_string().contains("duplicate column name") => Ok(()),
        r => r,
    }
}

/// The columns the hook tables gained after their first version. `hrm hook` adds them too, before it writes: an
/// `hrm run` started before an update keeps running, and its hooks run the updated `hrm` before anything migrates.
pub(crate) fn hook_columns(conn: &Connection) -> rusqlite::Result<()> {
    // the newest column is added last: when it is there, so are the others (one probe per hook, not eight)
    if conn.prepare("select 1 from pragma_table_info('run_state') where name = 'background'")?.exists([])? { return Ok(()); }
    conn.execute_batch(crate::mail::TABLE)?;
    for (table, col, ty) in [
        ("run_state", "terminal_port", "integer"),
        ("run_state", "terminal_token", "blob"),
        ("run_ask", "hook_pid", "integer not null default 0"),
        ("run_ask", "hook_started", "integer not null default 0"),
        // what a phone's action names, so it cannot act on a state it did not see (companion/actions.rs)
        ("run_state", "version", "integer not null default 0"),
        // the turn a session is in (a submitted prompt starts one), and the turn a request was opened in
        ("run_state", "turn", "integer not null default 0"),
        ("run_ask", "turn", "integer not null default 0"),
        // the `hrm run` whose session this one was started inside (its HRM_RUN was already set)
        ("run_state", "parent_run", "text not null default ''"),
        // Claude Code's permission mode as its hooks last gave it: `family` says when a session is in plan mode
        ("run_state", "mode", "text not null default ''"),
        // when a delivery took the message (ms), so a second one leaves it alone meanwhile (mail.rs `claim`)
        ("mail", "claimed", "integer not null default 0"),
        // a job without a terminal session (`claude -p`): two at once on one Claude account can sign it out (`jobs_beside`)
        ("run_state", "background", "integer not null default 0"),
    ] {
        if !conn.prepare("select 1 from pragma_table_info(?1) where name = ?2")?.exists([table, col])? {
            add_column(conn, table, col, ty)?;
        }
    }
    Ok(())
}

impl Db {
    pub fn open(path: &Path, device: &str, journal: bool) -> Result<Db> {
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        // a write transaction takes the write lock when it begins: a deferred one that read first fails at once
        // (SQLITE_BUSY_SNAPSHOT, no busy wait) when the router or the CLI wrote in between
        conn.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
        conn.pragma_update(None, "journal_mode", "WAL")?;
        // pages read from the mapped file, not one ReadFile each: the year of usage the Overview adds up is ~3x faster
        conn.pragma_update(None, "mmap_size", 1i64 << 30)?;
        conn.execute_batch(SCHEMA)?;
        // what each session hrm run started last reported through its hooks (hooks.rs)
        conn.execute_batch(crate::hooks::TABLE)?;
        hook_columns(&conn)?;
        for (table, col, ty) in [
            // a phone's enrollment, and the listener's acknowledgement of a revocation (phones.rs)
            ("phones", "generation", "text not null default ''"),
            ("phones", "cut_at", "integer"),
            // a phone paired through the hub: its mailbox there, and when the hub acknowledged deleting it (companion/mailbox.rs)
            ("phones", "hub_mailbox", "text"),
            ("phones", "hub_gone", "integer"),
            ("phones", "hub_pairing", "text"),
            // the hub a phone was paired through (companion/mailbox.rs)
            ("phones", "hub_url", "text"),
            ("phones", "push_key_id", "text"),
            ("phones", "push_needs_reregistering", "integer not null default 0"),
            ("phone_actions", "generation", "text not null default ''"),
            // the message a phone's reply became: its receipt follows it (companion/actions.rs)
            ("phone_actions", "mail_id", "text not null default ''"),
            ("run_ask", "push_claimed", "integer not null default 0"),
            // the computer a tie or untie of yours was made on: it decides between two made at the same moment (links.rs)
            ("session_link", "device", "text not null default ''"),
            // the key a forgotten computer signed with, and the time on its last record, by its own clock (journal.rs `back_on_hub`)
            ("forgotten", "pubkey", "text not null default ''"),
            ("forgotten", "signed", "integer not null default 0"),
        ] {
            if !conn.prepare("select 1 from pragma_table_info(?1) where name = ?2")?.exists([table, col])? {
                add_column(&conn, table, col, ty)?;
            }
        }
        // a phone paired before enrollments had generations gets one of its own; receipts kept from then name none,
        // so no enrollment can read them (the id may have been paired again before this version)
        // (looked for first, here and below: an update that finds nothing still waits for the write lock, and every
        // `hrm` command and hook opens the database)
        if conn.prepare("select 1 from phones where generation = ''")?.exists([])? {
            conn.execute("update phones set generation = lower(hex(randomblob(16))) where generation = ''", [])?;
        }
        crate::phones::migrate_push_keys(&mut conn)?;
        // reply timings came later: add the columns, and read every log once more so older requests get them
        let has = |table: &str, col: &str| conn.prepare("select 1 from pragma_table_info(?1) where name = ?2")?.exists([table, col]);
        if !has("usage", "gen_ms")? {
            // together: an upgrade stopped half way must find the step undone, or the logs would never be read again
            let tx = conn.unchecked_transaction()?;
            add_column(&tx, "usage", "ttft_ms", "integer")?;
            add_column(&tx, "usage", "gen_ms", "integer")?;
            tx.execute_batch("delete from cursors; delete from kv where k like 'opencode:usage:%';")?;
            tx.commit()?;
        }
        // sessions learned their failed tool calls later: read each one again
        let done: bool = conn.prepare("select 1 from kv where k = 'migrated:session-failed'")?.exists([])?;
        if !done { conn.execute_batch("delete from sessions; insert or replace into kv values('migrated:session-failed', '1');")?; }
        // Codex and Pi sessions learned the session that started them: this computer's rows are read again, at the next page open
        if !conn.prepare("select 1 from kv where k = 'migrated:session-links'")?.exists([])? {
            conn.execute_batch("delete from sessions where instr(key, '|') > 0 and harness in ('codex', 'pi', 'omp'); delete from kv where k = 'index:refreshed_at';
                insert or replace into kv values('migrated:session-links', '1');")?;
        }
        // Claude Code sub-agents learned the tool call that started them, and their spend moves to their own session id
        // (KL-1, KL-11): their logs are read again, for the index and for usage (a request already stored is only re-filed)
        if !conn.prepare("select 1 from kv where k = 'migrated:subagent-usage'")?.exists([])? {
            conn.execute_batch("delete from sessions where instr(key, '|') > 0 and harness = 'claude' and key like '%subagents%'; delete from cursors where path like '%subagents%';
                delete from kv where k = 'index:refreshed_at'; insert or replace into kv values('migrated:subagent-usage', '1');")?;
        }
        // each reading once: they used to be copied back and forth between computers (see `quota_known`). Only a
        // tidy-up: should it fail (another process writing), the next start does it
        if !conn.prepare("select 1 from kv where k = 'migrated:quota-once'")?.exists([])?
            && conn.execute_batch("begin immediate; delete from quota_hist where rowid not in (select min(rowid) from quota_hist group by profile, tier, ts, used);
                insert or replace into kv values('migrated:quota-once', '1'); commit;").is_err() {
            let _ = conn.execute_batch("rollback");
        }
        // each column by its own check: an upgrade can stop between any two
        for (table, col, ty) in [
            // the router's time to the first chunk came later too
            ("router_log", "first_ms", "integer"),
            // a request's cached tokens, priced apart from its input; older rows have them counted into input, or not at all
            ("router_log", "cache_read", "integer not null default 0"),
            ("router_log", "cache_write", "integer not null default 0"),
            // a limit reading says which computer read it, so a later backfill publishes only this computer's
            ("quota_hist", "device", "text"),
            ("quota_hist", "account", "text"),
            // across computers: every row says which computer it ran on, and its cost is frozen at the price of its day
            ("usage", "device", "text not null default ''"),
            ("usage", "cost_usd", "real"),
            ("usage", "price_rev", "text"),
            ("sessions", "device", "text not null default ''"),
        ] {
            if !has(table, col)? { add_column(&conn, table, col, ty)?; }
        }
        // Codex replies are timed since: read its logs once more so earlier replies get their timing
        let done: bool = conn.prepare("select 1 from kv where k = 'migrated:codex-timing'")?.exists([])?;
        if !done {
            conn.execute_batch("delete from cursors where path like '%rollout-%'; insert or replace into kv values('migrated:codex-timing', '1');")?;
        }
        conn.execute_batch("create index if not exists usage_unpriced on usage(model) where cost_usd is null;")?;
        // the direct connection: how a peer is reached and what it signs with
        for (col, ty) in [("address", "text"), ("last_error", "text"), ("port", "integer"), ("cert_pem", "text"), ("pubkey", "text"), ("paired_at", "integer"), ("last_pull", "integer"), ("path", "text"), ("connected", "integer"), ("relayed_by", "text"), ("gap", "text"), ("presence_seen", "integer"), ("presence_checked", "integer"), ("last_good", "text")] {
            if !has("peers", col)? { add_column(&conn, "peers", col, ty)?; }
        }
        let done: bool = conn.prepare("select 1 from kv where k = 'migrated:device'")?.exists([])?;
        if !done {
            let n = conn.execute("update usage set device = ?1 where device = ''", [device])? + conn.execute("update sessions set device = ?1 where device = ''", [device])?;
            conn.execute("insert or replace into kv values('migrated:device', '1')", [])?;
            if n > 0 { crate::log::info(&format!("{n} rows stamped as this computer's ({device})")); }
        }
        // a row written without a computer (seen once after an update) belongs to this one
        if !device.is_empty() && conn.prepare("select 1 where exists(select 1 from usage where device = '') or exists(select 1 from sessions where device = '')")?.exists([])? {
            // rows that became this computer's after the journal's catch-up passed them: it looks at all again. One
            // transaction: a stamp kept without the mark's removal would leave those rows unjournaled for good
            let tx = conn.unchecked_transaction()?;
            if tx.execute("update usage set device=?1 where device=''", [device])? > 0 { tx.execute("delete from kv where k = 'journal:usage_mark'", [])?; }
            tx.execute("update sessions set device=?1 where device=''", [device])?;
            tx.commit()?;
        }
        // the index (WP-10): the pages read the sessions table, so its filter and sort columns leave the JSON
        for (col, ty) in [("id", "text not null default ''"), ("title", "text not null default ''"), ("cwd", "text not null default ''"), ("started_at", "integer not null default 0"),
            ("last_active_at", "integer not null default 0"), ("tokens", "integer not null default 0"), ("project_key", "text not null default ''"), ("project_name", "text not null default ''"), ("open", "integer not null default 0")] {
            if !has("sessions", col)? { add_column(&conn, "sessions", col, ty)?; }
        }
        conn.pragma_update(None, "recursive_triggers", "on")?;
        crate::archive::tables(&conn)?;
        conn.execute_batch(INDEX_SCHEMA)?;
        let done: bool = conn.prepare("select 1 from kv where k = 'migrated:index'")?.exists([])?;
        if !done {
            promote_columns(&conn)?;
            conn.execute_batch("insert into sessions_fts(sessions_fts) values('rebuild'); insert or replace into kv values('migrated:index', '1');")?;
        }
        // tags learned when they were last changed: for those this computer changed, its journal knows
        if !conn.prepare("select 1 from kv where k = 'migrated:tag-times'")?.exists([])? {
            conn.execute("insert or ignore into tag_times select substr(key, 1, instr(key, '/') - 1), substr(key, instr(key, '/') + 1), max(ts), ?1 from outbox where op = 'tag' and instr(key, '/') > 1 group by key", [device])?;
            conn.execute("insert or replace into kv values('migrated:tag-times', '1')", [])?;
        }
        conn.execute_batch(INDEX_TRIGGERS)?;
        conn.execute_batch(USAGE_DAY)?;
        if !conn.prepare("select 1 from kv where k = 'migrated:usage_day'")?.exists([])? {
            if let Err(e) = conn.execute_batch(USAGE_DAY_FILL) { let _ = conn.execute_batch("rollback"); return Err(e.into()); }
        }
        Ok(Db { conn: Mutex::new(conn), path: path.to_path_buf(), readers: Default::default(), version_conn: Default::default(), device: device.into(), journal })
    }

    /// Rows without a cost (from before costs were frozen, or a catalog that lacked their model) priced now, by model.
    pub fn price_unpriced(&self, prices: &crate::pricing::Prices) -> Result<usize> {
        if prices.is_empty() { return Ok(0); }
        let rev = crate::pricing::rev(prices);
        self.with(|c| {
            let models: Vec<String> = c.prepare("select distinct model from usage where cost_usd is null")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            let mut n = 0;
            for m in models {
                let Some(p) = crate::pricing::find(prices, &m) else { continue };
                n += c.execute("update usage set cost_usd = (input * ?1 + output * ?2 + cache_read * ?3 + cache_write * ?4) / 1e6, price_rev = ?5 where model = ?6 and cost_usd is null",
                    params![p.input, p.output, p.cache_read, p.cache_write, rev, m])?;
            }
            if n > 0 { crate::log::info(&format!("{n} usage rows priced at list prices ({rev})")); }
            Ok(n)
        })
    }

    pub fn with<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut c = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut c)
    }

    fn reader(&self, i: usize) -> Option<&Mutex<Connection>> {
        self.readers[i].get_or_init(|| {
            let c = Connection::open(&self.path).ok()?;
            c.busy_timeout(std::time::Duration::from_secs(10)).ok()?;
            c.pragma_update(None, "query_only", true).ok()?;
            c.pragma_update(None, "mmap_size", 1i64 << 30).ok()?;
            Some(Mutex::new(c))
        }).as_ref()
    }

    fn version_connection(&self) -> Option<&Mutex<Connection>> {
        self.version_conn.get_or_init(|| {
            let c = Connection::open_with_flags(&self.path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE).ok()?;
            c.busy_timeout(std::time::Duration::from_millis(500)).ok()?;
            Some(Mutex::new(c))
        }).as_ref()
    }

    /// Page cache generation. SQLite ignores writes made by the observing connection itself.
    pub fn data_version(&self) -> Option<i64> {
        let m = self.version_connection()?;
        let c = m.lock().unwrap_or_else(|e| e.into_inner());
        c.query_row("pragma data_version", [], |r| r.get(0)).ok()
    }

    pub(crate) fn set_app_heartbeat(&self, value: &str) -> Result<()> {
        // A tick does not change page data and should not invalidate every cached page.
        let m = self.version_connection().ok_or_else(|| anyhow::anyhow!("open session heartbeat connection"))?;
        let c = m.lock().unwrap_or_else(|e| e.into_inner());
        c.execute("insert or replace into kv values(?,?)", [crate::hooks::APP_HEARTBEAT, value])?;
        Ok(())
    }

    /// A query on a read-only connection: a free one if there is, else the first one's turn. It sees what was
    /// committed when it starts; a write in it fails. Without a reader (it could not open) it runs as `with`.
    pub fn read<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        for i in 0..self.readers.len() {
            let Some(m) = self.reader(i) else { return self.with(f) };
            if let Ok(mut c) = m.try_lock() { return f(&mut c); }
        }
        match self.reader(0) {
            Some(m) => f(&mut m.lock().unwrap_or_else(|e| e.into_inner())),
            None => self.with(f),
        }
    }

    /// Store usage rows read here, each with its cost at today's list prices (frozen; `price_rev` names the table).
    pub fn insert_usage(&self, rows: &[UsageRow], prices: &crate::pricing::Prices) -> Result<usize> {
        // an unchanged file brings nothing: no transaction, no disk sync (this was most of a refresh's time)
        if rows.is_empty() { return Ok(0); }
        let rev = (!prices.is_empty()).then(|| crate::pricing::rev(prices));
        self.with(|c| {
            let tx = c.transaction()?;
            let mut n = 0;
            for r in rows {
                let cost = crate::pricing::find(prices, &r.model).map(|p| p.cost(r.input, r.output, r.cache_read, r.cache_write));
                let rev = cost.and(rev.as_deref());
                if upsert_usage(&tx, r, &self.device, cost, rev)? == 0 { continue; }
                n += 1;
                if self.journal {
                    let mut data = serde_json::to_value(r)?;
                    data["cost_usd"] = serde_json::json!(cost);
                    data["price_rev"] = serde_json::json!(rev);
                    crate::journal::record(&tx, "usage", &r.request_id, &data)?;
                }
            }
            tx.commit()?;
            Ok(n)
        })
    }

    /// A fork's rows here are what its log gives (`keep`): the copies of its parent's replies that this computer
    /// stored before they were known as copies go. The other computers keep what they were sent (KL-33).
    pub fn trim_fork_usage(&self, harness: &str, session_id: &str, keep: &[UsageRow]) -> Result<usize> {
        let keep: std::collections::HashSet<&str> = keep.iter().map(|r| r.request_id.as_str()).collect();
        self.with(|c| {
            let tx = c.transaction()?;
            let ids: Vec<String> = tx.prepare("select request_id from usage where harness = ? and session_id = ? and device in (?, '')")?
                .query_map(params![harness, session_id, self.device], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            let mut n = 0;
            for id in ids.iter().filter(|id| !keep.contains(id.as_str())) { n += tx.execute("delete from usage where request_id = ?", [id])?; }
            tx.commit()?;
            Ok(n)
        })
    }

    /// A session of this computer as the journal carries it (project resolved); recorded when new or more recent.
    pub fn journal_session(&self, m: &SessionMeta) -> Result<()> {
        if !self.journal { return Ok(()); }
        let key = session_key(m);
        self.with(|c| {
            if upsert_session(c, &key, m, &self.device)? == 0 { return Ok(()); }
            crate::journal::record_session(c, &key, m)
        })
    }

    /// Sessions merged from the other computers, with the computer each ran on.
    pub fn remote_sessions(&self) -> Result<Vec<(String, SessionMeta)>> {
        self.read(|c| {
            let mut st = c.prepare("select device, json from sessions where device <> '' and device <> ?")?;
            let v = st.query_map([&self.device], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.flatten()
                .filter_map(|(d, j)| serde_json::from_str(&j).ok().map(|m| (d, m))).collect();
            Ok(v)
        })
    }

    /// The other computers' sessions filed again under this computer's merges. Each row's JSON keeps the project its own
    /// computer gave it, so a merge taken off puts it back.
    pub fn refile_remote(&self, aliases: &[crate::registry::ProjectAlias]) -> Result<usize> {
        self.with(|c| {
            let keys: Vec<(String, String)> = c.prepare("select distinct json_extract(json, '$.project_key'), project_key from sessions where device <> ? and coalesce(json_extract(json, '$.project_key'), '') <> ''")?
                .query_map([&self.device], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            let tx = c.transaction()?;
            let mut n = 0;
            for (theirs, now) in keys {
                let to = crate::projects::merged(aliases, &theirs);
                if to != now { n += tx.execute("update sessions set project_key = ?1 where device <> ?2 and project_key = ?3 and json_extract(json, '$.project_key') = ?4", params![to, self.device, now, theirs])?; }
            }
            tx.commit()?;
            Ok(n)
        })
    }

    /// Every cursor of one account, by file path: one query per import instead of one per file.
    pub fn cursors_for(&self, profile: &str) -> Result<std::collections::HashMap<String, (i64, i64, i64, String)>> {
        self.read(|c| {
            let mut st = c.prepare("select path, offset, mtime, len, tail from cursors where profile = ?")?;
            let rows = st.query_map([profile], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))))?;
            Ok(rows.flatten().collect())
        })
    }

    pub fn cursor(&self, path: &str) -> Result<Option<(i64, i64, i64, String)>> {
        self.read(|c| {
            Ok(c.query_row("select offset, mtime, len, tail from cursors where path=?", [path], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            }).optional()?)
        })
    }

    pub fn set_cursor(&self, path: &str, profile: &str, offset: i64, mtime: i64, len: i64, tail: &str) -> Result<()> {
        self.with(|c| {
            c.execute("insert or replace into cursors values(?,?,?,?,?,?)", params![path, profile, offset, mtime, len, tail])?;
            Ok(())
        })
    }

    pub fn put_quota(&self, profile: &str, q: &Quota) -> Result<()> {
        self.with(|c| {
            c.execute("insert or replace into quota values(?,?,?)", params![profile, serde_json::to_string(q)?, crate::util::now_ms()])?;
            Ok(())
        })
    }

    /// Codex imports and one-time backfills can race across processes. Keep the newest reading, or fill in
    /// credits when rereading the same event from before credits were parsed.
    pub fn put_quota_if_newer(&self, profile: &str, q: &Quota) -> Result<()> {
        self.with(|c| {
            c.execute("insert into quota values(?,?,?) on conflict(profile) do update set json=excluded.json, updated_at=excluded.updated_at
                where case when json_valid(quota.json) then
                    coalesce(json_extract(quota.json, '$.fetched_at'), -1) < ?4 or
                    (json_extract(quota.json, '$.fetched_at') = ?4 and ?5 and json_extract(quota.json, '$.credits') is null)
                else 1 end",
                params![profile, serde_json::to_string(q)?, crate::util::now_ms(), q.fetched_at, q.credits.is_some()])?;
            Ok(())
        })
    }

    pub fn get_quota(&self, profile: &str) -> Result<Option<Quota>> {
        self.read(|c| {
            let s: Option<String> = c.query_row("select json from quota where profile=?", [profile], |r| r.get(0)).optional()?;
            Ok(s.and_then(|s| serde_json::from_str(&s).ok()))
        })
    }

    /// The cached records of one account's session files, by key: one query instead of one per file.
    pub fn sessions_cached_for(&self, prefix: &str) -> Result<std::collections::HashMap<String, (i64, i64, SessionMeta)>> {
        self.read(|c| {
            let mut st = c.prepare("select key, mtime, len, json from sessions where key >= ?1 and key < ?2")?;
            let rows = st.query_map([prefix, &prefix_end(prefix)], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?)))?;
            let mut out = std::collections::HashMap::new();
            for (key, mtime, len, json) in rows.flatten() {
                if let Ok(m) = serde_json::from_str::<SessionMeta>(&json) { out.insert(key, (mtime, len, m)); }
            }
            Ok(out)
        })
    }

    /// This computer's sessions into the journal, in one transaction, only those whose activity moved since
    /// their last record or whose project changed since (one statement per session was a second on every page open).
    pub fn journal_sessions(&self, list: &[SessionMeta]) -> Result<()> {
        if !self.journal || list.is_empty() { return Ok(()); }
        self.with(|c| {
            type Known = std::collections::HashMap<String, (i64, String, String, String)>;
            let known: Known = c.prepare("select key, mtime, path, project_key, project_name from sessions where device = ? and key like '%/%'")?
                .query_map([&self.device], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))))?.collect::<rusqlite::Result<_>>()?;
            let tx = c.transaction()?;
            for m in list {
                let key = session_key(m);
                if known.get(&key).is_some_and(|(at, path, pk, pn)| *at > m.last_active_at || (*at == m.last_active_at && (*path != m.source_path || (*pk == m.project_key && *pn == m.project_name)))) { continue; }
                if upsert_session(&tx, &key, m, &self.device)? == 0 { continue; }
                crate::journal::record_session(&tx, &key, m)?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// A scan's cache row (keyed `<harness>|<profile>|<file>`), with the file's signature; the project and `open`
    /// columns the index resolved stay as they are.
    pub fn put_session(&self, key: &str, m: &SessionMeta, mtime: i64, len: i64) -> Result<()> {
        self.with(|c| {
            c.execute(&format!("insert into sessions(key, profile, harness, path, mtime, len, json, device, {COLS}) values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,'','')
                on conflict(key) do update set profile=excluded.profile, harness=excluded.harness, path=excluded.path, mtime=excluded.mtime, len=excluded.len, json=excluded.json, device=excluded.device,
                id=excluded.id, title=excluded.title, cwd=excluded.cwd, started_at=excluded.started_at, last_active_at=excluded.last_active_at, tokens=excluded.tokens"),
                params![key, m.profile, m.harness, m.source_path, mtime, len, serde_json::to_string(m)?, self.device, m.id, m.title, m.cwd, m.started_at, m.last_active_at, m.tokens])?;
            Ok(())
        })
    }

    pub fn ledger(&self, target: &str, kind: &str) -> Result<Vec<String>> {
        self.read(|c| {
            let mut st = c.prepare("select item from ledger where target=? and kind=? order by item")?;
            let v = st.query_map([target, kind], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
            Ok(v)
        })
    }

    pub fn ledger_set(&self, target: &str, kind: &str, item: &str, owned: bool) -> Result<()> {
        self.with(|c| {
            if owned {
                c.execute("insert or ignore into ledger values(?,?,?)", [target, kind, item])?;
            } else {
                c.execute("delete from ledger where target=? and kind=? and item=?", [target, kind, item])?;
            }
            Ok(())
        })
    }

    /// Every tag of one kind ("session": profile/id, "project": the project key), by key.
    pub fn tags_of(&self, kind: &str) -> Result<std::collections::HashMap<String, Vec<String>>> {
        self.read(|c| {
            let mut st = c.prepare("select key, tag from tags where kind=? order by rowid")?;
            let mut m: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
            for r in st.query_map([kind], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.flatten() { m.entry(r.0).or_default().push(r.1); }
            Ok(m)
        })
    }

    /// Replace the tags of one session or project.
    pub fn tag_set(&self, kind: &str, key: &str, tags: &[String]) -> Result<()> {
        self.with(|c| {
            let tx = c.transaction()?;
            tx.execute("delete from tags where kind=? and key=?", [kind, key])?;
            for t in tags { tx.execute("insert or ignore into tags values(?,?,?)", [kind, key, t.as_str()])?; }
            // later than the change it replaces even when this computer's clock is behind: every computer must take it
            let at: i64 = tx.query_row("select max(?1, coalesce((select min(ts, ?4) + 1 from tag_times where kind=?2 and key=?3), 0))", params![crate::util::now_ms(), kind, key, crate::journal::LATEST], |r| r.get(0))?;
            tx.execute("insert or replace into tag_times values(?,?,?,?)", params![kind, key, at, self.device])?;
            if self.journal { crate::journal::record_at(&tx, at, "tag", &format!("{kind}/{key}"), &serde_json::json!({"tags": tags}))?; }
            tx.commit()?;
            Ok(())
        })
    }


    /// Every tag with how many sessions and projects carry it, oldest first (so each keeps its colour).
    pub fn tag_list(&self) -> Result<Vec<(String, i64, i64)>> {
        self.read(|c| {
            let mut st = c.prepare("select tag, sum(kind='session'), sum(kind='project') from tags group by tag order by min(rowid)")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(v)
        })
    }

    pub fn kv_get(&self, k: &str) -> Result<Option<String>> {
        self.read(|c| Ok(c.query_row("select v from kv where k=?", [k], |r| r.get(0)).optional()?))
    }

    pub fn kv_set(&self, k: &str, v: &str) -> Result<()> {
        self.with(|c| { c.execute("insert or replace into kv values(?,?)", [k, v])?; Ok(()) })
    }

    /// One request the router handled; `first_ms` is the time to the first chunk of the answer, when one came;
    /// `tokens` is (input, output, cache read, cache write), the input without the cached ones.
    #[allow(clippy::too_many_arguments)]
    pub fn log_route(&self, route: &str, profile: &str, provider: &str, model: &str, status: i64, ms: i64, first_ms: Option<i64>, tokens: (i64, i64, i64, i64)) -> Result<()> {
        self.with(|c| {
            let now = crate::util::now_ms();
            c.execute("insert into router_log(ts, route, profile, provider, model, status, ms, first_ms, input, output, cache_read, cache_write) values(?,?,?,?,?,?,?,?,?,?,?,?)",
                params![now, route, profile, provider, model, status, ms, first_ms, tokens.0, tokens.1, tokens.2, tokens.3])?;
            // thirty days of them, as of events: the readers look at five minutes (the live strip), a day (the router's numbers,
            // a cap's spend) and the newest rows (the request log), and the table grew without end
            c.execute("delete from router_log where ts < ?", [now - ROUTER_LOG_KEEP_MS])?;
            Ok(())
        })
    }

    /// Something worth knowing happened (a provider paused, a backup made, a login expired). The same text again
    /// within ten minutes is one event, not two.
    pub fn event(&self, level: &str, kind: &str, text: &str) -> Result<()> {
        self.with(|c| {
            let now = crate::util::now_ms();
            let seen: bool = c.prepare("select 1 from events where text = ? and ts > ?")?.exists(params![text, now - 600_000])?;
            if !seen {
                c.execute("insert into events values(?,?,?,?)", params![now, level, kind, text])?;
                // keep a few weeks of them
                c.execute("delete from events where ts < ?", [now - 30 * 86_400_000])?;
            }
            Ok(())
        })
    }

    /// The latest events, newest first.
    pub fn events(&self, limit: i64) -> Result<Vec<serde_json::Value>> {
        self.read(|c| {
            let mut st = c.prepare("select ts, level, kind, text from events order by ts desc limit ?")?;
            let rows = st.query_map([limit], |r| Ok(serde_json::json!({"ts": r.get::<_, i64>(0)?, "level": r.get::<_, String>(1)?,
                "kind": r.get::<_, String>(2)?, "text": r.get::<_, String>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// A limit reading, kept only when it differs from the last one of that limit.
    pub fn quota_point(&self, profile: &str, tier: &str, used: f64, resets_at: Option<i64>, at: i64) -> Result<()> { self.quota_point_of(profile, tier, used, resets_at, at, None) }

    /// `quota_point` with the login it was read for (its email), which goes to the other computers with it.
    pub fn quota_point_of(&self, profile: &str, tier: &str, used: f64, resets_at: Option<i64>, at: i64, account: Option<&str>) -> Result<()> {
        let device = Some(self.device.as_str());
        let account = account.filter(|a| !a.is_empty());
        // every page open offers every account's reading, nearly always a known one: that answer never waits behind a write
        if self.read(|c| {
            Ok(quota_known(c, profile, tier, used, resets_at, at)? && (account.is_none()
                || (quota_unclaimed(c, profile, tier, used, resets_at, at, device)?.is_none()
                    && quota_unclaimed(c, profile, tier, used, resets_at, at, None)?.is_none())))
        })? { return Ok(()); }
        self.with(|c| {
            let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let mut changed = quota_point_in(&tx, profile, tier, used, resets_at, at, device, account)?;
            if let Some(account) = account.filter(|_| !changed) {
                if let Some(row) = quota_unclaimed(&tx, profile, tier, used, resets_at, at, None)? {
                    changed = tx.execute("update quota_hist set account=?, device=? where rowid=? and account is null and device is null", params![account, device, row])? > 0;
                }
            }
            if changed && self.journal {
                crate::journal::record(&tx, "quota", &format!("{profile}/{tier}"), &serde_json::json!({"used": used, "resets_at": resets_at, "at": at, "account": account}))?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Readings of one limit since `since`, oldest first: (when, % used, when it resets).
    pub fn quota_points(&self, profile: &str, tier: &str, since: i64) -> Result<Vec<(i64, f64, Option<i64>)>> {
        self.read(|c| {
            let mut st = c.prepare("select ts, used, resets_at from quota_hist where profile=? and tier=? and ts >= ? order by ts")?;
            let rows = st.query_map(params![profile, tier, since], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Requests the router handled, newest first.
    pub fn route_log(&self, limit: i64) -> Result<Vec<serde_json::Value>> {
        self.read(|c| {
            let mut st = c.prepare("select ts, route, profile, provider, model, status, ms, input + cache_read + cache_write, output, first_ms from router_log order by ts desc limit ?")?;
            let rows = st.query_map([limit], |r| Ok(serde_json::json!({"ts": r.get::<_, i64>(0)?, "route": r.get::<_, String>(1)?, "profile": r.get::<_, String>(2)?,
                "provider": r.get::<_, String>(3)?, "model": r.get::<_, String>(4)?, "status": r.get::<_, i64>(5)?, "ms": r.get::<_, i64>(6)?,
                "input": r.get::<_, i64>(7)?, "output": r.get::<_, i64>(8)?, "first_ms": r.get::<_, Option<i64>>(9)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Forget an account's history read here; what the other computers read of it stays theirs.
    pub fn forget_profile(&self, profile: &str) -> Result<()> {
        self.with(|c| {
            let tx = c.transaction()?;
            if self.journal {
                let keys: Vec<String> = tx.prepare("select key from sessions where profile=? and device=? and key like '%/%'")?.query_map([profile, &self.device], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                for k in keys { crate::journal::record(&tx, "tombstone", &format!("session/{k}"), &serde_json::json!({}))?; }
            }
            for t in ["cursors", "quota"] { tx.execute(&format!("delete from {t} where profile=?"), [profile])?; }
            for t in ["usage", "sessions"] { tx.execute(&format!("delete from {t} where profile=? and device=?"), [profile, &self.device])?; }
            // its marks too: an account added again under this name reads its tool's history from the start (OpenCode's mark is how far its usage was read)
            tx.execute("delete from kv where k in ('opencode:usage:' || ?1, 'login:' || ?1, 'login:refused:' || ?1, 'codex:limits:' || ?1)", [profile])?;
            tx.commit()?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_database_opens_while_another_process_holds_the_write_lock() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("hm.db");
        drop(Db::open(&path, "here", false).unwrap());
        let mut other = Connection::open(&path).unwrap();
        let tx = other.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
        tx.execute("insert into kv values('k', 'v')", []).unwrap();
        // a database with nothing to migrate has nothing to write: `hrm list` used to wait for the lock, then fail
        let at = std::time::Instant::now();
        Db::open(&path, "here", false).expect("nothing to write, so no lock to wait for");
        assert!(at.elapsed() < std::time::Duration::from_secs(5), "{:?}", at.elapsed());
        tx.commit().unwrap();
        // a row without a computer is still stamped, and the journal's mark goes with it
        other.execute_batch("insert into usage(request_id, profile, harness, ts, day, model, project, session_id, input, output, cache_read, cache_write, device) values('r', 'p', 'claude', 1, '', 'm', '', 's', 1, 1, 0, 0, '');
            insert into kv values('journal:usage_mark', '9');").unwrap();
        let db = Db::open(&path, "here", false).unwrap();
        assert_eq!(db.kv_get("journal:usage_mark").unwrap(), None);
        assert_eq!(db.with(|c| Ok(c.query_row("select device from usage", [], |r| r.get::<_, String>(0))?)).unwrap(), "here");
    }

    #[test]
    fn an_upgrade_that_stopped_between_two_columns_goes_on_at_the_next_open() {
        for (table, gone) in [("usage", &["gen_ms"][..]), ("usage", &["price_rev"]), ("usage", &["cost_usd", "price_rev"]), ("sessions", &["device"]), ("router_log", &["cache_write"]), ("quota_hist", &["account"])] {
            let t = tempfile::tempdir().unwrap();
            let path = t.path().join("hm.db");
            // the tables as an earlier version left them: without what is made from the newest columns
            let c = Connection::open(&path).unwrap();
            c.execute_batch(SCHEMA).unwrap();
            for (table, col, ty) in [("usage", "ttft_ms", "integer"), ("usage", "gen_ms", "integer"), ("usage", "device", "text not null default ''"), ("usage", "cost_usd", "real"), ("usage", "price_rev", "text"),
                ("sessions", "device", "text not null default ''"), ("router_log", "first_ms", "integer"), ("router_log", "cache_read", "integer not null default 0"), ("router_log", "cache_write", "integer not null default 0"),
                ("quota_hist", "device", "text"), ("quota_hist", "account", "text")] {
                add_column(&c, table, col, ty).unwrap();
            }
            c.execute("insert into cursors values('C:\\log.jsonl', 'work', 5, 1, 5, '')", []).unwrap();
            for col in gone { c.execute_batch(&format!("alter table {table} drop column {col}")).unwrap(); }
            drop(c);
            let db = Db::open(&path, "here", false).unwrap_or_else(|e| panic!("{table} without {gone:?}: {e:#}"));
            db.with(|c| { for col in gone { assert!(c.prepare("select 1 from pragma_table_info(?1) where name = ?2")?.exists([table, col])?, "{table}.{col}"); } Ok(()) }).unwrap();
            // the logs are read again only when the timings were what was missing
            assert_eq!(db.cursor("C:\\log.jsonl").unwrap().is_none(), gone == ["gen_ms"], "{table} {gone:?}");
        }
    }

    #[test]
    fn the_router_log_keeps_thirty_days_and_its_readers_count_what_they_counted() {
        let t = tempfile::tempdir().unwrap();
        let ctx = crate::Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let now = crate::util::now_ms();
        let day = 86_400_000;
        // an older version's log: requests of forty days, twenty-nine days and two hours ago
        ctx.db.with(|c| {
            for (ago, provider, status) in [(40 * day, "one", 200), (29 * day, "one", 500), (2 * 3_600_000, "two", 200)] {
                c.execute("insert into router_log(ts, route, profile, provider, model, status, ms, first_ms, input, output) values(?, 'main', 'routed', ?, 'm', ?, 900, 300, 10, 5)", params![now - ago, provider, status])?;
            }
            Ok(())
        }).unwrap();
        let providers = |n| ctx.db.route_log(n).unwrap().iter().map(|r| r["provider"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(providers(10), ["two", "one", "one"], "newest first");
        ctx.db.log_route("main", "routed", "three", "m", 502, 1200, None, (100, 20, 0, 0)).unwrap();
        assert_eq!(providers(10), ["three", "two", "one"], "the request of forty days ago is gone, the one of twenty-nine days stays");
        assert_eq!(providers(2), ["three", "two"]);
        let stats = crate::dash::router_stats(&ctx, crate::util::now_ms()).unwrap();
        assert_eq!((stats["requests"].as_i64(), stats["errors"].as_i64(), stats["providers"]["two"]["p95_first"].as_i64()), (Some(2), Some(1), Some(300)), "{stats}");
        let live = crate::dash::live(&ctx, crate::util::now_ms()).unwrap();
        assert_eq!((live["providers"]["three"]["tokens"].as_i64(), live["providers"]["two"].is_null()), (Some(120), true), "{live}");
    }

    #[test]
    fn a_session_is_found_among_the_requests_of_every_account_by_its_id() {
        let t = tempfile::tempdir().unwrap();
        let ctx = crate::Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let row = |id: &str, profile: &str, session: &str, output| UsageRow { request_id: id.into(), profile: profile.into(), harness: "claude".into(), ts: 1_793_527_200_000, model: "m".into(), project: String::new(),
            session_id: session.into(), input: 10, output, cache_read: 30, cache_write: 0, ttft_ms: Some(400), gen_ms: None };
        ctx.db.insert_usage(&[row("r1", "a", "s1", 5), row("r2", "a", "s1", 7), row("r3", "a", "s2", 100), row("r4", "b", "s1", 1000)], &Default::default()).unwrap();
        let s = crate::dash::session_stats(&ctx, "a", "s1").unwrap();
        assert_eq!((s["requests"].as_i64(), s["tokens"].as_i64(), s["hit"].as_f64(), s["p50"].as_i64()), (Some(2), Some(92), Some(0.75), Some(400)), "{s}");
        assert_eq!(crate::dash::session_stats(&ctx, "a", "none").unwrap()["requests"], 0);
    }
}
