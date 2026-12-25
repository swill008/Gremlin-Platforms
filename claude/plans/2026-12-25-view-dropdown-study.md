# View dropdown and Overview checkboxes: code study (2026-12-25)

VIEW-STUDY, read-only, 12:07-12:12. Approval: LG18, answers 89 a and 90 a
(`2026-12-25-leaders-gripes.md:55`; the user: "lets add tabs, over view which is the entire
system [selected parts the user can pick], and then tabs for the other controls", then
"something in a drop down that shows over view and each item has the controls in it. the user
can select them or unselect them. I would like for it to allways be in a place the user can
see. so the setup panel?"). Code read: `E:/RustBuild/wt/pf9-gates3` at `b78f99f9c` (the
installed build). Seams: `2026-12-25-next-batch-contract.md` (N-LAYOUT, N-UNBOUND, N-HIT).
Code starts after the box's batch is merged, from that one merged base (90 a).

## 1. How the map chooses what it shows today

- **Core filter.** `flow_layout.rs:114` `enum Shown { Everything, Control { device, control },
  Binding { start } }`. `Control` with `control ""` is the device view. Everything is laid out
  once (`lay_out_views`, `flow_layout.rs:414-422`), then `keep_shown` (`:461`) keeps only what
  the shown view's walk reaches. The tests per item are `lanes.rs:76` `shows()` (a binding:
  device + control) and `arrange.rs:740` `shows_free()` (a free control box). Unbound boxes:
  `order.rs:107` walks them all only for `Everything`, and `order.rs:124` (the S63 block,
  rewritten by N-UNBOUND) handles `Control`. Tidy's anchor is `flow_layout.rs:556`.
- **Editor view.** `ui/src/flow_editor_window.rs:121` `enum View { Everything, Control {..} }`
  (one current view, no list). `chart.rs:187` `shown_of` maps it to `Shown`. The view changes in
  `show_control` (`:709`), `show_everything` (`:739`) and `setup_select` (`:760`; **a single
  click on a control or device row switches the map**). `shows()` (`:1418`) feeds press to find
  and the "(not shown)" status. `status.rs:53-78` writes "Showing: …". There are 31 `View::`
  sites in ui (9 in `flow_editor_window.rs`, 4 `chart.rs`, 3 `status.rs`, 2 `frames.rs`,
  1 `edits.rs`, 12 in tests).
- **Zoom, pan and selection.** Zoom is Rust's (`flow_editor_window.rs:261`, `set_zoom` `:789`,
  QML reads `zoomPercent`, `FlowCanvas.qml:68`). Pan is QML only (`FlowCanvas.qml:89-90`
  `panX`/`panY`). Selection is Rust's `Selection` (`:127`). There is one of each, for the
  window, not per view.
- **Kept view.** `qml/flow_view_memory.js` `kept()`/`restore()` stores `{filter,
  fadeHighlights, modeFocus, shown, grid…}` in **program settings** (WindowPlacement tool row
  `binding-flow-editor`, `WindowBindingFlowEditor.qml:299-305`). `shown` is the one control
  shown, put back through `showControl`/`setupSelect`. Zoom and pan are not kept. The spec
  agrees: 16 S55 says "in the program's settings and not in the profile".
- **Setup tree.** `qml/FlowSetupPanel.qml` (328 lines) turns `setupJson` into flat rows
  (`rows`, `:70-114`: device › group › control, then Modes and Outputs headings). It has no
  checkbox and no double-click. `onClicked` → `setup.select` (`:308-311`). During the batch
  the file belongs to N-UNBOUND (Unbound group, new `FlowSetupMenu.qml` right-click menu).

## 2. What the feature needs (proposed design: the cleanest fit, no compatibility code)

**Core: one new `Shown` variant, added beside the others.** No existing variant is reshaped,
so no `LayoutInput {` literal changes and none of the 17 `Shown::Control` sites changes:
```rust
// flow_layout.rs
Picked(Picked),   // the Overview with some parts unticked
pub struct Picked { pub devices: Vec<String>, pub controls: Vec<(String, String)>,
                    pub modes: Vec<String> }   // what is HIDDEN (question 4 a)
```
- `lanes.rs shows()`: a start shows unless its device, its (device, control) or its mode is
  hidden.
