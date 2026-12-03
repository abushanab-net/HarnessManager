// Today (Daybook, design/variations/daybook: the "home" screen). Session-first: the greeting with one status sentence
// and the totals; what waits for you, answered here; the shelf of pinned projects; what runs now and the sessions to
// pick up again; and at the right the New session panel: the folder, the compact roster of every account with its
// block meters and its state in words, the recommended one and why, and Start. Under the first screen, as before: the
// 53-week year clock and the latest replies with the request log behind a button.
// Measured numbers are plain; estimates carry ≈; — means not read. No tokens-per-second on this page.
// The 1.10 accounts runway (its table, lanes, legend and the selected-route strip) has no place in this page: its code
// is kept below without a caller and listed in design/variations/shared/DEAD.md.

import { S, call, view, render, attempt, loadState, action, acctName, shownTools, warmPage, keepPage, patch, openDialog, dlgHead, dialogOpen, mutate, openMenu, needsMark, pickFolder, toast } from './core.js';
import { esc, fmt, hm, dur, when, toolIcon, brandMark, icon, blockMeter, blockCells } from './lib.js';
import { accountViews, metricsOf, fmtDuration, fmtAbsoluteReset, money, TOOL, w5of, wkof, showUsed } from './accounts.js';
import { creditText, freshCredits, freshReset, resetHint, limitSlots, roomCls, roomText } from './limits.js';
import { computersStatus, syncOn, computers, nameOf, scope, setScope } from './computers.js';
import { pageHead, plural, seg } from './parts.js';
import { resumeData, canResume, reasonShort } from './resume.js';
import { sendAnswer } from './sessions.js';

const RANGES = [['today', 0], ['7d', 168], ['30d', 720], ['all', 24 * 400]], RANGE_LABEL = { today: 'Today', '7d': '7 d', '30d': '30 d', all: 'All' };
// the range, as the tokens figure says it: "48.2M tokens today", "in 7 days"
const RANGE_WORD = { today: 'today', '7d': 'in 7 days', '30d': 'in 30 days', all: 'in all' };
const WINDOWS = [['both', '5h + Week'], ['5h', '5-hour only'], ['week', 'Weekly only']];
const USE_KEY = 'hm.usenext';
// the page's own choices: the tool the replies are of, the tool the recommendation is for (remembered), which
// computer's sessions, the range of the totals, the year clock's computer, the 5-hour preference, the account picked in
// the roster (none: the recommended one), the folder a new session starts in (none: where the tool starts), and the
// loaded replies. `windowMode` was the runway's choice of window; verdictOf still reads it, always as 'both'.
const st = { harness: '', useTool: (() => { try { return localStorage.getItem(USE_KEY) || ''; } catch { return ''; } })(), livePc: 'all', range: 'today', device: '', windowMode: 'both', preferExpiring: false, selected: null, dir: '', rows: [], total: 0 };
const H = 3600e3, DAY = 24 * H, HORIZON = 7 * DAY;
const ago = (ms) => (ms < 60000 ? 'just now' : dur(ms) + ' ago');
const TIMING = 'Approximate: worked out from the times each tool wrote the parts of the answer to its log';
const firstReply = (r) => (r.ttft_ms != null ? `≈ ${(r.ttft_ms / 1000).toFixed(1)} s` : '<span class="dash">—</span>');
const timeCell = (ts) => (new Date(ts).toDateString() === new Date().toDateString() ? hm(ts) : new Date(ts).toLocaleDateString([], { day: 'numeric', month: 'short' }) + ' ' + hm(ts));
/** A segmented choice whose labels are markup (an icon, a count); parts.js seg() takes plain words.
 * `opts` is [[value, label markup, the name said on hover and to a screen reader, testid]…]. */
const segOf = (label, opts, cur, act, cls = '') => `<div class="seg ${cls}" role="group" aria-label="${esc(label)}">${opts.map(([v, html, name, tid]) => `<button type="button" class="${v === cur ? 'on' : ''}" aria-pressed="${v === cur}" data-act="${act}" data-v="${esc(v)}" ${name ? `title="${esc(name)}" aria-label="${esc(name)}"` : ''} data-testid="${esc(tid)}">${html}</button>`).join('')}</div>`;
/** A button that opens a short menu of choices and names the one chosen. */
const pick = (act, label, text, testid, cls = '') => `<button type="button" class="btn sm ${cls}" data-act="${act}" aria-haspopup="menu" aria-label="${esc(label)}: ${esc(text)}" title="${esc(label)}" data-testid="${testid}">${esc(text)}<span aria-hidden="true">▾</span></button>`;

// ---------- the computers: this one first, each with the colour its dot has everywhere ----------
function pcList(state, pcs) {
  const list = syncOn(pcs) ? computers(pcs) : [{ id: pcs && pcs.this ? pcs.this.id : 'this', name: (pcs && pcs.this && pcs.this.name) || state.computer || 'this computer' }];
  return list.map((c, i) => ({ id: c.id, name: c.name, ci: i % 4 }));
}
const pcDot = (pcs, id, title = '') => { const c = pcs.find((x) => x.id === id); return c ? `<i class="pc-dot c${c.ci}" title="${esc(title || c.name)}"></i>` : ''; };

/** The sessions running now: this computer's consoles and, with sync on, every other computer's; `titles` names them. */
function runningSessions(state, d, pcs, me, titles) {
  const by = Object.fromEntries(state.profiles.map((p) => [p.name, p]));
  const folder = (r) => (r.cwd || '').split(/[\\/]/).filter(Boolean).pop() || 'folder unknown';
  const named = (s) => { const t = titles[s.accountId + '/' + s.id] || {}; return { ...s, title: t.title || (s.id ? 'Untitled session' : 'New console'), project: t.project_name || s.project, pkey: (s.cwd && t.project_key) || '' }; };
  const here = state.profiles.flatMap((p) => p.running.map((r) => ({ id: r.session_id || '', pid: r.pid, cwd: r.cwd || '', project: folder(r), computer: me, accountId: p.name, tool: p.harness, since: r.started_at, streaming: !!((d.dash.live.accounts || {})[p.name] || {}).tokens })));
  const far = syncOn(pcs) ? (pcs.peers || []).flatMap((pc) => (pc.running || []).map((r) => ({ id: r.session_id || '', cwd: r.cwd || '', project: folder(r), computer: pc.id, accountId: r.profile, tool: (by[r.profile] || {}).harness || '', since: r.started_at, streaming: false }))) : [];
  return [...here, ...far].map(named);
}

// ---------- the readouts: the number for the range; its change against the period before is said on hover ----------
function change(cur, prev, kind) {
  if (cur == null || prev == null) return '—';
  if (kind === 'pct') { if (!prev) return cur ? 'new' : '—'; const d = Math.round(((cur - prev) / prev) * 100); return `≈ ${d > 0 ? '+' : d < 0 ? '−' : '±'}${Math.abs(d)}%`; }
  if (kind === 'money') { const d = cur - prev; return `≈ ${d >= 0 ? '+' : '−'}${money(Math.abs(d), 0)}`; }
  const d = Math.round((cur - prev) * 100); return `≈ ${d >= 0 ? '+' : '−'}${Math.abs(d)} pt`;
}
function readouts(k, nPcs) {
  const c = k.cur, p = k.prev, fresh = !p.requests || st.range === 'all';
  const vs = (...a) => (fresh ? '' : ` · ${change(...a)} against the period before`);
  const rd = (key, value, label, title) => `<div title="${esc(title)}" data-testid="kpi-${key}"><b>${value}</b><span>${label}</span></div>`;
  return `<div class="ov-readouts">${rd('tokens', fmt(c.tokens), 'tokens', `${plural(c.requests, 'request')} ${RANGE_LABEL[st.range].toLowerCase()}${nPcs > 1 ? `, ${nPcs} computers combined` : ''}${vs(c.tokens, p.tokens, 'pct')}`)}${rd('cost', c.cost == null ? '—' : '≈ ' + money(c.cost, c.cost >= 100 ? 0 : 2), 'at list prices', `What these tokens would cost at API list prices; subscriptions are not billed per token${vs(c.cost, p.cost, 'money')}`)}${rd('hit', `${Math.round(c.hit * 100)}%`, 'cached', `The share of input read from the cache${vs(c.hit, p.hit, 'pt')}`)}</div>`;
}

// ---------- the year clock: 53 weeks around, Monday inside to Sunday outside; crisp wedge cells ----------
function yearClock(days, pcs, dev) {
  const val = (d) => (dev ? ((d.by_device || {})[dev] || 0) : d.tokens);
  const max = Math.max(1e-9, ...days.map(val)), best = days.reduce((a, d) => (val(d) > val(a) ? d : a), days[0]);
  const cx = 78, cy = 78, rIn = 30, rOut = 67, stepA = (2 * Math.PI) / 54, stepR = (rOut - rIn) / 7;
  const first = new Date(days[0].day + 'T12:00'), off = (first.getDay() + 6) % 7;
  const parts = [];
  let lastM = -1;
  days.forEach((d, i) => {
    const date = new Date(d.day + 'T12:00'), week = Math.floor((i + off) / 7), day = (i + off) % 7, v = val(d) / max;
    const lv = v >= 0.85 ? 4 : v >= 0.55 ? 3 : v >= 0.3 ? 2 : v >= 0.08 ? 1 : v > 0 ? 1 : 0;
    const a0 = week * stepA - Math.PI / 2 + 0.03, a1 = a0 + stepA * 0.78, r0 = rIn + day * stepR + 0.4, r1 = r0 + stepR - 0.9;
    const P = (r, a) => `${(cx + Math.cos(a) * r).toFixed(1)},${(cy + Math.sin(a) * r).toFixed(1)}`;
    const label = `${date.toLocaleDateString([], { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' })}: ${dev ? `${fmt(val(d))} tokens on ${esc(nameOf(pcs, dev))}` : `${fmt(d.tokens)} tokens · ${d.requests} requests · ${money(d.cost)}`}`;
    parts.push(`<path class="yc-cell lv-${lv} ${d === best && val(best) ? 'best' : ''}" d="M${P(r0, a0)} L${P(r0, a1)} L${P(r1, a1)} L${P(r1, a0)} Z"><title>${esc(label)}</title></path>`);
    if (day === 0 && date.getMonth() !== lastM) { lastM = date.getMonth(); const am = week * stepA - Math.PI / 2 + stepA * 0.4; parts.push(`<text x="${(cx + Math.cos(am) * 73).toFixed(1)}" y="${(cy + Math.sin(am) * 73).toFixed(1)}" text-anchor="middle" dominant-baseline="central">${date.toLocaleDateString([], { month: 'short' })[0]}</text>`); }
  });
  const bv = val(best), total = days.reduce((s, d) => s + val(d), 0);
  const centre = dev ? `<small>${esc(nameOf(pcs, dev))} (53w)</small><b>53-wk total</b><span>${fmt(total)}</span>` : `<small>busiest day</small><b>${bv ? new Date(best.day + 'T12:00').toLocaleDateString([], { day: 'numeric', month: 'short' }) : '—'}</b><span>${bv ? fmt(bv) : 'no usage yet'}</span>`;
  return { svg: `<div class="year-clock-svg-box"><svg width="156" height="156" viewBox="0 0 156 156" role="img" aria-label="Daily usage over the last 53 weeks, as a year clock" data-testid="heatmap">${parts.join('')}</svg><div class="year-clock-center">${centre}</div></div>`, best, bv, total };
}

