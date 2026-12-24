page: 13
section: 11
- `native/crates/core/src/control_safe/tests.rs` `a_calls_confirm_flag_is_written_with_its_value` (branch pf9-api): the system log's API line writes `tray.set`'s `confirm` value (13 S8, S138); fails on code where it was written as null.

page: 16
section: 11
- `native/crates/ui/src/flow_actions_qml_tests.rs` `a_run_names_every_missing_required_argument` (branch pf9-api): `action.run` names every missing required argument (`from` and `to` of Add a Connection), not only the first (13 S122); fails on code that named the first.

page: 01
section: 11
- `native/crates/app/src/tray_host/tests.rs` `the_icon_tip_is_the_one_the_program_set` (branch pf9-api): `tray.state` answers the update tip ("Your files need updating.", 01 S264, 13 S153) while the update window waits, in normal mode too; fails on code that always answered the program's name.

page: 06
section: 11
- `native/crates/core/src/wiring/path_record/tests.rs` `the_outputs_list_every_output_box_that_ran_in_walk_order` (branch pf9-api): `binding.explain` and the Path record list Map to Keyboard and Map to Mouse outputs with the vJoy and Xbox ones, in walk order (13 S147, 06 S196); fails on code that left keys out.

page: 06
section: 3
- `native/crates/core/src/wiring/path_record/record.rs` `other_output` (branch pf9-api): names the Keyboard and Mouse outputs of the Path record ("Keyboard F24", "Mouse Left"); `KeyTables::static_name` (`keys.rs`) gives a built-in key's shown name.
