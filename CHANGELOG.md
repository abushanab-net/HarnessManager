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

## 1.31.0 - 2026-12-23

### Changes

- A shared sync folder is now encrypted with your recovery key: sessions, usage, messages, backups and archived sessions, those already there too. A new folder is encrypted from the start; one in use as soon as every computer in it is updated. Then enter the recovery key once on each of your other computers: Computers shows it on the first and asks for it on the others.

### Fixes

- A recovery key that cannot be read for a moment, such as while the keychain on a Mac or Linux computer is locked, is no longer replaced by a new one: Harness Manager asks you to unlock it or to enter the key.
- The window library under the app (Tauri, and GTK on Linux) is up to date, which closes a known fault in one of its Linux parts. Harness Manager never used the faulty function.

## 1.30.0 - 2026-12-23

### Changes

- Open a folder in VS Code with the accounts you choose: one Claude account and one Codex account for the two extensions, while other windows keep theirs. Choose VS Code under Open in on Today, press Open in VS Code on a project, or run hrm code. The choice is remembered for the folder. Subscription accounts only for now.
- After a restart, VS Code reopens its folders without the chosen accounts. Today says so and lists those folders, each with Reopen and Change account….

## 1.29.0 - 2026-12-22

### Changes

- Adding a computer to your hub takes one code and one approval: the computer that shows the code tells you who wants to join, both show the same three words, and Approve or Reject decides. The recovery key goes over by itself. The hub and both computers need this version.
- The first computer has its own window, Set up your hub, with the hub's setup key; joining with a code no longer shows it.
- Start the hub over… empties your hub and makes a new recovery key, so you can add every computer again. Archive copies sealed with an earlier key still open.
- A computer that your hub no longer knows says so, and offers Join with a code….
- One way to sync at a time: a hub, a shared folder, or a direct connection. The Computers page shows only the one in use, and Change how you sync… switches. Connect directly no longer runs beside a hub or a folder, so a computer you only paired directly must join the hub or choose the folder too. Phones connect as before.
- A computer you approve on your hub also gets the vault key, so Sync API keys turns on there with nothing to type. It stays off until you turn it on.
- Settings for copies in the shared folder (backups, archived sessions) show only while a folder is in use, and joining a hub says that those copies stop.
- A message to a session on another computer goes through the hub within seconds. Before, it took up to a minute.

### Fixes

- What the hub holds about a computer (what it is running, the accounts it offers, its messages) is taken only when it was sealed for that computer. Every computer on the hub needs 1.28.0 or later.
- On Windows, a key or token you remove is checked to be gone from Credential Manager, and removed again if Windows kept it.
- A secret value you change or remove on a shared MCP server changes or goes on your other computers too, once they run this version. Before, another computer could put the old value back.
- Emptying a secret value of an MCP server in the Library also removes it from the tools' own config files.

## 1.28.0 - 2026-12-22

### Changes

- Merging a project into another holds on all your computers, and covers the sessions of every one of them.
- Merge into another project picks the project from a list. In the projects list, a folder that has the name of a repository offers Merge… on its row.
- Skip permission prompts, in Start in a folder and New session, opens as your setting says, and what you tick or untick holds for that session.
- Another computer's sessions open, follow and resume from every page, Projects included.
- Long sessions open at their last 60 turns, with the earlier ones a click away, and a slow page no longer holds up the next one.
- Update and restart says what it would cut short, and waits up to a minute for work in progress.
- A forgotten computer stays away until you pair with it again, it joins the hub again, or you let it back.
- Accounts and MCP servers offered by another computer show the command or address they use. A server that runs a command is not ticked for you, and a changed address of an account you have needs a second yes.
- None of these, in Bring your accounts, dismisses everything listed.
- A phone shows a request's whole input before you approve it. One too long to show is answered at the computer, and Stop is not offered for Codex.
- Restoring a backup leaves this computer's archive settings as they are.
- The hub keeps the newest transcripts of each computer, up to `HUB_RETAIN_MB` (at least 256 MB).
- A long session that is open takes less work to follow, and the sync journal no longer keeps every earlier record of a session.

### Fixes

