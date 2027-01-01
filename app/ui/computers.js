// Across computers: the computer switcher in the top bar (this computer's name, a dot per computer, and the menu of
// your computers), the "All computers · This computer" choice, and the helpers
// every page uses to draw per-computer data (dots, names). The operations (computers_status,
// computers_now, computers_set and the per-computer fields of home, sessions, projects and live) come from the sync
// core; until it is there, an "unknown operation" answer reads as "sync off, no peers", so every page draws as today.
// The direct connection: the pairing dialog (computers_pair_start | cancel | join and the computers-pairing event),
// the transport line of a computer card, and a 10 s tick while a peer is connected. The hub: Join with a code…,
// Add a computer…, the recovery key dialogs (hub_join | hub_guest_* | hub_invite* | hub_start_over | ring_key_show | ring_key_enter), and the
// first-run choice "Add this computer to your others". The dialogs are drawn as the reference draws them. Phones:
// Pair a phone… (a QR code, then the phone's three words and its grants to approve), as the S24 frames draw it.

import { S, call, action, render, go, openMenu, openDialog, closeDialog, dlgHead, toast, notice, changed, confirmDialog, pickFolder, mutate, redrawLive, shown } from './core.js';
import { esc, dur, icon } from './lib.js';
import { trackSync, syncing, closeSync, syncHint, syncMenuHead, drawSync } from './sync-progress.js';

const OFF = { mode: 'off', folder: '', this: null, peers: [], last_run: null, error: null };
const unknownOp = (e) => /unknown operation/i.test(String(e));

/** computers_status, or the "off" state while the sync core is not there; kept in S.cache.computers for the page. */
export async function computersStatus() {
  let c;
  try { c = await call('computers_status'); } catch (e) { if (!unknownOp(e)) throw e; c = OFF; }
  c = { ...OFF, ...c, peers: c.peers || [], at: Date.now() };
  c.this = { id: '', name: (S.state && S.state.computer) || 'this computer', ...(c.this || {}) };
  S.cache.computers = c;
  trackSync(c);
  redrawLive();
  drawChip(c); // every fresh read redraws the chip, so a page's own read never leaves it behind a stale one
  return c;
}
/** Computers paired directly are the way in use: no folder and no hub. The setting alone is not enough, as phones need it too. */
export const directOn = (c) => !!c && c.mode === 'off' && !!c.direct_connection && (c.peers || []).some((p) => p.direct);
// sync is on, or was: the other computers' history is here
export const syncOn = (c) => !!c && (c.mode !== 'off' || (c.peers || []).length > 0);
/** What adds a computer to the way in use: `{label, act}`; nothing for a folder (the other computer picks it) or a hub this one cannot read. */
export const addWay = (c) => (!c || c.mode === 'off' ? { label: 'Pair a computer…', act: 'pair' } : c.mode === 'hub' && c.hub && c.hub.joined && c.hub.ring && !c.hub.rejoin ? { label: 'Add a computer…', act: 'hub-invite' } : null);
/** Every computer, this one first. */
export const computers = (c) => (c ? [c.this, ...c.peers] : []);
export const nameOf = (c, id) => (computers(c).find((d) => d.id === id) || {}).name || id || '';
/** A session (its row) from another computer: its account, its login and its log file are that computer's. Every link to
 * a session asks this. With no status read (yet), the settings say which computer this one is. */
export const isRemote = (s, c = S.cache.computers) => { const me = (c && c.this && c.this.id) || ((S.state && S.state.settings) || {}).device_id; return !!(me && s.device && s.device !== me); };
/** Connected directly, or heard from (through any transport) within three minutes. */
export const heardOn = (d, now) => !!(d.connected || (d.last_seen && now - d.last_seen < 180000));
/** How a peer is reached now: "direct · mDNS · connected", "relayed through <name>",
 *  "hub · connected", "folder · heard 40 s ago"… */
export function transportLine(c, d) {
  if (c.mode === 'off') return d.connected ? `direct · ${d.path === 'address' && d.address ? d.address : 'mDNS'} · connected` : d.path === 'relay' && d.relayed_by ? `relayed through ${nameOf(c, d.relayed_by)}` : 'not reachable';
  const via = d.transport === 'hub' ? 'hub' : 'folder';
  return `${via} · ${d.last_seen ? (via === 'hub' && heardOn(d, Date.now()) ? 'connected' : 'heard ' + ago(d.last_seen)) : 'not heard from yet'}`;
}
/** A computer's colour follows its place in the list: this one teal, then sand, iris, amber. */
export const colorIdx = (c, id) => Math.max(0, computers(c).findIndex((d) => d.id === id)) % 4;
/** A computer in a list of names: one named as another is told apart by when it was last heard (this computer before it
 * was reinstalled keeps its name). */
export const listName = (c, d) => { const n = d.name || d.id; return computers(c).some((o) => o !== d && (o.name || '').toLowerCase() === n.toLowerCase()) ? `${n}, ${d.last_seen ? 'last heard ' + ago(d.last_seen) : 'not heard from yet'}` : n; };
export const cdot = (c, id, title, cls = '') => `<i class="cdot c${colorIdx(c, id)} ${cls}" title="${esc(title || nameOf(c, id))}"></i>`;

// ---------- All computers · This computer · one other computer, remembered on this computer ----------
const SCOPE_KEY = 'hm.scope';
/** Whose numbers Today shows: 'all', 'here', or the id of one other computer. */
export const scope = () => { try { return localStorage.getItem(SCOPE_KEY) || 'all'; } catch { return 'all'; } };
export const setScope = (v) => { try { localStorage.setItem(SCOPE_KEY, v); } catch {} };
/** A scope as the backend reads it and as the page names it: `v` is 'all', 'here' or another computer's id. A
 * computer that was forgotten since it was chosen reads as every computer. */
export const scopeOf = (c, v) => (v === 'here' || (c && (c.peers || []).some((d) => d.id === v)) ? v : 'all');
export const scopeName = (c, v) => (scopeOf(c, v) === 'all' ? 'All computers' : v === 'here' ? 'This computer' : nameOf(c, v));
/** The menu that picks a scope: every computer, this one, then each other computer by its name. */
export const scopeItems = (c, cur, set) => [['all', `All computers (${computers(c).length})`], ['here', `This computer (${(c && c.this && c.this.name) || (S.state && S.state.computer) || 'this computer'})`], ...((c && c.peers) || []).map((d) => [d.id, listName(c, d)])]
  .map(([v, label]) => ({ label, on: scopeOf(c, cur) === v, testid: 'scope-' + v, run: () => set(v) }));
