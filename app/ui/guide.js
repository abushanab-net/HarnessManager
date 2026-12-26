// The page tour, started from the ? in the top bar: it highlights one part of the page at a time with
// a note beside it (Next / Back, or the arrow keys). Close or Esc ends it; the ? button starts it again.

import { S, action, keyStore, rectOf, windowSize } from './core.js';
import { esc } from './lib.js';

// [selector of the part to highlight (null: the middle of the window), title, explanation]
export const TOURS = {
  home: [
    [null, 'Welcome to Harness Manager', 'It keeps every account of Claude Code, Codex, OpenCode, Antigravity, Pi, Oh My Pi, GitHub Copilot, DeepSeek Harness and Grok on this computer in one place. The ? at the top shows this tour of a page.'],
    ['aside.rail nav', 'Every page', 'Today for what waits for you and what runs, Sessions to read past work, Accounts to add and start accounts, Usage for the tokens they spent, and Library for the MCP servers, skills and system prompts shared between accounts, the tools themselves and the routing to other providers. A count at the corner of an item appears only for something to act on or watch.'],
    ['[data-testid=computer-switch]', 'This computer', 'Its name opens your other computers, with which are online, Sync now, pairing, and the Computers page.'],
    ['[data-testid=palette-open]', 'Run a command', 'Ctrl K (⌘ K on a Mac) opens one list from any page: type a few letters to start an account, go to a page or a setting, or find a session, then press Enter. The search box it sits in filters the page you are on; / moves to it.'],
    ['.page-head .actions', 'The totals', 'How many sessions wait for you and how many run now; then the tokens, their cost and the share read from cache for the range beside them: today, 7 days, 30 days or all time. The change against the period before is on hover, and the number leads to Usage. Cost is what the tokens would cost at API list prices.'],
    ['[data-testid=waiting]', 'Waiting for you', 'A session that stopped for a permission or a question comes first, with its request and its answers as buttons: Approve once or Deny, or one press on an option. Read the session first opens it at the request.'],
    ['[data-testid=shelf]', 'Pinned projects', 'The projects you return to: the name opens its sessions, New starts a session in its folder, and the cross unpins it. Pin project on any session below puts its project here.'],
    ['[data-testid=attention]', 'Needs attention', 'One entry per account: a limit used up or on pace to run out before its reset, a login to renew; then a provider the router paused, a Claude account whose own cleanup would delete history nothing has saved, and a tool with an update. Each has the one button that deals with it.'],
    ['[data-testid=running-now]', 'Running now', 'Every session open, on which computer and for how long; Follow opens it as it writes.'],
    ['[data-testid=pick-up]', 'Pick up where you left off', 'The latest sessions that ended. Resume continues one in a terminal here; one from another computer says which, and Resume here brings it over.'],
    ['[data-testid=use-next]', 'New session', 'The folder to start in, then every account with its state in words and what is left of its week and its 5-hour window. One is recommended, of any tool or of the one you pick: the most room, or with "5h first" the 5-hour window that resets soonest; the box under the list says why. Pick another and Start is for that one; Start in folder… has the other ways to start. Open in VS Code opens the folder there instead, with one Claude and one Codex account for its extensions.'],
    ['[data-testid=activity]', 'Activity, 53 weeks', 'A year clock of daily tokens: 53 weeks around, Monday inside, the busiest day in the centre.'],
    ['[data-testid=latest-replies]', 'Latest replies', 'Newest first, with the account, model, tokens and the time to the first reply; the request log has every call with its cost.'],
  ],
  accounts: [
    ['[data-testid=add-account]', 'Add an account', 'Pick the tool, then how it connects: a sign-in, an API key or your own server. Each account keeps its own folder and login.'],
    ['[data-testid=tool-filter]', 'One tool or all', 'Shows the accounts of one tool, with how many each has. The search above narrows the list by name or email.'],
    ['[data-testid=accounts-table]', 'Your accounts, by tool', 'A band per tool, a row per account. "main" is the tool\'s own login on this computer. Click a row for its details beside the list; its name opens its page.'],
    ['[data-testid=accounts-table] .lims', 'Limits', 'What is left of the week, of a model\'s own limit and of the 5-hour window, each in its own column. Ten cells: solid has room, striped is under half, outlined is used up, hatched was not read. Point at one for its reset.'],
    ['[data-testid=accounts-table] .state', 'What to expect', 'The state in a word, then one sentence: it lasts until its reset, it is on pace to run out and when, it is used up and when it is back, or it needs a login. Estimates carry ≈.'],
    ['[data-testid=accounts-table] .acts .btn', 'Start', 'Opens a terminal running the tool as this account. Log in stands in its place when the account is logged out or its login has expired.'],
    ['[data-testid=accounts-table] [data-act=account-menu]', 'More', 'Start in a folder, refresh the limits, rename or edit the account, open its folder, log in again, or remove it.'],
    ['[data-testid=legend]', 'The marks', 'What each pattern of a meter means. Tokens and their cost per account are on Usage.'],
  ],
  account: [
    ['.page-tabs', 'Overview, Sessions, Projects, Settings', 'Plan, limits and usage; this account\'s sessions and projects; and its email, key or endpoint.'],
    ['[data-testid=limits-card]', 'Limits', 'Every limit of the plan as a meter of what is left, with when it resets and, at the pace of now, whether it lasts.'],
    ['[data-act=start-in-folder]', 'Start in a folder', 'Opens the account in the project folder you pick.'],
    ['.page-head [data-act=account-menu]', 'More', 'Refresh the limits, rename the account, open its folder, log in again, or remove it.'],
  ],
  usage: [
    ['.page-head .seg', 'The period', 'The last 7, 14 or 30 days. Export CSV saves one line per account for the period.'],
    ['[data-testid=usage-totals]', 'Totals', 'Every token of the period (input, output and cache), what the same use would cost at API list prices, and the share of prompts read from cache. Subscriptions are not billed per token.'],
    ['[data-testid=usage-ledger]', 'Day by day', 'A column per day, today in the accent. Point at one for the accounts of that day.'],
    ['[data-testid=by-project]', 'By project', 'Where the tokens went, biggest first. A project opens its sessions.'],
    ['[data-testid=by-account]', 'By account', 'Each account\'s share, its tokens and ≈ cost, and its days as a line. An account opens its page.'],
    ['[data-testid=models-panel]', 'By model', 'The models that answered, by their share of the tokens.'],
  ],
  pinned: [
    ['[data-testid=pj-tabs]', 'Pinned, or every project', 'Pinned shows the projects you keep on your shelf as cards; All projects is every project with its tokens and cost.'],
    ['[data-testid=pinned-projects]', 'A card per pinned project', 'Its sessions, tokens and cost in the range, its accounts with their next reset, and its latest sessions. New session starts the account best placed for it in its folder; the arrow picks another. Open in VS Code opens the folder there with the accounts you chose for it.'],
  ],
  projects: [
    ['[data-testid=pj-tabs]', 'Pinned, or every project', 'Pinned shows the projects you keep on your shelf as cards; All projects is every project with its tokens and cost.'],
    ['[data-testid=project-tiles]', 'Every project at a glance', 'Tokens, cost at API list prices, how many run now, and the busiest one. A project is a folder your tools ran in.'],
    ['[data-testid=project-cards]', 'One row per project', 'Its share of the tokens, the cost or the sessions, then its numbers. Click a row for its sessions; start a new one, pin it to your shelf, rename or merge it from the row\'s buttons. Sessions, in the line above, goes back to the list of sessions.'],
  ],
  sessions: [
    ['[data-testid=tool-seg]', 'Every tool, or one', 'The list for all your tools, or for one of them.'],
    ['[data-testid=shelf]', 'Pinned projects', 'All sessions, then the projects you pinned, each with what waits or runs in it: a name narrows the list to that project, New starts a session in its folder, and the cross unpins it. All projects is the list of every project with its tokens and cost.'],
    ['[data-testid=filters]', 'One line of filters', 'Group the list, choose the range, and narrow it with the Project and Tag pickers: what runs now, every project, the ones you pinned, and your tags. A filter in force shows as a chip; its ✕ takes it off.'],
    ['[data-act=tag-edit]', 'Tags', 'Your own labels on a session or a project, shared across tools and accounts. Group by Tag, or click a tag to see what carries it.'],
    ['[data-testid=find]', 'Find a session', 'The search above narrows this list by title, folder, account and tool as you type.'],
    ['[data-testid=group]', 'Grouped by project', 'Sessions of the same repository sit together, whichever account or tool ran them. Pin project keeps a project on the shelf, New session here starts one in its folder, and ⋯ opens, renames, merges or tags it.'],
    ['[data-testid=pane]', 'The session you chose', 'Click a row, or move with the arrow keys, and its state, its one action, its project, account and computer, its last reply and any failed step show here. Enter or a double click opens the whole session; Esc closes this panel.'],
  ],
  session: [
    ['[data-tour=modes]', 'Changes and Failed', 'List only the steps that edited files, or only the failed commands.'],
    ['[data-testid=chat]', 'Conversation', 'Your prompts on the right, the answers on the left, and every tool call (folded) where it happened: click one for its output or diff. An open session follows as its tool writes.'],
    ['[data-testid=session-ask]', 'What it waits for', 'A request for a permission or a question stays here, under the conversation, with its answers as buttons; the box under it sends a line to a session that runs in Harness Manager\'s own terminal.'],
    ['[data-testid=session-actions]', 'What you can do with it', 'Follow a running session, or resume one that ended: in a terminal with the same account, here from another computer, or as another account of the same tool. Export saves it as a Markdown file, and ⋯ has the rest.'],
    ['[data-testid=session-pin]', 'Its project', 'Pin project keeps the project on your shelf, on Today and on Sessions.'],
  ],
  routing: [
    ['[data-testid=lib-tabs]', 'Library', 'What you set up once and share with every tool, a tab each. The line under "Library" reports the open tab, and its actions are at the right.'],
    ['[data-testid=provider-add]', 'Connections', 'A saved key or server that any tool can use: OpenRouter, Ollama or another service. Add account saves them here too. Keys stay in {store}, never in the account list.'],
    ['[data-testid=route-add]', 'Routes', 'A named list of connections to share between accounts: failover tries them in order, aggregate offers all their models. Pick it in Add account, under Use an API key.'],
    ['[data-testid=router-state]', 'The router', 'Runs on this computer only (127.0.0.1) and starts by itself when a routed account starts.'],
  ],
  mcp: [
    ['[data-testid=lib-tabs]', 'Library', 'What you set up once and share with every tool, a tab each: MCP servers, skills, system prompts, the apps themselves, and connections.'],
    ['[data-testid=mcp-add]', 'Add an MCP server', 'Then tick the tools that should have it: it is written into every account of those tools. Servers you added by hand in a tool are never overwritten.'],
    ['[data-testid=mcp-line]', 'Left alone', 'An entry written by hand in a tool\'s file is left alone and counted here. Edit and save the server to take it over.'],
  ],
  skills: [
    ['[data-testid=skill-line]', 'Installed and Discover', 'Installed lists your skills with a column a tool; Discover finds more in the repositories you add. The folder beside them is the store, where every skill is kept once.'],
    ['[data-testid=skill-install]', 'Install a skill', 'From a folder or a GitHub link, then tick the tools that should have it. The tick in a tool\'s column header links every skill shown in one go. Skills are linked, so one update reaches every tool.'],
  ],
  prompts: [
    ['[data-testid=prompt-tabs]', 'One list per tool', 'The instructions file of each tool: CLAUDE.md for Claude Code, AGENTS.md for Codex, and so on.'],
    ['[data-testid=prompt-new]', 'Versions', 'Keep several prompts and switch with Use this prompt. The file\'s current text is saved in the list before it is replaced.'],
  ],
  settings: [
    // (steps that are on the page whichever section is chosen; Text size shows on Appearance)
    ['[data-testid=set-nav]', 'One section at a time', 'Pick a section (the number is how many settings it holds), or type in Search settings to find a row in any of them. Computers and sync, Apps and the CLI reference are reached from the end of the list.'],
    ['[data-testid=set-tab-archive]', 'Session archive', 'Its own section, apart from Backups: it moves old transcripts out of the tools\' folders, so it stays off until you pick an age. It also warns when Claude Code would delete sessions nothing has copied.'],
    ['#set-panes .b-tip', 'What each setting means', 'Point at ⓘ next to a setting for what it does and what its default means.'],
    ['[data-testid=st-textsize]', 'Text size', 'Compact, Comfortable or Large: the whole window follows, on every page.'],
  ],
  apps: [
    ['[data-testid=apps-installed]', 'Your tools', 'Each tool with where it is installed, its version and the newest one. Update runs the tool\'s own installer in a terminal; Show decides whether the tool appears on Accounts and in the other Library tabs.'],
    ['[data-testid=apps-check]', 'Check for updates', 'Asks each vendor for its newest version now. Settings › Updates can do it at every launch.'],
  ],
  cli: [
    ['[data-testid=crumb]', 'From Settings', 'The CLI reference is reached from Settings and from the command palette (Ctrl K).'],
    ['.b-cli-start', 'Start here', 'Four commands to begin with. Every command takes --json for scripts.'],
  ],
  computers: [
    ['[data-testid=computer-cards]', 'Your computers', 'A row per computer, this one first: its system and version, when it was last seen, how it is reached and what runs there. Its ⋯ has the details, renames this computer, and syncs with or forgets another.'],
    ['[data-testid=phones]', 'Phones', 'The phones paired with this computer, and what each may do: read summaries, read transcripts, answer and control. A switch saves at once; Revoke… takes the access away.'],
    ['[data-testid=computers]', 'How your computers sync', 'One way at a time, the same on every computer: a hub you host, a shared folder, or a direct connection. Change how you sync… switches. Each computer writes its own history there and reads the others\', so Today, Sessions and Usage add them all up. Logins never go in either, and API keys only sealed, with Sync API keys on; the hub only ever holds sealed data.'],
    ['[data-testid=pair-head], [data-testid=add-head]', 'Add a computer', 'One computer shows a six-digit code, the other types it. On a hub you then approve the new computer here; both show the same three words.'],
  ],
};

