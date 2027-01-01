// How far this computer got with the other computers' histories: a first sync reads for hours, and a page that lacks a
// session meanwhile has to say why. One run (from the first look that finds a history being read, to all of them here)
// is followed over the reads of computers_status, and drawn in four places: the card and the Connection column of
// Computers, the ring and the menu of the computer button, the strip over Sessions.

import { esc, icon } from './lib.js';

const BEHIND = 500;          // fewer entries than this are an everyday sync: seconds, and nothing is shown
const WINDOW = 600000, SPAN = 120000; // the time left is worked out from the last ten minutes, once there are two
const IDLE = 180000;         // not read and no error for this long: what is missing is not coming, so nothing waits for it
let run = null;

const num = (n) => n.toLocaleString();
const here = (d) => Math.min(d.applied_seq || 0, d.last_seq || 0);

/** Takes a fresh status `c` into the run, and answers with the run as `syncRun` does. */
export function trackSync(c, now = Date.now()) {
  // one whose journal waits for an update of this computer (`error`) says so itself: no reading brings it
  const behind = (c.peers || []).filter((d) => !d.error && (d.last_seq || 0) - here(d) > BEHIND);
  const active = !!c.reading, paused = !active && !!c.error;
  if (run && run.done) { if (!behind.length || !(active || paused)) return run; run = null; }
  if (!run) { if (!behind.length || !(active || paused)) return null; run = { start: new Map(), samples: [], first: false, pct: 0, at: now }; }
  for (const d of behind) if (!run.start.has(d.id)) { run.start.set(d.id, here(d)); run.first = run.first || here(d) < d.last_seq / 2; run.pct = 0; }
  if (active || paused) run.at = now;
  // a computer forgotten meanwhile leaves the run
  const list = c.peers.filter((d) => run.start.has(d.id)), left = behind.length;
  if (left && now - run.at > IDLE) return (run = null);
  const total = list.reduce((s, d) => s + (d.last_seq || 0), 0), sum = list.reduce((s, d) => s + here(d), 0);
  if (!left) {
    if (!run.first || !list.length) return (run = null); // a catch-up that is over needs no word
    run.done = true;
  }
  // entries that arrive on the other side meanwhile make the percentage wait, never go back; 100 is for all of it
  run.pct = run.done ? 100 : Math.max(run.pct, Math.min(99, Math.floor((sum / total) * 100)));
  run.state = run.done ? 'done' : paused ? 'paused' : 'reading';
  const read = list.reduce((s, d) => s + here(d) - run.start.get(d.id), 0);
  if (run.state !== 'reading') run.samples = []; // the time a pause took says nothing about the speed
  else run.samples = [...run.samples.filter((x) => now - x.at <= WINDOW), { at: now, read }];
  const a = run.samples[0], took = a ? now - a.at : 0;
  run.left = took >= SPAN && read > a.read ? (total - sum) / ((read - a.read) / took) : null;
  run.steps = list.map((d) => {
    const done = (d.last_seq || 0) - here(d) <= BEHIND;
    return { id: d.id, name: d.name || d.id, dot: (c.peers.indexOf(d) + 1) % 4, here: here(d), all: d.last_seq || 0, done, now: !done && c.reading === d.id, pct: done ? 100 : Math.min(99, Math.floor((here(d) / d.last_seq) * 100)) };
  });
  // in the order they are read, so the bar fills from its start: what is here, what is read now, what was begun, the rest
  const rank = (s) => (s.done ? 0 : s.now ? 1 : s.here ? 2 : 3);
  run.steps.sort((a, b) => rank(a) - rank(b));
  return run;
}
/** The run as last seen: `{state: 'reading' | 'paused' | 'done', first, pct, left (ms, or null while not known), steps}`, or null. */
export const syncRun = () => run;
/** The run while there is still something to come. */
export const syncing = () => (run && !run.done ? run : null);
export const closeSync = () => { run = null; };
export const stepOf = (id) => { const s = syncing(); return s ? s.steps.find((x) => x.id === id && !x.done) || null : null; };

/** The time left, as roughly as it is known. */
export function leftText(r) {
  if (r.state === 'done') return 'All here';
  if (r.state === 'paused') return 'Paused';
  if (r.left === null) return 'Working out the time left';
  const m = r.left / 60000;
  if (m < 3) return 'A minute or two left';
  if (m < 10) return 'A few minutes left';
  if (m < 55) return `About ${Math.round(m / 5) * 5} min left`;
  const h = Math.round(m / 30) / 2;
  return h > 24 ? 'More than a day left' : `About ${h === 1 ? '1 hour' : h + ' hours'} left`;
}
const title = (r) => (r.first ? 'First sync' : 'Catching up');
const mini = (pct) => `<span class="sy-mini" aria-hidden="true"><b style="width:${pct}%"></b></span>`;
const tone = (r) => (r.state === 'paused' ? ' sy-paused' : '');

