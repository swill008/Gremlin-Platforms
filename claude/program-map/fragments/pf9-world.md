page: 16
section: 2
- `core/flow_layout.rs`, `core/flow_layout/arrange.rs` (512 lines), `core/profile_model/flow_edit.rs` `move_boxes`, `place_free_control` (branch pf9/world; 16 S69, S96, S99, S100, S104; D-16-WORLD-CANVAS): every saved place is a point on the chart's one world plane (origin: the top left of the first band), a gate's still from its control box; the bands come from the layout with no places (`arrange::place` with `bands` None stacks them, with `bands` draws each lane where that layout has it), the view of everything's for it and for the view of one control, a hover picture's own; an item with no place is laid out on the first row nothing covers (`Taken`: every placed item and every item laid out so far, by rows); `Laid::saved_place` is the drawn point for every item but a gate; Tidy Everything keeps the places of items the view doesn't show and gives an inherited chip the left of its row as a place; `LaneBox::bindings_total` and `CHIP_HOME` deleted, `move_boxes` keeps every chip place it is given.

page: 16
section: 2
- `ui/flow_editor_window/{chart,edits}.rs`, `ui/flow_editor_window.rs`, `ui/flow_editor_model.rs` (branch pf9/world; D-16-WORLD-CANVAS): the chart JSON gives each band `rect {x, y, w, h}` and the chart `bounds {x, y, w, h}` (its shape is the doc comment on `chart::build`), and no `size`, lane `total`, `top`, `height`, `rest_top`, `inherited_top` or item `origin`; `band_at` answers the band's `Lane` only (a dropped box, a free control box and an inserted box get the point itself); `place_control`, `add_binding` (a free box turned binding) and `place_after` use world points; `Chart::lanes`, `chart::partly_shown`, `FlowEditor::lane_title` and the bridge's `laneTitle` deleted (16 S104 removed).

page: 16
section: 3
- The chart's world plane (D-16-WORLD-CANVAS): `flow_layout` is the one owner of where an item is drawn from its place and of each band's extent; every reader takes a place as a world point (a gate's from its control box), with no other origin.

page: 16
section: 4
- `FlowEditor.laneTitle` (QML read) removed (branch pf9/world; 16 S104 removed): QML gives a band its `title` from the chart JSON.

page: 16
section: 10
- **WORLD-BAND-ROOM** (open, 2026-12-24, pf9/world; 16 S69, S99; a question for the user): the bands are as tall as their rows with no places, so when an earlier band gains a row (a new binding, a second way out), the bands below it are drawn a row lower while their items keep their points; and a new binding whose band has no free row left (the next band's items right below) is laid out on the first free row below them, which can be inside the next band's area. Its mode is still its own; Tidy Everything lines everything up again.
- **WORLD-VIEW-QML** (open, 2026-12-24, pf9/world; WORLD-VIEW's): the QML canvas still reads the old chart JSON (`size`, lane `top`, `height`, `maxScroll` frames, item `origin`, `editor.laneTitle`) until WORLD-VIEW's branch moves it to `bounds`, band `rect` and world points.
- **WORLD-HELP** (open, 2026-12-24, pf9/world; the Help owner's): `qml/help/binding_flow_editor.js` still describes 16 S104's "12 of 74 bindings shown (the lane scrolls)".
- **MOVE-ANY-BAND** (closed 2026-12-24 by pf9/world, D-16-WORLD-CANVAS): places are world points, so a new binding moves no item that has a place.

page: 16
section: 11
- `native/crates/core/src/flow_layout/tests_world.rs` (new, 3 tests; branch pf9/world; 16 S69, S96, S99, S100): a box moved below another band keeps its world point and its mode through a save and a load; a new binding in an earlier band moves no placed item and is laid out over none; Tidy puts a box moved into another band back on its row in its own band. `flow_layout/tests.rs`: `a_moved_box_keeps_its_place_beside_its_control_when_a_binding_above_grows` (now: the moved box keeps its world point and only its control moves; it was band-relative), `the_view_of_one_control_draws_every_mode_with_that_controls_bindings` (now: at the view of everything's places and bands; the per-lane counts of S104 gone), the `bindings_total` pins removed from three tests; `flow_layout/tests_items.rs`: the chip's place is a world point, Tidy puts it at the left of its row.
- `native/crates/ui/src/flow_editor_window/tests_items.rs` `the_chart_json_has_bands_with_world_rects_and_every_item_a_world_point` (new; branch pf9/world; 16 S69, S104): no lane count or scroll field, band `rect`, chart `bounds`, every item at its world point, a box moved below the last band keeps its `lane`; `a_control_dropped_on_empty_chart_is_a_free_box_until_its_first_connection` moves to a world point; `tests.rs` `moving_a_selected_box_moves_the_selection_as_one_step` (no `origin`), `a_drop_inside_a_band_belongs_to_that_binding` (the place is the drop point), the `lane_title` asserts removed (16 S104 removed).
