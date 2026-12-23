# Security policy

Harness Manager handles other people's logins and API keys, so security reports get priority.

## Reporting a vulnerability

Report it privately through GitHub: **Security → Report a vulnerability** on this repository
([direct link](https://github.com/abushanab-net/HarnessManager/security/advisories/new)).
Please do not open a public issue for a security problem.

Include what you found, how to reproduce it, and which version you used (Settings → Updates shows it).
You will get an answer within a week. A fix ships in a new release, and the advisory is published once
installed copies have had the chance to update.

## Supported versions

Only the newest release gets security fixes. Installed copies update themselves (Settings → Updates).

## What the app promises

These are the rules a report would show broken:

- Subscription logins are never refreshed, and never sent anywhere except in one case: with live Claude limits on
  (off by default), a Claude account's saved access token goes to Anthropic itself, to read that account's limits.
  The app reads what each tool saved. One exception to that: Antigravity has a single login for the whole computer,
  so Harness Manager keeps a copy of each Antigravity account's login in the credential store and puts it in place
  when that account starts. That swap exists on Windows only: on macOS and Linux Antigravity runs as its one
  account, and Harness Manager keeps no copy of its login.
- API keys, and the env and header values of MCP servers, live only in the operating system's credential store:
  Windows Credential Manager, the Keychain on macOS, the Secret Service on Linux (GNOME Keyring, KWallet). They
  never go into command-line arguments, logs or backups. The account list holds an empty marker in their place,
  with one exception: an MCP value the store refuses (too large for one credential, for example) stays in the
  account list, and the log says so. Each tool you tick for an MCP server also gets that server's real values in
  its own config file, because the tool reads them there. This computer's device key, ring key, hub token and
  vault key are kept in the same store.
- With key sync on (off by default), API keys also travel to the owner's other computers that turn it on, and a
  copy stays in `vault.bin` in the data folder. They travel and are kept sealed with ChaCha20-Poly1305 under the
  vault key, bound to the computer that sealed them, so the hub, the shared folder and a paired computer without
  that key see ciphertext only. A computer the owner approves on the hub receives the vault key with the approval,
  sealed, even with key sync off; on any other computer it is typed, and pairing two computers directly never
  carries it. A computer that received keys keeps them: after losing one, the keys must be replaced at their
  providers.
- On macOS and Linux, a computer where that store cannot be reached (a Linux server with no desktop session, a
  Mac whose keychain is locked) keeps the same secrets in one file, `secrets.json` in the data folder, which only its owner can read
  (mode 0600). The values in it are encoded, not encrypted: the file's permissions are its whole protection. It
  is never in a backup, and `hrm secrets check` says which of the two a computer uses.
- On macOS and Linux the data folder is its owner's alone (mode 0700): the database in it holds the local router's
  token.
- What another computer, the shared folder or the hub sends is checked before it is used: names must be plain
  names, sizes have a limit, and another computer's journal never changes what this computer
  recorded itself. Where two other computers report the same response or session, the fuller or newer copy counts.
  A message for a session that comes through the shared folder is delivered only when a computer this one already
  knew signed it.
- The environment switches the test suite uses are ignored by an installed copy working on its own data folder.
- The local router listens on 127.0.0.1 only and refuses any request without its token.
- Updates install only when signed by the release key.
- Harness Manager only removes MCP servers, skills and settings that its own ledger says it wrote.
