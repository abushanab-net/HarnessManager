# Graph Report - HarnessManager  (2026-12-10)

## Corpus Check
- 286 files · ~603,069 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 81 file(s) not represented in the graph (top: (none) 20, .css 11, .jsonl 8)

## Summary
- 6643 nodes · 18854 edges · 283 communities (225 shown, 58 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1185 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `e8ad1b88`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- accounts.js
- call
- esc
- hub/src/lib.rs
- core.js
- e2e.rs
- mcp.js
- frb_generated.dart
- data_safety.rs
- util.rs
- Cmd
- hooks.rs
- router/src/lib.rs
- api/pairing.rs
- data_safety.rs
- app.e2e.mjs
- listener.rs
- secrets.rs
- src/accounts.rs
- src/transcripts.rs
- apps.rs
- claude.rs
- Ctx
- cli_path/windows.rs
- write_atomic
- src-tauri/src/main.rs
- frb_generated.io.dart
- service.rs
- backup.rs
- hub.rs
- peer/pairing.rs
- Registry
- dark
- cli/src/main.rs
- Json
- codex.rs
- terminal/windows.rs
- hub/src/tests.rs
- companion/mailbox.rs
- index.rs
- control.rs
- hub_tests.rs
- convert.rs
- AppState
- items.rs
- peer/tests.rs
- Db
- join.rs
- tauri.conf.json
- journal.rs
- restore.rs
- vault.rs
- companion/mod.rs
- related_sessions.rs
- esc
- ComputersCmd
- Runtime
- sessions.rs
- Mobile companion: implementation plan
- joined
- SessionFilter
- recommend.rs
- agy.rs
- watch.rs
- bench.rs
- mailbox_tests.rs
- caddy
- ops.rs
- PiLike
- firewall.rs
- jobs
- mdns.rs
- archive.rs
- pricing.rs
- identity.rs
- write_atomic
- actions.rs
- store.rs
- companion/tests.rs
- AppState
- calibre.js
- start_phone
- src/mailbox.rs
- launch.rs
- with
- _
- codex.rs
- api.rs
- linux
- release.yml
- app/package.json
- Value
- with
- arc
- result
- push-relay/src/main.rs
- steps
- env
- session_hooks.rs
- links.rs
- sync/accounts.rs
- build
- library.rs
- cli_path.rs
- conn.rs
- precompile_binaries.dart
- src/client.rs
- ci.yml
- steps
- on
- hub
- installer-hooks-test.ps1
- palette.js
- Harness Manager UI Main HTML
- net.rs
- Value
- design.e2e.mjs
- mobile-host/src/main.rs
- macos-signing-secrets.sh
- default.json
- bundle
- calibre.checkpoint.js
- ModeSequence
- concurrency
- env
- hrm-core
- hub/src/main.rs
- README.md
- Harness Manager
- Harness Manager App Icon
- Harness Manager Icon 128x128@2x
- Harness Manager Icon 128x128
- Harness Manager Icon 32x32
- Harness Manager Icon 64x64
- Harness Manager Icon
- screens-platforms.js
- Harness Manager Limits Popup HTML
- super
- main.dart
- fakeharness
- hrm-hub
- providers.rs
- SseDecode
- android
- Paired
- Client
- model.rs
- hold
- now_ms
- sweep.rs
- LaunchSpec
- builder.dart
- hrm-push-relay
- ref_file
- router_e2e.rs
- macos.rs
- design-b/review.mjs
- rust_builder/pubspec.yaml
- plugin.gradle
- fakeharness/src/main.rs
- pane.js
- phones.rs
- src/push.rs
- Harness Manager mobile: high-fidelity design brief
- runs
- util.dart
- pairing.dart
- options.dart
- delete
- codex-analysis.md
- shot.mjs
- screens-onboarding.js
- screens-you.js
- AskReceiver.kt
- screens-sessions.js
- crate_hash.dart
- Harness Manager mobile companion
- peer/client.rs
- environment.dart
- drive.py
- dependencies
- widgets.js
- Split Time · Designer B
- Shared brief: three design variations of Harness Manager
- Building Daybook into the real app: the standing brief for every phase
- screens-accounts.js
- Calibre widget studies — Designer B
- Community 192
- Phone push relay
- page.mjs
- screens-requests.js
- screens-states.js
- words.rs
- LAST
- Profile
- src/build_tool.dart
- dash.rs
- db.rs
- hm_spike/pubspec.yaml
- AppDelegate
- dart:io
- json
- crate::api::pairing::PhoneIdentity
- target.dart
- rustup.dart
- PhoneHost
- Action
- android_environment.dart
- events.rs
- Account sync
- PlatformGeneralizedUint8ListPtr
- Paired
- remove_cmd
- newest
- mtls.dart
- ic
- var
- .spawn
- Full phase (after review 2, 26 Nov 2026)
- Designer A: Calibre (checkpoint 1 and the full design)
- build_pod.sh
- RustLib
- tickRing
- C1
- logging.dart
- Cuttable<I>
- pathbuf
- tag
- next_for
- C1Impl
- hm_spike/analysis_options.yaml
- Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge
- Spike: a permission decision that arrives after the terminal answered
- Mobile companion, phase 0: what the spikes found
- Spike: mutual TLS from the phone
- dart_cli/pubspec.yaml
- start
- build_tool/analysis_options.yaml
- ProfileView
- RustLibWasmModule
- BaseWire
- bin/build_tool.dart
- lib/build_tool.dart
- LaunchImage.imageset/README.md
- run_build_tool.sh
- mobile-host/README.md
- hm_spike_core
- mobile-spike-host
- Platform
- Kind
- PhonesCmd
- request
- duration
- Refused
- ArchiveCmd
- PromptCmd
- Desk

## God Nodes (most connected - your core abstractions)
1. `Ctx` - 876 edges
2. `AppState` - 172 edges
3. `esc()` - 164 edges
4. `Profile` - 143 edges
5. `now_ms()` - 103 edges
6. `Registry` - 88 edges
7. `call()` - 81 edges
8. `_` - 78 edges
9. `s()` - 75 edges
10. `icon()` - 74 edges

## Surprising Connections (you probably didn't know these)
- `Game history under Summaries` --references--> `recommendedFor()`  [INFERRED]
  docs/plans/mobile/PLAN.md → app/ui/home.js
- `Phase 7: removed` --references--> `syncChoices()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/computers.js
- `1. Feature list` --references--> `recommendedFor()`  [INFERRED]
  docs/mobile-2026-11/codex-consultation.md → app/ui/home.js
- `Phase 7: the sweep before removal` --references--> `limitLabel()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/limits.js
- `1. Feature list` --references--> `metricsOf()`  [INFERRED]
  docs/mobile-2026-11/codex-consultation.md → app/ui/limits.js

## Import Cycles
- 1-file cycle: `app/src-tauri/src/firewall.rs -> app/src-tauri/src/firewall.rs`
- 1-file cycle: `crates/core/src/journal.rs -> crates/core/src/journal.rs`
- 2-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/lib.rs`
- 2-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs`
- 2-file cycle: `app/ui/projects.js -> app/ui/sessions.js -> app/ui/projects.js`
- 2-file cycle: `crates/push-relay/src/main.rs -> crates/push-relay/src/providers.rs -> crates/push-relay/src/main.rs`
- 3-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs`
- 3-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/seal.rs -> crates/companion-proto/src/lib.rs`
- 4-file cycle: `crates/companion-proto/src/join.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/join.rs`
- 4-file cycle: `crates/core/src/ctx.rs -> crates/core/src/registry.rs -> crates/core/src/secrets.rs -> crates/core/src/sync/peer/store.rs -> crates/core/src/ctx.rs`

## Communities (283 total, 58 thin omitted)

### Community 0 - "accounts.js"
Cohesion: 0.04
Nodes (157): accountRow(), acctOrder, acctPane(), add, agoText(), atOf(), au, big() (+149 more)

### Community 1 - "call"
Cohesion: 0.07
Nodes (101): addDialog(), bringDialog(), fieldDialog(), INTRO_TOOLS, introFields(), introOf(), LIVE_TOOLS, loginQueue() (+93 more)

### Community 2 - "esc"
Cohesion: 0.04
Nodes (104): rangeSeg(), cdot(), colorIdx(), computers(), computersStatus(), drawChip(), syncOn(), unknownOp() (+96 more)

### Community 3 - "hub/src/lib.rs"
Cohesion: 0.07
Nodes (74): accounts(), Addresses, After, after_auth(), AFTER_AUTH, checked_record(), chunk(), chunks() (+66 more)

### Community 4 - "core.js"
Cohesion: 0.06
Nodes (60): find, needsRedraw(), redrawSoon(), refreshed(), acctEmail(), actions, applyTheme(), badge() (+52 more)

### Community 5 - "e2e.rs"
Cohesion: 0.10
Nodes (52): a_backup_leaves_the_transcripts_out_when_told_to_whatever_the_setting_says(), a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), a_permission_request_and_a_question_are_answered_from_the_app_and_the_terminal_answering_first_closes_them(), a_secret_left_out_of_the_arguments_is_read_from_piped_input(), a_session_hrm_run_started_reports_its_state_through_its_launch_hooks_and_one_started_elsewhere_has_none(), adding_an_antigravity_account_keeps_the_main_login(), all_text() (+44 more)

