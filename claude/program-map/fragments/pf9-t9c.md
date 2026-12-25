page: 16
section: 10
- **FRAMES-DRAW-AREA** (closed 2026-12-24 on pf9/t9c, FINALC-A; 16 S341 with S338): with no bands the world (`flowCanvasWorld`) ends at the lowest item (`stackHeight`, the chart's bounds with no margin), so Insert › Frame's drawing (`FlowFrames.qml` `flowFrameDraw`, which filled the world) missed a press below it: the chart's own mouse area made a selection band instead and the drawing stayed armed. `FlowCanvas.qml` `clickWidth` and `clickHeight` (the whole view, and as far as the chart scrolls) are now the one measure that the chart's mouse area, its background and the drawing (`FlowFrames.areaWidth`, `areaHeight`) cover. Pinned by `tst_flow_frames.qml::test_insert_frame_draws_below_the_lowest_item`.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_frames.qml` gains `test_insert_frame_draws_below_the_lowest_item` (branch pf9/t9c, FINALC-A; 16 S338, S341): Insert › Frame's drag started below the lowest item draws the frame (one `frame.add` at the press, the label typed in place), not a selection band.

page: 16
section: 10
- **FRAMES-INNER-DRAG** (closed 2026-12-24 on pf9/t9c, FINALC-A; 16 S342, S345): a frame fully inside the dragged one was carried by `move_frame` but was not in the chart's `inside` and was not drawn moved during the drag, so it jumped when the mouse was let go. `flow_editor_window/frames.rs` `chart_frames` now lists the frames a drag carries (`carried_frames` over `Frame::holds_frame`, the one rule `move_frame` reads too), and `qml/flow_frames.js` `shownRect(drag, frames, f, min)` draws a carried frame moved through `movedPlace`. Pinned by `tests_frames::an_inner_frame_is_listed_inside_and_carried` and `tst_flow_frames.qml::test_a_drag_draws_an_inner_frame_moved`.

page: 16
section: 11
- `native/crates/ui/src/flow_editor_window/tests_frames.rs` gains `an_inner_frame_is_listed_inside_and_carried` (7 tests now; branch pf9/t9c, FINALC-A; 16 S342, S345): a frame fully inside another is in the outer frame's `inside`, the outer one is not in the inner's, and the outer frame's move carries the inner one. `test/qml/gremlin_style/tst_flow_frames.qml` gains `test_a_drag_draws_an_inner_frame_moved` (12 cases now; `nestedChart()`): the inner frame is drawn moved with the outer one during the drag, with the box inside it; `test/qml/test_qml_pieces.py` holds the file to 12 cases.
