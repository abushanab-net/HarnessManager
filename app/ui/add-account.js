// Add account in three steps: the tool, how it connects (a sign-in, an API key or your own server), then the sign-in or
// the test. A key typed here is saved as a connection the other tools can use too, unless it is kept to the account.
// Nothing is saved before the last step, and then all of it at once (service.rs, add_profile).
// The sign-in of an account that exists (Log in) is drawn by the same code: signIn.

import { S, call, attempt, mutate, changed, acctName, shownTools, openDialog, closeDialog, dlgHead, action, keyStore, toast } from './core.js';
import { esc, icon, toolIcon } from './lib.js';
import { plural } from './parts.js';

const PREFIX = { claude: '.claude-', codex: '.codex-', opencode: '.opencode-', agy: '.agy-', pi: '.pi-', omp: '.omp-', copilot: '.copilot-', dsh: '.dsh-', grok: '.grok-' };
// The line a tool names itself with: null keeps the tool's own, '' removes it, a text replaces it (Claude Code, Codex and Grok, through the router).
export const INTRO_TOOLS = ['claude', 'codex', 'grok'];
export const introFields = (id, intro, mode = intro == null ? 'keep' : intro === '' ? 'remove' : 'replace') => `<div class="form-field"><label for="${id}-mode">Opening line</label><select id="${id}-mode" data-testid="${id}-mode">${[['keep', "The tool's own"], ['remove', 'Removed'], ['replace', 'Replaced with']].map(([k, l]) => `<option value="${k}" ${k === mode ? 'selected' : ''}>${l}</option>`).join('')}</select></div><div class="form-field"><label for="${id}">Replacement</label><input id="${id}" value="${esc(intro || '')}" placeholder="You are a coding assistant." data-testid="${id}"></div>`;
// undefined: "Replaced with" and nothing typed
export const introOf = (id) => { const m = document.getElementById(id + '-mode'), t = (document.getElementById(id)?.value || '').trim(); return !m || m.value === 'keep' ? null : m.value === 'remove' ? '' : t || undefined; };
export const INTRO_NOTE = `Claude Code, Codex and Grok open every request with a line that names them ("You are Claude Code, …"). Removed or replaced, the tool's own ids leave the request too: the billing line, the device and session ids. The request then goes through the local router.`;

/** Each tool's own sign-in: what it is called, what happens, and who pays. */
const PLAN = {
  claude: ['Sign in with your Claude plan', 'Pro, Max, Team or Enterprise. Your browser opens to sign in.', 'Your Claude plan'],
  codex: ['Sign in with ChatGPT', 'Plus, Pro or Team. A terminal opens with the sign-in.', 'Your ChatGPT plan'],
  grok: ['Sign in with xAI', 'A grok.com account. A terminal opens with the sign-in.', 'Your Grok plan'],
  opencode: ['Sign in inside OpenCode', 'A terminal opens, and OpenCode asks for your services.', 'The services you sign in to'],
  copilot: ['Sign in with GitHub', 'A GitHub account that has Copilot.', 'Your Copilot plan'],
  agy: ['Sign in with Google', 'Antigravity uses one sign-in at a time. Start switches it.', 'Your Google plan'],
  pi: ['Sign in inside Pi', 'You type /login the first time it opens.', 'The service you sign in to'],
  omp: ['Sign in inside Oh My Pi', 'You type /login the first time it opens.', 'The service you sign in to'],
  dsh: ['Use the keys saved in the tool', 'You add them in its own Settings › Models, which Start opens.', 'The keys saved in the tool'],
};
/** Services whose address is known. `other` is an address the user types. */
export const SERVICES = {
  openrouter: ['OpenRouter', 'openai', 'https://openrouter.ai/api/v1'],
  openai: ['OpenAI', 'openai', 'https://api.openai.com/v1'],
  anthropic: ['Anthropic', 'anthropic', 'https://api.anthropic.com'],
  deepseek: ['DeepSeek', 'openai', 'https://api.deepseek.com/v1'],
  xai: ['xAI', 'openai', 'https://api.x.ai/v1'],
  other: ['Other address', '', ''],
};
/** The service each tool talks to by itself: a key of it can stay with the one account. */
const NATIVE = { codex: 'openai', dsh: 'deepseek', grok: 'xai' };
const nativeOf = (tool) => NATIVE[tool] || 'anthropic';
// Codex speaks only OpenAI's Responses API, which these do not serve
const servicesFor = (tool) => Object.keys(SERVICES).filter((s) => tool !== 'codex' || !['anthropic', 'deepseek'].includes(s));

