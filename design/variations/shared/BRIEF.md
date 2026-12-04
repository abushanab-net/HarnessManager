# Shared brief: three design variations of Harness Manager

Harness Manager is a desktop app (a Tauri window, usually 1280×800 and up) for a developer who uses several AI coding
tools (Claude Code, Codex, OpenCode, Antigravity, Pi) under several accounts, on one or more computers. It shows which
account has room, starts and resumes sessions in a project folder, shows what is running and what is waiting for an
answer, and explains token use and cost.

Three variations are being designed in parallel, one per folder. They must differ in **structure**, not only skin.
Read `codex-analysis.md` in this folder (the product analysis all three are driven by) before designing; your
variation's section there is your concept, refined by the notes in your task.

The owner's words: "simple, easy to navigate, easy to find the main details, fun to look at", "not dull, not hard to
navigate". This is a design mock-up for the owner to judge: high fidelity, real copy, working navigation.

## Deliverable

One self-contained file: `design/variations/<name>/index.html` (inline `<style>` and `<script>`, no build step, no
framework; Google Fonts via `<link>` is allowed, with sensible fallbacks). It is the whole app shell with **five
screens**, switched by the navigation without reloading and addressed by hash, so `index.html#accounts` opens that
screen:

| hash | screen | must show |
|---|---|---|
| `#home` (default) | the variation's home | next launch (recommended account + why + Start), what needs me (the waiting question first), running now, a usage summary that links to Usage |
| `#work` | sessions and projects | sessions grouped by project, running/waiting/ended states, the remote one marked with its computer, and a session inspector (select a row, see last reply and failed step without leaving the list) |
| `#session` | one session at its question | the transcript of "Invoice export: totals off by one cent" stopped at its question, with the answer options as buttons, and Resume/Follow |
| `#accounts` | accounts and limits | all eight accounts, every state below, Start / Log in per row, add account |
| `#usage` | usage | period switch (Today, 7 d, 30 d), totals, a by-day chart, breakdown by project / account / model |

Each screen is wrapped in an element with `data-screen="<hash>"` and `data-screen-title="<human title>"`. Other
destinations in your navigation (Library, Settings, …) exist as nav items and open a short, designed placeholder
screen saying what lives there (a list of its contents), not a blank page.

Make the **signature interaction** of your concept really work with the seeded data (e.g. select a project and the
launch panel updates; arrow keys move the queue; pick a unit then a station). Answer buttons on the question, period
switches, tool filters and row selection should respond. Nothing needs a backend.

