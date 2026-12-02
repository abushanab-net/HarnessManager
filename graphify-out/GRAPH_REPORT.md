# Graph Report - HarnessManager-integration  (2026-11-30)

## Corpus Check
- 144 files · ~304,251 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 18 file(s) not represented in the graph (top: (none) 6, .woff2 3, .jsonl 3)

## Summary
- 3513 nodes · 10871 edges · 159 communities (137 shown, 22 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 625 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `94b57537`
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
- util.rs
- Cmd
- hooks.rs
- router/src/lib.rs
- Agy
- projects.rs
- app.e2e.mjs
- listener.rs
- secrets.rs
- journal.rs
- src/transcripts.rs
- apps.rs
- Profile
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
- result
- index.rs
- control.rs
- hub_tests.rs
- convert.rs
- AppState
- items.rs
- peer/tests.rs
- Db
- read
- tauri.conf.json
- write_atomic
- restore.rs
- palette.js
- db.rs
- mcp_safety.rs
- settings.js
- LaunchSpec
- warn
- sessions.rs
- write_atomic
- joined
- s
- dash.rs
- sweep.rs
- watch.rs
- now_ms
- join
- caddy
- ops.rs
- PiLike
- run
- jobs
- mdns.rs
- archive.rs
- pricing.rs
- shared.rs
- identity.rs
- router_e2e.rs
- sessions
- Runtime
- computers.rs
- Action
- Quota
- last_days
- computers.js
- with
- valid_name
- skill_store
- .edit
- linux
- release.yml
- app/package.json
- ensure_router
- with
- arc
- Paired
- launch.rs
- steps
- env
- session_hooks.rs
- exec
- e2e/package.json
- build
- SkillCmd
- linux.rs
- cli_path.rs
- terminal.rs
- ConnectionIo
- ci.yml
- steps
- on
- hub
- installer-hooks-test.ps1
- usage.rs
- Harness Manager UI Main HTML
- McpCmd
- Hub
- design.e2e.mjs
- include
- macos-signing-secrets.sh
- default.json
- bundle
- macos.rs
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
- of
- Harness Manager Limits Popup HTML
- registry.rs
- fakeharness
- hrm-hub
- Codex
- Kind
- delete
- pi_sessions.rs
- remove_cmd
- profile_view
- import.rs
- path
- watch
- .open_at
- .activate
- upsert_session
- var

## God Nodes (most connected - your core abstractions)
1. `Ctx` - 618 edges
2. `AppState` - 143 edges
3. `Profile` - 130 edges
4. `esc()` - 129 edges
5. `now_ms()` - 70 edges
6. `Registry` - 66 edges
7. `call()` - 65 edges
8. `Cmd` - 64 edges
9. `s()` - 62 edges
10. `SessionMeta` - 56 edges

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
- 2-file cycle: `app/ui/projects.js -> app/ui/sessions.js -> app/ui/projects.js`
- 2-file cycle: `crates/core/src/harness/mod.rs -> crates/core/src/transcripts.rs -> crates/core/src/harness/mod.rs`
- 2-file cycle: `crates/core/src/sync/transcripts.rs -> crates/core/src/transcripts.rs -> crates/core/src/sync/transcripts.rs`
- 2-file cycle: `crates/core/src/ctx.rs -> crates/core/src/lib.rs -> crates/core/src/ctx.rs`
- 2-file cycle: `crates/core/src/journal.rs -> crates/core/src/sync/peer/mod.rs -> crates/core/src/journal.rs`
- 2-file cycle: `crates/core/src/cli_path.rs -> crates/core/src/cli_path/linux.rs -> crates/core/src/cli_path.rs`
- 2-file cycle: `crates/core/src/terminal.rs -> crates/core/src/terminal/windows.rs -> crates/core/src/terminal.rs`
- 3-file cycle: `crates/core/src/terminal.rs -> crates/core/src/terminal/windows.rs -> crates/core/src/terminal/control.rs -> crates/core/src/terminal.rs`
- 3-file cycle: `crates/core/src/journal.rs -> crates/core/src/sync/peer/mod.rs -> crates/core/src/sync/peer/client.rs -> crates/core/src/journal.rs`
- 3-file cycle: `crates/core/src/harness/mod.rs -> crates/core/src/transcripts.rs -> crates/core/src/sync/transcripts.rs -> crates/core/src/harness/mod.rs`
- 3-file cycle: `crates/core/src/harness/mod.rs -> crates/core/src/transcripts.rs -> crates/core/src/sync/folder.rs -> crates/core/src/harness/mod.rs`
- 3-file cycle: `crates/core/src/lib.rs -> crates/core/src/registry.rs -> crates/core/src/util.rs -> crates/core/src/lib.rs`
- 3-file cycle: `crates/core/src/ctx.rs -> crates/core/src/util.rs -> crates/core/src/lib.rs -> crates/core/src/ctx.rs`
- 3-file cycle: `crates/core/src/ctx.rs -> crates/core/src/db.rs -> crates/core/src/lib.rs -> crates/core/src/ctx.rs`
- 3-file cycle: `crates/core/src/lib.rs -> crates/core/src/registry.rs -> crates/core/src/secrets.rs -> crates/core/src/lib.rs`
- 4-file cycle: `crates/core/src/ctx.rs -> crates/core/src/registry.rs -> crates/core/src/util.rs -> crates/core/src/lib.rs -> crates/core/src/ctx.rs`
- 4-file cycle: `crates/core/src/ctx.rs -> crates/core/src/registry.rs -> crates/core/src/secrets.rs -> crates/core/src/sync/peer/store.rs -> crates/core/src/ctx.rs`
- 4-file cycle: `crates/core/src/ctx.rs -> crates/core/src/registry.rs -> crates/core/src/secrets.rs -> crates/core/src/lib.rs -> crates/core/src/ctx.rs`
- 5-file cycle: `crates/core/src/harness/mod.rs -> crates/core/src/transcripts.rs -> crates/core/src/sync/transcripts.rs -> crates/core/src/journal.rs -> crates/core/src/sync/folder.rs -> crates/core/src/harness/mod.rs`
- 5-file cycle: `crates/core/src/lib.rs -> crates/core/src/registry.rs -> crates/core/src/secrets.rs -> crates/core/src/sync/peer/store.rs -> crates/core/src/util.rs -> crates/core/src/lib.rs`

## Communities (159 total, 22 thin omitted)

### Community 0 - "accounts.js"
Cohesion: 0.05
Nodes (112): accountRow(), acctPane(), add, agoText(), au, copyLine(), draw(), fmtTrim() (+104 more)

### Community 1 - "call"
Cohesion: 0.09
Nodes (57): addDialog(), fieldDialog(), newInProject(), refreshLimits(), refreshNow(), removeAccount(), startable(), startDialog() (+49 more)

### Community 2 - "esc"
Cohesion: 0.07
Nodes (77): readDetail(), sessionLine(), tabSessions(), cdot(), acctEmail(), drawPins(), needsGroupMark(), esc() (+69 more)

### Community 3 - "hub/src/lib.rs"
Cohesion: 0.09
Nodes (45): Addresses, checked_record(), chunk(), chunks(), Config, delete_device(), delete_transcript(), devices() (+37 more)

### Community 4 - "core.js"
Cohesion: 0.06
Nodes (61): show(), find, needsRedraw(), redrawSoon(), refreshed(), actions, applyTheme(), badge() (+53 more)

### Community 5 - "e2e.rs"
Cohesion: 0.11
Nodes (47): a_backup_leaves_the_transcripts_out_when_told_to_whatever_the_setting_says(), a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), a_permission_request_and_a_question_are_answered_from_the_app_and_the_terminal_answering_first_closes_them(), a_secret_left_out_of_the_arguments_is_read_from_piped_input(), a_session_hrm_run_started_reports_its_state_through_its_launch_hooks_and_one_started_elsewhere_has_none(), adding_an_antigravity_account_keeps_the_main_login(), an_api_key_account_with_its_own_endpoint_or_an_intro_goes_through_the_router() (+39 more)

