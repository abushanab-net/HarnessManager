//! A phone's actions on a session: it answers a request, replies to a session, and stops a turn. One transaction
//! claims an action before it reaches the session: it checks the grant and the enrollment, the deadline, and for an
//! answer or a Stop the state version the phone was shown, consumes that version (so a second action on the same
//! screen is refused) and reserves the receipt.
//! Just before dispatch the grant, the deadline and the claimed version are looked at again, and the answer's own
//! write checks them once more. The receipt is kept 24 h; the same `action_id` again returns it and does nothing. A
//! reservation that never got its outcome (the process ended on the way) reads as `unknown` and is never dispatched
//! again. An answer goes through `hooks::answer_guarded`.
//!
//! A reply is a message, carried the way `hrm tell` carries one (`mail::resolve`, then `mail::send`): the session
//! takes it at its next step, so it names no state version and consumes none, and its receipt follows the message
//! (queued, delivered, expired, failed). A tool Harness Manager cannot hand a message to refuses it.
//!
//! Stop is Ctrl+C typed into the terminal of a run that owns it (`terminal::stop`), the interrupt each tool handles
//! itself: the turn ends and the session waits at its prompt with its conversation kept. Only while its hooks say a
//! turn runs or a request waits, because at an idle prompt Ctrl+C exits Codex and asks Claude Code to exit. Nothing
//! is ever killed, and a session Harness Manager did not start in its own terminal is not touched.

use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use companion_proto::api::{Action, ActionKind, Receipt, Status};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;

use crate::phones::Phone;
use crate::util::now_ms;
use crate::{hooks, Ctx};

const KEPT_MS: i64 = 24 * 3_600_000;
/// Why a run takes no Stop from a phone.
pub(crate) const NOT_RUNNING: &str = "Stop works on a session Harness Manager started that is running now";
pub(crate) const NO_TERMINAL: &str = "This session started without Harness Manager's own terminal: stop it at the computer";
pub(crate) const CODEX: &str = "Codex does not say when a turn was interrupted at the computer, and a Stop at its prompt would close it: stop it at the computer";
pub(crate) const AT_PROMPT: &str = "Nothing to stop: the session is at its prompt";
pub(crate) const STOPPED: &str = "Ctrl+C sent to the session.";
/// An accepted answer's receipt: Claude Code acts only on the first decision for a tool call, and an event the hook
/// could not save can leave a request open after the terminal answered it (PLAN.md, release criteria).
pub(crate) const ACCEPTED: &str = "Sent to the session. If the terminal answered first, nothing changed.";

/// shortcut: one action at a time on this computer, which serialises each run's actions too; per-run locks if
/// phones ever act on many runs at once and one slow terminal holds the others up
static ONE: Mutex<()> = Mutex::new(());

#[cfg(test)]
thread_local! {
    /// Test seams: run just before dispatch; fail between dispatch and the outcome's write; count dispatches.
    pub(crate) static BEFORE_DISPATCH: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = std::cell::RefCell::new(None);
    pub(crate) static CRASH_AFTER_DISPATCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static DISPATCHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The receipt kept for `action_id` (younger than 24 h), with the enrollment that made it. A reply's follows its
/// message: asked again, it says how far the message got since.
pub(crate) fn stored(ctx: &Ctx, action_id: &str) -> Result<Option<(String, String, Receipt)>> {
    let row = ctx.db.read(|c| Ok(c.query_row("select phone_id, generation, status, detail, at, mail_id from phone_actions where action_id = ?1 and at >= ?2", params![action_id, now_ms() - KEPT_MS], |r| {
        let status: String = r.get(2)?;
        let (status, detail) = match Status::parse(&status) {
            Some(s) => (s, r.get(3)?),
            None => (Status::Unknown, "it was being delivered when the computer stopped; look at the session before acting again".to_string()),
        };
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, Receipt { action_id: action_id.into(), status, detail, at: r.get(4)?, delivery: None }, r.get::<_, String>(5)?))
    }).optional()?))?;
    let Some((phone, generation, mut r, mail_id)) = row else { return Ok(None) };
    if let Some(m) = Some(mail_id).filter(|id| !id.is_empty()).map(|id| crate::mail::get(ctx, &id)).transpose()?.flatten() {
        (r.status, r.detail) = delivery(&m);
        r.delivery = Some(m.state);
    }
    Ok(Some((phone, generation, r)))
}

