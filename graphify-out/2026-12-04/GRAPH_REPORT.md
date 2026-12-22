# Graph Report - HarnessManager  (2026-12-04)

## Corpus Check
- 203 files · ~520,314 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 31 file(s) not represented in the graph (top: .css 11, (none) 6, .woff2 4)

## Summary
- 5244 nodes · 16287 edges · 203 communities (176 shown, 27 thin omitted)
- Extraction: 93% EXTRACTED · 7% INFERRED · 0% AMBIGUOUS · INFERRED: 1140 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `8afe57b6`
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
- valid_name
- data_safety.rs
- util.rs
- Cmd
- hooks.rs
- router/src/lib.rs
- src/pairing.rs
- data_safety.rs
- app.e2e.mjs
- listener.rs
- secrets.rs
- apply_manifest
- src/transcripts.rs
- apps.rs
- Profile
- Ctx
- cli_path/windows.rs
- shared.rs
- src-tauri/src/main.rs
- claude.rs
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
- sessions.rs
- Mobile companion: implementation plan
- joined
- s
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
- sessions
- companion/tests.rs
- AppState
- calibre.js
- start_phone
- src/mailbox.rs
- launch.rs
- with
- Mailbox
- skill_store
- api.rs
- linux
- release.yml
- app/package.json
- ensure_router
- with
- arc
- result
- push-relay/src/main.rs
- steps
- env
- session_hooks.rs
- exec
- e2e/package.json
- build
- SkillCmd
- cli_path.rs
- conn.rs
- PromptCmd
- src/client.rs
- ci.yml
- steps
- on
- hub
- installer-hooks-test.ps1
- usage.rs
- Harness Manager UI Main HTML
- net.rs
- Paired
- design.e2e.mjs
- log.rs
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
- registry.rs
- fakeharness
- hrm-hub
- providers.rs
- store.rs
- android
- rust_builder/pubspec.yaml
- Client
- Quota
- hold
- now_ms
- sweep.rs
- .result
- PhoneIdentity
- hrm-push-relay
- ref_file
- fakeharness/src/main.rs
- macos.rs
- design-b/review.mjs
- Value
- ctx
- start
- pane.js
- phones.rs
- src/push.rs
- Harness Manager mobile: high-fidelity design brief
- runs
- Update
- HubHttp
- peers
- leave
- codex-analysis.md
- shot.mjs
- screens-onboarding.js
- screens-you.js
- Cuttable<I>
- screens-sessions.js
- context
- Harness Manager mobile companion
- Refused
- request
- Platform
- interact.mjs
- widgets.js
- Split Time · Designer B
- Shared brief: three design variations of Harness Manager
- Building Daybook into the real app: the standing brief for every phase
- screens-accounts.js
- Calibre widget studies — Designer B
- ProjectCmd
- Phone push relay
- page.mjs
- screens-requests.js
- screens-states.js
- words.rs
- LAST

## God Nodes (most connected - your core abstractions)
1. `Ctx` - 809 edges
2. `AppState` - 161 edges
3. `esc()` - 150 edges
4. `Profile` - 133 edges
5. `now_ms()` - 99 edges
6. `call()` - 76 edges
7. `Registry` - 70 edges
8. `s()` - 68 edges
9. `Cmd` - 66 edges
10. `icon()` - 62 edges

## Surprising Connections (you probably didn't know these)
- `Game history under Summaries` --references--> `recommendedFor()`  [INFERRED]
  docs/plans/mobile/PLAN.md → app/ui/home.js
