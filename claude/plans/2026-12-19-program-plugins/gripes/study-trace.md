# Study S-TRACE: gripes 7 and 8 (read-only; nothing built)

Worktree `E:\RustBuild\wt\plg-merge`, branch `plugins/base`. Paths below are under `native/crates/` unless they start with `qml/` or `plugins/`.
Started 17:19.

## 0. Short answer

- "What does input X send to in mode M" has no single ready function, but the pieces exist: `ProfileModel::input(&InputKey)` (core/src/profile_model/mod.rs:1394) gives the bindings; `usages::walk_actions(profile, root)` (core/src/usages.rs:328) walks every action inside a binding including macros/conditions; `Applier` already reads `map-to-vjoy` actions with `action_json` (app/src/plugin_host/apply.rs:792-829: `vjoy`, `kind`, `id`, `direction`, `buttonEnd`). It can name Map to vJoy targets (vjoy device id) for an input. Best home: a new `Applier::targets(...)` beside `Applier::linked` (apply.rs:266), plus a small Qt-free core function so it is unit-tested without the program.
- The bridge adds five invokables; each is one `PluginsPort` method (ui/src/plugins_port.rs) implemented in `PortImpl` (app/src/plugin_host/mod.rs:511) and answered on the Qt thread, as `add_bindings` is today.
- Only Go to Binding crosses to QML (Main.qml `goToBinding`), and a plugin window cannot reach Main (its context hides `backend`, `uiState`, `signal`; ui_shim/src/app.cpp:363). It needs one new notice routed through the program's hub to `Main.qml`.
- Send Once has an owner for vJoy (`Engine::output_module()` -> `OutputModule`, app/src/test_mode.rs:1104) and the key sender; both work only with a live output; confirm that works with the Run off (see risks).

## 1. Gripe 7: what does input X send to, in mode M

### 1.1 Owner(s) found

| Piece | File:line | What it gives |
|---|---|---|
| Input and its bindings | core/src/profile_model/mod.rs:1394 `ProfileModel::input(&InputKey)`; `InputKey::new(device, InputType, id, mode)` as in app/src/plugin_host/apply.rs:380-393 `request_key` | the `Input` with `bindings[].root_action` |
| Actions of a binding, all levels | core/src/usages.rs:328 `walk_actions(&Profile, &Element)`; profile from `ProfileModel::document()` (mod.rs:1126) | root + nested actions (macro, condition, container), each once |
| Map to vJoy fields | app/src/plugin_host/apply.rs:792-829 `action_json` (properties `vjoy-device-id`, `vjoy-input-type`, `vjoy-input-id`; `HAT_DIRECTION_PROPERTY`, `BUTTON_END_PROPERTY`) | `{type:"map-to-vjoy", vjoy, kind, id, direction?, buttonEnd?}` |
| Search / usages index | core/src/usages.rs:466 `item_usages`, :492 `item_usages_alone`, :436 `iter_usages`; role `"sends-output"` with `Target::Vjoy(device, type, control)` (core/src/references.rs:119-121); needs `UsageFacts` (`ProfileHost::facts()`, app/src/profile_host.rs:563) | the same answer including "can't send" (`not_found`, `why`), and the modes that inherit |
| Mode parents | core/src/profile_xml.rs:134 `Mode {name, parent}`; `ProfileModel::mode_list()` (profile_model/modes.rs:228) | parent chain for fallback |
| Open profile lend | `OpenProfile::with(&mut |model|)` (used apply.rs:123, 145, 268); `ProfileHost::with_open` (profile_host.rs:523) | read under the profile lock |

Search's own index (core/src/search_index.rs + `app/src/search_health.rs`) holds rows from the open profile and Device Library; it is built for text search and rebuilt on a 300 ms wait after notices (ui/src/search_model.rs:7), so it can be stale right after an edit. Do not use it for this: ask the profile model directly.

### 1.2 Recommendation

Two choices (effort not estimated: no timing data for a study-then-build of this kind; label as rough guess when quoted):

a) (recommended) Walk the model directly: `InputKey` -> `model.input(key)` -> each binding's root -> `walk_actions(model.document(), root)` -> keep `map-to-vjoy` elements, read the properties as `action_json` does. Reuse `action_json` (make it `pub(crate)` or move it with `control_name` to a small core fn `plugins::targets::vjoy_targets(model, key) -> Vec<VjoyTarget>`, so tests need no program). Pure data, no facts, no Search index, works with the Run off. A control with no binding in M but a binding in a parent mode: the engine falls back to the parent (see risk 1.4.2); the function climbs `Mode.parent` until it finds an input with bindings, and reports `fromMode`.
b) `item_usages_alone` and filter `role == "sends-output"` and `Target::Vjoy`. It also lists "can't send" reasons and works for every action type that declares a vJoy output (e.g. future types), but it needs the `UsageFacts` object and does not do parent-mode fallback (`item_usages` goes the other way, down to child modes).

