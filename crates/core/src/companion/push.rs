//! Best-effort wakes to the enrolled phones through the push relay: one when a request opens, one when a limit
//! window goes low or a window that was low resets, and one when a session moved to another account at a limit. A
//! wake names its kind and nothing else.
use std::{collections::BTreeMap, sync::Arc, time::Duration};

use crate::{hooks::Run, phones, secrets, Ctx};
use anyhow::{ensure, Result};
use companion_proto::push::{self, Kind, Wake};
use futures_util::{stream, StreamExt};
use serde::{Deserialize, Serialize};
use reqwest::Url;

pub(crate) fn wake_url(origin: &str) -> Result<Url> {
    let url = Url::parse(origin)?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    ensure!(
        (url.scheme() == "https" || (url.scheme() == "http" && loopback))
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none(),
        "give the HTTPS origin of the push relay"
    );
    Ok(url.join(push::WAKE_PATH)?)
}

/// The desktop's one-second snapshots contain only requests whose hook is still alive.
pub fn new_requests(previous: &[Run], current: &[Run]) -> Vec<String> {
    current
        .iter()
        .filter_map(|r| r.ask.as_ref())
        .filter(|a| !previous.iter().filter_map(|r| r.ask.as_ref()).any(|old| old.id == a.id))
        .map(|a| a.id.clone())
        .collect()
}

/// A handle to wake: `(relay handle, the slot of its signing secret, the secret)`.
type Handle = (String, String, [u8; 32]);

/// The enrolled handles with their signing secrets, read in `tx`; `summaries` keeps only phones granted Summaries.
fn handles(c: &rusqlite::Connection, summaries: bool) -> rusqlite::Result<Vec<(String, String)>> {
    let mut st = c.prepare("select relay_handle,push_key_id,coalesce(grants,'') from phones where revoked_at is null and push_key_id is not null")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.into_iter().filter(|r| !summaries || phones::grants_of(&r.2).summaries).map(|r| (r.0, r.1)).collect())
}

fn with_secrets(slots: Vec<(String, String)>) -> Vec<Handle> {
    slots
        .into_iter()
        .filter_map(|(handle, slot)| {
            let secret = secrets::get_key(&phones::push_target(&slot))?;
            let mut key = [0; 32];
            hex::decode_to_slice(secret, &mut key).ok()?;
            Some((handle, slot, key))
        })
        .collect()
}

pub async fn notify(ctx: Arc<Ctx>, requests: Vec<String>) -> Result<()> {
    if requests.is_empty() || ctx.settings.push_relay_url.is_empty() {
        return Ok(());
    }
    let url = wake_url(&ctx.settings.push_relay_url)?;
    let reader = ctx.clone();
    let (handles, requests) = tokio::task::spawn_blocking(move || -> Result<(Vec<_>, Vec<_>)> {
        let (slots, claimed) = reader.db.with(|c| {
            let tx = c.transaction()?;
            let mut claimed = Vec::new();
            for id in requests {
                // A restarted desktop may see the same open hook again.
                if tx.execute(
                    "update run_ask set push_claimed=1 where id=? and state='open' and expires>? and push_claimed=0",
                    rusqlite::params![id, crate::util::now_ms()],
                )? != 0
                {
                    claimed.push(id);
                }
            }
            if claimed.is_empty() {
                return Ok((Vec::new(), claimed));
            }
            let rows = handles(&tx, false)?;
            tx.commit()?;
            Ok((rows, claimed))
        })?;
        Ok((with_secrets(slots), claimed))
    })
    .await??;
    send(ctx, url, handles, requests.into_iter().map(|id| (Kind::Needs, id)).collect()).await;
    Ok(())
}

/// Each wake to each handle, signed with that handle's secret. A handle the relay no longer knows is cleared here, and
/// the phone is asked to register again at its next hello.
async fn send(ctx: Arc<Ctx>, url: Url, handles: Vec<Handle>, wakes: Vec<(Kind, String)>) {
    if handles.is_empty() || wakes.is_empty() {
        return;
    }
    let Ok(http) = reqwest::Client::builder().timeout(Duration::from_secs(2)).redirect(reqwest::redirect::Policy::none()).build() else { return };
    stream::iter(handles)
        .for_each_concurrent(8, |(relay_handle, slot, key)| {
            let (http, url, wakes, ctx) = (&http, &url, &wakes, ctx.clone());
            async move {
                for (kind, collapse_id) in wakes {
                    let Ok(body) = serde_json::to_vec(&Wake { relay_handle: relay_handle.clone(), kind: *kind, collapse_id: collapse_id.clone() }) else {
                        return;
                    };
                    let ts = crate::util::now_ms() as u64;
                    let sig = push::signature(&key, "POST", push::WAKE_PATH, ts, &body);
                    let response = http
                        .post(url.clone())
                        .header("content-type", "application/json")
                        .header(push::TIMESTAMP, ts)
                        .header(push::SIGNATURE, sig)
                        .body(body)
                        .send()
                        .await;
                    if response
                        .is_ok_and(|r| matches!(r.status(), reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::GONE))
                    {
                        let _ = tokio::task::spawn_blocking(move || phones::rejected_push(&ctx, &slot)).await;
                        return;
                    }
                }
            }
        })
        .await;
}

