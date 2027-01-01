// Sessions (the list) and Session (the reading view), fed by the index: `sessions`, `projects`, `tag_list`,
// `computers_status`, `transcript`, `session_stats`, `file_stamp`. The list is the 1.10 drawing's (Option A, with the
// middle zone of docs/project-review-2026-11/mockups/b-sessions.html): one filter line, Running now, then the groups
// in one card with 44 px rows. A click on a row selects the session and shows it in the pane at the right (pane.js;
// the drawing's zone 3); its page stays one step away. The tags shared with Projects and Accounts live here too.
// Every redraw goes through patch(), so a live arrival keeps the reader's scroll, focus and open folds.

import { S, pinsOf, call, view, go, toast, attempt, mutate, changed, pickFolder, acctName, acctEmail, openDialog, closeDialog, dlgHead, openMenu, action, render, saveFile, patch, drawPins, loadState, shown, needsMark, needsGroupMark, runOf, clearNotice } from './core.js';
import { esc, fmt, hm, when, dur, toolIcon, ic, md, icon, blockMeter } from './lib.js';
import { computersStatus, syncOn, nameOf, listName, cdot, isRemote } from './computers.js';
import { syncStrip } from './sync-progress.js';
import { resumeData, reasonShort, canResume, resumeAsItems, resumeAsTargets, resumeSplit, codeItems } from './resume.js';
import { readVs, vsCan } from './vscode.js';
import { nameEl, area, refreshProjects, tellApart, projectsPage, bestFor } from './projects.js';
import { pinBtn as pinOf, shelfHtml } from './shelf.js';
import './restore.js';
import { pageHead, detailHead, seg, plural, askBody, askOwn } from './parts.js';
import { paneOf, paneOpen, rowAttrs, drawWithPane } from './pane.js';
import { accountViews, resetChip } from './limits.js';

const TOOL = { claude: 'Claude Code', codex: 'Codex', opencode: 'OpenCode', agy: 'Antigravity', pi: 'Pi', omp: 'Oh My Pi', copilot: 'GitHub Copilot', dsh: 'DeepSeek Harness', grok: 'Grok' };

// ---------- tags ----------
// a tag's colour follows its place in the list (oldest first), so it never changes; the six hues are none of the state colours
const tagColor = (t) => 'c' + (Math.max(0, (S.cache.tags || []).findIndex((x) => x.tag === t)) % 6);
/** Tag chips for a session or project: the tag button with the count, up to two chips (each a link to that tag's list), +N. */
export function tagsHtml(tags, kind, key, name, editable = true, words = false) {
  const all = tags || [], shown = all.slice(0, 2), more = all.slice(2);
  const chip = (t) => `<a class="a-tag ${tagColor(t)}" href="${href('sessions', { tag: t })}" data-act="tag-go" data-tag="${esc(t)}" title="Sessions tagged ${esc(t)}">${esc(t)}</a>`;
  return `<span class="a-tags">${editable ? `<button class="a-tagbtn" data-act="tag-edit" data-kind="${kind}" data-key="${esc(key)}" data-name="${esc(name)}" data-tags="${esc(JSON.stringify(all))}" title="${all.length ? esc(all.join(', ')) : 'Add a tag'}" aria-label="Tags of ${esc(name)}">${icon('tag', true)}${words ? `<span>${all.length ? 'Edit' : 'Add a tag'}</span>` : all.length ? `<small>${all.length}</small>` : ''}</button>` : ''}${shown.map(chip).join('')}${more.length ? `<span class="a-tag" title="${esc(more.join(', '))}">+${more.length}</span>` : ''}</span>`;
}
action('tag-go', (el) => go('sessions', { tag: el.dataset.tag }));
/** The Tags dialog of a session or a project: its tags ticked among every tag, and a box for a new one. */
async function editTags({ kind, key, name, tags }) {
  const mine = new Set(JSON.parse(tags || '[]'));
  const known = await attempt(() => call('tag_list')) || [];
  S.cache.tags = known;
  for (const t of mine) if (!known.some((k) => k.tag === t)) known.push({ tag: t, sessions: 0, projects: 0 });
  const row = (t) => `<label class="a-tagrow a-check"><input type="checkbox" value="${esc(t.tag)}" ${mine.has(t.tag) ? 'checked' : ''}><span class="a-tag ${tagColor(t.tag)}">${esc(t.tag)}</span><span class="a-cnt">${t.sessions + t.projects || ''}</span></label>`;
  openDialog(`${dlgHead('Tags of ' + name)}
    <div class="form-field"><label for="tg-new">New tag</label><input id="tg-new" placeholder="Type a tag and press Enter to add it" data-testid="tag-new"><span class="a-hint">Tags are yours: free text, shared across tools and accounts, never written into the tools' files.${kind === 'project' ? ' A project\'s tag reaches every session of it in filters.' : ''}</span></div>
    <div class="a-tagrows" id="tg-list" data-testid="tag-list">${known.map(row).join('') || '<span class="muted">No tags yet.</span>'}</div>
    <div class="modal-foot"><span class="acts"><button class="btn" data-act="dialog-close">Cancel</button><button class="btn primary" id="tg-ok" data-testid="tag-save">Save</button></span></div>`, { label: 'Tags of ' + name });
  const input = document.getElementById('tg-new'), list = document.getElementById('tg-list');
  input.onkeydown = (e) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    const t = input.value.trim().replace(/\s+/g, '-').toLowerCase();
    if (!t) return;
    const box = [...list.querySelectorAll('input')].find((i) => i.value === t);
    if (box) box.checked = true; else { if (!known.length) list.innerHTML = ''; known.push({ tag: t, sessions: 0, projects: 0 }); list.insertAdjacentHTML('beforeend', row({ tag: t, sessions: 0, projects: 0 })); list.lastElementChild.querySelector('input').checked = true; }
    input.value = '';
  };
  document.getElementById('tg-ok').onclick = async () => {
    if (input.value.trim()) input.onkeydown({ key: 'Enter', preventDefault() {} });
    const tags = [...list.querySelectorAll('input:checked')].map((i) => i.value);
    closeDialog();
    if (!(await attempt(() => call('tag_set', { kind, key, tags }), tags.length ? `Tagged ${tags.join(', ')}` : 'Tags cleared'))) return;
    if (S.route.view === 'sessions' && S.route.params.list === 'projects') refreshProjects(); else changed();
  };
}
action('tag-edit', (el) => editTags(el.dataset));
document.addEventListener('hm:edit-tags', (e) => editTags(e.detail)); // a project's ⋯ menu (projects.js)

// ---------- sessions ----------
// the list's state lives in the hash (#sessions?group=date&days=30&live=1&project=<key>&q=...), so every filter is a link
const clean = (p) => Object.fromEntries(Object.entries(p).filter(([, v]) => v !== '' && v != null));
const sq = (patchParams) => go('sessions', clean({ ...S.route.params, ...patchParams }));
export const href = (view, p) => '#' + view + (Object.keys(clean(p)).length ? '?' + new URLSearchParams(clean(p)) : '');
export const money = (c, d = 2) => (c == null ? '—' : '$' + c.toLocaleString(undefined, { minimumFractionDigits: d, maximumFractionDigits: d }));
const sMore = new Map(), sFold = new Set(); // sMore: the groups opened past the page's rows, with how many rows each shows
// what the Project and Tag pickers list: the data of the last draw, and whether every project was asked for
let pick = null, pickMore = false;
// the page reads the index in pages of 50 rows; the search, the computer and every filter are the backend's
const PER = 50;
/** A segmented choice that sets one parameter of the hash. */
const sseg = (k, opts, cur, label, tid) => seg(label, opts, cur, (v) => `data-act="s-set" data-k="${k}" data-v="${esc(v)}" data-testid="${esc(tid(v))}"`);

/** The computer a session's page is asked to read it from: none for one of this computer, and none for an archived one
 * (its copy is in the archive, which is read here). */
const farOf = (s, pcs) => (isRemote(s, pcs) && !s.archived ? s.device : '');
/** The address of a session's full page: every link to a session is this, so one of another computer opens as such. */
export const sessionHash = (s, pcs) => href('session', { profile: s.profile, id: s.id, device: farOf(s, pcs) });
/** The attributes of a button that opens that page. */
export const openAttrs = (s, pcs) => `data-act="open-session" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}"${farOf(s, pcs) ? ` data-device="${esc(s.device)}"` : ''}`;
/** A row's one action. Archived: Restore; running, here or there: Follow; from another computer: Resume here when its
 * repository and account are here, else why not; else Resume. `icons`: with the icons the Projects cards have. */
export function sessionAct(s, pcs, icons = false) {
  const ico = (n) => (icons ? icon(n, true) : ''), remote = isRemote(s, pcs), device = s.device_name || nameOf(pcs, s.device);
  return s.archived ? (s.resumable ? '' : restoreBtn(s, 'btn sm', `arestore-${esc(s.id)}`)) : s.open || (remote && s.open_elsewhere) ? `<button class="btn sm" ${openAttrs(s, pcs)}>${ico('terminal')}Follow</button>`
    : remote ? (canResume(s.resumable) ? `<button class="btn sm" data-act="resume-here" data-s="${resumeData(s)}" data-testid="resume-here-${esc(s.id)}">${ico('play')}Resume here</button>` : `<span class="a-reason" title="${esc(s.resumable || '')}" data-testid="reason-${esc(s.id)}">${esc(reasonShort(s.resumable) || 'on ' + device)}</span>`)
    : resumeSplit(s);
}
const sessionDetailKey = ({ profile, id, device }) => device ? `${device}|${profile}/${id}` : `${profile}/${id}`;
const low = (t) => String(t).replace(/^(Today|Yesterday)/, (w) => w.toLowerCase());
/** A session's state as [tone, icon, words]: said in words with an icon, never by colour alone. A session that waits
 * for you says so beside its title (core.js fills that mark in place), so the state here is the tool's own. */
function stateOf(s, pcs) {
  const device = s.device_name || nameOf(pcs, s.device);
  if (s.archived) return ['', 'archive', 'Archived, ended ' + low(when(s.last_active_at))];
  if (s.open_elsewhere) return ['acc', 'monitor', 'Running on ' + device];
  if (s.open) return ['ok', 'play', 'Running ' + dur(Math.max(0, Date.now() - s.started_at))];
  return ['quiet', 'clock', 'Ended ' + low(when(s.last_active_at))];
}
// the keys of the pinned projects, as the list last read them: what a row's pin and the shelf say
let pinned = new Set();
/** One row (Daybook): the tool's mark, the title (a failed one says so in words) with its tags, the account, the
 * computer (sync on), the state as a tag with its icon, and the pin of its project. A click selects the row and shows
 * it in the inspector (pane.js); `sel` is the selected session's key. `paned`: the inspector is open beside the list,
 * so the row is those columns only; closed, the row also carries its tokens and its own action. */
/** A project's Start here: a new session in its folder at once, with the account best placed for it (projects.js
 * bestFor), another from the arrow's menu; the accounts that worked in it, each with its week's reset. Nothing for a
 * project whose folder is not on this computer. */
function startHere(p, pcs) {
  if (!p.root || !S.state) return '';
  const now = Date.now(), accts = accountViews(S.state, S.cache.extra || {}, now, pcs), rec = bestFor(p, accts);
  if (!rec) return '';
  const mine = accts.filter((a) => (p.accounts || []).includes(a.id));
  return `<div class="a-pstart" data-testid="start-here"><span class="label">Start here</span><span class="pc-split"><button class="btn primary sm" data-act="pj-start" data-dir="${esc(p.root)}" data-name="${esc(p.name)}" data-profile="${esc(rec.id)}" title="Start ${esc(rec.name)} in ${esc(p.root)}" data-testid="start-here-go">${icon('terminal', true)}<span class="trunc">${esc(TOOL[rec.tool] || rec.tool)} with ${esc(rec.name)}</span></button><button class="btn primary sm icon" data-act="pj-start-menu" data-dir="${esc(p.root)}" data-name="${esc(p.name)}" aria-label="Start with another account" aria-haspopup="menu" data-testid="start-here-menu">${icon('chev', true)}</button></span>
    ${mine.map((a) => `<span class="pc-acct ${a === rec ? 'on' : ''}" title="${esc(a.name)}${a === rec ? ': recommended here' : ''}">${toolIcon(a.tool, 14)}${esc(a.name)}${resetChip(a, now)}</span>`).join('')}</div>`;
}
// ---------- families: a session's sub-agents, forks and the sessions started inside it, under it (links.rs) ----------
const KIND = { subagent: ['spark', 'Sub-agent'], fork: ['fork', 'Fork'], inside: ['terminal', 'Started inside'], manual: ['pin', 'Linked'] };
const HOW = { tool: 'Recorded by the tool', hrm: 'Started through hrm run', seen: 'Seen started from inside it', you: 'Linked by you' };
/** A session's key in its family (links.rs): tool, account and id. */
/** How the list shows families: the address's choice, else nested while the setting groups them. */
const subMode = () => S.route.params.sub || (S.state && S.state.settings && S.state.settings.related_group === false ? 'flat' : 'nested');
export const skey = (s) => `${s.harness}/${s.profile}/${s.id}`;
/** A child's kind as a tag: Sub-agent and its type, Fork, Started inside and its tool, or Linked; how the link is known on hover. */
export const kindTag = (l, harness) => { const [ico, word] = KIND[l.kind] || KIND.manual, more = l.kind === 'inside' ? TOOL[harness] || harness : l.label || ''; return `<span class="a-kind k-${esc(l.kind)}" title="${esc(`${HOW[l.source] || ''}${l.task ? ': ' + l.task : ''}`)}" data-testid="kind">${icon(ico, true)}${esc(word)}${more ? ' · ' + esc(more) : ''}</span>`; };
/** The family on its parent's row: how many of each kind are under it, how many run, and the fold. */
const famPill = (s, open) => { const c = s.children, k = c.kinds || {}, parts = [[k.subagent, 'sub-agent'], [k.fork, 'fork'], [k.inside, 'started inside'], [k.manual, 'linked']].filter(([n]) => n).map(([n, w]) => (w === 'started inside' || w === 'linked' ? `${n} ${w}` : plural(n, w)));
  return `<button type="button" class="a-fam" data-act="fam-fold" data-k="${esc(skey(s))}" aria-expanded="${open}" title="${open ? 'Fold' : 'Show'} what it started; with them ${esc(fmt((s.tokens || 0) + (c.tokens || 0)))} tokens" data-testid="fam-${esc(s.id)}">${icon(open ? 'chev' : 'right', true)}${esc(parts.join(' · ') || plural(c.n, 'session'))}${c.running ? ` · ${c.running} running` : ''}</button>`; };
