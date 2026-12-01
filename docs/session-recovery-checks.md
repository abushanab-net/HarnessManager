# Session recovery: checks with the real tools

The automated tests run against the fake harness (`crates/fakeharness`). They prove that Harness Manager puts a
transcript where each adapter says the tool looks, and launches the resume command the adapter gives. Only the
real tools can prove that the tool then finds the session and continues it. Run these checks in throwaway accounts
before a release that changes the archive, backups, restore or `materialize`, and record the result below with the
tool versions.

Each check starts from a session with at least two turns and one tool call, in a project folder of its own.

## Claude Code

| # | Check | Expected |
|---|---|---|
| C1 | Archive a session (`hrm settings archive_days 1`, `hrm archive now`), then `hrm archive restore <account> <id> --resume` | The file is back under `projects/<folder>/<id>.jsonl`, byte for byte; Claude Code opens a fork that knows the earlier turns |
| C2 | Same, after deleting the project folder; restore with `--cwd <another folder>` | The copy lands under the new folder's `projects/` entry; the fork opens there; old absolute paths in the log do not stop it |
| C3 | Restore into another Claude account of the same person (`hrm resume <account> <id> --as <other>` after a restore) | The other account resumes it; nothing in the first account changes |
| C4 | Set `cleanupPeriodDays` to 1 in an account's `settings.json`, back up with transcripts, start Claude Code the next day, then restore the backup | The deleted session is listed as archived, reads, and restores as in C1 |

## Codex

| # | Check | Expected |
|---|---|---|
| X1 | Archive a rollout, restore it, `codex resume <id>` from the project folder | Codex finds the rollout under `sessions/YYYY/MM/DD/` without a change to `state_5.sqlite` |
| X2 | After X1, open the Codex session picker | The restored session is listed (or note how long until it is) |
| X3 | Archive a session that `codex archive` had already moved to `archived_sessions/` | It is archived and restored like any other; note whether `codex unarchive` is then needed |
| X4 | Check `state_5.sqlite` after an archive (the rollout gone, its thread row kept) | Codex starts and lists normally; record any error that names the missing file |

## OpenCode

OpenCode keeps sessions in its database; the archive does not move them. Carried sessions go through
`opencode export` and `opencode import`.

| # | Check | Expected |
|---|---|---|
| O1 | Resume here a session carried from another computer | `opencode import` keeps the session id; the desktop app lists it |
| O2 | Export with `--sanitize` | Record what it removes, for a readable export without secrets |

## Antigravity

| # | Check | Expected |
|---|---|---|
| A1 | Copy a conversation's `.db` (and its `-wal` file) while Antigravity runs | Record whether the copy opens consistently, and whether `--conversation <id>` resumes it after it is put back |

## Record

| Date | Tool and version | Checks | Result | Notes |
|---|---|---|---|---|
| | | | | |
