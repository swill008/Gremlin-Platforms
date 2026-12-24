page: 16
section: 10
- **S2RV-N1** (open, 2026-12-24; review s2 nit 1; S184; the lead's call): `<stick>` is written whenever the cut found one (`gflow.rs` write, `cut.rs`), also when no box tests that stick; `normalized` could keep it only when a box names it, as rule 6 does for OSC rows.

page: 16
section: 10
- **S2RV-N2** (open, 2026-12-24; review s2 nit 2; S170): a `.gflow` put in the folder by hand is never normalized (`store.rs` `scan`; Duplicate, Export and Rename write it back as read), so linked program paths, the sender's user folder and upper-case UUID ids stay, and How it flows (`how_it_flows.rs:83-86`) finds boxes by raw id.

page: 16
section: 10
- **S2RV-N3** (open, 2026-12-24; review s2 nit 3; S165 format): a rewrite of a folder file (Rename, Edit Description, Replace) drops what the reader skips: a hand-put file's `<texts>` and any part a newer format-1 program adds (`gflow.rs` `write_gflow`); by design today, worth a line in the format doc.

page: 16
section: 10
- **S2RV-N4** (open, 2026-12-24; review s2 nit 4; 10 S84): Move... between Action Library folders that differ only in capitals (`store/move_with.rs:32`, `PathBuf ==`) copies onto the same folder on Windows, so every file gets " (2)" and the originals go (no item lost, names unchanged); compare without case.

page: 16
section: 10
- **S2RV-N8** (open, 2026-12-24; review s2 nit 8; B, S2-2): the panel's Use row on a flow (`menu.rs:115-121`) runs Stage 1's `flowEditor.flow.insert`, which answers "No Plain action is named <name>." until D2 lands; on purpose (contract B), worth a line in the S2-2 batch notes.

page: 16
section: 11
- S2 review fixes, store part (`s2/fix-store`; findings/s2-fix-rv.md): S176, S173, S184, 13 S179 (Duplicate and Export read the file; gone: "That's no longer in the Action Library.") [test: rs:core::action_library::tests::store::duplicate_and_export_of_a_file_deleted_by_hand_say_its_no_longer_there, rs:core::action_library::tests::store::duplicate_and_export_read_the_file_as_it_is_now, rs:core::action_library::tests::store::duplicate_and_export_of_a_file_no_longer_readable_say_its_no_longer_there]; S178, S184 (a stick id that isn't a device id is one check rule; Save refuses it) [test: rs:core::action_library::tests::store::a_flow_whose_stick_isnt_a_device_id_is_refused_before_anything_is_written, rs:core::action_library::tests::gflow::a_stick_id_that_isnt_a_device_id_is_one_rule_for_reader_and_writer]; S176 (a bad OSC target port: Damaged, kept) [test: rs:core::action_library::tests::gflow::a_bad_osc_target_port_makes_the_file_damaged, rs:core::action_library::tests::store::a_folder_file_with_a_bad_osc_target_port_is_kept_and_listed_as_damaged]; S191 (the one "is a stick" rule, `flow::is_stick`) [test: rs:core::action_library::tests::flow::only_a_device_that_isnt_built_in_or_vjoy_is_a_stick]; S184, S197 (the OSC input rows a box names) [test: rs:core::action_library::tests::flow::normalized_keeps_only_the_osc_input_rows_a_box_names_once_each, rs:core::action_library::tests::gflow::osc_input_rows_round_trip_in_folder_files_and_exports, rs:core::action_library::tests::gflow::an_osc_input_row_that_cant_be_read_makes_the_file_damaged].

page: 16
section: 10
- **S2RV-N9** (noted, 2026-12-24; review s2 nit 9; S180): C-CUT's "reply" mutation was never re-run (findings/s2-c-cut.md); the rule is now A's `osc_targets_named`, covered by `normalized_keeps_only_the_osc_targets_a_box_names_once_each`, so nothing is untested; only the report's gap.

page: 16
section: 11
- S2 review fixes, cut part (`s2/fix-cut`; findings/s2-fix-rv.md): S180, S191 (open end 1's stick through the one rule `flow::is_stick`; a vJoy is no stick) [test: rs:core::action_library::cut::tests::a_vjoy_control_is_no_stick]; S180, S191 (end 1 from an unselected box: the one stick that reaches it, else none) [test: rs:core::action_library::cut::tests::open_end_one_from_an_unselected_box_takes_the_one_stick_that_reaches_it]; S180, S184 (the cut brings each named OSC input's row) [test: rs:core::action_library::cut::tests::the_cut_brings_the_row_of_each_osc_input_its_boxes_name].

page: 16
section: 10
- **S2RV-N7A** (open, 2026-12-24; review s2 nit 7 a; D-EDIT; S198): `make_modes_for_insert` records the modes it makes only inside a capture (`profile_model/flow_insert.rs`); nothing stops a caller running it outside the insert's step, and then Undo leaves the modes. A debug assert or one combined entry point would hold it.

page: 16
section: 10
- **S2RV-N7B** (open, 2026-12-24; review s2 nit 7 b; D-EDIT, main sent it there; S195): the plan offers an in-use vJoy its own number in `choices`, and `qml/LibraryBefore.qml:130,165` appends `name` again and labels it "(not on this PC)", so both entries read "vJoy 1 (not on this PC)"; its line "<name> isn't on this PC, and N actions send to it." is wrong for a here-and-in-use vJoy too. QML, not built on the box.

page: 16
section: 10
- **S2RV-N7C** (open, 2026-12-24; review s2 nit 7 c; D-EDIT; 09 S200): created OSC targets keep the source profile's target id (`plan_lines::plan_osc_targets`, as the Device Pack does; contract D said "a new id"); D-EDIT must not remap them.

page: 16
section: 11
- S2 review fixes, insert part (`s2/fix-d`; findings/s2-fix-rv.md): S191, S194 (a drop on a Keyboard, Logical Device, OSC or vJoy control leaves the stick ids alone; `ProfileModel::drop_stick` over `flow::is_stick`) [test: rs:core::profile_model::tests_flow_insert::a_drop_on_a_keyboard_logical_device_osc_or_vjoy_control_leaves_the_stick_ids_alone, rs:core::flow_insert::tests::plan::on_a_keyboard_logical_device_osc_or_vjoy_control_the_flows_own_stick_stays_listed]; S196, S197, 04 S40 (tested modes match case-blind; an insert never makes a mode the profile has in other capitals) [test: rs:core::flow_insert::tests::plan::a_tested_mode_that_differs_only_in_capitals_is_the_profiles_own, rs:core::profile_model::tests_flow_insert::an_insert_never_makes_a_mode_that_differs_only_in_capitals]; S197, 09 S200 (a missing OSC input comes with the flow file's row) [test: rs:core::flow_insert::tests::plan::a_missing_osc_input_comes_with_the_flow_files_row].