### Community 6 - "mcp.js"
Cohesion: 0.06
Nodes (60): CLI, EX, card(), action(), chain, patch(), S, shownTools() (+52 more)

### Community 7 - "frb_generated.dart"
Cohesion: 0.02
Nodes (97): apiImplConstructor, codegenVersion, crateApiPairingInitApp, crateApiPairingOpen, crateApiPairingPhoneIdentity, crateApiPairingSeal, crateApiPairingSpakeAFinish, crateApiPairingSpakeAStart (+89 more)

### Community 8 - "data_safety.rs"
Cohesion: 0.06
Nodes (58): a_backup_brings_back_a_lost_skill_and_the_list_and_keeps_the_state_before(), a_half_written_claude_json_is_left_alone(), a_name_that_differs_only_in_letter_case_is_the_same_account(), a_prompt_enabled_with_the_hrm_block_on_is_written_with_it_and_never_saved_with_it(), a_reply_logged_in_parts_gets_its_first_token_time_and_speed(), a_router_from_another_build_is_not_kept(), a_second_claude_account_starts_when_the_main_settings_cannot_be_mirrored(), a_server_removed_while_the_config_file_is_busy_is_removed_later() (+50 more)

### Community 9 - "util.rs"
Cohesion: 0.14
Nodes (13): a_capped_read_stops_at_the_cap(), a_safe_name_is_one_plain_path_part_on_any_system(), adopt_shell_path(), login_shell_path(), make_private(), NamedLock, since_hours(), terminal_path() (+5 more)

### Community 10 - "Cmd"
Cohesion: 0.03
Nodes (58): Cmd, Add, Archive, Backup, Cleanup, Computers, Harnesses, Hook (+50 more)

### Community 11 - "hooks.rs"
Cohesion: 0.11
Nodes (31): a_hook_entry_outlasts_its_window_and_the_desktop_waits_as_long_as_it_is_set_to(), a_hook_without_hrm_run_in_its_environment_records_nothing(), a_hook_writes_a_database_from_before_the_update(), a_phone(), APP_HEARTBEAT, app_is_present(), BASH, command() (+23 more)

### Community 12 - "router/src/lib.rs"
Cohesion: 0.11
Nodes (30): Provider, provider_presets(), Route, anthropic_call(), AppState, async_stream_like(), authorized(), Breaker (+22 more)

### Community 13 - "api/pairing.rs"
Cohesion: 0.18
Nodes (9): b64(), both_sides_agree_and_a_wrong_code_fails(), open(), phone_identity(), PhoneIdentity, PKCS8_PREFIX, seal(), SpakeA (+1 more)

### Community 14 - "data_safety.rs"
Cohesion: 0.21
Nodes (16): a_submodule_url_is_not_the_remote(), aliases_merge_and_rename(), git_dir(), git_root(), no_folder_has_no_repository(), normalize(), normalize_remote(), origin_url() (+8 more)

### Community 15 - "app.e2e.mjs"
Cohesion: 0.04
Nodes (45): ./accounts.js, app, appLog, archiveGroup(), bin, click(), codeload, codeloadHits (+37 more)

### Community 16 - "listener.rs"
Cohesion: 0.16
Nodes (15): accounts(), Arc<Ctx>, blocking(), chunk(), chunks(), hello(), hello_of(), Kept (+7 more)

### Community 17 - "secrets.rs"
Cohesion: 0.08
Nodes (33): a_secret_kept_as_a_file_moves_into_the_store_and_the_file_goes_once_it_reads_back(), B64, change(), check(), check_round_trips_a_probe_and_names_the_store(), delete_older(), delete_prefix(), DOWN (+25 more)

### Community 18 - "src/accounts.rs"
Cohesion: 0.13
Nodes (29): account_link(), account_share(), account_stats(), accounts_bring(), accounts_dismiss(), accounts_offered(), accounts_share_choose(), add() (+21 more)

### Community 19 - "src/transcripts.rs"
Cohesion: 0.08
Nodes (52): project_dir_name(), session_dir_name(), device_names(), Entry, session_key_ok(), start(), transcript(), apply() (+44 more)

### Community 20 - "apps.rs"
Cohesion: 0.22
Nodes (19): AGY, CLAUDE, CODEX, install(), Installer, installer(), kind_of(), known_dirs() (+11 more)

### Community 21 - "claude.rs"
Cohesion: 0.10
Nodes (11): AccountDoc, Claude, clean_prompt(), CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS (+3 more)

### Community 22 - "Ctx"
Cohesion: 0.13
Nodes (37): app_install(), app_remove_copy(), app_uninstall(), app_update(), apps(), apps_latest(), discover(), item_remove() (+29 more)

### Community 23 - "cli_path/windows.rs"
Cohesion: 0.07
Nodes (20): add_and_remove_keep_every_other_code_unit(), add_entry(), check(), create(), delete(), entries(), fresh_path(), QUOTE (+12 more)

### Community 24 - "write_atomic"
Cohesion: 0.12
Nodes (20): a_settings_file_with_keys_no_longer_known_still_loads(), data_dir(), Settings, apply_hint(), enable_prompt(), prompt_files(), strip_hint(), with_hint() (+12 more)

### Community 25 - "src-tauri/src/main.rs"
Cohesion: 0.09
Nodes (30): cached(), call(), compute_page(), devtools_port(), dispatch(), fatal(), import_mcp_now(), limits_popup() (+22 more)

### Community 26 - "frb_generated.io.dart"
Cohesion: 0.03
Nodes (69): dco_decode_AnyhowException, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_c_1_answer, dco_decode_list_prim_u_8_loose, dco_decode_list_prim_u_8_strict (+61 more)

### Community 27 - "service.rs"
Cohesion: 0.06
Nodes (64): a_change_of_the_computers_settings_ends_with_a_round_whenever_anything_syncs(), a_route_is_checked_the_same_for_the_window_and_the_command_line(), a_session_resumes_in_the_folder_given_or_its_own_and_a_folder_that_is_not_there_is_refused(), a_skill_is_installed_ticked_and_linked_in_one_step_and_an_unknown_tool_is_refused_first(), activity(), alias_project(), an_mcp_server_is_saved_by_one_rule_for_the_window_and_the_command_line(), Breakdown (+56 more)

### Community 28 - "backup.rs"
Cohesion: 0.12
Nodes (36): a_backup_made_now_holds_the_transcripts_when_asked_for_or_when_the_setting_says_so(), a_failed_automatic_backup_is_tried_again_in_an_hour_not_at_every_round(), a_restore_does_not_say_who_owns_the_antigravity_login(), a_session_id_in_two_files_does_not_fail_the_backup_and_a_failed_one_leaves_no_part_file(), a_skill_file_named_outside_its_folder_is_not_restored(), another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup (+28 more)

### Community 29 - "hub.rs"
Cohesion: 0.08
Nodes (48): info(), accounts_round(), bound(), carry(), CtxOf, decrypt(), delete_phone(), encrypt() (+40 more)

### Community 30 - "peer/pairing.rs"
Cohesion: 0.12
Nodes (24): b64(), FAILURES, finish(), hello(), join(), LIVES_MS, Of, open() (+16 more)

