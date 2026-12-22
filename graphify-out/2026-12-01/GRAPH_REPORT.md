# Graph Report - HarnessManager  (2026-12-01)

## Corpus Check
- 138 files · ~300,552 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 26 file(s) not represented in the graph (top: .css 9, (none) 5, .woff2 3)

## Summary
- 3650 nodes · 11218 edges · 148 communities (121 shown, 27 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 681 edges (avg confidence: 0.79)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `4c2af928`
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
- hub.rs
- data_safety.rs
- data_safety.rs
- Cmd
- hooks.rs
- router/src/lib.rs
- Agy
- pathbuf
- app.e2e.mjs
- listener.rs
- secrets.rs
- journal.rs
- src/transcripts.rs
- apps.rs
- post_msg
- Ctx
- cli_path/windows.rs
- client.rs
- src-tauri/src/main.rs
- claude.rs
- service.rs
- backup.rs
- hub.rs
- pairing.rs
- Registry
- dark
- cli/src/main.rs
- Json
- codex.rs
- terminal/windows.rs
- src/tests.rs
- agy.rs
- index.rs
- control.rs
- hub_tests.rs
- convert.rs
- AppState
- items.rs
- peer/tests.rs
- Db
- delete
- tauri.conf.json
- write_atomic
- restore.rs
- palette.js
- db.rs
- mcp_safety.rs
- esc
- reach
- warn
- s
- round
- Profile
- routing.js
- dash.rs
- sweep.rs
- sync/transcripts.rs
- vault.rs
- caddy
- bench.rs
- PiLike
- run
- jobs
- mdns.rs
- archive.rs
- pricing.rs
- write_atomic
- identity.rs
- router_e2e.rs
- ComputersCmd
- Runtime
- computers.rs
- McpCmd
- Quota
- Session recovery: checks with the real tools
- with
- here
- items.rs
- start
- linux
- release.yml
- app/package.json
- open
- with
- arc
- Paired
- steps
- env
- session_hooks.rs
- exec
- e2e/package.json
- build
- SkillCmd
- linux.rs
- terminal.rs
- ci.yml
- steps
- on
- hub
- installer-hooks-test.ps1
- Harness Manager UI Main HTML
- design.e2e.mjs
- include
- macos-signing-secrets.sh
- default.json
- bundle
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
- registry.rs
- fakeharness
- hrm-hub
- Codex
- pi_sessions.rs
- profile_view
- valid_name
- record
- os

## God Nodes (most connected - your core abstractions)
1. `Ctx` - 671 edges
2. `AppState` - 150 edges
3. `esc()` - 135 edges
4. `Profile` - 133 edges
5. `Registry` - 70 edges
6. `call()` - 68 edges
7. `Cmd` - 64 edges
8. `s()` - 60 edges
9. `SessionMeta` - 58 edges
10. `now_ms()` - 57 edges

## Surprising Connections (you probably didn't know these)
- `Contributing` --references--> `hrm()`  [INFERRED]
  README.md → e2e/app.e2e.mjs
- `Repository layout` --references--> `hrm()`  [INFERRED]
  README.md → e2e/app.e2e.mjs
- `two_computers_that_tag_the_same_item_before_syncing_end_with_the_same_tags()` --references--> `tags`  [INFERRED]
  crates/core/src/journal.rs → .github/workflows/release.yml
- `state_of()` --calls--> `s()`  [INFERRED]
  crates/core/src/hooks.rs → app/src-tauri/src/main.rs
- `a_session_or_transcript_whose_names_are_not_plain_names_is_not_merged()` --calls--> `s()`  [INFERRED]
  crates/core/src/journal.rs → app/src-tauri/src/main.rs

## Import Cycles
- 1-file cycle: `crates/core/src/journal.rs -> crates/core/src/journal.rs`
- 2-file cycle: `app/ui/projects.js -> app/ui/sessions.js -> app/ui/projects.js`
- 4-file cycle: `crates/core/src/ctx.rs -> crates/core/src/registry.rs -> crates/core/src/secrets.rs -> crates/core/src/sync/peer/store.rs -> crates/core/src/ctx.rs`

## Communities (148 total, 27 thin omitted)

### Community 0 - "accounts.js"
Cohesion: 0.04
Nodes (111): accountRow(), acctPane(), add, agoText(), au, copyLine(), draw(), fmtTrim() (+103 more)

### Community 1 - "call"
Cohesion: 0.08
Nodes (83): addDialog(), fieldDialog(), newInProject(), refreshLimits(), refreshNow(), removeAccount(), startable(), startDialog() (+75 more)

### Community 2 - "esc"
Cohesion: 0.06
Nodes (87): readDetail(), sessionLine(), stackedChart(), tabProjects(), cdot(), computers(), drawChip(), nameOf() (+79 more)

### Community 3 - "hub/src/lib.rs"
Cohesion: 0.09
Nodes (47): Addresses, checked_record(), chunk(), chunks(), Config, delete_device(), delete_transcript(), devices() (+39 more)

### Community 4 - "core.js"
Cohesion: 0.06
Nodes (60): find, needsRedraw(), redrawSoon(), refreshed(), actions, applyTheme(), badge(), clearNotice() (+52 more)

### Community 5 - "e2e.rs"
Cohesion: 0.10
Nodes (49): a_backup_leaves_the_transcripts_out_when_told_to_whatever_the_setting_says(), a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), a_permission_request_and_a_question_are_answered_from_the_app_and_the_terminal_answering_first_closes_them(), a_secret_left_out_of_the_arguments_is_read_from_piped_input(), a_session_hrm_run_started_reports_its_state_through_its_launch_hooks_and_one_started_elsewhere_has_none(), adding_an_antigravity_account_keeps_the_main_login(), all_text() (+41 more)

