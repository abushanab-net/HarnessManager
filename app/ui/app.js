// Starts the window: icons, navigation, search, and live refresh after background imports.

import { S, render, go, call, setAppUpdates, setFresh, loadState, toast, drawPins, editing, shown, onShown, drawNeeds } from './core.js';
import { brandMark } from './lib.js';
import './accounts.js';
import './home.js';
import { setSelfUpdate, whatsNew } from './settings.js';
import { refreshProjects } from './projects.js';
import './sessions.js';
import './routing.js';
import './prompts.js';
import './cli.js';
import './mcp.js';
import './skills.js';
import './apps.js';
import './guide.js';
import './computers.js';
import './computers-page.js';
import './palette.js';

document.documentElement.dataset.theme = 'dark';
document.getElementById('brand-mark').innerHTML = brandMark(26, true); // the Interlocking H in one ink, on the accent tile

// moving to another page draws it (core.js closes the dialog, the menu and the notice of the page left)
window.addEventListener('hashchange', () => render());

const find = document.getElementById('find');
find.addEventListener('input', () => { if (S.route.view === 'accounts') render(); else if (S.pageFind) S.pageFind(find.value); });
find.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && S.route.view !== 'accounts' && !S.pageFind) { go('sessions', { q: find.value }); find.value = ''; }
});

// the backend imports usage in the background, and the folder watcher refreshes the index, and both say when done
const ev = window.__TAURI__ && window.__TAURI__.event;
// A session being written refreshes about once a second, and a page's reads take seconds on a busy database, so the
// redraws are coalesced: one at a time, at least four seconds apart, and one more afterwards if events kept coming.
// Queueing a render per event made the renders pile up behind each other and held every other call for half a minute.
let redraw, drawing = false, again = false, lastDraw = 0;
const redrawSoon = () => {
  clearTimeout(redraw);
  redraw = setTimeout(async () => {
    if (drawing) { again = true; return; }
    drawing = true;
    try {
      if (editing()) S.dirty = true; // a dialog, or a name being typed, stays as it is; the page catches up when it closes
      else if (S.route.view === 'sessions' && S.route.params.list === 'projects') await refreshProjects(); // the tiles and rows take the new numbers where they are
      else await render(true);
    } finally { drawing = false; lastDraw = Date.now(); if (again) { again = false; redrawSoon(); } }
  }, Math.max(250, 4000 - (Date.now() - lastDraw)));
};
// hidden in the tray, the window draws nothing: it remembers that it is stale and draws once when it is shown again
let stale = false;
const refreshed = async () => {
  if (!(await shown())) { stale = true; return; }
  stale = false; setFresh();
  if (['home', 'accounts', 'account', 'usage', 'projects', 'sessions'].includes(S.route.view)) redrawSoon();
};
if (ev) ev.listen('refreshed', () => { S.usageAt = Date.now(); refreshed(); });
if (ev) onShown(() => { if (stale) { stale = false; refreshed(); } });

// tools with a newer version: from the last check now, and from the check at launch when it finishes
// (through the shared loader: this answer may be the one that carries the first-run report)
loadState().then((st) => { setAppUpdates(st.app_updates); const v = document.getElementById('nav-version'); if (v) v.textContent = 'v' + st.version; }).catch(() => {});
// a newer Harness Manager found by an earlier check: the dot on Settings
call('self_latest').then((v) => v && setSelfUpdate(v)).catch(() => {});
// the pinned projects: kept in S.pins for the pages that will draw their shelf (core.js drawPins)
call('projects', { days: 30 }).then(drawPins).catch(() => {});
S.usageAt = Date.now();
if (ev) ev.listen('app-updates', (e) => setAppUpdates(e.payload));
// a new Harness Manager: Settings › Updates offers it, and the notice opens that section; the hourly check also
// withdraws an offer that is no longer one. With Install updates automatically on, the event also says where the
// install stands: waiting (and why), about to run, running.
let told;
const said = new Set(), openUpdates = { label: 'Open Updates', act: 'go-settings-updates' };
if (ev) ev.listen('self-update', (e) => {
  const v = e.payload, a = v.version && v.auto;
  const step = !v.version ? '' : !a ? 'offer' : a.state === 'installing' ? 'installing' : a.why.length ? 'waiting' : 'clear';
  setSelfUpdate(v);
  if (S.route.view === 'settings') render(true);
  const key = `${v.version} ${step}`;
  if (key === told) return;
  told = key;
  // the offer and the wait are said once per version; that the app is about to close, every time it is
  if (!step || (said.has(key) && (step === 'offer' || step === 'waiting'))) return;
  said.add(key);
  if (step === 'installing') toast(`Installing Harness Manager ${v.version}. It closes and opens again.`);
  else if (step === 'clear') toast(`Harness Manager ${v.version} installs in about a minute. It closes and opens again.`, false, openUpdates);
  else if (step === 'waiting') toast(`Harness Manager ${v.version} is downloaded. It installs when nothing is in the way.`, false, openUpdates);
  else toast(`Harness Manager ${v.version} is available.`, false, openUpdates);
});

// open consoles change without any file being written; look again every minute on the accounts list
setInterval(async () => { if (S.route.view === 'accounts' && !document.getElementById('dialog-root').innerHTML && await shown()) render(true); }, 60000);

// the sessions' states from their hooks: the backend reads them every second and says when one changes; the
// Overview lists the ones waiting and a session's page shows its request and reply box, so they are drawn again
const needsRedraw = () => { if (['home', 'session'].includes(S.route.view) && !editing()) render(true); };
call('needs').then((l) => drawNeeds(l, needsRedraw)).catch(() => {});
if (ev) ev.listen('needs', (e) => drawNeeds(e.payload, needsRedraw));
// a session that stopped at its account's limit: where it continues, or why it stays (switch.rs)
if (ev) ev.listen('switched', (e) => toast(e.payload.text, !e.payload.ok));

// the limits popup by the tray icon opens this window at an account
if (ev) ev.listen('navigate', (e) => { location.hash = e.payload; });

render();
// the first start after an update: what the versions since the last one changed
whatsNew().catch(() => {});
