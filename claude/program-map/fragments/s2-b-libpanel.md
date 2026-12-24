page: 16
section: 2
- S2 group B LIBPANEL (branch `s2/b-libpanel`): `qml/flow_library_actions.js` (new, 94 lines): the docked panel's declared ids under `flowEditor` (13 S176): `library.select` and `library.filter` (moved from `flow_actions.js`, now with `show` and `level`), `library.open {row?}`, and the item menu's `library.duplicateToMine`, `.rename`, `.describe`, `.delete` (destructive, asks first) and `.showInFolder` (B-Q6 a), each run through the panel's own Action Library element.

page: 16
section: 2
- S2 group B LIBPANEL (branch `s2/b-libpanel`): `native/crates/ui/src/flow_editor_window/library_panel/tests.rs` (new, 455 lines): the panel's rules tests over A's store in a temporary folder and the installed program side (no Qt).

page: 16
section: 2
- S2 group B LIBPANEL (branch `s2/b-libpanel`, changed files): `native/crates/ui/src/flow_editor_window/library_panel.rs` (121 -> 211 lines): `LibraryState` gains Show and Level, `library_json` is a view of `rows::groups` with the store's items plus `control_input`, `store_items`, `FlowEditor::library_value` and `library_view`; `qml/FlowLibraryPanel.qml` (278 -> 735 lines): Open Library, Show and Level, the four groups, (i), the item menu (right-click, Menu key, Shift+F10), Delete that asks, Rename on the row, the Mine heading's drop and menu (C-UI's rows go in `mineMenuRows`, its `GflowDrop` line at the end of the file), `selectKey` for Save as Flow.

page: 16
section: 2
- S2 group B LIBPANEL (branch `s2/b-libpanel`, tests): `test/behaviour/test_library_panel.py` (new, 380 lines, the real path), `test/qml/gremlin_style/tst_flow_library_panel.qml` (19 cases), `test/qml/stand_ins/Gremlin/Backend/ActionLibrary.qml` (new, a stand-in of the Action Library element for the panel's QML tests; listed in that folder's `qmldir`).

page: 16
section: 2
- S2 group B LIBPANEL (branch `s2/b-libpanel`, merge-only lines): `flow_editor_window.rs` `library_json` delegates to `library_value`; `flow_editor_model.rs` the `library_view(show, level)` invokable; `qml/flow_actions.js` loses the panel block; `qml/WindowBindingFlowEditor.qml` imports `flow_library_actions.js` and concatenates its list; `test/unit/test_flow_editor_ids.py` reads every `qml/flow_*actions.js` and counts the six stage 2 panel ids as declared; `test/qml/test_qml_pieces.py` the panel test file's minimum.

page: 16
section: 3
- S2 group B LIBPANEL (branch `s2/b-libpanel`; S154, S157, S158): the docked panel's list is a view of the Action Library window's one row builder (`action_library_window::rows::groups`) with the store's items; Find, Show, Level and Fits are the editor's own state (`LibraryState`) and are never saved.

page: 16
section: 4
- S2 group B LIBPANEL (branch `s2/b-libpanel`): the panel's invokables `FlowEditor.libraryView(show, level)` (an empty word leaves a part as it is); API ids `flowEditor.library.filter {find?, fits?, show?, level?}`, `.open {row?}`, `.duplicateToMine {row}`, `.rename {row, name?}`, `.describe {row, description?}`, `.delete {row}`, `.showInFolder {row}`; QML `FlowLibraryPanel.selectKey(key)`, `.selectRow(name)`, `.openLibrary(row)`.

page: 16
section: 10
- **S2-B-PANEL-CHANGES-LIST** (2026-12-24, closed at the S2-PC-QT-TRIAL merge: `Topic::ActionLibraryChanged` is in `flow_editor_model.rs` `TOPICS` [test: rs:ui::flow_editor_model::tests::the_panel_follows_the_action_librarys_changes]; S157, S171): before that, a change made in the Action Library window (or by a file placed in its folder) shows in the open panel only at the panel's next change (a filter, a run of its own): there is no `Topic::ActionLibraryChanged` in `core::notices` yet, so the model can't follow it. The panel asks the editor for its list again after each run it makes (`libraryView("", "")`). Adding the topic and one line in `flow_editor_model.rs` `TOPICS` closes it.

page: 16
section: 10
- **S2-B-PANEL-EDIT-DESCRIPTION** (2026-12-24, open; S172, B-Q3 a): `flowEditor.library.describe {row}` with no description opens the Library window on the row (`openLibrary`); it does not yet put the cursor in the description field, which needs a window action of the Library window that takes no text (`actionLibrary.describe {row}`) called across the two windows.

page: 16
section: 11
- S2 group B LIBPANEL (branch `s2/b-libpanel`, 6 ui tests in `native/crates/ui/src/flow_editor_window/library_panel/tests.rs`, `cargo test -p gremlin_ui --features qt_base flow_editor_window::library_panel`; each fails on `8d4e2c419`, where `LibraryState` has no `show` or `level` and `library_view` and `store_items` don't exist, so the tests don't build): S157 [test: rs:ui::flow_editor_window::library_panel::tests::the_panel_lists_the_windows_items, rs:ui::flow_editor_window::library_panel::tests::the_editors_list_follows_the_installed_store_and_fits]; S158 [test: rs:ui::flow_editor_window::library_panel::tests::show_and_level_start_all_and_any_every_time]; S155 [test: rs:ui::flow_editor_window::library_panel::tests::control_input_is_given_with_fits_off]; S154 [test: rs:ui::flow_editor_window::library_panel::tests::plain_actions_start_closed_and_the_others_open]; S167 [test: rs:ui::flow_editor_window::library_panel::tests::every_panel_row_has_fits].

page: 16
section: 11
- S2 group B LIBPANEL (branch `s2/b-libpanel`, 19 QML cases in `test/qml/gremlin_style/tst_flow_library_panel.qml`, through `test/qml/test_qml_pieces.py`; 13 fail on the old panel): S157 [test: tst_flow_library_panel.qml::test_the_four_groups_come_in_order_with_plain_actions_under_headings, tst_flow_library_panel.qml::test_open_library_is_a_button_that_runs_library_open, tst_flow_library_panel.qml::test_show_and_level_rows_run_the_filter_and_show_the_choice, tst_flow_library_panel.qml::test_edit_description_opens_no_box_here_and_the_foot_line_says_where_more_is]; S161 [test: tst_flow_library_panel.qml::test_every_flow_row_has_an_info_button_that_opens_the_library_on_it]; S171 [test: tst_flow_library_panel.qml::test_the_item_menu_is_the_programs_rows_each_running_its_declared_id, tst_flow_library_panel.qml::test_right_click_selects_and_opens_the_menu]; S201 [test: tst_flow_library_panel.qml::test_the_menu_key_and_shift_f10_open_the_selected_rows_menu, tst_flow_library_panel.qml::test_the_arrow_keys_move_the_selection_and_delete_asks_for_a_flow]; S174 [test: tst_flow_library_panel.qml::test_delete_asks_first_and_deletes_only_when_answered]; S172 [test: tst_flow_library_panel.qml::test_rename_types_over_the_row_and_a_refused_row_gives_the_programs_sentence]; S154 [test: tst_flow_library_panel.qml::test_a_closed_group_shows_only_its_heading].

page: 16
section: 11
- S2 group B LIBPANEL (branch `s2/b-libpanel`, real path, `test/behaviour/test_library_panel.py`, runs at the Stage 2 batch build): S157 [test: test_library_panel.py::test_the_panel_has_four_groups_and_the_new_rows]; S154 [test: test_library_panel.py::test_plain_actions_start_closed_and_a_select_opens_them]; S158 [test: test_library_panel.py::test_show_and_level_narrow_the_list_and_are_not_remembered]; S161 [test: test_library_panel.py::test_open_library_and_the_i_button_open_the_window_on_a_row]; S171, S172, S174 [test: test_library_panel.py::test_a_plain_action_cannot_be_changed_from_the_panel]; 13 S176 [test: test_library_panel.py::test_the_panel_ids_are_declared].

page: 16
section: 10
- **S2-B-PANEL-MERGE-NAMES** (2026-12-24, open; S171, S172, S174, S157): for the batch merge, from CHECK-LIBPANEL. (1) (this one gap also holds the earlier S2-B-PANEL-DELETE-NAME, S174: `delete` is a C++ keyword, so the panel calls `deleteRow(row)` and `deleteQuestion(row)`) The invokable names `deleteQuestion`, `deleteRow` and `menuJson` that `FlowLibraryPanel.qml` calls on its Action Library element must match LIBWIN's; the lead names them in the contract (`delete_question`, `delete_row`, `menu_json`) and LIBWIN uses them. (2) done at the S2-PC-QT-TRIAL merge: `Topic::ActionLibraryChanged` (LIBHOST, 016d3ba04) is in `TOPICS` in `flow_editor_model.rs`, which closed S2-B-PANEL-CHANGES-LIST. (3) Edit Description without a description needs LIBWIN's `actionLibrary.describe {row}` with no text, called from `describe(row)` instead of `openLibrary(key)`, which closes S2-B-PANEL-EDIT-DESCRIPTION. (4) done at the S2-BATCH merge: the panel's inline row and item menu (TMP-1253, `FlowLibraryPanel.qml`) are LIBWIN's `LibraryItemRow.qml` and `ActionLibraryItemMenu.qml`; the shared row carries D-EDIT's one system drag (`LibraryRowDrag`) from its handle (S202), and its name label reports `selected` for window.read. (5) done at the S2-BATCH merge: one stand-in, LIBWIN's (`test/qml/stand_ins/Gremlin/Backend/ActionLibrary.qml`, answers by call name, no rule); `tst_flow_library_panel.qml` gives it the panel's answers.

page: 16
section: 10
- **S2-B-PANEL-WORDS** (2026-12-24, open; for the user's word list): the panel's words that are not in the approved table: "Show:", "Level:", the (i) tooltip "More in the Action Library", and the `flowEditor.library.select` text "Select a Plain Action", which is now wrong because the id selects any row. Nits left as they are: `_editRefusal` learns whether a row may be changed by calling `rename(row, "")` (each `menu_json` row already carries its own enabled flag and reason); the Plain kinds are built two ways (`rows::offered(fits input)` in the panel, `offered(None)` plus the Fits filter in the window) and no test compares them with Fits on; commit 155e137c3 builds only together with ac07001b2 (merge them together).

page: 16
section: 11
- S2 group B LIBPANEL (branch `s2/b-libpanel`, real path, flows in the test home, LIBPANEL-2): `test_library_panel.py` writes five flow files before the program starts (Mine "Panel Rename A", "Panel Rename B", "Panel Describe" and "Panel Delete", Imported "Panel Imported"; LIBPANEL-3, one per changing test): S171, S172 [test: test_library_panel.py::test_duplicate_to_mine_copies_an_imported_flow, test_library_panel.py::test_rename_changes_a_mine_flow_and_refuses_a_name_in_use]; S172 [test: test_library_panel.py::test_describe_sets_the_description_of_a_mine_flow]; S174 [test: test_library_panel.py::test_delete_asks_first_and_then_removes_the_file]. Show in Folder of a flow is not run (it may open Explorer on the PC; `ActionLibraryEnv::show_folder` is documented as quiet in test mode, to be checked at the merge before a case is added); only its Plain refusal is. LIBPANEL-3: each changing test has its own flow file (no order dependence under --random-order), group counts are compared with the files on disk, Delete answers No with `message.cancel` before yes, and the Duplicate test checks the copy's row reports `selected` (the row label now has a `selected` property for window.read; not run until the batch build).

