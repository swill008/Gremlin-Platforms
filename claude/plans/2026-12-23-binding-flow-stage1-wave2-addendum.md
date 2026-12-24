# BINDING-FLOW Stage 1: the wave 2 addendum

Written by ADD-INTEGRATE (Opus, read only apart from this file) on 2026-12-23, 20:54-21:14, out of the three cluster
addenda written 20:26-20:55 (ADD-A-editor: EDBACK, EDFRAME, EDCANVAS, CONTROLBOX, CONVWIN; ADD-B-forms: FORMS-A,
FORMS-B, FORMS-QML; ADD-C-pages: ROWS-RUST, ROWS-QML, ROWS-BRIDGE, PAGEBACK, API, APPREAD, OSC, SHELL), the lead's
decisions (`LEAD-CHECK.md`, `WAVE1-PC-BLOCKERS.md`, `LATE-WAVE2-ITEMS.md`, `WAVE1-MERGE-REPORT.md`,
`WAVE2-COMPILE-LIST.md`) and the code. It extends the build contract
`claude/plans/2026-12-23-binding-flow-stage1-contract.md` as of fix round 3 (5f9b230a8) for the 16 wave 2 writer
groups. Every fact the writers need from the three cluster files is copied here, so those scratch copies can go.

Fixed by ADD-FIX (Opus, read only apart from this file) on 2026-12-23, 21:32-21:51, from two reviews: ADD-CHECK (5
blockers, 13 should-fix, 11 nits) and ADD-COMPLETE (27 missing LEAD items, 2 new USER questions). Every blocker,
should-fix and nit is applied at its place in this file; the reviews' items not taken, each with its reason, are listed
in section 9. The answers taken overnight are recorded at the top of section 7. Lines that ADD-FIX added or changed
were read on `bf/stage1` at 7366f2c86 (fix-actions, fix-convert and the checkpoint B fixture work merged since
71faaeb15).

## 1. How to read

- **LEAD**: decided here (names, signatures, data shapes, QML members, file owners, merge order, test places). Code it.
- **USER n**: question n of section 7, not decided by the lead. Questions 1-15 are answered or taken overnight (the
  top of section 7): code their a) branch. Question 16 is open: section 8 says what waits for it and what can be
  written meanwhile. Code the part that does not depend on it first.
- Where this file and the contract differ for a wave 2 group, this file wins. Each replaced contract text is named
  "(replaces 3.x: …)". The contract's section 1 rules are unchanged and go into every brief.
- Signatures marked "real" were read on `bf/stage1` at 71faaeb15 (ADD-FIX's lines at 7366f2c86) (waves 0 and 1 merged, f1c117c45, plus the wave 1
  fix rounds) or on `mem/tools` for `qml/`, `theme/` and `action_plugins/` (no wave 1 branch touched them). Everything
  else is new and exact. Paths as in the contract: `core/`, `actions/`, `app/`, `ui/` = `native/crates/<crate>/src/`,
  `N` = `native/crates`.
- Section 3 is the one list of names shared across groups. A group uses the exact text; a name that is not there is
  the group's own choice.
- Where two clusters proposed different text for one name, the choice and its reason are given once, at the name, as
  "(integrated: …)".

### 1.1 Rules every wave 2 group follows (LEAD)

- **R1, QML spelling.** Every cxx-qt bridge here uses `#[auto_cxx_name]` (as `ui/log_files_model.rs:22`), so QML sees
  camel case: `chart_json` is `chartJson`, `show_control` is `showControl`. The Rust names below are snake case; QML
  writers use the camel-case form.
- **R2, one path per gesture.** Every gesture on the canvas, the panels, the menus and the box dialog runs its
  declared id through the window's `act(id, args)` (`Commands.runOwn`, as `qml/ShortcutsWindow.qml:63-66`). QML calls
  no profile-changing invokable except inside an id's `run`. Reads (`checkConnection`, `checkInsert`, `laneTitle`,
  `gateDevice`, `insertMenu`, `panelState`, `boxNamed`) and `pressFound` (hardware, no person's control) are called directly.
- **R3, refusals.** A refusing invokable returns its sentence (or `{"refused": "<sentence>"}` where it answers JSON)
  and also sets the editor's `refusal` (16 S80). The declared action's `run` answers a refusal with
  `Commands.refused(sentence)` (new, FORMS-QML, section 3), which `action.run` answers as `{ran: false, reason}`
  (13 S173, S164). A profile-changing id (13 S175's list) is `enabled: false` with "The profile is running." while
  the profile is running; `flowEditor.undo` and `flowEditor.redo` also follow `can_undo` / `can_redo` and
  `settings_open` (greyed while a settings dialog is open, 16 S84), and while running `flowEditor.undo` is enabled only
  when the newest step is a move (16 S93, 13 S168). Every other id stays enabled while running.
- **R4, drawn and saved places.** Every `place`, lane `top` and size in `chart_json` is a drawn place in chart units:
  LAYOUT's `Laid` coordinates, lanes stacked by their full heights. Every x, y that QML sends for a point that has no
  box yet (`add_box`, `insert_item`, `select_area`, a drop) is a drawn place in the same units, after QML undoes its
  own lane scroll. Rust turns a drawn place into the saved one with the real
  `Laid::saved_place(&self, id: &str, drawn: Place) -> Option<Place>` (`core/flow_layout.rs:131`) of the chart it last
  built. A new box (a drop, Insert on empty chart) belongs to the band under the point (04 S14): inside a shown
  binding's band `Lane { mode, binding: Some(start) }` and `y - band_top`; else the lane's rest rows
  `Lane { mode, binding: None }` and `y - rest_top` (real `LaneBox.rest_top`, `Member.band_top`,
  `flow_layout.rs:100-128`). `bindings.get`'s `place` is the saved place (13 S125). Which numbers
  `flowEditor.box.move {box, x, y}` (and so `move_box`, 2.1) takes, and how 13 S125 and S170 are worded: **USER 16**.
  With its a) (recommended), `box.move` and `move_box` take saved places, and each box in `chart_json` also carries
  `origin: {x, y}`, the drawn point its saved place counts from (its band's or the rest rows' top-left, from `Laid`),
  so the canvas sends `drawn - origin` (arithmetic only; no layout rule in QML).
- **R5, one control text.** A control is `"<InputType::name()> <profile file id>"` (`core/event.rs:27-34` names:
  axis, button, hat, key, mouse, virtual-button). A key's file id is `extended << 8 | scan code`
  (`ui/backends/layout_profile.rs:94-101` `core_id`), the same number HEALTH sends as "scan code + 256 when extended"
  (`qml/DialogHealth.qml:268-277`): for example "key 284". Never the page's bit-16 id. `device` is the real
  `profile_model::normalize_uuid(text: &str) -> String` (`core/profile_model/mod.rs:490`) of the guid. A Setup row id is
  `"<device>/<control>"`, a device row `"<device>/"`, `"mode/<name>"`, `"output/<name>"`. Every invokable that takes
  a `device` argument (`show_control`, `add_binding`, `setup_select`, `press_found`) runs `normalize_uuid` on it
  first, because a caller may pass the guid as it comes (Health passes `row.device_guid`, `qml/DialogHealth.qml:288`).
- **R6, everyone follows every change (16 S120).** After each change it makes to the profile (an edit, Undo, Redo),
  the window or page that made it calls the real `OpenProfile::announce(&self)` (`core/library_profiles.rs`, trait
  `OpenProfile`) once the profile's lock is let go, so the editor and the pages rebuild. PAGEBACK through
  `LayoutWorld: OpenProfile`; EDBACK through `FlowEditorEnv::announce` (2.1). Today `AppLayoutWorld`
  (`app/layout_world.rs:41-45`) implements only `with`, so its `announce` is the trait's empty default
  (`core/library_profiles.rs:224`): PAGEBACK adds `fn announce(&self) { OpenProfile::announce(&*self.host) }` there,
  which reaches the real `ProfileHost` impl (`app/profile_host.rs:1208`, `announce_change`: ConfigChanged,
  ProfileChanged, `notify_bindings`). `AppSensitivityWorld` already forwards to it (`app/sensitivity_wiring.rs:143-145`).
- **R7, nothing inside a lock calls the program.** `RustEditorBackend::new_box_env`, `RustEditorBackend::offered`,
  every `FlowEditorEnv` and `LayoutWorld` call are made before or after the profile's lock, never inside
  `with_profile`, `edit_step`, `record_step` or `capture_change`. Inside, only model calls and
  `RustEditorBackend::start_new_box` (it touches only the model it is lent).
- **R8, the gates read one state.** The Mode gate's "active" mode and the paused fact (16 S70, S73, S75) have one
  reading, shared by the editor's chart and the rows' hover: the Run's mode while the profile is running (as
  `profile.state`'s `run_mode`, `app/shell/data_calls.rs:389`), else the main window's mode (as `profile.state`'s
  `mode`, `app/program_screens.rs:803` `shown_mode`), "" when neither; paused as `profile.state`'s `paused`
  (`gremlin_paused`, `app/shell/data_calls/profile.rs:44`). EDBACK writes it once (2.1); PAGEBACK calls it.
  `profile.state` keeps its own keys and code, but `gate_state()` reads exactly its sources, so the two cannot drift:
  the Run's `run_active()` and `state()["mode"]` (as `data_calls.rs:388-393`), `program_screens::shown_mode()`
  (`app/program_screens.rs:803`) and the main window's `gremlin_paused`; its doc comment names them.
- Facts for gates: the real `UsageFacts: Facts` (`core/usages.rs:48`, `core/health.rs:176`), so a caller with
  `Arc<dyn UsageFacts + Send + Sync>` passes `&*facts as &dyn Facts` (trait upcasting; the toolchain is 1.100.1).

## 2. Per group

In the contract's wave 2 order. Each part: the answers (prep item, answer), the names the group defines, files
gained or lost, tests added, and what waits for a USER question.

### 2.1 EDBACK

| Item (prep `w2prep-edback.md` unless named) | Answer (LEAD) |
|---|---|
| Q1 `FlowEditorEnv` is undefined | Defined below, in `ui/backends/flow_editor.rs` with `install`, `uninstall`, `env` (the `ProfilePort` pattern, `ui/profile_qml.rs:58-131`). The Setup tree comes from `setup_source()`; the app side reads the program's existing device and output owners and edits no APPREAD file. `app/flow_editor_host/env.rs` `setup_source()` reads: plugged devices from the real `ModuleSources::devices(&self) -> Vec<DeviceSummary>` (`app/module_sources.rs:154`; `DeviceSummary` carries `device_guid`, `name`, `axis_count`, `button_count`, `hat_count`, `axis_map`, `drivers/src/abi.rs:42-53`); devices the profile names that the driver does not list, with `plugged: false`; labels from the one naming rule the forms use, the real `fn input_label(&self, kind: InputType, ident: i64, _guid: &str) -> String` (`app/editor_world.rs:149`), reached through `action_editor_backend::installed()`, so EDBACK writes no second naming rule. EDBACK edits none of those files. |
| Q2 culling named twice | QML owns it (EDCANVAS, `qml/flow_cull.js`). `visible_json` and `set_viewport` go (replaces 3.10's two rows). A partly shown lane's title is Rust's, through the pure `lane_title(mode, shown)`. |
| Q3 `lights_json` per record or per press | The newest record only (a press, release, move or one Wait round), each replacing the last (16 S107); QML fades it 2 s after `at_ms`; `run_stopped` clears it (16 S113). Every word is Rust's: "×3", "round 3" (16 S108), "stopped here: <words>" (`Reason::words`), a gate's "not run: …", the hover tip ("Tempo → Smart Toggle · 0.02 ms", 16 S111). Shape below. |
| Q4 the dialog's model | (integrated: cluster B's `BoxForm` for boxes, cluster A's model only for the control box.) A box's form gets its editor object from FORMS-A's QML element `BoxForm { draft }` (2.7); EDBACK makes no editor object. The control box dialog (a start, `draft` 0) gets CONTROLBOX's binding model from the new `control_box_model() -> *mut QObject`, made by `edit_box(start)` with CONTROLBOX's `new_binding` (parent: the `FlowEditor` QObject) and freed with the real `action_editor_models::delete_later(address: usize)` (`ui/action_editor_models/qt_support.rs:68`) by `box_ok(0)`, `box_cancel(0)` and a forced close. Why split: EDBACK must read the control box's held edits at OK (USER 1), but never a box form's (those go into the draft). Precedent for the pointer: `get_virtual_button -> *mut QObject` (`ui/profile_qml_model.rs:404`). |
| Q5 the Claim gate | `gate_device(start) -> QString`: the start's device guid ("" when no Claim gate is drawn). `flowEditor.gate.open {start, gate}` (EDFRAME's run) opens Module Setup as the pages do (`qml/DeviceBindingsPage.qml:167-178`: `_cardForGuid(guid)`, then `openConfigureModule("source", card)`, `qml/Main.qml:339, 523`); `gate` other than `claim` is `bad_args`. |
| Q6 panel defaults | `side_panel_default` (`ui/device_map/options.rs:513`) gains `"flow-setup" => (260, true, true)` and `"flow-library" => (300, true, true)`: approved pictures 03, 04, 05, 07 show both panels pinned open. |
| Reset Panels reach | The editor's panel ids are declared once, `pub const FLOW_PANELS: [&str; 3] = ["flow-setup", "flow-library", "flow-shortcuts"]` in `options.rs` beside `RESET_KEEPS` (`:49`, real `const RESET_KEEPS: [&str; 2] = ["shortcuts", "options"]`). The Device Mapping Editor's `reset_panels(cfg)` (`:664`) keeps an entry when it is in `RESET_KEEPS` or `FLOW_PANELS`, so its reset leaves the editor's panels alone. New `pub fn reset_side_panels(cfg: &dyn Settings, ids: &[&str]) -> Res<()>` removes those ids' entries; the editor's Reset Panels (16 S59) passes `flow-setup` and `flow-library` only (`flow-shortcuts` is a window's pin and stays, as the Device Mapping Editor's `shortcuts` does). `panel_state` maps `setup`, `library`, `shortcuts` onto `FLOW_PANELS`, and a test checks every id it maps is in `FLOW_PANELS`. Why not "each editor resets only its own ids": the frozen golden `device_map/testdata/options_golden.json:1026` pins that the Device Mapping Editor's reset also removes ids no editor declares (the golden stores `""` and `"other"` beside `chips` and `layers`), so its reset must stay "everything but the keeps". |
| the shortcuts pin (EDFRAME Q7) | `panel_state`, `set_panel_state` take `setup`, `library`, `shortcuts`, kept as `flow-setup`, `flow-library`, `flow-shortcuts` (`shortcuts` and `"flow-shortcuts"` only with USER 13 a)). |
| new boxes' own starts (05 S115, S120; 06 S92) | (integrated: cluster B's names, not cluster A's direct `world().start_new(.., item)`.) Before the lock: `env = backend.new_box_env(kind, input)`, where `input` is what the point passes (`after`), else the shown control's type, else the kind's first accepted input. Inside the same `record_step` as `add_box` / `add_box_after`: `backend.start_new_box(m, &id)`. `backend` = the real `action_editor_backend::installed() -> Option<Arc<RustEditorBackend>>` (`ui/action_editor_backend.rs:139`); none installed: `CreateEnv::default()` and no start. |
| what a box-making call answers | `add_box`, `duplicate_box`, `insert_item` answer `{"box": "<id>"}`, `add_binding` `{"binding": "<start id>"}`, else `{"refused": "<sentence>"}`; every other invokable keeps "" or the sentence (E2E's reading: the run's `result.box`). |
| `connect` with no point | `point` "" means `out` for a start or a box with one point; with several points it refuses "Name the point: <names>." and EDFRAME's run answers that as `bad_args` (13 S172). |
| gates | Real `binding_summary::gates_in(graph, profile, start, facts, active_mode, paused)` (`core/binding_summary/gates.rs:78`), one graph per chart; facts from `env.facts()`, upcast (1.1); mode and paused from `env.run_state()` (R8). |
| `show_control` answers (SEAM with SHELL) | (integrated: cluster C's shape; 13 S162 needs two codes.) "" when shown, else `{"error": "<sentence>", "code": "not_found" \| "bad_args"}`. `control` is R5's form, or the control's shown name on that device matched without case (13 S124, S162). Sentences: "No control <control> on <device name>." (`not_found`); "<n> controls on <device name> are called <control>: <control texts>." (`bad_args`). `mode` "" (13 S162, S169 `mode?`) shows R8's mode. With `box_named` below, one of two invokables that answer a code. |
| a box named by its label (13 S170, S172) | New pure read `box_named(name) -> QString` (replaces 3.10's `select_box_by_label` and its 3.14 sentence row): `{"box": "<id>"}` for a box id or for a label exactly one box has; `{"error": "No box is named <label>.", "code": "not_found"}`; `{"error": "<n> boxes are named <label>: <ids>.", "code": "bad_args"}`. Every EDFRAME and EDCANVAS run whose argument names a box (`box`, `from`, `to`, `onto`, `after.box`) calls it first and returns an error object as is (2.2). |
| `flowEditor.box.move` with several selected boxes (13 S171, 16 S96) | The declared id stays `{box, x, y}`. 3.10's invokable `move_boxes(json)` is replaced by `move_box(box, x, y) -> QString`: `box` goes to (x, y) and, when `box` is in the selection, every other selected box moves by the same offset, all in one call of the real `ProfileModel::move_boxes(&mut self, places: &[(&str, Place)]) -> Result<(), Refusal>` (one Undo step, S96); when `box` is not selected, only it moves. The canvas's drag runs the same id with the grabbed box (R2), so the offset rule is Rust's and is tested in Rust. The units are USER 16's (R4); with its a) the offset is the same in saved and drawn units, because a moved box stays in its band. |
| `setup_select(row)` | R5's ids. A device row `"<device>/"` shows its controls (`Shown::Control { device, control: "" }`); a mode or output row only selects. |
| a mode deleted under a dialog (04 S46, lead item B-22) | On `ModeDeleted` the open dialog whose `mode` is that mode closes: its box draft is discarded (`discard_box_draft`), or the control box model freed; `closeSettings` is emitted; `refusal` is "The mode <name> was deleted, so its action editor closed." (3.14, 05 S29). |
| a mode renamed under a dialog, another profile loaded (05 S29, S30) | On `ModeRenamed` EDBACK emits `openSettings(json)` again with the same `draft` and the new `title` and `mode` (the draft follows the rename, WAVE1-PC-BLOCKERS B-15); EDFRAME updates the open panel when `draft` matches, sets `shownMode` again, and ignores the signal otherwise. On `ProfileChanged` to another profile EDBACK discards the drafts, frees the control box model and emits `closeSettings`, with no refusal sentence (the guard before the load asked first, 05 S26, 2.10). |
| chart box names (SEAM with FORMS-B) | A box's `name` is its `action-label` when set, else `action_registry::shown_name(tag)`; a Merge Axis' "Merge Axis 1" arrives as `action-label` (2.8). |
| offered kinds (SEAM with FORMS-A) | `insert_menu(box, point)` = `backend.offered(Some(<what the point passes>))`; with no box, the shown control's type; `library_json` with Fits off = `backend.offered(None)`. The docked panel's "Plain actions (n)" rows are `quick` then each group's kinds, each once, in that order (16 S135). None installed: `offered_kinds(input, false, &Value::Null)`. |
| threads | As the prep: `impl cxx_qt::Threading for FlowEditor {}`, `use cxx_qt::{CxxQtType, Threading}`; the live sink queues onto the Qt thread; no env call inside `with_profile` (R7). |
| `edit_box` while a dialog is open | USER 4. |
| `add_binding` arguments | USER 6. |
| the keyboard in the Setup tree | USER 11. |
| `control_box_has_edits()` | Written with USER 1 a) (taken overnight). The control box model lives on the Qt thread, but API reads the fact inside its lend on the API's thread, so the fact is a lock-free `AtomicBool` that EDBACK's `FlowEditor` holds (one per editor, an `Arc<AtomicBool>`, registered with the open editor and dropped with it; false when no editor is open). The control box model sets it on each held edit and it is cleared at OK, Cancel and a forced close. `control_box_has_edits()` reads it with no lock and touches no Qt object (W2-SYNC: CONTROLBOX's process-wide `profile_qml::bindings::held_has_edits()` goes). How the model reaches the flag is the CONTROLBOX / EDBACK seam as written on the box (ea3add66a). |

**The env** (new, `ui/backends/flow_editor.rs`):

```rust
use std::sync::Arc;
use gremlin_core::event::InputType;
use gremlin_core::notices::NoticeHub;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::path_record::PathRecord;

/// The program's side of the Binding Flow Editor (installed by `app/flow_editor_host.rs`).
/// No env call while `with_profile` runs (the profile's lock is held).
pub trait FlowEditorEnv: Send + Sync {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool; // false: no open profile
    fn profile_file(&self) -> String;                                       // the title (01 S57); "" for a new profile
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>>;           // the gates' claims and names
    fn run_state(&self) -> FlowRunState;                                    // R8
    fn setup_source(&self) -> SetupSource;                                  // the Setup tree (16 S62)
    fn panel_state(&self, id: &str) -> serde_json::Map<String, serde_json::Value>; // options::side_panel_state
    fn set_panel_state(&self, id: &str, state: &serde_json::Value) -> bool;         // options::set_side_panel_state
    fn reset_panels(&self, ids: &[&str]);                                           // options::reset_side_panels
    /// R6: the open profile's `OpenProfile::announce`, once the lock is let go.
    fn announce(&self);
    /// ProfileChanged, BindingsChanged, ActionsChanged, ModesChanged, ModeRenamed, ModeDeleted, RunStarted,
    /// RunStopped, DevicePlugged, DeviceUnplugged: subscribed on open, dropped on close (16 S87; 05 S29, S30).
    fn hub(&self) -> Arc<dyn NoticeHub>;
    // ObserverId's field is private (`core/wiring/observe.rs:53`), so the trait carries the real type:
    fn watch(&self, sink: LiveSink) -> gremlin_core::wiring::observe::ObserverId; // adds one Run observer (06 S202)
    fn unwatch(&self, id: gremlin_core::wiring::observe::ObserverId);
}
pub struct FlowRunState { pub running: bool, pub paused: bool, pub mode: String /* R8 */ }
pub enum LiveNews { Path(PathRecord), Stopped }
pub type LiveSink = Arc<dyn Fn(LiveNews) + Send + Sync>;
pub struct SetupSource { pub devices: Vec<SetupDevice>, pub logical: Vec<SetupControl>, pub outputs: Vec<SetupOutput> }
pub struct SetupDevice { pub guid: String, pub name: String, pub plugged: bool, pub controls: Vec<SetupControl> }
pub struct SetupControl { pub input_type: InputType, pub index: u32, pub label: String }
pub struct SetupOutput { pub id: String /* "vjoy 1" */, pub name: String }
pub fn install(env: Arc<dyn FlowEditorEnv>);
pub fn uninstall();
pub fn env() -> Option<Arc<dyn FlowEditorEnv>>;
/// USER 1 a): the open editor's control box dialog holds edits not applied yet (API's helper reads it, 2.5).
/// Lock-free: reads the open FlowEditor's `Arc<AtomicBool>`; false when no editor is open.
pub fn control_box_has_edits() -> bool;
```

The app side: `app/flow_editor_host/env.rs` also holds the one reading of R8 for the pages,
`pub(crate) fn gate_state() -> (String /* active mode */, bool /* paused */)`, which `run_state()` uses and PAGEBACK's
`app/layout_world.rs` calls (the plumbing to the Run and the window is EDBACK's choice; if it cannot be a free
function, EDBACK tells the lead at once; its sources are R8's, named in its doc comment). `app/flow_editor_host/live.rs`: a real `RunObserver`
(`core/wiring/observe.rs:27`) with `wants_path() -> true`, `axis_rate() -> Some(gremlin_core::trace::global().axis_rate())`
(06 S203), `path(r)` sends `LiveNews::Path(r.clone())`, `run_stopped()` sends `LiveNews::Stopped`; `watch` is
`observe::observers().add(observer)`, `unwatch` its `remove(id)` (`observe.rs:89, 100`).

**The `FlowEditor` object** (replaces 3.10's lists where they differ). Properties (`QString` JSON unless named;
NOTIFY `changed` unless named): `title`, `chart_json`, `selection_json` (new: `{boxes: [id], connections: [id]}`; the
selection is Rust's, so a selection change does not resend `chart_json`; `select_*`, `delete_selection`,
`tidy_selection`, `align`, `distribute` read it), `setup_json`, `library_json`, `status_json`, `lights_json` (NOTIFY
`lightsChanged`), `found_json` (NOTIFY `found`), `refusal`, `running`, `paused`, `settings_open`, `can_undo`,
`can_redo`, `follow_presses` (bool), `undo_text`, `redo_text`, `zoom_percent` (int). Out: `visible_json`.

Invokables: 3.10's list without `set_viewport`, `select_box_by_label` and `move_boxes(json)`, with these changes: new
pure `box_named(name) -> QString` (above), new `move_box(box, x, y)` (above), `show_control(device, control, mode)` (answers above), `setup_filter(filter, find)` (`all`, `bound`, `notBound`, 13 S169), `setup_select(row)`, `add_binding(device,
control, mode, to, kind)` (with USER 6 b) the contract's three arguments), `move_binding(start, earlier)`,
`insert_item(name, x, y, onto)` (`x < 0`: no place; Enter on a panel row, 16 S189, connects after the shown control's
first binding when one control is shown, else lays it out in the current mode's lane), new pure
`check_insert(name, onto) -> QString` ("" or the 16 S190 sentence, for the drop highlight, 16 S200), new pure
`lane_title(mode, shown) -> QString`, new `gate_device(start) -> QString`, new `control_box_model() -> *mut QObject`,
`edit_box(id)` (answers `{form, title, box, mode, in_loop, draft}`: `form` stays the registry's text for the control
API; for a start `form` is `qml/FlowControlSettings.qml` and `draft` 0), `panel_state(panel)`,
`set_panel_state(panel, json)`, `reset_panels()` (panels `setup`, `library`, `shortcuts`). Signals as 3.10:
`changed`, `lightsChanged`, `found`, `openSettings(json)`, `closeSettings`. EDBACK calls `set_settings_open(true)` when
the control box dialog opens and `false` when it closes (3.5's "nothing else calls it" is amended for this dialog,
which has no box draft; Undo is greyed while it is open, 16 S84).

**JSON shapes** (replace 3.10's):

```
chart_json = {
  layout: {box: {w: 160, h: 56}, chip_below: 0.6, zoom: {min: 10, max: 400}},  // flow_layout's consts; QML keeps no copy
  size: {w, h},                                                                 // the whole chart (scroll extents, rulers)
  lanes: [{mode, title, active, total, top, height, rest_top, inherited_top?,   // LaneBox
           inherited?: {text, sub},                                             // the dashed chip (16 S74)
           bindings: [{start, n, pending?: true,                                // pending: a picked control with no binding (16 S63), start ""
                       control: {device, device_name, control, label, treat_as?},
                       place: {x, y}, placed,
                       gates: {mode: {text, state}, claim?: {text, state}, pause},   // binding_summary::Gates as serialised
                       gate_places: {mode: {x, y}, claim?: {x, y}}}]}],               // Laid.gates
  boxes: [{id, kind, name, line, lane /* index */, binding? /* start of its band */, place: {x, y}, placed,
           origin: {x, y} /* with USER 16 a): the drawn point its saved place counts from (R4) */,
           points: [{name, label, number_shown}], mark?: {kind, text}, shared?, keeps_running_while_paused}],
  connections: [{id, from, point, to, order, number?, loop_back}]
}
setup_json   = {filter, find, selected,
                devices: [{id: "<device>/", device, name, plugged, groups: [{title: "Buttons (16)",
                           rows: [{id: "<device>/<control>", device, control, label, bound, kind, index}]}]}],
                logical: {id, name, groups: [...]}, modes: [{id: "mode/<name>", name, label}],
                outputs: [{id: "output/<name>", name}]}             // kind: "button" | "axis" | "hat" | "key"; index: int
library_json = {find, fits: {text, on}, groups: [{title: "Plain actions (n)", open,
                rows: [{name, tag, heading, what_it_does, enabled}]}]}
status_json  = {view, shown, mode, last, editing?, running_note?, pressed?, run_word}
               // pressed: with Follow Presses clear, "Pressed: <device> · <control> (not shown)" (16 S106, the
               // contract's reading, shown at the picture compare); run_word: "Running" or "Stopped" (16 S57)
lights_json  = {event: "press" | "release" | "move", at_ms, round?,
                boxes: [{id /* the start too */, count?, value_in?, value_out?, stop?}],
                connections: [{id, value?, tip}], gates: [{start, gate: "mode" | "claim", text}], status}
found_json   = {device, control, text: "found: you pressed it"}
```

Boxes and connections are flat and listed once (a shared box is drawn once, 16 S69 question 17 a); `claim` carries
its `state` (3.9's `GateText`).

Files: as the block, plus `ui/device_map/options.rs` (the two defaults, `RESET_KEEPS`, `reset_side_panels`).
Tests added: `the_flow_panels_open_pinned_the_first_time`, `each_editors_reset_panels_keeps_the_others`,
`a_drop_inside_a_band_belongs_to_that_binding` (R4, 04 S14), `lights_keep_only_the_newest_record`,
`a_refusing_call_sets_refusal_and_check_connection_does_not` (R3: `check_connection` is pure),
`a_deleted_mode_closes_its_settings_dialog` (04 S46), `show_control_names_a_shared_name_as_bad_args` (13 S162),
`a_shared_label_is_bad_args_naming_the_ids` (13 S170, `box_named`), `a_renamed_mode_keeps_the_dialog_and_retitles_it`
(05 S29), `moving_a_selected_box_moves_the_selection_as_one_step` (13 S171, 16 S96). All fail today: no module.

### 2.2 EDFRAME

| Item (prep `EDFRAME.md`) | Answer (LEAD) |
|---|---|
| Q1 the form's `action` model | (integrated: cluster B's `BoxForm`.) `FlowBoxSettings.qml` holds `BoxForm { id: _boxForm; draft: <edit_box's draft> }` and loads the form with initial properties, as `ActionNode.qml:174` does: `_form.setSource(_boxForm.action.qmlPath, {action: _boxForm.action})`; then, when the loaded item has the property, `inLoop` from `edit_box`'s `in_loop` and `shownMode` per USER 14. A start (`draft` 0) loads `qml/FlowControlSettings.qml` with `{inputBinding: editor.controlBoxModel()}`. |
| Q2 a key property for the forms' window | None (integrated: cluster A's R7 over cluster B's `actionToken`). The box dialog is a floating, draggable, non-modal panel (title bar, ×, OK, Cancel) inside `WindowBindingFlowEditor`'s content, not a separate window: approved picture 04 draws it inside the window, and 05 S194 asks only that it is not modal. It is a plain `Item` (a `Rectangle` or `Pane` parented under the window's `contentItem`), never a `Popup` or `Dialog`: their items are parented to the window's overlay, where `tokenOfItem`'s walk would not find the window and the form would declare under `"main"`. A form inside it finds the window `flowEditor` by FORMS-QML's `tokenOfItem` walk. No `actionKey` or `actionToken` property. |
| Q3 the EDFRAME / EDCANVAS line | EDCANVAS owns everything inside the canvas area: rulers, lanes, boxes, the canvas right-click menu, wheel and drag, Esc and Enter on the canvas, the 50 ms find timer. EDFRAME owns the menu bar and its shortcuts, the panels, the status bar, the box dialog and the Keyboard Shortcuts window. The interface is EDCANVAS's `FlowCanvas` (2.3). |
| Q4 ids with no stated control | `zoomFit`, `zoomToSelection` are Arrange › **Zoom to Fit** (Ctrl+1) and **Zoom to Selection** (Ctrl+2) (16 S101, picture 07), calling `canvas.zoomFit()`, `canvas.zoomToSelection()`. `binding.add`: the pending control box's out point (drag) and its right-click Insert (EDCANVAS). `binding.moveEarlier/Later`: the control box's right-click menu (16 S21). `library.select {row}`: a click on a panel row; the selected row is QML state in `FlowLibraryPanel` (nothing saved changes); Enter runs `flowEditor.flow.insert {item}` (16 S189). Insert › Action…: USER 12. |
| Q5 window_audit helpers | EDFRAME moves the shared helpers of `N/app/tests/window_audit.rs` (1,398 lines) as a pure move, in its own commit, into `N/app/tests/window_audit_common/mod.rs`; `window_audit.rs` and the new `window_audit_flow.rs` say `mod window_audit_common;`. EDFRAME gets the file for this move only. |
| Q6 one dialog at a time | USER 4. |
| Q7 the shortcuts pin | `editor.panelState("shortcuts")`, kept as `flow-shortcuts` (2.1). |
| the shortcuts key table | New `qml/FlowShortcuts.qml`, on the `DeviceMapShortcuts.qml` pattern; its key and mouse rows come from EDCANVAS's report. `ShortcutsWindow.qml` gets `property string memoryName: "device-mapping-editor-shortcuts"` (today's literal at `:48`); `FlowShortcuts` sets `"binding-flow-editor-shortcuts"`. Add the Rust case to `ui/side_panel_state_qml_tests.rs` that the default stays (fails today: a literal). `ShortcutsWindow.qml` also gets `property string windowKey: "shortcuts"` (today's literal in `Commands.openWindow(_win, "shortcuts")`, `:74`); `FlowShortcuts` sets `windowKey: "flowShortcuts"` and `title: "Binding Flow Editor Keyboard Shortcuts"` (today's title is "Keyboard Shortcuts", `:34`), because 13 S6 names windows by title and two windows with one key and one title cannot be told apart. The lead shows the title at the picture compare. All of this row is written with USER 13 a) (taken overnight). |
| panel restore logic | New `qml/FlowPanelState.qml` (not `FlowSidePanels.qml`: PINS's `test_side_panel_shared.py` forbids a `*Panel*.qml` with "Flow" and "Side"). |
| growth check | EDFRAME passes `test_scroll_bars_and_growing_text_qml.py` with no `_KNOWN_UNFIXED` entry and reports counts to PINS. |
| `gripes_95_words_tests.rs` | No change (it reads `DeviceMapShortcuts.qml`, unchanged). |
| a QML stand-in test of the dialog | Not required in stage 1: `window_audit_flow.rs` and E2E drive the dialog's real paths. |
| the forms' icons (`bsi.icons` in 25 places of `action_plugins/`; late item) | `WindowBindingFlowEditor.qml` declares its own `BootstrapIcons { id: bsi }`, as `qml/ScriptManager.qml:173` does for its window; the forms do not change. |
| what the dialog gives a form | Only `action` (the model), `inLoop` and `shownMode`. A form reads its input type from `action.actionBehavior` (2.7 L6), never an `inputBinding` of the host (Map to Mouse is switched by FORMS-QML, 2.9). The control box's `FlowControlSettings.qml` gets `inputBinding`. |
| the label and activation rows (SEAM with FORMS-A/B) | The dialog's label field binds `_boxForm.action.actionLabel`; **Activate on press** / **release** bind `activateOnPress` / `activateOnRelease`, shown when `canChangeActivation` and `actionBehavior` is `"button"` or `""`: today's rule (`qml/ActionNode.qml:127-129, 306, 319`, carried over, so 16 S83's rows stay hidden only for an axis or hat type), plus a box nothing reaches (`""`, 2.7 L6), whose settings stay visible by the user's stage 1 question 7 a). Their ids `flowEditor.box.set.label {box, label}`, `.set.activateOnPress {box, on}`, `.set.activateOnRelease {box, on}` write those members; `box` other than the open dialog's is `bad_args`. Merge Axis' and Dual Axis Deadzone's own `label` is not shown in their forms. |
| answers of the runs | `runAction` passes `{error, code}` on only for an *object* (`commands.js:697-699`), and a string result becomes `{ran: true, result: "<text>"}`. So every run reads its invokable's answer by one rule: "" is done (`undefined`); a text that starts with `{` is `JSON.parse`d, and then `{error, code}` is returned as the object, `{refused}` becomes `Commands.refused(sentence)` (R3), and `{box}` / `{binding}` is returned as the result (the action's `result.box`); any other non-empty text is a refusal sentence (`Commands.refused`). `connection.add`'s "Name the point" is `Commands.fail("bad_args", sentence)`. A run whose argument names a box calls `editor.boxNamed(name)` first and returns its error object as is (2.1). |
| `flowEditor.box.add`'s `after` (13 S174) | An object `{box, point?}`; `point` may be left out only for a box with one point (the S172 rule). The run passes `JSON.stringify(after)` to `add_box`. |
| `flowEditor.gate.open` for a device with no Module Setup now | When `Main._cardForGuid(guid)` (`qml/Main.qml:339`) gives null, the run answers `{error: "<device name> has no Module Setup now.", code: "not_ready"}`. |
| the guard (05 S26) | `guardSettings(proceed)`: a dialog with edits asks Save / Discard / Cancel and calls `proceed()` after Save or Discard; with none, at once. A held control box dialog counts (USER 1 a), taken overnight). EDFRAME runs it on the dialog's ×, on `flowEditor.window.close` and on the window's `onClosing`; SHELL calls it for Load, New, Recent and Quit (2.10). |
| a renamed mode, another profile (05 S29, S30) | On `openSettings` with the open dialog's `draft`, the panel updates its title and sets `shownMode` again; `closeSettings` closes it (2.1). |
| `bringIntoView` after `showControl` | `showControl` calls `canvas.bringIntoView(ids)` once the chart is rebuilt (EDCANVAS calls it on its own for `foundJson` and `status_json.shown`, 2.3). |
| Run's question | USER 7 a) (answered by the user, 21:30: "Run just runs"): EDFRAME has nothing to add; no `pressOk()` / `pressCancel()`. |

**The window's members** (EDFRAME defines; SHELL and HEALTH call them):

```qml
// qml/WindowBindingFlowEditor.qml
property alias editor: _editor                  // the one FlowEditor {}
function showControl(device, control, mode)     // -> "" or the object {error, code} (it parses show_control's JSON text
                                                // once, 2.1); raises the window (16 S142)
function showEverything()                       // raises the window as it was left (16 S141)
function act(id, args)                          // runs "flowEditor." + id through Commands.runOwn (R2)
function guardSettings(proceed)                 // 05 S26
```

Created with no control, the window opens as it was left. HEALTH's existing call (`qml/DialogHealth.qml:288` on
bf/health) goes through `showControl`.

**The menu rows and their ids** (16 S57-S60, S101): File › Close (Ctrl+W) `window.close`; Edit › Undo <name> (Ctrl+Z)
`undo`, Redo <name> (Ctrl+Y) `redo`, Select All (Ctrl+A) `select.all`, Duplicate (Ctrl+D) `box.duplicate {box}` (the
one selected box), Delete (Delete) `delete`; View › Zoom In (Ctrl+=), Zoom Out (Ctrl+-), Reset View (Ctrl+0) `zoom
{percent}`, Show Everything `show.everything`, Show Only the Picked Control `show.control`, Follow Presses
`followPresses`, Setup (F6) and Action Library (F7) `panel.fold {panel}`, Reset Panels `panel.reset`; Insert ›
Action… (USER 12); Arrange › Tidy Everything `tidy.everything`, Tidy Selection `tidy.selection`, Align Left, Right,
Top, Bottom, Center, Middle `align {how}`, Distribute Across / Down `distribute {how: horizontal | vertical}`, Zoom to
Selection (Ctrl+2) `zoomToSelection`, Zoom to Fit (Ctrl+1) `zoomFit`; Help › Help (F1) `help` (and Keyboard
Shortcuts…, USER 13). Stage 2 rows (Save as Flow…, Insert › Flow…) are not shown (01 S66).

Files gained: `qml/FlowShortcuts.qml` (new, with USER 13 a)), `qml/FlowPanelState.qml` (new), `N/app/tests/window_audit_common/mod.rs` (pure
move), `N/app/tests/window_audit.rs` (its `mod` line and the moved code out). Lost: none. Tests: the block's two plus
the `side_panel_state_qml_tests.rs` case above.

