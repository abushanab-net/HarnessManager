// The design's measurements, as tests of their own: what the window must measure to be the Daybook design
// (design/variations/daybook/index.html, with design/variations/shared/IMPLEMENT.md). app.e2e.mjs imports this and
// runs it in the same window; the behaviour of each page stays in that file.
//
// The spec, in the Harness light theme at 1280 × 800:
//   the shell    an 84 px rail on the canvas (the brand tile, six destinations each an icon over its name, the version
//                at the foot), a 60 px top bar (the computer switcher, the search, New session), every control at
//                least 28 px tall
//   the type     Onest; --fs-title 26 (the page's name), --fs-section 16, --fs-body 14, --fs-small 12.5, --fs-key 24;
//                nothing a person reads is under 12 px
//   the head     every page: its stable name, one status sentence, its actions at the right
//   the badges   only for something to act on or watch, with its unit: "N live", "▲ N", "N updates", "N waiting"
// A page worker who redraws a page changes that page's numbers here, in `PARTS`, and nothing in the shell's.

/** Every main page: its address, its stable name, (for a detail page) the name its own h1 carries, and (for a tab of
 *  Library, which has ONE head for its five tabs) what the h1 says instead of the tab's name. */
export const PAGES = [
  ['#home', 'Today'], ['#sessions', 'Sessions'], ['#sessions?list=projects', 'Projects', 'Projects'], ['#accounts', 'Accounts'], ['#usage', 'Usage'], ['#computers', 'Computers'],
  ['#library?tab=mcp', 'MCP servers', null, 'Library'], ['#library?tab=skills', 'Skills', null, 'Library'], ['#library?tab=prompts', 'System prompts', null, 'Library'], ['#library?tab=routes', 'API keys & routing', null, 'Library'], ['#library?tab=apps', 'Apps', null, 'Library'],
  ['#cli', 'CLI reference'], ['#settings', 'Settings'],
  ['#account?name=claude-main', 'Accounts', 'claude-main'], ['#session?profile=claude-main&id=s-main-1', 'Sessions', 'Longhorn backup target for staging'],
];
/** What the top bar's search says it does on each page. */
const FIND = { '#accounts': 'Filter accounts', '#sessions?list=projects': 'Filter projects', '#library?tab=mcp': 'Filter MCP servers', '#library?tab=skills': 'Filter skills' };
/** The rail item lit on a page that is not a destination itself (every other page lights its own name). Computers lights
 *  none: it is reached from the computer switcher, which is marked as the current page instead. */