action('scope', (el) => { setScope(el.dataset.v); render(); });

// ---------- the computer switcher in the top bar ----------
const ago = (t) => (Date.now() - t < 60000 ? 'just now' : dur(Date.now() - t) + ' ago');
/** Inside the switcher, beside this computer's name: a dot per computer in its colour (the name and when it was heard
 *  on hover), dimmed when not heard from within three minutes, then "N computers" for a screen reader, with the last
 *  sync round on hover; hidden with sync off. The menu says each computer's state in words. */
function drawChip(c) {
  drawSync();
  const el = document.getElementById('pcs');
  if (!el) return;
  el.hidden = !syncOn(c);
  if (el.hidden) return;
  const now = Date.now(), n = computers(c).length;
  el.innerHTML = computers(c).map((d) => cdot(c, d.id, `${d.name}${d === c.this ? ' · this computer' : d.last_seen ? ' · heard ' + ago(d.last_seen) : ' · not heard from yet'}`, d === c.this || heardOn(d, now) ? 'on' : '')).join('')
    + `<span title="${c.last_run ? 'synced ' + ago(c.last_run) : 'not synced yet'}">${n} ${n === 1 ? 'computer' : 'computers'}</span>`;
}
/** The switcher's menu: your computers with whether each is online and what runs there, then Sync now (with sync on),
 *  Add or Pair a computer… and the Computers page. A computer's row opens that page, where its card is. */
const press = (act) => { const b = Object.assign(document.createElement('button'), { hidden: true }); b.dataset.act = act; document.body.append(b); b.click(); b.remove(); };
action('computer-menu', async (el) => {
  const c = S.cache.computers || await computersStatus().catch(() => null) || { ...OFF, this: { id: '', name: (S.state && S.state.computer) || 'this computer' } };
  const now = Date.now(), n = (d) => (d.running || []).length, runs = (d) => (n(d) ? `, ${n(d)} running` : '');
  const add = addWay(c), mine = (S.state ? S.state.profiles.reduce((s, p) => s + p.running.length, 0) : 0);
  const row = (d, here) => ({ html: `${icon(here ? 'monitor' : 'laptop')}<span class="trunc">${esc(d.name)}</span>`, testid: here ? 'pcm-this' : 'pcm-' + d.id,
    hint: here ? `this computer${mine ? `, ${mine} running` : ''}` : syncHint(d.id) || (heardOn(d, now) ? 'online' + runs(d) : d.last_seen ? 'last heard ' + ago(d.last_seen) : 'not heard from yet'), run: () => go('computers') });
  openMenu(el, [...(syncing() ? [{ top: syncMenuHead() }] : []), { head: 'Your computers' }, row(c.this, true), ...c.peers.map((d) => row(d, false)), { sep: true },
    ...(syncOn(c) ? [{ html: icon('refresh') + 'Sync now', hint: c.last_run ? 'synced ' + ago(c.last_run) : 'not synced yet', testid: 'pcm-sync', run: () => press('computers-now') }] : []),
    ...(add ? [{ html: icon('plus') + add.label, testid: 'pcm-pair', run: () => press(add.act) }] : []),
    { html: icon('settings') + 'Computers and sync…', testid: 'pcm-page', run: () => go('computers') }]);
});

// after a page is drawn, and once a minute: the status the page read, or a fresh one
document.addEventListener('rendered', () => { const c = S.cache.computers; (c && Date.now() - c.at < 5000 ? Promise.resolve(c) : computersStatus()).then(drawChip).catch(() => {}); });
action('sync-close', () => { closeSync(); render(); });
// every 10 s while the direct connection is on, a peer is connected (presence arrives every 10 s) or a history is read, else once a minute;
// a 'presence' event lets a page redraw what moved (Running now, the computer cards) without drawing itself again
let tick = 0;
const live = () => !!(syncing() || (S.state && S.state.settings && S.state.settings.direct_connection) || (S.cache.computers || OFF).peers.some((p) => p.connected));
setInterval(async () => {
  if (!(await shown()) || (++tick % 6 && !live())) return;
  const was = live(); // the look that finds the last history read is drawn too
  computersStatus().then((c) => { drawChip(c); if (was || live()) document.dispatchEvent(new CustomEvent('presence', { detail: c })); }).catch(() => {});
}, 10000);

// ---------- the dialogs' parts, as the reference draws them ----------
const field = (id, label, extra = '', hint = '') => `<div class="form-field"><label for="${id}">${label}</label><input id="${id}" ${extra}>${hint ? `<span class="muted">${hint}</span>` : ''}</div>`;
const errLine = (id) => `<p class="b-danger" id="${id}" data-testid="${id}" role="alert" hidden></p>`;
const foot = (buttons) => `<div class="modal-foot"><span class="acts">${buttons}</span></div>`;
const cancel = '<button class="btn-secondary" data-act="dialog-close">Cancel</button>';
const errText = (e) => String(e).replace(/^Error: /, '');
const fail = (errId, btnId, t) => { const err = document.getElementById(errId), btn = document.getElementById(btnId); err.textContent = t; err.hidden = false; if (btn && btn.isConnected) btn.disabled = false; };
const onEnter = (ids, okId) => { for (const id of ids) document.getElementById(id).addEventListener('keydown', (e) => { if (e.key === 'Enter') document.getElementById(okId).click(); }); };

