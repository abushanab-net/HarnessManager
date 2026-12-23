// Connections (API keys, servers and the local router), as the reference draws it: the finding, the router card with its four stats (failovers amber,
// errors and paused providers red, with the word beside the number), the connections table with the accounts that use each, the routes the
// user made as chains and the recent requests; Add connection / Add route as dialogs. The old usage address still redirects.

import { call, view, attempt, mutate, changed, acctName, openDialog, closeDialog, dlgHead, confirmDialog, action, patch, loadState, keyStore, toast } from './core.js';
import { esc, fmt, hm, dur, icon } from './lib.js';
import { libHead } from './parts.js';

// (#usage was an old name of Accounts that led there; it is the Usage page now, drawn in accounts.js)

const panel = (title, body, testid = '', count = null) => `<section class="panel-card b-list" ${testid ? `data-testid="${testid}"` : ''}><div class="panel-head"><h2 class="panel-title">${title}</h2>${count == null ? '' : `<span class="n">${count}</span>`}</div>${body}</section>`;
const empty = (title, text = '') => `<div class="b-empty">${icon('empty')}<span><b>${esc(title)}</b> <span class="muted">${esc(text)}</span></span></div>`;
/** A state in a pill, in its tone ('ok', 'bad', 'warn', 'acc' or ''), with its mark, so the tone never rests on colour. */
const pill = (text, tone, ico = '') => `<span class="pill ${tone}">${ico ? icon(ico, true) : ''}${esc(text)}</span>`;
const secs = (ms) => (ms == null ? '<span class="muted">none yet</span>' : (ms / 1000).toFixed(1) + ' s');
const n = (c, one, many) => `${c.toLocaleString()} ${c === 1 ? one : many}`;