### 2.3 EDCANVAS

| Item (prep `EDCANVAS.md`) | Answer (LEAD) |
|---|---|
| Q1 the interface | `FlowCanvas` below. Gestures run the declared ids (R2), never ids of their own. |
| Q2 geometry and constants | In `chart_json` (2.1): lane `top`, `height`, `rest_top`, `inherited_top`; each binding's start `place` and `gate_places`; the chart `size`; `layout` with the box size, 0.6 and 10-400. No constant is copied into QML. Places are drawn places (R4). |
| Q3 Press to find over every device | `qml/flow_find.js` (pure) plus one `PairLiveThrottle` per joystick device of `setup_json.devices` (an `Instantiator` in `FlowCanvas.qml`, `guid` set, read with `axisValue(id)`, `buttonValue(id)`, `hatValue(id)`: `ui/input_viewer_model.rs:222-258`), a 50 ms `Timer` while the window is visible, `rig_find.js`'s rule copied (`AXIS_ON 0.6`, `AXIS_OFF 0.3`, rising edge, never imported); a new press calls `editor.pressFound(device, control)` with R5's texts. Rows carry `kind` and `index`, so nothing parses text. Keys and the Logical Device: USER 11. |
| Q4 culling owner | EDCANVAS, `flow_cull.js`. It also undoes each lane's scroll for the x, y it sends (R4). |
| Q5 release over a red target | Runs `flowEditor.connection.add`; Rust refuses, sets `refusal`, makes no step (R3). `checkConnection` is called on each move over a candidate target for the red line and the sentence at the pointer (16 S79). |
| Q6 test folder and `_AT_LEAST` | `test/qml/gremlin_style/tst_flow_canvas.qml` (replaces the block's `test/qml/flow/tst_flow_canvas.qml`). EDCANVAS names its floor in the report; the lead adds the `_AT_LEAST` line at the merge (section 5). |
| real-path gestures | EDCANVAS writes `test/parity_ui/test_flow_canvas_gestures.py` (new; run at the end, after checkpoint C). |
| growth check, map | Counts to PINS; file list and map lines to MAP in the report. |
| lane scroll | Each lane scrolls on its own (16 S104); the lane title for a partly shown lane is `editor.laneTitle(mode, shown)`. How tall a lane is drawn: USER 15. |
| the canvas menu's Insert (SEAM with ROWS-QML) | `qml/FlowCanvasMenu.qml` builds its Insert by calling ROWS-QML's builder in `qml/control_menu_insert.js` (one converter from `OfferedKinds` to `M.submenu("Insert", quick, sections, opts)`, section 3), from `editor.insertMenu(box, point)`, on the shared `theme/Gremlin/Menus/ContextMenu.qml`; it writes no converter of its own. If the canvas menu cannot be a `ContextMenu`, EDCANVAS tells the lead before writing its own. |

**`FlowCanvas`** (EDCANVAS defines; EDFRAME hosts it):

```qml
FlowCanvas {
    editor: _editor                                          // property var: reads chartJson, selectionJson, lightsJson,
                                                             // foundJson, zoomPercent, running, setupJson
    act: function(id, args) { return _win.act(id, args) }    // property var: runs a declared id (R2)
    // functions the window's actions call:
    //   zoomFit(), zoomToSelection()   -> act("zoom", {percent}) after working out the percent and scrolling
    //   zoomStep(sign)                 -> Zoom In / Zoom Out (the next step, as the Device Mapping Editor's)
    //   bringIntoView(ids)             -> scrolls the chart and each lane to show them (16 S105); the canvas
    //                                     calls it itself when foundJson or status_json.shown changes, and
    //                                     EDFRAME's showControl calls it after a show (2.2)
}
```

The canvas runs: `select.box {box, add}`, `select.connection`, `select.area` (drawn units), `select.none`, `box.move`
(on release, with the grabbed box: the run calls `move_box(box, x, y)`, which moves the rest of the selection by the
same offset as one step, 2.1; 16 S96), `connection.add`,
`connection.delete`, `connection.moveEarlier/Later`, `box.edit` (double-click, Enter), `box.add`, `box.duplicate`,
`box.delete` (its menu), `binding.add` and `binding.moveEarlier/Later` (the control box's menu), `gate.open {start,
gate: "claim"}` (double-click on a Claim gate only, 16 S72), `flow.insert {item, x, y, onto}` (a drop), `zoom
{percent}` (the wheel). The panel's drag (EDFRAME) and the canvas's `DropArea` (EDCANVAS) share one key:
`Drag.keys: ["application/x-gremlin-flow-item"]` with the row's shown name as
`Drag.mimeData["application/x-gremlin-flow-item"]`; the target is highlighted only where `editor.checkInsert(name,
onto)` answers "" (16 S200, S190).

Files gained: `qml/FlowCanvasMenu.qml`, `qml/FlowRulers.qml` (16 S57), `test/parity_ui/test_flow_canvas_gestures.py`
(new). Lost: none. Test rows added to `tst_flow_canvas.qml`: "release over a red target runs connection.add once and
makes no step".

### 2.4 CONTROLBOX

| Item (prep `w2prep-controlbox.md`) | Answer (LEAD) |
|---|---|
| Q1 the dialog's `InputItemBindingModel` | New `pub fn new_binding(parent: usize, at: BindingAt, enumeration_index: i32) -> usize` in `ui/profile_qml_model.rs`, beside the real `pub fn new_input_item(parent: usize, item: ItemRef, enumeration_index: i32) -> usize` (`:631`), through the same `make_child` (`:583`). EDBACK's `control_box_model()` returns it and frees it (2.1). |
| `FlowControlSettings.qml` | Its root declares `property InputItemBindingModel inputBinding` (as `qml/InputBehavior.qml:17`), and hosts `InputBehavior.qml` (Treat as), `HatDirectionSelector.qml` (the virtual button, ids kept) and the Note. |
| Q2 who wraps the Undo step | USER 1 a) (taken overnight). With a): the model holds Treat as, the virtual button and the Note; EDBACK's `box_ok(0)` writes them in one `record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit <control>", \|m\| { m.set_behavior(start, b)?; m.set_virtual_button(start, vb)?; m.set_note(start, note) })` (real signatures `core/profile_model/flow_edit.rs:101-155`); `box_cancel(0)` drops them; the model's setters write nothing to the profile. With b): each setter wraps its own `record_step(FlowEditor, Settings, …)`. Write the a) path only (no switch, no second path: no dead code). The model also sets EDBACK's held-edits flag on each held edit (2.1, `control_box_has_edits`). |
| Q3 `sequence_feedback` | Pass `&binding.id` (as the prep says). |
| Q4 the Treat as question's words | "Changing how this input is treated removes the connection it has now." / "… removes the n connections it has now." (today `qml/InputBehavior.qml:33-35` says "action"; 05 S46: the connections out of its start go, the boxes stay). The contract's reading, shown at the picture compare. Under USER 1 a) the removal happens with OK's step. |
| the forms' window | `InputBehavior`'s `ActionKinds.attach(_root, "behavior", …)` registers under `flowEditor` because the dialog is inside the editor window (2.2). |
| `sync_tree`, `remake` (SEAM with FORMS-A) | `ui/profile_qml_model/bindings.rs:182-185` drops its `sync_tree` and `remake` calls (FORMS-A deletes `RustEditorBackend::{tree, sync_tree}`). The `ItemRef::Draft` arms go as the prep says. |
| `EditorUi` (SEAM with FORMS-B) | Keeps only `later`; `action_tree_editors` (deleted here) was its only other user. |

Files: as the block. Gained, lost: none. Tests: the block's two. CONTROLBOX also owns and updates its crate's expected
outputs that the fixture run reports (wave 3 addendum F1 and L1 a)), among them
`test/golden_files/profile_qml_expected.json` (`roots`, `drafts`, `signal:rootActionChanged`), under USER 3 a).

### 2.5 API

| Item (prep `w2prep-api.md`) | Answer (LEAD) |
|---|---|
| Q1 `ModelChange` re-export and accessor | The re-export is done (`profile_model/mod.rs:68`). The accessor is W2-CORE's `ModelChange::inputs(&self) -> &[InputKey]` (section 5), one call. |
| Q2 writing a start's `plugin-command` | W2-CORE's `ProfileModel::set_plugin_command(&mut self, start: &str, link: Option<&str>) -> Result<(), Refusal>`. |
| Q3 `follow_mode` one-box rename | W2-CORE's public `modes::rename_mode_in_whole_box` (section 5 item 4: today's private wrapper `modes.rs:133`, which renames Change Mode targets, mode tests and the lane): `change.rename_mode(old, new, &\|e\| { modes::rename_mode_in_whole_box(e, old, new); })` over the real `ModelChange::rename_mode(&mut self, old: &str, new: &str, rename_box: &dyn Fn(&mut Element))` (`undo_record.rs:303`). `actions::rename_mode_in_box` (mode tests and `<lane>` only) stays as it is. Test: `a_journal_steps_change_mode_target_follows_a_rename` (fails today: the journal holds no `ModelChange`). |
| Q4 the settings fact (SEAM with CONVWIN, EDBACK) | (integrated: cluster C's "read the model, no World field", with cluster A's control box edits in one helper.) `World.pane_dirty` and `ApplyWorld.pane_dirty` go (`app/shell/data_calls.rs:395`, `app/plugin_host/apply.rs:107`). New in `app/binding_builder.rs`, beside `PANE_OPEN`: `pub(crate) fn settings_have_edits(model: &ProfileModel) -> bool` = `model.box_drafts_have_edits()` (real, `box_drafts.rs:189`) `\|\| gremlin_ui::backends::flow_editor::control_box_has_edits()` (USER 1 a), taken overnight; a lock-free read, 2.1, so calling it inside the lend cannot deadlock against the profile lock, R7). This one helper is the only reader of "a settings dialog has edits". `edit_check`, the Applier's `check`/`plan` and CONVWIN's `profile.state` call it inside the lend they already hold. Tests open a real box draft. |
| Q5 files outside the block | API owns `app/shell/data_calls/bindings_connect.rs` (new), the Step-shape edits in `data_calls/parts.rs` and `parts_tests.rs`, and `tools/gremlin_mcp/README.md`. `data_calls/profile.rs` stays CONVWIN's whole file; CONVWIN writes the import's journal step against API's names below. |
| Q6 sentences | `PANE_ON_INPUT` goes (a box draft is a box's, not an input's). `PANE_OPEN` keeps "The action editor has changes not applied yet. Apply or discard them first." (`binding_builder.rs:20-21`; 15 BINDING-FLOW-PANE-CHECK: "the same refusal and sentence as today"). |
| Q7 `bindings.list` rows | `actions` are names (13 S71: "the names of the boxes the binding reaches, in connection order"), each as `bindings.get`'s `boxes[].name`. `input.name` (13 S71; today's `binding_row` sends `input: {type, id, direction?}` with no name, `app/shell/data_calls/helpers.rs:299-329`) is the control's own title as its binding page row shows it with no custom name: the stick's name for it, from the real `fn input_name(&self, device: &str, kind: InputType, id: i64) -> Option<String>` (`app/layout_world.rs:56`, through the program's `AppInputNames`), else the default label of the forms' one naming rule (`fn input_label(&self, kind: InputType, ident: i64, _guid: &str) -> String`, `app/editor_world.rs:149`). E2E names rows by it (`bf/e2e:test/behaviour/test_binding_flow.py:330, 350`). `input.custom_name` and `inherited_from`: USER 10 a) (taken overnight; `custom_name` is a stage 1 statement of 13 S71 anyway). The row drops `index` (13 S71: no index) and keeps `behavior` and `note` (the start's Treat as and Note, which `bindings.set {note?, treat_as?}` writes). |
| Q8 `bindings.get` | `id` is a binding's id (its start); a box id is `not_found`. `boxes` = real `FlowGraph::covered_by(&self, starts: &[&str]) -> Vec<BoxId>` (`core/flow/graph.rs:188`), so the box `bindings.disconnect` leaves unreached still shows under its binding. A box's `place` is its saved place (R4). |
| Q9 answers | `bindings.add` answers `{id, box, changed, undo: true}` (`action_id` goes; the MCP tool and its test follow). `actions.types`' `settable` goes. |
| Q10 refusal codes | Before the model is asked: running is `not_ready` with `RUNNING`; a settings dialog with edits is `not_ready` with `PANE_OPEN` (`edit_check`); an unknown id is `not_found`. Every `Refusal` the model then gives is `refused` with its sentence (13 S187). |
| Q11 ctl | Nothing changes: `N/ctl/src/cli.rs` and `help.rs` hold no bindings text (the call help comes from `claude/control-api-help.json`, which the lead regenerates at the end). Both leave the block. |
| Q12 `bindings.connect {action, order}` | `add_box_after(from, point, kind, env)` then `move_connection(id, earlier = true)` as often as needed, all inside one `capture_change` (one journal step). |
| Q13 `reached_boxes` | The contract follows the code: real `pub fn reached_boxes<'a>(profile: &'a Profile, start: &str) -> Vec<&'a Element>` (`core/usages.rs:162`) and `reached_boxes_in` (`:168`). |
| the journal (lead item B-14) | The journal records with `capture_change` and puts back with `play_change` (real, `undo_record.rs:326, 345`), so a box left unreached and unlaned is never dropped by a rule (closes C-3 / U-10). |
| `tools/gremlin_mcp/server.py` (2,530 lines) | `test/unit/test_file_sizes.py` reads only `.rs .qml .js .cpp .h` under `native/ qml/ plugins/ action_plugins/` (`:18-19`), so nothing guards `tools/`, and the file is already past 1,500. The two new tools `gremlin_bindings_connect` and `gremlin_bindings_disconnect` go in a new `tools/gremlin_mcp/bindings_tools.py`, imported by `server.py` as it imports `more_tools` (`:2522-2524`); `N/app/tests/control_api_guard.rs`'s list of tool files (`:285`, `["server.py", "more_tools.py"]`) gains `"bindings_tools.py"`. `server.py` itself is not split in this wave: its size is a known gap the lead records on page 13 section 10 (and that the guard covers neither `tools/` nor `theme/`). |
| `bindings.add` and the new box's own start (05 S115, S120; L5) | A gap from the spec, so it is fixed (change control rule 3): a Map to vJoy made by `bindings.add` or the plugin Applier starts on the first claimed output not used in its mode (05 S115), and a Merge Axis or Dual Axis Deadzone gets its "<name> N" label (05 S120). Both take `env = backend.new_box_env(kind, input)` before the lend (R7) and call `backend.start_new_box(m, &box_id)` inside the same `capture_change`, right after the box is made and before the call's `settings` are written, so a setting the caller gives wins over the new box's default. None installed: `CreateEnv::default()` and no start (L5). Tests: `bindings_add_gives_a_new_vjoy_box_a_free_output` and `the_applier_names_a_new_merge_axis_box` (fail today: no start). |
| wave 1's leftovers (`plugin_table` is deleted on `bf/stage1`) | API's files still read `gremlin_actions::plugin_table::PLUGINS`: `app/binding_builder.rs:130` (`action_title`, a second copy of the real `action_registry::shown_name`, `core/action_registry.rs:173`), `app/shell/data_calls/bindings_read.rs:89` (the `actions.types` rows), `bindings_write.rs:154` and `data_calls/tests.rs:616`. `action_title` goes and its callers use `shown_name`; the readers use `action_registry::all()` / `get(tag)` (Wait listed, Reference not, 13 S71). |
| expected outputs (wave 3 addendum F1, L1 a)) | API owns and updates its crate's expected outputs that the fixture run reports. |

