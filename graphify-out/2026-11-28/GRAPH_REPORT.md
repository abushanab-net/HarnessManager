# Graph Report - HarnessManager  (2026-11-28)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 3287 nodes · 8368 edges · 185 communities (153 shown, 32 thin omitted)
- Extraction: 93% EXTRACTED · 7% INFERRED · 0% AMBIGUOUS · INFERRED: 558 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `d838c3e5`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- hub/src/lib.rs
- pages-b.js
- Ctx
- sessions.js
- computers.js
- accounts.js
- backup.rs
- Profile
- hub_tests.rs
- fakeharness/src/main.rs
- items.rs
- b-codex/app.js
- core.js
- mcp.js
- e2e.rs
- apps.rs
- parse.rs
- app.e2e.mjs
- src-tauri/src/main.rs
- pairing.rs
- with
- How Harness Manager works
- listener.rs
- Cmd
- router/src/lib.rs
- dark
- peer/tests.rs
- identity.rs
- Db
- journal.rs
- restore.rs
- Agy
- path
- claude.rs
- index.rs
- src/transcripts.rs
- tauri.conf.json
- client.rs
- sync/transcripts.rs
- SessionMeta
- router_e2e.rs
- service.rs
- a-claude/app.js
- db.rs
- convert.rs
- pages-a.js
- Runtime
- dash.rs
- codex.rs
- now_ms
- read_folder
- settings.js
- cli/src/main.rs
- caddy
- routing.js
- watch.rs
- AGENTS.md
- result
- Across computers: implementation plan
- CLAUDE.md
- copilot-instructions.md
- secrets.rs
- .running
- pricing.rs
- projects.rs
- b-codex/verify.mjs
- sessions
- Feature inventory, round 2: every page the round-1 inventory did not cover
- agy.rs
- Components (copy the exact class names)
- app/verify.mjs
- Lazy user: critique, round 2
- page.js
- ensure_router
- Round 2 · Phase 1 handoff
- Astra (Codex): critique, round 2
- Data-viz critic: critique, round 2
- Judge 2 (clarity): critique, round 2
- Judge 1, craft: critique, round 2
- WP-5 report: the direct connection, core
- app/modals.js
- jobs
- Designer C — Chrono-Runway (Time & Reset-First Architecture)
- with
- app/package.json
- splitBar
- S
- flows
- Design A (Claude) · score 7/10
- patchBoard
- Design A: "The board"
- c-opencode/views.js
- Designer C — Chrono-Runway (Time & Reset-First Architecture)
- app/views.js
- release.yml
- RouterCmd
- Kind
- Design committee, round 1: the brief for the designers
- Judge 2 (clarity): critique, round 1
- Designer B — one rebuttal, 7 November 2026
- c-opencode/modals.js
- WP-1 Pi and Oh My Pi, WP-2 DeepSeek provider: report
- WP-9a: the hub service and its deployment
- WP-9b report: the hub client, the ring key and the UI (phase 5)
- ComputersCmd
- render
- WP-8 report: backup, archive, restore and Welcome back (phase 4)
- e2e/package.json
- env
- SkillCmd
- Capacity ledger — Designer B
- a.js
- Phase 2: the direct connection (contract, 5 Nov 2026)
- Phase 4: backup, archive and a fresh computer (contract, 5 Nov 2026)
- WP-10: the index as the source, and a folder watcher
- WP-3 report: core journal, folder transport, ops and CLI
- build
- steps
- McpCmd
- Data-viz critic: critique, round 1
- Build: re-score, round 1
- Data-viz critic: re-score, round 1
- c-opencode/data.js
- Feature inventory: what the shell, the Overview, Accounts and Add account do today
- app/data.js
- c.js
- Phase 3: resume here (contract, 5 Nov 2026; runs in parallel with phase 2)
- include
- macos-signing-secrets.sh
- default.json
- bundle
- Astra (Codex): critique, round 1
- Judge 1, craft: critique, round 1
- Lazy user: critique, round 1
- Judge 2 (clarity): re-score, round 1
- Judge 1, craft: re-score, round 1
- Lazy user: re-score, round 1 (revised prototypes)
- Design A: rebuttal, round 1
- Designer C (`c-opencode`) — Round 1 Rebuttal
- References, for the designers to choose from
- page6.js
- HubCmd
- ProjectCmd
- PromptCmd
- Design committee, round 1: the brief for the critics
- Verification — Designer B / Capacity ledger
- Round 1 record
- Design committee, round 2: every page in the Chrono-Runway direction
- pages.js
- waitFor
- env
- ProviderCmd
- RouteCmd
- Design committee, round 2: the brief for the critics
- hrm-core
- ArchiveCmd
- IndexCmd
- RingCmd
- hub/src/main.rs
- fakeharness
- hrm-hub

## God Nodes (most connected - your core abstractions)
1. `Ctx` - 414 edges
2. `Profile` - 114 edges
3. `esc()` - 90 edges
4. `Cmd` - 55 edges
5. `now_ms()` - 55 edges
6. `Registry` - 54 edges
7. `SessionMeta` - 48 edges
8. `call()` - 46 edges
9. `Harness` - 44 edges
10. `Db` - 40 edges

## Surprising Connections (you probably didn't know these)
- `Design B (Codex) · score 8/10` --references--> `renderNow()`  [INFERRED]
  docs/design-committee-2026-11/round1/critiques/critique-build.md → app/ui/core.js
- `The spec, in order of authority` --references--> `toolIcon()`  [INFERRED]
  docs/design-committee-2026-11/implementation/brief.md → app/ui/lib.js
