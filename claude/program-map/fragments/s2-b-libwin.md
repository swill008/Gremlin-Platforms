page: 16
section: 2
- S2 group B LIBWIN (2026-12-24, branch `s2/b-libwin`; Spec: 16 S151-S175, S201, S210; 13 S179; 01 S262): `native/crates/ui/src/action_library_model.rs` (new, 339 lines): the Action Library window's Qt element `ActionLibrary` (`import Gremlin.Backend`; `remember`, `listJson`, `detailsJson`, `refusal`, `selected`, `folder`, `running`; `startFits`, `select`, `setFind`, `filter`, `toggleGroup`, `menuJson`, `reload`, `duplicate`, `rename`, `describe`, `deleteQuestion`, `deleteRow`, `showInFolder`), a thin shell over `action_library_window::LibraryWindow`; it follows `Topic::ActionLibraryChanged`, `RunStarted` and `RunStopped` through the hub and passes the first on as its own signal `libraryChanged` (the topic is not in `Topic::ALL`).

page: 16
section: 2
- S2 group B LIBWIN (branch `s2/b-libwin`): `native/crates/app/src/action_library_window_host.rs` (new, 94 lines): `install(library, config, notices, test_mode)`, the `ActionLibraryEnv` over the program's one store (`ProgramLibrary::action_library`), the settings Search keeps its filters in (`ConfigStore`, `global/internal`), the hub and File Explorer through the desktop port for Show in Folder (quiet in test mode); with `action_library_window_host/tests.rs` (new, 189 lines: the real-path tests); `app/src/main.rs` has the `mod action_library_window_host;` line and `app/src/shell/program/screens.rs` the install call beside the Binding Flow Editor's (merge-only lines).

page: 16
section: 2
- S2 group B LIBWIN (branch `s2/b-libwin`): `qml/WindowActionLibrary.qml` (new, 331 lines): the Action Library window (16 S151, S152, S155, S170), key `actionLibrary`, `ToolWindowMemory` name `action-library`; Find, Show, Level and Fits above the list, the details on the right, the folder read again on focus, Fits at open from the editor's `control_input`; `selectRow`, `renameRow`, `describeRow` for the main window and the docked panel; `qml/action_library_actions.js` (new, 134 lines): its declared actions (`select`, `filter`, `duplicateToMine`, `rename`, `describe`, `delete`, `showInFolder`; `export` and `importFlow` come with C-UI, `useInFlowEditor` with D2).

page: 16
section: 2
- S2 group B LIBWIN (branch `s2/b-libwin`): `qml/ActionLibraryList.qml` (new, 193 lines): the four folding groups and their rows, the arrows, the Menu key, Shift+F10 and Delete (16 S154, S201); `qml/LibraryItemRow.qml` (new, 218 lines): one Library row for the window and the docked panel (drag handle, the name cut with "…" and shown in full on hover, the Simple or Advanced tag, the optional (i) button; the drag starts at the handle, 16 S154, S161, S202); `qml/ActionLibraryItemMenu.qml` (new, 62 lines): the item menu from `menuJson` on the shared ContextMenu, for the window and the panel (16 S171).

page: 16
section: 2
- S2 group B LIBWIN (branch `s2/b-libwin`): `qml/ActionLibraryDetails.qml` (new, 271 lines): the details (16 S162, S164-S166, S172): the name with the one Rename box, the facts line, a Plain action's lines and box, the sections, the description of Mine and Imported edited in place, the buttons greyed with their reason, the last refusal; `qml/LibraryFlowChart.qml` (new, 234 lines): How it flows for looking only (16 S163, S165, S166; B-Q2 a), the editor's `FlowBox` and `FlowConnection` over the `chart` JSON, open ends as hollow circles with "open end" and their badges, the numbered notes.

