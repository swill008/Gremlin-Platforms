# Action editors: typed calls instead of the string-named layer (plan, 2026-12-21)

User, 2026-12-21: "write the plan for it now and start the fix now. this is the time for
this. not when its lost later." Source: the port clean-up sweep
(`claude/audits/2026-12-21-port-cleanup/SWEEP-RUST.md`, section A, "Larger, keep for now
but plan"). Agent EDITORCALLS, branch `cu-editorcalls`. No behaviour change: every QML
property, invokable and signal keeps its name and arguments; no QML file changes.

## 1. What the layer is today

The action editors' Qt models (`native/crates/ui/src/action_editor_models.rs` and its
`include!` parts) reach their action's data through one string-named entry point, built in
the hybrid so the same models could talk to Python's `gremlin/ui/rust_action_editors.py`
or to Rust:

- `action_editor_host::EditorBackend::call(handle, "name", Vec<Value>) -> Result<Value, PyError>`,
  a process-wide `BACKEND: Mutex<Option<Arc<dyn EditorBackend>>>`, and the helpers
  `host::call` / `host::try_call` (log `<what> raised: <Class>: <text>` and read as `Null`).
- `PyError { class, text }`: Python exception class names (`KeyError`, `AttributeError`,
  `TypeError`, `GremlinError`, `XboxError`, ...) in a Rust error.
- Model-side bridge helpers in `action_editor_models/simple_support.rs`: `py_val`,
  `py_setter`, `py_variant`, `py_setter_then`, `py_object`, `set_logical_identifier`; and
  per-editor `ask` helpers (`condition_model.rs`, `macro_editor.rs`, `group_b.rs`).
