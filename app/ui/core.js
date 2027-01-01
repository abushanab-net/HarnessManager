// Shared runtime: backend calls, app state, navigation, the keyed reconciler that redraws a page in place, the one
// dialog controller, the popover menu, the one notice channel, theme, the pinned projects.

import { esc, dur } from './lib.js';
import { PAGE, RAIL, LIBRARY, alertIcon, needsAttention } from './parts.js';

export const S = { state: null, route: { view: 'accounts', params: {} }, cache: {} };

/** Call the backend. Every operation goes through one Tauri command. */
export async function call(op, args = {}) {
  const t = window.__TAURI__;
  if (!t) throw new Error('Harness Manager must run inside its desktop window');
  return t.core.invoke('call', { op, args });
}

/** Whether the window can be seen. Minimized, the page knows it is hidden; hidden in the tray it does not (WebView2
 * goes on calling the page visible there), so the window itself is asked. */
const win = () => window.__TAURI__.window.getCurrentWindow();
export const shown = async () => document.visibilityState === 'visible' && (await win().isVisible().catch(() => true));
/** Run fn when the window may be back in view: restored from the taskbar, or shown from the tray, which focuses it;
 * the pointer moving over it is the sign when the system showed it without giving it the focus. */
export function onShown(fn) {
  document.addEventListener('visibilitychange', fn);
  window.addEventListener('pointermove', fn);
  win().listen('tauri://focus', fn).catch(() => {});
}

/** A badge in the rail: a small count at an item's corner, there only for something to act on or watch; nothing when
 * there is nothing. `html` is our own markup; its unit is in it for a screen reader (unit()), and `title` says it in full. */
const unit = (n, one, many = one + 's') => `${n}<span class="b-sr"> ${n === 1 ? one : many}</span>`;
function badge(id, html, title = '') {
  const el = document.getElementById(id);
  if (!el) return;
  el.innerHTML = html || ''; el.hidden = !html; el.title = title;
}

/** The number of tools with a newer version, on Library in the rail (Library › Apps installs them). */
export function setAppUpdates(n) {
  badge('apps-count', n ? unit(n, 'update') : '', n ? `${n} ${n === 1 ? 'tool has' : 'tools have'} a newer version: Apps installs them` : '');
}

/** The pinned projects of `list`, in the order they were pinned: a session that runs in one does not move it. */
export const pinsOf = (list) => list.filter((p) => p.pinned).sort((a, b) => (a.pin ?? 1e9) - (b.pin ?? 1e9));

/** The pinned projects (at most five), kept in S.pins (the projects themselves, as the backend lists them) for the
 * shelf of Today and Sessions (shelf.js), which draws them again when `hm:pins` fires. */
export function drawPins(list) {
  const pins = S.pins = pinsOf(list).slice(0, 5);
  document.dispatchEvent(new CustomEvent('hm:pins', { detail: pins }));
}

/** "limits read 2 m ago" in the top bar, on every page; when the usage was last read is on hover. */
export function setFresh() {
  const st = S.state, el = document.getElementById('fresh');
  if (!st || !el) return;
  const now = Date.now(), ago = (t) => (now - t < 60000 ? 'just now' : dur(now - t) + ' ago');
  const read = st.profiles.map((p) => p.quota && p.quota.fetched_at).filter(Boolean);
  el.textContent = read.length ? 'limits read ' + ago(Math.max(...read)) : 'limits not read';
  el.title = S.usageAt ? 'Usage read ' + ago(S.usageAt) : '';
}

/** The name an account is shown by (its label), from its id; the id when unknown. */
export const acctName = (id) => ((S.state && S.state.profiles) || []).find((p) => p.name === id)?.label || id;
/** The login an account holds now (its email, or the one typed for it); '' when unknown. Sessions do not record
 * their login, so this is the account's login today. */
export const acctEmail = (id) => { const p = ((S.state && S.state.profiles) || []).find((x) => x.name === id); return (p && (p.identity.email || p.expected_email)) || ''; };

/** What a refresh did: new records, a live read that failed, and why Claude limits can stay old. */
export function refreshText(r) {
  const now = Date.now(), st = S.state || {};
  // with Live off, Claude and Grok limits are only the copies their tools saved, which they rarely update
  const old = !st.live_quota && [['claude', 'Claude'], ['grok', 'Grok']].filter(([h]) => (st.profiles || []).some((p) => p.harness === h && p.kind === 'subscription' && p.identity.logged_in
    && !(p.quota && p.quota.fetched_at && now - p.quota.fetched_at < 10 * 60000))).map(([, n]) => n);
  return [r.new_rows ? `${r.new_rows.toLocaleString()} new ${r.new_rows === 1 ? 'record' : 'records'}` : 'Usage is up to date',
    r.quota_errors.length ? `Limits of ${acctName(r.quota_errors[0][0])}: ${r.quota_errors[0][1]}` : '',
    old && old.length ? `${old.join(' and ')} limits are the copies ${old.length > 1 ? 'the tools' : old[0] === 'Claude' ? 'Claude Code' : 'Grok'} last saved, which can be hours old. Turn on Live Claude and Grok limits in Settings to read current ones` : '',
  ].filter(Boolean).join('. ') + '.';
}