let add = null;
const fresh = () => ({ step: 1, tool: '', how: 'plan', pick: '', svc: '', keep: true, order: null, v: {}, served: null, r: null, bad: '', busy: false });
const toolOf = (id) => S.state.harnesses.find((h) => h.id === id) || { id, label: id, caps: {} };
const conns = () => (add.r ? add.r.providers : []);
const conn = (id) => conns().find((c) => c.id === id);
const val = (k) => (add.v[k] || '').trim();
const host = (url) => { try { return new URL(url).host; } catch { return ''; } };
/** Why the tool cannot use a saved connection; '' when it can. */
const cannot = (c) => (add.tool === 'codex' && c.format === 'anthropic' ? "Codex can't use this service" : !c.no_key && !add.r.keys[c.id] ? 'its key is not on this computer' : '');
const usersOf = (id) => add.r.routed_profiles.filter((p) => (add.r.routes.find((x) => x.id === p.route) || { providers: [] }).providers.includes(id)).map((p) => acctName(p.name));
const freeName = (base, taken) => { let n = base; for (let i = 2; taken.some((t) => t.toLowerCase() === n.toLowerCase()); i++) n = `${base}-${i}`; return n; };

function pickTool(id) {
  add.tool = id; add.step = 2; add.how = 'plan'; add.order = null; add.served = null; add.pick = '';
  const names = S.state.profiles.map((p) => p.name.toLowerCase());
  let n = S.state.profiles.filter((p) => p.harness === id).length + 1;
  while (names.includes(`${id}-${n}`)) n++;
  add.v = { name: `${id}-${n}` };
  add.svc = nativeOf(id);
  add.keep = id !== 'dsh'; // its balance is read with the account's own key only
}

/** The connection being typed, as it will be saved; null when a saved one is used. */
function typed() {
  const server = add.how === 'server', other = server || add.svc === 'other';
  if (!server && add.pick !== 'new') return null;
  const [label, format, url] = SERVICES[add.svc], at = server ? val('srv') : val('url'), got = add.served && !add.served.busy && !add.served.error ? add.served : null;
  const key = server ? val('srvkey') : val('key'), h = host(other ? at : url);
  const id = freeName(other ? h.replace(/[^a-z0-9]+/gi, '-').replace(/^-+|-+$/g, '') || 'server' : add.svc, conns().map((c) => c.id));
  // "OpenRouter 2" beside id openrouter-2
  const nth = other ? '' : (id.slice(add.svc.length).match(/\d+$/) || [''])[0];
  const c = { id, name: (other ? h || 'Server' : label) + (nth ? ' ' + nth : ''), format: other ? (got ? got.format : val('fmt') || 'openai') : format, base_url: other ? (got ? got.base_url : at) : url, key, no_key: server && !key };
  // the vendors' own services take any model of theirs; elsewhere a name the service does not know gets the chosen one
  c.models = val('model') && !['openai', 'anthropic'].includes(server ? '' : add.svc) ? [val('model')] : [];
  return c;
}
/** The connections of the account in the order they are tried ('new' for the one being typed); null for a saved route. */
const chosen = () => (add.how === 'server' ? ['new'] : add.pick.startsWith('route:') ? null : add.order || [add.pick]);
const first = () => { const id = (chosen() || [])[0]; return id === 'new' ? typed() : conn(id); };
const nameOf = (id) => (id === 'new' ? typed().name : (conn(id) || { name: id }).name);
/** The typed key stays with this account instead of becoming a connection. */
const ownKey = () => add.how === 'key' && add.pick === 'new' && !add.keep && !add.order && add.svc === nativeOf(add.tool);
/** What an empty Model means; '' when one must be chosen. */
function emptyModel() {
  if (add.how === 'key' && !chosen()) return "The route's first model";
  const c = first();
  if (!c) return '';
  const native = c.base_url && c.base_url.includes(host(SERVICES[nativeOf(add.tool)][2]));
  if (native && (INTRO_TOOLS.includes(add.tool) || (add.tool === 'dsh' && ownKey()))) return 'Let the tool choose';
  return conn(c.id) && c.models.length ? c.models[0] : '';
}

/** What to ask for its models: a saved connection, or the address and key typed. Null while something is missing. */
function source() {
  if (add.how === 'server') return /^https?:\/\/[^/]/.test(val('srv')) ? { base_url: val('srv'), key: val('srvkey') } : null;
  const id = (chosen() || [])[0];
  if (add.how !== 'key' || !id) return null;
  if (id !== 'new') return { id };
  const [, format, url] = SERVICES[add.svc];
  if (add.svc === 'other') return /^https?:\/\/[^/]/.test(val('url')) ? { base_url: val('url'), key: val('key') } : null;
  return val('key') ? { base_url: url, format, key: val('key') } : null;
}
// A redraw between a button's press and its release would take the button away and lose the click (leaving a field by
// pressing a button does both at once): what redraws by itself waits until the pointer is up.
let pressed = false;
document.addEventListener('pointerdown', () => { pressed = true; }, true);
for (const e of ['pointerup', 'pointercancel']) document.addEventListener(e, () => setTimeout(() => { pressed = false; }), true);
const released = async () => { while (pressed) await new Promise((ok) => setTimeout(ok, 30)); };

/** Read the models of what is chosen, once for each choice; the dialog shows them when they arrive. */
async function readModels() {
  const src = source(), of = src && JSON.stringify(src), mine = add;
  if (!src) { if (add.served) { add.served = null; draw(); } return; }
  if (add.served && add.served.of === of) return add.served.wait;
  const got = { of, busy: true };
  add.served = got;
  draw();
  got.wait = call('provider_models', src).then((r) => Object.assign(got, r), (e) => { got.error = String(e).replace(/^Error: /, ''); }).then(released).then(() => {
    got.busy = false;
    if (add === mine && add.served === got && add.step === 2) draw();
  });
  return got.wait;
}