// a family is open while something in it runs, until folded; the reader's choice stays for the visit
const famSet = new Map();
const famOpen = (s) => (famSet.has(skey(s)) ? famSet.get(skey(s)) : !!(s.children && s.children.running));
action('fam-fold', (el) => { famSet.set(el.dataset.k, el.getAttribute('aria-expanded') !== 'true'); if (last) draw(document.getElementById('sheet')); });
/** The rows of a group, a folded family's children left out (they follow their parent in the backend's order). */
const familyRows = (list) => { const shown = new Map(); return list.filter((s) => { const p = s.link ? shown.get(s.link.parent) : undefined, vis = p === undefined ? true : p; shown.set(skey(s), vis && (!s.children || famOpen(s))); return vis; }); };
/** A family member's page. */
const famHref = (x) => { const [, profile, ...id] = x.key.split('/'); return esc(sessionHash({ ...x, profile, id: id.join('/') })); };
/** On a session's page: on the one that started the family, a timeline of every member on its own clock with their
 * tokens; on a member, the banner that says what started it, its task, and its brothers and sisters to step through. */
function famBlock(fam, me) {
  const ms = fam.members, byKey = new Map(ms.map((x) => [x.key, x])), now = Date.now();
  if (fam.root !== me) {
    const self = byKey.get(me), parent = self && byKey.get(self.parent);
    if (!self || !parent) return '';
    const sibs = ms.filter((x) => x.parent === self.parent), i = sibs.indexOf(self), prev = sibs[i - 1], next = sibs[i + 1];
    const step = (x, dir) => (x ? `<a class="btn sm" href="${famHref(x)}" title="${esc(x.title || 'Untitled session')}" data-testid="fam-${dir}">${dir === 'prev' ? icon('left', true) : ''}<span class="trunc">${esc(x.label || x.title || 'Untitled')}</span>${dir === 'next' ? icon('right', true) : ''}</a>` : '');
    return `<section class="a-famban" aria-label="What started this session" data-testid="fam-banner">${kindTag(self, self.harness)}<div class="grow small">Started by <a class="td-lnk" href="${famHref(parent)}" data-testid="fam-parent">${esc(parent.title || 'Untitled session')}</a> ${esc(when(self.started_at).toLowerCase())}${self.depth > 1 ? `, depth ${self.depth}` : ''}${self.task ? `, with the task: <i>${esc(self.task)}</i>` : '.'}</div><span class="row">${step(prev, 'prev')}${step(next, 'next')}<a class="btn sm tonal" href="${famHref(parent)}">Open parent</a></span></section>`;
  }
  const t0 = Math.min(...ms.map((x) => x.started_at || now)), t1 = Math.max(...ms.map((x) => (x.open ? now : x.last_active_at || now))), span = Math.max(60000, t1 - t0);
  const at = (t) => (((t - t0) / span) * 100).toFixed(2) + '%', wd = (a, b) => Math.max(0.6, ((b - a) / span) * 100).toFixed(2) + '%';
  const own = ms[0].tokens || 0, all = ms.reduce((a, x) => a + (x.tokens || 0), 0), running = ms.filter((x) => x.open).length;
  const row = (x, j) => `<a class="a-frow ${j ? '' : 'root'}" href="${famHref(x)}" style="--d:${x.depth || 0}" data-testid="fam-row">${toolIcon(x.harness, 14)}<span class="nm trunc" title="${esc(x.title || 'Untitled session')}">${j ? esc(x.label || (KIND[x.kind] || KIND.manual)[1]) + ' · ' : ''}${esc(x.title || 'Untitled session')}</span><span class="tl" aria-hidden="true"><i class="k-${esc(x.kind || 'root')} ${x.open ? 'live' : ''}" style="left:${at(x.started_at || t0)};width:${wd(x.started_at || t0, x.open ? now : x.last_active_at || t1)}"></i></span><span class="num">${fmt(x.tokens || 0)}</span><span class="st ${x.open ? 'ok' : ''}">${x.open ? 'running' : 'ended'}</span></a>`;
  return `<section class="panel-card a-family" aria-label="Family" data-testid="family"><div class="panel-head"><h2 class="panel-title">Family</h2><span class="muted small">${plural(ms.length - 1, 'session')} inside this one${running ? ` · ${running} running` : ''}</span><span class="grow"></span><span class="small">This session <b>${fmt(own)}</b> · with its family <b>${fmt(all)}</b> tokens</span></div>
    <div class="a-faxis" aria-hidden="true"><span>${esc(hm(t0))}</span><span>${running ? 'now' : esc(hm(t1))}</span></div>${ms.map(row).join('')}</section>`;
}
function sessionRow(s, pcs, running, sel = '', paned = false) {
  const sync = syncOn(pcs), remote = isRemote(s, pcs), key = s.profile + '/' + s.id;
  const device = s.device_name || nameOf(pcs, s.device);
  // the login is this computer's: on another computer the same account name is often another login
  const mail = remote ? '' : acctEmail(s.profile);
  const path = s.cwd ? s.cwd.split(/[\\/]/).slice(-2).join('\\') : '';
  const [tone, ico, word] = stateOf(s, pcs), say = running && s.open ? `${word}, started ${low(when(s.started_at))}` : word;
  // nested: a child sits under its parent, indented by its depth
  const kid = s.link && subMode() === 'nested' ? ` a-kid" style="--depth:${Math.min(3, s.link.depth || 1)}` : '';
  return `<div class="a-srow${kid}" ${rowAttrs(key, sessionHash(s, pcs), key === sel)} data-key="row:${esc(s.profile)}/${esc(s.id)}" data-testid="session-${esc(s.id)}"><span class="a-tool" title="${esc(TOOL[s.harness] || s.harness)}">${toolIcon(s.harness, 18)}</span>
    <div class="a-tcell">${s.link ? kindTag(s.link, s.harness) : ''}<button class="a-title" data-sel-title ${key === sel ? 'aria-current="true"' : ''} data-testid="read-${esc(s.id)}" title="${esc(s.cwd || 'No folder')}"><b>${esc(s.title || 'Untitled session')}</b></button>${remote ? '' : needsMark(s.profile, s.id)}${s.failed ? `<span class="pill bad a-fail" title="${plural(s.failed, 'failed command')}">${icon('alert', true)}${s.failed} failed</span>` : ''}${s.children && s.children.n ? famPill(s, famOpen(s)) : ''}${s.continued_from ? `<span class="pill a-cont" data-testid="continued-${esc(s.id)}">${icon('fork', true)}continued from ${esc(s.continued_from)}</span>` : ''}${tagsHtml(s.tags, 'session', s.profile + '/' + s.id, s.title || 'this session')}${paned ? '' : `<span class="a-where" title="${esc(plural(s.messages, 'message') + (s.cwd ? ' · ' + s.cwd : ''))}"><span class="a-wtx">${plural(s.messages, 'msg')}${path ? ` · <span class="mono">${esc(path)}</span>` : ''}</span></span>`}</div>
    <span class="a-acct" title="${esc((TOOL[s.harness] || s.harness) + ' · ' + s.profile + (mail ? ' · logged in as ' + mail : ''))}" data-testid="acct-${esc(s.id)}"><span class="a-acctwho"><span>${esc(acctName(s.profile))}</span>${mail ? `<small>${esc(mail)}</small>` : ''}</span></span>${sync ? `<span class="a-pc" title="Ran on ${esc(device)}">${cdot(pcs, s.device, device, 'on')}<span>${esc(device)}</span></span>` : ''}
    ${paned ? '' : `<span class="num">${fmt(s.tokens)}</span>`}<span class="a-state"><span class="pill ${tone} a-when ${s.open || s.open_elsewhere ? 'live' : ''}" title="${esc(say)}" ${s.archived ? `data-testid="archived-${esc(s.id)}"` : ''}>${icon(ico, true)}<span class="trunc">${esc(word)}</span></span></span>${paned ? '' : `<span class="a-act">${sessionAct(s, pcs)}</span>`}
    ${pinOf(s.cwd ? s.project_key : '', s.project_name, pinned.has(s.project_key), true)}</div>`;
}

// what the list last read: a choice that only changes what is shown (a group folded) draws from it again, without
// asking the backend
let last = null;
/** The reads of the list, as one text: two addresses that differ only in what is shown share it. */
const listKey = (params) => JSON.stringify(Object.entries(params).filter(([k]) => k !== 'sel').sort());
/** The filters of the address, as the page reads them. pc: every computer (''), this one ('here'), or one other
 * computer (its id); all answered by the index. */