// ---------- what a window says, in the few words a row has room for ----------
/** A per-model limit's short name: "Fable" of "Week · Fable". */
const modelName = (w) => w.label.split(' · ').pop();
const shortName = (w) => (w.kind === '5h' ? '5h' : w.kind === 'week' ? 'Wk' : modelName(w));
const longName = (w) => (w.kind === '5h' ? '5-hour' : w.kind === 'week' ? 'Week' : modelName(w));
/** "15:07" today, "Fri 09:00" another day, "next Tue" on today's weekday a week away. */
const clock = (at, now) => (at - now > DAY && new Date(at).getDay() === new Date(now).getDay() ? 'next ' + new Date(at).toLocaleDateString('en-US', { weekday: 'short' }) : fmtAbsoluteReset(at, now).replace(/^Today /, ''));
const dayOf = (at, now) => fmtAbsoluteReset(at, now).replace(/^Today /, 'today ');
/** A stretch of time in one unit, for a line with little room: "40 m", "21 h", "3 d". */
const about = (ms) => (ms < H ? `${Math.max(1, Math.round(ms / 60000))} m` : ms < 2 * DAY ? `${Math.round(ms / H)} h` : `${Math.round(ms / DAY)} d`);
/** The shared windows (5-hour, week) that are used up: the account cannot start until the last of them is back. */
const lockOf = (a) => [w5of(a), wkof(a)].filter((w, i, l) => w && l.indexOf(w) === i && w.kind !== 'model' && w.open && w.left === 0).sort((x, y) => y.resetMs - x.resetMs)[0] || null;
/** The window a row's lane and verdict speak for: the 5-hour or the weekly one when that is the choice; else a window
 * that is used up, else the one on pace to run out first, else the week. */
function governing(a) {
  const w5 = w5of(a), wk = wkof(a);
  if (st.windowMode === '5h') return w5 || null;
  if (st.windowMode === 'week') return wk && wk !== w5 ? wk : null;
  return lockOf(a) || a.windows.find((w) => w.open && w.left === 0) || a.windows.filter((w) => w.outAt).sort((x, y) => x.outAt - y.outAt)[0] || wk || w5 || null;
}
const toneOf = (w) => (w.left === 0 ? 'bad' : w.kind === '5h' ? (w.left <= 25 ? 'warn' : w.open && w.resetMs <= 2 * H && w.left >= 75 ? 'spare' : '') : (w.outMs != null || w.left <= 30 ? 'warn' : ''));
/** A limit bar: what is left (or used) filled, as an SVG whose width is an attribute. */
const bar = (pct, tone) => `<svg class="ov-bar" aria-hidden="true"><rect class="${tone}" width="${Math.max(0, Math.min(100, pct))}%" height="100%" rx="3"/></svg>`;

/** Column 2: the limits in one line, in three fixed places (week, a model's own, 5-hour), each coloured by what is
 * left of it; a second model's limit and further sit behind "+N". */
function limitsCell(a, used, now) {
  const lim = (name, title, pct, tone, num) => `<div class="ov-lim" title="${esc(title)}"><div class="t"><span>${esc(name)}</span><b class="${num}">${pct}%</b></div>${bar(pct, tone)}</div>`;
  if (a.cap) {
    const leftUsd = a.cap.limitUsd - a.cap.spentUsd, left = Math.max(0, Math.round((leftUsd / a.cap.limitUsd) * 100));
    return `<div class="ov-lims">${lim('Cap', `Daily router spend cap: ${money(leftUsd)} left of ${money(a.cap.limitUsd)}`, used ? 100 - left : left, 'r2', left === 0 ? 'negT' : '')}</div>`;
  }
  if (!a.measured) return `<span class="ov-unread" title="${a.needsLogin ? 'Not read: log in to read its limits' : a.noPlan ? 'No plan limits to read' : 'Not read yet: its limits show after it runs on this computer, or after a refresh'}">—</span>`;
  // three fixed places (week, a model's own limit, 5-hour), so each limit is in the same column on every row
  const { slots, rest: more } = limitSlots(a);
  const tip = (w) => `${w.label}: ${w.left}% left (${w.used}% used)${w.open ? ' · resets ' + fmtAbsoluteReset(w.resetsAt, now) : ''}${toneOf(w) === 'spare' ? ' · spare room before the reset' : ''}`;
  return `<div class="ov-lims ${more.length ? 'more' : ''}">${slots.map((w) => (w ? lim(shortName(w), tip(w), used ? w.used : w.left, roomCls(w.left), roomText(w.left)) : '<div class="ov-lim gap" aria-hidden="true"></div>')).join('')}${more.length ? `<span class="ov-more" title="${esc(more.map(tip).join('\n'))}" data-testid="more-${esc(a.id)}">+${more.length}</span>` : ''}</div>`;
}
/** Column 3: one lane from now to +7 d (+5 h for the 5-hour window alone): filled to the reset's tick; from the
 * estimated run-out to the reset it is striped. */
function laneCell(a, w, now) {
  const short = st.windowMode === '5h', scale = short ? 5 * H : HORIZON, parts = short ? 5 : 7;
  const cap = !short && a.cap ? { open: true, resetMs: a.cap.resetMs, left: 1, outMs: null } : null;
  w = w || cap;
  if (!w || !w.open) return '<svg class="ov-lane none" aria-hidden="true"><line x1="0" x2="100%" y1="4" y2="4"/></svg>';
  const at = (ms) => Math.min(100, (ms / scale) * 100), gate = at(w.resetMs), out = w.left === 0 ? 0 : w.outMs != null ? at(w.outMs) : null;
  // a stretch too short to see is drawn 2.5% wide, and the tick stands at its end
  const end = out === null ? gate : Math.max(gate, Math.min(100, out + 2.5));
  const grid = Array.from({ length: parts - 1 }, (_, i) => `<line class="g" x1="${(((i + 1) / parts) * 100).toFixed(2)}%" x2="${(((i + 1) / parts) * 100).toFixed(2)}%" y1="0" y2="8"/>`).join('');
  return `<svg class="ov-lane" aria-hidden="true">${grid}${out === null ? `<rect class="fill" width="${gate.toFixed(1)}%" height="8" rx="2"/>` : `<rect class="fill warn" width="${out.toFixed(1)}%" height="8" rx="2"/><rect class="starve" x="${out.toFixed(1)}%" width="${(end - out).toFixed(1)}%" height="8"/>`}<rect class="tick" x="${end.toFixed(1)}%" y="-5" width="2" height="18" rx="1" transform="translate(-1 0)"/></svg>`;
}
/** Column 4: ONE short phrase, with its tone and what a hover adds; `today` is the list price of today's tokens. */
function verdictOf(a, w, now, today) {
  if (a.needsLogin) return ['negT', a.p.identity.needs_login ? 'Login expired' : 'Not logged in', 'Its limits cannot be read until it is logged in'];
  if (a.cap) return ['plain', `≈ ${money(a.cap.spentUsd)} of ${money(a.cap.limitUsd)} today`, `Routed through ${a.route || 'the local router'}: the daily cap resets in ${fmtDuration(a.cap.resetMs)}`];
  if (a.kind !== 'subscription') return ['plain', `Pay per use${today != null ? ` · ≈ ${money(today)} today` : ''}`, a.kind === 'routed' ? `Routed through ${a.route || 'the local router'}; no daily cap` : 'An API key: billed per token, no plan limits'];
  if (!a.measured) return ['plain', a.noPlan ? 'No plan limits' : 'Limits not read', a.noPlan ? `${TOOL[a.tool] || a.tool} has no plan limits to read` : 'Its limits show after it runs on this computer, or after a refresh'];
  if (!w) return ['plain', '—', st.windowMode === '5h' ? 'No 5-hour window' : 'No weekly window'];
  const model = w.kind === 'model' ? modelName(w) + ' ' : '';
  if (w.open && w.left === 0) return ['negT', `${model ? model + 'used up' : 'Used up'} · back ${clock(w.resetsAt, now)}`, `${w.label}: nothing left until its reset ${fmtAbsoluteReset(w.resetsAt, now)}`];
  if (w.outAt) return ['warnT', `≈ ${model ? model + 'out' : 'Out'} ${dayOf(w.outAt, now)}`, `${w.label}: at this pace it runs out ${fmtDuration(w.resetMs - w.outMs)} before its reset ${fmtAbsoluteReset(w.resetsAt, now)} (an estimate)`];
  if (!w.open) return ['', 'Lasts until its reset', `${w.label}: no window is open; the next one starts with the next request`];
  return ['', `Lasts until ${clock(w.resetsAt, now)}`, `${w.label} resets ${fmtAbsoluteReset(w.resetsAt, now)}${w.forecastAtReset != null ? `; ≈ ${100 - w.forecastAtReset}% left then at this pace` : ''}`];
}
function quotaChips(a) {
  if (a.needsLogin || a.mismatch || a.kind !== 'subscription') return '';
  const { credits, unused_reset: reset } = a.p.quota || {}, now = Date.now();
  const value = freshCredits(credits, now) ? creditText(credits, true) : '';
  const creditChip = value ? `<span class="pill quiet" data-testid="quota-chip">${esc(a.tool === 'claude' ? 'Usage credits ' + value.toLowerCase() : value)}</span>` : '';
  const resetChip = reset?.holds_unused_reset && freshReset(reset, now) ? '<span class="pill quiet" title="Unused reset reported" data-testid="quota-chip">Unused reset</span>' : '';
  return creditChip || resetChip ? `<div class="row ov-quota-chips">${creditChip}${resetChip}</div>` : '';
}

