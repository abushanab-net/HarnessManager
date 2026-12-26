// Resume here: a session from another computer, read here and continued here as a fork in this computer's
// clone of its repository. The dialog says what comes across and what does not; the core does the rest.
// Resume as: one of this computer's sessions continued with another account of the same tool, or handed to Claude Code
// or Codex (the other tool reads the conversation from a file and carries on).

import { S, call, toast, notice, attempt, changed, acctName, openDialog, closeDialog, dlgHead, action, pickFolder, openMenu } from './core.js';
import { esc, when, icon } from './lib.js';
import { vsCan, vsResume } from './vscode.js';

const TOOL = { claude: 'Claude Code', codex: 'Codex', opencode: 'OpenCode', agy: 'Antigravity', pi: 'Pi', omp: 'Oh My Pi', copilot: 'GitHub Copilot', dsh: 'DeepSeek Harness', grok: 'Grok' };

/** The Resume-here dialog for a session row from another computer (`s`: the row as `sessions` returned it). */
async function resumeHereDialog(s) {
  const from = s.device_name || 'the other computer';
  // this computer's clone of the repository: the project's root, as the Projects list knows it
  const projects = await call('projects', {}).catch(() => []);
  const root = ((projects || []).find((p) => p.key === s.project_key) || {}).root || '';
  // another folder can be chosen (a worktree, another clone); with no clone known here one must be
  let dir = root;
  openDialog(`${dlgHead(s.title || 'Untitled session')}
    <div class="dlg-text a-dlg" data-testid="resume-here-dialog">
      <div class="a-sub">${esc(s.project_name || s.project_key || 'no project')}, ${esc(acctName(s.profile))}, ${esc(TOOL[s.harness] || s.harness)}</div>
      <dl class="a-dfacts"><dt>Last ran on</dt><dd>${icon('laptop', true)}<b>${esc(from)}</b><span class="muted">${esc(when(s.last_active_at))}</span></dd><dt>Opens in</dt><dd><span class="mono" id="rh-dir" data-testid="resume-here-root">${esc(root || 'not cloned here: choose a folder')}</span><button class="btn sm" id="rh-pick" data-testid="resume-here-pick">Change…</button></dd></dl>
      <span>Opens as a new session that continues from the ${esc(from)} transcript; the ${esc(from)} copy stays as it is.</span>
      <span class="a-hint">Only the conversation comes across: files changed since, attachments and running shells do not. Pull the branch first.</span>
    </div>
    <div class="modal-foot"><span class="acts"><button class="btn" data-act="dialog-close">Cancel</button>${vsCan(s.profile) ? `<button class="btn" id="rh-code" data-testid="resume-here-code" ${root ? '' : 'disabled'}>${icon('vscode', true)}Resume in VS Code</button>` : ''}<button class="btn primary" id="rh-ok" data-testid="resume-here-ok" ${root ? '' : 'disabled'}>${icon('play', true)}Resume here</button></span></div>`, { label: 'Resume here' });
  document.getElementById('rh-pick').onclick = async () => {
    const p = await pickFolder();
    if (!p) return;
    dir = p;
    document.getElementById('rh-dir').textContent = p;
    document.getElementById('rh-ok').disabled = false;
    if (code) code.disabled = false;
  };
  const code = document.getElementById('rh-code');
  // the clone the index knows is the core's to find; a folder chosen here goes with the call
  const go = (more) => call('session_resume_here', { device: s.device, harness: s.harness, profile: s.profile, id: s.id, ...(dir !== root ? { cwd: dir } : {}), ...more });
  if (code) code.onclick = () => vsResume((closed) => go({ code: true, closed }));
  document.getElementById('rh-ok').onclick = async () => {
    const r = await attempt(() => go({}));
    if (!r) return;
    closeDialog();
    toast(r.note || 'Resumed in a new terminal');
    changed();
  };
}

// the row's button and the session page's carry the row as JSON
action('resume-here', (el) => resumeHereDialog(JSON.parse(el.dataset.s)));

/** The JSON a Resume-here button carries: what the dialog shows and what the op needs. */
export const resumeData = (s) => esc(JSON.stringify({ device: s.device, device_name: s.device_name, harness: s.harness, profile: s.profile, id: s.id, title: s.title, project_key: s.project_key, project_name: s.project_name, last_active_at: s.last_active_at }));

/** The short form of why a session cannot be resumed here ("not cloned here", "running on LAPTOP"). */
export const reasonShort = (r) => String(r || '').split(':')[0];

/** Resume here is offered: resumable as it is, or once a folder is chosen in the dialog. */
export const canResume = (r) => r === true || reasonShort(r) === 'not cloned here';

// ---------- resume with another account ----------
// One of this computer's sessions continued with another account of the same tool (when the first is out of room,
// say): the core copies the transcript into that account's folder and opens it there; the original stays as it is.

/** Tools whose sessions can be copied into another account (the core's `resumes_elsewhere`). */
const RESUMES_AS = ['claude', 'codex', 'opencode', 'pi', 'omp', 'copilot', 'grok'];