- `arrange.rs shows_free()`: the same test for free control boxes. The mode test needs the
  box's lane mode; unproven whether `shows_free`'s callers have it.
- `order.rs`: unbound boxes in Picked follow `input.unbound` (the Overview's Unbound tick) and
  the mode ticks. N-UNBOUND's `unbound.rs keeps_free` and its S63 block get a `Picked` arm.
- Tidy's anchor (`:556`): Picked takes the `Control` branch.
- `shown_of` turns an Overview with nothing hidden into `Shown::Everything`, so today's
  fast path and S63 behaviour stay as they are. A group tick (Axes) is expanded to its
  controls in ui, so core sees only devices, controls and modes.
- Evidence that subsets already work: the device view is a multi-control `Control` and goes
  through the same `keep_shown`.

**UI: a views list in a new file** `ui/src/flow_editor_window/views.rs`.
`flow_editor_window.rs` is at 1435 of 1500 lines (`test_file_sizes.py:17`), so the view
functions move out of it (`show_control`, `show_everything`, `setup_select`, `shows`, about
90 lines):
```rust
pub enum View { Overview { hidden: Hidden }, Control { device, control } } // Everything -> Overview
pub struct Views { list: Vec<ViewRecord>, current: usize }                   // list[0] = Overview
pub struct ViewRecord { view: View, zoom: i32, pan: (i32, i32), selection: Selection }
```
- Switching saves the current zoom, pan and selection into the current record and loads the
  target's. Pan arrives from QML through `switchView(key, panX, panY)` and goes back to QML in
  `viewsJson`, as the Device Mapping Editor does (`DeviceMapViewState.qml:135-146`
  `applyViewToFace`).
- `show_control` keeps its meaning "show one control" and opens or switches to that control's
  view. About 30 Rust test call sites and 6 Python/QML ones therefore keep passing.
- `setup_select` only selects (question 1 a).
- `setup.rs` (N-UNBOUND's file in the batch): each `setupJson` row gains `"tick": "on"|"off"|
  "some"`, and the top level gains `"overview": true|false`, so QML draws checkboxes only in
  the Overview.
- Bridge: `flow_editor_model.rs` is at 1417 lines plus N-LAYOUT's four invokables. Only the
  declarations go there. The bodies go in a new `flow_editor_model/views.rs` (precedent:
  `flow_editor_model/make_flow.rs:3-5`, "an inherent `impl qobject::FlowEditor` block").

**Saving with the profile (89 a): its own section, as frames are.**
- New `core/src/flow/views.rs` (shape + XML, after `flow/frames.rs:1-12`):
  `<views current="1"><view zoom x y><hide device|control|mode|unbound/><select id/></view>
  <view device control zoom x y>…</views>`.
- Hooks: `profile_xml/{mod,read,write}.rs` (one hunk each, beside the FRAMES hooks at
  `mod.rs:277`, `read.rs:191`, `write.rs:80`); `flow/places.rs strip_places` (taken out of
  comparisons, so no History entry and no difference); new `profile_model/views.rs`.
- Unproven: no profile field read here is written without `note_edit()` (guides call it,
  `profile_model/guides.rs:26-31`). Question 3 a needs a field that is saved but never marks
  the profile changed. Also untraced: how the editor learns that another profile was opened
  (`refresh`, `:377`, has no profile-change hook), so a new profile's views can be read in.
- `flow_view_memory.js` loses `shown`. The window's `_shown`, `rememberShown` and
  `rememberPick` (`WindowBindingFlowEditor.qml:256-296`) become unused and are deleted in the
  same change. Filter, fade, mode focus and the grid stay program-wide (S59, S346).

**QML.**
- New `qml/FlowViewPicker.qml`: a ComboBox at the top of the Setup panel, "Overview" first,
  then the open views, each with ×.
- `FlowSetupPanel.qml`: the picker, a checkbox column shown only when `overview`, tri-state on
  devices and groups, `onDoubleClicked` → `view.open`.
- `FlowSetupMenu.qml` (N-UNBOUND's new file): one **Open View** row.
- New `qml/flow_view_actions.js`, plus a 2-line import and concat hunk in `flow_actions.js`, as
  N-LAYOUT does.
- `WindowBindingFlowEditor.qml`: applies the pan on a view switch (N-HIT's file in the batch).

**Control API ids (13 S169, "looking", allowed while running):**
- New: `flowEditor.view.open {device, control?}`, `flowEditor.view.switch {view: "overview" |
  "<device>/<control>"}`, `flowEditor.view.close {view}`, `flowEditor.overview.tick {row, on?}`
  (rows: `<uuid>/`, `<uuid>#Axes`, `<uuid>/<control>`, `mode/<name>`, `unbound`,
  `unbound/<mode>`).
- Kept, with new meaning: `show.control` (opens its view), `show.everything` (question 7),
  `setup.select` (selects only).
- These go in `native/crates/app/tests/data/action_ids.txt` and `test/unit/test_flow_editor_ids.py`.

## 3. Seams with the box's batch (all need the merged base)

| Box writer | Their part | This feature's hunk |
|---|---|---|
| N-LAYOUT | `flow_layout.rs`, every `LayoutInput {` literal, `chart.rs`, bridge, `layouts.rs view_options()` | the new `Shown::Picked` variant (no literal sweep). `view_options()` takes `unbound` from the Overview's Unbound tick while the Overview is shown, otherwise from `show_unbound()`. Bridge declarations only |
| N-UNBOUND | `unbound.rs keeps_free`, `order.rs` S63 block, `setup.rs` "unbound" block, `FlowSetupPanel.qml`, `FlowSetupMenu.qml` | a `Picked` arm in `keeps_free` and in the order block; ticks on the Unbound group and its mode groups; the Open View row. Their open question 4 (click an Unbound row the view doesn't draw → Show Everything) becomes: switch to Overview and tick Unbound |
| N-HIT | `FlowCanvas.qml`, `WindowBindingFlowEditor.qml` | the pan read and written on a view switch (window only, if possible) |
| N-TESTS | page 16/13, Help, glossary, `action_ids.txt` | this feature's statements come in a later words round |

## 4. Spec to change (change control: shown to the user before code)

Page 16:
- S55 (views kept in the profile, not settings: 89 a).
- S59 (Show Only the Picked Control opens its view).
- S62 (the dropdown, the Overview checkboxes, double-click, Open View).
- S63 (picking selects; the Overview is the ticked parts; Show Everything per question 7).
- S66 (the status for the Overview and for a view).
- S102 (zoom and pan per view).
- S105 and S106 (find and switch with views: question 6).
- S141 (opens as left = the profile's current view).
- S346 (interplay with the mode ticks: question 5).
- New statements: the View dropdown; the Overview ticks; a control view; views saved with the
  profile. New decision record D-16-VIEWS (89 a, 90 a).

Page 13: S169's four new ids.

Help and glossary: **Overview**, **control view**.

Tests that pin the old behaviour and must be updated:
- `ui/src/flow_editor_window/tests.rs` (the one `setup_select` switch).
- `test/qml/gremlin_style/tst_flow_mode_menu.qml` (`setup.select` and the kept `shown`).
- `tst_flow_text_sizes.qml` (ViewMemory).
- `test_flow_editor_ids.py`.

## 5. Split for writers (from the merged base; agents write without cargo; one batch build)

| Agent | Where | Files (one owner each) | Size (timings.md) |
|---|---|---|---|
| V-SPEC | PC | page 16/13 statements, D-16-VIEWS, Help, glossary (drafted first, for the words round) | 5-15 min (rough guess; docs agents 2-4 min, Opus contract check 5-15) |
| V-CORE-FILTER | PC | `flow_layout.rs` (variant), `lanes.rs`, `arrange.rs`, `order.rs`, `unbound.rs`, new `tests_picked.rs` | 10-16 min (Opus new shared owner or feature) |
| V-CORE-SAVE | PC | new `flow/views.rs`, `flow.rs` mod line, `profile_xml/{mod,read,write}.rs`, `flow/places.rs`, new `profile_model/views.rs`, new tests | 10-16 min (same kind) |
| V-UI | PC | new `flow_editor_window/views.rs` + `tests_views.rs`, `flow_editor_window.rs`, `chart.rs`, `status.rs`, `edits.rs`, `frames.rs`, `layouts.rs` hunk, bridge declarations + new `flow_editor_model/views.rs`, updates `tests.rs` | 20-30 min (Opus new item kind / design writer) |
| V-SETUP | PC | `setup.rs` ticks + its tests | 3-8 min (agent fix/feature) |
| V-QML | box | new `FlowViewPicker.qml`, `flow_view_actions.js`, `tst_flow_view_picker.qml`; `FlowSetupPanel.qml`, `FlowSetupMenu.qml`, `flow_actions.js` hunk, `WindowBindingFlowEditor.qml`, `flow_view_memory.js`, the two QML tests above | 20-30 min (Opus new item kind) |
| V-TESTS | box | new `test/behaviour/test_flow_views.py`, `action_ids.txt`, `test_flow_editor_ids.py` | 10-16 min (Opus feature) |

Left out: no separate carry-through agent. Views are layout in their own section, like frames:
Export and Restore copy them with the file, and History and comparisons skip them through
`strip_places`. Unproven: whether Device Pack and Library should carry them (assumed not, as
with frames). V-SETUP could be part of V-UI, but it is a separate file, so it runs at the same
time.

**Total (rough; the steps are from timings.md).**
- Writers in parallel: about 20-30 min for the longest one, about 2 times that on the wall with
  a check round (40-60 min).
- Then: contract 10-15 min, merge and compile check 20-45 min, release build after a big merge
  8-15 min, full suites 12-15 min, behaviour suite 2-3 min, live check 11 min.
- **Wall time: about 105-165 min.** Agent time: about 80-140 min.
- Size (rough guess, not measured): about 900 program lines and 1,000 test lines in about 30
  files, 9 of them new.

## 6. Questions for the user (recommended first)

1. **What a single click on a Setup control row does.** Today it switches the map to that
   control (S63).
   - a) It selects the row and, when that control's box is on the current map, selects the box
     and brings it into view. Double-click or Open View opens the control's view.
   - b) It keeps switching (it opens the view at once).
2. **Device views.** Today a device row shows all of that device's controls ("Showing:
   T.16000M (4 controls)").
   - a) Double-click or Open View on a device row opens a device view in the dropdown, the same
     way a control view opens.
   - b) No device views: to see one device, untick the others in the Overview.