// ---------- pairing: a six-digit code shown on one computer, typed on the other ----------
/** "482915" -> "482 915": digits only, six at most. */
const fmtCode = (v) => String(v).replace(/\D/g, '').slice(0, 6).replace(/^(\d{3})(\d)/, '$1 $2');
const mmss = (ms) => `${Math.max(0, Math.floor(ms / 60000))}:${String(Math.max(0, Math.floor((ms % 60000) / 1000))).padStart(2, '0')}`;
let pairing = null; // { code, timer } while a code is shown here
/** The dialog, on the Show a code or the Enter a code tab. */
export function pairDialog(tab = 'show') {
  const body = tab === 'show'
    ? `<div class="b-dialog-content" id="pair-show-body" data-testid="pair-show-body"><p class="muted">Asking for a code…</p></div>${foot(`<button class="btn-secondary" data-act="dialog-close" data-testid="pair-cancel">Cancel</button>`)}`
    : `${field('pair-code-in', 'Code', 'class="mono" inputmode="numeric" autocomplete="off" placeholder="482 915" maxlength="7" aria-label="The six-digit code" data-testid="pair-code-in"', 'The six digits shown on the other computer, under Pair a computer… › Show a code.')}
      ${field('pair-host', 'Address (another network)', 'class="mono" placeholder="name:port" autocomplete="off" aria-label="Address of the other computer" data-testid="pair-host"', 'Only for a computer not on this network: the address shown under its code (a VPN name and port).')}
      ${errLine('pair-error')}${foot(`${cancel}<button class="btn-primary" id="pair-join" data-testid="pair-join">Pair</button>`)}`;
  openDialog(`${dlgHead('Pair a computer')}
    <nav class="page-tabs" data-testid="pair-tabs" aria-label="Pairing"><button class="filter-chip ${tab === 'show' ? 'active' : ''}" aria-pressed="${tab === 'show'}" data-act="pair-tab" data-v="show" data-testid="pair-show">Show a code</button><button class="filter-chip ${tab === 'enter' ? 'active' : ''}" aria-pressed="${tab === 'enter'}" data-act="pair-tab" data-v="enter" data-testid="pair-enter">Enter a code</button></nav>${body}`,
  { onClose: () => { if (pairing) { clearInterval(pairing.timer); pairing = null; call('computers_pair_cancel').catch(() => {}); } }, size: 'sm', label: 'Pair a computer' });
  if (tab === 'show') showCode();
  else {
    const inp = document.getElementById('pair-code-in');
    inp.addEventListener('input', () => { inp.value = fmtCode(inp.value); });
    onEnter(['pair-code-in', 'pair-host'], 'pair-join');
    document.getElementById('pair-join').onclick = joinCode;
  }
}
async function showCode() {
  const el = document.getElementById('pair-show-body');
  let r;
  try { r = await call('computers_pair_start'); } catch (e) { if (el.isConnected) el.innerHTML = `<p class="b-danger" data-testid="pair-error">${esc(errText(e))}</p>`; return; }
  if (!el.isConnected) { call('computers_pair_cancel').catch(() => {}); return; } // the dialog went while asking
  el.innerHTML = `<span>On the other computer: Computers › Pair a computer… › Enter a code, and type</span>
    <strong class="b-pair-code" data-testid="pair-code">${esc(fmtCode(r.code))}</strong>
    <span class="muted">Good for <span id="pair-left" data-testid="pair-left">${mmss(r.expires_at - Date.now())}</span> · on another network, enter this address with the code:</span><span class="mono" data-testid="pair-host-hint">${esc(r.host_hint || '')}</span>
    <div class="fw-notice" data-testid="fw-notice" hidden></div>`;
  fwNotice(el.querySelector('[data-testid=fw-notice]'));
  const timer = setInterval(() => {
    const left = document.getElementById('pair-left');
    if (!left) return clearInterval(timer);
    const ms = r.expires_at - Date.now();
    if (ms > 0) return (left.textContent = mmss(ms));
    clearInterval(timer);
    if (pairing && pairing.timer === timer) pairing = null;
    el.innerHTML = `<strong class="b-pair-code" data-testid="pair-error">Code expired</strong><div class="page-actions"><button class="btn-secondary" data-act="pair-tab" data-v="show">Show a new code</button></div>`;
  }, 1000);
  pairing = { code: r.code, timer };
}
async function joinCode() {
  const code = document.getElementById('pair-code-in').value.replace(/\D/g, ''), host = document.getElementById('pair-host').value.trim();
  if (code.length !== 6) return fail('pair-error', 'pair-join', 'Enter the six digits shown on the other computer.');
  const btn = document.getElementById('pair-join');
  btn.disabled = true; document.getElementById('pair-error').hidden = true;
  try {
    const st = await call('computers_pair_join', { code, ...(host ? { host } : {}) });
    const peer = ((st && st.peers) || []).reduce((a, p) => (!a || (p.paired_at || 0) > (a.paired_at || 0) ? p : a), null);
    closeDialog();
    toast(peer ? `Paired with ${peer.name}` : 'Paired');
    await changed(); // the new card is on the Computers page
    document.querySelector(peer ? `[data-testid="computer-${CSS.escape(peer.id)}"]` : '[data-testid=computer-cards]')?.scrollIntoView({ block: 'nearest' });
  } catch (e) { fail('pair-error', 'pair-join', errText(e)); }
}
action('pair', () => pairDialog('show'));
action('pair-tab', (el) => pairDialog(el.dataset.v));
// the other computer joined with the code shown here (or the pairing failed): say so, then the page catches up
const ev = window.__TAURI__ && window.__TAURI__.event;
if (ev) ev.listen('computers-pairing', (e) => {
  const r = e.payload || {}, el = document.getElementById('pair-show-body');
  if (el && pairing) {
    clearInterval(pairing.timer); pairing = null;
    el.innerHTML = r.ok ? `<p class="b-good" id="pair-done" data-testid="pair-done">Paired with ${esc((r.peer || {}).name || 'the other computer')}.</p>` : `<p class="b-danger" data-testid="pair-error">${esc(r.error || 'The pairing failed.')}</p>`;
    if (r.ok) setTimeout(() => { if (document.getElementById('pair-done')) closeDialog(); }, 1500);
  } else if (r.ok) toast(`Paired with ${(r.peer || {}).name || 'another computer'}`);
  if (r.ok) changed();
});

/** Windows Firewall likely refuses this app on the network the phone or computer would use (the core's verdict):
 * said under the code, with Allow on this network… (one UAC prompt, a rule for this app on Private networks only) when
 * the network is Private; on a Public or managed one, what to change instead (firewall_check | firewall_allow). */
async function fwNotice(box) {
  let v;
  try { v = await call('firewall_check'); } catch { return; }
  if (!box || !box.isConnected || !v || !v.blocked) return;
  const draw = (v, err) => {
    box.hidden = false;
    if (!v.blocked) { box.innerHTML = '<p class="b-good" data-testid="fw-ok">Windows Firewall now lets them in on this network.</p>'; return; }
    box.innerHTML = v.fixable
      ? `<p><b>Windows Firewall blocks Harness Manager on this network</b>, so a phone or another computer cannot reach it.</p>${err ? `<p class="b-danger" role="alert" data-testid="fw-error">${esc(err)}</p>` : ''}<button class="btn-secondary" data-testid="fw-allow">Allow on this network…</button>`
      : v.profile === 'Public'
        ? '<p><b>Windows treats this network as Public</b> and its firewall blocks Harness Manager here. If this is your home network, set it to Private in Windows Settings › Network & internet, then show a new code.</p>'
        : '<p><b>Windows Firewall blocks Harness Manager on this managed network.</b> Ask its administrator to allow Harness Manager.</p>';
    const b = box.querySelector('[data-testid=fw-allow]');
    if (b) b.onclick = async () => {
      b.disabled = true; b.textContent = 'Waiting for Windows…';
      try { draw(await call('firewall_allow')); } catch (e) { draw(v, errText(e)); }
    };
  };
  draw(v);
}

