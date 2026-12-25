# Next batch contract: LG12-LG16 + 71 (2026-12-25)

CONTRACT3, read-only, 11:13-11:24. The user approved the batch (2026-12-25, "all approved"; answers
62 a-71 a in `2026-12-25-leaders-gripes.md`; root causes in `2026-12-25-next-cycle-study.md`;
pictures `claude/audits/2026-12-25-layout/layout-sheet.png`). The drop fix (66 a) is in MERGE5,
not here.

**Base for every writer:** pf9/gates2 `2a7e2d8a5` + pf9/f-rust `708f6e3dc` + pf9/f-qml
`94fc2087e`. Make worktrees by hand on E: from that merge (never isolation "worktree"; never
find/ls -R/grep -r from `/` or a whole drive). Agents write code and tests, no cargo; one
batch build. Each writer writes its own unit tests (Rust `tests_*.rs`, QML `tst_*.qml`, in new
files it owns) that fail on the base and says per test why; N-TESTS writes the behaviour tests.

**MERGE5 files** (`qml/flow_actions.js`, `qml/flow_drag.js`, `qml/flow_insert_actions.js`): only
the one hunk named below (N-LAYOUT, `flow_actions.js`); nobody touches the other two.

**Side finding for the lead (MERGE5, not this batch):** the fix pass's Auto-Adjust seam does not
meet. QML calls `w.editor.autoAdjust` and `w.editor.setAutoAdjust(...)`
(pf9-f-qml `qml/flow_actions.js:384-386`, `qml/FlowMenuBar.qml:465-468`), but Rust has no such
property or invokable: the option lives in `optionsJson` / `setOption("flow-editor-auto-adjust", ...)`
(pf9-f-rust `ui/src/flow_editor_window/sizes.rs:259-279`, `text_sizes.rs:190`; the bridge
`flow_editor_model.rs` adds only `invert`). Today the Options row reads unchecked and choosing
it throws a TypeError. The fix is to read `optionsJson` and call `setOption`, which is the
pattern this contract uses for its two new options.

---

## 1. File ownership (one owner per file; named hunks are the only exceptions)