### Community 6 - "mcp.js"
Cohesion: 0.08
Nodes (46): CLI, EX, action(), patch(), S, shownTools(), view(), ic (+38 more)

### Community 7 - "SessionMeta"
Cohesion: 0.16
Nodes (10): parse_rollout_file(), user_message(), changed(), each_file_parallel_sig(), lines(), parse_now(), refresh_session_later(), stale() (+2 more)

### Community 8 - "bench.rs"
Cohesion: 0.06
Nodes (42): append(), claude_session(), counts(), DAY, files_of(), generate(), iso(), main() (+34 more)

### Community 9 - "util.rs"
Cohesion: 0.13
Nodes (15): a_capped_read_stops_at_the_cap(), a_safe_name_is_one_plain_path_part_on_any_system(), adopt_shell_path(), login_shell_path(), make_private(), NamedLock, since_hours(), terminal_path() (+7 more)

### Community 10 - "Cmd"
Cohesion: 0.04
Nodes (55): Cmd, Add, Archive, Backup, Cleanup, Computers, Harnesses, Hook (+47 more)

### Community 11 - "hooks.rs"
Cohesion: 0.09
Nodes (45): a_hook_without_hrm_run_in_its_environment_records_nothing(), a_later_event_closes_the_request_the_terminal_answered_and_a_late_answer_is_dropped(), a_permission_request_waits_for_the_apps_answer_and_prints_it_once(), a_question_is_answered_with_its_own_options_in_updated_input(), a_question_that_asks_for_permission_is_still_a_question_and_waits_as_long_as_a_permission(), a_stale_heartbeat_skips_both_holds_and_releases_an_open_hold(), answer(), APP_HEARTBEAT (+37 more)

