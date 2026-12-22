# Graph Report - HarnessManager  (2026-12-10)

## Corpus Check
- 286 files · ~606,302 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 81 file(s) not represented in the graph (top: (none) 20, .css 11, .jsonl 8)

## Summary
- 6663 nodes · 18964 edges · 271 communities (213 shown, 58 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1189 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `ab51ab7e`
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
- shared.rs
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
- mcp_safety.rs
- esc
- ComputersCmd
- Runtime
- tls.rs
- Mobile companion: implementation plan
- joined
- src/identity.rs
- recommend.rs
- agy.rs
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
- .result
- api.rs
- linux
- release.yml
- app/package.json
- src/pairing.rs
- with
- arc
- terminal.rs
- push-relay/src/main.rs
- steps
- env
- session_hooks.rs
- links.rs
- sync/accounts.rs
- build
- library.rs
- result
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
- write_mcp_file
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
- pi_sessions.rs
- now_ms
- now_ms
- sweep.rs
- LaunchSpec
- builder.dart
- hrm-push-relay
- ref_file
- router_e2e.rs
- HubCmd
- design-b/review.mjs
- rust_builder/pubspec.yaml
- plugin.gradle
- ProjectCmd
- pane.js
- phones.rs
- src/push.rs
- Harness Manager mobile: high-fidelity design brief
- Arc<Ctx>
- util.dart
- pairing.dart
- options.dart
- hub.rs
- codex-analysis.md
- shot.mjs
- screens-onboarding.js
- screens-you.js
- AskReceiver.kt
- screens-sessions.js
- crate_hash.dart
- Harness Manager mobile companion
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
- Action
- android_environment.dart
- events.rs
- Account sync
- PlatformGeneralizedUint8ListPtr
- mtls.dart
- ic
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
- C1Impl
- hm_spike/analysis_options.yaml
- Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge
- Spike: a permission decision that arrives after the terminal answered
- Mobile companion, phase 0: what the spikes found
- Spike: mutual TLS from the phone
- dart_cli/pubspec.yaml
- start
- build_tool/analysis_options.yaml
- write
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
- duration
- Refused
- ArchiveCmd
- Desk

## God Nodes (most connected - your core abstractions)
1. `Ctx` - 884 edges
2. `AppState` - 174 edges
3. `esc()` - 166 edges
4. `Profile` - 143 edges
5. `now_ms()` - 103 edges
6. `Registry` - 88 edges
7. `call()` - 81 edges
8. `_` - 78 edges
9. `s()` - 76 edges
10. `icon()` - 75 edges

## Surprising Connections (you probably didn't know these)
- `Game history under Summaries` --references--> `recommendedFor()`  [INFERRED]
  docs/plans/mobile/PLAN.md → app/ui/home.js
- `Phase 1: foundation and shell` --references--> `drawChip()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/computers.js
- `Phase 7: removed` --references--> `syncChoices()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/computers.js
- `Phase 1: foundation and shell` --references--> `drawPins()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/core.js
- `Phase 3: Sessions, the session page, Projects folded into Sessions` --references--> `redirectOld()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/core.js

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

## Communities (271 total, 58 thin omitted)

### Community 0 - "accounts.js"
Cohesion: 0.04
Nodes (151): accountRow(), acctOrder, acctPane(), add, agoText(), atOf(), au, barChart() (+143 more)

### Community 1 - "call"
Cohesion: 0.06
Nodes (107): addDialog(), bringDialog(), fieldDialog(), INTRO_TOOLS, introOf(), LIVE_TOOLS, loginQueue(), newInProject() (+99 more)

### Community 2 - "esc"
Cohesion: 0.05
Nodes (108): rangeSeg(), sessionLine(), cdot(), nameOf(), syncOn(), acctEmail(), drawPins(), groupHtml() (+100 more)

### Community 3 - "hub/src/lib.rs"
Cohesion: 0.07
Nodes (74): accounts(), Addresses, After, after_auth(), AFTER_AUTH, checked_record(), chunk(), chunks() (+66 more)

### Community 4 - "core.js"
Cohesion: 0.05
Nodes (69): readUsage(), find, needsRedraw(), redrawSoon(), refreshed(), actions, applyTheme(), badge() (+61 more)

### Community 5 - "e2e.rs"
Cohesion: 0.10
Nodes (52): a_backup_leaves_the_transcripts_out_when_told_to_whatever_the_setting_says(), a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), a_permission_request_and_a_question_are_answered_from_the_app_and_the_terminal_answering_first_closes_them(), a_secret_left_out_of_the_arguments_is_read_from_piped_input(), a_session_hrm_run_started_reports_its_state_through_its_launch_hooks_and_one_started_elsewhere_has_none(), adding_an_antigravity_account_keeps_the_main_login(), all_text() (+44 more)

### Community 6 - "mcp.js"
Cohesion: 0.07
Nodes (56): CLI, EX, card(), action(), chain, patch(), S, shownTools() (+48 more)

### Community 7 - "frb_generated.dart"
Cohesion: 0.02
Nodes (97): apiImplConstructor, codegenVersion, crateApiPairingInitApp, crateApiPairingOpen, crateApiPairingPhoneIdentity, crateApiPairingSeal, crateApiPairingSpakeAFinish, crateApiPairingSpakeAStart (+89 more)