/// A session moved to another account at its limit (`switch::notices`, which the app's loop reads): one wake to every
/// enrolled phone granted Summaries. `at` is the switch's time, so a provider keeps one alert for it. What moved
/// and where is in the overview's `switches`.
pub async fn notify_switch(ctx: Arc<Ctx>, at: i64) -> Result<()> {
    if ctx.settings.push_relay_url.is_empty() {
        return Ok(());
    }
    let url = wake_url(&ctx.settings.push_relay_url)?;
    let reader = ctx.clone();
    let handles = tokio::task::spawn_blocking(move || -> Result<Vec<Handle>> { Ok(with_secrets(reader.db.read(|c| Ok(handles(c, true)?))?)) }).await??;
    send(ctx, url, handles, vec![(Kind::Switch, format!("switch-{at}"))]).await;
    Ok(())
}

// ---------- limit alerts ----------

/// A window with less than this much left is low: the mark the phone's Accounts screen and its "Limit low" rule use.
pub const LOW_PERCENT: i64 = 20;
/// At most one wake of each limit kind in this long. A wake names no account, so one covers every window that
/// crossed the mark together; what is owed after it waits its turn and is not lost.
const LIMIT_GAP_MS: i64 = 15 * 60_000;
/// A reset time moved this far past the one told is another period (an early reset), not the same one read again.
const SAME_PERIOD_MS: i64 = 10 * 60_000;
const LIMIT_STATE: &str = "push:limits";

/// One limit window as the alerts read it: `(account|window, percent left, when it resets)`.
pub type LimitWindow = (String, i64, Option<i64>);

/// What the phones were told, kept across restarts (kv `push:limits`): for each window told low, the reset that
/// ends that period, and when each kind was last sent.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct LimitState {
    #[serde(default)]
    low: BTreeMap<String, i64>,
    #[serde(default)]
    sent: BTreeMap<String, i64>,
}

/// The wakes one reading of the windows owes. `Low`: a window open now went under `LOW_PERCENT` and was not told low
/// in this period. `Reset`: a window told low reached its reset, or reads as a new period with room. Only a window
/// told low gets a reset wake, so an account that never ran low stays silent. Each kind at most once per
/// `LIMIT_GAP_MS`; while one waits, the state keeps what it owes.
pub fn limit_wakes(st: &mut LimitState, windows: &[LimitWindow], now: i64) -> Vec<Kind> {
    let may = |st: &LimitState, kind: Kind| st.sent.get(kind.name()).is_none_or(|at| now - at >= LIMIT_GAP_MS);
    let mut out = vec![];
    let reset: Vec<String> = st.low.iter().filter(|(key, told)| {
        let fresh = windows.iter().find(|w| &w.0 == *key).is_some_and(|w| w.1 >= LOW_PERCENT && w.2.is_none_or(|r| r > **told + SAME_PERIOD_MS));
        now >= **told || fresh
    }).map(|(key, _)| key.clone()).collect();
    if !reset.is_empty() && may(st, Kind::Reset) {
        for key in &reset { st.low.remove(key); }
        st.sent.insert(Kind::Reset.name().into(), now);
        out.push(Kind::Reset);
    }
    let low: Vec<(String, i64)> = windows.iter().filter_map(|(key, left, resets_at)| {
        let r = resets_at.filter(|r| *r > now)?;
        (*left < LOW_PERCENT && !st.low.contains_key(key)).then(|| (key.clone(), r))
    }).collect();
    if !low.is_empty() && may(st, Kind::Low) {
        st.low.extend(low);
        st.sent.insert(Kind::Low.name().into(), now);
        out.push(Kind::Low);
    }
    out
}

/// The limit windows of the accounts this computer lists, signed in and measured.
fn limit_windows(ctx: &Ctx, now: i64) -> Result<Vec<LimitWindow>> {
    let listed = crate::recommend::listed(ctx);
    let none = serde_json::Map::new();
    Ok(crate::service::list_views(ctx)?.iter().filter(|p| listed.contains(&p.harness)).flat_map(|p| {
        let a = crate::recommend::acct(p, &none, now);
        let windows = if a.needs_login { vec![] } else { a.windows };
        windows.into_iter().map(|w| (format!("{}|{}", p.name, w.id), w.left, w.resets_at)).collect::<Vec<_>>()
    }).collect())
}

/// The app's minute tick: the limit wakes owed now, to every enrolled phone granted Summaries. Nothing is read while
/// no relay is set or no phone is enrolled.
pub async fn notify_limits(ctx: Arc<Ctx>) -> Result<()> {
    if ctx.settings.push_relay_url.is_empty() {
        return Ok(());
    }
    let reader = ctx.clone();
    let windows = tokio::task::spawn_blocking(move || -> Result<Option<Vec<LimitWindow>>> {
        if reader.db.read(|c| Ok(handles(c, true)?))?.is_empty() { return Ok(None); }
        Ok(Some(limit_windows(&reader, crate::util::now_ms())?))
    }).await??;
    match windows {
        Some(w) => wake_limits(ctx, w, crate::util::now_ms()).await,
        None => Ok(()),
    }
}