### 1.3 Proposed API

Bridge (ui/src/plugin_bridge.rs, one more `#[qinvokable]`, next to `linked_bindings`):

```
#[qinvokable]
fn control_targets(self: &PluginBridge, json: &QString, mode: &QString) -> QString;
```

`json` is the `controlPressed` payload (`{"device","kind","id","direction"?}`); `mode` the Mode box's mode, "" for the profile's first mode. Reply JSON:

```
{"ok": true,
 "mode": "Default", "fromMode": "Default",          // fromMode differs when a parent mode supplied the binding
 "targets": [ {"vjoy": 2, "kind": "button", "id": 5, "direction"?: "north", "buttonEnd"?: "upper"} ],
 "boundTo": ["keyboard"] }                           // optional: other action types present, so "not vJoy" can be said
{"ok": false, "refused": "No profile is open."}
```

Plugin-side reply wording is the plugin's job: one vJoy device -> "sends to vJoy device N" (match or mismatch); none -> "doesn't send to a vJoy device"; several -> list of distinct `vjoy` values. Distinct device numbers are computed in QML/the plugin from `targets`.

Port (ui/src/plugins_port.rs): `fn control_targets(&self, id: &str, control_json: &str, mode: &str) -> String;`
Host (app/src/plugin_host/mod.rs `PortImpl`): `self.applier.targets(control_json, mode).to_string()`.
Applier (apply.rs): `pub(crate) fn targets(&self, control_json: &str, mode: &str) -> Value`; read-only: no pane check, no running check (the gripe's point), `self.world.open.with(...)` as in `linked`. Mode default: `request_key`-style (`mode` else `current_mode` else `model.first_mode()`); unknown mode -> `{"ok":false,"refused":"The profile has no mode \"X\"."}`.

Layer rule: the plugin never reads the profile; it gets only the answer through `plugin.controlTargets(...)`. The listener part is unchanged (`pressControl`), but the Elite window must stop using the `isVjoy` test in `pressed_json` (plugin_bridge.rs:173-195) for confirmation; `isVjoy` can stay in the payload (harmless) or go (a contract change: CONTRACT.md section 5 line 102).

Important interaction: `press_control` refuses while the profile runs (plugin_bridge.rs:266-270, `PRESS_REFUSED_RUNNING`). Gripe 7 says "No Run needed", which this already assumes; the check should keep working with the Run off. With the Run on the press is refused with that text (it would also do what it is bound to); fine, say it on the window.

### 1.4 Risks

1. A pressed hat/axis: `pressed_json` gives `kind` hat/axis/button and `direction` for hats; the lookup key must use the same `InputType` mapping as `apply.rs:395 input_type_of` (button/axis/hat only; keyboard keys never arrive). For a hat, bindings sit on the hat input with a virtual button per direction (`Binding.virtual_button`, apply.rs:756-762 reads `hat-direction`); filter by direction when given, else report all.
2. Parent-mode fallback: not verified how the engine resolves an input unbound in M. The study found only the child-direction helper (`usages::inheriting`, usages.rs:380-405). Read the engine's mode resolution (core wiring / `mode_manager`) and mirror it in a test before relying on `fromMode`. Until then, say so in the reply or only answer for M.
3. Nested actions and conditions: `walk_actions` includes actions inside conditions/macros whose vJoy send is conditional; call them targets anyway (state in the plugin text as "can send to").
4. A binding whose Map to vJoy has a missing or malformed property gives vjoy 0 in `action_json` (`unwrap_or(0)`): skip those, do not report device 0.
5. Axis -> vJoy axis with "Absolute"/"Relative" modes and "Remap" containers are all `map-to-vjoy`; other vJoy-sending types (e.g. macro `vjoy` steps, scripts) are not covered: check `usages::actions::references` for which action tags declare `sends-output` and, if more than Map to vJoy matter, use option b).
6. Locks: `with(...)` holds the profile lock; the answer is built inside and returned; no nested calls to the port (same rule as `linked`).

## 2. How the bridge and host would carry gripe 8 and the new check

