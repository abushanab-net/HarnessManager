// Settings, as the Daybook draws it (design/variations/daybook, the "settings" screen): the head, then two
// columns: a list of the sections, each with its mark and how many settings it holds, with "Search settings" on top,
// and the chosen section alone as a card ("N settings") of rows: a label with its ⓘ (what the help line leaves out, and the default), a one-line help, the control at the
// right. The chosen section is in the address (#settings?tab=backups), so Back and a link to a section work. Typing
// in the search shows the rows of every section whose label or help has the words. Choices save at once; typed fields
// have a button beside them. Computers is a page of its own (computers-page.js, which draws its rows with the parts
// exported here). Harness Manager's own update lives here.

import { S, call, view, go, toast, attempt, mutate, changed, openDialog, closeDialog, dialogOpen, dlgHead, confirmDialog, action, render, pickFolder, saveFile, pickFile, loadState, patch, keyStore, acctName, asSaved, saveInList } from './core.js';
import { esc, when, icon, kb } from './lib.js';
import { computersStatus, ringShowDialog } from './computers.js';
import { pageHead, seg, plural } from './parts.js';

// ---------- the parts ----------
/** An ⓘ that explains a setting on hover or keyboard focus. */
export const info = (id, html) => `<span class="b-tip"><button type="button" class="icon-btn" aria-label="About this setting" aria-describedby="tip-${esc(id)}" data-testid="tip-${esc(id)}">i</button><span role="tooltip" id="tip-${esc(id)}">${html}</span></span>`;
const line = (key, title, tip, text, ctl, cls = '') => `<div class="srow ${cls}" data-key="${key}"><div class="what"><div class="row"><b>${title}</b>${tip || ''}</div><p>${text}</p></div><div class="ctl">${ctl}</div></div>`;
/** A row: the label with its ⓘ, the one-line help, the control at the right. */
export const row = (key, title, tip, text, ctl) => line('setting-' + key, title, tip, text, ctl);
/** A row that is not a setting (the list of backups, the archive): drawn and searched like one, not counted as one. */
const block = (key, title, text, ctl) => line('block-' + key, title, '', text, ctl);
/** A switch that says On or Off, saved as soon as it is flipped; `label` is what a screen reader calls it. */
export const toggle = (key, on, label, testid, act = 'set-now', extra = '') => `<label class="sw" title="${esc(label)}"><input type="checkbox" role="switch" aria-label="${esc(label)}" data-act="${act}" ${key ? `data-key="${key}"` : ''} ${on ? 'checked' : ''} data-testid="${testid}" ${extra}><i></i><b></b></label>`;
/** A choice that saves as soon as it is made. */
const pick = (key, cur, opts, testid) => seg(key.replaceAll('_', ' '), opts, cur, (v) => `data-act="set-now" data-key="${key}" data-v="${v}"`, testid);
const field = (id, label, extra = '') => `<input id="${id}" aria-label="${esc(label)}" ${extra}>`;
const pathv = (v, none, testid = '') => `<span class="pathv ${v ? 'mono' : 'is-none'} trunc" title="${esc(v || '')}" ${testid ? `data-testid="${testid}"` : ''}>${esc(v || none)}</span>`;
/** Each section's mark in the list. */
const MARK = { appearance: 'brush', window: 'monitor', sessions: 'chat', updates: 'refresh', limits: 'usage', connections: 'plug', log: 'list', maintenance: 'box', backups: 'shield', archive: 'archive' };
const btn = (label, act, extra = '') => `<button class="btn sm" data-act="${act}" ${extra}>${label}</button>`;
const stamp = (t) => new Date(t).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });

// ---------- the sections: [id, name, rows] ----------
function sections(st, b, ar, path) {
  const s = st.settings;
  // the sign-in entry and the choice of terminal are Windows things; macOS opens Terminal
  const win = !st.os || st.os === 'windows';
  return [
    ['appearance', 'Appearance',
      row('brand', 'Theme', info('brand', '<b>Harness (the default):</b> a pale ground with soft shadows and one violet accent, Onest.<br><b>VektraGrid:</b> ivory and deep green, Garamond headings; deep teal leads, plum marks the router, sand gold is the warning.<br>Light and dark follow the choice below.'), 'The look of this window.', pick('brand', s.brand || 'hm', [['hm', 'Harness'], ['vg', 'VektraGrid']], 'st-brand'))
      + row('theme', 'Light and dark', info('theme', '<b>System (the default):</b> follows the light or dark setting of Windows or macOS.<br><b>Light</b> or <b>Dark</b>: always that.'), 'Follow the system, or keep one.', pick('theme', s.theme, [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']], 'st-theme'))
      + row('quota', 'Limits shown as', info('quota', '<b>Left (the default):</b> how much of each limit you still have, as the tools show it.<br><b>Used:</b> how much has gone.'), 'Applies to every limit meter.', pick('quota_display', s.quota_display, [['left', 'Left'], ['used', 'Used']], 'st-quota'))
      + row('motion', 'Animations', info('motion', 'The small movements of the window: a dialog or a message sliding into place, a control easing between its states, a number that flashes when it changes. Off, or with reduced motion in Windows or macOS, nothing moves; no state is said by movement alone.<br><b>Default: on.</b>'), "Off, or the system's reduced motion, keeps everything still.", toggle('moving_routes', s.moving_routes, 'Animate the window', 'st-motion'))
      + row('textsize', 'Text size', info('textsize', '<b>Compact:</b> everything a little smaller, for more on one screen.<br><b>Comfortable (the default):</b> body text at 13 px, nothing under 12 px.<br><b>Large:</b> everything a little larger.'), 'Applies to every page.', pick('text_size', s.text_size || 'comfortable', [['compact', 'Compact'], ['comfortable', 'Comfortable'], ['large', 'Large']], 'st-textsize'))],
    ['window', win ? 'Window and terminal' : 'Window',
      row('tray', 'Close to the tray', info('tray', '<b>On (the default):</b> the window\'s X hides Harness Manager to the tray; usage and limits keep refreshing, and the tray icon opens it again. Quit from the tray menu.<br><b>Off:</b> the X quits.'), 'The window hides and the app keeps refreshing.', toggle('close_to_tray', s.close_to_tray, 'Keep running in the tray', 'st-tray'))
      + row('needs', 'Session states', info('needs', 'Claude Code started from Harness Manager gets a hook that runs <span class="mono">hrm hook</span> on a few events, so the session shows as working, needs you or done: on its row, on Today, in the tray and in a message when it starts waiting. A permission request or a question can be answered on the session\'s page while the terminal prompt stays answerable; after the time set below only the terminal answers it. The hook comes with each start, from a file in Harness Manager\'s own folder; no account\'s files change, and sessions started elsewhere are not touched.<br><b>Default: on.</b> Off: the next start goes without it.'), 'Show when a session started here needs you.', toggle('session_hooks', s.session_hooks, 'Show session states', 'st-needs'))
      + row('request', 'Answer in the app', info('request', 'How long a permission request or a question waits for your answer in Harness Manager. After that the terminal prompt alone answers it; it stays answerable there all along, and the first answer wins.<br><b>Default: 5 min.</b> Off: the app shows that the session waits, and you answer in the terminal.'), 'How long a request waits for an answer here.', pick('request_seconds', String(s.request_seconds), [['0', 'Off'], ['60', '1 min'], ['300', '5 min'], ['900', '15 min']], 'st-request'))
      + (win ? row('ownterm', 'Own terminal', info('ownterm', 'Sessions started from Harness Manager run in a terminal it owns inside the window Windows Terminal or the console opens, so the session\'s page can send a reply line and Stop (Ctrl+C) to it. You type in that window as before.<br><b>Default: off.</b> It applies from the next start; a session already running keeps the terminal it has.'), 'Reply to and stop a session from its page.', toggle('own_terminal', s.own_terminal, 'Use Harness Manager\'s own terminal', 'st-ownterm')) : '')
      + (win ? row('auto', 'Launch at sign-in', info('auto', 'Starts Harness Manager in the tray when you sign in to Windows, so usage and limits are current when you open it.<br><b>Default: off.</b>'), 'Starts hidden in the tray.', toggle('', st.autostart, 'Start with Windows', 'st-autostart', 'autostart')) : '')
      + (win ? row('term', 'Terminal', info('term', '<b>Windows Terminal</b> (the default): Start and Resume open a new Windows Terminal window running the account.<br><b>Console window</b>: the classic console, for computers without Windows Terminal or if you prefer it.'), 'Where Start and Resume open a console.', pick('terminal', s.terminal, [['wt', 'Windows Terminal'], ['console', 'Console']], 'st-term')) : '')
      + row('cli-path', 'hrm on the PATH', '', !path ? 'Could not read the terminal PATH.' : path.on_path ? 'New terminals find this copy of hrm.' : 'New terminals do not find this copy of hrm.',
        (path?.can_add ? btn('Add', 'cli-path', 'data-add="true" aria-label="Add hrm to the PATH"') : '')
        + (path?.can_remove ? btn('Remove', 'cli-path', 'aria-label="Remove hrm from the PATH"') : ''))],
    ['sessions', 'Sessions',
      row('related', 'Group sub-agents and forks', info('related', 'A session started by another (a sub-agent, a fork, or a tool run from inside it) shows under the session that started it, on Sessions, Today and a project’s page.<br><b>Default: on.</b> Off: every session is a row of its own, as before.'), 'Under the session that started them.', toggle('related_group', s.related_group !== false, 'Group sub-agents and forks', 'st-related-group'))
      + row('related-claude', 'Claude Code sub-agents', info('related-claude', 'Claude Code keeps each sub-agent’s log in its session’s folder. On, they are listed under their session, with their task and their tokens.<br><b>Default: on.</b> Off takes effect at the next full refresh.'), 'Read from each session’s folder.', toggle('related_claude_subagents', s.related_claude_subagents !== false, 'List Claude Code sub-agents', 'st-related-claude'))
      + row('bypass', 'Skip permission prompts', info('bypass', 'Sessions started or resumed from Harness Manager run without asking before each tool use: Claude Code with <span class="mono">--dangerously-skip-permissions</span>, Codex with <span class="mono">--dangerously-bypass-approvals-and-sandbox</span> (no sandbox), GitHub Copilot with <span class="mono">--allow-all</span>, Antigravity with <span class="mono">--dangerously-skip-permissions</span>, OpenCode with <span class="mono">--auto</span>, Grok with <span class="mono">--always-approve</span>, DeepSeek Harness with full access (<span class="mono">DSH_PERMISSION_MODE</span>). Pi and Oh My Pi ask nothing by default.<br><b>Default: on.</b> Off: the tool asks as it normally does.'), 'Start and resume in bypass mode.', toggle('bypass_permissions', s.bypass_permissions !== false, 'Skip permission prompts', 'st-bypass'))
      + row('switch', 'Switch account at a limit', info('switch', 'A session started from Harness Manager that stops at its account\'s limit is resumed in a new terminal under the next account of the same tool that has room: the one Use next names among your subscriptions. The new terminal and a message here say so, the first terminal says it once its tool closes, and the session\'s page shows the account it continued from. The first session stays open as it is. A session never moves to another tool, to an API key or to a routed account, and an account that just took one over hands none on for 15 minutes. It works for Claude Code, Codex and Grok sessions in a terminal, not for <span class="mono">-p</span> or <span class="mono">exec</span> runs. You are responsible for using your own accounts within each provider\'s terms.<br><b>Default: off.</b> It applies to sessions started after you turn it on.'), 'Resume a session under the next account when its own runs out.', toggle('switch_at_limit', s.switch_at_limit === true, 'Switch account at a limit', 'st-switch'))
      + row('related-inside', 'Sessions started inside another', info('related-inside', 'A tool started from inside a session (Claude running <span class="mono">codex exec</span>, for one) is tied to it: by the mark <span class="mono">hrm run</span> gives every session it starts, or by its parent process while it runs. Nothing is sent anywhere.<br><b>Default: on.</b>'), 'Across tools and accounts.', toggle('related_inside', s.related_inside !== false, 'Link sessions started inside another', 'st-related-inside'))],
    ['updates', 'Updates',
      row('self', 'Harness Manager', info('self', 'New versions are looked for at launch and every hour; only signed updates are installed.<br><b>Default: checks at launch and every hour.</b>'), selfText(st),
        selfUpd && selfUpd.version ? '<button class="btn sm tonal" data-act="self-install" data-testid="self-install">Update and restart…</button>' : btn('Check for updates', 'self-check', 'data-testid="self-check"'))
      + row('autoupd', 'Install updates automatically', info('autoupd', 'A new version of Harness Manager is downloaded in the background and installed once nothing would be cut short: no session started here is open, no <span class="mono">hrm</span> command is running, no phone action is being delivered, no sign-in or pairing is under way, Harness Manager is not saving or syncing, and this window is not in front. Until then it waits, looks again every minute, and the row above says what it waits for. It never stops a session to install. The install closes Harness Manager and opens it again; the row above and a message say so at least a minute before.<br><b>Default: off.</b> Update and restart installs at any time.'), 'Download a new version and install it when nothing is running.', toggle('auto_update', s.auto_update === true, 'Install updates automatically', 'st-autoupd'))
      + row('upd', 'New versions of your tools', info('upd', 'Asks each vendor for the newest Claude Code, Codex, OpenCode, Antigravity CLI and Grok when Harness Manager starts and every hour; Library in the rail shows how many have one.<br><b>Default: off.</b> Library › Apps › Check for updates looks at any time.'), 'Ask vendors for new versions at launch and every hour.', toggle('check_updates_at_launch', s.check_updates_at_launch, 'Check at launch', 'st-updcheck'))],
    ['limits', 'Limits',
      row('refresh', 'Refresh', info('refresh', 'How often, in minutes, Harness Manager reads new usage from the tools\' logs and the cached limits, in the background.<br><b>Default: 5.</b> A smaller number updates sooner but reads the logs more often. The ↻ at the top reads them at once whatever this is.'), 'Read usage and cached limits in the background.', pick('refresh_minutes', String(s.refresh_minutes), [['1', '1 min'], ['5', '5 min'], ['15', '15 min']], 'st-refresh'))
      + row('live', 'Live Claude and Grok limits', info('live', '<b>Off (the default):</b> limits are what Claude Code and Grok last saved, so they are as fresh as the account\'s last run; a window whose reset time has passed shows as empty.<br><b>On:</b> when those numbers are more than 10 minutes old, Harness Manager asks Anthropic for current ones with the login Claude Code saved. When that login has expired, Claude Code renews it itself: Harness Manager runs its local /usage once, which spends nothing and keeps no session. Grok accounts are read the same way, from xAI, and Grok renews its own login with <span class="mono">grok models</span>. Harness Manager never copies a login and never reads conversations.'), 'Read current limits with the logins Claude Code and Grok saved.', toggle('', st.live_quota, 'Ask Anthropic for current limits', 'st-live', 'live-now', 'id="st-live"'))],
    ['connections', 'Connections',
      row('push-relay', 'Phone push relay', info('push-relay', 'Enter the HTTPS address of the relay you host. While this app is running, it alerts your enrolled phones when a request opens, when an account’s limit window goes under 20%, and when that window resets. An alert names no account or session: “A session needs you”, “An account is running low”, “An account has room again”.<br><b>Default: off.</b>'), 'Leave empty to turn off phone notifications from this computer.', `${field('st-push-relay', 'Relay HTTPS address', `type="url" class="mono wide" value="${esc(s.push_relay_url || '')}" placeholder="https://push.example.com"`)}${btn('Save', 'set-field', 'data-key="push_relay_url" data-from="st-push-relay" data-testid="st-push-relay-save"')}`) +
      row('port', 'Router port', info('port', 'The port of the local router that routed accounts talk to. It listens on 127.0.0.1 only, so nothing outside this computer can reach it.<br><b>Default: 15731.</b> Change it only if another program uses that port; routed accounts use the new port the next time they start.'), '127.0.0.1 only.', `${field('st-port', 'Port', `class="mono" type="number" min="1" max="65535" value="${s.router_port}"`)}${btn('Change', 'set-field', 'data-key="router_port" data-from="st-port" data-testid="st-port-save"')}`)
      + row('reg', 'Account list', info('reg', 'Where profiles.json lives: your accounts, providers, routes, MCP servers, skills and prompts. No keys or logins are ever stored in it.<br><b>Empty (the default):</b> it stays in this computer\'s Harness Manager folder (%APPDATA%\\HarnessManager). Enter a path in a OneDrive folder to share the same accounts with your other computer; each computer keeps its own logins, and its own API keys unless Sync API keys is on (Computers page).'), 'Share profiles through a folder; keys and logins stay here.', `${field('st-reg', 'profiles.json path', `class="mono wide" value="${esc(s.registry_path)}" placeholder="${esc(st.registry_path)}"`)}${btn('Move…', 'set-field', 'data-key="registry_path" data-from="st-reg" data-testid="st-reg-save"')}`)],
    ['log', 'Log',
      row('log', 'Keep a log', info('log', 'What Harness Manager did and what went wrong (a usage file it could not read, a failed backup), with the time. It holds no keys or logins.<br><b>Default: on, Warnings.</b> Information also records backups, restores and the like.'), 'Record diagnostic events; nothing leaves this computer.', toggle('log_enabled', s.log_enabled, 'Keep a log', 'st-log'))
      + row('loglevel', 'Level', info('loglevel', '<b>Errors:</b> only failures. <b>Warnings (the default):</b> failures and things worth a look. <b>Everything:</b> also backups, restores and the like.'), 'How much it records.', pick('log_level', s.log_level, [['error', 'Errors'], ['warn', 'Warnings'], ['info', 'Everything']], 'st-loglevel'))
      // (no ⓘ: its popover said what this line says)
      + row('logfile', 'Log file', '', 'HarnessManager.log in the data folder; no keys or logins.', btn('Open log', 'log-open', 'data-testid="log-open"'))],
    ['maintenance', 'Maintenance',
      row('find', 'Find tools again', info('find', 'Adds a main profile for each tool found on this computer that has none yet.<br><b>Default: run manually.</b>'), 'Add the main profiles of detected tools.', btn('Find tools', 'detect'))
      + row('import', 'Old launcher', info('import', 'Reads claude-accounts.json of the old PowerShell launcher on this computer. Keys can only be read on the computer that saved them.<br><b>Default: run manually.</b>'), 'Import accounts and keys from <span class="mono">claude-accounts.json</span>.', btn('Import…', 'import-ps', 'data-testid="import-ps"'))
      + row('relink', 'Link copies to the main profile', info('relink', 'Accounts made as independent copies of the tool\'s settings are replaced with links to the main profile, so one change reaches every account. The originals are kept in .hrm-backup beside them.<br><b>Default: run manually.</b>'), 'Replace independent copies with links to the main profile.', btn('Link copies…', 'relink'))],
    ['backups', 'Backups', b ? backupsSection(b, s) : '<p class="set-none">Backups could not be read.</p>'],
    // the archive deletes the tools' own files, so it is a section of its own, not a row among the backups
    ['archive', 'Session archive', b ? archiveSection(ar, s) : '<p class="set-none">The archive could not be read.</p>'],
  ];
}

// the sections as last read, the one chosen, and what is typed into Search settings (kept while the page redraws)
let drawn = [], chosen = 'appearance', query = '';
const count = (body) => (body.match(/data-key="setting-/g) || []).length;
const pane = (id, title, body, note) => `<section class="card panel-card set-pane" id="sec-${id}" data-testid="sec-${id}"><div class="pane-head"><h2 class="section">${title}</h2><span class="small muted">${note}</span></div>${body}</section>`;
/** A group's words in the list: its mark, its name, how many settings it holds. */
const tab = (id, title, body) => `${icon(MARK[id] || 'settings', true)}<span class="t">${title}</span><span class="n" title="${plural(count(body), 'setting')}">${count(body)}</span>`;
/** The right side: the chosen section, or with words in the search the rows of every section that have them. */
function panes() {
  const q = query.trim().toLowerCase();
  if (!q) { const [id, title, body] = drawn.find(([x]) => x === chosen); return pane(id, title, body, plural(count(body), 'setting')); }
  const t = document.createElement('template');
  // a row is found by its label and its help line
  const has = (r) => (r.querySelector('.what b').textContent + ' ' + r.querySelector('.what p').textContent).toLowerCase().includes(q);
  return drawn.map(([id, title, body]) => {
    t.innerHTML = body;
    const rows = [...t.content.querySelectorAll('.srow')].filter(has);
    return rows.length ? pane(id, title, rows.map((r) => r.outerHTML).join(''), `${rows.length} found`) : '';
  }).join('') || `<section class="card panel-card set-pane" data-testid="set-none"><p class="set-none">${icon('search', true)}<span>No setting matches.</span></p></section>`;
}
/** What Search settings looks through, for the command palette (palette.js): every section with its rows, each row
 * by the label and the help line the search above matches: [{ id, title, rows: [{ label, help }] }]. From the sections
 * last drawn; when the page has not been opened yet they are read here, once. */
export async function settingRows() {
  if (!drawn.length) {
    const st = S.state || await loadState();
    const [b, ar] = await Promise.all([call('backups').catch(() => null), call('archive_status').catch(() => null)]);
    if (!drawn.length) drawn = sections(st, b, ar, null);
  }
  const t = document.createElement('template');
  return drawn.map(([id, title, body]) => {
    t.innerHTML = body;
    return { id, title, rows: [...t.content.querySelectorAll('.srow')].map((r) => ({ label: r.querySelector('.what b').textContent, help: r.querySelector('.what p').textContent })) };
  });
}
/** The two columns: the list of sections with the search on top (no section is lit while the search shows rows of several), and the right side. */
function columns() {
  const finding = !!query.trim(), lit = (id) => (!finding && id === chosen ? 'class="on" aria-current="true"' : '');
  return `<nav class="card set-nav" aria-label="Settings sections" data-testid="set-nav"><div>
      <label class="set-find">${icon('search', true)}<input id="set-find" type="search" aria-label="Search settings" placeholder="Search settings" autocomplete="off" value="${esc(query)}" data-testid="set-find"></label>
      ${drawn.map(([id, title, body]) => `<a href="#settings?tab=${id}" ${lit(id)} data-act="set-tab" data-v="${id}" data-testid="set-tab-${id}">${tab(id, title, body)}</a>`).join('')}
      <div class="groove" role="separator"></div>
      <a href="#computers" data-testid="set-go-computers">${icon('laptop', true)}<span class="t">Computers and sync</span></a><a href="#library?tab=apps" data-testid="set-go-apps">${icon('box', true)}<span class="t">Apps</span></a><a href="#cli" data-testid="set-go-cli">${icon('terminal', true)}<span class="t">CLI reference</span></a>
    </div></nav>
    <div class="set-panes" id="set-panes" data-testid="set-panes">${panes()}</div>`;
}

view('settings', async (sheet, params) => {
  // Computers was a section here until 1.9: an old link to it opens its page
  if (params && params.tab === 'computers') return location.replace('#computers');
  sheet.className = 'sheet';
  const st = await loadState();
  // (the sync folder's state, for the backup rows)
  const [b, ar, path] = await Promise.all([call('backups').catch(() => null), call('archive_status').catch(() => null), call('path_status').catch(() => null), computersStatus().catch(() => null)]);
  if (!sheet.isConnected) return; // the reader is on another page
  drawn = sections(st, b, ar, path);
  // #settings?tab=updates (Apps › Settings › Updates): that section; an address without one, or with one this system lacks, opens the first
  chosen = drawn.some(([id]) => id === (params && params.tab)) ? params.tab : 'appearance';
  patch(sheet, `<div class="page-body b-page" data-b-page="settings">
    ${pageHead('settings', 'Saved as you change them. Keys and logins never enter these files or backups.')}
    <div class="set" id="set">${columns()}</div>
  </div>`);
});
// the search filters as it is typed, from the sections already read
document.addEventListener('input', (e) => {
  if (e.target.id !== 'set-find') return;
  query = e.target.value;
  patch(document.getElementById('set'), columns());
});
// a section chosen from the list ends the search; the address carries the section, so Back returns to the one before
action('set-tab', (el) => { query = document.getElementById('set-find').value = ''; if (el.dataset.v === chosen) render(); else go('settings', { tab: el.dataset.v }); });
window.addEventListener('hashchange', () => { if (!location.hash.startsWith('#settings')) query = ''; });

// ---------- Backups ----------
function backupsSection(b, s) {
  const folderOn = s.sync_mode === 'folder', shared = b.in_sync_folder || [];
  return row('data', 'Data folder', info('data', 'The account list (unless it lives elsewhere), settings, the usage database, backups and the log.<br><b>Default: this computer\'s app data.</b>'), 'The local usage index and shared setup.', `${pathv(b.data, '')}${btn('Open', 'open-folder', `data-path="${esc(b.data)}"`)}`)
    + row('bk', 'Automatic backups', info('bk', 'A backup holds the account list, settings, what Harness Manager wrote into each tool, the folders of the skills it manages, and the history: every request, session, limit reading and tag, with the computer each came from, and the archived sessions. API keys and saved logins stay in ' + esc(keyStore()) + ' and are never in a backup.<br>The number kept counts the automatic backups only: one made by hand, imported or made before a restore stays until you delete it.<br><b>Default: every 24 hours, keeping 10.</b>'), 'Registry, usage and limits; keys and logins never enter backups.',
      `${pick('backup_hours', s.backup_hours, [[0, 'Off'], [6, '6 h'], [12, '12 h'], [24, '24 h'], [168, 'Week']], 'st-bkhours')}<label class="chk">Keep <select data-act="set-now" data-key="backup_keep" aria-label="Backups kept" data-testid="st-bkkeep">${[3, 5, 10, 20, 50].map((v) => `<option value="${v}" ${s.backup_keep === v ? 'selected' : ''}>${v}</option>`).join('')}</select></label>`)
    + (!folderOn ? '' : row('bkfolder', 'Also in the sync folder', info('bkfolder', 'Every backup is also copied to <span class="mono">backups\\&lt;this computer&gt;</span> in the sync folder, keeping as many there as here, so a fresh computer finds its history beside the journal.<br><b>Default: on.</b>'), `Copy backups to ${esc(s.sync_folder)}.`, toggle('backup_in_sync_folder', s.backup_in_sync_folder !== false, 'Copy backups there', 'st-bk-folder')))
    + row('bktr', 'Include transcripts', info('bktr', 'The zip also holds this computer\'s session transcripts, compressed, so a restore brings the conversations back too, including sessions a tool has deleted since. Backups get larger. <b>Transcripts are not encrypted:</b> prompts and tool output can hold keys, code and customer data, and anyone who can read the backups (or the sync folder they are copied to) can read them.<br><b>Default: off.</b>'), 'Include session transcripts in backups.', toggle('backup_transcripts', !!s.backup_transcripts, 'Include transcripts', 'st-bk-transcripts'))
    + block('backups', 'Backups', `${b.list.length}, ${kb(b.list.reduce((a, x) => a + x.size, 0))} in all.`, `${btn('Import…', 'backup-import', 'data-testid="backup-import"')}${btn('Export…', 'backup-export', 'data-testid="backup-export"')}${btn('Back up now', 'backup-now', 'data-testid="backup-now"')}`)
    + `<div class="set-list" data-key="list-backups">${b.list.map((x) => `<div class="set-item" data-key="backup-${esc(x.name)}" data-testid="backup-${esc(x.label)}"><div class="grow"><b>${esc(x.label)}</b><p>${esc(stamp(x.at))}, ${kb(x.size)}</p></div>${btn('Rename', 'backup-rename', `data-name="${esc(x.name)}" data-label="${esc(x.label)}"`)}${btn('Restore…', 'backup-restore', `data-name="${esc(x.name)}" data-testid="restore-${esc(x.label)}"`)}<button class="btn sm quiet danger" data-act="backup-delete" data-name="${esc(x.name)}">Delete…</button></div>`).join('') || '<p class="set-none">No backups yet.</p>'}</div>`
    + (!folderOn ? '' : block('folder-backups', 'In the sync folder', `${shared.length}, every computer's.`, '')
    + `<div class="set-list" data-key="list-folder-backups">${shared.map((x) => `<div class="set-item" data-key="folder-backup-${esc(x.path)}" data-testid="folder-backup-${esc(x.label)}"><div class="grow"><b>${esc(x.label)}, ${esc(x.device_name)}</b><p>${esc(stamp(x.at))}, ${kb(x.size)}</p></div>${btn('Restore…', 'restore-src', `data-zip="${esc(x.path)}"`)}</div>`).join('') || '<p class="set-none">No shared backups.</p>'}</div>`)
    + block('restore', 'Restore from…', "Merge a backup or the sync folder's history into this computer.", btn('Restore from…', 'restore-pick', 'data-testid="restore-open"'));
}

// ---------- Session archive ----------
function archiveSection(ar, s) {
  const folderOn = s.sync_mode === 'folder';
  // off until the owner picks an age: the archive deletes the tools' files, so no default turns it on
  const days = s.archive_on ? (s.archive_days ?? 30) : 0, loc = (ar && ar.locations) || [];
  return row('arch', 'Archive sessions older than', info('arch', 'Transcripts of sessions older than this move from the tools\' folders into the archive, compressed by project and month, once a day while the app runs and with Archive now. Each copy is checked, byte for byte, before the original is deleted. The session stays in the list with its numbers and stays readable; Restore puts it back where its tool keeps it and resumes it. Usage is never touched.<br><b>Default: Never.</b> Archiving deletes the files the tools keep, so it starts only when you pick an age.'), 'Archive old transcripts; keep the usage index.',
      `${pick('archive_days', days, [[0, 'Never'], [30, '30 days'], [90, '90 days'], [365, '1 year']], 'st-archive-days')}${field('st-archive-custom', 'Custom days', `class="mono" type="number" min="0" max="36500" value="${days}" data-testid="st-archive-custom"`)}${btn('Save', 'archive-days-custom', 'data-testid="st-archive-custom-save"')}`)
    + cleanupRow(ar)
    + excludeRow(s)
    + row('archbig', 'Also archive big sessions', info('archbig', 'A session bigger than this is archived once it has been idle for a day, whatever its age, so a few very long sessions do not fill the disk. It can be restored like any other.<br><b>Default: Off.</b>'), 'Archive very large sessions early.',
      pick('archive_big_mb', s.archive_big_mb || 0, [[0, 'Off'], [50, '50 MB'], [200, '200 MB'], [1000, '1 GB']], 'st-archive-big'))
    + row('archkeep', 'Keep archived sessions', info('archkeep', 'Archived sessions older than this, counted from the day they were archived, are deleted for good: their copies in the archive locations, their sidecars and their rows. Only this computer\u2019s own copies are deleted, and each one is named in the log.<br><b>Default: Forever.</b>'), 'Delete archived sessions after a while.',
      pick('archive_keep_days', s.archive_keep_days || 0, [[0, 'Forever'], [90, '90 days'], [365, '1 year'], [1095, '3 years']], 'st-archive-keep'))
    + row('archseal', 'Encrypt the copies', info('archseal', 'Archive copies, their sidecars and the transcripts in backups are sealed with the ring key (ChaCha20-Poly1305), so the sync folder and the cloud that syncs it hold nothing readable without it. The ring key is the one the hub uses; paired computers share it, and a new computer needs the recovery key typed in. <b>Without the recovery key, sealed copies cannot be opened.</b> Copies made before stay as they are.<br><b>Default: off.</b>'), 'Seal archive copies and backup transcripts with the ring key.',
      toggle('', s.archive_seal, 'Encrypt the copies', 'st-archive-seal', 'archive-seal'))
    + row('archloc', 'Archive location', info('archloc', 'Where the copies go: the shared folder your computers sync through, while they use one (<span class="mono">archive\\&lt;this computer&gt;</span>, so every computer and a fresh install can read them), a folder of your choice, or both. <b>The copies are not encrypted:</b> anyone who can read that folder, or the cloud account that syncs it, can read the conversations.<br><b>Default: the sync folder.</b> With neither, nothing is archived. A hub does not hold archives.'), folderOn || s.archive_dir ? 'Copy archived transcripts to these locations.' : 'Choose a folder. Until then nothing is archived.',
      `${folderOn ? `<label class="chk"><input type="checkbox" data-act="set-now" data-key="archive_in_sync_folder" ${s.archive_in_sync_folder !== false ? 'checked' : ''} data-testid="st-archive-sync"> Sync folder</label>` : ''}${pathv(s.archive_dir, 'No folder chosen', 'st-archive-dir')}${btn(s.archive_dir ? 'Change…' : 'Choose…', 'archive-dir-pick', 'data-testid="st-archive-dir-pick"')}${s.archive_dir ? btn('None', 'archive-dir-clear', 'data-testid="st-archive-dir-clear"') : ''}`)
    + block('archive', 'Archive', (ar ? `${ar.archived} archived, ${kb(ar.bytes)}${ar.last && ar.last.at ? `, last run ${esc(when(ar.last.at))}` : ''}` : 'Nothing archived yet.') + (loc.length ? '; ' + loc.map((l) => `${l.kind === 'sync_folder' ? 'sync folder' : 'folder'}: ${l.sessions} (${l.on && (folderOn || l.kind !== 'sync_folder') ? 'on' : 'off'})`).join(', ') : ''), btn('Preview', 'archive-preview', 'data-testid="archive-preview"') + btn('Archive now', 'archive-now', 'data-testid="archive-now"'));
}
action('archive-now', async () => {
  const r = await attempt(() => call('archive_now'));
  if (!r) return;
  toast(r.why ? `Nothing archived: ${r.why}` : `${r.archived} ${r.archived === 1 ? 'session' : 'sessions'} moved to the archive`);
  changed();
});
action('archive-days-custom', () => { const v = +document.getElementById('st-archive-custom').value; if (v >= 0) mutate(() => call('settings_set', { key: 'archive_days', value: Math.floor(v) }), 'Saved'); });
action('archive-dir-pick', async () => { const p = await pickFolder(); if (p) mutate(() => call('settings_set', { key: 'archive_dir', value: p }), 'Saved'); });
action('archive-dir-clear', () => mutate(() => call('settings_set', { key: 'archive_dir', value: '' }), 'Saved'));
const restored = (r) => {
  const sk = r.restored.skills.length;
  const bad = r.sync && r.sync.error;
  toast(`Restored${sk ? `, with ${sk} skill ${sk === 1 ? 'folder' : 'folders'} put back` : ''}. The state before is kept as a backup named Before restore.${bad ? ' Writing into the tools failed: ' + bad : ''}`, !!bad);
  changed();
};
action('backup-now', () => mutate(() => call('backup_create', { label: 'Manual' }), 'Backed up'));
action('backup-delete', async (el) => { if (await confirmDialog('Delete backup', 'Delete this backup? It cannot be undone.', 'Delete')) mutate(() => call('backup_delete', { name: el.dataset.name })); });
action('backup-rename', (el) => {
  openDialog(`${dlgHead('Rename backup')}<div class="form-field"><label for="bk-l">Label</label><input id="bk-l" value="${esc(el.dataset.label)}" maxlength="60"></div>
    <div class="modal-foot"><span class="acts"><button class="btn-secondary" data-act="dialog-close">Cancel</button><button class="btn-primary" id="bk-ok">Save</button></span></div>`, { size: 'sm', label: 'Rename backup' });
  document.getElementById('bk-ok').onclick = async () => { if (await attempt(() => call('backup_rename', { name: el.dataset.name, label: document.getElementById('bk-l').value }))) { closeDialog(); changed(); } };
});
action('backup-restore', async (el) => {
  if (!(await confirmDialog('Restore backup', 'The account list, settings and what Harness Manager wrote into each tool go back to this backup, and skill folders missing from the store come back. The state now is kept as a backup named Before restore first. Keys, logins, and how this computer syncs and archives are not touched.', 'Restore', false))) return;
  const r = await attempt(() => call('backup_restore', { name: el.dataset.name }));
  if (r) restored(r);
});
action('backup-export', async () => {
  const to = await saveFile(`Harness Manager backup ${new Date().toISOString().slice(0, 10)}.zip`, { name: 'Backup', extensions: ['zip'] });
  if (to) attempt(() => call('backup_export', { path: to }), 'Exported: keep it somewhere safe; it holds no keys or logins');
});
action('backup-import', async () => {
  const from = await pickFile({ name: 'Backup', extensions: ['zip'] });
  if (!from) return;
  if (!(await confirmDialog('Import backup', `Everything in <span class="mono">${esc(from)}</span> is put back, as for a backup made here. The state now is kept as a backup first; keys, logins, and how this computer syncs and archives stay as they are.`, 'Restore', false))) return;
  const r = await attempt(() => call('backup_import', { path: from }));
  if (r) restored(r);
});
action('log-open', () => attempt(() => call('log_open'))); // open-folder is accounts.js's action, shared
action('cli-path', async (el) => {
  el.disabled = true;
  try {
    if (await attempt(() => call('path_set', { add: el.dataset.add === 'true' }))) render();
  } finally { el.disabled = false; }
});
// Harness Manager's own update: found at launch (the self-update event) or by Check for updates
let selfUpd = null;
export function setSelfUpdate(v) {
  selfUpd = v;
  const dot = document.getElementById('settings-upd'), on = !!(v && v.version);
  if (!dot) return;
  dot.hidden = !on;
  // while a version is on offer, Settings in the rail opens at Updates, where its install button is
  dot.closest('a').setAttribute('href', on ? '#settings?tab=updates' : '#settings');
}
/** What the Harness Manager row says: the version running, the one on offer, and where its automatic install stands. */
function selfText(st) {
  const v = selfUpd && selfUpd.version, a = v && selfUpd.auto;
  if (!v) return `Version ${esc(st.version)}${selfUpd ? ', the newest' : ''}. Signed updates only.`;
  if (a && a.state === 'installing') return `Installing version <b>${esc(v)}</b>. Harness Manager closes and opens again.`;
  if (a && a.why.length) return `Version <b>${esc(v)}</b> is downloaded; you have ${esc(st.version)}. It installs when nothing is in the way, and Harness Manager closes and opens again for it. <span data-testid="self-waiting">Waiting: ${esc(a.why.join('; '))}.</span>`;
  if (a) return `Version <b>${esc(v)}</b> is downloaded; you have ${esc(st.version)}. Nothing is in the way: it installs in about a minute, and Harness Manager closes and opens again.`;
  return `Version <b>${esc(v)}</b> is available; you have ${esc(st.version)}.${selfUpd.notes ? ' ' + esc(selfUpd.notes) : ''} Signed updates only.`;
}
/** What's new, once after an update: the changes of every version after the one that ran before, from the
 * CHANGELOG.md the app carries. Closing it is what marks them read. */
export async function whatsNew() {
  const n = await call('whats_new');
  // another dialog (Welcome back) keeps the screen: this one comes at the next start
  if (!n || dialogOpen()) return;
  const day = (d) => new Date(d + 'T00:00:00').toLocaleDateString([], { dateStyle: 'medium' });
  const item = (t) => esc(t).replace(/`([^`]+)`/g, '<span class="mono">$1</span>');
  openDialog(`${dlgHead("What's new")}
    <div class="dlg-text a-dlg" data-testid="whats-new">
      <span>This is version <b>${esc(n.to)}</b>; you had ${esc(n.from)}. What changed since then${n.releases.length > 1 ? ', the newest version first' : ''}:</span>
      ${n.releases.map((r) => `<section class="wn-rel" data-testid="wn-${esc(r.version)}"><h3>${esc(r.version)}${r.date ? `<span class="a-hint">${esc(day(r.date))}</span>` : ''}</h3>
        ${r.groups.map(([title, items]) => `${title ? `<b>${esc(title)}</b>` : ''}<ul class="a-rlist">${items.map((t) => `<li>${item(t)}</li>`).join('')}</ul>`).join('')}</section>`).join('')}
    </div>
    <div class="modal-foot"><span class="acts"><button class="btn primary" data-act="dialog-close" data-testid="whats-new-ok">Got it</button></span></div>`,
  { onClose: () => call('whats_new', { seen: true }).catch(() => {}), label: "What's new" });
}
action('self-check', async () => {
  const v = await attempt(() => call('self_update_check'));
  if (!v) return;
  setSelfUpdate(v);
  if (!v.version) toast(`Harness Manager ${v.current} is the newest version`);
  render();
});
action('self-install', async (el) => {
  // what the install would cut short is said first; going on is the reader's choice
  const why = await call('self_update_why').catch(() => []);
  if (!(await confirmDialog('Update and restart', `${why.length ? `<b class="warnT">In the way now: ${esc(why.join('; '))}.</b> ` : ''}${selfUpd && selfUpd.notes ? esc(selfUpd.notes) + ' ' : ''}Install the signed update ${esc((selfUpd || {}).version || '')} and restart?`, 'Update and restart', false))) return;
  el.disabled = true;
  el.textContent = 'Updating…';
  // on success the app restarts, so only a failure comes back, or "nothing newer" when the offer was out of date
  const v = await attempt(() => call('self_update_install'));
  if (!v) { el.disabled = false; el.textContent = 'Update and restart…'; return; }
  if (!v.version) { setSelfUpdate(v); toast(`Harness Manager ${v.current} is the newest version`); render(); }
});
/** Archived sessions kept for a shorter time than now: says how many the next daily run deletes, and asks. */
async function keepLess(days) {
  const cur = S.state.settings.archive_keep_days || 0;
  if (!days || (cur && days >= cur)) return true;
  const at = ((await call('archive_status').catch(() => null)) || {}).times, n = at && at.filter((t) => t < Date.now() - days * 864e5).length;
  return confirmDialog('Delete older archived sessions', `${n ? `<b>${plural(n, 'archived session')}</b> ${n === 1 ? 'was' : 'were'} archived more than ${days} days ago. The next daily archive run deletes ${n === 1 ? 'it' : 'them'} for good.` : at ? `No archived session is older than ${days} days now.` : ''} From then on, each is deleted for good ${days} days after it was archived. The tools no longer have these conversations.`, 'Delete after ' + days + ' days');
}
action('set-now', async (el) => {
  // a box's state, a choice's value, or a dropdown's choice (numbers as numbers)
  const raw = el.tagName === 'SELECT' ? el.value : el.dataset.v;
  const value = raw === undefined ? el.checked : /^\d+$/.test(raw) ? +raw : raw;
  const back = () => { if (el.type === 'checkbox' || el.tagName === 'SELECT') asSaved(el); };
  if (el.dataset.key === 'archive_keep_days' && !(await keepLess(value))) return back();
  if (await mutate(() => call('settings_set', { key: el.dataset.key, value }), 'Saved') === undefined) back();
});
action('live-now', async (el) => { if (!(await mutate(() => call('live_quota_set', { on: el.checked }), 'Saved'))) asSaved(el); });
action('autostart', async (el) => {
  const on = await mutate(() => call('autostart_set', { on: el.checked }));
  if (on === undefined) { asSaved(el); return; }
  toast(on ? 'Harness Manager starts in the tray when you sign in' : 'It no longer starts at sign-in');
});
// a typed setting (the port, the account list's place): saved by the button beside it
action('set-field', async (el) => {
  const raw = document.getElementById(el.dataset.from).value.trim(), value = el.dataset.key === 'router_port' ? +raw : raw;
  if (el.dataset.key === 'router_port' && !(value >= 1 && value <= 65535)) return toast('A port is 1 to 65535', true);
  mutate(() => call('settings_set', { key: el.dataset.key, value }), 'Saved');
});
action('import-ps', async () => {
  if (!(await confirmDialog('Import old launcher', 'Import the accounts and keys from <span class="mono">claude-accounts.json</span> on this computer? Keys can be read only on the computer that saved them.', 'Import', false))) return;
  const r = await mutate(() => call('import_ps', {}));
  if (r) toast(`Imported ${r.accounts.length} accounts and ${r.keys.length} keys${r.skipped.length ? '; skipped ' + r.skipped.length : ''}`);
});
action('detect', async () => { const r = await mutate(() => call('detect', {})); if (r) toast(r.main_profiles.length ? `Added ${r.main_profiles.join(', ')}` : 'No new tools found'); });
action('relink', async () => {
  if (!(await confirmDialog('Link copies to the main profile', 'Existing copies move to .hrm-backup; the main profile is linked in their place.', 'Replace', false))) return;
  const r = await mutate(() => call('sync', { relink: true }));
  if (r) toast(r.relinked.length ? `Linked: ${r.relinked.join('; ')}` : 'Nothing to link; accounts are in step');
});

// Claude Code deletes transcripts after cleanupPeriodDays: the accounts nothing here copies in time, and why
function cleanupRow(ar) {
  const risks = (ar && ar.cleanup) || [];
  if (!risks.length) return '';
  const tip = 'Claude Code deletes session transcripts older than <span class="mono">cleanupPeriodDays</span> (30 days unless the account sets it) each time it starts. Turn on the archive at a shorter age, or include transcripts in automatic backups, so a copy is made first.';
  const text = risks.map((r) => `${esc(acctName(r.profile))} keeps ${r.keeps_days} days: ${esc(r.why)}`).join('<br>');
  // a warning, not a setting: not counted with the section's settings
  return line('note-cleanup', `${icon('alert', true)}Claude Code deletes old sessions`, info('cleanup', tip), `<span data-testid="st-cleanup-risk">${text}</span>`, '', 'is-warn');
}

// what the step would move and free, nothing moved; with the archive off, at the age it would use
action('archive-preview', async () => {
  const v = await attempt(() => call('archive_preview', {}));
  if (!v) return;
  const off = !v.on ? ' The archive is off: pick an age to start it.' : !v.has_location ? ' Choose a location first.' : '';
  toast((v.sessions ? `${plural(v.sessions, 'session')} older than ${v.days} days would move, freeing ${kb(v.bytes)}.` : `Nothing older than ${v.days} days to move.`) + off);
});

// accounts whose conversations never leave the tool's folder: not archived, not in backups
function excludeRow(s) {
  const out = s.archive_exclude || [];
  const accts = ((S.state && S.state.profiles) || []).filter((p) => ['claude', 'codex', 'pi', 'omp', 'grok'].includes(p.harness));
  if (!accts.length) return '';
  const boxes = `<div class="chk-grid" role="group" aria-label="Accounts left out of the archive and backups">${accts.map((p) => `<label class="chk" title="${esc(p.label || p.name)}"><input type="checkbox" data-act="archive-exclude" data-name="${esc(p.name)}" ${out.includes(p.name) ? 'checked' : ''} data-testid="st-exclude-${esc(p.name)}"><span class="trunc">${esc(p.label || p.name)}</span></label>`).join('')}</div>`;
  return row('archexcl', 'Leave out accounts', info('archexcl', 'The sessions of a ticked account are never archived and never put into a backup: they stay only where the tool keeps them, as for a work account whose conversations must not go to a personal folder or cloud.<br><b>Default: none.</b>'), 'Keep the sessions of these accounts out of the archive and backups.', boxes);
}

action('archive-exclude', async (el) => { if (await saveInList('archive_exclude', el.dataset.name, el.checked, 'Saved') === undefined) asSaved(el); });

// sealing needs the ring key: the first time, one is made and its recovery key shown, as the copies open with it only
action('archive-seal', async (el) => {
  const had = el.checked && !!(await call('archive_status').catch(() => null))?.ring;
  const r = await mutate(() => call('settings_set', { key: 'archive_seal', value: el.checked }), el.checked ? 'Copies will be encrypted' : 'Saved');
  if (r === undefined) asSaved(el);
  else if (r && el.checked && !had) ringShowDialog(true);
});
