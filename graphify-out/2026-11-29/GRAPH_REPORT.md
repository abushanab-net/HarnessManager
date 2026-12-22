# Graph Report - HarnessManager  (2026-11-29)

## Corpus Check
- 225 files · ~570,495 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 18 file(s) not represented in the graph (top: (none) 5, .woff2 4, .jsonl 3)

## Summary
- 3309 nodes · 8394 edges · 191 communities (158 shown, 33 thin omitted)
- Extraction: 93% EXTRACTED · 7% INFERRED · 0% AMBIGUOUS · INFERRED: 558 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `d838c3e5`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Device and Event Management
- UI Pages and Navigation
- Registry and Encryption Context
- Session and Computer Status
- Dialogs and App Controls
- Account Views and Eligibility
- Backup Management
- Ctx
- info
- Logging and Error Handling
- Registry and Profiles
- Account Actions and Scoring
- UI CLI and Theme
- UI Actions and Tools
- Profile and Session Isolation
- App Installation and Updates
- Session Files and Parsing
- App Execution and Environment
- App State and Dispatch
- Networking and Encryption
- CI and Build Configuration
- How Harness Manager works
- Client Certificate Handling
- Core Commands and Backup
- App State and Provider
- UI Themes and Styling
- Peer Connections and Manifest
- Identity and Cryptographic Keys
- Db
- Journal and Manifest Management
- restore.rs
- App Activation and Identity
- Binary and Environment Setup
- claude.rs
- index.rs
- src/transcripts.rs
- App Build and Security
- Peer Connections and Verification
- launch.rs
- mdns.rs
- Daily Usage and Provider
- service.rs
- UI Account and Dialogs
- log.rs
- AI Reasoning and Responses
- Session Management UI
- Peer Runtime and Networking
- now_ms
- pi_sessions.rs
- Archiving and Session Profiles
- Harness Manager
- UI Sections and Backups
- CLI Parsing and Runtime
- Docker and Service Config
- UI Routing and Panels
- Harness Manager — a second look
- Agent Documentation
- folder.rs
- Project Planning and Contracts
- Claude Documentation
- Copilot Instructions
- Harness Manager — a second look
- grouped_sessions
- filter_sql
- pathbuf
- Theme and Design System
- Account Sessions and Settings
- UI Feature Inventory
- Security policy
- Design Language Components
- App Testing and Automation
- Round 2 Design Critiques
- UI Graph and Interaction
- Router and Health Checks
- Design Reports and Handoff
- Astra Design Critiques
- Data Visualization Critiques
- Judge Clarity Critiques
- Judge Craft Critiques
- CLI Reference and Contracts
- UI Modals and Commands
- CI Jobs and Publishing
- Chrono-Runway Design
- Build and Release Tools
- App Dependencies and Scripts
- Design Review and Reports
- UI Tour and Guides
- Kind
- Login Flow Management
- serve_on
- Round 1 Build Critiques
- Design A Critiques
- Claude Design Critiques
- OpenCode UI Rendering
- Chrono-Runway Design
- UI Rendering Components
- Release and Permissions
- Router Commands and Logs
- User Profile Management
- Design Brief and Guidelines
- Judge Clarity Round 1
- Design Rebuttals
- OpenCode UI Modals
- Documentation and Tools
- Hub Service Deployment
- Hub Client and UI
- Computer Commands and Status
- The hub
- Graph Visualization Components
- Backup and Archive Reports
- End-to-End Testing Setup
- Environment and Secrets Management
- Skill Command Utilities
- Design Assumptions and Limits
- Data Visualization Rendering
- Identity and Connection Setup
- Backup and Restore Operations
- Build and Merge Reports
- Core Development Reports
- CI Build Strategies
- CI Workflow Steps
- MCP Command Utilities
- Data Visualization Critiques
- Build Rescoring Analysis
- Data Visualization Rescoring
- Metrics Derivation Utilities
- Feature and Account Inventory
- Application Metrics Utilities
- Flow and Heatmap Rendering
- Operation Resume and UI
- Build Bundles and Targets
- MacOS Signing Scripts
- Configuration Schema Files
- Tauri Release Configuration
- Astra Design Critiques
- Judge Craft Critiques
- Lazy User Critiques
- Judge Clarity Rescoring
- Judge Craft Rescoring
- Lazy User Rescoring
- Design Rebuttals Round 1
- OpenCode Rebuttal Round 1
- Dashboard Design References
- Time and Ring Measurements
- Hub Command Operations
- Project Command Operations
- Prompt Command Operations
- Critics Briefing Round 1
- Automated Verification Reports
- Round 1 Decision Records
- Design Committee Brief Round 2
- UI Feedback and Mounting
- Test Execution and Seeding
- Environment Variables
- Provider Command Operations
- Route Command Operations
- KeyCmd
- SERIAL
- Critics Briefing Round 2
- HRM Core and Router
- Archive Command Operations
- Index Command Operations
- Ring Command Operations
- Hub Main Execution
- Fake Harness
- HRM Hub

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

## Communities (191 total, 33 thin omitted)

### Community 0 - "Device and Event Management"
Cohesion: 0.09
Nodes (44): Addresses, checked_record(), chunk(), chunks(), Config, delete_device(), delete_transcript(), devices() (+36 more)

### Community 1 - "UI Pages and Navigation"
Cohesion: 0.07
Nodes (69): action(), appsPage(), B(), backupsPage(), choice(), clipboard(), closeDialog(), computersPage() (+61 more)

