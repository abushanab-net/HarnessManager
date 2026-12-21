// Accounts: one card per tool with a row per account; Account detail with its four tabs;
// Add account with sign-in; Start in a folder; the account menu. A click on a row selects the account and shows it in the
// pane at the right (pane.js; zone 3 of docs/project-review-2026-11/mockups/b-accounts.html). The account adapter, the one
// eligibility rule and the tray popup's lines are limits.js's (the Overview and the popup share them);
// their names are still exported here.

import { S, call, view, go, toast, attempt, mutate, changed, acctName, refreshText, shownTools, listedTools, openDialog, closeDialog, dlgHead, openMenu, action, loadState, render, pickFolder, saveFile, patch, keyStore, rectOf, windowSize, confirmDialog } from './core.js';
import { esc, fmt, hm, when, dur, toolIcon, icon, blockMeter, blockCells } from './lib.js';
import { TOOL, PLAN_TOOLS, money, fmtDuration, fmtAbsoluteReset, showUsed, acctView, accountViews, eligible, w5of, wkof, metricsOf, winTrack, orderedWindows, limitSlots, quotaSource, creditText, freshCredits, freshReset, resetHint, lockOf, modelName, acctState, limitMeter, capLeft, weekWin, resetLane, resetAt, laneAxis } from './limits.js';
import './sessions.js'; // nothing of it is used here: kept so the window's modules still load in the order they did
import { syncOn, nameOf, scopeOf, scopeName, scopeItems } from './computers.js';
import { pageHead, detailHead, seg, plural } from './parts.js';
import { paneOf, selected, paneOpen, rowAttrs, paneHtml, patchPane, drawWithPane } from './pane.js';

// the names other modules import from here, as before limits.js held them
export { TOOL, money, fmtDuration, fmtAbsoluteReset, showUsed, acctView, accountViews, eligible, w5of, wkof, metricsOf, winTrack, trayHtml, drawTray } from './limits.js';
const agoText = (t, now) => (t == null ? 'never' : now - t < 60000 ? 'just now' : dur(now - t) + ' ago');
// ---------- the Accounts page (1.10, Option A: docs/project-review-2026-11/mockups/a-accounts.html) ----------
// usage drawn into the rows: the range and each account's breakdown
// days: 7, 14 or 30, or 0 for all time; scope: whose usage ('all', 'here' or another computer's id; Usage picks it, Accounts reads every computer)
const au = { days: 7, scope: 'all', by: {}, all: {}, accounts: [], today: {}, models: [], days_list: null };
/** The period in words: "7 days" or "all time", and "last 7 days" or "all time". */
const spanText = () => (au.days ? `${au.days} days` : 'all time'), lastText = () => (au.days ? `last ${au.days} days` : 'all time');
let acctTool = '';
/** The roster's order: by tool (its groups, the default) or every account by its next weekly reset; remembered. */
let acctOrder = (() => { try { return localStorage.getItem('hm.acctOrder') || 'tool'; } catch { return 'tool'; } })();
const folded = new Set();
/** fmt() without the zeros it pads with: "168M", "285.5M", "9.5M". */
const fmtTrim = (n) => fmt(n).replace(/(\.\d*?)0+(?=\D*$)/, '$1').replace(/\.(?=\D*$)/, '');
/** A cost at list prices: whole dollars from $100, cents under it. */
const usd = (c) => money(c, c >= 100 ? 0 : 2);
/** The range's tokens per day as a line, scaled to its own peak (a shape, not a comparison). */
function sparkLine(vals) {
  const v = vals.length > 1 ? vals : [vals[0] || 0, vals[0] || 0], m = Math.max(1, ...v), w = 96, h = 20;
  return `<svg width="${w}" height="${h}" role="img" aria-label="Tokens per day, ${lastText()}"><polyline points="${v.map((x, i) => `${((i * w) / (v.length - 1)).toFixed(1)},${(h - 2 - (x / m) * (h - 4)).toFixed(1)}`).join(' ')}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"/></svg>`;
}

/** A Claude account whose limits were last read over an hour ago: use elsewhere (claude.ai, another computer) is not in them. */
const staleTag = (a, now) => (a.tool === 'claude' && a.kind === 'subscription' && !a.needsLogin && a.readAt && now - a.readAt > 3600e3
  ? `<span class="pill warn" title="${esc(`Limits last read ${agoText(a.readAt, now)}. ${S.state.live_quota ? 'Refresh limits in the ⋯ menu reads them now' : 'Turn on Live Claude limits in Settings to keep them current'}.`)}" data-testid="stale-${esc(a.id)}">limits ${dur(now - a.readAt)} old</span>` : '');

/** Why an account has no limit to draw: [the words, the reason said in full, whether it is a login to renew]. */
const noLimits = (a) => (a.needsLogin ? [a.p.identity.logged_in ? 'Login expired' : 'Not logged in', 'Log in to read its plan and limits.', true]
  : a.kind === 'api_key' ? ['No plan limits · pay per use', 'An API key is billed per token and has no plan limits.']
  : a.kind === 'routed' ? ['No plan limits · no daily cap', 'A routed account has no plan limits. Daily spend cap… in the ⋯ menu sets the most it may spend in a day.']
  : a.noPlan ? ['No plan limits', `${TOOL[a.tool] || a.tool} has no plan limits to read: usage only.`]
  : ['Limits not read', 'Limits show up after this account runs on this computer. Refresh limits in the ⋯ menu reads them now.']);

/** Why Start cannot work now ('' when it can): said on the disabled Start of a row, of the pane and of the account's page.
 * A shared limit used up does not disable it, as it never did on Accounts: the reading can be older than the tool's
 * own, a model with its own limit may still answer, and Start in a folder… starts the same account. Start then says
 * the limit (usedWhy) and is not offered in the tonal form. */
const atOf = (t, now) => fmtAbsoluteReset(t, now).replace(/^Today /, 'today ');
const blockedWhy = (a, now, installed = true) => (a.needsLogin ? (a.p.identity.logged_in ? 'Its login has expired: log in first' : 'Not logged in: log in first')
  : !installed ? `${TOOL[a.tool] || a.tool} is not installed on this computer` : '');
const usedWhy = (a, now) => { const lock = lockOf(a); return lock ? `${lock.label} used up. Back ${atOf(lock.resetsAt, now)}. It still starts; the tool says its limit itself.` : ''; };

/** What to expect of an account, in one sentence under its state word: [the sentence, what a hover adds]. It lasts
 * until its reset, it is on pace to run out, it is used up and when it is back, its login has expired, it pays per use,
 * or it has no plan limits. Estimates carry ≈. `today` is the list price of today's tokens (pay-per-use accounts). */
function expectOf(a, now, today) {
  if (a.needsLogin) return [a.p.identity.logged_in ? 'Log in again to read its limits' : 'Log in to read its plan and limits', noLimits(a)[1]];
  if (a.cap) return [`≈ ${money(a.cap.spentUsd)} of ${money(a.cap.limitUsd)} today, the cap resets in ${fmtDuration(a.cap.resetMs)}`, `Routed through ${a.route || 'the local router'}: at the cap it stops answering until midnight`];
  if (a.kind !== 'subscription') { const spent = today != null ? `≈ ${money(today)} today, ` : '';
    return [a.kind === 'routed' ? `${spent || 'Routed, '}through ${a.route || 'the local router'}, no daily cap` : `${spent || 'Pay per use, '}billed per token`, noLimits(a)[1]]; }
  if (!a.measured) return [a.noPlan ? 'Usage only, nothing to run out of' : 'Limits show after it runs here, or after a refresh', noLimits(a)[1]];
  const lock = lockOf(a);
  if (lock) return [`Back ${atOf(lock.resetsAt, now)}`, `${lock.label}: nothing left until its reset, in ${fmtDuration(lock.resetMs)}`];
  const spent = a.windows.filter((w) => w.open && w.left === 0).sort((x, y) => y.resetMs - x.resetMs)[0];
  if (spent) return [`${modelName(spent)} is back ${atOf(spent.resetsAt, now)}; the other models have room`, `${spent.label}: nothing left until its reset`];
  const out = a.windows.filter((w) => w.outAt).sort((x, y) => x.outAt - y.outAt)[0];
  if (out) return [`≈ ${out.kind === 'model' ? modelName(out) + ' on' : 'On'} pace to run out ${atOf(out.outAt, now)}, ${fmtDuration(out.resetMs - out.outMs)} before its reset`, `${out.label}: at this pace it runs out before its reset ${fmtAbsoluteReset(out.resetsAt, now)} (an estimate)`];
  const wk = [wkof(a), ...a.windows].find((w) => w && w.open);
  if (!wk) return ['No limit window is open', 'The next window starts with the next request'];
  return [`Lasts until its reset, ${atOf(wk.resetsAt, now)}`, `${wk.label} resets in ${fmtDuration(wk.resetMs)}${wk.forecastAtReset != null ? `; ≈ ${100 - wk.forecastAtReset}% left then at this pace` : ''}`];
}

/** A row's limits as block meters in three fixed places (the week, a model's own limit, the 5-hour window), so each
 * limit is in the same column on every row; further models go behind "+N", named in its title. Every meter says the
 * whole of its limit in its title. An account with no limits to draw says why in their place, with its own mark:
 * hatched cells for limits not read, a plain rail for no plan limits, a dashed rail for pay per use. */
function limsCells(a, best, used, now, today) {
  const wide = (bar, words) => `<div class="lims" title="${esc(noLimits(a)[1])}"><span class="a-wide">${bar}<span>${words}</span></span></div>`;
  const rail = (paid) => `<span class="rail-line${paid ? ' paid' : ''}" aria-hidden="true"></span>`;
  if (a.cap) {
    const left = capLeft(a);
    return `<div class="lims"><span class="lim cap" title="${esc(`Daily spend cap: ${money(a.cap.limitUsd - a.cap.spentUsd)} left of ${money(a.cap.limitUsd)} (${money(a.cap.spentUsd)} spent today), resets in ${fmtDuration(a.cap.resetMs)}`)}">${blockMeter({ label: `${money(a.cap.limitUsd)} daily cap`, left, text: used ? `${100 - left}%<small> used</small>` : '' })}</span></div>`;
  }
  if (a.needsLogin) return wide(blockCells(null, 'unread'), `<b>Not read</b> ${a.p.identity.logged_in ? 'since the login expired' : 'until it is logged in'}`);
  if (a.kind !== 'subscription') return wide(rail(true), today != null ? `<b>≈ ${esc(money(today))} today</b> pay per use, no plan limit` : '<b>Pay per use</b> no plan limit');
  if (!a.windows.length) return a.noPlan ? wide(rail(false), '<b>No plan limits</b> nothing to run out of') : wide(blockCells(null, 'unread'), '<b>Not read</b> yet');
  const out = a.windows.find((w) => w.outAt);
  const advice = best && a.id === best.id ? 'Most room of any account: start here next.' : out ? `${out.label} runs out ≈ ${fmtAbsoluteReset(out.outAt, now)} at this pace.` : '';
  const title = (w) => `${w.label}: ${w.left}% left (${w.used}% used)${w.open ? ', resets ' + fmtAbsoluteReset(w.resetsAt, now) + ' (in ' + fmtDuration(w.resetMs) + ')' : w.resetsAt ? ', window has reset' : ''}`;
  const { slots, rest } = limitSlots(a);
  return `<div class="lims ${rest.length ? 'more' : ''}" ${best && a.id === best.id ? 'data-testid="best-note"' : ''} title="${esc(advice)}">${[0, 1, 2].map((i) => (slots[i] ? `<span class="lim" data-win="${slots[i].kind}" title="${esc(title(slots[i]) + (advice ? '\n' + advice : ''))}">${limitMeter(slots[i], used)}</span>` : '<span class="lim none" aria-hidden="true"></span>')).join('')}${rest.length ? `<span class="lim-more" title="${esc(rest.map(title).join('\n'))}">+${rest.length}</span>` : ''}</div>`;
}

/** One account of the roster (Daybook): the tool's mark with the name (the way to its page), "main" and its plan; its
 * limits as block meters in their columns; its state as a tagged word with what to expect under it; ONE button for
 * its state (Start, or Log in) and ⋯ for everything else. A click on the row selects it (pane.js). `c`: what the list
 * read (`sel` the selected account; `paned`: the pane is open beside the list, so the row's actions are the pane's). */
function accountRow(a, c) {
  const { best, now, used, pcs, sel, paned, m, today, st } = c, p = a.p, rec = !!best && best.id === a.id;
  // under the name: the plan, then the login it has; without a plan, what kind of account it is
  const under = a.email || p.identity.name || p.base_url || '';
  const plan = a.needsLogin ? 'Plan not read' : a.kind !== 'subscription' ? a.plan : p.identity.plan || (a.noPlan ? 'No plan' : 'Logged in');
  const meta = `${plan}${rec ? ', recommended' : ''}${under ? ' · ' + under : ''}`;
  const openNow = a.openSessions ? plural(a.openSessions, 'session') + ' open' + (a.far.length ? ' · ' + [...new Set(a.far.map((r) => nameOf(pcs, r.device)))].join(', ') : '') : '';
  const [tone, ico, word] = acctState(a, m), [expect, why] = expectOf(a, now, today(a.id));
  const blocked = blockedWhy(a, now, (st.harnesses.find((h) => h.id === a.tool) || { installed: true }).installed);
  const row = `<div class="acct-row ${paned ? 'paned' : ''} ${a.needsLogin || lockOf(a) ? 'is-off' : ''}" tabindex="0" role="button" ${rowAttrs(a.id, '#account?name=' + encodeURIComponent(a.id), a.id === sel)} data-name="${esc(a.id)}" data-key="${esc(a.id)}" data-testid="row-${esc(a.id)}">
    <div class="who" title="${esc([a.folder, a.added ? 'added ' + a.added : ''].filter(Boolean).join(' · '))}"><span class="badge">${toolIcon(a.tool, 20)}</span><div class="grow"><div class="nm"><a class="a-name trunc" href="#account?name=${encodeURIComponent(a.id)}" title="Open ${esc(a.name)}: its limits, sessions and settings" data-testid="open-${esc(a.id)}">${esc(a.name)}</a>${openNow ? `<span class="dot live" role="img" title="${esc(openNow)}" aria-label="${esc(openNow)}"></span>` : ''}${a.isMain ? `<span class="a-main" title="Main tool profile (${esc(a.folder)}): can be hidden, not deleted">main</span>` : ''}${a.mismatch ? '<span class="pill bad" title="Logged in as a different email than you entered">email differs</span>' : ''}${syncMarks(a)}</div><div class="meta trunc" title="${esc(meta)}" data-testid="plan-${esc(a.id)}">${esc(meta)}</div></div></div>
    ${limsCells(a, best, used, now, today(a.id))}${paned ? '' : resetCell(a, now)}
    <div class="state" title="${esc(why)}" data-testid="state-${esc(a.id)}"><span class="tags"><span class="pill ${tone}" data-testid="tag-${esc(a.id)}">${icon(ico, true)}${esc(word)}</span>${paned ? '' : staleTag(a, now)}</span><span class="v" data-testid="expect-${esc(a.id)}">${esc(expect)}</span></div>`;
  if (paned) return row + '</div>';
  return `${row}
    <div class="acts">${a.needsLogin ? `<button class="btn tonal login" data-act="login" data-name="${esc(a.id)}" title="${p.identity.logged_in ? 'Its login has expired' : 'Not logged in yet'}: sign in to start it" data-testid="login-${esc(a.id)}">${icon('key', true)}Log in</button>`
      : `<button class="btn ${rec && !blocked && !lockOf(a) ? 'tonal' : ''}" data-act="start" data-name="${esc(a.id)}" ${blocked ? 'disabled' : ''} title="${esc(blocked || usedWhy(a, now) || 'Start a new session with ' + a.name)}" data-testid="start-${esc(a.id)}">Start</button>`}<button class="btn icon" data-act="account-menu" data-name="${esc(a.id)}" data-home="${esc(a.folder)}" data-main="${a.isMain ? 1 : ''}" title="More actions" aria-label="More actions for ${esc(a.name)}" aria-haspopup="menu" data-testid="menu-${esc(a.id)}">${icon('more')}</button></div></div>`;
}

/** An account's page opens with its week's reset: the time to it in large and its day, the seven days of the window
 * with today marked, a lane per weekly limit (the week and each model's own) on one 7-day axis with the forecast, the
 * 5-hour window in one line under them, and, when a limit runs out before the reset, the account of the same tool
 * with the most room, to start instead. Nothing for an account without an open week. */
