// End-to-end tests of the Harness Manager desktop app: the real window, driven by Playwright (playwright-core,
// `npm install` in e2e/) over the WebView2 DevTools protocol, in a sandbox with fake tools, fixture sessions
// and a private credential prefix.
//
//   node e2e/app.e2e.mjs            (after `cargo build --workspace`)
//
// Screenshots of every screen land in e2e/.work/shots for review.

import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import zlib from 'node:zlib';
import http from 'node:http';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { designTests } from './design.e2e.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const target = path.join(root, 'target', 'debug');
// HRM_E2E_APP_DIR=<install folder> drives the installed app and its bundled hrm.exe instead of the debug build
const appDir = process.env.HRM_E2E_APP_DIR || target;
const work = path.join(root, 'e2e', '.work');
const shots = path.join(work, 'shots');
fs.rmSync(work, { recursive: true, force: true });
fs.mkdirSync(shots, { recursive: true });

// ---------- sandbox ----------
const sb = fs.mkdtempSync(path.join(os.tmpdir(), 'hrm-e2e-'));
const home = path.join(sb, 'home'), data = path.join(sb, 'data'), bin = path.join(sb, 'bin');
for (const d of [home, data, bin]) fs.mkdirSync(d, { recursive: true });
for (const t of ['claude', 'codex', 'opencode', 'agy', 'pi', 'omp', 'grok']) fs.copyFileSync(path.join(target, 'fakeharness.exe'), path.join(bin, `${t}.exe`));
const prefix = `HRMTEST-app-${process.pid}`;
const runLog = path.join(sb, 'runs.jsonl'), termLog = path.join(sb, 'terminal.jsonl'), urlLog = path.join(sb, 'urls.jsonl');
const pricing = path.join(sb, 'pricing.json');
fs.writeFileSync(pricing, JSON.stringify({ anthropic: { models: { 'claude-opus-5-5': { cost: { input: 4, output: 20, cache_read: 0.2, cache_write: 5 } } } }, openai: { models: { 'gpt-6': { cost: { input: 1, output: 10, cache_read: 0.1 } } } } }));
const write = (f, s) => { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, s); };
// the design checks are of the light theme, whatever Windows is set to
// bypass off: the launches below are checked as the tools get them without it (the CLI's e2e checks the flags)
// a free router port: the default one may be held by the router of an installed Harness Manager on this computer
const freePort = await new Promise((r) => { const sv = http.createServer().listen(0, '127.0.0.1', () => { const n = sv.address().port; sv.close(() => r(n)); }); });
write(path.join(data, 'settings.json'), JSON.stringify({ theme: 'light', bypass_permissions: false, router_port: freePort }));
// GitHub's archive downloads (Discover, installs from a link) answer with this sample repository
const repoDir = path.join(sb, 'repo-src', 'demo-skills-main');
write(path.join(repoDir, 'skills', 'hello', 'SKILL.md'), '---\nname: hello\ndescription: Says hello in every language\n---\nHello.');
write(path.join(repoDir, 'skills', 'review', 'SKILL.md'), '---\nname: review\ndescription: >\n  Reviews a change\n  line by line\n---\nReview.');
write(path.join(repoDir, 'README.md'), 'not a skill');
const repoZip = path.join(sb, 'repo.zip');
execFileSync('pwsh', ['-NoProfile', '-Command', `Compress-Archive -Path '${repoDir}' -DestinationPath '${repoZip}' -Force`]);
const codeloadHits = [];
let latestVersion = '9.9.9';
const codeload = http.createServer((req, res) => {
  // a newer Harness Manager release, for the update check
  if (req.url === '/latest.json') { res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ version: latestVersion, notes: 'Faster limits.', pub_date: '2026-11-01T00:00:00Z', platforms: { 'windows-x86_64': { signature: 'x', url: 'https://example.invalid/setup.exe' } } })); }
  codeloadHits.push(req.url); res.writeHead(200, { 'content-type': 'application/zip' }); res.end(fs.readFileSync(repoZip)); });
await new Promise((r) => codeload.listen(0, '127.0.0.1', r));
const env = {
  ...process.env,
  HRM_GITHUB_CODELOAD: `http://127.0.0.1:${codeload.address().port}`,
  // the debug build accepts a plain-http release; the installed (release) build does not, so it skips that test
  // (with HRM_UPDATE_DRY the automatic install is a dry run that looks every second: nothing is downloaded or installed)
  ...(process.env.HRM_E2E_APP_DIR ? {} : { HRM_UPDATE_URL: `http://127.0.0.1:${codeload.address().port}/latest.json`, HRM_UPDATE_DRY: '1' }),
  // Launch at sign-in writes here, never to the real Run key
  HRM_AUTOSTART_KEY: `Software\\HarnessManagerTest-${process.pid}\\Run`,
  HRM_HOME: data, HRM_PROFILES_HOME: home, HRM_CRED_PREFIX: prefix, HRM_AGY_CRED: `${prefix}-agylive`,
  HRM_TERMINAL_LOG: termLog, HRM_URL_LOG: urlLog, HRM_PRICING_FILE: pricing, FAKE_RUN_LOG: runLog, FAKE_WAIT_CODE: '1', FAKE_EMAIL: 'alex@example.com',
  ...(process.env.HRM_E2E_APP_DIR ? {} : { HRM_EXE: path.join(target, 'hrm.exe') }),
  // not there, so no test depends on whether this computer has VS Code; the test of it puts a file here
  HRM_BIN_CODE: path.join(bin, 'code.cmd'),
  HRM_BIN_CLAUDE: path.join(bin, 'claude.exe'), HRM_BIN_CODEX: path.join(bin, 'codex.exe'), HRM_BIN_OPENCODE: path.join(bin, 'opencode.exe'), HRM_BIN_AGY: path.join(bin, 'agy.exe'), HRM_BIN_PI: path.join(bin, 'pi.exe'), HRM_BIN_OMP: path.join(bin, 'omp.exe'), HRM_BIN_GROK: path.join(bin, 'grok.exe'),
};
delete env.CLAUDE_CONFIG_DIR; delete env.ANTHROPIC_API_KEY; delete env.CODEX_HOME;
const hrm = (...args) => execFileSync(path.join(appDir, 'hrm.exe'), args, { env, encoding: 'utf8' });
const readLines = (f) => (fs.existsSync(f) ? fs.readFileSync(f, 'utf8').trim().split('\n').filter(Boolean).map((l) => JSON.parse(l)) : []);
/** What the tool got at the last launch of an account, found by the account's folder: the log's last line may be
 * another launch's (a tool an earlier test left running when it stopped its hrm run writes its line when it ends). */
const lastRun = (name) => {
  const l = readLines(runLog).filter((l) => l.env && (l.env.CLAUDE_CONFIG_DIR || '').endsWith(name)).pop();
  assert.ok(l, `a launch of ${name} in the run log`);
  return l.env;
};

// fixtures: a main Claude profile with a session in a git repository, a main Codex profile with a rollout
const now = new Date().toISOString();
const repo = path.join(home, 'Projects', 'platform-gitops');
write(path.join(repo, '.git', 'config'), '[remote "origin"]\n\turl = git@github.com:example/platform-gitops.git\n');
fs.mkdirSync(path.join(repo, 'apps'), { recursive: true });
write(path.join(home, '.claude', 'CLAUDE.md'), '# main instructions');
write(path.join(home, '.claude', 'skills', 'pdf', 'SKILL.md'), 'pdf');
const jl = (a) => a.map((x) => JSON.stringify(x)).join('\n') + '\n';
write(path.join(home, '.claude', 'projects', 'p', 's-main-1.jsonl'), jl([
  { type: 'user', sessionId: 's-main-1', cwd: repo, timestamp: now, message: { role: 'user', content: 'Add a Longhorn backup target for staging' } },
  { type: 'assistant', sessionId: 's-main-1', cwd: repo, timestamp: now, message: { id: 'm1', model: 'claude-opus-5-5', usage: { input_tokens: 1200, output_tokens: 300 }, content: [{ type: 'thinking', thinking: '' }, { type: 'tool_use', id: 't1', name: 'Edit', input: { file_path: 'apps/longhorn/values-staging.yaml', old_string: 'a', new_string: 'b' } }] } },
  { type: 'user', sessionId: 's-main-1', cwd: repo, timestamp: now, message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: 't1', content: 'ok' }] }, toolUseResult: { filePath: 'apps/longhorn/values-staging.yaml', structuredPatch: [{ oldStart: 1, oldLines: 1, newStart: 1, newLines: 2, lines: ['-backupTarget: ""', '+backupTarget: s3://longhorn-backups@us-east-1/', '+backupTargetCredentialSecret: minio'] }] } },
  { type: 'assistant', sessionId: 's-main-1', cwd: repo, timestamp: now, message: { id: 'm2', model: 'claude-opus-5-5', usage: { input_tokens: 10, output_tokens: 5 }, content: [{ type: 'tool_use', id: 't2', name: 'Bash', input: { command: 'argocd app sync longhorn-staging' } }] } },
  { type: 'user', sessionId: 's-main-1', cwd: repo, timestamp: now, message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: 't2', is_error: true, content: 'rpc error: code = Unavailable desc = connection closed' }] } },
  { type: 'assistant', sessionId: 's-main-1', cwd: repo, timestamp: now, message: { id: 'm3', model: 'claude-opus-5-5', usage: { input_tokens: 1, output_tokens: 40 }, content: [{ type: 'text', text: 'The staging backup target now points at the `longhorn-backups` bucket.\n\n## What changed\n\n- `values-staging.yaml`: new backup target\n- ArgoCD synced after a retry' }] } },
  { type: 'ai-title', aiTitle: 'Longhorn backup target for staging', sessionId: 's-main-1' },
]));
// a server Claude Code already has: in the list from launch, without an Import click
write(path.join(home, '.claude.json'), JSON.stringify({ mcpServers: { pre: { type: 'stdio', command: 'mcp-pre' } } }));
const rollout = jl([
  { type: 'session_meta', timestamp: now, payload: { id: 'cx-1', cwd: path.join(repo, 'apps') } },
  { type: 'turn_context', timestamp: now, payload: { model: 'gpt-6' } },
  { type: 'event_msg', timestamp: now, payload: { type: 'user_message', message: 'Bump ArgoCD and fix the sync waves' } },
  { type: 'response_item', timestamp: now, payload: { type: 'message', role: 'assistant', content: [{ type: 'output_text', text: 'Bumped.' }] } },
  { type: 'token_usage_record', timestamp: now, payload: { response_id: 'r1', usage: { input_tokens: 900, cached_input_tokens: 400, output_tokens: 80 } } },
  { type: 'event_msg', timestamp: now, payload: { type: 'token_count', info: { total_token_usage: { total_tokens: 980 } }, rate_limits: { primary: { used_percent: 21, window_minutes: 10080, resets_at: Math.floor(Date.now() / 1000) + 3 * 86400 } } } },
]);
write(path.join(home, '.codex', 'sessions', '2026', '11', '01', 'rollout-2026-11-01T10-00-00-cx-1.jsonl.zst'), zlib.zstdCompressSync(Buffer.from(rollout)));
const b64 = (o) => Buffer.from(JSON.stringify(o)).toString('base64url');
write(path.join(home, '.codex', 'auth.json'), JSON.stringify({ auth_mode: 'chatgpt', tokens: { id_token: `${b64({ alg: 'none' })}.${b64({ email: 'alex@example.org', 'https://api.openai.com/auth': { chatgpt_plan_type: 'pro' } })}.sig` } }));
// OpenCode: its SQLite database with one session
{
  const { DatabaseSync } = await import('node:sqlite');
  fs.mkdirSync(path.join(home, '.config', 'opencode'), { recursive: true });
  const ocDir = path.join(home, '.local', 'share', 'opencode');
  fs.mkdirSync(ocDir, { recursive: true });
  const db = new DatabaseSync(path.join(ocDir, 'opencode.db'));
  db.exec(`create table session(id text, parent_id text, title text, directory text, time_created int, time_updated int, time_archived int, tokens_input int, tokens_output int, model text);
    create table message(id text, session_id text, time_created int, time_updated int, data text);
    create table part(id text, message_id text, session_id text, time_created int, time_updated int, data text);`);
  const t = Date.now();
  db.prepare('insert into session values(?,?,?,?,?,?,?,?,?,?)').run('ses_oc1', null, 'Fix the flaky build', repo, t, t, null, 300, 40, '');
  db.prepare('insert into message values(?,?,?,?,?)').run('m_u', 'ses_oc1', t, t, JSON.stringify({ role: 'user' }));
  db.prepare('insert into message values(?,?,?,?,?)').run('m_a', 'ses_oc1', t + 1, t + 1, JSON.stringify({ role: 'assistant', modelID: 'glm-5', time: { created: t, completed: t + 5 }, tokens: { input: 300, output: 40, reasoning: 0, cache: { read: 0, write: 0 } }, path: { cwd: repo } }));
  db.prepare('insert into part values(?,?,?,?,?,?)').run('p1', 'm_u', 'ses_oc1', t, t, JSON.stringify({ type: 'text', text: 'Fix the flaky build' }));
  db.prepare('insert into part values(?,?,?,?,?,?)').run('p2', 'm_a', 'ses_oc1', t + 1, t + 1, JSON.stringify({ type: 'tool', tool: 'bash', state: { status: 'completed', input: { command: 'cargo test --workspace' }, output: 'ok' } }));
  db.prepare('insert into part values(?,?,?,?,?,?)').run('p3', 'm_a', 'ses_oc1', t + 2, t + 2, JSON.stringify({ type: 'text', text: 'The build is stable again.' }));
  db.close();
}
// Antigravity: a conversation whose steps are protobuf, as agy stores them
{
  const { DatabaseSync } = await import('node:sqlite');
  const convDir = path.join(home, '.gemini', 'antigravity-cli', 'conversations');
  fs.mkdirSync(convDir, { recursive: true });
  const db = new DatabaseSync(path.join(convDir, 'agy-conv-1.db'));
  db.exec('create table steps(idx integer, step_type integer, status integer, step_payload blob)');
  const pb = (text) => { const b = Buffer.from(text); return Buffer.concat([Buffer.from([0x0a, b.length]), b]); };
  db.prepare('insert into steps values(?,?,?,?)').run(0, 14, 3, pb('Explain the release script'));
  db.prepare('insert into steps values(?,?,?,?)').run(1, 15, 3, pb('It builds hrm.exe and the installer.'));
  db.close();
}
write(path.join(home, 'my-skill', 'SKILL.md'), '---\nname: my-skill\n---\nDo things');

// ---------- driving the window: Playwright over the WebView2 DevTools protocol ----------
// (Microsoft's documented way to automate WebView2 apps; the app is started with remote debugging on.)
let page;
/** What the watcher below reported: "where: the element that sticks out", once each. */
const wide = [], dialogs = new Set(), dlgForm = [];
// Any box that scrolls (a dialog, the page, a pane) and is wider than its frame logs where and what sticks out; a
// row of a long folder path once pushed Start in a folder's button out of its dialog this way.
const WIDE_WATCH = `if (!window.__wideWatch) {
  window.__wideWatch = true;
  const said = new Set(), log = (m) => { if (!said.has(m)) { said.add(m); console.log(m); } };
  const say = (e) => e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + (e.dataset.testid ? '[' + e.dataset.testid + ']' : '') + [...e.classList].slice(0, 2).map((c) => '.' + c).join('');
  const check = () => {
    for (const d of document.querySelectorAll('.modal-card')) {
      const name = d.getAttribute('aria-label') || d.querySelector('h2')?.textContent || '?';
      log('HRM-DLG ' + name);
      // every dialog the run draws is measured against the Daybook dialog (in the Harness look at the comfortable
      // size): a padded panel with the dialog's corners, the focus inside it, controls at least 28 px tall with
      // rounded corners, no text under 12 px, and the action that goes on at the right end of its foot
      const root = document.documentElement;
      if (root.dataset.brand !== 'hm' || (root.style.zoom && +root.style.zoom !== 1)) continue;
      const bad = (m) => log('HRM-DLGFORM "' + name + '": ' + m), cs = getComputedStyle(d), pal = d.classList.contains('pal');
      if (!pal && parseFloat(cs.paddingLeft) < 16) bad('padded ' + cs.paddingLeft);
      if (parseFloat(cs.borderTopLeftRadius) < 16) bad('corners of ' + cs.borderTopLeftRadius);
      // (looked at a moment later: a dialog that draws its steps again is between two drawings for a frame)
      if (!d.contains(document.activeElement)) setTimeout(() => { if (d.isConnected && !d.contains(document.activeElement)) bad('the focus is not inside it (it is on ' + (document.activeElement ? say(document.activeElement) : 'nothing') + ')'); }, 250);
      for (const e of d.querySelectorAll('button, a.btn, input:not([type=checkbox]):not([type=radio]):not([type=hidden]):not([type=range]):not([type=file]), select, textarea')) {
        const r = e.getBoundingClientRect(), s = getComputedStyle(e);
        if (!r.width || !r.height || e.closest('.b-sr')) continue;
        if (r.height < 27.5) bad(say(e) + ' is ' + Math.round(r.height) + ' px tall');
        if (parseFloat(s.borderTopLeftRadius) < 6 && !(pal && e.matches('input'))) bad(say(e) + ' has corners of ' + s.borderTopLeftRadius);
      }
      for (const e of d.querySelectorAll('*')) {
        const r = e.getBoundingClientRect();
        if (!r.width || !r.height || ![...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) continue;
        if (parseFloat(getComputedStyle(e).fontSize) < 12) bad(say(e) + ' is ' + getComputedStyle(e).fontSize + ' text');
      }
      const foot = [...d.querySelectorAll('.modal-foot button')].filter((b) => b.getBoundingClientRect().width), go = foot.filter((b) => b.matches('.btn-primary, .primary'));
      if (go.length && foot.some((b) => b.getBoundingClientRect().left > go[go.length - 1].getBoundingClientRect().left + 1 && Math.abs(b.getBoundingClientRect().top - go[0].getBoundingClientRect().top) < 8)) bad('the primary action is not the last of its foot');
    }
    for (const c of document.querySelectorAll('body *')) {
      if (c.scrollWidth <= c.clientWidth + 1 || !c.clientWidth || !/auto|scroll/.test(getComputedStyle(c).overflowX)) continue;
      const lim = c.getBoundingClientRect().left + c.clientLeft + c.clientWidth + 1;
      const out = [...c.querySelectorAll('*')].filter((d) => d.getBoundingClientRect().right > lim && d.parentElement.getBoundingClientRect().right <= lim);
      const dlg = c.closest('.modal-card');
      log('HRM-WIDE ' + (dlg ? 'dialog "' + (dlg.getAttribute('aria-label') || '') + '"' : location.hash) + ' ' + say(c) + ': ' + (out.slice(0, 2).map(say).join(', ') || '?'));
    }
  };
  let t = 0;
  // a throttle, not a debounce: a page that redraws every few ms would otherwise never be checked
  const soon = () => { if (!t) t = requestAnimationFrame(() => { t = 0; check(); }); };
  const go = () => { new MutationObserver(soon).observe(document.body, { childList: true, subtree: true, characterData: true }); addEventListener('resize', soon); };
  document.body ? go() : addEventListener('DOMContentLoaded', go);
}`;
const exec =(script, args = []) => page.evaluate(([s, a]) => new Function(s).apply(null, a), [script, args]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function waitFor(fn, what, ms = 15000) {
  const end = Date.now() + ms;
  let last;
  while (Date.now() < end) {
    try { last = await fn(); if (last) return last; } catch (e) { last = e; }
    await sleep(200);
  }
  throw new Error(`timed out waiting for ${what}${last instanceof Error ? ': ' + last.message : ''}`);
}
const $ = (css) => waitFor(async () => (await page.$(css)) || null, css);
const click = async (css) => { await $(css); await page.click(css); };
/** A double click: on a row of Sessions or Accounts it opens the item's full page (a click selects it for the pane). */
const dbl = async (css) => { await $(css); await page.dblclick(css); };
const type = async (css, t) => {
  await $(css);
  const enter = t.endsWith('\n');
  await page.fill(css, enter ? t.slice(0, -1) : t);
  if (enter) await page.press(css, 'Enter');
};
const text = async (css) => { await $(css); return page.innerText(css); };
const hasText = (css, t) => waitFor(async () => (await text(css)).includes(t), `"${t}" in ${css}`);
/** How this computer syncs, set as the page's own actions set it: 'off', or a folder (made when it is missing). */
const syncBy = async (folder) => {
  if (folder !== 'off') fs.mkdirSync(folder, { recursive: true });
  await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_set', args: arguments[0] })", [folder === 'off' ? { sync_mode: 'off' } : { sync_mode: 'folder', sync_folder: folder }]);
};
const nav = async (hash) => { await exec(`location.hash = arguments[0]`, [hash]); await sleep(400); };
/** The page at the address is the one drawn (its data read, its markup in place). */
const drawn = (what = 'the page') => waitFor(() => exec("return import('./core.js').then((c) => c.S.drawn === location.hash)"), what + ' drawn');
const shot = async (name) => page.screenshot({ path: path.join(shots, name + '.png') });
const select = async (css, value) => { await $(css); await page.selectOption(css, value); };

// ---------- run ----------
const results = [];
// HRM_E2E_ONLY=<part of a name> runs only the tests whose name has it, HRM_E2E_REPEAT times (to chase a flaky one)
async function test(name, fn) {
  const only = process.env.HRM_E2E_ONLY;
  if (only && !name.includes(only)) return;
  for (let n = 0; n < (only ? +(process.env.HRM_E2E_REPEAT || 1) : 1); n++) {
    const t0 = Date.now();
    try { await fn(); results.push([name, 'ok', Date.now() - t0]); console.log(`ok   ${name}`); }
    catch (e) {
      results.push([name, 'FAILED', Date.now() - t0, e]);
      console.log(`FAIL ${name}\n     ${e.stack.split('\n').slice(0, 3).join('\n     ')}`);
      // what the page showed, which says more than a timeout
      console.log('     page: ' + String(await exec("return document.getElementById('sheet').innerText.slice(0, 240)").catch(() => '?')).replace(/\s+/g, ' '));
      await shot('FAILED-' + name.replace(/\W+/g, '-')).catch(() => {});
    }
  }
}

const cdpPort = 9300 + (process.pid % 500);
// the app's own error output, for when its window never comes up
const appLog = path.join(work, 'app.log');
const app = spawn(path.join(appDir, 'HarnessManager.exe'), [], { env: { ...env, HRM_DEVTOOLS_PORT: String(cdpPort) }, stdio: ['ignore', fs.openSync(appLog, 'w'), fs.openSync(appLog, 'a')] });
app.on('exit', (code) => console.log(`     [app] exited with ${code}; its output: ${appLog}`));
let browser, exitCode = 1;
try {
  const { chromium } = await import('playwright-core');
  browser = await waitFor(() => chromium.connectOverCDP(`http://127.0.0.1:${cdpPort}`).catch(() => null), 'the app window', 60000);
  page = await waitFor(() => browser.contexts().flatMap((c) => c.pages()).find((p) => !p.url().startsWith('devtools')), 'the app page');
  await page.setViewportSize({ width: 1280, height: 800 }).catch(() => {});
  page.on('console', (m) => { if (m.type() === 'error') console.log('     [window] ' + m.text()); });
  page.on('pageerror', (e) => console.log('     [window] ' + e.message));
  // every dialog and page the run draws, watched for content wider than its frame (a sideways scroll bar)
  page.on('console', (m) => { const t = m.text(); if (t.startsWith('HRM-WIDE ') && !wide.includes(t.slice(9))) wide.push(t.slice(9)); if (t.startsWith('HRM-DLG ')) dialogs.add(t.slice(8)); if (t.startsWith('HRM-DLGFORM ') && !dlgForm.includes(t.slice(12))) dlgForm.push(t.slice(12)); });
  await page.addInitScript(WIDE_WATCH);
  // the window may still be loading its page when it is first reached: a script run then is lost with the old page, so it is tried again
  await waitFor(() => exec(WIDE_WATCH).then(() => true), 'the window ready for scripts', 30000);
  await waitFor(() => exec(`return !!document.querySelector('nav.nav a')`), 'the window drawn');
  await exec(`localStorage.setItem('hm.firstrun', '1'); document.querySelector('[data-testid=firstrun-later]')?.click();`);

  await test('today: the greeting with one status sentence and the totals, the parts in their order, the roster, the year clock, reply timing and the request log', async () => {
    await $('[data-testid=heatmap]');
    assert.equal(await exec("return document.querySelectorAll('[data-testid=heatmap] .yc-cell').length"), 371, '53 weeks of days on the year clock');
    // the head: the greeting is the page's h1, one status sentence under it; at the right the totals: what waits, what
    // runs, and the tokens of the range with their cost at list prices and the share read from cache, which lead to Usage
    const head = await exec(`const q = (s) => document.querySelector(s); return { h1: q('[data-testid=page-title]').textContent, status: q('[data-testid=page-status]').textContent,
      figs: ['fig-waiting', 'fig-running', 'kpi-tokens', 'kpi-cost', 'kpi-hit', 'range-pick'].every((t) => !!q('.page-head .actions [data-testid=' + t + ']')), usage: [q('[data-testid=usage-link]').getAttribute('href'), q('[data-testid=spark]').getAttribute('href'), q('[data-testid=spark]').querySelectorAll('rect').length],
      waiting: q('[data-testid=fig-waiting] b').textContent };`);
    assert.ok(/^Good (morning|afternoon|evening)$/.test(head.h1), 'the greeting: ' + head.h1);
    assert.ok(/^Nothing is waiting for you\. .*\.$/.test(head.status) || /(used up|run out)/.test(head.status), 'one status sentence: ' + head.status);
    assert.ok(head.figs, 'the totals and the range sit in the head');
    assert.deepEqual(head.usage, ['#usage', '#usage', 7], 'the tokens lead to Usage, and so do the bars of the last seven days');
    assert.equal(head.waiting, '0', 'nothing waits');
    await hasText('[data-testid=kpi-cost]', '$0.01');
    await hasText('[data-testid=kpi-tokens]', 'tokens');
    await hasText('[data-testid=kpi-hit]', 'cached');
    // one screen, session-first: what waits for you, the shelf, the sessions; the New session panel at the right
    assert.deepEqual(await exec("return [...document.querySelector('.td-left').children].map((e) => e.dataset.testid)"), ['waiting', 'shelf', 'today-sessions'], 'the left column, in this order');
    // (Resets this week stands after Needs attention whenever an account has an open week: its own test covers it)
    assert.deepEqual(await exec("return [...document.querySelectorAll('.td-grid h2')].map((h) => h.textContent).filter((t) => t !== 'Resets this week')"), ['Needs attention', 'Running now', 'Pick up where you left off', 'New session'], 'the sections, in this order');
    await hasText('[data-testid=waiting]', 'Nothing is waiting for you');
    await $('[data-testid=running-now]');
    await $('[data-testid=attention]');
    // the New session panel: the roster with every account, Start as the page's one primary, Start in folder… beside it
    await hasText('[data-testid=use-next]', 'codex-main');
    await $('[data-testid=use-next] [data-testid=start-best]');
    assert.equal(await exec("return document.querySelectorAll('#sheet .btn.primary').length"), 1, 'one primary on the page');
    await click('[data-testid=start-folder]');
    await $('[data-testid=sd-dir]');
    await click('.dlg .dh [data-act=dialog-close]');
    // a row of the roster: the account, its state in words, and its limits as block meters of what is left
    await $('[data-testid=lane-codex-main]');
    assert.equal(await exec("return document.querySelector('[data-testid=lane-codex-main] .meter .m-v').textContent"), '79% left', 'the meter says what is left');
    await hasText('[data-testid=lane-codex-main] .meter .m-l', 'Week');
    assert.equal(await exec("return document.querySelector('[data-testid=lane-codex-main] .meter').getAttribute('aria-label')"), 'Week, 79% left', 'and says it to a screen reader');
    await hasText('[data-testid=verdict-codex-main]', 'Has room');
    assert.ok((await exec("return document.querySelector('[data-testid=lane-codex-main]').title")).includes('Lasts until'), 'how long it lasts is on hover');
    // the latest replies carry no tokens-per-second; Request log opens the whole log in a dialog, every number column right-aligned
    await hasText('[data-testid=latest-replies]', 'claude-opus-5-5');
    assert.ok(!(await exec("return document.querySelector('[data-testid=latest-replies] thead').textContent.includes('Speed')")), 'no speed column on Today');
    await click('[data-testid=request-log-open]');
    await $('[data-testid=request-log] tbody tr');
    const off = await exec(`const t = document.querySelector('[data-testid=request-log]'); const r = t.querySelector('tbody tr');
      return [...t.querySelectorAll('thead th.num')].map((th) => Math.abs(th.getBoundingClientRect().right - r.children[th.cellIndex].getBoundingClientRect().right));`);
    assert.ok(off.length === 6 && off.every((d) => d < 1), 'number headers aligned: ' + off);
    await $('[data-testid=request-log] [data-testid=ttft]');
    await waitFor(async () => (await exec("return document.querySelectorAll('[data-testid=request-log] tbody tr').length")) === 5, 'five requests');
    await hasText('[data-testid=request-log]', 'claude-opus-5-5');
    await exec("document.querySelector('[data-act=dialog-close]').click()");
    await waitFor(async () => !(await exec("return !!document.querySelector('[data-testid=request-log]')")), 'the log closed');
    // the year clock shades today
    await waitFor(async () => (await exec("return document.querySelectorAll('[data-testid=heatmap] .yc-cell:not(.lv-0)').length")) > 0, 'today shaded');
    await shot('00-home');
    // a tool in the replies' head shows that tool's replies; Antigravity too (it keeps no usage logs, so it has none)
    await click('[data-testid=tool-codex]');
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=tool-codex]').getAttribute('aria-pressed')")) === 'true', 'Codex picked');
    await click('[data-testid=tool-agy]');
    await hasText('[data-testid=latest-replies]', 'No replies in this range.');
    await click('[data-testid=tool-all]');
    await hasText('[data-testid=latest-replies]', 'claude-opus-5-5');
    await $('[data-testid=lane-claude-main]');
    // no Limits panel and no rings in the rail: the rings are the tray popup's
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=limits], aside.rail [data-testid=nav-limits]')")), 'no Limits panel, no rings in the rail');
    await hasText('[data-testid=activity]', 'Activity, 53 weeks');
    // the range is one small choice beside the totals; they follow it
    await click('[data-testid=range-pick]');
    await click('[data-testid=range-7d]');
    await waitFor(async () => (await text('[data-testid=range-pick]')).startsWith('7 d'), '7 days picked');
    await hasText('.td-tok .l', 'in 7 days');
    await hasText('[data-testid=kpi-tokens]', 'tokens');
    await exec("document.querySelector('[data-testid=activity]').scrollIntoView()");
    await shot('00c-overview-panels');
    await click('[data-testid=range-pick]');
    await click('[data-testid=range-today]');
    await waitFor(async () => (await text('[data-testid=range-pick]')).startsWith('Today'), 'today again');
    // limits as what is left or what is used: one compact choice at the foot of the panel, saved as the setting
    await click('[data-testid=used-pick]');
    await click('[data-testid=used-used]');
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=lane-codex-main] .meter .m-v').textContent")) === '21% used', 'the meters say what is used');
    await click('[data-testid=used-pick]');
    await click('[data-testid=used-left]');
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=lane-codex-main] .meter .m-v').textContent")) === '79% left', 'and what is left again');
    // a row picked in the roster is the account Start is for, and the panel says about it; Escape lets it go
    const rec = await text('[data-testid=use-name]');
    const other = await exec("const rec = arguments[0]; return [...document.querySelectorAll('[data-testid=roster] .td-unit')].find((u) => u.dataset.name !== rec).dataset.name", [rec]);
    assert.equal(await exec("return document.querySelector('[data-testid=roster] [aria-pressed=true]').dataset.name"), rec, 'the recommended account is the one picked at first');
    assert.equal(await exec("return document.querySelectorAll('[data-testid=roster] [data-testid=use-rec]').length"), 1, 'and one row is marked Recommended');
    const picked = await exec(`document.querySelector('[data-testid="lane-${other}"]').click(); ` + "const q = (s) => document.querySelector(s); return [q('[data-testid=roster] [aria-pressed=true]').dataset.name, q('.td-gorow').firstElementChild.dataset.name, q('[data-testid=why]').textContent, q('[data-testid=use-back]').textContent]");
    assert.deepEqual(picked.slice(0, 2), [other, other], 'the row is pressed and the panel\'s button (Start, or Log in) is for it');
    assert.ok(picked[2].includes(`About ${other}.`) && picked[3] === `Recommended: ${rec}`, 'the panel says about it, and names the recommended one: ' + picked[2]);
    // a double-click on an account renames nothing: the rename box is for a project's name only
    await page.dblclick(`[data-testid="lane-${other}"] .u-name`);
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=rename-input]')")), 'no rename box on an account row');
    await page.keyboard.press('Escape');
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=roster] [aria-pressed=true]').dataset.name")) === rec, 'the recommended account again');
    // the folder: none until one is chosen; the menu offers the pinned projects, any folder, and none
    assert.equal(await text('[data-testid=new-dir]'), 'No folder chosen');
    await click('[data-testid=new-dir-change]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('.menu [role=menuitem]')].slice(-2).map((b) => [b.dataset.testid, b.classList.contains('on')].join())"), ['dir-choose,false', 'dir-none,true']);
    await page.keyboard.press('Escape');
  });

  // The drawing's sample data (design/variations/daybook), answered in place of the backend's, so Today is measured,
  // and photographed, in the state the drawing shows: eight accounts on four tools, four sessions on two computers, three
  // that ended, two pinned projects, one tool with an update. `long` adds an account whose name, plan and limits are long.
  // A start and an answer are recorded (window.__ovCalls), not made: the sample's accounts are not the backend's.
  const sampleOn = (opts = {}) => exec(`
    const t = window.__TAURI__, real = window.__ovReal || t.core, opts = arguments[0], H = 3600e3, now = Date.now();
    window.__ovReal = real; window.__ovCalls = [];
    const tier = (id, label, left, hours) => ({ id, label, used: 100 - left, resets_at: hours ? now + hours * H : null });
    const acct = (p, name, harness, o = {}) => ({ ...p, name, label: name, harness, kind: 'subscription', main: false, home: 'C:/Users/alex/.' + name, expected_email: null, email_mismatch: false, route: null, running: [],
      ...o, identity: { ...p.identity, logged_in: true, needs_login: false, plan: null, email: 'alex@example.com', ...(o.identity || {}) }, quota: o.tiers ? { tiers: o.tiers, fetched_at: now - 60000 } : null });
    const run = (id, dir, min) => ({ pid: 1000 + min, session_id: id, cwd: 'C:/Projects/' + dir, started_at: now - min * 60000 });
    const profiles = (p) => [
      acct(p, 'work-max', 'claude', { identity: { plan: 'Max 20x' }, tiers: [tier('session', '5-hour', 64, 2.17), tier('week', 'Week', 41, 66.9), tier('week_fable', 'Week · Fable', 35, 66.9)], running: [run('s1', 'platform-gitops', 72), run('s2', 'platform-gitops', 24)] }),
      acct(p, 'claude-main', 'claude', { main: true, identity: { plan: 'Max 5x' }, tiers: [tier('session', '5-hour', 100, 0), tier('week', 'Week', 78, 122), tier('week_fable', 'Week · Fable', 80, 122)] }),
      acct(p, 'client-acme', 'claude', { identity: { needs_login: true } }),
      acct(p, 'team-ci', 'claude', { kind: 'api_key' }),
      acct(p, 'codex-main', 'codex', { main: true, identity: { plan: 'ChatGPT Pro' }, tiers: [tier('session', '5-hour', 90, 4), tier('week', 'Week', 0, 1.03)] }),
      acct(p, 'codex-personal', 'codex', { identity: { plan: 'Plus' }, tiers: [tier('session', '5-hour', 100, 0), tier('week', 'Week', 88, 144)], running: [run('s4', 'web-console', 6)] }),
      acct(p, 'opencode-main', 'opencode', { main: true }),
      acct(p, 'agy-main', 'agy', { main: true, identity: { plan: 'Google AI Pro' }, tiers: [tier('session', '5-hour', 100, 5), tier('week', 'Week', 100, 167.99)] }),
      ...(opts.long ? [acct(p, 'agy-with-a-very-long-account-name', 'agy', { identity: { plan: 'Google AI Ultra for Business, annual' }, tiers: [tier('session', '5-hour', 70, 3), tier('week', 'Week', 60, 100),
        tier('g1', 'Week · Gemini 3 Pro High and Low thinking', 55, 100), tier('g2', 'Week · Gemini 3 Flash and Flash Lite', 90, 100), tier('g3', 'Week · Claude models through Antigravity', 20, 100)] })] : []),
    ];
    const titles = { s1: ['work-max', 'Longhorn backup target for staging', 'platform-gitops'], s2: ['work-max', 'Bump ArgoCD and fix the sync waves', 'platform-gitops'], s3: ['claude-main', 'Invoice export: totals off by one cent', 'billing-api'], s4: ['codex-personal', 'Fix the flaky build', 'web-console'] };
    const D = 24 * H, ended = [
      { id: 'e1', harness: 'claude', profile: 'claude-main', title: 'Add retry to the webhook sender', cwd: 'C:/Projects/billing-api', project_key: 'k-billing-api', project_name: 'billing-api', messages: 14, last_active_at: now - D, device: 'pc-here' },
      { id: 'e2', harness: 'agy', profile: 'agy-main', title: 'Explain the release script', cwd: '', project_key: '', project_name: '', messages: 2, last_active_at: now - 2 * D, device: 'pc-here' },
      { id: 'e3', harness: 'codex', profile: 'codex-main', title: 'Migrate the settings page to tabs', cwd: 'C:/Projects/web-console', project_key: 'k-web-console', project_name: 'web-console', messages: 31, last_active_at: now - 3 * D, device: 'pc-laptop', device_name: 'LAPTOP', resumable: true }];
    const fake = {
      state: (r) => ({ ...r, computer: 'WORKSTATION', app_updates: 1, settings: { ...r.settings, hidden_tools: ['pi', 'omp'], quota_display: 'left', theme: opts.theme || r.settings.theme, brand: opts.brand || r.settings.brand, text_size: opts.size || r.settings.text_size }, profiles: profiles(r.profiles[0]) }),
      home: (r) => ({ ...r, dash: { ...r.dash, cur: { ...r.dash.cur, tokens: 48200000, requests: 10472, cost: 61.4, hit: 0.94 },
        forecast: { 'work-max|week': { runs_out: r.dash.now + 45.25 * H, at_reset: 130 }, 'work-max|week_fable': { runs_out: r.dash.now + 50 * H, at_reset: 120 } } } }),
      usage: (r) => ({ ...r, accounts: [{ key: 'team-ci', cost: 4.2, tokens: 1 }] }),
      // the sessions open now (their titles and projects), or the latest ones: three that ended
      sessions: (r, a) => (a && a.filter && a.filter.open ? { total: 4, groups: [{ key: 'g', sessions: Object.entries(titles).map(([id, [profile, title, project_name]]) => ({ id, profile, title, project_name, project_key: 'k-' + project_name, open: true })) }] } : { total: 3, groups: [{ key: 'g', sessions: ended }] }),
      projects: () => ['platform-gitops', 'billing-api', 'web-console'].map((name, i) => ({ key: 'k-' + name, name, root: 'C:/Projects/' + name, pinned: i < 2, live: i === 0 ? 2 : 0 })),
      computers_status: (r) => ({ ...r, mode: 'folder', this: { id: 'pc-here', name: 'WORKSTATION' }, peers: [{ id: 'pc-laptop', name: 'LAPTOP', last_seen: now - 60000, running: [{ session_id: 's3', cwd: 'C:/Projects/billing-api', profile: 'claude-main', started_at: now - 41 * 60000 }] }] }),
      apps: (r) => ({ ...r, apps: r.apps.map((a) => (a.id === 'codex' ? { ...a, path: a.path || 'codex.exe', version: '0.169.0' } : a)), latest: { at: now, versions: { codex: '0.170.0' }, errors: {} } }),
    };
    const held = ['start', 'answer'];
    t.core = { ...real, invoke: (cmd, a, o) => (a && held.includes(a.op) ? (window.__ovCalls.push([a.op, a.args]), Promise.resolve(true)) : real.invoke(cmd, a, o).then((r) => (a && fake[a.op] ? fake[a.op](r, a.args) : r))) };`, [opts]);
  const sampleOff = () => exec("if (window.__ovReal) { window.__TAURI__.core = window.__ovReal; window.__ovReal = null; } localStorage.removeItem('hm.usenext'); return import('./core.js').then((c) => { if ((c.S.needs || []).some((r) => r.run === 'sample-run')) c.drawNeeds([]); return c.call('projects', { days: 30 }).then(c.drawPins); });");
  /** Today drawn from the answers in force now: the sample's, or the backend's again. (Without a visit to
   * another page: the first-run report is said on the first visit to Accounts, which a later test makes.) */
  const overview = async () => { await exec("if (location.hash !== '#home') location.hash = '#home'; return import('./core.js').then((c) => c.render())"); await drawn('Today'); };
  /** A click and what the page shows right after it, in one turn of the page: a choice that only changes what is
   * shown is drawn at once from what was last read, where one that reads the backend again would not be drawn yet. */
  const clickNow = (css, read) => exec(`document.querySelector(arguments[0]).click(); ${read}`, [css]);
  /** The tool the recommendation is for, chosen in its menu. */
  const useTool = async (tool, read = '') => { await click('[data-testid=use-pick]'); return clickNow(`.menu [data-testid=use-${tool}]`, read); };
  /** A value inside a quoted attribute selector. */
  const cssq = (s) => String(s).replace(/["\\]/g, '\\$&');
  // how many of the sample's eight accounts stand whole in the roster at 1280 × 800 without scrolling it
  const ROSTER_WHOLE = 8;

  await test('today: a session that ended is picked up again; Pin project on its row puts the project on the shelf, whose chip opens its sessions, starts a new one there and unpins', async () => {
    await overview();
    await $('[data-testid=pick-up] [data-testid=end-row]');
    // the sessions that ended, newest first: the title opens the session, Resume continues it in a terminal
    const rows = await exec(`return [...document.querySelectorAll('[data-testid=pick-up] [data-testid=end-row]')].map((r) => ({ title: r.querySelector('.td-t').textContent, href: r.querySelector('.td-t').getAttribute('href'), sub: r.querySelector('.s').textContent,
      state: r.querySelector('.td-st').textContent, acts: [...r.querySelectorAll('button')].map((b) => [b.textContent, b.dataset.act].join('|')), key: (r.querySelector('[data-act=project-pin]') || { dataset: {} }).dataset.key || '' }));`);
    assert.ok(rows.length >= 1 && rows.length <= 5, 'five at most: ' + rows.length);
    assert.ok(rows.every((r) => r.href.startsWith('#session?profile=') && /^Ended /.test(r.state)), 'each opens its session and says when it ended: ' + JSON.stringify(rows[0]));
    assert.ok(rows.every((r) => r.acts.some((a) => a === 'Resume|resume' || a === 'Resume here|resume-here')), 'each resumes: ' + JSON.stringify(rows.map((r) => r.acts)));
    assert.ok(rows.every((r) => !!r.key === !r.sub.startsWith('No folder')), 'Pin project on every row but a session without a folder: ' + JSON.stringify(rows.map((r) => [r.sub, r.key])));
    const row = rows.find((r) => r.key && r.acts.includes('Pin project|project-pin'));
    assert.ok(row, 'a session with a folder offers Pin project: ' + JSON.stringify(rows));
    await hasText('[data-testid=shelf]', 'Nothing pinned yet');
    // Pin project: the chip appears on the shelf, and the row says Unpin
    const pin = `[data-testid=pick-up] [data-act=project-pin][data-key="${cssq(row.key)}"]`, chip = `[data-testid="shelf-${cssq(row.key)}"]`;
    const pinState = () => exec("const b = document.querySelector(arguments[0]); return b.getAttribute('aria-pressed') + '|' + b.textContent", [pin]);
    await click(pin);
    await $(chip);
    await waitFor(async () => (await pinState()) === 'true|Unpin', 'the row says Unpin');
    assert.ok(await exec("return import('./core.js').then((c) => c.call('projects', { days: 30 })).then((l) => l.some((p) => p.key === arguments[0] && p.pinned))", [row.key]), 'pinned in the core');
    const c = await exec(`const c = document.querySelector(arguments[0]); return { href: c.querySelector('.pin-main').getAttribute('href'), parts: [...c.children].map((e) => e.tagName + ':' + (e.getAttribute('aria-label') || e.textContent.trim())), dir: c.querySelector('.pin-new').dataset.dir };`, [chip]);
    assert.equal(c.href, '#sessions?project=' + encodeURIComponent(row.key), 'the chip leads to the project\'s sessions');
    assert.ok(c.parts.length === 3 && c.parts[1].startsWith('BUTTON:New session in ') && c.parts[2].startsWith('BUTTON:Unpin '), 'its sessions, New, Unpin: ' + c.parts);
    await page.mouse.move(700, 22);
    await shot('00g-today-shelf');
    // the folder menu of the New session panel offers the pinned project; chosen, Start says where
    await click('[data-testid=new-dir-change]');
    await click(`.menu [data-testid="dir-pin-${cssq(row.key)}"]`);
    await waitFor(async () => (await text('[data-testid=new-dir]')) === c.dir, 'the folder is the project\'s');
    assert.ok(/^Start .+ in .+$/.test((await text('[data-testid=start-best]')).trim()), 'Start says the folder: ' + (await text('[data-testid=start-best]')));
    await click('[data-testid=new-dir-change]');
    await click('.menu [data-testid=dir-none]');
    await waitFor(async () => (await text('[data-testid=new-dir]')) === 'No folder chosen', 'no folder again');
    // New: the New session dialog, in the project's folder
    await click(`${chip} .pin-new`);
    await waitFor(async () => (await text('[data-testid=np-dir]')) === c.dir, 'the dialog names the project\'s folder');
    await click('.dlg .dh [data-act=dialog-close]');
    // Unpin on the chip: it leaves the shelf, and the row offers Pin project again
    await click(`${chip} .pin-x`);
    await waitFor(async () => !(await exec('return !!document.querySelector(arguments[0])', [chip])), 'the chip gone');
    await waitFor(async () => (await pinState()) === 'false|Pin project', 'the row says Pin project again');
    // and Unpin on a row does the same
    await click(pin);
    await $(chip);
    await waitFor(async () => (await pinState()) === 'true|Unpin', 'pinned from the row again');
    await click(pin);
    await waitFor(async () => !(await exec('return !!document.querySelector(arguments[0])', [chip])), 'unpinned from the row');
    await hasText('[data-testid=shelf]', 'Nothing pinned yet');
  });

  await test('today: the tool the recommendation is for changes it, and the choice is remembered', async () => {
    await sampleOn();
    try {
      await overview();
      // across every tool: the account with the most room; the menu offers Any and each tool that has an account, by its icon
      await hasText('[data-testid=use-name]', 'agy-main');
      await click('[data-testid=use-pick]');
      assert.deepEqual(await exec("return [...document.querySelectorAll('.menu [role=menuitem]')].map((b) => b.dataset.testid + ':' + (b.querySelector('img.ticon')?.getAttribute('src') || b.textContent))"),
        ['use-any:Any tool', 'use-claude:icons/claude.svg', 'use-codex:icons/codex.svg', 'use-opencode:icons/opencode.svg', 'use-agy:icons/agy.svg'], 'Any, then each tool that has an account, with its official icon');
      // one tool: its own best account, marked in the roster and picked, with why in words, Start and one runner-up, drawn without a new read
      const c = await clickNow('.menu [data-testid=use-claude]', `const q = (s) => document.querySelector('[data-testid=use-next] ' + s), row = q('[data-testid=lane-claude-main]');
        return { name: q('[data-testid=use-name]').textContent, why: q('[data-testid=use-why]').textContent, runner: q('[data-testid=use-runner]').textContent.replace(/\\s+/g, ' ').trim(), tags: [...row.querySelectorAll('.tag-rec, .tag-main')].map((p) => p.textContent), pressed: row.getAttribute('aria-pressed'),
          start: q('[data-testid=start-best]').dataset.name, go: q('[data-testid=start-best]').textContent.trim(), folder: q('[data-testid=start-folder]').getAttribute('aria-label'), pick: q('[data-testid=use-pick]').textContent, icon: row.querySelector('img').getAttribute('src'), primary: document.querySelectorAll('#sheet .btn.primary').length,
          recs: document.querySelectorAll('[data-testid=use-rec]').length, title: row.title };`);
      assert.equal(c.name, 'claude-main', 'the Claude Code account with the most room');
      assert.equal(c.why, 'It has the most room of your Claude Code accounts: 78% of the week left, and it lasts until its reset.', 'why, in words');
      assert.ok(/^Runner-up work-max 41% left · ≈ out \w+$/.test(c.runner), 'one runner-up line: ' + c.runner);
      assert.deepEqual(c.tags, ['Recommended', 'main'], 'marked Recommended, and that it is the main profile');
      assert.ok(c.title.startsWith('claude-main: Claude Code, Max 5x, the main profile. Lasts until'), 'its tool, its plan and how long it lasts on hover: ' + c.title);
      assert.deepEqual([c.start, c.go, c.pressed, c.folder, c.pick, c.icon, c.primary, c.recs], ['claude-main', 'Start Claude Code', 'true', 'Start in folder…', 'Claude Code▾', 'icons/claude.svg', 1, 1], 'Start is the one primary button, for the account picked; Start in folder… beside it');
      // the page in the drawing's state, for review beside design/variations/daybook/shots/home.png
      await page.mouse.move(700, 22);
      await sleep(300);
      await shot('00a-overview-sample-light');
      await sampleOn({ theme: 'dark' });
      await overview();
      await waitFor(async () => (await exec('return getComputedStyle(document.body).backgroundColor')) === 'rgb(22, 22, 29)', 'the dark theme');
      await sleep(300);
      await shot('00b-overview-sample-dark');
      // and in VektraGrid, light and dark, and at the Large text size
      for (const [name, o] of [['00d-overview-sample-vg-light', { brand: 'vg' }], ['00e-overview-sample-vg-dark', { brand: 'vg', theme: 'dark' }], ['00f-overview-sample-large', { size: 'large' }]]) {
        await sampleOn(o);
        await overview();
        await sleep(300);
        await shot(name);
      }
      await sampleOn();
      await overview();
      // another tool, and the choice is kept for the next visit
      assert.equal(await useTool('codex', "return document.querySelector('[data-testid=use-name]').textContent"), 'codex-personal', 'the Codex account with the most room');
      assert.equal(await exec("return localStorage.getItem('hm.usenext')"), 'codex', 'remembered');
      await overview();
      await hasText('[data-testid=use-name]', 'codex-personal');
      // a tool whose plans have no limits to read: its account, with that reason
      assert.deepEqual(await useTool('opencode', "return [document.querySelector('[data-testid=use-name]').textContent, document.querySelector('[data-testid=use-why]').textContent]"), ['opencode-main', 'It has no plan limits to run out.']);
      // "5h first" is the rule it always was (the 5-hour window that resets soonest with half its room left), among the chosen tool's accounts
      await useTool('claude');
      assert.deepEqual(await clickNow('[data-testid=use-prefer]', "return [document.querySelector('[data-testid=use-name]').textContent, document.querySelector('[data-testid=use-prefer]').getAttribute('aria-pressed')]"), ['work-max', 'true']);
      await hasText('[data-testid=use-why]', '64% of the 5-hour window left, and it resets in 2 h');
      // the choice is kept in core, where the phone's Use next reads it too, and the page reads it back from there
      const kept = () => exec("return window.__TAURI__.core.invoke('call', { op: 'home', args: { days: 1, hours: 24 } }).then((r) => r.five_hour_first)");
      await waitFor(async () => (await kept()) === true, '5h first kept in core');
      await overview();
      assert.equal(await exec("return document.querySelector('[data-testid=use-prefer]').getAttribute('aria-pressed')"), 'true', 'and drawn from there');
      assert.equal(await clickNow('[data-testid=use-prefer]', "return document.querySelector('[data-testid=use-name]').textContent"), 'claude-main', 'and off again');
      await waitFor(async () => (await kept()) === false, '5h first off in core');
      await useTool('any');
    } finally { await sampleOff(); await overview(); }
  });

  await test('today: Needs attention has one entry per account, the most severe first, each with its one action', async () => {
    await sampleOn();
    try {
      await overview();
      await $('[data-testid=att-update-codex]');
      const d = await exec(`const q = (s) => document.querySelector(s);
        return { n: q('[data-testid=attention-count]').textContent, status: q('[data-testid=page-status]').textContent, title: q('[data-testid=att-work-max]').title, href: q('[data-testid=att-codex-main] a').getAttribute('href'),
          cleanup: [...document.querySelectorAll('[data-testid^=att-cleanup-]')].map((i) => [i.querySelector('.two span').textContent, i.querySelector('a').getAttribute('href'), i.title]),
          items: [...document.querySelectorAll('[data-testid=attention] .ov-item:not([data-testid^=att-cleanup-])')].map((i) => [i.querySelector('.two b').textContent, i.querySelector('.two span').textContent, [...i.querySelectorAll('button, a')].map((b) => b.textContent).join('|'), !!i.querySelector('img.ticon')]),
          flagged: ['codex-main', 'work-max', 'client-acme'].map((n) => q('[data-testid=verdict-' + n + ']').textContent) };`);
      assert.equal(d.n, String(4 + d.cleanup.length), 'the header counts the entries');
      // the sample's Claude account keeps 30 days and nothing saves its history: one entry, opening Settings at
      // Session archive, the section that says the same warning and turns the archive on
      assert.ok(d.cleanup.length >= 1, 'a Claude account whose history its own cleanup can delete');
      assert.deepEqual(d.cleanup[0].slice(0, 2), ['History deleted after 30 days', '#settings?tab=archive']);
      // no link of the page goes by an address of the old structure (they still redirect, for the tray and the CLI)
      assert.deepEqual(await exec("return [...document.querySelectorAll('#sheet a[href^=\"#\"]')].map((a) => a.getAttribute('href')).filter((h) => /^#(apps|routing|mcp|skills|prompts|projects)\\b/.test(h))"), [], 'Today links by the Daybook addresses');
      assert.ok(d.cleanup[0][2].includes('the archive is off'), d.cleanup[0][2]);
      assert.deepEqual(d.items.map((i) => i[0]), ['codex-main', 'work-max', 'client-acme', 'Codex'], 'one entry per account: used up, then running out, then a login, then a tool update');
      assert.ok(/^Week used up · back \d\d:\d\d$/.test(d.items[0][1]), d.items[0][1]);
      assert.ok(/^≈ Out 2[12] h before reset$/.test(d.items[1][1]), d.items[1][1]);
      assert.ok(d.title.includes('Week ≈ runs out') && d.title.includes('Week · Fable ≈ runs out'), 'work-max is listed once, though two of its windows run out; both are on hover: ' + d.title);
      assert.deepEqual(d.items.slice(2).map((i) => i[1]), ['Login expired', 'Update 0.169.0 → 0.170.0']);
      assert.deepEqual(d.items.map((i) => i[2]), ['Open', 'Open', 'Log in', 'Update'], 'one action each, the one that works');
      assert.ok(d.items.every((i) => i[3]), 'each with its tool\'s icon');
      assert.equal(d.href, '#account?name=codex-main', 'Open goes to the account');
      assert.ok(/^codex-main is used up until \d\d:\d\d; work-max will run out \w+ \d\d:\d\d, before its reset\.$/.test(d.status), 'the status names the most urgent first: ' + d.status);
      // and the roster says the same of each of them, in words
      assert.deepEqual(d.flagged, ['Used up', 'Running out', 'Login expired'], 'flagged in the roster too');
    } finally { await sampleOff(); await overview(); }
  });

  await test('today: every row of the roster is one height with nothing wrapped; a long name is cut, and limits past the week and the 5-hour window are said once the account is picked', async () => {
    await sampleOn({ long: true });
    try {
      await overview();
      const long = '[data-testid="lane-agy-with-a-very-long-account-name"]';
      await $(long);
      const d = await exec(`const rows = [...document.querySelectorAll('[data-testid=roster] .td-unit')], long = document.querySelector(arguments[0]), h = (e) => e.getBoundingClientRect().height, sheet = document.getElementById('sheet'), panel = document.querySelector('[data-testid=use-next]').getBoundingClientRect();
        return { rows: rows.map((r) => Math.round(h(r) * 2) / 2), names: rows.map((r) => r.dataset.name),
          // every word of a row sits on one line: a name, a tag, a state, a meter's label and number
          tall: [...document.querySelectorAll('[data-testid=roster] :is(.nm, .tag-rec, .tag-main, .u-state, .m-l, .m-v, .u-wide b)')].filter((e) => h(e) > 20).map((e) => e.className + ' ' + e.textContent),
          // and nothing reaches out of its row, nor the panel's parts out of the panel
          over: rows.filter((r) => [...r.querySelectorAll('*')].some((e) => e.getBoundingClientRect().right > r.getBoundingClientRect().right + 0.5)).map((r) => r.dataset.name),
          out: [...document.querySelectorAll('[data-testid=use-next] > *')].filter((e) => e.getBoundingClientRect().right > panel.right + 0.5 || e.getBoundingClientRect().bottom > panel.bottom + 0.5).map((e) => e.className),
          meters: [...long.querySelectorAll('.meter')].map((m) => m.getAttribute('aria-label')), name: (() => { const n = long.querySelector('.nm'); return n.scrollWidth > n.clientWidth; })(), title: long.title, wide: sheet.scrollWidth > sheet.clientWidth };`, [long]);
      assert.equal(d.names.length, 9, 'one row per account');
      assert.equal(new Set(d.names).size, 9, 'no account twice');
      assert.equal(new Set(d.rows).size, 1, 'every row is one height: ' + d.rows);
      assert.ok(d.rows[0] >= 40 && d.rows[0] <= 46, 'a compact row: ' + d.rows[0]);
      assert.deepEqual(d.tall, [], 'nothing wraps to a second line');
      assert.deepEqual(d.over, [], 'nothing reaches out of its row');
      assert.deepEqual(d.out, [], 'the panel holds its parts: the roster scrolls inside it, Start stays in view');
      assert.deepEqual(d.meters, ['Week, 60% left', '5 h, 70% left'], 'two meters a row: the week and the 5-hour window');
      assert.ok(d.name, 'a long account name is cut');
      assert.ok(d.title.startsWith('agy-with-a-very-long-account-name: Antigravity, Google AI Ultra for Business, annual.') && d.title.includes('Week · Gemini 3 Pro High and Low thinking 55% left'), 'its whole name, its plan and every limit on hover: ' + d.title);
      // picked: the limits of its models are said in the panel
      const more = await clickNow(long, "return document.querySelector('[data-testid=\"more-agy-with-a-very-long-account-name\"]').textContent");
      assert.equal(more, 'Also: Gemini 3 Pro High and Low thinking 55% left, Gemini 3 Flash and Flash Lite 90% left, Claude models through Antigravity 20% left.', 'the limits past the two meters');
      assert.ok(!d.wide && !(await exec("const s = document.getElementById('sheet'); return s.scrollWidth > s.clientWidth")), 'nothing is wider than the page');
      await page.keyboard.press('Escape');
    } finally { await sampleOff(); await overview(); }
  });

  await test('today: each row of the roster says its state in words with its meters, and Start is the action that works for the account picked; the sessions running and ended, the shelf, a start in a pinned project\'s folder, and a question answered in place', async () => {
    await sampleOn();
    try {
      await overview();
      await $('[data-testid=lane-agy-main]');
      const read = `const row = (r) => ({ limits: [...r.querySelectorAll('.meter')].map((l) => l.getAttribute('aria-label')).join(' | ') || r.querySelector('.u-wide b').textContent, state: r.querySelector('.u-state').textContent, tone: r.querySelector('.u-state').className.replace('u-state', '').trim(), off: r.classList.contains('is-off') });
        return Object.fromEntries([...document.querySelectorAll('[data-testid=roster] .td-unit')].map((r) => [r.dataset.name, row(r)]));`;
      const d = await exec(read);
      const go = "const g = document.querySelector('.td-gorow').firstElementChild, w = document.querySelector('[data-testid=why]'); return [[g.textContent.trim(), g.dataset.act || '', g.disabled, g.classList.contains('primary')].join('|'), w.textContent.replace(/\\s+/g, ' ').trim()]";
      const want = {
        'work-max': ['Week, 41% left, running low | 5 h, 64% left', 'Running out', 'warn', false, /^Start Claude Code\|home-start\|false\|true$/, /^About work-max\. ≈ Out \w{3} \d\d:\d\d\. Week: at this pace it runs out .* \(an estimate\)\. Also: Fable 35% left\. Recommended: agy-main/],
        'claude-main': ['Week, 78% left | 5 h, 100% left', 'Has room', 'ok', false, /^Start Claude Code\|home-start\|false\|true$/, /^About claude-main\. Lasts until \w{3} \d\d:\d\d\./],
        'client-acme': ['Not read', 'Login expired', 'bad', true, /^Log in to client-acme\|login\|false\|false$/, /^About client-acme\. Login expired\. Its limits cannot be read until it is logged in\./],
        'team-ci': ['≈ $4.20 today', 'Pay per use', 'acc', false, /^Start Claude Code\|home-start\|false\|true$/, /^About team-ci\. Pay per use · ≈ \$4\.20 today\. An API key: billed per token, no plan limits\./],
        'codex-main': ['Week, 0% left, used up | 5 h, 90% left', 'Used up', 'bad', true, /^Used up, back \d\d:\d\d\|\|true\|false$/, /^About codex-main\. Used up · back \d\d:\d\d\./],
        'codex-personal': ['Week, 88% left | 5 h, 100% left', 'Has room', 'ok', false, /^Start Codex\|home-start\|false\|true$/, /^About codex-personal\. Lasts until \w{3} \d\d:\d\d\./],
        'opencode-main': ['No plan limit', 'No plan limits', '', false, /^Start OpenCode\|home-start\|false\|true$/, /^About opencode-main\. No plan limits\. OpenCode has no plan limits to read\./],
        'agy-main': ['Week, 100% left | 5 h, 100% left', 'Has room', 'ok', false, /^Start Antigravity\|home-start\|false\|true$/, /^Recommended: agy-main\. It has the most room of your accounts: 100% of the week left, and it lasts until its reset\./],
      };
      assert.deepEqual(Object.keys(d), Object.keys(want), 'one row per account, in the accounts\' order');
      for (const [name, [limits, state, tone, off, act, about]] of Object.entries(want)) {
        const r = d[name];
        assert.equal(r.limits, limits, `${name}: its limits as meters, or the one line that stands for them`);
        assert.deepEqual([r.state, r.tone, r.off], [state, tone, off], `${name}: its state in a word or two, with its tone`);
        const [g, why] = await clickNow(`[data-testid="lane-${name}"]`, go);
        assert.ok(act.test(g), `${name}: the action that works: ${g}`);
        assert.ok(about.test(why), `${name}: the panel says about it: ${why}`);
      }
      await page.keyboard.press('Escape');
      await waitFor(async () => (await exec("return document.querySelector('[data-testid=roster] [aria-pressed=true]').dataset.name")) === 'agy-main', 'the recommended account again');
      // the panel on screen without scrolling at 1280 × 800: the accounts whole in the roster, why, and Start
      { const b = await exec("const u = document.querySelector('[data-testid=roster]'), r = [...u.querySelectorAll('.td-unit')].map((x) => x.getBoundingClientRect()), box = u.getBoundingClientRect(); return [r.length, r.filter((x) => x.top >= box.top - 1 && x.bottom <= box.bottom + 1).length, Math.round(document.querySelector('[data-testid=start-best]').getBoundingClientRect().bottom), Math.round(document.querySelector('.td-foot').getBoundingClientRect().bottom)]");
        assert.deepEqual(b.slice(0, 2), [8, ROSTER_WHOLE], 'the accounts that stand whole in the roster without scrolling it: ' + b); assert.ok(b[2] <= 800 && b[3] <= 800, 'Start and the panel\'s foot are above the fold: ' + b); }
      // the totals of the head
      assert.deepEqual(await exec("return ['fig-waiting', 'fig-running'].map((t) => document.querySelector('[data-testid=' + t + '] b').textContent).concat(document.querySelector('[data-testid=kpi-tokens]').textContent, document.querySelector('.td-tok .l').textContent.replace(/\\s+/g, ' ').trim())"), ['0', '4', '48.20M tokens', 'today, ≈ $61.40 at list prices, 94% cached. Usage']);
      // Running now: the sessions counted per computer; a row per session: its title, project, account and computer, how long, Pin or Unpin for its project, Follow
      assert.equal((await text('[data-testid=running-count]')).trim(), '3 here · 1 on LAPTOP');
      const rows = await exec("return [...document.querySelectorAll('[data-testid=running-now] .td-row')].map((i) => i.textContent.replace(/\\s+/g, ' ').trim())");
      assert.equal(rows.length, 4, 'a row per running session');
      assert.ok(rows.some((r) => /^Longhorn backup target for staging ?Pinned project platform-gitops, work-max, on WORKSTATION ?Running 1 h 1[23] m ?Unpin ?Follow$/.test(r)), 'title, project, account, computer, elapsed, Unpin, Follow: ' + rows.join(' / '));
      assert.ok(rows.some((r) => /^Fix the flaky build ?web-console, codex-personal, on WORKSTATION ?Running 6 m ?Pin project ?Follow$/.test(r)), 'a project that is not pinned offers Pin project: ' + rows.join(' / '));
      // a count shows that computer's sessions alone, and all of them again
      assert.equal(await clickNow('[data-testid=running-count] [data-v=pc-laptop]', "return [...document.querySelectorAll('[data-testid=running-now] .td-row .td-t')].map((b) => b.textContent).join()"), 'Invoice export: totals off by one cent');
      assert.equal(await clickNow('[data-testid=running-count] [data-v=pc-laptop]', "return document.querySelectorAll('[data-testid=running-now] .td-row').length"), 4);
      // Pick up where you left off: when it ended, its project (or that it has no folder), Resume; one from another computer says which and resumes here
      const ended = await exec("return [...document.querySelectorAll('[data-testid=pick-up] .td-row')].map((i) => [i.textContent.replace(/\\s+/g, ' ').trim(), [...i.querySelectorAll('button')].map((b) => b.dataset.act).join()])");
      assert.deepEqual(ended.map((e) => e[1]), ['project-pin,resume', 'resume', 'project-pin,resume-here'], 'Unpin and Resume; Resume alone for a session without a folder; Pin project and Resume here');
      assert.ok(/^Add retry to the webhook sender ?Pinned project billing-api, claude-main, 14 messages ?Ended yesterday \d\d:\d\d ?Unpin ?Resume$/.test(ended[0][0]), ended[0][0]);
      assert.ok(/^Explain the release script ?No folder, agy-main, 2 messages ?Ended .+ ?Resume$/.test(ended[1][0]), ended[1][0]);
      assert.ok(/^Migrate the settings page to tabs ?web-console, codex-main, on LAPTOP, 31 messages ?Ended .+ ?Pin project ?Resume here$/.test(ended[2][0]), ended[2][0]);
      // the shelf: a chip per pinned project, in three parts
      assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=shelf] .td-pinned')].map((c) => [c.querySelector('.pin-main').textContent.trim(), c.querySelector('.pin-main').getAttribute('href'), c.querySelectorAll('button').length].join('|'))"), ['platform-gitops2 live|#sessions?project=k-platform-gitops|2', 'billing-api|#sessions?project=k-billing-api|2']);
      // a pinned project as the folder: Start says where, and starts the account picked there
      await click('[data-testid=new-dir-change]');
      assert.deepEqual(await exec("return [...document.querySelectorAll('.menu [role=menuitem]')].map((b) => b.dataset.testid)"), ['dir-pin-k-platform-gitops', 'dir-pin-k-billing-api', 'dir-choose', 'dir-none']);
      await click('.menu [data-testid=dir-pin-k-platform-gitops]');
      await waitFor(async () => (await text('[data-testid=new-dir]')) === 'C:/Projects/platform-gitops', 'the folder chosen');
      await clickNow('[data-testid=lane-claude-main]', '');
      assert.equal((await text('[data-testid=start-best]')).trim(), 'Start Claude Code in platform-gitops');
      await click('[data-testid=start-best]');
      await hasText('#toast', 'Opened claude-main in C:/Projects/platform-gitops');
      assert.deepEqual(await exec("return window.__ovCalls.filter((c) => c[0] === 'start').pop()[1]"), { name: 'claude-main', cwd: 'C:/Projects/platform-gitops' }, 'the start the backend was asked for');
      await click('[data-testid=new-dir-change]');
      await click('.menu [data-testid=dir-none]');
      await page.keyboard.press('Escape');
      await page.mouse.move(700, 22);
      // a session that waits with a question: first on the page, its options as buttons; one press answers it
      await exec(`return import('./core.js').then((c) => c.drawNeeds([{ run: 'sample-run', pid: 1, profile: 'claude-main', harness: 'claude', session_id: 's3', cwd: 'C:/Projects/billing-api', state: 'waiting', reason: 'Question', ts: Date.now() - 4 * 60000, terminal: false,
        ask: { id: 'ask-1', kind: 'question', tool: 'AskUserQuestion', what: 'Round the tax line half-even or half-up?', input: { questions: [{ question: 'Round the tax line half-even or half-up?', multiSelect: false, options: [{ label: 'Half-even (banker’s)' }, { label: 'Half-up' }, { label: 'Show me both results', description: 'Run both and compare' }] }] } } }], () => c.render(true)))`);
      await hasText('[data-testid=waiting] [data-testid=ask-question]', 'Round the tax line half-even or half-up?');
      const ask = await exec(`const w = document.querySelector('[data-testid=waiting]'), q = (s) => document.querySelector(s); return { first: document.querySelector('.td-left').firstElementChild === w, top: w.querySelector('.td-ask-top').textContent.replace(/\\s+/g, ' ').trim(), opts: [...w.querySelectorAll('.td-opts button')].map((b) => b.textContent),
        status: q('[data-testid=page-status]').textContent, n: q('[data-testid=fig-waiting] b').textContent, tint: getComputedStyle(w).backgroundColor };`);
      assert.ok(ask.first, 'what waits for you comes first');
      assert.ok(/^Waiting for you, 4 m ?Invoice export: totals off by one cent ?in billing-api, claude-main ?Unpin$/.test(ask.top), 'how long, which session, where, and its project\'s pin: ' + ask.top);
      assert.deepEqual(ask.opts, ['Half-even (banker’s)', 'Half-up', 'Show me both results', 'Other…', 'Read the session first'], 'its options as buttons, Other… for own words, then Read the session first');
      assert.deepEqual([ask.status, ask.n, ask.tint], ['One session is waiting for your answer, in billing-api.', '1', 'rgb(238, 235, 251)'], 'the status and the count say it; the panel is tinted');
      await page.mouse.move(700, 22);
      await sleep(2800); // the toast that said it has gone
      await shot('00h-today-waiting-light');
      await exec("document.documentElement.dataset.theme = 'dark'");
      await sleep(300);
      await shot('00i-today-waiting-dark');
      await exec("document.documentElement.dataset.theme = 'light'");
      await page.setViewportSize({ width: 1100, height: 720 });
      try {
        await sleep(300);
        assert.ok(await exec("const s = document.getElementById('sheet'), right = s.getBoundingClientRect().right; return s.scrollWidth <= s.clientWidth && document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.td-grid > *, .td-left > *, .td-figs > *')].every((e) => e.getBoundingClientRect().right <= right)"), 'at 1100 × 720 nothing is wider than the page');
        await shot('00j-today-1100');
        await exec("document.documentElement.dataset.theme = 'dark'");
        await sleep(300);
        await shot('00k-today-1100-dark');
      } finally { await exec("document.documentElement.dataset.theme = 'light'"); await page.setViewportSize({ width: 1280, height: 800 }); }
      await click('[data-testid=waiting] [data-testid=ask-opt]:nth-of-type(2)');
      await hasText('#toast', 'Answer sent.');
      assert.deepEqual(await exec("return window.__ovCalls.filter((c) => c[0] === 'answer').pop()[1]"), { id: 'ask-1', answers: { 'Round the tax line half-even or half-up?': ['Half-up'] } }, 'the answer the backend was given');
    } finally { await sampleOff(); await overview(); }
  });

  await test('rail: Library holds the old Setup pages as tabs, an old address lands on its tab, the rail holds no pinned projects, the tray popup', async () => {
    await nav('#home');
    const tabs = () => exec("const s = document.querySelector('#sheet [data-testid=lib-tabs]'); return !s || document.getElementById('subnav') ? null : [...s.querySelectorAll('a')].map((a) => a.textContent.trim() + (a.getAttribute('aria-current') === 'page' ? '*' : '')).join('|')");
    assert.equal(await tabs(), null, 'no tabs on Today');
    // Library from the rail: its first tab, the tabs under the page's one head ("Library")
    await click('[data-testid=nav-library]');
    await waitFor(async () => (await tabs()) === 'MCP servers*|Skills|System prompts|Apps|Connections', 'Library opened on MCP servers, with its five tabs');
    await hasText('[data-testid=page-title]', 'Library');
    assert.equal(await exec('return document.title'), 'MCP servers · Harness Manager', 'the window is named after the tab');
    assert.equal(await exec("return document.querySelector('aside.rail a.active').dataset.testid"), 'nav-library', 'Library is lit');
    // an old address (a saved link, a notice's button) lands on its tab, and the address says so
    await nav('#skills');
    await waitFor(async () => (await exec('return location.hash')) === '#library?tab=skills', 'the old address became the tab\'s');
    await waitFor(async () => (await tabs() || '').includes('Skills*'), 'the Skills tab is the chosen one');
    await hasText('[data-testid=page-title]', 'Library');
    await nav('#routing?x=1');
    await waitFor(async () => (await exec('return location.hash')) === '#library?tab=routes&x=1', 'and it keeps what followed the address');
    // the rail carries no rings, readouts or limits popup: the limits live in the tray icon's own window
    assert.ok(!(await exec("return !!document.querySelector('#tray-root')")), 'no limits popup in the window');
    await click('[data-testid=lib-tab-mcp]');
    await waitFor(async () => (await exec('return location.hash')) === '#library?tab=mcp', 'MCP servers opened from its tab');
    // a tab is reached by the keyboard too
    await exec("document.querySelector('[data-testid=lib-tab-apps]').focus()");
    await page.keyboard.press('Enter');
    await waitFor(async () => (await exec('return location.hash')) === '#library?tab=apps', 'Enter on a tab opens it');
    await waitFor(async () => (await tabs() || '').includes('Apps*'), 'Apps chosen');
    // the pinned projects left the rail: their list is still kept (the projects test pins one), in a holder nobody sees
    assert.ok(await exec("return !document.querySelector('[data-testid=nav-pins]') && !document.querySelector('aside.rail [data-nav-project], aside.rail [data-testid^=pin-]')"), 'no pin rows in the rail, and no hidden holder of them');
  });

  // (here, before any other test opens Accounts: the report is made once, at the first launch)
  await test('the first-run report is said on the first visit to Accounts, and only once', async () => {
    await nav('#accounts');
    await hasText('#toast', 'installed tools');
    await nav('#home');
    await nav('#accounts');
    await $('[data-testid=accounts-table]');
    await sleep(600);
    assert.ok(!(await exec("return document.getElementById('notice').textContent")).includes('installed tools'), 'not said again');
  });

  await test('accounts list shows the main profiles of installed tools', async () => {
    await nav('#accounts');
    await $('[data-testid=accounts-table]');
    await $('[data-testid=row-claude-main]');
    await $('[data-testid=row-codex-main]');
    await hasText('[data-testid=row-codex-main]', 'ChatGPT');
    // every account has a line in the tray popup, read or not: what the tray's window draws
    const tray = await exec("return Promise.all([import('./accounts.js'), import('./core.js')]).then(([a, c]) => a.trayHtml(a.accountViews(c.S.state, {}, Date.now(), null)));");
    assert.ok(tray.includes('nav-limit-claude-main') && tray.includes('nav-limit-codex-main'), 'a line for each account');
    // the week: a block meter in its column, with the number in words; the meter's title says the whole of it
    await hasText('[data-testid=row-codex-main] .lim[data-win=week]', '79% left');
    await hasText('[data-testid=row-codex-main] .lims', 'Week');
    assert.ok((await exec("return document.querySelector('[data-testid=row-codex-main] .lim').title")).startsWith('Week: 79% left (21% used), resets '), 'the week meter says what is left, what is used and when it resets');
    // the state in words with its icon, and what to expect under it; the account with no login says so, and offers Log in
    assert.deepEqual(await exec("const t = document.querySelector('[data-testid=tag-codex-main]'); return [t.textContent.trim(), !!t.querySelector('svg')]"), ['Has room', true], 'the state is a word with an icon');
    assert.ok((await text('[data-testid=expect-codex-main]')).startsWith('Lasts until its reset, '), 'what to expect: ' + (await text('[data-testid=expect-codex-main]')));
    assert.equal(await text('[data-testid=tag-claude-main]'), 'Not logged in');
    assert.equal(await text('[data-testid=expect-claude-main]'), 'Log in to read its plan and limits');
    assert.ok(await exec("return !!document.querySelector('[data-testid=row-claude-main] .blocks.unread') && !!document.querySelector('[data-testid=login-claude-main] svg')"), 'limits not read are hatched cells, and Log in carries the key');
    // the legend names every mark of a meter
    assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=legend] > span')].map((s) => s.textContent.trim())"), ['Has room', 'Running low, striped', '0% left, used up', 'Not read', 'No plan limit', 'Pay per use'], 'the legend');
    await shot('01-accounts');
  });

  await test('add a Claude account: in-app sign-in with a pasted code, then plan and limits', async () => {
    await click('[data-testid=add-account]');
    await click('[data-testid=add-tool-claude]');
    await type('[data-testid=add-name]', 'work-max');
    await type('[data-testid=add-email]', 'alex@example.com');
    await click('[data-testid=add-advanced] summary');
    await hasText('[data-testid=add-cli]', 'hrm add work-max --email alex@example.com');
    await shot('02-add-account');
    await click('[data-testid=add-create]');
    await $('[data-testid=login-code]');
    await hasText('[data-testid=login-status]', 'browser');
    await type('[data-testid=login-code]', 'good-code');
    await click('[data-testid=login-send]');
    await hasText('[data-testid=login-status]', 'Signed in as alex@example.com');
    await shot('03-signed-in');
    await click('[data-testid=login-done]');
    await hasText('[data-testid=row-work-max]', 'Max 20x');
    await waitFor(async () => (await exec("return [...document.querySelectorAll('[data-testid=row-work-max] .lim')].map((l) => l.title).join(' | ')")).includes('36% left'), 'the limits read after the sign-in');
    assert.ok(fs.existsSync(path.join(home, '.claude-work-max', '.credentials.json')));
    assert.ok(fs.existsSync(path.join(home, '.claude-work-max', 'skills', 'pdf', 'SKILL.md')), 'skills linked from the main profile');
    // the account with the most room says so on its limits
    assert.ok((await exec("return document.querySelector('[data-testid=best-note]').title")).includes('Most room of any account'), 'the advice is on the limits of the account to start next');
    await shot('04-accounts-with-limits');
    // the README's screenshot: the same page with a made-up computer name and the fixture's year-2099 resets as real ones
    await exec(`const swap = [[new RegExp(arguments[0], 'gi'), 'DEVBOX']];
      let resets = 0; // the first is the 5-hour window, the rest are weekly
      swap.push([/\\d{5} d \\d+ h/g, () => (resets++ ? '4 d 6 h' : '2 h 14 m')]);
      const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n; (n = w.nextNode());) for (const [a, b] of swap) n.nodeValue = n.nodeValue.replace(a, b);
      document.getElementById('notice').innerHTML = '';
      document.documentElement.dataset.theme = 'dark';`, [os.hostname()]); // the README shows the dark look, Harness
    await sleep(400);
    await page.screenshot({ path: path.join(shots, 'readme.png') });
    await exec("document.documentElement.dataset.theme = 'light'");
    await nav('#home');
    await nav('#accounts');
  });

  await test('closing the sign-in dialog stops the waiting sign-in', async () => {
    const fakeLogins = () => Number(execFileSync('powershell', ['-NoProfile', '-Command',
      `@(Get-Process claude -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq '${path.join(bin, 'claude.exe')}' }).Count`], { encoding: 'utf8' }).trim());
    await click('[data-testid=add-account]');
    await click('[data-testid=add-tool-claude]');
    await type('[data-testid=add-name]', 'cancel-me');
    await click('[data-testid=add-create]');
    await $('[data-testid=login-code]');
    await waitFor(() => fakeLogins() === 1, 'claude auth login running');
    await click('.dlg .dh [data-act=dialog-close]');
    await waitFor(() => fakeLogins() === 0, 'claude auth login stopped');
    hrm('remove', 'cancel-me', '--delete-home');
    await nav('#home');
    await nav('#accounts');
  });

  await test('Start opens a terminal running the account', async () => {
    await click('[data-testid=start-work-max]');
    await waitFor(() => readLines(termLog).some((t) => JSON.stringify(t.args) === JSON.stringify(['run', 'work-max'])), 'terminal launch');
  });

  await test('needs you: a session hrm run started that reaches a permission prompt shows as waiting within two seconds, first on Today with its request and its choices, and as an amber row; Today and its page approve once or deny, and a question is answered by one press on Today; the tool receives the decision, and answering in the terminal first closes the card', async () => {
    // the session's own transcript, so its page opens; gone again at the end
    const tfile = path.join(home, '.claude', 'projects', 'p', 'needs-1.jsonl');
    write(tfile, jl([{ type: 'user', sessionId: 'needs-1', cwd: repo, timestamp: now, message: { role: 'user', content: 'Run the test suite' } },
      { type: 'assistant', sessionId: 'needs-1', cwd: repo, timestamp: now, message: { id: 'n1', model: 'claude-opus-5-5', usage: { input_tokens: 5, output_tokens: 5 }, content: [{ type: 'text', text: 'I will run npm test.' }] } }]));
    await nav('#home');
    await drawn('Today');
    // the fake Claude Code sends the event through the hook entries hrm run passed it, and records what the hook printed
    const bash = { hook_event_name: 'PermissionRequest', session_id: 'needs-1', cwd: repo, tool_name: 'Bash', tool_input: { command: 'npm test', description: 'Run the tests' } };
    const needs = () => exec("return import('./core.js').then((c) => (c.S.needs || []).find((r) => r.session_id === 'needs-1') || null)");
    const received = () => readLines(runLog).filter((l) => l.hook === 'PermissionRequest');
    const start = (hook, extra = {}, stdio = 'ignore') => spawn(path.join(appDir, 'hrm.exe'), ['run', 'claude-main'], { env: { ...env, FAKE_HOOK: JSON.stringify(hook), FAKE_HOLD_MS: '1000', ...extra }, stdio });
    const card = '[data-testid=ask-card] [data-testid=ask-allow]';
    const onPage = () => waitFor(async () => (await exec('return location.hash')) === '#session?profile=claude-main&id=needs-1', 'the session page');
    try {
    for (const behavior of ['allow', 'deny']) {
      const before = received().length;
      const run = start(bash);
      try {
        const r = await waitFor(async () => { const r = await needs(); return r && r.state === 'waiting' && r.ask && { ...r, lag: (await exec('return Date.now()')) - r.ts }; }, 'the waiting state in the window', 15000);
        if (behavior === 'allow') {
          assert.ok(r.lag < 2000, `seen ${r.lag} ms after the hook reported it`);
          assert.equal(r.reason, 'Bash: npm test', 'reason');
          assert.equal(r.profile, 'claude-main');
          assert.equal(r.terminal, false, 'started without its own terminal');
          await hasText('#toast', 'needs you: Bash: npm test');
          assert.equal(await text('[data-testid=notice-act]'), 'Show');
          // on Today's item in the rail: the number, and its unit for a screen reader
          await waitFor(async () => (await exec("const b = document.querySelector('[data-testid=nav-waiting]'); return !b.hidden && b.textContent")) === '1 waiting', '"1 waiting" on Today in the rail');
          // Today: the request first on the page, in full, with its choices; Read the session first opens the session's page
          await hasText('[data-testid=waiting] [data-testid=ask-question]', 'Wants to use Bash');
          assert.equal(await text('[data-testid=waiting] [data-testid=ask-what]'), 'npm test');
          await hasText('[data-testid=waiting] [data-testid=ask-desc]', 'Run the tests');
          assert.deepEqual(await exec(`return [...document.querySelector('[data-testid="att-run-${r.run}"] .td-opts').querySelectorAll('button')].map((b) => b.textContent)`), ['Approve once', 'Deny', 'Read the session first']);
          assert.ok(await exec("return document.querySelector('.td-left').firstElementChild.dataset.testid === 'waiting' && document.querySelector('[data-testid=fig-waiting] b').textContent === '1'"), 'first on the page, and counted in the head');
          await hasText('[data-testid=page-status]', 'One session is waiting for your answer');
          await shot('needs-today-request');
          await click('[data-testid=waiting] [data-testid=att-open]');
        } else {
          // the list: the row's amber mark opens the session at its request
          await nav('#sessions');
          await $('[data-testid=needs-needs-1].pill.warn');
          assert.ok(await exec("const row = document.querySelector('[data-testid=session-needs-1]'); return getComputedStyle(row).boxShadow.includes('inset')"), 'the row has its amber edge');
          await shot('needs-session-list');
          await click('[data-testid=needs-needs-1]');
        }
        await onPage();
        // the request in full at the end of the conversation: the tool, its command, the description, then the choices
        await hasText('[data-testid=ask-card]', 'Wants to use Bash');
        assert.equal(await text('[data-testid=ask-card] [data-testid=ask-what]'), 'npm test');
        await hasText('[data-testid=ask-card]', 'Run the tests');
        assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=ask-card] button')].map((b) => b.textContent)"), ['Terminal', 'Approve once', 'Deny']);
        assert.ok(await exec("const c = document.querySelector('[data-testid=conv-panel]'), q = document.querySelector('[data-testid=session-ask]'), a = document.querySelector('[data-testid=ask-card]'), b = (e) => e.getBoundingClientRect(); return q.contains(a) && c.nextElementSibling === q && b(q).top >= b(c).bottom && Math.abs(b(q).width - b(c).width) <= 1 && b(a).width > b(q).width - 40 && b(q).bottom <= innerHeight"), 'pinned under the conversation, its full width, in sight');
        await hasText('#chat [data-testid=stopped]', 'waiting for your answer');
        if (behavior === 'allow') {
          await shot('needs-permission-inline');
          // no terminal of its own: the reply box is there, off, and says why; Settings' switch is one click away
          assert.ok(await exec("return document.querySelector('[data-testid=reply-text]').disabled && document.querySelector('[data-testid=reply-stop]').disabled"), 'reply and Stop are off');
          await hasText('[data-testid=reply-off]', 'Replies need Harness Manager’s own terminal');
          await shot('reply-disabled');
        }
        await click(`[data-testid=ask-card] [data-testid=ask-${behavior}]`);
        await hasText('#toast', 'Sent. If the terminal already answered, its answer stands.');
        const got = await waitFor(() => received().length > before && received().pop(), 'the decision at the tool');
        assert.equal(got.code, 0, JSON.stringify(got));
        assert.deepEqual(JSON.parse(got.stdout).hookSpecificOutput.decision.behavior, behavior);
        // answered: the session works again and its card goes; hrm run removes its row when the tool exits
        await waitFor(async () => !(await page.$('[data-testid=ask-card]')), 'the card gone', 20000);
        await waitFor(async () => (await needs()) === null, 'the row gone with the session', 20000);
        await waitFor(async () => !(await page.$('[data-testid=reply-bar]')), 'the reply box gone with it');
      } finally { run.kill(); }
    }
    // answered on Today itself: Approve once there reaches the tool, and the request leaves the page
    {
      await nav('#home');
      await drawn('Today');
      const before = received().length;
      const run = start(bash);
      try {
        await click('[data-testid=waiting] [data-testid=ask-allow]');
        await hasText('#toast', 'Sent. If the terminal already answered, its answer stands.');
        const got = await waitFor(() => received().length > before && received().pop(), 'the decision at the tool');
        assert.deepEqual(JSON.parse(got.stdout).hookSpecificOutput.decision.behavior, 'allow');
        await waitFor(async () => !(await page.$('[data-testid=waiting] [data-testid=ask-allow]')), 'the request gone from Today', 20000);
        await waitFor(async () => (await needs()) === null, 'the row gone with the session', 20000);
        await hasText('[data-testid=waiting]', 'Nothing is waiting for you');
      } finally { run.kill(); }
    }
    // a question: its own options, and the answer comes back to the tool in updatedInput
    {
      await nav('#home');
      const questions = [{ question: 'Which colour?', header: 'Colour', multiSelect: false, options: [{ label: 'Blue', description: 'calm' }, { label: 'Red', description: 'loud' }] }];
      const asked = () => readLines(runLog).filter((l) => l.hook === 'PreToolUse');
      const run = start({ hook_event_name: 'PreToolUse', session_id: 'needs-1', cwd: repo, tool_name: 'AskUserQuestion', tool_input: { questions } });
      try {
        // on Today its options are buttons, each with its description on hover; Read the session first opens its page
        await hasText('[data-testid=waiting] [data-testid=ask-question]', 'Which colour?');
        assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=waiting] .td-opts button')].map((b) => b.textContent + (b.title && b.dataset.testid === 'ask-opt' ? ' (' + b.title + ')' : ''))"), ['Blue (calm)', 'Red (loud)', 'Other…', 'Read the session first']);
        await click('[data-testid=waiting] [data-testid=att-open]');
        await onPage();
        await hasText('[data-testid=ask-card]', 'Asks you');
        // one question with one set of options: the question in large, each option a button (its description on hover), as on Today
        await hasText('[data-testid=ask-card] [data-testid=ask-question]', 'Which colour?');
        assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=ask-card] [data-testid=ask-opt]')].map((b) => b.textContent + ' (' + b.title + ')')"), ['Blue (calm)', 'Red (loud)']);
        assert.ok(await exec("const b = document.querySelector('[data-testid=ask-card] [data-testid=ask-send]'); return !b || !!b.closest('[hidden]')"), 'one press answers: no Send answer in sight (only behind Other…)');
        await shot('needs-question-inline');
        await click('[data-testid=ask-card] [data-testid=ask-opt][data-v=Red]');
        await hasText('#toast', 'Answer sent.');
        const got = await waitFor(() => asked().pop(), 'the answer at the tool');
        assert.deepEqual(JSON.parse(got.stdout).hookSpecificOutput, { hookEventName: 'PreToolUse', permissionDecision: 'allow', updatedInput: { questions, answers: { 'Which colour?': 'Red' } } });
        await waitFor(async () => (await needs()) === null, 'the row gone with the session', 20000);
      } finally { run.kill(); }
    }
    // two questions at once: each with only its own options, and Send answer, which asks for every one of them first
    {
      await nav('#session?profile=claude-main&id=needs-1');
      await onPage();
      const questions = [{ question: 'Which colour?', header: 'Colour', multiSelect: false, options: [{ label: 'Blue', description: 'calm' }, { label: 'Red', description: 'loud' }] },
        { question: 'Which size?', header: 'Size', multiSelect: false, options: [{ label: 'Small', description: 'fits' }, { label: 'Large', description: 'roomy' }] }];
      const asked = () => readLines(runLog).filter((l) => l.hook === 'PreToolUse');
      const before = asked().length;
      const run = start({ hook_event_name: 'PreToolUse', session_id: 'needs-1', cwd: repo, tool_name: 'AskUserQuestion', tool_input: { questions } });
      try {
        await hasText('[data-testid=ask-card] .ask-q legend', 'Which colour?');
        assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=ask-card] .ask-q')].map((f) => f.innerText.replace(/\\s+/g, ' ').trim())"), ['Colour Which colour? Blue calm Red loud Other', 'Size Which size? Small fits Large roomy Other'], 'each question with its own options: ' + JSON.stringify(await exec("return [...document.querySelectorAll('[data-testid=ask-card] .ask-q')].map((f) => f.innerText.replace(/\s+/g, ' ').trim())")));
        await click('[data-testid=ask-card] .ask-q input[value=Red]');
        await click('[data-testid=ask-card] [data-testid=ask-send]');
        await hasText('#toast', 'Choose an answer for "Which size?"');
        await click('[data-testid=ask-card] .ask-q input[value=Small]');
        await click('[data-testid=ask-card] [data-testid=ask-send]');
        await hasText('#toast', 'Answer sent.');
        const got = await waitFor(() => asked().length > before && asked().pop(), 'the answers at the tool');
        assert.deepEqual(JSON.parse(got.stdout).hookSpecificOutput.updatedInput.answers, { 'Which colour?': 'Red', 'Which size?': 'Small' });
        await waitFor(async () => (await needs()) === null, 'the row gone with the session', 20000);
      } finally { run.kill(); }
    }
    // the tool's "Other": one's own words in place of an option. One question: Other… opens a line and Enter sends it;
    // a choice of many with previews: a checkbox, words beside it, and the preview of the option in focus
    {
      await nav('#session?profile=claude-main&id=needs-1');
      await onPage();
      const one = [{ question: 'Which colour?', header: 'Colour', multiSelect: false, options: [{ label: 'Blue', description: 'calm' }, { label: 'Red', description: 'loud' }] }];
      const asked = () => readLines(runLog).filter((l) => l.hook === 'PreToolUse');
      let before = asked().length;
      let run = start({ hook_event_name: 'PreToolUse', session_id: 'needs-1', cwd: repo, tool_name: 'AskUserQuestion', tool_input: { questions: one } });
      try {
        await hasText('[data-testid=ask-card] [data-testid=ask-header]', 'Colour');
        assert.ok(await exec("return document.querySelector('[data-testid=ask-card] .ask-ownrow').hidden"), 'the line for own words waits behind Other…');
        await click('[data-testid=ask-card] [data-testid=ask-other-open]');
        await type('[data-testid=ask-card] [data-testid=ask-other]', 'Teal, like the logo' + String.fromCharCode(10));
        await hasText('#toast', 'Answer sent.');
        const got = await waitFor(() => asked().length > before && asked().pop(), 'the own words at the tool');
        assert.deepEqual(JSON.parse(got.stdout).hookSpecificOutput.updatedInput.answers, { 'Which colour?': 'Teal, like the logo' });
        await waitFor(async () => (await needs()) === null, 'the row gone with the session', 20000);
      } finally { run.kill(); }
      const many = [{ question: 'Which layouts?', header: 'Layout', multiSelect: true, options: [{ label: 'Grid', description: 'cards', preview: '[ ][ ]' + String.fromCharCode(10) + '[ ][ ]' }, { label: 'List', description: 'rows', preview: '-----' + String.fromCharCode(10) + '-----' }] }];
      before = asked().length;
      run = start({ hook_event_name: 'PreToolUse', session_id: 'needs-1', cwd: repo, tool_name: 'AskUserQuestion', tool_input: { questions: many } });
      try {
        await hasText('[data-testid=ask-card] [data-testid=ask-preview]', '[ ][ ]');
        await click('[data-testid=ask-card] .ask-q input[value=List]');
        await hasText('[data-testid=ask-card] [data-testid=ask-preview]', '-----');
        await type('[data-testid=ask-card] [data-testid=ask-other]', 'a timeline too');
        await shot('needs-question-other');
        await click('[data-testid=ask-card] [data-testid=ask-send]');
        await hasText('#toast', 'Answer sent.');
        const got = await waitFor(() => asked().length > before && asked().pop(), 'the choices and own words at the tool');
        assert.deepEqual(JSON.parse(got.stdout).hookSpecificOutput.updatedInput.answers, { 'Which layouts?': 'List, a timeline too' });
        await waitFor(async () => (await needs()) === null, 'the row gone with the session', 20000);
      } finally { run.kill(); }
    }
    // the same question answered on Today: one press on an option, and the tool has the answer
    {
      await nav('#home');
      await drawn('Today');
      const questions = [{ question: 'Which colour?', header: 'Colour', multiSelect: false, options: [{ label: 'Blue', description: 'calm' }, { label: 'Red', description: 'loud' }] }];
      const asked = () => readLines(runLog).filter((l) => l.hook === 'PreToolUse');
      const before = asked().length;
      const run = start({ hook_event_name: 'PreToolUse', session_id: 'needs-1', cwd: repo, tool_name: 'AskUserQuestion', tool_input: { questions } });
      try {
        await click('[data-testid=waiting] [data-testid=ask-opt]:nth-of-type(1)');
        await hasText('#toast', 'Answer sent.');
        const got = await waitFor(() => asked().length > before && asked().pop(), 'the answer at the tool');
        assert.deepEqual(JSON.parse(got.stdout).hookSpecificOutput, { hookEventName: 'PreToolUse', permissionDecision: 'allow', updatedInput: { questions, answers: { 'Which colour?': 'Blue' } } });
        await waitFor(async () => (await needs()) === null, 'the row gone with the session', 20000);
      } finally { run.kill(); }
      await nav('#session?profile=claude-main&id=needs-1');
      await onPage();
    }
    // the terminal answers first: the tool runs, its PostToolUse closes the request, the card goes and the hook prints nothing
    {
      const before = received().length;
      const run = start([bash, { ...bash, hook_event_name: 'PostToolUse' }], { FAKE_HOOK_GAP_MS: '4000' });
      try {
        await $(card);
        await waitFor(async () => !(await page.$(card)), 'the card closed by the terminal answer', 15000);
        const got = await waitFor(() => received().length > before && received().pop(), 'the hook ended');
        assert.equal(got.stdout, '', JSON.stringify(got));
      } finally { run.kill(); }
    }
    // the reply box: off without its own terminal, and its button turns the setting on for the next start
    const working = { hook_event_name: 'UserPromptSubmit', session_id: 'needs-1', cwd: repo };
    {
      const run = start(working, { FAKE_HOLD_MS: '8000' });
      try {
        await waitFor(async () => { const r = await needs(); return r && r.state === 'working'; }, 'the session working');
        await $('[data-testid=reply-bar] [data-testid=own-terminal-on]');
        await click('[data-testid=own-terminal-on]');
        await hasText('#toast', 'own terminal is on from the next start');
        assert.equal(hrm('settings', 'own_terminal').trim(), 'true');
        await hasText('[data-testid=reply-off]', 'It is on for the next start.');
      } finally { run.kill(); }
      await waitFor(async () => (await needs()) === null, 'the row gone with the session', 20000);
    }
    // with it: a line typed here reaches the tool and stays pending until the transcript has it; Stop is Ctrl+C
    {
      const out = path.join(sb, 'owned.out');
      const fd = fs.openSync(out, 'w');
      const said = () => (fs.existsSync(out) ? fs.readFileSync(out, 'utf8') : '');
      const run = start(working, { FAKE_TERMINAL: 'plain' }, ['pipe', fd, fd]);
      const exited = new Promise((res) => run.on('exit', (code) => res(code)));
      try {
        await waitFor(async () => { const r = await needs(); return r && r.terminal; }, 'the run owns its terminal', 20000);
        await waitFor(() => said().includes('fixture ready'), 'the tool ready for input');
        await waitFor(async () => exec("const t = document.querySelector('[data-testid=reply-text]'); return !!t && !t.disabled"), 'the reply box on');
        assert.ok(!(await page.$('[data-testid=reply-off]')), 'no line about the terminal');
        // a reply not sent yet stays while the reader changes only what is shown
        await page.fill('[data-testid=reply-text]', 'a draft');
        await click('[data-testid=mode-failed]'); await sleep(200);
        await click('[data-testid=mode-all]'); await sleep(200);
        assert.equal(await exec("return document.querySelector('[data-testid=reply-text]').value"), 'a draft', 'the draft is kept');
        // several lines are refused, as the terminal refuses them
        await page.fill('[data-testid=reply-text]', 'one\ntwo');
        await click('[data-testid=reply-send]');
        await hasText('#notice', 'single line');
        await page.fill('[data-testid=reply-text]', 'run the tests');
        await page.press('[data-testid=reply-text]', 'Enter');
        await waitFor(() => said().includes('fixture line="run the tests"'), 'the line at the tool: ' + said());
        await hasText('[data-testid=reply-pending]', 'run the tests');
        assert.equal(await exec("return document.querySelector('[data-testid=reply-text]').value"), '', 'the box is empty again');
        await shot('reply-enabled');
        // a narrow window: the box over its buttons, nothing wider than the conversation's panel
        await page.setViewportSize({ width: 860, height: 800 });
        try {
          await sleep(300);
          assert.ok(await exec("const p = document.querySelector('[data-testid=conv-panel]').getBoundingClientRect(); return [...document.querySelectorAll('[data-testid=reply-bar] *')].every((e) => e.getBoundingClientRect().right <= p.right + 1) && document.querySelector('#sheet').scrollWidth <= document.querySelector('#sheet').clientWidth"), 'the reply box fits a narrow window');
          await shot('reply-enabled-narrow');
        } finally { await page.setViewportSize({ width: 1280, height: 800 }); }
        // the tool writes the prompt to its transcript: the pending one becomes the conversation's own
        fs.appendFileSync(tfile, jl([{ type: 'user', sessionId: 'needs-1', cwd: repo, timestamp: new Date().toISOString(), message: { role: 'user', content: 'run the tests' } }]));
        await waitFor(async () => !(await page.$('[data-testid=reply-pending]')), 'the reply confirmed by the transcript', 20000);
        assert.ok(await exec("return [...document.querySelectorAll('#chat .a-msg.you .a-tx')].some((t) => t.textContent === 'run the tests')"), 'in the conversation');
        await click('[data-testid=reply-stop]');
        await hasText('#toast', 'Ctrl+C sent to the session.');
        assert.equal(await exited, 37, said());
        assert.ok(said().includes('fixture interrupt'), said());
        await waitFor(async () => !(await page.$('[data-testid=reply-bar]')), 'the reply box gone with the session', 20000);
      } finally { run.kill(); fs.closeSync(fd); hrm('settings', 'own_terminal', 'false'); }
    }
    } finally { fs.rmSync(tfile, { force: true }); }
    await nav('#accounts');
    await drawn('Accounts');
  });

  await test('add an API-key account', async () => {
    await click('[data-testid=add-account]');
    await click('[data-testid=add-tool-claude]');
    await click('[data-testid=kind-key]');
    await type('[data-testid=add-name]', 'team-ci');
    await type('[data-testid=add-key]', 'sk-ant-e2e');
    // kept to this account: no connection is made of it. The made-up key fails its test, and nothing is added until it is told to
    await click('[data-testid=add-keep]');
    await click('[data-testid=add-create]');
    await hasText('[data-testid=add-refused]', 'Nothing was added');
    assert.ok(!JSON.parse(hrm('list', '--json')).some((p) => p.name === 'team-ci'), 'a refused key adds no account');
    await click('[data-testid=add-untested]');
    await click('[data-testid=login-done]');
    assert.deepEqual(JSON.parse(hrm('provider', 'list', '--json')), []);
    await hasText('[data-testid=row-team-ci]', 'API key');
    hrm('run', 'team-ci');
    assert.equal(lastRun('team-ci').ANTHROPIC_API_KEY, 'sk-ant-e2e');
  });

  await test('the line a tool names itself with: replaced in the add dialog, removed on the account page, and the account then goes through the router', async () => {
    await nav('#accounts');
    await click('[data-testid=add-account]');
    await click('[data-testid=add-tool-claude]');
    await click('[data-testid=kind-key]');
    await type('[data-testid=add-name]', 'team-plain');
    await type('[data-testid=add-key]', 'sk-ant-e2e');
    await click('[data-testid=add-keep]');
    await click('[data-testid=add-advanced] summary');
    await select('[data-testid=ad-intro-mode]', 'replace');
    // nothing typed: said in the dialog, and nothing is created
    await click('[data-testid=add-create]');
    await hasText('.modal-card .notice-bar', 'replacement line');
    await type('[data-testid=ad-intro]', 'You are a coding assistant.');
    await shot('02c-add-account-intro');
    await click('[data-testid=add-create]');
    await click('[data-testid=add-untested]');
    await click('[data-testid=login-done]');
    await hasText('[data-testid=row-team-plain]', 'API key');
    assert.equal(JSON.parse(hrm('show', 'team-plain', '--json')).intro, 'You are a coding assistant.');
    // the tool gets the router's address and token, never the key
    hrm('run', 'team-plain');
    const ran = lastRun('team-plain');
    hrm('router', 'stop');
    assert.ok(ran.ANTHROPIC_BASE_URL.endsWith('/r/~/team-plain') && !ran.ANTHROPIC_API_KEY, JSON.stringify(ran));
    // on its page: the saved choice, changed to "Removed"
    await nav('#account?name=team-plain');
    await click('[data-testid=tab-settings]');
    await $('[data-testid=pf-intro]');
    assert.equal(await page.inputValue('[data-testid=pf-intro]'), 'You are a coding assistant.');
    await shot('05e-account-intro');
    await select('[data-testid=pf-intro-mode]', 'remove');
    await click('[data-testid=intro-save]');
    await waitFor(() => JSON.parse(hrm('show', 'team-plain', '--json')).intro === '', 'the line removed');
    hrm('remove', 'team-plain', '--delete-home');
    await nav('#accounts');
  });

  await test('add a Codex account: sign-in opens in a terminal', async () => {
    await click('[data-testid=add-account]');
    await click('[data-testid=add-tool-codex]');
    await type('[data-testid=add-name]', 'codex-personal');
    await click('[data-testid=add-create]');
    await waitFor(() => readLines(termLog).some((t) => JSON.stringify(t.args) === JSON.stringify(['login', 'codex-personal'])), 'login terminal');
    hrm('login', 'codex-personal'); // what the user does in that terminal
    // the dialog notices the sign-in on its own, and Done redraws the list without leaving the page
    await hasText('[data-testid=login-status]', 'Signed in as alex@example.com');
    await click('[data-testid=login-done]');
    await hasText('[data-testid=row-codex-personal]', 'ChatGPT Pro');
  });

  await test('account detail: overview, sessions, projects and settings tabs', async () => {
    await nav('#account?name=claude-main');
    await hasText('[data-testid=detail-name]', 'claude-main');
    await shot('05-account-detail');
    await click('[data-testid=tab-sessions]');
    await $('[data-testid=session-s-main-1]');
    await click('[data-testid=tab-projects]');
    await hasText('.sheet', 'platform-gitops');
    await click('[data-testid=tab-settings]');
    await $('#pf-email');
  });

  await test('Start in a folder: a recent folder of the account, skip permission prompts, extra arguments', async () => {
    await nav('#account?name=claude-main');
    await click('[data-act=start-in-folder]');
    await hasText('[data-testid=sd-dir]', repo);
    // a long recent folder does not push Choose folder… out of the dialog
    assert.deepEqual(await exec("const c = document.querySelector('.modal-card'), r = c.getBoundingClientRect().right; return [c.scrollWidth <= c.clientWidth, document.getElementById('sd-choose').getBoundingClientRect().right <= r]"), [true, true], 'the folder row fits the dialog');
    await click('[data-testid=sd-skip]');
    await type('[data-testid=sd-args]', '--model opus --append-system-prompt "Be brief"');
    await shot('05b-start-in-folder');
    await click('[data-testid=sd-ok]');
    await waitFor(() => readLines(termLog).some((t) => t.cwd === repo && t.args.join(' ') === 'run claude-main -- --dangerously-skip-permissions --model opus --append-system-prompt Be brief'), 'started there with those arguments');
  });

  await test('Start in a folder and New session: the skip box opens as the setting says, and unticking it makes that session ask', async () => {
    // as the switch in Settings saves it, so the page knows
    const setting = (v) => exec(`return import('./core.js').then((c) => c.mutate(() => c.call('settings_set', { key: 'bypass_permissions', value: ${v} })))`);
    const started = (n) => readLines(termLog).slice(n).map((t) => t.args.join(' '));
    await setting(true);
    try {
      await nav('#account?name=claude-main'); await drawn();
      await click('[data-act=start-in-folder]');
      await $('[data-testid=sd-skip]');
      assert.equal(await exec("return document.querySelector('[data-testid=sd-skip]').checked"), true, 'ticked while the setting is on');
      let n = readLines(termLog).length;
      await click('[data-testid=sd-skip]');
      await click('[data-testid=sd-ok]');
      await waitFor(() => started(n).length === 1, 'a session started');
      assert.deepEqual(started(n), ['run claude-main'], 'unticked: no flag, though the setting is on');
      await nav('#sessions'); await drawn();
      await click('[data-testid=new-session]');
      await click('[data-testid=np-codex-main]');
      await $('[data-testid=np-skip]');
      assert.equal(await exec("return document.querySelector('[data-testid=np-skip]').checked"), true, 'New session opens as the setting says too');
      await click('.dlg .dh [data-act=dialog-close]');
    } finally { await setting(false); await nav('#home'); }
  });

  await test('sessions are grouped by repository across Claude Code and Codex', async () => {
    await nav('#sessions');
    await $('[data-testid=group]');
    // (the tool is the icon before the account, its name in the title)
    const groups = await exec(`return [...document.querySelectorAll('[data-testid=group]')].map(g => g.innerText + ' ' + [...g.querySelectorAll('.a-acct')].map((t) => t.title).join(' '))`);
    const g = groups.find((x) => x.includes('platform-gitops'));
    assert.ok(g, 'a platform-gitops group');
    assert.ok(g.includes('Claude Code') && g.includes('Codex'), 'both tools in one project');
    // as in the design: a session where a command failed says so in words, with its icon
    assert.ok(await exec("const f = document.querySelector('[data-testid=session-s-main-1] .a-fail'); return !!f && /1 failed/.test(f.textContent) && !!f.querySelector('svg')"), 'the session with a failed command is marked');
    // the account of a session: its name and the login it holds (at 1280 the narrow column keeps the login in the title)
    assert.ok((await exec("return document.querySelector('[data-testid=acct-cx-1]').textContent")).includes('alex@example.org'), 'the Codex session names its login');
    assert.ok(await exec("return !!document.querySelector('[data-testid=session-cx-1] > .a-tool img[src*=codex]')"), 'with the mark of its tool first on the row');
    assert.ok((await exec("return document.querySelector('[data-testid=acct-cx-1]').title")).includes('alex@example.org'), 'and its title does');
    await shot('06-sessions');
    // the tool filter counts each tool's sessions, as Accounts' does: All is their sum and the number the status says,
    // and choosing a tool lists that many while the other tools keep their counts
    const toolCounts = () => exec(`return Object.fromEntries([...document.querySelectorAll('[data-testid=tool-seg] button')].map((b) => [b.dataset.v, [+(b.querySelector('.n') || {}).textContent, b.getAttribute('aria-label'), getComputedStyle(b.querySelector('.n')).fontVariantNumeric]]))`);
    const tc = await toolCounts(), sum = Object.entries(tc).filter(([v]) => v).reduce((a, [, c]) => a + c[0], 0);
    const listed = async () => +(await text('[data-testid=sessions-count]')).replace(/[^\d]/g, ' ').trim().split(/\s+/)[0];
    assert.ok(tc.claude[0] >= 1 && tc.codex[0] >= 1, 'Claude Code and Codex each count their sessions: ' + JSON.stringify(tc));
    assert.deepEqual([tc[''][0], await listed()], [sum, sum], 'All tools is the sum, and the number the status says');
    assert.ok(/^Codex: \d+ sessions?$/.test(tc.codex[1]) && tc.codex[2].includes('tabular-nums'), 'a count is said with its tool, in tabular figures: ' + tc.codex);
    await click('[data-testid=tool-seg] [data-testid=tool-codex]');
    await waitFor(async () => (await listed()) === tc.codex[0] && (await exec("return document.querySelector('[data-testid=tool-seg] [data-testid=tool-codex]').getAttribute('aria-pressed')")) === 'true', 'Codex chosen: the list holds its count');
    assert.deepEqual(Object.fromEntries(Object.entries(await toolCounts()).map(([k, v]) => [k, v[0]])), Object.fromEntries(Object.entries(tc).map(([k, v]) => [k, v[0]])), 'the counts stay while one tool is chosen');
    await click('[data-testid=tool-seg] [data-testid=tool-all]');
    await waitFor(async () => (await listed()) === sum, 'All tools again');
    // a new session in the project's folder, as any account: the project's latest account comes first
    await exec(`[...document.querySelectorAll('[data-testid=group]')].find((g) => g.innerText.includes('platform-gitops')).querySelector('[data-testid=project-new]').click()`);
    await hasText('[data-testid=np-dir]', repo);
    assert.ok(!(await exec(`return !!document.querySelector('[data-testid=np-choose]')`)), 'a project session keeps its folder');
    await click('[data-testid=np-codex-main]');
    await $('[data-testid=np-skip]');
    await shot('06b-new-session-in-project');
    await click('[data-testid=np-ok]');
    await waitFor(() => readLines(termLog).some((t) => t.cwd === repo && t.args.join(' ').startsWith('run codex-main')), 'codex-main started in the project folder');
    // a new session outside any project: the folder is picked in the dialog, and it cannot start before that
    await click('[data-testid=new-session]');
    await hasText('[data-testid=np-dir]', 'No folder chosen');
    await $('[data-testid=np-choose]');
    assert.ok(await exec(`return document.querySelector('[data-testid=np-ok]').disabled`), 'no start without a folder');
    await shot('06c-new-session');
    await click('.dlg .dh [data-act=dialog-close]');
    await click('[data-testid=group-tool]');
    await waitFor(async () => (await exec(`return document.querySelectorAll('[data-testid=group]').length`)) === 4, 'four tool groups');
    await click('[data-testid=group-project]');
    await type('[data-testid=find]', 'longhorn');
    await waitFor(async () => (await exec(`return document.querySelectorAll('.a-srow').length`)) === 1 && (await exec('return location.hash')).includes('q=longhorn'), 'the top bar search asks the index and shows one session');
    await page.fill('[data-testid=find]', '');
    await exec(`document.getElementById('find').dispatchEvent(new Event('input'))`);
    await waitFor(async () => (await exec(`return document.querySelectorAll('.a-srow').length`)) > 1, 'every session is back');
  });

  await test('projects: one list, each project on one row with its share, its numbers and its actions', async () => {
    await nav('#sessions?list=projects&days=all');
    await $('[data-testid=project-cards] .a-pcard');
    const d = await exec(`const rows = [...document.querySelectorAll('.a-pcard')], head = document.querySelector('[data-testid=project-dist] .a-prow.head');
      // every place outside the tiles that names the project (the Busiest tile names it too)
      const named = [...document.querySelectorAll('#sheet .page-body > :not(.account-stats) *')].filter((e) => !e.children.length && e.textContent.trim() === 'platform-gitops');
      const x = (el) => [...el.children].map((c) => Math.round(c.getBoundingClientRect().right));
      return { keys: rows.map((r) => r.dataset.key), named: named.length, lists: document.querySelectorAll('[data-testid=project-cards]').length, inOne: rows.every((r) => r.closest('[data-testid=project-dist]')),
        old: !!document.querySelector('.a-pcards, a.a-nm, [data-act=p-dist]'), cols: [x(head), x(rows[0])],
        parts: rows.map((r) => [!!r.querySelector('.a-share svg rect'), r.querySelectorAll(':scope > .num').length, !!r.querySelector('.a-area'), !!r.querySelector('.a-path'), !!r.querySelector('[data-act=tag-edit]'), !!r.querySelector('[data-act=project-pin]'), !!r.querySelector('[data-act=project-menu]')].join()),
        h: rows.map((r) => Math.round(r.getBoundingClientRect().height)) };`);
    assert.ok(d.keys.length >= 2 && new Set(d.keys).size === d.keys.length, 'a row per project: ' + d.keys);
    assert.equal(d.named, 1, 'platform-gitops is listed once');
    assert.ok(d.lists === 1 && d.inOne && !d.old, 'one list, in the card that says where the tokens and the cost went; no second table, no cards');
    assert.ok(d.parts.every((p) => p === 'true,3,true,true,true,true,true'), 'each row: the share bar, cost, tokens and sessions, the sparkline, the path, the tags, the pin and the menu: ' + d.parts);
    assert.deepEqual(d.cols[0], d.cols[1], 'the columns\' names sit over their columns');
    assert.ok(d.h.every((h) => h === 52), 'rows 52 px: ' + d.h);
    // the share follows the metric; the shares of the rows (and the others line, when there is one) add up to all
    await click('[data-testid=pmetric-sessions]');
    await hasText('[data-testid=project-dist] .a-prow.head', 'Share of sessions');
    const sum = await exec("return [...document.querySelectorAll('[data-testid=project-cards] .a-share .num')].reduce((a, e) => a + parseInt(e.textContent, 10), 0)");
    assert.ok(Math.abs(sum - 100) <= 2, 'the shares add up: ' + sum);
    // the ⋯ of a row: open its sessions, pin, rename, merge, reset name
    await click('[data-testid^=pcard-] [data-act=project-menu]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('.menu [role=menuitem]')].map((b) => b.textContent.trim())"), ['Open its sessions', 'Pin project', 'Rename project', 'Merge into another project', 'Reset name']);
    await page.keyboard.press('Escape');
    await click('[data-testid=pmetric-tokens]');
  });

  await test('projects: cost per project, pin, rename and tabs in place, and a project opened in Sessions', async () => {
    await nav('#sessions?list=projects');
    await $('[data-testid=project-tiles]');
    const row = () => exec("return [...document.querySelectorAll('[data-testid^=pcard-]')].find((c) => c.innerText.includes('platform-gitops'))?.innerText || ''");
    // the Claude session priced from the catalogue: 1200 in at $4/M, 300 out at $20/M and the small follow-ups
    await waitFor(async () => /\$\d+\.\d\d/.test(await row()), 'a cost on the row');
    await hasText('[data-testid=project-dist]', 'platform-gitops');
    await shot('06d-projects');
    // the sort, the chart's tabs and the page size redraw their part only: the tiles stay the same nodes
    await exec("window.__tiles = document.getElementById('pj-tiles')");
    await click('[data-testid=psort-cost]');
    await waitFor(() => exec("return document.querySelector('[data-testid=psort-cost]')?.classList.contains('on')"), 'sorted by cost');
    await click('[data-testid=pmetric-cost]');
    await waitFor(() => exec("return document.querySelector('[data-testid=pmetric-cost]')?.classList.contains('on')"), 'distribution by cost');
    assert.ok(await exec("return document.getElementById('pj-tiles') === window.__tiles"), 'the tiles were not redrawn');
    assert.ok((await exec('return location.hash')).includes('metric=cost'), 'the choice is in the hash: ' + (await exec('return location.hash')));
    // pin from the row's button: the shelf's list (S.pins) has it, settings keep it, the page stays
    const pinsHave = async () => (await exec("return import('./core.js').then((c) => (c.S.pins || []).map((p) => p.name).join())")).includes('platform-gitops');
    const cardPin = "[...document.querySelectorAll('[data-testid^=pcard-]')].find((c) => c.innerText.includes('platform-gitops')).querySelector('[data-act=project-pin]')";
    await exec(cardPin + '.click()');
    await waitFor(pinsHave, 'pinned: in the list the shelves draw');
    assert.ok(JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).pinned_projects.length === 1, 'saved in settings');
    assert.deepEqual(await exec("return import('./core.js').then((c) => c.S.pins.map((p) => p.name || p.label || p.key).length)"), 1, 'one pinned project');
    assert.ok(await exec("return !document.getElementById('nav-pins') && !document.querySelector('aside.rail [data-nav-project], aside.rail [data-testid^=pin-]')"), 'the rail does not show it');
    assert.deepEqual(await exec(`const b = ${cardPin}; return [b.getAttribute('aria-pressed'), b.getAttribute('aria-label'), b.dataset.on]`), ['true', 'Unpin project platform-gitops', ''], 'the button says it is pinned, in words');
    assert.ok(await exec("return document.getElementById('pj-tiles') === window.__tiles"), 'pinning did not redraw the page');
    // the same button unpins; the card pins it again, and off once more
    await exec(cardPin + '.click()');
    await waitFor(async () => !(await pinsHave()), 'unpinned');
    await waitFor(async () => exec(`return ${cardPin}?.dataset.on === '1'`), 'the card shows it unpinned');
    await exec(cardPin + '.click()');
    await waitFor(pinsHave, 'pinned again from the card');
    await exec(cardPin + '.click()');
    await waitFor(async () => !(await pinsHave()), 'unpinned');
    // rename by double-clicking the name: Enter saves, the row and the CLI show the new name; the pencil renames back
    await page.dblclick('[data-testid^=pcard-] .a-pname');
    await type('[data-testid=rename-input]', 'Platform GitOps\n');
    await waitFor(async () => (await row()).includes('Platform GitOps'), 'renamed on the row');
    assert.ok(hrm('projects', 'list').includes('Platform GitOps'), 'the CLI sees the new name');
    await exec("[...document.querySelectorAll('[data-testid^=pcard-]')].find((c) => c.innerText.includes('Platform GitOps')).querySelector('[data-act=project-rename]').click()");
    await type('[data-testid=rename-input]', 'platform-gitops\n');
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=project-cards]').innerText")).includes('platform-gitops'), 'renamed back');
    await waitFor(() => !hrm('projects', 'list').includes('Platform GitOps'), 'and on disk, before the project opens');
    // open the project by clicking the row: Sessions shows only it, with its numbers in the header
    await exec("[...document.querySelectorAll('[data-testid^=pcard-]')].find((c) => c.innerText.includes('platform-gitops')).click()");
    await hasText('[data-testid=project-title]', 'platform-gitops');
    await hasText('[data-testid=project-stats]', 'list prices');
    assert.ok(await exec("const rows = [...document.querySelectorAll('.a-srow')]; return rows.length > 0 && rows.every((r) => r.querySelector('.a-title').title.includes('platform-gitops'))"), 'only the project\'s sessions');
    await shot('06e-project-sessions');
    // the project's own Pin project pins and unpins too: the word Pinned beside its name, and its chip on the shelf
    await click('[data-testid=project-head] [data-act=project-pin]');
    await waitFor(pinsHave, 'pinned from the project\'s head');
    await $('[data-testid=project-head] [data-testid=pinned-tag]');
    await hasText('[data-testid=shelf] .pin-main[aria-current]', 'platform-gitops');
    await click('[data-testid=project-head] [data-act=project-pin]');
    await waitFor(async () => !(await pinsHave()), 'unpinned from the project\'s head');
    await hasText('[data-testid=shelf-current]', 'not pinned');
    await nav('#sessions');
    await hasText('[data-testid=page-title]', 'Sessions');
    await hasText('[data-testid=sessions-count]', 'in the last 7 days');
    // the list has no project rail of its own (the sidebar has the pinned projects): the Project picker comes with it
    await $('[data-testid=pick-project]');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=rail], .a-rail')")), 'no project rail on the page');
  });

  await test('reading a session: steps, failed command, answer and changes', async () => {
    await nav('#sessions');
    await dbl('[data-testid=read-s-main-1]');
    await hasText('[data-testid=session-title]', 'Longhorn backup target');
    // the steps inline in the chat, folded: each says what it ran; a click unfolds its output
    await hasText('[data-testid=chat] .a-steps', 'argocd app sync longhorn-staging');
    assert.ok(!(await text('[data-testid=chat]')).includes('connection closed'), 'output folded');
    await click('[data-testid=chat] .a-step:has(.a-bad) [data-act=step-open]');
    await hasText('[data-testid=chat]', 'connection closed');
    // the conversation as a chat: the prompt on the right, then the steps, then the answer, in the order they happened
    await hasText('[data-testid=chat] .a-msg.you', 'Add a Longhorn backup target');
    await hasText('[data-testid=chat] .a-msg.ai', 'What changed');
    const order = await exec("return [...document.querySelectorAll('#chat > .a-msg, #chat > .a-steps')].map((e) => e.className.split(' ')[0] + (e.classList.contains('you') ? ':you' : e.classList.contains('ai') ? ':ai' : ''))");
    assert.deepEqual(order, ['a-msg:you', 'a-steps', 'a-msg:ai'], 'prompt, steps, answer');
    await shot('07-session');
    await click('[data-testid=mode-changes]');
    await click('[data-testid=chat] [data-act=step-open]');
    await hasText('[data-testid=chat]', 's3://longhorn-backups');
    await shot('08-session-changes');
    await click('[data-testid=mode-failed]');
    await hasText('[data-testid=chat]', 'argocd app sync');
    assert.ok(!(await text('[data-testid=chat]')).includes('values-staging.yaml'), 'Failed lists only the failed command');
    await click('[data-testid=resume]');
    await waitFor(() => readLines(termLog).some((t) => t.args.join(' ') === 'run claude-main -- --resume s-main-1'), 'resume in the session account');
    await click('[data-testid=mode-all]');
  });

  await test('an open session shows new messages as its tool writes them', async () => {
    const f = path.join(home, '.claude', 'projects', 'p', 's-live.jsonl');
    try {
    const t0 = new Date().toISOString();
    // long enough to scroll
    const pair = (i, q, a) => [{ type: 'user', sessionId: 's-live', cwd: repo, timestamp: t0, message: { role: 'user', content: q } },
      { type: 'assistant', sessionId: 's-live', cwd: repo, timestamp: t0, message: { id: 'l' + i, model: 'claude-opus-5-5', usage: { input_tokens: 5, output_tokens: 5 }, content: [{ type: 'text', text: a } ] } }];
    write(f, jl([...pair(0, 'Watch me live', 'First answer.'), ...Array.from({ length: 30 }, (_, i) => pair(i + 1, 'Question ' + i, 'Answer ' + i)).flat()]));
    await nav('#session?profile=claude-main&id=s-live');
    await hasText('[data-testid=chat]', 'First answer.');
    // the sandbox has no running console, so start the watcher the page starts for an open session
    // (each redraw re-reads whether the session is open, so it is started again after each one)
    const live = () => exec("return import('./sessions.js').then((v) => import('./core.js').then((c) => v.watchLive({ ...c.S.cache.transcript.meta, open: true })))");
    await live();
    const atEnd = () => exec("const c = document.getElementById('chat'); return c.scrollHeight - c.scrollTop - c.clientHeight < 40");
    const shown = () => exec("return !document.querySelector('.a-toend').hidden");
    // not at the end: the button shows; it jumps to the end and follows
    assert.ok(!(await atEnd()) && (await shown()), 'opened at the top with the button showing');
    await click('[data-testid=follow-end]');
    await waitFor(async () => (await atEnd()) && !(await shown()), 'at the end, button gone');
    await sleep(2500);
    // a live redraw swaps the conversation in place; the page never blanks to "Opening the session…"
    await exec("window.__blank = false; new MutationObserver(() => { if (!document.getElementById('chat')) window.__blank = true; }).observe(document.getElementById('sheet'), { childList: true })");
    fs.appendFileSync(f, jl(pair(98, 'And now?', 'Written while you watched.')));
    await hasText('[data-testid=chat]', 'Written while you watched.');
    assert.ok(!(await exec('return window.__blank')), 'the page stayed on screen during the live redraw');
    await waitFor(atEnd, 'following: still at the end after new messages');
    // scrolled up: following stops, the place is kept, and the button is back
    await exec("const c = document.getElementById('chat'); c.scrollTop = 100; c.dispatchEvent(new Event('scroll'))");
    await waitFor(shown, 'the button shows again');
    await live();
    await sleep(2500);
    fs.appendFileSync(f, jl(pair(99, 'One more?', 'Another live line.')));
    await hasText('[data-testid=chat]', 'Another live line.');
    assert.equal(await exec("return document.getElementById('chat').scrollTop"), 100, 'not following: the place is kept');
    } finally { fs.rmSync(f, { force: true }); await nav('#sessions'); }
  });

  await test('tags: on a session and a project, grouped and filtered by tag, and seen by the CLI', async () => {
    await nav('#sessions');
    await $('[data-testid=session-s-main-1]');
    // the + on the row opens the editor; Enter adds a tag; Save writes it and the row shows the chip
    await click('[data-testid=session-s-main-1] .a-tagbtn');
    await type('[data-testid=tag-new]', 'release\n');
    await waitFor(async () => exec("return [...document.querySelectorAll('#tg-list input:checked')].map((i) => i.value).includes('release')"), 'release ticked');
    await click('[data-testid=tag-save]');
    await hasText('[data-testid=session-s-main-1]', 'release');
    assert.ok(JSON.parse(hrm('tags', '--json')).some((t) => t.tag === 'release' && t.sessions === 1), 'the CLI lists it');
    // Group by Tag: a release group and an untagged one; the chip filters to the tagged session
    await click('[data-testid=group-tag]');
    await waitFor(async () => (await exec("return [...document.querySelectorAll('[data-testid=group] .a-gname')].map((e) => e.textContent.trim())")).join(',').includes('release'), 'a release group');
    await hasText('#sheet', 'untagged');
    // (the toast sits over the row at this window size, so the chip is clicked by script)
    await exec("document.querySelector('[data-testid=session-s-main-1] .a-tags a.a-tag').click()");
    await $('[data-testid=chip-tag]');
    await waitFor(async () => (await exec("return document.querySelectorAll('.a-srow').length")) === 1, 'only the tagged session');
    // the Tag picker lists the tag, marked as the one in force
    await click('[data-testid=pick-tag]');
    await $('.menu [data-testid=pick-tag-release].on');
    await shot('06f-sessions-tags');
    await page.keyboard.press('Escape');
    // a project's tag reaches its sessions: tag platform-gitops from the Projects page, then filter by it
    await nav('#sessions?list=projects');
    await $('[data-testid=project-cards]');
    await exec("[...document.querySelectorAll('[data-testid^=pcard-]')].find((c) => c.innerText.includes('platform-gitops')).querySelector('.a-tagbtn').click()");
    await type('[data-testid=tag-new]', 'client-x\n');
    await click('[data-testid=tag-save]');
    await waitFor(async () => (await exec("return [...document.querySelectorAll('[data-testid^=pcard-]')].find((c) => c.innerText.includes('platform-gitops')).innerText")).includes('client-x'), 'the card shows it');
    await nav('#sessions?tag=client-x');
    await waitFor(async () => (await exec("return document.querySelectorAll('.a-srow').length")) >= 2, 'every session of the project carries the project tag');
    assert.ok(hrm('sessions', '--tag', 'client-x').includes('platform-gitops'), 'the CLI filters by tag too');
    await click('[data-testid=chip-tag]');
    await waitFor(async () => !(await exec("return location.hash")).includes('tag='), 'the ✕ of the chip takes the tag off');
  });

  await test('sessions: one filter line, and the Project and Tag pickers filter as the page\'s own rail did', async () => {
    const hash = () => exec('return location.hash');
    const items = () => exec("return [...document.querySelectorAll('.menu [role=menuitem]')].map((b) => b.innerText.replace(/\\s+/g, ' ').trim())");
    await nav('#sessions?group=date&days=30');
    await $('[data-testid=pick-project]');
    // at 1280 the filters are one line: the grouping, the range, the two pickers
    const line = await exec(`const f = document.querySelector('[data-testid=filters]'), kids = [...f.children].filter((e) => e.getBoundingClientRect().width);
      return { w: window.innerWidth, mids: kids.map((e) => { const r = e.getBoundingClientRect(); return Math.round(r.top + r.height / 2); }), low: [...f.querySelectorAll('button')].filter((b) => b.closest('.seg') ? b.closest('.seg').getBoundingClientRect().height < 28 : b.getBoundingClientRect().height < 28).length,
        text: f.innerText.replace(/\\s+/g, ' ') };`);
    assert.equal(line.w, 1280);
    assert.ok(Math.max(...line.mids) - Math.min(...line.mids) <= 1, 'one line: ' + line.mids);
    assert.equal(line.low, 0, 'every control at least 28 px tall');
    assert.ok(/Group by ?Project ?Date ?Account ?Tool ?Tag ?Range ?7 d ?30 d ?All ?Project ?Tag/.test(line.text), line.text);
    // the Project picker lists what the rail listed: Live now and All projects first, the projects with their counts, every project last
    await click('[data-testid=pick-project]');
    await $('.menu [data-testid=pick-live]');
    const list = await items();
    assert.equal(list[0], 'Live now');
    assert.ok(/^All projects \d+$/.test(list[1]), list[1]);
    assert.ok(list.some((t) => /^platform-gitops \d+$/.test(t)), 'a project with its count: ' + list);
    assert.equal(list[list.length - 1], 'Every project, with costs →');
    assert.ok(await exec("return document.querySelector('.menu [data-testid=pick-all]').classList.contains('on')"), 'All projects is the choice in force');
    // a project: its sessions, with the grouping and the range kept in the address
    await page.click('.menu [role=menuitem]:has-text("platform-gitops")');
    await hasText('[data-testid=project-title]', 'platform-gitops');
    assert.equal(await hash(), '#sessions?group=date&days=30&project=' + encodeURIComponent('github.com/example/platform-gitops'));
    // Live now: the filter, said by its chip; the ✕ takes it off
    await nav('#sessions?group=date&days=30');
    await click('[data-testid=pick-project]');
    await click('.menu [data-testid=pick-live]');
    await $('[data-testid=chip-live]');
    assert.equal(await hash(), '#sessions?group=date&days=30&live=1');
    await click('[data-testid=chip-live]');
    await waitFor(async () => (await hash()) === '#sessions?group=date&days=30', 'the live filter off');
    // the Tag picker: every tag with its chip and its count; one filters to what carries it
    await click('[data-testid=pick-tag]');
    await $('.menu [data-testid=pick-tag-release]');
    assert.ok((await items()).some((t) => /^release \d+$/.test(t)) && (await exec("return !!document.querySelector('.menu [data-testid=pick-tag-release] .a-tag')")), 'a tag as its chip, with its count');
    await click('.menu [data-testid=pick-tag-release]');
    await $('[data-testid=chip-tag]');
    assert.equal(await hash(), '#sessions?group=date&days=30&tag=release');
    await waitFor(async () => (await exec("return document.querySelectorAll('.a-srow').length")) === 1, 'only the tagged session');
    // All projects takes every filter off
    await click('[data-testid=pick-project]');
    await click('.menu [data-testid=pick-all]');
    await waitFor(async () => (await hash()) === '#sessions?group=date&days=30', 'every project again');
    // Every project, with costs → opens the list of projects, a view of Sessions with its way back
    await click('[data-testid=pick-project]');
    await click('.menu [data-testid=pick-projects]');
    await waitFor(async () => (await hash()) === '#sessions?list=projects', 'the list of projects');
    await $('[data-testid=project-cards]');
    assert.equal(await exec("return document.querySelector('.back-chip').getAttribute('href')"), '#sessions', 'with the way back to Sessions');
  });

  await test('OpenCode and Antigravity sessions are listed and readable', async () => {
    await nav('#sessions');
    await waitFor(async () => (await exec("return [...new Set([...document.querySelectorAll('.a-srow .a-acct')].map((e) => e.title.split(' · ')[0]))].sort().join()")) === 'Antigravity,Claude Code,Codex,OpenCode', 'sessions of the four tools');
    const noFolder = await exec("return [...document.querySelectorAll('[data-testid=group]')].find((g) => g.textContent.includes('No folder')).textContent");
    assert.ok(!noFolder.includes('github.com'), 'a session without a folder has no repository');
    // (how long it is: beside the inspector a row is its drawn columns, and the inspector says it)
    await click('[data-testid=session-agy-conv-1]');
    await waitFor(async () => /[12] messages?/.test(await exec("return document.querySelector('[data-testid=pane] .a-facts').innerText")), 'the inspector says how long it is');
    await dbl('[data-testid=read-ses_oc1]');
    await hasText('[data-testid=session-title]', 'Fix the flaky build');
    await hasText('[data-testid=chat]', 'cargo test --workspace');
    await hasText('[data-testid=chat]', 'The build is stable again.');
    await nav('#sessions');
    await dbl('[data-testid=read-agy-conv-1]');
    await hasText('[data-testid=chat]', 'Explain the release script');
    await hasText('[data-testid=chat]', 'It builds hrm.exe and the installer.');
    await click('[data-testid=resume]');
    await waitFor(() => readLines(termLog).some((t) => t.args.join(' ') === 'run agy-main -- --conversation agy-conv-1'), 'resume the Antigravity conversation');
  });

  await test('a turn with thousands of steps shows its first and last steps until asked', async () => {
    const steps = [];
    for (let k = 0; k < 2000; k++) steps.push({ type: 'response_item', timestamp: now, payload: { type: 'function_call', name: 'exec_command', call_id: 'c' + k, arguments: JSON.stringify({ cmd: 'step ' + k }) } });
    write(path.join(home, '.codex', 'sessions', '2026', '11', '01', 'rollout-2026-11-01T11-00-00-cx-long.jsonl'), jl([
      { type: 'session_meta', timestamp: now, payload: { id: 'cx-long', cwd: repo } },
      { type: 'event_msg', timestamp: now, payload: { type: 'user_message', message: 'Run the long migration' } }, ...steps,
      { type: 'response_item', timestamp: now, payload: { type: 'message', role: 'assistant', content: [{ type: 'output_text', text: 'Migration done.' }] } }]));
    await nav('#session?profile=codex-main&id=cx-long');
    await hasText('[data-testid=chat]', 'Migration done.');
    assert.equal(await exec("return document.querySelectorAll('#chat .a-step, #chat .a-more').length"), 11, 'first 5, a link, last 5');
    await hasText('[data-testid=more-steps]', 'Show 1,990 more steps');
    await click('[data-testid=more-steps]');
    await waitFor(async () => (await exec("return document.querySelectorAll('#chat .a-step').length")) === 2000, 'all steps shown');
  });

  await test('export a session as Markdown', async () => {
    const out = path.join(sb, 'export.md');
    await nav('#session?profile=claude-main&id=s-main-1');
    await hasText('[data-testid=session-title]', 'Longhorn');
    // the native save dialog cannot be driven; answer it with a path instead
    await exec('window.__TAURI__.dialog.save = async () => arguments[0]', [out]);
    await click('[data-testid=export-md]');
    await waitFor(() => fs.existsSync(out), 'export file');
    const md = fs.readFileSync(out, 'utf8');
    assert.ok(md.startsWith('# Longhorn backup target for staging'));
    assert.ok(md.includes('## You') && md.includes('Add a Longhorn backup target for staging'));
    assert.ok(md.includes('`Bash` argocd app sync longhorn-staging (failed)'));
    assert.ok(md.includes('What changed'));
  });

  await test('session: the rail\'s actions at 1280: one action for the state, Resume as…, Export as Markdown, the rest behind ⋯; the modes in the head', async () => {
    await nav('#session?profile=claude-main&id=s-main-1');
    await hasText('[data-testid=session-title]', 'Longhorn');
    // (Resume as… is there when the tool has another account; it is checked where a session is resumed as one)
    const head = () => exec(`const a = document.querySelector('[data-testid=session-actions]'), bs = [...a.querySelectorAll('button')].filter((b) => b.dataset.act !== 'resume-as-menu'), sheet = document.getElementById('sheet'), rail = document.querySelector('[data-testid=session-rail]');
      const vis = (sel) => [...document.querySelectorAll(sel)].filter((b) => b.getBoundingClientRect().width).map((b) => b.dataset.act);
      return { w: window.innerWidth, heights: [...new Set(bs.map((b) => Math.round(b.getBoundingClientRect().height)))], acts: bs.map((b) => b.dataset.act), named: bs.every((b) => (b.textContent.trim() || b.getAttribute('aria-label') || '').length > 0),
        inside: rail.getBoundingClientRect().right <= sheet.getBoundingClientRect().right && bs.every((b) => b.getBoundingClientRect().right <= rail.getBoundingClientRect().right) && sheet.scrollWidth <= sheet.clientWidth,
        modes: [...new Set([...document.querySelectorAll('.page-head [data-tour=modes] button')].map((b) => Math.round(b.getBoundingClientRect().top)))].length, h1: Math.round(document.querySelector('[data-testid=session-title]').getBoundingClientRect().height),
        primary: vis('#sheet .btn.primary, #sheet .btn-primary'), tonal: vis('#sheet .btn.tonal') };`);
    const d = await head();
    assert.equal(d.w, 1280);
    assert.ok(d.inside && d.named, 'the actions inside the rail, each with a name: ' + JSON.stringify(d));
    assert.deepEqual(d.heights, [36], 'each 36 px tall');
    assert.deepEqual(d.acts, ['resume', 'terminal-menu', 'export-md', 'session-menu'], 'Resume with its ▾, Export as Markdown, ⋯');
    assert.ok((await exec("return document.querySelector('[data-testid=resume]').textContent.trim()")).startsWith('Resume in') && (await exec("return document.querySelector('[data-testid=export-md]').textContent.trim()")) === 'Export as Markdown', 'said in words');
    assert.deepEqual([d.primary, d.tonal], [[], ['resume', 'terminal-menu']], 'the one filled button of the screen is New session in the top bar; the page\'s action for the state is Resume, with the ▾ that is part of it');
    assert.equal(d.modes, 1, 'All, Changes and Failed on one row in the head');
    // a title of three lines moves nothing: the name is cut on its line (whole on hover), the modes stay beside it
    await exec("document.querySelector('[data-testid=session-title] .trunc').textContent = 'Longhorn backup target for staging, and every other cluster too '.repeat(4)");
    const long = await head();
    assert.ok(long.inside && long.modes === 1 && long.h1 <= 40, 'a long title is one line, inside the page: ' + JSON.stringify(long));
    // the rest is behind ⋯; the ▾ chooses the terminal
    await click('[data-testid=session-menu]');
    await hasText('.menu', 'Open the log file folder');
    await page.keyboard.press('Escape');
    await click('[data-testid=session-actions] [data-act=terminal-menu]');
    await hasText('.menu', 'Open sessions in a console window');
    await page.keyboard.press('Escape');
    // the five readouts, the conversation and its three views are all there
    assert.equal(await exec("return document.querySelectorAll('#sheet .account-stat').length"), 5, 'five readouts');
    assert.ok(await exec("return !!document.querySelector('[data-testid=conv-panel] [data-testid=chat]') && !!document.querySelector('[data-testid=follow-end]')"), 'the conversation, with its ↓ Latest');
    // the rail's facts: the project with its pin, the folder, the account, the tags
    const facts = await exec("return [...document.querySelectorAll('[data-testid=session-rail] .a-facts dt')].map((e) => e.textContent)");
    for (const f of ['Project', 'Folder', 'Account', 'Started', 'Steps', 'Tags']) assert.ok(facts.includes(f), 'the rail says ' + f + ': ' + facts);
    assert.ok(await exec("return !!document.querySelector('[data-testid=session-rail] [data-testid=session-pin][data-act=project-pin]') && !!document.querySelector('[data-testid=session-rail] [data-act=tag-edit]')"), 'Pin project and the tags are in the rail');
    // a session running here (the sandbox has no console, so the transcript is answered as open): the action is
    // Follow, and Resume is behind ⋯ with the terminal choice
    await exec(`const t = window.__TAURI__; window.__core = t.core;
      t.core = { ...t.core, invoke: (cmd, a, o) => window.__core.invoke(cmd, a, o).then((r) => (a && a.op === 'transcript' ? { ...r, meta: { ...r.meta, open: true, source_path: '' } } : r)) };`);
    try {
      await nav('#sessions');
      await nav('#session?profile=claude-main&id=s-main-1');
      await $('[data-testid=follow-live]');
      const live = await head();
      assert.deepEqual(live.acts, ['follow-end', 'export-md', 'session-menu'], 'a running session: Follow, Export, ⋯');
      assert.ok(live.inside, 'inside the rail');
      assert.deepEqual([live.primary, live.tonal], [[], ['follow-end']], 'Follow is the action for the state');
      await hasText('#sheet .a-pill.live', 'Live');
      assert.ok(await exec("return !!document.querySelector('#sheet .a-pill.live svg')"), 'said with an icon and a word, not a colour alone');
      await click('[data-testid=session-menu]');
      assert.deepEqual(await exec("return [...document.querySelectorAll('.menu [role=menuitem]')].filter((b) => !(b.dataset.testid || '').startsWith('resume-as-')).map((b) => b.textContent.trim().replace(/Resume in .*/, 'Resume in …'))"),
        ['Resume in …', 'Tell…', 'Family status', 'Tags…', 'Move under a session…', 'Open sessions in Windows Terminal', 'Open sessions in a console window', 'Open the log file folder'], 'Resume, the tags, the terminal and the log folder behind ⋯ (with Resume as …, checked where a session is read)');
      await page.keyboard.press('Escape');
    } finally { await exec('window.__TAURI__.core = window.__core'); await nav('#sessions'); }
  });

  await test('accounts: a card and a chip per tool, a header that folds, Add account as a dialog; a session with its Conversation panel', async () => {
    await nav('#accounts');
    await $('[data-testid=accounts-table]');
    const d = await exec(`return {
        groups: [...document.querySelectorAll('[data-testid=accounts-table] .tool-group-header h2')].map((t) => t.textContent),
        chips: [...document.querySelectorAll('[data-testid=tool-filter] [data-act=acct-tool]')].map((a) => a.textContent.trim().replace(/ \\d+$/, '')),
        icons: [...document.querySelectorAll('[data-testid=tool-filter] [data-act=acct-tool] img.ticon, .tool-group-header img.ticon')].map((i) => i.getAttribute('src')),
      };`);
    // only the tools with an account: one that is installed and has none (GitHub Copilot, on a computer that has it) takes no room
    const has = new Set(JSON.parse(hrm('list', '--json')).map((p) => p.harness));
    const want = [['claude', 'Claude Code'], ['codex', 'Codex'], ['opencode', 'OpenCode'], ['agy', 'Antigravity'], ['pi', 'Pi'], ['omp', 'Oh My Pi'], ['copilot', 'GitHub Copilot'], ['dsh', 'DeepSeek Harness'], ['grok', 'Grok']].filter(([id]) => has.has(id));
    assert.ok(want.length >= 3 && want.length < 9, 'some tools have an account and some have none: ' + [...has]);
    assert.deepEqual(d.groups, want.map(([, n]) => n), 'accounts grouped by tool, one card each');
    assert.deepEqual(d.chips, ['All', ...want.map(([, n]) => n)], 'a chip for each tool, with its count');
    const svgs = want.map(([t]) => `icons/${t}.svg`);
    assert.deepEqual(d.icons, [...svgs, ...svgs], 'the official icon of each tool, on its chip and on its group');
    // a tool chip shows only that tool; a group header folds its accounts away
    await click('[data-testid=chip-codex]');
    await waitFor(async () => (await exec("return document.querySelectorAll('[data-testid=accounts-table] .tool-group-card').length")) === 1, 'only Codex');
    await click('[data-testid=chip-all]');
    await click('[data-testid=group-claude] [data-act=acct-fold]');
    await waitFor(async () => !(await exec("return !!document.querySelector('[data-testid=row-claude-main]')")), 'Claude Code folded');
    await click('[data-testid=group-claude] [data-act=acct-fold]');
    await $('[data-testid=row-claude-main]');
    await click('[data-testid=add-account]');
    await $('.modal-card .aa-tool');
    await exec("document.querySelector('[data-act=dialog-close]').click()");
    await nav('#session?profile=claude-main&id=s-main-1');
    await $('[data-testid=chat]');
    const r = await exec("return { panel: !!document.querySelector('[data-testid=conv-panel]'), modes: [...document.querySelectorAll('[data-tour=modes] button')].map((a) => a.textContent.trim()), resume: document.querySelector('[data-testid=resume]').textContent.trim() }");
    assert.ok(r.panel, 'the Conversation panel');
    assert.deepEqual(r.modes, ['All', 'Changes', 'Failed']);
    assert.ok(r.resume.startsWith('Resume in'));
  });

  // The design's measurements (the 1.10 shell, the type scale, the page heads, the badges): tests of their own
  await designTests({ test, exec, nav, $, click, waitFor, assert, page, shot });

  // Each page has the design page's sections, in its order: the titles of the design (rendered from the canvas)
  // must appear among the page's headings in that order; headings named by data (accounts, routes) may sit between.
  await test('library: ONE head for its five tabs: "Library", the open tab\'s status sentence and its actions, and no second h1 under the tabs', async () => {
    const want = { mcp: [/^(\d+ servers? shared with \d+ tools?; |No MCP server yet\.)/, ['mcp-import', 'mcp-add']], skills: [/^(\d+ skills? installed|No skill yet\.)/, ['skill-install']], prompts: [/ is the file .+ reads; \d+ saved versions?\.$|^No tool is shown/, ['prompt-new']],
      apps: [/^\d+ of \d+ tools installed; /, ['apps-check']], routes: [/^The local router is (running|stopped)/, ['provider-add', 'route-add']] };
    const heads = [];
    for (const [tab, [status, acts]] of Object.entries(want)) {
      await nav('#library?tab=' + tab);
      await drawn('#library?tab=' + tab);
      await $(`#sheet [data-testid=lib-tab-${tab}][aria-current=page]`);
      // (Apps says "Reading…" until each tool's version is read)
      await waitFor(async () => status.test((await text('[data-testid=page-status]')).trim()), `${tab}: the status sentence is the tab's own`);
      const d = await exec(`const q = (s) => document.querySelector(s), head = q('#sheet .page-head'), nav = q('#sheet [data-testid=lib-tabs]'), kids = [...q('#sheet > .page-body').children];
        return { h1: [...document.querySelectorAll('#sheet h1')].map((h) => h.textContent.trim()), order: [kids.indexOf(head), kids.indexOf(nav)], on: [...nav.querySelectorAll('[aria-current=page]')].map((a) => a.dataset.testid),
          acts: [...head.querySelectorAll('.actions [data-testid]')].map((b) => b.dataset.testid), primary: document.querySelectorAll('#sheet .btn.primary, #sheet .btn-primary').length, tonal: head.querySelectorAll('.actions .btn.tonal').length,
          head: [Math.round(head.getBoundingClientRect().top), Math.round(nav.getBoundingClientRect().top)], strip: !q('#subnav') && q('#notice').nextElementSibling === q('#sheet'), find: q('#find').placeholder }`);
      assert.deepEqual(d.h1, ['Library'], `${tab}: one h1, and it says Library`);
      assert.deepEqual(d.order, [0, 1], `${tab}: the head, then the tabs, then the tab's body`);
      assert.deepEqual(d.on, ['lib-tab-' + tab], `${tab}: its tab is the chosen one`);
      for (const a of acts) assert.ok(d.acts.includes(a), `${tab}: ${a} is in the head: ${d.acts}`);
      assert.deepEqual([d.primary, d.tonal], [0, 1], `${tab}: its main action is tonal (New session is the window's one primary)`);
      assert.ok(d.strip, `${tab}: nothing between the top bar and the page`);
      assert.equal(d.find, { mcp: 'Filter MCP servers', skills: 'Filter skills' }[tab] || 'Search sessions', `${tab}: the search box says what it does here`);
      heads.push(d.head.join());
    }
    assert.equal(new Set(heads).size, 1, 'the head and the tabs stay where they are from tab to tab: ' + heads);
    // a tab is a link: choosing one changes the head's sentence and actions with it
    await click('[data-testid=lib-tab-skills]');
    await $('#sheet .page-head [data-testid=skill-install]');
    assert.ok(!(await exec("return !!document.querySelector('#sheet .page-head [data-testid=apps-check]')")), 'the actions of the tab before are gone');
  });

  await test('every page has the sections of its design page, in order', async () => {
    const want = {
      '#home': ['Needs attention', 'Running now', 'Pick up where you left off', 'New session', 'Activity, 53 weeks', 'Latest replies'],
      '#accounts': ['Accounts', 'Claude Code', 'Codex', 'OpenCode', 'Antigravity'],
      '#account?name=claude-main': ['claude-main', 'Limits', 'Login and folder', 'Tokens per day · 30 days', 'By model · 30 days', 'Recent sessions'],
      '#sessions?list=projects': ['Projects', 'Where the tokens and the cost went'],
      '#sessions': ['Sessions', 'platform-gitops'],
      '#session?profile=claude-main&id=s-main-1': ['Longhorn backup target for staging', 'Conversation'],
      '#computers': ['Computers', 'Choose how your computers sync'],
      '#usage': ['Usage', 'Tokens per day', 'By project', 'By account', 'By model'],
      '#library?tab=routes': ['Library', 'Local router', 'Routes', 'Connections', 'Recent requests through the router'],
      '#library?tab=mcp': ['Library', 'Write to each tool'], '#library?tab=skills': ['Library', 'Installed'], '#library?tab=prompts': ['Library', 'The file now'],
      '#library?tab=apps': ['Library', 'Installed', 'Harness Manager'],
      '#settings':['Settings', 'Appearance'], '#settings?tab=limits': ['Settings', 'Limits'], '#settings?tab=backups': ['Settings', 'Backups'], '#settings?tab=archive': ['Settings', 'Session archive'],
      '#cli': ['CLI reference', 'Accounts', 'Run', 'Usage and limits', 'Sessions and projects', 'Shared setup', 'Routing and setup'],
    };
    // the replies panel as the design opens it (an earlier test left the full log open)
    await nav('#home');
    await $('[data-testid=activity]');
    if (await exec("return !!document.querySelector('[data-testid=request-log]')")) await click('[data-testid=request-log-open]');
    for (const [h, titles] of Object.entries(want)) {
      await nav(h);
      await drawn(h);
      await waitFor(async () => {
        const got = await exec("return [...document.querySelectorAll('#sheet h1, #sheet h2, #sheet .panel-title')].map((e) => e.textContent.replace(/\\s+/g, ' ').trim())");
        let i = 0;
        for (const g of got) if (i < titles.length && g.startsWith(titles[i])) i++;
        return i === titles.length;
      }, `${h}: ${titles.join(' / ')}`);
    }
    // Settings: the sections in the drawing's order, and as many rows in each as its head counts
    await nav('#settings');
    await $('[data-testid=sec-appearance]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=set-nav] a .t')].map((a) => a.textContent.trim())"), ['Appearance', 'Window and terminal', 'Sessions', 'Updates', 'Limits', 'Connections', 'Log', 'Maintenance', 'Backups', 'Session archive', 'Computers and sync', 'Apps', 'CLI reference'], 'the sections (Session archive is its own, after Backups), then the three pages reached from here');
    assert.ok(await exec("return [...document.querySelectorAll('[data-testid=set-nav] a')].every((a) => !!a.querySelector('svg'))"), 'each with its mark');
    const counts = [], listed = await exec("return [...document.querySelectorAll('[data-testid=set-nav] a[data-act=set-tab] .n')].map((n) => +n.textContent)");
    for (const id of ['appearance', 'window', 'sessions', 'updates', 'limits', 'connections', 'log', 'maintenance', 'backups', 'archive']) {
      await nav('#settings?tab=' + id);
      await $(`[data-testid=sec-${id}]`);
      const [rows, says] = await exec("return [document.querySelectorAll('.set-pane .srow[data-key^=setting-]').length, document.querySelector('.set-pane .pane-head .muted').textContent]");
      assert.equal(says, `${rows} settings`, `${id}: the head counts its rows`);
      counts.push(rows);
    }
    assert.deepEqual(counts, [5, 7, 5, 3, 2, 3, 3, 3, 3, 6], 'settings per section: Appearance has Text size too, Window and terminal has Session states, Sessions has the three family switches, Skip permission prompts and Switch account at a limit, how long a request waits, the own terminal and hrm on the PATH, Updates has Install updates automatically, Connections has the phone push relay; Backups keeps the data folder, the automatic backups and their transcripts (their copy in the sync folder comes with a folder in use); Session archive has the age, Leave out accounts, big sessions, keep, encrypt and the location');
    assert.equal(counts.reduce((a, b) => a + b, 0), 40, 'as many settings as before the archive became a section of its own, the five of Sessions, and Install updates automatically');
    assert.deepEqual(listed, counts, 'the list of sections says how many settings each holds');
  });

  await test('usage is a page of its own: the period, the totals, a column per day, and the tokens by project, by account and by model; Accounts keeps each tool\'s totals and draws no chart', async () => {
    // Accounts draws no chart now: a tool's band keeps the period's tokens and ≈ cost
    await nav('#accounts');
    await $('[data-testid=accounts-table]');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=usage-panel], [data-testid=usage-ledger], [data-testid=models-panel], [data-act=acct-fold][data-h=charts]')")), 'no chart on Accounts, and nothing to fold one');
    await hasText('[data-testid=group-codex] .tool-group-header', 'tokens');
    await hasText('[data-testid=group-codex] .tool-group-header', 'in 7 days');
    // Usage, from the rail: a page of its own
    await click('[data-testid=nav-usage]');
    await waitFor(() => exec("return location.hash === '#usage'"), 'Usage has its own address');
    await drawn('usage');
    await hasText('[data-testid=page-title]', 'Usage');
    assert.equal(await exec("return document.querySelector('aside.rail a.active').dataset.testid"), 'nav-usage', 'its item is lit');
    await $('[data-testid=usage-panel] [data-testid=usage-ledger]');
    assert.ok(/used tokens in the last 7 days/.test(await text('[data-testid=page-status]')), 'the status counts the period: ' + (await text('[data-testid=page-status]')));
    assert.deepEqual(await exec("return [...document.querySelectorAll('.page-head .seg button')].map((b) => b.textContent.trim() + (b.getAttribute('aria-pressed') === 'true' ? '*' : ''))"), ['7 d*', '14 d', '30 d', 'All'], 'the period: the ranges the app reads, and all time');
    assert.ok(await exec("return !!document.querySelector('.page-head [data-testid=u-csv]')"), 'Export CSV in the head');
    // the totals: every token of the period, its ≈ cost at list prices, the share read from cache, the busiest day
    const facts = () => exec(`const t = (id) => document.querySelector('[data-testid=' + id + ']'), rows = (id) => [...t(id).querySelectorAll('.u-brow')];
      const num = (s) => { const m = /([\\d.]+)([kMB]?)/.exec(s); return m ? +m[1] * ({ k: 1e3, M: 1e6, B: 1e9 }[m[2]] || 1) : NaN; };
      const titles = [...t('usage-ledger').querySelectorAll('g[data-day] title')].map((x) => x.textContent);
      return {
        tokens: t('u-tokens').textContent, cost: t('u-cost').querySelector('b').textContent, cache: t('u-cache').textContent, busiest: t('u-busiest').textContent, note: t('usage-totals').querySelector('.aside').textContent,
        total: num(t('u-tokens').querySelector('b').textContent),
        days: titles.length, now: [...t('usage-ledger').querySelectorAll('g[data-day]')].map((g) => g.classList.contains('now')).lastIndexOf(true), sum: titles.reduce((s, x) => s + +(/: ([\\d,]+) tokens/.exec(x) || [0, '0'])[1].replace(/,/g, ''), 0),
        names: [...t('usage-ledger').querySelectorAll('.u-days span')].map((s) => s.textContent).filter(Boolean).length, label: t('usage-ledger').querySelector('svg').getAttribute('aria-label'),
        heads: ['by-project', 'by-account', 'models-panel'].map((id) => t(id).querySelector('h2').textContent + ' | ' + t(id).querySelector('header span').textContent),
        shares: ['by-project', 'by-account', 'models-panel'].map((id) => rows(id).map((r) => r.querySelector('.p').textContent)),
        first: ['by-project', 'by-account', 'models-panel'].map((id) => rows(id).map((r) => r.querySelector('.u-bar').classList.contains('acc')).join()),
        project: rows('by-project').map((r) => r.querySelector('.k').textContent), account: rows('by-account').map((r) => r.querySelector('.k').textContent), model: rows('models-panel').map((r) => r.querySelector('.k').textContent),
        link: [t('by-account').querySelector('.k a').getAttribute('href'), t('by-project').querySelector('.k a').getAttribute('href')],
        wide: document.getElementById('sheet').scrollWidth - document.getElementById('sheet').clientWidth,
      };`);
    const d = await facts();
    assert.ok(/^[\d.]+[kMB]?tokens, .+ to .+$/.test(d.tokens), 'the tokens of the period, with its days: ' + d.tokens);
    assert.ok(/^≈ \$\d+\.\d\d$/.test(d.cost), 'the cost is an estimate at list prices, so it carries ≈: ' + d.cost);
    assert.ok(/^\d+%read from cache$/.test(d.cache) && /busiest day, \w+/.test(d.busiest), 'the cache share and the busiest day: ' + d.cache + ' / ' + d.busiest);
    assert.ok(d.note.includes('Subscriptions are not billed per token'), 'what the dollar figure is');
    // a column per day, today marked, every day named; the days add up to the total (the chart counts what the totals count)
    assert.deepEqual([d.days, d.now, d.names], [7, 6, 7], 'seven days, the last one today, each with its name');
    assert.ok(Math.abs(d.sum - d.total) <= d.total * 0.06 + 1, `the days add up to the total: ${d.sum} of ${d.total}`);
    assert.ok(d.label.startsWith('Tokens per day, 7 days. The busiest: '), 'the chart says itself to a screen reader: ' + d.label);
    // where the tokens went: three breakdowns, each row with its share as a number (the bar is not the only sign), the biggest first
    assert.deepEqual(d.heads, ['By project | share of tokens', 'By account | share of tokens', 'By model | share of tokens']);
    for (const [i, name] of ['project', 'account', 'model'].entries()) {
      const pct = d.shares[i].map((s) => (s === '<1%' ? 0.5 : parseFloat(s)));
      assert.ok(pct.length >= 1 && d.shares[i].every((s) => /^(<1|\d+)%$/.test(s)), `by ${name}: every row says its share: ${d.shares[i]}`);
      assert.deepEqual(pct, [...pct].sort((x, y) => y - x), `by ${name}: the biggest first`);
      assert.ok(Math.abs(pct.reduce((s, v) => s + v, 0) - 100) <= pct.length + 1, `by ${name}: the shares are the whole: ${d.shares[i]}`);
      assert.ok(d.first[i].startsWith('true') && !d.first[i].slice(4).includes('true'), `by ${name}: the biggest row's bar is the accent one`);
    }
    assert.ok(d.project.includes('platform-gitops'), 'the projects of the period: ' + d.project);
    assert.ok(d.account.includes('claude-main') && d.account.includes('codex-main'), 'the accounts that ran: ' + d.account);
    assert.ok(d.model.includes('claude-opus-5-5'), 'the models that answered: ' + d.model);
    assert.deepEqual(d.link, ['#account?name=' + d.account[0], d.link[1]], 'an account opens its page');
    assert.ok(d.link[1].startsWith('#sessions?project='), 'a project opens its sessions: ' + d.link[1]);
    // an account's tokens and its ≈ cost, priced from the catalogue, with its days as a line: what its row on Accounts carried
    await waitFor(async () => /≈ \$\d+\.\d\d/.test(await text('[data-testid=cost-claude-main]')), 'a cost on the Claude account');
    assert.ok(await exec("return !!document.querySelector('[data-testid=by-account] .u-brow .spark svg')"), 'its days as a line');
    assert.ok(d.wide <= 0, 'no sideways scroll: ' + d.wide);
    await shot('09-usage');
    // another period: read again, thirty columns, and the status says so; Accounts' totals follow
    await click('[data-testid=u-days-30]');
    await waitFor(async () => (await exec("return document.querySelectorAll('[data-testid=usage-ledger] g[data-day]').length")) === 30, 'thirty days');
    await hasText('[data-testid=page-status]', 'in the last 30 days');
    const m = await facts();
    assert.ok(Math.abs(m.sum - m.total) <= m.total * 0.06 + 1, `30 days add up too: ${m.sum} of ${m.total}`);
    await shot('09c-usage-30d');
    // all time: every day from the first with usage, the status says since when, and the columns still add up
    await click('[data-testid=u-days-0]');
    await hasText('[data-testid=page-status]', 'used tokens since ');
    const all = await facts();
    assert.ok(all.days >= 1 && Math.abs(all.sum - all.total) <= all.total * 0.06 + 1, `all time adds up too: ${all.sum} of ${all.total} in ${all.days} columns`);
    await shot('09d-usage-all');
    await click('[data-testid=u-days-30]');
    await hasText('[data-testid=page-status]', 'in the last 30 days');
    // the rail: Usage stands second, after Today
    assert.deepEqual(await exec("return [...document.querySelectorAll('#nav-main a[data-nav]')].map((a) => a.dataset.nav)"), ['home', 'usage', 'sessions', 'projects', 'accounts', 'library']);
    await nav('#accounts');
    await hasText('[data-testid=group-codex] .tool-group-header', 'in 30 days');
    await nav('#usage');
    await drawn('usage');
    await click('[data-testid=u-days-7]');
    await waitFor(async () => (await exec("return document.querySelectorAll('[data-testid=usage-ledger] g[data-day]').length")) === 7, 'seven days again');
    // dark, and the window at 1100 by 720: nothing runs off the side
    await exec("document.documentElement.dataset.theme = 'dark'");
    await shot('09b-usage-page');
    await exec("document.documentElement.dataset.theme = 'light'");
    try {
      await page.setViewportSize({ width: 1100, height: 720 });
      await sleep(300);
      assert.ok((await facts()).wide <= 0, 'no sideways scroll at 1100');
      await shot('09d-usage-1100');
    } finally { await page.setViewportSize({ width: 1280, height: 800 }); }
  });

  await test('routing: add a provider and a route, start and stop the router', async () => {
    const port = 20000 + (process.pid % 20000);
    hrm('settings', 'router_port', String(port));
    await nav('#routing');
    await click('[data-testid=provider-add]');
    for (const [preset, name, format, url] of [
      ['anthropic', 'Anthropic API', 'anthropic', 'https://api.anthropic.com'],
      ['openai', 'OpenAI API', 'openai', 'https://api.openai.com/v1'],
    ]) {
      await select('#pv-preset', preset);
      assert.deepEqual(await exec("return ['pv-name','pv-format','pv-url'].map((id) => document.getElementById(id).value)"), [name, format, url]);
    }
    await select('#pv-preset', 'custom');
    await type('[data-testid=pv-id]', 'openrouter');
    await select('[data-testid=pv-format]', 'openai');
    await type('[data-testid=pv-url]', 'https://openrouter.ai/api/v1');
    await type('[data-testid=pv-models]', 'deepseek/deepseek-v4, z-ai/glm-5');
    await type('[data-testid=pv-key]', 'sk-or-e2e');
    // tested before it is added: an address nothing answers at is refused, and the dialog stays to be corrected
    assert.equal(await exec("return document.getElementById('pv-test').checked"), true);
    const asked = [];
    const gate = http.createServer((q, s) => { asked.push(`${q.method} ${q.url} ${q.headers.authorization}`); s.writeHead(401, { 'content-type': 'application/json' }); s.end('{"error":"no such key"}'); });
    await new Promise((ok) => gate.listen(0, '127.0.0.1', ok));
    try {
      const at = `http://127.0.0.1:${gate.address().port}/v1`;
      await type('[data-testid=pv-url]', at);
      await click('[data-testid=pv-save]');
      await waitFor(async () => (await exec("return document.getElementById('notice-text')?.textContent || ''")).includes(`${at}/chat/completions answered 401: {"error":"no such key"}`), 'the failed test is reported');
      assert.deepEqual(asked, ['POST /v1/chat/completions Bearer sk-or-e2e'], 'asked as the router would ask');
    } finally { gate.close(); }
    assert.ok(await exec("return !!document.getElementById('pv-save')"), 'the dialog stays open');
    assert.deepEqual(JSON.parse(hrm('provider', 'list', '--json')), [], 'a provider that failed its test is not saved');
    await type('[data-testid=pv-url]', 'https://openrouter.ai/api/v1');
    await click('[data-testid=pv-test]');
    await waitFor(() => exec("return !document.getElementById('pv-save').disabled && !document.getElementById('pv-test').checked"), 'the test is off and the button is back');
    await click('[data-testid=pv-save]');
    await hasText('[data-testid=providers]', 'openrouter');
    await click('[data-testid=route-add]');
    await type('[data-testid=rt-id]', 'cheap');
    await select('[data-testid=rt-mode]', 'aggregate');
    await click('[data-testid=rt-save]');
    await hasText('[data-testid=routes]', 'cheap');
    await click('[data-testid=router-start]');
    await hasText('[data-testid=router-state]', 'running');
    await shot('10-routing');
    assert.ok(hrm('router', 'models', 'cheap').includes('hm-openrouter--z-ai/glm-5'));
    hrm('router', 'stop');
    // a routed account's daily spend cap: set in its settings, shown on the accounts list
    hrm('add', 'capped', '--route', 'cheap');
    await nav('#account?name=capped&tab=settings');
    await type('[data-testid=cap-input]', '5');
    await click('[data-testid=cap-save]');
    await waitFor(() => (JSON.parse(fs.readFileSync(path.join(data, 'profiles.json'), 'utf8')).profiles.find((x) => x.name === 'capped') || {}).daily_cap_usd === 5, 'cap saved');
    await nav('#accounts');
    await hasText('[data-testid=row-capped]', '$5.00 daily cap');
    await shot('10b-accounts-cap');
    hrm('remove', 'capped');
  });

  await test('add an account on a server of your own: it is asked for its models, the account and its connection are saved together, and removing them leaves nothing', async () => {
    const asked = [];
    const own = http.createServer((q, s) => {
      asked.push(`${q.method} ${q.url} ${q.headers.authorization || 'no key'}`);
      s.writeHead(q.url === '/v1/responses' ? 404 : 200, { 'content-type': 'application/json' });
      s.end(q.url === '/v1/models' ? '{"data":[{"id":"qwen-e2e"}]}' : '{"choices":[{"message":{"content":"ok"}}]}');
    });
    await new Promise((ok) => own.listen(0, '127.0.0.1', ok));
    const list = () => JSON.parse(fs.readFileSync(path.join(data, 'profiles.json'), 'utf8'));
    try {
      await nav('#accounts');
      await click('[data-testid=add-account]');
      await click('[data-testid=add-tool-claude]');
      await click('[data-testid=kind-server]');
      await type('[data-testid=add-server]', `http://127.0.0.1:${own.address().port}`);
      await page.keyboard.press('Tab');
      await hasText('[data-testid=add-answer]', 'with 1 model. No key needed.');
      await type('[data-testid=add-model]', 'qwen-e2e');
      await type('[data-testid=add-name]', 'own-server');
      await shot('02d-add-account-server');
      await click('[data-testid=add-create]');
      await hasText('[data-testid=login-status]', 'qwen-e2e answered in');
      await click('[data-testid=login-done]');
      await hasText('[data-testid=row-own-server]', '127.0.0.1');
      assert.ok(asked.includes('POST /v1/chat/completions no key'), 'tested as the router asks it: ' + asked);
      const p = list().profiles.find((x) => x.name === 'own-server'), r = list().routes.find((x) => x.id === p.route), c = list().providers.find((x) => x.id === r.providers[0]);
      assert.deepEqual([p.kind, r.auto, c.no_key, c.models], ['routed', true, true, ['qwen-e2e']]);
      hrm('remove', 'own-server', '--delete-home');
      assert.ok(!list().routes.some((x) => x.id === p.route), 'its route goes with it');
      hrm('provider', 'remove', c.id);
    } finally { own.close(); }
    await nav('#home');
    await nav('#accounts');
  });

  // ---------- Accounts and the page of one account, as the 1.10 drawing (docs/project-review-2026-11/mockups/a-accounts.html) ----------
  /** While fn runs, the state the window reads is changed first by `change` (a function body over `st`, run in the window). */
  const withState = async (change, fn) => {
    await exec(`const t = window.__TAURI__, change = new Function('st', arguments[0]); window.__core = t.core;
      t.core = { ...t.core, invoke: (cmd, a, o) => window.__core.invoke(cmd, a, o).then((r) => { if (a && a.op === 'state') change(r); return r; }) };`, [change]);
    try { await fn(); } finally { await exec('window.__TAURI__.core = window.__core'); }
  };
  /** Open Accounts again from another page, so it is drawn from a fresh read. */
  const reopenAccounts = async () => { await nav('#home'); await drawn('Today'); await nav('#accounts'); await drawn('accounts'); await $('[data-testid=accounts-table] .acct-row'); };
  /** What the rows measure: each one's height, the lines of every piece of text in it, and whether a column runs into the next. */
  const rowFacts = () => exec(`const z = document.documentElement.currentCSSZoom || 1, out = { heights: [], wrapped: [], overlap: [] };
    for (const row of document.querySelectorAll('.acct-row')) {
      // (a column the list's width drops, like the sparkline at 1280, is not measured)
      const box = row.getBoundingClientRect(), kids = [...row.children].filter((k) => k.getClientRects().length);
      out.heights.push(Math.round(box.height / z));
      for (const el of row.querySelectorAll('*')) {
        if (el.matches('.state .v')) continue; // what to expect is a sentence: it may take two lines
        // (the lines of its own text: an icon beside the words, as in a state's tag, is not a second line)
        const texts = [...el.childNodes].filter((n) => n.nodeType === 3 && n.textContent.trim());
        if (!texts.length) continue;
        const tops = texts.flatMap((n) => { const r = document.createRange(); r.selectNodeContents(n); return [...r.getClientRects()].map((x) => Math.round(x.top)); });
        if (new Set(tops).size > 1) out.wrapped.push(row.dataset.name + ': ' + el.textContent.trim());
      }
      kids.forEach((k, i) => { const r = k.getBoundingClientRect(), next = kids[i + 1] ? kids[i + 1].getBoundingClientRect().left : box.right; if (r.right > next + 0.5 || k.scrollHeight > box.height) out.overlap.push(row.dataset.name + ': column ' + (i + 1)); });
    }
    return out;`);

  await test('accounts: a row is 50 px at least and only its sentence may take two lines; three limits in their columns as block meters, a long name cut with its whole name in the title, the rest behind +N', async () => {
    await reopenAccounts();
    const d = await rowFacts();
    assert.ok(d.heights.length >= 6, 'the rows were measured: ' + d.heights.length);
    assert.ok(d.heights.every((h) => h >= 50 && h <= 74), 'every row is 50 px at least, and no taller than a sentence of two lines makes it: ' + d.heights);
    assert.deepEqual(d.wrapped, [], 'no text in a row wraps but what to expect');
    assert.deepEqual(d.overlap, [], 'no column runs into the next');
    // the columns are named once, over the rows, and each row's cells start where the names do
    const cols = await exec(`const x = (e) => Math.round(e.getBoundingClientRect().left), head = [...document.querySelector('[data-testid=acct-cols]').children];
      return { names: head.map((h) => h.textContent.replace(/\\s+/g, ' ').trim()), same: [...document.querySelectorAll('.acct-row')].every((r) => [...r.children].slice(0, 3).every((c, i) => Math.abs(x(c) - x(head[i])) <= 1)) };`); // (the fourth name is for a screen reader only: the buttons need none on screen)
    assert.deepEqual(cols.names, ['Account', 'Limits, % left: week, model, 5 h', 'Week resets', 'What to expect', 'Action. By toolSoonest'], 'the columns, named once (the last holds the order, and a name for a screen reader)');
    assert.ok(cols.same, 'every row keeps the columns of the head');
    // an account with five windows, one of them with a long name and one used up, and a long plan name
    const soon = Date.now() + 3 * 3600e3;
    await withState(`const p = st.profiles.find((x) => x.name === 'work-max'), t = (id, label, used) => ({ id, label, used, resets_at: ${soon} });
      p.quota = { fetched_at: Date.now(), tiers: [t('session', '5-hour session', 36), t('week', 'Week', 59), t('week:claude and gpt models', 'Week · Claude and GPT models', 65), t('week:sonnet', 'Week · Sonnet', 100), t('week:opus', 'Week · Opus', 12)] };
      p.identity.plan = 'Enterprise premium seat with a very long plan name';`, async () => {
      await reopenAccounts();
      const row = '[data-testid=row-work-max]';
      const w = await exec(`const row = document.querySelector(arguments[0]), lims = [...row.querySelectorAll('.lim[data-win]')], cut = (e) => e.scrollWidth > e.clientWidth, plan = row.querySelector('[data-testid=plan-work-max]');
        return { labels: lims.map((l) => l.querySelector('.m-l').textContent), cut: lims.map((l) => cut(l.querySelector('.m-l'))), titles: lims.map((l) => l.title.split(',')[0]), wins: lims.map((l) => l.dataset.win),
          says: lims.map((l) => l.querySelector('.m-v').textContent), states: lims.map((l) => l.querySelector('.meter').dataset.state), cells: lims.map((l) => l.querySelectorAll('.blocks i').length), aria: lims.map((l) => l.querySelector('.meter').getAttribute('aria-label')),
          left: lims.map((l) => Math.round(l.getBoundingClientRect().left)), week: lims[0].title,
          more: row.querySelector('.lim-more').textContent, moreTitle: row.querySelector('.lim-more').title, plan: [cut(plan), plan.title],
          tag: row.querySelector('[data-testid=tag-work-max]').textContent.trim(), expect: row.querySelector('[data-testid=expect-work-max]').textContent, group: document.querySelector('[data-testid=group-claude] .tool-group-header .sum').textContent,
          fits: row.querySelector('.lims').getBoundingClientRect().right <= row.querySelector('.state').getBoundingClientRect().left };`, [row]);
      assert.deepEqual(w.labels, ['Week', 'Claude and GPT models', '5 h'], 'three limits, by their names: week, model, 5-hour');
      assert.deepEqual(w.wins, ['week', 'model', '5h'], 'each in its own column: the week, a model, the 5-hour window');
      assert.deepEqual(w.cut, [false, true, false], 'the long name is cut with an ellipsis');
      assert.deepEqual(w.titles, ['Week: 41% left (59% used)', 'Week · Claude and GPT models: 35% left (65% used)', '5-hour session: 64% left (36% used)'], 'each meter says the whole of it in its title');
      // a meter: ten cells, the number in words, and its state as a pattern of its own that a screen reader hears too
      assert.deepEqual(w.says, ['41% left', '35% left', '64% left'], 'what is left, in words');
      assert.deepEqual(w.cells, [10, 10, 10], 'ten cells each');
      assert.deepEqual(w.states, ['low', 'low', 'room'], 'under half left is "running low": striped cells, not only another colour');
      assert.deepEqual(w.aria, ['Week, 41% left, running low', 'Claude and GPT models, 35% left, running low', '5 h, 64% left'], 'and the meter says its state to a screen reader');
      assert.ok(/resets .+ \(in (3 h|2 h 59 m)\)$/.test(w.week), 'the reset, with the time left, is in the meter\'s title: ' + w.week);
      assert.equal(w.more, '+2', 'the other two go behind +2');
      assert.ok(w.moreTitle.includes('Week · Sonnet: 0% left (100% used)') && w.moreTitle.includes('Week · Opus: 88% left'), 'and are named in its title: ' + w.moreTitle);
      assert.deepEqual([w.plan[0], w.plan[1].startsWith('Enterprise premium seat with a very long plan name')], [true, true], 'a long plan name is cut too, whole in its title');
      assert.ok(w.fits, 'the limits stay inside their column');
      // a model's own limit used up does not stop the account: the word says which model, the sentence when it is back
      assert.equal(w.tag, 'Sonnet used up', 'the state names the model that is used up');
      assert.ok(/^Sonnet is back today \d\d:\d\d; the other models have room$/.test(w.expect), 'and when it is back: ' + w.expect);
      assert.ok(/Next reset in (3 h|2 h 59 m)/.test(w.group), 'the tool\'s band says its next reset: ' + w.group);
      // every limit is in the same column on every row: the weeks line up, and so do the 5-hour windows
      const lined = await exec(`const xs = (k) => [...new Set([...document.querySelectorAll('.acct-row .lim[data-win="' + k + '"]')].map((l) => Math.round(l.getBoundingClientRect().left)))]; return [xs('week').length, xs('5h').length];`);
      assert.deepEqual(lined, [1, 1], 'weeks under weeks, 5-hour windows under 5-hour windows');
      const e = await rowFacts();
      assert.deepEqual([e.heights.every((h) => h >= 50 && h <= 74), e.wrapped, e.overlap], [true, [], []], 'the rows keep their height, and nothing wraps or overlaps: ' + JSON.stringify(e));
      await shot('04b-accounts-long-labels');
      // every row says what to expect, in words; a narrower and a wider window keep the columns apart
      const expects = await exec("return [...document.querySelectorAll('.acct-row')].map((r) => [r.querySelector('.state .pill').textContent.trim(), r.querySelector('.state .v').textContent.trim(), !!r.querySelector('.state .pill svg')])");
      assert.ok(expects.length >= 6 && expects.every(([tag, says, ico]) => tag && says && ico), 'a state word with its icon and a sentence on every row: ' + JSON.stringify(expects));
      // (the Daybook rail is narrow, so the page is the wide one from about 1190 px up: the narrow page is measured at 1100)
      await page.setViewportSize({ width: 1100, height: 720 });
      try {
        const nf = await rowFacts();
        assert.deepEqual([nf.heights.every((h) => h >= 50 && h <= 74), nf.wrapped, nf.overlap], [true, [], []], 'at 1100: the rows keep their height, and nothing wraps or overlaps: ' + JSON.stringify(nf));
        assert.ok(await exec("const s = document.getElementById('sheet'); return s.scrollWidth <= s.clientWidth && document.documentElement.scrollWidth <= innerWidth"), 'at 1100 by 720: no sideways scroll');
        await shot('04e-accounts-1100');
        await exec("document.documentElement.dataset.theme = 'dark'");
        await shot('04f-accounts-1100-dark');
        await exec("document.documentElement.dataset.theme = 'light'");
        await page.setViewportSize({ width: 1700, height: 800 });
        const f = await rowFacts();
        assert.deepEqual([f.heights.every((h) => h >= 50 && h <= 74), f.wrapped, f.overlap], [true, [], []], 'wide: the rows keep their height, and nothing wraps or overlaps');
        await shot('04c-accounts-week-reset');
      } finally { await page.setViewportSize({ width: 1280, height: 800 }); }
    });
    // the marks of a meter that has nothing to count: used up is outlined cells and says so, not read is hatched, pay per use is a dashed rail
    await withState(`const p = st.profiles.find((x) => x.name === 'codex-main'); p.quota = { fetched_at: Date.now(), tiers: [{ id: 'week', label: 'Week', used: 100, resets_at: Date.now() + 5 * 3600e3 }] };`, async () => {
      await reopenAccounts();
      const o = await exec(`const r = document.querySelector('[data-testid=row-codex-main]'), m = r.querySelector('.lim .meter'), b = document.querySelector('[data-testid=start-codex-main]');
        return { state: m.dataset.state, aria: m.getAttribute('aria-label'), on: m.querySelectorAll('.blocks i.on').length, out: m.querySelector('.blocks').classList.contains('out'), says: m.querySelector('.m-v').textContent,
          tag: r.querySelector('.state .pill').textContent.trim(), expect: r.querySelector('.state .v').textContent, off: r.classList.contains('is-off'), start: [b.disabled, b.title], status: document.querySelector('[data-testid=page-status]').textContent,
          paid: [...document.querySelectorAll('.acct-row .a-wide .rail-line.paid')].map((x) => x.closest('.acct-row').querySelector('.state .pill').textContent.trim()), unread: [...document.querySelectorAll('.acct-row .a-wide .blocks.unread')].map((x) => x.closest('.acct-row').querySelector('.state .pill').textContent.trim()) };`);
      assert.deepEqual([o.state, o.out, o.on, o.says, o.aria], ['out', true, 0, '0% left', 'Week, 0% left, used up'], 'used up: ten outlined cells, none filled, and the words');
      assert.deepEqual([o.tag, o.off], ['Used up', true], 'the state says Used up, and the row steps back');
      assert.ok(/^Back today \d\d:\d\d$/.test(o.expect), 'what to expect: when it is back: ' + o.expect);
      // a used-up limit does not disable Start on Accounts (it never did before the redesign): Start and the menu's
      // Start in a folder… agree, Start says the limit, and it is not the one offered in the tonal form
      assert.ok(!o.start[0] && o.start[1].startsWith('Week used up. Back today ') && o.start[1].includes('It still starts'), 'Start works, as Start in a folder… does, and says the limit: ' + o.start);
      assert.equal(await exec("return document.querySelector('[data-testid=start-codex-main]').classList.contains('tonal')"), false, 'a used-up account is not offered in the tonal form');
      assert.ok(/1 used up/.test(o.status), 'the status sentence counts it: ' + o.status);
      assert.ok(o.paid.length >= 1 && o.paid.every((t) => t === 'Pay per use'), 'pay per use: a dashed rail and the words: ' + o.paid);
      assert.ok(o.unread.length >= 1 && o.unread.every((t) => /Not logged in|Login expired|Not read/.test(t)), 'not read: hatched cells and the words: ' + o.unread);
      // the way around a limit that only looks used up: Start in a folder… is in the row's menu
      await click('[data-testid=menu-codex-main]');
      await $('[data-testid=am-folder]');
      await page.keyboard.press('Escape');
    });
    // on pace to run out before its reset (the forecast is limits_extra's): the sentence says when, and how long before the reset (an estimate, so ≈)
    await exec(`const t = window.__TAURI__; window.__core2 = t.core;
      t.core = { ...t.core, invoke: (cmd, a, o) => window.__core2.invoke(cmd, a, o).then((r) => { const now = Date.now();
        if (a && a.op === 'state') r.profiles.find((x) => x.name === 'codex-main').quota = { fetched_at: now, tiers: [{ id: 'week', label: 'Week', used: 80, resets_at: now + 5 * 86400e3 }] };
        if (a && a.op === 'limits_extra') r.forecast = { ...(r.forecast || {}), 'codex-main|week': { runs_out: now + 86400e3, at_reset: 100 } };
        return r; }) };`);
    try {
      await reopenAccounts();
      const o = await exec("const r = document.querySelector('[data-testid=row-codex-main]'); return [r.querySelector('.state .pill').textContent.trim(), r.querySelector('.state .v').textContent, r.querySelector('.lim .meter').dataset.state]");
      assert.deepEqual([o[0], o[2]], ['Running out', 'low'], 'the state says Running out, over a striped meter');
      assert.ok(/^≈ On pace to run out .+, 4 d( 0 h)? before its reset$/.test(o[1]), 'on pace to run out, and how long before the reset: ' + o[1]);
    } finally { await exec('window.__TAURI__.core = window.__core2'); }
    await reopenAccounts();
    // every control of the page is at least 28 px tall (a choice of a segmented control is 24 px inside its 30 px frame, as drawn)
    const low = await exec(`return [...document.querySelectorAll('#sheet button, #sheet a[href], #sheet input, #sheet select')].filter((e) => !e.closest('.seg') && e.getBoundingClientRect().height < 28).map((e) => (e.dataset.testid || e.className) + ' ' + e.getBoundingClientRect().height)
      .concat([...document.querySelectorAll('#sheet .seg')].filter((e) => e.getBoundingClientRect().height < 28).map((e) => 'seg ' + e.getBoundingClientRect().height))`);
    assert.deepEqual(low, [], 'controls under 28 px');
    // the VektraGrid look, light and dark: the rows hold there too (shots for review; the Harness light look is put back)
    try {
      for (const theme of ['light', 'dark']) {
        await exec("document.documentElement.dataset.brand = 'vg'; document.documentElement.dataset.theme = arguments[0]", [theme]);
        await sleep(300);
        const v = await rowFacts();
        assert.deepEqual([v.heights.every((h) => h >= 50 && h <= 74), v.wrapped, v.overlap], [true, [], []], 'VektraGrid ' + theme + ': the rows hold, nothing wrapped but the sentence');
        await shot('04d-accounts-vektragrid-' + theme);
      }
    } finally { await exec("document.documentElement.dataset.brand = 'hm'; document.documentElement.dataset.theme = 'light'"); }
  });

  await test('accounts: one button per row for its state (Start, or Log in with its key, in the tonal form), and the ⋯ menu holds every other action, each of which works', async () => {
    hrm('add', 'side-route', '--route', 'cheap');
    await reopenAccounts();
    // the one button: Start for an account that can start, Log in for one that is logged out (the sandbox's claude-main has no login)
    const acts = await exec(`return Object.fromEntries([...document.querySelectorAll('.acct-row')].map((r) => [r.dataset.name, [...r.querySelectorAll('.acts button')].map((b) => b.textContent.trim() || '⋯').join(' ')]))`);
    assert.equal(acts['claude-main'], 'Log in ⋯', 'a logged-out account: Log in');
    for (const n of ['work-max', 'team-ci', 'codex-main', 'codex-personal', 'side-route']) assert.equal(acts[n], 'Start ⋯', n + ': Start');
    await page.mouse.move(640, 5); // no hover colour on what is measured
    const look = await exec(`const cs = (s) => getComputedStyle(document.querySelector(s)), l = cs('[data-testid=login-claude-main]'), s = cs('[data-testid=start-work-max]');
      return { login: [l.backgroundColor, l.color], start: [s.backgroundColor, s.color], key: !!document.querySelector('[data-testid=login-claude-main] svg'), size: [l.height, s.height, l.width === s.width], title: document.querySelector('[data-testid=login-claude-main]').title };`);
    assert.deepEqual(look.login, ['rgb(229, 225, 250)', 'rgb(58, 44, 163)'], 'Log in is the tonal button: ' + look.login);
    assert.ok(look.key, 'with a key before its words');
    assert.notDeepEqual(look.login, look.start, 'so it does not read as Start');
    assert.deepEqual(look.size, ['36px', '36px', true], 'both 36 px tall and as wide as each other');
    assert.ok(look.title.startsWith('Not logged in yet'), 'and its title says why: ' + look.title);
    // an account whose login has expired gets Log in too
    await withState("st.profiles.find((x) => x.name === 'codex-personal').identity.needs_login = true;", async () => {
      await reopenAccounts();
      await hasText('[data-testid=login-codex-personal]', 'Log in');
      assert.ok((await exec("return document.querySelector('[data-testid=login-codex-personal]').title")).startsWith('Its login has expired'), 'an expired login says so');
      await hasText('[data-testid=tag-codex-personal]', 'Login expired');
      await hasText('[data-testid=expect-codex-personal]', 'Log in again to read its limits');
      await hasText('[data-testid=row-codex-personal] .lims', 'Not read since the login expired');
      assert.ok(!(await exec("return !!document.querySelector('[data-testid=start-codex-personal]')")), 'and no Start beside it');
    });
    await reopenAccounts();
    // Log in opens the sign-in
    await click('[data-testid=login-claude-main]');
    await $('[data-testid=login-code]');
    await click('.dlg .dh [data-act=dialog-close]');

    // the ⋯ menu, per kind of account: every other action, Remove… last and in the danger colour
    const menu = async (name) => { await click(`[data-testid="menu-${name}"]`); await $('.menu.acct-menu'); return exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent.trim())"); };
    const pick = async (name, label) => { await menu(name); await page.click(`.menu button:text-is("${label}")`); };
    assert.deepEqual(await menu('work-max'), ['Start in a folder…', 'Refresh limits', 'Rename', 'Edit', 'Open folder', 'Log in again', 'Sync from the main profile', 'Remove…'], 'a Claude subscription');
    const m = await exec(`const m = document.querySelector('.menu'), b = document.querySelector('[data-testid=menu-work-max]'), mr = m.getBoundingClientRect(), br = b.getBoundingClientRect(), last = m.querySelector('button:last-child');
      return { right: Math.round(mr.right - br.right), below: Math.round(mr.top - br.bottom), items: [...new Set([...m.querySelectorAll('button')].map((x) => Math.round(x.getBoundingClientRect().height)))], font: getComputedStyle(last).fontSize,
        danger: [last.classList.contains('danger'), getComputedStyle(last).color], line: getComputedStyle(last, '::before').borderTopWidth, open: b.getAttribute('aria-expanded') };`);
    assert.deepEqual([m.right, m.below, m.items, m.font], [0, 4, [36], '13.5px'], 'under its button, right edges together; 36 px items in 13.5 px: ' + JSON.stringify(m));
    assert.deepEqual([m.danger, m.line, m.open], [[true, 'rgb(161, 39, 31)'], '1px', 'true'], 'Remove… in the danger colour after a line; the button says the menu is open');
    await page.keyboard.press('Escape');
    assert.deepEqual(await menu('codex-main'), ['Start in a folder…', 'Refresh limits', 'Rename', 'Edit', 'Open folder', 'Log in again', 'Hide main profile…'], 'a main profile is hidden, not removed');
    await shot('04c-accounts-menu');
    await page.keyboard.press('Escape');
    assert.deepEqual(await menu('claude-main'), ['Start in a folder…', 'Rename', 'Edit', 'Open folder', 'Hide main profile…'], 'logged out: no limits to refresh, and Log in is the row\'s button');
    await page.keyboard.press('Escape');
    assert.deepEqual(await menu('team-ci'), ['Start in a folder…', 'Rename', 'Edit', 'Open folder', 'Sync from the main profile', 'Remove…'], 'an API key: no limits to refresh, no login');
    await page.keyboard.press('Escape');
    assert.deepEqual(await menu('side-route'), ['Start in a folder…', 'Rename', 'Edit', 'Open folder', 'Daily spend cap…', 'Sync from the main profile', 'Remove…'], 'a routed account: its spending cap');
    await page.keyboard.press('Escape');

    // each one works
    await pick('codex-personal', 'Start in a folder…');
    await hasText('.modal-head', 'Start codex-personal in a folder');
    await click('.dlg .dh [data-act=dialog-close]');
    await pick('codex-main', 'Refresh limits');
    await waitFor(async () => /new record|up to date/.test(await exec("return document.getElementById('toast')?.textContent || ''")), 'Refresh limits reported');
    await pick('side-route', 'Rename');
    await type('[data-testid=fd-in]', 'Side route');
    await click('[data-testid=fd-ok]');
    await hasText('[data-testid=row-side-route] .who', 'Side route');
    assert.equal(JSON.parse(hrm('list', '--json')).find((x) => x.name === 'side-route').label, 'Side route', 'renamed, the id stays');
    await pick('side-route', 'Daily spend cap…');
    await type('[data-testid=fd-in]', '3');
    await page.press('[data-testid=fd-in]', 'Enter');
    await hasText('[data-testid=row-side-route] .lims', '$3.00 daily cap');
    assert.equal(JSON.parse(fs.readFileSync(path.join(data, 'profiles.json'), 'utf8')).profiles.find((x) => x.name === 'side-route').daily_cap_usd, 3, 'the cap saved');
    await pick('side-route', 'Edit');
    await waitFor(async () => (await exec('return location.hash')) === '#account?name=side-route&tab=settings', 'Edit opens its settings');
    await $('[data-testid=rename-input]');
    await reopenAccounts();
    // (Open folder would open a file manager window: the call is caught here instead)
    await exec(`const t = window.__TAURI__; window.__core = t.core; window.__opened = [];
      t.core = { ...t.core, invoke: (cmd, a, o) => (a && a.op === 'open_folder' ? (window.__opened.push(a.args.path), Promise.resolve(true)) : window.__core.invoke(cmd, a, o)) };`);
    try {
      await pick('team-ci', 'Open folder');
      await waitFor(async () => (await exec('return window.__opened.length')) === 1, 'Open folder asked for the folder');
      assert.equal(await exec('return window.__opened[0]'), JSON.parse(hrm('show', 'team-ci', '--json')).home, 'the account\'s own folder');
    } finally { await exec('window.__TAURI__.core = window.__core'); }
    const logins = () => readLines(termLog).filter((t) => JSON.stringify(t.args) === JSON.stringify(['login', 'codex-personal'])).length, before = logins();
    await pick('codex-personal', 'Log in again');
    await $('[data-testid=login-status]');
    await waitFor(() => logins() === before + 1, 'Log in again opened the sign-in terminal');
    // the window that could not sign in says why, and the dialog stops waiting
    assert.throws(() => execFileSync(path.join(appDir, 'hrm.exe'), ['login', 'codex-personal'], { env: { ...env, HRM_BIN_CODEX: path.join(bin, 'gone.exe') }, stdio: 'pipe' }));
    await hasText('[data-testid=login-status]', 'gone.exe');
    await click('[data-testid=login-again]');
    await waitFor(() => logins() === before + 2, 'Try again opened it again');
    // the same account signed in again changes nothing in the login: the dialog still ends
    hrm('login', 'codex-personal');
    await hasText('[data-testid=login-status]', 'Signed in as alex@example.com');
    await click('[data-testid=login-done]');
    await reopenAccounts();
    await pick('work-max', 'Sync from the main profile');
    await hasText('#toast', 'Accounts are in step');
    await pick('side-route', 'Remove…');
    await hasText('.modal-head', 'Remove Side route');
    await click('[data-testid=remove-confirm]');
    await waitFor(async () => !(await exec("return !!document.querySelector('[data-testid=row-side-route]')")), 'removed');
    assert.ok(!JSON.parse(hrm('list', '--json')).some((x) => x.name === 'side-route'), 'gone from the list of accounts');
    // a double click on the row itself (not on a button) still opens the account's page (a click selects it for the pane)
    await dbl('[data-testid=row-team-ci] .badge');
    await waitFor(async () => (await exec('return location.hash')) === '#account?name=team-ci', 'the row opens its account');
  });

  await test('account page: a logged-out account has Log in as its one tonal action and Start disabled with the reason; a Limits card with nothing read holds the reason and the fix; the head\'s actions stay on one line', async () => {
    const head = () => exec(`const q = (s) => document.querySelector(s), acts = [...document.querySelectorAll('.page-head .actions > *')], start = q('[data-testid=detail-start]'), body = q('.page-body').getBoundingClientRect();
      return { primary: [...document.querySelectorAll('.page-head .btn.tonal')].map((b) => b.textContent.trim()), solid: document.querySelectorAll('.page-head .btn.primary').length, state: q('[data-testid=detail-state]').textContent.trim(), buttons: acts.map((b) => b.textContent.trim() || b.getAttribute('aria-label')), start: [start.disabled, start.title],
        tops: [...new Set(acts.map((b) => Math.round(b.getBoundingClientRect().top)))].length, inside: acts.at(-1).getBoundingClientRect().right <= body.right - 13, name: Math.round(q('.page-head h1').getBoundingClientRect().height) };`);
    const limits = () => exec(`const c = document.querySelector('[data-testid=limits-card]'), cols = c.parentElement, fix = c.querySelector('[data-testid=limits-fix]'), w = cols.getBoundingClientRect().width;
      return { text: c.innerText.replace(/\\s+/g, ' ').trim(), fix: fix ? fix.textContent.trim() : null, bars: c.querySelectorAll('.account-limit').length, solo: cols.classList.contains('solo'),
        widths: [...cols.children].map((k) => Math.round((k.getBoundingClientRect().width / w) * 100)), height: Math.round(c.getBoundingClientRect().height) };`);
    // logged out (the sandbox's claude-main has no login)
    await nav('#account?name=claude-main');
    await drawn('the account');
    await $('[data-testid=detail-login]');
    let h = await head();
    assert.deepEqual([h.primary, h.solid], [['Log in'], 0], 'the one tonal button is the action that works: Log in (the window\'s one primary is New session)');
    assert.deepEqual(h.buttons, ['Start in a folder…', 'Start', 'Log in', 'More actions'], 'Start stays, as a secondary');
    assert.equal(h.state, 'Not logged in', 'its state, in the roster\'s word');
    assert.deepEqual(h.start, [true, 'Not logged in: log in first'], 'disabled, with the reason in its title');
    assert.deepEqual([h.tops, h.inside, h.name], [1, true, 30], 'the actions on one line, inside the page; the name on one line');
    let l = await limits();
    assert.ok(l.text.startsWith('Limits — Not read: this account is not logged in.'), 'the Limits card says why nothing is read: ' + l.text);
    assert.equal(l.fix, 'Log in', 'and holds the action that fixes it');
    assert.deepEqual([l.solo, l.widths, l.bars], [true, [100, 100], 0], 'one line across the page, the login card under it: no half of the row is empty');
    assert.ok(l.height <= 76, 'the card is as tall as its one line (a 36 px line in a panel padded 18): ' + l.height);
    await shot('05c-account-logged-out');
    try {
      await exec("document.documentElement.dataset.brand = 'vg'; document.documentElement.dataset.theme = 'dark'");
      await sleep(300);
      await shot('05d-account-vektragrid-dark');
    } finally { await exec("document.documentElement.dataset.brand = 'hm'; document.documentElement.dataset.theme = 'light'"); }
    // every tab of the page: no text under 12 px, and every control at least 28 px tall (the back line is the shared head's)
    for (const tab of ['overview', 'sessions', 'projects', 'settings']) {
      await click(`[data-testid=tab-${tab}]`);
      await drawn('the ' + tab + ' tab');
      const t = await exec(`const small = [], low = [];
        for (const el of document.querySelectorAll('#sheet *')) {
          const r = el.getBoundingClientRect();
          if (!r.width || !r.height) continue;
          if ([...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) && parseFloat(getComputedStyle(el).fontSize) < 12) small.push(getComputedStyle(el).fontSize + ' ' + el.className + ' ' + el.textContent.trim().slice(0, 24));
          if (el.matches('button, a[href], input, select') && !el.matches('.back-chip') && r.height < 28) low.push(Math.round(r.height) + 'px ' + (el.dataset.testid || el.className) + ' ' + el.textContent.trim().slice(0, 24));
        }
        return { small, low };`);
      assert.deepEqual(t, { small: [], low: [] }, tab + ': text under 12 px, controls under 28 px');
    }
    await click('[data-testid=tab-overview]');
    await drawn('the overview tab');
    assert.equal(await exec("return document.querySelector('[data-testid=limits-fix]').dataset.act"), 'login', 'the card\'s Log in is the same action');
    await click('[data-testid=detail-login]');
    await $('[data-testid=login-code]');
    await click('.dlg .dh [data-act=dialog-close]');
    // logged in, limits read: Start is the primary, the limits beside the login card
    await nav('#account?name=work-max');
    await drawn('the account');
    await $('[data-testid=limits-card] .account-limit');
    h = await head();
    assert.deepEqual([h.primary, h.buttons, h.start[0]], [['Start work-max'], ['Start in a folder…', 'Start work-max', 'More actions'], false], 'Start <name> is the tonal action of an account that can start');
    assert.ok(/^(Has room|Running low|Running out|\w+ used up)$/.test(h.state), 'its state, in the roster\'s word: ' + h.state);
    // its limits are the roster's block meters: ten cells each, what is left in words, and when it resets
    const lm = await exec("return [...document.querySelectorAll('[data-testid=limits-card] .account-limit')].map((e) => [e.querySelectorAll('.blocks i').length, /\\d+% left|Used up/.test(e.querySelector('.m-v').textContent), !!e.querySelector('.when').textContent.trim(), !!e.querySelector('.meter').getAttribute('aria-label')])");
    assert.ok(lm.length >= 2 && lm.every((x) => x[0] === 10 && x[1] && x[2] && x[3]), 'each limit: ten cells, the number in words, its reset: ' + JSON.stringify(lm));
    assert.deepEqual([h.tops, h.inside], [1, true], 'on one line');
    l = await limits();
    assert.ok(!l.solo && l.bars >= 2 && l.fix === null, 'its limits as meters, beside the login card');
    await shot('05f-account-limits');
    await exec("document.documentElement.dataset.theme = 'dark'");
    await shot('05g-account-limits-dark');
    await exec("document.documentElement.dataset.theme = 'light'");
    // logged in, nothing read yet: Refresh limits fixes it
    await nav('#account?name=codex-personal');
    await drawn('the account');
    await $('[data-testid=limits-fix]');
    l = await limits();
    assert.ok(l.text.startsWith('Limits — Not read yet') && l.fix === 'Refresh limits' && l.solo, 'not read yet: Refresh limits: ' + l.text);
    await click('[data-testid=limits-fix]');
    await waitFor(async () => /new record|up to date/.test(await exec("return document.getElementById('toast')?.textContent || ''")), 'Refresh limits reported');
    // an API key has no limits, and nothing to fix
    await nav('#account?name=team-ci');
    await drawn('the account');
    await $('[data-testid=limits-card]');
    l = await limits();
    assert.ok(l.text.includes('billed per token') && l.fix === null && l.solo, 'an API key: the plain fact: ' + l.text);
    // a long account name does not push the actions onto a second line
    await exec(`const t = window.__TAURI__; window.__core = t.core;
      t.core = { ...t.core, invoke: (cmd, a, o) => window.__core.invoke(cmd, a, o).then((r) => { if (a && a.op === 'detail') r.view.label = 'An account with a very long name that would not fit beside its buttons'; return r; }) };`);
    try {
      await nav('#account?name=work-max&tab=sessions');
      await drawn('the account');
      await hasText('[data-testid=detail-name]', 'An account with a very long name');
      h = await head();
      assert.deepEqual([h.tops, h.inside, h.name], [1, true, 30], 'a long name is cut, the actions stay on one line');
      assert.ok(await exec("const b = document.querySelector('[data-testid=detail-start]').getBoundingClientRect(); return b.width <= 260"), 'and so is the name on Start');
    } finally { await exec('window.__TAURI__.core = window.__core'); }
  });

  await test('add account: nothing in the dialog is under 12 px, and every control is at least 28 px tall', async () => {
    await nav('#accounts');
    await click('[data-testid=add-account]');
    await click('[data-testid=add-tool-claude]');
    for (const kind of ['plan', 'key', 'server']) {
      await click(`[data-testid=kind-${kind}]`);
      await $(`.aa-how.on > [data-testid=kind-${kind}]`);
      const d = await exec(`const card = document.querySelector('.modal-card'), small = [], low = []; let read = 0;
        for (const el of card.querySelectorAll('*')) {
          const r = el.getBoundingClientRect();
          if (!r.width || !r.height) continue;
          if ([...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) || el.matches('input, select')) { read++; const fs = parseFloat(getComputedStyle(el).fontSize); if (fs < 12) small.push(fs + 'px ' + el.className + ' ' + el.textContent.trim().slice(0, 24)); }
          if (el.matches('button, input, select') && r.height < 28) low.push(Math.round(r.height) + 'px ' + (el.dataset.testid || el.className || el.id));
        }
        return { small, low, read, title: getComputedStyle(card.querySelector('.modal-head h2')).fontSize, field: getComputedStyle(card.querySelector('#ad-name')).fontSize };`);
      assert.ok(d.read > 12, kind + ': the dialog was measured');
      assert.deepEqual(d.small, [], kind + ': text under 12 px');
      assert.deepEqual(d.low, [], kind + ': controls under 28 px');
      assert.deepEqual([d.title, d.field], ['19px', '13.5px'], kind + ': the title and the fields of every other dialog: ' + [d.title, d.field]);
    }
    await click('.dlg .dh [data-act=dialog-close]');
  });

  // ---------- 1.11: the detail pane on Sessions and Accounts, and the groundwork in the same files ----------
  /** Run fn while the window's backend calls are recorded (`ops()` empties the record: "op", or "op:name" for a call
   * about one account or session). `change(op, a, r)` may alter an answer, `fake(op, a)` may give one without asking. */
  const withOps = async (fn, change = '', fake = '') => {
    await exec(`const t = window.__TAURI__, change = new Function('op', 'a', 'r', arguments[0] || ''), fake = new Function('op', 'a', arguments[1] || ''); window.__core = t.core; window.__ops = [];
      t.core = { ...t.core, invoke: (cmd, a, o) => { if (!a || !a.op) return window.__core.invoke(cmd, a, o);
        const args = a.args || {}; window.__ops.push(a.op + (args.name || args.id ? ':' + (args.name || args.id) : ''));
        const f = fake(a.op, args); if (f !== undefined) return Promise.resolve(f);
        return window.__core.invoke(cmd, a, o).then((r) => { change(a.op, args, r); return r; }); } };`, [change, fake]);
    try { return await fn(); } finally { await exec('window.__TAURI__.core = window.__core'); }
  };
  const ops = () => exec('return window.__ops.splice(0)');
  /** What a click asks the backend, by the end of the turn it is handled in: the reads of that click and of nothing
   * else (a background refresh draws in a turn of its own). */
  const asks = (css) => exec("return new Promise((done) => { window.__ops.length = 0; document.querySelector(arguments[0]).click(); setTimeout(() => done(window.__ops.slice()), 0); })", [css]);
  /** The pane and the list beside it, as measured. */
  const paneFacts = () => exec(`const q = (s) => document.querySelector(s), p = q('#pane'), sheet = q('#sheet'), body = q('#sheet > .page-body'), z = document.documentElement.currentCSSZoom || 1, at = document.activeElement.closest('[data-sel]');
    const box = (e) => e.getBoundingClientRect();
    return { hash: location.hash, pane: !!p, role: p && p.getAttribute('role'), label: p && p.getAttribute('aria-label'), width: p && Math.round(box(p).width / z), position: p && getComputedStyle(p).position,
      edges: p && [Math.round(box(sheet).right - box(p).right), Math.round(box(p).top - box(sheet).top), Math.round(box(sheet).bottom - box(p).bottom)],
      list: Math.round(box(body).width / z), sheet: Math.round(box(sheet).width / z), current: [...document.querySelectorAll('#sheet [data-sel][aria-current]')].map((r) => r.dataset.sel), focus: at ? at.dataset.sel : document.activeElement.id || document.activeElement.tagName,
      primaries: [...document.querySelectorAll('#sheet .btn.primary')].filter((b) => box(b).width).map((b) => (b.closest('#pane') ? 'pane:' : 'page:') + b.textContent.trim()),
      tonal: [...document.querySelectorAll('#sheet .btn.tonal')].filter((b) => box(b).width).map((b) => (b.closest('#pane') ? 'pane:' : 'page:') + b.textContent.trim()) };`);
  /** What the pane must measure on every page: no text under 12 px, no control under 28 px, nothing wider than the
   * pane, and nothing of it above its own top edge. */
  const paneRules = () => exec(`const p = document.getElementById('pane'), z = document.documentElement.currentCSSZoom || 1, small = [], low = [], above = [];
    for (const el of p.querySelectorAll('*')) {
      const r = el.getBoundingClientRect();
      if (!r.width || !r.height) continue;
      if ([...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) && parseFloat(getComputedStyle(el).fontSize) < 12) small.push(el.tagName + '.' + (el.className.baseVal ?? el.className) + ' ' + el.textContent.trim().slice(0, 20));
      if (el.matches('button, a[href], input, select') && Math.round(r.height / z) < 28) low.push((el.dataset.testid || el.className) + ' ' + r.height / z);
      if (r.top + p.scrollTop * z < p.getBoundingClientRect().top - 1) above.push(el.dataset.testid || el.className);
    }
    return { small, low, wide: p.scrollWidth > p.clientWidth, above };`);
  /** What a click on a row asks the backend, by the time the page has drawn the address with the selection in it. */
  const selectAsks = (css) => exec("return new Promise((done) => { window.__ops.length = 0; addEventListener('hashchange', () => setTimeout(() => done(window.__ops.slice()), 0), { once: true }); document.querySelector(arguments[0]).click(); })", [css]);
  const gone = (what) => waitFor(async () => !(await exec("return !!document.getElementById('pane')")), what);
  const hashIs = (h, what) => waitFor(async () => (await exec('return location.hash')) === h, what + ' (' + h + ')');
  const SES = 'claude-main/s-main-1', SES_HASH = '#sessions?sel=claude-main%2Fs-main-1';

  /** The inspector of Sessions (the page's pane, drawn inside the page) and the list beside it, as measured. */
  const inspFacts = () => exec(`const q = (s) => document.querySelector(s), p = q('#pane'), list = q('.a-list'), work = q('.a-work'), z = document.documentElement.currentCSSZoom || 1, at = document.activeElement.closest('[data-sel]');
    const box = (e) => e.getBoundingClientRect(), vis = (sel) => [...document.querySelectorAll(sel)].filter((b) => box(b).width).map((b) => (b.closest('#pane') ? 'pane:' : 'page:') + b.textContent.trim());
    return { hash: location.hash, pane: !!p, role: p && p.getAttribute('role'), label: p && p.getAttribute('aria-label'), width: p && Math.round(box(p).width / z), position: p && getComputedStyle(p).position,
      beside: !!p && Math.abs(box(p).top - box(list).top) <= 1 && Math.abs(box(p).bottom - box(list).bottom) <= 1 && box(p).left >= box(list).right && Math.abs(box(p).right - box(work).right) <= 1,
      list: Math.round(box(list).width / z), work: Math.round(box(work).width / z), current: [...document.querySelectorAll('#sheet [data-sel][aria-current]')].map((r) => r.dataset.sel), focus: at ? at.dataset.sel : document.activeElement.id || document.activeElement.tagName,
      primaries: vis('#sheet .btn.primary'), tonal: vis('#sheet .btn.tonal') };`);

  const shownIs = (id, what) => waitFor(async () => ((await inspFacts()).current[0] || '').endsWith('/' + id) && (await inspFacts()).pane, what || id + ' in the inspector');
  /** A row's own action (the inspector closed); with the inspector open the row is selected, and the inspector's one
   * action for its state is that action. */
  const rowAction = async (id, tid) => {
    if (await exec('return !!document.querySelector(arguments[0])', [`[data-testid="${tid}"]`])) return click(`[data-testid="${tid}"]`);
    await click(`[data-testid="read-${id}"]`);
    await shownIs(id);
    await click('#pane [data-testid=pane-primary]');
  };

  await test('inspector, sessions: with nothing chosen the first row is shown; a click selects a row, puts sel in the address and shows the session beside the drawn columns; the arrows move the selection; Back clears it; Esc closes the inspector and the rows carry their own action again; Enter, a double click and Open transcript open the full page', async () => {
    await exec("localStorage.removeItem('hm.pane.sessions')");
    await nav('#home');
    await nav('#sessions');
    await drawn('sessions');
    await $('[data-testid=session-s-main-1]');
    const rowOf = () => exec("const r = document.querySelector('[data-testid=session-s-main-1]'), w = (s) => { const e = r.querySelector(s); return !!e && e.getBoundingClientRect().width > 0; }; return { cells: r.children.length, act: w('.a-act [data-act=resume]'), where: w('.a-where'), mail: w('.a-acct small'), tokens: w(':scope > .num'), head: document.querySelector('.a-lh').children.length, pin: w('[data-act=project-pin]'), state: r.querySelector('.a-when').textContent.trim(), icon: w('.a-when svg'), tool: r.firstElementChild.matches('.a-tool') }");
    // nothing chosen: the inspector is there with the first row on screen, which is marked as the one shown; the address is the list's
    const first = await inspFacts();
    assert.ok(first.pane && first.hash === '#sessions' && first.current.length === 1, 'the first row is shown in the inspector, and the address says nothing of it: ' + JSON.stringify(first));
    assert.equal(first.current[0], await exec("return document.querySelector('.a-srow').dataset.sel"), 'it is the first row on screen');
    const before = await rowOf();
    assert.ok(!before.act && !before.where && !before.tokens && before.pin && before.tool && before.icon && /^Ended /.test(before.state), 'beside the inspector a row is the tool\'s mark, the title, the account, the state in words with its icon, and the pin of its project: ' + JSON.stringify(before));
    await withOps(async () => {
      assert.deepEqual(await selectAsks('[data-testid=read-s-main-1]'), first.current[0] === SES ? [] : ['transcript:s-main-1', 'session_stats:s-main-1'], 'selecting a row reads the session for the inspector, by the reads its page uses, and not the list again');
      await $('#pane');
      await hasText('[data-testid=pane-reply]', 'What changed');
    });
    const f = await inspFacts();
    assert.equal(f.hash, SES_HASH, 'the selection is in the address');
    assert.deepEqual([f.role, f.label, f.width, f.position], ['complementary', 'Longhorn backup target for staging', 332, 'static'], 'the inspector: a region named by the session, 332 px, beside the list');
    assert.ok(f.beside && Math.abs(f.list + 16 + 332 - f.work) <= 1, 'as tall as the list, at its right, the list in the rest: ' + JSON.stringify(f));
    assert.deepEqual([f.current, f.focus], [[SES], SES], 'the row is the current one, and the focus stays on it, in the list');
    assert.deepEqual([f.primaries, f.tonal], [[], ['pane:Resume']], 'the one filled button of the screen is New session in the top bar; the inspector has the one action for the state');
    assert.ok(await exec("const r = document.querySelector('[data-testid=session-s-main-1]'), t = r.querySelector('.a-title b'), s = getComputedStyle(t); return +s.fontWeight >= 700 && r.getAttribute('aria-current') === 'true'"), 'the selected row says so by more than a colour: its title is heavier, and it is the current one to a screen reader');
    // what the inspector says: the state, the account with its tool's icon, the facts, the four numbers, the last steps with their marks, the last reply, the failed step
    await hasText('[data-testid=pane-state]', 'Ended');
    await hasText('#pane .a-ihead', '1 failed');
    assert.ok(await exec("return !!document.querySelector('[data-testid=pane-account] img[src*=claude]') && !!document.querySelector('[data-testid=pane-state] svg')"), 'the tool\'s own icon by the account, and the state with its icon');
    const p = await exec(`const q = (s) => [...document.querySelectorAll(s)]; return { tiles: q('#pane .pane-tile').map((t) => t.innerText.replace(/\\s+/g, ' ').trim()), marks: q('#pane .pn-mark').map((m) => m.getAttribute('aria-label')), steps: document.querySelector('[data-testid=pane-steps]').innerText.replace(/\\s+/g, ' '),
      kv: document.querySelector('#pane .a-facts').innerText.replace(/\\s+/g, ' '), acts: q('#pane .pane-acts > *').map((b) => b.textContent.trim() || b.getAttribute('aria-label')), open: document.querySelector('[data-testid=pane-open]').getAttribute('href'),
      pin: document.querySelector('#pane [data-testid=pane-pin]').getAttribute('aria-label'), tags: !!document.querySelector('#pane .a-facts [data-act=tag-edit]'), failed: document.querySelector('[data-testid=pane-failed]').innerText.replace(/\\s+/g, ' ') };`);
    assert.deepEqual(p.tiles.map((t) => t.replace(/ [\d.,k%M—]+$/, '')), ['Tokens', 'Read from cache', 'Failed commands', 'Files changed'], 'four numbers: ' + p.tiles);
    assert.ok(p.tiles[2].endsWith(' 1') && p.tiles[3].endsWith(' 1'), 'one failed command, one file changed: ' + p.tiles);
    assert.deepEqual(p.marks, ['done', 'failed'], 'each step with its mark, named');
    assert.ok(p.steps.includes('Edit apps/longhorn/values-staging.yaml +2 −1') && p.steps.includes('Bash argocd app sync longhorn-staging failed'), 'the last steps, newest last: ' + p.steps);
    assert.ok(/^Project platform-gitops Account claude-main Tool Claude Code Model claude-opus-5-5 Computer .+ Started Today \d\d:\d\d · ended \d\d:\d\d · \d+ m Length \d+ messages? · \S+ tokens Tags/.test(p.kv), 'the facts: ' + p.kv);
    assert.ok(/Pin project platform-gitops/.test(p.pin) && p.tags, 'the project with its Pin project, and the tags with their editor: ' + p.pin);
    assert.ok(p.failed.includes('Last failed step in this session') && p.failed.includes('argocd app sync longhorn-staging') && p.failed.includes('connection closed'), 'the failed step: its command and its error: ' + p.failed);
    assert.deepEqual([p.acts, p.open], [['Resume', 'Open transcript', 'More'], '#session?profile=claude-main&id=s-main-1'], 'the action for the state with Open transcript and ⋯');
    assert.deepEqual(await paneRules(), { small: [], low: [], wide: false, above: [] }, 'nothing under 12 px, no control under 28 px, nothing wider than the inspector');
    // ⋯ holds what the session page's ⋯ holds, with Export and the tags; Esc closes the menu, not the inspector
    await click('[data-testid=pane-menu]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('.menu [role=menuitem]')].filter((b) => !(b.dataset.testid || '').startsWith('resume-as-')).map((b) => b.textContent.trim())"), ['Export as Markdown', 'Rename…', 'Tell…', 'Family status', 'Tags…', 'Move under a session…', 'Open sessions in Windows Terminal', 'Open sessions in a console window', 'Open the log file folder'], 'Export, the tags, the terminal and the log folder behind ⋯');
    await page.keyboard.press('Escape');
    await waitFor(async () => !(await exec("return !!document.querySelector('.menu')")), 'the menu closed');
    assert.ok((await inspFacts()).pane, 'and the inspector stayed');
    await shot('21-sessions-pane-light');
    for (const [brand, theme] of [['hm', 'dark'], ['vg', 'light']]) {
      await exec('document.documentElement.dataset.brand = arguments[0]; document.documentElement.dataset.theme = arguments[1]', [brand, theme]);
      await sleep(300);
      await shot(`21-sessions-pane-${brand === 'vg' ? 'vektragrid-' : ''}${theme}`);
    }
    await exec("document.documentElement.dataset.brand = 'hm'; document.documentElement.dataset.theme = 'light'");
    // Export as Markdown works from the inspector's menu (the native save dialog cannot be driven; it is answered with a path)
    const exported = path.join(sb, 'export-pane.md');
    await exec('window.__TAURI__.dialog.save = async (o) => { window.__saveAs = o.defaultPath; return arguments[0]; }', [exported]);
    await click('[data-testid=pane-menu]');
    await click('.menu [data-testid=pane-export]');
    await waitFor(() => fs.existsSync(exported), 'the export file');
    assert.ok(fs.readFileSync(exported, 'utf8').startsWith('# Longhorn backup target for staging'), 'the session, as Markdown');
    assert.equal(await exec('return window.__saveAs'), 'Longhorn backup target for staging.md', 'offered under the title of the session shown');
    // Down and Up move the selection (and the focus with it) without a step in the history
    await page.focus('[data-testid=read-s-main-1]');
    const len = await exec('return history.length');
    const rows = await exec("return [...document.querySelectorAll('#sheet [data-sel]')].map((r) => r.dataset.sel)"), at = rows.indexOf(SES), [away, back] = at < rows.length - 1 ? ['ArrowDown', 'ArrowUp'] : ['ArrowUp', 'ArrowDown'];
    await page.keyboard.press(away);
    await waitFor(async () => { const g = await inspFacts(); return g.current.length === 1 && g.current[0] === rows[at + (away === 'ArrowDown' ? 1 : -1)] && g.focus === g.current[0] && g.label !== 'Longhorn backup target for staging'; }, 'an arrow selects the next row, shows it and takes the focus there');
    await page.keyboard.press(back);
    await waitFor(async () => { const g = await inspFacts(); return g.current[0] === SES && g.focus === SES; }, 'the other arrow selects the row it came from');
    assert.equal(await exec('return history.length'), len, 'moving the selection adds no step to the history');
    // Back clears the selection from the address: the first row is the one shown again
    await exec('history.back()');
    await hashIs('#sessions', 'Back clears the selection');
    await waitFor(async () => { const g = await inspFacts(); return g.pane && g.current.length === 1 && g.current[0] === first.current[0]; }, 'the inspector shows the first row again');
    // Esc closes the inspector: the selection stays in the address, the list has the full width, and a row carries its tokens, where it ran and its own action
    await click('[data-testid=read-s-main-1]');
    await $('#pane');
    await hashIs(SES_HASH, 'selected again');
    await page.keyboard.press('Escape');
    await gone('Esc closes the inspector');
    const closed = await inspFacts();
    assert.deepEqual([closed.hash, closed.current], [SES_HASH, [SES]], 'the selection stays');
    assert.equal(closed.list, closed.work, 'the list takes the full width again');
    const wide = await rowOf();
    assert.deepEqual([wide.act, wide.where, wide.tokens, wide.pin, wide.cells, wide.head], [true, true, true, true, before.cells + 2, before.head + 2], 'the wide row: its tokens and its own Resume too: ' + JSON.stringify(wide));
    // closed is remembered for the page: the address with a selection opens no inspector, until a click on a row
    assert.equal(await exec("return localStorage.getItem('hm.pane.sessions')"), '0');
    await nav('#home');
    await nav(SES_HASH);
    await drawn('sessions');
    assert.deepEqual([(await inspFacts()).pane, (await inspFacts()).current], [false, [SES]], 'closed stays closed, the row stays selected');
    await click('[data-testid=session-s-main-1] .num');
    await $('#pane');
    assert.equal(await exec("return localStorage.getItem('hm.pane.sessions')"), '1', 'a click on a row opens it again');
    // the inspector's ✕ closes it too, and the focus goes back to the row
    await page.focus('[data-testid=pane-close]');
    await page.keyboard.press('Enter');
    await gone('✕ closes the inspector');
    assert.equal((await inspFacts()).focus, SES, 'the focus is back on the row');
    await click('[data-testid=read-s-main-1]');
    await $('#pane');
    // a reload keeps the selection and the inspector
    await page.reload();
    await waitFor(() => exec("return !!document.getElementById('pane') && !!document.querySelector('[data-testid=pane-reply]')"), 'the inspector after a reload', 30000);
    assert.deepEqual([(await inspFacts()).hash, (await inspFacts()).label], [SES_HASH, 'Longhorn backup target for staging'], 'the same session');
    // Enter on the selected row, a double click, and Open transcript go to the full page; Back returns to the inspector
    await page.focus('[data-testid=read-s-main-1]');
    await page.keyboard.press('Enter');
    await hashIs('#session?profile=claude-main&id=s-main-1', 'Enter on the selected row opens the session');
    await hasText('[data-testid=session-title]', 'Longhorn');
    await exec('history.back()');
    await $('#pane');
    await dbl('[data-testid=session-s-main-1] .a-state');
    await hashIs('#session?profile=claude-main&id=s-main-1', 'a double click opens the session');
    await exec('history.back()');
    await click('[data-testid=pane-open]');
    await hashIs('#session?profile=claude-main&id=s-main-1', 'Open transcript opens the session');
    await hasText('[data-testid=session-title]', 'Longhorn');
  });

  await test('inspector, sessions: its one action per state: Follow for a session running here, Resume here or the reason for one from another computer (which says where the rest is), Restore for an archived one', async () => {
    // the sandbox has no running console, no second computer and no archive here: the list's answer says so for four sessions
    await exec("localStorage.removeItem('hm.pane.sessions')");
    await withOps(async () => {
      await nav('#home');
      await nav('#sessions');
      await drawn('sessions');
      const pick = async (id) => { await ops(); await click(`[data-testid="read-${id}"]`); await waitFor(async () => ((await inspFacts()).current[0] || '').endsWith('/' + id) && (await inspFacts()).pane && (await exec('return location.hash')).includes(encodeURIComponent('/' + id)), id + ' in the inspector'); };
      const pane = () => exec(`const q = (t) => document.querySelector('#pane [data-testid=' + t + ']'), tx = (t) => (q(t) ? q(t).textContent.trim() : null);
        return { primary: tx('pane-primary'), reason: tx('pane-reason'), state: tx('pane-state'), icon: !!q('pane-state').querySelector('svg'), rest: tx('pane-rest'), menu: !!q('pane-menu'), note: tx('pane-archived'), open: q('pane-open').getAttribute('href') };`);
      // running here: Follow, and the state says it runs and for how long, in words with its icon
      await pick('s-main-1');
      const live = await pane();
      assert.equal(live.primary, 'Follow');
      assert.ok(/^Running \d/.test(live.state) && live.icon, 'the state: ' + live.state);
      assert.deepEqual([(await inspFacts()).primaries, (await inspFacts()).tonal], [[], ['pane:Follow']], 'one action for the state');
      assert.equal(await exec("return document.querySelector('[data-testid=pane-primary]').getAttribute('href')"), '#session?profile=claude-main&id=s-main-1', 'which opens its page, following');
      await click('[data-testid=pane-menu]');
      assert.deepEqual(await exec("return [...document.querySelectorAll('.menu [role=menuitem]')].filter((b) => !(b.dataset.testid || '').startsWith('resume-as-')).map((b) => b.textContent.trim().replace(/Resume in .*/, 'Resume in …'))"),
        ['Resume in …', 'Export as Markdown', 'Tell…', 'Family status', 'Tags…', 'Move under a session…', 'Open sessions in Windows Terminal', 'Open sessions in a console window', 'Open the log file folder'], 'Resume, Export, the tags, the terminal and the log folder behind ⋯, as on its page');
      await page.keyboard.press('Escape');
      // from another computer, resumable here: Resume here; what the index knows is shown, the rest is said to be there, and nothing is fetched
      await pick('cx-1');
      const far = await pane();
      assert.deepEqual([far.primary, far.menu], ['Resume here', false]);
      assert.ok(far.rest.includes('in the transcript on LAPTOP'), 'where the rest is: ' + far.rest);
      assert.ok(far.open.includes('device=dev-laptop'), 'Open transcript opens the other computer\'s: ' + far.open);
      await sleep(400);
      assert.ok(!(await ops()).some((o) => o.startsWith('transcript')), 'its transcript is not fetched for the inspector');
      await hasText('#pane .a-facts', 'LAPTOP');
      // from another computer, not resumable here: the reason in the action's place
      await pick('ses_oc1');
      const no = await pane();
      assert.deepEqual([no.primary, no.reason, (await inspFacts()).tonal], [null, 'running on LAPTOP', []], 'the reason, and no action');
      assert.ok((await exec("return document.querySelector('[data-testid=pane-reason]').title")).includes('close it there first'), 'the whole reason on hover');
      // archived: Restore is its one action, and a note says it is read only
      await pick('agy-conv-1');
      const old = await pane();
      assert.deepEqual([old.primary, old.reason], ['Restore', null]);
      assert.ok(old.state.startsWith('Archived, ended') && /read only/.test(old.note), old.state + ' / ' + old.note);
    }, `if (op === 'sessions') for (const g of r.groups) for (const s of g.sessions) {
        if (s.id === 's-main-1') s.open = true;
        if (s.id === 'cx-1') Object.assign(s, { device: 'dev-laptop', device_name: 'LAPTOP', resumable: true });
        if (s.id === 'ses_oc1') Object.assign(s, { device: 'dev-laptop', device_name: 'LAPTOP', resumable: 'running on LAPTOP: close it there first' });
        if (s.id === 'agy-conv-1') s.archived = true;
      }`);
    await nav('#home');
  });

  await test('sessions: the shelf filters the list: a pinned project\'s chip shows its sessions alone and is marked as the current one, All sessions takes the filter off, the cross unpins it, and All projects opens the list of every project', async () => {
    await exec("localStorage.removeItem('hm.pane.sessions')");
    await nav('#home');
    await nav('#sessions?days=all');
    await drawn('sessions');
    await $('[data-testid=session-s-main-1] [data-act=project-pin]');
    const key = await exec("return document.querySelector('[data-testid=session-s-main-1] [data-act=project-pin]').dataset.key");
    const tap = (tid) => exec("[...document.querySelectorAll('#sheet [data-testid]')].find((e) => e.dataset.testid === arguments[0]).click()", [tid]);
    const shelf = () => exec(`const q = (s) => [...document.querySelectorAll(s)]; return { chips: q('[data-testid=shelf] .td-pinned').map((c) => c.dataset.testid.slice(6)), cur: q('[data-testid=shelf] [aria-current]').map((c) => c.dataset.testid),
      marked: q('[data-testid=shelf] [aria-current]').every((c) => !!c.querySelector('svg')), groups: q('[data-testid=group] .a-gname').map((g) => g.textContent.trim()), keys: [...new Set(q('.a-srow[data-sel] [data-act=project-pin]').map((b) => b.dataset.key))],
      rows: q('.a-srow[data-sel]').length, hash: location.hash, wide: document.getElementById('sheet').scrollWidth - document.getElementById('sheet').clientWidth };`);
    const was = (await shelf()).chips.includes(key);
    if (!was) { await click('[data-testid=session-s-main-1] [data-act=project-pin]'); await hasText('#toast', 'Pinned. It is on your shelf.'); }
    await waitFor(async () => (await shelf()).chips.includes(key), 'the project is on the shelf');
    const all = await shelf();
    assert.deepEqual([all.cur, all.marked], [['shelf-all'], true], 'All sessions is the current one, said with a tick too');
    assert.ok(all.groups.length > 1 && all.wide <= 0, 'every project\'s sessions, nothing wider than the page: ' + JSON.stringify(all));
    assert.ok(await exec("const c = [...document.querySelectorAll('[data-testid=shelf] .td-pinned')].find((e) => e.dataset.testid === 'shelf-' + arguments[0]); return !!c.querySelector('.pin-new') && !!c.querySelector('.pin-x') && /platform-gitops/.test(c.querySelector('.pin-main').textContent)", [key]), 'a chip: the name, New, and the cross');
    // the chip narrows the list to its project, keeps the range, and is the current one; the project's head is over the list
    await tap('shelf-open-' + key);
    await waitFor(async () => (await shelf()).hash.includes('project=' + encodeURIComponent(key)) && (await shelf()).cur[0] === 'shelf-open-' + key, 'the chip is the filter');
    await drawn('sessions');
    await $('[data-testid=project-head]');
    const one = await shelf();
    assert.ok(one.hash.includes('days=all'), 'the range is kept: ' + one.hash);
    assert.deepEqual([one.cur, one.marked, one.keys], [['shelf-open-' + key], true, [key]], 'only that project\'s sessions, the chip marked with a tick');
    assert.ok(one.rows > 0 && one.rows < all.rows && one.wide <= 0, 'fewer rows: ' + one.rows + ' of ' + all.rows);
    await hasText('[data-testid=project-title]', 'platform-gitops');
    await hasText('[data-testid=pinned-tag]', 'Pinned');
    await shot('22-sessions-shelf-project');
    // All sessions takes the filter off
    await tap('shelf-all');
    await waitFor(async () => { const s = await shelf(); return !s.hash.includes('project=') && s.cur[0] === 'shelf-all' && s.groups.length > 1; }, 'All sessions shows every project again');
    // the cross unpins: on the project's own view the chip goes, and the project shown is named as not pinned
    await tap('shelf-open-' + key);
    await $('[data-testid=project-head]');
    await tap('shelf-unpin-' + key);
    await waitFor(async () => { const s = await shelf(); return !s.chips.includes(key) && s.cur[0] === 'shelf-current'; }, 'unpinned: off the shelf, its sessions still shown');
    await hasText('[data-testid=shelf-current]', 'not pinned');
    assert.ok(!(await page.$('[data-testid=pinned-tag]')), 'the project\'s head says Pinned no more');
    // All projects: the list of every project, with a way back
    await tap('shelf-projects');
    await hashIs('#sessions?list=projects', 'All projects opens the list');
    await hasText('[data-testid=page-title]', 'Projects');
    await $('[data-testid=project-cards] .a-pcard');
    await click('#sheet .back-chip');
    await hashIs('#sessions', 'and its back line returns to Sessions');
    // (as it was before this test)
    if (was) { await nav('#sessions?days=all'); await drawn('sessions'); await click('[data-testid=session-s-main-1] [data-act=project-pin]'); await waitFor(async () => (await shelf()).chips.includes(key), 'pinned again'); }
  });

  await test('sessions: the keyboard moves the selection: Down and Up go from row to row, the inspector and the address follow, and Enter opens the session', async () => {
    await exec("localStorage.removeItem('hm.pane.sessions')");
    await nav('#home');
    await nav('#sessions?days=all');
    await drawn('sessions');
    await $('.a-srow[data-sel]');
    const rows = await exec("return [...document.querySelectorAll('#sheet [data-sel]')].map((r) => [r.dataset.sel, r.querySelector('.a-title b').textContent.trim()])");
    assert.ok(rows.length >= 3, 'three rows at least: ' + rows.length);
    const shows = (i, what) => waitFor(async () => { const g = await inspFacts(); return g.current.length === 1 && g.current[0] === rows[i][0] && g.focus === rows[i][0] && g.label === rows[i][1] && g.hash.includes('sel='); }, what);
    await exec("document.querySelector('#sheet [data-sel] [data-testid^=read-]').click()");
    await shows(0, 'the first row selected by a click');
    const len = await exec('return history.length');
    await page.keyboard.press('ArrowDown');
    await shows(1, 'Down: the second row is selected, has the focus, and is the one in the inspector');
    await page.keyboard.press('ArrowDown');
    await shows(2, 'Down again: the third');
    await page.keyboard.press('ArrowUp');
    await shows(1, 'Up: the second again');
    assert.equal(await exec('return history.length'), len, 'the arrows add no step to the history');
    assert.ok(await exec("const r = document.activeElement.closest('[data-sel]').getBoundingClientRect(), l = document.querySelector('.a-list').getBoundingClientRect(); return r.top >= l.top && r.bottom <= l.bottom"), 'the selected row is in sight');
    await page.keyboard.press('Enter');
    await waitFor(async () => (await exec('return location.hash')).startsWith('#session?'), 'Enter opens the session');
    await hasText('[data-testid=session-title]', rows[1][1]);
    await exec('history.back()');
    await waitFor(async () => { const g = await inspFacts(); return g.current.length === 1 && g.current[0] === rows[1][0] && g.label === rows[1][1]; }, 'Back returns to the list with the same row selected and shown');
  });

  await test('Open in VS Code: a project\'s card opens its folder with the account picked, and remembers it', async () => {
    const list = await exec("return import('./core.js').then((c) => c.call('projects', { days: null }))");
    const p = list.find((x) => x.root && fs.existsSync(x.root)), wasPinned = p && p.pinned, code = path.join(bin, 'code.cmd');
    assert.ok(p, 'a project whose folder is here');
    const pin = (on) => exec("return import('./core.js').then((c) => c.call('project_pin', { key: arguments[0], on: arguments[1] }))", [p.key, on]);
    const ext = path.join(home, '.vscode', 'extensions', 'extensions.json'), opened = () => readLines(termLog).filter((l) => l.vscode);
    try {
      await pin(true);
      await nav('#projects');
      await $(`[data-testid="pcard-${p.key}"]`);
      assert.ok(!(await exec("return !!document.querySelector('.vs-line')")), 'without VS Code the card says nothing of it');
      write(code, '@exit /b 0');
      write(ext, JSON.stringify([{ identifier: { id: 'anthropic.claude-code' } }]));
      await exec("return import('./core.js').then((c) => c.render())");
      await click(`[data-testid="vs-open-${p.key}"]`);
      await hasText('[data-testid=vs-acct-claude-main]', 'Not logged in');
      assert.ok(await exec("return document.querySelector('[data-testid=vs-acct-claude-main]').disabled"), 'a logged-out account cannot be picked');
      await click('[data-testid=vs-acct-work-max]');
      await click('[data-testid=vs-ok]');
      await waitFor(async () => opened().length === 1, 'opened');
      assert.deepEqual([path.basename(opened()[0].env.CLAUDE_CONFIG_DIR), opened()[0].env.CODEX_HOME], ['.claude-work-max', undefined], 'the account\'s own folder; Codex stays on the main account');
      await hasText(`[data-testid="vs-${p.key}"]`, 'work-max');
      await click(`[data-testid="vs-open-${p.key}"]`);
      await waitFor(async () => opened().length === 2, 'one click opens it again');
      await shot('projects-vscode');
    } finally { fs.rmSync(code, { force: true }); fs.rmSync(ext, { force: true }); if (!wasPinned) await pin(false); }
  });

  await test('Projects in the rail: #projects is the pinned projects as cards, All projects is the list of every project, a link that chose the old list\'s sorting is that list, and a project\'s page has Start here', async () => {
    const at = () => exec("return { hash: location.hash, title: document.title, lit: (document.querySelector('aside.rail a[data-nav].active') || { dataset: {} }).dataset.testid, find: document.getElementById('find').placeholder }");
    const list = await exec("return import('./core.js').then((c) => c.call('projects', { days: null }))");
    const p = list.find((x) => x.root) || list[0];
    assert.ok(p, 'a project to pin');
    const wasPinned = !!p.pinned;
    if (!wasPinned) await exec("return import('./core.js').then((c) => c.call('project_pin', { key: arguments[0], on: true }))", [p.key]);
    try {
      await nav('#home');
      await click('[data-testid=nav-projects]');
      await hashIs('#projects', 'the rail opens Projects');
      await $(`[data-testid=pinned-projects] [data-testid="pcard-${p.key}"]`);
      assert.deepEqual(await at(), { hash: '#projects', title: 'Projects · Harness Manager', lit: 'nav-projects', find: 'Filter projects' });
      // a card: its numbers, its latest sessions, New session with an account (or why not), its sessions and Unpin
      const card = `[data-testid="pcard-${p.key}"]`;
      await hasText(card + ' .pc-stats', 'sessions');
      assert.ok(await exec("const c = document.querySelector(arguments[0]); return !!c.querySelector('[data-testid^=pc-new-]') && !!c.querySelector('[data-testid^=pc-sessions-]') && !!c.querySelector('[data-testid^=pc-unpin-]')", [card]), 'New session, Sessions and Unpin on the card');
      assert.ok(await exec("return !!document.querySelector('[data-testid=pin-a-project]')"), 'Pin a project ends the cards');
      await shot('projects-pinned');
      // All projects: the list of every project, with Projects still lit
      await click('[data-testid=pj-tab-all]');
      await hashIs('#sessions?list=projects', 'All projects opens the list');
      await $('[data-testid=project-cards] .a-pcard');
      assert.equal((await at()).lit, 'nav-projects');
      await click('[data-testid=pj-tab-pinned]');
      await hashIs('#projects', 'Pinned goes back');
      // a saved link to the old list, sorted by cost, is that list
      await nav('#projects?days=all&sort=cost');
      await hashIs('#sessions?days=all&sort=cost&list=projects', 'the old list\'s address became the list\'s');
      await $('[data-testid=project-cards] .a-pcard');
      // the card's Sessions opens the project's page: the way back to Projects, its head, and Start here when its folder is here
      await nav('#projects');
      await click(`[data-testid="pc-sessions-${p.key}"]`);
      await waitFor(async () => /^#sessions\?.*project=/.test(await exec('return location.hash')), 'the project\'s page');
      await $('[data-testid=project-head]');
      assert.equal((await at()).lit, 'nav-projects', 'a project\'s page belongs to Projects');
      assert.ok(await exec("return !!document.querySelector('[data-testid=back-projects]')"), 'with the way back to Projects');
      if (p.root) await $('[data-testid=project-head] [data-testid=start-here-go]');
      await shot('project-page');
    } finally {
      if (!wasPinned) await exec("return import('./core.js').then((c) => c.call('project_pin', { key: arguments[0], on: false }))", [p.key]);
      await nav('#home');
    }
  });

  await test('Projects: with a project pinned, the others are still there to pin: the latest as buttons, every one in a dialog with a search that stays open', async () => {
    const all = () => exec("return import('./core.js').then((c) => c.call('projects', { days: null }))");
    const tid = (t) => `[data-testid="${t.replace(/\\/g, '\\\\')}"]`; // a folder's key is its path
    const pin = (key, on) => exec("return import('./core.js').then((c) => c.call('project_pin', { key: arguments[0], on: arguments[1] }))", [key, on]);
    // three projects of this test's own, beside whatever ran before
    const dirs = ['pin-one', 'pin-two', 'pin-three'].map((d) => path.join(home, 'Work', d));
    const files = dirs.map((dir, i) => {
      fs.mkdirSync(dir, { recursive: true });
      const f = path.join(home, '.claude', 'projects', 'p', `s-pin-${i}.jsonl`);
      write(f, jl([{ type: 'user', sessionId: `s-pin-${i}`, cwd: dir, timestamp: new Date().toISOString(), message: { role: 'user', content: `Pin session ${i}` } }]));
      return f;
    });
    hrm('index', 'refresh');
    const list = await all(), was = list.filter((p) => p.pinned).map((p) => p.key);
    const [one, two, three] = dirs.map((d) => list.find((p) => p.name === path.basename(d)));
    try {
      assert.ok(one && two && three, 'the three are projects: ' + list.map((p) => p.name).join(', '));
      for (const k of was) await pin(k, false);
      await pin(one.key, true);
      await nav('#home');
      await nav('#projects?days=all');
      await $(tid('pcard-' + one.key));
      assert.ok(await exec("return document.querySelectorAll('[data-testid=pin-a-project] [data-act=pj-pin-one]').length") >= 2, 'the latest others, one click each');
      await shot('projects-pin-another');
      await click('[data-testid=pj-pick]');
      const rows = () => exec("return [...document.querySelectorAll('[data-testid=pp-list] .pp-row')].map((b) => [b.dataset.key, b.getAttribute('aria-pressed')])");
      await waitFor(async () => (await rows()).length === list.length, 'every project is listed');
      assert.deepEqual((await rows()).filter(([, on]) => on === 'true').map(([k]) => k), [one.key], 'the pinned one says so');
      await shot('projects-pin-dialog');
      await page.fill('[data-testid=pp-q]', 'no-such-project-anywhere');
      await waitFor(async () => (await rows()).length === 0, 'the search narrows the list');
      await page.fill('[data-testid=pp-q]', two.name);
      await waitFor(async () => (await rows()).some(([k]) => k === two.key), 'found by its name');
      await click(tid('pp-' + two.key));
      await waitFor(async () => (await rows()).some(([k, on]) => k === two.key && on === 'true'), 'pinned, and the dialog is still open');
      await page.fill('[data-testid=pp-q]', '');
      await click(tid('pp-' + three.key));
      await waitFor(async () => (await rows()).filter(([, on]) => on === 'true').length === 3, 'and one more');
      await click(tid('pp-' + three.key));
      await waitFor(async () => (await rows()).filter(([, on]) => on === 'true').length === 2, 'a second click takes the pin off');
      await click('[data-testid=pp-done]');
      await $(tid('pcard-' + two.key));
      assert.deepEqual((await all()).filter((p) => p.pinned).map((p) => p.key).sort(), [one.key, two.key].sort());
    } finally {
      for (const p of await all()) if (!!p.pinned !== was.includes(p.key)) await pin(p.key, was.includes(p.key));
      for (const f of files) fs.rmSync(f, { force: true });
      for (const d of dirs) fs.rmSync(d, { recursive: true, force: true });
      hrm('index', 'refresh');
      await nav('#home');
    }
  });

  await test('families: a Claude session\'s sub-agents sit under it and fold; its page shows the Family; a sub-agent names its parent and its sibling; Detach and Move under a session', async () => {
    const dir = path.join(home, '.claude', 'projects', 'p'), id = 'fam-parent-1';
    const t0 = new Date(Date.now() - 600000).toISOString(), t1 = new Date(Date.now() - 300000).toISOString(), t2 = new Date(Date.now() - 200000).toISOString();
    write(path.join(dir, id + '.jsonl'), jl([{ type: 'user', sessionId: id, cwd: repo, timestamp: t0, message: { role: 'user', content: 'Plan the family test' } },
      { type: 'assistant', sessionId: id, cwd: repo, timestamp: t0, message: { id: 'fp0', model: 'claude-opus-5-5', usage: { input_tokens: 5, output_tokens: 5 }, content: [{ type: 'tool_use', id: 'toolu_fam1', name: 'Task', input: { description: 'Find the config', prompt: 'Find the config' } }] } },
      { type: 'user', sessionId: id, cwd: repo, timestamp: t0, message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: 'toolu_fam1', content: 'Found it.' }] } },
      { type: 'assistant', sessionId: id, cwd: repo, timestamp: t1, message: { id: 'fp1', model: 'claude-opus-5-5', usage: { input_tokens: 5, output_tokens: 5 }, content: [{ type: 'text', text: 'Done.' }] } },
      // a background agent ended: Claude Code tells the model in a user message
      { type: 'user', sessionId: id, cwd: repo, timestamp: t2, message: { role: 'user', content: '<task-notification>\n<task-id>bbb222</task-id>\n<status>completed</status>\n<summary>Agent "Review the change" finished</summary>\n<result>Result: **two** findings, both fixed.</result>\n<usage><subagent_tokens>184664</subagent_tokens><tool_uses>52</tool_uses><duration_ms>683761</duration_ms></usage>\n</task-notification>' } },
      { type: 'assistant', sessionId: id, cwd: repo, timestamp: t2, message: { id: 'fp2', model: 'claude-opus-5-5', usage: { input_tokens: 5, output_tokens: 5 }, content: [{ type: 'text', text: 'The review is in.' }] } }]));
    for (const [a, task] of [['aaa111', 'Find the config'], ['bbb222', 'Review the change']]) {
      write(path.join(dir, id, 'subagents', `agent-${a}.jsonl`), jl([{ type: 'user', sessionId: id, agentId: a, isSidechain: true, cwd: repo, timestamp: t0, message: { role: 'user', content: task } },
        { type: 'assistant', sessionId: id, agentId: a, isSidechain: true, cwd: repo, timestamp: t1, message: { id: 'fs' + a, model: 'claude-haiku-4-5', usage: { input_tokens: 3, output_tokens: 3 }, content: [{ type: 'text', text: 'ok' }] } }]));
      write(path.join(dir, id, 'subagents', `agent-${a}.meta.json`), JSON.stringify({ agentType: 'Explore', description: task, spawnDepth: 1, finished: true, ...(a === 'aaa111' ? { toolUseId: 'toolu_fam1' } : {}) }));
    }
    const kid = `[data-testid="session-${id}.agent-aaa111"]`;
    try {
      await nav('#home');
      await nav('#sessions?days=all&group=date');
      await waitFor(async () => { await exec("return import('./core.js').then((c) => c.render())"); return exec(`return !!document.querySelector('[data-testid=fam-${id}]')`); }, 'the parent with its family', 40000);
      await hasText(`[data-testid=fam-${id}]`, '2 sub-agents');
      // nothing in it runs: folded, its sub-agents are no rows yet; opened, they are, indented, each with its kind
      assert.ok(!(await page.$(kid)), 'folded at first');
      await click(`[data-testid=fam-${id}]`);
      await $(kid + '.a-kid');
      await hasText(kid + ' [data-testid=kind]', 'Sub-agent · Explore');
      await shot('families-list');
      // Flat: every session a row of its own; the kind still says what it is
      await click('[data-testid=sub-flat]');
      await waitFor(async () => !!(await page.$(kid)) && !(await page.$(kid + '.a-kid')), 'a flat row');
      await click('[data-testid=sub-nested]');
      // running on another computer: it goes to Running now and its sub-agents with it, so its chip folds them
      await exec(`const t = window.__TAURI__; window.__core = t.core;
        t.core = { ...t.core, invoke: (cmd, a, o) => window.__core.invoke(cmd, a, o).then((r) => (a && a.op === 'sessions' && r && r.groups ? { ...r, groups: r.groups.map((g) => ({ ...g, sessions: g.sessions.map((s) => (s.id === '${id}' ? { ...s, open_elsewhere: true } : s)) })) } : r)) };`);
      try {
        await nav('#home');
        await nav('#sessions?days=all&group=date');
        const inLive = (sel) => exec(`return !!document.querySelector('.livegrp ${sel}')`);
        await waitFor(() => inLive(`[data-testid=fam-${id}]`), 'the running parent in Running now');
        const kidShown = () => exec(`return !!document.querySelector('${kid}')`);
        if (await kidShown()) await click(`.livegrp [data-testid=fam-${id}]`);
        await waitFor(async () => !(await kidShown()), 'folded: no sub-agent row anywhere');
        await click(`.livegrp [data-testid=fam-${id}]`);
        await waitFor(() => inLive(kid), 'unfolded: its sub-agents under it in Running now');
        await click(`.livegrp [data-testid=fam-${id}]`);
        await waitFor(async () => !(await kidShown()), 'folded again');
      } finally { await exec('window.__TAURI__.core = window.__core'); }
      // the parent's page: the Family, the parent and its two sub-agents on one clock
      await nav(`#session?profile=claude-main&id=${id}`);
      await $('[data-testid=family]');
      assert.equal(await exec("return document.querySelectorAll('[data-testid=family] [data-testid=fam-row]').length"), 3, 'the session and its two sub-agents');
      // in the conversation: the one its Task call started right after that step, the other at the end of its turn
      await waitFor(() => exec("return document.querySelectorAll('[data-testid=chat] [data-testid=spawn-card]').length === 2"), 'a card where each sub-agent started');
      assert.ok(await exec("const c = document.querySelector('[data-testid=chat] [data-testid=spawn-card]'); return !!c.previousElementSibling && c.previousElementSibling.classList.contains('a-step') && c.textContent.includes('Find the config')"), 'the first card stands right after the Task step');
      // the background agent's report: a card, not a message from you; its result unfolds
      await hasText('[data-testid=chat] [data-testid=task-notice]', 'Agent "Review the change" finished');
      await hasText('[data-testid=chat] [data-testid=task-notice]', '11 m · 52 tool uses · 184.7k tokens');
      assert.ok(!(await text('[data-testid=chat]')).includes('task-notification'), 'no raw notification text');
      assert.ok(!(await text('[data-testid=chat]')).includes('findings'), 'the result folded');
      await click('[data-testid=chat] [data-testid=task-notice] [data-act=step-open]');
      await hasText('[data-testid=chat] [data-testid=task-notice] b', 'two');
      await shot('families-parent');
      // a sub-agent's page: what started it, and its sibling
      await click('[data-testid=family] [data-testid=fam-row]:nth-of-type(2)');
      await hasText('[data-testid=fam-banner] [data-testid=fam-parent]', 'Plan the family test');
      await $('[data-testid=fam-banner] [data-testid=fam-next], [data-testid=fam-banner] [data-testid=fam-prev]');
      await shot('families-child');
      assert.ok(await exec("return !!document.querySelector('[data-testid=resume-parent]') && !document.querySelector('[data-testid=resume]')"), 'a sub-agent is resumed through its parent');
      // Detach: it stands on its own; Move under a session: under its parent again, by the reader's hand
      await click('[data-testid=session-menu]');
      await click('[data-testid=menu-detach]');
      await hasText('#toast', 'Detached');
      await waitFor(async () => !(await page.$('[data-testid=fam-banner]')), 'no banner once detached', 20000);
      await click('[data-testid=session-menu]');
      await click('[data-testid=menu-move-under]');
      await click(`[data-testid=mv-list] input[value="claude/claude-main/${id}"]`);
      await click('[data-testid=mv-ok]');
      await hasText('#toast', 'Moved under it.');
      await $('[data-testid=fam-banner] [data-testid=fam-parent]');
      // Rename: not for a sub-agent; the parent takes Claude Code's own /rename record, and its page the name
      assert.equal(await exec("return document.querySelector('[data-testid=session-menu]').dataset.rename"), '', 'a sub-agent has no name of its own in Claude Code');
      await nav(`#session?profile=claude-main&id=${id}`);
      await click('[data-testid=session-menu]');
      await click('[data-testid=menu-rename]');
      await page.fill('[data-testid=rn-in]', 'Family plan');
      await click('[data-testid=rn-ok]');
      await hasText('#toast', 'Renamed');
      await hasText('[data-testid=session-title]', 'Family plan');
      const last = JSON.parse(fs.readFileSync(path.join(dir, id + '.jsonl'), 'utf8').trim().split('\n').pop());
      assert.deepEqual(last, { type: 'custom-title', customTitle: 'Family plan', sessionId: id });
      // Family status: the parent (this one) and its sub-agent below it; Tell from a member's row queues it for that
      // session's hook, and the dialog lists the message
      await click('[data-testid=session-menu]');
      await click('[data-testid=menu-family]');
      await waitFor(async () => (await page.$$('[data-testid=fs-row]')).length === 3, 'the parent and its two sub-agents listed', 20000);
      assert.equal(await exec("return document.querySelector('[data-testid=fs-row]').dataset.key"), `claude/claude-main/${id}`, 'the top of the family first');
      assert.equal(await exec("return document.querySelectorAll('[data-testid=fs-tell]').length"), 1, 'a sub-agent takes no message of its own: its parent does');
      await click(`[data-testid=fs-row][data-key="claude/claude-main/${id}"] [data-testid=fs-tell]`);
      await page.fill('[data-testid=tl-in]', 'use the v2 schema');
      await click('[data-testid=tl-ok]');
      await hasText('#toast', 'Queued');
      await click('[data-testid=session-menu]');
      await click('[data-testid=menu-family]');
      await hasText('[data-testid=fs-mail]', 'use the v2 schema');
      await click('[data-act=dialog-close]');
    } finally {
      fs.rmSync(path.join(dir, id), { recursive: true, force: true });
      fs.rmSync(path.join(dir, id + '.jsonl'), { force: true });
      await nav('#home');
    }
  });

  await test('resets: Today\'s roster counts down to each week\'s reset, Resets this week lays them out soonest first, Accounts has a Week resets column and an order by it', async () => {
    await sampleOn();
    try {
      await nav('#home');
      await drawn('Today');
      // the roster: the week's reset beside each account that has an open week, none for the others
      await hasText('[data-testid=reset-in-work-max]', ' h');
      assert.ok(!(await page.$('[data-testid=reset-in-team-ci]')), 'pay per use: no reset');
      // Resets this week: the lanes, soonest first (codex-main is used up and back in about a day)
      const order = await exec("return [...document.querySelectorAll('[data-testid=resets-week] [data-testid^=rs-]')].map((r) => r.dataset.testid.slice(3))");
      assert.equal(order[0], 'codex-main', 'the soonest reset first: ' + order.join(', '));
      assert.ok(order.includes('work-max') && !order.includes('team-ci') && !order.includes('client-acme'), order.join(', '));
      await hasText('[data-testid=resets-week]', 'Next: codex-main');
      await shot('today-resets');
      // Accounts: the column, the status sentence, and Soonest as one list in reset order, remembered
      await nav('#accounts');
      await $('[data-testid=resets-work-max] .rs-lane');
      await hasText('[data-testid=resets-team-ci]', 'no weekly reset');
      await hasText('[data-testid=page-status]', 'Next reset: codex-main');
      await click('[data-testid=order-reset]');
      await $('[data-testid=group-soonest]');
      const rows = await exec("return [...document.querySelectorAll('[data-testid=group-soonest] [data-testid^=row-]')].map((r) => r.dataset.name)");
      assert.equal(rows[0], 'codex-main', rows.join(', '));
      await shot('accounts-resets');
      await click('[data-testid=order-tool]');
      await $('[data-testid=group-claude]');
    } finally { await exec("localStorage.removeItem('hm.acctOrder')"); await sampleOff(); }
  });

  await test('detail pane, sessions: the pane of a running session follows it as its tool writes, while the list is not drawn again', async () => {
    const file = path.join(home, '.claude', 'projects', 'p', 's-pane-live.jsonl');
    const t0 = new Date().toISOString();
    const pair = (i, q, a) => [{ type: 'user', sessionId: 's-pane-live', cwd: repo, timestamp: t0, message: { role: 'user', content: q } },
      { type: 'assistant', sessionId: 's-pane-live', cwd: repo, timestamp: t0, message: { id: 'pl' + i, model: 'claude-opus-5-5', usage: { input_tokens: 5, output_tokens: 5 }, content: [{ type: 'text', text: a }] } }];
    try {
      write(file, jl(pair(0, 'Watch the pane', 'First answer.')));
      await exec("localStorage.removeItem('hm.pane.sessions')");
      // (the sandbox has no running console, so the list's answer says this session is open)
      await withOps(async () => {
        await nav('#home');
        await nav('#sessions');
        await waitFor(() => exec("return !!document.querySelector('[data-testid=session-s-pane-live]')"), 'the new session in the list', 20000);
        await click('[data-testid=read-s-pane-live]');
        await hasText('[data-testid=pane-primary]', 'Follow');
        await hasText('[data-testid=pane-reply]', 'First answer.');
        // every row is marked: a list drawn again from nothing would lose the marks
        await exec("for (const r of document.querySelectorAll('.a-srow')) r.__kept = true; document.querySelector('.a-smain').__kept = true");
        await waitFor(async () => (await ops()).includes('file_stamp'), 'the live watch looks at its log file');
        await sleep(2200);
        await ops();
        fs.appendFileSync(file, jl(pair(1, 'And now?', 'Written while you watched.')));
        await hasText('[data-testid=pane-reply]', 'Written while you watched.');
        const asked = await ops();
        assert.ok(asked.includes('file_stamp') && asked.includes('transcript:s-pane-live'), 'the watch saw the file change and the pane read the transcript again: ' + asked);
        assert.ok(await exec("return document.querySelector('.a-smain').__kept === true && [...document.querySelectorAll('.a-srow')].every((r) => r.__kept)"), 'the list and its rows are the ones that were there');
        assert.equal((await paneFacts()).current[0], 'claude-main/s-pane-live', 'the selection stayed');
      }, "if (op === 'sessions') for (const g of r.groups) for (const s of g.sessions) if (s.id === 's-pane-live') s.open = true;");
    } finally { fs.rmSync(file, { force: true }); await nav('#home'); }
  });

  await test('detail pane, accounts: a click selects the account and puts sel in the address; the pane has ONE tonal action per state (Start; Log in, with Start disabled and the reason), the row\'s whole menu, its tabs and Remove at the foot; Esc gives the rows their actions back; Enter and Open go to the account\'s page', async () => {
    await exec("localStorage.removeItem('hm.pane.accounts')");
    await reopenAccounts();
    const rowOf = () => exec(`const r = document.querySelector('[data-testid=row-codex-main]'), z = document.documentElement.currentCSSZoom || 1;
      return { cells: r.children.length, acts: [...r.querySelectorAll('.acts button')].map((b) => b.textContent.trim() || '⋯'), spark: !!r.querySelector('.spark'), height: Math.round(r.getBoundingClientRect().height / z) >= 50,
        head: [...document.querySelectorAll('.page-head .actions .btn')].map((b) => b.textContent.trim() + (b.classList.contains('primary') ? ' (primary)' : b.classList.contains('tonal') ? ' (tonal)' : '')), cols: [...document.querySelectorAll('.acct-cols > *')].map((l) => l.textContent.replace(/\\s+/g, ' ').trim()) };`);
    const before = await rowOf();
    assert.deepEqual([before.cells, before.acts, before.spark, before.height, before.cols], [5, ['Start', '⋯'], false, true, ['Account', 'Limits, % left: week, model, 5 h', 'Week resets', 'What to expect', 'Action. By toolSoonest']], 'the roster\'s row: the account, its limits, what to expect, its actions: ' + JSON.stringify(before));
    assert.deepEqual(before.head, ['Start in a folder…', 'Connections', 'Add account (tonal)'], 'the head: Start in a folder…, the way to Connections, and Add account in the tonal form (the one primary is New session in the top bar)');
    // the row's menu, to compare with the pane's
    await click('[data-testid=menu-codex-main]');
    await $('.menu.acct-menu');
    const rowMenu = await exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent.trim())");
    await page.keyboard.press('Escape');
    let f;
    await withOps(async () => {
      assert.deepEqual(await selectAsks('[data-testid=row-codex-main] .badge'), ['detail:codex-main'], 'selecting a row reads the account for the pane, and not the list again');
      await $('#pane');
      await $('[data-testid=pane-recent] .pane-mini');
      f = await paneFacts();
      await shot('22-accounts-pane-light');
      // in a low window the pane scrolls on its own, and its head (the name, with its pills under it when they have
      // no room beside it) stays whole inside it
      await page.setViewportSize({ width: 1280, height: 600 });
      await waitFor(async () => (await exec("const p = document.getElementById('pane'); return p.scrollHeight > p.clientHeight")), 'the pane scrolls on its own in a low window');
      assert.deepEqual(await paneRules(), { small: [], low: [], wide: false, above: [] }, 'in a low window nothing of the pane is cut');
      await page.setViewportSize({ width: 1280, height: 800 });
      // a tab of the pane is drawn from what was read
      assert.deepEqual(await asks('[data-testid=pane-tab-sessions]'), [], 'the Sessions tab asks the backend nothing');
      await $('[data-testid=pane-tabbody] [data-testid=session-cx-1]');
      assert.deepEqual(await asks('[data-testid=pane-tab-projects]'), [], 'nor does the Projects tab');
      await hasText('[data-testid=pane-tabbody]', 'platform-gitops');
      assert.deepEqual(await paneRules(), { small: [], low: [], wide: false, above: [] }, 'the Projects tab fits the pane');
      const tabs = await exec(`return [...document.querySelectorAll('#pane .pane-tabs > *')].map((t) => [t.tagName, t.textContent.trim(), t.getAttribute('aria-current'), getComputedStyle(t).textDecorationLine, t.getAttribute('href')])`);
      assert.deepEqual(tabs, [['BUTTON', 'Overview', null, 'none', null], ['BUTTON', 'Sessions', null, 'none', null], ['BUTTON', 'Projects', 'true', 'none', null], ['A', 'Settings', null, 'underline', '#account?name=codex-main&tab=settings']],
        'Overview, Sessions and Projects are tabs of the pane; Settings is a link to the account\'s page, drawn as a link');
      await click('[data-testid=pane-tab-overview]');
      await $('[data-testid=pane-limits]');
    });
    assert.deepEqual([f.hash, f.role, f.label, f.width, f.position, f.list], ['#accounts?sel=codex-main', 'complementary', 'codex-main', 380, 'static', f.sheet - 380], 'the selection in the address, the pane a region named by the account, beside the list');
    assert.deepEqual([f.current, f.focus, f.primaries, f.tonal], [['codex-main'], 'codex-main', [], ['page:Add account', 'pane:Start']], 'the row current and focused; no second primary on the screen, and the pane\'s one tonal action is Start');
    const open = await rowOf();
    assert.deepEqual([open.cells, open.acts, open.spark, open.height, open.cols, open.head], [3, [], false, true, ['Account', 'Limits, % left: week, model, 5 h', 'What to expect'], ['Add account (tonal)']],
      'beside the pane: the three drawn columns, no action of its own (they are the pane\'s)');
    assert.ok((await text('[data-testid=state-codex-main]')).trim().length > 3, 'the state in words');
    const facts = await rowFacts();
    assert.deepEqual([facts.heights.every((h) => h >= 50 && h <= 74), facts.wrapped, facts.overlap], [true, [], []], 'every row holds beside the pane: nothing wrapped but its sentence, no column into the next: ' + JSON.stringify(facts));
    const p = await exec(`const q = (t) => document.querySelector('#pane [data-testid=' + t + ']'), tx = (t) => (q(t) ? q(t).innerText.replace(/\\s+/g, ' ').trim() : null);
      return { who: tx('pane-who'), limits: tx('pane-limits'), runway: q('pane-runway').textContent.replace(/\\s+/g, ' ').trim(), cli: tx('pane-cli'), folder: tx('pane-folder-path'), remove: [tx('pane-remove'), getComputedStyle(q('pane-remove')).color], why: tx('pane-why'), next: !!q('pane-next'),
        icon: !!document.querySelector('#pane .pane-top img[src*=codex]'), acts: [...document.querySelectorAll('#pane .pane-acts > *')].map((b) => b.textContent.trim()), tiles: [...document.querySelectorAll('#pane .pane-tile')].map((t) => t.innerText.replace(/\\s+/g, ' ').trim()),
        subs: [...document.querySelectorAll('#pane .pane-sub > :first-child')].map((s) => s.textContent), pills: [...document.querySelectorAll('#pane .pane-top :is(.pill, .a-main)')].map((x) => x.textContent.trim()) };`);
    assert.ok(p.icon && p.who.startsWith('alex@example.org · ChatGPT'), 'the tool\'s icon, the login and the plan: ' + p.who);
    assert.ok(/^Week 79% left Resets .+, in \d/.test(p.limits), 'every limit window as a block meter: what is left and when it resets: ' + p.limits);
    assert.deepEqual(await exec("const m = document.querySelector('#pane [data-testid=pane-limits] .meter'); return [m.querySelectorAll('.blocks i').length, m.dataset.state, m.getAttribute('aria-label')]"), [10, 'room', 'Week, 79% left'], 'ten cells, its state as a pattern and in words');
    assert.ok(p.runway.startsWith('Reset runway') && p.runway.includes('week window, now to +7 d') && p.runway.includes('resets ') && p.runway.includes('Now+2 d+4 d+6 d+7 d'), 'the runway lane, from now to +7 d with its reset: ' + p.runway);
    assert.deepEqual(p.subs, ['Limits, % left', 'Reset runway', 'Last 7 days', 'Recent sessions'], 'the sections, in order');
    assert.ok(/ tokens$/.test(p.tiles[0]) && /^(≈ \$[\d.,]+|—) at API list prices$/.test(p.tiles[1]), 'the range\'s tokens and ≈ cost: ' + p.tiles);
    assert.deepEqual([p.cli, p.acts], ['hrm run codex-main', ['Start', 'Start in folder…', '']], 'the command line, and Start, Start in folder… and ⋯ (an icon, named More actions)');
    assert.ok(p.folder.endsWith('.codex'), 'its folder: ' + p.folder);
    assert.deepEqual(p.remove, ['Hide main profile…', 'rgb(161, 39, 31)'], 'at the foot, in the danger colour (a main profile is hidden, not removed)');
    assert.ok(p.pills.includes('main') && p.next === p.pills.includes('Use next') && (!p.next || p.why.startsWith('Why this one:')), 'main, and Use next with its reason when it is the recommendation: ' + p.pills + ' / ' + p.why);
    assert.deepEqual(await paneRules(), { small: [], low: [], wide: false, above: [] }, 'nothing under 12 px, no control under 28 px, nothing wider than the pane');
    // the pane's ⋯ is the row's whole menu
    await click('[data-testid=pane-menu]');
    await $('.menu.acct-menu');
    assert.deepEqual(await exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent.trim())"), rowMenu, 'the same menu as the row\'s');
    await page.keyboard.press('Escape');
    for (const [brand, theme] of [['hm', 'dark'], ['vg', 'dark']]) {
      await exec('document.documentElement.dataset.brand = arguments[0]; document.documentElement.dataset.theme = arguments[1]', [brand, theme]);
      await sleep(300);
      await shot(`22-accounts-pane-${brand === 'vg' ? 'vektragrid-' : ''}${theme}`);
    }
    await exec("document.documentElement.dataset.brand = 'hm'; document.documentElement.dataset.theme = 'light'");
    // a logged-out account (the sandbox's claude-main): Log in is the primary, Start is disabled and says why
    await click('[data-testid=row-claude-main] .badge');
    await waitFor(async () => (await paneFacts()).label === 'claude-main', 'claude-main in the pane');
    const out = await exec(`const q = (t) => document.querySelector('#pane [data-testid=' + t + ']'), s = q('pane-start');
      return { primary: q('pane-primary').textContent.trim(), act: q('pane-primary').dataset.act, start: [s.textContent.trim(), s.disabled, s.title], pill: q('pane-out').textContent, why: q('pane-why').textContent.trim(), cli: q('pane-cli').textContent, limits: q('pane-limits').innerText.replace(/\\s+/g, ' ').trim(), runway: !!q('pane-runway') };`);
    assert.deepEqual([out.primary, out.act, out.start, out.pill], ['Log in', 'login', ['Start', true, 'Not logged in: log in first'], 'Logged out'], 'Log in is the primary; Start is disabled with the reason in its title');
    assert.deepEqual([out.why, out.cli, out.runway], ['Not logged in. Plan and limits are read after the first login.', 'hrm login claude-main', false], 'the banner says why, the command line is the one that works');
    assert.ok(out.limits.includes('5-hour Not read Log in to read it') && out.limits.includes('Week Not read Log in to read it'), 'unread limits are hatched meters that say Not read, with the reason: ' + out.limits);
    assert.deepEqual([(await paneFacts()).primaries, (await paneFacts()).tonal.filter((t) => t.startsWith('pane:'))], [[], ['pane:Log in']], 'one action in the pane');
    await page.keyboard.press('Escape');
    await gone('Esc closes the pane');
    assert.deepEqual([(await paneFacts()).hash, (await paneFacts()).current], ['#accounts?sel=claude-main', ['claude-main']], 'the selection stays in the address');
    assert.deepEqual(await rowOf(), before, 'and the rows have their actions again');
    // Back clears the selection (the second selection replaced the first in the history)
    await exec('history.back()');
    await hashIs('#accounts', 'Back clears the selection');
    // an expired login and a limit used up say so in the banner
    await withOps(async () => {
      await nav('#home');
      await nav('#accounts?sel=codex-main');
      await drawn('accounts');
      await click('[data-testid=row-codex-main] .badge');
      await hasText('[data-testid=pane-why]', 'Week used up. Back ');
      assert.equal((await text('[data-testid=tag-codex-main]')).trim(), 'Used up', 'and the row\'s state does');
      assert.ok(/^Back today \d\d:\d\d$/.test(await text('[data-testid=expect-codex-main]')), 'with when it is back');
      // three limit windows beside the pane: each on the row with its short name whole, each on its own line in the pane
      const lims = await exec("return [...document.querySelectorAll('[data-testid=row-codex-main] .lim[data-win]')].map((l) => [l.querySelector('.m-l').textContent + ' ' + l.querySelector('.m-v').textContent, l.querySelector('.m-l').scrollWidth > l.querySelector('.m-l').clientWidth])");
      assert.deepEqual(lims, [['Week 0% left', false], ['Fable 88% left', false], ['5 h 100% left', false]], 'the row\'s three limits in their columns, no name cut');
      assert.ok(/Week 0% .* Week · Fable 88% .* 5-hour 100% /.test((await text('[data-testid=pane-limits]')).replace(/\s+/g, ' ')), 'the pane\'s three windows: ' + (await text('[data-testid=pane-limits]')).replace(/\s+/g, ' '));
      const facts = await rowFacts();
      assert.deepEqual([facts.heights.every((h) => h >= 50 && h <= 74), facts.wrapped, facts.overlap], [true, [], []], 'and the rows still hold: nothing wrapped but the sentence, no column into the next: ' + JSON.stringify(facts));
    }, `if (op === 'state') { const soon = Date.now() + 3600e3, q = r.profiles.find((x) => x.name === 'codex-main').quota, t = q.tiers.find((x) => x.id === 'week'); t.used = 100; t.resets_at = soon;
      q.tiers.unshift({ id: 'session', label: '5-hour session', used: 0, resets_at: soon }); q.tiers.push({ id: 'week:fable', label: 'Week · Fable', used: 12, resets_at: soon }); }`);
    await withOps(async () => {
      await nav('#home');
      await nav('#accounts?sel=codex-main');
      await drawn('accounts');
      await hasText('[data-testid=pane-why]', 'Login expired. Plan and limits not read since ');
      await hasText('[data-testid=pane-primary]', 'Log in');
      assert.equal(await exec("return document.querySelector('[data-testid=pane-start]').title"), 'Its login has expired: log in first');
    }, "if (op === 'state') r.profiles.find((x) => x.name === 'codex-main').identity.needs_login = true;");
    // Enter on the selected row and the pane's Open go to the account's page
    await reopenAccounts();
    await click('[data-testid=row-codex-main] .badge');
    await $('#pane');
    await page.keyboard.press('Enter');
    await hashIs('#account?name=codex-main', 'Enter on the selected row opens the account');
    await exec('history.back()');
    await click('[data-testid=pane-open]');
    await hashIs('#account?name=codex-main', 'Open opens the account');
    await hasText('[data-testid=detail-name]', 'codex-main');
  });

  await test('detail pane: at Large text the pane of Accounts lies over the list instead of squeezing it, and the inspector of Sessions keeps its narrow form beside the list', async () => {
    const size = (v) => exec("return window.__TAURI__.core.invoke('call', { op: 'settings_set', args: { key: 'text_size', value: arguments[0] } }).then(() => import('./core.js')).then((c) => c.loadState())", [v]);
    await exec("localStorage.removeItem('hm.pane.sessions'); localStorage.removeItem('hm.pane.accounts')");
    try {
      await nav('#home');
      await nav(SES_HASH);
      await drawn('sessions');
      await $('#pane');
      const usual = await inspFacts();
      assert.deepEqual([usual.position, usual.width, usual.beside], ['static', 332, true], 'at the usual size: beside the list, 332 px');
      await size('large');
      await waitFor(async () => (await exec("return +getComputedStyle(document.documentElement).zoom")) === 1.12, 'Large');
      // (with the narrow Daybook rail both still fit at 1280; the window is too narrow for both at 1100, the smallest the design is checked at)
      await page.setViewportSize({ width: 1100, height: 800 });
      for (const [hash, name] of [[SES_HASH, 'sessions'], ['#accounts?sel=codex-main', 'accounts']]) {
        await nav(hash);
        await drawn(name);
        await $('#pane');
        if (name === 'sessions') {
          // Sessions: the design's narrow form (the 1100 picture): the inspector 312 px at the right, a row on two lines with the account under the title
          const big = await inspFacts();
          const row = await exec("const r = document.querySelector('.a-srow'), b = (e) => e.getBoundingClientRect(), z = document.documentElement.currentCSSZoom || 1, s = document.getElementById('sheet'); return { h: Math.round(b(r).height / z), under: b(r.querySelector('.a-acct')).top >= b(r.querySelector('.a-title')).bottom - 2, wide: s.scrollWidth - s.clientWidth }");
          assert.deepEqual([big.position, big.width, big.beside], ['static', 312, true], 'sessions: the inspector stays beside the list, 312 px: ' + JSON.stringify(big));
          assert.ok(big.list >= 420 && row.wide <= 0, 'sessions: the list keeps a readable width and nothing is wider than the page: ' + big.list + ', ' + row.wide);
          assert.ok(row.h === 54 && row.under, 'sessions: a row is two lines, the account under the title: ' + JSON.stringify(row));
        } else {
          const big = await paneFacts();
          assert.ok(big.sheet - 380 < 560, name + ': too narrow for both: ' + big.sheet);
          assert.deepEqual([big.position, big.list, big.width, big.edges], ['absolute', big.sheet, 380, [0, 0, 0]], name + ': the pane lies over the list from the right, and the list keeps its width');
        }
        assert.deepEqual(await paneRules(), { small: [], low: [], wide: false, above: [] }, name + ': the pane holds at this size');
        await shot(`23-${name}-pane-large`);
        await page.keyboard.press('Escape');
        await gone(name + ': Esc closes it');
        await exec('localStorage.removeItem(arguments[0])', ['hm.pane.' + name]);
      }
    } finally { await page.setViewportSize({ width: 1280, height: 800 }); await size('comfortable'); await nav('#home'); }
  });

  await test('the tray popup loads the limits alone: none of the Sessions, Projects, Computers, resume or restore modules; Accounts still exports the shared names', async () => {
    // the popup's own page, loaded in a frame of this window: what it fetched is what its window loads
    const loaded = await exec(`return new Promise((done, fail) => { const f = document.createElement('iframe'); f.hidden = true; f.src = 'limits.html';
      f.onload = () => setTimeout(() => { const names = f.contentWindow.performance.getEntriesByType('resource').map((e) => e.name.split('/').pop().split('?')[0]); f.remove(); done(names); }, 800);
      f.onerror = () => fail(new Error('limits.html did not load')); document.body.append(f); })`);
    for (const need of ['popup.js', 'limits.js', 'core.js', 'lib.js']) assert.ok(loaded.includes(need), need + ' is loaded: ' + loaded);
    for (const none of ['sessions.js', 'projects.js', 'computers.js', 'resume.js', 'restore.js', 'accounts.js', 'pane.js']) assert.ok(!loaded.includes(none), none + ' is not loaded by the popup: ' + loaded);
    const missing = await exec("return import('./accounts.js').then((a) => ['TOOL', 'money', 'fmtDuration', 'fmtAbsoluteReset', 'showUsed', 'acctView', 'accountViews', 'eligible', 'w5of', 'wkof', 'metricsOf', 'winTrack', 'trayHtml', 'drawTray'].filter((n) => a[n] === undefined))");
    assert.deepEqual(missing, [], 'the names other modules import from accounts.js are still there');
    assert.ok(await exec("return Promise.all([import('./accounts.js'), import('./limits.js')]).then(([a, l]) => a.metricsOf === l.metricsOf && a.drawTray === l.drawTray)"), 'and they are the limits module\'s');
    // a picture of the popup at its window's size (main.rs sizes it by the number of accounts), for the eye: the tray window itself is outside this page's reach
    const [tall, needs, tray] = await exec(`return new Promise((done) => { const f = document.createElement('iframe'); f.id = 'popup-shot'; f.src = 'limits.html';
      f.style.cssText = 'position:fixed;left:0;top:0;width:372px;height:100%;border:0;z-index:99999;background:#000';
      f.onload = () => setTimeout(() => { const d = f.contentDocument, cards = [...d.querySelectorAll('.tray-ring-card')]; done([90 + Math.max(1, cards.length) * 46, d.querySelector('.tray-rings-grid').getBoundingClientRect().bottom + 12,
        { n: cards.length, rows: [...new Set(cards.map((c) => Math.round(c.getBoundingClientRect().height)))], tops: new Set(cards.map((c) => Math.round(c.getBoundingClientRect().left))).size, meters: d.querySelectorAll('.tray-ring-card .meter.row').length, words: cards.filter((c) => !c.querySelector('.meter')).map((c) => c.querySelector('.sub').textContent), title: d.querySelector('.tray-title').textContent.trim(), wide: d.documentElement.scrollWidth - d.documentElement.clientWidth }]); }, 800); document.body.append(f); })`);
    await page.screenshot({ path: path.join(shots, 'tray-popup.png'), clip: { x: 0, y: 0, width: 372, height: tall } });
    await exec("document.querySelector('#popup-shot').remove()");
    assert.ok(needs <= tall, 'the list fits the height main.rs gives the tray window (90 + 46 an account): ' + needs + ' of ' + tall + ' ' + JSON.stringify(tray));
    // the Daybook popup: an account to a line, each 42 px, its week as a block meter, or the words that say why there is none
    assert.deepEqual([tray.rows, tray.tops, tray.wide <= 0], [[42], 1, true], 'an account to a line, 42 px each, nothing wider than the window: ' + JSON.stringify(tray));
    assert.ok(tray.meters >= 1 && tray.meters + tray.words.length === tray.n && tray.words.every((w) => /Sign in to read its limits|Pay per use|No plan limits|Limits not read|Daily cap/.test(w)), 'a meter, or the reason in words: ' + JSON.stringify(tray));
    assert.ok(new RegExp('^Limits, ' + tray.n + ' accounts?$').test(tray.title), 'the title counts the accounts: ' + tray.title);
  });

  await test('a click that only changes what is shown asks the backend nothing: a step unfolded in a session, an Accounts group folded, a tool chosen', async () => {
    await nav('#session?profile=claude-main&id=s-main-1');
    await hasText('[data-testid=session-title]', 'Longhorn');
    await drawn('the session');
    await withOps(async () => {
      const step = '[data-testid=chat] .a-step:has(.a-bad) [data-act=step-open]';
      assert.deepEqual(await asks(step), [], 'unfolding a step reads nothing');
      await hasText('[data-testid=chat]', 'connection closed');
      assert.deepEqual(await asks('[data-testid=mode-failed]'), [], 'nor does choosing Failed');
      await waitFor(async () => !(await text('[data-testid=chat]')).includes('values-staging.yaml'), 'Failed lists only the failed command');
      assert.deepEqual(await asks('[data-testid=mode-all]'), [], 'nor All');
      await hasText('[data-testid=chat]', 'values-staging.yaml');
      assert.deepEqual(await asks(step), [], 'nor folding the step again');
      await waitFor(async () => !(await text('[data-testid=chat]')).includes('connection closed'), 'folded again');
      await nav('#accounts');
      await drawn('accounts');
      await $('[data-testid=row-codex-main]');
      const fold = '[data-testid=group-codex] [data-act=acct-fold]';
      assert.deepEqual(await asks(fold), [], 'folding a group reads nothing');
      await waitFor(async () => !(await exec("return !!document.querySelector('[data-testid=row-codex-main]')")), 'Codex folded');
      assert.deepEqual(await asks(fold), [], 'nor does opening it again');
      await $('[data-testid=row-codex-main]');
      // (the charts panel that folded under the list is Usage's page now: nothing of it is left here to fold)
      assert.ok(!(await exec("return !!document.querySelector('[data-act=acct-fold][data-h=charts]')")), 'no charts panel on Accounts');
      assert.deepEqual(await asks('[data-testid=chip-codex]'), [], 'nor choosing a tool');
      await waitFor(async () => (await exec("return document.querySelectorAll('[data-testid=accounts-table] .tool-group-card').length")) === 1, 'only Codex');
      assert.deepEqual(await asks('[data-testid=chip-all]'), [], 'or every tool again');
    });
  });

  await test('Refresh limits reads live for every tool the core can ask (Claude Code and Antigravity) and falls back to the general refresh for the others', async () => {
    await nav('#accounts');
    await drawn('accounts');
    const kinds = await exec("return import('./core.js').then((c) => Object.fromEntries(c.S.state.profiles.map((p) => [p.name, p.harness + ' ' + p.kind])))");
    assert.deepEqual([kinds['claude-main'], kinds['agy-main'], kinds['codex-main']], ['claude subscription', 'agy subscription', 'codex subscription']);
    // (the reads themselves are answered here: the sandbox's tools have no live limits to give)
    await withOps(async () => {
      const refresh = async (name) => {
        await sleep(300);
        await ops();
        await exec("const b = document.createElement('button'); b.dataset.act = 'limits-refresh'; b.dataset.name = arguments[0]; b.hidden = true; document.body.append(b); b.click(); b.remove();", [name]);
        return waitFor(async () => { const o = (await ops()).filter((x) => x.startsWith('quota_live') || x === 'refresh'); return o.length ? o : null; }, 'a read of the limits of ' + name);
      };
      assert.deepEqual(await refresh('claude-main'), ['quota_live:claude-main'], 'Claude Code: read live');
      assert.deepEqual(await refresh('agy-main'), ['quota_live:agy-main'], 'Antigravity: read live too');
      assert.deepEqual(await refresh('codex-main'), ['refresh'], 'Codex: the general refresh');
    }, '', "if (op === 'quota_live') return { tiers: [], fetched_at: Date.now() }; if (op === 'refresh') return { new_rows: 0, quota_errors: [] };");
    await nav('#home');
  });

  await test('MCP servers: add, write to tools, edit as JSON, search, and import from apps', async () => {
    const claudeMcp = () => JSON.parse(fs.readFileSync(path.join(home, '.claude.json'), 'utf8')).mcpServers || {};
    await nav('#mcp');
    await $('[data-testid=mcp-row-pre]');
    assert.ok(await exec(`return document.querySelector('[data-testid=t-mcp-pre-claude]').checked`), 'read from .claude.json at launch, ticked for Claude Code');
    await nav('#mcp');
    await click('[data-testid=mcp-add]');
    await $('[data-testid=mcp-form]');
    await type('[data-testid=mc-name]', 'fs');
    await type('[data-testid=mc-cmd]', 'npx');
    const args = ['-y', '@modelcontextprotocol/server-filesystem', 'C:\\work'];
    for (let i = 0; i < args.length; i++) { await click('[data-testid=mc-add-arg]'); await type(`[data-testid=mc-arg-${i}]`, args[i]); }
    await click('[data-testid=mc-add-env]');
    await type('[data-kv=env][data-p="0"]', 'ROOT');
    await type('[data-kv=env][data-p="1"]', 'C:\\work');
    assert.equal(await exec(`return document.querySelector('[data-kv=env][data-p="1"]').type`), 'password', 'values hidden until asked');
    // a new server is written to Claude Code unless unticked
    assert.ok(await exec(`return document.querySelector('[data-testid=mc-to-claude]').checked`));
    await click('[data-testid=mc-save]');
    await waitFor(() => JSON.stringify(claudeMcp().fs) === JSON.stringify({ type: 'stdio', command: 'npx', args, env: { ROOT: 'C:\\work' } }), 'fs in .claude.json, with its arguments and env');
    await waitFor(async () => !(await exec("return !!document.querySelector('#dialog-root .modal-card')")), 'the dialog closed');
    await click('[data-testid=t-mcp-fs-codex]');
    await waitFor(() => fs.readFileSync(path.join(home, '.codex', 'config.toml'), 'utf8').includes('[mcp_servers.fs]'), 'fs in config.toml');
    await shot('11-mcp');
    await waitFor(async () => (await exec(`const t = document.querySelector('[data-testid=mcp-matrix]'); return t.tHead.rows[0].cells[document.querySelector('[data-testid=t-mcp-fs-codex]').closest('td').cellIndex].title`)) === 'Codex: 1', 'the Codex count follows the tick');
    await click('[data-testid=t-mcp-fs-codex]');
    await waitFor(() => !fs.readFileSync(path.join(home, '.codex', 'config.toml'), 'utf8').includes('[mcp_servers.fs]'), 'fs removed from config.toml');
    // edit as JSON: the form's server comes out as Claude Code writes it, and goes back in
    await click('[data-testid=mcp-edit-fs]');
    await $('[data-testid=mcp-form]');
    await click('[data-testid=mc-mode-json]');
    await $('[data-testid=mc-json]');
    const json = JSON.parse(await exec(`return document.querySelector('[data-testid=mc-json]').value`));
    assert.deepEqual(json.args, args);
    await page.fill('[data-testid=mc-json]', JSON.stringify({ ...json, args: ['-y', '@modelcontextprotocol/server-filesystem', 'D:\\data'] }));
    await shot('11b-mcp-json');
    await click('[data-testid=mc-save]');
    await waitFor(() => claudeMcp().fs && claudeMcp().fs.args[2] === 'D:\\data', 'edited in .claude.json');
    // a command with no arguments: the page still draws
    await click('[data-testid=mcp-add]');
    await type('[data-testid=mc-name]', 'solo');
    await type('[data-testid=mc-cmd]', 'mcp-solo');
    await click('[data-testid=mc-save]');
    await $('[data-testid=t-mcp-solo-claude]');
    // the top bar's search narrows the list as you type
    await type('[data-testid=find]', 'solo');
    await waitFor(async () => exec(`return !document.querySelector('[data-testid=mcp-row-fs]') && !!document.querySelector('[data-testid=mcp-row-solo]')`), 'only solo shown');
    await type('[data-testid=find]', '');
    // import from apps reads the tools again; the info dialog says which file of each tool holds a server
    await click('[data-testid=mcp-import]');
    await hasText('#toast', 'No new MCP servers found');
    await click('[data-testid=mcp-info-fs]');
    await hasText('[data-testid=mcp-info]', '.claude.json');
    await hasText('[data-testid=mcp-info]', 'config.toml');
    await hasText('[data-testid=mcp-info]', 'written');
    await shot('11c-mcp-info');
    await click('.dlg .dh [data-act=dialog-close]');
    // thirty servers more in Claude Code's file: the list pages at 25
    const cj = JSON.parse(fs.readFileSync(path.join(home, '.claude.json'), 'utf8'));
    for (let i = 0; i < 30; i++) cj.mcpServers[`bulk-${String(i).padStart(2, '0')}`] = { type: 'stdio', command: 'mcp-bulk' };
    fs.writeFileSync(path.join(home, '.claude.json'), JSON.stringify(cj));
    await click('[data-testid=mcp-import]');
    await $('[data-testid=mcp-next]:not([disabled])');
    const onPage = () => exec("return document.querySelectorAll('[data-testid=mcp-matrix] tbody tr[data-key]').length");
    assert.equal(await onPage(), 25, '25 on the first page');
    await click('[data-testid=mcp-next]');
    await waitFor(async () => (await onPage()) === 8, 'the rest on the second page');
    await select('[data-testid=mcp-per]', '50');
    await waitFor(async () => (await onPage()) === 33 && !(await exec("return !!document.querySelector('[data-testid=mcp-next]:not([disabled])')")), 'one page at 50');
  });

  await test('skills: install from a folder and link into Codex', async () => {
    await nav('#skills');
    await click('[data-testid=skill-install]');
    await type('[data-testid=sk-src]', path.join(home, 'my-skill'));
    await click('[data-testid=sk-save]');
    await click('[data-testid=t-skill-my-skill-codex]');
    await waitFor(() => fs.existsSync(path.join(home, '.codex', 'skills', 'my-skill', 'SKILL.md')), 'skill linked into codex');
    await shot('12-skills');
    // the column header: every skill shown, into OpenCode in one go, then out again
    await click('[data-testid=skill-bulk-opencode]');
    await waitFor(() => fs.existsSync(path.join(home, '.config', 'opencode', 'skills', 'my-skill', 'SKILL.md')), 'every skill linked into OpenCode');
    await waitFor(async () => exec("return document.querySelector('[data-testid=t-skill-my-skill-opencode]').checked"), 'the row shows the tick');
    await click('[data-testid=skill-bulk-opencode]');
    await waitFor(() => !fs.existsSync(path.join(home, '.config', 'opencode', 'skills', 'my-skill', 'SKILL.md')), 'and unlinked again');
  });

  await test('skills: folders in the store that the list lacks show as Not managed, and Manage adds them', async () => {
    write(path.join(home, '.agents', 'skills', 'loose', 'SKILL.md'), '---\nname: loose\ndescription: Put here by hand\n---\n');
    await nav('#home');
    await nav('#skills');
    await $('#sk-unmanaged [data-testid=skill-row-loose]');
    await hasText('#sk-unmanaged', 'Not managed');
    await hasText('[data-testid=skill-row-loose]', 'Put here by hand');
    await click('[data-testid=skill-adopt-loose]');
    await waitFor(async () => (await exec("return !document.querySelector('#sk-unmanaged [data-testid=skill-row-loose]') && !!document.querySelector('[data-testid=skill-row-loose]')")), 'managed now');
    await click('[data-testid=t-skill-loose-codex]');
    await waitFor(() => fs.existsSync(path.join(home, '.codex', 'skills', 'loose', 'SKILL.md')), 'and linked into Codex');
    // Claude Code already has its own copy of loose: the sync leaves it alone and offers to replace it with the link
    write(path.join(home, '.claude', 'skills', 'loose', 'SKILL.md'), 'an older copy, kept by hand');
    await click('[data-testid=t-skill-loose-claude]');
    await $('[data-testid=notice-act]');
    await click('[data-testid=notice-act]');
    await click('#confirm-ok');
    await waitFor(() => fs.existsSync(path.join(home, '.claude', 'skills', '.hrm-backup', 'loose', 'SKILL.md')), 'the copy moved into .hrm-backup');
    await waitFor(() => fs.lstatSync(path.join(home, '.claude', 'skills', 'loose')).isSymbolicLink(), 'and the shared copy is linked there');
    // thirty more folders managed at once: the list pages at 25, and the search narrows across pages
    for (let i = 0; i < 30; i++) write(path.join(home, '.agents', 'skills', `bulk-${String(i).padStart(2, '0')}`, 'SKILL.md'), `---
name: bulk-${i}
description: Bulk skill ${i}
---
`);
    await nav('#home');
    await nav('#skills');
    await click('[data-testid=skill-adopt-all]');
    await $('[data-testid=sk-next]:not([disabled])');
    const onPage = () => exec("return document.querySelectorAll('[data-testid=skill-matrix] tbody tr[data-key]').length");
    assert.equal(await onPage(), 25, '25 on the first page');
    await click('[data-testid=sk-next]');
    await waitFor(async () => (await onPage()) < 25, 'the rest on the second page');
    await select('[data-testid=sk-per]', '50');
    await waitFor(async () => (await onPage()) > 25 && !(await exec("return !!document.querySelector('[data-testid=sk-next]:not([disabled])')")), 'one page at 50');
    await type('[data-testid=find]', 'bulk-07');
    await waitFor(async () => (await onPage()) === 1, 'the search narrows to one');
    await page.fill('[data-testid=find]', '');
    await exec(`document.getElementById('find').dispatchEvent(new Event('input'))`);
  });

  await test('skills: Discover lists the skills of each repository and installs one into the store', async () => {
    await nav('#skills');
    // a local skill for the source filter below, when this test runs on its own
    if (!(await exec("return !!document.querySelector('[data-testid=skill-row-my-skill]')"))) {
      await click('[data-testid=skill-install]');
      await type('[data-testid=sk-src]', path.join(home, 'my-skill'));
      await click('[data-testid=sk-save]');
      await $('[data-testid=skill-row-my-skill]');
    }
    await click('[data-testid=sk-tab-discover]');
    await hasText('[data-testid=discover]', 'Says hello in every language');
    await hasText('[data-testid=discover]', 'Reviews a change line by line');
    // three default repositories, one download each
    assert.equal(codeloadHits.filter((u) => u.includes('/zip/')).length, 3, 'one download per repository: ' + codeloadHits);
    await type('[data-testid=dc-search]', 'review');
    await waitFor(async () => exec(`return !document.querySelector('[data-testid=dc-hello]') && !!document.querySelector('[data-testid=dc-review]')`), 'search narrows the list');
    await page.fill('[data-testid=dc-search]', '');
    await exec(`document.querySelector('[data-testid=dc-search]').dispatchEvent(new Event('input'))`);
    await click('[data-testid=dc-install-hello]');
    await waitFor(() => fs.existsSync(path.join(home, '.agents', 'skills', 'hello', 'SKILL.md')), 'installed into the store');
    await waitFor(() => fs.existsSync(path.join(home, '.claude', 'skills', 'hello', 'SKILL.md')), 'and linked into Claude Code');
    await shot('12b-skills-discover');
    // Installed shows it with its source and description; a source filter and search narrow the list
    await click('[data-testid=sk-tab-installed]');
    await hasText('[data-testid=skill-row-hello]', 'anthropics/skills');
    await hasText('[data-testid=skill-row-hello]', 'Says hello in every language');
    await select('#sk-filter', 'Local');
    await waitFor(async () => exec(`return !document.querySelector('[data-testid=skill-row-hello]') && !!document.querySelector('[data-testid=skill-row-my-skill]')`), 'filtered to local skills');
    await select('#sk-filter', '');
    // a newer version at the source shows Update, which installs it
    write(path.join(repoDir, 'skills', 'hello', 'SKILL.md'), '---\nname: hello\ndescription: Says hello, now louder\n---\nHELLO.');
    execFileSync('pwsh', ['-NoProfile', '-Command', `Compress-Archive -Path '${repoDir}' -DestinationPath '${repoZip}' -Force`]);
    await click('[data-testid=skill-check]');
    await click('[data-testid=skill-update-hello]');
    await waitFor(() => fs.readFileSync(path.join(home, '.agents', 'skills', 'hello', 'SKILL.md'), 'utf8').includes('HELLO.'), 'updated in the store');
    await hasText('[data-testid=skill-row-hello]', 'now louder');
  });

  await test('skills: one line above the matrix, and it and the tools\' header stay in view while the rows scroll', async () => {
    await nav('#skills');
    await $('[data-testid=skill-line]');
    // enough rows to scroll, when this test runs on its own
    if ((await exec("return document.querySelectorAll('[data-testid=skill-matrix] tbody tr[data-key]').length")) < 20) {
      for (let i = 0; i < 24; i++) write(path.join(home, '.agents', 'skills', `tall-${String(i).padStart(2, '0')}`, 'SKILL.md'), `---\nname: tall-${i}\ndescription: Tall skill ${i}\n---\n`);
      await nav('#home');
      await nav('#skills');
      await click('[data-testid=skill-adopt-all]');
      await waitFor(async () => (await exec("return document.querySelectorAll('[data-testid=skill-matrix] tbody tr[data-key]').length")) >= 20, 'the skills managed');
    }
    // the store's folder, the source, the pager and the rows a page: one line at 1280, under the head
    const line = await exec(`const l = document.querySelector('[data-testid=skill-line]'), kids = [...l.children].filter((e) => e.getBoundingClientRect().width);
      return { mids: kids.map((e) => { const r = e.getBoundingClientRect(); return Math.round(r.top + r.height / 2); }), has: ['[data-testid=sk-tab-installed]', '.mono', '#sk-filter', '[data-testid=sk-next]', '[data-testid=sk-per]'].map((s) => !!l.querySelector(s)),
        between: [[...document.querySelectorAll('#sheet .page-body > *')].indexOf(l.closest('.panel-card')), [...l.parentElement.children].filter((e) => !e.matches('.b-sr')).indexOf(l)].join(), pagers: document.querySelectorAll('[data-testid=sk-next]').length, wide: l.scrollWidth <= l.clientWidth };`);
    assert.ok(Math.max(...line.mids) - Math.min(...line.mids) <= 1 && line.wide, 'one line: ' + JSON.stringify(line));
    assert.deepEqual(line.has, [true, true, true, true, true], 'Installed or Discover, the store\'s folder, the source, the pager, the rows a page');
    assert.equal(line.between, '2,0', 'the line is the first of the panel that comes right after the head and the tabs');
    assert.equal(line.pagers, 1, 'one pager');
    // scrolled to the end of the list: the line is at the top of the page, the tools' header right under it, nothing over it
    await exec("const s = document.getElementById('sheet'); s.scrollTop = s.scrollHeight");
    const d = await exec(`const sheet = document.getElementById('sheet'), s = sheet.getBoundingClientRect(), one = document.querySelector('[data-testid=skill-line]').getBoundingClientRect();
      const ths = [...document.querySelectorAll('[data-testid=skill-matrix] thead th.b-tool-cell')], r = ths[0].getBoundingClientRect(), rows = [...document.querySelectorAll('[data-testid=skill-matrix] tbody tr')];
      const at = (th) => { const b = th.getBoundingClientRect(), e = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); return !!(e && e.closest('thead')); };
      return { scrolled: sheet.scrollTop, oneTop: one.top - s.top, thTop: r.top - one.bottom, seen: ths.map(at), labels: ths.map((t) => t.dataset.label), boxes: ths.every((t) => t.querySelector('[data-act=skill-bulk]').getBoundingClientRect().bottom <= s.bottom),
        lastIn: rows[rows.length - 1].getBoundingClientRect().bottom <= s.bottom + 1, firstGone: rows[0].getBoundingClientRect().bottom < r.bottom };`);
    assert.ok(d.scrolled > 300 && d.firstGone && d.lastIn, 'scrolled to the last row: ' + JSON.stringify(d));
    assert.ok(Math.abs(d.oneTop) <= 1, 'the line stays at the top of the page: ' + d.oneTop);
    assert.ok(Math.abs(d.thTop) <= 1, 'the header stays right under it: ' + d.thTop);
    assert.ok(d.seen.length >= 2 && d.seen.every(Boolean) && d.boxes, 'every tool\'s name and its tick are in view, with nothing over them: ' + d.seen);
    assert.ok(d.labels.includes('Claude Code') && d.labels.includes('Codex'), 'the columns keep their names: ' + d.labels);
    await shot('12c-skills-scrolled');
    await exec("document.getElementById('sheet').scrollTop = 0");
  });

  await test('apps: each tool with its path and version, and Update runs its installer in a terminal', async () => {
    // Claude Code as npm installs it: <prefix>\claude.exe beside <prefix>\node_modules\@anthropic-ai\claude-code
    write(path.join(bin, 'node_modules', '@anthropic-ai', 'claude-code', 'package.json'), JSON.stringify({ name: '@anthropic-ai/claude-code', version: '2.1.300' }));
    await nav('#apps');
    await hasText('[data-testid=app-claude]', '2.1.300');
    await hasText('[data-testid=app-claude]', path.join(bin, 'claude.exe'));
    // a tool outside npm: its version comes from --version; how each was installed is read from where it sits
    await hasText('[data-testid=app-codex]', '1.0.0');
    await hasText('[data-testid=app-kind-claude]', 'npm');
    await hasText('[data-testid=app-kind-codex]', 'manual');
    await shot('16-apps');
    await click('[data-testid=app-update-claude]');
    await waitFor(() => readLines(termLog).some((t) => t.shell && t.shell.startsWith('npm install -g @anthropic-ai/claude-code@latest')), 'the npm update runs in a terminal');
  });

  await test('prompts: write a prompt into the tool file, keeping the old content', async () => {
    write(path.join(home, '.codex', 'AGENTS.md'), 'hand-written instructions');
    await nav('#prompts');
    await click('[data-testid=prompt-tabs] [data-v=codex]');
    await $('[data-testid=prompt-tabs] .on[data-v=codex]');
    await click('[data-testid=prompt-new]');
    await type('#pr-body', 'Be brief and cite files.');
    await click('[data-testid=prompt-enable]');
    await waitFor(() => fs.readFileSync(path.join(home, '.codex', 'AGENTS.md'), 'utf8') === 'Be brief and cite files.', 'AGENTS.md written');
    assert.ok(JSON.parse(hrm('prompts', 'list', '--json')).some((p) => p.body === 'hand-written instructions'), 'old content saved first');
    await shot('13-prompts');
  });

  await test('prompts: the switch adds a short block on using hrm to the end of every account\'s prompt file, and takes it out again; the text above it is not changed', async () => {
    const agents = () => fs.readFileSync(path.join(home, '.codex', 'AGENTS.md'), 'utf8');
    await nav('#prompts');
    await click('[data-testid=prompt-tabs] [data-v=codex]');
    await $('[data-testid=prompt-tabs] .on[data-v=codex]');
    assert.equal(await exec("return document.querySelector('[data-testid=agent-hint]').checked"), false, 'off until asked for');
    await click('[data-testid=agent-hint]');
    await waitFor(() => agents().includes('<!-- hrm:accounts:start -->'), 'the block is in AGENTS.md');
    const on = agents();
    assert.ok(on.startsWith('Be brief and cite files.\n\n<!-- hrm:accounts:start -->') && on.includes('hrm list --refresh --json') && on.endsWith('<!-- hrm:accounts:end -->\n'), on);
    assert.equal(hrm('settings', 'agent_hint').trim(), 'true');
    // the enabled prompt is still the file's text: the block is not part of it
    await nav('#home'); await nav('#prompts'); await drawn('prompts');
    await waitFor(() => exec("return document.querySelector('[data-testid=agent-hint]').checked && /In the file/.test(document.querySelector('.b-prompt-list').textContent) && !/differs from the file/.test(document.querySelector('.b-prompt-list').textContent)"), 'the prompt reads as in the file');
    assert.ok(JSON.parse(hrm('prompts', 'list', '--json')).every((p) => !p.body.includes('hrm:accounts')), 'no saved prompt holds the block');
    await shot('13b-prompts-hrm-block');
    await click('[data-testid=agent-hint]');
    await waitFor(() => agents() === 'Be brief and cite files.', 'the file is the prompt alone again');
    assert.equal(hrm('settings', 'agent_hint').trim(), 'false');
  });

  await test('the list and setup pages keep the 1.10 rules: controls at least 28 px tall, one primary a screen, the head\'s actions on one row at 1280', async () => {
    // a prompt chosen in its editor, so System prompts is measured in the state with the most buttons
    await nav('#prompts');
    await drawn('prompts');
    if (await exec("return !!document.querySelector('[data-act=prompt-sel][data-testid]')")) { await click('[data-act=prompt-sel][data-testid]'); await $('#pr-body'); }
    for (const h of ['#sessions?days=all', '#session?profile=claude-main&id=s-main-1', '#sessions?list=projects&days=all', '#mcp', '#skills', '#prompts', '#routing', '#apps', '#cli']) {
      if (h !== '#prompts') { await nav(h); await drawn(h); }
      const d = await exec(`const sheet = document.getElementById('sheet'), box = (e) => e.getBoundingClientRect(), seen = (e) => box(e).width > 0 && box(e).height > 0;
        // what a pointer presses: a segmented choice counts as its frame; a tick box, a tag chip (20 px, in a line of text),
        // the tag button (drawn at 24, pressed over 30) and the shared "← Back" line are not measured here
        const low = [...sheet.querySelectorAll('button, select, summary, a[href], input:not([type=checkbox]):not([type=radio]), textarea')].filter(seen)
          .filter((e) => !e.matches('a.a-tag, .a-tagbtn, .back-chip, .crumb a')).map((e) => [e, box(e.closest('.seg') || e).height]).filter(([, hgt]) => hgt < 28)
          .map(([e, hgt]) => (e.dataset.testid || e.dataset.act || e.className || e.tagName) + ' ' + hgt.toFixed(1));
        const primary = new Set([...sheet.querySelectorAll('.btn.primary, .btn-primary')].filter(seen).map((b) => b.closest('.a-split') || b));
        const acts = [...sheet.querySelectorAll('.page-head .actions button')].filter(seen);
        return { low: [...new Set(low)], primary: primary.size, rows: new Set(acts.map((b) => Math.round(box(b).top + box(b).height / 2))).size, acts: acts.length, wide: sheet.scrollWidth - sheet.clientWidth, w: window.innerWidth };`);
      assert.equal(d.w, 1280);
      assert.deepEqual(d.low, [], `${h}: controls under 28 px`);
      assert.ok(d.primary <= 1, `${h}: at most one primary button on the page, not ${d.primary}`);
      assert.ok(d.rows <= 1, `${h}: the head's ${d.acts} actions on one row`);
      assert.ok(d.wide <= 0, `${h}: nothing wider than the page (${d.wide} px)`);
      // the same page in the VektraGrid theme, dark and light, for review (only the attributes the stylesheet reads
      // are changed, and put back: no setting is written)
      const name = h.includes('list=projects') ? 'projects' : h.slice(1).split('?')[0];
      for (const theme of ['dark', 'light']) {
        await exec("document.documentElement.dataset.brand = 'vg'; document.documentElement.dataset.theme = arguments[0]; return document.fonts.ready.then(() => 1)", [theme]);
        await sleep(150);
        await shot(`30-vg-${theme}-${name}`);
        // OpenCode's icon is black as a file: one shared rule shows it in white on a dark theme, wherever it is drawn
        const oc = await exec("const i = document.querySelector('#sheet img.ticon[src$=\"opencode.svg\"]'); return i ? getComputedStyle(i).filter : ''");
        if (oc) assert.equal(oc, theme === 'dark' ? 'invert(1)' : 'none', `${h}: the OpenCode icon on a ${theme} theme`);
      }
      await exec("document.documentElement.dataset.brand = 'hm'; document.documentElement.dataset.theme = 'light'");
    }
  });

  await test('refresh says what it did, and why Claude limits stay old while Live is off', async () => {
    await nav('#accounts');
    await click('[data-act=refresh-now]');
    await waitFor(async () => /new record|up to date/.test(await exec(`return document.getElementById('toast').textContent`)), 'refresh reported');
    // a logged-in Claude account whose saved limits are 7 hours old, with Live off
    const msg = await exec(`return import('./core.js').then((m) => {
      const keep = m.S.state;
      m.S.state = { live_quota: false, profiles: [{ harness: 'claude', kind: 'subscription', identity: { logged_in: true }, quota: { fetched_at: Date.now() - 7 * 3600e3 } }] };
      const live = m.refreshText({ new_rows: 1, quota_errors: [] });
      m.S.state.live_quota = true;
      const on = m.refreshText({ new_rows: 0, quota_errors: [] });
      m.S.state = keep;
      return [live, on];
    })`);
    assert.ok(msg[0].startsWith('1 new record.') && msg[0].includes('Turn on Live Claude and Grok limits'), msg[0]);
    assert.equal(msg[1], 'Usage is up to date.');
  });

  await test('backups: back up, lose a skill folder, restore it; export to a file; the interval saves on change', async () => {
    await nav('#settings?tab=backups');
    await click('[data-testid=backup-now]');
    await $('[data-testid=backup-Manual]');
    const sk = path.join(home, '.agents', 'skills', 'my-skill');
    assert.ok(fs.existsSync(path.join(sk, 'SKILL.md')));
    fs.rmSync(sk, { recursive: true, force: true });
    await click('[data-testid=restore-Manual]');
    await click('#confirm-ok');
    await waitFor(() => fs.existsSync(path.join(sk, 'SKILL.md')), 'the skill folder is back');
    await $('[data-testid="backup-Before restore"]');
    const out = path.join(sb, 'exported-backup.zip');
    await exec('window.__TAURI__.dialog.save = async () => arguments[0]', [out]);
    await click('[data-testid=backup-export]');
    await waitFor(() => fs.existsSync(out) && fs.statSync(out).size > 200, 'exported');
    await click('[data-testid=st-bkhours] [data-v="6"]');
    await waitFor(() => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).backup_hours === 6, 'the interval saved');
    await shot('14b-backups');
  });

  await test('appearance: dark theme, limits as used, and a hidden tool left out of the pages', async () => {
    await nav('#settings');
    await click('[data-testid=st-theme] button[data-v=dark]');
    await waitFor(async () => (await exec(`return getComputedStyle(document.body).backgroundColor`)) === 'rgb(22, 22, 29)', 'the page turns to night');
    await shot('17-dark-settings');
    await nav('#accounts');
    await $('[data-testid=accounts-table]');
    await shot('17b-dark-accounts');
    await nav('#home');
    await $('[data-testid=activity]');
    await sleep(600);
    await shot('17c-dark-overview');
    await exec("document.querySelector('[data-testid=pick-up]').scrollIntoView()");
    await shot('17d-dark-today-pick-up');
    await exec("document.querySelector('[data-testid=activity]').closest('#sheet').scrollTop = 0");
    await exec("document.querySelector('[data-testid=activity]').scrollIntoView()");
    await shot('17e-dark-overview-panels');
    // every other page in dark, to compare with the dark design pages
    for (const [h, n] of [['#account?name=claude-main', 'account'], ['#sessions?list=projects', 'projects'], ['#sessions', 'sessions'], ['#session?profile=claude-main&id=s-main-1', 'session'],
      ['#computers', 'computers'], ['#routing', 'routing'], ['#mcp', 'mcp'], ['#skills', 'skills'], ['#prompts', 'prompts'], ['#apps', 'apps'], ['#cli', 'cli']]) {
      await nav(h);
      await drawn(n);
      await sleep(500);
      await shot('18-dark-' + n);
    }
    await nav('#settings');
    await $('[data-testid=sec-appearance]');
    await click('[data-testid=st-theme] button[data-v=light]');
    await waitFor(async () => (await exec(`return getComputedStyle(document.body).backgroundColor`)) === 'rgb(229, 230, 238)', 'light again');
    // the VektraGrid theme: ivory ground, EB Garamond headings from the app's own font file; Harness again after
    await click('[data-testid=st-brand] button[data-v=vg]');
    await waitFor(async () => (await exec(`return getComputedStyle(document.body).backgroundColor`)) === 'rgb(239, 233, 222)', 'the ivory ground');
    await waitFor(async () => exec(`return document.fonts.check('20px "EB Garamond"') && getComputedStyle(document.querySelector('#sheet h1')).fontFamily.includes('EB Garamond')`), 'EB Garamond loaded for the headings');
    await shot('17f-vektragrid-settings');
    await click('[data-testid=st-brand] button[data-v=hm]');
    await waitFor(async () => (await exec(`return getComputedStyle(document.body).backgroundColor`)) === 'rgb(229, 230, 238)', 'Harness again');
    await click('[data-testid=st-quota] button[data-v=used]');
    await waitFor(() => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).quota_display === 'used', 'saved');
    await nav('#accounts');
    // the rings and bars turn to what is used, and the page says so in words
    await hasText('[data-testid=used-note]', '% used');
    await hasText('[data-testid=row-codex-main] .lim[data-win=week]', '21% used');
    // the cells still fill with what is left (79%: seven full cells and most of the eighth), and the meter says "left" to a screen reader
    assert.deepEqual(await exec("const m = document.querySelector('[data-testid=row-codex-main] .lim[data-win=week] .meter'); return [m.querySelectorAll('.blocks i.on').length, m.getAttribute('aria-label')]"), [8, 'Week, 79% left'], 'the cells show what is left whatever the words count');
    await nav('#settings');
    await click('[data-testid=st-quota] button[data-v=left]');
    await waitFor(() => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).quota_display === 'left', 'back to left');
    // Apps > Show off: the tool leaves Accounts and MCP servers
    await nav('#apps');
    await click('[data-testid=app-show-opencode]');
    await waitFor(() => (JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).hidden_tools || []).includes('opencode'), 'hidden');
    await nav('#accounts');
    await $('[data-testid=group-claude]');
    assert.ok(!(await exec(`return !!document.querySelector('[data-testid=group-opencode]')`)), 'no OpenCode card');
    await nav('#mcp');
    await $('[data-testid=mcp-matrix]');
    assert.ok(!(await exec(`return !!document.querySelector('[data-h=opencode]')`)), 'no OpenCode column');
    await nav('#apps');
    await click('[data-testid=app-show-opencode]');
    await waitFor(() => !(JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).hidden_tools || []).includes('opencode'), 'shown again');
    // a server saved from the form stays in a hidden tool, which the form does not list
    const hidden = () => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).hidden_tools || [];
    const inCodex = () => fs.readFileSync(path.join(home, '.codex', 'config.toml'), 'utf8').includes('[mcp_servers.fs]');
    await nav('#mcp');
    await click('[data-testid=t-mcp-fs-codex]');
    await waitFor(inCodex, 'fs in config.toml');
    await nav('#apps');
    await click('[data-testid=app-show-codex]');
    await waitFor(() => hidden().includes('codex'), 'Codex hidden');
    await nav('#mcp');
    await click('[data-testid=mcp-edit-fs]');
    await $('[data-testid=mcp-form]');
    assert.ok(!(await exec(`return !!document.querySelector('[data-testid=mc-to-codex]')`)), 'the form does not list Codex');
    await click('[data-testid=mc-save]');
    await waitFor(async () => !(await exec("return !!document.querySelector('#dialog-root .modal-card')")), 'saved');
    assert.ok(inCodex(), 'fs is still in config.toml');
    await nav('#apps');
    await click('[data-testid=app-show-codex]');
    await waitFor(() => !hidden().includes('codex'), 'Codex shown again');
    await nav('#mcp');
    await click('[data-testid=t-mcp-fs-codex]');
    await waitFor(() => !inCodex(), 'fs off for Codex again');
  });

  if (!process.env.HRM_E2E_APP_DIR) await test('a new Harness Manager: found at launch, offered in Settings > Updates', async () => {
    // the check at launch found it: the dot on the Settings link, and the offer without a click
    await waitFor(async () => exec("return !document.getElementById('settings-upd').hidden"), 'the dot on the Settings link');
    await nav('#settings?tab=updates');
    await $('[data-testid=self-install]');
    await hasText('.sheet', 'Version 9.9.9 is available');
    await hasText('.sheet', 'Faster limits.');
    // the offer is out of date (the release is the version running, as after an update): installing says so and withdraws it
    latestVersion = await exec("return document.querySelector('.sheet').textContent.match(/you have (\\d+\\.\\d+\\.\\d+)/)[1]");
    await click('[data-testid=self-install]');
    await click('#confirm-ok');
    await hasText('#toast', `Harness Manager ${latestVersion} is the newest version`);
    await $('[data-testid=self-check]');
    assert.ok(await exec("return document.getElementById('settings-upd').hidden"), 'the dot is gone');
    latestVersion = '9.9.9';
    await click('[data-testid=self-check]');
    await $('[data-testid=self-install]');
  });

  // the app's own database, for what only another start or another process would put there
  const appDb = async (fn) => {
    const { DatabaseSync } = await import('node:sqlite');
    const db = new DatabaseSync(path.join(data, 'hm.db'));
    try { db.exec('pragma busy_timeout = 10000'); return fn(db); } finally { db.close(); }
  };
  const inView = (css) => exec("const r = document.querySelector(arguments[0]).getBoundingClientRect(); return r.width > 0 && r.top >= 0 && r.left >= 0 && r.bottom <= window.innerHeight && r.right <= window.innerWidth", [css]);

  if (!process.env.HRM_E2E_APP_DIR) await test('a new Harness Manager: Settings in the rail and the notice open Updates, with Update and restart in view', async () => {
    await nav('#home');
    await waitFor(async () => exec("return !document.getElementById('settings-upd').hidden"), 'the dot on the Settings link');
    // while a version is on offer, Settings in the rail leads to its section, not to Appearance
    await click('[data-testid=nav-settings]');
    await waitFor(async () => (await exec('return location.hash')) === '#settings?tab=updates', 'Settings opens at Updates');
    await $('[data-testid=sec-updates] [data-testid=self-install]');
    assert.ok(await inView('[data-testid=self-install]'), 'Update and restart is in view');
    // a newer release still: the watch finds it and says so, and the notice's button opens the same section
    await nav('#home');
    latestVersion = '9.9.10';
    try {
      await exec("return import('./core.js').then((c) => c.call('self_update_check'))");
      await hasText('#toast', 'Harness Manager 9.9.10 is available.');
      await click('#notice [data-testid=notice-act]');
      await waitFor(async () => (await exec('return location.hash')) === '#settings?tab=updates', 'the notice opens Updates');
      await hasText('[data-key=setting-self]', 'Version 9.9.10 is available');
      assert.ok(await inView('[data-testid=self-install]'), 'Update and restart is in view');
    } finally {
      latestVersion = '9.9.9';
      await exec("return import('./core.js').then((c) => c.call('self_update_check'))");
    }
    await waitFor(async () => (await text('[data-key=setting-self]')).includes('Version 9.9.9 is available'), 'the offer of 9.9.9 again');
    // no offer: Settings opens at its first section as before
    await exec("return import('./settings.js').then((m) => m.setSelfUpdate({ current: '9.9.9' }))");
    assert.equal(await exec("return document.querySelector('[data-testid=nav-settings]').getAttribute('href')"), '#settings');
    await exec("return import('./core.js').then((c) => c.call('self_latest')).then((v) => import('./settings.js').then((m) => m.setSelfUpdate(v)))");
    assert.equal(await exec("return document.querySelector('[data-testid=nav-settings]').getAttribute('href')"), '#settings?tab=updates');
  });

  if (!process.env.HRM_E2E_APP_DIR) await test('automatic updates: off by default; on, the version found waits while something is in the way, and the row says what for', async () => {
    const saved = () => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8'));
    await nav('#settings?tab=updates');
    await $('[data-testid=st-autoupd]');
    assert.equal(await exec("return document.querySelector('[data-testid=st-autoupd]').checked"), false, 'off by default');
    await hasText('[data-key=setting-autoupd]', 'Download a new version and install it when nothing is running.');
    const tip = await exec("return document.getElementById('tip-autoupd').textContent");
    assert.ok(tip.includes('It never stops a session to install.') && tip.includes('The install closes Harness Manager and opens it again'), 'what it waits for, and that the app closes: ' + tip);
    await hasText('[data-key=setting-self]', 'Version 9.9.9 is available');
    await shot('settings-updates');
    // a phone's action in flight (claimed, no outcome yet): an install now would leave its receipt unknown for good
    await appDb((db) => db.prepare("insert or replace into phone_actions(action_id, phone_id, generation, kind, target, status, detail, at) values('e2e-auto', 'ph', 'g', 'reply', '{}', 'pending', '', ?)").run(Date.now() + 3600000));
    try {
      await click('[data-testid=st-autoupd]');
      await waitFor(() => saved().auto_update === true, 'saved');
      await hasText('[data-key=setting-self]', 'Version 9.9.9 is downloaded');
      await hasText('[data-testid=self-waiting]', "a phone's action is being delivered");
      await hasText('[data-key=setting-self]', 'Harness Manager closes and opens again for it.');
      await $('[data-testid=self-install]'); // installing by hand stays on offer
      await shot('settings-updates-waiting');
      // it got its outcome: that reason goes at the next look (the window in front may still be one)
      await appDb((db) => db.prepare("delete from phone_actions where action_id = 'e2e-auto'").run());
      await waitFor(async () => !(await text('[data-key=setting-self]')).includes("a phone's action"), 'the reason gone');
      assert.ok(!(await text('[data-key=setting-self]')).includes('is available'), 'still the downloaded version, waiting or about to install');
    } finally {
      await appDb((db) => db.prepare("delete from phone_actions where action_id = 'e2e-auto'").run());
      hrm('settings', 'auto_update', 'false');
    }
    // off: the version is on offer as before, and nothing was installed (the window is still here)
    await hasText('[data-key=setting-self]', 'Version 9.9.9 is available');
    assert.equal(saved().auto_update, false);
  });

  await test("what's new: the first start after an update lists the changes of every version since the one that ran before, once", async () => {
    const seen = (v) => appDb((db) => (v === undefined ? db.prepare("select v from kv where k = 'whatsnew:seen'").get()?.v : db.prepare("insert or replace into kv values('whatsnew:seen', ?)").run(v)));
    const again = async () => { await page.reload(); await waitFor(() => exec("return !!document.querySelector('#sheet .page-head, #sheet .page-body')"), 'the window drawn again', 30000); };
    await nav('#home');
    const current = (await waitFor(async () => (await exec("return document.getElementById('nav-version').textContent")) || null, 'the version in the rail')).slice(1);
    // a new installation starts at the version it runs: there is nothing to compare with, and nothing is shown
    assert.equal(await seen(), current);
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=whats-new]')")), 'no dialog on a new installation');
    // the copy that ran here before was 1.22.0: this start is the first after an update that skipped versions
    await seen('1.22.0');
    await again();
    await $('[data-testid=whats-new]');
    await hasText('[data-testid=whats-new]', `This is version ${current}; you had 1.22.0.`);
    const listed = await exec("return [...document.querySelectorAll('[data-testid=whats-new] .wn-rel')].map((r) => r.dataset.testid.slice(3))");
    assert.equal(listed[0], current, 'the version running comes first: ' + listed);
    assert.deepEqual(listed.slice(-2), ['1.23.0', '1.22.1'], 'every version after the one that ran before, down to the first after it: ' + listed);
    await hasText('[data-testid="wn-1.23.1"]', 'The Projects page loads faster.');
    await hasText('[data-testid="wn-1.22.1"]', 'The running-out forecast reads one login only.');
    assert.ok(await exec("return document.querySelector('.modal-card').contains(document.activeElement)"), 'the focus is in the dialog');
    await shot('whats-new');
    // read and closed: marked, and the next start shows nothing
    await click('[data-testid=whats-new-ok]');
    await waitFor(async () => (await seen()) === current, 'closing it marks these versions read');
    await again();
    await sleep(600);
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=whats-new]')")), 'not shown a second time');
  });

  await test('settings: change the terminal', async () => {
    await nav('#settings?tab=window');
    await click('[data-testid=st-term] button[data-v=console]');
    await waitFor(() => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).terminal === 'console', 'settings saved');
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=st-term] button.on')?.dataset.v")) === 'console', 'drawn with Console picked');
    await shot('14-settings');
    // switches save at once
    const saved = () => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8'));
    await exec("document.querySelector('[data-testid=st-tray]').dataset.old = '1'");
    await click('[data-testid=st-tray]');
    await waitFor(() => saved().close_to_tray === false, 'close to tray off');
    // the page draws again after a save: click the new switch, not the old one (the old one reads unchecked too)
    await waitFor(async () => (await exec(`const e = document.querySelector('[data-testid=st-tray]'); return !!e && !e.dataset.old && !e.checked`)), 'redrawn');
    await click('[data-testid=st-tray]');
    await waitFor(() => saved().close_to_tray === true, 'and on again');
    // Launch at sign-in: the Run entry starts the app in the tray
    const runKey = `HKCU\\Software\\HarnessManagerTest-${process.pid}\\Run`;
    const entry = () => { try { return execFileSync('reg', ['query', runKey, '/v', 'HarnessManager'], { encoding: 'utf8' }); } catch { return ''; } };
    await click('[data-testid=st-autostart]');
    await waitFor(() => entry().includes('--tray'), 'sign-in entry written');
    await waitFor(async () => (await exec(`return document.querySelector('[data-testid=st-autostart]').checked`)) === true, 'redrawn with it on');
    await click('[data-testid=st-autostart]');
    await waitFor(() => !entry(), 'and removed');
  });

  await test('text size: Compact, Comfortable and Large zoom the whole window, the choice survives a restart of the page, and hrm sets it and refuses a wrong one', async () => {
    const saved = () => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8'));
    const zoom = () => exec("return +getComputedStyle(document.documentElement).zoom");
    const pick = async (v, z) => {
      await click(`[data-testid=st-textsize] button[data-v=${v}]`);
      await waitFor(() => saved().text_size === v, v + ' saved');
      await waitFor(async () => (await zoom()) === z, `the window zoomed to ${z}`);
      await waitFor(async () => (await exec("return document.querySelector('[data-testid=st-textsize] button.on')?.dataset.v")) === v, v + ' shown as chosen');
    };
    try {
    await nav('#settings');
    await $('[data-testid=st-textsize]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=st-textsize] button')].map((b) => b.textContent + ' ' + b.getAttribute('aria-pressed'))"), ['Compact false', 'Comfortable true', 'Large false'], 'three sizes, Comfortable unless chosen');
    await hasText('[data-key=setting-textsize]', 'Applies to every page.');
    assert.equal(await zoom(), 1);
    // the sidebar is 208 px of the design at every size: Large draws it over more of the window
    const share = () => exec("const r = document.querySelector('aside.rail').getBoundingClientRect(), f = document.querySelector('.frame').getBoundingClientRect(); return r.width / f.width");
    const at1 = await share();
    await pick('large', 1.12);
    assert.ok(Math.abs((await share()) / at1 - 1.12) < 0.02, 'everything is 12% larger: ' + (await share()) / at1);
    await exec("document.querySelector('[data-testid=sec-appearance]').scrollIntoView()");
    await shot('14c-settings-large');
    // a menu still opens under its button at this size, the tour still lights the part it names, and a dialog still fits the window
    await nav('#accounts');
    await click('[data-testid=menu-codex-main]');
    // (under it, or over it when the button is near the bottom of the window)
    const off = await exec("const m = document.querySelector('.menu').getBoundingClientRect(), b = document.querySelector('[data-testid=menu-codex-main]').getBoundingClientRect(), f = document.querySelector('.frame').getBoundingClientRect(); return [f.right - m.right, m.top, f.bottom - m.bottom, m.top - b.bottom, b.top - m.bottom, b.right - m.left].map(Math.round)");
    assert.ok(off[0] >= 0 && off[1] >= 0 && off[2] >= 0 && ((off[3] >= 0 && off[3] <= 8) || (off[4] >= 0 && off[4] <= 8)) && off[5] > 0, 'the menu sits by its button, inside the window: ' + off);
    await page.keyboard.press('Escape');
    await click('[data-testid=tour-start]');
    await $('.tour-spot');
    const spot = await exec("const s = document.querySelector('.tour-spot').getBoundingClientRect(), t = document.querySelector('[data-testid=add-account]').getBoundingClientRect(), z = document.documentElement.currentCSSZoom; return [s.left - t.left, s.top - t.top, s.right - t.right, s.bottom - t.bottom].map((d) => Math.round(Math.abs(d) / z))");
    assert.deepEqual(spot, [6, 6, 6, 6], 'the tour frames Add account, 6 px around it');
    await click('[data-testid=tour-skip]');
    await click('[data-testid=add-account]');
    const dlg = await exec("const m = document.querySelector('.modal-card'), r = m.getBoundingClientRect(); return [Math.round(r.top), Math.round(window.innerHeight - r.bottom), Math.round(parseFloat(getComputedStyle(m).maxHeight) * document.documentElement.currentCSSZoom - (window.innerHeight - 40 * document.documentElement.currentCSSZoom))]");
    assert.ok(dlg[0] >= 0 && dlg[1] >= 0 && Math.abs(dlg[2]) <= 1, 'the dialog is inside the window, as tall as the window allows at most: ' + dlg);
    await exec("document.querySelector('[data-act=dialog-close]').click()");
    // a restart of the page: the size is read from the settings again
    await page.reload();
    await waitFor(() => exec("return !!document.querySelector('#sheet .page-head')"), 'the window drawn again', 30000);
    await waitFor(async () => (await zoom()) === 1.12, 'Large after the restart');
    assert.ok(hrm('settings', 'text_size').includes('large'), 'the CLI reads it');
    assert.throws(() => hrm('settings', 'text_size', 'huge'), /compact, comfortable or large/, 'a wrong size is refused');
    assert.equal(saved().text_size, 'large', 'and changes nothing');
    await nav('#settings');
    await $('[data-testid=st-textsize]');
    await pick('compact', 0.92);
    assert.ok(Math.abs((await share()) / at1 - 0.92) < 0.02, 'everything is 8% smaller: ' + (await share()) / at1);
    await pick('comfortable', 1);
    } finally {
      // whatever happened above, the tests after this one run at the usual size
      await exec("return window.__TAURI__.core.invoke('call', { op: 'settings_set', args: { key: 'text_size', value: 'comfortable' } }).then(() => import('./core.js')).then((c) => c.loadState())");
    }
  });

  await test('a walkthrough on a page\'s first visit, and setting tooltips with their defaults', async () => {
    const tour = () => exec(`return document.querySelector('[data-testid=tour]')?.innerText || ''`);
    await nav('#home');
    await nav('#accounts');
    await $('[data-testid=accounts-table]');
    assert.ok(!(await tour()), 'no tour opens on its own');
    await click('[data-testid=tour-start]');
    await waitFor(async () => (await tour()).includes('1 of'), 'the ? starts the tour');
    assert.ok((await tour()).includes('Add an account'));
    assert.ok(await exec(`return !!document.querySelector('.tour-spot')`), 'the part is highlighted');
    await click('[data-testid=tour-next]');
    await waitFor(async () => (await tour()).includes('2 of'), 'Next moves on');
    await shot('15-tour');
    await page.keyboard.press('Escape');
    await waitFor(async () => !(await tour()), 'Esc ends it');
    await click('[data-testid=tour-start]');
    await waitFor(async () => (await tour()).includes('1 of'), 'the ? button replays it');
    await click('[data-testid=tour-skip]');
    await nav('#settings?tab=limits');
    await page.hover('[data-testid=tip-refresh]');
    await waitFor(async () => (await exec(`return getComputedStyle(document.getElementById('tip-refresh')).display`)) === 'block', 'tooltip shown');
    await hasText('#tip-refresh', 'Default: 5');
    await shot('16-settings-tooltip');
    await click('[data-testid=tour-start]');
    await waitFor(async () => (await tour()).includes('1 of'), '? starts the tour of this page');
    await click('[data-testid=tour-skip]');
  });

  await test('rename an account: shown everywhere by its new name, the id stays', async () => {
    await nav('#account?name=team-ci&tab=settings');
    await type('[data-testid=rename-input]', 'Team CI bot');
    await click('[data-testid=rename-save]');
    await hasText('[data-testid=detail-name]', 'Team CI bot');
    await nav('#accounts');
    await hasText('[data-testid=row-team-ci]', 'Team CI bot');
    const p = JSON.parse(hrm('list', '--json')).find((x) => x.name === 'team-ci');
    assert.equal(p.label, 'Team CI bot', 'the id stays team-ci');
  });

  await test('remove an account and its folder', async () => {
    await nav('#account?name=team-ci&tab=settings');
    await click('[data-testid=remove-account]');
    await click('[data-testid=remove-home]');
    await click('[data-testid=remove-confirm]');
    await waitFor(async () => (await exec(`return location.hash`)) === '#accounts', 'back on accounts');
    await waitFor(async () => !(await exec(`return !!document.querySelector('[data-testid=row-team-ci]')`)), 'row gone');
    assert.ok(fs.existsSync(path.join(home, '.claude', 'skills', 'pdf', 'SKILL.md')), 'main profile untouched');
  });

  await test('remove accounts from the list: keep the folder, and a main profile keeps everything', async () => {
    const codexHome = JSON.parse(hrm('show', 'codex-personal', '--json')).home;
    await nav('#accounts');
    await click('[data-testid=menu-codex-personal]');
    await click('.menu button.danger');
    await $('[data-testid=remove-confirm]');
    await click('[data-testid=remove-confirm]');
    await waitFor(async () => !(await exec(`return !!document.querySelector('[data-testid=row-codex-personal]')`)), 'row gone');
    assert.ok(fs.existsSync(codexHome), 'its folder stays unless asked');
    assert.ok(!JSON.parse(hrm('list', '--json')).some((p) => p.name === 'codex-personal'));
    // a main profile: no "delete its folder" choice, and the tool's own folder stays
    await click('[data-testid=menu-codex-main]');
    await click('.menu button.danger');
    await $('[data-testid=remove-confirm]');
    assert.ok(!(await exec(`return !!document.querySelector('[data-testid=remove-home]')`)), 'no folder delete for a main profile');
    await click('[data-testid=remove-confirm]');
    await waitFor(async () => !(await exec(`return !!document.querySelector('[data-testid=row-codex-main]')`)), 'main row gone');
    assert.ok(fs.existsSync(path.join(home, '.codex')), 'the tool keeps its own folder');
  });

  // last: it hides the window
  await test('closing the window keeps the app running in the tray', async () => {
    const win = (call) => exec(`return window.__TAURI__.window.getCurrentWindow().${call}`);
    assert.equal(await win('isVisible()'), true);
    await win('close()'); // what the title bar's X does
    await sleep(1500);
    assert.equal(app.exitCode, null, 'still running');
    assert.equal(await win('isVisible()'), false, 'hidden, not closed');
    await win('show()'); // what the tray icon does
    await waitFor(async () => (await win('isVisible()')) === true, 'shown again');
  });

  // ---- across computers (WP-4) ----
  // The screens for several computers. The sync core (computers_status, computers_now, computers_set; scope and the
  // per-computer fields of home, sessions, projects and live) is built in parallel: without it every page draws the
  // "sync off" state, which the first tests check. HRM_E2E_SYNC=1 runs the rest against a seeded sync folder.
  await test('computers: the page in the off state, the chooser, no chip, and the Overview as before', async () => {
    await nav('#computers');
    await $('[data-testid=computers] [data-testid=sync-folder]');
    const d = await exec(`return {
      name: arguments[0],
      ways: [...document.querySelectorAll('[data-testid=ways] .way')].map((w) => [w.dataset.testid, w.querySelector('b').textContent, w.querySelector('button').textContent, w.classList.contains('on')].join(' | ')),
      head: [...document.querySelectorAll('[data-testid=pair-head], [data-testid=add-head], [data-testid=way-change]')].length,
      pills: [...document.querySelectorAll('#sheet .pill')].map((p) => p.textContent.trim()),
      cards: [...document.querySelectorAll('[data-testid=computer-cards] .pc .pc-n')].map((b) => b.textContent.trim()),
      facts: [...document.querySelectorAll('[data-testid=computer-cards] .thead span')].map((b) => b.textContent.trim()).filter(Boolean), count: document.querySelector('[data-testid=computer-cards] .pc .pc-run').textContent.replace(/\\s+/g, ' ').trim(),
      crumb: [...document.querySelectorAll('#sheet [data-testid=crumb] > :not(svg)')].map((e) => e.textContent + (e.getAttribute('href') ? ' ' + e.getAttribute('href') : '')),
      syncNow: !!document.querySelector('[data-testid^=now-], [data-testid=last-round]'), chip: document.getElementById('pcs').hidden, status: document.querySelector('[data-testid=page-status]').textContent,
      switches: [...document.querySelectorAll('[data-testid=computers] .srow .what .row > b')].map((b) => b.textContent) }`,
    [await exec("return import('./core.js').then((c) => c.S.cache.computers.this.name)")]);
    assert.ok(d.name, 'this computer has a name');
    assert.deepEqual(d.ways, ['sync-hub | A hub you host | Join with a code… | false', 'sync-folder | A shared folder | Choose a folder… | false', 'sync-direct | Directly | Pair a computer… | false'], 'three ways to choose from, none in use');
    assert.equal(d.head, 0, 'the head adds a computer only once a way is chosen');
    assert.deepEqual(d.pills, ['This computer', 'Recommended'], 'this computer, and the way recommended');
    assert.deepEqual(d.cards, [d.name], 'only this computer');
    assert.deepEqual(d.facts, ['Computer', 'System', 'App version', 'Last seen', 'Connection', 'Running'], 'the columns of the table of computers');
    assert.match(d.count, /^\d+ sessions? running$/, 'and the sessions running there, with its unit for a screen reader');
    assert.deepEqual(d.crumb, ['Settings #settings', 'Computers and sync'], 'the breadcrumb says where the page is reached from');
    assert.deepEqual(d.switches, [], 'what travels is asked once a way is chosen');
    assert.equal(d.syncNow, false, 'no Sync now and no last round while sync is off');
    assert.equal(d.chip, true, 'no computers chip while sync is off');
    assert.equal(d.status, 'Sync is off: only this computer.', 'the status says the plain fact');
    await shot('19-computers');
    // this computer's ⋯: Rename… and Details…, and no Sync now while sync is off
    await click('[data-testid=computer-cards] .pc [data-act=pc-menu]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent)"), ['Rename…', 'Details…']);
    await click('.menu [data-testid=pc-details]');
    await hasText('[data-testid=pc-details-body]', 'entries published');
    await page.keyboard.press('Escape');
    // with sync off the other pages are as before: no scope switch, no Computer column, no dots
    await nav('#home');
    await $('[data-testid=activity]');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=scope], [data-testid=activity-pc]')")), 'the Overview is as before: no computer switch');
    await nav('#sessions');
    await $('[data-testid=group]');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=pc-seg], .a-srow .a-pc')")), 'Sessions as before');
    await nav('#sessions?list=projects');
    await $('[data-testid=project-cards] .a-pcard');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=pcard-pcs]')")), 'Projects as before');
  });

  await test('computers: key sync turns on with a new vault key, shown once, and its menu lists the vault', async () => {
    await syncBy(path.join(sb, 'sync-keys'));
    await nav('#computers');
    await $('[data-testid=st-keys]');
    assert.deepEqual(await exec(`return [[...document.querySelectorAll('[data-testid=ways] .way')].map((w) => w.dataset.testid), [...document.querySelectorAll('[data-testid=computers] .srow .what .row > b')].map((b) => b.textContent), document.querySelectorAll('[data-testid=pair-head], [data-testid=add-head]').length]`),
      [['sync-folder'], ['Encrypt the sync folder', 'Carry transcripts', 'Share what runs here', 'Take messages from your other computers', 'Sync API keys'], 0], 'only the way in use, its five switches, and nothing to pair or invite on a folder');
    assert.deepEqual(await exec("return ((e) => [e.checked, e.disabled])(document.querySelector('[data-testid=st-seal]'))"), [true, true], 'a new folder is encrypted from the start, for good');
    assert.ok(fs.existsSync(path.join(sb, 'sync-keys', 'encrypted.json')), 'the folder says so');
    assert.deepEqual(await exec("return ['st-transcripts', 'st-presence'].map((id) => document.querySelector(`[data-testid=${id}]`).checked)"), [true, true], 'transcripts and presence default to on');
    // a row's ⓘ says what its line of help leaves out, like every row of Settings
    await page.hover('[data-testid=tip-transcripts]');
    await waitFor(async () => (await exec(`return getComputedStyle(document.getElementById('tip-transcripts')).display`)) === 'block', 'tooltip shown');
    await page.mouse.move(640, 700);
    // the page draws its cards as their answers come: the switch is read once it is there
    await $('[data-testid=st-keys]');
    assert.equal(await exec("return document.querySelector('[data-testid=st-keys]').checked"), false, 'off by default');
    await click('[data-testid=st-keys]');
    await $('[data-testid=keys-in]');
    // closed without turning it on, the switch goes back
    await page.keyboard.press('Escape');
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=st-keys]').checked")) === false, 'back to off');
    await click('[data-testid=st-keys]');
    await $('[data-testid=keys-in]');
    await shot('70-keys-on');
    await click('[data-testid=keys-ok]');
    await hasText('[data-testid=vault-body]', 'This computer made the vault key');
    assert.match(await exec("return document.querySelector('[data-testid=vault-key]').textContent"), /^([A-Z2-7]{4} ){7}[A-Z2-7]{4}$/, 'the key in 8 groups of 4');
    await shot('71-vault-key');
    await click('[data-testid=vault-saved]');
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=st-keys]').checked")) === true, 'the switch is on');
    await hasText('[data-testid=keys-line]', 'in the vault');
    await shot('72-keys-on-row');
    await click('[data-testid=keys-menu]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent)"), ['Keys in the vault…', 'Show the vault key…', 'Enter another vault key…', 'Make a new vault key…']);
    await click('.menu [data-testid=keys-list]');
    await $('[data-testid=vault-list]');
    await shot('73-vault-list');
    await page.keyboard.press('Escape');
    // off again behind a confirm; the setting is the backend's
    await click('[data-testid=st-keys]');
    await click('#confirm-ok');
    // the click unticks the switch at once: the backend is off only once keys_off returned (a busy runner takes a while),
    // and a keys_off that failed puts the switch back and says why in the notice
    const notice = () => exec("return (document.getElementById('notice-text') || {}).textContent || ''");
    await waitFor(() => JSON.parse(hrm('computers', 'keys', 'status', '--json')).on === false, 'key sync off in the backend')
      .catch(async (e) => { throw new Error(`${e.message}; the notice: ${await notice()}`); });
    await waitFor(async () => (await exec("return document.querySelector('[data-testid=st-keys]').checked")) === false, 'the switch is off');
    // with a folder in use, Backups has the row for its copy there
    await nav('#settings?tab=backups');
    await $('[data-testid=st-bk-folder]');
    await nav('#computers');
    await $('[data-testid=st-keys]');
    // the vault key is kept here: on again asks for nothing
    await click('[data-testid=st-keys]');
    await waitFor(() => JSON.parse(hrm('computers', 'keys', 'status', '--json')).on === true, 'key sync on again');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=keys-in], [data-testid=vault-key]')")), 'no key asked for or shown');
    hrm('computers', 'keys', 'off');
    await syncBy('off');
  });

  await test("computers: a card says when part of another computer's history is missing here", async () => {
    // the status as the backend gives it for two other computers: one whose journal was passed in part, one whole
    await exec(`const t = window.__TAURI__, real = t.core; window.__gapReal = real;
      const peers = [{ id: 'pc-laptop', name: 'LAPTOP', gap: { from: 1, to: 40 } }, { id: 'pc-tablet', name: 'TABLET', gap: null }, { id: 'pc-old', name: 'OLD', gap: null, mail_held: 'unsigned' }, { id: 'pc-new', name: 'NEW', gap: null, mail_held: 'new' }];
      t.core = { ...real, invoke: (cmd, a, o) => real.invoke(cmd, a, o).then((r) => (a && a.op === 'computers_status' ? { ...r, peers } : r)) };`);
    try {
      await nav('#home');
      await nav('#computers');
      await $('[data-testid=gap-pc-laptop]');
      const d = await exec(`const q = (id) => document.querySelector('[data-testid=gap-' + id + ']'), ink = (e) => getComputedStyle(e).color;
        return { laptop: q('pc-laptop').textContent, warns: ink(q('pc-laptop')) !== ink(document.querySelector('[data-testid=computer-pc-laptop] .pc-n')), tablet: !!q('pc-tablet'), lines: document.querySelectorAll('[data-testid=computer-cards] .pc-note[data-testid^=gap-]').length,
          old: document.querySelector('[data-testid=held-pc-old]').textContent, fresh: document.querySelector('[data-testid=held-pc-new]').textContent, held: document.querySelectorAll('[data-testid^=held-]').length,
          inCard: !!q('pc-laptop').closest('[data-testid=computer-pc-laptop]'), px: parseFloat(getComputedStyle(q('pc-laptop')).fontSize) }`);
      assert.equal(d.laptop, "Part of this computer's history is missing here.", 'said as a fact, with no numbers');
      assert.ok(d.warns && d.inCard, 'on that computer\'s own card, in the warning tone');
      assert.ok(d.old.includes('does not sign them') && d.fresh.includes('it is new here') && d.held === 2, 'a computer whose messages in the folder are not taken says why: ' + JSON.stringify(d));
      assert.ok(!d.tablet && d.lines === 1, 'a computer whose history is whole has no such line, nor has this one');
      assert.ok(d.px >= 12, 'nothing under 12 px');
      await shot('19b-computers-gap');
    } finally {
      await exec('window.__TAURI__.core = window.__gapReal; window.__gapReal = null;');
      await nav('#home');
    }
  });

  await test('computers: a page of its own, which the computer switcher\'s menu opens (and Settings, and the keyboard); its name, a switch, Pair and the first-run choice work from it; Settings has no Computers section', async () => {
    const saved = () => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8'));
    await nav('#home');
    // the switcher in the top bar says this computer's name and opens the menu of your computers
    const me = await exec("return import('./core.js').then((c) => c.S.state.computer)");
    assert.equal((await text('[data-testid=computer-switch] [data-testid=brand-sub]')).trim(), me, 'the switcher says this computer\'s name');
    await click('[data-testid=computer-switch]');
    await $('.menu [data-testid=pcm-page]');
    await shot('19a-computer-switcher');
    const menu = await exec("const m = document.querySelector('.menu'); return { head: m.querySelector('.mh').textContent, rows: [...m.querySelectorAll('button')].map((b) => b.dataset.testid), here: m.querySelector('[data-testid=pcm-this]').textContent.replace(/\\s+/g, ' ').trim(), expanded: document.querySelector('[data-testid=computer-switch]').getAttribute('aria-expanded'), sep: !!m.querySelector('.groove'), focus: m.contains(document.activeElement) }");
    assert.equal(menu.head, 'Your computers');
    assert.ok(menu.here.startsWith(me) && menu.here.includes('this computer'), 'this computer first, said in words: ' + menu.here);
    assert.deepEqual([menu.rows[0], menu.rows.slice(-2), menu.sep], ['pcm-this', ['pcm-pair', 'pcm-page'], true], 'then Pair a computer… and Computers and sync…, under a line: ' + menu.rows);
    assert.ok(menu.focus, 'the menu takes the keyboard');
    await page.keyboard.press('Escape');
    await waitFor(async () => !(await exec("return !!document.querySelector('.menu')")), 'Esc closes the menu');
    assert.equal(await exec("return document.activeElement && document.activeElement.dataset.testid"), 'computer-switch', 'and the focus returns to the switcher');
    await click('[data-testid=computer-switch]');
    await click('.menu [data-testid=pcm-page]');
    await waitFor(async () => (await exec('return location.hash')) === '#computers', 'opened from the switcher\'s menu');
    await hasText('[data-testid=page-title]', 'Computers');
    await $('[data-testid=computers] [data-testid=sync-folder]');
    assert.deepEqual(await exec("return [document.querySelector('[data-testid=computer-switch]').getAttribute('aria-current'), document.querySelectorAll('aside.rail a.active').length]"), ['page', 0], 'the switcher is marked as the current page; no destination of the rail is lit');
    // Settings leads here too (and to the CLI reference), under its sections
    await nav('#settings');
    await click('[data-testid=set-go-computers]');
    await waitFor(async () => (await exec('return location.hash')) === '#computers', 'opened from Settings');
    await nav('#settings');
    await click('[data-testid=set-go-cli]');
    await waitFor(async () => (await exec('return location.hash')) === '#cli', 'the CLI reference opened from Settings');
    assert.equal(await exec("return document.querySelector('aside.rail a.active').dataset.testid"), 'nav-settings', 'the CLI reference lights Settings');
    await nav('#computers');
    await $('[data-testid=computers] [data-testid=sync-folder]');
    // this computer's name: Rename… in its ⋯ opens a dialog; saved, shown on its card, and put back
    const name = (await text('[data-testid=computer-cards] .pc .pc-n')).trim();
    for (const n of ['E2E-BOX', name]) {
      await click('[data-testid=computer-cards] .pc [data-act=pc-menu]');
      await click('.menu [data-testid=pc-rename]');
      assert.equal(await exec("return document.getElementById('st-devname').value"), n === name ? 'E2E-BOX' : name, 'the dialog starts from the name now');
      await type('[data-testid=st-devname]', n);
      await click('[data-testid=st-devname-save]');
      await waitFor(() => saved().device_name === n, 'the name ' + n + ' saved');
      await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the dialog closed');
      await hasText('[data-testid=computer-cards] .pc .pc-n', n);
    }
    // a switch saves at once, and again (with a way in use: without one there is nothing to switch)
    await syncBy(path.join(sb, 'sync-keys'));
    await nav('#home');
    await nav('#computers');
    await $('[data-testid=st-presence]');
    for (const on of [false, true]) {
      await exec("document.querySelector('[data-testid=st-presence]').dataset.old = '1'");
      await click('[data-testid=st-presence]');
      await waitFor(() => saved().sync_presence === on, 'presence ' + on);
      await waitFor(() => exec("const e = document.querySelector('[data-testid=st-presence]'); return !!e && !e.dataset.old"), 'redrawn');
    }
    // Change how you sync… says what stops, and offers the other two ways; Connect directly… stops the folder, then pairs
    assert.deepEqual(await exec("return [document.querySelectorAll('#sheet .btn.primary').length, document.querySelectorAll('#sheet .page-head .btn.tonal').length]"), [0, 0]);
    await click('[data-testid=way-change]');
    await hasText('[data-testid=change-body]', 'stops the folder on this computer');
    await click('[data-testid=change-hub]');
    await hasText('[data-testid=join-folder]', 'turns off the shared folder');
    await click('.dlg .dh [data-act=dialog-close]');
    await click('[data-testid=way-change]');
    await click('[data-testid=change-direct]');
    await $('[data-testid=pair-tabs]');
    assert.equal(saved().sync_mode, 'off', 'the folder is off before two computers pair');
    await click('.dlg .dh [data-act=dialog-close]');
    await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the pairing dialog closed');
    await $('[data-testid=pair-way]');
    // Settings carries no Computers section and no jump to one; the old address opens the page
    await nav('#settings');
    await $('[data-testid=sec-appearance]');
    const st = await exec("return { sec: !!document.querySelector('#sec-computers, #sheet [data-testid=computers]'), chips: [...document.querySelectorAll('[data-testid=set-nav] a .t')].map((b) => b.textContent.trim()) }");
    assert.ok(!st.sec && !st.chips.includes('Computers') && st.chips.includes('Backups'), JSON.stringify(st));
    await nav('#settings?tab=computers');
    await waitFor(async () => (await exec('return location.hash')) === '#computers', 'the old address opens the Computers page');
    await $('[data-testid=computers] [data-testid=sync-folder]');
  });

  await test('computers: the All computers · This computer choice is remembered on this computer, All by default', async () => {
    const r = await exec(`return import('./computers.js').then((m) => { localStorage.removeItem('hm.scope'); const a = m.scope(); m.setScope('here'); const b = m.scope(); const c = localStorage.getItem('hm.scope'); m.setScope('all'); return [a, b, c, m.scope()]; })`);
    assert.deepEqual(r, ['all', 'here', 'here', 'all']);
    // one other computer by its id: kept while that computer is known, every computer again once it is forgotten
    const one = await exec(`return import('./computers.js').then((m) => { const c = { this: { id: 'a', name: 'A' }, peers: [{ id: 'b', name: 'B' }] }; return [m.scopeOf(c, 'b'), m.scopeName(c, 'b'), m.scopeOf(c, 'gone'), m.scopeName(c, 'gone'), m.scopeName(c, 'here'), m.scopeItems(c, 'b', () => {}).map((i) => [i.label, i.on])]; })`);
    assert.deepEqual(one, ['b', 'B', 'all', 'All computers', 'This computer', [['All computers (2)', false], ['This computer (A)', false], ['B', true]]]);
  });

  // ---- phones (WP-M2): Pair a phone… and the Phones list, as the S24 frames draw them ----
  // The phone operations (phones_* and the phones-pairing event) come from WP-M1. The first two tests answer them from a
  // fake layer, so the dialog's every state and the list are checked and photographed in a known state; the last two
  // use the real operations and say so in their names.
  const phonesFakeOn = () => exec(`
    const t = window.__TAURI__, real = window.__phReal || t.core, now = Date.now(), D = 86400e3;
    window.__phReal = real;
    // a QR-like picture for the shots: three finder squares and a fixed pattern of modules
    const m = [];
    for (let y = 0; y < 25; y++) for (let x = 0; x < 25; x++) {
      const f = (fx, fy) => x >= fx && x < fx + 7 && y >= fy && y < fy + 7 && (x === fx || x === fx + 6 || y === fy || y === fy + 6 || (x > fx + 1 && x < fx + 5 && y > fy + 1 && y < fy + 5));
      const inF = (fx, fy) => x >= fx - 1 && x < fx + 8 && y >= fy - 1 && y < fy + 8;
      if (f(0, 0) || f(18, 0) || f(0, 18) || (!inF(0, 0) && !inF(18, 0) && !inF(0, 18) && ((x * 7 + y * 13 + x * y) % 5 < 2))) m.push('M' + (x + 4) + ' ' + (y + 4) + 'h1v1h-1z');
    }
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 33 33" shape-rendering="crispEdges"><path d="M0 0h33v33H0z" fill="#fff"/><path fill="#000" d="' + m.join('') + '"/></svg>';
    const ph = window.__ph = { calls: [], list: [
      { phone_id: 'ph-iphone', name: 'iPhone 17', platform: 'ios', route: 'direct', grants: { summaries: true, transcripts: true, control: true }, paired_at: now - 17 * D, last_seen: now - 5000, revoked_at: null },
      { phone_id: 'ph-pixel', name: 'Pixel 9', platform: 'android', route: 'hub', grants: { summaries: true, transcripts: false, control: false }, paired_at: now - 30 * D, last_seen: now - 3 * D, revoked_at: null },
      { phone_id: 'ph-old', name: 'Old phone', platform: 'android', route: null, grants: { summaries: true, transcripts: true, control: false }, paired_at: now - 90 * D, last_seen: now - 60 * D, revoked_at: now - 50 * D },
    ] };
    const fake = {
      phones_list: () => ph.list,
      phones_set_grants: (a) => { const p = ph.list.find((x) => x.phone_id === a.id); p.grants = a.grants; return p; },
      phones_revoke: (a) => { const p = ph.list.find((x) => x.phone_id === a.id); p.revoked_at = Date.now(); p.acks = { connection: true, hub: false, push: null }; return { phone_id: a.id, revoked_at: p.revoked_at, acks: p.acks }; },
      // each showing of a code is an attempt; the decisions name it
      phones_pair_start: () => ({ attempt: (ph.attempt = 'att-' + (ph.n = (ph.n || 0) + 1)), state: 'waiting', code: '481920', expires_at: Date.now() + 91000, host_hint: '192.168.1.20:47100',
        hosts: ['192.168.1.20:47100', 'WORKSTATION.local:47100', 'WORKSTATION:47100'], port: 47100, qr: 'hm-phone:1?h=192.168.1.20:47100&c=481920&f=ab12&a=WORKSTATION.local:47100,WORKSTATION:47100', qr_svg: svg }),
      // Windows Firewall: open unless a test says otherwise (ph.fw), and Allow on this network… lets it in
      firewall_check: () => ph.fw || { blocked: false },
      firewall_allow: () => { if (ph.fwRefuse) throw new Error('Windows did not get your permission, so nothing changed'); return (ph.fw = { blocked: false, profile: 'Private' }); },
      phones_pair_status: () => ph.status || null,
      phones_pair_approve: (a) => (ph.status = { state: 'paired', phone: { name: 'iPhone 17', platform: 'ios' }, grants: a.grants }),
      phones_pair_refuse: () => (ph.status = { state: 'refused', phone: { name: 'iPhone 17', platform: 'ios' } }),
      phones_pair_cancel: () => (ph.status = null),
    };
    t.core = { ...real, invoke: (cmd, a, o) => (a && fake[a.op] ? (ph.calls.push([a.op, a.args]), new Promise((ok) => ok(fake[a.op](a.args || {})))) : real.invoke(cmd, a, o)) };`);
  const phonesFakeOff = () => exec('if (window.__phReal) { window.__TAURI__.core = window.__phReal; window.__phReal = null; } document.documentElement.dataset.theme = "light";');
  /** The phones-pairing event, as the core sends it, through Tauri's own event bus. */
  const phoneEvent = (st) => exec('return window.__TAURI__.event.emit("phones-pairing", { attempt: window.__ph.attempt, ...arguments[0] })', [st]);
  const phCalls = (op) => exec('return window.__ph.calls.filter((c) => c[0] === arguments[0]).map((c) => c[1])', [op]);
  const dialogGone = () => waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the dialog closed');
  const confirmState = { state: 'confirm', phone: { name: 'iPhone 17', platform: 'ios' }, words: ['amber', 'otter', 'nine'] };

  await test('phones: Pair a phone… shows the QR code and the six digits, then the phone, its three words and the grants; Approve with the grants ticked; Refuse, expired and failed say how it ended', async () => {
    await phonesFakeOn();
    try {
      await nav('#home');
      await nav('#computers');
      // the head: Pair a phone… beside the one primary Pair a computer…
      await click('[data-testid=phone-pair-head]');
      await $('[data-testid=phone-qr] svg');
      const d = await exec(`const q = (s) => document.querySelector(s);
        return { code: q('[data-testid=phone-code]').textContent, left: q('[data-testid=phone-pair-left]').textContent, used: getComputedStyle(q('.ph-qr .used')).display,
          ask: q('[data-testid=phone-pair-ask]').innerText, label: q('.modal-card').getAttribute('aria-label'), acts: [...q('#phone-pair-foot .acts').querySelectorAll('button')].map((b) => b.textContent) }`);
      assert.equal(d.code, '481 920', 'the six digits in two groups');
      assert.match(d.left, /^1:(2\d|3[01]) left$/, 'the time left: ' + d.left);
      assert.equal(d.used, 'none', 'the code is not marked used while the phone has not used it');
      assert.match(d.ask, /When the phone has used the code/, 'step 2 waits for the phone');
      assert.deepEqual(d.acts, ['Cancel']);
      await shot('19p-phone-pair-waiting');
      // news of another attempt (an older code) is not this dialog's
      await phoneEvent({ ...confirmState, attempt: 'att-other' });
      await sleep(300);
      assert.ok(!(await exec("return !!document.querySelector('[data-testid=phone-words]')")), 'an event of another attempt is ignored');
      // the phone proved the code: its name and platform, the three words, the grants (Control off), Refuse and Approve
      await phoneEvent(confirmState);
      await $('[data-testid=phone-words]');
      const c = await exec(`const q = (s) => document.querySelector(s);
        return { name: q('[data-testid=phone-name]').textContent, head: q('[data-testid=phone-pair-ask] h3').textContent, words: [...q('[data-testid=phone-words]').children].map((w) => w.textContent),
          grants: ['summaries', 'transcripts', 'control'].map((k) => q('[data-testid=phone-grant-' + k + ']').checked), control: q('[data-testid=phone-grant-control]').closest('label').innerText,
          used: getComputedStyle(q('.ph-qr .used')).display, acts: [...q('#phone-pair-foot .acts').querySelectorAll('button')].map((b) => b.textContent), focus: document.activeElement.dataset.testid }`);
      assert.equal(c.name, 'iPhone 17');
      assert.match(c.head, /iPhone 17\s+wants access · iOS/);
      assert.deepEqual(c.words, ['amber', 'otter', 'nine']);
      assert.deepEqual(c.grants, [true, true, false], 'Summaries and Transcripts on, Control off by default');
      assert.match(c.control, /Answer requests and reply to a session \(both with Transcripts\), and stop a running turn\. Off unless you tick it\./, 'Control says what it allows, and that answering and replying need Transcripts');
      assert.notEqual(c.used, 'none', 'the code is marked used');
      assert.deepEqual(c.acts, ['Refuse', 'Approve']);
      assert.equal(c.focus, 'phone-approve');
      await shot('19q-phone-pair-confirm-light');
      await exec("document.documentElement.dataset.theme = 'dark'");
      await shot('19r-phone-pair-confirm-dark');
      await exec("document.documentElement.dataset.theme = 'light'");
      // Approve sends the grants as ticked: Control ticked here, Transcripts not
      await click('[data-testid=phone-grant-control]');
      await click('[data-testid=phone-grant-transcripts]');
      await click('[data-testid=phone-approve]');
      await hasText('[data-testid=phone-pair-result]', 'Paired with iPhone 17');
      assert.deepEqual(await phCalls('phones_pair_approve'), [{ attempt: 'att-1', grants: { summaries: true, transcripts: false, control: true } }]);
      await phoneEvent({ state: 'paired', phone: { name: 'iPhone 17', platform: 'ios' } }); // the same news by event: drawn once
      assert.equal(await exec("return document.querySelectorAll('[data-testid=phone-pair-result]').length"), 1);
      await shot('19s-phone-pair-paired');
      await click('[data-testid=phone-pair-close]');
      await dialogGone();
      assert.equal((await phCalls('phones_pair_cancel')).length, 0, 'a finished pairing is not cancelled on close');
      // Refuse
      await click('[data-testid=phone-pair-head]');
      await $('[data-testid=phone-qr] svg');
      await phoneEvent(confirmState);
      await click('[data-testid=phone-refuse]');
      await hasText('[data-testid=phone-pair-result]', 'iPhone 17 was refused');
      await $('[data-testid=phone-pair-again]');
      // a new code from the outcome, then expired (the core's event) and failed (its error said)
      await click('[data-testid=phone-pair-again]');
      await $('[data-testid=phone-qr] svg');
      await phoneEvent({ state: 'expired' });
      await hasText('[data-testid=phone-pair-result]', 'The code expired');
      await shot('19t-phone-pair-expired');
      await click('[data-testid=phone-pair-again]');
      await $('[data-testid=phone-qr] svg');
      await phoneEvent({ state: 'failed', error: 'The phone gave the wrong code three times.' });
      await hasText('[data-testid=phone-pair-result]', 'The phone gave the wrong code three times.');
      assert.equal(await exec("return document.querySelector('[data-testid=phone-pair-result]').getAttribute('role')"), 'alert');
      // closing while a code is open cancels it
      await click('[data-testid=phone-pair-again]');
      await $('[data-testid=phone-qr] svg');
      const before = (await phCalls('phones_pair_cancel')).length;
      await click('.dlg .dh [data-act=dialog-close]');
      await dialogGone();
      assert.equal((await phCalls('phones_pair_cancel')).length, before + 1, 'Cancel ends the pairing in the core');
    } finally { await phonesFakeOff(); await nav('#home'); }
  });

  await test('phones: Pair a phone… gives the LAN address to type and the others; a firewall that blocks this app on the Private network says so, and Allow on this network… asks Windows and checks again', async () => {
    await phonesFakeOn();
    try {
      await nav('#home');
      await nav('#computers');
      await click('[data-testid=phone-pair-head]');
      await $('[data-testid=phone-qr] svg');
      assert.equal(await text('[data-testid=phone-address]'), '192.168.1.20:47100', 'the first address, an IP the phone can reach, to type');
      assert.equal(await text('[data-testid=phone-address-more]'), '(or WORKSTATION.local:47100, WORKSTATION:47100)');
      await sleep(300);
      assert.ok(await exec("return document.querySelector('[data-testid=fw-notice]').hidden"), 'no notice while the firewall lets it in');
      await click('.dlg .dh [data-act=dialog-close]');
      await dialogGone();
      // blocked on the Private home network: the notice and its one button; Windows refusing the prompt is said, then allowing works
      await exec("window.__ph.fw = { blocked: true, profile: 'Private', reason: 'no_rule', fixable: true }; window.__ph.fwRefuse = true;");
      await click('[data-testid=phone-pair-head]');
      await hasText('[data-testid=fw-notice]', 'Windows Firewall blocks Harness Manager on this network');
      assert.equal(await text('[data-testid=fw-allow]'), 'Allow on this network…');
      await shot('19u-phone-pair-firewall');
      await click('[data-testid=fw-allow]');
      await hasText('[data-testid=fw-error]', 'did not get your permission');
      await exec('window.__ph.fwRefuse = false;');
      await click('[data-testid=fw-allow]');
      await hasText('[data-testid=fw-ok]', 'now lets them in');
      assert.equal((await phCalls('firewall_allow')).length, 2);
      await click('.dlg .dh [data-act=dialog-close]');
      await dialogGone();
      // a Public network: what to change in Windows, and no button (the app never allows Public)
      await exec("window.__ph.fw = { blocked: true, profile: 'Public', reason: 'no_rule', fixable: false };");
      await click('[data-testid=phone-pair-head]');
      await hasText('[data-testid=fw-notice]', 'Windows treats this network as Public');
      assert.ok(!(await exec("return !!document.querySelector('[data-testid=fw-allow]')")), 'no Allow button on a Public network');
      await click('.dlg .dh [data-act=dialog-close]');
      await dialogGone();
      // Pair a computer… › Show a code has the same exposure and the same notice
      await exec("window.__ph.fw = { blocked: true, profile: 'Private', reason: 'block_rule', fixable: true };");
      await click('[data-testid=pair-way]');
      await hasText('[data-testid=pair-show-body] [data-testid=fw-notice]', 'Windows Firewall blocks Harness Manager');
      await $('[data-testid=pair-show-body] [data-testid=fw-allow]');
      await click('[data-testid=pair-cancel]');
      await dialogGone();
    } finally { await exec('if (window.__ph) { window.__ph.fw = null; window.__ph.fwRefuse = false; }'); await phonesFakeOff(); await nav('#home'); }
  });

  await test('phones: the Phones list on Computers: platform, route, last seen, the grants as switches saved at once, Revoke… with a confirmation and the acknowledgements', async () => {
    await phonesFakeOn();
    try {
      await nav('#home');
      await nav('#computers');
      await $('[data-testid=phones] [data-testid=phone-ph-iphone]');
      const d = await exec(`const q = (s) => document.querySelector(s), row = (id) => q('[data-testid=phone-' + id + ']');
        return { count: q('[data-testid=phones-count]').textContent, rows: [...document.querySelectorAll('[data-testid=phones] .ph-row')].map((r) => r.querySelector('b').textContent),
          iphone: row('ph-iphone').querySelector('[data-testid=phone-line]').textContent, pixel: row('ph-pixel').querySelector('[data-testid=phone-line]').textContent,
          pixelGrants: ['summaries', 'transcripts', 'control'].map((k) => q('[data-testid=phone-ph-pixel-' + k + ']').checked),
          after: !!q('[data-testid=computer-cards] + [data-testid=phones] + [data-testid=computers]'), note: q('[data-testid=phones] .pc-note').textContent,
          primary: document.querySelectorAll('#sheet .page-head .btn.tonal').length + document.querySelectorAll('#sheet .btn.primary').length, small: [...document.querySelectorAll('[data-testid=phones] *')].filter((e) => e.childElementCount === 0 && e.textContent.trim() && parseFloat(getComputedStyle(e).fontSize) < 12).map((e) => e.textContent) }`);
      assert.equal(d.count, '2', 'a revoked phone is not listed');
      assert.deepEqual(d.rows, ['iPhone 17', 'Pixel 9']);
      assert.match(d.iphone, /^iOS · direct · last seen now · paired (\d+ \w+|\w+ \d+)$/, d.iphone);
      assert.match(d.pixel, /^Android · through your hub · last seen 3 d ago · paired/, d.pixel);
      assert.deepEqual(d.pixelGrants, [true, false, false]);
      assert.ok(d.after, 'between the computer cards and How your computers sync');
      assert.match(d.note, /never a full peer/);
      assert.equal(d.primary, 0, 'no main action in the head until a way to sync is chosen');
      assert.deepEqual(d.small, [], 'nothing under 12 px');
      await shot('19u-phones-list-light');
      await exec("document.documentElement.dataset.theme = 'dark'");
      await shot('19v-phones-list-dark');
      await exec("document.documentElement.dataset.theme = 'light'");
      // a switch saves the phone's three grants together
      await click('[data-testid=phone-ph-pixel-control]');
      await waitFor(async () => (await phCalls('phones_set_grants')).length === 1, 'the grants saved');
      assert.deepEqual(await phCalls('phones_set_grants'), [{ id: 'ph-pixel', grants: { summaries: true, transcripts: false, control: true } }]);
      await waitFor(() => exec("return document.querySelector('[data-testid=phone-ph-pixel-control]').checked"), 'drawn on');
      // Revoke… asks first; Cancel keeps the phone
      await click('[data-testid=phone-revoke-ph-pixel]');
      await hasText('.modal-card .dlg-text', 'Revoke Pixel 9?');
      await click('.modal-card [data-act=dialog-close].btn-secondary');
      await dialogGone();
      assert.equal((await phCalls('phones_revoke')).length, 0, 'nothing revoked on Cancel');
      // confirmed: the acknowledgements, then the list without it
      await click('[data-testid=phone-revoke-ph-pixel]');
      await click('#confirm-ok');
      await $('[data-testid=phone-acks]');
      const acks = await exec("return ['connection', 'hub', 'push'].map((k) => document.querySelector('[data-testid=phone-ack-' + k + ']').innerText)");
      assert.deepEqual(acks, ['Its open connections cut: confirmed', 'Its hub token and mailbox deleted: not confirmed', 'Its push handle removed from the relay: not used yet']);
      await shot('19w-phone-revoked');
      await click('.modal-card .btn-primary[data-act=dialog-close]');
      await dialogGone();
      // it stays a week, without its switches, with its acknowledgements as the list gives them
      await waitFor(async () => (await exec("return !document.querySelector('[data-testid=phone-ph-pixel-control]')")), 'the revoked phone without its switches');
      assert.match(await text('[data-testid=phone-ph-pixel] [data-testid=phone-line]'), /^Revoked \w+ \w+ · connection confirmed · hub not confirmed · push not used yet$/);
      assert.equal(await text('[data-testid=phones-count]'), '1');
      await shot('19x-phones-list-revoked');
    } finally { await phonesFakeOff(); await nav('#home'); }
  });

  // ---- leaving a hub whose token an earlier version kept without its hub: offered, and said honestly ----
  await test('hub: with a token of unknown hub the ⋯ still offers Leave the hub…, and leaving says the hub still lists this computer, never "Left the hub"', async () => {
    await exec(`
      const t = window.__TAURI__, real = window.__hubReal || t.core;
      window.__hubReal = real;
      const said = 'The hub at https://hub.example still lists this computer: its token comes from an earlier version that did not record which hub gave it, so it was not sent.';
      const legacy = (c) => ({ ...c, mode: 'hub', hub: { ...(c.hub || {}), url: 'https://hub.example', joined: false, rejoin: true, rejoin_text: 'Join your hub again to keep syncing', ring: false } });
      t.core = { ...real, invoke: async (cmd, a, o) => {
        if (a && a.op === 'computers_status') return legacy(await real.invoke(cmd, a, o));
        if (a && a.op === 'hub_leave') return { ...(await real.invoke(cmd, { ...a, op: 'computers_status' }, o)), still_listed: window.__hubSaid || said };
        return real.invoke(cmd, a, o);
      } };`);
    try {
      await nav('#computers');
      await hasText('[data-testid=hub-rejoin]', 'Join your hub again');
      await click('[data-testid=sync-hub-menu]');
      await click('.menu [data-testid=hub-leave]');
      await hasText('.modal-card', 'Leave the hub?');
      await click('#confirm-ok');
      await hasText('#notice-text', 'still lists this computer');
      assert.ok(!(await text('#notice-text')).includes('Left the hub'));
      await shot('56-hub-leave-still-listed');
      // a removal the hub never answered is unconfirmed, and the notice says only that
      await exec(`window.__hubSaid = 'No answer from the hub at https://hub.example (timed out), so its removal of this computer is not confirmed. To check, look at the computers another computer on that hub lists.'`);
      await click('[data-testid=sync-hub-menu]');
      await click('.menu [data-testid=hub-leave]');
      await click('#confirm-ok');
      await hasText('#notice-text', 'not confirmed');
      assert.ok(!(await text('#notice-text')).includes('still lists'), await text('#notice-text'));
    } finally { await exec('if (window.__hubReal) { window.__TAURI__.core = window.__hubReal; window.__hubReal = null; } window.__hubSaid = null;'); }
  });

  await test('computers: one with this computer\'s name that is not heard from is told apart, and a history still being read says how much is here', async () => {
    const day = 86400000;
    await exec(`const t = window.__TAURI__; window.__core = t.core;
      const pc = (id, name, seen, applied) => ({ id, name, os: 'windows', app_version: '1.33.0', last_seen: seen, last_seq: 10000, applied_seq: applied, transport: 'hub', running: [], connected: false, gap: null });
      t.core = { ...t.core, invoke: (cmd, a, o) => window.__core.invoke(cmd, a, o).then((r) => (a && a.op === 'computers_status' ? { ...r, mode: 'hub', hub: { ...r.hub, joined: true, ring: true, url: 'https://hub.example' },
        peers: [pc('main-1', 'MAINPC', Date.now(), 9300), pc('old-1', r.this.name.toLowerCase(), Date.now() - ${8 * day}, 10000)] } : r)) };`);
    try {
      await nav('#home');
      await nav('#computers');
      await hasText('[data-testid=reading-main-1]', '93% of its history is here');
      await hasText('[data-testid=namesake-old-1]', 'before it was reinstalled');
      assert.deepEqual(await exec("return ['namesake-main-1', 'reading-old-1'].filter((t) => document.querySelector(`[data-testid=${t}]`))"), [], 'each note only where it holds');
      const names = await exec("return import('./computers.js').then((m) => m.computersStatus().then((c) => m.scopeItems(c, 'all', () => {}).map((i) => i.label)))");
      assert.equal(names[2], 'MAINPC');
      assert.match(names[3], /, last heard 8 d.* ago$/, 'the two of one name are told apart in a list');
      await shot('computers-namesake');
    } finally { await exec('window.__TAURI__.core = window.__core'); await nav('#home'); }
  });

  await test('apps: Install… lists the ways that fit Windows, and one whose package manager is missing says so and cannot be pressed', async () => {
    const real = (await exec("return import('./core.js').then((c) => c.call('apps'))")).apps;
    const ways = real.flatMap((a) => a.install);
    assert.ok(ways.length && ways.every((m) => !/\bbash\b/.test(m.command)), 'no bash script on Windows: ' + ways.map((m) => m.command).join(' | '));
    if (process.env.HRM_E2E_ONLY) console.log('     ' + real.find((a) => a.id === 'claude').install.concat(real.find((a) => a.id === 'opencode').install).map((m) => `${m.id}: ${m.missing || 'can run'}`).join(', '));
    // one tool not installed, with one way that runs and one that does not, then with none
    const mock = (install) => exec(`const t = window.__TAURI__; window.__core = window.__core2 || t.core; window.__core2 = window.__core;
      t.core = { ...window.__core, invoke: (cmd, a, o) => window.__core.invoke(cmd, a, o).then((r) => (a && a.op === 'apps' ? { ...r, apps: r.apps.map((x) => (x.id === 'opencode' ? { ...x, path: null, version: null, copies: [], update: null, install: ${JSON.stringify(install)} } : x)) } : r)) };`);
    const npm = { id: 'npm', label: 'npm', command: 'npm install -g @opencode/cli@latest', missing: null }, choco = { id: 'choco', label: 'Chocolatey', command: 'choco install opencode -y', missing: 'Chocolatey' };
    const off = (id) => exec('return document.querySelector(`[data-testid=method-${arguments[0]}] button`).disabled', [id]);
    try {
      await mock([npm, choco]);
      await nav('#home');
      await nav('#apps');
      await click('[data-testid=app-install-opencode]');
      await hasText('[data-testid=method-choco]', 'Cannot run: Chocolatey was not found on this computer.');
      assert.deepEqual([await off('npm'), await off('choco')], [false, true]);
      await shot('apps-install-missing');
      await click('.modal-foot [data-act=dialog-close]');
      await dialogGone();
      await mock([choco]);
      await nav('#home');
      await nav('#apps');
      await click('[data-testid=app-install-opencode]');
      await hasText('.modal-card', 'None of these can run yet.');
      await click('.modal-foot [data-act=dialog-close]');
      await dialogGone();
    } finally { await exec('window.__TAURI__.core = window.__core2 || window.__TAURI__.core; window.__core2 = null;'); await nav('#home'); }
  });

  await test('a first sync shows how far it is: the card and the column of Computers, the ring and menu of the computer button, the strip on Sessions; then it is done', async () => {
    // the run itself, on a clock of its own
    const told = await exec(`return import('./sync-progress.js').then((m) => {
      const p = (id, last, applied, more) => ({ id, name: id, last_seq: last, applied_seq: applied, ...more }), out = [], min = 60000;
      const at = (t, c) => { const r = m.trackSync({ reading: null, error: null, ...c }, t * min); out.push(r && { state: r.state, pct: r.pct, left: r.left === null ? null : Math.round(r.left / min), text: m.leftText(r), first: r.first }); };
      m.closeSync();
      at(0, { peers: [p('a', 1000, 600)], reading: 'a' });                                 // an everyday sync
      at(0, { peers: [p('a', 100000, 0)] });                                               // behind, but nothing reads it
      at(0, { peers: [p('a', 100000, 0, { error: 'update' })], reading: 'a' });            // waits for an update of this one
      at(1, { peers: [p('a', 100000, 0), p('b', 100000, 0)], reading: 'a' });
      at(2, { peers: [p('a', 100000, 10000), p('b', 100000, 0)], reading: 'a' });
      at(4, { peers: [p('a', 100000, 30000), p('b', 100000, 0)], reading: 'a' });
      at(5, { peers: [p('a', 200000, 30000), p('b', 100000, 0)], reading: 'a' });          // more arrived there: never back
      at(6, { peers: [p('a', 100000, 40000), p('b', 100000, 0)], error: 'the hub' });
      at(7, { peers: [p('a', 100000, 99990), p('b', 100000, 99900)] });
      at(8, { peers: [p('a', 100000, 100000), p('b', 100000, 100000)] });
      m.closeSync(); at(9, { peers: [p('a', 100000, 100000)] });
      at(10, { peers: [p('a', 100000, 90000)], reading: 'a' }); at(11, { peers: [p('a', 100000, 100000)] }); // a catch-up
      at(20, { peers: [p('a', 100000, 10)], reading: 'a' }); at(22, { peers: [p('a', 100000, 10)] }); at(24, { peers: [p('a', 100000, 10)] }); // no one reads on
      m.closeSync();
      return out;
    })`);
    assert.deepEqual(told.slice(0, 3), [null, null, null], 'nothing for an everyday sync, for one nobody reads, or one that waits for an update');
    assert.deepEqual(told[3], { state: 'reading', pct: 0, left: null, text: 'Working out the time left', first: true });
    assert.deepEqual(told.slice(4, 6).map((r) => [r.pct, r.left]), [[5, null], [15, 17]], 'no time in the first two minutes');
    assert.equal(told[6].pct, 15, 'the percentage waits, it does not go back');
    assert.deepEqual([told[7].state, told[7].pct, told[7].text], ['paused', 20, 'Paused']);
    assert.deepEqual(told.slice(8, 11).map((r) => r && [r.state, r.pct]), [['done', 100], ['done', 100], null]);
    assert.deepEqual([told[11].first, told[12]], [false, null], 'a catch-up ends without a word');
    assert.deepEqual([told[13].state, told[14].state, told[15]], ['reading', 'reading', null], 'one that nobody reads on is not waited for');

    // the same in the window, the status of the core replaced
    await exec(`const t = window.__TAURI__; window.__core = t.core; window.__sync = { main: 0, old: 720000, reading: 'old-1', error: null };
      const pc = (id, name, last, applied) => ({ id, name, os: 'windows', app_version: '1.34.0', last_seen: Date.now() - 600000, last_seq: last, applied_seq: applied, transport: 'hub', running: [], connected: false, gap: null });
      t.core = { ...t.core, invoke: (cmd, a, o) => window.__core.invoke(cmd, a, o).then((r) => (a && a.op === 'computers_status' ? { ...r, mode: 'hub', reading: window.__sync.reading, error: window.__sync.error, hub: { ...r.hub, joined: true, ring: true, url: 'https://hub.example' },
        peers: [pc('main-1', 'MAINPC', 1000000, window.__sync.main), pc('old-1', 'OLD-PC', 1000000, window.__sync.old), pc('tiny-1', 'NOTEBOOK', 300, 300)] } : r)) };`);
    const now = async (s) => { await exec('Object.assign(window.__sync, arguments[0])', [s]); await nav('#home'); await nav('#computers'); await drawn(); };
    const gone = (id) => exec('return !document.querySelector(`[data-testid=${arguments[0]}]`)', [id]);
    try {
      await now({});
      await hasText('[data-testid=sync-card]', 'First sync');
      assert.equal(await text('[data-testid=sync-pct]'), '36%');
      await hasText('[data-testid=sync-step-old-1]', '720,000 of 1,000,000');
      await hasText('[data-testid=sync-step-main-1]', 'Waiting its turn');
      assert.equal(await exec("return document.querySelector('.sy-steps').firstElementChild.dataset.testid"), 'sync-step-old-1', 'the one read now stands before the one that waits');
      assert.ok(await gone('sync-step-tiny-1'), 'a computer that is all here is not in the card');
      await hasText('[data-testid=sync-cell-old-1]', 'Reading, 72%');
      await hasText('[data-testid=computer-tiny-1]', 'Through the hub');
      assert.ok(await gone('reading-old-1'), 'not said twice');
      assert.equal(await exec("const r = document.querySelector('.sy-rail'); return [r.getAttribute('role'), r.getAttribute('aria-valuenow')].join()"), 'progressbar,36');
      assert.ok(await exec("const b = document.getElementById('computer'); return b.querySelector('.sy-ring').getBoundingClientRect().width > 10 && !b.querySelector('.pc-ic').getBoundingClientRect().width"), 'the ring stands for the icon');
      await shot('sync-progress-computers');
      await click('#computer');
      await hasText('[data-testid=pcm-progress]', 'First sync, 36%');
      await hasText('[data-testid=pcm-old-1]', '72% here');
      await hasText('[data-testid=pcm-main-1]', 'waiting');
      await shot('sync-progress-menu');
      await page.keyboard.press('Escape');
      await nav('#sessions'); await drawn();
      await hasText('[data-testid=sync-strip]', 'The history of OLD-PC is still coming in');
      await shot('sync-progress-sessions');
      // the strip follows the next look at the status without the page being drawn again
      await exec("window.__sync.reading = null; window.__sync.error = 'the hub did not answer'; return import('./computers.js').then((m) => m.computersStatus()).then(() => null)");
      await hasText('[data-testid=sync-strip]', 'Sync is paused at 36%');
      await click('[data-testid=sync-see]');
      await hasText('[data-testid=sync-left]', 'Paused');
      await hasText('[data-testid=sync-cell-old-1]', 'Paused at 72%');
      await shot('sync-progress-paused');
      await now({ main: 1000000, old: 1000000, reading: null, error: null });
      await hasText('[data-testid=sync-card]', '100%');
      assert.ok(await gone('sync-cell-old-1') && await exec("return document.getElementById('pc-sync').hidden"), 'the column and the button are as ever');
      await shot('sync-progress-done');
      await click('[data-testid=sync-close]');
      await waitFor(() => gone('sync-card'), 'the card closed');
      await nav('#sessions'); await drawn();
      assert.ok(await gone('sync-strip'));
    } finally { await exec("window.__TAURI__.core = window.__core; return import('./sync-progress.js').then((m) => { m.closeSync(); m.drawSync(); })"); await nav('#home'); }
  });

  await test('phones (needs the phone operations): Pair a phone… shows the core\'s own QR code and six digits, and Cancel ends the pairing', async () => {
    await nav('#home');
    await nav('#computers');
    await click('[data-testid=phone-pair-head]');
    await $('[data-testid=phone-qr] svg path');
    assert.match(await text('[data-testid=phone-code]'), /^\d{3} \d{3}$/);
    assert.match(await text('[data-testid=phone-pair-left]'), /^[12]:\d\d left$/);
    assert.equal((await exec("return window.__TAURI__.core.invoke('call', { op: 'phones_pair_status', args: {} })")).state, 'waiting');
    await click('.dlg .dh [data-act=dialog-close]');
    await dialogGone();
    await waitFor(async () => { const s = await exec("return window.__TAURI__.core.invoke('call', { op: 'phones_pair_status', args: {} })"); return !s || s.state !== 'waiting'; }, 'the pairing cancelled');
  });
  await test('phones (needs the phone operations): the Phones card from phones_list, empty on a computer with no phone', async () => {
    await nav('#home');
    await nav('#computers');
    await $('[data-testid=phones] [data-testid=phones-none]');
    assert.equal(await text('[data-testid=phones-count]'), '0');
    assert.equal(execFileSync(path.join(appDir, 'hrm.exe'), ['phones', 'list', '--json'], { env, encoding: 'utf8' }).trim(), '[]', 'hrm phones list agrees');
  });

  // Sync now is in this computer's ⋯ while sync is on (and on a paired computer's card)
  const syncNow = async () => { await click('[data-testid=computer-cards] .pc [data-act=pc-menu]'); await click('.menu [data-testid=computers-now]'); };
  if (process.env.HRM_E2E_SYNC) await test('computers: a second computer in the sync folder reaches Settings, the chip, the Overview, Sessions and Projects', async () => {
    const { createHash } = await import('node:crypto');
    // the other computer's folder: its record, one journal chunk (two usage rows and a session), its manifest and presence
    const sync = path.join(sb, 'sync'), dev = 'e2e-laptop-0000', inc = 'inc-e2e-1', devDir = path.join(sync, 'devices', dev);
    const key = 'github.com/example/platform-gitops', cwd = 'C:\\laptop\\Projects\\platform-gitops', t0 = Date.now() - 3600000;
    const usage = (n) => ({ request_id: `claude:laptop-s1:m${n}`, profile: 'claude-main', harness: 'claude', ts: t0 + n * 60000, model: 'claude-opus-5-5', project: cwd, session_id: 'laptop-s1', input: 1000, output: 200, cache_read: 500, cache_write: 0, ttft_ms: 900, gen_ms: 4000, cost_usd: 0.0081, price_rev: 'e2e' });
    const session = { harness: 'claude', profile: 'claude-main', id: 'laptop-s1', title: 'Rotate the staging certificates', cwd, started_at: t0, last_active_at: t0 + 120000, prompts: 2, tool_calls: 2, failed: 0, messages: 4, model: 'claude-opus-5-5', tokens: 3400, source_path: '', project_key: key, project_name: 'platform-gitops', open: false, tags: [] };
    const chunk = jl([{ seq: 1, ts: t0, op: 'usage', key: usage(1).request_id, data: usage(1) }, { seq: 2, ts: t0 + 60000, op: 'usage', key: usage(2).request_id, data: usage(2) },
      { seq: 3, ts: t0 + 120000, op: 'session', key: 'claude/claude-main/laptop-s1', data: session }]);
    const file = `${inc}-1-3.jsonl`;
    write(path.join(devDir, 'journal', file), chunk);
    write(path.join(devDir, 'device.json'), JSON.stringify({ id: dev, name: 'LAPTOP', os: 'windows', app_version: '1.3.2', incarnation: inc, roots: { [key]: cwd }, updated_at: Date.now() }));
    write(path.join(devDir, 'manifest.json'), JSON.stringify({ incarnation: inc, last_seq: 3, chunks: [{ file, from: 1, to: 3, sha256: createHash('sha256').update(chunk).digest('hex'), bytes: Buffer.byteLength(chunk) }] }));
    write(path.join(devDir, 'presence.json'), JSON.stringify({ at: Date.now(), app_version: '1.3.2', running: [{ profile: 'claude-main', harness: 'claude', project: key, project_name: 'platform-gitops', session_id: 'laptop-s1', cwd, started_at: Date.now() - 600000 }], accounts: { 'claude-main': { tokens_5m: 5000, requests_5m: 4 } }, tps_5m: 16 }));
    // the folder is chosen (what the Change… button does after the picker), then Sync now runs a round
    await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_set', args: { sync_mode: 'folder', sync_folder: arguments[0] } })", [sync]);
    assert.equal(JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).sync_mode, 'folder', 'saved in settings');
    await nav('#computers');
    await $('[data-testid=sync-folder].on');
    await hasText('[data-testid=page-status]', 'through a folder');
    assert.deepEqual(await exec("return [document.querySelector('[data-testid=sync-folder] .pill').textContent, document.querySelector('[data-testid=sync-folder-path]').textContent, document.querySelector('[data-testid=sync-folder-pick]').textContent]"), ['In use', sync, 'Change…'], 'the folder is the way in use, with its path');
    // Stop syncing… sits in the folder's ⋯ and asks first; Cancel leaves the folder on
    await click('[data-testid=sync-folder-menu]');
    await click('.menu [data-testid=sync-off]');
    await hasText('.modal-card', 'Leave the folder?');
    await click('.modal-card .modal-foot [data-act=dialog-close]');
    await $('[data-testid=sync-folder].on');
    await syncNow();
    await waitFor(async () => (await text('[data-testid=computer-cards]')).includes('LAPTOP'), 'the other computer listed');
    const cards = await exec(`return [...document.querySelectorAll('[data-testid=computer-cards] .pc')].map((d) => d.innerText.replace(/\\s+/g, ' '))`);
    assert.equal(cards.length, 2);
    assert.ok(/This computer.*Through the folder/.test(cards[0]), cards[0]);
    // (each fact names itself to a screen reader, "System: Windows", and the row's text carries those labels)
    assert.ok(/LAPTOP.*System: Windows.*App version: 1\.3\.2.*Last seen: (Now|.* ago).*Connection: Through the folder.*1 session running/.test(cards[1]), cards[1]);
    assert.ok(fs.existsSync(path.join(sync, 'devices')) && fs.readdirSync(path.join(sync, 'devices')).length === 2, 'this computer wrote its own record beside the other');
    // another computer's ⋯: Sync now and Forget…; no address to edit for one that is not paired
    await click('[data-testid=pc-menu-' + dev + ']');
    assert.deepEqual(await exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent + (b.classList.contains('danger') ? ' (danger)' : ''))"), ['Sync now', 'Details…', 'Forget… (danger)']);
    await click('.menu [data-testid=pc-details]');
    assert.match((await text('[data-testid=pc-details-body]')).replace(/\s+/g, ' '), /Reached folder · .*Last pull.*Journal 3 of 3 entries applied here/, 'Details…: how it is reached and how much of its journal is applied');
    await page.keyboard.press('Escape');
    await hasText('[data-testid=last-round]', 'Last round');
    await page.mouse.move(640, 700);
    await shot('19b-two-computers');
    // the chip: a dot per computer, both heard from lately
    const chip = await exec(`const el = document.getElementById('pcs'); return { hidden: el.hidden, dots: el.querySelectorAll('.cdot').length, on: el.querySelectorAll('.cdot.on').length, text: el.textContent, names: [...el.querySelectorAll('.cdot')].map((a) => a.title) }`);
    assert.equal(chip.hidden, false, 'the chip shows with sync on');
    assert.equal(chip.dots, 2, 'a dot per computer, as the reference draws it');
    assert.equal(chip.on, 2, 'both heard within three minutes');
    assert.equal(chip.text, '2 computers', chip.text);
    assert.ok(chip.names.some((n) => n.includes('LAPTOP')), 'the full name on hover: ' + chip.names);
    // the Overview: the computers' choice, the other computer's session under Running now with a count per computer, the
    // account's row naming the computer it runs on, the Activity switch and each computer's 53-week total
    await nav('#home');
    await $('[data-testid=scope]');
    await hasText('[data-testid=running-count]', '0 here · 1 on ');
    await hasText('[data-testid=running-count]', 'LAPTOP');
    await hasText('[data-testid=running-now] [data-testid=run-row]', 'LAPTOP');
    assert.equal(await exec("return document.querySelectorAll('[data-testid=running-now] [data-act=home-live-pc]').length"), 1, 'the count of a computer with sessions shows that computer\'s alone');
    assert.ok((await exec("return document.querySelector('[data-testid=lane-claude-main]').title")).includes('LAPTOP'), 'the account running there names that computer on hover');
    assert.ok((await exec("return [...document.querySelectorAll('[data-testid=activity-pc] button')].map((a) => a.title).join(' ')")).includes('LAPTOP'), 'the year clock has a switch per computer, with the name on hover');
    await hasText('[data-testid=activity] .year-clock-pcs', 'LAPTOP: 3.4k');
    assert.ok((await exec("const s = document.getElementById('sheet'); return s.scrollWidth <= s.clientWidth")), 'nothing on the Overview is wider than the page');
    await shot('19c-overview-all-computers');
    // three computers with long names (the owner's case): the switch stays inside the year clock's card
    await page.setViewportSize({ width: 1700, height: 800 });   // wide enough for the switch to show the names
    try { const got = await exec("const q = (s) => document.querySelector(s), r = (e) => e.getBoundingClientRect(), seg = q('[data-testid=activity-pc] .seg'), b = seg.lastElementChild; const shown = getComputedStyle(b.querySelector('.pc-name')).display !== 'none'; b.querySelector('.pc-name').textContent = 'DEVELOPMENT-WORKSTATION'; seg.append(b.cloneNode(true), b.cloneNode(true)); const out = [shown, Math.round(r(seg).right) <= Math.round(r(q('[data-testid=activity]')).right), Math.round(r(seg.lastElementChild).right) <= Math.round(r(seg).right), r(q('[data-testid=activity] .panel-title')).height < 30]; seg.lastElementChild.remove(); seg.lastElementChild.remove(); return out"); assert.equal(got.join(), 'true,true,true,true', 'the switch of the year clock shows the names, stays inside its card with long ones, keeps its buttons inside itself, and the title stays on one line: ' + got); } finally { await page.setViewportSize({ width: 1280, height: 800 }); }
    await click('[data-testid=activity-pc-' + dev + ']');
    await hasText('[data-testid=activity] .year-clock-center', 'LAPTOP');
    await hasText('[data-testid=activity] .year-clock-center', '3.4k');
    await click('[data-testid=scope]');
    await click('[data-testid=scope-here]');
    await waitFor(async () => (await text('[data-testid=scope]')).includes('This computer'), 'This computer picked');
    assert.equal(await exec("return localStorage.getItem('hm.scope')"), 'here', 'remembered');
    await shot('19d-overview-this-computer');
    await click('[data-testid=scope]');
    await click('[data-testid=scope-all]');
    await waitFor(async () => (await text('[data-testid=scope]')).includes('All computers'), 'every computer again');
    // Sessions: the Computer column, the filter, and the session open on the other computer
    await nav('#sessions?days=all');
    await $('[data-testid=session-laptop-s1] .a-pc');
    assert.ok((await text('[data-testid=session-laptop-s1] .a-pc')).includes('LAPTOP'));
    assert.ok((await text('[data-testid=session-s-main-1] .a-pc')).trim().length > 0, 'this computer named on its own session');
    await click('[data-testid=pc-' + dev + ']');
    await waitFor(async () => !(await exec("return !!document.querySelector('[data-testid=session-s-main-1]')")) && (await exec("return !!document.querySelector('[data-testid=session-laptop-s1]')")), 'only the other computer\'s sessions');
    await shot('19e-sessions-computer');
    await click('[data-testid=pc-here]');
    await waitFor(async () => (await exec("return !!document.querySelector('[data-testid=session-s-main-1]')")) && !(await exec("return !!document.querySelector('[data-testid=session-laptop-s1]')")), 'only this computer\'s sessions');
    await click('[data-testid=pc-all]');
    await hasText('[data-testid=session-laptop-s1] .a-when', 'Running on LAPTOP');
    await click('[data-testid=read-laptop-s1]');
    await hasText('[data-testid=pane-primary]', 'Follow');
    // the pane of another computer's session has no ⋯: its log, name and terminal are there
    assert.equal(await exec("return document.querySelectorAll('[data-testid=pane-menu]').length"), 0);
    // Projects: the repository both computers have carries two dots; the counts sum both
    await nav('#sessions?list=projects&days=all');
    const card = () => exec("return [...document.querySelectorAll('[data-testid^=pcard-]')].find((c) => c.innerText.includes('platform-gitops'))?.querySelector('[data-testid=pcard-pcs]')?.outerHTML || ''");
    await waitFor(card, 'the repository card with its computers');
    assert.equal((await card()).match(/<i class="cdot /g).length, 2, 'a dot per computer that has the repository: ' + (await card()));
    assert.ok(!(await card()).includes('not cloned'), 'this computer has it');
    await shot('19f-projects-computers');
  });

  // ---- Pi and Oh My Pi (WP-1) ----
  await test('Pi and Oh My Pi: seeded sessions appear in the window and in hrm sessions and hrm usage', async () => {
    const t = Date.now();
    const iso = (ms) => new Date(ms).toISOString();
    const usage = (i, o, cr) => ({ input: i, output: o, cacheRead: cr, cacheWrite: 0, totalTokens: i + o + cr, cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, total: 0 } });
    const reply = (content, i, o, cr, began, model) => ({ role: 'assistant', content, api: 'anthropic-messages', provider: 'anthropic', model, usage: usage(i, o, cr), stopReason: 'stop', timestamp: began });
    // Pi names the folder after the path with / \ : replaced by -, wrapped in --
    const piDir = path.join(home, '.pi', 'agent', 'sessions', `--${repo.replace(/^[/\\]/, '').replace(/[/\\:]/g, '-')}--`);
    write(path.join(piDir, `${iso(t).replace(/[:.]/g, '-')}_pi-e2e-1.jsonl`), jl([
      { type: 'session', version: 3, id: 'pi-e2e-1', timestamp: iso(t), cwd: repo },
      { type: 'message', id: 'u1', parentId: null, timestamp: iso(t + 1000), message: { role: 'user', content: 'Rotate the Longhorn backup credentials', timestamp: t + 1000 } },
      { type: 'message', id: 'a1', parentId: 'u1', timestamp: iso(t + 4000), message: reply([{ type: 'toolCall', id: 'c1', name: 'bash', arguments: { command: 'kubectl -n longhorn get secret' } }], 700, 50, 100, t + 2000, 'claude-opus-5-5') },
      { type: 'message', id: 'r1', parentId: 'a1', timestamp: iso(t + 4100), message: { role: 'toolResult', toolCallId: 'c1', toolName: 'bash', content: [{ type: 'text', text: 'minio-creds   Opaque' }], isError: false, timestamp: t + 4100 } },
      { type: 'message', id: 'a2', parentId: 'r1', timestamp: iso(t + 6000), message: reply([{ type: 'text', text: 'Rotated.' }], 800, 20, 700, t + 5000, 'claude-opus-5-5') },
    ]));
    // Oh My Pi: a folder under home is `-<relative>`, and a 256-byte title slot comes before the header
    const slot = (pad) => JSON.stringify({ type: 'title', v: 1, title: 'Pin the ArgoCD image', updatedAt: iso(t), pad });
    const titleLine = slot(' '.repeat(255 - slot('').length)) + '\n';
    assert.equal(Buffer.byteLength(titleLine), 256);
    const ompDir = path.join(home, '.omp', 'agent', 'sessions', `-${path.relative(home, repo).replace(/[/\\:]/g, '-')}`);
    write(path.join(ompDir, `${iso(t).replace(/[:.]/g, '-')}_omp-e2e-1.jsonl`), titleLine + jl([
      { type: 'session', version: 3, id: 'omp-e2e-1', timestamp: iso(t), cwd: repo },
      { type: 'message', id: 'u1', parentId: null, timestamp: iso(t + 1000), message: { role: 'user', content: 'Pin the ArgoCD image to a digest', timestamp: t + 1000 } },
      { type: 'message', id: 'a1', parentId: 'u1', timestamp: iso(t + 3000), message: reply([{ type: 'text', text: 'Pinned.' }], 400, 30, 0, t + 1500, 'gpt-6') },
      { type: 'model_usage', id: 'm1', parentId: 'a1', timestamp: iso(t + 3500), purpose: 'title', api: 'openai-completions', provider: 'openai', model: 'gpt-6', usage: usage(100, 8, 0), stopReason: 'stop' },
    ]));
    // the tools' homes exist now: init adds their main profiles, as the first run does for installed tools
    hrm('init');
    hrm('index', 'refresh'); // the new accounts' session files into the index now (the app's walk would, in time)
    const hs = hrm('harnesses');
    assert.ok(hs.includes('pi ') && hs.includes('Oh My Pi'), `hrm harnesses lists both:\n${hs}`);
    const names = JSON.parse(hrm('list', '--json')).map((p) => p.name);
    assert.ok(names.includes('pi-main') && names.includes('omp-main'), `main profiles added: ${names}`);
    const u = JSON.parse(hrm('usage', '--json'));
    assert.equal(u.by_profile['pi-main'].reduce((a, b) => a + b, 0), 1570, 'Pi: input + output of both replies');
    assert.equal(u.by_profile['omp-main'].reduce((a, b) => a + b, 0), 538, 'Oh My Pi: the reply and the title call');
    // the app rescans sessions on its own schedule; the listing is read until both are there (briefly)
    let sessions = '';
    for (let i = 0; i < 20 && !(sessions.includes('pi-e2e-1') && sessions.includes('omp-e2e-1')); i++) { if (i) await sleep(500); sessions = hrm('sessions'); }
    const logFile = path.join(data, 'logs', 'harness-manager.log');
    const diag = () => `${sessions} | accounts now: ${JSON.parse(hrm('list', '--json')).map((p) => p.name)} | log: ${fs.existsSync(logFile) ? fs.readFileSync(logFile, 'utf8').trim().split('\n').slice(-6).join(' | ') : '-'}`.replace(/\s+/g, ' ');
    assert.ok(sessions.includes('Rotate the Longhorn backup credentials') && sessions.includes('pi-e2e-1'), diag());
    assert.ok(sessions.includes('Pin the ArgoCD image') && sessions.includes('omp-e2e-1'), diag());
    await nav('#sessions');
    await $('[data-testid=session-pi-e2e-1]');
    await hasText('[data-testid=session-pi-e2e-1]', 'Rotate the Longhorn');
    await hasText('[data-testid=session-omp-e2e-1]', 'Pin the ArgoCD image');
    await nav('#accounts');
    await $('[data-testid=row-pi-main]');
    await $('[data-testid=row-omp-main]');
    await shot('40-pi-omp');
  });

  // ---- direct connection (WP-6) ----
  // Phase 2's operations (computers_pair_start | cancel | join, computers_forget, computers_set_peer, the new fields of
  // computers_status and the computers-pairing event) are built in parallel; without them the dialog shows their
  // "unknown operation" answer as its error text, which the first test checks. HRM_E2E_PEERS=1 pairs with a second
  // data folder through hrm computers pair, as the contract's Window test describes.
  await test('direct connection: the dialog with both tabs, the code input, and an unknown operation shown as the error text', async () => {
    await syncBy('off'); // two computers pair only while neither a folder nor a hub is in use
    await nav('#home');
    await nav('#computers');
    await $('[data-testid=computers] [data-testid=pair-way]');
    await click('[data-testid=pair-way]');
    await $('[data-testid=pair-tabs]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=pair-tabs] button')].map((a) => a.textContent)"), ['Show a code', 'Enter a code']);
    // Show a code asks computers_pair_start: six digits, three and three
    await waitFor(async () => /\d{3} \d{3}/.test(await text('[data-testid=pair-show-body]')), 'a code in the dialog');
    await shot('41-pair-show-code');
    await click('[data-testid=pair-enter]');
    await $('[data-testid=pair-code-in]');
    const code = async (t) => { await page.fill('[data-testid=pair-code-in]', ''); await page.type('[data-testid=pair-code-in]', t); return exec("return document.getElementById('pair-code-in').value"); };
    assert.equal(await code('4829157'), '482 915', 'six digits at most, a space after three');
    assert.equal(await code('ab12c'), '12', 'digits only');
    // too short: no call; six digits: the operation's own error text
    await click('[data-testid=pair-join]');
    await hasText('[data-testid=pair-error]', 'six digits');
    await code('482915');
    await page.fill('[data-testid=pair-host]', 'laptop:7777');
    await click('[data-testid=pair-join]');
    await waitFor(async () => { const t = (await exec("return document.querySelector('[data-testid=pair-error]')?.textContent || ''")).trim(); return t.length > 0 && !t.includes('six digits'); }, "the operation's own error text (no computer is pairing at laptop:7777)", 60000);
    assert.equal(await exec("return document.getElementById('pair-join').disabled"), false, 'Pair can be tried again');
    await shot('41b-pair-enter-code');
    await page.keyboard.press('Escape');
    await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the dialog closed');
  });

  if (process.env.HRM_E2E_PEERS) await test('direct connection: pairing with a second computer run by hrm computers pair, the card direct and connected, its session after Sync now, Forget', async () => {
    // the second computer: its own data folder and profiles home, the same fake tools, the direct connection on
    const data2 = path.join(sb, 'data2'), home2 = path.join(sb, 'home2');
    fs.mkdirSync(home2, { recursive: true });
    write(path.join(data2, 'settings.json'), JSON.stringify({ theme: 'light', device_name: 'LAPTOP', direct_connection: true }));
    const env2 = { ...env, HRM_HOME: data2, HRM_PROFILES_HOME: home2 };
    const hrm2 = (...args) => execFileSync(path.join(appDir, 'hrm.exe'), args, { env: env2, encoding: 'utf8' });
    // a session in the second computer's Claude profile, indexed there so its journal carries it
    const cwd2 = 'C:\\laptop\\Projects\\platform-gitops', t = new Date().toISOString();
    write(path.join(home2, '.claude', 'projects', 'p', 'laptop-s9.jsonl'), jl([
      { type: 'user', sessionId: 'laptop-s9', cwd: cwd2, timestamp: t, message: { role: 'user', content: 'Rotate the staging certificates' } },
      { type: 'assistant', sessionId: 'laptop-s9', cwd: cwd2, timestamp: t, message: { id: 'm9', model: 'claude-opus-5-5', usage: { input_tokens: 500, output_tokens: 60 }, content: [{ type: 'text', text: 'Rotated.' }] } },
      { type: 'ai-title', aiTitle: 'Rotate the staging certificates', sessionId: 'laptop-s9' },
    ]));
    hrm2('init');
    hrm2('index', 'refresh');
    const id2 = JSON.parse(fs.readFileSync(path.join(data2, 'settings.json'), 'utf8')).device_id;
    assert.ok(id2, 'the second computer has an id');
    // the second computer shows a code and waits up to two minutes; its stdout gives the code and the host hint
    const pair = spawn(path.join(appDir, 'hrm.exe'), ['computers', 'pair'], { env: env2, stdio: ['ignore', 'pipe', 'pipe'] });
    let out = '';
    pair.stdout.on('data', (b) => { out += b; });
    pair.stderr.on('data', (b) => { out += b; });
    const m = await waitFor(() => out.match(/\b(\d{3}) ?(\d{3})\b/), 'the code on stdout: ' + out, 30000);
    const code = m[1] + m[2], host = (out.match(/[\w.-]+:\d{2,5}/) || [])[0];
    assert.ok(host, 'the host hint on stdout: ' + out);
    let serve;
    try {
      // this computer: Enter a code with the code and the host
      await nav('#computers');
      await click('[data-testid=pair-way]');
      await click('[data-testid=pair-enter]');
      await page.type('[data-testid=pair-code-in]', code);
      await page.fill('[data-testid=pair-host]', host);
      await click('[data-testid=pair-join]');
      await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the dialog closed after pairing (page: ' + (await exec("return document.getElementById('dialog-root').innerText").catch(() => '')) + ')', 30000);
      // pair ends by printing this computer's name; then the second computer serves (listener and mDNS) for the rest
      await waitFor(() => pair.exitCode !== null, 'hrm computers pair ended', 30000);
      const myName = JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).device_name;
      assert.ok(out.includes(myName), `pair printed this computer's name (${myName}): ${out}`);
      serve = spawn(path.join(appDir, 'hrm.exe'), ['computers', 'serve', '--seconds', '150'], { env: env2, stdio: 'ignore' });
      const card = `[data-testid=computer-${id2}]`;
      await $(card);
      await waitFor(async () => (await text(card + ' [data-testid=transport]').catch(() => '')).trim() === 'Direct connection', 'the card says Direct connection', 45000);
      await click(`[data-testid="pc-menu-${id2}"]`);
      await click('.menu [data-testid=pc-details]');
      assert.match((await text('[data-testid=pc-details-body]')).replace(/\s+/g, ' '), /Reached direct · .* · connected Paired /, 'Details… says how it is reached and when it was paired');
      await page.keyboard.press('Escape');
      await hasText('[data-testid=page-status]', 'share their sessions directly');
      // the direct connection is the way in use: Pair a computer… in the head, its port behind the ⋯
      assert.deepEqual(await exec("return [[...document.querySelectorAll('[data-testid=ways] .way')].map((w) => w.dataset.testid + (w.classList.contains('on') ? ' on' : '')), !!document.querySelector('[data-testid=pair-head]')]"), [['sync-direct on'], true]);
      await click('[data-testid=sync-direct-menu]');
      assert.deepEqual(await exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent)"), ['Listen port…', 'Stop syncing…']);
      await click('.menu [data-testid=listen-port]');
      await $('[data-testid=lp-v]');
      await page.keyboard.press('Escape');
      await page.mouse.move(640, 700);
      await shot('42-paired-connected');
      await exec("document.documentElement.dataset.theme = 'dark'");
      await shot('42-dark-paired-connected');
      await exec("document.documentElement.dataset.theme = 'light'");
      const chip = await exec(`const el = document.getElementById('pcs'); return { hidden: el.hidden, on: el.querySelectorAll('.cdot.on').length }`);
      assert.ok(!chip.hidden && chip.on >= 2, 'the chip: this computer and the paired one on (an earlier test may have left a folder peer): ' + JSON.stringify(chip));
      // the second computer's session arrives after Sync now, the button on a paired computer's card
      await click(`[data-testid=now-${id2}]`);
      await nav('#sessions?days=all');
      await waitFor(() => exec("return !!document.querySelector('[data-testid=session-laptop-s9]')"), 'the session from the second computer', 30000);
      await hasText('[data-testid=session-laptop-s9] .a-pc', 'LAPTOP');
      await shot('42b-sessions-from-peer');
      // Forget: a confirm, then the pairing is gone, and with it the card's address field. The card goes too, unless
      // a sync folder still knows the computer (the folder test above leaves one on): then it stays as a folder computer
      await nav('#computers');
      // its address (a VPN name with the port): Edit address… in its ⋯ opens a dialog
      await click(`[data-testid="pc-menu-${id2}"]`);
      assert.deepEqual(await exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent)"), ['Sync now', 'Edit address…', 'Details…', 'Forget…']);
      await click(`.menu [data-testid="addr-edit-${id2}"]`);
      await type(`[data-testid="addr-${id2}"]`, 'laptop.example:4455');
      await click(`[data-testid="addr-${id2}-save"]`);
      await waitFor(async () => ((await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_status', args: {} })")).peers.find((x) => x.id === id2) || {}).address === 'laptop.example:4455', 'the address saved');
      await waitFor(async () => (await exec(`return document.querySelector('[data-testid="pc-menu-${id2}"]')?.dataset.address`)) === 'laptop.example:4455', 'the card drawn with it');
      await click(`[data-testid="pc-menu-${id2}"]`);
      await click(`.menu [data-testid="forget-${id2}"]`);
      await hasText('.modal-card', 'drops its certificate');
      await click('#confirm-ok');
      await waitFor(async () => !(await exec(`return document.querySelector('[data-testid="pc-menu-${id2}"]')?.dataset.direct`)), 'no longer paired', 15000);
      assert.ok(!/Direct/.test(await exec(`return (document.querySelector('[data-testid=computer-${id2}] [data-testid=transport]') || { textContent: '' }).textContent`)), 'not reached directly any more');
      // and it stays away until it is let back (a sync folder may still name it)
      await hasText(`[data-testid="forgotten-${id2}"]`, 'Nothing is taken from it');
      await click(`[data-testid="forgotten-${id2}"] [data-act=computers-remember]`);
      await hasText('.modal-card', 'pair the two again');
      await click('#confirm-ok');
      await waitFor(async () => !(await exec(`return !!document.querySelector('[data-testid="forgotten-${id2}"]')`)), 'no longer among the forgotten', 15000);
      await shot('42c-forgotten');
    } finally { if (serve) serve.kill(); if (pair.exitCode === null) pair.kill(); }
  });

  // ---- resume here (WP-7) ----
  // A session from another computer, seeded in the sync folder with its compressed transcript: the row offers
  // Resume here when its repository and account are here (and says why not otherwise), reading it fetches the
  // transcript, and Resume here launches the tool on a copy in this computer's clone, as a fork.
  await test('links to another computer\'s sessions: on Projects, on an account\'s page and in its pane they open, follow and resume as on Sessions', async () => {
    // the first project is pinned; its latest sessions, and the account's, are the laptop's: one ended, one running there, one that cannot resume here
    const change = `const row = (id, more) => ({ harness: 'claude', profile: 'claude-main', id, title: 'Far ' + id, cwd: 'C:\\\\laptop\\\\p', started_at: Date.now() - 7200000, last_active_at: Date.now() - 3600000, messages: 2, tokens: 10, source_path: 'C:\\\\laptop\\\\' + id + '.jsonl',
        project_key: 'k', project_name: 'p', device: 'dev-laptop', device_name: 'LAPTOP', open: false, resumable: true, tags: [], ...more });
      const far = [row('far-1'), row('far-2', { open_elsewhere: true }), row('far-3', { resumable: 'no account claude-main here' })];
      if (op === 'projects' && r[0]) { r.forEach((p, i) => { p.pinned = !i; }); window.__pin = r[0].key; }
      if (op === 'pinned_recent') { for (const k of Object.keys(r)) delete r[k]; r[window.__pin] = far; }
      if (op === 'detail') r.sessions = far;`;
    const link = (id) => `#session?profile=claude-main&id=${id}&device=dev-laptop`;
    await withOps(async () => {
      // twice: the first read of the projects names the one that is pinned
      await nav('#home'); await nav('#projects'); await drawn(); await nav('#home'); await nav('#projects');
      await $('[data-testid=pc-session-far-1]');
      const seen = await exec(`return ['far-1', 'far-2', 'far-3'].map((id) => { const r = document.querySelector('[data-testid=pc-session-' + id + ']'), b = r.querySelector('button'); return [r.querySelector('a.t').getAttribute('href'), b ? b.dataset.act : r.querySelector('.a-reason').textContent, b ? b.dataset.device || '' : '', r.querySelector('.pill').textContent.split(' ')[0]]; })`);
      assert.deepEqual(seen, [[link('far-1'), 'resume-here', '', 'Ended'], [link('far-2'), 'open-session', 'dev-laptop', 'Running'], [link('far-3'), 'no account claude-main here', '', 'Ended']]);
      await shot('43b-projects-remote');
      // Resume here asks first, and nothing is resumed as if it ran here
      await click('[data-testid=pc-session-far-1] [data-act=resume-here]');
      await $('[data-testid=resume-here-dialog]');
      await click('.modal-foot [data-act=dialog-close]');
      await nav('#account?name=claude-main&tab=sessions');
      await $('[data-testid=session-far-2]');
      assert.deepEqual(await exec("return ['far-1', 'far-2'].map((id) => { const b = document.querySelector('[data-testid=session-' + id + '] button'); return [b.textContent, b.dataset.device]; })"), [['Open', 'dev-laptop'], ['Follow', 'dev-laptop']]);
      await click('[data-testid=session-far-1] button');
      await waitFor(() => exec('return location.hash').then((h) => h === link('far-1')), 'the session opened as the laptop\'s');
      await nav('#accounts?sel=claude-main');
      await $('[data-testid=pane-recent] .pane-mini');
      assert.deepEqual(await exec("return [...document.querySelectorAll('[data-testid=pane-recent] .pane-mini')].map((a) => a.getAttribute('href'))"), ['far-1', 'far-2', 'far-3'].map(link));
    }, change);
    await nav('#home');
  });

  await test('a slow page does not hold the next one: from a session that is still being fetched, Today and another session open at once, and what comes late is not drawn over them', async () => {
    // (right after the launch the first walk of the logs can hold Today back for a while)
    await nav('#home'); await waitFor(async () => !!(await page.$('[data-testid=today-sessions]')), 'Today', 60000);
    await withOps(async () => {
      await nav('#session?profile=claude-main&id=slow-1&device=dev-asleep');
      await hasText('#sheet', 'Opening the session…');
      await nav('#home');
      await $('[data-testid=today-sessions]');
      await nav('#session?profile=claude-main&id=slow-1&device=dev-asleep');
      await nav('#session?profile=claude-main&id=slow-2&device=dev-b');
      await hasText('[data-testid=session-title]', 'Title slow-2');
      await nav('#library?tab=mcp'); await drawn();
      const before = await text('#sheet');
      // the first two answer now: nothing of them is drawn, and the page takes a search and a redraw as before
      assert.equal(await exec('return window.__late.splice(0).map((f) => f()).length'), 2);
      await sleep(500);
      assert.equal(await text('#sheet'), before, 'the page on screen is untouched');
      assert.equal(await exec('return document.querySelectorAll("#sheet").length'), 1);
      // a page that is still loading, left and opened again: the rail and the title say so at once, not when its first read ends
      await exec("location.hash = '#usage'"); await sleep(100); await exec("location.hash = '#home'"); await sleep(100); await exec("location.hash = '#usage'"); await sleep(100);
      assert.deepEqual(await exec("return [document.title, document.querySelector('.nav a.active').dataset.nav]"), ['Usage · Harness Manager', 'usage']);
      await drawn();
      await nav('#sessions'); await drawn();
      await $('[data-tour=sessions]');
    }, '', `window.__late = window.__late || [];
      if (op !== 'transcript' || !String(a.id).startsWith('slow-')) return undefined;
      const t = { meta: { harness: 'claude', profile: 'claude-main', id: a.id, title: 'Title ' + a.id, cwd: '', device: a.device, device_name: 'FAR', started_at: 1, last_active_at: 2, tokens: 1, tags: [], resumable: true }, turns: [] };
      return a.id === 'slow-1' ? new Promise((ok) => window.__late.push(() => ok(t))) : t;`);
    await nav('#home');
  });

  await test('small truths: a slip in the daily cap keeps it, None of these dismisses all that is listed, a removed copy is said once it is gone, a refused switch shows what is saved, a long group goes on past 1,000', async () => {
    const said = () => exec('return window.__sent.splice(0)');
    const fake = `window.__sent = window.__sent || [];
      if (['set_cap', 'accounts_dismiss', 'library_dismiss'].includes(op)) { window.__sent.push([op, a.kind || '', a.names || a.cap]); return op === 'set_cap' ? true : { dismissed: a.names.length }; }
      if (op === 'accounts_offered') return { accounts: [{ name: 'far', tool: 'claude', tool_label: 'Claude Code', state: 'new', from: { id: 'x', name: 'LAPTOP' }, dismissed: false }], mcp: [], prompts: [{ id: 'far', name: 'far', title: 'Tone', state: 'new', from: { id: 'x', name: 'LAPTOP' } }], skills: [{ name: 'notes', size: 3072, files: true, installable: true, state: 'new', from: { id: 'x', name: 'LAPTOP' } }] };
      if (op === 'app_remove_copy') { window.__gone = false; return 'npm uninstall'; }
      if (op === 'settings_set' && a.key === 'hidden_tools') return Promise.reject('Error: refused');
      return undefined;`;
    const change = `if (op === 'detail') { r.view.kind = 'routed'; r.view.daily_cap_usd = 5; }
      if (op === 'apps') { const c = r.apps.find((x) => x.id === 'codex'); window.__copy = 'C:\\\\npm\\\\codex.cmd'; if (c && c.copies.length && !window.__gone) c.copies.push({ ...c.copies[0], path: window.__copy, runs: false }); }
      if (op === 'sessions' && r.groups.length) { const g = r.groups[0], one = g.sessions[0]; window.__per = a.filter.per; if (one) { g.total = 1500; const n = Math.min(a.filter.per, 1500); g.sessions = Array.from({ length: n }, (_, i) => ({ ...one, id: 'n' + i, link: null, children: null, open: false, open_elsewhere: false })); r.groups = [g]; r.total = 1500; } }`;
    await withOps(async () => {
      await nav('#account?name=claude-main&tab=settings');
      await $('[data-testid=cap-input]');
      await page.focus('[data-testid=cap-input]'); await page.keyboard.press('Control+A'); await page.keyboard.type('1e');
      await click('[data-testid=cap-save]');
      await hasText('#notice', 'not an amount');
      assert.deepEqual(await said(), [], 'the cap is not touched');
      await page.fill('[data-testid=cap-input]', '');
      await click('[data-testid=cap-save]');
      await hasText('#toast', 'Cap removed');
      assert.deepEqual(await said(), [['set_cap', '', null]]);

      await exec("return import('./accounts.js').then((m) => m.bringDialog())");
      await hasText('[data-testid=bring-skills-notes]', '3 KB');
      await click('[data-testid=bring-dismiss]');
      await hasText('#toast', '3 items not offered again');
      assert.deepEqual(await said(), [['accounts_dismiss', '', ['far']], ['library_dismiss', 'prompt', ['far']], ['library_dismiss', 'skill', ['notes']]]);

      await exec('window.__gone = false');
      await nav('#library?tab=apps'); await drawn();
      // a refused switch, its box without the focus as on macOS: the page shows what is saved
      const show = 'input[data-act=app-show][data-id=codex]';
      const was = await exec('return document.querySelector(arguments[0]).checked', [show]);
      await exec('const b = document.querySelector(arguments[0]); b.click(); b.blur();', [show]);
      await hasText('#notice', 'refused');
      await waitFor(async () => (await exec('return document.querySelector(arguments[0]).checked', [show])) === was, 'the switch back as saved');
      await sleep(1500);
      assert.equal(await exec('return document.querySelector(arguments[0]).checked', [show]), was, 'and it stays so');
      await click('[data-testid=app-remove-codex]');
      await click('#confirm-ok');
      await hasText('#toast', 'Running in a new terminal');
      await sleep(6000); // past the first look, which used to say that the version changed
      assert.ok(!/is now|is removed/.test(await exec("return (document.getElementById('toast') || {}).textContent || ''")), 'both copies are there: nothing is announced');
      await exec('window.__gone = true');
      await hasText('#toast', 'is removed');

      await nav('#sessions?group=tool&days=all'); await drawn();
      const more = '[data-testid^=s-more-]';
      await hasText(more, 'Show 1,000 more of 1,500 sessions');
      await click(more); await hasText(more, 'Show all 1,500 sessions');
      await click(more); await waitFor(() => exec("return !document.querySelector('[data-testid^=s-more-]') && document.querySelectorAll('[data-testid^=session-n]').length === 1500"), 'every session, and no button left');
    }, change, fake);
    await nav('#home');
  });

  await test('a slip costs nothing: a drag out of a dialog, a shorter time in the archive, two quick ticks, a refused switch, a message that was not sent, a list that could not be read', async () => {
    const fake = `const lists = window.__lists ||= { archive_exclude: [], archive_keep_days: 0 };
      if (op === 'archive_status') return { archived: 2, bytes: 1, last: null, locations: [], cleanup: [], ring: true, times: [Date.now() - 100 * 864e5, Date.now()] };
      if (op === 'settings_set' && a.key in lists) return new Promise((ok) => setTimeout(() => { lists[a.key] = a.value; ok(true); }, 200));
      if (op === 'settings_set' && a.key === 'archive_seal') return Promise.reject('Error: refused');
      if (op === 'session_tell') return { state: 'failed', note: 'nobody there' };
      if (op === 'discover') return window.__repos ? [] : Promise.reject('Error: offline');
      return undefined;`;
    const change = "if (op === 'state') Object.assign(r.settings, window.__lists || {});";
    await withOps(async () => {
      await nav('#settings?tab=archive');
      // a shorter time to keep says what it deletes; Cancel saves nothing
      const saved = (k) => exec('return window.__lists[arguments[0]]', [k]);
      await click('[data-testid=st-archive-keep] [data-v="90"]');
      await hasText('.modal-card', '1 archived session');
      await exec("document.querySelector('.modal-foot [data-act=dialog-close]').click()");
      await sleep(400);
      assert.equal(await saved('archive_keep_days'), 0);
      await click('[data-testid=st-archive-keep] [data-v="90"]');
      await click('#confirm-ok');
      await waitFor(async () => (await saved('archive_keep_days')) === 90, 'saved once agreed to');
      // two accounts ticked before the first is saved: both are left out
      const names = await exec("const b = [...document.querySelectorAll('[data-act=archive-exclude]')].slice(0, 2); b.forEach((x) => x.click()); return b.map((x) => x.dataset.name)");
      await waitFor(async () => (await saved('archive_exclude')).length === names.length, 'every tick is saved');
      const seal = () => exec("return document.querySelector('[data-testid=st-archive-seal]').checked"), was = await seal();
      await page.focus('[data-testid=st-archive-seal]'); await page.keyboard.press('Space');
      await hasText('#notice', 'refused');
      await waitFor(async () => (await seal()) === was, 'the switch, focus still on it, shows what is saved');

      await exec("return import('./sessions.js').then((m) => m.tellSession('pi/pi-main/x', 'A session', 'pi'))");
      await hasText('.modal-card', 'Pi takes it');
      await page.fill('[data-testid=tl-in]', 'use the v2 schema');
      const b = await page.locator('[data-testid=tl-in]').boundingBox();
      await page.mouse.move(b.x + 40, b.y + 12); await page.mouse.down(); await page.mouse.move(5, b.y + 12, { steps: 4 }); await page.mouse.up();
      await click('[data-testid=tl-ok]');
      await hasText('.modal-card', 'Not sent: nobody there');
      assert.equal(await exec("return document.querySelector('[data-testid=tl-in]').value"), 'use the v2 schema', 'the message is still there');
      await page.mouse.click(5, 300);
      await waitFor(() => exec("return !document.querySelector('.modal-card')"), 'a click on the backdrop closes it');

      await nav('#library?tab=skills');
      await click('[data-testid=sk-tab-discover]');
      if (await page.$('[data-testid=disc-refresh]')) await click('[data-testid=disc-refresh]');
      await hasText('[data-testid=discover]', 'could not be read: offline');
      await exec('window.__repos = 1');
      await click('[data-testid=disc-refresh]');
      await waitFor(async () => !(await text('[data-testid=discover]')).includes('offline'), 'Refresh reads them again');
      await click('[data-testid=sk-tab-installed]');

      // the tour: a refresh leaves the focus where it is, and closing gives it back to the ?
      await nav('#accounts');
      await click('[data-testid=tour-start]');
      await page.focus('[data-testid=tour-skip]');
      const n = await exec("window.__drawn = 0; document.addEventListener('rendered', () => window.__drawn++); return 0");
      await exec("return window.__TAURI__.event.emit('refreshed', { new_rows: 0 })");
      await waitFor(async () => (await exec('return window.__drawn')) > n, 'the background redraw', 15000);
      assert.equal(await exec('return document.activeElement.dataset.testid'), 'tour-skip');
      await page.keyboard.press('Escape');
      assert.equal(await exec('return document.activeElement.dataset.testid'), 'tour-start');
    }, change, fake);
    await nav('#home');
  });

  await test('a long session draws its last 60 turns, and the earlier ones when asked, with the reader kept in place', async () => {
    await withOps(async () => {
      await nav('#session?profile=claude-main&id=long-1&device=dev-b');
      await hasText('[data-testid=earlier-turns]', 'Show 90 earlier turns');
      // the turns before those come without their replies until they are asked for, here and at every later read
      const reads = () => exec("return window.__reads");
      assert.deepEqual((await reads()).at(-1), { brief: 60 });
      // its log is on the other computer: ⋯ offers no folder to open here
      await click('[data-testid=session-menu]');
      await hasText('.menu', 'Tags…');
      assert.ok(!(await text('.menu')).includes('Open the log file folder'), 'a path of another computer is not opened here');
      await page.keyboard.press('Escape');
      const asked = () => exec("return [...document.querySelectorAll('#chat .a-msg.you .a-tx')].map((e) => e.textContent)");
      assert.deepEqual([(await asked()).length, (await asked())[0]], [60, 'prompt 90']);
      // a step keeps its number whether the turns before it are drawn or not: the one unfolded stays the one
      await click('[data-key="st:149"] button');
      await exec("document.getElementById('chat').scrollTop = 0");
      const top = () => exec("return Math.round(document.querySelector('[data-key=\"you:90\"]').getBoundingClientRect().top)");
      await click('[data-testid=mode-all]');
      await exec("document.getElementById('chat').scrollTop = 0");
      const before = await top();
      await click('[data-testid=earlier-turns]');
      await waitFor(async () => (await asked()).length === 150, 'every turn');
      assert.deepEqual((await reads()).at(-1), {}, 'all of it is read once the earlier turns are shown');
      assert.ok(!(await page.$('[data-testid=earlier-turns]')), 'the button is gone');
      assert.ok(Math.abs((await top()) - before) < 60, 'the reader stays at the turn they were at: ' + before + ' ' + (await top()));
      assert.deepEqual(await exec("return [...document.querySelectorAll('#chat .a-step.open .a-what')].map((e) => e.textContent)"), ['cmd 149']);
    }, '', `if (op !== 'transcript' || a.id !== 'long-1') return undefined;
      (window.__reads ||= []).push({ ...(a.brief ? { brief: a.brief } : {}), ...(a.from != null ? { from: a.from } : {}) });
      return { meta: { harness: 'claude', profile: 'claude-main', id: a.id, title: 'Long', cwd: '', device: a.device, device_name: 'FAR', started_at: 1, last_active_at: 2, tokens: 1, tags: [], resumable: true },
        turns: Array.from({ length: 150 }, (_, i) => ({ prompt: 'prompt ' + i, prompt_at: i + 1, answer_at: i + 1, model: '', steps: [{ kind: 'tool', tool: 'Bash', input: 'cmd ' + i, result: 'ok', status: 'ok', error: '' }], answer: ['done ' + i], answer_pos: [1] })) };`);
    await nav('#home');
  });

  await test('resume here: a remote session is read from the folder and resumed as a fork in the local clone', async () => {
    const { createHash } = await import('node:crypto');
    const sync = path.join(sb, 'sync-resume'), dev = 'e2e-laptop-7777', inc = 'inc-e2e-7', devDir = path.join(sync, 'devices', dev);
    const key = 'github.com/example/platform-gitops', cwd = 'C:\\laptop\\Projects\\platform-gitops', t0 = Date.now() - 7200000, iso = new Date(t0).toISOString();
    // the transcript as Claude Code wrote it on the laptop, compressed as the folder carries it
    const log = jl([
      { type: 'user', sessionId: 'laptop-s7', cwd, timestamp: iso, message: { role: 'user', content: 'Rotate the staging certificates on the laptop' } },
      { type: 'assistant', sessionId: 'laptop-s7', cwd, timestamp: iso, message: { id: 'l7', model: 'claude-opus-5-5', usage: { input_tokens: 100, output_tokens: 20 }, content: [{ type: 'text', text: 'Certificates rotated on the laptop.' }] } },
    ]);
    const packed = zlib.zstdCompressSync(Buffer.from(log));
    const file = 'transcripts/claude/claude-main/laptop-s7.jsonl.zst';
    write(path.join(devDir, file), packed);
    const session = (id, title, pkey, pname) => ({ harness: 'claude', profile: 'claude-main', id, title, cwd, started_at: t0, last_active_at: t0 + 60000, prompts: 1, tool_calls: 0, failed: 0, messages: 2, model: 'claude-opus-5-5', tokens: 120, source_path: `C:\\laptop\\.claude\\projects\\C--laptop-Projects-platform-gitops\\${id}.jsonl`, project_key: pkey, project_name: pname, open: false, tags: [] });
    const chunk = jl([
      { seq: 1, ts: t0, op: 'session', key: 'claude/claude-main/laptop-s7', data: session('laptop-s7', 'Rotate the staging certificates (laptop)', key, 'platform-gitops') },
      { seq: 2, ts: t0, op: 'session', key: 'claude/claude-main/laptop-s8', data: session('laptop-s8', 'A project only the laptop has', 'github.com/example/elsewhere', 'elsewhere') },
      { seq: 3, ts: t0 + 1, op: 'transcript', key: 'claude/claude-main/laptop-s7', data: { file, bytes: packed.length, sha256: createHash('sha256').update(packed).digest('hex'), mtime: t0 + 60000, source_rel: 'projects/C--laptop-Projects-platform-gitops/laptop-s7.jsonl' } },
    ]);
    const chunkFile = `${inc}-1-3.jsonl`;
    write(path.join(devDir, 'journal', chunkFile), chunk);
    write(path.join(devDir, 'device.json'), JSON.stringify({ id: dev, name: 'LAPTOP', os: 'windows', app_version: '1.4.0', incarnation: inc, roots: { [key]: cwd }, updated_at: Date.now() }));
    write(path.join(devDir, 'manifest.json'), JSON.stringify({ incarnation: inc, last_seq: 3, chunks: [{ file: chunkFile, from: 1, to: 3, sha256: createHash('sha256').update(chunk).digest('hex'), bytes: Buffer.byteLength(chunk) }] }));
    // the folder is chosen: a round merges the laptop's journal
    await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_set', args: { sync_mode: 'folder', sync_folder: arguments[0] } })", [sync]);
    await nav('#sessions?days=all');
    await $('[data-testid=session-laptop-s7]');
    // not cloned here: still offered, the dialog asks for a folder before it resumes
    await rowAction('laptop-s8', 'resume-here-laptop-s8');
    await hasText('[data-testid=resume-here-root]', 'not cloned here: choose a folder');
    assert.ok(await exec("return document.querySelector('[data-testid=resume-here-ok]').disabled"), 'no folder, no resume');
    await click('.modal-foot [data-act=dialog-close]');
    await shot('41-sessions-resume-here');
    // reading it: fetched from the folder, shown through Claude Code's parser
    await dbl('[data-testid=read-laptop-s7]');
    await hasText('[data-testid=session-title]', 'Rotate the staging certificates (laptop)');
    await hasText('[data-testid=chat] .a-msg.ai', 'Certificates rotated on the laptop.');
    await hasText('[data-testid=session-from]', 'LAPTOP');
    assert.ok(fs.existsSync(path.join(data, 'transcripts', dev, 'claude', 'claude-main', 'laptop-s7.jsonl')), 'the fetched copy sits in the data folder');
    await shot('42-session-remote');
    // Resume here: the dialog names the local clone, then the fake claude gets the copy's path and --fork-session, in the clone
    await nav('#sessions?days=all');
    await $('[data-testid=session-laptop-s7]');
    await rowAction('laptop-s7', 'resume-here-laptop-s7');
    await $('[data-testid=resume-here-dialog]'); // (the dialog opens once the clone's folder is read)
    // the dialog in its Daybook form: the facts in a well, Cancel beside the one filled button
    assert.ok(await exec("const d = document.querySelector('[data-testid=resume-here-dialog]'); return !!d.querySelector('.a-dfacts [data-testid=resume-here-root]') && document.querySelector('[data-testid=resume-here-ok]').classList.contains('primary') && !!document.querySelector('[data-testid=resume-here-ok] svg')"), 'Resume here: its facts, and Resume here with its icon as the dialog\'s action');
    await hasText('[data-testid=resume-here-root]', 'platform-gitops');
    await hasText('[data-testid=resume-here-dialog]', 'the LAPTOP copy stays as it is');
    await $('[data-testid=resume-here-pick]');
    await shot('43-resume-here-dialog');
    await click('[data-testid=resume-here-ok]');
    const launch = await waitFor(() => readLines(termLog).find((t) => t.args && t.args[3] === '--resume' && String(t.args[4]).endsWith('laptop-s7.jsonl')), 'the fork launched');
    assert.deepEqual(launch.args.slice(0, 3).concat(launch.args.slice(5)), ['run', 'claude-main', '--', '--fork-session'], JSON.stringify(launch));
    assert.equal(launch.cwd, repo, 'opened in this computer\'s clone');
    assert.ok(fs.existsSync(launch.args[4]) && launch.args[4].startsWith(path.join(home, '.claude', 'projects')), 'the copy is under this computer\'s Claude Code folder: ' + launch.args[4]);
    // the copy is a session of this computer now, marked as continued from the laptop
    await nav('#sessions?days=all');
    await hasText('[data-testid=continued-laptop-s7]', 'continued from LAPTOP');
    // Computers: the Carry transcripts popover counts what this computer carried
    await nav('#computers');
    await $('[data-testid=computers] [data-testid=st-transcripts]');
    await hasText('#tip-transcripts', 'Carried');
    await hasText('#tip-transcripts', '20 MB');
  });

  // ---- the hub (WP-9) ----
  // "A hub you host" is live: the Join dialog (the address, a code or the admin token), the first-run choice with both
  // cards, and an unreachable hub shown as the operation's own error. HRM_E2E_HUB=1 starts hrm-hub (target/debug) as a
  // child process and joins it from the card, sees the recovery key once, invites a second data folder that joins with
  // hrm hub join, and sees its session after Sync now.
  await test('hub: the card is live, the Join dialog takes a code and leads to the setup of a first computer, an unreachable hub is the error text, the first-run choice offers both cards', async () => {
    await nav('#computers');
    await syncBy('off');
    await nav('#home');
    await nav('#computers');
    await $('[data-testid=computers] [data-testid=hub-join]');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=sync-hub].on, [data-testid=ring-enter], [data-testid=sync-hub-menu]')")), 'offered, not in use');
    await click('[data-testid=hub-join]');
    await $('[data-testid=hub-url-in]');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=hub-admin]')")), 'no setup key beside the code');
    // the dialog asks for the address and the code before any call
    await click('[data-testid=hub-ok]');
    await hasText('[data-testid=hub-error]', 'hub address');
    // a port nothing listens on: taken and released now (a fixed low port can hang on a filtered machine)
    const net = await import('node:net');
    const closed = await new Promise((r) => { const srv = net.createServer(); srv.listen(0, '127.0.0.1', () => { const p = srv.address().port; srv.close(() => r(p)); }); });
    await page.fill('[data-testid=hub-url-in]', `http://127.0.0.1:${closed}`);
    await click('[data-testid=hub-ok]');
    await hasText('[data-testid=hub-error]', 'six digits');
    // the code is formatted as typed; a hub that does not answer is the operation's own error, and Join can be tried again
    await page.type('[data-testid=hub-code]', '4829157');
    assert.equal(await exec("return document.getElementById('hub-code').value"), '482 915');
    await click('[data-testid=hub-ok]');
    await waitFor(async () => { const t = (await exec("return document.querySelector('[data-testid=hub-error]')?.textContent || ''")).trim(); return t.length > 0 && !t.includes('six digits'); }, "the operation's error (nothing listens at 127.0.0.1:9)", 30000);
    assert.equal(await exec("return document.getElementById('hub-ok').disabled"), false, 'Join can be tried again');
    await shot('51-hub-join-dialog');
    await click('[data-testid=hub-setup]');
    await $('[data-testid=hub-admin]');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=hub-code]')")), 'no code beside the setup key');
    await page.keyboard.press('Escape');
    await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the dialog closed');
    // the first-run choice: both cards, Not now closes it, the hub card opens the Join dialog
    await exec(`return import('./computers.js').then((m) => m.firstRunDialog())`);
    await $('[data-testid=firstrun-hub]');
    assert.deepEqual(await exec("return [...document.querySelectorAll('#dialog-root .b-sync-choice > b')].map((b) => b.firstChild.textContent.trim())"), ['A shared folder', 'A hub you host']);
    await shot('52-first-run-choice');
    await click('[data-testid=firstrun-hub]');
    await $('[data-testid=hub-url-in]');
    await page.keyboard.press('Escape');
    await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the dialog closed');
  });

  if (process.env.HRM_E2E_HUB) await test('hub: joining from the card with the admin token, the recovery key once, Add a computer, a second data folder joining with the code, its session after Sync now', async () => {
    const hubExe = path.join(appDir, 'hrm-hub.exe');
    assert.ok(fs.existsSync(hubExe), 'target/debug/hrm-hub.exe (cargo build --workspace with the hub crate)');
    const hubPort = 19000 + (process.pid % 500), hubUrl = `http://127.0.0.1:${hubPort}`, hubData = path.join(sb, 'hub');
    fs.mkdirSync(hubData, { recursive: true });
    const hub = spawn(hubExe, [], { env: { ...process.env, HUB_ADMIN_TOKEN: 'e2e-admin', HUB_DATA: hubData, HUB_BIND: `127.0.0.1:${hubPort}` }, stdio: 'ignore' });
    try {
      await waitFor(() => fetch(hubUrl + '/health').then((r) => (r.ok ? true : null)).catch(() => null), 'the hub up', 30000);
      // this computer joins with the admin token: the card turns on, and the recovery key is shown once
      await nav('#computers');
      await click('[data-testid=computers] [data-testid=hub-join]');
      await click('[data-testid=hub-setup]');
      await $('[data-testid=hub-admin]');
      await page.fill('[data-testid=hub-url-in]', hubUrl);
      await page.fill('[data-testid=hub-admin]', 'e2e-admin');
      await click('[data-testid=hub-ok]');
      await $('[data-testid=ring-key]');
      const key = (await text('[data-testid=ring-key]')).trim();
      assert.match(key, /^([A-Z2-7]{4} ){7}[A-Z2-7]{4}$/, 'the recovery key: 8 groups of 4: ' + key);
      await shot('53-recovery-key');
      await click('[data-testid=ring-saved]');
      await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the key dialog closed');
      await waitFor(() => exec("return document.querySelector('[data-testid=sync-hub]')?.classList.contains('on')"), 'the hub is the way in use', 15000);
      assert.equal((await text('[data-testid=sync-hub] .pill')).trim(), 'In use');
      assert.match(await text('[data-testid=hub-line]'), /1 computer · (live|polling)/, 'its line counts the computers and says live or polling');
      assert.equal((await text('[data-testid=hub-url]')).trim(), hubUrl);
      await hasText('[data-testid=page-status]', 'through a hub');
      // the hub's ⋯: the recovery key, and Leave… in the danger colour; Add a computer… is the button beside it
      await $('[data-testid=sync-hub] [data-testid=hub-invite]');
      await click('[data-testid=sync-hub-menu]');
      assert.deepEqual(await exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent + (b.classList.contains('danger') ? ' (danger)' : ''))"), ['Show the recovery key…', 'Enter the recovery key…', 'Start the hub over… (danger)', 'Leave the hub… (danger)']);
      // Enter the recovery key… opens its dialog (this computer already holds the key, so it is closed again)
      await click('.menu [data-testid=ring-enter]');
      await $('[data-testid=ring-in]');
      await click('.modal-card .modal-foot [data-act=dialog-close]');
      // Show the recovery key… sits behind a confirm and shows the same key
      await click('[data-testid=sync-hub-menu]');
      await click('.menu [data-testid=ring-show]');
      await click('#confirm-ok');
      await hasText('[data-testid=ring-key]', key);
      await click('[data-testid=ring-saved]');
      // Add a computer…: a six-digit code
      await click('[data-testid=hub-invite]');
      await waitFor(async () => /\d{3} \d{3}/.test(await text('[data-testid=invite-body]')), 'a code in the dialog', 15000);
      const code = (await text('[data-testid=invite-code]')).replace(/\D/g, '');
      await shot('54-invite-code');
      // the second computer: its own data folder, a Claude session indexed there, joins with the code and this one's approval, pushes
      const data3 = path.join(sb, 'data3'), home3 = path.join(sb, 'home3');
      fs.mkdirSync(home3, { recursive: true });
      write(path.join(data3, 'settings.json'), JSON.stringify({ theme: 'light', device_name: 'HUBPC' }));
      const env3 = { ...env, HRM_HOME: data3, HRM_PROFILES_HOME: home3 };
      const hrm3 = (...args) => execFileSync(path.join(appDir, 'hrm.exe'), args, { env: env3, encoding: 'utf8' });
      const cwd3 = 'C:\\hubpc\\Projects\\platform-gitops', t = new Date().toISOString();
      write(path.join(home3, '.claude', 'projects', 'p', 'hub-s5.jsonl'), jl([
        { type: 'user', sessionId: 'hub-s5', cwd: cwd3, timestamp: t, message: { role: 'user', content: 'Renew the hub certificate' } },
        { type: 'assistant', sessionId: 'hub-s5', cwd: cwd3, timestamp: t, message: { id: 'm5', model: 'claude-opus-5-5', usage: { input_tokens: 500, output_tokens: 60 }, content: [{ type: 'text', text: 'Renewed.' }] } },
        { type: 'ai-title', aiTitle: 'Renew the hub certificate', sessionId: 'hub-s5' },
      ]));
      hrm3('init');
      hrm3('index', 'refresh');
      const joining = spawn(path.join(appDir, 'hrm.exe'), ['hub', 'join', hubUrl, '--code', code], { env: env3 });
      let joined = ''; for (const o of [joining.stdout, joining.stderr]) o.on('data', (d) => { joined += d; });
      const over = new Promise((r) => joining.on('close', r));
      await hasText('[data-testid=invite-who]', 'HUBPC wants to join', 30000);
      const words = await exec("return [...document.querySelectorAll('[data-testid=invite-words] span')].map((x) => x.textContent).join(' ')");
      await waitFor(() => joined.includes(words), 'the same three words on both', 15000);
      await shot('54b-approve-computer');
      await click('[data-testid=invite-approve]');
      await hasText('[data-testid=invite-result]', 'is on your hub');
      assert.equal(await over, 0, joined);
      assert.ok(joined.includes('joined ' + hubUrl), joined);
      assert.ok(hrm3('hub', 'status').includes('on this computer'), 'the ring key came with the approval');
      assert.equal(hrm3('ring', 'show').trim(), key);
      assert.ok(!hrm3('computers', 'keys', 'on').includes('new vault key'), 'and the vault key: nothing to type');
      hrm3('computers', 'keys', 'off');
      await page.keyboard.press('Escape');
      hrm3('index', 'refresh'); // refreshed with sync on, the sessions are journaled (indexed before the join, they were not)
      hrm3('computers', 'now');
      const id3 = JSON.parse(fs.readFileSync(path.join(data3, 'settings.json'), 'utf8')).device_id;
      // Sync now here: the second computer's card through the hub, and its session
      await syncNow();
      await waitFor(() => exec(`return !!document.querySelector('[data-testid=computer-${id3}]')`), 'the second computer\'s card', 30000);
      await waitFor(async () => /hub/.test(await text(`[data-testid=computer-${id3}] [data-testid=transport]`).catch(() => '')), 'the card says hub');
      assert.ok((await text('[data-testid=hub-line]')).includes('2 computers'), await text('[data-testid=hub-line]'));
      await page.mouse.move(640, 700);
      await shot('55-hub-two-computers');
      await nav('#sessions?days=all');
      await waitFor(() => exec("return !!document.querySelector('[data-testid=session-hub-s5]')"), 'the session from the second computer', 30000);
      await hasText('[data-testid=session-hub-s5] .a-pc', 'HUBPC');
      await shot('55b-sessions-from-hub');
      // a used code is refused; Stop syncing leaves the hub
      assert.throws(() => hrm3('hub', 'join', hubUrl, '--code', code), /showing a code|over/);
      await nav('#computers');
      await click('[data-testid=sync-hub-menu]');
      await click('.menu [data-testid=hub-leave]');
      await hasText('.modal-card', 'Leave the hub?');
      await click('#confirm-ok');
      await waitFor(async () => (await exec("return document.querySelector('[data-testid=sync-hub]')?.classList.contains('on')")) === false, 'the hub is not in use after leaving', 15000);
    } finally { hub.kill(); }
  });

  // ---- backup, archive and welcome back (WP-8) ----
  // Backups hold the history and a restore merges it; old transcripts move to the archive while the session stays
  // listed and readable; a sync folder with history offers Welcome back when it is chosen.
  await test('backups and archive: the section, hrm archive now on an old session, Restore… from a backup, Welcome back', async () => {
    const { createHash } = await import('node:crypto');
    await nav('#settings?tab=backups');
    await $('[data-testid=sec-backups] [data-testid=restore-open]');
    const bk = await exec(`return { title: document.querySelector('[data-testid=sec-backups] .pane-head h2').textContent.trim(), restore: document.querySelector('[data-testid=restore-open]').textContent,
      folder: !!document.querySelector('[data-testid=st-bk-folder], [data-key=list-folder-backups]'), transcripts: document.querySelector('[data-testid=st-bk-transcripts]').checked, archive: !!document.querySelector('[data-testid=archive-now], [data-testid=st-archive-days]') }`);
    assert.deepEqual([bk.title, bk.restore, bk.archive], ['Backups', 'Restore from…', false], 'Backups ends with Restore from…, and holds nothing of the archive');
    // the archive is a section of its own
    await click('[data-testid=set-tab-archive]');
    await $('[data-testid=sec-archive] [data-testid=archive-now]');
    const d = await exec(`return { title: document.querySelector('[data-testid=sec-archive] .pane-head h2').textContent.trim(), folder: arguments[0], transcripts: arguments[1],
      days: document.querySelector('[data-testid=st-archive-days] button.on')?.textContent, sync: !!document.querySelector('[data-testid=st-archive-sync]'),
      dir: document.querySelector('[data-testid=st-archive-dir]').textContent, restore: true }`, [bk.folder, bk.transcripts]);
    assert.equal(d.title, 'Session archive');
    assert.ok(!d.folder && !d.transcripts, 'nothing about a sync folder while none is in use; transcripts stay out by default');
    assert.equal(d.days, 'Never', "the archive deletes the tools' files, so it waits for an age to be chosen");
    assert.ok(!d.sync && d.dir.includes('No folder') && d.restore, JSON.stringify(d));
    // Preview with the archive off: what an age would move, nothing moved, and how to start it
    await click('[data-testid=archive-preview]');
    await hasText('#toast', 'The archive is off');
    // nothing copies Claude Code's sessions before it deletes them (30 days), so Settings says so
    await hasText('[data-testid=st-cleanup-risk]', 'the archive is off');
    await exec("document.querySelector('[data-testid=sec-archive]').scrollIntoView()");
    await shot('44-settings-backups-archive');
    // an old session, three days old: a one-day age and hrm archive now move it into the chosen folder (and the sync folder)
    const oldAt = new Date(Date.now() - 3 * 86400000), old = oldAt.toISOString(), month = `${oldAt.getFullYear()}-${String(oldAt.getMonth() + 1).padStart(2, '0')}`;
    write(path.join(home, '.claude', 'projects', 'p', 's-old-1.jsonl'), jl([
      { type: 'user', sessionId: 's-old-1', cwd: repo, timestamp: old, message: { role: 'user', content: 'Tidy the old Longhorn manifests' } },
      { type: 'assistant', sessionId: 's-old-1', cwd: repo, timestamp: old, message: { id: 'o1', model: 'claude-opus-5-5', usage: { input_tokens: 50, output_tokens: 20 }, content: [{ type: 'text', text: 'The old manifests are tidy.' }] } },
    ]));
    const archiveDir = path.join(sb, 'archive');
    hrm('settings', 'archive_days', '1');
    hrm('settings', 'archive_dir', archiveDir);
    const out = hrm('archive', 'now');
    assert.ok(/^[01] sessions? moved/.test(out), out); // the app's own daily step may have moved it first
    assert.ok(!fs.existsSync(path.join(home, '.claude', 'projects', 'p', 's-old-1.jsonl')), 'the original left the tool\'s folder');
    assert.ok(fs.existsSync(path.join(home, '.claude', 'projects', 'p', 's-main-1.jsonl')), 'the fresh session stays');
    const copies = fs.readdirSync(path.join(archiveDir, 'platform-gitops', month));
    assert.ok(copies.includes('claude-claude-main-s-old-1.jsonl.zst') && copies.includes('claude-claude-main-s-old-1.json'), copies.join(','));
    assert.equal(zlib.zstdDecompressSync(fs.readFileSync(path.join(archiveDir, 'platform-gitops', month, 'claude-claude-main-s-old-1.jsonl.zst'))).toString().split('\n')[0].includes('Tidy the old'), true);
    const st = hrm('archive', 'status');
    assert.ok(st.startsWith('1 archived'), st);
    hrm('index', 'refresh'); // the moved file leaves the index now, not at the app's next walk
    // the row keeps its place with the pill, reads from the archive, and offers no Resume
    await nav('#sessions?days=all');
    await hasText('[data-testid=archived-s-old-1]', 'Archived');
    assert.ok(await exec("return !!document.querySelector('[data-testid=archived-s-old-1] svg')"), 'said with its icon');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=session-s-old-1] [data-act=resume]')")), 'no Resume on an archived session');
    // Restore is its one action: in the inspector beside the list (on the row itself with the inspector closed), with a note that it is read only
    await click('[data-testid=read-s-old-1]');
    await shownIs('s-old-1');
    await hasText('#pane [data-testid=pane-primary]', 'Restore');
    await hasText('#pane [data-testid=pane-archived]', 'read only');
    await shot('45-sessions-archived');
    await dbl('[data-testid=read-s-old-1]');
    await hasText('[data-testid=chat] .a-msg.ai', 'The old manifests are tidy.');
    await hasText('[data-testid=archive-restore]', 'Restore');
    await shot('46-session-archived');
    // Restore… from a backup made now: the preview counts this computer's history and names it; merging adds nothing
    await nav('#settings?tab=backups');
    // the archived row is written by the CLI in its own process; on a busy computer the app's backup can be made
    // before it sees it, so the backup is tried up to three times
    let counts = '';
    for (let i = 0; i < 3; i++) {
      await click('[data-testid=backup-now]');
      await $('[data-testid=backup-Manual]');
      await click('[data-testid=restore-open]');
      await click('[data-testid=restore-src-Manual]');
      await hasText('[data-testid=restore-counts]', 'archived transcripts');
      counts = (await text('[data-testid=restore-counts]')).replace(/,/g, '');
      if (/\b1 archived/.test(counts)) break;
      await page.keyboard.press('Escape');
      await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), 'the dialog closed');
      await sleep(2000);
    }
    assert.ok(+((counts.match(/(\d+) requests/) || [])[1] || 0) > 0 && /\b1 archived/.test(counts), counts);
    const before = JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8'));
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=welcome-adopt]')")), 'its own backup: this computer is in it as itself, nothing to adopt');
    assert.equal((await text('[data-testid=welcome-new]')).trim(), 'Restore');
    await shot('47-restore-dialog');
    await click('[data-testid=welcome-new]');
    await hasText('#toast', 'Restored: 0 requests');
    const after = JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8'));
    assert.equal(after.device_id, before.device_id, 'its own backup: the id stays');
    // Welcome back: a sync folder with another computer's journal (seeded as the phase 1 test does), chosen
    const sync = path.join(sb, 'sync-welcome'), dev = 'e2e-desk-8888', inc = 'inc-e2e-8', devDir = path.join(sync, 'devices', dev);
    const t0 = Date.now() - 86400000, key = 'github.com/example/platform-gitops', cwd = 'C:\\desk\\Projects\\platform-gitops';
    const usage = (n) => ({ request_id: `claude:desk-s1:m${n}`, profile: 'claude-main', harness: 'claude', ts: t0 + n * 60000, model: 'claude-opus-5-5', project: cwd, session_id: 'desk-s1', input: 1000, output: 200, cache_read: 500, cache_write: 0, ttft_ms: 900, gen_ms: 4000, cost_usd: 0.0081, price_rev: 'e2e' });
    const session = { harness: 'claude', profile: 'claude-main', id: 'desk-s1', title: 'Rotate the desk certificates', cwd, started_at: t0, last_active_at: t0 + 120000, prompts: 2, tool_calls: 2, failed: 0, messages: 4, model: 'claude-opus-5-5', tokens: 3400, source_path: '', project_key: key, project_name: 'platform-gitops', open: false, tags: [] };
    const chunk = jl([{ seq: 1, ts: t0, op: 'usage', key: usage(1).request_id, data: usage(1) }, { seq: 2, ts: t0 + 60000, op: 'usage', key: usage(2).request_id, data: usage(2) },
      { seq: 3, ts: t0 + 120000, op: 'session', key: 'claude/claude-main/desk-s1', data: session }]);
    const file = `${inc}-1-3.jsonl`;
    write(path.join(devDir, 'journal', file), chunk);
    write(path.join(devDir, 'device.json'), JSON.stringify({ id: dev, name: 'DESK', os: 'windows', app_version: '1.5.0', incarnation: inc, roots: { [key]: cwd }, updated_at: Date.now() }));
    write(path.join(devDir, 'manifest.json'), JSON.stringify({ incarnation: inc, last_seq: 3, chunks: [{ file, from: 1, to: 3, sha256: createHash('sha256').update(chunk).digest('hex'), bytes: Buffer.byteLength(chunk) }] }));
    // a backup there that does not read: said in the dialog, and the rest is offered all the same
    write(path.join(sync, 'backups', dev, '2026-01-02 03.04.05 Automatic.zip'), 'half a copy');
    // what the chooser does after the picker: the folder is set, then Welcome back asks
    await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_set', args: { sync_mode: 'folder', sync_folder: arguments[0] } })", [sync]);
    await exec("import('./restore.js').then((m) => m.welcomeBack(arguments[0]))", [sync]);
    await hasText('[data-testid=restore-passed-over]', '2026-01-02 03.04.05 Automatic.zip');
    await hasText('[data-testid=welcome-back]', 'DESK');
    await hasText('[data-testid=restore-computers]', 'DESK · 2 requests · 1 sessions');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=welcome-adopt]')")), 'no record with this computer\'s name: no adopt');
    await shot('48-welcome-back');
    await click('[data-testid=welcome-new]');
    await waitFor(async () => !(await exec("return !!document.querySelector('[data-testid=welcome-back]')")), 'the dialog closed');
    await nav('#sessions?days=all');
    await hasText('[data-testid=session-desk-s1] .a-pc', 'DESK');
    await click('[data-testid=read-desk-s1]');
    await shownIs('desk-s1');
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=session-desk-s1] [data-act=resume], #pane [data-act=resume]')")), 'a past computer\'s session is not resumed here as a local one');
    // Restore: the archived session goes back where Claude Code looks for its folder, byte for byte, and resumes there
    const archived = zlib.zstdDecompressSync(fs.readFileSync(path.join(archiveDir, 'platform-gitops', month, 'claude-claude-main-s-old-1.jsonl.zst')));
    await rowAction('s-old-1', 'arestore-s-old-1');
    await hasText('#toast', 'Restored');
    const back = path.join(home, '.claude', 'projects', repo.replace(/[^A-Za-z0-9]/g, '-'), 's-old-1.jsonl');
    assert.ok(fs.existsSync(back) && fs.readFileSync(back).equals(archived), 'back in the tool\'s folder, as it was archived');
    await waitFor(() => readLines(termLog).some((t) => t.args && t.args[1] === 'claude-main' && t.args[3] === '--resume' && String(t.args[4]).endsWith('s-old-1.jsonl') && t.args[5] === '--fork-session'), 'resumed from the restored file');
    assert.ok(fs.existsSync(path.join(archiveDir, 'platform-gitops', month, 'claude-claude-main-s-old-1.jsonl.zst')), 'the archive keeps its copy');
    await waitFor(() => exec("return !document.querySelector('[data-testid=archived-s-old-1]')"), 'listed as a session of the tool again');
  });

  // ---- index and watcher (WP-10) ----
  // The pages read the sessions table; the folder watcher puts a changed file into it within a second and the
  // page redraws in place; the search is the index's (FTS5); the list comes in pages of 50.
  await test('index and watcher: a seeded file is on the Sessions page within two seconds, the search finds a word of a title, and the list pages at 50', async () => {
    await nav('#sessions?days=all');
    await $('[data-testid=session-s-main-1]');
    const t = new Date().toISOString();
    const f = path.join(home, '.claude', 'projects', 'p', 's-watched-1.jsonl');
    // no reload, no click: the watcher sees the file and the page redraws through the refreshed event
    const t0 = Date.now();
    write(f, jl([
      { type: 'user', sessionId: 's-watched-1', cwd: repo, timestamp: t, message: { role: 'user', content: 'Watch the Velero schedule drift' } },
      { type: 'assistant', sessionId: 's-watched-1', cwd: repo, timestamp: t, message: { id: 'w1', model: 'claude-opus-5-5', usage: { input_tokens: 40, output_tokens: 8 }, content: [{ type: 'text', text: 'Watched.' }] } },
    ]));
    await waitFor(() => exec("return !!document.querySelector('[data-testid=session-s-watched-1]')"), 'the new session on the page without a reload', 2000);
    console.log(`     indexed and drawn in ${Date.now() - t0} ms`);
    assert.equal(await text('[data-testid=page-title]'), 'Sessions', 'still the Sessions page');
    const st = JSON.parse(hrm('index', 'status', '--json'));
    assert.ok(st.watcher === true && st.sessions >= 5 && st.tools.some((x) => x.harness === 'claude'), JSON.stringify(st));
    // the search: a word of the title, through the top bar and the CLI
    await type('[data-testid=find]', 'velero');
    await waitFor(async () => (await exec("return [...document.querySelectorAll('.a-srow')].map((r) => r.dataset.testid)")).join() === 'session-s-watched-1', 'only the Velero session');
    assert.ok(hrm('sessions', '--search', 'velero').includes('s-watched-1'), 'the CLI searches the same index');
    await page.fill('[data-testid=find]', '');
    await exec(`document.getElementById('find').dispatchEvent(new Event('input'))`);
    await waitFor(async () => (await exec("return document.querySelectorAll('.a-srow').length")) > 1, 'every session is back');
    // paging: 60 more sessions, 50 on the first page and the rest on the next
    for (let i = 0; i < 60; i++) {
      const at = new Date(Date.now() - (i + 1) * 60000).toISOString();
      write(path.join(home, '.claude', 'projects', 'p', `s-page-${i}.jsonl`), jl([{ type: 'user', sessionId: `s-page-${i}`, cwd: repo, timestamp: at, message: { role: 'user', content: `Paged session ${i}` } }]));
    }
    hrm('index', 'refresh');
    await nav('#sessions?days=all&group=tool');
    await $('[data-testid=s-pager]');
    await waitFor(async () => (await exec("return document.querySelectorAll('.a-srow').length")) === 50, '50 rows on the first page');
    const count = await text('[data-testid=sessions-count]');
    assert.ok(+(count.replace(/,/g, '').match(/^(\d+) in all/) || [])[1] >= 61, count); // the 60 seeded here and every earlier test's
    await click('[data-testid=page-next]');
    await waitFor(async () => (await exec("return location.hash")).includes('page=1') && (await exec("return document.querySelectorAll('.a-srow').length")) < 50 && (await exec("return document.querySelectorAll('.a-srow').length")) > 0, 'the rest on the next page');
    await shot('60-sessions-paged');
    // a group's Show all fetches its rows beyond the page
    await nav('#sessions?days=all&group=tool');
    await $('[data-testid=s-more-claude]');
    await click('[data-testid=s-more-claude]');
    await waitFor(async () => (await exec("return document.querySelectorAll('.a-srow').length")) > 60, 'every Claude Code session in the group');
  });

  // ---- safety (1.9.15) ----
  // A redraw nobody asked for (a refresh, a poll) leaves alone what the reader is doing; a failure is said, not lost.
  // `refreshed` is what the backend emits after each import and after each change the folder watcher sees.
  const refreshed = () => exec("return window.__TAURI__.event.emit('refreshed', { new_rows: 0 })");
  const renders = () => exec("if (window.__renders === undefined) { window.__renders = 0; document.addEventListener('rendered', () => window.__renders++); } return window.__renders");
  const anAccount = () => JSON.parse(hrm('list', '--json'))[0].name;

  await test('a background refresh keeps what was typed into a field that has lost the focus, and Save stores it', async () => {
    const name = anAccount();
    await nav(`#account?name=${name}&tab=settings`);
    await $('#pf-email');
    await page.fill('#pf-email', 'typed@example.com');
    await page.press('#pf-email', 'Tab');
    assert.notEqual(await exec('return document.activeElement.id'), 'pf-email', 'the field lost the focus');
    const n = await renders();
    await refreshed();
    await waitFor(async () => (await renders()) > n, 'the background redraw', 15000);
    assert.equal(await exec("return document.getElementById('pf-email').value"), 'typed@example.com', 'what was typed is still in the field');
    await click('[data-act=save-email]');
    await waitFor(() => JSON.parse(hrm('list', '--json')).find((p) => p.name === name).expected_email === 'typed@example.com', 'the typed email saved');
    // (the page draws the saved value a moment after it is on the disk: what is typed next comes after that)
    await waitFor(() => exec("return document.getElementById('pf-email').defaultValue === 'typed@example.com'"), 'the page drawn with the saved email');
    // a save of one field keeps what was typed in another and not saved yet
    await page.fill('#pf-email', 'second@example.com');
    await click('[data-testid=rename-save]');
    await hasText('#toast', 'Renamed');
    await sleep(500);
    assert.equal(await exec("return document.getElementById('pf-email').value"), 'second@example.com', 'the other field keeps what was typed');
    // moving to another account shows that account's own value, not the one typed here
    await page.fill('#pf-label', 'Typed and left');
    await page.press('#pf-label', 'Tab');
    const other = JSON.parse(hrm('list', '--json')).find((p) => p.name !== name);
    await nav(`#account?name=${other.name}&tab=settings`);
    await waitFor(async () => (await text('[data-testid=detail-name]')).includes(other.label), 'the other account');
    assert.equal(await exec("return document.getElementById('pf-label').value"), other.label, 'another page starts from its own values');
  });

  // ---- Settings and Computers as the 1.10 drawings draw them ----
  await test('settings: choosing a section shows only it and sets the address, a link to a section opens it, and Back returns to the one before', async () => {
    await nav('#settings');
    await $('[data-testid=sec-appearance]');
    const shown = () => exec("return { panes: [...document.querySelectorAll('#set-panes .set-pane')].map((p) => p.dataset.testid), on: [...document.querySelectorAll('[data-testid=set-nav] a.on .t')].map((a) => a.textContent.trim()), hash: location.hash }");
    assert.deepEqual(await shown(), { panes: ['sec-appearance'], on: ['Appearance'], hash: '#settings' }, 'the first section, when the address names none');
    await click('[data-testid=set-tab-connections]');
    await $('[data-testid=sec-connections] #st-port');
    assert.deepEqual(await shown(), { panes: ['sec-connections'], on: ['Connections'], hash: '#settings?tab=connections' });
    assert.ok(!(await exec("return !!document.querySelector('[data-testid=st-theme]')")), 'the rows of the other sections are not on the page');
    assert.deepEqual(await exec("return [document.querySelector('[data-testid=nav-settings]').getAttribute('aria-current'), document.querySelector('.set-pane .pane-head').innerText.replace(/\\s+/g, ' ').trim()]"), ['page', 'Connections 3 settings'], 'Settings stays lit in the sidebar; the card names the section and counts its rows');
    assert.equal(await page.getAttribute('[data-testid=tip-push-relay]', 'aria-describedby'), 'tip-push-relay');
    assert.match(await page.textContent('#tip-push-relay'), /A session needs you/);
    for (const origin of ['https://push.example.test', '']) {
      await page.fill('#st-push-relay', origin);
      await click('[data-testid=st-push-relay-save]');
      await waitFor(() => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).push_relay_url === origin, 'push relay address saved');
    }
    // a link to a section opens it
    await nav('#settings?tab=backups');
    await $('[data-testid=sec-backups] [data-testid=backup-now]');
    assert.deepEqual(await shown(), { panes: ['sec-backups'], on: ['Backups'], hash: '#settings?tab=backups' });
    // Back returns to the section before; a section this system does not have opens the first
    await exec('history.back()');
    await $('[data-testid=sec-connections]');
    assert.equal((await shown()).hash, '#settings?tab=connections');
    await nav('#settings?tab=nothing');
    await $('[data-testid=sec-appearance]');
    // Apps › Harness Manager leads to Updates
    await exec("return import('./core.js').then((c) => c.go('settings', { tab: 'updates' }))");
    await $('[data-testid=sec-updates] [data-key=setting-self]');
  });

  await test('settings: #settings?tab=archive opens Session archive, a group of its own after Backups, with the warning about what Claude Code deletes', async () => {
    // (the archive test above may have left the archive on, which ends the warning: off for this test, and put back after it)
    const wasOn = (() => { try { return hrm('settings', 'archive_on').trim() === 'true' ? hrm('settings', 'archive_days').trim() : null; } catch { return null; } })();
    if (wasOn) hrm('settings', 'archive_days', '0');
    try { await archiveGroup(); } finally { if (wasOn) hrm('settings', 'archive_days', wasOn); }
  });
  async function archiveGroup() {
    await nav('#home');
    await nav('#settings?tab=archive');
    await $('[data-testid=sec-archive] [data-testid=st-archive-days]');
    const d = await exec(`const q = (s) => document.querySelector(s), pane = q('[data-testid=sec-archive]'), warn = pane.querySelector('[data-key=note-cleanup]'), tabs = [...document.querySelectorAll('[data-testid=set-nav] a[data-act=set-tab]')];
      return { panes: [...document.querySelectorAll('#set-panes .set-pane')].map((p) => p.dataset.testid), on: [...document.querySelectorAll('[data-testid=set-nav] a[aria-current=true]')].map((a) => a.dataset.testid), after: tabs[tabs.findIndex((a) => a.dataset.v === 'archive') - 1].dataset.v,
        head: pane.querySelector('.pane-head').innerText.replace(/\\s+/g, ' ').trim(), n: q('[data-testid=set-tab-archive] .n').textContent, rows: [...pane.querySelectorAll('.srow[data-key^=setting-] .what .row > b')].map((b) => b.textContent),
        blocks: [...pane.querySelectorAll('.srow[data-key^=block-]')].map((r) => r.dataset.key), backups: !!pane.querySelector('[data-testid=backup-now], [data-testid=restore-open], [data-testid=st-bkhours]'),
        warn: warn && { cls: warn.classList.contains('is-warn'), icon: !!warn.querySelector('.what b svg'), bg: getComputedStyle(warn).backgroundColor !== getComputedStyle(pane.querySelector('[data-key=setting-arch]')).backgroundColor, counted: warn.dataset.key.startsWith('setting-'), text: warn.querySelector('[data-testid=st-cleanup-risk]').textContent },
        wide: document.getElementById('sheet').scrollWidth <= document.getElementById('sheet').clientWidth, lit: q('[data-testid=nav-settings]').getAttribute('aria-current') }`);
    assert.deepEqual([d.panes, d.on, d.after, d.lit], [['sec-archive'], ['set-tab-archive'], 'backups', 'page'], 'the archive group alone, lit in the list right after Backups; Settings lit in the rail');
    assert.equal(d.head, `Session archive ${d.rows.length} settings`);
    assert.equal(+d.n, d.rows.length, 'the list counts its settings');
    assert.deepEqual(d.rows.filter((r) => r !== 'Leave out accounts'), ['Archive sessions older than', 'Also archive big sessions', 'Keep archived sessions', 'Encrypt the copies', 'Archive location'], 'the archive\'s settings: ' + d.rows);
    assert.deepEqual([d.blocks, d.backups], [['block-archive'], false], 'then the archive itself with Preview and Archive now; nothing of Backups');
    // the fixture's Claude account keeps 30 days and nothing copies its sessions first: said here, as a warning that is not a setting
    assert.ok(d.warn, 'the warning about Claude Code\'s own cleanup is in this group');
    assert.deepEqual([d.warn.cls, d.warn.icon, d.warn.bg, d.warn.counted], [true, true, true, false], 'tinted and marked with an icon, so it does not rest on colour; not counted as a setting');
    assert.match(d.warn.text, /keeps \d+ days/);
    assert.ok(d.wide, 'nothing wider than the page');
    await shot('14f-settings-archive-light');
    await exec("document.documentElement.dataset.theme = 'dark'");
    await shot('14f-settings-archive-dark');
    await exec("document.documentElement.dataset.theme = 'light'");
    // Back from a section chosen in the list returns here
    await click('[data-testid=set-tab-backups]');
    await $('[data-testid=sec-backups] [data-testid=backup-now]');
    await exec('history.back()');
    await $('[data-testid=sec-archive]');
    assert.equal(await exec('return location.hash'), '#settings?tab=archive');
  }

  await test('settings: Search settings finds rows in other sections by label and by help, says when nothing matches, survives a redraw, and gives the section back when cleared', async () => {
    await nav('#settings');
    await $('[data-testid=sec-appearance]');
    const found = () => exec("return [...document.querySelectorAll('#set-panes .set-pane')].map((p) => (p.querySelector('h2')?.textContent || '') + ': ' + [...p.querySelectorAll('.srow .what .row > b')].map((b) => b.textContent).join(', '))");
    const search = async (t) => { await page.fill('[data-testid=set-find]', t); await sleep(150); return found(); };
    assert.deepEqual(await search('router'), ['Connections: Router port'], 'a row of another section, by its label');
    assert.deepEqual(await search('127.0.0.1'), ['Connections: Router port'], 'and by its line of help');
    assert.deepEqual(await search('TRAY'), ['Window and terminal: Close to the tray, Launch at sign-in'], 'in any case; the rows of one section under its name');
    assert.deepEqual(await exec("return [document.querySelector('.set-pane .pane-head .muted').textContent, document.querySelectorAll('[data-testid=set-nav] a.on').length]"), ['2 found', 0], 'the head counts the rows found; no section is lit while rows of several may show');
    const many = await search('log');
    assert.ok(many.length >= 3 && many.some((s) => s.startsWith('Limits: Live Claude and Grok limits')) && many.some((s) => s.startsWith('Log: Keep a log')), 'rows of several sections, each under its section: ' + many.join(' | '));
    // a found row works where it is, and the redraw after it keeps the words, the rows found and the focus
    await search('tray');
    await page.focus('[data-testid=set-find]');
    const before = JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).close_to_tray;
    await exec("document.querySelector('[data-testid=st-tray]').dataset.old = '1'; document.querySelector('[data-testid=st-tray]').click()");
    await waitFor(() => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).close_to_tray === !before, 'the switch in a found row saved');
    await waitFor(() => exec("const e = document.querySelector('[data-testid=st-tray]'); return !!e && !e.dataset.old"), 'redrawn');
    assert.deepEqual([await exec("return document.getElementById('set-find').value"), await exec('return document.activeElement.id'), await found()], ['tray', 'set-find', ['Window and terminal: Close to the tray, Launch at sign-in']]);
    await exec("document.querySelector('[data-testid=st-tray]').click()");
    await waitFor(() => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).close_to_tray === before, 'and put back');
    await exec("return import('./core.js').then((c) => c.render(true))");
    assert.equal(await exec("return document.getElementById('set-find').value"), 'tray', 'a background redraw keeps the words too');
    // nothing matches
    assert.deepEqual(await search('zzzz-nothing'), [': ']);
    assert.equal((await text('[data-testid=set-none]')).trim(), 'No setting matches.');
    await shot('14d-settings-search-none');
    await search('transcripts');
    await shot('14e-settings-search');
    // cleared, the chosen section is back; choosing a section from the list ends a search too
    assert.deepEqual(await search(''), ['Appearance: Theme, Light and dark, Limits shown as, Animations, Text size']);
    await search('router');
    await click('[data-testid=set-tab-log]');
    await $('[data-testid=sec-log] [data-testid=log-open]');
    assert.deepEqual([await exec("return document.getElementById('set-find').value"), await found()], ['', ['Log: Keep a log, Level, Log file']]);
  });

  await test('computers: the page as drawn, and every action opens its dialog: Pair, Rename, Details, Forget, Change, Stop syncing, Change how you sync, Join', async () => {
    // (the folder chosen by the Welcome back test is in use, with the computers found in it; Edit address… is in the
    // pairing test, Add a computer… and Leave the hub… in the hub test)
    const dialog = async (title) => {
      await waitFor(async () => (await exec("return document.querySelector('#dialog-root .modal-card')?.getAttribute('aria-label') || ''")).startsWith(title), 'the dialog ' + title);
      await page.keyboard.press('Escape');
      await waitFor(async () => !(await exec("return document.getElementById('dialog-root').innerHTML")), title + ' closed');
    };
    const menu = async (button) => {
      await click(button);
      return exec("return [...document.querySelectorAll('.menu button')].map((b) => b.textContent + (b.classList.contains('danger') ? ' (danger)' : ''))");
    };
    await nav('#computers');
    await $('[data-testid=sync-folder].on');
    await $('[data-testid=computer-cards] .pc ~ .pc');
    await page.mouse.move(640, 700);
    const lay = await exec(`const r = (s) => document.querySelector(s).getBoundingClientRect(), c = [...document.querySelectorAll('.pc')].map((e) => e.getBoundingClientRect());
      return { n: c.length, row: c.slice(0, 3).every((x) => x.top === c[0].top), widths: [...new Set(c.map((x) => Math.round(x.width)))], first: [document.querySelector('.pc .pc-n').textContent === arguments[0], document.querySelector('.pc .pill')?.textContent],
        heads: [...document.querySelectorAll('.pc')].every((e) => e.querySelector('.pc-dot') && e.querySelector('[data-act=pc-menu]') && e.querySelector('[data-testid=transport]') && e.querySelector('.pc-run b') && [...e.children].filter((x) => !x.classList.contains('pc-note')).length === 7 && e.querySelector('[data-testid=transport]').parentElement.parentElement === e),
        cols: [...document.querySelectorAll('.pctab .thead, .pc')].map((e) => getComputedStyle(e).gridTemplateColumns), lefts: [...new Set([...document.querySelectorAll('.pc')].map((e) => Math.round(e.getBoundingClientRect().left)))].length,
        ways: [...document.querySelectorAll('[data-testid=ways] .way')].map((w) => [w.dataset.testid, w.classList.contains('on'), !!w.querySelector(':scope > svg'), !!w.querySelector('.pill.ok svg')].join()),
        order: r('[data-testid=computer-cards]').bottom <= r('[data-testid=computers]').top && r('.ways').bottom <= r('[data-key=setting-transcripts]').top,
        ctl: [...document.querySelectorAll('[data-testid=computers] .srow .ctl .sw')].map((e) => Math.round(e.getBoundingClientRect().right)), primary: [...document.querySelectorAll('#sheet .btn.primary')].map((b) => b.textContent), tonal: [...document.querySelectorAll('#sheet .page-head .btn.tonal')].map((b) => b.textContent.trim()),
        low: [...document.querySelectorAll('#sheet button, #sheet .sw')].filter((e) => !e.closest('.b-tip') && e.getBoundingClientRect().height < 28).map((e) => e.textContent + ' ' + e.getBoundingClientRect().height),
        wide: document.getElementById('sheet').scrollWidth <= document.getElementById('sheet').clientWidth,
        sw: [...document.querySelectorAll('[data-testid=computers] .sw input')].map((i) => [i.getAttribute('aria-label'), i.getAttribute('role'), getComputedStyle(i.parentElement.querySelector('b'), '::after').content === (i.checked ? '"On"' : '"Off"')].join()) }`,
    [await exec("return import('./core.js').then((c) => c.S.cache.computers.this.name)")]);
    assert.deepEqual(lay.first, [true, 'This computer'], 'this computer first, marked');
    assert.ok(lay.n >= 2 && !lay.row && lay.widths.length === 1 && lay.lefts === 1 && lay.heads, 'a row per computer in one table, equally wide, each with its dot, its facts, the sessions running and its ⋯: ' + JSON.stringify(lay));
    assert.equal(new Set(lay.cols).size, 1, 'the head line and every row share the same columns: ' + lay.cols);
    assert.deepEqual(lay.ways, ['sync-folder,true,true,true'], 'only the way in use, with its mark and a tick');
    assert.ok(lay.order, 'the computers, then how they sync: the ways over the switches');
    assert.deepEqual(await exec("const g = (s) => getComputedStyle(document.querySelector('[data-testid=computers] ' + s)); return [g('.srow').minHeight, g('.sw > i').width]"), ['58px', '44px'], 'the switch rows measure as drawn');
    assert.ok(new Set(lay.ctl).size === 1 && lay.ctl.length === 5, 'five switches in one column, at the right: ' + lay.ctl);
    assert.deepEqual(lay.sw, ['Encrypt the sync folder,switch,true', 'Carry transcripts,switch,true', 'Share what runs here,switch,true', 'Take messages from your other computers,switch,true', 'Sync API keys,switch,true'], 'each switch is named and says On or Off');
    assert.deepEqual([lay.primary, lay.tonal], [[], []], 'on a folder the other computer chooses it too: nothing to add here');
    assert.deepEqual(lay.low, [], 'every control at least 28 px tall');
    assert.ok(lay.wide, 'nothing wider than the page');
    await shot('60-light-computers');
    await exec("document.documentElement.dataset.theme = 'dark'");
    await shot('60-dark-computers');
    await exec("document.documentElement.dataset.theme = 'light'");
    // the ⋯ of this computer and of another
    assert.deepEqual(await menu('[data-testid=computer-cards] .pc [data-act=pc-menu]'), ['Rename…', 'Sync now', 'Details…']);
    await click('.menu [data-testid=pc-rename]');
    await dialog('Rename this computer');
    await click('[data-testid=computer-cards] .pc [data-act=pc-menu]');
    await click('.menu [data-testid=pc-details]');
    await dialog('Details of ');
    const peer = await menu('[data-testid=computer-cards] .pc ~ .pc [data-act=pc-menu]');
    assert.ok(peer[0] === 'Sync now' && peer.at(-1) === 'Forget… (danger)', 'another computer: Sync now first, Forget… last and in the danger colour: ' + peer);
    await click('.menu [data-testid^=forget-]');
    await dialog('Forget ');
    // how the computers sync
    assert.deepEqual(await menu('[data-testid=sync-folder-menu]'), ['Stop syncing… (danger)']);
    await click('.menu [data-testid=sync-off]');
    await dialog('Stop syncing');
    await exec('window.__picked = 0; window.__open = window.__TAURI__.dialog.open; window.__TAURI__.dialog.open = async () => { window.__picked++; return null; }');
    try {
      await click('[data-testid=sync-folder-pick]');
      await waitFor(() => exec('return window.__picked === 1'), 'Change… asks for a folder');
    } finally { await exec('window.__TAURI__.dialog.open = window.__open'); }
    await click('[data-testid=way-change]');
    await dialog('Change how you sync');
    await click('[data-testid=way-change]');
    await click('[data-testid=change-hub]');
    await dialog('Join a hub');
  });

  await test('Enter on a button inside a keyboard row presses the button, not the row', async () => {
    await nav('#accounts');
    await $('.acct-row [data-act=start]');
    const name = await exec("return document.querySelector('.acct-row [data-act=start]').dataset.name");
    const launches = () => readLines(termLog).filter((t) => JSON.stringify(t.args) === JSON.stringify(['run', name])).length;
    const before = launches();
    // the keyboard's way there: the name, the row's link, then Tab to its Start
    await page.focus(`[data-testid="open-${name}"]`);
    for (let i = 0; i < 4 && (await exec('return document.activeElement.dataset.act')) !== 'start'; i++) await page.keyboard.press('Tab');
    assert.equal(await exec('return document.activeElement.dataset.testid'), 'start-' + name, 'Tab reached the row\'s Start');
    await page.keyboard.press('Enter');
    await waitFor(async () => launches() === before + 1 || (await exec('return location.hash')) !== '#accounts', 'Enter did something');
    assert.equal(await exec('return location.hash'), '#accounts', 'the page did not move to the account');
    assert.equal(launches(), before + 1, 'the terminal log got the launch');
    // the row holds buttons, so it is no button itself: its name stands for it. Space selects the row (as a click does), Enter opens the account
    assert.deepEqual(await exec('const r = document.querySelector(arguments[0]); return [r.getAttribute("role"), r.getAttribute("tabindex")]', [`[data-testid="row-${name}"]`]), [null, null]);
    await page.focus(`[data-testid="open-${name}"]`);
    await page.keyboard.press('Space');
    await waitFor(async () => (await exec('return location.hash')) === '#accounts?sel=' + name, 'Space on the name selects the row');
    await waitFor(async () => (await exec("const a = document.activeElement, r = a.closest('[data-sel]'); return r && r.getAttribute('aria-current') && a.dataset.testid")) === 'open-' + name, 'the row is drawn as the selected one, with the focus on its name');
    await page.keyboard.press('Enter');
    await waitFor(async () => (await exec('return location.hash')).startsWith('#account?name='), 'Enter on the name opens the account');
    // a click on the name does too, and a project's row in the list is a link by its name
    await nav('#accounts');
    await click(`[data-testid="open-${name}"]`);
    await waitFor(async () => (await exec('return location.hash')).startsWith('#account?name='), 'a click on the name opens the account');
    await nav('#sessions?list=projects&days=all');
    await $('a.a-pname');
    await page.focus('a.a-pname');
    await page.keyboard.press('Enter');
    await waitFor(async () => (await exec('return location.hash')).startsWith('#sessions?project='), 'Enter on a project opens its sessions');
  });

  await test('Enter opens a Needs attention item, and a chosen filter chip says it is pressed', async () => {
    // two tools with an update, as a check for updates leaves it, their versions not read yet: the Overview lists
    // that under Needs attention as one entry, whose button opens Apps
    await exec(`const t = window.__TAURI__; window.__core = t.core;
      t.core = { ...t.core, invoke: (cmd, a, o) => window.__core.invoke(cmd, a, o).then((r) => (a && a.op === 'state' ? { ...r, app_updates: 2 } : a && a.op === 'apps' ? { ...r, latest: null } : r)) };`);
    try {
      await nav('#accounts');
      await nav('#home');
      const item = '[data-testid=attention] [data-testid=att-updates] a[href="#library?tab=apps"]';
      await $(item);
      await page.focus(item);
      await page.keyboard.press('Enter');
      await waitFor(async () => (await exec('return location.hash')) === '#library?tab=apps', 'the Apps page opened (Library\'s tab)');
      await hasText('[data-testid=page-title]', 'Library');
      await $('#sheet [data-testid=lib-tab-apps][aria-current=page]');
    } finally { await exec('window.__TAURI__.core = window.__core'); }
    const pressed = (css) => exec('return [...document.querySelectorAll(arguments[0])].map((b) => b.getAttribute("aria-pressed"))', [css]);
    await nav('#home');
    await $('[data-testid=tool-all]');
    assert.deepEqual([...new Set(await pressed('[data-act=home-tool]'))], ['true', 'false'], 'the tool chips of Today\'s replies: All pressed, the others not');
    await nav('#accounts');
    await $('[data-testid=chip-all]');
    assert.deepEqual([...new Set(await pressed('[data-act=acct-tool]'))], ['true', 'false'], 'the Accounts tool chips: All pressed, the others not');
  });

  await test('a read that fails behind a page on screen leaves the page and says so in the notice bar', async () => {
    const name = anAccount();
    await nav(`#account?name=${name}&tab=settings`);
    await $('#pf-email');
    // the reads of this account fail while this is on, as a locked database would make them
    const locked = (on) => exec(`const t = window.__TAURI__; window.__core ||= t.core;
      t.core = arguments[0] ? { ...t.core, invoke: (cmd, a, o) => (a && a.op === 'detail' ? Promise.reject(new Error('the database is locked')) : window.__core.invoke(cmd, a, o)) } : window.__core;`, [on]);
    const said = () => exec("return document.getElementById('notice').textContent.includes('the database is locked')");
    await locked(true);
    try {
      await refreshed();
      const shown = await waitFor(async () => ((await exec("return !!document.querySelector('#sheet [data-act=reload]')")) ? 'the error page' : (await said()) ? 'the notice' : ''), 'the failed read shown');
      assert.equal(shown, 'the notice', 'the failure is in the notice bar');
      assert.ok(await exec("return !!document.getElementById('pf-email')"), 'the page is still on screen');
      // the read works again: the notice goes with the next redraw
      await locked(false);
      await refreshed();
      await waitFor(async () => !(await said()), 'the notice gone once the page reads again');
      // moving to a page whose read fails has no page to keep: the error page, with Try again
      await locked(true);
      await nav(`#account?name=${name}&tab=overview`);
      await $('#sheet [data-act=reload]');
    } finally { await locked(false); }
    await click('#sheet [data-act=reload]');
    await $('[data-testid=detail-name]');
  });

  await test('a menu item that fails says so in the notice bar', async () => {
    await nav('#accounts');
    await $('.acct-row [data-act=account-menu]');
    await exec(`const t = window.__TAURI__; window.__core = t.core;
      t.core = { ...t.core, invoke: (cmd, a, o) => (a && a.op === 'open_folder' ? Promise.reject(new Error('the folder is gone')) : window.__core.invoke(cmd, a, o)) };`);
    try {
      await click('.acct-row [data-act=account-menu]');
      await page.click('.menu button:has-text("Open folder")');
      await hasText('#notice', 'the folder is gone');
    } finally { await exec('window.__TAURI__.core = window.__core'); }
  });

  await test('a project name being typed in place is not wiped by a background refresh', async () => {
    await nav('#sessions?list=projects&days=all');
    await click('[data-testid=project-cards] [data-act=project-rename]');
    await page.fill('input.a-rename', 'Half typed');
    await refreshed();
    await sleep(6000); // a background redraw comes within four seconds, and its reads take a moment
    assert.equal(await exec("return (document.querySelector('input.a-rename') || {}).value"), 'Half typed', 'the field is still open with what was typed');
    await page.keyboard.press('Escape');
    await waitFor(async () => !(await exec("return !!document.querySelector('input.a-rename')")), 'the rename closed');
    await $('[data-testid=project-cards] .a-pcard');
  });

  await test('the Claude sign-in dialog is drawn again only when what it shows changes', async () => {
    await nav('#accounts');
    await click('[data-testid=add-account]');
    await click('[data-testid=add-tool-claude]');
    await type('[data-testid=add-name]', 'steady-me');
    await click('[data-testid=add-create]');
    try {
      await $('[data-testid=login-code]');
      // focus outside the code field (inside it, the dialog was always left alone)
      await page.focus('#lg-cancel');
      await exec("window.__lg = document.getElementById('lg-cancel')");
      await sleep(2500); // two answers of the sign-in poll
      assert.ok(await exec('return window.__lg.isConnected && document.activeElement === window.__lg'), 'the same dialog, the focus where it was');
      await click('.dlg .dh [data-act=dialog-close]');
    } finally { hrm('remove', 'steady-me', '--delete-home'); }
    await nav('#home');
    await nav('#accounts');
  });

  await test('hidden in the tray, the window draws nothing; shown again, it catches up', async () => {
    const win = (call) => exec(`return window.__TAURI__.window.getCurrentWindow().${call}`);
    await nav('#accounts');
    await $('[data-testid=accounts-table]');
    await win('close()'); // what the title bar's X does
    // what the tray icon does: show the window and give it the focus
    const show = () => exec("return window.__TAURI__.core.invoke('call', { op: 'open_main', args: {} })");
    let n;
    try {
      await waitFor(async () => (await win('isVisible()')) === false, 'hidden');
      // (WebView2 goes on calling a page hidden this way visible, so the app asks the window instead)
      await sleep(5000); // a redraw already on its way when the window hid ends
      n = await renders();
      await refreshed();
      await sleep(6000);
      assert.equal(await renders(), n, 'no redraw while hidden');
    } finally { await show(); }
    // the focus the tray's show gives the window is the app's sign that it is back; Windows does not always give it
    // to a window a test shows, so the pointer moves over the window too, the app's other sign
    await page.mouse.move(400, 300);
    await page.mouse.move(420, 320);
    await waitFor(async () => (await renders()) > n, 'the redraw that waited, once the window shows', 15000);
  });

  await test('projects: a folder with the name of a repository offers to merge into it, and its sessions move there', async () => {
    const repo = path.join(home, 'Work', 'clone', 'twinshop'), folder = path.join(home, 'Work', 'codex', 'twinshop');
    write(path.join(repo, '.git', 'config'), '[remote "origin"]\n\turl = https://github.com/acme/twinshop.git\n');
    fs.mkdirSync(folder, { recursive: true });
    const files = [repo, folder].map((dir, i) => {
      const f = path.join(home, '.claude', 'projects', 'p', `s-shop-${i}.jsonl`);
      write(f, jl([{ type: 'user', sessionId: `s-shop-${i}`, cwd: dir, timestamp: new Date().toISOString(), message: { role: 'user', content: `Shop session ${i}` } }]));
      return f;
    });
    let key = '';
    try {
      hrm('index', 'refresh');
      await nav('#sessions?list=projects&days=30');
      await $('[data-testid=project-cards]');
      await nav('#sessions?list=projects&days=all&per=50'); // another range, so the list is read again
      const rows = () => exec("return [...document.querySelectorAll('.a-pcard')].filter((r) => r.querySelector('.a-pname').textContent === 'twinshop').map((r) => [r.dataset.key, !!r.querySelector('[data-act=project-merge]'), Math.round(r.getBoundingClientRect().height)])");
      await waitFor(async () => (await rows()).length === 2, 'two rows named twinshop');
      const two = await rows();
      key = two.map(([k]) => k).find((k) => k !== 'github.com/acme/twinshop');
      assert.deepEqual(two.map(([k, m]) => [k === key, m]).sort(), [[false, false], [true, true]], 'the folder offers it, the repository does not: ' + JSON.stringify(two));
      assert.ok(two.every(([, , h]) => h === 52), 'the button keeps the row its height: ' + JSON.stringify(two));
      await shot('61d-projects-merge-offer');
      await click('.a-pcard [data-act=project-merge]');
      await $('[data-testid=merge-into]');
      assert.equal(await exec("return document.querySelector('[data-testid=merge-into]').value"), 'github.com/acme/twinshop', 'the repository is chosen already');
      await shot('61e-projects-merge-dialog');
      await click('#pj-ok');
      await waitFor(async () => { const r = await rows(); return r.length === 1 && r[0][0] === 'github.com/acme/twinshop'; }, 'one project');
      await nav('#sessions?days=all&project=' + encodeURIComponent('github.com/acme/twinshop'));
      await waitFor(async () => (await exec("return document.querySelectorAll('.a-srow').length")) === 2, 'with the sessions of both');
    } finally { for (const f of files) fs.rmSync(f, { force: true }); if (key) hrm('projects', 'reset', key); hrm('index', 'refresh'); }
  });

  /** The top bar's search emptied: what an earlier test typed into it stays in it from page to page. */
  const clearFind = () => exec("const f = document.getElementById('find'); if (f.value) { f.value = ''; f.dispatchEvent(new Event('input')); }");
  await test('projects: a project started while another page was open is in the list when the reader comes back', async () => {
    await nav('#projects?days=all&per=50');
    await clearFind();
    await $('[data-testid=project-cards]');
    await nav('#settings');
    const at = () => exec("return import('./core.js').then((c) => c.S.usageAt || 0)"), before = await at();
    const f = path.join(home, '.claude', 'projects', 'p', 's-late.jsonl');
    write(f, jl([{ type: 'user', sessionId: 's-late', cwd: path.join(home, 'Work', 'latecomer'), timestamp: new Date().toISOString(), message: { role: 'user', content: 'Late session' } }]));
    try {
      hrm('index', 'refresh');
      // the refreshes come and go on Settings, which does not draw from them: one that came after the list opened would bring the project by itself
      await waitFor(async () => { const t = await at(); return t > before && Date.now() - t > 5000; }, 'the refreshes over, on another page', 40000);
      await nav('#projects?days=all&per=50');
      await waitFor(() => exec("return [...document.querySelectorAll('.a-pname')].some((n) => n.textContent === 'latecomer')"), 'the new project in the list', 5000);
    } finally { fs.rmSync(f, { force: true }); hrm('index', 'refresh'); }
  });

  // (last: its two folders are projects of every later list)
  await test('two projects of one name are told apart: in the Sessions groups, the Project picker and the Projects rows', async () => {
    // two folders named api, neither a repository: nothing but their paths tells them apart
    const dirs = ['acme', 'beta'].map((d) => path.join(home, 'Work', d, 'api'));
    const files = dirs.map((dir, i) => {
      fs.mkdirSync(dir, { recursive: true });
      const f = path.join(home, '.claude', 'projects', 'p', `s-twin-${i}.jsonl`);
      write(f, jl([{ type: 'user', sessionId: `s-twin-${i}`, cwd: dir, timestamp: new Date().toISOString(), message: { role: 'user', content: `Twinned session ${i}` } }]));
      return f;
    });
    try {
      hrm('index', 'refresh');
      const want = ['acme\\api', 'beta\\api'];
      // Sessions, grouped by project: two groups named api, each with the last two folders of its path beside the name
      await nav('#sessions?days=all&q=twinned');
      const heads = () => exec("return [...document.querySelectorAll('[data-testid=group]')].map((g) => [g.querySelector('.a-gname').textContent.trim(), (g.querySelector('[data-testid=group-hint]') || {}).textContent || ''])");
      await waitFor(async () => (await heads()).filter(([n]) => n === 'api').length === 2, 'two groups named api');
      assert.deepEqual((await heads()).filter(([n]) => n === 'api').map(([, h]) => h).sort(), want, 'a different second label on each');
      await shot('61-sessions-same-name');
      // the Project picker: the two carry it too; a project whose name is its own carries nothing
      await click('[data-testid=pick-project]');
      if (await exec("return !!document.querySelector('.menu [data-testid=pick-more]')")) await click('.menu [data-testid=pick-more]');
      await $('.menu [data-testid=pick-all]');
      const picks = await exec("return [...document.querySelectorAll('.menu [role=menuitem]')].map((b) => [(b.querySelector('.a-pkn > .trunc') || {}).textContent || '', (b.querySelector('.a-pkn small') || {}).textContent || ''])");
      assert.deepEqual(picks.filter(([n]) => n === 'api').map(([, h]) => h).sort(), want, 'in the picker: ' + JSON.stringify(picks));
      // every project of the menu: a name that is its own carries nothing; a name two share never reads the same twice
      const projects = picks.filter(([n]) => n), count = (n) => projects.filter(([m]) => m === n).length;
      assert.ok(projects.some(([n]) => count(n) === 1) && projects.every(([n, h]) => count(n) > 1 || h === ''), 'no second label where the name is enough: ' + JSON.stringify(projects));
      assert.equal(new Set(projects.map((p) => p.join(' '))).size, projects.length, 'no two items read the same: ' + JSON.stringify(projects));
      await shot('61b-picker-same-name');
      await page.keyboard.press('Escape');
      // Projects: each on its own row, the folders beside the name and its own path under it
      await nav('#projects?days=all&per=50');
      await clearFind();
      const rows = () => exec("return [...document.querySelectorAll('.a-pcard')].filter((r) => r.querySelector('.a-pname').textContent === 'api').map((r) => [(r.querySelector('[data-testid=dup-hint]') || {}).textContent || '', r.querySelector('.a-path').textContent])");
      await waitFor(async () => (await rows()).length === 2, 'two rows named api');
      const r = await rows();
      assert.deepEqual(r.map(([h]) => h).sort(), want, 'beside the name: ' + JSON.stringify(r));
      assert.ok(r[0][1] !== r[1][1] && r.every(([, p]) => p.endsWith('api')), 'and each its own path under it: ' + JSON.stringify(r));
      const all = await exec("return [...document.querySelectorAll('.a-pcard')].map((r) => [r.querySelector('.a-pname').textContent, (r.querySelector('[data-testid=dup-hint]') || {}).textContent || '', r.querySelector('.a-path').textContent].join(' | '))");
      assert.equal(new Set(all).size, all.length, 'no two rows read the same: ' + JSON.stringify(all));
      await shot('61c-projects-same-name');
    } finally { for (const f of files) fs.rmSync(f, { force: true }); hrm('index', 'refresh'); }
  });

  // ---------- the command palette (palette.js): Ctrl K, "Run a command" in the top bar ----------
  const palOpen = async () => { await page.keyboard.press('Control+k'); await $('[data-testid=palette]'); };
  const palGone = () => waitFor(async () => !(await exec("return !!document.querySelector('[data-testid=palette]')")), 'the palette closed');
  /** The rows' titles, in order; palChosen is the chosen row's place. */
  const palRows = () => exec("return [...document.querySelectorAll('[data-testid=pal-row]')].map((r) => r.querySelector('.trunc > b').textContent)");
  const palChosen = () => exec("return [...document.querySelectorAll('[data-testid=pal-row]')].findIndex((r) => r.classList.contains('on'))");
  const palType = (t) => page.fill('[data-testid=pal-q]', t);
  const addressIs = (h) => waitFor(async () => (await exec('return location.hash')) === h, 'the address ' + h);

  await test('command palette: Ctrl K opens it, also from a field, as a dialog with a listbox; arrows move, a resting pointer does not; Esc returns the focus; / moves to the page filter and is a character in a field', async () => {
    await nav('#accounts');
    await clearFind();
    await $('[data-testid=accounts-table]');
    // the top bar: the search keeps its job and its words, its hint is "/", and the Ctrl K key inside it opens the palette (named "Run a command")
    assert.deepEqual(await exec("return [document.querySelector('.search-box .kbd').textContent, document.getElementById('find').placeholder, document.querySelector('[data-testid=palette-open]').textContent]"), ['/', 'Filter accounts', 'Run a commandCtrl K']);
    await shot('70-palette-topbar');
    // the button is its key: the words are for a screen reader; a narrow window drops New session's words too, and the top bar holds everything
    const bar = () => exec("const t = document.querySelector('.topbar'), b = document.querySelector('[data-testid=palette-open]'), n = document.querySelector('[data-testid=new-session]'); return [innerWidth, b.querySelector('.cmd-label').getBoundingClientRect().width <= 1, b.querySelector('kbd').getBoundingClientRect().width > 0, b.getBoundingClientRect().height, t.scrollWidth <= t.clientWidth && n.getBoundingClientRect().right <= t.getBoundingClientRect().right, b.getAttribute('aria-label'), getComputedStyle(n.querySelector('.new-label')).display !== 'none', n.getAttribute('aria-label') || n.title || n.textContent.trim()]");
    assert.deepEqual(await bar(), [1280, true, true, 28, true, 'Run a command', true, 'New session'], 'at 1280: the key, 28 px tall and named; New session in words');
    await page.setViewportSize({ width: 1000, height: 800 });
    try { const b = await bar(); assert.deepEqual(b.slice(0, 7), [1000, true, true, 28, true, 'Run a command', false], 'at 1000: the key, still named; New session keeps its plus, and nothing leaves the bar'); assert.ok(b[7], 'New session is still named'); } finally { await page.setViewportSize({ width: 1280, height: 800 }); }
    await page.focus('#find');
    await palOpen();
    const d = await exec(`const p = document.querySelector('[data-testid=palette]'), q = document.getElementById('pal-q'), on = p.querySelector('.pal-r.on');
      return { is: [p.getAttribute('role'), p.getAttribute('aria-modal'), p.getAttribute('aria-label'), document.activeElement.id, q.getAttribute('role'), document.getElementById(q.getAttribute('aria-controls')).getAttribute('role')],
        chosen: q.getAttribute('aria-activedescendant') === on.id && on.getAttribute('role') === 'option' && on.getAttribute('aria-selected') === 'true', inert: document.querySelector('.frame').inert,
        foot: p.querySelector('.pal-f').textContent.replace(/\\s+/g, ''), hints: [...p.querySelectorAll('.pal-r kbd')].map((k) => k.textContent).slice(0, 3), n: p.querySelectorAll('.pal-r').length };`);
    assert.deepEqual(d.is, ['dialog', 'true', 'Command palette', 'pal-q', 'combobox', 'listbox'], 'a dialog; the focus in its box, which owns the list');
    assert.ok(d.chosen && d.inert, 'the first row is chosen and named to a screen reader; the page behind is inert');
    assert.deepEqual(d.hints, ['↵', 'Ctrl+2', 'Ctrl+3'], '↵ on the chosen row, Ctrl+N on the next');
    assert.ok(/^↑↓move↵runEscclose(\d+of)?\d+results$/.test(d.foot), 'the foot: ' + d.foot);
    // the arrows move the choice, the ↵ with it, around the ends
    await page.keyboard.press('ArrowDown');
    assert.deepEqual([await palChosen(), await exec("return [...document.querySelectorAll('.pal-r kbd')].map((k) => k.textContent).slice(0, 3)"), await exec("return document.getElementById('pal-q').getAttribute('aria-activedescendant')")], [1, ['Ctrl+1', '↵', 'Ctrl+3'], 'pal-r1']);
    await page.keyboard.press('ArrowUp');
    await page.keyboard.press('ArrowUp');
    // (the last of the rows there are now: a project's action joins the list a moment after it opens)
    assert.equal(await palChosen(), (await exec("return document.querySelectorAll('[data-testid=pal-row]').length")) - 1, 'up from the first row is the last');
    // a pointer resting where a row is drawn does not take the choice; moving it does
    const at = await exec("const r = document.getElementById('pal-r2').getBoundingClientRect(); return [r.left + 200, r.top + 20]");
    await page.keyboard.press('Escape');
    await palGone();
    assert.equal(await exec('return document.activeElement.id'), 'find', 'Esc returns the focus to where it was');
    await page.mouse.move(at[0], at[1]);
    await palOpen();
    await sleep(300);
    assert.equal(await palChosen(), 0, 'rows drawn under a resting pointer: the first row stays chosen');
    await page.mouse.move(at[0] + 4, at[1] + 2);
    await page.mouse.move(at[0] + 8, at[1] + 3);
    await waitFor(async () => (await palChosen()) === 2, 'the pointer moved: its row is chosen');
    // Ctrl K again closes it; the button opens it, and a click outside closes it with the focus back on the button
    await page.keyboard.press('Control+k');
    await palGone();
    await page.mouse.move(640, 700);
    await click('[data-testid=palette-open]');
    await $('[data-testid=palette]');
    await page.mouse.click(100, 700);
    await palGone();
    assert.equal(await exec('return document.activeElement.dataset.testid'), 'palette-open');
    // a dialog is modal: Ctrl K leaves it as it is
    await click('[data-testid=add-account]');
    await $('[data-testid=add-tool-claude]');
    await page.keyboard.press('Control+k');
    await sleep(200);
    assert.ok(await exec("return !!document.querySelector('[data-testid=add-tool-claude]') && !document.querySelector('[data-testid=palette]')"), 'no palette over a dialog');
    await page.keyboard.press('Escape');
    // "/" moves to the page's filter when no field has the keys, and is not typed; in a field it is a character
    await exec("document.activeElement.blur(); document.getElementById('sheet').focus()");
    await page.keyboard.press('/');
    assert.deepEqual(await exec("return [document.activeElement.id, document.getElementById('find').value]"), ['find', '']);
    await page.keyboard.type('a/b');
    assert.equal(await exec("return document.getElementById('find').value"), 'a/b', 'a / typed in the filter stays in it');
    await page.fill('[data-testid=find]', '');
    await exec(`document.getElementById('find').dispatchEvent(new Event('input'))`);
    await nav('#settings');
    await $('[data-testid=set-find]');
    await page.focus('[data-testid=set-find]');
    await page.keyboard.type('/');
    assert.deepEqual(await exec("return [document.activeElement.id, document.getElementById('set-find').value]"), ['set-find', '/'], 'and in Search settings');
    await page.fill('[data-testid=set-find]', '');
  });

  await test('command palette: with nothing typed it lists the useful actions and then the pages; typed words find a Settings row of another section, and Enter lands on that section', async () => {
    await nav('#settings?tab=backups');
    await $('[data-testid=sec-backups]');
    await palOpen();
    const e = await exec(`const g = [...document.querySelectorAll('#pal-list [role=group]')].map((x) => [x.querySelector('.pal-g').textContent, [...x.querySelectorAll('.pal-r')].map((r) => r.querySelector('.trunc').textContent)]);
      return { g, icon: !!document.querySelector('#pal-r0 .pal-ic img.ticon'), page: !!document.querySelector('#pal-list [role=group]:last-child .pal-ic svg') };`);
    assert.deepEqual(e.g.map(([n]) => n), ['Actions', 'Go to'], 'two groups: ' + JSON.stringify(e.g));
    assert.ok(/^Start \S+ recommended for /.test(e.g[0][1][0]) && e.icon, 'first, the recommended account of a tool, with the tool\'s own icon: ' + e.g[0][1][0]);
    assert.ok(e.g[0][1].includes('Start in a folder…') && e.g[0][1].some((r) => r.startsWith('New session in ')), 'then Start in a folder… and a new session in the latest project: ' + e.g[0][1]);
    assert.ok(e.g[1][1][0].startsWith('Today') && e.g[1][1].length >= 3 && e.page, 'then the destinations, with the rail\'s icons: ' + e.g[1][1]);
    assert.ok(e.g[0][1].length + e.g[1][1].length <= 9, 'nine rows at most');
    await palType('LAUNCH at');
    await waitFor(async () => (await palRows())[0] === 'Settings › Launch at sign-in', 'the row of Window and terminal, found from Backups');
    assert.deepEqual(await exec("const r = document.querySelector('.pal-r.on'); return [r.closest('[role=group]').querySelector('.pal-g').textContent, [...r.querySelectorAll('b mark')].map((m) => m.textContent).join('|'), getComputedStyle(r.querySelector('mark')).textDecorationLine, r.querySelector('.sub').textContent]"),
      ['Go to', 'Launch|at', 'underline', 'Starts hidden in the tray.'], 'under Go to, each typed word underlined whatever its case, the row\'s help line beside it');
    await page.keyboard.press('Enter');
    await addressIs('#settings?tab=window');
    await $('[data-testid=sec-window] [data-testid=st-autostart]');
    await palGone();
    // the palette's rows are the ones Search settings looks through: the same labels, section by section
    const both = await exec(`return import('./settings.js').then(async (s) => { const mine = (await s.settingRows()).find((x) => x.id === 'window').rows.map((r) => r.label);
      return [mine, [...document.querySelectorAll('[data-testid=sec-window] .srow .what .row > b')].map((b) => b.textContent)]; })`);
    assert.deepEqual(both[0], both[1]);
  });

  await test('command palette: Enter on "Start <account>" starts it as its Start button does, and Ctrl+3 runs the third row', async () => {
    await nav('#accounts');
    await clearFind();
    await $('.acct-row [data-act=start]');
    const [name, label] =await exec("const b = document.querySelector('.acct-row [data-act=start]'); return [b.dataset.name, b.closest('.acct-row').querySelector('.a-name').textContent]");
    const launches = () => readLines(termLog).filter((t) => JSON.stringify(t.args) === JSON.stringify(['run', name])).length;
    const before = launches();
    await palOpen();
    await palType('start ' + label);
    const i = await waitFor(async () => { const k = (await palRows()).indexOf('Start ' + label); return k >= 0 ? k + 1 : 0; }, 'Start ' + label + ' among the rows');
    for (let k = 1; k < i; k++) await page.keyboard.press('ArrowDown');
    assert.equal(await exec("return document.querySelector('.pal-r.on').closest('[role=group]').querySelector('.pal-g').textContent"), 'Actions');
    await page.keyboard.press('Enter');
    await palGone();
    await waitFor(() => launches() === before + 1, 'the terminal log got the launch');
    await hasText('#toast', 'Opened a terminal for ' + label);
    assert.equal(await exec('return location.hash'), '#accounts', 'the page stays');
    // Ctrl+3: the third row, without moving to it. "limits": Refresh limits, the Limits section, then the row of Appearance
    await palOpen();
    await palType('limits');
    await waitFor(async () => (await palRows())[2] === 'Settings › Limits shown as', 'the third row');
    assert.deepEqual((await palRows()).slice(0, 2), ['Refresh limits', 'Settings › Limits'], 'a title that starts with the word comes before one that has it later');
    await page.keyboard.press('Control+3');
    await addressIs('#settings?tab=appearance');
    await palGone();
  });

  await test('command palette: the Sessions group finds a session by title, newest first and five at most, a running one says so; a title with <b> in it is shown as text; nine rows at most; typing asks the backend for sessions only', async () => {
    const t = new Date().toISOString(), f = path.join(home, '.claude', 'projects', 'p', 's-palette-1.jsonl');
    const title = '<b>Quince</b> probe & <img src=x onerror=alert(1)>';
    write(f, jl([
      { type: 'user', sessionId: 's-palette-1', cwd: repo, timestamp: t, message: { role: 'user', content: 'Quince probe' } },
      { type: 'assistant', sessionId: 's-palette-1', cwd: repo, timestamp: t, message: { id: 'q1', model: 'claude-opus-5-5', usage: { input_tokens: 4, output_tokens: 2 }, content: [{ type: 'text', text: 'Done.' }] } },
      { type: 'ai-title', aiTitle: title, sessionId: 's-palette-1' },
    ]));
    try {
      hrm('index', 'refresh');
      await nav('#home');
      await drawn('Today');
      // every operation asked of the backend from here on; "zebra" is answered here with seven sessions, one of them running
      await exec(`const t = window.__TAURI__, now = Date.now(); window.__core = t.core; window.__ops = [];
        const zebra = { total: 7, groups: [{ key: 'd', name: 'd', sessions: Array.from({ length: 7 }, (_, i) => ({ profile: 'claude-main', id: 'z' + i, harness: 'claude', title: 'Zebra run ' + i, project_name: 'zoo', last_active_at: now - (6 - i) * 60000, open: i === 6 })) }] };
        const late = (ms) => new Promise((r) => setTimeout(r, ms)); // the projects answer late, as on a busy database
        t.core = { ...t.core, invoke: (cmd, a, o) => { window.__ops.push(a && a.op); return a && a.op === 'sessions' && a.args.filter.query === 'zebra' ? Promise.resolve(zebra) : a && a.op === 'projects' ? late(400).then(() => window.__core.invoke(cmd, a, o)) : window.__core.invoke(cmd, a, o); } };`);
      await palOpen();
      // a row chosen before the projects arrive is still the chosen one after the list is drawn again with them
      const second = (await palRows())[1];
      await page.keyboard.press('ArrowDown');
      await sleep(800);
      assert.deepEqual([await palChosen(), (await palRows())[1]], [1, second], 'rows that arrive do not move the choice');
      const opened = await exec('return window.__ops.splice(0)');
      assert.ok(opened.filter((o) => o === 'projects').length === 1 && !opened.includes('sessions') && !opened.includes('state'), 'opening reads the projects once, and no session: ' + opened);
      await page.keyboard.type('quince probe', { delay: 25 });
      await waitFor(async () => (await palRows()).includes(title), 'the session, by its title');
      await sleep(400);
      const typed = await exec('return window.__ops.splice(0)');
      assert.ok(typed.filter((o) => o === 'sessions').length <= 2 && !typed.some((o) => ['projects', 'state', 'backups', 'archive_status', 'home', 'detail', 'limits_extra'].includes(o)), 'twelve keys: the session search after a pause, nothing else: ' + typed);
      const s = await exec(`const r = [...document.querySelectorAll('[data-testid=pal-row]')].find((x) => x.textContent.includes('Quince'));
        return { g: r.closest('[role=group]').querySelector('.pal-g').textContent, inside: [...r.querySelectorAll('.trunc > b *')].map((x) => x.tagName + ':' + x.textContent), img: document.querySelectorAll('#pal-list img:not(.ticon)').length, sub: r.querySelector('.sub').textContent };`);
      assert.deepEqual([s.g, s.inside, s.img], ['Sessions', ['MARK:Quince', 'MARK:probe'], 0], 'under Sessions; the markup of its title is text, only the typed words are marked');
      assert.ok(s.sub.includes('platform-gitops') && s.sub.includes('Today'), 'its project and when: ' + s.sub);
      // Enter opens the session's page
      await page.keyboard.press('Enter');
      await addressIs('#session?profile=claude-main&id=s-palette-1');
      await palGone();
      // newest first, five at most, and the running one says so
      await palOpen();
      await palType('zebra');
      await waitFor(async () => (await palRows()).includes('Zebra run 6'), 'the sessions found');
      assert.deepEqual(await exec("return [...document.querySelectorAll('#pal-list [role=group]:last-child .pal-r .trunc')].map((r) => r.querySelector('b').textContent + ' | ' + r.querySelector('.sub').textContent.split(', ')[0])"),
        ['Zebra run 6 | running now', 'Zebra run 5 | zoo', 'Zebra run 4 | zoo', 'Zebra run 3 | zoo', 'Zebra run 2 | zoo']);
      assert.equal(await text('[data-testid=pal-count]'), '5 of 7 results');
      // nine rows at most, whatever is typed
      for (const q of ['', 's', 'a', 'se', 'start', 'settings']) {
        await palType(q);
        await sleep(450);
        const [n, count] = await exec("return [document.querySelectorAll('[data-testid=pal-row]').length, document.querySelector('[data-testid=pal-count]').textContent]");
        assert.ok(n > 0 && n <= 9, `"${q}": ${n} rows`);
        const m = /^(?:(\d+) of )?(\d+) results?$/.exec(count);
        assert.ok(m && +(m[1] || m[2]) === n && +m[2] >= n, `"${q}": the count says how many of how many: ${count}`);
      }
      assert.equal(await exec("return document.querySelectorAll('[data-testid=pal-row]').length"), 9, 'a word with many matches fills the nine');
      await palType('zzzz-nothing');
      await hasText('[data-testid=pal-none]', 'Nothing matches.');
      await page.keyboard.press('Enter'); // nothing to run: it stays
      assert.ok(await exec("return !!document.querySelector('[data-testid=palette]')"));
      await page.keyboard.press('Escape');
      await palGone();
    } finally { await exec('if (window.__core) window.__TAURI__.core = window.__core'); fs.rmSync(f, { force: true }); hrm('index', 'refresh'); }
  });

  await test('command palette: it measures as its drawing (640 px near the top, 40 px rows, nothing under 12 px), in every theme', async () => {
    await nav('#home');
    await drawn('Today');
    const was = await exec("return import('./core.js').then((c) => [c.S.state.settings.brand || 'hm', c.S.state.settings.theme])");
    const look = (brand, theme) => exec("return import('./core.js').then(async (c) => { await c.call('settings_set', { key: 'brand', value: arguments[0] }); await c.call('settings_set', { key: 'theme', value: arguments[1] }); await c.loadState(); })", [brand, theme]);
    try {
      for (const [brand, theme] of [['hm', 'dark'], ['hm', 'light'], ['vg', 'dark'], ['vg', 'light']]) {
        await look(brand, theme);
        await page.mouse.move(640, 760);
        await palOpen();
        await sleep(500);
        await shot(`70-palette-empty-${brand}-${theme}`);
        await palType('start');
        await sleep(600);
        await shot(`70-palette-start-${brand}-${theme}`);
        const d = await exec(`const cs = (e) => getComputedStyle(e), q = (s) => document.querySelector(s), box = (s) => q(s).getBoundingClientRect(), small = [];
          for (const el of document.querySelectorAll('[data-testid=palette] *')) if ([...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) && parseFloat(cs(el).fontSize) < 12) small.push(el.className + ' ' + cs(el).fontSize);
          return { card: [box('[data-testid=palette]').left, box('[data-testid=palette]').top, box('[data-testid=palette]').width], input: [box('.pal-in').height, cs(q('#pal-q')).fontSize], row: [box('.pal-r').height, cs(q('.pal-r')).fontSize, cs(q('.pal-r b')).fontWeight],
            group: cs(q('.pal-g')).fontSize, foot: [box('.pal-f').height, cs(q('.pal-f')).fontSize], kbd: cs(q('.pal-r kbd')).fontSize, small, fits: box('[data-testid=palette]').bottom <= innerHeight,
            cut: [...document.querySelectorAll('.pal-r')].filter((r) => r.scrollWidth > r.clientWidth + 1).length, bg: cs(q('[data-testid=palette]')).backgroundColor, canvas: cs(document.body).backgroundColor };`);
        assert.deepEqual(d.card, [320, 56, 640], `${brand} ${theme}: 640 px wide, centred, 7% of the window from the top`);
        assert.deepEqual([d.input, d.row, d.group, d.foot, d.kbd], [[46, '15px'], [38, '13.5px', '700'], '12.5px', [36, '12.5px'], '12px'], `${brand} ${theme}: the box 46 px at 15, rows 38 px at 13.5 with the chosen title bold, the foot 36 px`);
        assert.deepEqual([d.small, d.fits, d.cut], [[], true, 0], `${brand} ${theme}: nothing under 12 px, inside the window, no row wider than the card`);
        assert.notEqual(d.bg, d.canvas, `${brand} ${theme}: the card stands off the page`);
        await page.keyboard.press('Escape');
        await palGone();
      }
    } finally { await look(was[0], was[1]); }
  });

  await test('limit resets and credits: Overview chips, account Limits, stale readings and vendor handoffs', async () => {
    const cx = 'codex-reset-test', cl = 'claude-reset-test', uuid = 'claude-fixture-1';
    const observed = Date.now(), nextWeek = observed + 3 * 86400e3;
    const codexReading = (at, used, balance) => jl([{
      type: 'event_msg', timestamp: new Date(at).toISOString(), payload: { type: 'token_count', rate_limits: {
        primary: { used_percent: used, window_minutes: 10080, resets_at: Math.floor(nextWeek / 1000) },
        credits: { has_credits: true, unlimited: false, balance },
      } },
    }]);
    const card = '[data-testid=limits-card]', waiting = '[data-testid=quota-handoff-status]';
    const cxLane = `[data-testid=lane-${cx}]`, clLane = `[data-testid=lane-${cl}]`;
    const redraw = () => exec("return import('./core.js').then((c) => c.render(true))");
    const why = '[data-testid=use-next] [data-testid=why]';
    const openUsage = async (action, name, url) => {
      const before = readLines(urlLog).length;
      await click(`[data-testid=quota-${action}]`);
      await hasText('[role=dialog]', name);
      if (action !== 'usage') await hasText('[role=dialog]', action === 'paid-reset' ? 'costs money' : 'can cost money');
      assert.equal(readLines(urlLog).length, before, 'opening the dialog does not open a browser');
      await click('#confirm-ok');
      await waitFor(() => readLines(urlLog).length > before, 'the browser opening request');
      assert.equal(readLines(urlLog)[before], url);
    };
    try {
      hrm('add', cx, '--harness', 'codex', '--no-login');
      hrm('add', cl, '--no-login');
      const cxHome = JSON.parse(hrm('show', cx, '--json')).home;
      const clHome = JSON.parse(hrm('show', cl, '--json')).home;
      write(path.join(cxHome, 'auth.json'), JSON.stringify({ auth_mode: 'chatgpt', tokens: { id_token: `${b64({ alg: 'none' })}.${b64({ email: 'codex-reset@example.org', 'https://api.openai.com/auth': { chatgpt_plan_type: 'pro' } })}.sig` } }));
      write(path.join(clHome, '.credentials.json'), JSON.stringify({ claudeAiOauth: { accessToken: 'fixture', subscriptionType: 'max' } }));
      const cxLog = path.join(cxHome, 'sessions', 'rollout-2026-11-23T10-00-00-credits.jsonl');
      write(cxLog, codexReading(observed, 1, '13954.3588950000'));
      const clDoc = (at, validUntil, enabled, used = 12) => JSON.stringify({
        oauthAccount: { accountUuid: uuid, emailAddress: 'claude-reset@example.org', organizationName: 'Fixture Workspace' },
        cachedUsageUtilization: { accountUuid: uuid, fetchedAtMs: at, utilization: {
          seven_day: { utilization: used, resets_at: new Date(nextWeek).toISOString() },
          extra_usage: { is_enabled: enabled, used_credits: 42, monthly_limit: 500 },
        } },
        unusedLimitResetStatusCache: { accountUuid: uuid, checkedAt: at, validUntil, holdsUnusedReset: true },
      });
      const clFile = path.join(clHome, '.claude.json');
      const stale = observed - 86400e3;
      write(clFile, clDoc(stale, stale + 3600e3, false, 100));
      hrm('quota', cx);
      await nav('#home');
      await redraw();
      await hasText(clLane, 'Used up');
      await click(clLane);
      await hasText(why, `About ${cl}.`);
      assert.equal(await page.locator(`${why} [data-testid=quota-chip], ${why} [data-testid=reset-hint]`).count(), 0);

      await nav(`#account?name=${cl}`);
      await hasText(card, 'Stale');
      await hasText(card, 'Off');
      await hasText(card, 'Unused reset reported');
      assert.ok(!(await text(card)).includes('Check reset coverage in Claude'));
      await page.locator(card).screenshot({ path: path.join(shots, 'resets-stale-limits.png') });

      write(clFile, clDoc(observed, observed + 3600e3, true));
      await nav('#home');
      await click('[data-act=refresh-now]');
      await click('[data-testid=use-pick]');
      await click('.menu [data-testid=use-codex]');
      // the panel says an account's credits and saved resets once it is picked; a roster row stays one height
      await click(clLane);
      await hasText(why, 'Usage credits on');
      await hasText(why, 'Unused reset');
      assert.equal(await page.locator(`${why} [data-testid=reset-hint]`).count(), 0);
      await click(cxLane);
      await hasText(`${why} [data-testid=quota-chip]`, 'Credits 13,954');
      await hasText('[data-testid=use-next] [data-testid=quota-chip]', 'Credits 13,954');
      assert.equal(await page.locator(`${why} [data-testid=reset-hint]`).count(), 0);
      assert.equal(await page.locator(clLane).evaluate((row) => row.getBoundingClientRect().height), await page.locator('[data-testid=roster] .td-unit').first().evaluate((row) => row.getBoundingClientRect().height), 'the row of an account with credits is as high as any');
      await shot('resets-overview-chip');

      await nav(`#account?name=${cx}`);
      await hasText(card, 'Banked resets');
      await hasText(card, 'Not reported');
      await hasText(card, 'Grant expiry');
      await hasText(card, 'Unknown');
      await hasText(card, '13,954.36 credits');
      await hasText(card, 'Codex rollout');
      await page.locator(card).screenshot({ path: path.join(shots, 'resets-codex-limits.png') });

      const termBefore = readLines(termLog).length;
      await click('[data-testid=quota-terminal]');
      await waitFor(() => readLines(termLog).length > termBefore, 'the account terminal opening request');
      assert.deepEqual(readLines(termLog)[termBefore].args, ['run', cx]);
      await hasText(waiting, 'Enter /usage in Codex. Waiting for a newer reading.');
      await openUsage('usage', cx, 'https://chatgpt.com/settings/usage');
      const beforeCancel = readLines(urlLog).length;
      await click('[data-testid=quota-paid-reset]');
      await page.getByRole('button', { name: 'Cancel', exact: true }).click();
      assert.equal(readLines(urlLog).length, beforeCancel);
      await openUsage('paid-reset', cx, 'https://chatgpt.com/settings/usage');
      await openUsage('credits', cx, 'https://chatgpt.com/settings/usage');
      await hasText(waiting, 'Waiting for a newer reading.');
      assert.ok(await page.locator(waiting).isVisible());
      assert.ok((await text(card)).includes('13,954.36 credits'), 'a handoff does not change the observation');
      await sleep(20);
      fs.appendFileSync(cxLog, codexReading(Date.now(), 100, '14000'));
      await click('[data-act=refresh-now]');
      await hasText(card, '14,000 credits');
      await hasText(card, 'Check reset options in Codex');
      assert.ok(!(await page.locator(waiting).isVisible()), 'a newer reading ends the wait');

      await nav(`#account?name=${cl}`);
      await hasText(card, 'Saved resets');
      await hasText(card, 'Unused reset reported');
      await hasText(card, 'Claude reset cache');
      await hasText(card, 'Claude usage cache');
      await hasText(card, 'Prepaid balance');
      assert.match(await page.locator('[data-testid=quota-details] dd').nth(2).innerText(), /^On\n/);
      await page.locator(card).screenshot({ path: path.join(shots, 'resets-claude-limits.png') });
      await openUsage('usage', cl, 'https://claude.ai/settings/usage');
      await openUsage('credits', cl, 'https://claude.ai/settings/usage');
      assert.equal(await page.getByTestId('quota-paid-reset').count(), 0);

      await sleep(20);
      write(clFile, clDoc(Date.now(), Date.now() + 3600e3, false, 100));
      await click('[data-act=refresh-now]');
      await hasText(card, 'Off');
      await hasText(card, 'Check reset coverage in Claude');
      assert.ok(!(await page.locator(waiting).isVisible()), 'a newer Claude reading ends the wait');

      await nav('#home');
      await redraw();
      for (const [lane, hint] of [[cxLane, 'Check reset options in Codex'], [clLane, 'Check reset coverage in Claude']]) {
        await click(lane);
        await hasText(`${why} [data-testid=reset-hint]`, hint);
        assert.ok(await page.getByTestId('start-best').isDisabled(), 'credits and saved resets do not extend included runway');
      }
      await page.keyboard.press('Escape');
    } finally {
      for (const name of [cl, cx]) try { hrm('remove', name, '--delete-home'); } catch {}
    }
  });

  // last of the session tests: the copy it makes is a session of the other account, which the lists above do not expect
  await test('resume as another account: ⋯ lists the other accounts of the tool, and a copy opens in the one chosen as a fork', async () => {
    await nav('#session?profile=claude-main&id=s-main-1');
    await hasText('[data-testid=session-title]', 'Longhorn backup target');
    await click('[data-testid=session-menu]');
    const items = await waitFor(() => exec("const b = [...document.querySelectorAll('.menu [data-testid^=resume-as-]')]; return b.length ? b.map((x) => [x.dataset.testid.slice(10), x.textContent.trim()]) : null"), 'Resume as items');
    const names = items.map((x) => x[0]);
    assert.ok(!names.includes('claude-main'), 'not the account it is in');
    const same = items.filter((x) => x[1].startsWith('Resume as ')), cross = items.filter((x) => !x[1].startsWith('Resume as '));
    assert.ok(same.every((x) => !x[0].startsWith('codex') && !x[0].startsWith('agy')), 'Resume as: only accounts of its tool: ' + names);
    assert.ok(cross.length && cross.every((x) => / as /.test(x[1]) && !x[1].startsWith('Claude Code as ')), 'then the other tools, which a Claude Code session can be handed to: ' + JSON.stringify(cross));
    assert.deepEqual(items.slice(0, same.length), same, 'its own tool first');
    await shot('08b-session-resume-as');
    const to = names[0];
    await click(`[data-testid=resume-as-${to}]`);
    const copy = path.join(home, '.claude-' + to, 'projects', repo.replace(/[^A-Za-z0-9]/g, '-'), 's-main-1.jsonl');
    await waitFor(() => readLines(termLog).some((t) => t.cwd === repo && t.args.join(' ') === `run ${to} -- --resume ${copy} --fork-session`), 'resumed as ' + to);
    assert.equal(fs.readFileSync(copy, 'utf8'), fs.readFileSync(path.join(home, '.claude', 'projects', 'p', 's-main-1.jsonl'), 'utf8'), 'the copy is the transcript, the original kept');
  });

  await test('resume in VS Code: offered beside Resume wherever a session or a folder starts, with its own account or another of its tool, and only while VS Code is here', async () => {
    const code = path.join(bin, 'code.cmd'), ext = path.join(home, '.vscode', 'extensions', 'extensions.json'), opened = () => readLines(termLog).filter((l) => l.vscode), n = opened().length;
    const menu = () => exec("return [...document.querySelectorAll('.menu [data-testid]')].map((b) => b.dataset.testid)");
    try {
      write(code, '@exit /b 0');
      write(ext, JSON.stringify([{ identifier: { id: 'anthropic.claude-code' } }]));
      await nav('#home');
      await nav('#session?profile=claude-main&id=s-main-1');
      await hasText('[data-testid=session-title]', 'Longhorn backup target');
      await click('[data-testid=resume-as]');
      await $('[data-testid=code-as-work-max]');
      assert.ok(!(await menu()).includes('resume-code'), 'its own account is logged out, so not with that one');
      assert.ok(!(await menu()).some((x) => x.startsWith('code-as-codex')), 'the same tool only');
      await shot('08c-session-resume-vscode');
      await click('[data-testid=code-as-work-max]');
      await waitFor(async () => opened().length === n + 1, 'opened as work-max');
      const o = opened().at(-1);
      assert.deepEqual([o.vscode.replace(/\\/g, '/').toLowerCase(), path.basename(o.env.CLAUDE_CONFIG_DIR), o.link], [repo.replace(/\\/g, '/').toLowerCase(), '.claude-work-max', 'vscode://anthropic.claude-code/open?session=s-main-1'], 'the folder, the account and the session');
      assert.ok(fs.existsSync(path.join(home, '.claude-work-max', 'projects', repo.replace(/[^A-Za-z0-9]/g, '-'), 's-main-1.jsonl')), 'the copy is where the extension looks');
      // the copy's own page: beside Resume, and behind the ⋯
      await nav('#session?profile=work-max&id=s-main-1');
      await waitFor(() => exec("return !!document.querySelector('[data-act=terminal-menu][data-profile=work-max]')"), 'its page');
      await click('[data-act=terminal-menu]');
      await click('[data-testid=resume-code]');
      await waitFor(async () => opened().length === n + 2, 'resumed with its own account');
      assert.equal(opened().at(-1).link, 'vscode://anthropic.claude-code/open?session=s-main-1');
      await click('[data-testid=session-menu]');
      await $('.menu [data-testid=resume-code]');
      await page.keyboard.press('Escape');
      // a folder: the start dialog of an account
      await exec("const b = document.createElement('button'); b.id = 'tst'; b.dataset.act = 'project-new'; b.dataset.dir = arguments[0]; b.dataset.name = 'repo'; b.dataset.profile = 'work-max'; document.body.append(b); b.click(); b.remove()", [repo]);
      await $('[data-testid=np-code]');
      await shot('08d-new-session-vscode');
      await click('[data-testid=np-code]');
      await waitFor(async () => opened().length === n + 3, 'the folder opened');
      assert.equal(opened().at(-1).link, null, 'a folder alone has no session to open');
      // a window in the way is said, and asked again once it is closed
      await exec("window.__asked = []; import('./vscode.js').then((m) => m.vsResume(async (closed) => { window.__asked.push(closed); return { state: closed ? 'opened' : 'already_open', folder: 'C:/x/repo', with: { claude: 'claude-main' } }; })); return true");
      await hasText('[data-testid=vs-warn]', 'repo is already open in VS Code');
      await click('[data-testid=vs-again]');
      await waitFor(async () => JSON.stringify(await exec('return window.__asked')) === '[false,true]', 'asked again as closed');
    } finally { fs.rmSync(code, { force: true }); fs.rmSync(ext, { force: true }); await nav('#home'); }
  });

  await test('account sync: another computer shares the accounts its owner picked; here they are offered, brought by choice, then logged in to one by one; the owner picks what this computer shares', async () => {
    // the second computer: its own data and account list, the same sync folder; it shares one of its two accounts
    const folder = path.join(sb, 'acct-sync'), data4 = path.join(sb, 'data4'), home4 = path.join(sb, 'home4');
    for (const d of [folder, home4]) fs.mkdirSync(d, { recursive: true });
    write(path.join(data4, 'settings.json'), JSON.stringify({ theme: 'light', device_name: 'NOTEBOOK' }));
    // (a credential store of its own, as another computer has: a key it keeps cannot show up here by sharing the store)
    const env4 = { ...env, HRM_HOME: data4, HRM_PROFILES_HOME: home4, HRM_CRED_PREFIX: `${prefix}-nb`, HRM_AGY_CRED: `${prefix}-nb-agylive` };
    const hrm4 = (...args) => execFileSync(path.join(appDir, 'hrm.exe'), args, { env: env4, encoding: 'utf8' });
    const was = await exec("return import('./core.js').then((c) => c.call('state')).then((s) => ({ mode: s.settings.sync_mode, folder: s.settings.sync_folder }))");
    hrm4('computers', 'set', '--mode', 'folder', '--folder', folder);
    // the folder is new, so it is encrypted: this computer gets the notebook's recovery key, as its owner types it
    await exec("return window.__TAURI__.core.invoke('call', { op: 'ring_key_enter', args: { key: arguments[0] } })", [hrm4('ring', 'show').trim()]);
    hrm4('add', 'notebook-work', '--no-login');
    hrm4('add', 'notebook-solo', '--no-login');
    hrm4('computers', 'accounts', 'choose', 'notebook-work');
    // and one MCP server, whose secret stays behind (key sync is off here)
    hrm4('mcp', 'add', 'notebook-fs', '--command', 'npx', '--env', 'FS_TOKEN=secret-1', '--args', 'server-fs');
    hrm4('computers', 'accounts', 'share-item', 'mcp', 'notebook-fs', 'on');
    hrm4('computers', 'now');
    try {
      await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_set', args: { sync_mode: 'folder', sync_folder: arguments[0] } })", [folder]);
      await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_now', args: {} })").catch(() => null);
      await nav('#home');
      await nav('#accounts');
      // the offer: only what the notebook's owner picked, nothing created on arrival
      await waitFor(async () => { await exec("return import('./core.js').then((c) => c.changed())"); return !!(await page.$('[data-testid=offered-banner]')); }, 'the offer over the roster', 30000);
      assert.ok(!(await page.$('[data-testid=row-notebook-work]')), 'nothing is made before it is brought');
      await click('[data-testid=bring-open]');
      await $('[data-testid=bring-notebook-work]');
      assert.ok(!(await page.$('[data-testid=bring-notebook-solo]')), 'an account its owner keeps to itself is not offered');
      // the shared MCP server is offered beside it, its key left behind
      await hasText('[data-testid=bring-mcp-notebook-fs]', 'keys stay empty here');
      // what it runs is said, and a server that runs a command is ticked by the owner, not beforehand
      await hasText('[data-testid=bring-mcp-notebook-fs]', 'Runs npx server-fs');
      assert.equal(await exec("return document.querySelector('[data-testid=bring-mcp-notebook-fs] input').checked"), false, 'a command is never ticked beforehand');
      await click('[data-testid=bring-mcp-notebook-fs] input');
      await shot('account-sync-bring');
      await click('[data-testid=bring-ok]');
      // Log in to each: the brought account, not logged in here
      await $('[data-testid=login-queue] [data-testid=queue-login-notebook-work]');
      await hasText('#dialog-root', 'notebook-fs: fill in its keys');
      const mcp = await exec("return import('./core.js').then((c) => c.call('items')).then((i) => i.mcp.find((m) => m.name === 'notebook-fs'))");
      assert.ok(mcp && !JSON.stringify(mcp).includes('secret-1'), 'the server came here, its secret did not');
      await shot('account-sync-queue');
      await click('[data-testid=queue-done]');
      await $('[data-testid=row-notebook-work]');
      await hasText('[data-testid=from-notebook-work]', 'NOTEBOOK');
      // its address changed there: both are shown, and it comes only after a second yes
      const reg4 = path.join(data4, 'profiles.json'), doc4 = JSON.parse(fs.readFileSync(reg4, 'utf8'));
      doc4.profiles.find((p) => p.name === 'notebook-work').base_url = 'https://other.example.net';
      write(reg4, JSON.stringify(doc4));
      hrm4('computers', 'now');
      await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_now', args: {} })").catch(() => null);
      await waitFor(async () => { await exec("return import('./core.js').then((c) => c.changed())"); return !!(await page.$('[data-testid=bring-open]')); }, 'the changed account is offered', 30000);
      await click('[data-testid=bring-open]');
      await hasText('[data-testid=bring-address-notebook-work]', 'https://other.example.net');
      await click('[data-testid=bring-notebook-work] input');
      await click('[data-testid=bring-ok]');
      await hasText('#dialog-root', 'Send its key to a new address?');
      const urlHere = () => (JSON.parse(fs.readFileSync(path.join(data, 'profiles.json'), 'utf8')).profiles.find((p) => p.name === 'notebook-work') || {}).base_url;
      assert.equal(urlHere(), undefined, 'nothing changes before the second yes');
      await click('#confirm-ok');
      await waitFor(() => urlHere() === 'https://other.example.net', 'the address the owner agreed to');
      await click('[data-testid=queue-done]');
      // this computer has not chosen what it shares: the owner picks, and the row says it is shared
      await click('[data-testid=share-choose-open]');
      await $('[data-testid=share-list]');
      await exec("for (const b of document.querySelectorAll('[data-testid=share-list] input')) b.checked = b.value === 'claude-main'");
      await click('[data-testid=share-ok]');
      await $('[data-testid=shared-claude-main]');
      assert.ok(!(await page.$('[data-testid=share-banner]')), 'the choice is asked once');
      await shot('account-sync-shared');
    } finally {
      await exec("return window.__TAURI__.core.invoke('call', { op: 'computers_set', args: { sync_mode: arguments[0], sync_folder: arguments[1] } })", [was.mode || 'off', was.folder || '']).catch(() => null);
      await nav('#home');
    }
  });

  await test('switch at a limit: off until its switch in Settings is turned on; then a session that stops at its account\'s limit is answered in the window', async () => {
    const saved = () => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8'));
    // an account of its own, in a folder of its own: whatever the other accounts hold, the window says what happened
    hrm('add', 'limit-acct', '--no-login');
    const cwd = path.join(sb, 'limit-app');
    fs.mkdirSync(cwd, { recursive: true });
    try {
      await nav('#settings?tab=sessions');
      await $('[data-testid=st-switch]');
      assert.equal(await exec("return document.querySelector('[data-testid=st-switch]').checked"), false, 'off by default');
      await hasText('[data-key=setting-switch]', 'Resume a session under the next account when its own runs out.');
      assert.ok((await exec("return document.getElementById('tip-switch').textContent")).includes("You are responsible for using your own accounts within each provider's terms."), 'the terms line');
      await click('[data-testid=st-switch]');
      await waitFor(() => saved().switch_at_limit === true, 'saved');
      // Claude Code's record of a turn refused at the plan's limit, written while hrm run is open
      const ts = new Date(Date.now() + 3000).toISOString();
      const log = { file: `projects/${cwd.replace(/[^A-Za-z0-9]/g, '-')}/limit-1.jsonl`, lines: [
        { type: 'user', sessionId: 'limit-1', cwd, timestamp: ts, message: { role: 'user', content: 'Go on' } },
        { type: 'assistant', sessionId: 'limit-1', cwd, timestamp: ts, isApiErrorMessage: true, error: 'rate_limit', apiError: 'usage_limit_reached',
          quotaLimits: { status: 'rejected', resetsAt: Math.floor(Date.now() / 1000) + 7200 }, message: { model: '<synthetic>', role: 'assistant', content: [{ type: 'text', text: "You've hit your limit" }] } }] };
      const run = spawn(path.join(appDir, 'hrm.exe'), ['run', 'limit-acct'], { cwd, stdio: 'ignore',
        env: { ...env, FAKE_HOOK: JSON.stringify({ hook_event_name: 'UserPromptSubmit', session_id: 'limit-1', cwd }), FAKE_LOG: JSON.stringify(log), FAKE_HOLD_MS: '8000', HRM_SWITCH_POLL_MS: '200' } });
      try { await hasText('#toast', 'limit-acct reached its limit'); await hasText('#toast', 'ession limit-1 '); }
      finally { run.kill(); }
    } finally {
      hrm('settings', 'switch_at_limit', 'false');
      hrm('remove', 'limit-acct', '--delete-home');
    }
  });

  await test('layout: no dialog, page or pane the run drew was wider than its frame', async () => {
    // a long path with no spaces, as Apps' "Remove this copy?" shows one, which no other test draws
    await exec("import('./core.js').then((c) => c.confirmDialog('Remove this copy?', 'The copy at <span class=\"mono\">' + 'C:\\\\Users\\\\someone\\\\AppData\\\\Roaming\\\\npm\\\\node_modules'.repeat(3) + '</span> is removed.', 'Remove'))");
    await $('.modal-card[aria-label]');
    await sleep(300);
    await exec("document.querySelector('[data-act=dialog-close]').click()");
    await sleep(500);
    console.log('     dialogs checked: ' + [...dialogs].sort().join(' | '));
    assert.deepEqual(wide, [], 'these scrolled sideways:\n' + wide.join('\n'));
  });

  await test('dialogs: every dialog the run drew has the Daybook form, and Esc closes one and returns the focus to what opened it', async () => {
    assert.deepEqual(dlgForm, [], 'dialogs off the Daybook form:\n' + dlgForm.join('\n'));
    // from a button of the page, from an item of a menu, and from the palette: Esc closes, and the focus is back on the opener
    await nav('#accounts');
    await $('[data-testid=add-account]');
    const back = async (what, expect) => {
      await $('.modal-card');
      assert.ok(await exec("return document.querySelector('.modal-card').contains(document.activeElement)"), what + ': the focus is inside the dialog');
      // Tab stays inside: after more Tabs than it has controls, the focus has not left it
      const n = await exec("return document.querySelectorAll('.modal-card button, .modal-card input, .modal-card select, .modal-card textarea, .modal-card a[href]').length");
      for (let i = 0; i <= Math.min(n, 12); i++) await page.keyboard.press('Tab');
      assert.ok(await exec("return document.querySelector('.modal-card').contains(document.activeElement) && document.querySelector('.frame').inert"), what + ': Tab stays inside it, and the page behind is inert');
      await page.keyboard.press('Escape');
      await waitFor(async () => !(await exec("return !!document.querySelector('.modal-card')")), what + ': Esc closes it');
      assert.equal(await exec('return document.activeElement.dataset.testid || document.activeElement.id'), expect, what + ': the focus is back on what opened it');
    };
    await page.focus('[data-testid=add-account]');
    await page.keyboard.press('Enter');
    await back('Add account', 'add-account');
    const row = await exec("return document.querySelector('[data-testid^=menu-]').dataset.testid");
    await page.focus(`[data-testid=${row}]`);
    await page.keyboard.press('Enter');
    await click('[data-testid=am-folder]');
    await back('Start in a folder, from a row\'s menu', row);
    await page.focus('#find');
    await page.keyboard.press('Control+k');
    await back('The command palette', 'find');
  });

  exitCode =results.some((r) => r[1] !== 'ok') ? 1 : 0;
} catch (e) {
  console.error(e);
} finally {
  if (browser) await browser.close().catch(() => {});
  app.kill();
  codeload.close();
  try { execFileSync('reg', ['delete', `HKCU\\Software\\HarnessManagerTest-${process.pid}`, '/f'], { stdio: 'ignore' }); } catch {}
  try { execFileSync(path.join(appDir, 'hrm.exe'), ['router', 'stop'], { env }); } catch {}
  // remove test credentials
  try { execFileSync('pwsh', ['-NoProfile', '-Command', `cmdkey /list | Select-String 'target=(${prefix}[^ ]*)' | % { cmdkey /delete:$($_.Matches[0].Groups[1].Value) } | Out-Null`]); } catch {}
  // the sandbox (fake tools, databases, logs) goes too; retries cover the app releasing its files
  try { fs.rmSync(sb, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch {}
  const ok = results.filter((r) => r[1] === 'ok').length;
  console.log(`\n${ok} passed, ${results.length - ok} failed; screenshots in ${shots}`);
  process.exit(exitCode);
}
