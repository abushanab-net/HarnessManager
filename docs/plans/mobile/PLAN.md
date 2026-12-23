# Mobile companion: implementation plan

The design was approved with the owner on 26 Nov 2026 after three reviews. The approved design is **Calibre**. This
file is the contract that the work packages build against. Change it only by agreement; the sections marked **contract**
are what other packages rely on. The plan's review page is `docs/plans/mobile/plan.html`.

## Decisions already made

- **Flutter** for iOS and Android, built together. Home-screen widgets, lock-screen widgets, the Live Activity and the
  Android ongoing notification are **native** (SwiftUI WidgetKit / ActivityKit, Kotlin Glance / NotificationCompat).
- **Away from home through the owner's hub from day one**, on top of direct LAN / VPN.
- **Push through a small relay that we operate** for the store builds. Payloads carry no content ("A session needs
  you"); the phone fetches the details after unlock.
- **Grants per computer:** Summaries and Transcripts on by default, **Control** granted on the computer. Control
  answers requests, replies to a session and stops a running turn (Reply and Stop since WP-M8, below).
- **Question window:** 60 s when a phone that may answer (Control and Transcripts) is paired, 15 s otherwise. A phone answers a permission request up to 300 s
  after it opened; the desktop waits as long as `request_seconds` says (up to 15 min), as in 1.13.2.
- **Game layer: balanced.** XP, harvest, streak, levels (Connected → Organized → Planner → Strategist), badges with
  their rule, weekly recap. Points only for saving room or time. It can be switched off.
- **Design:** Calibre. Every screen, state, moment, the three Android adaptations and the desktop S24 frames are
  kept as drawn.
- **Widgets (all designer A):**
  - iOS home screen: small A1 Use next dial; medium A1 Three dials + requests; large A1 Whole board.
  - iOS lock screen: circular A2 Waiting + timer; rectangular A1 Next reset + bar; inline A1 Pick and reset.
  - Live Activity A1 Followed session, private by default; Dynamic Island A1 set.
  - Android: resizable widget A1 Use next dial; ongoing notification A1 Chronometer + actions, with a public version.

### Decided with the plan (26 Nov 2026)

- **The app lives in a separate repository** (wave 2 creates it). This repository keeps the desktop, the hub, the push
  relay and `crates/companion-proto`; the app takes the protocol crate as a git dependency through
  **flutter_rust_bridge**, so both sides run the same pairing and sealing code.
- **The push relay runs in Docker next to the hub** on the owner's server.
- **No store accounts yet: internal builds first.** Android runs from the emulator and sideloaded builds. iOS needs the
  Mac (MINI) and a free Apple ID for simulator and own-device builds; APNs push and Live Activity push updates need a
  paid Apple Developer membership, so those spikes wait for it. Android push needs a Firebase project.
- **Minimum OS: iOS 17 and Android 8 (API 26).**
- **App name Harness Manager, identifier `net.abushanab.harnessmanager`** on both platforms.
- **Wave 1 starts now, in parallel.** The protocol crate is part of WP-M1, because the desktop's tests use it from the
  first day; WP-M2 builds against the `phones` contract below.

## What exists and what is new

| Exists today | Used for |
|---|---|
| `core/sync/peer/pairing.rs`: six-digit code, SPAKE2, sealed payloads, 2 min, 3 failures | Phone pairing reuses the exchange, with its own payload and route |
| `core/sync/peer/identity.rs`: Ed25519 key and self-signed certificate | The desktop's identity, pinned by the phone |
| `core/sync/peer/listener.rs`: mutual TLS with a `Paired` client-certificate verifier | The companion API is served by the same listener, with phone certificates in their own table |
| `core/sync/peer/mdns.rs` | The phone finds a computer showing a code on the LAN |
| `core/hooks.rs`: `run_ask` rows, `answer()` updates only an open, unexpired row of a live hook | Answering from the phone goes through `answer()` unchanged |
| `core/terminal.rs`: `reply()` and `stop()` for an owned Windows terminal | Stop from the phone (WP-M8). A phone's Reply is a message (`core/mail.rs`), not typed into the terminal |
| `hub` + `core/sync/hub.rs`: device records, encrypted chunks, presence, `/v1/events` WebSocket | The phone mailbox is added to the hub |
| `app/src-tauri/src/main.rs`: the session heartbeat runs in the background, not in the window | Requests wait for the phone while the app is in the tray |

**New:** phone enrollment and grants, the companion API, the action contract with receipts, a phone mailbox on the hub,
a push relay service, the desktop "Pair a phone" UI and Phones list, `hrm phones` in the CLI, a small Rust protocol
crate shared with the app, and the Flutter app with its native widgets.

**Must not happen:** a phone never receives the ring key and is never stored in `peers`. Today's computer pairing sends
the ring seed (`payload()` → `ring_for_pairing`) and admits paired certificates to journal and transcript routes. A
phone gets neither.

## Contract: phone enrollment

- Table `phones(phone_id text primary key, name text, platform text, cert_pem text, pubkey text, x25519 text,
  grants text, paired_at integer, last_seen integer, revoked_at integer, relay_handle text)`, with `hub_mailbox`
  (the phone's id on the hub, for a phone paired through it) and `hub_gone` (when the hub acknowledged deleting it). `grants` is JSON
  `{"summaries": bool, "transcripts": bool, "control": bool}`.
- The desktop shows **Pair a phone**: a QR code holding `hm-phone:1?h=<host:port>&c=<code>&f=<desktop fingerprint>`
  and the same six digits in plain text. The pairing port lives two minutes and allows three failures, as for computers.
- Since 1.16.1 the QR code may add `&a=<host:port>,<host:port>…`: the computer's other addresses, after `h`, in the
  order to try them. The desktop offers its LAN IPv4 addresses on up interfaces (10/8, 172.16/12, 192.168/16, then
  CGNAT 100.64/10 for VPNs), leaving out loopback, link-local and virtual adapters (Hyper-V vEthernet, WSL, Docker),
  then `<name>.local` (mDNS), then the bare computer name, which Android cannot resolve. A host given by the owner
  (`hrm phones pair --host`, or the `host` argument of `phones_pair_start`) is the only address. An app that reads
  only `h` still pairs at the first address; companion-proto's `join_qr` tries each in order, `/pair/hello` with a
  3 s limit for all but the last, and pairs with the first that answers (asking hello costs no try of the code). The
  dialog shows the first address beside the six digits for typing, and the others smaller.
- Routes on the pairing port: `GET /pair/hello`, `POST /pair/phone/start` (SPAKE2, phone is A),
  `POST /pair/phone/finish` (the phone's sealed payload: id, name, platform, cert_pem, pubkey, x25519).
- After `finish` the desktop shows the phone's name, the **three verification words** (derived from the SPAKE2 key on
  both sides) and the grant switches. Nothing is sealed back until the owner approves.
- `GET /pair/phone/result?id=` returns `pending`, or the sealed desktop payload (id, name, cert_pem, pubkey,
  address hints (each address the QR code offered, with the listener's port, then the bare name; the phone moves the
  one that answered the pairing to the front), the granted scopes, and `x25519`, the key the phone seals mailbox messages to), or `refused`. The
  direct payload carries no hub token: a phone gets one by pairing through the hub (below). The phone polls
  it; the S4 "Waiting for approval" screen shows the time left.
- Revoking a phone sets `revoked_at`, cuts its open connections, deletes its hub token and mailbox, and deregisters
  its relay handle. The Phones list shows which of these were acknowledged.

## Contract: the desktop's phone operations (WP-M1 implements, WP-M2 calls)

```rust
// crates/core/src/phones.rs
pub fn list(ctx: &Ctx) -> Result<Value>;
//   [{phone_id, name, platform, grants, paired_at, last_seen, revoked_at, route: "direct"|"hub"|null,
//     acks?: {connection, hub, push}}]   acks on a revoked phone, as they stand now
pub fn set_grants(ctx: &Ctx, phone_id: &str, grants: &Value) -> Result<Value>;   // the phone's row
pub fn revoke(ctx: &Ctx, phone_id: &str) -> Result<Value>;
//   {phone_id, revoked_at, acks: {connection: bool, hub: bool|null, push: bool|null}}
//   connection: true once the listener holding the phone's connections has cut them (it may run in another process;
//   revoke waits up to 3 s, and a later acknowledgement shows in list)

// crates/core/src/sync/peer/mod.rs, on Runtime
pub fn phone_pair_start(&self, ctx: &Arc<Ctx>, host_name: Option<&str>) -> Result<Value>;
//   {attempt, code, expires_at, host_hint, hosts, port, qr, state}   hosts: every host:port in order, host_hint the first;
//   qr = "hm-phone:1?h=<host:port>&c=<code>&f=<fingerprint>[&a=<host:port>,…]"
pub fn phone_pair_status(&self) -> Option<Value>;
//   {attempt, state: "waiting"|"confirm"|"paired"|"refused"|"expired"|"failed", phone?: {name, platform}, words?: [3],
//    error?, code, expires_at, host_hint, port, qr}
pub fn phone_pair_approve(&self, ctx: &Arc<Ctx>, attempt: &str, grants: &Value) -> Result<Value>;  // the status after
pub fn phone_pair_refuse(&self, attempt: &str) -> Result<Value>;
pub fn phone_pair_cancel(&self, attempt: &str) -> Result<Value>;                // null
pub fn phone_pair_end(&self, attempt: &str, within: Duration) -> Result<bool>;   // true once the phone fetched
```

- Once the owner decided, the attempt's status carries `fetched` (false, then true when the phone has read its
  decision from `GET /pair/phone/result`; that change is a `phones-pairing` event too). The result route stays up until
  the attempt ends (the code's two minutes and 30 s more). A caller that ends once paired (`hrm phones pair`) calls
  `phone_pair_end`: it waits up to 30 s for the fetch, then stops showing the code; the app's window keeps the
  attempt to its end.
- The sealed approval names the port this computer's listener holds at the moment of approval (the Runtime's own
  listener, else the one another process of this computer holds, as saved), never the port a context opened before
  the listener chose one (0 on a data folder new to the direct connection); an approval with no port is refused.
- `hrm phones pair` runs beside the app or `hrm computers serve`: when this computer's listener port is already
  held, it pairs on its own pairing port and gives the phone the running listener's port.

Every status change is also sent as the event `phones-pairing` with the status value, as `computers-pairing` is today.
`attempt` names one showing of a code: approve, refuse and cancel pass the `attempt` of the status the owner is looking
at, and are refused for any other, so a decision taken on one phone's words never lands on another's.

## Contract: companion API (`/c1`, on the peer listener, phone certificates only)

Every answer carries `computer` (id and name), `observed_at` (ms) and, where it applies, `actions` (what this phone may
do now, with the reason when it may not). A route outside the phone's grants answers 403. Peer certificates are
refused on `/c1`, and phone certificates on `/v1`.

| Route | Grant | Returns |
|---|---|---|
| `GET /c1/hello` | any | computer, app version, `api: 1`, grants, server time; with Summaries, `computers`: the other computers this one knows (id, name, os, last seen) |
| `GET /c1/overview` | summaries | needs-you count and soonest expiry, `at_computer` count, running (sessions working, waiting or at their prompt, seen by their console or reported by `hrm run`, each once), next reset, today, `today_cost` (list prices, USD, null when no price is known), `daily_tokens` (the last 30 days here, oldest first), `use_next` with its reason, the desktop's `why` line, its window (label, left, reset, `out_at`) and `runner_up` (profile, name, left, `out_at`, the desktop's line) |
| `GET /c1/accounts`, `/c1/accounts/{profile}` | summaries | windows (left %, reset at, `hours` long, the forecast: `left_at_reset`, `runs_out_at` before the reset), plan, reading age, login attention, 7-day tokens |
| `GET /c1/sessions?cursor=` | summaries | sessions with state, project, account, computer and optional `project_key` for the project detail route; the title only with Transcripts |
| `GET /c1/projects/{key}` | summaries | 30-day usage for one project across the merged request log, including per-model counts and the daily token series (below) |
| `GET /c1/sessions/{harness}/{profile}/{id}/transcript?after=` | transcripts | transcript pages, bounded |
| `GET /c1/requests` | summaries | open requests: kind, expires, state version, `opened_at`, `session_id`, `cwd`, the account; with Transcripts also tool, what (command or question), the question's options, the session's `title`, a permission's `description` and Claude's `last_line` before the request (from the transcript), and without it `at_computer`: "Open it at the computer to see what it asks"; `title` and `last_line` are null without a transcript, and the request is listed all the same. A question whose window ended is listed for ten minutes more with `state: "expired"` and `ended_at`; open ones say `state: "open"` |
| `GET /c1/events` | summaries | WebSocket: `needs`, `changed`, `run-state`, `revoked` (`revoked_at`, `why`: revoked, paired again, summaries withdrawn or removed, `by`: the computer) |
| `POST /c1/actions` | control | a receipt (see below); an answer also needs Transcripts |
| `GET /c1/actions/{action_id}` | control | the stored receipt, for "delivery unknown" |
| `PUT /c1/push` / `DELETE /c1/push` | any | registers or removes the phone's relay handle |

