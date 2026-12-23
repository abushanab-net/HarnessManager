// CLI reference, in the Daybook's form: under its breadcrumb from Settings, a Start here panel of examples (each
// command in a well), and the command groups as panels in two columns, each with its count. Static: no state, no
// empty state. Reached from Settings and from the command palette.

import { view, patch, keyStore } from './core.js';
import { esc, icon } from './lib.js';
import { crumbHead } from './parts.js';

const CLI = [
  ['Accounts', [['list', 'Accounts with plan, limits, tokens and open consoles'], ['show', 'One account in detail'], ['add', 'Add an account (subscription login by default)'],
    ['login', 'Log an account in'], ['remove', 'Remove an account; --delete-home also deletes its folder'], ['key', 'API keys, kept in {store}']]],
  ['Run', [['run', 'Run the tool as an account in this console'], ['start', 'Open a new terminal running the account'], ['code <folder>', 'Open a folder in VS Code: --claude and --codex choose the accounts, remembered for the folder'], ['resume', 'Reopen a session in its own account, or with another (--as)'], ['open', 'Open the desktop app']]],
  ['Usage and limits', [['usage', 'Token usage per account and day'], ['overview', 'Cost at list prices, requests, tokens, cache hits'], ['requests', 'Every model reply, newest first'], ['quota', 'Limits of one account; --live asks Anthropic now']]],
  ['Sessions and projects', [['sessions', 'Sessions of every tool, grouped by project, date, account, tool or tag; --open, --project, --tag'], ['session', 'Print one session as a transcript'], ['projects', 'List projects with tokens and cost, rename or merge them'], ['tag', 'Tag a session or a project'], ['tags', 'Every tag with its counts']]],
  ['Shared setup', [['sync', 'Bring every account in step'], ['mcp', 'MCP servers shared across tools'], ['skills', 'Skills shared across tools'], ['prompts', 'Prompt files per tool']]],
  ['Routing and setup', [['provider', 'Router providers: endpoints and keys'], ['route', 'Failover or aggregate routes'], ['router', 'Start, stop or check the local router'], ['settings', 'Read or change settings'],
    ['init', 'Find installed tools and add their main profiles'], ['import', 'Import from the old claude-accounts.ps1 launcher (Windows)']]],
  ['Computers', [['computers status', 'This computer, the shared folder and the others; --json'], ['computers now', 'Publish what is new here and merge what the others published'], ['computers set', 'The name, the folder, what is shared, --direct on|off, --port'], ['computers encrypt', 'Encrypt the shared folder with your recovery key'],
    ['hub join <url> --code <c> | --admin <t>', 'Join the hub you host: with a code from a computer already on it, or the admin token for the first'], ['hub invite', 'A one-time six-digit code for another computer'], ['hub status', 'Joined, computers, the last push and pull; --json'], ['hub leave', 'Leave the hub; what was merged stays'],
    ['ring show | enter [key]', 'The recovery key: print it for your password manager, or enter it on a computer that is not paired'],
    ['computers pair', 'Show a six-digit code and wait for the other computer; --host for one on another network'], ['computers join <code>', 'Pair with the computer showing the code; --host name:port when not on this network'],
    ['computers peers', 'The paired computers, how each is reached and when it was last pulled'], ['computers forget <id or name>', 'Take nothing more from a computer; what it sent stays'], ['computers remember <id or name>', 'Let a forgotten computer back'], ['computers serve --seconds <n>', 'Run the listener without the app, for tests and headless use']]],
  ['Phones', [['phones list', 'The phones paired with this computer: platform, route, last seen, grants; --json'], ['phones pair', 'Show a QR code and six digits, then check the three words and approve the phone with its grants'],
    ['phones grants <phone> --summaries --transcripts --control on|off', 'What a phone may do; what is not given stays'], ['phones revoke <phone>', 'Take its access away, and show what the hub and the push relay confirmed']]],
];
const EX = [['hrm list', 'Accounts, plans, limits, tokens and open consoles'], ['hrm start work-max --cwd D:\\Projects\\my-app', 'Start in that folder (a new terminal)'],
  ['hrm quota work-max --live', 'Limits straight from Anthropic'], ['hrm sessions --group project --json', "Every tool's sessions, for scripts"]];
const slug = (g) => g.toLowerCase().replace(/[^a-z]+/g, '-');

view('cli', async (sheet) => {
  sheet.className = 'sheet';
  patch(sheet, `<div class="page-body b-page" data-b-page="cli">
    ${crumbHead('cli', ['#settings', 'Settings'], 'CLI reference', `${CLI.reduce((a, [, rows]) => a + rows.length, 0)} <span class="mono">hrm</span> commands in ${CLI.length} groups; add <span class="mono">--json</span> to one for scripts.`)}
    <section class="panel-card b-list b-cli-start"><div class="panel-head">${icon('terminal')}<h2 class="panel-title">Start here</h2></div><div class="b-cli-examples">${EX.map(([c, d]) => `<div><code>${esc(c)}</code><span class="muted">${esc(d)}</span></div>`).join('')}</div></section>
    <div class="b-cli-grid">${CLI.map(([g, rows]) => `<section class="panel-card b-list" id="cli-${slug(g)}"><div class="panel-head"><h2 class="panel-title">${esc(g)}</h2><span class="n" title="${rows.length} commands">${rows.length}</span></div>${rows.map(([c, d]) => `<div class="b-cli-row"><code>hrm ${esc(c)}</code><span>${esc(d.replace('{store}', keyStore()))}</span></div>`).join('')}</section>`).join('')}</div>
  </div>`);
});
