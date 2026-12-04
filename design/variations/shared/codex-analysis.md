**Make the default screen answer “What can I start, and what needs me?”** Harness Manager already knows which account has room, where a session is running, and whether it is waiting for input. Those facts are its strongest reason to exist. I’d prototype **Daybook** first for the owner’s simplicity goal, **Basecamp** to test playful interaction, and **Signal Room** for people supervising several runs at once.

## 1. Positioning

The primary user is a developer who alternates between work and personal accounts, subscriptions and API keys, and several coding tools. Some also move between computers. I treated this as an individual workspace and ranked the jobs from the product’s documented behavior and launch flows. The ranking is a design hypothesis without usage telemetry or interviews. [README](D:/Projects/Abushanab-net/HarnessManager/README.md:22) · [Architecture](D:/Projects/Abushanab-net/HarnessManager/docs/architecture.md:22)

| Rank | Job the user opens the app to do |
|---|---|
| 1 | **Start work under the right account.** Pick a tool, see which eligible account has room, and open a terminal in the intended project. |
| 2 | **Unblock work already running.** See which session needs an answer, on which computer, and open the request or its terminal. |
| 3 | **Pick up where I left off.** Find a project or conversation, inspect its last steps, and resume under an eligible account or on this computer. |
| 4 | **Understand consumption.** See when capacity returns and which project, account, or model explains the period’s token use and estimated cost. |
| 5 | **Keep the environment consistent.** Add accounts, share MCP servers, skills and prompts, maintain routes, and recover or sync work. |

**Recommended positioning:** Harness Manager is the desktop launcher for developers who use several AI coding accounts, showing where there’s room to start and where their existing work needs attention.

Two credible alternatives lead to different products. **“Your coding session desk”** leads with finding and continuing work across tools and computers. **“Your AI capacity console”** leads with quota planning, provider health and usage attribution for heavy users.

## 2. UX audit

**Current navigation has 12 named destinations.** The main rail contains **Overview, Sessions, Projects, Accounts, Computers**. The **Setup** fold contains **MCP servers, Skills, System prompts, API keys & routing, Apps**. The footer contains **CLI reference** and **Settings**. Pinned projects are shortcuts. Account detail has Overview, Sessions, Projects and Settings tabs. Session detail contains the transcript with All, Changes and Failed views. A project opens a scoped Sessions view. Settings contains Appearance, Window and terminal, Updates, Limits, Connections, Log, Maintenance and Backups, including archive and restore. The old Usage address redirects to Accounts, and the MCP edit address opens a dialog. The palette, page tour and tray limits popup are additional entry points. [Navigation shell](D:/Projects/Abushanab-net/HarnessManager/app/ui/index.html:27) · [Route handling](D:/Projects/Abushanab-net/HarnessManager/app/ui/core.js:125) · [Usage redirect](D:/Projects/Abushanab-net/HarnessManager/app/ui/routing.js:10) · [Settings](D:/Projects/Abushanab-net/HarnessManager/app/ui/settings.js:32)

| Finding | Consequence and design response |
|---|---|
| **Overview repeats the account decision.** In the 1280 × 800 sample, `work-max` appears in the status sentence, as runner-up, in Needs attention and in the runway. An alert’s explanation is clipped while most of the viewport goes to eight account rows. | Keep the recommendation, its reason and the actionable alert. Put the full comparison in Accounts. [Overview screenshot](D:/Projects/Abushanab-net/HarnessManager/e2e/.work/shots/00a-overview-sample-light.png) |
| **Usage has no obvious address.** The headline total is on Overview, the daily and model breakdown is folded below Accounts, project totals are in Projects, and the request log opens from Latest replies. | Give Usage a stable destination. Clicking a total elsewhere should open it with the same period and scope. [Usage screenshot](D:/Projects/Abushanab-net/HarnessManager/e2e/.work/shots/09-usage.png) · [Overview implementation](D:/Projects/Abushanab-net/HarnessManager/app/ui/home.js:345) |
| **Opening a project changes the apparent destination.** The project screen highlights Sessions, links back to Projects, and repeats the same three sessions, token total and cost in its heading, side panel and group header. | Keep the project selected while moving between its sessions and usage. Show its totals once. [Project screenshot](D:/Projects/Abushanab-net/HarnessManager/e2e/.work/shots/06e-project-sessions.png) |
| **Search changes scope with location.** The top field filters four local lists and otherwise searches sessions. Beside it, Ctrl K also finds sessions, accounts, pages, settings and actions. | Give global search and commands one permanent entry. Put list filters directly above the list they affect. Preserve the palette’s keyboard shortcuts. [Search behavior](D:/Projects/Abushanab-net/HarnessManager/app/ui/core.js:140) · [Palette](D:/Projects/Abushanab-net/HarnessManager/app/ui/palette.js:37) |
| **Setup groups unrelated decisions.** Installing a coding tool, sharing a skill and repairing a provider all start under Setup. “Selected route” on Overview describes a computer, account and tool, while a route on the routing page is a provider chain. First-run setup also offers a sync transport before the first useful launch. | Group shared assets together, put provider routes beside the accounts that use them, and offer pairing when another computer becomes relevant. Reserve “route” for provider routing. [Overview implementation](D:/Projects/Abushanab-net/HarnessManager/app/ui/home.js:337) · [Routing screen](D:/Projects/Abushanab-net/HarnessManager/e2e/.work/shots/10-routing.png) · [First-run choices](D:/Projects/Abushanab-net/HarnessManager/app/ui/home.js:242) |