### Community 6 - "mcp.js"
Cohesion: 0.08
Nodes (48): CLI, EX, action(), patch(), S, shownTools(), view(), firstRun() (+40 more)

### Community 7 - "hub.rs"
Cohesion: 0.13
Nodes (33): configure(), info(), CtxOf, from_another(), has_ring(), invite(), join(), keys_of() (+25 more)

### Community 8 - "data_safety.rs"
Cohesion: 0.06
Nodes (51): error(), file(), init(), log_panics(), MAX, rank(), round(), SINK (+43 more)

### Community 9 - "data_safety.rs"
Cohesion: 0.13
Nodes (15): a_capped_read_stops_at_the_cap(), a_safe_name_is_one_plain_path_part_on_any_system(), adopt_shell_path(), device_name(), login_shell_path(), make_private(), NamedLock, safe_name() (+7 more)

### Community 10 - "Cmd"
Cohesion: 0.04
Nodes (55): Cmd, Add, Archive, Backup, Cleanup, Computers, Harnesses, Hook (+47 more)

### Community 11 - "hooks.rs"
Cohesion: 0.09
Nodes (44): data_dir(), a_hook_without_hrm_run_in_its_environment_records_nothing(), a_later_event_closes_the_request_the_terminal_answered_and_a_late_answer_is_dropped(), a_permission_request_waits_for_the_apps_answer_and_prints_it_once(), a_question_is_answered_with_its_own_options_in_updated_input(), a_question_that_asks_for_permission_is_still_a_question_and_waits_as_long_as_a_permission(), a_stale_heartbeat_skips_both_holds_and_releases_an_open_hold(), answer() (+36 more)

### Community 12 - "router/src/lib.rs"
Cohesion: 0.11
Nodes (30): Provider, provider_presets(), Route, anthropic_call(), AppState, async_stream_like(), authorized(), Breaker (+22 more)

### Community 13 - "Agy"
Cohesion: 0.14
Nodes (4): a_conversation_is_read_again_when_its_database_moved_also_when_it_was_remembered(), Agy, read_steps(), summaries()

### Community 14 - "pathbuf"
Cohesion: 0.11
Nodes (22): LINK, links_only_to_an_installed_app(), OWNED, privileged_link(), set(), source(), stable_bundle(), status() (+14 more)

### Community 15 - "app.e2e.mjs"
Cohesion: 0.04
Nodes (31): ./accounts.js, app, appLog, bin, codeload, codeloadHits, data, dialogs (+23 more)

### Community 16 - "listener.rs"
Cohesion: 0.20
Nodes (15): Arc<Ctx>, blocking(), chunk(), chunks(), hello(), hello_of(), Kept, kept() (+7 more)