- `Every line touched in shared files (against `develop`)` --references--> `transportLine()`  [INFERRED]
  docs/plans/across-computers/reports/wp9b-hub-client.md → app/ui/computers.js
- `For the merge into develop` --references--> `live()`  [INFERRED]
  docs/plans/across-computers/reports/wp3-core.md → app/ui/computers.js
- `Design B (Codex) · buildability 9/10 (was 8)` --references--> `attention()`  [INFERRED]
  docs/design-committee-2026-11/round1/critiques/rescore-build.md → app/ui/home.js

## Import Cycles
- 1-file cycle: `crates/core/src/journal.rs -> crates/core/src/journal.rs`
- 2-file cycle: `app/ui/projects.js -> app/ui/sessions.js -> app/ui/projects.js`

## Communities (185 total, 32 thin omitted)

### Community 0 - "hub/src/lib.rs"
Cohesion: 0.09
Nodes (44): Addresses, checked_record(), chunk(), chunks(), Config, delete_device(), delete_transcript(), devices() (+36 more)

### Community 1 - "pages-b.js"
Cohesion: 0.07
Nodes (69): action(), appsPage(), B(), backupsPage(), choice(), clipboard(), closeDialog(), computersPage() (+61 more)

### Community 2 - "Ctx"
Cohesion: 0.10
Nodes (50): Ctx, configure(), carry(), chunk_list(), CtxOf, decrypt(), encrypt(), fetch_transcript() (+42 more)

### Community 3 - "sessions.js"
Cohesion: 0.07
Nodes (61): sessionLine(), ago(), cdot(), cdots(), computers(), computersStatus(), drawChip(), heardOn() (+53 more)

### Community 4 - "computers.js"
Cohesion: 0.11
Nodes (57): addDialog(), newInProject(), removeAccount(), stackedChart(), startable(), startDialog(), startLogin(), supports() (+49 more)

### Community 5 - "accounts.js"
Cohesion: 0.08
Nodes (59): accountRow(), accountViews(), acctView(), add, agoText(), arc(), au, eligible() (+51 more)

### Community 6 - "backup.rs"
Cohesion: 0.06
Nodes (59): another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup, checked(), clean_label(), copy_to_folder(), create(), create_with() (+51 more)

### Community 7 - "Profile"
Cohesion: 0.07
Nodes (10): Harness, ItemPaths, import_args(), model_name(), OpenCode, Kind, ApiKey, Routed (+2 more)

### Community 8 - "hub_tests.rs"
Cohesion: 0.13
Nodes (40): a_chunk_the_hub_dropped_is_not_sent_again(), a_round_with_nothing_new_writes_nothing_so_the_computers_do_not_keep_each_other_going(), a_second_computer_with_the_admin_token_does_not_make_a_ring_of_its_own(), a_tampered_chunk_on_the_hub_is_skipped(), an_event_from_the_hub_runs_a_round_on_the_other_computer(), chunk(), chunks(), Computer (+32 more)

### Community 9 - "fakeharness/src/main.rs"
Cohesion: 0.13
Nodes (20): error(), init(), log_panics(), MAX, rank(), round(), SINK, write() (+12 more)

### Community 10 - "items.rs"
Cohesion: 0.06
Nodes (69): Settings, by_id(), of(), default_ps_registry(), detect_main_profiles(), first_run(), import_powershell(), ImportReport (+61 more)

### Community 11 - "b-codex/app.js"
Cohesion: 0.09
Nodes (48): Across the three, Astra (Codex): re-score, round 1, Design B (Codex) — score 8/10, previously 7, Design C (OpenCode) — score 6/10, previously 4, accountAction(), accounts(), addDialog(), bar() (+40 more)

### Community 12 - "core.js"
Cohesion: 0.06
Nodes (42): drawTray(), find, redrawSoon(), CLI, EX, actions, applyTheme(), bar() (+34 more)

### Community 13 - "mcp.js"
Cohesion: 0.10
Nodes (43): action(), patch(), setNavCounts(), shownTools(), ic, toolIcon(), badge(), dlgError() (+35 more)

### Community 14 - "e2e.rs"
Cohesion: 0.12
Nodes (35): a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), adding_an_antigravity_account_keeps_the_main_login(), an_interrupted_usage_import_loses_nothing(), antigravity_profiles_swap_the_single_login(), api_key_profile_keeps_the_key_out_of_argv_and_files(), claude_session(), claude_subscription_profile_login_identity_quota_and_launch() (+27 more)

### Community 15 - "apps.rs"
Cohesion: 0.05
Nodes (61): fatal(), AGY, AppInfo, check(), CLAUDE, CODEX, Copy, each_kind_uninstalls_with_what_installed_it() (+53 more)

### Community 16 - "parse.rs"
Cohesion: 0.15
Nodes (14): each_file_parallel(), each_file_parallel_sig(), for_new_lines(), for_new_lines_sig(), for_new_lines_with(), line_ts(), NewCursor, parse_now() (+6 more)

### Community 17 - "app.e2e.mjs"
Cohesion: 0.05
Nodes (32): ./accounts.js, app, appLog, bin, codeload, codeloadHits, data, env (+24 more)

### Community 18 - "src-tauri/src/main.rs"
Cohesion: 0.12
Nodes (26): AppState, cached(), call(), compute_page(), dispatch(), import_mcp_now(), limits_popup(), main() (+18 more)

### Community 19 - "pairing.rs"
Cohesion: 0.07
Nodes (24): Found, FOUND, lookup(), Mdns, note(), pairing_host(), TY, b64() (+16 more)

### Community 20 - "with"
Cohesion: 0.05
Nodes (41): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_PROFILE_DEV_DEBUG, CARGO_TERM_COLOR, jobs (+33 more)