### Community 31 - "Registry"
Cohesion: 0.08
Nodes (14): adopt_skills(), linked_dirs(), skill_repos(), unmanaged_skills(), OWN_ROUTE, Prompt, Registry, Sharing (+6 more)

### Community 32 - "dark"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 33 - "cli/src/main.rs"
Cohesion: 0.11
Nodes (29): accounts_cmd(), ack(), ask_yes(), Cli, Quota, fmt_code(), fmt_reset(), fmt_tokens() (+21 more)

### Community 34 - "Json"
Cohesion: 0.05
Nodes (39): HubCmd, Invite, Join, Leave, Status, IndexCmd, Refresh, Status (+31 more)

### Community 35 - "codex.rs"
Cohesion: 0.08
Nodes (33): transcript(), transcript_of(), parse_session(), sub_agent(), a_rollout_read_a_line_at_a_time_is_what_its_text_parses_to(), parse_lines(), parse_rollout(), parse_rollout_file() (+25 more)

### Community 36 - "terminal/windows.rs"
Cohesion: 0.08
Nodes (17): a_second_driver_is_refused_before_writing(), BRACKETED_PASTE, cancel_input(), cleanup_job(), ConsoleMode, pipe(), Relay, relay_input() (+9 more)

### Community 37 - "hub/src/tests.rs"
Cohesion: 0.13
Nodes (30): b64(), a_code_does_not_take_over_a_computer_already_here(), a_hub_upgraded_from_the_first_mailbox_version_keeps_its_mail(), a_mail_body_over_its_limit_is_refused_while_it_is_read(), a_phone_invite_is_a_computers_and_is_redeemed_once(), a_phone_token_reaches_only_its_own_mailbox(), a_phone_whose_computer_is_gone_is_refused(), a_token_is_tied_to_its_computer() (+22 more)

### Community 38 - "companion/mailbox.rs"
Cohesion: 0.05
Nodes (46): approval_binding(), answer_kept(), consume(), Decision, Ended, Reply, Silent, delete_later() (+38 more)

### Community 39 - "index.rs"
Cohesion: 0.15
Nodes (31): a_changed_file_is_re_read_by_paths_and_nothing_else_moves(), a_parse_that_lands_before_the_refresh_writes_keeps_its_numbers(), a_removed_file_drops_its_row_and_swapped_fixtures_converge(), claude_file(), computer(), ids(), local_key(), mark_open() (+23 more)

### Community 40 - "control.rs"
Cohesion: 0.07
Nodes (18): a_wrong_token_or_replayed_command_cannot_write(), ConnectionIo, Control, dpapi(), endpoint(), IO_TIMEOUT, MAX_CLIENTS, MAX_TEXT (+10 more)

### Community 41 - "hub_tests.rs"
Cohesion: 0.19
Nodes (27): accounts(), chunk(), chunks(), delete_device(), delete_transcript(), devices(), emit(), events() (+19 more)

### Community 42 - "convert.rs"
Cohesion: 0.16
Nodes (24): a_body_with_an_error_or_without_choices_is_no_answer(), an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), BILLING, deepseek_cache_hits_are_reported_apart_from_fresh_input(), failure(), interleaved_parallel_tool_calls_stay_apart(), INTROS (+16 more)

### Community 43 - "AppState"
Cohesion: 0.16
Nodes (27): AppState, open_path(), archive_now(), archive_preview(), archive_status(), autostart_set(), backup_create(), backup_delete() (+19 more)

### Community 44 - "items.rs"
Cohesion: 0.09
Nodes (43): by_id(), add_mcp(), add_prompt(), check_skill_updates(), copy_dir(), delete_skill_files(), dir_hash(), fetch_github_dir() (+35 more)

### Community 45 - "peer/tests.rs"
Cohesion: 0.19
Nodes (34): status(), pull_all(), load(), a_connection_from_an_unpaired_certificate_is_refused(), a_journal_whose_start_a_relay_no_longer_holds_is_taken_at_once_and_what_was_passed_stays_on_its_card(), a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other(), a_stranger_gets_nothing_to_try_codes_on_and_the_real_join_still_works(), a_tampered_chunk_is_skipped() (+26 more)

### Community 46 - "Db"
Cohesion: 0.10
Nodes (7): Db, the_router_log_keeps_thirty_days_and_its_readers_count_what_they_counted(), upsert_session(), apply(), record(), record_at(), tag_newer()

### Community 47 - "join.rs"
Cohesion: 0.07
Nodes (37): pem_to_der(), an_exchange_under_way_is_held_to_the_deadline(), computer(), first_answering(), GRACE, Hello, HELLO, join() (+29 more)

### Community 48 - "tauri.conf.json"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 49 - "journal.rs"
Cohesion: 0.11
Nodes (45): a_chunk_file_the_list_no_longer_names_is_removed_at_the_next_publish(), a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_file_name_from_another_computer_that_is_not_a_plain_name_is_never_opened(), a_limit_reading_goes_round_the_computers_once(), a_list_that_names_a_small_chunk_before_the_joined_one_that_covers_it_has_no_gap(), a_merged_session_and_its_tombstone(), a_publisher_that_could_not_take_the_lock_adds_its_chunk_and_joins_nothing() (+37 more)

### Community 50 - "restore.rs"
Cohesion: 0.14
Nodes (31): project_usage_follows_local_folders_and_the_remote_sessions_project(), session_key(), upsert_usage(), UsageRow, a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_source_must_be_there_and_a_restore_answers_the_welcome_back_question(), a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive() (+23 more)

### Community 51 - "vault.rs"
Cohesion: 0.07
Nodes (74): provider_target(), set_key(), provider_add(), provider_remove(), set_api_key(), new_seed(), ring_display(), seed_key() (+66 more)

### Community 52 - "companion/mod.rs"
Cohesion: 0.10
Nodes (41): Caller, Peer, Phone, account(), accounts(), accounts_of(), After, answer() (+33 more)

### Community 53 - "related_sessions.rs"
Cohesion: 0.18
Nodes (16): a_claude_sub_agent_is_a_session_of_its_own_and_its_tokens_are_counted_once(), a_claude_sub_agent_runs_while_its_parent_is_open_its_log_is_fresh_and_it_has_not_finished(), CODEX, codex_threads_and_forks_nest_under_their_parent_and_pages_count_the_top_rows(), copy_tree(), ctx(), FORK, ids() (+8 more)

### Community 54 - "esc"
Cohesion: 0.16
Nodes (35): mi(), ACK, dots(), keysRow(), mark(), phonesCard(), since(), syncCard() (+27 more)

### Community 55 - "ComputersCmd"
Cohesion: 0.07
Nodes (27): AccountsCmd, Bring, Choose, Dismiss, Link, Offered, Share, ShareItem (+19 more)

### Community 56 - "Runtime"
Cohesion: 0.11
Nodes (10): no_mdns_on_a_reachable_listener_is_an_announcement_to_try_again(), set_label(), forget(), OnEvent, peer_id(), phone_seam(), registration_took(), Runtime (+2 more)

### Community 57 - "sessions.rs"
Cohesion: 0.20
Nodes (25): opt(), s(), answer(), archive_restore(), export_markdown(), file_stamp(), needs(), project_alias() (+17 more)

### Community 58 - "Mobile companion: implementation plan"
Cohesion: 0.13
Nodes (14): Contract: actions and receipts, Contract: companion API (`/c1`, on the peer listener, phone certificates only), Contract: phone enrollment, Contract: the desktop's phone operations (WP-M1 implements, WP-M2 calls), Contract: the hub, for phones, Contract: the push relay, Decided with the plan (26 Nov 2026), Decisions already made (+6 more)

### Community 59 - "joined"
Cohesion: 0.21
Nodes (26): parse_seed(), rendezvous_of(), rendezvous_pairs(), ring_enter(), ring_show(), a_chunk_the_hub_dropped_is_not_sent_again(), a_key_travels_through_the_hub_sealed_and_a_replaced_one_wins(), a_round_with_nothing_new_writes_nothing_so_the_computers_do_not_keep_each_other_going() (+18 more)

### Community 60 - "SessionFilter"
Cohesion: 0.15
Nodes (27): arrange(), decorate(), ensure_index(), family_graph(), filter_sql(), fts_query(), graph(), group_keys() (+19 more)