function resetHero(a, now, x, pcs, used) {
  const w = weekWin(a);
  if (!w) return '';
  const DAY = 864e5, start = w.resetsAt - 7 * DAY, today = Math.min(6, Math.max(0, Math.floor((now - start) / DAY)));
  const dayOf = (i) => new Date(start + i * DAY + 1), wd = (d) => d.toLocaleDateString('en-US', { weekday: 'short' });
  const weekly = a.windows.filter((v) => v.kind !== '5h' && v.open), w5 = w5of(a), shown = (v) => (used ? `${v.used}% used` : `${v.left}% left`);
  const lane = (v) => `<div class="rh-ln" data-testid="rh-lane-${esc(v.id)}"><span class="lt">${esc(v.kind === 'week' ? 'Week' : modelName(v))}</span>${resetLane(v, now)}<span class="lv"><b class="${v.left === 0 ? 'negT' : v.outAt ? 'warnT' : ''}">${esc(shown(v))}</b><span>${v.left === 0 ? 'used up' : v.outAt ? '≈ out ' + esc(resetAt(v.outAt, now)) : 'lasts until the reset'}</span></span></div>`;
  const first = weekly.filter((v) => v.outAt && v.left > 0).sort((p, q) => p.outAt - q.outAt)[0];
  const mates = S.state ? accountViews(S.state, x, now, pcs).filter((o) => o.id !== a.id && o.tool === a.tool) : [];
  const alt = first ? metricsOf(mates).bestRoomAcct : null;
  const fore = first ? `<div class="rh-fore well" data-testid="rh-forecast">${icon('alert')}<span class="grow">At this pace <b class="warnT">${esc(first.kind === 'week' ? 'the week' : modelName(first))} runs out ${esc(resetAt(first.outAt, now))}</b>, about ${esc(fmtDuration(first.resetMs - first.outMs))} before the reset.${alt ? ` ${esc(alt.name)} has ${wkof(alt).left}% of its week left.` : ''}</span>${alt ? `<button class="btn sm" data-act="start" data-name="${esc(alt.id)}" data-testid="rh-start-alt">${toolIcon(alt.tool, 14)}Start ${esc(alt.name)}</button>` : ''}</div>` : '';
  return `<section class="panel-card rh" aria-label="The week's reset" data-testid="reset-hero">
    <div class="rh-when"><span class="muted">The week resets in</span><b class="rh-big" data-testid="rh-in">${esc(fmtDuration(w.resetMs))}</b><span class="rh-date">${esc(new Date(w.resetsAt).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' }))}, ${esc(new Date(w.resetsAt).toTimeString().slice(0, 5))}</span>
      <span class="muted small">Window opened ${esc(wd(dayOf(0)))} ${dayOf(0).getDate()} ${esc(dayOf(0).toLocaleDateString('en-US', { month: 'short' }))}</span>
      <ol class="rh-days" aria-label="Day ${today + 1} of 7 of the window">${Array.from({ length: 7 }, (_, i) => `<li class="${i < today ? 'gone' : i === today ? 'now' : ''}"><span class="n">${i + 1}</span><span class="d">${i === today ? 'Today' : esc(wd(dayOf(i)))}</span></li>`).join('')}</ol>
      <span class="small"><b>Day ${today + 1} of 7</b><span class="muted"> · ${w.used}% of the week used</span></span></div>
    <div class="rh-run"><div class="panel-head"><h2 class="panel-title">Reset runway</h2><span class="muted small">weekly limits, now to +7 d</span></div>
      <div class="rh-ln ax"><span></span>${laneAxis(now)}<span></span></div>${weekly.map(lane).join('')}
      ${w5 && w5.open ? `<div class="rh-ln h5" data-testid="rh-5h"><span class="lt">5-hour</span><span class="small">${blockCells(w5.left, w5.left === 0 ? 'out' : w5.left < 50 ? 'low' : 'room', 10)} <b>${esc(shown(w5))}</b> · resets <b>${esc(new Date(w5.resetsAt).toTimeString().slice(0, 5))}</b>, in ${esc(fmtDuration(w5.resetMs))}</span><span></span></div>` : ''}
      ${fore}</div></section>`;
}

/** The week's reset in a row of the roster: the time to it, its day and a 7-day lane with its tick; the reason there
 * is none for an account without an open week. */
function resetCell(a, now) {
  const w = weekWin(a);
  if (!w) return `<div class="a-rs none" data-testid="resets-${esc(a.id)}">— ${a.needsLogin ? 'not read' : a.kind !== 'subscription' || a.noPlan ? 'no weekly reset' : a.measured ? 'no window open' : 'not read yet'}</div>`;
  return `<div class="a-rs ${w.resetMs < 86400e3 ? 'soon' : ''}" title="${esc(`${w.label} resets ${resetAt(w.resetsAt, now)}, in ${fmtDuration(w.resetMs)}`)}" data-testid="resets-${esc(a.id)}"><span class="t2"><b>${esc(fmtDuration(w.resetMs))}</b><span>${esc(fmtAbsoluteReset(w.resetsAt, now))}</span></span>${resetLane(w, now, true)}</div>`;
}

/** What the meters' marks mean, under the roster: the state of a limit is never said by colour alone. */
const LEGEND = () => `<div class="a-legend" data-testid="legend"><span>${blockCells(75, 'room', 4)}Has room</span><span>${blockCells(38, 'low', 4)}Running low, striped</span><span>${blockCells(0, 'out', 4)}0% left, used up</span><span>${blockCells(null, 'unread', 4)}Not read</span><span><span class="rail-line" aria-hidden="true"></span>No plan limit</span><span><span class="rail-line paid" aria-hidden="true"></span>Pay per use</span></div>`;

/** Read the state, the range's usage (into `au`: the Accounts groups, the pane and the Usage page draw from it) and the
 * limits' extras. Beside them, today's list price per account, asked only when an account pays per use. */
async function readUsage() {
  const stp = loadState();
  const [st, u, x, t] = await Promise.all([stp, call('usage', { days: au.days, scope: au.scope }).catch(() => null), call('limits_extra').catch(() => ({})),
    stp.then((s) => (s.profiles.some((p) => p.kind !== 'subscription') ? call('usage', { days: 1 }).catch(() => null) : null))]);
  S.cache.extra = x;
  if (u) {
    au.by = Object.fromEntries(u.accounts.map((b) => [b.key, b]));
    au.all = u.summary.all_by_profile || {};
    au.accounts = u.accounts;
    au.models = u.models || [];
    au.days_list = u.summary.days;
  }
  // (null: not asked or not read; an account that spent nothing today is not in the answer, and is 0)
  au.today = t ? Object.fromEntries(t.accounts.map((b) => [b.key, b.cost])) : null;
  return [st, x];
}
/** The range's choice, 7, 14 or 30 days or all time (0): Usage's period, which the Accounts groups' totals follow (acct-days reads again). */
const rangeSeg = () => seg('Period', [[7, '7 d'], [14, '14 d'], [30, '30 d'], [0, 'All']], au.days, (d) => `data-act="acct-days" data-v="${d}" data-testid="u-days-${d}"`);

// ---------- Usage (Daybook): the period, its totals, the days as columns, and where the tokens went ----------
/** A count of tokens with one decimal, as a headline says it ("238.0M"); `trim` drops a ".0" (an axis: "20M"). */
const big = (n, trim = false) => { const s = n >= 1e9 ? (n / 1e9).toFixed(2) + 'B' : n >= 1e6 ? (n / 1e6).toFixed(1) + 'M' : n >= 1e3 ? (n / 1e3).toFixed(1) + 'k' : String(Math.round(n)); return trim ? s.replace(/\.0+(?=\D|$)/, '') : s; };
/** A round step for an axis of three steps: 1, 1.5, 2, 2.5 or 5 times a power of ten, at or above `x`. */
const niceStep = (x) => { if (!(x > 0)) return 1; const p = 10 ** Math.floor(Math.log10(x)), f = x / p; return Math.ceil((f <= 1 ? 1 : f <= 1.5 ? 1.5 : f <= 2 ? 2 : f <= 2.5 ? 2.5 : f <= 5 ? 5 : 10) * p); };
const dateOf = (d) => new Date(d + 'T12:00');
const dayMonth = (d) => dateOf(d).toLocaleDateString('en-US', { day: 'numeric', month: 'short' });
/** Past 45 days the days are drawn as weeks (counted back from today), past half a year as months: the columns as
 * { from, to } (indexes into `days`), each with the name under it (`label`, '' where names would crowd) and in full. */
function buckets(days) {
  const n = days.length, byMonth = n > 183, out = [];
  days.forEach((d, i) => { const k = byMonth ? d.slice(0, 7) : Math.floor((n - 1 - i) / 7), b = out[out.length - 1]; if (b && b.k === k) b.to = i; else out.push({ k, from: i, to: i }); });
  const every = Math.ceil(out.length / 13);
  out.forEach((b, j) => {
    const a = dateOf(days[b.from]), last = j === out.length - 1;
    b.full = byMonth ? a.toLocaleDateString('en-US', { month: 'long', year: 'numeric' }) + (b.from === 0 && days[0].slice(8) !== '01' ? `, from ${dayMonth(days[0])}` : '') : `${dayMonth(days[b.from])} to ${dayMonth(days[b.to])}`;
    b.label = (out.length - 1 - j) % every ? '' : byMonth ? a.toLocaleDateString('en-US', { month: 'short' }) + (a.getMonth() === 0 || j < every ? ' ' + a.getFullYear() : '') : last ? 'This week' : dayMonth(days[b.from]);
  });
  return { list: out, unit: byMonth ? 'month' : 'week' };
}
/** dayChart for weeks or months (`named` of buckets()): `vals` and `tip(i)` are per column. */
function barChart(days, vals, tip, testid, named) {
  const n = vals.length, step = niceStep(Math.max(0, ...vals) / 3), top = step * 3, w = 100 / n, bw = w * (n > 14 ? 0.7 : 0.6), bs = named.list;
  const bars = vals.map((v, i) => { const h = v ? Math.max(1.2, (v / top) * 100) : 0, x = i * w + (w - bw) / 2, extra = tip(i);
    return `<g class="${i === n - 1 ? 'now' : ''}" data-day="${esc(days[bs[i].from])}"><rect x="${x.toFixed(2)}%" y="${(100 - h).toFixed(2)}%" width="${bw.toFixed(2)}%" height="${h.toFixed(2)}%" rx="${n > 14 ? 3 : 6}"><title>${esc(`${bs[i].full}: ${v.toLocaleString('en-US')} tokens${extra ? '. ' + extra : ''}`)}</title></rect>${n <= 14 && v ? `<text class="v" x="${(x + bw / 2).toFixed(2)}%" y="${(100 - h).toFixed(2)}%" dy="-6" text-anchor="middle">${big(v)}</text>` : ''}</g>`; }).join('');
  const busiest = vals.indexOf(Math.max(...vals));
  return `<div class="u-chart" data-testid="${testid}"><div class="u-yax" aria-hidden="true">${[3, 2, 1, 0].map((k) => `<span>${k ? big(step * k, true) : '0'}</span>`).join('')}</div>
    <svg class="u-plot" role="img" aria-label="${esc(`Tokens per ${named.unit}, ${n} ${named.unit}s. ${vals.some(Boolean) ? `The busiest: ${bs[busiest].full}, ${fmt(vals[busiest])} tokens.` : 'No usage.'}`)}">${[0, 33.33, 66.67, 100].map((g) => `<line class="grid" x1="0" x2="100%" y1="${g}%" y2="${g}%"/>`).join('')}${bars}</svg>
    <div class="u-days" aria-hidden="true">${bs.map((b, i) => `<span class="${i === n - 1 ? 'now' : ''}">${esc(b.label)}</span>`).join('')}</div></div>`;
}
/** Tokens per day as columns: each day's figure over its bar and its name under it, the last day (today) in the
 * accent, on an axis that ends on a round figure. Past 14 days the figures leave the bars (they are in each bar's
 * title and on the axis) and every fifth day is named. `tip(i)` is what a bar's title adds (the accounts of that day).
 * The bars are an SVG whose sizes are attributes, so nothing here needs an inline style. */
function dayChart(days, vals, tip = () => '', testid = 'usage-ledger', named = null) {
  if (named) return barChart(days, vals, tip, testid, named);
  const n = days.length, step = niceStep(Math.max(0, ...vals) / 3), top = step * 3, w = 100 / n, bw = w * (n > 14 ? 0.7 : n > 7 ? 0.66 : 0.6);
  const full = (d) => dateOf(d).toLocaleDateString('en-US', { weekday: 'long', day: 'numeric', month: 'short' });
  const name = (d, i) => (i === n - 1 ? (n > 14 ? 'Today' : dateOf(d).toLocaleDateString('en-US', { weekday: 'short' }) + ', today')
    : n <= 7 ? dateOf(d).toLocaleDateString('en-US', { weekday: 'short' }) : n <= 14 ? `${dateOf(d).toLocaleDateString('en-US', { weekday: 'short' })} ${dateOf(d).getDate()}` : (n - 1 - i) % 5 === 0 ? dayMonth(d) : '');
  const bars = vals.map((v, i) => { const h = v ? Math.max(1.2, (v / top) * 100) : 0, x = i * w + (w - bw) / 2, extra = tip(i);
    return `<g class="${i === n - 1 ? 'now' : ''}" data-day="${esc(days[i])}"><rect x="${x.toFixed(2)}%" y="${(100 - h).toFixed(2)}%" width="${bw.toFixed(2)}%" height="${h.toFixed(2)}%" rx="${n > 14 ? 3 : 6}"><title>${esc(`${full(days[i])}: ${v.toLocaleString('en-US')} tokens${extra ? '. ' + extra : ''}`)}</title></rect>${n <= 14 && v ? `<text class="v" x="${(x + bw / 2).toFixed(2)}%" y="${(100 - h).toFixed(2)}%" dy="-6" text-anchor="middle">${big(v)}</text>` : ''}</g>`; }).join('');
  const busiest = vals.indexOf(Math.max(...vals));
  return `<div class="u-chart" data-testid="${testid}"><div class="u-yax" aria-hidden="true">${[3, 2, 1, 0].map((k) => `<span>${k ? big(step * k, true) : '0'}</span>`).join('')}</div>
    <svg class="u-plot" role="img" aria-label="${esc(`Tokens per day, ${n} days. ${vals.some(Boolean) ? `The busiest: ${full(days[busiest])}, ${fmt(vals[busiest])} tokens.` : 'No usage.'}`)}">${[0, 33.33, 66.67, 100].map((g) => `<line class="grid" x1="0" x2="100%" y1="${g}%" y2="${g}%"/>`).join('')}${bars}</svg>
    <div class="u-days n${n}" aria-hidden="true">${days.map((d, i) => `<span class="${i === n - 1 ? 'now' : ''}">${esc(name(d, i))}</span>`).join('')}</div></div>`;
}

// a breakdown past seven rows shows its six biggest and the rest as one row, until asked for all of them
const whole = new Set();
/** A breakdown (Daybook): who or what the tokens went to, biggest first, each with its share as a number and a bar,
 * its tokens and its ≈ cost at list prices. `rows`: [{ id, name, tokens, cost, href, spark, title }]; `total`: what
 * 100% is. The first row's bar is in the accent, so the eye lands on the biggest. */
function shareCard(key, title, testid, rows, total, mono = false) {
  const all = whole.has(key) || rows.length <= 7, top = all ? rows : rows.slice(0, 6), rest = all ? [] : rows.slice(6);
  const pct = (t) => (total ? (t / total) * 100 : 0), says = (t) => { const s = pct(t); return s > 0 && s < 1 ? '<1%' : Math.round(s) + '%'; };
  const cost = (c) => (c == null ? '—' : '≈ ' + usd(c));
  const row = (r, i) => `<div class="u-brow" data-key="b-${esc(r.id)}" title="${esc(r.title || `${r.name}: ${fmt(r.tokens)} tokens, ${cost(r.cost)} at API list prices`)}"><span class="k trunc ${mono && !r.plain ? 'mono' : ''}">${r.href ? `<a href="${esc(r.href)}">${esc(r.name)}</a>` : esc(r.name)}</span>${r.spark || ''}<span class="n">${fmtTrim(r.tokens)} · <span ${r.testid ? `data-testid="${esc(r.testid)}"` : ''}>${cost(r.cost)}</span></span><b class="p">${says(r.tokens)}</b><svg class="u-bar ${i ? '' : 'acc'}" aria-hidden="true"><rect width="${Math.max(pct(r.tokens), r.tokens ? 1 : 0).toFixed(1)}%" height="100%" rx="5"/></svg></div>`;
  const others = rest.length ? [{ id: '(others)', name: `Others (${rest.length})`, plain: true, tokens: rest.reduce((s, r) => s + r.tokens, 0), cost: rest.some((r) => r.cost != null) ? rest.reduce((s, r) => s + (r.cost || 0), 0) : null, title: rest.map((r) => `${r.name}: ${fmt(r.tokens)}`).join('\n') }] : [];
  return `<section class="card u-brk" data-key="brk-${key}" data-testid="${testid}"><header><h2 class="panel-title">${title}</h2><span>share of tokens</span>${rows.length > 7 ? `<button type="button" class="btn sm quiet" data-act="usage-all" data-k="${key}" aria-expanded="${all}" data-testid="${testid}-all">${all ? 'Show fewer' : `Show all ${rows.length}`}</button>` : ''}</header>
    ${rows.length ? [...top, ...others].map(row).join('') : `<p class="u-empty">${icon('empty', true)}No usage in this period.</p>`}</section>`;
}
action('usage-all', (el) => { const k = el.dataset.k; if (whole.has(k)) whole.delete(k); else whole.add(k); render(); });

