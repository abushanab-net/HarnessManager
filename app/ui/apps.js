// Apps, as the reference draws it: the finding, a warning bar per tool installed twice, a table of the installed
// tools and one of the rest (Tool, Installed, Newest in amber when newer, Installed by, Action, Show), a second copy as
// a sub-row, and the Harness Manager card. Installs and updates open in a terminal; the page watches the version after.

import { S, call, view, go, toast, attempt, mutate, confirmDialog, openMenu, openDialog, closeDialog, dlgHead, action, render, setAppUpdates, patch, asSaved, saveInList } from './core.js';
import { esc, hm, toolIcon, icon } from './lib.js';
import { libHead, plural } from './parts.js';

// "2.10.0" is newer than "2.9.3"
const newer = (a, b) => { const x = a.split('.').map(Number), y = b.split('.').map(Number); for (let i = 0; i < Math.max(x.length, y.length); i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0); } return false; };
const KIND = { native: 'native', npm: 'npm', brew: 'Homebrew', winget: 'winget', scoop: 'Scoop', choco: 'Chocolatey', unknown: 'manual' };
const kindOf = (c, a) => (KIND[c.kind] || c.kind) + (c.kind === 'native' && a.auto_updates ? ', updates itself' : '');
const panel = (title, count, body, testid) => `<section class="panel-card b-list" data-testid="${testid}"><div class="panel-head"><h2 class="panel-title">${title}</h2><span class="n">${count}</span></div>${body}</section>`;