// ---------- pairing a phone: a QR code and its six digits here; the phone proves the code, then this computer checks
// the three words and approves it with its grants (phones_pair_start | status | approve | refuse | cancel and the
// phones-pairing event) ----------
/** What a phone may do, in the order the dialog and the Phones list show them; Control is off unless ticked. */
export const GRANTS = [
  ['summaries', 'Summaries', 'Limits, usage, and that a request waits; not what it asks', true],
  ['transcripts', 'Transcripts', 'What sessions said and did, and what a request asks', true],
  ['control', 'Control', 'Answer requests and reply to a session (both with Transcripts), and stop a running turn. Off unless you tick it.', false],
];
export const PLATFORM = { ios: 'iOS', android: 'Android' };
let phone = null; // { r: the start's answer, st: the status now, timer } while the dialog is open
function phonePairDialog() {
  openDialog(`${dlgHead('Pair a phone')}<div class="ph-pair" data-testid="phone-pair-body">
      <div class="ph-step" data-testid="phone-pair-code"><h3><span class="n">1</span>Scan or type the code</h3><p class="muted">Asking for a code…</p></div>
      <div class="ph-step" data-testid="phone-pair-ask"><h3><span class="n">2</span>Check and approve</h3><p class="muted">When the phone has used the code, its name and three words show here.</p></div></div>
    <div class="fw-notice" data-testid="fw-notice" hidden></div>
    <div class="modal-foot" id="phone-pair-foot"><span id="phone-pair-left" data-testid="phone-pair-left"></span><span class="acts"><button class="btn-secondary" data-act="dialog-close" data-testid="phone-pair-close">Cancel</button></span></div>`,
  { onClose: () => { if (phone) { clearInterval(phone.timer); const { attempt } = phone.r, open = ['waiting', 'confirm'].includes(phone.st.state); phone = null; if (open) call('phones_pair_cancel', { attempt }).catch(() => {}); } }, size: 'ph', label: 'Pair a phone' });
  phoneStart();
}
async function phoneStart() {
  const el = document.querySelector('[data-testid=phone-pair-code]');
  let r;
  try { r = await call('phones_pair_start'); } catch (e) { if (el && el.isConnected) phoneShow({ state: 'failed', error: errText(e) }); return; }
  if (!el.isConnected) { call('phones_pair_cancel', { attempt: r.attempt }).catch(() => {}); return; } // the dialog went while asking
  // the addresses the QR code carries, in the order the phone tries them: the first to type, the others smaller
  const [first, ...more] = r.hosts || [r.host_hint];
  el.innerHTML = `<h3><span class="n">1</span>Scan or type the code</h3>
    <div class="ph-qr" data-testid="phone-qr" role="img" aria-label="QR code for the phone">${r.qr_svg || ''}<span class="used">✓ Code used</span></div>
    <p>On the phone: Harness Manager › Pair with a computer. Or type <b class="mono" data-testid="phone-code">${esc(fmtCode(r.code))}</b> and the address <b class="mono" data-testid="phone-address">${esc(first || '')}</b>${more.length ? ` <span class="muted ph-more" data-testid="phone-address-more">(or ${more.map((h) => `<span class="mono">${esc(h)}</span>`).join(', ')})</span>` : ''}.</p>
    <p class="muted">Open 2 minutes, 3 tries. Same network${S.state && S.state.settings && S.state.settings.phones_via_hub ? ', or through your hub' : ''}.</p>`;
  phone = { r, st: { state: 'waiting' }, timer: setInterval(phoneTick, 1000) };
  phoneTick();
  fwNotice(document.querySelector('.ph-pair ~ [data-testid=fw-notice]'));
}
/** The time left in the foot; at zero a code nobody used, or a phone not approved yet, has expired. */
function phoneTick() {
  const left = document.getElementById('phone-pair-left');
  if (!phone || !left) return;
  const ms = phone.r.expires_at - Date.now();
  if (ms > 0) left.textContent = `${mmss(ms)} left`;
  else { const { attempt } = phone.r; phoneShow({ attempt, state: 'expired' }); call('phones_pair_cancel', { attempt }).catch(() => {}); }
}
/** The dialog for a status: waiting, confirm (the phone, the words, the grants), or how it ended. */
function phoneShow(st) {
  const ask = document.querySelector('[data-testid=phone-pair-ask]'), foot = document.querySelector('#phone-pair-foot .acts');
  if (!ask || (phone && phone.st.state === st.state)) return; // the approve's answer and its event say the same
  if (phone) phone.st = st;
  const ended = !['waiting', 'confirm'].includes(st.state);
  if (ended && phone) { clearInterval(phone.timer); document.getElementById('phone-pair-left').textContent = ''; }
  document.querySelector('[data-testid=phone-qr]')?.classList.toggle('done', ['confirm', 'paired', 'refused'].includes(st.state)); // the phone used the code
  const p = st.phone || {}, who = esc(p.name || 'The phone'), again = '<button class="btn-secondary" data-act="phone-pair" data-testid="phone-pair-again">Show a new code</button>';
  const close = (t = 'Close') => `<button class="btn-secondary" data-act="dialog-close" data-testid="phone-pair-close">${t}</button>`;
  const end = (cls, text) => `<h3><span class="n">2</span>Check and approve</h3><p class="${cls}" data-testid="phone-pair-result" ${cls === 'b-danger' ? 'role="alert"' : ''}>${text}</p>`;
  if (st.state === 'waiting') return;
  if (st.state === 'confirm') {
    ask.innerHTML = `<h3><span class="n">2</span><span><span data-testid="phone-name">${who}</span> wants access${p.platform ? ` <span class="muted">· ${esc(PLATFORM[p.platform] || p.platform)}</span>` : ''}</span></h3>
      <p>Check the phone shows the same words:</p>
      <div class="ph-words" data-testid="phone-words">${(st.words || []).map((w) => `<span>${esc(w)}</span>`).join('')}</div>
      ${GRANTS.map(([k, t, d, on]) => `<label class="check-row ph-grant"><input type="checkbox" data-grant="${k}" ${on ? 'checked' : ''} data-testid="phone-grant-${k}"><span><b>${t}</b>${esc(d)}</span></label>`).join('')}
      ${errLine('phone-pair-error')}`;
    foot.innerHTML = `<button class="btn-secondary negT" id="phone-refuse" data-testid="phone-refuse">Refuse</button><button class="btn-primary" id="phone-approve" data-testid="phone-approve">Approve</button>`;
    const go = (run) => async () => {
      for (const b of foot.querySelectorAll('button')) b.disabled = true;
      try { phoneShow(await run()); }
      catch (e) { fail('phone-pair-error', null, errText(e)); for (const b of foot.querySelectorAll('button')) b.disabled = false; }
    };
    // the decision names the attempt whose words are on screen, so it can never land on another phone's
    document.getElementById('phone-approve').onclick = go(() => call('phones_pair_approve', { attempt: st.attempt, grants: Object.fromEntries([...ask.querySelectorAll('[data-grant]')].map((i) => [i.dataset.grant, i.checked])) }));
    document.getElementById('phone-refuse').onclick = go(() => call('phones_pair_refuse', { attempt: st.attempt }));
    return document.getElementById('phone-approve').focus();
  }
  if (st.state === 'paired') {
    ask.innerHTML = end('b-good', `Paired with ${who}. Its grants are in the Phones list, where you can change them.`);
    foot.innerHTML = close('Done');
    changed(); // the phone is in the Phones list
  } else if (st.state === 'refused') { ask.innerHTML = end('muted', `${who} was refused. It gets nothing from this computer.`); foot.innerHTML = close() + again; }
  else if (st.state === 'expired') { ask.innerHTML = end('b-danger', 'The code expired. Nothing was paired.'); foot.innerHTML = close() + again; }
  else { ask.innerHTML = end('b-danger', esc(st.error || 'The pairing failed. Nothing was paired.')); foot.innerHTML = close() + again; }
  foot.querySelector('button:last-child')?.focus();
}
action('phone-pair', phonePairDialog);
// a phone used the code, or the pairing ended: the dialog follows; with the dialog closed, a pairing is said once
if (ev) ev.listen('phones-pairing', (e) => {
  const st = e.payload || {};
  if (phone && document.querySelector('[data-testid=phone-pair-ask]')) { if (st.attempt === phone.r.attempt) phoneShow(st); } // another attempt's news is not this dialog's
  else if (st.state === 'paired') { toast(`Paired with ${(st.phone || {}).name || 'a phone'}`); changed(); }
});

