# Leaders in the Binding Flow Editor: the five-writer contract (to-do 272 + 271)

Written 2026-12-25 by CONTRACT for the PC lead. Approved feature: to-do 272 (L1-L15) and 271
(L6-L8), pictures `claude/audits/2026-12-25-leaders/leaders-sheet.png` and `leaders-sheet2.png`.
Base: every writer branches from `pf9/breaks` once SAVE (to-do 271's writer) has committed. SAVE
already writes every box as it is (`profile_xml::write`, `a.clone()`), so anything inside a
`<connect>` rides along; nothing below changes SAVE's code.

Words: a **leader** is the drawn line. A leader with both ends on points **is** a connection (the
Run follows it; same id). A leader with a free end is **loose**: it is layout only, the graph,
the Run, the fit checks and `bindings.*` never see it (L6). One id per leader, from the same
generator as connection ids.

## 1. File ownership (each file has one owner)

**CORE** (Rust core: leader data, saved form, model operations, Health)
- `native/crates/core/src/flow.rs` (mod, re-exports; `BoxConnection.look`)
- NEW `native/crates/core/src/flow/leader.rs`, NEW `flow/leader/tests.rs` (types, XML of `<look>` and `<leaders>`, `shift_spines`)
- `flow/xml.rs` (+ `xml/tests.rs`): `connections_of` reads `<look>`; new `set_look`
- `flow/graph.rs` (+ `graph/tests.rs`): carries `look`; loose leaders are not in the graph
- `flow/places.rs` (+ `places/tests.rs`): strip `<look>` (any depth) and the profile's `<leaders>`
- `profile_xml/mod.rs`, `profile_xml/read.rs`, `profile_xml/write.rs`, `profile_xml/tests_v17.rs`
- NEW `profile_model/leader_edit.rs`, NEW `profile_model/tests_leader_edit.rs`; `profile_model/mod.rs` (module line only)
- `profile_model/flow_edit.rs` (delete_boxes also deletes leaders attached to a deleted box), `profile_model/arrival.rs`, `flow_layout/arrival.rs`, `flow_insert/copy.rs` (spines shift with the boxes)
- `doctor_profile.rs` (+ `doctor_profile/tests.rs`): Health line per loose leader
- the other `BoxConnection {` literals (add `look: LeaderLook::default()`): `core/src/bound_unclaimed.rs`, `converter/convert.rs`, `library_contents/canon.rs` (layout is never compared: always default), `profile_model/tests_flow_edit.rs`, `tests_flow_insert.rs`, `tests_undo/mod.rs`, `native/crates/app/src/scripts.rs`, `native/crates/app/src/doctor_checks/profile/tests.rs`, `native/crates/ui/src/action_library_window/how_it_flows.rs`
- core tests for the round trip through `action_library/gflow.rs` (Save as Flow) and `device_pack` (no code change expected: both copy `<connect>` whole; if one drops `<look>`, CORE fixes it there)

**EDITOR** (Rust ui: calls, chart_json, selection, undo steps, Options defaults)
- `native/crates/ui/src/flow_editor_model.rs` (invokables, property)
- NEW `native/crates/ui/src/flow_editor_window/leaders.rs`, NEW `flow_editor_window/tests_leaders.rs`
- NEW `flow_editor_window/leader_defaults.rs` (Options defaults); `flow_editor_window/text_sizes.rs` (`options_json`, `set_option` route the new keys)
- `flow_editor_window.rs` (fields only: held format, selection; the file is at 1,413 lines: keep new code in `leaders.rs`)
- `flow_editor_window/chart.rs`, `chart/dim.rs`, `chart/tests*.rs`, `flow_editor_window/edits.rs`, and the ui tests that read `connections` (`tests.rs`, `tests_central.rs`, `tests_control_values.rs`, `tests_mode_focus.rs`)
- `native/crates/core/src/settings_registry/table/device_mapping_editor.rs` (the six default keys, beside `flow-editor-text-*`)

**CANVAS** (QML drawing and gestures)
- NEW `qml/FlowLeader.qml` (one leader), NEW `qml/flow_leaders.js` (geometry, hit tests, middle of a segment)
- `qml/FlowItems.qml`, `qml/FlowCanvas.qml`, `qml/flow_cull.js` (`pathOf` moves to `flow_leaders.js`), `qml/flow_hit.js`, `qml/flow_drag.js`, `qml/flow_snap.js`, `qml/flow_select.js`, `qml/flow_lights.js`, `qml/FlowCanvasTips.qml`
- `qml/FlowConnection.qml` (stays for row pieces and `LibraryFlowChart.qml`; drop what becomes unused)
- `test/qml/gremlin_style/tst_flow_*.qml` that pin connection drawing, `test/unit/test_flow_names.py`, `test/unit/test_sharp_text.py` (where they read the changed files); NEW `test/qml/gremlin_style/tst_flow_leaders.qml`

**MENUS** (QML/JS menus, ids, keys)
- NEW `qml/flow_leader_actions.js` (every `flowEditor.leader.*`, `select.leader`, `option.leader*` id)
- NEW `qml/flow_leader_menu.js` (the one builder of the rows: Leader, Leader Ends, Outline, Arrowheads; used by both menus)
- NEW `qml/FlowLeaderMenu.qml` (the menu bar's Leader menu)
- `qml/FlowMenuBar.qml` (Leader after Arrange, before Options; Options › Leader Defaults), `qml/FlowCanvasMenu.qml` (leader right-click; box's "Reconnect to This Box"), `qml/flow_actions.js` (remove the replaced ids, read `leaders` in the selection), `qml/FlowKeys.qml`, `qml/FlowShortcuts.qml` (Ctrl+Alt+C / Ctrl+Alt+V)
- `native/crates/app/tests/data/action_ids.txt`, `test/unit/test_flow_editor_ids.py`, `native/crates/ui/src/flow_actions_qml_tests.rs`

**TESTS** (control-API behaviour tests and carry-through)
- NEW `test/behaviour/test_flow_leaders.py`, NEW `test/behaviour/test_flow_leaders_carry.py`
- updates for the replaced ids and the `leaders` key: `test/behaviour/test_binding_flow.py`, `test_flow_edit_in_place.py`, `test_flow_mode_filter.py`, `test_trial9_editor_line.py`, `test_trial9_stage1_fixes.py`, `test_trial9_stage2_lines.py`, `native/crates/app/tests/window_audit_flow.rs`

**SPEC** (docs only): `claude/program-map/16-binding-flow.md` (sections 2-5, 8, 10-12), `claude/glossary.md`, `qml/help/binding_flow_editor.js`, `claude/program-map/README.md` counts.

## 2. Shared shapes

### 2.1 Rust types (CORE, `flow/leader.rs`, re-exported from `flow`)

```rust
pub enum Shape { RightAngle, Straight, Curved }          // default RightAngle (L4)
pub enum Outline { Solid, Dashed, Dotted }               // default Solid
pub enum Head { None, Solid, Hollow }                    // default None
pub struct Spine { pub x: i32, pub y: i32, pub shape: Shape }  // world chart units; `shape` = the segment leaving this spine toward the input end
pub struct LeaderLook {
    pub first: Shape,        // segment 0: from the output end to the first spine (or the input end)
    pub spines: Vec<Spine>,
    pub weight: u8,          // tenths: 8, 11, 15, 20, 25, 30, 40 (the Mapping Editor's Weight list); default 15
    pub color: String,       // "" = the theme's line colour (default); else "#rrggbb"
    pub outline: Outline,
    pub head_start: Head,    // at the output end
    pub head_end: Head,      // at the input end
}                            // derive Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize
pub enum End { Output, Input }
pub enum OutEnd { Point { from: BoxId, point: String }, Free(Place) }   // `point` "out" on a start
pub enum InEnd { Box(BoxId), Free(Place) }
pub struct LooseLeader { pub id: ConnectionId, pub out: OutEnd, pub into: InEnd, pub look: LeaderLook } // at least one end Free
pub struct LookChange { pub weight: Option<u8>, pub color: Option<String>, pub outline: Option<Outline>,
    pub head_start: Option<Head>, pub head_end: Option<Head>, pub swap_heads: bool,
    pub shape: Option<(Option<usize>, Shape)> }  // (Some(segment) | None = all segments, shape)
pub fn shift_spines(element: &mut Element, dx: i32, dy: i32)  // every <look> under element
```
`BoxConnection` gains `pub look: LeaderLook`. `Profile` gains `pub leaders: Vec<LooseLeader>`.
Segments are numbered 0 (leaves the output end), k (leaves spine k-1); a leader has `spines.len() + 1`.

### 2.2 Saved form (format 17, no version change: unreleased)

- Attached leader: `<connect id point to>` as today, plus a `<look>` child only when the look is not the default; inside `<look>` only the attributes that differ from the default, then the spines:
  `<connect id="c4" point="single" to="a7"><look shape="straight" weight="20" color="#ffa500" outline="dashed" head-start="none" head-end="solid"><spine x="420" y="160" shape="right-angle"/></look></connect>`
  (`shape` = `first`; values `right-angle|straight|curved`, `solid|dashed|dotted`, `none|solid|hollow`). A start's `<connect>` carries it the same way.
- Loose leaders: profile section `<leaders>` after `<frames>`, written only when there is one:
  `<leaders><leader id="c9" from="a3" point="double" in-x="610" in-y="350"><look .../></leader></leaders>`
  An attached end writes `from`+`point` (output) or `to` (input); a free end writes `out-x`/`out-y` or `in-x`/`in-y` instead.
- Both are layout: `strip_places` removes every `<look>` and the `<leaders>` section, so a look, spine or loose-leader change makes no History entry, no `profile.diff` line, no Library "differs" (16 S97). Attaching or detaching changes a `<connect>`, so it does.
- What travels: looks travel wherever their `<connect>` travels (Device Pack, Library configuration, Save as Flow, copy/paste, Swap backup, History, Restore). Loose leaders travel only with the whole profile (file, recovery copy, Swap backup, History snapshot, Restore), like frames. Where incoming boxes are shifted (arrival, paste, Insert flow), CORE shifts their spines by the same offset.
- A start written by `write.rs` also when a loose leader leaves it (it has no connection otherwise).

### 2.3 CORE model calls (`ProfileModel`, `leader_edit.rs`) used by EDITOR

| Call | Result | Notes |
|---|---|---|
| `draw_leader(out: OutEnd, into: InEnd, look: LeaderLook, let_go: End, at: Place)` | `Result<Drawn { id, refused: Option<Refusal> }, Refusal>` | both ends on points: `check_connection`; refused → the `let_go` end is made free at `at` and the leader is still made (L5, answer 88 a) |
| `attach_end(id, end: End, box_id, point: Option<&str>, at: Option<Place>)` | `Result<Option<Refusal>, Refusal>` | fit check = `check_connection`; output end with no point: the box's first point that fits; refused → the end is moved free to `at` when given (a drag), else stays (a menu row) |
| `free_end(id, end: End, at: Place)` | `Result<(), Refusal>` | detach (connection becomes loose, `lane_unreached` as `disconnect`) or move a free end |
| `set_look(ids: &[&str], change: &LookChange)` | `Result<(), Refusal>` | works on attached and loose |
| `add_spine(id, segment: usize, at: Place, shape: Shape)` / `move_spine(id, index, at)` / `delete_spine(id, index)` / `clear_spines(ids)` | `Result<usize / (), Refusal>` | add splits `segment`: both halves get `shape` |
| `delete_leaders(ids)` | `Result<(), Refusal>` | attached = `disconnect` (16 S8); loose = removed |
| `loose_leaders()` / `look_of(id)` / `fitting_point(from, to)` | reads | `fitting_point`: first point of `from` that `check_connection` accepts to `to` |

Running (16 S92, S93): anything that adds or removes a `<connect>` refuses with today's
`refuse_running` sentence; looks, spines and loose-only changes work while running.

### 2.4 chart_json (EDITOR writes, CANVAS reads)

`connections` is **replaced** by `leaders` (code reading `connections` is updated by its owner):
```
"leaders": [{ "id": "c4",
  "from": {"box": "a3", "point": "single"} | {"x": 600, "y": 340},
  "to":   {"box": "a7"} | {"x": 610, "y": 350},
  "loose": false, "order": 1 | null, "number": 2 (only with 2+ on the point, as today),
  "loop_back": false, "first": "right-angle",
  "spines": [{"x": 420, "y": 160, "shape": "straight"}],
  "style": {"weight": 15, "color": "", "outline": "solid", "head_start": "none", "head_end": "none"},
  "dim": true (Show Only a Mode, as today) }]
```
Why not finished points: the box points, gate and central-gate offsets and the live places
during a drag are QML's today (`pathOf`), so CANVAS turns ends + spines + shapes into the drawn
path (one owner, `flow_leaders.js`). Rust still grows `bounds` to hold every spine and free end.
`selectionJson`: `{boxes, leaders, spine: {leader, index} | null, frames}` (`connections` gone).
`optionsJson` gains the six default keys (2.6). Hover is QML-only (no Rust state).

### 2.5 EDITOR calls (Q_INVOKABLE, QML name in brackets), control API ids (MENUS declares)

Every call returns "" or the refusal sentence (also set as `refusal` for the status bar).

| Call | Control API id and args | Undo step (kind) |
|---|---|---|
| `draw_leader(args_json)` (`drawLeader`) | `flowEditor.leader.draw {from_box?, from_point?, to_box?, from_x?, from_y?, to_x?, to_y?}`; one box end at least; a refused `to_box` leaves the end free at `to_x, to_y` and returns the sentence | "Draw leader A › single → B" (Wiring) / "Draw leader from A › single" (Move, loose) |
| `detach_leader_end(id, end)` (`detachLeaderEnd`) | `flowEditor.leader.detach {id, end: "output"\|"input"}`; the end lands 40 units off its point | "Detach output end" / "Detach input end" (Wiring) |
| `reconnect_leader_end(id, end, box, point, x, y)` (`reconnectLeaderEnd`) | `flowEditor.leader.reconnect {id, end, box, point?, x?, y?}`; refused with x, y (a drag) → the end is left free there and the sentence returned | "Reconnect leader to B" (Wiring) / "Move leader end" (Move, refused) |
| `move_leader_end(id, end, x, y)` (`moveLeaderEnd`) | `flowEditor.leader.moveEnd {id, end, x, y}` (an attached end dragged to empty map is detached there) | "Move leader end" (Move) or "Detach … end" (Wiring) |
| `add_spine(id, segment, shape, x, y)` (`addSpine`) | `flowEditor.leader.spine.add {id, segment, shape: "straight"\|"curved", x, y}` | "Add spine" (Move) |
| `move_spine(id, index, x, y)` | `flowEditor.leader.spine.move {id, index, x, y}` | "Move spine" (Move) |
| `delete_spine(id, index)` | `flowEditor.leader.spine.delete {id, index}` | "Delete spine" (Move) |
| `clear_spines(ids_json)` | `flowEditor.leader.spine.clear {ids?}` | "Clear all spines" (Move) |
| `set_leader_shape(id, segment, shape)` | `flowEditor.leader.segment {id, segment (-1 = all), shape}` | "Leader shape" (Move) |
| `set_leader_style(ids_json, style_json)` | `flowEditor.leader.style {ids?, weight?, color?, outline?, head_start?, head_end?}` | "Leader color" / "Leader weight" / "Leader outline" / "Arrowheads" (Move) |
| `swap_leader_heads(ids_json)` | `flowEditor.leader.swapHeads {ids?}` | "Swap heads" (Move) |
| `delete_leaders(ids_json)` | `flowEditor.leader.delete {ids?}` (replaces `flowEditor.connection.delete`) | "Delete leader" / "Delete N leaders" (Wiring if any attached, else Move) |
| `select_leader(id, spine)` | `flowEditor.select.leader {id, spine?}` (replaces `flowEditor.select.connection`) | none |
| `copy_leader_format(id)` | `flowEditor.leader.copyFormat {id?}` (Ctrl+Alt+C): weight, color, outline, heads, `first` shape; not spines | none |
| `paste_leader_format(ids_json)` | `flowEditor.leader.pasteFormat {ids?}` (Ctrl+Alt+V) | "Paste format" (Move) |
| `set_option(key, value)` (exists) / `reset_leader_defaults()` | `flowEditor.option.leaderDefault {key, value}`, `flowEditor.option.resetLeaderDefaults` | none (program setting) |

`ids?` defaults to the selected leaders. New property: `leader_format_held` (bool, NOTIFY
changed) for greying Paste Format. `delete_selection` (the existing `flowEditor.delete`, Delete
key): a selected spine → Delete Spine; else the selected boxes and leaders as one step (16 S82).
`flowEditor.connection.add` is **replaced** by `leader.draw` (the drag runs `leader.draw`);
`connection.moveEarlier/moveLater/fromSetup` stay (attached leaders only). EDITOR deletes the
Rust code the replaced ids used (`delete_connection`, `select_connection`). On any leader
gesture EDITOR also saves the drawn place of the leader's end boxes that have none, in the same
step, so they never reflow under its spines (L1). New leaders get the Options defaults stamped
into their look. Arrange (Tidy Everything / Tidy Selection / Align / Distribute) moves boxes
only: spines and free ends stay where the person put them.

Status bar words: the attach refusals are today's `check_connection` sentences unchanged (16 S80,
"Not connected: …"). New: "No leader is named c9." · "That end is already free." · "That leader
has no spine 3." · "Copy a leader's format first." · "Not connected: no point of Double Tap fits
Map to vJoy." · "End boxes have no output point." Menu greying (MENUS): "Select a leader first."

### 2.6 Options defaults (program settings, `global/internal`, nothing in the profile)

`flow-editor-leader-shape` ("right-angle"), `flow-editor-leader-weight` (15),
`flow-editor-leader-color` (""), `flow-editor-leader-outline` ("solid"),
`flow-editor-leader-head-start` ("none"), `flow-editor-leader-head-end` ("none").
Options › Leader Defaults › Shape ›, Weight ›, Color…, Outline ›, Arrowheads › Start/End, Reset Leader Defaults.

### 2.7 Drawing rules (CANVAS)

Right-angle segment = today's elbow (horizontal, vertical at mid x, horizontal); straight = line;
curved = smooth curve through the segment (the Mapping Editor's). Loose leader: dashed and dimmer,
an open ring at each free end, never lit. Loop back (no spines): today's loop route and mark;
with spines the spines rule. Hover: brighter; selected: green with end and spine handles.
Hit order: point, end handle, spine, box, then leader. Drags: from an output point or input point
(draw), an end handle (move/attach/detach), a spine (move); Esc cancels; one call at release.
Snapping (`snapOn`/`snapEntOn`): spines and free ends to the grid and to box points, box edges and
other spines' x/y. End boxes draw no output point.

## 3. Order and seams

All six start at once from `pf9/breaks` after SAVE commits; nobody waits.
- CORE works alone (its tests are core-only). Seam to EDITOR: the calls and types in 2.1-2.3, by name.
- EDITOR writes to 2.3 before CORE lands (same names; the batch build joins them). Seams: chart_json and selection (2.4), calls (2.5), option keys (2.6).
- CANVAS writes against 2.4 using a sample chart_json in `tst_flow_leaders.qml`; it calls only `act(id, args)` with the ids of 2.5 (finish of a draw → `leader.draw`, of an end drag → `leader.reconnect` or `leader.moveEnd`, of a spine drag → `leader.spine.move`). It exposes `canvas.leaderMid(id, segment)` (world point) and `canvas.hoverLeader` for MENUS.
- MENUS declares the ids of 2.5 calling `w.editor.<qmlName>`, builds both menus from `flow_leader_menu.js`, and uses `canvas.leaderMid` for Add Spine's place.
- TESTS writes behaviour tests against the ids of 2.5 and chart_json `leaders`; they run at the batch build.
- SPEC changes page 16 first in the batch (before the commit, rule 2 of change control: the user already approved L1-L15).
One batch build after all five branches merge (rule 5): the whole program, full suites, picture
compare against the two approved sheets.

## 4. Page 16 statements SPEC changes

S1, S2 (a leader may have a free end; only both-ends leaders are connections), S3 (looks and the
`<leaders>` section in the file), S8 (Delete Leader; a loose leader too), S9 (a box's delete takes
leaders attached to it), S20/S81 (numbers and Move Earlier/Later on attached leaders), S21, S57
(menu bar: Leader between Arrange and Options), S61 (the new ids), S68 (per-leader style,
right-angle default), S77 (the leader gestures as wiring or layout steps), S78 (drawing from a
point, free ends, end handles, Esc), S79 (loop back with spines; red preview; refused end left
free), S80 (refusal leaves the end free), S82 (Delete: spine, leaders and boxes), S89, S93
(looks, spines and loose leaders work while running), S96 (stamped places on leader gestures),
S97 (looks and loose leaders skipped in compares), S99 (rows only as a first place), S100
(Tidy moves boxes only), S180, S181 (a flow keeps its leaders' looks, loose leaders don't travel),
S204 (check "open end" wording). New statements: Leader menu items and names (L10, L11), Leader
Ends, Outline, Arrowheads, Options › Leader Defaults (L4), snapping (L12), Copy/Paste Format (L13),
Reconnect to This Box (L14), hover/select/Delete (L15), Health names loose leaders and the Run
ignores them (L6, L7). Glossary: leader, spine, free end, loose leader.

Decided here as small details (the lead reports them): weight list and default 15; color "" =
theme colour; Add Straight/Curved Spine sets both halves; detach lands 40 units off the point;
Reconnect to This Box on a leader with both ends free attaches the end nearer the box; Copy Format
leaves spines out; Tidy keeps spines; loose leaders don't travel in a Device Pack or a flow.

## Addendum A (05:40, the lead's decisions on two seams the box's MENUS raised)
1. `ids` arguments (leader.style, leader.delete, leader.swapHeads, leader.spine.clear, leader.pasteFormat): declared as a STRING, comma-separated "c1,c2" (a JSON array text is also accepted and parsed). TESTS send it that way; EDITOR's invokables take the string and split it. commands.js is not changed.
2. The right-click context CANVAS gives the menus (FlowDrag.menuContext / the canvas's menu call): `{kind: "leader", leader: <id>, segment: <int, optional>, spine: <int, optional>, x: <world x>, y: <world y>}` for a leader (kind "connection" is gone: every line is a leader). EDITOR's select_leader(id, spine) takes -1 for no spine. CANVAS produces exactly this shape; MENUS reads it.

## Addendum B (the lead, on the box's SPEC questions)
1. Copy Format (Ctrl+Alt+C) and Paste Format (Ctrl+Alt+V) are rows at the end of the Leader section in the menu bar Leader menu and the leader right-click menu, as the Mapping Editor shows them (L13: same names and keys; the user: "we dont want users to learn two menus").
2. The Options menu already exists on the base (pf9/t9gripe, the gripe pass; pf9/breaks is cut from it). Menu bar order: File, Edit, View, Insert, Arrange, Leader, Options, Help.
3. MENUS owns test/unit/test_help_binding_flow.py's menu-count update.