### Community 12 - "router/src/lib.rs"
Cohesion: 0.10
Nodes (30): Provider, provider_presets(), Route, anthropic_call(), AppState, async_stream_like(), authorized(), Breaker (+22 more)

### Community 13 - "Agy"
Cohesion: 0.15
Nodes (3): a_conversation_is_read_again_when_its_database_moved_also_when_it_was_remembered(), Agy, summaries()

### Community 14 - "projects.rs"
Cohesion: 0.22
Nodes (13): a_submodule_url_is_not_the_remote(), aliases_merge_and_rename(), git_dir(), git_root(), no_folder_has_no_repository(), normalize_remote(), origin_url(), ports_and_at_signs_in_paths_do_not_split_a_repository() (+5 more)

### Community 15 - "app.e2e.mjs"
Cohesion: 0.04
Nodes (31): ./accounts.js, app, appLog, bin, codeload, codeloadHits, data, dialogs (+23 more)

### Community 16 - "listener.rs"
Cohesion: 0.15
Nodes (16): Arc<Ctx>, blocking(), chunk(), chunks(), hello(), hello_of(), Kept, kept() (+8 more)

### Community 17 - "secrets.rs"
Cohesion: 0.08
Nodes (21): B64, change(), check_round_trips_a_probe_and_names_the_store(), delete_older(), delete_prefix(), DOWN, get(), load() (+13 more)

### Community 18 - "journal.rs"
Cohesion: 0.13
Nodes (39): a_chunk_file_the_list_no_longer_names_is_removed_at_the_next_publish(), a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_file_name_from_another_computer_that_is_not_a_plain_name_is_never_opened(), a_limit_reading_goes_round_the_computers_once(), a_list_that_names_a_small_chunk_before_the_joined_one_that_covers_it_has_no_gap(), a_merged_session_and_its_tombstone(), a_publisher_that_could_not_take_the_lock_adds_its_chunk_and_joins_nothing() (+31 more)

### Community 19 - "src/transcripts.rs"
Cohesion: 0.09
Nodes (52): project_dir_name(), by_id(), session_dir_name(), session_key_ok(), apply(), carry(), carry_to(), carry_with_cap() (+44 more)

### Community 20 - "apps.rs"
Cohesion: 0.16
Nodes (27): AGY, check(), CLAUDE, CODEX, http(), install(), Installer, installer() (+19 more)

### Community 21 - "Profile"
Cohesion: 0.07
Nodes (7): Harness, import_args(), model_name(), OpenCode, the_session_list_follows_the_database_also_when_it_was_remembered(), Profile, still()

### Community 22 - "Ctx"
Cohesion: 0.13
Nodes (37): app_install(), app_remove_copy(), app_uninstall(), app_update(), apps(), apps_latest(), discover(), item_remove() (+29 more)

### Community 23 - "cli_path/windows.rs"
Cohesion: 0.07
Nodes (5): QUOTE, registry_path_accepts_extra_terminators_but_refuses_an_embedded_nul(), SEP, SLASH, trim_registry_string()

### Community 24 - "client.rs"
Cohesion: 0.10
Nodes (7): address_of(), candidates(), Client, Pinned, reach(), transcript_from_peers(), Via

### Community 25 - "src-tauri/src/main.rs"
Cohesion: 0.11
Nodes (26): cached(), call(), compute_page(), devtools_port(), dispatch(), import_mcp_now(), limits_popup(), main() (+18 more)

### Community 26 - "claude.rs"
Cohesion: 0.09
Nodes (15): AccountDoc, Claude, clean_prompt(), CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS (+7 more)

### Community 27 - "service.rs"
Cohesion: 0.09
Nodes (41): a_change_of_the_computers_settings_ends_with_a_round_whenever_anything_syncs(), a_route_is_checked_the_same_for_the_window_and_the_command_line(), a_session_resumes_in_the_folder_given_or_its_own_and_a_folder_that_is_not_there_is_refused(), a_skill_is_installed_ticked_and_linked_in_one_step_and_an_unknown_tool_is_refused_first(), an_mcp_server_is_saved_by_one_rule_for_the_window_and_the_command_line(), computers_round(), computers_set(), ctx() (+33 more)

### Community 28 - "backup.rs"
Cohesion: 0.06
Nodes (64): a_backup_made_now_holds_the_transcripts_when_asked_for_or_when_the_setting_says_so(), a_failed_automatic_backup_is_tried_again_in_an_hour_not_at_every_round(), a_restore_does_not_say_who_owns_the_antigravity_login(), a_session_id_in_two_files_does_not_fail_the_backup_and_a_failed_one_leaves_no_part_file(), a_skill_file_named_outside_its_folder_is_not_restored(), another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup (+56 more)

