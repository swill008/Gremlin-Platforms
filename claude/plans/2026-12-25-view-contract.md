# View dropdown and Overview ticks: contract (2026-12-25)

CONTRACT4, read-only, 12:18-12:25. The user approved the View design pass in full (2026-12-25,
"approved all": 89 a, 90 a, 91 a pictures, 92 a-99 a; row LG18 of `2026-12-25-leaders-gripes.md`;
design and seams in `2026-12-25-view-dropdown-study.md`; pictures
`claude/audits/2026-12-25-layout/view-sheet.png`). Code read: `E:/RustBuild/wt/pf9-gates3`
`b78f99f9c`. The box's batch (`2026-12-25-next-batch-contract.md`: N-LAYOUT, N-UNBOUND, N-HIT,
N-TESTS) lands first in a catch-up merge; this contract is written on top of it and names its
parts by that contract's names (they are not on the PC yet).

**Base for every writer:** the catch-up merge commit (box batch merged). Worktrees made by hand on
E: from it (never isolation "worktree"; never find/ls -R/grep -r from `/` or a whole drive).
Writers write code and their own unit tests (new files they own) without cargo; one batch build.
Each report says, per new test, why it fails on the base.

---

## 1. File ownership (one owner per file; the named hunks are the only exceptions)

| Writer | Owns (whole file) | Named hunks in another owner's file |
|---|---|---|
| **V-SPEC** (PC) | `claude/program-map/16-binding-flow.md`, `claude/program-map/13-control-api.md`, `claude/program-map/README.md` (counts), `qml/help/binding_flow_editor.js`, `claude/glossary.md` | none |
| **V-CORE-FILTER** (PC) | `core/src/flow_layout.rs`, `core/src/flow_layout/lanes.rs`, `core/src/flow_layout/arrange.rs`, `core/src/flow_layout/order.rs`, `core/src/flow_layout/unbound.rs`, new `core/src/flow_layout/tests_picked.rs` | none |
| **V-CORE-SAVE** (PC) | new `core/src/flow/views.rs`, new `core/src/flow/tests_views.rs`, `core/src/flow.rs` (mod + `pub use`), `core/src/flow/places.rs`, `core/src/flow/places/tests.rs`, `core/src/profile_xml/mod.rs`, `core/src/profile_xml/read.rs`, `core/src/profile_xml/write.rs`, new `core/src/profile_model/views.rs`, new `core/src/profile_model/tests_views.rs`, `core/src/profile_model.rs` (field + mod lines), `core/src/profile_model/load.rs`, `core/src/profile_model/saved.rs` | none |
| **V-UI** (PC) | new `ui/src/flow_editor_window/views.rs`, new `ui/src/flow_editor_window/tests_views.rs`, `ui/src/flow_editor_window.rs`, `ui/src/flow_editor_window/chart.rs`, `status.rs`, `edits.rs`, `frames.rs`, `layouts.rs`, `tests.rs`, `ui/src/flow_editor_model.rs` (bridge declarations + the `step` hunk), new `ui/src/flow_editor_model/views.rs` | none |
| **V-SETUP** (PC) | `ui/src/flow_editor_window/setup.rs`, new `ui/src/flow_editor_window/tests_setup_ticks.rs` | none (V-UI adds its `#[cfg(test)] mod tests_setup_ticks;` line) |
| **V-QML** (box) | new `qml/FlowViewPicker.qml`, new `qml/flow_view_actions.js`, new `test/qml/gremlin_style/tst_flow_view_picker.qml`, `qml/FlowSetupPanel.qml`, `qml/FlowSetupMenu.qml`, `qml/WindowBindingFlowEditor.qml`, `qml/flow_view_memory.js`, `test/qml/gremlin_style/tst_flow_mode_menu.qml`, `test/qml/gremlin_style/tst_flow_text_sizes.qml` | `qml/flow_actions.js`: the `.import` block gets `flow_view_actions.js as ViewActions`; `list(w)`'s `.concat` chain gets `.concat(ViewActions.actions(w, arg, answer))`; the runs of `show.control`, `show.everything` and `setup.select` (today lines 298-340) lose `w.rememberShown(..)` / `w.rememberPick(..)`. Nothing else. |
| **V-TESTS** (box) | new `test/behaviour/test_flow_views.py`, `native/crates/app/tests/data/action_ids.txt`, `test/unit/test_flow_editor_ids.py` | none |