### Community 17 - "secrets.rs"
Cohesion: 0.09
Nodes (27): a_secret_kept_as_a_file_moves_into_the_store_and_the_file_goes_once_it_reads_back(), B64, change(), check_round_trips_a_probe_and_names_the_store(), delete(), delete_older(), delete_prefix(), DOWN (+19 more)

### Community 18 - "journal.rs"
Cohesion: 0.15
Nodes (34): a_chunk_file_the_list_no_longer_names_is_removed_at_the_next_publish(), a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_limit_reading_goes_round_the_computers_once(), a_list_that_names_a_small_chunk_before_the_joined_one_that_covers_it_has_no_gap(), a_merged_session_and_its_tombstone(), a_publisher_that_could_not_take_the_lock_adds_its_chunk_and_joins_nothing(), a_quota_login_backfill_matches_the_original_device_and_reset_window() (+26 more)

### Community 19 - "src/transcripts.rs"
Cohesion: 0.12
Nodes (38): project_dir_name(), session_dir_name(), decorate(), start(), a_row_whose_names_are_not_plain_names_is_not_fetched_or_materialized(), a_session_resumes_with_another_account_of_its_tool_and_carries_what_was_added_since(), a_transcript_over_the_cap_is_skipped_and_the_folder_is_pruned_at_the_cap_with_tombstones(), a_transcript_that_opens_to_more_than_the_limit_is_refused() (+30 more)

### Community 20 - "apps.rs"
Cohesion: 0.05
Nodes (66): AGY, an_apostrophe_in_a_path_stays_inside_its_quotes(), AppInfo, check(), CLAUDE, CODEX, Copy, each_kind_uninstalls_with_what_installed_it() (+58 more)

### Community 21 - "post_msg"
Cohesion: 0.23
Nodes (12): a_daily_cap_stops_a_routed_account_for_the_day(), a_providers_error_keeps_its_status_its_type_and_its_retry_after(), a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend(), an_api_key_account_with_its_own_endpoint_is_its_own_route_for_claude_code_and_for_codex(), body(), health_names_the_program_only_to_the_tokens_holder(), post_msg(), raw_provider() (+4 more)

### Community 22 - "Ctx"
Cohesion: 0.11
Nodes (39): app_install(), app_remove_copy(), app_uninstall(), app_update(), apps(), apps_latest(), discover(), item_remove() (+31 more)

### Community 23 - "cli_path/windows.rs"
Cohesion: 0.07
Nodes (20): add_and_remove_keep_every_other_code_unit(), add_entry(), check(), create(), delete(), entries(), fresh_path(), QUOTE (+12 more)

### Community 25 - "src-tauri/src/main.rs"
Cohesion: 0.10
Nodes (28): cached(), call(), compute_page(), devtools_port(), dispatch(), fatal(), import_mcp_now(), limits_popup() (+20 more)

### Community 26 - "claude.rs"
Cohesion: 0.10
Nodes (12): AccountDoc, Claude, clean_prompt(), CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS (+4 more)

### Community 27 - "service.rs"
Cohesion: 0.04
Nodes (92): a_change_of_the_computers_settings_ends_with_a_round_whenever_anything_syncs(), a_project_costs_what_its_sessions_cost_on_every_computer_whatever_their_folders_are_here(), a_route_is_checked_the_same_for_the_window_and_the_command_line(), a_session_resumes_in_the_folder_given_or_its_own_and_a_folder_that_is_not_there_is_refused(), a_skill_is_installed_ticked_and_linked_in_one_step_and_an_unknown_tool_is_refused_first(), activity(), alias_project(), an_mcp_server_is_saved_by_one_rule_for_the_window_and_the_command_line() (+84 more)

### Community 28 - "backup.rs"
Cohesion: 0.12
Nodes (36): a_backup_made_now_holds_the_transcripts_when_asked_for_or_when_the_setting_says_so(), a_failed_automatic_backup_is_tried_again_in_an_hour_not_at_every_round(), a_restore_does_not_say_who_owns_the_antigravity_login(), a_session_id_in_two_files_does_not_fail_the_backup_and_a_failed_one_leaves_no_part_file(), a_skill_file_named_outside_its_folder_is_not_restored(), another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup (+28 more)

### Community 29 - "hub.rs"
Cohesion: 0.14
Nodes (20): bound(), carry(), decrypt(), encrypt(), fetch_transcript(), Hub, my_addresses(), note() (+12 more)