view('usage', async (sheet) => {
  sheet.className = 'sheet';
  // the projects come from the Sessions index (the same list the projects page draws), with every token of their requests per day
  // the computer chosen was forgotten since: every computer again
  if (S.cache.computers) au.scope = scopeOf(S.cache.computers, au.scope);
  const [[st], projects] = await Promise.all([readUsage(), call('projects', { days: au.days || null, scope: au.scope }).catch(() => [])]);
  const pcs = S.cache.computers, rows = au.accounts || [], days = au.days_list || [], listed = new Map(accountViews(st, {}, st.now, pcs).map((a) => [a.id, a]));
  const tok = rows.reduce((s, b) => s + b.tokens, 0), cst = rows.some((b) => b.cost != null) ? rows.reduce((s, b) => s + (b.cost || 0), 0) : null;
  // the share read from cache, of everything sent as a prompt: input, cache reads and cache writes (a breakdown's tokens are those and the output)
  const read = rows.reduce((s, b) => s + b.cache_read, 0), prompt = rows.reduce((s, b) => s + b.tokens - b.output, 0);
  const perDay = days.map((_, i) => Object.values(au.all).reduce((s, v) => s + (v[i] || 0), 0)), busy = perDay.indexOf(Math.max(0, ...perDay));
  const tip = (i) => Object.entries(au.all).filter(([, v]) => v[i]).sort((x, y) => y[1][i] - x[1][i]).map(([k, v]) => `${acctName(k)} ${fmt(v[i])}`).join(', ');
  // a long period is drawn as weeks or months: each column's tokens, and its accounts on hover
  const bk = days.length > 45 ? buckets(days) : null, sumOf = (v, b) => { let t = 0; for (let i = b.from; i <= b.to; i++) t += v[i] || 0; return t; };
  const cols = bk ? bk.list.map((b) => sumOf(perDay, b)) : perDay;
  const colTip = bk ? (j) => Object.entries(au.all).map(([k, v]) => [k, sumOf(v, bk.list[j])]).filter(([, t]) => t).sort((x, y) => y[1] - x[1]).map(([k, t]) => `${acctName(k)} ${fmt(t)}`).join(', ') : tip;
  const one = scopeOf(pcs, au.scope) === 'all' ? '' : ` on ${au.scope === 'here' ? 'this computer' : nameOf(pcs, au.scope)}`;
  const period = `${au.days ? `in the last ${au.days} days` : days.length ? `since ${dateOf(days[0]).toLocaleDateString('en-US', { day: 'numeric', month: 'short', year: 'numeric' })}` : 'so far'}${one}`;
  const span = days.length ? `${dateOf(days[0]).toLocaleDateString('en-US', { weekday: 'short', day: 'numeric', month: 'short' })} to ${dateOf(days[days.length - 1]).toLocaleDateString('en-US', { weekday: 'short', day: 'numeric', month: 'short' })}` : spanText();
  const fig = (v, label, testid) => `<div data-testid="${testid}"><b>${v}</b><span>${label}</span></div>`;
  const totals = `<div class="u-totals" data-testid="usage-totals">${fig(big(tok), `tokens, ${esc(span)}`, 'u-tokens')}${fig(cst == null ? '—' : '≈ ' + usd(cst), 'at list prices', 'u-cost')}${fig(prompt ? Math.round((read / prompt) * 100) + '%' : '—', 'read from cache', 'u-cache')}${tok ? fig(big(perDay[busy]), `busiest day, ${esc(days.length > 7 ? dayMonth(days[busy]) : dateOf(days[busy]).toLocaleDateString('en-US', { weekday: 'long' }))}`, 'u-busiest') : ''}
      <p class="aside">Subscriptions are not billed per token. The dollar figure is what the same use would cost at API list prices.</p></div>`;
  // by project: every token of its requests in the period; what no listed project carries is said as one row, not left out
  const byProject = projects.map((p) => ({ id: p.key, name: p.name, tokens: p.used ?? (p.series || []).reduce((s, v) => s + v, 0), cost: p.cost, href: '#sessions?project=' + encodeURIComponent(p.key), title: `${p.name}${p.root ? ' (' + p.root + ')' : ''}` })).filter((r) => r.tokens > 0).sort((x, y) => y.tokens - x.tokens);
  const inProjects = byProject.reduce((s, r) => s + r.tokens, 0);
  if (tok - inProjects > tok * 0.005) byProject.push({ id: '(other)', name: 'Not in a listed project', tokens: tok - inProjects, cost: null, title: 'Requests whose session is not among the projects of this period' });
  byProject.sort((x, y) => y.tokens - x.tokens);
  // by account: one that is listed opens its page; its days as a line beside its numbers
  const byAccount = rows.map((b) => ({ id: b.key, name: acctName(b.key), tokens: b.tokens, cost: b.cost, href: listed.has(b.key) ? '#account?name=' + encodeURIComponent(b.key) : '', spark: `<span class="spark" title="${esc(days.length > 30 ? `Tokens per day, ${spanText()}` : `${spanText()}: ${(au.all[b.key] || []).map((v) => fmt(v)).join(' · ')}`)}">${sparkLine(au.all[b.key] || [])}</span>`, testid: 'cost-' + b.key,
    title: `${acctName(b.key)}: input ${fmt(b.input)} · output ${fmt(b.output)} · cache read ${fmt(b.cache_read)} · ${b.requests.toLocaleString()} requests · ${Math.round(b.cache_hit_rate * 100)}% from cache · cost at API list prices` }));
  const byModel = au.models.map((m) => ({ id: m.key, name: m.key || 'Model not named', tokens: m.tokens, cost: m.cost }));
  const status = tok ? `${plural(rows.length, 'account')} used tokens ${esc(period)}.` : `No usage ${esc(period)}.`;
  patch(sheet, `<div class="page-body u-page">${pageHead('usage', status, `${syncOn(pcs) ? `<button type="button" class="btn" data-act="usage-scope-menu" aria-haspopup="menu" aria-label="Computers: ${esc(scopeName(pcs, au.scope))}" title="Whose usage this is: every computer that syncs here, or one of them" data-testid="u-scope">${icon('monitor')}${esc(scopeName(pcs, au.scope))}<span aria-hidden="true">▾</span></button>` : ''}${rangeSeg()}<button class="btn" data-act="acct-csv" title="One line per account for this period, as a CSV file" data-testid="u-csv">Export CSV</button>`)}
    <section class="card u-panel" data-testid="usage-panel"><h2 class="b-sr">Tokens per ${bk ? bk.unit : 'day'}</h2>${totals}${tok ? dayChart(days, cols, colTip, 'usage-ledger', bk) : `<p class="u-empty" data-testid="usage-ledger">${icon('empty', true)}No usage ${esc(period)}. It shows up here after an account runs.</p>`}</section>
    <div class="u-breaks">${shareCard('project', 'By project', 'by-project', byProject, tok)}${shareCard('account', 'By account', 'by-account', byAccount, tok)}${shareCard('model', 'By model', 'models-panel', byModel, tok, true)}</div></div>`);
});

// what the list last read: a choice that only changes what is shown (a group folded, a tool chosen)
// draws from it again, without asking the backend
let last = null;
view('accounts', async (sheet, params) => {
  sheet.className = 'sheet';
  // the list on screen, and only the selection moved: it is drawn from what was last read
  if (last && last.sel !== (params.sel || '') && sheet.querySelector('[data-testid=accounts-table]')) { last.sel = params.sel || ''; return draw(sheet); }
  au.scope = 'all'; // the groups' totals are of every computer, whatever Usage last showed
  const [st, x] = await readUsage();
  last = { st, x, sel: params.sel || '' };
  pa.stale = true; // the pane's own read follows the list's
  draw(sheet);
});
/** Draw the list again from what was last read: after a choice that only changes what is shown. */
function show() {
  if (last && S.route.view === 'accounts' && S.drawn === location.hash) draw(document.getElementById('sheet')); else render();
}
function draw(sheet) {
  const { st, x } = last;
  const now = st.now, pcs = S.cache.computers, used = showUsed();
  const accts = accountViews(st, x, now, pcs), m = metricsOf(accts);
  // said once, then marked as told (not removed: the first-run dialog in computers.js reads the same report)
  if (st.first_run && !st.first_run.told && (st.first_run.main_profiles.length || st.first_run.accounts.length)) { st.first_run.told = true; toast(`Found ${st.first_run.main_profiles.length} installed tools and imported ${st.first_run.accounts.length} accounts from your PowerShell launcher.`); }
  // Start in a folder… opens on the account with the most room; with no limits read, on the first that can start
  const best = m.bestRoomAcct, first = best || accts.find((a) => !a.needsLogin);
  // the selected account, and whether the pane shows it (then the row's actions are the pane's)
  const sel = last.sel, picked = sel ? accts.find((a) => a.id === sel) : null, paned = !!picked && paneOpen('accounts');
  const q = (document.getElementById('find').value || '').toLowerCase();
  const shown = accts.filter((a) => !q || a.id.toLowerCase().includes(q) || a.name.toLowerCase().includes(q) || a.email.toLowerCase().includes(q));
  const tools = listedTools(st), groups = tools.filter((h) => !acctTool || h.id === acctTool);
  // the status sentence: how many are ready to start, how many are used up until a reset, how many need a login
  const nLogin = accts.filter((a) => a.needsLogin).length, nOut = accts.filter((a) => !a.needsLogin && lockOf(a)).length, nReady = accts.length - nLogin - nOut;
  // ...and the next weekly reset, of any account
  const soon = accts.filter(weekWin).sort((a, b) => weekWin(a).resetMs - weekWin(b).resetMs)[0];
  const status = accts.length ? [[nReady, 'ready'], [nOut, 'used up'], [nLogin, nLogin === 1 ? 'needs a login' : 'need a login']].filter(([n]) => n).map(([n, w]) => `${n} ${w}`).join(', ') + '.' + (soon ? ` Next reset: ${soon.name}, ${fmtDuration(weekWin(soon).resetMs)}.` : '') : 'No account yet.';
  // a tool's chip: its icon, its name and how many accounts it has; with more than four tools (or little room: the
  // style sheet) the name leaves the chip and is said on hover and to a screen reader
  const brief = tools.length > 4;
  const chip = (v, label, n, testid, name = '') => `<button type="button" class="${acctTool === v ? 'on' : ''}" aria-pressed="${acctTool === v}" data-act="acct-tool" data-v="${v}" ${name ? `title="${esc(name)}" aria-label="${esc(name)}: ${n}"` : ''} data-testid="${testid}">${label} <span class="n">${n}</span></button>`;
  const c = { best, now, used, pcs, sel, paned, m, today: (id) => (au.today ? (id in au.today ? au.today[id] : 0) : null), st };
  drawWithPane(sheet, `<div class="page-body a-accounts">
    ${pageHead('accounts', status, `<div class="seg a-tools ${brief ? 'brief' : ''}" role="group" aria-label="Tool" data-testid="tool-filter">${chip('', 'All', accts.length, 'chip-all')}${tools.map((h) => chip(h.id, `${toolIcon(h.id, 16)}<span class="lbl">${esc(h.label)}</span>`, accts.filter((a) => a.tool === h.id).length, 'chip-' + h.id, h.label)).join('')}</div>${first && !paned ? `<button class="btn" data-act="start-in-folder" data-name="${esc(first.id)}" title="Start ${esc(first.name)} in a folder you pick, with its options" data-testid="start-best">${icon('folder')}<span class="lbl">Start in a folder…</span></button>` : ''}${paned ? '' : `<a class="btn" href="#library?tab=routes" title="Providers and their API keys, routes, and the local router (in Library)" aria-label="API keys &amp; routing" data-testid="open-routing">${icon('key')}<span class="lbl">API keys &amp; routing</span></a>`}<button class="btn tonal" data-act="add-account" data-testid="add-account">${icon('plus')}Add account</button>`)}
    ${syncBanners(st)}<section class="card a-table ${paned ? 'paned' : ''}" aria-label="Accounts, by tool" data-testid="accounts-table">
      <div class="acct-cols" data-testid="acct-cols"><span>Account</span><span>Limits, <span ${used ? 'data-testid="used-note"' : ''}>% ${used ? 'used' : 'left'}</span>: week, model, 5 h</span>${paned ? '' : '<span class="a-rs-h">Week resets</span>'}<span>What to expect</span>${paned ? '' : `<span class="a-order"><span class="b-sr">Action. </span>${seg('Order', [['tool', 'By tool'], ['reset', 'Soonest']], acctOrder, (v) => `data-act="acct-order" data-v="${v}" title="${v === 'tool' ? 'Group the accounts by tool' : 'Every account by its next weekly reset'}" data-testid="order-${v}"`)}</span>`}</div>
      ${acctOrder === 'reset' && !paned ? soonest(shown, c) : groups.map((h) => {
      const list = shown.filter((a) => a.tool === h.id).sort((a, b) => (eligible(b) - eligible(a)) || (b.measured - a.measured) || ((b.measured && a.measured) ? (wkof(b).left - wkof(a).left) : 0));
      const open = !folded.has(h.id), on = list.filter((a) => a.p.identity.logged_in).length, consoles = list.reduce((s, a) => s + a.openSessions, 0);
      const next = Math.min(...list.flatMap((a) => a.windows.filter((w) => w.open).map((w) => w.resetMs)).concat([Infinity]));
      const tok = list.reduce((s, a) => s + (au.by[a.id] ? au.by[a.id].tokens : 0), 0), cst = list.some((a) => au.by[a.id] && au.by[a.id].cost != null) ? list.reduce((s, a) => s + ((au.by[a.id] || {}).cost || 0), 0) : null;
      return `<section class="tool-group-card" data-key="g-${h.id}" data-testid="group-${h.id}"><button class="tool-group-header" data-act="acct-fold" data-h="${h.id}" aria-expanded="${open}" title="${open ? 'Hide' : 'Show'} the ${esc(h.label)} accounts">
        ${toolIcon(h.id, 18)}<h2>${esc(h.label)}</h2>${list.length ? `<span class="cnt" title="${esc(`${on} logged in · ${plural(consoles, 'console')} open`)}">${plural(list.length, 'account')}</span>` : ''}<span class="chev" aria-hidden="true">${icon(open ? 'chev' : 'right', true)}</span>
        ${list.length ? `<span class="sum"><span ${isFinite(next) ? '' : 'title="No limit window is open"'}>${isFinite(next) ? 'Next reset in ' + fmtDuration(next) : list.some((a) => !a.noPlan) ? 'Next reset —' : 'No plan limits'}</span><span class="use" title="Tokens and their cost at API list prices; Usage has each account's share"><b>${fmtTrim(tok)}</b> tokens · ${cst == null ? '—' : '≈ ' + usd(cst)} ${au.days ? `in ${au.days} days` : 'all time'}</span></span>` : ''}</button>
        ${!open ? '' : list.length ? list.map((a) => accountRow(a, c)).join('') : `<div class="group-empty"><span>${q ? 'No account matches the search.' : `No ${esc(h.label)} account yet.`}</span>${q ? '' : `<button type="button" class="btn sm quiet" data-act="add-account-for" data-h="${h.id}" data-testid="add-for-${h.id}">${icon('plus', true)}Add one</button>`}</div>`}</section>`;
    }).join('')}
      ${LEGEND()}</section></div>${
    paned ? paneHtml(...(last.pane = () => acctPane(picked, { st, now, used, pcs, accts }))()) : (last.pane = null, '')}`, 'accounts');
  if (paned) { readDetail(sel, pa.stale); pa.stale = false; }
}
paneOf('accounts', show);
/** Resets soonest: every account shown, one list, the next weekly reset first; those with none after them by name. */
function soonest(shown, c) {
  const r = (a) => (weekWin(a) ? weekWin(a).resetMs : Infinity), list = [...shown].sort((a, b) => (r(a) - r(b)) || a.name.localeCompare(b.name));
  return `<section class="tool-group-card" data-key="g-soonest" data-testid="group-soonest"><div class="tool-group-header static"><span class="ic-slot">${icon('refresh', true)}</span><h2>Soonest reset first</h2><span class="cnt">${plural(list.length, 'account')}</span></div>${list.map((a) => accountRow(a, c)).join('') || '<div class="group-empty"><span>No account matches the search.</span></div>'}</section>`;
}
action('acct-order', (el) => { acctOrder = el.dataset.v; try { localStorage.setItem('hm.acctOrder', acctOrder); } catch { /* the choice lasts this visit */ } show(); });