view('apps', async (sheet) => {
  sheet.className = 'sheet';
  if (!S.cache.apps) patch(sheet, `<div class="page-body b-page" data-b-page="apps">${libHead('apps', 'Reading each tool\'s version…')}<section class="panel-card b-list"><div class="b-empty">${icon('clock')}<span class="muted">Reading each tool's version…</span></div></section></div>`);
  const [d, me] = await Promise.all([call('apps'), call('self_latest').catch(() => null)]);
  const st = S.state || (await call('state'));
  const hidden = st.settings.hidden_tools || [];
  const latest = (d.latest && d.latest.versions) || {}, errors = (d.latest && d.latest.errors) || {};
  const installed = d.apps.filter((a) => a.path), missing = d.apps.filter((a) => !a.path);
  const upd = (a) => a.path && latest[a.id] && a.version && newer(latest[a.id], a.version);
  const updates = installed.filter(upd);
  // a tool installed more than once: the copy that runs is named, the rest offered for removal
  const warn = installed.filter((a) => a.copies.length > 1).map((a) => {
    const runs = a.copies.find((c) => c.runs), other = a.copies.find((c) => !c.runs);
    const same = runs.version && other.version && runs.version === other.version;
    return `<div class="notice-bar warn" role="alert" data-testid="app-twice-${a.id}">${icon('alert')}<span><b>${esc(a.label)} is installed ${a.copies.length} times.</b> Your terminals run the ${esc(kindOf(runs, a))} copy${runs.version ? ' (' + esc(runs.version) + ')' : ''}; the ${esc(kindOf(other, a))} copy in <span class="mono">${esc(other.path)}</span> ${same ? 'is the same version' : other.version ? 'is ' + esc(other.version) : 'could not say its version'}. Keep one.</span>
      <button class="btn sm" data-act="app-remove-copy" data-id="${a.id}" data-path="${esc(other.path)}" data-kind="${esc(kindOf(other, a))}" data-testid="app-remove-${a.id}">Remove the ${esc(kindOf(other, a).split(' ')[0])} copy…</button></div>`;
  }).join('');
  // one row per tool: where it is, its version, the newest one, how it was installed, the action and Show; other copies under it
  const row = (a) => {
    const l = latest[a.id], n = upd(a), runs = a.copies.find((c) => c.runs);
    const act = !a.path
      ? (a.install.length ? `<button class="btn sm" data-act="app-install" data-id="${a.id}" data-testid="app-install-${a.id}">Install…</button>` : a.download ? `<button class="btn sm" data-act="app-site" data-url="${esc(a.download)}">Website</button>` : '')
      : a.update ? (n ? `<button class="btn sm tonal" data-act="app-update" data-id="${a.id}" data-label="${esc(a.label)}" data-to="${esc(l)}" title="${esc(a.update.label)}: ${esc(a.update.command)}" data-testid="app-update-${a.id}">Update to ${esc(l)}</button>` : `<span class="pill ${l ? 'ok' : ''}">${icon(l ? 'check' : 'empty', true)}${l ? 'Up to date' : 'Not checked'}</span><button class="btn sm quiet" data-act="app-update" data-id="${a.id}" data-label="${esc(a.label)}" title="${esc(a.update.label)}: ${esc(a.update.command)}" data-testid="app-update-${a.id}">Update</button>`) : '';
    const newest = l ? `<span class="${n ? 'b-newer' : ''}" title="${n ? 'Newer than the installed version' : 'The newest version the vendor offers'}">${esc(l)}</span>` : errors[a.id] ? `<span class="muted" title="${esc(errors[a.id])}">could not check</span>` : '<span class="muted">not checked</span>';
    const shown = !hidden.includes(a.id);
    return `<tr data-key="app-${a.id}" data-testid="app-${a.id}"><td><div class="b-tool">${toolIcon(a.id, 22)}<div><b>${esc(a.label)}</b><div class="${a.path ? 'mono ' : ''}b-command" title="${esc(a.path || '')}">${a.path ? esc(a.path) : a.install.length ? 'Not installed' : 'Not installed; get it from its website'}</div></div></div></td>
      <td>${a.path ? esc(a.version || '?') : '<span class="muted">none</span>'}</td><td>${newest}</td><td data-testid="app-kind-${a.id}">${runs ? esc(kindOf(runs, a)) : ''}</td>
      <td><div class="page-actions">${act}${a.path ? `<button class="btn sm icon quiet" data-act="app-menu" data-id="${a.id}" data-path="${esc(a.path)}" aria-label="More for ${esc(a.label)}" title="More for ${esc(a.label)}" aria-haspopup="menu">${icon('more')}</button>` : ''}</div></td>
      <td><label class="sw"><input type="checkbox" role="switch" data-act="app-show" data-id="${a.id}" ${shown ? 'checked' : ''} aria-label="Show ${esc(a.label)} on Accounts, MCP servers, Skills and System prompts" data-testid="app-show-${a.id}"><i></i><b></b></label></td></tr>
      ${a.copies.filter((c) => !c.runs).map((c) => `<tr class="b-copy-row" data-key="copy-${esc(c.path)}" data-testid="app-copy-${a.id}"><td colspan="4"><span class="mono">${esc(c.path)}</span><span class="muted">, ${esc(c.version || '?')}, ${esc(kindOf(c, a))}; a second copy, not first on the PATH</span></td><td colspan="2"><button class="btn sm quiet danger" data-act="app-remove-copy" data-id="${a.id}" data-path="${esc(c.path)}" data-kind="${esc(kindOf(c, a))}">Remove…</button></td></tr>`).join('')}`;
  };
  const table = (rows, head = true) => `<table class="replies-table b-apps"><thead class="${head ? '' : 'b-sr-head'}"><tr><th>Tool</th><th>Installed</th><th>Newest</th><th>Installed by</th><th>Action</th><th>Show</th></tr></thead><tbody>${rows.map(row).join('')}</tbody></table>`;
  const status = `${installed.length} of ${plural(d.apps.length, 'tool')} installed; ${updates.length ? `${plural(updates.length, 'tool has', 'tools have')} an update` : !d.latest ? 'the newest versions are not checked yet' : 'all up to date'}${d.latest ? ', checked ' + esc(hm(d.latest.at)) : ''}.`;
  patch(sheet, `<div class="page-body b-page" data-b-page="apps">
    ${libHead('apps', status, `<button class="btn tonal" data-act="apps-check" data-testid="apps-check">${icon('refresh')}Check for updates</button>`)}
    ${warn}
    ${panel('Installed', installed.length, installed.length ? table(installed) : `<div class="b-empty">${icon('empty')}<span><b>None of the tools is installed yet.</b> <span class="muted">Install one below.</span></span></div>`, 'apps-installed')}
    ${missing.length ? panel('Not installed', missing.length, table(missing, false), 'apps-missing') : ''}
    <section class="panel-card b-list b-self"><div class="b-one"><h2 class="panel-title">Harness Manager</h2><span>${esc(st.version)}, ${me && me.version ? `${esc(me.version)} available` : me ? 'the newest' : 'not checked yet'}</span><span class="pill ${me && me.version ? 'warn' : me ? 'ok' : ''}">${icon(me && me.version ? 'alert' : me ? 'check' : 'empty', true)}${me && me.version ? 'Update available' : me ? 'Up to date' : 'Not checked'}</span>
      <span class="grow"></span><span class="muted hide-n">Checks at launch and every hour, signed updates only</span><button class="btn sm" data-act="go-settings-updates">Update settings</button></div></section>
  </div>`);
  S.cache.apps = d.apps;
  if (d.updates != null) setAppUpdates(d.updates); // counted against the versions installed now: an applied update leaves it
});
action('go-settings-updates', () => go('settings', { tab: 'updates' }));