/** Tools a session of another tool can be handed to (the core's `transcripts::HANDOFF_TO`). */
const HANDOFF_TO = ['claude', 'codex', 'copilot', 'opencode', 'agy', 'pi', 'omp', 'grok'];

/** The other accounts of a session's tool, most room first, then the accounts of the tools it can be handed to:
 * `[{p, left, cross}]` (`left`: % of the tightest limit, or null; `cross`: another tool's). */
export function resumeAsTargets(profile, harness) {
  if (!RESUMES_AS.includes(harness)) return [];
  const left = (p) => { const ts = (p.quota && p.quota.tiers) || []; return ts.length ? Math.max(0, Math.round(100 - Math.max(...ts.map((t) => t.used || 0)))) : null; };
  const of = (keep) => ((S.state && S.state.profiles) || []).filter(keep).map((p) => ({ p, left: left(p), cross: p.harness !== harness })).sort((a, b) => (b.left ?? -1) - (a.left ?? -1));
  return [...of((p) => p.harness === harness && p.name !== profile), ...of((p) => p.harness !== harness && HANDOFF_TO.includes(p.harness))];
}

async function resumeAs(d, to, code = false) {
  const go = (cwd, closed = false) => call('session_resume_as', { profile: d.profile, id: d.id, as: to.name, ...(cwd ? { cwd } : {}), ...(code ? { code, closed } : {}) });
  let dir, r;
  if (code) toast('Opening the session in VS Code…');
  try { r = await go(); } catch (e) {
    const msg = String(e).replace(/^Error: /, '');
    // the session's folder is gone: another one is chosen, then it is tried again
    if (!/choose a folder/.test(msg)) return notice(msg);
    dir = await pickFolder();
    if (!dir || !(r = await attempt(() => go(dir)))) return;
  }
  if (code) return vsResume((closed) => go(dir, closed), r);
  toast(`${to.harness === d.harness ? 'Resumed' : 'Continued in ' + (TOOL[to.harness] || to.harness)} as ${to.label || to.name} in a new terminal`);
  changed();
}

/** Resume in VS Code, with the session's own account; no item when that cannot be (`d`: profile, id, cwd). */
export const codeItems = (d) => (vsCan(d.profile) ? [{ html: `${icon('vscode', true)} Resume in VS Code`, testid: 'resume-code', run: () => vsResume((closed) => call('resume', { profile: d.profile, id: d.id, cwd: d.cwd, code: true, closed })) }] : []);

/** The ⋯ menu's items for a session of this computer (`d`: profile, id, harness): one per other account of its tool,
 * then, under their own heads, the accounts of the other tools it can be handed to, and those of its tool in VS Code. */
export const resumeAsItems = (d) => { const all = resumeAsTargets(d.profile, d.harness), code = all.filter((t) => !t.cross && vsCan(t.p.name)); return [...all.flatMap(({ p, left, cross }, i, all) => [
  ...(cross && !(all[i - 1] || {}).cross ? [{ head: 'Continue in another tool' }] : []),
  { html: `${cross ? `${esc(TOOL[p.harness] || p.harness)} as` : 'Resume as'} ${esc(p.label || p.name)}${left != null ? ` <span class="muted">· ${left}% left</span>` : ''}${p.identity && p.identity.needs_login ? ' <span class="muted">· login expired</span>' : ''}`,
    testid: `resume-as-${p.name}`,
    run: () => resumeAs(d, p) },
]), ...(code.length ? [{ head: 'With another account in VS Code' }, ...code.map(({ p, left }) => ({ html: `${icon('vscode', true)} Resume as ${esc(p.label || p.name)}${left != null ? ` <span class="muted">· ${left}% left</span>` : ''}`, testid: `code-as-${p.name}`, run: () => resumeAs(d, p, true) }))] : [])]; };

action('resume-as-menu', (el) => { const as = resumeAsItems(el.dataset); openMenu(el, [...codeItems(el.dataset), ...(as.length ? [{ head: 'Resume with another account' }, ...as] : [])]); });

/** A row's Resume, with ▾ beside it for VS Code, another account or tool when there is one (`s`: a session of this computer). */
export const resumeSplit = (s, label = 'Resume', cls = '') => {
  const go = `<button class="btn sm ${cls}" data-act="resume" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}" data-cwd="${esc(s.cwd)}">${icon('play', true)}${label}</button>`;
  return resumeAsTargets(s.profile, s.harness).length || vsCan(s.profile) ? `<span class="a-split">${go}<button class="btn sm ${cls}" data-act="resume-as-menu" data-profile="${esc(s.profile)}" data-id="${esc(s.id)}" data-cwd="${esc(s.cwd)}" data-harness="${esc(s.harness)}" aria-label="More ways to resume" title="${vsCan(s.profile) ? 'Resume in VS Code, or with another account or tool' : 'Resume with another account or tool'}" aria-haspopup="menu" data-testid="resume-as-${esc(s.id)}">${icon('chev', true)}</button></span>` : go;
};