### Community 61 - "recommend.rs"
Cohesion: 0.12
Nodes (22): five_hour_first_is_kept_where_the_phone_reads_it(), a_forecast_run_out_before_the_reset_is_kept(), a_used_up_window_or_a_login_to_renew_rules_an_account_out(), acct(), day_of(), duration(), five_hour_first(), FIVE_HOUR_FIRST (+14 more)

### Community 62 - "agy.rs"
Cohesion: 0.08
Nodes (18): a_conversation_is_read_again_when_its_database_moved_also_when_it_was_remembered(), ACTIVE_KEY, Agy, can_swap(), has_uuid(), live_target(), looks_like_id(), looks_nested() (+10 more)

### Community 63 - "watch.rs"
Cohesion: 0.11
Nodes (15): file_sig(), a_file_harness_manager_wrote_and_indexed_is_passed_over_until_the_tool_changes_it(), CtxOf, dirs_of(), is_quiet(), OnRefresh, QUIET, quiet() (+7 more)

### Community 64 - "bench.rs"
Cohesion: 0.13
Nodes (20): append(), claude_session(), counts(), DAY, files_of(), generate(), iso(), main() (+12 more)

### Community 65 - "mailbox_tests.rs"
Cohesion: 0.11
Nodes (67): HubJoining, DesktopPayload, pair_start(), pass(), a_backlog_stays_bounded_and_goes_with_its_enrollment(), a_correctly_signed_approval_of_another_exchange_is_refused(), a_decided_reply_is_kept_and_sent_as_decided(), a_deletion_the_hub_missed_is_kept_and_done_later_for_that_enrollment_only() (+59 more)

### Community 66 - "caddy"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 67 - "ops.rs"
Cohesion: 0.12
Nodes (17): every_operation_the_interface_calls_is_in_the_table(), Handler, NO_CHANGE, NO_LOCK, Op, op(), OPS, PAGE (+9 more)

### Community 68 - "PiLike"
Cohesion: 0.09
Nodes (8): OMP, a_models_file_that_does_not_parse_is_left_as_it_is(), entry_ts(), header(), PI, PiLike, usage_rows(), Caps

### Community 69 - "firewall.rs"
Cohesion: 0.22
Nodes (15): allow(), allow_script(), allowed_on_public_only_is_blocked_on_the_private_home_network_and_fixable(), an_allow_rule_for_private_or_any_lets_it_in_and_a_block_rule_wins(), check(), check_script(), each(), encoded() (+7 more)

### Community 70 - "jobs"
Cohesion: 0.11
Nodes (20): env, if, needs, runs-on, env, needs, outputs, runs-on (+12 more)

### Community 71 - "mdns.rs"
Cohesion: 0.13
Nodes (9): Found, FOUND, lookup(), Mdns, note(), pairing_host(), props(), TY (+1 more)

### Community 72 - "archive.rs"
Cohesion: 0.13
Nodes (46): a_big_session_idle_for_a_day_is_archived_before_its_age_and_a_small_one_is_not(), a_claude_account_is_flagged_while_nothing_copies_its_sessions_before_claude_code_deletes_them(), a_session_the_tool_lost_comes_back_from_a_backup_with_its_transcript_and_restores(), AAD, an_archived_session_is_restored_byte_for_byte_where_the_tool_looks_and_resumes_as_usual(), archivable(), archive_now(), archive_one() (+38 more)

### Community 73 - "pricing.rs"
Cohesion: 0.25
Nodes (14): a_read_of_the_price_list_gives_what_is_stored_and_never_starts_a_download(), builtin(), DAY_MS, deepseek_list_prices_are_built_in_and_beat_the_catalog(), fetch(), find(), finds_prices_across_name_forms(), load() (+6 more)

### Community 74 - "identity.rs"
Cohesion: 0.18
Nodes (8): b64(), Identity, make_cert(), PKCS8_PREFIX, pubkey(), record_ok(), unb64(), verify()

### Community 75 - "write_atomic"
Cohesion: 0.16
Nodes (17): mirror(), on(), presence_tick(), round(), device_record(), Folder, mine(), others() (+9 more)

### Community 76 - "actions.rs"
Cohesion: 0.12
Nodes (28): Action, ActionKind, Answer, Reply, Stop, Status, Accepted, AlreadyHandled (+20 more)

### Community 77 - "store.rs"
Cohesion: 0.18
Nodes (26): cut(), a_join_gives_way_to_a_publisher_that_changed_the_list_meanwhile_and_a_listed_file_that_is_gone_is_cut_again(), apply_manifest(), line(), note_gap(), publish(), threads_that_add_join_and_mend_at_once_leave_a_whole_list(), chunk_message() (+18 more)

### Community 78 - "companion/tests.rs"
Cohesion: 0.10
Nodes (54): a_cancel_for_a_replaced_attempt_never_stops_the_new_one(), a_certificate_not_made_for_its_key_or_already_in_use_is_not_enrolled(), a_change_to_the_write_ahead_log_is_a_change_to_the_transcript(), a_cursor_past_any_page_is_refused(), a_decided_pairing_stays_up_until_the_phone_has_its_answer(), a_decision_names_the_pairing_it_was_taken_on(), a_phone_paired_again_cuts_the_earlier_enrollment_and_keeps_its_receipts_apart(), a_phone_pairs_with_the_owners_approval_and_is_never_a_peer() (+46 more)

### Community 79 - "AppState"
Cohesion: 0.12
Nodes (29): computers_forget(), computers_now(), computers_pair_cancel(), computers_pair_join(), computers_pair_start(), computers_set(), computers_set_peer(), computers_status() (+21 more)

### Community 80 - "calibre.js"
Cohesion: 0.10
Nodes (24): BADGES, badgeSheet(), BANNERS, countUp(), days30, expire(), flip(), go() (+16 more)

### Community 81 - "start_phone"
Cohesion: 0.20
Nodes (7): Host, interfaces(), lan_addresses(), phone_hosts(), start(), start_phone(), a_phone_is_offered_the_lan_addresses_then_the_local_name_then_the_bare_one()

### Community 82 - "src/mailbox.rs"
Cohesion: 0.05
Nodes (59): Receipt, a_cancelled_call_leaves_no_waiter(), a_computer_clock_ahead_does_not_hide_a_withheld_snapshot(), a_page_that_makes_no_progress_ends_the_look(), a_public_or_mapped_public_peer_is_not_private(), a_slot_is_handled_once_and_only_when_it_opened(), ahead(), an_envelope_opens_only_where_it_was_written() (+51 more)

### Community 83 - "launch.rs"
Cohesion: 0.13
Nodes (14): get(), key(), new_console(), open_terminal(), Recorded, set(), sh_quote(), shell_window() (+6 more)

### Community 84 - "with"
Cohesion: 0.15
Nodes (13): with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson, node-version (+5 more)

### Community 85 - "_"
Cohesion: 0.03
Nodes (66): _, dco_decode_AnyhowException, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_c_1_answer, dco_decode_list_prim_u_8_loose (+58 more)

### Community 86 - "codex.rs"
Cohesion: 0.08
Nodes (20): base64_url_decode(), Codex, exit_code(), id_claims(), limits_mark(), limits_of(), parse_rate_limits(), reading() (+12 more)

### Community 87 - "api.rs"
Cohesion: 0.07
Nodes (43): Account, AccountOne, Accounts, Allowed, API, Computer, DayTokens, Event (+35 more)

### Community 88 - "linux"
Cohesion: 0.17
Nodes (13): HRM_CRED_PREFIX, jobs, linux, macos, test, env, runs-on, timeout-minutes (+5 more)

### Community 89 - "release.yml"
Cohesion: 0.22
Nodes (8): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, name

### Community 90 - "app/package.json"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 91 - "Value"
Cohesion: 0.17
Nodes (11): a_name_with_a_path_in_it_is_no_computers_id(), a_presence_asked_for_live_is_taken_after_the_other_clock_was_set_back_and_an_older_stored_copy_is_not(), a_record_older_than_the_one_kept_does_not_set_a_computers_name_and_incarnation_back(), learn_device(), merge(), pubkey_of(), pull(), pull_noted() (+3 more)

### Community 92 - "with"
Cohesion: 0.18
Nodes (11): with, cache, cache-dependency-path, clean, if-no-files-found, name, node-version, path (+3 more)