### Community 2 - "Registry and Encryption Context"
Cohesion: 0.05
Nodes (89): configure(), carry(), chunk_list(), CtxOf, decrypt(), encrypt(), fetch_transcript(), from_another() (+81 more)

### Community 3 - "Session and Computer Status"
Cohesion: 0.07
Nodes (61): sessionLine(), ago(), cdot(), cdots(), computers(), computersStatus(), drawChip(), heardOn() (+53 more)

### Community 4 - "Dialogs and App Controls"
Cohesion: 0.11
Nodes (57): addDialog(), newInProject(), removeAccount(), stackedChart(), startable(), startDialog(), startLogin(), supports() (+49 more)

### Community 5 - "Account Views and Eligibility"
Cohesion: 0.08
Nodes (59): accountRow(), accountViews(), acctView(), add, agoText(), arc(), au, eligible() (+51 more)

### Community 6 - "Backup Management"
Cohesion: 0.07
Nodes (52): another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup, checked(), clean_label(), copy_to_folder(), create(), create_with() (+44 more)

### Community 7 - "Ctx"
Cohesion: 0.06
Nodes (17): Ctx, Codex, base_env(), Harness, ItemPaths, import_args(), OpenCode, LaunchSpec (+9 more)

### Community 8 - "info"
Cohesion: 0.16
Nodes (25): a_name_with_a_path_in_it_is_no_computers_id(), apply_manifest(), learn_device(), pubkey_of(), publish(), relay_gone(), info(), warn() (+17 more)

### Community 9 - "Logging and Error Handling"
Cohesion: 0.30
Nodes (12): agy(), b64url(), claude(), codex(), email(), has_cred(), home(), main() (+4 more)

### Community 10 - "Registry and Profiles"
Cohesion: 0.06
Nodes (65): by_id(), of(), default_ps_registry(), detect_main_profiles(), first_run(), import_powershell(), ImportReport, add_mcp() (+57 more)

### Community 11 - "Account Actions and Scoring"
Cohesion: 0.09
Nodes (48): Across the three, Astra (Codex): re-score, round 1, Design B (Codex) — score 8/10, previously 7, Design C (OpenCode) — score 6/10, previously 4, accountAction(), accounts(), addDialog(), bar() (+40 more)

### Community 12 - "UI CLI and Theme"
Cohesion: 0.06
Nodes (42): drawTray(), find, redrawSoon(), CLI, EX, actions, applyTheme(), bar() (+34 more)

### Community 13 - "UI Actions and Tools"
Cohesion: 0.10
Nodes (43): action(), patch(), setNavCounts(), shownTools(), ic, toolIcon(), badge(), dlgError() (+35 more)

### Community 14 - "Profile and Session Isolation"
Cohesion: 0.12
Nodes (35): a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), adding_an_antigravity_account_keeps_the_main_login(), an_interrupted_usage_import_loses_nothing(), antigravity_profiles_swap_the_single_login(), api_key_profile_keeps_the_key_out_of_argv_and_files(), claude_session(), claude_subscription_profile_login_identity_quota_and_launch() (+27 more)

### Community 15 - "App Installation and Updates"
Cohesion: 0.09
Nodes (47): AGY, AppInfo, check(), CLAUDE, CODEX, Copy, each_kind_uninstalls_with_what_installed_it(), each_kind_updates_with_what_installed_it() (+39 more)

### Community 16 - "Session Files and Parsing"
Cohesion: 0.10
Nodes (30): transcript(), parse_session(), parse_rollout(), patch_change(), content_text(), diff_counts(), each_file_parallel(), each_file_parallel_sig() (+22 more)

### Community 17 - "App Execution and Environment"
Cohesion: 0.05
Nodes (32): ./accounts.js, app, appLog, bin, codeload, codeloadHits, data, env (+24 more)

### Community 18 - "App State and Dispatch"
Cohesion: 0.12
Nodes (26): AppState, cached(), call(), compute_page(), dispatch(), import_mcp_now(), limits_popup(), main() (+18 more)

### Community 19 - "Networking and Encryption"
Cohesion: 0.11
Nodes (17): OnEvent, b64(), FAILURES, finish(), hello(), Host, join(), LIVES_MS (+9 more)

### Community 20 - "CI and Build Configuration"
Cohesion: 0.05
Nodes (41): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_PROFILE_DEV_DEBUG, CARGO_TERM_COLOR, jobs (+33 more)

### Community 21 - "How Harness Manager works"
Cohesion: 0.12
Nodes (17): Apps, backups and the diagnostic log, CI and releases, Diagram sources, How Harness Manager works, Limits, usage and sessions, MCP servers, skills and prompts, kept once, Not done yet, Rules every change keeps (+9 more)

### Community 22 - "Client Certificate Handling"
Cohesion: 0.10
Nodes (12): blocking(), chunk(), chunks(), hello(), hello_of(), Listener, Paired, presence() (+4 more)

### Community 23 - "Core Commands and Backup"
Cohesion: 0.05
Nodes (40): Cmd, Add, Archive, Backup, Computers, Harnesses, Hub, Import (+32 more)

### Community 24 - "App State and Provider"
Cohesion: 0.13
Nodes (21): Json, Provider, provider_presets(), Route, AppState, async_stream_like(), authorized(), Breaker (+13 more)