### Community 21 - "How Harness Manager works"
Cohesion: 0.05
Nodes (36): A VPS in ten lines, Build the image yourself, The hub, What runs, Apps, backups and the diagnostic log, CI and releases, Diagram sources, How Harness Manager works (+28 more)

### Community 22 - "listener.rs"
Cohesion: 0.11
Nodes (11): blocking(), chunk(), chunks(), hello(), hello_of(), Listener, Paired, presence() (+3 more)

### Community 23 - "Cmd"
Cohesion: 0.05
Nodes (43): Cmd, Add, Archive, Backup, Computers, Harnesses, Hub, Import (+35 more)

### Community 24 - "router/src/lib.rs"
Cohesion: 0.10
Nodes (23): Json, Provider, provider_presets(), AppState, async_stream_like(), authorized(), Breaker, candidates() (+15 more)

### Community 25 - "dark"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 26 - "peer/tests.rs"
Cohesion: 0.23
Nodes (24): publish(), status(), pull_all(), load(), manifest(), put_chunk(), a_connection_from_an_unpaired_certificate_is_refused(), a_stranger_gets_nothing_to_try_codes_on_and_the_real_join_still_works() (+16 more)

### Community 27 - "identity.rs"
Cohesion: 0.08
Nodes (24): b64(), chunk_message(), Identity, make_cert(), PKCS8_PREFIX, pubkey(), record_ok(), unb64() (+16 more)

### Community 29 - "journal.rs"
Cohesion: 0.13
Nodes (37): a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_limit_reading_goes_round_the_computers_once(), a_merged_session_and_its_tombstone(), a_name_with_a_path_in_it_is_no_computers_id(), a_reading_stored_before_its_login_was_known_gets_it_on_every_computer(), an_account_read_later_on_another_computer_shows_that_reading(), an_idle_accounts_old_reading_is_stored_once_while_the_others_move_on() (+29 more)

### Community 30 - "restore.rs"
Cohesion: 0.18
Nodes (23): upsert_usage(), readings_copied_many_times_are_kept_once_at_the_next_start(), UsageRow, a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive(), adopt_needs_the_signing_key_of_that_computer(), adopt_takes_the_id_and_a_new_incarnation_and_is_refused_for_a_live_peers_id() (+15 more)

### Community 31 - "Agy"
Cohesion: 0.15
Nodes (7): Agy, live_target(), snapshot_target(), summaries(), read(), wide(), write()

### Community 32 - "path"
Cohesion: 0.07
Nodes (17): all(), base_env(), OMP, entry_ts(), header(), PI, PiLike, session_dir_name() (+9 more)

### Community 33 - "claude.rs"
Cohesion: 0.08
Nodes (11): Claude, clean_prompt(), CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS, i64_at() (+3 more)

### Community 34 - "index.rs"
Cohesion: 0.15
Nodes (28): a_changed_file_is_re_read_by_paths_and_nothing_else_moves(), a_removed_file_drops_its_row_and_swapped_fixtures_converge(), claude_file(), computer(), ids(), local_key(), mark_open(), ONE (+20 more)

### Community 35 - "src/transcripts.rs"
Cohesion: 0.20
Nodes (23): project_dir_name(), info(), transcript_from_peers(), a_transcript_over_the_cap_is_skipped_and_the_folder_is_pruned_at_the_cap_with_tombstones(), add_profile(), claude_session(), computer(), count() (+15 more)

### Community 36 - "tauri.conf.json"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 37 - "client.rs"
Cohesion: 0.11
Nodes (8): fresh(), Peer, address_of(), candidates(), Client, Pinned, reach(), pem_to_der()

### Community 38 - "sync/transcripts.rs"
Cohesion: 0.18
Nodes (10): carry(), carry_to(), carry_with_cap(), own_zst(), Source, source(), tombstone(), CAP_BYTES (+2 more)

### Community 39 - "SessionMeta"
Cohesion: 0.19
Nodes (18): transcript(), parse_session(), parse_rollout(), patch_change(), content_text(), diff_counts(), summarize_input(), summarize_output() (+10 more)

### Community 40 - "router_e2e.rs"
Cohesion: 0.19
Nodes (15): a_daily_cap_stops_a_routed_account_for_the_day(), a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend(), anth(), bad(), body(), fail(), Hits, oai() (+7 more)

### Community 41 - "service.rs"
Cohesion: 0.10
Nodes (43): live(), device_names(), open_elsewhere(), peers(), activity(), Breakdown, breakdown(), breakdown_of() (+35 more)

### Community 42 - "a-claude/app.js"
Cohesion: 0.16
Nodes (21): accountsPage(), addDialog(), boot(), closeAll(), detail(), firstRun(), go(), group() (+13 more)

### Community 43 - "db.rs"
Cohesion: 0.13
Nodes (15): COLS, INDEX_SCHEMA, INDEX_TRIGGERS, prefix_end(), promote_columns(), quota_claim(), QUOTA_KEEP_MS, quota_known() (+7 more)

### Community 44 - "convert.rs"
Cohesion: 0.23
Nodes (16): an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), deepseek_cache_hits_are_reported_apart_from_fresh_input(), interleaved_parallel_tool_calls_stay_apart(), openai_to_anthropic(), reasoning_becomes_a_thinking_block(), reasoning_of(), request_maps_system_tools_and_results() (+8 more)

### Community 45 - "pages-a.js"
Cohesion: 0.18
Nodes (23): act(), addTag(), appendLive(), exportMarkdown(), filterSessions(), finishRename(), groupKey(), groupName() (+15 more)

### Community 46 - "Runtime"
Cohesion: 0.23
Nodes (5): forget(), OnEvent, peer_id(), Runtime, set_peer()

