// Projects (1.10, Option A): the status, five readouts, and ONE list. Each project is one row: its name (with what
// tells it from another of the same name), its remote or path, its tags, its share of the chosen metric, cost, tokens,
// sessions, the range's sparkline on one shared scale, what runs now, and its actions. Fed by `projects`,
// `project_pin`, `project_alias`. The page's state is in the hash (#projects?days=30&sort=cost&metric=cost&per=25&page=2)
// through replaceState; every choice redraws through patch(), so the tiles stay the same nodes.

import { S, pinsOf, call, go, view, attempt, mutate, changed, openDialog, closeDialog, dlgHead, openMenu, action, drawPins, patch, render, editing, loadState, acctName } from './core.js';
import { esc, fmt, when, ic, icon, toolIcon } from './lib.js';
import { accountViews, eligible, metricsOf, wkof, resetChip } from './limits.js';
import { pinBtn as pinOf } from './shelf.js';
import { computersStatus, syncOn, computers, nameOf, cdot, isRemote } from './computers.js';
import { tagsHtml, href, money, sessionHash, sessionAct } from './sessions.js';
import { detailHead, pageHead, seg, plural } from './parts.js';
import { vsDialog, vsHere, vsLine, readVs } from './vscode.js';

const pj = { list: null, fetched: '', days: '7', sort: 'active', metric: 'tokens', per: 10, page: 0, tiles: {}, q: '' };
/** The list is a view of Sessions (#sessions?list=projects): whether it is the page shown. */
const onList = () => S.route.view === 'sessions' && S.route.params.list === 'projects';
const pjHash = () => history.replaceState(null, '', href('sessions', { list: 'projects', days: pj.days === '7' ? '' : pj.days, sort: pj.sort === 'active' ? '' : pj.sort, metric: pj.metric === 'tokens' ? '' : pj.metric, per: pj.per === 10 ? '' : String(pj.per), page: pj.page ? String(pj.page) : '' }));
async function fetchProjects() {
  const days = pj.days;
  const [list, tl] = await Promise.all([call('projects', { days: pj.days === 'all' ? null : +pj.days }), call('tag_list').catch(() => []), computersStatus().catch(() => null)]);
  if (days !== pj.days) return; // another range was chosen meanwhile, and its own read follows
  pj.list = list; pj.fetched = days; S.cache.tags = tl;
  drawPins(list);
}
/** What tells each project of `list` ({ key, name, root, remote }) from another of the same name: a Map from its key
 * to { hint, dup }. `hint` is its remote ("github.com/owner/repo"), or the last two folders of its path (more when two
 * same-named folders end alike); `dup` says another project has its name. A project with no folder on this computer
 * (it ran on another one) is told apart by its key, which is its path there. */
export function tellApart(list) {
  const tail = (s, n) => s.split(/[\\/]/).filter(Boolean).slice(-n).join(s.includes('\\') ? '\\' : '/');
  return new Map(list.map((p) => {
    const same = list.filter((o) => o.name.toLowerCase() === p.name.toLowerCase()), at = (o) => o.root || (same.length > 1 ? o.key : '') || '';
    let n = 2;
    while (!p.remote && n < 12 && same.some((o) => o !== p && !o.remote && at(o) !== at(p) && tail(at(o), n) === tail(at(p), n))) n++;
    return [p.key, { hint: p.remote || tail(at(p), n), dup: same.length > 1 }];
  }));
}
/** A project that is a folder and no repository, by its key. */
const isFolder = (key) => /^([a-z]:)?[\\/]/i.test(key);
/** The repository of `list` a folder project shares its name with: the sessions of one project on two computers, when
 * one of them ran in a folder above its clone. Null when there is none, or more than one. */
export function twinOf(p, list) {
  if (!isFolder(p.key)) return null;
  const same = list.filter((o) => o.key.includes('/') && !isFolder(o.key) && o.name.toLowerCase() === p.name.toLowerCase());
  return same.length === 1 ? same[0] : null;
}
/** The area sparkline of a series; `max` puts every row on one y-scale (the critics' fix), alone it scales to itself. */
export const area = (s, max) => {
  const w = 300, h = 44, m = Math.max(1, max || 0, ...s), n = Math.max(2, s.length);
  const pts = s.map((v, i) => [i * (w / (n - 1)), h - 4 - (v / m) * (h - 8)]);
  const d = pts.map((q, i) => (i ? 'L' : 'M') + q[0].toFixed(1) + ' ' + q[1].toFixed(1)).join(' ');
  return `<svg class="a-area" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" aria-hidden="true"><path class="a-area-fill" d="${d} L${pts[pts.length - 1][0].toFixed(1)} ${h} L0 ${h}Z"/><path class="a-area-line" d="${d}"/><circle class="a-area-dot" cx="${pts[pts.length - 1][0].toFixed(1)}" cy="${pts[pts.length - 1][1].toFixed(1)}" r="2.5"/></svg>`;
};
/** A project's pin on its row of the list: the shelf's own button (shelf.js), as the icon alone. */
export const pinBtn = (p) => pinOf(p.key, p.name, !!p.pinned, true, 'pin-' + p.key);
const editBtn = (p) => `<button class="a-ib" data-act="project-rename" data-key="${esc(p.key)}" title="Rename (or double-click the name)" aria-label="Rename ${esc(p.name)}" data-testid="rename-${esc(p.key)}">${ic.edit}</button>`;
/** With sync on: a dot per computer that has the repository (the counts above sum them all), and whether this one has it. */
const pcDots = (p) => {
  const pcs = S.cache.computers;
  if (!syncOn(pcs) || !p.devices || !p.devices.length) return '';
  return `<span class="pc-dots" title="${esc(p.devices.map((d) => `${d.name || nameOf(pcs, d.id)}: ${plural(d.sessions, 'session')}`).join(', '))}" data-testid="pcard-pcs">${p.devices.map((d) => cdot(pcs, d.id, d.name, 'on')).join('')}${p.here === false ? '<span class="muted a-notcloned">not cloned here</span>' : ''}</span>`;
};
/** The name of a project, renamed in place by the pencil or a double-click. In the list it is the way to its sessions (`link`). */
export const nameEl = (p, link) => { const [tag, a, tip] = link ? ['a', `href="${esc(href('sessions', { project: p.key }))}" draggable="false" data-act="project-open" data-key="${esc(p.key)}"`, 'Its sessions; double-click to rename'] : ['span', '', 'Double-click to rename']; return `<${tag} class="a-pname" ${a} data-name="${esc(p.key)}" title="${tip}">${esc(p.name)}</${tag}>`; };

