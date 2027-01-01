// Computers, as the Daybook draws it (design/variations/daybook, the "computers" screen): the head under its breadcrumb
// from Settings, with "Add a computer…" on a hub or "Pair a computer…" for the direct connection; the computers as one table (this one first: its dot and name, its system,
// version, when it was last seen, how it is reached, the sessions running there, Sync now and a ⋯ menu); the phones
// paired with this computer in the same form (their grants as switches, Revoke…); then "How your computers sync":
// the way in use, or the three to choose from while none is, over four switches. The chip, the helpers and the dialogs (pairing a
// computer or a phone, the hub, the recovery key, the first-run choice) are in computers.js.

import { S, call, view, toast, attempt, mutate, changed, openDialog, closeDialog, dlgHead, confirmDialog, action, render, pickFolder, loadState, patch, dialogOpen, keyStore, openMenu, asSaved } from './core.js';
import { esc, dur, icon } from './lib.js';
import { computersStatus, syncOn, directOn, addWay, pairDialog, computers, colorIdx, heardOn, transportLine, nameOf, WAYS, GRANTS, PLATFORM, inviteDialog, ringEnterDialog, ringShowAgain, afterJoin, hubLeave, hubStartOverDialog, keysOnDialog, vaultShowAgain, vaultRotate, vaultListDialog } from './computers.js';
import { syncCard as progressCard, syncCell, stepOf } from './sync-progress.js';
import { info, row, toggle } from './settings.js';
import { crumbHead, plural, pill } from './parts.js';

const stamp = (t) => new Date(t).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
const ago = (t) => (Date.now() - t < 60000 ? 'just now' : dur(Date.now() - t) + ' ago');
/** When a computer was last seen, in its largest unit: "1 m ago", "3 h ago", "2 d ago". */
const since = (ms) => { const m = Math.max(1, Math.round(ms / 60000)); return (m >= 1440 ? `${Math.floor(m / 1440)} d` : m >= 60 ? `${Math.floor(m / 60)} h` : `${m} m`) + ' ago'; };
const OS = { windows: 'Windows', macos: 'macOS', linux: 'Linux' };
/** The one line of a card whose computer's journal did not arrive whole (`gap` of the status). */
const GAP = "Part of this computer's history is missing here.";
// why messages of a computer in the sync folder are not taken (journal::status, mail_held)
const HELD = { unsigned: 'Messages from it through the sync folder are not taken: its version does not sign them. Update Harness Manager there.',
  new: 'Messages from it through the sync folder are not taken: it is new here. If it is yours, turn Take messages from your other computers off and on again, or add it to your hub.' };
const dots = (label, act, data, testid) => `<button class="btn sm icon" data-act="${act}" ${data} aria-haspopup="menu" aria-label="${esc(label)}" title="${esc(label)}" data-testid="${testid}">${icon('more')}</button>`;
/** The columns of the table of computers, and of the phones. */
const COLS = 'minmax(150px, 1.5fr) 96px 96px 90px minmax(130px, 1.2fr) 70px 136px', PCOLS = 'minmax(170px, 1.3fr) repeat(3, 108px) 96px';

view('computers', async (sheet) => {
  sheet.className = 'sheet';
  const st = await loadState();
  const c = await computersStatus();
  const ts = syncOn(c) ? await call('transcripts_status').catch(() => null) : null;
  // the phones, once this app has them (an older core answers with an error: no card then)
  const phones = await call('phones_list').catch(() => null);
  // the status: how many computers share their sessions, and through what
  const status = c.mode === 'off' && !directOn(c) ? 'Sync is off: only this computer.'
    : `${plural(computers(c).length, 'computer shares its', 'computers share their')} sessions ${c.mode === 'hub' ? 'through a hub' : c.mode === 'folder' ? 'through a folder' : 'directly'}.`;
  const add = c.mode === 'off' && !directOn(c) ? null : addWay(c); // none chosen yet: the card offers the ways
  patch(sheet, `<div class="page-body b-page" data-b-page="computers">
    ${crumbHead('computers', ['#settings', 'Settings'], 'Computers and sync', status, `${phones ? `<button class="btn" data-act="phone-pair" data-testid="phone-pair-head">${icon('phone')}Pair a phone…</button>` : ''}${add ? `<button class="btn tonal" data-act="${add.act}" data-testid="${add.act === 'pair' ? 'pair' : 'add'}-head">${icon('plus')}${add.label}</button>` : ''}`)}
    ${c.error ? `<div role="alert" class="notice-bar warn" data-testid="sync-error">${icon('alert')}<span>${esc(c.error)}</span></div>` : ''}
    ${progressCard((st.account_sync && st.account_sync.offered) || 0)}
    <section class="card panel-card pctab" style="--cols: ${COLS}" aria-label="Computers" data-testid="computer-cards"><div class="thead" aria-hidden="true">${['Computer', 'System', 'App version', 'Last seen', 'Connection', 'Running', ''].map((h) => `<span>${h}</span>`).join('')}</div>${computers(c).map((d) => card(c, d, st)).join('')}
      ${(c.forgotten || []).map((d) => `<p class="pc-note" data-testid="forgotten-${esc(d.id)}">Forgotten: <b>${esc(d.name || d.id)}</b>. Nothing is taken from it. <button class="btn sm" data-act="computers-remember" data-id="${esc(d.id)}" data-name="${esc(d.name || d.id)}">Let it back…</button></p>`).join('')}</section>
    ${phones ? phonesCard(phones) : ''}
    ${syncCard(c, st.settings, ts)}
  </div>`);
});