// ---------- the hub: joining with a code, inviting, the recovery key ----------
const hubOf = () => ((S.cache.computers || {}).hub || {});
/** "ABCDEFGH…" -> "ABCD EFGH …": the recovery key as typed, in groups of four. */
const fmtRing = (v) => String(v).toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 32).replace(/(.{4})(?=.)/g, '$1 ');
/** After a hub is joined or an encrypted folder chosen: the recovery key once, on the computer that made it; the Enter
 * dialog on one that has none. Whether a dialog was opened. */
export function afterJoin(st) {
  const h = (st && st.hub) || {}, f = (st && st.folder_sealed) || {};
  if (h.ring && !h.ring_shown && (h.joined || f.on)) ringShowDialog(true);
  else if ((h.joined && !h.ring) || (f.on && !f.key)) ringEnterDialog();
  else return false;
  return true;
}
const hubUrlField = () => field('hub-url', 'Hub address', `class="mono" type="text" inputmode="url" value="${esc(hubOf().url || '')}" placeholder="hub.example.com" autocomplete="off" spellcheck="false" aria-label="Hub address" data-testid="hub-url-in"`);
const wordsRow = (words, testid) => `<div class="ph-words" data-testid="${testid}">${(words || []).map((w) => `<span>${esc(w)}</span>`).join('')}</div>`;
/** The first computer: the hub's address and its setup key (HUB_ADMIN_TOKEN on the server); the recovery key is shown after. */
function hubSetupDialog() {
  openDialog(`${dlgHead('Set up your hub')}${hubUrlField()}
    ${field('hub-admin', 'Setup key', 'class="mono" type="password" autocomplete="off" aria-label="The hub\'s setup key" data-testid="hub-admin"', 'The HUB_ADMIN_TOKEN on the server where you installed the hub. Only the first computer needs it.')}${leavesFolder()}
    ${errLine('hub-error')}${foot(`${cancel}<button class="btn-primary" id="hub-ok" data-testid="hub-ok">Set up</button>`)}`, { size: 'sm', label: 'Set up your hub' });
  onEnter(['hub-url', 'hub-admin'], 'hub-ok');
  document.getElementById('hub-ok').onclick = async () => {
    const url = document.getElementById('hub-url').value.trim(), admin = document.getElementById('hub-admin').value.trim();
    if (!url || !admin) return fail('hub-error', 'hub-ok', 'Enter the hub address and its setup key.');
    document.getElementById('hub-ok').disabled = true; document.getElementById('hub-error').hidden = true;
    try {
      const st = await call('hub_join', { url, admin_token: admin });
      closeDialog();
      toast(`Joined ${((st || {}).hub || {}).url || url}`);
      await changed();
      afterJoin(st);
    } catch (e) { fail('hub-error', 'hub-ok', errText(e)); }
  };
}
/** On a computer that syncs through a folder: what joining a hub ends. */
const leavesFolder = () => ((S.cache.computers || OFF).mode === 'folder' ? `<p class="b-warn" data-testid="join-folder">Joining turns off the shared folder on this computer, with the copies of backups and archived sessions in it. Move your other computers to the hub too. Files already in the folder stay there${((S.cache.computers || {}).folder_sealed || {}).on ? ', encrypted' : ' and can be read'}.</p>` : '');
/** Join with a code…: the address and the six digits, then the three words until the other computer approves. */
function hubJoinDialog() {
  let waiting = false, open = true;
  openDialog(`${dlgHead('Join a hub')}<div class="b-dialog-content" id="hub-join-body">${hubUrlField()}
    ${field('hub-code', 'Code', 'class="mono" inputmode="numeric" autocomplete="off" placeholder="482 915" maxlength="7" aria-label="The six-digit code" data-testid="hub-code"', 'On a computer already on the hub: Computers › Add a computer…')}${leavesFolder()}</div>
    ${errLine('hub-error')}${foot(`<button class="btn-secondary" data-act="hub-setup" data-testid="hub-setup">This is my first computer…</button>${cancel}<button class="btn-primary" id="hub-ok" data-testid="hub-ok">Join</button>`)}`,
  { size: 'sm', label: 'Join a hub', onClose: () => { open = false; if (waiting) call('hub_guest_cancel').catch(() => {}); } });
  const code = document.getElementById('hub-code'), ok = document.getElementById('hub-ok');
  code.addEventListener('input', () => { code.value = fmtCode(code.value); });
  onEnter(['hub-url', 'hub-code'], 'hub-ok');
  ok.onclick = async () => {
    const url = document.getElementById('hub-url').value.trim(), c = code.value.replace(/\D/g, '');
    if (!url) return fail('hub-error', 'hub-ok', 'Enter the hub address.');
    if (c.length !== 6) return fail('hub-error', 'hub-ok', 'Enter the six digits the other computer shows.');
    ok.disabled = true; document.getElementById('hub-error').hidden = true;
    let st;
    try { st = await call('hub_guest_start', { url, code: c }); } catch (e) { if (open) fail('hub-error', 'hub-ok', errText(e)); return; }
    if (!open) { call('hub_guest_cancel').catch(() => {}); return; }
    waiting = true;
    const body = document.getElementById('hub-join-body');
    ok.remove(); document.querySelector('[data-testid=hub-setup]')?.remove();
    body.innerHTML = '<p data-testid="hub-waiting">Waiting for the other computer…</p>';
    for (let said = false; open;) {
      if (st.words && !said) { said = true; body.innerHTML = `<p data-testid="hub-waiting">Approve this computer on the other one. It should show the same words:</p>${wordsRow(st.words, 'hub-words')}`; }
      await new Promise((r) => setTimeout(r, 1000));
      if (!open) return;
      try { st = await call('hub_guest_step'); } catch (e) {
        if (!open) return;
        waiting = false; open = false;
        call('hub_guest_cancel').catch(() => {});
        body.innerHTML = `<p class="b-danger" role="alert" data-testid="hub-ended">${esc(errText(e))}</p><div class="page-actions"><button class="btn-secondary" data-act="hub-join" data-testid="hub-again">Try again</button></div>`;
        return;
      }
      if (st.state === 'joined') {
        waiting = false;
        if (open) closeDialog();
        toast(`Joined ${((st.status || {}).hub || {}).url || url}`);
        await changed();
        return;
      }
    }
  };
}
/** Add a computer…: the code and the address, then who wants to join with the three words, to approve or reject. */
export async function inviteDialog() {
  let st = null, open = true;
  openDialog(`${dlgHead('Add a computer')}<div class="b-dialog-content" id="invite-body" data-testid="invite-body"><p class="muted">Asking the hub for a code…</p></div>${errLine('invite-error')}${foot('<button class="btn-secondary" data-act="dialog-close" data-testid="invite-close">Cancel</button>')}`,
    { size: 'sm', label: 'Add a computer', onClose: () => { open = false; if (st && ['waiting', 'confirm'].includes(st.state)) call('hub_invite_cancel', { attempt: st.attempt }).catch(() => {}); } });
  const el = document.getElementById('invite-body'), acts = document.querySelector('.modal-card .modal-foot .acts') || document.querySelector('.modal-card .modal-foot');
  const ended = (cls, text, again) => { el.innerHTML = `<p class="${cls}" data-testid="invite-result" ${cls === 'b-danger' ? 'role="alert"' : ''}>${text}</p>`; acts.innerHTML = `${again ? '<button class="btn-secondary" data-act="hub-invite" data-testid="invite-again">Show a new code</button>' : ''}<button class="btn-primary" data-act="dialog-close" data-testid="invite-close">${again ? 'Close' : 'Done'}</button>`; };
  let shown = '';
  const show = () => {
    if (st.state === shown) return;
    shown = st.state;
    const c = st.computer || {}, who = esc(c.name || 'A computer');
    if (st.state === 'waiting') {
      el.innerHTML = `<span>On the new computer, open Computers › Join with a code…, and enter:</span>
        <span class="mono" data-testid="invite-url">${esc((hubOf().url || '').replace(/^https:\/\//, ''))}</span><strong class="b-pair-code" data-testid="invite-code">${esc(fmtCode(st.code))}</strong>
        <span class="muted">Works once, for ten minutes. Keep this open: it asks you to approve the new computer.</span>`;
    } else if (st.state === 'confirm') {
      el.innerHTML = `<h3 data-testid="invite-who">${who} wants to join</h3><p>Check that it shows the same three words:</p>${wordsRow(st.words, 'invite-words')}<p class="muted">If you approve, it can read your synced history, and your API keys if you sync them.</p>`;
      acts.innerHTML = '<button class="btn-secondary negT" id="invite-refuse" data-testid="invite-refuse">Reject</button><button class="btn-primary" id="invite-approve" data-testid="invite-approve">Approve</button>';
      const go = (ask) => async () => {
        for (const b of acts.querySelectorAll('button')) b.disabled = true;
        document.getElementById('invite-error').hidden = true;
        try { st = await ask(); if (open) show(); changed(); }
        catch (e) { if (!open) return; fail('invite-error', null, errText(e)); for (const b of acts.querySelectorAll('button')) b.disabled = false; }
      };
      document.getElementById('invite-approve').onclick = go(() => call('hub_invite_approve', { attempt: st.attempt }));
      document.getElementById('invite-refuse').onclick = go(() => call('hub_invite_refuse', { attempt: st.attempt }));
    } else if (st.state === 'approved') ended('b-good', `${who} is on your hub. Its history arrives as it syncs.`);
    else if (st.state === 'refused') ended('muted', `${who} was rejected. It gets nothing.`, true);
    else ended('b-danger', esc(st.error || 'The invitation is over.'), true);
  };
  try {
    st = await call('hub_invite');
    if (!open) { call('hub_invite_cancel', { attempt: st.attempt }).catch(() => {}); return; }
    show();
  } catch (e) { if (open) ended('b-danger', esc(errText(e)), true); return; }
  // a step a second; one that fails (the network) is tried again, and the code's ten minutes end it
  while (open && ['waiting', 'confirm'].includes(st.state)) {
    await new Promise((r) => setTimeout(r, 1000));
    if (!open || !['waiting', 'confirm'].includes(st.state)) return;
    try { const next = await call('hub_invite_step', { attempt: st.attempt }); if (['waiting', 'confirm'].includes(st.state)) st = next; if (open) show(); } catch { /* tried again */ }
  }
}
/** Start the hub over…: everything on the hub goes, and this computer sets it up again with a new recovery key. */
export function hubStartOverDialog() {
  openDialog(`${dlgHead('Start the hub over')}<div class="b-dialog-content"><p>This removes every computer and everything stored on the hub. History already on each computer stays there, and is sent again after it joins.</p>
    <p>Afterwards, choose Add a computer… for each other computer to add it again. Phones that connect through the hub must be paired again.</p>
    ${field('hub-admin', 'Setup key', 'class="mono" type="password" autocomplete="off" aria-label="The hub\'s setup key" data-testid="hub-admin"', 'The HUB_ADMIN_TOKEN on the server where you installed the hub.')}</div>
    ${errLine('hub-error')}${foot(`${cancel}<button class="btn-secondary negT" id="hub-ok" data-testid="hub-ok">Empty the hub</button>`)}`, { size: 'sm', label: 'Start the hub over' });
  document.getElementById('hub-ok').onclick = async () => {
    const admin = document.getElementById('hub-admin').value.trim();
    if (!admin) return fail('hub-error', 'hub-ok', 'Enter the setup key.');
    document.getElementById('hub-ok').disabled = true; document.getElementById('hub-error').hidden = true;
    try {
      const st = await call('hub_start_over', { admin_token: admin });
      closeDialog();
      toast('The hub was started over');
      await changed();
      afterJoin(st);
    } catch (e) { fail('hub-error', 'hub-ok', errText(e)); }
  };
}
/** The recovery key, shown once at the first hub use (and again from the Computers page behind a confirm). */
const onFolder = () => (S.cache.computers || {}).mode === 'folder';
export async function ringShowDialog(first = false) {
  openDialog(`${dlgHead('Your recovery key')}<div class="b-dialog-content" id="ring-body" data-testid="ring-body"><p class="muted">Reading…</p></div>${foot('<button class="btn-primary" data-act="dialog-close" data-testid="ring-saved">I saved it in my password manager</button>')}`, { size: 'sm', label: 'Your recovery key' });
  const el = document.getElementById('ring-body'), where = onFolder() ? 'in your sync folder' : 'on your hub';
  try {
    const r = await call('ring_key_show');
    if (!el.isConnected) return;
    el.innerHTML = `<span>${first ? `This computer made the key that seals everything ${where}. ` : ''}Anyone who has this key can read what is ${where}. You need it only if you lose all your computers: keep it in your password manager.</span>
      <strong class="b-ring-key mono" data-testid="ring-key">${esc(r.key)}</strong><span class="muted">${onFolder() ? 'Enter it on each of your other computers when you choose this folder there.' : 'Your other computers get it when you approve them. The hub never sees it.'}</span>`;
  } catch (e) { if (el.isConnected) el.innerHTML = `<p class="b-danger" data-testid="hub-error">${esc(errText(e))}</p>`; }
}
/** Enter recovery key: the 8 groups of 4, typed or pasted; spaces, dashes and case do not matter. */
export function ringEnterDialog() {
  openDialog(`${dlgHead('Enter the recovery key')}
    ${field('ring-in', 'Recovery key', 'class="mono" autocomplete="off" placeholder="8 groups of 4" aria-label="The recovery key" data-testid="ring-in"', 'Case, spaces and dashes are ignored. A computer that has it shows it: Computers › ⋯ beside the way in use › Show the recovery key…')}
    ${errLine('ring-error')}${foot(`${cancel}<button class="btn-primary" id="ring-ok" data-testid="ring-ok">Save</button>`)}`, { size: 'sm', label: 'Enter the recovery key' });
  const inp = document.getElementById('ring-in');
  inp.addEventListener('input', () => { inp.value = fmtRing(inp.value); });
  onEnter(['ring-in'], 'ring-ok');
  document.getElementById('ring-ok').onclick = async () => {
    document.getElementById('ring-ok').disabled = true; document.getElementById('ring-error').hidden = true;
    try { await call('ring_key_enter', { key: inp.value }); closeDialog(); toast('The ring key is set'); changed(); }
    catch (e) { fail('ring-error', 'ring-ok', errText(e)); }
  };
}
// ---------- key sync: API keys and provider keys, sealed with the vault key ----------
/** Turn key sync on: empty on the first computer (a vault key is made and shown once), the key from another one otherwise.
 * `sw`: the switch that opened it, set back to off when the dialog closes without turning key sync on. */
