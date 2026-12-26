// Limits, with no page behind them: the account as every page draws it, the one rule for a recommendation and
// the tray popup's lines. The Overview, Accounts and the tray popup (popup.js) share these; nothing here
// imports a page, so the popup's small window loads no page's timers or listeners.

import { S, call, listedTools, patch } from './core.js';
import { esc, toolIcon, icon, blockMeter } from './lib.js';

// sync is on with a folder or a hub, or with paired computers: computers.js's rule, said again here because that module
// carries the Computers dialogs and their timers
const syncOn = (c) => !!c && (c.mode !== 'off' || (c.peers || []).length > 0 || !!(S.state && S.state.settings && S.state.settings.direct_connection));

export const TOOL = { claude: 'Claude Code', codex: 'Codex', opencode: 'OpenCode', agy: 'Antigravity', pi: 'Pi', omp: 'Oh My Pi', copilot: 'GitHub Copilot', dsh: 'DeepSeek Harness', grok: 'Grok' };
/** The tools whose plans have windows to read; the others show usage only. */
export const PLAN_TOOLS = ['claude', 'codex', 'agy', 'grok'];
export const money = (c, d = 2) => (c == null ? '—' : '$' + c.toLocaleString(undefined, { minimumFractionDigits: d, maximumFractionDigits: d }));
/** "4 h 08 m", "2 d 14 h": the reference's duration. */
export function fmtDuration(ms) {
  if (ms == null || isNaN(ms)) return '—';
  const m = Math.max(1, Math.round(ms / 60000));
  if (m < 60) return `${m} m`;
  const h = Math.floor(m / 60), rm = m % 60;
  if (h < 24) return rm ? `${h} h ${String(rm).padStart(2, '0')} m` : `${h} h`;
  const d = Math.floor(h / 24), rh = h % 24;
  return rh ? `${d} d ${rh} h` : `${d} d`;
}
/** "Today 19:50" within 18 hours, else "Sun 00:56". */
export function fmtAbsoluteReset(at, now = Date.now()) {
  if (at == null) return '—';
  const t = new Date(at), hhmm = `${String(t.getHours()).padStart(2, '0')}:${String(t.getMinutes()).padStart(2, '0')}`;
  return at - now < 18 * 3600e3 && at >= now ? `Today ${hhmm}` : `${t.toLocaleDateString('en-US', { weekday: 'short' })} ${hhmm}`;
}
const emailOf = (p) => p.identity.email || p.expected_email || '';
/** What a routed account goes through, in words: its connections in their order, or the name of a route the user made. */
export function routeText(p) {
  const r = ((S.state && S.state.routes) || []).find((x) => x.id === p.route), names = (S.state && S.state.connections) || {};
  return r && r.auto ? r.providers.map((id) => names[id] || id).join(', then ') : p.route || '';
}
const planOf = (p) => (p.kind === 'api_key' ? ['API key', 'warn'] : p.kind === 'routed' ? [`Routed · ${routeText(p)}`, 'r2'] : !p.identity.logged_in ? ['Not logged in', 'neg'] : p.identity.needs_login ? ['Login expired', 'neg'] : [p.identity.plan || 'Logged in', 'ac']);
/** The setting: limits as what is left (the default) or what is used. */
export const showUsed = () => !!(S.state && S.state.settings && S.state.settings.quota_display === 'used');

export const quotaSource = (source) => ({ codex: 'Codex rollout', 'claude-code': 'Claude usage cache', live: 'Live reading', 'grok-log': 'Grok log', elsewhere: 'Limits history' })[source] || '';
const freshLimitRead = (at, now) => at > 0 && at <= now && now - at <= (S.state?.settings?.quota_max_age_minutes ?? 10) * 60000;
export const freshCredits = (c, now) => !!c && freshLimitRead(c.fetched_at, now);
export const freshReset = (r, now) => !!r && r.checked_at <= now && now < r.valid_until;
export function creditText(c, short = false) {
  if (!c) return 'Not reported';
  if (c.enabled != null) return c.enabled ? 'On' : 'Off';
  if (c.unlimited === true) return 'Unlimited credits';
  if (c.balance != null) {
    const n = c.balance.toLocaleString(undefined, { maximumFractionDigits: short && c.balance >= 1 ? 0 : 2 });
    return short ? `Credits ${n}` : `${n} credits`;
  }
  return c.has_credits === false ? 'No credits' : 'Balance not reported';
}