const steps = (n, text) => `<div class="aa-steps">${[1, 2, 3].map((i) => `<i class="${i <= n ? 'on' : ''}"></i>`).join('')}<span>Step ${n} of 3: ${text}</span></div>`;
const msg = (tone, body, testid = '') => `<div class="aa-msg ${tone}" role="${tone === 'bad' ? 'alert' : 'status'}" ${testid ? `data-testid="${testid}"` : ''}>${tone === 'busy' ? '<span class="aa-spin"></span>' : icon(tone === 'ok' ? 'check' : 'alert', true)}<span>${body}</span></div>`;
const field = (k, label, attrs = '', hint = '') => `<div class="form-field"><label for="ad-${k}">${label}</label><input id="ad-${k}" data-f="${k}" value="${esc(add.v[k] || '')}" autocomplete="off" spellcheck="false" ${attrs}>${hint ? `<small>${hint}</small>` : ''}</div>`;

function toolStep() {
  const row = (t) => {
    const n = S.state.profiles.filter((p) => p.harness === t.id).length;
    return `<button type="button" class="aa-tool" data-act="add-tool" data-h="${t.id}" data-testid="add-tool-${t.id}">${toolIcon(t.id, 22)}<span class="grow"><b>${esc(t.label)}</b><small>${!t.installed ? 'Not installed yet' : n ? plural(n, 'account') : 'No account yet'}</small></span>${icon('right', true)}</button>`;
  };
  return `${dlgHead('Add an account')}${steps(1, 'which tool?')}${add.bad ? `<div class="notice-bar warn" role="alert"><span>${esc(add.bad)}</span></div>` : ''}<div class="aa-tools">${shownTools(S.state).map(row).join('')}</div>
    <div class="aa-note">Only want to save a key for later? <button type="button" class="btn sm quiet" data-act="provider-add" data-testid="add-connection">Add a connection</button></div>`;
}

function modelField() {
  const s = add.served, list = (s && s.models) || [], empty = emptyModel();
  const hint = s && s.busy ? 'Reading the models…' : list.length ? `${plural(list.length, 'model')} read from the service. Type to search.` : s && s.error ? `The model list could not be read: ${esc(s.error)}` : '';
  return field('model', `Model ${empty ? '<span class="opt">(optional)</span>' : ''}`, `list="ad-models" placeholder="${esc(empty || 'Choose or type one')}" data-testid="add-model"`, hint) + `<datalist id="ad-models">${list.map((m) => `<option value="${esc(m)}"></option>`).join('')}</datalist>`;
}
const fmtField = () => `<div class="form-field"><label for="ad-fmt">Format</label><select id="ad-fmt" data-f="fmt" data-testid="add-format"><option value="openai">OpenAI compatible</option><option value="anthropic" ${val('fmt') === 'anthropic' ? 'selected' : ''}>Anthropic compatible</option></select></div>`;
/** What the typed address answered, in a sentence. */
function answered(key) {
  const s = add.served;
  if (!s) return '';
  if (s.busy) return msg('busy', 'Asking it…');
  if (s.error) return msg('warn', `${esc(s.error)}. You can still add it: say which format it takes.`, 'add-answer') + fmtField();
  if (s.needs_key) return msg('warn', key ? 'It did not accept this key.' : 'It is there, and asks for a key.', 'add-answer');
  return msg('ok', `It answers, ${s.format === 'anthropic' ? 'Anthropic' : 'OpenAI'}-compatible, with ${plural(s.models.length, 'model')}.${key ? '' : ' No key needed.'}`, 'add-answer');
}