### Community 30 - "pairing.rs"
Cohesion: 0.11
Nodes (17): OnEvent, b64(), FAILURES, finish(), hello(), Host, join(), LIVES_MS (+9 more)

### Community 31 - "Registry"
Cohesion: 0.13
Nodes (11): by_id(), add_prompt(), apply_hint(), enable_prompt(), prompt_files(), remove_item(), set_target(), strip_hint() (+3 more)

### Community 32 - "dark"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 33 - "cli/src/main.rs"
Cohesion: 0.11
Nodes (26): Cli, Quota, fmt_reset(), fmt_tokens(), fresh_index(), keys_cmd(), login(), main() (+18 more)

### Community 34 - "Json"
Cohesion: 0.07
Nodes (30): ArchiveCmd, List, Now, Preview, Restore, Status, HubCmd, Invite (+22 more)

### Community 35 - "codex.rs"
Cohesion: 0.10
Nodes (30): parse_session(), a_rollout_read_a_line_at_a_time_is_what_its_text_parses_to(), parse_lines(), parse_rollout(), parse_rollout_file(), patch_change(), user_message(), changed() (+22 more)

### Community 36 - "terminal/windows.rs"
Cohesion: 0.08
Nodes (11): a_second_driver_is_refused_before_writing(), BRACKETED_PASTE, cancel_input(), follows_input_mode_toggles_across_reads(), pipe(), Relay, relay_output(), TICK (+3 more)

### Community 37 - "src/tests.rs"
Cohesion: 0.14
Nodes (16): b64(), a_code_does_not_take_over_a_computer_already_here(), a_token_is_tied_to_its_computer(), ADMIN, chunks_round_trip_with_their_headers(), delete_a_device_by_its_owner_and_by_the_admin(), Dev, each_computer_keeps_one_vault_slot_and_deleting_the_computer_takes_it() (+8 more)

### Community 38 - "agy.rs"
Cohesion: 0.18
Nodes (8): ACTIVE_KEY, has_uuid(), looks_like_id(), looks_nested(), parse_usage(), proto_strings(), UNOWNED, varint()

### Community 39 - "index.rs"
Cohesion: 0.07
Nodes (48): of(), a_changed_file_is_re_read_by_paths_and_nothing_else_moves(), a_parse_that_lands_before_the_refresh_writes_keeps_its_numbers(), a_removed_file_drops_its_row_and_swapped_fixtures_converge(), claude_file(), computer(), ids(), local_key() (+40 more)

### Community 40 - "control.rs"
Cohesion: 0.06
Nodes (16): a_wrong_token_or_replayed_command_cannot_write(), ConnectionIo, Control, dpapi(), endpoint(), IO_TIMEOUT, MAX_CLIENTS, MAX_TEXT (+8 more)

### Community 41 - "hub_tests.rs"
Cohesion: 0.11
Nodes (51): parse_seed(), rendezvous_of(), rendezvous_pairs(), ring_enter(), a_chunk_the_hub_dropped_is_not_sent_again(), a_key_travels_through_the_hub_sealed_and_a_replaced_one_wins(), a_round_with_nothing_new_writes_nothing_so_the_computers_do_not_keep_each_other_going(), a_second_computer_with_the_admin_token_does_not_make_a_ring_of_its_own() (+43 more)

### Community 42 - "convert.rs"
Cohesion: 0.16
Nodes (24): a_body_with_an_error_or_without_choices_is_no_answer(), an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), BILLING, deepseek_cache_hits_are_reported_apart_from_fresh_input(), failure(), interleaved_parallel_tool_calls_stay_apart(), INTROS (+16 more)

### Community 43 - "AppState"
Cohesion: 0.13
Nodes (32): AppState, open_path(), archive_now(), archive_preview(), archive_status(), autostart_set(), backup_create(), backup_delete() (+24 more)

### Community 44 - "items.rs"
Cohesion: 0.19
Nodes (15): from_entry(), import_mcp(), import_mcp_all(), import_mcp_from(), localized(), merge_json(), merge_toml(), owned_keys() (+7 more)