/** The list of every project with its numbers: a view of Sessions, at #sessions?list=projects (sessions.js calls it). */
export async function projectsPage(sheet, params) {
  pj.days = params.days || '7'; pj.sort = params.sort || 'active'; pj.metric = params.metric || 'tokens'; pj.per = +params.per || 10; pj.page = +params.page || 0;
  sheet.className = 'sheet';
  const kept = pj.list && pj.fetched === pj.days;
  if (!kept) {
    if (!sheet.querySelector('#pj-tiles')) sheet.innerHTML = `<div class="page-body">${detailHead({ back: ['#sessions', 'Sessions'], title: 'Projects', titleAttrs: 'data-testid="page-title"', status: 'Reading projects…' })}</div>`;
    await fetchProjects();
    if (!sheet.isConnected || pj.fetched !== pj.days) return; // the reader moved on, or chose another range
  }
  // the top bar's search (/) on this page narrows the rows to a name (the lazy user's fix)
  S.pageFind = (v) => { pj.q = (v || '').trim().toLowerCase(); draw(); };
  const find = document.getElementById('find');
  if (find) { find.placeholder = 'Filter projects'; find.setAttribute('aria-label', find.placeholder); pj.q = find.value.trim().toLowerCase(); }
  draw();
  if (kept) refreshProjects(); // what was read on an earlier visit is shown at once, and read again: a refresh that came while another page was open did not reach it
}

/** A segmented choice of the page's state: the range, the sort, the metric, the rows a page. */
const pseg = (k, opts, cur, label, tid) => seg(label, opts, cur, (v) => `data-act="p-set" data-k="${k}" data-v="${v}" data-testid="${tid}-${v}"`);