// ---------- the one notice channel: the bar under the top bar; cleared when the page changes ----------
let toastTimer;
function bar(text, { warn = false, toast: isToast = false, act = null, id } = {}) {
  // an open dialog covers the page's bar: a failure in it is said in it, above its buttons
  const card = warn && document.querySelector('#dialog-root .modal-card');
  if (card) document.getElementById('notice').innerHTML = '';
  const el = card ? (card.querySelector('.dlg-notice') || card.insertBefore(Object.assign(document.createElement('div'), { className: 'dlg-notice' }), card.querySelector('.modal-foot'))) : document.getElementById('notice');
  if (!el) return;
  clearTimeout(toastTimer);
  el.innerHTML = `<div class="notice-bar ${warn ? 'warn' : ''} ${isToast ? 'toast' : ''}" role="${warn ? 'alert' : 'status'}"><span id="${id}">${esc(text)}</span>${act ? `<button class="filter-chip notice-act" data-act="${esc(act.act)}" ${Object.entries(act.data || {}).map(([k, v]) => `data-${k}="${esc(v)}"`).join(' ')} data-testid="notice-act">${esc(act.label)}</button>` : ''}<button class="filter-chip" data-act="notice-close" aria-label="Dismiss">Dismiss</button></div>`;
}
/** A short confirmation after an action, or an error; it stays long enough to read (about 60 ms a character), then goes.
 * `act` ({ label, act, data }) adds a button, as a notice has. */
export function toast(msg, isErr = false, act = null) {
  bar(msg, { warn: isErr, toast: true, act, id: 'toast' });
  toastTimer = setTimeout(clearNotice, Math.max(isErr ? 7000 : 3500, msg.length * 60));
}
/** A failure that stays on screen until dismissed, with an optional offer beside it; the next failure replaces it. */
export function notice(msg, act) { bar(msg, { warn: true, act, id: 'notice-text' }); }
export function clearNotice() { clearTimeout(toastTimer); for (const el of document.querySelectorAll('#notice, .dlg-notice')) el.innerHTML = ''; }

/** Run an action; show its error instead of failing silently. */
export async function attempt(fn, okMsg) {
  try {
    const r = await fn();
    if (okMsg) toast(okMsg);
    return r;
  } catch (e) {
    notice(String(e).replace(/^Error: /, ''));
    return undefined;
  }
}

/** Something changed on disk: forget the cached state, refresh the sidebar's badges and pins, and draw the page again. */
export async function changed() {
  await Promise.all([loadState().catch(() => {}), call('projects', { days: 30 }).then(drawPins).catch(() => {})]);
  return render();
}

/** A change the user asked for: run it, say what happened, and draw the page again whatever the outcome,
 * so the page never shows a state older than what is on disk. Resolves to the call's result, or undefined. */
export async function mutate(fn, okMsg) {
  const r = await attempt(fn, okMsg);
  await changed();
  return r;
}

/** A switch or a dropdown whose save failed shows what is saved: the state the page last drew it with. mutate() has drawn
 * the page again by then; on macOS, where a click does not focus the box, that set it already, so flipping it here was wrong. */
export const asSaved = (el) => {
  if (el.tagName !== 'SELECT') { el.checked = el.defaultChecked; return; }
  const o = [...el.options].find((x) => x.defaultSelected) || el.options[0];
  if (o) el.value = o.value;
};

/** Put `name` in a setting that is a list, or take it out. One save after another, each from the list as it is saved
 * by then, so of two quick ticks the second does not undo the first. */
let listSave = Promise.resolve();
export function saveInList(key, name, on, okMsg) {
  const save = () => mutate(async () => {
    const rest = ((await loadState()).settings[key] || []).filter((n) => n !== name);
    return call('settings_set', { key, value: on ? [...rest, name] : rest });
  }, okMsg);
  return (listSave = listSave.then(save, save));
}

// ---------- the router ----------
const routes = {};
export function view(name, render) { routes[name] = render; }

export function go(view, params = {}) {
  location.hash = '#' + view + (Object.keys(params).length ? '?' + new URLSearchParams(params) : '');
}

function parseHash() {
  const h = location.hash.slice(1) || 'home';
  const [v, q] = h.split('?');
  const params = Object.fromEntries(new URLSearchParams(q || ''));
  // `page` is the page module on screen: the view itself, or the one that draws the chosen tab of Library. What is
  // said or kept per page (its name, its search, its tour) goes by it.
  // (the list of all projects is drawn by Sessions' view at #sessions?list=projects, the All projects tab of Projects;
  // a project's sessions, #sessions?project=, are its page and belong to Projects too)
  return { view: v, params, page: v === 'library' ? libTab(params)[1] : v === 'sessions' && params.list === 'projects' ? 'projects' : v === 'sessions' && params.project ? 'project' : v === 'projects' ? 'pinned' : v };
}

/** What the top bar's search does on a page that filters its own list; everywhere else it searches the sessions. */
const FIND = { accounts: 'Filter accounts', projects: 'Filter projects', pinned: 'Filter projects', mcp: 'Filter MCP servers', 'mcp-edit': 'Filter MCP servers', skills: 'Filter skills' };

// ---------- Library: one destination with five tabs; each tab is drawn by the page module it had as a page of its own ----------
const libTab = (params) => LIBRARY.find(([t]) => t === params.tab) || LIBRARY[0];
view('library', (sheet, { tab, ...rest }) => routes[libTab({ tab })[1]](sheet, rest));
/** The addresses those pages had (#mcp, #skills, #prompts, #routing, #apps): the tray popup, notifications, toasts, the
 * CLI and old links still open them, so each becomes its tab's address, with its query, before the page is read. */