export function keysOnDialog(hasKey = false, sw = null) {
  let done = false;
  openDialog(`${dlgHead('Sync API keys')}<span>Account API keys and router provider keys go to your other computers that turn this on, sealed with a vault key that the hub and the folder cannot read. Logins stay on each computer.</span>
    ${field('keys-in', 'Vault key from another computer', 'class="mono" autocomplete="off" placeholder="8 groups of 4" aria-label="The vault key" data-testid="keys-in"', hasKey ? 'Leave it empty to keep the vault key this computer has.' : 'Leave it empty on the first computer: a new vault key is made and shown once. A computer approved on your hub gets it by itself.')}
    ${errLine('keys-error')}${foot(`${cancel}<button class="btn-primary" id="keys-ok" data-testid="keys-ok">Turn on</button>`)}`, { size: 'sm', label: 'Sync API keys', onClose: () => { if (!done && sw) sw.checked = false; } });
  const inp = document.getElementById('keys-in');
  inp.addEventListener('input', () => { inp.value = fmtRing(inp.value); });
  onEnter(['keys-in'], 'keys-ok');
  document.getElementById('keys-ok').onclick = async () => {
    const key = inp.value.trim();
    document.getElementById('keys-ok').disabled = true; document.getElementById('keys-error').hidden = true;
    try {
      const r = await call('keys_on', key ? { key } : {});
      done = true;
      closeDialog();
      await changed();
      if (r && r.shown_key) vaultKeyDialog(r.shown_key, true); else toast('Key sync is on');
    } catch (e) { fail('keys-error', 'keys-ok', errText(e)); }
  };
}
function vaultKeyDialog(key, first = false) {
  openDialog(`${dlgHead('Your vault key')}<div class="b-dialog-content" data-testid="vault-body"><span>${first ? 'This computer made the vault key. ' : ''}A computer you approve on your hub gets it by itself; on any other that should get your API keys, type it once (Computers › Sync API keys). With it and a copy of your vault anyone can read your keys: keep it in your password manager.</span>
    <strong class="b-ring-key mono" data-testid="vault-key">${esc(key)}</strong></div>${foot('<button class="btn-primary" data-act="dialog-close" data-testid="vault-saved">I saved it in my password manager</button>')}`, { size: 'sm', label: 'Your vault key' });
}
export async function vaultShowAgain() {
  if (!(await confirmDialog('Show the vault key', 'With it and a copy of your vault anyone can read your API keys. Show it on screen?', 'Show', false))) return;
  try { vaultKeyDialog((await call('keys_show')).key); } catch (e) { toast(errText(e), true); }
}
/** A new vault key, when a computer that had key sync is lost; then the keys it may hold. */
export async function vaultRotate() {
  if (!(await confirmDialog('Make a new vault key', 'Use this when a computer that had key sync is lost. Type the new key soon on each computer you keep: until then they keep sealing their vault with the old key, which the lost computer has. Then forget the lost computer, and replace at each provider the keys in the vault: it may hold them.', 'Make a new key'))) return;
  try { const r = await call('keys_rotate'); await changed(); vaultKeyDialog(r.key); } catch (e) { toast(errText(e), true); }
}
/** Every key the vault holds or held, never a value: what a lost computer may have. */
export function vaultListDialog(k) {
  const items = (k && k.items) || [];
  const rows = items.map((i) => `<tr><td>${i.kind === 'provider' ? 'Provider' : 'Account'}</td><td class="mono">${esc(i.name)}</td><td>${i.deleted ? 'Deleted' : i.applied ? 'Here' : 'Waiting'}${i.error ? ` <span class="b-danger">${esc(i.error)}</span>` : ''}</td></tr>`).join('');
  openDialog(`${dlgHead('Keys in the vault')}<div class="b-dialog-content" data-testid="vault-list">${items.length ? `<span class="muted">A key waits while its account or provider is not on this computer.</span><div class="scroll"><table class="replies-table"><thead><tr><th>Kind</th><th>Name</th><th>Here</th></tr></thead><tbody>${rows}</tbody></table></div>` : '<span class="muted">No keys yet.</span>'}</div>
    ${foot('<button class="btn-secondary" data-act="dialog-close">Close</button>')}`, { size: 'sm', label: 'Keys in the vault' });
}