Common shape (already how `add_bindings` works): QML calls the invokable on the Qt thread (plugin_bridge.rs:315 `add_bindings`) -> `plugins_port::port()` (RwLock, plugins_port.rs:103) -> `PortImpl` (plugin_host/mod.rs:511) -> `Applier` (profile work under `OpenProfile::with`) or `HostWorld` (program things). The reply is a JSON string. After a change, `plugins_port::tell(PortEvent::UndoChanged)` (mod.rs:595, 602) and the bridge emits `can_undo_changed` (plugin_bridge.rs:320).

Add to `PluginsPort` (ui/src/plugins_port.rs): `control_targets`, `find_uses`, `go_to_binding`, `remove_bindings`, `send_once`. Add the same five to the bridge (`extern "RustQt"` block plus `impl qobject::PluginBridge`, plugin_bridge.rs:67-91 and 307-361). The plugin never gets a profile object, only JSON.

### 2.1 `findUses(plugin, command)`

- Bridge: `fn find_uses(self: &PluginBridge, command: &QString) -> QString` (the plugin id is the bridge's own `self.id()`: a window can only ask about its own plugin, as `linked_bindings` does; do not take `plugin` as a parameter, the spec's "plugin" argument would let a window ask about another plugin).
- Owner: `Applier::linked(plugin)` (apply.rs:266) already lists bindings by link; filter by `command`. Add `Applier::uses(plugin, command) -> Value` returning the same rows plus a `handle` each: `{device, deviceName, kind, id, mode, bindingIndex, note, actions}`; `linked_bindings` (apply.rs:736) does not carry `bindingIndex` or the device name: add `bindingIndex` (the loop's `enumerate` over `input.bindings`) and let the bridge add `deviceName` through `HostWorld::device_name` (program.rs:196).
- Return: `{"ok":true,"uses":[...]}` (the plugin's own commands may map in several modes).
- Plugin-visible "Find uses" result is only a list in the plugin's window; opening Search with those rows would mean a new Search entry point: the Search window is `DialogSearch.qml` driven by `SearchModel` (ui/src/search_model.rs) with `searchFor(text)`; Search can search by "plugin-command" text? Not verified (Search index tags: core/src/search_tags.rs). Treat as a later option; first version is a list in the plugin window with a Go to Binding button per row.

### 2.2 `goToBinding(...)`

- Existing owner: QML only. Search's Open runs `main.goToSearchRow(row)` (qml/DialogSearch.qml:165-180 -> qml/Main.qml:1717), which calls `goToBinding(deviceGuid, mode, inputType, inputId, bindingIndex, title, deviceName)` (qml/Main.qml:1769). It selects the mode (`backend.selectMode`), opens the device page (`goToHandlers[kind]`) and flashes the row (`_goTo`, `_goToTimer`). It needs `Main.qml`'s own state, so Rust cannot do it alone.
- Plugin windows cannot call it (their context nulls `backend`, `uiState`, `signal`: ui_shim/src/app.cpp:363-366).
- Route (follows how Rust already reaches Main.qml, e.g. `openOscModuleSetupAt`, qml/Main.qml:2725): bridge `go_to_binding(json)` -> port `go_to_binding(id, json)` -> `HostWorld` (program.rs `ProgramWorld`) sends a new notice through `NoticeHub` -> `SignalObject` -> `Connections` in Main.qml -> `goToBinding(...)`. New pieces: `Topic::GoToBinding` and `Notice::GoToBinding(String)` carrying the JSON in the text argument (core/src/notices.rs:23-83, 173-221), `notice_of`/`arguments_of` arms (ui/src/signal_object.rs:73-107), `S(goToBindingAt)` in the signal list (ui/src/signal_object.cpp:20-60), `function onGoToBindingAt(json)` in Main.qml next to line 2725, and the notices tests that enumerate topics (core/src/notices/tests.rs, ui/src/signal_object/tests.rs). The JSON: `{device, deviceName, mode, inputType (number), inputId, bindingIndex, title}`; `inputType` numbers from `references::type_number` (core/src/references.rs).
- Also main window raise: Main.qml's `leaveDisplayThen`/page switch already shows the page; the plugin window stays open; `Helpers.mainWindow()` may need `raise()`: check by looking.
- Avoid touching the profile on the way (no running/pane checks needed).
- Rejected: opening Search at the result (Search has no "open at result" call from Rust; Search's own open is this same QML path).

### 2.3 `removeBindings(...)` with Undo

- Owner of removal: `ProfileModel::remove_binding(&InputKey, index)` (core/src/profile_model/mod.rs:1472) and `model.release(&roots)` (mod.rs:1595), as `make()` does for `replace: true` (apply.rs:620-631). Search's Remove binding uses `core/src/binding_edit.rs:598 remove_binding` with its own `Undo` list (Ctrl+Z in the Search window), which is a different undo stack (the Search window's); the plugins' stack is `Applier::undo` (apply.rs:84-95, 215-251). Use the plugin stack so the plugin window's Undo button undoes it, as gripe 8 asks ("like add_bindings").
- Undo mechanics already fit: an `UndoStep {profile, inputs: Vec<(InputKey, Option<InputSnapshot>)>}` restores each input to a snapshot with `put_input` (apply.rs:228-231); the snapshot is taken with `input_snapshot_keeping_empty` before the edit (apply.rs:148). Removal = snapshot -> `remove_binding` for each linked binding on the input -> `release(roots)` -> push the step. Undo then restores the whole input including the actions, since the snapshot holds the actions (mod.rs:2145-2162).
- API: bridge `remove_bindings(self: Pin<&mut Self>, json: &QString) -> QString` with `{"command": "...", "mode"?: "..."}` or `{"input": {...}, "mode": "..."}`; the plugin id is the bridge's. Port `remove_bindings(id, json) -> String`; `PortImpl` calls `applier.remove(id, json)` and tells `PortEvent::UndoChanged` (as mod.rs:592-598 does for add). Reply: `{"ok":true,"removed":N,"undo":true}` or `{"ok":false,"refused":"..."}`.
- Only bindings whose root has `plugin-command` of this plugin and the command (use `linked_bindings`' link test, apply.rs:743-750) may be removed: a plugin cannot remove the user's own bindings. Remove by binding index of the matched roots, high index first (as apply.rs:625).
- Refusals as `add`: running (apply.rs:290 `edits_locked`, `RUNNING`), pane dirty (`check`, apply.rs:282), pane on this input (`PANE_ON_INPUT`, apply.rs:297-303), other profile.
- Then `self.world.open.announce()` (apply.rs:176) so Device Bindings and Search follow.

### 2.4 `sendOnce(request)`

Request: `{"kind":"key","keys":[{"scanCode","extended"}]}` (the command's key, modifiers first as Map to Keyboard sends them) or `{"kind":"vjoy","vjoy":N,"control":"button","id":B}` (a vJoy button).

- vJoy: through the output module (layer rule: plugin -> host -> output module -> driver): `Engine::output_module()` (app/src/test_mode.rs:1104) returns the `OutputModule` clone; `OutputModule: VJoyWriter` (core/src/modules.rs:3231) with `write_vjoy(vjoy_id, VJoyWrite::Button(id, true/false))` (core/src/output.rs:23-27, 108) or `hold_vjoy_button(vjoy, button, source, pressed)` (output.rs:112-117) which keeps holds right; it applies the claim check and trace. A ProgramWorld currently has no `Engine` (`PluginParts`, program.rs:213-227); add `output: OutputModule` (or a `Fn(&str)->bool` closure) to `PluginParts`, given from `runtime.engine()` in shell/program.rs:750-766, as `running` is.
- Key: the program's key sender (`WinKeySender`, os_win/src/sendinput.rs, `send_key_shared(key, down)`:346, owned by the runtime; app/src/outputs.rs:540 `SharedKeys`). Which object the real program holds for normal mode was not traced (Engine's `live` flag and `hooks`, test_mode.rs:555-575): trace it before building. Map the scan code to `gremlin_core::output::Key {scan_code, extended, virtual_code}` (output.rs, `Key`) the way `key_name`/`KeyTables::key_from_code` do (program.rs:249-259).
- Threading: a press and a release a short time later must not block the Qt thread. Do it in a thread started through `gremlin_core::threads::start(name, f, stop)` (core/src/threads.rs:327; the key sender does the same, sendinput.rs start_thread) with a bounded wait on the program clock (`HostSetup.clock`, `Arc<dyn Clock>`, mod.rs:74), never `std::thread::sleep` on the Qt thread. Answer at once `{"ok":true}` or refuse; the release is the thread's; stop must release.
- Refusals: with Run on, a pressed key/button would be a second source with the profile's own; the output module's holds (`ButtonHolds`) tell who holds; decide with the user whether Send Once is allowed while running. vJoy device not set up / not claimed: `ProgramClaims::claimed` (program.rs:53) gives None/false; say so.
- Risk: sending a real key (e.g. Space) into whatever has the focus, which may be the Gremlin window itself, not Elite: say on the menu item "Sends to the window in front", or delay a second before sending (needs a decision; do not decide here).

## 3. Thread rules (program threads; memory: program-thread-rules)

- Bridge methods are invoked on the Qt thread; ports are called there and return strings; nothing blocks beyond the profile lock (as `add_bindings`).
- Events from other threads reach a bridge only via `qt_thread().queue(...)` (plugin_bridge.rs:236, 280); the shared listener's `Done` runs on the listener's thread and queues (plugin_bridge.rs:275-287). Keep it so.
- `PluginBridge` has no state needed by the new calls except its id; do not add `rust_mut()` state.
- Any new wait: bounded, on `gremlin.clock`, through `gremlin_core::threads::start`; `sendOnce`'s release must also be released at program stop (use the thread's stop fn).
- Notices: send `GoToBinding` with `Delivery::Queued` semantic as the other main-window notices; the handler in Main.qml runs on the main thread (the `FORWARDING` rule, ui/src/signal_object.rs:60-65).

## 4. Tests that exist, and where new ones go

Existing:
- app/src/plugin_host/tests.rs (594 lines): host tests with fakes (`FakeWorld` at :79, `Rig`, `Desk` at :331 with a real `ProfileModel` and fake `ClaimPort`; helpers `request`, `keyboard`, `key`, `with_model`, `prop`, `children`). Existing apply tests: `a_keyboard_request_makes_...` :406, `vjoy_requests_...` :448, `beside_keeps_and_replace_takes_away` :493, `undo_restores_the_input_as_it_was` :525, `refused_while_the_profile_runs` :569, `a_link_to_another_plugin_is_refused` :586. It is where the new Applier tests go (`Desk`).
- ui/src/plugin_bridge.rs `mod tests` (:364): one test (`a_pressed_hat_names_its_direction`); `pressed_json`.
- ui/src/plugins_port.rs: no tests of its own; ui/src/plugins_model.rs follows the port.
- core/src/plugins/tests.rs (and plugins/bindings.rs): request/answer JSON parsing (`BindingRequest`, `PreviewAnswer`, `AddAnswer`): new request/answer types (`TargetsAnswer`, `RemoveRequest`, `SendRequest`) belong in core/src/plugins/bindings.rs with tests in core/src/plugins/tests.rs, so the app and plugin share one parser (CONTRACT section 3 owner).
- app/src/main_window/tests.rs mentions the bridge (the running event).
- core/src/notices/tests.rs and ui/src/signal_object/tests.rs: topic lists: add `GoToBinding` there.
- `test/unit/test_spec_line.py` and the program-map guard: commits need `Spec:` lines; spec pages: claude/program-map plugin page (15).

New tests (each must fail on the old code, so the call must not exist before):
1. Applier `targets`: a Desk with a button bound to Map to vJoy 2 button 5 -> targets `[{vjoy 2, button, 5}]`; no vJoy -> empty; two actions to vJoy 1 and 2 -> both; unknown mode -> refused; bindings in a parent mode (after the engine's rule is read); works while `edits_locked` (Run on).
2. Applier `uses`/`remove`: a linked binding made by `add`, then `remove` -> input has no bindings, `can_undo` true, `undo` puts the same actions back (compare with `input_snapshot`); another plugin's link not removable; user's own binding on the same input untouched; refused while running and with a dirty pane.
3. `linked_bindings` gets `bindingIndex` (extend the existing linked test).
4. Bridge-level: with a fake `PluginsPort` installed (`plugins_port::install`), each new invokable returns the port's string and `NO_HOST` JSON without one (like `add_bindings`'s fallback, plugin_bridge.rs:318).
5. Notices: `GoToBinding` round trip through `notice_of`/`arguments_of`.
6. `sendOnce`: with a fake `OutputModule`/recorder (`Recorder` in core/src/output.rs:796): a button press then release recorded in order; a key press then release; unclaimed vJoy refused.
7. QML: the Elite plugin's own window tests (plugins/elite-dangerous) after the plugin side changes; none found in the repo for plugin QML (only plugins/elite-dangerous/ui/Main.qml references the bridge), so a QML-level test would be new.

## 5. Open points to decide or verify before building

1. Mode fallback in the engine (1.4.2): verify from the engine's mode lookup, not from `usages`.
2. Which object is the real key sender in normal mode, and whether the output module is live with the Run off (2.4).
3. Whether Send Once may run while the profile runs (2.4).
4. Whether Find uses should also open Search (2.1); the first version lists in the plugin window.
5. `controlPressed`'s `isVjoy`/`vjoyId` fields: keep or drop (CONTRACT.md section 5 and the Elite window's `_pressed`).
6. Spec: change control applies (CLAUDE.md "Change control"): the plugin spec page (`claude/program-map`, page 15) and CONTRACT.md section 5 get the five new calls and the new notice before code.

Ended 17:30 (clock at last read; study not timed to the minute).