/** The whole page from pj; patch() keeps the tiles' nodes and flashes a number that changed since the last draw. */
function draw() {
  const sheet = document.getElementById('sheet');
  if (!onList() || !sheet) return;
  const list = pj.list, pcs = S.cache.computers, rangeTxt = pj.days === 'all' ? 'all time' : 'the last ' + esc(pj.days) + ' days';
  const liveN = list.filter((p) => p.live).length;
  const head = detailHead({ back: ['#sessions', 'Sessions'], title: 'Projects', titleAttrs: 'data-testid="page-title"', status: list.length ? `${plural(list.length, 'project')} ran in ${rangeTxt}${syncOn(pcs) ? ' on ' + plural(computers(pcs).length, 'computer') : ''}${liveN ? `; ${liveN} ${liveN === 1 ? 'has' : 'have'} a session open now` : ''}.` : `No project ran in ${rangeTxt}.`,
    actions: `${pjTabs('all')}${pseg('days', [['7', '7 d'], ['30', '30 d'], ['all', 'All']], pj.days, 'Range', 'pdays')}<span class="label">Sort</span>${pseg('sort', [['active', 'Active'], ['cost', 'Cost'], ['tokens', 'Tokens'], ['name', 'Name']], pj.sort, 'Sort', 'psort')}` });
  if (!list.length) { patch(sheet, `<div class="page-body" data-tour="projects">${head}<section class="panel-card empty-state"><span class="muted">A project is a folder your tools ran in.</span><div>${pj.days !== 'all' ? '<button class="btn" data-act="p-set" data-k="days" data-v="all">Show all time</button>' : '<button class="btn primary" data-act="session-new">New session</button>'}</div></section></div>`); return; }
  // the five tiles; a number that changed since the last draw flashes once
  const tokens = list.reduce((a, p) => a + p.tokens, 0), sessions = list.reduce((a, p) => a + p.sessions, 0), live = list.reduce((a, p) => a + p.live, 0);
  const priced = list.filter((p) => p.cost != null), cost = priced.length ? priced.reduce((a, p) => a + p.cost, 0) : null;
  const nDays = pj.days === 'all' ? Math.max(1, ...list.map((p) => p.series.length)) : +pj.days;
  const busiest = [...list].sort((a, b) => b.tokens - a.tokens)[0];
  const t = { tokens: fmt(tokens), sessions: plural(sessions, 'session'), cost: money(cost), day: cost != null ? money(cost / nDays) + ' a day ≈' : 'no priced model yet', n: String(list.length), accounts: plural([...new Set(list.flatMap((p) => p.accounts))].length, 'account'), live: String(live), livenote: live ? list.filter((p) => p.live).map((p) => p.name).join(', ') : 'nothing running', busy: busiest ? busiest.name : '—', busynote: busiest && tokens ? Math.round((busiest.tokens / tokens) * 100) + '% of tokens' + (busiest.cost != null && cost ? ' · ' + Math.round((busiest.cost / cost) * 100) + '% of cost' : '') : '' };
  const was = pj.tiles, flash = (k) => (was[k] !== undefined && was[k] !== t[k] ? 'a-flash' : '');
  pj.tiles = t;
  const tile = (title, value, note, cls = '', extra = '') => `<div class="account-stat ${extra}" ${extra ? 'data-act="go-live" role="link" tabindex="0" title="Open the live sessions"' : ''}><span>${title}</span><b class="${cls}">${value}</b><span title="${esc(note)}">${esc(note)}</span></div>`;
  const tiles = `<section class="account-stats a-tiles" id="pj-tiles" data-testid="project-tiles" aria-label="Project readouts" data-tour="tiles">${tile('Tokens · ' + (pj.days === 'all' ? 'all time' : esc(pj.days) + ' days'), t.tokens, t.sessions, flash('tokens'))}${tile('At list prices', t.cost, t.day, flash('cost'))}${tile('Projects', t.n, t.accounts, flash('n'))}${tile('Sessions running now', t.live, t.livenote, (live ? 'a-live ' : '') + flash('live'), live ? 'a-tile-btn' : '')}${tile('Busiest', esc(t.busy), t.busynote, flash('busy'))}</section>`;
  // the rows of the current page, sorted; each with its share of the chosen metric, and every sparkline on the page's
  // one y-scale. The projects on no row of this page are summed in the "others" line, so the shares add up to all.
  const metric = pj.metric, val = (p) => (metric === 'cost' ? p.cost || 0 : metric === 'sessions' ? p.sessions : p.tokens), total = list.reduce((a, p) => a + val(p), 0) || 1, on = (k) => (metric === k ? 'on' : '');
  const found = pj.q ? list.filter((p) => `${p.name} ${p.remote || ''} ${p.root || ''}`.toLowerCase().includes(pj.q)) : list;
  const sorted = [...found].sort((a, b) => pj.sort === 'cost' ? (b.cost || 0) - (a.cost || 0) : pj.sort === 'tokens' ? b.tokens - a.tokens : pj.sort === 'name' ? a.name.localeCompare(b.name) : b.last_active_at - a.last_active_at);
  const pages = Math.max(1, Math.ceil(sorted.length / pj.per));
  if (pj.page >= pages) pj.page = pages - 1;
  const shown = sorted.slice(pj.page * pj.per, pj.page * pj.per + pj.per), others = list.filter((p) => !shown.includes(p)), peak = Math.max(1, ...shown.flatMap((p) => p.series));
  const period = pj.days === 'all' ? 'Activity' : pj.days + ' days', apart = tellApart(list);
  const share = (v) => `<span class="a-share"><svg class="a-track" aria-hidden="true"><rect width="${((v / total) * 100).toFixed(1)}%" height="100%" rx="3"/></svg><span class="num">${Math.round((v / total) * 100)}%</span></span>`;
  const row = (p) => { const a = apart.get(p.key), where = p.remote || p.root || ''; return `<div class="a-prow a-pcard ${p.live ? 'running' : ''}" data-act="project-open" data-key="${esc(p.key)}" data-testid="pcard-${esc(p.key)}">
      <div class="a-pwho"><div class="a-phd">${nameEl(p, true)}${a.dup && a.hint !== where ? `<span class="a-dup" data-testid="dup-hint">${esc(a.hint)}</span>` : ''}${tagsHtml(p.tags, 'project', p.key, p.name)}${editBtn(p)}${twinOf(p, list) ? `<button class="btn sm quiet" data-act="project-merge" data-key="${esc(p.key)}" data-name="${esc(p.name)}" title="${esc(twinOf(p, list).key)} has the same name" data-testid="merge-${esc(p.key)}">Merge…</button>` : ''}</div><span class="a-path mono" title="${esc(where)}">${esc(where)}</span></div>
      ${share(val(p))}
      <span class="num ${on('cost')}">${money(p.cost)}${p.cost != null && p.priced_share < 0.95 ? `<small>${Math.round(p.priced_share * 100)}% priced</small>` : ''}</span><span class="num ${on('tokens')}">${fmt(p.tokens)}</span><span class="num ${on('sessions')}">${p.sessions}<small>${plural(p.accounts.length, 'account')}</small></span>
      <div class="a-spark" title="Tokens a day, ${esc(period.toLowerCase())}; every row on one scale, peak ${fmt(peak)}">${area(p.series, peak)}</div>
      <div class="a-pmeta"><span class="${p.live ? 'a-live' : ''}">${p.live ? p.live + ' live' : esc(when(p.last_active_at))}</span>${pcDots(p)}</div>
      <div class="a-pacts">${pinBtn(p)}${p.root ? `<button class="a-ib" data-act="project-new" data-dir="${esc(p.root)}" data-name="${esc(p.name)}" data-profile="" title="New session here" aria-label="New session in ${esc(p.name)}">${ic.play}</button>` : '<span class="a-ib"></span>'}<button class="a-ib" data-act="project-menu" data-key="${esc(p.key)}" data-name="${esc(p.name)}" data-root="${esc(p.root)}" data-pinned="${p.pinned ? 1 : ''}" title="More" aria-label="More for ${esc(p.name)}" aria-haspopup="menu">${ic.dots}</button></div></div>`; };
  const sum = (f) => others.reduce((a, p) => a + f(p), 0);
  const rest = others.length ? `<div class="a-prow other" data-testid="project-others"><span class="muted">${plural(others.length, 'other project')}</span>${share(sum(val))}<span class="num ${on('cost')}">${money(others.some((p) => p.cost != null) ? sum((p) => p.cost || 0) : null)}</span><span class="num ${on('tokens')}">${fmt(sum((p) => p.tokens))}</span><span class="num ${on('sessions')}">${sum((p) => p.sessions)}</span><span></span><span></span><span></span></div>` : '';
  const pager = sorted.length > 10 ? `<div class="a-pager" id="pj-pager"><button class="btn sm icon" data-act="p-set" data-k="page" data-v="${Math.max(0, pj.page - 1)}" ${pj.page === 0 ? 'disabled' : ''} aria-label="Previous page">‹</button>${Array.from({ length: pages }, (_, i) => `<button class="btn sm ${i === pj.page ? 'on' : 'quiet'}" data-act="p-set" data-k="page" data-v="${i}" aria-pressed="${i === pj.page}" data-testid="ppage-${i}">${i + 1}</button>`).join('')}<button class="btn sm icon" data-act="p-set" data-k="page" data-v="${Math.min(pages - 1, pj.page + 1)}" ${pj.page === pages - 1 ? 'disabled' : ''} aria-label="Next page">›</button>
      <span>${pj.page * pj.per + 1}–${Math.min(sorted.length, (pj.page + 1) * pj.per)} of ${sorted.length}</span>${pseg('per', [[10, '10'], [25, '25'], [50, '50']], pj.per, 'Rows a page', 'pper')}<span>a page</span></div>` : '';
  patch(sheet, `<div class="page-body" data-tour="projects">${head}${tiles}
    <section class="panel-card a-plist" data-testid="project-dist" aria-label="The projects, and where the tokens and the cost went"><div class="panel-head"><h2 class="panel-title">Where the tokens and the cost went</h2><span class="row"><span class="label">Share of</span>${pseg('metric', [['tokens', 'Tokens'], ['cost', 'Cost'], ['sessions', 'Sessions']], metric, 'Share of', 'pmetric')}</span></div>
      <div class="a-prow head"><span>Project</span><span>Share of ${esc(metric)}</span><span class="num ${on('cost')}">Cost ≈</span><span class="num ${on('tokens')}">Tokens</span><span class="num ${on('sessions')}">Sessions</span><span title="Tokens a day; every row on one scale">${esc(period)} · peak ${fmt(peak)}</span><span class="num">Last active</span><span></span></div>
      <div data-testid="project-cards" data-tour="cards">${shown.map(row).join('') || '<div class="a-empty">No project matches.</div>'}${rest}</div>${pager}</section></div>`);
}

