//! Overview: a period's numbers beside the period before, small trends, limit forecasts from the reading
//! history, and live rates on each route.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use serde_json::{json, Value};

use crate::registry::Kind;
use crate::util::now_ms;
use crate::Ctx;

/// Points in each small trend line.
const BUCKETS: usize = 12;
/// How far back the live rates look.
const LIVE_MS: i64 = 5 * 60_000;

#[derive(Default, Clone)]
struct Agg { tokens: i64, requests: i64, cost: f64, priced: bool, billed: f64, prompt: i64, cache_read: i64, ttft: Vec<i64> }

impl Agg {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, cost: Option<f64>, billed: bool, i: i64, o: i64, cr: i64, cw: i64, ttft: Option<i64>) {
        self.tokens += i + o + cr + cw;
        self.requests += 1;
        self.prompt += i + cr + cw;
        self.cache_read += cr;
        if let Some(c) = cost {
            self.cost += c;
            self.priced = true;
            if billed { self.billed += c; }
        }
        if let Some(t) = ttft { self.ttft.push(t); }
    }
    fn hit(&self) -> f64 { if self.prompt > 0 { self.cache_read as f64 / self.prompt as f64 } else { 0.0 } }
    fn json(&mut self) -> Value {
        self.ttft.sort_unstable();
        json!({"tokens": self.tokens, "requests": self.requests, "cost": self.priced.then_some(self.cost), "billed": self.billed,
               "hit": self.hit(), "p50": pct(&self.ttft, 0.5), "p95": pct(&self.ttft, 0.95), "replies": self.ttft.len()})
    }
}

/// The value below which `p` of the sorted values fall.
fn pct(sorted: &[i64], p: f64) -> Option<i64> {
    if sorted.is_empty() { return None; }
    Some(sorted[((sorted.len() - 1) as f64 * p).round() as usize])
}

/// A folder path's last part: the name a project goes by.
fn project_name(p: &str) -> String {
    p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().filter(|s| !s.is_empty()).unwrap_or("(no folder)").to_string()
}

/// What one account spent since local midnight, at API list prices (models without a price count 0): this
/// computer's router log, and what the account's sessions on the other computers used, as their usage synced
/// here. The cap travels with the account list, so it is one budget for every computer, not one each.
pub fn spent_today(ctx: &Ctx, profile: &str) -> Result<f64> { spend_today(ctx, profile).map(|(usd, _)| usd) }