action('apps-check', async () => {
  toast('Asking each vendor for the newest versions…');
  const r = await attempt(() => call('apps_latest'));
  if (!r) return;
  setAppUpdates(r.updates);
  const bad = Object.keys(r.errors || {});
  if (bad.length) toast(`Could not check ${bad.join(', ')}: ${r.errors[bad[0]]}`, true);
  render();
});
// after a terminal runs an install or update, the page watches the tool for two minutes and redraws once `said` has
// something to say of it: by default that its version changed
const versionSaid = (before) => (a) => ((a.version || null) !== before ? (a.path ? `${a.label} is now ${a.version || 'installed'}` : `${a.label} is uninstalled`) : '');
function watchApp(id, said) {
  const end = Date.now() + 120000;
  const t = setInterval(async () => {
    if (Date.now() > end || S.route.page !== 'apps') return clearInterval(t);
    const d = await call('apps').catch(() => null);
    const a = d && d.apps.find((x) => x.id === id);
    const s = a && said(a);
    if (s) { clearInterval(t); toast(s); render(); }
  }, 5000);
}
const runIn = (cmd, id, before, said = versionSaid(before)) => { if (cmd) { toast(`Running in a new terminal: ${cmd}`); watchApp(id, said); } };
action('app-update', async (el) => {
  const id = el.dataset.id, a = (S.cache.apps || []).find((x) => x.id === id) || {};
  // a running tool can hold its own files open; say so before the update fails on them
  const open = ((S.state && S.state.profiles) || []).filter((p) => p.harness === id).reduce((n, p) => n + p.running.length, 0);
  if (open && !(await confirmDialog('Update ' + el.dataset.label, `Update ${esc(el.dataset.label)}${el.dataset.to ? ' to ' + esc(el.dataset.to) : ''}? ${open} ${open === 1 ? 'console is' : 'consoles are'} running it, and the update may not be able to replace files they use.`, 'Update', false))) return;
  runIn(await attempt(() => call('app_update', { id })), id, a.version || null);
});
action('app-install', (el) => {
  const a = (S.cache.apps || []).find((x) => x.id === el.dataset.id);
  if (!a) return;
  // a way whose package manager is not here stays in the list, with what it needs, and cannot be pressed
  openDialog(`${dlgHead('Install ' + a.label)}${a.install.map((m) => `<div class="account-session" data-testid="method-${esc(m.id)}"><div><b>${esc(m.label)}</b><div class="mono b-command">${esc(m.command)}</div>${m.missing ? `<div class="small warnT">Cannot run: ${esc(m.missing)} was not found on this computer.</div>` : ''}</div><button class="btn sm tonal" data-act="app-install-method" data-id="${a.id}" data-m="${esc(m.id)}" ${m.missing ? `disabled title="Install ${esc(m.missing)} first, then restart Harness Manager"` : ''}>${m.missing ? 'Not available' : 'Use method'}</button></div>`).join('')}
    ${a.install.every((m) => m.missing) && a.download ? `<p class="small">None of these can run yet. <button class="btn sm" data-act="app-site" data-url="${esc(a.download)}">Open its website</button></p>` : ''}
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button></span></div>`, { size: 'sm', label: 'Install ' + a.label });
});
action('app-install-method', async (el) => { closeDialog(); runIn(await attempt(() => call('app_install', { id: el.dataset.id, method: el.dataset.m })), el.dataset.id, null); });
action('app-remove-copy', async (el) => {
  if (!(await confirmDialog('Remove this copy?', `The ${esc(el.dataset.kind)} copy at <span class="mono">${esc(el.dataset.path)}</span> is removed in a terminal window. The copy your terminals run stays.`, 'Remove'))) return;
  // done when that copy is gone: the version the terminals run does not change with it
  const { id, path, kind } = el.dataset;
  runIn(await attempt(() => call('app_remove_copy', { id, path })), id, null, (a) => ((a.copies || []).some((c) => c.path === path) ? '' : `The ${kind} copy of ${a.label} is removed`));
});
action('app-show', async (el) => {
  if (await saveInList('hidden_tools', el.dataset.id, !el.checked) === undefined) asSaved(el);
});
action('app-site', (el) => attempt(() => call('open_url', { url: el.dataset.url })));
action('app-menu', (el) => {
  const a = (S.cache.apps || []).find((x) => x.id === el.dataset.id) || { install: [] };
  openMenu(el, [
    ...(a.update ? [{ label: a.update.label, run: () => document.querySelector(`[data-testid=app-update-${a.id}]`)?.click() }] : []),
    ...(a.install.filter((m) => m.id === 'native' && !(a.update && a.update.id === 'native')).map((m) => ({ label: 'Reinstall with the vendor\'s installer', run: async () => runIn(await attempt(() => call('app_install', { id: a.id, method: m.id })), a.id, a.version || null) }))),
    { label: 'Open its folder', run: () => attempt(() => call('open_folder', { path: el.dataset.path.replace(/[\\/][^\\/]+$/, '') })) },
    { label: 'Copy its path', run: async () => { await navigator.clipboard.writeText(el.dataset.path); toast('Copied'); } },
    ...(a.update ? [{ label: 'Copy the update command', run: async () => { await navigator.clipboard.writeText(a.update.command); toast('Copied: ' + a.update.command); } }] : []),
    { sep: true },
    { label: 'Uninstall…', danger: true, testid: `app-uninstall-${a.id}`, run: () => uninstall(a) },
  ]);
});
async function uninstall(a) {
  const open = ((S.state && S.state.profiles) || []).filter((p) => p.harness === a.id).reduce((n, p) => n + p.running.length, 0);
  const copies = a.copies || [];
  const body = `${copies.length > 1 ? `All ${copies.length} copies of ${esc(a.label)} are` : `${esc(a.label)} at <span class="mono">${esc(a.path)}</span> is`} removed in a terminal window, each the way it was installed. Its accounts, settings and sessions stay, so installing it again picks them up.${open ? ` <b>${open} ${open === 1 ? 'console is' : 'consoles are'} running it: close ${open === 1 ? 'it' : 'them'} first, or the files in use cannot be removed.</b>` : ''}`;
  if (!(await confirmDialog('Uninstall ' + a.label + '?', body, 'Uninstall'))) return;
  runIn(await attempt(() => call('app_uninstall', { id: a.id })), a.id, a.version || null);
}