### Community 45 - "peer/tests.rs"
Cohesion: 0.20
Nodes (33): peers(), status(), pull_all(), transcript_from_peers(), load(), a_connection_from_an_unpaired_certificate_is_refused(), a_journal_whose_start_a_relay_no_longer_holds_is_taken_at_once_and_what_was_passed_stays_on_its_card(), a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other() (+25 more)

### Community 47 - "delete"
Cohesion: 0.26
Nodes (7): can_swap(), live_target(), snapshot_target(), unix_antigravity_runs_as_its_main_account_alone(), unswapped(), read(), split()

### Community 48 - "tauri.conf.json"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 49 - "write_atomic"
Cohesion: 0.22
Nodes (22): a_join_gives_way_to_a_publisher_that_changed_the_list_meanwhile_and_a_listed_file_that_is_gone_is_cut_again(), line(), publish(), threads_that_add_join_and_mend_at_once_leave_a_whole_list(), chunk_message(), chunk(), device(), dir() (+14 more)

### Community 50 - "restore.rs"
Cohesion: 0.18
Nodes (26): tables(), a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_source_must_be_there_and_a_restore_answers_the_welcome_back_question(), a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive(), adopt_needs_the_signing_key_of_that_computer(), adopt_takes_the_id_and_a_new_incarnation_and_is_refused_for_a_live_peers_id(), computer() (+18 more)

### Community 51 - "palette.js"
Cohesion: 0.15
Nodes (19): recommendedFor(), TOOL, build(), choose(), draw(), fire(), hint(), marked() (+11 more)

### Community 52 - "db.rs"
Cohesion: 0.11
Nodes (19): a_session_is_found_among_the_requests_of_every_account_by_its_id(), add_column(), COLS, INDEX_SCHEMA, INDEX_TRIGGERS, prefix_end(), promote_columns(), QUOTA_KEEP_MS (+11 more)

### Community 53 - "mcp_safety.rs"
Cohesion: 0.22
Nodes (20): a_changed_server_updates_only_its_own_keys_in_each_tools_entry(), a_list_written_by_an_older_version_moves_its_values_at_the_first_start(), a_restore_never_empties_a_value_this_computer_has(), a_sync_that_changes_nothing_does_not_write_the_tools_files(), a_value_emptied_in_an_edit_stays_empty(), a_value_not_set_on_this_computer_never_replaces_the_one_a_tool_has(), a_value_the_store_refuses_stays_in_the_list_file_and_out_of_backups(), ctx() (+12 more)

### Community 54 - "esc"
Cohesion: 0.13
Nodes (38): colorIdx(), heardOn(), ago(), card(), connection(), detailsDialog(), dots(), keysRow() (+30 more)

### Community 55 - "reach"
Cohesion: 0.26
Nodes (3): Client, reach(), Via

### Community 56 - "warn"
Cohesion: 0.11
Nodes (23): a_file_name_from_another_computer_that_is_not_a_plain_name_is_never_opened(), a_presence_asked_for_live_is_taken_after_the_other_clock_was_set_back_and_an_older_stored_copy_is_not(), a_record_older_than_the_one_kept_does_not_set_a_computers_name_and_incarnation_back(), a_session_or_transcript_whose_names_are_not_plain_names_is_not_merged(), another_computers_entry_never_takes_or_removes_a_session_that_is_not_its_own(), apply_manifest(), entry(), fresh() (+15 more)

### Community 57 - "s"
Cohesion: 0.11
Nodes (41): account_stats(), add(), detail(), limits_extra(), login_cancel(), login_poll(), login_start(), login_submit() (+33 more)

### Community 58 - "round"
Cohesion: 0.14
Nodes (20): merge(), mirror(), on(), presence_tick(), record_missing(), round(), device_record(), Folder (+12 more)

### Community 59 - "Profile"
Cohesion: 0.06
Nodes (15): base_env(), Harness, ItemPaths, import_args(), model_name(), OpenCode, the_session_list_follows_the_database_also_when_it_was_remembered(), ignore_ctrl_c() (+7 more)

### Community 60 - "routing.js"
Cohesion: 0.20
Nodes (4): chain, empty(), pill(), PRESETS

### Community 61 - "dash.rs"
Cohesion: 0.15
Nodes (19): a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, BUCKETS, caps(), dashboard(), forecast(), forecasts() (+11 more)