Paths without a prefix are under `native/crates/`. `FlowCanvas.qml` and `FlowMenuBar.qml` are not
touched: the pan is read and set from the window (`canvas.panX/panY`), and the View menu keeps
its rows (their runs change in `flow_actions.js`). No temporary code: nothing here needs a TMP
entry. Code made unused is deleted in the same change: `WindowBindingFlowEditor.qml` `_shown`,
`rememberShown`, `rememberPick`; `flow_view_memory.js`'s `shown`; `View::Everything`.

Left out: no carry-through agent. Views are not in the compared text (2.3), so History, Device
Pack, the Run's copy and recovery copies never hold them; Export and Restore copy the file, so
they carry them.

## 2. Shared shapes (exact)

### 2.1 Core filter (V-CORE-FILTER, `flow_layout.rs`)

```rust
pub enum Shown { Everything, Control { device, control }, Binding { start }, Picked(Picked) }
/// The Overview with some parts unticked: what is HIDDEN (95 a: new parts arrive ticked).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    pub devices: Vec<String>,              // device ids (profile spelling)
    pub controls: Vec<(String, String)>,   // (device, "<input type> <input id>")
    pub modes: Vec<String>,                // mode names
    pub unbound_modes: Vec<String>,        // Unbound's mode groups unticked
}
```
- `lanes::shows(Picked)`: true unless the start's device is in `devices`, `(device,
  control_text)` in `controls`, or its mode in `modes` (devices compared with `normalize_uuid`).
- `arrange::shows_free(shown, device, input_type, input_id, mode)` gains `mode: &str` (callers:
  `arrange.rs:730` passes the free box's mode; `keep_shown`'s closure passes `Item::Free.mode`).
  Picked: the same test as `shows`.
- `unbound::keeps_free(input, device, input_type, input_id, mode)` gains `mode`. Picked:
  `shows_free(..) && input.unbound && !unbound_modes.contains(mode)` (a free control box is an
  unbound item: both its control tick and Unbound's tick govern it). Control: unchanged.
- `LayoutInput.unbound` is now read for `Shown::Control` **and** `Shown::Picked`. `order.rs`'s
  S63 block gets a Picked arm: when `input.unbound`, walk the unbound boxes not drawn whose lane
  mode is in neither `modes` nor `unbound_modes`, heads first, as for Control.
- `lanes::shown_modes`: Picked = Everything's modes minus `modes`. Tidy's anchor (`:556`):
  Picked takes the Control branch. `Shown::Everything`'s fast path is unchanged.

### 2.2 Views (V-CORE-SAVE, `core/src/flow/views.rs`; re-exported from `flow.rs`)

```rust
pub const SECTION: &str = "views";
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hidden { pub devices: Vec<String>, pub controls: Vec<(String, String)>,
                    pub modes: Vec<String>, pub unbound: bool /* Unbound group unticked */,
                    pub unbound_modes: Vec<String> }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewKind { Overview(Hidden), Device { device: String },
                    Control { device: String, control: String } }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewRecord { pub kind: ViewKind, pub zoom: i32, pub pan: (i32, i32),
                        pub select: Vec<String> /* box ids */ }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Views { pub list: Vec<ViewRecord>, pub current: usize }
impl Default for Views   // [Overview(Hidden::default()), zoom 100, pan (0, 0), no select], current 0
impl ViewRecord { pub fn id(&self) -> String }   // "overview" | "<device>/" | "<device>/<control>"
impl Views { pub fn is_default(&self) -> bool }
pub fn views_of(section: Option<&Element>) -> Views;      // tolerant: bad entries dropped,
                                                          // list[0] forced to the Overview,
                                                          // current clamped, duplicates dropped