/** One row of the runway: account | limits | lane | verdict | the one action that works in its state. */
function runwayRow(a, sel, used, pcs, now, today) {
  const w = governing(a), [tone, text, tip] = verdictOf(a, w, now, today), lock = lockOf(a);
  const hint = resetHint(a, w);
  const plan = a.needsLogin ? '' : a.kind === 'api_key' ? 'API key' : a.kind === 'routed' ? 'Routed' : a.p.identity.plan || '';
  const on = a.computers.map((id) => (pcs.find((c) => c.id === id) || {}).name || id);
  const where = a.openSessions ? `${plural(a.openSessions, 'session')} open${on.length ? ' on ' + on.join(', ') : ''}` : 'No session open';
  return `<tr class="${sel ? 'sel' : ''}" tabindex="0" data-act="home-select" data-name="${esc(a.id)}" data-key="lane-${esc(a.id)}" data-testid="lane-${esc(a.id)}" title="${esc(where)}">
    <td><div class="row">${toolIcon(a.tool, 16)}<b class="trunc ov-name">${esc(a.name)}</b>${plan ? `<span class="pill ov-plan" title="${esc(a.kind === 'routed' ? a.plan : plan)}">${esc(plan)}</span>` : ''}${a.isMain ? `<span class="pill quiet" title="The tool's own profile (${esc(a.folder)})">main</span>` : ''}</div>${quotaChips(a)}</td>
    <td>${limitsCell(a, used, now)}</td><td>${laneCell(a, w, now)}</td>
    <td><span class="ov-verdict trunc ${tone}" title="${esc(tip)}" data-testid="verdict-${esc(a.id)}">${esc(text)}</span>${hint ? `<span class="small muted trunc ov-verdict-note" title="${esc(hint)}" data-testid="reset-hint">${esc(hint)}</span>` : ''}</td>
    <td>${a.needsLogin ? `<button class="btn sm" data-act="login" data-name="${esc(a.id)}" data-testid="lane-login-${esc(a.id)}">Log in</button>` : `<button class="btn sm" data-act="start" data-name="${esc(a.id)}" ${lock ? `disabled title="Used up · back ${esc(clock(lock.resetsAt, now))}"` : `title="Start ${esc(a.name)} in a terminal"`} data-testid="lane-start-${esc(a.id)}">Start</button>`}</td></tr>`;
}

/** The account Use next names for one tool, among `accts` (accountViews), by the rule its card draws with: the most
 * room (or, with "5h first", the 5-hour window that resets soonest), else one with no plan limits to run out; null
 * when the tool has none. The command palette (palette.js) offers it as "Start …". */
export function recommendedFor(accts, tool) {
  const pool = accts.filter((a) => a.tool === tool), pm = metricsOf(pool);
  return (st.preferExpiring && pm.expiringAcct) || pm.bestRoomAcct || pool.find((a) => a.noPlan && !a.needsLogin) || null;
}

// ---------- what needs attention: ONE entry per account, the most severe first, each with its one action ----------
// (a session that waits for you is not here: it is answered in "Waiting for you", askPanel)
// the tools with a newer version, with both versions: read when the count the state gives changes ("2.10.0" is newer than "2.9.3")
const newer = (a, b) => { const x = a.split('.').map(Number), y = b.split('.').map(Number); for (let i = 0; i < Math.max(x.length, y.length); i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0); } return false; };
let appsFor = null, updates = [];
function readApps(n) {
  if (appsFor === n) return;
  appsFor = n;
  call('apps').then((r) => {
    S.appVersions = Object.fromEntries(r.apps.filter((x) => x.version).map((x) => [x.id, x.version]));
    const latest = (r.latest && r.latest.versions) || {};
    updates = r.apps.filter((a) => a.path && a.version && latest[a.id] && newer(latest[a.id], a.version)).map((a) => ({ id: a.id, label: a.label, from: a.version, to: latest[a.id] }));
    show();
  }).catch(() => {});
}
function attention(m, accts, d, now) {
  const items = [], open = (href) => `<a class="btn sm" href="${href}">Open</a>`;
  for (const a of accts) {
    const risks = m.atRisk.filter((r) => r.acct === a), spent = risks.find((r) => r.win.left === 0), out = risks.find((r) => r.win.left > 0);
    if (!spent && !out && !a.needsLogin) continue;
    const all = [...risks.map((r) => (r.win.left === 0 ? `${r.win.label} used up, back ${fmtAbsoluteReset(r.win.resetsAt, now)}` : `${r.win.label} ≈ runs out ${fmtAbsoluteReset(r.win.outAt, now)}, ${fmtDuration(r.gapMs)} before its reset`)), ...(a.needsLogin ? [a.p.identity.needs_login ? 'The login expired, so its limits cannot be read' : 'Not logged in yet'] : [])];
    const hint = resetHint(a, (spent || out)?.win);
    items.push({ key: a.id, rank: a.needsLogin ? 2 : spent ? 0 : 1, at: spent ? spent.win.resetMs : out ? out.outMs : 0, icon: toolIcon(a.tool, 16), name: a.name, title: [...all, hint].filter(Boolean).join('\n'),
      tone: a.needsLogin || spent ? 'negT' : 'warnT', text: a.needsLogin ? (a.p.identity.needs_login ? 'Login expired' : 'Not logged in') : spent ? `${longName(spent.win)} used up · back ${clock(spent.win.resetsAt, now)}` : `≈ Out ${about(out.gapMs)} before reset`,
      btn: a.needsLogin ? `<button class="btn sm" data-act="login" data-name="${esc(a.id)}">Log in</button>` : open(`#account?name=${encodeURIComponent(a.id)}`) });
  }
  for (const [id, b] of Object.entries(d.dash.live.breakers || {})) if (b.state === 'open' && (!b.retry_at || b.retry_at > now)) items.push({ key: 'provider-' + id, rank: 3, at: 0, icon: '<span class="dot bad"></span>', name: id, tone: 'negT', title: 'A provider the router paused',
    text: `Paused after ${b.failures || 'repeated'} ${b.failures === 1 ? 'error' : 'errors'}${b.retry_at ? ' · retry in ' + fmtDuration(b.retry_at - now) : ''}`, btn: open('#routing') });
  // a Claude account whose own cleanup can delete history that nothing keeps: Settings turns the archive or backups on
  for (const c of d.cleanup || []) items.push({ key: 'cleanup-' + c.profile, rank: 3.5, at: 0, icon: toolIcon('claude', 16), name: acctName(c.profile), tone: 'warnT',
    title: `Claude Code deletes sessions older than ${c.keeps_days} days, and ${c.why}`, text: `History deleted after ${c.keeps_days} days`, btn: open('#settings') });
  const upd = (S.state && S.state.app_updates) || 0;
  for (const u of updates) items.push({ key: 'update-' + u.id, rank: 4, at: 0, icon: toolIcon(u.id, 16), name: u.label, tone: 'muted', title: `${u.label} ${u.to} is out; ${u.from} is installed`, text: `Update ${u.from} → ${u.to}`,
    btn: `<button class="btn sm" data-act="app-update" data-id="${esc(u.id)}" data-label="${esc(u.label)}" data-to="${esc(u.to)}">Update</button>` });
  // the count is known before the versions are read
  if (upd && !updates.length) items.push({ key: 'updates', rank: 4, at: 0, icon: '<span class="dot"></span>', name: 'Tool updates', tone: 'muted', title: 'Apps installs the newer version', text: `${plural(upd, 'tool has', 'tools have')} a newer version`, btn: open('#apps') });
  items.sort((x, y) => x.rank - y.rank || x.at - y.at);
  const none = 'Every limit lasts until its reset at this pace, every login is valid, no provider is paused.';
  return `<section class="td-sec td-att" aria-label="Needs attention" data-key="attention" data-testid="attention"><header><h2>Needs attention</h2>${items.length ? `<span class="pill warn" title="${plural(items.length, 'entry', 'entries')} to act on" data-testid="attention-count">${items.length}</span>` : `<span class="cnt trunc" title="${none}" data-testid="attention-none">Nothing. ${none}</span>`}</header>
    ${items.length ? `<ul>${items.map((i) => `<li class="ov-item" data-key="att-${esc(i.key)}" data-testid="att-${esc(i.key)}" title="${esc(i.title)}">${i.icon}<div class="two"><b class="trunc">${esc(i.name)}</b><span class="small trunc ${i.tone}">${esc(i.text)}</span></div>${i.btn}</li>`).join('')}</ul>` : ''}</section>`;
}

// ---------- the latest replies and the request log ----------
function repliesTable(rows, pcs, peers) {
  return `<table class="replies-table" data-testid="latest-replies"><thead><tr><th>Time</th><th>Account</th><th>Model</th>${peers ? '<th>Computer</th>' : ''}<th class="num">Tokens</th><th class="num" title="${TIMING}">First reply</th></tr></thead><tbody>
    ${rows.slice(0, 5).map((r) => `<tr><td>${timeCell(r.ts)} <span class="ago">(${ago(Date.now() - r.ts)})</span></td><td><span class="cell-inline">${toolIcon(r.harness, 14)}<b>${esc(acctName(r.profile))}</b></span></td><td>${esc(r.model)}</td>${peers ? `<td><span class="cell-inline">${r.device ? pcDot(pcs, r.device) + esc(nameOf(S.cache.computers, r.device)) : ''}</span></td>` : ''}<td class="num">${fmt(r.input + r.output + r.cache_read + r.cache_write)}</td><td class="num ${r.ttft_ms > 4000 ? 'warnT' : ''}" data-testid="ttft">${firstReply(r)}</td></tr>`).join('') || `<tr><td colspan="${peers ? 6 : 5}" class="muted">No replies in this range.</td></tr>`}</tbody></table>`;
}
function requestTable(rows) {
  return `<table class="replies-table" data-testid="request-log"><thead><tr><th>Time</th><th>Account</th><th>Model</th><th>Computer</th><th class="num">Input</th><th class="num">Output</th><th class="num">Cache read</th><th class="num">Cache write</th><th class="num" title="${TIMING}">First reply</th><th class="num">Cost ≈</th></tr></thead><tbody>
    ${rows.map((r) => `<tr><td class="mono">${timeCell(r.ts)}</td><td><span class="cell-inline">${toolIcon(r.harness, 14)}<b>${esc(acctName(r.profile))}</b></span></td><td class="mono">${esc(r.model)}</td><td>${r.device ? esc(nameOf(S.cache.computers, r.device)) : esc((S.state && S.state.computer) || '')}</td><td class="num">${fmt(r.input)}</td><td class="num">${fmt(r.output)}</td><td class="num">${fmt(r.cache_read)}</td><td class="num">${fmt(r.cache_write)}</td><td class="num" data-testid="ttft">${firstReply(r)}</td><td class="num"><b>${money(r.cost, 4)}</b></td></tr>`).join('') || '<tr><td colspan="10" class="muted">No replies in this range.</td></tr>'}</tbody></table>`;
}
function openRequestLog() {
  openDialog(`${dlgHead('Request log')}<span class="panel-note">${st.total.toLocaleString()} ${st.total === 1 ? 'request' : 'requests'} ${RANGE_LABEL[st.range].toLowerCase()} · costs are what these tokens would cost at API list prices (models.dev); subscriptions are not billed per token · first reply is approximate</span>
    <div class="table-wrap" id="home-table">${requestTable(st.rows)}</div>${st.rows.length < st.total ? '<div class="more-row"><button class="btn-secondary" data-act="home-more" data-testid="home-more">Show 50 more</button></div>' : ''}`, { size: 'xl', label: 'Request log' });
}