view('routing', async (sheet) => {
  sheet.className = 'sheet';
  const [r] = await Promise.all([call('routing'), loadState()]);
  const now = r.now, x = r.stats;
  const paused = (id) => !!(r.breakers[id] && r.breakers[id].state === 'open');
  const nPaused = r.providers.filter((p) => paused(p.id)).length;
  const users = (route) => r.routed_profiles.filter((p) => p.route === route).map((p) => acctName(p.name));
  // an account's own order of connections (Add account makes it) is shown as "used by" on each connection, not as a route
  const made = r.routes.filter((x2) => !x2.auto), usedBy = (id) => [...new Set(r.routes.filter((x2) => x2.providers.includes(id)).flatMap((x2) => users(x2.id)))];
  const pname = (id) => (r.providers.find((p) => p.id === id) || { name: id }).name;
  // a route's providers as a chain: serving (only while the router runs), paused with when it is tried again, or standing by
  const chain = (x2) => x2.providers.map((id, k) => {
    const b = r.breakers[id] || {}, isDefault = x2.mode === 'aggregate' && (x2.default_provider || x2.providers[0]) === id;
    const serving = x2.mode !== 'aggregate' && r.running && x2.providers.find((p) => !paused(p)) === id;
    const state = paused(id) ? `paused${b.retry_at && b.retry_at > now ? ', retry ' + dur(b.retry_at - now) : ''}` : x2.mode === 'aggregate' ? (isDefault ? 'default' : 'hm-' + id + '--… models') : serving ? 'serving' : 'standby';
    return `${k ? '<span class="then">then</span>' : ''}<span class="pill candidate-pill ${paused(id) ? 'warn b-warn' : serving ? 'ok' : ''}"><b>${esc(pname(id))}</b>, <span>${esc(state)}</span></span>`;
  }).join('');
  const status = r.running ? `The local router is running on 127.0.0.1:${r.port}; ${n(x.requests, 'request', 'requests')} in 24 h${nPaused ? `, ${n(nPaused, 'provider', 'providers')} paused` : x.errors ? `, ${n(x.errors, 'error', 'errors')}` : ''}.` : 'The local router is stopped.';
  const stat = (label, v, tone) => `<div data-key="stat-${label}"><b class="${v && tone ? 'b-' + tone : ''}">${v.toLocaleString()}${v && tone ? `<small> ${label === 'Paused providers' ? 'paused' : label.toLowerCase()}</small>` : ''}</b><span class="muted">${label}</span></div>`;
  patch(sheet, `<div class="page-body b-page" data-b-page="routing">
    ${libHead('routing', status, `<button class="btn" data-act="provider-add" data-testid="provider-add">Add connection</button><button class="btn tonal" data-act="route-add" data-testid="route-add" ${r.providers.length ? '' : 'disabled'}>${icon('plus')}Add route</button>`)}
    <section class="panel-card b-router"><div class="b-one"><h2 class="panel-title">Local router</h2><span class="pill ${r.running ? 'ok' : ''}" data-testid="router-state">${icon(r.running ? 'play' : 'empty', true)}${r.running ? 'running' : 'stopped'}</span>
      <div class="b-router-stats">${stat('Requests, 24 h', x.requests)}${stat('Failovers', x.failovers, 'warn')}${stat('Errors', x.errors, 'danger')}${stat('Paused providers', nPaused, 'danger')}</div>
      <span class="grow"></span><span class="muted hide-n">${n(r.providers.length, 'connection', 'connections')}, ${r.routed_profiles.length ? n(r.routed_profiles.length, 'account uses', 'accounts use') + ' them' : 'no account uses one'}</span>${r.running ? '<button class="btn sm" data-act="router-stop">Stop router</button>' : '<button class="btn sm" data-act="router-start" data-testid="router-start">Start router</button>'}</div></section>
    ${panel('Routes', made.map((x2) => `<div class="b-route" data-key="route-${esc(x2.id)}"><b class="mono b-route-id trunc" title="${esc(x2.id)}">${esc(x2.id)}</b><span>${pill(x2.mode, 'acc')}</span>
        <div class="b-route-what"><div class="b-chain">${chain(x2)}<span class="muted">${users(x2.id).length ? 'used by ' + esc(users(x2.id).join(', ')) : 'no account yet'}</span></div>
          <span class="muted b-how">${x2.mode === 'aggregate' ? 'One model list from all its providers, converted between the Anthropic and OpenAI formats.' : 'Tries each provider in order; one that fails three times in a row is skipped for a while.'}</span></div>
        <span class="racts"><button class="btn sm quiet danger" data-act="route-remove" data-id="${esc(x2.id)}" data-users="${esc(users(x2.id).join(', '))}">Remove…</button></span></div>`).join('') || empty('No routes.', 'Accounts name their connections themselves; a route is a list to share between accounts.'), 'routes', made.length)}
    ${panel('Connections', r.providers.length ? `<div class="table-wrap"><table class="replies-table b-providers"><thead><tr><th>Connection</th><th>Used by</th><th>Format, endpoint</th><th>Key</th><th>Breaker</th><th>Requests, 24 h</th><th>First chunk p95</th><th><span class="b-sr">Actions</span></th></tr></thead><tbody>${r.providers.map((p) => { const b = r.breakers[p.id] || {}, ps = x.providers[p.id] || {}; return `<tr data-key="provider-${esc(p.id)}"><td><b>${esc(p.name)}</b>${p.name === p.id ? '' : `<div class="mono b-command">${esc(p.id)}</div>`}</td><td>${esc(usedBy(p.id).join(', ')) || '<span class="muted">no account yet</span>'}</td><td>${esc(FORMAT[p.format] || p.format)}<div class="mono b-command" title="${esc(p.base_url)}">${esc(p.base_url)}</div></td><td>${p.no_key ? pill('Not needed', '') : r.keys[p.id] ? pill('Saved', 'ok', 'check') : pill('Missing', 'bad', 'key')}</td><td>${paused(p.id) ? pill(`Open, ${b.failures} failures`, 'bad', 'alert') : pill('Closed', '')}</td><td>${(ps.requests || 0).toLocaleString()}</td><td>${secs(ps.p95_first)}</td><td class="b-actions-cell"><button class="btn sm quiet" data-act="provider-test" data-id="${esc(p.id)}" data-testid="provider-test-${esc(p.id)}">Test</button><button class="btn sm quiet danger" data-act="provider-remove" data-id="${esc(p.id)}" data-users="${esc(usedBy(p.id).join(', '))}">Remove…</button></td></tr>`; }).join('')}</tbody></table></div>` : empty('No connections yet.', 'Add OpenRouter, DeepSeek, your own server or any Anthropic- or OpenAI-compatible endpoint.'), 'providers', r.providers.length)}
    ${panel('Recent requests through the router', r.log.length ? `<div class="table-wrap"><table class="replies-table"><thead><tr><th>Time</th><th>Account</th><th>Route, provider</th><th>Model</th><th>Status</th><th class="num">First chunk</th><th class="num">Time</th><th class="num">Tokens</th></tr></thead><tbody>${r.log.map((l) => `<tr><td>${esc(hm(l.ts))}</td><td>${esc(acctName(l.profile))}</td><td>${esc(l.route)}, ${esc(pname(l.provider))}</td><td class="mono">${esc(l.model)}</td><td class="${l.status === 200 ? 'b-good' : 'b-danger'}">${l.status || 'failed'}</td><td class="num">${l.first_ms == null ? '—' : (l.first_ms / 1000).toFixed(1) + ' s'}</td><td class="num">${l.ms == null ? '—' : (l.ms / 1000).toFixed(1) + ' s'}</td><td class="num">${l.input + l.output ? fmt(l.input + l.output) : '—'}</td></tr>`).join('')}</tbody></table></div>` : empty('No requests yet.'))}
  </div>`);
});
/** A provider's format as its dialog names it. */
const FORMAT = { anthropic: 'Anthropic Messages', openai: 'OpenAI Chat Completions' };
action('router-start', () => mutate(() => call('router_start'), 'Router started'));
action('router-stop', () => mutate(() => call('router_stop'), 'Router stopped'));

