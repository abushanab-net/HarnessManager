// A folder in VS Code with chosen accounts: one Claude account and one Codex account per window, remembered for the
// folder (core: vscode.rs). Today's New session panel, the project cards, the account window and the restart notice;
// and a session resumed in its tool's extension, from every Resume.
import { S, call, render, attempt, toast, changed, loadState, action, openDialog, closeDialog, dlgHead, pickFolder, acctName } from './core.js';
import { esc, icon, toolIcon } from './lib.js';
import { accountViews, wkof } from './limits.js';

const TOOLS = [['claude', 'Claude'], ['codex', 'Codex']];
let vs = null;
/** Read again whether VS Code and its extensions are here, and what is remembered per folder. */
export const readVs = () => call('vscode_status').catch(() => null).then((v) => (vs = v));
export const vsHere = () => !!(vs && vs.installed);
/** Why an account cannot be used in VS Code; '' when it can. `p` is a profile of the state. */
export function vsBlocked(p) {
  if (!TOOLS.some(([t]) => t === p.harness)) return 'Works with Claude Code and Codex only';
  if (p.kind !== 'subscription') return 'Subscription accounts only';
  if (!vs || !vs.extensions[p.harness]) return `${p.harness === 'claude' ? 'Claude Code' : 'Codex'} extension not installed`;
  return p.identity.logged_in && !p.identity.needs_login ? '' : 'Not logged in';
}
/** This account (its name) can be used in VS Code here. */
export const vsCan = (name) => { const p = vsHere() && profiles().find((x) => x.name === name); return !!p && !vsBlocked(p); };
const profiles = () => (S.state && S.state.profiles) || [];
const samePath = (a, b) => { const n = (x) => { const s = x.replace(/\\/g, '/').replace(/\/+$/, ''); return S.state && S.state.os === 'windows' ? s.toLowerCase() : s; }; return n(a) === n(b); };
const lastPart = (p) => p.split(/[\\/]/).filter(Boolean).pop() || p;
/** The accounts remembered for a folder that can still be used: { claude?, codex? }. */
export function vsPicks(dir) {
  const k = (dir && vs && vs.folders.find((f) => samePath(f.folder, dir))) || {};
  return Object.fromEntries(TOOLS.map(([t]) => [t, k[t]]).filter(([, n]) => { const p = n && profiles().find((x) => x.name === n); return p && !vsBlocked(p); }));
}
/** The folder's picks with `name` for its tool. */
export const vsWith = (dir, name) => ({ ...vsPicks(dir), [profiles().find((p) => p.name === name).harness]: name });
/** The picks with `name` pressed: it replaces the other account of its tool; pressed again, it is let go. */
export function vsToggle(picks, name) { const t = profiles().find((p) => p.name === name).harness, { [t]: was, ...rest } = picks; return was === name ? rest : { ...rest, [t]: name }; }
export const vsAny = (picks) => TOOLS.some(([t]) => picks[t]);
/** What the picks come to, in a sentence (markup). */
export function vsSay(picks) {
  const on = TOOLS.filter(([t]) => picks[t]), off = TOOLS.filter(([t]) => !picks[t] && vs && vs.extensions[t]);
  if (!on.length) return 'Pick one account, or one Claude account and one Codex account.';
  const main = (t) => profiles().find((p) => p.main && p.harness === t);
  return `${on.map(([t, l]) => `${l} uses <b>${esc(acctName(picks[t]))}</b>`).join(' and ')}. ${off.map(([t, l]) => `${l} stays on your main account${main(t) ? ', ' + esc(main(t).label) : ''}. `).join('')}Remembered for this folder.`;
}

/** Open a folder with these accounts. `closed`: the reader says its window is closed. An open window cannot change
 * accounts, so one that is in the way is said in the account window, where the choice can still change. */
export async function vsOpen(dir, picks, closed = false) {
  toast(`Opening ${lastPart(dir)} in VS Code…`);
  const r = await attempt(() => call('vscode_open', { folder: dir, ...picks, closed }));
  if (!r) return;
  if (r.state !== 'opened') return vsDialog(dir, picks, r);
  closeDialog();
  toast(`Opened ${lastPart(dir)} in VS Code`);
  await readVs();
  render();
}

/** Why no window opened (`r`: the core's answer), as [what, what to do]. */
function vsWhy(r) {
  const name = esc(lastPart(r.folder)), used = r.with && TOOLS.filter(([t]) => r.with[t]).map(([t]) => esc(acctName(r.with[t]))).join(' and ');
  return r.state === 'unconfirmed' ? [`${name} did not open with these accounts`, 'If its VS Code window is still open, save your work and close it, then try again.']
    : used ? [`${name} is already open in VS Code`, `That window uses ${used}, and an open window cannot change accounts. Save your work and close it first.`]
    : [`${name} may still be open in VS Code`, 'An open window cannot change accounts. If it is open, save your work and close it first.'];
}
const warnBox = (w) => `<div class="well vs-warn" role="alert" data-testid="vs-warn"><b>${w[0]}</b><span>${w[1]}</span></div>`;

/** Resume a session in VS Code. `go(closed)` asks the core, which answers as for a folder; `r`: its answer when it was
 * asked already. A window in the way is said first, then it is asked again. */
export async function vsResume(go, r = null) {
  if (!r) { toast('Opening the session in VS Code…'); r = await attempt(() => go(false)); }
  if (!r) return;
  if (r.state === 'opened') { closeDialog(); toast('Resumed in VS Code'); await readVs(); return changed(); }
  openDialog(`${dlgHead('Resume in VS Code')}${warnBox(vsWhy(r))}
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="vs-again" data-testid="vs-again">I closed it, open now</button></span></div>`, { size: 'sm', label: 'Resume in VS Code' });
  const b = document.getElementById('vs-again');
  b.onclick = async () => { b.disabled = true; const again = await attempt(() => go(true)); if (again) return vsResume(go, again); b.disabled = false; };
}