// ---------- the pane: the selected account beside the list (zone 3 of b-accounts.html and b-now.html) ----------
// what the pane last read of the selected account (`detail`: its sessions, its projects), and the tab it shows
const pa = { name: '', d: null, busy: false, stale: false, tab: 'overview' };
const lineIcon = (d, s = 15) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
const icCopy = lineIcon('<rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/>'), icOpen = lineIcon('<path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>', 14);
async function readDetail(name, again = false) {
  if (pa.name === name && (pa.busy || (pa.d && !again))) return;
  if (pa.name !== name) Object.assign(pa, { name, d: null });
  pa.busy = true;
  const d = await call('detail', { name }).catch(() => null);
  if (pa.name !== name) return; // another account was selected while this one was read
  pa.busy = false; pa.d = d || pa.d;
  if (S.route.view === 'accounts' && selected() === name && last && last.pane) patchPane(...last.pane());
}
/** A line to copy: its label, the text in mono, and the button that copies it. */
const copyLine = (label, text, testid) => `<div class="pane-cli" title="${esc(text)}"><span class="small muted">${label}</span><span class="mono grow trunc" data-testid="${testid}">${esc(text)}</span><button class="btn icon" data-act="pane-copy" data-text="${esc(text)}" aria-label="Copy ${esc(text)}" title="Copy">${icCopy}</button></div>`;
/** The week from now to +7 d as one lane: filled to the reset's tick, striped from the estimated run-out to the reset;
 * under it, the verdict in words. Nothing for an account without an open weekly window. */
function runway(a, now) {
  const w = wkof(a);
  if (!a.measured || !w || !w.open) return '';
  const at = (ms) => Math.min(100, Math.max(0, (ms / (7 * 86400e3)) * 100)), gate = at(w.resetMs), out = w.left === 0 ? 0 : w.outMs != null ? at(w.outMs) : null;
  const label = 'resets ' + fmtAbsoluteReset(w.resetsAt, now);
  const [tone, verdict, rest] = w.left === 0 ? ['negT', 'Used up', `back ${fmtAbsoluteReset(w.resetsAt, now)}`]
    : w.outAt ? ['warnT', `≈ Runs out ${fmtAbsoluteReset(w.outAt, now)}`, `${fmtDuration(w.resetMs - w.outMs)} before the reset, at this pace`]
    : ['acT', 'Lasts until the reset', w.forecastAtReset != null ? `≈ ${100 - w.forecastAtReset}% left by then at this pace` : ''];
  const axis = [['Now', 0, 'start'], ['+2 d', 28.57, 'middle'], ['+4 d', 57.14, 'middle'], ['+6 d', 85.71, 'middle'], ['+7 d', 100, 'end']];
  return `<div class="pane-sec" data-testid="pane-runway"><div class="pane-sub"><span>Reset runway</span><span>${esc(w.label.toLowerCase())} window, now to +7 d</span></div>
    <svg class="pn-run" role="img" aria-label="${esc(`${w.label}: ${label}. ${verdict}${rest ? ', ' + rest : ''}`)}"><text class="lbl" x="${gate.toFixed(1)}%" y="12" text-anchor="${gate > 50 ? 'end' : 'start'}">${esc(label)}</text><rect class="trk" y="20" width="100%" height="8" rx="4"/>
      ${out === null ? `<rect class="fill" y="20" width="${gate.toFixed(1)}%" height="8" rx="4"/>` : `<rect class="fill warn" y="20" width="${out.toFixed(1)}%" height="8" rx="4"/><rect class="starve" x="${out.toFixed(1)}%" y="20" width="${Math.max(0, gate - out).toFixed(1)}%" height="8"/>`}
      <rect class="tick" x="${gate.toFixed(1)}%" y="15" width="2" height="18" rx="1" transform="translate(-1 0)"/>${axis.map(([t, x, anchor]) => `<text x="${x}%" y="50" text-anchor="${anchor}">${t}</text>`).join('')}</svg>
    <div class="small pn-verdict"><b class="${tone}">${esc(verdict)}</b>${rest ? `<span class="muted"> · ${esc(rest)}</span>` : ''}</div></div>`;
}
/** A limit window with when it resets, under its block meter: the pane's and the account page's form. */
const resetLine = (w, now) => (w.open ? `Resets ${fmtAbsoluteReset(w.resetsAt, now)}, in ${fmtDuration(w.resetMs)}` : w.resetsAt ? 'The window has reset' : 'No window open');
/** The pane of an account, as [its name, the head, the sections]. `c`: the state, the time, the setting for % used,
 * the computers and every account (for the recommendation among its tool's). */
function acctPane(a, c) {
  const p = a.p, { st, now, used, pcs, accts } = c, d = pa.name === a.id ? pa.d : null, b = au.by[a.id], tab = ['sessions', 'projects'].includes(pa.tab) ? pa.tab : 'overview';
  const toolName = TOOL[a.tool] || a.tool, mates = accts.filter((x) => x.tool === a.tool), next = metricsOf(mates).bestRoomAcct, isNext = !!next && next.id === a.id;
  const plan = a.kind !== 'subscription' ? a.plan : a.needsLogin ? toolName : p.identity.plan || toolName;
  const page = '#account?name=' + encodeURIComponent(a.id);
  const head = `${toolIcon(a.tool, 28)}<div class="grow"><div class="row pane-name"><span class="name trunc" title="${esc(a.name)}" data-testid="pane-name">${esc(a.name)}</span>${a.isMain ? `<span class="a-main" title="Main tool profile (${esc(a.folder)}): can be hidden, not deleted">main</span>` : ''}${isNext ? `<span class="pill ok" data-testid="pane-next">${icon('check', true)}Use next</span>` : ''}${a.needsLogin ? `<span class="pill bad" data-testid="pane-out">${icon('key', true)}Logged out</span>` : ''}${a.mismatch ? '<span class="pill bad" title="Logged in as a different email than you entered">email differs</span>' : ''}</div>
    <div class="small muted trunc" data-testid="pane-who">${esc([a.email, plan].filter(Boolean).join(' · '))}</div></div><a class="btn sm quiet" href="${page}" data-testid="pane-open">Open${icOpen}</a>`;
  // ONE banner line: a login to renew, a limit used up and when it is back, why this one is the one to use next, or
  // a limit on pace to run out; nothing when there is nothing to say
  const since = a.readAt ? new Date(a.readAt).toLocaleDateString([], { day: 'numeric', month: 'short' }) : '';
  const spent = a.windows.filter((w) => w.open && w.left === 0).sort((x, y) => y.resetMs - x.resetMs)[0], out = a.windows.filter((w) => w.outAt).sort((x, y) => x.outAt - y.outAt)[0];
  const why = a.needsLogin ? ['bad', p.identity.logged_in ? `<b class="negT">Login expired.</b> ${since ? `Plan and limits not read since ${esc(since)}.` : 'Plan and limits are not read until it is logged in.'}` : '<b class="negT">Not logged in.</b> Plan and limits are read after the first login.']
    : spent ? ['bad', `<b class="negT">${esc(spent.label)} used up.</b> Back ${esc(fmtAbsoluteReset(spent.resetsAt, now))}, in ${esc(fmtDuration(spent.resetMs))}.`]
    : isNext ? ['', `<b>Why this one:</b> ${mates.length > 1 ? `most room among your ${esc(toolName)} accounts` : 'it has room'}${out ? '' : ', and it lasts until its reset'}.`]
    : out ? ['warn', `<b class="warnT">≈ ${esc(out.label)} runs out ${esc(fmtAbsoluteReset(out.outAt, now))}</b> at this pace, ${esc(fmtDuration(out.resetMs - out.outMs))} before its reset.`] : null;
  // ONE action for the state, in the tonal form (the window's one primary is New session): Log in for a login that is
  // missing or expired (Start stays, disabled, with the reason), Start otherwise
  const blocked = blockedWhy(a, now, (st.harnesses.find((h) => h.id === a.tool) || { installed: true }).installed);
  const menu = `<button class="btn icon" data-act="account-menu" data-name="${esc(a.id)}" data-home="${esc(a.folder)}" data-main="${a.isMain ? 1 : ''}" title="More actions" aria-label="More actions for ${esc(a.name)}" aria-haspopup="menu" data-testid="pane-menu">${icon('more')}</button>`;
  const acts = a.needsLogin ? `<button class="btn tonal grow" data-act="login" data-name="${esc(a.id)}" data-testid="pane-primary">${icon('key', true)}Log in</button><button class="btn" disabled title="${esc(blocked)}" data-testid="pane-start">Start</button>${menu}`
    : `<button class="btn ${blocked || lockOf(a) ? '' : 'tonal'} grow" data-act="start" data-name="${esc(a.id)}" ${blocked ? `disabled title="${esc(blocked)}"` : `title="${esc(usedWhy(a, now))}"`} data-testid="${blocked ? 'pane-start' : 'pane-primary'}">${icon('play', true)}Start</button><button class="btn" data-act="start-in-folder" data-name="${esc(a.id)}" data-testid="pane-folder">Start in folder…</button>${menu}`;
  // the tabs: Overview, Sessions and Projects are drawn here; Settings is a form that needs the page's width, so it
  // is a link to its place on the account's page
  const tabs = `<nav class="pane-tabs" aria-label="Sections of ${esc(a.name)}">${[['overview', 'Overview'], ['sessions', 'Sessions'], ['projects', 'Projects']].map(([k, l]) => `<button type="button" class="${k === tab ? 'on' : ''}" ${k === tab ? 'aria-current="true"' : ''} data-act="pane-tab" data-v="${k}" data-testid="pane-tab-${k}">${l}</button>`).join('')}<a href="${page}&tab=settings" data-testid="pane-tab-settings">Settings${icOpen}</a></nav>`;
  let body;
  if (tab !== 'overview') body = `<div class="pane-tab" data-testid="pane-tabbody">${d ? (tab === 'sessions' ? tabSessions(d, pcs) : tabProjects(d)) : `<div class="pane-sec"><p class="pane-note">${pa.busy ? 'Reading…' : 'Could not be read.'}</p></div>`}</div>`;
  else {
    // every limit window as a block meter: what is left (or used, by the setting) and when it resets
    const win = (meter, note, title = '') => `<div class="pn-win" ${title ? `title="${esc(title)}"` : ''}>${meter}<span class="small muted">${esc(note)}</span></div>`;
    const wins = a.windows.length ? orderedWindows(a).map((w) => win(blockMeter({ label: w.kind === '5h' ? '5-hour' : w.label, left: w.left, text: used ? `${w.used}%<small> used</small>` : '' }), resetLine(w, now), w.label)).join('')
      : a.cap ? win(blockMeter({ label: 'Daily cap', left: capLeft(a), text: used ? `${100 - capLeft(a)}%<small> used</small>` : '' }), `${money(a.cap.limitUsd - a.cap.spentUsd)} left of ${money(a.cap.limitUsd)}, resets in ${fmtDuration(a.cap.resetMs)}`)
      : a.needsLogin ? ['5-hour', 'Week'].map((l) => win(blockMeter({ label: l, left: null }), 'Log in to read it')).join('')
      : win(blockMeter({ label: 'Limits', state: a.kind !== 'subscription' ? 'paid' : a.noPlan ? 'none' : 'unread' }), noLimits(a)[1]);
    const latest = d && d.sessions[0], recent = d ? d.sessions.slice(0, 3) : [];
    const mini = (s) => `<a class="pane-mini" href="#session?profile=${encodeURIComponent(s.profile)}&id=${encodeURIComponent(s.id)}" data-key="ps-${esc(s.id)}"><i class="dot ${s.open ? 'live' : s.failed ? 'bad' : ''}"></i><div><b class="trunc">${esc(s.title || 'Untitled session')}</b><div class="small muted trunc">${esc([s.project_name || (s.cwd || '').split(/[\\/]/).pop(), syncOn(pcs) && s.device ? s.device_name || nameOf(pcs, s.device) : '', fmt(s.tokens) + ' tokens', s.failed ? s.failed + ' failed' : ''].filter(Boolean).join(' · '))}</div></div><span class="small ${s.open ? 'acT strong' : 'muted'}">${s.open ? 'live · ' + esc(dur(now - s.started_at)) : esc(when(s.last_active_at))}</span></a>`;
    body = `<div class="pane-sec"><div class="pane-sub"><span>Limits, % ${used ? 'used' : 'left'}</span><span title="${a.readAt ? esc(new Date(a.readAt).toLocaleString()) : ''}">read ${agoText(a.readAt, now)}</span></div><div class="pn-limits" data-testid="pane-limits">${wins}</div></div>
      ${runway(a, now)}${sharingSec(a)}
      <div class="pane-sec"><div class="pane-sub"><span>${au.days ? `Last ${au.days} days` : 'All time'}</span>${latest && !latest.open ? `<span>last session ${esc(when(latest.last_active_at))}</span>` : ''}</div>
        <div class="pane-tiles"><div class="pane-tile"><b>${fmtTrim(b ? b.tokens : 0)}</b><span class="label">tokens</span></div><div class="pane-tile"><b>${b && b.cost != null ? '≈ ' + usd(b.cost) : '—'}</b><span class="label">at API list prices</span></div></div></div>
      <div class="pane-sec" data-testid="pane-recent"><div class="pane-sub"><span>Recent sessions</span>${d && d.sessions.length ? '<button type="button" class="pane-more" data-act="pane-tab" data-v="sessions" data-testid="pane-all">All sessions</button>' : ''}</div>
        ${recent.map(mini).join('') || `<p class="pane-note">${d ? 'No sessions in the last 30 days.' : pa.busy ? 'Reading…' : 'Could not be read.'}</p>`}</div>
      <div class="pane-sec">${copyLine('Folder', a.folder, 'pane-folder-path')}${copyLine('CLI', (a.needsLogin ? 'hrm login ' : 'hrm run ') + a.id, 'pane-cli')}</div>`;
  }
  return [a.name, head, `<div class="pane-sec">${why ? `<div class="pane-why ${why[0]}" data-testid="pane-why"><span>${why[1]}</span></div>` : ''}<div class="pane-acts">${acts}</div></div>${tabs}${body}
    <div class="pane-sec foot"><button class="btn sm quiet neg" data-act="remove-account" data-name="${esc(a.id)}" data-main="${p.main ? 1 : ''}" data-testid="pane-remove">${p.main ? 'Hide main profile…' : 'Remove account…'}</button></div>`];
}
// a tab of the pane only changes what is shown: the pane is drawn again from what was read
action('pane-tab', (el) => { pa.tab = el.dataset.v; if (last && last.pane) patchPane(...last.pane()); });
action('pane-copy', async (el) => { await navigator.clipboard.writeText(el.dataset.text); toast('Copied'); });
action('acct-days', (el) => { au.days = +el.dataset.v; render(); });
action('usage-scope-menu', (el) => openMenu(el, scopeItems(S.cache.computers, au.scope, (v) => { au.scope = v; render(); })));
action('acct-csv', async () => {
  const to = await saveFile(`Harness Manager usage ${new Date().toISOString().slice(0, 10)}.csv`, { name: 'CSV', extensions: ['csv'] });
  if (to) attempt(() => call('usage_csv', { days: au.days, scope: au.scope, path: to }), 'Exported');
});
action('acct-tool', (el) => { acctTool = el.dataset.v; show(); });
action('acct-fold', (el) => {
  const h = el.dataset.h;
  if (folded.has(h)) folded.delete(h); else folded.add(h);
  show();
});
// ---------- account detail ----------
const STARTED_WITH = { claude: 'CLAUDE_CONFIG_DIR', codex: 'CODEX_HOME', opencode: 'XDG_CONFIG_HOME', agy: 'its own login', pi: 'PI_CODING_AGENT_DIR', omp: 'PI_CODING_AGENT_DIR', copilot: 'COPILOT_HOME', dsh: 'DSH_HOME' };
const USAGE_PAGES = { codex: 'https://chatgpt.com/settings/usage', claude: 'https://claude.ai/settings/usage' };
const quotaHandoffs = new Map();

