// The parts every page shares (1.10), written once: the page head, the page names, the segmented choice, the pill,
// and the one rule for an account that needs attention. Nothing here reads the backend or the app's state, so every
// module (core.js too) can import it. Markup arguments are markup: esc() what you interpolate into them.

import { esc, icon } from './lib.js';

/** Every view's stable name: the head's title, the lit item in the sidebar and the window's title. A detail view
 * (an account, a session, an MCP server being edited) carries the name of the page it belongs to. */
export const PAGE = {
  home: 'Today', sessions: 'Sessions', session: 'Sessions', projects: 'Projects', project: 'Projects', pinned: 'Projects', accounts: 'Accounts', account: 'Accounts', usage: 'Usage',
  library: 'Library', computers: 'Computers', mcp: 'MCP servers', 'mcp-edit': 'MCP servers', skills: 'Skills', prompts: 'System prompts',
  routing: 'Connections', apps: 'Apps', cli: 'CLI reference', settings: 'Settings',
};

/** The Daybook rail has six destinations; every view belongs to one, which is the item lit while the view shows.
 * Computers has no item: it is reached from the computer switcher in the top bar, which is marked instead. */
export const RAIL = {
  home: 'home', sessions: 'sessions', session: 'sessions', projects: 'projects', project: 'projects', pinned: 'projects', accounts: 'accounts', account: 'accounts', usage: 'usage',
  library: 'library', mcp: 'library', 'mcp-edit': 'library', skills: 'library', prompts: 'library', routing: 'library', apps: 'library',
  settings: 'settings', cli: 'settings', computers: '',
};

/** Library's tabs, in the order they are drawn: [tab (the address's ?tab=), the view that draws it, its icon in lib.js]. */
export const LIBRARY = [['mcp', 'mcp', 'plug'], ['skills', 'skills', 'spark'], ['prompts', 'prompts', 'chat'], ['apps', 'apps', 'box'], ['routes', 'routing', 'key']];

const head = (lead, title, titleAttrs, status, statusCls, actions) => `<header class="page-head" data-testid="page-head">${lead ? `<div class="lead">${lead}</div>` : ''}<div class="grow"><h1 class="title" ${titleAttrs}>${title}</h1>${status ? `<div class="status ${statusCls}" data-testid="page-status">${status}</div>` : ''}</div>${actions ? `<div class="actions">${actions}</div>` : ''}</header>`;

/** The head of a page: its stable name (20 px), ONE status sentence under it (cut with … when the window is narrow),
 * its actions at the right. `view` is the page's id in PAGE ('accounts'); `status` is a plain sentence that reports
 * state ("8 accounts on 4 tools; 2 need attention."), or the plain fact when there is nothing to report ("No session
 * is running."), never a slogan; `actions` are the page's buttons (`.btn`, one `.btn.primary` at most). Both are markup. */
export const pageHead = (view, status, actions = '') => head('', esc(PAGE[view]), 'data-testid="page-title"', status, 'trunc', actions);

/** The head of a Library tab (Daybook): ONE head for the five tabs, "Library" with the open tab's status sentence under
 * it and that tab's actions at the right, then the tabs themselves. `view` is the page module that draws the tab ('mcp',
 * 'skills', 'prompts', 'apps', 'routing'); a tab is a link (#library?tab=…), so Back and the keyboard work on it. */
export const libHead = (view, status, actions = '') => `${head('', 'Library', 'data-testid="page-title"', status, 'trunc', actions)}<nav class="seg lib-tabs" aria-label="Library sections" data-testid="lib-tabs">${LIBRARY.map(([t, v, ic]) => `<a href="#library?tab=${t}" class="${v === view ? 'on' : ''}" ${v === view ? 'aria-current="page"' : ''} data-testid="lib-tab-${t}">${icon(ic, true)}${esc(PAGE[v])}</a>`).join('')}</nav>`;

/** The head of a page reached from another (Computers, the CLI reference, from Settings): a breadcrumb line over the
 * page's name. `crumb` is [href, label] of the page it is reached from; `here` what this page is called there. */
export const crumbHead = (view, crumb, here, status, actions = '') => `<header class="page-head" data-testid="page-head"><div class="grow"><nav class="crumb" aria-label="Where this page is" data-testid="crumb"><a href="${esc(crumb[0])}">${esc(crumb[1])}</a>${icon('right', true)}<span>${esc(here)}</span></nav><h1 class="title" data-testid="page-title">${esc(PAGE[view])}</h1>${status ? `<div class="status trunc" data-testid="page-status">${status}</div>` : ''}</div>${actions ? `<div class="actions">${actions}</div>` : ''}</header>`;

/** The head of a detail page: the "← Back" line, then the item's own name with its facts and actions.
 * `back` is [href, label] ("← label"); `title` is markup (an icon, a rename box); `titleAttrs` goes on the h1 (its
 * testid); `status` is the item's line of facts (it may wrap); `lead` is what stands before the name (an avatar). */
export const detailHead = ({ back, title, titleAttrs = '', status = '', actions = '', lead = '' }) => `<a class="filter-chip back-chip" href="${esc(back[0])}">← ${esc(back[1])}</a>${head(lead, title, titleAttrs, status, '', actions)}`;

/** A segmented choice, as the drawings draw it. `opts` is [[value, label]…], `cur` the chosen value, and `attrs(value)`
 * the attributes of each button (its data-act and data): seg('Text size', [['compact', 'Compact']…], cur, (v) => `data-act="set-now" data-key="text_size" data-v="${v}"`, 'st-textsize') */
