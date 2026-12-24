page: 13
section: 2
- `flowEditor.box.add {x, y}` at a point the chart can't place (2026-12-24, SAVE-2, `pf8/boxadd`; Spec: S174, the lead's call): `ui/src/flow_editor_window/edits.rs` `FlowEditor::target` (shared by `add_box` and `insert_item`) refuses a given point (`x` or `y` 0 or more) that `chart::band_at` doesn't place, or that has a coordinate below 0, with `NOT_ON_A_ROW` "That point isn't on a binding's row." and changes nothing; before, it fell through to the shown control and the box was connected after its first binding (ran: true). No point (`x` and `y` both below 0, what `flow_actions.js` `_place` sends for none) still lays the box out.

page: 13
section: 10
- **PF8-BOXADD-1** (open, 2026-12-24; SAVE-2; S174, S125; for the lead): verified with a probe over the editor tests' profile (`flow_editor_window::tests`): with a lane drawn, `chart::band_at` places every point with `x` and `y` 0 or more (a binding's band, else the lane's rest rows with nothing connected, the nearest lane above the first or below the last), so such a point never fell through; the fall-through was a point with a coordinate below 0 (off the chart) or a chart with no lane. A point in a lane's rest rows (no binding's band) is still placed there, not refused, since 16 S202 and the canvas menu's Insert on empty chart put the box there; and a given point with both coordinates below 0 still reads as no point (laid out), because `_place` sends -1 for none. S174's words don't yet say a point the chart can't place is refused.

page: 13
section: 11
- SAVE-2 (2026-12-24, S174): `rs:ui::flow_editor_window::tests::a_box_added_at_a_point_the_chart_cant_place_is_refused` (red on b17566b56: (-40, 100) in the view of Button 1 made a box connected after its binding, `{"box": ...}`); it also pins a point on Button 1's band (placed there, nothing connected) and no point (connected after the first binding).