Last line before `</body>`: `<script src="../shared/feedback.js" data-variation="<name>"></script>` (it adds the
owner's comment panel; leave the bottom-right 72×72 px corner free of essential controls).

Tool icons: `../shared/icons/{claude,codex,opencode,agy,pi,omp}.svg` (use `<img>`; they are the tools' real marks).
Other icons: author inline SVG in one consistent stroke weight. Never emoji or unicode glyphs as icons.

## Seeded data (identical in all three variations; do not invent other figures)

This computer: **WORKSTATION**. Other computer: **LAPTOP** (online). Now: Wednesday 2 December, 14:20.

Accounts:

| account | tool | plan | limits left | verdict | action |
|---|---|---|---|---|---|
| claude-main (main) | Claude Code | Max 5x | week 78%, Fable 80%, 5 h 100% | lasts until its reset, Mon 00:13 | Start (recommended) |
| work-max | Claude Code | Max 20x | week 41%, Fable 35%, 5 h 64% | on pace to run out Thu 19:28, 22 h before its reset | Start |
| client-acme | Claude Code | — | not read | login expired | Log in |
| team-ci | Claude Code | API key | no plan limit | pay per use, ≈ $4.20 today | Start |
| codex-main (main) | Codex | ChatGPT Pro | week 0%, 5 h 90% | used up, back 23:15 | Start disabled |
| codex-personal | Codex | Plus | week 88%, 5 h 100% | lasts until Mon 22:13 | Start |
| opencode-main (main) | OpenCode | — | no plan limits | usage only | Start |
| agy-main (main) | Antigravity | Google AI Pro | week 100%, 5 h 100% | lasts until next Tue | Start |

Limits are always labelled "% left". Keep these states visibly distinct: has room, running out before reset, used up
(with the time it is back), login expired / not read, no plan limit, pay per use (dollars).

Sessions:

| title | project | account | computer | state |
|---|---|---|---|---|
| Invoice export: totals off by one cent | billing-api | claude-main | LAPTOP | **waiting 4 min**: question "Round the tax line half-even or half-up?" with options "Half-even (banker's)", "Half-up", "Show me both results" |
| Longhorn backup target for staging | platform-gitops | work-max | WORKSTATION | running 1 h 12 m, 1 failed command (`argocd app sync longhorn-staging` → `rpc error: code = Unavailable desc = connection closed`), last reply "The staging backup target now points at the longhorn-backups bucket." |
| Bump ArgoCD and fix the sync waves | platform-gitops | work-max | WORKSTATION | running 24 m |
| Fix the flaky build | web-console | codex-personal | WORKSTATION | running 6 m |
| Add retry to the webhook sender | billing-api | claude-main | WORKSTATION | ended yesterday 18:02, 14 messages |
| Explain the release script | no folder | agy-main | WORKSTATION | ended Monday, 2 messages |
| Migrate the settings page to tabs | web-console | codex-main | LAPTOP | ended Sunday, 31 messages |

Projects: **platform-gitops** (`D:\Projects\platform-gitops`, pinned), **billing-api** (`D:\Projects\billing-api`,
pinned), **web-console** (`D:\Projects\web-console`), and sessions with no folder.

Usage, all computers, at API list prices (subscriptions are not billed per token; say "≈ $… at list prices"):
Today 48.2M tokens, ≈ $61.40, 94% read from cache. Last 7 days by day (M tokens): Thu 31.0, Fri 44.6, Sat 9.2,
Sun 12.8, Mon 52.3, Tue 39.9, Wed 48.2 (total 238.0M, ≈ $302.10). 7-day share by project: platform-gitops 46%,
billing-api 31%, web-console 19%, no folder 4%. By account: work-max 44%, claude-main 27%, codex-personal 14%,
team-ci 8%, others 7%. By model: claude-opus-5-5 52%, claude-sonnet-5-5 21%, gpt-6.2-astra 19%, others 8%.

## Craft rules (binding)

1. Every colour and font is a custom property declared at `:root`; no literal colour or `font-family` below the token
   block. Body text contrast ≥ 4.5:1, large text ≥ 3:1; secondary text on a tinted surface is tinted from that hue.
2. Never `transition: all`; animate only `transform`, `opacity`, `filter`, `clip-path`, `box-shadow`, colours. Every
   animation has a `prefers-reduced-motion: reduce` fallback. Motion shows state; one authored moment at most.
3. No eyebrow/kicker above a heading. No labels in tracked capitals or small caps: labels, table heads, tags and nav
   are sentence case, untracked. No gradient text. No purple-to-blue gradient. No card inside a card. No coloured
   left/right border stripe on cards or rows. No glass/blur as mere decoration. No decorative dots: a dot or icon only
   where it carries state, and state never rests on colour alone (pair it with a word or shape).
4. No "A · B · C" middle-dot meta strings; separate with layout, commas or words. No arrows glued to link text.
5. Every interactive element has hover, active, disabled and an instant `:focus-visible` ring; everything works by
   keyboard. Controls 32–40 px tall. Tabular numerals on aligned numbers.
6. `overflow-x: clip` on `html` and `body`; never `100vw`. No sideways scroll at 1280×800 or 1100×720. The shell fills
   the window (it is a desktop app, not a web page); long lists scroll inside their region.
7. Theme the browser's own surfaces from the palette: selection, scrollbars, focus ring, caret.
8. Tables or rows before cards. Do not build the screen out of same-size icon+title+text cards, or a row of big-number
   stat cards as the hero. The home screen's signature is the object the concept is named for.
9. Monospace only for paths, commands, ids and aligned figures. Real copy in the product's plain language; buttons
   name their action.
10. First line of the `<style>` block is the stamp:
    `/* Hallmark · shape: app screen · theme: custom (<your variation>) · v2.0.0 */`

## Verify before you report

Run `node design/variations/shared/shot.mjs <name> home work session accounts usage` (repo root; uses Edge through
playwright-core). It prints console errors and `[wide]` when a screen scrolls sideways, and writes
`design/variations/<name>/shots/*.png`. Also `W=1100 H=720 node design/variations/shared/shot.mjs <name> home accounts`.
Look at the PNGs (a hook may block reading large images: if so, shrink first with
`ffmpeg -loglevel error -y -i in.png -vf scale=1000:-1 -q:v 14 out.jpg`). Fix what you see — overlap, clipped text,
low contrast, empty dead areas, anything dull — then shoot once more. Do at most three look-and-fix rounds.

Do not touch any file outside `design/variations/<name>/`. Do not commit. Report in under 150 words: what the
signature interaction is and how to trigger it, anything unfinished, and the path of the file.
