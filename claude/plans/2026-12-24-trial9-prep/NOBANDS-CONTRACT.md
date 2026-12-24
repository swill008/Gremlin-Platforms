# NOBANDS contract (scout NOBANDS-SCOUT, 2026-12-24, PC clock 15:09-15:21, read only)

Approval: the user ~15:45 "I would like to inherit the mappijng editor snap and grids and use that for alignment, with no bands. we can have a starting point
and use that for a blank canvas or use the center?", ~15:48 "approved as recommended" (record: `claude/plans/2026-12-24-questions-1525-world-core.md` on
mem/tools, items 6-9). One blank map, no mode bands; a COPY of the Device Mapping Editor's grid and snap; top-left start; a new item with no drop point goes on
the next free row below the lowest item, from the left edge; a mode-name tag on each control box when the profile has more than one mode; items from another
profile keep their shape and land as one block on the first free rows below everything; Restore and a whole-profile import keep their points.

Base: the writer starts from pf9/t9world AFTER WMERGE commits pf9/world into it, and after pf9/world2 (`bd0497978`, WORLD2's 2a with bands) is merged. Every
file named below is as on that merged line (t9world has trial 9's central gates, `flow_layout/central.rs`, and box `heights`). Size rule: no file over 1,500
lines (test_file_sizes.py). Words kept: the box's `<lane mode binding>` element (04 S14, `flow::Lane`, `lanes_of`, `LayoutInput::lanes`) is the box's mode and
binding in the FILE, not a band: it stays. "band" in `qml/flow_drag.js` (`startBand`, `bandTo`, `finishBand`, `flowBand`) is the area-select rubber band (16
S82): it stays.

## 1. Files by owner: delete / change

**core, `native/crates/core/src/flow_layout.rs`** (one owner of where every item is drawn)
- Delete: `LANE_HEAD`, `LANE_FOOT`, `LANE_GAP`; `struct Bands` and `Bands::of`; `lay_out_in`; the four-branch `lay_out_in_order` (keep one path, below);
  `LaneBox::{top, height, inherited_top, rest_top}`; `Member::band_top`.
- Add `pub const TOP: i32 = 24;` (top of the first row; the same margin as `LEFT`).
- Rename (pure, same commit): `LaneBox` -> `ModeGroup { mode, inherited, inherited_place }`; `Laid::lanes` -> `Laid::modes`; `Member::lane` -> `Member::mode`
  (index into `Laid::modes`); `CentralGate::lane` -> `CentralGate::mode`. Doc comments lose "band", "lane", "starting band" (the module doc's paragraphs 1-2
  rewritten to the rule in section 2).
- `lay_out(input)`: ONE path for every view: lay out the view of everything (walk + place, section 2), then keep only what `input.shown` shows (new private
  `keep_shown(&mut Laid, &LayoutInput)`: the shown starts, their gates, the boxes their walk reaches and their `<lane binding>` boxes, the chips that name a
  shown start, the free boxes `shows_free` keeps). So the view of one control and a row's hover picture are the view of everything with the rest left out, with
  no second layout (replaces D-16-WORLD-CANVAS's `Bands`). `loop_backs` come from the everything walk (same places, so the connection drawn right to left is the
  same one).
- Add `impl Laid { pub fn next_row(&self) -> Place }`: `{x: LEFT, y: lowest drawn bottom + UNDER_ROW}`, `{LEFT, TOP}` when nothing is drawn; the lowest bottom
  counts places (with `heights`), gates, `pause_gates`, `central`, `free`, the chip. The one owner of "the next free row below the lowest item" for every reader
  (pending box, imports, Tidy below).
- `tidy(input, which)`: same signature; lays out per section 2 "Tidy".
- `Laid::saved_place_beside`: the `Item::Chip` arm reads `self.modes` (no `inherited_top`).

**core, `flow_layout/arrange.rs`**
- `place(input, modes, plan, bands: Option<&Laid>)` -> `place(input, modes, plan, from: Start)` with `enum Start { BelowAll, At(Place) }` (BelowAll: first
  layout, 16 S99; At: Tidy's anchor, 16 S100). Delete the `bands` branch (the `from` lookup of band tops), `Sheet::stack` (title row, chip row,
  `LANE_HEAD`/`LANE_FOOT` height) and the `chips` set's `bands` source (the chips are the view of everything's).
- `Sheet::band(.., band_top)` -> `Sheet::block(.., origin: Place)`: rows from `origin.y`, columns from `origin.x` (`origin.x + col * COLUMN`; was `LEFT + col *
  COLUMN`), same straight-on / first-free-row rule, `row_step`, `Taken` checks. Answers the block's bottom.
- `cells_of(band_top, row, col, width, step)` -> `cells_of(origin, row, col, width, step)`.
- Keep: `Taken` (`of`, `add`, `covers`; add `bottom()` for `next_row` while placing), `box_rect`, `free_in`, `shows_free`, `gate_saved`, `moved_gates`, `span`,
  `near`, `row_step`, `height_of`, `align`, `distribute`, `FAR`.

**core, `flow_layout/lanes.rs`, `order.rs`** (keep the walk; rename only)
- `ShownLane` -> `ShownMode`, `shown_lanes` -> `shown_modes`; delete the `hover` special case in `shown_modes` (every view walks everything now;
  `Shown::Binding` is filtered by `keep_shown`). `inherited`, `ancestors`, `shows`, `control_text*` stay. `order.rs`: `Band` -> `Block`, `LanePlan` -> `ModePlan
  { blocks, rest }` (module doc: "block" for a binding's rows).
- `loop_backs_of` (History) keeps working with one unnamed mode.

**core, `flow_layout/central.rs`** (trial 9's gates drawn once): per MODE, not per lane: `lay_lane` -> `lay_mode`; the paths sorted by their control box's drawn
y (was `band_top`), the top clamp `.max(paths[0].band_top)` -> `.max(first path's control y)`; delete `limit` (the lane's last row, "so the lane never grows")
and its `settle` argument; module doc "of a lane" -> "of a mode". Effect to tell the user (no question): a mode's one Mode gate joins all its drawn paths
wherever they were moved.

**core, `flow_layout/arrival.rs` and `profile_model/arrival.rs`** (WORLD2's 2a): section 5.

**ui, `native/crates/ui/src/flow_editor_window/chart.rs`**
- Delete: `band_at`; `lane_heading` moves to `setup.rs` as `mode_heading` (its only reader left is the Setup tree's mode rows, `setup.rs` "label"); the
  `entry["rect"]` loop after `bounds_of`; `"title"` and `"active"` (no QML reader) of each lane entry; `bounds_of`'s lane loop (bounds = the origin and the
  drawn items only).
- `build`: emits the shape in section 3 (`modes`, top-level `bindings`, `central`, `boxes[].mode`, the `tag`s).
- `pending_json(model, graph, lane: &LaneBox, ..)` -> `pending_json(model, graph, laid: &Laid, ..)`: its place is `laid.next_row()` (was `{LEFT,
  lane.rest_top}`); it returns the entry with `mode` and `tag`.
- `central_json.rs`: `central.lane(index)` -> `central.of_mode(index)` or one flat list with `mode` (section 3).

**ui, `flow_editor_window/edits.rs`**: `target()`: a given point is `Target::Lane { lane: Lane { mode: <question 1>, binding: None }, place: Some(point) }` (no
`band_at`; any world point is placeable, a negative one too). `place_control`: the mode is question 1's (no `band_at`). `NOT_ON_A_ROW` ("That point isn't on the
chart.") is then unused: delete it and its two uses; the "(-1, -1) = none, laid out" convention of `target()` stays (13 S174: "a box with no place is laid out
automatically" = `next_row`). `input_for`: a dropped box has no binding, so it takes the shown control's type, else the kind's first input (unchanged code
path).

**ui, `binding_pages/control_layout/hover.rs`** `PictureSource`: field `bands: Bands` -> `everything: Laid` (the view of everything laid out once in `new`);
`binding_picture` = `flow_layout::keep_shown` of a clone for `Shown::Binding` (make `keep_shown` `pub` for this, or add `pub fn lay_out_from(everything: &Laid,
input) -> Laid`; one of the two, no second layout). 16 S121's "placed and laid-out boxes in one frame" still holds.

**QML** (WMERGE is moving it to `bounds`, band `rect` and world points now; the writer goes on from that)
- `qml/FlowLane.qml`: it draws more than the strip (each lane's connections, pieces, central gates, gates, nodes and found frames). Delete its background
  `Rectangle`, the title row (`flowLaneTitleRow`, `flowLaneTitle`), `title`, `frame`, `lane`, `index`, the `rect` / `Wld.bandRect` geometry and `_content`'s
  `-rect` offset; `git mv` it to `qml/FlowItems.qml` (one instance, at world 0,0, all items). `ownLine` reads `chart.modes[b.mode].parent`.
- `qml/FlowCanvas.qml`: the lanes `Repeater` (~line 785) -> one `FlowItems`; delete the cross-lane `crossed` Repeater (one layer draws every connection),
  `frames`, `laneTitle`, `titleRow`, `_titleProbe` (if only the title used it), the `hit.lane` / `chart.lanes[hit.lane].mode` reads in `dragTo`, `_menuHit`'s
  "lane nearest by height" (16 S337: any empty point is a chart hit), the `2 * titleRow` room in the scroll-into-view; a new view starts at the top left.
- `qml/flow_world.js`: delete `bandRect`. `qml/flow_cull.js`: delete `laneFrames`, `laneAt`, `stackHeight`, `crossings`; `visible()` returns one `made` (not one
  per lane); `hitAt` drops `frames` and `lane`; `firstBindings` reads `chart.bindings`; `pendingId(lane, n)` -> `pendingId(mode, n)`; `gatesOf`/`chipOf` read
  the mode entry.
- `qml/flow_drag.js`: `press(.., lanes, ..)` -> `press(.., modes, ..)`, a pending node's mode from `n.binding.mode`; `candidate` uses the node's own mode;
  `finishControlDrop` drops the `hit.lane < 0` refusal and the `Math.max(0, ..)` clamp (world points may be negative). `qml/FlowCanvasMenu.qml`: the pending
  row's mode from `ctx.node.binding.mode`. `qml/flow_central.js` `gatesOf(lane, ..)` -> `gatesOf(list, ..)`. `WindowBindingFlowEditor.qml` ~194 reads
  `chart.bindings`. `qml/FlowBox.qml`: the mode tag (section 3). `qml/FlowInheritedChip.qml`: its tag (question 2 a).

## 2. The placement rule (core `flow_layout`, one owner)

- World origin (0, 0) at the top left; the first row's top is `TOP`, the first column's left `LEFT`.
- Walk order unchanged (`order::plan`): modes in Manage Modes' order; in each, the inherited chip (question 2 a), then its bindings in the profile's order (each
  binding a block: control at column 0, its gates at columns 1-2 from the control, each box at column `GATES + depth`, a box's first way out on its parent's
  row, every other on the first free row below), then the mode's loose boxes (`rest`: `<lane mode>` with no binding) as one block; in the view of everything,
  last, the boxes nothing holds.
- An item with a saved place (or the model's first place) is drawn there (unchanged). A gate: from its control box (unchanged). A free control box: at its place
  (unchanged).
- First layout (16 S99, `Start::BelowAll`), two passes so "the lowest item" includes everything that already sits: pass 1: every block whose control box has a
  place: its unplaced boxes laid out from the control box's drawn point (`Sheet::block` origin = that point), on rows nothing covers. Pass 2: every block whose
  control box has no place, in walk order: origin `{LEFT, y}` where `y` = the next free row below the lowest drawn item (`Taken::bottom()` + `UNDER_ROW`, `TOP`
  when the world is empty); the next block starts below it. A chip with no place and a loose block go the same way. Adding, connecting or deleting other items
  moves nothing (16 S99 kept).
- Tidy (16 S100, `Start::At(anchor)`): the tidied items as if they had no place, in walk order (mode order, then binding order, rows going down), each block at
  the first rows from the cursor that no kept item covers (free control boxes, items the view doesn't show, items not selected: in `Taken`); gates back home
  (`gate_home`), the chip at the left of its row. Anchor: Tidy Everything in the view of everything: `{LEFT, TOP}`. Tidy Selection, and Tidy Everything while
  one control is shown: question 3 (a: the top left of the tidied items' drawn bounds). Mode gap: question 5.
- Free control boxes: never moved by Tidy, never covered (unchanged, D-16-FREE-CONTROL).
- Inherited bindings without a band: question 2 (recommended a: the child mode's dashed chip stays one movable item, id `inherited/<mode>`, `<place mode>` kept
  with the modes, laid out first in its mode's rows, carrying the mode tag).

## 3. Chart JSON after (`chart::build` doc comment rewritten to this)

- `layout {box, chip_below, zoom}` unchanged. `bounds {x, y, w, h}`: the origin and every drawn item (no bands).
- `modes`: Manage Modes' order, each `{mode, parent, inherited?}`; `inherited {text, sub, id, place, tag}`. Gone: `title`, `rect`, `active`, the per-lane
  `bindings` and `central`. (Name `lanes` -> `modes`.)
- `bindings` (top level, the drawn order): each `{mode (index into modes), tag, start, n, control, place, placed, gates, gate_places}`; a free control box
  `{mode, tag, start "", pending, free, control, place, placed}`; a picked control with no binding `{mode, tag, start "", pending, control, place (= next_row),
  placed false}`.
- `tag`: the mode's name ("Combat") when the profile has more than one mode (`model.mode_list().len() > 1`), else "". Made in Rust; QML draws it only when not
  "". Shown on every control box (start, free, pending) and on the chip.
- `central`: one list, each gate with `mode` (index). `boxes[].lane` -> `boxes[].mode`. `connections` unchanged.
- `flowEditor.box.move` unchanged (a point as drawn, a gate's less its control box's; 13 S125 as answered 3a).

## 4. Grid and snap: the Flow Editor's own copy (D-16-WORLD-CANVAS answer 2: a copy, not shared code)

- New `qml/flow_snap.js` (`.pragma library`, pure, as `flow_world.js`: arguments in, places out; header comment "Copied from the Device Mapping Editor's
  rig_snap.js and RigGuides.qml by the user's choice, 2026-12-24 (D-16-NO-BANDS): not shared"). Copy and adapt from `qml/rig_snap.js`: `snapWorld(w, grid, on)`
  (round to the grid), `snapEnt` -> `snapPlace(p, rects, grid, snapOn, entOn, offHeld, reach)` (grid, then edges and middles of other items within 8 view px,
  nearest wins), `updateMoveGuides` -> `guides(box, rects, entOn, offHeld, slop)` answering `{x, xKind, y, yKind}` (ranks: centre 1, edges 3, as there),
  `commitGuideSnap` -> `guided(box, guides)` answering the snapped top left, `_nearLine`.
- Leave out: planes (`planeOf`, `inEditPlane`, 07 S115, S122), background pictures' snap points (07 S122), table packs (`tablePackOf`, `moveTablePack`,
  `followTablePacked`), groups and draw items (`isGroup`, `groupMin*`, `isDraw`, `drawGeom`), hot points (`hotPt`), ruler guides (`rulerGuideLines`: the Flow
  Editor's rulers have no guides), the page centre and edges (`spaceRect`: no page), rotate snap (`rotate-snap`, `DeviceMapViewState`), Shift+arrow nudge (07
  S145).
- Grid drawing: new `qml/FlowGrid.qml`, a copy of `qml/RigGrid.qml` (minor lines `#14FFFFFF`, every 4th major `#28FFFFFF`, at most ~80 lines a side), drawn
  first inside FlowCanvas's scaled content (behind `FlowItems`), covering only the view's window (`viewRect`, 16 S103), repainted on `viewRect`/`gridSize`/zoom
  change; no border (no map box). Guide lines: a copy of `qml/RigGuides.qml` as `qml/FlowGuides.qml` across the view while a move drag shows one.
- Where it snaps: a move drag (`FlowCanvas.dragTo`, kind "move"): the grabbed item's top left is snapped and the delta given to `FlowDrag.moveTo` so the
  selection keeps its shape; on release `guided()` before `FlowDrag.finishMove`; Ctrl held during the drag turns snapping and guides off (07 S142; Ctrl+click's
  add-to-selection is decided at the press, so no clash); a Plain action dropped and a control dropped on empty chart snap their top left to the grid (lead
  detail 2).
- View menu (16 S59, in `qml/FlowMenuBar.qml` after Fade Highlights): **Grid** submenu with **Show Grid** (Ctrl+') and **Size** (1, 2, 4, 8, 12, 16, 24, 32, 48,
  64, 200, 400, chart units; default 8 as the map editor's); **Snap to Grid** (Ctrl+Shift+'); **Snap to Entities** (Ctrl+Shift+;). Keys checked: none of Ctrl+',
  Ctrl+Shift+', Ctrl+Shift+; is used in `FlowKeys.qml`, `FlowShortcuts.qml` or `flow_actions.js` (the editor uses Ctrl+W/Z/Y/Shift+Z/A/D/=/+/-/0/1/2/K, F1, F6,
  F7, Delete, Backspace; Ctrl+click, Ctrl+wheel). Shortcuts in `FlowKeys.qml`; the Size picks have none (07 S133's rule).
- Declared ids (`qml/flow_actions.js`, with `shortcut` and `checked` as `deviceMap.*` have): `flowEditor.grid.show {on?}`, `flowEditor.grid.size {size}`,
  `flowEditor.snap.grid {on?}`, `flowEditor.snap.entities {on?}`; allowed while running (looking, 13 S169); add them to `test/unit/test_flow_editor_ids.py` and
  page 13 S169.
- Kept where: the map editor keeps grid and snap per device map, in that map file's `ui` bag, written at once outside Edit
  (`DeviceMapViewState.uiBag/applyUi/setGridPref/persistUi`; 07 S95, S96). The Flow Editor has no per-profile view file: its view settings are the program's
  (`WindowBindingFlowEditor.keepView/_restoreView`, tool-row state `binding-flow-editor`: filter, followPresses, fadeHighlights, shown). Proposal = question 4
  a: `gridOn`, `gridSize`, `snapOn`, `snapEntOn` (window properties, QML only, never sent to Rust) kept there, beside Follow Presses.

## 5. Imports without bands (WORLD2's owner, `bd0497978`)

- Owner stays `flow_layout::arrival_shifts` (`flow_layout/arrival.rs`), called only by `ProfileModel::place_arrivals` (`profile_model/arrival.rs`), whose
  callers stay `device_pack/wires.rs` `apply_wires` and `app/shell/data_calls/ profile.rs` `profile.import` (an import of bindings).
- Change: one block for ALL incoming items (every mode together keeps its shape): `arrival_shifts(input, arriving) -> HashMap<String, i32>` ->
  `arrival_shift(input, arriving) -> Place` (dx, dy): the block's top lands on `lay_out(everything).next_row().y`; dx: lead detail 1 (recommended: the block's
  left on `LEFT`). Delete `Arriving::mode`, the per-lane loop, `LANE_HEAD`/`inherited_top` reads and the row search (nothing is below the lowest item, so no
  search); `place_arrivals` drops `box_modes` and `mode_of` if unused (no dead code) and applies one shift.
- Restore and a whole-profile import never call it (unchanged).

## 6. Spec (page 16; tag D-16-NO-BANDS; record `claude/plans/2026-12-24-questions-1525-world-core.md`)

New block **D-16-NO-BANDS** after D-16-WORLD-CANVAS: Q1 the user ~15:45 (quote above) + ~15:48 "approved as recommended"; Q2 top left, next free row below the
lowest item from the left edge; Q3 mode tag; Q4 2a restated (one block below everything); Details: the writer's (section 2, 3). D-16-WORLD-CANVAS rows 1
("starting band", "in lanes") and Details ("each mode has a titled starting band", band `rect`, `Bands`) marked "(changed by D-16-NO-BANDS)". Each rewritten
statement gets `[changed 2026-12-24, user: "... with no bands ..." / "approved as recommended", D-16-NO-BANDS]` and `(was: ...)`:
- **S69** -> "The canvas is one blank world plane, as in the Device Mapping Editor, with no mode bands. The map starts at its top left. A binding's items start
  in straight rows and can then be moved anywhere. When the profile has more than one mode, each control box shows a small tag with its mode's name. A box
  reached from bindings of two modes is drawn once, with the first binding that reaches it in Manage Modes' order (or with its own `<lane mode>` when none
  reaches it), and carries the "shared" mark."
- **S99** -> "... laid out once, when first shown, in straight rows going down from the top left, left to right: first the control, then its gates, ... A new
  binding with no place, and anything else with no place and no drop point, goes on the next free row below the lowest item, starting at the left edge; ... a
  box dropped on empty canvas takes the point where it was dropped ..." (drop "in their mode's band" and "a new row in their band").
- **S100** -> "lay out every shown item as 16 S99 does, in mode order then binding order, in rows going down from the top left (the gates back after their
  control box, each inherited chip first in its mode's rows); Tidy Selection only the selected items, from <question 3>; ..." (drop "in the shown bands", "in
  their mode's band").
- **S74** -> question 2 a: "A child mode's own bindings are drawn as boxes; the bindings it inherits are one dashed chip, with the mode's tag, that names the
  controls ("...")" (no "lane").
- **S104** -> "The canvas grows to wherever its items are, and scrolls and zooms as one plane." (drop "A band shows all its bindings").
- **S59** -> add after Follow Presses / Fade Highlights: "**Grid** › **Show Grid** (Ctrl+') and **Size**, **Snap to Grid** (Ctrl+Shift+') and **Snap to
  Entities** (Ctrl+Shift+;), with guide lines while dragging, as in the Device Mapping Editor (07 S133, S142, S159); holding Ctrl during a drag turns snapping
  off for that drag." Touches 07 S133, S142. Size picks have no key.
- Wording only ("lane" -> "mode"): **S3** ("each mode's inherited chip"), **S42** ("not the mode the binding lives in"), **S60** ("else placed in the current
  mode on the next free row (S99)"), **S63** ("in the mode it was dropped in" -> question 1's words; "its mode tag shown"), **S96** ("a mode's inherited chip"),
  **S102**, **S105** ("in every mode that has one"), **S191** ("in the mode where it is dropped" -> question 1), **S232** (stage 3: the tag says "active in
  Preview"), **S273** ("by mode in Manage Modes' order"), **S335** ("lane titles" -> "mode tags"), **S336** (as on t9world), **S337** (drop "below the last lane
  ... using the lane nearest by height": any empty point; its mode is question 1's), **S338** (unchanged). Decision rows 15 and 17 and 52 ("the current mode's
  lane") get "(changed by D-16-NO-BANDS)".
- Page 13: S169 (the four ids), S174 ("a point is any world point"). Page 08 S148 (WORLD2's line: one block below everything). Page 07: none (a copy; add
  "Touches: 16 S59" under S133 only if the map owner wants).
- Map: a fragment `claude/program-map/fragments/<branch>.md` (sections 2, 3, 4, 10, 11): section 10 closes **WORLD-BAND-ROOM** (void: no bands, the user's
  answer 6 b; question 1 void) and WORLD-ARRIVAL's band note; WORLD-HELP closes with the Help change. `test_program_map_covers_files.py`: `qml/FlowItems.qml`,
  `FlowGrid.qml`, `FlowGuides.qml`, `flow_snap.js` on page 16 section 2; `FlowLane.qml` removed.
- Help `qml/help/binding_flow_editor.js`: "binding-flow-editor-lanes" (id kept or renamed `-modes` with its 3 `related` uses; check the Help id guard) -> "Each
  binding's control box shows its mode's name when the profile has more than one mode ..."; "binding-flow-editor-move-and-tidy" ("left to right inside its lane"
  / "in the shown lanes") -> the rule; add a grid/snap paragraph copied from `qml/help/device_mapping_editor.js` 205-210 (View › Grid, Snap to Grid, Snap to
  Entities, "Hold Ctrl while dragging to skip snapping."); `qml/help/flow_action_kinds.js` 149 ("not the mode of the lane the binding is drawn in").
  `FlowShortcuts.qml`: no new mouse row needed (Ctrl while dragging: add "Skip snapping" / "Ctrl while dragging").

## 7. Tests

Rewrite or delete (pin bands; names as on t9world; WMERGE may have touched the QML ones):
- core `flow_layout/tests.rs`: `a_child_lane_keeps_a_row_for_what_it_inherits` (chip row -> chip first in its mode's rows),
  `a_box_nothing_reaches_is_drawn_in_its_lane_and_with_its_binding`, `a_box_two_modes_reach_is_drawn_once_in_the_first_modes_lane`,
  `a_hover_picture_lays_out_one_bindings_boxes_only`, `the_view_of_one_control_draws_every_mode_with_that_controls_bindings`,
  `boxes_go_left_to_right_by_depth_from_the_control`, `the_first_way_out_goes_straight_on_and_the_next_starts_a_row_below`,
  `a_taller_box_moves_the_rows_below_it_down`, `a_loop_neither_hangs_the_layout_nor_pushes_its_first_box_right` (their `LANE_HEAD`/`band_top`/`lanes[i].top`
  arithmetic -> `TOP`/control's point).
- core `tests_world.rs`: `a_box_moved_below_another_band_keeps_its_world_point_through_save_and_load` (rename: "moved far down"),
  `a_new_binding_in_an_earlier_band_moves_no_placed_item` (-> section 7 new test 1), `tidy_puts_a_moved_item_back_in_its_own_bands_row` (-> back on its row in
  mode order), `a_hover_picture_draws_placed_and_unplaced_boxes_in_one_frame` (no `Bands`), `a_place_kept_for_an_item_the_profile_no_longer_has_covers_nothing`
  (keep, drop band reads).
- core `tests_items.rs`: `a_gate_and_a_chip_are_drawn_at_their_saved_places`, `tidy_puts_gates_and_chips_back_home`.
- core `tests_central.rs`: delete `a_gate_moved_down_stays_inside_its_lane` (the limit is gone); `last_row`, `rows_of`, `numbers_follow_the_filter`,
  `paths_are_grouped_by_device` lose `band_top`/`LANE_FOOT` (per mode, by control y).
- ui `flow_editor_window/tests.rs`: `a_drop_inside_a_band_belongs_to_that_binding` (-> new test 3), `the_chart_names_lanes_boxes_and_points` (lane titles ->
  `modes` and `tag`), `a_box_added_at_a_point_the_chart_cant_place_is_refused` (no such point now: delete, or keep only the one-coordinate case if 13 S174 keeps
  it).
- ui `tests_items.rs`: `the_chart_json_has_bands_with_world_rects_and_every_item_a_world_point` (-> new test 4),
  `a_band_lists_every_binding_and_its_title_has_no_count` (delete), `an_unmoved_inherited_chip_stays_when_a_band_above_gains_a_row` (-> the chip stays when a
  binding is added), `tidy_everything_after_deleting_a_bands_first_binding_uses_its_first_row` (-> uses the top left),
  `a_control_dropped_on_empty_chart_is_a_free_box_until_its_first_connection` (mode per question 1).
- ui `tests_central.rs`: `six_bindings_in_a_lane_draw_one_mode_and_one_claim_gate` (per mode), `paused_draws_a_pause_gate_and_a_move_keeps_the_saved_place`.
- core `device_pack/tests/arrival.rs` (WORLD2): `a_device_pack_lands_its_block_on_the_first_free_row_of_its_own_band`,
  `a_library_configuration_lands_its_boxes_and_free_control_box_as_one_block` (-> below everything); `a_restore_keeps_the_points_as_they_were_saved` keep.
  `app/shell/data_calls/tests_connections.rs` `shape_moved` users.
- QML `test/qml/gremlin_style/`: `tst_flow_canvas.qml` `test_a_band_title_is_its_own_with_no_count_and_no_scroll` (delete),
  `test_the_chart_menu_is_open_right_of_the_boxes_and_below_the_last_lane` (any empty point), `test_ctrl_wheel_scrolls_the_canvas_over_a_tall_lane` (rename),
  fixtures feeding `lanes`/`rect`; `tst_flow_canvas_view.qml` `test_a_new_view_and_a_zoom_from_outside_keep_the_first_lane_in_view` (-> top left),
  `test_a_control_found_in_two_lanes_shows_both_paths` (two modes); `tst_flow_lane_words.qml` `test_the_inherited_chip_keeps_its_row_at_every_zoom`; fixtures of
  `tst_flow_chart_marks.qml`, `tst_flow_connection_value.qml`, `tst_flow_central_gates.qml`, `tst_flow_live.qml`. Python `test/unit/test_sharp_text.py`
  `_CHART_TEXT`: `FlowLane.qml: 1` goes; `FlowBox.qml` +1 (tag), `FlowInheritedChip.qml` +1 (tag, if question 2 a). The QML minimum-count guard (t9world
  `cd264b5a4`) follows the counts.
- ui `tests.rs` `the_gates_follow_a_mode_switch_and_pause_during_a_run` asserts `lanes[i]["active"]`: the field goes (no QML reader), so assert the Mode
  gates' words instead (16 S95).

New (each fails on the old code):
1. core `a_new_binding_goes_on_the_next_free_row_below_the_lowest_item`: two modes, a placed box far down (y 2000); a new Default binding's control is at
   `{LEFT, 2000 + BOX.h + UNDER_ROW}`. Old: it lands on Default's band's first free row.
2. core `an_empty_profile_starts_at_the_top_left_with_no_title_row`: first control at `{LEFT, TOP}`. Old: `LANE_HEAD` below 0.
3. ui `a_box_dropped_on_empty_canvas_is_in_the_current_mode_with_no_binding` (question 1 a): a drop at a point inside the old Combat band while the current mode
   is Default gives `<lane mode="Default">`, no binding. Old: Combat and its binding.
4. ui `the_chart_json_has_no_bands_and_tags_each_control_box_with_its_mode`: no `lanes`, `rect`, `title`; `modes`, top-level `bindings` with `mode` and `tag`
   "Combat"; one-mode profile: `tag` "". Old: `lanes[]` with `rect`, no `tag`.
5. core `tidy_everything_lays_modes_out_in_order_from_the_top_left`: after a scramble, rows go Default then Combat from `TOP`, free boxes untouched and not
   covered. Old: Combat's block starts at its band top (+`LANE_HEAD`).
6. core `tidy_selection_lines_up_from_the_selections_top_left` (question 3 a). Old: the selection goes to its band's rows.
7. core `items_from_another_profile_land_as_one_block_below_everything`: a pack with Default and Combat items keeps their offsets and its top is `next_row().y`.
   Old (pf9/world2): each mode's block moves separately into its own band.
8. core `a_view_of_one_control_draws_its_unplaced_boxes_where_everything_does` (one path). Old: passes too (Bands) -> it is a guard, not a proof; say so in the
   report.
9. QML `tst_flow_snap.qml` (new, pure `flow_snap.js`): grid rounding, entity edge snap within 8 px, centre guide ranks before edges, Ctrl (offHeld) skips both.
   Old: the file doesn't exist (fails to load).
10. QML in `tst_flow_canvas.qml`: a move drag with Snap to Grid on ends on a multiple of the grid size; with Ctrl held it doesn't; View has Grid › Show Grid,
    Snap to Grid, Snap to Entities with their keys. Old: no such rows.

## 8. Open questions for the user (only what the approval doesn't settle)

1. Which mode does an item dropped on empty canvas belong to (a box from the Action Library, a control from Setup, Insert with nothing selected, the chart
   menu's Insert)? Today it is the band under the drop point. a) (recommended) the mode the status bar shows (the current mode, 16 S66), and a dropped box
   belongs to no binding until connected; its tag shows the mode; b) the mode of the nearest control box to the drop point (and its binding).
2. A child mode's inherited bindings (16 S74's dashed chip, "Button 2, Button 3 · inherited from Default") had their own row in the child's band. a)
   (recommended) keep the chip as one movable item per child mode, with the mode tag, laid out first in that mode's rows, saved as today; b) drop the chip; the
   parent's Mode gates already say "active (inherited by <child>)" (16 S73), and 16 S74 is removed.
3. Tidy Selection (and Tidy Everything while one control is shown) used to line items up in their own band. a) (recommended) line them up in rows from the top
   left of where the selected items are now, moving nothing else; b) move them to the next free rows below everything.
4. Grid and snap settings: the map editor keeps them per device map. a) (recommended) keep them for the Flow Editor as a whole, with its other View settings
   (Follow Presses, Fade Highlights), the same for every profile; b) per profile, saved in the profile (a grid change would then mark the profile changed).
5. Tidy Everything's rows between one mode and the next: a) (recommended) one empty row between modes, so each mode's items read as a group; b) no gap, every
   row evenly spaced.

Lead details (small, not for the user unless the lead prefers): (1) an import block's left goes to `LEFT` (recommended; WORLD2 keeps x as it came); (2) drops
snap their top left to the grid when Snap to Grid is on (recommended); (3) the grid default 8 and Tidy's rows (`ROW` 108, a multiple of 4) don't share every
line: leave the constants (recommended) or set `UNDER_ROW` 56 (with `flow_cull.js` `UNDER_ROW` and `test_flow_under_row.py`); (4) the renames in section 1
(recommended) or keep `lanes`/`LaneBox` names to cut churn.

## LEAD ADDENDUM (pc-lead, 2026-12-24 ~16:25)
- RULER GUIDES ARE IN. The user chose all four extras (~15:55 "lets add them all"; c) included "ruler guides copied from the
  Mapping Editor"). So the copy DOES include ruler guides: drag a guide out of the Flow Editor's rulers (16 S57 has rulers),
  move it, delete it by dragging it back; boxes snap to guides when Snap to Entities/guides is on (copy rulerGuideLines and
  the Mapping Editor's guide gestures and RigGuides drawing into FlowGuides.qml / flow_snap.js). Where guides are saved:
  the user's answer to the lead's question 16 (asked ~16:25).
- NEW ITEMS LAND ON THE GRID (the user's choice): Laid::next_row() and the imports' block left/top snap to the grid when Snap
  to Grid is on.
- Lead's small decisions (decide-small-details; recorded): an import block's left edge goes to the left margin; a drop snaps
  to the grid when Snap to Grid is on; the layout constants stay, with a default grid size of 8; the renames are done
  (LaneBox -> ModeGroup, Laid::lanes -> modes, JSON lanes -> modes: the program is unreleased, clean names win).
- The five questions in the scout's report are asked to the user as chat questions 13-17; the writer follows the answers.

## ANSWERS (the user ~16:28, "approved as recommended"): 13 a, 14 a, 15 a, 16 a (grid settings program-wide; ruler guides saved with the profile layout like places: Undo step, History skips), 17 a.

## LEAD ADDENDUM 2 (after MERGE9's check)
- Write the missing fail-first test for e4e99e4dc: a free control box's new binding, with a 2+ value-line box placed before it, keeps its drawn place (Laid::next_row and the free-box connect use the drawn box heights).
- test/unit/test_flow_editor_ids.py x3 (pin `_place` while flow_actions.js passes `_boxPoint`): base reds; fix them with the canvas's final names.
- At the ctl (central box) merge: a gate joined into a chosen central box has no per-path item; the central box is the one item.

## LEAD ADDENDUM 3 (central box x no bands; the box's notes in nobands-ctl-notes.md, decided by the lead as follows from the user's approved answers, recorded + reported)
- The central box code follows no bands exactly as nobands-ctl-notes.md lists (origin turn goes; lane -> mode; one flat central list with a mode on each gate; the QML Repeater moves to FlowItems).
- 1 a) saved central boxes are not shifted by migration code (unreleased program, no legacy compatibility); 2 a) the joined (saved) central boxes go into LayoutInput so new items, Tidy and imports keep off them; 3 a) an unsaved gate keeps the first-path clamp, a saved one goes anywhere; 4 a) 16 S70's "every path in that lane" becomes "every drawn path of that mode" (tag D-16-NO-BANDS); 5 a) a tall central gate across far-apart paths is accepted (it can be moved; Tidy lines paths up).