### Community 25 - "UI Themes and Styling"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 26 - "Peer Connections and Manifest"
Cohesion: 0.28
Nodes (19): status(), a_connection_from_an_unpaired_certificate_is_refused(), a_stranger_gets_nothing_to_try_codes_on_and_the_real_join_still_works(), a_tampered_chunk_is_skipped(), a_transcript_comes_from_a_connected_peer_before_the_folder(), a_wrong_code_fails_and_stores_nothing(), after_pairing_as_chunks_reach_b_over_tls_and_apply_once(), bs_presence_reaches_a_within_a_poll() (+11 more)

### Community 27 - "Identity and Cryptographic Keys"
Cohesion: 0.08
Nodes (25): b64(), chunk_message(), Identity, make_cert(), pem_to_der(), PKCS8_PREFIX, pubkey(), record_ok() (+17 more)

### Community 28 - "Db"
Cohesion: 0.06
Nodes (29): COLS, Db, INDEX_SCHEMA, INDEX_TRIGGERS, prefix_end(), promote_columns(), quota_claim(), QUOTA_KEEP_MS (+21 more)

### Community 29 - "Journal and Manifest Management"
Cohesion: 0.18
Nodes (26): upsert_usage(), a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_limit_reading_goes_round_the_computers_once(), a_merged_session_and_its_tombstone(), a_reading_stored_before_its_login_was_known_gets_it_on_every_computer(), an_idle_accounts_old_reading_is_stored_once_while_the_others_move_on(), apply() (+18 more)

### Community 30 - "restore.rs"
Cohesion: 0.08
Nodes (32): session_key(), readings_copied_many_times_are_kept_once_at_the_next_start(), a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive(), adopt_needs_the_signing_key_of_that_computer(), adopt_takes_the_id_and_a_new_incarnation_and_is_refused_for_a_live_peers_id(), computer() (+24 more)

### Community 31 - "App Activation and Identity"
Cohesion: 0.10
Nodes (16): ACTIVE_KEY, Agy, has_uuid(), live_target(), looks_like_id(), looks_nested(), parse_usage(), proto_strings() (+8 more)

### Community 32 - "Binary and Environment Setup"
Cohesion: 0.10
Nodes (8): OMP, entry_ts(), header(), PI, PiLike, session_dir_name(), usage_rows(), Caps

### Community 33 - "claude.rs"
Cohesion: 0.06
Nodes (20): Claude, clean_prompt(), CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS, base64_url_decode() (+12 more)

### Community 34 - "index.rs"
Cohesion: 0.05
Nodes (55): a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, BUCKETS, caps(), fleet(), forecast(), forecasts() (+47 more)

### Community 35 - "src/transcripts.rs"
Cohesion: 0.07
Nodes (28): Settings, project_dir_name(), carry(), carry_to(), carry_with_cap(), own_zst(), Source, source() (+20 more)

### Community 36 - "App Build and Security"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 37 - "Peer Connections and Verification"
Cohesion: 0.12
Nodes (7): fresh(), Peer, address_of(), candidates(), Client, Pinned, reach()

### Community 38 - "launch.rs"
Cohesion: 0.11
Nodes (14): fatal(), get(), ignore_ctrl_c(), key(), new_console(), open_terminal(), Recorded, set() (+6 more)

### Community 39 - "mdns.rs"
Cohesion: 0.17
Nodes (7): Found, FOUND, lookup(), Mdns, note(), pairing_host(), TY

### Community 40 - "Daily Usage and Provider"
Cohesion: 0.17
Nodes (14): a_daily_cap_stops_a_routed_account_for_the_day(), a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend(), anth(), bad(), body(), fail(), Hits, oai() (+6 more)

### Community 41 - "service.rs"
Cohesion: 0.11
Nodes (31): activity(), alias_project(), Breakdown, breakdown(), breakdown_of(), device_clause(), from_day(), harness_clause() (+23 more)

### Community 42 - "UI Account and Dialogs"
Cohesion: 0.16
Nodes (21): accountsPage(), addDialog(), boot(), closeAll(), detail(), firstRun(), go(), group() (+13 more)

### Community 43 - "log.rs"
Cohesion: 0.23
Nodes (8): error(), init(), log_panics(), MAX, rank(), round(), SINK, write()

### Community 44 - "AI Reasoning and Responses"
Cohesion: 0.23
Nodes (16): an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), deepseek_cache_hits_are_reported_apart_from_fresh_input(), interleaved_parallel_tool_calls_stay_apart(), openai_to_anthropic(), reasoning_becomes_a_thinking_block(), reasoning_of(), request_maps_system_tools_and_results() (+8 more)

### Community 45 - "Session Management UI"
Cohesion: 0.18
Nodes (23): act(), addTag(), appendLive(), exportMarkdown(), filterSessions(), finishRename(), groupKey(), groupName() (+15 more)

### Community 46 - "Peer Runtime and Networking"
Cohesion: 0.24
Nodes (4): forget(), peer_id(), Runtime, set_peer()

### Community 47 - "now_ms"
Cohesion: 0.32
Nodes (12): dashboard(), device_names(), open_elsewhere(), peers(), decorate(), projects(), refresh_quotas(), forks() (+4 more)

### Community 48 - "pi_sessions.rs"
Cohesion: 0.33
Nodes (9): both_tools_are_registered_with_their_homes_and_caps(), copy_tree(), ctx(), fixtures(), importing_twice_stores_every_row_once(), oh_my_pi_rows_skip_the_title_slot_and_count_model_usage(), pi_usage_rows_count_every_model_call_with_cache_and_timing(), read() (+1 more)

### Community 49 - "Archiving and Session Profiles"
Cohesion: 0.15
Nodes (21): archivable(), archive_now(), archive_one(), claude_session(), daily(), is_archived(), profile(), REFUSAL (+13 more)

