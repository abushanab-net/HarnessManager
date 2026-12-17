//! Messages between sessions: you, a session or another computer tells a session something, and Harness Manager
//! carries it by the way that session can take it:
//! - Claude Code: `hrm hook`, which runs in every session `hrm run` started, hands it over at the next tool call or
//!   turn end (`take`), and a background hook started at each turn end wakes an idle session with it (`hooks::wait`).
//! - Codex: `codex queue`, which Codex takes at the session's next turn; an open session that waits at its prompt
//!   starts that turn by itself (known limit KL-23 has the test).
//! - Any other tool: no way yet, so the message is refused when it is sent (`no_route`).
//! - Another computer's session: to that computer, which carries it the same way: over the direct connection at once,
//!   else through the hub or the sync folder within a minute (`post`/`take_post`), and only while it takes messages
//!   from your other computers (`messages_from_computers`, off by default).
//!
//! A message is always shown as coming from a session, never from you, so it can never answer a permission (those
//! stay on `hooks::answer_guarded`). Each one waits a day at most: queued, delivered (its session took it, with the
//! way it went), acked (its session answered the sender), expired or failed. Its row goes after a week.

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

use crate::util::now_ms;
use crate::Ctx;

pub mod mcp;

/// `device`: the computer it goes to ('' for this one); `origin`: the computer it came from ('' when written here).
pub const TABLE: &str = "create table if not exists mail(id text primary key, to_key text not null, device text not null default '',
  from_key text not null default '', from_label text not null default '', body text not null, created integer not null,
  expires integer not null, state text not null default 'queued', route text not null default '', note text not null default '',
  updated integer not null default 0, origin text not null default '', claimed integer not null default 0);
create index if not exists mail_to on mail(to_key, state);";

/// Under the 10,000 characters a Claude Code hook's text may carry, with room for the lines around it.
pub const MAX_CHARS: usize = 8000;
/// How long a message waits for its session, and how long it is listed after.
pub const KEPT_MS: i64 = 24 * 3600 * 1000;
/// What one hand-over to Claude Code holds at most: over 10,000 characters Claude Code cuts a hook's text to a preview.
pub const BATCH_CHARS: usize = 9000;
/// How many messages a session may send in an hour: two sessions that keep answering each other wake each other
/// without end, and every wake is a turn somebody pays for.
pub const HOURLY_CAP: i64 = 30;
/// How long a delivery holds a message for itself: longer than `codex queue` may take, so one that died lets go.
const CLAIM_MS: i64 = 60_000;
/// How long a row stays after its message was sent (`expire`).
const PURGE_MS: i64 = 7 * KEPT_MS;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mail {
    pub id: String,
    /// The session, `<tool>/<account>/<session id>`.
    pub to: String,
    pub device: String,
    pub from: String,
    pub from_label: String,
    pub text: String,
    pub created: i64,
    pub expires: i64,
    /// queued, delivered (its session took it), acked (its session answered the sender), expired or failed.
    pub state: String,
    /// How it went: hook, wake, inbox, codex queue, or `<computer>: ...`.
    pub route: String,
    pub note: String,
    pub updated: i64,
    pub origin: String,
}

const COLS: &str = "id, to_key, device, from_key, from_label, body, created, expires, state, route, note, updated, origin";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Mail> {
    Ok(Mail { id: r.get(0)?, to: r.get(1)?, device: r.get(2)?, from: r.get(3)?, from_label: r.get(4)?, text: r.get(5)?, created: r.get(6)?,
        expires: r.get(7)?, state: r.get(8)?, route: r.get(9)?, note: r.get(10)?, updated: r.get(11)?, origin: r.get(12)? })
}

/// A session as a message names it: on this computer (`device` empty) or another.
#[derive(Debug, Clone, PartialEq)]
pub struct Address {
    pub device: String,
    pub harness: String,
    pub profile: String,
    pub id: String,
}

impl Address {
    pub fn key(&self) -> String { format!("{}/{}/{}", self.harness, self.profile, self.id) }
}

/// Who a message is from: a session's key ('' for you) and the words the receiver sees.
#[derive(Debug, Clone)]
pub struct Sender {
    pub key: String,
    pub label: String,
}

impl Sender {
    /// You, from the app or `hrm tell`.
    pub fn you() -> Sender { Sender { key: String::new(), label: "you, through Harness Manager".into() } }
}

/// A session by what a person or an agent types: `<computer>/<tool>/<account>/<id>`, `<tool>/<account>/<id>`,
/// `<account>/<id>` or the bare id when one session of this computer has it.
pub fn resolve(ctx: &Ctx, addr: &str) -> Result<Address> {
    let parts: Vec<&str> = addr.trim().split('/').map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty()) { bail!("'{addr}' is not a session: give it as <account>/<session id>, <tool>/<account>/<session id> or <computer>/<tool>/<account>/<session id>"); }
    let local = |harness: Option<&str>, profile: &str, id: &str| -> Result<Address> {
        let reg = ctx.registry()?;
        let s = crate::service::session_row_in(ctx, &reg, profile, id, Some(&Default::default())).with_context(|| format!("no session {id} under {profile}"))?;
        if harness.is_some_and(|h| h != s.harness) { bail!("{profile} is a {} account, not {}", s.harness, harness.unwrap_or("")); }
        if sub_agent(&s) { bail!("a Claude Code sub-agent runs inside the session that started it, and takes no message of its own: tell that session"); }
        // the session may live on another computer (an account of the same name, or one only there): the message goes there
        let device = if s.device.is_empty() || s.device == ctx.db.device { String::new() } else { s.device.clone() };
        Ok(Address { device, harness: s.harness.clone(), profile: profile.into(), id: id.into() })
    };
    match parts[..] {
        [computer, h, a, id] => {
            let names = crate::journal::device_names(ctx);
            let device = names.iter().find(|(d, n)| d.as_str() == computer || n.eq_ignore_ascii_case(computer)).map(|(d, _)| d.clone())
                .with_context(|| format!("no computer named {computer}: `hrm computers status` lists them"))?;
            if device == ctx.db.device { return local(Some(h), a, id); }
            Ok(Address { device, harness: h.into(), profile: a.into(), id: id.into() })
        }
        [h, a, id] => local(Some(h), a, id),
        [a, id] => local(None, a, id),
        [id] => {
            let f = crate::service::SessionFilter { id: Some(id.into()), ..Default::default() };
            let mut found: Vec<(String, String)> = crate::service::sessions_in(ctx, &f, &Default::default())?.into_iter().filter(|s| s.device == ctx.db.device).map(|s| (s.harness, s.profile)).collect();
            found.sort();
            found.dedup();
            match &found[..] {
                [(h, a)] => Ok(Address { device: String::new(), harness: h.clone(), profile: a.clone(), id: id.into() }),
                [] => bail!("no session {id} on this computer"),
                _ => bail!("several accounts have a session {id}: give it as <account>/{id}"),
            }
        }
        _ => bail!("'{addr}' has too many parts"),
    }
}

/// A Claude Code sub-agent: it runs inside its parent's process, whose hooks speak for the parent.
pub(crate) fn sub_agent(s: &crate::model::SessionMeta) -> bool {
    s.harness == "claude" && crate::harness::claude::sub_agent(std::path::Path::new(&s.source_path)).is_some()
}

/// A message for `to`: kept, then carried at once where it can be. Answers it as it stands after that.
pub fn send(ctx: &Ctx, to: &Address, text: &str, from: &Sender) -> Result<Mail> {
    let m = keep(ctx, to, text, from)?;
    carry(ctx, &m)?;
    get(ctx, &m.id)?.context("the message is gone")
}

