# Rust port, J3 PACK-SENS: the Sensitivity window's Rust backend (contract for pieces B to F)

Written 2026-12-12 by PACK-SENS (piece A). Status: the contract and its golden are in; B to F are not started.
Spec: none (no behaviour change; the Python original is `gremlin.ui.rust_install._SensitivityBackend`, lines
about 10381-11030, and its helpers `_SensButton`, `_SensRelay`, `_sens_adv`, `_sens_data`).

## What exists

- The model: `native/crates/ui/src/sensitivity_model.rs` (`SensitivityWindowModel`, `qt_base`) asks one object by name:
  `crate::sensitivity_backend::SensitivityBackend::call(handle, name, args: Vec<Value>) -> Result<Value, PyError>`
  (`install`, `backend`). `handle` is the model's number (`NEXT`); every window model has its own record.
- The detached Response Curve editor (step 1, commit bb56bfe26): `RustEditorBackend::open_detached(id, curve,
  deadzone) -> Handle`, `detached_data(handle) -> Option<(Curve, [f64; 4])>`, `detached_id`, `close_editor(handle)`;
  the Qt object of an editor is `action_editor_models::new_editor("response-curve", handle, parent_address)`.
- The page's pending edit: `RustHardwareBackend::set_pending_edit(Option<PendingEdit>)` (`backends/hardware_layout.rs`);
  `HardwareLayoutModel`'s `applyEdit(key, label)` runs it as one Undo step. The backend of a page is inside the model's
  driver: **piece C adds an accessor by the page model's address** (a thread-local map address -> driver, filled by
  `initialize`) so the backend can set it. Main thread only.
- Core owners to reuse: `core::binding_summary::recognise` (`_ours`), `ProfileModel` (`input`, `get_or_create_input`,
  `add_binding`, `remove_binding`, `create_action`, `edit_action`, `insert_action`, `release`), the table-driven editor
  fields `action_editor_backend::fields` (Axis Sensitivity: `shape`, `gentle_end`, `curvature`, `output_range`),
  `action_editor_backend::response_curve` (`read_data`, `write_data`, `curve_state`, `fill`: the Response Curve action's
  XML), `core::binding_summary` for button tests (`Tested`).

## The golden (piece A)

`test/golden_files/make_sensitivity_backend_expected.py` -> `native/crates/ui/src/backends/sensitivity/testdata/expected.json`
(about 109 KB; one scenario "axis", 59 steps). It drives today's `_SensitivityBackend.call(1, name, *args)` over a real
profile (`empty.xml` plus four actions on axis 1: Description, Axis Delta, Dual Axis Deadzone, Split Axis) and a fake page.
Top level: `guid` (the stick), `mode` ("Default"), `stick` ("Test Stick"), `items` (the page's `orderedItems`: axes 1-3
"X/Y/Z Axis" and "Button 1"), `scenarios[].steps[]`.

Per step: `name`, `args`, `answer` or `error` ("<Class>: <str>"), `layout`, `log`, and for writes `xml`.
- `layout`: what the backend asked the page, in order, as `name(json args)`: `itemInfo(["parent:axis:1"])`,
  `deviceUuid([])`, `layoutState([])`, `orderedItems([])`, `canDelete([key])`, `paneDirty([])`, `endPane([])`,
  `applyEdit` (not listed: the fake runs the pending edit inside it), and the detached editor's
  `editor.setCurveColor(<colour>)`, `editor.setShowUnchanged(True)`, `editor.dispose(<handle>)`, `relay.edited(<slot>)`.
  The page answers: `itemInfo` -> the item's JSON (`kind` "axis"/"button", `id`, `choiceLabel`) or "" for none;
  `deviceUuid` -> the guid text; `layoutState` -> `{"mode": ...}` text; `orderedItems` -> JSON list; `canDelete`,
  `paneDirty` -> bool.
- `log`: Python's "system" log lines the backend wrote. Compare only lines that start `INFO: Sensitivity:` (the
  "No device with guid ... exists" ERROR lines come from the device database in the golden's environment: the world's
  button naming, piece D, answers "Unknown Joystick - Button 1" for a stick the device list lacks).
- `xml`: the profile as a Save writes it (`Profile.to_xml(path, prune=False)`), after the call. The Rust replay compares
  the profile's text after the same call (ids: the golden's ids are counted `00000000-0000-4000-8000-0000000000NN`;
  give the Rust profile the same id source as `action_editor_backend/tests.rs::replay` does).