/** The card over the table of Computers; '' when there is nothing to say. `offered`: the accounts to bring here. */
export function syncCard(offered = 0) {
  const r = run;
  if (!r) return '';
  const said = (s) => (s.done ? ['ok', `${num(s.all)}, all here`] : s.now || s.here > 0 ? [s.now ? 'now' : '', `${num(s.here)} of ${num(s.all)}`] : ['', 'Waiting its turn']);
  const n = r.steps.length, foot = r.state === 'done' ? `The sessions and usage of ${n === 1 ? esc(r.steps[0].name) : `these ${n} computers`} are on this one.`
    : r.state === 'paused' ? 'The last sync did not get through. Reading goes on from here when the next one does.'
      : 'You can use Harness Manager meanwhile. If you close it, reading goes on from here next time.';
  return `<section class="card panel-card sy-card${tone(r)}" aria-label="${title(r)}" data-key="sync-card" data-testid="sync-card"><div class="sy-top"><h2 class="section">${title(r)}</h2><span class="sy-pc" data-testid="sync-pct">${r.pct}%</span><span class="sy-eta" data-testid="sync-left">${leftText(r)}</span>${r.state === 'done' ? `<button class="btn sm icon" data-act="sync-close" aria-label="Close" title="Close" data-testid="sync-close">${icon('x')}</button>` : ''}</div>
    <div class="sy-rail" role="progressbar" aria-label="${title(r)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${r.pct}" aria-valuetext="${r.pct}%, ${leftText(r)}">${r.steps.map((s) => `<i style="flex:${Math.max(1, s.all)} 1 0"><b style="width:${s.done ? 100 : (s.here / s.all) * 100}%"></b></i>`).join('')}</div>
    <div class="sy-steps">${r.steps.map((s) => { const [cls, t] = said(s); return `<div data-testid="sync-step-${esc(s.id)}"><span class="n"><i class="pc-dot c${s.dot}"></i><span class="trunc" title="${esc(s.name)}">${esc(s.name)}</span></span><span class="d ${cls}">${t}</span></div>`; }).join('')}
    ${offered ? `<div data-testid="sync-accounts"><span class="n">${icon('key', true)}<span class="trunc">Shared accounts</span></span><span class="d"><a href="#accounts">${offered} to bring here</a></span></div>` : ''}</div>
    <p class="sy-foot">${foot}</p></section>`;
}
/** The Connection column of a computer whose history is not all here; '' for any other. */
export function syncCell(id) {
  const s = stepOf(id);
  if (!s) return '';
  return `<span class="sy-cell${tone(run)}" data-testid="sync-cell-${esc(id)}"><span>${run.state === 'paused' && s.here ? `Paused at ${s.pct}%` : s.now ? `Reading, ${s.pct}%` : s.here ? `${s.pct}% here` : 'Waiting its turn'}</span>${mini(s.pct)}</span>`;
}
/** A computer's hint in the menu of the computer button; '' when its history is all here. */
export const syncHint = (id) => { const s = stepOf(id); return s ? (s.here ? `${s.pct}% here` : 'waiting') : ''; };
/** The head of that menu. */
export function syncMenuHead() {
  const r = syncing();
  return r ? `<div class="sy-mh${tone(r)}" data-testid="pcm-progress"><span><b>${title(r)}, ${r.pct}%</b><span>${leftText(r)}</span></span>${mini(r.pct)}</div>` : '';
}
const ring = (r) => `<span class="sy-ring${tone(r)}" style="--p:${r.pct}"></span>`;
/** The strip over the list of Sessions. */
export function syncStrip() {
  const r = syncing();
  if (!r) return '';
  const s = r.steps.find((x) => x.now) || r.steps.find((x) => !x.done);
  return `<div class="sy-strip" data-testid="sync-strip">${ring(r)}<span class="m"><b>${r.state === 'paused' ? `Sync is paused at ${r.pct}%` : `The history of ${esc(s.name)} is still coming in`}</b><span class="sub">The newest sessions come last, so a recent one may not be in the list yet.</span></span><span class="${tone(r).trim()}">${mini(r.pct)}</span><a class="btn sm" href="#computers" data-testid="sync-see">See progress</a></div>`;
}
/** What stands outside the pages' own drawing: the ring of the computer button, and the strip of the page shown. */
export function drawSync() {
  const r = syncing(), btn = document.getElementById('computer'), at = document.getElementById('pc-sync');
  if (btn && at) {
    btn.classList.toggle('syncing', !!r);
    at.hidden = !r;
    const html = r ? `${ring(r)}<span class="b-sr">${title(r)}, ${r.pct}%</span>` : '';
    if (at.innerHTML !== html) at.innerHTML = html;
  }
  const strip = document.getElementById('sync-strip-at'), want = syncStrip();
  if (strip && strip.dataset.html !== want) { strip.innerHTML = want; strip.dataset.html = want; }
}