const field = (id, label, extra = '', hint = '') => `<div class="form-field"><label for="${id}">${label}</label><input id="${id}" ${extra}>${hint ? `<span class="muted">${hint}</span>` : ''}</div>`;
const foot = (okId, okLabel) => `<div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="${okId}" data-testid="${okId}">${okLabel}</button></span></div>`;
// known providers fill the endpoint and format; Custom leaves them to type
const PRESETS = {
  custom: ['', 'anthropic', ''],
  anthropic: ['Anthropic API', 'anthropic', 'https://api.anthropic.com'],
  openai: ['OpenAI API', 'openai', 'https://api.openai.com/v1'],
  openrouter: ['OpenRouter', 'openai', 'https://openrouter.ai/api/v1'],
  deepseek: ['DeepSeek', 'openai', 'https://api.deepseek.com/v1'],
};
action('provider-add', async () => {
  const saved = (await attempt(() => call('routing')))?.providers;
  if (!saved) return;
  openDialog(`${dlgHead('Add a connection')}
    <div class="form-field"><label for="pv-preset">Service</label><select id="pv-preset" data-act="pv-preset">${Object.entries(PRESETS).map(([id, [name]]) => `<option value="${id}">${name || 'Other address, or your own server'}</option>`).join('')}</select></div>
    ${field('pv-id', 'Id', 'placeholder="openrouter" data-testid="pv-id"')}
    ${field('pv-name', 'Name', 'placeholder="OpenRouter"')}
    <div class="form-field"><label for="pv-format">Format</label><select id="pv-format" data-testid="pv-format"><option value="anthropic">Anthropic Messages</option><option value="openai">OpenAI Chat Completions</option></select></div>
    ${field('pv-url', 'Base URL', 'type="url" placeholder="https://openrouter.ai/api/v1" data-testid="pv-url"', 'Anthropic: the root (…/v1/messages is added). OpenAI: up to /v1 (…/chat/completions is added).')}
    ${field('pv-models', 'Models (comma separated)', 'placeholder="deepseek/deepseek-v4, z-ai/glm-5" data-testid="pv-models"', 'The first is used when a request names a model this provider lacks.')}
    ${field('pv-key', 'Key', 'type="password" autocomplete="off" data-testid="pv-key"', `Kept in ${esc(keyStore())}, never in the account list.`)}
    <div class="form-field"><label class="b-switch"><input type="checkbox" id="pv-nokey" data-testid="pv-nokey"> It needs no key (a server of your own)</label></div>
    <div class="notice-bar warn" id="pv-same" role="status" data-testid="pv-same" hidden></div>
    <div class="form-field"><label class="b-switch"><input type="checkbox" id="pv-test" data-testid="pv-test" checked> Test the connection before adding</label><span class="muted">Asks the first model for a few tokens with this key; a connection that fails is not added.</span></div>
    ${foot('pv-save', 'Add connection')}`, { label: 'Add a connection' });
  const save = document.getElementById('pv-save'), same = () => saved.find((x) => x.id === document.getElementById('pv-id').value.trim()), okLabel = () => (same() ? 'Replace it' : 'Add connection');
  // the id of a saved one replaces it: said before, not after
  const card = document.querySelector('.modal-card'), check = () => {
    const x = same(), bar = document.getElementById('pv-same'), none = document.getElementById('pv-nokey').checked;
    bar.hidden = !x;
    if (x) bar.innerHTML = `<span><b>${esc(x.id)}</b> is already saved. Going on replaces its address, models and key for every account that uses it.</span>`;
    document.getElementById('pv-key').disabled = none;
    if (!save.disabled) save.textContent = okLabel();
  };
  card.addEventListener('input', check); card.addEventListener('change', () => setTimeout(check));
  save.onclick = async () => {
    const g = (id) => document.getElementById(id).value.trim();
    const p = { id: g('pv-id'), name: g('pv-name'), format: g('pv-format'), base_url: g('pv-url'), models: g('pv-models'), key: document.getElementById('pv-nokey').checked ? '' : g('pv-key'), no_key: document.getElementById('pv-nokey').checked };
    save.disabled = true;
    try {
      if (document.getElementById('pv-test').checked) {
        save.textContent = 'Testing…';
        if (!await attempt(() => call('provider_test', p)) || !save.isConnected) return; // cancelled while it was tested
      }
      if (await attempt(() => call('provider_add', p), 'Connection saved')) { if (save.isConnected) closeDialog(); changed(); }
    } finally { if (save.isConnected) { save.disabled = false; save.textContent = okLabel(); } }
  };
});
action('pv-preset', (el) => {
  const [name, format, url] = PRESETS[el.value], set = (id, v) => { document.getElementById(id).value = v; };
  set('pv-id', el.value === 'custom' ? '' : el.value); set('pv-name', name); set('pv-format', format); set('pv-url', url);
});
action('provider-test', async (el) => {
  el.disabled = true; el.textContent = 'Testing…';
  try { const said = await attempt(() => call('provider_test', { id: el.dataset.id })); if (said) toast(`${el.dataset.id}: ${said}`); }
  finally { if (el.isConnected) { el.disabled = false; el.textContent = 'Test'; } }
});
action('provider-remove', async (el) => {
  // one an account uses is not removed (the core refuses): say which
  if (el.dataset.users) return toast(`Used by ${el.dataset.users}: remove or change that first, then the connection.`, true);
  if (await confirmDialog('Remove connection', `Remove <b>${esc(el.dataset.id)}</b> and its saved key?`, 'Remove')) mutate(() => call('provider_remove', { id: el.dataset.id }), 'Removed');
});
action('route-add', async () => {
  const r = await call('routing');
  openDialog(`${dlgHead('Add route')}
    ${field('rt-id', 'Id', 'placeholder="cheap" data-testid="rt-id"')}
    <div class="form-field"><label for="rt-mode">Mode</label><select id="rt-mode" data-testid="rt-mode"><option value="failover">Failover: try them in order</option><option value="aggregate">One model list across them</option></select></div>
    <div class="form-field"><label>Connections</label>${r.providers.map((p, i) => `<label class="b-switch"><input type="checkbox" value="${esc(p.id)}" class="rt-p" data-testid="rt-p-${esc(p.id)}" ${i === 0 ? 'checked' : ''}> ${esc(p.name)} <span class="muted">${esc(p.id)}</span></label>`).join('')}<span class="muted">Checked in this order; failover tries them top to bottom.</span></div>
    ${foot('rt-save', 'Add route')}`, { label: 'Add route' });
  document.getElementById('rt-save').onclick = async () => {
    const providers = [...document.querySelectorAll('.rt-p:checked')].map((c) => c.value);
    if (await attempt(() => call('route_add', { id: document.getElementById('rt-id').value.trim(), mode: document.getElementById('rt-mode').value, providers }), 'Route added')) { closeDialog(); changed(); }
  };
});
action('route-remove', async (el) => {
  const who = el.dataset.users;
  // a route an account uses is not removed (the core refuses): say which accounts hold it instead of offering it
  if (who) return toast(`${who} ${who.includes(',') ? 'use' : 'uses'} route ${el.dataset.id}: remove ${who.includes(',') ? 'those accounts' : 'that account'} first, then the route.`, true);
  if (await confirmDialog('Remove route', `Remove route <b>${esc(el.dataset.id)}</b>?`, 'Remove')) mutate(() => call('route_remove', { id: el.dataset.id }), 'Removed');
});