// ---------- the first-run and empty states ----------
function firstRun(state, accts, tools) {
  if (!accts.length) {
    const none = `${tools.some((t) => t.installed) ? 'No account yet' : 'No AI coding tool found'} on ${esc(state.computer || 'this computer')}`;
    return `<div class="page-body td">${hello(none + '.', none + '.')}<section class="panel-card empty-state center"><div class="empty-logo" id="empty-mark"></div><h2>${none}</h2>
      <div class="tool-pick-grid full">${tools.map((t) => `<div class="tool-pick-card"><div class="tool-pick-head"><span class="tool-pick-name">${toolIcon(t.id, 14)} ${esc(t.label)}</span><span class="plan-pill">${t.installed ? 'Installed' : 'Not installed'}</span></div><div class="tool-pick-sup">Supports: ${['Subscription', t.caps.api_key ? 'API key' : '', t.caps.routable ? 'Routed' : ''].filter(Boolean).join(' · ')}</div><button class="btn-secondary" data-act="add-account-for" data-h="${t.id}">Prepare ${esc(t.label)} account</button></div>`).join('')}</div>
      <div class="row-actions"><button class="btn-primary" data-act="add-account" data-testid="add-account">+ Add first account</button></div></section></div>`;
  }
  const found = `${plural(accts.length, 'account')} found on ${state.computer || 'this computer'}; limits have not been read yet.`;
  return `<div class="page-body td">${hello(esc(found), found)}<section class="panel-card first-run-card"><div class="eyebrow-row"><span class="eyebrow ac">Profiles on ${esc(state.computer || 'this computer')} · ${accts.length} ${accts.length === 1 ? 'profile' : 'profiles'} ready</span><span class="eyebrow-note">Limits not read (—) until first sign-in or refresh</span></div>
    <div class="first-run-grid"><div class="first-run-col"><h2>Limits have not been read yet.</h2><div class="detected-profiles">${accts.map((a) => `<div class="live-mini-row" data-key="fr-${esc(a.id)}"><div class="live-mini-left">${toolIcon(a.tool, 14)}<b>${esc(a.name)}</b><span class="plan-pill">${a.isMain ? 'main profile' : esc(a.plan)}</span><span class="mono">${esc(a.folder)}</span><span class="note">· ${a.noPlan ? 'Usage only · no plan limits' : '— limits not read'}</span></div>${a.needsLogin ? `<button class="btn-lane-start" data-act="login" data-name="${esc(a.id)}">Log in</button>` : `<button class="btn-lane-start" data-act="start" data-name="${esc(a.id)}">▶ Start</button>`}</div>`).join('')}</div>
      <div class="row-actions"><button class="btn-primary" data-act="add-account" data-testid="add-account">+ Add another account</button><button class="btn-secondary" data-act="refresh-now">Read limits now</button></div></div>
      <div class="panel-card sub"><h2 class="panel-title">Sync limits and live sessions across your computers?</h2><div class="sync-choices">
        <button class="candidate-pill" data-act="firstrun-later" data-testid="firstrun-later"><div><b>Not now — this computer only</b><div class="cand-sub">Turn on multi-computer sync anytime on the Computers page</div></div><span>Local</span></button>
        <button class="candidate-pill" data-act="firstrun-folder" data-testid="firstrun-folder"><div><b>Shared folder (OneDrive, Dropbox, iCloud, SMB)</b><div class="cand-sub">Syncs limits and sessions across your computers</div></div><span class="acT">Folder</span></button>
        <button class="candidate-pill" data-act="firstrun-hub" data-testid="firstrun-hub"><div><b>A Harness Hub you host</b><div class="cand-sub">A real-time relay over Tailscale or your LAN</div></div><span>wss://</span></button></div></div></div></section></div>`;
}
action('firstrun-later', () => { try { localStorage.setItem('hm.firstrun', '1'); } catch {} render(); });

// ---------- Today's parts (Daybook) ----------
const greeting = () => { const h = new Date().getHours(); return h >= 5 && h < 12 ? 'Good morning' : h >= 12 && h < 18 ? 'Good afternoon' : 'Good evening'; };
const lastPart = (dir) => (dir || '').split(/[\\/]/).filter(Boolean).pop() || '';
/** "Today 18:02" inside a sentence: "today 18:02". */
const lowerDay = (t) => t.replace(/^(Today|Yesterday)/, (w) => w.toLowerCase());
/** The address of a session's page; one from another computer names that computer. */
const sessionHref = (s, remote) => '#session?' + new URLSearchParams({ profile: s.profile, id: s.id, ...(remote ? { device: s.device } : {}) });
/** The head of Today: the greeting as the page's h1, ONE status sentence under it (markup; `say` is the same in plain
 * words, for the hover when the line is cut), and the totals at the right. */
const hello = (status, say, figs = '') => `<header class="page-head td-hello" data-testid="page-head"><div class="grow"><h1 class="title" data-testid="page-title">${greeting()}</h1><div class="status trunc" title="${esc(say)}" data-testid="page-status">${status}</div></div>${figs ? `<div class="actions">${figs}</div>` : ''}</header>`;

/** The totals: what waits for you, what runs now, and the tokens of the range with their cost at list prices and the
 * share read from cache; the small bars are the last seven days and lead to Usage. The change against the period
 * before is said on hover. At the far right, the range (and, with other computers, whose numbers these are). */
function figures(k, heat, nWait, nRun, nPcs, peers) {
  const c = k.cur, p = k.prev, fresh = !p.requests || st.range === 'all';
  const vs = (...a) => (fresh ? '' : ` · ${change(...a)} against the period before`);
  const week = heat.slice(-7), top = Math.max(1, ...week.map((x) => x.tokens));
  const spark = `<a class="td-spark" href="#usage" title="Tokens a day, the last seven days. Opens Usage." aria-label="Tokens a day over the last seven days: ${esc(week.map((x) => fmt(x.tokens)).join(', '))}. Opens Usage." data-testid="spark"><svg viewBox="0 0 60 34" aria-hidden="true">${week.map((x, i) => { const h = Math.max(2, Math.round((x.tokens / top) * 34)); return `<rect class="${i === week.length - 1 ? 'now' : ''}" x="${i * 9}" y="${34 - h}" width="6" height="${h}" rx="1.5"/>`; }).join('')}</svg></a>`;
  const fig = (key, n, label, title) => `<div class="td-fig" title="${esc(title)}" data-testid="fig-${key}"><b>${n}</b><span class="l">${label}</span></div>`;
  return `<div class="td-figs">${fig('waiting', nWait, 'waiting for you', 'Sessions started here that stopped for a permission or a question')}${fig('running', nRun, 'running now', `Sessions open now${nPcs > 1 ? `, on ${nPcs} computers` : ''}`)}
    <div class="td-fig td-tok"><b data-testid="kpi-tokens" title="${esc(`${plural(c.requests, 'request')} ${RANGE_LABEL[st.range].toLowerCase()}${nPcs > 1 ? `, ${nPcs} computers combined` : ''}${vs(c.tokens, p.tokens, 'pct')}`)}">${fmt(c.tokens)} tokens</b><span class="l">${RANGE_WORD[st.range]}, <span data-testid="kpi-cost" title="${esc(`What these tokens would cost at API list prices; subscriptions are not billed per token${vs(c.cost, p.cost, 'money')}`)}">${c.cost == null ? '—' : '≈ ' + money(c.cost, c.cost >= 100 ? 0 : 2)} at list prices</span><span class="td-hit" data-testid="kpi-hit" title="${esc(`The share of input read from the cache${vs(c.hit, p.hit, 'pt')}`)}">, ${Math.round(c.hit * 100)}% cached</span>. <a class="td-lnk" href="#usage" data-testid="usage-link">Usage</a></span></div>${spark}
    <div class="td-picks">${pick('home-range-menu', 'The range of the tokens and the replies', RANGE_LABEL[st.range], 'range-pick', 'quiet')}${peers ? pick('home-scope-menu', 'Computers', scope() === 'here' ? 'This computer' : 'All computers', 'scope', 'quiet') : ''}</div></div>`;
}

/** Waiting for you: each session started here whose hook holds a request, oldest first, answered in place exactly as
 * on its own page (sessions.js): a permission is approved once or denied; a question with one set of options is
 * answered by pressing one, any other by the form; a run that only says it waits is read or shown. When the time
 * "Answer in the app" allows is over the request is gone from the run, and the card says where it waits. */