### Community 47 - "dash.rs"
Cohesion: 0.16
Nodes (18): a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, BUCKETS, caps(), dashboard(), fleet(), forecast() (+10 more)

### Community 48 - "codex.rs"
Cohesion: 0.16
Nodes (9): base64_url_decode(), exit_code(), id_claims(), parse_rate_limits(), real_prompt(), window_label(), Quota, QuotaTier (+1 more)

### Community 49 - "now_ms"
Cohesion: 0.09
Nodes (28): archivable(), archive_now(), archive_one(), claude_session(), daily(), is_archived(), profile(), REFUSAL (+20 more)

### Community 50 - "read_folder"
Cohesion: 0.36
Nodes (7): session_key(), counts(), History, lines(), read(), read_folder(), read_zip()

### Community 51 - "settings.js"
Cohesion: 0.19
Nodes (19): winTrack(), colorIdx(), syncChoices(), dur(), ago(), backupsSection(), btn(), chips() (+11 more)

### Community 52 - "cli/src/main.rs"
Cohesion: 0.18
Nodes (15): Cli, fmt_reset(), fmt_tokens(), fresh_index(), login(), main(), mcp(), parse_pairs() (+7 more)

### Community 53 - "caddy"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 54 - "routing.js"
Cohesion: 0.10
Nodes (13): mutate(), view(), warmPage(), empty(), pill(), PRESETS, setTerminal(), Done means (+5 more)

### Community 55 - "watch.rs"
Cohesion: 0.13
Nodes (8): CtxOf, dirs_of(), OnRefresh, RECHECK, run(), SETTLE, SETTLE_MOST, start()

### Community 57 - "result"
Cohesion: 0.11
Nodes (20): mirror(), presence_tick(), device_record(), mine(), others(), presence(), read_manifest(), root() (+12 more)

### Community 58 - "Across computers: implementation plan"
Cohesion: 0.11
Nodes (18): Across computers: implementation plan, Contract: a new harness (WP-1), Contract: ops (Tauri `call(op, args)`) and CLI, Contract: settings (per computer, `settings.json`), Contract: the database (WP-3 migrates; WP-4 and WP-1 read through ops only), Contract: the folder layout (transport "folder"), Decisions, Definition of done (+10 more)

### Community 61 - "secrets.rs"
Cohesion: 0.07
Nodes (9): Codex, delete_prefix(), dpapi_unprotect_hex(), get_key(), key_target(), prefix(), provider_target(), set_key() (+1 more)

### Community 63 - ".running"
Cohesion: 0.19
Nodes (11): first_line(), RunningConsole, alive(), by_name(), cwd_of(), env_of(), kill(), names_now() (+3 more)

### Community 64 - "pricing.rs"
Cohesion: 0.26
Nodes (12): spent_today(), builtin(), DAY_MS, deepseek_list_prices_are_built_in_and_beat_the_catalog(), fetch(), find(), finds_prices_across_name_forms(), load() (+4 more)

### Community 65 - "projects.rs"
Cohesion: 0.23
Nodes (12): a_submodule_url_is_not_the_remote(), aliases_merge_and_rename(), git_dir(), git_root(), no_folder_has_no_repository(), normalize_remote(), origin_url(), ports_and_at_signs_in_paths_do_not_split_a_repository() (+4 more)

### Community 66 - "b-codex/verify.mjs"
Cohesion: 0.14
Nodes (7): theme(), dir, temporary, {chromium}, errors, here, require

### Community 67 - "sessions"
Cohesion: 0.18
Nodes (14): account(), render(), sessions(), settings(), Page registry and extension contract, Decisions where the contract was silent, and deviations, Every line touched in shared files, For the merge (+6 more)

### Community 68 - "Feature inventory, round 2: every page the round-1 inventory did not cover"
Cohesion: 0.12
Nodes (15): Account detail (`#account?name=&tab=`, `app/ui/accounts.js`), API keys & routing (`#routing`, `app/ui/views.js`), Apps (`#apps`, `app/ui/apps.js`), Ctrl K search (the top-bar field, `app/ui/app.js` and each list page), Feature inventory, round 2: every page the round-1 inventory did not cover, MCP servers (`#mcp` and `#mcp-edit`, `app/ui/mcp.js`), Notices and toasts (`app/ui/core.js`), Projects (`#projects`, `app/ui/views.js`) (+7 more)

### Community 69 - "agy.rs"
Cohesion: 0.20
Nodes (9): ACTIVE_KEY, has_uuid(), looks_like_id(), looks_nested(), parse_usage(), proto_strings(), read_steps(), UNOWNED (+1 more)

### Community 70 - "Components (copy the exact class names)"
Cohesion: 0.13
Nodes (15): Cards and the dispatch deck, Chips, badges and tabs, Chrono-Runway design language · round 2, Colour and depth tokens, Components (copy the exact class names), Dialogs, forms, empty states and notices, Lists and tables, Page head and actions (+7 more)

### Community 71 - "app/verify.mjs"
Cohesion: 0.13
Nodes (9): captures, checks, {chromium}, errors, here, require, scenarios, shots (+1 more)

### Community 72 - "Lazy user: critique, round 2"
Cohesion: 0.13
Nodes (14): Across the app, API keys & routing · 7/10 (Designer B), Apps · 8/10 (Designer B), CLI reference · 8/10 (Designer B), First run (Overview, Sessions, MCP servers in the "First Run" state), Lazy user: critique, round 2, MCP servers · 8/10 (Designer B), Projects · 7/10 (Designer A) (+6 more)

### Community 73 - "page.js"
Cohesion: 0.17
Nodes (8): body(), chain(), dots(), limitArcs(), mount(), scene(), selectable(), shell()