- `Phase 7: removed` --references--> `syncChoices()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/computers.js
- `Phase 3: Sessions, the session page, Projects folded into Sessions` --references--> `redirectOld()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/core.js
- `Phase 1: foundation and shell` --references--> `renderNow()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/core.js
- `1. Feature list` --references--> `metricsOf()`  [INFERRED]
  docs/mobile-2026-11/codex-consultation.md → app/ui/limits.js

## Import Cycles
- 1-file cycle: `app/src-tauri/src/firewall.rs -> app/src-tauri/src/firewall.rs`
- 1-file cycle: `crates/core/src/journal.rs -> crates/core/src/journal.rs`
- 2-file cycle: `crates/companion-proto/src/identity.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/identity.rs`
- 2-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/lib.rs`
- 2-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs`
- 2-file cycle: `app/ui/projects.js -> app/ui/sessions.js -> app/ui/projects.js`
- 2-file cycle: `crates/push-relay/src/main.rs -> crates/push-relay/src/providers.rs -> crates/push-relay/src/main.rs`
- 3-file cycle: `crates/companion-proto/src/client.rs -> crates/companion-proto/src/identity.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/client.rs`
- 3-file cycle: `crates/companion-proto/src/identity.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/identity.rs`
- 3-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs`
- 3-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/seal.rs -> crates/companion-proto/src/lib.rs`
- 4-file cycle: `crates/companion-proto/src/client.rs -> crates/companion-proto/src/net.rs -> crates/companion-proto/src/identity.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/client.rs`
- 4-file cycle: `crates/companion-proto/src/identity.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/join.rs -> crates/companion-proto/src/identity.rs`
- 4-file cycle: `crates/companion-proto/src/join.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/join.rs`
- 4-file cycle: `crates/companion-proto/src/identity.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/seal.rs -> crates/companion-proto/src/identity.rs`
- 4-file cycle: `crates/core/src/ctx.rs -> crates/core/src/registry.rs -> crates/core/src/secrets.rs -> crates/core/src/sync/peer/store.rs -> crates/core/src/ctx.rs`

## Communities (203 total, 27 thin omitted)

### Community 0 - "accounts.js"
Cohesion: 0.05
Nodes (120): accountRow(), acctPane(), add, agoText(), atOf(), au, big(), blockedWhy() (+112 more)

### Community 1 - "call"
Cohesion: 0.07
Nodes (92): addDialog(), fieldDialog(), newInProject(), refreshLimits(), refreshNow(), removeAccount(), startable(), startDialog() (+84 more)

### Community 2 - "esc"
Cohesion: 0.06
Nodes (106): sessionLine(), tabProjects(), cdot(), computers(), computersStatus(), drawChip(), nameOf(), syncOn() (+98 more)

### Community 3 - "hub/src/lib.rs"
Cohesion: 0.07
Nodes (70): Addresses, After, after_auth(), AFTER_AUTH, checked_record(), chunk(), chunks(), Config (+62 more)

### Community 4 - "core.js"
Cohesion: 0.04
Nodes (99): find, needsRedraw(), redrawSoon(), refreshed(), CLI, EX, actions, applyTheme() (+91 more)

### Community 5 - "e2e.rs"
Cohesion: 0.10
Nodes (50): a_backup_leaves_the_transcripts_out_when_told_to_whatever_the_setting_says(), a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), a_permission_request_and_a_question_are_answered_from_the_app_and_the_terminal_answering_first_closes_them(), a_secret_left_out_of_the_arguments_is_read_from_piped_input(), a_session_hrm_run_started_reports_its_state_through_its_launch_hooks_and_one_started_elsewhere_has_none(), adding_an_antigravity_account_keeps_the_main_login(), all_text() (+42 more)

### Community 6 - "mcp.js"
Cohesion: 0.07
Nodes (55): action(), chain, patch(), shownTools(), view(), icon(), badge(), dlgError() (+47 more)

### Community 7 - "valid_name"
Cohesion: 0.24
Nodes (12): default_ps_registry(), detect_main_profiles(), first_run(), import_powershell(), ImportReport, dpapi_unprotect_hex(), detect(), import_powershell() (+4 more)

### Community 8 - "data_safety.rs"
Cohesion: 0.12
Nodes (28): a_backup_brings_back_a_lost_skill_and_the_list_and_keeps_the_state_before(), a_half_written_claude_json_is_left_alone(), a_name_that_differs_only_in_letter_case_is_the_same_account(), a_prompt_enabled_with_the_hrm_block_on_is_written_with_it_and_never_saved_with_it(), a_reply_logged_in_parts_gets_its_first_token_time_and_speed(), a_router_from_another_build_is_not_kept(), a_second_claude_account_starts_when_the_main_settings_cannot_be_mirrored(), a_server_removed_while_the_config_file_is_busy_is_removed_later() (+20 more)

### Community 9 - "util.rs"
Cohesion: 0.12
Nodes (16): a_capped_read_stops_at_the_cap(), a_safe_name_is_one_plain_path_part_on_any_system(), adopt_shell_path(), device_name(), login_shell_path(), make_private(), NamedLock, since_hours() (+8 more)

### Community 10 - "Cmd"
Cohesion: 0.04
Nodes (56): Cmd, Add, Archive, Backup, Cleanup, Computers, Harnesses, Hook (+48 more)

### Community 11 - "hooks.rs"
Cohesion: 0.11
Nodes (30): a_hook_entry_outlasts_its_window_and_the_desktop_waits_as_long_as_it_is_set_to(), a_hook_without_hrm_run_in_its_environment_records_nothing(), a_hook_writes_a_database_from_before_the_update(), APP_HEARTBEAT, app_is_present(), BASH, command(), decision() (+22 more)

### Community 12 - "router/src/lib.rs"
Cohesion: 0.11
Nodes (30): Provider, provider_presets(), Route, anthropic_call(), AppState, async_stream_like(), authorized(), Breaker (+22 more)

### Community 13 - "src/pairing.rs"
Cohesion: 0.15
Nodes (10): a_wrong_code_opens_nothing_and_shows_other_words(), answer(), both_sides_derive_one_key_and_the_same_words(), check_code(), Keyed, Pairing, parse_qr(), qr() (+2 more)

### Community 14 - "data_safety.rs"
Cohesion: 0.22
Nodes (13): a_submodule_url_is_not_the_remote(), aliases_merge_and_rename(), git_dir(), git_root(), no_folder_has_no_repository(), normalize_remote(), origin_url(), ports_and_at_signs_in_paths_do_not_split_a_repository() (+5 more)

### Community 15 - "app.e2e.mjs"
Cohesion: 0.04
Nodes (34): ./accounts.js, app, appLog, bin, codeload, codeloadHits, data, dialogs (+26 more)

### Community 16 - "listener.rs"
Cohesion: 0.20
Nodes (15): Arc<Ctx>, blocking(), chunk(), chunks(), hello(), hello_of(), Kept, kept() (+7 more)

### Community 17 - "secrets.rs"
Cohesion: 0.08
Nodes (40): a_secret_kept_as_a_file_moves_into_the_store_and_the_file_goes_once_it_reads_back(), B64, change(), check(), check_round_trips_a_probe_and_names_the_store(), delete(), delete_older(), delete_prefix() (+32 more)

### Community 18 - "apply_manifest"
Cohesion: 0.13
Nodes (17): a_name_with_a_path_in_it_is_no_computers_id(), a_record_older_than_the_one_kept_does_not_set_a_computers_name_and_incarnation_back(), apply(), apply_manifest(), learn_device(), merge(), note_gap(), pubkey_of() (+9 more)

### Community 19 - "src/transcripts.rs"
Cohesion: 0.08
Nodes (50): project_dir_name(), by_id(), session_dir_name(), start(), transcript_from_peers(), apply(), own_plain(), own_zst() (+42 more)

### Community 20 - "apps.rs"
Cohesion: 0.09
Nodes (48): AGY, an_apostrophe_in_a_path_stays_inside_its_quotes(), AppInfo, check(), CLAUDE, CODEX, Copy, each_kind_uninstalls_with_what_installed_it() (+40 more)

### Community 21 - "Profile"
Cohesion: 0.05
Nodes (16): all(), base_env(), Harness, ItemPaths, import_args(), model_name(), OpenCode, the_session_list_follows_the_database_also_when_it_was_remembered() (+8 more)

### Community 22 - "Ctx"
Cohesion: 0.13
Nodes (39): sync_items(), sync_soft(), app_install(), app_remove_copy(), app_uninstall(), app_update(), apps(), apps_latest() (+31 more)

### Community 23 - "cli_path/windows.rs"
Cohesion: 0.07
Nodes (20): add_and_remove_keep_every_other_code_unit(), add_entry(), check(), create(), delete(), entries(), fresh_path(), QUOTE (+12 more)

### Community 24 - "shared.rs"
Cohesion: 0.14
Nodes (27): copy_dir(), delete_skill_files(), import_skills(), install_skill(), remove_item(), skill_store(), sync(), sync_skills_dir() (+19 more)

### Community 25 - "src-tauri/src/main.rs"
Cohesion: 0.10
Nodes (26): cached(), call(), compute_page(), devtools_port(), dispatch(), import_mcp_now(), limits_popup(), main() (+18 more)

### Community 26 - "claude.rs"
Cohesion: 0.09
Nodes (12): AccountDoc, Claude, clean_prompt(), CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS (+4 more)

### Community 27 - "service.rs"
Cohesion: 0.09
Nodes (40): activity(), add_profile(), AddRequest, alias_project(), Breakdown, breakdown(), breakdown_of(), device_clause() (+32 more)

### Community 28 - "backup.rs"
Cohesion: 0.13
Nodes (34): a_failed_automatic_backup_is_tried_again_in_an_hour_not_at_every_round(), a_restore_does_not_say_who_owns_the_antigravity_login(), a_session_id_in_two_files_does_not_fail_the_backup_and_a_failed_one_leaves_no_part_file(), a_skill_file_named_outside_its_folder_is_not_restored(), another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup, checked() (+26 more)

### Community 29 - "hub.rs"
Cohesion: 0.07
Nodes (49): info(), bound(), carry(), CtxOf, decrypt(), delete_phone(), encrypt(), fetch_transcript() (+41 more)

### Community 30 - "peer/pairing.rs"
Cohesion: 0.11
Nodes (27): OnEvent, b64(), FAILURES, finish(), hello(), Host, join(), LIVES_MS (+19 more)

### Community 31 - "Registry"
Cohesion: 0.13
Nodes (11): add_prompt(), adopt_skills(), apply_hint(), enable_prompt(), linked_dirs(), prompt_files(), strip_hint(), unmanaged_skills() (+3 more)

### Community 32 - "dark"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 33 - "cli/src/main.rs"
Cohesion: 0.11
Nodes (28): ack(), ask_yes(), Cli, Quota, fmt_code(), fmt_reset(), fmt_tokens(), fresh_index() (+20 more)

### Community 34 - "Json"
Cohesion: 0.05
Nodes (37): ArchiveCmd, List, Now, Preview, Restore, Status, HubCmd, Invite (+29 more)

### Community 35 - "codex.rs"
Cohesion: 0.05
Nodes (48): transcript(), transcript_of(), parse_session(), a_rollout_read_a_line_at_a_time_is_what_its_text_parses_to(), base64_url_decode(), Codex, exit_code(), id_claims() (+40 more)

### Community 36 - "terminal/windows.rs"
Cohesion: 0.07
Nodes (19): a_second_driver_is_refused_before_writing(), Attributes, BRACKETED_PASTE, cancel_input(), cleanup_job(), command_line(), ConsoleMode, environment() (+11 more)

### Community 37 - "hub/src/tests.rs"
Cohesion: 0.06
Nodes (35): Client, is_own_listener(), Pinned, Proven, reach(), Via, b64(), a_code_does_not_take_over_a_computer_already_here() (+27 more)

### Community 38 - "companion/mailbox.rs"
Cohesion: 0.05
Nodes (46): stored(), answer_kept(), consume(), Decision, Ended, Reply, Silent, delete_later() (+38 more)

### Community 39 - "index.rs"
Cohesion: 0.14
Nodes (35): of(), a_changed_file_is_re_read_by_paths_and_nothing_else_moves(), a_parse_that_lands_before_the_refresh_writes_keeps_its_numbers(), a_removed_file_drops_its_row_and_swapped_fixtures_converge(), claude_file(), computer(), ids(), local_key() (+27 more)

### Community 40 - "control.rs"
Cohesion: 0.06
Nodes (24): a_wrong_token_or_replayed_command_cannot_write(), Action, Action<'a>, Reply, Stop, ConnectionIo, Control, dpapi() (+16 more)

### Community 41 - "hub_tests.rs"
Cohesion: 0.18
Nodes (25): chunk(), chunks(), delete_device(), delete_transcript(), devices(), emit(), events(), get_transcript() (+17 more)

### Community 42 - "convert.rs"
Cohesion: 0.16
Nodes (24): a_body_with_an_error_or_without_choices_is_no_answer(), an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), BILLING, deepseek_cache_hits_are_reported_apart_from_fresh_input(), failure(), interleaved_parallel_tool_calls_stay_apart(), INTROS (+16 more)

### Community 43 - "AppState"
Cohesion: 0.16
Nodes (27): AppState, open_path(), archive_now(), archive_preview(), archive_status(), autostart_set(), backup_create(), backup_delete() (+19 more)

### Community 44 - "items.rs"
Cohesion: 0.16
Nodes (21): add_mcp(), from_entry(), HINT_BODY, HINT_END, HINT_START, import_mcp(), import_mcp_all(), import_mcp_from() (+13 more)

### Community 45 - "peer/tests.rs"
Cohesion: 0.20
Nodes (33): status(), pull_all(), load(), a_connection_from_an_unpaired_certificate_is_refused(), a_journal_whose_start_a_relay_no_longer_holds_is_taken_at_once_and_what_was_passed_stays_on_its_card(), a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other(), a_stranger_gets_nothing_to_try_codes_on_and_the_real_join_still_works(), a_tampered_chunk_is_skipped() (+25 more)

### Community 46 - "Db"
Cohesion: 0.07
Nodes (23): add_column(), COLS, Db, hook_columns(), INDEX_SCHEMA, INDEX_TRIGGERS, prefix_end(), promote_columns() (+15 more)

### Community 47 - "join.rs"
Cohesion: 0.18
Nodes (16): an_exchange_under_way_is_held_to_the_deadline(), computer(), first_answering(), GRACE, Hello, HELLO, join(), join_any() (+8 more)

### Community 48 - "tauri.conf.json"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 49 - "journal.rs"
Cohesion: 0.13
Nodes (41): a_chunk_file_the_list_no_longer_names_is_removed_at_the_next_publish(), a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_file_name_from_another_computer_that_is_not_a_plain_name_is_never_opened(), a_limit_reading_goes_round_the_computers_once(), a_list_that_names_a_small_chunk_before_the_joined_one_that_covers_it_has_no_gap(), a_merged_session_and_its_tombstone(), a_publisher_that_could_not_take_the_lock_adds_its_chunk_and_joins_nothing() (+33 more)

### Community 50 - "restore.rs"
Cohesion: 0.17
Nodes (26): a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_source_must_be_there_and_a_restore_answers_the_welcome_back_question(), a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive(), adopt_needs_the_signing_key_of_that_computer(), adopt_takes_the_id_and_a_new_incarnation_and_is_refused_for_a_live_peers_id(), computer(), count() (+18 more)

### Community 51 - "vault.rs"
Cohesion: 0.08
Nodes (60): key_target(), delete_api_key(), remove_profile(), set_api_key(), new_seed(), ring_display(), seed_key(), a_snapshot_opens_only_as_its_own_computers_and_only_with_its_key() (+52 more)

### Community 52 - "companion/mod.rs"
Cohesion: 0.10
Nodes (41): Caller, Peer, Phone, account(), accounts(), accounts_of(), After, answer() (+33 more)

### Community 53 - "mcp_safety.rs"
Cohesion: 0.22
Nodes (20): a_changed_server_updates_only_its_own_keys_in_each_tools_entry(), a_list_written_by_an_older_version_moves_its_values_at_the_first_start(), a_restore_never_empties_a_value_this_computer_has(), a_sync_that_changes_nothing_does_not_write_the_tools_files(), a_value_emptied_in_an_edit_stays_empty(), a_value_not_set_on_this_computer_never_replaces_the_one_a_tool_has(), a_value_the_store_refuses_stays_in_the_list_file_and_out_of_backups(), ctx() (+12 more)

### Community 54 - "esc"
Cohesion: 0.14
Nodes (33): card(), dots(), keysRow(), mark(), phonesCard(), since(), syncCard(), keyStore() (+25 more)

### Community 55 - "ComputersCmd"
Cohesion: 0.12
Nodes (17): ComputersCmd, Forget, Join, Keys, Now, Pair, Peers, Serve (+9 more)

### Community 56 - "Runtime"
Cohesion: 0.10
Nodes (9): no_mdns_on_a_reachable_listener_is_an_announcement_to_try_again(), set_label(), forget(), peer_id(), phone_seam(), registration_took(), Runtime, Seam (+1 more)

### Community 57 - "sessions.rs"
Cohesion: 0.18
Nodes (22): opt(), answer(), archive_restore(), export_markdown(), file_stamp(), focus_console(), needs(), project_alias() (+14 more)

### Community 58 - "Mobile companion: implementation plan"
Cohesion: 0.13
Nodes (14): Contract: actions and receipts, Contract: companion API (`/c1`, on the peer listener, phone certificates only), Contract: phone enrollment, Contract: the desktop's phone operations (WP-M1 implements, WP-M2 calls), Contract: the hub, for phones, Contract: the push relay, Decided with the plan (26 Nov 2026), Decisions already made (+6 more)

### Community 59 - "joined"
Cohesion: 0.20
Nodes (28): has_ring(), rendezvous_of(), rendezvous_pairs(), ring_enter(), ring_show(), a_chunk_the_hub_dropped_is_not_sent_again(), a_key_travels_through_the_hub_sealed_and_a_replaced_one_wins(), a_round_with_nothing_new_writes_nothing_so_the_computers_do_not_keep_each_other_going() (+20 more)

### Community 60 - "s"
Cohesion: 0.21
Nodes (20): account_stats(), add(), detail(), limits_extra(), login_cancel(), login_poll(), login_start(), login_submit() (+12 more)

### Community 61 - "recommend.rs"
Cohesion: 0.07
Nodes (44): five_hour_first_is_kept_where_the_phone_reads_it(), a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, BUCKETS, caps(), dashboard(), forecast() (+36 more)

### Community 62 - "agy.rs"
Cohesion: 0.08
Nodes (18): a_conversation_is_read_again_when_its_database_moved_also_when_it_was_remembered(), ACTIVE_KEY, Agy, can_swap(), has_uuid(), live_target(), looks_like_id(), looks_nested() (+10 more)

### Community 63 - "watch.rs"
Cohesion: 0.12
Nodes (11): CtxOf, dirs_of(), OnRefresh, QUIET, QUIET_FOR, RECHECK, run(), SETTLE (+3 more)

### Community 64 - "bench.rs"
Cohesion: 0.13
Nodes (20): append(), claude_session(), counts(), DAY, files_of(), generate(), iso(), main() (+12 more)

### Community 65 - "mailbox_tests.rs"
Cohesion: 0.10
Nodes (72): HubJoining, DesktopPayload, pair_start(), pass(), a_backlog_stays_bounded_and_goes_with_its_enrollment(), a_correctly_signed_approval_of_another_exchange_is_refused(), a_decided_reply_is_kept_and_sent_as_decided(), a_deletion_the_hub_missed_is_kept_and_done_later_for_that_enrollment_only() (+64 more)

### Community 66 - "caddy"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 67 - "ops.rs"
Cohesion: 0.15
Nodes (11): every_operation_the_interface_calls_is_in_the_table(), Handler, NO_CHANGE, NO_LOCK, Op, op(), OPS, PAGE (+3 more)

### Community 68 - "PiLike"
Cohesion: 0.07
Nodes (15): OMP, each_file_parallel(), a_models_file_that_does_not_parse_is_left_as_it_is(), entry_ts(), header(), PI, PiLike, usage_rows() (+7 more)

### Community 69 - "firewall.rs"
Cohesion: 0.12
Nodes (21): allow(), allow_script(), allowed_on_public_only_is_blocked_on_the_private_home_network_and_fixable(), an_allow_rule_for_private_or_any_lets_it_in_and_a_block_rule_wins(), check(), check_script(), each(), encoded() (+13 more)

### Community 70 - "jobs"
Cohesion: 0.11
Nodes (20): env, if, needs, runs-on, env, needs, outputs, runs-on (+12 more)

### Community 71 - "mdns.rs"
Cohesion: 0.13
Nodes (9): Found, FOUND, lookup(), Mdns, note(), pairing_host(), props(), TY (+1 more)

### Community 72 - "archive.rs"
Cohesion: 0.12
Nodes (48): a_big_session_idle_for_a_day_is_archived_before_its_age_and_a_small_one_is_not(), a_claude_account_is_flagged_while_nothing_copies_its_sessions_before_claude_code_deletes_them(), a_session_the_tool_lost_comes_back_from_a_backup_with_its_transcript_and_restores(), AAD, an_archived_session_is_restored_byte_for_byte_where_the_tool_looks_and_resumes_as_usual(), archivable(), archive_now(), archive_one() (+40 more)

### Community 73 - "pricing.rs"
Cohesion: 0.22
Nodes (15): a_session_is_found_among_the_requests_of_every_account_by_its_id(), a_read_of_the_price_list_gives_what_is_stored_and_never_starts_a_download(), builtin(), DAY_MS, deepseek_list_prices_are_built_in_and_beat_the_catalog(), fetch(), find(), finds_prices_across_name_forms() (+7 more)

### Community 74 - "identity.rs"
Cohesion: 0.16
Nodes (10): one_certificate_is_never_two_identities(), b64(), Identity, make_cert(), pem_to_der(), PKCS8_PREFIX, pubkey(), record_ok() (+2 more)

### Community 75 - "write_atomic"
Cohesion: 0.16
Nodes (17): mirror(), presence_tick(), round(), device_record(), Folder, mine(), others(), presence() (+9 more)

### Community 76 - "actions.rs"
Cohesion: 0.07
Nodes (43): Status, Accepted, AlreadyHandled, Expired, Unavailable, Unknown, ACCEPTED, ask_gone() (+35 more)

### Community 77 - "sessions"
Cohesion: 0.24
Nodes (13): filter_sql(), fts_query(), group_keys(), grouped_sessions(), Lite, lite_of(), project_index(), ProjectGroup (+5 more)

### Community 78 - "companion/tests.rs"
Cohesion: 0.08
Nodes (69): Action, ActionKind, Answer, Reply, Stop, Joining, act(), a_cancel_for_a_replaced_attempt_never_stops_the_new_one() (+61 more)

### Community 79 - "AppState"
Cohesion: 0.12
Nodes (29): computers_forget(), computers_now(), computers_pair_cancel(), computers_pair_join(), computers_pair_start(), computers_set(), computers_set_peer(), computers_status() (+21 more)

### Community 80 - "calibre.js"
Cohesion: 0.10
Nodes (47): account(), BADGES, badgeSheet(), banner(), BANNERS, chrome(), countdown(), countUp() (+39 more)

### Community 81 - "start_phone"
Cohesion: 0.23
Nodes (6): interfaces(), lan_addresses(), phone_hosts(), PhoneHost, start_phone(), a_phone_is_offered_the_lan_addresses_then_the_local_name_then_the_bare_one()

### Community 82 - "src/mailbox.rs"
Cohesion: 0.07
Nodes (35): a_computer_clock_ahead_does_not_hide_a_withheld_snapshot(), a_public_or_mapped_public_peer_is_not_private(), a_slot_is_handled_once_and_only_when_it_opened(), ahead(), an_envelope_opens_only_where_it_was_written(), an_old_snapshot_or_a_silent_hub_is_stale(), ANSWER_WAIT, ED25519_SPKI (+27 more)

### Community 83 - "launch.rs"
Cohesion: 0.11
Nodes (16): fatal(), download_repo(), get(), key(), new_console(), open_terminal(), Recorded, set() (+8 more)

### Community 84 - "with"
Cohesion: 0.14
Nodes (14): the_file_manager_opens_a_folder_and_shows_a_file_in_its_folder(), with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson (+6 more)

### Community 85 - "Mailbox"
Cohesion: 0.10
Nodes (20): Receipt, a_cancelled_call_leaves_no_waiter(), a_page_that_makes_no_progress_ends_the_look(), Answer, hub(), listing(), Mailbox, mailbox() (+12 more)

### Community 86 - "skill_store"
Cohesion: 0.29
Nodes (7): check_skill_updates(), dir_hash(), fetch_github_dir(), fetch_github_ref(), repo_skills(), Repos, skill_front()

### Community 87 - "api.rs"
Cohesion: 0.09
Nodes (34): Account, AccountOne, Accounts, Allowed, API, Computer, DayTokens, Event (+26 more)

### Community 88 - "linux"
Cohesion: 0.17
Nodes (13): HRM_CRED_PREFIX, jobs, linux, macos, test, env, runs-on, timeout-minutes (+5 more)

### Community 89 - "release.yml"
Cohesion: 0.12
Nodes (16): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, tag (+8 more)

### Community 90 - "app/package.json"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 91 - "ensure_router"
Cohesion: 0.19
Nodes (12): hrm_exe(), endpoint_context(), ensure_router(), health(), Profile, random_token(), router_answer(), router_endpoint() (+4 more)

### Community 92 - "with"
Cohesion: 0.18
Nodes (11): with, cache, cache-dependency-path, clean, if-no-files-found, name, node-version, path (+3 more)

### Community 93 - "arc"
Cohesion: 0.22
Nodes (7): RouterCmd, Log, Models, Serve, Status, Stop, run()

### Community 94 - "result"
Cohesion: 0.29
Nodes (4): stop(), stopped(), run_shim(), SHIM_COMMAND

### Community 95 - "push-relay/src/main.rs"
Cohesion: 0.11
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

### Community 99 - "exec"
Cohesion: 0.24
Nodes (11): archiveGroup(), click(), drawn(), exec(), hasText(), nav(), shot(), sleep() (+3 more)

### Community 100 - "e2e/package.json"
Cohesion: 0.25
Nodes (8): devDependencies, playwright-core@^1.64.1, name, private, scripts, test, type, playwright-core

### Community 101 - "build"
Cohesion: 0.12
Nodes (16): continue-on-error, needs, runs-on, strategy, timeout-minutes, bundles, experimental, ext (+8 more)

### Community 102 - "SkillCmd"
Cohesion: 0.25
Nodes (8): SkillCmd, Check, Disable, Enable, Import, Install, List, Remove

### Community 103 - "cli_path.rs"
Cohesion: 0.22
Nodes (21): appimage_start(), desktop_exe(), dismiss_offer(), destination(), digest(), image_for(), install(), installed_cli() (+13 more)

### Community 104 - "conn.rs"
Cohesion: 0.09
Nodes (14): a_cut_connection_fails_the_read_it_waits_in_and_is_no_longer_counted(), Acceptor, closed_connections_leave_the_registry_as_new_ones_come(), connected(), current(), cut_where(), Cuttable, Flag (+6 more)

### Community 105 - "PromptCmd"
Cohesion: 0.40
Nodes (5): PromptCmd, Add, Enable, List, Show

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

### Community 112 - "usage.rs"
Cohesion: 0.46
Nodes (6): home(), requests(), today(), usage(), usage_csv(), use_next_prefer()

### Community 113 - "Harness Manager UI Main HTML"
Cohesion: 0.29
Nodes (7): Antigravity Icon SVG, Claude Code Icon SVG, Codex Icon SVG, Oh My Pi Icon SVG, OpenCode Icon SVG, Pi Icon SVG, Harness Manager UI Main HTML

### Community 114 - "net.rs"
Cohesion: 0.09
Nodes (11): exchange(), ANSWER, CONNECT, handshake(), MAX_ANSWER, Pinned, request(), send() (+3 more)

### Community 116 - "design.e2e.mjs"
Cohesion: 0.20
Nodes (9): ./core.js, designTests(), FIND, LIT, PAGES, PARTS, SMALL_TEXT_ALLOWED, TAB (+1 more)

### Community 117 - "log.rs"
Cohesion: 0.21
Nodes (9): error(), file(), init(), log_panics(), MAX, rank(), round(), SINK (+1 more)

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
Cohesion: 0.29
Nodes (6): Tool Icons README, The Hub Docker Compose Configuration, The Hub Service README, Harness Manager Architecture and Design, Harness Manager Command Line Reference, Harness Manager Security Policy

### Community 130 - "Harness Manager"
Cohesion: 0.14
Nodes (15): hrm(), Command line, Contributing, Example: Claude Code and Codex on a model gateway of your own, FAQ, Features, Harness Manager, How it works (+7 more)

### Community 138 - "screens-platforms.js"
Cohesion: 0.08
Nodes (33): 1. Calibre (picked), 2. Field ledger, 3. Almanac, Android adaptations, Checkpoint 1, revision 1 (art-director review, 25 Nov 2026), Designer A: Calibre (checkpoint 1 and the full design), Flutter mapping, Flutter mapping (outline; full version after review) (+25 more)

### Community 140 - "super"
Cohesion: 0.11
Nodes (16): PKCS8_PREFIX, b64(), random(), unb64(), approval_ok(), the_key_must_be_the_certificates_own(), a_low_order_key_is_refused(), cipher() (+8 more)

### Community 141 - "registry.rs"
Cohesion: 0.14
Nodes (10): skill_repos(), Kind, ApiKey, Routed, Subscription, OWN_ROUTE, Prompt, SkillRepo (+2 more)

### Community 144 - "providers.rs"
Cohesion: 0.12
Nodes (17): ALERT, Apns, apns_message(), ApnsConfig, Delivery, InvalidToken, Sent, Fcm (+9 more)

### Community 147 - "store.rs"
Cohesion: 0.18
Nodes (26): cut(), a_join_gives_way_to_a_publisher_that_changed_the_list_meanwhile_and_a_listed_file_that_is_gone_is_cut_again(), cut_each(), Entry, line(), outbox(), publish(), threads_that_add_join_and_mend_at_once_leave_a_whole_list() (+18 more)

### Community 148 - "android"
Cohesion: 0.14
Nodes (14): defaults, env, if, needs, runs-on, timeout-minutes, run, APP_REPO (+6 more)

### Community 149 - "rust_builder/pubspec.yaml"
Cohesion: 0.26
Nodes (9): both_tools_are_registered_with_their_homes_and_caps(), copy_tree(), ctx(), fixtures(), importing_twice_stores_every_row_once(), oh_my_pi_rows_skip_the_title_slot_and_count_model_usage(), pi_usage_rows_count_every_model_call_with_cache_and_timing(), read() (+1 more)

### Community 150 - "Client"
Cohesion: 0.15
Nodes (3): Client, seg(), json()

### Community 151 - "Quota"
Cohesion: 0.13
Nodes (10): an_account_read_later_on_another_computer_shows_that_reading(), Change, Identity, Quota, QuotaTier, Step, UnusedReset, UsageCredits (+2 more)

### Community 152 - "hold"
Cohesion: 0.25
Nodes (23): a_guarded_answer_holds_only_at_the_claimed_version_and_before_the_deadline(), a_hook_that_cannot_record_fails_at_once_and_the_desktop_still_answers(), a_later_event_closes_the_request_the_terminal_answered_and_a_late_answer_is_dropped(), a_permission_request_waits_for_the_apps_answer_and_prints_it_once(), a_phone(), a_phone_answers_a_request_only_within_300_s_of_its_opening(), a_question_is_answered_with_its_own_options_in_updated_input(), a_question_that_asks_for_permission_is_still_a_question_and_waits_as_long_as_a_permission() (+15 more)

### Community 153 - "now_ms"
Cohesion: 0.20
Nodes (11): now_ms(), a_fast_sender_cannot_replay_when_its_rate_limit_slot_expires(), authentication_binds_the_body_method_and_time_and_rejects_concurrent_replay(), bad_auth_is_limited_across_wakes_and_deletes(), FakeProvider, legacy_duplicates_and_capacity_still_allow_rotating_an_existing_token(), only_permanent_token_rejection_removes_the_registration(), rate_limit_is_per_handle_and_leaves_unregistration_available() (+3 more)

### Community 154 - "sweep.rs"
Cohesion: 0.26
Nodes (17): a_skill_replacement_that_stopped_halfway_is_put_right(), age_ms(), ctx(), dir_bytes(), files(), hourly(), is_tmp(), leftovers_go_from_the_folders_it_writes_to_and_nothing_else_does() (+9 more)

### Community 155 - ".result"
Cohesion: 0.15
Nodes (12): pem_to_der(), Outcome, Approved, Expired, Pending, Refused, approval_binding(), fetched_refusal() (+4 more)

### Community 156 - "PhoneIdentity"
Cohesion: 0.15
Nodes (4): Ed, PhoneIdentity, the_same_secrets_give_the_same_certificate_and_keys(), join_hub_qr()

### Community 157 - "hrm-push-relay"
Cohesion: 0.11
Nodes (17): context, dockerfile, build, cap_drop, networks, read_only, restart, security_opt (+9 more)

### Community 158 - "ref_file"
Cohesion: 0.11
Nodes (9): errs, errs, ph, errs, [page, name, flag], els, errs, [page, prefix = page.replace('.html', ''), flag] (+1 more)

### Community 159 - "fakeharness/src/main.rs"
Cohesion: 0.26
Nodes (14): agy(), b64url(), claude(), codex(), email(), fire_hook(), has_cred(), home() (+6 more)

### Community 160 - "macos.rs"
Cohesion: 0.31
Nodes (8): LINK, links_only_to_an_installed_app(), OWNED, privileged_link(), set(), source(), stable_bundle(), status()

### Community 161 - "design-b/review.mjs"
Cohesion: 0.15
Nodes (7): boards, errs, live, name(), errors, shot(), still()

### Community 162 - "Value"
Cohesion: 0.32
Nodes (6): on(), a_change_of_the_computers_settings_ends_with_a_round_whenever_anything_syncs(), computers_round(), computers_set(), ProjectStat, Q

### Community 163 - "ctx"
Cohesion: 0.21
Nodes (15): a_route_is_checked_the_same_for_the_window_and_the_command_line(), a_session_resumes_in_the_folder_given_or_its_own_and_a_folder_that_is_not_there_is_refused(), a_skill_is_installed_ticked_and_linked_in_one_step_and_an_unknown_tool_is_refused_first(), an_mcp_server_is_saved_by_one_rule_for_the_window_and_the_command_line(), ctx(), imported_skills_reach_the_tools_other_accounts_at_once(), live_limits_are_refused_for_accounts_no_tool_reads_them_for(), refused() (+7 more)

### Community 164 - "start"
Cohesion: 0.32
Nodes (3): listening(), Listener, start()

### Community 165 - "pane.js"
Cohesion: 0.24
Nodes (13): readDetail(), close(), drawWithPane(), focusSelected(), inside(), listOf(), pages, paneHtml() (+5 more)

### Community 166 - "phones.rs"
Cohesion: 0.07
Nodes (49): Grants, PhonePayload, caller_of(), new_requests(), notify(), wake_url(), a_certificate_is_let_in_only_for_its_one_holder(), a_desktop_upgrade_moves_existing_secrets_and_retires_them_on_repair_or_revocation() (+41 more)

### Community 167 - "src/push.rs"
Cohesion: 0.19
Nodes (10): Kind, Live, Needs, Registration, request_mac(), SIGNATURE, signature(), TIMESTAMP (+2 more)

### Community 168 - "Harness Manager mobile: high-fidelity design brief"
Cohesion: 0.14
Nodes (13): Approved scope (the owner kept every item of review 1), Avoid, Checkpoint 1 (do this first, then stop), Design pillars, Designer A: everything in the "What to deliver" list above, Designer B: a second set of widget variations, in Calibre, Full phase (after review 2), Harness Manager mobile: high-fidelity design brief (+5 more)

### Community 169 - "runs"
Cohesion: 0.26
Nodes (10): hook_is_live(), missing_or_reused_hook_processes_cannot_receive_answers(), runs(), alive(), by_name(), cwd_of(), kill(), names_now() (+2 more)

### Community 170 - "Update"
Cohesion: 0.22
Nodes (9): Need, Update, Changed, Needs, Other, Revoked, RunState, alerted() (+1 more)

### Community 172 - "peers"
Cohesion: 0.31
Nodes (11): a_presence_asked_for_live_is_taken_after_the_other_clock_was_set_back_and_an_older_stored_copy_is_not(), device_names(), fresh(), open_elsewhere(), Peer, peers(), decorate(), projects() (+3 more)

### Community 173 - "leave"
Cohesion: 0.38
Nodes (10): configure(), leave(), leave_owed(), normalize_url(), owed_key(), set_owed(), a_removal_owed_on_one_hub_stays_when_another_hub_is_left_or_joined(), token_target_for() (+2 more)

### Community 174 - "codex-analysis.md"
Cohesion: 0.20
Nodes (9): 1. Positioning, 2. UX audit, 3. The main details, 4. Recommended navigation, 5. Three design concepts, 6. First mockups, Basecamp — a playable map of projects and accounts, Daybook — a calm, project-first workspace (+1 more)

### Community 175 - "shot.mjs"
Cohesion: 0.20
Nodes (6): { chromium }, file, here, out, require, [variation, ...hashes]

### Community 176 - "screens-onboarding.js"
Cohesion: 0.27
Nodes (7): appIcon(), code(), GRANTS, notify(), qr(), scan(), welcome()

### Community 177 - "screens-you.js"
Cohesion: 0.38
Nodes (8): customize(), group(), miniPreview(), more(), notifs(), settings(), sw(), you()

### Community 179 - "screens-sessions.js"
Cohesion: 0.28
Nodes (7): EARLIER, RUNNING, session(), sessionNoControl(), sessions(), sRow(), ST

### Community 180 - "context"
Cohesion: 0.32
Nodes (3): a_settings_file_with_keys_no_longer_known_still_loads(), data_dir(), Settings

### Community 181 - "Harness Manager mobile companion"
Cohesion: 0.25
Nodes (7): 2. Registration and activation, 3. Screen and sheet inventory, 4. Widget concepts, 5. Professional gamification, 6. Open questions and release risks, Harness Manager mobile companion, What the phone may safely offer on a session

### Community 182 - "Refused"
Cohesion: 0.29
Nodes (4): ConnectError, Revoked, Unreachable, Refused

### Community 183 - "request"
Cohesion: 0.43
Nodes (7): phone_expiry(), phone_view(), request(), requests_of(), Ask, ended_questions(), Run

### Community 184 - "Platform"
Cohesion: 0.29
Nodes (5): Platform, Android, Ios, Register, Provider

### Community 185 - "interact.mjs"
Cohesion: 0.29
Nodes (6): errs, grip, home, home2, perm, permD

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
Cohesion: 0.40
Nodes (3): ACCTS, computers(), route()

### Community 191 - "Calibre widget studies — Designer B"
Cohesion: 0.33
Nodes (5): Calibre widget studies — Designer B, Choosing a face, Platform handoff, Reading the numbers, Review evidence

### Community 192 - "ProjectCmd"
Cohesion: 0.40
Nodes (5): ProjectCmd, List, Merge, Rename, Reset

### Community 193 - "Phone push relay"
Cohesion: 0.40
Nodes (4): Owner credentials, Phone push relay, Start it, Wire contract

### Community 195 - "page.mjs"
Cohesion: 0.40
Nodes (3): head, [out, title, body], scripts

## Knowledge Gaps
- **197 isolated node(s):** `hrm-app`, `Path`, `List`, `Show`, `Add` (+192 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1244 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **27 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ctx` connect `Ctx` to `valid_name`, `data_safety.rs`, `util.rs`, `hooks.rs`, `router/src/lib.rs`, `listener.rs`, `secrets.rs`, `apply_manifest`, `src/transcripts.rs`, `apps.rs`, `Profile`, `shared.rs`, `src-tauri/src/main.rs`, `claude.rs`, `service.rs`, `backup.rs`, `hub.rs`, `peer/pairing.rs`, `Registry`, `cli/src/main.rs`, `codex.rs`, `terminal/windows.rs`, `hub/src/tests.rs`, `companion/mailbox.rs`, `index.rs`, `control.rs`, `AppState`, `items.rs`, `peer/tests.rs`, `Db`, `journal.rs`, `restore.rs`, `vault.rs`, `companion/mod.rs`, `mcp_safety.rs`, `Runtime`, `sessions.rs`, `joined`, `s`, `recommend.rs`, `agy.rs`, `watch.rs`, `bench.rs`, `mailbox_tests.rs`, `ops.rs`, `PiLike`, `firewall.rs`, `archive.rs`, `pricing.rs`, `identity.rs`, `write_atomic`, `actions.rs`, `sessions`, `companion/tests.rs`, `AppState`, `start_phone`, `skill_store`, `api.rs`, `ensure_router`, `arc`, `session_hooks.rs`, `cli_path.rs`, `conn.rs`, `usage.rs`, `Paired`, `store.rs`, `rust_builder/pubspec.yaml`, `Quota`, `hold`, `sweep.rs`, `macos.rs`, `Value`, `ctx`, `start`, `phones.rs`, `runs`, `peers`, `leave`, `context`, `request`?**
  _High betweenness centrality (0.261) - this node is a cross-community bridge._
- **Are the 22 inferred relationships involving `Ctx` (e.g. with `check()` and `recount()`) actually correct?**
  _`Ctx` has 22 INFERRED edges - model-reasoned connections that need verification._
- **What connects `hrm-app`, `Path`, `List` to the rest of the system?**
  _197 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `accounts.js` be split into smaller, more focused modules?**
  _Cohesion score 0.04609523809523809 - nodes in this community are weakly interconnected._
- **Why does `Registry` connect `Registry` to `valid_name`, `data_safety.rs`, `router/src/lib.rs`, `registry.rs`, `data_safety.rs`, `src/transcripts.rs`, `rust_builder/pubspec.yaml`, `Ctx`, `cli_path/windows.rs`, `shared.rs`, `Profile`, `service.rs`, `ctx`, `index.rs`, `items.rs`, `peers`, `vault.rs`, `context`, `recommend.rs`, `archive.rs`, `skill_store`?**
  _High betweenness centrality (0.021) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `Profile` (e.g. with `import_mcp_from()` and `own_plain()`) actually correct?**
  _`Profile` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `call` be split into smaller, more focused modules?**
  _Cohesion score 0.07462402436702836 - nodes in this community are weakly interconnected._