/// How far a reply's message got, as its receipt says it.
fn delivery(m: &crate::mail::Mail) -> (Status, String) {
    let with = |lead: &str| if m.note.is_empty() { lead.to_string() } else { format!("{lead} {}", m.note) };
    match m.state.as_str() {
        "failed" => (Status::Unavailable, with("Not delivered.")),
        "expired" => (Status::Expired, "Not delivered: the session did not take it within a day.".into()),
        "queued" => (Status::Accepted, with("Waiting for the session.")),
        _ => (Status::Accepted, with("Delivered to the session.")),
    }
}

/// Act on `a` for phone `p`, once: the receipt.
pub fn act(ctx: &Ctx, p: &Phone, a: &Action) -> Result<Receipt> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    ctx.db.with(|c| { c.execute("delete from phone_actions where at < ?", [now_ms() - KEPT_MS])?; Ok(()) })?;
    if let Some((phone, generation, r)) = stored(ctx, &a.action_id)? {
        if phone == p.id && generation == p.generation { return Ok(r); }
        return Ok(Receipt { action_id: a.action_id.clone(), status: Status::Unavailable, detail: "that action id was used by another phone".into(), at: now_ms(), delivery: None });
    }
    let kind = serde_json::to_value(a.kind)?.as_str().unwrap_or("").to_string();
    let mut at = now_ms();
    let decided = ctx.db.with(|c| {
        let tx = c.transaction()?;
        let d = claim(&tx, p, a)?;
        tx.execute("insert into phone_actions(action_id, phone_id, generation, kind, target, status, detail, at) values(?,?,?,?,?,?,?,?)",
            params![a.action_id, p.id, p.generation, kind, serde_json::to_string(&a.target)?, d.as_ref().map(|(s, _)| s.as_str()).unwrap_or("pending"), d.as_ref().map(|(_, t)| t.as_str()).unwrap_or(""), at])?;
        tx.commit()?;
        Ok(d)
    })?;
    let (status, detail) = match decided {
        Some(d) => d,
        None => {
            #[cfg(test)]
            if let Some(f) = BEFORE_DISPATCH.with(|b| b.borrow_mut().take()) { f(); }
            let out = match ctx.db.read(|c| last_check(c, p, a))? { Some(no) => no, None => dispatch(ctx, p, a) };
            #[cfg(test)]
            if CRASH_AFTER_DISPATCH.with(|c| c.replace(false)) { anyhow::bail!("the process ended before the outcome was written"); }
            at = now_ms();
            ctx.db.with(|c| { c.execute("update phone_actions set status = ?2, detail = ?3, at = ?4 where action_id = ?1 and status = 'pending'", params![a.action_id, out.0.as_str(), out.1, at])?; Ok(()) })?;
            out
        }
    };
    crate::log::info(&format!("phones: {} {kind} on {}: {}", p.name, a.target.session.as_deref().unwrap_or(&a.target.run), status.as_str()));
    // a reply's receipt is its message's: read as it will be read again
    if a.kind == ActionKind::Reply { if let Some((_, _, r)) = stored(ctx, &a.action_id)? { return Ok(r); } }
    Ok(Receipt { action_id: a.action_id.clone(), status, detail, at, delivery: None })
}

fn un(why: &str) -> Option<(Status, String)> { Some((Status::Unavailable, why.to_string())) }

pub(crate) const NO_CONTROL: &str = "Control is not granted to this phone";
pub(crate) const NO_TRANSCRIPTS: &str = "Transcripts is not granted to this phone, and a phone answers only what it can read";

/// Why the phone's enrollment as it stands may not act: every action needs Control. An answer and a reply need
/// Transcripts too (a phone writes only into what it can read); a Stop does not, since that a session runs is a
/// summary and stopping it reads nothing.
fn may_not_act(c: &Connection, p: &Phone, kind: ActionKind) -> Result<Option<&'static str>> {
    let row: Option<(String, String, Option<i64>)> = c.query_row("select coalesce(grants, ''), generation, revoked_at from phones where phone_id = ?", [&p.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let g = row.filter(|(_, generation, revoked)| revoked.is_none() && *generation == p.generation).and_then(|(g, _, _)| serde_json::from_str::<companion_proto::api::Grants>(&g).ok());
    Ok(match g {
        Some(g) if g.control && (g.transcripts || kind == ActionKind::Stop) => None,
        Some(g) if g.control => Some(NO_TRANSCRIPTS),
        _ => Some(NO_CONTROL),
    })
}

/// A run as the claim reads it: version, pid, start, state, whether it owns its terminal, its tool.
type RunNow = (i64, u32, i64, String, bool, String);

/// Why a session takes no message from a phone: it is in the archive, it is a sub-agent (its parent's hooks speak
/// for it), or its tool has no way to be handed one. None when it takes one.
pub(crate) fn no_reply(s: &crate::model::SessionMeta) -> Option<String> {
    if s.archived { return Some("This session is in the archive: it can be read, and takes no message".into()); }
    if crate::mail::sub_agent(s) { return Some("A sub-agent runs inside the session that started it: reply to that session".into()); }
    crate::mail::no_route(&s.harness)
}

/// Why a live run takes no Stop: Ctrl+C reaches only a terminal Harness Manager owns, and is a Stop only while a
/// turn runs or a request waits (at the idle prompt it exits Codex, and asks Claude Code to exit). Codex takes none:
/// its state stays at "working" after an interrupt in its terminal, where Ctrl+C would end the run.
pub(crate) fn no_stop(tool: &str, terminal: bool, state: &str) -> Option<&'static str> {
    if !terminal { Some(NO_TERMINAL) } else if tool == "codex" { Some(CODEX) } else if !matches!(state, "working" | "waiting") { Some(AT_PROMPT) } else { None }
}