| Writer | Owns (whole file) | Named hunks in another owner's file | Job |
|---|---|---|---|
| **N-HIT** (QML) | `qml/FlowCanvas.qml`, `qml/flow_cull.js`, `qml/flow_hit.js`, `qml/flow_leaders.js`, `qml/FlowBox.qml`, `qml/FlowGate.qml`, `qml/FlowCentralGate.qml`, `qml/WindowBindingFlowEditor.qml`, new `test/qml/gremlin_style/tst_flow_chip_hits.qml` | none | 67 a/68 a: one drawn rectangle per item is what gets hit; below 60% a press on a chip selects or moves it. 71 a: the canvas's one call runner says why a call failed. |
| **N-UNBOUND** (core + UI + Setup QML) | new `core/src/flow_layout/unbound.rs`, new `core/src/flow_layout/tests_unbound.rs`, `core/src/flow_layout/order.rs`, new `ui/src/flow_editor_window/unbound.rs`, new `ui/src/flow_editor_window/tests_unbound.rs`, `ui/src/flow_editor_window/setup.rs`, `ui/src/flow_editor_window/text_sizes.rs`, `core/src/settings_registry/table/device_mapping_editor.rs`, `test/golden_files/settings_registry_expected.json`, `qml/FlowSetupPanel.qml`, new `qml/FlowSetupMenu.qml`, new `qml/flow_unbound_actions.js`, new `test/qml/gremlin_style/tst_flow_setup_unbound.qml` | none | 64 a, 69 a, 70 a: one core definition of unbound; the view filter; the option and its registry rows (**both** new keys); the Setup "Unbound" group; the Setup right-click menu (it shows N-LAYOUT's rows). |
| **N-LAYOUT** (core + UI + menus) | new `core/src/flow_layout/presets.rs`, new `core/src/flow_layout/tests_presets.rs`, `core/src/flow_layout.rs`, `core/src/flow_layout/arrange.rs`, `core/src/flow/frames.rs`, `core/src/profile_model/frames.rs`, every other file with a `LayoutInput {` literal (`flow_layout/{arrival,tests,tests_central,tests_items,tests_loop_backs,tests_sizes,tests_world}.rs`, `device_pack/tests/{arrival,connections}.rs`, `profile_model/{arrival,flow_insert,tests_flow_insert}.rs`, `ui/src/action_library_window/how_it_flows.rs`, `ui/src/binding_pages/control_layout/hover.rs`), `ui/src/flow_editor_window/chart.rs`, `ui/src/flow_editor_window/edits.rs`, `ui/src/flow_editor_window/frames.rs`, `ui/src/flow_editor_window/status.rs`, new `ui/src/flow_editor_window/layouts.rs`, new `ui/src/flow_editor_window/tests_layouts.rs`, `ui/src/flow_editor_model.rs` (bridge), new `qml/flow_layout_actions.js`, new `qml/flow_layout_menu.js`, `qml/FlowCanvasMenu.qml`, `qml/FlowMenuBar.qml`, new `test/qml/gremlin_style/tst_flow_layout_menu.qml` | `qml/flow_actions.js` (MERGE5): the `.import` block (lines 5-10) gets `flow_layout_actions.js as LayoutActions` and `flow_unbound_actions.js as UnboundActions`; the `.concat(...)` chain at the end of `list(w)` gets `.concat(LayoutActions.actions(w, arg, answer))` and `.concat(UnboundActions.actions(w, arg, answer))`. Nothing else. `ui/src/flow_editor_window.rs`: the `mod` list gets `mod layouts; mod unbound; #[cfg(test)] mod tests_layouts; #[cfg(test)] mod tests_unbound;`, and the one `chart::build_with(` call (line ~423) passes `&self.view_options()`. Nothing else (the file is at 1435 of 1500 lines). | 62 a, 63 a, 65 a: Reset Layout, the four layouts, Default Layout; `LayoutInput` gains both new fields at every literal; the bridge gains every new invokable in this batch, N-UNBOUND's and N-HIT's included. |
| **N-TESTS** (tests + docs) | new `test/behaviour/test_next_batch_layout.py`, new `test/behaviour/test_next_batch_unbound.py`, new `test/behaviour/test_next_batch_chips.py`, `native/crates/app/tests/data/action_ids.txt`, `test/unit/test_flow_editor_ids.py`, `claude/program-map/` pages 16 and 13 (section 8 statements, sections 2, 3, 4, 5, 10, 11, README counts), `qml/help/binding_flow_editor.js`, `claude/glossary.md` | none | Behaviour tests on the real program for all of it, 71 included. Spec statements, Help and glossary go to the user's words round **before** commit (change control). |

Left out: no fifth writer. The core layout input (`flow_layout.rs`, every `LayoutInput {` literal,
`chart.rs`) has one owner (N-LAYOUT), because both features add a field to the same struct. That
is why N-UNBOUND's view flag is a `LayoutInput` field and not a `Shown::Control` field. The study
suggested `Shown::Control`, but that would put two writers in `arrange.rs`, `lanes.rs`,
`flow_layout.rs` and five test files. Both registry rows go to N-UNBOUND for the same reason: two
rows in one table.

## 2. Shared shapes (spell them exactly)

### 2.1 Program options (registry: section `global`, group `internal`, `expose: false`; read and written with `optionsJson` / `setOption(key, jsonText)`, never as a qproperty)

| Key | Type | Default | Registry description | Read by |
|---|---|---|---|---|
| `flow-editor-show-unbound` | Bool | `true` | `Binding Flow Editor: Options › Show Unbound Items (the view of one control and the device view also show every item no binding reaches).` | `FlowEditor::show_unbound(&self) -> bool` (unbound.rs; `true` when unreadable) |
| `flow-editor-default-layout` | Selection, `{"valid_options": ["left-to-right", "top-to-bottom", "bands-by-mode", "bands-by-device"]}` | `"left-to-right"` | `Binding Flow Editor: Options › Default Layout (the shape new items are laid out in, and what Reset Layout and Tidy return to).` | `FlowEditor::default_layout(&self) -> Preset` (layouts.rs; `LeftToRight` when unreadable) |

`text_sizes.rs` (N-UNBOUND) dispatches both keys in `set_option`:
`unbound::SHOW_UNBOUND → self.set_show_unbound(&value)` and
`layouts::DEFAULT_LAYOUT → self.set_default_layout(&value)`. `options_json` calls
`self.unbound_options(&mut out)` and `self.layout_options(&mut out)`. Each is
`pub(super) fn (&mut self, &Value) -> String` or `(&self, &mut Map<String, Value>)`, written by
the file's owner.

### 2.2 Core (Rust)

```rust
// flow_layout/presets.rs (N-LAYOUT); re-exported from flow_layout.rs as `pub use presets::Preset;`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preset { #[default] LeftToRight, TopToBottom, BandsByMode, BandsByDevice }
impl Preset { pub fn key(self) -> &'static str; pub fn of_key(key: &str) -> Option<Preset>; }
// the keys are the option values above: "left-to-right", ...
pub struct Band { pub label: String, pub band: BandKind, pub rect: (i32, i32, i32, i32) } // x, y, w, h
pub enum BandKind { Mode, Device }
pub fn lay_out_preset(input: &LayoutInput, which: Option<&[&str]>) -> (Vec<(BoxId, Place)>, Vec<Band>);
//   Tidy's walk in `input.preset`'s shape; `which` None = what the view shows. Bands only for the two Bands presets.

// flow_layout.rs (N-LAYOUT): two new LayoutInput fields
pub struct LayoutInput<'a> { ...today's..., pub preset: Preset, pub unbound: bool }
//   `unbound`: read only when `shown` is `Shown::Control` (the view of one control and the device view).
//   `preset`: arrange::place lays out items with no place in its shape (TopToBottom: control on top, depth going down,
//   each way out a new column, blocks side by side to the right; both Bands: as LeftToRight). `tidy` follows it.
//   Every literal outside chart.rs / layouts.rs passes `preset: Preset::LeftToRight, unbound: false`.
// keep_shown's `laid.free.retain` closure calls `unbound::keeps_free(input, device, input_type, input_id)`.

// flow_layout/unbound.rs (N-UNBOUND): the one definition of unbound (69 a, 64 a)
pub struct Unbound { pub boxes: Vec<BoxId>, pub free: Vec<BoxId> } // graph order; free control box item ids
pub fn unbound(graph: &FlowGraph, doc: &Profile) -> Unbound;      // boxes: graph.starts_reaching(id) empty
pub fn groups(graph: &FlowGraph, unbound: &Unbound) -> Vec<Vec<BoxId>>; // connected unbound boxes, head first
pub(super) fn keeps_free(input: &LayoutInput, device: &str, input_type: &str, input_id: &str) -> bool;
//   input.unbound || arrange::shows_free(&input.shown, device, input_type, input_id)
// order.rs: the S63 block (today's lines 120-141) becomes: when Shown::Control and input.unbound, walk every
//   unbound box not yet drawn, heads (no ins) first, then the rest (loops), into its lane mode's rest (index 0 when
//   the lane's mode isn't shown). When !input.unbound, nothing is added (69 a: only the control's paths and kept_by).

// core/src/flow/frames.rs + profile_model/frames.rs (N-LAYOUT): Frame gains `pub band: Option<BandKind>`,
//   saved as `<frame band="mode|device">`; add_frame takes `band: Option<BandKind>` (one new last parameter).
```

### 2.3 Editor calls (Rust `FlowEditor`, bridge names in camelCase; all in `flow_editor_model.rs`, N-LAYOUT)

| Bridge invokable | Rust (owner, file) | Answers |
|---|---|---|
| `applyLayout(preset: QString, scope: QString) -> QString` | `apply_layout(&mut self, preset: &str, scope: &str) -> String` (N-LAYOUT, layouts.rs) | "" done, else a refusal sentence (R3) |
| `resetLayout(scope: QString) -> QString` | `reset_layout(&mut self, scope: &str) -> String` (N-LAYOUT, layouts.rs) | same |
| `showUnboundItem(id: QString) -> QString` | `show_unbound_item(&mut self, id: &str) -> String` (N-UNBOUND, unbound.rs) | same |
| `sayRefusal(sentence: QString) -> QString` | `say_refusal(&mut self, sentence: &str) -> String` (N-LAYOUT, status.rs: `self.refuse(..)`, answers "") | "" |

Other Rust seams: `FlowEditor::view_options(&self) -> chart::ViewOptions` (layouts.rs) builds
`chart::ViewOptions { unbound: self.show_unbound(), preset: self.default_layout() }`.
`chart::ViewOptions` is defined in chart.rs and passed down `build_with` → `lay_out_graph` →
the `LayoutInput` literal. `chart::lay_out(model, view)` and the other read-only callers use
`ViewOptions::default()` (`unbound: false`, `LeftToRight`). `shown_of` is unchanged. The Tidy
input builder moves from `edits.rs` (lines ~1050-1080) into `layouts.rs`
`fn layout_input(...)`, so Tidy, the layouts and Reset Layout build the input once.

**Scope** (the `scope` text, JSON; Rust resolves it in `layouts.rs`, `fn scope_ids(&self, scope) -> Result<Vec<BoxId>, String>`):
`""` = the selection when there is one, else everything (Arrange menu) · `{"all":true}` ·
`{"box":"b3"}` = that box's control's paths (every start reaching it; an unbound box: its
`unbound::groups` group) · `{"ids":["b1","b2"]}` = exactly these (Setup Unbound rows) ·
`{"controls":["<device uuid>/<control text>", ...]}` (a Setup control, or a group such as Axes) ·
`{"device":"<uuid>"}` (a Setup device row).

**Reset Layout** (62 a), one Undo step (`StepKind::Move`, works while the profile runs, 16 S93):
inside one `self.edit` closure it calls `reset_sizes(scope)`, then `clear_spines` (the leaders
with both ends in scope), then removes the scope's `band` frames, then writes
`lay_out_preset` with `preset = default_layout()` and the scope's sizes treated as automatic.
Leader styles and connections stay. A layout (63 a) does the same, but keeps sizes and spines
(33 a) and uses the preset it is given.

**Undo labels:** `Reset Layout` · `Layout: Left to Right` · `Layout: Top to Bottom` ·
`Layout: Bands by Mode` · `Layout: Bands by Device`. Options make no Undo step (program options).

### 2.4 Declared actions = control API ids (each `flowEditor.<id>`; R3 answers)

| Id | Text | Args | Module (owner) |
|---|---|---|---|
| `layout.apply` | `Layout` | `preset` string req. (one of the four keys), `scope` string opt. (JSON above) | `flow_layout_actions.js` (N-LAYOUT) |
| `layout.reset` | `Reset Layout` | `scope` string opt. | same |
| `option.defaultLayout` | `Default Layout` | `preset` string req.; `checked` is the current key | same |
| `option.showUnbound` | `Show Unbound Items` | `on` bool opt. (as `option.followSwitch`; left out, it toggles) | `flow_unbound_actions.js` (N-UNBOUND) |
| `unbound.show` | `Show on Map` | `id` string req.: a Setup Unbound row id (`unbound/<head box id>`) or a box id | same |

The Setup row's Delete runs `unbound.show {id}` then the existing `delete`, so it is one Undo
step and needs no new delete path. Module signature, as `flow_leader_actions.js` has it:
`function actions(w, arg, answer)`, which returns a list of `Menus.Commands` actions. Each run
only calls the editor invokable and answers with what it gives.

### 2.5 JSON fields

- `optionsJson`: `"flow-editor-show-unbound": true`, `"flow-editor-default-layout": "left-to-right"`.
- `setupJson` (setup.rs, N-UNBOUND) adds `"unbound": {"title": "Unbound (5)", "modes": [{"mode": "Default", "title": "Default (3)", "rows": [{"id": "unbound/b7", "kind": "box"|"flow"|"control", "name": "<row words>", "boxes": ["b7", ...]}]}]}`. It is left out when nothing is unbound. The group is drawn last, after Outputs.
- Chart `frames[]` (frames.rs, N-LAYOUT) adds `"band": ""|"mode"|"device"`.
- QML menu rows (`flow_layout_menu.js`, N-LAYOUT): `function rows(w, scope)` returns
  `[{text: "Layout", sub: [{text, preset}]}, {text: "Reset Layout"}]`, each row with
  `enabled`/`reason`. Both `FlowCanvasMenu.qml` (N-LAYOUT) and `FlowSetupMenu.qml` (N-UNBOUND)
  render it. The map passes `{"all":true}` on empty map, `{"box":id}` on a box, and `""` (the
  selection) when the clicked item is in a selection of 2 or more. The Setup tree passes
  `controls`/`device`/`ids` by the row clicked.

### 2.6 Hit owner (N-HIT; the chip threshold stays `flow_zoom.js isChip`, read as the canvas's `chips`)

- `FlowCanvas._baseHit` calls `Cull.hitAt(made, lineLayout, zoom, wx, wy, chips)`. `lineLayout`
  is the fix pass's `Values.withChips` layout, so `Values.leftOf`/`widthOf` give the drawn chip.
- `flow_cull.js hitAt/_hitAt(..., chips)`: when `chips`, skip `Hit.pointAt`, `Hit.inPointAt`,
  `Hit.gatePointAt` and a central box's point parts. `Hit.nodeAt` (flow_hit.js:125) and
  `Hit.gateAt` (:217) test `leftOf..leftOf+widthOf` of the layout given.
- `flow_leaders.js hitOver(base, lines, sel, zoom, wx, wy, chips)` (:305): when `chips` and `base`
  is a box, start, gate, central box or chip, it answers `base`, so no end handle, spine handle or
  line takes a press over a chip. Elsewhere it works as today.
- `FlowBox`/`FlowGate`/`FlowCentralGate`: points (dots) are drawn only when `!canvas.chips`.
- Rust `select_area` keeps full rectangles (the study: a band that touches only a chip's overflow is missed; accepted).
- 71: `run(id, args)` and `_runCall(call)` return the answer. When the answer is `{error}` or
  `{actionRefused, reason}`, the canvas calls `say(sentence)`. `say` is a new function property
  beside `act`; `WindowBindingFlowEditor.qml:488` sets it to `_win.editor.sayRefusal(text)`.
  `dropAt` answers `false` for such an answer. A disabled action (runOwn answers `undefined`)
  says nothing. Owner: `FlowCanvas._runCall`, which carries every gesture's answer.

## 3. Order and seams

1. All four start at once from the base. N-LAYOUT and N-UNBOUND call each other only through
   the names in section 2 (`show_unbound`, `set_show_unbound`, `unbound_options`,
   `keeps_free`, `unbound`/`groups` ← → `Preset`, `LayoutInput.{preset, unbound}`,
   `default_layout`, `set_default_layout`, `layout_options`, `view_options`,
   `flow_layout_menu.js rows`). N-HIT needs only `sayRefusal` from N-LAYOUT. N-TESTS writes to
   the ids and words here, and its tests fail on the base for want of them.
2. N-LAYOUT's `flow_actions.js` hunk is written **after MERGE5 lands** on its branch (rebase onto
   the merged commit first), or, if MERGE5 is not in yet, as the last commit of the branch so the
   batch builder can redo it by hand (four lines).
3. Batch merge order: N-LAYOUT (struct fields, bridge, chart plumbing) → N-UNBOUND → N-HIT →
   N-TESTS. Clippy and fmt after each merge (lead). Then one build, the suites, and the old-code
   proof for each new test against the pre-merge commit.
4. Spec and words: N-TESTS drafts the section 8 statements (16: S63 rewrite; new statements
   beside S62 (Setup Unbound group), S100 (Reset Layout, Layout ›, Tidy follows Default Layout),
   S102 (a press on a chip below 60%), S106 (Show Unbound Items), S80 (a failed gesture says
   why); 13: the five new control API ids), the Help paragraphs and the glossary row. The lead
   shows them to the user before the commit (change control rule 2).

### New on-screen words (for the user's words round)

Menus: `Reset Layout` · `Layout ›` `Left to Right` / `Top to Bottom` / `Bands by Mode` / `Bands by Device`
(Arrange, the map menu, the Setup menu) · Options: `Show Unbound Items`, `Default Layout ›` (the
same four) · Setup: `Unbound (N)`, `<mode> (N)`, rows, row menu `Show on Map` / `Delete` /
`Layout ›` / `Reset Layout`. Refusals: `There's nothing to lay out here.` ·
`There's no layout called <x>.` · `flow-editor-default-layout is one of left-to-right,
top-to-bottom, bands-by-mode, bands-by-device.` · `flow-editor-show-unbound is true or false.` ·
`No unbound item is called <id>.` Glossary: **Unbound item**: an item on the Binding Flow
Editor's map that no binding reaches (a box or flow joined to no control, a box detached from its
control, a loop with no way in, a control box with no binding yet).