function keyBody() {
  if (!add.r) return msg('busy', 'Reading your connections…');
  const row = (k, name, sub, pill, off = '') => `<button type="button" class="aa-pick ${add.pick === k ? 'on' : ''}" role="radio" aria-checked="${add.pick === k}" data-act="add-pick" data-k="${esc(k)}" ${off ? 'disabled' : ''} data-testid="pick-${esc(k)}"><i class="aa-dot"></i><span class="grow"><b>${esc(name)}</b> <small>${esc(off || sub)}</small></span>${pill}</button>`;
  const used = (id) => { const u = usersOf(id); return u.length ? 'used by ' + u.join(', ') : 'not used yet'; };
  const routes = add.r.routes.filter((x) => !x.auto && !(add.tool === 'codex' && x.providers.every((id) => (conn(id) || {}).format === 'anthropic')));
  const rest = conns().filter((c) => !cannot(c) && !(add.order || [add.pick]).includes(c.id));
  const backup = !chosen() || !rest.length ? '' : `<div class="form-field"><label for="ad-backup">Backup <span class="opt">(used if the one above fails)</span></label><select id="ad-backup" data-testid="add-backup"><option value="">None</option>${rest.map((c) => `<option value="${esc(c.id)}">${esc(c.name)}</option>`).join('')}</select></div>`;
  const newForm = () => `<div class="form-field"><label>Service</label><div class="aa-chips" role="group" aria-label="Service">${servicesFor(add.tool).map((s) => `<button type="button" class="${s === add.svc ? 'on' : ''}" aria-pressed="${s === add.svc}" data-act="add-svc" data-s="${s}" data-testid="svc-${s}">${SERVICES[s][0]}</button>`).join('')}</div></div>
    ${add.svc === 'other' ? field('url', 'Address', 'type="url" placeholder="https://api.example.com/v1" data-testid="add-url"') : ''}
    ${field('key', 'API key', 'type="password" placeholder="Paste the key" data-testid="add-key"', `Kept in ${esc(keyStore())}, never in the account list.`)}
    ${add.svc === 'other' ? answered(val('key')) : add.served && add.served.needs_key ? msg('warn', `${SERVICES[add.svc][0]} did not accept this key.`, 'add-answer') : ''}
    ${add.svc === nativeOf(add.tool) && !add.order ? `<label class="aa-check"><input type="checkbox" id="ad-keep" ${add.keep ? 'checked' : ''} data-testid="add-keep"><span>Keep this key for my other tools<small>${add.keep ? 'It appears in this list next time.' : 'Only this account can use it.'}</small></span></label>` : '<small class="muted">Saved under Library › Connections, so your other tools can use it too.</small>'}`;
  const order = () => `<div class="form-field"><label>Tried in this order</label><div class="aa-order" data-testid="add-order">${add.order.map((id, i, l) => { const c = id === 'new' ? typed() : conn(id), nm = esc(c.name); return `<div><b class="n">${i + 1}</b><span class="grow"><b>${nm}</b> <small>${i ? `if the one above fails, with ${esc(c.models[0] || 'the same model name')}` : 'used first'}</small></span>${[['left', i > 0, 'up'], ['right', i < l.length - 1, 'down']].map(([, ok, d]) => `<button type="button" class="btn sm icon aa-${d}" data-act="add-move" data-i="${i}" data-d="${d === 'up' ? -1 : 1}" aria-label="Move ${nm} ${d}" ${ok ? '' : 'disabled'}>${icon('chev', true)}</button>`).join('')}<button type="button" class="btn sm icon quiet" data-act="add-drop" data-i="${i}" aria-label="Leave out ${nm}">${icon('x', true)}</button></div>`; }).join('')}</div></div>`;
  return `${add.order ? order() : `<div class="aa-picks" role="radiogroup" aria-label="Which key">${conns().map((c) => row(c.id, c.name, used(c.id), c.no_key ? '<span class="pill">No key needed</span>' : add.r.keys[c.id] ? '<span class="pill ok">Key saved</span>' : '<span class="pill bad">Key missing</span>', cannot(c))).join('')}${routes.map((x) => row('route:' + x.id, x.id, `${x.mode === 'aggregate' ? 'one model list' : 'route'}: ${x.providers.map((id) => (conn(id) || { name: id }).name).join(', ')}`, '<span class="pill">Route</span>')).join('')}${row('new', 'A new key', '', '')}</div>`}
    ${(add.order || [add.pick]).includes('new') ? newForm() : ''}${modelField()}${backup}`;
}
const serverBody = () => `${field('srv', 'Server address', 'type="url" placeholder="http://192.168.1.20:8080" data-testid="add-server"')}${answered(val('srvkey'))}${(add.served && add.served.needs_key) || val('srvkey') ? field('srvkey', 'Its key', 'type="password" data-testid="add-server-key"') : ''}${modelField()}`;