function quotaDetails(a, now, installed) {
  const q = a.p.quota || {}, c = q.credits, r = q.unused_reset, codex = a.tool === 'codex';
  // a DeepSeek API key's prepaid balance, read from DeepSeek with the saved key (Refresh limits reads it now)
  if (a.tool === 'dsh' && a.kind === 'api_key') {
    const bal = !c ? 'Not read yet' : c.balance == null ? 'Not reported' : `${c.balance.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })} ${c.currency || ''}`.trim() + (c.has_credits === false ? ' · too low for calls' : '');
    const at = c && c.fetched_at;
    return `<div class="quota-details" data-testid="quota-details"><dl class="facts-grid"><dt>Prepaid balance</dt><dd data-testid="dsh-balance">${esc(bal)}<small class="muted" ${at ? `title="${esc(new Date(at).toLocaleString())}"` : ''}>DeepSeek${at ? ' · ' + agoText(at, now) : ''}${at && !freshCredits(c, now) ? ' · Stale' : ''}</small></dd></dl></div>`;
  }
  if (a.kind !== 'subscription' || !USAGE_PAGES[a.tool] || (a.needsLogin && !a.measured && !c && !r)) return '';
  const read = (source, at, stale = false) => `<small class="muted" ${at ? `title="${esc(new Date(at).toLocaleString())}"` : ''}>${esc(source || 'No matching reading')}${at ? ' · ' + agoText(at, now) : ''}${stale ? ' · Stale' : ''}</small>`;
  const usageRead = c ? read(quotaSource(c.source), c.fetched_at, !freshCredits(c, now))
    : q.source === 'elsewhere' ? read('', null) : read(quotaSource(q.source), a.readAt);
  const resetRead = r ? read('Claude reset cache', r.checked_at, !freshReset(r, now)) : usageRead;
  const reset = !r ? 'Not reported' : r.holds_unused_reset ? 'Unused reset reported' : 'No unused reset at check';
  const facts = [
    [codex ? 'Banked resets' : 'Saved resets', reset, resetRead],
    ['Grant expiry', 'Unknown', resetRead],
    ['Usage credits', creditText(c), usageRead],
    ...(!codex ? [['Prepaid balance', 'Not reported', usageRead]] : []),
  ];
  const since = quotaHandoffs.get(a.id);
  if (since && Math.max(a.readAt || 0, c?.fetched_at || 0, r?.checked_at || 0) > since.at) quotaHandoffs.delete(a.id);
  const waiting = quotaHandoffs.get(a.id);
  const button = (action, text, extra = '') => `<button class="btn sm${action === 'terminal' ? ' primary' : ''}" data-act="quota-handoff" data-kind="${action}" data-name="${esc(a.id)}" data-tool="${a.tool}" data-label="${esc(a.name)}" data-workspace="${esc([a.email, a.p.identity.org].filter(Boolean).join(' · '))}" data-testid="quota-${action}" ${extra}>${text}</button>`;
  const terminal = a.needsLogin ? 'Log in to open Codex' : !installed ? 'Codex is not installed on this computer' : '';
  return `<div class="quota-details" data-testid="quota-details">
    <dl class="facts-grid">${facts.map(([label, value, source]) => `<dt>${label}</dt><dd>${esc(value)}${source}</dd>`).join('')}</dl>
    <div class="row-actions quota-actions">
      ${codex ? button('terminal', 'Open Codex /usage', terminal ? `disabled title="${esc(terminal)}"` : 'title="Enter /usage in the Codex terminal"') : ''}
      ${button('usage', 'Open Usage page ↗')}${codex ? button('paid-reset', 'Review paid reset ↗') : ''}
      ${button('credits', codex ? 'Manage credits ↗' : 'Manage usage credits ↗')}
    </div>
    <div class="muted small">${codex ? 'Paid resets and usage credits can cost money. Confirm any charges with OpenAI.' : 'Usage credits can cost money. Confirm any charges with Anthropic.'}</div>
    <div role="status" class="muted small" data-testid="quota-handoff-status" ${waiting ? '' : 'hidden'}>${waiting?.terminal ? 'Enter /usage in Codex. ' : ''}Waiting for a newer reading.</div>
  </div>`;
}

action('quota-handoff', async (el) => {
  const { kind, tool, name, label, workspace } = el.dataset;
  const terminal = kind === 'terminal', vendor = tool === 'codex' ? 'OpenAI' : 'Anthropic';
  if (!terminal) {
    const cost = kind === 'paid-reset' ? 'An instant reset costs money if offered.' : kind === 'credits' ? 'Buying or using credits can cost money.' : '';
    const identity = workspace ? ` (${esc(workspace)})` : '';
    if (!await confirmDialog(el.textContent.trim(), `Check that ${vendor} Usage shows <b>${esc(label)}</b>${identity} and the intended workspace. ${cost ? cost + ' Confirm any charges with ' + vendor + '.' : ''}`, 'Open Usage page', false)) return;
  }
  const at = Date.now();
  const opened = await attempt(() => terminal ? call('start', { name }) : call('open_url', { url: USAGE_PAGES[tool] }));
  if (opened) {
    quotaHandoffs.set(name, { at, terminal });
    render(true);
  }
});

const sessionLine = (s, pcs) => `<div class="account-session" data-key="s-${esc(s.id)}" data-testid="session-${esc(s.id)}"><div><b><i class="session-dot ${s.open ? 'live' : s.failed ? 'bad' : ''}" ${s.failed ? `title="${s.failed} failed ${s.failed === 1 ? 'command' : 'commands'}"` : ''}></i>${esc(s.title || 'Untitled session')}</b><div class="session-meta"><span>${esc(s.project_name || (s.cwd || '').split(/[\\/]/).pop() || '')}</span>${syncOn(pcs) && s.device ? `<span>${esc(s.device_name || nameOf(pcs, s.device))}</span>` : ''}<span class="when ${s.open ? 'live' : ''}">${s.open ? 'live' : esc(when(s.last_active_at))}</span>${s.archived ? '<span class="plan-pill">archived</span>' : ''}</div></div>
  ${s.open ? `<button class="btn-follow" data-act="open-session" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}">Follow</button>` : `<button class="filter-chip" data-act="open-session" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}">Open</button>`}</div>`;

/** The Sessions and Projects tabs of an account, from its `detail`: the account's page and the Accounts pane draw the same. */
const tabSessions = (d, pcs) => `<section class="panel-card"><h2 class="panel-title">Sessions · ${d.sessions.length}</h2>${d.sessions.map((s) => sessionLine(s, pcs)).join('') || '<span class="muted">No sessions in the last 30 days.</span>'}</section>`;
const tabProjects = (d) => `<section class="panel-card"><h2 class="panel-title">Projects · 7 days</h2>${d.projects.length ? `<table class="replies-table"><thead><tr><th>Project</th><th>Key</th><th class="num">Tokens</th></tr></thead><tbody>${d.projects.map(([k, n, t]) => `<tr><td><a class="filter-chip" href="#sessions?project=${encodeURIComponent(k)}">${esc(n)}</a></td><td class="mono muted">${esc(k)}</td><td class="num">${fmt(t)}</td></tr>`).join('')}</tbody></table>` : '<span class="muted">No usage this week.</span>'}</section>`;