const OLD = Object.fromEntries(LIBRARY.map(([tab, v]) => [v, tab]));
function redirectOld() {
  const [v, q] = location.hash.slice(1).split('?');
  if (OLD[v]) history.replaceState(null, '', `#library?tab=${OLD[v]}${q ? '&' + q : ''}`);
  // #projects is the rail's Projects (its pinned projects); an address that chose the old list's sort, metric or page
  // is that list, its All projects tab, which lives at #sessions?list=projects
  else if (v === 'projects') { const p = new URLSearchParams(q || ''); if (['sort', 'metric', 'per', 'page'].some((k) => p.has(k))) { p.set('list', 'projects'); history.replaceState(null, '', '#sessions?' + p); } }
}

// renders of one page run one after another. A page still loading when the reader moves to another is overtaken: the
// new page starts at once on a sheet of its own, and what the old one still draws goes to the sheet taken off the
// window (patch() ends such a run). A view that keeps what it read, for later redraws, checks `sheet.isConnected`
// first: an overtaken run must not put older data over what a newer one read. `running` is the page being loaded.
let chain = Promise.resolve(), queued = null, quiet = true, keepEdits = false, turn = 0, running = null;
function overtake(view, hash) {
  turn++; queued = null; quiet = true; keepEdits = false;
  const old = document.getElementById('sheet'), sheet = old.cloneNode(false);
  sheet.append(...old.childNodes); // the page on screen stays until the new one draws
  old.replaceWith(sheet);
  S.sheetWatched = false;
  running = { view, hash };
  chain = Promise.resolve();
}
/** Draw the page. `background` is a redraw nobody asked for (a refresh, a poll): it keeps what the reader typed. */
export function render(background = false) {
  quiet = quiet && background === true; // joined by a redraw the reader asked for, the waiting one is theirs
  if (running && running.hash !== location.hash) {
    redirectOld();
    const { view } = parseHash();
    if (view !== running.view || (view === 'session' && location.hash !== running.hash)) { const q = background === true; overtake(view, location.hash); quiet = q; }
  }
  // one redraw waits at most: a burst of refreshes while a page loads draws it once more, not once per event
  if (!queued) {
    const mine = turn;
    const run = () => { if (mine !== turn) return; queued = null; const q = quiet; quiet = true; return renderNow(q); };
    queued = chain = chain.then(run, run);
  }
  return queued;
}

async function renderNow(background) {
  // a redraw of the same page (a refresh, a filter) keeps its scroll position; moving to another page starts at the top.
  // The position is the one the sheet had when its content was replaced, not when the redraw began: a page's data takes
  // seconds to load, and restoring the older position pulled the reader back up while they scrolled
  redirectOld();
  const sheet0 = document.getElementById('sheet'), sameHash = S.lastHash === location.hash;
  if (sheet0 && !S.sheetWatched) { S.sheetWatched = true; S.sheetTop = sheet0.scrollTop; sheet0.addEventListener('scroll', () => { S.sheetTop = sheet0.scrollTop; }, { passive: true }); }
  S.lastHash = location.hash;
  const from = S.drawnView;
  S.route = parseHash();
  const mine = turn, view = S.route.view;
  running = { view, hash: location.hash };
  S.pageFind = null; // a page that lists things sets its own filter for the top bar's search
  const page = routes[S.route.view] ? S.route.page : 'home';
  // the window's title is the page's name; the search box says what it does on this page
  document.title = `${PAGE[page] || PAGE.home} · Harness Manager`;
  const find = document.getElementById('find');
  if (find) { find.placeholder = FIND[page] || 'Search sessions'; find.setAttribute('aria-label', find.placeholder); }
  // moving to another page moves the keyboard focus to it (not while the reader types in the search box, which stays theirs)
  if (page !== from && !dialogOpen() && document.activeElement !== find) document.getElementById('sheet').focus({ preventScroll: true });
  S.drawnView = page;
  // the rail lights the destination the page belongs to (parts.js RAIL): a detail page its list's, a Library tab Library's
  document.querySelectorAll('.nav a[data-nav]').forEach((a) => {
    const on = a.dataset.nav === RAIL[page];
    a.classList.toggle('active', on);
    a.classList.toggle('on', on);
    if (on) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current');
  });
  // Computers has no item in the rail: the computer switcher that leads to it is marked instead
  const pc = document.getElementById('computer');
  if (pc) { if (page === 'computers') pc.setAttribute('aria-current', 'page'); else pc.removeAttribute('aria-current'); }
  const fn = routes[S.route.view] || routes.home;
  const sheet = document.getElementById('sheet');
  if (!sameHash) { delete sheet.dataset.warm; sheet.scrollTop = 0; }
  keepEdits = background && sameHash;
  try {
    await fn(sheet, S.route.params);
    if (mine !== turn) return; // the reader is on another page
    S.drawn = location.hash; // the page the sheet shows now
    // the notice of a read that failed goes when the page reads again
    if (S.readFailed) { if ((document.getElementById('notice-text') || {}).textContent === S.readFailed) clearNotice(); S.readFailed = null; }
    const top = S.sheetTop; // what the reader had before fn replaced the content; the replacement's own scroll event has not fired yet
    if (sameHash && top) { sheet.scrollTop = top; requestAnimationFrame(() => { if (S.lastHash === location.hash) sheet.scrollTop = top; }); }
    // pages can add to a freshly drawn sheet (the tour in guide.js)
    document.dispatchEvent(new CustomEvent('rendered', { detail: { sheet, view: page } }));
  } catch (e) {
    if (mine !== turn) return;
    // a read that fails while its page is on screen leaves the page as it was, and says so
    if (sameHash && S.drawn === location.hash) return notice(S.readFailed = String(e).replace(/^Error: /, ''));
    S.drawn = null;
    sheet.className = 'sheet';
    sheet.innerHTML = `<div class="page-body"><section class="panel-card empty-state"><h1>Something went wrong</h1><span class="negT">${esc(String(e))}</span><div><button class="btn-secondary" data-act="reload">Try again</button></div></section></div>`;
  } finally { if (mine === turn) { keepEdits = false; running = null; } }
}