pub fn views_element(views: &Views) -> Option<Element>;  // None when default
```
**The record:** id, kind (overview/device/control), target (device, control), zoom (percent,
the UI clamps to 16 S102's 10-400), pan (QML's `panX/panY`, rounded), selection (the selected
boxes; leaders, spines and frames are not kept). The list's order is the order opened; the
Overview is always first and is never closed.

**XML** (after `<leaders>`, written only when not default, so a profile with none is written as
it was):
```xml
<views current="1">
  <view kind="overview" zoom="100" x="0" y="0">
    <hide device="{uuid}"/> <hide device="{uuid}" control="button 12"/> <hide mode="Combat"/>
    <hide unbound="all"/> <hide unbound-mode="Default"/> <select id="b3"/>
  </view>
  <view kind="control" device="{uuid}" control="axis 1" zoom="150" x="-40" y="12"><select id="b7"/></view>
  <view kind="device" device="{uuid}" zoom="100" x="0" y="0"/>
</views>
```

### 2.3 The strip/compare rule: views never mark the profile changed (94 a)

There is no exact precedent. The nearest, `keep_first_places`/`keep_room`
(`profile_model/saved.rs:26-67`), re-bases the saved snapshot when the profile was clean; that is
not used, because a view change made while the profile is unsaved would then keep the "*" after
the edits are undone. The rule instead keeps views **out of the compared text**:

1. `Profile` (`profile_xml/mod.rs`) gains `pub views: crate::flow::views::Views` beside
   `frames`/`leaders`; `read.rs` fills it from `<views>`; `write.rs` writes it after `<leaders>`
   when not default. So a file read and written outside a model (Device Pack import, tools) keeps
   them.
2. `ProfileModel` gains `views: Views` (its own field, not in `doc`). `load.rs`, before
   `model.set_saved(text)` (`:150`), moves them out: `model.views = std::mem::take(&mut
   model.doc.views);`. The model's `doc.views` is therefore always default, and `xml_text()` (the
   text compared by `has_unsaved_changes`, recorded by History, written to recovery copies, the
   Run's copy and a Device Pack) never holds `<views>`.
3. `profile_model/views.rs`: `pub fn views(&self) -> &Views` and `pub fn set_views(&mut self,
   views: Views)`. `set_views` never calls `note_edit()`, records no Undo step, sends no notice.
   So `looks_unsaved()` keeps its answer and the title gets no "*", Discard and the quit question
   are not asked, and the recovery timer sees nothing.
4. `save()` (`saved.rs:169`): `let text = self.xml_text();` stays the compared text; the bytes
   written are `self.file_text()`, a new `pub fn file_text(&self) -> String` = `profile_xml::write`
   of `writable()` with `views` set to `self.views` (one more write per Save; Saves are rare).
   `set_saved(text)` and `Saved { before, text, .. }` keep the views-free text, so History never
   holds views.
5. `strip_places` drops a `<profile>`'s `<views>` section, as it drops `<frames>` and
   `<leaders>`, for every compare of **file** texts: `recovery.rs same_but_places` (a recovery
   copy has no views, the saved file has them: without this every reopened profile with views
   would offer its copy), `profile.diff`, the Device Library's same-configuration text.
6. What follows (as approved, "written at the next save"): changes only to views leave the
   profile clean and are lost if it is closed without a Save. V-CORE-SAVE checks that
   File › Save writes a clean profile; if it is skipped when clean, that goes to the lead as a
   question, not a code change.
7. A path that replaces `doc` inside the same model (Undo, History restore as an edit) leaves
   `views` as they are; a new model reads them from its file. Not traced: whether History
   restore makes a new model (then the restored profile opens with the Overview only).

### 2.4 Editor (V-UI): `View`, the funnel, the calls

```rust
// flow_editor_window.rs: Everything becomes the Overview (all 31 sites, tests included)
pub enum View { Overview { hidden: Hidden }, Control { device: String, control: String } } // control "" = device view
impl View { pub fn everything() -> View; pub fn is_everything(&self) -> bool } // Overview, nothing hidden
```
- **One owner:** the views list lives in the model (`ProfileModel::views`); the editor's
  `self.view`, `self.zoom` and `self.selection` are the current record's live copy. No list in the
  editor.
- `views.rs` `pub(crate) fn keep_view(&mut self)`: when the model's `id()` differs from the id the
  editor last loaded from, it **loads** (the current record's kind, zoom, selection; pan goes to
  QML through `viewsJson`) instead of writing; otherwise it writes the live zoom, kept pan and
  `selection.boxes` into the current record with `set_views`, only when they differ. Called by the
  bridge's `step` after `f` (the one funnel every invokable passes) and at the end of `on_notice`
  (`Topic::ProfileChanged` is how another profile is learnt, `flow_editor_window.rs:1273`).
- `shown_of(profile, view)`: Overview with `is_everything()` → `Shown::Everything`; otherwise
  `Shown::Picked(Picked { .. })` from `hidden` (devices and controls in profile spelling);
  Control unchanged. `view_options()` (`layouts.rs`): `unbound` = `!hidden.unbound` while the
  Overview is shown, else `show_unbound()`.
- `shows(device, control)`: Overview = not hidden (device or control); Control as today.

| Bridge (`flow_editor_model.rs`, bodies in `flow_editor_model/views.rs`) | Rust (`views.rs`) | Answers |
|---|---|---|
| `switchView(view: QString, panX: i32, panY: i32) -> QString` | `switch_view(&mut self, view: &str, pan: (i32, i32)) -> String` | "" or refusal (R3) `No open view is called <x>.` |
| `openView(row: QString, panX: i32, panY: i32) -> QString` | `open_view(&mut self, row: &str, pan: (i32, i32)) -> String` | "" or refusal; an open view is switched to, a new one is added at the end |
| `closeView(view: QString) -> QString` | `close_view(&mut self, view: &str) -> String` | "" or `The Overview can't be closed.`; closing the shown view shows the Overview (99 a) |
| `tick(row: QString, state: QString) -> QString` | `tick(&mut self, row: &str, state: &str) -> String` | `state` "on", "off", "" toggles; "" or `No row <x>.` |
| `keepPan(panX: i32, panY: i32)` | `keep_pan(&mut self, pan: (i32, i32))` | none (the window calls it when a pan ends; needed so Save writes the pan) |
| qproperty `viewsJson: QString` (read, notify `changed`) | `views_json(&self) -> String` | below |

