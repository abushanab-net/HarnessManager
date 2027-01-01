# How Harness Manager works

This page describes Harness Manager as the code builds it today: the crates, the data folder, how an account
starts, where secrets go, how computers share their history, the desktop app and its interface, and the tests.
Each section names the files it describes, so every statement can be checked there. The README covers install
and use.

```mermaid
flowchart LR
  ui["app/ui<br>JS modules"] -- "call(op, args)" --> app["app/src-tauri<br>OPS table"]
  cli["crates/cli<br>hrm"] --> core
  app --> core["crates/core<br>hrm-core: service.rs and the rules"]
  core --> tools["tool adapters<br>harness/*.rs"]
  core --> data[("data folder<br>profiles.json, settings.json, hm.db")]
  core --> store[("credential store<br>or secrets.json")]
  cli -- "hrm router serve" --> router["crates/router<br>127.0.0.1"]
  core -- "journal chunks" --> folder["shared folder"]
  core -- "mutual TLS" --> peer["paired computer"]
  core -- "ring-key sealed" --> hub["crates/hub<br>hrm-hub"]
```

## The idea: launch, don't switch

Tools like Claude Code keep one login per settings folder. Some account switchers rewrite that one folder or
one global config each time you switch. Harness Manager gives every account its own folder and starts each
console with that folder in its environment. Nothing global changes, so accounts run side by side, and a crash
leaves no tool pointed at the wrong account. A routed account gets the router's address the same way, in its
own launch environment.

## Words used here

| Word | Meaning | Example |
|---|---|---|
| Tool (harness) | A coding tool Harness Manager runs | Claude Code, Codex, OpenCode, Antigravity, Pi, Oh My Pi, GitHub Copilot, DeepSeek Harness, Grok |
| Account (profile) | One account of one tool, with its own folder | `work-max` (Claude Code) |
| Kind | How the account pays | `subscription` (the vendor's login), `api_key`, `routed` |
| Main profile | The tool's own default folder, such as `~/.claude` | added on first start for each tool found |
| Provider | An API endpoint, its format and its models, used by routes | an Anthropic or OpenAI-compatible endpoint |
| Route | Providers tried in order (failover) or merged into one model list (aggregate) | `team` |
| Item | Something kept once and written into many tools | an MCP server, a skill, a prompt |
| Computer (device) | One installation, with its own id, name and incarnation in `settings.json` | `WORKSTATION` |

## The crates

The workspace (`Cargo.toml`) has eight members.

| Crate | Package | What it owns |
|---|---|---|
| `crates/core` | `hrm-core` | Every rule: the tool adapters, the account list, launching, limits, usage, sessions and the session index, projects, MCP servers, skills and prompts, apps, backups, restore, the archive, secrets, the sweep, the journal and the sync transports |
| `crates/cli` | `hrm` | The command line over hrm-core (`main.rs` holds the clap definitions; `router_cmd.rs` the `router` subcommands) |
| `crates/router` | `hrm-router` | The local router; it runs inside `hrm` as `hrm router serve` |
| `crates/hub` | `hrm-hub` | The hub service a computer can sync through (`lib.rs`, `main.rs`); `deploy/hub/` runs it in Docker behind Caddy |
| `crates/companion-proto` | `companion-proto` | What the phone app and the computer share: pairing, the `/c1` API types, the hub mailbox and its sealed messages, relay signing; the phone app pins it by git revision |
| `crates/push-relay` | `hrm-push-relay` | The push relay that wakes phones through FCM and APNs; `deploy/push-relay/` runs it in Docker |
| `crates/fakeharness` | `fakeharness` | The test stand-in, copied under each tool's name; it performs a tool's login and records how it was launched |
| `app/src-tauri` | `hrm-app` | The Tauri 2 desktop app: window, tray, limits popup, updater, background loops |

`crates/core/src/service.rs` holds the operations the app and the CLI share; both call it, and its views are
plain serializable values. `hrm-core`'s modules are listed in `crates/core/src/lib.rs`.

## The data folder

`ctx::data_dir()` in `crates/core/src/ctx.rs`: `HRM_HOME` when set, else `HarnessManager` in the platform's data
folder (`%APPDATA%` on Windows, `~/Library/Application Support` on macOS, `$XDG_DATA_HOME` or
`~/.local/share` on Linux). Account folders are created under the user's home, or under `HRM_PROFILES_HOME`
when set.

| File | What is in it | Code |
|---|---|---|
| `profiles.json` | The account list: accounts, providers, routes, MCP servers, skills, skill repositories, prompts, targets, project names. Format version 2. Each MCP env and header value is written as `null` once the credential store holds it. The file can live elsewhere (`registry_path` in settings), for example a OneDrive folder | `registry.rs` |
| `settings.json` | This computer's settings: terminal, refresh pace, router port, theme, text size, backups, the log, the computer's id, name and incarnation, the sync mode, folder and hub address, the archive | `ctx.rs` (`Settings`) |
| `hm.db` | SQLite: usage rows and read cursors, limits and their history, the session index (`sessions`, `sessions_fts`), the ledger, tags, the router's log, the journal outbox, the other computers and their cursors, the state of each session `hrm run` started and the requests its hooks hold (`run_state`, `run_ask`) | `db.rs`, `hooks.rs` |
| `backups/` | One zip per backup | `backup.rs` |
| `logs/harness-manager.log` | The diagnostic log, rolled over at 2 MB | `log.rs` |
| `secrets.json` | Off Windows only, when no system credential store answers; see Secrets | `secrets.rs` |
| `device.crt` | This computer's certificate for the direct connection | `sync/peer/identity.rs` |
| `journal-cache/` | The published chunks of this computer and of every origin it received, for relay | `sync/peer/store.rs` |
| `transcripts/` | Transcripts fetched from other computers | `transcripts.rs` |

Writes go through `util::write_atomic` (a temporary `<file>.hrm-tmp-<pid>-<n>`, then a rename). On macOS and Linux
a file keeps its mode, a file that is a symbolic link stays one and its target is written, and a new config that can
hold a login or an MCP value is made with mode 0600 (`write_atomic_config`). Code that loads,
changes and saves the account list holds a named lock across the three (`Ctx::lock_registry`), so the app and
`hrm` never lose each other's change. A skill is downloaded before the lock is taken, and a writer that waited 10 s
for it in vain is refused at its save, since the list it read may be old; so is a change of the settings. An
operation that also changes a file or a saved key takes it with `Ctx::lock_registry_to_change`, which refuses before
anything is changed; nothing holds it while it waits for the user or a server. A named lock is a mutex on Windows
and a locked file in `/tmp` elsewhere (never the folder `TMPDIR` names, which differs between processes of one
user). The skill store is `~/.agents/skills` (`items::skill_store`).

## Tool adapters

Each tool is one module in `crates/core/src/harness/` behind the `Harness` trait in `harness/mod.rs`:
`claude.rs`, `codex.rs`, `opencode.rs`, `agy.rs` (Antigravity), `pi.rs` (Pi, and the session parser Oh My Pi
shares), `omp.rs`, `copilot.rs` (GitHub Copilot CLI), `dsh.rs` (DeepSeek Harness) and `grok.rs` (Grok Build). The trait gives each tool's capabilities (`caps()`), its account folder (`home()`,
`~/.<prefix>-<name>` or the default folder for main), a launch spec and a login spec, identity, limits, usage
import, session folders, sessions and transcripts, running consoles, where MCP servers, skills and prompts go
(`item_paths()`), `activate()` for a tool with one login slot, and `materialize()` for resuming a session from
another computer. `harness::all()` lists the nine adapters; adding a tool is one module and one line there.

