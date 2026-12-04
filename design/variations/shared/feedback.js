// The owner's comment panel for the design variations. One store in localStorage, shared by the three variations and
// the presentation page: { "<variation>": { "<screen>": { title, rating, note, at } } }.
(() => {
  const KEY = 'hm-design-feedback';
  const me = document.currentScript;
  const variation = (me && me.dataset.variation) || 'unknown';
  const NAMES = { daybook: 'Daybook', basecamp: 'Basecamp', signalroom: 'Signal Room' };

  const load = () => { try { return JSON.parse(localStorage.getItem(KEY) || '{}'); } catch { return {}; } };
  const save = (all) => { try { localStorage.setItem(KEY, JSON.stringify(all)); return true; } catch { return false; } };

  const toMarkdown = (all = load()) => {
    const out = ['# Feedback on the Harness Manager design variations', ''];
    const pick = all._choice;
    if (pick && (pick.choice || pick.note)) {
      out.push('## Overall', '');
      if (pick.choice) out.push(`**Direction to pursue:** ${pick.choice}`, '');
      if (pick.note) out.push(pick.note, '');
    }
    for (const v of ['daybook', 'basecamp', 'signalroom']) {
      const screens = all[v];
      if (!screens) continue;
      const rows = Object.entries(screens).filter(([, s]) => s.rating || (s.note || '').trim());
      if (!rows.length) continue;
      out.push(`## ${NAMES[v]}`, '');
      for (const [id, s] of rows) {
        out.push(`### ${s.title || id}${s.rating ? ` (${s.rating}/5)` : ''}`, '');
        if ((s.note || '').trim()) out.push(s.note.trim(), '');
      }
    }
    return out.length > 2 ? out.join('\n') : '';
  };
  window.HMFeedback = { KEY, NAMES, load, save, toMarkdown };
  if (variation === 'index') return;

  const current = () => {
    const id = (location.hash || '#home').slice(1).split('?')[0] || 'home';
    const el = document.querySelector(`[data-screen="${CSS.escape(id)}"]`) || [...document.querySelectorAll('[data-screen]')].find((e) => e.offsetParent !== null);
    return { id: el ? el.dataset.screen : id, title: (el && el.dataset.screenTitle) || id };
  };

  const host = document.createElement('div');
  host.style.cssText = 'position:fixed;right:16px;bottom:16px;z-index:2147483000;';
  const root = host.attachShadow({ mode: 'open' });
  root.innerHTML = `
    <style>
      :host { --ink: #1b1d22; --soft: #5b606b; --line: #d9dbe1; --paper: #ffffff; --well: #f3f4f7; --go: #1f6f5c; --go-ink: #ffffff; --warn: #9a5b00;
        font: 14px/1.45 system-ui, "Segoe UI", sans-serif; color: var(--ink); }
      * { box-sizing: border-box; }
      button { font: inherit; color: inherit; cursor: pointer; }
      .open { height: 40px; padding: 0 14px 0 12px; display: inline-flex; align-items: center; gap: 8px; border: 1px solid var(--line); border-radius: 20px;
        background: var(--paper); box-shadow: 0 6px 20px rgb(0 0 0 / .22); font-weight: 600; }
      .open:hover { background: var(--well); }
      .count { min-width: 20px; height: 20px; padding: 0 6px; border-radius: 10px; background: var(--go); color: var(--go-ink); font-size: 12px; line-height: 20px; text-align: center; }
      .panel { width: 340px; padding: 16px; border: 1px solid var(--line); border-radius: 14px; background: var(--paper); box-shadow: 0 16px 44px rgb(0 0 0 / .3); }
      .panel[hidden], .open[hidden] { display: none; }
      .head { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
      h2 { margin: 0; font-size: 15px; }
      .where { margin: 2px 0 12px; color: var(--soft); }
      .close { border: 0; background: none; color: var(--soft); padding: 4px 6px; border-radius: 6px; }
      .close:hover { background: var(--well); color: var(--ink); }
      .rate { display: flex; gap: 6px; margin: 6px 0 12px; }
      .rate button { flex: 1; height: 34px; border: 1px solid var(--line); border-radius: 8px; background: var(--paper); font-variant-numeric: tabular-nums; }
      .rate button:hover { background: var(--well); }
      .rate button[aria-pressed=true] { background: var(--go); border-color: var(--go); color: var(--go-ink); font-weight: 600; }
      label { display: block; font-weight: 600; }
      .hint { font-weight: 400; color: var(--soft); }
      textarea { width: 100%; min-height: 110px; margin-top: 6px; padding: 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--well); font: inherit; color: inherit; resize: vertical; }
      .foot { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-top: 12px; }
      .foot a { color: var(--go); font-weight: 600; }
      .copy { height: 34px; padding: 0 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--paper); }
      .copy:hover { background: var(--well); }
      .saved { color: var(--soft); font-size: 13px; min-height: 18px; margin-top: 8px; }
      .saved.bad { color: var(--warn); }
      :focus-visible { outline: 2px solid var(--go); outline-offset: 2px; }
    </style>
    <button class="open" type="button" aria-expanded="false"><span>Feedback</span><span class="count" hidden></span></button>
    <div class="panel" role="dialog" aria-label="Your feedback on this screen" hidden>
      <div class="head"><h2>Your feedback</h2><button class="close" type="button" aria-label="Close the feedback panel">Close</button></div>
      <p class="where"></p>
      <label id="rl">How well does this screen work? <span class="hint">1 poor, 5 great</span></label>
      <div class="rate" role="group" aria-labelledby="rl">${[1, 2, 3, 4, 5].map((n) => `<button type="button" data-n="${n}" aria-pressed="false">${n}</button>`).join('')}</div>
      <label for="note">Comments <span class="hint">what to keep, change or drop</span></label>
      <textarea id="note" placeholder="Saved as you type."></textarea>
      <p class="saved" role="status"></p>
      <div class="foot"><a href="../index.html#feedback">See all feedback</a><button class="copy" type="button">Copy all as text</button></div>
    </div>`;
  document.body.appendChild(host);

  const $ = (s) => root.querySelector(s);
  const open = $('.open'), panel = $('.panel'), note = $('#note'), saved = $('.saved'), count = $('.count');

  const entry = (all, scr) => ((all[variation] ||= {})[scr.id] ||= { title: scr.title });
  const paint = () => {
    const all = load(), scr = current(), e = (all[variation] || {})[scr.id] || {};
    $('.where').textContent = `${NAMES[variation] || variation}, ${scr.title}`;
    root.querySelectorAll('.rate button').forEach((b) => b.setAttribute('aria-pressed', String(Number(b.dataset.n) === e.rating)));
    if (root.activeElement !== note) note.value = e.note || '';
    const n = Object.values(all[variation] || {}).filter((s) => s.rating || (s.note || '').trim()).length;
    count.hidden = !n; count.textContent = n;
  };
  const write = (change) => {
    const all = load(), scr = current(), e = entry(all, scr);
    change(e); e.title = scr.title; e.at = new Date().toISOString();
    const ok = save(all);
    saved.classList.toggle('bad', !ok);
    saved.textContent = ok ? 'Saved in this browser.' : 'This browser blocked saving: use "Copy all as text" before closing the page.';
    paint();
  };
  const toggle = (on) => { panel.hidden = !on; open.hidden = on; open.setAttribute('aria-expanded', String(on)); if (on) { paint(); note.focus(); } else open.focus(); };

  open.addEventListener('click', () => toggle(true));
  $('.close').addEventListener('click', () => toggle(false));
  root.addEventListener('keydown', (ev) => { ev.stopPropagation(); if (ev.key === 'Escape' && !panel.hidden) toggle(false); });
  root.addEventListener('keyup', (ev) => ev.stopPropagation());
  root.querySelectorAll('.rate button').forEach((b) => b.addEventListener('click', () => write((e) => { e.rating = e.rating === Number(b.dataset.n) ? 0 : Number(b.dataset.n); })));
  note.addEventListener('input', () => write((e) => { e.note = note.value; }));
  $('.copy').addEventListener('click', async () => {
    const text = toMarkdown() || 'No feedback written yet.';
    try { await navigator.clipboard.writeText(text); saved.textContent = 'Copied. Paste it into the chat.'; }
    catch { saved.textContent = 'Could not copy here: open "See all feedback" and copy from that page.'; }
  });
  window.addEventListener('hashchange', paint);
  paint();
})();
