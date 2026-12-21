AUDIT-TAGS-A: Rust coverage of `[test: none (Python test removed at the J3 gate; Rust tests cover it)]`, pages 01 to 07.

**Summary**
- Of 529 spec statements triaged, 138 are COVERED, 239 PARTLY and 149 NONE. Three more are retired statements whose tag should simply go.
- The statement lines on 01 to 07 carry 621 of these tags. The 92 tag lines I left out are not statements: file-table rows and history or fix notes, such as 14 on page 02, 24 on 03, 2 on 04, 22 on 05, 19 on 06 and 11 on 07. I did not triage them.
- Every `rs:` path below was found by a scan of native/crates that follows the rules in `test/unit/test_spec_test_tags.py`. The module path comes from the file path plus any inline `mod`. Write `rs:` in front of each path when you apply it.
- **How strict this is:** I read test names and scored them against each statement's words. I opened only a few test bodies. A verdict of COVERED means the test name plainly states the behaviour. If a test touches only part of a statement, the verdict is PARTLY, and I name the missing part.
- **Check before use:** the inline-`mod` resolution was approximated. Run `test_every_test_tag_names_a_test_that_exists` after retagging, because it will catch any path that does not resolve.
- **UI statements are not testable from Rust.** Most NONE statements on 05 (S163 to S181) and 07 (S39 to S161) are QML or gesture behaviour. There are only 12 `tst_*.qml` files under `test/qml`. So the words "Rust tests cover it" are false for those. They need either a different tag, such as "none (UI only, no automated test)", or new Qt Quick tests.
- **Tag no longer fits:**
  - 01 S182, 03 S94 and 04 S65 are retired statements and still carry the tag.
  - 02 S30 says Module Setup Save is refused while the stick is unplugged. That contradicts 03 S46, which says Module Setup saves unplugged devices.

Counts by page, with the 3 retired statements listed under N/R:

| Page | Triaged | COVERED | PARTLY | NONE | Retired |
|---|---|---|---|---|---|
| 01 | 102 | 31 | 50 | 20 | 1 |
| 02 | 42 | 13 | 20 | 9 | 0 |
| 03 | 91 | 25 | 53 | 12 | 1 |
| 04 | 45 | 20 | 16 | 8 | 1 |
| 05 | 91 | 11 | 52 | 28 | 0 |
| 06 | 52 | 29 | 19 | 4 | 0 |
| 07 | 106 | 9 | 29 | 68 | 0 |

---

## Page 01 app-shell (102)

**COVERED**

| id | tests |
|---|---|
| S1 | app::shell::tests::the_scaling_pre_read_matches_python; app::shell::program::tests::dp_follows_the_saved_scale_only_with_windows_scaling_off |
| S7 | app::shell::start_steps::tests::a_profile_path_is_read_from_the_launch_folder_and_opens_in_place_of_the_last_one |
| S8 | app::shell::start_steps::tests::a_profile_that_is_not_there_says_so_and_the_last_profile_opens_instead |
| S17 | app::shell::tests::a_copy_starting_while_the_first_quits_takes_the_lock_without_asking; app::shell::tests::the_second_copy_flow_makes_the_same_calls_as_python |
| S18 | app::shell::tests::the_second_copy_question_reads_as_python_did; app::shell::tests::a_copy_starting_while_the_first_still_runs_asks_and_can_be_cancelled |
| S19 | os_win::instance_win::tests::the_program_scan_finds_only_gremlin_platforms_exe |
| S22 | app::shell::tests::off_screen_is_decided_the_way_python_decides_it |
| S25 | core::config::tests::bad_settings_fall_back_and_good_ones_are_kept |
| S26 | core::config::tests::unreadable_file_is_kept_aside_and_announced_once; app::shell::start_steps::tests::a_damaged_settings_file_and_an_unreachable_folder_are_told_once_at_start |
| S27 | core::config::tests::empty_file_is_like_no_file |
| S33 | core::config::tests::purge_removes_unregistered_keeps_calibration_and_newer_versions |
| S34 | core::config::tests::history_leaves_out_what_the_program_remembers_for_itself; core::config::tests::history_titles_use_the_names_options_shows |
| S36 | core::activity_log::tests::start_empties_the_file_and_keeps_waiting_lines_and_empty_drops_them; app::activity::tests::start_empties_the_file_and_quit_writes_the_waiting_lines |
| S90 | core::threads::tests::a_thread_is_named_and_listed_while_it_runs; core::threads::parity_tests::the_name_prefix_is_python_s |
| S91 | core::threads::tests::shutdown_is_bounded_and_names_who_did_not_stop; core::threads::parity_tests::the_still_running_line_rounds_the_time_limit_like_python |
| S92 | core::threads::tests::a_panic_is_caught_logged_and_the_thread_leaves_the_list |
| S99 | core::threads::tests::a_panic_is_caught_logged_and_the_thread_leaves_the_list |
| S100 | app::logs::tests::a_panic_after_the_crash_records_are_installed_is_appended_to_crash_log; os_win::crash_dump::tests::the_names_and_the_line_follow_the_log_format |
| S113 | app::watchdog::tests::a_stalled_main_thread_is_logged_once_with_the_stacks_then_the_recovery; app::watchdog::tests::the_real_input_thread_held_in_a_call_gives_one_dump_per_stall_with_the_stacks_and_the_recent_events |
| S122 | ui::update::tests::a_failed_update_is_noted_once_and_try_again_installs_that_version |
| S154 | app::shell::tests::qt_is_released_windows_first_application_last; app::shell::tests::a_stuck_qt_tear_down_ends_the_process_after_three_seconds; app::shell::tests::a_quick_qt_tear_down_cancels_the_guard |
| S155 | core::logical_device::tests::the_notice_is_one_per_burst_and_none_after_a_hand_sent_one; core::burst::tests::many_asks_before_the_turn_send_once_and_a_later_ask_sends_again; ui::backends::auto_mapping::tests::a_notice_sent_from_a_worker_thread_reaches_the_lists_on_the_main_thread |
| S159 | core::search_query::tests::parse_and_match_equal_python; ui::search_window::tests::typing_arms_both_timers_and_a_toggle_searches_at_once |
| S160 | core::search_query::tests::a_tag_reads_prefixes_and_quotes_and_never_a_pattern; core::search_query::tests::free_and_prefixed_terms_split |
| S171 | ui::backends::search::tests::the_remembered_state_is_kept_in_the_settings_as_window_placement_keeps_it |
| S198 | core::trace::tests::uuid_text_and_date_lines |
| note OFFSCREEN-HOOK-AT-IMPORT | app::hook_host::tests::real_hooks_refuse_when_real_mode_is_off |
| note SEARCH-PACK-DEFLATE | core::library::tests::configurations::an_unreadable_pack_is_refused_in_pythons_words |
| note SEARCH-REGEX-OVERFLOW | core::search_query::tests::a_bad_pattern_is_an_error_not_a_failure |
| note SEARCH-READ-RACE | core::search_index::tests::an_older_file_read_never_replaces_a_newer_save; core::search_index::tests::an_older_open_profile_read_never_replaces_a_newer_one |
| note K21 | app::shell::tests::qt_is_released_windows_first_application_last |

**PARTLY**