/// In the claiming transaction: the outcome when the action cannot go ahead; None when it may. An answer's and a
/// Stop's run version is then consumed.
fn claim(c: &Connection, p: &Phone, a: &Action) -> Result<Option<(Status, String)>> {
    if let Some(no) = may_not_act(c, p, a.kind)? { return Ok(un(no)); }
    if a.expires_at <= now_ms() { return Ok(Some((Status::Expired, "the action expired before it arrived".into()))); }
    let run = &a.target.run;
    if a.kind == ActionKind::Reply {
        // a message waits for its session whatever the session does meanwhile: no version to name or consume, and
        // the action id keeps it to one message
        let Some(key) = a.target.session.as_deref() else { return Ok(un("a reply names its session")) };
        return Ok(crate::mail::no_route(key.split('/').next().unwrap_or("")).map(|why| (Status::Unavailable, why)));
    }
    if a.kind == ActionKind::Answer {
        // the terminal answering first moves the version too: an answer looks at its request before the version
        let Some(ask) = a.target.ask_id.as_deref() else { return Ok(un("an answer names its request")) };
        if let Some(gone) = ask_gone(c, run, ask)? { return Ok(Some(gone)); }
    }
    let row: Option<RunNow> = c.query_row("select version, pid, started, state, terminal_port is not null, harness from run_state where run = ?", [run], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).optional()?;
    let Some((version, _, _, state, terminal, tool)) = row.filter(|r| crate::procs::start_ms(r.1).is_some_and(|s| r.2 == 0 || s == r.2)) else { return Ok(un("that session is no longer running here")) };
    if version != a.state_version { return Ok(Some((Status::Expired, "the session changed since this was shown; look again".into()))); }
    if a.kind == ActionKind::Stop { if let Some(no) = no_stop(&tool, terminal, &state) { return Ok(un(no)); } }
    // consumed: a second tap on the same screen is refused, and a second Ctrl+C would exit the tool
    c.execute("update run_state set version = version + 1 where run = ?1 and version = ?2", params![run, version])?;
    Ok(None)
}

/// Just before dispatch: the grant, the deadline and the state the claim left (a hook moving the run since stops it).
fn last_check(c: &Connection, p: &Phone, a: &Action) -> Result<Option<(Status, String)>> {
    if let Some(no) = may_not_act(c, p, a.kind)? { return Ok(un(no)); }
    if a.expires_at <= now_ms() { return Ok(Some((Status::Expired, "the action expired before it could be delivered".into()))); }
    if a.kind == ActionKind::Reply { return Ok(None); }
    let v: Option<i64> = c.query_row("select version from run_state where run = ?", [&a.target.run], |r| r.get(0)).optional()?;
    if v != Some(a.state_version + 1) { return Ok(Some((Status::Expired, "the session changed while this was on its way; look again".into()))); }
    Ok(None)
}