/** Called by the background refresh: new numbers in place, nothing else moves. */
export async function refreshProjects() {
  if (!onList() || !pj.list) return;
  await fetchProjects().catch(() => {});
  if (editing()) { S.dirty = true; return; } // a name being typed (or a dialog) stays as it is; the page catches up when it closes
  if (pj.fetched === pj.days) draw();
}
// an unpin from a shelf: it is off the shelf at once, and the list of projects fetches again (Sessions and Today
// draw again from their own listeners)
document.addEventListener('hm:unpinned', (e) => {
  S.pins = (S.pins || []).filter((p) => p.key !== e.detail);
  if (onList()) refreshProjects();
});

action('p-set', async (el) => {
  const k = el.dataset.k, v = el.dataset.v;
  if (k === 'days') { pj.days = v; pj.page = 0; pjHash(); await fetchProjects(); if (pj.fetched === v) draw(); return; }
  if (k === 'per') { pj.per = +v; pj.page = 0; } else if (k === 'page') pj.page = +v; else pj[k] = v;
  pjHash(); draw();
});
let openTimer;
action('project-open', (el, e) => {
  if (e.target.closest('input')) return;
  clearTimeout(openTimer);
  // a click on the name may be the first half of a double-click (rename): it opens only when no second click comes
  if (e.target.closest('.a-pname[data-name]')) openTimer = setTimeout(() => go('sessions', { project: el.dataset.key }), 280);
  else go('sessions', { project: el.dataset.key });
});
// the pin: the button, the row's menu and every shelf follow
action('project-pin', async (el) => {
  const on = el.dataset.on === '1';
  if (!(await attempt(() => call('project_pin', { key: el.dataset.key, on }), on ? 'Pinned. It is on your shelf.' : 'Unpinned'))) return;
  const p = (pj.list || []).find((x) => x.key === el.dataset.key);
  if (p) p.pinned = on;
  if (!on) S.pins = (S.pins || []).filter((x) => x.key !== el.dataset.key);
  if (onList()) { draw(); drawPins(pj.list); return; }
  // Sessions reads its list again (its rows, groups and shelf all say it); elsewhere (Today, a session's page) the
  // pins are read and the page draws from the hm:pins event
  if (S.route.view === 'sessions') return changed();
  call('projects', { days: 30 }).then(drawPins).catch(() => {});
});
/** Rename a project where its name is: the pencil, a double-click, or the menu. Enter saves, Esc cancels. */
function renameProject(key) {
  const el = document.querySelector(`.a-pname[data-name="${CSS.escape(key)}"]`);
  if (!el || el.querySelector('input')) return;
  const old = el.textContent;
  el.innerHTML = `<input class="a-rename" value="${esc(old)}" aria-label="Project name" maxlength="80" data-testid="rename-input">`;
  const inp = el.querySelector('input');
  inp.focus(); inp.select();
  let done = false;
  const finish = async (save) => {
    if (done) return; done = true;
    const name = inp.value.trim();
    el.textContent = save && name ? name : old;
    if (save && name && name !== old) {
      if (await attempt(() => call('project_alias', { key, name }), `Renamed to ${name}`)) { for (const p of pj.list || []) if (p.key === key) p.name = name; if (pj.list) drawPins(pj.list); }
      else el.textContent = old;
    }
    // a background refresh that arrived while the name was being typed catches up now
    if (S.dirty && !editing()) { S.dirty = false; if (onList()) refreshProjects(); else render(true); }
  };
  inp.addEventListener('keydown', (e) => { e.stopPropagation(); if (e.key === 'Enter') { e.preventDefault(); finish(true); } if (e.key === 'Escape') { e.preventDefault(); finish(false); } });
  inp.addEventListener('blur', () => finish(true));
  inp.addEventListener('click', (e) => { e.stopPropagation(); e.preventDefault(); }); // (in the list the name is a link)
}
action('project-rename', (el) => renameProject(el.dataset.key));
document.addEventListener('dblclick', (e) => { const n = e.target.closest('.a-pname[data-name]'); if (n && !n.querySelector('input')) { clearTimeout(openTimer); e.preventDefault(); renameProject(n.dataset.name); } });
action('project-menu', (el) => openMenu(el, [
  ...(S.route.view !== 'sessions' || S.route.params.project !== el.dataset.key ? [{ label: 'Open its sessions', run: () => go('sessions', { project: el.dataset.key }) }] : []),
  { label: el.dataset.pinned ? 'Unpin project' : 'Pin project', run: async () => { if (await attempt(() => call('project_pin', { key: el.dataset.key, on: !el.dataset.pinned }), el.dataset.pinned ? 'Unpinned' : 'Pinned. It is on your shelf.')) { if (el.dataset.pinned) S.pins = (S.pins || []).filter((x) => x.key !== el.dataset.key); if (onList()) refreshProjects(); else changed(); } } },
  ...(el.dataset.root ? [{ label: 'Open in VS Code…', testid: 'project-vscode', run: () => vsDialog(el.dataset.root) }] : []),
  { label: 'Rename project', run: () => (document.querySelector(`.a-pname[data-name="${CSS.escape(el.dataset.key)}"]`) ? renameProject(el.dataset.key) : projectDialog(el.dataset.key, el.dataset.name, 'rename')) },
  { label: 'Merge into another project', run: () => projectDialog(el.dataset.key, el.dataset.name, 'merge') },
  // (the Tags dialog is Sessions' own; the event keeps this module from calling into it while both are loading)
  ...(el.dataset.tags ? [{ label: 'Tags…', testid: 'project-tags', run: () => document.dispatchEvent(new CustomEvent('hm:edit-tags', { detail: { kind: 'project', key: el.dataset.key, name: el.dataset.name, tags: el.dataset.tags } })) }] : []),
  { label: 'Reset name', danger: true, run: () => mutate(async () => { await call('project_alias', { key: el.dataset.key }); pj.fetched = ''; }, 'Reset') },
]));
action('project-merge', (el) => projectDialog(el.dataset.key, el.dataset.name, 'merge'));
async function projectDialog(key, name, mode) {
  // every project it can go into, those of the same name first; the one repository of that name is chosen already
  let into = '';
  if (mode === 'merge') {
    const all = (await call('projects', { days: null }).catch(() => [])).filter((p) => p.key !== key && p.key !== '(no folder)');
    const twin = twinOf({ key, name }, all), same = (p) => p.name.toLowerCase() === name.toLowerCase();
    all.sort((a, b) => same(b) - same(a) || a.name.localeCompare(b.name) || a.key.localeCompare(b.key));
    into = `<select id="pj-v" data-testid="merge-into"><option value="">Choose a project</option>${all.map((p) => `<option value="${esc(p.key)}" ${twin && twin.key === p.key ? 'selected' : ''}>${esc(p.name === p.key ? p.key : `${p.name} (${p.key})`)}</option>`).join('')}</select><span class="a-hint">Its sessions on every computer are listed under that project. Your other computers follow when they sync.</span>`;
  }
  openDialog(`${dlgHead(mode === 'rename' ? 'Rename project' : 'Merge project')}
    <dl class="facts-grid"><dt>Project</dt><dd>${esc(name)} <span class="mono muted">${esc(key)}</span></dd></dl>
    <div class="form-field"><label for="pj-v">${mode === 'rename' ? 'New name' : 'Merge into'}</label>${into || `<input id="pj-v" value="${esc(name)}">`}</div>
    <div class="modal-foot"><span class="acts"><button class="btn" data-act="dialog-close">Cancel</button><button class="btn primary" id="pj-ok">Save</button></span></div>`, { size: 'sm', label: mode === 'rename' ? 'Rename project' : 'Merge project' });
  document.getElementById('pj-ok').onclick = async () => {
    const v = document.getElementById('pj-v').value.trim();
    if (!v) return document.getElementById('pj-v').focus();
    if (await attempt(() => call('project_alias', mode === 'rename' ? { key, name: v } : { key, merge_into: v }), 'Saved')) { closeDialog(); pj.fetched = ''; changed(); }
  };
}