Of a request's tool input a phone gets its command or file (`what`), a permission's `description`, and a question's
text and options. A tool with neither command nor file (a web address, an MCP tool's arguments) has its whole input in
`what`, a field to a line, up to 4,000 characters: a phone must not approve what it was not shown. `left_out` says what
is missing: "change" for an edit, of which only the file is named, and "input" for one that is longer, which is marked
`at_computer` and refused from a phone. All these, every session title (one can be the session's first prompt) and
Claude's last line reach a phone only with **Transcripts**. A phone with Transcripts already reads the transcripts,
which hold the same commands word for word, so hiding parts of a request from it protects nothing; a phone with
Summaries alone gets none of that content, and no attempt is made to guess what in it is a credential. Without
Transcripts a request shows its kind (permission or question), the computer, the project, the account, the time left
and `at_computer` "Open it at the computer to see what it asks"; a session shows its tool, project, account, computer
and state, and no title. `/c1` and the hub mailbox's snapshot build these with the same function
(`core::companion::requests_of`), with the phone's own grant. Answering needs Control **and** Transcripts (a phone
answers only what it can read): an answer from a phone without Transcripts is `unavailable` with that reason, checked
at the claim and again where the answer is written. This serves the release criterion that a Summaries-only phone
receives no command, question or title, a credential typed into one included. A snapshot that cannot be built is
skipped, logged, and the mailbox pass goes on.

### Game history under Summaries

Older desktops may omit all of these additions. Readers treat a missing history as unavailable. An empty array
from a desktop that serves history means it found no matching observations. Times are Unix milliseconds.

- Each account on either accounts route includes `past_resets`, oldest first. Each entry has `window` (tier ID),
  `resets_at`, `read_at` and `left` (percent). The range includes both endpoints of the past 56 days. Each reset
  time comes from a stored reading. The last reading for that window and reset strictly before the reset supplies
  `read_at`. Its room is usable through six hours of age, inclusive. Older readings retain their timestamp and
  report null room. If there was no pre-reset reading, both fields are null.
- The account's `run_outs` lists `{window, at}` oldest first over the same 56 days. The time is the first stored
  reading at 100% used for an episode in that window. A later reading below 100% or a new reset starts a new
  episode. Remote readings require a matching login for the same profile.
- The overview's `request_days` contains 60 local calendar days through today, oldest first, each with `day`
  (YYYY-MM-DD), `requests` and `known`. Requests count merged records, including zero-token requests. Any request
  establishes a worked day even if more requests could arrive. For an empty day, a skipped sequence range, a
  pending backlog or a peer with no sync evidence makes activity unknown. A caught-up peer establishes empty days
  only before its last synchronized calendar day. With no peers, local records determine every day.
- Sessions supply an opaque `project_key`. Pass it as one URL segment to the project route. An encoded desktop
  project key also works. An unknown key returns 404. The response contains the usual stamp, the opaque `key`,
  `tokens`, `cost_usd`, `requests`, `by_model` (model name to `{tokens, cost_usd, requests}`) and `daily_tokens`
  (30 `{day, tokens}` entries, oldest first, including today). All totals cover those same local calendar days.
  Tokens include input, output, cache reads and cache writes. Costs sum the priced requests at their stored USD
  list prices and are null when none are priced. An indexed project with no usage returns an empty model map,
  zero requests and tokens, and a zero-filled series.

The phone tells a removed phone from a computer it cannot reach by companion-proto's `ConnectError`: `Revoked` when the
computer sent a TLS alert, `Unreachable` for everything else on the way (no answer, a dropped or refused connection, a
timeout, a certificate that is not the paired computer's); an HTTP refusal stays `Refused`. The listener makes the
alert reliable: no TLS session resumption (every connection's certificate is verified at the handshake), and a
connection it refuses is closed only after what the phone already sent is read (at most 64 KiB, half a second), so
no reset swallows the alert.

`use_next` is computed once, in core, from the rule the desktop uses today (`recommendedFor` in `app/ui/home.js` moves
to Rust), so the desktop, the phone and the widgets always agree.

## Contract: actions and receipts

```
POST /c1/actions
{ "action_id": uuid, "kind": "answer",
  "target": { "run": str, "ask_id": str }, "state_version": int, "expires_at": ms,
  "payload": { "behavior": "allow"|"deny" } | { "answers": {...} } }
→ { "action_id", "status": "accepted" | "already_handled" | "expired" | "unavailable" | "unknown", "detail", "at": ms }
```

- **`reply`** (`target: {"run": "", "session": "<harness>/<profile>/<id>"}`, `payload: {"text"}`) is a message to
  the session, sent as `hrm tell` sends one (`mail::resolve`, then `mail::send`) and marked as the owner's, through
  the phone. It needs Control and Transcripts. It names no state version and consumes none: the session takes a
  message at its next step, whatever it does meanwhile, and the action id keeps it to one message. Its receipt carries
  `delivery`, the message's state when the receipt is read (`queued`, `delivered`, `expired`, `failed`), so the phone
  asks for the receipt again to see how far it got. A session of a tool Harness Manager cannot hand a message to, a
  Claude Code sub-agent and an archived session refuse it, in the action and in the session's `actions`.
- **`stop`** (`target: {"run"}`, `payload: {}`) is Ctrl+C typed into the terminal of a run that owns it
  (`terminal::stop`), the interrupt each tool handles itself. It needs Control only. It is refused unless the run
  owns its terminal and its hooks say a turn runs or a request waits (at an idle prompt Ctrl+C exits Codex and asks
  Claude Code to exit), and it names and consumes the state version, so a second tap on the same screen is
  `expired`. Nothing is killed, and a session Harness Manager did not start in its own terminal is never touched.
  Only a Claude Code run is offered Stop. No hook reports an interrupt made in the terminal, so its log is read first:
  one that ends with an interrupt is at its prompt, and the Stop is refused. Codex reports its turns now, but not that
  one was interrupted, and Ctrl+C at its prompt ends it: a phone is told to stop it at the computer.
- Every item of `GET /c1/sessions` carries `actions` (`reply`, `stop`), each with the reason when this phone may
  not. The desktop's own Reply and Stop and `hrm reply` / `hrm stop` are unchanged.
- The origin rechecks grant, run, request and state version immediately before it acts, serialises actions per run,
  and keeps each receipt 24 h in `phone_actions(action_id primary key, phone_id, kind, target, status, detail, at)`.
  One transaction claims the action: it consumes the state version (a second action on the same screen is `expired`)
  and reserves the receipt before anything reaches the session. `unknown`: the computer stopped between reserving and
  recording the outcome; the answer may have arrived and is never sent again. Where the answer is written (the same
  write that takes the open request) the claimed run version, the action's deadline and the phone's Control are
  checked once more, judged when that write gets the database.
- **A request belongs to the turn that opened it.** The hook writes the request in the same transaction that records
  its permission or question event, bound to the run's turn (a submitted prompt starts a new one); a phone's answer
  to a request from another turn is refused. A hook opening its request keeps 1.13.2's order: in its event's
  transaction it closes the run's open requests and inserts its own. Where the answer is written, the request must still be open and its hook live, the run at the claimed version and turn, both
  deadlines unpassed, the request less than 300 s old, and the enrollment current with Control. A
  hook that cannot record its event fails as it always did; the hook path does no file work beyond 1.13.2's (see the
  release criteria for what a lost event leaves open). The person at the computer answers throughout.
- A repeated `action_id` returns the stored receipt and does nothing again. An answer is never resent automatically.
  When the phone gets no answer, it asks `GET /c1/actions/{id}`, and shows **delivery unknown** if that fails too.
- `answer` goes through `hooks::answer()` with the phone's guard. An accepted answer's receipt reads "Sent to the
  session. If the terminal answered first, nothing changed."
- **Question window:** the wait variable carries 60 when a phone that may answer (Control and Transcripts) is paired, else 15
  (`QUESTION_SECONDS` becomes a function of the phones table); the hook entry's timeout is then 70 s, 10 s beyond the
  window for the hook's start and for printing an answer taken at the window's end, and 15 s without one, as before.
  The desktop's permission wait is `request_seconds` (up to 15 min) and its hook entry 30 s more, as in 1.13.2; a
  phone may answer only within 300 s of the request's opening (refused at the claim and at the write). Every phone
  view shows that window: the request list, the `needs` event and the overview give `expires` as the earlier of the
  request's own expiry and 300 s after it opened; past it, a request is listed with `at_computer` ("Answer it at the
  computer: ...") and counted in the overview's `at_computer`, not in `needs_you` or the event's `count`.

## Contract: the hub, for phones

**Experimental, and off.** The hub mailbox ships switched off: the desktop setting `phones_via_hub` (default false,
`configure {phones_via_hub}`) gates everything phone-related on the hub on the desktop side. `hrm phones pair --hub` turns it
on and shows a hub invite (`mailbox::pair_start`); the window has no control for it yet. Off, the desktop sends
the hub no phone invite, runs no mailbox pass and sends no snapshot; only a deletion already owed there (a phone
paired through the hub while it was on, revoked since) is still sent. Direct pairing, the push relay and the
computers' own sync through the hub work as before, on or off. What follows is the contract as built; its hardening
before it is turned on by default is WP-M5b below.

- `POST /v1/phones/invite` (a joined computer's token; the admin owns no phone) → `{code, phone_id, expires_at}`: a
  one-use six-digit code for ten minutes, and the phone's id on the hub (`ph-<hex>`, one per invite: a phone paired
  with two computers has two mailboxes). No live invite holds the same digits, a computer's or a phone's. A computer holds
  at most five unredeemed: a sixth replaces its oldest. The computer
  draws an eight-digit secret of its own and shows `hm-hub:1?c=<code>&s=<secret>&f=<its certificate fingerprint>&u=<hub
  url>`, and to type instead, the six digits then the eight; only the six go to the hub. `POST /v1/phones/join
  {code}` → `{phone_id, token, computer: {id, name}, expires_at}`. Join attempts, computers' and phones', are counted
  as they are let in (10 a minute that do not succeed), and one that succeeds gives its place back only to the minute
  it was let in. The **phone token** reaches only `/v1/mail/{its phone_id}/…`;
  every other route answers it 401, `/v1/events` included, and so does its mailbox once the computer that invited it
  is gone. The code alone grants nothing: the computer still approves the phone (grants and verification words)
  through the mailbox.
- The phone reaches the hub over HTTPS, checked against the public roots. Plain HTTP goes only to a private or
  loopback address written as one (10/8, 172.16/12, 192.168/16, 127/8, fc00::/7, ::1), checked again on the
  connection's peer before the code or the token is sent; a name always needs HTTPS.
- Mailbox: `PUT /v1/mail/{phone_id}/up/{seq}` (the phone writes), `PUT /v1/mail/{phone_id}/down/{seq}` (the computer
  that invited it writes), `GET` of either slot by either side, and `GET /v1/mail/{phone_id}/up|down?after=&limit=` →
  `{max, mail: [{seq, bytes, at}], more}`, at most 100 a page. A number is 1 to 2^53 (400 otherwise) and above every
  one used before in that direction, even after its message expired (409 with `max` otherwise); a message is 1 byte
  to 1 MiB (400 empty, 413 refused while it is read); a direction holds at most 16 MiB and 1000 messages (the oldest
  go, the newest stays); each is kept 7 days. A hub database from the first mailbox version (no `bytes`) has it added
  and filled from the bodies at start. Each message up (and the join) is the event `{kind: "mail", id:
  <phone_id>, to: <computer id>}` on `/v1/events`, which the computer it names acts on at once (else it looks every 2 s).
- `DELETE /v1/phones/{phone_id}` (the computer that invited it, or the admin): the token and the mailbox go, and the
  phone's token is 401 from then on (`ConnectError::Revoked` on the phone). A computer leaving the hub takes its phones
  in the same transaction.
- Pairing through the mailbox is the direct pairing's exchange: up 1 `{kind: "pair-start", id, msg, v: 2}` (SPAKE2, the
  computer's secret as password, the phone is A; a first message without `v: 2`, an app up to 1.31 using the hub's code
  as password, fails the pairing with a message to type all fourteen digits or update the app; the app sends
  the six alone, to a computer up to 1.31, only from a scanned invite, whose fingerprint pins the computer), down 1 `{kind: "pair-start", msg}`, up 2 `{kind: "pair-finish", payload}` (the
  phone's payload sealed under the SPAKE2 key). The computer shows the phone's name and the three words. Down slots 1
  and 2 are the pairing's: down 2 `{kind: "pair-result", state: "approved" | "refused", payload?, sig?}` is written only
  once the owner decided, and nothing else goes down before it. An approval carries the desktop payload sealed under
  the SPAKE2 key (`address_hints` empty without the direct connection, `hub_url` and `x25519` set) and `sig`, the
  computer's Ed25519 identity signing `companion_proto::mailbox::approval_binding`: the three messages of the
  exchange, the mailbox, the phone's id and both its keys, the computer's id and both its keys, and the grants. The
  phone accepts it only when the signature checks out under the payload's key, that key is the one its certificate
  is made for, and (from the QR code) the certificate has the invite's fingerprint; a hub, which knows its code but never the
  secret, cannot make one by running either half itself, and has one guess at the secret per invite. The signed approval is kept with the enrollment
  (`phones.hub_pairing`) until it is on the hub, so the mailbox pass delivers it after a restart too; a slot 2 already
  taken must hold that very decision. Up 3 `{kind: "fetched"}` says the phone has it: sealed by the approved phone,
  or signed by the refused one (`fetched_refusal`); the computer counts nothing else. The phone's own messages start
  at up 4, and the phone writes slot 3 before its first of them when it is still empty (once 4 is taken, 3 never can
  be). An approval names a fresh `enrollment` value (in the payload and in `approval_binding`): every mailbox message
  of that pairing names it, so one written in an earlier pairing on the same mailbox, with the same keys, is not this
  one's. The computer's key must be its certificate's own public-key field,
  parsed. The computer keeps each invite (`phone_hub_invites`) from the moment the hub gives it; approval turns it into
  the enrollment, with the pairing's own slots up 1 and 2 handled, in one transaction, and an invite that ends unpaired
  (refused, expired, cancelled, or left by a computer that stopped, once its time and 30 s more are up) is turned
  into a deletion owed on the hub.
- After the approval everything in the mailbox is sealed to the recipient: X25519 + ChaCha20-Poly1305, the sender
  signing with its Ed25519 key (`companion_proto::mailbox::seal_mail`, over `{mailbox, enrollment, dir, seq, at, body}`; the
  computer's X25519 key is derived from its Ed25519 seed). A message changed, sealed by anyone else, or found in a
  slot it was not written for (replayed or moved) is dropped. There is no read cursor, no skipped slot and no retry
  timer: each side keeps the set of slots it handled (the computer: `phone_mail_seen`, keyed by the enrollment's
  generation, the mailbox and the slot; the phone: `Mailbox::state`, which the app keeps). Every look or pass lists
  the mailbox (pages of 100, at most 12 of them and a few seconds, on the phone at most 6 of its 10 s; a page out of
  order, out of 1 to 2^53, or bringing nothing new ends the listing) from where the last one stopped when it could
  not list it all, so successive passes cover the whole of a mailbox slower to list than one pass, and fetches the
  listed slots not handled yet, at most 20 a pass on the computer and 50 a look on the phone: the newest half, and a
  share that moves on each time, so no slot waits for ever behind ones that never open. A slot that does not open, is
  not there, or fails to come (an error reading that one slot) is simply fetched again later, and the slots after it
  are still read: a slot served wrong for a while, missing from a listing, or a false one made up high never hides or
  loses a real one. A handled slot is let go only by age, eight days after it was handled (past the hub's week and far
  past any action's window), never by what a listing shows, so a delivered refusal is never decided again.
  The computer reads each enrollment from one row (mailbox, keys, grants, generation; the generation is the pairing's
  `enrollment` value) and handles a message for that enrollment only. One drainer at a time serves an enrollment's
  mail: it takes a lease (`phone_mail_lease`: owner and expiry, 30 s, renewed before each decision, given back at the
  end of its pass); another process does nothing while it is held, and takes over only once it lapsed (a drainer that
  stopped dead). A message is decided first (the companion API's entry point and guards), then recorded with its
  reply (keyed by generation, mailbox and slot), and the slot is handled from then on: what the phone is told is
  what reached the session. A recorded reply goes out as it was recorded, never decided again (a refusal stays a
  refusal though Control came since). A drainer stopping between a decision and its record leaves it to the next
  holder, which decides again under the action contract's rule (the same action id is the stored receipt; a
  reservation without an outcome reads `unknown`; nothing is sent twice). Every change names generation, mailbox
  and slot, and a worker whose enrollment ended (revoked, or paired again, on the same mailbox too) does nothing more;
  what was handled for an enrollment no longer here goes. A database read that fails records nothing. The hub sees
  sizes and timing only.
- Up: `{kind: "act", action: <the POST /c1/actions body>}` and `{kind: "receipt", action_id, query}` (`query` a
  random id of the phone's question). They go through the same entry point and guards as `/c1` (the enrollment read
  again, Control, `actions::act`). Down: `{kind: "receipt", action_id, query?, receipt}` or `{kind: "refused",
  action_id, query?, status, error}` (403 without Control, as `/c1` answers), and `{kind: "snapshot", hello, overview,
  accounts, requests, refused?}`, each part as its `/c1` route answers it; without Summaries only `hello`, the others
  null and `refused` saying why. A snapshot is built under the enrollment read after the messages were answered, and
  not sent if its grants changed (or it was revoked or paired again) before the very PUT that would carry it, its
  retries included; it is sent when what it
  shows changes (the requests, runs and grants at once, usage and limits at most once a minute) and at least every 5
  minutes. Sessions and transcripts stay
  on the direct connection.
- The phone (`companion_proto::mailbox`): `join_hub_qr` / `join_hub` → `HubJoining` (`words`, `result`, `wait`,
  `mailbox`; the invite's deadline is held to 15 minutes whatever the hub says), and `Mailbox` with the direct
  `Client`'s typed calls (`hello`, `overview`, `accounts`, `account`, `requests`, `act`, `receipt`) plus `sync`,
  `state` / `restore` for the app to keep across restarts (the mailbox, the pairing, the slots handled, the newest
  snapshot and its slot, together; restored only into the same mailbox and pairing, the snapshot shown at once but
  stale until a new one arrives), and `freshness` → `{snapshot_at, snapshot_age_ms,
  heard_at, missed, stale}`: a hub can always withhold mail, so `stale` when no snapshot arrived for 12 minutes by the
  phone's own monotonic clock, when the hub was silent as long, or when the snapshot is that old by the computer's
  signed time; `missed` counts the listed slots not read yet. A newer snapshot is never replaced by an older one read
  later. A look lasts at most 10 s. `receipt` asks the computer each time; each call
  waits on its own (two for one action both get the answer) and its waiter goes when the call ends, given up on
  included.
- The desktop (`core::companion::mailbox`): `pair_start(ctx, on_event) -> HubPairing` with `status`, `attempt`,
  `approve(grants)`, `refuse`, `cancel`, `ended`; the status is `phone_pair_status`'s with `route: "hub"` and
  `hub_url`, and its changes are `phones-pairing` events. `pass(ctx)` is the mailbox pass, run by `sync::hub::watch`.
  `phones::list` gives `route: "hub"`. Each hub's token is kept under that hub's own address, in one write (the
  address is the credential's name): a context names a hub and reads that hub's token only, so a pairing begun on hub
  A and cleaned up while this computer joins hub B sends A its own token, never B's, with no moment in between where
  the two disagree. A token kept by a version before, under the computer alone (1.13 kept no record of its hub), is
  used only when this branch recorded the hub it was for and that hub is the one asked: otherwise there is no token,
  and the computer joins its hub afresh. An upgraded 1.13 desktop on a hub joins once more: nothing it kept says
  which hub issued its token (an interrupted 1.13 join could leave one hub's token beside another's address), so it
  is never guessed. The hub status says `rejoin` with "Join your hub again to keep syncing", shown on the Computers
  page and by `hrm hub status`, and the sync round's error says the same. A join forgets that
  record only once the old token is really gone. An enrollment keeps the hub it was paired through (`phones.hub_url`): only that hub serves it,
  and only that hub's answer settles its deletion. An enrollment with no hub recorded can only come from this branch
  before it kept one (nothing released has hub enrollments): it is served by no hub and its deletion is owed to none,
  so no hub's "no such phone" settles it; pair such a phone again. A deletion owed on the hub (a revocation, the earlier mailbox of a phone paired again, an invite that ended
  unpaired) is written in the same transaction as what owes it, keyed by that hub's address, the mailbox and the
  enrollment (`phone_hub_deletes`), and tried at every pass on that hub until it confirms it (gone, or never there);
  one owed on a hub this computer left stays owed. A revocation from before the queue, not acknowledged, is taken up.
  `acks.hub` on a revoked phone is true once its own hub confirmed its own enrollment's mailbox, false until then,
  null for a phone never paired through it.
- Databases of this branch from before the handled set (its `phone_mail_in` table) are disposable: nothing released
  has hub phones, and that table is dropped at start with what it held.
- Follow-ups (not in this package): the phone's ten-second look deadline enforced around each awaited call (one
  request may take its own 20 s today); a test of a forged refusal acknowledgement; the app saving `Mailbox::state`
  and restoring it at start (the protocol side is here).

## Contract: the push relay

- A new service, `crates/push-relay` (axum, Docker, next to the hub). It holds the APNs key and the FCM service
  account. It stores `relay_handle → (platform, device token)` and nothing else.
- `POST /v1/register {platform, token}` → `{relay_handle, secret}` (from the phone).
  `POST /v1/wake {relay_handle, kind: "needs"|"live"|"low"|"reset", collapse_id}` signed with HMAC(secret), from the
  computer or the hub. `DELETE /v1/register/{handle}`.
- A wake carries its kind and no content. On Android it is a data message `{kind}`: the app words the alert itself
  ("A session needs you", "An account is running low", "An account has room again") and applies the rules kept on
  the phone (which kinds, quiet hours). On iOS the relay sends the same words as an alert, or a Live Activity update
  for `live`. The relay keeps no log of handles against senders, rate-limits each handle, and drops tokens the
  providers reject.
- The phone learns the relay from its computer: `GET /c1/hello` carries `push_relay_url` (the computer's setting, read
  as saved). With notifications allowed, the phone registers its device token there (`companion_proto::push::register`)
  and sends the pair with `PUT /c1/push`.
- Limit wakes (`companion/push.rs`, the app's minute tick): `low` when a window open now has less than 20% left and
  was not told low in this period; `reset` when a window told low reaches its reset or reads as a new period with
  room. A window never told low gets no reset wake. Each kind goes at most once in 15 minutes and covers every window
  that crossed together; what is owed after that waits. Only phones granted Summaries are woken. What was told is kept
  in the database (`kv` `push:limits`), so a restart tells nothing twice.
- The desktop app compares open request IDs on its one-second session heartbeat and sends a best-effort wake for each newly observed request. A request answered between observations needs no wake. The hook only records and waits for the request.
- The phone shares one handle and signing secret for its device token across the owner's enrolled computers. Each desktop keeps its signing secret in its credential store. Removing a computer is a rotation trigger: the phone registers the same device token again, which retires the old handle, and sends the new pair over `PUT /c1/push` to every remaining computer, including offline ones when they reconnect. Local revocation alone cannot invalidate a lost computer's copy.
- A desktop receiving 404 or 410 for its current registration clears it and returns `push_needs_reregistering: true` on that phone's `GET /c1/hello`. If the phone has already rotated, it supplies its current pair to that computer. Otherwise it registers once and distributes the replacement to all remaining computers. A signed PUT clears the flag, as does an intentional DELETE.

## Phases

| Phase | Delivers | Size (one agent) |
|---|---|---|
| 0 Spikes | Rust protocol crate via flutter_rust_bridge on both phones; mutual TLS from Dart with a pinned self-signed Ed25519 certificate; wake → visible → unlocked answer timing for a 60 s question; ActivityKit push update | 3–4 days |
| 1 Desktop | `phones` table, phone pairing with approval and words, `/c1` API, actions and receipts, the 60 s question window, `use_next` in core, desktop S24 UI, `hrm phones list/pair/revoke`, tests with a Rust fake phone | 2 weeks |
| 2 App over LAN / VPN | Flutter app with the Calibre theme: onboarding S1–S6, Home S7, Requests S8–S10, Sessions S11–S13, Accounts S14–S16, Computers S17, You S18–S21, states S22–S23, offline cache, app lock | 3–4 weeks |
| 3 Away and alerts | Hub phone invite and mailbox, the push relay, notification settings, private alerts, quiet hours | 1.5–2 weeks |
| 4 Widgets and game | The chosen widgets, the Live Activity and Dynamic Island, the Android widget and ongoing notification, Progress, badges, the recap image | 2–3 weeks |
| 5 Release | Signing, TestFlight and Play internal testing, store listings and privacy labels, the two end-to-end journeys on real phones | 1 week |

Phases 1 and 2 can overlap once the `/c1` contract is fixed: the app builds against a fake server answering from
sample data. Phase 3's relay and phase 4's native widgets are independent of each other.

## Work packages (wave 1: phases 0 and 1)

| Package | Owns (only these paths) | Branch |
|---|---|---|
| WP-M0 spikes | `spikes/mobile-*/**` | `mobile/spikes` |
| WP-M1 desktop core and protocol crate | `crates/core/src/{phones.rs,companion/**,recommend.rs}`, `crates/core/src/sync/peer/{mod.rs,listener.rs,pairing.rs}`, `crates/core/src/{hooks.rs,db.rs}` (phones parts), `crates/companion-proto/**`, root `Cargo.toml` (members) | `mobile/core` |
| WP-M2 desktop UI and CLI | `app/ui/computers*.js` (Pair a phone, Phones list), `app/src-tauri/src/computers.rs`, `crates/cli/src/**` (`hrm phones`), `e2e/` (phone tests) | `mobile/desktop-ui` |

Wave 2: WP-M4 the Flutter app (its own repository), WP-M5 hub mailbox (`crates/hub/**`, `crates/core/src/sync/hub.rs`),
WP-M6 push relay (`crates/push-relay/**`, `deploy/push-relay/**`), WP-M7 native widgets (the widget targets in the app's repository),
WP-M8 phone Reply and Stop, WP-M5b hub mailbox hardening.

**WP-M5b hub mailbox hardening** (`crates/core/src/companion/mailbox.rs`, `crates/companion-proto/src/mailbox.rs`)
makes the experimental mailbox fit to be turned on by default. Its inputs are the open findings of the sixth review
of WP-M5:

- **Lease takeover against a recorded outcome.** A drainer can dispatch an answer and stop before recording its
  decision; once its lease lapses, the next holder decides again, and with Control withdrawn meanwhile it refuses
  (403) before looking at the action's own receipt, and records that. The request was answered once, but the phone is
  told it was refused. The next holder must reconcile the slot with the durable action record before it decides, and
  the decision's write must check that its writer still holds the lease.
- **Fetch rotation per page.** With a listing resumed one page per pass, the rotating share moves on by the same step
  each pass, so on a page that comes back every few passes the same subset is picked each time: a valid answer among
  the rest is never fetched. Track fetch progress per resumed page, or rotate over the outstanding slots gathered
  across passes.
- **Handset pruning of resumed listings.** The phone lets go of handled slots below the first slot of a listing that
  reached the end; after a resumed listing that slot is only the oldest of the last part, so earlier receipts are
  read again (harmless today, but not intended).
- **Hub writes after a computer's deletion.** The hub's presence, rendezvous and chunk writes authenticate first and
  write after; one that authenticated just before its computer was deleted (or joined again under the same id) can
  bring a row back for a computer that is gone. Bind each write to the token it authenticated with, in the same
  statement, as the vault upload and the phone invite already are. (This came with develop, before the mailbox.)
- **Handset listing budget.** The phone's six-second listing share is checked only between calls, so one slow listing
  call can take the whole look and leave nothing for fetching; the look's ten seconds are not enforced around each
  awaited call either.
- **Unread snapshots after a grant is withdrawn.** Withdrawing Transcripts restricts every snapshot published after
  it, but one published earlier and not yet fetched stays on the hub (up to its week) and the phone can still read
  it with the same key. Withdrawing a grant must also drop the phone's unread down slots on the hub, or rotate the
  enrollment so earlier snapshots no longer open.
- **Phone-visible counts.** The overview's `needs_you` and the events socket's `needs.count` count every request in
  the phone's window, including ones this phone is told to open at the computer (no Transcripts). Count only what
  the phone can open, or label them as the computer's counts.

Leave warnings saved by earlier builds of this branch (a shared map under `hub:leave_owed`, then `{url, text}`) are
not read by the per-hub keys; no released version ever wrote them, so nothing migrates them.

**WP-M8 phone Reply and Stop** (owner decision of 17 Dec 2026: reuse the delivery `hrm tell` already has). Reply
no longer types into a terminal: it is a message the session's own hook or `codex queue` takes, so the inputs below
about typed bytes, queued input and local typing do not apply to it. Stop still is a keystroke, and the
check-to-write gap stays for it as a known residual: the state is checked when the action is claimed, and a turn
can end before Ctrl+C lands. That is why Stop is offered only for a state the hooks report, is refused on a state
the phone was not shown, and is never sent twice for one screen. What wave 1's five reviews taught, kept for a later
Stop that the tool itself acknowledges:

- **The check-to-write gap.** Bytes typed into a terminal cannot be checked against the tool's turn at the instant
  they are written: whatever is checked first, a prompt can open (or the turn end) before the bytes land, so a reply
  or a Ctrl+C can reach a different moment than the one the phone was shown.
- **Queue and cancel identity.** Every input needs an identity the relay checks: which Stop claimed which turn, which
  reply is queued, and which one a cancel or a later outcome refers to, so a stale claim never releases or ends a
  newer one and nothing is delivered twice.
- **Turn versioning.** The state version moves on every hook event; a reply or Stop needs the tool's own turn, which
  the hooks report only in part (no event follows an interrupt, a late hook from a stopped turn can arrive after it).
- **Local typing interleaves.** Text the person at the computer is typing, or text a reply left unsent before its
  Enter, mixes with remote input; a keystroke at the terminal settles nothing the desktop can see.
- **Recovery control on the desktop.** An input whose outcome is not known has to be settled by someone: the desktop
  needs a visible control to clear it, rather than a rule that waits for the next prompt.
- **Needs help from the tool.** A reliable remote reply or interrupt wants the harness itself to accept input with a
  turn id (or acknowledge one), rather than inferring the turn from terminal bytes and hook timing.

## Release criteria

- **Zero stale approvals** across: the terminal answering first, two phones at once, expiry during unlock, Wi-Fi to
  cellular, a receipt lost after an answer. (WP-M8 adds zero repeated terminal inputs: a receipt lost after a reply,
  two Stop taps.)
- **Known residual, accepted for wave 1: a phone's answer to a request the terminal already settled.** Claude Code
  2.1.332 acts only on the first decision for a tool call, in both directions; a later one is read and ignored (the
  real-Claude spike, `spikes/mobile-late-decision/README.md` on `mobile/spikes`, WP-M0). hrm learns of a terminal
  answer only from a later hook event, so in these windows the request still looks open and a phone's answer to it
  may be accepted:
  - after a terminal **Yes**, until the tool's `PostToolUse`: as long as the command runs;
  - after a terminal **No**, about 10–14 s, until Claude Code ends the waiting hook; no event comes at all, and then
    the hook is no longer live and answers are refused;
  - when the hook event that would close it cannot be saved (SQLite busy past the hook's 2 s timeout);
  - when a hook delayed before it records reopens a request a later event already superseded.

  In every case the late answer changes nothing in the session; only its receipt is wrong. The receipt says so: "Sent
  to the session. If the terminal answered first, nothing changed." The desktop app behaves the same way in 1.13.2.
  **Later work:** hrm owns the terminal of a session it launched, so it could read the prompt's state from the screen
  (the prompt gone means the terminal answered) and close the request at once as already handled; the spike suggests
  it and did not build it.
- A summaries-only phone receives no request or session content (no command, question, option, description, title or
  last line), on `/c1` and through the hub, so no credential typed into one reaches it; a phone with Control but not
  Transcripts answers nothing.
- A summaries-only phone gets 403 on transcripts, actions and every `/v1` route; two computers with the same account
  and session names stay apart.
- A revoked phone loses its connection, its hub token and its push handle within one minute while the computer is on.
- The two journeys pass on a real iPhone and a real Android phone: find a usable account from a stale Home; receive a
  permission request over cellular, unlock and approve it, and see the computer's receipt.
- Every screen meets the design's own checks: AA contrast in light and dark, 44 pt / 48 dp targets, AX5 text,
  Reduce Motion.
