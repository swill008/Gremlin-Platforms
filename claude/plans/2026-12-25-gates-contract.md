# Gates as leaders, central layout, resizable boxes: the six-writer contract (LG1 + LG3 + L24 gates + LG5)

Written 2026-12-25 by CONTRACT2 for the PC lead. Approved by the user 2026-12-25 ("a": the
design pass and its pictures). Sources: `2026-12-25-leaders-gripes.md` (LG1: 34-44 all a; LG3:
29 a, 30 b, 31 a, 33 a; LG5: 47 a), `2026-12-25-gates-as-boxes-study.md` (sections 1-6), the
pictures `claude/audits/2026-12-25-gates/gates-sheet.png` (G1 central layout, G2 resize, G3 gate
break), the style of `2026-12-25-leaders-contract.md`, and L24's gap (gate text wraps).
Base: every writer branches from `pf9/leaders2` (leaders + WRAP + LEADFIX + ZOOM) once its merge
is committed. Line references are to `pf9/leaders2` at `17204a39b`.

Words: a **gate leader** is the leader from a control into its Mode gate (`into-mode`) or from
its Mode gate into its Claim gate (`into-claim`). It is a leader like any other (35 a): it can be
detached (loose: its free end lands where dropped), reconnected, deleted, styled and given
spines. A binding whose gate leader is not whole is **cut**: the Run follows nothing from it
until it is whole again. The gates themselves stay drawn from the profile (34 a): they are not
stored boxes and still can't be deleted. A **trunk** is the shared vertical line where a central
box's leaders gather on one side (the user's concept picture).

## 1. File ownership (each file has one owner)

Three writers on the PC, three on the box, all at once. Line counts after each file name are
today's; no file may pass 1,500 lines (`test_file_sizes.py`), so new code goes in new files where
marked.