const filtersOf = (params) => ({ group: params.group || 'project', days: params.days || '7', live: params.live === '1', project: params.project || '', q: params.q || '', text: params.text === '1', tag: params.tag || '', pc: params.pc || '', page: +params.page || 0, sub: params.sub || '' });
view('sessions', async (sheet, params) => {
  // the list of every project with its numbers is a view of this page (projects.js draws it)
  if (params.list === 'projects') return projectsPage(sheet, params);
  const { group, days, live, project, q, text, tag, pc, page, sub } = filtersOf(params);
  // the same list as the one last read: drawn from that at once. When the list is on screen and only the selection
  // moved, that is all; when the reader comes back to it (from a session's page), the fresh read follows
  if (last && last.key === listKey(params)) {
    const only = !!sheet.querySelector('[data-tour=sessions]') && (last.params.sel || '') !== (params.sel || '');
    last.params = params;
    sheet.className = 'sheet';
    draw(sheet);
    if (only) return;
  }
  if (last && last.key !== listKey(params)) sMore.clear(); // another list: its groups start at the page's rows
  if (!S.state) await loadState();
  const scope = pc === 'here' ? 'here' : 'all';
  const filter = { harness: params.harness || null, profile: params.profile || null, days: days === 'all' || live ? null : +days, query: q || null, text: (q && text) || null, open: live || null, project: project || null, tag: tag || null, device: pc && pc !== 'here' ? pc : null, per: PER, page, subagents: sub || null };
  sheet.className = 'sheet';
  // the list already on screen stays while the fresh one is read; from another page, a line says what is coming
  if (!sheet.querySelector('[data-tour=sessions]')) sheet.innerHTML = `<div class="page-body">${pageHead('sessions', 'Reading sessions…')}</div>`;
  let [ans, plist, tlist, pcs] = await Promise.all([call('sessions', { filter, group, scope }), call('projects', { days: days === 'all' ? null : +days }), call('tag_list').catch(() => []), computersStatus().catch(() => null), readVs()]);
  S.cache.tags = tlist;
  // (a pinned project with no session in the range stays on the shelf, as it was last read)
  drawPins([...plist, ...(S.pins || []).filter((p) => !plist.some((x) => x.key === p.key))]);
  const groups = ans.groups;
  // a group opened further fetches its own rows, as many as were asked for: the page carries at most 50 rows across every group
  const gfilter = (k) => ({ ...filter, per: sMore.get(group + ':' + k), page: 0, ...{ project: { project: k }, account: { profile: k }, tool: { harness: k }, tag: { tag: k }, date: { day: k } }[group] });
  await Promise.all(groups.filter((g) => sMore.has(group + ':' + g.key) && g.sessions.length < g.total).map(async (g) => {
    const r = await call('sessions', { filter: gfilter(g.key), group, scope }).catch(() => null);
    const full = r && r.groups.find((x) => x.key === g.key);
    if (full) g.sessions = full.sessions;
  }));
  if (!sheet.isConnected) return; // the reader is on another page
  last = { key: listKey(params), params, ans, plist, tlist, pcs };
  draw(sheet);
});
/** Draw the list again from what was last read: after a choice that only changes what is shown. */
function show() {
  if (last && S.route.view === 'sessions' && S.drawn === location.hash) draw(document.getElementById('sheet')); else render();
}
function draw(sheet) {
  const { params, ans, plist, tlist, pcs } = last;
  const { group, days, live, project, q, text, tag, pc, page, sub } = filtersOf(params);
  let groups = ans.groups;
  const total = ans.total, sync = syncOn(pcs);
  const all = groups.flatMap((g) => g.sessions);
  pinned = new Set(plist.filter((p) => p.pinned).map((p) => p.key));
  // a running session sits at the top, whatever the grouping, never inside a fold
  const isLive = (s) => s.open || s.open_elsewhere;
  const running = all.filter(isLive);
  // with it go the sessions it started, so its chip folds them (left in their date group, nothing folded them)
  const byKey = new Map(all.map((s) => [skey(s), s])), kidsOf = new Map();
  all.forEach((s) => { if (s.link) { if (!kidsOf.has(s.link.parent)) kidsOf.set(s.link.parent, []); kidsOf.get(s.link.parent).push(s); } });
  const liveAbove = (s, seen = new Set()) => { const p = s.link && byKey.get(s.link.parent); return !!p && !seen.has(p) && (seen.add(p), isLive(p) || liveAbove(p, seen)); };
  const top = [], topKeys = new Set();
  const withKids = (s) => { if (topKeys.has(skey(s))) return; topKeys.add(skey(s)); top.push(s); (kidsOf.get(skey(s)) || []).forEach(withKids); };
  running.filter((s) => !liveAbove(s)).forEach(withKids);
  if (!live) groups = groups.map((g) => ({ ...g, sessions: g.sessions.filter((s) => !topKeys.has(skey(s))), total: g.total - g.sessions.filter((s) => topKeys.has(skey(s))).length })).filter((g) => g.sessions.length || g.total);
  // The selected session, and whether the inspector shows it. With none chosen yet the first row on screen is the
  // selection (the inspector is never empty beside a list), without touching the address. A session the list does not
  // hold (a link, another page of the list) is shown from its transcript once that is read.
  const firstRow = (live ? [] : running)[0] || (groups.find((g) => !sFold.has(group + ':' + g.key) && g.sessions.length) || { sessions: [] }).sessions[0];
  const open = paneOpen('sessions'), sel = params.sel || (open && firstRow ? firstRow.profile + '/' + firstRow.id : ''), paned = open && !!sel;
  const picked = sel ? all.find((s) => s.profile + '/' + s.id === sel) || (pn.key === sel && pn.t ? pn.t.meta : null) : null;
  last.picked = picked; last.sel = paned ? sel : '';
  const filtered = !!(q || tag || live || pc || params.profile || params.harness);
  const cur = project ? plist.find((p) => p.key === project) || { key: project, name: (all[0] && all[0].project_name) || project, sessions: total, tokens: all.reduce((a, s) => a + s.tokens, 0), accounts: [...new Set(all.map((s) => s.profile))], live: running.length } : null;
  const keep = clean({ group: params.group, days: params.days });
  // the head: what runs now and how many sessions the range (or the search) holds; at its right, the tool
  const tools = [...new Set(((S.state && S.state.profiles) || []).map((p) => p.harness))], tool = params.harness || '';
  // each tool with how many sessions the other filters leave it (the backend counts them, this choice apart), as Accounts' filter has
  const byTool = ans.tools || null, nOf = (v) => (byTool ? (v ? byTool[v] || 0 : Object.values(byTool).reduce((a, n) => a + n, 0)) : null);
  const toolBtn = (v, label, mark) => { const n = nOf(v), says = n === null ? '' : `: ${n.toLocaleString()} ${n === 1 ? 'session' : 'sessions'}`; return `<button type="button" class="${tool === v ? 'on' : ''}" aria-pressed="${tool === v}" data-act="s-set" data-k="harness" data-v="${esc(v)}" title="${esc((v ? 'Only ' + label + ' sessions' : 'Sessions of every tool') + says)}" aria-label="${esc(label + says)}" data-testid="tool-${esc(v || 'all')}">${mark}<span class="lbl">${esc(label)}</span>${n === null ? '' : ` <span class="n">${n.toLocaleString()}</span>`}</button>`; };
  const toolSeg = tools.length > 1 ? `<div class="seg a-tools ${tools.length > 4 ? 'brief' : ''}" role="group" aria-label="Tool" data-testid="tool-seg">${toolBtn('', 'All tools', '')}${tools.map((h) => toolBtn(h, TOOL[h] || h, toolIcon(h, 16))).join('')}</div>` : '';
  const status = `${running.length ? `${running.length} running now` : 'No session is running'}; <span data-testid="sessions-count">${total.toLocaleString()} ${filtered ? (total === 1 ? 'matches ' : 'match ') : ''}${days === 'all' || live ? 'in all' : 'in the last ' + esc(days) + ' days'}</span>${cur ? ` in ${esc(cur.name)}` : ''}.`;
  if (!total && !filtered && !cur && days === 'all') {
    drawWithPane(sheet, `<div class="page-body a-page" data-tour="sessions">${pageHead('sessions', 'No session yet.', '<button class="btn primary" data-act="session-new" data-testid="session-new">New session</button>')}<section class="panel-card empty-state"><span class="muted">Sessions appear here as your tools write their logs.</span></section></div>`, 'sessions:' + last.key);
    return;
  }
  pick = { plist, tlist, keep, live, tag, liveN: running.length };
  // The shelf (shelf.js, the one Today draws): All sessions, then the pinned projects, each a filter on the list below
  // with what waits or runs in it, New and its unpin; a project shown that is not pinned stands after them, and the list
  // of every project with its numbers is one step away at the end.
  const waitingIn = (p) => (S.needs || []).filter((r) => r.state === 'waiting' && p.root && (r.cwd || '').toLowerCase().startsWith(p.root.toLowerCase())).length;
  const pins = pinsOf([...plist, ...(S.pins || []).filter((p) => !plist.some((x) => x.key === p.key))]).slice(0, 5);
  const shelf = shelfHtml(pins, { cur: project, opens: 'Shows only its sessions.', to: (p) => href('sessions', { ...keep, project: p.key }),
    sub: (p) => { const w = waitingIn(p); return w ? `${w} waiting` : p.live ? `${p.live} running` : ''; },
    lead: `<a class="td-chip ${project ? '' : 'on'}" href="${href('sessions', keep)}" ${project ? '' : 'aria-current="true"'} title="Sessions of every project" data-testid="shelf-all">${project ? '' : icon('check', true)}All sessions${project ? '' : `<span class="sub">${total.toLocaleString()}</span>`}</a>`,
    tail: `${cur && !pins.some((p) => p.key === cur.key) ? `<span class="td-chip on" aria-current="true" data-testid="shelf-current">${icon('check', true)}<span class="trunc">${esc(cur.name)}</span><span class="sub">not pinned</span></span>` : ''}<a class="btn sm quiet a-allp" href="#sessions?list=projects" title="Every project with its tokens, cost and sessions" data-testid="shelf-projects">${icon('folder', true)}<span class="lbl">All projects</span></a>` });
  // a project is named with what tells it from another of the same name: its remote, or the last folders of its path
  const byProject = group === 'project', apart = byProject ? tellApart([...new Map([...plist, ...groups].map((p) => [p.key, p])).values()]) : null;
  // what a project's ⋯ carries: the menu opens, pins, renames, merges and tags it
  const pmenu = (p, name) => `<button class="btn sm icon quiet" data-act="project-menu" data-key="${esc(p.key)}" data-name="${esc(name)}" data-root="${esc(p.root || '')}" data-pinned="${pinned.has(p.key) ? 1 : ''}" data-tags="${esc(JSON.stringify(p.tags || []))}" aria-label="Open, rename, merge or tag ${esc(name)}" title="More" aria-haspopup="menu" data-testid="project-menu">${icon('more', true)}</button>`;
  const newHere = (root, name, profile) => (root ? `<button class="btn sm quiet a-newhere" data-act="project-new" data-dir="${esc(root)}" data-name="${esc(name)}" data-profile="${esc(profile || '')}" title="New session in ${esc(root)}" data-testid="project-new">${icon('plus', true)}<span class="lbl">New session here</span></button>` : '');
  const pinTag = (key) => (pinned.has(key) ? `<span class="pill acc a-pinned" data-testid="pinned-tag">${icon('pinned', true)}Pinned</span>` : '');
  // the names of the columns, on the rows' own grid; they stay in sight while the list scrolls
  const cols = `<div class="a-lh a-srow-cols" aria-hidden="true"><span></span><span class="label">Session</span><span class="label a-acct">Account</span>${sync ? '<span class="label a-pc">Computer</span>' : ''}${paned ? '' : '<span class="label num">Tokens</span>'}<span class="label">State</span>${paned ? '' : '<span></span>'}<span></span></div>`;
  // one group: its head (fold, name, Pinned, what tells it apart, its numbers; then Pin project, New session here and ⋯), then its rows.
  // The one group of a project's own view has no head: the project's is above the list.
  const grp = (g) => {
    const k = group + ':' + g.key, shown = !sFold.has(k), n = g.total || g.sessions.length;
    const p = byProject && g.key ? plist.find((x) => x.key === g.key) : null, hint = byProject ? apart.get(g.key).hint : '';
    const band = cur && byProject ? '' : `<div class="a-gh"><button class="a-fold" data-act="s-fold" data-k="${esc(k)}" aria-expanded="${shown}" aria-label="${shown ? 'Fold' : 'Open'} ${esc(g.name)}">${icon(shown ? 'chev' : 'right', true)}</button>
      <h2 class="a-gname">${group === 'tag' && g.key ? `<span class="a-tag ${tagColor(g.key)}">${esc(g.name)}</span>` : esc(g.name)}</h2>${byProject && g.key ? pinTag(g.key) : ''}${hint ? `<span class="a-path mono" title="${esc(g.root || g.remote)}" data-testid="group-hint">${esc(hint)}</span>` : ''}${shown ? '' : needsGroupMark(g.sessions.map((x) => x.profile + '/' + x.id))}
      <span class="a-tot">${plural(n, 'session')} · ${fmt(g.tokens)} tokens${p && p.cost != null ? ' · ' + money(p.cost) + ' ≈' : ''}</span><span class="grow"></span>
      ${byProject && g.key ? `<span class="a-gacts">${pinOf(g.root || g.remote ? g.key : '', g.name, pinned.has(g.key), false, 'group-pin')}${newHere(g.root, g.name, g.sessions[0] ? g.sessions[0].profile : '')}${pmenu(p || g, g.name)}</span>` : ''}</div>`;
    return `<div class="a-sec ${shown ? '' : 'shut'}" data-key="grp:${esc(k)}" data-testid="group">${band}
      ${shown || !band ? familyRows(g.sessions).map((s) => sessionRow(s, pcs, false, sel, paned)).join('') + (g.sessions.length < n && g.sessions.length >= (sMore.get(k) || 0) ? `<div class="a-more-row"><button class="btn sm quiet" data-act="s-more" data-k="${esc(k)}" data-testid="s-more-${esc(g.key)}">${n - (sMore.get(k) || 0) > MORE ? `Show ${MORE.toLocaleString()} more of ${n.toLocaleString()} sessions` : `Show all ${plural(n, 'session')}`}</button></div>` : '') : ''}</div>`;
  };
  // A project's own view (Projects folded into Sessions): its name, renamed in place, with Pinned, its tags and where
  // it lives; Pin project, New session here and its ⋯; its numbers; and, when it spans several folders or accounts, what
  // it is made of. Its accounts and tags are choices in the filter line.
  const folders = cur ? [...new Set(all.map((s) => s.cwd).filter(Boolean))] : [];
  const accts = cur ? (cur.accounts && cur.accounts.length ? cur.accounts : [...new Set(all.map((s) => s.profile))]) : [];
  const ptags = cur ? [...new Set([...(cur.tags || []), ...all.flatMap((s) => s.tags || [])])] : [];
  const about = cur && (folders.length > 1 || accts.length > 1) ? `<aside class="a-about well" aria-label="This project" data-testid="project-about">
      ${cur.series && cur.series.some((v) => v) ? `<div><div class="a-rail-sec">${days === 'all' ? 'Activity' : esc(days) + ' days'}</div>${area(cur.series)}</div>` : ''}
      ${running.length ? `<div><div class="a-rail-sec">Running</div>${running.map((s) => `<a class="a-rail-item" href="${esc(sessionHash(s, pcs))}">${icon('play', true)}<span>${esc(s.title || 'Untitled session')}</span></a>`).join('')}</div>` : ''}
      ${accts.length > 1 ? `<div><div class="a-rail-sec">Accounts</div>${accts.map((a) => { const n = all.filter((s) => s.profile === a).length; return `<div class="a-arow"><span>${esc(acctName(a))}</span><span>${n}${all.length ? ' · ' + Math.round((n / all.length) * 100) + '%' : ''}</span></div>`; }).join('')}</div>` : ''}
      ${folders.length > 1 ? `<div><div class="a-rail-sec">Folders</div>${folders.slice(0, 6).map((f) => `<div class="a-afold mono" title="${esc(f)}">${esc(f)}</div>`).join('')}${folders.length > 6 ? `<div class="a-afold">${folders.length - 6} more</div>` : ''}</div>` : ''}</aside>` : '';
  const phead = cur ? `<div class="a-phead" data-testid="project-head"><div class="a-phl"><h2 class="a-ptitle" data-testid="project-title">${nameEl(cur)}</h2><button class="btn sm icon quiet" data-act="project-rename" data-key="${esc(cur.key)}" title="Rename (or double-click the name)" aria-label="Rename ${esc(cur.name)}">${icon('edit', true)}</button>${pinTag(cur.key)}${tagsHtml(cur.tags, 'project', cur.key, cur.name)}<span class="mono a-path trunc" title="${esc(cur.remote || cur.root || '')}">${esc(cur.remote || cur.root || '')}</span><span class="grow"></span>
        <span class="a-gacts">${pinOf(cur.key, cur.name, pinned.has(cur.key), false, 'project-pin')}${newHere(cur.root, cur.name, all[0] ? all[0].profile : '')}${pmenu(cur, cur.name)}</span></div>
      <div class="a-pstats" data-testid="project-stats"><span><b>${money(cur.cost)}</b> ≈ list prices</span><span><b>${fmt(cur.tokens)}</b> tokens</span><span><b>${cur.sessions}</b> ${cur.sessions === 1 ? 'session' : 'sessions'}</span><span><b>${(cur.accounts || []).length}</b> ${(cur.accounts || []).length === 1 ? 'account' : 'accounts'}</span>${cur.live ? `<span class="a-live"><b>${cur.live}</b> running</span>` : ''}</div>${startHere(cur, pcs)}${about}</div>` : '';
  // the one filter line: the grouping, the range, the Project and Tag pickers (in a project: its accounts and tags),
  // the filters in force as chips with ✕, and at the right the computer when sync is on
  const pcBtn = (v, label, title, dot = '') => `<button type="button" class="${pc === v ? 'on' : ''}" aria-pressed="${pc === v}" data-act="s-set" data-k="pc" data-v="${esc(v)}" title="${esc(title)}" data-testid="pc-${esc(v || 'all')}">${dot}${esc(label)}</button>`;
  const chipx = (k, tid, inner, title = '') => `<button class="a-chipx" data-act="s-set" data-k="${k}" data-v="" ${title ? `title="${esc(title)}"` : ''} data-testid="${tid}">${inner}${icon('x', true)}<span class="b-sr"> remove this filter</span></button>`;
  // the Sub-agents choice only where the list holds a family (or one was chosen): a list without any keeps one line
  const famHere = !!S.route.params.sub || [...groups.flatMap((g) => g.sessions), ...running].some((x) => x.link || (x.children && x.children.n));
  const fbar = `<div class="a-fbar" data-tour="filters" data-testid="filters"><span class="label">Group by</span>${sseg('group', [['project', 'Project'], ['date', 'Date'], ['account', 'Account'], ['tool', 'Tool'], ['tag', 'Tag']].filter(([k]) => !(cur && k === 'project')), group, 'Group by', (v) => 'group-' + v)}<span class="label">Range</span>${sseg('days', [['7', '7 d'], ['30', '30 d'], ['all', 'All']], days, 'Range', (v) => 'days-' + v)}${famHere ? `<span class="label" title="Sub-agents, forks and sessions started inside another, under the session that started them">Sub-agents</span>${sseg('sub', [['nested', 'Nested'], ['flat', 'Flat'], ['hidden', 'Hidden']], subMode(), 'Sub-agents', (v) => 'sub-' + v)}` : ''}
      ${cur ? `${accts.length > 1 ? `<span class="label">Accounts</span>${sseg('profile', [['', 'All'], ...accts.map((a) => [a, acctName(a)])], params.profile || '', 'Accounts', (v) => 'pacct-' + (v || 'all'))}` : ''}${ptags.length ? `<span class="label">Tags</span>${sseg('tag', [['', 'All'], ...ptags.map((t) => [t, t])], tag, 'Tags', (v) => 'ptag-' + (v || 'all'))}` : ''}`
    : `<button class="btn sm" data-act="s-pick-project" aria-haspopup="menu" data-testid="pick-project">Project${icon('chev', true)}</button>${tlist.length ? `<button class="btn sm" data-act="s-pick-tag" aria-haspopup="menu" data-tour="tags" data-testid="pick-tag">Tag${icon('chev', true)}</button>` : ''}`}
      ${live ? chipx('live', 'chip-live', 'Running now') : ''}${tag && !cur ? chipx('tag', 'chip-tag', `<span class="a-tag ${tagColor(tag)}">${esc(tag)}</span>`) : ''}${q ? chipx('q', 'chip-q', `“${esc(q)}”`, 'The search above searches every session') : ''}${q ? `<span class="seg"><button type="button" class="${text ? 'on' : ''}" aria-pressed="${text}" data-act="s-set" data-k="text" data-v="${text ? '' : '1'}" title="${esc(text ? 'Searching what was said too: the session files of this computer, in the range chosen. Click to search titles only.' : 'Also search what was said in each session (prompts, answers and tool output) on this computer, in the range chosen')}" data-testid="text-search">${icon('search', true)}In conversations</button></span>` : ''}
      ${sync ? `<span class="grow"></span><span class="label">Computer</span><div class="seg" role="group" aria-label="Computer" data-testid="pc-seg">${pcBtn('', 'All', 'All computers')}${pcBtn('here', 'This', 'This computer: ' + pcs.this.name, cdot(pcs, pcs.this.id, pcs.this.name, 'on'))}${pcs.peers.length <= 3 ? pcs.peers.map((x) => pcBtn(x.id, x.name, x.name, cdot(pcs, x.id, x.name, 'on'))).join('') : ''}</div>${pcs.peers.length > 3 ? `<button class="btn sm" data-act="s-pc-menu" aria-haspopup="menu" data-testid="pc-other">${esc(pc && pc !== 'here' ? nameOf(pcs, pc) : 'Elsewhere')}${icon('chev', true)}</button>` : ''}` : ''}</div>`;
  const here = running.filter((s) => !s.open_elsewhere).length;
  const body = `${running.length && !live ? `<div class="a-sec livegrp" data-key="grp:live" data-testid="group"><div class="a-gh"><span class="a-fold" aria-hidden="true">${icon('play', true)}</span><h2 class="a-gname">Running now</h2><span class="a-tot">${running.length}${sync ? ` · ${here} here, ${running.length - here} elsewhere` : ''}</span></div>${familyRows(top).map((s) => sessionRow(s, pcs, isLive(s), sel, paned)).join('')}</div>` : ''}
    ${groups.length ? groups.map(grp).join('') : running.length && !live ? '' : `<div class="a-empty">No sessions match.<button class="btn sm" data-act="s-clear">Clear filters</button></div>`}
    ${total > PER ? `<div class="a-pager" data-testid="s-pager"><button class="btn sm icon" data-act="s-set" data-k="page" data-v="${page - 1}" ${page === 0 ? 'disabled' : ''} aria-label="Previous page" data-testid="page-prev">‹</button><span>${page * PER + 1}–${Math.min(total, (page + 1) * PER)} of ${total}</span><button class="btn sm icon" data-act="s-set" data-k="page" data-v="${page + 1}" ${(page + 1) * PER >= total ? 'disabled' : ''} aria-label="Next page" data-testid="page-next">›</button></div>` : ''}`;
  const insp = paned ? inspHtml(...(picked ? paneParts(picked, pcs) : ['Session', `<div class="a-ihead"><span class="pill">Session</span><span class="grow"></span>${paneX}</div><p class="pane-note" data-testid="pane-rest">${pn.key === sel && pn.gone ? 'This session is not in the list, and its transcript could not be read.' : 'Reading the session…'}</p>`])) : '';
  drawWithPane(sheet, `<div class="page-body a-page" data-tour="sessions">${cur ? '<a class="filter-chip back-chip" href="#projects" data-testid="back-projects">← Projects</a>' : ''}${pageHead('sessions', status, toolSeg)}${shelf}<div id="sync-strip-at" data-key="sync-strip" role="status">${syncStrip()}</div><div class="a-work ${paned ? '' : 'one'}">
      <section class="a-grp a-list" data-pane-list aria-label="Sessions" tabindex="-1">${fbar}${phead}<div class="a-smain ${sync ? '' : 'nopc'} ${paned ? 'paned' : ''}" data-tour="groups">${cols}${body}</div></section>${insp}</div></div>`, 'sessions:' + last.key);
  if (paned) followPane(sel, picked, pcs);
  // the top bar's search is the index's: a pause in typing asks for the matching sessions
  const find = document.getElementById('find');
  if (q && !find.value.trim()) find.value = q; // searched from another page
  let timer;
  S.pageFind = (v) => { clearTimeout(timer); timer = setTimeout(() => { if ((v || '').trim() !== q) sq({ q: (v || '').trim(), page: '' }); }, 250); };
  S.pageFind(find.value); // typed while the page was being drawn (a redraw clears the page's search until it is set again)
}
// a project pinned or unpinned (the row's pin, a group's, the shelf's ✕): the list is read again, and what it shows follows
document.addEventListener('hm:unpinned', () => { if (S.route.view === 'sessions' && S.route.params.list !== 'projects') render(true); });
action('s-set', (el) => {
  if (el.dataset.k === 'q') document.getElementById('find').value = el.dataset.v;
  sq({ [el.dataset.k]: el.dataset.v, ...(el.dataset.k === 'page' ? {} : { page: '' }) });
});
// from four other computers on, they are one button that opens a menu with every one of them (the same pc parameter)
action('s-pc-menu', (el) => { const pcs = S.cache.computers, pc = S.route.params.pc || ''; openMenu(el, pcs.peers.map((x) => ({ html: cdot(pcs, x.id, x.name, 'on') + esc(listName(pcs, x)), on: x.id === pc, testid: 'pc-' + x.id, run: () => sq({ pc: x.id, page: '' }) }))); });
// The Project and Tag pickers: what the page's own project rail listed, as two menus. An item is a dot, a name and a
// count; `sep` draws a line above it, where a new part of the menu starts.
const pk = (dot, name, count, cls = '') => `<span class="a-pk ${cls}">${dot || '<i></i>'}<span class="a-pkn">${name}</span>${count}</span>`;
const cnt = (v, live = false) => `<span class="a-cnt ${live ? 'live' : ''}">${v}</span>`;
action('s-pick-project', (el) => {
  const { plist, keep, live, liveN } = pick, apart = tellApart(plist);
  const pinned = pinsOf(plist), rest = plist.filter((p) => !p.pinned), some = pickMore ? rest : rest.slice(0, 8);
  // a pinned project carries the pin; two projects of one name carry what tells them apart
  const item = (p, i) => ({ html: pk(`<i class="a-dot ${p.live ? 'live' : ''}"></i>`, `${p.pinned ? ic.pin : ''}<span class="trunc">${esc(p.name)}</span>${apart.get(p.key).dup ? `<small class="trunc">${esc(apart.get(p.key).hint)}</small>` : ''}`, cnt(p.live ? p.live + ' live' : p.sessions, p.live), i ? '' : 'sep'),
    testid: 'pick-' + p.key, run: () => go('sessions', { ...keep, project: p.key }) });
  openMenu(el, [
    { html: pk('<i class="a-dot live"></i>', 'Live now', cnt(liveN || '', true)), on: live, testid: 'pick-live', run: () => go('sessions', { ...keep, live: '1' }) },
    { html: pk('<i class="a-dot"></i>', 'All projects', cnt(plist.reduce((a, p) => a + p.sessions, 0))), on: !live, testid: 'pick-all', run: () => go('sessions', keep) },
    ...pinned.map(item), ...some.map(item),
    ...(some.length < rest.length ? [{ html: pk('', `<span class="muted">${rest.length - some.length} more…</span>`, ''), testid: 'pick-more', run: () => { pickMore = true; el.click(); } }] : []),
    { html: pk('', 'Every project, with costs →', '', 'sep'), testid: 'pick-projects', run: () => go('sessions', { list: 'projects' }) },
  ]);
});
action('s-pick-tag', (el) => openMenu(el, pick.tlist.map((t) => ({ html: pk('', `<span class="a-tag ${tagColor(t.tag)}">${esc(t.tag)}</span>`, cnt(t.sessions + t.projects)), on: pick.tag === t.tag, testid: 'pick-tag-' + t.tag, run: () => go('sessions', { ...pick.keep, tag: t.tag }) }))));
action('s-clear', () => { document.getElementById('find').value = ''; sq({ live: '', tag: '', pc: '', profile: '', harness: '', q: '', page: '' }); });
/** How many rows more a press shows: a group can hold ten thousand sessions, too many to draw at once. */
const MORE = 1000;
action('s-more', (el) => { sMore.set(el.dataset.k, (sMore.get(el.dataset.k) || 0) + MORE); render(); });
action('s-fold', (el) => { const k = el.dataset.k; if (sFold.has(k)) sFold.delete(k); else sFold.add(k); show(); });
paneOf('sessions', show);
action('go-live', () => go('sessions', { live: '1' }));
action('go-apps', () => go('library', { tab: 'apps' }));

