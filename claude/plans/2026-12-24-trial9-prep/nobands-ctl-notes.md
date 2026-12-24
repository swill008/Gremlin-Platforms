# No-bands: what changes in the central-box code (nbprep, read only, 2026-12-24)
Read: NOBANDS-CONTRACT.md s1-3, s5, LEAD ADDENDUM, ANSWERS, against refs/check/ctl (63bc19484). Paths are repo-relative at that ref.
Note: at that ref ROW = 80 (flow_layout.rs:179), LEFT 24, LANE_HEAD 40, LANE_FOOT 16, COLUMN 200; the contract's "ROW 108" is the merged line, not ctl.
Short form: FL = native/crates/core/src/flow_layout, UI = native/crates/ui/src/flow_editor_window.

## 1. Contract statement -> central-box code -> change

**s1/s2 "world origin (0,0) top left; TOP/LEFT; no LANE_HEAD"**
- FL/joined.rs:186 `world_origin` returns the fixed (LEFT, LANE_HEAD) = (24, 40); `drawn_of_world` :194 and `world_of_drawn` :203 add/subtract it. Imports LANE_HEAD at :26 (deleted by s1).
  Change: items' saved place becomes the drawn place (no band_top, flow_layout.rs:161), so a central box's x,y should be the drawn point too: origin = (0,0), the three functions become identity. Recommend delete them and save drawn points (the file note in joined.rs:19-24 and the `<central-box x y>` doc :13-14 lose "first band"). Saved boxes made by the opt-in move by (+24, +40) (unreleased; see Q1).
- UI/central_json.rs:21,175,232-252 emits `"origin": world_origin(laid)` per gate; QML sends `drawn - origin` (qml/flow_drag.js:138-143, :259). With origin (0,0) keep the field (items also send `origin`, chart.rs:580, 769 where `y: member.band_top` goes to 0) or drop it for both; do not drop it for only one.
- UI/central_edits.rs:80 `world_of_drawn(&laid, gate.place)` (new box saved where the rules draw it now) -> save `gate.place` as is. :100-106 `move_central` unchanged (x, y are world = drawn).
- Tests that pin the old origin: FL/tests_joined.rs:113-135 (origin == LEFT, lanes[0].top + LANE_HEAD), :297-333 (`600 + LEFT, 140 + LANE_HEAD`, lanes[0].inherited_top); the "same place in every view" test stays and gets simpler.

**s1 "Member::band_top, LaneBox, Laid::lanes, Member::lane, CentralGate::lane renamed/deleted"**
- FL/central.rs:68 `CentralGate::lane` -> `mode` (index into `Laid::modes`); :129 `laid.lanes.len()`; :140 `member.lane`; :146, :152, :168 `band_top`; :156 `laid.lanes[lane].mode`; :183 `lay_lane` -> `lay_mode`; :212-217 reads `lane_box.top/height` (deleted by s1).
- Sort key: central.rs:152 `paths.sort_by_key(|p| p.band_top)` (the path number, "1 at top", drawn only) -> the control box's drawn y (contract s1 "central.rs"), ties by the profile's order (stable sort, as rows already come in that order). `Path.band_top` -> use `control.y`. The same key in UI/central_json.rs:92 `drawn.sort_by_key(band_of)` and :298 `band_of` (returns `(lane, band_top)`): must be changed together, else `rows` order and numbers disagree on ties.
- central.rs:355 `centred_top` `.max(first path's band_top)` -> `.max(first path's control y)` (contract). A gate cannot start above its first control now; with negative world points allowed see Q3.
- Doc comments central.rs:3-30, 99-111, 414 ("lane", "band", "never past its lane's last row") rewritten: "mode", "control box's y".

**s1 "delete `limit` and its `settle` argument"** (central.rs)
- :212-217 `limit`; :183 and :360-367 `put(.., limit)`; :396 `own_pause(.., limit)` and its calls :207, :334-336 (`i32::MAX` placeholders, no longer needed); :485-502 `settle(rect, placed, limit)` loses the `y.min(limit - h)` line (:499). The column rule (push down until CLEAR below) stays. Effect: a gate can end below the last row of its paths; nothing clamps it.
- Tests: FL/tests_central.rs:241 (`lanes[lane].top + height - LANE_FOOT`) and :518 ("the lane grew" `laid.lanes == today.lanes`), :370 and :560 (`band_top`), :182-183 (`member.lane, member.band_top`), :210 (`gate.lane == lane`), :434 (`paused.lanes`): rewrite or delete (the "never grows" tests have no meaning).

