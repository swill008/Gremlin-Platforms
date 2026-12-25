page: 16
section: 2
- `qml/flow_world.js` `toView`, `fromView`, `qml/FlowGuides.qml` (`originX`, `originY`, `_worldX`, `_worldY`, the paint of the guide lines, the move's lines and the ruler marks) (branch box/originfix, GRID-ORIGIN; 16 S104, S339; D-16-NO-BANDS, D-16-WORLD-CANVAS): the ruler guides read and draw world places through the one mapping, from the content's start (FlowCanvas.qml `originX`, `originY`, the bounds' top left): `toView(world, from, zoom, scroll)` is the content place less the scroll, `fromView` its inverse; a guide dragged out of a ruler is added at the world place it is let go at, a guide is picked up where it is drawn, and the lines and marks are drawn at their world places, left of and above the origin too (they read `(view + scroll) / zoom` before).

page: 16
section: 2
- The merge of pf9/t9g (the grid, de823f331) onto pf9/t9c2 (820fbc777) with box/gaps (branch box/originfix; 16 S59, S339-S341; D-16-NO-BANDS, D-16-FRAMES): `qml/FlowCanvas.qml` draws `FlowGrid` as the world's first child, then `FlowFrames`, then `FlowItems` (the grid's lane Repeater is gone with the bands); `controlDropAt(row, vx, vy, snapOff)`; the pointer's world point and Ctrl at each move both in `onPositionChanged`; core `Profile`, `ProfileModel`'s undo record (`ModelChange`, `Capture`) and the ui window keep both `frames` and `guides`; chart_json has both `frames` and `guides`. Test merge fixes (922f6a6d0): the world's first child is the grid in `tst_flow_canvas.qml` and `tst_flow_frames.qml`, whose window stand-in gets the grid's View properties; `tst_flow_grid.qml`'s chart in the no-bands shape.

page: 16
section: 3
- The world <-> view places of what is drawn over the Binding Flow Editor's view and rulers (`qml/flow_world.js` `toView`, `fromView`, with `toWorld`, `toContent` the one mapping) (branch box/originfix; 16 S104, S339).

page: 16
section: 10
- **GRID-ORIGIN** (closed 2026-12-24 by box/originfix; 16 S104, S339): `qml/FlowGuides.qml` takes world places through `flow_world.js` `toView` / `fromView` with FlowCanvas.qml's `originX`, `originY` (section 2), not `contentX / zoom`; `FlowGrid.qml` already read the view's world rectangle (`viewRect`) and needed no change.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_grid.qml` (branch box/originfix, GRID-ORIGIN; 16 S104, S339): new `test_a_guide_out_of_a_ruler_left_of_and_above_the_origin_is_at_its_world_place` ({y, -100} and {x, -250} with the bounds' top left at (-400, -300)), `test_a_guide_left_of_the_origin_is_picked_up_where_it_is_drawn` ({x, 0, -59}), `test_guides_left_of_and_above_the_origin_are_drawn_at_their_places` (the lines and both ruler marks in the accent colour at their pixels), `test_world_and_view_places_map_back_with_the_content_start`; each fails on 922f6a6d0 (the merged base with its test fixes: 14 passed, 4 failed there; 18 passed here, counts with initTestCase and cleanupTestCase). The chart fixture is in the no-bands shape (its banded `lanes` drew no control box on the no-bands canvas; merge fix 922f6a6d0).

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_frames.qml` (branch box/originfix; 16 S104, S342): new `test_a_frame_above_and_left_of_the_origin_moves_by_its_tab_box` (a frame at (-350, -250) is in view and its tab drag runs frame.move {f1, -230, -190}); it passes with no frames change on this branch and fails on 820fbc777, where the frame was outside the content. Insert › Frame's drawing area left of the origin is the PC's (c18998eb3, FRAMES-ABOVE-ORIGIN).

page: 16
section: 2
- `native/crates/core/src/profile_model/mod.rs`, `native/crates/ui/src/flow_editor_window.rs` (branch box/originfix, merge fix 8c6673032): `#[cfg(test)]` back on `mod tests_guides` and `mod tests_grid`, which the grid merge had left without it.