### Community 8 - "data_safety.rs"
Cohesion: 0.07
Nodes (44): a_backup_brings_back_a_lost_skill_and_the_list_and_keeps_the_state_before(), a_half_written_claude_json_is_left_alone(), a_limit_window_whose_reset_time_passed_is_empty(), a_name_that_differs_only_in_letter_case_is_the_same_account(), a_prompt_enabled_with_the_hrm_block_on_is_written_with_it_and_never_saved_with_it(), a_reply_logged_in_parts_gets_its_first_token_time_and_speed(), a_router_from_another_build_is_not_kept(), a_second_claude_account_starts_when_the_main_settings_cannot_be_mirrored() (+36 more)

### Community 9 - "util.rs"
Cohesion: 0.13
Nodes (14): a_capped_read_stops_at_the_cap(), a_safe_name_is_one_plain_path_part_on_any_system(), adopt_shell_path(), device_name(), login_shell_path(), make_private(), NamedLock, since_hours() (+6 more)

### Community 10 - "Cmd"
Cohesion: 0.03
Nodes (58): Cmd, Add, Archive, Backup, Cleanup, Computers, Harnesses, Hook (+50 more)

### Community 11 - "hooks.rs"
Cohesion: 0.09
Nodes (61): a_guarded_answer_holds_only_at_the_claimed_version_and_before_the_deadline(), a_hook_entry_outlasts_its_window_and_the_desktop_waits_as_long_as_it_is_set_to(), a_hook_that_cannot_record_fails_at_once_and_the_desktop_still_answers(), a_hook_without_hrm_run_in_its_environment_records_nothing(), a_hook_writes_a_database_from_before_the_update(), a_later_event_closes_the_request_the_terminal_answered_and_a_late_answer_is_dropped(), a_permission_request_waits_for_the_apps_answer_and_prints_it_once(), a_phone() (+53 more)

### Community 12 - "router/src/lib.rs"
Cohesion: 0.11
Nodes (30): Provider, provider_presets(), Route, anthropic_call(), AppState, async_stream_like(), authorized(), Breaker (+22 more)

### Community 13 - "api/pairing.rs"
Cohesion: 0.19
Nodes (9): b64(), both_sides_agree_and_a_wrong_code_fails(), open(), phone_identity(), PhoneIdentity, PKCS8_PREFIX, seal(), SpakeA (+1 more)

### Community 14 - "data_safety.rs"
Cohesion: 0.22
Nodes (13): a_submodule_url_is_not_the_remote(), aliases_merge_and_rename(), git_dir(), git_root(), no_folder_has_no_repository(), normalize_remote(), origin_url(), ports_and_at_signs_in_paths_do_not_split_a_repository() (+5 more)

### Community 15 - "app.e2e.mjs"
Cohesion: 0.04
Nodes (45): ./accounts.js, app, appLog, archiveGroup(), bin, click(), codeload, codeloadHits (+37 more)

### Community 16 - "listener.rs"
Cohesion: 0.21
Nodes (15): accounts(), blocking(), chunk(), chunks(), hello(), hello_of(), Kept, kept() (+7 more)

### Community 17 - "secrets.rs"
Cohesion: 0.08
Nodes (28): a_secret_kept_as_a_file_moves_into_the_store_and_the_file_goes_once_it_reads_back(), B64, change(), check(), check_round_trips_a_probe_and_names_the_store(), delete_older(), delete_prefix(), DOWN (+20 more)

### Community 18 - "src/accounts.rs"
Cohesion: 0.15
Nodes (30): account_link(), account_share(), account_stats(), accounts_bring(), accounts_dismiss(), accounts_offered(), accounts_share_choose(), add() (+22 more)

### Community 19 - "src/transcripts.rs"
Cohesion: 0.08
Nodes (51): project_dir_name(), session_dir_name(), device_names(), start(), transcript_from_peers(), carry(), carry_to(), carry_with_cap() (+43 more)

### Community 20 - "apps.rs"
Cohesion: 0.09
Nodes (48): AGY, an_apostrophe_in_a_path_stays_inside_its_quotes(), AppInfo, check(), CLAUDE, CODEX, Copy, each_kind_uninstalls_with_what_installed_it() (+40 more)

### Community 21 - "claude.rs"
Cohesion: 0.07
Nodes (23): AccountDoc, Claude, clean_prompt(), CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS (+15 more)

### Community 22 - "Ctx"
Cohesion: 0.11
Nodes (41): app_install(), app_remove_copy(), app_uninstall(), app_update(), apps(), apps_latest(), discover(), item_remove() (+33 more)

### Community 23 - "cli_path/windows.rs"
Cohesion: 0.07
Nodes (20): add_and_remove_keep_every_other_code_unit(), add_entry(), check(), create(), delete(), entries(), fresh_path(), QUOTE (+12 more)

### Community 24 - "shared.rs"
Cohesion: 0.22
Nodes (13): relink(), approve_claude_key(), link_dir(), LINKED, MirrorState, read_obj(), relink_copies(), remove_link() (+5 more)

### Community 25 - "src-tauri/src/main.rs"
Cohesion: 0.11
Nodes (28): cached(), call(), compute_page(), devtools_port(), dispatch(), fatal(), import_mcp_now(), limits_popup() (+20 more)