// ---------- the inspector: the selected session beside the list (Daybook, data-screen="work") ----------
// what the inspector last read of the selected session, by the reads its own page uses (`transcript`, `session_stats`):
// `key` is the session's, `gone` a transcript that could not be read
const pn = { key: '', t: null, ss: null, gone: false, busy: false };
const mark = { ok: ['done', '<path d="m5 12 5 5 9-10"/>'], bad: ['failed', '<path d="M6 6l12 12M18 6 6 18"/>'], busy: ['running', '<path d="M12 3a9 9 0 1 0 9 9"/>'] };
/** The mark of a step: a tick, a cross or an open ring, each a shape of its own and named to a screen reader. */
const stepMark = (k) => `<svg class="pn-mark ${k}" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" role="img" aria-label="${mark[k][0]}">${mark[k][1]}</svg>`;
/** The inspector is the page's pane (pane.js selects, closes and moves; its id and test id are the pane's), drawn
 * inside the page beside the list. `inside` is what paneParts() made. */
const paneX = '<button class="btn sm icon quiet" data-act="pane-close" aria-label="Close the inspector" title="Close (Esc)" data-testid="pane-close">✕</button>';
const inspHtml = (name, inside) => `<aside class="a-insp card" id="pane" role="complementary" aria-label="${esc(name)}" data-testid="pane">${inside}</aside>`;
function patchInsp(name, inside) {
  const el = document.getElementById('pane');
  if (!el) return;
  el.setAttribute('aria-label', name);
  patch(el, inside);
}
/** What is left of an account's tightest limit, in percent (null: not known). */
const leftOf = (profile) => { const p = ((S.state && S.state.profiles) || []).find((x) => x.name === profile), ts = (p && p.quota && p.quota.tiers) || []; return ts.length ? Math.max(0, Math.round(100 - Math.max(...ts.map((x) => x.used || 0)))) : null; };
/** The warning of an account that is low or used up, for a session that would resume with it. */
const limitNote = (s, tid) => { const left = leftOf(s.profile), other = resumeAsTargets(s.profile, s.harness).length;
  return left == null || left > 15 ? '' : `<p class="a-note ${left ? 'warn' : 'bad'}" data-testid="${tid}">${icon('alert', true)}<span>${esc(acctName(s.profile))} ${left ? `has ${left}% left of its tightest limit` : 'has used up a limit'}.${other ? ' Resume with another account from the ⋯ menu.' : ''}</span></p>`; };
// the tools whose own rename Harness Manager writes (service::rename_session)
const RENAMES = ['claude', 'codex', 'pi', 'dsh', 'grok'];
/** The ⋯ of a session: what its menu needs (session-menu). */
/** The tools Harness Manager can hand a message to (mail.rs `no_route`): Tell is offered on their sessions only. */
const TELLS = ['claude', 'codex', 'copilot', 'pi', 'omp', 'opencode', 'dsh', 'grok'];
const menuBtn = (s, { live, local, tid, exportTid = '' }) => `<button class="btn icon" data-act="session-menu" data-path="${esc(s.source_path)}" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}" data-cwd="${esc(s.cwd)}" data-resume="${local && live ? 1 : ''}" data-terms="${s.archived ? '' : 1}" data-harness="${esc(s.harness)}" data-as="${local ? 1 : ''}" data-rename="${local && !s.open && RENAMES.includes(s.harness) && !(s.harness === 'claude' && /[\\/]subagents[\\/]agent-/.test(s.source_path)) ? 1 : ''}" data-export="${esc(exportTid)}" data-title="${esc(s.title || 'Untitled session')}" data-tags="${esc(JSON.stringify(s.tags || []))}" data-skey="${esc(`${s.harness}/${s.profile}/${s.id}`)}" data-device="${local ? '' : esc(s.device || '')}" data-tell="${s.archived || !TELLS.includes(s.harness) || (s.harness === 'claude' && /[\\/]subagents[\\/]agent-/.test(s.source_path)) ? '' : 1}" data-fam="${s.archived ? '' : 1}" data-pkey="${esc(s.project_key || '')}" data-linked="${s.link || s.linked ? 1 : ''}" aria-label="More" title="More" aria-haspopup="menu" data-testid="${tid}">${icon('more', true)}</button>`;

/** The inspector of a session, as [its name, its inside]: the state, the title, the action that fits the state with
 * Open transcript and the menu; then the facts, the numbers, and what its transcript adds when that is read (the last
 * steps, the last reply, the failed step). A session from another computer shows what the index knows and says where
 * the rest is: its transcript is fetched only when it is opened. */