3. **How views are saved with the profile.**
   - a) In the profile file in their own section, as frames are (no History, no Undo step).
     Changing views, ticks, zoom, pan or selection never marks the profile changed; they are
     written at the next save.
   - b) In program settings, kept per profile file and saved at once. They do not travel with
     the file.
   - c) In the profile, and every change marks it changed.
4. **New parts.** A device, control, mode or unbound item added later:
   - a) Arrives ticked, so the Overview keeps only what is unticked.
   - b) Arrives unticked (hidden until ticked).
5. **View › Show Only a Mode (S346: the other modes faint)** next to the mode ticks.
   - a) Keep both. An unticked mode is hidden in the Overview; Show Only a Mode dims, in every
     view.
   - b) Remove Show Only a Mode (this removes a feature).
6. **Options › Switch the Map to the Control You Move (S106)** with views.
   - a) The moved control's view is shown. If it isn't open, it opens at the end of the
     dropdown, as a double-click would.
   - b) It switches only to a view that is already open; otherwise the control is found where
     the map is.
7. **Show Everything (View menu, `show.everything`).**
   - a) Switches to the Overview and ticks everything. The control views stay in the dropdown.
   - b) Ticks everything only while the Overview is chosen; from a control view it switches to
     the Overview without changing the ticks.
8. **Closing a view.**
   - a) Each view row in the dropdown has a ×. The Overview can't be closed. Closing the view
     that is shown switches to the Overview.
   - b) Views never close.

Small details the lead may decide and record:
- A view's name adds the device when two open views share a control name ("Button 12 ·
  T.16000M").
- Views are listed in the order they were opened.
- The Logical Device and Keyboard tick like devices; Outputs have no checkbox.
- An Overview with nothing ticked says "Showing: nothing ticked".