**Names API gives others** (frozen): `api_journal::Step { profile: u64, text: String, change: Option<ModelChange>,
settings: Option<(Settings, Settings)>, replay: Option<Replay> }` (`inputs` and `Touched` go); in
`data_calls/helpers.rs` `pub(super) fn recorded<T>(model: &mut ProfileModel, text: String, f: impl FnOnce(&mut
ProfileModel) -> Result<T, CallError>) -> Result<(T, Step), CallError>` (`capture_change`; on an error
`play_change(&change, true)` and no step; else `mark_api_changed(change.inputs())`), `pub(super) fn edit_check(model:
&ProfileModel) -> Result<(), CallError>`, `pub(super) fn refusal_error(r: Refusal) -> CallError`; in
`app/binding_builder.rs` `pub(crate) fn settings_have_edits(model: &ProfileModel) -> bool`. `snapshots`, `put_back`,
`step_of`, `find_binding`, `find_binding_holding`, `pane_check` go.

Files gained: `app/shell/data_calls/bindings_connect.rs` (new), `data_calls/parts.rs`, `data_calls/parts_tests.rs`,
`tools/gremlin_mcp/README.md`, `tools/gremlin_mcp/bindings_tools.py` (new). Lost: `N/ctl/src/cli.rs`,
`N/ctl/src/help.rs`. Tests: the block's, plus `a_held_settings_dialog_refuses_bindings_set_as_not_ready` (reads
`settings_have_edits`), `a_journal_steps_change_mode_target_follows_a_rename`, `bindings_add_gives_a_new_vjoy_box_a_free_output`,
`the_applier_names_a_new_merge_axis_box`.

### 2.6 APPREAD

| Item (prep `w2prep-appread.md`) | Answer (LEAD) |
|---|---|
| `reached_boxes` `Vec<&Element>` vs the contract's `Vec<BoxId>` | The code wins (2.5 Q13). |
| Q1 `device_names.rs`, `main_facts.rs`, `options_host.rs` with nothing to change | Leave them unless the compile shows otherwise; say so in the report. |
| Q2 golden JSON | Remove only the `"tag": "root"` first entries of the `sequences` walks (the inputs the Rust test feeds); the `["root", ""]` pairs under `"seqs"` are recorded Python output no test reads and stay. |
| Q3 script callback ids | Start id `format!("{box_id}:start")`, connection id `format!("{box_id}:link")`, point `flow::OUT`; an undeclared kind shows the points its connections name; the engine builds the box by its registered factory. |
| Q4 fixtures edited as strings in `seed_and_hooks.rs` | Read the committed converted fixtures first; if their ids differ from what the code assumes, stop and ask. |
| `app/profile_host.rs:939-951` (late item: the `#[cfg(test)]` wrapper `create_action(&self, tag, behavior, item: Option<&ItemRef>, reuse: bool)` over the old model call) | APPREAD gets these lines only: the wrapper goes, and its four test callers (`app/profile_host/tests.rs:1214, 1315, 1323, 1326`) make their boxes with `let env = host.create_env_for(tag, behavior);` first and then `add_box(kind, input, lane, None, &env)` inside `with_open`: the real `create_env_for` (`app/profile_host.rs:933-938`) runs `self.env.ensure_logical(..)` and `create_env`, which call the program, so it is taken before the lock (R7), as the wrapper it replaces did (`:949-950`). The rest of `profile_host.rs` has no wave 2 change. |
| expected outputs (wave 3 addendum F1, L1 a)) | APPREAD owns and updates its crate's expected outputs that the fixture run reports. |
| wave 1's leftovers (`WAVE1-MERGE-REPORT.md`) | APPREAD's callers of deleted readers: `app/hardware_world.rs:16, 195`, `app/layout_pages.rs:37, 570`, `app/monitor_tap.rs:81`, `app/test_mode/screens.rs:14, 199, 205`, `app/trace_targets.rs:17, 100`, `app/viewer_owners.rs:49, 381`; the `Binding` literals in `app/doctor_checks/profile/tests.rs:52` and `app/scripts.rs:536` get `plugin_command: None`. |

Files gained: `app/profile_host.rs` (lines 939-951 only), `app/profile_host/tests.rs` (the four callers only).
`app/layout_pages/install.rs` is PAGEBACK's; `app/profile_host.rs` needs no restore line (2.12). Tests: the block's.

### 2.7 FORMS-A

The cluster's shared contract (FORMS-A defines; FORMS-B and FORMS-QML use). It replaces contract 3.5's "Record /
EditorWorld / CallCx" text where they differ.

**L1. `Record`** (`ui/action_editor_backend.rs`; real today `:172-187` with `at`, `node`, `parent`, `action`,
`enumeration_index`, `pending`, `released`):

```rust
/// One open editor: the box draft it edits.
#[derive(Debug, Clone)]
pub struct Record {
    pub handle: Handle,
    /// The box's kind (its `type`): what `TagCalls` and `open_handles` go by.
    pub tag: String,
    /// Always `ItemRef::Draft` of the box draft the form was opened with (contract 3.5).
    pub item: ItemRef,
    /// The box's id.
    pub action: String,
}
impl Record {
    /// The draft this editor edits (None only for a record a test builds by hand).
    pub fn draft(&self) -> Option<DraftId>;
}
```

`node`, `parent`, `pending`, `released` go, and so does `enumeration_index` (replaces 3.5's "`enumeration_index`
stays": it only sends `inputItemChanged(row)`, `map_to_xbox.rs:183`, `base_calls.rs:584-590`, and a box draft has no
row, so the notice would name row 0; see L14).

**L2. Opening and closing.** Real today `pub fn open_editor(&self, at: &BindingAt, node: usize, enumeration_index:
i64) -> Option<Handle>` (`:495`). After: `pub fn open_box_editor(&self, draft: DraftId) -> Option<Handle>` (the
editor of an open box draft, a new handle each call; None when no such draft is open; the kind is the box's `type`;
`TagCalls::opened` runs as today); `close_editor(&self, handle: Handle)` (`:532`), `record(&self, handle: Handle) ->
Option<Record>` (`:545`), `open_handles(&self, tag: &str) -> Vec<Handle>` (`:551`) unchanged. `tree`, `sync_tree`,
`put_tree`, `redraw`, the `trees` field and `behavior_of`'s tree walk go. `outlived_binding` (`:631`) becomes
`outlived_draft`: true when `record.draft()` is None or `model.draft_box(d)` is None, so a form that reads once more
after OK or Cancel gets None with no log line.

**L3. `CallCx`.** `with_action` (real `:205`) goes; about 80 call sites in `ui/action_editor_backend/**` and FORMS-B's
three backend files switch to:

```rust
impl CallCx<'_> {
    pub fn port(&self) -> &dyn ProfilePort;    // unchanged
    pub fn world(&self) -> &dyn EditorWorld;   // unchanged
    /// The draft's settings now, a copy: the box's `<action id type>` and its settings, never its `<place>`,
    /// `<connect>` or `<lane>` (`flow::settings_of`).
    pub fn settings(&self) -> Result<Element, EditorError>;
    /// Reads the open profile with the draft's settings beside it (what reaches the box, the modes, other boxes).
    pub fn with_settings<T>(&self, f: impl FnOnce(&ProfileModel, &Element) -> Result<T, EditorError>)
        -> Result<T, EditorError>;
    /// Edits a copy of the draft's settings; when `f` answers Ok the copy becomes the draft's
    /// (`ProfileModel::set_draft_settings`). Nothing reaches the box until OK (05 S21, 16 S127).
    pub fn write_settings<T>(&self, f: impl FnOnce(&ProfileModel, &mut Element) -> Result<T, EditorError>)
        -> Result<T, EditorError>;
    /// How many of the box's connections leave from points that settings `after` no longer have (16 S23; 05 S49,
    /// S192): the live box's `points_of(box)` counts for every point not in `action_registry::point_names(tag, after)`.
    pub fn connections_lost_by(&self, after: &Element) -> Result<u32, EditorError>;
    /// The box's input type name (L6).
    pub fn behavior(&self) -> Result<String, EditorError>;
}
```

Real names it builds on: `draft_settings(&self, draft: DraftId) -> Option<&Element>` (`box_drafts.rs:113`),
`set_draft_settings(&mut self, draft: DraftId, settings: Element)` (`:119`), `draft_box(&self, draft: DraftId) ->
Option<&str>` (`:198`), `item_input(&self, item: &ItemRef) -> Option<&Input>` (`:206`), `points_of(&self, id: &str)
-> Vec<(String, u32)>` (`flow_edit.rs:454`), `input_type_of(&self, id: &str) -> Option<InputType>` (`:447`),
`flow::settings_of(action: &Element) -> Element` (`core/flow/xml.rs:156`), `action_registry::point_names(tag: &str,
settings: &Element) -> Vec<String>` (`core/action_registry.rs:185`). A family that finds it needs `&mut ProfileModel`
for anything but the box's own settings stops and tells the lead.

**L4. `EditorWorld`** (FORMS-A defines; FORMS-B's `app/editor_world.rs`, FORMS-A's test world and PAGEBACK's
`ui/sensitivity_world/qt.rs` implement it):

```rust
pub trait EditorWorld: Send + Sync {
    fn device_name(&self, guid: &str) -> String;
    fn input_label(&self, kind: InputType, ident: i64, guid: &str) -> String;
    fn plugin_file(&self, relative: &str) -> String;
    fn qml_file(&self, relative: &str) -> String;
    fn action_priorities(&self) -> Value;   // kept (integrated): `offered` reads the person's order through it
    fn create_env(&self, behavior: InputType) -> CreateEnv;
    fn create_env_for(&self, _tag: &str, behavior: InputType) -> CreateEnv { self.create_env(behavior) }
    /// A new box's own start (Map to vJoy 05 S115; Merge Axis and Dual Axis Deadzone "<name> N" 05 S120; Map to
    /// Logical Device 06 S92), inside the profile's lock: the world must not call the port. It reads what the box is
    /// for from the model: the input of the first start that reaches it (`FlowGraph::of(model.document())
    /// .starts_reaching(action)`, first in order), else its `<lane mode>`.
    fn start_new(&self, model: &mut ProfileModel, tag: &str, action: &str);
    fn action_feedback(&self, model: &ProfileModel, action: &Element) -> Vec<Value>;
    fn trace(&self, control: &str, text: &str);
    fn trace_on(&self) -> bool;
    fn later(&self, name: &str, arg: i64);
    fn keep_sound(&self, _device: &str, _source: &std::path::Path) -> Result<String, String> { /* as today */ }
}
```

Out: `binding_redrawn`, `editor_objects` (3.5) and `actions_for` (its one caller, `base_calls::compatible_inputs`,
`:264-283`, goes with the child lists; replaces 3.10a's "keeps its signature"). (integrated: cluster B also deleted
`action_priorities`; it stays, because EDBACK's panel and menus and the rows' Insert now read the person's order
through `RustEditorBackend::offered`, L17.) `start_new` loses its `item: &ItemRef` (real today `:98`): a new box has
no draft and, on empty chart, no input; the graph is the one source. `ProfileModel::document(&self) -> &Profile`
exists (`core/profile_model/load.rs:280`).

**L5. A new box's own start, one way for every adder** (SEAM with EDBACK, PAGEBACK, API):

```rust
impl RustEditorBackend {
    /// What a new box of `kind` for `input` reads from the program (05 S164): `EditorWorld::create_env_for`, so a
    /// Map to Logical Device first makes the Logical Device's control of its type. Call it before the profile's lock
    /// (R7). `input`: the type the caller offered kinds for.
    pub fn new_box_env(&self, kind: &str, input: InputType) -> CreateEnv;
    /// A just-made box's own start (05 S115, S120; 06 S92): `EditorWorld::start_new` for its kind. Call it inside the
    /// same `record_step` (or `edit_step`) closure as `add_box` / `add_box_after`: the box and its start are one step.
    pub fn start_new_box(&self, model: &mut ProfileModel, box_id: &str);
}
```

Callers: EDBACK's `add_box` and `insert_item`, PAGEBACK's `ProfileEdits::insert_item` (2.14), through
`action_editor_backend::installed()`; none installed (headless tests): `CreateEnv::default()` (real `#[derive(Default)]`,
`core/profile_model/validity.rs:31`) and no start. The hand list `START_NEW` (`:349-354`) goes: `start_new` matches on
the tag itself (`app/editor_world.rs:203-210`). The control API's `bindings.add` and the plugin Applier use it too
(2.5: 05 S115 and S120 hold for every new box).
Real: `add_box(&mut self, kind: &str, input: InputType, lane: Lane, place: Option<Place>, env: &CreateEnv) ->
Result<BoxId, Refusal>` (`flow_edit.rs:167`), `add_box_after(&mut self, from: &str, point: &str, kind: &str, env:
&CreateEnv) -> Result<(BoxId, ConnectionId), Refusal>` (`:188`).

**L6. Base properties** (FORMS-A rules, FORMS-B bridges). `BaseProp` (`base_calls.rs:47-61`) loses `SequenceIndex`,
`RootActionId`, `LastInContainer`; `compatibleActions` and the invokables `getActions`, `appendAction`, `dropAction`,
`removeAction` go from every bridge's `BEGIN BASE` block and from `action_base!` (`action_editor_models/qt_support.rs:
240-335`); `BaseState.is_root` goes and `ActionBase::new` loses `is_root` (their only QML readers are the tree editor's
files and the ten forms' lists). Every model keeps: `inputType`, `name`, `qmlPath`, `icon`, `userFeedback`,
`sharedWith`, `isValid`, `id`, `canChangeActivation`, `actionBehavior`, `actionLabel` (read/write), `activateOnPress`
(read/write), `activateOnRelease` (read/write), the signal `actionChanged`. Rules: `actionBehavior` is `""` for a box nothing
reaches (`FlowGraph::of(model.document()).starts_reaching(box)` is empty, real `pub fn starts_reaching(&self, id: &str)
-> Vec<StartRef>`, `core/flow/graph.rs:213`): the user's stage 1 question 7 a) (21:15) shows such a box's every type
part until a connection gives it a type. Otherwise it is the name of the real `input_type_of(box)` (16 S6, 05 S164;
the Treat as type of what reaches it, as wave 3 C1 requires: "A start works as its Treat as",
`core/profile_model/flow_edit.rs:445-448`). `inputType` = `input_type_of(box)`, else the kind's first accepted input,
else button (labels and offers only). `CallCx::behavior()` answers the same text as `actionBehavior`. Axis Delta and
Hat as Buttons keep answering "button" for `actionBehavior` (`:575`) when something reaches them. `isValid` and `userFeedback` read the draft's
settings. `sharedWith` lists the other starts that reach the box (`starts_reaching`).

**L7. Names, forms and icons from the registry.** `qml_file`, `icon`, `is_unknown`, `display_name` (`:260-341`) read
`action_registry::get(tag)` / `shown_name`; `tag_of_name` goes with `library_create`. One helper `fn form_file(world:
&dyn EditorWorld, tag: &str) -> Option<String>` strips the declaration's `action_plugins/` prefix and calls
`plugin_file`; a test asserts every declaration's `form` starts with `action_plugins/`. An unknown kind's editor stays
`qml/UnknownAction.qml` (16 S5). UI tests that name a kind call `gremlin_actions::registry::install()` first.

**L8. QML members of the changed models** (FORMS-A rules, FORMS-B bridges, FORMS-QML uses):

| Model (bridge file) | Members after | Members that go |
|---|---|---|
| `ChainModel` (`action_editor_effect_editors_bridge.rs`) | `timeout`; `steps` (int, read/write, NOTIFY `changed`; below 1 refused, L10); `connectionsLostBy(int steps) -> int` | `chainCount`, `addSequence()`, `removeSequence(int)` (`:701`, `:801`) |
| `HatButtonsModel` (same) | `buttonCount` (int, 4 or 8); `buttonName(int)`; `connectionsLostBy(int count) -> int` | `actionsDroppedBy(int)` (`:694`) |
| `WaitModel` (new, `action_editor_simple_editors_bridge.rs` between the `// BEGIN EDITOR` markers) | the base members; `waitMs` (int), `repeatMode` (string: `hold`, `count`, `toggle`), `repeatCount` (int), all read/write, NOTIFY `changed` | |
| `ConditionModel` (`action_editor_condition_model_bridge.rs`) | as today; `conditionOperators` gains `{text: "Current Mode", value: "6"}` (a string, like the other entries; W2-SYNC, the lead confirmed); `addCondition(int kind, QString mode)` (was `addCondition(int)`, `:388`): `mode` used only by a mode test, "" = L12's fallback | |
| `ModeConditionModel` (new, same bridge; one entry of `conditions` per mode test) | `conditionType` (QString `"current_mode"`, CONSTANT); `isValid` (false for an empty list, 16 S44); `modes` (QStringList); `allModes` (QStringList, the profile's modes in Manage Modes' order); `setMode(QString name, bool on)`; NOTIFY `modesChanged` for the three | |
| `MergeAxisModel`, `DualAxisDeadzoneModel` (`action_editor_group_b_bridge.rs`) | the operation list, Inner/Outer, First axis / Second axis (how they are set: USER 5) | `mergeActionList`, `mergeAction`, the deadzone list and their "+" (`group_b.rs:394, :489-540, :572, :597, :658, :739`) |
| `UnknownActionModel` (`action_editor_models.rs`) | `note` and the base members | the four declarations and `rootActionId` |