### Community 29 - "hub.rs"
Cohesion: 0.14
Nodes (24): bound(), carry(), decrypt(), encrypt(), fetch_transcript(), Hub, invite(), my_addresses() (+16 more)

### Community 30 - "pairing.rs"
Cohesion: 0.10
Nodes (16): b64(), FAILURES, finish(), hello(), Host, join(), LIVES_MS, open() (+8 more)

### Community 31 - "Registry"
Cohesion: 0.13
Nodes (9): add_prompt(), apply_hint(), enable_prompt(), prompt_files(), strip_hint(), with_hint(), Registry, mcp_target() (+1 more)

### Community 32 - "dark"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 33 - "cli/src/main.rs"
Cohesion: 0.10
Nodes (25): Cli, Quota, fmt_reset(), fmt_tokens(), fresh_index(), login(), main(), mcp() (+17 more)

### Community 34 - "Json"
Cohesion: 0.06
Nodes (36): ArchiveCmd, Now, Status, ComputersCmd, Forget, Join, Now, Pair (+28 more)

### Community 35 - "codex.rs"
Cohesion: 0.09
Nodes (33): transcript(), parse_session(), a_rollout_read_a_line_at_a_time_is_what_its_text_parses_to(), base64_url_decode(), exit_code(), id_claims(), limits_mark(), limits_of() (+25 more)

### Community 36 - "terminal/windows.rs"
Cohesion: 0.09
Nodes (10): a_second_driver_is_refused_before_writing(), BRACKETED_PASTE, cancel_input(), pipe(), Relay, relay_output(), TICK, WIN32_CTRL_C (+2 more)

### Community 37 - "src/tests.rs"
Cohesion: 0.14
Nodes (15): b64(), a_code_does_not_take_over_a_computer_already_here(), a_token_is_tied_to_its_computer(), ADMIN, chunks_round_trip_with_their_headers(), delete_a_device_by_its_owner_and_by_the_admin(), Dev, Hub (+7 more)

### Community 38 - "result"
Cohesion: 0.11
Nodes (15): ACTIVE_KEY, has_uuid(), looks_like_id(), looks_nested(), parse_usage(), proto_strings(), read_steps(), UNOWNED (+7 more)

### Community 39 - "index.rs"
Cohesion: 0.14
Nodes (32): a_changed_file_is_re_read_by_paths_and_nothing_else_moves(), a_parse_that_lands_before_the_refresh_writes_keeps_its_numbers(), a_removed_file_drops_its_row_and_swapped_fixtures_converge(), claude_file(), computer(), ids(), local_key(), mark_open() (+24 more)

### Community 40 - "control.rs"
Cohesion: 0.08
Nodes (10): a_wrong_token_or_replayed_command_cannot_write(), Control, dpapi(), endpoint(), IO_TIMEOUT, MAX_CLIENTS, MAX_TEXT, open() (+2 more)

### Community 41 - "hub_tests.rs"
Cohesion: 0.22
Nodes (21): chunk(), chunks(), delete_device(), delete_transcript(), devices(), emit(), events(), get_transcript() (+13 more)

### Community 42 - "convert.rs"
Cohesion: 0.16
Nodes (24): a_body_with_an_error_or_without_choices_is_no_answer(), an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), BILLING, deepseek_cache_hits_are_reported_apart_from_fresh_input(), failure(), interleaved_parallel_tool_calls_stay_apart(), INTROS (+16 more)

### Community 43 - "AppState"
Cohesion: 0.17
Nodes (26): AppState, open_path(), archive_now(), archive_status(), autostart_set(), backup_create(), backup_delete(), backup_export() (+18 more)

### Community 44 - "items.rs"
Cohesion: 0.19
Nodes (18): from_entry(), HINT_BODY, HINT_END, HINT_START, import_mcp(), import_mcp_all(), import_mcp_from(), localized() (+10 more)

### Community 45 - "peer/tests.rs"
Cohesion: 0.24
Nodes (28): status(), pull_all(), load(), a_connection_from_an_unpaired_certificate_is_refused(), a_journal_whose_start_a_relay_no_longer_holds_is_taken_at_once_and_what_was_passed_stays_on_its_card(), a_stranger_gets_nothing_to_try_codes_on_and_the_real_join_still_works(), a_tampered_chunk_is_skipped(), a_transcript_comes_from_a_connected_peer_before_the_folder() (+20 more)

### Community 47 - "read"
Cohesion: 0.31
Nodes (7): live_target(), snapshot_target(), read(), remove(), wide(), write(), has_key()