/** A cache flag alone cannot say which window a reset covers. Point to the offer only when it may matter soon. */
export function resetHint(a, w, now = Date.now()) {
  if (a.needsLogin || a.mismatch || a.kind !== 'subscription' || !w?.open || w.resetsAt <= now) return '';
  const untilOut = w.left === 0 ? 0 : w.outAt == null ? null : w.outAt - now;
  if (untilOut == null || untilOut > 3600000) return '';
  if (a.tool === 'codex' && a.p.quota?.source === 'codex' && freshLimitRead(a.readAt, now)) return 'Check reset options in Codex';
  const r = a.p.quota?.unused_reset;
  return r?.holds_unused_reset && freshReset(r, now) && now + Math.max(0, untilOut) < r.valid_until ? 'Check reset coverage in Claude' : '';
}

/** An account as every page draws it: the profile with its windows (left, used, reset, the forecast), its cap, and
 * where it runs; x is limits_extra (forecast, caps), pcs the computers (for sessions elsewhere). */
export function acctView(p, x = {}, now = Date.now(), pcs = null) {
  const tiers = (p.quota && p.quota.tiers) || [];
  const needsLogin = p.kind === 'subscription' && (p.identity.needs_login || !p.identity.logged_in);
  const windows = tiers.map((t) => {
    const f = x.forecast && x.forecast[p.name + '|' + t.id];
    const used = Math.min(100, Math.round(t.used)), left = Math.max(0, 100 - used), open = !!(t.resets_at && t.resets_at > now);
    const out = f && f.runs_out && open && f.runs_out < t.resets_at ? f.runs_out : null;
    return { id: t.id, label: t.label, kind: t.id === 'session' ? '5h' : t.id === 'week' ? 'week' : 'model', used, left, open, resetsAt: t.resets_at || null, resetMs: open ? t.resets_at - now : 0, outAt: out, outMs: out ? out - now : null, forecastAtReset: f ? Math.min(100, Math.round(f.at_reset)) : null };
  });
  const c = x.caps && x.caps[p.name], mid = new Date(now); mid.setHours(24, 0, 0, 0);
  const me = pcs && pcs.this ? pcs.this.id : 'this';
  const far = pcs && syncOn(pcs) ? (pcs.peers || []).flatMap((d) => (d.running || []).filter((r) => r.profile === p.name).map((r) => ({ ...r, device: d.id }))) : [];
  const on = [...new Set([...(p.running.length ? [me] : []), ...far.map((r) => r.device)])];
  const [plan, planTone] = planOf(p);
  return { p, id: p.name, name: p.label, tool: p.harness, kind: p.kind, plan, planTone, email: emailOf(p), folder: p.home, isMain: !!p.main, needsLogin, measured: windows.length > 0,
    added: p.created_at ? new Date(p.created_at).toLocaleDateString([], { day: 'numeric', month: 'short' }) : '', readAt: (p.quota && p.quota.fetched_at) || null, windows, far,
    cap: c ? { limitUsd: c.cap, spentUsd: c.spent, resetMs: mid - now, unpriced: c.unpriced || [] } : null, route: routeText(p), openSessions: p.running.length + far.length, computers: on,
    noPlan: !PLAN_TOOLS.includes(p.harness) || p.kind !== 'subscription', mismatch: !!p.email_mismatch };
}
/** Every shown account, as acctView draws it. */
export const accountViews = (st, x, now, pcs) => { const ids = listedTools(st).map((h) => h.id); return st.profiles.filter((p) => ids.includes(p.harness)).map((p) => acctView(p, x, now, pcs)); };
/** The one rule for a recommendation: a subscription, signed in, with measured windows none of which is used up. */
export const eligible = (a) => a.kind === 'subscription' && !a.needsLogin && a.measured && a.windows.every((w) => !w.open || w.left > 0);
export const w5of = (a) => a.windows.find((w) => w.kind === '5h');
export const wkof = (a) => a.windows.find((w) => w.kind === 'week') || a.windows[0];
/** The limits in the order every page draws them: the week, each model's own limit (Claude's Fable), then the 5-hour window. */
export const orderedWindows = (a) => { const wk = wkof(a), w5 = w5of(a); return [wk, ...a.windows.filter((w) => w !== wk && w !== w5), w5].filter((w, i, l) => w && l.indexOf(w) === i); };
/** A row's three fixed places, so a limit sits in the same column on every row: the week, the first model's limit, the
 * 5-hour window. A place the account has no limit for is null (trailing ones are dropped); further models are `rest`. */
