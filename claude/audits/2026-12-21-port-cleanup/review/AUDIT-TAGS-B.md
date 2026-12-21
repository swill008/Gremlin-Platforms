# AUDIT-TAGS-B (pages 08, 09, 10, 12, 13) — 2026-12-21, read-only (lead's copy of the agent's table)

180 tagged statements ("[test: none (Python test removed at the J3 gate; Rust tests cover it)]"): 116 covered, 53 partly, 11 none. Pages 14, 15: none tagged. Paths not yet resolved by test_spec_test_tags.py — check each.

## COVERED → retag with these rs: paths
08 S2,S3,S4 rs:core::history_profile::tests::changes_and_entries_match_python
08 S8 rs:core::history_modules::tests::entries_are_the_ones_python_makes; rs:core::history::tests::a_picture_is_kept_once_and_a_cut_short_copy_is_written_again; rs:app::store_env::tests::the_history_env_names_the_modules_folder_and_the_pictures_of_a_document
08 S12,S14 rs:core::history_modules::tests::entries_are_the_ones_python_makes
08 S13 rs:core::store_host::tests::a_failed_write_is_an_error_with_no_history_entry; rs:core::device_pack::tests::refusals::a_module_file_that_cannot_be_written_puts_the_pictures_back
08 S15 rs:core::config::tests::history_leaves_out_what_the_program_remembers_for_itself; rs:core::config::tests::history_titles_use_the_names_options_shows
08 S18 rs:core::history::tests::old_entries_and_unneeded_pictures_go; rs:core::history::tests::a_file_past_its_size_loses_its_oldest_entries
08 S21 rs:core::history::tests::a_damaged_line_is_skipped_and_the_next_entry_starts_on_its_own_line; rs:core::stores::tests::history_damaged_lines_are_skipped
08 S23 rs:core::history::tests::the_writer_writes_what_is_queued_and_ends_by_itself; rs:ui::backends::history::tests::the_writer_thread_writes_while_the_window_reads
08 S28 rs:ui::history_window::tests::same_thing_on_the_same_day_folds_into_one_run; rs:ui::history_window::tests::toggle_opens_and_closes_a_run_under_its_first_row; rs:core::history::tests::repeated_changes_fold_by_thing; rs:core::history::tests::close_writes_at_once_and_time_helpers_follow_the_clock
08 S28a rs:ui::history_window::tests::refresh_counts_new_changes_and_retags_rows_in_place; rs:ui::history_window::tests::show_new_inserts_above_when_the_rest_stays_as_it_was; rs:ui::history_window::tests::show_new_resets_when_the_top_row_regroups
08 S30,S30a rs:core::history_golden::describe_and_helpers_match_python; rs:core::history::tests::describe_texts_for_cleared_group_input_and_module
08 S32 rs:core::history::tests::filters_match_a_device_id_however_written
08 S35 rs:ui::history_window::tests::refresh_counts_new_changes_and_retags_rows_in_place; rs:ui::history_window::tests::show_new_with_nothing_waiting_does_nothing
08 S39 rs:core::history::tests::settings_go_back_through_apply_now_or_the_host; rs:core::history::tests::a_whole_profile_is_written_as_a_copy_and_outside_folders_ask
08 S39a rs:core::history::tests::settings_go_back_through_apply_now_or_the_host
08 S40 rs:core::history::tests::an_input_restore_goes_through_the_host_and_a_missing_entry_is_said; rs:app::history_host::tests::restoring_an_input_leaves_what_python_leaves; rs:app::history_host::tests::restoring_an_input_does_nothing_while_a_run_goes
08 S43 rs:core::history::tests::a_module_goes_back_with_its_kept_picture_and_a_group_restores_each_part; rs:app::history_host::tests::restoring_a_module_file_leaves_what_python_leaves; rs:app::history_host::tests::an_import_backup_is_not_put_over_a_newer_file_of_its_name
08 S44 rs:core::history::tests::settings_go_back_through_apply_now_or_the_host; rs:app::history_host::tests::restoring_settings_leaves_what_python_leaves
08 S45 rs:core::history::tests::a_whole_profile_is_written_as_a_copy_and_outside_folders_ask
08 S45a same + rs:app::shell::info_calls::tests::history_restore_unknown_entry_and_outside_question
08 S49 rs:core::device_zip::tests::export_with_bindings_carries_wires_and_the_output_module_with_its_picture; rs:core::device_pack::export::tests::write_pack_saves_reads_back_and_traces_as_python_does; rs:core::device_pack::tests::pack_reading::a_file_that_is_not_a_pack_is_refused
08 S53 rs:core::device_pack::export::tests::pack_modes_counts_the_modes_with_actions; rs:ui::export_import_fix_tests::the_mode_list_follows_another_profile_opened_meanwhile; rs:ui::device_pack_window::xi_fix_x5_tests::no_profile_is_known_to_the_window
08 S54 rs:core::device_pack::export::tests::plans_and_their_gmaps_match_python; rs:core::device_pack::tests::window::the_window_shows_what_python_shows_for_every_piece
08 S55 rs:core::device_pack::export::tests::plans_and_their_gmaps_match_python; rs:core::device_zip::tests::export_of_chosen_modes_keeps_those_wires_their_tree_and_actions
08 S59 rs:core::device_pack::tests::window::the_window_shows_what_python_shows_for_every_piece; rs:core::device_pack::tests::window::the_window_for_a_fresh_stick_and_a_few_pieces
08 S59a rs:core::device_pack::tests::new_device::peek_says_which_device_the_file_goes_onto_at_first; rs:ui::export_import_fix_tests::a_file_goes_onto_the_one_device_it_is_for
08 S59b rs:core::device_pack::tests::new_device::a_pack_imported_as_a_new_device_and_undone; rs:core::device_pack::tests::new_device::a_new_device_whose_name_is_taken_gets_a_number; rs:ui::export_import_fix_tests::the_question_lists_what_the_file_brings
08 S59c rs:core::device_pack::tests::golden::golden_every_piece_onto_a_stick_with_a_file
08 S60 rs:core::device_pack::tests::pack_reading::a_newer_pack_label_is_refused; rs:ui::export_import_fix_tests::a_file_that_cannot_be_opened_says_the_cores_reason
08 S61 rs:core::device_pack::tests::undo::driver_notes_use_the_output_modules_words; rs:app::library_wiring::tests::a_missing_vjoy_driver_is_named_in_the_driver_notes
08 S62 rs:ui::export_import_fix_tests::the_name_box_takes_the_files_device_name_when_nothing_else_is_suggested
08 S64 rs:core::device_pack::tests::window::the_window_shows_what_python_shows_for_every_piece; rs:ui::export_import_fix_tests::the_question_lists_what_the_file_brings
08 S68 rs:core::device_pack::tests::refusals::a_ticked_mode_replaces_only_that_devices_wires
08 S69 rs:core::device_pack::tests::golden::golden_every_piece_onto_a_stick_with_a_file; rs:core::device_pack::tests::imported_action_refs::modes_imported_one_by_one_share_the_actions_they_share_in_the_file
08 S70 rs:core::device_pack::tests::imported_action_refs::every_action_follows_an_output_to_its_new_vjoy_or_pad
08 S71 rs:core::device_pack::tests::refusals::modes_are_made_under_their_parent_and_look_alikes_are_matched; rs:core::device_pack::tests::imported_action_refs::change_mode_goes_to_the_modes_here; rs:core::device_pack::tests::undo::an_import_and_a_restore_that_edit_modes_are_refused_while_a_run_goes
08 S72 rs:core::device_pack::tests::refusals::missing_logical_inputs_are_named_or_created; rs:core::device_pack::tests::imported_action_refs::logical_and_osc_inputs_of_every_action_are_made
08 S73 rs:core::device_pack::tests::import_core_fixes::an_image_with_the_same_name_and_other_bytes_gets_a_free_name
08 S75 rs:core::device_pack::tests::golden::golden_every_piece_onto_a_stick_with_a_file; rs:core::device_pack::tests::same_file::a_device_photo_the_import_would_not_write_does_not_make_it_a_change
08 S76 rs:core::device_pack::tests::refusals::a_picture_that_cannot_be_written_puts_everything_back; rs:core::device_pack::tests::refusals::a_module_file_that_cannot_be_written_puts_the_pictures_back
08 S77 rs:core::device_pack::tests::undo::a_failed_import_leaves_the_last_one_undoable_and_a_new_one_replaces_it; rs:core::device_pack::tests::import_core_fixes::an_import_that_changes_nothing_is_found_on_the_first_import_too
08 S79a rs:core::device_pack::tests::same_file::file_problems_are_said_in_plain_words_gripe_92; rs:ui::export_import_fix_tests::texts_from_the_file_are_plain_text
08 S79b rs:core::device_pack::tests::window::the_window_shows_what_python_shows_for_every_piece
08 S80 rs:core::device_pack::tests::undo::undo_import_asks_about_a_later_save_then_puts_everything_back; rs:core::device_pack::tests::new_device::a_pack_imported_as_a_new_device_and_undone; rs:core::device_pack::tests::import_core_fixes::restore_import_removes_the_folder_an_import_onto_a_device_made
08 S83 rs:core::device_pack::tests::undo::the_wires_are_not_put_back_into_another_profile
08 S84 rs:core::device_pack::tests::undo::an_undo_that_cannot_put_a_file_back_says_which; rs:core::device_pack::tests::undo::restore_import_follows_a_renamed_mode_and_leaves_out_a_deleted_one
08 S85 rs:app::modules_world::tests::import_from_copies_another_devices_file_and_undo_puts_things_back
08 S87 rs:core::library::tests::search_misc::settings_default_and_change; rs:app::library_wiring::tests::moving_the_library_switches_its_folder
08 S89 rs:core::library::tests::configurations::a_device_file_is_looked_at_and_imported_onto_the_stick_chosen; rs:core::library_copy::tests::copy::copy_puts_the_setup_on_the_stick_and_records_it
08 S91,S92,S94 rs:actions::auto_mapping_golden::the_mapper_matches_the_python_mapper_case_by_case
08 S93 same + rs:app::mapper_wiring::tests::claiming_the_outputs_writes_the_output_modules_file
08 S98 rs:core::profile_model::tests_ops::vjoy_outputs_used_follow_python
08 S106a rs:core::device_pack::export::tests::pack_devices_marks_damaged_files_and_labels; rs:core::device_pack::tests::imported_action_refs::an_import_onto_a_twin_gets_actions_of_its_own; rs:app::library_store::xi_fix_x4_tests::an_unplugged_twin_with_its_own_folder_is_listed
08 S107 rs:ui::device_pack_window::tests::the_exporting_flag_blocks_a_second_export_until_done; rs:ui::device_pack_window::xi_fix_x5_tests::the_size_is_asked_for_the_ticked_modes; rs:app::pack_owners::tests::the_export_thread_writes_while_an_import_runs
08 S110 rs:core::library::tests::configurations::an_unreadable_pack_is_refused_in_pythons_words; rs:core::device_zip::tests::a_bad_wires_file_is_refused_on_read_back_with_pythons_text
08 S111 rs:core::device_zip::tests::export_with_bindings_carries_wires_and_the_output_module_with_its_picture; rs:core::device_pack::export::tests::export_fixes::the_extension_is_added_to_the_name_as_typed; rs:core::device_zip::tests::export_of_chosen_modes_keeps_those_wires_their_tree_and_actions
08 S113 rs:core::device_pack::export::tests::plans_and_their_gmaps_match_python; rs:core::device_pack::tests::golden::golden_every_piece_onto_a_stick_with_a_file; rs:core::device_zip::xi_fix_x3_tests::an_image_outside_the_devices_folder_is_copied_into_the_file
08 gap32 rs:core::device_pack::export::tests::export_fixes::a_device_over_the_limit_is_refused_before_anything_is_written; rs:core::device_pack::tests::pack_reading::bad_wires_are_named_with_their_path
08 gap33 rs:app::mapper_wiring::tests::an_empty_slot_has_no_profile; gap34 rs:core::stores::tests::history_damaged_lines_are_skipped; gap35 rs:core::history::tests::a_picture_is_kept_once_and_a_cut_short_copy_is_written_again + rs:core::history::files::tests::a_whole_file_is_written_by_a_swap_and_leaves_no_temporary; gap37 rs:core::history::tests::a_flush_beside_the_writer_keeps_the_order; gap38 rs:core::device_pack::export::tests::export_fixes::checked_controls_list_the_keyboards_keys_by_name + rs:core::device_pack::tests::import_core_fixes::the_keyboards_chosen_keys_are_checked_controls_and_are_merged; S112, gap39-42 composite (use the named statements' tests)
09 osc.py row rs:os_win::osc_manager::tests::open_always_stays_open_until_close_always; rs:os_win::osc_manager::tests::test_mode_never_binds
09 S18 rs:os_win::osc_manager::tests::listen_with_osc_off_shows_where_to_turn_it_on; rs:os_win::osc_manager::tests::a_port_already_bound_is_reported_with_its_reason; rs:os_win::osc_net::tests::real_port_in_use_names_this_program
09 S141 rs:ui::binding_pages::osc_layout::tests::every_input_row_has_its_live_line_released_and_never_before_a_message; rs:app::osc_host::tests::a_matched_message_notes_the_live_value_and_the_last_address; rs:os_win::osc_manager::tests::a_monitor_hold_alone_reads_messages_into_the_monitor_and_the_trace
09 S167 rs:core::trace::tests::osc_rate_repeat_and_blocked_rules
09 S168 same + rs:os_win::osc_net::tests::malformed_packets_are_counted_and_logged_at_most_ten_times; rs:app::osc_host::tests::a_missing_condition_input_is_logged_ten_times_per_run
09 S169 rs:os_win::osc_net::tests::malformed_packets_are_counted_and_logged_at_most_ten_times; rs:app::script_osc::tests::a_refusal_is_logged_once_for_the_run
09 S172a rs:os_win::osc_manager::tests::open_always_stays_open_until_close_always; rs:os_win::osc_manager::tests::osc_off_does_not_open_the_port; rs:os_win::osc_manager::tests::run_opens_the_port_only_for_a_profile_with_osc_inputs
09 S176 rs:ui::backends::osc_card::tests::a_closed_port_reads_as_not_listening_yet_then_listening_on_its_port; rs:ui::backends::osc_card::tests::a_failed_bind_reads_as_failed_with_its_reason; rs:ui::osc_monitor_window::tests::the_card_line_matches_python
09 S177 rs:ui::osc_monitor_window::tests::the_listening_text_matches_python; rs:ui::osc_monitor_window::tests::the_card_timers_follow_the_python_model
09 S49 rs:os_win::sound::tests::nothing_plays_with_no_run_now_or_at_the_next_run; rs:os_win::sound::tests::stop_drops_the_queue_and_cancels_what_plays
09 S53 rs:actions::play_sound::tests::a_missing_file_plays_nothing; rs:actions::play_sound::tests::an_unreadable_file_does_not_stop_the_run; rs:os_win::sound::tests::a_file_that_cannot_be_opened_is_warned_about_once_and_the_next_still_plays
09 S72 rs:ui::system_tray::real_mode_tests::a_native_tray_icon_is_never_made_without_real_mode; rs:app::shell::tests::off_screen_is_decided_the_way_python_decides_it
09 S80 rs:app::shell::program::tests::dp_follows_the_saved_scale_only_with_windows_scaling_off; rs:ui::option_models::tests::scale_slider_follows_windows_scaling
09 S81 rs:ui::option_models::tests::scale_is_clamped_both_ways; rs:ui::backends::option::tests::set_ui_scale_saves_only_a_change_and_always_tells_the_hub
09 AUD-OSC-01 rs:ui::backends::osc_info::tests::the_default_file_reads_as_the_default_summary; rs:ui::backends::osc_info::tests::an_edited_target_and_every_target_are_listed; rs:ui::backends::osc_info::tests::output_off_and_no_targets
09 G-OSC66 rs:ui::binding_pages::osc_layout::tests::every_input_row_has_its_live_line_released_and_never_before_a_message; rs:ui::backends::osc_layout::tests::follow_tells_the_model_what_the_hub_says_on_the_main_thread
10 S6 rs:core::library::tests::states::twin_sticks_one_unplugged_only_the_plugged_one_is_connected; rs:core::library::tests::states::a_deleted_stick_shows_as_deleted; rs:core::library::tests::states::a_pack_device_not_on_this_pc_stays_not_connected; rs:core::library::tests::states::internal_inputs_are_always_listed_after_the_devices
10 S11 rs:core::library_contents::tests::a_configuration_says_what_it_holds; rs:core::library_contents::tests::names_claims_map_and_calibration_each_have_their_row
10 S14 rs:core::library_build::tests::export_setup_writes_the_pack_where_picked_and_logs_it; rs:core::library_build::tests::export_says_which_file_which_folder_and_why_when_it_cannot_write
10 S18 rs:core::library::tests::keeping_autosave::keeping_writes_the_pack_and_lists_it; rs:core::library_build::tests::an_autosave_is_kept_through_the_port_and_read_back_as_python_writes_it; rs:core::device_zip::tests::the_library_build_keeps_the_whole_folder_for_an_autosave
10 S20a rs:core::device_zip::tests::a_damaged_module_file_goes_in_as_it_is_with_its_reason; rs:core::library_copy::tests::copy::a_damaged_module_file_is_never_copied_to_another_stick
10 S35 rs:app::library_owners::tests::a_device_file_is_looked_at_then_imported_onto_the_chosen_stick; rs:app::library_owners::tests::a_file_that_is_not_a_device_file_is_refused_when_looked_at_and_when_imported; rs:core::library::tests::states::a_pack_device_not_on_this_pc_stays_not_connected
10 S51 rs:app::library_owners::history_tests::every_library_change_is_the_recorded_history_entry_and_undo_redo_put_it_back; rs:core::library::record::tests::a_change_is_one_entry_with_the_list_and_each_pack_before_and_after; rs:core::library::tests::restore_history::files_and_list_restoring_an_older_delete_brings_back_only_that_setup
10 S57 rs:core::library::tests::list_disk::rows_that_cant_be_read_are_left_out_and_kept; rs:core::library::tests::keys::file_names_are_cut_to_80_characters
10 S60 rs:core::device_zip::tests::current_pack_is_the_exact_build_with_what_it_holds; rs:core::library_build::tests::an_exported_setup_has_no_exact_copy_and_the_autosave_keeps_it
10 S61 rs:app::library_store::tests::pictures_and_photo_keys_match_python; rs:app::library_store::tests::swap_over_the_real_store_writes_pythons_module_files_and_profile; rs:core::library_copy::tests::copy::copy_puts_the_setup_on_the_stick_and_records_it
10 S63 rs:core::device_zip::tests::a_stick_with_no_module_file_gets_only_its_bindings; rs:core::device_zip::tests::a_damaged_module_file_goes_in_as_it_is_with_its_reason; rs:core::library_build::tests::a_cleaned_file_imports_as_a_setup_and_goes_out_as_it_came
12 S4a rs:core::screen_saver::tests::countdown::test_no_second_screen_saver_while_one_runs
12 S16a rs:core::screen_saver::tests::status_trace::test_restart_line_names_same_mouse_as_last_traced
13 S3 rs:app::shell::ctl_calls::tests::the_devices_call_lists_devices_as_python_does; rs:app::shell::ctl_calls::tests::the_log_call_gives_the_last_lines_and_checks_its_arguments; rs:app::shell::info_calls::tests::health_list_has_findings_and_plugin_notices_as_their_own_part; rs:app::shell::profile_calls::tests::the_profile_fields_of_state_come_from_the_window
13 S7 rs:core::history_profile::tests::the_inputs_the_api_changed_are_marked_by_api_whoever_saves; rs:app::shell::ctl_calls::tests::an_option_change_is_titled_as_history_shows_it; rs:core::history::tests::an_unknown_area_is_filed_under_settings_and_made_by_marks_the_title
13 S8 rs:core::control::tests::the_log_line_has_the_python_form
13 S11 rs:ctl::e2e::an_error_answer_exits_1_with_the_call_named; rs:ctl::e2e::no_endpoint_file_exits_4_control_off; rs:ctl::help_vs_python::usage_errors_match_python; rs:ctl::format_vs_python::text_and_json_match_python
13 S21 rs:app::shell::ctl_calls::tests::the_devices_call_lists_devices_as_python_does; rs:app::shell::ctl_calls::tests::the_devices_call_names_each_device_by_the_one_naming_rule
13 S23 rs:ctl::e2e::call_reaches_a_batch_1_call_by_name; rs:ctl::e2e::options_and_call_send_their_arguments
13 S24 rs:app::shell::profile_calls::tests::run_start_and_stop_go_through_the_windows_activate_gremlin_and_wait_for_its_answer; rs:app::shell::profile_calls::tests::a_run_that_does_not_start_is_the_calls_failure_with_the_programs_heading
13 S32 rs:app::test_mode::tests::seed_and_hooks::the_switch_is_the_flag_or_the_variable; rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode
13 S33 rs:app::test_mode::tests::seed_and_hooks::send_input_values_are_checked; rs:app::test_mode::tests::input_thread::input_simulate_goes_through_the_driver_queue_in_arrival_order; rs:app::test_mode::tests::seed_and_hooks::the_pump_thread_hands_each_input_on_before_the_call_answers
13 S34 rs:app::outputs::tests::vjoy_writes_go_through_the_output_module_and_are_kept_in_order; rs:app::outputs::tests::xbox_targets_reach_the_pad_through_the_output_module; rs:app::test_mode::tests::osc_and_options::read_outputs_answers_only_what_came_after_the_marker
13 S35 rs:app::test_mode::tests::osc_and_options::the_test_runtime_hands_the_program_clock_to_the_fakes; rs:app::test_mode::tests::input_thread::run_timers_fire_on_the_input_thread_and_wait_for_it
13 S37 rs:app::shell::ctl_calls::tests::the_back_doors_to_hidhide_and_the_displays_are_closed_outside_test_mode; rs:app::test_mode::tests::seed_and_hooks::the_switch_is_the_flag_or_the_variable
13 TEST-READ-KEYS-RACE rs:app::test_mode::tests::seed_and_hooks::stop_waits_for_the_key_sender_after_releasing_held_keys; rs:app::test_mode::tests::osc_and_options::settle_input_waits_for_the_input_thread

## NONE (11) — for the user
08 S84a Restore Import hint text; 08 S102 Esc must not close Auto Mapping / Export-Import (a stick can send Esc); 08 S33 History "Only …" line / Show All; 09 S48 profile versions 14-16 read, old OSC section ignored; 09 S137 OSC Monitor panel docking/folding/remembered; 09 S86 help topic per action, valid menu paths, nothing removed; 09 S83 no window larger than the screen; 09 S175 OSC full-name line; 10 S46 Library empty-space menu; 09 G-OSC68 OSC Monitor close warnings; 09 OSC-LEGACY old converters stay removed.

## PARTLY (53) — for the user (what is untested, per the agent)
08: S9 (Background eye/opacity/hint program-settings only), S20 (session picture-keep exception), S24 (bounded quit wait; quit when the folder can't be made), S29 (Search finds title/device words), S37 (same change again after Restore), S38 (button wording, ask first: QML), S49a/S50/S106 (Home card opens export on that device), S52 (log names damaged file), S57 (Save filter QML; refusing inside modules folder partly), S58 (Show Folder opens the right place), S81/S82 (Restore Import lifetime), S86/S88 (autosave hook-up end to end), S90 (card menu ticks its module), S95 (ask first; no unused actions left), S100 (History / Auto Mapping "profile is running" notes), S114/gap36 (background layer restore; failed Restore write leaves pictures).
09: osc_device_model row (inputIdentifier cache), S32 (tint on the page), S52/S54/S55 (audio thread: decode thread, quick Stop, no endless wait), S69 (pages unload in tray), S87 (glossary across all text), S97 (address listing; 0.0.0.0 never listed), S166 (all five areas), S170 (settings not read per message), S171 (no traceback; TouchOSC refusal on import), S172 ("no target named", "no host or port"), S173 (logicalDeviceModified by name), S174 (unsaved controls offered), G-OSC67 (Send OSC editor shows the kept target).
10: S3/S64/S65/S66/S39/S50 (QML layout/drop/selection), S15 (ask-first names what goes), S52 (last-seen/name/record removal), S58 (edit announced + bindings notice), S59 (names notice reaching viewers/editors), S62 (background layers through Save/Copy/Restore), LONG-PATH.
12: S42 (wake line's named cause), JOURNAL-SWAP-RETRY (swap succeeds on retry).
13: S17 (commands lists only main window's), S36 (test.reset forgets keys/mouse), WINDOW-OPEN-RUST-BACKEND.