### Community 26 - "frb_generated.io.dart"
Cohesion: 0.03
Nodes (69): dco_decode_AnyhowException, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_c_1_answer, dco_decode_list_prim_u_8_loose, dco_decode_list_prim_u_8_strict (+61 more)

### Community 27 - "service.rs"
Cohesion: 0.04
Nodes (110): open_elsewhere(), hrm_exe(), kill(), provider_target(), a_change_of_the_computers_settings_ends_with_a_round_whenever_anything_syncs(), a_project_costs_what_its_sessions_cost_on_every_computer_whatever_their_folders_are_here(), a_route_is_checked_the_same_for_the_window_and_the_command_line(), a_session_resumes_in_the_folder_given_or_its_own_and_a_folder_that_is_not_there_is_refused() (+102 more)

### Community 28 - "backup.rs"
Cohesion: 0.12
Nodes (34): a_backup_made_now_holds_the_transcripts_when_asked_for_or_when_the_setting_says_so(), a_failed_automatic_backup_is_tried_again_in_an_hour_not_at_every_round(), a_restore_does_not_say_who_owns_the_antigravity_login(), a_session_id_in_two_files_does_not_fail_the_backup_and_a_failed_one_leaves_no_part_file(), a_skill_file_named_outside_its_folder_is_not_restored(), another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup (+26 more)

### Community 29 - "hub.rs"
Cohesion: 0.16
Nodes (18): accounts_round(), bound(), carry(), decrypt(), encrypt(), fetch_transcript(), Hub, note() (+10 more)

### Community 30 - "peer/pairing.rs"
Cohesion: 0.11
Nodes (27): OnEvent, b64(), FAILURES, finish(), hello(), Host, join(), LIVES_MS (+19 more)

### Community 31 - "Registry"
Cohesion: 0.11
Nodes (6): by_id(), add_prompt(), import_mcp(), Registry, Target, mcp_target()

### Community 32 - "dark"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 33 - "cli/src/main.rs"
Cohesion: 0.10
Nodes (29): accounts_cmd(), ack(), ask_yes(), Cli, Quota, fmt_code(), fmt_reset(), fmt_tokens() (+21 more)

### Community 34 - "Json"
Cohesion: 0.05
Nodes (40): IndexCmd, Refresh, Status, Json, McpCmd, Add, Disable, Enable (+32 more)

### Community 35 - "codex.rs"
Cohesion: 0.05
Nodes (49): transcript(), parse_session(), sub_agent(), a_rollout_read_a_line_at_a_time_is_what_its_text_parses_to(), base64_url_decode(), Codex, exit_code(), id_claims() (+41 more)

### Community 36 - "terminal/windows.rs"
Cohesion: 0.08
Nodes (11): a_second_driver_is_refused_before_writing(), BRACKETED_PASTE, cancel_input(), follows_input_mode_toggles_across_reads(), pipe(), Relay, relay_output(), TICK (+3 more)

### Community 37 - "hub/src/tests.rs"
Cohesion: 0.06
Nodes (36): Client, is_own_listener(), Pinned, Proven, reach(), Via, b64(), a_code_does_not_take_over_a_computer_already_here() (+28 more)

### Community 38 - "companion/mailbox.rs"
Cohesion: 0.05
Nodes (48): stored(), answer_kept(), consume(), Decision, Ended, Reply, Silent, delete_later() (+40 more)

### Community 39 - "index.rs"
Cohesion: 0.08
Nodes (46): of(), a_changed_file_is_re_read_by_paths_and_nothing_else_moves(), a_parse_that_lands_before_the_refresh_writes_keeps_its_numbers(), a_removed_file_drops_its_row_and_swapped_fixtures_converge(), claude_file(), computer(), ids(), local_key() (+38 more)

### Community 40 - "control.rs"
Cohesion: 0.08
Nodes (11): a_wrong_token_or_replayed_command_cannot_write(), ConnectionIo, Control, dpapi(), endpoint(), IO_TIMEOUT, MAX_CLIENTS, MAX_TEXT (+3 more)

### Community 41 - "hub_tests.rs"
Cohesion: 0.19
Nodes (27): accounts(), chunk(), chunks(), delete_device(), delete_transcript(), devices(), emit(), events() (+19 more)

### Community 42 - "convert.rs"
Cohesion: 0.16
Nodes (24): a_body_with_an_error_or_without_choices_is_no_answer(), an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), BILLING, deepseek_cache_hits_are_reported_apart_from_fresh_input(), failure(), interleaved_parallel_tool_calls_stay_apart(), INTROS (+16 more)

### Community 43 - "AppState"
Cohesion: 0.12
Nodes (28): open_cmd(), open_path(), archive_now(), archive_preview(), archive_status(), autostart_set(), backup_create(), backup_delete() (+20 more)

### Community 44 - "items.rs"
Cohesion: 0.11
Nodes (38): add_mcp(), adopt_skills(), apply_hint(), check_skill_updates(), copy_dir(), delete_skill_files(), dir_hash(), enable_prompt() (+30 more)

### Community 45 - "peer/tests.rs"
Cohesion: 0.18
Nodes (35): a_paired_computer_is_refused_on_the_companion_api(), peers(), status(), pull_all(), load(), a_connection_from_an_unpaired_certificate_is_refused(), a_journal_whose_start_a_relay_no_longer_holds_is_taken_at_once_and_what_was_passed_stays_on_its_card(), a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other() (+27 more)