// ---------- a card per computer ----------
/** How a computer is reached, in a few words, and its tone: [text, class]. Details… in the card's ⋯ has the exact line. */
function connection(c, d, me) {
  if (me) return [c.mode === 'hub' ? 'Through the hub' : c.mode === 'folder' ? 'Through the folder' : directOn(c) ? 'Direct connection' : 'Sync is off', ''];
  if (c.mode === 'off') {
    if (!directOn(c)) return ['Not syncing', ''];
    if (d.connected) return ['Direct connection', 'ok'];
    if (d.path === 'relay' && d.relayed_by) return [`Relayed through ${nameOf(c, d.relayed_by)}`, ''];
    return d.direct ? ['Not reachable', 'warnT'] : ['Not paired', ''];
  }
  return [`Through the ${d.transport === 'hub' ? 'hub' : 'folder'}`, ''];
}
/** How much of another computer's history is here, while a good part is still to come and nothing reads it now (the
 *  card over the table shows one that is read). */
const readSoFar = (d) => { const all = d.last_seq || 0, here = Math.min(d.applied_seq || 0, all); return all - here > 500 ? Math.floor((here / all) * 100) : null; };
/** Another computer with this one's name that is not heard from: most likely this one before it was reinstalled. */
const namesake = (c, d) => (d.name || '').toLowerCase() === (c.this.name || '').toLowerCase() && !heardOn(d, Date.now());
function card(c, d, st) {
  const me = d === c.this, now = Date.now(), id = d.id || 'this', running = (d.running || []).length;
  const seen = me || d.connected || (d.last_seen && now - d.last_seen < 60000) ? 'Now' : d.last_seen ? since(now - d.last_seen) : 'Not yet';
  const [conn, tone] = connection(c, d, me);
  const menu = dots(me ? 'More actions: Rename…' : `More actions for ${d.name}: Forget…`, 'pc-menu', `data-id="${esc(d.id || '')}" data-name="${esc(d.name)}" data-me="${me ? 1 : ''}" data-direct="${d.direct && c.mode === 'off' ? 1 : ''}" data-address="${esc(d.address || '')}"`, `pc-menu-${esc(id)}`);
  const os = OS[me ? st.os : d.os] || (me ? st.os : d.os), ver = me ? st.version : d.app_version, none = '<span class="muted">not known</span>';
  // a row of the table; each fact names itself to a screen reader, as the head line is for the eye
  const fact = (label, html) => `<span><span class="b-sr">${label}: </span>${html}</span>`;
  return `<div class="trow pc" role="group" aria-label="${esc(d.name)}" data-key="computer-${esc(id)}" data-testid="computer-${esc(id)}">
    <span class="pc-who"><i class="pc-dot c${colorIdx(c, d.id)}"></i><b class="pc-n trunc" title="${esc(d.name)}">${esc(d.name)}</b>${me ? pill(icon('check', true) + 'This computer', 'ok') : ''}</span>
    ${fact('System', os ? esc(os) : none)}${fact('App version', ver ? esc(ver) : none)}${fact('Last seen', esc(seen))}
    ${!me && syncCell(d.id) ? `<span title="${esc(conn)}"><span class="b-sr">Connection: ${esc(conn)}. </span>${syncCell(d.id)}</span>` : `<span class="trunc ${tone}" title="${esc(conn)}"><span class="b-sr">Connection: </span><span data-testid="transport">${esc(conn)}</span></span>`}
    <span class="pc-run"><b class="${running ? '' : 'dim'}">${running}</b><span class="b-sr"> ${running === 1 ? 'session' : 'sessions'} running</span></span>
    <span class="racts">${!me && d.direct && c.mode === 'off' ? `<button class="btn sm" data-act="computers-now" data-testid="now-${esc(id)}">Sync now</button>` : ''}${menu}</span>
    ${!me && readSoFar(d) !== null && !stepOf(d.id) ? `<p class="pc-note" data-testid="reading-${esc(id)}">${icon('refresh', true)}${readSoFar(d)}% of its history is here. The rest, with its latest sessions, comes with a later sync.</p>` : ''}${!me && namesake(c, d) ? `<p class="pc-note" data-testid="namesake-${esc(id)}">${icon('monitor', true)}It has this computer's name. If it is this computer before it was reinstalled, its sessions and usage stay here under it. This one syncs as a new computer, because the old one's signing key went with the reinstall.</p>` : ''}
    ${!me && d.gap ? `<p class="pc-note warnT" data-testid="gap-${esc(id)}">${icon('alert', true)}${esc(GAP)}</p>` : ''}${!me && HELD[d.mail_held] ? `<p class="pc-note warnT" data-testid="held-${esc(id)}">${icon('alert', true)}${esc(HELD[d.mail_held])}</p>` : ''}</div>`;
}
// the ⋯ of a card: Rename… for this computer; Sync now, Edit address… (a paired one) and Forget… for another; Details… for both
action('pc-menu', (el) => {
  const { id, name, me, direct, address } = el.dataset, on = syncOn(S.cache.computers), details = { label: 'Details…', testid: 'pc-details', run: () => detailsDialog(id) };
  openMenu(el, me ? [
    { label: 'Rename…', testid: 'pc-rename', run: renameDialog },
    ...(on ? [{ label: 'Sync now', testid: 'computers-now', run: syncNow }] : []),
    details,
  ] : [
    { label: 'Sync now', testid: 'computers-now', run: syncNow },
    ...(direct ? [{ label: 'Edit address…', testid: `addr-edit-${id}`, run: () => addressDialog(id, name, address) }] : []),
    details,
    { sep: true },
    { label: 'Forget…', testid: `forget-${id}`, danger: true, run: () => forget(id, name) },
  ]);
});
/** What the four facts of a card leave out: the journal's progress, what the computer holds, and for another computer
 *  how it is reached now, when it was paired and last pulled, its address. */