**s3 "`lanes` -> `modes`; per-lane `bindings`, `central` gone; top-level `bindings`; one `central` list with `mode`"**
- UI/central_json.rs:34 `lanes: HashMap<usize, Vec<Value>>` and :47-51 `lane(lane)` -> one `Vec<Value>` + `all()` (contract allows `of_mode` or flat list with `mode`; flat is simpler). :177 `index` = gate's place in the lane's list -> its place in the flat list. This `index` feeds `gate_json "gate"` (:244) and each binding's `through[].gate` (:209-210), and QML `FlowCentralGate.qml:22` objectName `flowCentralGate:<laneIndex>:kind:device`; the QML tests (test/qml/gremlin_style/tst_flow_central_gates.qml, tst_flow_central_optin.qml, test/behaviour/test_flow_central_gates.py) name these. Add `"mode": gate.mode` to `gate_json` (:239-252).
- :139, :153, :192 `mode_of(gate.lane)` -> `mode_of(gate.mode)` (same mode name text). :138 `joinable_of`, :258-290: `lane_of`/`band_of`/`once(lane, ..)` compare lanes -> compare `member.mode`; `band_of` :294-299 keeps the "binding == start" filter (excludes a parent's start under the inherited chip, 16 S74).
- UI/chart.rs:503-556 builds `lanes_json` and inserts `entry["central"] = central.lane(index)` (:551) and each binding's `through`/`joinable` (:515-524): move to the top-level `bindings` loop (a binding's `through` and `joinable` keys are unchanged) and one top-level `central`. :577 `lane: member.lane` -> `mode`; :861 `"lane": p.lane` -> `"mode"`.
- UI/central_edits.rs:38-48: `chart.json["lanes"]..["bindings"]` -> `chart.json["bindings"]`; `members.get(start)?.lane` + `laid.lanes.get(lane)?.mode` -> `laid.modes[member.mode].mode`. The refusal text "No other path in this mode ..." is already mode-worded.
- QML: qml/flow_central.js:20 `gatesOf(lane, layout, chips)` reads `lane.central` -> takes the list (contract); qml/flow_cull.js:287-345 `visible` makes `central[li]` per lane and tests `rects[li]`; one `made` -> one central list; :335 `_notPassed(central[from.lane], ..)` routes a start's line round the gates it does not pass: with one list it now also avoids other modes' gates (correct, they are in the same plane; check `from.lane !== to.lane` skip :326 goes). :416-428 `hitAt` `L.central` per lane -> one list. qml/FlowLane.qml:31, :110-124 (central Repeater inside the lane, `_lane.canvas.centralLit/centralNote` :103-125) moves with the file to FlowItems.qml; qml/FlowCentralGate.qml:26 `laneIndex`, :37 `window` (lane clip) deleted. qml/FlowCanvas.qml:714 `_canvas.made[index]` one instance.
- XML `<central-box id mode gate device x y>` (FL/joined.rs:11-16, :60-85, :88-108): no change in shape. `mode` stays (it is the mode name, not a band). `x`, `y` meaning changes only per Q1.

**s2 "walk order, first layout pass 1/2, Tidy, `next_row`, `keep_shown`"**
- central.rs runs AFTER `lay_out` (UI/central_json.rs:136 `gather`; also central_edits.rs:78): `Laid::central`, `pause_gates` and the paused `shift_x` do not exist when `lay_out`/`next_row`/`Tidy` run. The contract's `next_row` counts `central` and `pause_gates` (s1 `impl Laid`), but in core callers (arrival_shift, place_control, Tidy's `Taken`) they are empty. See Q2.
- `keep_shown` (one-control view, hover picture): gather only draws a joined gate when 2+ of its mode's paths are drawn (central.rs:189, :200), so a view of one control shows its own gates (same as today). Unchanged; but it now means "view of everything minus the rest", positions equal to the everything view (good for the saved-point test).
- Free control boxes / pending: `gather` skips a start with no entry in `laid.gates` (central.rs:137), so they are never paths. Unchanged.
- `Laid::saved_place` (flow_layout.rs:158-163, `band_top`) is not used for central boxes (they use joined.rs); only the paused `shift_x` rule (central.rs:115-128) matters and stays.

**s5 "imports without bands"**: no central-box code is read or written by an import; imported `<flow-layout>`: `Profile::flow_layout` is a whole element (profile_xml/read.rs:144, write) so an imported profile's central boxes keep their saved points. Block imports of bindings (`arrival_shift`) never carry a central box: the mode name's joined gate then covers the arriving paths if the mode matches (by name), drawn at its saved point. See Q4.

