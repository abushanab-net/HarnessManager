<div align="center">

<img src="app/src-tauri/icons/128x128.png" alt="Harness Manager logo" width="104">

# Harness Manager

**Run Claude Code, Codex, OpenCode, Antigravity, Pi, Oh My Pi, GitHub Copilot, DeepSeek Harness and Grok under several accounts on one computer, side by side.**<br>
See every account's limits, usage and sessions in one window, and keep one set of MCP servers, skills and
prompts for all of them.

[![Latest release](https://img.shields.io/github/v/release/abushanab-net/HarnessManager?label=release)](https://github.com/abushanab-net/HarnessManager/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/abushanab-net/HarnessManager/total)](https://github.com/abushanab-net/HarnessManager/releases)
[![CI](https://github.com/abushanab-net/HarnessManager/actions/workflows/ci.yml/badge.svg?branch=develop)](https://github.com/abushanab-net/HarnessManager/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/abushanab-net/HarnessManager)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-0F6E7A)

[Install](#install) · [Quick start](#quick-start) · [Features](#features) · [Supported tools](#supported-tools) ·
[Command line](#command-line) · [FAQ](#faq) · [Contributing](#contributing)

</div>

## Why

Tools like Claude Code keep one login per settings folder. With a work subscription, a personal one and an
API key, switching means logging out and in, and you lose track of which account still has room.

- **One folder per account.** Every account runs in its own folder, so several run in parallel and nothing
  global changes.
- **Know where the room is.** The 5-hour and weekly limits of every account, when they free up, and which
  account to start next.
- **One place for your setup.** MCP servers, skills and prompts are kept once and written into every tool
  in that tool's own format.
- **A window and a CLI.** The desktop app and `hrm` run the same operations from one core library; most `hrm`
  commands take `--json` for scripts.

## Install

Download the installer from the [latest release](https://github.com/abushanab-net/HarnessManager/releases/latest).

| System | File | Notes |
|---|---|---|
| **Windows 10/11** | `Harness.Manager_<version>_x64-setup.exe` | The primary platform, tested on every change. Installs `HarnessManager.exe` and `hrm.exe` for the current user. |
| Windows on ARM | `Harness.Manager_<version>_arm64-setup.exe` | Experimental, and missing from recent releases: the x64 release runner it is cross-compiled on lacks the MSVC ARM64 build tools, and a release goes out without it. A computer with an earlier ARM64 build gets no update until an ARM64 build is published again. Windows 11 on ARM can also run the x64 installer under its x64 emulation. Neither is tested on an ARM device. |
| macOS | `Harness.Manager_<version>_<arch>.dmg` | Built on the release Mac; the core passes its tests on macOS, the app is not tested there. Signed with a Developer ID and notarized when the release has the Apple signing secrets, otherwise signed ad hoc (macOS then asks for Open Anyway at the first start). |
| Linux | `.AppImage` or `.deb` | Built on the release Linux runner; the core passes its tests on Linux, the app is not tested there. |

The Windows installers are not code-signed, so Windows SmartScreen shows a warning the first time one is run:
choose More info, then Run anyway.

What macOS and Linux lack today: launch at sign-in is Windows only, switching Antigravity between accounts is
Windows only (there Antigravity runs as its one account), and on Linux a new terminal opens through
`x-terminal-emulator` alone.

Silent install on Windows:

```powershell
& ".\Harness.Manager_<version>_x64-setup.exe" /S /D="$env:LOCALAPPDATA\Harness Manager"
```

The app updates itself: it checks for a new version at launch and every hour, and installs only updates
signed by the release key. The notice of a new version opens Settings › Updates, where **Update and restart**
installs it, after naming what it would cut short. The first start after an update shows **What's new** once: the changes of every version since the
one you had, read from the [CHANGELOG.md](CHANGELOG.md) the app carries, so it needs no network.

**Install updates automatically** (Settings › Updates, off by default; `hrm settings auto_update true`) downloads
a new version in the background and installs it once nothing would be cut short: no session started from
Harness Manager is open, no `hrm` command is running, no phone action is being delivered, no sign-in or pairing
is under way, the app is not saving or syncing, and its window is not in front. It looks again every minute and never stops a session to install.
Until then Settings › Updates says what it waits for. The install closes Harness Manager and opens it again, and
the window says so at least a minute before.

### Use hrm in a terminal

- On **Windows**, Setup adds the install folder to your user PATH. Open a new terminal from the Start menu
  and run `hrm --version`. Uninstall removes the entry added by Setup.
- The **Linux .deb** installs `/usr/bin/hrm`. The package manager removes it with the app.
- On the first **AppImage** launch, the app copies `hrm` to `~/.local/bin/hrm`. It refreshes the copy
  when you start a different version. Most Linux distributions include `~/.local/bin` on PATH.
  If your shell needs it, add that folder to its PATH. Use **Settings → Window → Remove** before
  deleting the AppImage, or remove the copied file yourself.
- On **macOS**, drag Harness Manager into Applications and open it there. The first time, choose **Add**
  to link `/usr/local/bin/hrm` to the app. macOS asks for an administrator password. **Not now** skips
  the offer. You can add or remove the link later in **Settings → Window**. If you already trashed the app,
  check that `/usr/local/bin/hrm` points to Harness Manager, then run `sudo rm /usr/local/bin/hrm`.

The **hrm on the PATH** row in Settings shows whether a new terminal finds this copy of `hrm`.

## Quick start

1. **Start Harness Manager.** It adds a main account for each tool it finds installed.
2. **Accounts → Add account:** name it, pick the tool and sign in. Claude accounts sign in inside the app.
3. **Start** opens a terminal as that account. **Start in folder…** picks a project first.
4. **Today** leads with the sessions that wait for you, then what runs now and where you left off. Its New
   session panel says which account to use next, with what is left of every account's limits.
5. **Library** (MCP servers, Skills, System prompts): add something once and tick the tools it should reach.

`Ctrl K` opens the command palette: start an account, run an action, or go to a page, an account, a
session or a setting. `/` puts the cursor in the search box, which searches sessions or filters the page
you are on. The **?** button replays the page's tour.

## Features

- **Accounts per tool, each in its own folder:** Claude Code (`CLAUDE_CONFIG_DIR`), Codex (`CODEX_HOME`),
  OpenCode (`XDG_CONFIG_HOME` / `XDG_DATA_HOME`), Pi and Oh My Pi (`PI_CODING_AGENT_DIR`), GitHub Copilot
  (`COPILOT_HOME`), DeepSeek Harness (`DSH_HOME`) and Grok (`GROK_HOME`) accounts run in parallel. Antigravity keeps one login, so starting another Antigravity account swaps the saved login (on
  Windows). Accounts can be renamed and are grouped by tool.
- **VS Code with chosen accounts:** a folder opens in a VS Code window whose Claude Code and Codex extensions use the
  accounts you pick, while other windows keep theirs. The choice is remembered per folder. Today, a project's card, the
  start menus and `hrm code` all open one, and a Claude Code or Codex session can be resumed there. Subscription accounts only for now.
- **Limits:** Claude limits come from the numbers Claude Code saves, and can optionally be read live with
  the saved login while it is valid. Codex limits come from its session logs. Antigravity's come from `agy -p /usage`, which
  reports only the account signed in now; the other Antigravity accounts keep their last reading. Grok's come from its own log, and can be read live like Claude's. Accounts
  says in words when every limit is back, and an API-key account can have a daily spending cap.
- **Resets and credits:** see what Codex and Claude Code report in Limits, and open the tool or its Usage page to manage them.
- **Usage, a page of its own:** the tokens and cost of the last 7, 14 or 30 days, day by day and by project,
  account and model, with a CSV export; Today adds a year of activity and the latest replies, with the
  request log behind a button. Each account's own logs are read once and counted once.
- **Projects, inside Sessions:** every folder your tools ran in, as one list (All projects): sessions, tokens
  and cost at API list prices, each project's share, and what runs there now. Pin a project to the shelf on
  Today and Sessions; open one to see only its sessions.
- **Sessions:** every tool's sessions in one place, with one filter line, the running ones on top, and groups by
  project, date, account, tool or tag. The search matches titles; **In conversations** also finds the sessions whose
  prompts, answers or tool output hold the text (this computer's session files, read at each search; nothing of them
  is stored). Tag sessions and projects with your own labels. **⋯ → Rename…** names a Claude Code or Codex session
  the way the tool's own rename does (Claude Code's `/rename` line at the end of the session's log, Codex's line in
  its `session_index.jsonl`), so the tool's resume list shows the name too; names given in the tools show here as
  well. A session that is open is renamed once it closes, or with `/rename` inside it. A reading view shows the
  steps, failed commands, answers and changed files, and follows a running session live. Resume reopens a
  session in its own account; **Resume ▾** or **⋯ → Resume as** continues it with another account of the same tool
  (when the first is out of room, say): a copy goes into that account's folder, and the original stays as it is.
  Under **Continue in another tool**, a Claude Code session goes to Codex and a Codex session to Claude Code: the
  conversation is written out as Markdown and the other tool starts in the session's folder, told to read it and
  carry on. Sessions start and resume without permission prompts (Claude Code `--dangerously-skip-permissions`,
  Codex `--dangerously-bypass-approvals-and-sandbox`); `hrm settings bypass_permissions false` turns that off.
- **Needs you:** a Claude Code session started from Harness Manager says whether it is working, waiting for you
  or done, through a hook it is started with (`hrm settings session_hooks false` turns it off). The hook comes
  from a file in Harness Manager's own folder: no account's files change, and sessions started elsewhere are not
  touched. A session that waits for a permission or an answer leads Today, and shows on its row, in the tray and
  in a message, and Show brings its terminal to the front. A permission request or a question can be answered on
  Today (approve once, deny, or one of the question's options) while the terminal prompt stays answerable;
  after `request_seconds` (5 minutes) only the terminal answers it. A Claude subscription account can also start with
  Claude Code's own Remote Control.
- **Switch at a limit:** off by default. With **Settings › Sessions › Switch account at a limit**
  (`hrm settings switch_at_limit true`), a Claude Code or Codex session started from Harness Manager that stops at
  its account's limit is resumed in a new terminal under the next account of the same tool that has room: the
  account Use next names among your subscriptions, through the same copy Resume as makes. Harness Manager reads
  the limit from the session's own log (Claude Code records the refused turn, Codex the account's limits after each
  answer), so a session started elsewhere is never touched. The new terminal says which account the session came
  from, the first terminal says where it went once its tool closes, the window shows a message, and the session's
  page reads "continued from account …". The first session stays open as it is. A session never moves to another
  tool, to an API key or to a routed account, and `-p` and `exec` runs are left to their caller. An account that
  reached its limit is not chosen again before its reset, and one that just took a session over hands none on for
  15 minutes. When no other account has room, the session stays where it is and the same places say so. You are
  responsible for using your own accounts within each provider's terms.
- **Sessions that talk to each other:** a session and the ones it started may run under other accounts and tools.
  **⋯ → Family status** shows each of them with its state (working, waiting for you, done, open or closed), what it
  last asked and answered while it is open, what it reported, and the day's messages; `hrm family <session>` prints the same.
  **⋯ → Tell…** (or `hrm tell <session> <text>`) sends a session a message, carried the way its tool takes one:
  Claude Code gets it from Harness Manager's hook at its next tool call or turn end, and a background hook started at
  each turn end wakes an idle session with it; Codex gets it through `codex queue` at its next turn, which an open session that waits at its prompt starts by itself, and a Codex session at work is handed it by the same hook at its next tool call (built from Codex 0.178.0, not yet seen in a live turn: known limit KL-23). GitHub Copilot,
  OpenCode, Pi and Oh My Pi sessions take one too, a Grok session at its next step (on Windows also at its empty prompt), and DeepSeek Harness while its web server runs from Harness
  Manager. A session of Antigravity or of the main OpenCode account takes none, and one sent to it is refused at once
  (known limit KL-26). `hrm tell` typed in the shell of a session Harness Manager runs is that session's message, under the rules of its `send`, and not yours; `hrm reply` typed there reaches no terminal and `hrm stop` that session alone, and a command whose parent program has ended is refused. Sessions Harness Manager starts also get its
  `harness-manager` MCP server for this launch only (no account's files change): `family`, `send` (to its own family
  unless `hrm settings messages_any_session true`, and at most 30 messages an hour from one session), `inbox` and
  `report`. A message always reads as coming
  from a session or from you through Harness Manager, never as the user's prompt, and can never approve a permission.
  A session on another of your computers is told once that computer turns on **Take messages from your other
  computers** (off by default): over the direct connection at once, through the hub within seconds, or through the sync folder within a
  minute (sealed with the ring key on a hub, signed by the computer that wrote it in the folder, where only a paired computer or one that was known when you turned this on is listened to); until it is taken, the message waits here and is offered again. A message waits a day for its session; `hrm mail` lists the last day's as queued, delivered (its session took it), answered (its session replied to the sender), expired or failed. The rows are deleted after a week. A session's `send` answers before a slow delivery ran (to Codex, to another computer); when that delivery fails, Harness Manager tells the sending session in a message of its own. A message left queued because the process that carried it ended first is carried again the next time a session starts or calls one of these tools.
- **MCP servers, skills and prompts, kept once:** each MCP server is written into every tool you tick.
  Skills live once in `~/.agents/skills` and are linked into each tool; Discover installs skills from
  GitHub repositories. A different skill of the same name that was in the store, and the folders Import skills takes
  over, are kept in `.hrm-backup` beside them. A ledger records what Harness Manager wrote, so it only ever removes its own entries.
  A switch on System prompts (`hrm settings agent_hint true`; off by default) adds a short block to the end of
  every account's prompt file, between Harness Manager's own marks: how an agent reads `hrm list`, and that it
  uses another account only when you allow it. Off takes the block out; your own text is never changed.
- **Apps:** every copy of each tool on this computer and how it was installed (the vendor's installer, npm,
  winget, Homebrew, Scoop or Chocolatey), its version and the newest one from its vendor, and install, update
  or remove a duplicate copy in a terminal you can watch.
- **API keys and a local router:** Add account takes a saved key, a new one or the address of your own server
  (no key needed), reads its models, tests it, and can name backups. Keys saved this way are connections, listed
  in Library › Connections with the accounts that use them. API-key accounts keep their key in the system credential store (see the
  FAQ), and only the launched process receives it. A local router on 127.0.0.1 sends routed accounts to
  providers, moves to the next one when a provider fails, and converts between the Anthropic Messages and
  OpenAI Chat Completions formats. Subscription logins never pass through it. DeepSeek is a built-in preset
  (`hrm provider list` shows the command that adds it): its OpenAI-format endpoint, its Anthropic-format one
  for Claude Code routes, both models and their list prices, with cache hits counted from the usage it returns.
  Codex can be routed as well, to a provider that serves `/responses`: the router passes its requests on
  unchanged. An API-key account of Claude Code or Codex that points at an endpoint of your own (a gateway, a
  local model server) goes through the router by itself, with no provider or route to set up; a plain vendor
  key still goes straight to the vendor. Such an account can have the line its tool names itself with ("You
  are Claude Code, ...") removed or replaced. Only that line changes: the rest of the instructions stays,
  because it tells the model how to use the tools.
- **Backups:** automatic and manual, of the account list, settings, what Harness Manager wrote into each
  tool, and the skills it manages. Backups never hold keys, logins or MCP env and header values. A backup also
  holds the history: every request with the computer it ran on and the cost it was valued at, the sessions, the
  limit readings, the tags, the other computers (names and certificates, never keys) and the archived sessions;
  with Include transcripts on, this computer's session transcripts too. With a sync folder chosen, every
  backup is also copied to `backups\<this computer>` there, so a fresh computer finds its history beside the
  journal. **Restore is a merge:** Settings › Backups › Restore… takes a backup (this computer's or one from
  the sync folder), the sync folder itself, or a zip or folder from elsewhere, shows what it holds (computers,
  requests, tokens, sessions, limit history, archived transcripts, the newest date) and merges it by the same
  rules sync uses, so nothing is counted twice and restoring again adds nothing. When the source names this
  computer, "Restore and continue as <name>" takes over that identity (its id, a new incarnation, so the other
  computers see a continuation); otherwise the restored computer stays a past computer in the lists. A restore never
  brings a pairing back: pair the computers again. Restoring
  a backup from the list itself puts the account list and settings back too, but never the sync or archive
  settings: those stay as this computer has them, and an account left out here or in the backup stays left out. **The
  archive** is off until you choose an age (Never by default, since it deletes the tools' files); then it moves
  the transcripts of sessions older than that out of the tools' folders into `archive\<this computer>` in the
  sync folder and into a folder of your choice, compressed, each copy checked byte for byte before the original
  is deleted, once a day while the app runs and with Archive now. The session stays in the list with an
  "archived" pill and its numbers, and reads from the archive. **Restore** (or `hrm archive restore <account>
  <id> [--resume]`) puts it back where its tool keeps it, a file already there is never overwritten, and
  resumes it. A backup made with transcripts brings back the sessions a tool has deleted since (Claude Code
  deletes transcripts after `cleanupPeriodDays`): they are listed as archived and restore the same way.
  Settings › Session archive and Today's Needs attention warn about a Claude account whose sessions nothing copies before Claude Code deletes them, Preview
  (`hrm archive preview`) shows what an age would move and free, and "Leave out accounts" keeps an account's
  sessions out of the archive and backups. Optional rules archive very large sessions early and delete
  archived sessions after a while (this computer's own copies only). Archive copies and backups are not
  encrypted unless "Encrypt the copies" is on: then copies, their sidecars and the transcripts in backups are
  sealed with the ring key the hub uses, and open only on a computer that holds it (keep the recovery key).
  Usage is never touched.
  The checks to run with the real tools are in [docs/session-recovery-checks.md](docs/session-recovery-checks.md). **Welcome back:** when a
  sync folder is chosen and it holds history, the app offers to restore it and continue as the computer of
  that name, to restore it as a new computer, or to start fresh.
- **Computers:** the Computers page (opened from this computer's name in the top bar, or from Settings)
  connects your computers in one of three ways. **A shared folder**
  (OneDrive, Google Drive, SMB, a NAS): each computer publishes its usage, sessions, limit readings and tags
  there as an append-only journal, which the others merge into their own database. Every request keeps its id
  and the cost it was valued at, so nothing is counted twice and nothing is re-priced. The page shows a row
  per computer with how it is reached and when it was last heard from; Sync now runs a round at once. With sync
  on, Today adds every computer up and gets an "All computers · This computer" switch, Sessions gain a
  Computer filter (a session open elsewhere says "running on <name>"), and the computer switcher in the top
  bar shows which computers were heard from recently. With sync off, nothing changes. **Encrypt the sync folder**
  (on by default) seals everything in it with your recovery key, backups and archived sessions too, so whoever can
  open the folder reads only file names. Each computer needs that key once: Computers asks for it. A folder already in use
  is encrypted by the app once every computer in it runs a version that can.

  **One way at a time:** a computer syncs through a hub you host, through a shared folder, or directly, and every
  computer must use the same one. The Computers page offers the three until you choose, then shows only the one in
  use; Change how you sync… switches, and says what stops.

  **Directly:** two computers talk to each other straight over the network, so what runs on each and new history
  arrive within seconds, while both are on and can reach each other. Pair them once with a six-digit code (Pair a
  computer… shows it on one computer and takes it on the other, with an address for a computer on another network);
  each then holds the other's certificate, and every connection is mutual
  TLS that only paired computers can open. They find each other by mDNS on the same network; across a VPN give
  the computer an address (⋯ › Details on its row), a stable name or IP. Journal chunks are signed by the computer they come
  from, and a computer reachable only through another paired computer is relayed. Forget removes a computer
  and its certificate (what was merged from it stays), and nothing of it is taken any more, not from the folder, the
  hub or a computer that relays it either, until you pair the two again or let it back. A lost computer must also be
  forgotten on your other computers and removed from the hub and the folder: it can read what is there until then.

  **A hub you host:** the recommended way: a small service on a VPS behind Caddy, in Docker
  (`deploy/hub/`), that every computer pushes its journal to and pulls the others' from, with presence
  and transcripts, from any network and without a VPN. The first
  computer sets it up with the hub's admin token, its setup key (Computers › Join with a code… ›
  This is my first computer…), and makes the
  **ring key** that seals everything before it leaves: chunks, presence and transcripts reach the hub as
  ciphertext the hub cannot open, and only the signed device records (names, ids, keys, project roots) are
  plain. The key is shown once as the **recovery key**, 8 groups of 4 letters and digits for your password
  manager; the hub's ⋯ menu shows it again. You need it only if you lose all your computers. To add another
  computer, Add a computer… on one already there shows a six-digit code, good once and for ten minutes; type it on
  the new one, check that both show the same three words, and Approve or Reject. The hub never gets the code, and the
  ring key and the vault key of Sync API keys go over sealed with the approval. Start the hub over… (⋯) empties the hub and makes a new key; each
  computer keeps its history and joins again. While the app runs it keeps the hub's events
  socket open and pulls on each change, falling back to a round every 30 s. What the hub can see: who the
  computers are, how much each sent and when. What it cannot: a single request, session, prompt or transcript.
  [deploy/hub/README.md](deploy/hub/README.md) sets one up.

  **Sync API keys:** off by default. Turn it on (Computers › Sync API keys) and the API keys of your accounts
  and your router providers reach your other computers that turn it on too, whichever way
  they sync. They travel sealed with a **vault key**: the first computer makes it and shows it once. A computer you
  approve on your hub gets it with the approval; on any other you type it. Pairing two computers directly does not carry it, so a computer you paired but did not give the
  key to gets nothing it can read, and neither does the hub or the folder. Each computer saves the keys in its
  own credential store. A key changed or deleted on one computer is changed or deleted on the others at their
  next round. Logins stay on each computer: sign in there. If a computer with key sync is lost, make a new
  vault key (⋯ › Make a new vault key…), type it on the computers you keep, forget the lost one, and replace
  at each provider the keys listed under ⋯ › Keys in the vault…: Harness Manager cannot take back what that
  computer already holds.

  **Resuming elsewhere.** With Carry transcripts on, each computer also shares its session transcripts
  (compressed; a transcript over 20 MB stays home, and up to 200 MB per computer is kept, the oldest going
  first). A session from another computer can then be read here, fetched the first time, and resumed here
  with **Resume here** when this computer has the same repository and an account of that name for that tool;
  otherwise the row says why. Resuming is a fork: the transcript is copied where the tool looks for it here
  (Claude Code is started with `--resume <copy> --fork-session`, Codex with `-C <clone> resume <id>`, OpenCode
  imports the export, Pi and Oh My Pi get the log under their sessions folder; Antigravity is read-only) and
  the original on the other computer is never written. Only the conversation comes across: files changed since,
  attachments and running shells do not, so pull the branch first.
- **Desktop comforts:** closes to the tray, with every account's limit meters a click on the tray icon away;
  launches at sign-in (Windows); dark, light or as the system is; three text sizes (Settings › Appearance);
  a diagnostic log; and a guided tour of each page.

## Supported tools

| | Claude Code | Codex | OpenCode | Antigravity | Pi | Oh My Pi | GitHub Copilot | DeepSeek Harness | Grok |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| Several accounts at once | ✓ | ✓ | ✓ | one at a time | ✓ | ✓ | ✓ | ✓ | ✓ |
| Subscription login | ✓ | ✓ | ✓ | ✓ | `/login` in the tool | `/login` in the tool | `copilot login` | keys saved in the tool | ✓ |
| API-key account | ✓ | ✓ | ✓ (OpenCode 2) | | ✓ | ✓ | ✓ | ✓ | ✓ |
| Through the local router | ✓ | ✓ | ✓ (OpenCode 2) | | ✓ | ✓ | ✓ | ✓ (0.3) | ✓ |
| Limits | 5-hour and weekly | 5-hour and weekly | | the signed-in account's | | | premium requests | prepaid balance (API key) | share of the plan's credits |
| Tokens and cost | ✓ | ✓ | ✓ | | ✓ | ✓ | ✓ | ✓ | ✓ |
| Sessions | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| MCP servers and skills | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ (MCP from 0.3) | ✓ |
| Prompt file | `CLAUDE.md` | `AGENTS.md` | `AGENTS.md` | `AGENTS.md` | `AGENTS.md` | `AGENTS.md` | `copilot-instructions.md` | | `AGENTS.md` |

Pi and Oh My Pi share one session format, so one parser reads both; each account is its own
`PI_CODING_AGENT_DIR`.

**DeepSeek Harness (`dsh`)** has no terminal UI: Start opens its web UI (`dsh web`; a second account gets a port
the system picks), and `hrm run <account> -- headless "job"` runs one job. Its session logs, which it uploads to
DeepSeek by default when it uses DeepSeek's API, are not uploaded from sessions Harness Manager starts: it passes an
overlay (`--patch`) that turns that off, and the tool's own YAML is never edited. From 0.3, MCP servers, routed
accounts, messages, live states and renames work too. For messages, states and renames, Harness Manager talks to the
web server's API with the launch token it prints, so they reach a server `hrm run` started. Before 0.3, MCP servers
reach a profile only when it mounts `@deepseek-ai/dsh-mcp-manager` itself.

**Grok (`grok`)** takes no hooks or servers on its command line, so Harness Manager writes two things into each Grok
account's folder: `hooks/harness-manager.json` and a `harness-manager` entry in `config.toml`. A session you start
yourself ignores both, and turning `session_hooks` off removes them at the next start. A Grok hook can refuse a tool
call and cannot approve one, so on Windows the session runs in a terminal Harness Manager can read: your answer is
typed at Grok's own prompt, and only while the screen shows that same call. On macOS and Linux you answer permissions
in the terminal (known limit KL-34).

To add a tool, write an adapter in `crates/core/src/harness/` next to `claude.rs` and `codex.rs`.

## Command line

`hrm` runs the same operations as the window. Commands that print data take `--json`; `hrm help <command>`
shows each one's options.

```text
Accounts
  hrm list [--refresh]                       accounts with plan, limits, tokens and open consoles
  hrm show <account>                         one account in detail
  hrm add <name> [--harness codex] [--email alex@example.com] [--api-key | --connection <id> | --route <id>] [--no-login]
          [--base-url <url>] [--model <id>] [--intro <text>]   an API-key account's own endpoint (below)
  hrm login <account>                        sign an account in
  hrm remove <account> [--delete-home]       remove it, and with --delete-home its folder
  hrm key set|delete <account>               the API key of an API-key account
  hrm init                                   add a main account for each installed tool
  hrm import [<path>]                        accounts of the old claude-accounts.ps1 launcher
  hrm harnesses                              the supported tools and which are installed

Running
  hrm run <account> [-- <args>]              the tool as that account, in this console
  hrm start <account> [--cwd <folder>]       the same, in a new terminal
  hrm code <folder> [--claude <account>] [--codex <account>] [--closed]   the folder in VS Code, its extensions
                                             on those accounts; without accounts, the ones remembered for the folder
  hrm open                                   the desktop app

Limits and usage
  hrm quota <account> [--live]               an account's limits; --live asks now (Claude, Antigravity)
  hrm usage [--days 7] [--profile <account>] tokens per account and day
  hrm overview [--days N] [--harness <id>]   cost at list prices, requests, tokens, cache hit rate
  hrm requests [--days N] [--limit 30]       every model response, newest first

Sessions and projects
  hrm sessions [--group project|date|account|tool] [--open] [--project <key>] [--tag <tag>] [--search <text> [--text]]
  hrm session <account> <id>                 one session as a transcript
  hrm resume <account> <id> [--cwd <folder>] reopen a session in a new terminal
  hrm resume <account> <id> --as <other>     continue it with another account (of another tool: handed over)
  hrm rename <account> <id> <name>           rename a Claude Code or Codex session, as the tool does
  hrm family <session>                       how a session's family is doing (session: <account>/<id>, <tool>/<account>/<id> or the id)
  hrm tell <session> <text>                  send a session a message (<computer>/<tool>/<account>/<id> for another computer)
  hrm mail [--session <session>]             the day's messages and how each went
  hrm tag session|project <key> [<tags>…]    set the tags (none clears them)
  hrm tags                                   every tag and how often it is used
  hrm link <child> <parent>                  show a session under another (keys <tool>/<account>/<id>)
  hrm unlink <child>                         show a session on its own, whatever its tool says
  hrm projects list|rename|merge|reset       the projects and their names
  hrm index status|refresh [--all]           the session index the pages read

Shared setup
  hrm sync [--relink]                        bring every account in step
  hrm mcp list|add|remove|enable|disable|import
  hrm skills list|install|remove|enable|disable|import|check
  hrm prompts list|add|enable|show

Router
  hrm provider list|add|test|remove          connections: endpoints and their keys (--no-key for your own server)
  hrm route list|add|remove                  failover or aggregate routes
  hrm router serve|status|stop|log|models    the local router

Computers
  hrm computers status|now|set|encrypt|pair|join|peers|forget|remember|serve
  hrm transcripts                            transcripts carried and known from the other computers
  hrm resume-here <computer>/<tool>/<account>/<id> [--cwd <folder>]
  hrm hub join <url> --code <c> | --admin    --admin asks for the token (in a script: --admin <token>)
  hrm hub invite                             shows a code, then asks you to approve the computer that used it
  hrm hub status|leave|start-over
  hrm ring show|enter [<key>]                the recovery key
  hrm computers keys on|enter|off|status|show|rotate   key sync: API keys between your computers

Upkeep
  hrm settings [<key> [<value>]]             read or change a setting
  hrm secrets check                          which credential store this computer uses, and whether it works
  hrm cleanup [--dry-run]                    remove temporary files failed operations left (the app does it hourly)
  hrm backup [--with-transcripts|--no-transcripts]   a backup now; without a flag the setting decides
  hrm restore <zip|folder> [--adopt] [--preview]
  hrm archive status|now                     old transcripts into the archive
```

### Example: Claude Code and Codex on a model gateway of your own

Both accounts below run against a gateway on the local network that serves open models, such as
[MirbadLLM](https://github.com/samykabu/MirbadLLM). The host and the model are examples; use your own.

```sh
# Claude Code. The address has no /v1, and the tool's opening line is replaced.
hrm add mirbad-claude --api-key --base-url http://gateway.lan:8080         --model qwen3-coder --intro "You are a coding assistant."

# Codex. The address ends in /v1, and the opening line is removed.
hrm add mirbad-codex --harness codex --api-key --base-url http://gateway.lan:8080/v1         --model qwen3-coder --intro=""

hrm run mirbad-claude
hrm run mirbad-codex
```

- `hrm add` asks for the gateway's key. In a script, set `HRM_API_KEY` instead.
- An API-key account with `--base-url` or `--intro` goes through the local router by itself. There is no
  provider or route to add, and the router starts with the account.
- `--intro "<text>"` replaces the line the tool names itself with ("You are Claude Code, ..."), and
  `--intro=""` removes it. Without `--intro` the line stays as the tool sends it.
- `--model` is the name the gateway lists under `/v1/models`. When the gateway reports the model's context
  window there, the tool is told that size.
- Without `--base-url` the account uses the vendor's API: Anthropic for Claude Code, OpenAI for Codex.

## FAQ

**Where are my logins and keys?** Logins stay where each tool saved them, in that account's folder.
Harness Manager never refreshes a subscription login. It sends one nowhere, except that with live Claude limits on, a
Claude account's access token goes to Anthropic to read that account's limits. Antigravity is the one exception to
"never copies": it has a single login for the whole computer, so on Windows a copy per account is kept in the
credential store and put in place when that account starts; on macOS and Linux Antigravity runs as its one
account.

API keys, router provider keys, the env and header values of your MCP servers, and this computer's device key,
ring key and hub token are in the system credential store: Windows Credential Manager, the Keychain on macOS,
the Secret Service on Linux (GNOME Keyring, KWallet). They are not in command-line arguments, logs or backups.
The account list keeps each MCP value's name with `null` in place of the value. One exception: a value the
store refuses (too large for it, for example) stays in the account list, and the log says so. Each tool you tick
for an MCP server also gets its real values in that tool's own config file, since the tool reads them there.

What happens on a macOS or Linux computer where that store cannot be reached, for example a Linux server
without a desktop session? There the same secrets go into one file, `secrets.json` in the data folder, which
only your user can read. The file is not encrypted, so it is as safe as your account on that computer. When the
store answers again, a Harness Manager process that reaches it moves each value into it the next time it reads
that value. `hrm secrets check` writes, reads back
and deletes a probe credential and tells you which of the two a computer uses.

**What does it store?** The data folder is `%APPDATA%\HarnessManager` on Windows,
`~/Library/Application Support/HarnessManager` on macOS and `~/.local/share/HarnessManager` on Linux. It holds
`profiles.json` (the account list), `settings.json` (this computer's settings), `hm.db` (usage, sessions, the
ledger, the journal), `backups/`, `logs/`, and with sync on `device.crt`, `journal-cache/` and `transcripts/`.
In Settings you can point the account list at a OneDrive folder to share accounts between computers. Logins are
not synced, and API keys only with Sync API keys on, sealed. With live Claude and Grok limits on, a Claude account's
access token goes to Anthropic, and a Grok account's to xAI, to read its limits.

**What goes over the network?** Update checks for Harness Manager (GitHub releases, every hour) and for the tools
on the Apps page, the model price list (models.dev, once a day), and the skill repositories you browse in
Discover. Live Claude and Grok limits are off unless you turn them on. A DeepSeek API-key account's balance is read from
DeepSeek with that account's key. An API-key account or router provider with its own address has that endpoint's
model list read when a session starts (for the model's context window) and when you test the provider. With phone
alerts on, the computer asks the push relay to wake the phone: the relay gets the phone's handle and the kind of
alert, nothing of what happened. The router only sends what an API-key account asks it to send. The shared folder,
the direct connection and the hub carry data only when you turn them on.

**Does it change my existing setup?** It adds its own entries and records them in a ledger. It never removes
your own MCP servers, skills or settings.

**I used the old `claude-accounts.ps1` launcher.** Its accounts are imported on first start.

## Known limits

What Harness Manager does not do yet, or cannot do, is tracked in [docs/known-limits.md](docs/known-limits.md). Each
open limit has an id (`KL-n`), the reason, and a verdict: fixable, a workaround, or not possible. A fixed limit leaves
the list in the pull request that fixes it.

## How it works

The app and `hrm` are thin; the rules are in `hrm-core`, and `crates/core/src/service.rs` holds the
operations both call, so the window and the command line behave the same.
[The architecture guide](docs/architecture.md) walks through each part, including three common flows:
- [Starting an account](docs/architecture.md#how-a-start-works): each account gets its own folder through its environment.
- [Shared MCP servers, skills and prompts](docs/architecture.md#mcp-servers-skills-and-prompts): kept once, written into each
  tool in its own format, with a ledger of what was written.
- [The local router](docs/architecture.md#the-local-router): failover, the token, and the format conversion.

The pages read an index, not the tools' folders. The `sessions` table in `hm.db` holds every session the
tools' scans found (this computer's, the other computers' merged journals, and the archived ones) with the
columns the pages filter and sort on, plus an FTS5 table for the search; the Sessions page reads it in pages of
50 rows, however many session files exist. A folder watcher on the tools' session folders (`notify`) puts a
changed file into the index within about a second and the window redraws in place; the periodic refresh
(every five minutes by default) walks every folder as the safety net. `hrm index status` shows the rows per
tool, the last refresh and whether the watcher is on; `hrm index refresh` walks now, `--all` reads every file
again.

## Repository layout

- `crates/core`: `hrm-core`, the rules: tool adapters, accounts, launching, usage, sessions and the index,
  shared setup, apps, backups and restore, the archive, secrets, sync
- `crates/cli`: `hrm`, the command line
- `crates/router`: the local router (runs inside `hrm` as `hrm router serve`)
- `crates/hub`: `hrm-hub`, the hub service; `deploy/hub/` runs it in Docker behind Caddy
- `crates/fakeharness`: the test stand-in for the tools
- `app/src-tauri`: the Tauri desktop app; `app/ui`: its interface, plain JavaScript modules
- `e2e/`: the desktop app's end-to-end tests (`app.e2e.mjs`) and design checks (`design.e2e.mjs`)
- `scripts/`: build and test
- `.github/workflows/`: CI (`ci.yml`) and releases (`release.yml`)
- `docs/`: architecture, diagrams and design records

## Contributing

Bug reports and pull requests are welcome. For a security problem, see [SECURITY.md](SECURITY.md) instead.

**Build and test.** You need Rust (stable), Node.js 24 or later, PowerShell 7 and WebView2 (part of
Windows 11). The UI tests run on Windows only.

```powershell
pwsh scripts/build.ps1             # release hrm.exe and the NSIS installer
pwsh scripts/test.ps1              # build, every Rust test, then the desktop app UI tests
pwsh scripts/test.ps1 -Installed   # the same, then the UI tests again against the installed app
```

`scripts/test.ps1` runs `npm install` in `e2e/` the first time (for `playwright-core`). The UI tests
(`node e2e/app.e2e.mjs`, after `cargo build --workspace`) start the real app in a sandbox, with a fake tool
standing in for each harness, and drive the window over the WebView2 DevTools protocol. The same run checks
the design rules in `e2e/design.e2e.mjs` (sizes, type and the page head of every page). Screenshots of every
screen land in `e2e/.work/shots`. Switches for the UI tests:

| Variable | Effect |
|---|---|
| `HRM_E2E_SYNC=1` | also the tests of a second computer in a seeded sync folder |
| `HRM_E2E_PEERS=1` | also pairing with a second computer run by `hrm computers pair` |
| `HRM_E2E_HUB=1` | also the hub tests, against `target/debug/hrm-hub.exe` |
| `HRM_E2E_ONLY=<text>` | only the tests whose name contains the text; `HRM_E2E_REPEAT=<n>` runs them n times |
| `HRM_E2E_APP_DIR=<folder>` | drive an installed app and its `hrm.exe` instead of the debug build |

`scripts/test.ps1` and CI set the first three. The test switches inside the app and `hrm` (a mock update
server, a fake terminal, a private credential prefix) are honoured only in a debug build or when `HRM_HOME`
is set, so an installed copy on its real data ignores them. To try `hrm` by hand without touching your real
data, set `HRM_HOME` and `HRM_PROFILES_HOME` to empty folders and `HRM_CRED_PREFIX` to a name of your own.

**Pull requests.**
1. Run `git config core.hooksPath .githooks` once per clone; every push then runs `scripts/test.ps1`.
2. Branch from `develop` (or fork) and open a pull request into `develop`. CI must pass, and a pull request
   needs one approving review.
3. Rules go in `crates/core` with a test; anything visible in the window gets a step in `e2e/app.e2e.mjs`,
   and a change to a page's measurements a line in `e2e/design.e2e.mjs`; a bug fix comes with the test that
   would have caught it.
4. Keep the security rules in [SECURITY.md](SECURITY.md). A change that breaks one is not merged.
5. Write commit messages as a short sentence about what the user gets, and keep each change small.

**CI and releases.** `.github/workflows/ci.yml` runs on every pull request and every push to `develop` that
changes more than documentation. On Windows it builds once, then runs the Rust tests and the UI tests (with the
three across-computers switches) at the same time; on macOS and Linux it runs the tests of `hrm-core` and the
hub (and on Linux the push relay's too). The jobs run on the project's self-hosted runners, named by the
`RUNNER_*` repository variables; a missing variable fails the job. Pull requests from forks and from Dependabot
run on GitHub's own runners, and those from forks wait for the owner's approval.
Before a release, the commit that sets the version gives it an entry in
[CHANGELOG.md](CHANGELOG.md) (the file says how): the app shows those entries after the update, and a test
fails when the version has none. To release, tag the commit on `develop` whose `Cargo.toml` and `tauri.conf.json` have that version
(`git tag v1.0.1; git push origin v1.0.1`); a tag that differs builds nothing.
`.github/workflows/release.yml` runs `ci.yml` first and builds nothing unless it passes. It then builds
Windows (x64, and ARM64 as an experimental build), macOS and Linux into a draft release, signs the update
files, pushes the hub's image to `ghcr.io`, publishes the release with the `latest.json` that installed copies
check, and keeps only the newest two releases (their tags stay). A failed or cancelled build discards the
draft: run the release again with Re-run all jobs, since Re-run failed jobs would build for the deleted draft. Only maintainers can push release tags.

The phone app lives in a private repository and shares the desktop's version. Each release also carries its signed
Android APKs (`harness-manager-android-<version>-<abi>.apk`) and `android.json`, which the phone app reads to update
itself. The `android` job builds them from the app repository at the same tag, so the order is: tag the app repository
first (with `pubspec.yaml` at that version), then tag this one. The job fails, and with it the release, when the app's
tag is missing or its version does not match. To add or replace the Android assets of a release that is already
published, run the workflow by hand: `gh workflow run release.yml -f tag=vX.Y.Z`. Only the `android` job runs then.

## License

[MIT](LICENSE). The tool icons in `app/ui/icons` are trademarks of their owners and are used only to name
each tool; see [app/ui/icons/README.md](app/ui/icons/README.md).