function detailsDialog(id) {
  const c = S.cache.computers, d = computers(c).find((x) => (x.id || '') === id), me = d === c.this, seq = d.last_seq || 0, done = me ? (d.published_seq ?? seq) : (d.applied_seq || 0);
  const lines = [me ? '' : `<b>Reached</b> ${esc(transportLine(c, d))}`,
    me ? '' : d.direct ? `<b>Paired</b> ${d.paired_at ? esc(stamp(d.paired_at)) : 'yes'}` : '',
    me ? '' : `<b>Last pull</b> ${d.last_pull ? esc(ago(d.last_pull)) : 'never'}`,
    d.address ? `<b>Address</b> ${esc(d.address)}` : '', d.relayed_by ? `<b>Relayed through</b> ${esc(nameOf(c, d.relayed_by))}` : '',
    `<b>Journal</b> ${done.toLocaleString()} of ${seq.toLocaleString()} entries ${me ? 'published' : 'applied here'}`,
    d.projects != null || d.accounts != null ? `<b>Holds</b> ${[d.projects != null ? plural(d.projects, 'project') : '', d.accounts != null ? plural(d.accounts, 'account') : ''].filter(Boolean).join(' · ')}` : ''];
  openDialog(`${dlgHead(d.name)}<div class="dlg-text" data-testid="pc-details-body">${lines.filter(Boolean).join('<br>')}</div>
    <div class="modal-foot"><span class="acts"><button class="btn-primary" data-act="dialog-close">Close</button></span></div>`, { size: 'sm', label: 'Details of ' + d.name });
}
/** A dialog with one field: Save (or Enter) hands over what was typed, trimmed; `save` answers false to keep the dialog open. */
function ask(title, id, label, value, extra, hint, ok, save) {
  openDialog(`${dlgHead(title)}<div class="form-field"><label for="${esc(id)}">${label}</label><input id="${esc(id)}" value="${esc(value)}" ${extra} data-testid="${esc(id)}"><span class="muted">${hint}</span></div>
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="ask-ok" data-testid="${esc(id)}-save">${ok}</button></span></div>`, { size: 'sm', label: title });
  const inp = document.getElementById(id), go = document.getElementById('ask-ok');
  go.onclick = () => { if (save(inp.value.trim()) !== false) closeDialog(); };
  inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') go.click(); });
}
const renameDialog = () => ask('Rename this computer', 'st-devname', 'Name', S.cache.computers.this.name, 'maxlength="40"',
  'The name the other computers show for this one, in their lists, on sessions and on the chip at the top. The default is the computer name Windows or macOS gives it.', 'Rename',
  (v) => { if (!v) { toast('Enter a computer name.', true); return false; } mutate(() => call('computers_set', { device_name: v }), 'Saved'); });
const addressDialog = (id, name, address) => ask('Address of ' + name, 'addr-' + id, 'Address', address, 'class="mono" placeholder="name:port" maxlength="120"',
  `Where to reach ${esc(name)} when it is not on this network: a VPN name, with the port. Empty leaves it to this network.`, 'Save',
  (v) => { mutate(() => call('computers_set_peer', { id, address: v }), 'Saved'); });