action('hub-join', hubJoinDialog);
action('hub-setup', hubSetupDialog);
action('hub-invite', inviteDialog);
action('ring-enter', ringEnterDialog);
/** Show the recovery key again, and leave the hub: each behind a confirm. (The ⋯ of the hub on the Computers page runs these.) */
export async function ringShowAgain() { if (await confirmDialog('Show the recovery key', `Anyone who has it can read what is ${onFolder() ? 'in your sync folder' : 'on your hub'}. Show it on screen?`, 'Show', false)) ringShowDialog(); }
export async function hubLeave() {
  if (!(await confirmDialog('Stop syncing', 'Leave the hub? Merged history and the recovery key stay on this computer; this computer\'s record and token go from the hub.', 'Leave'))) return;
  const r = await mutate(() => call('hub_leave'));
  // syncing stopped here; a removal the hub did not make is said as such, never as "Left the hub"
  // the core's text says whether the hub still lists this computer or its removal is unconfirmed
  if (r) r.still_listed ? notice(`Stopped syncing through the hub. ${r.still_listed}`) : toast('Left the hub');
}

// ---------- the two ways to sync, as cards that say what each one is: the first-run dialog (the Computers page draws
// them in one line each, with the actions of the one in use) ----------
/** What each way is, in a sentence or two: on the first-run cards, and behind the ⓘ of each way on the Computers page. */
export const WAYS = {
  folder: 'OneDrive, Google Drive, an SMB share or a NAS. Nothing to run; the service carries the files.',
  hub: 'Your VPS with Docker, behind Caddy. Works from any network, no VPN needed, and gives live presence everywhere. Only your computers can read it: everything but their names is sealed with your ring key.',
};
function syncChoices(c) {
  const hub = c.hub || {}, folderOn = c.mode === 'folder', hubOn = c.mode === 'hub' && !!hub.joined, inUse = '<span class="plan-pill b-good">In use</span>';
  return `<div class="b-sync-grid">
    <div class="b-sync-choice ${folderOn ? 'active' : ''}"><b>A shared folder ${folderOn ? inUse : ''}</b><span class="muted">${WAYS.folder}</span>
      <span class="mono b-command" title="${esc(c.folder || '')}">${esc(c.folder || 'No folder chosen yet')}</span>
      <div class="page-actions"><button class="btn-secondary" data-act="firstrun-folder" data-testid="firstrun-folder">Choose folder…</button></div></div>
    <div class="b-sync-choice ${hubOn ? 'active' : ''}"><b>A hub you host ${hubOn ? inUse : ''}</b><span class="muted">${WAYS.hub}</span>
      <span class="mono b-command" title="${esc(hub.url || '')}">${esc(hub.url || 'Not joined yet')}</span>${hub.rejoin ? `<span class="b-warn" data-testid="hub-rejoin">${esc(hub.rejoin_text)}</span>` : ''}
      <div class="page-actions"><button class="btn-secondary" data-act="firstrun-hub" data-testid="firstrun-hub">Join with a code…</button></div></div></div>`;
}

