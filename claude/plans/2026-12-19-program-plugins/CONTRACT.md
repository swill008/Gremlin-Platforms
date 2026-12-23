# Program plugins, step 1: build contract (2026-12-19)

Approved: the user, 2026-12-19, "approve as recommended" (SPEC.md, part D all a) and "go ahead without it" (the Map to vJoy editor picture). The spec is SPEC.md (page 15 S1-S21, 05 S185-S186, 06 S195). Step 2 (S22-S27) is NOT built. Base branch `plugins/base`; each agent its own branch `plg/<name>` and worktree `E:\RustBuild\wt\plg-<name>`. Agents do NOT run cargo (batch build later, CLAUDE.md rule 5).

Small decisions made by the lead for this contract (reported to the user): shipped plugins live in `<program folder>\plugins\<id>\`, the user's in `<data folder>\plugins\<id>\` (same id twice: the shipped one is used and the Plugins window says so); each plugin has a `plugin.json` manifest so a plugin that is off is never loaded; plugin data in `<data folder>\plugins\<id>\data\`; plugin state in `<data folder>\plugins\plugins-state.json`.

## 1. Files and owners (one owner per file)

| Agent | Owns |
|---|---|
| FFI | `native/crates/drivers/src/plugin_dll.rs` (new), the `mod` line in `drivers/src/lib.rs`, `native/plugin_abi/gremlin_plugin.h` (new), `native/plugin_abi/plugin_abi.json` (new golden), `drivers/tests/plugin_abi.rs` (new) |
| CORE | `native/crates/core/src/plugins/` (new: `mod.rs`, `manifest.rs`, `state.rs`, `protocol.rs`, `bindings.rs`, `tests.rs`), the `mod` line in `core/src/lib.rs`, `core/src/data_folder.rs` (`plugins_dir`, ensure at start) |
| HOST | `native/crates/app/src/plugin_host/` (new), `native/crates/ui/src/plugins_model.rs` and `ui/src/plugin_bridge.rs` (new), their registration in `ui/build.rs`, `ui/src/lib.rs`, the shim function in `native/crates/ui_shim/src/app.cpp`, `ui_shim/src/app_ffi.rs`, `ui_shim/include/*` (only the new function), wiring in `app/src/shell/program.rs` and `app/src/main.rs` (only the plugin lines) |
| QML | `qml/WindowPlugins.qml`, `qml/HelpMark.qml`, `qml/FoldingList.qml` (new), `theme/Gremlin/Shared/qmldir` (new), `qml/main_commands.js` (`plugins.window`), `qml/Main.qml` (Plugins menu, `openPlugin`, API owner filter), `qml/SectionHeading.qml` (optional `help` text), `native/crates/app/tests/window_audit.rs` (the new command), guard test for HelpMark as the one "?" |
| ELITE | `native/crates/plugin_elite/` (new cdylib), `plugins/elite-dangerous/plugin.json`, `plugins/elite-dangerous/data/*` (tables), `tools/elite_catalog_to_table.py` (new, turns the downloaded catalogue into our table) |
| ELITE-UI | `plugins/elite-dangerous/ui/*.qml` (the Commands window) |
| EXAMPLE | `native/crates/plugin_example/` (new cdylib, also the test plugin), `plugins/example/` (manifest + QML), `docs/plugins/guide.md` (new, the guide for other makers), packaging: `tools/package_native.py`, `tools/package/*.txt`, `installer/gremlin_platforms.iss` (only for the plugins folder) |
| VJOY | `native/crates/actions/src/map_to_vjoy.rs`, `actions/src/gmap_write/map_to_vjoy.rs` and its golden cases, the Map to vJoy editor QML and its Rust editor backend lines, runtime release on stop and mode change |
| LINK | `native/crates/actions/src/profile_model/validity.rs` (root rule for `plugin-command`, Map to vJoy rules for the two new properties), `actions/src/gmap_write/root.rs`, `core/src/device_zip.rs` (only if the root writer needs it), tests that the link survives every road |
| DOCS | `claude/program-map/15-plugins.md` (new) and the changed pages, `claude/decisions.md`, `claude/glossary.md`, `claude/writing-guide.md`, `AGENTS.md`, `README.md`, `qml/help/plugins.js` (new) + `qml/help/index.js`, `release-notes/DRAFT-next.md`, `test/unit/test_spec_line.py` and `test/unit/test_program_map_covers_files.py` (add `plugins/` to the program folders) |
| LEAD | `native/Cargo.toml` (workspace members `crates/plugin_elite`, `crates/plugin_example`), `claude/todo.md`, `claude/timings.md`, merging |

Need a file you don't own? Write the exact change you need in your report; the lead routes it.

## 2. The C interface (FFI, ELITE, EXAMPLE, HOST)

`gremlin_plugin.h`, all `extern "C"`, UTF-8, NUL-terminated:
```
uint32_t    gremlin_plugin_interface_version(void);        // returns 1
const char* gremlin_plugin_call(const char* request_json); // owned by the plugin
void        gremlin_plugin_free(const char* reply);        // frees what call returned
void        gremlin_plugin_shutdown(void);                 // before unload
```
- Gremlin reads the version first; not 1 = "Needs update", nothing else is called.
- Gremlin never frees plugin memory itself; it copies the reply and calls `gremlin_plugin_free`.
- Gremlin calls a plugin from one thread only, never the Qt thread, never two calls at once.
- Request `{"id": 17, "method": "list_commands", "args": {...}}`; reply `{"id": 17, "ok": true, "result": {...}}` or `{"id": 17, "ok": false, "error": {"code": "not_found", "text": "Plain sentence for the user."}}`.
- Gremlin's first call after loading: `start` with args `{"interface": 1, "dataFolder": "<abs path>", "testMode": bool, "programVersion": "x.y.z"}`. Last: `stop` (no args), then `gremlin_plugin_shutdown`.
- In drivers: `pub struct PluginDll` implementing the core trait `gremlin_core::plugins::PluginLibrary` (section 3). `PluginDll::open(dll: &Path) -> Result<PluginDll, DllError>`: refused when `real_mode::refused()`, EXCEPT when the env `GREMLIN_TEST_PLUGINS=1` is set and the DLL path is under the folder named by `GREMLIN_TEST_PLUGINS_DIR` (tests only). Load with the plugin's own folder searched for its dependencies (`LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`). Never unload while a call runs.

## 3. Core owner (CORE; used by HOST)

```rust
// gremlin_core::plugins
pub const INTERFACE_VERSION: u32 = 1;
pub trait PluginLibrary: Send {            // drivers::PluginDll and test fakes
    fn interface_version(&self) -> u32;
    fn call(&self, request_json: &str) -> Result<String, String>; // Err = Gremlin-side failure text
    fn shutdown(&self);
}
pub struct Manifest {                       // plugin.json
    pub interface: u32, pub id: String, pub name: String, pub version: String,
    pub maker: String, pub description: String,
    pub can: Vec<String>,     // what it can do, one sentence each
    pub reads: Vec<String>,   // files/folders it reads, %VARS% allowed
    pub dll: String,          // file name in the plugin folder
    pub qml: String,          // window file, relative, e.g. "ui/Main.qml"
    pub timeout_ms: u64,      // per call, default 2000, at most 30000
}
pub fn read_manifest(folder: &Path) -> Result<Manifest, String>;   // ids: [a-z0-9-]{1,40}
pub enum PluginState { On, Off, NeedsUpdate, Failed(String), NotAnswering }
pub struct Found { pub manifest: Manifest, pub folder: PathBuf, pub shipped: bool, pub sha256: String, pub state: PluginState, pub note: Option<String> }
pub fn discover(shipped: &Path, user: &Path, state: &StateFile) -> Vec<Found>;
pub struct StateFile { ... }  // <data>/plugins/plugins-state.json {"plugins": {"<id>": {"on": bool, "sha256": "<hex>"}}}
// on only while sha256 matches; atomic writes (recovery.rs write_atomic is the model)
pub fn file_sha256(path: &Path) -> io::Result<String>;
// In-call marker: <data>/plugins/<id>.in-call written before every call, removed after.
pub fn crashed_at_last_run(user_dir: &Path) -> Vec<String>; // ids with a marker left; caller turns them off
```
Protocol types in `protocol.rs` (serde): `Request {id, method, args}`, `Reply {id, ok, result | error {code, text}}`.

Binding request in `bindings.rs` (from the plugin's window to Gremlin; HOST applies it):
```json
{ "input": {"device": "<device guid>", "kind": "button|axis|hat", "id": 5, "direction": "north"},
  "mode": "<mode name, optional: the mode shown in Device Bindings>",
  "replace": false,
  "note": "Landing Gear",
  "link": {"plugin": "elite-dangerous", "command": "LandingGearToggle"},
  "actions": [
    {"type": "map-to-keyboard", "keys": [{"scanCode": 29, "extended": false}, {"scanCode": 38, "extended": false}]},
    {"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 5},
    {"type": "map-to-vjoy", "vjoy": 1, "kind": "hat", "id": 1, "direction": "north-east"},
    {"type": "map-to-vjoy", "vjoy": 1, "kind": "axis", "id": 4, "buttonEnd": "upper"} ] }
```
Keys: modifiers first. `direction` (input, only for a hat input) and the hat action's `direction`: `north`, `north-east`, `east`, `south-east`, `south`, `south-west`, `west`, `north-west`. Preview answer (`previewBindings`): `{"ok": true, "now": "<what the control does now, or empty>", "willAdd": ["Map to Keyboard: Left Control + L"], "willSelect": ["vJoy 1 Button 5"], "refused": "<reason if it can't be done, else empty>"}`. Add answer: the same plus `{"undo": true}`.

## 4. Profile data (HOST, VJOY, LINK)

- Link: a property on the binding's root action: `<property type="string"><name>plugin-command</name><value>elite-dangerous:LandingGearToggle</value></property>`. Kept by load, save, Undo, Export / Import Device, Library Copy, Swap, configurations (LINK).
- Map to vJoy, hat output: new property `vjoy-hat-direction` (string, one of the eight names above; absent = today's hat-from-hat). With it, a button input sets that direction while held, centre on release; neighbours held together give the diagonal, otherwise the last pressed wins; releasing returns to one still held (05 S185).
- Map to vJoy, axis output in Absolute mode: new property `axis-button-end` (string `upper` | `lower`; absent = today). With it, a button input holds the axis at +1 or -1 while held, 0 on release; a real axis and a button on the same vJoy axis: last change wins (05 S186).
- On stop and on mode change, a direction or half axis held by a button is let go, as held vJoy buttons are (06 S195).
- The editor shows "Direction" (hat output) and "Button moves the axis to" (axis output, Absolute) only when they apply (approved without a picture).

## 5. QML side (HOST provides, QML / ELITE-UI / EXAMPLE use)

`Gremlin.Backend` type **`PluginsModel`** (the Plugins window list), roles: `pluginId, name, version, maker, description, can (string, lines joined by "\n"), reads (string), folder, dllFile, sha256, shipped (bool), state ("on" | "off" | "needsUpdate" | "failed" | "notAnswering"), note`. Properties: `count`, `notice` (crash notice text, empty when none), `profileRunning`. Methods: `refresh()`, `turnOnQuestion(id) -> string` JSON `{name, maker, version, dllPath}`, `turnOn(id) -> string` (JSON `{ok, text}`), `turnOff(id)`, `remove(id) -> string` (to the Recycle Bin), `openPluginsFolder()`, `open(id) -> string` (opens the plugin's window; JSON `{ok, text}`; a QML load error comes back here with file and line), `enabledList() -> string` JSON `[{id, name}]` for the menu. Signal `changed()`.

Context property **`plugin`** in a plugin's window (a child context; `backend`, `uiState`, `signal`, `windowTrace`, `memoryRelease`, `devicePhotoMaker` are shadowed with null). Object `PluginBridge`:
- properties `pluginId`, `name`, `version`, `profileRunning` (bool), `canUndo` (bool), `busy` (bool)
- `call(method: string, argsJson: string) -> int` (request id); signal `answered(int requestId, string replyJson)` (reply as in section 2; a timeout answers `{"ok": false, "error": {"code": "timeout", "text": "The plugin did not answer in time."}}`)
- `pressControl()`: listens for the next control press on any device (refused while the profile runs); signal `controlPressed(string json)` `{"device", "deviceName", "kind", "id", "direction"?, "isVjoy", "vjoyId"?}`; `cancelPress()`; signal `pressRefused(string text)`
- `previewBindings(json) -> string`, `addBindings(json) -> string` (section 3), `undo() -> string`
- `modes() -> string` JSON `{"current": "Default", "all": ["Default", ...]}`
- `vjoyDevices() -> string` JSON `[{"id": 1, "buttons": 32, "axes": 8, "hats": 4}]`
- `linkedBindings() -> string` JSON `[{"link": {...}, "input": {...}, "mode": "...", "actions": [...]}]` (bindings in the open profile whose root has `plugin-command` of this plugin)
- `openDataFolder()`
- signal `profileChanged()`

Shared pieces a plugin may import: `import Gremlin.Shared` (qmldir in `theme/Gremlin/Shared/` listing `SectionHeading`, `StatePill`, `DangerButton`, `LibraryCard`, `LibraryButtons`, `LibraryWarnings`, `EmptyState`, `IconButton`, `JGText`, `PointerTip`, `HelpMark`, `FoldingList`, `EscapeCloses`, `ToolWindowMemory`) plus `Gremlin.Style`. `HelpMark { text: "..." }` is the one "?" (over the program's one ToolTip, reachable by keyboard). `SectionHeading { text; help: "..." }` shows a HelpMark when `help` is set. `FoldingList` = a ListView over a JS array of rows `{group, groupCount, groupSummary, ...}` with sticky group headings, folding, Open All / Close All, only visible rows made.

Menu: command `plugins.window` ("Plugins…", `window: true`, opens `WindowPlugins.qml`); a top-level **Plugins** menu between Tools and Debug with Plugins… then one item per plugin that is on (commands `plugin.open.<id>`, owner `"plugins"`, defined at run time with `Commands.defineAll`); the control API and the Command Palette also accept owner `"plugins"`. Window placement names: `plugins` and `plugin-<id>`.

## 6. Elite plugin methods (ELITE implements, ELITE-UI calls)

All results JSON. Areas: `general`, `ship`, `srv`, `on-foot` (shown General, Ship, SRV, On Foot).
- `start`, `stop` (section 2)
- `settings` -> `{"eliteFolder": "<path>", "standardFolder": "<path>", "found": bool}`; `set_settings {"eliteFolder"}` (test mode refuses any folder outside `GREMLIN_TEST_PLUGINS_DIR`, and the real standard folder)
- `areas` -> `[{"id": "ship", "name": "Ship", "file": "Custom.4.2.binds", "count": 173}]`
- `list_commands {"area"}` -> `{"groups": [{"name": "Flight Rotation", "commands": [{"id": "YawLeftButton", "name": "Yaw Left", "bound": [{"slot": "primary", "device": "Keyboard", "control": "Key_A", "modifiers": [], "text": "A"}], "offer": "keyboard" | "vjoy" | "none", "reason": "<why not, when none>"}]}]}`
- `find {"text"}` -> `{"matches": [{"area", "group", "id"}]}`
- `make_binding {"area", "command", "input": <controlPressed json>}` -> a binding request (section 3) with note and link filled, or `{"offer": "none", "reason"}`
- `vjoy_order` -> `{"devices": [{"eliteIndex": 0, "vjoy": 1, "confirmed": bool}]}`; `set_vjoy_order {"devices": [...]}`
- `changes {"linked": <linkedBindings json>}` -> `{"changed": [{"command", "name", "now", "was", "binding": <binding request with replace true>}]}`
Tables: Elite key names -> scan codes (checked against `Help.txt`, a test per name; names with no counterpart listed); command ids -> area, group, order, shown name (from EliteIntel's ActionCatalog, GPL-3.0, once the user allows the download; until then the table file exists with the format and the commands of the game's own preset files, grouped as "Other").

## 7. Tests (each agent writes its own; nothing runs cargo until the batch build)
- Every new test says in the report why it fails on the old code.
- Tests never touch the real data folder, the real plugins folders or the real Elite folder (temp USERPROFILE; `GREMLIN_TESTS=1`).
- EXAMPLE's DLL is the test plugin: methods `echo`, `list_commands` (3 fixed commands), `make_binding` (a keyboard binding), and in test mode only `sleep {ms}` (for the timeout test).
- The end-to-end window test (after the merge): start the program in test mode with `GREMLIN_TEST_PLUGINS=1`, a temp plugins folder holding the example plugin and the Elite plugin with a fake Elite folder; turn on, open, map a command, Undo, save, reload, check the link.

## 8. Rules every agent follows
CLAUDE.md change control, working standard rules 2, 3 and 5, temporary-code rule (none expected), no artifacts, `Spec:` lines (`Spec: 15-plugins S..` / `05 S185` etc.), SPDX `GPL-3.0-only` in every new `.rs` and `Cargo.toml`, `unsafe` only in `drivers`/`os_win`/`ui_shim` with `// SAFETY:`, threads only through `core::threads`, time through `Clock`, no `unwrap`/`expect`, no `println!`. Never run `find`, `ls -R`, `grep -r`, `du` or `tree` from `/`, `/dev`, `/proc`, `/cygdrive` or a whole drive (it blue-screens this PC through vJoy). Files stay on E:.

## Note (2026-12-19, F DOCS)
Step 2 and the gripes were approved the same day and are specified on page 15 S22-S29; the build contract for them is `gripes/CONTRACT.md`. Anything above that says step 2 waits for the in-game checks, "Read only" or "Elite must be closed" is replaced by D-PLUGINS-GRIPES-1, D-PLUGINS-STEP2-MAIN-WINDOW and D-PLUGINS-WRITE-OWN-FILE.