function command() {
  const ids = add.how === 'plan' ? [] : chosen(), t = add.tool, m = val('model');
  return `hrm add ${val('name') || '<name>'}${t !== 'claude' ? ' --harness ' + t : ''}${add.how === 'plan' ? (val('email') ? ' --email ' + val('email') : '') : (ids === null ? ' --route ' + add.pick.slice(6) : ownKey() ? ' --api-key' : ids.map((id) => ' --connection ' + (id === 'new' ? typed().id : id)).join('')) + (m ? ' --model ' + m : '')}`;
}
function howStep() {
  const t = toolOf(add.tool), [plan, planNote] = PLAN[t.id] || ['Sign in with the tool', ''];
  const how = (k, title, note, body) => `<div class="aa-how ${add.how === k ? 'on' : ''}"><button type="button" role="radio" aria-checked="${add.how === k}" data-act="add-kind" data-kind="${k}" data-testid="kind-${k}"><i class="aa-dot"></i><span><b>${title}</b><small>${note}</small></span></button>${add.how === k ? `<div class="aa-in">${body()}</div>` : ''}</div>`;
  const keys = t.caps.api_key || t.caps.routable;
  return `${dlgHead(`Add ${/^[AEIOU]/.test(t.label) ? 'an' : 'a'} ${t.label} account`)}${steps(2, 'how does it connect?')}
    ${add.bad ? `<div class="notice-bar warn" role="alert"><span>${esc(add.bad)}</span></div>` : ''}
    <div class="aa-hows" role="radiogroup" aria-label="How does it connect?">${how('plan', plan, planNote, () => field('email', 'Expected email <span class="opt">(optional)</span>', 'type="email" placeholder="you@company.com" data-testid="add-email"', 'Warns you if the browser signs in as someone else.'))}
    ${keys ? how('key', 'Use an API key', 'Pay per use. Use a saved key or add a new one.', keyBody) + how('server', 'Use my own server', 'A model running on your computer or network.', serverBody) : `<div class="aa-note">${esc(t.label)} works with this sign-in only, so there is nothing else to choose.</div>`}</div>
    ${field('name', 'Account name', 'data-testid="add-name"', 'Filled in for you. You can rename it later.')}
    <details class="aa-adv" ${add.adv ? 'open' : ''} data-testid="add-advanced"><summary>Advanced</summary><div>${add.how !== 'plan' && INTRO_TOOLS.includes(t.id) ? `<div class="form-2col" title="${esc(INTRO_NOTE)}">${introFields('ad-intro', add.v.intro, add.v.introMode || 'keep')}</div>` : ''}<span>Folder <span class="mono" id="ad-folder"></span></span><span>Command <code class="mono" id="ad-cli" data-testid="add-cli"></code></span></div></details>
    <div class="modal-foot"><button type="button" class="btn quiet" data-act="add-back" data-testid="add-back">Back</button><span class="acts"><button type="button" class="btn primary" data-act="add-create" data-testid="add-create" ${add.busy ? 'disabled' : ''}>${add.busy || (add.how === 'plan' ? 'Continue to sign-in' : 'Test and add')}</button></span></div>`;
}
function refusedStep() {
  const k = (chosen() || [])[0] === 'new' ? (add.how === 'server' ? 'srvkey' : 'key') : '';
  return `${dlgHead('The test failed')}${steps(3, 'connect')}${msg('bad', `<b>${esc(nameOf((chosen() || [])[0]))} did not work.</b><br>${esc(add.refused)}<br>Nothing was added.`, 'add-refused')}
    ${k && val(k) ? field(k, 'API key', 'type="password" data-testid="add-key"') : ''}
    <div class="modal-foot"><button type="button" class="btn quiet" data-act="add-fix" data-testid="add-fix">Back</button><span class="acts"><button type="button" class="btn" data-act="add-untested" data-testid="add-untested" ${add.busy ? 'disabled' : ''}>Add without testing</button><button type="button" class="btn primary" data-act="add-create" data-testid="add-create" ${add.busy ? 'disabled' : ''}>${add.busy || 'Test again'}</button></span></div>`;
}

/** The dialog drawn again as it stands: what is typed lives in `add.v`, and the focus stays on the control that had it. */
function draw() {
  const card = document.querySelector('.modal-card');
  if (!card || !add) return;
  const a = card.contains(document.activeElement) ? document.activeElement : null, at = a && (a.id ? '#' + CSS.escape(a.id) : a.dataset.testid ? `[data-testid="${CSS.escape(a.dataset.testid)}"]` : ''), sel = a && a.type !== 'email' && a.type !== 'url' && a.selectionStart != null ? [a.selectionStart, a.selectionEnd] : null, top = card.scrollTop;
  card.innerHTML = add.step === 1 ? toolStep() : add.step === 2 ? howStep() : refusedStep();
  if (add.step === 2) facts();
  const back = at && card.querySelector(at);
  if (back && !back.disabled) { back.focus({ preventScroll: true }); if (sel) back.setSelectionRange(...sel); }
  card.scrollTop = top;
}
function facts() {
  document.getElementById('ad-folder').textContent = '~\\' + (PREFIX[add.tool] || `.${add.tool}-`) + (val('name') || '<name>');
  document.getElementById('ad-cli').textContent = command();
}
/** A choice was made: draw it, and read the models it offers. */
const chose = () => { add.bad = ''; draw(); readModels(); };
const fail = (text, id) => { add.step = 2; add.bad = text; draw(); document.querySelector('.modal-card').scrollTop = 0; document.getElementById(id)?.focus(); };

function openAdd(tool) {
  add = fresh();
  if (tool) pickTool(tool);
  const mine = add, card = openDialog('', { label: 'Add account', onClose: () => { if (add === mine) add = null; } });
  card.addEventListener('input', (e) => {
    const el = e.target;
    if (!add || el.id === 'ad-keep' || el.id === 'ad-backup') return;
    if (el.dataset.f) add.v[el.dataset.f] = el.value;
    // a warning about what was missing goes when it is typed
    if (add.bad) { add.bad = ''; card.querySelector('.notice-bar')?.remove(); }
    if (el.id === 'ad-intro') add.v.intro = el.value;
    if (el.id === 'ad-intro-mode') add.v.introMode = el.value;
    if (add.step === 2) facts();
  });
  // an address or a key is asked about when the field is left, not at every letter
  card.addEventListener('change', (e) => {
    if (!add) return;
    if (e.target.id === 'ad-keep') { add.keep = e.target.checked; draw(); }
    else if (e.target.id === 'ad-backup') { if (e.target.value) { add.order = [...(add.order || [add.pick]), e.target.value]; draw(); } }
    else if (['url', 'key', 'srv', 'srvkey'].includes(e.target.dataset.f)) released().then(() => { if (add === mine && add.step === 2 && !add.busy) readModels(); });
  });
  card.addEventListener('toggle', (e) => { if (add && e.target.matches('.aa-adv')) add.adv = e.target.open; }, true);
  draw();
  card.querySelector('.aa-tool, .aa-how button')?.focus({ preventScroll: true });
  call('routing').then((r) => {
    if (add !== mine) return;
    add.r = r;
    if (add.how === 'key') pickFirst();
    if (add.step === 2) chose();
  }, (e) => { if (add === mine) { add.r = { providers: [], routes: [], keys: {}, routed_profiles: [] }; add.bad = 'Your saved connections could not be read: ' + String(e).replace(/^Error: /, '');
    // the first step says it too, and stays: no tool is picked yet
    if (add.step === 2) fail(add.bad); else draw(); } });
}
const pickFirst = () => { if (!add.pick && add.r) add.pick = (conns().find((c) => !cannot(c)) || { id: 'new' }).id; };