page: 16
section: 2
- S2 group B LIBWIN (branch `s2/b-libwin`, test-only): `test/qml/gremlin_style/tst_action_library_window.qml` (new, 278 lines), `test/qml/gremlin_style/tst_library_flow_chart.qml` (new, 165 lines), the stand-in `test/qml/stand_ins/Gremlin/Backend/ActionLibrary.qml` (new, 41 lines; listed in its `qmldir`), and the runner's `WindowPlacement` stand-in answers `hasTool`, `restoreTool` and `saveTool` (`test/qml/runner/main.cpp`), so a tool window with `ToolWindowMemory` loads under Qt Quick Test.

page: 16
section: 10
- **S2-B-WINDOW-WITH-C** (2026-12-24, open; S152, S164, S185-S187; 13 S179, S180): `actionLibrary.export`, `actionLibrary.importFlow`, the **Import Flow…** button, C's `FlowFileBoxes` and `GflowDrop` in `qml/WindowActionLibrary.qml` and the element's `importFlows` / `exportFlow` / `exportName` come in LIBWIN's last commit "WITH C-UI", made on a merge of C-UI's branch (main's answer Q1 a, no temporary code).

page: 16
section: 11
- S2 group B LIBWIN (`s2/b-libwin`; app tests with `--features gremlin_app/qt`, QML tests through `test/qml/test_qml_pieces.py`; each fails on the base f8c8078d3 + LIBHOST, where the files don't exist): S170 [test: rs:app::action_library_window_host::tests::the_window_reads_the_programs_library, rs:app::action_library_window_host::tests::a_file_put_there_by_hand_shows_after_focus]; S155 [test: rs:app::action_library_window_host::tests::show_and_level_survive_a_new_window; test/qml/gremlin_style/tst_action_library_window.qml::test_the_window_is_the_action_library_with_its_key]; S171 (Show in Folder) [test: rs:app::action_library_window_host::tests::show_in_folder_goes_to_the_port_not_explorer, rs:app::action_library_window_host::tests::a_folder_is_opened_by_its_file_address]; S170, S175 (the element follows the store and the Run) [test: rs:ui::action_library_model::tests::the_window_follows_the_library_and_the_run]; S152, S153 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_find_show_level_and_fits_narrow_through_the_filter_action]; S154 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_the_groups_and_their_rows, ::test_a_long_name_is_cut_and_shown_in_full_on_hover]; S201, S174 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_the_keys_move_open_the_menu_and_ask_to_delete, ::test_delete_on_a_builtin_row_asks_nothing]; S171 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_a_right_click_selects_the_row_and_opens_its_menu]; S162, S164 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_the_details_show_the_facts_sections_chart_and_buttons]; S172 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_rename_opens_the_rename_box_on_the_name_and_saves_on_enter, ::test_a_builtin_is_refused_rename_with_the_rules_words, ::test_describe_row_puts_the_cursor_in_the_description]; S151, S161 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_select_row_selects_through_the_action]; S210 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_the_declared_ids_are_the_windows_seven_before_c]; S163, S165 [test: test/qml/gremlin_style/tst_library_flow_chart.qml::test_the_boxes_and_connections_are_the_editors_pieces, ::test_an_open_end_is_a_hollow_circle_with_its_words_and_badge, ::test_the_badges_are_explained_in_a_numbered_list, ::test_a_flow_of_mine_numbers_its_open_ends_and_has_no_list, ::test_the_chart_is_for_looking_only, ::test_a_wide_chart_is_scaled_down_to_the_width_given]; S166 [test: test/qml/gremlin_style/tst_library_flow_chart.qml::test_a_plain_action_is_only_its_box_with_its_points].

page: 01
section: 11
- S2 group B LIBWIN (`s2/b-libwin`; S262): Show and Level kept through the program's settings for a new window [test: rs:app::action_library_window_host::tests::show_and_level_survive_a_new_window].

page: 13
section: 11
- S2 group B LIBWIN (`s2/b-libwin`; S179): the window's declared ids before C-UI and D2 [test: test/qml/gremlin_style/tst_action_library_window.qml::test_the_declared_ids_are_the_windows_seven_before_c]; a refusal is `{ran: false, reason}` in the rules' words [test: test/qml/gremlin_style/tst_action_library_window.qml::test_a_builtin_is_refused_rename_with_the_rules_words].