### Community 93 - "arc"
Cohesion: 0.22
Nodes (7): RouterCmd, Log, Models, Serve, Status, Stop, run()

### Community 94 - "result"
Cohesion: 0.19
Nodes (12): all(), of(), default_ps_registry(), detect_main_profiles(), first_run(), import_powershell(), ImportReport, dpapi_unprotect_hex() (+4 more)

### Community 95 - "push-relay/src/main.rs"
Cohesion: 0.13
Nodes (17): AUTH_FAILURES_PER_MINUTE, CLOCK_SKEW_MS, Config, fresh(), HttpResult, internal(), main(), MAX_REGISTRATIONS (+9 more)

### Community 96 - "steps"
Cohesion: 0.24
Nodes (13): steps, steps, steps, steps, steps, steps, id, if (+5 more)

### Community 97 - "env"
Cohesion: 0.13
Nodes (15): AID, ANDROID_KEY_ALIAS, ANDROID_KEY_PASSWORD, ANDROID_KEYSTORE_PASSWORD, APW, CERT, CERT_PW, DEPLOY_KEY (+7 more)

### Community 98 - "session_hooks.rs"
Cohesion: 0.42
Nodes (5): add(), claude_code_gets_the_hooks_as_settings_from_the_data_folder_and_the_account_folder_is_not_touched(), ctx(), remote_control_is_added_last_for_a_claude_subscription_account_only(), texts()

### Community 99 - "links.rs"
Cohesion: 0.13
Nodes (23): a_parent_process_that_started_after_its_child_holds_a_reused_id(), a_tie_that_would_loop_or_names_itself_or_an_unknown_session_is_refused(), an_hrm_run_started_inside_another_is_kept_once_both_sessions_are_known(), apply_journal(), born_before(), clear(), ctx(), effective() (+15 more)

### Community 100 - "sync/accounts.rs"
Cohesion: 0.13
Nodes (33): an_offered_account_is_new_the_same_another_by_its_name_or_defined_otherwise(), body(), bring(), choose(), defining(), differs(), dismiss(), dismiss_items() (+25 more)

### Community 101 - "build"
Cohesion: 0.12
Nodes (16): continue-on-error, needs, runs-on, strategy, timeout-minutes, bundles, experimental, ext (+8 more)

### Community 102 - "library.rs"
Cohesion: 0.14
Nodes (27): a_servers_values_never_travel_in_the_offer(), a_skill_file_outside_its_folder_is_refused(), a_skill_over_its_limit_travels_as_its_source_alone(), b64(), bare(), body(), bring(), bring_mcp() (+19 more)

### Community 103 - "cli_path.rs"
Cohesion: 0.22
Nodes (21): appimage_start(), desktop_exe(), dismiss_offer(), destination(), digest(), image_for(), install(), installed_cli() (+13 more)

### Community 104 - "conn.rs"
Cohesion: 0.10
Nodes (14): a_cut_connection_fails_the_read_it_waits_in_and_is_no_longer_counted(), Acceptor, closed_connections_leave_the_registry_as_new_ones_come(), connected(), current(), cut_where(), Cuttable, Flag (+6 more)

### Community 105 - "precompile_binaries.dart"
Cohesion: 0.05
Nodes (34): AritifactType, Artifact, ArtifactProvider, artifactTypeForTarget, environment, finalFileName, _get, getArtifactNames (+26 more)

### Community 106 - "src/client.rs"
Cohesion: 0.09
Nodes (14): PushHandle, a_backed_up_socket_ends_the_events_and_closes_in_bounded_time(), a_quiet_computer_that_answers_stays_connected(), a_silent_computer_ends_the_events_within_the_heartbeat(), an_oversized_event_is_refused(), ANSWER_WITHIN, Events, events_at() (+6 more)

### Community 107 - "ci.yml"
Cohesion: 0.25
Nodes (7): env, CARGO_INCREMENTAL, CARGO_PROFILE_DEV_DEBUG, CARGO_TERM_COLOR, name, permissions, contents

### Community 108 - "steps"
Cohesion: 0.32
Nodes (8): steps, steps, if, name, run, shell, uses, steps

### Community 109 - "on"
Cohesion: 0.25
Nodes (8): on, pull_request, push, workflow_call, workflow_dispatch, paths-ignore, branches, paths-ignore

### Community 110 - "hub"
Cohesion: 0.25
Nodes (8): needs, permissions, runs-on, timeout-minutes, hub, permissions, contents, packages

### Community 112 - "palette.js"
Cohesion: 0.13
Nodes (28): readUsage(), dialogOpen(), go(), loadState(), recommendedFor(), build(), choose(), draw() (+20 more)

### Community 113 - "Harness Manager UI Main HTML"
Cohesion: 0.29
Nodes (7): Antigravity Icon SVG, Claude Code Icon SVG, Codex Icon SVG, Oh My Pi Icon SVG, OpenCode Icon SVG, Pi Icon SVG, Harness Manager UI Main HTML

### Community 114 - "net.rs"
Cohesion: 0.05
Nodes (14): alerted(), ANSWER, classify(), CONNECT, MAX_ANSWER, Pinned, tcp(), tls() (+6 more)

### Community 115 - "Value"
Cohesion: 0.26
Nodes (16): c1_actions(), c1_hello(), c1_mark(), c1_requests(), finish(), hello(), now_ms(), open() (+8 more)

### Community 116 - "design.e2e.mjs"
Cohesion: 0.20
Nodes (9): ./core.js, designTests(), FIND, LIT, PAGES, PARTS, SMALL_TEXT_ALLOWED, TAB (+1 more)

### Community 117 - "mobile-host/src/main.rs"
Cohesion: 0.17
Nodes (17): b64(), client_cert(), computer(), data_dir(), host_ident(), Ident, ident_from_seed(), main() (+9 more)

### Community 118 - "macos-signing-secrets.sh"
Cohesion: 0.43
Nodes (5): MSYS2_ARG_CONV_EXCL, need_gh(), read_cert(), set_secrets(), macos-signing-secrets.sh script

### Community 119 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 120 - "bundle"
Cohesion: 0.33
Nodes (5): bundle, externalBin, macOS, signingIdentity, $schema

### Community 121 - "calibre.checkpoint.js"
Cohesion: 0.14
Nodes (35): account(), BADGES, badgeSheet(), chrome(), countdown(), countUp(), coverDial(), days30 (+27 more)

### Community 122 - "ModeSequence"
Cohesion: 0.29
Nodes (6): follows_input_mode_toggles_across_reads(), ModeSequence, Csi, Escape, Ground, Private

### Community 123 - "concurrency"
Cohesion: 0.67
Nodes (4): concurrency, cancel-in-progress, group, concurrency

### Community 124 - "env"
Cohesion: 0.50
Nodes (4): HRM_E2E_HUB, HRM_E2E_PEERS, HRM_E2E_SYNC, env

### Community 125 - "hrm-core"
Cohesion: 0.40
Nodes (6): companion-proto, hrm, hrm-app, hrm-core, hrm-push-relay, hrm-router

### Community 127 - "README.md"
Cohesion: 0.14
Nodes (12): Tool Icons README, The Hub Docker Compose Configuration, The Hub Service README, Harness Manager Architecture and Design, Antigravity, Claude Code, Codex, OpenCode (+4 more)

### Community 130 - "Harness Manager"
Cohesion: 0.14
Nodes (15): hrm(), Command line, Contributing, Example: Claude Code and Codex on a model gateway of your own, FAQ, Features, Harness Manager, How it works (+7 more)

### Community 138 - "screens-platforms.js"
Cohesion: 0.32
Nodes (11): aBack(), aHome(), android(), androidChrome(), aPermission(), m3Fab(), m3Icon(), m3Large() (+3 more)

### Community 140 - "super"
Cohesion: 0.08
Nodes (19): Ed, PhoneIdentity, PKCS8_PREFIX, the_same_secrets_give_the_same_certificate_and_keys(), b64(), random(), unb64(), approval_ok() (+11 more)

### Community 141 - "main.dart"
Cohesion: 0.05
Nodes (33): main, _answer, ask, _boot, build, c, c1, ch (+25 more)