| id | tests found | missing |
|---|---|---|
| S6 | app::shell::start_steps::tests::keep_tracing_on_survives_the_purge_and_turns_tracing_back_on; app::shell::start_steps::tests::the_mapping_editors_last_device_survives_the_purge | Live Log tab and window sizes survival, and registration before the purge |
| S13 | actions::registry::every_offered_action_type_has_its_builder_and_no_other_is_registered | "loads nothing from a user folder" |
| S14 | app::shell::tests::could_not_start_reads_as_python_did; app::shell::start_steps::tests::a_failed_call_ends_the_start_and_skips_the_rest; core::log::tests::the_panic_hook_logs_thread_place_and_message | the real Windows box and that the process ends |
| S21 | app::shell::tests::off_screen_no_box_is_shown_and_the_answer_is_cancel; app::hook_host::tests::real_hooks_refuse_when_real_mode_is_off; app::shell::start_steps::tests::the_saved_hidhide_setup_applies_at_start_but_not_off_screen | no tray icon, no other process closed |
| S28 | core::config::tests::a_second_load_within_a_second_is_skipped; core::config::tests::bad_settings_fall_back_and_good_ones_are_kept | "read once at start" is indirect |
| S29 | core::config::tests::saving_creates_the_settings_folder_and_a_failed_save_is_told_once | the temp-file-then-swap of the settings file (only history files have a swap test) |
| S30 | core::config::tests::the_deferred_save_waits_a_second_after_the_last_change; core::config::tests::a_reload_writes_the_waiting_save_first | flush on quit, before restart, before install |
| S32 | core::config::tests::setting_the_same_value_is_not_a_change | "a list edited in place is still saved" |
| S41 | core::settings_registry::tests::every_key_is_registered_once; ui::backends::options_window::tests::the_entry_keys_are_what_python_listed | the "Other" fallback; `action-priorities` never shown |
| S42 | ui::backends::options_window::tests::the_sections_are_what_python_listed; ui::backends::options_window::tests::the_group_rows_are_what_python_listed; ui::backends::options_window::tests::options_has_no_osc_page_and_no_module_setup_row | vJoy and Control group contents and defaults |
| S53 | ui::options_window::tests::defaults_are_every_plugin_with_three_first_and_all_offered; ui::options_window::tests::move_among_keeps_other_kinds_in_place; app::shell::start_steps::tests::a_first_start_fills_the_add_action_list | tick, drag and "X of Y offered" UI |
| S54 | ui::backends::options_window::tests::the_add_action_menu_and_auto_loading_rows_are_saved_as_lists; ui::backends::options_window::tests::the_auto_load_entry_has_a_program_line_and_a_profile_line | saved at once for New Entry, remove and edits |
| S58a | ui::module_window::tests::the_home_band_has_show_disconnected_right_after_compact_view | only the Home band; not the Mode box and Manage Modes bar |
| S58b | ui::gui_gripes_gg4b_tests::device_name_opens_the_list_the_arrows_step_through; ui::gripes_gg4_x1_tests::the_device_list_holds_the_logical_device_and_is_offered_there | stepping and wrapping |
| S64 | ui::gripes_batch2a_tests::paused_is_a_tag_beside_running | Starting / Running / Stopped words |
| S65 | app::action_guard::every_menu_row_built_in_code_names_its_action | the command list's contents, shortcuts and palette |
| S73 | core::data_folder::tests::a_chosen_folder_is_made_and_used; ui::plugins_port::notice_tests::open_path_opens_only_an_existing_folder | the two File-menu commands themselves |
| S87 | app::tray_host::tests::hiding_to_the_tray_releases_the_windows_memory_and_showing_restores_it | page unload and reload, and the Device Bindings exception |
| S93 | core::wiring::tests::run_timers::stop_cancels_every_run_timer_and_fires_the_fire_at_stop_ones; core::threads::tests::a_timer_fires_once_after_its_delay | which thread a timer runs on |
| S95 | app::shell::data_calls::parts_tests::scripts_list_waits_off_the_main_thread; core::input_thread::tests::stop_is_bounded_with_a_stuck_call | the general no-unbounded-wait rule |
| S98 | core::log::tests::the_panic_hook_logs_thread_place_and_message | the "An unhandled exception occurred." dialog |
| S98a | app::shell::qt_app::tests::qt_log_gets_the_marker_through_qt_and_the_application_goes_at_the_end | slot and getter errors and QML warnings reaching the logs |
| S101 | app::shell::tests::qt_log_files_match_python; app::shell::tests::qt_log_rotates_at_start_the_way_python_does; app::shell::tests::a_message_with_several_lines_is_stamped_per_line | the 5 MB session cap and its single line |
| S102 | core::calibration_no_data_info::no_calibration_data_is_logged_once_per_axis_at_info; actions::run_command::tests::a_failed_start_is_told_once_per_executable | no general rule test |
| S108 | core::log_file::tests::truncate_empties_an_open_file_and_later_lines_start_at_the_top; ui::live_log_window::tests::clear_uses_the_handler_when_it_has_the_file_open | the question first; not offered for All logs |
| S109 | ui::backends::live_log::tests::the_real_feed_and_monitor_owners_serve_the_backend; core::log_feed::tests::the_global_level_follows_the_gates | Save Feed, Show Log File, stop on close |
| S112 | app::watchdog::tests::a_silent_input_thread_writes_nothing_while_the_option_is_off | default off |
| S120 | core::stores::tests::plain_save_failure::a_failed_save_names_the_file_and_the_reason | the download wording "Could not save the download to ..." |
| S121 | ui::update::tests::startup_cleans_old_installers_once_and_checks_only_when_wanted; ui::backends::options_window::tests::show_whats_new_after_an_update_is_the_row_below_check_for_updates | the What's New bar |
| S129 | app::action_guard::every_menu_row_built_in_code_names_its_action; app::shell::options_calls::tests::help_get_answers_one_topic_as_text_or_html | menu paths named in the guide; a topic per action; removed features not mentioned |
| S148 | core::trace::tests::lines_match_the_python_module; core::trace::tests::osc_rate_repeat_and_blocked_rules | the RAW, WIRING, OUTPUT and EVENT points per control |
| S149 | core::trace::tests::the_file_appends_rolls_over_and_clears; core::trace::tests::the_ring_is_bounded_and_the_version_moves | the tab's Find and filters |
| S157 | core::search_index::tests::a_window_opening_finds_profiles_copied_into_the_folder | the window layout |
| S158 | core::search_index::tests::the_program_index_is_made_and_built_once; app::search_health::tests::the_search_index_finds_a_device_library_setups_bindings | the three sources, "(open)" label |
| S161 | ui::search_window::tests::a_heading_names_its_matched_letters | grouping, counts, fold |
| S162 | app::search_health::tests::the_search_index_finds_a_device_library_setups_bindings | the Look in and Show filters |
| S164 | core::usages::tests::xbox_target_defaults_to_a_and_normalises_a_good_one | a single owner |
| S165 | ui::search_window::tests::listen_starts_hooks_and_stops; app::listener_host::tests::search_listen_hears_an_osc_message_while_the_port_listens | the "Heard:" display |
| S168 | core::search_tags::tests::typed_text_is_loose_and_every_tag_must_match | keyboard handling |
| S169 | core::search_query::tests::did_you_mean_equals_python | the states and examples |
| S170 | ui::backends::search::tests::the_remembered_state_is_kept_in_the_settings_as_window_placement_keeps_it | the suggestion list itself |
| S176 | ui::window_plumbing::tests::tray_commands_and_icon_reports_match_python | WINDOW trace lines for the window |
| S180 | core::input_thread::tests::stop_is_bounded_with_a_stuck_call | named "input thread" and listed |
| S199 | app::tray_host::tests::hiding_to_the_tray_releases_the_windows_memory_and_showing_restores_it | 1-2 s delay after a page unloads |
| note AUD-THREADS-10 | core::history::tests::close_writes_at_once_and_time_helpers_follow_the_clock; core::input_monitor::tests::a_time_of_day_is_the_clocks_local_time | the other four modules |
| note AUD-LINT-01 | app::shell::tests::the_second_copy_flow_makes_the_same_calls_as_python | the fault was PySide-only; consider retiring the note |
| note PYSIDE-WRAPPERS | ui::qml_types_guard::every_model_factory_type_the_qml_makes_is_made_and_registered | Python-only issue; consider retiring |
| note PYSIDE-METAOBJECT | ui::profile_qml_model::tests::the_types_load_in_qml_and_follow_the_program_off_screen | Python-only; consider retiring |
| note START-MINIMIZED-NESTED-HIDE | ui::window_plumbing::tests::tray_remembered_visibility_matches_python | nested hide |
| note WINDOW-BLANK-AFTER-WINDOWS-SHOW | app::tray_host::tests::hiding_to_the_tray_releases_the_windows_memory_and_showing_restores_it | the blank-window incident |

**NONE:** S15 (a main window that fails to load reports its QML errors), S31 (no Qt app means an immediate write), S58 (toolbar order, icons, tooltips), S60 (vJoy Viewer toggles), S62 (narrow window: captions hide, then the toolbar scrolls), S76 (Cancel at any step calls off quit, restart and install), S107 (a file over 512 KB shows the last 512 KB), S130 (About shows the version and repository), S139 (Open and Show me help links), S143 (shared pieces: heading, empty state, file picker), S163 (Find uses menus), S166 (a double-click opens a result), S167 (result right-click menu), S172 (Search only reads), S175 ("Window:" warnings).

Closure notes with nothing to test: UP-INSTALL-QML (build script), SEARCH-BUILD, REFERENCES-BUILD, SEARCH-INDEX-BUILD, To-do 127. They are history records and should lose the tag.

**Retired:** S182. Drop the tag.

## Page 02 devices-input (42 S-statements)

**COVERED**

| id | tests |
|---|---|
| S5 | os_win::hid_report_scan::tests::scan_has_one_bounded_wait_per_round; app::runtime::tests::a_scan_still_running_is_waited_for_and_then_reported |
| S11 | core::modules::tests::folders::two_identical_sticks_each_get_their_own_folder; ui::backends::calibration::tests::two_sticks_on_one_file_are_both_listed_each_by_its_own_name |
| S12 | core::modules::tests::folders::a_numbered_folder_names_its_stick_only_when_another_device_has_the_plain_name |
| S14 | app::runtime::twin_folder_tests::a_driver_name_with_a_number_and_a_stick_with_a_new_id_stay_as_they_are |
| S41a | core::wiring::tests::context::a_press_switches_a_button_or_key_only_while_a_run_is_on |
| S42 | app::axis_refresh::tests::a_run_start_sends_the_resting_axes_through_the_bindings; app::axis_refresh::tests::the_first_value_after_the_start_is_a_move_from_the_resting_value |
| S48 | app::test_mode::tests::runtime_and_pump::only_the_keys_the_keyboard_module_claims_enter_the_wiring; core::modules::tests::claims::keyboard_claims |
| S49 | os_win::key_layout::tests::extended_scan_codes_use_the_e0_prefix |
| S55 | core::wiring::tests::dispatch::a_panicking_action_does_not_stop_the_others; actions::macro_action::tests::a_failing_step_ends_only_its_macro |
| S57 | core::wiring::tests::dispatch::paused_runs_only_always_execute_bindings; actions::pause_resume::tests::pause_twice_stays_paused |
| S80 | app::shell::start_steps::tests::the_saved_hidhide_setup_applies_at_start_but_not_off_screen; app::shell::ctl_calls::tests::the_back_doors_to_hidhide_and_the_displays_are_closed_outside_test_mode |
| S91 | app::hook_host::tests::real_hooks_refuse_when_real_mode_is_off |
| S106 | input_tester::state::tests::a_compared_start_writes_result_json_once_per_change; app::tester_wiring::tests::the_link_builds_expected_json_from_the_programs_devices |