// ---------- the keyed reconciler: a page redraws in place, keeping what the reader had ----------
// Children are matched by id, data-key or data-testid (else by position and tag), so a redraw after a refresh keeps the
// existing elements: scroll positions, the focused control with its caret and selection, open folds, and the animated
// nodes with their phase. A page draws with patch(sheet, html) instead of sheet.innerHTML = html.
const nodeKey = (n) => (n.nodeType !== 1 ? null : n.id ? '#' + n.id : n.dataset.key ? 'k:' + n.dataset.key : n.dataset.testid ? 't:' + n.dataset.testid : null);
const isBox = (el) => el instanceof HTMLInputElement && (el.type === 'checkbox' || el.type === 'radio');
/** What the markup last gave a field. */
const given = (el) => (isBox(el) ? el.defaultChecked : el instanceof HTMLSelectElement ? ([...el.options].find((o) => o.defaultSelected) || el.options[0] || {}).value ?? '' : el.defaultValue);
/** A field that shows something other than the markup last gave it: the reader changed it and has not saved it yet. */
const edited = (el) => (el instanceof HTMLInputElement || el instanceof HTMLSelectElement || el instanceof HTMLTextAreaElement) && (isBox(el) ? el.checked : el.value) !== given(el);
/** Whether a redraw the reader asked for leaves an edited field alone: not one that saves by itself (data-act) or is
 * kept in its page's state (data-f), and not one whose saved value changed, which is the field just saved. */
const unsaved = (cur, next) => !cur.dataset.act && !cur.dataset.f && given(cur) === given(next);
function patchNode(cur, next, keep) {
  if (cur.nodeType !== next.nodeType || cur.nodeName !== next.nodeName) { const r = next.cloneNode(true); cur.replaceWith(r); return r; }
  if (cur.nodeType !== 1) { if (cur.nodeValue !== next.nodeValue) cur.nodeValue = next.nodeValue; return cur; }
  const held = keep && edited(cur) && (keep === 'all' || unsaved(cur, next)); // asked before the new markup is taken: that changes what "last gave it" means
  for (const a of [...cur.attributes]) if (!next.hasAttribute(a.name)) cur.removeAttribute(a.name);
  for (const a of [...next.attributes]) if (cur.getAttribute(a.name) !== a.value) cur.setAttribute(a.name, a.value);
  const keyed = new Map();
  for (const c of cur.childNodes) { const k = nodeKey(c); if (k && !keyed.has(k)) keyed.set(k, c); }
  let cursor = cur.firstChild;
  for (const child of [...next.childNodes]) {
    const k = nodeKey(child);
    let m = k ? keyed.get(k) : cursor && !nodeKey(cursor) && cursor.nodeName === child.nodeName ? cursor : null;
    if (m && k) keyed.delete(k);
    if (!m) { m = child.cloneNode(true); cur.insertBefore(m, cursor); }
    else { if (m !== cursor) cur.insertBefore(m, cursor); m = patchNode(m, child, keep); }
    cursor = m.nextSibling;
  }
  while (cursor) { const n = cursor.nextSibling; cursor.remove(); cursor = n; }
  if (held) return cur;
  if (cur instanceof HTMLInputElement) {
    if (cur.type === 'checkbox' || cur.type === 'radio') { if (document.activeElement !== cur) cur.checked = next.checked; }
    else if (document.activeElement !== cur && cur.value !== next.value) cur.value = next.value;
  }
  if ((cur instanceof HTMLSelectElement || cur instanceof HTMLTextAreaElement) && document.activeElement !== cur && cur.value !== next.value) cur.value = next.value;
  return cur;
}
const focusKey = (el) => (el && el !== document.body ? (el.id ? '#' + CSS.escape(el.id) : el.dataset.testid ? `[data-testid="${CSS.escape(el.dataset.testid)}"]` : el.dataset.key ? `[data-key="${CSS.escape(el.dataset.key)}"]` : null) : null);
/** `hold`: this redraw only changes what is shown (a step unfolded), so what the reader typed or ticked stays. */
export function patch(root, html, hold = false) {
  if (root.id === 'sheet' && !root.isConnected) throw new Error('the reader moved to another page');
  // a background redraw of the page shown keeps what the reader typed, and waits for a name being typed in place;
  // one the reader asked for keeps the fields not saved yet
  const quietly = keepEdits && root.id === 'sheet', keep = quietly || hold ? 'all' : root.id === 'sheet' && S.drawn === location.hash ? 'unsaved' : '';
  if (quietly && root.querySelector('input.a-rename')) { S.dirty = true; return; }
  const scrolls = [...root.querySelectorAll('*')].filter((el) => el.scrollTop || el.scrollLeft).map((el) => [el, el.scrollTop, el.scrollLeft]);
  const active = document.activeElement, sel = root.contains(active) ? focusKey(active) : null;
  const range = active && typeof active.selectionStart === 'number' ? [active.selectionStart, active.selectionEnd, active.selectionDirection] : null;
  const t = document.createElement('template');
  t.innerHTML = html;
  const next = document.createElement(root.tagName);
  next.append(t.content);
  for (const a of [...root.attributes]) next.setAttribute(a.name, a.value);
  patchNode(root, next, keep);
  for (const [el, top, left] of scrolls) if (el.isConnected) { el.scrollTop = top; el.scrollLeft = left; }
  if (sel && !root.contains(document.activeElement)) {
    const el = root.querySelector(sel);
    if (el) { el.focus({ preventScroll: true }); if (range && typeof el.setSelectionRange === 'function') { try { el.setSelectionRange(range[0], range[1], range[2]); } catch {} } }
  }
}