`viewsJson`: `{"current": "overview", "serial": 7, "zoom": 100, "panX": 0, "panY": 0, "views":
[{"id": "overview", "kind": "overview", "name": "Overview", "closable": false}, {"id":
"{uuid}/axis 1", "kind": "control", "name": "X Axis", "closable": true}, {"id": "{uuid}/",
"kind": "device", "name": "T.16000M", "closable": true}]}`. `serial` goes up at each switch, open,
close and load; QML applies `panX/panY` only when `serial` changed. A name adds " · <device
name>" when two open views share it.

- Switching writes the given pan and the live zoom/selection into the current record, then loads
  the target's (study 2: `DeviceMapViewState.qml:135-146` pattern).
- `show_control(device, control, mode)` keeps its signature and opens or switches to that
  control's view (S59, S142; press to find with Switch the Map, 97 a, so a moved control's view
  opens at the end). `show_everything()` switches to the Overview and clears `hidden` (98 a); the
  control views stay. `setup_select(row)` only selects (92 a): `setup.selected`, and when that
  control is drawn, its boxes are selected and brought into view as press to find does
  (`Out::Found`). A device row selects only.
- **Tick rules** (rows as 2.6): a device row on removes the device and its controls from
  `hidden`; off adds the device. A group row expands to its controls (all of them, whatever Find
  and the filter show); a group ticked on in a hidden device un-hides the device and hides its
  other controls. `modes` toggles every mode. A tick changes only the Overview record, from any
  view; the map redraws when the Overview is shown.