async function forget(id, name) {
  if (await confirmDialog('Forget ' + name, `Forget <b>${esc(name)}</b>? This computer stops connecting to it and drops its certificate, and takes nothing more of it from the folder, the hub or another computer; what was merged from it stays. Pair again to reconnect.<br><br>Lost it? Forget it on each of your other computers too, remove it from the hub (with the hub's admin token) and take away its access to the sync folder: until then it can still read what is there.`, 'Forget')) mutate(() => call('computers_forget', { id }), 'Forgotten');
}
action('computers-remember', async (el) => {
  const { id, name } = el.dataset;
  if (await confirmDialog('Let ' + name + ' back', `Let <b>${esc(name)}</b> back? This computer takes its history again from the folder, the hub or your other computers. For a direct connection, pair the two again.`, 'Let it back')) mutate(() => call('computers_remember', { id }), 'Let back: it returns with the next sync');
});
async function syncNow() {
  const r = await attempt(() => call('computers_now'));
  if (!r) return;
  const n = (r.peers || []).length;
  toast(r.error ? 'Sync round: ' + r.error : `Synced with ${n} other ${n === 1 ? 'computer' : 'computers'}`, !!r.error);
  changed();
}
action('computers-now', syncNow);

// ---------- the phones: what each may do, as switches saved at once, and Revoke… ----------
const ROUTE = { direct: 'direct', hub: 'through your hub' };
function phonesCard(list) {
  // the revoked phones of the last week stay, with their acknowledgements as they stand now (the cut may come later)
  const now = Date.now(), on = list.filter((p) => !p.revoked_at), gone = list.filter((p) => p.revoked_at && now - p.revoked_at < 7 * 86400e3);
  const line = (p) => [esc(PLATFORM[p.platform] || p.platform || 'Phone'), esc(ROUTE[p.route] || 'not connected'),
    `last seen ${p.last_seen ? (now - p.last_seen < 60000 ? 'now' : since(now - p.last_seen)) : 'never'}`, p.paired_at ? `paired ${esc(new Date(p.paired_at).toLocaleDateString([], { day: 'numeric', month: 'short' }))}` : ''].filter(Boolean).join(' · ');
  const grant = (p, [k, t]) => `<span class="ph-sw"><span class="b-sr">${t}</span>${toggle(k, !!(p.grants || {})[k], `${t} for ${p.name}`, `phone-${esc(p.phone_id)}-${k}`, 'phone-grant')}</span>`;
  return `<section class="card panel-card set-pane phs" style="--cols: ${PCOLS}" data-testid="phones">
    <div class="pane-head"><h2 class="section">Phones</h2><span class="n" data-testid="phones-count">${on.length}</span>${info('phones', `<b>Summaries</b>: limits, usage and sessions, and that a request waits, not what it asks or a session's title. <b>Transcripts</b>: what each session said and did, and what a request asks. <b>Control</b>: answer requests and reply to a session, both with Transcripts (a phone writes only into what it can read), and stop a running turn in Harness Manager’s own terminal; off unless you turn it on.<br>A change reaches the phone at its next request.`)}<span class="grow"></span><button class="btn sm" data-act="phone-pair" data-testid="phone-pair-card">${icon('plus', true)}Pair a phone…</button></div>
    ${on.length ? `<div class="thead" aria-hidden="true"><span>Phone</span>${GRANTS.map(([, t]) => `<span>${t}</span>`).join('')}<span></span></div>` : ''}
    ${on.map((p) => `<div class="trow srow ph-row" data-key="phone-${esc(p.phone_id)}" data-testid="phone-${esc(p.phone_id)}">
      <div class="what"><div class="row">${icon('phone', true)}<b class="trunc" title="${esc(p.name)}">${esc(p.name)}</b></div><p data-testid="phone-line">${line(p)}</p></div>
      <div class="ctl" data-id="${esc(p.phone_id)}">${GRANTS.map((g) => grant(p, g)).join('')}<span class="racts"><button class="btn sm quiet danger" data-act="phone-revoke" data-id="${esc(p.phone_id)}" data-name="${esc(p.name)}" data-testid="phone-revoke-${esc(p.phone_id)}">Revoke…</button></span></div></div>`).join('')
      || `<p class="set-none" data-testid="phones-none">${icon('phone', true)}<span>No phone yet. Pair a phone… shows a code to scan with Harness Manager on the phone.</span></p>`}
    ${gone.map((p) => `<div class="trow srow ph-row gone" data-testid="phone-${esc(p.phone_id)}"><div class="what"><div class="row">${icon('phone', true)}<b class="trunc muted" title="${esc(p.name)}">${esc(p.name)}</b>${pill('Revoked', '')}</div>
      <p data-testid="phone-line">Revoked ${esc(new Date(p.revoked_at).toLocaleDateString([], { day: 'numeric', month: 'short' }))} · ${ACK.map(([k, , w]) => `${w} ${mark((p.acks || {})[k])}`).join(' · ')}</p></div></div>`).join('')}
    <p class="pc-note">A phone is never a full peer: it gets no recovery key and no admin token. Revoking confirms on this computer, the hub and the push relay.</p>
  </section>`;
}
// a grant switch: the phone's three grants saved together; put back when the save fails
action('phone-grant', async (el) => {
  const box = el.closest('.ctl'), grants = Object.fromEntries([...box.querySelectorAll('[data-act=phone-grant]')].map((i) => [i.dataset.key, i.checked]));
  if (await mutate(() => call('phones_set_grants', { id: box.dataset.id, grants }), 'Saved') === undefined) asSaved(el);
});
/** What came back from a revoke: true confirmed, false not confirmed, null not used by this phone (yet). */
const ACK = [['connection', 'Its open connections cut', 'connection'], ['hub', 'Its hub token and mailbox deleted', 'hub'], ['push', 'Its push handle removed from the relay', 'push']];
const mark = (v) => (v === true ? '<span class="ok">confirmed</span>' : v === false ? '<span class="negT">not confirmed</span>' : '<span class="muted">not used yet</span>');
action('phone-revoke', async (el) => {
  const { id, name } = el.dataset;
  if (!(await confirmDialog('Revoke ' + name, `Revoke <b>${esc(name)}</b>? It loses access to this computer at once: its connections are cut, its hub token and mailbox go, and the push relay forgets it. Pair it again to give it access.`, 'Revoke'))) return;
  const r = await mutate(() => call('phones_revoke', { id }));
  if (!r) return;
  const a = r.acks || {};
  openDialog(`${dlgHead(name + ' is revoked')}<div class="dlg-text" data-testid="phone-acks">${ACK.map(([k, t]) => `<div data-testid="phone-ack-${k}"><b>${t}</b>: ${mark(a[k])}</div>`).join('')}</div>
    <div class="modal-foot"><span class="acts"><button class="btn-primary" data-act="dialog-close">Close</button></span></div>`, { size: 'sm', label: name + ' is revoked' });
});

// ---------- how the computers sync: the way in use (or the three to choose from), and what travels ----------
function syncCard(c, s, ts) {
  const hub = c.hub || {}, folderOn = c.mode === 'folder', hubOn = c.mode === 'hub' && !!hub.joined && !hub.rejoin, useHub = c.mode === 'hub', directly = directOn(c);
  const way = (testid, ico, name, tip, state, line, acts) => `<div class="way on" data-testid="${testid}">${icon(ico)}<div class="two"><div class="row"><b>${name}</b>${state}${tip}</div>${line}</div><span class="racts">${acts}</span></div>`;
  const inUse = pill(icon('check', true) + 'In use', 'ok');
  const owed = hub.leave_owed ? `<p class="pc-note b-warn" data-testid="hub-leave-owed">${esc(hub.leave_owed)}</p>` : '';
  if (!folderOn && !useHub && !directly) {
    const pick = (testid, ico, name, text, btn, rec) => `<div class="way" data-testid="${testid}">${icon(ico)}<div class="two"><div class="row"><b>${name}</b>${rec ? pill(`${icon('spark', true)}Recommended`, 'ok') : ''}</div><div class="muted">${text}</div></div><span class="racts">${btn}</span></div>`;
    return `<section class="card panel-card set-pane" data-testid="computers">
    <div class="pane-head"><h2 class="section">Choose how your computers sync</h2></div>
    <p class="ways-note muted">One way at a time. Every computer must use the same one. You can change it later.</p>
    <div class="ways" data-testid="ways">
      ${pick('sync-hub', 'shield', 'A hub you host', 'Works from any network. The hub cannot read your history.', hubButton(hub), true)}
      ${pick('sync-folder', 'folder', 'A shared folder', 'OneDrive, Google Drive or a NAS. The files in it are encrypted.', '<button class="btn sm" data-act="sync-folder-pick" data-testid="sync-folder-pick">Choose a folder…</button>')}
      ${pick('sync-direct', 'monitor', 'Directly', 'Only while both computers are on and can reach each other.', '<button class="btn sm" data-act="pair" data-testid="pair-way">Pair a computer…</button>')}
    </div>${owed}</section>`;
  }
  return `<section class="card panel-card set-pane" data-testid="computers">
    <div class="pane-head"><h2 class="section">How your computers sync</h2><span class="grow"></span>
      <span class="small muted" data-testid="last-round">${c.last_run ? 'Last round ' + esc(ago(c.last_run)) : 'No round yet'}</span><button class="btn sm quiet" data-act="way-change" data-testid="way-change">Change how you sync…</button></div>
    <div class="ways" data-testid="ways">
      ${folderOn ? way('sync-folder', 'folder', 'A shared folder', info('way-folder', WAYS.folder), inUse,
        `<div class="pathv mono trunc" title="${esc(c.folder)}" data-testid="sync-folder-path">${esc(c.folder)}</div>`,
        `<button class="btn sm" data-act="sync-folder-pick" data-testid="sync-folder-pick">Change…</button>${dots('More actions: Stop syncing…', 'way-menu', `data-way="folder" ${(c.folder_sealed || {}).key ? 'data-ring="1"' : ''}`, 'sync-folder-menu')}`)
    : useHub ? way('sync-hub', 'shield', 'A hub you host', info('way-hub', `${WAYS.hub}<br><b>The recovery key</b> is the ring key that seals every chunk, presence report and transcript before it goes to the hub, so the hub stores what it cannot read. It is made on the first computer that joins the hub, kept in ${esc(keyStore())}, given to each computer you approve, and shown once: 8 groups of 4 letters and digits for your password manager. You need it only if you lose all your computers.`),
        hubOn ? (hub.ring ? inUse : `<span class="pill bad" title="This computer cannot read or write the hub. Enter the recovery key shown on the computer that first joined." data-testid="no-ring">${icon('alert', true)}No recovery key</span>`) : '',
        hubOn ? `<div class="row"><span class="pathv mono trunc" title="${esc(hub.url || '')}" data-testid="hub-url">${esc(hub.url || '')}</span><span class="muted" data-testid="hub-line">· ${plural(hub.devices || 0, 'computer')} · ${hub.ws ? 'live' : 'polling'}</span></div>` : hub.rejoin ? `<div class="b-warn" data-testid="hub-rejoin">${esc(hub.rejoin_text)}</div>` : '<div class="muted" data-testid="hub-url">Not joined</div>',
        `${!hubOn ? '<button class="btn sm" data-act="hub-join" data-testid="hub-join">Join with a code…</button>' : hub.ring ? '<button class="btn sm" data-act="hub-invite" data-testid="hub-invite">Add a computer…</button>' : '<button class="btn sm" data-act="ring-enter" data-testid="ring-enter">Enter the recovery key…</button>'}${dots('More actions: the recovery key, Leave…', 'way-menu', `data-way="hub" data-on="${hubOn ? 1 : ''}" data-ring="${hub.ring ? 1 : ''}" data-leave="1"`, 'sync-hub-menu')}`)
    : way('sync-direct', 'monitor', 'Directly', info('way-direct', 'Your computers find each other on this network (mDNS) or at an address you give (a VPN name), after pairing once with a six-digit code, and talk over TLS: what runs there every ten seconds, their history the moment it is written.'), inUse,
        '<div class="muted">Paired computers, while they are on and can reach each other.</div>',
        `<button class="btn sm" data-act="pair" data-testid="pair-way">Pair a computer…</button>${dots('More actions: Listen port…', 'way-menu', 'data-way="direct"', 'sync-direct-menu')}`)}
    </div>${owed}
    ${folderOn ? sealRow(c) : ''}
    ${row('transcripts', 'Carry transcripts', info('transcripts', `Also share this computer's session transcripts, so they can be read and resumed on another computer. A transcript over 20 MB is not carried; the folder holds up to 200 MB of this computer's transcripts, the oldest going first.${ts ? `<br>Carried ${ts.carried} · ${(ts.bytes / 1048576).toFixed(1)} MB${ts.skipped && ts.skipped.length ? ` · ${ts.skipped.length} skipped` : ''}` : ''}<br><b>Default: on.</b>`), 'Read and resume your sessions on any computer. Over 20 MB is skipped.', toggle('sync_transcripts', s.sync_transcripts !== false, 'Carry transcripts', 'st-transcripts', 'computers-set'))}
    ${row('presence', 'Share what runs here', info('presence', 'Writes what is running here every minute while the app is open, so the other computers show it in Running now.<br><b>Default: on.</b>'), "Your other computers see this one's sessions, every minute.", toggle('sync_presence', s.sync_presence !== false, 'Share what runs here', 'st-presence', 'computers-set'))}
    ${row('messages', 'Take messages from your other computers', info('messages', "Lets your other computers tell this computer's sessions something, whichever way they sync: you with Tell, or a session of the same family. A message can never approve a permission, but it can ask a session to do work, so it is off until you turn it on.<br><b>Default: off.</b>"), 'A message never approves anything.', toggle('messages_from_computers', !!s.messages_from_computers, 'Take messages from your other computers', 'st-messages', 'computers-set'))}
    ${keysRow(c)}
  </section>`;
}
/** The hub's own button while it is not in use: a computer that joined it before goes back without a new code. */
const hubButton = (hub) => (hub.joined && !hub.rejoin ? '<button class="btn sm" data-act="hub-use" data-testid="hub-use">Use the hub</button>' : '<button class="btn sm" data-act="hub-join" data-testid="hub-join">Join with a code…</button>');
// the folder's encryption: on for good, so the switch only turns it on; a computer without the key is asked for it
function sealRow(c) {
  const f = c.folder_sealed || {}, old = f.waiting_for || [], names = esc(old.join(', '));
  const text = f.on && !f.key ? '<span class="b-danger" data-testid="seal-no-key">This folder is encrypted. Enter the recovery key shown on another computer.</span>'
    : f.on && old.length ? `<span class="b-warn" data-testid="seal-old">Update Harness Manager on ${names}: what it writes there can be read, and is not taken.</span>`
    : f.on && (c.hub || {}).ring_shown === false ? '<span class="b-warn" data-testid="seal-save">Save your recovery key in your password manager. Your other computers ask for it.</span>'
    : f.on ? (f.left ? `Encrypting: ${plural(f.left, 'file')} to go.` : 'Only your computers can read the files in it.')
    : old.length ? `<span data-testid="seal-wait">Update Harness Manager on ${names} first, then let it sync once.</span>`
    : 'Off: anyone who can open the folder can read your sessions. It turns on by itself once all your computers are seen here.';
  return row('seal', 'Encrypt the sync folder', info('seal', `Everything Harness Manager writes to the folder is sealed with your recovery key: sessions, usage, messages, backups and archived sessions. What is there now is encrypted too, a file at a time. Names of files and folders stay readable, and an archived session's folder is named after its project. It cannot be turned off for a folder; your cloud service may keep earlier versions of the files.<br><b>Default: on, as soon as every computer in the folder runs a version that can.</b>`), text,
    f.on && !f.key ? '<button class="btn sm" data-act="ring-enter" data-testid="seal-key">Enter the recovery key…</button>'
      : (f.on && (c.hub || {}).ring_shown === false ? '<button class="btn sm" data-act="seal-show" data-testid="seal-show">Show the recovery key…</button>' : '') + toggle('', !!f.on, 'Encrypt the sync folder', 'st-seal', 'folder-seal', f.on || old.length ? 'disabled' : ''));
}
action('seal-show', ringShowAgain);
action('folder-seal', async (el) => {
  const ok = await confirmDialog('Encrypt the sync folder', 'Seal everything in the folder with your recovery key? Each of your other computers needs that key to go on syncing. This cannot be turned off for this folder.', 'Encrypt', false);
  const st = ok && await mutate(() => call('folder_seal'), 'The sync folder is encrypted');
  if (!st) { el.checked = false; return; }
  afterJoin(st);
});
// key sync: its switch, what the vault holds, and the vault key behind the ⋯
function keysRow(c) {
  const k = c.keys || {}, held = (k.items || []).filter((i) => !i.deleted).length, other = (k.other_keys || []).map((id) => nameOf(c, id));
  const text = !k.on ? 'Off: each computer keeps its own keys.'
    : other.length ? `<span class="b-danger" data-testid="keys-other">${esc(other.join(', '))} ${other.length === 1 ? 'has' : 'have'} another vault key. Enter the same key on both.</span>`
    : `<span data-testid="keys-line">${plural(held, 'key')} in the vault${k.waiting ? ` · ${k.waiting} waiting` : ''}</span>`;
  return row('keys', 'Sync API keys', info('keys', `Account API keys and router provider keys go to your other computers that turn this on, sealed with a vault key that the hub and the folder cannot read. Each computer saves them in ${esc(keyStore())}. A computer you approve on your hub gets the vault key with the approval; on any other, type it once. Logins stay on each computer.<br><b>Default: off.</b>`), text,
    `${k.key ? dots('More actions: the vault key, the keys in the vault', 'keys-menu', '', 'keys-menu') : ''}${toggle('sync_keys', !!k.on, 'Sync API keys', 'st-keys', 'keys-toggle')}`);
}
// the switch shows what was asked while its dialog is open, and goes back if that does not happen
action('keys-toggle', async (el) => {
  if (el.checked) {
    // the vault key is here already (kept, or it came with the hub's approval): nothing to ask
    if (!((S.cache.computers || {}).keys || {}).key) return keysOnDialog(false, el);
    if (await mutate(() => call('keys_on'), 'Key sync is on') === undefined) el.checked = false;
    return;
  }
  if (!(await confirmDialog('Stop syncing keys', 'Turn key sync off on this computer? The keys already here stay, and new ones from your other computers stop arriving.', 'Turn off'))) { el.checked = true; return; }
  if (await mutate(() => call('keys_off'), 'Key sync is off') === undefined) el.checked = true;
});
action('keys-menu', (el) => openMenu(el, [
  { label: 'Keys in the vault…', testid: 'keys-list', run: () => vaultListDialog((S.cache.computers || {}).keys) },
  { label: 'Show the vault key…', testid: 'keys-show', run: vaultShowAgain },
  { label: 'Enter another vault key…', testid: 'keys-enter', run: () => keysOnDialog(true) },
  { sep: true },
  { label: 'Make a new vault key…', testid: 'keys-rotate', danger: true, run: vaultRotate },
]));
// the ⋯ of the way in use: Stop syncing… for the folder; the port and Stop… for the direct connection; the recovery key, Add and Leave… for the hub
action('way-menu', (el) => {
  const { way, on, ring, leave } = el.dataset;
  const key = ring ? [{ label: 'Show the recovery key…', testid: 'ring-show', run: ringShowAgain }, { label: 'Enter the recovery key…', testid: 'ring-enter', run: ringEnterDialog }] : [];
  openMenu(el, way === 'folder' ? [...key, { label: 'Stop syncing…', testid: 'sync-off', danger: true, run: syncOff }]
    : way === 'direct' ? [{ label: 'Listen port…', testid: 'listen-port', run: listenPort }, { label: 'Stop syncing…', testid: 'direct-off', danger: true, run: directOff }] : [
    ...(on && !ring ? [{ label: 'Add a computer…', testid: 'hub-invite', run: inviteDialog }] : []),
    ...key,
    // also with a token of unknown hub (an earlier version's): leaving says the hub still lists this computer
    ...(on ? [{ label: 'Start the hub over…', testid: 'hub-start-over', danger: true, run: hubStartOverDialog }] : []),
    ...(leave ? [{ label: 'Leave the hub…', testid: 'hub-leave', danger: true, run: hubLeave }] : []),
  ]);
});
// a switch: saved through computers_set, which answers with the new status
action('computers-set', async (el) => {
  if (await mutate(() => call('computers_set', { [el.dataset.key]: el.checked }), 'Saved') === undefined) asSaved(el);
});
// joined before and switched to the folder: the hub's token is still here, so going back needs no new code
action('hub-use', () => { closeDialog(); mutate(() => call('computers_set', { sync_mode: 'hub' }), 'Syncing through your hub'); });
action('sync-folder-pick', async () => {
  closeDialog();
  const p = await pickFolder();
  const st = p && await mutate(() => call('computers_set', { sync_mode: 'folder', sync_folder: p }), 'Syncing through ' + p);
  // a new folder has nothing to restore, and one this computer cannot open yet is asked about after its key
  if (st && !afterJoin(st)) (await import('./restore.js')).welcomeBack(p);
});
async function syncOff() { if (await confirmDialog('Stop syncing', 'Leave the folder? Merged history stays on this computer, and the folder keeps what was written.', 'Leave')) mutate(() => call('computers_set', { sync_mode: 'off' }), 'Sync is off; the folder keeps what was written'); }
const directOff = async () => { if (await confirmDialog('Stop syncing', 'Stop connecting directly? Merged history stays on this computer. Phones that connect to this computer directly stop reaching it too.', 'Stop')) mutate(() => call('computers_set', { direct_connection: false }), 'Sync is off'); };
/** Change how you sync…: what leaving the way in use means, and the other two. */
action('way-change', () => {
  const c = S.cache.computers, hub = c.hub || {}, onHub = c.mode === 'hub', onFolder = c.mode === 'folder';
  const hubBtn = hub.joined && !hub.rejoin ? '<button class="btn-primary" data-act="hub-use" data-testid="change-hub">Use the hub</button>' : '<button class="btn-primary" data-act="hub-join" data-testid="change-hub">Join a hub…</button>';
  openDialog(`${dlgHead('Change how you sync')}<div class="b-dialog-content" data-testid="change-body"><p>${onHub ? 'This computer uses your hub. To use a shared folder or a direct connection, it must leave the hub first.' : onFolder ? 'This computer uses a shared folder. Choosing another way stops the folder on this computer, and the copies of backups and archived sessions in it.' : 'This computer connects to your other computers directly. Choosing another way stops that.'}</p>
    <p>Your history stays on this computer. Your other computers must change too, or they stop exchanging history with it.</p></div>
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button>${onHub ? '<button class="btn-secondary negT" data-act="hub-leave" data-testid="change-leave">Leave the hub…</button>'
    : `${onFolder ? '<button class="btn-secondary" data-act="way-direct" data-testid="change-direct">Connect directly…</button>' : '<button class="btn-secondary" data-act="sync-folder-pick" data-testid="change-folder">Use a folder…</button>'}${hubBtn}`}</span></div>`, { size: 'sm', label: 'Change how you sync' });
});
action('hub-leave', () => { closeDialog(); hubLeave(); });
// the folder first: two computers pair only while no other way is in use
action('way-direct', async () => { closeDialog(); if (await mutate(() => call('computers_set', { sync_mode: 'off' })) !== undefined) pairDialog('show'); });
// the port the direct connection listens on
function listenPort() {
  openDialog(`${dlgHead('Listen port')}<div class="form-field"><label for="lp-v">Port</label><input class="mono" id="lp-v" type="number" min="0" max="65535" value="${(S.cache.computers || {}).port || 0}" data-testid="lp-v"><span class="muted">0 picks a free port once and keeps it. Your other computers find this one by mDNS or by its address with this port.</span></div>
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="lp-ok" data-testid="lp-ok">Save</button></span></div>`, { size: 'sm', label: 'Listen port' });
  document.getElementById('lp-ok').onclick = async () => {
    const v = +document.getElementById('lp-v').value;
    if (!(v >= 0 && v <= 65535)) return toast('A port is 0 to 65535', true);
    closeDialog();
    mutate(() => call('computers_set', { listen_port: v }), 'Saved');
  };
}
// presence arrives every 10 s while a peer is connected: the page follows in place (the reconciler keeps what is being edited)
document.addEventListener('presence', () => { if (S.route.view === 'computers' && S.state && !dialogOpen()) render(true); });
