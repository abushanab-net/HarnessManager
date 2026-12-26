// System prompts, as the reference draws them: a tab per tool, the saved versions on the left ("The file now" first),
// the editor or the live file on the right. Whether a prompt is in the file is read from the text itself: an enabled
// prompt whose text differs from the file says so, with the write as the next action, and the finding leads the head.

import { S, call, view, toast, attempt, mutate, changed, confirmDialog, action, render, shownTools, patch } from './core.js';
import { esc, toolIcon, icon } from './lib.js';
import { badge, shareItem } from './mcp.js';
import { libHead, plural } from './parts.js';

const FILE = { claude: 'CLAUDE.md', codex: 'AGENTS.md', opencode: 'AGENTS.md', agy: 'AGENTS.md', pi: 'AGENTS.md', omp: 'AGENTS.md', copilot: 'copilot-instructions.md', grok: 'AGENTS.md' };
let promptTool = 'claude', promptSel = null;
const drafts = {}; // what is typed into the title and body, by prompt id, so a redraw keeps it
const first = (b) => (b || '').split('\n').map((l) => l.replace(/^#+\s*/, '').trim()).find(Boolean) || 'Empty';

view('prompts', async (sheet) => {
  sheet.className = 'sheet';
  const d = await call('items');
  const hs = shownTools(S.state || await call('state')).filter((h) => h.caps.prompts);
  if (!hs.length) return patch(sheet, `<div class="page-body b-page">${libHead('prompts', 'No tool is shown; Apps chooses which tools to show.', '<button class="btn tonal" data-act="go-apps">Choose tools</button>')}</div>`);
  if (!hs.some((h) => h.id === promptTool)) promptTool = hs[0].id;
  const t = hs.find((h) => h.id === promptTool), file = FILE[t.id] || 'its prompt file';
  const list = d.prompts.filter((p) => p.harness === promptTool);
  const live = await call('prompt_live', { harness: promptTool }).catch(() => null);
  const sel = list.find((p) => p.id === promptSel) || null, draft = sel ? (drafts[sel.id] || sel) : null;
  const on = list.find((p) => p.enabled), inFile = (p) => !!(live && p.enabled && p.body === live.own);
  // the status: the enabled prompt that is not what the file holds comes first; else which file the tool reads
  const status = `${on && live && !inFile(on) ? `${esc(on.title)} is enabled, but ${file} holds other text` : live ? `${file} is the file ${esc(t.label)} reads` : `${esc(t.label)} has no prompt file yet`}; ${plural(list.length, 'saved version')}.`;
  const state = (p) => (inFile(p) ? badge('In the file', 'good') : p.enabled ? badge('Enabled, differs from the file', 'warn', 'Saved here with other text than the file holds; write it to apply') : '');
  const where = `<div class="b-where"><span class="muted">${live ? `Every ${esc(t.label)} account follows this file` : `No profile of ${esc(t.label)} yet`}</span><span class="pathv mono trunc" title="${esc(live ? live.path : '')}">${esc(live ? live.path : 'no file')}</span></div>`;
  // one panel: the tools and the hrm block on its first line, then the saved versions at the left ("The file now"
  // first) and the editor, or the live file, at the right
  patch(sheet, `<div class="page-body b-page" data-b-page="prompts">${libHead('prompts', status, `<button class="btn tonal" data-act="prompt-new" data-testid="prompt-new">${icon('plus')}New prompt</button>`)}
    <section class="panel-card b-prompts" aria-label="System prompts">
      <div class="b-one"><nav class="seg" aria-label="Prompt tool" data-testid="prompt-tabs">${hs.map((h) => `<button type="button" class="${h.id === promptTool ? 'on' : ''}" data-act="prompt-tool" data-v="${h.id}" title="${esc(h.label)} reads ${FILE[h.id] || 'its prompt file'}" aria-current="${h.id === promptTool ? 'page' : 'false'}">${toolIcon(h.id, 16)}<span class="hide-n">${esc(h.label)}</span></button>`).join('')}</nav><span class="grow"></span>
        ${live ? `<label class="chk" title="Adds a short block, between Harness Manager's own marks, to the end of every account's prompt file, for every tool: how to read hrm list, and to use another account only when you allow it. Off takes the block out. Nothing else in a file changes. Your own text is not changed."><input type="checkbox" data-act="set-now" data-key="agent_hint" ${live.hint ? 'checked' : ''} data-testid="agent-hint"> Tell agents how to use hrm, in every account's prompt file</label>` : ''}</div>
      <div class="b-prompt-grid"><div class="b-prompt-list" role="group" aria-label="Saved prompt versions">
        <button class="b-prompt-choice ${!sel ? 'active' : ''}" aria-pressed="${!sel}" data-act="prompt-sel" data-id="" data-key="live"><b>The file now</b><span class="muted">${esc(live ? first(live.body) : 'not there yet')}</span>${live ? badge('Live', 'good', 'The text in the file of the tool now', 'check') : badge('No file')}</button>
        ${list.map((p) => `<button class="b-prompt-choice ${sel && sel.id === p.id ? 'active' : ''}" aria-pressed="${!!(sel && sel.id === p.id)}" data-act="prompt-sel" data-id="${esc(p.id)}" data-key="${esc(p.id)}" data-testid="prompt-${esc(p.id)}"><b>${esc(p.title)}</b><span class="muted">${esc(first(p.body))}</span>${state(p) || badge('Saved here')}</button>`).join('') || '<span class="muted b-none">No saved prompts.</span>'}</div>
      <div class="b-editor">${sel ? `<div class="b-titleline"><div class="form-field"><label for="pr-title">Title</label><input id="pr-title" type="text" value="${esc(draft.title)}" data-f="title" aria-label="Prompt name"></div>${state(sel) || badge('Not in the file')}</div>` : `<div class="panel-head"><h2 class="panel-title">The file now</h2>${live ? badge('Live', 'good', 'The text in the file of the tool now', 'check') : badge('No file')}</div>`}
        ${where}
        ${sel ? `<label class="b-sr" for="pr-body">Prompt text</label><textarea id="pr-body" class="mono" rows="12" data-f="body">${esc(draft.body)}</textarea>
          <div class="b-toolbar"><span class="muted">${inFile(sel) ? 'This prompt is in the file now.' : sel.enabled ? 'Saved here, but the file holds other text.' : 'Not in the file yet.'}</span>
            ${shareItem('prompt', sel.id).map((it) => `<button class="btn sm quiet" data-act="prompt-share" data-id="${esc(sel.id)}" data-testid="prompt-share">${esc(it.label)}</button>`).join('')}<button class="btn sm quiet danger" data-act="prompt-delete" data-id="${esc(sel.id)}">Delete…</button><button class="btn sm" data-act="prompt-sel" data-id="">Show live file</button>
            ${inFile(sel) ? '' : `<button class="btn sm" data-act="prompt-enable" data-id="${esc(sel.id)}" data-testid="prompt-enable">${sel.enabled ? 'Write to the file' : 'Use this prompt'}</button>`}<button class="btn sm tonal" data-act="prompt-save" data-id="${esc(sel.id)}" data-testid="prompt-save">Save</button></div>`
        : `<pre class="b-live-prompt mono" tabindex="0" aria-label="The file's text">${esc(live ? live.body || '(the file is empty)' : `No profile of ${t.label} yet.`)}</pre>`}</div></div></section></div>`);
});
document.addEventListener('input', (e) => {
  const el = e.target, f = el.dataset && el.dataset.f;
  if (!promptSel || !(el.id === 'pr-title' && f === 'title') && !(el.id === 'pr-body' && f === 'body')) return;
  (drafts[promptSel] ||= { title: document.getElementById('pr-title').value, body: document.getElementById('pr-body').value })[f] = el.value;
});
const typed = () => ({ title: document.getElementById('pr-title').value, body: document.getElementById('pr-body').value });
action('prompt-tool', (el) => { promptTool = el.dataset.v; promptSel = null; render(); });
action('prompt-sel', (el) => { promptSel = el.dataset.id || null; render(); });
action('prompt-new', async () => { const id = await attempt(() => call('prompt_add', { harness: promptTool, title: 'New prompt', body: '' })); if (id) promptSel = id; await changed(); document.getElementById('pr-title')?.focus(); });
action('prompt-save', async (el) => {
  const v = typed();
  if (!v.title.trim()) return toast('Give the prompt a title.', true);
  if (await mutate(() => call('prompt_save', { id: el.dataset.id, ...v }), 'Saved')) delete drafts[el.dataset.id];
});
// saves, then writes the file; what the file held before is saved as a prompt first (the backend does that)
action('prompt-share', (el) => { const it = shareItem('prompt', el.dataset.id)[0]; if (it) it.run(); });
action('prompt-enable', async (el) => {
  if (!(await attempt(() => call('prompt_save', { id: el.dataset.id, ...typed() })))) return;
  delete drafts[el.dataset.id];
  mutate(() => call('prompt_enable', { id: el.dataset.id }), 'Written to the prompt file');
});
action('prompt-delete', async (el) => { if (await confirmDialog('Delete prompt', 'Delete this prompt from the library? The prompt file is not changed.', 'Delete')) { if (await attempt(() => call('prompt_delete', { id: el.dataset.id }))) { delete drafts[el.dataset.id]; promptSel = null; } changed(); } });