function paneParts(s, pcs) {
  const key = s.profile + '/' + s.id, mine = pn.key === key, t = mine ? pn.t : null, ss = mine ? pn.ss : null;
  const remote = isRemote(s, pcs), device = s.device_name || nameOf(pcs, s.device) || (S.state && S.state.computer) || 'this computer';
  const live = s.open || (remote && s.open_elsewhere);
  const tool = TOOL[s.harness] || s.harness, title = s.title || 'Untitled session', hash = sessionHash(s, pcs);
  const project = s.project_name || (s.cwd || '').split(/[\\/]/).filter(Boolean).pop() || 'no folder';
  const steps = t ? t.turns.flatMap((x) => x.steps).filter((st) => st.kind !== 'thinking') : null;
  const failed = steps ? steps.filter((st) => st.status === 'error').length : s.failed || 0;
  const files = steps ? new Set(steps.filter((st) => st.change).map((st) => st.change.path)).size : null;
  const tokens = t ? t.meta.tokens : s.tokens, endedAt = (t ? t.meta.last_active_at : 0) || s.last_active_at;
  // the state, in words with its icon: waiting for you (the run's hook says so) comes before everything the index knows
  const run = remote || s.archived ? null : runOf(s.profile, s.id), waits = !!run && run.state === 'waiting';
  const [tone, ico, word] = waits ? ['solid', 'clock', 'Waiting for you'] : stateOf({ ...s, last_active_at: endedAt }, pcs);
  // ONE action for the state, as on the row and on the session's page: a question to answer; archived, Restore (or why
  // not); running, follow; from another computer, resume here or why not; else resume
  const primary = waits ? `<button class="btn tonal grow" data-act="open-run" data-run="${esc(run.run)}" data-testid="pane-primary">${icon('chat', true)}Open the question</button>`
    : s.archived ? (s.resumable ? `<span class="reason" title="${esc(s.resumable)}" data-testid="pane-reason">${esc(s.resumable)}</span>` : restoreBtn(s, 'btn tonal grow', 'pane-primary'))
    : live ? `<a class="btn tonal grow" href="${hash}" data-testid="pane-primary">${icon('play', true)}Follow</a>`
    : remote ? (canResume(s.resumable) ? `<button class="btn tonal grow" data-act="resume-here" data-s="${resumeData(s)}" data-testid="pane-primary">${icon('play', true)}Resume here</button>` : `<span class="reason" title="${esc(s.resumable || '')}" data-testid="pane-reason">${esc(reasonShort(s.resumable) || 'on ' + device)}</span>`)
    : `<button class="btn tonal grow" data-act="resume" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}" data-cwd="${esc(s.cwd)}" title="Resume in ${esc(termName())}" data-testid="pane-primary">${icon('play', true)}Resume</button>`;
  const model = s.model || (t && (t.turns.findLast((x) => x.model) || {}).model) || '';
  const span = s.open || s.open_elsewhere ? `running ${dur(Date.now() - s.started_at)}` : `ended ${new Date(endedAt).toDateString() === new Date(s.started_at).toDateString() ? hm(endedAt) : when(endedAt)} · ${dur(endedAt - s.started_at)}`;
  const tile = (label, value, cls = '', why = '') => `<div class="pane-tile" ${why ? `title="${esc(why)}"` : ''}><span class="label">${label}</span><b class="${cls}">${value}</b></div>`;
  const unread = remote ? `In the transcript on ${device}` : pn.gone && mine ? 'The transcript could not be read' : 'Reading the transcript…';
  const last5 = (steps || []).slice(-5), reply = t && t.turns.findLast((x) => x.answer && x.answer.length), bad = (steps || []).findLast((st) => st.status === 'error');
  const step = (st) => { const err = st.status === 'error', busy = st.status === 'running' || st.status === 'pending';
    return `${stepMark(err ? 'bad' : busy ? 'busy' : 'ok')}<b class="trunc">${esc(st.tool)}</b><span class="mono trunc" title="${esc(st.input)}">${esc(st.input)}</span><span class="small ${err ? 'negT' : busy ? 'acT' : 'muted'} ${err || busy ? 'strong' : ''}">${err ? 'failed' : busy ? 'running' : st.change ? `+${st.change.added} −${st.change.removed}` : ''}</span>`; };
  const rest = remote ? `<p class="a-note" data-testid="pane-rest">${icon('monitor', true)}<span>Its steps and its last reply are in the transcript on ${esc(device)}. Open transcript fetches it to this computer.</span></p>`
    : !t ? `<p class="pane-note" data-testid="pane-rest">${pn.gone && mine ? 'The transcript could not be read.' : 'Reading the transcript…'}</p>`
    : `<div class="a-isect"><h3>Last steps<span>newest last</span></h3>${last5.length ? `<div class="pn-steps" data-testid="pane-steps">${last5.map(step).join('')}</div>` : '<p class="pane-note">No step yet.</p>'}</div>
      <div class="a-isect"><h3>Last reply<span>${esc(tool)}${reply && reply.answer_at ? ' · ' + esc(hm(reply.answer_at)) : ''}</span></h3>${reply ? `<div class="a-tx a-quote" tabindex="0" data-testid="pane-reply">${md(reply.answer.at(-1))}</div>` : '<p class="pane-note" data-testid="pane-reply">No reply yet.</p>'}</div>
      ${bad ? `<div class="a-isect a-ifail" data-testid="pane-failed"><h3>${icon('alert', true)}Last failed step in this session</h3><code class="mono" title="${esc(bad.input)}">${esc(bad.tool)} ${esc(bad.input)}</code>${bad.error || bad.result ? `<p>${esc(String(bad.error || bad.result).split('\n').filter((l) => l.trim()).slice(0, 3).join('\n'))}</p>` : ''}</div>` : ''}`;
  const pkey = s.cwd ? s.project_key : '';
  return [title, `<div class="a-ihead"><span class="pill ${tone}" data-testid="pane-state">${icon(ico, true)}${esc(word)}</span>${failed && !waits ? `<span class="pill bad">${icon('alert', true)}${failed} failed</span>` : ''}<span class="grow"></span>${paneX}</div>
    <h2 class="a-iname" title="${esc(title)}" data-testid="pane-name">${esc(title)}</h2>
    <div class="pane-acts a-iacts">${primary}<a class="btn grow" href="${hash}" ${!s.archived && live ? `data-act="pane-transcript" data-key="${esc(sessionDetailKey({ ...s, device: remote ? s.device : '' }))}"` : ''} data-testid="pane-open">Open transcript</a>${remote ? '' : menuBtn(s, { live: !s.archived && s.open, local: !s.archived, tid: 'pane-menu', exportTid: 'pane-export' })}</div>
    <dl class="a-facts"><dt>Project</dt><dd class="row">${pkey ? `<a class="td-lnk trunc" href="${href('sessions', { project: pkey })}" title="Only the sessions of ${esc(project)}">${esc(project)}</a>` : `<span class="trunc">${esc(project)}</span>`}${pinOf(pkey, project, pinned.has(pkey), true, 'pane-pin')}</dd>
      <dt>Account</dt><dd class="row" data-testid="pane-account">${toolIcon(s.harness, 14)}<span class="trunc">${esc(acctName(s.profile))}</span></dd><dt>Tool</dt><dd>${esc(tool)}</dd>
      <dt>Model</dt><dd class="mono trunc">${model ? esc(model) : '<span class="dim" title="Its log names no model">—</span>'}</dd>
      <dt>Computer</dt><dd class="row">${syncOn(pcs) && s.device ? cdot(pcs, s.device, device, 'on') : icon(remote ? 'monitor' : 'laptop', true)}<span class="trunc">${esc(device)}</span></dd>
      <dt>Started</dt><dd>${esc(when(s.started_at))} <span class="muted">· ${esc(span)}</span></dd>
      <dt>Length</dt><dd>${plural(s.messages || 0, 'message')} <span class="muted">· ${fmt(tokens)} tokens</span></dd>
      <dt>Tags</dt><dd>${tagsHtml(s.tags, 'session', key, title, true, true)}</dd></dl>
    <div class="pane-tiles">${tile('Tokens', fmt(tokens))}${tile('Read from cache', ss && ss.requests ? Math.round(ss.hit * 100) + '%' : '—', '', ss && ss.requests ? '' : remote || !mine || (!t && !pn.gone) ? unread : 'None of its requests is in the usage records')}${tile('Failed commands', String(failed), failed ? 'negT' : '')}${tile('Files changed', files == null ? '—' : String(files), '', files == null ? unread : '')}</div>
    ${rest}${s.archived ? `<p class="a-note" data-testid="pane-archived">${icon('archive', true)}<span>An archived session is read only. Restore puts it back where its tool keeps it, then resumes it.</span></p>` : ''}${remote || s.archived ? '' : limitNote(s, 'pane-limit')}`];
}
/** Read what the pane shows of the selected session (not a session of another computer: its transcript stays where
 * it is until it is opened), then draw the pane alone. `again`: its log file changed. */
async function readPane(key, again = false) {
  if (pn.key === key && pn.busy) { pn.again = pn.again || again; return; } // changed while it is read: read once more after
  if (pn.key === key && !again && (pn.t || pn.gone)) return;
  if (pn.key !== key) Object.assign(pn, { key, t: null, ss: null, gone: false, at: null });
  Object.assign(pn, { busy: true, again: false, since: Date.now() });
  const i = key.indexOf('/'), who = { profile: key.slice(0, i), id: key.slice(i + 1) };
  const [t, ss] = await Promise.all([call('transcript', { ...who, brief: TURNS }).catch(() => null), call('session_stats', who).catch(() => null)]);
  if (pn.key !== key) return; // another session was selected while this one was read
  Object.assign(pn, { busy: false, t: t || pn.t, ss: ss || pn.ss, gone: !t && !pn.t });
  if (pn.again) readPane(key, true);
  if (S.route.view !== 'sessions' || !last || last.sel !== key) return;
  // a session the list does not hold has nothing but its transcript: the page is drawn with it; else the pane alone
  if (!last.picked) return show();
  patchInsp(...paneParts(last.picked, last.pcs));
}
// the selected session is read once, and followed while it runs here: the list beside it is not drawn again
let paneWatch = '';
function followPane(key, s, pcs) {
  if (s && isRemote(s, pcs)) return;
  // read once; again when the list's fresh read says the session went on since (a session that is not watched)
  const moved = !!s && pn.key === key && pn.at != null && pn.at !== s.last_active_at;
  if (s) pn.at = s.last_active_at;
  readPane(key, moved);
  if (!s || !s.open || !s.source_path || paneWatch === key + '|' + s.source_path) return;
  paneWatch = key + '|' + s.source_path;
  watchFile(s, () => { const on = S.route.view === 'sessions' && !!last && last.sel === key && !!document.getElementById('pane'); if (!on) paneWatch = ''; return on; }, () => readPane(key, true), pn.since);
}
// Open transcript on a running session: its page from the start, not following (Follow live opens it at its end)
action('pane-transcript', (el) => { Object.assign(rv, { sessionKey: el.dataset.key, open: new Set(), more: new Set(), mode: 'all', follow: false, from: -1, whole: false }); location.hash = el.getAttribute('href'); });

// ---------- read a session ----------
// a header, five numbers, and the conversation as a chat with each turn's steps (folded) where they happened;
// Changes and Failed list only those steps. open: the steps unfolded; more: the long runs shown in full;
// follow: stay at the end of the conversation as a live session grows
const rv = { mode: 'all', open: new Set(), more: new Set(), sessionKey: '', follow: false, pending: [], from: 0, whole: false };
/** How many of the last turns a session's page draws at first; the ones before them wait behind a button. */
const TURNS = 60;
/** The task notifications a prompt is made of, or null when it is not one: what Claude Code says when a background agent or command ends. */
export const notices = (p) => {
  if (!/^\s*<task-notification>/.test(p || '')) return null;
  return [...p.matchAll(/<task-notification>([\s\S]*?)<\/task-notification>/g)].map(([, b]) => {
    const g = (t) => ((b.match(new RegExp(`<${t}>([\\s\\S]*?)</${t}>`)) || [])[1] || '').trim();
    return { summary: g('summary'), status: g('status'), result: g('result').replace(/^Result:\s*/, ''), ms: +g('duration_ms') || 0, uses: +g('tool_uses') || 0, tokens: +g('subagent_tokens') || +g('total_tokens') || 0 };
  });
};
const secsOf = (ms) => (ms >= 1000 ? (ms / 1000).toFixed(1) + ' s' : ms + ' ms');
const diffHtml = (d) => `<div class="a-diff mono">${String(d || '').split('\n').map((l) => `<span class="${l[0] === '+' ? 'a-add' : l[0] === '-' ? 'a-del' : l.startsWith('@@') ? 'a-hunk' : ''}">${esc(l) || ' '}</span>`).join('')}</div>`;
/** The terminal a session resumes in, as its button says it. */
const termName = () => { const win = !S.state || !S.state.os || S.state.os === 'windows'; return !win ? 'Terminal' : S.state.settings.terminal === 'console' ? 'a console window' : 'Windows Terminal'; };

view('session', async (sheet, params) => {
  sheet.className = 'sheet';
  const key = sessionDetailKey(params);
  // a redraw of the shown session (live update, unfolding a step) keeps it on screen until the new one is ready
  if (rv.sessionKey !== key || !sheet.querySelector('#chat')) sheet.innerHTML = `<div class="page-body">${pageHead('sessions', 'Opening the session…')}</div>`;
  if (params.device && rv.sessionKey !== key) toast('Fetching the transcript…');
  const since = Date.now();
  const [t, ss, tl] = await Promise.all([call('transcript', { profile: params.profile, id: params.id, device: params.device, ...(rv.sessionKey !== key ? { brief: TURNS } : rv.whole ? {} : { brief: TURNS, from: Math.max(0, rv.from) }) }), call('session_stats', { profile: params.profile, id: params.id }).catch(() => null), S.cache.tags ? null : call('tag_list').catch(() => []), readVs()]);
  if (tl) S.cache.tags = tl;
  if (!S.state) await loadState();
  if (!sheet.isConnected) return; // the reader moved on while it was read, maybe to another session
  const run = !params.device && runOf(params.profile, params.id);
  if (rv.sessionKey !== key) { rv.sessionKey = key; rv.open = new Set(); rv.more = new Set(); rv.follow = t.meta.open || !!run || !!(params.device && t.meta.open_elsewhere); rv.mode = 'all'; rv.from = -1; rv.whole = false; }
  // where the drawn turns begin is set once, so nothing leaves the page while the reader follows it
  if (rv.from < 0) rv.from = Math.max(0, t.turns.length - TURNS);
  // its family, when it has one: the timeline on the parent's page, the banner on a child's
  const fam = params.device ? null : await call('session_family', { key: `${t.meta.harness}/${params.profile}/${params.id}` }).catch(() => null);
  if (!sheet.isConnected) return;
  read = { t, ss, params, fam: fam && fam.members.length > 1 ? fam : null };
  S.cache.transcript = t;
  drawSession(sheet);
  // a session hrm run started is running, whatever the consoles say
  watchLive({ ...t.meta, open: t.meta.open || !!run }, !!params.device, since);
});