Two interactions deserve to survive every redesign. The session inspector shows the last reply and failed command while preserving the list position. A supported waiting session opens the actual question with its answer choices. Both save the user a trip to the terminal just to recover context. [Session inspector](D:/Projects/Abushanab-net/HarnessManager/e2e/.work/shots/21-sessions-pane-dark.png) · [Inline question](D:/Projects/Abushanab-net/HarnessManager/e2e/.work/shots/needs-question-inline.png)

## 3. The main details

| At a glance on Home | One click from Home |
|---|---|
| Recommended account for the selected tool, its identity, and why it qualifies | Start in the displayed project folder, or open the folder/account picker |
| Limiting window, explicitly labelled **% left**, reset time and reading age | Compare all accounts for that tool, refresh a stale reading or fix an expired login |
| Session waiting for input, with project, account and computer | Open the exact request, with a terminal handoff when needed |
| Running and recently used sessions, distinguished by project and machine | Follow a live session or open an ended one with its available resume options |
| Tokens and estimated API list-price value for a named period and computer scope | See which project, account or model contributed most |

Across all three designs, distinguish **unread**, **stale**, **no plan limit** and **0% left**. Show a routed daily dollar cap in dollars. Label subscription usage at API list prices. For a remote session, show whether it can be continued locally and that doing so creates a fork. These distinctions change which action is sensible. [Limit display rules](D:/Projects/Abushanab-net/HarnessManager/app/ui/home.js:111) · [Account usage](D:/Projects/Abushanab-net/HarnessManager/app/ui/accounts.js:428) · [Resume behavior](D:/Projects/Abushanab-net/HarnessManager/app/ui/sessions.js:89)

## 4. Recommended navigation

| Destination | What belongs there |
|---|---|
| **Home** | Next launch, waiting work, recent sessions and a linked usage summary. |
| **Work** | Sessions and Projects as sibling views. Pinned projects stay visible here. Each project owns its sessions, folders, tags and usage link. Archived conversations remain findable in session search. |
| **Accounts** | Account comparison, sign-in, limits, resets and launch actions. **Providers & routes** is a secondary view linked from every routed account. |
| **Usage** | One period and computer scope across trends, project/account/model breakdowns, request detail and export. Move the year clock here. |
| **Library** | MCP servers, Skills and System prompts. Show which tools receive each item and preserve the appropriate editor for each type. |
| **Settings** | Computers & sync, installed apps and updates, backups & archive, appearance, terminal, logs and maintenance. A persistent computer selector still gives one-click access to presence and sync health. |

Move CLI reference and page tours to **Help**, available from the command palette. Remove the duplicate full account table from Home and repeated project totals. Keep tray shortcuts, deep links and contextual recovery actions, particularly Restore on an archived session.

## 5. Three design concepts

### Daybook — a calm, project-first workspace

**Navigation:** Today · Projects · Accounts · Usage · Library · Settings. Projects opens to pinned and recent repositories, with **All sessions** above them for work that spans repositories or has no folder.

**Home layout:** Across the top, show the current computer, global search and New session. In the wide left column, give the most recent project a clear title, folder, last conversation and one **Resume** button. If a session needs an answer, put its question above that project. In the narrower right column, show **Start in this project**, the chosen tool, recommended account, limiting window and reset. Along the bottom, show recent sessions and a compact seven-day usage trend that opens Usage.

**Signature interaction:** Select a recent project and the launch panel updates in place. The user sees the destination folder and recommended account together before opening a terminal. A session title opens its transcript; the account name opens its limits.

