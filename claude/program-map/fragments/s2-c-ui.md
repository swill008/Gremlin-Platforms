page: 16
section: 2
- `native/crates/ui/src/flow_editor_window/make_flow.rs` (new, 362 lines; branch s2/c-ui; Spec: 16 S177-S183, S205; 13 S178): Save as Flow's rules, an `impl FlowEditor` block: `save_flow_reason` ("Select boxes first."), `save_flow_form` (the box's name, level, Saved to line and note), `save_flow` (the cut, then `ActionLibrary::save_to_mine`; `{saved}` (with a `warning` when OSC's file was unreadable and a Send OSC box is in the flow), `{asked}` or `{refused}`), the note's words (S181; one more line when OSC's file was unreadable, spec line pending (lead call)), the first box's name, open end 1's stick, and the Import and Export rules that call `action_library_files` (Import answers `{error, code: bad_args}` for text that is not a list of paths: spec line pending (lead call)).

page: 16
section: 2
- `native/crates/ui/src/flow_editor_window/make_flow/tests.rs` (new, 610 lines; branch s2/c-ui): 15 tests of Save as Flow over a fake program side with a store in a temporary folder.

page: 16
section: 2
- `native/crates/ui/src/flow_editor_model/make_flow.rs` (new, 48 lines; branch s2/c-ui): the bodies of the five Save as Flow, Import Flow and Export Flow invokables of `FlowEditor` (the bridge keeps the declarations).

page: 16
section: 2
- `native/crates/ui/src/action_library_files.rs` and `action_library_files/tests.rs` (new, 75 and 147 lines; branch s2/c-ui; Spec: 16 S184-S187; 13 S178, S179): `import_json`, `export_json` and `export_file_name`, the one answer shape of the editor's and the Library window's Import and Export (the store does the reading, writing and every refusal sentence).

page: 16
section: 2
- `qml/FlowSaveAsFlow.qml`, `qml/FlowMakeFlows.qml`, `qml/FlowFileBoxes.qml`, `qml/GflowDrop.qml`, `qml/flow_make_actions.js` (new, 239, 143, 123, 32 and 90 lines; branch s2/c-ui; Spec: 16 S177-S187, S205; 13 S178): the Save as Flow box (a `message` popup: `message.save`, `message.cancel`), the editor's part of making flows with the name question (Replace, Keep Both, Cancel back to the box), the Open and Save boxes of flow files and the one import message (shared with the Library window), the `.gflow` drop (shared), and the ids `flowEditor.flow.save`, `.import` and `.export`.

page: 16
section: 2
- `native/crates/ui/src/backends/flow_editor.rs` (changed; branch s2/c-ui): `FlowEditorEnv::action_library()` (default None) and `osc_targets()` (default `Some(empty)`; `None` means OSC's file could not be read); `native/crates/app/src/flow_editor_host/env.rs` (changed): `ProgramFlowEnv` holds the store and OSC's file, and `osc_target_rows` turns OSC's rows into the flow's targets (id, name, network address, port; a port outside 1 to 65535 takes OSC's default, 8000).

page: 1
section: 2
- `qml/FilePicker.qml` and `native/crates/ui/src/folder_memory.rs` (changed; branch s2/c-ui; Spec: 01 S143; 16 S184, S185): FilePicker's fourth mode `openMany` (several files, `pickedMany(urls)`) and an 11th remembered folder, `flow`, shared by Import Flow and Export Flow in both windows.

page: 16
section: 3
- **Save as Flow's answers** (`ui/flow_editor_window/make_flow.rs`): `save_flow_form()` is `{name, reason, level, saved_to, note: [lines]}`; `save_flow(name, description, level, clash)` answers `{saved: <key text>, name}` (plus `warning` when OSC's file was unreadable and a Send OSC box is in the flow), `{asked: "A flow called <name> is already in Mine."}` or `{refused: <sentence>}` (`level` simple or advanced; `clash` ask, replace or keepBoth). Import answers `{added: [{key, name}], refused: [sentence], message}`, or `{error, code: bad_args}` for text that is not a list of paths, and Export `{path}` or `{refused}` (`ui/action_library_files.rs`).

page: 16
section: 4
- `flowEditor.flow.save {name?, description?, level?}`, `flowEditor.flow.import {path?}`, `flowEditor.flow.export {item, path?}` (13 S178; `qml/flow_make_actions.js`): none is greyed while the profile runs; Save as Flow is greyed with "Select boxes first." when no box is selected; with a `name` it saves at once, else the box opens and `message.save {name?, description?, level?}` / `message.cancel` answer it; a taken name opens the question (`message.yes` Replace, `message.discard` Keep Both, `message.cancel` back to the box). Rows: File > Save as Flow..., the chart's right-click menu (a selected box, or empty chart with boxes selected).

page: 16
section: 10
- **MAKE-FLOWS-PANEL** (2026-12-24, open; S177, S178, S185, S187, S205): the panel's parts of making flows are group B's and D's lines, not on this branch: the Mine heading menu's Save as Flow... and Import Flow... rows, the `.gflow` drop (`GflowDrop { host: _win.makeFlows.files }`) and selecting the new row (`libraryPanel.selectKey`); the Library window's use of `FlowFileBoxes`; the drop of selected boxes on Mine (`FlowSelectionDrag`). Their E2E parts are added to `test_binding_flow_make_flows.py` after those merge.

page: 16
section: 10
- **MAKE-FLOWS-STICK** (2026-12-24, open; S180, S191): the flow keeps open end 1's stick only when that end comes from a control (a joystick button, axis or hat); an open end 1 that comes from a box that is not selected keeps none, so a box that tests a stick is not re-pointed on insert for such a flow. MERGE-ONLY for the lead (C-UI-2): the box's `s2-fix-cut` bundle (head 094b530a0) needs commits this repo lacks (be5af35b1), so it could not be fetched here. At the merge, core's one rule replaces `stick_of` in `ui/src/flow_editor_window/make_flow.rs`: the cut's `first_end_stick`, through `flow::is_stick`, which follows an unselected box back to the one stick that reaches it (the user's answer 3 a). Then: (1) `stick_of` is deleted and `made.stick` takes the cut's value; (2) in `make_flow/tests.rs`, `the_flow_keeps_open_end_ones_stick`'s assertion `by("From a box").stick == None` (about line 551) becomes `Some(STICK)`, because `k1` is reached through the unselected `t1` from the joystick button `s1`, and the test's doc comment ("a flow with no open end from a control keeps none") is reworded to match; (3) this gap then closes.

page: 16
section: 10
- **MAKE-FLOWS-OSC-REPLY** (2026-12-24, open; S180; spec line pending (lead call)): `make_cut` warns that OSC's file was unreadable whenever the flow holds a `send-osc` box, so a flow whose only Send OSC box answers the sender (target `reply`) is warned wrongly: nothing is lost. MERGE-ONLY for the lead (C-UI-3): core makes `flow::osc_targets_named` public (or `SavedFlow` gets a method that gives it) and `make_cut`'s `osc_unread` becomes `osc_read.is_none() && !osc_targets_named(&cut.flow.boxes).is_empty()`. The test goes with it, in `make_flow/tests.rs`: add `<action id="osc2" type="send-osc">` with a `target` property of `reply` to the fixture's library, make OSC's file unreadable, select `osc2`, and assert that the form's note has no `OSC_UNREAD` line and the save has no `warning` (it fails on today's type-only check, so it is not written here).

page: 16
section: 10
- **MAKE-FLOWS-LIBRARY-HOST** (2026-12-24, open; S178, S184, S185): `flow_editor_host::install` gets the Action Library's store as an argument, and the program's start passes `None` until the lead's merge puts the store of the Library there (TMP-1252).

page: 16
section: 11
- S2 group C-UI (`s2/c-ui`: 15 ui tests in `make_flow/tests.rs`, 3 in `action_library_files/tests.rs`, 1 app test, 9 source pins in `test/unit/test_flow_make_flows_qml.py`, 5 QML piece cases in `tst_flow_save_as_flow.qml`, 8 real-path tests in `test/behaviour/test_binding_flow_make_flows.py` that run at the stage 2 batch build; each fails on the base because the code, the ids or the files do not exist): S177 [test: rs:ui::flow_editor_window::make_flow::tests::save_as_flow_is_greyed_until_boxes_are_selected, rs:ui::flow_editor_window::make_flow::tests::saving_works_while_the_profile_is_running, rs:ui::flow_editor_window::make_flow::tests::a_blank_name_and_no_boxes_are_refused, py:test_flow_make_flows_qml.py::test_the_menu_and_chart_rows_run_flow_save]; S178 [test: rs:ui::flow_editor_window::make_flow::tests::the_box_starts_with_the_first_box_name_and_advanced, rs:ui::flow_editor_window::make_flow::tests::saving_adds_one_flow_to_mine_and_changes_nothing_in_the_profile, py:test_flow_make_flows_qml.py::test_the_box_keeps_name_to_40_and_advanced_at_first, py:test_flow_make_flows_qml.py::test_the_box_declares_message_save_and_cancel_while_open]; S179 [test: rs:ui::flow_editor_window::make_flow::tests::saving_adds_one_flow_to_mine_and_changes_nothing_in_the_profile]; S180 [test: rs:ui::flow_editor_window::make_flow::tests::a_send_osc_box_keeps_its_targets_address_and_port, rs:ui::flow_editor_window::make_flow::tests::the_flow_keeps_open_end_ones_stick, rs:app::flow_editor_host::env::tests::osc_rows_become_flow_targets_with_address_and_port]; S181 [test: rs:ui::flow_editor_window::make_flow::tests::an_unreadable_osc_file_is_named_when_a_send_osc_box_is_saved, rs:ui::flow_editor_window::make_flow::tests::the_note_names_the_open_ends_and_the_connections_not_kept, rs:ui::flow_editor_window::make_flow::tests::a_flow_with_no_open_end_says_so, rs:ui::flow_editor_window::make_flow::tests::a_control_with_no_claim_gate_is_named_by_its_mode_gate]; S182 [test: rs:ui::flow_editor_window::make_flow::tests::a_run_command_path_is_kept_unlinked]; S183 [test: rs:ui::flow_editor_window::make_flow::tests::a_name_mine_holds_asks_then_keep_both_saves_name_2, py:test_flow_make_flows_qml.py::test_the_name_question_is_the_shared_one_and_cancel_returns_to_the_box]; S184 [test: rs:ui::action_library_files::tests::export_writes_the_item_and_suggests_its_name_dot_gflow, rs:ui::flow_editor_window::make_flow::tests::export_then_import_goes_through_the_editor, py:test_flow_make_flows_qml.py::test_both_file_boxes_use_the_flow_folder_memory]; S185 [test: rs:ui::flow_editor_window::make_flow::tests::import_with_malformed_paths_is_bad_args, rs:ui::action_library_files::tests::import_answers_added_and_one_message_for_the_refused, rs:ui::flow_editor_window::make_flow::tests::export_then_import_goes_through_the_editor]; S186 [test: rs:ui::action_library_files::tests::import_answers_added_and_one_message_for_the_refused, rs:ui::action_library_files::tests::nothing_refused_is_an_empty_message_and_a_taken_name_gets_2]; S187 [test: py:test_flow_make_flows_qml.py::test_the_drop_hands_every_url_to_import_files_with_no_check_of_its_own].