**PARTLY**

| id | tests found | missing |
|---|---|---|
| S2 | app::ssm::tests::own_vjoy_and_own_xbox_pads_never_hold_but_a_real_pad_does; drivers::xbox_own_pads::tests::a_real_pad_present_before_the_plug_in_is_not_ours | the main device list itself |
| S6 | app::runtime::tests::a_hot_plug_scan_during_the_start_up_scan_waits_for_it | the lock released after a failed scan |
| S8 | app::runtime::tests::hot_plug_events_in_a_burst_make_one_update_and_none_after_terminate | no reset or reload when ids are unchanged |
| S17 | app::viewer_owners::tests::an_unplugged_twin_is_listed_by_its_own_folders_name; core::module_pairing::tests::every_list_of_every_world_is_pythons | labels and pairing |
| S28 | app::test_mode::tests::input_thread::an_unplugged_sticks_releases_pass_the_claim_check; actions::merge_axis::tests::an_unplugged_stick_works_the_merge_out_again_centred; app::ssm::tests::a_hat_off_centre_counts_and_a_release_or_centred_hat_does_not | hats centred; axes stay where they were |
| S29 | app::editor_worlds::curve_world::tests::an_axis_editor_hears_its_claimed_inputs_values_on_the_main_thread | reload of each screen |
| S31 | app::test_mode::tests::runtime_and_pump::a_config_change_during_a_run_reads_the_input_modules_again | Device change behavior = Ignore |
| S34 | drivers::hidhide_watch::tests::a_device_change_during_a_check_is_not_lost | the list re-read itself |
| S35 | ui::auto_mapping_tool_window::tests::a_reload_replaces_the_rows_and_the_two_lists_ask_their_own_loader | ticks kept across a rebuild |
| S40 | core::wiring::tests::context::a_mode_change_before_a_send_holds_for_the_sent_input; app::test_mode::tests::input_thread::a_binding_and_its_release_run_on_the_input_thread_in_arrival_order_with_the_window_frozen | the mode stamp at handling time |
| S43 | core::wiring::tests::context::actions_read_other_inputs_through_the_context; core::modules::tests::notices::an_unclaimed_ticked_input_is_traced_as_dropped | neutral reads for actions and scripts |
| S44 | app::test_mode::screens::tests::an_axis_the_driver_sends_reaches_the_calibration_feed_raw_and_before_the_calibration; ui::backends::calibration::tests::only_hardware_axis_events_with_a_raw_value_reach_the_models | the full list of holders |
| S58 | actions::change_mode::tests::switch_cycle_and_temporary_without_a_target_do_nothing | ignored and logged once |
| S73 | ui::hidhide_window::tests::sorted_by_name_then_instance | ticking a device hides all its interfaces |
| S81 | ui::hidhide_window::tests::sorted_by_name_then_instance | programs sorted by name |
| S85 | core::search_index::tests::paths_read_as_python_writes_them; os_win::codepage::tests::a_byte_above_ascii_is_read_in_the_oem_code_page_not_as_utf8 | program paths |
| S88 | app::test_mode::main_run::tests::gripes1::load_profile_over_unsaved_changes_waits; app::process_watch::tests::follows_the_auto_load_option_and_delivers_each_change_once | the notice "once per profile" |
| S105 | app::tester_wiring::tests::hid_path_is_the_device_paths_owners_answer; input_tester::compare::tests::twins_are_told_apart_by_their_instance_path | the Device ID and VID/PID fallback order |
| S110 | app::input_tester_link::tests::the_real_launcher_starts_nothing_under_test | `--gremlin-dir` and no console window |
| S148 | input_tester::state::tests::live_values_activity_and_follow_input | scrolling the button area |