/** The tools the user shows (Apps > Show); hidden ones are left out of every page. */
/** Where this computer keeps keys, as a sentence takes it ("Windows Credential Manager", "the Keychain"): the backend
 * names it in the state. Texts written before the state is read carry `{store}` in its place. */
export const keyStore = () => (S.state && S.state.secret_store) || "this computer's credential store";

export const shownTools = (st) => st.harnesses.filter((h) => !((st.settings && st.settings.hidden_tools) || []).includes(h.id));
/** The shown tools this computer can run: only their accounts are listed (Add account and the first run offer every shown tool). */
export const listedTools = (st) => shownTools(st).filter((h) => h.installed);

/** The brand (Harness or VektraGrid) and light or dark; "system" follows Windows or macOS, and changes with it.
 * The stylesheet reads html[data-brand][data-theme], always one of the four. */
const dark = window.matchMedia('(prefers-color-scheme: dark)');
let themeSetting = 'system';
const setTheme = () => { document.documentElement.dataset.theme = themeSetting === 'system' ? (dark.matches ? 'dark' : 'light') : themeSetting; };
dark.addEventListener('change', setTheme);
// A change of look is not a change of state: nothing eases between the two themes. Without this the controls that
// ease their fill (a button, the search box) were seen half way, light fills on the dark bar, for a moment after the
// theme changed. The mark is set before the next paint and taken off two frames later.
new MutationObserver(() => {
  const el = document.documentElement;
  el.classList.add('theme-switch');
  requestAnimationFrame(() => requestAnimationFrame(() => el.classList.remove('theme-switch')));
}).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'data-brand'] });
export function applyTheme(st) {
  if (!st || !st.settings) return;
  themeSetting = st.settings.theme || 'system';
  document.documentElement.dataset.brand = st.settings.brand === 'vg' ? 'vg' : 'hm';
  document.documentElement.dataset.motion = st.settings.moving_routes === false ? 'still' : 'live';
  // Text size: the whole window zooms, so every page, dialog and menu follows at once
  // (not the tray popup: its window has one size, set where it is made)
  if (!document.body.classList.contains('popup')) {
    const z = { compact: 0.92, large: 1.12 }[st.settings.text_size] || 1;
    document.documentElement.style.zoom = z;
    document.documentElement.style.setProperty('--zoom', z); // for what is sized by the window's height (app.css --vh)
  }
  setTheme();
}

/** The live count on Sessions in the rail and the chip in the top bar: this computer's running sessions plus every other
 * computer's, from their presence. The sessions waiting for an answer are counted on Today, where they are answered. */
export function redrawLive() {
  if (!S.state) return;
  const running = S.state.profiles.flatMap((p) => p.running.map((r) => ({ ...r, profile: p.name })));
  const elsewhere = ((S.cache.computers || {}).peers || []).reduce((a, p) => a + (p.running || []).length, 0);
  const live = running.length + elsewhere, where = `${running.length} on this computer · ${elsewhere} elsewhere`;
  const waiting = (S.needs || []).filter((r) => r.state === 'waiting').length;
  badge('n-live', live ? unit(live, 'live', 'live') : '', live ? `The sessions running now: ${where}${waiting ? `; ${waiting} waiting for you` : ''}` : '');
  badge('n-waiting', waiting ? unit(waiting, 'waiting', 'waiting') : '', waiting ? `${waiting} ${waiting === 1 ? 'session is' : 'sessions are'} waiting for your answer` : '');
  const strip = document.getElementById('live-strip');
  if (strip) {
    strip.hidden = !live;
    strip.querySelector('.live-n').textContent = `${live} live`;
    strip.title = where;
  }
}

// ---------- "needs you": what each session hrm run started last reported through its hooks (hooks.rs) ----------
/** The run a session row stands for, by its account and session id. */
export const runOf = (profile, id) => (id && (S.needs || []).find((r) => r.profile === profile && r.session_id === id)) || null;
const STATE = { waiting: 'needs you', working: 'working', done: 'done' };
function markHtml(profile, id) {
  const r = runOf(profile, id);
  if (!r || !STATE[r.state]) return '';
  return r.state === 'waiting'
    ? `<button class="pill warn" data-act="open-run" data-run="${esc(r.run)}" title="${esc(r.reason || 'Waiting for you')}. Opens the session at the request." data-testid="needs-${esc(id)}">needs you</button>`
    : `<span class="pill ${r.state === 'working' ? 'ok' : 'quiet'}" title="${r.state === 'working' ? 'Working' : 'Finished its turn'}" data-testid="needs-${esc(id)}">${STATE[r.state]}</span>`;
}
/** A session row's state mark; filled again in place by drawNeeds, so a change shows without redrawing the page. */
export const needsMark = (profile, id) => `<span class="needs-mark" data-needs="${esc(profile)}/${esc(id)}">${markHtml(profile, id)}</span>`;
// a folded group's mark: how many of its sessions ("profile/id" keys) wait for you
const groupHtml = (keys) => { const n = keys.filter((k) => { const i = k.indexOf('/'), r = runOf(k.slice(0, i), k.slice(i + 1)); return r && r.state === 'waiting'; }).length;
  return n ? `<span class="pill warn" title="Open the group to answer" data-testid="group-needs">${n} ${n === 1 ? 'needs' : 'need'} you</span>` : ''; };
