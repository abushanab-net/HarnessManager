# Building Daybook into the real app: the standing brief for every phase

The owner chose the **Daybook** design. It is being built into the real desktop app (`app/ui`, vanilla JS modules and
plain CSS, no build step, served inside a Tauri window; backend in `app/src-tauri` and `crates/core`). The work runs in
phases on branch `feat/daybook-ui`; each phase has its own task text and obeys this brief.

## The spec

- `design/variations/daybook/index.html` is the design: layout, components, tokens, copy tone, states and interactions.
  Pictures of every screen and state are in `design/variations/daybook/shots/` (shrink before reading:
  `ffmpeg -loglevel error -y -i in.png -vf scale=1000:-1 -q:v 14 out.jpg` into the OS temp folder).
  Open a state directly with its hash, e.g. `#settings?tab=archive`, `#home-palette`, `#accounts-add`, `#work-archived`.
- The mock-up's data is sample data. The app shows real data from the backend; where the mock-up shows something the
  backend does not provide, use what the backend has and say so in your report. Never fake a figure in the app.
- The mock-up was drawn before develop's 1.16.0 (a phone pairs with a computer, the push relay, "Use next: 5 h first").
  Those features stay and get a place in the Daybook structure in the mock-up's language.
- Craft rules: `design/variations/shared/BRIEF.md`, "Craft rules (binding)", apply to the app too, except rule 10.

## The structure (12 destinations become 6)

| Daybook | address | takes over |
|---|---|---|
| Today | `#home` | Overview. Session-first: what waits for me, running now, pick up where you left off, the New session panel with the compact roster, pinned-projects shelf |
| Sessions | `#sessions`, `#session` | Sessions and Projects (projects are a grouping and the pinned shelf; `#projects` and a project's page fold in) |
| Accounts | `#accounts`, `#account` | Accounts as a roster with block limit meters |
| Usage | `#usage` | the usage that lives on Accounts today, as its own page |
| Library | `#library?tab=mcp\|skills\|prompts\|routes\|apps` | MCP servers, Skills, System prompts, API keys & routing, Apps |
| Settings | `#settings?tab=…` | Settings in groups with a section list; links to Computers and the CLI reference |
| (no rail item) Computers | `#computers` | reached from the computer switcher in the top bar, Settings and the palette; includes phones |

Every old address keeps working by redirecting to its new home (`#projects`, `#mcp`, `#skills`, `#prompts`, `#routing`,
`#apps`, `#cli`, and their query strings), because the tray popup, notifications, toasts and the CLI open them.

## Rules

1. **Nothing a user can do today is lost.** Every action, dialog, state, filter, keyboard shortcut and message that
   exists in the app before your phase still exists after it, in its Daybook place. If the mock-up omits something the
   app does, keep it and fit it in. If you believe something is truly obsolete in the new design, do not delete it:
   see rule 2.
2. **No code is deleted for being unused.** When your work leaves a function, module, CSS block, setting, backend
   command or test without a caller or a screen, leave it in place and add a line to
   `design/variations/shared/DEAD.md` (create the table if missing): `| file:line | symbol or selector | kind | why it
   has no caller or screen now | what removing it would also remove (backend op, setting, test) |`. The owner approves
   that list before anything is removed. Editing or replacing code in the course of redrawing a page is normal work,
   not deletion: the rule is about not sweeping.
3. **Tokens.** Daybook's colours, radii, shadows and type are custom properties on `html[data-brand="hm"]` for
   `[data-theme="light"]`, with a dark set you derive for `[data-theme="dark"]` (same hues, AA contrast). No literal
   colour or font-family below the token blocks. The `vg` brand's blocks are left alone.
4. **Fonts are bundled** (the CSP is `font-src 'self'`): Onest as a latin variable woff2 in `app/ui/fonts/`, declared in
   `fonts.css`; JetBrains Mono stays for paths, commands, ids and aligned figures.
5. **Keep `data-testid`s** on every element that survives, and `data-act` action names, so behaviour tests keep their
   hooks. New elements get testids in the same style.
6. **Tests move with the UI.** `e2e/app.e2e.mjs` (behaviour, about 100 tests, drives the real window) and
   `e2e/design.e2e.mjs` (measurements of the old drawings) are updated in the same phase as the page they cover. A
   behaviour test is adapted to the new structure, never dropped; a measurement of the old drawings is replaced by the
   Daybook measurement for that part. A test whose subject has no screen any more goes in `DEAD.md`, not in the bin.
   Run one test with `HRM_E2E_ONLY="<part of its name>" node e2e/app.e2e.mjs` and the whole suite with
   `node e2e/app.e2e.mjs` (after `cargo build --workspace` if Rust changed). Only one run at a time: it drives one
   real window. The run's screenshots land in `e2e/.work/shots`: look at the ones for your pages.
7. **Code style**: match the files you edit (dense modules, comments that say why in plain sentences, no framework, no
   new dependency). Backend changes only where a screen needs data it cannot get; keep them small and tested.
8. **Accessibility and craft**: every control has hover, active, disabled and an instant `:focus-visible`; dialogs
   trap focus, close on Escape and return focus; state never rests on colour alone; no sideways scroll at 1280×800 or
   1100×720; `prefers-reduced-motion` respected.
9. Do not commit, push, or touch `graphify-out/`. Do not edit files under `design/` except `DEAD.md`.

## Report (under 250 words)

What now works and where; what in the mock-up you could not build and why; what you added to `DEAD.md`; the exact
result line of the full e2e run (passed/failed) and of `cargo test --workspace` if Rust changed; anything the next
phase must know.