### Community 47 - "join.rs"
Cohesion: 0.11
Nodes (23): an_exchange_under_way_is_held_to_the_deadline(), computer(), first_answering(), GRACE, Hello, HELLO, join(), join_any() (+15 more)

### Community 48 - "tauri.conf.json"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 49 - "journal.rs"
Cohesion: 0.07
Nodes (63): a_chunk_file_the_list_no_longer_names_is_removed_at_the_next_publish(), a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_file_name_from_another_computer_that_is_not_a_plain_name_is_never_opened(), a_limit_reading_goes_round_the_computers_once(), a_list_that_names_a_small_chunk_before_the_joined_one_that_covers_it_has_no_gap(), a_merged_session_and_its_tombstone(), a_presence_asked_for_live_is_taken_after_the_other_clock_was_set_back_and_an_older_stored_copy_is_not() (+55 more)

### Community 50 - "restore.rs"
Cohesion: 0.11
Nodes (36): create(), session_key(), upsert_session(), upsert_usage(), UsageRow, a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_source_must_be_there_and_a_restore_answers_the_welcome_back_question() (+28 more)

### Community 51 - "vault.rs"
Cohesion: 0.08
Nodes (69): new_seed(), ring_display(), seal(), seed_key(), a_key_for_an_account_made_apart_under_the_same_name_is_shown_as_not_here_and_never_marked_applied(), a_snapshot_opens_only_as_its_own_computers_and_only_with_its_key(), a_tie_another_computer_won_is_written_here_too(), aad() (+61 more)

### Community 52 - "companion/mod.rs"
Cohesion: 0.09
Nodes (46): Caller, Peer, Phone, account(), accounts(), After, answer(), AT_COMPUTER (+38 more)

### Community 53 - "mcp_safety.rs"
Cohesion: 0.11
Nodes (36): a_changed_server_updates_only_its_own_keys_in_each_tools_entry(), a_list_written_by_an_older_version_moves_its_values_at_the_first_start(), a_restore_never_empties_a_value_this_computer_has(), a_sync_that_changes_nothing_does_not_write_the_tools_files(), a_value_emptied_in_an_edit_stays_empty(), a_value_not_set_on_this_computer_never_replaces_the_one_a_tool_has(), a_value_the_store_refuses_stays_in_the_list_file_and_out_of_backups(), ctx() (+28 more)

### Community 54 - "esc"
Cohesion: 0.13
Nodes (39): introFields(), mi(), ACK, dots(), keysRow(), mark(), phonesCard(), since() (+31 more)

### Community 55 - "ComputersCmd"
Cohesion: 0.07
Nodes (27): AccountsCmd, Bring, Choose, Dismiss, Link, Offered, Share, ShareItem (+19 more)

### Community 56 - "Runtime"
Cohesion: 0.11
Nodes (9): no_mdns_on_a_reachable_listener_is_an_announcement_to_try_again(), set_label(), forget(), peer_id(), phone_seam(), registration_took(), Runtime, Seam (+1 more)

### Community 57 - "tls.rs"
Cohesion: 0.11
Nodes (6): against_the_spike_host(), C1, C1Answer, pem_to_der(), Pinned, PKCS8_PREFIX

### Community 58 - "Mobile companion: implementation plan"
Cohesion: 0.13
Nodes (14): Contract: actions and receipts, Contract: companion API (`/c1`, on the peer listener, phone certificates only), Contract: phone enrollment, Contract: the desktop's phone operations (WP-M1 implements, WP-M2 calls), Contract: the hub, for phones, Contract: the push relay, Decided with the plan (26 Nov 2026), Decisions already made (+6 more)

### Community 59 - "joined"
Cohesion: 0.22
Nodes (25): rendezvous_of(), rendezvous_pairs(), ring_enter(), ring_show(), a_chunk_the_hub_dropped_is_not_sent_again(), a_key_travels_through_the_hub_sealed_and_a_replaced_one_wins(), a_round_with_nothing_new_writes_nothing_so_the_computers_do_not_keep_each_other_going(), a_second_computer_with_the_admin_token_does_not_make_a_ring_of_its_own() (+17 more)

### Community 60 - "src/identity.rs"
Cohesion: 0.13
Nodes (4): Ed, PhoneIdentity, PKCS8_PREFIX, the_same_secrets_give_the_same_certificate_and_keys()

### Community 61 - "recommend.rs"
Cohesion: 0.09
Nodes (32): accounts_of(), window_hours(), five_hour_first_is_kept_where_the_phone_reads_it(), a_forecast_run_out_before_the_reset_is_kept(), a_used_up_window_or_a_login_to_renew_rules_an_account_out(), Acct, acct(), day_of() (+24 more)

### Community 62 - "agy.rs"
Cohesion: 0.09
Nodes (13): ACTIVE_KEY, Agy, has_uuid(), looks_like_id(), looks_nested(), parse_usage(), proto_strings(), read_steps() (+5 more)

### Community 64 - "bench.rs"
Cohesion: 0.13
Nodes (20): append(), claude_session(), counts(), DAY, files_of(), generate(), iso(), main() (+12 more)