export function limitSlots(a) {
  const wk = wkof(a), w5 = w5of(a), models = a.windows.filter((w) => w !== wk && w !== w5);
  const slots = [wk || null, models[0] || null, w5 && w5 !== wk ? w5 : null];
  while (slots.length && !slots[slots.length - 1]) slots.pop();
  return { slots, rest: models.slice(1) };
}
/** A limit's own short name: "Fable" of "Week · Fable". */
export const modelName = (w) => w.label.split(' · ').pop();
/** The limit that stops an account now: its 5-hour window or its week used up, the one that comes back last. A
 * model's own limit used up stops that model only, so it does not lock the account. */
export const lockOf = (a) => [w5of(a), wkof(a)].filter((w, i, l) => w && l.indexOf(w) === i && w.kind !== 'model' && w.open && w.left === 0).sort((x, y) => y.resetMs - x.resetMs)[0] || null;
/** What an account's row says in a word or two, as [tone, icon, the words]: Today's roster and the Accounts roster say
 * the same, and the state never rests on the meter's colour. `m` is metricsOf() of the accounts drawn. */
export function acctState(a, m) {
  if (a.needsLogin) return ['bad', 'key', a.p.identity.needs_login ? 'Login expired' : 'Not logged in'];
  if (a.cap) return ['acc', 'coin', 'Daily cap'];
  if (a.kind !== 'subscription') return ['acc', 'coin', 'Pay per use'];
  if (!a.measured) return a.noPlan ? ['', 'infinity', 'No plan limits'] : ['', 'empty', 'Not read'];
  if (lockOf(a)) return ['bad', 'empty', 'Used up'];
  const spent = a.windows.find((w) => w.open && w.left === 0);
  if (spent) return ['warn', 'alert', `${modelName(spent)} used up`];
  if (m.atRisk.some((r) => r.acct === a)) return ['warn', 'alert', 'Running out'];
  return Math.min(...a.windows.map((w) => w.left)) < 25 ? ['warn', 'alert', 'Running low'] : ['ok', 'check', 'Has room'];
}
/** A limit as a block meter: "Week", "5 h" or the model's name, with what is left (or used, by the setting) in words.
 * `row` is the one-line form of a roster; the cells always show what is left. */
const limitLabel = (w) => (w.kind === '5h' ? '5 h' : w.kind === 'week' ? 'Week' : modelName(w));
export const limitMeter = (w, used = showUsed(), row = false) => blockMeter({ label: limitLabel(w), left: w.left, row, text: used ? `${w.used}%<small> used</small>` : '' });
/** What is left of a routed account's daily cap, 0 to 100. */
/** What a cap does not hold, said behind its amount: the models used today that have no list price. */
export const unpricedText = (a) => (a.cap.unpriced.length ? `, without ${a.cap.unpriced.join(', ')} (no list price)` : '');
export const capLeft = (a) => Math.max(0, Math.round(100 - (a.cap.spentUsd / a.cap.limitUsd) * 100));

