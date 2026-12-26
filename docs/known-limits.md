# Known limits

What Harness Manager does not do yet, or cannot do, with the reason and what to do about it. Only open limits are
listed. Each has an id (`KL-n`) that a pull request or an issue can name; ids are not reused. When a limit is fixed,
delete its entry here (and from the wiki's copy) in the same pull request, and close its issue.

Verdicts:

- **Fixable**: we can build it; the entry says how.
- **Workaround**: there is a way to get the result today.
- **Cannot**: the data does not exist or the tool does not allow it; the entry says why. Often there is still a workaround.
- **By design**: we chose this on purpose; the entry says why.

Last reviewed: 7 December 2026, on branch `feat/resets-projects-families`; Grok added 26 December 2026. Each open limit that can change has a GitHub
issue with the label `known-limit`.

## Summary

| Id | Area | Limit | Verdict | Tracking |
|---|---|---|---|---|
| KL-4 | Sessions | A tool started inside a session without `hrm run`, and gone before Harness Manager saw it, is not linked | Cannot; workaround | — |
| KL-5 | Sessions | A fork made with Claude Code's own `--fork-session` in a plain terminal is not linked | Cannot; workaround | [#13](https://github.com/abushanab-net/HarnessManager/issues/13) |
| KL-6 | Sessions | A session resumed on another computer (Resume here) shows no link | By design | — |
| KL-10 | Phone | The phone app does not fold sessions into families yet | Fixable in the phone app | [#14](https://github.com/abushanab-net/HarnessManager/issues/14) |
| KL-14 | Account sync | A computer on an older version drops the sharing choices when it saves the account list | Cannot for old versions; workaround | — |
| KL-15 | Account sync | A hub that runs an older release does not carry accounts | Workaround | — |
| KL-16 | Account sync | Logins and API keys never travel with an account | By design | — |
| KL-19 | Account sync | A computer without key sync cannot read the account offer of one that has it | By design; workaround | — |
| KL-20 | Sessions | A computer on an older version stops reading the sync journal at a link you set by hand | Workaround | — |
| KL-29 | Sessions | A computer on an older version keeps listing sessions under their former project | Workaround | — |
| KL-30 | Sync | The journal of a computer that syncs keeps each request once more in full | Fixable | — |
| KL-32 | Sync | An encrypted sync folder still shows file names, and cannot be made readable again | By design | — |
| KL-21 | Usage | Sub-agent spend another computer synced before this version stays filed under the parent | Workaround | — |
| KL-33 | Usage | A Pi, Oh My Pi or DeepSeek fork's copied replies, synced before this version, stay counted twice on the other computers | Cannot for what was sent; workaround | — |
| KL-22 | Messages | Through a shared folder, a message for another computer takes up to a minute | Workaround | — |
| KL-23 | Messages | A Codex session at work is handed a message at its next tool call, which is built but not yet seen in a live turn | Fixable; workaround | — |
| KL-24 | Messages | A Claude Code sub-agent takes no message of its own | Cannot; workaround | — |
| KL-25 | Messages | A Claude Code session in plan mode takes a message but cannot answer or report | Cannot; workaround | — |
| KL-26 | Messages | A session of Antigravity or the main OpenCode account takes no message; DeepSeek Harness only while its web server runs from Harness Manager | Fixable | — |
| KL-27 | Switch at a limit | A Codex session's limit is read from its rollout's readings, not yet checked against a real refusal | Fixable | — |
| KL-28 | Switch at a limit | A switch alerts the phone only while the app runs, and the window says it only while it is open | Fixable | — |
| KL-31 | VS Code | A VS Code window cannot change accounts while it is open, and forgets them when VS Code restarts | Cannot; workaround | — |
| KL-34 | Grok | Outside Windows a Grok permission is answered in its terminal, and an idle Grok session takes a message at its next step | Fixable; workaround | — |
| KL-35 | Grok | Open in VS Code does not cover Grok | Cannot; workaround | — |

## Sessions: sub-agents, forks and sessions started inside another

### KL-4. A tool started inside a session without `hrm run`, and gone before Harness Manager saw it, is not linked

**What happens.** If a session runs a bare `claude -p` or `codex exec` that finishes within seconds, the short session
it leaves is not tied to the session that started it.

**Why.** Nothing written to disk links the two. The only signs are the child process's parent and its inherited
`HRM_RUN` value, and both exist only while the process runs. Harness Manager looks at running tools at each refresh
and in its once-a-minute check, so a child that comes and goes between two looks leaves nothing to find.

**Verdict.** Cannot, after the fact.

**Workaround today.** Start the child through `hrm run <account> -- …`: it records its parent the moment it starts.
Or use "Move under a session…" on the child afterwards.

### KL-5. A fork made with Claude Code's own `--fork-session` in a plain terminal is not linked

**What happens.** A fork you made yourself in a terminal shows as a separate session.

**Why.** We found no field in Claude Code's session files that names the session a fork came from. The files we checked
held no fork to compare, so this is not fully verified.

**Verdict.** Cannot from the files, as far as we know. Make a fork in a terminal and compare its file with the original's:
a field naming the source, or message ids shared between the two files, would make this fixable.

**Workaround today.** Fork from Harness Manager (Resume as… or Resume here): those forks are recorded and linked. Or use
"Move under a session…".

### KL-6. A session resumed on another computer (Resume here) shows no link

**What happens.** A session continued on this computer with Resume here is not shown under the original.

**Why.** It is the same session continued, with the same key, not a new one. Linking it would point the session at
itself. Its page already says which computer it came from.

**Verdict.** By design.

### KL-10. The phone app does not fold sessions into families yet

**What happens.** The phone lists every session as its own row.

**Why.** The desktop now sends each session's family with it: `parent` (the parent's key) and `children` (`{n, running}`)
on every item of the phone's session list, left out when empty so an older app still reads it. The phone app, which
lives in its own repository, does not read them yet.

**Fix.** In the phone app: fold a session's children under it, using those two fields.
### KL-20. A computer on an older version stops reading the sync journal at a link you set by hand

**What happens.** Links you set by hand (Move under a session…, Detach) travel to your other computers as their own
journal entries. A computer that runs an older version does not know that entry, and reads no further in that
computer's journal until it is updated.

**Workaround today.** Update Harness Manager on every computer that syncs.

### KL-29. A computer on an older version keeps listing sessions under their former project

**What happens.** Project merges, and a session's move to another project, reach your other computers. A computer on
version 1.27.0 or older ignores both: it lists a session under its new project only after the session's next message.
Sessions that such a computer filed under a deleted worktree's folder stay there until it is updated.

**Workaround today.** Update Harness Manager on every computer that syncs.

### KL-30. The journal of a computer that syncs keeps each request once more in full

**What happens.** While sync or the direct connection is on, every change is appended to the `outbox` table of `hm.db`.
A session's earlier records are taken off once a later one is published (`journal::trim`). Each request stays there once
more in full, and so do the limit readings. On a computer with over a million requests that is hundreds of MB. It costs
disk space; the sync rounds read only what is new. The space of what is taken off is used again, not given back to the disk.

**Why.** `journal::publish` cuts the outbox again when this computer's chunk list is lost or a restore starts a new
incarnation, and `store::mend` when a chunk file is lost. A request exists once, so taking it off could lose it. The
table `outbox_trimmed` holds the numbers of what `trim` took off, which tells those entries from lost ones: a chunk cut
again covers their numbers, and no reader, of any version, sees a gap.

**Fix.** Cut the requests again from the `usage` table, which holds the same values, and keep only their keys in the outbox.

## Usage

### KL-21. Sub-agent spend another computer synced before this version stays filed under the parent

**What happens.** A Claude Code sub-agent's spend is now filed under the sub-agent, and this computer re-files its own
older usage once. Usage that came from another computer before that computer ran this version stays filed under the
parent, so the sub-agent's own readouts show nothing for it. Totals by account, project and day are right either way.

**Workaround today.** Update the other computer: what it syncs from then on is filed under the sub-agent.

### KL-33. A Pi, Oh My Pi or DeepSeek fork's copied replies, synced before this version, stay counted twice on the other computers

**What happens.** A fork starts with its parent's replies. Versions before this one counted them again under the
fork. This version counts them once, and each computer takes its own extra rows out at its first import. Rows that
already went to another computer through sync stay there: the journal has no way to take a reply back, and a new
kind of entry would stop computers on older versions from reading the rest of the journal (KL-20).

**Workaround today.** None for the other computers' readouts of those days; this computer's own are right.

## Account sync

### KL-14. A computer on an older version drops the sharing choices when it saves the account list

**What happens.** If the account list (`profiles.json`) is shared, for example through a cloud folder, an older version
of Harness Manager that saves it drops the new sharing fields.

**Verdict.** Cannot be fixed in versions already released.

**Workaround today.** Update Harness Manager on every computer that shares the account list.

### KL-15. A hub that runs an older release does not carry accounts

**What happens.** Accounts travel over a hub only once the hub runs this release.

**Workaround today.** Update the hub. Until then, accounts travel through a sync folder or the direct connection.

### KL-16. Logins and API keys never travel with an account

**What happens.** A brought account starts "not logged in here". You log in on each computer, from the Log in to each
list.

**Why.** Logins are tokens the tools refresh and may tie to one machine; copying them can sign one of the two computers
out, and moving them widens what a stolen sync folder exposes. API keys travel only through the sealed key vault.

**Verdict.** By design. A later phase may copy a login once, only for a tool that passes a two-computer test.

### KL-19. A computer without key sync cannot read the account offer of one that has it

**What happens.** With key sync on, a computer seals its account offer in the sync folder with the vault's key. A
computer without key sync cannot open it, so it is offered nothing from that computer, and its log says why.

**Why.** Only computers that hold the vault's key can read a sealed offer. That is what sealing is for.

**Verdict.** By design.

**Workaround today.** Turn key sync on there too (Computers › Sync API keys, with the vault key from the other computer), or turn it off on
the computer that shares.

### KL-32. An encrypted sync folder still shows file names, and cannot be made readable again

**What happens.** With Encrypt the sync folder on, the content of every file is sealed with your recovery key. Names stay
readable: the computers' ids, the tool and account in a transcript's path, and in an archived session's path also the
project and the month. A computer on 1.30 or earlier that is pointed at the folder afterwards still writes readable
files there; the others name it and do not take them. The cloud service may keep earlier, readable versions of files that
were there before.

**Why.** The names let each computer find and prune its files without opening them all. A switch back would put
everything in the clear again on one computer's word.

**What to do.** Update every computer first. Delete the earlier versions at the cloud service (its version history and
recycle bin), or start with a new folder. Keep the recovery key: without it, and without a computer that has it, the
folder cannot be read.

## Messages between sessions

### KL-22. Through a shared folder, a message for another computer takes up to a minute

**What happens.** `hrm tell <computer>/<tool>/<account>/<id>` and Tell on another computer's session reach a paired
computer at once over the direct connection, and within seconds through a hub while the Harness Manager app runs on both
(the hub and both computers from 1.29.0; before, up to a minute). Through a shared folder each computer posts its waiting
messages once a minute and reads the others', so a message and its receipt each take up to a minute, and only while the
app runs on both computers (or `hrm computers now` is run). The receiving computer takes a message only when **Take
messages from your other computers** is on there. Through the folder, a computer on 1.27 or earlier does not sign what it
posts, so its messages are held here until it is updated.

**Why.** Nothing tells a computer that a file in the folder changed: the service that carries it does so in its own time.

**What to do.** For delivery within seconds, sync through a hub (Computers › Change how you sync…).

### KL-23. A Codex session at work is handed a message at its next tool call, which is built but not yet seen in a live turn

**What happens.** A message for a Codex session goes one of two ways. A session that waits at its prompt, or is
closed, gets it through `codex queue`. An open one starts a turn with it by itself: in one test on 17 December 2026
(Codex 0.178.0, Windows) an idle session started that turn about two seconds after the message was queued. A closed
one takes it when it is next resumed. Harness Manager marks such a message delivered once Codex's queue has it,
which is before the session reads it. A session in the middle of a turn is handed the message by `hrm hook`, which
Harness Manager gives Codex with each launch: beside its next tool result, or at the turn's end as the reason to go
on, the way Claude Code takes one.

**Why it is still a limit.** The hook route is built from Codex's 0.178.0 source and checked against that version
without running a turn: Codex lists the three entries of `hrm hook` as trusted, and only those. A project's own
hooks and yours are reviewed by Codex as before, and `--dangerously-bypass-hook-trust` is not used. The hand-over
inside a live turn has not been run. Harness Manager uses the hook only for a session whose hook already reported it
at work, so a Codex whose hooks do not run still gets every message through `codex queue`. A Codex version that
works out a hook's trust another way than 0.178.0 asks you to review `hrm hook` when it starts.

**What to do.** Resume a closed session and it takes the message. If Codex asks you to review `hrm hook`, trust it
there. To start Codex without the hook and the mailbox, run `hrm settings session_hooks false`.

### KL-24. A Claude Code sub-agent takes no message of its own

**What happens.** Tell is not offered on a Claude Code sub-agent, and `hrm tell` refuses one.

**Why.** A sub-agent runs inside the process of the session that started it, and that session's hooks speak for
both.

**What to do.** Tell the session that started it; it can pass the message on to its sub-agent.

### KL-25. A Claude Code session in plan mode takes a message but cannot answer or report

**What happens.** A message reaches a session in plan mode as in any other mode: the hook hands it over. The
session cannot call `send` or `report` there, so it does not answer, and nothing tells the sender why. Family status
marks such a session **Plan mode** (`plan` in `hrm family --json` and in the `family` tool), so a person or an agent
can see it before sending.

**Why.** In plan mode Claude Code refuses Harness Manager's tools at once. None of them is marked read-only, and the
allow rule Harness Manager starts Claude Code with does not change that (tested on 17 December 2026). Whether a tool
marked read-only, such as `family` could be, runs in plan mode is not tested.

**What to do.** Take the session out of plan mode (Shift+Tab in its terminal), or wait until it leaves it: it can
answer then.

### KL-26. A session of Antigravity or the main OpenCode account takes no message; DeepSeek Harness only while its web server runs from Harness Manager

**What happens.** Tell is not offered on these sessions, and `hrm tell` and an agent's `send` refuse one at once,
with the reason.

**Why.** Harness Manager has no way to hand these tools a message: no hook of theirs that it uses, and no queue
command. Until 1.23.1 such a message was kept for a terminal Harness Manager owns, to be typed in while the session
waits at its prompt, but nothing records that state for these tools, so it waited a day and expired.

Antigravity has neither. DeepSeek Harness (0.3 and later) takes one through its web server's API, which signs in
with a token the server prints only at start, so only a server `hrm run` started (and read that line from) can be
reached; a message for an account with none fails at once, with the reason. The main OpenCode account's sessions run on OpenCode's shared background
service, which keeps the environment it started with, so Harness Manager's plugin (`mail::opencode`) never loads
there; every other OpenCode account takes messages.

**What to do.** Type the message in the session's own terminal, or run OpenCode under an account other than main.
For DeepSeek Harness, start the account from Harness Manager (Start opens its web UI).

## Grok

### KL-34. Outside Windows a Grok permission is answered in its terminal, and an idle Grok session takes a message at its next step

**What happens.** On macOS and Linux a Grok session that asks for a permission shows as waiting, with the call it asks
about, and offers no Allow or Deny. A message to a session at its prompt waits for the session's next step. On Windows
both work, except when the call is too long for the screen, or two calls that read the same are open: then the session
only shows as waiting.

**Why.** A Grok hook can refuse a tool call and cannot approve one, and no hook wakes a waiting session. Harness Manager
types the answer or the message into a terminal it owns, and it owns terminals on Windows only. This was checked with
Grok Build 1.0.116 on 26 December 2026; a version that words its prompt differently is left for you to answer.

**What to do.** Answer in the session's terminal, or start it with **Skip permission prompts** on. Questions are
answered from the app on every system.

### KL-35. Open in VS Code does not cover Grok

**What happens.** Open in VS Code and Resume in VS Code offer Claude Code and Codex accounts only.

**Why.** They choose the account of a tool's official VS Code extension, and we found none from xAI (26 December 2026).

**What to do.** Start the Grok account in the folder from Harness Manager, or run `hrm run <account>` in VS Code's
own terminal.

## Switch at a limit

### KL-27. A Codex session's limit is read from its rollout's readings, not yet checked against a real refusal

**What happens.** With **Switch account at a limit** on, a Codex session is switched when the newest `rate_limits`
reading in its rollout shows a window at 100% that has not reset, and the rollout has been quiet for ten seconds. A
Codex that refuses a turn without writing such a reading is not switched; one that writes 100% while its turn still
runs a long command is switched while it works.

**Why.** Codex's hooks (`hrm hook`, KL-23) report when a turn starts and ends, not that it was refused, and no
rollout of a refused Codex turn was at hand to read what Codex records then. Claude Code's signal was checked against real refused turns.

**What to do.** Resume as from the session's menu does the same by hand. To fix it, read the rollout of a Codex
session that reached its limit and match what it records in `switch::limit_in`.

### KL-28. A switch alerts the phone only while the app runs, and the window says it only while it is open

**What happens.** A switch is said in both terminals, kept as an event and shown as a message in the window. The
phone's Home lists the last day's switches whenever it reads the computer: what moved, or why a session stayed. A
push alert ("A session moved to another account") is sent only for a session that moved, only while the desktop app
runs (the tray counts), and only through a push relay that knows this kind of alert. A window that is hidden in the
tray shows the message to nobody.

**Why.** The app's own loop sends the alerts, so a switch `hrm run` makes while the app is closed has nobody to
send it. A push relay deployed before this version refuses a kind it does not know. The app has no system
notification of its own.

**What to do.** Update the push relay together with the desktop. Alert or not, the phone's Home and the session's
page ("continued from account …") say what happened, and the first terminal says where the session went once its
tool closes. A tray notice on the desktop is the fix that remains.

## VS Code

### KL-31. A VS Code window cannot change accounts while it is open, and forgets them when VS Code restarts

**What happens.** A folder opened with Open in VS Code or `hrm code` keeps its accounts until its window closes, also
over a window reload. Opening it with other accounts asks you to close it first. After VS Code itself restarts, it brings
the folder back on the main accounts; Today says so and offers Reopen. Only subscription accounts can be chosen.

**Why.** The Claude Code and Codex extensions read their account from the environment VS Code gave the window when it
opened, and VS Code does not keep that environment. The way was checked on Windows with VS Code 1.151; on macOS and
Linux it is built but not yet tried.

**What to do.** Close the window in VS Code, then open the folder again from Harness Manager.
