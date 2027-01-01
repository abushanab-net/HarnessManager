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

## 1.34.0 - 2027-01-01

### Changes

- A first sync shows how far it is: Computers has a bar with each computer's share and about how long is left, the computer button at the top shows a ring and the same in its menu, and Sessions says when a history is still coming in, so you know why a recent session is not there yet.
- Projects: after the first pin the latest projects stay one click away, and Choose from all projects… opens a searchable list of every project, where you pin as many as you like. Before, a short menu showed twelve.
- Computers marks another computer that has this computer's name (this computer before it was reinstalled, say). Lists tell two computers of one name apart by when each was last heard.

### Fixes

- Install… on the Apps page lists what fits your system: no bash script on Windows. A way whose package manager (winget, Chocolatey, Scoop, Homebrew, or Node.js for npm) is not on the computer says so and cannot be pressed.
- Accounts shared on your other computers are offered on a computer that just joined your hub right away, and one you share later within a minute. Before, they waited until every computer's whole history was read, which can take hours.
- A computer you reinstalled gets the history it had under its name first when it joins your hub again, not after that of all your other computers.

## 1.33.0 - 2026-12-27

### Changes

- Grok (xAI's Grok Build command line) is a tool like Claude Code and Codex: several accounts side by side, sign-in or API key, any connection through the local router, limits, tokens and cost, sessions and their transcripts, resume with another account or on another computer, handover to another tool, archive and backup, MCP servers, skills and instructions, install and updates.
- Grok sessions show whether they work, wait or are done. On Windows a permission Grok asks for can be allowed or denied from the window or the phone, and a session that waits at its empty prompt starts a turn with a message you send. Its questions are answered from the app on every system.
- Switch account at a limit works for Grok: when an account's credits run out, the session continues under the next Grok account with room.
- Accounts shows only the tools that have an account. Add account still offers every tool.
- Live Claude limits is now Live Claude and Grok limits. It stays as you set it.

### Fixes

- A tool installed while Harness Manager is open can be signed in to and started right away. Before, the sign-in window closed at once until the app was started again.
- The sign-in dialog no longer waits forever: it ends when the same account is signed in again, and it says so when the sign-in window failed or was closed.
- Antigravity accounts work with Antigravity 1.6.4, which keeps its login under a new name: they showed as not logged in, whatever you did.
- Antigravity's sign-in is saved as soon as it is done. Before, it was saved only when Antigravity was closed from its own prompt, and lost when its window was closed.
- Changes from your other computers arrive through the hub as they happen again. The live connection to an https hub stopped on an error when the app started.

## 1.32.1 - 2026-12-26

### Changes

- Resume a Claude Code or Codex session in VS Code: the arrow beside Resume, the session's ⋯ menu and Resume here open it in the tool's extension, with its own account or another account of the same tool. VS Code may ask once whether the extension can open the link.
- Open in VS Code is now also in the start menus and dialogs of accounts and projects, and in the command palette.

### Fixes

- Open in VS Code no longer leaves an empty second window behind when VS Code was not running yet: the folder opens in the window VS Code starts with.
- The red box beside a session now says it is the last failed step in that session, and its text no longer stops in the middle of a line.
- Claude Code no longer asks again whether you trust a folder when you already trusted it, or a folder above it, under another Claude account on this computer. A folder you never trusted still asks once.
- The Projects list reads your projects again each time you open it. Coming back to it could leave out a project you had just started until the next refresh.

## 1.32.0 - 2026-12-24

### Changes

- Pairing a phone through the hub uses a secret your computer makes and the hub never sees: the QR code carries it, and the code to type now has fourteen digits. It needs version 1.32.0 of the phone app; with a computer on 1.31 or older, scan its QR code instead.
- `hrm tell` and `hrm stop` typed inside a session act as that session, and stop reaches only that session. `hrm reply` typed inside a session is refused, because it could answer that session's own permission question. All three are refused when the shell they were typed in has already ended.
- After a restore, pair directly connected computers again: a restore no longer brings those pairings back.
- `hrm mcp add` asks for a secret when you give only its name (`--env TOKEN`, `--header Authorization`), so it stays out of the shell history.
- `hrm mcp list --json` now says which env and header values are set (true or false) instead of printing them; add `--show-values` for the values. Scripts that read the values need the new option.

### Fixes

- Turning on Sync API keys on another computer no longer puts its old keys over the newer ones of your other computers.
- Restoring from the sync folder now brings the other computers' transcripts, tags, links and removals too.
- Import skills no longer deletes the shared skills when a tool's skills folder is a link to the shared store, and it keeps each original in `.hrm-backup`.
- Turning on another prompt no longer replaces the saved text of the one that was on with another account's own file.
- When the Keychain or Secret Service is locked or out of reach, Harness Manager no longer makes a new device, recovery or key-sync key; it asks you to unlock it and restart, and a key kept aside meanwhile never replaces the one the store holds.
- Deleting an account's or a provider's key on one computer no longer removes the key of one on a Windows computer whose name differs only in letter case.
- Restoring from a backup or a sync folder applies the same checks as sync: another computer's sessions never take over this computer's own, and paths that name a network server are never looked at.
- A forgotten computer is no longer let back only because a hub restored from an older backup lists it again; it must join the hub again.
- Only automatic backups count toward 'Keep N': backups made by hand, imported, or saved before a restore stay until you delete them.
- A backup made in the hour when the clocks go back is listed and can be restored.
- 'Keep archived sessions' now deletes old archived sessions also while automatic archiving is set to Never.
- Removing or replacing a router provider no longer loses or changes its key when the account list cannot be saved.
- Two settings changed at the same moment no longer silently undo each other, and moving the account list no longer misses an account added at the same time.
- On macOS and Linux, the app and hrm share their locks even when they run with different temp folders.
- On macOS and Linux, the app no longer hangs at start when the shell profile leaves a program running, and hrm no longer stops when its output is piped into a command that ends early, such as head.
- An interrupted first install of a skill is no longer put in place half copied, and removing a skill also removes copies an interrupted update left.
- An empty entry in PATH no longer lets Harness Manager start a program from the current folder.
- Claude Code keeps working after its first tool call on a DeepSeek connection.
- OpenAI's reasoning models work through the router, and their connection test passes.
- After an update, the router of the older version is replaced by the new one.
- A session that was answered by another provider for a while goes on when Anthropic answers again.
- Parallel tool calls from servers that do not number them arrive as separate calls, and a long tool call no longer leaves the tool without a sign of life.
- An answer a provider breaks off is reported as an error and counts toward pausing that provider, in every format.
- A daily cap counts requests that are still running and those you interrupt, refuses when it cannot read the day's spend, and names the models it cannot count because they have no list price.
- A daily cap no longer blocks an account all day where the clocks go forward at midnight.
- The router refuses names that are not in your account list.
- `hrm router stop` also ends a router left on a port you used before, and never another hrm process that got its old process id.
- A model that gets a PDF its provider cannot read is told so.
- Prices come from a model's own vendor before any reseller.
- Overview opens faster on 30 days and All when there is a lot of history.
- Installing a skill over a different one with the same name keeps the old one in `.hrm-backup`.
- A server or skill import that could not be saved no longer makes the next sync remove them from the tool.
- A session in its own terminal is no longer ended by a failed remote connection or window resize, and terminals opened from inside it stay open when it ends.
- A failed Antigravity update puts the old program back.
- Removing an npm copy of a tool uninstalls that copy, not the one npm finds first.
- A DeepSeek key account without an address of its own no longer sends its key to a `DEEPSEEK_BASE_URL` set in the environment.
- Codex is not given SSE servers, which it cannot use, and the sync says so.
- A skill at the top of a GitHub repository installs under the repository's name, and skill downloads have a size limit.
- A Codex config with a mistake in it is reported by line number, without the text of the line.
- The session list shows an Antigravity conversation's latest activity.
- `hrm` commands that change the account list stop before they change anything when another part of the app is using it; `hrm prompts enable` no longer replaces CLAUDE.md or AGENTS.md then, and `hrm provider remove` keeps the key.
- Back up now, `hrm backup` and `hrm provider add` no longer block other changes while they run.
- `hrm computers now` ends with an error code when the sync failed, `hrm login` when no login was saved, and `hrm provider remove` and `hrm route remove` when the name does not exist.
- `hrm hub invite` keeps waiting when a request to the hub gets no answer.
- `hrm` shows control characters in session text and names as text, so they cannot act on your terminal.
- The firewall notice also works when the network adapter's name has letters outside plain English.
- Add repository takes a GitHub address with or without https://, and branches with a slash in their name.
- Alt+F4 on the limits popup closes the popup, not the app, and opening it no longer holds up the window.
- An MCP server, prompt or skill that changed on the other computer after you opened Bring accounts is not brought until you have seen the new version.
- Choosing a shorter time to keep archived sessions asks first, and says how many would be deleted.
- Saving one field on an account's settings keeps what you typed in the others.
- A drag that starts in a dialog and ends outside no longer closes it.
- Tell keeps your message when it could not be sent, and a double Enter sends a reply once.
- Your own answer to a session's question stays open while the page refreshes.
- A switch, tick, pin or key that could not be saved shows what is saved, and the key you pasted stays in its field.
- Ticking two accounts or apps quickly saves both.
- A session's page and the Sessions pane no longer miss a reply written while they were loading.
- Usage, Projects and Skills > Discover show only what was asked for last, and say when it could not be read.
- Accounts and Projects work better with a keyboard and a screen reader: the name of each row is its link, and on Accounts Space selects the row.
- The page tour keeps the focus where it is, and gives it back when it closes.
- Small text in the VektraGrid look is easier to read.
- The push relay limits new phone registrations from one address, and when it is full it makes room for a new phone by dropping the oldest registration no alert ever reached.
- When two computers each began the same sync folder with a key of their own, entering the recovery key now makes all files readable again.
- Joining a hub with the setup key now asks for the recovery key when this computer has another one.
- After a move to another sync folder or hub, your carried transcripts move along.
- A renamed or restored computer shows its new name to the paired ones without a restart.
- If the account list in a cloud folder is missing for a moment, Harness Manager waits for it instead of starting a new one.
- A wrong clock no longer stops the automatic backup or the daily archive, and no longer deletes archived sessions early.
- On Linux, the router can be stopped after the clock was changed, and a credential store that is locked at the start no longer leads to a new device key.
- Routed answers no longer end with a false 'cut off' error, and the token estimate for pictures and PDFs is closer.
- Adding an account that fails keeps the key that was stored before.
- Claude Code consoles on Linux and macOS are no longer dropped as ended when their file holds the system's own start count.
- Automatic updates wait while a sign-in or a pairing is under way.
- Saving an MCP server keeps it in the tools hidden from the screen.
- A skill update from another computer replaces the managed skill in place.
- A GitHub skill link with an empty, '.' or '..' part, or a drive, is refused.
- Antigravity conversations keep their start time after a checkpoint.
- Switch at a limit no longer walks every Codex rollout every few seconds.
- A restore that worked is reported as done, with a warning when a tool's file could not be written.
- A GitHub link with ?tab= or #readme adds the right repository, and adding a listed one says so or moves it to the new branch.
- The firewall check and fix work for an install folder with a typographic apostrophe.
- Pinned projects stay on the shelf without recent sessions.
- Bring your accounts names the environment variables and headers an item sets.
- Add account stays on its first step with a message when the saved connections cannot be read.
- Exported sessions with a title in Arabic or another script keep that title as the file name.
- A refused or failed settings change puts the control back to the saved value.
- A second click on Save in the MCP form no longer sends the server twice.
- A phone paired through the hub shows when it was last seen.
- Pairing a phone through the hub finishes even when the connection to the hub drops for a moment.
- Starting `hrm phones pair --hub` again after stopping it no longer says too many invites are open.
- A phone no longer says its access was removed when the computer briefly cannot read its list of phones.
- The hub refuses oversized join knocks and forgets only real computer ids.
- The push relay refuses Android tokens Firebase does not know, so a flood of made-up ones no longer keeps real phones from registering.
- A forked Pi, Oh My Pi or DeepSeek session no longer counts the replies it copied a second time, and the double counts of earlier forks are removed on this computer. Your other computers keep the copies they already received (known limit KL-33).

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