/** Most room, resets soonest, and every window running out: the Overview's deck, the Accounts finding and the tray share these. */
export function metricsOf(accts) {
  const measured = accts.filter((a) => a.measured);
  const byRoom = measured.filter(eligible).sort((a, b) => (wkof(b).left - wkof(a).left) || ((w5of(b) || {}).left || 0) - ((w5of(a) || {}).left || 0));
  const bestRoomAcct = byRoom[0] || null;
  const expiringAcct = byRoom.filter((a) => w5of(a) && w5of(a).open && w5of(a).left >= 50).sort((a, b) => w5of(a).resetMs - w5of(b).resetMs)[0] || bestRoomAcct;
  const atRisk = [];
  for (const a of measured) for (const w of a.windows) if (w.open && (w.left === 0 || w.outMs != null)) atRisk.push({ acct: a, win: w, outMs: w.left === 0 ? 0 : w.outMs, gapMs: w.resetMs - (w.left === 0 ? 0 : w.outMs) });
  atRisk.sort((x, y) => x.outMs - y.outMs);
  return { bestRoomAcct, expiringAcct, atRisk, primaryRisk: atRisk[0] || null };
}

/** A room bar: the track with what is left (or used) filled, as an SVG whose width is an attribute. */
export const winTrack = (pct, tone = '', forecastAt = null) => `<svg class="win-track" aria-hidden="true"><rect class="win-fill ${tone}" width="${Math.max(0, Math.min(100, pct))}%" height="100%" rx="3"/>${forecastAt != null ? `<line class="limit-forecast" x1="${forecastAt}%" x2="${forecastAt}%" y1="-3" y2="9"/>` : ''}</svg>`;

// ---------- the tray popup: every account on a line with its week as a block meter, in the tray's own window (limits.html) ----------
export function trayHtml(accts) {
  const { bestRoomAcct: best } = metricsOf(accts), b5 = best && w5of(best), bw = best && wkof(best), used = showUsed();
  // under the name: when the week resets, or why there is no meter to draw
  const line = (a) => { const wk = a.measured && wkof(a); return a.needsLogin ? 'Sign in to read its limits' : wk && wk.open ? `resets in ${fmtDuration(wk.resetMs)}` : a.cap ? `Daily cap · ${money(a.cap.limitUsd - a.cap.spentUsd)} left` : a.kind !== 'subscription' ? 'Pay per use' : !a.measured ? (a.noPlan ? 'No plan limits' : 'Limits not read') : wk.resetsAt ? 'The week has reset' : 'No week open'; };
  const meter = (a) => (a.needsLogin ? '' : a.cap ? blockMeter({ label: 'Cap', left: capLeft(a), row: true, text: used ? `${100 - capLeft(a)}%<small> used</small>` : '' }) : a.measured ? limitMeter(wkof(a), used, true) : '');
  const why = best ? [b5 && b5.open ? `${used ? b5.used : b5.left}% of the 5 h window ${used ? 'used' : 'left'}` : '', bw && bw.open ? `${esc(bw.label.toLowerCase())} resets ${esc(fmtAbsoluteReset(bw.resetsAt))}` : ''].filter(Boolean).join(', ') : '';
  return `<aside class="tray-popup" role="dialog" aria-label="Limits of every account" tabindex="-1">
    <div class="tray-head"><span class="tray-title"><span class="brand-logo" id="tray-mark"></span>Limits, ${accts.length} ${accts.length === 1 ? 'account' : 'accounts'}</span></div>
    <div class="tray-next">${best ? `Use next: <b>${esc(best.name)}</b>${why ? ` (${why})` : ''}.` : accts.length ? 'Limits not read: no recommendation.' : 'No accounts configured.'}</div>
    ${accts.length ? `<div class="tray-rings-grid" data-testid="nav-limits">${accts.map((a) => `<button class="tray-ring-card" data-act="tray-open" data-name="${esc(a.id)}" data-key="${esc(a.id)}" title="Open ${esc(a.name)}" data-testid="nav-limit-${esc(a.id)}">${toolIcon(a.tool, 18)}<span class="who"><b class="name">${esc(a.name)}</b><span class="sub">${esc(line(a))}</span></span>${meter(a)}</button>`).join('')}</div>` : '<div class="tray-empty">No accounts configured. Add one on Accounts.</div>'}
  </aside>`;
}
/** Draw the popup window's content (limits.html) from the state read; the mark is drawn by the caller. */
export async function drawTray(root) {
  // the rings first, from the state already read; the forecasts patch in when their read returns (seconds, on a busy database)
  const html = (x) => trayHtml(accountViews(S.state, x, Date.now(), S.cache.computers));
  if (root.innerHTML) patch(root, html(S.cache.extra || {})); else root.innerHTML = html(S.cache.extra || {});
  const x = await call('limits_extra').catch(() => null);
  if (x) { S.cache.extra = x; patch(root, html(x)); }
}

