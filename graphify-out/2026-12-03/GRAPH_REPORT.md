# Graph Report - HarnessManager  (2026-12-03)

## Corpus Check
- 278 files · ~555,479 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 76 file(s) not represented in the graph (top: (none) 20, .css 11, .xml 8)

## Summary
- 6364 nodes · 17258 edges · 297 communities (212 shown, 85 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1044 edges (avg confidence: 0.82)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2c0d10a5`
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
- SessionMeta
- bench.rs
- data_safety.rs
- Cmd
- hooks.rs
- router/src/lib.rs
- secrets.rs
- data_safety.rs
- app.e2e.mjs
- router_e2e.rs
- home.js
- journal.rs
- src/transcripts.rs
- apps.rs
- LaunchSpec
- Ctx
- cli_path/windows.rs
- info
- src-tauri/src/main.rs
- claude.rs
- service.rs
- archive.rs
- join
- pairing.rs
- items.rs
- dark
- cli/src/main.rs
- Json
- path
- terminal/windows.rs
- src/tests.rs
- shared.rs
- index.rs
- control.rs
- hub_tests.rs
- frb_generated.dart
- AppState
- android_environment.dart
- peer/tests.rs
- Db
- src/mailbox.rs
- tauri.conf.json
- write_atomic
- restore.rs
- palette.js
- db.rs
- companion/mailbox.rs
- frb_generated.io.dart
- _
- json
- sessions.rs
- round
- joined
- s
- dash.rs
- sweep.rs
- join.rs
- now_ms
- mailbox_tests.rs
- caddy
- ops.rs
- pi.rs
- agy.rs
- jobs
- mdns.rs
- companion/tests.rs
- pricing.rs
- vault.rs
- identity.rs
- mcp_safety.rs
- conn.rs
- Runtime
- computers.rs
- src/identity.rs
- net.rs
- precompile_binaries.dart
- computers-page.js
- with
- api.rs
- main.dart
- SseDecode
- linux
- release.yml
- app/package.json
- phones.rs
- with
- arc
- now_ms
- src/pairing.rs
- steps
- env
- session_hooks.rs
- src/client.rs
- shot.mjs
- build
- SkillCmd
- api/pairing.rs
- push-relay/src/main.rs
- Action
- linux.rs
- ci.yml
- steps
- on
- hub
- installer-hooks-test.ps1
- providers.rs
- Harness Manager UI Main HTML
- companion/mod.rs
- recommend.rs
- design.e2e.mjs
- include
- macos-signing-secrets.sh
- default.json
- bundle
- backup.rs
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
- Harness Manager Limits Popup HTML
- calibre.checkpoint.js
- Profile
- fakeharness
- hrm-hub
- fakeharness/src/main.rs
- convert.rs
- builder.dart
- rust_builder/pubspec.yaml
- hub.rs
- calibre.js
- read_json
- util.dart
- watch.rs
- pairing.dart
- options.dart
- seal.rs
- Paired
- AskReceiver.kt
- crate_hash.dart
- Client
- now_ms
- environment.dart
- dependencies
- Community 165
- src/build_tool.dart
- Registry
- hm_spike/pubspec.yaml
- tls.rs
- Value
- Paired
- AppDelegate
- dart:io
- crate::api::pairing::PhoneIdentity
- target.dart
- rustup.dart
- hrm-push-relay
- ref_file
- events.rs
- ComputersCmd
- design-b/review.mjs
- result
- Mobile companion: implementation plan
- PlatformGeneralizedUint8ListPtr
- Harness Manager mobile: high-fidelity design brief
- listener.rs
- mtls.dart
- ic
- screens-platforms.js
- Full phase (after review 2, 26 Nov 2026)
- src/push.rs
- Designer A: Calibre (checkpoint 1 and the full design)
- build_pod.sh
- RustLib
- delete
- pathbuf
- codex-analysis.md
- tickRing
- screens-onboarding.js
- screens-you.js
- C1
- logging.dart
- pi_sessions.rs
- screens-sessions.js
- client_cert
- Harness Manager mobile companion
- Refused
- interact.mjs
- widgets.js
- Split Time · Designer B
- C1Impl
- Quota
- Shared brief: three design variations of Harness Manager
- screens-accounts.js
- Calibre widget studies — Designer B
- hm_spike/analysis_options.yaml
- Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge
- Spike: a permission decision that arrives after the terminal answered
- Mobile companion, phase 0: what the spikes found
- Spike: mutual TLS from the phone
- .spawn
- duration
- Phone push relay
- page.mjs
- dart_cli/pubspec.yaml
- HubHttp
- ConnectionIo
- Desk
- HubCmd
- Platform
- screens-requests.js
- screens-states.js
- build_tool/analysis_options.yaml
- RustLibWasmModule
- BaseWire
- sync/transcripts.rs
- usage.rs
- PromptCmd
- words.rs
- bin/build_tool.dart
- lib/build_tool.dart
- LaunchImage.imageset/README.md
- run_build_tool.sh
- mobile-host/README.md
- hm_spike_core
- mobile-spike-host
- ProjectCmd
- start_ms
- Ctx

## God Nodes (most connected - your core abstractions)
1. `Ctx` - 280 edges
2. `AppState` - 159 edges
3. `esc()` - 146 edges
4. `Profile` - 133 edges
5. `now_ms()` - 82 edges
6. `_` - 78 edges
7. `call()` - 73 edges
8. `Registry` - 70 edges
9. `s()` - 68 edges
10. `Cmd` - 66 edges

## Surprising Connections (you probably didn't know these)
- `Game history under Summaries` --references--> `recommendedFor()`  [INFERRED]
  docs/plans/mobile/PLAN.md → app/ui/home.js
- `1. Feature list` --references--> `askCard()`  [INFERRED]
  docs/mobile-2026-11/codex-consultation.md → app/ui/sessions.js
- `1. Feature list` --references--> `recommendedFor()`  [INFERRED]
  docs/mobile-2026-11/codex-consultation.md → app/ui/home.js
- `Contributing` --references--> `hrm()`  [INFERRED]
  README.md → e2e/app.e2e.mjs
- `Repository layout` --references--> `hrm()`  [INFERRED]
  README.md → e2e/app.e2e.mjs

## Import Cycles
- 1-file cycle: `crates/core/src/journal.rs -> crates/core/src/journal.rs`
- 2-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/lib.rs`
- 2-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs`
- 2-file cycle: `crates/push-relay/src/main.rs -> crates/push-relay/src/providers.rs -> crates/push-relay/src/main.rs`
- 2-file cycle: `app/ui/projects.js -> app/ui/sessions.js -> app/ui/projects.js`
- 3-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/seal.rs -> crates/companion-proto/src/lib.rs`
- 3-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs`
- 4-file cycle: `crates/companion-proto/src/join.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/join.rs`

## Communities (297 total, 85 thin omitted)

### Community 0 - "accounts.js"
Cohesion: 0.06
Nodes (91): accountRow(), acctPane(), add, agoText(), au, copyLine(), draw(), fmtTrim() (+83 more)

### Community 1 - "call"
Cohesion: 0.09
Nodes (76): addDialog(), fieldDialog(), newInProject(), refreshLimits(), refreshNow(), removeAccount(), startable(), startDialog() (+68 more)

### Community 2 - "esc"
Cohesion: 0.06
Nodes (95): readDetail(), sessionLine(), stackedChart(), tabProjects(), cdot(), nameOf(), syncOn(), acctEmail() (+87 more)

### Community 3 - "hub/src/lib.rs"
Cohesion: 0.07
Nodes (70): Addresses, After, after_auth(), AFTER_AUTH, checked_record(), chunk(), chunks(), Config (+62 more)

### Community 4 - "core.js"
Cohesion: 0.06
Nodes (64): readUsage(), show(), find, needsRedraw(), redrawSoon(), refreshed(), actions, applyTheme() (+56 more)

### Community 5 - "e2e.rs"
Cohesion: 0.10
Nodes (50): a_backup_leaves_the_transcripts_out_when_told_to_whatever_the_setting_says(), a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), a_permission_request_and_a_question_are_answered_from_the_app_and_the_terminal_answering_first_closes_them(), a_secret_left_out_of_the_arguments_is_read_from_piped_input(), a_session_hrm_run_started_reports_its_state_through_its_launch_hooks_and_one_started_elsewhere_has_none(), adding_an_antigravity_account_keeps_the_main_login(), all_text() (+42 more)

### Community 6 - "mcp.js"
Cohesion: 0.08
Nodes (47): CLI, EX, action(), patch(), S, shownTools(), view(), ic (+39 more)

### Community 7 - "SessionMeta"
Cohesion: 0.07
Nodes (25): Codex, limits_mark(), limits_of(), reading(), the_limits_are_the_newest_reading_whether_the_import_or_the_files_gave_it(), changed(), each_file_parallel(), each_file_parallel_sig() (+17 more)

### Community 8 - "bench.rs"
Cohesion: 0.14
Nodes (21): append(), claude_session(), counts(), DAY, files_of(), generate(), iso(), main() (+13 more)

### Community 9 - "data_safety.rs"
Cohesion: 0.13
Nodes (16): a_safe_name_is_one_plain_path_part_on_any_system(), adopt_shell_path(), device_name(), login_shell_path(), make_private(), NamedLock, safe_name(), since_hours() (+8 more)

### Community 10 - "Cmd"
Cohesion: 0.04
Nodes (57): Cmd, Add, Archive, Backup, Cleanup, Computers, Harnesses, Hook (+49 more)

### Community 11 - "hooks.rs"
Cohesion: 0.11
Nodes (31): a_hook_without_hrm_run_in_its_environment_records_nothing(), a_hook_writes_a_database_from_before_the_update(), APP_HEARTBEAT, app_is_present(), Ask, BASH, command(), decision() (+23 more)

### Community 12 - "router/src/lib.rs"
Cohesion: 0.11
Nodes (27): Provider, provider_presets(), Route, anthropic_call(), AppState, async_stream_like(), authorized(), Breaker (+19 more)

### Community 13 - "secrets.rs"
Cohesion: 0.07
Nodes (40): live_target(), snapshot_target(), download_repo(), a_secret_kept_as_a_file_moves_into_the_store_and_the_file_goes_once_it_reads_back(), B64, change(), check(), check_round_trips_a_probe_and_names_the_store() (+32 more)

### Community 14 - "data_safety.rs"
Cohesion: 0.07
Nodes (43): a_submodule_url_is_not_the_remote(), aliases_merge_and_rename(), git_dir(), git_root(), no_folder_has_no_repository(), normalize(), normalize_remote(), origin_url() (+35 more)

### Community 15 - "app.e2e.mjs"
Cohesion: 0.04
Nodes (40): ./accounts.js, app, appLog, bin, codeload, codeloadHits, data, dialogs (+32 more)

### Community 16 - "router_e2e.rs"
Cohesion: 0.14
Nodes (22): a_daily_cap_stops_a_routed_account_for_the_day(), a_providers_error_keeps_its_status_its_type_and_its_retry_after(), a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend(), an_api_key_account_with_its_own_endpoint_is_its_own_route_for_claude_code_and_for_codex(), anth(), bad(), body(), denied() (+14 more)

### Community 17 - "home.js"
Cohesion: 0.08
Nodes (35): scope(), setScope(), keepPage(), about(), ago(), askPanel(), change(), draw() (+27 more)

### Community 18 - "journal.rs"
Cohesion: 0.08
Nodes (62): a_chunk_file_the_list_no_longer_names_is_removed_at_the_next_publish(), a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_file_name_from_another_computer_that_is_not_a_plain_name_is_never_opened(), a_limit_reading_goes_round_the_computers_once(), a_list_that_names_a_small_chunk_before_the_joined_one_that_covers_it_has_no_gap(), a_merged_session_and_its_tombstone(), a_name_with_a_path_in_it_is_no_computers_id() (+54 more)

### Community 19 - "src/transcripts.rs"
Cohesion: 0.10
Nodes (40): project_dir_name(), session_dir_name(), decorate(), sessions(), start(), a_row_whose_names_are_not_plain_names_is_not_fetched_or_materialized(), a_session_resumes_with_another_account_of_its_tool_and_carries_what_was_added_since(), a_transcript_over_the_cap_is_skipped_and_the_folder_is_pruned_at_the_cap_with_tombstones() (+32 more)

### Community 20 - "apps.rs"
Cohesion: 0.05
Nodes (64): AGY, an_apostrophe_in_a_path_stays_inside_its_quotes(), AppInfo, check(), CLAUDE, CODEX, Copy, each_kind_uninstalls_with_what_installed_it() (+56 more)

### Community 21 - "LaunchSpec"
Cohesion: 0.13
Nodes (7): base_env(), import_args(), model_name(), OpenCode, the_session_list_follows_the_database_also_when_it_was_remembered(), LaunchSpec, resolve_program()

### Community 22 - "Ctx"
Cohesion: 0.14
Nodes (36): app_install(), app_remove_copy(), app_uninstall(), app_update(), apps(), apps_latest(), discover(), item_remove() (+28 more)

### Community 23 - "cli_path/windows.rs"
Cohesion: 0.07
Nodes (20): add_and_remove_keep_every_other_code_unit(), add_entry(), check(), create(), delete(), entries(), fresh_path(), QUOTE (+12 more)

### Community 24 - "info"
Cohesion: 0.10
Nodes (13): Peer, info(), write(), address_of(), candidates(), Client, is_own_listener(), Pinned (+5 more)

### Community 25 - "src-tauri/src/main.rs"
Cohesion: 0.10
Nodes (28): cached(), call(), compute_page(), devtools_port(), dispatch(), fatal(), import_mcp_now(), limits_popup() (+20 more)

### Community 26 - "claude.rs"
Cohesion: 0.08
Nodes (14): AccountDoc, Claude, clean_prompt(), CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS (+6 more)

### Community 27 - "service.rs"
Cohesion: 0.04
Nodes (108): Ctx, SyncReport, a_change_of_the_computers_settings_ends_with_a_round_whenever_anything_syncs(), a_project_costs_what_its_sessions_cost_on_every_computer_whatever_their_folders_are_here(), a_route_is_checked_the_same_for_the_window_and_the_command_line(), a_session_resumes_in_the_folder_given_or_its_own_and_a_folder_that_is_not_there_is_refused(), a_skill_is_installed_ticked_and_linked_in_one_step_and_an_unknown_tool_is_refused_first(), activity() (+100 more)

### Community 28 - "archive.rs"
Cohesion: 0.13
Nodes (45): a_big_session_idle_for_a_day_is_archived_before_its_age_and_a_small_one_is_not(), a_claude_account_is_flagged_while_nothing_copies_its_sessions_before_claude_code_deletes_them(), a_session_the_tool_lost_comes_back_from_a_backup_with_its_transcript_and_restores(), AAD, an_archived_session_is_restored_byte_for_byte_where_the_tool_looks_and_resumes_as_usual(), archivable(), archive_now(), archive_one() (+37 more)

### Community 29 - "join"
Cohesion: 0.29
Nodes (14): pair_start(), a_hub_never_receives_another_hubs_token(), Forget, proxy(), r4_each_hub_receives_only_its_own_token_through_a_switch(), r5_a_legacy_token_never_reaches_another_hub(), r7_a_legacy_token_asks_for_a_join_and_is_never_sent(), r7_with_phones_via_hub_off_no_phone_call_reaches_the_hub_and_sync_goes_on() (+6 more)

### Community 30 - "pairing.rs"
Cohesion: 0.10
Nodes (28): OnEvent, b64(), FAILURES, finish(), hello(), Host, join(), LIVES_MS (+20 more)

### Community 31 - "items.rs"
Cohesion: 0.11
Nodes (41): add_mcp(), adopt_skills(), apply_hint(), check_skill_updates(), copy_dir(), delete_skill_files(), dir_hash(), enable_prompt() (+33 more)

### Community 32 - "dark"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 33 - "cli/src/main.rs"
Cohesion: 0.12
Nodes (27): ack(), ask_yes(), Cli, fmt_code(), fmt_reset(), fmt_tokens(), fresh_index(), grants_text() (+19 more)

### Community 34 - "Json"
Cohesion: 0.06
Nodes (32): ArchiveCmd, List, Now, Preview, Restore, Status, IndexCmd, Refresh (+24 more)

### Community 35 - "path"
Cohesion: 0.10
Nodes (29): parse_session(), a_rollout_read_a_line_at_a_time_is_what_its_text_parses_to(), base64_url_decode(), exit_code(), id_claims(), parse_lines(), parse_rate_limits(), parse_rollout() (+21 more)

### Community 36 - "terminal/windows.rs"
Cohesion: 0.08
Nodes (16): a_second_driver_is_refused_before_writing(), BRACKETED_PASTE, cancel_input(), cleanup_job(), ConsoleMode, pipe(), Relay, relay_input() (+8 more)

### Community 37 - "src/tests.rs"
Cohesion: 0.14
Nodes (29): b64(), a_code_does_not_take_over_a_computer_already_here(), a_hub_upgraded_from_the_first_mailbox_version_keeps_its_mail(), a_mail_body_over_its_limit_is_refused_while_it_is_read(), a_phone_invite_is_a_computers_and_is_redeemed_once(), a_phone_token_reaches_only_its_own_mailbox(), a_phone_whose_computer_is_gone_is_refused(), a_token_is_tied_to_its_computer() (+21 more)

### Community 38 - "shared.rs"
Cohesion: 0.22
Nodes (16): import_skills(), sync(), sync_skills_dir(), approve_claude_key(), is_link(), link_dir(), LINKED, MirrorState (+8 more)

### Community 39 - "index.rs"
Cohesion: 0.17
Nodes (30): of(), a_changed_file_is_re_read_by_paths_and_nothing_else_moves(), a_parse_that_lands_before_the_refresh_writes_keeps_its_numbers(), a_removed_file_drops_its_row_and_swapped_fixtures_converge(), claude_file(), computer(), ids(), local_key() (+22 more)

### Community 40 - "control.rs"
Cohesion: 0.09
Nodes (12): a_wrong_token_or_replayed_command_cannot_write(), Control, dpapi(), endpoint(), IO_TIMEOUT, MAX_CLIENTS, MAX_TEXT, open() (+4 more)

### Community 41 - "hub_tests.rs"
Cohesion: 0.19
Nodes (25): chunk(), chunks(), delete_device(), delete_transcript(), devices(), emit(), events(), get_transcript() (+17 more)

### Community 42 - "frb_generated.dart"
Cohesion: 0.02
Nodes (97): apiImplConstructor, codegenVersion, crateApiPairingInitApp, crateApiPairingOpen, crateApiPairingPhoneIdentity, crateApiPairingSeal, crateApiPairingSpakeAFinish, crateApiPairingSpakeAStart (+89 more)

### Community 43 - "AppState"
Cohesion: 0.16
Nodes (27): AppState, open_path(), archive_now(), archive_preview(), archive_status(), autostart_set(), backup_create(), backup_delete() (+19 more)

### Community 44 - "android_environment.dart"
Cohesion: 0.12
Nodes (11): AndroidEnvironment, buildEnvironment, clangLinkerWrapper, installNdk, _libGccWorkaround, minSdkVersion, ndkIsInstalled, ndkVersion (+3 more)

### Community 45 - "peer/tests.rs"
Cohesion: 0.21
Nodes (31): status(), load(), a_connection_from_an_unpaired_certificate_is_refused(), a_journal_whose_start_a_relay_no_longer_holds_is_taken_at_once_and_what_was_passed_stays_on_its_card(), a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other(), a_stranger_gets_nothing_to_try_codes_on_and_the_real_join_still_works(), a_tampered_chunk_is_skipped(), a_transcript_comes_from_a_connected_peer_before_the_folder() (+23 more)

### Community 47 - "src/mailbox.rs"
Cohesion: 0.05
Nodes (57): Receipt, a_cancelled_call_leaves_no_waiter(), a_computer_clock_ahead_does_not_hide_a_withheld_snapshot(), a_page_that_makes_no_progress_ends_the_look(), a_public_or_mapped_public_peer_is_not_private(), a_slot_is_handled_once_and_only_when_it_opened(), ahead(), an_envelope_opens_only_where_it_was_written() (+49 more)

### Community 48 - "tauri.conf.json"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 49 - "write_atomic"
Cohesion: 0.23
Nodes (23): a_join_gives_way_to_a_publisher_that_changed_the_list_meanwhile_and_a_listed_file_that_is_gone_is_cut_again(), line(), publish(), threads_that_add_join_and_mend_at_once_leave_a_whole_list(), chunk_message(), chunk(), device(), dir() (+15 more)

### Community 50 - "restore.rs"
Cohesion: 0.19
Nodes (25): a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_source_must_be_there_and_a_restore_answers_the_welcome_back_question(), a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive(), adopt_needs_the_signing_key_of_that_computer(), adopt_takes_the_id_and_a_new_incarnation_and_is_refused_for_a_live_peers_id(), computer(), count() (+17 more)

### Community 51 - "palette.js"
Cohesion: 0.06
Nodes (38): chain, go(), blockCells(), blockMeter(), icon(), ICONS, MARK, METER_SAYS (+30 more)

### Community 52 - "db.rs"
Cohesion: 0.11
Nodes (21): a_merged_request_establishes_activity_even_with_a_sync_gap(), a_session_is_found_among_the_requests_of_every_account_by_its_id(), add_column(), COLS, hook_columns(), INDEX_SCHEMA, INDEX_TRIGGERS, local_day() (+13 more)

### Community 53 - "companion/mailbox.rs"
Cohesion: 0.05
Nodes (46): approval_binding(), answer_kept(), consume(), Decision, Ended, Reply, Silent, delete_later() (+38 more)

### Community 54 - "frb_generated.io.dart"
Cohesion: 0.03
Nodes (69): dco_decode_AnyhowException, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_c_1_answer, dco_decode_list_prim_u_8_loose, dco_decode_list_prim_u_8_strict (+61 more)

### Community 55 - "_"
Cohesion: 0.03
Nodes (66): _, dco_decode_AnyhowException, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_c_1_answer, dco_decode_list_prim_u_8_loose (+58 more)

### Community 56 - "json"
Cohesion: 0.07
Nodes (17): CargoKitBuildTask, CargoKitExtension, CargoKitPlugin, alive(), hook(), load_runner(), log_event(), one() (+9 more)

### Community 57 - "sessions.rs"
Cohesion: 0.22
Nodes (22): opt(), s(), answer(), archive_restore(), export_markdown(), file_stamp(), needs(), project_alias() (+14 more)

### Community 58 - "round"
Cohesion: 0.23
Nodes (13): mirror(), presence_tick(), device_record(), Folder, mine(), others(), presence(), read_manifest() (+5 more)

### Community 59 - "joined"
Cohesion: 0.18
Nodes (30): leave(), leave_owed(), normalize_url(), owed_key(), set_owed(), a_chunk_the_hub_dropped_is_not_sent_again(), a_key_travels_through_the_hub_sealed_and_a_replaced_one_wins(), a_removal_owed_on_one_hub_stays_when_another_hub_is_left_or_joined() (+22 more)

### Community 60 - "s"
Cohesion: 0.26
Nodes (19): account_stats(), add(), detail(), limits_extra(), login_cancel(), login_poll(), login_start(), login_submit() (+11 more)

### Community 61 - "dash.rs"
Cohesion: 0.20
Nodes (17): a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, BUCKETS, caps(), dashboard(), forecast(), forecasts() (+9 more)

### Community 62 - "sweep.rs"
Cohesion: 0.25
Nodes (17): a_skill_replacement_that_stopped_halfway_is_put_right(), age_ms(), ctx(), dir_bytes(), files(), hourly(), is_tmp(), leftovers_go_from_the_folders_it_writes_to_and_nothing_else_does() (+9 more)

### Community 63 - "join.rs"
Cohesion: 0.14
Nodes (19): an_exchange_under_way_is_held_to_the_deadline(), computer(), GRACE, Hello, join(), join_qr(), Joining, LONGEST_WAIT (+11 more)

### Community 64 - "now_ms"
Cohesion: 0.12
Nodes (29): Action, ActionKind, Answer, Reply, Stop, Status, Accepted, AlreadyHandled (+21 more)

### Community 65 - "mailbox_tests.rs"
Cohesion: 0.13
Nodes (57): HubJoining, DesktopPayload, pass(), a_backlog_stays_bounded_and_goes_with_its_enrollment(), a_correctly_signed_approval_of_another_exchange_is_refused(), a_decided_reply_is_kept_and_sent_as_decided(), a_deletion_the_hub_missed_is_kept_and_done_later_for_that_enrollment_only(), a_failed_enrollment_read_keeps_the_claimed_message() (+49 more)

### Community 66 - "caddy"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 67 - "ops.rs"
Cohesion: 0.15
Nodes (13): every_operation_the_interface_calls_is_in_the_table(), find(), flags(), Handler, NO_CHANGE, NO_LOCK, Op, op() (+5 more)

### Community 68 - "pi.rs"
Cohesion: 0.09
Nodes (8): OMP, a_models_file_that_does_not_parse_is_left_as_it_is(), entry_ts(), header(), PI, PiLike, usage_rows(), Caps

### Community 69 - "agy.rs"
Cohesion: 0.09
Nodes (15): a_conversation_is_read_again_when_its_database_moved_also_when_it_was_remembered(), ACTIVE_KEY, Agy, can_swap(), has_uuid(), looks_like_id(), looks_nested(), parse_usage() (+7 more)

### Community 70 - "jobs"
Cohesion: 0.11
Nodes (20): env, if, needs, runs-on, steps, env, needs, outputs (+12 more)

### Community 71 - "mdns.rs"
Cohesion: 0.14
Nodes (9): Found, FOUND, lookup(), Mdns, note(), pairing_host(), props(), TY (+1 more)

### Community 72 - "companion/tests.rs"
Cohesion: 0.10
Nodes (56): a_cancel_for_a_replaced_attempt_never_stops_the_new_one(), a_certificate_not_made_for_its_key_or_already_in_use_is_not_enrolled(), a_change_to_the_write_ahead_log_is_a_change_to_the_transcript(), a_cursor_past_any_page_is_refused(), a_decided_pairing_stays_up_until_the_phone_has_its_answer(), a_decision_names_the_pairing_it_was_taken_on(), a_paired_computer_is_refused_on_the_companion_api(), a_phone_paired_again_cuts_the_earlier_enrollment_and_keeps_its_receipts_apart() (+48 more)

### Community 73 - "pricing.rs"
Cohesion: 0.22
Nodes (13): a_read_of_the_price_list_gives_what_is_stored_and_never_starts_a_download(), builtin(), DAY_MS, deepseek_list_prices_are_built_in_and_beat_the_catalog(), fetch(), find(), finds_prices_across_name_forms(), load() (+5 more)

### Community 74 - "vault.rs"
Cohesion: 0.09
Nodes (58): provider_target(), new_seed(), ring_display(), seed_key(), a_snapshot_opens_only_as_its_own_computers_and_only_with_its_key(), aad(), account_item(), an_item_applies_only_to_its_own_account_and_a_deletion_of_one_not_here_still_clears() (+50 more)

### Community 75 - "identity.rs"
Cohesion: 0.16
Nodes (10): one_certificate_is_never_two_identities(), b64(), Identity, make_cert(), pem_to_der(), PKCS8_PREFIX, pubkey(), record_ok() (+2 more)

### Community 76 - "mcp_safety.rs"
Cohesion: 0.22
Nodes (20): a_changed_server_updates_only_its_own_keys_in_each_tools_entry(), a_list_written_by_an_older_version_moves_its_values_at_the_first_start(), a_restore_never_empties_a_value_this_computer_has(), a_sync_that_changes_nothing_does_not_write_the_tools_files(), a_value_emptied_in_an_edit_stays_empty(), a_value_not_set_on_this_computer_never_replaces_the_one_a_tool_has(), a_value_the_store_refuses_stays_in_the_list_file_and_out_of_backups(), ctx() (+12 more)

### Community 77 - "conn.rs"
Cohesion: 0.09
Nodes (17): a_cut_connection_fails_the_read_it_waits_in_and_is_no_longer_counted(), Acceptor, caller_of(), closed_connections_leave_the_registry_as_new_ones_come(), connected(), current(), cut_where(), Cuttable (+9 more)

### Community 78 - "Runtime"
Cohesion: 0.13
Nodes (8): warn(), forget(), peer_id(), phone_seam(), registration_took(), Runtime, Seam, set_peer()

### Community 79 - "computers.rs"
Cohesion: 0.18
Nodes (27): computers_forget(), computers_now(), computers_pair_cancel(), computers_pair_join(), computers_pair_start(), computers_set(), computers_set_peer(), computers_status() (+19 more)

### Community 80 - "src/identity.rs"
Cohesion: 0.12
Nodes (4): Ed, PhoneIdentity, PKCS8_PREFIX, the_same_secrets_give_the_same_certificate_and_keys()

### Community 81 - "net.rs"
Cohesion: 0.07
Nodes (17): pem_to_der(), exchange(), alerted(), ANSWER, classify(), CONNECT, handshake(), json() (+9 more)

### Community 82 - "precompile_binaries.dart"
Cohesion: 0.05
Nodes (34): AritifactType, Artifact, ArtifactProvider, artifactTypeForTarget, environment, finalFileName, _get, getArtifactNames (+26 more)

### Community 83 - "computers-page.js"
Cohesion: 0.10
Nodes (49): ago(), colorIdx(), computers(), computersStatus(), drawChip(), GRANTS, heardOn(), ACK (+41 more)

### Community 84 - "with"
Cohesion: 0.15
Nodes (13): with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson, node-version (+5 more)

### Community 85 - "api.rs"
Cohesion: 0.08
Nodes (33): Account, AccountOne, Accounts, Allowed, API, Computer, DayTokens, Hello (+25 more)

### Community 86 - "main.dart"
Cohesion: 0.05
Nodes (33): main, _answer, ask, _boot, build, c, c1, ch (+25 more)

### Community 87 - "SseDecode"
Cohesion: 0.09
Nodes (12): bool, flutter_rust_bridge::for_generated::anyhow::Error, i32, RustOpaqueMoi<flutter_rust_bridge::for_generated::RustAutoOpaqueInner<C1>>, RustOpaqueMoi<flutter_rust_bridge::for_generated::RustAutoOpaqueInner<SpakeA>>, (SpakeA, String), String, u16 (+4 more)

### Community 88 - "linux"
Cohesion: 0.17
Nodes (13): HRM_CRED_PREFIX, jobs, linux, macos, test, env, runs-on, timeout-minutes (+5 more)

### Community 89 - "release.yml"
Cohesion: 0.17
Nodes (11): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, name (+3 more)

### Community 90 - "app/package.json"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 91 - "phones.rs"
Cohesion: 0.09
Nodes (50): Grants, PhonePayload, cut(), a_desktop_upgrade_moves_existing_secrets_and_retires_them_on_repair_or_revocation(), a_push_handle_change_belongs_to_its_enrollment(), enrolled(), receipts_from_before_enrollments_had_generations_belong_to_none(), the_revoked_event_says_when_and_why() (+42 more)

### Community 92 - "with"
Cohesion: 0.18
Nodes (11): with, cache, cache-dependency-path, clean, if-no-files-found, name, node-version, path (+3 more)

### Community 93 - "arc"
Cohesion: 0.22
Nodes (7): RouterCmd, Log, Models, Serve, Status, Stop, run()

### Community 94 - "now_ms"
Cohesion: 0.26
Nodes (26): a_guarded_answer_holds_only_at_the_claimed_version_and_before_the_deadline(), a_hook_that_cannot_record_fails_at_once_and_the_desktop_still_answers(), a_later_event_closes_the_request_the_terminal_answered_and_a_late_answer_is_dropped(), a_permission_request_waits_for_the_apps_answer_and_prints_it_once(), a_phone(), a_phone_answers_a_request_only_within_300_s_of_its_opening(), a_question_is_answered_with_its_own_options_in_updated_input(), a_question_that_asks_for_permission_is_still_a_question_and_waits_as_long_as_a_permission() (+18 more)

### Community 95 - "src/pairing.rs"
Cohesion: 0.20
Nodes (10): a_wrong_code_opens_nothing_and_shows_other_words(), answer(), both_sides_derive_one_key_and_the_same_words(), check_code(), Keyed, Pairing, PairResult, parse_qr() (+2 more)

### Community 96 - "steps"
Cohesion: 0.31
Nodes (10): steps, steps, steps, steps, id, if, name, run (+2 more)

### Community 97 - "env"
Cohesion: 0.20
Nodes (10): AID, APW, CERT, CERT_PW, GITHUB_TOKEN, IDENTITY, SIGNING, TAURI_SIGNING_PRIVATE_KEY (+2 more)

### Community 98 - "session_hooks.rs"
Cohesion: 0.42
Nodes (5): add(), claude_code_gets_the_hooks_as_settings_from_the_data_folder_and_the_account_folder_is_not_touched(), ctx(), remote_control_is_added_last_for_a_claude_subscription_account_only(), texts()

### Community 99 - "src/client.rs"
Cohesion: 0.07
Nodes (21): Event, Need, Update, Changed, Needs, Other, Revoked, RunState (+13 more)

### Community 100 - "shot.mjs"
Cohesion: 0.11
Nodes (14): { chromium }, file, here, out, require, [variation, ...hashes], devDependencies, playwright-core@^1.64.1 (+6 more)

### Community 101 - "build"
Cohesion: 0.22
Nodes (9): continue-on-error, needs, runs-on, strategy, timeout-minutes, build, fail-fast, matrix (+1 more)

### Community 102 - "SkillCmd"
Cohesion: 0.25
Nodes (8): SkillCmd, Check, Disable, Enable, Import, Install, List, Remove

### Community 103 - "api/pairing.rs"
Cohesion: 0.18
Nodes (9): b64(), both_sides_agree_and_a_wrong_code_fails(), open(), phone_identity(), PhoneIdentity, PKCS8_PREFIX, seal(), SpakeA (+1 more)

### Community 104 - "push-relay/src/main.rs"
Cohesion: 0.13
Nodes (18): AUTH_FAILURES_PER_MINUTE, CLOCK_SKEW_MS, Config, fresh(), HttpResult, internal(), main(), MAX_REGISTRATIONS (+10 more)

### Community 105 - "Action"
Cohesion: 0.17
Nodes (11): Action, Action<'a>, Reply, Stop, Outcome, Busy, Closed, Sent (+3 more)

### Community 106 - "linux.rs"
Cohesion: 0.22
Nodes (21): appimage_start(), desktop_exe(), dismiss_offer(), destination(), digest(), image_for(), install(), installed_cli() (+13 more)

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

### Community 112 - "providers.rs"
Cohesion: 0.10
Nodes (21): Kind, Live, Needs, Wake, ALERT, Apns, apns_message(), Delivery (+13 more)

### Community 113 - "Harness Manager UI Main HTML"
Cohesion: 0.29
Nodes (7): Antigravity Icon SVG, Claude Code Icon SVG, Codex Icon SVG, Oh My Pi Icon SVG, OpenCode Icon SVG, Pi Icon SVG, Harness Manager UI Main HTML

### Community 114 - "companion/mod.rs"
Cohesion: 0.09
Nodes (48): Caller, Peer, Phone, account(), accounts(), accounts_of(), After, answer() (+40 more)

### Community 115 - "recommend.rs"
Cohesion: 0.12
Nodes (28): five_hour_first_is_kept_where_the_phone_reads_it(), a_forecast_run_out_before_the_reset_is_kept(), a_used_up_window_or_a_login_to_renew_rules_an_account_out(), Acct, acct(), day_of(), duration(), five_hour_first() (+20 more)

### Community 116 - "design.e2e.mjs"
Cohesion: 0.22
Nodes (8): ./core.js, designTests(), FIND, LIT, PAGES, PARTS, SMALL_TEXT_ALLOWED, TAB

### Community 117 - "include"
Cohesion: 0.29
Nodes (7): bundles, experimental, ext, os, runner, target, include

### Community 118 - "macos-signing-secrets.sh"
Cohesion: 0.43
Nodes (5): MSYS2_ARG_CONV_EXCL, need_gh(), read_cert(), set_secrets(), macos-signing-secrets.sh script

### Community 119 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 120 - "bundle"
Cohesion: 0.33
Nodes (5): bundle, externalBin, macOS, signingIdentity, $schema

### Community 121 - "backup.rs"
Cohesion: 0.12
Nodes (36): a_backup_made_now_holds_the_transcripts_when_asked_for_or_when_the_setting_says_so(), a_failed_automatic_backup_is_tried_again_in_an_hour_not_at_every_round(), a_restore_does_not_say_who_owns_the_antigravity_login(), a_session_id_in_two_files_does_not_fail_the_backup_and_a_failed_one_leaves_no_part_file(), a_skill_file_named_outside_its_folder_is_not_restored(), another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup (+28 more)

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

### Community 140 - "calibre.checkpoint.js"
Cohesion: 0.14
Nodes (35): account(), BADGES, badgeSheet(), chrome(), countdown(), countUp(), coverDial(), days30 (+27 more)

### Community 141 - "Profile"
Cohesion: 0.11
Nodes (8): all(), Harness, ItemPaths, Kind, ApiKey, Routed, Subscription, Profile

### Community 144 - "fakeharness/src/main.rs"
Cohesion: 0.26
Nodes (14): agy(), b64url(), claude(), codex(), email(), fire_hook(), has_cred(), home() (+6 more)

### Community 147 - "convert.rs"
Cohesion: 0.16
Nodes (24): a_body_with_an_error_or_without_choices_is_no_answer(), an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), BILLING, deepseek_cache_hits_are_reported_apart_from_fresh_input(), failure(), interleaved_parallel_tool_calls_stay_apart(), INTROS (+16 more)

### Community 148 - "builder.dart"
Cohesion: 0.06
Nodes (32): androidMinSdkVersion, androidNdkVersion, androidSdkPath, build, _buildAndroidEnv, BuildConfiguration, _buildOhosEnv, _buildOptions (+24 more)

### Community 149 - "rust_builder/pubspec.yaml"
Cohesion: 0.06
Nodes (30): ffiPlugin, dependencies, flutter, plugin_platform_interface, description, dev_dependencies, ffi, ffigen (+22 more)

### Community 150 - "hub.rs"
Cohesion: 0.08
Nodes (52): bound(), carry(), CtxOf, decrypt(), delete_phone(), encrypt(), fetch_transcript(), from_another() (+44 more)

### Community 151 - "calibre.js"
Cohesion: 0.10
Nodes (24): BADGES, badgeSheet(), BANNERS, countUp(), days30, expire(), flip(), go() (+16 more)

### Community 152 - "read_json"
Cohesion: 0.42
Nodes (7): default_ps_registry(), detect_main_profiles(), first_run(), import_powershell(), ImportReport, dpapi_unprotect_hex(), read_json()

### Community 153 - "util.dart"
Cohesion: 0.07
Nodes (25): BuildException, SourceSpanException, arguments, CommandFailedException, environment, executable, exitCode, hasHomebrewRustInPath (+17 more)

### Community 154 - "watch.rs"
Cohesion: 0.10
Nodes (16): a_file_harness_manager_wrote_and_indexed_is_passed_over_until_the_tool_changes_it(), a_file_written_under_a_watched_folder_is_in_the_index_within_two_seconds(), changed(), CtxOf, dirs_of(), is_quiet(), OnRefresh, QUIET (+8 more)

### Community 155 - "pairing.dart"
Cohesion: 0.07
Nodes (23): certDer, certPem, finish, hashCode, keyPem, open, operator, PhoneIdentity (+15 more)

### Community 156 - "options.dart"
Cohesion: 0.07
Nodes (21): cargo, CargoBuildOptions, CargokitCrateOptions, Extension on YamlMap, defaultUsePrecompiledBinaries, flags, load, _log (+13 more)

### Community 157 - "seal.rs"
Cohesion: 0.15
Nodes (15): b64(), random(), unb64(), approval_ok(), the_key_must_be_the_certificates_own(), a_low_order_key_is_refused(), cipher(), crate::PhoneIdentity (+7 more)

### Community 159 - "AskReceiver.kt"
Cohesion: 0.10
Nodes (8): AskReceiver, MainActivity, Results (5 runs each, ms), Run it, Set-up, Spike: from the alert to an accepted answer, What the real push test still needs, What this means for the 60 s window

### Community 160 - "crate_hash.dart"
Cohesion: 0.08
Nodes (16): CrateInfo, fileName, load, ManifestException, message, packageName, parseManifest, toString (+8 more)

### Community 162 - "now_ms"
Cohesion: 0.20
Nodes (11): now_ms(), a_fast_sender_cannot_replay_when_its_rate_limit_slot_expires(), authentication_binds_the_body_method_and_time_and_rejects_concurrent_replay(), bad_auth_is_limited_across_wakes_and_deletes(), FakeProvider, legacy_duplicates_and_capacity_still_allow_rotating_an_existing_token(), only_permanent_token_rejection_removes_the_registration(), rate_limit_is_per_handle_and_leaves_unregistration_available() (+3 more)

### Community 163 - "environment.dart"
Cohesion: 0.08
Nodes (21): configuration, darwinArchs, darwinPlatformName, Environment, _getEnv, _getEnvOptional, _getEnvPath, isDebug (+13 more)

### Community 164 - "dependencies"
Cohesion: 0.08
Nodes (24): dependencies, args, collection, convert, crypto, ed25519_edwards, github, hex (+16 more)

### Community 165 - "Community 165"
Cohesion: 0.11
Nodes (11): (), FLUTTER_RUST_BRIDGE_CODEGEN_CONTENT_HASH, FLUTTER_RUST_BRIDGE_CODEGEN_VERSION, frbgen_hm_spike_rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1(), frbgen_hm_spike_rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA(), frbgen_hm_spike_rust_arc_increment_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1(), frbgen_hm_spike_rust_arc_increment_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA(), rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1() (+3 more)

### Community 166 - "src/build_tool.dart"
Cohesion: 0.10
Nodes (13): BuildCMakeCommand, BuildCommand, BuildGradleCommand, BuildPodCommand, description, GenKeyCommand, log, name (+5 more)

### Community 167 - "Registry"
Cohesion: 0.09
Nodes (13): by_id(), add_prompt(), remove_item(), set_target(), skill_repos(), OWN_ROUTE, Prompt, Registry (+5 more)

### Community 168 - "hm_spike/pubspec.yaml"
Cohesion: 0.09
Nodes (21): dependencies, cupertino_icons, flutter, flutter_rust_bridge, hm_spike_core, description, dev_dependencies, flutter_lints (+13 more)

### Community 169 - "tls.rs"
Cohesion: 0.11
Nodes (6): against_the_spike_host(), C1, C1Answer, pem_to_der(), Pinned, PKCS8_PREFIX

### Community 170 - "Value"
Cohesion: 0.14
Nodes (22): c1_actions(), c1_hello(), c1_mark(), c1_requests(), computer(), finish(), hello(), now_ms() (+14 more)

### Community 172 - "AppDelegate"
Cohesion: 0.11
Nodes (6): Flutter, AppDelegate, SceneDelegate, RunnerTests, UIKit, XCTest

### Community 173 - "dart:io"
Cohesion: 0.15
Nodes (11): build, BuildCMake, userOptions, build, BuildGradle, log, userOptions, build (+3 more)

### Community 174 - "crate::api::pairing::PhoneIdentity"
Cohesion: 0.18
Nodes (4): crate::api::pairing::PhoneIdentity, crate::api::tls::C1Answer, FrbWrapper<C1>, FrbWrapper<SpakeA>

### Community 175 - "target.dart"
Cohesion: 0.11
Nodes (16): all, android, androidMinSdkVersion, androidTargets, buildableTargets, darwinArch, darwinPlatform, flutter (+8 more)

### Community 176 - "rustup.dart"
Cohesion: 0.11
Nodes (17): _didInstallRustSrcForNightly, _didInstallZigBuild, executablePath, _getInstalledTargets, _getInstalledToolchains, installedTargets, _installedToolchains, installRustSrcForNightly (+9 more)

### Community 177 - "hrm-push-relay"
Cohesion: 0.11
Nodes (17): context, dockerfile, build, cap_drop, networks, read_only, restart, security_opt (+9 more)

### Community 178 - "ref_file"
Cohesion: 0.11
Nodes (9): errs, errs, ph, errs, [page, name, flag], els, errs, [page, prefix = page.replace('.html', ''), flag] (+1 more)

### Community 179 - "events.rs"
Cohesion: 0.31
Nodes (6): event(), events(), Look, look(), revoked_data(), run()

### Community 180 - "ComputersCmd"
Cohesion: 0.12
Nodes (17): ComputersCmd, Forget, Join, Keys, Now, Pair, Peers, Serve (+9 more)

### Community 181 - "design-b/review.mjs"
Cohesion: 0.15
Nodes (7): boards, errs, live, name(), errors, shot(), still()

### Community 182 - "result"
Cohesion: 0.11
Nodes (14): LINK, links_only_to_an_installed_app(), OWNED, privileged_link(), set(), source(), stable_bundle(), status() (+6 more)

### Community 183 - "Mobile companion: implementation plan"
Cohesion: 0.13
Nodes (14): Contract: actions and receipts, Contract: companion API (`/c1`, on the peer listener, phone certificates only), Contract: phone enrollment, Contract: the desktop's phone operations (WP-M1 implements, WP-M2 calls), Contract: the hub, for phones, Contract: the push relay, Decided with the plan (26 Nov 2026), Decisions already made (+6 more)

### Community 184 - "PlatformGeneralizedUint8ListPtr"
Cohesion: 0.30
Nodes (12): init_app(), pde_ffi_dispatcher_primary_impl(), pde_ffi_dispatcher_sync_impl(), wire__crate__api__pairing__init_app_impl(), wire__crate__api__pairing__open_impl(), wire__crate__api__pairing__phone_identity_impl(), wire__crate__api__pairing__seal_impl(), wire__crate__api__pairing__SpakeA_finish_impl() (+4 more)

### Community 185 - "Harness Manager mobile: high-fidelity design brief"
Cohesion: 0.14
Nodes (13): Approved scope (the owner kept every item of review 1), Avoid, Checkpoint 1 (do this first, then stop), Design pillars, Designer A: everything in the "What to deliver" list above, Designer B: a second set of widget variations, in Calibre, Full phase (after review 2), Harness Manager mobile: high-fidelity design brief (+5 more)

### Community 186 - "listener.rs"
Cohesion: 0.14
Nodes (18): listening(), Arc<Ctx>, blocking(), chunk(), chunks(), hello(), hello_of(), Kept (+10 more)

### Community 187 - "mtls.dart"
Cohesion: 0.15
Nodes (10): c, ctx, dir, hello, main, p256, pin, _same (+2 more)

### Community 188 - "ic"
Cohesion: 0.40
Nodes (13): account(), banner(), chrome(), dial(), home(), ic(), largeTitle(), navbar() (+5 more)

### Community 189 - "screens-platforms.js"
Cohesion: 0.32
Nodes (11): aBack(), aHome(), android(), androidChrome(), aPermission(), m3Fab(), m3Icon(), m3Large() (+3 more)

### Community 190 - "Full phase (after review 2, 26 Nov 2026)"
Cohesion: 0.17
Nodes (11): Android adaptations, Flutter mapping, Full phase (after review 2, 26 Nov 2026), Fun without noise: what was added, Not finished, or done differently, Per-screen decisions (new screens), Review 3 revisions (26 Nov 2026), Revisions to the approved screens (+3 more)

### Community 191 - "src/push.rs"
Cohesion: 0.27
Nodes (6): Registration, request_mac(), SIGNATURE, signature(), TIMESTAMP, WAKE_PATH

### Community 192 - "Designer A: Calibre (checkpoint 1 and the full design)"
Cohesion: 0.18
Nodes (11): 1. Calibre (picked), 2. Field ledger, 3. Almanac, Checkpoint 1, revision 1 (art-director review, 25 Nov 2026), Designer A: Calibre (checkpoint 1 and the full design), Flutter mapping (outline; full version after review), Invented for the mockups (not in data.json), Key decisions so far (+3 more)

### Community 193 - "build_pod.sh"
Cohesion: 0.18
Nodes (10): CARGOKIT_CONFIGURATION, CARGOKIT_DARWIN_ARCHS, CARGOKIT_DARWIN_PLATFORM_NAME, CARGOKIT_MANIFEST_DIR, CARGOKIT_OUTPUT_DIR, CARGOKIT_ROOT_PROJECT_DIR, CARGOKIT_TARGET_TEMP_DIR, CARGOKIT_TOOL_TEMP_DIR (+2 more)

### Community 194 - "RustLib"
Cohesion: 0.24
Nodes (5): RustLibApiImplPlatform, RustLib, RustLibApi, RustLibApiImpl, RustLibApiImplPlatform

### Community 195 - "delete"
Cohesion: 0.29
Nodes (4): a_record_older_than_the_one_kept_does_not_set_a_computers_name_and_incarnation_back(), keys_of(), has_key(), target()

### Community 196 - "pathbuf"
Cohesion: 0.21
Nodes (7): error(), init(), log_panics(), MAX, rank(), round(), SINK

### Community 197 - "codex-analysis.md"
Cohesion: 0.20
Nodes (9): 1. Positioning, 2. UX audit, 3. The main details, 4. Recommended navigation, 5. Three design concepts, 6. First mockups, Basecamp — a playable map of projects and accounts, Daybook — a calm, project-first workspace (+1 more)

### Community 198 - "tickRing"
Cohesion: 0.33
Nodes (10): countdown(), coverDial(), levelUp(), powerReserve(), pt(), recapImage(), resetClock(), ringArc() (+2 more)

### Community 199 - "screens-onboarding.js"
Cohesion: 0.27
Nodes (7): appIcon(), code(), GRANTS, notify(), qr(), scan(), welcome()

### Community 200 - "screens-you.js"
Cohesion: 0.38
Nodes (8): customize(), group(), miniPreview(), more(), notifs(), settings(), sw(), you()

### Community 202 - "logging.dart"
Cohesion: 0.20
Nodes (8): enableVerboseLogging, initLogging, kDoubleSeparator, kSeparator, _lastMessageWasSeparator, _log, out, prefix

### Community 203 - "pi_sessions.rs"
Cohesion: 0.33
Nodes (9): both_tools_are_registered_with_their_homes_and_caps(), copy_tree(), ctx(), fixtures(), importing_twice_stores_every_row_once(), oh_my_pi_rows_skip_the_title_slot_and_count_model_usage(), pi_usage_rows_count_every_model_call_with_cache_and_timing(), read() (+1 more)

### Community 205 - "screens-sessions.js"
Cohesion: 0.33
Nodes (7): EARLIER, RUNNING, session(), sessionNoControl(), sessions(), sRow(), ST

### Community 206 - "client_cert"
Cohesion: 0.29
Nodes (11): b64(), client_cert(), data_dir(), host_ident(), Ident, ident_from_seed(), main(), phone_ders() (+3 more)

### Community 207 - "Harness Manager mobile companion"
Cohesion: 0.25
Nodes (7): 2. Registration and activation, 3. Screen and sheet inventory, 4. Widget concepts, 5. Professional gamification, 6. Open questions and release risks, Harness Manager mobile companion, What the phone may safely offer on a session

### Community 208 - "Refused"
Cohesion: 0.29
Nodes (4): ConnectError, Revoked, Unreachable, Refused

### Community 209 - "interact.mjs"
Cohesion: 0.29
Nodes (6): errs, grip, home, home2, perm, permD

### Community 210 - "widgets.js"
Cohesion: 0.33
Nodes (4): FAM, gauge2(), W, wdial()

### Community 211 - "Split Time · Designer B"
Cohesion: 0.29
Nodes (6): Checkpoint 1 · Revision 1, Implementation and review questions, Reproduce the review, Scope and data, Split Time · Designer B, Three candidates considered before drawing

### Community 213 - "Quota"
Cohesion: 0.29
Nodes (4): an_account_read_later_on_another_computer_shows_that_reading(), Quota, QuotaTier, a_limit_window_whose_reset_time_passed_is_empty()

### Community 214 - "Shared brief: three design variations of Harness Manager"
Cohesion: 0.33
Nodes (5): Craft rules (binding), Deliverable, Seeded data (identical in all three variations; do not invent other figures), Shared brief: three design variations of Harness Manager, Verify before you report

### Community 215 - "screens-accounts.js"
Cohesion: 0.47
Nodes (4): accounts(), ACCTS, computers(), route()

### Community 216 - "Calibre widget studies — Designer B"
Cohesion: 0.33
Nodes (5): Calibre widget studies — Designer B, Choosing a face, Platform handoff, Reading the numbers, Review evidence

### Community 217 - "hm_spike/analysis_options.yaml"
Cohesion: 0.33
Nodes (5): analyzer, exclude, include, linter, rules

### Community 218 - "Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge"
Cohesion: 0.33
Nodes (5): Build, Results on the emulator, Size added by the Rust library, Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge, What is here

### Community 219 - "Spike: a permission decision that arrives after the terminal answered"
Cohesion: 0.33
Nodes (5): Results (each case 3 times, all runs alike), Run it, Set-up, Spike: a permission decision that arrives after the terminal answered, What it means for a phone answer that arrives after the terminal answered

### Community 220 - "Mobile companion, phase 0: what the spikes found"
Cohesion: 0.33
Nodes (5): How the app should depend on `crates/companion-proto`, Mobile companion, phase 0: what the spikes found, Risks found, The answers, To check on the Mac for iOS

### Community 221 - "Spike: mutual TLS from the phone"
Cohesion: 0.33
Nodes (5): Recommendation, Run it, Rust through the bridge, Spike: mutual TLS from the phone, What was tried

### Community 222 - ".spawn"
Cohesion: 0.25
Nodes (4): Attributes, command_line(), environment(), Pty

### Community 223 - "duration"
Cohesion: 0.31
Nodes (3): new_requests(), notify(), wake_url()

### Community 224 - "Phone push relay"
Cohesion: 0.40
Nodes (4): Owner credentials, Phone push relay, Start it, Wire contract

### Community 226 - "page.mjs"
Cohesion: 0.40
Nodes (3): head, [out, title, body], scripts

### Community 227 - "dart_cli/pubspec.yaml"
Cohesion: 0.40
Nodes (4): environment, sdk, name, publish_to

### Community 231 - "HubCmd"
Cohesion: 0.40
Nodes (5): HubCmd, Invite, Join, Leave, Status

### Community 232 - "Platform"
Cohesion: 0.50
Nodes (4): Platform, Android, Ios, Register

### Community 235 - "build_tool/analysis_options.yaml"
Cohesion: 0.50
Nodes (3): include, linter, rules

### Community 238 - "sync/transcripts.rs"
Cohesion: 0.11
Nodes (21): session_key(), upsert_session(), apply(), Entry, record(), record_at(), session_key_ok(), tag_newer() (+13 more)

### Community 239 - "usage.rs"
Cohesion: 0.46
Nodes (6): home(), requests(), today(), usage(), usage_csv(), use_next_prefer()

### Community 240 - "PromptCmd"
Cohesion: 0.40
Nodes (5): PromptCmd, Add, Enable, List, Show

### Community 294 - "ProjectCmd"
Cohesion: 0.40
Nodes (5): ProjectCmd, List, Merge, Rename, Reset

### Community 295 - "start_ms"
Cohesion: 0.50
Nodes (5): a_hook_entry_outlasts_its_window_and_the_desktop_waits_as_long_as_it_is_set_to(), hook_is_live(), start_run(), alive(), start_ms()

### Community 296 - "Ctx"
Cohesion: 0.60
Nodes (3): router(), serve(), serve_on()

## Knowledge Gaps
- **712 isolated node(s):** `./accounts.js`, `./sessions.js`, `./limits.js`, `./computers.js`, `./restore.js` (+707 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1980 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **85 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `two_computers_that_tag_the_same_item_before_syncing_end_with_the_same_tags()` connect `journal.rs` to `release.yml`, `shared.rs`?**
  _High betweenness centrality (0.025) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `Profile` (e.g. with `import_mcp_from()` and `own_plain()`) actually correct?**
  _`Profile` has 3 INFERRED edges - model-reasoned connections that need verification._
- **What connects `./accounts.js`, `./sessions.js`, `./limits.js` to the rest of the system?**
  _712 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `accounts.js` be split into smaller, more focused modules?**
  _Cohesion score 0.05971173644474949 - nodes in this community are weakly interconnected._
- **Why does `tags` connect `release.yml` to `journal.rs`?**
  _High betweenness centrality (0.025) - this node is a cross-community bridge._
- **Are the 60 inferred relationships involving `now_ms()` (e.g. with `act()` and `ask_gone()`) actually correct?**
  _`now_ms()` has 60 INFERRED edges - model-reasoned connections that need verification._
- **Should `call` be split into smaller, more focused modules?**
  _Cohesion score 0.09001367989056087 - nodes in this community are weakly interconnected._