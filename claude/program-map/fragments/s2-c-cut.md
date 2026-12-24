page: 16
section: 2
- `native/crates/core/src/action_library/cut.rs` (new, 274 lines; branch s2/c-cut; Spec: 16 S177, S179, S180, S181): the cut of the editor's selected boxes into a `SavedFlow`: `CutInput`, `Cut`, `CutEnd`, `Outside`, `NoBoxes` and `cut()`; pure, takes `&Profile` and the OSC target list and writes nothing.

page: 16
section: 2
- `native/crates/core/src/action_library/cut/tests.rs` (new, 467 lines; branch s2/c-cut): the cut's 11 tests, each built from profile text shaped like the editor's test profile.

page: 16
section: 11
- S2 group C-CUT (`s2/c-cut`, 11 core tests in `native/crates/core/src/action_library/cut/tests.rs`, plain `cargo test -p gremlin_core`; each fails on the `s2/a-store` head because `action_library::cut` does not exist there, a compile error): S177 [test: rs:core::action_library::cut::tests::control_boxes_are_never_part_of_a_flow, rs:core::action_library::cut::tests::only_control_boxes_selected_is_select_boxes_first]; S179 [test: rs:core::action_library::cut::tests::the_cut_leaves_the_profile_as_it_was]; S180 [test: rs:core::action_library::cut::tests::the_flow_holds_the_selected_boxes_and_the_connections_between_them, rs:core::action_library::cut::tests::each_connection_from_outside_is_one_open_end, rs:core::action_library::cut::tests::open_ends_are_numbered_left_to_right_then_top_down_by_drawn_place, rs:core::action_library::cut::tests::a_moved_box_keeps_its_drawn_place_and_an_unmoved_one_none, rs:core::action_library::cut::tests::no_lane_and_no_non_setting_child_is_copied, rs:core::action_library::cut::tests::a_send_osc_box_brings_its_target_row, rs:core::action_library::cut::tests::a_cut_saved_and_read_back_is_the_same_flow]; S181 (the count) [test: rs:core::action_library::cut::tests::a_connection_to_a_box_not_selected_is_dropped_and_counted].