/** Test what was chosen, then add the account with it; `test` false adds it as it is. */
async function create(test) {
  const mine = add, plan = add.how === 'plan', name = val('name');
  if (!/^[a-z0-9_-]+$/i.test(name)) return fail('Use a name of letters, numbers, hyphens or underscores.', 'ad-name');
  if (S.state.profiles.some((p) => p.name.toLowerCase() === name.toLowerCase())) return fail(`${name} is already the name of an account.`, 'ad-name');
  const req = { name, harness: add.tool, kind: 'subscription', email: val('email') || null };
  let said = '', uses = '';
  if (!plan) {
    if (!add.r) return;
    const isNew = (chosen() || []).includes('new'), server = add.how === 'server';
    if (isNew && (server || add.svc === 'other') && !/^https?:\/\/[^/]/.test(val(server ? 'srv' : 'url'))) return fail('Type the address, starting with http:// or https://.', server ? 'ad-srv' : 'ad-url');
    if (isNew && !server && !val('key')) return fail('Paste the API key first.', 'ad-key');
    const intro = !INTRO_TOOLS.includes(add.tool) || (add.v.introMode || 'keep') === 'keep' ? null : add.v.introMode === 'remove' ? '' : (add.v.intro || '').trim();
    if (add.v.introMode === 'replace' && !intro) { add.adv = true; return fail('Type the replacement line first.', 'ad-intro'); }
    add.busy = test ? 'Testing…' : 'Adding…';
    draw();
    await readModels(); // the address as it answered, and whether it wants a key
    if (add !== mine) return;
    if (server && !val('srvkey') && add.served && add.served.needs_key) { add.busy = false; return fail('This server asks for a key.', 'ad-srvkey'); }
    if (!val('model') && !emptyModel()) { add.busy = false; return fail('Choose the model to use.', 'ad-model'); }
    const c = typed(), ids = chosen();
    Object.assign(req, { model: val('model') || null, intro });
    if (!ids) Object.assign(req, { kind: 'routed', route: add.pick.slice(6) });
    else if (ownKey()) Object.assign(req, { kind: 'api_key', api_key: c.key });
    else Object.assign(req, { kind: 'routed', connections: ids.map((id) => (id === 'new' ? c.id : id)), new_connections: ids.includes('new') ? [c] : [] });
    uses = ids ? ids.map(nameOf).join(', then ') : add.pick.slice(6);
    // the first of a chain is what the account runs on; a route was tested when its connections were added
    if (test && ids) {
      const one = ids[0] === 'new' ? { ...c, models: val('model') } : { id: ids[0], model: val('model') };
      try { said = await call('provider_test', { ...one, harness: add.tool }); } catch (e) { if (add === mine) { add.busy = false; add.step = 3; add.refused = String(e).replace(/^Error: /, ''); draw(); document.querySelector('.modal-card [data-f], .modal-card [data-act=add-fix]')?.focus(); } return; }
    }
  } else { add.busy = 'Adding…'; draw(); }
  // closed while the test ran: nothing is added behind the user's back
  if (add !== mine) return;
  const how = add.how;
  try { await call('add', req); } catch (e) { if (add === mine) { add.busy = false; fail(String(e).replace(/^Error: /, ''), 'ad-name'); } else toast(String(e), true); return; }
  closeDialog();
  await changed();
  if (plan) return signIn(name, true);
  openDialog(doneHtml(name, said ? `Tested: ${said}.` : 'Added without a test.', { uses, paid: how === 'server' ? 'Nothing per request' : 'Usage' }), { label: 'Add account' });
}

const doneFoot = (name) => { const p = S.state.profiles.find((x) => x.name === name) || {}; return `<div class="modal-foot"><button type="button" class="btn quiet" data-act="add-another" data-testid="add-another">Add another</button><span class="acts"><button type="button" class="btn" data-act="login-done" data-testid="login-done">Done</button><button type="button" class="btn primary" data-act="add-start" data-name="${esc(name)}" data-testid="add-start">Start ${esc(p.harness_label || '')}</button></span></div>`; };
function doneHtml(name, said, { uses, paid }) {
  const p = S.state.profiles.find((x) => x.name === name) || {};
  return `${dlgHead(`${acctName(name)} is ready`)}${steps(3, 'connect')}${msg('ok', esc(said), 'login-status')}<dl class="aa-sum"><dt>Tool</dt><dd>${esc(p.harness_label || '')}</dd><dt>Uses</dt><dd>${esc(uses)}</dd><dt>Paid by</dt><dd>${esc(paid)}</dd></dl>${doneFoot(name)}`;
}