### Community 62 - "sweep.rs"
Cohesion: 0.24
Nodes (17): a_skill_replacement_that_stopped_halfway_is_put_right(), age_ms(), ctx(), dir_bytes(), files(), hourly(), is_tmp(), leftovers_go_from_the_folders_it_writes_to_and_nothing_else_does() (+9 more)

### Community 64 - "sync/transcripts.rs"
Cohesion: 0.15
Nodes (12): carry(), carry_to(), carry_with_cap(), own_plain(), own_zst(), Source, source(), tombstone() (+4 more)

### Community 65 - "vault.rs"
Cohesion: 0.11
Nodes (44): new_seed(), seed_key(), a_snapshot_opens_only_as_its_own_computers_and_only_with_its_key(), account_item(), applied(), applied_kv(), apply(), change() (+36 more)

### Community 66 - "caddy"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 67 - "bench.rs"
Cohesion: 0.07
Nodes (35): every_operation_the_interface_calls_is_in_the_table(), find(), flags(), Handler, NO_CHANGE, NO_LOCK, Op, op() (+27 more)

### Community 68 - "PiLike"
Cohesion: 0.09
Nodes (5): OMP, a_models_file_that_does_not_parse_is_left_as_it_is(), PI, PiLike, Caps

### Community 69 - "run"
Cohesion: 0.15
Nodes (9): Attributes, cleanup_job(), command_line(), ConsoleMode, environment(), Pty, relay_input(), run() (+1 more)

### Community 70 - "jobs"
Cohesion: 0.11
Nodes (20): env, if, needs, runs-on, steps, env, needs, outputs (+12 more)

### Community 71 - "mdns.rs"
Cohesion: 0.16
Nodes (8): Found, FOUND, lookup(), Mdns, note(), pairing_host(), TY, hostname()

### Community 72 - "archive.rs"
Cohesion: 0.13
Nodes (44): a_big_session_idle_for_a_day_is_archived_before_its_age_and_a_small_one_is_not(), a_claude_account_is_flagged_while_nothing_copies_its_sessions_before_claude_code_deletes_them(), a_session_the_tool_lost_comes_back_from_a_backup_with_its_transcript_and_restores(), AAD, an_archived_session_is_restored_byte_for_byte_where_the_tool_looks_and_resumes_as_usual(), archivable(), archive_now(), archive_one() (+36 more)

### Community 73 - "pricing.rs"
Cohesion: 0.28
Nodes (13): a_read_of_the_price_list_gives_what_is_stored_and_never_starts_a_download(), builtin(), DAY_MS, deepseek_list_prices_are_built_in_and_beat_the_catalog(), fetch(), find(), finds_prices_across_name_forms(), load() (+5 more)

### Community 74 - "write_atomic"
Cohesion: 0.17
Nodes (20): import_skills(), sync(), sync_skills_dir(), SyncReport, Skill, item_remove(), skill_install(), approve_claude_key() (+12 more)

### Community 75 - "identity.rs"
Cohesion: 0.12
Nodes (11): a_name_with_a_path_in_it_is_no_computers_id(), b64(), has_key(), Identity, make_cert(), PKCS8_PREFIX, pubkey(), record_ok() (+3 more)

### Community 76 - "router_e2e.rs"
Cohesion: 0.17
Nodes (10): anth(), bad(), denied(), echo(), fail(), Hits, limited(), oai() (+2 more)

### Community 77 - "ComputersCmd"
Cohesion: 0.12
Nodes (17): ComputersCmd, Forget, Join, Keys, Now, Pair, Peers, Serve (+9 more)

### Community 78 - "Runtime"
Cohesion: 0.24
Nodes (5): warn(), forget(), peer_id(), Runtime, set_peer()

### Community 79 - "computers.rs"
Cohesion: 0.19
Nodes (19): computers_forget(), computers_now(), computers_pair_cancel(), computers_pair_join(), computers_pair_start(), computers_set(), computers_set_peer(), computers_status() (+11 more)

### Community 80 - "McpCmd"
Cohesion: 0.29
Nodes (7): McpCmd, Add, Disable, Enable, Import, List, Remove

### Community 81 - "Quota"
Cohesion: 0.08
Nodes (24): base64_url_decode(), exit_code(), id_claims(), limits_mark(), limits_of(), parse_rate_limits(), reading(), real_prompt() (+16 more)