### Community 65 - "mailbox_tests.rs"
Cohesion: 0.11
Nodes (66): HubJoining, DesktopPayload, pair_start(), pass(), a_backlog_stays_bounded_and_goes_with_its_enrollment(), a_correctly_signed_approval_of_another_exchange_is_refused(), a_decided_reply_is_kept_and_sent_as_decided(), a_deletion_the_hub_missed_is_kept_and_done_later_for_that_enrollment_only() (+58 more)

### Community 66 - "caddy"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 67 - "ops.rs"
Cohesion: 0.12
Nodes (17): every_operation_the_interface_calls_is_in_the_table(), Handler, NO_CHANGE, NO_LOCK, Op, op(), OPS, PAGE (+9 more)

### Community 68 - "PiLike"
Cohesion: 0.10
Nodes (6): OMP, PI, PiLike, Caps, normalize(), walk_files_sig()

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
Cohesion: 0.12
Nodes (47): a_big_session_idle_for_a_day_is_archived_before_its_age_and_a_small_one_is_not(), a_claude_account_is_flagged_while_nothing_copies_its_sessions_before_claude_code_deletes_them(), a_session_the_tool_lost_comes_back_from_a_backup_with_its_transcript_and_restores(), AAD, an_archived_session_is_restored_byte_for_byte_where_the_tool_looks_and_resumes_as_usual(), archivable(), archive_now(), archive_one() (+39 more)

### Community 73 - "pricing.rs"
Cohesion: 0.23
Nodes (14): a_read_of_the_price_list_gives_what_is_stored_and_never_starts_a_download(), builtin(), DAY_MS, deepseek_list_prices_are_built_in_and_beat_the_catalog(), fetch(), find(), finds_prices_across_name_forms(), load() (+6 more)

### Community 74 - "identity.rs"
Cohesion: 0.18
Nodes (8): b64(), Identity, make_cert(), PKCS8_PREFIX, pubkey(), record_ok(), unb64(), verify()

### Community 75 - "write_atomic"
Cohesion: 0.17
Nodes (18): mirror(), on(), presence_tick(), round(), folder(), device_record(), Folder, mine() (+10 more)

### Community 76 - "actions.rs"
Cohesion: 0.11
Nodes (26): Action, ActionKind, Answer, Reply, Stop, Status, Accepted, AlreadyHandled (+18 more)

### Community 77 - "store.rs"
Cohesion: 0.18
Nodes (27): a_join_gives_way_to_a_publisher_that_changed_the_list_meanwhile_and_a_listed_file_that_is_gone_is_cut_again(), a_name_with_a_path_in_it_is_no_computers_id(), apply_manifest(), learn_device(), note_gap(), pubkey_of(), publish(), threads_that_add_join_and_mend_at_once_leave_a_whole_list() (+19 more)

### Community 78 - "companion/tests.rs"
Cohesion: 0.12
Nodes (45): a_cancel_for_a_replaced_attempt_never_stops_the_new_one(), a_certificate_not_made_for_its_key_or_already_in_use_is_not_enrolled(), a_change_to_the_write_ahead_log_is_a_change_to_the_transcript(), a_cursor_past_any_page_is_refused(), a_decided_pairing_stays_up_until_the_phone_has_its_answer(), a_decision_names_the_pairing_it_was_taken_on(), a_desktop_upgrade_moves_existing_secrets_and_retires_them_on_repair_or_revocation(), a_phone_paired_again_cuts_the_earlier_enrollment_and_keeps_its_receipts_apart() (+37 more)

### Community 79 - "AppState"
Cohesion: 0.09
Nodes (55): computers_forget(), computers_now(), computers_pair_cancel(), computers_pair_join(), computers_pair_start(), computers_set(), computers_set_peer(), computers_status() (+47 more)

### Community 80 - "calibre.js"
Cohesion: 0.10
Nodes (24): BADGES, badgeSheet(), BANNERS, countUp(), days30, expire(), flip(), go() (+16 more)

### Community 81 - "start_phone"
Cohesion: 0.19
Nodes (6): interfaces(), lan_addresses(), phone_hosts(), PhoneHost, start_phone(), a_phone_is_offered_the_lan_addresses_then_the_local_name_then_the_bare_one()

### Community 82 - "src/mailbox.rs"
Cohesion: 0.06
Nodes (52): Receipt, a_cancelled_call_leaves_no_waiter(), a_computer_clock_ahead_does_not_hide_a_withheld_snapshot(), a_page_that_makes_no_progress_ends_the_look(), a_public_or_mapped_public_peer_is_not_private(), a_slot_is_handled_once_and_only_when_it_opened(), ahead(), an_envelope_opens_only_where_it_was_written() (+44 more)

### Community 83 - "launch.rs"
Cohesion: 0.11
Nodes (18): download_repo(), get(), key(), new_console(), open_terminal(), Recorded, resolve_program(), set() (+10 more)

### Community 84 - "with"
Cohesion: 0.15
Nodes (13): with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson, node-version (+5 more)

### Community 85 - "_"
Cohesion: 0.03
Nodes (66): _, dco_decode_AnyhowException, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_c_1_answer, dco_decode_list_prim_u_8_loose (+58 more)

### Community 86 - ".result"
Cohesion: 0.16
Nodes (10): approval_binding(), fetched_refusal(), hub_qr(), HubHttp, join_hub(), join_hub_qr(), now_ms(), parse_hub_qr() (+2 more)