### Community 48 - "tauri.conf.json"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 49 - "write_atomic"
Cohesion: 0.19
Nodes (26): a_join_gives_way_to_a_publisher_that_changed_the_list_meanwhile_and_a_listed_file_that_is_gone_is_cut_again(), apply_manifest(), learn_device(), line(), note_gap(), pubkey_of(), publish(), threads_that_add_join_and_mend_at_once_leave_a_whole_list() (+18 more)

### Community 50 - "restore.rs"
Cohesion: 0.17
Nodes (26): upsert_usage(), UsageRow, a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_source_must_be_there_and_a_restore_answers_the_welcome_back_question(), a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive(), adopt_needs_the_signing_key_of_that_computer(), adopt_takes_the_id_and_a_new_incarnation_and_is_refused_for_a_live_peers_id() (+18 more)

### Community 51 - "palette.js"
Cohesion: 0.15
Nodes (23): dialogOpen(), go(), loadState(), recommendedFor(), build(), choose(), draw(), fire() (+15 more)

### Community 52 - "db.rs"
Cohesion: 0.11
Nodes (16): a_session_is_found_among_the_requests_of_every_account_by_its_id(), add_column(), COLS, INDEX_SCHEMA, INDEX_TRIGGERS, prefix_end(), promote_columns(), QUOTA_KEEP_MS (+8 more)

### Community 53 - "mcp_safety.rs"
Cohesion: 0.22
Nodes (20): a_changed_server_updates_only_its_own_keys_in_each_tools_entry(), a_list_written_by_an_older_version_moves_its_values_at_the_first_start(), a_restore_never_empties_a_value_this_computer_has(), a_sync_that_changes_nothing_does_not_write_the_tools_files(), a_value_emptied_in_an_edit_stays_empty(), a_value_not_set_on_this_computer_never_replaces_the_one_a_tool_has(), a_value_the_store_refuses_stays_in_the_list_file_and_out_of_backups(), ctx() (+12 more)

### Community 54 - "settings.js"
Cohesion: 0.23
Nodes (18): saveFile(), backupsSection(), block(), btn(), columns(), count(), drawn, field() (+10 more)

### Community 55 - "LaunchSpec"
Cohesion: 0.20
Nodes (8): base_env(), LaunchSpec, resolve_program(), get_key(), key_target(), endpoint_context(), Profile, router_endpoint()

### Community 56 - "warn"
Cohesion: 0.13
Nodes (13): apply(), Entry, merge(), pull(), pull_noted(), record(), record_at(), Says (+5 more)

### Community 57 - "sessions.rs"
Cohesion: 0.19
Nodes (21): opt(), answer(), export_markdown(), file_stamp(), focus_console(), needs(), project_alias(), project_pin() (+13 more)

### Community 58 - "write_atomic"
Cohesion: 0.14
Nodes (19): mirror(), on(), presence_tick(), record_missing(), round(), info(), write(), device_record() (+11 more)

### Community 59 - "joined"
Cohesion: 0.24
Nodes (23): rendezvous_of(), rendezvous_pairs(), ring_enter(), status(), a_chunk_the_hub_dropped_is_not_sent_again(), a_round_with_nothing_new_writes_nothing_so_the_computers_do_not_keep_each_other_going(), a_second_computer_with_the_admin_token_does_not_make_a_ring_of_its_own(), a_tampered_chunk_on_the_hub_is_skipped() (+15 more)

### Community 60 - "s"
Cohesion: 0.23
Nodes (20): account_stats(), add(), detail(), limits_extra(), login_cancel(), login_poll(), login_start(), login_submit() (+12 more)

### Community 61 - "dash.rs"
Cohesion: 0.18
Nodes (17): a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, BUCKETS, caps(), dashboard(), forecast(), forecasts() (+9 more)

### Community 62 - "sweep.rs"
Cohesion: 0.23
Nodes (18): is_link(), a_skill_replacement_that_stopped_halfway_is_put_right(), age_ms(), ctx(), dir_bytes(), files(), hourly(), is_tmp() (+10 more)

### Community 63 - "watch.rs"
Cohesion: 0.13
Nodes (10): a_file_written_under_a_watched_folder_is_in_the_index_within_two_seconds(), CtxOf, dirs_of(), OnRefresh, RECHECK, run(), SETTLE, SETTLE_MOST (+2 more)

### Community 64 - "now_ms"
Cohesion: 0.29
Nodes (15): a_presence_asked_for_live_is_taken_after_the_other_clock_was_set_back_and_an_older_stored_copy_is_not(), device_names(), fresh(), open_elsewhere(), Peer, peers(), what_runs_on_another_computer_goes_by_when_its_presence_came_not_by_its_clock(), decorate() (+7 more)

### Community 65 - "join"
Cohesion: 0.17
Nodes (19): configure(), has_ring(), join(), keys_of(), leave(), normalize_url(), read_secret(), ring_adopt() (+11 more)