view('account', async (sheet, params) => {
  const name = params.name, tab = params.tab || 'overview';
  const d = await call('detail', { name });
  const p = d.view, now = Date.now(), x = await call('limits_extra').catch(() => ({})), pcs = S.cache.computers;
  const a = acctView(p, x, now, pcs), used = showUsed();
  sheet.className = 'sheet';
  const tabs = [['overview', 'Overview'], ['sessions', 'Sessions'], ['projects', 'Projects'], ['settings', 'Settings']];
  const tool = (S.state && S.state.harnesses.find((h) => h.id === p.harness)) || { installed: true };
  const running = d.sessions.filter((s) => s.open).length;
  let body = '';
  if (tab === 'overview') {
    const [k, u] = await Promise.all([call('account_stats', { name }).catch(() => null), call('usage', { days: 30, profile: name }).catch(() => null)]);
    const models = (u && u.models) || [], topModel = models[0] ? models[0].tokens : 1, w = k ? k.week : null;
    const secs = (ms) => (ms == null ? '—' : '≈ ' + (ms / 1000).toFixed(1) + ' s');
    const week = d.sessions.filter((s) => now - s.last_active_at < 7 * 86400000);
    const stat = (title, value, note) => `<div class="account-stat"><span>${title}</span><b>${value}</b><span>${note}</span></div>`;
    // the bars mean % left like every other bar of the app; the dashed mark is ≈ what is left at the reset
    const lim = (t) => {
      const pct = used ? t.used : t.left, at = t.forecastAtReset != null ? (used ? t.forecastAtReset : 100 - t.forecastAtReset) : null;
      const reset = !t.resetsAt ? 'no window open' : !t.open ? 'window has reset' : 'resets ' + (t.resetMs < 86400000 ? 'in ' + fmtDuration(t.resetMs) : fmtAbsoluteReset(t.resetsAt, now));
      const note = t.outAt ? ['≈ Runs out ' + fmtAbsoluteReset(t.outAt, now) + ' at this pace.', 'warn'] : t.forecastAtReset != null ? ['≈ Lasts until the reset at this pace.', ''] : t.left >= 60 ? ['Plenty left.', ''] : null;
      const hint = resetHint(a, t, now);
      // the block meter of the roster, with the reset beside it; what the dashed mark of the old bar said (the level at the reset) is in the note
      const then = at != null && !t.outAt ? `≈ ${at}% ${used ? 'used' : 'left'} at the reset.` : '';
      return `<div class="account-limit" data-key="w-${esc(t.id)}" data-testid="limit-${esc(t.kind)}">${blockMeter({ label: t.label, left: t.left, text: t.left === 0 ? 'Used up' : used ? `${pct}%<small> used</small>` : '' })}<span class="when">${esc(reset)}</span>${note || hint || then ? `<span class="note ${note?.[1] || ''}">${esc([note?.[0], then, hint].filter(Boolean).join(' '))}</span>` : ''}</div>`;
    };
    const facts = [
      ['Login', p.kind !== 'subscription' ? (p.identity.logged_in ? 'Key saved' : '<span class="negT">No key</span>') : !p.identity.logged_in ? '<span class="negT">Not logged in</span>' : p.identity.needs_login ? '<span class="negT">Expired</span>' : '<span class="acT">Valid</span>'],
      ['Folder', `<button class="btn-secondary" data-act="open-folder" data-path="${esc(p.home)}" title="Open the folder">${esc(p.home)}</button>`],
      ['Started with', `<span class="mono">${esc(STARTED_WITH[p.harness] || '—')}</span>`],
      ...(p.harness === 'claude' && !p.main ? [['Follows main', 'CLAUDE.md, rules, skills, MCP'], ['Own', 'Login, history, usage']] : []),
      ...(p.harness === 'claude' && p.kind === 'subscription' ? [['Live limits', S.state && S.state.live_quota ? 'On (reads the saved login)' : 'Off']] : []),
      ['CLI', `<span class="mono">${esc(d.cli)}</span>`],
    ];
    const per = k ? k.per_day : [], max = Math.max(1, ...per);
    const dayLabel = (i) => new Date(k.days[i] + 'T12:00').toLocaleDateString([], { day: 'numeric', month: 'short' });
    // nothing read: the Limits card says why, with the action that fixes it, in one line across the page (no empty box beside the login)
    const unread = a.needsLogin ? [`— Not read: ${p.identity.logged_in ? 'the login has expired' : 'this account is not logged in'}.`, `<button class="btn" data-act="login" data-name="${esc(name)}" data-testid="limits-fix">Log in</button>`]
      : p.kind === 'routed' ? ['A routed account has no plan limits; a daily spend cap is the most it may spend in a day.', `<a class="btn" href="#account?name=${encodeURIComponent(name)}&tab=settings" data-testid="limits-fix">Daily spend cap…</a>`]
      : dshKey(p) && !p.base_url ? ['An API key is billed per token and has no plan limits; its prepaid balance is below.', `<button class="btn" data-act="limits-refresh" data-name="${esc(name)}" data-testid="limits-fix">Read balance</button>`]
      : p.kind !== 'subscription' ? ['An API key is billed per token and has no plan limits.', '']
      : !PLAN_TOOLS.includes(p.harness) ? [esc(p.harness_label) + ' has no plan limits to read: usage only.', '']
      : ['— Not read yet: limits show up after this account runs on this computer.', `<button class="btn" data-act="limits-refresh" data-name="${esc(name)}" data-testid="limits-fix">Refresh limits</button>`];
    body = `${resetHero(a, now, x, pcs, used)}<section class="account-stats" aria-label="Account readouts">${stat('Tokens · 7 days', w ? fmt(w.tokens) : '—', w ? Math.round(w.hit * 100) + '% read from cache' : 'Cache share not read')}${stat('At list prices', w ? money(w.cost) : '—', p.kind === 'subscription' ? 'Subscription: not billed per token' : 'Billed per token')}${stat('First reply p95', w && w.p95 != null ? secs(w.p95) : '—', w && w.replies ? `p50 ${secs(w.p50)} · ${w.replies.toLocaleString()} replies` : 'No timed replies')}${stat('Sessions · 7 days', week.length, running ? `${running} running now` : 'None running now')}${stat('Busiest project', w && w.top_project ? Math.round(w.top_project.share * 100) + '%' : '—', w && w.top_project ? esc(w.top_project.name) : 'No usage this week')}</section>
      <div class="account-columns ${a.windows.length ? '' : 'solo'}"><section class="panel-card" data-testid="limits-card">${a.windows.length ? `<div class="panel-head"><h2 class="panel-title">Limits</h2><span class="muted">${p.quota && quotaSource(p.quota.source) ? esc(quotaSource(p.quota.source)) + ' · ' : ''}read ${agoText(a.readAt, now)}</span></div>
          <div class="account-limits">${orderedWindows(a).map(lim).join('')}</div><span class="muted small">The cells fill with what is left${used ? '; the figures say what is used' : ''}. Striped: under half left. Outlined: used up.</span>` : `<div class="a-unread"><h2 class="panel-title">Limits</h2><span class="muted grow">${unread[0]}</span>${unread[1]}</div>`}${quotaDetails(a, now, tool.installed)}</section>
        <section class="panel-card"><h2 class="panel-title">Login and folder</h2><dl class="facts-grid">${facts.map(([t, v]) => `<dt>${t}</dt><dd>${v}</dd>`).join('')}</dl>${p.kind === 'subscription' && !a.needsLogin ? `<div><button class="btn-secondary" data-act="login" data-name="${esc(name)}">Log in again</button></div>` : ''}</section></div>
      <div class="account-columns"><section class="panel-card"><div class="panel-head"><h2 class="panel-title">Tokens per day · 30 days</h2><span class="muted">${k && per.some(Boolean) ? fmt(per.reduce((s, v) => s + v, 0)) + ' · ' + money(k.cost30) + ' at list prices' : '—'}</span></div>
          ${per.some(Boolean) ? `<div class="account-chart">${per.map((v, i) => `<div class="stack-col ${i === per.length - 1 ? 'today' : ''}" title="${esc(dayLabel(i))}: ${fmt(v)} tokens"><svg class="stack-bars" height="${Math.round((v / max) * 76)}" aria-hidden="true"><rect width="100%" height="100%" rx="2"/></svg><span class="stack-lbl">${i === 0 || i === 14 ? esc(dayLabel(i)) : i === per.length - 1 ? 'Today' : ''}</span></div>`).join('')}</div>` : '<span class="muted">No usage yet.</span>'}</section>
        <section class="panel-card" data-testid="account-models"><h2 class="panel-title">By model · 30 days</h2>${models.length ? `<div class="model-rows">${models.map((m) => `<div class="win-bar-line"><span class="mono trunc" title="${esc(m.key)}">${esc(m.key)}</span>${winTrack(Math.round((m.tokens / topModel) * 100))}<span>${fmt(m.tokens)}</span><span class="r">${m.cost == null ? '—' : '≈ ' + money(m.cost)}</span></div>`).join('')}</div>` : '<span class="muted">No usage yet.</span>'}</section></div>
      ${p.running.length ? `<section class="panel-card"><h2 class="panel-title">Open now</h2>${p.running.map((r) => `<div class="account-session"><div><span class="mono">${esc(r.cwd || '— Folder not read')}</span><div class="muted">PID ${r.pid}${r.started_at ? ' · since ' + hm(r.started_at) : ''}</div></div><button class="btn-secondary" data-act="show-window" data-pid="${r.pid}">Show window</button></div>`).join('')}</section>` : ''}
      <section class="panel-card"><div class="panel-head"><h2 class="panel-title">Recent sessions</h2><a class="filter-chip" href="#account?name=${encodeURIComponent(name)}&tab=sessions">All ${d.sessions.length}</a></div>${d.sessions.slice(0, 5).map((s) => sessionLine(s, pcs)).join('') || '<span class="muted">No sessions in the last 30 days.</span>'}</section>`;
  } else if (tab === 'sessions') {
    body = tabSessions(d, pcs);
  } else if (tab === 'projects') {
    body = tabProjects(d);
  } else {
    const field = (id, label, value, type = 'text', extra = '') => `<div class="form-field"><label for="${id}">${label}</label><input id="${id}" type="${type}" value="${esc(value ?? '')}" ${extra}></div>`;
    const row = (fields, act, title = 'Save', testid = '') => `<div class="settings-row">${fields}<button class="btn-secondary" data-act="${act}" data-name="${esc(name)}" ${testid ? `data-testid="${testid}"` : ''}>${title}</button></div>`;
    body = `<div class="account-settings"><section class="panel-card"><h2 class="panel-title">Profile settings</h2>${row(field('pf-label', 'Name', p.label, 'text', `placeholder="${esc(name)}" maxlength="60" data-testid="rename-input"`), 'save-label', 'Save', 'rename-save')}<span class="muted">How this account is shown. Its folder and the command line keep the id <span class="mono">${esc(name)}</span>.</span>
        ${row(field('pf-email', 'Expected email', p.expected_email || '', 'email'), 'save-email')}<span class="muted">Checked after each login, so you notice a wrong account.</span></section>
      ${p.kind === 'api_key' ? `<section class="panel-card"><h2 class="panel-title">API key</h2>${row(field('pf-key', 'New API key', '', 'password', 'placeholder="Paste a new key"'), 'save-key', 'Replace key')}<span class="muted">Kept in ${esc(keyStore())}, never in the account list.</span>${row(field('pf-url', 'Base URL', p.base_url || '') + field('pf-model', 'Model', p.model || ''), 'save-endpoint')}<span class="muted">Leave empty to use the vendor's own API and default model.</span></section>` : ''}
      ${p.kind === 'routed' ? `<section class="panel-card"><h2 class="panel-title">Daily spend cap</h2>${row(field('pf-cap', 'Cap in USD', p.daily_cap_usd ?? '', 'number', 'min="0" step="0.5" placeholder="no cap" data-testid="cap-input"'), 'save-cap', 'Save', 'cap-save')}<span class="muted">The most the router spends for this account in a day, at API list prices. At the cap it stops answering for it until midnight. Empty: no cap.</span></section>` : ''}
      ${p.kind !== 'subscription' && INTRO_TOOLS.includes(p.harness) ? `<section class="panel-card"><h2 class="panel-title">How the tool names itself</h2>${row(introFields('pf-intro', p.intro), 'save-intro', 'Save', 'intro-save')}<span class="muted">${esc(INTRO_NOTE)}</span></section>` : ''}
      ${p.harness === 'claude' && p.kind === 'subscription' ? `<section class="panel-card"><h2 class="panel-title">Remote Control</h2><span>${p.remote_control ? 'On: Claude Code starts with Remote Control.' : 'Off.'}</span><span class="muted">Adds <span class="mono">--remote-control</span> at every start, so the session can also be followed and answered in Anthropic's Claude app.</span><div><button class="btn-secondary" data-act="set-remote-control" data-name="${esc(name)}" data-on="${p.remote_control ? '' : '1'}" data-testid="remote-control">${p.remote_control ? 'Turn off' : 'Turn on'}</button></div></section>` : ''}
      ${p.harness === 'claude' && p.kind === 'subscription' ? `<section class="panel-card"><h2 class="panel-title">Claude in Chrome</h2><span>${p.chrome ? 'On: Claude Code starts with Claude in Chrome.' : 'Off.'}</span><span class="muted">Adds <span class="mono">--chrome</span> at every start, so Claude can use your browser. Needs the Claude in Chrome extension signed in to this same claude.ai account. One start can still opt out with <span class="mono">--no-chrome</span>.</span><div><button class="btn-secondary" data-act="set-chrome" data-name="${esc(name)}" data-on="${p.chrome ? '' : '1'}" data-testid="chrome">${p.chrome ? 'Turn off' : 'Turn on'}</button></div></section>` : ''}
      ${p.harness === 'claude' && !p.main ? `<section class="panel-card"><h2 class="panel-title">Shared with the main profile</h2><span>CLAUDE.md, rules, skills, plugins and MCP servers follow the main profile. Login, history and usage stay with this account.</span><div><button class="btn-secondary" data-act="sync-now">Sync now</button></div></section>` : ''}
      <section class="panel-card"><h2 class="panel-title">${p.main ? 'Hide main profile' : 'Remove account'}</h2><span class="muted">${p.main ? "Stops managing the tool's own profile. Its folder and login are never deleted." : 'Removes it from Harness Manager. Its folder stays unless you choose to delete it.'}</span><div><button class="btn-secondary negT" data-act="remove-account" data-name="${esc(name)}" data-main="${p.main ? 1 : ''}" data-testid="remove-account">${p.main ? 'Hide main profile…' : 'Remove account…'}</button></div></section></div>`;
  }
  const open = p.running.length ? `${p.running.length} ${p.running.length === 1 ? 'console' : 'consoles'} open${p.running[0].cwd ? ' in ' + esc(p.running[0].cwd.split(/[\\/]/).pop()) : ''}` : '';
  // why Start cannot work now, said on the disabled button
  const blocked = blockedWhy(a, now, tool.installed);
  // its state as the roster says it (the word with its icon), and what to expect, with today's list price for an account that pays per use
  const [tone, ico, word] = acctState(a, metricsOf([a]));
  // the account's own name with its tool's icon; under it, one line: the tool, the login, the plan, the organisation, what is open
  const facts = [`<span class="pill ${tone}" data-testid="detail-state">${icon(ico, true)}${esc(word)}</span>`, esc(p.harness_label), a.email ? esc(a.email) : '', a.plan === word ? '' : `<span class="plan-pill ${a.planTone}">${esc(a.plan)}</span>`, esc([p.identity.org, p.identity.role].filter(Boolean).join(' · ')), p.main ? 'main profile' : '', open].filter(Boolean).join(' · ');
  patch(sheet, `<div class="page-body a-account">${detailHead({ back: ['#accounts', 'Accounts'], title: `${toolIcon(p.harness, 20)}<span class="trunc">${esc(p.label)}</span>`, titleAttrs: 'data-testid="detail-name"', status: facts,
      lead: `<div class="account-avatar" aria-hidden="true">${esc(p.label.split(/[-_ ]/).filter(Boolean).slice(0, 2).map((s) => s[0].toUpperCase()).join(''))}</div>`,
      // the tonal button is the action that works in the state shown (the window's one primary is New session): Log in
      // for a login that is missing or expired (Start stays, disabled, with the reason), Start otherwise
      actions: `<button class="btn" data-act="start-in-folder" data-name="${esc(name)}">${icon('folder')}Start in a folder…</button>${a.needsLogin
        ? `<button class="btn" disabled title="${esc(blocked)}" data-testid="detail-start">Start</button><button class="btn tonal" data-act="login" data-name="${esc(name)}" data-testid="detail-login">${icon('key', true)}Log in</button>`
        : `<button class="btn ${blocked || lockOf(a) ? '' : 'tonal'}" data-act="start" data-name="${esc(name)}" ${blocked ? `disabled title="${esc(blocked)}"` : `title="${esc(usedWhy(a, now))}"`} data-testid="detail-start">${icon('play', true)}<span class="trunc">Start ${esc(p.label)}</span></button>`}<button class="btn icon" data-act="account-menu" data-name="${esc(name)}" data-home="${esc(p.home)}" data-main="${p.main ? 1 : ''}" aria-label="More actions" aria-haspopup="menu" title="More actions" data-testid="detail-menu">${icon('more')}</button>` })}
    <nav class="page-tabs" aria-label="Account tabs">${tabs.map(([k, l]) => `<a class="filter-chip ${k === tab ? 'active' : ''}" ${k === tab ? 'aria-current="page"' : ''} href="#account?name=${encodeURIComponent(name)}&tab=${k}" data-testid="tab-${k}">${l}</a>`).join('')}</nav>${body}</div>`);
});

// ---------- actions ----------
action('start', (el) => attempt(() => call('start', { name: el.dataset.name }), `Opened a terminal for ${acctName(el.dataset.name)}`));
// the tool's own flag for running without asking before each step, where it has one
const SKIP = { claude: '--dangerously-skip-permissions', codex: '--dangerously-bypass-approvals-and-sandbox' };
const startable = () => (S.state.profiles || []).filter((p) => listedTools(S.state).some((h) => h.id === p.harness) && (p.kind !== 'subscription' || p.identity.logged_in));

/** Start an account in a folder: a recent project of this account or any folder, optionally without
 * permission prompts, with extra arguments for this terminal only. */
async function startDialog(name) {
  const d = await attempt(() => call('detail', { name }));
  if (!d) return;
  const p = d.view, label = p.label;
  const recent = [...new Set(d.sessions.map((s) => s.cwd).filter(Boolean))].slice(0, 6);
  let dir = recent[0] || '';
  const others = startable().filter((x) => x.name !== name);
  openDialog(`${dlgHead('Start ' + label + ' in a folder…')}
    <div class="form-field"><label for="sd-acct">Account</label><select id="sd-acct" data-act="sd-acct"><option value="${esc(name)}" selected>${esc(label)}${p.identity.plan ? ' (' + esc(p.identity.plan) + ')' : ''}</option>${others.map((x) => `<option value="${esc(x.name)}">${esc(x.label)}${x.identity.plan ? ' (' + esc(x.identity.plan) + ')' : ''}</option>`).join('')}</select></div>
    <span class="dlg-text">Runs as <b>${esc(label)}</b>, with its own login, history and usage. Other accounts, and the consoles they have open, are not affected.</span>
    <div class="form-field"><label for="sd-recent">Folder</label><div class="field-row">${recent.length ? `<select id="sd-recent" class="mono" aria-label="Recent folders of this account">${recent.map((r) => `<option value="${esc(r)}">${esc(r)}</option>`).join('')}</select>` : ''}<button class="btn-secondary" id="sd-choose">Choose folder…</button></div><span class="mono muted" id="sd-dir" data-testid="sd-dir">${esc(dir || 'No folder chosen')}</span></div>
    ${SKIP[p.harness] ? `<label class="check-row"><input type="checkbox" id="sd-skip" data-testid="sd-skip"><span>Skip permission prompts (<code class="mono">${SKIP[p.harness]}</code>)</span></label><span class="muted">${esc(p.harness_label)} then runs commands and edits files without asking first. Only for folders you trust.</span>` : ''}
    <div class="form-field"><label for="sd-args">Extra arguments <span class="opt">(optional)</span></label><input class="mono" id="sd-args" placeholder='e.g. --model opus --append-system-prompt "Be brief"' data-testid="sd-args"><span class="muted">Added after the start command, for this terminal only. Separate with spaces; quote values that contain spaces.</span></div>
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="sd-ok" data-testid="sd-ok" ${dir ? '' : 'disabled'}>▶ Open terminal</button></span></div>`, { size: 'sm', label: 'Start in a folder' });
  const set = (v) => { dir = v; document.getElementById('sd-dir').textContent = v || 'No folder chosen'; document.getElementById('sd-ok').disabled = !v; };
  document.getElementById('sd-choose').onclick = async () => { const v = await pickFolder(); if (v) set(v); };
  const rec = document.getElementById('sd-recent'); if (rec) rec.onchange = () => set(rec.value);
  document.getElementById('sd-ok').onclick = async () => {
    const extra = (document.getElementById('sd-args').value.match(/"[^"]*"|'[^']*'|\S+/g) || []).map((a) => a.replace(/^(["'])(.*)\1$/, '$2'));
    const skip = document.getElementById('sd-skip'), who = document.getElementById('sd-acct').value;
    const args = [...(skip && skip.checked ? [SKIP[p.harness]] : []), ...extra];
    if (await attempt(() => call('start', { name: who, cwd: dir, args }), `Opened ${acctName(who)} in ${dir}`)) closeDialog();
  };
}
action('start-in-folder', (el) => startDialog(el.dataset.name));
// the ▾ beside a lane's Start: pick a folder and go, or the full dialog (recent folders, flags, arguments)
action('start-menu', (el) => openMenu(el, [
  { label: 'Choose folder…', testid: 'sm-choose', run: async () => { const dir = await pickFolder(); if (dir) attempt(() => call('start', { name: el.dataset.name, cwd: dir }), `Opened ${acctName(el.dataset.name)} in ${dir}`); } },
  { label: 'Recent folders and options…', testid: 'sm-dialog', run: () => startDialog(el.dataset.name) },
]));
action('sd-acct', (el) => { closeDialog(); startDialog(el.value); });

/** A new session in a project's folder, or in a folder picked here when no project is given, as any account
 * of any tool; the project's latest account comes first. */
function newInProject(dir, project, preferred) {
  const ps = startable();
  let name = (ps.find((p) => p.name === preferred) || ps[0] || {}).name;
  openDialog(`${dlgHead(project ? 'New session in ' + project : 'New session')}
    <div class="form-field"><label>Folder</label><div class="field-row"><span class="mono" id="np-dir" data-testid="np-dir">${esc(dir || 'No folder chosen')}</span>${project ? '' : `<button class="btn-secondary" id="np-choose" data-testid="np-choose">Choose folder…</button>`}</div></div>
    <div class="form-field"><label>Account</label>${ps.length ? `<div class="chip-group np-accts">${ps.map((p) => `<button class="filter-chip" data-name="${esc(p.name)}" data-testid="np-${esc(p.name)}">${toolIcon(p.harness, 14)} ${esc(p.label)}</button>`).join('')}</div>` : '<span class="muted">No account can start yet: add one, or log one in, on Accounts.</span>'}</div>
    <div id="np-skipw" hidden><label class="check-row"><input type="checkbox" id="np-skip" data-testid="np-skip"><span>Skip permission prompts <code class="mono" id="np-flag"></code></span></label><span class="muted">The tool then runs commands and edits files without asking first. Only for folders you trust.</span></div>
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="np-ok" data-testid="np-ok" ${name && dir ? '' : 'disabled'}>▶ Start session</button></span></div>`, { size: 'sm', label: 'New session' });
  const pick = (n) => {
    name = n;
    const flag = SKIP[ps.find((x) => x.name === n).harness];
    document.querySelectorAll('.np-accts .filter-chip').forEach((b) => { b.classList.toggle('active', b.dataset.name === n); b.setAttribute('aria-pressed', b.dataset.name === n); });
    document.getElementById('np-skipw').hidden = !flag;
    document.getElementById('np-flag').textContent = flag || '';
    document.getElementById('np-skip').checked = false;
  };
  document.querySelectorAll('.np-accts .filter-chip').forEach((b) => (b.onclick = () => pick(b.dataset.name)));
  if (name) pick(name);
  const choose = document.getElementById('np-choose');
  if (choose) choose.onclick = async () => { const v = await pickFolder(); if (!v) return; document.getElementById('np-dir').textContent = dir = v; document.getElementById('np-ok').disabled = !name; };
  document.getElementById('np-ok').onclick = async () => {
    const p = ps.find((x) => x.name === name), skip = document.getElementById('np-skip').checked;
    if (await attempt(() => call('start', { name, cwd: dir, args: skip ? [SKIP[p.harness]] : [] }), `Opened ${p.label} in ${project || dir}`)) closeDialog();
  };
}
action('project-new', (el) => newInProject(el.dataset.dir, el.dataset.name, el.dataset.profile));
action('session-new', () => newInProject('', ''));
// Projects' More options…: the same dialog, for the project's folder (projects.js cannot call into this module)
document.addEventListener('hm:new-in', (e) => newInProject(e.detail.dir, e.detail.name));
// a session that reported its state (hooks.rs): its console window, which hrm run recorded
action('show-run', async (el) => {
  const r = (S.needs || []).find((x) => x.run === el.dataset.run);
  if (!r) return toast('That session has ended.');
  const ok = await attempt(() => call('show_window', { pid: r.pid, hwnd: r.hwnd }));
  if (ok === false) toast('That session is in another window; switch to it from the taskbar.');
});
action('show-window', async (el) => { const ok = await attempt(() => call('show_window', { pid: +el.dataset.pid })); if (ok === false) toast('That console is in another window; switch to it from the taskbar.'); });
action('open-folder', (el) => attempt(() => call('open_folder', { path: el.dataset.path })));
action('open-session', (el) => go('session', { profile: el.dataset.profile, id: el.dataset.id, ...(el.dataset.device ? { device: el.dataset.device } : {}) }));
action('resume', (el) => attempt(() => call('resume', { profile: el.dataset.profile, id: el.dataset.id, cwd: el.dataset.cwd }), 'Resumed in a new terminal'));
action('sync-now', () => mutate(() => call('sync', {}), 'Accounts are in step'));
action('set-remote-control', (el) => { const on = !!el.dataset.on; mutate(() => call('set_remote_control', { name: el.dataset.name, on }), on ? 'Remote Control is on from the next start.' : 'Remote Control is off from the next start.'); });
action('set-chrome', (el) => { const on = !!el.dataset.on; mutate(() => call('set_chrome', { name: el.dataset.name, on }), on ? 'Claude in Chrome is on from the next start.' : 'Claude in Chrome is off from the next start.'); });
action('save-cap', (el) => { const v = document.getElementById('pf-cap').value.trim(); mutate(() => call('set_cap', { name: el.dataset.name, cap: v === '' ? null : +v }), 'Saved'); });
action('save-email', (el) => mutate(() => call('update', { name: el.dataset.name, email: document.getElementById('pf-email').value }), 'Saved'));
action('save-label', (el) => mutate(() => call('set_label', { name: el.dataset.name, label: document.getElementById('pf-label').value }), 'Renamed'));
action('save-key', (el) => {
  const key = document.getElementById('pf-key').value;
  if (!key.trim()) return toast('Paste the new key first', true);
  attempt(() => call('set_key', { name: el.dataset.name, key }), 'Key replaced').then(() => (document.getElementById('pf-key').value = ''));
});
action('save-intro', (el) => { const intro = introOf('pf-intro'); if (intro === undefined) return toast('Type the replacement line first.', true); mutate(() => call('update', { name: el.dataset.name, intro }), 'Saved'); });
action('save-endpoint', (el) => mutate(() => call('update', { name: el.dataset.name, base_url: document.getElementById('pf-url').value, model: document.getElementById('pf-model').value }), 'Saved'));
/** Remove an account: from the list's or the account's ⋯ menu, or its Settings tab. */
function removeAccount(name, main) {
  const shown = acctName(name);
  const body = main
    ? `Harness Manager stops managing <b>${esc(shown)}</b>. It is the tool's own profile: its folder, login and sessions are never deleted, and <i>Find tools</i> in Settings adds it back.`
    : `Harness Manager forgets <b>${esc(shown)}</b> and its saved key. Its sessions stay on disk unless you also delete its folder.`;
  openDialog(`${dlgHead((main ? 'Hide ' : 'Remove ') + shown)}<div class="dlg-text">${body}</div>${main ? '' : '<label class="check-row"><input type="checkbox" id="rm-home" data-testid="remove-home"><span>Also delete its folder</span></label>'}
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-secondary negT" id="rm-ok" data-testid="remove-confirm">${main ? 'Hide profile' : 'Remove'}</button></span></div>`, { size: 'sm', label: 'Remove account' });
  document.getElementById('rm-ok').onclick = async () => {
    const del = !main && document.getElementById('rm-home').checked;
    closeDialog();
    if (await attempt(() => call('remove', { name, delete_home: del }), `Removed ${shown}`)) { go('accounts'); changed(); }
  };
}
action('remove-account', (el) => removeAccount(el.dataset.name, el.dataset.main === '1'));
/** A one-field dialog of the ⋯ menu (Rename, Daily spend cap…): `field` is the label and the input #fd-in, `save`
 * gets what was typed; Enter saves too, and a failure is said in the dialog, which stays open. */
function fieldDialog(title, field, note, save) {
  openDialog(`${dlgHead(title)}<div class="form-field">${field}</div><span class="muted">${note}</span>
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="fd-ok" data-testid="fd-ok">Save</button></span></div>`, { size: 'sm', label: title });
  const input = document.getElementById('fd-in');
  const ok = async () => { if ((await attempt(() => save(input.value.trim()), 'Saved')) !== undefined) { closeDialog(); changed(); } };
  document.getElementById('fd-ok').onclick = ok;
  input.onkeydown = (e) => { if (e.key === 'Enter') ok(); };
  input.select();
}
async function refreshNow() {
  const r = await attempt(() => call('refresh', { live: S.state && S.state.live_quota }));
  if (r) { toast(refreshText(r)); changed(); }
}
/** The tools whose subscription limits the core reads on request (hrm_core::service::quota_live): Claude from
 * Anthropic with the login Claude Code saved, Antigravity from its own program. */
const LIVE_TOOLS = ['claude', 'agy'];
/** One account's limits, now: read live where the core can ask for them; another tool's from what the tool wrote,
 * which is what the top bar's refresh reads (for every account). */
const dshKey = (p) => p.harness === 'dsh' && p.kind === 'api_key';
const refreshLimits = (p) => (dshKey(p) ? mutate(() => call('quota_live', { name: p.name }), 'Balance read')
  : LIVE_TOOLS.includes(p.harness) && p.kind === 'subscription' ? mutate(() => call('quota_live', { name: p.name }), 'Limits read') : refreshNow());
const mi = (ico, label) => icon(ico, true) + esc(label);
/** The ⋯ of an account, on its row and on its page: every action besides the row's one button, Remove… last. */
action('account-menu', (el) => {
  const name = el.dataset.name, p = (S.state.profiles || []).find((x) => x.name === name) || { identity: {} };
  const sub = p.kind === 'subscription', needsLogin = sub && (p.identity.needs_login || !p.identity.logged_in);
  openMenu(el, [
    { html: mi('folder', 'Start in a folder…'), testid: 'am-folder', run: () => startDialog(name) },
    ...(sub && !needsLogin && PLAN_TOOLS.includes(p.harness) ? [{ html: mi('refresh', 'Refresh limits'), testid: 'am-refresh', run: () => refreshLimits(p) }] : []),
    ...(dshKey(p) && !p.base_url ? [{ html: mi('refresh', 'Read balance'), testid: 'am-balance', run: () => refreshLimits(p) }] : []),
    { html: mi('tag', 'Rename'), testid: 'am-rename', run: () => fieldDialog('Rename ' + (p.label || name), `<label for="fd-in">Name</label><input id="fd-in" value="${esc(p.label || '')}" placeholder="${esc(name)}" maxlength="60" data-testid="fd-in">`,
      `How this account is shown. Its folder and the command line keep the id <span class="mono">${esc(name)}</span>.`, (v) => call('set_label', { name, label: v })) },
    { html: mi('settings', 'Edit'), testid: 'am-edit', run: () => go('account', { name, tab: 'settings' }) },
    ...(syncHere() ? [{ html: mi('refresh', shareOf(name).shared ? 'Stop sharing with my other computers' : 'Share with my other computers'), testid: 'am-share', run: () => setShared(name, !shareOf(name).shared) }] : []),
    { html: mi('folder', 'Open folder'), testid: 'am-open', run: () => call('open_folder', { path: el.dataset.home }) },
    ...(sub && !needsLogin ? [{ html: mi('key', 'Log in again'), testid: 'am-login', run: () => startLogin(name) }] : []),
    ...(p.kind === 'routed' ? [{ html: mi('coin', 'Daily spend cap…'), testid: 'am-cap', run: () => fieldDialog('Daily spend cap of ' + (p.label || name), `<label for="fd-in">Cap in USD</label><input id="fd-in" type="number" min="0" step="0.5" value="${esc(p.daily_cap_usd ?? '')}" placeholder="no cap" data-testid="fd-in">`,
      'The most the router spends for this account in a day, at API list prices. At the cap it stops answering for it until midnight. Empty: no cap.', (v) => call('set_cap', { name, cap: v === '' ? null : +v })) }] : []),
    ...(p.harness === 'claude' && !p.main ? [{ html: mi('undo', 'Sync from the main profile'), testid: 'am-sync', run: () => mutate(() => call('sync', {}), 'Accounts are in step') }] : []),
    ...((p.running || []).length ? [{ html: mi('terminal', 'Show console window'), testid: 'am-window', run: () => call('show_window', { pid: p.running[0].pid }) }] : []),
    { html: mi('x', p.main ? 'Hide main profile…' : 'Remove…'), danger: true, testid: 'am-remove', run: () => removeAccount(name, el.dataset.main === '1') },
  ]);
  // as drawn: 30 px items, a line before Remove…, the menu's right edge under the button's (pages-accounts.css)
  const m = document.querySelector('.menu'), r = rectOf(el);
  m.classList.add('acct-menu');
  m.style.left = Math.max(8, r.right - m.offsetWidth) + 'px';
  const [, H] = windowSize();
  m.style.top = (r.bottom + 4 + m.offsetHeight > H - 8 ? Math.max(8, r.top - 4 - m.offsetHeight) : r.bottom + 4) + 'px';
});
action('login', (el) => startLogin(el.dataset.name));
// a new dialog starts from a Claude Code subscription, not from the last one's choices
action('add-account', () => { add.harness = 'claude'; add.kind = 'subscription'; addDialog(); });
action('add-account-for', (el) => { add.harness = el.dataset.h; add.kind = 'subscription'; addDialog(); });
action('limits-refresh', (el) => refreshLimits((S.state.profiles || []).find((x) => x.name === el.dataset.name) || {}));
action('refresh-now', refreshNow);

// ---------- add account ----------
const add = { harness: 'claude', kind: 'subscription' };
const PREFIX = { claude: '.claude-', codex: '.codex-', opencode: '.opencode-', agy: '.agy-', pi: '.pi-', omp: '.omp-', copilot: '.copilot-', dsh: '.dsh-' };
// The line a tool names itself with: null keeps the tool's own, '' removes it, a text replaces it (Claude Code and Codex, through the router).
const INTRO_TOOLS = ['claude', 'codex'];
const introFields = (id, intro, mode = intro == null ? 'keep' : intro === '' ? 'remove' : 'replace') => { return `<div class="form-field"><label for="${id}-mode">Opening line</label><select id="${id}-mode" data-testid="${id}-mode">${[['keep', "The tool's own"], ['remove', 'Removed'], ['replace', 'Replaced with']].map(([k, l]) => `<option value="${k}" ${k === mode ? 'selected' : ''}>${l}</option>`).join('')}</select></div><div class="form-field"><label for="${id}">Replacement</label><input id="${id}" value="${esc(intro || '')}" placeholder="You are a coding assistant." data-testid="${id}"></div>`; };
// undefined: "Replaced with" and nothing typed
const introOf = (id) => { const m = document.getElementById(id + '-mode'), t = (document.getElementById(id)?.value || '').trim(); return !m || m.value === 'keep' ? null : m.value === 'remove' ? '' : t || undefined; };
const INTRO_NOTE = `Claude Code and Codex open every request with a line that names them ("You are Claude Code, …"). Removed or replaced, the tool's own ids leave the request too: the billing line, the device and session ids. The request then goes through the local router.`;

const KIND_TEXT = { subscription: { claude: 'Pro, Max, Team or Enterprise. You sign in in the browser.', codex: 'ChatGPT Plus, Pro or Team. You sign in in the browser.', opencode: 'OpenCode signs in to its providers in a terminal.', agy: 'Google sign-in. Antigravity keeps one login at a time; Start swaps it.', pi: 'Pi signs in to a provider with /login inside the tool.', omp: 'Oh My Pi signs in to a provider with /login inside the tool.', copilot: 'A GitHub account with Copilot. You sign in in the browser.', dsh: 'DeepSeek Harness keeps its own model keys: add them in its Settings › Models, which Start opens.' }, api_key: 'Pay per use. The key is kept in {store}.', routed: 'Sent through the local router to a route of providers.' };
const supports = (h) => [['subscription', 'Subscription', true], ['api_key', 'API key', !!h.caps.api_key], ['routed', 'Routed', !!h.caps.routable]];

function addDialog() {
  const hs = shownTools(S.state), h = hs.find((x) => x.id === add.harness) || hs[0];
  const kinds = supports(h);
  if (!kinds.find((k) => k[0] === add.kind && k[2])) add.kind = 'subscription';
  const keep = (id) => { const e = document.getElementById(id); return e ? e.value : ''; };
  const v = { name: keep('ad-name'), email: keep('ad-email'), key: keep('ad-key'), url: keep('ad-url'), model: keep('ad-model'), route: keep('ad-route') };
  const routes = S.state.routes || [], prefix = PREFIX[h.id] || '.' + h.id + '-';
  const cliOf = (v) => `hrm add ${v.name || '<name>'}${h.id !== 'claude' ? ' --harness ' + h.id : ''}${add.kind === 'api_key' ? ' --api-key' : ''}${add.kind === 'routed' ? ' --route ' + (v.route || '<route>') : ''}${v.email ? ' --email ' + v.email : ''}`;
  const version = (id) => (S.appVersions || {})[id];
  openDialog(`${dlgHead('Add account')}
    <div class="form-field"><label>Tool</label><div class="tool-pick-grid" role="group" aria-label="Tool">${hs.map((t) => `<button type="button" class="tool-pick-card ${t.id === h.id ? 'active' : ''}" aria-pressed="${t.id === h.id}" data-act="add-tool" data-h="${t.id}" data-testid="add-tool-${t.id}"><div class="tool-pick-head"><span class="tool-pick-name">${toolIcon(t.id, 14)} ${esc(t.label)}</span><span class="plan-pill">${t.installed ? (version(t.id) ? 'v' + esc(version(t.id)) : 'Installed') : 'Prepare'}</span></div><div class="tool-pick-sup">Supports: <b>${supports(t).filter((k) => k[2]).map((k) => k[1]).join(' · ')}</b></div></button>`).join('')}</div></div>
    <div class="form-field"><label>Account kind for ${esc(h.label)}</label><div class="kind-pick-grid" role="group" aria-label="Account kind">${kinds.map(([k, l, ok]) => `<button type="button" class="kind-pick-card ${k === add.kind ? 'active' : ''} ${ok ? '' : 'disabled'}" aria-pressed="${k === add.kind}" data-act="add-kind" data-kind="${k}" ${ok ? '' : 'disabled'} data-testid="kind-${k}"><div class="kind-pick-head"><b>${l}</b><span class="plan-pill ${ok ? 'ac' : 'neg'}">${ok ? 'Supported ✓' : 'Unsupported'}</span></div><div class="tool-pick-sup">${ok ? esc(k === 'subscription' ? KIND_TEXT.subscription[h.id] || 'Sign in with the tool.' : KIND_TEXT[k].replace('{store}', esc(keyStore()))) : `${esc(h.label)} takes ${k === 'api_key' ? 'no API key' : 'no route'}.`}</div></button>`).join('')}</div></div>
    <div class="form-2col"><div class="form-field"><label for="ad-name">Name <span class="opt">(creates folder <span class="mono folder-preview" id="ad-folder">~\\${esc(prefix)}${esc(v.name || '<name>')}</span>)</span></label><input id="ad-name" value="${esc(v.name)}" placeholder="work-design" data-testid="add-name"></div>
      ${add.kind === 'subscription' ? `<div class="form-field"><label for="ad-email">Expected email <span class="opt">(optional · checked after sign-in)</span></label><input id="ad-email" type="email" value="${esc(v.email)}" placeholder="you@company.com" data-testid="add-email"></div>` : add.kind === 'api_key' ? `<div class="form-field"><label for="ad-key">API key</label><input id="ad-key" type="password" value="${esc(v.key)}" placeholder="sk-…" data-testid="add-key"></div>`
        : `<div class="form-field"><label for="ad-route">Route</label>${routes.length ? `<select id="ad-route" data-testid="add-route">${routes.map((r) => `<option ${r.id === v.route ? 'selected' : ''}>${esc(r.id)}</option>`).join('')}</select>` : '<span class="muted">No routes yet. Add a provider and a route under <a href="#library?tab=routes" data-testid="add-route-link">API keys &amp; routing</a>.</span>'}</div>`}</div>
    ${add.kind !== 'subscription' ? `<div class="form-2col">${add.kind === 'api_key' ? `<div class="form-field"><label for="ad-url">Endpoint <span class="opt">(optional)</span></label><input id="ad-url" value="${esc(v.url)}" placeholder="The vendor's own API when empty"></div>` : ''}<div class="form-field"><label for="ad-model">Model <span class="opt">(optional)</span></label><input id="ad-model" value="${esc(v.model)}" placeholder="${add.kind === 'routed' ? 'e.g. hm-openrouter--z-ai/glm-5' : 'The vendor default when empty'}"></div></div>${INTRO_TOOLS.includes(h.id) ? `<div class="form-2col" title="${esc(INTRO_NOTE)}">${introFields('ad-intro', keep('ad-intro'), keep('ad-intro-mode') || 'keep')}</div>` : ''}` : ''}
    ${h.id === 'claude' && add.kind === 'subscription' ? `<div class="sync-facts-grid"><div><b class="ac">Kept in sync from the main profile</b><span>CLAUDE.md, rules, skills, plugins and MCP servers</span></div><div><b>Its own</b><span>Login, history and usage, so each account's numbers stay separate</span></div></div>` : ''}
    <div class="cli-box"><span class="lbl">CLI equivalent</span><code class="mono clibox" id="ad-cli" data-testid="add-cli">${esc(cliOf(v))}</code></div>
    <div class="modal-foot"><span><span class="kbd">Tab</span> next field · <span class="kbd">Esc</span> cancel</span><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="ad-create" data-testid="add-create">${add.kind === 'subscription' ? 'Create and log in' : 'Create'}</button></span></div>`, { label: 'Add account' });
  const card = document.querySelector('.modal-card');
  card.addEventListener('input', () => {
    document.getElementById('ad-folder').textContent = '~\\' + prefix + (keep('ad-name') || '<name>');
    document.getElementById('ad-cli').textContent = cliOf({ name: keep('ad-name'), email: keep('ad-email'), route: keep('ad-route') });
  });
  document.getElementById('ad-name').focus();
  // validation stays inside the dialog, in its own strip; the page's notice bar is not for this
  const fail = (msg, id) => { card.querySelector('.notice-bar')?.remove(); card.querySelector('.modal-head').insertAdjacentHTML('afterend', `<div class="notice-bar warn" role="alert">${esc(msg)}</div>`); document.getElementById(id).focus(); };
  document.getElementById('ad-create').onclick = async () => {
    const name = document.getElementById('ad-name').value.trim();
    if (!/^[a-z0-9_-]+$/i.test(name)) return fail('Use a name of letters, numbers, hyphens or underscores.', 'ad-name');
    if (add.kind === 'api_key' && !keep('ad-key').trim()) return fail('Paste the API key first.', 'ad-key');
    const intro = add.kind === 'subscription' ? null : introOf('ad-intro');
    if (intro === undefined) return fail('Type the replacement line first.', 'ad-intro');
    const req = { name, harness: add.harness, kind: add.kind, email: keep('ad-email') || null, api_key: keep('ad-key') || null, base_url: keep('ad-url') || null, model: keep('ad-model') || null, route: keep('ad-route') || null, intro };
    const created = await attempt(() => call('add', req));
    if (!created) return;
    closeDialog();
    await changed();
    if (add.kind !== 'subscription') return toast(`Added ${req.name}`);
    startLogin(req.name);
  };
}
action('add-tool', (el) => { add.harness = el.dataset.h; addDialog(); });
action('add-kind', (el) => { if (!el.disabled) { add.kind = el.dataset.kind; addDialog(); } });

/** Sign in: Claude in the dialog (link plus pasted code); other tools in a terminal window. */
async function startLogin(name) {
  const p = (S.state.profiles || []).find((x) => x.name === name) || { harness: add.harness };
  if (p.harness !== 'claude') {
    if (!(await attempt(() => call('login_terminal', { name })))) return;
    // the dialog watches the account's login every 2 s and says when the terminal's sign-in has landed
    const before = JSON.stringify(p.identity || null);
    const body = (msg, ok) => `${dlgHead('Sign in ' + acctName(name))}<div class="dlg-text ${ok ? 'ok' : ''}" data-testid="login-status">${msg}</div>
      <div class="modal-foot"><span class="acts"><button class="${ok ? 'btn-primary' : 'btn-secondary'}" data-act="login-done" data-testid="login-done">${ok ? 'Done' : 'Close'}</button></span></div>`;
    let timer;
    openDialog(body('A terminal window opened with the sign-in. Finish it there; this dialog follows along.', false), { onClose: () => clearInterval(timer), size: 'sm', label: 'Sign in' });
    timer = setInterval(async () => {
      const st = await call('state').catch(() => null);
      const now = st && st.profiles.find((x) => x.name === name);
      if (!now || JSON.stringify(now.identity) === before || !now.identity.logged_in) return;
      clearInterval(timer);
      st.first_run ||= S.state.first_run; // this read is not the loader's: the first-run report stays
      S.state = st;
      const dlg = document.querySelector('.modal-card');
      if (dlg) dlg.innerHTML = body(`Signed in${now.identity.email ? ' as ' + esc(now.identity.email) : ''}.`, true);
    }, 2000);
    return;
  }
  const flow = await attempt(() => call('login_start', { name }));
  if (!flow) return;
  let timer, drawn;
  const draw = (st) => {
    const dlg = document.querySelector('.modal-card');
    if (!dlg) return;
    // the poll answers every second: the dialog is built again only when what it shows has changed
    const now = JSON.stringify([st.state, st.message, st.url, st.email_mismatch]);
    if (now === drawn) return;
    drawn = now;
    dlg.innerHTML = `${dlgHead('Sign in ' + acctName(name))}
      <div class="notice-bar ${st.state === 'failed' || (st.state === 'done' && st.email_mismatch) ? 'warn' : ''}" role="status" data-testid="login-status">${esc(st.message)}</div>
      ${st.url && st.state === 'waiting' ? `<div class="form-field"><label>Link</label><div><button class="btn-secondary" id="lg-open">Open the sign-in page</button></div><span class="url mono">${esc(st.url)}</span></div>
        <div class="form-field"><label for="lg-code">Code or callback URL</label><div class="field-row"><input id="lg-code" placeholder="Paste the code or callback URL" data-testid="login-code"><button class="btn-secondary" id="lg-send" data-testid="login-send">Send</button></div></div>` : ''}
      <div class="modal-foot"><span class="acts">${st.state === 'waiting' ? `<button class="btn-secondary" id="lg-cancel">Cancel sign-in</button>` : `<button class="btn-primary" data-act="login-done" data-testid="login-done">Done</button>`}</span></div>`;
    const o = document.getElementById('lg-open');
    if (o) o.onclick = () => call('open_url', { url: st.url });
    const send = document.getElementById('lg-send');
    if (send) send.onclick = () => attempt(() => call('login_submit', { id: flow.id, code: document.getElementById('lg-code').value }), 'Code sent');
    const c = document.getElementById('lg-cancel');
    if (c) c.onclick = () => closeDialog();
    // a redraw takes the focused button away with it: the focus stays in the dialog (on Done once it is there)
    if (!dlg.contains(document.activeElement)) (dlg.querySelector('#lg-code, [data-act=login-done], #lg-cancel') || dlg).focus({ preventScroll: true });
  };
  // closed in any way (Cancel, X, Escape, outside click, Done): stop the sign-in process and forget the flow
  let closed = false;
  openDialog('', { onClose: () => { closed = true; clearInterval(timer); call('login_cancel', { id: flow.id }).catch(() => {}); }, size: 'sm', label: 'Sign in' });
  draw(flow);
  document.getElementById('lg-code')?.focus();
  timer = setInterval(async () => {
    try {
      const st = await call('login_poll', { id: flow.id });
      if (closed) return;
      if (st.state !== 'waiting') clearInterval(timer);
      const typing = document.activeElement && document.activeElement.id === 'lg-code';
      if (!typing || st.state !== 'waiting') draw(st);
    } catch (e) {
      clearInterval(timer);
      if (!closed) draw({ state: 'failed', message: 'Could not check the sign-in: ' + String(e).replace(/^Error: /, '') });
    }
  }, 1000);
}
action('login-done', () => { closeDialog(); changed(); });

// ---------- account sync (sync/accounts.rs): which accounts this computer shares, and the ones others offer ----------
// The owner picks the accounts to share; another computer is offered them and brings the ones it wants. Logins and keys
// never travel with an account: a brought account starts "not logged in here" and joins the Log in to each queue.
const syncInfo = () => (S.state && S.state.account_sync) || null;
/** Whether this computer syncs with another at all: only then are sharing and bringing said anywhere. */
const syncHere = () => { const c = S.cache.computers; return !!syncInfo() && !!c && (c.mode !== 'off' || (c.peers || []).length > 0); };
const shareOf = (name) => ((syncInfo() || {}).accounts || {})[name] || { shared: false, from: null, elsewhere: [] };
/** On a row: where the account came from, and that it is shared. */
function syncMarks(a) {
  if (!syncHere()) return '';
  const x = shareOf(a.id);
  return `${x.from ? `<span class="a-from" title="Brought from ${esc(x.from.name)}" data-testid="from-${esc(a.id)}">${icon('monitor', true)}${esc(x.from.name)}</span>` : ''}${x.shared ? `<span class="a-shared" title="Shared with your other computers" data-testid="shared-${esc(a.id)}">${icon('refresh', true)}<span class="b-sr">Shared</span></span>` : ''}`;
}
async function setShared(name, on) { if (await mutate(() => call('account_share', { name, on }), on ? 'Shared. Your other computers can bring it.' : 'No longer shared.')) render(); }
action('acct-share', (el) => setShared(el.dataset.name, el.checked));
/** In the pane: the account on each of your computers (logged in there or not), and its Shared switch. */
function sharingSec(a) {
  if (!syncHere()) return '';
  const x = shareOf(a.id), rows = (x.elsewhere || []).map((e) => `<div class="pane-pc" data-testid="pc-login-${esc(e.name)}">${icon('monitor', true)}<span class="grow">${esc(e.name)}</span><span class="${e.logged_in ? 'ok' : 'muted'}">${e.logged_in ? 'logged in' + (e.plan ? ' · ' + esc(e.plan) : '') : 'not logged in'}</span></div>`).join('');
  return `<div class="pane-sec" data-testid="pane-sharing"><div class="pane-sub"><span>On your computers</span><label class="sw" title="Share with my other computers"><input type="checkbox" role="switch" aria-label="Share ${esc(a.name)} with my other computers" data-act="acct-share" data-name="${esc(a.id)}" ${x.shared ? 'checked' : ''} data-testid="share-${esc(a.id)}"><i></i></label></div>
    <div class="pane-pc">${icon('monitor', true)}<span class="grow">This computer</span><span class="${a.needsLogin ? 'muted' : 'ok'}">${a.needsLogin ? 'not logged in' : 'logged in'}</span></div>${rows}
    <p class="small muted">${x.shared ? 'Shared: your other computers can bring it. Its login and key never travel; each computer logs in itself.' : 'Not shared: your other computers are not offered it.'}${x.from ? ` Brought from ${esc(x.from.name)}.` : ''}</p></div>`;
}
/** Over the roster: accounts your other computers offer, and (once) the choice of which accounts to share. */
function syncBanners(st) {
  const i = syncInfo();
  if (!i || !syncHere()) return '';
  const offered = i.offered || 0;
  return `${offered ? `<div class="a-syncban" data-testid="offered-banner">${icon('monitor')}<span class="grow"><b>${plural(offered, 'account')} on your other computers ${offered === 1 ? 'is' : 'are'} not here.</b> Pick the ones to bring; each logs in here itself.</span><button class="btn tonal" data-act="accounts-bring" data-testid="bring-open">Bring accounts…</button></div>` : ''}
    ${!i.share_chosen && st.profiles.length ? `<div class="a-syncban" data-testid="share-banner">${icon('refresh')}<span class="grow"><b>Choose which accounts your other computers may bring.</b> Nothing is shared until you pick.</span><button class="btn" data-act="accounts-share-choose" data-testid="share-choose-open">Choose…</button></div>` : ''}`;
}
// the one-time choice: every account with a box; what is ticked is shared, the rest is not
action('accounts-share-choose', () => {
  const ps = S.state.profiles || [];
  openDialog(`${dlgHead('Share accounts with your other computers')}<p class="small">Ticked accounts are offered to your other computers, which bring the ones they want. Logins and keys never travel. You can change this per account later, in its ⋯ menu or its pane.</p>
    <div class="a-picklist" data-testid="share-list">${ps.map((p) => `<label class="chk"><input type="checkbox" value="${esc(p.name)}" ${shareOf(p.name).shared ? 'checked' : ''}> ${toolIcon(p.harness, 14)} <b>${esc(p.label || p.name)}</b><span class="muted"> ${esc(p.identity.plan || (p.kind === 'api_key' ? 'API key' : ''))}</span></label>`).join('')}</div>
    <div class="modal-foot"><span class="acts"><button class="btn" data-act="dialog-close">Later</button><button class="btn primary" id="share-ok" data-testid="share-ok">Share the ticked ones</button></span></div>`, { size: 'sm', label: 'Share accounts' });
  document.getElementById('share-ok').onclick = async () => {
    const names = [...document.querySelectorAll('[data-testid=share-list] input:checked')].map((x) => x.value);
    if (await mutate(() => call('accounts_share_choose', { names }), names.length ? `${plural(names.length, 'account')} shared` : 'Nothing shared')) { closeDialog(); render(); }
  };
});
/** Bring your accounts: what your other computers share and this one lacks, by computer, each with a box; a name that
 * is taken here is brought under another name, or linked when it is the same account; then Log in to each. */
export async function bringDialog() {
  const r = await call('accounts_offered', {}).catch(() => null);
  const list = r ? r.accounts.filter((a) => !a.dismissed) : [];
  const lib = r ? [['mcp', 'MCP servers', r.mcp], ['prompts', 'System prompts', r.prompts], ['skills', 'Skills', r.skills]].map(([k, t, l]) => [k, t, (l || []).filter((x) => !x.dismissed)]).filter(([, , l]) => l.length) : [];
  if (!list.length && !lib.length) return toast('Your other computers offer nothing that is not here.');
  const by = [...new Set(list.map((a) => a.from.name))];
  const row = (a) => `<div class="a-bring" data-name="${esc(a.name)}" data-testid="bring-${esc(a.name)}"><label class="chk"><input type="checkbox" value="${esc(a.name)}" ${a.state === 'new' ? 'checked' : ''}> ${toolIcon(a.tool, 14)} <b>${esc(a.label || a.name)}</b><span class="muted"> ${esc([a.tool_label, a.plan, a.email].filter(Boolean).join(' · '))}${a.logged_in_there ? '' : ' · not logged in there'}</span></label>
    ${a.state === 'same_name' ? `<div class="a-bring-same small"><span class="warnT">${esc(a.name)} is already here.</span> Bring it as <input class="a-rename-in" value="${esc(a.name + '-' + a.from.name.toLowerCase())}" aria-label="New name for ${esc(a.name)}"> or <button type="button" class="td-lnk" data-act="account-link" data-name="${esc(a.name)}" data-from="${esc(a.from.id)}">it is the same account: link them</button></div>` : a.state === 'differs' ? `<div class="small muted">Changed there: ${esc((a.differs || []).join(', '))}. Bringing it updates this one.</div>` : ''}</div>`;
  openDialog(`${dlgHead('Bring your accounts')}<p class="small">These accounts are shared by your other computers and are not here yet. Each one you bring starts not logged in; log in to each here afterwards. Logins and keys never travel.</p>
    ${by.map((c) => `<div class="a-bring-pc"><div class="label">${icon('monitor', true)} From ${esc(c)}</div>${list.filter((a) => a.from.name === c).map(row).join('')}</div>`).join('')}
    ${lib.map(([k, t, l]) => `<div class="a-bring-pc"><div class="label">${icon('library', true)} ${esc(t)}</div>${l.map((x) => { const v = k === 'prompts' ? x.id : x.name, ok = k !== 'skills' || x.installable !== false;
      return `<div class="a-bring" data-lib="${k}" data-testid="bring-${k}-${esc(v)}"><label class="chk"><input type="checkbox" class="lib-in" data-kind="${k}" value="${esc(v)}" ${x.state === 'new' && ok ? 'checked' : ''} ${ok ? '' : 'disabled'}> <b>${esc(x.title || x.name)}</b><span class="muted"> from ${esc(x.from.name)}${k === 'mcp' ? ` · ${esc(x.transport || '')}${(x.secret_keys || []).length ? (x.values_via_vault ? ' · its keys come through key sync' : ' · its keys stay empty here: key sync is off') : ''}` : k === 'skills' ? ` · ${x.files} files${ok ? '' : ' · too big to travel and no source to install from'}` : ' · arrives turned off'}${x.state === 'differs' ? ' · changed there' : ''}</span></label></div>`; }).join('')}</div>`).join('')}
    <div class="modal-foot"><button class="btn quiet" id="bring-dismiss" data-testid="bring-dismiss">Not these</button><span class="acts"><button class="btn" data-act="dialog-close">Later</button><button class="btn primary" id="bring-ok" data-testid="bring-ok">Bring the ticked ones</button></span></div>`, { label: 'Bring your accounts' });
  const picked = () => [...document.querySelectorAll('.a-bring:not([data-lib]) input[type=checkbox]:checked')].map((x) => x.value);
  const libPicked = (k) => [...document.querySelectorAll(`.a-bring[data-lib="${k}"] input:checked`)].map((x) => x.value);
  document.getElementById('bring-dismiss').onclick = async () => { const names = [...document.querySelectorAll('.a-bring input[type=checkbox]:not(:checked)')].map((x) => x.value); if (await mutate(() => call('accounts_dismiss', { names }), 'Not offered again until they change')) closeDialog(); };
  document.getElementById('bring-ok').onclick = async () => {
    const names = picked(), more = { mcp: libPicked('mcp'), prompts: libPicked('prompts'), skills: libPicked('skills') };
    if (!names.length && !more.mcp.length && !more.prompts.length && !more.skills.length) return toast('Tick what to bring.', true);
    const rename = Object.fromEntries(names.map((n) => [n, document.querySelector(`.a-bring[data-name="${CSS.escape(n)}"] .a-rename-in`)]).filter(([, el]) => el).map(([n, el]) => [n, el.value.trim()]));
    const res = await attempt(() => call('accounts_bring', { names, rename, ...more }));
    if (!res) return;
    closeDialog(); await changed();
    loginQueue([...(res.brought || []), ...(res.updated || [])], res.skipped || [], res);
  };
}
action('accounts-bring', () => bringDialog());
action('account-link', async (el) => { if (await mutate(() => call('account_link', { name: el.dataset.name, from: el.dataset.from }), 'Linked: one account on both computers')) { closeDialog(); render(); } });
/** Log in to each: the accounts just brought that are not logged in here, each with its Log in, done as they go. */
function loginQueue(names, skipped, res = {}) {
  const libN = ['mcp', 'prompts', 'skills'].reduce((n, k) => n + (((res.library || {})[k]) || []).length, 0);
  const ps = (S.state.profiles || []).filter((p) => names.includes(p.name));
  const todo = ps.filter((p) => p.kind === 'subscription' && !p.identity.logged_in);
  openDialog(`${dlgHead('Log in to each')}${ps.length ? `<p class="small">${plural(ps.length, 'account')} brought.${todo.length ? ' Log in to each here; the others are ready.' : ' Each is ready.'}</p>` : ''}
    <div class="a-queue" data-testid="login-queue">${ps.map((p) => { const need = todo.includes(p); return `<div class="a-qrow">${toolIcon(p.harness, 16)}<b class="grow">${esc(p.label || p.name)}</b>${need ? `<button class="btn sm tonal" data-act="login" data-name="${esc(p.name)}" data-testid="queue-login-${esc(p.name)}">${icon('key', true)}Log in</button>` : `<span class="ok small">${icon('check', true)}ready</span>`}</div>`; }).join('')}</div>
    ${libN ? `<p class="small">${plural(libN, 'Library item')} brought too.${(res.mcp_empty || []).length ? ` <span class="warnT">${esc(res.mcp_empty.map((m) => m.name).join(', '))}: fill in ${res.mcp_empty.length === 1 ? 'its' : 'their'} keys in Library › MCP servers; they did not travel.</span>` : ''}</p>` : ''}
    ${skipped.length ? `<p class="small muted">Not brought: ${skipped.map((x) => `${esc(x.name)} (${esc(x.why)})`).join(', ')}.</p>` : ''}
    <div class="modal-foot"><span class="acts"><button class="btn primary" data-act="dialog-close" data-testid="queue-done">Done</button></span></div>`, { size: 'sm', label: 'Log in to each' });
}