export const needsGroupMark = (keys) => `<span class="needs-mark" data-needs-any="${esc(JSON.stringify(keys))}">${groupHtml(keys)}</span>`;
/** A new list of states: the marks, the sidebar count, and a toast for each session that starts waiting. `redraw`
 * runs when a session's state, its request or its terminal changed (the Overview lists the waiting ones; a
 * session's page shows its request and its reply box). */
export function drawNeeds(list, redraw) {
  const before = Object.fromEntries((S.needs || []).map((r) => [r.run, r.state]));
  const sig = (l) => l.map((r) => [r.run, r.session_id, r.state, r.ask ? r.ask.id : '', r.terminal].join(':')).join();
  const changed = sig(S.needs || []) !== sig(list);
  S.needs = list;
  for (const el of document.querySelectorAll('[data-needs]')) { const i = el.dataset.needs.indexOf('/'); el.innerHTML = markHtml(el.dataset.needs.slice(0, i), el.dataset.needs.slice(i + 1)); }
  for (const el of document.querySelectorAll('[data-needs-any]')) el.innerHTML = groupHtml(JSON.parse(el.dataset.needsAny));
  redrawLive();
  const fresh = list.filter((r) => r.state === 'waiting' && before[r.run] !== 'waiting').pop();
  if (fresh) toast(`${acctName(fresh.profile)} needs you${fresh.reason ? ': ' + fresh.reason : ''}`, false, { label: 'Show', act: 'open-run', data: { run: fresh.run } });
  if (changed && redraw) redraw();
}

/** On Accounts in the rail: how many accounts of the tools shown need attention (a login to renew, a limit used up). */
export function redrawAttention() {
  if (!S.state) return;
  const tools = listedTools(S.state).map((h) => h.id), now = Date.now(), n = S.state.profiles.filter((p) => tools.includes(p.harness) && needsAttention(p, now)).length;
  badge('n-attention', n ? `${alertIcon}${n}` : '', n ? `${n} ${n === 1 ? 'account needs' : 'accounts need'} attention` : '');
}

/** A page's last markup, shown at once while fresh data is read; the view calls keep() after it draws. */
// the page already on screen is never swapped for its own stale copy: its routes keep moving while the fresh data loads
export function warmPage(sheet, key) { if (sheet.dataset.warm === key) return true; const h = S.cache.html && S.cache.html[key]; if (!h) return false; sheet.innerHTML = h; sheet.dataset.warm = key; return true; }
export function keepPage(sheet, key) {
  S.cache.html ||= {};
  delete S.cache.html[key]; // to the end: the most recent pages are the ones kept
  S.cache.html[key] = sheet.innerHTML; sheet.dataset.warm = key;
  // kept for the next launch too (the last eight pages), so the first page opens drawn while its data loads
  try { const all = Object.entries(S.cache.html).slice(-8); localStorage.setItem('hm.pages', JSON.stringify(Object.fromEntries(all))); } catch {}
}
try { S.cache.html = JSON.parse(localStorage.getItem('hm.pages') || '{}') || {}; } catch { S.cache.html = {}; }

export async function loadState() {
  const st = await call('state');
  // the backend hands the first-run report to one answer only: it stays on the state for the pages that show it
  st.first_run ||= S.state && S.state.first_run;
  S.state = st;
  applyTheme(S.state);
  document.getElementById('brand-sub').textContent = S.state.computer;
  redrawAttention();
  redrawLive();
  setFresh();
  return S.state;
}

// ---------- the dialog controller: one modal at a time, focus trapped inside and restored to its opener ----------
const frame = () => document.querySelector('.frame');
let opener = null;
export function openDialog(html, { onClose, size = '', label = '' } = {}) {
  closeDialog();
  closeMenu();
  opener = document.activeElement && document.activeElement !== document.body ? document.activeElement : null;
  const root = document.getElementById('dialog-root');
  root.innerHTML = `<div class="modal-backdrop" data-act="dialog-close"><div class="modal-card dlg ${size}" role="dialog" aria-modal="true" ${label ? `aria-label="${esc(label)}"` : ''} tabindex="-1">${html}</div></div>`;
  root._onClose = onClose;
  frame().inert = true;
  focusFirst(root.querySelector('.modal-card'));
  // a dialog that draws itself again (a sign-in or a pairing that follows its steps) takes the focused button away
  // with the old markup: the focus then goes back into the dialog, never to the page behind it
  if (!root._keep) {
    const keep = () => { const card = root.querySelector('.modal-card'); if (card && !card.contains(document.activeElement)) focusFirst(card); };
    // (a button that is disabled while its request runs loses the focus the same way, but only when the next frame is
    // drawn: until then it is still the active element, so it is looked at again after that frame. A request that
    // takes seconds, a pairing or a hub join, would otherwise leave the focus on the page behind for all of them)
    root._keep = new MutationObserver(() => { keep(); requestAnimationFrame(() => setTimeout(keep)); });
    root._keep.observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ['disabled', 'hidden'] });
  }
  return root.querySelector('.modal-card');
}
const FOCUSABLE = 'button:not([disabled]), input:not([disabled]):not([type=hidden]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex="0"]';
function focusFirst(card) {
  if (!card) return;
  // (one that is drawn: a field inside a hidden part cannot take the focus, and the dialog would open with none)
  const shown = (sel) => [...card.querySelectorAll(sel)].find((e) => e.getClientRects().length);
  const first = shown('input:not([type=hidden]):not([readonly]):not([disabled]), select:not([disabled]), textarea:not([disabled]), .tool-pick-card.active, button.btn-primary:not([disabled])') || shown(FOCUSABLE);
  (first || card).focus({ preventScroll: true });
}

