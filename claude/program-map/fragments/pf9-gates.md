page: 16
section: 2
- `native/crates/core/src/flow/items.rs` (new, about 120 lines; branch pf9/gates; D-16-MOVE-ANY): the chart's items that are not boxes and their ids, the one owner: `Gate` (Mode, Claim), `GatePlaces`, `Item`, `item_of`, `gate_id` (`<start>/mode`, `<start>/claim`), `chip_id` (`inherited/<mode>`), `is_drawn_only`.

page: 16
section: 2
- `core/flow/xml.rs`, `core/profile_xml/{mod,read,write}.rs`, `core/flow_layout.rs`, `core/flow_layout/arrange.rs`, `core/profile_model/{flow_edit,undo_record,modes}.rs` (branch pf9/gates; D-16-MOVE-ANY): gate places on a start (`gate_places_of`, `set_gate_places`, `Binding::gate_places`), chip places with the modes (`lane_place_element`, `lane_place_of`, `Profile::lane_places`); the layout draws them (`Laid::drawn_place`, `saved_place_beside`, `saved_places`, `gate_home`, `CHIP_HOME`, `CHIP`, `LaneBox::inherited_place`) and Tidy puts them home; `move_boxes` takes gate and chip ids; the Undo change carries chip places (`ModelChange::lanes`); a mode rename and delete carry them.

page: 16
section: 2
- `ui/flow_editor_window.rs`, `ui/flow_editor_window/{chart,edits}.rs`, `qml/{FlowCanvas,FlowLane,FlowGate,FlowInheritedChip}.qml`, `qml/flow_{cull,hit,drag,actions}.js` (branch pf9/gates; D-16-MOVE-ANY): gates and chips are drawn items (`Chart::items`, `drawn`), selected, moved, aligned and tidied as boxes; the window keeps the places it laid items out at once (`FlowEditor::given`, `Chart::fresh`, `chart::kept_places`) and saves them with its next change; an inserted box goes just right of the box it follows (`place_after`); `flow_cull.js` `chipOf`, `flow_hit.js` `chipAt`; `leftEdge` deleted (the chip's place comes from Rust).

page: 16
section: 3
- The ids of the chart's gates and inherited chips (`flow::items`, D-16-MOVE-ANY): every selection, move, place and Tidy of one goes through `item_of`; a gate's saved place is measured from its control box, a chip's from its row.

page: 16
section: 4
- `flowEditor.select.box`, `flowEditor.select.area`, `flowEditor.select.all` and `flowEditor.box.move` take a gate (`<start>/mode`, `<start>/claim`) and a lane's inherited chip (`inherited/<mode>`) by id (branch pf9/gates; `FlowEditor::box_named`, `qml/flow_actions.js` `itemArg`).

page: 16
section: 10
- **MOVE-ANY-BAND** (open, 2026-12-24, pf9/gates; 16 S99): saved places are measured from their binding's band, so a new binding whose band comes before others in its lane (a control earlier in the profile's order) pushes the bands below it down by its height; nothing in those bands moves within its band. "Next free row in the lane" for every new binding needs places measured from the lane's top or bands ordered by when they were made: a question for the user.

page: 16
section: 10
- **MOVE-ANY-GIVEN** (open, 2026-12-24, pf9/gates; 16 S99): the places an item is first laid out at live in the open Binding Flow Editor until its next change saves them in the profile; an edit made elsewhere (a row, the control API's `bindings.*`) while the window is closed can still re-flow an item that was never saved with a place.

page: 16
section: 10
- **MOVE-ANY-13** (open, 2026-12-24, pf9/gates; spec wording): 13 S170 and S171 name boxes and connections only; one sentence naming the gate and chip ids (`<start>/mode`, `<start>/claim`, `inherited/<mode>`) is left for the map owner's approval.

page: 16
section: 11
- `native/crates/core/src/flow_layout/tests_items.rs` (new, 3 tests; branch pf9/gates): gate and chip places drawn, a gate follows its start and keeps boxes off it, items moved together, Tidy puts gates and chips home. `flow_layout/tests.rs` `tidy_everything_saves_places_that_draw_the_automatic_layout` now lists the gates.
- `native/crates/core/src/profile_model/tests_items.rs` (new, 3 tests): a gate move is one Undo step saved with its binding; a chip move saved with its lane follows a mode rename, delete and restore; History and `profile.diff` skip both.
- `native/crates/core/src/profile_xml/tests_v17.rs` `gate_and_inherited_chip_places_round_trip` (new).
- `native/crates/ui/src/flow_editor_window/tests_items.rs` (new, 5 tests): a gate selected and moved as one step (and while running), the chip moved with its lane, Tidy puts a gate home and Undo back, Delete keeps a selected gate, adding a box or a connection moves none of three shown boxes. `tests.rs` `moving_a_selected_box_moves_the_selection_as_one_step`: the unselected box keeps its first place.
- `test/qml/gremlin_style/tst_flow_canvas.qml` (2 new cases, 35 in all; `test_qml_pieces.py` minimum 35): a gate and the inherited chip take a click selection and a drag moves them; `tst_flow_lane_words.qml` and `tst_flow_canvas.qml` fixtures give the chip its id and place.