- A session whose project changes is listed under the new project on your other computers too, without waiting for its next message.
- The sessions of a deleted worktree or clone stay in their repository's project.
- The hub and the phone push relay hold up better against requests from strangers, and a removed computer stops hearing from the hub at once.
- A provider's key is never sent to another host, and a streamed request also moves to the next provider when the first one refuses.
- An answer that was cut off is no longer shown as finished.
- The archive never writes one session's copy over another's, and timed deletion tries again for a copy it could not reach.
- Merges of projects are taken only from your own computers, and Resume here opens the project's own clone.
- Gaps in another computer's history fill themselves, and a computer cannot change another one's usage.
- Messages through a sync folder are taken only from a computer you know. A computer on 1.27 or older has to be updated for its messages to arrive that way.
- Restoring a large backup no longer blocks the rest of Harness Manager, backups use far less memory, and a damaged backup is named instead of restored as an empty one.
- Two settings changed at the same moment are both kept, and an interrupted upgrade goes on at the next start.
- A slow skill download no longer undoes other changes to the account list, and repositories with symbolic links install.
- Other Claude accounts no longer take over the main account's model and cloud provider variables.
- Two Antigravity accounts started at the same moment keep their logins apart, and reading limits no longer stops a start.
- Large logs import with little memory.
- On macOS and Linux, config files keep their permissions and links, new ones that can hold a secret are private, and tools installed with npm update and uninstall.
- iPhones that were offline still get limit and switch alerts for an hour.

## 1.27.0 - 2026-12-22

### Changes

- Add account now goes in three steps: pick the tool, choose how it connects (sign in, an API key, or your own server), then sign in or test it. The name is filled in for you.
- An API key you add with an account is saved as a connection your other tools can pick too, unless you keep it to that one account.
- Your own model server can be added by its address alone: it is asked for its models, and needs no key when it takes none. On the command line, `hrm provider add --no-key`.
- An account can have backups, tried in the order you set, without making a route first. On the command line, `hrm add --connection`, more than once for backups.
- A new account's key or server is tested before anything is saved, and a test or a step that fails leaves nothing behind.
- A sign-in you cancel can be tried again, finished later, or the new account removed, and signing in with another email than you expected now asks what to do.
- API keys & routing is now Connections, and shows which accounts use each one. Saving over an existing connection warns you first.
- The model of an account that uses a connection can be changed in its settings.

## 1.26.0 - 2026-12-22

### Changes

- GitHub Copilot is a tool. Its accounts run side by side, signed in with `copilot login`, on an API key or through the router. Sessions, transcripts, tokens, cost and the monthly premium-request limit are read, and MCP servers, skills and `copilot-instructions.md` are synced into it.
- DeepSeek Harness is a tool. Its accounts run side by side, with a DeepSeek API key, the keys saved in the tool, or through the router (from its version 0.3). Sessions, transcripts, tokens and cost are read, and skills and MCP servers are synced into it. Sessions Harness Manager starts do not upload their logs to DeepSeek.
- A DeepSeek API-key account shows its prepaid balance (Read balance, or `hrm list`).
- Messages and live states reach GitHub Copilot, Pi, Oh My Pi, OpenCode (every account but main) and DeepSeek Harness 0.3 (while its web server runs from Harness Manager). No live turn has used them yet.
- Permission requests of Copilot, OpenCode and Codex can be answered in the app. With no answer, the tool asks in its terminal as before. No live turn has used this yet.
- OpenCode 2 and Oh My Pi take API-key and routed accounts. A `models.yml` you wrote for Oh My Pi is left alone.
- Skip permission prompts covers GitHub Copilot, Antigravity, OpenCode and DeepSeek Harness.
- A session can be handed to GitHub Copilot, OpenCode, Antigravity, Pi and Oh My Pi accounts, not only Claude Code and Codex.
- Pi and DeepSeek Harness sessions can be renamed, OpenCode sessions at work are marked open, and conversation search covers Copilot and DeepSeek Harness.
- The Harness Manager block at the end of a tool's prompt file promises the MCP tools only where they come with the launch, and points the other tools at `hrm family` and `hrm tell`.
- A Claude subscription account can start with Claude in Chrome every time. Turn it on in the account's settings; one start can still opt out with `--no-chrome`.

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
