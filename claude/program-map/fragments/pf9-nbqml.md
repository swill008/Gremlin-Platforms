page: 16
section: 2
- `qml/FlowItems.qml` (renamed from `qml/FlowLane.qml`, which is gone; branch pf9/nbqml; 16 S69, S74, S103, S105, S338; D-16-NO-BANDS): one layer at the world's origin that draws every item of every mode at its world point: each child mode's inherited chip, the connections, the row pieces, the gates drawn once (the one `central` list; the Repeater moved here from the lane), each path's own gates, the boxes and the found paths' outlines; no band rectangle, band title or lane clip. A control box's line ("your control", "<mode>'s own") comes from its own mode's `parent` (`ownLineOf`). The EDCANVAS line above still names `FlowLane.qml`: read it as `FlowItems.qml`.

page: 16
section: 2
- `qml/FlowModeTag.qml` (new, 39 lines; branch pf9/nbqml; 16 S69, S74; D-16-NO-BANDS question 3, picture 1): the mode tag, a small pill with the mode's name above a control box's top left (`FlowBox.qml`) and above an inherited chip (`FlowInheritedChip.qml`), drawn only when chart_json's `tag` is not "" (Rust gives it with two or more modes).

page: 16
section: 2
- `qml/flow_cull.js`, `qml/flow_central.js`, `qml/flow_drag.js`, `qml/flow_world.js`, `qml/flow_hit.js`, `qml/FlowCanvas.qml`, `qml/FlowCentralGate.qml`, `qml/FlowGate.qml`, `qml/FlowBox.qml`, `qml/FlowInheritedChip.qml`, `qml/FlowCanvasMenu.qml`, `qml/FlowLive.qml`, `qml/WindowBindingFlowEditor.qml`, `qml/flow_actions.js` (branch pf9/nbqml; 16 S63, S69, S74, S99, S103, S105, S337, S338; D-16-NO-BANDS answers 13 a, 14 a): the canvas reads the no-bands chart JSON (`modes`, top-level `bindings` and `central`, `mode` indexes on bindings, boxes and gates drawn once, `tag`; the box's `nobands-json.md`): `flow_cull.js` `parse`, `nodes` (`mode` for `lane`), `modeName`, `pendingId(mode, n)`, `firstBindings` (each mode's first), `visible` (one `made` for every mode; `nothingMade`), `chipOf` (with `inherited`), `hitAt` (no frames, no lane: any empty point is the chart), `wordRects`, `pathRect` (its mode tag counted), `loopClearOf` and `TAG_H`/`TAG_GAP`/`TAG_ROOM`; `laneFrames`, `laneAt`, `toDrawn`, `crossings` deleted (one layer draws every connection); `flow_central.js` `gatesOf(central, ..)`; `flow_world.js` `bandRect` deleted; `flow_drag.js` `press(.., modes, ..)`, `candidate(.., modes)`, `pendingOf` (a picked control's binding in its own box's mode), `finishControlDrop` takes any world point (no lane refusal, no clamp at 0; the mode is the status bar's, Rust's); `FlowCanvas.qml` one `FlowItems` as the world's first child, `frames`, `crossed`, `titlePx`, `titleRow`, `_titleProbe`, `laneTitle` and `_menuHit` deleted, a rectangle too big for the view is scrolled to from one row gap (`UNDER_ROW`) above it, so a new view starts at the top left; `FlowCentralGate.qml` `laneIndex` deleted (named `flowCentralGate:<mode>:<kind>:<device>`); `FlowCanvasMenu.qml` a picked control's Insert in its binding's mode; `FlowLive.qml` and `WindowBindingFlowEditor.qml` read the top-level `bindings`; `FlowBox.qml`'s value lines draw with Qt rendering (16 S335).

page: 16
section: 3
- The mode tag's look (`qml/FlowModeTag.qml`) and the room it takes above a control box (`qml/flow_cull.js` `TAG_H`, `TAG_GAP`, `TAG_ROOM`; flow_layout's `TOP` leaves the first row that room) (branch pf9/nbqml; D-16-NO-BANDS).

page: 16
section: 10
- **NOBANDS-QML** (closed 2026-12-24 by pf9/nbqml; D-16-NO-BANDS): the canvas drew each mode's band (`FlowLane.qml`: a titled rectangle "Mode <name>", its items in it, a drop or the chart menu outside every band moved to the nearest one, a control dropped below the last band refused); now one layer of items on a blank plane, each control box with its mode tag when there are two or more modes, and a drop anywhere on empty chart sends its point.

page: 16
section: 10
- **WORLD-ABOVE-ORIGIN** (still open; note from pf9/nbqml, 2026-12-24): a control dropped from Setup near the top left now lands at its point (its middle under the pointer, no clamp at 0, contract section 1), which can be left of or above the origin, so this gap can be reached by a drop as well as by a move.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_canvas.qml` (branch pf9/nbqml; D-16-NO-BANDS): new `test_no_band_is_drawn_and_every_item_is_in_one_layer`, `test_the_mode_tag_shows_only_when_chart_json_gives_one`, `test_a_control_dropped_anywhere_on_empty_chart_is_placed_at_its_point`, `test_a_line_from_a_picked_control_adds_its_binding_in_its_own_mode` (each fails on the old code: FlowLane bands, no tag, a drop below the last band refused and a point left of the origin moved to 0, the pending mode read from `chart.lanes`); `test_a_band_title_is_its_own_with_no_count_and_no_scroll` deleted; the chart menu and Ctrl+wheel cases renamed (below every item, a tall column of items); fixtures in the no-bands shape (61 cases).

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_canvas_view.qml`, `tst_flow_central_gates.qml`, `tst_flow_chart_marks.qml`, `tst_flow_connection_value.qml`, `tst_flow_lane_words.qml`, `tst_flow_live.qml`, `tst_flow_value_editor.qml` (branch pf9/nbqml; D-16-NO-BANDS): fixtures in the no-bands shape; `test_a_new_view_and_a_zoom_from_outside_keep_the_top_left_in_view` (was "the first lane"; fails on the old code: the view started 22 units down), `test_a_control_found_in_two_modes_shows_both_paths`, `test_one_path_draws_its_own_pause_gate`, the inherited chip's cases without a lane (inside the world, not the lane's width); `test/unit/test_sharp_text.py` counts `FlowModeTag.qml` 1, `FlowBox.qml` 9 (its value lines, now Qt rendering), `FlowGate.qml` 3, `FlowLane.qml` and `FlowCanvas.qml`'s title probe gone; `test/unit/test_flow_editor_ids.py` pins `_boxPoint` (lead addendum 2: three base reds).