// ---------- Projects (Daybook): the rail's destination. Pinned (the default) draws each pinned project as a card; All
// projects is the list above, at #sessions?list=projects. A card says what the project is, how busy it was in the
// range, what ran in it lately, and starts a session in it with the account best placed for it. ----------
/** The two tabs of Projects, in the head of each. */
const pjTabs = (on) => seg('Projects', [['pinned', 'Pinned'], ['all', 'All projects']], on, (v) => `data-act="pj-tab" data-v="${v}" data-testid="pj-tab-${v}"`, 'pj-tabs');
action('pj-tab', (el) => (el.dataset.v === 'all' ? go('sessions', { list: 'projects' }) : go('projects')));
/** The account a new session in project `p` starts with: of the accounts that worked in it, the one with the most room
 * now; else the account with the most room of all; else the first that can start. */
export function bestFor(p, accts) {
  const ok = accts.filter(eligible), mine = ok.filter((a) => (p.accounts || []).includes(a.id));
  return metricsOf(mine).bestRoomAcct || metricsOf(ok).bestRoomAcct || accts.find((a) => !a.needsLogin) || null;
}
const pv = { days: '30', last: null };
view('projects', async (sheet, params) => {
  pv.days = params.days || '30';
  sheet.className = 'sheet';
  // what was last read for this range is drawn at once; the fresh read follows and draws over it
  if (pv.last && pv.last.days === pv.days) drawPinned(sheet, pv.last);
  else if (!sheet.querySelector('[data-testid=pinned-projects]')) sheet.innerHTML = `<div class="page-body">${pageHead('projects', 'Reading projects…')}</div>`;
  // one read each, side by side: the projects, the state, the computers, the limits, and every card's latest three
  // sessions of every computer (one call for all the cards)
  const days = pv.days;
  const [list, st, pcs, x, recent] = await Promise.all([call('projects', { days: days === 'all' ? null : +days }), loadState(), computersStatus().catch(() => null), call('limits_extra').catch(() => ({})), call('pinned_recent', { per: 3 }).catch(() => ({})), readVs()]);
  drawPins(list);
  if (!sheet.isConnected) return; // the reader is on another page
  pv.last = { days, list, st, pcs, x, recent };
  if (S.route.view === 'projects' && pv.days === days) drawPinned(sheet, pv.last);
});
// an unpin shows in what was last read too, so the card does not come back for a moment on the next visit
document.addEventListener('hm:unpinned', (e) => { if (pv.last) for (const p of pv.last.list) if (p.key === e.detail) p.pinned = false; });
/** The pinned projects as cards, from one read ({ list, st, pcs, x, recent }). */
function drawPinned(sheet, { list, st, pcs, x, recent: byKey }) {
  const pins = pinsOf(list), recent = pins.map((p) => byKey[p.key] || []);
  const now = Date.now(), accts = accountViews(st, x, now, pcs), apart = tellApart(list), range = pv.days === 'all' ? 'all time' : pv.days + ' d';
  const live = pins.reduce((a, p) => a + (p.live || 0), 0), rest = list.filter((p) => !p.pinned);
  const status = pins.length ? `${plural(pins.length, 'pinned project')}${live ? `, ${plural(live, 'session')} running in them` : ''}; ${plural(list.length, 'project')} ran in ${pv.days === 'all' ? 'all' : 'the last ' + pv.days + ' days'}.` : 'Nothing pinned yet.';
  // a session of another computer opens, follows and resumes as on Sessions: read from there, resumed here as a fork
  const row = (s) => { const far = isRemote(s, pcs) && s.open_elsewhere, on = s.open || far;
    return `<li class="pc-s" data-testid="pc-session-${esc(s.id)}">${toolIcon(s.harness, 16)}<div class="grow"><a class="t trunc" href="${esc(sessionHash(s, pcs))}">${esc(s.title || 'Untitled session')}</a><span class="sub trunc">${esc(acctName(s.profile))}${s.device_name ? ' · ' + esc(s.device_name) : ''}${s.messages ? ' · ' + plural(s.messages, 'message') : ''}</span></div><span class="pill ${on ? 'ok' : ''}">${on ? icon('play', true) + 'Running' : 'Ended ' + esc(when(s.last_active_at).replace(/^(Today|Yesterday)/, (m) => m.toLowerCase()))}</span>${sessionAct(s, pcs, true) || '<span></span>'}</li>`; };
  const card = (p, i) => {
    const rec = bestFor(p, accts), where = p.remote || p.root || apart.get(p.key).hint, away = !p.root;
    const names = (p.accounts || []).map((n) => accts.find((a) => a.id === n)).filter(Boolean);
    const start = away ? `<button class="btn" disabled title="Its folder is not on this computer: clone it here, or start it on the computer that has it" data-testid="pc-new-${esc(p.key)}">${icon('folder', true)}Not on this computer</button>`
      : rec ? `<span class="pc-split"><button class="btn primary" data-act="pj-start" data-dir="${esc(p.root)}" data-name="${esc(p.name)}" data-profile="${esc(rec.id)}" title="Start ${esc(rec.name)} in ${esc(p.root)}" data-testid="pc-new-${esc(p.key)}">${icon('terminal', true)}<span class="trunc">New session with ${esc(rec.name)}</span></button><button class="btn primary icon" data-act="pj-start-menu" data-dir="${esc(p.root)}" data-name="${esc(p.name)}" aria-label="Start with another account" aria-haspopup="menu" title="Another account, or more options" data-testid="pc-new-menu-${esc(p.key)}">${icon('chev', true)}</button></span>`
      : `<button class="btn primary" data-act="project-new" data-dir="${esc(p.root)}" data-name="${esc(p.name)}" data-profile="" data-testid="pc-new-${esc(p.key)}">${icon('plus', true)}New session</button>`;
    return `<article class="panel-card pcard" data-key="pc-${esc(p.key)}" data-find="${esc(`${p.name} ${where}`.toLowerCase())}" data-testid="pcard-${esc(p.key)}">
      <div class="pc-head">${icon('pinned')}<a class="pc-name trunc" href="#sessions?project=${encodeURIComponent(p.key)}" title="Its sessions">${esc(p.name)}</a>${p.live ? `<span class="pill ok">${icon('play', true)}${p.live} running</span>` : ''}${away ? '<span class="pill">Not on this computer</span>' : ''}${tagsHtml(p.tags, 'project', p.key, p.name)}<span class="grow"></span><button class="a-ib" data-act="project-menu" data-key="${esc(p.key)}" data-name="${esc(p.name)}" data-root="${esc(p.root || '')}" data-pinned="1" title="More" aria-label="More for ${esc(p.name)}" aria-haspopup="menu">${ic.dots}</button></div>
      <span class="pc-path mono trunc" title="${esc(where)}">${esc(where)}</span>
      <div class="pc-stats well"><div><b>${p.sessions}</b><span>sessions · ${esc(range)}</span></div><div><b>${p.live || 0}</b><span>running now</span></div><div><b>${fmt(p.tokens)}</b><span>tokens</span></div><div><b>${money(p.cost)}</b><span>≈ list prices</span></div></div>
      <div class="pc-mid"><div><span class="small muted">Tokens a day · ${esc(range)}</span>${area(p.series || [])}</div><div><span class="small muted">Accounts in it</span><div class="pc-accts">${names.map((a) => `<span class="pc-acct" title="${esc(a.name)}">${toolIcon(a.tool, 14)}${esc(a.name)}${resetChip(a, now)}</span>`).join('') || '<span class="muted small">none yet</span>'}</div></div></div>
      ${recent[i].length ? `<ul class="pc-list">${recent[i].map(row).join('')}</ul>` : '<p class="muted small">No session in it yet.</p>'}
      ${vsLine(p.root, p.key)}
      <div class="pc-foot">${start}<a class="btn" href="#sessions?project=${encodeURIComponent(p.key)}" data-testid="pc-sessions-${esc(p.key)}">Sessions ${p.sessions}${icon('right', true)}</a><span class="grow"></span><button class="btn sm quiet" data-act="pin-off" data-key="${esc(p.key)}" title="Unpin ${esc(p.name)}. It leaves the shelf; its sessions stay." data-testid="pc-unpin-${esc(p.key)}">${icon('pin', true)}Unpin</button></div></article>`;
  };
  // the latest five are one click each, with pins or without; every other one is in the dialog
  const quick = rest.length ? `<div class="pj-quick">${rest.slice(0, 5).map((p) => `<button class="btn sm" data-act="pj-pin-one" data-key="${esc(p.key)}" title="${esc(p.root || p.key)}" data-testid="pj-pin-${esc(p.key)}">${icon('pin', true)}${esc(p.name)}${apart.get(p.key).dup ? `<span class="muted small">${esc(apart.get(p.key).hint)}</span>` : ''}</button>`).join('')}</div>` : '';
  const about = !pins.length && rest.length ? `<p class="small muted">A pinned project also stands on the shelf of Today and Sessions, ready for a new session in its folder.</p><p class="small muted">All projects lists every project with its tokens and cost.</p>` : '';
  const add = `<div class="pcard-add" data-testid="pin-a-project">${icon('pin')}<b>Pin a project</b><span class="small muted">${rest.length ? `Pick one of the ${plural(rest.length, 'project')} that ran lately, or use Pin project on any session.` : 'Use Pin project on any session to keep its project here.'}</span>${quick}<button class="btn sm" data-act="pj-pick" aria-haspopup="dialog" data-testid="pj-pick">Choose from all projects…</button>${about}</div>`;
  patch(sheet, `<div class="page-body pj-page" data-tour="projects">${pageHead('projects', esc(status), `${pjTabs('pinned')}${pseg2(pv.days)}`)}
    ${pins.length ? `<div class="pc-grid" data-testid="pinned-projects">${pins.map(card).join('')}${add}</div>` : `<section class="panel-card empty-state pj-empty" data-testid="pinned-projects">${add}</section>`}</div>`);
  // the top bar's search (/) narrows the cards to a name or a path
  S.pageFind = (v) => { const q = (v || '').trim().toLowerCase(); for (const c of sheet.querySelectorAll('.pcard')) c.hidden = !!q && !c.dataset.find.includes(q); };
  const f = document.getElementById('find');
  if (f && f.value) S.pageFind(f.value);
}
const pseg2 = (cur) => seg('Range', [['7', '7 d'], ['30', '30 d'], ['all', 'All']], cur, (v) => `data-act="pj-days" data-v="${v}" data-testid="pj-days-${v}"`);
action('pj-pin-one', async (el) => { if (await attempt(() => call('project_pin', { key: el.dataset.key, on: true }), 'Pinned. It is on your shelf.')) render(); });
action('pj-days', (el) => go('projects', el.dataset.v === '30' ? {} : { days: el.dataset.v }));
/** Pin projects: every project there is, whatever the page's range, with a search. A click pins it or takes the pin off,
 * and the dialog stays for the next one; the page behind it catches up when it closes. */