### Community 50 - "Harness Manager"
Cohesion: 0.18
Nodes (11): Command line, Contributing, FAQ, Features, Harness Manager, How it works, Install, License (+3 more)

### Community 51 - "UI Sections and Backups"
Cohesion: 0.19
Nodes (19): winTrack(), colorIdx(), syncChoices(), dur(), ago(), backupsSection(), btn(), chips() (+11 more)

### Community 52 - "CLI Parsing and Runtime"
Cohesion: 0.18
Nodes (15): Cli, fmt_reset(), fmt_tokens(), fresh_index(), login(), main(), mcp(), parse_pairs() (+7 more)

### Community 53 - "Docker and Service Config"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 54 - "UI Routing and Panels"
Cohesion: 0.10
Nodes (13): mutate(), view(), warmPage(), empty(), pill(), PRESETS, setTerminal(), Done means (+5 more)

### Community 55 - "Harness Manager — a second look"
Cohesion: 0.20
Nodes (10): 1. Set up the AppHost, 2. Notes and limits, Architecture illustration, Harness Manager — a second look, Running it in Aspire, Running it in Docker, System modules and components, Table of contents (+2 more)

### Community 57 - "folder.rs"
Cohesion: 0.24
Nodes (15): merge(), mirror(), on(), presence_tick(), round(), device_record(), mine(), others() (+7 more)

### Community 58 - "Project Planning and Contracts"
Cohesion: 0.10
Nodes (19): all(), Across computers: implementation plan, Contract: a new harness (WP-1), Contract: ops (Tauri `call(op, args)`) and CLI, Contract: settings (per computer, `settings.json`), Contract: the database (WP-3 migrates; WP-4 and WP-1 read through ops only), Contract: the folder layout (transport "folder"), Decisions (+11 more)

### Community 61 - "Harness Manager — a second look"
Cohesion: 0.20
Nodes (10): 1. Set up the AppHost, 2. Notes and limits, Architecture illustration, Harness Manager — a second look, Running it in Aspire, Running it in Docker, System modules and components, Table of contents (+2 more)

### Community 62 - "grouped_sessions"
Cohesion: 0.36
Nodes (8): group_keys(), grouped_sessions(), Lite, lite_of(), project_index(), ProjectGroup, ProjectIndex, rows()

### Community 64 - "filter_sql"
Cohesion: 0.47
Nodes (4): filter_sql(), fts_query(), ProjectStat, Q

### Community 65 - "pathbuf"
Cohesion: 0.11
Nodes (23): first_line(), RunningConsole, alive(), by_name(), cwd_of(), env_of(), kill(), names_now() (+15 more)

### Community 66 - "Theme and Design System"
Cohesion: 0.14
Nodes (7): theme(), dir, temporary, {chromium}, errors, here, require

### Community 67 - "Account Sessions and Settings"
Cohesion: 0.18
Nodes (14): account(), render(), sessions(), settings(), Page registry and extension contract, Decisions where the contract was silent, and deviations, Every line touched in shared files, For the merge (+6 more)

### Community 68 - "UI Feature Inventory"
Cohesion: 0.12
Nodes (15): Account detail (`#account?name=&tab=`, `app/ui/accounts.js`), API keys & routing (`#routing`, `app/ui/views.js`), Apps (`#apps`, `app/ui/apps.js`), Ctrl K search (the top-bar field, `app/ui/app.js` and each list page), Feature inventory, round 2: every page the round-1 inventory did not cover, MCP servers (`#mcp` and `#mcp-edit`, `app/ui/mcp.js`), Notices and toasts (`app/ui/core.js`), Projects (`#projects`, `app/ui/views.js`) (+7 more)

### Community 69 - "Security policy"
Cohesion: 0.40
Nodes (4): Reporting a vulnerability, Security policy, Supported versions, What the app promises

### Community 70 - "Design Language Components"
Cohesion: 0.13
Nodes (15): Cards and the dispatch deck, Chips, badges and tabs, Chrono-Runway design language · round 2, Colour and depth tokens, Components (copy the exact class names), Dialogs, forms, empty states and notices, Lists and tables, Page head and actions (+7 more)

### Community 71 - "App Testing and Automation"
Cohesion: 0.13
Nodes (9): captures, checks, {chromium}, errors, here, require, scenarios, shots (+1 more)

### Community 72 - "Round 2 Design Critiques"
Cohesion: 0.13
Nodes (14): Across the app, API keys & routing · 7/10 (Designer B), Apps · 8/10 (Designer B), CLI reference · 8/10 (Designer B), First run (Overview, Sessions, MCP servers in the "First Run" state), Lazy user: critique, round 2, MCP servers · 8/10 (Designer B), Projects · 7/10 (Designer A) (+6 more)

### Community 73 - "UI Graph and Interaction"
Cohesion: 0.17
Nodes (8): body(), chain(), dots(), limitArcs(), mount(), scene(), selectable(), shell()

### Community 74 - "Router and Health Checks"
Cohesion: 0.32
Nodes (7): hrm_exe(), ensure_router(), health(), router_answer(), router_is_ours(), router_running(), without_inherited_std()

### Community 75 - "Design Reports and Handoff"
Cohesion: 0.15
Nodes (10): Open defects repaired, Registry and system handoff, Round 2 · Phase 1 handoff, Verification, What remains and assumptions, 1. Reset Horizon Instrument & Data Visualization (`critique-dataviz`, `critique-judge-craft`, `critique-judge-clarity`, `critique-build`, `critique-astra`), 2. Craft, Hierarchy, Typography & Contrast (`critique-judge-craft`, `critique-judge-clarity`), 3. Data Truth, Derived Summaries & Prototype Leaks (`critique-build`, `critique-astra`, `critique-judge-clarity`, `critique-lazy-user`) (+2 more)

