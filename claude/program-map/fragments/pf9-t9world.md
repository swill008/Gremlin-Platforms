page: 16
section: 2
- `core/flow_layout.rs` `Bands::of`, `core/flow_layout/arrange.rs` `row_step`, `height_of`, `cells_of`, `box_rect`, `Taken::of` (branch pf9/t9world, the merge of pf9/world into trial 9; 16 S99, S324; D-16-WORLD-CANVAS): the world plane with Stage 2's box heights: `Bands::of` takes the heights, a band's rows step by its tallest box plus the gap (a cell is one row step tall), a placed box or control box covers its own height on the world plane (a gate and a free control box `BOX.h`); `Laid::saved_place` of a box is its drawn point less the paused Pause-column shift (`shift_x`, 16 S75); the cells grid (`take`, `free`, `first_free`, `Cover`, `gate_cover`) deleted.

page: 16
section: 2
- `ui/flow_editor_window/chart.rs` (branch pf9/t9world; 16 S75, S104; D-16-WORLD-CANVAS): the chart JSON is WORLD-CORE's shape (`bounds`, band `rect`) with Stage 2's lane `central`, binding `through` and box `lines`, `values`, `h`; `bounds` take the gates drawn once and the Pause gates; no item carries an `origin` (13 S125, answer 3a): a box drawn one column right while paused has that drawn point as its `place` (`BoxParts::shift` deleted), and `edits.rs` `move_box` takes the drawn point (`moved_from`: a gate's less its control box's), `Laid::saved_place` taking the paused column off; `saved_now` is the tests' only (`cfg(test)`); `chart::lay_out` and `chart::build` are the tests' only (`cfg(test)`); `ui/binding_pages/control_layout/hover.rs` `PictureSource` lays out in its bands made once with no heights (a picture shows no value lines).

page: 16
section: 2
- `ui/action_library_window/how_it_flows.rs` `FIRST_BOX_Y` (branch pf9/t9world; 16 S163; D-16-WORLD-CANVAS): a saved place is a world point, so How it flows puts the saved shape's top on its one lane's first row (`LANE_HEAD`), beside its open ends.