/** The account window: the folder, one list of accounts, and Open. `r`: why the last try did not open it. */
export async function vsDialog(dir, picks, r = null) {
  const [st] = await Promise.all([loadState(), readVs()]);
  if (!vsHere()) return toast('VS Code was not found on this computer.', true);
  const accts = accountViews(st, S.cache.extra || {}, Date.now(), S.cache.computers).filter((a) => TOOLS.some(([t]) => t === a.tool) && a.kind === 'subscription');
  const list = accts.sort((a, b) => a.tool.localeCompare(b.tool));
  let now = picks || vsPicks(dir);
  const warn = r && vsWhy(r);
  openDialog(`${dlgHead('Open in VS Code')}
    <div class="form-field"><label>Folder</label><div class="field-row"><span class="mono" data-testid="vs-dir">${esc(dir)}</span><button class="btn-secondary" id="vs-choose">Choose folder…</button></div></div>
    <div class="form-field"><label>Account</label><div class="vs-list" role="group" aria-label="Account" id="vs-accts"></div></div>
    ${warn ? warnBox(warn) : ''}<span class="muted" id="vs-say" aria-live="polite" data-testid="vs-say"></span>
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="vs-ok" data-testid="vs-ok">${warn ? 'I closed it, open now' : 'Open in VS Code'}</button></span></div>`, { size: 'sm', label: 'Open in VS Code' });
  const $ = (id) => document.getElementById(id);
  const draw = () => {
    $('vs-accts').innerHTML = list.map((a) => { const off = vsBlocked(a.p), on = now[a.tool] === a.id, w = wkof(a);
      return `<button type="button" class="vs-acct ${on ? 'on' : ''}" aria-pressed="${on}" ${off ? 'disabled' : ''} data-name="${esc(a.id)}" data-testid="vs-acct-${esc(a.id)}">${toolIcon(a.tool, 18)}<b class="trunc">${esc(a.name)}</b><span class="muted">${off ? esc(off) : w ? `${w.left}% of the week left` : ''}</span>${on ? icon('check', true) : '<span></span>'}</button>`; }).join('') || '<span class="muted">No Claude Code or Codex account yet.</span>';
    $('vs-say').innerHTML = vsSay(now);
    $('vs-ok').disabled = !vsAny(now);
  };
  draw();
  $('vs-accts').onclick = (e) => { const b = e.target.closest('[data-name]'); if (!b) return; now = vsToggle(now, b.dataset.name); draw(); document.querySelector(`#vs-accts [data-name="${CSS.escape(b.dataset.name)}"]`).focus(); };
  $('vs-choose').onclick = async () => { const v = await pickFolder(); if (v) vsDialog(v); };
  $('vs-ok').onclick = async () => { $('vs-ok').disabled = true; await vsOpen(dir, now, !!warn); if ($('vs-ok')) $('vs-ok').disabled = false; };
}

const chips = (picks) => TOOLS.filter(([t]) => picks[t]).map(([t]) => `<span class="pc-acct">${toolIcon(t, 14)}${esc(acctName(picks[t]))}</span>`).join('');
/** A project card's line: the accounts its window uses, and Open. */
export function vsLine(dir, key) {
  if (!vsHere() || !dir) return '';
  const picks = vsPicks(dir), any = vsAny(picks), d = `data-dir="${esc(dir)}"`;
  return `<div class="vs-line" data-testid="vs-${esc(key)}">${icon('vscode')}<span class="small muted">VS Code</span>${any ? chips(picks) : '<span class="small muted">no accounts chosen yet</span>'}<span class="grow"></span>${any
    ? `<button class="btn sm quiet" data-act="vs-pick" ${d} data-testid="vs-change-${esc(key)}">Change…</button><button class="btn sm tonal" data-act="vs-open" ${d} data-testid="vs-open-${esc(key)}">Open in VS Code</button>`
    : `<button class="btn sm" data-act="vs-pick" ${d} data-testid="vs-open-${esc(key)}">Open in VS Code…</button>`}</div>`;
}
/** Today's notice: the folders VS Code brought back after a restart, without the accounts they were opened with. */
export function vsNotice() {
  const back = ((vs && vs.folders) || []).filter((f) => f.restarted);
  if (!back.length) return '';
  const row = (f) => { const d = `data-dir="${esc(f.folder)}"`, picks = vsPicks(f.folder); return `<li><b class="trunc" title="${esc(f.folder)}">${esc(lastPart(f.folder))}</b><span class="vs-ch">${chips(picks)}</span><button class="btn sm quiet" data-act="vs-pick" ${d}>Change account…</button><button class="btn sm tonal" data-act="vs-reopen" ${d} ${vsAny(picks) ? '' : 'disabled'}>Reopen</button></li>`; };
  return `<section class="card vs-rst" role="status" data-key="vs-notice" data-testid="vs-notice"><header><div><b>VS Code was restarted</b><p>These windows may be back on your main accounts. Close each one in VS Code, then reopen it here.</p></div><button class="btn sm quiet" data-act="vs-dismiss" data-testid="vs-dismiss">Dismiss</button></header><ul>${back.map(row).join('')}</ul></section>`;
}
action('vs-pick', (el) => vsDialog(el.dataset.dir));
action('vs-open', (el) => vsOpen(el.dataset.dir, vsPicks(el.dataset.dir)));
action('vs-reopen', (el) => vsOpen(el.dataset.dir, vsPicks(el.dataset.dir), true));
action('vs-dismiss', async () => { await attempt(() => call('vscode_dismiss')); await readVs(); render(); });