- Backend side (`action_editor_backend.rs`): `RustEditorBackend` is now the ONLY
  implementation. It dispatches by name: a per-tag `TagCalls::call(cx, name, args)`
  (Python's `register_tag`), then the shared `base_call` (Python `_BASE_CALLS`), then
  `notice_call`. Detached Response Curve editors (Sensitivity window) answer by name in
  `detached.rs`.
- The rules' own backend lines: `action_editors::Effect::Backend(&'static str, String)`
  (`"binding.sync_data"`, `"library.release"`, `"library.adopt"`, ...), replayed by
  `host::replay` through `Sink::backend_effect`, which calls the backend by that name.
- Condition's program facts: `ConditionEnv::ask(name, args)` (app
  `editor_worlds/condition_world.rs`), a second string layer under the first.

Every name, by group (count of call sites in the models; "steps" = recorded Python steps
in the backend's golden transcripts `action_editor_backend/testdata/*.json`):

| Group | Editors (model; QML under `action_plugins/`) | Backend names | Model files | Backend files | Steps |
|---|---|---|---|---|---|
| G1 table extras | Hat Buttons (`hat_buttons/HatButtonsAction.qml`), Map to Mouse (`map_to_mouse/...`), Play Sound (`play_sound/...`) | `actionsDroppedBy`, `setButtonCount`, `buttonNames`, `keep_sound` | `simple_editors.rs` | `action_editor_backend.rs` (HatButtonsCalls, MapToMouseCalls), `play_sound.rs` | 6 |
| G2 Map to Xbox | `map_to_xbox/MapToXboxAction.qml` | `xboxTarget`, `xboxTargetKind`, `targetChoices`, `setXboxTarget`, `padChoices`, `cantSendText`, `padLabel` | `simple_editors.rs` | `map_to_xbox.rs` | 56 |
| G3 Map to Logical Device | `map_to_logical_device/...` + the control picker | `logicalInputIdentifier`, `identifierFields`, `setIdentifier`, `controlPicker`, `pickerState` | `simple_editors.rs`, `simple_support.rs`, `control_picker_model.rs` | `map_to_logical_device.rs` | 24 |
| G4 Map to Keyboard | `map_to_keyboard/...` | `kb_keys`, `kb_resolve`, `kb_write` | `group_b.rs` | `map_to_keyboard.rs` | 16 |
| G5 Send OSC | `send_osc/...` | `osc_state`, `osc_targets`, `osc_cant_send`, `osc_write` | `group_b.rs` | `send_osc.rs` | 28 |
| G6 Reference | `reference/...` | `ref_state`, `ref_pick`, `ref_listing`, `ref_exists`, `ref_prepare_duplicate` + rule lines `library.get_action/adopt/duplicate`, `binding.append_action/remove_action` | `reference_model.rs` | `reference.rs` | 37 |
| G7 Axis pairs | Merge Axis, Dual Axis Deadzone | `ap_state`, `ap_view_write`, `ap_view_address`, `ap_axis_of`, `ap_axis_write`, `ap_switch_facts`, `ap_new_instance`, `ap_pick_list`, `ap_operation_list`, `init` + rule lines `library.used_elsewhere`, `binding.rootActionChanged` | `group_b.rs` | `axis_pair.rs`, `merge_axis.rs` | 50 |
| G8 Response Curve | `response_curve/...`, Sensitivity window's detached editors | `rc_state`, `rc_write`, `rc_connect_feed`, `dispose`; detached: all base names | `response_curve.rs` | `response_curve.rs`, `detached.rs` | 27 + 123 |
| G9 Condition | `condition/ConditionAction.qml` and its 9 sub-models | 18 `cond_*` names + `qml_path`, `program`; `ConditionEnv::ask` (16 names) | `condition_model.rs` | `condition.rs`, app `condition_world.rs` | 182 |
| G10 Macro | `macro/MacroAction.qml`, step list, step models | `macro_init/config/read/write/steps/insert/remove/move/world/clock/orphaned`, `step_read`, `step_write` | `macro_editor.rs` | `macro_tag.rs` | 372 |
| G11 Base (every editor) | the `action_base!` members of all 28 models | `base_state`, `base_get(<13 properties>)`, `shared_with`, `compatible_inputs`, `set_label`, `set_activation`, `library_create`, `can_move`, `get_actions`, `simple_state`, `simple_write`, notices `actions_changed`, `note_edit`, `trace`, `trace_on`, `item_changed`, `program`, `later` | `qt_support.rs`, `simple_support.rs`, `action_editor_host.rs` | `action_editor_backend.rs`, `fields.rs` | ~1,100 |
| G12 Rule lines | rules in `action_editors/*.rs` | `Effect::Backend(name, arg)`: 11 names | `action_editors.rs`, `base.rs`, `simple.rs`, `reference.rs`, `axis_pair.rs`, `macro.rs` | `action_editor_backend.rs` | in the above |
| G13 Delete | — | `EditorBackend`, `BACKEND`, `host::install/call/try_call`, `TagCalls::call`, `PyError` | `action_editor_host.rs` (+ tests) | `action_editor_backend.rs`; users of `PyError` in `backends/sensitivity*`, `sensitivity_world/*`, `sensitivity_backend.rs`, app `editor_worlds/*` | — |

`action_editors.cpp` is not part of the layer: its `gremlin_ui_editor_invoke` calls a Qt
object's slot by its Qt name (the worlds' Qt objects), which is Qt's own meta-object call.

## 2. Target design

- **Typed backend methods.** Each group's calls become methods the compiler checks, on
  the family's calls object (`MapToXboxCalls::target(&self, cx) -> Result<&'static str, _>`)
  or on `RustEditorBackend` for the shared ones (`base_state(handle) -> BaseState`,
  `set_label(handle, &str)`, ...). Arguments and answers are Rust types (`&str`, `i64`,
  small structs), not `Value` lists.
- **Reaching a family.** `RustEditorBackend` keeps each family's calls object in a typed
  slot (`xbox: Mutex<Option<Arc<MapToXboxCalls>>>`, set by the family's `register`), not
  in the tag map. The tag map stays only for the typed hooks a family still needs while
  the editor is open (`opened`, `closed`, `behavior`, `detached`, Merge Axis's own
  `simple_state`/`simple_write`) and goes when `TagCalls` is reduced to those hooks.
- **One way in for the models.** `RustEditorBackend::on_editor(handle, |cx| ...)` finds
  the record and keeps today's two rules: no record is an error, a record whose binding is
  gone answers nothing without a log line (`outlived_binding`). The model helper
  `editor_call(handle, what, |backend| ...)` logs a failure as today
  (`<what> raised: <error>`) and reads as nothing.
- **Error type.** During the groups the typed methods keep returning `PyError` (so each
  group is small and the golden transcripts still compare the same texts). Group G13
  replaces it with one Rust error `EditorError { text }` with no Python class name, and
  the log line becomes `<what> raised: <text>`; the Python class names in these log lines
  are internal (nothing in a window shows them; Play Sound's message uses the text only).
  Which tests pin the old log texts is listed before G13 starts (risk 3).
- **QML unchanged.** Every `#[qproperty]`, `#[qinvokable]` and signal keeps its name and
  arguments; only the bodies of the Rust methods behind them change.
- **Rule lines typed (G12).** `Effect::Backend(&'static str, String)` becomes
  `Effect::Backend(BackendLine)`, an enum (`SyncData`, `Release(Vec<String>)`,
  `GetAction(String)`, `Adopt`, ...), whose text form for the rules' golden tests stays
  `backend:<name>:<arg>` so those tests don't change.
- **Condition's facts (G9).** `ConditionEnv::ask(name, args)` becomes typed methods
  (`logical_controls()`, `key_name(..)`, ...), implemented in the app's condition world.

## 3. Order (smallest first, one commit per group)

G1, G2, G3, G4, G5, G6, G7, G8, G9, G10, G11, G12, G13. Each group's end state is final:
its names are gone from the backend's `call` dispatch and from the models; if a group
can't be finished it stays wholly on the old path (no half-moved group, no adapter).
G11 touches every model through `action_base!`, so it comes after the families; G13 needs
every other group done.

## 4. How each step is tested

- **The golden transcripts stay.** `testdata/*.json` (about 2,000 steps recorded from
  Python's backend) are the backend's main tests and are keyed by the recorded call name.
  The test replay (`action_editor_backend/tests.rs::replay_with`) gets a test-only table
  `golden_call(backend, handle, name, args)` that maps each recorded name to the typed
  method and turns its answer back into the recorded JSON shape. Until G13 a name not in
  the table still goes to the old `call`; after G13 the table is complete and the
  fallback is gone. The table is permanent test code (it reads the Python recordings), not
  a bridge in the program. Alternative (not recommended, no timing data; rough guess two
  to three times the effort): rewrite the transcripts as typed Rust tests.
- Per group: the existing backend unit tests that call names directly
  (`tests.rs`, `rest_tests.rs`, `play_sound.rs`, `macro_tag/tests.rs`,
  `condition/tests.rs`, ...) move to the typed methods; Rust unit tests for each new
  typed method's answer shape where the transcript doesn't cover it.
- Model side: the editor models have no Rust unit tests of their own beyond
  `unknown_tests.rs` and `control_picker_model/tests.rs` (both install a fake
  `EditorBackend`; they move to a real `RustEditorBackend` over `FakePort` in G11/G13).
- At the end: the lead's batch build (cargo build, clippy `-D warnings`, cargo test) and
  the `test/parity_ui` editor tests in the final full run.
- No cargo in this agent (RULES.md): every group is checked by reading (uses, visibility,
  nothing left unused).

## 5. What is deleted at the end (G13)

`EditorBackend` and the global `BACKEND` (`action_editor_host::install/backend/call/try_call`),
`TagCalls::call` (the trait keeps typed hooks only, or goes if none are left), the
`base_call`/`notice_call`/`detached_call` name matches, `NOTICE_CALLS`, `arg_str`/`arg_i64`,
`py_error`/`gremlin_py_error`/`key_error` (replaced by the error's own constructors),
`PyError`, the model helpers `py_val`, `py_setter`, `py_variant`, `py_setter_then`,
`py_object`, the `ask` helpers, and every Python class string these used. The doc
comments that describe "the Python side" are reworded.

## 6. Risks

1. **No compiler in this agent.** Each group is written and checked by reading; the
   lead's batch build may return fixes. Mitigation: small groups, one commit each, so a
   compile error points at one group.
2. **Ordering of effects and logs.** Today a failed call logs `<what> raised: ...` and the
   model goes on with `Null`; the typed path must log the same line at the same point and
   go on with the same default. Each group keeps the `what` text.
3. **Log texts pinned by tests.** Some tests (Rust and `test/parity_ui`) may match
   `raised: KeyError:` or similar; G13 lists and updates them in the same commit.
4. **Detached editors.** The Sensitivity window's Response Curve editors answer the base
   calls from private data (`detached.rs`); G8/G11 must keep both paths.
5. **Re-entrancy.** No backend lock may be held across a call into the port or the world
   (an editor redraw re-enters `open_editor`); the typed methods keep the same lock order.
6. **Size.** About 10,000 lines of backend and model code; the later groups (G9-G11) are
   large. They are separate commits and can be separate agents once G1-G2 set the pattern.

## 7. Effort per group

No timing data for this kind of work (a typed-call refactor written without a compiler);
rough guesses for one agent, before the lead's build and fixes:

| Group | Rough guess |
|---|---|
| G1 table extras | 15-25 min |
| G2 Map to Xbox | 20-30 min |
| G3 Map to Logical Device | 30-45 min |
| G4 Map to Keyboard | 20-30 min |
| G5 Send OSC | 20-30 min |
| G6 Reference | 30-45 min |
| G7 Axis pairs | 45-60 min |
| G8 Response Curve + detached | 45-60 min |
| G9 Condition (+ ConditionEnv) | 1.5-2.5 h |
| G10 Macro | 1.5-2.5 h |
| G11 Base calls | 1.5-2.5 h |
| G12 Rule lines | 30-45 min |
| G13 Delete + error type | 45-90 min |

Total: rough guess 10-16 agent-hours, plus one lead batch build per 3-5 groups.

## 8. Status

| Group | Status |
|---|---|
| G1 table extras | done (typed: `hat_actions_dropped_by`, `hat_set_button_count`, `mouse_button_names`, `play_sound::keep_sound`; `RustEditorBackend::on_editor`; golden replay through `tests::golden_call`) |
| G2 Map to Xbox | done (`MapToXboxCalls::target/target_kind/target_choices/set_target/pad_choices/cant_send_text/pad_label`, typed slot `RustEditorBackend::xbox()`; model helpers `py_val`, `py_variant`, `py_setter_then` deleted). One visible difference, on an editor being freed only: a string property read after its binding is gone (or after a logged error) shows "" where the string-named path showed "nan" (the null answer went through the table's float reading) |
| G3 Map to Logical Device | done (`MapToLogicalDeviceCalls::identifier/control_picker/picker/identifier_fields/set_identifier`, accessor `logical_device()`; the control picker reads `picker`; `py_object` gone; `editor_call`/`editor_try` moved to `action_editor_backend.rs`; the picker's off-screen QML test now runs over the real backend). Same "" for "nan" note as G2 does not apply (address reads answer 0 as before) |
| G4 Map to Keyboard, G5 Send OSC, G7 axis pairs | done (ED-GROUPB, cu-ed-groupb 02284bb1c, 392acb484, 589605256; merged). Edge: a non-integer recorded scan code after an unknown key logs TypeError where it logged KeyboardError |
| G6 Reference, G8 Response Curve | done (ED-REFCURVE, cu-ed-refcurve 7aeaa4d63, 91206bfdb; merged). Edges no normal use reaches: an infinite deadzone value stays infinite (was NaN); the base rule's `binding.remove_action` on a Reference editor removes the given index (Reference has no children, so QML never sends it); the typed curve and Reference methods don't check the record's tag |
| G9 Condition | done (ED-CONDITION, cu-ed-condition 58891bca2; merged). `ConditionEnv` typed; two golden error steps checked as "Python recorded an error; edits and XML unchanged"; its own finish folded into `host::finish` through `Sink::program` (G11) |
| G10 Macro | done (ED-MACRO, cu-ed-macro 57e71b418; merged). Step fields stay a JSON field map (the golden pins the validation texts) |
| G11 Base calls | done (`base_calls.rs`: base state and properties, label, activation, shared-with, compatible actions, library_create, can_move, get_actions, simple_state/simple_write, notices; host and models typed; `Sink::program`) |
| G12 Rule lines | done as typed dispatch: the base rules' lines are typed backend calls run by `host::base_line`, the axis pairs' by `AxisPairCalls::rule_line`, Reference's and Macro's by their sinks. The rules still name their lines (`Effect::Backend(&'static str, String)`); an enum for them is a possible follow-up (every rule file and its golden format; no timing data, rough guess 45-90 min) |
| G13 Delete | done for the string-named layer: `EditorBackend`, the global string backend, `host::call`/`try_call`, `base_call`, `notice_call`, `detached_call`, `TagCalls::call`. NOT done: `PyError` (class + text) stays the error type: it is shared with the Sensitivity window's own string-named layer (`SensitivityBackend::call`, outside this plan) and the app's Condition world, and dropping the class changes the `<what> raised: <Class>: <text>` log lines and every golden error comparison. Done 2026-12-21 (user, question 19 a): `PyError` replaced by `EditorError` (`native/crates/ui/src/editor_error.rs`), log lines and saved answers changed (program map 05 EDITOR-ERROR) |

## 9. Shared shape for parallel group agents (2026-12-21, lead's request)

Committed on `cu-editorcalls` before any group is handed out; group agents work from it:

- A family's typed calls object is kept by type: its `register` calls
  `backend.set_family(Arc::new(MyCalls { .. }))` and the family file adds its own accessor
  `impl RustEditorBackend { pub fn my(&self) -> Result<Arc<MyCalls>, PyError> { self.family() } }`
  (pattern: `map_to_xbox.rs`). Drop the family's `register_tag` when no string name and no
  hook (`opened`, `closed`, `behavior`, `detached`, `simple_state`/`simple_write`) is left.
- The models reach it with `editor_call(handle, "<what>", |cx| cx.backend.my()?.method(cx, ..))`
  (`action_editor_models/simple_support.rs`; logs `<what> raised: <error>` as before) or
  `editor_try` when the error text is needed.
- Golden steps: each family file has `#[cfg(test)] pub(crate) fn golden(backend, handle,
  name, args)`; the group agent fills it with its recorded names (pattern: the Xbox arms in
  `tests.rs::golden_call`). `tests.rs` is the lead's (EDITORCALLS) file.
- Error type stays `PyError` until G13.