### Community 66 - "caddy"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 67 - "ops.rs"
Cohesion: 0.15
Nodes (13): every_operation_the_interface_calls_is_in_the_table(), find(), flags(), Handler, NO_CHANGE, NO_LOCK, Op, op() (+5 more)

### Community 68 - "PiLike"
Cohesion: 0.08
Nodes (8): OMP, each_file_parallel(), a_models_file_that_does_not_parse_is_left_as_it_is(), PI, PiLike, Caps, normalize(), walk_files_sig()

### Community 69 - "run"
Cohesion: 0.16
Nodes (8): Attributes, cleanup_job(), command_line(), ConsoleMode, Pty, relay_input(), run(), win_ok()

### Community 70 - "jobs"
Cohesion: 0.11
Nodes (20): env, if, needs, runs-on, steps, env, needs, outputs (+12 more)

### Community 71 - "mdns.rs"
Cohesion: 0.17
Nodes (7): Found, FOUND, lookup(), Mdns, note(), pairing_host(), TY

### Community 72 - "archive.rs"
Cohesion: 0.23
Nodes (16): archivable(), archive_now(), archive_one(), claude_session(), daily(), is_archived(), profile(), REFUSAL (+8 more)

### Community 73 - "pricing.rs"
Cohesion: 0.25
Nodes (14): a_read_of_the_price_list_gives_what_is_stored_and_never_starts_a_download(), builtin(), DAY_MS, deepseek_list_prices_are_built_in_and_beat_the_catalog(), fetch(), find(), finds_prices_across_name_forms(), load() (+6 more)

### Community 74 - "shared.rs"
Cohesion: 0.21
Nodes (12): relink(), remove_profile(), link_dir(), LINKED, MirrorState, read_obj(), relink_copies(), remove_link() (+4 more)

### Community 75 - "identity.rs"
Cohesion: 0.16
Nodes (9): b64(), Identity, make_cert(), pem_to_der(), PKCS8_PREFIX, pubkey(), record_ok(), unb64() (+1 more)

### Community 76 - "router_e2e.rs"
Cohesion: 0.16
Nodes (22): a_daily_cap_stops_a_routed_account_for_the_day(), a_providers_error_keeps_its_status_its_type_and_its_retry_after(), a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend(), an_api_key_account_with_its_own_endpoint_is_its_own_route_for_claude_code_and_for_codex(), anth(), bad(), body(), denied() (+14 more)

### Community 77 - "sessions"
Cohesion: 0.29
Nodes (11): ensure_index(), group_keys(), grouped_sessions(), Lite, lite_of(), project_index(), ProjectGroup, ProjectIndex (+3 more)

### Community 78 - "Runtime"
Cohesion: 0.24
Nodes (5): forget(), OnEvent, peer_id(), Runtime, set_peer()

### Community 79 - "computers.rs"
Cohesion: 0.26
Nodes (14): computers_forget(), computers_now(), computers_pair_cancel(), computers_pair_join(), computers_pair_start(), computers_set(), computers_set_peer(), computers_status() (+6 more)

### Community 80 - "Action"
Cohesion: 0.17
Nodes (11): Action, Action<'a>, Reply, Stop, Outcome, Busy, Closed, Sent (+3 more)

### Community 81 - "Quota"
Cohesion: 0.20
Nodes (5): Quota, QuotaTier, UnusedReset, UsageCredits, a_limit_window_whose_reset_time_passed_is_empty()

### Community 82 - "last_days"
Cohesion: 0.22
Nodes (14): activity(), Breakdown, breakdown(), breakdown_of(), device_clause(), from_day(), harness_clause(), HeatDay (+6 more)

### Community 83 - "computers.js"
Cohesion: 0.11
Nodes (47): afterJoin(), ago(), colorIdx(), computers(), computersStatus(), drawChip(), errLine(), errText() (+39 more)

### Community 84 - "with"
Cohesion: 0.14
Nodes (14): the_file_manager_opens_a_folder_and_shows_a_file_in_its_folder(), with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson (+6 more)

### Community 85 - "valid_name"
Cohesion: 0.14
Nodes (23): add_mcp(), adopt_skills(), copy_dir(), delete_skill_files(), import_skills(), install_skill(), linked_dirs(), remove_item() (+15 more)

### Community 86 - "skill_store"
Cohesion: 0.25
Nodes (8): check_skill_updates(), dir_hash(), download_repo(), fetch_github_dir(), fetch_github_ref(), repo_skills(), Repos, skill_front()

### Community 87 - ".edit"
Cohesion: 0.20
Nodes (15): add_and_remove_keep_every_other_code_unit(), add_entry(), check(), create(), delete(), entries(), fresh_path(), read() (+7 more)

### Community 88 - "linux"
Cohesion: 0.17
Nodes (13): HRM_CRED_PREFIX, jobs, linux, macos, test, env, runs-on, timeout-minutes (+5 more)