### Community 87 - "api.rs"
Cohesion: 0.06
Nodes (35): Account, AccountOne, Accounts, Allowed, API, Computer, DayTokens, Family (+27 more)

### Community 88 - "linux"
Cohesion: 0.17
Nodes (13): HRM_CRED_PREFIX, jobs, linux, macos, test, env, runs-on, timeout-minutes (+5 more)

### Community 89 - "release.yml"
Cohesion: 0.22
Nodes (8): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, name

### Community 90 - "app/package.json"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 91 - "src/pairing.rs"
Cohesion: 0.21
Nodes (10): a_wrong_code_opens_nothing_and_shows_other_words(), answer(), both_sides_derive_one_key_and_the_same_words(), check_code(), Keyed, Pairing, parse_qr(), qr() (+2 more)

### Community 92 - "with"
Cohesion: 0.18
Nodes (11): with, cache, cache-dependency-path, clean, if-no-files-found, name, node-version, path (+3 more)

### Community 93 - "arc"
Cohesion: 0.22
Nodes (7): RouterCmd, Log, Models, Serve, Status, Stop, run()

### Community 94 - "terminal.rs"
Cohesion: 0.28
Nodes (6): send(), reply(), stop(), stopped(), run_shim(), SHIM_COMMAND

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
Cohesion: 0.10
Nodes (27): a_parent_process_that_started_after_its_child_holds_a_reused_id(), a_tie_that_would_loop_or_names_itself_or_an_unknown_session_is_refused(), an_hrm_run_started_inside_another_is_kept_once_both_sessions_are_known(), apply_journal(), born_before(), clear(), ctx(), effective() (+19 more)

### Community 100 - "sync/accounts.rs"
Cohesion: 0.13
Nodes (32): Sharing, an_offered_account_is_new_the_same_another_by_its_name_or_defined_otherwise(), body(), bring(), choose(), defining(), differs(), dismiss() (+24 more)

### Community 101 - "build"
Cohesion: 0.12
Nodes (16): continue-on-error, needs, runs-on, strategy, timeout-minutes, bundles, experimental, ext (+8 more)

### Community 102 - "library.rs"
Cohesion: 0.13
Nodes (28): Prompt, a_servers_values_never_travel_in_the_offer(), a_skill_file_outside_its_folder_is_refused(), a_skill_over_its_limit_travels_as_its_source_alone(), b64(), bare(), body(), bring() (+20 more)

### Community 103 - "result"
Cohesion: 0.08
Nodes (39): appimage_start(), desktop_exe(), dismiss_offer(), destination(), digest(), image_for(), install(), installed_cli() (+31 more)

### Community 104 - "conn.rs"
Cohesion: 0.10
Nodes (14): a_cut_connection_fails_the_read_it_waits_in_and_is_no_longer_counted(), Acceptor, closed_connections_leave_the_registry_as_new_ones_come(), connected(), current(), cut_where(), Cuttable, Flag (+6 more)

### Community 105 - "precompile_binaries.dart"
Cohesion: 0.05
Nodes (34): AritifactType, Artifact, ArtifactProvider, artifactTypeForTarget, environment, finalFileName, _get, getArtifactNames (+26 more)

### Community 106 - "src/client.rs"
Cohesion: 0.07
Nodes (21): Event, Need, Update, Changed, Needs, Other, Revoked, RunState (+13 more)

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
Nodes (26): dialogOpen(), go(), recommendedFor(), build(), choose(), draw(), fire(), hint() (+18 more)

### Community 113 - "Harness Manager UI Main HTML"
Cohesion: 0.29
Nodes (7): Antigravity Icon SVG, Claude Code Icon SVG, Codex Icon SVG, Oh My Pi Icon SVG, OpenCode Icon SVG, Pi Icon SVG, Harness Manager UI Main HTML

### Community 114 - "net.rs"
Cohesion: 0.07
Nodes (16): pem_to_der(), exchange(), alerted(), ANSWER, classify(), CONNECT, handshake(), json() (+8 more)

### Community 115 - "write_mcp_file"
Cohesion: 0.21
Nodes (14): from_entry(), import_mcp_all(), import_mcp_from(), localized(), merge_json(), merge_toml(), owned_keys(), to_agy() (+6 more)

### Community 116 - "design.e2e.mjs"
Cohesion: 0.20
Nodes (9): ./core.js, designTests(), FIND, LIT, PAGES, PARTS, SMALL_TEXT_ALLOWED, TAB (+1 more)

### Community 117 - "mobile-host/src/main.rs"
Cohesion: 0.08
Nodes (34): b64(), c1_actions(), c1_hello(), c1_mark(), c1_requests(), client_cert(), computer(), data_dir() (+26 more)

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
Cohesion: 0.40
Nodes (5): ModeSequence, Csi, Escape, Ground, Private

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
Cohesion: 0.15
Nodes (15): b64(), random(), unb64(), approval_ok(), the_key_must_be_the_certificates_own(), a_low_order_key_is_refused(), cipher(), crate::PhoneIdentity (+7 more)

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