const LIT = { '#sessions?list=projects': 'Sessions', '#computers': null, '#cli': 'Settings', '#library?tab=mcp': 'Library', '#library?tab=skills': 'Library', '#library?tab=prompts': 'Library', '#library?tab=routes': 'Library', '#library?tab=apps': 'Library' };
/** Library's tab on each of its pages. */
const TAB = { '#library?tab=mcp': 'mcp', '#library?tab=skills': 'skills', '#library?tab=prompts': 'prompts', '#library?tab=routes': 'routes', '#library?tab=apps': 'apps' };
/** Text that may stay under 12 px, each with its reason (the list the 1.10 brief asks for). */
const SMALL_TEXT_ALLOWED = [
  'text.ring-val', // the percentage inside the 36 px week ring, an in-SVG label: 11 px ("100%" at 9.5 px), so it stays inside the 28 px inner circle
];
/** Each page's own parts, as its page worker drew them: [selector, computed property, value]. */
const PARTS = {
  // Today as the Daybook draws it: the greeting 29 px, the totals 22 px, two columns 16 apart with the panel 388 wide, the roster's rows radius 12
  '#home': [['.td-hello h1.title', 'fontSize', '29px'], ['.td-hello .status', 'fontSize', '15px'], ['.td-fig b', 'fontSize', '22px'], ['.td-grid', 'display', 'grid'], ['.td-grid', 'columnGap', '16px'], ['.td-launch', 'width', '388px'],
    ['.td-launch h2', 'fontSize', '18px'], ['.td-unit', 'borderTopLeftRadius', '12px'], ['.td-unit .u-name', 'fontSize', '13.5px'], ['.td-sec h2', 'fontSize', '16px'], ['.td-ask', 'borderTopLeftRadius', '22px']],
  // Accounts as the Daybook draws it: one panel, the columns named once (32 px), a 30 px band per tool, rows of 50 px at
  // least with 20 between their columns, a 34 px mark, the name 14.5 / 700, the limits 18 apart, 36 px buttons, the legend
  '#accounts': [['.a-tools > *', 'height', '30px'], ['.acct-cols', 'height', '32px'], ['.tool-group-header', 'minHeight', '30px'], ['.tool-group-header', 'borderTopLeftRadius', '10px'], ['.acct-row', 'minHeight', '50px'], ['.acct-row', 'columnGap', '20px'],
    ['.acct-row .badge', 'width', '34px'], ['.acct-row .badge', 'borderTopLeftRadius', '12px'], ['.a-name', 'fontSize', '14.5px'], ['.a-name', 'fontWeight', '700'], ['.acct-row .meta', 'fontSize', '12.5px'], ['.acct-row .lims', 'columnGap', '18px'],
    ['.acct-row .state .pill', 'height', '24px'], ['.acct-row .acts .btn', 'height', '36px'], ['.acct-row .acts .btn.icon', 'width', '36px'], ['.a-legend', 'display', 'flex'], ['.a-legend', 'fontSize', '12.5px']],
  '#account?name=claude-main': [['.account-columns', 'display', 'grid'], ['.page-head .btn.tonal', 'height', '36px']],
  // Sessions as the Daybook draws it: the list and its inspector side by side, 16 apart, the inspector 332 wide; one filter line;
  // a 44 px band a group with its name at 15 px, rows 46 px; the inspector's title 17 px
  '#sessions': [['.a-work', 'display', 'grid'], ['.a-work', 'columnGap', '16px'], ['.a-insp', 'width', '332px'], ['.a-insp', 'borderTopLeftRadius', '22px'], ['.a-fbar', 'display', 'flex'], ['.a-fbar .seg > *', 'height', '28px'], ['.a-lh', 'minHeight', '32px'], ['.a-gh', 'minHeight', '44px'],
    ['.a-srow', 'minHeight', '46px'], ['.a-srow', 'padding', '0px 6px 0px 10px'], ['.a-gname', 'fontSize', '15px'], ['.a-srow:not([aria-current]) .a-title b', 'fontWeight', '600'], ['.a-srow[aria-current] .a-title b', 'fontWeight', '700'], ['.a-iname', 'fontSize', '17px'], ['.td-shelf', 'display', 'flex']],
  // Projects (the list of all of them, a view of Sessions): one list in one card, a project a 52 px row
  '#sessions?list=projects': [['.a-plist', 'padding', '8px'], ['.a-prow.head', 'minHeight', '32px'], ['.a-pcard', 'minHeight', '52px'], ['.a-pcard', 'display', 'grid'], ['.a-pname', 'fontWeight', '700']],
  // The session: the conversation with the request under it, and the rail 316 wide at its right, 16 apart
  '#session?profile=claude-main&id=s-main-1': [['.a-sess', 'display', 'grid'], ['.a-sess', 'columnGap', '16px'], ['.a-srail', 'width', '316px'], ['.a-srail', 'borderTopLeftRadius', '22px'], ['.a-conv', 'padding', '0px'], ['.a-chat', 'padding', '16px 22px'], ['.page-head .actions', 'flexWrap', 'nowrap'], ['.a-racts .btn.tonal', 'height', '36px']],
  '#library?tab=routes': [['.b-router-stats b', 'fontSize', '20px'], ['.b-router-stats', 'display', 'grid']],
  // Usage as the Daybook draws it: the totals at 27 / 800 over the days as columns, then three breakdowns 16 apart, a row's bar 10 px
  '#usage': [['.u-panel', 'display', 'flex'], ['.u-totals b', 'fontSize', '27px'], ['.u-totals b', 'fontWeight', '800'], ['.u-totals span', 'fontSize', '12.5px'], ['.u-chart', 'display', 'grid'], ['.u-breaks', 'columnGap', '16px'], ['.u-brow .p', 'fontWeight', '700'], ['svg.u-bar', 'height', '10px'], ['.page-head .seg', 'height', '36px']],
  '#library?tab=apps': [['.b-apps', 'tableLayout', 'fixed'], ['.b-apps td', 'verticalAlign', 'middle']],
  // MCP servers and Skills: ONE line above the matrix, which stays put with the tools' header under it
  '#library?tab=mcp': [['.b-matrix', 'tableLayout', 'fixed'], ['.b-matrix td', 'padding', '10px 8px'], ['.b-matrix th', 'position', 'sticky'], ['.b-matrix th', 'top', '42px'], ['.b-one', 'position', 'sticky'], ['.b-one', 'minHeight', '42px']],
  '#library?tab=skills': [['.b-one', 'display', 'flex'], ['.b-one', 'flexWrap', 'nowrap'], ['.b-one', 'position', 'sticky']],
  '#library?tab=prompts': [['.b-prompt-grid', 'display', 'grid']],
  '#cli': [['.b-cli-grid', 'display', 'grid'], ['.b-cli-row', 'display', 'grid']],
  // Settings as the Daybook draws it: the list of sections 218 wide (a section 36 px, with its mark and its count), 16 from the chosen
  // section's panel; a row at least 58 px, its control at the right; a switch 44 wide
  '#settings': [['.set', 'gridTemplateColumns', '218px 934px'], ['.set', 'columnGap', '16px'], ['.set-find', 'height', '36px'], ['.set-nav a', 'height', '36px'], ['.set-nav a .n', 'fontSize', '12.5px'], ['.set-pane', 'padding', '6px 8px 10px'], ['.pane-head h2', 'fontSize', '18px'], ['.pane-head h2', 'fontWeight', '800'],
    ['.srow', 'minHeight', '58px'], ['.srow .what b', 'fontWeight', '700'], ['.srow .what p', 'fontSize', '12.5px'], ['.sw > i', 'width', '44px']],
  // Computers: a breadcrumb over the name; the computers as one table (a head line, a row a computer); the two ways to sync a row each, over the switches
  '#computers': [['.crumb', 'fontSize', '13px'], ['.pctab', 'padding', '6px 8px 10px'], ['.pctab .thead', 'display', 'grid'], ['.pc', 'display', 'grid'], ['.pc', 'minHeight', '54px'], ['.pc-n', 'fontWeight', '700'], ['.ways', 'display', 'grid'], ['.way', 'minHeight', '68px'], ['.way', 'display', 'grid'], ['.way > svg', 'width', '18px'], ['.pane-head h2', 'fontSize', '18px'], ['.srow', 'minHeight', '58px'], ['.sw > i', 'width', '44px']],
};