### Community 144 - "providers.rs"
Cohesion: 0.12
Nodes (17): ALERT, Apns, apns_message(), ApnsConfig, Delivery, InvalidToken, Sent, Fcm (+9 more)

### Community 147 - "SseDecode"
Cohesion: 0.09
Nodes (12): bool, flutter_rust_bridge::for_generated::anyhow::Error, i32, RustOpaqueMoi<flutter_rust_bridge::for_generated::RustAutoOpaqueInner<C1>>, RustOpaqueMoi<flutter_rust_bridge::for_generated::RustAutoOpaqueInner<SpakeA>>, (SpakeA, String), String, u16 (+4 more)

### Community 148 - "android"
Cohesion: 0.14
Nodes (14): defaults, env, if, needs, runs-on, timeout-minutes, run, APP_REPO (+6 more)

### Community 150 - "Client"
Cohesion: 0.11
Nodes (8): Client, seg(), exchange(), handshake(), json(), request(), send(), Sender

### Community 151 - "model.rs"
Cohesion: 0.15
Nodes (13): an_account_read_later_on_another_computer_shows_that_reading(), Change, Children, Identity, Kinds, Quota, QuotaTier, Step (+5 more)

### Community 152 - "hold"
Cohesion: 0.25
Nodes (26): a_guarded_answer_holds_only_at_the_claimed_version_and_before_the_deadline(), a_hook_that_cannot_record_fails_at_once_and_the_desktop_still_answers(), a_later_event_closes_the_request_the_terminal_answered_and_a_late_answer_is_dropped(), a_permission_request_waits_for_the_apps_answer_and_prints_it_once(), a_phone_answers_a_request_only_within_300_s_of_its_opening(), a_question_is_answered_with_its_own_options_in_updated_input(), a_question_takes_the_persons_own_words_as_other(), a_question_that_asks_for_permission_is_still_a_question_and_waits_as_long_as_a_permission() (+18 more)

### Community 153 - "now_ms"
Cohesion: 0.20
Nodes (11): now_ms(), a_fast_sender_cannot_replay_when_its_rate_limit_slot_expires(), authentication_binds_the_body_method_and_time_and_rejects_concurrent_replay(), bad_auth_is_limited_across_wakes_and_deletes(), FakeProvider, legacy_duplicates_and_capacity_still_allow_rotating_an_existing_token(), only_permanent_token_rejection_removes_the_registration(), rate_limit_is_per_handle_and_leaves_unregistration_available() (+3 more)

### Community 154 - "sweep.rs"
Cohesion: 0.21
Nodes (21): import_skills(), skill_store(), takeover_skills(), is_link(), a_skill_replacement_that_stopped_halfway_is_put_right(), age_ms(), ctx(), dir_bytes() (+13 more)

### Community 155 - "LaunchSpec"
Cohesion: 0.14
Nodes (11): base_env(), ignore_ctrl_c(), LaunchSpec, resolve_program(), get_key(), key_target(), delete_api_key(), endpoint_context() (+3 more)

### Community 156 - "builder.dart"
Cohesion: 0.06
Nodes (32): androidMinSdkVersion, androidNdkVersion, androidSdkPath, build, _buildAndroidEnv, BuildConfiguration, _buildOhosEnv, _buildOptions (+24 more)

### Community 157 - "hrm-push-relay"
Cohesion: 0.11
Nodes (17): context, dockerfile, build, cap_drop, networks, read_only, restart, security_opt (+9 more)

### Community 158 - "ref_file"
Cohesion: 0.08
Nodes (15): errs, errs, grip, home, home2, perm, permD, errs (+7 more)

### Community 159 - "router_e2e.rs"
Cohesion: 0.15
Nodes (22): a_daily_cap_stops_a_routed_account_for_the_day(), a_providers_error_keeps_its_status_its_type_and_its_retry_after(), a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend(), an_api_key_account_with_its_own_endpoint_is_its_own_route_for_claude_code_and_for_codex(), anth(), bad(), body(), denied() (+14 more)

### Community 160 - "macos.rs"
Cohesion: 0.31
Nodes (8): LINK, links_only_to_an_installed_app(), OWNED, privileged_link(), set(), source(), stable_bundle(), status()

### Community 161 - "design-b/review.mjs"
Cohesion: 0.15
Nodes (7): boards, errs, live, name(), errors, shot(), still()

### Community 162 - "rust_builder/pubspec.yaml"
Cohesion: 0.06
Nodes (30): ffiPlugin, dependencies, flutter, plugin_platform_interface, description, dev_dependencies, ffi, ffigen (+22 more)

### Community 163 - "plugin.gradle"
Cohesion: 0.15
Nodes (3): CargoKitBuildTask, CargoKitExtension, CargoKitPlugin

### Community 164 - "fakeharness/src/main.rs"
Cohesion: 0.26
Nodes (14): agy(), b64url(), claude(), codex(), email(), fire_hook(), has_cred(), home() (+6 more)

### Community 165 - "pane.js"
Cohesion: 0.22
Nodes (14): readDetail(), close(), drawWithPane(), focusSelected(), inside(), listOf(), pages, paneHtml() (+6 more)

### Community 166 - "phones.rs"
Cohesion: 0.07
Nodes (53): Grants, PhonePayload, caller_of(), notify(), a_certificate_is_let_in_only_for_its_one_holder(), a_desktop_upgrade_moves_existing_secrets_and_retires_them_on_repair_or_revocation(), a_push_handle_change_belongs_to_its_enrollment(), enrolled() (+45 more)

### Community 167 - "src/push.rs"
Cohesion: 0.19
Nodes (10): Kind, Live, Needs, Registration, request_mac(), SIGNATURE, signature(), TIMESTAMP (+2 more)

### Community 168 - "Harness Manager mobile: high-fidelity design brief"
Cohesion: 0.14
Nodes (13): Approved scope (the owner kept every item of review 1), Avoid, Checkpoint 1 (do this first, then stop), Design pillars, Designer A: everything in the "What to deliver" list above, Designer B: a second set of widget variations, in Calibre, Full phase (after review 2), Harness Manager mobile: high-fidelity design brief (+5 more)

### Community 169 - "runs"
Cohesion: 0.26
Nodes (10): hook_is_live(), alive(), by_name(), cwd_of(), kill(), lineage(), Names, names_now() (+2 more)

### Community 170 - "util.dart"
Cohesion: 0.07
Nodes (25): BuildException, SourceSpanException, arguments, CommandFailedException, environment, executable, exitCode, hasHomebrewRustInPath (+17 more)

### Community 171 - "pairing.dart"
Cohesion: 0.07
Nodes (23): certDer, certPem, finish, hashCode, keyPem, open, operator, PhoneIdentity (+15 more)

### Community 172 - "options.dart"
Cohesion: 0.07
Nodes (21): cargo, CargoBuildOptions, CargokitCrateOptions, Extension on YamlMap, defaultUsePrecompiledBinaries, flags, load, _log (+13 more)

### Community 173 - "delete"
Cohesion: 0.18
Nodes (19): configure(), delete(), join(), keys_of(), leave(), leave_owed(), needs_rejoin(), normalize_url() (+11 more)

### Community 174 - "codex-analysis.md"
Cohesion: 0.20
Nodes (9): 1. Positioning, 2. UX audit, 3. The main details, 4. Recommended navigation, 5. Three design concepts, 6. First mockups, Basecamp — a playable map of projects and accounts, Daybook — a calm, project-first workspace (+1 more)

### Community 175 - "shot.mjs"
Cohesion: 0.11
Nodes (14): { chromium }, file, here, out, require, [variation, ...hashes], devDependencies, playwright-core@^1.64.1 (+6 more)

### Community 176 - "screens-onboarding.js"
Cohesion: 0.27
Nodes (7): appIcon(), code(), GRANTS, notify(), qr(), scan(), welcome()

### Community 177 - "screens-you.js"
Cohesion: 0.38
Nodes (8): customize(), group(), miniPreview(), more(), notifs(), settings(), sw(), you()

### Community 178 - "AskReceiver.kt"
Cohesion: 0.10
Nodes (8): AskReceiver, MainActivity, Results (5 runs each, ms), Run it, Set-up, Spike: from the alert to an accepted answer, What the real push test still needs, What this means for the 60 s window