// what the session page last read: unfolding a step, showing a long run in full or choosing All, Changes or Failed
// only changes what is shown, so it draws from this again and asks the backend nothing
let read = null;
function showSession() {
  const p = S.route.params;
  if (read && S.route.view === 'session' && S.drawn === location.hash && sessionDetailKey(read.params) === sessionDetailKey(p)) drawSession(document.getElementById('sheet'), true); else render();
}
/** `hold`: the reader changed only what is shown, so a reply or an answer not sent yet stays in its field. */
function drawSession(sheet, hold = false) {
  const { t, ss, params } = read;
  const m = t.meta, pcs = S.cache.computers;
  if (read.fam) m.linked = read.fam.root !== `${m.harness}/${m.profile}/${m.id}`;
  // the run hrm run started for it (hooks.rs): its request pinned under the conversation, with the reply box
  const r = params.device ? null : runOf(m.profile, m.id);
  const far = !!(params.device && m.open_elsewhere), live = m.open || !!r || far, waits = !!r && r.state === 'waiting';
  // a reply sent is pending until its prompt shows in the transcript
  rv.pending = rv.pending.filter((p) => p.key !== rv.sessionKey || said(t, p.text) <= p.n);
  const pending = rv.pending.filter((p) => p.key === rv.sessionKey).map((p, i) => `<div class="a-msg you pending" data-key="pend:${i}" data-testid="reply-pending"><span class="a-who">You · sending…</span><div class="a-tx">${esc(p.text)}</div></div>`).join('');
  const steps = t.turns.flatMap((x) => x.steps).filter((st) => st.kind !== 'thinking');
  const changes = steps.filter((st) => st.change), failed = steps.filter((st) => st.status === 'error'), files = new Set(changes.map((st) => st.change.path)).size;
  const win = !S.state || !S.state.os || S.state.os === 'windows';
  const tool = TOOL[m.harness] || m.harness;
  const project = m.project_name || (m.cwd || '').split(/[\\/]/).filter(Boolean).pop() || 'no folder';
  // where this session started the sessions under it (KL-1): a Claude Code sub-agent at the step that started it (its
  // tool call's id), any other at the end of the turn it began in
  const meKey = `${m.harness}/${m.profile}/${m.id}`, kids = read.fam ? read.fam.members.filter((x) => x.parent === meKey) : [];
  const byCall = new Map(kids.filter((x) => x.tool_use_id).map((x) => [x.tool_use_id, x]));
  const turnOf = (x) => { let i = -1; t.turns.forEach((tu, j) => { if ((tu.prompt_at || 0) <= (x.started_at || 0)) i = j; }); return Math.max(0, i); };
  const late = kids.filter((x) => !x.tool_use_id || !t.turns.some((tu) => tu.steps.some((st) => st.id === x.tool_use_id)));
  const spawnCard = (x) => `<div class="a-spawn k-${esc(x.kind || 'manual')}" data-key="spawn:${esc(x.key)}" data-testid="spawn-card">${kindTag(x, x.harness)}<div class="grow"><a class="t" href="${famHref(x)}">${esc(x.title || 'Untitled session')}</a><span class="sub">${x.task ? esc(x.task) + ' · ' : ''}${esc(hm(x.started_at || 0))} · ${x.open ? 'running' : 'ended'} · ${fmt(x.tokens || 0)} tokens</span></div><a class="btn sm" href="${famHref(x)}">${x.open ? 'Follow' : 'Open'}</a></div>`;
  // one step, a flat line: ✓ / ✗ / …, the tool, what it worked on, its time, its change; it unfolds to its output or diff
  const row = (st, k) => (st.id && byCall.has(st.id) ? stepRow(st, k) + spawnCard(byCall.get(st.id)) : stepRow(st, k));
  const stepRow = (st, k) => {
    const open = rv.open.has(k), bad = st.status === 'error', busy = st.status === 'running' || st.status === 'pending';
    const dur = bad ? `failed${st.duration_ms ? ' · ' + secsOf(st.duration_ms) : ''}` : st.duration_ms ? secsOf(st.duration_ms) : busy ? 'running now' : '';
    return `<div class="a-step ${open ? 'open' : ''} ${bad ? 'failed' : ''}" data-key="st:${k}"><button class="a-sb" data-act="step-open" data-k="${k}" aria-expanded="${open}"><span class="${bad ? 'a-bad' : busy ? 'a-busy' : 'a-ok'}">${bad ? '✗' : busy ? '…' : '✓'}</span><span class="a-k">${esc(st.tool)}</span><span class="a-what mono" title="${esc(st.input)}">${esc(st.input)}</span><span class="a-sdur ${bad ? 'a-bad' : ''}">${esc(dur)}</span><span class="a-sdiff">${st.change ? `+${st.change.added} −${st.change.removed}` : ''}</span></button>${open ? `<div class="a-sdet">${st.change ? diffHtml(st.change.diff) : `<pre class="a-sout mono">${esc(st.error || st.result || 'No output.')}</pre>`}</div>` : ''}</div>`;
  };
  // a run of steps; a long one (thousands in a Codex run) shows its first and last until asked for all
  const run = (list, id, head, tail) => !list.length ? '' : `<div class="a-steps" data-key="run:${id}">${rv.more.has(id) || list.length <= head + tail + 2 ? list.map(([st, k]) => row(st, k)).join('')
    : list.slice(0, head).map(([st, k]) => row(st, k)).join('') + `<div class="a-more" data-key="more:${id}"><button class="btn sm" data-act="more-steps" data-run="${id}" data-testid="more-steps">Show ${(list.length - head - tail).toLocaleString()} more steps</button></div>` + list.slice(-tail).map(([st, k]) => row(st, k)).join('')}</div>`;
  // a finished background agent or command, which Claude Code reports to the model as a user message: a card that
  // unfolds to the agent's result
  const noticeCard = (n, k, at) => {
    const open = rv.open.has(k), bad = n.status && n.status !== 'completed';
    const facts = [n.status, n.ms && (n.ms >= 60000 ? dur(n.ms) : secsOf(n.ms)), n.uses && plural(n.uses, 'tool use'), n.tokens && fmt(n.tokens) + ' tokens'].filter(Boolean).join(' · ');
    return `<div class="a-notice ${open ? 'open' : ''} ${bad ? 'failed' : ''}" data-key="${k}" data-testid="task-notice"><button class="a-sb" data-act="step-open" data-k="${k}" aria-expanded="${open}"${n.result ? '' : ' disabled'}><span class="${bad ? 'a-bad' : 'a-ok'}">${bad ? '✗' : '✓'}</span><span class="grow"><span class="t">${esc(n.summary || 'A background task finished')}</span><span class="sub">Background task${at ? ' · ' + hm(at) : ''}${facts ? ' · ' + esc(facts) : ''}</span></span>${n.result ? `<span class="a-sdur">${open ? 'Hide result' : 'Show result'}</span>` : ''}</button>${open && n.result ? `<div class="a-tx">${md(n.result)}</div>` : ''}</div>`;
  };
  const who = (x) => `<span class="a-who">${toolIcon(m.harness, 14)}${esc(tool)}${x.answer_at ? ' · ' + hm(x.answer_at) : ''}${x.model ? ' · ' + esc(x.model) : ''}</span>`;
  // All: each turn in order, the prompt, then the replies with the steps between them where they happened
  let k = 0;
  const chatAll = (rv.from ? `<div class="a-more" data-key="earlier"><button class="btn sm" data-act="earlier-turns" data-testid="earlier-turns">Show ${plural(rv.from, 'earlier turn')}</button></div>` : '') + t.turns.map((x, ti) => {
    if (ti < rv.from) { k += x.steps.filter((st) => st.kind !== 'thinking').length; return ''; }
    const tn = notices(x.prompt);
    let out = tn ? tn.map((n, i) => noticeCard(n, `tn:${ti}:${i}`, x.prompt_at)).join('')
      : x.prompt ? `<div class="a-msg you" data-key="you:${ti}"><span class="a-who">You${x.prompt_at ? ' · ' + hm(x.prompt_at) : ''}</span><div class="a-tx">${esc(x.prompt)}</div></div>` : '';
    const at = x.steps.map((st) => (st.kind === 'thinking' ? -1 : k++));
    const pos = x.answer.map((_, i) => (x.answer_pos && x.answer_pos[i] != null ? x.answer_pos[i] : x.steps.length));
    let from = 0;
    const flush = (to) => { const l = x.steps.slice(from, to).map((st, i) => [st, at[from + i]]).filter(([, j]) => j >= 0); out += run(l, ti + ':' + from, 5, 5); from = to; };
    // replies with no step between them share one block
    const groups = [];
    x.answer.forEach((a, i) => { if (!groups.length || groups[groups.length - 1].p !== pos[i]) groups.push({ p: pos[i], a: [] }); groups[groups.length - 1].a.push(a); });
    groups.forEach((g, gi) => { flush(Math.max(from, g.p)); out += `<div class="a-msg ai" data-key="ai:${ti}:${gi}">${who(x)}<div class="a-tx">${g.a.map(md).join('')}</div></div>`; });
    flush(x.steps.length);
    return out + late.filter((y) => turnOf(y) === ti).map(spawnCard).join('');
  }).join('');
  // Changes and Failed: only those steps, as one list
  const picked = steps.map((st, j) => [st, j]).filter(([st]) => (rv.mode === 'changes' ? st.change : st.status === 'error'));
  const body = rv.mode === 'all' ? chatAll : run(picked, 'flat', 30, 10) || `<div class="a-empty">${rv.mode === 'changes' ? 'This session changed no files.' : 'Nothing failed.'}</div>`;
  // The rail's actions, stacked: ONE for the state shown, then Resume as…, Export, and the rest behind ⋯. Archived: read
  // only. From another computer: Resume here, or why not. Running here: Follow (Resume moves into ⋯). Else: Resume in
  // the terminal of the setting, with its ▾ to change the terminal.
  const local = !m.archived && !params.device;
  // a Claude Code sub-agent is resumed through its parent: the tool resumes a session, never one of its sub-agents
  const me = read.fam && read.fam.members.find((x) => x.key === `${m.harness}/${m.profile}/${m.id}`), par = me && me.parent && read.fam.members.find((x) => x.key === me.parent);
  const subOnly = !!(me && me.kind === 'subagent' && m.harness === 'claude' && par);
  const primary = subOnly ? `<p class="a-note" data-testid="resume-reason">${icon('spark', true)}<span>Claude Code resumes a session, not one of its sub-agents.</span></p><a class="btn tonal" href="${famHref(par)}" data-testid="resume-parent">${icon('play', true)}Open the parent to resume</a>`
    : m.archived ? (typeof m.resumable === 'string' ? `<p class="a-note" data-testid="resume-reason">${icon('archive', true)}<span>${esc(m.resumable)}</span></p>` : restoreBtn(m, 'btn tonal', 'archive-restore'))
    : live ? `<button class="btn tonal" data-act="follow-end" data-testid="follow-live">${icon('play', true)}Follow</button>`
    : params.device ? (canResume(m.resumable) ? `<button class="btn tonal" data-act="resume-here" data-s="${resumeData(m)}" data-testid="resume-here">${icon('play', true)}Resume here</button>` : `<p class="a-note" title="${esc(m.resumable || '')}" data-testid="resume-reason">${icon('monitor', true)}<span>${esc(reasonShort(m.resumable))}</span></p>`)
    : `<span class="a-split"><button class="btn tonal" data-act="resume" data-profile="${esc(m.profile)}" data-id="${esc(m.id)}" data-cwd="${esc(m.cwd)}" data-testid="resume">${icon('play', true)}Resume in ${termName()}</button>${win || vsCan(m.profile) ? `<button class="btn tonal" data-act="terminal-menu" data-profile="${esc(m.profile)}" data-id="${esc(m.id)}" data-cwd="${esc(m.cwd)}" aria-label="Choose where it opens" title="Choose where it opens" aria-haspopup="menu">${icon('chev', true)}</button>` : ''}</span>`;
  const others = local ? resumeAsTargets(m.profile, m.harness).length : 0;
  const stat = (title, value, cls = '') => `<div class="account-stat"><span>${title}</span><b class="${cls}">${value}</b><span></span></div>`;
  const pkey = m.cwd ? m.project_key || '' : '', isPinned = (S.pins || []).some((p) => p.key === pkey), left = params.device ? null : leftOf(m.profile);
  const state = waits ? `<span class="pill solid" data-testid="session-state">${icon('clock', true)}Waiting for you</span>`
    : live ? `<span class="pill ok a-pill live" data-testid="session-state">${icon('play', true)}Live${rv.follow ? ', following' : ''}</span>`
    : m.archived ? '' : `<span class="pill quiet" data-testid="session-state">${icon('clock', true)}Ended ${esc(low(when(m.last_active_at)))}</span>`;
  const rail = `<aside class="card a-srail" aria-label="About this session" data-testid="session-rail">
      <div class="a-rstate">${state}${m.archived ? `<span class="pill a-pill arch" data-testid="session-archived">${icon('archive', true)}Archived</span>` : ''}${failed.length ? `<span class="pill bad">${icon('alert', true)}${failed.length} failed</span>` : ''}</div>
      <div class="a-racts" data-testid="session-actions">${primary}${others ? `<button class="btn" data-act="resume-as-menu" data-profile="${esc(m.profile)}" data-id="${esc(m.id)}" data-harness="${esc(m.harness)}" aria-haspopup="menu" data-testid="resume-as">${icon('fork', true)}Resume as…</button>` : ''}
        <span class="row">${params.device ? '' : `<button class="btn grow" data-testid="export-md" data-act="export-md" data-profile="${esc(m.profile)}" data-id="${esc(m.id)}">Export as Markdown</button>`}${menuBtn(m, { live, local, tid: 'session-menu' })}</span></div>
      ${params.device ? `<p class="a-note">${icon('monitor', true)}<span>This is the copy read from ${esc(m.device_name || 'another computer')}. Resume here continues it on this computer; the copy there stays as it is.</span></p>` : ''}${local ? limitNote(m, 'session-limit') : ''}
      <div class="groove"></div>
      <dl class="a-facts"><dt>Project</dt><dd class="row">${pkey ? `<a class="td-lnk trunc" href="${href('sessions', { project: pkey })}">${esc(project)}</a>` : `<span class="trunc">${esc(project)}</span>`}${pinOf(pkey, project, isPinned, true, 'session-pin')}</dd>
        ${m.cwd ? `<dt>Folder</dt><dd>${params.device ? `<span class="mono a-pathv">${esc(m.cwd)}</span>` : `<button class="mono a-pathv" data-act="open-folder" data-path="${esc(m.cwd)}" title="Open the folder">${esc(m.cwd)}</button>`}</dd>` : ''}
        <dt>Account</dt><dd class="a-who" data-testid="session-account">${toolIcon(m.harness, 14)}<span>${esc(acctName(m.profile))}${!params.device && acctEmail(m.profile) ? ' · ' + esc(acctEmail(m.profile)) : ''} · ${esc(tool)}</span></dd>
        ${left != null ? `<dt>Limit</dt><dd>${blockMeter({ left, row: true })}</dd>` : ''}
        ${params.device ? `<dt>Computer</dt><dd data-testid="session-from">${cdot(pcs, params.device, m.device_name, 'on')} ${far ? 'running' : 'ran'} on ${esc(m.device_name || 'another computer')}</dd>` : m.continued_from ? `<dt>Computer</dt><dd data-testid="session-from">continued from ${esc(m.continued_from)}</dd>` : ''}
        ${m.model ? `<dt>Model</dt><dd class="mono">${esc(m.model)}</dd>` : ''}
        <dt>Started</dt><dd>${esc(when(m.started_at))} <span class="muted">· ${plural(t.turns.length, 'turn')}</span></dd>
        <dt>Steps</dt><dd>${steps.length.toLocaleString()} <span class="muted">· ${files} changed ${files === 1 ? 'file' : 'files'}, ${failed.length} failed</span></dd>
        <dt>Tags</dt><dd>${tagsHtml(m.tags, 'session', m.profile + '/' + m.id, m.title || 'this session', true, true)}</dd></dl>
      <div class="groove"></div>
      <section class="account-stats" aria-label="Session readouts">${stat('Tokens', fmt(m.tokens) + (ss && ss.cost != null ? `<small> · ${money(ss.cost)} ≈</small>` : ''))}${stat('Read from cache', ss && ss.requests ? Math.round(ss.hit * 100) + '%' : '—')}${stat('First reply p50', ss && ss.p50 != null ? (ss.p50 / 1000).toFixed(1) + ' s' : '—')}${stat('Failed commands', String(failed.length), failed.length ? 'a-neg' : '')}${stat('Files changed', String(files))}</section></aside>`;
  patch(sheet, `<div class="page-body a-sbody" data-tour="session">${detailHead({ back: [pkey ? href('sessions', { project: pkey }) : '#sessions', 'Sessions · ' + project], title: `<span class="trunc">${esc(m.title || 'Untitled session')}</span>`, titleAttrs: `data-testid="session-title" title="${esc(m.title || 'Untitled session')}"`,
      status: `${plural(t.turns.length, 'turn')}, ${steps.length.toLocaleString()} ${steps.length === 1 ? 'step' : 'steps'}, ${files} changed ${files === 1 ? 'file' : 'files'}, ${failed.length} failed.`,
      actions: `<span data-tour="modes">${seg('Show', [['all', 'All'], ['changes', 'Changes'], ['failed', 'Failed']], rv.mode, (v) => `data-act="rv-mode" data-v="${v}" data-testid="mode-${v}"`)}</span>` })}
    <div class="a-sess"><div class="a-sess-main">${read.fam ? famBlock(read.fam, `${m.harness}/${m.profile}/${m.id}`) : ''}<section class="panel-card a-conv" data-testid="conv-panel" data-tour="conversation"><h2 class="b-sr">Conversation</h2>
      <div class="a-chat" id="chat" data-testid="chat" tabindex="0" aria-label="Conversation; scroll to read">${body || (pending || r ? '' : '<div class="a-empty">This session has no messages yet.</div>')}${pending}${waits ? `<div class="a-stopped" data-key="stopped" data-testid="stopped"><span>${icon('clock', true)}Stopped here${r.ts ? ' at ' + hm(r.ts) : ''}, waiting for your answer</span></div>` : ''}<div class="a-toend" id="toend" hidden><button class="btn" data-act="follow-end" data-testid="follow-end">↓ Latest${live ? ' · follow live' : ''}</button></div></div></section>
      ${r ? `<section class="card a-q ${waits ? 'waits' : ''}" aria-label="${waits ? 'Waiting for you' : 'Reply to the session'}" data-testid="session-ask">${waits ? askCard(r) : ''}${replyBar(r)}</section>` : ''}</div>${rail}</div></div>`, hold);
  // a live session opens at its end, following; a redraw keeps the reader's place (patch), or the end while following
  const chat = document.getElementById('chat');
  if (rv.follow) chat.scrollTop = chat.scrollHeight;
  const atEnd = () => chat.scrollHeight - chat.scrollTop - chat.clientHeight < 40;
  const show = () => { document.getElementById('toend').hidden = atEnd(); };
  chat.onscroll = () => { rv.follow = atEnd(); show(); };
  show();
  const box = document.getElementById('reply-text');
  // one line a message: Enter sends it (a pasted text of several lines is refused by the terminal, which says so)
  if (box) box.onkeydown = (e) => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); sendReply(r.run); } };
}
// the session page's pin follows the shelf: pinned or unpinned from anywhere, its button says so
document.addEventListener('hm:pins', () => { if (read && S.route.view === 'session' && S.drawn === location.hash) showSession(); });