### Community 151 - "pi_sessions.rs"
Cohesion: 0.33
Nodes (9): both_tools_are_registered_with_their_homes_and_caps(), copy_tree(), ctx(), fixtures(), importing_twice_stores_every_row_once(), oh_my_pi_rows_skip_the_title_slot_and_count_model_usage(), pi_usage_rows_count_every_model_call_with_cache_and_timing(), read() (+1 more)

### Community 152 - "now_ms"
Cohesion: 0.22
Nodes (20): act(), a_merged_request_establishes_activity_even_with_a_sync_gap(), a_phones_reply_and_stop_are_refused_and_answers_still_work(), a_push_handle_change_belongs_to_its_enrollment(), a_request_older_than_300_s_is_not_a_phones_to_answer(), a_request_that_timed_out_reads_expired_and_an_old_receipt_is_gone(), act_now(), an_action_whose_outcome_was_never_written_reads_unknown_and_is_not_sent_again() (+12 more)

### Community 153 - "now_ms"
Cohesion: 0.20
Nodes (11): now_ms(), a_fast_sender_cannot_replay_when_its_rate_limit_slot_expires(), authentication_binds_the_body_method_and_time_and_rejects_concurrent_replay(), bad_auth_is_limited_across_wakes_and_deletes(), FakeProvider, legacy_duplicates_and_capacity_still_allow_rotating_an_existing_token(), only_permanent_token_rejection_removes_the_registration(), rate_limit_is_per_handle_and_leaves_unregistration_available() (+3 more)

### Community 154 - "sweep.rs"
Cohesion: 0.25
Nodes (18): is_link(), a_skill_replacement_that_stopped_halfway_is_put_right(), age_ms(), ctx(), dir_bytes(), files(), hourly(), is_tmp() (+10 more)

### Community 155 - "LaunchSpec"
Cohesion: 0.09
Nodes (22): base_env(), a_models_file_that_does_not_parse_is_left_as_it_is(), default_ps_registry(), detect_main_profiles(), first_run(), import_powershell(), ImportReport, ignore_ctrl_c() (+14 more)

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
Cohesion: 0.14
Nodes (22): a_daily_cap_stops_a_routed_account_for_the_day(), a_providers_error_keeps_its_status_its_type_and_its_retry_after(), a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend(), an_api_key_account_with_its_own_endpoint_is_its_own_route_for_claude_code_and_for_codex(), anth(), bad(), body(), denied() (+14 more)

### Community 160 - "HubCmd"
Cohesion: 0.40
Nodes (5): HubCmd, Invite, Join, Leave, Status

### Community 161 - "design-b/review.mjs"
Cohesion: 0.15
Nodes (7): boards, errs, live, name(), errors, shot(), still()

### Community 162 - "rust_builder/pubspec.yaml"
Cohesion: 0.06
Nodes (30): ffiPlugin, dependencies, flutter, plugin_platform_interface, description, dev_dependencies, ffi, ffigen (+22 more)

### Community 163 - "plugin.gradle"
Cohesion: 0.15
Nodes (3): CargoKitBuildTask, CargoKitExtension, CargoKitPlugin

### Community 164 - "ProjectCmd"
Cohesion: 0.40
Nodes (5): ProjectCmd, List, Merge, Rename, Reset

### Community 165 - "pane.js"
Cohesion: 0.24
Nodes (12): close(), drawWithPane(), focusSelected(), inside(), listOf(), pages, paneHtml(), paneOf() (+4 more)

### Community 166 - "phones.rs"
Cohesion: 0.08
Nodes (47): Grants, PhonePayload, caller_of(), cut(), a_certificate_is_let_in_only_for_its_one_holder(), one_certificate_is_never_two_identities(), add(), add_as() (+39 more)

### Community 167 - "src/push.rs"
Cohesion: 0.19
Nodes (10): Kind, Live, Needs, Registration, request_mac(), SIGNATURE, signature(), TIMESTAMP (+2 more)

### Community 168 - "Harness Manager mobile: high-fidelity design brief"
Cohesion: 0.14
Nodes (13): Approved scope (the owner kept every item of review 1), Avoid, Checkpoint 1 (do this first, then stop), Design pillars, Designer A: everything in the "What to deliver" list above, Designer B: a second set of widget variations, in Calibre, Full phase (after review 2), Harness Manager mobile: high-fidelity design brief (+5 more)

### Community 170 - "util.dart"
Cohesion: 0.07
Nodes (25): BuildException, SourceSpanException, arguments, CommandFailedException, environment, executable, exitCode, hasHomebrewRustInPath (+17 more)

### Community 171 - "pairing.dart"
Cohesion: 0.07
Nodes (23): certDer, certPem, finish, hashCode, keyPem, open, operator, PhoneIdentity (+15 more)

### Community 172 - "options.dart"
Cohesion: 0.07
Nodes (21): cargo, CargoBuildOptions, CargokitCrateOptions, Extension on YamlMap, defaultUsePrecompiledBinaries, flags, load, _log (+13 more)

### Community 173 - "hub.rs"
Cohesion: 0.09
Nodes (48): configure(), CtxOf, delete_phone(), from_another(), has_ring(), invite(), join(), leave() (+40 more)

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
Nodes (9): Harness, ItemPaths, import_args(), model_name(), OpenCode, the_session_list_follows_the_database_also_when_it_was_remembered(), RunningConsole, Profile (+1 more)

