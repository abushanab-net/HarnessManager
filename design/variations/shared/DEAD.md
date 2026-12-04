# Code the Daybook redesign left without a caller or a screen

Nothing here was deleted. Each row is code that no longer has a caller or a screen after a phase of the redesign, kept
so the owner can decide what goes. Line numbers are those of the phase that added the row.

## Phase 1: foundation and shell

| file:line | symbol or selector | kind | why it has no caller or screen now | what removing it would also remove |
| --- | --- | --- | --- | --- |
| app/ui/core.js:588 | `FOLD_KEY` | constant | The rail has no folds: the Setup pages are Library's tabs and the pinned projects left the rail. | The `hm.nav.shut` key in localStorage is no longer read (a saved value stays on the computer, unused). |
| app/ui/core.js:589 | `shutFolds` | function | Only `setFold` and `restoreFolds` call it. | Nothing else. |
| app/ui/core.js:590 | `setFold` | function | It looks for `[data-fold=…]`, which no markup has now, and returns at once. | Nothing a person sees. Go with `restoreFolds` and the `nav-fold` action. |
| app/ui/core.js:598 | `restoreFolds` | exported function | Still called at start (app/ui/app.js:68) but does nothing without a fold. | The call and the import in app/ui/app.js:3 and :68. |
| app/ui/core.js:599 | `action('nav-fold')` | action handler | No element carries `data-act="nav-fold"`. | Nothing else. |
| app/ui/core.js:217 | the two lines that open a fold around the lit item (`.nav-sublist`) | statements in `renderNow` | No `.nav-sublist` exists in the rail. | Nothing else. |
| app/ui/core.js:46 | `chip` (`[data-fold=nav-pins]`) in `drawPins` | local variable and its branch | The fold chip of the pins is not in the markup; the branch is skipped. | Nothing; `drawPins` itself is alive (it fills `S.pins`, fires `hm:pins` and draws the unseen `#nav-pins`). |
| app/ui/index.html:59 | `#nav-pins` (`data-testid="nav-pins"`) | hidden element | The pinned projects have no place in the shell yet; the holder keeps `drawPins`, the lit pin and unpinning (`pin-off`) working until phase 2 or 3 gives them a shelf. | The tests of pinning in e2e/app.e2e.mjs read it; remove only when a shelf replaces it. |
| app/ui/app.css:387 | `.nav-subitem`, `.nav-subitem.active`, `.nav-subitem .unpin` | CSS rules | Only the markup inside the hidden `#nav-pins` uses them. | The look of a pin row, if a later phase shows that markup as it is. |
| app/ui/app.css:390 | `.nav-sublist` | CSS rule | The Setup list is gone from the rail. | Nothing else. |
| app/ui/app.css:392 | `.nav-fold-chip` (and `.shut`, `::before`) | CSS rules | No fold chip in the markup. | Nothing else. |
| app/ui/app.css:421 | `.status-chip`, `.status-chip .cdot` | CSS rules | The computers chip and the live chip were `.status-chip`; the switcher is a `.btn` and the live chip a `.pill`. | Nothing else in app/ui uses the class. |
| app/ui/app.css:424 | `.live-dot` | CSS rule | The live chip shows a play icon now. | Nothing else. |
| app/ui/app.css:334 | `.brand-text b` (also in the `vg` rule at :335) | selectors | The rail shows the brand tile only; the product name is the tile's label. | Nothing else. |
| app/ui/index.html:45 | `.cmd-label` | class on a screen-reader-only span | Its rules were in pages-palette.css (shown beside the key at wide widths); the words are now always for screen readers (`.b-sr`). | Nothing; the span's text is the button's accessible name together with `aria-label`. |
| app/ui/routing.js:5 | `go` | unused import | Its only use was `view('usage')` redirecting to Accounts; Usage is a view of its own now (app/ui/accounts.js). | Nothing else. |
| app/ui/computers.js (`drawChip`) | the "N computers" words inside `#pcs` | markup | The chip is a row of dots inside the switcher; its words are kept for a screen reader and tests, clipped from sight. | The count read by assistive technology. |

## Phase 2: Today