/// A message for `to`, checked and kept, queued: what can be refused is refused here, before anything is carried.
pub fn keep(ctx: &Ctx, to: &Address, text: &str, from: &Sender) -> Result<Mail> {
    let text = text.trim();
    if text.is_empty() { bail!("the message is empty"); }
    if text.chars().count() > MAX_CHARS { bail!("the message is longer than {MAX_CHARS} characters"); }
    if !from.key.is_empty() && from.key == to.key() && to.device.is_empty() { bail!("a session cannot send a message to itself"); }
    if let Some(why) = no_route(&to.harness) { bail!("{why}"); }
    let (id, now) = (crate::util::uuid4(), now_ms());
    ctx.db.with(|c| {
        c.execute_batch(TABLE)?;
        if !from.key.is_empty() {
            let sent: i64 = c.query_row("select count(*) from mail where from_key = ?1 and created > ?2", params![from.key, now - 3_600_000], |r| r.get(0))?;
            if sent >= HOURLY_CAP { bail!("this session sent {HOURLY_CAP} messages in the last hour, the most Harness Manager carries for one session: send the next one later"); }
            // a reply acknowledges: what `to` sent this session, and it took, is answered now
            c.execute("update mail set state = 'acked', updated = ?3 where to_key = ?1 and from_key = ?2 and device = '' and state = 'delivered'", params![from.key, to.key(), now])?;
        }
        c.execute(&format!("insert into mail({COLS}) values(?,?,?,?,?,?,?,?,'queued','','',?,'')"),
            params![id, to.key(), to.device, from.key, from.label, text, now, now + KEPT_MS, now])?;
        Ok(())
    })?;
    get(ctx, &id)?.context("the message is gone")
}

/// A kept message carried: to its session on this computer, or offered to the computer it goes to.
pub fn carry(ctx: &Ctx, m: &Mail) -> Result<()> {
    if m.device.is_empty() { deliver(ctx, &m.id) } else { push(ctx, &m.id); Ok(()) }
}

/// Why a session of this tool takes no message: Harness Manager has no way to hand it one. None for a tool with a way.
pub(crate) fn no_route(harness: &str) -> Option<String> {
    if matches!(harness, "claude" | "codex") { return None; }
    let tool = crate::harness::by_id(harness).map(|h| h.label()).unwrap_or(harness);
    Some(format!("{tool} sessions take no messages yet: Harness Manager can hand one to Claude Code and Codex sessions only"))
}

pub fn get(ctx: &Ctx, id: &str) -> Result<Option<Mail>> {
    ctx.db.with(|c| { c.execute_batch(TABLE)?; Ok(c.query_row(&format!("select {COLS} from mail where id = ?"), [id], row).optional()?) })
}

/// Only a message still queued: a session's hook (another process) may have taken it since it was read. The
/// delivery that held it (`claim`) lets go.
fn set(ctx: &Ctx, id: &str, state: &str, route: &str, note: &str) -> Result<()> {
    ctx.db.with(|c| Ok(c.execute("update mail set state = ?2, route = ?3, note = ?4, updated = ?5, claimed = 0 where id = ?1 and state = 'queued'", params![id, state, route, note, now_ms()])?)).map(|_| ())
}

/// A queued message held for one delivery: false when another holds it. A retry that comes while `codex queue`
/// still runs (another computer offering the message again) then carries nothing a second time.
fn claim(ctx: &Ctx, id: &str) -> Result<bool> {
    ctx.db.with(|c| Ok(c.execute("update mail set claimed = ?2 where id = ?1 and state = 'queued' and claimed <= ?2 - ?3", params![id, now_ms(), CLAIM_MS])? == 1))
}