### Community 89 - "release.yml"
Cohesion: 0.17
Nodes (11): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, name (+3 more)

### Community 90 - "app/package.json"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 91 - "ensure_router"
Cohesion: 0.24
Nodes (10): hrm_exe(), ensure_router(), health(), random_token(), router_answer(), router_is_ours(), router_running(), router_token() (+2 more)

### Community 92 - "with"
Cohesion: 0.18
Nodes (11): with, cache, cache-dependency-path, clean, if-no-files-found, name, node-version, path (+3 more)

### Community 93 - "arc"
Cohesion: 0.22
Nodes (7): RouterCmd, Log, Models, Serve, Status, Stop, run()

### Community 95 - "launch.rs"
Cohesion: 0.10
Nodes (15): fatal(), get(), ignore_ctrl_c(), key(), new_console(), open_terminal(), Recorded, set() (+7 more)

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
Cohesion: 0.36
Nodes (11): destination(), digest(), install(), installed_cli(), installed_hash(), installs_updates_and_removes_only_the_managed_executable(), markers(), owned() (+3 more)

### Community 104 - "cli_path.rs"
Cohesion: 0.36
Nodes (10): appimage_start(), desktop_exe(), dismiss_offer(), image_for(), on_terminal_path(), same_file(), set(), sidecar() (+2 more)

### Community 105 - "terminal.rs"
Cohesion: 0.32
Nodes (6): send(), reply(), stop(), stopped(), run_shim(), SHIM_COMMAND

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

### Community 112 - "usage.rs"
Cohesion: 0.52
Nodes (5): home(), requests(), today(), usage(), usage_csv()

### Community 113 - "Harness Manager UI Main HTML"
Cohesion: 0.29
Nodes (7): Antigravity Icon SVG, Claude Code Icon SVG, Codex Icon SVG, Oh My Pi Icon SVG, OpenCode Icon SVG, Pi Icon SVG, Harness Manager UI Main HTML

### Community 114 - "McpCmd"
Cohesion: 0.29
Nodes (7): McpCmd, Add, Disable, Enable, Import, List, Remove

### Community 116 - "design.e2e.mjs"
Cohesion: 0.29
Nodes (6): ./core.js, designTests(), FIND, PAGES, PARTS, SMALL_TEXT_ALLOWED

### Community 117 - "include"
Cohesion: 0.29
Nodes (7): bundles, experimental, ext, os, runner, target, include

### Community 118 - "macos-signing-secrets.sh"
Cohesion: 0.48
Nodes (6): MSYS2_ARG_CONV_EXCL, need_gh(), read_cert(), set_secret(), set_secrets(), macos-signing-secrets.sh script

### Community 119 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 120 - "bundle"
Cohesion: 0.33
Nodes (5): bundle, externalBin, macOS, signingIdentity, $schema

### Community 121 - "macos.rs"
Cohesion: 0.31
Nodes (8): LINK, links_only_to_an_installed_app(), OWNED, privileged_link(), set(), source(), stable_bundle(), status()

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
Cohesion: 0.67
Nodes (4): hrm, hrm-app, hrm-core, hrm-router

### Community 127 - "README.md"
Cohesion: 0.29
Nodes (6): Tool Icons README, The Hub Docker Compose Configuration, The Hub Service README, Harness Manager Architecture and Design, Harness Manager Command Line Reference, Harness Manager Security Policy

### Community 130 - "Harness Manager"
Cohesion: 0.14
Nodes (15): hrm(), Command line, Contributing, Example: Claude Code and Codex on a model gateway of your own, FAQ, Features, Harness Manager, How it works (+7 more)

### Community 138 - "of"
Cohesion: 0.22
Nodes (10): of(), Flow, FLOWS, flows(), launch_spec(), login_cancel(), login_poll(), login_start() (+2 more)

### Community 141 - "registry.rs"
Cohesion: 0.15
Nodes (10): skill_repos(), Kind, ApiKey, Routed, Subscription, OWN_ROUTE, Prompt, SkillRepo (+2 more)

### Community 144 - "Codex"
Cohesion: 0.16
Nodes (3): Codex, first_line(), env_of()

### Community 147 - "Kind"
Cohesion: 0.18
Nodes (11): AppInfo, Copy, Kind, Brew, Choco, Native, Npm, Scoop (+3 more)

### Community 148 - "delete"
Cohesion: 0.25
Nodes (8): a_name_with_a_path_in_it_is_no_computers_id(), a_record_older_than_the_one_kept_does_not_set_a_computers_name_and_incarnation_back(), readings_copied_many_times_are_kept_once_at_the_next_start(), two_processes_that_add_the_same_columns_at_once_both_open_the_database(), a_secret_kept_as_a_file_moves_into_the_store_and_the_file_goes_once_it_reads_back(), delete(), read_moving(), target()