## 2. What stays
- joined.rs: `Joined`, `joined_of`, `read_one`, `element_of`, `add_joined`, `remove_joined`, `set_joined_place`, `rename_joined_mode`/`rename_mode_in_layout` (modes.rs:610 caller), `<central-box>` tag. profile_model/central_boxes.rs (`join_gate`, `split_gate`, `move_joined`, refusal texts): none mention lane/band.
- central.rs: `GateKind`, `GateRow`, `CentralRow`, `POINT_GAP/HEAD/FOOT/FIRST_POINT/CLEAR`, `by_device`, `gate_height`, `gate`, the Mode/Claim/Pause column math (`mode_x = max control x + COLUMN`, `claim_x`, Pause at Claim x + COLUMN :306-309, own Pause at own Claim x + COLUMN :400), the paused action-box shift (:115-128, all `laid.places`, per whole chart, no lane), `centred_top`'s centring, `settle`'s push-down rule.
- undo_record.rs / profile_model undo (`tests_undo/central_boxes.rs`): no lane or band reads (grep). The three named steps in central_edits.rs ("Make a Central Box", "Split into Gates", "Move Central Box") stay.
- Words: binding_summary/central.rs `central_words`, `CentralTop` (mode name text only). QML points/rows/numbers, `routeRound`, `rowPieces`, hit kinds "central"/"centralPoint" (flow_central.js:94-114), flow_drag.js central-move path (:107, :139, :221, :257-259).

## 3. Open questions the contract does not settle (central boxes)
Recommendation first: a, a, a, a, a.

**Q1. What do saved central x,y mean, and what happens to boxes saved by the opt-in?** (they are relative to (LEFT, LANE_HEAD) = (24, 40) today.)
 a) (recommended) drawn point, like items; `world_origin` and the two turns deleted; no migration (unreleased, the shape of `<central-box>` unchanged; a test profile's boxes shift by +24, +40 once).
 b) keep the one turn with origin (LEFT, TOP) so saved numbers stay near today's (shift 16 vertical only).
 c) a migration at read: add (24, 40) when the file has no marker (needs a version flag; not worth it unreleased).

**Q2. Must `next_row`, Tidy's `Taken` and imports count joined central boxes (and Pause/shifted boxes)?** Today `gather` runs after `lay_out` in the UI (needs `gates_in` runtime facts), so core sees none. A joined box at a saved point can then be covered by a new item or tidied block, and `next_row` can land inside it.
 a) (recommended) count only joined boxes that have a saved place, in core: height from the joined list is not known without the paths, so add `central_bottom` to `LayoutInput` (joined boxes' saved y + a rows-based height, computed by one core function `gate_height` shared with central.rs) and let `lay_out` put it in `Taken`/`bottom()`; paused Pause boxes ignored (a Pause box follows its Claim box by one COLUMN, same rows).
 b) leave central boxes out of next_row and Tidy (simple; covered boxes can be moved by the user, they are movable items); say so in the contract.
 c) run `gather` inside `lay_out` (moves `gates_in`/paused facts into core; big change).

**Q3. With no band, may a central box's top go above the first path's control box (or negative)?** Today `centred_top` clamps to the band top (central.rs:355); contract keeps a clamp "to the first path's control y".
 a) (recommended) as the contract: clamp to the first path's control y for an unsaved box; a saved or moved box goes anywhere (negative allowed, contract s2 "any world point").
 b) drop the clamp; the centring decides (a 2-path gate with controls 1 row apart can rise above both).

**Q4. "joins every path in that lane that passes the same gate" (D-16-S70 text; also central_edits.rs doc :3-9, joined.rs:18): what is the lane now?**
 a) (recommended) the mode: every drawn path whose control box's binding belongs to the mode (`Member::mode`), wherever the boxes were moved (contract s1 central.rs effect). Reword the text and doc to "every path of that mode". An imported binding of the same mode name joins it by name (import carries no central box, s5).
 b) only the paths whose control boxes are within one gate-column distance or in one run of rows (spatial): more intuitive when two groups of one mode sit apart, but the gate's `rows` numbering and `settle` assume one block; larger change and no saved id for the group.
 c) the user picks the paths when joining (a selection); changes the opt-in's approved behaviour ("joins every path ..."), would need his word first.

**Q5. A mode's paths can now be far apart vertically: a joined gate spans first..last number (`gate_height` = HEAD + POINT_GAP * n + FOOT, central.rs:430-438), so a tall gate with 2 distant paths is very tall and its lines cross other modes' items.**
 a) (recommended) accept; the person moves it and the box is a movable item; no code.
 b) number paths only by order (as now) but draw the gate only HEAD..2 points and attach lines at the nearest point (changes the 16 S72 look; asks the user).