**CORE-DATA** (PC; saved form, ids, gate-leader model calls)
- `native/crates/core/src/flow.rs` (`Size` moves here from `flow_layout`, which re-exports it; new `SavedSize`, `MIN_SIZE`; `FreeControl.size`)
- `flow/items.rs` (`gate_leader_id`, `gate_leader_of`; `is_drawn_only` doc: "can't be deleted, duplicated or edited"; its test)
- NEW `flow/gate_leader.rs` + NEW `flow/gate_leader/tests.rs` (types 2.1, XML of `<gate-leader>`)
- `flow/xml.rs` (+ `xml/tests.rs`): `size_of`, `set_size`; `set_place` and `set_gate_places` KEEP `w`/`h` (today `set_place` rebuilds `<place>`, xml.rs:60-75, and would drop them); gate sizes on `<place gate>`; free control `w`/`h`
- `flow/places.rs` (+ `places/tests.rs`): the strip rule of 2.2
- `profile_xml/{mod,read,write}.rs`, `profile_xml/tests_v17.rs` (Binding fields 2.1)
- `flow_layout/joined.rs` (+ `tests_joined.rs`): `Joined.size`, `w`/`h` on `<central-box>`, `set_joined_size`
- every `Binding {` / `FreeControl {` literal: `app/src/scripts.rs:583`, `core/src/bound_unclaimed.rs:205`, `converter/convert.rs:205` (frozen: default only), `profile_model/flow_edit.rs:69` (that line only), `library_contents/canon.rs:546`, and test literals the compiler finds
- NEW `profile_model/gate_leader_edit.rs` + NEW `profile_model/tests_gate_leader_edit.rs`; `profile_model/mod.rs` (module lines for `gate_leader_edit` AND CORE-LAYOUT's `size_edit`)
- core round-trip tests: Swap backup / Device Pack / History restore keep `<gate-leader>` and sizes (no code change expected; if a path drops them, CORE-DATA fixes it there and says which)

**CORE-RUN** (box; the cut stops the Run, the reason, the claim walk, the child-mode rule, Health)
- `flow/of_profile.rs`, `flow/graph.rs` (+ `graph/tests.rs`): `has_claim_gate`, `gate_cut` (2.7)
- `wiring/graph/build.rs` (+ tests), `wiring/runtime.rs` (only if 38 a needs it), `wiring/path_record.rs`, `wiring/path_record/explain.rs` (`Reason::GateDetached`, `binding.explain`)
- `binding_summary/gates.rs` (claim walk via `covered_by`; Claim presence from `has_claim_gate`), `binding_summary/central.rs` (`holding_gate`)
- `doctor_profile.rs` (+ `doctor_profile/tests.rs`), `health/boxes.rs` (Health line, 44 a)
- the row's red mark (44 a): CORE-RUN finds where the Device Bindings row takes its problem marks; if that file is not in this list it reports the one line for the lead instead of editing it

**CORE-LAYOUT** (PC; sizes in the layout, Tidy, the central concept, gate heights)
- `flow_layout.rs` (`LayoutInput.sizes`, `Laid.sizes`, `sizes_of`, `gate_home` with widths, Tidy), `flow_layout/{arrange,central,order,lanes,arrival}.rs`
- `flow_layout/{tests,tests_central,tests_world,tests_items,tests_loop_backs}.rs`; NEW `flow_layout/tests_sizes.rs`, NEW `flow_layout/tests_central_concept.rs`
- NEW `profile_model/size_edit.rs` + NEW `profile_model/tests_size_edit.rs` (2.3)

**UI-RUST** (box; editor calls, chart JSON, undo steps, control API fields)
- `native/crates/ui/src/flow_editor_model.rs` (invokables of 2.6)
- `flow_editor_window.rs` (fields only; 1,429 lines), NEW `flow_editor_window/sizes.rs` + NEW `tests_sizes.rs`, NEW `flow_editor_window/gate_leaders.rs` + NEW `tests_gate_leaders.rs` (the gate branch; `leaders.rs` at 1,228 lines gets routing lines only)
- `flow_editor_window/{leaders,chart,central_json,central_edits,wraps,box_lines,lights,edits}.rs`, `chart/{dim,tests*}.rs`, and the ui tests that read `heights`, `gates`, `leaders` (`tests.rs`, `tests_central*.rs`, `tests_items.rs`, `tests_box_lines.rs`, `tests_leaders.rs`)
- `ui/src/binding_pages/control_layout/hover.rs` (the row picture draws the break)
- `app/src/shell/bstats_calls.rs` and the `bindings.get` reply (gate leader fields, 2.6)

**QML** (PC; drawing, hit areas, drags, chips, handles)
- `qml/flow_cull.js` (`gatesOf` without `legX`; fold from `gates_fold`; chip rects), `qml/flow_leaders.js` (gate leader ends, `elbow_x`, points spread on sized boxes), `qml/flow_hit.js` (gate in/out points; handle hits), `qml/flow_drag.js` (gate-leader and resize drags), `qml/flow_central.js` (per-path cut, trunks), `qml/flow_values.js` (`neededRows` at the drawn width, gates and central heads)
- `qml/FlowGate.qml` (no leg; wraps; drawn size), `qml/FlowCentralGate.qml` (size, spread points, head rows), `qml/FlowBox.qml` (drawn size; chip text never cut), `qml/FlowItems.qml`, `qml/FlowCanvas.qml` (`_tellRows` also for gates and central boxes), `qml/FlowInheritedChip.qml` (chip text only), NEW `qml/FlowResizeHandles.qml`
- QML tests that pin today's rule (study section 3 list: `tst_flow_chart_marks.qml:154,168`, `tst_flow_central_gates.qml:307`, `tst_flow_canvas.qml:444`, `tst_flow_lane_words.qml:855`, `tst_binding_hover_picture.qml:54,64`, `tst_flow_canvas_zoom.qml` if chips change it); NEW `tst_flow_gate_leaders.qml`, `tst_flow_resize.qml`, `tst_flow_chips.qml`; `test/unit/test_sharp_text.py`, `test_flow_names.py` where they read changed files

**TESTS+SPEC+MENUS** (box; behaviour tests, spec, Help, the two menu rows and ids)
- NEW `test/behaviour/test_flow_gate_leaders.py`, NEW `test_flow_gate_leaders_carry.py`, NEW `test_flow_resize.py`, NEW `test_flow_central_concept.py`; updates in `test_flow_central_gates.py`, `test_flow_central_select.py`, `test_trial9_editor_line.py`, `test_trial9_stage1_fixes.py`
- `qml/FlowCanvasMenu.qml` (Reset Size, first row of a box's menu, then a separator), `qml/FlowMenuBar.qml` (Arrange › Reset All Sizes after Tidy Selection), `qml/flow_actions.js` (the three new ids of 2.6), `native/crates/app/tests/data/action_ids.txt`, `test/unit/test_flow_editor_ids.py`, `native/crates/ui/src/flow_actions_qml_tests.rs`, `test/unit/test_help_binding_flow.py`
- `claude/program-map/16-binding-flow.md`, `04`, `13`, `06` pages (section 4 here; map sections 2-5, 10-12 for every writer's files), `claude/program-map/README.md` counts, `claude/glossary.md`, `qml/help/binding_flow_editor.js`

## 2. Shared shapes

### 2.1 Rust types (CORE-DATA)

```rust
// flow.rs
pub struct Size { pub w: i32, pub h: i32 }   // moved from flow_layout (re-exported there); + Hash, Serialize
/// The size the person gave an item by dragging (31 a): each side its own; None = automatic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct SavedSize { pub w: Option<i32>, pub h: Option<i32> }
impl SavedSize { pub fn is_auto(&self) -> bool }   // both None
pub const MIN_SIZE: Size = Size { w: 40, h: 24 };  // Rust's floor; QML keeps the title's own minimum
// FreeControl gains `pub size: SavedSize`.

// flow/items.rs
pub fn gate_leader_id(start: &str, gate: Gate) -> String;          // "<start>/into-mode", "<start>/into-claim"
pub fn gate_leader_of(id: &str) -> Option<(&str, Gate)>;            // the inverse; None for any other id

// flow/gate_leader.rs (re-exported from flow)
pub enum GateCut { Output(Place), Input(Place), Both { out: Place, into: Place }, Gone }
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct GateLeader { pub cut: Option<GateCut>, pub look: LeaderLook }  // default: whole, default look
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct GateLeaders { pub mode: GateLeader, pub claim: GateLeader }
impl GateLeaders { pub fn get(&self, g: Gate) -> &GateLeader; pub fn get_mut(&mut self, g: Gate) -> &mut GateLeader;
                   pub fn is_whole(&self, g: Gate) -> bool }
pub struct GateSizes { pub mode: SavedSize, pub claim: SavedSize }       // Default; get/set like GatePlaces

// profile_xml::Binding gains, next to `gate_places`:
pub size: crate::flow::SavedSize,
pub gate_sizes: crate::flow::GateSizes,
pub gate_leaders: crate::flow::GateLeaders,
// flow_layout::joined::Joined gains `pub size: SavedSize`.
```

A gate leader's ends in the leader types (no new end types): into Mode = `OutEnd::Point { from:
<start>, point: "out" }` → `InEnd::Box("<start>/mode")`; into Claim = `OutEnd::Point { from:
"<start>/mode", point: "out" }` → `InEnd::Box("<start>/claim")`. A gate's output point is `"out"`.

### 2.2 Saved form (format 17, no version change: unreleased)

- **Sizes** ride on the item's own `<place>` as `w` and/or `h`, each only when the person gave it:
  `<place x="420" y="160" w="240"/>` (box, `<binding>`'s own), `<place gate="claim" x="400" y="0" h="96"/>`,
  `<inputs><place device=… input-type=… input-id=… mode=… x y w h/>` (free control),
  `<central-box id mode gate device? x y w h/>`. No size without a place: a resize stamps the drawn
  place in the same step. Not sizable (decided small detail, below): the inherited chip, frames.
- **Gate leaders**: one child of `<binding>` per gate leader that is cut or has a look, after its
  `<place gate>` elements: `<gate-leader into="claim" cut="input" in-x="610" in-y="350"><look …/></gate-leader>`.
  `cut` = `output|input|both|gone` (absent = whole); a free end writes `out-x`/`out-y` or
  `in-x`/`in-y` as `<leader>` does; `<look>` exactly as `flow::look_element` writes it. A whole
  leader with the default look writes nothing, so every way of making a binding is whole by default.
- **Compare (S97)**: `strip_places` removes every `<place>` (sizes with it), and in `<gate-leader>`
  the `out-x/out-y/in-x/in-y` attributes and `<look>`; then any `<gate-leader>` left with no `cut`.
  So a cut or a rejoin makes a History entry, a `profile.diff` line and a Library "differs"; a
  look, a spine, a free end's move or a size does not.
- **Travel**: `<gate-leader>` and gate sizes are on `<binding>`: Export, Device Library
  configuration, Swap backup, History snapshot and Restore, Device Pack, recovery copy. A box's
  size travels wherever its `<place>` travels and is dropped where its place is. Save as Flow and
  Insert Flow carry no control, so no gates and no cut (unchanged).

### 2.3 Model calls (`ProfileModel`)

CORE-DATA, `gate_leader_edit.rs` (each a Wiring step except the look; Wiring refused while running
with today's `refuse_running` sentence, S92):

| Call | Result | Notes |
|---|---|---|
| `gate_leaders(start) -> Option<&GateLeaders>` | read | None: no such binding |
| `detach_gate_end(start, gate, end: End, at: Place)` | `Result<(), Refusal>` | whole → `Output(at)`/`Input(at)`; `Output`+input end → `Both` |
| `move_gate_end(start, gate, end, at)` | `Result<(), Refusal>` | a free end moves (layout, not compared; runs while running) |
| `rejoin_gate_end(start, gate, end)` | `Result<(), Refusal>` | the free end goes back on its own spot; `Both` → the other end stays free |
| `delete_gate_leader(start, gate)` | `Result<(), Refusal>` | → `Gone` (35 a: the path stays broken until drawn again) |
| `draw_gate_leader(start, gate)` | `Result<(), Refusal>` | only from `Gone`; else "That gate already has its leader." |
| `set_gate_look(start, gate, look: LeaderLook)` | `Result<(), Refusal>` | whole look replaced (UI-RUST applies `LookChange`/spines on a copy); runs while running |

CORE-LAYOUT, `size_edit.rs` (layout only, StepKind::Move, run while running, S93):

| Call | Result | Notes |
|---|---|---|
| `resize_item(id, at: Place, size: SavedSize)` | `Result<(), Refusal>` | `id`: box, start, gate (`<start>/mode`), central (`central/<id>`) or free control id; saves the drawn place and the given sides; a None side stays as saved; clamped to `MIN_SIZE`..`FAR` |
| `reset_sizes(ids: &[&str])` | `Result<usize, Refusal>` | both sides back to automatic; places kept; Ok(0) changes nothing |
| `reset_all_sizes()` | `usize` | every sized item of the profile |
| `flow_layout::sizes_of(profile) -> HashMap<BoxId, SavedSize>` | read | mirrors `places_of` (flow_layout.rs:585), same ids |

### 2.4 Layout (CORE-LAYOUT)

- `LayoutInput` gains `sizes: &HashMap<BoxId, SavedSize>`. `heights` may now also name a gate
  (`<start>/mode|claim`: its wrapped height, L24) and a central box (`central/<id>`: its head's
  height, default `central::HEAD`). `Laid.heights` becomes `Laid.sizes: HashMap<BoxId, Size>`,
  the drawn size of every item that is not `BOX` (UI-RUST updates its readers).
- Drawn size: `w` = saved w, else `BOX.w`; `h` = saved h, else the wrapped height (`heights`), at
  least `BOX.h`. A saved h may be smaller than the lines need: QML cuts the last line with "…".
- Rows and columns: a block's row step is the tallest drawn item of the row (start, its gates,
  boxes) + `UNDER_ROW`; its column step is the widest drawn item of that column + `COLUMN - BOX.w`.
  A gate's home is after its control's drawn right edge (and the Mode gate's) by `COLUMN - BOX.w`.
- Tidy (both) keeps every size and lays out by drawn sizes (33 a); Align/Distribute use drawn sizes.
- **The central concept (29 a; G1)**, `central::arrange_join(input, joined: &[Joined], new: &str)
  -> JoinPlan { central: Vec<(String, Place, Size)>, moved: Vec<(BoxId, Place)> }`, used by Make a
  Central Box, and the same rules draw an unsaved central box:
  - compact: points `POINT_GAP` apart, one per path (Mode), or on the Mode box's numbering when a
    Claim box stands beside it (a path with no Claim gate keeps its empty place, so lines stay
    parallel); height `head + POINT_GAP * n + FOOT`, not the paths' spread (replaces answer 5 a's
    "as tall as they are far apart"). A saved h spreads the points evenly:
    `y_i = top + head + (h - head - FOOT) * (2i + 1) / (2n)`.
  - across: left trunk = the paths' rightmost control right edge + `TRUNK_GAP` (40); Mode box at
    left trunk + 2 × `TRUNK_GAP`; a Claim box of the same paths at the Mode box's right edge +
    2 × `TRUNK_GAP`, same top (straight parallel lines, no trunk between); right trunk = the last
    central box's right edge + 2 × `TRUNK_GAP`; the paths' first boxes at right trunk + `TRUNK_GAP`
    or further right. A side whose far ends are level with its points has no trunk.
  - down: the first central box is centred on its paths' span (first to last control out point),
    never above `TOP`.
  - clear gaps, no line over a box: every item at x ≥ left trunk whose rows lie within the region's
    top-to-bottom moves right by one common dx until the region is clear; `moved` lists them with
    their new places (items with no saved place are stamped), all in the one "Make a Central Box" step.
  - `CentralGate` gains `trunk_left: Option<i32>`, `trunk_right: Option<i32>` (world x), recomputed
    each draw from the current places: the rule's x, kept between the far ends and the box
    (None when there is no room: the leaders draw their own elbows).

### 2.5 Chart JSON (UI-RUST writes, QML reads)

- Each box, start (binding entry) and free control gains `"size": {"w": 240, "h": 56, "saved": true}`
  (`saved`: the person gave it a size; Reset Size enabled). Each binding entry gains
  `"gate_sizes": {"mode": {w, h, saved}, "claim": {…}}`, `"gate_rows": {"mode": 2, "claim": 3}`
  (the rows the chart gave each gate's lines, what `_tellRows` compares against) and
  `"gates_fold": bool` (39 a: true only while both gates are at home, unsized, not joined, and
  both gate leaders whole with the default look).
- Each box and start gains `"chip"` (LG5, 47 a): a start's is the control's full name as its row
  shows it ("Button 12", "X Rotation"); a box's is its short kind and key detail from the row
  chips' words (`summarize_action`), e.g. "Map · vJoy 1 B12". Gates keep their titles; the folded
  chip "Mode · Claim".
- `leaders` gains the gate leaders (a `Gone` one is not listed; `into-claim` not while the path has
  no Claim gate): `{"id": "s1/into-claim", "gate": "claim", "start": "s1", "from": {"box":
  "s1/mode", "point": "out"} | {"x", "y"}, "to": {"box": "s1/claim"} | {"x", "y"}, "loose": bool,
  "cut": "output"|"input"|"both"|null, "first", "spines", "style", "dim"}` (the 2.4 fields of the
  leaders contract). Every leader gains `"elbow_x": int|null`: the x of a right-angle leader's
  first elbow when it enters or leaves a central box at a trunk (null = the middle; spines win).
  A start's own connections keep `from: {"box": <start>, "point": "out"}`; QML starts them at the
  last gate's out point, as today.
- `central[i]` gains `"trunk": {"left": x|null, "right": x|null}`, `"size": {w, h, saved}`,
  `"head_rows": n`; each row gains `"cut": "mode"|"claim"|null` and its line reads
  "4 · not connected" when cut.
- `selectionJson.leaders` may hold gate leader ids.

### 2.6 Editor calls (Q_INVOKABLE, QML name) and control API ids

Gate leaders reuse the leader ids of 16 S367 with their gate ids (UI-RUST routes any id that
`gate_leader_of` accepts to `gate_leaders.rs`):

| Id and args | With a gate leader | Undo step (kind) |
|---|---|---|
| `flowEditor.leader.detach {id, end}` | `detach_gate_end` (lands 40 units off its point) | "Detach output end" / "Detach input end" (Wiring) |
| `flowEditor.leader.moveEnd {id, end, x, y}` | free end: `move_gate_end`; attached: detach there | "Move leader end" (Move) / "Detach … end" (Wiring) |
| `flowEditor.leader.reconnect {id, end, box, point?, x?, y?}` | `box` must be the end's own spot (control `s1` point `out`, or `s1/mode`; input: its own gate); else the refusal, and with x, y the end is left free there | "Reconnect leader to Mode gate" / "… Claim gate" (Wiring) |
| `flowEditor.leader.draw {from_box, from_point?, to_box}` | `s1`·out → `s1/mode`, or `s1/mode`·out → `s1/claim`: `draw_gate_leader`; from the last gate's out (`s1/claim`, or `s1/mode` with no Claim gate) to a box: an ordinary connection from `s1` (`check_connection` unchanged); control or Mode gate to a box past a gate: refused (37 a) | "Draw leader X Axis → Claim gate" (Wiring) |
| `flowEditor.leader.delete {ids?}` | `delete_gate_leader` | "Delete leader" (Wiring) |
| `.style`, `.segment`, `.spine.*`, `.swapHeads`, `.copyFormat`, `.pasteFormat`, `select.leader` | on the gate leader's look (`set_gate_look`) | the leaders contract's names (Move) |
| NEW `flowEditor.box.resize {id, x, y, w?, h?}` → `resize_item(id, x, y, w, h)` (`resizeItem`; -1 = side not given) | — | "Resize Map to vJoy" / "Resize Mode gate" / "Resize Central Box" (Move) |
| NEW `flowEditor.box.resetSize {ids?}` → `reset_sizes(ids)` (`resetSizes`; comma string, leaders Addendum A) | ids default to the selection | "Reset Size" / "Reset 3 Sizes" (Move) |
| NEW `flowEditor.size.resetAll {}` → `reset_all_sizes()` (`resetAllSizes`) | — | "Reset All Sizes" (Move) |
| `flowEditor.measuredRows(json)` (exists) | also takes `<start>/mode`, `<start>/claim`, `central/<id>` | none (view state) |

A press on a control's out point while its Mode leader is whole takes that leader's output end
(36 a; QML sends `leader.moveEnd`/`leader.reconnect` with `s1/into-mode`). One drag of a handle is
one `box.resize` call at release (one Undo step, 31 a); Esc cancels.
`bindings.get` adds `"gate_leaders": {"mode": "whole"|"detached", "claim": "whole"|"detached"|null}`
(null: no Claim gate); `binding.explain` gives the reason of 2.7.

Words (status bar / refusal, exact): "A path goes through its Mode and Claim gates." (37 a) ·
"A control's leader goes into its own Mode gate." · "A Mode gate's leader goes into its own Claim
gate." · "That gate already has its leader." · "This path has no Claim gate." · "That box already
has its normal size." · "Every box already has its normal size." Greying: Reset Size is greyed
when no named item has `saved`; Reset All Sizes when none in the profile.

### 2.7 Run, reason, Health (CORE-RUN)

- `FlowGraph::has_claim_gate(&self, start) -> bool` becomes the one owner of S71's Xbox-only rule
  (gates.rs and `gate_cut` both use it). `FlowGraph::gate_cut(&self, start) -> Option<Gate>`: the
  first gate whose leader is not whole, Mode before Claim; a Claim cut counts only while
  `has_claim_gate` (40 a: it comes back if a vJoy output returns).
- `build.rs`: a cut start builds no links (its boxes are held, not reached: `passing_nothing_on`
  semantics, graph.rs:129-134); it still counts as its mode's own binding for that control, so a
  child mode's cut binding keeps the parent's out (38 a).
- `Reason::GateDetached { gate: Gate }` (serde `"gate_detached"`), words "the leader into its
  Claim gate is detached" (Path row "not run: …", chart "stopped here: …"); `holding_gate` puts it
  on that gate (Mode or Claim). Mode and Claim stop nothing else (43 a); Pause stays a status
  drawing with no leaders (42 a).
- The Claim gate's words walk the path as `covered_by` does, so a cut path still shows its claim.
- Health "Unfinished and loose parts" (44 a; G3's status line): `doctor_profile::cut_gate_lines
  (profile) -> Vec<String>`, one per cut binding: "Button 3: the leader into its Claim gate is
  detached." (no line for a Claim cut while the gate is gone).

### 2.8 Drawing rules (QML)

- Gates draw no leg (`flowGateLeg` goes); gate leaders are drawn by `flow_leaders.js` like every
  leader; a cut one is loose (dashed, dimmer, open ring at its free end, G3).
- Hit order: resize handle (selected item only), point, end handle, spine, item, leader. Gates get
  an in point (left middle) and an out point (right middle); a central box's rows are its points.
- Handles (G2): 8 squares on the selected item's edges and corners; an edge changes one side, a
  corner both; dragging the left/top side moves the place too. The drag stops at the item's
  minimum: its title on one line (title width + padding, one title row); a central box also
  keeps 8 units per point. Snapping as for moves.
- A sized item's points spread evenly along their edge (one point: the middle); an item never
  sized keeps today's spots. Text wraps to the drawn width (`neededRows`), at the chosen Text Sizes.
- Chips (S102, 47 a): one line of the chart's `chip` text, never cut, at the fixed 10 px (L20:
  scale 1/zoom, laid out once per text, not per zoom step); the chip keeps its item's left edge and
  middle and is just wide enough for its text (may be wider or narrower than the box). Closes
  G-16-L20-CUT-CHIPS. The gate chip folds only when `gates_fold`; else each gate is its own chip.
- Trunks: leaders with `elbow_x` draw their vertical at it, so a central box's leaders gather on
  one line (G1).

## 3. Order and seams

All six start at once from `pf9/leaders2`; nobody waits; nobody runs cargo (batch rule).
- CORE-DATA ↔ CORE-RUN: `Binding.gate_leaders`, `GateLeaders::is_whole` by name.
- CORE-DATA ↔ CORE-LAYOUT: `SavedSize`, `size_of`/`set_size`, `Joined.size`, `set_joined_size`.
  CORE-LAYOUT's `size_edit.rs` calls them; CORE-DATA adds its module line.
- CORE-LAYOUT ↔ UI-RUST: `LayoutInput.sizes`, `Laid.sizes`, `arrange_join`/`JoinPlan`,
  `CentralGate.trunk_*`, `heights` for gates and central heads.
- CORE-RUN ↔ UI-RUST: `Reason::GateDetached`, `holding_gate`, `cut_gate_lines`, `has_claim_gate`.
- UI-RUST ↔ QML: chart JSON 2.5 and the calls 2.6. QML writes against a sample chart in its new
  `tst_*.qml` files and calls only `act(id, args)` with the ids of 2.6.
- TESTS+SPEC+MENUS: spec first (the user approved the answers; rule 2 of change control), then the
  menu rows and ids, then behaviour tests against the ids of 2.6 (they run at the batch build):
  cut → press → nothing ran with the reason; rejoin → runs; History entry for a cut, none for a
  look or a size; Undo of each; Swap backup, History restore, Device Pack and Library carry the cut
  and sizes; child-mode cut keeps the parent out; Xbox-only drops the Claim cut; Make a Central Box
  gives trunks, even points and no box in the region; resize → one Undo step, Tidy keeps it, Reset
  All Sizes clears it; chips show full names.
One batch build after all six merge: every program file, full suites and lint, the old-code proof
runs, and the picture compare against `gates-sheet.png` (G1-G3) and the LG5 chips.

## 4. Spec statements to change (TESTS+SPEC+MENUS)

Page 16: S68 (no gate legs; gate leaders drawn as leaders), S70 (the path is control → Mode →
Claim → boxes joined by leaders; the central box laid out by the concept on creation: compact,
trunks, even points, side by side, boxes moved clear), S71 (an Xbox-only path's Claim cut is kept
but unused while the gate is gone), S72 (drop "given connections", keep "can't be deleted"; the
row line "· not connected"), S75 (central Pause gate beside the concept), S77 (gate-leader
detach/rejoin/draw/delete are wiring steps; resize and Reset Size layout steps), S82 (Delete on a
gate leader), S93 (resize, Reset Size, Reset All Sizes run while running), S96 (sizes saved with
the place; a resize stamps the place), S97 (a cut is compared; gate looks, free ends and sizes are
not), S99 (row and column steps from drawn sizes; gate home after the drawn control), S100 (Tidy
keeps sizes), S101 (Align/Distribute by drawn sizes), S102 (chips: full distinguishing name, never
cut, just wide enough; the gate chip folds only when whole), S109 (the new reason words and where
they show), S324 and S371 (text wraps to the drawn width, gates and central heads too; a saved
height cuts with "…"), S57 (Arrange › Reset All Sizes), S61 (the three new ids), S364, S366,
S367, S368 (gate leaders are leaders; `<gate-leader>`; the ids take gate leader ids; `leaders`
lists them with `gate`, `cut`, `elbow_x`). New statements: resize handles on every box (edges and
corners, one Undo per drag, minimum = its title, points spread evenly, text wraps to the width);
Reset Size first in a box's right-click menu; Arrange › Reset All Sizes; the press on a control's
out point takes its Mode leader (36 a); no skipping gates (37 a, the refusal); a cut child binding
is the child's own (38 a); cuts travel with the binding (41 a); Mode and Claim keep reporting only
(43 a). Page 04 S111 (Health names a cut). Page 13 S161 (the new ids). Page 06 S196
(`binding.explain` gives the cut). Glossary: gate leader, cut, trunk, Reset Size. Help: gates and
resizing sections. Gap G-16-L20-CUT-CHIPS closed.

Decided here as small details (the lead reports them; change on the user's word): the inherited
chip and frames are not resized (frames have their own size; the chip is not a box); `w` and `h`
are saved separately (an edge drag sets one side, so the other stays automatic and keeps
wrapping); `MIN_SIZE` 40 × 24 as Rust's floor; `TRUNK_GAP` 40; a detached gate end lands 40 units
off (as leaders); Reset Size acts on the selection when the right-clicked box is in it, else on
that box; a deleted gate leader's Health words are the same "is detached"; a chip keeps its box's
left edge and grows to the right.
