# Changelog

What each version of Harness Manager changed. The app carries this file inside it. The first time it starts after
an update, it shows the entries of every version after the one that ran before, so they work offline and cover
versions that were skipped.

How it is kept:

- A change that a user can see goes under `Unreleased` in the pull request that makes it: one line per item, under
  `### Changes` or `### Fixes`, saying what the user gets.
- The commit that sets a new version renames `Unreleased` to `## X.Y.Z - YYYY-MM-DD` and starts an empty
  `Unreleased` above it. A test (`the_changelog_has_the_version_being_built`) fails when the version in
  `Cargo.toml` has no entry here, so the release workflow, which runs the tests first, stops before it builds.
- The app reads a version line (`## X.Y.Z`, the date optional), group lines (`### `) and items (`- `, one line
  each). Anything else, this text and `Unreleased` included, is not shown.

## Unreleased

### Changes

- **GitHub Copilot is a tool.**
  - **Accounts:** they run side by side, each in its own `COPILOT_HOME`, signed in with `copilot login`, or on an
    API key or through the router (Copilot's custom provider, with no GitHub sign-in).
  - **Sessions:** its sessions, transcripts, tokens and cost are read, and so is each account's monthly
    premium-request limit (from Copilot's own cache, so no request is made).
  - **Library:** MCP servers, skills and `copilot-instructions.md` are synced into it.
  - **Resume:** a session can be resumed under another account or on another computer.
- **DeepSeek Harness is a tool.**
  - **Accounts:** they run side by side, each in its own `DSH_HOME`, with a DeepSeek API key, the keys saved in the
    tool, or through the router (0.3).
  - **Start:** it opens its web UI.
  - **Sessions:** its sessions, transcripts, tokens and cost are read from its session logs, and the sessions open
    now are marked.
  - **Library:** skills and MCP servers are synced into it.
  - **Uploads:** sessions Harness Manager starts don't upload their logs to DeepSeek.
  - **Balance:** an API-key account shows its prepaid balance (Read balance, or `hrm list`).
- **Messages, live states and approvals in the app** now reach GitHub Copilot (a plugin for each run, with the
  `harness-manager` MCP tools), Pi and Oh My Pi (an extension), OpenCode (a server plugin, for every account but
  main) and DeepSeek Harness 0.3 (its web server's API, while it runs from Harness Manager).
  - **Approvals:** answered in the app for Copilot, OpenCode and Codex (its `PermissionRequest` hook). With no answer,
    the tool asks in its terminal as before.
- **API-key and routed accounts** for OpenCode 2 (a provider for that launch alone) and Oh My Pi (an `hrm`
  provider in `models.yml`, left alone when it's YAML you wrote).
- **Skip permission prompts** covers GitHub Copilot (`--allow-all`), Antigravity, OpenCode (`--auto`) and DeepSeek
  Harness (full access for new sessions).
- **Hand-off:** a session can be handed to GitHub Copilot, OpenCode, Antigravity, Pi and Oh My Pi accounts, not
  only Claude Code and Codex.
- **Rename:** Pi and DeepSeek Harness sessions can be renamed.
- **Open sessions:** OpenCode sessions at work are marked open.
- **Search:** conversation search covers Copilot and DeepSeek Harness sessions.
- **The Harness Manager block** at the end of a tool's prompt file is worded per tool: it promises the MCP tools
  only where they come with the launch, and points the other tools at `hrm family` and `hrm tell`.
- **Claude in Chrome:** a Claude subscription account can start with it every time. Turn it on in the account's
  settings; one start can still opt out with `--no-chrome`.

## 1.25.0 - 2026-12-18

### Changes

- After an update, Harness Manager shows What's new once: the changes and fixes of every version since the one you had.
- The notice of a new version opens Settings › Updates, where Update and restart is. While a version is on offer, Settings in the rail opens there too.
- Install updates automatically (Settings › Updates, off by default). A new version is downloaded in the background and installed when nothing would be cut short: no session started here is open, no hrm command is running, no phone action is being delivered, the app is not saving or syncing, and its window is not in front. Until then it waits and says what it waits for. The install closes Harness Manager and opens it again.

## 1.24.0 - 2026-12-17

### Changes

- Switch account at a limit (Settings › Sessions, off by default). A Claude Code or Codex session that stops at its account's limit is resumed under the next account of the same tool that has room. It covers the 5-hour window and the weekly one.
- Reply and Stop work from the phone. Stop sends Ctrl+C to a working Claude Code session in a terminal Harness Manager owns, and never ends a process.
- Push alerts reach the phone through the relay you host: a session needs you, an account is running low, an account has room again, an account was switched.
- The phone can reach its computer through the hub (experimental, off by default).
- A working Codex session takes a message at its next tool call. This was checked on Codex 0.178.0; no live turn has used it yet.
- When a message cannot be delivered in the background, its sender is told. A message left behind by a stale claim is sent again.
- Claude Code sessions run Harness Manager's own tools without a permission prompt. In plan mode they are still refused (known limit KL-25).

### Fixes

- Messages to a Codex session on Windows no longer fail with "batch file arguments are invalid", and a message keeps its line breaks (#28).
- A `codex queue` call that hangs is stopped after 30 seconds, with every process it started, on Windows, Linux and macOS.
- A confirm prompt cancelled on the phone refuses the action.

## 1.23.1 - 2026-12-15

- The Projects page loads faster.
- A background task's report shows as a card.
- A running session's sub-agents fold.

## 1.23.0 - 2026-12-15

- One daily cap counts across your computers.
- The provider test says whether Codex can use the provider.
- A message finds a session on another computer.
- The words in the app say what each part does.

## 1.22.1 - 2026-12-14

- The running-out forecast reads one login only. It no longer counts another computer's account of the same name.

## 1.22.0 - 2026-12-14

- Messages travel between computers through the hub or the sync folder.
- Agents are told when to use the harness-manager tools.

## 1.21.0 - 2026-12-13

- Sessions can talk to each other: Family status and Tell, a mailbox for agents, and messages between computers.
- Tool versions keep up with what is installed.

## 1.20.0 - 2026-12-12

- A session can be resumed with any account, or in the other tool.
- Sessions started here skip permission prompts by default.
- Claude limits stay fresh.
- Search looks inside conversations.
- Sessions are renamed as the tools rename them.