**NONE:** S7 (hot-plug failure shown in the error dialog), S20 (vJoy device with discrete hats, unlisted or set up alike is left out), S23 (vJoy released only at start or on a vJoy change), S30 (stale, see above), S87 (no reload when its own program regains focus), S89 (profile file missing: say so once, then follow the S90 choice), S92 (a hook stopped right after start doesn't hang), S147 (Input Tester buttons area height), S149 (tester title bar and version).

## Page 03 modules (91 S-statements)

**COVERED**

| id | tests |
|---|---|
| S2 | core::modules::tests::folders::a_folder_of_another_stick_is_taken_by_name_only_when_it_fits |
| S4 | core::modules::tests::folders::a_devices_folder_is_found_by_its_id_then_its_name |
| S5 | core::modules::tests::folders::two_identical_sticks_each_get_their_own_folder |
| S6 | core::module_folders::tests::a_twin_never_writes_its_numbers_into_the_other_sticks_folder; ui::backends::calibration::tests::each_twin_keeps_its_own_calibration; core::modules::tests::folders::twins_find_their_own_folders |
| S10 | core::modules::tests::folders::built_in_devices_have_fixed_ids_and_names; app::ssm::tests::own_vjoy_and_own_xbox_pads_never_hold_but_a_real_pad_does |
| S18 | app::test_mode::tests::runtime_and_pump::a_config_change_during_a_run_reads_the_input_modules_again; app::module_sources::tests::a_device_or_vjoy_read_back_change_asks_the_rule_again |
| S28 | app::outputs::tests::vjoy_writes_go_through_the_output_module_and_are_kept_in_order; core::modules::tests::output::only_claimed_outputs_are_written |
| S31 | ui::module_window::tests::a_vjoy_with_a_module_and_unclaimed_outputs_reads_unclaimed_with_its_count_and_tip; app::outputs::tests::reads_go_through_the_input_and_output_modules |
| S34 | core::modules::tests::notices::a_busy_vjoy_is_told_once_per_run; app::test_mode::tests::runtime_and_pump::a_vjoy_another_program_holds_is_told_once; app::modules_world::tests::a_vjoy_another_program_holds_shows_on_its_card |
| S59 | app::modules_world::tests::import_from_copies_another_devices_file_and_undo_puts_things_back; core::module_import::tests::keeping_an_import_drops_its_undo |
| S64 | core::module_file_io::tests::damaged_files_are_refused_with_pythons_texts; core::device_pack::tests::refusals::an_import_onto_a_damaged_module_file_is_refused |
| S73 | ui::backends::modules::tests::the_shown_photo_is_the_image_then_the_background_then_the_bottom_picture |
| S73a | core::library::tests::names::renaming_a_set_up_device_renames_its_home_card; app::test_mode::tests::runtime_and_pump::the_open_profiles_owner_and_a_list_re_read_rename_a_shown_device |
| S96 | ui::module_window::tests::a_device_seen_before_gets_a_greyed_card_in_its_saved_place; ui::module_window::tests::an_unplugged_card_keeps_its_place_in_a_stack; ui::module_window::tests::the_tick_box_hides_and_returns_the_cards_and_keeps_their_places |
| S106 | ui::calibration::tests::reset_and_a_capture_are_steps_and_undo_stops_the_capture |
| S109 | core::modules::tests::folders::a_folder_of_another_stick_is_taken_by_name_only_when_it_fits; core::modules::tests::folders::a_folder_without_stored_numbers_is_refused_only_for_a_missing_control |
| S110 | ui::backends::calibration::tests::each_twin_keeps_its_own_calibration |
| S112 | core::module_file_io::tests::damaged_files_are_refused_with_pythons_texts; ui::module_setup_gripes_tests::module_setup_says_in_its_own_window_that_the_file_is_damaged |
| S128 | core::modules::tests::folders::built_in_devices_have_fixed_ids_and_names; core::modules::tests::folders::two_identical_sticks_each_get_their_own_folder |
| S130 | core::modules::tests::folders::a_stick_with_a_new_id_finds_its_folder_by_name; core::library::tests::keys::file_names_are_cut_to_80_characters |
| S131 | core::library::tests::names::reset_name_refused_by_the_folder_changes_nothing; core::library::tests::names::renaming_a_set_up_device_renames_its_home_card |
| S132 | core::modules::tests::folders::two_identical_sticks_each_get_their_own_folder; app::runtime::twin_folder_tests::an_undone_import_leaves_two_plugged_sticks_named_apart |
| S135 | core::device_pack::tests::same_file::a_device_photo_the_import_would_not_write_does_not_make_it_a_change; core::module_import::tests::an_import_over_a_file_keeps_the_background_and_the_old_file |
| S142 | ui::backends::xbox_setup::tests::turning_pads_on_makes_the_missing_modules_in_one_history_step; ui::backends::xbox_setup::tests::turning_pads_off_deletes_the_modules_above_with_their_guid; ui::backends::xbox_setup::tests::the_pad_label_is_the_modules_own_name |
| S144 | ui::backends::xbox_setup::tests::the_question_lists_bindings_to_the_pads_that_would_go_off; app::xbox_wiring::tests::xbox_setups_question_lists_the_open_profiles_sends_to_those_pads |

**PARTLY** (the same-file test is the nearest one where it appears once; gap named)

| id | tests found | missing |
|---|---|---|
| S1 | core::modules::tests::folders::a_devices_folder_is_found_by_its_id_then_its_name | no file bindings; every consumer uses the rule |
| S3 | core::library::tests::names::renaming_a_set_up_device_renames_its_home_card | the long list of places that follow a rename |
| S7 | app::library_store::tests::a_folder_found_by_its_name_for_another_id_is_never_removed | a vJoy with no id found by "vJoy n" |
| S8 | core::device_pack::tests::library_port_import_undo::the_outputs_go_where_the_user_sends_them_also_without_an_output_module | Export/Import and Output View sharing the rule |
| S19 | core::bound_unclaimed::tests::claim_with_no_module_makes_the_claims_from_empty | an old output file doesn't block the stick |
| S20 | core::modules::tests::calibration::calibration_comes_from_the_sticks_input_module | Run, Module Setup and Calibration on the same file |
| S24 | app::test_mode::tests::runtime_and_pump::only_the_keys_the_keyboard_module_claims_enter_the_wiring | what shows ticked |
| S25 | core::keys::tests::f13_to_f24_have_their_real_scan_codes | old files with bare scan codes |
| S29 | core::modules::tests::output::only_claimed_outputs_are_written | block and log once per Run |
| S30 | app::main_health::tests::cant_send_lists_the_outputs_with_a_reason_and_none_when_they_can_be_sent; app::editor_worlds::tests::the_send_osc_and_xbox_editors_follow_the_oscs_cant_send_and_pad_notices | the red box and tooltip |
| S32 | core::modules::tests::output::only_pads_that_are_on_are_sent_to | an old Xbox claim ignored |
| S33 | drivers::vjoy_output::tests::driver_checked_once_per_process | "only the output layer touches drivers" |
| S39 | ui::module_window::tests::the_card_menu_has_sensitivity_and_greys_only_what_needs_the_device_itself | no Module Setup on the Xbox card; Xbox Setup… in its place |
| S43 | core::library::tests::undo_steps::several_steps_undo_redo_and_titles | Module Setup's own Undo over ticks, 100 steps |
| S44 | core::module_file_io::tests::a_failed_write_is_kept_for_the_save_notice_and_a_good_one_clears_it; ui::module_window::tests::bound_targets_match_python | the device id recorded and the file bound |
| S46 | ui::driver_input_window::tests::plugging_in_keeps_the_edits_on_screen; core::module_import::tests::an_import_over_a_file_keeps_the_background_and_the_old_file | edit and save of an unplugged device |
| S52, S137 | ui::backends::modules::tests::the_shown_photo_is_the_image_then_the_background_then_the_bottom_picture; ui::backends::modules::tests::an_image_change_while_a_commit_runs_loses_neither | the menu text and the file in the device folder |
| S54 | core::modules::tests::folders::a_devices_folder_is_found_by_its_id_then_its_name | "(not saved yet)" display |
| S58 | core::module_import::tests::an_import_over_a_file_keeps_the_background_and_the_old_file | the previous file kept in the device's own folder |
| S60 | core::device_pack::tests::undo::a_failed_import_leaves_the_last_one_undoable_and_a_new_one_replaces_it | notice turning red |
| S62 | app::modules_world::tests::delete_file_keeps_an_automatic_copy_first_and_leaves_the_pictures; core::library_build::tests::a_module_file_autosave_keeps_only_the_setup_and_marks_the_device_deleted | the question first; refuse when the autosave can't be kept |
| S63 | core::library::tests::restore_history::files_and_list_restoring_an_older_delete_brings_back_only_that_setup | a failed delete leaves no History entry |
| S65 | core::module_import::tests::start_fresh_moves_a_damaged_file_aside_and_leaves_a_good_one | card text "Module file damaged – inputs blocked" |
| S66 | core::module_import::tests::start_fresh_moves_a_damaged_file_aside_and_leaves_a_good_one; app::modules_world::tests::start_fresh_sets_a_damaged_file_aside_and_leaves_a_good_one | ask first; a failed move says so |
| S67 | app::shell::info_calls::tests::modules_get_gives_the_path_the_stamp_and_lists_a_damaged_file_apart | Home, Run lists and card polling |
| S68 | app::library_store::tests::a_swap_while_a_profile_loads_leaves_whole_files; core::history::files::tests::a_whole_file_is_written_by_a_swap_and_leaves_no_temporary | module files specifically |
| S75 | app::xbox_wiring::tests::device_names_follow_the_one_rule | Driven by within a moment |
| S76 | ui::backends::modules::tests::an_input_cards_claim_is_read_again_only_when_its_file_changed | at most twice a second |
| S77 | app::viewer_owners::tests::an_unplugged_twin_is_listed_by_its_own_folders_name | counts after a save elsewhere |
| S78a | app::main_health::tests::cant_send_lists_the_outputs_with_a_reason_and_none_when_they_can_be_sent | red outline and the line on the card |
| S81 | ui::module_window::tests::the_tick_box_hides_and_returns_the_cards_and_keeps_their_places; ui::module_window::tests::renamed_sticks_keep_their_place_and_layout_like_python | dragging to reorder |
| S84 | ui::module_window::tests::the_card_menu_has_sensitivity_and_greys_only_what_needs_the_device_itself | stack and unstack |
| S85 | ui::module_window::tests::home_follows_the_three_view_settings_changed_in_options | Reset Size and the others |
| S88 | ui::module_window::tests::the_card_menu_has_sensitivity_and_greys_only_what_needs_the_device_itself | the full menu rules |
| S90a | ui::backends::auto_mapping::tests::an_input_module_of_a_device_that_is_not_plugged_in_ends_in_not_connected | Delete Device text and the others |
| S92 | app::modules_world::tests::delete_device_takes_the_devices_wires_out_of_the_open_profile | folder, card size and stack removed |
| S104 | ui::calibration::tests::a_curve_that_cannot_be_used_is_refused_with_its_reason | a hand-edited bad curve in a file |
| S116 | app::viewer_owners::tests::the_output_module_of_a_vjoy_is_the_first_one_that_resolves_to_it | the Output View's list |
| S118a | ui::backends::xbox_page::tests::the_notices_tell_the_page_what_changed_on_the_main_thread | Driven by in the header |
| S120 | core::device_pack::tests::refusals::a_damaged_output_module_file_is_left_alone | the Claim flow |
| S121 | core::held_layouts::tests::save_writes_the_layout_and_the_names_of_claimed_controls_in_one_write | the list's shape |
| S122 | app::viewer_owners::tests::the_three_lists_come_from_the_device_list_the_store_and_the_output_module; ui::input_viewer_window::tests::a_card_starts_at_the_sticks_real_position | the "(not claimed)" label |
| S122a | app::viewer_owners::tests::built_in_names_and_labels_and_the_inputs_own_names; ui::backends::xbox_page::tests::the_notices_tell_the_page_what_changed_on_the_main_thread | labels follow the notice |
| S126 | ui::backends::auto_mapping::tests::the_lists_read_again_on_the_three_hub_notices_and_no_others | the store sending the notice |
| S127 | ui::backends::modules::tests::an_input_cards_claim_is_read_again_only_when_its_file_changed | the ⚠ marks not following outside edits |
| S129 | core::module_folders::tests::a_seen_stick_stores_its_control_numbers_once_and_only_in_the_id_file | only the changed file rewritten |
| S133 | core::device_pack::tests::share_in::an_import_keeps_its_sounds_in_the_devices_folder_and_restore_takes_them_out | Copy Device Map and template pictures |
| S141 | ui::backends::xbox_setup::tests::the_question_lists_bindings_to_the_pads_that_would_go_off; app::xbox_wiring::tests::xbox_setup_makes_and_deletes_modules_through_the_real_store | the ViGEmBus check window |
| S143 | ui::backends::xbox_page::tests::the_pads_and_their_names_come_from_the_output_module | one Home card |
| S145 | core::modules::tests::output::only_pads_that_are_on_are_sent_to | the red ⚠ text |
| S136 | ui::module_window::tests::show_disconnected_is_one_home_undo_step_like_compact_view | steps for card size and order |
| S139 | ui::backends::xbox_page::tests::the_driver_line_reads_the_version_only_when_installed; app::xbox_wiring::tests::the_driver_line_says_what_is_wrong_and_the_links_open_through_the_desktop | the rest of the page |

**NONE:** S27 (a pressed unlisted key is added ticked as one Undo step), S45 (a physical stick saved is always an input; repairs old "dest" files), S75a (Driven by follows every change), S83 (card resize limits), S89 (Calibration and Auto Mapping open on the card's file), S115 (Output View read-only, Claim button), S117 (Output View Appearance saved in the file), S138 (card drag), S140 (Xbox Output View list), S146 (selection box on Home), S147 (Hide Selected Cards), S148 (Reset Size of Selected Cards).

**Retired:** S94.

## Page 04 profile-modes (45)

**COVERED**

| id | tests |
|---|---|
| S12 | core::profile_model::tests_ops::a_save_without_prune_leaves_the_actions_in_the_containers |
| S14 | core::profile_model::tests_ops::unfinished_actions_are_left_out_of_the_text_but_stay_in_the_profile; core::profile_model::tests_ops::a_draft_holds_its_actions_against_release |
| S15 | ui::main_window::backend::tests::a_failed_profile_save_names_the_file_and_says_why; app::library_host::tests::save_profile_as_notes_the_old_and_new_path_in_the_library_and_no_history_entry; ui::gripes_batch4x2_tests::style_and_template_failures_use_the_last_write_failure_sentence |
| S26 | core::profile_model::tests::a_link_to_a_missing_action_is_left_out_and_told_once; core::wiring::tests::build::a_missing_child_action_is_left_out_of_the_build |
| S27 | core::profile_model::tests::load_warnings_say_a_missing_parent_and_a_loop_of_parents; core::wiring::tests::modes::a_top_level_mode_inherits_nothing |
| S29 | core::script_list::tests::a_script_that_failed_keeps_what_the_profile_saved_and_says_why; app::test_mode::tests::runtime_and_pump::a_run_reads_and_writes_a_scripts_load_error_by_id_in_the_one_owner |
| S32a | app::main_health::tests::cant_send_lists_the_outputs_with_a_reason_and_none_when_they_can_be_sent; ui::main_window::backend::tests::repairs_and_what_cannot_be_sent_make_one_message_at_opening |
| S33 | core::config::tests::every_ticked_pattern_is_tried; core::config::tests::blank_and_broken_patterns_match_nothing; core::config::tests::a_typed_path_matches_whatever_the_slashes_and_case; app::process_watch::tests::follows_the_auto_load_option_and_delivers_each_change_once |
| S38 | ui::main_window::backend::tests::load_profile_over_unsaved_changes_waits_and_stops_nothing; ui::main_window::backend::tests::load_profile_stops_the_old_profile_before_taking_the_new_one_in; ui::main_window::backend::tests::load_profile_stops_only_after_the_new_file_is_read; app::test_mode::main_run::tests::gripes1::load_profile_over_unsaved_changes_waits |
| S46 | core::profile_model::tests::startup_mode_follows_rename_and_delete; app::profile_port::tests::a_rename_and_a_delete_reach_the_stored_last_mode_and_the_window_follow |
| S46a | core::profile_model::tests::every_mode_edit_is_undone_and_redone_exactly; ui::profile_qml::tests::manage_modes_undoes_and_redoes_each_edit; ui::gripes_answers_tests::manage_modes_has_the_undo_and_redo_keys |
| S47 | core::profile_model::tests::startup_mode_follows_rename_and_delete; core::device_pack::tests::undo::an_import_and_a_restore_that_edit_modes_are_refused_while_a_run_goes |
| S48 | core::device_pack::tests::undo::restore_import_follows_a_renamed_mode_and_leaves_out_a_deleted_one; core::history_profile::tests::undo_this_run_puts_back_every_input_once |
| S55 | app::test_mode::main_run::tests::stop_and_quit_flush_the_last_mode_on_the_input_thread; app::mode_manager::tests::a_changed_last_mode_is_saved_an_hour_after_the_last_change |
| S57 | core::wiring::tests::modes::mode_stack_previous_unwind_cycle_and_end_run; core::wiring::tests::modes::a_cycle_request_steps_the_actions_own_sequence |
| S59 | core::wiring::tests::modes::mode_stack_loops_resolve_to_the_oldest_or_newest |
| S64 | actions::macro_action::tests::the_options_default_delay_spaces_the_steps; actions::macro_action::tests::the_default_delay_is_the_profiles_or_the_options |
| S71 | core::profile_model::tests::a_shared_action_stays_while_an_input_uses_it |
| S88 | core::script_list::tests::a_script_that_failed_keeps_what_the_profile_saved_and_says_why |
| S94 | core::recovery::tests::a_crash_copy_is_offered_and_restore_makes_it_unsaved; core::recovery::tests::unsaved_edits_are_kept_and_undoing_them_removes_the_copy |

**PARTLY**

| id | tests found | missing |
|---|---|---|
| S9 | ui::backends::layout_profile::tests::the_pane_model_is_made_over_the_open_draft_and_dropped_with_it | the draft not counted as unsaved |
| S11 | core::profile_model::tests_ops::unfinished_actions_name_their_first_error; core::profile_model::tests_ops::a_save_without_prune_leaves_the_actions_in_the_containers | the dialog with Cancel and "Save without them" |
| S13 | core::stores::tests::plain_save_failure::a_failed_save_names_the_file_and_the_reason; ui::main_window::backend::tests::a_failed_profile_save_names_the_file_and_says_why | byte-identical temp-and-swap with a UTF-8 BOM |
| S18 | app::shell::profile_calls::tests::paths_are_the_same_whatever_their_slashes_and_case | Recent max 5, last profile remembered |
| S23 | ui::main_window::backend::tests::a_profile_that_did_not_load_is_said_plainly_and_the_cause_is_logged; app::test_mode::main_run::tests::gripes1::a_profile_with_a_missing_action_opens_and_runs_the_rest | reopen the previous profile, and the empty-profile fallback |
| S28 | actions::play_sound::tests::a_missing_file_plays_nothing; actions::load_profile::tests::no_file_chosen_is_unfinished_and_left_out | a missing Load Profile file keeps the action with a warning |
| S35 | app::test_mode::main_run::tests::gripes1::load_profile_over_unsaved_changes_waits | "Auto-load Waited" once per profile |
| S40 | core::profile_model::tests::mode_lists_do_not_put_capitals_first; app::shell::data_calls::parts_tests::modes_add_rename_remove_and_their_undo | blank and duplicate refusals |
| S44 | core::profile_model::tests::startup_mode_follows_rename_and_delete; app::test_mode::main_run::tests::e2e::the_stored_last_mode_follows_a_rename_and_a_delete_after_stop | Change Mode targets, Cycle, scripts |
| S58 | actions::change_mode::tests::switch_cycle_and_temporary_without_a_target_do_nothing | the log-once |
| S60 | app::axis_refresh::tests::a_run_start_sends_the_resting_axes_through_the_bindings | refresh on a mode change only while running, and only with the option on |
| S61 | app::test_mode::main_run::tests::gripes1::a_latched_smart_toggle_ignores_the_other_mode | Tempo and Double Tap |
| S73 | core::device_zip::xi_fix_x3_tests::unfinished_actions_are_said_and_an_input_with_none_written_is_left_out | refusing an unreadable snapshot |
| S81 | app::shell::ctl_calls::tests::the_devices_call_names_each_device_by_the_one_naming_rule | the action count |
| S90 | scripting::services::keyboard_and_periodic_callbacks_are_listed_and_called | the 0.01 s floor and Stop |
| S93 | core::library_copy::tests::active::a_module_write_that_fails_half_way_leaves_a_working_undo | Undo after a plain save |

**NONE:** S6 (a new profile is "Untitled" with one mode "Default"), S8 (only real edits count as unsaved), S22 (when the last profile won't open: Forget It or Keep), S31 (action order kept, library actions first), S36 (the profile file for auto-load is missing: say so once and stop the run unless Keep running is on), S39 (the last mode can't be deleted), S45 (delete-mode question with the binding count), S50 (a closed Manage Modes window stays quiet).

**Retired:** S65.

## Page 05 actions-editors (91)

**COVERED**

| id | tests |
|---|---|
| S3 | actions::registry::the_action_types_are_the_built_in_ones_only |
| S34 | core::profile_model::tests_ops::a_draft_holds_its_actions_against_release; core::profile_model::tests_ops::shared_actions_are_seen_from_the_pane; core::profile_model::tests_ops::unfinished_actions_are_left_out_of_the_text_but_stay_in_the_profile |
| S40 | core::profile_model::tests_ops::an_unfinished_action_is_left_out_but_what_it_holds_is_written; actions::save_drafts::a_macro_step_marked_unfinished_is_left_out |
| S46 | app::shell::data_calls::tests::treat_as_needs_confirm_and_undoes |
| S60 | core::profile_model::tests_ops::duplicate_copies_everything_inside_under_new_ids; actions::reference::tests::one_action_on_two_inputs_works_from_both |
| S65 | actions::save_drafts::a_condition_action_with_a_draft_condition_is_left_out_whole; core::profile_model::tests_ops::a_draft_holds_its_actions_against_release |
| S67 | core::profile_model::tests::a_link_to_a_missing_action_is_left_out_and_told_once; core::wiring::tests::build::a_missing_child_action_is_left_out_of_the_build |
| S68 | actions::play_sound::tests::a_missing_file_plays_nothing; actions::action_feedback::tests::a_missing_kept_sound_is_named_by_its_file; actions::load_profile::tests::no_file_chosen_is_unfinished_and_left_out |
| S122a | core::held_layouts::tests::a_write_by_anything_else_drops_the_change_it_replaced; ui::binding_pages::keyboard_qt::tests::a_replaced_layout_during_a_write_reloads_the_store_and_skips_only_the_rebuild |
| S129 | core::held_layouts::tests::save_writes_the_layout_and_the_names_of_claimed_controls_in_one_write |
| S152 | actions::axis_sensitivity::tests::positive_curvature_is_gentler_near_the_center; actions::axis_sensitivity::tests::negative_curvature_is_quicker_and_odd_symmetric; actions::axis_sensitivity::tests::output_range_is_what_full_deflection_gives |

**PARTLY**

| id | tests found | missing |
|---|---|---|
| S6 | ui::backends::options_window::tests::the_add_action_menu_and_auto_loading_rows_are_saved_as_lists; ui::options_window::tests::defaults_are_every_plugin_with_three_first_and_all_offered | the menu following that order; Root never listed |
| S11 | app::shell::options_calls::tests::help_get_answers_one_topic_as_text_or_html | a topic per action |
| S17 | actions::chain::tests::no_sequences_is_one_empty_sequence | what the editor shows |
| S21 | ui::backends::layout_profile::tests::the_pane_model_is_made_over_the_open_draft_and_dropped_with_it | edits not reaching the input until OK |
| S26 | ui::binding_pages::qt_base::tests::any_live_pane_with_edits_is_seen_and_a_gone_page_is_not | the Save / Discard / Cancel flow |
| S27 | actions::validity::tests::the_builders_leave_unfinished_actions_out; ui::backends::layout_profile::tests::every_call_gives_python_s_answer_pane_and_profile | Discard restoring exactly |
| S28 | ui::binding_pages::qt_base::tests::the_pane_model_is_made_before_its_signal_and_gone_before_the_close_signal; ui::gui_gripes_gg4b_tests::action_pane_names_the_mode_it_was_opened_in | the mode-change rule |
| S29 | core::profile_model::tests::mode_edits_are_refused_while_a_run_goes | the "The mode X was deleted..." message |
| S33 | ui::backends::layout_profile::tests::the_pane_model_is_made_over_the_open_draft_and_dropped_with_it | the title / unsaved flag |
| S35 | ui::binding_pages::keyboard_layout::tests::walk::a_profile_only_key_stays_after_its_last_actions_delete_undo_and_redo; ui::backends::hardware_layout::tests::over_the_real_profile::the_binding_steps_follow_undo_and_redo_of_a_mode_s_rename | 50 steps, and OK on every edit |
| S41 | core::profile_model::tests::a_shared_action_stays_while_an_input_uses_it | Undo re-sharing the object |
| S45 | actions::save_drafts::a_condition_action_with_a_draft_condition_is_left_out_whole | icon, hover, "Save without them" |
| S47 | core::profile_model::tests::a_shared_action_stays_while_an_input_uses_it | moving keeps it |
| S57 | ui::gripes_answers_tests::merge_axis_and_dual_axis_deadzone_say_use_this_axis | the lists' contents |
| S59 | ui::gripes_answers_tests::merge_axis_and_dual_axis_deadzone_say_use_this_axis | the shared action keeps its own name |
| S61 | core::profile_model::tests_ops::a_reference_is_copied_with_its_label_and_one_new_id | Cancel keeps the profile loadable |
| S62 | actions::reference::tests::one_action_on_two_inputs_works_from_both | OK in the editor changing both |
| S64 | actions::validity::tests::every_python_action_type_has_its_name; actions::gmap_write::every_tag_is_tested | save and load for every input type |
| S72 | ui::backends::keyboard_layout::tests::walks::the_page_shows_the_profile_s_keys_and_notes_and_names_them_from_the_layout | each added key once, with the mode's actions |
| S73 | ui::backends::keyboard_layout::tests::walks::an_added_key_s_step_follows_a_mode_s_rename_and_its_undo | Add Key selecting it |
| S75 | ui::binding_pages::keyboard_layout::tests::walk::a_profile_only_key_stays_after_its_last_actions_delete_undo_and_redo | the question, the Delete menu rule |
| S76 | app::editor_worlds::tests::the_keyboard_editor_reads_the_programs_one_layout | the editor letting go |
| S80a | actions::axis_delta::tests::children_see_the_axis_value_in_the_event; actions::unplug_tests::a_merge_inside_a_condition_is_worked_out_only_in_the_picked_list | Condition lists seeing changes |
| S90 | actions::map_to_vjoy::tests::a_latched_smart_toggle_holds_the_button; app::test_mode::main_run::tests::gripes1::a_latched_smart_toggle_ignores_the_other_mode | Tempo and Double Tap on the input thread |
| S121 | ui::backends::logical_layout::tests::the_page_says_its_change_and_names_its_device_and_controls | the page's build |
| S122 | core::held_layouts::tests::save_writes_the_layout_and_the_names_of_claimed_controls_in_one_write | stored in the module file |
| S127 | ui::sensitivity_window::tests::copy_to_an_axis_with_kept_edits_is_one_undo_step_there; ui::backends::logical_layout::tests::the_page_says_its_change_and_names_its_device_and_controls | Undo across OK, Delete, Save and Remove |
| S131 | ui::binding_pages::keyboard_qt::tests::a_press_counts_at_once_and_follows_once; ui::binding_pages::live_follow::tests::follows_matches_python_over_the_whole_grid | LED dots and bars |
| S136 | core::output_devices::tests::the_picker_answers_the_saved_output_in_the_panes_behaviour_as_python_does; app::editor_world::tests::a_new_map_to_vjoy_starts_on_the_first_claimed_output_not_used_in_the_mode | moving an action to another vJoy |
| S137 | core::modules::tests::notices::a_turned_off_vjoy_sends_the_cant_send_notice; app::main_health::tests::cant_send_lists_the_outputs_with_a_reason_and_none_when_they_can_be_sent | the red ⚠ display and tooltip |
| S138 | app::editor_worlds::tests::the_send_osc_and_xbox_editors_follow_the_oscs_cant_send_and_pad_notices; app::main_health::tests::cant_send_lists_the_outputs_with_a_reason_and_none_when_they_can_be_sent | the ⚠ on nested rows |
| S139 | app::test_mode::tests::seed_and_hooks::health_counts_the_bindings_whose_output_is_not_found | the Find bar tick |
| S140 | app::editor_worlds::tests::the_installed_editors_have_their_recorder_bound_and_their_notices_wired | names following a rename |
| S141 | ui::backends::xbox_setup::tests::the_question_lists_bindings_to_the_pads_that_would_go_off | the pad box contents |
| S151 | actions::axis_sensitivity::tests::positive_curvature_is_gentler_near_the_center; actions::axis_sensitivity::tests::out_of_range_values_are_set_to_the_nearest_end | offered on axes only; the editor's fields |
| S153 | actions::map_to_vjoy::tests::axis_relative_stops_at_the_end_of_the_range; ui::action_editor_backend::vjoy_button_targets_tests::an_axis_end_is_written_in_absolute_mode_and_kept_aside_in_relative | sensitivity setting the speed |
| S154 | ui::backends::sensitivity::tests::an_axis_sensitivity_in_the_file_reads_as_python_loads_it | the Condition set-up help |
| S155 | ui::sensitivity_window::tests::the_axis_list_marks_axes_with_unsaved_edits; ui::sensitivity_window::tests::an_axis_left_for_another_keeps_its_edits_and_undo; ui::sensitivity_window::tests::copy_to_gives_another_axis_this_axis_settings_as_kept_edits | opening and title |
| S156 | ui::sensitivity_window::tests::copy_to_gives_another_axis_this_axis_settings_as_kept_edits; ui::sensitivity_window::tests::copy_to_an_axis_with_kept_edits_is_one_undo_step_there | the Precision-off and Precision-on shapes |
| S157 | ui::sensitivity_window::tests::the_faint_other_curve_raises_where_python_does; ui::backends::sensitivity::tests::an_axis_sensitivity_in_the_file_reads_as_python_loads_it | recognising its own pieces |
| S158 | ui::sensitivity_window::tests::save_is_off_for_a_kept_axis_with_precision_on_and_no_button; ui::input_listener::relay::tests::esc_held_for_a_second_cancels_and_a_short_press_does_not | Bind Button from the claimed feed |
| S159 | ui::sensitivity_window::tests::copy_to_gives_another_axis_this_axis_settings_as_kept_edits; ui::gripes_answers_tests::four_more_greyed_buttons_say_why | the Remove from <axis> button |
| S161 | core::wiring::tests::context::a_press_switches_a_button_or_key_only_while_a_run_is_on | the Condition option "Toggled on" |
| S162 | ui::seen_tests::live_values_stop_for_a_hidden_window_and_come_back_with_it | Preview always on |
| S163 | app::editor_worlds::curve_world::tests::an_axis_editor_hears_its_claimed_inputs_values_on_the_main_thread; app::editor_worlds::curve_world::tests::an_axis_no_input_module_claims_does_not_move_the_dot | the dot position (deadzone then curve) |
| S164 | actions::response_curve::tests::center_deadzone_and_outer_deadzone | the two Deadzone rows |
| S165 | ui::sensitivity_window::tests::the_faint_other_curve_raises_where_python_does | the colour and the extra curves |
| S166 | ui::sensitivity_window::tests::an_axis_left_for_another_keeps_its_edits_and_undo; ui::sensitivity_window::tests::copy_to_an_axis_with_kept_edits_is_one_undo_step_there | the Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z keys |
| S167 | ui::action_editor_backend::tests::a_detached_response_curve_editor_answers_as_python | the menu's behaviour |
| S169 | ui::sensitivity_window::tests::basic_to_bezier_and_bezier_through_match_python_bit_for_bit | each type keeping its curve |
| S171 | actions::response_curve::tests::a_cubic_spline_passes_through_its_control_points | end points fixed at x = ±1 |
| S172 | ui::sensitivity_window::tests::basic_to_bezier_and_bezier_through_match_python_bit_for_bit | the Reset to Linear menu item |

**NONE:** S16 (child row naming), S19 (live LEDs and bars in rows), S25 (removing every action then OK clears the input), S31 (Delete hidden and refused for the open input), S36 (Undo waits while a pane is open), S37 (opening another device clears steps), S39 ("That change couldn't be put back."), S42 (label field), S51 (units and ranges), S58 ("+" makes a new instance), S125 and S125a (Appearance panel), S126 (row menu), S135 (Appearance panel closes when narrow), S142 and S143 (Bindings count and group details), S160 (axis row summary), S168 (host options), S170 (point controls follow the type), S173 to S175 (trace lines and grab areas), S176 to S180 (Reset to Default, drag range, Shift scaling, hover hints), S181 (editor keeps each type's curve).

## Page 06 runtime-outputs (52)

**COVERED**

| id | tests |
|---|---|
| S4 | core::modules::tests::output::nothing_is_sent_while_stopped |
| S7 | actions::macro_action::tests::the_default_delay_is_the_profiles_or_the_options; app::test_mode::tests::osc_and_options::the_options_macro_delay_reaches_the_macro |
| S16 | actions::load_profile::tests::a_press_asks_for_the_other_profile_and_the_release_does_not; app::test_mode::main_run::tests::e2e::a_load_profile_press_goes_to_the_window_which_loads_and_runs_it |
| S21 | core::output::tests::stop_releases_what_is_held_last_pressed_first; actions::map_to_keyboard::tests::a_release_after_a_mode_change_lets_go |
| S23 | actions::map_to_mouse::tests::stop_ends_the_motion_and_a_new_run_moves_again |
| S25 | actions::map_to_logical_device::tests::a_relative_loop_between_controls_is_ended_by_the_guard; actions::map_to_vjoy::tests::axis_relative_loop_belongs_to_the_run |
| S27 | core::wiring::tests::run_timers::stop_cancels_every_run_timer_and_fires_the_fire_at_stop_ones; core::wiring::tests::run_timers::a_cancelled_run_timer_never_runs |
| S32 | core::input_thread::tests::stop_is_bounded_with_a_stuck_call |
| S33 | core::modules::tests::claims::the_gate_passes_only_what_input_modules_claim |
| S35 | core::wiring::tests::dispatch::a_panicking_action_does_not_stop_the_others |
| S36 | core::wiring::tests::dispatch::paused_runs_only_always_execute_bindings; actions::pause_resume::tests::pause_twice_stays_paused; actions::map_to_vjoy::tests::no_hold_outlives_a_pause_or_the_run |
| S43 | app::test_mode::tests::input_thread::an_unplugged_sticks_releases_pass_the_claim_check |
| S47 | core::modules::tests::output::only_claimed_outputs_are_written; core::modules::tests::notices::a_turned_off_vjoy_sends_the_cant_send_notice |
| S49 | app::outputs::tests::vjoy_writes_go_through_the_output_module_and_are_kept_in_order; core::modules::tests::script::the_script_vjoy_goes_through_the_output_module |
| S50 | core::modules::tests::script::the_script_vjoy_goes_through_the_output_module; core::modules::tests::output::only_claimed_outputs_are_written |
| S52 | app::test_mode::tests::runtime_and_pump::a_vjoy_another_program_holds_is_told_once; core::modules::tests::notices::a_busy_vjoy_is_told_once_per_run; core::modules::tests::output::a_vjoy_another_program_holds_is_told_by_the_output_module |
| S54 | core::modules::tests::output::an_idle_held_vjoy_is_reset_after_60_s; core::modules::tests::output::the_keep_alive_follows_the_option |
| S58 | ui::backends::xbox_setup::tests::pad_names_match_output_xbox_pad_name; ui::backends::xbox_setup::tests::the_pad_label_is_the_modules_own_name; core::modules::tests::output::xbox_slot_is_the_bus_index_plus_one |
| S59 | actions::map_to_xbox::tests::trigger_upper_half_range; actions::map_to_xbox::tests::trigger_full_range |
| S60 | app::shell::live_calls::tests::xbox_calls_read_the_pads_and_never_plug_one |
| S64 | ui::backends::xbox_page::tests::the_driver_line_reads_the_version_only_when_installed; app::xbox_wiring::tests::the_driver_line_says_what_is_wrong_and_the_links_open_through_the_desktop |
| S68 | actions::macro_action::tests::empty_macro_does_not_block_next_macro |
| S74 | actions::play_sound::tests::a_missing_file_plays_nothing; os_win::sound::tests::a_file_that_cannot_be_opened_is_warned_about_once_and_the_next_still_plays |
| S97 | core::logical_device::tests::the_notice_is_one_per_burst_and_none_after_a_hand_sent_one |
| S99 | core::modules::tests::output::only_pads_that_are_on_are_sent_to |
| S102 | app::test_mode::main_run::tests::the_toolbar_mode_pick_switches_the_run_and_the_stopped_mode; app::test_mode::main_run::tests::stop_and_quit_flush_the_last_mode_on_the_input_thread |
| S104 | app::test_mode::main_run::tests::the_run_runs_the_windows_open_profile_with_its_unsaved_edits_not_the_file; app::test_mode::main_run::tests::e2e::profile_load_reads_once_and_the_engine_does_not_pick_up_another_file; app::test_mode::main_run::tests::e2e::every_profile_edit_is_refused_while_a_run_goes_and_works_after_stop |
| S189 | core::modules::tests::notices::a_keep_alive_reset_is_traced |
| S190 | app::test_mode::run_log::tests::start_and_stop_lines_pass_the_default_log_level; app::test_mode::tests::seed_and_hooks::a_run_writes_its_start_restart_mode_and_stop_trace_lines |

**PARTLY**

| id | tests found | missing |
|---|---|---|
| S9 | app::axis_refresh::tests::a_run_start_sends_the_resting_axes_through_the_bindings | a mode change with the option on |
| S14 | app::test_mode::main_run::tests::the_run_runs_the_windows_open_profile_with_its_unsaved_edits_not_the_file | the Run flag only while running |
| S19 | core::input_thread::tests::stop_runs_what_was_queued_before_it_and_refuses_the_rest; actions::macro_action::tests::running_macro_ends_at_once_on_profile_stop | a macro of the last Run leaving the new Run alone |
| S20 | actions::macro_action::tests::running_macro_aborted_on_profile_stop | each macro ends at its next step; a Pause step at once |
| S22 | actions::map_to_mouse::tests::stop_releases_a_held_button | one failing release not stopping the others |
| S24 | actions::axis_delta::tests::stop_releases_a_pulse_still_waiting | pulses sent before the drivers are released |
| S45 | ui::main_window::backend::tests::load_profile_over_unsaved_changes_waits_and_stops_nothing; app::process_watch::tests::follows_the_auto_load_option_and_delivers_each_change_once | Stop on focus loss unless Keep running |
| S46 | app::outputs::tests::reads_go_through_the_input_and_output_modules; core::modules::tests::claims::the_gate_passes_only_what_input_modules_claim | a condition on a stick plugged in later |
| S48 | ui::module_window::tests::a_vjoy_with_a_module_and_unclaimed_outputs_reads_unclaimed_with_its_count_and_tip; app::outputs::tests::an_axis_that_has_not_moved_is_read_from_the_driver_once | axis 0, button up, hat centre |
| S51 | app::modules_world::tests::a_vjoy_another_program_holds_shows_on_its_card; ui::backends::viewer::tests::the_card_watches_the_vjoy_devices_its_source_sends_to | viewers never opening a device |
| S56 | core::modules::tests::output::only_pads_that_are_on_are_sent_to | nothing to claim; an old claim ignored |
| S67 | actions::macro_action::tests::hold_macro_finishes_repetition_before_restarting | the Hold macro's first round on an instant release |
| S69 | actions::macro_action::tests::a_failing_step_ends_only_its_macro | a stuck driver step ending the macros behind it after 2 s |
| S75 | os_win::sound::tests::decode_failures_read_like_miniaudios | decoding off the event thread; freeing finished sounds |
| S83 | ui::backends::logical_layout::tests::the_page_says_its_change_and_names_its_device_and_controls | 50 steps, kept across profile loads |
| S84 | ui::action_editor_backend::tests::a_later_notice_from_an_editor_its_own_redraw_closed_goes_out_without_an_error | the close with a notice, and OK to the pane's own mode |
| S101 | app::test_mode::tests::runtime_and_pump::a_burst_of_driver_events_is_handed_on_in_order_at_once; app::test_mode::tests::runtime_and_pump::a_burst_of_changes_sends_one_cant_send_notice | the runtime never waiting on the window |
| S103 | scripting::script_surface::keyboard_logical_and_osc_variables_register_callbacks; app::test_mode::tests::input_thread::a_binding_and_its_release_run_on_the_input_thread_in_arrival_order_with_the_window_frozen | script callbacks on the input thread |
| S105 | app::shell::diag_calls::tests::program_ping_answers_for_a_frozen_main_thread; ui::main_window::backend::tests::load_profile_over_unsaved_changes_waits_and_stops_nothing | text to speech on the main thread |

**NONE:** S18 (a failed Run's connections disconnected at Stop), S44 (vJoy devices not released when only a stick plugs or unplugs), S80 (Assign Hardware lists and the Map to Logical Device add or remove), S98 (Xbox Viewer pad art from the program's gfx folder).

## Page 07 device-mapping-editor (106 S-statements)

**COVERED**

| id | tests |
|---|---|
| S32 | core::recovery::tests::unsaved_edits_are_kept_and_undoing_them_removes_the_copy; core::recovery::tests::kept_about_every_minute |
| S34 | core::recovery::tests::not_now_keeps_the_copy_and_discard_deletes_it; core::recovery::tests::a_crash_copy_is_offered_and_restore_makes_it_unsaved |
| S36 | core::module_pictures::tests::a_recovery_after_a_crash_in_the_middle_of_a_save_puts_the_old_state_back; core::recovery::tests::a_crash_copy_is_offered_and_restore_makes_it_unsaved |
| S38 | core::recovery::tests::a_damaged_copy_is_ignored |
| S80 | core::device_zip::template_tests::a_built_template_imports_back_as_a_copy; core::device_zip::template_tests::a_second_import_takes_the_next_free_number; ui::gripes_batch4x2_tests::a_failed_template_rename_names_the_file_and_the_reason |
| S82 | ui::backends::hardware_host::tests::print_and_export_settings_read_as_page_layout_reads_them |
| S97 | core::history::tests::a_module_goes_back_with_its_kept_picture_and_a_group_restores_each_part; app::history_host::tests::a_library_restore_knows_which_side_it_puts_back |
| S106 | core::module_pictures::tests::the_mapping_editors_save_keeps_a_picture_the_map_no_longer_names_until_the_edit_ends; core::module_pictures::tests::no_save_removes_the_unused_pictures_of_a_device_while_its_mapping_edit_is_open |
| S107 | core::module_pictures::tests::the_mapping_editors_save_keeps_a_picture_the_map_no_longer_names_until_the_edit_ends; core::module_pictures::tests::a_file_that_is_not_a_picture_is_refused_by_content_wherever_a_picture_is_added |

**PARTLY**

| id | tests found | missing |
|---|---|---|
| S5 | ui::backends::hardware_layout::tests::notes_over_the_profile::race_a_device_plugged_and_unplugged_during_page_edits | the top-of-map line text |
| S8 | ui::backends::hardware_layout::tests::notes_over_the_profile::race_a_device_plugged_and_unplugged_during_page_edits | the line of S5 |
| S9 | core::modules::tests::folders::two_identical_sticks_each_get_their_own_folder; ui::backends::modules::tests::two_unplugged_sticks_of_one_name_have_two_cards | the editor opening that file |
| S10 | core::library::tests::names::reset_name_refused_by_the_folder_changes_nothing | pictures moving with the rename |
| S12 | core::module_file_io::tests::damaged_files_are_refused_with_pythons_texts | the map shown empty and the save refused |
| S22 | ui::backends::calibration::tests::write_axes_writes_every_axis_in_one_save_as_the_calibration_writer; core::library_contents::tests::names_claims_map_and_calibration_each_have_their_row | keys kept on Save (claims, names, Appearance) |
| S26 | core::module_pictures::tests::the_mapping_editors_save_keeps_a_picture_the_map_no_longer_names_until_the_edit_ends | Cancel and Discard putting both planes back |
| S27 | core::device_pack::tests::refusals::a_damaged_output_module_file_is_left_alone | Cancel on a damaged file and saying so |
| S40 | ui::backends::modules::tests::a_picture_is_fitted_in_its_box_and_a_device_image_is_named_as_python_does; ui::backends::modules::tests::the_device_photo_layer_is_made_fitted_and_replaced_as_python_does | the picker and the layer |
| S41 | core::module_pictures::tests::no_save_removes_the_unused_pictures_of_a_device_while_its_mapping_edit_is_open | Clear Background as one Undo step |
| S62 | core::module_pictures::tests::a_file_that_is_not_a_picture_is_refused_by_content_wherever_a_picture_is_added | Paste and drop onto the plane |
| S67 | ui::device_map::hardware::tests::the_picture_folder_and_recent_colours_memories_are_not_exposed_settings | saved styles and recent colours |
| S76 | ui::backends::map_store::tests::two_edits_of_one_device_keep_the_last_saves_pictures_and_drop_the_rest | the Copy Device Map result |
| S85 | ui::print_export_gripes_tests::show_print_area_goes_back_to_how_it_was_when_print_and_export_closes | print area rules |
| S86 | ui::print_export_gripes_tests::show_print_area_goes_back_to_how_it_was_when_print_and_export_closes | the frame only while editing |
| S88 | ui::backends::hardware_host::tests::the_area_export_runs_on_its_own_thread_and_says_when_done | the PDF's paper and margins |
| S98 | ui::device_map::options::tests::sub_options_follow_their_parent_in_the_rows | Device Map Options window; the remembered last group |
| S99 | ui::side_panel_state_qml_tests::side_panel_state_reaches_qml_as_python_returned_it | panels and the menu bar |
| S105 | app::test_mode::tests::runtime_and_pump::the_module_layers_notices_and_the_programs_triggers_go_through_the_hub | wire labels following the notice |
| S109 | core::module_pictures::tests::the_mapping_editors_save_keeps_a_picture_the_map_no_longer_names_until_the_edit_ends; core::device_zip::template_tests::a_built_template_imports_back_as_a_copy | pictures copied on Save |
| S110 | core::device_zip::template_tests::a_built_template_imports_back_as_a_copy | the template as its own folder |
| S128 to S132 | ui::side_panel_state_qml_tests::side_panel_state_reaches_qml_as_python_returned_it; ui::window_plumbing::tools::tests::window_read_details_give_open_and_panel_width_on_a_side_panel_only; ui::gripes_answers_tests::background_mode_leaves_the_chips_panel_alone; ui::window_loops_tests::pool_filter_row_stays_inside_the_panel | only the state, not the look or limits |
| S136 | ui::device_map_gg3a_qml_tests::a_command_row_reads_the_editor_again_as_its_menu_opens | the Cut, Paste Here, Select All items |
| S156 | ui::device_map_gg3a_qml_tests::a_chip_over_its_own_hotspot_takes_the_press | the drop point |
| S157 | ui::backends::modules::tests::the_shown_photo_is_the_image_then_the_background_then_the_bottom_picture | saving the picture of the background |

**NONE:** S3, S6, S7, S14, S19, S30, S31, S39, S42 to S44, S53, S55, S55a, S57, S72, S73, S75, S79, S83, S87, S89, S92 to S95, S100, S102, S103, S108, S111 to S127 (the background and foreground plane behaviours, the banner, the Layers panel, snapping, printing both planes, large pictures), S137 to S155 (favourites, the banner text, drag thresholds, Shift, Ctrl and Alt modifiers, nudging, crop, mirroring, cursors, the size box, the multi-selection box, Reset Shape), S159 to S161 (grid cover, card face redraw, Reset Picture). Each is a QML, gesture or layout rule. No Rust test touches them; the nearest matches are unrelated.

---

## NONE and PARTLY, ranked by importance (user-visible and data-safety first)

1. **Data safety and damage handling, all NONE**
   - 03 S45: a stick saved in Module Setup is always an input, and an old "dest" file is repaired.
   - 03 S117: the vJoy Output View's Appearance is saved in the module file.
   - 03 S75a: Driven by follows every change.
   - 01 S31: an immediate write when no Qt app runs.
   - 01 S76: Cancel at any step calls off quit, restart and install.
   - 04 S22: Forget It or Keep for a last profile that won't open.
   - 04 S36: a missing auto-load profile stops the run.
   - 04 S39: the last mode can't be deleted.
   - 04 S45: the delete-mode question.
   - 04 S8: only real edits count as unsaved.
   - 06 S18: Stop disconnects what a failed Run connected.
   - 06 S44: vJoy devices stay when only a stick plugs or unplugs.
   - 02 S23: vJoy released only at start or on a vJoy change.
   - 02 S20: vJoy device with discrete hats or set up alike is left out.
   - 02 S92: a hook stopped right after start doesn't hang.
   - 02 S7: a hot-plug failure shown in the error dialog.
2. **Data safety, PARTLY**
   - 03 S62 and S63: Delete File asks first, refuses when the autosave can't be kept, and a failed delete leaves no History entry.
   - 03 S66: Start Fresh asks first and says when the move fails.
   - 03 S65: the damaged-file card text.
   - 01 S29 and S30: temp-and-swap of the settings file, and the flush on quit, restart and install.
   - 04 S13: the byte-identical UTF-8 BOM swap.
   - 04 S11: the "Save without them" dialog.
   - 04 S23: reopening the previous profile after a failed load.
   - 07 S26 and S27: Cancel and Discard in the editor.
3. **Startup and diagnostics**
   - 01 S15: a main window that fails to load reports its QML errors.
   - 01 S175 and S176: "Window:" warnings and WINDOW trace lines.
   - 01 S98 and S98a: the unhandled-exception dialog and QML warnings reaching the logs.
   - 01 S101: the 5 MB cap on the Qt log.
   - 01 S14: the "could not start" box.
   - 01 S21: off-screen mode closing no other process and making no tray icon.
   - 02 S89: a missing auto-load profile file says so once, then follows the S90 choice.
   - 02 S87: no reload when the program regains focus.
4. **Search and Options**
   - 01 S172: Search only reads.
   - 01 S166, S167 and S163: opening a result, its menu and Find uses.
   - 01 S161, S162 and S164 to S170: grouping, filters, Listen and the window states.
   - 01 S41, S42 and S53: Options layout details.
   - 01 S58, S60, S62 and S130: toolbar and About.
5. **Editors and undo (05)**
   - S36, S37, S39 and S25: undo rules, and removing every action then OK.
   - S31: Delete hidden for the open input.
   - S42: blank label kept.
   - S26 to S29: the unsaved-pane questions.
   - S64: save and load for every action and input type.
   - S11: a Help topic per action.
   - S173 to S181: Response Curve editor behaviour with no tests.
6. **Device Mapping Editor (07):** about 68 NONE statements. They cover the plane model, the Layers panel, gestures and printing, and need either Qt Quick tests or a different tag.

## Where I stopped
I triaged every S-numbered statement on pages 01 to 07. I did not triage the 92 non-statement tagged lines (file-table rows and history or fix notes). On page 01 I did cover the 16 bug and closure notes.

The COVERED list rests on test names. Before you retag, spot-check any entry whose gap you care about, and run `test_every_test_tag_names_a_test_that_exists`.