### Community 179 - "screens-sessions.js"
Cohesion: 0.33
Nodes (7): EARLIER, RUNNING, session(), sessionNoControl(), sessions(), sRow(), ST

### Community 180 - "crate_hash.dart"
Cohesion: 0.08
Nodes (16): CrateInfo, fileName, load, ManifestException, message, packageName, parseManifest, toString (+8 more)

### Community 181 - "Harness Manager mobile companion"
Cohesion: 0.25
Nodes (7): 2. Registration and activation, 3. Screen and sheet inventory, 4. Widget concepts, 5. Professional gamification, 6. Open questions and release risks, Harness Manager mobile companion, What the phone may safely offer on a session

### Community 182 - "peer/client.rs"
Cohesion: 0.10
Nodes (12): a_paired_computer_is_refused_on_the_companion_api(), Peer, peers(), address_of(), candidates(), Client, is_own_listener(), Pinned (+4 more)

### Community 183 - "environment.dart"
Cohesion: 0.08
Nodes (21): configuration, darwinArchs, darwinPlatformName, Environment, _getEnv, _getEnvOptional, _getEnvPath, isDebug (+13 more)

### Community 184 - "drive.py"
Cohesion: 0.31
Nodes (7): call(), main(), notification_bounds(), now(), one(), pid(), sh()

### Community 185 - "dependencies"
Cohesion: 0.08
Nodes (24): dependencies, args, collection, convert, crypto, ed25519_edwards, github, hex (+16 more)

### Community 186 - "widgets.js"
Cohesion: 0.33
Nodes (4): FAM, gauge2(), W, wdial()

### Community 187 - "Split Time · Designer B"
Cohesion: 0.29
Nodes (6): Checkpoint 1 · Revision 1, Implementation and review questions, Reproduce the review, Scope and data, Split Time · Designer B, Three candidates considered before drawing

### Community 188 - "Shared brief: three design variations of Harness Manager"
Cohesion: 0.33
Nodes (5): Craft rules (binding), Deliverable, Seeded data (identical in all three variations; do not invent other figures), Shared brief: three design variations of Harness Manager, Verify before you report

### Community 189 - "Building Daybook into the real app: the standing brief for every phase"
Cohesion: 0.33
Nodes (5): Building Daybook into the real app: the standing brief for every phase, Report (under 250 words), Rules, The spec, The structure (12 destinations become 6)

### Community 190 - "screens-accounts.js"
Cohesion: 0.47
Nodes (4): accounts(), ACCTS, computers(), route()

### Community 191 - "Calibre widget studies — Designer B"
Cohesion: 0.33
Nodes (5): Calibre widget studies — Designer B, Choosing a face, Platform handoff, Reading the numbers, Review evidence

### Community 192 - "Community 192"
Cohesion: 0.11
Nodes (11): (), FLUTTER_RUST_BRIDGE_CODEGEN_CONTENT_HASH, FLUTTER_RUST_BRIDGE_CODEGEN_VERSION, frbgen_hm_spike_rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1(), frbgen_hm_spike_rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA(), frbgen_hm_spike_rust_arc_increment_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1(), frbgen_hm_spike_rust_arc_increment_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA(), rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1() (+3 more)

### Community 193 - "Phone push relay"
Cohesion: 0.40
Nodes (4): Owner credentials, Phone push relay, Start it, Wire contract

### Community 195 - "page.mjs"
Cohesion: 0.40
Nodes (3): head, [out, title, body], scripts

### Community 202 - "Profile"
Cohesion: 0.06
Nodes (11): Harness, ItemPaths, import_args(), model_name(), OpenCode, the_session_list_follows_the_database_also_when_it_was_remembered(), Kind, ApiKey (+3 more)

### Community 203 - "src/build_tool.dart"
Cohesion: 0.10
Nodes (13): BuildCMakeCommand, BuildCommand, BuildGradleCommand, BuildPodCommand, description, GenKeyCommand, log, name (+5 more)

### Community 204 - "dash.rs"
Cohesion: 0.18
Nodes (17): a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, BUCKETS, caps(), dashboard(), forecast(), forecasts() (+9 more)

### Community 205 - "db.rs"
Cohesion: 0.12
Nodes (17): a_session_is_found_among_the_requests_of_every_account_by_its_id(), add_column(), COLS, hook_columns(), INDEX_SCHEMA, INDEX_TRIGGERS, prefix_end(), promote_columns() (+9 more)

### Community 206 - "hm_spike/pubspec.yaml"
Cohesion: 0.09
Nodes (21): dependencies, cupertino_icons, flutter, flutter_rust_bridge, hm_spike_core, description, dev_dependencies, flutter_lints (+13 more)

### Community 207 - "AppDelegate"
Cohesion: 0.11
Nodes (6): Flutter, AppDelegate, SceneDelegate, RunnerTests, UIKit, XCTest

### Community 208 - "dart:io"
Cohesion: 0.15
Nodes (11): build, BuildCMake, userOptions, build, BuildGradle, log, userOptions, build (+3 more)

### Community 209 - "json"
Cohesion: 0.16
Nodes (7): alive(), hook(), load_runner(), log_event(), one(), run(), serve()

### Community 210 - "crate::api::pairing::PhoneIdentity"
Cohesion: 0.18
Nodes (4): crate::api::pairing::PhoneIdentity, crate::api::tls::C1Answer, FrbWrapper<C1>, FrbWrapper<SpakeA>

### Community 211 - "target.dart"
Cohesion: 0.11
Nodes (16): all, android, androidMinSdkVersion, androidTargets, buildableTargets, darwinArch, darwinPlatform, flutter (+8 more)

### Community 212 - "rustup.dart"
Cohesion: 0.11
Nodes (17): _didInstallRustSrcForNightly, _didInstallZigBuild, executablePath, _getInstalledTargets, _getInstalledToolchains, installedTargets, _installedToolchains, installRustSrcForNightly (+9 more)

### Community 214 - "Action"
Cohesion: 0.24
Nodes (6): Action, Action<'a>, Reply, Stop, encodes_paste_and_enter_independently(), write_remote_input()

### Community 215 - "android_environment.dart"
Cohesion: 0.12
Nodes (11): AndroidEnvironment, buildEnvironment, clangLinkerWrapper, installNdk, _libGccWorkaround, minSdkVersion, ndkIsInstalled, ndkVersion (+3 more)

### Community 216 - "events.rs"
Cohesion: 0.30
Nodes (6): event(), events(), Look, look(), revoked_data(), run()

### Community 217 - "Account sync"
Cohesion: 0.12
Nodes (16): Account sync, KL-10. The phone app does not fold sessions into families yet, KL-14. A computer on an older version drops the sharing choices when it saves the account list, KL-15. A hub that runs an older release does not carry accounts, KL-16. Logins and API keys never travel with an account, KL-18. Removing a secret value from a shared MCP server does not remove it on your other computers, KL-19. A computer without key sync cannot read the account offer of one that has it, KL-20. A computer on an older version stops reading the sync journal at a link you set by hand (+8 more)

### Community 218 - "PlatformGeneralizedUint8ListPtr"
Cohesion: 0.30
Nodes (12): init_app(), pde_ffi_dispatcher_primary_impl(), pde_ffi_dispatcher_sync_impl(), wire__crate__api__pairing__init_app_impl(), wire__crate__api__pairing__open_impl(), wire__crate__api__pairing__phone_identity_impl(), wire__crate__api__pairing__seal_impl(), wire__crate__api__pairing__SpakeA_finish_impl() (+4 more)

### Community 220 - "remove_cmd"
Cohesion: 0.29
Nodes (12): an_apostrophe_in_a_path_stays_inside_its_quotes(), AppInfo, Copy, each_kind_uninstalls_with_what_installed_it(), each_kind_updates_with_what_installed_it(), install_methods(), Method, ps() (+4 more)

### Community 221 - "newest"
Cohesion: 0.22
Nodes (9): check(), http(), latest(), newer(), newest(), recount(), run_version(), version_in() (+1 more)

### Community 222 - "mtls.dart"
Cohesion: 0.15
Nodes (10): c, ctx, dir, hello, main, p256, pin, _same (+2 more)

### Community 223 - "ic"
Cohesion: 0.40
Nodes (13): account(), banner(), chrome(), dial(), home(), ic(), largeTitle(), navbar() (+5 more)