### Community 83 - "Session recovery: checks with the real tools"
Cohesion: 0.29
Nodes (6): Antigravity, Claude Code, Codex, OpenCode, Record, Session recovery: checks with the real tools

### Community 84 - "with"
Cohesion: 0.14
Nodes (14): the_file_manager_opens_a_folder_and_shows_a_file_in_its_folder(), with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson (+6 more)

### Community 85 - "here"
Cohesion: 0.40
Nodes (6): an_item_applies_only_to_its_own_account_and_a_deletion_of_one_not_here_still_clears(), Here, here(), Apply, Skip, Wait

### Community 86 - "items.rs"
Cohesion: 0.16
Nodes (20): adopt_skills(), check_skill_updates(), copy_dir(), delete_skill_files(), dir_hash(), fetch_github_dir(), fetch_github_ref(), HINT_BODY (+12 more)

### Community 88 - "linux"
Cohesion: 0.17
Nodes (13): HRM_CRED_PREFIX, jobs, linux, macos, test, env, runs-on, timeout-minutes (+5 more)

### Community 89 - "release.yml"
Cohesion: 0.17
Nodes (11): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, name (+3 more)

### Community 90 - "app/package.json"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 91 - "open"
Cohesion: 0.60
Nodes (5): aad(), open(), Opened, OtherKey, Snapshot

### Community 92 - "with"
Cohesion: 0.18
Nodes (11): with, cache, cache-dependency-path, clean, if-no-files-found, name, node-version, path (+3 more)

### Community 93 - "arc"
Cohesion: 0.22
Nodes (7): RouterCmd, Log, Models, Serve, Status, Stop, run()

### Community 96 - "steps"
Cohesion: 0.31
Nodes (10): steps, steps, steps, steps, id, if, name, run (+2 more)

### Community 97 - "env"
Cohesion: 0.20
Nodes (10): AID, APW, CERT, CERT_PW, GITHUB_TOKEN, IDENTITY, SIGNING, TAURI_SIGNING_PRIVATE_KEY (+2 more)

### Community 98 - "session_hooks.rs"
Cohesion: 0.42
Nodes (5): add(), claude_code_gets_the_hooks_as_settings_from_the_data_folder_and_the_account_folder_is_not_touched(), ctx(), remote_control_is_added_last_for_a_claude_subscription_account_only(), texts()

### Community 99 - "exec"
Cohesion: 0.25
Nodes (9): drawn(), exec(), hasText(), nav(), shot(), sleep(), test(), text() (+1 more)

### Community 100 - "e2e/package.json"
Cohesion: 0.25
Nodes (8): devDependencies, playwright-core@^1.64.1, name, private, scripts, test, type, playwright-core

### Community 101 - "build"
Cohesion: 0.22
Nodes (9): continue-on-error, needs, runs-on, strategy, timeout-minutes, build, fail-fast, matrix (+1 more)

### Community 102 - "SkillCmd"
Cohesion: 0.25
Nodes (8): SkillCmd, Check, Disable, Enable, Import, Install, List, Remove

### Community 103 - "linux.rs"
Cohesion: 0.19
Nodes (21): appimage_start(), desktop_exe(), dismiss_offer(), destination(), digest(), image_for(), install(), installed_cli() (+13 more)

### Community 105 - "terminal.rs"
Cohesion: 0.14
Nodes (12): Action, Action<'a>, Reply, Stop, send(), reply(), stop(), stopped() (+4 more)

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

### Community 113 - "Harness Manager UI Main HTML"
Cohesion: 0.29
Nodes (7): Antigravity Icon SVG, Claude Code Icon SVG, Codex Icon SVG, Oh My Pi Icon SVG, OpenCode Icon SVG, Pi Icon SVG, Harness Manager UI Main HTML

### Community 116 - "design.e2e.mjs"
Cohesion: 0.29
Nodes (6): ./core.js, designTests(), FIND, PAGES, PARTS, SMALL_TEXT_ALLOWED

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
Cohesion: 0.67
Nodes (4): hrm, hrm-app, hrm-core, hrm-router

### Community 127 - "README.md"
Cohesion: 0.29
Nodes (6): Tool Icons README, The Hub Docker Compose Configuration, The Hub Service README, Harness Manager Architecture and Design, Harness Manager Command Line Reference, Harness Manager Security Policy

