# OCP-T9: old-code proofs for trial 9's writers (by ocpt9, 2026-12-24)

Method (as the ocp job): the OLD commit with the NEW test file(s) on top (only the test files and their `mod` line), built with cargo-xwin on the box and run under Wine with a 120 s limit (no run came near it: every run ended in under 4 s; no HANG). The QML test ran in the VM (clone D:\src\ocpt9, old = bd0497978). Code unchanged; no commits. Sources: pc-t9.bundle (a3501818...) and pc-frames.bundle (a49a8d2a...), both sha256 checked.

How the lead's base names were read:
- WORLD-CORE: old = c32526110 (as named). 8c688a1c9's own parent is c6fbdef69, so its new tests were run on that too (column "Also on c6fbdef69"); where they differ, the second is the true pre-change result.
- WAPPLY: old = 0fb74c9a2 (its two commits 4465547e5 and 0ddff165b sit right on it); test files from e0824d13c.
- F57B: old = 88ea6c388 (F57B's code is f81c5da61, its child); test file from pf9/t9-nbbase d30865f7a.
- WORLD2: old = 8c688a1c9; test files from bd0497978.
- Test files were taken whole from the new commit. One test per writer set did not compile and was cut out of the scratch copy so the rest could run (named below).

## Results (FAILS-ON-OLD with the first failing line)

| Test | File | Writer | Old commit | Result | Note |
|---|---|---|---|---|---|
| a_box_moved_below_another_band_keeps_its_world_point_through_save_and_load | core flow_layout/tests_world.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests_world.rs:87 `left == right` (y 700 vs 660) | |
| a_new_binding_in_an_earlier_band_moves_no_placed_item | core flow_layout/tests_world.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests_world.rs:111 "s2 moved" (y 336 vs 228) | |
| tidy_puts_a_moved_item_back_in_its_own_bands_row | core flow_layout/tests_world.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests_world.rs:143 (y 278 vs 238) | |
| a_place_kept_for_an_item_the_profile_no_longer_has_covers_nothing | core flow_layout/tests_world.rs | WORLD-CORE (8c688a1c9) | c32526110 | PASSES-ON-OLD | On its own parent c6fbdef69 it FAILS: tests_world.rs:175 "s9 covered it" (y 148 vs 40). So it proves 8c688a1c9's change, but not against c32526110 (the world rewrite was not yet there). |
| a_hover_picture_draws_placed_and_unplaced_boxes_in_one_frame | core flow_layout/tests_world.rs | WORLD-CORE (8c688a1c9) | c32526110 (and c6fbdef69) | DOESN'T COMPILE: E0433 cannot find type `Bands` (tests_world.rs:205:17), E0425 cannot find `lay_out_in` (:206) | Neither `Bands` nor `lay_out_in` exists on c6fbdef69 either (grep; not built there). Accepted proof; not run. Cut out of the scratch copy to run the others. |
| tidy_everything_lays_nothing_over_a_free_control_box | core flow_layout/tests_world.rs | WORLD-CORE (8c688a1c9) | c32526110 (and c6fbdef69) | FAILS-ON-OLD: tests_world.rs:242 "Button 1 is laid over the free box at (24,0)" | Same line on c6fbdef69 (:242). |
| a_moved_box_keeps_its_place_beside_its_control_when_a_binding_above_grows (changed) | core flow_layout/tests.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests.rs:328 (y 785 vs 637) | |
| the_view_of_one_control_draws_every_mode_with_that_controls_bindings (changed) | core flow_layout/tests.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests.rs:560 "s2" (y 40 vs 148) | |
| a_hover_picture_lays_out_one_bindings_boxes_only (changed) | core flow_layout/tests.rs | WORLD-CORE (8c688a1c9) | c32526110 (and c6fbdef69) | FAILS-ON-OLD: tests.rs:400 (lane top 0 vs 188) | Same on c6fbdef69. |
| five_hundred_placed_bindings_lay_out_within_the_proposed_figure (new) | core flow_layout/tests.rs | WORLD-CORE (8c688a1c9) | c32526110 | FAILS-ON-OLD: tests.rs:761 "t7 moved" (y 40 vs 1336) | On c6fbdef69 it PASSES (its own parent): the added S103 placed-path figure guards what c6fbdef69 already did, it does not fail without 8c688a1c9. See list. |
| five_hundred_bindings_lay_out_within_the_proposed_figure (changed: helper split) | core flow_layout/tests.rs | WORLD-CORE (c6fbdef69/8c688a1c9) | c32526110 | PASSES-ON-OLD | The change only swaps the removed `bindings_total` check for the mode names and moves the body into a helper; same timing figure. Not a behaviour test of the change. |
| a_gate_and_a_chip_are_drawn_at_their_saved_places (changed) | core flow_layout/tests_items.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests_items.rs:72 (chip y 342 vs 6) | |
| tidy_puts_gates_and_chips_back_home (changed) | core flow_layout/tests_items.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests_items.rs:128 (chip y 0 vs 336) | |
| the_chart_json_has_bands_with_world_rects_and_every_item_a_world_point (new) | ui flow_editor_window/tests_items.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests_items.rs:266 `chart.get("size").is_none()` (old chart JSON still has "size") | ui builds without Qt, run on the box |
| tidy_everything_after_deleting_a_bands_first_binding_uses_its_first_row (new) | ui flow_editor_window/tests_items.rs | WORLD-CORE (8c688a1c9) | c32526110 (and c6fbdef69) | FAILS-ON-OLD: tests_items.rs:348 (y 0 vs 40 on c32526110; y 148 vs 40 on c6fbdef69) | |
| an_unmoved_inherited_chip_stays_when_a_band_above_gains_a_row (new) | ui flow_editor_window/tests_items.rs | WORLD-CORE (8c688a1c9) | c32526110 (and c6fbdef69) | FAILS-ON-OLD: tests_items.rs:372 "an item laid out once moved" | Same line on both. |
| a_band_lists_every_binding_and_its_title_has_no_count (new) | ui flow_editor_window/tests_items.rs | WORLD-CORE (8c688a1c9) | c32526110 | FAILS-ON-OLD: tests_items.rs:426 (the lane still carries "total") | On c6fbdef69 it PASSES: c6fbdef69 already dropped the count; the test pins that. See list. |
| a_drop_inside_a_band_belongs_to_that_binding (changed) | ui flow_editor_window/tests.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests.rs:827 (y 10 vs 50) | |
| moving_a_selected_box_moves_the_selection_as_one_step (changed) | ui flow_editor_window/tests.rs | WORLD-CORE (c6fbdef69) | c32526110 | FAILS-ON-OLD: tests.rs:654 (y 48 vs 8) | |
| a_device_pack_lands_its_block_on_the_first_free_row_of_its_own_band | core device_pack/tests/arrival.rs | WORLD2 (bd0497978) | 8c688a1c9 | FAILS-ON-OLD: arrival.rs:114 (Place 400,1940 vs 400,336) | compiles on old |
| a_library_configuration_lands_its_boxes_and_free_control_box_as_one_block | core device_pack/tests/arrival.rs | WORLD2 | 8c688a1c9 | FAILS-ON-OLD: arrival.rs:167 (free box 700,1900 vs 700,336) | |
| a_restore_keeps_the_points_as_they_were_saved | core device_pack/tests/arrival.rs | WORLD2 | 8c688a1c9 | PASSES-ON-OLD | Its doc says a restore and a pack's Restore Import keep every point as saved: a guard that arrival does not touch them, not a test of the new landing. |
| an_exported_file_imports_with_new_ids_and_the_same_flow (changed) | core device_pack/tests/connections.rs | WORLD2 | 8c688a1c9 | FAILS-ON-OLD: connections.rs:359 (boxes at y 60/180 vs 40/160) | |
| a_free_control_box_travels_with_its_device (changed) | core device_pack/tests/connections.rs | WORLD2 | 8c688a1c9 | FAILS-ON-OLD: connections.rs:556 | |
| an_import_gives_taken_boxes_connections_and_starts_new_ids_and_keeps_places (changed) | core device_pack/tests/flow_import.rs | WORLD2 | 8c688a1c9 | FAILS-ON-OLD: flow_import.rs:64 (Place 40,120 vs 40,40) | |
| tidy_everything_lays_out_with_the_drawn_heights | ui flow_editor_window/tests_box_lines.rs | WAPPLY (4465547e5) | 0fb74c9a2 | FAILS-ON-OLD: tests_box_lines.rs:118 "Tidy moved items off their bands' rows" | |
| paused_draws_a_pause_gate_and_a_move_keeps_the_saved_place (changed) | ui flow_editor_window/tests_central.rs | WAPPLY (0ddff165b) | 0fb74c9a2 | FAILS-ON-OLD: tests_central.rs:530 (`origin {x:200}` still on the paused box) | Two other tests in the same file also fail on 0fb74c9a2 (not WAPPLY's, not changed by it; the lead: known old reds, FINAL-A's list, fixed on pf9/t9): not_run_paused_is_on_the_pause_gate (:553) and a_binding_that_did_not_run_lights_up_to_the_gate_that_held_it (:577). Likely T9-OLD-REDS or the pause part; not checked further. |
| a_lost_release_leaves_nothing_down | actions map_to_vjoy/tests.rs | F57B (f81c5da61) | 88ea6c388 | FAILS-ON-OLD: tests.rs:1391 "held after the lost release: [tempo on press: Button 6, tempo on release: 5, 6, double-tap exclusive: 5, 6, combined: 6]" | |
| one_press_that_reaches_a_box_twice_leaves_no_hold_behind (changed) | actions map_to_vjoy/tests.rs | F57B | 88ea6c388 | FAILS-ON-OLD: tests.rs:1357 "held after the press: [tempo: Button 6]" | |
| a_reset_after_a_dropped_release_lets_go_on_its_next_release (renamed and changed; not on the lead's list) | actions map_to_vjoy/tests.rs | F57B | 88ea6c388 | PASSES-ON-OLD | Press, Pause, release, Resume, press, release, 600 ms: nothing down on the old code too. Not diagnosed why the probe-free read does not catch it. |
| a_frame_round_trips_through_save_and_load, a_new_frame_is_numbered_and_never_smaller_than_a_box, each_frame_edit_is_one_undo_step, frame_edits_work_while_the_profile_is_running, history_diff_and_the_recovery_compare_skip_a_frame_change, the_reader_keeps_only_whole_frames (6) | core profile_model/tests_frames.rs | FRAMES | bd0497978 | DOESN'T COMPILE (all 6, one test target): E0432 unresolved import `crate::flow::frames` (tests_frames.rs:12:18); then 31 errors, E0599 no method `add_frame`/`frame`/`frames`/`set_frame_rect`/`rename_frame`/`delete_frame` on ProfileModel | The frames API does not exist on the old code. Accepted proof. |
| a_carried_move_is_one_undo_step_that_moves_exactly_what_is_fully_inside, a_ctrl_move_or_a_resize_moves_the_frame_alone, deleting_a_frame_keeps_what_was_inside, tidy_never_moves_a_frame_or_a_box_because_of_one, the_chart_lists_the_frames_and_holds_them, a_frame_carries_the_same_items_in_the_view_of_one_control (6) | ui flow_editor_window/tests_frames.rs | FRAMES | bd0497978 | DOESN'T COMPILE (all 6): E0432 unresolved import `gremlin_core::flow::Frame` (tests_frames.rs:11:26); 16 errors, E0599 no `add_frame`, `move_frame`, `resize_frame`, `rename_frame`, `delete_frame`, `select_frame` on FlowEditor, E0609 no field `frames` on Selection | Accepted proof. |
| tst_flow_frames.qml: a_frame_draws_behind_the_boxes_with_its_label_tab | test/qml/gremlin_style | FRAMES | bd0497978 | FAILS-ON-OLD: tst_flow_frames.qml:187 Compared values not the same (expected `flowFrames`, got empty) | VM, Qt Quick Test runner (reused D:\src\cfix-f5\build\qml_runner exe, no cargo). On the new head 918c1ba89 the same file runs 10 passed, 0 failed. |
| ... a_selected_frame_shows_eight_handles | same | FRAMES | bd0497978 | FAILS-ON-OLD: "Cannot read property 'selected' of null" (TestCase.qml:1164) | |
| ... a_double_click_on_the_label_starts_its_rename | same | FRAMES | bd0497978 | FAILS-ON-OLD: :215 "Cannot read property 'height' of null" | |
| ... a_ctrl_drag_on_the_tab_moves_the_frame_alone | same | FRAMES | bd0497978 | FAILS-ON-OLD: :235 same | |
| ... insert_frame_draws_a_frame_with_a_drag | same | FRAMES | bd0497978 | FAILS-ON-OLD: :254 "Property 'startFrame' of ... flowCanvas is not a function" | |
| ... a_drag_draws_what_the_frame_carries_moved | same | FRAMES | bd0497978 | FAILS-ON-OLD: :279 "Cannot read property 'height' of null" | |
| ... insert_frame_is_enabled_while_the_profile_runs | same | FRAMES | bd0497978 | FAILS-ON-OLD: :314 "Cannot read property 'enabled' of null" | |
| ... delete_takes_a_selected_frame_while_the_profile_runs | same | FRAMES | bd0497978 | FAILS-ON-OLD: :332 'a frame while running' returned FALSE | |

## Counts (rows above, one per test; the 12 frames Rust tests counted singly)

FAILS-ON-OLD 35 (33 + the 2 VM tests below), PASSES-ON-OLD 4, DOESN'T COMPILE 13 (1 world test + 12 frames Rust tests), HANG 0. Total 52.
By writer: WORLD-CORE 19 (16 fail, 2 pass, 1 no compile); WORLD2 6 (5 fail, 1 pass); WAPPLY 2 (2 fail); F57B 3 (2 fail, 1 pass); FRAMES 20 (8 QML fail, 12 no compile). The two VM tests (added after the lead's go): FRAMES 1 fail, WORLD2 1 fail.

## PASSES-ON-OLD

1. core tests_world::a_place_kept_for_an_item_the_profile_no_longer_has_covers_nothing (WORLD-CORE 8c688a1c9): passes on c32526110, but FAILS on its own parent c6fbdef69 (tests_world.rs:175). Fine as a proof of 8c688a1c9; the base named in the brief is just older than the code it pins.
2. core tests::five_hundred_bindings_lay_out_within_the_proposed_figure (changed only by the removal of the `bindings_total` check and a helper split): no behaviour change tested.
3. core device_pack/tests/arrival.rs::a_restore_keeps_the_points_as_they_were_saved (WORLD2): a guard that restore keeps saved points; the old code already did.
4. actions map_to_vjoy::tests::a_reset_after_a_dropped_release_lets_go_on_its_next_release (F57B, renamed): passes on 88ea6c388, so it does not prove f81c5da61. Not on the lead's list; the two on it fail correctly. The lead: it is a guard (it releases and then checks, so it passes on both rules); F57B's proof is carried by the other two.

Also, against 8c688a1c9's real parent c6fbdef69 (not the brief's base), two more pass: core tests::five_hundred_placed_bindings_lay_out_within_the_proposed_figure and ui tests_items::a_band_lists_every_binding_and_its_title_has_no_count. Both pin what c6fbdef69 already did, so they do not prove 8c688a1c9's applied checks (they fail on c32526110 only because that is the pre-world code).

## Notes


## The two VM tests (the lead's request, run on the VM, own target D:\target-ocpt9, claim.sh vm ocpt9 before each cargo command)

| Test | File | Writer | Old commit | Result | Note |
|---|---|---|---|---|---|
| action_list_reads_the_menus_rule (the new lines "running frame" and "running insert") | ui flow_actions_qml_tests.rs (qt_base) | FRAMES | bd0497978 (the frames branch's base, parent of 3c7981285) | FAILS-ON-OLD: flow_actions_qml_tests.rs:364 `left == right`. Old code gives `running frame delete=off:The profile is running. ...` (new rule: delete=on) and `running insert box.add=off:The profile is running. frame.add=missing` (new rule: frame.add=on). The earlier lines (none, one, two, connection, running) are identical on both. | Test file from 918c1ba89 on bd0497978; `cargo test -p gremlin_ui --features qt_base --lib -- action_list_reads_the_menus_rule`, compiles, runs in its own process, 0.10 s. |
| export_and_import_carry_the_flow (changed) | app shell/data_calls/tests_connections.rs (feature qt) | WORLD2 | 8c688a1c9 (bd0497978's parent) | FAILS-ON-OLD: tests_connections.rs:472 `assertion left == right failed: 0` (left 20, right 0): the imported flow was not moved down a row onto the band's first free row. | Test file from bd0497978 on 8c688a1c9; `cargo test -p gremlin_app --features qt --bins -- export_and_import_carry_the_flow`, compiles, 0.02 s. |

- Per-test `--exact` runs were not needed: each file's tests ran together in under 4 s with no HANG; results are per test from the same run.

Work places: box worktree /var/tmp/aibox-scratch/master/ocpt9/wt/w (detached, test files copied over, nothing committed), logs in ocpt9/logs/, target ocpt9/target; VM D:\src\ocpt9, D:\target-ocpt9 (the target can be deleted), D:\tmp\ocpt9.
