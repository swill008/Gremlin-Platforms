# Program plugins (add support for another program)

**Approved 2026-12-19 (user: "approve as recommended", D-PROGRAM-PLUGINS).** Step 1 (S1-S21) is built to `claude/plans/2026-12-19-program-plugins/CONTRACT.md`; step 2 (S22-S27, shared keybinds) is specified but **not built**, it waits for the in-game checks with the user. Written from `SPEC.md`, `DESIGN.md`, `STUDY.md` and the code study in that folder. Sections 2-7 and 11 are written from the contract; they are checked against the code at the merge (until then they name what the contract says will exist).

## 1. Purpose

A program plugin adds support for one other program (a game) to Gremlin. The first is **Elite Dangerous: Commands**: it reads the game's keybinds and, for each game command, lets the user press a control and have Gremlin add the binding that sends the game's key, or the vJoy button, hat direction or half axis the game expects. A plugin is a folder holding a DLL with a small public C interface (JSON in and out), its window's QML files and a manifest. It is not an action and not a script: actions stay built in (01 S13). A plugin never changes the profile itself; it hands Gremlin a request.

## 2. Files

Written from the contract (`claude/plans/2026-12-19-program-plugins/CONTRACT.md` section 1); checked against the code at the merge.

| File or folder | What it is |
|---|---|
| `native/crates/drivers/src/plugin_dll.rs` | `PluginDll`: loads a plugin DLL with `libloading` (the only `unsafe`), checks the interface version, one call at a time, never unloads during a call; refused in test mode unless `GREMLIN_TEST_PLUGINS=1` and the DLL is under `GREMLIN_TEST_PLUGINS_DIR`. The `mod` line is in `native/crates/drivers/src/lib.rs`. |
| `native/crates/drivers/tests/plugin_abi.rs` | Tests the C interface against its golden file. |
| `native/plugin_abi/` (`gremlin_plugin.h`, `plugin_abi.json`) | The C header (four functions: interface version, call, free, shutdown) and its golden description. |
| `native/crates/core/src/plugins/` (`mod.rs`, `manifest.rs`, `state.rs`, `protocol.rs`, `bindings.rs`, `tests.rs`) | The Qt-free owner: `PluginLibrary` trait, `Manifest`, `discover`, `StateFile` (on only while the DLL hash matches), the in-call marker, the request and reply types, the binding request. The `mod` line is in `native/crates/core/src/lib.rs`. |
| `native/crates/core/src/data_folder.rs` | `plugins_dir`; the plugins folder is created at start (01 S124). |
| `native/crates/app/src/plugin_host/` | The host: one thread per plugin with the call time limit, the crash marker, applying binding requests through the profile's owner, Undo, the menu list. Wired in `native/crates/app/src/shell/program.rs` and `native/crates/app/src/main.rs`. |
| `native/crates/app/src/plugin_host/` files | `mod.rs` (`PluginHost`, the `Loader` and `HostWorld` traits, `PortImpl`), `worker.rs` (one thread per plugin), `apply.rs` (binding requests, Undo, linked bindings), `program.rs` (feature qt: the real loader, History, Recycle Bin, message line, window, claims, `install()`), `tests.rs`. `native/crates/app/src/mapper_wiring.rs` gives the host the Auto Mapping Tool's claim writer (`claim_world()`), so a plugin's binding ticks its vJoy output through the same owner. |
| `native/crates/ui/src/plugins_model.rs`, `native/crates/ui/src/plugin_bridge.rs`, `native/crates/ui/src/plugins_port.rs`, `native/crates/ui/src/plugin_bridge.cpp`, `native/crates/ui/include/gremlin_ui_plugin_bridge.h` | `PluginsModel` (the Plugins window's list), `PluginBridge` (the `plugin` object a plugin's window sees, made by the C++ factory that sets its `pluginId`) and the Qt-free port between them and the host; registered in `native/crates/ui/build.rs` and `native/crates/ui/src/lib.rs`. The shim functions `engine_open_plugin_window` and `file_move_to_trash` are in `native/crates/ui_shim/src/app.cpp`, `native/crates/ui_shim/src/app_ffi.rs` and `native/crates/ui_shim/include/gremlin_app_shim.h`. |
| `qml/WindowPlugins.qml`, `qml/HelpMark.qml`, `qml/FoldingList.qml` | The Plugins window, the one "?" and the folding list. `qml/main_commands.js` (`plugins.window`), `qml/Main.qml` (the Plugins menu, `openPlugin`, API owner filter) and `qml/SectionHeading.qml` (optional `help`) are changed. |
| `theme/Gremlin/Shared/` (`qmldir`) | The shared pieces a plugin's QML may import (`import Gremlin.Shared`). |
| `native/crates/plugin_elite/` | The Elite Dangerous plugin, a `cdylib`: reads Elite's keybinds files, the key-name and command tables, makes binding requests. |
| `plugins/elite-dangerous/` (`plugin.json`, `data/`, `ui/`) | Its manifest, tables and the Commands window's QML. |
| `tools/elite_catalog_to_table.py` | Turns EliteIntel's `ActionCatalog.json` (downloaded by hand, 2026-12-19, with the user's OK) into our table (S14). |
| `native/crates/plugin_example/` | The example plugin, a `cdylib`, also the test plugin (methods `echo`, `list_commands`, `make_binding`, and in test mode `sleep`). |
| `plugins/example/` (`plugin.json`, QML) | The example's manifest and window; installed inside the plugins folder and off (spec part D, 5a). |
| `docs/plugins/guide.md` | The guide for other makers (S12). |
| `tools/package_native.py`, `tools/package/`, `installer/gremlin_platforms.iss` | Packaging: the shipped plugins go to `<program folder>\plugins\<id>\`. |
| `native/crates/actions/src/map_to_vjoy.rs`, `native/crates/actions/src/gmap_write/map_to_vjoy.rs` | Map to vJoy: a hat direction and half an axis from a button (05 S185, S186, 06 S195). |
| `native/crates/actions/src/validity.rs` (the per-action rules: `root`, `map_to_vjoy`), `native/crates/actions/src/gmap_write/root.rs`, `native/crates/core/src/device_zip.rs` | The link (`plugin-command`) and the two new Map to vJoy properties kept by every road (S10). |
| `native/crates/app/tests/window_audit.rs` | The new command `plugins.window` in the window audit. |
| `qml/help/plugins.js` | Help chapter **Plugins** (listed in `qml/help/index.js`). |

## 3. What it owns

| Data | Owner | Written by | Read by |
|---|---|---|---|
| The manifest `plugin.json` (S1, S4) | `gremlin_core::plugins::manifest` | the plugin's maker | the Plugins window, the loader |
| Which plugins are on (S5) | `<data folder>\plugins\plugins-state.json`, `gremlin_core::plugins::StateFile` | Enable / Disable (atomic write); a changed DLL hash turns a plugin off | the host at start |
| The in-call marker (S7) | `<data folder>\plugins\<id>.in-call` | the host before each call, removed after | the next start (`crashed_at_last_run`) |
| A plugin's own data (S2) | `<data folder>\plugins\<id>\data\` | the plugin | the plugin |
| The plugins folder (S2) | the setting `global/files/plugins-folder` | Options › Folders | the host at the next start |
| The link on a binding (S10) | a property `plugin-command` (`<plugin id>:<command id>`) on the binding's root action | the host when it applies a binding request | `linkedBindings()`, the plugin's "changed" check (S20) |
| Elite's tables (S14, S21) | `plugins/elite-dangerous/data/` | the build | `plugin_elite` |

## 4. Entry points

| Entry | Where | What runs |
|---|---|---|
| **Plugins › Plugins…** (S3) | command `plugins.window` | opens `WindowPlugins.qml` |
| **Plugins › <plugin>** (S3) | commands `plugin.open.<id>`, owner `plugins` | `PluginsModel.open(id)` opens the plugin's window |
| Enable / Disable / Remove (S4, S5) | `PluginsModel` | the question, the state file, History (S5) |
| Program start | `shell/program.rs` | creates the plugins folder, finds plugins, turns off those with a crash marker (S7), starts the plugins that are on |
| A plugin window's `plugin.call(...)` (S7, S8) | `PluginBridge` | one request on the plugin's thread, bounded by `timeout_ms` |
| `previewBindings` / `addBindings` / `undo` (S9) | `PluginBridge` → the host | the profile's own owner makes (or takes back) the bindings |

## 5. Talks to

| Who | How | What |
|---|---|---|
| Profile and Device Bindings (pages 04, 05) | the profile's normal owner | binding requests become Map to Keyboard / Map to vJoy actions; refused while the profile runs |
| Map to vJoy (05 S185, S186) | the binding request's `map-to-vjoy` actions | hat direction, half axis, buttons |
| vJoy output module (03) | the host ticks a needed vJoy output and says so (S16) | claims |
| History (08 S12b) | History's normal path | plugin on / off, titled with the plugin's name (01 S34) |
| Menu command list (01 S65, 13 S5) | `qml/main_commands.js`, `Commands.defineAll` | Plugins menu, API, palette |
| Options › Folders (01 S124) | the `plugins-folder` setting | the folder |
| Library, Export / Import Device, Search (pages 10, 08, 01) | none by design | a binding with a link is an ordinary binding there (S10, S13) |
| Drivers (page 03, 06) | `drivers::PluginDll` only | no plugin touches vJoy, ViGEm or hardware itself |

## 6. Threads and timers

| Thread | Started by | Does | Ends |
|---|---|---|---|
| One thread per loaded plugin | the host through `core::threads` | runs that plugin's calls one at a time; a call over `timeout_ms` (default 2000, at most 30000) is reported and the program carries on | Disable, Remove, or quit (`stop`, then shutdown) |

No call runs on the Qt thread.

## 7. Rule breaks

`unsafe` only in `drivers` (loading the DLL, with `// SAFETY:` notes). Gremlin never frees plugin memory itself. A plugin is a program that can do anything the user can; the guide never promises a sandbox (S12). Plugins never touch the profile, the vJoy driver or hardware directly. Layer rule kept.