action('pj-pick', async () => {
  let list = (pv.last && pv.last.list) || [], moved = false;
  openDialog(`${dlgHead('Pin projects')}<div class="form-field"><input id="pp-q" type="search" placeholder="Search by name or path" aria-label="Search the projects" autocomplete="off" data-testid="pp-q"></div>
    <div class="a-mlist" id="pp-list" data-testid="pp-list"></div>
    <div class="modal-foot"><span class="acts"><button class="btn primary" data-act="dialog-close" data-testid="pp-done">Done</button></span></div>`, { size: 'sm', label: 'Pin projects', onClose: () => { if (moved) setTimeout(render); } });
  const box = document.getElementById('pp-list'), q = document.getElementById('pp-q');
  const draw = () => {
    const find = q.value.trim().toLowerCase(), apart = tellApart(list), at = document.activeElement && document.activeElement.dataset.key;
    const hits = list.map((p) => ({ p, where: p.remote || p.root || apart.get(p.key).hint || p.key })).filter(({ p, where }) => `${p.name} ${where} ${p.root || ''}`.toLowerCase().includes(find));
    box.innerHTML = hits.map(({ p, where }) => `<button type="button" class="a-mopt pp-row ${p.pinned ? 'on' : ''}" aria-pressed="${!!p.pinned}" data-key="${esc(p.key)}" data-testid="pp-${esc(p.key)}">${icon(p.pinned ? 'pinned' : 'pin', true)}<span class="grow"><b class="trunc">${esc(p.name)}</b><span class="small muted trunc" title="${esc(where)}">${esc(where)}</span></span>${p.pinned ? '<span class="pill ok">Pinned</span>' : ''}</button>`).join('')
      || `<p class="muted small">${list.length ? 'No project has that in its name or path.' : 'Reading projects…'}</p>`;
    if (at) { const b = [...box.children].find((x) => x.dataset.key === at); if (b) b.focus({ preventScroll: true }); }
  };
  q.oninput = draw;
  box.onclick = async (e) => {
    const b = e.target.closest('.pp-row'), p = b && list.find((x) => x.key === b.dataset.key);
    if (!p) return;
    const on = !p.pinned;
    if (await attempt(() => call('project_pin', { key: p.key, on }).then(() => true), on ? 'Pinned. It is on your shelf.' : 'Unpinned') === undefined) return;
    p.pinned = on; moved = true;
    if (box.isConnected) draw();
  };
  draw();
  q.focus();
  const all = await attempt(() => call('projects', { days: null }));
  // what was pinned while they were read stays as it was clicked
  if (all && box.isConnected) { const was = new Map(list.map((p) => [p.key, p.pinned])); list = all.map((p) => (was.has(p.key) ? { ...p, pinned: was.get(p.key) } : p)); draw(); }
});
// a new session in a pinned project: at once with the account the card names, or another from the arrow's menu
const startIn = (dir, name, profile) => attempt(() => call('start', { name: profile, cwd: dir }), `Opened ${acctName(profile)} in ${name}`);
action('pj-start', (el) => startIn(el.dataset.dir, el.dataset.name, el.dataset.profile));
action('pj-start-menu', async (el) => {
  const st = await loadState(), now = Date.now(), accts = accountViews(st, S.cache.extra || {}, now, S.cache.computers).filter((a) => !a.needsLogin);
  openMenu(el, [...accts.map((a) => ({ label: a.name, hint: eligible(a) ? `${wkof(a).left}% of the week left` : a.kind !== 'subscription' ? 'pay per use' : '', testid: 'pj-with-' + a.id, run: () => startIn(el.dataset.dir, el.dataset.name, a.id) })), { sep: true },
    ...(vsHere() ? [{ html: `${icon('vscode', true)} Open in VS Code…`, testid: 'pj-code', run: () => vsDialog(el.dataset.dir) }] : []),
    { label: 'More options…', hint: 'skip prompts, another folder', run: () => document.dispatchEvent(new CustomEvent('hm:new-in', { detail: { dir: el.dataset.dir, name: el.dataset.name } })) }]);
});
