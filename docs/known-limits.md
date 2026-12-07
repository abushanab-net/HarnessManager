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
| KL-1 | Sessions | A parent's conversation does not mark where each sub-agent started | Fixable; workaround | [#10](https://github.com/abushanab-net/HarnessManager/issues/10) |
| KL-2 | Sessions | A Claude Code sub-agent never shows as running | Fixable; workaround | [#11](https://github.com/abushanab-net/HarnessManager/issues/11) |
| KL-3 | Sessions | Links you set by hand stay on the computer you set them on | Fixable; workaround | [#12](https://github.com/abushanab-net/HarnessManager/issues/12) |
| KL-4 | Sessions | A tool started inside a session without `hrm run`, and gone before Harness Manager saw it, is not linked | Cannot; workaround | — |
| KL-5 | Sessions | A fork made with Claude Code's own `--fork-session` in a plain terminal is not linked | Cannot; workaround | [#13](https://github.com/abushanab-net/HarnessManager/issues/13) |
| KL-6 | Sessions | A session resumed on another computer (Resume here) shows no link | By design | — |
| KL-10 | Phone | The phone lists sessions flat, without families | By design for now; fixable | [#14](https://github.com/abushanab-net/HarnessManager/issues/14) |
| KL-11 | Usage | A Claude Code sub-agent's spend counts in its parent's per-session numbers | Fixable; workaround | [#15](https://github.com/abushanab-net/HarnessManager/issues/15) |
| KL-14 | Account sync | A computer on an older version drops the sharing choices when it saves the account list | Cannot for old versions; workaround | — |
| KL-15 | Account sync | A hub that runs an older release does not carry accounts | Workaround | — |
| KL-16 | Account sync | Logins and API keys never travel with an account | By design | — |
| KL-18 | Account sync | Removing a secret value from a shared MCP server does not remove it on your other computers | Fixable | [#19](https://github.com/abushanab-net/HarnessManager/issues/19) |
| KL-19 | Account sync | A computer without key sync cannot read the account offer of one that has it | By design; workaround | — |

## Sessions: sub-agents, forks and sessions started inside another

### KL-1. A parent's conversation does not mark where each sub-agent started

**What happens.** A parent session's page shows its Family card with every sub-agent, but the conversation itself has
no card at the turn where a sub-agent was started.

**Why.** The page draws the parent's transcript without matching its steps to the sub-agents.

**Fix.** Claude Code writes the `toolUseId` of the call that started a sub-agent in `subagents/agent-*.meta.json`.
Match it against the parent's tool steps and draw the card there. Codex writes no such id in the thread's
`session_meta`; for Codex, place the card by start time instead.

**Workaround today.** The Family card at the top of the parent's page lists every sub-agent, with its time on the
parent's clock, and opens each one.

### KL-2. A Claude Code sub-agent never shows as running

**What happens.** A Claude Code sub-agent shows as ended even while it works, so the family's "running" count leaves it
out.

**Why.** A sub-agent runs inside its parent's process. Harness Manager finds running sessions by their process, so
there is no process of its own to find.

**Fix.** Call a sub-agent running while its parent is open and its log (`subagents/agent-*.jsonl`) was written in the
last minute or two, and its `.meta.json` does not say `"finished": true`.

**Workaround today.** The parent shows as running, and its page's Family card shows which sub-agent wrote last.

### KL-3. Links you set by hand stay on the computer you set them on

**What happens.** "Move under a session…" and "Detach" change the families on this computer only.

**Why.** The links are kept in this computer's database, and the sync journal does not carry them.

**Fix.** Add the hand-set links (and detaches) to the sync journal as their own entries, so every computer applies them.

**Workaround today.** Set the link on each computer.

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

### KL-10. The phone lists sessions flat, without families

**What happens.** The phone companion shows every session as its own row.

**Why.** Its list has a fixed page size, and nesting changes how many rows a page holds.

**Fix.** Send the phone the family counts and let it fold them, once the phone app is updated to read them.

## Usage

### KL-11. A Claude Code sub-agent's spend counts in its parent's per-session numbers

**What happens.** The parent session's token and cost readouts include its sub-agents' spend, and a sub-agent's own
readouts are empty. Totals by account, project and day are right; nothing is counted twice.

**Why.** Claude Code writes the parent's session id on every line of a sub-agent's log, so the usage import files that
spend under the parent.

**Fix.** Tag each usage row with the `agentId` when it has one, and split per-session numbers by it.

**Workaround today.** The Family card shows each member's own tokens, read from its own log.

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