/// `spent_today`, and the models used today that have no list price, so that it does not count them.
pub fn spend_today(ctx: &Ctx, profile: &str) -> Result<(f64, Vec<String>)> {
    let prices = crate::pricing::load(ctx);
    let midnight = crate::util::today_start();
    type Row = (String, i64, i64, i64, i64);
    let (rows, elsewhere, mut unpriced): (Vec<Row>, f64, Vec<String>) = ctx.db.read(|c| {
        let mut st = c.prepare("select model, sum(input), sum(output), sum(cache_read), sum(cache_write) from router_log where profile = ? and ts >= ? group by model")?;
        let v = st.query_map(rusqlite::params![profile, midnight], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        let far = rusqlite::params![profile, midnight, ctx.db.device];
        let usd = c.query_row("select coalesce(sum(cost_usd), 0) from usage where profile = ? and ts >= ? and device <> ?", far, |r| r.get(0))?;
        let mut st = c.prepare("select distinct model from usage where profile = ? and ts >= ? and device <> ? and cost_usd is null and input + output + cache_read + cache_write > 0")?;
        let none = st.query_map(far, |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok((v, usd, none))
    })?;
    let mut here = 0.0;
    for (m, i, o, cr, cw) in rows {
        match crate::pricing::find(&prices, &m) {
            Some(p) => here += p.cost(i, o, cr, cw),
            None if i + o + cr + cw > 0 && !unpriced.contains(&m) => unpriced.push(m),
            None => {}
        }
    }
    Ok((here + elsewhere, unpriced))
}

/// Everything the Overview shows for the last `hours`, optionally for one tool; `scope` "here" keeps to this computer.
pub fn dashboard(ctx: &Ctx, hours: i64, harness: Option<&str>, scope: Option<&str>) -> Result<Value> {
    let now = now_ms();
    // 0 hours is today since local midnight; the period before is as long as today has been so far
    let since = crate::util::since_hours(hours);
    let span = (now - since).max(60_000);
    let reg = ctx.registry()?;
    let billed: HashSet<&str> = reg.profiles.iter().filter(|p| p.kind != Kind::Subscription).map(|p| p.name.as_str()).collect();
    let caps = caps(ctx, &reg);
    let h = harness.unwrap_or("");
    let dev = crate::service::scope_device(ctx, scope).unwrap_or("");
    let (mut cur, mut prev) = (Agg::default(), Agg::default());
    let mut spark = vec![Agg::default(); BUCKETS];
    let mut by_device: HashMap<String, Agg> = HashMap::new();
    // added up while it is read: "All" is every request there is, over a million rows after a year. A long range is read
    // from the table as it lies, which is many times faster than going to each row through the index
    let by = if hours > 7 * 24 { "not indexed" } else { "" };
    ctx.db.read(|c| {
        let mut st = c.prepare(&format!("select ts, profile, input, output, cache_read, cache_write, ttft_ms, cost_usd, device from usage {by} where ts >= ?1 and (?2 = '' or harness = ?2) and (?3 = '' or device = ?3)"))?;
        let mut rows = st.query(rusqlite::params![since - span, h, dev])?;
        while let Some(r) = rows.next()? {
            let (ts, i, o, cr, cw, ttft, cost): (i64, i64, i64, i64, i64, Option<i64>, Option<f64>) = (r.get(0)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?);
            let b = billed.contains(r.get_ref(1)?.as_str()?);
            if ts < since { prev.add(cost, b, i, o, cr, cw, ttft); continue; }
            cur.add(cost, b, i, o, cr, cw, ttft);
            let device = r.get_ref(8)?.as_str()?;
            if !by_device.contains_key(device) { by_device.insert(device.into(), Agg::default()); }
            // the tiles show no reply times
            by_device.get_mut(device).unwrap().add(cost, b, i, o, cr, cw, None);
            let k = (((ts - since) * BUCKETS as i64) / span).clamp(0, BUCKETS as i64 - 1) as usize;
            spark[k].add(cost, b, i, o, cr, cw, ttft);
        }
        Ok(())
    })?;
    // the four tiles split by computer: [{id, name, value}] each, biggest first
    let names = crate::journal::device_names(ctx);
    let mut devs: Vec<(String, Agg)> = by_device.into_iter().collect();
    devs.sort_by_key(|(_, a)| std::cmp::Reverse(a.tokens));
    let tile = |f: &dyn Fn(&Agg) -> Value| -> Value {
        json!({"by_device": devs.iter().map(|(id, a)| json!({"id": id, "name": names.get(id).cloned().unwrap_or_else(|| id.clone()), "value": f(a)})).collect::<Vec<_>>()})
    };
    let tiles = json!({"tokens": tile(&|a| json!(a.tokens)), "requests": tile(&|a| json!(a.requests)), "cost": tile(&|a| json!(a.priced.then_some(a.cost))), "hit": tile(&|a| json!(a.hit()))});

    let sparks: Vec<Value> = spark.iter_mut().map(|a| a.json()).collect();
    Ok(json!({
        "now": now, "hours": hours, "cur": cur.json(), "prev": prev.json(),
        "spark": {
            "tokens": sparks.iter().map(|s| s["tokens"].clone()).collect::<Vec<_>>(),
            "requests": sparks.iter().map(|s| s["requests"].clone()).collect::<Vec<_>>(),
            "cost": sparks.iter().map(|s| s["cost"].clone()).collect::<Vec<_>>(),
            "hit": sparks.iter().map(|s| s["hit"].clone()).collect::<Vec<_>>(),
            "p95": sparks.iter().map(|s| s["p95"].clone()).collect::<Vec<_>>(),
        },
        "tiles": tiles,
        "forecast": forecasts(ctx, now)?,
        "live": live(ctx, now)?,
        "caps": caps,
    }))
}

/// The router's last 24 hours: requests, errors, failovers, and per provider its requests and p95 time to first chunk.
pub fn router_stats(ctx: &Ctx, now: i64) -> Result<Value> {
    let since = now - 86_400_000;
    ctx.db.read(|c| {
        let (total, errors): (i64, i64) = c.query_row("select count(*), coalesce(sum(status <> 200), 0) from router_log where ts >= ?", [since], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let failovers: i64 = c.query_row("select count(*) from events where kind = 'router' and text like '% failed over %' and ts >= ?", [since], |r| r.get(0))?;
        let mut st = c.prepare("select provider, first_ms from router_log where ts >= ?")?;
        let mut per: HashMap<String, (i64, Vec<i64>)> = HashMap::new();
        for r in st.query_map([since], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?)))? {
            let (p, f) = r?;
            let e = per.entry(p).or_default();
            e.0 += 1;
            if let Some(f) = f { e.1.push(f); }
        }
        let providers: serde_json::Map<String, Value> = per.into_iter().map(|(p, (n, mut f))| { f.sort_unstable(); (p, json!({"requests": n, "p95_first": pct(&f, 0.95)})) }).collect();
        Ok(json!({"requests": total, "errors": errors, "failovers": failovers, "providers": providers}))
    })
}

/// One account's last 7 days (tokens, cache share, cost at list prices, reply timing, busiest project) and its
/// tokens per day over 30 days, for its own page.
pub fn account_stats(ctx: &Ctx, profile: &str) -> Result<Value> {
    let days = crate::service::last_days(30);
    let week = &days[days.len() - 7];
    type Row = (String, String, i64, i64, i64, i64, Option<i64>, Option<f64>);
    let rows: Vec<Row> = ctx.db.read(|c| {
        let mut st = c.prepare("select day, project, input, output, cache_read, cache_write, ttft_ms, cost_usd from usage where profile = ?1 and day >= ?2")?;
        let v = st.query_map(rusqlite::params![profile, days[0]], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })?;
    let mut a = Agg::default();
    let (mut per_day, mut cost30, mut projects) = (vec![0i64; days.len()], 0.0, HashMap::<String, i64>::new());
    for (day, project, i, o, cr, cw, ttft, cost) in &rows {
        let t = i + o + cr + cw;
        let cost = *cost;
        cost30 += cost.unwrap_or(0.0);
        if let Some(k) = days.iter().position(|d| d == day) { per_day[k] += t; }
        if day >= week {
            a.add(cost, false, *i, *o, *cr, *cw, *ttft);
            *projects.entry(project_name(project)).or_default() += t;
        }
    }
    let top = projects.iter().max_by_key(|(_, t)| **t).map(|(n, t)| json!({"name": n, "share": if a.tokens > 0 { *t as f64 / a.tokens as f64 } else { 0.0 }}));
    let mut w = a.json();
    w["top_project"] = json!(top);
    Ok(json!({"week": w, "days": days, "per_day": per_day, "cost30": cost30}))
}

/// One session's numbers from the usage log: share read from cache, first-reply p50, cost at list prices.
pub fn session_stats(ctx: &Ctx, profile: &str, session: &str) -> Result<Value> {
    type Row = (Option<f64>, i64, i64, i64, i64, Option<i64>);
    let rows: Vec<Row> = ctx.db.read(|c| {
        let mut st = c.prepare("select cost_usd, input, output, cache_read, cache_write, ttft_ms from usage where profile = ?1 and session_id = ?2")?;
        let v = st.query_map(rusqlite::params![profile, session], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })?;
    let mut a = Agg::default();
    for (cost, i, o, cr, cw, t) in &rows { a.add(*cost, false, *i, *o, *cr, *cw, *t); }
    Ok(a.json())
}

/// Each capped account's cap, what the router spent for it today, and the models it used that have no list price.
pub fn caps(ctx: &Ctx, reg: &crate::Registry) -> serde_json::Map<String, Value> {
    reg.profiles.iter().filter_map(|p| p.daily_cap_usd.map(|c| (p.name.clone(), c)))
        .map(|(n, c)| { let (s, unpriced) = spend_today(ctx, &n).unwrap_or_default(); (n, json!({"cap": c, "spent": s, "unpriced": unpriced})) }).collect()
}

/// For each limit with two or more readings in its current window: the level it reaches at the reset at this pace,
/// and when it runs out first, if it does. Keyed "account|limit".
pub fn forecasts(ctx: &Ctx, now: i64) -> Result<serde_json::Map<String, Value>> {
    let keys: Vec<(String, String)> = ctx.db.read(|c| {
        let mut st = c.prepare("select distinct profile, tier from quota_hist where ts >= ?")?;
        let v = st.query_map([now - 8 * 86_400_000], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })?;
    let mut out = serde_json::Map::new();
    for (p, t) in keys {
        let pts = login_points(ctx, &p, &t, now - 8 * 86_400_000)?;
        if let Some(f) = forecast(&pts, now) { out.insert(format!("{p}|{t}"), f); }
    }
    Ok(out)
}

/// One limit's readings since `since`, oldest first, of one login only: a profile name is often another account on
/// another computer, whose readings merge here under the same name. The login is the one this computer read last
/// (else the newest anyone read); readings with no login count when they were taken here.
fn login_points(ctx: &Ctx, profile: &str, tier: &str, since: i64) -> Result<Vec<(i64, f64, Option<i64>)>> {
    ctx.db.read(|c| {
        let mut st = c.prepare("select ts, used, resets_at from quota_hist where profile = ?1 and tier = ?2 and ts >= ?3
            and (lower(account) = (select lower(account) from quota_hist where profile = ?1 and tier = ?2
                    order by coalesce(device, ?4) = ?4 desc, ts desc limit 1)
                 or (account is null and coalesce(device, ?4) = ?4))
            order by ts")?;
        let v = st.query_map(rusqlite::params![profile, tier, since, ctx.db.device], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    })
}

/// The pace of one window, from its readings (oldest first: when, % used, reset time).
fn forecast(pts: &[(i64, f64, Option<i64>)], now: i64) -> Option<Value> {
    let &(t1, u1, r1) = pts.last()?;
    let reset = r1.filter(|r| *r > now)?;
    // the same window: readings whose reset time is the last one's, give or take the minutes the tools round to
    let first = pts.iter().find(|(_, _, r)| r.map(|r| (r - reset).abs() < 5 * 60_000).unwrap_or(false))?;
    let (t0, u0) = (first.0, first.1);
    if t1 - t0 < 10 * 60_000 || u1 <= u0 { return None; }
    let rate = (u1 - u0) / (t1 - t0) as f64; // % per ms
    let at_reset = u1 + rate * (reset - t1) as f64;
    let runs_out = (at_reset > 100.0).then(|| t1 + ((100.0 - u1) / rate) as i64);
    Some(json!({"at_reset": at_reset, "runs_out": runs_out, "per_hour": rate * 3_600_000.0}))
}

/// The last five minutes: tokens per account (here and on the other computers, from their presence) and per
/// router provider, the circuit breakers, and what runs on the other computers.
pub fn live(ctx: &Ctx, now: i64) -> Result<Value> {
    let peers: Vec<crate::journal::Peer> = crate::journal::peers(ctx).unwrap_or_default().into_iter()
        .filter(|p| crate::journal::fresh(p, now)).collect();
    let running: Vec<Value> = peers.iter().flat_map(|p| p.presence["running"].as_array().cloned().unwrap_or_default().into_iter().map(|mut r| {
        r["device"] = json!(p.id);
        r["device_name"] = json!(p.name);
        r
    })).collect();
    ctx.db.read(|c| {
        let since = now - LIVE_MS;
        let mut st = c.prepare("select profile, sum(input + output + cache_read + cache_write), count(*) from usage where ts >= ? and device = ? group by profile")?;
        let mut accounts: serde_json::Map<String, Value> = st.query_map(rusqlite::params![since, ctx.db.device], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))?
            .filter_map(|r| r.ok()).map(|(p, t, n)| (p, json!({"tokens": t, "requests": n}))).collect();
        for p in &peers {
            for (name, a) in p.presence["accounts"].as_object().into_iter().flatten() {
                let e = accounts.entry(name.clone()).or_insert(json!({"tokens": 0, "requests": 0}));
                e["tokens"] = json!(e["tokens"].as_i64().unwrap_or(0) + a["tokens_5m"].as_i64().unwrap_or(0));
                e["requests"] = json!(e["requests"].as_i64().unwrap_or(0) + a["requests_5m"].as_i64().unwrap_or(0));
            }
        }
        let mut st = c.prepare("select provider, sum(input + output + cache_read + cache_write), count(*), sum(status <> 200), avg(first_ms) from router_log where ts >= ? group by provider")?;
        let providers: serde_json::Map<String, Value> = st.query_map([since], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, Option<f64>>(4)?)))?
            .filter_map(|r| r.ok()).map(|(p, t, n, e, f)| (p, json!({"tokens": t, "requests": n, "errors": e, "first_ms": f.map(|x| x.round() as i64)}))).collect();
        let mut st = c.prepare("select substr(k, 9), v from kv where k like 'breaker:%'")?;
        let breakers: serde_json::Map<String, Value> = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(|r| r.ok()).filter_map(|(p, v)| serde_json::from_str(&v).ok().map(|v| (p, v))).collect();
        Ok(json!({"window_ms": LIVE_MS, "accounts": accounts, "providers": providers, "breakers": breakers, "running": running}))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_pick_the_value_below_which_that_share_falls() {
        let v: Vec<i64> = (1..=100).collect();
        assert_eq!(pct(&v, 0.5), Some(51));
        assert_eq!(pct(&v, 0.95), Some(95));
        assert_eq!(pct(&[], 0.5), None);
    }

    #[test]
    fn a_window_at_a_steady_pace_is_forecast_to_its_reset() {
        let h = 3_600_000;
        let reset = 10 * h;
        // 10% an hour from 20% at hour 0 to 40% at hour 2: 120% by the reset at hour 10, out at hour 8
        let pts = [(0, 20.0, Some(reset)), (h, 30.0, Some(reset + 30_000)), (2 * h, 40.0, Some(reset))];
        let f = forecast(&pts, 2 * h).unwrap();
        assert!((f["at_reset"].as_f64().unwrap() - 120.0).abs() < 0.01);
        assert_eq!(f["runs_out"].as_i64(), Some(8 * h));
        // a reading from the window before does not count
        let pts = [(0, 90.0, Some(h)), (2 * h, 40.0, Some(reset))];
        assert!(forecast(&pts, 2 * h).is_none());
        // no faster than flat: no forecast
        let pts = [(0, 40.0, Some(reset)), (2 * h, 40.0, Some(reset))];
        assert!(forecast(&pts, 2 * h).is_none());
    }

    #[test]
    fn a_daily_cap_counts_what_the_account_spent_on_the_other_computers_too() {
        let d = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&d.path().join("data"), &d.path().join("home")).unwrap();
        let row = |id: &str| crate::model::UsageRow { request_id: id.into(), profile: "routed".into(), harness: "claude".into(), ts: now_ms(), model: "m".into(),
            project: "p".into(), session_id: "s".into(), input: 1, output: 1, cache_read: 0, cache_write: 0, ttft_ms: None, gen_ms: None };
        ctx.db.with(|c| {
            crate::db::upsert_usage(c, &row("far"), "laptop", Some(3.0), None)?;
            // this computer's own usage is the router log's, counted there
            crate::db::upsert_usage(c, &row("here"), &ctx.db.device, Some(5.0), None)?;
            Ok(())
        }).unwrap();
        assert!((spent_today(&ctx, "routed").unwrap() - 3.0).abs() < 1e-9);
        assert_eq!(spent_today(&ctx, "other").unwrap(), 0.0);
        // a model without a list price is named, here or there: the amount does not hold it
        ctx.db.log_route("r", "other", "p", "gateway-model", 200, 1, None, (10, 1, 0, 0)).unwrap();
        ctx.db.log_route("r", "other", "p", "refused-model", 500, 1, None, (0, 0, 0, 0)).unwrap();
        ctx.db.with(|c| { crate::db::upsert_usage(c, &crate::model::UsageRow { profile: "other".into(), model: "far-model".into(), ..row("far2") }, "laptop", None, None)?; Ok(()) }).unwrap();
        assert_eq!(spend_today(&ctx, "other").unwrap(), (0.0, vec!["far-model".to_string(), "gateway-model".into()]));
    }

    #[test]
    fn the_overview_adds_up_the_period_the_one_before_and_each_computer() {
        let d = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&d.path().join("data"), &d.path().join("home")).unwrap();
        let hour = 3_600_000;
        ctx.db.with(|c| {
            for (i, (ago, device, cost)) in [(1, "here", Some(1.0)), (21, "here", None), (23, "laptop", Some(2.0)), (30, "here", Some(4.0)), (24 * 20, "here", Some(8.0)), (24 * 900, "here", Some(16.0))].into_iter().enumerate() {
                let r = crate::model::UsageRow { request_id: i.to_string(), profile: "a".into(), harness: "claude".into(), ts: now_ms() - ago * hour, model: "m".into(), project: "p".into(), session_id: "s".into(),
                    input: 10, output: 1, cache_read: 30, cache_write: 0, ttft_ms: Some(ago * 10), gen_ms: None };
                crate::db::upsert_usage(c, &r, device, cost, None)?;
            }
            Ok(())
        }).unwrap();
        let v = dashboard(&ctx, 24, None, None).unwrap();
        assert_eq!((&v["cur"]["requests"], &v["cur"]["tokens"], &v["cur"]["cost"], &v["cur"]["p50"], &v["cur"]["replies"]), (&json!(3), &json!(123), &json!(3.0), &json!(210), &json!(3)), "{v}");
        assert_eq!((&v["prev"]["requests"], &v["prev"]["cost"], &v["cur"]["hit"]), (&json!(1), &json!(4.0), &json!(0.75)));
        assert_eq!(v["tiles"]["requests"]["by_device"].as_array().unwrap().iter().map(|d| (d["id"].as_str().unwrap(), d["value"].as_i64().unwrap())).collect::<Vec<_>>(), vec![("here", 2), ("laptop", 1)]);
        assert_eq!(v["spark"]["requests"], json!([1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]));
        // the long ranges, read another way
        assert_eq!(dashboard(&ctx, 720, None, None).unwrap()["cur"]["requests"], 5);
        assert_eq!(dashboard(&ctx, 24 * 400, None, None).unwrap()["cur"]["cost"], 15.0);
        assert_eq!(dashboard(&ctx, 24 * 400, Some("codex"), None).unwrap()["cur"]["requests"], 0);
    }

    #[test]
    fn another_computers_login_under_the_same_name_does_not_make_this_one_run_out() {
        let d = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&d.path().join("data"), &d.path().join("home")).unwrap();
        let (h, now) = (3_600_000, 100 * 3_600_000);
        let (mine, theirs) = (now + 100 * h, now + 20 * h);
        ctx.db.quota_point_of("main", "week", 0.0, Some(mine), now - 60 * h, Some("me@example.com")).unwrap();
        ctx.db.quota_point_of("main", "week", 15.0, Some(mine), now - h, Some("Me@example.com")).unwrap();
        // the other computer's "main" is another login, used up, read after this one
        ctx.db.with(|c| Ok(crate::db::quota_point_in(c, "main", "week", 74.0, Some(theirs), now - 30 * h, Some("other-pc"), Some("them@example.com"))?
            && crate::db::quota_point_in(c, "main", "week", 100.0, Some(theirs), now - 1000, Some("other-pc"), Some("them@example.com"))?)).unwrap();
        let f = &forecasts(&ctx, now).unwrap()["main|week"];
        assert!(f["runs_out"].is_null(), "{f}");
        assert!((f["at_reset"].as_f64().unwrap() - 40.7).abs() < 0.1, "15% after 59 h, 101 h to go: {f}");
    }

    #[test]
    fn projects_go_by_their_folder_name() {
        assert_eq!(project_name("C:\\Projects\\platform-gitops\\"), "platform-gitops");
        assert_eq!(project_name("/home/a/site"), "site");
        assert_eq!(project_name(""), "(no folder)");
    }
}