### Community 76 - "Astra Design Critiques"
Cohesion: 0.14
Nodes (13): Across the app, API keys & routing — 6/10, Apps — 7/10, Astra (Codex): critique, round 2, CLI reference — 8/10, MCP servers — 8/10, Projects — 7/10, Session — 7/10 (+5 more)

### Community 77 - "Data Visualization Critiques"
Cohesion: 0.14
Nodes (13): Across the app, API keys & routing · 7/10 (Designer B), Apps · 8/10 (Designer B), CLI reference · 9/10 (Designer B), Data-viz critic: critique, round 2, MCP servers · 8/10 (Designer B), Projects · 7/10 (Designer A), Session · 8/10 (Designer A) (+5 more)

### Community 78 - "Judge Clarity Critiques"
Cohesion: 0.14
Nodes (13): Across the app, API keys & routing · 8/10 (Designer B), Apps · 8/10 (Designer B), CLI reference · 9/10 (Designer B), Judge 2 (clarity): critique, round 2, MCP servers · 9/10 (Designer B), Projects · 8/10 (Designer A), Session · 8/10 (Designer A) (+5 more)

### Community 79 - "Judge Craft Critiques"
Cohesion: 0.14
Nodes (13): Across the app, API keys & routing · 7/10 (Designer B), Apps · 8/10 (Designer B), CLI reference · 7/10 (Designer B), Judge 1, craft: critique, round 2, MCP servers · 8/10 (Designer B), Projects · 8/10 (Designer A), Session · 9/10 (Designer A) (+5 more)