export function closeDialog() {
  const root = document.getElementById('dialog-root');
  if (!root.innerHTML) return;
  if (root._onClose) { const f = root._onClose; root._onClose = null; f(); }
  root.innerHTML = '';
  frame().inert = false;
  // the focus returns to what opened it; when that is gone (its row was redrawn away), to the page, never to nowhere
  if (opener && opener.isConnected) opener.focus({ preventScroll: true });
  else if (!document.activeElement || document.activeElement === document.body) document.getElementById('sheet')?.focus({ preventScroll: true });
  opener = null;
  // a background refresh that arrived while the dialog was open catches up now
  if (S.dirty) { S.dirty = false; render(true); }
}
export const dialogOpen = () => !!document.getElementById('dialog-root').innerHTML;
/** A dialog is open, or a name is being typed in place: a background redraw waits until it closes. */
export const editing = () => dialogOpen() || !!document.querySelector('#sheet input.a-rename');

export const dlgHead = (title) => `<div class="modal-head dh"><h2>${esc(title)}</h2><button class="icon-btn" data-act="dialog-close" aria-label="Close">✕</button></div>`;

/** Ask before something that cannot be undone. Resolves true when confirmed. */
export function confirmDialog(title, body, okLabel = 'Confirm', danger = true) {
  return new Promise((resolve) => {
    let done = false;
    openDialog(`${dlgHead(title)}<div class="dlg-text">${body}</div>
      <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="${danger ? 'btn-secondary negT' : 'btn-primary'}" id="confirm-ok">${esc(okLabel)}</button></span></div>`,
    { onClose: () => { if (!done) resolve(false); }, size: 'sm', label: title });
    document.getElementById('confirm-ok').onclick = () => { done = true; closeDialog(); resolve(true); };
  });
}

// ---------- where things are, for what is placed by hand (the menu, the tour) ----------
// Text size zooms the page. The browser then reports rectangles and the window in screen pixels, while a position is
// set in the page's own pixels: these two answer in the page's, so a menu lands under its button at every size.
const zoomNow = () => document.documentElement.currentCSSZoom || 1;
/** An element's rectangle in the page's pixels. */
export function rectOf(el) { const z = zoomNow(), r = el.getBoundingClientRect(); return { left: r.left / z, top: r.top / z, right: r.right / z, bottom: r.bottom / z, width: r.width / z, height: r.height / z }; }
/** The window's [width, height] in the page's pixels. */
export const windowSize = () => [window.innerWidth / zoomNow(), window.innerHeight / zoomNow()];

// ---------- the popover menu under a ⋯ ----------
let menuEl = null, menuAnchor = null, outside = null;
export function openMenu(anchor, items) {
  closeMenu();
  const r = rectOf(anchor), [W, H] = windowSize();
  const m = document.createElement('div');
  m.className = 'menu';
  m.setAttribute('role', 'menu');
  // an item may carry its own html (an icon or a dot before the label), a testid, `on` for the current choice and a
  // `hint` at its right (a fact about it, in plain words); { head } is a line that names the items under it, { top } html above them all, { sep } a groove
  m.innerHTML = items.map((it, i) => (it.top ? it.top : it.head ? `<div class="mh">${esc(it.head)}</div>` : it.sep ? '<div class="groove" role="separator"></div>'
    : `<button type="button" role="menuitem" data-i="${i}" class="${it.danger ? 'danger' : ''} ${it.on ? 'on' : ''}" ${it.on ? 'aria-current="true"' : ''} ${it.testid ? `data-testid="${esc(it.testid)}"` : ''}>${it.html || esc(it.label)}${it.hint ? `<span class="h">${esc(it.hint)}</span>` : ''}</button>`)).join('');
  document.body.appendChild(m);
  menuEl = m; menuAnchor = anchor;
  anchor.setAttribute('aria-expanded', 'true');
  const left = Math.min(r.left, W - m.offsetWidth - 8);
  m.style.left = left + 'px';
  // near the bottom of the window the menu opens upward, so every item stays reachable
  m.style.top = (r.bottom + 4 + m.offsetHeight > H - 8 ? Math.max(8, r.top - 4 - m.offsetHeight) : r.bottom + 4) + 'px';
  m.onclick = (e) => { const b = e.target.closest('button[data-i]'); if (b) { closeMenu(); run(items[+b.dataset.i].run); } };
  m.onkeydown = (e) => {
    const bs = [...m.querySelectorAll('button')], i = bs.indexOf(document.activeElement);
    if (e.key === 'ArrowDown') { e.preventDefault(); bs[(i + 1) % bs.length].focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); bs[(i - 1 + bs.length) % bs.length].focus(); }
    else if (e.key === 'Tab') { e.preventDefault(); closeMenu(); }
  };
  m.querySelector('button')?.focus();
  setTimeout(() => { outside = (e) => { if (!m.contains(e.target)) closeMenu(); }; document.addEventListener('click', outside); }, 0);
}
function closeMenu() {
  if (outside) { document.removeEventListener('click', outside); outside = null; }
  if (menuEl) { menuEl.remove(); menuEl = null; }
  if (menuAnchor) { menuAnchor.removeAttribute('aria-expanded'); if (menuAnchor.isConnected) menuAnchor.focus({ preventScroll: true }); menuAnchor = null; }
}