### Community 74 - "ensure_router"
Cohesion: 0.32
Nodes (7): hrm_exe(), ensure_router(), health(), router_answer(), router_is_ours(), router_running(), without_inherited_std()

### Community 75 - "Round 2 · Phase 1 handoff"
Cohesion: 0.15
Nodes (10): Open defects repaired, Registry and system handoff, Round 2 · Phase 1 handoff, Verification, What remains and assumptions, 1. Reset Horizon Instrument & Data Visualization (`critique-dataviz`, `critique-judge-craft`, `critique-judge-clarity`, `critique-build`, `critique-astra`), 2. Craft, Hierarchy, Typography & Contrast (`critique-judge-craft`, `critique-judge-clarity`), 3. Data Truth, Derived Summaries & Prototype Leaks (`critique-build`, `critique-astra`, `critique-judge-clarity`, `critique-lazy-user`) (+2 more)

### Community 76 - "Astra (Codex): critique, round 2"
Cohesion: 0.14
Nodes (13): Across the app, API keys & routing — 6/10, Apps — 7/10, Astra (Codex): critique, round 2, CLI reference — 8/10, MCP servers — 8/10, Projects — 7/10, Session — 7/10 (+5 more)

### Community 77 - "Data-viz critic: critique, round 2"
Cohesion: 0.14
Nodes (13): Across the app, API keys & routing · 7/10 (Designer B), Apps · 8/10 (Designer B), CLI reference · 9/10 (Designer B), Data-viz critic: critique, round 2, MCP servers · 8/10 (Designer B), Projects · 7/10 (Designer A), Session · 8/10 (Designer A) (+5 more)

### Community 78 - "Judge 2 (clarity): critique, round 2"
Cohesion: 0.14
Nodes (13): Across the app, API keys & routing · 8/10 (Designer B), Apps · 8/10 (Designer B), CLI reference · 9/10 (Designer B), Judge 2 (clarity): critique, round 2, MCP servers · 9/10 (Designer B), Projects · 8/10 (Designer A), Session · 8/10 (Designer A) (+5 more)

### Community 79 - "Judge 1, craft: critique, round 2"
Cohesion: 0.14
Nodes (13): Across the app, API keys & routing · 7/10 (Designer B), Apps · 8/10 (Designer B), CLI reference · 7/10 (Designer B), Judge 1, craft: critique, round 2, MCP servers · 8/10 (Designer B), Projects · 8/10 (Designer A), Session · 9/10 (Designer A) (+5 more)