**L9. Behind L8.** Real today `hat_actions_dropped_by(cx, count: i64) -> Result<i64, EditorError>` (`:638`) and
`hat_set_button_count(cx, count: i64) -> Result<bool, EditorError>` (`:646`). After:
`pub fn hat_connections_lost_by(cx: &CallCx<'_>, count: i64) -> Result<i64, EditorError>`,
`pub fn chain_connections_lost_by(cx: &CallCx<'_>, steps: i64) -> Result<i64, EditorError>` (both build a copy of the
draft's settings with the new count and call `CallCx::connections_lost_by`), and `hat_set_button_count` (same
signature) writing the draft through `write_settings`. Chain's `steps` is a table field (`simple_get(h, "chain",
"steps")`, `simple_set(.., "steps", Val::I(..))`). `fields::hat_dropped_by` and `Kind::ChainSequences` go.

**L10. The table rules** (`ui/action_editors/simple.rs`; `ui/action_editor_backend/fields.rs`). New
`Rule::AtLeast(i64, &'static str)`: a value below the number is refused with `SlotError::gremlin(message)` and not
written; otherwise as `Plain` (16 S29; the form's own `from: 10` stays):

```rust
ModelSpec { name: "chain", props: &[
    p("timeout", "timeout", "changed", Rule::Plain),
    p("steps", "steps", "changed", Rule::AtLeast(1, "A Chain has at least 1 step.")),
], notifies: &[] },
ModelSpec { name: "wait", props: &[
    p("waitMs", "wait_ms", "changed", Rule::AtLeast(10, "The wait time is at least 10 ms.")),
    p("repeatMode", "repeat_mode", "changed", Rule::OneOf(&["hold", "count", "toggle"], "Received invalid repeat mode {value}")),
    p("repeatCount", "repeat_count", "changed", Rule::AtLeast(1, "Count plays at least 1 round.")),
], notifies: &[] },
```

The `hat_buttons` spec stays (`buttonCount` `Rule::ReadOnly`, `:411-414`, written through `hat_set_button_count`); the
`root` spec (`:572-576`) goes. `FIELDS`: `("root", &[])` out; `("chain", …)` loses `chain_sequences`, gains
`i("steps", "steps")`; `("wait", &[i("wait_ms", "wait-ms"), s("repeat_mode", "repeat-mode"), i("repeat_count",
"repeat-count")])` in. Guard test: every `FIELDS` tag is a registry tag.

**L11. The factory** (`ui/action_editors.cpp`, between `// BEGIN FACTORY` and `// END FACTORY`, `:36-123`): the
`root` and `reference` branches and the Reference bridge's `#include` (`:7`) go; a `wait` branch
`made<WaitModel>(handle, parent)` comes; in `gremlin_ui_new_cond_editor` (`switch (kind)`, cases 0-4) `case 5: return
made_ref<ModeConditionModel>(parent, handle, key);` comes. No header change.

**L14 (FORMS-A part). The editors' `inputItemChanged` goes.** `Record.enumeration_index`,
`BaseState.enumeration_index`, `SimpleState.enumeration_index`, `After::Item`, `Effect::ItemChanged` (`ui/action_editors.rs`
`:44`, `:67`), the `Later("inputItemChanged", …)` effects, `base_calls::item_changed` (`:585`) and Map to Xbox's
returned row (`map_to_xbox.rs:183`). The program notice `Notice::InputItemChanged` stays (the Device Bindings page sends
it, `ui/backends/hardware_layout.rs:204`).

**L15. `BoxForm`** (new `ui/box_form_model.rs`; QML `import Gremlin.Backend`, `BoxForm { draft: n }`):

```rust
#[qobject] #[qml_element]
#[qproperty(i64, draft, READ = draft_get, WRITE = draft_set, NOTIFY = action_changed)]   // the DraftId number; 0 none
#[qproperty(QVariant, action, READ = action_get, NOTIFY = action_changed)]                // the form's model (null: none)
type BoxForm = super::BoxFormRust;
```

Setting `draft` lets go of the old one (`close_editor(handle)`, `delete_later(address)`) and opens the new one
(`open_box_editor(DraftId::from_number(n))` with `n` from `u64::try_from(draft)`, a negative being no draft: the real
`pub fn number(self) -> u64` / `from_number(n: u64)`, `box_drafts.rs:42, 47`, and QML's `qint64` holds the same number
as `edit_box`'s `draft`; then the real `action_editor_models::new_editor(tag: &str, handle: u64,
parent: usize) -> usize` with parent 0); `action` is the real `editor_object_variant(address)`
(`action_editor_models.rs:32`). Its `Drop` lets go the same way. No Qt parent, no new C++, no `Threading` (Qt thread
only). Rules stay in `action_editor_backend.rs`; the file holds the bridge and a thin impl. Merge-only lines: section 5.

**L16. `ActionRegistry`** (new `ui/action_registry_model.rs`, replaces 3.10's `ActionKinds {}` in
`ui/action_kinds_model.rs`: every form imports `"../../qml/action_kinds.js" as ActionKinds`, e.g.
`ChainAction.qml:10-15`, so a Backend type of that name would clash in all 27 forms):

```rust
#[qproperty(QString, kinds_json, cxx_name = "kindsJson", READ = kinds_json_get, CONSTANT)]
#[qproperty(QString, headings_json, cxx_name = "headingsJson", READ = headings_json_get, CONSTANT)]
type ActionRegistry = super::ActionRegistryRust;
pub fn kinds_json() -> String;     // no Qt: [ActionDeclaration::to_json() + "heading_title": Heading::title()], in all() order
pub fn headings_json() -> String;  // no Qt: [{"heading": "map_to", "title": "Map to"}, …] in offered::HEADING_ORDER
```

Real: `ActionDeclaration::to_json(&self) -> serde_json::Value` (`core/action_registry.rs:93`; `heading` in snake
case: `map_to`, `axis_and_hat`, `logic_and_timing`, `other`). No thread.

**L17. The offered kinds** (`ui/action_editors/offered.rs`; replaces 3.10a's signature):

```rust
pub const HEADING_ORDER: [Heading; 4] = [Heading::MapTo, Heading::AxisAndHat, Heading::LogicAndTiming, Heading::Other];
#[derive(serde::Serialize)] pub struct OfferedKinds { pub quick: Vec<OfferedKind>, pub groups: Vec<OfferedGroup> }
#[derive(serde::Serialize)] pub struct OfferedGroup { pub title: String, pub kinds: Vec<OfferedKind> }
#[derive(serde::Serialize)] pub struct OfferedKind { pub tag: String, pub name: String }
/// None: every kind (Fits off, 05 S4). The person's order and hidden kinds over `action_registry::offered_for` (or
/// `offered_order` for None) through `base::compatible_actions` (`ui/action_editors/base.rs:300`), its one rule.
pub fn offered_kinds(input: Option<InputType>, vjoy_output: bool, priority: &serde_json::Value) -> OfferedKinds;

impl RustEditorBackend {
    /// (integrated, new) `offered_kinds` with the person's order (`world.action_priorities()`) and whether a vJoy
    /// output exists (`world.create_env(input or button).vjoy_first.is_some()`, as `app/editor_world.rs:169` does
    /// today). Outside the profile's lock (R7).
    pub fn offered(&self, input: Option<InputType>) -> OfferedKinds;
}
```

`quick` = the first three; `groups` = the rest by heading in `HEADING_ORDER`, not repeating the quick three (05 S8;
`ActionNode.qml:449-455` starts the groups at `i = 3`); an empty heading is left out; a damaged priority list gives the
default order, never an empty menu (05 S6). A test with a `match` over `Heading` fails to compile when a heading is
added and `HEADING_ORDER` is not. `compatible_actions` loses its `tag != "root"` filter.

**L18. `options_window::default_order()`** (real `pub fn default_order() -> Vec<(String, bool)>`,
`ui/options_window.rs:382`): `action_registry::offered_order()` mapped to `(shown_name(tag), true)` (Wait in,
Reference out). CONVWIN takes its names from it (2.15).

| Item (prep `w2prep-forms-a.md`) | Answer (LEAD) |
|---|---|
| §6 Q1 who makes a draft's editor object | L15 `BoxForm`: its life follows the dialog's, so a dialog closed by × can't leak a record. |
| §6 Q2 `start_new` has no caller | L4, L5. |
| §6 Q3 delete `rootActionId`, `sequenceIndex`, `lastInContainer`, `compatibleActions`, `is_root` | L6: all, FORMS-A (`BaseProp`, rules) and FORMS-B (bridges, `action_base!`) in batch 8. |
| §6 Q4 `actions_for` with no caller | L4: deleted; `action_priorities` kept (integrated). PAGEBACK's `sensitivity_world/qt.rs` loses three stubs. |
| §6 Q5 do groups repeat the quick three | L17: no. |
| §6 Q6 Wait's model; the 10 ms minimum | L8, L10, L11: FORMS-B writes `WaitModel` (bridge; impl in `action_editor_models/simple_editors.rs` on Tempo's pattern `:193-223`); FORMS-A writes the `wait` `ModelSpec`, `FIELDS` entry and factory branch. |
| §6 Q7 unnamed `action_editor_models/*` files | FORMS-B (section 4). |
| §6 Q8 Python goldens replay by `(root, node)` | USER 3. Write everything else first. |
| §6 Q9 Merge Axis' `FamilyWorlds.lists` | Stays for its operation list (`merge_axis.rs:35-55`); the pick list's use in `axis_pair.rs` goes (FORMS-B). |
| §6 Q10 ui tests install the registry | L7: yes. |
| §6 Q11 / §8 `kinds_json` spelling | L16. |
| §8 Chain `steps`, "connections lost" spelling | L8, L9. |
| §6 (a) `settings()` / `write_settings(f)` | L3. |
| §6 (d) `Record` fields | L1. |
| §1 a box's input type; Axis Delta and Hat as Buttons keep button | L6. |
| §1 strip the `action_plugins/` prefix | L7, with the guard test. |
| §1 `fields.rs`, `registry.rs`, `base.rs`, `simple.rs` | L10; `registry.rs` `TAGS` 10 to 9, its test compares with `action_registry::all()` after `install()`. |
| §1 `detached.rs`, `play_sound.rs` | `record.at.item` to `record.item`; real `open_detached(&self, id: String, curve: Curve, deadzone: [f64; 4]) -> Handle` (`detached.rs:140`), `detached_data`, `close_editor` keep their signatures (SEAM with PAGEBACK). |
| §1 `options_window.rs` only `default_order()` | L18; `options_window_model.rs`, `backends/options_window/layout.rs` stay listed, untouched unless the compile says otherwise. |
| §1 `testdata/detached.json` | The checkpoint B fixture run converts JSON string values holding old-layout XML; FORMS-A rewrites by hand only what the run's report lists. |
| §1 `unknown_tests.rs` fixture | Its own `testdata/unknown.xml`: a v17 profile whose box `type="future-thing"` keeps a `<connect>` and a `<place>` (16 S5); `open() -> (Arc<FakePort>, RustEditorBackend)` and `editors(port, backend) -> Vec<(String, Handle)>` keep their signatures (FORMS-B's `action_editor_models/unknown_tests.rs` calls them). |
| §3 05 S135 | FORMS-A's `Spec:` lines leave 05 S135 out (ROWS-QML's block carries it). |
| §4 tests | Kept: `chain_steps_is_a_setting_and_points_are_counted`, `hat_count_change_counts_the_connections_that_would_go`, `the_add_action_menu_defaults_list_wait_and_no_reference` (`default_order().len()` = `action_registry::all().len()`), `kinds_json_has_every_kind_in_the_json_form` (vs `test/golden_files/action_registry.json` plus `heading_title`, in `ui/action_registry_model.rs`'s tests, no Qt). Added: `a_new_box_gets_its_own_start`, `an_editor_whose_draft_is_gone_reads_nothing_without_an_error`, `offered_reads_the_persons_order_from_the_world`, `a_box_form_gives_the_drafts_model_and_lets_it_go` (Qt, off-screen, child process like `unknown_tests.rs`, asserting the platform is offscreen first), `an_unreached_box_has_no_behavior` (question 7 a); fails today: no box model). The prep's other §4 tests all stay: `a_box_editor_opens_by_its_draft_and_gets_its_form_from_the_registry`, `names_forms_and_icons_are_the_registrys`, `the_fields_table_and_the_families_follow_the_registry`, `edits_go_to_the_draft_until_ok`, `an_unknown_kind_opens_its_note_page`, `a_detached_response_curve_editor_answers_as_python`, `offered_kinds_keeps_the_persons_order_and_hides_a_hidden_kind`, `offered_kinds_puts_wait_under_logic_and_timing_and_never_reference`, `the_wait_editor_reads_and_writes_its_three_settings`. FORMS-A also owns and updates its crate's expected outputs that the fixture run reports (wave 3 addendum F1, L1 a)). |
| §6 cxx-qt pitfall | Neither new element posts to the Qt thread; no `Threading`. |

Files gained: `ui/box_form_model.rs`, `ui/action_registry_model.rs` (both new; the second replaces the contract's
`ui/action_kinds_model.rs`), `ui/action_editor_backend/testdata/unknown.xml` (new),
`ui/action_editors/offered/tests.rs` (new), `ui/action_editors.rs` (the `Effect` enum only; its `pub mod` lines stay
merge-only). Deletes as the block.

### 2.8 FORMS-B

FORMS-B codes against 2.7's L1-L11 and L14-L17.

**L12. The Condition's mode test** (engine `ui/action_editors/condition.rs`, backend
`ui/action_editor_backend/condition.rs`, model `ui/action_editor_models/condition_model.rs`). `Kind::Mode`:
`from_value` 6, `name()` `"current_mode"` (3.1), shown "Current Mode"; `kind_index` (`condition_model.rs:67-74`)
`Kind::Mode => 5`. The engine's `Cond` carries the mode list; `is_valid` is false for an empty list; the JSON gains
`modes`. `add_condition(Mode, mode)` starts with `[mode]`; with `mode` "" it starts on the mode of the input of the
first start that reaches the box (`item_input(&record.item)`), else the box's `<lane mode>`, else the profile's first
mode, so a new test is never an empty list. Mode names come from bf/cond's `actions/condition/mode_test.rs`
(`CURRENT_MODE`, `is_mode_test`, `modes_of`) where they fit. On screen the Add Condition list shows **Current Mode**;
the row reads "current mode is" and one check box per profile mode (glossary row 292). If the backend `condition.rs`
(1,288 lines) would pass 1,400, its mode part moves first into `ui/action_editor_backend/condition/mode.rs` (a pure
move in its own commit). Which mode the dialog passes: USER 14 (the property is the same either way).

**L14 (FORMS-B part).** The bridges' and `simple_support.rs`'s `inputItemChanged` uses go, and
`app/editor_install.rs:55-58`'s mapping of the editor's `"inputItemChanged"`.

| Item (prep `w2prep-forms-b.md`) | Answer (LEAD) |
|---|---|
| §7 Q1 the unnamed `ui/action_editor_models/*` files and `unknown_tests.rs` | FORMS-B (section 4). |
| §7 Q2 QML names for the mode test, Chain steps, connections lost | L8 (`addCondition(kind, mode)`, `ModeConditionModel`). |
| §7 Q3 which mode for a new mode test | USER 14 for what the dialog passes; the fallback is L12. |
| §7 Q4 `condition.rs` 1,288; `macro_editor.rs` 1,429 | L12's split if needed; `macro_editor.rs` only loses its one `host::` tree call. |
| §1 bridges | L6, L8. |
| §1 `axis_pair.rs` | `new_instance`, `pick_list`, `switch_facts`, `rule_line`, `here_of`, `ap_pick_list`, `ap_new` out; the test `a_merge_axis_editor_has_no_pick_list_call` in `axis_pair.rs`'s own `#[cfg(test)]` module. |
| §1 the mode test in the backend | L12 (from the form, the backend's rule as fallback); no `ConditionEnv` method. |
| §1 `cond_element`, `insert_condition` (SEAM with PAGEBACK) | One owner of a Condition's XML: FORMS-B keeps real `pub(crate) fn cond_element(cond: &Value) -> Result<Element, EditorError>` (`condition.rs:1177`) and `pub(crate) fn insert_condition(action: &mut Element, el: Element)` (`:1116`) with these signatures; `insert_condition` puts the test after the last `<condition>`, else at the end of the settings. PAGEBACK writes no copy. |
| §1 `app/editor_world.rs` | `actions_for` deleted (L4); `action_priorities` kept as today (`:156-166`). `start_vjoy`, `start_logical` (`:269-357`) read the box's input from the graph (L4) and lose their `item` arms. `start_axis_pair` (`:239-265`) names with `shown_name(tag)` and writes "<name> N" into both the kind's `label` (the run object needs it, `actions/merge_axis.rs:78`) and the box's `action-label` (what the dialog's label field edits and the chart shows). |
| §1 `EditorUi` | Keeps only `later`; `QtEditorUi { later }` and `app/editor_install.rs:157` keep their shape. |
| §1 `app/editor_worlds/*` | `curve_world.rs:66-68`, `picker.rs:38-39, :60` read `item_input(&record.item)`. |
| §4 `actions_for_comes_from_offered_for` | Dropped (the method is deleted; FORMS-A tests `offered_kinds`). |
| §4 `new_map_to_vjoy_start_reads_the_drafts_mode` | Renamed `a_new_map_to_vjoy_box_starts_on_a_free_output_of_its_mode` (a box reached from a start in mode Combat takes Combat's used outputs; a box alone in lane Combat too). Added: `merge_axis_boxes_are_named_merge_axis_1_then_2` (both properties). |
| §4 `a_new_mode_test_starts_on_the_editors_mode` | Two cases: `addCondition(6, "Combat")` gives `["Combat"]`, and "" (L12's fallback). |
| §4 `the_wait_model_properties_exist` | A source check over `action_editor_simple_editors_bridge.rs` (no Qt). |
| §5 goldens | USER 3 for any step removal; new hand tests for the mode test now. |
| §7 cxx-qt | `WaitModel`, `ModeConditionModel` follow `action_base!` / the condition models' `set_ref`; no `Threading`; the markers stay. |
| Merge Axis / Dual Axis Deadzone axes | USER 5 (with a) FORMS-B adds a setter from the listener's inputs to the two models). |

Files gained: `ui/action_editor_models/{effect_editors,simple_editors,simple_support,map_editors,response_curve}.rs`,
`ui/action_editor_models/unknown_tests.rs`, `app/editor_install.rs`, and, only if needed,
`ui/action_editor_backend/condition/mode.rs` (new). Lost: none.

### 2.9 FORMS-QML

| Item (prep `FORMS-QML.md`) | Answer (LEAD) |
|---|---|
| §5 Q1 how `attach` learns its window | (integrated: the window walk without `actionToken`, since the box dialog is inside the editor window, 2.2.) FORMS-QML adds `Commands.tokenOfItem(item)` to `theme/Gremlin/Menus/commands.js`: the token of the first ancestor (or the item) that is a registered window or its `contentItem` (`_windows[i].win === p \|\| _windows[i].win.contentItem === p`); "" when none; it walks `parent` only (a `Loader` or `createObject` item has its parent before completion) and never reads `Window.window`. `attach(item, type, specs, key)` (`qml/action_kinds.js:162`): the token is the window of `key` when given (the Script Manager's `"scripts"`), else `tokenOfItem(item)`, else the `"main"` window's. `_types` is keyed `type + "@" + token` (replaces 3.10's `type + "@" + key`); `attach` keeps the entry key with each node; `detach` and `run` find the entry by the item and never look the window up again. `_resolve` and `_wrap` take the entry key. None of the 21 `attach` callers changes; `SensitivityCurveEditor.qml` needs none (its window is registered, `SensitivityWindow.qml:434`). |
| `commands.js`: the three other additions (FORMS-QML owns the file, section 4) | (1) `function refused(sentence)` returns `{actionRefused: true, reason: String(sentence)}`; `runAction` answers a result with `actionRefused === true` as `{ran: false, reason}` (beside the `{error, code}` pass at `:697-699`); `runOwn` returns it as is (EDFRAME's runs, R3). `_findOrOpen` (`:452-471`) passes an opener's answer that is an object with a string `error` on as `{error, code}` (2), so SHELL's opener answers the closed update window with `not_ready` (13 S161); a true answer works as today. (3) Menu commands take arguments. Today `function trigger(id, kind)` (`:127-138`) calls `c.run()` with none and returns `true`, and `runAction`'s menu-command branch refuses any argument ("It takes none.", `:655-665`), so `window.open {id, args}` and `action.run {action: tools.bindingFlowEditor, args}` never reach a row's `run(a)`. After: `trigger(id, kind, args)` calls `c.run(args)` (`undefined` when the caller passes none, as the menus, shortcuts and palette do) and returns `false` when the command can't be used now, the run's answer when it is an object with a string `error` and a string `code`, else `true` (so a row whose `run` answers "" reads as ran). In `runAction`, a menu command accepts the names its row declares in `optional` (any other is `bad_args` naming them, "It takes none." when it declares none), and its wrapper is `run: function(g) { var r = trigger(id, undefined, g); return r === true ? undefined : (r === false ? null : r) }`, so an opener's `{error, code}` reaches the caller. Test: a case in `tst_action_kinds_windows.qml`'s file or a new `tst_commands_args.qml`: a row with `optional: ["device"]` gets `{device}` through `trigger` and `runAction`, and its `{error, code}` comes back (fails today: no arguments). |
| §5 Q2 Use This Axis | USER 5. Until answered: the instance row, "+", the rename dialog, the pick list and the lists go; the two axis rows and their Use This Axis buttons stay untouched. |
| §5 Q3 QML members | L8 (`addCondition` gains `mode`). |
| §5 Q4 the one-line note per form (05 S191) | A shared `qml/FormPointsNote.qml` (new; one wrapped `Label` with a width limit, so the growth check passes); each of the ten forms passes its own line (point words are form words, not point names). Condition "True and False are this box's two connection points: connect them on the chart."; Tempo "Short press and Long press are this box's two connection points: connect them on the chart." (05 S191); Double Tap "Single tap and Double tap are …"; Split Axis "Lower and Upper are …"; Axis Delta "Positive and Negative are …"; Dual Axis Deadzone "First and Second are …"; Merge Axis "This box has one connection point, for the merged axis: connect it on the chart."; Smart Toggle "This box has one connection point: connect it on the chart."; Chain "Each step is one of this box's connection points: connect them on the chart."; Hat as Buttons "Each direction is one of this box's connection points: connect them on the chart.". Wait's form says nothing more. The lead shows the ten lines at the picture compare. |
| §5 Q5 S46 | Nothing for FORMS-QML (the false point's label is EDBACK's chart); its `Spec:` lines leave S46 out. |
| §1 Split Axis, Axis Delta | Both keep their setting ("Split axis at", "Change threshold"); the note goes under it. |
| §1 Chain | A **Steps** row (`JGSpinBox`, 1 to 99) bound to `action.steps`; a raise writes at once; lowering to n asks first when `action.connectionsLostBy(n) > 0` (Cancel puts it back), with `DismissibleDialog.confirmThen` as `HatButtonsAction.qml:31-48`. Lowering removes the last steps, whose connections the draft's commit removes (`commit_box_draft`). The ids stay: `editor.chain.add.sequence` "Add Step" (one more), `editor.chain.remove.sequence` "Remove Step" (one fewer, `destructive: true`, the same question; refused at 1 with "A Chain has at least 1 step."); its `row` argument goes. The "Add Chain Sequence" button and the per-sequence Remove buttons go. Question: title **Fewer Steps**, "<n> connection(s) from step(s) <k> to <m> will be removed. Steps 1 to <new> keep theirs.", button **Remove Steps**. |
| §1 Hat Buttons asks with "actions" | `action.connectionsLostBy(4)` and "<n> connection(s) from the diagonal directions (North-East, South-East, South-West, North-West) will be removed. North, East, South and West keep theirs." (05 S49); title and button stay **Switch to 4 way**. |
| §4 `_root.action` in Chain (id `_edit`, 7 places) and Hat (id `_hat`, 9 places) | Every `_root.` there becomes `_edit.` / `_hat.`. `test_forms_have_no_lists.py` gains `test_a_form_uses_only_its_own_ids` (fails today on those two files). |
| Map to Mouse (late item: `MapToMouseAction.qml:68, 109, 210, 286` read `inputBinding` from `ActionNode.qml:27`) | (integrated: the lead's "forms get what they read explicitly", through the model; this replaces the wave 3 addendum's C1 host property `behavior`, one owner being the model, and the lead strikes C1's brief lines there.) The four `inputBinding.behavior` reads become `action.actionBehavior` (L6); no host property. A box nothing reaches has `actionBehavior` `""`, and then Map to Mouse shows Button mode and all three Motion parts (the user's stage 1 question 7 a), 21:15): each of the four `visible:` tests reads `b === "<type>" \|\| b === ""`. |
| §1 Condition | The row is a `ConditionComponent` with `conditionName: "Current Mode"`, the words "current mode is" and one check box per `modelData.allModes` (checked when in `modelData.modes`); each runs the new declared id `editor.condition.set.mode {row, mode, on?}` (`row` the condition's number from 1; `on` flips when left out), whose run calls `setMode(mode, on)` (13 S127). The lead adds the id to the expected `action_ids.txt` diff. "Add Condition" runs `n.action.addCondition(v, n.shownMode)`; the form root declares `property string shownMode`. |
| §1 `qml/action_kinds.js` | Lines 8-31 go; `_types` as Q1. |
| §1 `OptionActionSequenceOrdering.qml` | Drops the `action_kinds.js` import; `ActionRegistry { id: _registry }`; a name's heading from `kindsJson`; group titles from `heading_title`; the two columns are `headingsJson`'s first two and last two; a stored name no kind has reads as `other`. |
| §1 Merge Axis grid rows | Renumber `Layout.row`, rewrite `wide`. |
| §1 `action_plugins/reference/` | Deleted (FORMS-A removes the last Rust reader in batch 8). |
| §1 Macro comment `:991` | As the block. |
| `test/qml/test_qml_pieces.py` `_AT_LEAST` | Merge-only (section 5); FORMS-QML names its `tst_*.qml` and floor in the report. |
| `test/parity_ui/test_actions_219_more.py:107-190` | PINS deletes the rename block with the ids, and the `bindings.action.open` / `editor.pane.close` lines. |
| `claude/program-map/05-actions-editors.md:122, :231` | MAP's (wave 3); FORMS-QML lists the lines in its report. |
| §2 the label field | EDFRAME's (2.2). |
| §3 test 2 `tst_action_kinds_windows.qml` | Kept; its third case: an Item inside a plain floating panel inside a registered window's content declares under that window (replaces the `actionToken` case). The panel is built as EDFRAME builds the box dialog (2.2): a plain `Item` under the window's `contentItem`, not a `Popup`. |
| §3 test 3 `test/parity_ui/test_forms_in_flow_editor.py` | Kept, FORMS-QML's, run at the end; it drives `flowEditor.box.edit`, `.box.ok`, `.box.cancel` and `action.list {window: "Binding Flow Editor"}`. Its Merge Axis case waits for USER 5; its mode-test case for USER 14. |
| §3 test 4 ratchet counts | PINS updates `_KNOWN_UNFIXED` from FORMS-QML's report; `FormPointsNote.qml` passes with no entry. |

Files gained: `theme/Gremlin/Menus/commands.js` (`tokenOfItem`, `refused`, the opener's error, `trigger`'s arguments), `qml/FormPointsNote.qml`
(new). Lost: none.

### 2.10 SHELL

| Item (prep `SHELL.md`) | Answer (LEAD) |
|---|---|
| Q1 Run and the pane gates (06 Q6, G12) | USER 7 a) (answered by the user, 21:30, "Run just runs"): SHELL deletes the two gates (`qml/MainDialogs.qml:90-103`, `qml/MainRun.qml:33`) and their wrappers; 06 Q6's question goes and G12 is reworded by SPEC. |
| the settings guard for Load, New, Recent and Quit (05 S26) | SHELL calls the open editor window's `guardSettings(next)` (2.2) as the first step of `Main.qml`'s `continueDisplayLeave` (`:397`; Load, New and Recent all pass through `leaveDisplayThen`, `:358`), and in `qml/MainQuit.qml` `deactivateThenQuit` (`:25`) beside `deviceMappingEditorNeedsLeave()` (`:26`). With no editor window open there is nothing to ask. SHELL gains `qml/MainQuit.qml`. |
| File > Recent opens an old-layout file (16 S303) | Today `qml/MainProfileSave.qml:67-73` `loadRecent` calls `backend.loadRecentProfile(file)`, and a failure goes `recentProfileFailed` to `offerForgetRecent` (`qml/Main.qml:804`), so an old-layout recent file would get Forget It and not the window. After: `loadRecent` asks `backend.isOldLayoutProfile(file)` first and on true runs `mainWindow.convertOne(file, function(done) { if (done) backend.loadRecentProfile(file) })`. SHELL gains `qml/MainProfileSave.qml`. |
| Q2 `window.open {id: "tools.bindingFlowEditor", args}` (13 S162) | A menu command may take optional arguments; one row per id. `ui/window_plumbing/tools/window_calls.rs`: `Command` gains `pub optional: Vec<String>`; `open_args` accepts names in `args` ∪ `optional`, requires every `args`; the "takes no args" error (`:74`) only when both are empty; `lists_text` writes optional ones as `name?`. `qml/main_commands.js` row: `{ id: "tools.bindingFlowEditor", text: "Binding Flow Editor", group: "Tools › Mapping", window: true, optional: ["device", "control", "mode"], keywords: "flow connection connections boxes binding library", run: function(a) { return openBindingFlowEditor(a && a.device \|\| "", a && a.control \|\| "", a && a.mode \|\| "") } }`. `Backend.command_list` rows carry `optional` (`ui/main_window/backend/commands.rs` `CommandRow`); `run_command_id(&self, host: &mut dyn BackendHost, command_id: &str, args: &str) -> Result<bool, MainError>` (`ui/backend_model.rs:941` arm; real today `commands.rs:52` with no `args`) takes the arguments as JSON text ("" for none) and calls the host trait's `fn js_call_run(&mut self, command_id: &str, args: &str) -> JsResult` (today one argument, `ui/main_window/backend/host.rs:104`). `qml/Main.qml` `_apiRunCommand(id, args)` (today `:181-186`) calls `Commands.trigger(id, undefined, args.length ? JSON.parse(args) : undefined)` (2.9) and returns `true`, `false` or the `{error, code}` object; `run_command_id` reads an object with string `error` and `code` from `JsResult.variant` as `Err(MainError::call(error, code))`, else `Ok(bool_value)` (`false`: can't be used now, `not_ready` as today). `app/shell/window_calls.rs:241` sends `[row.id, args]` and maps the error to that `CallError`. Every `js_call_run` implementor follows, all SHELL's for these lines only: `ui/backend_model.rs:342`, `ui/backends/main_backend.rs:843`, `ui/backends/main_backend/tests.rs:263`, `app/main_window/tests.rs:125`; `app/test_mode/main_run/tests/gripes1.rs:627` is APPREAD's file, so its stub line is merge-only for the lead at SHELL's merge (section 5). |
| `openBindingFlowEditor(device, control, mode)` | In `qml/MainWindows.qml`, after `Helpers.createHere("WindowBindingFlowEditor.qml", {})`: with a control, returns `win.showControl(device, control, mode)` ("" or the `{error, code}` object, 2.2); with none, `win.showEverything()` and "". The row's `run` returns that value as is: `trigger` reads "" as ran and passes the object on (2.9). |
| the update window's `not_ready` (13 S161) | `qml/main_commands.js` `openWindowByName` answers `{error: "The update window opens only when there are files to update.", code: "not_ready"}` for the key `convert` or the title "Update your files for the Binding Flow Editor"; FORMS-QML's `_findOrOpen` passes it on. Not in `actionList()` (replaces the block's words). `_windowCommands` gains `flowEditor: "tools.bindingFlowEditor"` (13 S161: `action.list` on the closed editor opens it). |
| Q3 Search's and Health's "go to binding" | The spec wins over the block's line: Search keeps opening the page and flashing the row (01 S166); Health opens the editor only on a loop line (16 S148, 01 S272; bf/health's `open()` already does). SHELL deletes only the pane lines (`Main.qml:688-689` `page.actionPane.openAt`, what `qml/MainGoTo.qml:75-110` sets for it). |
| Q4 CONVWIN's lines in `Main.qml` (SEAM) | `MainConvert { id: _mainConvert }` beside `MainPanes` (`Main.qml:36`); the forwarders `function convertOne(path, then) { return _mainConvert.convertOne(path, then) }`, `function sayOldLayout(path, host) { return _mainConvert.sayOldLayout(path, host) }`, `function loadProfileByPerson(path) { return _mainConvert.loadByPerson(path) }`; the first line of `onLastProfileFailed` (`:812`): `if (_mainConvert.lastProfileFailed(path, reason)) return`. |
| CONVWIN's other lines SHELL writes | `qml/MainDialogs.qml:194`: `mainWindow.guardUnsavedChanges(function() { mainWindow.loadProfileByPerson(file) })`. `qml/MainGoTo.qml:70` (a Search result in another profile): `mainWindow.loadProfileByPerson(path)` in place of `backend.loadProfile(path)`, keeping the `samePath` check after it. `qml/DialogDevicePack.qml:650`: when `info.old_layout`, `mainWindow.convertOne(info.path, function(done) { if (done) <import again> })`. `ui/backend_model.rs`: the invokable `fn is_old_layout_profile(self: &Backend, path: &QString) -> bool` calling CONVWIN's `main_window::backend::profile_files::is_old_layout_file(path: &str) -> bool`. |
| Q5 `closesPanes` | The Rust side goes in W2-CORE (section 5); SHELL changes `qml/DialogHistory.qml:182-187` to `put()`. A missing role reads undefined, so the order does not matter. |
| Q6 `test_share_devices.py:422` | PINS takes the file whole in wave 2 (section 4). |
| Q7 the word "library" on the editor's row | Yes (16 S144): before stage 2 the editor's row is the one item, and it holds the docked library panel. |
| `qml/MainPageHost.qml` (`_paneOf`, `:161, 190, 213, 234`), `qml/MainGoTo.qml` | SHELL's (section 4). |
| `Helpers.closeActionPanes` | SHELL deletes it (`qml/helpers.js`); ROWS-QML removes KeyboardPage's call (batch 10, before SHELL's batch 11); any other caller found by `git grep` at the merge goes to its owner. |
| the glyph | The writer reads diagram-3's code point from `gfx/bootstrap-icons.otf`'s cmap with a few lines of read-only Python (no new package), and uses `share` only if it is absent (16 S139). |
| `ui/export_import_fix_tests.rs`, `test_open_ids.py`, `test_every_window_opens.py` | As the contract: GUARDS (wave 3) and PINS. SHELL sends PINS the new open id. |

Files gained: `qml/MainPageHost.qml`, `qml/MainGoTo.qml`, `qml/MainQuit.qml`, `qml/MainProfileSave.qml`,
`ui/window_plumbing/tools/window_calls.rs`, `ui/main_window/backend/commands.rs`, `ui/backend_model.rs` (the
`run_command_id` arm, `js_call_run` and CONVWIN's invokable), `ui/main_window/backend/host.rs`,
`ui/backends/main_backend.rs`, `ui/backends/main_backend/tests.rs`, `app/main_window/tests.rs` (the `js_call_run` lines
only). Lost:
none (`theme/Gremlin/Menus/commands.js` is FORMS-QML's).

### 2.11 ROWS-QML

| Item (prep `ROWS-QML.md`) | Answer (LEAD) |
|---|---|
| Q1 carets | Only the action ("child") rows and their caret go (16 S124). A caret stays on a row with non-action rows under it: OSC feedback rows (09 S153, S156), Logical Device writer rows, the Xbox Output View's rows (05 S121). `childCount` counts only those rows. Each remaining caret has `objectName: "rowCaret"`. |
| Q2 one source for the chip | ControlTree reads `paths` for every chip and tag (`plain` with W2-CORE's `plain_cant_send`; a tag's own `cant_send`) and `bindingCount` for "[n]" (05 S142). Roles `bindingTargets` and `cantSend` go; the row-level `cantSendMark` (`ControlTree.qml:861-876`) moves into the chip or tag (16 S122). The Xbox Output View's own model keeps its own roles; a missing role reads as "". |
| Q3 the OSC Feedback editor (09 S198) | A dialog on the OSC page, as the page's other row forms open (`_addDialog`, `_addressDialog`, `OscPage.qml:182-364`): new `qml/OscFeedbackForm.qml` with the title, **OK**, **Cancel**, hosting OSC's `OscFeedbackEditor {}` (interface unchanged, plus `draft.copies`). Opened by the feedback row's **Open**, a double-click or Enter on the feedback row. OK = `_layout.commitFeedback()` (one page step that passes the lock), Cancel = `discardFeedback()`, close = `endFeedback()`; usable while the profile is running (S155). One at a time. Its ids: today the form's OK and Cancel were the pane's `editor.pane.ok` and `editor.pane.close` (`OscPage.qml:261-318`), which go (13 S166), so `OscFeedbackForm.qml` declares `osc.feedbackEditor.ok` and `osc.feedbackEditor.cancel` beside the existing `osc.feedbackEditor.enable` (`action_ids.txt:782`); the window's × runs Cancel. It opens through the existing `osc.feedback.open {feedback}` (`OscPage.qml:587`): a double-click or Enter on a feedback row emits ControlTree's same `openRequested(key)`, and the OSC page's handler runs `osc.feedback.open {feedback: key}` for a feedback row's key and `osc.row.editInFlow {row: key}` for any other row. The lead adds the two ids to the `action_ids.txt` diff (3.15). |
| Q4 Appearance's action-row settings | USER 9. |
| Q5 the row menu while the profile runs (S147) | From 01 S66 ("show only what can be used now"): **Undo** / **Redo** only when the model allows them (`canUndo`/`canRedo` follow `can_binding_undo`: a move or an OSC feedback step), **Edit in Flow Editor** (13 S163), then what today's locked menu shows (the page's `quickEnd` hooks, **Appearance…**). No Insert, Rename, Clear Name, History, Find uses…, Delete actions… or Group/Groups/Order. ROWS-QML sends PINS this as `row-locked`. |
| Q6 Insert as a submenu (SEAM with EDCANVAS) | 16 S134 says "a submenu". New `M.submenu(label, quick, sections, opts)` in `theme/Gremlin/Menus/menu_model.js` (shape as `menu()`: `{kind: "submenu", text, quick, sections, enabled, actionId, noAction}`), drawn by `theme/Gremlin/Menus/ContextMenu.qml` (1,254 lines: the drawing goes into a new `ContextSubmenu.qml` if the file would pass about 1,300). The row's Insert is `M.submenu("Insert", quick, sections)` from `OfferedKinds` (`quick` as rows, each group as a section), built by `qml/control_menu_insert.js`, the one converter from `OfferedKinds` to `M.submenu` (EDCANVAS's canvas menu calls it too, 2.3); each row runs `<page>.row.insertItem {row, item: tag}`. The submenu row declares `noAction: "Only opens its submenu; each row has its own action."` (`ContextMenu.qml:772` wording). PINS's harness `dump()` learns the kind. |
| Q7 PINS's harness stubs | `editInFlow(row:int)`, `insertKinds(row:int)` answering `{quick: [{tag, name}], groups: [{title, kinds: [{tag, name}]}]}`, `insertItem(row:int, tag)`. |
| Q8 `_AT_LEAST` | Merge-only (section 5). |
| the two writers' contract | ControlTree signal `openRequested(string key)` (double-click, Enter, the hover button: all run `<page>.row.editInFlow {row: key}`, 16 S149), property `firstPickedKey` (S137), roles `paths` and `hover` (2.12). A row argument may be the row's key or its shown name (13 S124; E2E sends the shown name), so each of the three runs (`editInFlow`, `insertKinds`, `insertItem`) first does `var r = T.rowNamed(a.row, ["parent"])`, as every row action does (`qml/control_menu.js:164`), then `_tree._rowOf(r.key)`, and calls `Helpers.mainWindow().openBindingFlowEditor(j.device, j.control, j.mode)` from `editInFlow`'s JSON. |
| two Rust tests that pin the pane (wave 3 addendum R7 / (f)) | In batch 10, on ROWS-QML's branch, ROWS-QML deletes `the_osc_pane_names_its_mode` (`ui/gripes_gg4_x1_tests.rs:41-47`) and `action_pane_names_the_mode_it_was_opened_in` (`ui/gui_gripes_gg4b_tests.rs:53-78`): deletions only, no cargo (they fail as soon as the pages lose the pane). `test_list_pages_alike.py`'s part (`test_page_exposes_action_pane`) is already done on `bf/pins`. |
| tests (prep §3) | `test/parity_ui/test_binding_rows.py` (run at the end), with one more case: the OSC form's OK is one Undo step and works while the profile runs (09 S198, S155); `test/qml/gremlin_style/tst_binding_path_line.qml` and `tst_binding_hover_picture.qml`, with their floors in the report; `test/unit/test_control_tree_rows.py`. |

Files gained: `qml/ControlFindBar.qml` (`paneOpen` and "Close the action editor to undo." out),
`qml/OscFeedbackForm.qml` (new), `qml/control_menu_insert.js` (new), `theme/Gremlin/Menus/menu_model.js`, `theme/Gremlin/Menus/ContextMenu.qml` (and
`ContextSubmenu.qml`, new, if needed), and with USER 9's answer `qml/ListAppearancePanel.qml`,
`qml/PageAppearance.qml`, `qml/XboxPadCard.qml` (only the lines the answer needs), `ui/gripes_gg4_x1_tests.rs` and
`ui/gui_gripes_gg4b_tests.rs` (the two deletions only). KeyboardPage's `Helpers.closeActionPanes` call goes here.
Lost: none.

### 2.12 ROWS-RUST

**D2, the page traits** (frozen text; ROWS-RUST writes `ui/binding_pages/control_layout/traits.rs`, PAGEBACK
implements). Inside an `edit_step` closure the page calls only `ProfileEdits`, never `ProfileAccess` (the profile's
lock is held; a second ask panics, `app/profile_host.rs` `with_slots`).

```rust
use gremlin_core::profile_model::{CreateEnv, PagePart, PageRestore, Refusal, StepKind, StepPlace, UndoOutcome};
use crate::action_editors::offered::OfferedKinds; // FORMS-A, merged in batch 8

pub trait ProfileAccess {
    // --- The profile (unchanged).
    fn has_profile(&self) -> bool;
    fn editing_locked(&self) -> bool;
    fn mode_names(&self) -> Vec<String>;
    fn device_bound_modes(&self) -> Vec<String>;
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey>;
    fn leaves(&self, real: Option<&InputKey>) -> Vec<Leaf>;
    fn scan(&self, real: Option<&InputKey>) -> InputScan;
    fn build_facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> { None }
    fn scan_in(&self, real: Option<&InputKey>, facts: &dyn UsageFacts) -> InputScan { let _ = facts; self.scan(real) }
    fn device_inputs(&self) -> Vec<InputKey>;
    /// The input's bindings: its starts in its mode (3.1). Was `sequence_count`.
    fn start_count(&self, real: &InputKey) -> usize;

    // --- The rows' paths and the row calls (16 S116-S122, S134, S135; 3.16).
    /// R5's control text: the `control` of Main.openBindingFlowEditor and the Setup rows.
    fn control_text(&self, kind: InputType, id: i64) -> String;
    /// Each row's small paths and hover picture in `mode`, in `rows`' order, under one lock: one SummaryView, one
    /// FlowGraph, the gates' facts and R8's state taken once before the lock (D5).
    fn paths_of(&self, guid: &str, rows: &[(InputType, i64)], mode: &str) -> Vec<RowPicture>;
    /// The kinds the row's Insert offers: for what the control's first binding passes (its Treat as), else the
    /// control's own type; the person's order and hiding (16 S134, S135). `RustEditorBackend::offered` (R7).
    fn offered(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> OfferedKinds;
    /// (integrated, new) What the row's Insert of `tag` reads from the program, for the input type `offered` uses
    /// (`RustEditorBackend::new_box_env`); taken before the step's lock (R7).
    fn new_box_env(&self, guid: &str, kind: InputType, id: i64, mode: &str, tag: &str) -> CreateEnv;

    // --- The one Undo list (3.5; 16 S88-S91).
    /// One step: `edit` inside `record_step` (page None) or W2-CORE's `record_step_with_page`. A Refusal is
    /// `Err(PageError::Refused(sentence))`. The backend announces the change once the lock is let go (R6).
    fn edit_step(&mut self, place: StepPlace, kind: StepKind, label: &str, page: Option<PagePart>,
        edit: &mut dyn FnMut(&mut dyn ProfileEdits) -> Result<(), Refusal>) -> Res<()>;
    /// A page's own layout step (groups, order, names; OSC's address, settings, feedback rows with passes_lock).
    fn push_page_step(&mut self, place: StepPlace, label: &str, part: PagePart, passes_lock: bool);
    /// The page's restore on the open model (D3); called before every push_page_step and every edit_step with a page part.
    /// The backend calls the real `set_page_restore(place, Some(restore))` (`undo_list.rs:213`, which takes an Option);
    /// no second setter.
    fn set_page_restore(&mut self, place: StepPlace, restore: PageRestore);
    fn undo(&mut self) -> Res<Option<UndoOutcome>>;
    fn redo(&mut self) -> Res<Option<UndoOutcome>>;
    /// can_binding_undo/redo, binding_undo_label_in/redo_label_in(shown_in), last_change_in(shown_in).
    fn undo_state(&self, shown_in: StepPlace) -> UndoState;
    /// Discard and a page file read again (06 S83; 09 S131).
    fn forget_page_steps(&mut self, place: StepPlace);
}

/// The profile edits a page makes inside one step, in page-level keys (the backend converts, `core_id`).
pub trait ProfileEdits {
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey>;
    fn start_count(&self, real: &InputKey) -> usize;
    fn create_input(&mut self, guid: &str, kind: InputType, id: i64, mode: &str) -> Result<InputKey, Refusal>;
    fn drop_inputs(&mut self, keys: &[InputKey]) -> Result<(), Refusal>;
    /// The device's inputs of this control in every mode, with their starts (09 S26).
    fn drop_control(&mut self, guid: &str, kind: InputType, id: i64) -> Result<(), Refusal>;
    /// Delete actions… (05 S48): every start of the input in its mode, with the boxes only they reach.
    fn remove_starts(&mut self, real: &InputKey) -> Result<usize, Refusal>;
    /// Insert (16 S134): the input (made if missing), its first start (made if none), then `add_box_after(start,
    /// "out", tag, env)` connected last, then `RustEditorBackend::start_new_box` (L5). The new box's id.
    fn insert_item(&mut self, guid: &str, kind: InputType, id: i64, mode: &str, tag: &str, env: &CreateEnv)
        -> Result<String, Refusal>;
    /// The Map to Logical Device boxes that write this Logical Device control (its Delete; was detach_links).
    fn detach_logical_links(&mut self, kind: InputType, id: i64) -> Result<(), Refusal>;
}

pub struct RowPicture { pub paths: serde_json::Value /* RowPaths, 3.9 */, pub hover: serde_json::Value /* D5 */ }
pub struct UndoState { pub can_undo: bool, pub can_redo: bool, pub undo_label: Option<String>,
    pub redo_label: Option<String>, pub last_change: Option<String> /* "Last change: …" or "Undone: …" */ }

pub trait Page: ProfileAccess {
    /// The place this page's steps carry (DeviceBindings, Keyboard, LogicalDevice, Osc). New, required.
    fn step_place(&self) -> StepPlace;
    /// Deleting a parent row: the layout part, applied before the step (its memento after is the page part).
    fn delete_parent_layout(&mut self, item: &Item, _mode: &str) -> Res<()> { self.delete(&item.identifier) }
    /// Its profile part, inside the same step.
    fn delete_parent_edits(&self, item: &Item, _mode: &str, edits: &mut dyn ProfileEdits) -> Result<(), Refusal> {
        edits.drop_control(&self.device_guid(), item.kind, item.id)
    }
    // ... every other hook unchanged
}
```

Out of `ProfileAccess`: `sequences`, `snapshot`, `restore_input`, `remove_binding`, `create_input`, `drop_inputs`,
`sequence_count`, the five `draft_*`. Out of `Page`: `undo_waits`, `play_link`, `announce`, `steps_after_profile`,
`edit_lock_bypassed` (now `passes_lock`), `child_rows`, `delete_parent`. Out of `events.rs`: `DraftInfo`, `Link`,
`Step`, `Event::{PaneModelChanged, PaneLost, PaneModelCreated, PaneModelDeleted}`. `ControlLayout` (`undo.rs`):
`apply(label, edit: FnOnce(&mut P) -> Res<()>) -> Res<bool>` (page step), `apply_passing_lock(..)` (OSC feedback),
`apply_engine` kept over push_page_step, new `apply_with_profile(label, kind, layout: FnOnce(&mut P) -> Res<()>,
edits: &mut dyn FnMut(&mut dyn ProfileEdits) -> Result<(), Refusal>) -> Res<bool>` and `apply_profile(label, kind,
edits) -> Res<bool>` (no page part: Delete actions…, Insert). `refused()` = `!passes_lock && editing_locked()`. Page
steps name no mode (`modes: vec![]`): a layout is the device's, for every mode. The page applies its layout part
first, takes `after`, then calls `edit_step`; on a refusal it puts `before` back itself.

**D3, page restores** (replaces 3.5's lead note "registered on every `ProfileHost::bind`"). The model calls a restore
under its lock, on whichever window pressed Ctrl+Z (the Qt thread), possibly while the page is borrowed, so the
restore only queues and wakes:

```rust
// ui/binding_pages/page_restore.rs (ROWS-RUST, new, no Qt)
pub type Wake = Box<dyn Fn() + Send + Sync>;
/// One page's queued restores (3.5: a page restore only queues and takes no lock).
pub struct RestoreMailbox { /* Mutex<VecDeque<Value>>, Mutex<Option<Wake>> */ }
impl RestoreMailbox {
    pub fn new() -> Arc<Self>;
    /// The page model's wake (ROWS-BRIDGE): queues BaseCall::RestoreQueued on the Qt thread.
    pub fn set_wake(&self, wake: Option<Wake>);
    /// What the model calls: keeps the value, then wakes the page. Never touches the page or the model.
    pub fn restore(self: &Arc<Self>) -> PageRestore;
    /// The values queued since the last take, oldest first (on the Qt thread).
    pub fn take(&self) -> Vec<serde_json::Value>;
}
```

`ControlLayout` holds `mailbox: Arc<RestoreMailbox>`; `restore_queued(&mut self) -> Res<()>` runs `restore_memento`
for each taken value, then `changed()` (only when `take()` gave at least one: a wake that arrives after the page's own
undo drained the queue redraws nothing); it runs at the end of the page's own undo/redo and on
`BaseCall::RestoreQueued` (new, name `"_on_restore"`). The page calls `set_page_restore(place, mailbox.restore())`
before every `push_page_step` and every `edit_step` with a page part; a newly opened profile has an empty list, so
`app/profile_host.rs` and `app/layout_pages/install.rs` need no restore lines and nothing is global (W2-CORE rewords
`set_page_restore`'s doc). Only the four page models push page steps; the Sensitivity window's own copy of the Device
Bindings page never does (D8). `LayoutDriver::set_restore_wake(&self, wake: Option<Wake>)` (`qt_base.rs`).

**D5, the `hover` role**: `{"bindings": [{start, gates, boxes: [{id, kind, name, place: {x, y}}], connections: [{id,
from, point, to, order}]}]}` in the control's binding order, `{"bindings": []}` for a row with none (16 S118, S121;
several starts per control). `gates` is `binding_summary::Gates` (`claim` left out on an Xbox-only path). Built
eagerly in `paths_of` for rows with a binding only (one `SummaryView`, one `FlowGraph`, `flow_layout::lay_out` with
`Shown::Binding { start }` per binding); `list.bindings_rows`' timing is the check.

**D8, the Sensitivity relay goes** (with USER 2 a)): `backends/hardware_layout.rs:93-130` (`PAGE_EDITS`,
`register_page_edit`, `set_page_pending_edit`), `backends/sensitivity.rs:121-126, 617` (`apply_edit`) and
`binding_pages/hardware_layout.rs:1102` (`HardwarePage::apply_edit`) go with their golden lines
(`backends/sensitivity/testdata/expected.json` `applyEdit(...)`); PAGEBACK's `sensitivity/write.rs` records its own
steps (2.14).

| Item (prep `w2prep-rows-rust.md`) | Answer (LEAD) |
|---|---|
| Q1 one step for a page edit and a model edit | W2-CORE's `record_step_with_page` (section 5), not an ambient attach (which would fold any page step pushed while some capture runs). |
| Q2 freeze the trait delta | D2 above (a `ProfileEdits` trait keeps the fake page free of a real model and the page free of core keys). |
| Q3 page restore owners | D3: no line in `app/profile_host.rs`; `install.rs` only loses `QtPaneModels` (PAGEBACK). |
| Q4 gates need facts, the active mode, paused | PAGEBACK's `LayoutWorld` (2.14), R8. |
| Q5 a layout step after a device switch | USER 8. |
| Q6 3.9 signatures | The contract follows the code: real `pub fn row_paths(facts: &dyn UsageFacts, rules: Option<&ActionRules>, profile: &Profile, device: &str, input_type: &str, input_id: &str, mode: &str) -> RowPaths` and `SummaryView::row_paths(&self, facts, rules, device, input_type, input_id, mode)` (`core/binding_summary/path.rs:86-110`; strings are the file's words); `pub fn gates(profile: &Profile, start: &StartRef, facts: &dyn Facts, active_mode: &str, paused: bool) -> Gates` and `gates_in(graph: &FlowGraph, profile, start, facts, active_mode, paused)` (`gates.rs:60-92`). |
| Q7 roles after S124 | Out: `sequenceIndex`, `cantSend`, `bindingTargets`. In: `paths`, `hover`. Kept: the other 29. `ROLES` becomes `[&str; 31]`; the page roles after them shift by one id (QML reads names). The "Binding output not found" filter keeps reading `Details`. |
| Q8 goldens and walks | Goldens: USER 3. `random_walk.rs` uses PAGEBACK's `backends/layout_profile/test_world.rs` for a real model (both batch 10). |
| Q9 hover is eager | D5. |
| Q10 `binding_catalog.rs` `EditLock` | No change; it leaves ROWS-RUST's list unless a doc comment names the pane. |
| Q11 device and control texts | R5. |
| Q12 `any_pane_has_edits` readers | All in batch 10: ROWS-RUST `qt_base.rs`, ROWS-BRIDGE `plugins_port.rs`, API `apply.rs` and `data_calls.rs`. |
| Q13 `hover.rs` | `ui/binding_pages/control_layout/hover.rs` (new) keeps `rows_build.rs` small. |
| Q14 `apply_edit` relay | D8. |
| Q15 OSC list rows | `osc_layout/{text,page}.rs` call core's real `osc_files::{action_ids, set_action_ids}` (`core/osc_files/feedback_source.rs:19, 43`) directly: `editor_json` adds `"copies": action_ids(src).len().saturating_sub(1)` (int); the `"action"` arm writes `set_action_ids(src, &[id])` (`&[]` when the id is empty); `placement`, `feedback_what`, `action_missing` read `action_ids` (a row is missing only when none of its ids is in the profile). No call into OSC's batch 11 files. |
| the row calls (3.16) | `edit_in_flow` and `insert_kinds` read only, no lock check; `insert_item(row, tag)`: `env = page.new_box_env(..)` before, then `apply_profile("Insert <action>", Wiring, …insert_item(.., env))`. `BaseCall::{EditInFlow(i64), InsertKinds(i64), InsertItem(i64, String), RestoreQueued}`; `BaseCall::{Undo, Redo}` call `page.undo()`/`redo()` then `restore_queued()`. |
| section 8 rows | `HardwareEvent::PaneChanged` (`binding_pages/hardware_layout.rs:603, 739`), `pane_key_property`, `commit_pane_announced` out (with `backends/hardware_layout.rs:352`, PAGEBACK); `childCount` counts only feedback and writer rows; OSC feedback commit is one page step with `passes_lock` (09 S131, S198). |

Files gained: `ui/binding_pages/control_layout/hover.rs`, `ui/binding_pages/page_restore.rs` (both new). Lost:
`ui/binding_catalog.rs` (no change). Tests: the prep's list, with `the_hover_role_holds_…` reading `{"bindings":
[...]}`; added `a_combined_delete_is_one_step_from_either_place` (09 S26; fails: two steps today),
`a_restore_from_the_editors_undo_waits_for_the_wake` (D3; fails: no mailbox), `insert_from_a_row_gives_a_new_vjoy_box_its_output`
(L5 through `ProfileEdits::insert_item`; fails: no row Insert).

### 2.13 ROWS-BRIDGE

| Item (prep `ROWS-BRIDGE.md`) | Answer (LEAD) |
|---|---|
| Q1 `begin_new_action`, `end_pane` | Both go, with every pane call. |
| Q2 `parent_count`, `parent_titles` | Stay (`ControlFindBar.qml:140`, `ControlTree.qml:286` read them). |
| Q3 receivers of the row calls | `Pin<&mut Self>` for all three (replaces 3.16's `&ControlLayoutModel`): `fn edit_in_flow(self: Pin<&mut ControlLayoutModel>, row: i32) -> QString`, `fn insert_kinds(self: Pin<&mut ControlLayoutModel>, row: i32) -> QString`, `fn insert_item(self: Pin<&mut ControlLayoutModel>, row: i32, tag: &QString) -> QString`. Driver reads go through real `call(self: Pin<&mut Self>, call: BaseCall) -> Value` (`control_layout_model.rs:422`), as `key_at` does (`:208, :648`). |
| Q4 owners of `install.rs:124` and the `pane_has_changes` callers | `app/layout_pages/install.rs` is PAGEBACK's; `app/shell/data_calls.rs`, `data_calls/helpers.rs`, `plugin_host/apply.rs` are API's; `data_calls/profile.rs:45` is CONVWIN's. |
| Q5 "each page bridge" | The base alone satisfies it (the four page models are `#[base = ControlLayoutModel]`); word the source check that way. |
| the restore wake (D3) | `impl cxx_qt::Threading for ControlLayoutModel {}` (pattern `device_names_model.rs:40, 47, 80`) and, where the base builds its driver, `driver.set_restore_wake(Some(Box::new(move \|\| { let _ = thread.queue(\|m\| { m.call(BaseCall::RestoreQueued); }); })))`. `qt_thread().queue` posts even from the Qt thread, so the wake never runs inside the model's lock. |
| `hardware_layout_model.rs` | Also any `apply_edit` / pending-edit declaration the relay used (D8), if present. |

Files gained: `ui/binding_pages.cpp` (`gremlin_ui_layout_pane`, `:31`, the C++ body of the `layout_pane` extern it
removes). `ui/logical_layout_model.rs:195-200` is already in the block. Lost: none.

### 2.14 PAGEBACK

| Item (prep `w2prep-pageback.md`) | Answer (LEAD) |
|---|---|
| Q1 freeze the trait | D2 (2.12). PAGEBACK implements `ProfileAccess` and `ProfileEdits` in `backends/layout_profile.rs` (`ProfileEdits` over `&mut ProfileModel`); `RustLayoutProfile::new(world: Arc<dyn LayoutWorld>, guid: &str)` (today `:257` minus `panes`). `new_box_env` and `offered` go through `action_editor_backend::installed()` (`RustEditorBackend::new_box_env`, `::offered`; none installed: `CreateEnv::default()`, `offered_kinds(Some(t), false, &Value::Null)`); `ProfileEdits::insert_item` calls `start_new_box` after `add_box_after` (L5). |
| Q2 relay or direct `record_step` | Direct (D8), given USER 2 a): `backends/sensitivity/write.rs` runs `record_step(StepPlace::DeviceBindings, StepKind::Wiring, "Sensitivity of <axis>", …)` itself, one step per axis written (05 S127, S156); the rows follow by R6. |
| Q3 `LayoutWorld` additions | (integrated: cluster C's `gate_facts` is not added: the real `LayoutWorld::facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>>` already gives them, and `UsageFacts: Facts`.) PAGEBACK owns `core/layout_world.rs` and `app/layout_world.rs` and adds two required methods (no defaults; every implementor follows: `app/layout_world.rs`, PAGEBACK's test worlds, any other the compile finds): `/// R8: the Mode gate's "active" mode (16 S70, S73).` `fn active_mode(&self) -> String;` and `/// R8: the profile is paused (16 S75).` `fn paused(&self) -> bool;`. The app's implementation returns EDBACK's `crate::flow_editor_host::env::gate_state()` parts (2.1). The implementors are `app/layout_world.rs:47`, `ui/backends/layout_profile/test_world.rs:335`, `ui/backends/sensitivity/tests.rs:174`, `ui/sensitivity_world/tests.rs:505` and `app/sensitivity_wiring.rs:148` (`impl LayoutWorld for AppSensitivityWorld`, no owner until now): PAGEBACK gets `app/sensitivity_wiring.rs` for two delegating methods only, `fn active_mode(&self) -> String { self.layout.active_mode() }` and `fn paused(&self) -> bool { self.layout.paused() }`, so batch 10 compiles. |
| R6 for the pages | `app/layout_world.rs`'s `impl OpenProfile for AppLayoutWorld` (`:41-45`) gains `fn announce(&self) { OpenProfile::announce(&*self.host) }` (1.1 R6); without it a page's edit announces nothing (the trait's default is empty) and 16 S120 would hold only by accident, through `actions_changed()`. Test: a page edit through `AppLayoutWorld` counts one announce (in `app/layout_world.rs`'s tests, beside the existing notice hub fake). |
| expected outputs (wave 3 addendum F1, L1 a)) | PAGEBACK owns and updates its crate's expected outputs that the fixture run reports, among them `ui/backends/layout_profile/testdata/expected.json` (`every_call_gives_python_s_answer_pane_and_profile`: the pane calls) and `ui/backends/sensitivity/testdata/expected.json` (D8's `applyEdit` lines), under USER 3 a). |
| Q4 the Condition's test element | No second builder: FORMS-B's `cond_element` and `insert_condition` (2.8), merged in batch 8. |
| Q5 `PANE_OPEN` sentences | Keep "close its action editor first." (`texts.rs:38`) and "Close the action editor on this axis first." (`sensitivity.rs:54`): 15 BINDING-FLOW-PANE-CHECK keeps the sentence and 16 S87 keeps "action editor". Only the fact behind them changes (`box_drafts_have_edits`). `sensitivity_window/tests.rs:720` keeps its sentence. |
| Q6 05 S156 (a card's Save cannot be undone by the page) | USER 2. |
| Q7 Logical Device links | Assign Hardware adds a Map to Logical Device box connected from the hardware control's first binding after its other connections, making the binding when there is none (16 S134's rule), as one model step made by the backend: `LogicalBackend::add_link(&mut self, record: &Value, label: &str) -> Result<(), Refusal>` and `remove_link(&mut self, record: &Value, label: &str) -> Result<(), Refusal>` (the box and its connections go; the boxes after it stay, 16 S9). `detach_links` becomes `ProfileEdits::detach_logical_links`. The `LogicalBackend` trait lives in `binding_pages/logical_layout.rs` (ROWS-RUST writes its text as above; PAGEBACK implements). |
| differences in the prep (`row_paths`, `gates`, `collect_leaves(.., from: &str)`) | The code wins (2.12 Q6). |
| `EditorWorld` in `ui/sensitivity_world/qt.rs:33-60` | `actions_for`, `binding_redrawn`, `editor_objects` stubs go; `start_new` loses `_item`; `action_priorities` stays (2.7 L4). An expected error from batch 8 to batch 10. |
| `cond_element`, `open_detached`, `new_editor` | Real signatures kept by their owners (FORMS-B, FORMS-A, FORMS-B): `open_detached(&self, id: String, curve: Curve, deadzone: [f64; 4]) -> Handle`, `detached_data`, `close_editor`; `response_curve::{fill, read_data_as_stored, write_data}`, `fields::{set_label, set_property}`; `new_editor(tag: &str, handle: u64, parent: usize) -> usize` (`sensitivity_world/qt.rs:241`, `control_picker_model/tests.rs:189`). |
| wave 1's leftovers | `ui/backends/layout_profile.rs:28, 34, 365` (the removed `is_draft_outdated`, `CommitAt`), `ui/backends/sensitivity/read.rs:10, 14, 78, 111, 142` (`action_name`, `children_of`), `sensitivity/write.rs:242`, and the `Binding` literal in `ui/backends/logical_layout/links.rs:577` (`plugin_command: None`). |