// ---------- the week's reset (Today's roster and runway, Accounts' column, an account's page) ----------
const DAY = 864e5;
/** The open weekly window an account's reset is told by: a countdown that does not jump every five hours. */
export const weekWin = (a) => (a.measured && !a.needsLogin ? a.windows.find((w) => w.kind === 'week' && w.open) || null : null);
/** ↻ and the time to the week's reset, violet inside a day; nothing for an account without an open week. */
export const resetChip = (a, now = Date.now()) => {
  const w = weekWin(a);
  return w ? `<span class="rs-chip ${w.resetMs < DAY ? 'soon' : ''}" title="The week resets ${esc(fmtAbsoluteReset(w.resetsAt, now))}, in ${esc(fmtDuration(w.resetMs))}" data-testid="reset-in-${esc(a.id)}">${icon('refresh', true)}<span class="b-sr">Week resets in </span>${esc(fmtDuration(w.resetMs))}</span>` : '';
};
/** The local midnights from now to +7 d, as ms from now: the lane's day lines and the axis's days. */
const midnights = (now) => { const out = [], d = new Date(now); d.setHours(24, 0, 0, 0); while (d.getTime() < now + 7 * DAY) { out.push(d.getTime() - now); d.setDate(d.getDate() + 1); } return out; };
const at7 = (ms) => (Math.min(100, Math.max(0, (ms / (7 * DAY)) * 100))).toFixed(2) + '%';
/** A window from now to +7 d as one lane (the old Overview's runway): filled to the reset's tick while it lasts, amber
 * up to the estimated run-out and striped from there to the reset, striped alone when used up. `sm`: the thin form. */
export function resetLane(w, now = Date.now(), sm = false) {
  const gate = at7(w.resetMs), grid = midnights(now).map((m) => `<i class="g" style="left:${at7(m)}"></i>`).join('');
  const body = w.left === 0 ? `<i class="x" style="left:0;width:max(8px, ${gate})"></i>`
    : w.outMs != null ? `<i class="f warn" style="width:${at7(w.outMs)}"></i><i class="x" style="left:${at7(w.outMs)};width:calc(${gate} - ${at7(w.outMs)})"></i>`
    : `<i class="f" style="width:${gate}"></i>`;
  return `<span class="rs-lane ${sm ? 'sm' : ''}" aria-hidden="true">${grid}${body}<i class="t" style="left:${gate}"></i></span>`;
}
/** The days over a set of lanes: Now, then each day's name at its noon. */
export const laneAxis = (now = Date.now()) => `<span class="rs-axis" aria-hidden="true"><span class="now">Now</span>${midnights(now).slice(0, 6).map((m) => `<span style="left:${at7(m + DAY / 2)}">${new Date(now + m + 1).toLocaleDateString('en-US', { weekday: 'short' })} ${new Date(now + m + 1).getDate()}</span>`).join('')}</span>`;
/** "today 16:28", "Thu 10 Dec 09:20": a reset's moment in words. */
export const resetAt = (at, now = Date.now()) => { const t = new Date(at), hm = `${String(t.getHours()).padStart(2, '0')}:${String(t.getMinutes()).padStart(2, '0')}`; return new Date(now).toDateString() === t.toDateString() ? `today ${hm}` : `${t.toLocaleDateString('en-US', { weekday: 'short' })} ${t.getDate()} ${t.toLocaleDateString('en-US', { month: 'short' })} ${hm}`; };