let tour = null; // { view, steps, i, at }: `at` is the step whose note is shown

function visibleSteps(view) {
  return (TOURS[view] || []).filter(([sel]) => !sel || document.querySelector(sel));
}

function end() {
  tour = null;
  document.querySelectorAll('.tour-spot, .tour-pop').forEach((e) => e.remove());
}

/** The reader closed it: the focus goes back to the ? that started it. */
function close() { end(); document.querySelector('[data-testid=tour-start]')?.focus(); }

function show() {
  document.querySelectorAll('.tour-pop').forEach((e) => e.remove());
  const [, title, text] = tour.at = tour.steps[tour.i];
  const last = tour.i === tour.steps.length - 1;
  const pop = document.createElement('div');
  pop.className = 'tour-pop';
  pop.setAttribute('role', 'dialog');
  pop.setAttribute('aria-label', title);
  pop.dataset.testid = 'tour';
  pop.innerHTML = `<div class="tour-step">${tour.i + 1} of ${tour.steps.length}</div><b>${esc(title)}</b><p>${esc(text.replace('{store}', keyStore()))}</p>
    <div class="tour-acts"><button class="btn sm" data-act="tour-skip" data-testid="tour-skip">Close</button><span>
    ${tour.i ? '<button class="btn sm" data-act="tour-back">Back</button>' : ''}
    <button class="btn primary sm" data-act="tour-next" data-testid="tour-next">${last ? 'Done' : 'Next'}</button></span></div>`;
  document.body.appendChild(pop);
  place();
  pop.querySelector('[data-act=tour-next]').focus();
}
/** The mark around the step's part, and its note beside it, where the part is now. */
function place() {
  document.querySelectorAll('.tour-spot').forEach((e) => e.remove());
  const pop = document.querySelector('.tour-pop'), [sel] = tour.at, target = sel && document.querySelector(sel);
  const [W, H] = windowSize(), pw = pop.offsetWidth, ph = pop.offsetHeight;
  if (target) {
    target.scrollIntoView({ block: 'nearest' });
    const r = rectOf(target);
    const spot = document.createElement('div');
    spot.className = 'tour-spot';
    Object.assign(spot.style, { left: r.left - 6 + 'px', top: r.top - 6 + 'px', width: r.width + 12 + 'px', height: r.height + 12 + 'px' });
    document.body.appendChild(spot);
    // beside the part: below, else above, else to the right; always inside the window
    let top = r.bottom + 12 + ph <= H - 8 ? r.bottom + 12 : r.top - 12 - ph >= 8 ? r.top - 12 - ph : Math.min(H - ph - 8, Math.max(8, r.top));
    let left = r.bottom + 12 + ph <= H - 8 || r.top - 12 - ph >= 8 ? r.left : r.right + 16;
    pop.style.top = Math.max(8, top) + 'px';
    pop.style.left = Math.min(W - pw - 8, Math.max(8, left)) + 'px';
  } else {
    const spot = document.createElement('div');
    spot.className = 'tour-spot none';
    Object.assign(spot.style, { left: W / 2 + 'px', top: H / 2 + 'px', width: '0px', height: '0px' });
    document.body.appendChild(spot);
    pop.style.top = Math.max(8, (H - ph) / 2) + 'px';
    pop.style.left = Math.max(8, (W - pw) / 2) + 'px';
  }
}