function askPanel(waiting, titles, pinBtn) {
  if (!waiting.length) return `<section class="card td-ask none" aria-label="Waiting for you" data-key="ask" data-testid="waiting"><span class="pill ok">${icon('check', true)}Nothing is waiting for you</span><span class="muted trunc">A session that stops for a permission or a question shows here, with its answers.</span></section>`;
  const one = (r) => {
    const t = titles[r.profile + '/' + r.session_id] || {}, a = r.ask, proj = t.project_name || lastPart(r.cwd);
    const read = `<button type="button" class="btn quiet td-read" data-act="open-run" data-run="${esc(r.run)}" title="Open the session at its request" data-testid="att-open">Read the session first</button>`;
    const term = `<button type="button" class="btn quiet" data-act="show-run" data-run="${esc(r.run)}" title="Bring its terminal to the front" data-testid="ask-terminal">Terminal</button>`;
    let body;
    if (!a) body = `<p class="td-q" data-testid="ask-reason">${esc(r.reason || 'It waits for an answer in its terminal.')}</p><div class="td-opts">${read}${term}</div>`;
    else if (a.kind === 'question') {
      const qs = a.input.questions || [];
      body = qs.length === 1 && !qs[0].multiSelect && (qs[0].options || []).length
        ? `<p class="td-q" data-testid="ask-question">${esc(qs[0].question)}</p><div class="td-opts">${qs[0].options.map((o) => `<button type="button" class="btn" data-act="home-answer" data-id="${esc(a.id)}" data-v="${esc(o.label)}" ${o.description ? `title="${esc(o.description)}"` : ''} data-testid="ask-opt">${esc(o.label)}</button>`).join('')}${read}</div>`
        : `<div class="ask td-form">${qs.map((q, i) => `<fieldset class="ask-q" data-q="${i}"><legend>${esc(q.question)}</legend>${(q.options || []).map((o) => `<label class="chk"><input type="${q.multiSelect ? 'checkbox' : 'radio'}" name="ask-${esc(a.id)}-${i}" value="${esc(o.label)}"> <span><b>${esc(o.label)}</b>${o.description ? ` <span class="muted">${esc(o.description)}</span>` : ''}</span></label>`).join('')}</fieldset>`).join('')}
            <div class="td-opts"><button type="button" class="btn" data-act="ask-send" data-id="${esc(a.id)}" data-testid="ask-send">Send answer</button>${read}</div></div>`;
    } else {
      body = `<p class="td-q" data-testid="ask-question">Wants to use ${esc(a.tool)}</p><pre class="ask-what mono" tabindex="0" data-testid="ask-what">${esc(a.what || a.tool)}</pre>${a.input.description ? `<p class="small muted" data-testid="ask-desc">${esc(a.input.description)}</p>` : ''}${/^(Write|Edit|MultiEdit|NotebookEdit)$/.test(a.tool) ? '<p class="small muted" data-testid="ask-change">Only the file is named here; the change itself is shown in the terminal.</p>' : ''}
        <div class="td-opts"><button type="button" class="btn" data-act="ask-answer" data-id="${esc(a.id)}" data-behavior="allow" data-testid="ask-allow">Approve once</button><button type="button" class="btn" data-act="ask-answer" data-id="${esc(a.id)}" data-behavior="deny" data-testid="ask-deny">Deny</button>${read}</div>`;
    }
    return `<div class="td-ask1" data-key="ask-${esc(r.run)}" data-testid="att-run-${esc(r.run)}"><div class="td-ask-top"><span class="pill solid">${icon('clock', true)}Waiting for you${r.ts ? ', ' + about(Math.max(0, Date.now() - r.ts)) : ''}</span><button type="button" class="td-lnk trunc" data-act="open-run" data-run="${esc(r.run)}" title="Open the session at its request" data-testid="ask-title">${esc(t.title || (r.session_id ? 'Untitled session' : 'New session'))}</button>
        <span class="where trunc">${toolIcon(r.harness, 14)} ${proj ? `in ${esc(proj)}, ` : ''}${esc(acctName(r.profile))}</span>${pinBtn(r.cwd ? t.project_key : '', proj, true)}</div>${body}</div>`;
  };
  return `<section class="card td-ask" aria-label="Waiting for you" data-key="ask" data-testid="waiting">${waiting.map(one).join('')}</section>`;
}