### Community 80 - "WP-5 report: the direct connection, core"
Cohesion: 0.14
Nodes (13): CLI reference (`#cli`, `app/ui/views.js`), CLI output of a pairing (two processes, two temp data folders, `HRM_CRED_PREFIX=HRMTEST-smoke-…`), Crates added (all build together with the workspace's axum 0.8 / tokio / reqwest-rustls, which use aws-lc-rs), Decisions where the contract was silent, For the merge into develop, Skipped, Test results (verbatim, final run on the committed code), The JSON shapes (+5 more)

### Community 81 - "app/modals.js"
Cohesion: 0.31
Nodes (11): buildElementSelector(), computeAddCliCmd(), getActiveAccounts(), navigate(), nodeKey(), onSearch(), patchNode(), renderApp() (+3 more)

### Community 82 - "jobs"
Cohesion: 0.15
Nodes (13): outputs, runs-on, steps, runs-on, timeout-minutes, jobs, draft, hub (+5 more)

### Community 83 - "Designer C — Chrono-Runway (Time & Reset-First Architecture)"
Cohesion: 0.17
Nodes (11): Angle in one line, Designer C — Chrono-Runway (Time & Reset-First Architecture), Hero & Why, Items Marked "Proposed" (Rule 4), Motion, Depth & Redraw Resilience, Reasonable Assumptions Made, Typography, Fonts & Palette, Visual References Chosen (+3 more)

### Community 84 - "with"
Cohesion: 0.17
Nodes (12): with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson, node-version (+4 more)

### Community 85 - "app/package.json"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 86 - "splitBar"
Cohesion: 0.22
Nodes (10): splitBar(), diffHtml(), Files changed across the three stages (git status), Observed on real data, not a design matter, Risks, Stage 3 report: the approved design in app/ui, The app on the owner's data against the reference, The critics' fixes still open (+2 more)

### Community 87 - "S"
Cohesion: 0.29
Nodes (10): S, end(), key(), remember(), resetGuides(), seen(), show(), startTour() (+2 more)

### Community 89 - "flows"
Cohesion: 0.25
Nodes (8): Flow, FLOWS, flows(), login_cancel(), login_poll(), login_start(), login_submit(), LoginStatus

### Community 91 - "Design A (Claude) · score 7/10"
Cohesion: 0.25
Nodes (10): Across the three, Build: critique, round 1, Cost table, Design A (Claude) · score 7/10, Design B (Codex) · score 8/10, Design C (OpenCode) · score 5/10, ladHTML(), patchLad() (+2 more)

### Community 92 - "patchBoard"
Cohesion: 0.24
Nodes (11): Design A (Claude) — score 7/10, previously 6, Design A (Claude) · buildability 8/10 (was 7), cardHTML(), follow(), fresh(), patchBoard(), patchCard(), patchDrawer() (+3 more)

### Community 93 - "Design A: "The board""
Cohesion: 0.18
Nodes (10): Changed after the round-1 critiques (see rebuttal.md for the line-by-line answer), Design A: "The board", Fonts and assets, Honesty of numbers, Motion and depth, and what each means, Proposed (not in the app today), Prototype chrome, References chosen (+2 more)

### Community 94 - "c-opencode/views.js"
Cohesion: 0.35
Nodes (10): linearPct(), renderAccountsPage(), renderCapacityColumn(), renderDotMatrix(), renderFirstRunOrEmpty(), renderLinearAxisTicks(), renderLinearRunwayTrack(), renderOverview() (+2 more)

### Community 95 - "Designer C — Chrono-Runway (Time & Reset-First Architecture)"
Cohesion: 0.18
Nodes (11): Angle in one line, Designer C — Chrono-Runway (Time & Reset-First Architecture), Hero & Why, Items Marked "Proposed" (Rule 4), Motion, Depth & Redraw Resilience, Reasonable Assumptions Made, Typography, Fonts & Palette, Visual References Chosen (+3 more)

### Community 96 - "app/views.js"
Cohesion: 0.33
Nodes (9): renderAccountsPage(), renderCapacityColumn(), renderDotMatrix(), renderFirstRunOrEmpty(), renderLinearAxisTicks(), renderLinearRunwayTrack(), renderOverview(), renderRingSvg() (+1 more)

### Community 97 - "release.yml"
Cohesion: 0.18
Nodes (10): concurrency, cancel-in-progress, group, name, on, push, permissions, contents (+2 more)

### Community 98 - "RouterCmd"
Cohesion: 0.25
Nodes (7): RouterCmd, Log, Models, Serve, Status, Stop, run()

### Community 99 - "Kind"
Cohesion: 0.36
Nodes (5): add_profile(), AddRequest, list_views(), profile_view(), ProfileView

### Community 100 - "Design committee, round 1: the brief for the designers"
Cohesion: 0.20
Nodes (9): Assets you must use, Deliverable: a clickable prototype that opens from disk, Design committee, round 1: the brief for the designers, Files to read before you start, Rules that are not up for debate, The product, in one paragraph, What the critics will score (so you know the target), What the owner said (verbatim where it matters) (+1 more)

### Community 101 - "Judge 2 (clarity): critique, round 1"
Cohesion: 0.20
Nodes (9): Across the three, Design A (Claude), Design A (Claude) · score 8/10, Design B (Codex), Design B (Codex) · score 7/10, Design C (OpenCode), Design C (OpenCode) · score 6/10, Inventory check (+1 more)

### Community 102 - "Designer B — one rebuttal, 7 November 2026"
Cohesion: 0.20
Nodes (9): Across the three, Astra, Build, Clarity, including B's inventory check, Craft, Data visualisation, Designer B — one rebuttal, 7 November 2026, Lazy user (+1 more)

### Community 103 - "c-opencode/modals.js"
Cohesion: 0.38
Nodes (8): buildElementSelector(), computeAddCliCmd(), getActiveAccounts(), onSearch(), renderApp(), renderModal(), renderTrayPopup(), updateField()

### Community 104 - "WP-1 Pi and Oh My Pi, WP-2 DeepSeek provider: report"
Cohesion: 0.20
Nodes (9): Decisions where the docs were silent (with the source), For the merge, Skipped, and why, Test results (verbatim), UI files touched (every line), What was built, by file, WP-1 Pi and Oh My Pi, WP-1 Pi and Oh My Pi, WP-2 DeepSeek provider: report (+1 more)

### Community 105 - "WP-9a: the hub service and its deployment"
Cohesion: 0.20
Nodes (9): Crates added, Decisions where the contract was silent, Request and answer shapes, Tests, The image, The library, What the merge must know, What was built, by file (+1 more)

### Community 106 - "WP-9b report: the hub client, the ring key and the UI (phase 5)"
Cohesion: 0.20
Nodes (9): CLI smoke against the real `hrm-hub.exe` (two temp data folders, `HRM_CRED_PREFIX=HRMTEST-smoke-…`), Crates added, Decisions where the contract was silent, Every line touched in shared files (against `develop`), For the merge, Gated on the hub crate, Tests (verbatim), The op shapes (+1 more)

### Community 107 - "ComputersCmd"
Cohesion: 0.22
Nodes (9): ComputersCmd, Forget, Join, Now, Pair, Peers, Serve, Set (+1 more)

### Community 109 - "render"
Cohesion: 0.39
Nodes (7): chain(), dots(), graph(), render(), rings(), sky(), yearClock()

### Community 110 - "WP-8 report: backup, archive, restore and Welcome back (phase 4)"
Cohesion: 0.22
Nodes (8): Decisions where the contract was silent, and deviations, Every line touched in shared files, For the merge, Skipped, Tests (verbatim), The op shapes, What was built, by file, WP-8 report: backup, archive, restore and Welcome back (phase 4)

### Community 111 - "e2e/package.json"
Cohesion: 0.25
Nodes (8): devDependencies, playwright-core@^1.64.1, name, private, scripts, test, type, playwright-core

### Community 112 - "env"
Cohesion: 0.22
Nodes (9): AID, APW, CERT, CERT_PW, GITHUB_TOKEN, IDENTITY, TAURI_SIGNING_PRIVATE_KEY, TEAM (+1 more)

### Community 113 - "SkillCmd"
Cohesion: 0.25
Nodes (8): SkillCmd, Check, Disable, Enable, Import, Install, List, Remove

### Community 114 - "Capacity ledger — Designer B"
Cohesion: 0.25
Nodes (7): Assumptions, proposals and limits, Capacity ledger — Designer B, Direction and references, Five deliberate changes, Inventory destination (capabilities preserved), Motion and accessibility, Verification

### Community 115 - "a.js"
Cohesion: 0.46
Nodes (7): callout(), heat(), kpis(), limits(), plot(), render(), schematic()

### Community 116 - "Phase 2: the direct connection (contract, 5 Nov 2026)"
Cohesion: 0.25
Nodes (8): Definition of done, Identity and storage, Listener (mutual TLS, only paired certificates), on `listen_port`, Ops and CLI (added to the phase 1 ones), Pairing, Phase 2: the direct connection (contract, 5 Nov 2026), Pulling, presence, discovery, Tests

### Community 117 - "Phase 4: backup, archive and a fresh computer (contract, 5 Nov 2026)"
Cohesion: 0.25
Nodes (8): Ops, CLI, UI, Phase 4: backup, archive and a fresh computer (contract, 5 Nov 2026), Restore is a merge, Settings (per computer), Tests, The archive, The backup grows, Welcome back

### Community 118 - "WP-10: the index as the source, and a folder watcher"
Cohesion: 0.25
Nodes (7): Decisions where the contract was silent, Merge notes, Skipped, Tests, Timings (`cargo run -p hrm-core --example timing`, dev build, on a copy of this computer's data), What was built, by file, WP-10: the index as the source, and a folder watcher

### Community 119 - "WP-3 report: core journal, folder transport, ops and CLI"
Cohesion: 0.25
Nodes (7): Decisions where the plan was silent, For the merge into develop, Skipped, Test results (verbatim, final run on the committed code), The JSON shapes the ops return, What was built, by file, WP-3 report: core journal, folder transport, ops and CLI

### Community 120 - "build"
Cohesion: 0.25
Nodes (8): continue-on-error, needs, runs-on, strategy, timeout-minutes, build, fail-fast, matrix

### Community 121 - "steps"
Cohesion: 0.39
Nodes (8): steps, steps, steps, if, name, run, shell, uses

### Community 122 - "McpCmd"
Cohesion: 0.29
Nodes (7): McpCmd, Add, Disable, Enable, Import, List, Remove

### Community 123 - "Data-viz critic: critique, round 1"
Cohesion: 0.29
Nodes (6): Across the three, Data-viz critic: critique, round 1, Design A (Claude) · score 6/10, Design B (Codex) · score 7/10, Design C (OpenCode) · score 5/10, Instrument table

### Community 124 - "Build: re-score, round 1"
Cohesion: 0.29
Nodes (6): Across the three, Build: re-score, round 1, Cost table, Design B (Codex) · buildability 9/10 (was 8), Design C (OpenCode) · buildability 7/10 (was 5), labelLayer()

### Community 125 - "Data-viz critic: re-score, round 1"
Cohesion: 0.29
Nodes (6): Across the three (updated), Data-viz critic: re-score, round 1, Design A (Claude) · score 8/10 (was 6), Design B (Codex) · score 9/10 (was 7), Design C (OpenCode) · score 6/10 (was 5), Instrument table: rows that changed

### Community 126 - "c-opencode/data.js"
Cohesion: 0.38
Nodes (3): deriveMetrics(), fmtAbsoluteReset(), fmtDuration()

### Community 127 - "Feature inventory: what the shell, the Overview, Accounts and Add account do today"
Cohesion: 0.29
Nodes (6): Accounts, Add account, Feature inventory: what the shell, the Overview, Accounts and Add account do today, The Overview, The shell (always on screen), Which limit windows exist, per tool (mock data must follow this)

### Community 128 - "app/data.js"
Cohesion: 0.38
Nodes (3): deriveMetrics(), fmtAbsoluteReset(), fmtDuration()

### Community 129 - "c.js"
Cohesion: 0.52
Nodes (6): flow(), heat(), lanes(), render(), runway(), small()

### Community 130 - "Phase 3: resume here (contract, 5 Nov 2026; runs in parallel with phase 2)"
Cohesion: 0.29
Nodes (7): Definition of done, Materializing and resuming, Ops and CLI, Phase 3: resume here (contract, 5 Nov 2026; runs in parallel with phase 2), Tests, Transcripts in the folder, UI

### Community 131 - "include"
Cohesion: 0.29
Nodes (7): bundles, experimental, ext, os, runner, target, include

### Community 132 - "macos-signing-secrets.sh"
Cohesion: 0.43
Nodes (5): MSYS2_ARG_CONV_EXCL, need_gh(), read_cert(), set_secrets(), macos-signing-secrets.sh script

### Community 133 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 134 - "bundle"
Cohesion: 0.33
Nodes (5): bundle, externalBin, macOS, signingIdentity, $schema

### Community 135 - "Astra (Codex): critique, round 1"
Cohesion: 0.33
Nodes (5): Across the three, Astra (Codex): critique, round 1, Design A (Claude) — score 6/10, Design B (Codex) — score 7/10, Design C (OpenCode) — score 4/10

### Community 136 - "Judge 1, craft: critique, round 1"
Cohesion: 0.33
Nodes (5): Across the three, Design A (Claude) · score 8/10, Design B (Codex) · score 7/10, Design C (OpenCode) · score 5/10, Judge 1, craft: critique, round 1

### Community 137 - "Lazy user: critique, round 1"
Cohesion: 0.33
Nodes (5): Across the three, Design A (Claude) · score 9/10, Design B (Codex) · score 7/10, Design C (OpenCode) · score 6/10, Lazy user: critique, round 1

### Community 138 - "Judge 2 (clarity): re-score, round 1"
Cohesion: 0.33
Nodes (5): Across the three (updated), Design A (Claude) · score 9/10 (was 8), Design B (Codex) · score 9/10 (was 7), Design C (OpenCode) · score 7/10 (was 6), Judge 2 (clarity): re-score, round 1

### Community 139 - "Judge 1, craft: re-score, round 1"
Cohesion: 0.33
Nodes (5): Across the three, Design A (Claude) · score 9/10 (was 8), Design B (Codex) · score 8/10 (was 7), Design C (OpenCode) · score 7/10 (was 5), Judge 1, craft: re-score, round 1

### Community 140 - "Lazy user: re-score, round 1 (revised prototypes)"
Cohesion: 0.33
Nodes (5): Across the three (updated), Design A (Claude) · 9/10 (was 9), Design B (Codex) · 9/10 (was 7), Design C (OpenCode) · 7/10 (was 6), Lazy user: re-score, round 1 (revised prototypes)

### Community 141 - "Design A: rebuttal, round 1"
Cohesion: 0.33
Nodes (5): Build, Clarity, completeness and the lazy user, Craft, Design A: rebuttal, round 1, Still open for the next round (not cheap, or a design decision)

### Community 142 - "Designer C (`c-opencode`) — Round 1 Rebuttal"
Cohesion: 0.33
Nodes (5): 1. Reset Horizon Instrument & Data Visualization (`critique-dataviz`, `critique-judge-craft`, `critique-judge-clarity`, `critique-build`, `critique-astra`), 2. Craft, Hierarchy, Typography & Contrast (`critique-judge-craft`, `critique-judge-clarity`), 3. Data Truth, Derived Summaries & Prototype Leaks (`critique-build`, `critique-astra`, `critique-judge-clarity`, `critique-lazy-user`), 4. Interaction, Keyboard Focus, Redraw & Completeness (`critique-build`, `critique-judge-clarity`, `critique-astra`, `critique-lazy-user`), Designer C (`c-opencode`) — Round 1 Rebuttal

### Community 143 - "References, for the designers to choose from"
Cohesion: 0.33
Nodes (5): Calm, product-grade dashboards, Depth, 3D and WebGL, Live, mission-control, instrument panels, References, for the designers to choose from, What the owner already liked in the app (keep the idea, redraw freely)

### Community 144 - "page6.js"
Cohesion: 0.47
Nodes (3): dots(), measure(), rds()

### Community 146 - "HubCmd"
Cohesion: 0.40
Nodes (5): HubCmd, Invite, Join, Leave, Status

### Community 147 - "ProjectCmd"
Cohesion: 0.40
Nodes (5): ProjectCmd, List, Merge, Rename, Reset

### Community 148 - "PromptCmd"
Cohesion: 0.40
Nodes (5): PromptCmd, Add, Enable, List, Show

### Community 149 - "Design committee, round 1: the brief for the critics"
Cohesion: 0.40
Nodes (4): Design committee, round 1: the brief for the critics, Read first, Your lens, Your output

### Community 150 - "Verification — Designer B / Capacity ledger"
Cohesion: 0.40
Nodes (4): Automated assertions passed, Review boundaries, Screenshots reviewed, Verification — Designer B / Capacity ledger

### Community 151 - "Round 1 record"
Cohesion: 0.40
Nodes (4): Log, Owner decisions carried into this round (from round 0), Round 1 record, Seats and how they run

### Community 152 - "Design committee, round 2: every page in the Chrono-Runway direction"
Cohesion: 0.40
Nodes (4): Design committee, round 2: every page in the Chrono-Runway direction, Phases, Rules that still hold, The decision

### Community 155 - "waitFor"
Cohesion: 0.40
Nodes (5): Tests, Seeds changed in the e2e, hasText(), text(), waitFor()

### Community 156 - "env"
Cohesion: 0.40
Nodes (5): env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, GH_TOKEN

### Community 157 - "ProviderCmd"
Cohesion: 0.50
Nodes (4): ProviderCmd, Add, List, Remove

### Community 158 - "RouteCmd"
Cohesion: 0.50
Nodes (4): RouteCmd, Add, List, Remove

### Community 161 - "Design committee, round 2: the brief for the critics"
Cohesion: 0.50
Nodes (3): Design committee, round 2: the brief for the critics, Read first, Your output

### Community 163 - "hrm-core"
Cohesion: 0.67
Nodes (4): hrm, hrm-app, hrm-core, hrm-router

### Community 164 - "ArchiveCmd"
Cohesion: 0.67
Nodes (3): ArchiveCmd, Now, Status

### Community 165 - "IndexCmd"
Cohesion: 0.67
Nodes (3): IndexCmd, Refresh, Status

### Community 167 - "RingCmd"
Cohesion: 0.67
Nodes (3): RingCmd, Enter, Show

## Knowledge Gaps
- **112 isolated node(s):** `Admin`, `Forget`, `Join`, `Now`, `Pair` (+107 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1080 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **32 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Across computers: implementation plan` connect `Across computers: implementation plan` to `Phase 3: resume here (contract, 5 Nov 2026; runs in parallel with phase 2)`, `Phase 2: the direct connection (contract, 5 Nov 2026)`, `Phase 4: backup, archive and a fresh computer (contract, 5 Nov 2026)`?**
  _High betweenness centrality (0.306) - this node is a cross-community bridge._
- **Are the 4 inferred relationships involving `Ctx` (e.g. with `check()` and `recount()`) actually correct?**
  _`Ctx` has 4 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Admin`, `Forget`, `Join` to the rest of the system?**
  _112 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `hub/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08920027341079972 - nodes in this community are weakly interconnected._
- **Why does `all()` connect `path` to `Across computers: implementation plan`, `Profile`?**
  _High betweenness centrality (0.300) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Profile` (e.g. with `import_mcp_from()` and `source()`) actually correct?**
  _`Profile` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `pages-b.js` be split into smaller, more focused modules?**
  _Cohesion score 0.06729264475743349 - nodes in this community are weakly interconnected._