**Visual direction:** Warm white, sage surfaces, ink text and restrained apricot for attention. DM Sans for controls, a modest serif project title, gently rounded panels and a short fade when the selected project changes. **Risk:** Project-first organization can bury an urgent run in another repository. The waiting row must span all projects.

### Basecamp — a playable map of projects and accounts

**Navigation:** Base · Projects · Roster · Logbook · Workshop · Settings. Projects are places, accounts are units, and sessions are the work attached to a place. Logbook has clearly labelled **Sessions** and **Usage** tabs. Workshop holds shared assets and installed tools.

**Home layout:** The top strip shows computer scope, search and **Map / List**. The center is a small illustrated map with a labelled station for each pinned project, plus Recent and No folder. Each station shows its running count and any waiting request. A fixed roster on the right shows tool, account name, labelled capacity bars and reset time. The bottom drawer lists sessions for the selected station, with Follow or Resume. A period total links straight to Logbook’s Usage tab.

**Signature interaction:** Select an account, then a project station. A launch preview names the tool, account, folder and computer; **Start session** opens the terminal. Dragging the unit onto the station is an optional shortcut. Selecting the waiting marker opens the actual request. The list view supports the same actions by keyboard.

**Visual direction:** Twilight blue terrain, moss and ochre landmarks, cream labels, Barlow Semi Condensed headings and legible sans-serif body text. Use a single arrival animation after launch. Draw separate 5-hour and weekly bars where supported, and a dollar cap for routed accounts. **Risk:** A large roster can make the map slower than a list, and an “energy” bar can imply false certainty. Limit the map to pinned places and keep precise values and unknown states visible.

### Signal Room — a dark, live operations console

**Navigation:** Live · History · Capacity · Usage · Configuration. History holds project and session history. Capacity owns accounts and their provider routes. Configuration groups shared assets, computers, apps, recovery and preferences.

**Home layout:** A thin top bar carries computer scope, search and New session. The left column is an ordered queue of waiting sessions, running sessions and account issues. The large center pane shows the selected session’s request, last reply or failed step, with the action appropriate to that state. The right column compares eligible accounts for the selected tool, with reset times and launch controls. A narrow bottom strip shows period usage and opens the full breakdown. When the queue is empty, the center offers recent work and a project launch picker.

**Signature interaction:** Move through the queue with the arrow keys. The transcript, exact request and account context update together while the row stays selected through live refreshes. Enter opens the selected item. Approving a request always uses its explicit control.

**Visual direction:** Near-black navy, slate partitions, cyan selection, amber for waiting and red for failures. Use Inter for reading, IBM Plex Mono for IDs and aligned numbers, square panels and a brief highlight when state changes. **Risk:** Routine activity can make the console feel perpetually urgent. Keep normal events in History and reserve the top of the live queue for decisions the user can take.

## 6. First mockups

Use the same seeded accounts, repository names, waiting question, remote session and seven-day usage in all three. Start at **1280 × 800**, the size of the inspected screenshots. Each set should demonstrate a complete launch, an interruption, a return to prior work and a usage investigation.

| Daybook | Basecamp | Signal Room |
|---|---|---|
| 1. Today with a recent project and a waiting session elsewhere | 1. Base map with two active stations and one waiting marker | 1. Live queue with a waiting request selected |
| 2. Project workspace with recent, running and remote sessions | 2. Project station with its session drawer open | 2. History with a project selected and a remote session inspector |
| 3. Launch panel with project folder and account comparison | 3. Roster showing eligible, exhausted, stale and pay-per-use accounts | 3. Capacity comparison with resets and a routed daily cap |
| 4. Session transcript at the exact question | 4. Account-to-project launch preview, keyboard focus visible | 4. New session with tool, account and folder selected |
| 5. Seven-day usage drilled into one project | 5. Waiting session opened from a station | 5. Usage drilled from a cost change to contributing requests |
| 6. Library showing one shared item’s tool assignments | 6. Logbook Usage with the map’s computer scope retained | 6. Configuration showing computer presence and sync controls |

The deciding test is whether someone can **launch into the intended folder with an eligible account, find a waiting session on another computer, and explain a seven-day usage change** without a tour. That tests the three organizing ideas on the same work.

I kept the review read-only. All `app/ui` JavaScript files passed syntax checks. The build and end-to-end suite were skipped because they write build outputs and regenerate screenshots.

<<<DELEGATION_RESULT>>>
status: successful
summary: Reviewed the documented workflows, UI routes, page implementations and representative desktop screenshots. Delivered a ranked positioning, navigation audit, six-destination restructure and three distinct design concepts with six priority mockups each.
files_changed: none
<<<END_DELEGATION_RESULT>>>