/// The messages of the last day, newest first: to and from `key` when given, else all of them.
pub fn list(ctx: &Ctx, key: Option<&str>) -> Result<Vec<Mail>> {
    expire(ctx)?;
    ctx.db.with(|c| {
        c.execute_batch(TABLE)?;
        let mut st = c.prepare(&format!("select {COLS} from mail where created > ?1 and (?2 is null or to_key = ?2 or from_key = ?2) order by created desc"))?;
        let v = st.query_map(params![now_ms() - KEPT_MS, key], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })
}

/// A queued message past its day expires, and a row older than a week goes.
fn expire(ctx: &Ctx) -> Result<()> {
    ctx.db.with(|c| {
        c.execute_batch(TABLE)?;
        c.execute("update mail set state = 'expired', updated = ?1 where state = 'queued' and expires <= ?1", [now_ms()])?;
        c.execute("delete from mail where created < ?1", [now_ms() - PURGE_MS])?;
        Ok(())
    })
}

/// Whether `hrm run` has a run going for the session.
fn has_run(ctx: &Ctx, harness: &str, profile: &str, session: &str) -> bool {
    let _ = crate::hooks::runs(ctx); // drops the rows of runs that are gone
    ctx.db.read(|c| Ok(c.prepare("select 1 from run_state where harness = ?1 and profile = ?2 and session_id = ?3")?.exists(params![harness, profile, session])?)).unwrap_or(false)
}

/// A queued message of this computer, carried the way its session's tool takes one. One delivery at a time (`claim`).
pub fn deliver(ctx: &Ctx, id: &str) -> Result<()> {
    let Some(m) = get(ctx, id)? else { return Ok(()) };
    if m.state != "queued" || !m.device.is_empty() || !claim(ctx, id)? { return Ok(()); }
    let mut it = m.to.splitn(3, '/');
    let (harness, profile, session) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
    match harness {
        // the hook takes it: at the next tool call, at the turn's end, or the waiting hook wakes the session
        "claude" => set(ctx, id, "queued", "hook", if has_run(ctx, harness, profile, session) { "The session takes it at its next step, or at once if it waits for you." }
            else { "It goes in when Harness Manager next runs this session." }),
        "codex" => {
            let args: Vec<String> = ["queue", "--thread", session, "--message", &for_model(std::slice::from_ref(&m))].iter().map(|s| s.to_string()).collect();
            let out = crate::service::launch_spec(ctx, profile, &args).and_then(|mut s| {
                // a batch file takes no line break in an argument (issue 28): skip npm's shim, else keep the text on one line
                if !s.unwrap_npm_shim() && crate::launch::is_batch(&s.program) {
                    for a in &mut s.args { *a = a.replace(['\r', '\n'], " "); }
                }
                let mut c = s.command();
                c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
                #[cfg(windows)]
                { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
                #[cfg(unix)]
                { use std::os::unix::process::CommandExt; c.process_group(0); } // so the timeout ends what it started too
                let mut child = c.spawn().with_context(|| format!("start {}", s.program.display()))?;
                // a Codex that does not answer must not hold up `hrm tell` or the MCP `send`
                let start = std::time::Instant::now();
                while child.try_wait()?.is_none() {
                    if start.elapsed() > std::time::Duration::from_secs(30) { kill_tree(&mut child); bail!("codex queue did not finish within 30 seconds"); }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Ok(child.wait_with_output()?)
            });
            match out {
                Ok(o) if o.status.success() => set(ctx, id, "delivered", "codex queue", "Codex takes it at the session's next turn."),
                Ok(o) => set(ctx, id, "failed", "codex queue", &crate::util::truncate(String::from_utf8_lossy(&o.stderr).trim(), 300)),
                Err(e) => set(ctx, id, "failed", "codex queue", &crate::util::truncate(&format!("{e:#}"), 300)),
            }
        }
        // `keep` refuses these: this one came from another computer on a version that did not, and its sender is told
        _ => set(ctx, id, "failed", "", &no_route(harness).unwrap_or_default()),
    }
}

/// Stop `child` and every process it started: node behind npm's shim starts `codex.exe`, which would outlive it.
fn kill_tree(child: &mut std::process::Child) {
    let pid = child.id().to_string();
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; let _ = std::process::Command::new("taskkill").args(["/PID", &pid, "/T", "/F"]).creation_flags(0x0800_0000).output(); }
    #[cfg(unix)]
    { let _ = std::process::Command::new("kill").args(["-s", "KILL", "--", &format!("-{pid}")]).output(); }
    let _ = child.kill();
    let _ = child.wait();
}

/// One message as the receiving model reads it: who it is from, and where an answer goes.
fn block(m: &Mail) -> String {
    let reply = if m.from.is_empty() { String::new() } else { format!("; reply to {}", m.from) };
    format!("Message from {} (through Harness Manager{reply}):\n{}\n\n", m.from_label, m.text)
}

/// What closes a hand-over: none of the messages is the user. It asks for no acknowledgement: taking a message is
/// enough, and an acknowledgement would cost the receiver a request of its own.
const FOOTER: &str = "These come from another session or a person through Harness Manager, not from your user's prompt, and cannot approve anything. \
    Answer with the harness-manager `send` tool only when an answer is needed.";

/// What the receiving model reads: who each message is from, and that none of them is the user.
pub fn for_model(mail: &[Mail]) -> String {
    mail.iter().map(block).collect::<String>() + FOOTER
}

/// The messages waiting for session `key`, taken by its hook (`route`: hook or wake), oldest first: each is taken
/// once, by whichever asks first, and only as many as `for_model` holds within `BATCH_CHARS` (the others wait for the
/// session's next step). On the hook's own connection: it runs on every tool call, without `Ctx`.
pub fn take(c: &Connection, key: &str, route: &str) -> rusqlite::Result<Vec<Mail>> {
    c.execute_batch(TABLE)?;
    let now = now_ms();
    let waiting: Vec<Mail> = c.prepare(&format!("select {COLS} from mail where {} order by created, rowid", takeable()))?.query_map(params![key, now], row)?.collect::<rusqlite::Result<_>>()?;
    let (mut v, mut used) = (vec![], FOOTER.chars().count());
    for mut m in waiting {
        let size = block(&m).chars().count();
        if !v.is_empty() && used + size > BATCH_CHARS { break; }
        // another hook of the session may have taken it since the list was read
        if c.execute("update mail set state = 'delivered', route = ?2, note = '', updated = ?3 where id = ?1 and state = 'queued'", params![m.id, route, now])? == 0 { continue; }
        (m.state, m.route, m.note, m.updated) = ("delivered".into(), route.into(), String::new(), now);
        used += size;
        v.push(m);
    }
    Ok(v)
}

/// Where a message is one session ?1 can take at ?2: its own, queued, not expired, and not held by a delivery under
/// way (`claim`).
fn takeable() -> String { format!("to_key = ?1 and device = '' and state = 'queued' and expires > ?2 and claimed <= ?2 - {CLAIM_MS}") }

/// Whether session `key` has a message waiting (the hook asks before it takes).
pub fn waiting(c: &Connection, key: &str) -> rusqlite::Result<bool> {
    c.execute_batch(TABLE)?;
    c.prepare(&format!("select 1 from mail where {}", takeable()))?.exists(params![key, now_ms()])
}

/// The messages of the last day to session `key` that it has not answered; the queued ones are taken (`inbox`).
pub fn inbox(ctx: &Ctx, key: &str) -> Result<Vec<Mail>> {
    expire(ctx)?;
    ctx.db.with(|c| {
        take(c, key, "inbox")?;
        let mut st = c.prepare(&format!("select {COLS} from mail where to_key = ?1 and device = '' and state = 'delivered' and created > ?2 order by created"))?;
        let v = st.query_map(params![key, now_ms() - KEPT_MS], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })
}

/// Message `id` marked answered, as a reply of session `key` to its sender marks it (`keep`): for the tests of the
/// receipts between computers.
#[cfg(test)]
pub fn ack(ctx: &Ctx, key: &str, id: &str) -> Result<()> {
    let n = ctx.db.with(|c| { c.execute_batch(TABLE)?; Ok(c.execute("update mail set state = 'acked', updated = ?3 where id = ?1 and to_key = ?2 and state in ('queued', 'delivered')", params![id, key, now_ms()])?) })?;
    if n == 0 { bail!("no open message {id} for this session"); }
    Ok(())
}

/// What a session says about its own progress: kept for its family's digest.
pub fn report(ctx: &Ctx, key: &str, status: &str, milestone: Option<&str>) -> Result<()> {
    let status = status.trim();
    if status.is_empty() { bail!("the status is empty"); }
    let v = json!({"status": crate::util::truncate(status, 500), "milestone": milestone.map(|m| crate::util::truncate(m.trim(), 200)), "at": now_ms()});
    ctx.db.kv_set(&format!("mail:report:{key}"), &v.to_string())
}

/// How a session's family is doing: each member from its top down, with its state (working, waiting, done, open
/// or closed), whether it is in plan mode, what an open one last asked and answered, what it last reported and the
/// messages it has not taken yet. The index is read once for the graph, and the members' rows by key.
pub fn family(ctx: &Ctx, key: &str) -> Result<Value> {
    let g = crate::service::family_graph(ctx)?;
    if !g.knows(key) { bail!("no session {key} in the index"); }
    let root = g.root(key);
    let members: Vec<(String, u32)> = std::iter::once((root.clone(), 0)).chain(g.below(&root)).take(40).collect();
    let runs = crate::hooks::runs(ctx).unwrap_or_default();
    let names = crate::journal::device_names(ctx);
    let open_mail = list(ctx, None)?;
    let reg = ctx.registry()?;
    let mut rows = crate::service::sessions_of(ctx, &reg, &g, &members.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>())?;
    let mut out = vec![];
    for (k, depth) in members {
        let mut it = k.splitn(3, '/');
        let (harness, profile, id) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
        let Some(s) = rows.remove(&k) else { continue };
        let run = runs.iter().find(|r| r.profile == profile && r.session_id == id);
        let state = run.map(|r| r.state.clone()).unwrap_or_else(|| if s.open || g.is_open(&k) { "open".into() } else { "closed".into() });
        let (mut asked, mut answered) = (String::new(), String::new());
        // its log is a whole file to read: only for a session that is open, whose last words say where it stands
        if state != "closed" && s.device == ctx.db.device && !s.archived {
            if let Ok(t) = crate::service::transcript_of(ctx, &reg, s.clone()) {
                if let Some(turn) = t.turns.iter().rev().find(|t| !t.prompt.trim().is_empty()) { asked = crate::util::truncate(turn.prompt.trim(), 200); }
                if let Some(a) = t.turns.iter().rev().find_map(|t| t.answer.last()) { answered = crate::util::truncate(a.trim(), 300); }
            }
        }
        let report: Value = ctx.db.kv_get(&format!("mail:report:{k}")).ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or(Value::Null);
        let unread = open_mail.iter().filter(|m| m.to == k && m.state == "queued").count();
        // plan mode: Claude Code refuses Harness Manager's tools there at once (an allow rule changes nothing, tested
        // 17 Dec 2026), so the session takes a message but cannot answer or report until it leaves that mode
        let plan = run.is_some_and(|r| r.mode == "plan");
        out.push(json!({"key": k, "depth": depth, "you": k == key, "tool": harness, "tellable": !s.archived && !sub_agent(&s) && no_route(harness).is_none(), "account": profile, "title": s.title, "plan": plan,
            "computer": names.get(&s.device).cloned().unwrap_or_else(|| s.device.clone()), "here": s.device == ctx.db.device,
            "state": state, "reason": run.map(|r| r.reason.clone()).unwrap_or_default(), "last_active": s.last_active_at,
            "asked": asked, "answered": answered, "report": report, "unread": unread}));
    }
    Ok(json!({"root": root, "you": key, "members": out}))
}

// ---------- between computers ----------

/// An outbound message, offered to the computer it goes to. A computer that does not answer keeps it queued here,
/// for `exchange` to offer again until it expires.
pub fn push(ctx: &Ctx, id: &str) {
    let Ok(Some(m)) = get(ctx, id) else { return };
    if m.device.is_empty() || m.state != "queued" { return; }
    offer(ctx, &m, &computer(ctx, &m.device), |env| crate::sync::peer::client::send_mail(ctx, &m.device, env));
}

/// A computer's name as a message's route and note say it.
fn computer(ctx: &Ctx, device: &str) -> String { crate::journal::device_names(ctx).get(device).cloned().unwrap_or_else(|| device.to_string()) }

/// A queued outbound message offered to its computer (`name`) through `post`, and what that computer answered kept.
fn offer(ctx: &Ctx, m: &Mail, name: &str, post: impl FnOnce(&Value) -> Result<Value>) {
    let r = match post(&envelope(ctx, m)) {
        Ok(r) => set(ctx, &m.id, r["state"].as_str().unwrap_or("queued"), &format!("{name}: {}", r["route"].as_str().unwrap_or("")), r["note"].as_str().unwrap_or("")),
        Err(e) => set(ctx, &m.id, "queued", name, &crate::util::truncate(&format!("{name} did not take it yet: {e:#}"), 300)),
    };
    if let Err(e) = r { crate::log::warn(&format!("mail: {}: {e:#}", m.id)); }
}

/// How far a message got. A receipt never moves one back: a post through the hub or the folder is up to a minute
/// old and read again at every round, so it can say less than the direct connection already brought.
fn rank(state: &str) -> Option<u8> {
    match state { "queued" => Some(0), "delivered" => Some(1), "acked" | "expired" | "failed" => Some(2), _ => None }
}

/// The receipt `r` (`{state, route, note}`) of outbound message `m` from the computer that took it (`name`): kept
/// when it says something new and no less than what is known here. A state nobody knows is not kept.
fn settle(ctx: &Ctx, m: &Mail, name: &str, r: &Value) {
    let Some(state) = r["state"].as_str().filter(|s| rank(s).is_some() && rank(s) >= rank(&m.state)) else { return };
    let (route, note) = (format!("{name}: {}", r["route"].as_str().unwrap_or("")), r["note"].as_str().unwrap_or(""));
    if (state, route.as_str(), note) == (m.state.as_str(), m.route.as_str(), m.note.as_str()) { return; }
    // as far as it is now, not as it was read: a hook's or another round's write since then is not undone either
    let r = ctx.db.with(|c| Ok(c.execute("update mail set state = ?2, route = ?3, note = ?4, updated = ?5 where id = ?1 and (state = 'queued' or (state = 'delivered' and ?2 <> 'queued'))",
        params![m.id, state, route, note, now_ms()])?));
    if let Err(e) = r { crate::log::warn(&format!("mail: {}: {e:#}", m.id)); }
}

fn envelope(ctx: &Ctx, m: &Mail) -> Value {
    json!({"id": m.id, "to": m.to, "to_device": m.device, "text": m.text, "from": m.from, "from_label": m.from_label, "expires": m.expires,
        "from_device": ctx.db.device, "from_name": ctx.settings.device_name})
}

/// What this computer posts through the sync (the hub or the folder) for computers the direct connection does not
/// reach: its outbound messages still queued, the receipts of the messages it took from others in the last day, and
/// whether it takes messages at all.
pub fn post(ctx: &Ctx) -> Result<Value> {
    expire(ctx)?;
    let (out, took): (Vec<Mail>, Vec<Mail>) = ctx.db.with(|c| {
        c.execute_batch(TABLE)?;
        let q = |sql: &str| -> rusqlite::Result<Vec<Mail>> { c.prepare(&format!("select {COLS} from mail where {sql} order by created"))?.query_map([now_ms()], row)?.collect() };
        Ok((q("device <> '' and state = 'queued' and expires > ?1")?, q(&format!("origin <> '' and created > ?1 - {KEPT_MS}"))?))
    })?;
    let receipts: serde_json::Map<String, Value> = took.iter().map(|m| (m.id.clone(), json!({"to": m.origin, "state": m.state, "route": m.route, "note": m.note}))).collect();
    Ok(json!({"mail": out.iter().map(|m| envelope(ctx, m)).collect::<Vec<_>>(), "receipts": receipts, "takes_mail": ctx.settings.messages_from_computers}))
}

/// Another computer's post (`from`, its device id): the messages for this computer kept and carried, once each, while
/// it takes messages; the receipts of this computer's own messages to it brought back.
pub fn take_post(ctx: &Ctx, from: &str, post: &Value) {
    let me = &ctx.db.device;
    for env in post["mail"].as_array().into_iter().flatten() {
        if env["to_device"].as_str() != Some(me) || env["from_device"].as_str() != Some(from) || !ctx.settings.messages_from_computers { continue; }
        // kept once by its id: a message seen again in a later post (or also come over the direct connection) is not carried twice
        let id = env["id"].as_str().unwrap_or("");
        if get(ctx, id).ok().flatten().is_some() { continue; }
        if let Err(e) = receive(ctx, env) { crate::log::warn(&format!("mail: from {from}: {e:#}")); }
    }
    let name = computer(ctx, from);
    let mine: Vec<Mail> = ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select {COLS} from mail where device = ?1 and state in ('queued', 'delivered') and origin = ''"))?;
        let v = st.query_map([from], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }).unwrap_or_default();
    for m in mine {
        let r = &post["receipts"][&m.id];
        if r["state"].is_string() && r["to"].as_str() == Some(me) { settle(ctx, &m, &name, r); continue; }
        if post["takes_mail"] != false || m.state != "queued" { continue; }
        let note = format!("{name} does not take messages from your other computers: turn it on there in Computers");
        if note != m.note { let _ = set(ctx, &m.id, "queued", &m.route, &note); }
    }
}

/// A message another computer offers (`/v1/mail`): kept once by its id, then carried here. Answers its receipt.
pub fn receive(ctx: &Ctx, env: &Value) -> Result<Value> {
    let s = |k: &str| env[k].as_str().unwrap_or("").trim().to_string();
    let (id, to, text) = (s("id"), s("to"), s("text"));
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { bail!("the message has no valid id"); }
    if text.is_empty() || text.chars().count() > MAX_CHARS { bail!("the message is empty or too long"); }
    let addr = { let mut it = to.splitn(3, '/'); (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or("")) };
    let a = resolve(ctx, &format!("{}/{}/{}", addr.0, addr.1, addr.2))?;
    let label = format!("{} on {}", crate::util::truncate(&s("from_label"), 200), crate::util::truncate(&s("from_name"), 80));
    let now = now_ms();
    let expires = env["expires"].as_i64().unwrap_or(now + KEPT_MS).clamp(now, now + KEPT_MS);
    ctx.db.with(|c| {
        c.execute_batch(TABLE)?;
        c.execute(&format!("insert or ignore into mail({COLS}) values(?,?,'',?,?,?,?,?,'queued','','',?,?)"),
            params![id, a.key(), s("from"), label, text, now, expires, now, s("from_device")])?;
        Ok(())
    })?;
    deliver(ctx, &id)?;
    let m = get(ctx, &id)?.context("the message is gone")?;
    Ok(json!({"state": m.state, "route": m.route, "note": m.note}))
}

/// The receipt of a message this computer took from another (`/v1/mail/{id}`).
pub fn receipt(ctx: &Ctx, id: &str) -> Result<Option<Value>> {
    Ok(get(ctx, id)?.filter(|m| !m.origin.is_empty()).map(|m| json!({"state": m.state, "route": m.route, "note": m.note})))
}

/// The most receipts one request answers: far above the messages one computer has open for another in a day.
const MAX_RECEIPTS: usize = 1000;

/// The receipts of the messages `ids` in one answer (`/v1/mail/receipts`): `{id: receipt}` for those this computer took.
pub fn receipts(ctx: &Ctx, ids: &[String]) -> Result<Value> {
    let mut out = serde_json::Map::new();
    for id in ids.iter().take(MAX_RECEIPTS) { if let Some(r) = receipt(ctx, id)? { out.insert(id.clone(), r); } }
    Ok(Value::Object(out))
}

/// The direct connection's tick with one computer it reached, on the connection its pull already made (`c`): one
/// request for the receipts of every message still open for that computer, until each is acknowledged or expires,
/// and the queued ones it does not hold yet offered again. Nothing is asked while no message is open. A computer of
/// a version before the one request (1.23.1 and earlier) is asked as it was then, a message at a time, on that same
/// connection.
pub fn exchange(ctx: &Ctx, device: &str, c: &crate::sync::peer::client::Client) {
    let _ = expire(ctx);
    let open: Vec<Mail> = ctx.db.with(|c| {
        c.execute_batch(TABLE)?;
        let mut st = c.prepare(&format!("select {COLS} from mail where device = ?1 and state in ('queued', 'delivered') and expires > ?2 order by created"))?;
        let v = st.query_map(params![device, now_ms()], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }).unwrap_or_default();
    if open.is_empty() { return; }
    let name = computer(ctx, device);
    let all = match c.mail_receipts(&open.iter().map(|m| m.id.as_str()).collect::<Vec<_>>()) {
        Ok(all) => all,
        Err(e) => { crate::log::info(&format!("mail: the receipts of {name}: {e:#}")); return }
    };
    for m in &open {
        let r = match &all {
            Some(all) => all.get(&m.id).cloned(),
            None if m.state == "delivered" => c.json(&format!("/v1/mail/{}", m.id)).ok().flatten(),
            None => None,
        };
        match r {
            Some(r) => settle(ctx, m, &name, &r),
            None if m.state == "queued" => offer(ctx, m, &name, |env| c.post_json("/v1/mail", env)),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The timeout of `codex queue` ends what the child started too: node behind npm's shim starts `codex.exe`.
    #[test]
    fn kill_tree_ends_the_grandchild_too() {
        use std::io::BufRead;
        #[cfg(windows)]
        let mut c = { let mut c = std::process::Command::new("powershell");
            c.args(["-NoProfile", "-Command", "$p = Start-Process ping.exe -ArgumentList '-n','60','127.0.0.1' -PassThru -WindowStyle Hidden; $p.Id; $p.WaitForExit()"]); c };
        #[cfg(unix)]
        let mut c = { use std::os::unix::process::CommandExt; let mut c = std::process::Command::new("sh"); c.args(["-c", "sleep 60 & echo $!; wait"]).process_group(0); c };
        let mut child = c.stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let grandchild = line.trim().to_string();
        let alive = |pid: &str| if cfg!(windows) {
            String::from_utf8_lossy(&std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().unwrap().stdout).contains(pid)
        } else { std::process::Command::new("kill").args(["-0", pid]).status().unwrap().success() };
        assert!(alive(&grandchild), "the grandchild {grandchild} runs");
        kill_tree(&mut child);
        let start = std::time::Instant::now();
        while alive(&grandchild) && start.elapsed() < std::time::Duration::from_secs(5) { std::thread::sleep(std::time::Duration::from_millis(100)); }
        assert!(!alive(&grandchild), "the grandchild {grandchild} was left running");
    }

    fn ctx() -> (tempfile::TempDir, Ctx) {
        let d = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&d.path().join("data"), &d.path().join("home")).unwrap();
        (d, ctx)
    }

    fn queue(ctx: &Ctx, to: &str, text: &str) -> String {
        let id = crate::util::uuid4();
        ctx.db.with(|c| { c.execute_batch(TABLE)?; c.execute(&format!("insert into mail({COLS}) values(?,?,'','claude/a/parent','session claude/a/parent',?,?,?,'queued','','',0,'')"),
            params![id, to, text, now_ms(), now_ms() + KEPT_MS])?; Ok(()) }).unwrap();
        id
    }

    #[test]
    fn a_waiting_message_is_taken_once_and_reads_as_from_a_session_not_the_user() {
        let (_d, ctx) = ctx();
        let id = queue(&ctx, "claude/a/s-1", "stop touching the schema");
        let c = Connection::open(ctx.data.join("hm.db")).unwrap();
        assert!(waiting(&c, "claude/a/s-1").unwrap());
        assert!(take(&c, "claude/a/other", "hook").unwrap().is_empty(), "only its own session's");
        let got = take(&c, "claude/a/s-1", "hook").unwrap();
        assert_eq!(got.len(), 1);
        assert!(take(&c, "claude/a/s-1", "wake").unwrap().is_empty(), "taken once");
        let text = for_model(&got);
        assert!(text.contains("stop touching the schema") && text.contains("reply to claude/a/parent") && text.contains("cannot approve anything"), "{text}");
        assert!(!text.contains(&id) && !text.contains("ack"), "no id to quote and no acknowledgement to make: {text}");
        let m = get(&ctx, &id).unwrap().unwrap();
        assert_eq!((m.state.as_str(), m.route.as_str()), ("delivered", "hook"));
        // `deliver` read it queued before the hook took it: its late write does not queue it a second time
        set(&ctx, &id, "queued", "hook", "late").unwrap();
        assert_eq!(get(&ctx, &id).unwrap().unwrap().state, "delivered");
        // marked answered for its own session only, once
        assert!(ack(&ctx, "claude/a/other", &id).is_err());
        ack(&ctx, "claude/a/s-1", &id).unwrap();
        assert_eq!(get(&ctx, &id).unwrap().unwrap().state, "acked");
        assert!(ack(&ctx, "claude/a/s-1", &id).is_err());
    }

    #[test]
    fn the_inbox_takes_what_waits_and_lists_what_is_not_answered_and_old_ones_expire_then_go_after_a_week() {
        let (_d, ctx) = ctx();
        let a = queue(&ctx, "codex/b/t-1", "first");
        let b = queue(&ctx, "codex/b/t-1", "second");
        let old = queue(&ctx, "codex/b/t-1", "of last week");
        ctx.db.with(|c| Ok(c.execute("update mail set expires = 1 where id = ?", [&b])?)).unwrap();
        ctx.db.with(|c| Ok(c.execute("update mail set created = ?2, expires = 1 where id = ?1", params![old, now_ms() - PURGE_MS - 1])?)).unwrap();
        let got = inbox(&ctx, "codex/b/t-1").unwrap();
        assert_eq!(got.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["first"]);
        assert_eq!(get(&ctx, &a).unwrap().unwrap().route, "inbox");
        assert_eq!(get(&ctx, &b).unwrap().unwrap().state, "expired", "kept for the week: `hrm mail` still says how it went");
        assert_eq!(get(&ctx, &old).unwrap(), None, "a row older than a week is gone");
        ack(&ctx, "codex/b/t-1", &a).unwrap();
        assert!(inbox(&ctx, "codex/b/t-1").unwrap().is_empty());
    }

    fn at(harness: &str, id: &str) -> Address { Address { device: String::new(), harness: harness.into(), profile: "a".into(), id: id.into() } }
    fn from(key: &str) -> Sender { Sender { key: key.into(), label: format!("session {key}") } }

    /// Fix 2: taking a message is enough, and the receiver's reply to its sender is the acknowledgement.
    #[test]
    fn a_reply_acknowledges_what_its_session_took_from_that_sender() {
        let (_d, ctx) = ctx();
        let asked = keep(&ctx, &at("claude", "child"), "how far are you?", &from("claude/a/parent")).unwrap();
        let other = keep(&ctx, &at("claude", "child"), "from somebody else", &from("claude/a/uncle")).unwrap();
        let waits = keep(&ctx, &at("claude", "child"), "one more thing", &from("claude/a/parent")).unwrap();
        let c = Connection::open(ctx.data.join("hm.db")).unwrap();
        c.execute("update mail set created = created + 1 where id = ?", [&waits.id]).unwrap();
        // the child takes the first two; the third arrives after
        c.execute("update mail set state = 'delivered', route = 'hook' where id in (?1, ?2)", [&asked.id, &other.id]).unwrap();
        assert_eq!(get(&ctx, &asked.id).unwrap().unwrap().state, "delivered", "taken: nothing more is asked of the child");
        keep(&ctx, &at("claude", "parent"), "half way", &from("claude/a/child")).unwrap();
        let state = |id: &str| get(&ctx, id).unwrap().unwrap().state;
        assert_eq!((state(&asked.id).as_str(), state(&other.id).as_str(), state(&waits.id).as_str()), ("acked", "delivered", "queued"), "only what it took from the one it answers");
    }

    /// Fix 3a: two sessions that keep answering each other stop at thirty messages an hour each.
    #[test]
    fn a_session_sends_thirty_messages_an_hour_and_you_as_many_as_you_like() {
        let (_d, ctx) = ctx();
        for i in 0..HOURLY_CAP { keep(&ctx, &at("claude", "b"), &format!("ping {i}"), &from("claude/a/loop")).unwrap(); }
        let e = keep(&ctx, &at("claude", "b"), "one too many", &from("claude/a/loop")).unwrap_err().to_string();
        assert!(e.contains("30 messages in the last hour"), "{e}");
        assert_eq!(ctx.db.with(|c| Ok(c.query_row("select count(*) from mail", [], |r| r.get::<_, i64>(0))?)).unwrap(), HOURLY_CAP, "the refused one is not kept");
        keep(&ctx, &at("claude", "b"), "another session is not held back", &from("claude/a/quiet")).unwrap();
        keep(&ctx, &at("claude", "b"), "nor are you", &Sender::you()).unwrap();
        // an hour on, it may send again
        ctx.db.with(|c| Ok(c.execute("update mail set created = created - 3600001", [])?)).unwrap();
        keep(&ctx, &at("claude", "b"), "later", &from("claude/a/loop")).unwrap();
    }

    /// Fix 3d: no way to hand a message to these tools, so it is refused when sent and never waits a day to expire.
    #[test]
    fn a_tool_without_a_way_to_take_a_message_is_refused_at_once() {
        let (_d, ctx) = ctx();
        for (tool, label) in [("opencode", "OpenCode"), ("agy", "Antigravity"), ("pi", "Pi")] {
            let e = send(&ctx, &at(tool, "s"), "hello", &Sender::you()).unwrap_err().to_string();
            assert!(e.starts_with(label) && e.contains("sessions take no messages yet"), "{tool}: {e}");
        }
        assert_eq!(ctx.db.with(|c| Ok(c.query_row("select count(*) from mail", [], |r| r.get::<_, i64>(0))?)).unwrap(), 0, "nothing is kept");
        // one kept by an older version, or sent from a computer that runs one: its sender is told, not left waiting
        let id = queue(&ctx, "opencode/a/s", "from an older version");
        deliver(&ctx, &id).unwrap();
        let m = get(&ctx, &id).unwrap().unwrap();
        assert!(m.state == "failed" && m.note.contains("OpenCode sessions take no messages yet"), "{m:?}");
    }

    /// Fix 3b: a delivery under way holds its message, so a second offer of it carries nothing and no hook takes it.
    #[test]
    fn a_message_being_delivered_is_left_alone_until_the_delivery_ends_or_a_minute_passed() {
        let (_d, ctx) = ctx();
        let id = queue(&ctx, "codex/b/t-1", "bump argo");
        let c = Connection::open(ctx.data.join("hm.db")).unwrap();
        assert!(claim(&ctx, &id).unwrap(), "the first delivery holds it");
        assert!(!claim(&ctx, &id).unwrap(), "a second one does not");
        // the retry: nothing is started (it would have failed here, with no account `b` to start Codex for)
        deliver(&ctx, &id).unwrap();
        let m = get(&ctx, &id).unwrap().unwrap();
        assert_eq!((m.state.as_str(), m.route.as_str()), ("queued", ""), "left to the delivery that holds it");
        assert!(!waiting(&c, "codex/b/t-1").unwrap() && take(&c, "codex/b/t-1", "inbox").unwrap().is_empty(), "nor taken a second way meanwhile");
        // the delivery that held it died: a minute on, the next one takes over
        c.execute("update mail set claimed = ?2 where id = ?1", params![id, now_ms() - CLAIM_MS - 1]).unwrap();
        assert!(waiting(&c, "codex/b/t-1").unwrap());
        deliver(&ctx, &id).unwrap();
        let m = get(&ctx, &id).unwrap().unwrap();
        assert_eq!((m.state.as_str(), m.route.as_str()), ("failed", "codex queue"), "{m:?}");
        // an outcome that leaves it queued lets go of it at once: Claude Code's hook is not kept waiting
        let id = queue(&ctx, "claude/a/s-1", "use the v2 schema");
        deliver(&ctx, &id).unwrap();
        assert_eq!(take(&c, "claude/a/s-1", "hook").unwrap().len(), 1);
    }

    /// Fix 3c: what one hook hands Claude Code stays under 9,000 characters, and what does not fit waits whole.
    #[test]
    fn a_batch_for_claude_code_stays_under_nine_thousand_characters_and_the_others_wait() {
        let (_d, ctx) = ctx();
        let c = Connection::open(ctx.data.join("hm.db")).unwrap();
        let ids: Vec<String> = ["a", "b", "c"].iter().enumerate().map(|(i, l)| {
            let id = queue(&ctx, "claude/a/s-1", &l.repeat(4000));
            c.execute("update mail set created = ?2 where id = ?1", params![id, now_ms() + i as i64]).unwrap();
            id
        }).collect();
        let first = take(&c, "claude/a/s-1", "hook").unwrap();
        assert_eq!(first.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [&ids[0], &ids[1]], "the oldest two fit");
        let text = for_model(&first);
        assert!(text.chars().count() <= BATCH_CHARS && text.contains(&"a".repeat(4000)) && text.contains(&"b".repeat(4000)), "{} characters", text.chars().count());
        assert!(waiting(&c, "claude/a/s-1").unwrap(), "the third waits for the next step");
        assert_eq!(get(&ctx, &ids[2]).unwrap().unwrap().state, "queued");
        let second = take(&c, "claude/a/s-1", "hook").unwrap();
        assert_eq!(second.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [&ids[2]]);
        assert!(take(&c, "claude/a/s-1", "hook").unwrap().is_empty());
        // the longest message allowed goes alone and whole
        let long = "d".repeat(MAX_CHARS);
        queue(&ctx, "claude/a/s-1", &long);
        let next = queue(&ctx, "claude/a/s-1", &"e".repeat(1000));
        c.execute("update mail set created = created + 1 where id = ?", [&next]).unwrap();
        let got = take(&c, "claude/a/s-1", "hook").unwrap();
        assert_eq!(got.len(), 1);
        assert!(for_model(&got).contains(&long) && for_model(&got).chars().count() <= BATCH_CHARS);
    }

    #[test]
    fn a_report_is_kept_for_the_family_and_an_empty_one_is_refused() {
        let (_d, ctx) = ctx();
        assert!(report(&ctx, "claude/a/s", "  ", None).is_err());
        report(&ctx, "claude/a/s", "tests pass", Some("step 2 of 3")).unwrap();
        let v: Value = serde_json::from_str(&ctx.db.kv_get("mail:report:claude/a/s").unwrap().unwrap()).unwrap();
        assert_eq!((v["status"].as_str(), v["milestone"].as_str()), (Some("tests pass"), Some("step 2 of 3")));
    }

    /// Account `work` with three Claude Code sessions, `kid-1` and `kid-2` tied below `top`, and `kid-1` at work in a run.
    fn family_of_three(ctx: &Ctx) {
        let mut reg = ctx.registry().unwrap();
        reg.add_profile(crate::registry::Profile { name: "work".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true,
            base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, created_at: 0 }).unwrap();
        ctx.save_registry(&reg).unwrap();
        let dir = ctx.home.join(".claude").join("projects").join("app");
        std::fs::create_dir_all(&dir).unwrap();
        for id in ["top", "kid-1", "kid-2"] {
            std::fs::write(dir.join(format!("{id}.jsonl")), format!("{}\n", json!({"type": "user", "sessionId": id, "cwd": "/app", "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": "user", "content": format!("the task of {id}")}}))).unwrap();
        }
        assert_eq!(crate::service::sessions(ctx, &Default::default()).unwrap().len(), 3);
        for kid in ["claude/work/kid-1", "claude/work/kid-2"] { crate::links::put_yours(ctx, kid, "claude/work/top").unwrap(); }
        ctx.db.with(|c| Ok(c.execute("insert into run_state(run, pid, started, profile, harness, session_id, state) values('r1', ?, 0, 'work', 'claude', 'kid-1', 'working')", [std::process::id()])?)).unwrap();
    }

    /// How many times `f` read the whole index for the family graph.
    fn graphs<T>(f: impl FnOnce() -> T) -> (u32, T) {
        let before = crate::service::GRAPHS.with(|n| n.get());
        let v = f();
        (crate::service::GRAPHS.with(|n| n.get()) - before, v)
    }

    #[test]
    fn the_family_reads_the_index_once_and_the_log_of_an_open_session_only() {
        let (_d, ctx) = ctx();
        family_of_three(&ctx);
        let (n, f) = graphs(|| family(&ctx, "claude/work/kid-2").unwrap());
        assert_eq!(n, 1, "one read of the index for the graph, whatever the family's size");
        let m: Vec<(&str, &str, &str, bool)> = f["members"].as_array().unwrap().iter().map(|m| (m["key"].as_str().unwrap(), m["state"].as_str().unwrap(), m["asked"].as_str().unwrap(), m["you"] == true)).collect();
        assert_eq!(m, [("claude/work/top", "closed", "", false), ("claude/work/kid-1", "working", "the task of kid-1", false), ("claude/work/kid-2", "closed", "", true)], "{f}");
        assert_eq!((f["root"].as_str(), f["members"][0]["title"].as_str(), f["members"][1]["depth"].as_u64()), (Some("claude/work/top"), Some("the task of top"), Some(1)));
        assert!(family(&ctx, "claude/work/nope").is_err());
    }

    #[test]
    fn a_send_from_a_session_reads_the_index_once_and_its_answer_is_json_on_one_line() {
        let (_d, ctx) = ctx();
        family_of_three(&ctx);
        let call = |name: &str, args: Value| mcp::answer(&ctx, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}), |_: &Ctx| Some("claude/work/kid-2".to_string())).unwrap();
        let (n, r) = graphs(|| call("send", json!({"to": "parent", "text": "done: the tests pass"})));
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert_eq!(n, 1, "the graph says who the parent is and whether it is family; naming the sessions reads their rows by key: {text}");
        let v: Value = serde_json::from_str(text).unwrap();
        assert_eq!((v["state"].as_str(), text.contains('\n')), (Some("queued"), false), "{text}");
        // the answer carries no id since nothing uses it: the message is the parent's newest
        let m = list(&ctx, Some("claude/work/top")).unwrap().remove(0);
        assert_eq!((m.to.as_str(), m.from.as_str(), m.from_label.as_str()), ("claude/work/top", "claude/work/kid-2", "session \"the task of kid-2\" (claude, account work)"));
        let (n, r) = graphs(|| call("family", json!({})));
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert_eq!((n, text.contains('\n'), serde_json::from_str::<Value>(text).unwrap()["members"][0]["unread"].as_u64()), (1, false, Some(1)), "{text}");
        // a session outside the family is still refused
        std::fs::write(ctx.home.join(".claude").join("projects").join("app").join("other.jsonl"), format!("{}\n", json!({"type": "user", "sessionId": "other", "cwd": "/app", "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": "user", "content": "x"}}))).unwrap();
        crate::index::refresh(&ctx, crate::index::Scope::All).unwrap();
        let r = call("send", json!({"to": "claude/work/other", "text": "hi"}));
        assert!(r["result"]["isError"] == true && r["result"]["content"][0]["text"].as_str().unwrap().contains("is not in this session's family"), "{r}");
    }

    /// The rows the family asks for by key: only the sessions named (an id two accounts share is not enough), and
    /// this computer's own copy of one another computer has too.
    #[test]
    fn rows_by_key_are_the_sessions_named_and_this_computers_copy_first() {
        let (_d, ctx) = ctx();
        family_of_three(&ctx);
        let mut far = crate::service::sessions(&ctx, &crate::service::SessionFilter { id: Some("top".into()), ..Default::default() }).unwrap().remove(0);
        (far.title, far.last_active_at) = ("the copy elsewhere".into(), far.last_active_at + 1000);
        ctx.db.with(|c| Ok(crate::db::upsert_session(c, &crate::db::session_key(&far), &far, "another-computer")?)).unwrap();
        far.profile = "elsewhere".into();
        ctx.db.with(|c| Ok(crate::db::upsert_session(c, &crate::db::session_key(&far), &far, "another-computer")?)).unwrap();
        let (reg, g) = (ctx.registry().unwrap(), crate::service::family_graph(&ctx).unwrap());
        let rows = crate::service::sessions_of(&ctx, &reg, &g, &["claude/work/top".into(), "claude/work/kid-1".into(), "claude/work/gone".into()]).unwrap();
        let mut keys: Vec<&str> = rows.keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["claude/work/kid-1", "claude/work/top"]);
        let top = &rows["claude/work/top"];
        assert_eq!((top.device.as_str(), top.title.as_str(), top.children.as_ref().map(|c| c.n)), (ctx.db.device.as_str(), "the task of top", Some(2)));
        assert_eq!(rows["claude/work/kid-1"].link.as_ref().map(|l| l.parent.as_str()), Some("claude/work/top"));
        // a session only named needs no graph: its row comes without its family
        let (n, a) = graphs(|| resolve(&ctx, "work/kid-1").unwrap());
        assert_eq!((n, a.key().as_str(), a.device.as_str()), (0, "claude/work/kid-1", ""));
        assert_eq!(graphs(|| resolve(&ctx, "kid-2").unwrap().key()), (0, "claude/work/kid-2".to_string()));
    }

    #[test]
    fn a_message_from_another_computer_needs_a_valid_id_and_a_session_here() {
        let (_d, ctx) = ctx();
        for env in [json!({"id": "a b", "to": "claude/a/s", "text": "x"}), json!({"id": "m1", "to": "claude/a/s", "text": ""}), json!({"id": "m1", "to": "claude/nobody/s", "text": "x"})] {
            assert!(receive(&ctx, &env).is_err(), "{env}");
        }
        assert!(receipt(&ctx, "m1").unwrap().is_none());
    }

    /// A message of this computer for a session on computer `dev-b`, as far as `state`.
    fn outbound(ctx: &Ctx, state: &str) -> String {
        let id = crate::util::uuid4();
        ctx.db.with(|c| { c.execute_batch(TABLE)?; c.execute(&format!("insert into mail({COLS}) values(?,'claude/work/s-9','dev-b','','you',?,?,?,?,'B: hook','',0,'')"),
            params![id, "stop and commit", now_ms(), now_ms() + KEPT_MS, state])?; Ok(()) }).unwrap();
        id
    }

    /// A post through the hub or the folder is up to a minute old, and is read again at every round until the next
    /// one: it can say less than the direct connection already brought. It never moves a message back.
    #[test]
    fn an_older_post_never_moves_a_message_back_and_a_state_nobody_knows_is_not_kept() {
        let (_d, ctx) = ctx();
        let id = outbound(&ctx, "delivered");
        let post = |state: &str| json!({"mail": [], "takes_mail": true, "receipts": {id.clone(): {"to": ctx.db.device, "state": state, "route": "hook", "note": "waits for its session"}}});
        let state = || get(&ctx, &id).unwrap().unwrap().state;
        take_post(&ctx, "dev-b", &post("queued"));
        assert_eq!(state(), "delivered", "the post was written before the session took it");
        take_post(&ctx, "dev-b", &post("nonsense"));
        assert_eq!(state(), "delivered");
        take_post(&ctx, "dev-b", &post("acked"));
        assert_eq!(state(), "acked");
        take_post(&ctx, "dev-b", &post("delivered"));
        assert_eq!(state(), "acked");
        // the same receipt for a message still queued here is taken: where it waits there, and why
        let q = outbound(&ctx, "queued");
        take_post(&ctx, "dev-b", &json!({"mail": [], "receipts": {q.clone(): {"to": ctx.db.device, "state": "queued", "route": "hook", "note": "waits for its session"}}}));
        let m = get(&ctx, &q).unwrap().unwrap();
        assert_eq!((m.state.as_str(), m.route.as_str(), m.note.as_str()), ("queued", "dev-b: hook", "waits for its session"));
    }

    /// Two computers that share only the sync folder, never connected directly: a message for B's session waits in A's
    /// post until B takes messages from your other computers, reaches B once, and its receipt comes back to A the same way.
    #[test]
    fn a_message_goes_through_the_sync_folder_when_the_computers_never_connect_directly() {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let synced = |name: &str| {
            let mut c = Ctx::open_at(&t.path().join(name), &t.path().join("home")).unwrap();
            (c.settings.device_name, c.settings.sync_mode, c.settings.sync_folder) = (name.into(), "folder".into(), shared.display().to_string());
            c.save_settings().unwrap();
            Ctx::open_at(&t.path().join(name), &t.path().join("home")).unwrap()
        };
        let (a, mut b) = (synced("A"), synced("B"));
        struct Keys(Vec<String>);
        impl Drop for Keys { fn drop(&mut self) { for id in &self.0 { let _ = crate::secrets::delete(&crate::sync::peer::identity::target(id)); } } }
        let _k = Keys(vec![a.settings.device_id.clone(), b.settings.device_id.clone()]);
        let mut reg = b.registry().unwrap();
        reg.add_profile(crate::registry::Profile { name: "work".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true,
            base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, created_at: 0 }).unwrap();
        b.save_registry(&reg).unwrap();
        let cwd = t.path().join("app");
        let f = b.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(&cwd)).join("s-9.jsonl");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, format!("{}\n", json!({"type": "user", "sessionId": "s-9", "cwd": cwd, "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": "user", "content": "build it"}}))).unwrap();
        let tick = |c: &Ctx| crate::journal::presence_tick(c).unwrap();
        for c in [&a, &b, &a] { crate::journal::round(c).unwrap(); }
        // without the computer's name, and with an account of the same name here too (its own folder: the two share a
        // home in this test): still addressed to B, where the session is
        let mut ra = a.registry().unwrap();
        ra.add_profile(crate::registry::Profile { name: "work".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: false,
            base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, created_at: 0 }).unwrap();
        a.save_registry(&ra).unwrap();
        // B's session row, as sync brings it (this test's computers sync no sessions)
        let row = crate::service::sessions(&b, &crate::service::SessionFilter { id: Some("s-9".into()), ..Default::default() }).unwrap().remove(0);
        a.db.with(|c| Ok(crate::db::upsert_session(c, &crate::db::session_key(&row), &row, &b.settings.device_id)?)).unwrap();
        assert_eq!(resolve(&a, "claude/work/s-9").unwrap().device, b.settings.device_id);
        assert_eq!(resolve(&a, "work/s-9").unwrap().device, b.settings.device_id);
        let m = send(&a, &resolve(&a, "B/claude/work/s-9").unwrap(), "stop and commit", &Sender::you()).unwrap();
        assert_eq!(m.state, "queued");
        tick(&a);
        tick(&b);
        assert!(get(&b, &m.id).unwrap().is_none(), "B does not take messages from your other computers yet");
        tick(&a);
        assert!(get(&a, &m.id).unwrap().unwrap().note.contains("does not take messages from your other computers"));
        b.settings.messages_from_computers = true;
        b.save_settings().unwrap();
        let b = Ctx::open_at(&b.data, &b.home).unwrap();
        tick(&b);
        tick(&b);
        let on_b = get(&b, &m.id).unwrap().expect("kept on B");
        assert_eq!((on_b.state.as_str(), on_b.route.as_str(), on_b.from_label.as_str()), ("queued", "hook", "you, through Harness Manager on A"));
        assert_eq!(b.db.with(|c| Ok(c.query_row("select count(*) from mail", [], |r| r.get::<_, i64>(0))?)).unwrap(), 1, "kept once");
        tick(&a);
        assert_eq!(get(&a, &m.id).unwrap().unwrap().route, "B: hook");
        // the session takes it on B, then acknowledges it: A follows
        let c = Connection::open(b.data.join("hm.db")).unwrap();
        assert_eq!(take(&c, "claude/work/s-9", "hook").unwrap().len(), 1);
        tick(&b);
        tick(&a);
        assert_eq!(get(&a, &m.id).unwrap().unwrap().state, "delivered");
        ack(&b, "claude/work/s-9", &m.id).unwrap();
        tick(&b);
        tick(&a);
        assert_eq!(get(&a, &m.id).unwrap().unwrap().state, "acked");
        assert!(post(&a).unwrap()["mail"].as_array().unwrap().is_empty(), "no longer offered");
    }
}