| Tool | Account folder and environment | Limits | API key / routed |
|---|---|---|---|
| Claude Code | `CLAUDE_CONFIG_DIR=~/.claude-<name>` | `.claude.json`'s saved numbers; live from Anthropic when turned on | both |
| Codex | `CODEX_HOME=~/.codex-<name>` | `rate_limits` in its session logs | both |
| OpenCode | `XDG_CONFIG_HOME` / `XDG_DATA_HOME` under `~/.opencode-<name>`, `--standalone` for every account but main | none | both (OpenCode 2, `OPENCODE_CONFIG_CONTENT`) |
| Antigravity | One login slot for the computer; accounts take turns (`agy.rs`) | `agy -p /usage`, signed-in account only | neither |
| Pi | `PI_CODING_AGENT_DIR` | none | both |
| Oh My Pi | `PI_CODING_AGENT_DIR` | none | both (`models.yml`) |
| GitHub Copilot | `COPILOT_HOME=~/.copilot-<name>`; the `COPILOT_GITHUB_TOKEN`, `GH_TOKEN` and `GITHUB_TOKEN` it would prefer are cleared for every account but main | premium requests, from its `copilot-user-cache.json` | both (`COPILOT_PROVIDER_*`) |
| DeepSeek Harness | `DSH_HOME=~/.dsh-<name>`; launched as `dsh --profile <profile> --patch <overlay>`, the overlays Harness Manager's own (`hrm-privacy.patch.yml`, `hrm-mcp.patch.yml`) | prepaid balance (API key, `/user/balance`) | API key (`DEEPSEEK_API_KEY`) |
| Grok | `GROK_HOME=~/.grok-<name>` | the share of the plan's credits, from its `logs/unified.jsonl`; live from xAI when turned on | both (`XAI_API_KEY`; routed through a `[model.hrm]` entry in `config.toml`) |

A Grok session is three files (`updates.jsonl`, `chat_history.jsonl`, `summary.json`). `Harness::session_bytes` puts
them in one, which is what a copy, an archive, a backup and another computer hold, and `materialize` takes it apart
again. Its hooks cannot approve a call, so `mail::grok` has the terminal type the answer (`terminal::screen` finds the
key on the screen, and refuses when the screen shows another call).

Antigravity keeps its login in the credential store under one name. On Windows, starting another account saves
the login in the slot back to its owner and puts the other account's copy in (`agy::can_swap()` is
`cfg!(windows)`); Start refuses while Antigravity runs for a different account, or is being started for one
(`agy:starter`). The swap holds a named lock and first lets a limits reading of Harness Manager's own finish. On macOS and Linux it runs as its
main account only.

## How a start works

`crates/core/src/service.rs` (`start`, `launch_spec`), `crates/core/src/launch.rs`, and the adapter's `launch`.

1. **Start** in the app, or `hrm start <account>`, opens a terminal running `hrm run <account>`
   (`launch::open_terminal`). On Windows that is Windows Terminal, or a console window when the terminal
   setting says so or `wt` is missing; on macOS a Terminal window opened with a `.command` file; elsewhere
   `x-terminal-emulator`.
2. `hrm run` loads the account and its adapter, calls `prepare()` (creates the folder; for a Claude account
   other than main, links it to the main profile, see below), calls `activate()` when the tool cannot run
   accounts in parallel, and asks the adapter for a `LaunchSpec`: the program, its arguments, variables to set
   and variables to clear.
3. For Claude Code the spec clears the variables that would point it elsewhere (`CLAUDE_CONFIG_DIR`,
   `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_BASE_URL`, `CLAUDE_CODE_USE_BEDROCK` and others) and
   the markers a running Claude Code leaves for its children, then sets `CLAUDE_CONFIG_DIR` to the account's
   folder.
4. An API-key account gets its key from the credential store, set in the child process only. A routed account
   gets `ANTHROPIC_BASE_URL` pointing at `http://127.0.0.1:<port>/r/<route>/<account>` and the router token as
   `ANTHROPIC_AUTH_TOKEN`; `service::router_endpoint` starts the router first when it is not running.
5. The tool runs in that console; `hrm` waits for it to exit. The key never appears on a command line.

**What a Claude account shares with the main profile** (`crates/core/src/shared.rs`): `skills`, `commands`,
`agents`, `plugins`, `rules` and `output-styles` are links to the main profile's folders (junctions on Windows,
symlinks elsewhere); `CLAUDE.md` is one `@<main CLAUDE.md>` line unless the account wrote its own; `settings.json`
is merged key by key with the main one, login keys and keys that point at another folder never copied; MCP
servers in `.claude.json` follow the main list. `projects/` is not linked, so usage stays per account.

