# Known limits

What Harness Manager does not do yet, or cannot do, with the reason and what to do about it. Only open limits are
listed. Each has an id (`KL-n`) that a pull request or an issue can name; ids are not reused. When a limit is fixed,
delete its entry here (and from the wiki's copy) in the same pull request, and close its issue.

Verdicts:

- **Fixable**: we can build it; the entry says how.
- **Workaround**: there is a way to get the result today.
- **Cannot**: the data does not exist or the tool does not allow it; the entry says why. Often there is still a workaround.
- **By design**: we chose this on purpose; the entry says why.

Last reviewed: 7 December 2026, on branch `feat/resets-projects-families`. Each open limit that can change has a GitHub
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
| KL-18 | Account sync | Removing a secret value from a shared MCP server does not remove it on your other computers | Fixable | [#19](https://github.com/abushanab-net/HarnessManager/issues/19) |
| KL-19 | Account sync | A computer without key sync cannot read the account offer of one that has it | By design; workaround | — |
| KL-20 | Sessions | A computer on an older version stops reading the sync journal at a link you set by hand | Workaround | — |
| KL-21 | Usage | Sub-agent spend another computer synced before this version stays filed under the parent | Workaround | — |
| KL-22 | Messages | A message for another computer that is not connected directly takes up to a minute, while both apps run | Workaround | — |
| KL-23 | Messages | A Codex session takes a message only at its next turn: an idle one is not woken | Cannot today; workaround | — |
| KL-24 | Messages | A Claude Code sub-agent takes no message of its own | Cannot; workaround | — |
| KL-25 | Switch at a limit | A Codex session's limit is read from its rollout's readings, not yet checked against a real refusal | Fixable | — |
| KL-26 | Switch at a limit | The phone is not told of a switch, and the window only while it is open | Fixable | — |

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

## Usage

### KL-21. Sub-agent spend another computer synced before this version stays filed under the parent

**What happens.** A Claude Code sub-agent's spend is now filed under the sub-agent, and this computer re-files its own
older usage once. Usage that came from another computer before that computer ran this version stays filed under the
parent, so the sub-agent's own readouts show nothing for it. Totals by account, project and day are right either way.

**Workaround today.** Update the other computer: what it syncs from then on is filed under the sub-agent.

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

### KL-18. Removing a secret value from a shared MCP server does not remove it on your other computers

**What happens.** With key sync on, an MCP server's secret values (an `env` value, a header) reach the other computers
that brought the server. If you later empty one of those values here, the other computers keep theirs.

**Why.** The key vault carries values that are set; an emptied value is not sent as a removal.

**Fix.** Send an emptied value as a removal through the vault, as a removed API key is.

**Workaround today.** Empty the value on each computer, in Library › MCP servers.

### KL-19. A computer without key sync cannot read the account offer of one that has it

**What happens.** With key sync on, a computer seals its account offer in the sync folder with the vault's key. A
computer without key sync cannot open it, so it is offered nothing from that computer, and its log says why.

**Why.** Only computers that hold the vault's key can read a sealed offer. That is what sealing is for.

**Verdict.** By design.

**Workaround today.** Turn key sync on there too (Computers › Sync API keys, with the recovery key), or turn it off on
the computer that shares.

## Messages between sessions

### KL-22. A message for another computer that is not connected directly takes up to a minute, while both apps run

**What happens.** `hrm tell <computer>/<tool>/<account>/<id>` and Tell on another computer's session go over the
direct connection at once when the two computers can connect. Otherwise they go through the hub or the sync folder:
each computer posts its waiting messages there once a minute (sealed with the ring key on a hub) and reads the
others', so a message and its receipt each take up to a minute, and only while the Harness Manager app runs on both
computers (or `hrm computers now` is run). Either way the receiving computer takes it only when **Take messages from
your other computers** is on there.

**Why.** The hub needed no new route: each computer's post rides in its own space on the hub, which every hub
version keeps, and the hub only answers when asked, so the computers look once a minute.

**What to do.** For delivery within seconds, turn on **Connect directly** on both computers.

### KL-23. A Codex session takes a message only at its next turn: an idle one is not woken

**What happens.** A message for a Codex session goes through `codex queue`, which Codex reads when the session next
runs a turn. A Codex session that waits at its prompt does not start a turn by itself.

**Why.** Codex has no hook that can wake a session, and Harness Manager does not start Codex with hooks yet. Its
app-server can steer a running session, but it is marked experimental.

**What to do.** Type anything in the session, or resume it, and it takes the message. The app-server route is the
fix once Codex marks it stable.

### KL-24. A Claude Code sub-agent takes no message of its own

**What happens.** Tell is not offered on a Claude Code sub-agent, and `hrm tell` refuses one.

**Why.** A sub-agent runs inside the process of the session that started it, and that session's hooks speak for
both.

**What to do.** Tell the session that started it; it can pass the message on to its sub-agent.

## Switch at a limit

### KL-25. A Codex session's limit is read from its rollout's readings, not yet checked against a real refusal

**What happens.** With **Switch account at a limit** on, a Codex session is switched when the newest `rate_limits`
reading in its rollout shows a window at 100% that has not reset, and the rollout has been quiet for ten seconds. A
Codex that refuses a turn without writing such a reading is not switched; one that writes 100% while its turn still
runs a long command is switched while it works.

**Why.** Harness Manager starts Codex without hooks, and no rollout of a refused Codex turn was at hand to read
what Codex records then. Claude Code's signal was checked against real refused turns.

**What to do.** Resume as from the session's menu does the same by hand. To fix it, read the rollout of a Codex
session that reached its limit and match what it records in `switch::limit_in`.

### KL-26. The phone is not told of a switch, and the window only while it is open

**What happens.** A switch is said in both terminals, kept as an event and shown as a message in the window. The
phone gets no notification of it, and a window that is hidden in the tray shows the message to nobody.

**Why.** The push relay carries one kind of notice today, a session that needs you, and the app has no system
notification of its own.

**What to do.** The session's page shows "continued from account …", and the first terminal says where the session
went once its tool closes. A second kind of push, and a tray notice, are the fix.
