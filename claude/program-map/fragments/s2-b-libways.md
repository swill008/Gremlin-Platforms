page: 16
section: 2
- S2 group B LIBWAYS (2026-12-24, branch `s2/b-libways`; Spec: 16 S143, S144, S149, S151; 13 S162; 01 S65, S258): the ways in. `qml/main_commands.js` (the window key `actionLibrary` and the command `tools.actionLibrary`, Tools > Mapping right after Binding Flow Editor, no "...", the palette words flow, connection and library; 333 lines, was 328), `qml/MainMenuBar.qml` (the menu row; 146, was 145), `qml/MainWindows.qml` (`openActionLibrary(row)`: `Helpers.createHere("WindowActionLibrary.qml")`, then `selectRow(row)` when a row is given; 407, was 395), `qml/Main.qml` (`openActionLibrary(row)` forwards to it; 980, was 974), `qml/help_links.js` (`tools.actionLibrary` may be opened from Help; 97), `qml/help/index.js` (the chapter, after Binding Flow Editor; 97, was 96).

page: 16
section: 2
- S2 group B LIBWAYS (branch `s2/b-libways`): `qml/help/action_library.js` (new, 142 lines, 8 topics in 3 sections): the Help chapter "Action Library" (words table B29), written to the writing guide; it names no Use in Flow Editor button and no drag from the window, which land at D2 (contract 2.3).

page: 16
section: 2
- S2 group B LIBWAYS (branch `s2/b-libways`): `native/crates/app/tests/window_audit_library.rs` (new, 148 lines): the Action Library's live window audit, on `window_audit_flow.rs`'s pattern; it has no skip of its own for a missing `qml/WindowActionLibrary.qml` (LIBWIN's, merged in the same batch): with no window it fails, so it fails on the base. `test/unit/test_action_library_ids.py` (new, 219 lines): source pins for the ways in, the window's nine ids, the panel's ids and the foot line (the pins on LIBWIN's and LIBPANEL's files skip naming the group). `test/behaviour/test_action_library.py` (new, 322 lines): the real-path E2E, skips naming LIBWIN (the two ways-in tests run now).

page: 16
section: 2
- S2 group B LIBWAYS (branch `s2/b-libways`, pins flipped): `test/unit/test_open_ids.py`, `test/unit/test_help_show_links.py`, `test/unit/test_flow_editor_ways_in.py` (the Tools > Mapping order), `test/parity_ui/test_every_window_opens.py`, `test/unit/test_help_topics_script.py` (15 chapters, was 14), `native/crates/core/src/trace_response/tests.rs` (`openActionLibrary` among the timed openers, 10).

page: 16
section: 11
- S2 group B LIBWAYS (`s2/b-libways`): S143 [test: test_action_library_ids.py::test_tools_mapping_lists_the_action_library_right_after_the_flow_editor, test_open_ids.py::test_the_flow_editor_opens_by_its_tools_id_not_the_pane_id, test_flow_editor_ways_in.py::test_tools_mapping_lists_the_flow_editor_after_the_mapping_editor, test_help_show_links.py::test_the_flow_editor_ways_in_can_be_shown_by_help]; S144, S149 [test: test_action_library_ids.py::test_the_command_row_is_a_window_with_the_palette_words, test_action_library_ids.py::test_the_window_has_its_key_for_window_open]; S151, S161 [test: test_action_library_ids.py::test_main_opens_the_one_window_and_forwards_the_row, rs:core::trace_response::tests::every_command_that_opens_a_window_goes_through_the_timed_owner]; Help [test: test_action_library_ids.py::test_help_may_open_the_action_library, test_action_library_ids.py::test_help_has_the_action_library_chapter_after_the_flow_editor_chapter]; D2 hold-back [test: test_action_library_ids.py::test_no_file_mentions_use_in_flow_editor_as_an_action_library_id_yet]; S210, S164, S157 (these skip naming LIBWIN or LIBPANEL until their files are on the branch) [test: test_action_library_ids.py::test_the_window_declares_its_nine_ids_once_each, test_action_library_ids.py::test_the_window_has_its_key_its_memory_and_one_lookup, test_action_library_ids.py::test_export_is_always_export_flow, test_action_library_ids.py::test_the_panel_declares_its_ids_once_each_under_the_editors_key, test_action_library_ids.py::test_the_panels_foot_line_points_to_the_action_library]; live (need the built program; the window ones skip naming LIBWIN) [test: rs:app::window_audit_library::the_action_library_opens_and_reads_clean, test_action_library.py::test_the_action_library_is_a_menu_command_after_the_flow_editor, test_action_library.py::test_the_palette_finds_the_action_library_by_its_words, test_action_library.py::test_one_window_opens_again_and_raises_it, test_action_library.py::test_a_file_put_there_by_hand_shows_after_focus, test_action_library.py::test_find_show_level_and_fits_narrow_the_list, test_action_library.py::test_show_and_level_are_kept_and_find_is_not, test_action_library.py::test_select_shows_the_facts_line, test_action_library.py::test_rename_describe_duplicate_and_delete, test_action_library.py::test_a_name_in_mine_and_imported_is_bad_args_naming_both_keys, test_action_library.py::test_the_work_goes_on_while_the_profile_runs, test_action_library.py::test_the_item_menu_opens_with_the_menu_key_and_shift_f10_and_delete_asks, test_action_library.py::test_i_on_a_panel_row_opens_the_window_on_that_row].

page: 16
section: 11
- S2 group B LIBWAYS (`s2/b-libways`, round 2, the Fits tests; live, they skip naming LIBWIN until `qml/WindowActionLibrary.qml` is on the branch): S152 (Fits narrows the list to the flows that start from that kind of control) [test: test_action_library.py::test_find_show_level_and_fits_narrow_the_list]; S155 (Show and Level kept, Find empty at open; Fits starts as the Binding Flow Editor's shown control, else any control, and is not kept; each test waits for a shown row before it checks a row is gone) [test: test_action_library.py::test_show_and_level_are_kept_and_find_is_not, test_action_library.py::test_fits_starts_as_the_editors_shown_control_and_is_not_kept].

page: 13
section: 2
- S2 group B LIBWAYS (branch `s2/b-libways`; Spec: 13 S162): `tools.actionLibrary` is a main-window menu command and an open id with no arguments; it opens while the profile runs (`qml/main_commands.js`, `qml/MainWindows.qml`).

page: 01
section: 11
- S2 group B LIBWAYS (`s2/b-libways`): S258, S65 [test: test_action_library_ids.py::test_tools_mapping_lists_the_action_library_right_after_the_flow_editor, test_open_ids.py::test_the_flow_editor_opens_by_its_tools_id_not_the_pane_id, test_flow_editor_ways_in.py::test_tools_mapping_lists_the_flow_editor_after_the_mapping_editor, test_help_show_links.py::test_the_flow_editor_ways_in_can_be_shown_by_help]

page: 16
section: 10
- S2 group B LIBWAYS gap (2026-12-24, CHECK-LIBWAYS): the Help chapter `qml/help/action_library.js` is words-table row B29, which is UNSURE; it needs the user's yes before the B1 merge. The Fits words in it follow 16 S152 ("any control", "a button", "an axis", "a hat"), but row B4 is still UNSURE too.

page: 16
section: 2
- S2 group B LIBWAYS (TMP-1250): the skip-until-the-file-exists code of `test/unit/test_action_library_ids.py` and `test/behaviour/test_action_library.py` is temporary and goes at the B1 merge (`claude/plans/rust-port-temporary-code.md`).