export async function designTests({ test, exec, nav, $, click, waitFor, assert, page, shot }) {
  /** Open a page and wait until it is the one drawn. */
  const open = async (hash) => {
    await nav(hash);
    await waitFor(() => exec("return import('./core.js').then((c) => c.S.drawn === location.hash)"), hash + ' drawn');
  };

  await test('design: the shell is the Daybook drawing: an 84 px rail with its six destinations in order, a 60 px top bar, controls at least 28 px tall', async () => {
    await open('#accounts');
    await $('[data-testid=accounts-table]');
    await page.mouse.move(640, 600); // no hover colour on what is measured
    const d = await exec(`
      const cs = (e) => getComputedStyle(e), q = (s) => document.querySelector(s), box = (s) => q(s).getBoundingClientRect(), px = (n) => Math.round(n * 2) / 2;
      const rail = cs(q('aside.rail')), top = cs(q('.topbar')), on = q('.nav a.active'), item = q('[data-testid=nav-home]'), tile = q('.brand-box'), sw = q('[data-testid=computer-switch]'), go = q('[data-testid=new-session]');
      const find = q('#find'), ver = q('[data-testid=nav-version]'), chip = cs(q('#live-strip'));
      return {
        frame: cs(q('.frame')).backgroundColor, railBg: rail.backgroundColor, topBg: top.backgroundColor, sheetBg: cs(q('.sheet')).backgroundColor,
        rail: [box('aside.rail').width, rail.paddingTop, rail.paddingBottom, rail.borderRightWidth],
        top: [box('.topbar').height, top.paddingLeft, top.paddingRight, top.borderBottomWidth],
        brand: [px(tile.getBoundingClientRect().width), px(tile.getBoundingClientRect().height), cs(tile).borderTopLeftRadius, cs(tile).backgroundColor, box('#brand-mark').width],
        brandSub: q('#brand-sub').textContent, switcher: [sw.contains(q('#brand-sub')), px(sw.getBoundingClientRect().height), cs(sw).borderTopLeftRadius, sw.getAttribute('aria-haspopup'), px(box('#brand-sub').height)],
        labels: [...document.querySelectorAll('aside.rail a[data-nav]')].map((a) => a.querySelector('.nav-label').textContent.trim()),
        item: [px(item.getBoundingClientRect().width), px(item.getBoundingClientRect().height), cs(item).borderTopLeftRadius, cs(item).fontSize, cs(item).fontWeight, cs(item).flexDirection, px(item.querySelector('.nav-icon').getBoundingClientRect().width)],
        active: [cs(on).backgroundColor, cs(on).color, cs(on).fontWeight, on.querySelector('.nav-label').textContent.trim(), on.getAttribute('aria-current'), cs(on).boxShadow.includes('inset')],
        fits: [...document.querySelectorAll('aside.rail a[data-nav] .nav-label')].every((l) => l.scrollWidth <= l.clientWidth),
        newSession: [px(go.getBoundingClientRect().height), cs(go).backgroundColor, go.textContent.trim(), go.getBoundingClientRect().right <= box('.topbar').right],
        version: [cs(ver).fontSize, /^v\\d+\\.\\d+\\.\\d+/.test(ver.textContent), px(q('aside.rail').getBoundingClientRect().bottom - ver.getBoundingClientRect().bottom)],
        search: [px(box('.search-box').width), px(box('.search-box').height), cs(q('.search-box')).borderTopLeftRadius, find.placeholder, find.scrollWidth <= find.clientWidth, cs(q('.search-box .kbd')).fontSize],
        chip: [chip.height, chip.borderTopLeftRadius, chip.fontSize, chip.fontWeight], fresh: cs(q('#fresh')).fontSize,
        iconBtn: [...document.querySelectorAll('.topbar .icon-btn')].map((b) => [px(b.getBoundingClientRect().width), px(b.getBoundingClientRect().height), cs(b).borderTopLeftRadius].join()),
        // every control of the shell that is on screen, with a height under 28 px
        low: [...document.querySelectorAll('aside.rail a[href], aside.rail button, aside.rail [role=button], .topbar a[href], .topbar button, .topbar input')]
          .filter((e) => e.getBoundingClientRect().height > 0 && e.getBoundingClientRect().height < 28).map((e) => (e.dataset.testid || e.className) + ' ' + e.getBoundingClientRect().height),
        font: cs(document.body).fontFamily, onest: document.fonts.check('14px "Onest"'), mark: [document.querySelectorAll('#brand-mark svg path').length, !!q('#brand-mark svg linearGradient')],
        wide: document.documentElement.scrollWidth <= innerWidth && q('.topbar').scrollWidth <= q('.topbar').clientWidth,
      };`);
    assert.equal(d.frame, 'rgb(229, 230, 238)', 'the canvas');
    assert.equal(d.railBg, 'rgb(229, 230, 238)', 'the rail is on the canvas');
    assert.equal(d.topBg, 'rgba(0, 0, 0, 0)', 'the top bar sits on the canvas');
    assert.equal(d.sheetBg, 'rgba(0, 0, 0, 0)', 'an open page: cards sit on the canvas');
    assert.deepEqual(d.rail, [84, '14px', '12px', '0px'], 'the rail: 84 px, padded 14 above and 12 below, no line at its right');
    assert.deepEqual(d.top, [60, '4px', '24px', '0px'], 'the top bar: 60 px, padded 4 / 24, no line under it');
    assert.deepEqual(d.brand, [44, 44, '15px', 'rgb(87, 70, 219)', 26], 'the brand tile: 44 × 44, radius 15, the accent, the mark 26');
    const computer = await exec("return import('./core.js').then((c) => c.S.state.computer)");
    assert.equal(d.brandSub, computer, 'the computer switcher says this computer\'s name');
    assert.deepEqual(d.switcher.slice(0, 4), [true, 36, '12px', 'menu'], 'the switcher: a 36 px button that opens a menu');
    assert.ok(d.switcher[4] <= 22, 'its name on one line: ' + d.switcher[4]);
    assert.deepEqual(d.labels, ['Today', 'Sessions', 'Accounts', 'Usage', 'Library', 'Settings'], 'the destinations, in the drawing\'s order');
    assert.deepEqual(d.item, [66, 58, '16px', '12px', '600', 'column', 20], 'an item: 66 × 58, radius 16, a 20 px icon over its name at 12 / 600');
    assert.ok(d.fits, 'no name in the rail is cut off');
    assert.deepEqual(d.active, ['rgb(219, 220, 231)', 'rgb(58, 44, 163)', '700', 'Accounts', 'page', true], 'the lit item: pressed into a well, bold, in the accent ink, and named to a screen reader');
    assert.deepEqual(d.newSession.slice(0, 3), [36, 'rgb(87, 70, 219)', 'New session'], 'New session: the primary button of the top bar');
    assert.ok(d.newSession[3] && d.wide, 'the top bar holds everything: nothing scrolls sideways');
    assert.deepEqual(d.version.slice(0, 2), ['12px', true], 'the version, in 12 px');
    assert.ok(d.version[2] <= 14, 'at the foot of the rail: ' + d.version[2]);
    assert.deepEqual(d.search.slice(0, 3), [460, 38, '999px'], 'the search: a 460 × 38 well, round');
    assert.equal(d.search[3], 'Filter accounts', 'it says what it does on this page');
    assert.ok(d.search[4], 'and its words are never cut off');
    assert.equal(d.search[5], '12px', 'its key hint (/) in 12 px');
    assert.deepEqual(d.chip, ['28px', '999px', '12.5px', '600'], 'the live pill: 28 px, round, 12.5 / 600');
    assert.equal(d.fresh, '12.5px', 'limits read … ago, in the small text');
    assert.deepEqual(d.iconBtn, ['36,36,12px', '36,36,12px'], 'the refresh and tour buttons: 36 × 36, radius 12');
    assert.deepEqual(d.low, [], 'every control of the shell is at least 28 px tall');
    assert.ok(d.font.includes('Onest') && d.onest, 'Onest loaded');
    assert.deepEqual(d.mark, [7, false], 'the Interlocking H on the brand tile, in one colour');
    // the smallest window the design is checked at: the bar holds everything, the rail holds its items, nothing scrolls sideways
    await page.setViewportSize({ width: 1100, height: 720 });
    try {
      const n = await exec(`const q = (s) => document.querySelector(s), t = q('.topbar'), w = q('.workspace'), r = q('aside.rail');
        return [innerWidth, innerHeight, document.documentElement.scrollWidth <= innerWidth, t.scrollWidth <= t.clientWidth, w.scrollWidth <= w.clientWidth, q('[data-testid=new-session]').getBoundingClientRect().right <= innerWidth,
          q('.search-box').getBoundingClientRect().width >= 180, r.scrollHeight <= r.clientHeight, q('[data-testid=nav-version]').getBoundingClientRect().bottom <= innerHeight];`);
      assert.deepEqual(n, [1100, 720, true, true, true, true, true, true, true], 'at 1100 × 720: no sideways scroll, New session inside the bar, the search at least 180 wide, the rail whole down to the version');
    } finally { await page.setViewportSize({ width: 1280, height: 800 }); }
  });

  await test('design: the type scale, the page head and the shared parts measure as the drawings set them', async () => {
    await open('#accounts');
    await $('[data-testid=accounts-table]');
    await page.mouse.move(640, 600);
    const d = await exec(`
      const cs = (e) => getComputedStyle(e), q = (s) => document.querySelector(s), root = cs(document.documentElement);
      const body = cs(q('.page-body')), head = q('.page-head'), h1 = cs(q('.page-head h1.title')), st = cs(q('.page-head .status')), btn = q('.page-head .btn:not(.tonal)'), pri = q('[data-testid=new-session]'), ton = q('.page-head .btn.tonal');
      return {
        tokens: ['--fs-title', '--fs-section', '--fs-body', '--fs-small', '--fs-key'].map((t) => root.getPropertyValue(t).trim()),
        body: [cs(document.body).fontSize, cs(document.body).fontFamily.split(',')[0].replace(/"/g, '')],
        pad: [body.paddingTop, body.paddingRight, body.paddingBottom, body.paddingLeft, body.rowGap],
        head: [cs(head).minHeight, cs(head).alignItems, head === q('.page-body').firstElementChild],
        h1: [h1.fontSize, h1.fontWeight, h1.fontFamily.split(',')[0].replace(/"/g, ''), h1.lineHeight], status: [st.fontSize, st.color, st.lineHeight, st.whiteSpace],
        right: Math.abs(q('.page-head .actions').getBoundingClientRect().right - (q('.page-body').getBoundingClientRect().right - parseFloat(body.paddingRight))),
        btn: [Math.round(btn.getBoundingClientRect().height), cs(btn).borderTopLeftRadius, cs(btn).fontSize, cs(btn).fontWeight], primary: [cs(pri).backgroundColor, document.querySelectorAll('.btn.primary').length, document.querySelectorAll('.page-head .btn.primary').length], tonal: [cs(ton).backgroundColor, cs(ton).color, ton.textContent.trim(), document.querySelectorAll('.page-head .btn.tonal').length],
        panel: [cs(q('.a-table')).borderTopLeftRadius, cs(q('.a-table')).backgroundColor],
      };`);
    assert.deepEqual(d.tokens, ['26px', '16px', '14px', '12.5px', '24px'], 'the scale: title 26, section 16, body 14, small 12.5, key 24');
    assert.deepEqual(d.body, ['14px', 'Onest'], 'body 14 px Onest');
    assert.deepEqual(d.pad, ['4px', '24px', '24px', '4px', '16px'], 'the page: 4 / 24 / 24 / 4 around (the rail and the top bar are its other margins), its parts 16 apart');
    assert.deepEqual(d.head, ['44px', 'center', true], 'the head comes first, 44 px at least');
    assert.deepEqual(d.h1, ['26px', '800', 'Onest', '30px'], 'the page\'s name: Onest 26 / 800');
    assert.deepEqual(d.status, ['14px', 'rgb(80, 75, 91)', '20px', 'nowrap'], 'the status sentence: 14 px, one line');
    assert.ok(d.right < 1, 'the actions sit at the right edge: ' + d.right);
    assert.deepEqual(d.btn, [36, '12px', '13.5px', '600'], 'a button: 36 px, radius 12, 13.5 / 600');
    assert.deepEqual(d.primary, ['rgb(87, 70, 219)', 1, 0], 'one primary button in the window, in the accent: New session in the top bar, none in the page');
    assert.deepEqual(d.tonal, ['rgb(229, 225, 250)', 'rgb(58, 44, 163)', 'Add account', 1], 'the page\'s own action is tonal: the soft accent with the accent ink');
    assert.deepEqual(d.panel, ['22px', 'rgb(240, 241, 247)'], 'panels: radius 22, the panel tone');
    // Add account is a dialog over the list
    await click('[data-testid=add-account]');
    const dlg = await exec("const m = document.querySelector('.modal-card'), s = getComputedStyle(m); return { radius: s.borderTopLeftRadius, width: m.getBoundingClientRect().width, bg: s.backgroundColor, kind: getComputedStyle(document.querySelector('.kind-pick-card.active')).backgroundColor, tool: getComputedStyle(document.querySelector('.tool-pick-card.active')).backgroundColor, name: getComputedStyle(document.querySelector('.tool-pick-card.active :is(b, .tool-pick-name)')).color, field: getComputedStyle(document.querySelector('.modal-card .form-field input')).height };");
    assert.equal(dlg.radius, '22px', 'a dialog: radius 22');
    assert.equal(dlg.width, 640, 'the dialog is 640 wide');
    assert.equal(dlg.bg, 'rgb(240, 241, 247)', 'a panel over the scrim');
    assert.equal(dlg.kind, 'rgb(219, 220, 231)', 'the chosen kind pressed into a well');
    assert.equal(dlg.tool, 'rgb(219, 220, 231)', 'the chosen tool pressed into a well');
    assert.equal(dlg.name, 'rgb(58, 44, 163)', 'and its name in the accent ink');
    assert.equal(dlg.field, '36px', 'a field of a dialog: 36 px');
    await exec("document.querySelector('[data-act=dialog-close]').click()");
    // an account's page: the readout tiles, the tabs, the avatar
    await open('#account?name=claude-main');
    await $('.account-stat');
    const a = await exec(`
      const cs = (el) => getComputedStyle(el), q = (s) => document.querySelector(s), box = (s) => q(s).getBoundingClientRect();
      const panel = cs(q('.panel-card')), pt = cs(q('.panel-title')), stat = cs(q('.account-stat')), sb = cs(q('.account-stat > b'));
      return { panel: [panel.borderTopLeftRadius, panel.paddingTop, panel.paddingLeft, panel.rowGap], title: [pt.fontSize, pt.fontWeight],
        stat: [stat.borderTopLeftRadius, stat.paddingTop, stat.paddingLeft], statB: [sb.fontWeight, sb.fontSize], statGap: cs(q('.account-stats')).columnGap,
        tab: cs(q('.page-tabs .filter-chip.active')).color, avatar: [box('.account-avatar').width, cs(q('.account-avatar')).borderTopLeftRadius], back: q('.back-chip').textContent.trim() };`);
    assert.deepEqual(a.panel, ['22px', '18px', '20px', '12px'], 'panels: radius 22, padding 18 / 20, parts 12 apart');
    assert.deepEqual(a.title, ['16px', '700'], 'panel titles 16 / 700');
    assert.deepEqual(a.stat, ['14px', '12px', '12px'], 'readout tiles: radius 14 (a tile inside a panel), padding 12: ' + a.stat);
    assert.deepEqual(a.statB, ['700', '20px'], 'readout values 20 / 700 at 1280 (the page is its wide one beside the narrow rail): ' + a.statB);
    assert.equal(a.statGap, '10px', '10 px between tiles');
    assert.equal(a.tab, 'rgb(58, 44, 163)', 'the current tab in the accent ink');
    assert.deepEqual(a.avatar, [44, '14px'], 'the avatar 44, radius 14: ' + a.avatar);
    assert.equal(a.back, '← Accounts', 'a detail page keeps its back line');
  });

  await test('design: every page shows its stable name and one status sentence, names the window, and takes the focus', async () => {
    const off = []; // each page's own parts that do not measure as drawn, all of them in one report
    for (const [hash, name, own, h1Name = name] of PAGES) {
      await exec("document.getElementById('find').blur()");
      await open(hash);
      const d = await exec(`const q = (s) => document.querySelector(s), h1 = q('#sheet .page-head h1.title'), st = q('#sheet [data-testid=page-status]'), on = q('aside.rail a[data-nav].active .nav-label'), tab = q('#sheet [data-testid=lib-tabs] [aria-current=page]');
        return { h1s: document.querySelectorAll('#sheet h1').length, title: h1 && h1.textContent.trim(), status: st && st.textContent.trim(), lines: st && Math.round(st.getBoundingClientRect().height / parseFloat(getComputedStyle(st).lineHeight)),
          doc: document.title, focus: document.activeElement && document.activeElement.id, lit: on && on.textContent.trim(), lits: document.querySelectorAll('aside.rail a[aria-current=page]').length, pc: q('#computer').getAttribute('aria-current'),
          tab: tab && tab.dataset.testid, tabs: document.querySelectorAll('#sheet [data-testid=lib-tabs] a').length, strip: q('#subnav').hidden, wide: document.documentElement.scrollWidth <= innerWidth && q('.workspace').scrollWidth <= q('.workspace').clientWidth,
          find: q('#find').placeholder, back: !!q('#sheet .back-chip'),
          first: q('#sheet .page-body').firstElementChild.className, pad: getComputedStyle(q('#sheet > .page-body')).padding, gap: getComputedStyle(q('#sheet > .page-body')).rowGap };`);
      assert.equal(d.h1s, 1, `${hash}: one h1`);
      assert.equal(d.doc, `${name} · Harness Manager`, `${hash}: the window's title`);
      const lit = hash in LIT ? LIT[hash] : name;
      assert.equal(d.lit, lit, `${hash}: its destination is lit in the rail`);
      assert.equal(d.lits, lit ? 1 : 0, `${hash}: and no other`);
      assert.equal(d.pc, hash === '#computers' ? 'page' : null, `${hash}: the computer switcher is the current page on Computers only`);
      assert.deepEqual([d.tab, d.tabs], TAB[hash] ? ['lib-tab-' + TAB[hash], 5] : [null, 0], `${hash}: Library's five tabs on its pages only, this one chosen`);
      assert.ok(d.strip, `${hash}: the tabs are part of the page, under its head; the strip under the top bar stays empty`);
      assert.ok(d.wide, `${hash}: nothing scrolls sideways`);
      assert.equal(d.focus, 'sheet', `${hash}: the page has the keyboard focus`);
      assert.equal(d.find, FIND[hash] || 'Search sessions', `${hash}: the search box says what it does here`);
      assert.deepEqual([d.pad, d.gap], ['4px 24px 24px 4px', '16px'], `${hash}: the page padded 4 / 24 / 24 / 4, its parts 16 apart`);
      assert.ok(d.status && d.status.length > 8, `${hash}: a status under the name: ${d.status}`);
      if (own) {
        // a detail page: the back line, then the item's own name
        assert.ok(d.back && d.title.includes(own), `${hash}: its own name after a back line: ${d.title}`);
      } else {
        // Today greets instead: its name is in the rail and the window's title
        if (hash === '#home') assert.ok(/^Good (morning|afternoon|evening)$/.test(d.title), `${hash}: the greeting: ${d.title}`);
        else assert.equal(d.title, h1Name, `${hash}: its stable name (Library's tabs share the one head, "Library")`);
        assert.ok(d.first.includes('page-head'), `${hash}: the head comes first`);
        assert.ok(/[.…]$/.test(d.status), `${hash}: the status is a sentence: ${d.status}`);
        assert.equal(d.lines, 1, `${hash}: one line of status`);
      }
      for (const [sel, prop, v] of PARTS[hash] || []) {
        const got = await exec(`const e = document.querySelector(${JSON.stringify(sel)}); return e ? getComputedStyle(e)[${JSON.stringify(prop)}] : 'missing';`);
        if (got !== v) off.push(`${hash}: ${sel} ${prop} is ${got}, drawn ${v}`);
      }
      const cards = await exec("const c = [...document.querySelectorAll('#sheet .panel-card, #sheet .a-grp, #sheet .card')]; return [c.length, [...new Set(c.map((x) => getComputedStyle(x).borderTopLeftRadius))].join()]");
      if (!(cards[0] > 0 && cards[1] === '22px')) off.push(`${hash}: drawn in panels with 22 px corners: ${cards}`);
      // every main page in the light theme, for review (app.e2e.mjs takes the dark ones as 17-… and 18-dark-…)
      await shot('20-light-' + (own ? name.toLowerCase() + '-detail' : name.toLowerCase().replace(/[^a-z]+/g, '-')));
    }
    assert.ok(!off.length, 'parts that do not measure as drawn: ' + off.join(' | '));
  });

  await test('design: no text a person reads is under 12 px on any main page', async () => {
    /** Every element on screen that holds text of its own, with its computed size: those under 12 px, and how many were read. */
    const scan = () => exec(`const allowed = arguments[0], out = []; let read = 0;
        for (const el of document.querySelectorAll('.frame *')) {
          const r = el.getBoundingClientRect();
          if (!r.width || !r.height || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) continue;
          const fs = parseFloat(getComputedStyle(el).fontSize);
          read++;
          if (fs < 12 && !allowed.some((a) => el.matches(a))) out.push(fs + 'px ' + el.tagName.toLowerCase() + '.' + String(el.className.baseVal ?? el.className).trim().replace(/\\s+/g, '.') + ' "' + el.textContent.trim().slice(0, 30) + '"');
        }
        return [[...new Set(out)], read];`, [SMALL_TEXT_ALLOWED]);
    // the measure itself, first: a line of 11 px text put on the page is found
    await open('#home');
    await exec("document.querySelector('#sheet .page-body').insertAdjacentHTML('beforeend', '<span id=\"probe-11\" style=\"font-size:11px\">eleven</span>')");
    assert.deepEqual((await scan())[0], ['11px span. "eleven"'], 'the measure finds small text');
    await exec("document.getElementById('probe-11').remove()");
    for (const [hash] of PAGES) {
      await open(hash);
      const [small, read] = await scan();
      assert.ok(read > 30, `${hash}: the page's text was measured (${read} elements)`);
      assert.deepEqual(small, [], `${hash}: text under 12 px`);
    }
  });

  await test('design: a sidebar badge appears only for something to act on or watch, with its unit', async () => {
    await open('#home');
    const r = await exec(`return import('./core.js').then(async (c) => {
      const q = (id) => { const e = document.getElementById(id); return e.hidden ? null : e.textContent.trim(); }, out = {};
      const keep = c.S.state, soon = Date.now() + 3600e3, p = keep.profiles.find((x) => x.harness === 'claude');
      const acct = (o) => ({ ...p, running: [], kind: 'subscription', identity: { ...p.identity, logged_in: true, needs_login: false }, quota: null, ...o });
      // nothing running, nothing to act on: no badge at all
      c.S.state = { ...keep, profiles: [acct({})] }; c.redrawLive(); c.redrawAttention(); c.setAppUpdates(0);
      out.none = [q('n-live'), q('n-attention'), q('apps-count'), document.getElementById('live-strip').hidden];
      // two sessions running; a login expired, one never made, a limit used up; an API key and a limit already reset do not count
      c.S.state = { ...keep, profiles: [acct({ running: [{ pid: 1 }, { pid: 2 }] }), acct({ identity: { ...p.identity, logged_in: true, needs_login: true } }), acct({ identity: { ...p.identity, logged_in: false } }),
        acct({ quota: { tiers: [{ id: 'week', label: 'Week', used: 100, resets_at: soon }] } }), acct({ kind: 'api_key', identity: { ...p.identity, logged_in: false } }),
        acct({ quota: { tiers: [{ id: 'week', label: 'Week', used: 100, resets_at: Date.now() - 1000 }, { id: 'session', label: '5-hour', used: 99.4, resets_at: soon }] } })] };
      c.redrawLive(); c.redrawAttention(); c.setAppUpdates(1);
      out.some = [q('n-live'), q('n-attention'), q('apps-count'), document.querySelector('#live-strip .live-n').textContent];
      out.titles = [document.getElementById('n-attention').title, !!document.querySelector('#n-attention svg')];
      c.setAppUpdates(3); out.updates = q('apps-count');
      c.S.state = keep;
      await c.loadState(); c.setAppUpdates(keep.app_updates || 0);
      // what the sidebar reads besides: the items' names, and nothing else
      out.rest = [...document.querySelectorAll('aside.rail a[data-nav]')].map((a) => [...a.childNodes].filter((n) => !(n.nodeType === 1 && n.classList.contains('badge'))).map((n) => n.textContent).join('').trim());
      out.gone = ['today-cost', 'n-projects', 'n-accounts', 'n-mcp', 'n-skills', 'n-apps'].filter((id) => document.getElementById(id));
      return out; })`);
    assert.deepEqual(r.none, [null, null, null, true], 'nothing to act on or watch: no badge, no live chip');
    assert.deepEqual(r.some, ['2 live', '3', '1 update', '2 live'], 'Sessions "2 live", Accounts 3 that need attention, Library "1 update" (the unit is there for a screen reader; the eye gets the number)');
    assert.deepEqual(r.titles, ['3 accounts need attention', true], 'the Accounts badge: the ▲ and, on hover, what the number counts');
    assert.equal(r.updates, '3 updates');
    assert.deepEqual(r.rest, ['Today', 'Sessions', 'Accounts', 'Usage', 'Library', 'Settings'], 'no cost beside Today, no bare count beside a destination');
    assert.deepEqual(r.gone, [], 'the old counts are gone');
  });
}