## 8. Behaviour spec

### The plugin system (step 1)

- **S1** **What a plugin is.** A program plugin adds support for one other program (a game) to Gremlin. It is a folder in the plugins folder holding a DLL with a small public C interface (JSON in and out), its window's QML files, and a manifest (name, version, maker, interface version, what it can do, which files it reads). One plugin per program. A program plugin is not an action and not a script: actions stay built in (01 S13). [user 2026-12-19, answers 1-2, STUDY.md]
- **S2** **The plugins folder.** `<data folder>\plugins`, created at start, with a row **Plugins** in Options › Folders like the other folders; a change takes effect on the next start (01 S124, S125). Each plugin keeps its own data (imported keybinds, its settings) in its own folder inside it. [lead decision, reported; D-PROGRAM-PLUGINS]
- **S3** **The Plugins menu.** A top-level **Plugins** menu between Tools and Debug: **Plugins…** (the Plugins window), then one item per plugin that is on, which opens that plugin's window. Menus, shortcuts and the palette still come from the one command list (01 S65). [user 2026-12-19, design section 1]
- **S4** **The Plugins window** (drawing 1) lists every plugin found with name, version, maker and state: **On**, **Off** or **Needs update**. The details of the picked plugin say what it can do and which files it reads. Buttons: Open, Enable / Disable, Open Plugins Folder, Remove…. [wording changed 2026-12-19, D-PLUGINS-ENABLE-WORD: was Turn On / Turn Off] Remove asks first and deletes the plugin's folder to the Recycle Bin. [user 2026-12-19, "the windows look ok"]
- **S5** **Off until enabled.** Every plugin is off when it is first found. **Enable** asks first (drawing 2): the question is **Enable “<name>”?** with the button **Enable**: a plugin is a program that can do anything the user can; the question names the plugin, its maker, version and DLL file; **Cancel** is the main button. When a plugin's DLL changes (its hash), it is off again and asks again. Enabling and disabling go into History ("Plugin <name> enabled" / "disabled", 01 S34). The state shown stays **On** / **Off**. [wording changed 2026-12-19, D-PLUGINS-ENABLE-WORD] [user 2026-12-19, answer 2; History: part D, 3a]
- **S6** **Interface version.** A plugin made for another interface version is not loaded and shows **Needs update** with the version it needs and the one Gremlin has. [design section 1]
- **S7** **A plugin can't stop Gremlin.** Each plugin runs its calls on its own thread with a time limit; a call over its limit is reported in the plugin's window and the log, and the program carries on. Before each call Gremlin writes a marker; a plugin that was in a call when Gremlin crashed is off at the next start, and Gremlin says so once in the message line. Tests and test mode never load a plugin from the real plugins folder (the real-mode guard). [design section 1; code study risk 1]
- **S8** **The plugin's window** is drawn by Gremlin from the plugin's QML, in its own context that sees only the plugin's bridge object and the shared pieces Gremlin offers plugins (buttons, fields, the amber box, cards, pills, the "?", the folding list). A plugin's QML that fails to load shows a message in the window naming the file and line, not only the log. It opens where tool windows open, remembers its place and closes with Esc. [design sections 1 and 5; code study "What has to be built"]
- **S9** **A plugin never changes the profile itself.** It hands Gremlin a request (add this binding); Gremlin makes the binding through the profile's normal owner, refuses while the profile runs, and the plugin's window offers **Undo** for its last changes. History shows the changes with the next Save Profile, as for any edit. [design section 1; code study correction 1]
- **S10** **The link.** A binding made from a plugin keeps which plugin and which game command it came from (a property on the binding's root action holding the plugin id and the command id). It is plain data: load, save, Undo, Export / Import Device, the Library's Copy, Swap and configurations all keep it; nothing in the program reads a game's meaning into it. A turned-off or removed plugin leaves its bindings working; they are ordinary bindings. [code study correction 2; lead decision, reported]
- **S11** **The look** of every plugin window Gremlin makes, and the rule in the guide for other makers: sections with a heading, space and one job; one line per row; a **?** on each section heading (one to three short sentences: what the section is for and what to do) and on rows with something to explain; what the user must know stays on the screen; in a small window or at a large UI scale the sections stack and scroll, nothing shrinks. The "?" is one shared piece over the program's one tooltip. [user 2026-12-19, STUDY.md "Room and help", "The question mark"]
- **S12** **For other makers.** A guide (the C interface, the manifest, the QML pieces a plugin may use, the look of S11, what a plugin must not do) and an example plugin with its source. The guide never promises a sandbox. [design section 1]
- **S13** **Organised by device, never by game.** A plugin is a way to make bindings: it adds no game fields to profiles, the Library or Search, and nothing in the program is sorted or tagged by game. [part D, 1a]

### Elite Dangerous: Commands (step 1)

- **S14** **What it reads.** Elite's `StartPreset.4.start` names one keybinds file per area (General, Ship, SRV, On Foot); each area's commands are read from its own file, which may be one of the game's own files. The Elite folder is a setting of the plugin, the standard folder at first; tests give it a fake folder and the real one is refused in test mode. Read only in step 1. [STUDY.md; code study; part D, 4a]
- **S15** **The Commands page** (drawings 3, 4): tabs General, Ship, SRV, On Foot; inside each, Elite's own groups in Elite's order, folding. A closed group shows its count and what is in it. Open at first: the groups with something to do. Find opens the groups with a match. Open All, Close All. Each command shows what it is bound to in Elite. Rows about 48 dp, the headings stay while scrolling, only the visible rows are made. [user 2026-12-19, STUDY.md "Long lists"]
- **S16** **Map to Control.** The user picks a command, presses a control (refused while the profile runs: the press would also do what it is bound to), and presses **Map to Control**. Gremlin adds, in the chosen mode, a Map to Keyboard (with its modifier keys first) or a Map to vJoy (with a second Map to vJoy for the modifier button), under "What will be added". If that vJoy output isn't ticked in the vJoy output module, Gremlin ticks it and says so there. The binding's Note is the command's name; the user can change it. [design section 2; user 2026-12-19, answer 2a]
- **S17** **What can be offered.** A command on a key, a mouse button, a vJoy button, a vJoy hat direction (05 S185) or one half of a vJoy axis (05 S186) is offered. A command bound only to a physical stick, to an axis movement Gremlin can't send, or to nothing, is shown with the reason behind its "?", not offered. [design section 2; user 2026-12-19, answer 1b and "include the half axis command too"]
- **S18** **A control that already does something** shows what it does and asks: add beside it, or replace it. [user 2026-12-19, answer 4]
- **S19** **vJoy Order…** The user confirms once, by pressing a control on each, which of Elite's vJoy numbers is which vJoy device; the plugin warns when the vJoy devices change. [design section 2; code study risk 3]
- **S20** **When Elite's file changes,** the plugin lists the bindings it made that no longer match the game's keys and offers to update them; nothing changes until the user says so. [user 2026-12-19, answer 6]
- **S21** **Key names.** Elite's key names are places on the keyboard, sent as scan codes; the table is checked against Elite's `Help.txt`, with a test for every name; names with no counterpart are shown as such. [code study risk 4]

### Shared keybinds (step 2, specified now, not built; built after the in-game checks)

- **S22** **Keybinds.** The word is keybinds, never scheme. The plugin keeps the game's own and imported keybinds (name, from whom, date, note); one is **Active**. [STUDY.md "Shared keybinds"] (step 2, not built)
- **S23** **Import Keybinds…** opens **Choose your controls** (drawings 6, 7), which can be left and finished later: each device in the file with its number of commands and which of the user's devices it goes to (chosen for the user only when it is the same model; keyboard and mouse need none; vJoy in somebody's file is "their own remapping"); area tabs with their number of differences and "Use Alex's keybinds for Ship"; rows Command, Now, theirs, Your control. A command the user mapped before keeps its control; the others: press one, take the recommendation, or skip. [user 2026-12-19, answers 9-12] (step 2, not built)
- **S24** **Recommendations** ("Recommended: Button 12"), only for the chosen stick, from the profile's other modes, other profiles, the Library's configurations of the stick, other imported keybinds with the same stick, and bindings made by hand; most often found first, then newest; the "?" says how it was found. A control taken in the same area is tagged **Used in Ship** and isn't taken by Use All. Only files on this PC are read. [user 2026-12-19, answer 11; code study correction 6] (step 2, not built)
- **S25** **Compare** (drawing 5) is laid out as the Device Library's: Compare with, Only what's different, Changed / Added / Removed. [user 2026-12-19] (step 2, not built)
- **S26** **Make Active** (drawing 8) shows what changes in the open profile and asks what to do in Elite: add the file and switch Elite to it; only add the file; change nothing; the amber "Before you make it active" box says the consequences, and commands without a control are listed, not a hindrance. [user 2026-12-19, answers 7, 8, 10] (step 2, not built)
- **S27** **Writing to Elite** happens only by Make Active, after the warning: Elite must be closed; a copy of its keybinds folder is kept first; the user's files are never changed; the added file gets its own name inside and outside; each stick that isn't here becomes one of our vJoy devices with the same button, hat and axis, and a control chosen in two areas gets the same vJoy button in both; Undo takes the file and the switch back, and it is one History entry of its own. [user 2026-12-19, answer 7; code study correction 1] (step 2, not built)

