// Shared helpers: escaping, formatting, icons, charts and a small Markdown renderer.

export const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

export const fmt = (n) => {
  n = Number(n || 0);
  if (n >= 1e9) return (n / 1e9).toFixed(2) + 'B';
  if (n >= 1e6) return (n / 1e6).toFixed(2) + 'M';
  if (n >= 1e3) return (n / 1e3).toFixed(1) + 'k';
  return String(n);
};

export const hm = (ms) => new Date(ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
export const when = (ms) => {
  if (!ms) return '-';
  const d = new Date(ms), now = new Date();
  const sameDay = d.toDateString() === now.toDateString();
  if (sameDay) return 'Today ' + hm(ms);
  const y = new Date(now); y.setDate(now.getDate() - 1);
  if (d.toDateString() === y.toDateString()) return 'Yesterday ' + hm(ms);
  return d.toLocaleDateString([], { weekday: 'short', day: 'numeric', month: 'short' }) + ', ' + hm(ms);
};
export const dur = (ms) => {
  const m = Math.max(0, Math.round(ms / 60000));
  if (m >= 1440) return `${Math.floor(m / 1440)} d ${Math.floor((m % 1440) / 60)} h`;
  if (m >= 60) return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')} m`;
  return `${m} m`;
};


/** The tool's own icon (LobeHub Icons, see icons/README.md). */
export const toolIcon = (h, s = 16) => `<img class="ticon" src="icons/${esc(h)}.svg" width="${s}" height="${s}" alt="">`;


const I = (d, s = 16) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
export const ic = {
  play: I('<path d="m7 4 13 8-13 8z"/>', 13),
  dots: I('<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>', 16),
  edit: I('<path d="M4 20h4L19 9l-4-4L4 16zM14 6l4 4"/>', 15),
  pin: I('<path d="M12 17v5M9 3h6l-1 7 3 3H7l3-3z"/>', 15),
  tag: I('<path d="M20.6 13.4 13.4 20.6a2 2 0 0 1-2.8 0L3 13V3h10l7.6 7.6a2 2 0 0 1 0 2.8z"/><circle cx="7.5" cy="7.5" r="1.5"/>', 15),
  info: I('<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>', 16),
};
/** The Daybook icon set (design/variations/daybook): 24 px grid, one stroke, the colour of the text around it.
 * icon('plus') is 18 px; icon('plus', true) is the 14 px one that goes inside a pill or a small button. */
const ICONS = {
  vscode: '<rect x="3" y="4.5" width="18" height="15" rx="2"/><path d="m9.5 9.5-2.7 2.6 2.7 2.6M14.5 9.5l2.7 2.6-2.7 2.6"/>',
  today: '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4"/>',
  chat: '<path d="M4 6.5A1.5 1.5 0 0 1 5.5 5h13A1.5 1.5 0 0 1 20 6.5v9a1.5 1.5 0 0 1-1.5 1.5H10l-4 3v-3h-.5A1.5 1.5 0 0 1 4 15.5z"/>',
  accounts: '<circle cx="9" cy="9" r="3.2"/><path d="M3 19c.6-3 3-4.6 6-4.6s5.4 1.6 6 4.6M16 6.2a3 3 0 0 1 0 5.6M17.8 14.8c1.8.6 2.9 2 3.2 4.2"/>',
  usage: '<path d="M5 20v-8M10.5 20V5M16 20v-6M21 20H3"/>',
  library: '<path d="M6 3.5h11a1 1 0 0 1 1 1V20H7.5A2.5 2.5 0 0 1 5 17.5v-13a1 1 0 0 1 1-1zM5 17.5A2.5 2.5 0 0 1 7.5 15H18M9 7.5h5"/>',
  settings: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  search: '<circle cx="11" cy="11" r="6"/><path d="m20 20-4.2-4.2"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  monitor: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M9 20h6M12 16v4"/>',
  laptop: '<path d="M5 6.5A1.5 1.5 0 0 1 6.5 5h11A1.5 1.5 0 0 1 19 6.5V15H5zM3 18.5h18"/>',
  chev: '<path d="m7 10 5 5 5-5"/>',
  right: '<path d="m10 7 5 5-5 5"/>',
  left: '<path d="m14 7-5 5 5 5"/>',
  play: '<path d="M8 5.5v13l10-6.5z"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  alert: '<path d="M12 4.5 21 19.5H3zM12 10.5v4M12 17v.3"/>',
  empty: '<circle cx="12" cy="12" r="8.5"/><path d="M8.5 12h7"/>',
  key: '<circle cx="8" cy="15.5" r="3.5"/><path d="M10.6 13 19 4.5M15.5 8l2.5 2.5"/>',
  pin: '<path d="M9 4h6l-1 6 3 3H7l3-3zM12 13v7"/>',
  pinned: '<path fill="currentColor" d="M9 4h6l-1 6 3 3H7l3-3z"/><path d="M12 13v7"/>',
  folder: '<path d="M3 7.5A1.5 1.5 0 0 1 4.5 6h4.2l2 2.2h8.8A1.5 1.5 0 0 1 21 9.7v7.8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z"/>',
  terminal: '<rect x="3" y="4.5" width="18" height="15" rx="2"/><path d="m7 10 3 2.5L7 15M12.5 15H16"/>',
  infinity: '<path d="M12 12c-1.5-1.4-2.5-3-4.5-3a3 3 0 1 0 0 6c2 0 3-1.6 4.5-3zm0 0c1.5 1.4 2.5 3 4.5 3a3 3 0 1 0 0-6c-2 0-3 1.6-4.5 3z"/>',
  coin: '<circle cx="12" cy="12" r="8.5"/><path d="M14.5 9.6c-.5-.8-1.4-1.2-2.5-1.2-1.5 0-2.5.7-2.5 1.8s1 1.5 2.5 1.8 2.5.7 2.5 1.8-1 1.8-2.5 1.8c-1.2 0-2.1-.4-2.6-1.2M12 6.8v1.6M12 15.6v1.6"/>',
  fork: '<circle cx="7" cy="6" r="2"/><circle cx="17" cy="6" r="2"/><circle cx="12" cy="18" r="2"/><path d="M7 8v2a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2V8M12 12v4"/>',
  edit: '<path d="M4 20h4L19 9l-4-4L4 16z"/>',
  file: '<path d="M7 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-11A.5.5 0 0 1 6 20V4.5a1 1 0 0 1 1-1zM14 3.5V8h4"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  undo: '<path d="m9 7-5 5 5 5M4 12h10a6 6 0 0 1 6 6"/>',
  plug: '<path d="M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4"/>',
  spark: '<path d="m12 3 2.2 5.8L20 11l-5.8 2.2L12 19l-2.2-5.8L4 11l5.8-2.2z"/>',
  box: '<path d="M4 8 12 4l8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8"/>',
  shield: '<path d="M12 3.5 19 6v5.5c0 4.2-2.8 7.4-7 9-4.2-1.6-7-4.8-7-9V6z"/>',
  help: '<circle cx="12" cy="12" r="8.5"/><path d="M9.6 9.6a2.5 2.5 0 1 1 3.6 2.3c-.8.4-1.2 1-1.2 1.9M12 16.6v.3"/>',
  more: '<path d="M6 12h.2M12 12h.2M18 12h.2" stroke-width="2.6"/>',
  archive: '<path d="M4 5h16v4H4zM5.5 9v9.5a.5.5 0 0 0 .5.5h12a.5.5 0 0 0 .5-.5V9M10 13h4"/>',
  tag: '<path d="M4 5.5A1.5 1.5 0 0 1 5.5 4H11l9 9-7 7-9-9z"/><path d="M8 8h.2"/>',
  refresh: '<path d="M19 12a7 7 0 1 1-2.2-5.1M19 4v4h-4"/>',
  list: '<path d="M8 7h12M8 12h12M8 17h12M4 7h.5M4 12h.5M4 17h.5"/>',
  brush: '<path d="M14.5 4.5 19.5 9.5 11 18H6v-5zM4 20.5h16"/>',
  phone: '<rect x="7" y="3" width="10" height="18" rx="2"/><path d="M11 17.5h2"/>',
};
export const icon = (name, small = false) => `<svg class="ic${small ? ' ic-sm' : ''}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name] || ''}</svg>`;

/** The block limit meter (Daybook): ten inset cells filled to what is LEFT of a limit, so a row of them is read at a glance.
 * `left` is 0…100 (the % left), or null when the limit was not read. `state` names what the cells say, and is worked
 * out from `left` when absent: 'room' (has room: solid cells), 'low' (running low, under half left: striped cells),
 * 'out' (used up: outlined cells), 'unread' (not read: hatched cells), 'none' (no plan limit: a plain rail instead of
 * cells), 'paid' (pay per use: a dashed rail). The state never rests on colour: each has its own pattern, and the
 * meter says it in words to a screen reader.
 *   blockMeter({ label: 'Week', left: 78 })                    the label and "78% left" over the cells
 *   blockMeter({ label: '5 h', left: 41, row: true })          one line: label, cells, number (a roster row)
 *   blockMeter({ label: 'Week', left: null })                  not read
 *   blockMeter({ state: 'paid', text: '≈ $4.20 today' })       a rail with the caller's words (markup) beside it
 * `text` replaces the number (markup: esc() what you put in it), as "22% used" does when the reader chose % used. */
const meterState = (left) => (left == null ? 'unread' : left <= 0 ? 'out' : left < 50 ? 'low' : 'room');
const METER_SAYS = { room: '', low: ', running low', out: ', used up', unread: 'not read', none: 'no plan limit', paid: 'pay per use' };
/** The cells alone: `n` of them (ten in a meter, fewer in a legend), filled to `left`. */
export function blockCells(left, state = meterState(left), n = 10) {
  const step = 100 / n;
  let h = `<span class="blocks ${state === 'room' ? '' : state}${n === 10 ? '' : ' n' + n}" aria-hidden="true">`;
  for (let i = 0; i < n; i++) {
    // a cell is full, empty, or (the one the level stands in) filled by tenths of itself
    const f = left == null || state === 'unread' || state === 'out' ? 0 : Math.max(0, Math.min(10, Math.round((left - i * step) / step * 10)));
    h += f > 0 ? `<i class="on${f < 10 ? ' p' + f : ''}"></i>` : '<i></i>';
  }
  return h + '</span>';
}
export function blockMeter({ label = '', left = null, state = '', row = false, text = '' } = {}) {
  state ||= meterState(left);
  const rail = state === 'none' || state === 'paid', pct = left == null ? null : Math.round(left);
  const words = text || (rail ? (state === 'paid' ? 'Pay per use' : 'No plan limit') : pct == null ? 'Not read' : `${pct}%<small> left</small>`);
  const say = [label, rail || pct == null ? METER_SAYS[state] : `${pct}% left${METER_SAYS[state]}`].filter(Boolean).join(rail || pct == null ? ': ' : ', ');
  const num = `<b class="m-v ${state === 'low' ? 'warn' : state === 'out' ? 'bad' : ''}">${words}</b>`, cap = label ? `<span class="m-l">${esc(label)}</span>` : '';
  const bar = rail ? `<span class="rail-line${state === 'paid' ? ' paid' : ''}" aria-hidden="true"></span>` : blockCells(left, state);
  return `<span class="meter ${row ? 'row' : 'stack'} is-${state}" role="img" aria-label="${esc(say)}" data-state="${state}">${row ? cap + bar + num : `<span class="m-cap">${cap}${num}</span>${bar}`}</span>`;
}

/** The Harness Manager symbol: the Interlocking H (brand Concept B), drawn from the brand kit's master paths.
 * `mono` draws it in one ink (the colour of the text around it, its faces told apart by their strength): the brand tile in the rail. */
const MARK = [['hm-lu', .62, 'M84 259 L84 115 C84 90 96 77 121 63 L179 31 C194 23 207 25 207 44 L207 211 C173 229 122 255 84 280 Z'], ['hm-bc', .8, 'M188 292 C231 302 284 329 333 356 L333 425 C286 402 236 376 184 347 L153 330 Z'], ['hm-ll', .5, 'M84 342 L84 381 C84 402 96 417 113 428 L176 473 C196 487 207 482 207 465 L207 305 C170 320 119 340 84 342 Z'],
  ['hm-ru', .5, 'M333 41 C333 24 342 20 358 28 L418 62 C439 74 447 90 447 110 L447 192 C408 218 372 236 333 251 Z'], ['hm-rm', .8, 'M333 244 L447 190 L447 287 L333 344 Z'], ['hm-rl', .62, 'M333 340 L447 283 L447 413 C447 435 437 450 416 464 L365 494 C347 506 333 496 333 479 Z'],
  ['hm-fc', 1, 'M84 270 C84 242 106 229 149 208 L333 121 L333 244 L151 332 C111 353 91 368 84 393 Z']];
export const brandMark = (s = 28, mono = false) => (mono ? `<svg width="${s}" height="${s}" viewBox="60 10 410 500" role="img" aria-label="Harness Manager" fill="currentColor">${MARK.map(([, o, d]) => `<path d="${d}" fill-opacity="${o}"/>`).join('')}</svg>` : `<svg width="${s}" height="${s}" viewBox="60 10 410 500" role="img" aria-label="Harness Manager"><defs>
<linearGradient id="hm-lu" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#006D79"/><stop offset="1" stop-color="#009C99"/></linearGradient>
<linearGradient id="hm-ll" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#393F91"/><stop offset="1" stop-color="#7F82E8"/></linearGradient>
<linearGradient id="hm-bc" x1="0" y1=".1" x2="1" y2=".8"><stop stop-color="#00616C"/><stop offset=".58" stop-color="#097D8C"/><stop offset="1" stop-color="#57CAC9"/></linearGradient>
<linearGradient id="hm-ru" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#6588DD"/><stop offset=".6" stop-color="#4455AF"/><stop offset="1" stop-color="#283875"/></linearGradient>
<linearGradient id="hm-rl" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#00A3A8"/><stop offset="1" stop-color="#00676D"/></linearGradient>
<linearGradient id="hm-fc" x1="0" y1="1" x2="1" y2="0"><stop stop-color="#65DBD8"/><stop offset=".4" stop-color="#36C8C5"/><stop offset=".76" stop-color="#078B98"/><stop offset="1" stop-color="#087680"/></linearGradient>
<linearGradient id="hm-rm" x1="0" y1="0" x2="1" y2="0"><stop stop-color="#B0E8E4"/><stop offset="1" stop-color="#5BCAD1"/></linearGradient></defs>
<path d="M84 259 L84 115 C84 90 96 77 121 63 L179 31 C194 23 207 25 207 44 L207 211 C173 229 122 255 84 280 Z" fill="url(#hm-lu)"/>
<path d="M188 292 C231 302 284 329 333 356 L333 425 C286 402 236 376 184 347 L153 330 Z" fill="url(#hm-bc)"/>
<path d="M84 342 L84 381 C84 402 96 417 113 428 L176 473 C196 487 207 482 207 465 L207 305 C170 320 119 340 84 342 Z" fill="url(#hm-ll)"/>
<path d="M333 41 C333 24 342 20 358 28 L418 62 C439 74 447 90 447 110 L447 192 C408 218 372 236 333 251 Z" fill="url(#hm-ru)"/>
<path d="M333 244 L447 190 L447 287 L333 344 Z" fill="url(#hm-rm)"/>
<path d="M333 340 L447 283 L447 413 C447 435 437 450 416 464 L365 494 C347 506 333 496 333 479 Z" fill="url(#hm-rl)"/>
<path d="M84 270 C84 242 106 229 149 208 L333 121 L333 244 L151 332 C111 353 91 368 84 393 Z" fill="url(#hm-fc)"/></svg>`);


/** Markdown subset for assistant answers: fences, headings, lists, tables, inline code, bold, italics, links. */
export function md(src) {
  const lines = String(src || '').replace(/\r/g, '').split('\n');
  let out = '', i = 0;
  // code spans are set aside first, so ** and * inside them stay literal
  const inline = (t) => {
    const codes = [];
    return esc(t)
      .replace(/`([^`]+)`/g, (_, c) => `\u0000${codes.push(c) - 1}\u0000`)
      .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
      .replace(/(^|[\s(])\*([^*\n]+)\*/g, '$1<i>$2</i>')
      .replace(/\[([^\]]+)\]\((https?:[^)\s]+)\)/g, '<span title="$2">$1</span>')
      .replace(/\u0000(\d+)\u0000/g, (_, n) => `<code>${codes[+n]}</code>`);
  };
  while (i < lines.length) {
    const l = lines[i];
    if (/^```/.test(l)) {
      const buf = [];
      i++;
      while (i < lines.length && !/^```/.test(lines[i])) buf.push(lines[i++]);
      i++;
      out += `<pre><code>${esc(buf.join('\n'))}</code></pre>`;
      continue;
    }
    const hd = /^(#{1,6})\s+(.*)/.exec(l);
    if (hd) { out += `<h${Math.min(6, hd[1].length + 2)}>${inline(hd[2])}</h${Math.min(6, hd[1].length + 2)}>`; i++; continue; }
    if (/^\s*\|.*\|\s*$/.test(l) && i + 1 < lines.length && /^\s*\|[\s:|-]+\|\s*$/.test(lines[i + 1])) {
      const cells = (r) => r.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim());
      out += '<table><tr>' + cells(l).map((c) => `<th>${inline(c)}</th>`).join('') + '</tr>';
      i += 2;
      while (i < lines.length && /^\s*\|.*\|\s*$/.test(lines[i])) out += '<tr>' + cells(lines[i++]).map((c) => `<td>${inline(c)}</td>`).join('') + '</tr>';
      out += '</table>';
      continue;
    }
    if (/^\s*([-*]|\d+\.)\s+/.test(l)) {
      const ordered = /^\s*\d+\./.test(l);
      out += ordered ? '<ol>' : '<ul>';
      while (i < lines.length && /^\s*([-*]|\d+\.)\s+/.test(lines[i])) out += `<li>${inline(lines[i++].replace(/^\s*([-*]|\d+\.)\s+/, ''))}</li>`;
      out += ordered ? '</ol>' : '</ul>';
      continue;
    }
    if (!l.trim()) { i++; continue; }
    const para = [];
    while (i < lines.length && lines[i].trim() && !/^(```|#{1,6}\s|\s*([-*]|\d+\.)\s+|\s*\|)/.test(lines[i])) para.push(lines[i++]);
    if (!para.length) para.push(lines[i++]);
    out += `<p>${inline(para.join('\n')).replace(/\n/g, '<br>')}</p>`;
  }
  return out;
}
/** A size on disk: "12 KB", "3.4 MB". */
export const kb = (n) => (n >= 1048576 ? (n / 1048576).toFixed(1) + ' MB' : Math.max(1, Math.round(n / 1024)) + ' KB');
