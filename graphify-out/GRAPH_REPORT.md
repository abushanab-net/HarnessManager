# Graph Report - HarnessManager  (2026-12-17)

## Corpus Check
- 301 files · ~710,908 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 71 file(s) not represented in the graph (top: (none) 20, .jsonl 8, .xml 8)

## Summary
- 6859 nodes · 19772 edges · 273 communities (217 shown, 56 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1214 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `7953a9df`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- accounts.js
- call
- sessions.js
- hub/src/lib.rs
- core.js
- e2e.rs
- mcp.js
- Harness
- src/pairing.rs
- phones.rs
- Cmd
- Profile
- router/src/lib.rs
- mail.rs
- src/mailbox.rs
- app.e2e.mjs
- sweep.rs
- secrets.rs
- data_safety.rs
- src/transcripts.rs
- apps.rs
- round
- AppState
- cli_path/windows.rs
- restore.rs
- src-tauri/src/main.rs
- frb_generated.dart
- service.rs
- mdns.rs
- json
- peer/pairing.rs
- Agy
- dark
- cli/src/main.rs
- Registry
- companion/mod.rs
- terminal/windows.rs
- src/tests.rs
- mobile-host/src/main.rs
- index.rs
- control.rs
- .result
- convert.rs
- bench.rs
- firewall.rs
- companion/tests.rs
- Ctx
- computers.js
- tauri.conf.json
- result
- joined
- palette.js
- SessionMeta
- SessionMeta
- esc
- sync/accounts.rs
- journal.rs
- peer/tests.rs
- frb_generated.io.dart
- backup.rs
- _
- util.rs
- PhoneHost
- listener.rs
- tls.rs
- vault.rs
- caddy
- Db
- precompile_binaries.dart
- now_ms
- jobs
- context
- agy.rs
- router_e2e.rs
- RouterCmd
- actions.rs
- settings.rs
- archive.rs
- Runtime
- companion/mailbox.rs
- SessionFilter
- warn
- mailbox_tests.rs
- items.rs
- with
- calibre.js
- hub_tests.rs
- src/accounts.rs
- linux
- release.yml
- app/package.json
- ComputersCmd
- with
- dash.rs
- cargo.dart
- net.rs
- steps
- env
- Mobile companion: implementation plan
- peer/client.rs
- hold
- build
- Shared
- linux.rs
- context
- Client
- api.rs
- ci.yml
- steps
- on
- hub
- installer-hooks-test.ps1
- main.dart
- Harness Manager UI Main HTML
- SseDecode
- push-relay/src/main.rs
- design.e2e.mjs
- src/client.rs
- macos-signing-secrets.sh
- default.json
- bundle
- providers.rs
- calibre.checkpoint.js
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
- conn.rs
- Harness Manager Limits Popup HTML
- api/pairing.rs
- fakeharness
- hrm-hub
- peer/mod.rs
- OpenCode
- screens-platforms.js
- builder.dart
- src/identity.rs
- Sessions: sub-agents, forks and sessions started inside another
- join.rs
- rust_builder/pubspec.yaml
- links.rs
- util.dart
- pairing.dart
- db.rs
- options.dart
- AskReceiver.kt
- instant
- fakeharness/src/main.rs
- push-relay/src/tests.rs
- environment.dart
- dependencies
- Community 165
- pricing.rs
- src/build_tool.dart
- hub.rs
- hm_spike/pubspec.yaml
- AppDelegate
- companion/push.rs
- rustup.dart
- crate::api::pairing::PhoneIdentity
- events.rs
- interact.mjs
- target.dart
- shared.rs
- Harness Manager mobile companion
- hrm-push-relay
- plugin.gradle
- design-b/review.mjs
- mcp_safety.rs
- peer/identity.rs
- crate_hash.dart
- mailbox_tests.rs
- PlatformGeneralizedUint8ListPtr
- Harness Manager mobile: high-fidelity design brief
- android
- store.rs
- related_sessions.rs
- dart:io
- deserialize
- build_pod.sh
- RustLib
- mtls.dart
- a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other
- codex-analysis.md
- shot.mjs
- screens-onboarding.js
- screens-you.js
- C1
- terminal.rs
- Value
- screens-sessions.js
- pane.js
- session_hooks.rs
- enrolled
- McpCmd
- widgets.js
- Split Time · Designer B
- C1Impl
- by_id
- Shared brief: three design variations of Harness Manager
- Building Daybook into the real app: the standing brief for every phase
- screens-accounts.js
- proto-test.mjs
- Calibre widget studies — Designer B
- hm_spike/analysis_options.yaml
- Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge
- Spike: a permission decision that arrives after the terminal answered
- Mobile companion, phase 0: what the spikes found
- Spike: mutual TLS from the phone
- Cuttable<I>
- log.rs
- var
- Phone push relay
- page.mjs
- dart_cli/pubspec.yaml
- open
- Json
- .running
- screens-requests.js
- screens-states.js
- build_tool/analysis_options.yaml
- RustLibWasmModule
- BaseWire
- words.rs
- bin/build_tool.dart
- lib/build_tool.dart
- LaunchImage.imageset/README.md
- run_build_tool.sh
- mobile-host/README.md
- hm_spike_core
- mobile-spike-host
- Paired
- mcp.rs
- ModeSequence
- SkillCmd
- start
- library.rs
- here
- Arc<Ctx>

## God Nodes (most connected - your core abstractions)
1. `Ctx` - 949 edges
2. `AppState` - 177 edges
3. `esc()` - 170 edges
4. `Profile` - 143 edges
5. `now_ms()` - 142 edges
6. `Registry` - 91 edges
7. `call()` - 84 edges
8. `s()` - 82 edges
9. `_` - 78 edges
10. `icon()` - 76 edges

## Surprising Connections (you probably didn't know these)
- `Game history under Summaries` --references--> `recommendedFor()`  [INFERRED]
  docs/plans/mobile/PLAN.md → app/ui/home.js
- `Phase 1: foundation and shell` --references--> `drawChip()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/computers.js
- `Phase 7: removed` --references--> `syncChoices()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/computers.js
- `Phase 7: the sweep before removal` --references--> `limitLabel()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/limits.js
- `Phase 3: Sessions, the session page, Projects folded into Sessions` --references--> `paneHtml()`  [INFERRED]
  design/variations/shared/DEAD.md → app/ui/pane.js

## Import Cycles
- 1-file cycle: `app/src-tauri/src/firewall.rs -> app/src-tauri/src/firewall.rs`
- 2-file cycle: `crates/core/src/ctx.rs -> crates/core/src/lib.rs -> crates/core/src/ctx.rs`
- 2-file cycle: `crates/core/src/harness/mod.rs -> crates/core/src/transcripts.rs -> crates/core/src/harness/mod.rs`
- 2-file cycle: `app/ui/projects.js -> app/ui/sessions.js -> app/ui/projects.js`
- 2-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/mailbox.rs -> crates/companion-proto/src/lib.rs`
- 2-file cycle: `crates/companion-proto/src/lib.rs -> crates/companion-proto/src/pairing.rs -> crates/companion-proto/src/lib.rs`
- 2-file cycle: `crates/companion-proto/src/client.rs -> crates/companion-proto/src/lib.rs -> crates/companion-proto/src/client.rs`
- 2-file cycle: `crates/push-relay/src/main.rs -> crates/push-relay/src/providers.rs -> crates/push-relay/src/main.rs`
- 2-file cycle: `crates/core/src/cli_path.rs -> crates/core/src/cli_path/linux.rs -> crates/core/src/cli_path.rs`
- 2-file cycle: `crates/core/src/companion/conn.rs -> crates/core/src/companion/mod.rs -> crates/core/src/companion/conn.rs`
- 2-file cycle: `crates/core/src/journal.rs -> crates/core/src/sync/peer/mod.rs -> crates/core/src/journal.rs`
- 2-file cycle: `crates/core/src/sync/transcripts.rs -> crates/core/src/transcripts.rs -> crates/core/src/sync/transcripts.rs`
- 2-file cycle: `crates/core/src/terminal.rs -> crates/core/src/terminal/windows.rs -> crates/core/src/terminal.rs`
- 3-file cycle: `crates/core/src/ctx.rs -> crates/core/src/util.rs -> crates/core/src/lib.rs -> crates/core/src/ctx.rs`
- 3-file cycle: `crates/core/src/lib.rs -> crates/core/src/registry.rs -> crates/core/src/util.rs -> crates/core/src/lib.rs`
- 3-file cycle: `crates/core/src/ctx.rs -> crates/core/src/db.rs -> crates/core/src/lib.rs -> crates/core/src/ctx.rs`
- 3-file cycle: `crates/core/src/lib.rs -> crates/core/src/registry.rs -> crates/core/src/secrets.rs -> crates/core/src/lib.rs`
- 3-file cycle: `crates/core/src/journal.rs -> crates/core/src/sync/peer/mod.rs -> crates/core/src/sync/peer/client.rs -> crates/core/src/journal.rs`
- 3-file cycle: `crates/core/src/harness/mod.rs -> crates/core/src/transcripts.rs -> crates/core/src/sync/folder.rs -> crates/core/src/harness/mod.rs`
- 3-file cycle: `crates/core/src/harness/mod.rs -> crates/core/src/transcripts.rs -> crates/core/src/sync/transcripts.rs -> crates/core/src/harness/mod.rs`

## Communities (273 total, 56 thin omitted)

### Community 0 - "accounts.js"
Cohesion: 0.04
Nodes (160): accountRow(), acctOrder, acctPane(), add, atOf(), au, barChart(), big() (+152 more)

### Community 1 - "call"
Cohesion: 0.08
Nodes (70): addDialog(), bringDialog(), fieldDialog(), loginQueue(), newInProject(), refreshLimits(), refreshNow(), removeAccount() (+62 more)

### Community 2 - "sessions.js"
Cohesion: 0.07
Nodes (78): acctEmail(), groupHtml(), markHtml(), needsGroupMark(), needsMark(), runOf(), esc(), hm() (+70 more)

### Community 3 - "hub/src/lib.rs"
Cohesion: 0.07
Nodes (74): accounts(), Addresses, After, after_auth(), AFTER_AUTH, checked_record(), chunk(), chunks() (+66 more)

### Community 4 - "core.js"
Cohesion: 0.04
Nodes (93): find, needsRedraw(), redrawSoon(), refreshed(), computersStatus(), unknownOp(), actions, applyTheme() (+85 more)

### Community 5 - "e2e.rs"
Cohesion: 0.09
Nodes (53): a_backup_leaves_the_transcripts_out_when_told_to_whatever_the_setting_says(), a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key(), a_login_that_expires_is_an_event_once(), a_permission_request_and_a_question_are_answered_from_the_app_and_the_terminal_answering_first_closes_them(), a_secret_left_out_of_the_arguments_is_read_from_piped_input(), a_session_hrm_run_started_reports_its_state_through_its_launch_hooks_and_one_started_elsewhere_has_none(), adding_an_antigravity_account_keeps_the_main_login(), all_text() (+45 more)

### Community 6 - "mcp.js"
Cohesion: 0.08
Nodes (50): CLI, EX, action(), patch(), S, shownTools(), view(), icon() (+42 more)

### Community 7 - "Harness"
Cohesion: 0.06
Nodes (6): all(), Harness, OMP, PI, PiLike, Caps

### Community 8 - "src/pairing.rs"
Cohesion: 0.11
Nodes (26): b64(), random(), unb64(), approval_ok(), the_key_must_be_the_certificates_own(), a_wrong_code_opens_nothing_and_shows_other_words(), answer(), both_sides_derive_one_key_and_the_same_words() (+18 more)

### Community 9 - "phones.rs"
Cohesion: 0.08
Nodes (44): Grants, PhonePayload, caller_of(), a_certificate_is_let_in_only_for_its_one_holder(), one_certificate_is_never_two_identities(), add(), add_as(), add_with() (+36 more)

### Community 10 - "Cmd"
Cohesion: 0.04
Nodes (56): Cmd, Add, Archive, Backup, Cleanup, Computers, Family, Harnesses (+48 more)

### Community 11 - "Profile"
Cohesion: 0.07
Nodes (22): AccountDoc, Claude, CONFLICTING, parse_utilization(), plan_label(), rejected_key(), SESSION_MARKERS, the_login_and_the_cached_limits_follow_the_account_file_as_it_changes() (+14 more)

### Community 12 - "router/src/lib.rs"
Cohesion: 0.11
Nodes (30): Provider, provider_presets(), Route, anthropic_call(), AppState, async_stream_like(), authorized(), Breaker (+22 more)

### Community 13 - "mail.rs"
Cohesion: 0.07
Nodes (70): a_batch_for_claude_code_stays_under_nine_thousand_characters_and_the_others_wait(), a_message_being_delivered_is_left_alone_until_the_delivery_ends_or_a_minute_passed(), a_message_from_another_computer_needs_a_valid_id_and_a_session_here(), a_message_goes_through_the_sync_folder_when_the_computers_never_connect_directly(), a_reply_acknowledges_what_its_session_took_from_that_sender(), a_report_is_kept_for_the_family_and_an_empty_one_is_refused(), a_send_from_a_session_reads_the_index_once_and_its_answer_is_json_on_one_line(), a_session_sends_thirty_messages_an_hour_and_you_as_many_as_you_like() (+62 more)

### Community 14 - "src/mailbox.rs"
Cohesion: 0.05
Nodes (56): Receipt, a_cancelled_call_leaves_no_waiter(), a_computer_clock_ahead_does_not_hide_a_withheld_snapshot(), a_page_that_makes_no_progress_ends_the_look(), a_public_or_mapped_public_peer_is_not_private(), a_slot_is_handled_once_and_only_when_it_opened(), ahead(), an_envelope_opens_only_where_it_was_written() (+48 more)

### Community 15 - "app.e2e.mjs"
Cohesion: 0.04
Nodes (45): ./accounts.js, app, appLog, archiveGroup(), bin, click(), codeload, codeloadHits (+37 more)

### Community 16 - "sweep.rs"
Cohesion: 0.25
Nodes (18): is_link(), a_skill_replacement_that_stopped_halfway_is_put_right(), age_ms(), ctx(), dir_bytes(), files(), hourly(), is_tmp() (+10 more)

### Community 17 - "secrets.rs"
Cohesion: 0.09
Nodes (34): a_secret_kept_as_a_file_moves_into_the_store_and_the_file_goes_once_it_reads_back(), B64, change(), check(), check_round_trips_a_probe_and_names_the_store(), delete(), delete_older(), delete_prefix() (+26 more)

### Community 18 - "data_safety.rs"
Cohesion: 0.07
Nodes (43): a_submodule_url_is_not_the_remote(), aliases_merge_and_rename(), git_dir(), git_root(), no_folder_has_no_repository(), normalize_remote(), origin_url(), ports_and_at_signs_in_paths_do_not_split_a_repository() (+35 more)

### Community 19 - "src/transcripts.rs"
Cohesion: 0.07
Nodes (57): project_dir_name(), session_dir_name(), session_key_ok(), bypass_flag(), start(), apply(), carry(), carry_with_cap() (+49 more)

### Community 20 - "apps.rs"
Cohesion: 0.09
Nodes (51): a_tool_that_updated_itself_since_the_check_is_the_newest_known(), AGY, an_apostrophe_in_a_path_stays_inside_its_quotes(), AppInfo, check(), CLAUDE, CODEX, Copy (+43 more)

### Community 21 - "round"
Cohesion: 0.12
Nodes (27): info(), take(), accounts_round(), bound(), carry(), decrypt(), delete_phone(), encrypt() (+19 more)

### Community 22 - "AppState"
Cohesion: 0.08
Nodes (73): AppState, opt(), s(), answer(), archive_restore(), export_markdown(), family_status(), file_stamp() (+65 more)

### Community 23 - "cli_path/windows.rs"
Cohesion: 0.07
Nodes (20): add_and_remove_keep_every_other_code_unit(), add_entry(), check(), create(), delete(), entries(), fresh_path(), QUOTE (+12 more)

### Community 24 - "restore.rs"
Cohesion: 0.14
Nodes (30): create(), upsert_usage(), a_record_older_than_the_one_kept_does_not_set_a_computers_name_and_incarnation_back(), UsageRow, a_chunk_not_read_yet_is_left_for_the_sync_merge(), a_restore_into_an_empty_database_reproduces_the_counts_and_a_second_restore_adds_nothing(), a_source_must_be_there_and_a_restore_answers_the_welcome_back_question(), a_sync_folder_restores_every_computers_journal_and_its_backups_and_archive() (+22 more)

### Community 25 - "src-tauri/src/main.rs"
Cohesion: 0.07
Nodes (39): cached(), call(), compute_page(), devtools_port(), dispatch(), fatal(), import_mcp_now(), limits_popup() (+31 more)

### Community 26 - "frb_generated.dart"
Cohesion: 0.02
Nodes (97): apiImplConstructor, codegenVersion, crateApiPairingInitApp, crateApiPairingOpen, crateApiPairingPhoneIdentity, crateApiPairingSeal, crateApiPairingSpakeAFinish, crateApiPairingSpakeAStart (+89 more)

### Community 27 - "service.rs"
Cohesion: 0.04
Nodes (92): an_account_read_later_on_another_computer_shows_that_reading(), hrm_exe(), kill(), a_change_of_the_computers_settings_ends_with_a_round_whenever_anything_syncs(), a_project_costs_what_its_sessions_cost_on_every_computer_whatever_their_folders_are_here(), a_route_is_checked_the_same_for_the_window_and_the_command_line(), a_session_named_by_its_id_is_read_through_the_index_on_it_not_by_a_scan(), a_session_resumes_in_the_folder_given_or_its_own_and_a_folder_that_is_not_there_is_refused() (+84 more)

### Community 28 - "mdns.rs"
Cohesion: 0.13
Nodes (9): Found, FOUND, lookup(), Mdns, note(), pairing_host(), props(), TY (+1 more)

### Community 29 - "json"
Cohesion: 0.12
Nodes (14): alive(), hook(), load_runner(), log_event(), one(), run(), serve(), call() (+6 more)

### Community 30 - "peer/pairing.rs"
Cohesion: 0.12
Nodes (25): b64(), FAILURES, finish(), hello(), Host, join(), LIVES_MS, Of (+17 more)

### Community 31 - "Agy"
Cohesion: 0.14
Nodes (6): Agy, can_swap(), live_target(), snapshot_target(), unix_antigravity_runs_as_its_main_account_alone(), unswapped()

### Community 32 - "dark"
Cohesion: 0.05
Nodes (36): active, font_loading, mode, theme, custom_themes, harness-manager, accent, accent-tint (+28 more)

### Community 33 - "cli/src/main.rs"
Cohesion: 0.06
Nodes (46): accounts_cmd(), ack(), ask_yes(), Cli, Quota, fmt_code(), fmt_reset(), fmt_tokens() (+38 more)

### Community 34 - "Registry"
Cohesion: 0.07
Nodes (19): apply_hint(), enable_prompt(), import_mcp(), prompt_files(), skill_repos(), strip_hint(), with_hint(), Kind (+11 more)

### Community 35 - "companion/mod.rs"
Cohesion: 0.05
Nodes (74): Caller, Peer, Phone, account(), accounts(), accounts_of(), After, answer() (+66 more)

### Community 36 - "terminal/windows.rs"
Cohesion: 0.06
Nodes (20): a_second_driver_is_refused_before_writing(), Attributes, BRACKETED_PASTE, cancel_input(), cleanup_job(), command_line(), ConsoleMode, environment() (+12 more)

### Community 37 - "src/tests.rs"
Cohesion: 0.13
Nodes (30): b64(), a_code_does_not_take_over_a_computer_already_here(), a_hub_upgraded_from_the_first_mailbox_version_keeps_its_mail(), a_mail_body_over_its_limit_is_refused_while_it_is_read(), a_phone_invite_is_a_computers_and_is_redeemed_once(), a_phone_token_reaches_only_its_own_mailbox(), a_phone_whose_computer_is_gone_is_refused(), a_token_is_tied_to_its_computer() (+22 more)

### Community 38 - "mobile-host/src/main.rs"
Cohesion: 0.08
Nodes (34): b64(), c1_actions(), c1_hello(), c1_mark(), c1_requests(), client_cert(), computer(), data_dir() (+26 more)

### Community 39 - "index.rs"
Cohesion: 0.08
Nodes (48): a_change_to_the_write_ahead_log_is_a_change_to_the_transcript(), of(), a_changed_file_is_re_read_by_paths_and_nothing_else_moves(), a_parse_that_lands_before_the_refresh_writes_keeps_its_numbers(), a_removed_file_drops_its_row_and_swapped_fixtures_converge(), claude_file(), computer(), ids() (+40 more)

### Community 40 - "control.rs"
Cohesion: 0.06
Nodes (24): a_wrong_token_or_replayed_command_cannot_write(), Action, Action<'a>, Reply, Stop, ConnectionIo, Control, dpapi() (+16 more)

### Community 41 - ".result"
Cohesion: 0.21
Nodes (5): fetched_refusal(), HubHttp, join_hub(), now_ms(), fingerprint()

### Community 42 - "convert.rs"
Cohesion: 0.16
Nodes (24): a_body_with_an_error_or_without_choices_is_no_answer(), an_error_chunk_is_not_a_finished_answer(), anthropic_to_openai(), BILLING, deepseek_cache_hits_are_reported_apart_from_fresh_input(), failure(), interleaved_parallel_tool_calls_stay_apart(), INTROS (+16 more)

### Community 43 - "bench.rs"
Cohesion: 0.14
Nodes (20): append(), claude_session(), counts(), DAY, files_of(), generate(), iso(), main() (+12 more)

### Community 44 - "firewall.rs"
Cohesion: 0.22
Nodes (15): allow(), allow_script(), allowed_on_public_only_is_blocked_on_the_private_home_network_and_fixable(), an_allow_rule_for_private_or_any_lets_it_in_and_a_block_rule_wins(), check(), check_script(), each(), encoded() (+7 more)

### Community 45 - "companion/tests.rs"
Cohesion: 0.12
Nodes (47): a_cancel_for_a_replaced_attempt_never_stops_the_new_one(), a_certificate_not_made_for_its_key_or_already_in_use_is_not_enrolled(), a_cursor_past_any_page_is_refused(), a_decided_pairing_stays_up_until_the_phone_has_its_answer(), a_decision_names_the_pairing_it_was_taken_on(), a_paired_computer_is_refused_on_the_companion_api(), a_phone_paired_again_cuts_the_earlier_enrollment_and_keeps_its_receipts_apart(), a_phone_pairs_with_the_owners_approval_and_is_never_a_peer() (+39 more)

### Community 46 - "Ctx"
Cohesion: 0.11
Nodes (32): computers_forget(), computers_now(), computers_pair_cancel(), computers_pair_join(), computers_pair_start(), computers_set(), computers_set_peer(), computers_status() (+24 more)

### Community 47 - "computers.js"
Cohesion: 0.09
Nodes (60): agoText(), sessionLine(), staleTag(), afterJoin(), ago(), cdot(), colorIdx(), computers() (+52 more)

### Community 48 - "tauri.conf.json"
Cohesion: 0.07
Nodes (27): app, security, windows, withGlobalTauri, build, frontendDist, bundle, active (+19 more)

### Community 49 - "result"
Cohesion: 0.11
Nodes (20): ItemPaths, entry_ts(), header(), usage_rows(), default_ps_registry(), detect_main_profiles(), first_run(), import_powershell() (+12 more)

### Community 50 - "joined"
Cohesion: 0.20
Nodes (26): parse_seed(), rendezvous_of(), rendezvous_pairs(), ring_enter(), ring_show(), a_chunk_the_hub_dropped_is_not_sent_again(), a_message_between_computers_goes_through_the_hub_sealed_when_they_never_connect_directly(), a_round_with_nothing_new_writes_nothing_so_the_computers_do_not_keep_each_other_going() (+18 more)

### Community 51 - "palette.js"
Cohesion: 0.13
Nodes (26): readUsage(), dialogOpen(), go(), loadState(), build(), choose(), draw(), fire() (+18 more)

### Community 52 - "SessionMeta"
Cohesion: 0.08
Nodes (39): transcript(), transcript_of(), a_name_given_with_rename_is_the_title_whatever_claude_code_titled_it_after(), clean_prompt(), parse_session(), a_rollout_read_a_line_at_a_time_is_what_its_text_parses_to(), a_threads_name_is_its_last_line_in_the_session_index(), base64_url_decode() (+31 more)

### Community 53 - "SessionMeta"
Cohesion: 0.09
Nodes (18): sub_agent(), Codex, changed(), each_file_parallel(), each_file_parallel_sig(), for_new_lines_sig(), line_ts(), NewCursor (+10 more)

### Community 54 - "esc"
Cohesion: 0.20
Nodes (27): keysRow(), syncCard(), keyStore(), archiveSection(), backupsSection(), block(), btn(), cleanupRow() (+19 more)

### Community 55 - "sync/accounts.rs"
Cohesion: 0.15
Nodes (30): an_offered_account_is_new_the_same_another_by_its_name_or_defined_otherwise(), body(), bring(), choose(), defining(), differs(), dismiss(), dismiss_items() (+22 more)

### Community 56 - "journal.rs"
Cohesion: 0.11
Nodes (52): cut(), a_chunk_file_the_list_no_longer_names_is_removed_at_the_next_publish(), a_chunk_that_does_not_match_its_manifest_waits_and_is_applied_once_fixed(), a_database_from_before_gets_its_columns_and_this_computers_stamp(), a_file_name_from_another_computer_that_is_not_a_plain_name_is_never_opened(), a_join_gives_way_to_a_publisher_that_changed_the_list_meanwhile_and_a_listed_file_that_is_gone_is_cut_again(), a_limit_reading_goes_round_the_computers_once(), a_list_that_names_a_small_chunk_before_the_joined_one_that_covers_it_has_no_gap() (+44 more)

### Community 57 - "peer/tests.rs"
Cohesion: 0.18
Nodes (36): status(), pull_all(), load(), a_connection_from_an_unpaired_certificate_is_refused(), a_journal_whose_start_a_relay_no_longer_holds_is_taken_at_once_and_what_was_passed_stays_on_its_card(), a_message_reaches_bs_session_only_once_b_takes_them_and_its_receipt_comes_back(), a_stranger_gets_nothing_to_try_codes_on_and_the_real_join_still_works(), a_tampered_chunk_is_skipped() (+28 more)

### Community 58 - "frb_generated.io.dart"
Cohesion: 0.03
Nodes (69): dco_decode_AnyhowException, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_c_1_answer, dco_decode_list_prim_u_8_loose, dco_decode_list_prim_u_8_strict (+61 more)

### Community 59 - "backup.rs"
Cohesion: 0.12
Nodes (34): a_backup_made_now_holds_the_transcripts_when_asked_for_or_when_the_setting_says_so(), a_failed_automatic_backup_is_tried_again_in_an_hour_not_at_every_round(), a_restore_does_not_say_who_owns_the_antigravity_login(), a_session_id_in_two_files_does_not_fail_the_backup_and_a_failed_one_leaves_no_part_file(), a_skill_file_named_outside_its_folder_is_not_restored(), another_computers_backup_brings_its_preferences_but_not_its_identity(), auto(), Backup (+26 more)

### Community 60 - "_"
Cohesion: 0.03
Nodes (66): _, dco_decode_AnyhowException, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Owned_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1, dco_decode_Auto_Ref_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA, dco_decode_c_1_answer, dco_decode_list_prim_u_8_loose (+58 more)

### Community 61 - "util.rs"
Cohesion: 0.16
Nodes (11): a_capped_read_stops_at_the_cap(), adopt_shell_path(), login_shell_path(), make_private(), NamedLock, terminal_path(), unix_a_key_kept_as_a_file_is_its_owners_alone(), unix_a_named_lock_lets_one_thread_in_at_a_time_and_the_same_one_again() (+3 more)

### Community 62 - "PhoneHost"
Cohesion: 0.18
Nodes (8): Handle, interfaces(), lan_addresses(), phone_hosts(), PhoneHost, start(), start_phone(), a_phone_is_offered_the_lan_addresses_then_the_local_name_then_the_bare_one()

### Community 63 - "listener.rs"
Cohesion: 0.24
Nodes (20): accounts(), blocking(), chunk(), chunks(), hello(), hello_of(), hit(), HITS (+12 more)

### Community 64 - "tls.rs"
Cohesion: 0.10
Nodes (6): against_the_spike_host(), C1, C1Answer, pem_to_der(), Pinned, PKCS8_PREFIX

### Community 65 - "vault.rs"
Cohesion: 0.11
Nodes (52): new_seed(), ring_display(), seal(), seed_key(), a_key_for_an_account_made_apart_under_the_same_name_is_shown_as_not_here_and_never_marked_applied(), a_snapshot_opens_only_as_its_own_computers_and_only_with_its_key(), a_tie_another_computer_won_is_written_here_too(), aad() (+44 more)

### Community 66 - "caddy"
Cohesion: 0.10
Nodes (20): depends_on, environment, image, ports, restart, volumes, HUB_ADMIN_TOKEN, HUB_DOMAIN (+12 more)

### Community 67 - "Db"
Cohesion: 0.11
Nodes (6): Db, prefix_end(), the_router_log_keeps_thirty_days_and_its_readers_count_what_they_counted(), upsert_session(), record(), record_at()

### Community 68 - "precompile_binaries.dart"
Cohesion: 0.05
Nodes (34): AritifactType, Artifact, ArtifactProvider, artifactTypeForTarget, environment, finalFileName, _get, getArtifactNames (+26 more)

### Community 69 - "now_ms"
Cohesion: 0.18
Nodes (34): a_merged_request_establishes_activity_even_with_a_sync_gap(), quota_history_uses_the_last_pre_reset_reading_and_counts_observed_run_outs_once(), a_guarded_answer_holds_only_at_the_claimed_version_and_before_the_deadline(), a_hook_that_cannot_record_fails_at_once_and_the_desktop_still_answers(), a_later_event_closes_the_request_the_terminal_answered_and_a_late_answer_is_dropped(), a_message_is_handed_over_at_the_next_step_the_turns_end_or_by_the_waiting_hook(), a_permission_request_waits_for_the_apps_answer_and_prints_it_once(), a_phone() (+26 more)

### Community 70 - "jobs"
Cohesion: 0.10
Nodes (21): env, if, needs, runs-on, env, needs, outputs, runs-on (+13 more)

### Community 71 - "context"
Cohesion: 0.12
Nodes (13): get(), is_batch(), key(), new_console(), open_terminal(), Recorded, set(), sh_quote() (+5 more)

### Community 72 - "agy.rs"
Cohesion: 0.08
Nodes (19): a_conversation_is_read_again_when_its_database_moved_also_when_it_was_remembered(), ACTIVE_KEY, has_uuid(), looks_like_id(), looks_nested(), parse_usage(), proto_strings(), read_steps() (+11 more)

### Community 73 - "router_e2e.rs"
Cohesion: 0.15
Nodes (23): a_daily_cap_stops_a_routed_account_for_the_day(), a_providers_error_keeps_its_status_its_type_and_its_retry_after(), a_streamed_answer_counts_its_cached_tokens_toward_the_days_spend(), an_api_key_account_with_its_own_endpoint_is_its_own_route_for_claude_code_and_for_codex(), anth(), bad(), body(), denied() (+15 more)

### Community 74 - "RouterCmd"
Cohesion: 0.20
Nodes (8): RouterCmd, Cap, Log, Models, Serve, Status, Stop, run()

### Community 75 - "actions.rs"
Cohesion: 0.10
Nodes (29): Action, ActionKind, Answer, Reply, Stop, Status, Accepted, AlreadyHandled (+21 more)

### Community 76 - "settings.rs"
Cohesion: 0.12
Nodes (28): open_cmd(), open_path(), archive_now(), archive_preview(), archive_status(), autostart_set(), backup_create(), backup_delete() (+20 more)

### Community 77 - "archive.rs"
Cohesion: 0.13
Nodes (47): a_big_session_idle_for_a_day_is_archived_before_its_age_and_a_small_one_is_not(), a_claude_account_is_flagged_while_nothing_copies_its_sessions_before_claude_code_deletes_them(), a_session_the_tool_lost_comes_back_from_a_backup_with_its_transcript_and_restores(), AAD, an_archived_session_is_restored_byte_for_byte_where_the_tool_looks_and_resumes_as_usual(), archivable(), archive_now(), archive_one() (+39 more)

### Community 78 - "Runtime"
Cohesion: 0.15
Nodes (3): set_label(), phone_seam(), Runtime

### Community 79 - "companion/mailbox.rs"
Cohesion: 0.06
Nodes (39): answer_kept(), consume(), Decision, Ended, Reply, Silent, delete_later(), delete_now() (+31 more)

### Community 80 - "SessionFilter"
Cohesion: 0.13
Nodes (38): session_key(), device_names(), family(), rows_by_key_are_the_sessions_named_and_this_computers_copy_first(), arrange(), decorate(), ensure_index(), family_graph() (+30 more)

### Community 81 - "warn"
Cohesion: 0.15
Nodes (21): backfill_if_needed(), mirror(), on(), presence_tick(), record_missing(), round(), folder(), device_record() (+13 more)

### Community 82 - "mailbox_tests.rs"
Cohesion: 0.24
Nodes (37): pass(), a_backlog_stays_bounded_and_goes_with_its_enrollment(), a_decided_reply_is_kept_and_sent_as_decided(), a_deletion_the_hub_missed_is_kept_and_done_later_for_that_enrollment_only(), a_failed_enrollment_read_keeps_the_claimed_message(), a_grant_withdrawn_just_before_the_put_stops_the_snapshot(), a_message_claimed_when_the_computer_stopped_is_answered_by_the_next_pass(), a_message_is_acted_on_only_for_the_enrollment_that_sealed_it() (+29 more)

### Community 83 - "items.rs"
Cohesion: 0.11
Nodes (36): add_mcp(), adopt_skills(), check_skill_updates(), copy_dir(), delete_skill_files(), dir_hash(), fetch_github_dir(), fetch_github_ref() (+28 more)

### Community 84 - "with"
Cohesion: 0.15
Nodes (13): with, arch, args, cache, cache-dependency-path, clean, includeUpdaterJson, node-version (+5 more)

### Community 85 - "calibre.js"
Cohesion: 0.10
Nodes (47): account(), BADGES, badgeSheet(), banner(), BANNERS, chrome(), countdown(), countUp() (+39 more)

### Community 86 - "hub_tests.rs"
Cohesion: 0.20
Nodes (27): accounts(), chunk(), chunks(), delete_device(), delete_transcript(), devices(), emit(), events() (+19 more)

### Community 87 - "src/accounts.rs"
Cohesion: 0.13
Nodes (29): account_link(), account_share(), account_stats(), accounts_bring(), accounts_dismiss(), accounts_offered(), accounts_share_choose(), add() (+21 more)

### Community 88 - "linux"
Cohesion: 0.22
Nodes (10): HRM_CRED_PREFIX, jobs, linux, macos, env, runs-on, timeout-minutes, env (+2 more)

### Community 89 - "release.yml"
Cohesion: 0.12
Nodes (16): concurrency, cancel-in-progress, group, env, CARGO_INCREMENTAL, CARGO_TERM_COLOR, GH_REPO, tag (+8 more)

### Community 90 - "app/package.json"
Cohesion: 0.20
Nodes (10): devDependencies, @tauri-apps/cli@^2.12.4, name, private, scripts, build, dev, tauri (+2 more)

### Community 91 - "ComputersCmd"
Cohesion: 0.07
Nodes (27): AccountsCmd, Bring, Choose, Dismiss, Link, Offered, Share, ShareItem (+19 more)

### Community 92 - "with"
Cohesion: 0.18
Nodes (11): with, cache, cache-dependency-path, clean, if-no-files-found, name, node-version, path (+3 more)

### Community 93 - "dash.rs"
Cohesion: 0.15
Nodes (21): a_daily_cap_counts_what_the_account_spent_on_the_other_computers_too(), a_window_at_a_steady_pace_is_forecast_to_its_reset(), account_stats(), Agg, another_computers_login_under_the_same_name_does_not_make_this_one_run_out(), BUCKETS, caps(), dashboard() (+13 more)

### Community 94 - "cargo.dart"
Cohesion: 0.17
Nodes (9): CrateInfo, fileName, load, ManifestException, message, packageName, parseManifest, toString (+1 more)

### Community 95 - "net.rs"
Cohesion: 0.06
Nodes (19): ConnectError, Revoked, Unreachable, Refused, pem_to_der(), alerted(), ANSWER, classify() (+11 more)

### Community 96 - "steps"
Cohesion: 0.27
Nodes (13): steps, steps, steps, steps, steps, steps, id, if (+5 more)

### Community 97 - "env"
Cohesion: 0.12
Nodes (16): AID, ANDROID_KEY_ALIAS, ANDROID_KEY_PASSWORD, ANDROID_KEYSTORE_PASSWORD, APW, CERT, CERT_PW, DEPLOY_KEY (+8 more)

### Community 98 - "Mobile companion: implementation plan"
Cohesion: 0.13
Nodes (14): Contract: actions and receipts, Contract: companion API (`/c1`, on the peer listener, phone certificates only), Contract: phone enrollment, Contract: the desktop's phone operations (WP-M1 implements, WP-M2 calls), Contract: the hub, for phones, Contract: the push relay, Decided with the plan (26 Nov 2026), Decisions already made (+6 more)

### Community 99 - "peer/client.rs"
Cohesion: 0.09
Nodes (17): fresh(), open_elsewhere(), Peer, peers(), two_processes_that_add_the_same_columns_at_once_both_open_the_database(), what_runs_on_another_computer_goes_by_when_its_presence_came_not_by_its_clock(), address_of(), candidates() (+9 more)

### Community 100 - "hold"
Cohesion: 0.09
Nodes (42): request(), requests_of(), new_requests(), data_dir(), a_hook_entry_outlasts_its_window_and_the_desktop_waits_as_long_as_it_is_set_to(), a_hook_without_hrm_run_in_its_environment_records_nothing(), a_hook_writes_a_database_from_before_the_update(), APP_HEARTBEAT (+34 more)

### Community 101 - "build"
Cohesion: 0.12
Nodes (16): continue-on-error, needs, runs-on, strategy, timeout-minutes, bundles, experimental, ext (+8 more)

### Community 102 - "Shared"
Cohesion: 0.17
Nodes (6): HubPairing, keys(), PairSt, Shared, wake(), mail_for_me()

### Community 103 - "linux.rs"
Cohesion: 0.47
Nodes (11): destination(), digest(), install(), installed_cli(), installed_hash(), installs_updates_and_removes_only_the_managed_executable(), markers(), owned() (+3 more)

### Community 104 - "context"
Cohesion: 0.16
Nodes (19): appimage_start(), desktop_exe(), dismiss_offer(), image_for(), LINK, links_only_to_an_installed_app(), OWNED, privileged_link() (+11 more)

### Community 105 - "Client"
Cohesion: 0.17
Nodes (3): Client, seg(), json()

### Community 106 - "api.rs"
Cohesion: 0.08
Nodes (41): Account, AccountOne, Accounts, Allowed, API, Computer, DayTokens, Event (+33 more)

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
Cohesion: 0.17
Nodes (13): needs, permissions, runs-on, timeout-minutes, hub, push-relay, permissions, contents (+5 more)

### Community 112 - "main.dart"
Cohesion: 0.05
Nodes (33): main, _answer, ask, _boot, build, c, c1, ch (+25 more)

### Community 113 - "Harness Manager UI Main HTML"
Cohesion: 0.29
Nodes (7): Antigravity Icon SVG, Claude Code Icon SVG, Codex Icon SVG, Oh My Pi Icon SVG, OpenCode Icon SVG, Pi Icon SVG, Harness Manager UI Main HTML

### Community 114 - "SseDecode"
Cohesion: 0.09
Nodes (12): bool, flutter_rust_bridge::for_generated::anyhow::Error, i32, RustOpaqueMoi<flutter_rust_bridge::for_generated::RustAutoOpaqueInner<C1>>, RustOpaqueMoi<flutter_rust_bridge::for_generated::RustAutoOpaqueInner<SpakeA>>, (SpakeA, String), String, u16 (+4 more)

### Community 115 - "push-relay/src/main.rs"
Cohesion: 0.12
Nodes (17): AUTH_FAILURES_PER_MINUTE, CLOCK_SKEW_MS, Config, fresh(), HttpResult, internal(), main(), MAX_REGISTRATIONS (+9 more)

### Community 116 - "design.e2e.mjs"
Cohesion: 0.20
Nodes (9): ./core.js, designTests(), FIND, LIT, PAGES, PARTS, SMALL_TEXT_ALLOWED, TAB (+1 more)

### Community 117 - "src/client.rs"
Cohesion: 0.10
Nodes (14): PushHandle, a_backed_up_socket_ends_the_events_and_closes_in_bounded_time(), a_quiet_computer_that_answers_stays_connected(), a_silent_computer_ends_the_events_within_the_heartbeat(), an_oversized_event_is_refused(), ANSWER_WITHIN, Events, events_at() (+6 more)

### Community 118 - "macos-signing-secrets.sh"
Cohesion: 0.48
Nodes (6): MSYS2_ARG_CONV_EXCL, need_gh(), read_cert(), set_secret(), set_secrets(), macos-signing-secrets.sh script

### Community 119 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 120 - "bundle"
Cohesion: 0.33
Nodes (5): bundle, externalBin, macOS, signingIdentity, $schema

### Community 121 - "providers.rs"
Cohesion: 0.09
Nodes (27): Kind, Live, Low, Needs, Reset, Platform, Android, Ios (+19 more)

### Community 122 - "calibre.checkpoint.js"
Cohesion: 0.14
Nodes (35): account(), BADGES, badgeSheet(), chrome(), countdown(), countUp(), coverDial(), days30 (+27 more)

### Community 123 - "concurrency"
Cohesion: 0.33
Nodes (7): concurrency, cancel-in-progress, group, test, concurrency, runs-on, timeout-minutes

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

### Community 138 - "conn.rs"
Cohesion: 0.11
Nodes (14): a_cut_connection_fails_the_read_it_waits_in_and_is_no_longer_counted(), Acceptor, closed_connections_leave_the_registry_as_new_ones_come(), connected(), current(), cut_where(), Cuttable, Flag (+6 more)

### Community 141 - "api/pairing.rs"
Cohesion: 0.16
Nodes (9): b64(), both_sides_agree_and_a_wrong_code_fails(), open(), phone_identity(), PhoneIdentity, PKCS8_PREFIX, seal(), SpakeA (+1 more)

### Community 144 - "peer/mod.rs"
Cohesion: 0.24
Nodes (7): no_mdns_on_a_reachable_listener_is_an_announcement_to_try_again(), forget(), OnEvent, peer_id(), registration_took(), Seam, set_peer()

### Community 147 - "OpenCode"
Cohesion: 0.13
Nodes (4): import_args(), model_name(), OpenCode, the_session_list_follows_the_database_also_when_it_was_remembered()

### Community 148 - "screens-platforms.js"
Cohesion: 0.08
Nodes (33): 1. Calibre (picked), 2. Field ledger, 3. Almanac, Android adaptations, Checkpoint 1, revision 1 (art-director review, 25 Nov 2026), Designer A: Calibre (checkpoint 1 and the full design), Flutter mapping, Flutter mapping (outline; full version after review) (+25 more)

### Community 149 - "builder.dart"
Cohesion: 0.06
Nodes (32): androidMinSdkVersion, androidNdkVersion, androidSdkPath, build, _buildAndroidEnv, BuildConfiguration, _buildOhosEnv, _buildOptions (+24 more)

### Community 150 - "src/identity.rs"
Cohesion: 0.12
Nodes (4): Ed, PhoneIdentity, PKCS8_PREFIX, the_same_secrets_give_the_same_certificate_and_keys()

### Community 151 - "Sessions: sub-agents, forks and sessions started inside another"
Cohesion: 0.09
Nodes (22): Account sync, KL-10. The phone app does not fold sessions into families yet, KL-14. A computer on an older version drops the sharing choices when it saves the account list, KL-15. A hub that runs an older release does not carry accounts, KL-16. Logins and API keys never travel with an account, KL-18. Removing a secret value from a shared MCP server does not remove it on your other computers, KL-19. A computer without key sync cannot read the account offer of one that has it, KL-20. A computer on an older version stops reading the sync journal at a link you set by hand (+14 more)

### Community 152 - "join.rs"
Cohesion: 0.15
Nodes (22): an_exchange_under_way_is_held_to_the_deadline(), computer(), exchange(), first_answering(), GRACE, Hello, HELLO, join() (+14 more)

### Community 153 - "rust_builder/pubspec.yaml"
Cohesion: 0.06
Nodes (30): ffiPlugin, dependencies, flutter, plugin_platform_interface, description, dev_dependencies, ffi, ffigen (+22 more)

### Community 154 - "links.rs"
Cohesion: 0.12
Nodes (24): a_parent_process_that_started_after_its_child_holds_a_reused_id(), a_tie_that_would_loop_or_names_itself_or_an_unknown_session_is_refused(), an_hrm_run_started_inside_another_is_kept_once_both_sessions_are_known(), apply_journal(), born_before(), clear(), ctx(), effective() (+16 more)

### Community 155 - "util.dart"
Cohesion: 0.07
Nodes (25): BuildException, SourceSpanException, arguments, CommandFailedException, environment, executable, exitCode, hasHomebrewRustInPath (+17 more)

### Community 156 - "pairing.dart"
Cohesion: 0.07
Nodes (23): certDer, certPem, finish, hashCode, keyPem, open, operator, PhoneIdentity (+15 more)

### Community 157 - "db.rs"
Cohesion: 0.15
Nodes (15): add_column(), COLS, hook_columns(), INDEX_SCHEMA, INDEX_TRIGGERS, promote_columns(), QUOTA_KEEP_MS, quota_known() (+7 more)

### Community 158 - "options.dart"
Cohesion: 0.07
Nodes (21): cargo, CargoBuildOptions, CargokitCrateOptions, Extension on YamlMap, defaultUsePrecompiledBinaries, flags, load, _log (+13 more)

### Community 159 - "AskReceiver.kt"
Cohesion: 0.10
Nodes (8): AskReceiver, MainActivity, Results (5 runs each, ms), Run it, Set-up, Spike: from the alert to an accepted answer, What the real push test still needs, What this means for the 60 s window

### Community 161 - "fakeharness/src/main.rs"
Cohesion: 0.29
Nodes (14): agy(), b64url(), claude(), codex(), email(), fire_hook(), has_cred(), home() (+6 more)

### Community 162 - "push-relay/src/tests.rs"
Cohesion: 0.19
Nodes (12): now_ms(), a_fast_sender_cannot_replay_when_its_rate_limit_slot_expires(), a_phone_registers_as_the_app_does_and_its_computer_wakes_it_for_each_kind(), authentication_binds_the_body_method_and_time_and_rejects_concurrent_replay(), bad_auth_is_limited_across_wakes_and_deletes(), FakeProvider, legacy_duplicates_and_capacity_still_allow_rotating_an_existing_token(), only_permanent_token_rejection_removes_the_registration() (+4 more)

### Community 163 - "environment.dart"
Cohesion: 0.08
Nodes (21): configuration, darwinArchs, darwinPlatformName, Environment, _getEnv, _getEnvOptional, _getEnvPath, isDebug (+13 more)

### Community 164 - "dependencies"
Cohesion: 0.08
Nodes (24): dependencies, args, collection, convert, crypto, ed25519_edwards, github, hex (+16 more)

### Community 165 - "Community 165"
Cohesion: 0.11
Nodes (11): (), FLUTTER_RUST_BRIDGE_CODEGEN_CONTENT_HASH, FLUTTER_RUST_BRIDGE_CODEGEN_VERSION, frbgen_hm_spike_rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1(), frbgen_hm_spike_rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA(), frbgen_hm_spike_rust_arc_increment_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1(), frbgen_hm_spike_rust_arc_increment_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerSpakeA(), rust_arc_decrement_strong_count_RustOpaque_flutter_rust_bridgefor_generatedRustAutoOpaqueInnerC1() (+3 more)

### Community 166 - "pricing.rs"
Cohesion: 0.22
Nodes (15): a_session_is_found_among_the_requests_of_every_account_by_its_id(), a_read_of_the_price_list_gives_what_is_stored_and_never_starts_a_download(), builtin(), DAY_MS, deepseek_list_prices_are_built_in_and_beat_the_catalog(), fetch(), find(), finds_prices_across_name_forms() (+7 more)

### Community 167 - "src/build_tool.dart"
Cohesion: 0.10
Nodes (13): BuildCMakeCommand, BuildCommand, BuildGradleCommand, BuildPodCommand, description, GenKeyCommand, log, name (+5 more)

### Community 168 - "hub.rs"
Cohesion: 0.11
Nodes (44): configure(), CtxOf, from_another(), has_ring(), invite(), join(), keys_of(), leave() (+36 more)

### Community 169 - "hm_spike/pubspec.yaml"
Cohesion: 0.09
Nodes (21): dependencies, cupertino_icons, flutter, flutter_rust_bridge, hm_spike_core, description, dev_dependencies, flutter_lints (+13 more)

### Community 170 - "AppDelegate"
Cohesion: 0.11
Nodes (6): Flutter, AppDelegate, SceneDelegate, RunnerTests, UIKit, XCTest

### Community 171 - "companion/push.rs"
Cohesion: 0.14
Nodes (19): a_window_is_told_low_once_in_its_period_and_reset_only_if_it_was_low(), handles(), LIMIT_GAP_MS, LIMIT_STATE, limit_wakes(), LimitState, LimitWindow, LOW_PERCENT (+11 more)

### Community 172 - "rustup.dart"
Cohesion: 0.10
Nodes (18): _didInstallRustSrcForNightly, _didInstallZigBuild, executablePath, _getInstalledTargets, _getInstalledToolchains, installedTargets, _installedTargets, _installedToolchains (+10 more)

### Community 173 - "crate::api::pairing::PhoneIdentity"
Cohesion: 0.18
Nodes (4): crate::api::pairing::PhoneIdentity, crate::api::tls::C1Answer, FrbWrapper<C1>, FrbWrapper<SpakeA>

### Community 174 - "events.rs"
Cohesion: 0.25
Nodes (7): event(), events(), Look, look(), revoked_data(), run(), the_revoked_event_says_when_and_why()

### Community 175 - "interact.mjs"
Cohesion: 0.11
Nodes (13): errs, errs, grip, home, home2, perm, permD, errs (+5 more)

### Community 176 - "target.dart"
Cohesion: 0.06
Nodes (27): AndroidEnvironment, buildEnvironment, clangLinkerWrapper, installNdk, _libGccWorkaround, minSdkVersion, ndkIsInstalled, ndkVersion (+19 more)

### Community 177 - "shared.rs"
Cohesion: 0.22
Nodes (13): relink(), remove_profile(), approve_claude_key(), link_dir(), LINKED, MirrorState, read_obj(), relink_copies() (+5 more)

### Community 178 - "Harness Manager mobile companion"
Cohesion: 0.25
Nodes (7): 2. Registration and activation, 3. Screen and sheet inventory, 4. Widget concepts, 5. Professional gamification, 6. Open questions and release risks, Harness Manager mobile companion, What the phone may safely offer on a session

### Community 179 - "hrm-push-relay"
Cohesion: 0.11
Nodes (17): context, dockerfile, build, cap_drop, networks, read_only, restart, security_opt (+9 more)

### Community 180 - "plugin.gradle"
Cohesion: 0.15
Nodes (3): CargoKitBuildTask, CargoKitExtension, CargoKitPlugin

### Community 181 - "design-b/review.mjs"
Cohesion: 0.15
Nodes (7): boards, errs, live, name(), errors, shot(), still()

### Community 182 - "mcp_safety.rs"
Cohesion: 0.23
Nodes (20): a_changed_server_updates_only_its_own_keys_in_each_tools_entry(), a_list_written_by_an_older_version_moves_its_values_at_the_first_start(), a_restore_never_empties_a_value_this_computer_has(), a_sync_that_changes_nothing_does_not_write_the_tools_files(), a_value_emptied_in_an_edit_stays_empty(), a_value_not_set_on_this_computer_never_replaces_the_one_a_tool_has(), a_value_the_store_refuses_stays_in_the_list_file_and_out_of_backups(), ctx() (+12 more)

### Community 183 - "peer/identity.rs"
Cohesion: 0.18
Nodes (7): b64(), Identity, make_cert(), PKCS8_PREFIX, pubkey(), unb64(), verify()

### Community 184 - "crate_hash.dart"
Cohesion: 0.13
Nodes (8): compute, _compute, _computeHash, _computeQuickHash, CrateHash, getFiles, manifestDir, tempStorage

### Community 185 - "mailbox_tests.rs"
Cohesion: 0.11
Nodes (32): approval_binding(), HubJoining, DesktopPayload, pair_start(), a_correctly_signed_approval_of_another_exchange_is_refused(), a_hub_never_receives_another_hubs_token(), a_phone_paired_again_directly_loses_its_hub_mailbox(), a_refused_phone_gets_nothing_and_its_mailbox_goes() (+24 more)

### Community 186 - "PlatformGeneralizedUint8ListPtr"
Cohesion: 0.30
Nodes (12): init_app(), pde_ffi_dispatcher_primary_impl(), pde_ffi_dispatcher_sync_impl(), wire__crate__api__pairing__init_app_impl(), wire__crate__api__pairing__open_impl(), wire__crate__api__pairing__phone_identity_impl(), wire__crate__api__pairing__seal_impl(), wire__crate__api__pairing__SpakeA_finish_impl() (+4 more)

### Community 187 - "Harness Manager mobile: high-fidelity design brief"
Cohesion: 0.14
Nodes (13): Approved scope (the owner kept every item of review 1), Avoid, Checkpoint 1 (do this first, then stop), Design pillars, Designer A: everything in the "What to deliver" list above, Designer B: a second set of widget variations, in Calibre, Full phase (after review 2), Harness Manager mobile: high-fidelity design brief (+5 more)

### Community 188 - "android"
Cohesion: 0.14
Nodes (14): defaults, env, if, needs, runs-on, timeout-minutes, run, APP_REPO (+6 more)

### Community 189 - "store.rs"
Cohesion: 0.19
Nodes (18): a_name_with_a_path_in_it_is_no_computers_id(), apply_manifest(), learn_device(), note_gap(), pubkey_of(), chunk(), device(), dir() (+10 more)

### Community 190 - "related_sessions.rs"
Cohesion: 0.18
Nodes (16): a_claude_sub_agent_is_a_session_of_its_own_and_its_tokens_are_counted_once(), a_claude_sub_agent_runs_while_its_parent_is_open_its_log_is_fresh_and_it_has_not_finished(), CODEX, codex_threads_and_forks_nest_under_their_parent_and_pages_count_the_top_rows(), copy_tree(), ctx(), FORK, ids() (+8 more)

### Community 191 - "dart:io"
Cohesion: 0.10
Nodes (19): build, BuildCMake, userOptions, build, BuildGradle, log, userOptions, build (+11 more)

### Community 192 - "deserialize"
Cohesion: 0.21
Nodes (8): register(), Registration, request_mac(), SIGNATURE, signature(), TIMESTAMP, Wake, WAKE_PATH

### Community 193 - "build_pod.sh"
Cohesion: 0.18
Nodes (10): CARGOKIT_CONFIGURATION, CARGOKIT_DARWIN_ARCHS, CARGOKIT_DARWIN_PLATFORM_NAME, CARGOKIT_MANIFEST_DIR, CARGOKIT_OUTPUT_DIR, CARGOKIT_ROOT_PROJECT_DIR, CARGOKIT_TARGET_TEMP_DIR, CARGOKIT_TOOL_TEMP_DIR (+2 more)

### Community 194 - "RustLib"
Cohesion: 0.24
Nodes (5): RustLibApiImplPlatform, RustLib, RustLibApi, RustLibApiImpl, RustLibApiImplPlatform

### Community 195 - "mtls.dart"
Cohesion: 0.15
Nodes (10): c, ctx, dir, hello, main, p256, pin, _same (+2 more)

### Community 196 - "a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other"
Cohesion: 0.15
Nodes (18): provider_target(), set_key(), delete_api_key(), provider_add(), provider_check(), provider_remove(), provider_test(), set_api_key() (+10 more)

### Community 197 - "codex-analysis.md"
Cohesion: 0.20
Nodes (9): 1. Positioning, 2. UX audit, 3. The main details, 4. Recommended navigation, 5. Three design concepts, 6. First mockups, Basecamp — a playable map of projects and accounts, Daybook — a calm, project-first workspace (+1 more)

### Community 198 - "shot.mjs"
Cohesion: 0.11
Nodes (14): { chromium }, file, here, out, require, [variation, ...hashes], devDependencies, playwright-core@^1.64.1 (+6 more)

### Community 199 - "screens-onboarding.js"
Cohesion: 0.27
Nodes (6): appIcon(), GRANTS, notify(), qr(), scan(), welcome()

### Community 200 - "screens-you.js"
Cohesion: 0.38
Nodes (8): customize(), group(), miniPreview(), more(), notifs(), settings(), sw(), you()

### Community 202 - "terminal.rs"
Cohesion: 0.33
Nodes (4): stop(), stopped(), run_shim(), SHIM_COMMAND

### Community 203 - "Value"
Cohesion: 0.19
Nodes (7): a_presence_asked_for_live_is_taken_after_the_other_clock_was_set_back_and_an_older_stored_copy_is_not(), merge(), pull(), pull_noted(), Says, Source, take_presence()

### Community 204 - "screens-sessions.js"
Cohesion: 0.28
Nodes (7): EARLIER, RUNNING, session(), sessionNoControl(), sessions(), sRow(), ST

### Community 205 - "pane.js"
Cohesion: 0.24
Nodes (13): readDetail(), close(), drawWithPane(), focusSelected(), inside(), listOf(), pages, paneHtml() (+5 more)

### Community 206 - "session_hooks.rs"
Cohesion: 0.42
Nodes (5): add(), claude_code_gets_the_hooks_as_settings_from_the_data_folder_and_the_account_folder_is_not_touched(), ctx(), remote_control_is_added_last_for_a_claude_subscription_account_only(), texts()

### Community 207 - "enrolled"
Cohesion: 0.24
Nodes (14): a_desktop_upgrade_moves_existing_secrets_and_retires_them_on_repair_or_revocation(), a_phones_reply_and_stop_are_refused_and_answers_still_work(), a_push_handle_change_belongs_to_its_enrollment(), a_request_older_than_300_s_is_not_a_phones_to_answer(), an_action_whose_outcome_was_never_written_reads_unknown_and_is_not_sent_again(), answer(), control_withdrawn_the_deadline_passed_or_the_run_moved_after_the_claim_stops_the_dispatch(), dispatched() (+6 more)

### Community 208 - "McpCmd"
Cohesion: 0.25
Nodes (8): McpCmd, Add, Disable, Enable, Import, List, Remove, Serve

### Community 209 - "widgets.js"
Cohesion: 0.33
Nodes (4): FAM, gauge2(), W, wdial()

### Community 210 - "Split Time · Designer B"
Cohesion: 0.29
Nodes (6): Checkpoint 1 · Revision 1, Implementation and review questions, Reproduce the review, Scope and data, Split Time · Designer B, Three candidates considered before drawing

### Community 212 - "by_id"
Cohesion: 0.26
Nodes (12): by_id(), add_prompt(), remove_item(), set_target(), sync(), sync_skills_dir(), SyncReport, Skill (+4 more)

### Community 213 - "Shared brief: three design variations of Harness Manager"
Cohesion: 0.33
Nodes (5): Craft rules (binding), Deliverable, Seeded data (identical in all three variations; do not invent other figures), Shared brief: three design variations of Harness Manager, Verify before you report

### Community 214 - "Building Daybook into the real app: the standing brief for every phase"
Cohesion: 0.33
Nodes (5): Building Daybook into the real app: the standing brief for every phase, Report (under 250 words), Rules, The spec, The structure (12 destinations become 6)

### Community 215 - "screens-accounts.js"
Cohesion: 0.40
Nodes (3): ACCTS, computers(), route()

### Community 217 - "Calibre widget studies — Designer B"
Cohesion: 0.33
Nodes (5): Calibre widget studies — Designer B, Choosing a face, Platform handoff, Reading the numbers, Review evidence

### Community 218 - "hm_spike/analysis_options.yaml"
Cohesion: 0.33
Nodes (5): analyzer, exclude, include, linter, rules

### Community 219 - "Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge"
Cohesion: 0.33
Nodes (5): Build, Results on the emulator, Size added by the Rust library, Spike: the desktop's pairing crypto in a Flutter app through flutter_rust_bridge, What is here

### Community 220 - "Spike: a permission decision that arrives after the terminal answered"
Cohesion: 0.33
Nodes (5): Results (each case 3 times, all runs alike), Run it, Set-up, Spike: a permission decision that arrives after the terminal answered, What it means for a phone answer that arrives after the terminal answered

### Community 221 - "Mobile companion, phase 0: what the spikes found"
Cohesion: 0.33
Nodes (5): How the app should depend on `crates/companion-proto`, Mobile companion, phase 0: what the spikes found, Risks found, The answers, To check on the Mac for iOS

### Community 222 - "Spike: mutual TLS from the phone"
Cohesion: 0.33
Nodes (5): Recommendation, Run it, Rust through the bridge, Spike: mutual TLS from the phone, What was tried

### Community 224 - "log.rs"
Cohesion: 0.21
Nodes (9): error(), file(), init(), log_panics(), MAX, rank(), round(), SINK (+1 more)

### Community 225 - "var"
Cohesion: 0.40
Nodes (4): download_repo(), tests_only(), honoured(), var()

### Community 226 - "Phone push relay"
Cohesion: 0.33
Nodes (5): Owner credentials, Phone push relay, Start it, The published image, and the home cluster, Wire contract

### Community 228 - "page.mjs"
Cohesion: 0.40
Nodes (3): head, [out, title, body], scripts

### Community 229 - "dart_cli/pubspec.yaml"
Cohesion: 0.40
Nodes (4): environment, sdk, name, publish_to

### Community 230 - "open"
Cohesion: 0.83
Nodes (4): open(), Opened, OtherKey, Snapshot

### Community 231 - "Json"
Cohesion: 0.06
Nodes (31): ArchiveCmd, List, Now, Preview, Restore, Status, HubCmd, Invite (+23 more)

### Community 232 - ".running"
Cohesion: 0.23
Nodes (7): first_line(), by_name(), cwd_of(), env_of(), Names, names_now(), normalize()

### Community 235 - "build_tool/analysis_options.yaml"
Cohesion: 0.50
Nodes (3): include, linter, rules

### Community 264 - "mcp.rs"
Cohesion: 0.17
Nodes (17): a_codex_call_is_from_the_thread_it_names_and_one_that_names_none_is_refused(), answer(), call(), CARRYING, claude_args(), codex_overrides(), exe(), INSTRUCTIONS (+9 more)

### Community 265 - "ModeSequence"
Cohesion: 0.40
Nodes (5): ModeSequence, Csi, Escape, Ground, Private

### Community 266 - "SkillCmd"
Cohesion: 0.25
Nodes (8): SkillCmd, Check, Disable, Enable, Import, Install, List, Remove

### Community 267 - "start"
Cohesion: 0.33
Nodes (3): listening(), Listener, start()

### Community 268 - "library.rs"
Cohesion: 0.13
Nodes (27): a_servers_values_never_travel_in_the_offer(), a_skill_file_outside_its_folder_is_refused(), a_skill_over_its_limit_travels_as_its_source_alone(), b64(), bare(), body(), bring(), bring_mcp() (+19 more)

### Community 269 - "here"
Cohesion: 0.29
Nodes (8): mcp_target(), an_item_applies_only_to_its_own_account_and_a_deletion_of_one_not_here_still_clears(), Here, here(), Apply, Other, Skip, Wait

## Knowledge Gaps
- **736 isolated node(s):** `hrm-app`, `Path`, `List`, `Show`, `Add` (+731 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2076 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **56 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ctx` connect `Ctx` to `Harness`, `phones.rs`, `Profile`, `router/src/lib.rs`, `mail.rs`, `sweep.rs`, `data_safety.rs`, `src/transcripts.rs`, `apps.rs`, `round`, `AppState`, `restore.rs`, `src-tauri/src/main.rs`, `service.rs`, `peer/pairing.rs`, `Agy`, `cli/src/main.rs`, `Registry`, `companion/mod.rs`, `terminal/windows.rs`, `index.rs`, `control.rs`, `bench.rs`, `companion/tests.rs`, `result`, `joined`, `SessionMeta`, `SessionMeta`, `sync/accounts.rs`, `journal.rs`, `peer/tests.rs`, `backup.rs`, `util.rs`, `PhoneHost`, `listener.rs`, `vault.rs`, `Db`, `now_ms`, `agy.rs`, `router_e2e.rs`, `RouterCmd`, `actions.rs`, `settings.rs`, `archive.rs`, `Runtime`, `companion/mailbox.rs`, `SessionFilter`, `warn`, `mailbox_tests.rs`, `items.rs`, `src/accounts.rs`, `dash.rs`, `peer/client.rs`, `hold`, `Shared`, `linux.rs`, `context`, `api.rs`, `conn.rs`, `peer/mod.rs`, `OpenCode`, `links.rs`, `pricing.rs`, `hub.rs`, `companion/push.rs`, `events.rs`, `shared.rs`, `mcp_safety.rs`, `peer/identity.rs`, `mailbox_tests.rs`, `store.rs`, `related_sessions.rs`, `a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other`, `Value`, `session_hooks.rs`, `enrolled`, `by_id`, `.running`, `Paired`, `mcp.rs`, `start`, `library.rs`?**
  _High betweenness centrality (0.211) - this node is a cross-community bridge._
- **Are the 22 inferred relationships involving `Ctx` (e.g. with `check()` and `recount()`) actually correct?**
  _`Ctx` has 22 INFERRED edges - model-reasoned connections that need verification._
- **What connects `hrm-app`, `Path`, `List` to the rest of the system?**
  _736 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `accounts.js` be split into smaller, more focused modules?**
  _Cohesion score 0.03928441036874772 - nodes in this community are weakly interconnected._
- **Why does `_` connect `_` to `RustLib`, `mtls.dart`, `RustLibWasmModule`, `BaseWire`, `pairing.dart`?**
  _High betweenness centrality (0.034) - this node is a cross-community bridge._
- **Are the 4 inferred relationships involving `Profile` (e.g. with `import_mcp_from()` and `acct()`) actually correct?**
  _`Profile` has 4 INFERRED edges - model-reasoned connections that need verification._
- **Should `call` be split into smaller, more focused modules?**
  _Cohesion score 0.07787246547164267 - nodes in this community are weakly interconnected._