export const seg = (label, opts, cur, attrs, testid = '') => `<div class="seg" role="group" aria-label="${esc(label)}" ${testid ? `data-testid="${esc(testid)}"` : ''}>${opts.map(([v, l]) => `<button type="button" class="${String(v) === String(cur) ? 'on' : ''}" aria-pressed="${String(v) === String(cur)}" ${attrs(v)}>${esc(l)}</button>`).join('')}</div>`;

/** A pill: a short state with its tone ('ok' healthy or selected, 'warn' pressure, 'bad' exhausted or failed, 'quiet', or '' neutral). `html` is markup. */
export const pill = (html, tone = '') => `<span class="pill ${tone}">${html}</span>`;

/** The small ▲ that goes with a count of things to act on (the Accounts badge in the sidebar). */
export const alertIcon = '<svg width="11" height="11" viewBox="0 0 12 12" aria-hidden="true"><path d="M6 1l5.2 9.5H.8z" fill="currentColor"/></svg>';

/** An account to act on: a subscription whose login expired or was never made, or a limit used up until its reset.
 * `p` is a profile of the state (an account view's `.p`). The sidebar's badge and the Accounts status count with it. */
export const needsAttention = (p, now = Date.now()) => (p.kind === 'subscription' && (!!p.identity.needs_login || !p.identity.logged_in))
  || ((p.quota && p.quota.tiers) || []).some((t) => t.resets_at > now && Math.round(t.used) >= 100);

/** "1 account", "3 accounts"; a third argument gives an irregular plural ("1 session is", "2 sessions are"). */
export const plural = (n, one, many = one + 's') => `${n.toLocaleString()} ${n === 1 ? one : many}`;

/** A tool's question (Claude Code's AskUserQuestion: `questions`, each with a `header`, `options` of `label`,
 * `description` and an optional `preview`, and `multiSelect`), drawn one way for Today and a session's page. One
 * question with one choice and no previews: each option a button that answers at one press, and Other… opens a line
 * for the person's own words. Anything else: a form, a question to a fieldset (radios, or checkboxes for a choice of
 * many), the preview of the option in focus beside its options, and a line of one's own words under each, as the
 * tool's own prompt always offers "Other". `c`: the caller's classes (`q` the question, `opts` the row of buttons,
 * `form` the form) and `extra`, markup after the buttons (Today's Read the session first). */
export const askOwn = new Set(); // the requests whose line for one's own words is open: a redraw leaves it open
export function askBody(a, c = {}) {
  const qs = a.input.questions || [], id = esc(a.id), hdr = (q) => (q.header ? `<span class="ask-hdr" data-testid="ask-header">${esc(q.header)}</span> ` : '');
  const own = (i, q) => `<label class="ask-own"><span class="ask-own-l">${q.multiSelect ? 'Also, in your words' : 'Other'}</span><input type="text" class="ask-own-in" maxlength="2000" placeholder="Type your own answer" aria-label="Your own answer to: ${esc(q.question)}" data-testid="ask-other"></label>`;
  const q0 = qs[0];
  if (qs.length === 1 && !q0.multiSelect && (q0.options || []).length && !q0.options.some((o) => o.preview)) {
    return `<p class="${c.q || ''}" data-testid="ask-question">${hdr(q0)}${esc(q0.question)}</p><div class="${c.opts || ''}">${q0.options.map((o) => `<button type="button" class="btn" data-act="home-answer" data-id="${id}" data-v="${esc(o.label)}" ${o.description ? `title="${esc(o.description)}"` : ''} data-testid="ask-opt">${esc(o.label)}</button>`).join('')}<button type="button" class="btn quiet" data-act="ask-other" data-id="${id}" aria-expanded="${askOwn.has(a.id)}" title="Answer in your own words" data-testid="ask-other-open">Other…</button>${c.extra || ''}</div>
      <div class="ask ask-ownrow" data-q="0" ${askOwn.has(a.id) ? '' : 'hidden'}>${own(0, q0)}<button type="button" class="btn tonal" data-act="ask-send" data-id="${id}" data-testid="ask-send">Send</button></div>`;
  }
  const prev = (q, i) => { const first = (q.options || []).find((o) => o.preview); return first ? `<pre class="ask-prev mono" data-q="${i}" tabindex="0" aria-live="polite" data-testid="ask-preview">${esc(first.preview)}</pre>` : ''; };
  return `<div class="ask ${c.form || ''}">${qs.map((q, i) => `<fieldset class="ask-q ${(q.options || []).some((o) => o.preview) ? 'has-prev' : ''}" data-q="${i}"><legend>${hdr(q)}${esc(q.question)}</legend><div class="ask-ch">${(q.options || []).map((o) => `<label class="chk"><input type="${q.multiSelect ? 'checkbox' : 'radio'}" class="ask-o" name="ask-${id}-${i}" value="${esc(o.label)}" ${o.preview ? `data-prev="${esc(o.preview)}"` : ''}> <span><b>${esc(o.label)}</b>${o.description ? ` <span class="muted">${esc(o.description)}</span>` : ''}</span></label>`).join('')}${own(i, q)}</div>${prev(q, i)}</fieldset>`).join('')}
    <div class="${c.opts || ''}"><button type="button" class="btn tonal" data-act="ask-send" data-id="${id}" data-testid="ask-send">Send answer</button>${c.extra || ''}</div></div>`;
}