/** What an account's row says in a word or two, with its tone and icon: the state never rests on the meter's colour. */
function stateOf(a, m) {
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
/** An account's limits in the roster: the week and the 5-hour window as two compact block meters; one line of words
 * with its rail or its hatched cells for an account that has none to show. `today` is the list price of today's tokens. */
function unitMeters(a, used, today) {
  const wide = (bar, words) => `<span class="u-wide">${bar}<b>${words}</b></span>`;
  if (a.cap) return wide('<span class="rail-line paid" aria-hidden="true"></span>', `≈ ${money(a.cap.spentUsd)} of ${money(a.cap.limitUsd)} today`);
  if (a.needsLogin || (a.kind === 'subscription' && !a.measured && !a.noPlan)) return wide(blockCells(null, 'unread'), 'Not read');
  if (a.kind !== 'subscription') return wide('<span class="rail-line paid" aria-hidden="true"></span>', today != null ? `≈ ${money(today)} today` : 'Pay per use');
  if (!a.measured) return wide('<span class="rail-line" aria-hidden="true"></span>', 'No plan limit');
  return [wkof(a), w5of(a)].filter((w, i, l) => w && l.indexOf(w) === i).map((w) => blockMeter({ label: w.kind === '5h' ? '5 h' : w.kind === 'week' ? 'Week' : modelName(w), left: w.left, row: true, text: used ? `${w.used}%<small> used</small>` : '' })).join('');
}

// the tools the recommendation can be for, as the page last drew them (the "Recommend for" menu lists them)
let useToolsNow = [];
/** The New session panel: the folder, the roster of every account (one is picked: the recommended one until another
 * is), why in words, and Start. The recommendation is Use next's rule: the most room, or with "5h first" the 5-hour
 * window that resets soonest, among one tool's accounts when one is chosen. */
function launchPanel({ state, accts, tools, m, used, now, today }) {
  const useTools = useToolsNow = tools.filter((h) => accts.some((a) => a.tool === h.id)), useTool = useTools.some((h) => h.id === st.useTool) ? st.useTool : '';
  const pool = useTool ? accts.filter((a) => a.tool === useTool) : accts, pm = metricsOf(pool);
  const toolName = useTool ? (useTools.find((h) => h.id === useTool) || {}).label : '';
  const share = (w) => `${used ? w.used : w.left}% of ${w.kind === 'week' ? 'the week' : w.kind === '5h' ? 'the 5-hour window' : esc(w.label)} ${used ? 'used' : 'left'}`;
  let next = st.preferExpiring && pm.expiringAcct ? pm.expiringAcct : pm.bestRoomAcct, why = '';
  if (next) {
    const w5 = w5of(next), w = wkof(next), soon = st.preferExpiring && w5 && w5.open && w5.left >= 50;
    const of = `${pool.length === 1 ? 'Your only' : 'It has the most room of your'} ${toolName ? esc(toolName) + ' ' : ''}${pool.length === 1 ? 'account' : 'accounts'}`;
    why = soon ? `Its 5-hour window resets soonest and still has room: ${share(w5)}, and it resets in ${fmtDuration(w5.resetMs)}.` : `${of}: ${share(w)}, and ${w.outAt ? 'at this pace it runs out ≈ ' + dayOf(w.outAt, now) : 'it lasts until its reset'}.`;
  } else if (useTool && (next = pool.find((a) => a.noPlan && !a.needsLogin))) why = next.kind === 'subscription' ? 'It has no plan limits to run out.' : 'Pay per use, with no plan limits.';
  const runner = next && next.measured ? metricsOf(pool.filter((a) => a !== next)).bestRoomAcct : null, rw = runner && wkof(runner);
  const picked = accts.find((a) => a.id === st.selected) || next || accts[0] || null;
  const planOf = (a) => (a.needsLogin ? '' : a.kind === 'api_key' ? 'API key' : a.kind === 'routed' ? 'Routed' : a.p.identity.plan || '');
  /** What an account's limits come to, in the runway's words: the verdict, what a hover added, and a reset still unused. */
  const said = (a) => { const w = governing(a), [, text, tip] = verdictOf(a, w, now, today[a.id]); return [text, tip].filter((x) => x && x !== '—'); };
  /** A reset the account still holds, or where to check for one: said once the account is picked, and on hover. */
  const hintOf = (a) => resetHint(a, governing(a)) || '';
  const hintSaid = (a) => { const h = hintOf(a); return h ? ` <span data-testid="reset-hint">${esc(h).replace(/\.?$/, '.')}</span>` : ''; };
  const unit = (a) => {
    const sel = a === picked, rec = a === next, [tone, ico, word] = stateOf(a, m), plan = planOf(a), lock = lockOf(a);
    const title = [`${a.name}: ${TOOL[a.tool] || a.tool}${plan ? ', ' + plan : ''}${a.isMain ? ', the main profile' : ''}`, ...said(a), hintOf(a), a.measured ? a.windows.map((w) => `${w.label} ${w.left}% left`).join(', ') : ''].filter(Boolean).join('. ');
    return `<button type="button" class="td-unit ${a.needsLogin || lock ? 'is-off' : ''}" data-act="home-select" data-name="${esc(a.id)}" aria-pressed="${sel}" title="${esc(title)}" data-key="lane-${esc(a.id)}" data-testid="lane-${esc(a.id)}">${toolIcon(a.tool, 18)}
      <span class="u-name"><span class="nm">${esc(a.name)}</span>${sel ? `${rec ? '' : icon('check', true)}<span class="b-sr">selected</span>` : ''}${rec ? `<span class="tag-rec" title="Recommended" data-testid="use-rec">${icon('spark', true)}<span class="lbl">Recommended</span></span>` : ''}${a.isMain ? '<span class="tag-main">main</span>' : ''}</span>
      <span class="u-state ${tone}" data-testid="verdict-${esc(a.id)}">${icon(ico, true)}${esc(word)}</span><span class="u-meters">${unitMeters(a, used, today[a.id])}</span></button>`;
  };
  // why: the recommendation in words; about another account once it is picked, with the way back to the recommended one
  const also = (a) => { const more = a.measured ? a.windows.filter((w) => w !== wkof(a) && w !== w5of(a)) : []; return more.length ? ` <span data-testid="more-${esc(a.id)}">Also: ${more.map((w) => `${esc(modelName(w))} ${used ? w.used + '% used' : w.left + '% left'}`).join(', ')}.</span>` : ''; };
  const recName = next ? `<span data-testid="use-name">${esc(next.name)}</span>` : '';
  let text;
  if (!picked) text = '<b>No account yet.</b> Add one to start a session.';
  else if (picked === next) text = `<b>Recommended: ${recName}.</b> <span data-testid="use-why" title="${next.readAt ? 'Limits read ' + ago(now - next.readAt) : ''}">${why}</span>${hintSaid(next)}${also(next)}`;
  else text = `<b>About ${esc(picked.name)}.</b> <span data-testid="about">${said(picked).map((x) => esc(x).replace(/\.?$/, '.')).join(' ')}</span>${hintSaid(picked)}${also(picked)} ${next ? `<button type="button" class="td-lnk" data-act="home-select" data-name="" title="Pick the recommended account again" data-testid="use-back">Recommended: ${recName}</button>`
    : `<span data-testid="use-none">No ${esc(toolName ? toolName + ' ' : '')}account with measured room: ${pool.some((a) => a.needsLogin) ? 'log in, then ' : ''}refresh to read limits (—).</span> <button type="button" class="td-lnk" data-act="refresh-now">Read limits</button>`}`;
  const whyBox = `<div class="td-why well" aria-live="polite" data-testid="why"><p>${text}</p>${picked ? quotaChips(picked) : ''}
      <p class="td-runner" data-testid="use-runner"><span class="muted">Runner-up</span> ${runner ? `${toolIcon(runner.tool, 14)} <b>${esc(runner.name)}</b> <span class="muted">${used ? rw.used + '% used' : rw.left + '% left'} · ${rw.outAt ? '≈ out ' + dayOf(rw.outAt, now).split(' ')[0] : 'lasts'}</span>` : '<span class="muted">none</span>'}</p></div>`;
  // Start: the one primary of the page, for the account picked in the state it is in
  const dirName = lastPart(st.dir), lock = picked && lockOf(picked);
  const go = !picked ? '<button type="button" class="btn primary lg td-go" data-act="add-account" data-testid="add-account">Add an account</button>'
    : picked.needsLogin ? `<button type="button" class="btn tonal lg td-go" data-act="login" data-name="${esc(picked.id)}" data-testid="lane-login-${esc(picked.id)}">${icon('key')}<span class="trunc">Log in to ${esc(picked.name)}</span></button>`
    : lock ? `<button type="button" class="btn lg td-go" disabled data-name="${esc(picked.id)}" title="${esc(lock.label)}: nothing left until its reset" data-testid="start-best">Used up, back ${esc(clock(lock.resetsAt, now))}</button>`
    : `<button type="button" class="btn primary lg td-go" data-act="home-start" data-name="${esc(picked.id)}" title="Start ${esc(picked.name)} in a terminal${st.dir ? ', in ' + esc(st.dir) : ''}" data-testid="start-best">${icon('terminal')}<span class="trunc">Start ${esc(TOOL[picked.tool] || picked.tool)}${dirName ? ' in ' + esc(dirName) : ''}</span></button>`;
  const more = picked && !picked.needsLogin ? `<button type="button" class="btn lg icon" data-act="start-in-folder" data-name="${esc(picked.id)}" aria-label="Start in folder…" title="Start in folder…: a recent folder of this account or any, skip permission prompts, extra arguments" data-testid="start-folder">${icon('more')}</button>` : '';
  return `<section class="card td-launch" aria-label="New session" data-key="hero" data-testid="use-next">
    <div class="td-lhead"><h2>New session</h2>${accts.length ? `${pick('home-use-menu', 'Recommend an account of', toolName || 'Any tool', 'use-pick', 'quiet')}<button type="button" class="btn sm quiet ov-prefer ${st.preferExpiring ? 'on' : ''}" data-act="home-prefer" aria-pressed="${st.preferExpiring}" title="Prefer the account whose 5-hour window resets soonest and still has at least half its room" data-testid="use-prefer">${st.preferExpiring ? icon('check', true) : ''}5h first</button>` : ''}</div>
    <div class="td-dest well">${icon('folder')}<span class="mono trunc ${st.dir ? '' : 'none'}" title="${esc(st.dir || 'No folder chosen: the session starts where the tool starts')}" data-testid="new-dir">${esc(st.dir || 'No folder chosen')}</span><button type="button" class="btn sm quiet" data-act="home-dir-menu" aria-haspopup="menu" title="The folder the session starts in" data-testid="new-dir-change">Change</button></div>
    <div class="td-units" role="group" aria-label="Account to start with; limits show % ${used ? 'used' : 'left'}" data-testid="roster">${accts.map(unit).join('')}</div>
    ${whyBox}<div class="td-gorow">${go}${more}</div>
    <div class="td-foot"><span class="trunc" title="Opens a terminal on ${esc(state.computer || 'this computer')}.">Opens a terminal on ${esc(state.computer || 'this computer')}.</span>${pick('home-used-menu', 'Limits shown as', used ? '% used' : '% left', 'used-pick', 'quiet')}<a class="td-lnk" href="#accounts" data-testid="all-accounts">All accounts</a></div></section>`;
}

// ---------- the page ----------
// what the page last read: a choice that only changes what is shown draws from it again, without asking the backend
let last = null;
view('home', async (sheet) => {
  sheet.className = 'sheet';
  const wk = 'home:' + JSON.stringify([st.range, st.harness, scope()]);
  warmPage(sheet, wk);
  const hours = RANGES.find((r) => r[0] === st.range)[1], days = Math.round(hours / 24);
  const statep = loadState(), pcsp = computersStatus().catch(() => null);
  // scope: every computer added up, or this one only; the sync core answers the same shape either way. Beside it:
  // today's list price per account (only with pay-per-use accounts), the running sessions' titles (only with one
  // running), the projects (the shelf, and which project a row's Pin stands for) and the latest sessions (the ones to
  // pick up again)
  const [state, d, pcs, cost, open, projects, recent] = await Promise.all([statep, call('home', { days, hours, harness: st.harness, limit: 50, scope: scope() }), pcsp,
    statep.then((s) => (s.profiles.some((p) => p.kind !== 'subscription') ? call('usage', { days: 1 }).catch(() => null) : null)),
    Promise.all([statep, pcsp]).then(([s, c]) => (s.profiles.some((p) => p.running.length) || (syncOn(c) && (c.peers || []).some((p) => (p.running || []).length)) ? call('sessions', { filter: { open: true, per: 60 }, group: 'project', scope: 'all' }).catch(() => null) : null)),
    call('projects', { days: 30 }).catch(() => []), call('sessions', { filter: { per: 12, page: 0 }, group: 'date', scope: scope() }).catch(() => null)]);
  st.rows = d.requests.rows; st.total = d.requests.total; st.preferExpiring = !!d.five_hour_first;
  last = { state, d, pcs, wk, today: Object.fromEntries(((cost && cost.accounts) || []).map((b) => [b.key, b.cost])), titles: Object.fromEntries(((open && open.groups) || []).flatMap((g) => g.sessions).map((s) => [s.profile + '/' + s.id, s])),
    pins: (projects || []).filter((p) => p.pinned).slice(0, 5),
    recent: ((recent && recent.groups) || []).flatMap((g) => g.sessions).filter((s) => !s.open && !s.open_elsewhere && !s.archived).sort((a, b) => (b.last_active_at || 0) - (a.last_active_at || 0)).slice(0, 5) };
  readApps(state.app_updates || 0);
  draw(sheet);
});
/** Draw the page again from what was last read: after a choice that only changes what is shown. */
function show() {
  if (S.drawnView !== 'home') return;
  if (last && S.drawn === location.hash) draw(document.getElementById('sheet')); else render();
}
// a project pinned or unpinned (a row's Pin project, the shelf's Unpin, another page): the shelf and the rows follow
document.addEventListener('hm:pins', (e) => { if (last && S.drawnView === 'home' && S.drawn === location.hash) { last.pins = e.detail; draw(document.getElementById('sheet')); } });

function draw(sheet) {
  const { state, d, pcs, wk, today, titles, pins, recent } = last;
  const o = d.overview, k = d.dash, now = k.now, used = showUsed();
  const tools = shownTools(state), accts = accountViews(state, k, now, pcs), pcl = pcList(state, pcs), me = pcl[0].id;
  const sessions = runningSessions(state, d, pcs, me, titles);
  const isFresh = !accts.some((a) => a.measured) && !d.requests.total && !sessions.length;
  if (isFresh && (!accts.length || !localStorage.getItem('hm.firstrun'))) { patch(sheet, firstRun(state, accts, tools)); const m = sheet.querySelector('#empty-mark'); if (m) m.innerHTML = brandMark(44); keepPage(sheet, wk); return; }
  const m = metricsOf(accts), peers = syncOn(pcs) && (pcs.peers || []).length > 0;
  const fmtAt = (at) => fmtAbsoluteReset(at, now);
  const waiting = (S.needs || []).filter((x) => x.state === 'waiting').sort((a, b) => (a.ts || 0) - (b.ts || 0));
  // the status, ONE sentence: what waits for you; else the accounts used up or on pace to run out before their reset
  // (two at most); else what runs now
  const seen = new Set(), risks = m.atRisk.filter((r) => !seen.has(r.acct.id) && seen.add(r.acct.id)).slice(0, 2);
  const waitSay = waiting.length === 1 ? 'One session is waiting for your answer' : `${waiting.length} sessions are waiting for your answer`, waitIn = waiting.length === 1 && lastPart(waiting[0].cwd) ? `, in ${lastPart(waiting[0].cwd)}` : '';
  const say = waiting.length ? `${waitSay}${waitIn}.`
    : risks.length ? risks.map((r) => `${r.acct.name} ${r.win.left === 0 ? 'is used up until ' + fmtAt(r.win.resetsAt).replace(/^Today /, '') : 'will run out ' + fmtAt(r.win.outAt).replace(/^Today /, 'today at ') + ', before its reset'}`).join('; ') + '.'
    : `Nothing is waiting for you. ${sessions.length ? plural(sessions.length, 'session is', 'sessions are') + ' running now' : 'No session is running'}; ${accts.some((a) => a.measured) ? 'no account is on pace to run out before its reset' : 'limits have not been read yet'}.`;
  const status = waiting.length ? `<button type="button" class="td-lnk" data-act="open-run" data-run="${esc(waiting[0].run)}" data-testid="status-open">${waitSay}</button>${esc(waitIn)}.` : esc(say);

  // a row's Pin project / Unpin, for the project its session ran in (none for a session without a folder); the
  // existing pin action does the work, and the shelf follows through the hm:pins event
  const isPinned = (key) => !!key && pins.some((p) => p.key === key);
  const pinBtn = (key, name, small = false) => { if (!key) return '<span class="td-nopin"></span>'; const on = isPinned(key), sayPin = `${on ? 'Unpin project' : 'Pin project'} ${name || ''}`.trim();
    return `<button type="button" class="btn sm td-pin ${small ? 'icon' : ''} ${on ? 'on' : ''}" data-act="project-pin" data-key="${esc(key)}" data-on="${on ? '' : '1'}" aria-pressed="${on}" aria-label="${esc(sayPin)}" title="${esc(sayPin)}${on ? '. It leaves the shelf; its sessions stay.' : '. It joins the shelf, ready for a new session.'}" data-testid="row-pin">${icon(on ? 'pinned' : 'pin', true)}<span class="lbl">${on ? 'Unpin' : 'Pin project'}</span></button>`; };
  const pinMark = (key) => (isPinned(key) ? `${icon('pinned', true)}<span class="b-sr">Pinned project </span>` : '');

  // ---- the shelf of pinned projects: the chip opens the project's sessions, New starts a session in it, ✕ unpins
  const shelf = `<div class="td-shelf" role="group" aria-label="Pinned projects" data-key="shelf" data-testid="shelf"><span class="lbl-s">${icon('pinned', true)}<span class="lbl">Pinned projects</span></span>${pins.map((p) => `<div class="td-pinned" data-key="pin-${esc(p.key)}" data-testid="shelf-${esc(p.key)}"><a class="pin-main" href="#sessions?project=${encodeURIComponent(p.key)}" title="${esc(p.root || p.remote || p.name)}. Shows its sessions." data-testid="shelf-open-${esc(p.key)}">${icon('pinned', true)}<span class="trunc">${esc(p.name)}</span>${p.live ? `<span class="sub">${p.live} live</span>` : ''}</a>${p.root ? `<button type="button" class="pin-new" data-act="project-new" data-dir="${esc(p.root)}" data-name="${esc(p.name)}" data-profile="" aria-label="New session in ${esc(p.name)}" title="New session in ${esc(p.name)}" data-testid="shelf-new-${esc(p.key)}">${icon('plus', true)}<span class="lbl">New</span></button>` : ''}<button type="button" class="pin-x" data-act="pin-off" data-key="${esc(p.key)}" aria-label="Unpin ${esc(p.name)}" title="Unpin ${esc(p.name)}. It leaves the shelf; its sessions stay." data-testid="shelf-unpin-${esc(p.key)}">${icon('x', true)}</button></div>`).join('')
    || `<span class="td-shelf-empty" data-testid="shelf-empty">${icon('pin', true)}Nothing pinned yet. Use Pin project on a session to keep its project here.</span>`}</div>`;

  // ---- Running now: a row per session; the header counts them per computer, and a count shows that computer's alone
  const live = sessions.filter((s) => s.computer === me).length, others = pcl.slice(1).map((c) => ({ ...c, n: sessions.filter((s) => s.computer === c.id).length })).filter((c) => c.n);
  const livePc = st.livePc !== 'all' && sessions.some((s) => s.computer === st.livePc) ? st.livePc : 'all';
  const shownSessions = sessions.filter((s) => livePc === 'all' || s.computer === livePc).sort((a, b) => (b.streaming - a.streaming) || ((a.since || 0) - (b.since || 0)));
  const count = (id, text) => (others.length && sessions.some((s) => s.computer === id) ? `<button type="button" class="ov-count ${livePc === id ? 'on' : ''}" aria-pressed="${livePc === id}" data-act="home-live-pc" data-v="${esc(id)}" title="Show only these; again for all">${text}</button>` : `<span>${text}</span>`);
  const runRow = (s) => {
    const mine = s.computer === me, opens = `data-act="open-session" data-profile="${esc(s.accountId)}" data-id="${esc(s.id)}" ${mine ? '' : `data-device="${esc(s.computer)}"`}`;
    return `<li class="td-row" data-key="live-${esc(s.computer)}-${esc(s.id || s.pid)}" data-testid="run-row">${s.tool ? toolIcon(s.tool, 18) : '<span></span>'}<div class="td-main">${s.id ? `<button type="button" class="td-t trunc" ${opens} title="${esc(s.title)}">${esc(s.title)}</button>` : `<span class="td-t trunc">${esc(s.title)}</span>`}<span class="s trunc">${pinMark(s.pkey)}${esc(s.project)}, ${esc(acctName(s.accountId))}${pcl.length > 1 ? `, on ${pcDot(pcl, s.computer)} ${esc(nameOf(pcs, s.computer) || pcl[0].name)}` : ''}</span></div>
      <span class="td-st"><span class="pill ok" title="${s.streaming ? 'Its account sent tokens in the last minutes' : 'Open'}">${icon('play', true)}Running${s.since ? ' ' + fmtDuration(now - s.since) : ''}</span>${mine && s.id ? needsMark(s.accountId, s.id) : ''}</span>${pinBtn(s.pkey, s.project)}
      ${s.id ? `<button type="button" class="btn sm" ${opens}>${icon('terminal', true)}Follow</button>` : `<button type="button" class="btn sm" data-act="show-window" data-pid="${s.pid}" title="Bring its console window to the front">Show</button>`}</li>`;
  };
  const running = `<section class="td-sec" data-key="running" data-testid="running-now" aria-label="Running now"><header><h2>Running now</h2><span class="cnt ov-counts" title="The local router is ${state.router.running ? 'running on :' + esc(state.router.port) : 'stopped'}" data-testid="running-count">${count(me, `${live} here`)}${others.map((c) => ` · ${count(c.id, `${c.n} on ${esc(c.name)}`)}`).join('')}</span><a class="td-lnk" href="#sessions" data-testid="all-sessions">All sessions</a></header>
    ${shownSessions.length ? `<ul>${shownSessions.map(runRow).join('')}</ul>` : '<p class="ov-empty">No session is running. Start one in the panel at the right.</p>'}</section>`;

  // ---- Pick up where you left off: the latest sessions that ended; one from another computer says which and resumes here
  const endRow = (s) => {
    const remote = !!(pcs && pcs.this && s.device && s.device !== pcs.this.id), dev = s.device_name || nameOf(pcs, s.device);
    const act = remote ? (canResume(s.resumable) ? `<button type="button" class="btn sm tonal" data-act="resume-here" data-s="${resumeData(s)}" data-testid="resume-here-${esc(s.id)}">${icon('play', true)}Resume here</button>` : `<span class="td-reason trunc" title="${esc(s.resumable || '')}" data-testid="reason-${esc(s.id)}">${esc(reasonShort(s.resumable) || 'on ' + dev)}</span>`)
      : `<button type="button" class="btn sm tonal" data-act="resume" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}" data-cwd="${esc(s.cwd)}" title="Resume in a terminal here" data-testid="resume-${esc(s.id)}">${icon('play', true)}Resume</button>`;
    return `<li class="td-row" data-key="end-${esc(s.device || '')}-${esc(s.profile)}-${esc(s.id)}" data-testid="end-row">${toolIcon(s.harness, 18)}<div class="td-main"><a class="td-t trunc" href="${esc(sessionHref(s, remote))}" title="${esc(s.title || 'Untitled session')}">${esc(s.title || 'Untitled session')}</a><span class="s trunc">${s.cwd ? pinMark(s.project_key) : ''}${esc(s.cwd ? s.project_name || lastPart(s.cwd) : 'No folder')}, ${esc(acctName(s.profile))}${remote ? `, on ${esc(dev)}` : ''}${s.failed ? `, ${plural(s.failed, 'failed command')}` : ''}${s.messages ? `, ${plural(s.messages, 'message')}` : ''}</span></div>
      <span class="td-st"><span class="pill" title="${esc(when(s.last_active_at))}">${icon('check', true)}Ended ${esc(lowerDay(when(s.last_active_at)))}</span></span>${pinBtn(s.cwd ? s.project_key : '', s.project_name || lastPart(s.cwd))}${act}</li>`;
  };
  const pickUp = `<section class="td-sec" data-key="recent" data-testid="pick-up" aria-label="Pick up where you left off"><header><h2>Pick up where you left off</h2><span class="cnt trunc">Resume opens the session in a terminal here</span></header>
    ${recent.length ? `<ul>${recent.map(endRow).join('')}</ul>` : '<p class="ov-empty">No earlier session yet. A session shows here once it has ended.</p>'}</section>`;

  // ---- below the first screen, as before: the year clock and the latest replies (of every tool, or of one)
  const split = new Map(d.activity.days.map(({ day, by_device }) => [day, by_device]));
  const heatmap = o.heatmap.map((day) => ({ ...day, by_device: split.get(day.day) || {} }));
  const yc = yearClock(heatmap, pcs, pcl.some((c) => c.id === st.device) ? st.device : '');
  const byDev = pcl.map((c) => ({ ...c, tokens: heatmap.reduce((s, dd) => s + (dd.by_device[c.id] || 0), 0) }));
  const toolSeg = segOf('Replies of', [['', 'All', '', 'tool-all'], ...tools.map((h) => [h.id, toolIcon(h.id, 14), h.label, 'tool-' + h.id])], st.harness, 'home-tool', 'tight');
  patch(sheet, `<div class="page-body ov td">${hello(status, say, figures(k, o.heatmap, waiting.length, sessions.length, pcl.length, peers))}
    <div class="td-grid"><div class="td-left">${askPanel(waiting, titles, pinBtn)}${shelf}<div class="card td-recent" data-testid="today-sessions">${attention(m, accts, d, now)}${running}${pickUp}</div></div>
      ${launchPanel({ state, accts, tools, m, used, now, today })}</div>
    <div class="ov-lower"><section class="panel-card" data-testid="activity"><div class="panel-head"><h2 class="panel-title">Activity, 53 weeks</h2>${peers ? `<span data-testid="activity-pc">${segOf('Year clock computer', [['', 'All', '', 'activity-pc-all'], ...pcl.map((c) => [c.id, `<i class="pc-dot c${c.ci}"></i><span class="pc-name">${esc(c.name)}</span>`, c.name, 'activity-pc-' + c.id])], pcl.some((c) => c.id === st.device) ? st.device : '', 'home-device')}</span>` : ''}</div>
        <div class="year-clock-wrap">${yc.svg}<div class="year-clock-facts"><div><b class="ink">Monday inside</b> · daily tokens</div><div class="muted">Busiest: <b class="ink">${yc.bv ? new Date(yc.best.day + 'T12:00').toLocaleDateString([], { day: 'numeric', month: 'short' }) + ' (' + fmt(yc.bv) + ')' : '—'}</b></div><div class="muted">53-wk total: <b class="ac">${fmt(yc.total)}</b></div>${peers ? `<div class="year-clock-pcs">${byDev.map((c) => `<span><i class="pc-dot c${c.ci} mr"></i>${esc(c.name)}: ${fmt(c.tokens)} (53w)</span>`).join('')}</div>` : ''}</div></div></section>
      <section class="panel-card" aria-label="Latest replies" data-key="replies"><div class="panel-head"><div class="head-group"><h2 class="panel-title">Latest replies</h2><span class="panel-note">${st.total.toLocaleString()} ${RANGE_LABEL[st.range].toLowerCase()} · first reply is approximate (≈)</span></div><span class="row" data-testid="home-filters">${toolSeg}<button class="btn sm" data-act="home-log" title="Every request of the range, with its tokens and cost" data-testid="request-log-open">Request log</button></span></div>${repliesTable(st.rows, pcl, peers)}</section></div>
  </div>`);
  keepPage(sheet, wk);
}

/** The 1.10 accounts runway, with the selected route under it: the table Daybook's roster replaces. Nothing calls it
 * (design/variations/shared/DEAD.md); it is kept as it was drawn. `c` is what draw() had in hand. */
function runwayCard({ state, accts, tools, pcl, pcs, me, peers, used, now, today, m }) {
  const risk = m.primaryRisk;
  const selected = accts.find((a) => a.id === st.selected) || (risk ? risk.acct : accts[0]);
  const filtered = accts.filter((a) => (!st.harness || a.tool === st.harness) && (scope() !== 'here' || !a.openSessions || a.computers.includes(me)));
  // a tool is named while the head line has room at the usual window width (about 590 px for the tools and the
  // computers' choice: 55 px a tool, 6.6 px a letter); in a fuller line, and a tool without accounts, by icon and count
  const nOf = (h) => accts.filter((a) => a.tool === h.id).length;
  const named = tools.reduce((n, h) => n + 55 + (nOf(h) ? 6.6 * h.label.length : 0), 0) + (peers ? 127 : 0) <= 590;
  const toolSeg = segOf('Filter by tool', [['', `All <span class="dim">${accts.length}</span>`, '', 'tool-all'], ...tools.map((h) => [h.id, `${toolIcon(h.id, 14)}${named && nOf(h) ? esc(h.label) + ' ' : ''}<span class="dim">${nOf(h)}</span>`, h.label, 'tool-' + h.id])], st.harness, 'home-tool');
  const ttft = (id) => { const t = st.rows.filter((r) => r.profile === id && r.ttft_ms != null).map((r) => r.ttft_ms).sort((a, b) => a - b); return t.length ? `≈ ${(t[Math.floor(t.length / 2)] / 1000).toFixed(1)}s` : '—'; };
  return `<section class="card ov-runway" aria-label="Accounts runway" data-testid="horizon"><div class="ov-tbl-head" data-testid="home-filters"><h2 class="section">Accounts runway</h2>${toolSeg}
      <span class="ov-picks">${pick('home-window-menu', 'The window the lanes draw', WINDOWS.find((x) => x[0] === st.windowMode)[1], 'window-pick')}${pick('home-used-menu', 'Limits shown as', used ? '% used' : '% left', 'used-pick')}${peers ? pick('home-scope-menu', 'Computers', scope() === 'here' ? 'This computer' : 'All computers', 'scope') : ''}
      <button type="button" class="btn sm icon" data-act="home-legend" aria-haspopup="menu" aria-label="Legend" title="Legend: a bar shows what is ${used ? 'used' : 'left'}. The lane runs from now to ${st.windowMode === '5h' ? '+5 h' : '+7 d'}; the tick is the reset; a striped stretch is an estimated time with nothing left before the reset." data-testid="legend">i</button></span></div>
    <table class="ov-table"><colgroup><col class="c-acct"><col class="c-lims"><col><col class="c-verdict"><col class="c-act"></colgroup>
      <thead><tr><th>Account</th><th>Limits ${used ? 'used' : 'left'}</th><th><div class="ov-axis"><span>Now</span><span>${st.windowMode === '5h' ? '+5 h' : '+7 d'}</span></div></th><th>Verdict</th><th aria-label="Action"></th></tr></thead>
      <tbody>${filtered.map((a) => runwayRow(a, a.id === st.selected, used, pcl, now, today[a.id])).join('') || '<tr class="none"><td colspan="5" class="muted">No account of that tool.</td></tr>'}</tbody></table>
    ${selected ? `<div class="route-inspector-bar" data-testid="route"><div class="route-chain"><span class="route-label">Selected route:</span><span class="route-node"><span class="pc-dots">${(selected.computers.length ? selected.computers : [me]).map((id) => `${pcDot(pcl, id)}<span>${esc(nameOf(pcs, id) || pcl[0].name)}</span>`).join(' + ')}</span></span><span class="route-arrow">→</span><span class="route-node">${toolIcon(selected.tool, 14)}<b>${esc(selected.name)}</b><span class="route-muted">(${selected.measured ? `${wkof(selected).used}% ${esc(wkof(selected).label.toLowerCase())} used` : '— not read'})</span></span><span class="route-arrow">→</span><span class="route-node"><b>${esc(TOOL[selected.tool] || selected.tool)}</b>${(S.appVersions || {})[selected.tool] ? `<span class="route-muted">v${esc(S.appVersions[selected.tool])}</span>` : ''}<span class="route-live">· first reply ${ttft(selected.id)} · ${selected.openSessions} open</span></span></div>
      <div class="route-right">${st.selected ? '<span class="esc-hint"><kbd class="kbd">Esc</kbd> resets selection</span>' : ''}<a class="btn sm" href="#account?name=${encodeURIComponent(selected.id)}" data-testid="route-open">Open ${esc(selected.name)}</a></div></div>` : ''}</section>`;
}

// a choice that changes what is read (the range, the tool, the computers) reads again; the others only draw again
action('home-range', (el) => { st.range = el.dataset.v; render(); });
action('home-tool', (el) => { st.harness = el.dataset.v; render(); });
action('home-use-tool', (el) => { st.useTool = el.dataset.v; try { localStorage.setItem(USE_KEY, st.useTool); } catch {} show(); });
action('home-device', (el) => { st.device = el.dataset.v; show(); });
action('home-live-pc', (el) => { st.livePc = st.livePc === el.dataset.v ? 'all' : el.dataset.v; show(); });
// "5h first" is kept in core, where the phone's Use next reads it too
action('home-prefer', () => { st.preferExpiring = !st.preferExpiring; show(); attempt(() => call('use_next_prefer', { on: st.preferExpiring })); });
// a row of the roster picks the account Start is for; "Recommended: …" (no name) lets the pick go again
action('home-select', (el) => { st.selected = el.dataset.name || null; show(); });
action('home-range-menu', (el) => openMenu(el, RANGES.map(([r]) => ({ label: RANGE_LABEL[r], hint: r === 'today' ? '' : RANGE_WORD[r].replace(/^in /, ''), on: st.range === r, testid: 'range-' + r, run: () => { st.range = r; render(); } }))));
const setUseTool = (v) => { st.useTool = v; try { localStorage.setItem(USE_KEY, v); } catch {} show(); };
action('home-use-menu', (el) => openMenu(el, [{ head: 'Recommend an account of' }, { label: 'Any tool', on: !useToolsNow.some((h) => h.id === st.useTool), testid: 'use-any', run: () => setUseTool('') },
  ...useToolsNow.map((h) => ({ html: `${toolIcon(h.id, 14)} ${esc(h.label)}`, on: st.useTool === h.id, testid: 'use-' + h.id, run: () => setUseTool(h.id) }))]));
// the folder a new session starts in: a pinned project's, any folder, or none (where the tool starts)
action('home-dir-menu', (el) => { const set = (v) => { st.dir = v; show(); }, pins = ((last && last.pins) || []).filter((p) => p.root);
  openMenu(el, [...(pins.length ? [{ head: 'Pinned projects' }, ...pins.map((p) => ({ label: p.name, hint: p.root.length > 36 ? '…' + p.root.slice(-35) : p.root, on: st.dir === p.root, testid: 'dir-pin-' + p.key, run: () => set(p.root) })), { sep: true }] : []),
    { label: 'Choose folder…', testid: 'dir-choose', run: async () => { const v = await pickFolder(); if (v) set(v); } }, { label: 'No folder', hint: 'where the tool starts', on: !st.dir, testid: 'dir-none', run: () => set('') }]); });
// Start, for the account picked, in the folder chosen: the same start as every Start button's
action('home-start', (el) => { const name = el.dataset.name, dir = st.dir; return attempt(() => call('start', { name, ...(dir ? { cwd: dir } : {}) }), dir ? `Opened ${acctName(name)} in ${dir}` : `Opened a terminal for ${acctName(name)}`); });
// a question with one set of options, answered by pressing one: the same answer the form on the session's page sends
action('home-answer', (el) => {
  const r = (S.needs || []).find((x) => x.ask && x.ask.id === el.dataset.id), q = r && (r.ask.input.questions || [])[0];
  if (!q) return toast('That request was answered in the terminal or has expired.');
  return sendAnswer(r.ask.id, { answers: { [q.question]: [el.dataset.v] } }, 'Answer sent.');
});
action('home-window-menu', (el) => openMenu(el, WINDOWS.map(([v, label]) => ({ label, on: st.windowMode === v, testid: 'window-' + v, run: () => { st.windowMode = v; show(); } }))));
action('home-used-menu', (el) => openMenu(el, [['left', '% left'], ['used', '% used']].map(([v, label]) => ({ label, on: showUsed() === (v === 'used'), testid: 'used-' + v, run: () => mutate(() => call('settings_set', { key: 'quota_display', value: v })) }))));
action('home-scope-menu', (el) => openMenu(el, [['all', `All computers (${computers(S.cache.computers).length})`], ['here', `This computer (${(S.state && S.state.computer) || 'this computer'})`]].map(([v, label]) => ({ label, on: scope() === v, testid: 'scope-' + v, run: () => { setScope(v); render(); } }))));
// the legend, drawn with the marks it explains
action('home-legend', (el) => openMenu(el, [
  ['<svg class="ov-bar"><rect width="64%" height="100%" rx="3"/></svg>', `A bar: what is ${showUsed() ? 'used' : 'left'} of a limit (measured)`],
  ['<svg class="ov-lane"><rect class="fill" width="70%" height="8" rx="2"/><rect class="tick" x="70%" y="-5" width="2" height="18" rx="1"/></svg>', `The lane: now to ${st.windowMode === '5h' ? '+5 h' : '+7 d'}; the tick is the reset`],
  ['<svg class="ov-lane"><rect class="fill warn" width="35%" height="8" rx="2"/><rect class="starve" x="35%" width="35%" height="8"/><rect class="tick" x="70%" y="-5" width="2" height="18" rx="1"/></svg>', 'Striped: ≈ nothing left before the reset (an estimate)'],
  ['<svg class="ov-lane none"><line x1="0" x2="100%" y1="4" y2="4"/></svg>', '— Not read, or no plan limits'],
].map(([mark, text]) => ({ html: `<span class="ov-legend">${mark}<span>${esc(text)}</span></span>`, run: () => {} }))));
action('home-log', () => openRequestLog());
action('home-more', async (el) => {
  if (el.disabled) return;
  el.disabled = true;
  const base = st.rows, hours = RANGES.find((x) => x[0] === st.range)[1];
  const r = await attempt(() => call('requests', { days: Math.max(1, Math.round(hours / 24)), hours, harness: st.harness, limit: 50, offset: base.length }));
  el.disabled = false;
  if (!r || st.rows !== base) return; // the list was redrawn (another filter) while this page loaded
  st.rows = base.concat(r.rows);
  const t = document.getElementById('home-table');
  if (t) t.innerHTML = requestTable(st.rows);
  if (st.rows.length >= r.total) el.remove();
});
// Escape with nothing open returns the roster's pick to the recommended account
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && S.route.view === 'home' && st.selected && !dialogOpen() && !document.querySelector('.menu')) { st.selected = null; show(); } });