Today's roster (the New session panel) replaces the accounts runway table and the selected-route strip under it. The
old drawing is kept whole in `runwayCard`, which nothing calls.

| file:line | symbol or selector | kind | why it has no caller or screen now | what removing it would also remove |
| --- | --- | --- | --- | --- |
| app/ui/home.js:500 | `runwayCard` | function | The 1.10 accounts runway (table, window and legend picks, tool filter) with the selected-route strip; `draw` builds the roster instead and never calls it. | Every row below marked "only `runwayCard`"; `data-testid` `horizon`, `route`, `window-pick`, `legend`, `lane-start-NAME`. |
| app/ui/home.js:167 | `runwayRow` | function | Only `runwayCard` calls it. | `limitsCell`, `laneCell`, and the table's use of `quotaChips` (the panel still calls `quotaChips`). |
| app/ui/home.js:119 | `limitsCell` | function | Only `runwayRow`. The roster draws limits with `blockMeter`. | `bar`, `toneOf`, `shortName`, and the imports `limitSlots`, `roomCls`, `roomText` (app/ui/home.js:13). |
| app/ui/home.js:133 | `laneCell` | function | Only `runwayRow`: the lane from now to +7 d with its reset tick and striped stretch. | `HORIZON` (app/ui/home.js:29) and the `#starve-stripe` pattern (app/ui/index.html:19). |
| app/ui/home.js:115 | `bar` | function | Only `limitsCell`. | Nothing else. |
| app/ui/home.js:113 | `toneOf` | function | Only `limitsCell`. | Nothing else. |
| app/ui/home.js:96 | `shortName` | function | Only `limitsCell`. | Nothing else (`longName` beside it is alive: Needs attention uses it). |
| app/ui/home.js:64 | `readouts` | function | The head's three readouts are the totals of `figures` now (same `kpi-*` test ids). | Nothing else. |
| app/ui/home.js:22 | `WINDOWS` and the `'5h'` / `'week'` branches of `st.windowMode` (home.js:109, :110, :134, :150) | constant and branches | The window choice belonged to the runway's lanes; `st.windowMode` is always `'both'` now. | The `home-window-menu` action. |
| app/ui/home.js:521 | `action('home-range')` | action handler | The range is a menu (`home-range-menu`); no element carries `data-act="home-range"`. | Nothing else. |
| app/ui/home.js:523 | `action('home-use-tool')` | action handler | The recommendation's tool is a menu (`home-use-menu`). | Nothing else. |
| app/ui/home.js:546 | `action('home-window-menu')` | action handler | Its button is in `runwayCard` only. | Nothing else. |
| app/ui/home.js:550 | `action('home-legend')` | action handler | Its button is in `runwayCard` only; the roster says each state in words, so it has no legend. | The `.ov-legend` rules. |
| app/ui/home.js:15 | `pageHead`, `seg` | unused imports | Today's head is its own (`hello`: the greeting, the status, the totals); its segmented choices use `segOf`. | Nothing else. |
| app/ui/app.css:835 | `.route-inspector-bar`, `.route-chain`, `.route-node`, `.route-arrow`, `.route-label`, `.route-live`, `.route-muted`, `.route-open`, `.route-right` (and `.route-inspector-bar` at :1243) | CSS rules | Only the route strip in `runwayCard` uses them (the routing page's classes are `route-add`, `route-head`, `route-remove`). | The moving pulse of a live route (`.live-pulse-dot`, app.css:803), if nothing else shows it. |
| app/ui/settings.js:42 | the "Moving routes" row (setting `moving_routes`) | setting with a stale subject | Its words name "the live routes on the Overview", which no screen draws now. The setting still works: off sets `data-motion="still"` (app/ui/core.js:316), which stops every animation (app.css:135, :1298). | The row, core.js:316, the `[data-motion]` rules, and the backend field `moving_routes` with its default and test (crates/core/src/ctx.rs:44, :114, :190). Renaming it "Animations" would keep what it does. |
| app/ui/pages-overview.css:7 | `.ov-readouts` | CSS rules | Only `readouts`. | Nothing else. |
| app/ui/pages-overview.css:14 | `.ov-deck`, `.ov-plan`, `.ov-use`, `.ov-who`, `.ov-why`, `.ov-runner`, `.ov-list` | CSS rules | The three-card deck (Use next, Needs attention, Running now) is the two columns of `.td-grid`. | Nothing else (`.ov-prefer`, `.ov-item`, `.ov-empty`, `.ov-count` between them are still drawn). |
| app/ui/pages-overview.css:52 | `.ov-runway`, `.ov-tbl-head`, `.ov-picks`, `.ov-table` and its cells, `.ov-axis`, `.ov-lims`, `.ov-lim`, `.ov-more`, `.ov-unread`, `svg.ov-bar`, `svg.ov-lane`, `#starve-stripe line`, `.ov-verdict`, `.ov-verdict-note`, `.ov-table .ov-quota-chips`, `.ov-legend` | CSS rules | Only markup made by `runwayCard` and its helpers. | Nothing else (`.ov-quota-chips` itself is still drawn in the panel). |
| app/ui/pages-overview.css:112 | the `.ov-table` and `.ov-deck` lines of the two `@container sheet` rules | CSS rules | Their subjects are not drawn. | Nothing; the `.ov-lower` line of the second rule is alive. |
| app/ui/projects.js:143 | the toast "Pinned to the sidebar" of `project-pin` (also the titles at :40, :148, :179) | words | The pins are Today's shelf now, not the sidebar. Left for phase 3, which owns Projects. | Nothing. |
| app/ui/index.html:59 | `#nav-pins` (see phase 1) | hidden element | Still unseen. Today's shelf draws from `S.pins` on its own (`shelf-KEY` test ids), so the holder is no longer what keeps unpinning reachable. | The rail test that reads it. |

Tests whose subject has no screen now (their assertions were replaced by the roster's, none dropped silently): the window
choice of the runway (`window-pick`, "Week and 5-hour"), the legend, the "+N" mark of limits past the third (the panel
says them in words once the account is picked: `more-NAME`), the 48 px table row (a roster row is one height, about
41 px), and the selected route naming its computers (`route`, in the test that runs only with `HRM_E2E_SYNC`).

## Phase 3: Sessions, the session page, Projects folded into Sessions

Projects is a view of Sessions now. `#projects` becomes `#sessions` (grouped by project); the list of every project
with its numbers is `#sessions?list=projects`, drawn by `projectsPage`, which Sessions' view calls.

| file:line | symbol or selector | kind | why it has no caller or screen now | what removing it would also remove |
| --- | --- | --- | --- | --- |
| app/ui/projects.js:70 | `view('projects', projectsPage)` | view registration | `redirectOld` (app/ui/core.js) rewrites every `#projects` address before the page is read, so no address reaches this view. | Nothing; `projectsPage` itself is alive (app/ui/sessions.js calls it for `list=projects`). |
| app/ui/projects.js:12 | `pageHead` | unused import | The list's head is a detail head with the line back to Sessions (`detailHead`). | Nothing else. |
| app/ui/resume.js:6 | `ic` | unused import | The Resume here dialog draws its icons with `icon`. | Nothing else. |
| app/ui/index.html:59 | `#nav-pins` (see phases 1 and 2) | hidden element | Still unseen: Sessions' shelf draws from `S.pins`, as Today's does. `drawPins` (app/ui/core.js:44) still writes the old pin rows into it, and nothing reads them. | The rail test that checks the holder is hidden and outside the rail; the `.nav-subitem` rules (phase 1); the part of `drawPins` that writes markup (the part that fills `S.pins` and fires `hm:pins` is alive). |
| app/ui/pane.js (`paneHtml`, `patchPane`, the `.pane` rules in app/ui/app.css) | the shared detail pane, as Sessions used it | not dead | Sessions draws its inspector itself, inside the page (`inspHtml`, `patchInsp` in app/ui/sessions.js); Accounts still uses the shared pane, so nothing here is without a caller. Listed so nobody removes it as "the old Sessions pane". | Accounts' pane. |

The phase 2 row about the toast "Pinned to the sidebar" is settled: the words are "Pinned. It is on your shelf." now.

Tests whose subject has no screen now (replaced, none dropped silently): the Sessions pane lying over the list at Large
text (the inspector is part of the page and keeps the design's narrow form, 312 px; Accounts' pane still lies over its
list and is still tested), the head's "New session" button on Sessions (the top bar's is the one; the empty state keeps
its own), the row's own Resume / Resume here / Restore while the inspector is open (they are the inspector's one
action; with the inspector closed the rows carry them as before, and the tests press whichever is on screen), and
Export as a button of the pane (it is an item of the pane's menu, same test id).

## Phase 4

| file:line | symbol or selector | kind | why it has no caller or screen now | what removing it would also remove |
| --- | --- | --- | --- | --- |
| app/ui/accounts.js:24 | `CHARTS_KEY`, `chartsOpen`, and the `charts` branch of the `acct-fold` action (:467) | state and a branch of an action | The two charts no longer fold under the Accounts list: Usage is their page. Nothing draws a button with `data-h="charts"`. | The `hm.accounts.charts` key in localStorage. |
| app/ui/accounts.js:40 | `rowRing` | function | The roster, the pane and the tray draw block meters; nothing draws the ring of an account. | Its only callers were the old row and pane. `renderRingSvg` (app/ui/limits.js:145) then has no caller either; it stays exported because a test names it among the names accounts.js re-exports. |
| app/ui/accounts.js:67 | `stateOf(a, now)` | function | The roster's state is `acctState` (app/ui/limits.js), shared with Today; the sentence under it is `expectOf`. | Nothing else. |
| app/ui/accounts.js:83 | `limsLine` | function | The row's limits are `limsCells` (block meters in three columns). | Its use of `roomCls`, `roomText` and `winTrack` from limits.js (still used by Today and the account page). |
| app/ui/accounts.js:104 | `WEEK_MS`, `weekPct`, `midnights`, `weekAxis` (:109), `weekReset` (:116) | functions | The week's reset as a track over seven days is not in the Daybook row: the reset is in the sentence under the state, in each meter's title and in the tool's band. | The `reset-<id>` test id. |
| app/ui/accounts.js:204 | `stackedChart` | function | Usage draws its days with `dayChart` (one column a day; the accounts of a day are in the column's title). | The `.stack-col`, `.stack-bars`, `.stack-lbl` rules only if the account page's own 30-day chart goes too (it still uses them). |
| app/ui/accounts.js:308 | `usagePanel` | function | Was the folded panel under Accounts and the body of the first Usage page; the Usage view draws totals, `dayChart` and `shareCard` now. | `au.series`, `au.color` and `SERIES` (:27), which only it reads; the `.chart-legend` rules (app/ui/app.css:262, :308). |
| app/ui/pages-accounts.css:99 to :137 | `.a-filters`, `.a-groups`, `.acct-row .pill.plan`, `.acct-row .unread`, `.a-ring` and its tones, `.acct-row .lim .t`, `.acct-row .spark`, `.acct-row .use`, `.wk-reset`, `svg.wk-track`, `.wk-axis`, `.acct-row.paned .a-ring`, `.acct-row.paned .lim .t` | style rules | The classes of the 1.10 row (ring, plan pill, bar limits, sparkline, tokens and cost, the week's track). Kept word for word under their own heading in the file. | Nothing else. |
| app/ui/pages-accounts.css:142 | `.a-ring.big`, `.pn-wins` and its children | style rules | The pane's limits are block meters (`.pn-win`), not a ring beside a grid of bars. | Nothing else. |
| app/ui/pages-accounts.css:175 | `.a-usage .panel-title.fold`, `.a-charts`, `.model-rows .win-bar-line` (the last is still used by the account page) | style rules | The folded charts panel is gone from Accounts. | Nothing else. |
| app/ui/app.css:337, :1284, :1309 | `.account-limit-head` and `.account-limit .win-track` | style rules | The account page's limits are block meters with their reset under them. | Nothing else. |
| app/ui/app.css:357, :358, :1248 | `.tray-ring-card .name b`, `.tray-ring-card b.long` | style rules | The tray's line has the name as one `b.name`; the second selector was `.tray-ring-card b` (wrap everything), narrowed to a class nothing carries so it no longer wraps the meter's number. | Nothing else. |

Where the things the 1.10 Accounts list showed went:

| what | where it is now |
| --- | --- |
| reset countdowns | the sentence under the state ("Lasts until its reset, …", "Back …"), each meter's title (date and time left), and the tool's band ("Next reset in …") |
| a row's tokens and ≈ cost | Usage, By account (test id `cost-<id>` moved there); the pane keeps its two tiles |
| a row's sparkline | Usage, By account |
| a tool's totals | stay at the right of the tool's band on Accounts |
| Export CSV | Usage's head |
| Start in a folder… | Accounts' head, and every row's ⋯ menu |
| tools with no account | stay as a band with "No … account yet." and "Add one" |
| the two charts | Usage (by day; by project, by account, by model) |

Tests whose subject has no screen now (replaced, none dropped silently): the charts panel folding under Accounts and its
fold being remembered (the panel is Usage's page; the test checks Accounts draws no chart and Usage draws it), the
click on that fold asking the backend nothing (the group fold and the tool filter are still checked), the week's
reset as a track with a name per day in a wide window (the reset is checked in the sentence, the meter's title and
the band), rows of exactly 56 px and 44 px beside the pane (a row is 50 px at least and its sentence may take two
lines), Log in in the warning outline (it is the tonal button with a key), the ring's number in "% used" (the week's
meter says it), and one primary button in the page head (the window's one primary is New session in the top bar; the
page's own action is tonal, as on Sessions).

## Phase 5

| file:line | symbol or selector | kind | why it has no caller or screen now | what removing it would also remove |
| --- | --- | --- | --- | --- |
| app/ui/core.js:165 | `drawSubnav(page)` | function | Library's tabs are part of its page, under the one head (`libHead` in app/ui/parts.js). `renderNow` no longer calls it, so the strip between the top bar and the page stays empty and hidden. | The `#subnav` element in app/ui/index.html and the `.subnav`, `.subnav .seg` rules (app/ui/app.css:433, :434). `.lib-tabs` (:435) is still used. |
| app/ui/parts.js:32 | `pageHead('mcp' \| 'skills' \| 'prompts' \| 'apps' \| 'routing', …)` | calls, not the function | The five Library tabs call `libHead`; `pageHead` itself is still used by Today, Sessions, Accounts, Usage and Settings. | Nothing: only the `PAGE` names of the five tabs keep a reader (the tabs, the window's title). |
| app/ui/pages-settings.css:118 to :129 | `.pcs`, `.pc-head`, `.pc-body`, `.kv`, `.kv dt`, `.count`, `.count .key`, `.count span`, `.way .radio`, `.way.on .radio` | style rules | A computer was a card (a head, four facts beside a key number) and a way to sync a tile with a radio mark. Computers is one table (`.pctab`, `.trow.pc`, `.pc-run`) and a way is a row with an icon. | Nothing else. (`.filter-chip .count`, app/ui/app.css:278, is another rule and is used.) |
| app/ui/pages-setup.css:17, :69 | `.b-one > .plan-pill`, `.b-editor > .plan-pill`, `.b-prompt-choice > .plan-pill` | style rules | `badge()` (app/ui/mcp.js) draws a Daybook `.pill` in its tone, not `.plan-pill.b-good`. | Nothing else; `.plan-pill` is still drawn by Accounts. |
| app/ui/pages-setup.css:28, :30 | `.b-matrix .b-actions-cell .icon-btn`, `.b-matrix .b-name .icon-btn` | style rules | A row's ⋯ and a server's ⓘ are `.btn.sm.icon.quiet` (`more()` in mcp.js, `.b-info`). | Nothing else. |
| app/ui/pages-setup.css:63, :67; app/ui/app.css:1276, :1277, :1310 (for prompts only) | `.b-page[data-b-page=skills] .b-toolbar > label.filter-chip`, `.b-page[data-b-page=prompts] .page-tabs .filter-chip` | style rules | Discover's "Install into" boxes are `.chk` labels on the panel's second line; the prompt tools are a `.seg`. | Nothing; `.page-tabs` is still drawn by the account page. |
| app/ui/pages-setup.css:111, :112; app/ui/pages-system.css:11, :12; app/ui/app.css:1378 | `.b-route-head`, `.b-route details summary`, `.b-route > .panel-head > b` | style rules | A route is one grid row (name, mode, chain, Remove…) with its one-line explanation under the chain; it has no head line and no fold. | Nothing else. |
| app/ui/pages-system.css:7, :8 | `.b-chain .candidate-pill.b-warn` (border) | style rule | A paused provider in a chain is a `.pill.warn`; the `b-warn` class is still set beside it, its border overridden. | Nothing else. |
| app/ui/pages-system.css:9 | `.b-page .btn-primary:disabled` | style rule | No page of this phase draws a `.btn-primary`; a disabled Add route is `.btn.tonal:disabled`. | Nothing else. |
| app/ui/pages-system.css:15 | `.b-apps .b-name img` | style rule | A tool's row on Apps is `.b-tool` (the icon beside the name over the path). | Nothing else. |
| app/ui/pages-setup.css:144, :155 | `.mcp-dlg .filter-chip`, `.dlg label.filter-chip` | style rules | The Add / Edit server dialog's Form or JSON choice is a `.seg`, and "Write to" is a line of `.chk` labels. | Nothing else. |
| app/ui/app.css:1397 to :1400; app/ui/pages-system.css:40 | `.b-switch`, `.b-sync-grid`, `.b-sync-choice` | style rules | Already without markup before this phase (the 1.9 sync choice); seen while redrawing Computers, left as found. | Nothing else. |
| app/ui/settings.js (`sw`) | the tick-box form of a setting (`<label class="chk">` with its words) | markup | Every on/off setting is a switch (`toggle`); `sw` is now another name for it. `.chk` is still used (Keep N backups, Leave out accounts, the archive's sync folder, the hrm block, "Write to"). | Nothing. |

What of the mock-up changed on the way: nothing a person could do was removed. The settings test that counted 10 rows
under Backups now counts 4 there and 6 under Session archive (35 in all, as before). Tests whose subject has no screen
now (replaced, none dropped): a card per computer, three to a row, with four `dt` facts and a key number (the test
checks one table whose head line and rows share their columns); the two ways to sync side by side (a row each, the
folder over the hub); four switches' controls starting at one left edge (their right edges align); the Library tabs
in the strip under the top bar and each tab's own h1 (one head, "Library"; the strip stays hidden); one primary
button in the head of Computers (tonal, as on every page).

## Phase 6: audit

The old UI (`1d05aa6`) was compared with this branch by name, mechanically: every `data-act` an element carries or a
handler takes, every `call('<op>'`, every `data-testid`, every toast, key and dialog or menu label, and then by reach
(each top-level function of `app/ui` followed from the views, the actions and the modules' own code).

| what | in the old UI | unchanged | restored in this phase | replaced on purpose (in this file) |
| --- | --- | --- | --- | --- |
| action names (`data-act`) | 199 | 194 | 0 | 5: `nav-fold` (phase 1), `home-range`, `home-use-tool`, `home-window-menu`, `home-legend` (phase 2; each has a menu or words in its place) |
| backend calls (`call('op'`) | 131 | 131 | 0 | 0 |
| test ids | 460 | 445 | 0 | 15: the eight rail items and the fold of the twelve-destination sidebar (`nav-projects`, `nav-computers`, `nav-mcp`, `nav-skills`, `nav-prompts`, `nav-routing`, `nav-apps`, `nav-cli`, `fold-pins`), `range-<v>` (the range is a menu), and those only the kept, uncalled drawings write (`horizon`, `route`, `route-open`, `lane-start-<id>`, `reset-<id>`) |
| toasts | 42 | 42 | 0 | 0 |
| keys handled (`e.key`) | 9 | 9 | 0 | 0 |
| dialog and menu labels | 72 | 72 | 0 | 0 |
| dialogs the suite opens and measures (its "dialogs checked" line) | every one the brief names | 44 drawn in a run, all in the Daybook form | 0 | 0 |
| addresses (`#…`) | 16 views | 16 (17 now, with `library`; the old addresses redirect) | 0 (five links pointed at their new home, below) | 0 |
| top-level functions with no caller | 0 | | | 14, all listed above (phases 2 and 4): `runwayCard`, `runwayRow`, `limitsCell`, `laneCell`, `toneOf`, `shortName`; `rowRing`, `limsLine`, `WEEK_MS`, `midnights`, `weekAxis`, `weekReset`, `stackedChart`, `usagePanel` |

No action, backend call, toast, key or dialog was lost by accident. What the audit found and this phase restored, each
with a test:

- **Accounts, Start on an account whose shared limit is used up.** Phase 4 disabled it (and told the reader to use
  "Start in a folder…", which started the same account). Before the redesign Accounts never disabled Start for a
  limit, only for a missing login or a tool that is not installed. It works again on the row, in the pane and on the
  account's page; its title says the limit and when it is back, and it is not offered in the tonal form.
- **Today's cleanup warning** opens `#settings?tab=archive` (it opened `#settings`, which shows Appearance), and
  Today's links to a paused provider and to tool updates use `#library?tab=routes` and `#library?tab=apps`
  (they went by the old addresses, which only work through the redirect). "Choose tools" on System prompts and the
  rail's updates badge go to `#library?tab=apps` the same way.
- **A dialog whose opener is gone when it closes** (its row was redrawn away) returns the focus to the page, not to
  nowhere.
- **The focus stays inside an open dialog.** New session opened with the focus on the page behind it (its first
  field sits in a hidden part); Sign in, Pair a computer and Join a hub lost it when they drew a step again or
  disabled the pressed button. The dialog controller now picks a field that is drawn and takes the focus back.

Code this phase left without a screen:

| file:line | symbol or selector | kind | why it has no caller or screen now | what removing it would also remove |
| --- | --- | --- | --- | --- |
| app/ui/app.css:793 to :815 | `@keyframes livePulse`, `.live-pulse-dot` and its two still rules | CSS rules | No markup carries the class (the live route strip of `runwayCard` was its last user, phase 2). Nothing in the window pulses now: a running session is said with a tag and a play icon. A design linter flags the rule itself; it never runs. | Nothing else. |
| app/ui/settings.js:46 | the setting `moving_routes`, shown as "Animations" | setting, renamed in words only | Its row said "Moving routes … on the Overview". It is "Animations" now and says what it does (it stills every animation and transition). The field keeps its name. | See the phase 2 row: core.js, the `[data-motion]` rules, the backend field and its test. |
| app/ui/accounts.js:128 | the used-up branch of `blockedWhy` | removed branch, replaced | Start is no longer disabled for a used-up limit; `usedWhy` beside it says the limit on the button's title. | Nothing. |

Tests whose subject changed (adapted, none dropped): Accounts' "Start is disabled with the reason and the way around
it" is now "Start works, as Start in a folder… does, and says the limit"; the cleanup entry's address; the settings
search's list of Appearance rows ("Animations" for "Moving routes").

## Phase 7: the sweep before removal

A mechanical pass over the whole of `app/ui` and the backend after phase 6 (commit `4ac4399`): every registered
backend operation against the calls the UI makes, every settings field against a row or a reader, every exported and
top-level name against a use, every styled class against the markup sources, and the compiler's unused-code warnings.

Results that add nothing to remove: all 130 registered operations but one have a UI caller (the three the UI calls
that are not in `ops.rs`, `open_main`, `self_update_check`, `self_update_install`, are window commands); `cargo check
--workspace` reports no unused Rust code; no test is left without a subject.

| file:line | symbol or selector | kind | why it has no caller or screen now | what removing it would also remove |
| --- | --- | --- | --- | --- |
| app/ui/app.css:357 | `.icon-btn.xs` | CSS rule | No markup carries `xs`. | Nothing else. |
| app/ui/app.css:502; app/ui/pages-overview.css:16, :17 | `.card-head`, `.ov-deck .card-head` | CSS rules | No markup carries `card-head` (the deck's cards are gone, phase 2). | Nothing else. |
| app/ui/app.css:585 to :588 | `.pane-kv` and its `dt`, `dd`, `.short` | CSS rules | No markup carries the class; the panes use `.pn-*`. | Nothing else. |
| app/ui/app.css:708, :1247 | `.horizon-filterbar` | CSS rules | No markup carries the class (the 1.10 runway's filter line). | Nothing else. |
| app/ui/app.css:1348 | `.plan-pill.b-bad` | CSS rule | `badge()` draws a `.pill` in its tone (phase 5). | Nothing else. |
| app/ui/limits.js:119 | `export` on `limitLabel`; app/ui/lib.js `export` on `meterState` | export keywords | Used only inside their own file. | Nothing: the functions stay, only the word `export` goes. |
| app/ui/limits.js:145 | `renderRingSvg` | exported function | Its last caller is `rowRing` (phase 4 row). | The line of the test that lists the names accounts.js re-exports. |
| app/src-tauri/src/ops.rs:102, computers.rs:101 | operation `phones_pair_status` | backend operation, **not caused by the redesign** | The UI never called it, before or after (it came with 1.16.0); only the e2e suite asks it directly, to read the pairing's state. | Two assertions in e2e/app.e2e.mjs (:3700, :3703) would need another way to read the state. Recommended: keep. |

Not dead, listed so the decision is the owner's: the **VektraGrid theme** (`data-brand="vg"`: its token blocks and
four rules in app/ui/app.css, the "Theme" row in Settings, the setting `brand`, about ten screenshots and measurements
in the suites). It is a working choice in Settings and still passes its tests in the Daybook structure.

Unused imports the same pass found beyond those already listed (`go`, `pageHead` twice, `seg`, `ic` in resume.js):
`ic` and `needsAttention` in app/ui/accounts.js. Removing an import removes nothing else.

## Phase 7: removed

The owner approved the rows above for removal, and they are gone from `app/ui`, with these exceptions and additions.

Kept, because a row turned out to be alive:

- `.b-switch` (the providers of the Add route dialog, app/ui/routing.js), `.b-sync-grid` and `.b-sync-choice` (the two
  ways to sync in the "Add this computer to your others" dialog, app/ui/computers.js `syncChoices`).
- The `#starve-stripe` pattern in index.html and its `#starve-stripe line` rule: the account pane's runway
  (`.pn-run .starve`, pages-accounts.css) fills with it.
- `.acct-row .unread`: it matches the hatched meter of a row whose limits are not read (`.blocks.unread`).
- `.b-chain .candidate-pill.b-warn b, … span` (pages-system.css): it still colours a paused provider's chip; only the
  overridden border rule went.
- `.page-tabs .filter-chip` (app.css): the account page's tabs use it; only the prompts and skills selectors went.
- `governing`, `verdictOf`, `change`, `quotaChips`, the `home-tool`, `home-used-menu` and `home-scope-menu` actions
  (home.js): the roster and the panel call them. `st.windowMode`, its `'5h'` / `'week'` branches and `HORIZON` went.
- As decided: the `moving_routes` setting ("Animations"), `phones_pair_status`, the VektraGrid theme, pane.js.

Removed beyond the rows, each left without a user by a removal above: `roomCls` and `roomText` (limits.js) with the
`.rl0` to `.rl100`, `.room.*` and `.roomT` rules and the `--room-*` properties; `ring`, `arc`, `R`, `C` (limits.js) with
the `.ring-wrap` and `.ring-val` rules; `.stacked-chart-box`, `.stack-tot`, `.stack-bars rect.cN`; `.lim.gap`;
`.esc-hint`; `.panel-head button.panel-title` and `.panel-title.fold`; the imports `icon` (core.js), `view`
(projects.js), `limitSlots`, `roomCls`, `roomText` (home.js), `roomCls`, `roomText` (accounts.js). `sw` in settings.js
is `toggle` now.

Tests adapted, none dropped: the rail test and the projects test assert that the rail has no pin rows and that the
`#nav-pins` holder does not exist; the Library tests (app.e2e.mjs, design.e2e.mjs) assert that no `#subnav` exists and
that nothing lies between the notice line and the page; `renderRingSvg` left the list of names accounts.js re-exports.