- Zoom is per view: Reset View (Ctrl+0) and Zoom In/Out change the current record.

### 2.5 Undo

None. Switching, opening, closing, ticks, zoom, pan and selection make no Undo step and no
History entry (94 a), as program options make none.

### 2.6 Setup JSON (V-SETUP, `setup.rs`)

`setup_json(state, source, model, facts, ticks: Option<&Hidden>)` (new last parameter; V-UI
passes `Some(hidden)` only while the Overview is shown). With `Some`:
- top level `"overview": true` (else `false`, and no `"tick"` anywhere) and `"modesTick"`;
- each device (Keyboard and the Logical Device included) `"tick": "on"|"off"|"some"`;
- each group object gains `"id": "<uuid>#<Word>"` (the title before " (n)": Axes, Buttons, Hats)
  and `"tick": "on"|"off"|"some"`, worked out from all its controls;
- each control row and each mode row `"tick": "on"|"off"`;
- N-UNBOUND's `"unbound"` object `"tick"`, and each of its `modes[]` gains `"id":
  "unbound-mode/<mode>"` and `"tick"`. Unbound rows (`unbound/<box>`) and outputs have no tick.

Tick row ids: `<uuid>/`, `<uuid>#<Word>`, `<uuid>/<control text>`, `mode/<name>`, `modes`,
`unbound`, `unbound-mode/<mode>`. (The study wrote `unbound/<mode>`; N-UNBOUND's rows already use
`unbound/<head box id>`, so a mode named like a box id would collide.)

The chart JSON is unchanged.

### 2.7 Control API ids (13 S169, looking: allowed while running; module `flow_view_actions.js`, V-QML)

| Id | Text | Args | Runs |
|---|---|---|---|
| `view.open` | `Open View` | `device` string req. (id or shown name), `control` string opt. (left out: the device view) | `w.editor.openView(row, panX, panY)` after `show_control`'s lookup (`not_found`/`bad_args` as `show.control`) |
| `view.switch` | `Switch View` | `view` string req.: `overview` or a view id | `switchView` |
| `view.close` | `Close View` | `view` string req. | `closeView` |
| `overview.tick` | `Tick in the Overview` | `row` string req. (2.6 ids), `on` bool opt. (left out: toggles) | `tick` |

Kept ids, new meaning: `show.control` opens that control's view; `show.everything` = Overview +
tick all; `setup.select` selects only. The Setup row menu (`FlowSetupMenu.qml`) gets **Open View**
first (picture V2); double-click on a device or control row runs `view.open`.

### 2.8 On-screen words (for the user's words round)

Setup: `View` (label) with the dropdown `Overview` / view names, `×` on each view; row menu
`Open View`. Status bar (S66): Overview with nothing hidden `Showing: everything (3 devices, 2
modes, 80 bindings)` as today; with parts unticked `Showing: Overview (2 devices, 1 mode, 31
bindings)`; nothing ticked `Showing: nothing ticked`; a view as today (`Showing: T.16000M ·
X Axis`). Refusals: `No open view is called <x>.` · `The Overview can't be closed.` ·
`No row <x>.` Action texts: `Switch View`, `Close View`, `Tick in the Overview`. Glossary:
**Overview (Binding Flow Editor)**: the first view in the Setup panel's View dropdown; it shows
the ticked parts of the profile (the word **Overview** already names a Device Library tab, 10
S78: the glossary row must keep both apart). **Control view**: a view of one control's paths (or
a device's, a device view) opened from the Setup tree; it keeps its own zoom, pan and selection.

## 3. Order and seams with the box's batch

1. Catch-up merge first (N-LAYOUT → N-UNBOUND → N-HIT → N-TESTS). Every writer here starts from
   that one commit.