### Community 130 - "Harness Manager"
Cohesion: 0.14
Nodes (15): hrm(), Command line, Contributing, Example: Claude Code and Codex on a model gateway of your own, FAQ, Features, Harness Manager, How it works (+7 more)

### Community 141 - "registry.rs"
Cohesion: 0.17
Nodes (8): Kind, ApiKey, Routed, Subscription, OWN_ROUTE, Prompt, Target, VERSION

### Community 144 - "Codex"
Cohesion: 0.11
Nodes (5): Codex, first_line(), RunningConsole, normalize(), walk_files_sig()

### Community 149 - "pi_sessions.rs"
Cohesion: 0.33
Nodes (9): both_tools_are_registered_with_their_homes_and_caps(), copy_tree(), ctx(), fixtures(), importing_twice_stores_every_row_once(), oh_my_pi_rows_skip_the_title_slot_and_count_model_usage(), pi_usage_rows_count_every_model_call_with_cache_and_timing(), read() (+1 more)

### Community 151 - "profile_view"
Cohesion: 0.27
Nodes (7): an_account_read_later_on_another_computer_shows_that_reading(), add_profile(), AddRequest, list_views(), newer_elsewhere(), profile_view(), ProfileView

### Community 152 - "valid_name"
Cohesion: 0.27
Nodes (11): default_ps_registry(), detect_main_profiles(), first_run(), import_powershell(), ImportReport, add_mcp(), dpapi_unprotect_hex(), detect() (+3 more)

### Community 157 - "record"
Cohesion: 0.26
Nodes (10): session_key(), upsert_session(), apply(), Entry, record(), record_at(), session_key_ok(), tag_newer() (+2 more)

### Community 158 - "os"
Cohesion: 0.27
Nodes (10): check(), down(), file_name(), gone(), os(), os_name(), path(), Store (+2 more)

## Knowledge Gaps
- **160 isolated node(s):** `Path`, `List`, `Show`, `Add`, `Login` (+155 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 849 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **27 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ctx` connect `Ctx` to `hub.rs`, `data_safety.rs`, `data_safety.rs`, `hooks.rs`, `router/src/lib.rs`, `Agy`, `pathbuf`, `Codex`, `secrets.rs`, `journal.rs`, `src/transcripts.rs`, `apps.rs`, `listener.rs`, `pi_sessions.rs`, `profile_view`, `valid_name`, `src-tauri/src/main.rs`, `claude.rs`, `service.rs`, `backup.rs`, `hub.rs`, `client.rs`, `Registry`, `pairing.rs`, `cli/src/main.rs`, `codex.rs`, `terminal/windows.rs`, `agy.rs`, `index.rs`, `control.rs`, `hub_tests.rs`, `AppState`, `items.rs`, `peer/tests.rs`, `Db`, `delete`, `write_atomic`, `restore.rs`, `mcp_safety.rs`, `reach`, `warn`, `s`, `round`, `Profile`, `dash.rs`, `sweep.rs`, `sync/transcripts.rs`, `vault.rs`, `bench.rs`, `PiLike`, `run`, `archive.rs`, `pricing.rs`, `write_atomic`, `identity.rs`, `router_e2e.rs`, `Runtime`, `computers.rs`, `Quota`, `items.rs`, `start`, `arc`, `Paired`, `session_hooks.rs`, `linux.rs`, `post_msg`?**
  _High betweenness centrality (0.301) - this node is a cross-community bridge._
- **Are the 17 inferred relationships involving `Ctx` (e.g. with `check()` and `recount()`) actually correct?**
  _`Ctx` has 17 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Path`, `List`, `Show` to the rest of the system?**
  _160 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `accounts.js` be split into smaller, more focused modules?**
  _Cohesion score 0.043010752688172046 - nodes in this community are weakly interconnected._
- **Why does `Cmd` connect `Cmd` to `cli/src/main.rs`, `Json`, `SkillCmd`, `ComputersCmd`, `McpCmd`, `arc`?**
  _High betweenness centrality (0.018) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `Profile` (e.g. with `import_mcp_from()` and `own_plain()`) actually correct?**
  _`Profile` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `call` be split into smaller, more focused modules?**
  _Cohesion score 0.07931199235547062 - nodes in this community are weakly interconnected._