### Community 149 - "pi_sessions.rs"
Cohesion: 0.33
Nodes (9): both_tools_are_registered_with_their_homes_and_caps(), copy_tree(), ctx(), fixtures(), importing_twice_stores_every_row_once(), oh_my_pi_rows_skip_the_title_slot_and_count_model_usage(), pi_usage_rows_count_every_model_call_with_cache_and_timing(), read() (+1 more)

### Community 150 - "remove_cmd"
Cohesion: 0.33
Nodes (10): an_apostrophe_in_a_path_stays_inside_its_quotes(), each_kind_uninstalls_with_what_installed_it(), each_kind_updates_with_what_installed_it(), install_methods(), Method, ps(), psq(), q() (+2 more)

### Community 151 - "profile_view"
Cohesion: 0.27
Nodes (7): an_account_read_later_on_another_computer_shows_that_reading(), add_profile(), AddRequest, list_views(), newer_elsewhere(), profile_view(), ProfileView

### Community 152 - "import.rs"
Cohesion: 0.47
Nodes (8): default_ps_registry(), detect_main_profiles(), first_run(), import_powershell(), ImportReport, dpapi_unprotect_hex(), detect(), import_powershell()

### Community 153 - "path"
Cohesion: 0.33
Nodes (9): check(), down(), file_name(), gone(), os_name(), path(), Store, store() (+1 more)

### Community 154 - "watch"
Cohesion: 0.32
Nodes (8): CtxOf, from_another(), listen(), OnStatus, set_ws(), an_event_about_this_computer_is_the_echo_of_its_own_write(), the_sockets_state_is_written_when_it_changes_and_not_while_it_stays(), watch()

### Community 155 - ".open_at"
Cohesion: 0.29
Nodes (4): a_settings_file_with_keys_no_longer_known_still_loads(), data_dir(), Settings, hostname()

### Community 156 - ".activate"
Cohesion: 0.52
Nodes (3): can_swap(), unix_antigravity_runs_as_its_main_account_alone(), unswapped()

### Community 157 - "upsert_session"
Cohesion: 0.47
Nodes (3): session_key(), upsert_session(), a_project_costs_what_its_sessions_cost_on_every_computer_whatever_their_folders_are_here()

## Knowledge Gaps
- **148 isolated node(s):** `Add`, `Archive`, `Backup`, `Cleanup`, `Computers` (+143 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 825 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **22 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ctx` connect `Ctx` to `SessionMeta`, `bench.rs`, `util.rs`, `hooks.rs`, `router/src/lib.rs`, `Agy`, `listener.rs`, `secrets.rs`, `journal.rs`, `src/transcripts.rs`, `apps.rs`, `Profile`, `client.rs`, `src-tauri/src/main.rs`, `claude.rs`, `service.rs`, `backup.rs`, `hub.rs`, `pairing.rs`, `Registry`, `cli/src/main.rs`, `codex.rs`, `terminal/windows.rs`, `result`, `index.rs`, `control.rs`, `AppState`, `items.rs`, `peer/tests.rs`, `Db`, `read`, `write_atomic`, `restore.rs`, `mcp_safety.rs`, `LaunchSpec`, `warn`, `sessions.rs`, `write_atomic`, `joined`, `s`, `dash.rs`, `sweep.rs`, `watch.rs`, `now_ms`, `join`, `ops.rs`, `PiLike`, `run`, `archive.rs`, `pricing.rs`, `shared.rs`, `identity.rs`, `router_e2e.rs`, `sessions`, `Runtime`, `computers.rs`, `Quota`, `last_days`, `valid_name`, `skill_store`, `ensure_router`, `arc`, `Paired`, `launch.rs`, `session_hooks.rs`, `linux.rs`, `cli_path.rs`, `usage.rs`, `macos.rs`, `of`, `Codex`, `Kind`, `pi_sessions.rs`, `profile_view`, `import.rs`, `watch`, `.open_at`, `.activate`?**
  _High betweenness centrality (0.266) - this node is a cross-community bridge._
- **Are the 17 inferred relationships involving `Ctx` (e.g. with `check()` and `recount()`) actually correct?**
  _`Ctx` has 17 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Add`, `Archive`, `Backup` to the rest of the system?**
  _148 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `accounts.js` be split into smaller, more focused modules?**
  _Cohesion score 0.048 - nodes in this community are weakly interconnected._
- **Why does `args` connect `with` to `session_hooks.rs`?**
  _High betweenness centrality (0.034) - this node is a cross-community bridge._
- **Are the 39 inferred relationships involving `now_ms()` (e.g. with `daily()` and `run()`) actually correct?**
  _`now_ms()` has 39 INFERRED edges - model-reasoned connections that need verification._
- **Should `call` be split into smaller, more focused modules?**
  _Cohesion score 0.08530020703933748 - nodes in this community are weakly interconnected._