## 9. Questions for the user

None open. Part D of the spec (five choices) was answered "approve as recommended" on 2026-12-19: 1a, 2a, 2b, 3a, 4a, 5a.

## 10. Known gaps

- PLG-CATALOGUE (2026-12-19, closed 2026-12-19): the table of Elite command ids, groups and shown names (`plugins/elite-dangerous/data/commands.json`, 422 commands in 35 groups) is made by `tools/elite_catalog_to_table.py` from EliteIntel's `ActionCatalog.json` (GPL-3.0; downloaded with the user's OK, file of commit eea09fe9eaf0, generated 2026-05-10). Its data comes from ED:Bindings by ghorsey (MIT); the licence is in `licenses/edbindings.txt`.
- PLG-INGAME (2026-12-19, open): the in-game checks (Elite reading a binding Gremlin made, vJoy button, hat and half axis, modifier keys, vJoy Order) have not been done; they are the user's, at the PC.
- PLG-STEP2 (2026-12-19, open, planned): S22-S27 (shared keybinds) are specified, not built. They wait for the in-game checks.
- PLG-HELPTXT (2026-12-19, open): S21's key table (`plugins/elite-dangerous/data/keys.json`) is written from DirectInput's key codes and tested name by name against a hand-written list, not yet against the game's own `Help.txt` (not in the repo; the user's game folder is never read by tests). Check it once against `Help.txt`, and a non-US keyboard layout.
- PLG-AREA-GUESS (2026-12-19, open, lead's small decision, reported): a command not in the table (since PLG-CATALOGUE closed, only one a later game version adds) gets its tab from its id (`Humanoid` On Foot, `Buggy` SRV, some camera, map and interface names General, the rest Ship); some may land in the wrong tab.
- PLG-TURN-ON-LOOK (2026-12-19, open; wording changed to Enable 2026-12-19, the look still open): the Enable question uses the program's one question box (red frame, Cancel focused); drawing 2 has an amber "A plugin is a program" box and a blue Cancel. To show the user both.
- PLG-PANE-CHECK (2026-12-19, closed 2026-12-19, commit e4f863ba7): a plugin's add is refused while any live page's action pane has unsaved edits: `control_layout_model.rs` installs `plugins_port::install_pane_check` over the weak registry of live page drivers in `binding_pages/qt_base.rs` (`register_live`, `any_pane_has_edits`, `LayoutDriver::pane_has_edits`).
- PLG-HAT-PRESS (2026-12-19, closed 2026-12-19, commit e4f863ba7): the shared listener's `Heard` keeps the hat direction (`direction`, set in `relay.rs` `heard_of`, not part of its equality); `plugin_bridge.rs` puts it in `controlPressed` as `"direction"` (north ... north-west) for a hat.
- PLG-RUNNING (2026-12-19, closed 2026-12-19, commit e4f863ba7): the Run's own start/stop hook (`main_window.rs` `program_run_watch`, the one owner) tells `PortEvent::RunningChanged`, so the bridge's `profileRunning` signals on start and stop; no polling.
- PLG-MODE (2026-12-19, open): with no mode in the request, the binding goes into the profile's first mode, not the mode Device Bindings shows (no program-wide owner of the shown mode yet); the Elite window passes its mode picker's choice.
- PLG-GEN-BRIDGE (2026-12-19, note): the Map to vJoy editor's two new fields are written by hand beside the generated block in `native/crates/ui/src/action_editor_models.rs` (the generator reads the frozen Python model, a test reference); running `gen_bridge.py` again would drop them.

## 11. Size and test coverage

Written from the contract (CONTRACT.md section 7); checked against the code at the merge. Each agent writes its own tests; nothing ran under cargo before the batch build.

- `drivers/tests/plugin_abi.rs`: the C interface against its golden file; the loader's refusals (real-mode guard, wrong interface version, a call that times out).
- `core/src/plugins/tests.rs`: manifest rules (id `[a-z0-9-]{1,40}`), the state file (on only while the hash matches), the in-call marker, the protocol and binding request types.
- The example plugin is the test plugin: `echo`, `list_commands` (3 fixed commands), `make_binding`, and `sleep` in test mode (the timeout test).
- Elite: key-name table against `Help.txt` (a test for every name), area files read from a fake Elite folder, `list_commands`, `make_binding`.
- The link (S10): survives load, save, Undo, Export / Import Device, the Library's Copy, Swap and configurations.
- Map to vJoy: hat direction, diagonals, half axis, release on stop and mode change (05 S185, S186, 06 S195).
- End to end (after the merge): the program in test mode with `GREMLIN_TEST_PLUGINS=1`, a temporary plugins folder holding the example and Elite plugins and a fake Elite folder: enable, open, map a command, Undo, save, reload, check the link.
- Guards: `HelpMark` is the one "?"; `plugins.window` is in the window audit; the program-map and `Spec:` guards cover `plugins/`.

## 12. Review

| Decision | Summary |
|---|---|
| D-PROGRAM-PLUGINS (2026-12-19, user: "approve as recommended") | Program plugins as on this page: a DLL with a C interface and a QML window, anyone's plugins, off until turned on, two steps (step 1 Commands, step 2 shared keybinds). Part D: 1a no game fields in profiles, the Library or Search (S13); 2a, 2b the Map to vJoy details (05 S185, S186); 3a History for turning a plugin on or off (S5); 4a the Elite folder is a plugin setting (S14); 5a the example plugin ships inside the plugins folder, off (S12). |
| D-PLUGINS-ENABLE-WORD (2026-12-19, user: "Ok, so suggest the new wording to use", then "ok, thats approved") | A plugin is **enabled** / **disabled**, not turned on / off: buttons **Enable** / **Disable**, the question **Enable “<name>”?** with "Enable it only if you trust where it came from." and the button **Enable**, the program's messages and History ("Plugin <name> enabled"). The state shown stays **On** / **Off** (lead's small decision, reported). S4, S5. |
| D-VJOY-BUTTON-HAT-AXIS (2026-12-19, user: "approve as recommended", "include the half axis command too") | Map to vJoy presses a hat direction and holds half an axis from a button (05 S185, S186; 06 S195). |
| Lead decisions, reported (2026-12-19) | The loader lives in `drivers`; plugin state is its own file `plugins-state.json`; a plugin's data is in its own folder; shipped plugins are in `<program folder>\plugins\<id>\`, the user's in `<data folder>\plugins\<id>\` (the same id twice: the shipped one is used and the Plugins window says so); each plugin has a `plugin.json`; a turned-off or removed plugin leaves its bindings working; the "?" on a section may hold up to three short sentences (writing guide). |