// ---------- actions by data-act ----------
const actions = {
  'dialog-close': () => closeDialog(),
  'notice-close': () => clearNotice(),
  reload: () => render(),
};
export function action(name, fn) { actions[name] = fn; }
/** Run an action or a menu item; what it throws, now or later, is said in the notice bar instead of nowhere. */
const failed = (e) => notice(String(e).replace(/^Error: /, ''));
function run(fn, ...args) {
  try { const r = fn(...args); if (r && typeof r.catch === 'function') r.catch(failed); } catch (e) { failed(e); }
}
// and a failure no one waited for
window.addEventListener('unhandledrejection', (e) => failed(e.reason));

let pressed = null;
document.addEventListener('mousedown', (e) => { pressed = e.target; }, true);
document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-act]');
  if (!el) return;
  // the backdrop closes the dialog only when the click is on it, not inside the card; a drag that began in the card
  // (a selection of text) and ended outside is a click on the backdrop to the browser
  if (el.classList.contains('modal-backdrop') && (e.target !== el || (pressed !== el && el.contains(pressed)))) return;
  const fn = actions[el.dataset.act];
  // a dropdown acts when its choice changes (below), not when it is clicked open
  if (el.tagName === 'SELECT') return;
  // a plain link inside a row that acts goes where it says
  const link = e.target.closest('a[href]');
  if (link && link !== el && el.contains(link)) return;
  // checkboxes keep their default (toggling); everything else is handled here
  if (fn) { if (!(el.tagName === 'INPUT' && el.type === 'checkbox')) e.preventDefault(); run(fn, el, e); }
});
document.addEventListener('change', (e) => {
  const el = e.target.closest && e.target.closest('select[data-act]');
  if (el && actions[el.dataset.act]) run(actions[el.dataset.act], el, e);
});

/** The open modal or tray, whose Tab order is trapped. */
const trapRoot = () => document.querySelector('#dialog-root .modal-card') || document.querySelector('#tray-root .tray-popup');
document.addEventListener('keydown', (e) => {
  const trap = trapRoot();
  if (e.key === 'Tab' && trap) {
    const f = [...trap.querySelectorAll(FOCUSABLE)].filter((x) => x.offsetParent !== null || x === trap);
    if (f.length) {
      const first = f[0], last = f[f.length - 1];
      if (e.shiftKey && (document.activeElement === first || document.activeElement === trap)) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
      else if (!trap.contains(document.activeElement)) { e.preventDefault(); first.focus(); }
    }
    return;
  }
  if (e.key === 'Escape') {
    if (dialogOpen()) { closeDialog(); return; }
    if (menuEl) { closeMenu(); return; }
  }
  // "/" moves to the top bar's search (this page's filter, or the sessions'); in a field it is a character.
  // Ctrl K is the command palette's (palette.js)
  const find = document.getElementById('find');
  if (e.key === '/' && find && !e.ctrlKey && !e.metaKey && !e.altKey && !dialogOpen() && !menuEl && !e.target.closest('input, textarea, select, [contenteditable]')) { e.preventDefault(); find.focus(); }
  // a non-button element acting as one (role="button") answers Enter and Space like a button, when the focus is on
  // it: a button inside such a row acts for itself
  const rb = e.target.matches && e.target.matches('[role=button][data-act], [tabindex="0"][data-act]') && e.target;
  if (rb && rb.tagName !== 'BUTTON' && rb.tagName !== 'INPUT' && rb.tagName !== 'SELECT' && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); rb.click(); }
});
// moving to another page: the dialog, the menu and the notice of the page left go with it
window.addEventListener('hashchange', () => { closeDialog(); closeMenu(); clearNotice(); });

/** A folder picker from the dialog plugin; resolves to a path or null. */
export async function pickFolder() {
  const d = window.__TAURI__ && window.__TAURI__.dialog;
  if (!d) return null;
  return await d.open({ directory: true, multiple: false });
}

export async function saveFile(defaultPath, filter = { name: 'Markdown', extensions: ['md'] }) {
  const d = window.__TAURI__ && window.__TAURI__.dialog;
  if (!d) return null;
  return await d.save({ defaultPath, filters: [filter] });
}

/** A file picker for one file of a kind; resolves to a path or null. */
export async function pickFile(filter) {
  const d = window.__TAURI__ && window.__TAURI__.dialog;
  if (!d) return null;
  return await d.open({ multiple: false, directory: false, filters: [filter] });
}

// ---------- the pins ----------
// the ✕ beside a pinned project on the shelf (shelf.js)
action('pin-off', async (el) => {
  if (await attempt(() => call('project_pin', { key: el.dataset.key, on: false })) === undefined) return;
  call('projects', { days: 30 }).then(drawPins).catch(() => {});
  document.dispatchEvent(new CustomEvent('hm:unpinned', { detail: el.dataset.key }));
});