// ---------- the sign-in: Claude in the dialog (link plus pasted code), the other tools in a terminal window ----------
/** Sign an account in. `isNew`: it was just added, so the dialog is the third step and an unfinished sign-in may be undone. */
export async function signIn(name, isNew = false) {
  const p = () => (S.state.profiles || []).find((x) => x.name === name) || { harness: 'claude', identity: {} };
  const tool = p().harness, claude = tool === 'claude';
  let timer, drawn, flow = null, closed = false;
  const stop = () => { clearInterval(timer); if (flow) call('login_cancel', { id: flow.id }).catch(() => {}); flow = null; };
  const card = () => document.querySelector('.modal-card');
  const put = (title, body, foot) => { const c = card(); if (closed || !c) return; c.innerHTML = `${dlgHead(title)}${isNew ? steps(3, 'connect') : ''}${body}<div class="modal-foot">${foot}</div>`; if (!c.contains(document.activeElement)) (c.querySelector('#lg-code, .modal-foot .primary, .modal-foot .btn') || c).focus({ preventScroll: true }); };
  const on = (id, fn) => { const b = document.getElementById(id); if (b) b.onclick = fn; };
  const again = () => { stop(); closeDialog(); signIn(name, isNew); };
  const refresh = async () => { const st = await call('state').catch(() => null); if (st) { st.first_run ||= S.state.first_run; S.state = st; } }; // this read is not the loader's: the first-run report stays
  const done = (email, wrong) => {
    const as = email ? `Signed in as ${esc(email)}` : 'Signed in';
    if (wrong) {
      put('Check the account', msg('warn', `<b>${as}.</b><br>You expected ${esc(p().expected_email || 'another email')}.`, 'login-status'), `<button type="button" class="btn quiet" id="lg-keep" data-testid="login-keep">Keep this one</button><span class="acts"><button type="button" class="btn primary" id="lg-again" data-testid="login-again">Sign in again</button></span>`);
      on('lg-again', again);
      on('lg-keep', async () => { if (await attempt(() => call('update', { name, email }))) { await refresh(); done(email, false); } });
      return;
    }
    if (isNew) { const c = card(); if (c && !closed) c.innerHTML = doneHtml(name, `${email ? 'Signed in as ' + email : 'Signed in'}.`, { uses: (PLAN[tool] || [''])[0].replace(/^Sign in (with |inside )(your )?/, ''), paid: (PLAN[tool] || [, , 'Your plan'])[2] }); }
    else put('Sign in ' + acctName(name), msg('ok', as + '.', 'login-status'), `<span class="acts"><button type="button" class="btn primary" data-act="login-done" data-testid="login-done">Done</button></span>`);
  };
  /** Cancelled or failed: a new account is kept for later or removed. Its folder stays: it may have been there before. */
  const unfinished = (why) => {
    stop();
    put('Sign-in not finished', msg('warn', `<b>${p().identity.logged_in ? 'The new sign-in did not finish.' : `${esc(acctName(name))} is not signed in, so it can't start yet.`}</b><br>${esc(why)}`, 'login-status'), `<span>${isNew ? '<button type="button" class="btn quiet" id="lg-remove" data-testid="login-remove">Remove it</button>' : ''}</span><span class="acts"><button type="button" class="btn" data-act="login-done" data-testid="login-done">Finish later</button><button type="button" class="btn primary" id="lg-again" data-testid="login-again">Try again</button></span>`);
    on('lg-again', again);
    on('lg-remove', async () => { closeDialog(); await mutate(() => call('remove', { name, delete_home: false }), `${name} was removed`); });
  };
  const open = () => openDialog('', { onClose: () => { closed = true; stop(); }, size: isNew ? '' : 'sm', label: isNew ? 'Add account' : 'Sign in' });

  if (!claude) {
    // a tool whose keys are already saved in it has nothing to sign in to
    if (isNew && p().identity.logged_in) { open(); return done(p().identity.email, p().email_mismatch); }
    const windowNow = () => call('login_state', { name }).catch(() => null);
    const last = (await windowNow())?.id;
    if (!(await attempt(() => call('login_terminal', { name })))) return isNew ? (open(), unfinished('The sign-in could not be opened.')) : undefined;
    const before = JSON.stringify(p().identity || null);
    open();
    put('Sign in ' + acctName(name), msg('busy', '<b>Waiting for you to finish signing in.</b><br>A terminal window opened with the sign-in. This dialog follows along.', 'login-status'), `<button type="button" class="btn" id="lg-reopen">Open it again</button><span class="acts">${isNew ? '<button type="button" class="btn quiet" id="lg-cancel" data-testid="login-cancel">Cancel</button>' : '<button type="button" class="btn quiet" data-act="login-done" data-testid="login-done">Close</button>'}</span>`);
    on('lg-reopen', () => attempt(() => call('login_terminal', { name })));
    on('lg-cancel', () => unfinished('You can close the terminal window. Nothing else on this computer changed.'));
    // every 2 s: how the window says it went (the same account signed in again changes nothing in the login), and the login itself
    const watch = setInterval(async () => {
      const w = await windowNow(), said = w && w.id !== last ? w.state : '';
      const st = await call('state').catch(() => null), now = st && st.profiles.find((x) => x.name === name);
      if (closed || timer !== watch || !now) return;
      if (!now.identity.logged_in || (said !== 'done' && JSON.stringify(now.identity) === before)) {
        if (said === 'failed' || said === 'closed') unfinished(w.message || (said === 'closed' ? 'The sign-in window was closed before it finished.' : 'The sign-in ended without a login.'));
        return;
      }
      clearInterval(timer); timer = null;
      st.first_run ||= S.state.first_run;
      S.state = st;
      done(now.identity.email, now.email_mismatch);
    }, 2000);
    timer = watch;
    return;
  }

  flow = await attempt(() => call('login_start', { name }));
  if (!flow) return isNew ? (open(), unfinished('The sign-in could not be started.')) : undefined;
  const show = (st) => {
    // the poll answers every second: the dialog is built again only when what it shows has changed
    const now = JSON.stringify([st.state, st.message, st.url, st.email_mismatch]);
    if (now === drawn) return;
    drawn = now;
    if (st.state === 'done') return refresh().then(() => done(st.email, st.email_mismatch));
    if (st.state !== 'waiting') return unfinished(st.message);
    put('Sign in ' + acctName(name), `${msg('busy', esc(st.message), 'login-status')}
      ${st.url ? `<div class="form-field"><label>Link</label><div><button type="button" class="btn" id="lg-open">Open the sign-in page</button></div><span class="url mono">${esc(st.url)}</span></div>
        <div class="form-field"><label for="lg-code">Code or callback URL</label><div class="field-row"><input id="lg-code" placeholder="Paste the code or callback URL" data-testid="login-code"><button type="button" class="btn" id="lg-send" data-testid="login-send">Send</button></div></div>` : ''}`, `<span class="acts"><button type="button" class="btn quiet" id="lg-cancel" data-testid="login-cancel">Cancel sign-in</button></span>`);
    on('lg-open', () => call('open_url', { url: st.url }));
    on('lg-send', () => attempt(() => call('login_submit', { id, code: document.getElementById('lg-code').value }), 'Code sent'));
    on('lg-cancel', () => (isNew ? unfinished('Nothing else on this computer changed.') : closeDialog()));
  };
  const id = flow.id;
  // closed in any way (Cancel, X, Escape, outside click): the sign-in process is stopped and the flow forgotten
  open();
  show(flow);
  const watch = setInterval(async () => {
    let st;
    try { st = await call('login_poll', { id }); } catch (e) { st = { state: 'failed', message: 'Could not check the sign-in: ' + String(e).replace(/^Error: /, '') }; }
    if (closed || timer !== watch) return;
    if (st.state !== 'waiting') { clearInterval(timer); timer = null; } else if (document.activeElement && document.activeElement.id === 'lg-code') return;
    show(st);
  }, 1000);
  timer = watch;
}

action('add-account', () => openAdd());
action('add-account-for', (el) => openAdd(el.dataset.h));
action('add-another', () => { openAdd(); changed(); });
action('add-tool', (el) => { pickTool(el.dataset.h); draw(); document.querySelector('.aa-how button')?.focus({ preventScroll: true }); });
action('add-kind', (el) => { if (add.how === el.dataset.kind) return; add.how = el.dataset.kind; add.order = null; add.served = null; add.v.model = ''; if (add.how === 'key') pickFirst(); chose(); });
action('add-pick', (el) => { add.pick = el.dataset.k; add.v.model = ''; chose(); });
action('add-svc', (el) => { add.svc = el.dataset.s; add.v.model = ''; add.v.key = ''; add.served = null; chose(); });
action('add-move', (el) => { const i = +el.dataset.i, j = i + +el.dataset.d, l = add.order; [l[i], l[j]] = [l[j], l[i]]; if (!i || !j) add.v.model = ''; chose(); });
action('add-drop', (el) => { const i = +el.dataset.i; add.order.splice(i, 1); if (!i) add.v.model = ''; if (add.order.length === 1) { add.pick = add.order[0]; add.order = null; } chose(); });
action('add-back', () => { add.step = 1; add.bad = ''; draw(); document.querySelector('.aa-tool')?.focus({ preventScroll: true }); });
action('add-fix', () => { add.step = 2; chose(); });
action('add-create', () => { add.bad = ''; return create(true); });
action('add-untested', () => create(false));
action('add-start', (el) => { closeDialog(); changed(); attempt(() => call('start', { name: el.dataset.name }), `Opened a terminal for ${acctName(el.dataset.name)}`); });
action('login', (el) => signIn(el.dataset.name));
action('login-done', () => { closeDialog(); changed(); });
