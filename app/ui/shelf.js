// The shelf of pinned projects and the Pin project button (Daybook), drawn once for Today and for Sessions. A chip is
// three parts: its name (the address of the project's sessions), New (a session in its folder) and the cross that
// unpins it. Pinning itself is the `project-pin` action (projects.js) and unpinning `pin-off` (core.js); both end in
// the `hm:pins` event, which the page showing a shelf draws again from. Nothing here reads the backend.

import { esc, icon } from './lib.js';

/** Pin project / Unpin for the project `key` (named `name`); `on` says it is pinned now. `small` is the icon alone,
 * for a row with little room. A session without a folder has no project: an empty cell keeps the row's columns. */
export const pinBtn = (key, name, on, small = false, testid = 'row-pin') => {
  if (!key) return '<span class="td-nopin"></span>';
  const say = `${on ? 'Unpin project' : 'Pin project'} ${name || ''}`.trim();
  return `<button type="button" class="btn sm td-pin ${small ? 'icon' : ''} ${on ? 'on' : ''}" data-act="project-pin" data-key="${esc(key)}" data-name="${esc(name || '')}" data-on="${on ? '' : '1'}" aria-pressed="${on}" aria-label="${esc(say)}" title="${esc(say)}${on ? '. It leaves the shelf; its sessions stay.' : '. It joins the shelf, ready for a new session.'}" data-testid="${testid}">${icon(on ? 'pinned' : 'pin', true)}<span class="lbl">${on ? 'Unpin' : 'Pin project'}</span></button>`;
};

/** The small pin before a project's name in a line of text, said in words to a screen reader. */
export const pinMark = (on) => (on ? `${icon('pinned', true)}<span class="b-sr">Pinned project </span>` : '');

/** The shelf. `pins`: the pinned projects as the backend lists them. `cur`: the key of the project the page shows
 * now (its chip is the current one). `sub(p)`: the few words after a name ("2 running"). `lead` and `tail` are markup
 * before the label and after the chips (Sessions: All sessions, a project that is not pinned, All projects); `to(p)`
 * is the address a chip opens (Sessions keeps its grouping and range in it). */
export function shelfHtml(pins, { cur = '', sub = (p) => (p.live ? `${p.live} live` : ''), lead = '', tail = '', opens = 'Shows its sessions.', to = (p) => '#sessions?project=' + encodeURIComponent(p.key) } = {}) {
  const chip = (p) => { const on = p.key === cur, s = sub(p);
    return `<div class="td-pinned" data-key="pin-${esc(p.key)}" data-testid="shelf-${esc(p.key)}"><a class="pin-main ${on ? 'on' : ''}" href="${esc(to(p))}" ${on ? 'aria-current="true"' : ''} title="${esc(p.root || p.remote || p.name)}. ${opens}" data-testid="shelf-open-${esc(p.key)}">${icon(on ? 'check' : 'pinned', true)}<span class="trunc">${esc(p.name)}</span>${s ? `<span class="sub">${esc(s)}</span>` : ''}</a>${p.root ? `<button type="button" class="pin-new" data-act="project-new" data-dir="${esc(p.root)}" data-name="${esc(p.name)}" data-profile="" aria-label="New session in ${esc(p.name)}" title="New session in ${esc(p.name)}" data-testid="shelf-new-${esc(p.key)}">${icon('plus', true)}<span class="lbl">New</span></button>` : ''}<button type="button" class="pin-x" data-act="pin-off" data-key="${esc(p.key)}" aria-label="Unpin ${esc(p.name)}" title="Unpin ${esc(p.name)}. It leaves the shelf; its sessions stay." data-testid="shelf-unpin-${esc(p.key)}">${icon('x', true)}</button></div>`; };
  return `<div class="td-shelf" role="group" aria-label="Pinned projects" data-key="shelf" data-testid="shelf">${lead}<span class="lbl-s">${icon('pinned', true)}<span class="lbl">Pinned projects</span></span>${pins.map(chip).join('')
    || `<span class="td-shelf-empty" data-testid="shelf-empty">${icon('pin', true)}Nothing pinned yet. Use Pin project on a session to keep its project here.</span>`}${tail}</div>`;
}