// ---------- a session that waits for you, and the reply box (the run's hook and its own terminal) ----------
/** How many of the transcript's prompts are this text. */
const said = (t, text) => t.turns.filter((x) => (x.prompt || '').trim() === text).length;
const termBtn = (r, tid, cls = 'btn sm') => `<button class="${cls}" data-act="show-run" data-run="${esc(r.run)}" title="Bring its terminal to the front" data-testid="${tid}">Terminal</button>`;
/** The request the session's hook holds, in full, pinned under the conversation: for a permission the tool, its
 * whole command or file and the tool's description, then Approve once or Deny (once, never "always"); for a question
 * as Today draws it (askBody in parts.js: one press per option, or a form; Other for one's own words). The terminal
 * prompt stays answerable too,
 * and the first answer wins. */
function askCard(r) {
  const a = r.ask;
  const head = (title) => `<div class="a-askh"><b>${icon('clock', true)}${title}</b><span class="grow"></span>${termBtn(r, 'ask-terminal')}</div>`;
  if (!a) return `<section class="a-ask" data-key="ask:none" data-testid="ask-card" aria-label="Waiting for you">${head('Waiting for you')}<p class="small">${esc(r.reason || 'It waits for an answer in its terminal.')}</p></section>`;
  if (a.kind === 'question') {
    return `<section class="a-ask ask" data-key="ask:${esc(a.id)}" data-testid="ask-card" aria-label="A question for you">${head('Asks you')}${askBody(a, { q: 'a-qtext', opts: 'row-actions a-qopts' })}</section>`;
  }
  return `<section class="a-ask ask" data-key="ask:${esc(a.id)}" data-testid="ask-card" aria-label="A permission request">${head(`Wants to use ${esc(a.tool)}`)}<pre class="ask-what mono" tabindex="0" data-testid="ask-what">${esc(a.what || a.tool)}</pre>${a.input.description ? `<p class="small muted" data-testid="ask-desc">${esc(a.input.description)}</p>` : ''}${/^(Write|Edit|MultiEdit|NotebookEdit)$/.test(a.tool) ? '<p class="small muted" data-testid="ask-change">Only the file is named here; the change itself is shown in the terminal.</p>' : ''}
    <div class="row-actions"><button class="btn tonal" data-act="ask-answer" data-id="${esc(a.id)}" data-behavior="allow" data-testid="ask-allow">Approve once</button><button class="btn" data-act="ask-answer" data-id="${esc(a.id)}" data-behavior="deny" data-testid="ask-deny">Deny</button></div></section>`;
}
/** Send the answer to a request a run's hook holds; Today's "Waiting for you" answers with it too (home.js). */
export async function sendAnswer(id, a, done) {
  const ok = await attempt(() => call('answer', { id, ...a }));
  if (ok === true) toast(done);
  else if (ok === false) toast('That request was answered in the terminal or has expired.');
}
action('ask-answer', (el) => sendAnswer(el.dataset.id, { behavior: el.dataset.behavior }, 'Sent. If the terminal already answered, its answer stands.'));
action('ask-send', (el) => {
  const r = (S.needs || []).find((x) => x.ask && x.ask.id === el.dataset.id);
  if (!r) return toast('That request was answered in the terminal or has expired.');
  const box = el.closest('.ask'), answers = {}, other = {};
  for (const [i, q] of (r.ask.input.questions || []).entries()) {
    const sel = `[data-q="${i}"]`, at = box.matches(sel) ? box : box.querySelector(sel);
    if (!at) continue; // Other… under one question: the buttons answer the rest
    const picked = [...at.querySelectorAll('input.ask-o:checked')].map((x) => x.value), own = (at.querySelector('.ask-own-in') || {}).value?.trim() || '';
    if (!picked.length && !own) return toast(`Choose an answer for "${q.question}", or type your own.`, true);
    answers[q.question] = picked;
    if (own) other[q.question] = own;
  }
  return sendAnswer(r.ask.id, { answers, other }, 'Answer sent.');
});
// Other…: the line for one's own words opens under the buttons, and Enter in it sends
action('ask-other', (el) => {
  const row = el.closest('section, .td-ask1')?.querySelector('.ask-ownrow');
  if (!row) return;
  row.hidden = !row.hidden; askOwn[row.hidden ? 'delete' : 'add'](el.dataset.id); el.setAttribute('aria-expanded', String(!row.hidden));
  if (!row.hidden) row.querySelector('input').focus();
});
// a single choice is an option or one's own words: typing clears the option, picking one clears the words; the
// preview beside the options follows the option in focus or picked
document.addEventListener('input', (e) => { const t = e.target; if (!t.classList?.contains('ask-own-in') || !t.value) return; const f = t.closest('.ask-q'); if (f) for (const r of f.querySelectorAll('input.ask-o[type=radio]:checked')) r.checked = false; });
const showPrev = (t) => { const f = t.closest('.ask-q'), pre = f && f.querySelector('.ask-prev'); if (pre && t.dataset.prev != null) pre.textContent = t.dataset.prev; };
document.addEventListener('change', (e) => { const t = e.target; if (!t.classList?.contains('ask-o')) return; showPrev(t); if (t.type === 'radio') { const own = t.closest('.ask-q')?.querySelector('.ask-own-in'); if (own) own.value = ''; } });
document.addEventListener('focusin', (e) => { if (e.target.classList?.contains('ask-o')) showPrev(e.target); });
document.addEventListener('keydown', (e) => { const t = e.target; if (e.key !== 'Enter' || !t.classList?.contains('ask-own-in') || !t.closest('.ask-ownrow')) return; e.preventDefault(); t.closest('.ask-ownrow').querySelector('[data-act=ask-send]').click(); });
/** Under the conversation of a session hrm run started: a line to type into it, Stop (Ctrl+C) and its terminal. Only
 * a run that owns its terminal (the own_terminal setting, when it started) takes them; else the box says why. */
function replyBar(r) {
  const on = r.terminal, dis = on ? '' : 'disabled';
  // only while a turn runs or a prompt waits: at the idle prompt Ctrl+C exits Codex, and asks Claude Code to exit
  const busy = r.state === 'working' || r.state === 'waiting';
  const stopAttr = on && busy ? 'title="Press Ctrl+C in the session"' : `disabled title="${on ? 'Nothing to stop: the session is at its prompt' : 'Needs Harness Manager’s own terminal'}"`;
  // a line typed while a request waits lands in the tool's own dialog, where Enter picks its highlighted "Yes"
  const sendAttr = !on ? 'disabled' : r.state === 'waiting' ? 'disabled title="Answer the request above or in the terminal first"' : '';
  return `<div class="a-reply" data-key="reply" data-testid="reply-bar"><div class="a-reply-row">
      <textarea id="reply-text" rows="2" aria-label="Reply to the session" placeholder="${on ? 'Reply to the session · Enter sends one line' : 'Replies need Harness Manager’s own terminal'}" ${dis} data-testid="reply-text"></textarea>
      <div class="a-reply-acts"><button class="btn" data-act="reply-send" data-run="${esc(r.run)}" ${sendAttr} data-testid="reply-send">Send</button><button class="btn" data-act="reply-stop" data-run="${esc(r.run)}" ${stopAttr} data-testid="reply-stop">Stop</button>${termBtn(r, 'reply-terminal', 'btn')}</div></div>
    ${on ? '' : `<p class="a-reply-off small muted" data-testid="reply-off">Replies need Harness Manager’s own terminal; this session started without it.${S.state && S.state.settings.own_terminal ? ' It is on for the next start.' : ' <button class="btn sm" data-act="own-terminal-on" data-testid="own-terminal-on">Turn it on for the next start</button>'}</p>`}</div>`;
}
let sending = false; // a line on its way: a second Enter does not send it twice
async function sendReply(run) {
  if (sending) return;
  const box = document.getElementById('reply-text'), text = box ? box.value.trim() : '';
  if (!text) return;
  // Enter in the box bypasses the disabled Send: the same rule as the button
  if ((S.needs || []).some((x) => x.run === run && x.state === 'waiting')) return toast('Answer the request above or in the terminal first.', true);
  const key = rv.sessionKey;
  sending = true;
  try { if ((await attempt(() => call('reply', { run, text }))) !== true) return; } finally { sending = false; }
  if (box.value.trim() === text) box.value = ''; // what was typed meanwhile stays
  if (rv.sessionKey !== key) return; // the reader opened another session
  clearNotice(); // an earlier refusal (several lines) is answered
  rv.pending.push({ key: rv.sessionKey, text, n: read ? said(read.t, text) : 0 });
  rv.follow = true;
  showSession();
}
action('reply-send', (el) => sendReply(el.dataset.run));
action('reply-stop', (el) => attempt(() => call('stop', { run: el.dataset.run }), 'Ctrl+C sent to the session.'));
action('own-terminal-on', () => mutate(() => call('settings_set', { key: 'own_terminal', value: true }), 'Harness Manager’s own terminal is on from the next start.'));
// the Overview's line, a row's "needs you" and the message's Show: the session's page at its request; the run's
// console when it has not said which session it is yet
action('open-run', async (el) => {
  const r = (S.needs || []).find((x) => x.run === el.dataset.run);
  if (!r) return toast('That session has ended.');
  if (!r.session_id) { const ok = await attempt(() => call('show_window', { pid: r.pid, hwnd: r.hwnd })); if (ok === false) toast('That session is in another window; switch to it from the taskbar.'); return; }
  rv.follow = true;
  const p = S.route.params;
  if (S.route.view === 'session' && p.profile === r.profile && p.id === r.session_id && !p.device) showSession(); else go('session', { profile: r.profile, id: r.session_id });
});

// an open session redraws while its tool writes to it: the log file's size and time are checked every 2 s.
// One watch at a time: the session on its page, or the one in the Sessions pane (`alive` says whether it is still shown)
let liveTimer;
// `since`: when what is shown began to be read; the file written after that is read again at the first look
function watchFile(m, alive, changed, since) {
  clearInterval(liveTimer);
  if (!m.open || !m.source_path) return;
  let seen = null;
  // the stamp of what was just read, at once: a change in the first 2 s is a change too (a reply's prompt)
  call('file_stamp', { path: m.source_path }).then((s) => { if (seen === null) seen = s && s[1] >= since ? '' : JSON.stringify(s); }).catch(() => {});
  liveTimer = setInterval(async () => {
    if (!alive()) return clearInterval(liveTimer);
    if (document.visibilityState !== 'visible') return; // minimized: nothing is looked at
    let stamp;
    try { stamp = JSON.stringify(await call('file_stamp', { path: m.source_path })); } catch { return; }
    if (seen === null) { seen = stamp; return; }
    // hidden in the tray, the change is not drawn; it is still a change at the first look once the window shows
    if (stamp === seen || document.getElementById('dialog-root').innerHTML || !(await shown())) return;
    seen = stamp;
    changed();
  }, 2000);
}
export function watchLive(m, remote, since) {
  const hash = location.hash;
  const alive = () => S.route.view === 'session' && location.hash === hash;
  paneWatch = '';
  if (!remote) return watchFile(m, alive, () => render(true), since);
  clearInterval(liveTimer);
  if (!m.open_elsewhere) return;
  let reading = false;
  const timer = setInterval(async () => {
    if (!alive()) return clearInterval(timer);
    if (reading || document.visibilityState !== 'visible' || document.getElementById('dialog-root').innerHTML) return;
    reading = true;
    try { if (await shown() && alive()) await render(true); } finally { reading = false; }
  }, 5000);
  liveTimer = timer;
}
action('follow-end', () => {
  rv.follow = true;
  const chat = document.getElementById('chat');
  if (chat) chat.scrollTop = chat.scrollHeight;
});
/** The turns before the last ones come without their replies and output (Transcript::brief), since an open session is
 * read again at every change: asked for once the reader wants them, and with every read from then on. */