page: 16
section: 2
- `qml/flow_cull.js` (`parse`, `boundsRight`, `boundsBottom`, `laneFrames`, `nodes`, `chipOf`, `chartRight`), `qml/flow_drag.js` (`finishMove`), `qml/FlowCanvas.qml` (`stackHeight`, `zoomFit`, `_widthAt`, `_spanW`), `qml/flow_world.js` (`bandRect`), `qml/FlowLane.qml` (branch pf9/t9world, WORLD-VIEW-QML; 16 S96, S104, S338; D-16-WORLD-CANVAS): the canvas reads the world JSON: the world's extent, Zoom to Fit and the scroll range from `bounds`, each band's frame and rectangle from its `rect`, a move sends a box's or an inherited chip's drawn point as it is, a gate's less its control box's (its `origin`), and a box drawn one column right while paused its drawn point too (Rust takes the column off; `nodes` passes no `origin`); `Cull.stackHeight` deleted (the bounds' bottom), `bandRect`'s lane-top fallback deleted.

page: 16
section: 10
- **WORLD-VIEW-QML** (closed 2026-12-24 by pf9/t9world, the merge of pf9/world into trial 9; D-16-WORLD-CANVAS): the QML canvas reads `bounds`, band `rect` and world points (see section 2); the Qt Quick tests feed the new shape.

page: 16
section: 10
- **WORLD-ABOVE-ORIGIN** (open, 2026-12-24, pf9/t9world; 16 S338): an item moved left of or above the world's origin (a negative place: `bounds` `x` or `y` below 0) is outside the canvas's scrollable content, which starts at the origin (`qml/FlowCanvas.qml` maps a content place to the world place times the zoom); it can't be scrolled to or dragged back. Nothing clamps a move to the origin. To fix with the world view: offset the content by the bounds' top left.

page: 16
section: 10
- **TIDY-HEIGHTS** (closed 2026-12-24 by pf9/t9world, the world merge's check; 16 S100, S324): the editor's Tidy (`edits.rs` `tidy`) laid out with every box `BOX.h` high (no heights), while the chart's bands use each box's height. With world points that put a later binding's or mode's items above their band's rows (32 higher per Send OSC row above, onto the band's title or into the band above), and drops and the chart menu there hit the wrong lane; on the base it only spaced a band's rows by `ROW`. Tidy now lays out with the heights the chart's layout took (`Chart::heights`, from `lines_of_boxes`).

page: 16
section: 2
- `ui/flow_editor_window/chart.rs` `Chart::heights`, `ui/flow_editor_window/edits.rs` `tidy` (branch pf9/t9world, the world merge's check; 16 S100, S324): the chart keeps the box and control box heights its layout took, and Tidy Everything and Tidy Selection lay out with them, so Tidy's rows are the bands' rows.

page: 16
section: 11
- `native/crates/ui/src/flow_editor_window/tests_box_lines.rs` `tidy_everything_lays_out_with_the_drawn_heights` (branch pf9/t9world; 16 S100, S324): with three Send OSC bindings (88 high) in Default, Tidy Everything puts every item back where the chart first drew it and each box inside its band's `rect`; fails on the old code (Tidy laid out with no heights, so the bindings below a Send OSC box went 32 higher).

page: 16
section: 10
- **PAUSED-ORIGIN** (closed 2026-12-24 by pf9/t9world, the world merge's check; 13 S125, 16 S75): the merge kept an `origin {x: COLUMN, y: 0}` on a box drawn one column right while paused and the canvas sent its drawn point less it, against the user's answer 3a (2026-12-24 ~15:33, `claude/plans/2026-12-24-questions-1525-world-core.md` item 3: "every place in the chart's data is a world point, and a move sends the drawn point (a gate's, less its control box's)") and D-16-WORLD-CANVAS's Details (no `origin`); 13 S125's origin question was answered, not open. Now no box carries an `origin`, the canvas sends the drawn point and `move_box` saves the place it stands for (one column left while paused).

page: 13
section: 10
- **S125-WORLD-WORDING** (open, 2026-12-24, pf9/t9world; S125 done, S171 left; 13 S125, S171): the code follows the user's answer 3a (a move sends the drawn point, a gate's less its control box's; no `origin`: `ui/flow_editor_window/edits.rs` `move_box` takes the drawn point of a drawn item). S125 done: 13 S125 carries 3a's words since pf9/world2 (merged into trial 9 by ad1bf7acf, whose message's "3a (13 S125/S171 wording)" is right for S125 only). S171 left: 13 S171 still says `flowEditor.box.move` takes "the box's saved place as data", S125's own "(`bindings.get` shows it, `flowEditor.box.move` takes it)" names the saved place too, and `qml/flow_actions.js` `box.move`'s `x` help says "as bindings.get gives its place (a saved place)". They differ from the code only for a box drawn one column right while paused (16 S75): a `flowEditor.box.move` of its saved place moves it one column left. 3a's answer names only S125, so 13 S171 (and that S125 clause) take 3a's wording through change control (the lead), and the `box.move` help follows the reworded statement.

page: 16
section: 11
- `native/crates/core/src/flow_layout/tests.rs` (branch pf9/t9world; 16 S96, S100, S324): `saved_places_and_tidy_keep_their_rule` reads world points (the saved place beside a taller box is the drawn point; Tidy's row gap measured from the box above); `native/crates/ui/src/action_library_window/tests/how_it_flows.rs` `saved_places_keep_their_shape_and_others_are_laid_out` also asserts the open end sits on its placed box's row (16 S163; fails on the merge without `FIRST_BOX_Y`).

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_canvas.qml`, `tst_flow_canvas_view.qml`, `tst_flow_central_gates.qml`, `tst_flow_chart_marks.qml`, `tst_flow_connection_value.qml`, `tst_flow_lane_words.qml` (branch pf9/t9world, WORLD-VIEW-QML; 16 S96, S104, S338; D-16-WORLD-CANVAS): the charts are fed in the world shape (`bounds`, band `rect`, no `size`, `total`, `top`, `height`, `rest_top`, `inherited_top`, no `origin`, no `laneTitle` read on the stand-in editor); `test_a_move_of_selected_boxes_is_one_call_on_release` now sends the box's drawn point ({b2, 854, 60}; it was the drawn place less the band-top origin, 40) and `test_the_inherited_chip_takes_a_click_selection_and_a_drag_moves_it` the chip's world point ({64, 452}; it was from its row's top, 12).

page: 16
section: 11
- `native/crates/core/src/flow_layout/tests_central.rs` (branch pf9/t9world; 16 S70-S72, S96, S99; D-16-WORLD-CANVAS): `paths_are_grouped_by_device` (a box's place 17 below its binding's band is drawn there, a world point), `gates_follow_the_rightmost_moved_control` (Button 2 moved 40 right on its own row), `gates_in_one_column_never_overlap` (every item at its first place, then one control moved 20 up) place items at world points; `test/qml/gremlin_style/tst_flow_canvas.qml` (the stand-in's duplicate `connectionMoveReason` removed) and `tst_flow_central_gates.qml` (visible() takes a rectangle, hitAt() has no lane-scroll argument, 16 S104 removed) run again (both failed on the base 4a437d080 too).

page: 16
section: 10
- **T9-OLD-REDS** (open, 2026-12-24, pf9/t9world; the trial 9 base 4a437d080, not the world merge): red on the base and on the merge alike: core `flow_layout::tests_central::a_gate_moved_down_stays_inside_its_lane` ("the case doesn't reach the foot") and `gates_in_one_column_never_overlap` ("the case doesn't overlap"; both cases drawn for rows 80 apart, ROW is 108); ui `flow_editor_window::lights::tests::an_axis_move_names_itself_only_2_s_after_a_press` (its profile has no `startup-mode`), `tests_central::a_binding_that_did_not_run_lights_up_to_the_gate_that_held_it` and `not_run_paused_is_on_the_pause_gate` (they read the lights' top-level `gates`; D-16-LIGHTS-PER-CONTROL puts them per control), `tests_items::a_gate_is_selected_and_moved_as_one_step_saved_with_its_binding` and `delete_on_a_selection_with_a_gate_keeps_the_gate` ("No box is named s1/mode.": the editor's test profile draws its Mode gate once for several paths, so the path's own gate isn't an item); Qt Quick `tst_flow_lane_words.qml` `test_every_live_word_fits_its_place_whatever_the_font` ("live words found: 2", not looked into) and `test_the_pause_gate_stands_in_its_own_column_and_holds_its_reason` (it feeds a lights record of the old shape, `{event, boxes, gates}`).

page: 16
section: 11
- `native/crates/ui/src/flow_editor_window/tests_central.rs` `paused_draws_a_pause_gate_and_a_move_keeps_the_saved_place` (branch pf9/t9world; 13 S125, 16 S75): while paused no box carries an `origin`, and a move of a box's drawn point (one column right) saves the place it has unpaused; fails on the merge before this fix (a paused box carried `origin {x: COLUMN}`, and a move of its drawn point saved one column right). `test/qml/gremlin_style/tst_flow_central_gates.qml`'s paused chart has no `origin` on its boxes.