fn dispatch(ctx: &Ctx, p: &Phone, a: &Action) -> (Status, String) {
    #[cfg(test)]
    DISPATCHED.with(|d| d.set(d.get() + 1));
    match a.kind {
        ActionKind::Answer => {}
        ActionKind::Reply => return reply(ctx, p, a),
        // interrupted in its terminal, which no hook reports: it is at its prompt, and is recorded so from now on
        ActionKind::Stop if hooks::runs(ctx).unwrap_or_default().iter().any(|r| r.run == a.target.run && crate::switch::interrupted(ctx, &r.profile, &r.session_id, r.ts)) => {
            crate::terminal::stopped(&ctx.data, &a.target.run);
            return (Status::Unavailable, AT_PROMPT.into());
        }
        ActionKind::Stop => return match crate::terminal::stop(&ctx.data, &a.target.run) {
            Ok(()) => (Status::Accepted, STOPPED.into()),
            Err(e) => (Status::Unavailable, format!("{e:#}")),
        },
    }
    let (run, ask) = (&a.target.run, a.target.ask_id.as_deref().unwrap_or(""));
    // where the answer is written, the claim's preconditions are checked again
    let guard = hooks::Guard { version: a.state_version + 1, deadline: a.expires_at, phone: Some((p.id.clone(), p.generation.clone())) };
    match hooks::answer_guarded(ctx, ask, &a.payload, Some(&guard)) {
        Ok(true) => (Status::Accepted, ACCEPTED.into()),
        Ok(false) => ctx.db.read(|c| Ok(ask_gone(c, run, ask)?.or(last_check(c, p, a)?))).ok().flatten()
            .unwrap_or((Status::Unavailable, "the session no longer waits for this answer".into())),
        Err(e) => (Status::Unavailable, format!("{e:#}")),
    }
}

/// A reply, sent as `hrm tell` sends a message, from the owner through this phone. The message's id is kept with the
/// receipt, which follows it from then on (`stored`). A tool that takes long to answer (`codex queue`: half a minute)
/// is not waited for: the actions of every phone go one at a time, and an approval must not wait behind a reply.
fn reply(ctx: &Ctx, p: &Phone, a: &Action) -> (Status, String) {
    let from = crate::mail::Sender { key: String::new(), label: format!("you, from your phone {}", p.name) };
    let sent = crate::mail::resolve(ctx, a.target.session.as_deref().unwrap_or(""))
        .and_then(|to| crate::mail::keep(ctx, &to, a.payload["text"].as_str().unwrap_or(""), &from))
        .and_then(|m| { ctx.db.with(|c| Ok(c.execute("update phone_actions set mail_id = ?2 where action_id = ?1", params![a.action_id, m.id])?))?; crate::mail::carry_soon(ctx, m) });
    match sent {
        Ok(m) => delivery(&m),
        Err(e) => (Status::Unavailable, format!("{e:#}")),
    }
}

/// Why an answer's request is not a phone's to answer: the terminal or another phone answered it, it expired, or it
/// was too long to be shown whole.
fn ask_gone(c: &Connection, run: &str, ask_id: &str) -> Result<Option<(Status, String)>> {
    let row: Option<(String, i64, i64)> = c.query_row("select state, expires, created from run_ask where id = ?1 and run = ?2", [ask_id, run], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let (kind, tool, input): (String, String, String) = c.query_row("select kind, tool, input from run_ask where id = ?", [ask_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.unwrap_or_default();
    let long = kind == "permission" && hooks::left_out(&tool, &serde_json::from_str(&input).unwrap_or_default()) == Some("input");
    Ok(match row {
        None => un("that request is gone with its session"),
        Some((state, _, _)) if state == "expired" => Some((Status::Expired, "the request expired".into())),
        Some((state, _, _)) if state != "open" => Some((Status::AlreadyHandled, "it was answered already, in the terminal or elsewhere".into())),
        Some((_, expires, _)) if expires <= now_ms() => Some((Status::Expired, "the request expired".into())),
        Some((_, _, created)) if super::phone_expiry(created, i64::MAX) <= now_ms() => Some((Status::Expired, super::AT_COMPUTER.into())),
        Some(_) if long => un(super::TOO_LONG),
        _ => None,
    })
}

pub(super) async fn post(State(ctx): State<Arc<Ctx>>, Extension(p): Extension<Phone>, Json(a): Json<Action>) -> Response {
    if a.action_id.is_empty() || a.action_id.len() > 100 { return (StatusCode::BAD_REQUEST, Json(json!({"error": "an action needs its action_id"}))).into_response(); }
    let c = ctx.clone();
    match super::blocking(move || act(&c, &p, &a)).await {
        Ok(r) => Json(super::stamped(&ctx, json!(r))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": format!("{e:#}")}))).into_response(),
    }
}

/// The stored receipt, for a phone that got no answer to its post: only this enrollment's, only for 24 h.
pub(super) async fn get(State(ctx): State<Arc<Ctx>>, Extension(p): Extension<Phone>, Path(action_id): Path<String>) -> Response {
    let c = ctx.clone();
    match super::blocking(move || stored(&c, &action_id)).await {
        Ok(Some((phone, generation, r))) if phone == p.id && generation == p.generation => Json(super::stamped(&ctx, json!(r))).into_response(),
        Ok(_) => (StatusCode::NOT_FOUND, Json(json!({"error": "no such action"}))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": format!("{e:#}")}))).into_response(),
    }
}
