page: 16
section: 2
- `qml/flow_world.js` `origin`, `toWorld`, `toContent`, `qml/FlowCanvas.qml` (`originX`, `originY`, `_contentToWorld`, `worldToContent`, `_toWorld`, `viewRect`, `_viewRect`, `_outside`, `_bring`, `zoomToSelection`, `_coverChanged`, `valueRect`, `_spanW`, `_spanH`, the rulers' `offset`, the world item's `x`, `y`), `qml/FlowCanvasTips.qml` (branch box/gaps, WORLD-ABOVE-ORIGIN; 16 S104, S338; D-16-WORLD-CANVAS): the content starts at the bounds' top left (`origin(bounds)`: chart_json's `bounds` hold the origin and every item, so a chart with nothing left of or above the origin starts at it as before), so an item moved or dropped left of or above the origin is inside the scroll content, with no clamp; every world <-> content place goes through the one mapping (`toContent(world, from, zoom)` = (world less the content's start) times the zoom, `toWorld` its inverse): the pointer's world point (press, drag, hover, right-click, double-click), a drop's, the view's rectangle (culling, a Shape's window), a bring-into-view, Zoom to Selection, the in-place value editor's place, the refusal tip, and the rulers (`offset` is the view's edge on the world times the zoom, so they read world places, negative ones too); the scroll range is the items' extent from that start plus the margin; when a change moves the start (a move or a drop past the old top left), the view moves with it and keeps showing the same part of the world. The zoom at the pointer needs no change (`flow_zoom.js` `around` works in content places, the start fixed in world units).

page: 16
section: 2
- `qml/flow_cull.js` `roomOf`, `foundRoom`, `visible`, `qml/FlowCanvas.qml` `_showFound` (branch box/gaps, NOBANDS-TAG-FOUND, NOBANDS-TAG-CULL; 16 S69, S103, S105; D-16-NO-BANDS): a control box (a start or a pending one) with a mode tag (chart_json's binding `tag` not "") takes `TAG_ROOM` above its body on the world (`roomOf`); `visible` makes a box whose only part in the grown view is its tag, and a found control's paths are brought into view, and zoomed out to when they don't fit, with their frames (`pathRect`, which still leaves the tag out) and each control's tag (`foundRoom`), so a path whose frame sits at the view's top is moved down until its tag shows.

page: 16
section: 3
- The world <-> content mapping of the Binding Flow Editor's canvas (`qml/flow_world.js` `origin`, `toWorld`, `toContent`): the one place the content's start (the bounds' top left) is applied; the rulers and the grid's guides read world places through it (branch box/gaps; 16 S104).

page: 16
section: 10
- **WORLD-ABOVE-ORIGIN** (closed 2026-12-24 by box/gaps; 16 S104, S338): the content is offset by the bounds' top left (`flow_world.js` `origin`), so an item moved or dropped left of or above the origin can be scrolled to, brought into view and dragged back; the zoom, the view's place when the start moves, Zoom to Fit (from the bounds' top left), the found path's bring-into-view, the rulers and the drop and drag points read the one mapping (section 2). A library row dropped on empty chart is still clamped at 0 (`flow_drag.js` `finishDrop`): NOBANDS-NEG-DROP, left for after nbcore (the Rust side).

page: 16
section: 10
- **NOBANDS-TAG-FOUND** (closed 2026-12-24 by box/gaps; 16 S69, S105): a found path whose frame was already in view at the view's top kept the view where it was, and its control's mode tag (above the frame, which leaves the tag out) was cut by the view's top edge; the bring-into-view and the zoom-out fit now count the tag (`flow_cull.js` `foundRoom`).

page: 16
section: 10
- **NOBANDS-TAG-CULL** (closed 2026-12-24 by box/gaps; 16 S69, S103): `flow_cull.js` `visible` counted a control box's body only, so a box just below the grown view had its mode tag (TAG_ROOM above it) in the view but was not made and the tag was not drawn; it now counts the tag (`roomOf`).

page: 16
section: 10
- **FRAMES-ABOVE-ORIGIN** (open, 2026-12-24, box/gaps; 16 S104, S341): `qml/FlowFrames.qml`'s Insert › Frame drawing area (`flowFrameDraw`) fills the frames layer, whose top left is the world's (0, 0), so a frame can't be started left of or above the origin, now that the content reaches there. For the frames hook (pf9/frames, the PC): the drawing area from the content's start (FlowCanvas.qml `originX`, `originY`).

page: 16
section: 10
- **GRID-ORIGIN** (open, 2026-12-24, box/gaps; 16 S104): the grid (`FlowGuides.qml`, branch pf9/t9g) is not on this branch; when it merges, its rulers and guides take world places through `flow_world.js` `toWorld` / `toContent` with FlowCanvas.qml's `originX`, `originY` (as `FlowRulers`' `offset` here), not `contentX / zoom`.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_canvas_view.qml` (branch box/gaps; 16 S69, S103, S104, S105, S338): new `test_an_item_left_of_and_above_the_origin_is_in_the_scroll_content` (the view's top left, a bring-into-view from the far end and the rulers reach a path at (-376, -260)), `test_a_drag_and_a_drop_left_of_the_origin_send_their_world_points` (a box move {s0_0, -346, -240} and a Setup control drop {-156, 12}), `test_the_wheel_keeps_the_point_under_the_pointer_left_of_the_origin`, `test_world_and_content_places_map_back_with_the_bounds_top_left`, `test_a_found_path_at_the_top_keeps_its_mode_tag_in_view`, `test_a_box_whose_only_part_in_view_is_its_tag_is_made`, `test_the_view_stays_on_the_world_when_the_content_grows_left` (at 200%, a chart whose start moves 376 left and 260 up: the scroll moves 752 and 520 and the boxes stay where they were drawn); each fails on 4107ded5a (the file 22 cases with initTestCase and cleanupTestCase: 15 passed and 7 failed there, 22 passed here).