/// `limit_wakes` over `windows`, its state kept before anything is sent: a wake that fails is not sent again.
pub(crate) async fn wake_limits(ctx: Arc<Ctx>, windows: Vec<LimitWindow>, now: i64) -> Result<()> {
    let url = wake_url(&ctx.settings.push_relay_url)?;
    let reader = ctx.clone();
    let (handles, wakes) = tokio::task::spawn_blocking(move || -> Result<(Vec<Handle>, Vec<Kind>)> {
        let before: LimitState = reader.db.kv_get(LIMIT_STATE)?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
        let mut st = before.clone();
        let wakes = limit_wakes(&mut st, &windows, now);
        if st != before { reader.db.kv_set(LIMIT_STATE, &serde_json::to_string(&st)?)?; }
        if wakes.is_empty() { return Ok((vec![], wakes)); }
        Ok((with_secrets(reader.db.read(|c| Ok(handles(c, true)?))?), wakes))
    }).await??;
    // the collapse id: the kind and the minute, so a provider keeps one pending alert of a kind
    send(ctx, url, handles, wakes.into_iter().map(|k| (k, format!("{}-{}", k.name(), now / 60_000))).collect()).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;
    const NOW: i64 = 1_800_000_000_000;

    fn w(key: &str, left: i64, resets_in: Option<i64>) -> LimitWindow { (key.into(), left, resets_in.map(|m| NOW + m * MIN)) }

    #[test]
    fn a_window_is_told_low_once_in_its_period_and_reset_only_if_it_was_low() {
        let mut st = LimitState::default();
        // room everywhere: nothing, and a reset of a window never told low says nothing either
        assert!(limit_wakes(&mut st, &[w("a|week", 60, Some(600)), w("a|session", 20, Some(60))], NOW).is_empty());
        assert!(limit_wakes(&mut st, &[w("a|week", 100, None)], NOW + 700 * MIN).is_empty());
        // under the mark: told once, however often it is read and however the reset time wobbles
        assert_eq!(limit_wakes(&mut st, &[w("a|session", 19, Some(60))], NOW), [Kind::Low]);
        assert!(limit_wakes(&mut st, &[w("a|session", 4, Some(61))], NOW + MIN).is_empty());
        assert!(limit_wakes(&mut st, &[w("a|session", 0, Some(59))], NOW + 30 * MIN).is_empty());
        // a reading that wobbles back over the mark in the same period is not a reset
        assert!(limit_wakes(&mut st, &[w("a|session", 21, Some(60))], NOW + 31 * MIN).is_empty());
        // its reset time passed: told by the clock, though the reading is still the old one
        assert_eq!(limit_wakes(&mut st, &[w("a|session", 0, Some(60))], NOW + 60 * MIN), [Kind::Reset]);
        assert!(limit_wakes(&mut st, &[w("a|session", 0, Some(60))], NOW + 61 * MIN).is_empty(), "a stale reading of a closed window is not low again");
        // the next period goes low: told again
        assert_eq!(limit_wakes(&mut st, &[w("a|session", 10, Some(400))], NOW + 200 * MIN), [Kind::Low]);
        // an early reset: room again and a new period, before the time told
        assert_eq!(limit_wakes(&mut st, &[w("a|session", 100, Some(700))], NOW + 230 * MIN), [Kind::Reset]);
    }

    #[test]
    fn windows_low_together_are_one_wake_and_later_ones_wait_out_the_gap() {
        let mut st = LimitState::default();
        assert_eq!(limit_wakes(&mut st, &[w("a|week", 5, Some(600)), w("b|week", 7, Some(900)), w("c|week", 80, Some(900))], NOW), [Kind::Low]);
        // another account goes low five minutes later: owed, and held until the gap is over
        let later = [w("a|week", 5, Some(600)), w("b|week", 7, Some(900)), w("c|week", 12, Some(900))];
        assert!(limit_wakes(&mut st, &later, NOW + 5 * MIN).is_empty());
        assert!(limit_wakes(&mut st, &later, NOW + 14 * MIN).is_empty());
        assert_eq!(limit_wakes(&mut st, &later, NOW + 15 * MIN), [Kind::Low]);
        assert!(limit_wakes(&mut st, &later, NOW + 40 * MIN).is_empty());
        // a reset and a new low in one reading: one wake of each kind
        let after = [w("a|week", 100, None), w("b|week", 7, Some(900)), w("c|week", 12, Some(900)), w("d|week", 3, Some(2000))];
        assert_eq!(limit_wakes(&mut st, &after, NOW + 600 * MIN), [Kind::Reset, Kind::Low]);
        assert!(limit_wakes(&mut st, &after, NOW + 601 * MIN).is_empty());
        // what was told survives a restart as it is written
        let kept: LimitState = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert_eq!(kept, st);
    }
}