async function wholeTurns() {
  if (rv.whole || !read || !read.t || read.t.turns.length <= TURNS) return true;
  const key = rv.sessionKey, t = await attempt(() => call('transcript', { profile: read.params.profile, id: read.params.id, device: read.params.device }));
  if (!t || rv.sessionKey !== key || !read) return false;
  rv.whole = true; read.t = t; S.cache.transcript = t;
  return true;
}
action('earlier-turns', async () => {
  if (!(await wholeTurns())) return;
  // the reader keeps the place they are at: what is added goes above it
  const chat = document.getElementById('chat'); if (!chat) return;
  const below = chat.scrollHeight - chat.scrollTop;
  rv.from = 0; rv.follow = false; showSession();
  chat.scrollTop = chat.scrollHeight - below;
});
action('more-steps', (el) => { rv.more.add(el.dataset.run); showSession(); });
action('step-open', (el) => { const k = /^\d+$/.test(el.dataset.k) ? +el.dataset.k : el.dataset.k; if (rv.open.has(k)) rv.open.delete(k); else rv.open.add(k); showSession(); });
action('rv-mode', async (el) => { const v = el.dataset.v; if (v !== 'all' && !(await wholeTurns())) return; rv.mode = v; showSession(); });
const terminals = () => [
  { label: 'Open sessions in Windows Terminal', run: () => setTerminal('wt') },
  { label: 'Open sessions in a console window', run: () => setTerminal('console') },
];
action('terminal-menu', (el) => { const code = codeItems(el.dataset), win = !S.state || !S.state.os || S.state.os === 'windows'; openMenu(el, [...code, ...(code.length && win ? [{ sep: true }] : []), ...(win ? terminals() : [])]); });
const setTerminal = (v) => mutate(() => call('settings_set', { key: 'terminal', value: v }), 'Saved');
// ⋯: the log file's folder; for a session running here also Resume (the head's primary is Follow live) and the terminal.
// In the Sessions pane, whose Resume has no ▾ beside it, the terminal is chosen here for every session (`terms`).
// A session of this computer can also be resumed as another account of its tool (`as`)
action('session-menu', (el) => { const d = el.dataset, win = !S.state || !S.state.os || S.state.os === 'windows', as = d.as ? resumeAsItems(d) : [];
  // (Claude Code resumes a session, not one of its sub-agents)
  const code = d.as && !/[\\/]subagents[\\/]agent-/.test(d.path) ? codeItems(d) : []; openMenu(el, [
  ...code,
  ...(d.resume ? [{ label: 'Resume in ' + termName(), run: () => attempt(() => call('resume', { profile: d.profile, id: d.id, cwd: d.cwd }), 'Resumed in a new terminal') }] : []),
  ...(as.length ? [{ head: 'Resume with another account' }, ...as, { sep: true }] : []),
  ...(d.export ? [{ label: 'Export as Markdown', testid: d.export, run: () => exportMd(d) }] : []),
  ...(d.rename ? [{ label: 'Rename…', testid: 'menu-rename', run: () => renameSession(d) }] : []),
  ...(d.tell ? [{ label: 'Tell…', testid: 'menu-tell', run: () => tellSession(d.device ? `${d.device}/${d.skey}` : d.skey, d.title, d.harness) }] : []),
  ...(d.fam ? [{ label: 'Family status', testid: 'menu-family', run: () => familyStatus(d.skey) }] : []),
  { label: 'Tags…', testid: 'menu-tags', run: () => editTags({ kind: 'session', key: d.profile + '/' + d.id, name: d.title || 'this session', tags: d.tags }) },
  { label: 'Move under a session…', testid: 'menu-move-under', run: () => moveUnder(d) },
  ...(d.linked ? [{ label: 'Detach from its parent', testid: 'menu-detach', run: () => mutate(() => call('session_link_clear', { child: d.skey }), 'Detached. It stands on its own.') }] : []),
  ...((d.resume || d.terms) && win ? terminals() : []),
  // the log of another computer's session is there, and a path from there is not opened here
  ...(d.device && d.terms ? [] : [{ label: 'Open the log file folder', run: () => call('open_folder', { path: d.path.replace(/[\\/][^\\/]*$/, '') }) }]),
]); });
/** Rename a session in its tool's own record, so the tool's resume list shows the name too. Enter saves. */
function renameSession(d) {
  openDialog(`${dlgHead('Rename session')}<div class="form-field"><label for="rn-in">Name</label><input id="rn-in" maxlength="200" value="${esc(d.title)}" data-testid="rn-in"></div><span class="muted">${esc(TOOL[d.harness] || d.harness)} shows this name too.</span>
    <div class="modal-foot"><span class="acts"><button class="btn" data-act="dialog-close">Cancel</button><button class="btn primary" id="rn-ok" data-testid="rn-ok">Rename</button></span></div>`, { size: 'sm', label: 'Rename session' });
  const input = document.getElementById('rn-in');
  const ok = async () => { if (await attempt(() => call('session_rename', { profile: d.profile, id: d.id, name: input.value }), 'Renamed')) { closeDialog(); changed(); } };
  document.getElementById('rn-ok').onclick = ok;
  input.onkeydown = (e) => { if (e.key === 'Enter') ok(); };
  input.select();
}
/** Tell a session something (`to`: <tool>/<account>/<id>, with <computer>/ in front for another computer). It is
 * marked as coming through Harness Manager, so it can never approve a permission. Ctrl+Enter sends. */
export function tellSession(to, title, harness) {
  const how = harness === 'claude' ? 'Claude Code takes it at its next step, or wakes with it if it waits.' : harness === 'codex' ? 'Codex takes it when its turn ends, or starts a turn with it if it waits at its prompt.'
    : harness === 'copilot' ? 'GitHub Copilot takes it by the end of its turn, or at its next turn if it waits at its prompt.'
    : harness === 'grok' ? 'Grok takes it at its next step. On Windows a session that waits at an empty prompt starts a turn with it.' : `${TOOL[harness] || harness} takes it by the end of its turn, or starts a turn with it if it waits.`;
  openDialog(`${dlgHead('Tell a session')}<p class="small">To <b>${esc(title || 'this session')}</b>. ${esc(how)} It reads as a message through Harness Manager, so it cannot approve anything.</p>
    <div class="form-field"><label for="tl-in">Message</label><textarea id="tl-in" rows="4" maxlength="8000" data-testid="tl-in"></textarea></div>
    <div class="modal-foot"><span class="acts"><button class="btn" data-act="dialog-close">Cancel</button><button class="btn primary" id="tl-ok" data-testid="tl-ok">Send</button></span></div>`, { size: 'sm', label: 'Tell a session' });
  const input = document.getElementById('tl-in');
  const send = document.getElementById('tl-ok');
  const ok = async () => {
    if (send.disabled) return;
    send.disabled = true;
    const m = await attempt(() => call('session_tell', { to, text: input.value }));
    send.disabled = false;
    if (!m) return;
    if (m.state === 'failed') return toast(`Not sent: ${m.note}`, true); // the dialog stays, with what was typed
    if (send.isConnected) closeDialog();
    toast(`${m.state === 'delivered' ? 'Delivered' : 'Queued'}${m.note ? `. ${m.note}` : ''}`);
  };
  send.onclick = ok;
  input.onkeydown = (e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) ok(); };
  input.focus();
}
const STATE_WORDS = { working: 'Working', waiting: 'Waiting for you', done: 'Done', open: 'Open', closed: 'Closed' };
/** How a session's family is doing: each member with its state, last report and last words, and the messages of the
 * last day to and from the session. Each member can be told something from here. */
export async function familyStatus(key) {
  const r = await attempt(() => call('family_status', { key }));
  if (!r) return;
  const row = (m) => `<div class="fs-row" style="padding-left:${8 + 16 * (m.depth || 0)}px" data-testid="fs-row" data-key="${esc(m.key)}">
    <div class="row">${toolIcon(m.tool, 14)}<b class="trunc grow">${esc(m.title || 'Untitled session')}${m.you ? ' <span class="muted">(this one)</span>' : ''}</b>
      <span class="pill" data-testid="fs-state">${esc(STATE_WORDS[m.state] || m.state)}</span>${m.plan ? '<span class="pill" title="In plan mode Claude Code runs none of Harness Manager\'s tools: this session takes a message, but cannot answer or report until it leaves plan mode">Plan mode</span>' : ''}${m.unread ? `<span class="pill" title="Messages it has not taken yet">${m.unread} unread</span>` : ''}
      ${m.tellable ? `<button class="btn sm" data-act="fs-tell" data-to="${esc(m.here ? m.key : `${m.computer}/${m.key}`)}" data-title="${esc(m.title || '')}" data-harness="${esc(m.tool)}" data-testid="fs-tell">Tell…</button>` : ''}</div>
    <div class="muted small">${esc(acctName(m.account))}${m.here ? '' : ` · on ${esc(m.computer)}`}${m.last_active ? ` · ${esc(when(m.last_active))}` : ''}${m.reason ? ` · ${esc(m.reason)}` : ''}</div>
    ${m.report && m.report.status ? `<div class="small" data-testid="fs-report">Reported: ${esc(m.report.status)}${m.report.milestone ? ` (${esc(m.report.milestone)})` : ''}</div>` : ''}
    ${m.asked ? `<div class="small trunc" title="${esc(m.asked)}">Asked: ${esc(m.asked)}</div>` : ''}${m.answered ? `<div class="small trunc" title="${esc(m.answered)}">Answered: ${esc(m.answered)}</div>` : ''}</div>`;
  const title = (k) => (r.family.members.find((m) => m.key === k) || {}).title || k;
  const mail = (m) => `<div class="small" data-testid="fs-mail"><span class="pill">${esc(m.state === 'acked' ? 'answered' : m.state)}</span> to ${esc(title(m.to))} from ${esc(m.from ? title(m.from) : 'you')}: ${esc(m.text.slice(0, 160))}${m.route ? ` <span class="muted">(${esc(m.route)})</span>` : ''}</div>`;
  openDialog(`${dlgHead('Family status')}<div class="a-mlist" data-testid="fs-list">${r.family.members.map(row).join('')}</div>
    ${r.mail.length ? `<h3 class="small">Messages in the last day</h3>${r.mail.map(mail).join('')}` : ''}
    <div class="modal-foot"><span class="acts"><button class="btn" data-act="dialog-close">Close</button></span></div>`, { label: 'Family status' });
}
action('fs-tell', (el) => { const d = el.dataset; closeDialog(); tellSession(d.to, d.title, d.harness); });
/** Move a session under the one that started it, by hand: the sessions of its project first, those that ran when it
 * started at the top, then a search over every session. A link set here is the reader's, and no guess replaces it. */
async function moveUnder(d) {
  const r = await call('sessions', { filter: { project: d.pkey || null, per: 60, page: 0, subagents: 'flat' }, group: 'date', scope: 'all' }).catch(() => null);
  const all = ((r && r.groups) || []).flatMap((g) => g.sessions).filter((x) => skey(x) !== d.skey);
  const list = (q) => all.filter((x) => !q || (x.title || '').toLowerCase().includes(q)).slice(0, 12);
  const opt = (x) => `<label class="a-mopt"><input type="radio" name="mv" value="${esc(skey(x))}"> ${toolIcon(x.harness, 14)}<span class="grow"><b class="trunc">${esc(x.title || 'Untitled session')}</b><span class="muted small"> ${esc(acctName(x.profile))} · ${esc(when(x.started_at || x.last_active_at))}${x.open ? ' · running' : ''}</span></span></label>`;
  openDialog(`${dlgHead('Move under a session')}<p class="small">Pick the session that started <b>${esc(d.title || 'this session')}</b>. It then shows under it, marked as linked by you.</p>
    <div class="form-field"><input id="mv-q" type="search" placeholder="Search these sessions" aria-label="Search the sessions" data-testid="mv-q"></div>
    <div class="a-mlist" id="mv-list" data-testid="mv-list">${list('').map(opt).join('') || '<span class="muted">No other session in its project.</span>'}</div>
    <div class="modal-foot"><span class="acts"><button class="btn" data-act="dialog-close">Cancel</button><button class="btn primary" id="mv-ok" data-testid="mv-ok">Move under it</button></span></div>`, { size: 'sm', label: 'Move under a session' });
  const box = document.getElementById('mv-list');
  document.getElementById('mv-q').addEventListener('input', (e) => { box.innerHTML = list(e.target.value.trim().toLowerCase()).map(opt).join('') || '<span class="muted">No session matches.</span>'; });
  document.getElementById('mv-ok').onclick = async () => {
    const v = box.querySelector('input:checked');
    if (!v) return toast('Pick the session that started it.', true);
    if (await attempt(() => call('session_link_set', { child: d.skey, parent: v.value }), 'Moved under it.')) { closeDialog(); changed(); }
  };
}
// (the inspector's menu item carries the title of the session it shows; the session's page has its transcript)
/** A title as a file name in any script: only what no file name may hold goes. */
export const fileName = (t) => [...(t || '').replace(/[<>:"/\\|?*\u0000-\u001f]+/g, '').trim()].slice(0, 60).join('').replace(/[. ]+$/, '') || 'session';
async function exportMd(d) {
  const path = await saveFile(`${fileName(d.title || (S.cache.transcript && S.cache.transcript.meta.title))}.md`);
  if (path) attempt(() => call('export_markdown', { profile: d.profile, id: d.id, path }), 'Exported');
}
action('export-md', (el) => exportMd(el.dataset));

// ---------- restore from the archive ----------

// The archived session's one action: back in its tool, then resumed in a terminal.
function restoreBtn(s, cls, testid) {
  return `<button class="${cls}" data-act="archive-restore" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}" title="Put it back where its tool keeps it, then resume it in ${esc(termName())}" data-testid="${testid}">Restore</button>`;
}

// its own folder first; when that one is gone, the owner picks where it opens
action('archive-restore', async (el) => {
  const a = { profile: el.dataset.profile, id: el.dataset.id, resume: true };
  const ok = 'Restored, and resumed in a new terminal';
  const r = await call('archive_restore', a).then(() => true, (e) => String(e).replace(/^Error: /, ''));
  if (r === true) { toast(ok); await changed(); return; }
  if (!/choose a folder/.test(r)) { await mutate(() => Promise.reject(new Error(r))); return; }
  const cwd = await pickFolder();
  if (cwd) await mutate(() => call('archive_restore', { ...a, cwd }), ok);
});