/** Start the tour of a page (from the ? button). */
function startTour(view) {
  const steps = visibleSteps(view);
  if (!steps.length) return false;
  tour = { view, steps, i: 0 };
  show();
  return true;
}

document.addEventListener('rendered', (e) => {
  const { view } = e.detail;
  if (tour && tour.view !== view) end(); // left the page: its tour ends
  if (!tour) return;
  const n = tour.steps.length;
  tour.steps = visibleSteps(view); tour.i = Math.min(tour.i, tour.steps.length - 1);
  // the same step: its note stays, with the focus in it
  if (tour.i < 0) end(); else if (tour.steps[tour.i] === tour.at && tour.steps.length === n) place(); else show();
});

action('tour-next', () => { if (!tour) return; if (tour.i < tour.steps.length - 1) { tour.i++; show(); } else close(); });
action('tour-back', () => { if (tour && tour.i > 0) { tour.i--; show(); } });
action('tour-skip', close);
action('tour-start', () => { end(); if (!startTour(S.route.page)) end(); });

document.addEventListener('keydown', (e) => {
  if (!tour) return;
  const typing = e.target.matches && e.target.matches('input, textarea, select, [contenteditable]');
  if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); document.querySelector('[data-act=tour-skip]')?.click(); }
  else if (typing) return; // the arrows are the field's
  else if (e.key === 'ArrowRight') { e.preventDefault(); document.querySelector('[data-act=tour-next]')?.click(); }
  else if (e.key === 'ArrowLeft' && tour.i > 0) { e.preventDefault(); tour.i--; show(); }
}, true);
window.addEventListener('resize', () => { if (tour) place(); });
