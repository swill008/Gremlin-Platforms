page: 16
section: 2
- `qml/FlowFrames.qml` `areaX`, `areaY`, `flowFrameDraw` (`x`, `y`, `_at`), `qml/FlowCanvas.qml` the frames layer's `areaX`, `areaY` (branch pf9/t9c2, the box/gaps merge onto FINALC-A's drawing area; 16 S104, S341): Insert › Frame's drawing area starts at the content's start on the world (`flow_world.js` `toWorld(0, origin, zoom)`, the bounds' top left) and covers the canvas's whole click area (`clickWidth`, `clickHeight`) from there, and a press or drag on it reads its world point from that start, so a frame can be drawn left of and above the origin.

page: 16
section: 10
- **FRAMES-ABOVE-ORIGIN** (closed 2026-12-24 on pf9/t9c2, the box/gaps merge; 16 S104, S341): Insert › Frame's drawing area (`flowFrameDraw`) started at the world's (0, 0), so a press in the content's top-left strip (left of or above the origin, which the content reaches since box/gaps) went to the chart's own mouse area and drew a selection band. It now starts at the content's start (section 2); `frame.add` takes negative places (`Frame::rect` has no clamp) and the chart's bounds grow to hold every frame (`frames.rs` `grow_bounds`). Pinned by `tst_flow_frames.qml::test_insert_frame_draws_left_of_and_above_the_origin`.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_frames.qml` gains `test_insert_frame_draws_left_of_and_above_the_origin` (11 cases now, its test_ functions; branch pf9/t9c2; 16 S104, S341): with a box at (-360, -260) and the bounds from (-400, -300), Insert › Frame's drag from the view's top left at the content's start runs one `frame.add` at the press's world point (left of and above the origin), not a selection band; it fails on pf9/t9c with box/gaps merged (12 passed, 1 failed there). `test/qml/test_qml_pieces.py` holds the file to 11 cases.