### Community 224 - "var"
Cohesion: 0.24
Nodes (7): download_repo(), hrm_exe(), ensure_router(), router_is_ours(), without_inherited_std(), honoured(), var()

### Community 225 - ".spawn"
Cohesion: 0.25
Nodes (4): Attributes, command_line(), environment(), Pty

### Community 226 - "Full phase (after review 2, 26 Nov 2026)"
Cohesion: 0.17
Nodes (11): Android adaptations, Flutter mapping, Full phase (after review 2, 26 Nov 2026), Fun without noise: what was added, Not finished, or done differently, Per-screen decisions (new screens), Review 3 revisions (26 Nov 2026), Revisions to the approved screens (+3 more)

### Community 227 - "Designer A: Calibre (checkpoint 1 and the full design)"
Cohesion: 0.18
Nodes (11): 1. Calibre (picked), 2. Field ledger, 3. Almanac, Checkpoint 1, revision 1 (art-director review, 25 Nov 2026), Designer A: Calibre (checkpoint 1 and the full design), Flutter mapping (outline; full version after review), Invented for the mockups (not in data.json), Key decisions so far (+3 more)

### Community 228 - "build_pod.sh"
Cohesion: 0.18
Nodes (10): CARGOKIT_CONFIGURATION, CARGOKIT_DARWIN_ARCHS, CARGOKIT_DARWIN_PLATFORM_NAME, CARGOKIT_MANIFEST_DIR, CARGOKIT_OUTPUT_DIR, CARGOKIT_ROOT_PROJECT_DIR, CARGOKIT_TARGET_TEMP_DIR, CARGOKIT_TOOL_TEMP_DIR (+2 more)

### Community 229 - "RustLib"
Cohesion: 0.24
Nodes (5): RustLibApiImplPlatform, RustLib, RustLibApi, RustLibApiImpl, RustLibApiImplPlatform

### Community 230 - "tickRing"
Cohesion: 0.33
Nodes (10): countdown(), coverDial(), levelUp(), powerReserve(), pt(), recapImage(), resetClock(), ringArc() (+2 more)

### Community 232 - "logging.dart"
Cohesion: 0.20
Nodes (8): enableVerboseLogging, initLogging, kDoubleSeparator, kSeparator, _lastMessageWasSeparator, _log, out, prefix

### Community 234 - "pathbuf"
Cohesion: 0.21
Nodes (8): error(), init(), log_panics(), MAX, rank(), round(), SINK, write()

### Community 235 - "tag"
Cohesion: 0.25
Nodes (8): tag, on, push, workflow_dispatch, tags, description, required, inputs

### Community 236 - "next_for"
Cohesion: 0.56
Nodes (5): Acct, next_for(), recommended_for(), share(), Win

### Community 238 - "hm_spike/analysis_options.yaml"
Cohesion: 0.33
Nodes (5): analyzer, exclude, include, linter, rules

### Community 239 - "Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge"
Cohesion: 0.33
Nodes (5): Build, Results on the emulator, Size added by the Rust library, Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge, What is here

### Community 240 - "Spike: a permission decision that arrives after the terminal answered"
Cohesion: 0.33
Nodes (5): Results (each case 3 times, all runs alike), Run it, Set-up, Spike: a permission decision that arrives after the terminal answered, What it means for a phone answer that arrives after the terminal answered

### Community 241 - "Mobile companion, phase 0: what the spikes found"
Cohesion: 0.33
Nodes (5): How the app should depend on `crates/companion-proto`, Mobile companion, phase 0: what the spikes found, Risks found, The answers, To check on the Mac for iOS

### Community 242 - "Spike: mutual TLS from the phone"
Cohesion: 0.33
Nodes (5): Recommendation, Run it, Rust through the bridge, Spike: mutual TLS from the phone, What was tried

### Community 243 - "dart_cli/pubspec.yaml"
Cohesion: 0.40
Nodes (4): environment, sdk, name, publish_to

### Community 244 - "start"
Cohesion: 0.32
Nodes (3): listening(), Listener, start()

### Community 245 - "build_tool/analysis_options.yaml"
Cohesion: 0.50
Nodes (3): include, linter, rules

### Community 246 - "ProfileView"
Cohesion: 0.36
Nodes (5): add_profile(), AddRequest, list_views(), profile_view(), ProfileView

### Community 273 - "Platform"
Cohesion: 0.29
Nodes (5): Platform, Android, Ios, Register, Provider

### Community 274 - "Kind"
Cohesion: 0.25
Nodes (8): Kind, Brew, Choco, Native, Npm, Scoop, Unknown, Winget

### Community 275 - "PhonesCmd"
Cohesion: 0.40
Nodes (5): PhonesCmd, Grants, List, Pair, Revoke

### Community 276 - "request"
Cohesion: 0.36
Nodes (8): phone_expiry(), phone_view(), request(), requests_of(), new_requests(), Ask, ended_questions(), Run

### Community 278 - "Refused"
Cohesion: 0.29
Nodes (4): ConnectError, Revoked, Unreachable, Refused

### Community 279 - "ArchiveCmd"
Cohesion: 0.33
Nodes (6): ArchiveCmd, List, Now, Preview, Restore, Status

### Community 280 - "PromptCmd"
Cohesion: 0.40
Nodes (5): PromptCmd, Add, Enable, List, Show

## Knowledge Gaps
- **725 isolated node(s):** `hrm-app`, `Path`, `List`, `Show`, `Add` (+720 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2033 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **58 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ctx` connect `Ctx` to `data_safety.rs`, `util.rs`, `hooks.rs`, `router/src/lib.rs`, `listener.rs`, `secrets.rs`, `src/accounts.rs`, `src/transcripts.rs`, `claude.rs`, `write_atomic`, `src-tauri/src/main.rs`, `service.rs`, `backup.rs`, `hub.rs`, `peer/pairing.rs`, `Registry`, `cli/src/main.rs`, `codex.rs`, `terminal/windows.rs`, `companion/mailbox.rs`, `index.rs`, `control.rs`, `AppState`, `items.rs`, `peer/tests.rs`, `Db`, `journal.rs`, `restore.rs`, `vault.rs`, `companion/mod.rs`, `related_sessions.rs`, `Runtime`, `sessions.rs`, `joined`, `SessionFilter`, `recommend.rs`, `agy.rs`, `watch.rs`, `bench.rs`, `mailbox_tests.rs`, `ops.rs`, `PiLike`, `archive.rs`, `pricing.rs`, `identity.rs`, `write_atomic`, `actions.rs`, `store.rs`, `companion/tests.rs`, `AppState`, `start_phone`, `codex.rs`, `api.rs`, `Value`, `arc`, `result`, `session_hooks.rs`, `links.rs`, `sync/accounts.rs`, `library.rs`, `cli_path.rs`, `conn.rs`, `Paired`, `model.rs`, `hold`, `sweep.rs`, `LaunchSpec`, `router_e2e.rs`, `macos.rs`, `phones.rs`, `runs`, `delete`, `peer/client.rs`, `Profile`, `dash.rs`, `events.rs`, `newest`, `var`, `start`, `ProfileView`, `request`, `duration`?**
  _High betweenness centrality (0.191) - this node is a cross-community bridge._
- **Are the 22 inferred relationships involving `Ctx` (e.g. with `check()` and `recount()`) actually correct?**
  _`Ctx` has 22 INFERRED edges - model-reasoned connections that need verification._
- **What connects `hrm-app`, `Path`, `List` to the rest of the system?**
  _725 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `accounts.js` be split into smaller, more focused modules?**
  _Cohesion score 0.04233886237976218 - nodes in this community are weakly interconnected._
- **Why does `two_computers_that_tag_the_same_item_before_syncing_end_with_the_same_tags()` connect `journal.rs` to `tag`, `items.rs`?**
  _High betweenness centrality (0.020) - this node is a cross-community bridge._
- **Are the 4 inferred relationships involving `Profile` (e.g. with `import_mcp_from()` and `acct()`) actually correct?**
  _`Profile` has 4 INFERRED edges - model-reasoned connections that need verification._
- **Should `call` be split into smaller, more focused modules?**
  _Cohesion score 0.06837194337194337 - nodes in this community are weakly interconnected._