Files gained: `core/layout_world.rs`, `app/layout_world.rs`, `app/layout_pages/install.rs` (it calls
`RustLayoutProfile::new`, `:121-124`; `QtPaneModels` out), `app/sensitivity_wiring.rs` (the two delegating methods
only). Lost: none.

### 2.15 CONVWIN

| Item (prep `w2prep-convwin.md`) | Answer (LEAD) |
|---|---|
| `start_steps/tests.rs` | `app/shell/start_steps/tests.rs:733, 763` compare with the deleted `plugin_table::PLUGINS.len()`; with Q1 they compare with `default_order().len()` (CONVWIN, the same change). |
| Q1 `offered_order()` tags vs the stored shown names | The option `action-priorities` keeps shown names (no data change). (integrated: cluster B's single owner.) `update_action_priorities` (`app/shell/start_steps.rs:562`) takes its names from FORMS-A's `gremlin_ui::options_window::default_order()` (`.into_iter().map(\|(name, _)\| name)`) in place of `gremlin_actions::plugin_table::plugin_names()` (`:569`), so the Add Action Menu's list of kinds has one owner. Storing tags was not taken: it would reset the person's saved order once, for no behaviour gain. |
| Q2 the tray tip | CONVWIN gets `ui/system_tray.rs` (one ffi line, new `fn st_set_tip(glue: u64, tip: &QString);`), `ui/system_tray.cpp` (the `notify(kNimModify, kNifTip, …)` call beside `:481`) and `N/ui/include/gremlin_ui_system_tray.h` (its declaration); `ui/window_plumbing/tray.rs` gets `pub fn set_tip(&self, tip: &str)`, `app/tray_host.rs` the trait method `fn set_tooltip(&self, tip: &str)`. The tip is "Your files need updating." while the gate waits and "Gremlin-Platforms" again when the window opens (16 S281, 01 S264). |
| Q3 the plugin copy's missing guard | One Recycle Bin owner with the `real_mode::refused()` guard (`app/log_files_host.rs:85-95` has it); `to_recycle_bin` keeps its own error text around the call. |
| Q4 the other 16 S303 sites | CONVWIN owns their old-layout branches: Import Device… (`ui/device_pack_window.rs`, caller `qml/DialogDevicePack.qml:650` `_hw.importPack`, SHELL writes that QML line), Make Active (`ui/backends/device_library.rs:170` `make_active`, caller `qml/LibraryPageActive.qml:83`) and **Restore** (with Copy): Copy to Another Stick and Restore to This Stick share one path (10 S69), the real `plan_copy` and `copy` of `LibraryOwners` (`ui/backends/device_library.rs:130, 141`, already CONVWIN's file), whose app side is `copy` in `app/library_owners.rs:535` (wave 1's LIBRARY file, which already refuses an old-layout configuration with `OLD_LAYOUT_SENTENCE` alone, `core/library_copy/helpers.rs:14`), called from `qml/LibraryPageCopy.qml:188-192` (`lib.planCopy`, `lib.copy`). CONVWIN gets `app/library_owners.rs` and `qml/LibraryPageCopy.qml` for their old-layout branches only (Make Active's app side, `library_owners.rs:583`, is in the same file). Each answers an old-layout file with `{old_layout: true, path}` (the sentence stays the reason); its QML caller runs `mainWindow.convertOne(path, then)`, which opens the one-file window (16 S303) and calls `then(true)` after a successful conversion or `then(false)` after Not Now (16 S304). |
| Q5 **Update Files…** and `profile.load` | CONVWIN writes `qml/OldLayoutMessage.qml` (new): the sentence, **Update Files…** (`message.updateFiles`) and **OK** (`message.ok`), shown once over the window the person was working in (16 S304) by `mainWindow.sayOldLayout(path, hostWindow)`. CONVWIN also gets `app/shell/profile_calls.rs` (`profile_load`, `:221-261`, only its old-layout answer: `failed` with exactly the sentence, 13 S185). |
| the person's loads (prep risk 7) | File › Load Profile… and a Search result in another profile call `mainWindow.loadProfileByPerson(path)` (SHELL writes both lines, 2.10), which asks `backend.isOldLayoutProfile(path)` (SHELL declares it in `ui/backend_model.rs`; CONVWIN writes the rule `pub fn is_old_layout_file(path: &str) -> bool` in `ui/main_window/backend/profile_files.rs`) and on true runs `convertOne`. `backend.loadProfile` (`ui/backend_model.rs:195`) stays the plain load the API, auto-load and `--profile` use, so they never open the window (16 S305). |
| `qml/MainConvert.qml` | `function convertOne(path, then)`, `function sayOldLayout(path, host)`, `function loadByPerson(path)` and `function lastProfileFailed(path, reason): bool` (true: an old-layout last profile, handled with no Forget It question, 16 Q69). SHELL writes the `Main.qml` lines (2.10). |
| Risk 8 start order | What's New, the update check and once-only messages run in the continuation; `show_tests.rs` pins it. |
| Q6 `--enable` after Not Now | Keep today's rule: `--enable` runs whatever profile is open (the new empty one). |
| 3.13 fields beyond the contract | Use them: `PlanItem.zip_name`, `PlanItem.in_place` (`core/converter/plan.rs:50, 52`), `ConvertPlan.data_folder` (`:63`), `Report.zip_problem` (`run.rs:43`); the re-exports in `core/converter/mod.rs:32-39`. |
| `profile.state` (SEAM with API) | `data_calls/profile.rs` writes `"settings_open": binding_builder::settings_have_edits(model)` inside `profile_state`'s own lend (the key replaces `pane_open`, `:45`, which read `w.pane_dirty` outside it). |
| `data_calls/profile.rs:284` | `model.delete_boxes(&refs, &[])`, its `Result` mapped, no panic. `profile.import`'s journal step is written against API's names (2.5). |

Files gained: `qml/OldLayoutMessage.qml` (new), `ui/system_tray.rs`, `ui/system_tray.cpp`,
`N/ui/include/gremlin_ui_system_tray.h`, `app/shell/profile_calls.rs`, `ui/device_pack_window.rs`,
`ui/backends/device_library.rs`, `qml/LibraryPageActive.qml`, `app/library_owners.rs`, `qml/LibraryPageCopy.qml`
(old-layout branches only), `app/shell/start_steps/tests.rs` (the two counts).
Lost: none. Not CONVWIN's (integrated): `qml/MainGoTo.qml` and `ui/backend_model.rs` are SHELL's, which writes
CONVWIN's lines in them.

### 2.16 OSC

| Item (prep `w2prep-osc.md`) | Answer (LEAD) |
|---|---|
| Q1 the words for one copy | "(+1 copy)" for one, "(+n copies)" otherwise (a grammatical form of the spec's text, recorded for the lead's report). |
| Q2 reading the list form across batches 10 and 11 | Both sides call core's `action_ids` / `set_action_ids` directly (2.12 Q15); `osc_feedback_window.rs` may keep `copies` / `set_action` as private helpers; no ui-level helper is shared. The editor's `draft.copies` comes from ROWS-RUST's `editor_json` `"copies"` (int). |
| Q3 the Feedback form's frame (09 S198) | ROWS-QML's `qml/OscFeedbackForm.qml`; OSC owns only `OscFeedbackEditor.qml`'s content (the copies label, the header comment that named the pane). |
| Q4 "not in the current profile" for a list row | Shown only when none of its ids is in the profile (09 S158: the row is on when any copy is on). |

Files: no change.

## 3. Shared names across groups

| Name | Exact text | Defined by | Used by |
|---|---|---|---|
| control text, device, row ids | R5: `"<InputType::name()> <profile file id>"`, a key `extended << 8 \| scan code`; `normalize_uuid(guid)`; `"<device>/<control>"`, `"<device>/"`, `"mode/<name>"`, `"output/<name>"` | contract 3.10, this file | ROWS-RUST, PAGEBACK (`control_text`), SHELL, EDBACK, EDCANVAS (`pressFound`), HEALTH (merged, agrees) |
| `edit_in_flow(row)` | JSON `{device, control, mode}` in R5's form; "" for a group row | ROWS-RUST | ROWS-QML → SHELL's `openBindingFlowEditor` |
| `FlowEditor.show_control` | "" or `{"error": "<sentence>", "code": "not_found" \| "bad_args"}`; `control` also a shown name, any case | EDBACK | EDFRAME (`showControl`), SHELL |
| window members | `property alias editor`; `function showControl(device, control, mode)` (-> "" or the object `{error, code}`); `function showEverything()`; `function act(id, args)`; `function guardSettings(proceed)` | EDFRAME | SHELL (`MainWindows.openBindingFlowEditor`, Load/New/Quit), HEALTH (`DialogHealth.qml:288`) |
| `openBindingFlowEditor(device, control, mode)` | in `qml/MainWindows.qml`; returns "" or the editor's `{error, code}` object | SHELL | ROWS-QML (pages), the `tools.bindingFlowEditor` row |
| `FlowCanvas` | `editor`, `act` properties; `zoomFit()`, `zoomToSelection()`, `zoomStep(sign)`, `bringIntoView(ids)` | EDCANVAS | EDFRAME |
| the drag key | `"application/x-gremlin-flow-item"`, value the row's shown name | EDCANVAS | EDFRAME (panel rows) |
| `chart_json`, `selection_json`, `setup_json`, `library_json`, `status_json`, `lights_json`, `found_json` | 2.1's shapes | EDBACK | EDCANVAS, EDFRAME |
| box-making answers | `{"box": "<id>"}`, `{"binding": "<start id>"}`, `{"refused": "<sentence>"}`; the run's `result.box` | EDBACK, EDFRAME | E2E |
| `flowEditor.connection.add` with no `point` | from a start or a one-point box; else `bad_args` "Name the point: <names>." | EDBACK, EDFRAME | E2E |
| places in ids | `bindings.get`'s `place` is the saved place; `flowEditor.select.area {x, y, width, height}`, `flowEditor.box.add {x, y}` and `flowEditor.flow.insert {x, y}` are drawn points; `flowEditor.box.move {box, x, y}`: USER 16 (with a), the saved place, so it matches `bindings.get`); chart boxes' `origin` with 16 a) (R4) | EDBACK, API | EDCANVAS, E2E, CARRY |
| `box_named(name)` | `-> QString`: `{"box"}`, or `{"error", "code": "not_found" \| "bad_args"}` (13 S170) | EDBACK | EDFRAME, EDCANVAS (every run naming a box) |
| `move_box(box, x, y)` | `-> QString`; moves the rest of the selection by the same offset when `box` is selected, one step (replaces 3.10's `move_boxes(json)`) | EDBACK | EDCANVAS, EDFRAME (`flowEditor.box.move`) |
| `Commands.trigger(id, kind, args)` | `c.run(args)`; answers `false`, the run's `{error, code}` object, or `true`; `runAction` accepts a menu command's `optional` names | FORMS-QML | SHELL (`_apiRunCommand`, the `tools.bindingFlowEditor` row) |
| `run_command_id`, `js_call_run` | `run_command_id(&self, host, command_id: &str, args: &str) -> Result<bool, MainError>`; `fn js_call_run(&mut self, command_id: &str, args: &str) -> JsResult` | SHELL | `app/shell/window_calls.rs` (SHELL), the stubs (SHELL; APPREAD's `gripes1.rs` merge-only) |
| `FLOW_PANELS` | `pub const FLOW_PANELS: [&str; 3] = ["flow-setup", "flow-library", "flow-shortcuts"]` in `ui/device_map/options.rs` | EDBACK | the Device Mapping Editor's `reset_panels` (keeps them) |
| `ShortcutsWindow.windowKey` | `property string windowKey: "shortcuts"`; `FlowShortcuts` sets `"flowShortcuts"` and its own title (USER 13 a)) | EDFRAME | `DeviceMapShortcuts.qml` (unchanged default) |
| `Commands.refused(sentence)` | returns `{actionRefused: true, reason}`; `runAction` answers `{ran: false, reason}`; `runOwn` returns it as is | FORMS-QML | EDFRAME (all `flowEditor.*` runs), CONTROLBOX |
| `Commands.tokenOfItem(item)` | the token of the first ancestor (or the item) that is a registered window or its `contentItem`; "" when none | FORMS-QML | `qml/action_kinds.js` (FORMS-QML), every form inside the editor window |
| the opener's error | `_findOrOpen` passes an opener's `{error, code}` on | FORMS-QML | SHELL (`openWindowByName` for `convert`: `not_ready`, "The update window opens only when there are files to update.") |
| `M.submenu(label, quick, sections, opts)` | in `theme/Gremlin/Menus/menu_model.js`, `{kind: "submenu", text, quick, sections, enabled, actionId, noAction}`, drawn by `ContextMenu.qml` | ROWS-QML | EDCANVAS (`FlowCanvasMenu.qml`), PINS (harness `dump()`) |
| `BoxForm` | QML element (`import Gremlin.Backend`): `draft` (int, write: `edit_box`'s `draft`), `action` (the form's model, `actionChanged`) | FORMS-A | EDFRAME (`FlowBoxSettings.qml`) |
| a box form's loading | `_form.setSource(_boxForm.action.qmlPath, {action: _boxForm.action})`; `edit_box`'s `form` stays the registry's text for the control API | FORMS-A (`qmlPath`), EDBACK (`form`) | EDFRAME |
| form host properties | `inLoop` (bool), `shownMode` (string), declared on the form's root; set by the dialog when the item has them | FORMS-QML (declares; Wait's `inLoop` exists) | EDFRAME |
| the dialog's own rows | bind `action.actionLabel`, `activateOnPress`, `activateOnRelease`; the activation rows shown when `canChangeActivation` and `actionBehavior` is `"button"` or `""` (2.2) | FORMS-B (members), FORMS-A (rules) | EDFRAME (`flowEditor.box.set.*`) |
| a form's input type | `action.actionBehavior` (no host `inputBinding`); `""` for a box nothing reaches (stage 1 question 7 a)) | FORMS-A (L6) | FORMS-QML (Map to Mouse), EDFRAME (the activation rows) |
| `control_box_model()` | `-> *mut QObject` (QML `controlBoxModel()`), CONTROLBOX's `new_binding` made at `edit_box(start)`, freed at `box_ok(0)` / `box_cancel(0)` / forced close | EDBACK | EDFRAME → `FlowControlSettings.qml` `inputBinding` |
| `new_binding` | `pub fn new_binding(parent: usize, at: BindingAt, enumeration_index: i32) -> usize` (`ui/profile_qml_model.rs`) | CONTROLBOX | EDBACK |
| `FlowControlSettings.qml` root | `property InputItemBindingModel inputBinding` | CONTROLBOX | EDFRAME |
| `control_box_has_edits()` | `pub fn control_box_has_edits() -> bool` in `ui/backends/flow_editor.rs` (USER 1 a)): a lock-free read of the open editor's `Arc<AtomicBool>` | EDBACK | API (`settings_have_edits`) |
| `settings_have_edits` | `pub(crate) fn settings_have_edits(model: &ProfileModel) -> bool` in `app/binding_builder.rs` | API | API (`edit_check`, the Applier), CONVWIN (`profile.state.settings_open`) |
| `FlowEditorEnv::announce`, R6 | after each edit, Undo and Redo, once the lock is let go: `OpenProfile::announce` | EDBACK, PAGEBACK | each other (the pages and the editor rebuild) |
| `gate_state()` | `pub(crate) fn gate_state() -> (String, bool)` in `app/flow_editor_host/env.rs` (R8) | EDBACK | PAGEBACK (`app/layout_world.rs`) |
| `LayoutWorld::active_mode`, `paused` | `fn active_mode(&self) -> String; fn paused(&self) -> bool;` (required) | PAGEBACK | ROWS-RUST (`paths_of` through PAGEBACK) |
| `offered_kinds` | `pub fn offered_kinds(input: Option<InputType>, vjoy_output: bool, priority: &serde_json::Value) -> OfferedKinds`; groups don't repeat the quick three; empty groups left out | FORMS-A | `RustEditorBackend::offered`, headless callers |
| `OfferedKinds` JSON | `{quick: [{tag, name}], groups: [{title, kinds: [{tag, name}]}]}` (serde of `OfferedKinds`, `OfferedGroup`, `OfferedKind`) | FORMS-A | EDBACK, ROWS-RUST (`insert_kinds`), ROWS-QML, PINS (harness) |
| `HEADING_ORDER` | `pub const HEADING_ORDER: [Heading; 4]` in `offered.rs` | FORMS-A | `ActionRegistry.headingsJson`, EDBACK if it groups by heading |
| `RustEditorBackend::offered` | `pub fn offered(&self, input: Option<InputType>) -> OfferedKinds` (outside the lock) | FORMS-A | EDBACK (`insert_menu`, `library_json`), PAGEBACK (`ProfileAccess::offered`) |
| `new_box_env`, `start_new_box` | `pub fn new_box_env(&self, kind: &str, input: InputType) -> CreateEnv` (outside the lock); `pub fn start_new_box(&self, model: &mut ProfileModel, box_id: &str)` (inside the same step) | FORMS-A | EDBACK (`add_box`, `insert_item`), PAGEBACK (`ProfileEdits::insert_item`), API (`bindings.add`, the plugin Applier) |
| `EditorWorld` | 2.7 L4: without `actions_for`, `binding_redrawn`, `editor_objects`; `start_new(&self, model, tag, action)`; `action_priorities` kept | FORMS-A | FORMS-B (`app/editor_world.rs`), PAGEBACK (`ui/sensitivity_world/qt.rs`, expected error batches 8-10) |
| `open_detached`, `detached_data`, `close_editor`, `response_curve::{fill, read_data_as_stored, write_data}`, `fields::{set_label, set_property}` | unchanged | FORMS-A | PAGEBACK (`backends/sensitivity.rs:163`, `sensitivity/read.rs`, `sensitivity/write.rs`) |
| `cond_element`, `insert_condition` | `pub(crate) fn cond_element(cond: &Value) -> Result<Element, EditorError>`, `pub(crate) fn insert_condition(action: &mut Element, el: Element)` (after the last `<condition>`, else at the end) | FORMS-B | PAGEBACK (`sensitivity/write.rs:33, :516-524`) |
| `new_editor`, `delete_later` | `new_editor(tag: &str, handle: u64, parent: usize) -> usize`, `delete_later(address: usize)` (`qt_support.rs:18, 68`), unchanged | FORMS-B | FORMS-A (`BoxForm`), EDBACK (frees the control box model), PAGEBACK |
| `RustEditorBackend::{tree, sync_tree}` go | | FORMS-A | CONTROLBOX (`profile_qml_model/bindings.rs:182-185`) |
| `EditorUi` | keeps only `later`; `QtEditorUi { later: LaterFn }` (`app/editor_world.rs:57-59`) | FORMS-B | CONTROLBOX |
| Merge Axis box names | "<name> N" written by `start_new` into `action-label` and the kind's `label`; the chart's name reads `action-label` | FORMS-B | EDBACK |
| `default_order()` | `pub fn default_order() -> Vec<(String, bool)>` (`ui/options_window.rs:382`) from `offered_order()` | FORMS-A | CONVWIN (`update_action_priorities`) |
| new declared ids | `editor.condition.set.mode {row, mode, on?}`; with USER 13 a) `flowEditor.shortcuts.open` | FORMS-QML, EDFRAME | the lead (`action_ids.txt` diff) |
| changed ids | `editor.chain.add.sequence` / `remove.sequence` keep their ids, `remove.sequence` loses `row`; the four `editor.mergeAxis.set.axis.first/second`, `editor.dualAxisDeadzone.set.axis.first/second` stay or go by USER 5 | FORMS-QML | the lead, PINS, E2E |
| `PagePart`, `record_step_with_page`, `ModelChange::inputs`, `set_plugin_command`, `modes::rename_mode_in_whole_box`, `SmallPath.plain_cant_send` | section 5 (W2-CORE) | W2-CORE (the lead's fixer) | ROWS-RUST, PAGEBACK, API, ROWS-QML |
| the page traits | D2 (2.12): `ProfileAccess`, `ProfileEdits`, `Page`, `RowPicture`, `UndoState` | ROWS-RUST | PAGEBACK, the fake page in `testkit.rs` |
| `RestoreMailbox`, `LayoutDriver::set_restore_wake`, `BaseCall::RestoreQueued` | D3 (2.12) | ROWS-RUST | ROWS-BRIDGE |
| the `hover` role | D5 (2.12) | ROWS-RUST | ROWS-QML (`BindingHoverPicture.qml`) |
| ControlTree members | signal `openRequested(string key)`, property `firstPickedKey`, roles `paths`, `hover` | ROWS-QML (ControlTree), ROWS-RUST (roles) | the four pages (ROWS-QML) |
| `RustLayoutProfile::new` | `RustLayoutProfile::new(world: Arc<dyn LayoutWorld>, guid: &str)` | PAGEBACK | `app/layout_pages/install.rs` (PAGEBACK), test builders |
| the OSC copies | `editor_json` `"copies"` (int); `action_ids` / `set_action_ids` called directly | ROWS-RUST (`editor_json`) | OSC (`OscFeedbackEditor` `draft.copies`) |
| `MainConvert.qml` | `convertOne(path, then)`, `sayOldLayout(path, host)`, `loadByPerson(path)`, `lastProfileFailed(path, reason): bool` | CONVWIN | SHELL (`Main.qml` forwarders and `onLastProfileFailed`) |
| `Main.qml` forwarders | `convertOne`, `sayOldLayout`, `loadProfileByPerson` (2.10) | SHELL | CONVWIN's QML callers, `MainDialogs.qml`, `MainGoTo.qml`, `DialogDevicePack.qml` |
| `isOldLayoutProfile` | `fn is_old_layout_profile(self: &Backend, path: &QString) -> bool` (SHELL declares) over `is_old_layout_file(path: &str) -> bool` (CONVWIN, `profile_files.rs`) | SHELL, CONVWIN | `MainConvert.loadByPerson` |
| the S303 sites' answer | `{old_layout: true, path}` | CONVWIN | SHELL (`DialogDevicePack.qml:650`), CONVWIN's own QML callers |
| the API's journal names | 2.5: `api_journal::Step {…}`, `recorded`, `edit_check(model)`, `refusal_error` | API | CONVWIN (`profile.import`'s step) |
| API answers | `bindings.list` `actions` are names; `bindings.add` answers `{id, box, changed, undo: true}`; `actions.types` has no `settable` | API | E2E, CARRY, PINS |
| `test_share_devices.py` steps | `bindings.action.open` becomes `bindings.row.editInFlow`, then `flowEditor.box.edit` | EDFRAME, EDBACK (ids) | PINS |
| `Helpers.closeActionPanes` | deleted by SHELL; KeyboardPage's call removed by ROWS-QML | SHELL, ROWS-QML | any other QML caller found at the merge |
| `qml/FlowPanelState.qml` | no `*Flow*Side*Panel*` file; `SidePanel.qml`'s first 12 lines without "Device Mapping Editor"; a `Flow*.qml` holding `SidePanel {` | EDFRAME | PINS (`test/unit/test_side_panel_shared.py`) |
| `_AT_LEAST` lines | one per new `tst_*.qml` (file, floor), from each writer's report | the lead (merge-only) | EDCANVAS, EDFRAME, FORMS-QML, ROWS-QML |