- Editors' Qt addresses are scrubbed to 0; the editor handles in the golden (100, 101, ...) are Python's counter: compare
  `address` not at all and `handle` only for being a number.

Not in the golden (they need the running program; piece E's contract below): `created`, `set_layout`, `connect_feed`,
`cached_live`, `timer`, and the relay's callbacks into the model.

Regenerate (Python hybrid needed once, it imports `gremlin_ui.pyd`; hooks off before any program import, `os._exit(0)`):
`poetry run python test/golden_files/make_sensitivity_backend_expected.py`.

## The calls (Python `c_<name>`; the model's `be(handle, what, name, args)`)

| name | args | answer | owner |
|---|---|---|---|
| `created` | `[address]` (the model's QObject address) | `{"running": bool, "placeholder": address}`: makes the record, the placeholder editor (a detached editor over a straight line `[[-1.0,-1.0],[1.0,1.0]]`, id any), the relay (timers, run and activity listeners), forgets the record when the model is destroyed | E (world) |
| `set_layout` | `[address]` (0: none) | null; connects the page's `paneModelChanged()` to the model's invokable `onPaneChanged` (disconnects the old page) | E |
| `running` | `[]` | bool: the program's edit lock (`binding_summary.editing_locked`) | E |
| `item_present` | `[key]` | bool: the page has that item (`itemInfo(key)` non-empty; held facts during a write) | B |
| `pane_holds` | `[keys]` | bool: any key where `canDelete(key)` is false and `paneDirty()` | B |
| `pane_block` | `[keys]` | `{"blocked": bool, "held": [key]}`; closes a clean pane with `endPane()`; logs INFO `Sensitivity: not written: Close the action editor on this axis first.` when blocked | B |
| `trace` | `[lines]` | null: each line to the WINDOW trace as control "Sensitivity" when it is on | E |
| `trace_opened` | `[title]` | null: `opened: <page deviceName> <text after the last " · " of the title>` | E (reads the page's `deviceName` property) |
| `read` | `[key]` | the axis read back: `{"parsed", "item"}` when the key does not parse or the page lacks it, else `{"parsed", "item", "axis_id", "device", "title": "Sensitivity — <device name> · <item label>", "has", "normal", "precision", "button", "works", "left_out", "also"}`; `normal` / `precision`: `{"kind": "basic", "shape", "gentle_end", "curvature", "output_range"}` or `{"kind": "advanced", "adv": {"deadzone", "kind": "PiecewiseLinear"/"CubicSpline"/"CubicBezierSpline", "points" (a Bezier curve as handle, knot, handle), "symmetric"}}`; `button`: `{"ident", "name"}`; `works`: "held" or "switched"; it also remembers `axis_id` and the device for the feed | B (+ D for the button) |
| `connect_feed` | `[]` | null: once per record; the model's `heardAxis(value)`, `heardButton(spec_json, pressed)`, `heardKey(spec_json, pressed, is_esc)` are called for the claimed input module's events (axis of the record's device and axis only; any stick button; any non-synthetic key) | E |
| `cached_live` | `[]` | number in [-1, 1] or null: the axis's last cached value when the input module claims it | E |
| `make_button` | `[spec]` (`{"kind": "button"/"key", "device_uuid", "input_id", "key": [scan, extended]}`) | `{"ident", "name"}`; `ident` = JSON text `["button", "<guid>", <id>, null]` or `["key", null, null, [scan, ext]]` (Python `json.dumps`, `", "` separators) | D |
| `button_name` | `[ident]` | the shown name or "" for an unknown ident | D |
| `button_test` | `[ident, works]` | bool: the button's state now (Pressed, or Toggled on for "switched"); false for unknown or an error | D (reads the input state) |
| `editor_new` | `[slot ("normal"/"precision"), adv]` | `{"address", "handle"}`: a detached editor over `adv` (replaces the slot's), colour `#3e65ff` (normal) / `#ff7f0e` (precision), `setShowUnchanged(true)`; the data id is kept for an `adv["id"]` seen before | B/E (data via `open_detached`; the Qt object via `new_editor`) |
| `editor_drop` | `[slot]` | null | B/E |
| `data_state` | `[slot]` | the slot's private data as `adv` or null | B |
| `timer` | `[name ("live"/"poll"), action ("start"/"stop"/other)]` | null; other: bool active. "live": 33 ms single shot -> `flushLive`; "poll": 100 ms repeating -> `pollPrecision` (the program clock) | E |
| `save_write` | `[keys, state]` (`state`: `precision_on`, `button` ident or null, `works`, `shape`, `gentle_end`, `normal` [curvature, output], `precision` [curvature, output], `kind` {"normal","precision": "basic"/"advanced"}) | bool: one Undo step per key through `applyEdit(key, "Sensitivity of <label>")` with the pending edit; the same new actions for every ticked axis; the outputs stay after the pieces | C |
| `remove_write` | `[key, label or null]` | bool; label default `Remove sensitivity of <label>`; an unknown key raises (the golden's last step) | C |

The model's own callbacks Python made through `rust_action_editors.invoke(model, name, ...)`: `refresh`, `onPaneChanged`,
`onCurveEdited(slot)`, `flushLive`, `pollPrecision`, `heardAxis`, `heardButton`, `heardKey`: world to model, piece E.

## Pieces

| Piece | Files (new) | Job | Starts from |
|---|---|---|---|
| A | `test/golden_files/make_sensitivity_backend_expected.py`, `backends/sensitivity/testdata/expected.json`, this note | done | |
| B | `ui/src/backends/sensitivity.rs` (the `SensitivityBackend` impl, the records, the small calls), `.../read.rs` | `item_present`, `pane_*`, `read`, `data_state`, the detached editors' data; the `SensitivityPage` trait (what the backend asks the page: the `layout` asks above) and the test fake that replays `expected.json` | the golden |
| C | `.../write.rs`, the pending-edit accessor in `hardware_layout_model.rs` | `save_write`, `remove_write` over `ProfileModel` | the golden, B's page trait |
| D | `.../button.rs` | `make_button`, `button_name`, `button_test`, the Condition built for a button (joystick or keyboard condition) | the golden |
| E | `ui/src/sensitivity_world.rs` (qt_base), C++ in `sensitivity_live.cpp` | the Qt side: `SensitivityPage` over `gremlin_ui_editor_invoke`, `created`, `set_layout`, timers, the model callbacks, the placeholder and editor objects | B's traits |
| F | `app/src/sensitivity_wiring.rs` | the program's world: edit lock, trace, input feed and cache, device names, the profile port; `sensitivity_backend::install`; the one install line for J3-WIRE | B, E |

Rules for every piece: no Python in the Rust program; tests Rust-only, replaying `expected.json`; a TMP row for any
temporary code (numbers from 410 up; next free); page 05 section 2 and page 14 updated in the commit; commit with a
`Spec:` line; run tests only through `cargo test`.

## Piece C, done (SENS-WC, 2026-12-12): how to plug `save_write` and `remove_write` in

`ui/src/backends/sensitivity/write.rs` has free functions, no backend struct needed:

- `save_write(&WriteEnv, keys: &[String], state: &Value) -> Result<bool, PyError>` and
  `remove_write(&WriteEnv, key: &str, label: Option<&str>) -> Result<bool, PyError>`; the `call` dispatch passes the
  args as given in the table (`state` is the JSON object).
- `WriteEnv { world: Arc<dyn LayoutWorld>, page: &dyn WritePage, data: &dyn Fn(slot) -> Option<CurveData>, button:
  &dyn Fn(ident) -> Option<ButtonInput> }`. `data` is the record's private Advanced curve of the slot (`(Curve, [f64; 4])`,
  from `detached_data` of the slot's editor handle); `button` answers for an ident the record made
  (`ButtonInput::of_ident(ident)` builds it from the ident's JSON text, so piece D only has to say whether the ident is known).
- `WritePage` is what the write asks the page, in the golden's order: `item_info(key)`, `device_uuid()`, `mode()`
  (`layoutState`), `ordered_items()`, `set_pending_edit(Option<PendingEdit>)` and `apply_edit(key, label)`. Piece E
  implements it over the page model: the first four are the model's invokables, `set_pending_edit` calls
  `backends::hardware_layout::set_page_pending_edit(address, edit)` (address = the page model's `QObject*` the window
  got in `set_layout`; the registry is filled by `HardwareLayoutModel::initialize`), `apply_edit` is the `applyEdit` invokable.
  Piece B's `SensitivityPage` trait can extend or replace it: the four asks are the same.
- The edit asks the page nothing while it runs (the page's step holds it); the write reads the page first.
- `backends/sensitivity.rs` here only has `pub mod write;`: B/D add their modules and the struct when they merge.
- Tests: `write/tests.rs` replays the golden's 10 write steps (answer, page asks, profile text with ids compared by order of
  first appearance).