## Secrets

`crates/core/src/secrets.rs`. Every secret is a named credential: `HarnessManager:key:<account>` (API keys),
`HarnessManager:provider:<id>` (router provider keys), `HarnessManager:mcp:<server>:env|header:<name>` (MCP
values), `HarnessManager:agy:<account>` (saved Antigravity logins, `harness/agy.rs`),
`HarnessManager:device-key:<id>` (the direct connection's signing key, `sync/peer/identity.rs`),
`HarnessManager:ring-key:<id>` and `HarnessManager:hub-token:<id>` (`sync/hub.rs`), `HarnessManager:vault-key:<id>`
(key sync, `sync/vault.rs`). `HRM_CRED_PREFIX` replaces
`HarnessManager` for tests.

- **Windows:** Credential Manager generic credentials, through the Win32 API, behind a named lock with a
  read-back after each write. There is no file fallback on Windows.
- **macOS and Linux:** the `keyring` crate (the Keychain; the Secret Service, as GNOME Keyring or KWallet serve
  it). A probe at the first use decides; when the store cannot be reached, or fails later in the process, the
  secrets go into `secrets.json` in the data folder, written with owner-only permissions, values base64-encoded
  and not encrypted. A value found in the file is moved into the store when a process that reaches the store
  reads it. Under a test prefix the file is used alone, never the real Keychain or Secret Service.
- **Keys made once** (device, ring and vault keys): `secrets::lookup` tells found, not there, and a store that
  answered the probe and fails now; on the last no new key is made (it may be the store's own that is not read
  just now), nor saved to the file. A copy the file holds never replaces another value the store holds for
  these keys: the store's stays and the file's is dropped. The ring key is also never made again once shown
  (`hub::ring_first`), nor the vault key while `vault.bin` is there.
- `hrm secrets check` writes, reads back and deletes a probe credential and names the store in use.
- **MCP values** (`registry.rs`, `Registry::write`): on save each env and header value goes to the store and
  the list keeps the key with `null`. A value the store refuses stays in `profiles.json`, with a warning in the
  log. On load, `null` is filled from the store, or left empty on a computer that has none. Backups carry the
  list with every value removed (`backup.rs`, `without_mcp_values`).
- Older versions kept the device key, ring key and hub token as files (`device.key`, `ring.key`, `hub.token`);
  `secrets::read_moving` moves such a file into the store and deletes it once the store holds the value.
- The router token is not a credential: it is made once per computer and kept in `hm.db`
  (`service::router_token`), and backups leave it out.

## Limits, usage and sessions

- **Limits:** Claude Code saves its own limit numbers in each account's `.claude.json`; with live limits on,
  `harness/claude.rs` asks Anthropic with the access token Claude Code saved while it is valid, and never
  refreshes, copies or stores a login. Codex limits come from its session logs. Antigravity's come from running
  `agy -p /usage` for the signed-in account (`agy.rs`, called from `service::refresh_quotas`).
- **Usage:** each tool's logs are read from a saved cursor per file. Each reply is stored once by its id.
  Prices come from the public models.dev catalog, cached for a day (`pricing.rs`).
- **The session index** (`index.rs`): the `sessions` table is what the pages read; `index::refresh` is the only
  code that walks the tools' folders. `watch.rs` watches the session folders with the `notify` crate and puts a
  changed file into the index within about a second; the periodic refresh is the safety net.
- **Projects** (`projects.rs`): a session's folder is mapped to its git repository root and keyed by the remote
  URL, so one repository cloned in two places is one project. The `folder_repo` table keeps the repository each
  folder was last seen in, so the sessions of a worktree removed since stay in its project.

## MCP servers, skills and prompts

`crates/core/src/items.rs`. MCP servers are kept in one neutral shape (stdio, http or sse) and written into
every ticked tool in its format (Claude JSON, Codex TOML, OpenCode JSON, Antigravity's `mcp_config.json`).
Skills live once in `~/.agents/skills` and each tool's skills folder links to the store's copy. Prompts are
written into each account's prompt file. The ledger in `hm.db` records every entry Harness Manager wrote, and
sync removes only those; a hand-made entry with the same name is reported as a conflict and left alone. An import
or an adopted skill enters the ledger with the sync that follows the saved list, never before the save, and
`enable_prompt` saves the list with the texts it replaces before it writes a file. A skill folder that is replaced
(an import, Replace with links, an install over a different skill of that name) moves to `.hrm-backup` beside it.
Codex and Antigravity take no SSE server: it is skipped there and the sync says so.

## Session states

`crates/core/src/hooks.rs`. While `session_hooks` is on (the default), the Claude Code launch spec starts with
`--settings <data>/claude-hooks.json`, ahead of the user's arguments. The file holds only one hook group per event
(`UserPromptSubmit`, `PermissionRequest`, `Notification`, `PostToolUse`, `Stop`, `SessionEnd`, and `PreToolUse`
with the matcher `AskUserQuestion`) running `hrm hook` by its full path, and is written when its content changes. No account's files change, and a session started
outside Harness Manager is not touched at all. When the user's own arguments carry `--settings`, ours is left out
and that session is not tracked.

`hrm run` adds a row to `run_state` (its pid, start time, console window, account and tool) and puts
`HRM_RUN=<pid>:<start ms>` in the tool's environment. `hrm hook` reads the event on standard input and, when
`HRM_RUN` names a row, sets the session's state: `waiting` (a permission request, or a notification of a permission
prompt or a question), `working` (a prompt sent, a tool ran) or `done` (the turn ended, or the tool waits for the
next message). For every other event it prints nothing and exits 0, so the tool behaves as without it; without
`HRM_RUN` it does nothing.

A permission request, or a `PreToolUse` of `AskUserQuestion`, is also held for an answer from the app. A permission
request for `AskUserQuestion` itself (Claude Code makes one once the terminal shows the question, after the
`PreToolUse` hook's 15 seconds) is held as a question too, for as long as a permission, and answered with
`decision.behavior: "allow"` and `decision.updatedInput.answers`. `hrm hook`
stores it in `run_ask` (id, run, tool, the command or file or the questions, the tool's input, created, expires,
state `open`) and polls the row every 250 ms. The app writes the answer into the row (`hooks::answer`, the `answer`
operation): allow or deny once for a permission, or one of each question's own options. Nothing wider is offered
or accepted. The hook then prints the decision Claude Code reads (`hookSpecificOutput.decision.behavior`, or
`permissionDecision: "allow"` with `updatedInput.answers`) and exits 0. The terminal prompt stays answerable
meanwhile, and the first answer wins. A later event of the same run closes the request: a `PostToolUse` of the
same tool and input (the terminal approved), or `UserPromptSubmit`, `Stop`, `SessionEnd` or a new request. Past
`request_seconds` (default 300; `HRM_REQUEST_SECONDS` in the tool's environment) the hook closes it itself. In both
cases the hook exits 0 printing nothing, so the terminal's answer stands. The hook entries for these two events
have a timeout 30 seconds past that wait. An answer, an expiry and a close are each one update of the open row, so
an answer for a request that is no longer open is dropped by its id. Closing the app leaves the hook to expire on
its own.

`hrm run` deletes its rows when the tool exits, and the rows of an `hrm run` that is gone are deleted the next time
the states are read. Codex's events have the same names and the mapping reads them: Codex is started with
`hrm hook` on `PermissionRequest` too (`crates/core/src/mail/codex.rs`), so its requests are held the same way.

The app reads the table every second and emits `needs` when it changes: Today leads with the sessions that wait,
one card each, their rows (and a folded group's head) get an amber mark, the rail counts them, a toast says when
one starts waiting, and the tray's tooltip and menu name them. Today's Read the session first, the row's mark and the toast's
Show open the session's page, where a held request sits at the end of the conversation (the tool, the whole command
or file, or the whole input of a tool that has neither, and its description, Approve once and Deny; or the questions with their options and Send answer). Terminal
brings the console window `hrm run` recorded to the front; in Windows Terminal that is the window, not the tab.

Under the conversation of such a session is a reply box: Enter sends one line with `terminal::reply`, and Stop is
`terminal::stop` (Ctrl+C). `hrm reply` typed inside a session reaches no terminal, its own neither (a line can answer a permission request), `hrm stop` there reaches that session alone, and `hrm tell`
speaks for it: which session that is comes from the process tree (`links::run_above`), then from `HRM_RUN`. A command whose parent has ended (`procs::orphaned`) has no tree to tell it by, so these three refuse it. `Run::terminal` says whether the run owns its terminal (`own_terminal` when it started);
without it the box is off and says so. A line sent shows as pending until the transcript has it as a prompt.

A Claude subscription account can also start with Claude Code's own `--remote-control` (`Profile::remote_control`), and with `--chrome` for Claude in Chrome (`Profile::chrome`), which a start that names `--chrome` or `--no-chrome` itself overrides.

## Switch at a limit

`crates/core/src/switch.rs`, off unless `switch_at_limit` is on. The limit reading, Use next and Resume as were
there; this is the trigger, and it lives in `hrm run`, so only a session Harness Manager started can be switched.
Nothing about a login changes: the session is started again as another account, as every start is.

For a Claude Code or Codex run that has a terminal (not `-p`, `--print` or `exec`), `hrm run` starts a thread that
looks at the end of the session's log every five seconds, once the log has been quiet for two looks. Neither tool
exits at a limit, so the exit code says nothing, and the hooks Claude Code is started with say that a turn ended,
never why, so `run_state` cannot say it either. What does say it:

| Tool | The signal | Checked against |
|---|---|---|
| Claude Code | The last message of the session's log is the refused turn: `isApiErrorMessage`, `error: "rate_limit"`, and `quotaLimits.status: "rejected"` (or `apiError: "usage_limit_reached"`), with `quotaLimits.resetsAt`. A plain request limit of the API has no `quotaLimits` and is not one. | Real entries of Claude Code 2.1.325 to 2.1.345 |
| Codex | The newest `rate_limits` reading in the session's rollout (the reading the account's limits come from) has a window at 100% that has not reset. | The rollout format only: not yet against a real Codex refusal |

Only a refusal written since the run started counts: a copy resumed under another account ends with the first
account's refusal. The log is found by the session id the hooks reported or the id the run was asked to resume,
else as the newest log of the account written in the run's folder since it started.

At a limit `switch::at_limit` reads the setting again, takes Use next's choice (`recommend::recommended_for`) among
the tool's other subscriptions whose limits were read and have room, and calls `transcripts::resume_as`, which
copies the session into that account's folder and opens the terminal. Three rules stop a loop: the account at its
limit is kept in `kv` (`switch:limit:<account>`) and not chosen before its reset; an account that took a session
over (`switch:took:<account>`) hands none on for 15 minutes; one `hrm run` switches once. Each outcome, a switch or
the reason there was none, is an `events` row of kind `switch` and a log line. The app's session watcher reads the
new rows and shows each as a message, and wakes the paired phones for a session that moved
(`companion::push::notify_switch`, push kind `switch`); the phone's overview lists the last day's rows
(`Overview::switches`); `hrm run` prints them when its tool leaves the terminal; the new terminal's
`hrm run` prints the line kept for it (`switch:note:<account>/<session>`) before the tool draws; and `resume_as`
keeps `forked:` for the session's "continued from account …".

## The local router

`crates/router/src/lib.rs` and `convert.rs`. It listens on `127.0.0.1` only (port 15731 by default), and every
request must carry the router token. Failover routes try providers in order; after 3 failures in a row a
provider is paused for 60 seconds, and a 400, 413 or 422 answer is returned at once. Aggregate routes pick the
provider from a `hm-<provider>--<model>` id and never fall back. Providers in OpenAI format get the request
converted to Chat Completions and the answer converted back, streams included. Subscription logins never pass
through it. The name in the address must be an account of the list.

Servers of one format differ. OpenAI takes `max_completion_tokens` for `max_tokens`, and DeepSeek wants the reasoning of
every earlier answer back (`reasoning_content`); another server that answers 400 naming one of the two is asked once more
with it. Anthropic refuses thinking it did not sign: thinking without a signature is not sent there, and an
Anthropic-format server that refuses a signature is asked once more without any thinking (`convert::drop_thinking`).

Each request runs in a task of its own, so one whose client leaves is still logged (status 499), with an estimate where
the provider had not given its numbers yet. A daily cap (`Profile::daily_cap_usd`) counts today's log, the usage synced
from the other computers and what the requests still running asked; a request is refused when the spend cannot be read. A
model without a list price is not counted, which the cap's line, `hrm router cap` and an event say.

A router notes its process and start time by port (`router:pid:<port>`), so `hrm router stop` also ends one left on a
port used before. `/health` names its program and version to the token's holder: `service::ensure_router` replaces one of
another path or an older version.

Codex asks in the OpenAI Responses format (`/v1/responses`): the router passes that on to an OpenAI-format
provider and back as it is, with no conversion, so the provider must serve `/responses`. Codex gets the
router as a provider named `hrm` through `-c` overrides at launch; nothing is written to its `config.toml`.

An API-key account of Claude Code or Codex with a base URL of its own, or with an intro setting, goes through
the router by itself, as the route `~` (`Profile::own_route`): its endpoint and its key, no provider or route
to set up. A plain vendor key still goes straight to the vendor. Add account saves a key or a server as a provider (a
"connection" in the window) and gives the account a route of its own (`Route::auto`), all in one save of the list; that
route is not listed and goes with the account. `Provider::no_key` marks a server that takes no key. The intro setting (`Profile::intro`, `hrm add
--intro`) removes or replaces the line the tool names itself with ("You are Claude Code, ..."), and with it
the tool's own ids leave the request: Claude Code's billing line, `metadata` and `claude-code-*` beta, Codex's
`client_metadata` (`convert::scrub`). The rest of the instructions stays; the tool's own headers were never
passed on. A provider that is not Anthropic's gets the key as a bearer token as well as `x-api-key`.

An account's own endpoint that is not the vendor's gets no effort value, neither Claude Code's `output_config`
nor Codex's `reasoning.effort`: the values are the vendor's, and an endpoint may refuse them (MirbadLLM refuses
`high`, which both tools send). At launch the tool is also told the context window the endpoint reports for the
account's model in `GET <base>/models` (`service::endpoint_context`: `CLAUDE_CODE_MAX_CONTEXT_TOKENS` for
Claude Code, `model_context_window` for Codex); without it Claude Code takes a model it does not know to have a
million tokens.

## Across computers: the journal and three transports

`crates/core/src/journal.rs` and `crates/core/src/sync/`. The sync mode in settings is `off`, `folder` or
`hub`; with `off`, computers paired directly talk to each other (`peer::direct`). The `direct_connection`
setting keeps the listener up in every mode, because phones connect to it.

**The journal.** While sync or the direct connection is on (`Ctx::open_at` in `ctx.rs`), each change on this computer is appended to the `outbox` table in the same
transaction as the change. `journal::publish` cuts unpublished entries into chunk files of up to 1 MB, each
named by incarnation and sequence range, hashed with SHA-256 and signed with this computer's Ed25519 key, and
keeps them in the local store (`sync/peer/store.rs`). Merging another computer's chunks checks the hash and,
once its key is known, the signature, and applies them in order with a cursor per origin and incarnation
(`journal::apply_manifest`). The entry kinds (`journal::apply`):

| Kind | Carries |
|---|---|
| `usage` | One model response with its request id and the cost it was valued at; merged by id, so never counted twice; a row this computer recorded itself is never replaced |
| `session` | A session's index row, keyed `<tool>/<account>/<id>`; a session this computer holds as its own is never taken over |
| `quota` | One limit reading |
| `tag` | The tags of a session or a project |
| `transcript` | A carried transcript's entry; the file is fetched when the session is read or resumed here |
| `tombstone` | The removal of a session, tag or transcript (never of usage) |

An entry of a kind this version does not know stops that computer's merge just before it, and its card asks for
an update. Names that arrive from another computer are checked before they become paths.

Four rules sit on top of the entries:

- **Tags:** the `tag_times` table keeps the time and computer of each item's last tag change. A merged change
  applies only when it is later, and the computer's id decides between equal times, so two computers that tagged
  the same item before syncing end with the same tags.
- **Presence** is stamped with this computer's clock when it arrives, so "running on another computer" does not
  depend on the other computer's clock.
- **Project merges** travel in the device record (`merges`: the key, the project it goes into, the time), not in
  the journal, so an older version passes over them. The later change of a key holds, one taken off included
  (`projects::take_merges`). The `project_key` column of another computer's session follows the merges; its JSON
  keeps the project that computer gave it. A session whose project changed is journaled again, though it did not move.
- **Missing entries:** a relay keeps the newest 50 MB of another computer's journal and the hub drops old
  chunks. A chunk list that starts past the cursor is taken all the same, and the range passed is kept on that
  computer's row; its card then says that part of its history is missing here. Once a source lists that whole range
  (the computer itself over the direct connection, the folder or the hub, each asked at most once an hour), the cursor goes back
  to its start and the journal is applied again from there (`journal::refill`).

- **Forgotten computers:** the `forgotten` table keeps the id of each computer the owner forgot. Its journal, record,
  accounts and keys are refused on every transport, relays included, until the owner pairs with it again, lets it back
  (`peer::remember`), or it joins the hub anew after it was removed there (`journal::back_on_hub`: listed again
  with a record it signed after it was forgotten, with the key it had then; a hub that only lists it again, put back from a backup, does not).

This computer's own chunk files are kept whole. Chunks older than the newest 100 are joined into files of up to
1 MB, one run per publish; a reader skips the entries its cursor is past, so a reader of any version takes a
joined file as an ordinary chunk. One writer changes a chunk list at a time (a named lock per origin), and a
listed chunk whose file is gone is cut again from the outbox. `journal::trim` takes a session's record off the outbox
once a later one of the same session is published, and keeps its number in `outbox_trimmed`.

**The shared folder** (`sync/folder.rs`): one folder per computer under `devices/<id>/`, holding its journal
chunks and manifest, `device.json`, `presence.json` and `mail.json`; `archive/<id>/` and `backups/<id>/` beside them.
Once the owner encrypts it (a new folder is from the start), `encrypted.json` names the recovery (ring) key, without
giving it away, and `sync/sealed.rs` seals every file: in blocks of 1 MiB, each bound to the file's place in the folder,
its number and whether it is the last, so no file passes for another computer's or for a shorter one. When the folder's
key changes (two computers each began the same empty folder, and one took the other's key), a computer seals its own
files again with the one in use (`seal_old`). Archive copies
keep the archive's own seal; their sealed sidecar holds the copy's hash. A computer without the key stops there, and an
unsealed file of another computer is not taken. It is turned on once every computer's `device.json` says
`folder_seal`, by the app of the computer with the lowest id (`sealed::by_default`), or by the owner; the rounds then seal what is there, each file read back before it counts. `mail.json` (messages between computers) is signed: its messages are taken only from the key known for that
computer, never older than the last post seen, and only from a computer that is paired or was known when messages were
turned on (`mail::take_folder_post`). From 1.27 and before, which do not sign it, only the receipts are read.

**The direct connection** (`sync/peer/`): paired computers talk HTTPS with mutual TLS on `listen_port`, each
pinning the other's certificate (`listener.rs`, `client.rs`). They find each other by mDNS
(`_hrm._tcp.local.`, `mdns.rs`) or at an address the owner gives, pull each other's journals and presence every
ten seconds, and relay the journals of computers they both know. Pairing (`pairing.rs`) uses a six-digit code
as the password of a SPAKE2 exchange; the two identity payloads travel encrypted with the key it derives, and
three wrong tries or two minutes end it.

**The hub** (`sync/hub.rs` on the client, `crates/hub` for the service): every computer pushes its chunks to
the hub and pulls the others', with presence and transcripts.
Chunks, presence and transcripts are sealed with the ring key (each bound to its computer, kind and name since
1.28; one sealed without is read only as a chunk or a transcript, which its signature or the journal's hash checks), a 32-byte secret shared by the owner's computers
(carried in the pairing payload, or typed as the recovery key), so the hub stores what it cannot read; the
signed device records are plain. Each request carries a bearer token: the admin token for the first join, a
per-computer token minted at join and stored hashed after that. Every other computer comes in by the door
(`sync/door.rs`, `crates/hub/src/door.rs`): SPAKE2 with a six-digit code only the two computers know, relayed by the
hub, then the owner's approval, which carries the ring key and the vault key sealed and tells the hub whose record to admit. A computer
that joins beside others with the admin token was given no ring key: it sends nothing until one it holds opens what they
sealed there, and asks for the recovery key when none does (`hub::sealing_key`). The token is checked before a request's body is read. While the app runs, `hub::watch` keeps the
hub's events socket open and runs a round on each change, with a round every 30 s as the fallback. The service
keeps SQLite at `<data>/hub.db` and the bytes under `<data>/blobs/` (`crates/hub/src/lib.rs`); its settings come
from `HUB_ADMIN_TOKEN`, `HUB_DATA`, `HUB_BIND`, `HUB_MAX_BLOB_MB` and `HUB_RETAIN_MB` (`main.rs`).

**Transcripts** (`sync/transcripts.rs`, `transcripts.rs`): with Carry transcripts on, changed session files
travel compressed with a `transcript` entry; another computer fetches one when it reads or resumes the session,
and `Harness::materialize` copies it where the tool looks, so resuming is a fork and the original is never
written.

**Key sync** (`sync/vault.rs`, issue #3): account API keys and router provider keys travel between the computers
that turn it on (`settings.sync_keys`, off by default). Logins and MCP values do not. Each computer keeps one
snapshot, `vault.bin` in its data folder, replaced as a whole: the journal is append-only, mirrored in plain text to
the folder and cached by relays, so a key written there could never be taken back. The snapshot is sealed with
ChaCha20-Poly1305 under the **vault key**, with the publisher, the format and the key id as associated data that
is always checked (no fallback, unlike the hub's `decrypt`). The vault key is a recovery key of its own, made on
the first computer, given to each computer approved onto the hub (key sync stays off there until its owner turns it
on) and typed on any other; pairing never carries it, so a paired computer that did not turn
key sync on gets ciphertext only. The same sealed bytes travel on all three transports: `GET /v1/vault` on the
direct connection, one slot per computer on the hub (`GET`/`PUT /v1/vault`, written only when it changed), and
`devices/<id>/vault.bin` in the folder.

Items are named `key:<account>#<created_at>` or `provider:<id>`; the account's creation time keeps two accounts
of one name on computers without a shared list apart. Each item carries a counter, and the higher `(counter,
computer id)` wins, so clocks do not matter and every computer ends the same. A key a computer only brings along when it
turns sync on counts 0: any change made anywhere is above it, and of two such the one noted first stays. A deleted key stays as a marker, so a
computer that was away deletes it too and an older snapshot cannot bring it back. Every computer publishes what it
merged, which carries keys on through any computer. `vault::note` records each change made here (`service.rs`:
adding and removing accounts and providers, `key set`, `key delete`, the PowerShell import); turning sync on adds
the keys this computer holds that the vault does not know. At the end of a round (and of the direct connection's
ten-second tick) `vault::round` writes newer items into the credential store, where the router and the tools read
them as before; a key whose account or provider is not on this computer yet waits. A lost computer: make a new
vault key (`hrm computers keys rotate`), type it on the others, forget the lost one and remove it from the hub,
then replace at each provider the keys `hrm computers keys status` lists. What it already holds cannot be taken
back.

## The sweep

`crates/core/src/sweep.rs`. Harness Manager names its own temporary files (`write_atomic`'s
`.hrm-tmp-<pid>-<n>`, a backup's `.zip.part`, a skill's `.<name>.new` and `.<name>.old`, the skill download
folders, the macOS `.command` files). The sweep removes only those names, only once they are an hour
old, only in folders Harness Manager writes to, and never through a link; a skill replacement that stopped
halfway is put right. The app runs it from its background loop at the first round and then at most once an
hour (`sweep::hourly`); `hrm cleanup [--dry-run]` runs it by hand.

## The desktop app

`app/src-tauri/src/main.rs` and `ops.rs`.

**One command door.** The window has one Tauri command, `call(op, args)`. Three operations need the window's
handle and are answered there (`self_update_check`, `self_update_install`, `open_main`); every other name is
looked up in `OPS`, the operations table in `ops.rs`, which gives each its handler and flags. The handlers are
split by area: `accounts.rs`, `usage.rs`, `sessions.rs`, `computers.rs`, `setup.rs`, `settings.rs`. A new
operation is one line in the table and one function in its area's module. Calls run off the window's thread.

The flags: `NO_LOCK` runs without the account list's lock (for slow calls that only read it); `NO_CHANGE` marks
a call that changes nothing the pages show, and any other call drops the kept page answers; `PAGE` marks the
call a page opens with, answered at once from the kept answer while no new data has arrived, and redone in the
background when it is older than 10 seconds. The tests in `ops.rs` check that no operation is listed twice and
that every `call('…')` in `app/ui/*.js` names an operation in the table.

**Background loops** (`main` in `main.rs`): every `refresh_minutes` (5 by default) a round imports usage,
refreshes limits, makes an automatic backup when one is due, runs the sweep (hourly) and the archive (daily),
refreshes the session index and runs a sync round when sync is on, then emits `refreshed`. Presence and the
open sessions are updated every minute; the folder watcher emits `refreshed` when a session file changes; the
direct connection ticks every ten seconds; the hub watcher holds the events socket; the self-update check runs
at launch and every hour. With `auto_update` on, that thread (`watch_self_update`) also downloads the version it
finds and, every minute, asks `selfupdate::blockers` whether an install would cut anything short: an `hrm run`
that is alive (`run_state`), another `hrm` process from the file beside the app (the router aside), a phone
action still `pending`, a round or a change in progress (the `WORKING` count in `main.rs`), the window in
front, a sign-in whose tool still waits for its code or a computer or phone pairing under way (`selfupdate::open`). It installs at the second look in a row that finds none, so the first one is shown in the window a minute
before; the state travels on the `self-update` event and `self_latest`. On Windows the installer can move a
running `hrm.exe` aside (`installer-hooks.nsh`), but an open session's hooks start `hrm.exe` by its path at
every step, and its `hrm run` would go on as the old version beside the new app, so an automatic install waits
for the sessions instead. The router is not counted: the installer does not stop it, and it would hold the
install off for good.

**Tray and updates.** Closing the window hides it to the tray when `close_to_tray` is on; one copy runs at a
time. A click on the tray icon opens the limits popup (`limits.html`, `popup.js`). `tauri-plugin-updater`
installs only updates signed by the release key. Launch at sign-in writes a `Run` key on Windows and is not
available elsewhere (`launch.rs`, `autostart`).

**What's new.** `CHANGELOG.md` is compiled into the app (`settings.rs`, `include_str!`). `kv` holds the version
whose changes were last read (`whatsnew:seen`), set at the first start of a data folder and when the dialog is
closed; a copy from before that record existed left its version in `self:latest`, which `main` reads before the
update check overwrites it. The `whats_new` operation answers with the entries after the seen version up to the
one running (`selfupdate::since`), and the window shows them once.

## The interface

`app/ui/`, plain JavaScript modules with no build step and no framework.

- `index.html` loads `app.js`, which imports one module per page: `home.js` (Today), `sessions.js`,
  `projects.js` (the list of projects, a view of Sessions), `accounts.js` (Accounts and Usage), `add-account.js` (Add account's three steps and the sign-in), `computers-page.js`, `mcp.js`, `skills.js`, `prompts.js`, `routing.js`,
  `apps.js`, `cli.js`, `settings.js`; plus `computers.js` (the top bar's computer switcher and the pairing, hub and recovery-key
  dialogs), `sync-progress.js` (how far the other computers' histories are read: the card on Computers, the ring on the
  computer button, the strip over Sessions), `guide.js` (the page tour), `restore.js` and `resume.js` (their dialogs), `palette.js` (the command
  palette on `Ctrl K`) `shelf.js` (the pinned projects shelf of Today and Sessions) and `pane.js` (the detail pane of Accounts;
  Sessions draws its inspector inside its page). The rail has six destinations (Today, Sessions, Accounts, Usage,
  Library, Settings); `mcp.js`, `skills.js`, `prompts.js`, `apps.js` and `routing.js` draw Library's tabs, and the
  addresses they had as pages redirect (`redirectOld` in `core.js`).
- `limits.js` draws the limit ring and the account summary. It imports no page, so the tray popup (`popup.js`)
  loads it alone; `accounts.js` re-exports its names for the pages.
- `core.js` is the shared runtime: backend calls, app state, the hash router (`view(name, render)`), the render
  queue, the keyed reconciler, the one dialog controller, the menu, notices and the theme. `lib.js` holds
  helpers (escaping, formatting, icons, charts, Markdown). `parts.js` holds the parts every page shares: the page
  names, the page head (the name and one status sentence), the segmented choice, the pill, and the rule for an
  account that needs attention.
- Styles: `app.css` for the shell and shared parts, then one stylesheet per page group: `pages-overview.css`,
  `pages-sessions.css`, `pages-accounts.css`, `pages-setup.css`, `pages-system.css`, `pages-settings.css`, `pages-palette.css`.
- **Redraw model.** Renders of one page run one after another, and a burst of requests collapses into one. Moving to
  another page does not wait for one still loading: the new page gets a sheet of its own (`overtake` in `core.js`),
  and the old run ends at its next `patch`. A view that draws other than through its `sheet` argument, or keeps
  what it read, checks `sheet.isConnected` first. A page draws
  with `patch(sheet, html)`: the reconciler matches children by id, `data-key` or `data-testid` and keeps scroll
  positions, focus, the caret and fields the reader is editing. When the backend emits `refreshed`, `app.js`
  redraws Today, Accounts, Usage, the projects list and Sessions in the background, at most one redraw at a time and at
  least four seconds apart; a window hidden in the tray draws once when it is shown again.
- **Links to a session** are `sessionHash` and `openAttrs`, and a row's button is `sessionAct` (`sessions.js`): they
  carry the computer of a session that ran elsewhere, which the core refuses to read or resume as one of its own.
- **An open session's log** is read on from where it was left (`Followed` in `harness/parse.rs`, Claude Code and
  Codex); the page draws the last 60 turns and the earlier ones on request.
- **Text size** (`text_size`: compact, comfortable, large) zooms the whole window to 0.92, 1 or 1.12
  (`applyTheme` in `core.js`); the tray popup keeps one size.

## Testing

- **Rust:** `cargo test --workspace`. hrm-core has unit tests beside the code and integration tests in
  `crates/core/tests/`; the CLI's end-to-end tests are `crates/cli/tests/e2e.rs`, the router's
  `crates/router/tests/router_e2e.rs`, the hub's `crates/hub/src/tests.rs`; the sync tests run two or three
  computers in temp folders (`sync/peer/tests.rs`, `sync/hub_tests.rs`).
- **Test switches** (`crates/core/src/testenv.rs`): environment variables that point Harness Manager at a mock
  server, a fake tool, a recorded terminal or a test credential prefix (`HRM_CRED_PREFIX`, `HRM_UPDATE_URL`,
  `HRM_DEVTOOLS_PORT`, `HRM_TERMINAL_LOG`, `HRM_AUTOSTART_KEY`, `HRM_GITHUB_CODELOAD`, `HRM_ANTHROPIC_USAGE_URL`,
  `HRM_AGY_CRED`, `HRM_EXE`, `HRM_PRICING_FILE`). They are read only through `testenv::var`, which honours them in a debug build, in
  the crate's own tests, or when `HRM_HOME` is set.
- **UI:** `e2e/app.e2e.mjs` starts the real app in a sandbox (its own data and home folders, fake tools, a
  private credential prefix) and drives it with `playwright-core` over the WebView2 DevTools protocol; it
  checks behaviour. `e2e/design.e2e.mjs` holds the design rules (shell sizes, type scale, the page head, each
  page's measured parts) and runs in the same window. `HRM_E2E_SYNC`, `HRM_E2E_PEERS` and `HRM_E2E_HUB` add the
  across-computers tests; `HRM_E2E_ONLY` and `HRM_E2E_REPEAT` narrow a run; `HRM_E2E_APP_DIR` drives an
  installed copy.
- `scripts/test.ps1` builds, runs every Rust test, then the UI suite with the three across-computers switches;
  `-Installed` also builds the installer, installs it into a temp folder, runs the UI suite against it and
  uninstalls it.

## CI and releases

`.github/workflows/ci.yml` runs on pull requests and pushes to `develop` that change more than documentation.
The Windows job builds once and runs the Rust tests and the UI suite in parallel; the macOS job checks the
workspace builds and runs the tests of `hrm-core` and `hrm-hub`; the Linux job runs the same tests. Each job runs
on a self-hosted runner named by a `RUNNER_*` repository variable and fails when the variable is missing; a pull
request from a fork or from Dependabot runs on GitHub-hosted runners instead, since the self-hosted ones are not
wiped between jobs and also build releases. The Linux job also runs the push relay's tests. A pull request can change that line of its own copy of the
workflow, so what keeps outside code off the project's machines is set on GitHub: every run of an outside contributor
waits for approval (read a change to `.github/` before approving it), and the runner groups should admit only this
repository's own workflows. `RUNNER_MAC` can name another Mac for these jobs than the one that signs releases.

`.github/workflows/release.yml` starts on a `vX.Y.Z` tag. It calls `ci.yml` first; only when that passes does it
create a draft release and build Windows x64, Windows ARM64 (cross-compiled, allowed to fail), macOS (`.app`,
then a `.dmg` made with `hdiutil`) and Linux (AppImage and deb) one after the other, because each build rewrites
the release's `latest.json`. The draft job first checks that the tag is the version in `Cargo.toml` and
`tauri.conf.json`, and the updater files are signed. The Windows x64 build also runs
`scripts/installer-hooks-test.ps1` against the `hrm.exe` it bundles. When the release runner lacks the MSVC ARM64
build tools, the ARM64 build fails with that message and `publish` warns that the release has no ARM64 installer.
Every job's token can only read, except in the jobs that write the release (`draft`, `build`, `android`,
`publish`, `discard`, `images`), and checkouts keep no token in `.git/config`. `CHANGELOG.md`
must hold that version's entry before the tag: `the_changelog_has_the_version_being_built` fails in `ci.yml`
otherwise, and nothing is built. The builds start from a clean checkout. The Docker images of the hub and the
push relay go to `ghcr.io` from the `homek8-general` runner under the version only. The release is then
published with its `latest.json`, and all but the newest 2 releases are deleted (their tags stay). When a build
fails or is cancelled, the draft is deleted, so a failed release is run again with Re-run all jobs. After the release is out, the `images` job puts the digest of each
image on it (`image-hub.digest`, `image-relay.digest`) and moves `latest` to them; the edge server runs only the
image a release names (`deploy/edge/hrm-deploy.sh`).

## Rules every change keeps

- Never refresh, copy or store a subscription login. Only read what the tool itself saved; the one exception is
  Antigravity's single login slot on Windows, whose copies live in the credential store.
- Keys and secret values live in the credential store (or, off Windows, the private fallback file); never in
  command-line arguments, logs or backups.
- Subscription accounts are never routed, never in a failover route and never aggregated.
- The router listens on 127.0.0.1 only and always needs its token.
- Only remove what the ledger says Harness Manager wrote.
- What another computer, the folder or the hub sends is checked before use, and another computer's journal
  changes only its own rows.

## Not done yet

- macOS and Linux builds are made by every release, but only the core and the hub are tested there. Launch at
  sign-in and the Antigravity account swap are Windows only, and on Linux the terminal launcher tries only
  `x-terminal-emulator`.
- OpenCode, Pi and Oh My Pi show no limits; Antigravity shows no usage.
- Logins do not travel between computers: each computer signs in on its own. Whether a copied login survives
  the other computer renewing it is still to be measured per tool (issue #3); key sync covers API keys only.
