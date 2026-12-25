page: 16
section: 10
- **FRAMES-DRAW-AREA** (closed 2026-12-24 on pf9/t9c, FINALC-A; 16 S341 with S338): with no bands the world (`flowCanvasWorld`) ends at the lowest item (`stackHeight`, the chart's bounds with no margin), so Insert › Frame's drawing (`FlowFrames.qml` `flowFrameDraw`, which filled the world) missed a press below it: the chart's own mouse area made a selection band instead and the drawing stayed armed. `FlowCanvas.qml` `clickWidth` and `clickHeight` (the whole view, and as far as the chart scrolls) are now the one measure that the chart's mouse area, its background and the drawing (`FlowFrames.areaWidth`, `areaHeight`) cover. Pinned by `tst_flow_frames.qml::test_insert_frame_draws_below_the_lowest_item`.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_frames.qml` gains `test_insert_frame_draws_below_the_lowest_item` (branch pf9/t9c, FINALC-A; 16 S338, S341): Insert › Frame's drag started below the lowest item draws the frame (one `frame.add` at the press, the label typed in place), not a selection band.