### Questions the contract could not settle (recommended a; writers build a unless the user says otherwise)

1. **Bands frames.** Picture L1 draws each band as a titled frame.
   - a) Each band is an ordinary labelled frame (renamable, movable, deletable) marked `band`. A
     later layout or Reset Layout of the same scope replaces the marked frames.
   - b) A frame the person keeps. A layout adds frames and never removes any.
2. **Default Layout for new items.** 63 a says "new items + what Reset Layout returns to". The
   picture caption says "new maps start this way".
   - a) New items with no place are laid out in the preset's shape. Top to Bottom adds a column
     at the right. With either Bands preset, a new item goes in Left to Right rows below
     everything and joins its band at the next Layout or Reset Layout. Tidy follows the Default
     Layout as well.
   - b) Default Layout sets only what Reset Layout returns to. New items and Tidy stay Left to
     Right.
3. **Name of a Setup Unbound row for a dropped flow.** The profile does not keep the library
   flow's name (`profile_model/flow_insert.rs` writes none).
   - a) Each connected group of unbound boxes is one row, named by its first box's shown name and
     its box count, e.g. "Short press (3 boxes)".
   - b) The insert saves the flow's name on its boxes, so the row reads "Short / long press
     (3 boxes)" (a new saved attribute).
4. **Clicking a Setup Unbound row for an item the current view doesn't draw** (Show Unbound
   Items off).
   - a) The map switches to Show Everything, then selects the item and zooms to it.
   - b) It selects the item without switching.
5. **A drop with Show Unbound Items off in the view of one control.** Under 69 a the new box is
   made but not drawn.
   - a) The status bar says `Added as an unbound item; Options › Show Unbound Items shows it.`
   - b) Nothing is said.
