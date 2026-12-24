page: 16
section: 2
- WORLD-VIEW (`pf9/worldview`; Spec: 16 S338): `qml/flow_world.js` (new, about 70 lines; copied from the Device Mapping Editor's `rig_coords.js`, `RigPointerArea.qml` and `RigGrid.qml` by the user's choice, 2026-12-24, D-16-WORLD-CANVAS, and not shared: world <-> view places, the margin past the outermost item `margin()` / `span()`, the pan `panned()`, a band's rectangle `bandRect()` (the one reader of the chart's band rect)); `qml/FlowCanvas.qml` (the pan area `flowCanvasPan`: middle-drag, Space + left-drag, hand pointers; the scroll range with the margin; no lane scroll: `scrollOf`, `setLaneScroll`, `laneWindow` gone, Ctrl+wheel scrolls the canvas only), `qml/flow_cull.js` (`laneFrames` has no cap and no scroll; `visible`, `hitAt`, `crossings`, `bringIntoView` work on the one world; `windows`, `scrollToShow`, `shownBindings`, `clampScroll`, `bringRectsIntoView` deleted), `qml/FlowLane.qml` (a titled background band at its rectangle, items not clipped to it, no scroll bar), `qml/FlowShortcuts.qml` and `qml/help/binding_flow_editor.js` (pan lines; the lane-scroll lines gone).

page: 16
section: 10
- **G-WORLD-FOUND** (2026-12-24, open; S105, S338): a found control that has paths in two bands far apart can no longer show both in a view at once when they do not fit at the zoom (the bands had a scroll each; now there is one world). The canvas shows the first path from its start. Question for the user: zoom out to fit all found paths (a, recommended), or keep the view on the first path (b).

page: 16
section: 11
- Covered from 2026-12-24 (D-16-WORLD-CANVAS, S338): `tst_flow_canvas.qml` (`test_a_middle_drag_pans_with_a_closed_hand_and_selects_nothing`, `test_space_and_a_left_drag_pans_with_an_open_hand`, `test_the_scroll_range_reaches_past_the_outermost_item_by_a_margin`, `test_a_right_click_in_the_margin_opens_the_chart_menu`, `test_ctrl_wheel_scrolls_the_canvas_over_a_tall_lane`, `test_a_band_title_is_its_own_with_no_count_and_no_scroll`).