### Community 80 - "CLI Reference and Contracts"
Cohesion: 0.14
Nodes (13): CLI reference (`#cli`, `app/ui/views.js`), CLI output of a pairing (two processes, two temp data folders, `HRM_CRED_PREFIX=HRMTEST-smoke-…`), Crates added (all build together with the workspace's axum 0.8 / tokio / reqwest-rustls, which use aws-lc-rs), Decisions where the contract was silent, For the merge into develop, Skipped, Test results (verbatim, final run on the committed code), The JSON shapes (+5 more)

### Community 81 - "UI Modals and Commands"
Cohesion: 0.31
Nodes (11): buildElementSelector(), computeAddCliCmd(), getActiveAccounts(), navigate(), nodeKey(), onSearch(), patchNode(), renderApp() (+3 more)

### Community 82 - "CI Jobs and Publishing"
Cohesion: 0.15
Nodes (13): outputs, runs-on, steps, runs-on, timeout-minutes, jobs, draft, hub (+5 more)

### Community 83 - "Chrono-Runway Design"
Cohesion: 0.17
Nodes (11): Angle in one line, Designer C — Chrono-Runway (Time & Reset-First Architecture), Hero & Why, Items Marked "Proposed" (Rule 4), Motion, Depth & Redraw Resilience, Reasonable Assumptions Made, Typography, Fonts & Palette, Visual References Chosen (+3 more)

### Community 84 - "Build and Release Tools"
Cohesion: 0.17
Nodes (12): with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson, node-version (+4 more)

### Community 85 - "App Dependencies and Scripts"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 86 - "Design Review and Reports"
Cohesion: 0.22
Nodes (10): splitBar(), diffHtml(), Files changed across the three stages (git status), Observed on real data, not a design matter, Risks, Stage 3 report: the approved design in app/ui, The app on the owner's data against the reference, The critics' fixes still open (+2 more)

### Community 87 - "UI Tour and Guides"
Cohesion: 0.29
Nodes (10): S, end(), key(), remember(), resetGuides(), seen(), show(), startTour() (+2 more)

### Community 88 - "Kind"
Cohesion: 0.50
Nodes (4): Kind, ApiKey, Routed, Subscription

### Community 89 - "Login Flow Management"
Cohesion: 0.25
Nodes (8): Flow, FLOWS, flows(), login_cancel(), login_poll(), login_start(), login_submit(), LoginStatus

### Community 90 - "serve_on"
Cohesion: 0.50
Nodes (3): router(), serve(), serve_on()

### Community 91 - "Round 1 Build Critiques"
Cohesion: 0.25
Nodes (10): Across the three, Build: critique, round 1, Cost table, Design A (Claude) · score 7/10, Design B (Codex) · score 8/10, Design C (OpenCode) · score 5/10, ladHTML(), patchLad() (+2 more)

### Community 92 - "Design A Critiques"
Cohesion: 0.24
Nodes (11): Design A (Claude) — score 7/10, previously 6, Design A (Claude) · buildability 8/10 (was 7), cardHTML(), follow(), fresh(), patchBoard(), patchCard(), patchDrawer() (+3 more)

### Community 93 - "Claude Design Critiques"
Cohesion: 0.18
Nodes (10): Changed after the round-1 critiques (see rebuttal.md for the line-by-line answer), Design A: "The board", Fonts and assets, Honesty of numbers, Motion and depth, and what each means, Proposed (not in the app today), Prototype chrome, References chosen (+2 more)

### Community 94 - "OpenCode UI Rendering"
Cohesion: 0.35
Nodes (10): linearPct(), renderAccountsPage(), renderCapacityColumn(), renderDotMatrix(), renderFirstRunOrEmpty(), renderLinearAxisTicks(), renderLinearRunwayTrack(), renderOverview() (+2 more)

### Community 95 - "Chrono-Runway Design"
Cohesion: 0.18
Nodes (11): Angle in one line, Designer C — Chrono-Runway (Time & Reset-First Architecture), Hero & Why, Items Marked "Proposed" (Rule 4), Motion, Depth & Redraw Resilience, Reasonable Assumptions Made, Typography, Fonts & Palette, Visual References Chosen (+3 more)

### Community 96 - "UI Rendering Components"
Cohesion: 0.33
Nodes (9): renderAccountsPage(), renderCapacityColumn(), renderDotMatrix(), renderFirstRunOrEmpty(), renderLinearAxisTicks(), renderLinearRunwayTrack(), renderOverview(), renderRingSvg() (+1 more)

### Community 97 - "Release and Permissions"
Cohesion: 0.18
Nodes (10): concurrency, cancel-in-progress, group, name, on, push, permissions, contents (+2 more)

### Community 98 - "Router Commands and Logs"
Cohesion: 0.22
Nodes (7): RouterCmd, Log, Models, Serve, Status, Stop, run()

### Community 99 - "User Profile Management"
Cohesion: 0.24
Nodes (8): an_account_read_later_on_another_computer_shows_that_reading(), add_profile(), AddRequest, list_views(), newer_elsewhere(), Profile, profile_view(), ProfileView

### Community 100 - "Design Brief and Guidelines"
Cohesion: 0.20
Nodes (9): Assets you must use, Deliverable: a clickable prototype that opens from disk, Design committee, round 1: the brief for the designers, Files to read before you start, Rules that are not up for debate, The product, in one paragraph, What the critics will score (so you know the target), What the owner said (verbatim where it matters) (+1 more)

### Community 101 - "Judge Clarity Round 1"
Cohesion: 0.20
Nodes (9): Across the three, Design A (Claude), Design A (Claude) · score 8/10, Design B (Codex), Design B (Codex) · score 7/10, Design C (OpenCode), Design C (OpenCode) · score 6/10, Inventory check (+1 more)

### Community 102 - "Design Rebuttals"
Cohesion: 0.20
Nodes (9): Across the three, Astra, Build, Clarity, including B's inventory check, Craft, Data visualisation, Designer B — one rebuttal, 7 November 2026, Lazy user (+1 more)

### Community 103 - "OpenCode UI Modals"
Cohesion: 0.38
Nodes (8): buildElementSelector(), computeAddCliCmd(), getActiveAccounts(), onSearch(), renderApp(), renderModal(), renderTrayPopup(), updateField()

### Community 104 - "Documentation and Tools"
Cohesion: 0.20
Nodes (9): Decisions where the docs were silent (with the source), For the merge, Skipped, and why, Test results (verbatim), UI files touched (every line), What was built, by file, WP-1 Pi and Oh My Pi, WP-1 Pi and Oh My Pi, WP-2 DeepSeek provider: report (+1 more)

### Community 105 - "Hub Service Deployment"
Cohesion: 0.20
Nodes (9): Crates added, Decisions where the contract was silent, Request and answer shapes, Tests, The image, The library, What the merge must know, What was built, by file (+1 more)

### Community 106 - "Hub Client and UI"
Cohesion: 0.20
Nodes (9): CLI smoke against the real `hrm-hub.exe` (two temp data folders, `HRM_CRED_PREFIX=HRMTEST-smoke-…`), Crates added, Decisions where the contract was silent, Every line touched in shared files (against `develop`), For the merge, Gated on the hub crate, Tests (verbatim), The op shapes (+1 more)

### Community 107 - "Computer Commands and Status"
Cohesion: 0.22
Nodes (9): ComputersCmd, Forget, Join, Now, Pair, Peers, Serve, Set (+1 more)

### Community 108 - "The hub"
Cohesion: 0.50
Nodes (4): A VPS in ten lines, Build the image yourself, The hub, What runs

### Community 109 - "Graph Visualization Components"
Cohesion: 0.39
Nodes (7): chain(), dots(), graph(), render(), rings(), sky(), yearClock()

### Community 110 - "Backup and Archive Reports"
Cohesion: 0.22
Nodes (8): Decisions where the contract was silent, and deviations, Every line touched in shared files, For the merge, Skipped, Tests (verbatim), The op shapes, What was built, by file, WP-8 report: backup, archive, restore and Welcome back (phase 4)

### Community 111 - "End-to-End Testing Setup"
Cohesion: 0.25
Nodes (8): devDependencies, playwright-core@^1.64.1, name, private, scripts, test, type, playwright-core

### Community 112 - "Environment and Secrets Management"
Cohesion: 0.22
Nodes (9): AID, APW, CERT, CERT_PW, GITHUB_TOKEN, IDENTITY, TAURI_SIGNING_PRIVATE_KEY, TEAM (+1 more)

### Community 113 - "Skill Command Utilities"
Cohesion: 0.25
Nodes (8): SkillCmd, Check, Disable, Enable, Import, Install, List, Remove

### Community 114 - "Design Assumptions and Limits"
Cohesion: 0.25
Nodes (7): Assumptions, proposals and limits, Capacity ledger — Designer B, Direction and references, Five deliberate changes, Inventory destination (capabilities preserved), Motion and accessibility, Verification

### Community 115 - "Data Visualization Rendering"
Cohesion: 0.46
Nodes (7): callout(), heat(), kpis(), limits(), plot(), render(), schematic()

### Community 116 - "Identity and Connection Setup"
Cohesion: 0.25
Nodes (8): Definition of done, Identity and storage, Listener (mutual TLS, only paired certificates), on `listen_port`, Ops and CLI (added to the phase 1 ones), Pairing, Phase 2: the direct connection (contract, 5 Nov 2026), Pulling, presence, discovery, Tests

### Community 117 - "Backup and Restore Operations"
Cohesion: 0.25
Nodes (8): Ops, CLI, UI, Phase 4: backup, archive and a fresh computer (contract, 5 Nov 2026), Restore is a merge, Settings (per computer), Tests, The archive, The backup grows, Welcome back

### Community 118 - "Build and Merge Reports"
Cohesion: 0.25
Nodes (7): Decisions where the contract was silent, Merge notes, Skipped, Tests, Timings (`cargo run -p hrm-core --example timing`, dev build, on a copy of this computer's data), What was built, by file, WP-10: the index as the source, and a folder watcher

### Community 119 - "Core Development Reports"
Cohesion: 0.25
Nodes (7): Decisions where the plan was silent, For the merge into develop, Skipped, Test results (verbatim, final run on the committed code), The JSON shapes the ops return, What was built, by file, WP-3 report: core journal, folder transport, ops and CLI

### Community 120 - "CI Build Strategies"
Cohesion: 0.25
Nodes (8): continue-on-error, needs, runs-on, strategy, timeout-minutes, build, fail-fast, matrix

### Community 121 - "CI Workflow Steps"
Cohesion: 0.39
Nodes (8): steps, steps, steps, if, name, run, shell, uses

### Community 122 - "MCP Command Utilities"
Cohesion: 0.29
Nodes (7): McpCmd, Add, Disable, Enable, Import, List, Remove

### Community 123 - "Data Visualization Critiques"
Cohesion: 0.29
Nodes (6): Across the three, Data-viz critic: critique, round 1, Design A (Claude) · score 6/10, Design B (Codex) · score 7/10, Design C (OpenCode) · score 5/10, Instrument table

### Community 124 - "Build Rescoring Analysis"
Cohesion: 0.29
Nodes (6): Across the three, Build: re-score, round 1, Cost table, Design B (Codex) · buildability 9/10 (was 8), Design C (OpenCode) · buildability 7/10 (was 5), labelLayer()

### Community 125 - "Data Visualization Rescoring"
Cohesion: 0.29
Nodes (6): Across the three (updated), Data-viz critic: re-score, round 1, Design A (Claude) · score 8/10 (was 6), Design B (Codex) · score 9/10 (was 7), Design C (OpenCode) · score 6/10 (was 5), Instrument table: rows that changed

### Community 126 - "Metrics Derivation Utilities"
Cohesion: 0.38
Nodes (3): deriveMetrics(), fmtAbsoluteReset(), fmtDuration()

### Community 127 - "Feature and Account Inventory"
Cohesion: 0.29
Nodes (6): Accounts, Add account, Feature inventory: what the shell, the Overview, Accounts and Add account do today, The Overview, The shell (always on screen), Which limit windows exist, per tool (mock data must follow this)

### Community 128 - "Application Metrics Utilities"
Cohesion: 0.38
Nodes (3): deriveMetrics(), fmtAbsoluteReset(), fmtDuration()

### Community 129 - "Flow and Heatmap Rendering"
Cohesion: 0.52
Nodes (6): flow(), heat(), lanes(), render(), runway(), small()

### Community 130 - "Operation Resume and UI"
Cohesion: 0.29
Nodes (7): Definition of done, Materializing and resuming, Ops and CLI, Phase 3: resume here (contract, 5 Nov 2026; runs in parallel with phase 2), Tests, Transcripts in the folder, UI

### Community 131 - "Build Bundles and Targets"
Cohesion: 0.29
Nodes (7): bundles, experimental, ext, os, runner, target, include

### Community 132 - "MacOS Signing Scripts"
Cohesion: 0.43
Nodes (5): MSYS2_ARG_CONV_EXCL, need_gh(), read_cert(), set_secrets(), macos-signing-secrets.sh script

### Community 133 - "Configuration Schema Files"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 134 - "Tauri Release Configuration"
Cohesion: 0.33
Nodes (5): bundle, externalBin, macOS, signingIdentity, $schema

### Community 135 - "Astra Design Critiques"
Cohesion: 0.33
Nodes (5): Across the three, Astra (Codex): critique, round 1, Design A (Claude) — score 6/10, Design B (Codex) — score 7/10, Design C (OpenCode) — score 4/10

### Community 136 - "Judge Craft Critiques"
Cohesion: 0.33
Nodes (5): Across the three, Design A (Claude) · score 8/10, Design B (Codex) · score 7/10, Design C (OpenCode) · score 5/10, Judge 1, craft: critique, round 1

### Community 137 - "Lazy User Critiques"
Cohesion: 0.33
Nodes (5): Across the three, Design A (Claude) · score 9/10, Design B (Codex) · score 7/10, Design C (OpenCode) · score 6/10, Lazy user: critique, round 1

### Community 138 - "Judge Clarity Rescoring"
Cohesion: 0.33
Nodes (5): Across the three (updated), Design A (Claude) · score 9/10 (was 8), Design B (Codex) · score 9/10 (was 7), Design C (OpenCode) · score 7/10 (was 6), Judge 2 (clarity): re-score, round 1

### Community 139 - "Judge Craft Rescoring"
Cohesion: 0.33
Nodes (5): Across the three, Design A (Claude) · score 9/10 (was 8), Design B (Codex) · score 8/10 (was 7), Design C (OpenCode) · score 7/10 (was 5), Judge 1, craft: re-score, round 1

### Community 140 - "Lazy User Rescoring"
Cohesion: 0.33
Nodes (5): Across the three (updated), Design A (Claude) · 9/10 (was 9), Design B (Codex) · 9/10 (was 7), Design C (OpenCode) · 7/10 (was 6), Lazy user: re-score, round 1 (revised prototypes)

### Community 141 - "Design Rebuttals Round 1"
Cohesion: 0.33
Nodes (5): Build, Clarity, completeness and the lazy user, Craft, Design A: rebuttal, round 1, Still open for the next round (not cheap, or a design decision)

### Community 142 - "OpenCode Rebuttal Round 1"
Cohesion: 0.33
Nodes (5): 1. Reset Horizon Instrument & Data Visualization (`critique-dataviz`, `critique-judge-craft`, `critique-judge-clarity`, `critique-build`, `critique-astra`), 2. Craft, Hierarchy, Typography & Contrast (`critique-judge-craft`, `critique-judge-clarity`), 3. Data Truth, Derived Summaries & Prototype Leaks (`critique-build`, `critique-astra`, `critique-judge-clarity`, `critique-lazy-user`), 4. Interaction, Keyboard Focus, Redraw & Completeness (`critique-build`, `critique-judge-clarity`, `critique-astra`, `critique-lazy-user`), Designer C (`c-opencode`) — Round 1 Rebuttal

### Community 143 - "Dashboard Design References"
Cohesion: 0.33
Nodes (5): Calm, product-grade dashboards, Depth, 3D and WebGL, Live, mission-control, instrument panels, References, for the designers to choose from, What the owner already liked in the app (keep the idea, redraw freely)

### Community 144 - "Time and Ring Measurements"
Cohesion: 0.47
Nodes (3): dots(), measure(), rds()

### Community 146 - "Hub Command Operations"
Cohesion: 0.40
Nodes (5): HubCmd, Invite, Join, Leave, Status

### Community 147 - "Project Command Operations"
Cohesion: 0.40
Nodes (5): ProjectCmd, List, Merge, Rename, Reset

### Community 148 - "Prompt Command Operations"
Cohesion: 0.40
Nodes (5): PromptCmd, Add, Enable, List, Show

### Community 149 - "Critics Briefing Round 1"
Cohesion: 0.40
Nodes (4): Design committee, round 1: the brief for the critics, Read first, Your lens, Your output

### Community 150 - "Automated Verification Reports"
Cohesion: 0.40
Nodes (4): Automated assertions passed, Review boundaries, Screenshots reviewed, Verification — Designer B / Capacity ledger

### Community 151 - "Round 1 Decision Records"
Cohesion: 0.40
Nodes (4): Log, Owner decisions carried into this round (from round 0), Round 1 record, Seats and how they run

### Community 152 - "Design Committee Brief Round 2"
Cohesion: 0.40
Nodes (4): Design committee, round 2: every page in the Chrono-Runway direction, Phases, Rules that still hold, The decision

### Community 155 - "Test Execution and Seeding"
Cohesion: 0.40
Nodes (5): Tests, Seeds changed in the e2e, hasText(), text(), waitFor()

### Community 156 - "Environment Variables"
Cohesion: 0.40
Nodes (5): env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, GH_TOKEN

### Community 157 - "Provider Command Operations"
Cohesion: 0.50
Nodes (4): ProviderCmd, Add, List, Remove

### Community 158 - "Route Command Operations"
Cohesion: 0.50
Nodes (4): RouteCmd, Add, List, Remove

### Community 159 - "KeyCmd"
Cohesion: 0.67
Nodes (3): KeyCmd, Delete, Set

### Community 161 - "Critics Briefing Round 2"
Cohesion: 0.50
Nodes (3): Design committee, round 2: the brief for the critics, Read first, Your output

### Community 163 - "HRM Core and Router"
Cohesion: 0.67
Nodes (4): hrm, hrm-app, hrm-core, hrm-router

### Community 164 - "Archive Command Operations"
Cohesion: 0.67
Nodes (3): ArchiveCmd, Now, Status

### Community 165 - "Index Command Operations"
Cohesion: 0.67
Nodes (3): IndexCmd, Refresh, Status

### Community 167 - "Ring Command Operations"
Cohesion: 0.67
Nodes (3): RingCmd, Enter, Show

## Knowledge Gaps
- **112 isolated node(s):** `Admin`, `Forget`, `Join`, `Now`, `Pair` (+107 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1096 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **33 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Across computers: implementation plan` connect `Project Planning and Contracts` to `Operation Resume and UI`, `Identity and Connection Setup`, `Backup and Restore Operations`?**
  _High betweenness centrality (0.313) - this node is a cross-community bridge._
- **Are the 4 inferred relationships involving `Ctx` (e.g. with `check()` and `recount()`) actually correct?**
  _`Ctx` has 4 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Admin`, `Forget`, `Join` to the rest of the system?**
  _112 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Device and Event Management` be split into smaller, more focused modules?**
  _Cohesion score 0.09333333333333334 - nodes in this community are weakly interconnected._
- **Why does `all()` connect `Project Planning and Contracts` to `Ctx`?**
  _High betweenness centrality (0.308) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Profile` (e.g. with `import_mcp_from()` and `source()`) actually correct?**
  _`Profile` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `UI Pages and Navigation` be split into smaller, more focused modules?**
  _Cohesion score 0.06729264475743349 - nodes in this community are weakly interconnected._