// ---------- first run: "Add this computer to your others", with both cards ----------
const FIRSTRUN_KEY = 'hm.firstrun';
export function firstRunDialog() {
  openDialog(`${dlgHead('Add this computer to your others')}<span>How should your computers sync? One way at a time; every computer uses the same one. You can change this later on the Computers page.</span>${syncChoices(S.cache.computers || OFF)}
    ${foot('<button class="btn-secondary" data-act="dialog-close" data-testid="firstrun-later">Not now</button>')}`, { label: 'Add this computer to your others' });
}
action('firstrun-folder', async () => { closeDialog(); const p = await pickFolder(); if (p) afterJoin(await mutate(() => call('computers_set', { sync_mode: 'folder', sync_folder: p }), 'Syncing through ' + p)); });
action('firstrun-hub', () => { closeDialog(); hubJoinDialog(); });
// on the first start (no accounts yet), once, after the page is drawn and when no tour is in front of it
document.addEventListener('rendered', () => {
  const st = S.state;
  if (!st || !st.first_run || !st.settings || st.settings.sync_mode !== 'off') return;
  try { if (localStorage.getItem(FIRSTRUN_KEY)) return; localStorage.setItem(FIRSTRUN_KEY, '1'); } catch { return; }
  if (!document.getElementById('dialog-root').innerHTML && !document.querySelector('.tour-pop')) firstRunDialog();
});