### Community 203 - "src/build_tool.dart"
Cohesion: 0.10
Nodes (13): BuildCMakeCommand, BuildCommand, BuildGradleCommand, BuildPodCommand, description, GenKeyCommand, log, name (+5 more)

### Community 204 - "dash.rs"
Cohesion: 0.16
Nodes (19): a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, BUCKETS, caps(), dashboard(), forecast(), forecasts() (+11 more)

### Community 205 - "db.rs"
Cohesion: 0.15
Nodes (15): add_column(), COLS, hook_columns(), INDEX_SCHEMA, INDEX_TRIGGERS, promote_columns(), QUOTA_KEEP_MS, quota_known() (+7 more)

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
Cohesion: 0.17
Nodes (11): Action, Action<'a>, Reply, Stop, Outcome, Busy, Closed, Sent (+3 more)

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

### Community 222 - "mtls.dart"
Cohesion: 0.15
Nodes (10): c, ctx, dir, hello, main, p256, pin, _same (+2 more)

### Community 223 - "ic"
Cohesion: 0.40
Nodes (13): account(), banner(), chrome(), dial(), home(), ic(), largeTitle(), navbar() (+5 more)

### Community 225 - ".spawn"
Cohesion: 0.15
Nodes (9): Attributes, cleanup_job(), command_line(), ConsoleMode, environment(), Pty, relay_input(), run() (+1 more)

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
Cohesion: 0.19
Nodes (10): error(), file(), info(), init(), log_panics(), MAX, rank(), round() (+2 more)

### Community 235 - "tag"
Cohesion: 0.25
Nodes (8): tag, on, push, workflow_dispatch, tags, description, required, inputs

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

### Community 246 - "write"
Cohesion: 0.23
Nodes (9): can_swap(), live_target(), snapshot_target(), unix_antigravity_runs_as_its_main_account_alone(), read(), read_moving(), wide(), write() (+1 more)

### Community 273 - "Platform"
Cohesion: 0.29
Nodes (5): Platform, Android, Ios, Register, Provider

### Community 277 - "duration"
Cohesion: 0.27
Nodes (4): new_requests(), notify(), wake_url(), Run

### Community 278 - "Refused"
Cohesion: 0.29
Nodes (4): ConnectError, Revoked, Unreachable, Refused

### Community 279 - "ArchiveCmd"
Cohesion: 0.33
Nodes (6): ArchiveCmd, List, Now, Preview, Restore, Status

## Knowledge Gaps
- **726 isolated node(s):** `hrm-app`, `Path`, `List`, `Show`, `Add` (+721 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2034 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **58 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ctx` connect `Ctx` to `data_safety.rs`, `util.rs`, `hooks.rs`, `router/src/lib.rs`, `listener.rs`, `src/accounts.rs`, `src/transcripts.rs`, `apps.rs`, `duration`, `claude.rs`, `Paired`, `now_ms`, `src-tauri/src/main.rs`, `shared.rs`, `LaunchSpec`, `backup.rs`, `service.rs`, `sweep.rs`, `Registry`, `hub.rs`, `cli/src/main.rs`, `peer/pairing.rs`, `codex.rs`, `terminal/windows.rs`, `hub/src/tests.rs`, `companion/mailbox.rs`, `phones.rs`, `index.rs`, `control.rs`, `router_e2e.rs`, `AppState`, `items.rs`, `hub.rs`, `Db`, `peer/tests.rs`, `journal.rs`, `restore.rs`, `vault.rs`, `companion/mod.rs`, `mcp_safety.rs`, `Runtime`, `joined`, `recommend.rs`, `agy.rs`, `bench.rs`, `mailbox_tests.rs`, `ops.rs`, `PiLike`, `archive.rs`, `pricing.rs`, `Profile`, `write_atomic`, `actions.rs`, `dash.rs`, `companion/tests.rs`, `AppState`, `store.rs`, `identity.rs`, `start_phone`, `api.rs`, `events.rs`, `arc`, `.spawn`, `session_hooks.rs`, `links.rs`, `sync/accounts.rs`, `library.rs`, `result`, `conn.rs`, `pathbuf`, `write_mcp_file`, `start`, `write`, `pi_sessions.rs`?**
  _High betweenness centrality (0.184) - this node is a cross-community bridge._
- **Are the 22 inferred relationships involving `Ctx` (e.g. with `check()` and `recount()`) actually correct?**
  _`Ctx` has 22 INFERRED edges - model-reasoned connections that need verification._
- **What connects `hrm-app`, `Path`, `List` to the rest of the system?**
  _726 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `accounts.js` be split into smaller, more focused modules?**
  _Cohesion score 0.04218362282878412 - nodes in this community are weakly interconnected._
- **Why does `_` connect `_` to `RustLib`, `pairing.dart`, `RustLibWasmModule`, `BaseWire`, `frb_generated.io.dart`, `mtls.dart`?**
  _High betweenness centrality (0.024) - this node is a cross-community bridge._
- **Are the 4 inferred relationships involving `Profile` (e.g. with `import_mcp_from()` and `acct()`) actually correct?**
  _`Profile` has 4 INFERRED edges - model-reasoned connections that need verification._
- **Should `call` be split into smaller, more focused modules?**
  _Cohesion score 0.06417499637838621 - nodes in this community are weakly interconnected._