2. V-SPEC starts at once and drafts section 4 for the words round; the lead shows it to the user
   before the batch commit (change control rule 2).
3. The six code writers start together and meet only through section 2's names: V-UI uses
   `Shown::Picked`/`Picked` (V-CORE-FILTER) and `Views`/`Hidden`/`ViewKind`/`ViewRecord`,
   `ProfileModel::views`/`set_views` (V-CORE-SAVE) and `setup_json(.., ticks)` (V-SETUP); V-QML
   uses the bridge names and the JSON in 2.4/2.6; V-TESTS uses the ids in 2.7.
4. Seams on the box's parts: N-LAYOUT's `LayoutInput.unbound` (now also read for Picked),
   `view_options()` (its `unbound` source), `layouts.rs layout_input` (Tidy: `View` rename), the
   bridge (declarations only; bodies in the new file); N-UNBOUND's `keeps_free` (gains `mode` and
   a Picked arm), its `order.rs` block (Picked arm), its `setupJson` `"unbound"` object (ticks and
   mode-group ids), `FlowSetupMenu.qml` rows (Open View first) and its open question 4, which
   becomes: clicking an Unbound row the current view doesn't draw selects it only; the Overview's
   Unbound tick shows it. N-HIT's `WindowBindingFlowEditor.qml` (the pan applied on a `serial`
   change and `keepPan` on a pan end) and `FlowCanvas._runCall` (the answers of the new ids pass
   through it unchanged).
5. Merge order: V-CORE-FILTER → V-CORE-SAVE → V-SETUP → V-UI → V-QML → V-TESTS → V-SPEC. Clippy
   and fmt after each merge (lead). One build, the suites, then the old-code proof of each new
   test against the pre-merge commit.

## 4. Spec statements to change (V-SPEC drafts; nothing is changed before the words round)

Page 16:
- **S55**: the views (each view's zoom, pan and selection, the Overview's ticks, the open
  views and the one shown) are kept in the profile, in its own section, and never mark it changed
  (94 a); panels, widths, filter, Fade Highlights, Show Only a Mode and the grid stay in program
  settings.
- **S59**: Show Only the Picked Control opens (or switches to) that control's view.
- **S62**: the View dropdown at the top of Setup; checkboxes in the Overview only (devices,
  groups, controls, the Logical Device, Keyboard, Modes, Unbound and its mode groups; tri-state;
  outputs none); double-click or the row menu's Open View opens a control or device view (93 a).
- **S63**: a single click selects and brings the control into view when drawn (92 a); the
  Overview shows the ticked parts; new parts arrive ticked (95 a); Show Everything switches to
  the Overview and ticks everything (98 a); the box batch's Unbound words stay.
- **S66**: the status for the Overview (ticked / nothing ticked) and for a view (2.8).
- **S102**: zoom and pan are per view; Reset View resets the current view.
- **S105/S106**: press to find works in the view shown; Switch the Map opens the moved control's
  view at the end of the dropdown (97 a); in the Overview a moved control that is unticked is
  found as "(not shown)".
- **S141** (and **S142**): the window opens showing the profile's current view; a row way in opens
  that row's control view.
- **S346**: Show Only a Mode stays beside the mode ticks: an unticked mode is hidden in the
  Overview; Show Only a Mode dims, in every view (96 a).
- New: the View dropdown (Overview first, then views in the order opened, × on each, the Overview
  can't close, 99 a); the Overview's ticks; a control view and a device view; views saved with
  the profile; decision record **D-16-VIEWS** (89 a-99 a), with 2.3's rule.

Page 13: **S169** gains `view.open`, `view.switch`, `view.close`, `overview.tick`, and the new
meanings of `show.control`, `show.everything`, `setup.select`.

Help (`qml/help/binding_flow_editor.js`): the View dropdown, the Overview ticks, opening and
closing a view. Glossary: **Overview (Binding Flow Editor)** and **Control view** (2.8).
Map sections 2, 3, 4, 5, 10, 11 and README counts for the new files (V-SPEC, from the writers'
reports).