## 4. File owners changed

| File | Owner now | Was | Why |
|---|---|---|---|
| `theme/Gremlin/Menus/commands.js` | FORMS-QML | unowned; cluster C gave it to SHELL | three needs (`tokenOfItem`, `refused`, the opener's error); FORMS-QML merges first (batch 9); SHELL's part is in its own `main_commands.js` |
| `qml/MainGoTo.qml` | SHELL | unowned; cluster A gave it to CONVWIN | SHELL deletes its pane lines (`:75-110`); it writes CONVWIN's `:70` line too |
| `ui/backend_model.rs` | SHELL | unowned; claimed by both SHELL (the `run_command_id` arm) and CONVWIN (one invokable) | one owner; SHELL also owns `ui/main_window/backend/commands.rs` |
| `test/qml/test_qml_pieces.py` | the lead (merge-only) | unowned; cluster A: EDCANVAS, cluster C: PINS | four groups add a line; a missing floor fails the batch that adds the test |
| `N/app/tests/data/action_ids.txt` | the lead (merge-only, as 3.15) | | plus `editor.condition.set.mode` and the ids USER 5 and 13 decide |
| `test/parity_ui/test_share_devices.py` | PINS (wave 2) | FIXTURES (wave 3, 4.5) | its pane steps and its old-layout builder in one wave |
| `ui/action_editor_models/{effect_editors,simple_editors,simple_support,map_editors,response_curve}.rs`, `ui/action_editor_models/unknown_tests.rs`, `app/editor_install.rs` | FORMS-B | unowned | the same layer as FORMS-B's bridges |
| `ui/action_editor_backend/condition/mode.rs` (new, only if needed) | FORMS-B | | L12's split |
| `ui/action_editors.rs` (`Effect` enum only) | FORMS-A | unowned | L14 |
| `ui/box_form_model.rs`, `ui/action_registry_model.rs` (new; the second replaces `ui/action_kinds_model.rs`), `ui/action_editor_backend/testdata/unknown.xml`, `ui/action_editors/offered/tests.rs` | FORMS-A | | L15, L16 |
| `qml/FormPointsNote.qml` (new) | FORMS-QML | | the ten forms' note |
| `qml/FlowShortcuts.qml`, `qml/FlowPanelState.qml` (new), `N/app/tests/window_audit.rs`, `N/app/tests/window_audit_common/mod.rs` (new, pure move) | EDFRAME | `window_audit.rs` unowned | 2.2 |
| `qml/FlowCanvasMenu.qml`, `qml/FlowRulers.qml`, `test/parity_ui/test_flow_canvas_gestures.py` (new) | EDCANVAS | | 2.3 |
| `test/qml/gremlin_style/tst_flow_canvas.qml` (new) | EDCANVAS | the block's `test/qml/flow/tst_flow_canvas.qml` | the folder the QML runner reads |
| `ui/device_map/options.rs` (defaults, `FLOW_PANELS`, `reset_panels`' keep rule, `reset_side_panels`) | EDBACK | EDBACK (two defaults only) | wider scope |
| `qml/OldLayoutMessage.qml` (new), `ui/system_tray.rs`, `ui/system_tray.cpp`, `N/ui/include/gremlin_ui_system_tray.h`, `app/shell/profile_calls.rs`, `ui/device_pack_window.rs`, `ui/backends/device_library.rs`, `qml/LibraryPageActive.qml`, `app/library_owners.rs`, `qml/LibraryPageCopy.qml` | CONVWIN | unowned (`library_owners.rs`: LIBRARY in wave 1) | 2.15 (old-layout parts only, apart from the new file) |
| `app/shell/start_steps/tests.rs` (the two counts) | CONVWIN | unowned | 2.15, beside its `start_steps.rs` change |
| `app/shell/data_calls/profile.rs` | CONVWIN (whole file) | CONVWIN | confirmed; written against API's names |
| `app/shell/data_calls/bindings_connect.rs` (new), `data_calls/parts.rs`, `data_calls/parts_tests.rs`, `tools/gremlin_mcp/README.md`, `tools/gremlin_mcp/bindings_tools.py` (new) | API | unowned | the new calls and tools; the journal's Step shape |
| `N/ctl/src/cli.rs`, `N/ctl/src/help.rs` | none | API | nothing to change |
| `app/profile_host.rs` (lines 939-951 only), `app/profile_host/tests.rs` (four callers only) | APPREAD | unowned (late item) | the `#[cfg(test)]` `create_action` wrapper over the old call |
| `core/layout_world.rs`, `app/layout_world.rs`, `app/layout_pages/install.rs` | PAGEBACK | unowned | 2.14 |
| `app/sensitivity_wiring.rs` (the two delegating `LayoutWorld` methods only) | PAGEBACK | unowned | its `impl LayoutWorld` (`:148`) breaks with PAGEBACK's two required methods |
| `ui/binding_pages/page_restore.rs`, `ui/binding_pages/control_layout/hover.rs` (new) | ROWS-RUST | | D3, D5 |
| `ui/binding_catalog.rs` | none | ROWS-RUST | nothing to change |
| `ui/binding_pages.cpp` | ROWS-BRIDGE | unowned | the C++ body of the extern it removes |
| `qml/control_menu_insert.js` (new); `ui/gripes_gg4_x1_tests.rs`, `ui/gui_gripes_gg4b_tests.rs` (two test deletions only) | ROWS-QML | unowned | 2.11 (the one `OfferedKinds` converter; wave 3 addendum R7 / (f)) |
| `qml/ControlFindBar.qml`, `qml/OscFeedbackForm.qml` (new), `theme/Gremlin/Menus/menu_model.js`, `ContextMenu.qml`, `ContextSubmenu.qml` (new, if needed); with USER 9 `qml/ListAppearancePanel.qml`, `qml/PageAppearance.qml`, `qml/XboxPadCard.qml` | ROWS-QML | unowned | 2.11 |
| `qml/MainPageHost.qml`, `ui/window_plumbing/tools/window_calls.rs`, `ui/main_window/backend/commands.rs` | SHELL | unowned | 2.10 |
| `qml/MainQuit.qml`, `qml/MainProfileSave.qml` | SHELL | unowned | the Quit guard and File > Recent (2.10) |
| `ui/main_window/backend/host.rs`, `ui/backends/main_backend.rs`, `ui/backends/main_backend/tests.rs`, `app/main_window/tests.rs` (the `js_call_run` lines only) | SHELL | unowned | the host trait gains `args` (2.10); `app/test_mode/main_run/tests/gripes1.rs:627` stays APPREAD's, its stub merge-only |
| `core/profile_model/{undo_list,undo_record,flow_edit,actions,modes,mod}.rs`, `core/binding_summary/path.rs`, `core/history.rs`, `core/history/describe.rs`, `core/history/tests.rs`, `N/core/tests/history_golden.rs`, `ui/backends/history.rs` (the `closesPanes` role) | W2-CORE (the lead's fixer, before wave 2) | wave 1 owners, merged | section 5 |
| `app/profile_host.rs` (rest) | none | | no restore lines (D3) |
| `test/golden_files/history_describe.json`, `test/golden_files/history_window_backend_expected.json` (the `closesPanes` key only) | W2-CORE | FIXTURES (wave 3, W3 F1) | they pin the History key W2-CORE removes (section 5 item 6); FIXTURES keeps the rest of both files |
| `qml/DialogHealth.qml` (the Why panel's repeated hover text only) | a small fixer after batch 11 | HEALTH (wave 1, merged) | HEALTH's open item 2 (LEAD-CHECK 19:49) |

## 5. Merge order changes

- **New, before wave 2's worktrees are cut: W2-CORE**, one Sonnet fixer on `bf/stage1`, the helper box compiling core
  (no timing data yet; rough guess 15-25 min). No wave 2 group owns a core file other than `core/layout_world.rs`
  (PAGEBACK), and API cannot compile its journal without these. Items, each with a test in the file's own tests:
  1. `core/profile_model/undo_list.rs` (and `undo_record.rs`), `pub use undo_list::PagePart;` in `mod.rs`:

     ```rust
     /// A page's own part of a step: its layout before and after, put back through the page's restore.
     #[derive(Clone, Debug, PartialEq)]
     pub struct PagePart { pub modes: Vec<String>, pub before: serde_json::Value, pub after: serde_json::Value }
     impl ProfileModel {
         /// One step for one gesture that changes the profile and a page's own layout together: `f`'s change and
         /// `page`, played together. Undo checks the profile part can be put back (else CANT_PUT_BACK, nothing
         /// played), puts it back, then calls the place's restore with `page.before`; Redo plays it forward, then
         /// `page.after`. `f` changed nothing: a page step alone (as `push_page_step`, passes_lock false). A
         /// Refusal: no step, the profile put back. The step's modes are the change's and `page.modes`. Refused
         /// while the profile is running (a `StepKind::Move` given here is kept as Wiring). Inside another capture
         /// it makes no step (as `record_step`).
         pub fn record_step_with_page<R>(&mut self, place: StepPlace, kind: StepKind, label: &str, page: PagePart,
             f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>) -> Result<R, Refusal>;
     }
     ```

     Inside, the private `Change::Model { kind, change, page: Option<PagePart> }`. `set_page_restore`'s doc
     (`undo_list.rs:213`) says the page registers with each step (D3). Test in `tests_undo.rs`: a combined step undoes
     both halves in one Undo, from either window's place.
  2. `ModelChange::inputs(&self) -> &[InputKey]` (`undo_record.rs:57`): the inputs it changed and the inputs whose
     starts reach a box it changed, before or after, each once, computed in `ModelChange::between` (`:239`) beside
     `modes`, and kept in a new private field `marked: Vec<InputKey>` (the struct already has a private
     `inputs: Vec<Changed<InputKey, Input>>`, `:58`, which stays and is not the accessor's source). For the "(by API)" marks (13 S7; real `mark_api_changed(&mut self, keys: &[InputKey])`, `saved.rs:143`).
  3. `ProfileModel::set_plugin_command(&mut self, start: &str, link: Option<&str>) -> Result<(), Refusal>` in
     `flow_edit.rs` (15 S10, 3.1; checks as `set_note`, `:144`).
  4. One public per-box mode rename for API: today's private wrapper `fn rename_mode_in_box(element: &mut Element, old:
     &str, new: &str) -> bool` (`modes.rs:133-136`: `actions::rename_target_modes`, then `actions::rename_mode_in_box`)
     becomes `pub fn rename_mode_in_whole_box` (same signature; a new name so it is not confused with the public
     `actions::rename_mode_in_box`, `actions.rs:96`, mode tests and `<lane>` only, which stays as it is, and so does
     `rename_mode_in_mode_tests`, `flow_edit.rs:484`). Its caller in `modes.rs` (`:586-589`) switches to the new
     name (`rename_mode_in_copy`, `:140`, lost its last caller in cd31988e9 and 85151b568 and was deleted, 2026-12-24). The Undo list's held copies already follow Change Mode
     targets through that wrapper, so this is a visibility change with no behaviour change and no W2-CORE test; API's
     `a_journal_steps_change_mode_target_follows_a_rename` (2.5) is the test that fails on the old code.
  5. `SmallPath.plain_cant_send: Option<String>` (`core/binding_summary/path.rs`): a plain chip's red "⚠" tooltip
     (16 S122). Today a plain path returns with no tags (`path.rs:180-185`), so the text is lost once the row role
     `cantSend` goes.
  6. History's `closes_panes` out: `core/history.rs:378`, `core/history/describe.rs:66, 145`,
     `core/history/tests.rs:372`, `N/core/tests/history_golden.rs:206`, `ui/backends/history.rs:177` (`closesPanes`).
     Its reader `qml/DialogHistory.qml:184` is SHELL's. In the same commit W2-CORE removes the key from the two
     goldens that pin it, `test/golden_files/history_describe.json` (67 `closesPanes` entries, read by
     `N/core/tests/history_golden.rs:132`) and `test/golden_files/history_window_backend_expected.json` (150, read by
     `ui/backends/history/tests.rs:191`); else both tests are red from W2-CORE to batch 13. It is a key the spec
     removes, as the wave 3 addendum's C4 did for window placement; both files are named for the user under U1, and
     FIXTURES keeps the rest of them.
- **Batches unchanged** (contract section 9). Dependencies across batches that this file adds, all from an earlier
  batch to a later one or in QML (not compiled between batches):
  - EDCANVAS (batch 9) builds its Insert with ROWS-QML's `M.submenu` (batch 10): QML, checked only at the end.
  - FORMS-QML's `commands.js` (batch 9: `refused`, `tokenOfItem`, the opener's error, `trigger`'s arguments) before
    SHELL's opener answer and `_apiRunCommand(id, args)` (batch 11).
  - EDBACK's `gate_state()` (batch 9) before PAGEBACK's `app/layout_world.rs` (batch 10); FORMS-A's `new_box_env`,
    `start_new_box`, `offered` (batch 8) before EDBACK (9) and PAGEBACK (10).
  - API's `settings_have_edits` (batch 10) before CONVWIN (11); ROWS-QML removes KeyboardPage's
    `Helpers.closeActionPanes` call (10) before SHELL deletes it (11).
  - Expected errors stay as listed: `ui/sensitivity_world/qt.rs` from batch 8 to 10.
- **Merge-only lines** added to 3.15: `ui/lib.rs` `pub mod box_form_model; pub mod action_registry_model;` (FORMS-A;
  replaces `pub mod action_kinds_model;`); `N/ui/build.rs` `QT_FILES` `src/box_form_model.rs`,
  `src/action_registry_model.rs` (replaces `src/action_kinds_model.rs`); `test/qml/test_qml_pieces.py` one
  `_AT_LEAST` line at the merge of each group that adds a `tst_*.qml` (EDCANVAS, EDFRAME, FORMS-QML, ROWS-QML), from
  its report; `N/app/tests/data/action_ids.txt` also gains `editor.condition.set.mode`, `osc.feedbackEditor.ok`,
  `osc.feedbackEditor.cancel` (2.11) and `flowEditor.shortcuts.open` (USER 13 a)); the four `set.axis` ids stay (USER
  5 a)); at SHELL's merge, `app/test_mode/main_run/tests/gripes1.rs:627`'s `js_call_run` stub gains `_: &str` (APPREAD's
  file, 2.10); `qml/ActionNode.qml:454` reads `ActionKinds.kindOf`, which FORMS-QML deletes in batch 9 while REMOVE
  deletes ActionNode only in batch 13: after batch 10 no pane creates ActionNode, so it goes on the expected qmllint
  list from batch 9 to batch 13.
- **After batch 11, before batch 12: one PINS resume and one E2E resume** (Sonnet each; both groups are finished on
  `bf/pins` and `bf/e2e`, LEAD-CHECK 20:05, but this file gives them new work):
  - PINS: the harness stubs (`bf/pins:test/unit/control_menu_harness.qml:50-52`: `insertKinds()` answers a flat
    `[{tag, name}]`, `editInFlow(k)` and `insertItem(k, item)` take a key) change to 2.11 Q7's shapes; `dump()` learns
    the `submenu` kind; the `row-locked` expected rows from 2.11 Q5; `_KNOWN_UNFIXED` counts from EDFRAME, EDCANVAS,
    FORMS-QML and ROWS-QML; HEALTH's missing ui-level test and `main_health` loop count test (LEAD-CHECK 19:49 item
    4). Already done on `bf/pins`: `test_share_devices.py`, the `test_actions_219_more.py` rename block,
    `test_open_ids.py` and `test_list_pages_alike.py`.
  - E2E: `new_box` (`bf/e2e:test/behaviour/test_binding_flow.py:163-172`) reads `answer["box"]` or `answer["id"]` at
    the top level, but `action.run` answers `{ran: true, result: {box}}` (`commands.js:697-702`), so it reads
    `answer["result"]["box"]`; the `box.move` place check (`:297-300`) stays as written with USER 16 a) and compares
    drawn places with its b) or c).
- **After batch 11: a small HEALTH fixer** in `qml/DialogHealth.qml`: the loop's Why panel shows the hover text before
  01 S271's text (HEALTH's open item 2), so the repeat goes.
- **For the picture compare: new on-screen words to check against the glossary**: Chain's **Fewer Steps** /
  **Remove Steps** question (2.9), the Treat as question (2.4), the tray tip's return to "Gremlin-Platforms" (2.15),
  the update window's `not_ready` sentence (2.10), "<device name> has no Module Setup now." (2.2), the editor's
  shortcuts window title "Binding Flow Editor Keyboard Shortcuts" (2.2), and the ten `FormPointsNote` lines (2.9).
- **Before this file's commit**: its line in `claude/plans/README.md` is already there (`:134`).

## 6. Tests added or moved

| Group | Test | Why it fails today |
|---|---|---|
| W2-CORE | `tests_undo.rs`: a combined step is one Undo from either place; `ModelChange::inputs` lists a reaching input (item 4 is a visibility change with no test of its own) | no such call |
| EDBACK | 2.1's ten | no module |
| EDFRAME | `N/app/tests/window_audit_flow.rs`; the menu-id source check; `side_panel_state_qml_tests.rs` memory-name case | no window; a literal |
| EDCANVAS | `test/qml/gremlin_style/tst_flow_canvas.qml` (moved folder) with the red-target row; `test/parity_ui/test_flow_canvas_gestures.py` (new, end of the build) | no canvas |
| CONTROLBOX | the block's two | no start |
| API | the block's, plus `a_held_settings_dialog_refuses_bindings_set_as_not_ready`, `a_journal_steps_change_mode_target_follows_a_rename`, `bindings_add_gives_a_new_vjoy_box_a_free_output`, `the_applier_names_a_new_merge_axis_box` | the World field reads the pane; the journal holds no `ModelChange`; no new box's own start |
| APPREAD | the block's; `profile_host/tests.rs`' four callers rewritten | old call |
| FORMS-A | 2.7's kept and added list (`a_new_box_gets_its_own_start`, `an_editor_whose_draft_is_gone_reads_nothing_without_an_error`, `offered_reads_the_persons_order_from_the_world`, `a_box_form_gives_the_drafts_model_and_lets_it_go`, `an_unreached_box_has_no_behavior`, the `FIELDS` and `form` prefix guards, the `HEADING_ORDER` match) | no drafts, no registry reads |
| FORMS-B | `a_merge_axis_editor_has_no_pick_list_call`, `a_new_map_to_vjoy_box_starts_on_a_free_output_of_its_mode` (renamed), `merge_axis_boxes_are_named_merge_axis_1_then_2`, `a_new_mode_test_starts_on_the_editors_mode` (two cases), `the_wait_model_properties_exist`; `actions_for_comes_from_offered_for` dropped | pick lists today; no mode test |
| FORMS-QML | `test_forms_have_no_lists.py` plus `test_a_form_uses_only_its_own_ids`; `tst_action_kinds_windows.qml` (third case changed); the menu-command arguments case (2.9); `test/parity_ui/test_forms_in_flow_editor.py` (end of the build) | lists, `_root.`, cache keyed by kind; `trigger` passes no arguments |
| SHELL | `test/unit/test_flow_editor_ways_in.py` | no button |
| ROWS-RUST | the prep's list; `a_combined_delete_is_one_step_from_either_place`, `a_restore_from_the_editors_undo_waits_for_the_wake`, `insert_from_a_row_gives_a_new_vjoy_box_its_output` | per-page lists; no mailbox; no row Insert |
| ROWS-QML | `test/parity_ui/test_binding_rows.py` (end of the build, with the OSC form's OK case), `tst_binding_path_line.qml`, `tst_binding_hover_picture.qml`, `test/unit/test_control_tree_rows.py`; deletes the two pane tests of the wave 3 addendum's R7 | child rows and the pane today |
| ROWS-BRIDGE | the source check, worded for the base | pane calls there |
| PAGEBACK | the block's Sensitivity test; a page edit through `AppLayoutWorld` counts one announce | it writes lists; `announce` is the empty default |
| CONVWIN, OSC | the blocks' | no gate; one id |
| PINS (moved in) | `test/parity_ui/test_share_devices.py` (from FIXTURES); deletes `test_actions_219_more.py:107-190`; the resume's harness and HEALTH tests (section 5) | pane steps, old builder; flat insert list |
| E2E (resume) | `new_box` reads `result.box` (section 5) | reads the top level |

Moved or replaced: `test/qml/test_qml_pieces.py` becomes merge-only; the editor golden replays and the page golden
replays wait for USER 3.

## 7. Questions for the user

Numbered by how much they hold up writing; each says which groups it blocks.

**Answers so far** (`W2-ANSWERS-OVERNIGHT.md`, 21:28-21:30). Question 7 is answered a) by the user at 21:30 ("Run just
runs"). Questions 1-6 and 8-15 are taken as recommended, a), overnight under the user's stage 1 answer 9 a), and are
listed for the user in the morning; any can be overruled then. Writers code the a) branch of each, and nothing else
(no switch for the other branch). Each option's text below is the answer: where the record's one-line summary is
shorter (question 13: the record names only 16 S60, while the option adds the id to 16 S60 and 13 S169), the option
text holds; the lead corrects the record's line.
Question 16 is new (from both reviews of this file) and is not answered yet.

**1. Does the control box's settings dialog keep its changes until OK, like a box's dialog?** (blocks CONTROLBOX,
EDBACK, API; EDFRAME's leave check)

   The control box is the box of the control itself on the chart. Its dialog has Treat as, the virtual button and the
   Note (16 S85), and "the dialog's OK and Cancel are the box dialog's own"; for a box's dialog, OK applies the
   changes as one Undo step and Cancel changes nothing (16 S83). The contract (3.10) wrote that the control box dialog
   "edits … at once", which leaves its Cancel nothing to cancel. 05 S46 asks before a Treat as change that removes the
   binding's connections.

   - a) The dialog keeps its changes until OK: OK writes all three as one Undo step ("Edit Button 3"), Cancel drops
     them, and the Treat as question's yes removes the connections with that OK. Why: the two dialogs then work the
     same way, and Cancel means what it says. For the build: CONTROLBOX's model holds the edits; EDBACK writes them at
     OK; the control API's "a settings dialog has changes" fact also counts them. Effort: no timing data yet; rough
     guess 5-10 min more inside CONTROLBOX's and EDBACK's work.
   - b) Each change is made at once as its own Undo step; OK and Cancel only close the dialog. For the build: as the
     contract wrote it; Cancel can't take a change back (Undo can). Effort: none extra.

**2. Is a Sensitivity Save made from a Home card a step on the one Undo list?** (blocks PAGEBACK, ROWS-RUST)

   05 S156 (decided 2026-12-13) says that when the Sensitivity window is opened from a Home card and Device Bindings
   is not showing that device, "the page's Undo cannot undo a Save made from the card; the user restores it from
   Tools › History instead". The newer 05 S127 and S35 (2026-12-23) put "the Sensitivity window's Save and Remove (one
   step per axis written)" on the profile's one Undo list, which no longer belongs to a page. The two now disagree.

   - a) Every Save and Remove from the Sensitivity window is one step per axis on the one list, however the window
     was opened, so Ctrl+Z on any binding page or in the Binding Flow Editor takes it back; the lead rewords 05 S156's
     card sentence. Why: S127 and S35 already say so, and the card's exception existed only because the Undo list was
     the page's. For the build: PAGEBACK records the step and the page relay goes. Effort: none extra.
   - b) A card's Save stays off the list (History only), as S156 says. For the build: two write paths to keep, with
     and without a step. Effort: no timing data yet; rough guess 10-15 min more.

**3. May the tests recorded from the old Python program drop only the steps the spec removed?** (blocks the replay
tests of FORMS-A, FORMS-B and ROWS-RUST; the same subject as wave 1's point 5 for wave 3, so one answer can cover all)

   The editors have nine golden files recorded from the old Python program. Five replay through the editors' backend
   and open each editor by its place in the old tree (`who: "<root>#<node>"`, `ui/action_editor_backend/tests.rs:
   553-563`): `testdata/simple.json` (1,108 calls), `rest_a.json` (189), `rest_curve.json` (27), `macro.json` (372)
   and `condition.json` (182). About 240 of those 1,878 calls go with the tree, the child lists, the Root kind and the
   pick lists. Four more replay the editors' rules with no profile (`base_golden.json`, `simple_golden.json`,
   `axis_pair_golden.json`, `condition_golden.json`). The five binding pages also have recorded replays
   (`ui/binding_pages/*/testdata/golden.json`, about 1-2 MB each); 23 of their 31 scenarios also drive the action pane
   and the page's own Undo (`beginPane` 15 times, `undo` 89 times), which stage 1 removes (16 S88, S124). The project
   rule keeps frozen test references "until the user says so"; your answer 21 dropped only READERS' and HISTORY's
   comparisons.

   - a) Keep them and trim only what the spec removes, with a small script run once by each of those groups on its
     branch: the editors' tree calls, removed calls, Root editors' calls, `inputItemChanged` lines and draft `edits`
     counts; the pages' pane calls, page Undo/Redo calls and the Undo texts each step records. Every other recorded
     answer stays as the frozen check (about 1,640 of the editors' 1,878 calls; the pages' rows, filters, groups and
     names). The script is kept with this stage's records under `claude/audits/`, not in the program, so it is not
     one-time code. Why: they keep guarding everything stage 1 does not change. Effort: no timing data yet; rough
     guess 5-15 min inside each of the three groups.
   - b) Delete the replays that need the tree or the pane, as answer 21 did, and keep the rule goldens with their
     removed scenarios deleted by hand; new hand-written tests replace them. Why not a): the forms and the rows lose
     most of their check against the old program. Effort: smaller (deletions).
   - c) As a), but the script is committed as one-time code (a `ONE-TIME (OT-9)` comment and a "One-time code" entry
     in `claude/todo.md`), kept until you say it can go. Effort: as a), plus the tracking lines.

**4. Can two settings dialogs be open at once in the Binding Flow Editor?** (blocks EDBACK, EDFRAME)

   A double-click on a box opens its settings (16 S83); S84 greys Undo and Redo "until it is closed"; the status bar
   has one line, "Editing: <action> (OK is one Undo step)" (S66). Nothing says what a double-click on another box does
   while a dialog is open.

   - a) One at a time: a double-click (or Enter) on another box brings the open dialog to the front and changes
     nothing; you close it first. Why: it matches the one "Editing:" line and the one greyed Undo, and needs no new
     words. For the build: `edit_box` answers the open dialog again; EDFRAME raises it. Effort: none extra.
   - b) One dialog per box, several at once, each with its own OK. For the build: a list of open dialogs, a status
     line that names several, Undo greyed while any is open. Effort: no timing data yet; rough guess 15-20 min more.

**5. How do you set a Merge Axis's or a Dual Axis Deadzone's First axis and Second axis, now that Use This Axis
goes?** (blocks FORMS-B, FORMS-QML; the four `set.axis` ids)

   16 S16, S130 and 05 S120 say these forms "keep only First axis and Second axis: no '+', no pick list, no **Use
   This Axis**". Today that button is the only way to set an axis: `MergeAxisAction.qml:39-42` declares
   `editor.mergeAxis.set.axis.first` ("Use This Axis (first axis)"), which takes the axis whose actions were open on
   the page; `DualAxisDeadzoneAction.qml:38-41` does the same. The contract keeps those four ids. The Run reads the
   two axes from the box's settings, so they must be set somewhere, and in the Binding Flow Editor there is no "axis
   whose actions are open".

   - a) Each row gets the press-to-pick listener the forms already use (`qml/InputListener.qml`: click **Record
     Inputs**, move the axis you want), as the Condition's Joystick test, Macro and Map to Keyboard do. The four ids
     stay, as the control API's way to set an axis (arguments `device` and `axis`). Why: S16 and S130 hold as written,
     and it reuses a picker you know. For the build: FORMS-B adds a setter to the two models; FORMS-QML puts the
     listener in the four rows; no spec change. Effort: no timing data yet; rough guess 2-5 min more.
   - b) Each row gets a drop-down of every axis of the connected devices ("<device> · <axis>"). A drop-down is a
     value control (13 S127), so the four ids go from the contract and `action_ids.txt`. Effort: rough guess 5-10 min
     more.
   - c) Keep a **Use This Axis** button that takes the control shown in the Binding Flow Editor; the lead rewrites
     16 S16, S130 and 05 S120. For the build: the smallest change in the forms, plus a way for a form to read the
     editor's shown control; the axis then depends on what the editor shows, not on the box. Effort: rough guess
     5 min more.

**6. May `flowEditor.binding.add` also connect, so a new binding is one Undo step?** (blocks EDBACK, EDFRAME,
EDCANVAS)

   16 S63 (question 9 a): picking a control with no binding draws its box with an empty out point; "dragging from that
   point, or Insert after it, should make the binding as one Undo step". 13 S172 declares `flowEditor.binding.add
   {device, control, mode}`, which makes the binding only, so the drag's connection or the inserted box would be a
   second step.

   - a) `flowEditor.binding.add {device, control, mode, to?, kind?}`: with `to` it also connects the new binding to
     that box (the drag), with `kind` it also inserts a box of that kind after it (Insert), each as one Undo step; with
     neither it makes the binding alone. The lead adds the two arguments to 13 S172. Why: it keeps S63's "one Undo
     step". For the build: EDBACK's `add_binding(device, control, mode, to, kind)`. Effort: rough guess 2-5 min more.
   - b) Keep 13 S172's three arguments: the drag and Insert make two Undo steps. Effort: none.

**7. Should Run still ask first when a box's settings dialog has changes not applied?** (blocks SHELL; EDFRAME with b))

   Today Run asks "Save or discard the open action first?" when an action pane has changes (06 Q6, your decision; G12,
   `qml/MainDialogs.qml:90-103`, `qml/MainRun.qml:33`). The pane goes in stage 1; a box's settings dialog in the Binding
   Flow Editor takes its place, is not modal (16 S84) and, while the profile runs, keeps its changes with **OK**
   greyed until the profile stops (16 S92). The spec does not say whether Run asks about it.

   - a) Run just runs. An open dialog keeps its changes, and its OK works again once the profile stops; 06 Q6's
     question goes and G12 is reworded. Why: nothing can be lost, and the question protected a pane that no longer
     exists. For the build: SHELL deletes the two gates. Effort: none extra.
   - b) Run asks "Save or discard the open settings first?" (Save is the dialog's OK as one Undo step, Discard its
     Cancel). For the build: SHELL keeps the gate on a new main-window fact; EDFRAME lets the main window press the
     dialog's OK or Cancel. Effort: no timing data yet; rough guess 20-30 min across two groups.

**8. When you undo a layout change on Device Bindings after switching to another device, what happens?** (blocks
ROWS-RUST)

   The one Undo list keeps its steps when you switch the device (05 S37). A layout step there (a group, the order,
   your name for a control) belongs to one device: its saved copy names that device
   (`ui/binding_pages/hardware_layout.rs:292-300`), and today's code ignores a copy of another device (`:305-307`), so
   Undo would do nothing visible and still move the step to Redo. The spec does not say.

   - a) Undo puts that device's layout back in its own saved layout, whichever device is shown; the list redraws only
     when it is the shown device; the step keeps its name. Why: Undo does what its name says without moving your view,
     and the page already saves each device's layout on its own. Effort: no timing data yet; rough guess 5-10 min.
   - b) Undo first switches the page to that device, then puts it back, so you see what changed. Effort: rough guess
     10-15 min.
   - c) Such a step can't be undone once another device is shown: Undo says "That change couldn't be put back." and
     drops it. Effort: rough guess 2-5 min, but steps are lost.

**9. What happens to Appearance's "action rows" settings when the action rows go?** (blocks ROWS-QML's Appearance
part)

   16 S124 removes the action rows under each control. 05 S125a gives the Appearance panel "row alignment and width %
   for input rows and for action rows", and the panel has **Show action rows**, the action row height and the action
   rows' colours and fonts (`qml/ListAppearancePanel.qml:142-189, 327, 565`). The same settings also size and show the
   rows that stay under an input: OSC feedback rows, Logical Device writer rows and the Xbox Output View's rows
   (`qml/ControlTree.qml:459-463, 669`). A few (the target font and colour, `:1034-1035`) styled only action rows.

   - a) Keep the settings that still act, renamed for the rows that remain ("Show rows under an input", "Row under an
     input" height, and so on), remove the ones that styled only action rows, and reword 05 S125a. Why: nothing you can
     set stops working, the words match the screen, and no dead setting stays. Effort: no timing data yet; rough guess
     10-15 min (`ListAppearancePanel.qml` is 1,421 lines and must not grow).
   - b) Remove every action-row setting; the rows under an input take the input rows' look (the Xbox Output View keeps
     its own). Effort: rough guess 10-15 min.
   - c) Keep them as they are, with today's words. Effort: none, but the words name rows that no longer exist and the
     action-only settings become dead code.

**10. Should the control API's `bindings.list` give `input.custom_name` and `inherited_from` in stage 1?** (blocks
API's `bindings.list` part)

   The control API (application programming interface) page, 13 S71 (stage 1), lists each row as {id, device,
   device_name, mode, input {type, id, name, custom_name}, actions, inherited_from?}. Today's code gives neither
   (`app/shell/data_calls/bindings_read.rs`), and the spec gives no rule for when `inherited_from` appears.

   - a) Build both: `custom_name` is the name you gave the control on its page ("" when none); when `mode` is given,
     the list also holds the bindings that mode runs from a parent mode (a control with no binding of its own there,
     the editor's Mode gate rule, 16 S73), each with `inherited_from: <parent mode>`; without `mode`, every binding is
     listed once in its own mode. Why: S71 is a stage 1 statement, and the API then agrees with the editor's chart.
     Effort: no timing data yet; rough guess 15-20 min with a test each.
   - b) Leave both out of stage 1 and record a gap on page 13 (S71 reworded to say they come later). Effort: none now.

   (`custom_name` is already a stage 1 statement of 13 S71, so building it follows the spec whatever the answer; only
   the rule for when `inherited_from` appears was open. `input.name`, which S71 also lists, is built in any case, 2.5.)

**11. Does the editor's Setup tree list the keyboard, and does pressing a key find it?** (blocks EDBACK's
`setup_json`, EDCANVAS's `flow_find.js`)

   16 S62 lists "every device with its controls, the Logical Device, the modes and the outputs", and **Not bound**
   lists the controls with no binding; 16 S105: "pressing a control on a device should find it". The Device Mapping
   Editor finds joystick controls only (`qml/rig_find.js:30-42`). A keyboard has over a hundred keys, and keys pressed
   in the editor are its own shortcuts (Delete, Ctrl+A).

   - a) The tree lists a **Keyboard** entry with the keys that have bindings (Not bound lists no keys); pressing finds
     joystick buttons, axes and hats only, not keys or the Logical Device. Why: the tree stays short, and a key typed
     in the editor never both finds and edits. Effort: none extra.
   - b) No keyboard in the tree; key bindings show with Show Everything only. Effort: none.
   - c) Every key in the tree, and pressing a key finds it when the editor does not use that key. Effort: no timing
     data yet; rough guess 10-15 min more.

**12. What does Insert › Action… do in stage 1?** (blocks EDFRAME's Insert menu)

   16 S60 gives the Insert menu **Action…** and says "the lists they open are the library part's (16 S154 and S156)";
   13 S174 names `flowEditor.box.add {kind, x?, y?, after?}` as "Insert › Action…; `kind` an action tag". In stage 1
   there is no Library window; the docked panel shows Plain actions (S157), and Enter on a panel row inserts it,
   connected to the shown control (S189).

   - a) **Action…** is a submenu of the kinds that fit, in the Add Action Menu's order (the first three, then Map to,
     Axis and Hat, Logic and Timing, Other); a row runs `flowEditor.box.add {kind}`, connected after the shown
     control's first binding when one control is shown, else placed in the current mode's lane. Why: it is the id
     13 S174 gives it, and it works with the panel folded. Effort: none extra.
   - b) **Action…** unfolds the Action Library panel and puts the cursor in its Find box; Enter on a row inserts it.
     Effort: none extra.

**13. May the editor have Help › Keyboard Shortcuts… with its own id?** (blocks EDFRAME's Help menu)

   16 S58 says each row's key "should be shown beside it and in the Keyboard Shortcuts window (07 S133, S100)". The
   Device Mapping Editor opens that window from Help › Keyboard Shortcuts… (Ctrl+K, `deviceMap.shortcuts.open`,
   `qml/DeviceMapMenuBar.qml:534`). 16 S60 gives the editor's Help menu only **Help** (F1), and 13 S169 has no id for
   the window.

   - a) Add **Keyboard Shortcuts…** (Ctrl+K) under Help, id `flowEditor.shortcuts.open`; the lead adds it to 16 S60
     and 13 S169. Why: S58's window can then be opened, as in the Device Mapping Editor. Effort: one menu row and one
     id, about 1 min.
   - b) No Keyboard Shortcuts window in the editor; the keys show only beside the menu rows (S58's second half is
     then not met). Effort: none.

**14. Which mode does a new "current mode is …" test start on?** (blocks one line in EDFRAME; a spec rewording)

   16 S45 and 05 S195 say a new mode test starts "with the mode shown in the Flow Editor's status bar" (16 S66: "Mode
   Default"). 16 S128 and 05 S189 say the settings dialog is titled with its own mode ("Tempo · T.16000M · Button 3 ·
   Mode Default") and stays on it when the bar's mode changes. The two can differ: a box drawn in lane Combat, opened
   while the bar shows Default. A binding in Combat runs when the current mode is Combat or a mode that inherits it
   (16 S42), so a new test "current mode is Default" in that box is never true.

   - a) The dialog's own mode (the one in its title). The lead rewords 16 S45 and 05 S195 to "with the mode of the
     box's settings dialog already chosen". Why: the new test names a mode the box runs in, and it stays put when the
     bar changes, as the dialog does. For the build: EDFRAME passes `edit_box`'s `mode` as the form's `shownMode`.
     Effort: none extra.
   - b) The mode the status bar shows when the test is added (S45 as written). For the build: EDFRAME binds
     `shownMode` to the editor's status mode. Effort: none extra.

**15. How tall is a lane drawn before it scrolls on its own?** (blocks one rule in EDCANVAS)

   16 S104 says a lane with more bindings than are drawn shows "Mode Default · 12 of 74 bindings shown (the lane
   scrolls)", and picture 07 draws the Default lane 12 bindings tall with the Combat lane right below it. The spec
   does not say when a lane stops growing. LAYOUT lays every lane out at its full height (`core/flow_layout.rs:100-115`),
   and the canvas draws each lane as its own scrolling area over that layout.

   - a) A lane is drawn at most as tall as the chart's visible height, less the next lane's title row; a taller lane
     scrolls inside itself, and its title says how many bindings are in view. Why: every lane's title stays in reach
     with a plain scroll, whatever the window size. Effort: none extra.
   - b) A fixed number of bindings per lane (12, as in picture 07). Effort: none extra.
   - c) Lanes never scroll on their own; the whole chart scrolls and the title counts the bindings in view (S104's
     "the lane scrolls" read as the chart scrolling). Effort: slightly less.

**16. When the control API names a box's place on the chart, is it the place `bindings.get` shows, or a point on the
drawn chart?** (blocks EDBACK's `move_box` units and `origin`, EDCANVAS's numbers for a box move, and the E2E resume's
`box.move` check)

   The chart draws every mode's lane and every binding's band stacked in one set of chart units, the numbers the
   rulers show (`core/flow_layout.rs:100-131`). A box's saved place, the one stored in the profile file, counts from
   the top of its own band (the rows of one binding inside a lane), so the same box has a different drawn place when
   the band above it grows, or when the editor shows one control instead of everything; the real
   `Laid::saved_place` (`flow_layout.rs:131`) turns one into the other. The spec says: "the chart's places are the
   saved places, never screen points" (13 S125); `flowEditor.box.move {box, x, y}` takes "the place as data, in the
   chart's units" (13 S171); `flowEditor.select.area {x, y, width, height}` uses "the chart's own units, the same
   numbers the boxes' places use" (13 S170). An area or a drop onto the chart has no box yet, so it can only be a
   point on the drawn chart; an area that crosses two bands cannot be written in saved places at all. The first
   version of this file (rule R4) made `box.move` and `select.area` take drawn points while `bindings.get` gives the
   saved place, which reads against S125 and S170, so it is asked here. The finished end-to-end test moves a box to
   300, 140 and expects `bindings.get` to show 300, 140 (`bf/e2e:test/behaviour/test_binding_flow.py:297-300`).

   - a) A box's place is the saved place everywhere a box is named: `bindings.get` shows it and `flowEditor.box.move`
     takes it. A point that has no box yet (`select.area`, `flowEditor.box.add {x, y}`, a drop) is a point on the
     drawn chart, because only that point says which lane and band it falls in. The lead rewords 13 S125 and S170 to
     say which ids take which. Why: a saved place does not change with what the editor shows, so an automation script
     can put back a place it read, the end-to-end test stays as written, and S171 holds. For the build: each box in
     `chart_json` carries `origin`, the drawn point its saved place counts from, and the canvas sends
     `drawn - origin` (R4; no layout rule in QML). Effort: no timing data yet; rough guess 5 min more inside EDBACK's
     and EDCANVAS's work.
   - b) Drawn points everywhere: `bindings.get` gives each box's drawn place on a chart laid out with everything
     shown, plus whether it is saved, and `box.move` and `select.area` take drawn points. The lead rewords 13 S125
     and S171. Against: a drawn place depends on what the editor shows, so a number read from `bindings.get` can
     differ from the open editor's chart; the end-to-end test's check changes. Effort: rough guess 5-10 min more in
     API (it lays the chart out for every read).
   - c) Keep the first version's split: `box.move` and `select.area` take drawn points, `bindings.get` gives saved
     places, and the lead rewords S125, S170 and S171. Against: one API then names two kinds of number "place", and a
     place read cannot be put back as it is. Effort: none.

## 8. Items held until the user answers

With the answers so far (section 7), questions 1-15 hold nothing back: the "Waits" column now names what would be
redone if the user overrules a taken answer in the morning. Only question 16 still holds work.

| Question | Waits | Can be written meanwhile |
|---|---|---|
| 1 control box edits | CONTROLBOX's model setters and the Undo step; EDBACK's `box_ok(0)` / `box_cancel(0)` and `control_box_has_edits()`; API's second half of `settings_have_edits`; EDFRAME's leave check for the control box | everything else of the four groups, including the control box dialog's QML, `new_binding`, the Treat as question and the box dialogs |
| 2 Sensitivity card Save | PAGEBACK's `sensitivity/write.rs` steps and ROWS-RUST's relay removal (D8) | the rest of both groups (D2, D3, D5, the row calls) |
| 3 recorded goldens | the replay tests of FORMS-A (`simple.json`, `rest_a.json`, `rest_curve.json`, `macro.json`, `base_golden.json`, `simple_golden.json`), FORMS-B (`condition.json`, `axis_pair_golden.json`, `condition_golden.json`) and ROWS-RUST (the five page goldens); with the wave 3 list's U1 a), also PAGEBACK's `ui/backends/layout_profile/testdata/expected.json` (the pane calls) and `ui/backends/sensitivity/testdata/expected.json` (D8's `applyEdit` lines) and CONTROLBOX's `test/golden_files/profile_qml_expected.json` (`roots`, `drafts`, `signal:rootActionChanged`) | all program code and every new hand test |
| 4 one dialog at a time | EDBACK's `edit_box` while a dialog is open; EDFRAME's raise-or-open | the dialog itself, OK and Cancel, its rows |
| 5 Merge Axis axes | FORMS-B's axis setter, FORMS-QML's two axis rows in each form, the `set.axis` ids, FORMS-QML's Merge Axis case in `test_forms_in_flow_editor.py` | the rest of both forms (the lists, "+", rename and pick list removed) |
| 6 `binding.add` arguments | EDBACK's `add_binding` arguments; EDFRAME's run; EDCANVAS's drag from a pending control box and its Insert | everything else; write `add_binding(device, control, mode)` first |
| 7 Run's question | nothing: answered a) by the user (SHELL deletes the two gates) | all of SHELL |
| 8 Undo after a device switch | ROWS-RUST's restore of another device's memento (`hardware_layout.rs:305-307`) | the rest of ROWS-RUST |
| 9 Appearance | ROWS-QML's `ListAppearancePanel.qml`, `PageAppearance.qml`, `XboxPadCard.qml` lines | ControlTree, the pages, the menus |
| 10 `bindings.list` fields | API's `custom_name` and `inherited_from` | every other API change, including `actions` as names |
| 11 the keyboard in the Setup tree | EDBACK's Keyboard entry in `setup_json`; whether `flow_find.js` reads keys | joystick devices, the Logical Device rows, modes, outputs, press to find for joysticks |
| 12 Insert › Action… | EDFRAME's Insert menu row | the other menus |
| 13 Keyboard Shortcuts… | EDFRAME's Help row, the id, `FlowShortcuts.qml`, the `memoryName` property of `ShortcutsWindow.qml` and its test; EDBACK's `shortcuts` panel and `"flow-shortcuts"` in `RESET_KEEPS` (with b) none of them is written: no dead code) | EDCANVAS's key and mouse list for the report (used only with a)) |
| 14 the new mode test's mode | EDFRAME's one `shownMode` binding; FORMS-QML's mode-test case in `test_forms_in_flow_editor.py` | FORMS-QML's `shownMode` property and FORMS-B's L12 (both the same either way) |
| 15 lane height | EDCANVAS's one rule in `flow_cull.js` | the rest of the canvas, `lane_title` |
| 16 box places on the API | EDBACK's `move_box` units and `chart_json`'s `origin`; EDCANVAS's numbers for a box move; the E2E resume's `box.move` check; with b) API's `bindings.get` layout | everything else, including `select.area`, drops and `box.add {x, y}` (drawn points with every option) and the selection rule of `move_box` |

## 9. Review items not taken

From ADD-CHECK (`CHECK.md`) and ADD-COMPLETE (`COMPLETE.md`), each with the reason. Everything else in both reviews is
applied at its place above.

1. **COMPLETE item 19** (USER 7 built as b) overnight; add `settings_have_edits`, `settingsHaveEdits()`,
   `pressOk()` / `pressCancel()`). The record says 7 a), answered by the user at 21:30 ("Run just runs"), so none of
   those names is written and SHELL deletes the two Run gates (2.10).
2. **COMPLETE USER question 17** (what a Map to Mouse box nothing reaches shows). Not a new question: it is question 7
   of `claude/plans/2026-12-23-binding-flow-stage1-questions.md` (the wave 3 list's U3), answered a) by the user at
   21:15. L6 (2.7), Map to Mouse (2.9) and the dialog's activation rows (2.2) now follow that answer.
3. **CHECK S4's model-side draft for the control box's held edits.** The control box edits a start's Treat as,
   virtual button and Note, not a box's settings, and box drafts are keyed by box (`draft_box` answers a box id), so
   it would be a new kind of draft in core, after CONTROLBOX's model was written on the box with the edits held in
   the model (ea3add66a). Callers still read one fact through one helper (`settings_have_edits`, 2.5), and the
   review's fallback is taken: the flag is a lock-free `AtomicBool` (2.1).
4. **CHECK S5's "each editor resets only its own ids, and `RESET_KEEPS` goes".** The frozen golden
   `ui/device_map/testdata/options_golden.json:1026` pins that the Device Mapping Editor's reset also removes ids no
   editor declares (`""`, `"other"`), so that reset must stay "everything but the keeps". The editor's ids are
   declared once instead (`FLOW_PANELS`), and both resets read that one list (2.1).
5. **CHECK B5's `_apiRunCommand` answering JSON text, and its `c.run(args || {})`.** `_apiRunCommand` answers the
   `{error, code}` object, because `JsResult` already carries a variant (`command_list` reads `value.variant`,
   `ui/main_window/backend/commands.rs:28-29`), so no text round trip is needed; `c.run(args)` passes `undefined` when
   there are none, as the menus do today, and the rows already read `a && a.device`.
6. **COMPLETE item 3's `Commands.trigger(id, "api", args)`.** The kind stays `undefined`, as today's
   `_apiRunCommand` passes none; an `"api"` kind would be a new word in Trace's User actions row (01 S227).
7. **COMPLETE item 18's process-wide `set_control_box_has_edits(on: bool)`.** W2-SYNC moved this to EDBACK's
   per-editor `Arc` (CONTROLBOX's process-wide `held_has_edits()` goes), so the flag lives with the open editor (2.1).
8. **COMPLETE item 12's "CONVWIN finds the Library file and reports it first".** The file is named now (2.15,
   CHECK S11): Restore shares Copy's `plan_copy` / `copy` path.
9. **CHECK S10** (no line in `claude/plans/README.md`). The line is already there (`README.md:134`).
10. **COMPLETE item 27's 3 a) and 11 a) disagreements.** The overnight record was corrected since (its 3 a) and 11 a)
    now match the option texts); only 13 a) still differs (section 7).
11. **CHECK B1's recommended option** (drawn places everywhere). Question 16 recommends COMPLETE's saved place for a
    box instead and keeps CHECK's as b), because a drawn place depends on what the editor shows (Show Everything or
    one control, the bands above), so a number the API reads would not match the open editor's chart.
12. **CHECK N6's first option** (record two windows with one key as a known gap). Taken instead: the editor's
    shortcuts window gets its own key and title (2.2), so there is no gap to record.
