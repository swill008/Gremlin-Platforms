# Build contract: plugins gripe list 2 (items 1-16), 2026-12-19 evening

Approved: "the list is done, build it". Items, user's words, answers: `claude/audits/2026-12-19-plugins-gripes-2/README.md`; `ANSWERS.md` beside this file; pictures `../gripes/pictures/g2-*.png`. Studies beside this file: `study-host.md`, `study-plugin.md`, `study-qml.md` — read the one for your area first. The first batch's contract (`../gripes/CONTRACT.md`) still names the existing calls.

Base: `plugins/base` at the commit of this file. Each agent: own worktree `E:\RustBuild\wt\h-<name>`, branch `h/<name>`, commit there, no cargo (batch build by the lead).

## Owners (one owner per file)

| Agent | Model | Owns |
|---|---|---|
| P1 PLUGCORE | Sonnet | `plugin_elite/src/{binds,dispatch,lib,hardware}.rs`, new `moves.rs`, tests `tests/{plugin_methods,keybinds}.rs`, new `tests/hardware_moves.rs`, `tests/common/*`, fixtures |
| P2 PLUGMORE | Sonnet | new `plugin_elite/src/{device_check,snapshots,conflicts}.rs`, `in_use.rs`, `settings.rs` (watch + last tab keys), new tests `tests/{device_check,snapshots,conflicts}.rs` |
| H1 HOSTRUN | Opus | `app/src/plugin_host/{worker,mod,program}.rs`, new `app/src/plugin_host/{watch,events}.rs`, `plugin_host/tests.rs`, `core/src/plugins/manifest.rs` (`watch`, `tickSeconds`, `events`), `app/src/shell/program.rs` (device change hook only), `app/src/plugin_host/files.rs` (re-baseline the watch after its own writes) |
| H2 HOSTUI | Sonnet | `ui/src/{plugin_bridge,plugins_port,plugins_model}.rs`, `ui/src/plugin_bridge.cpp` + header if needed, new `app/src/plugin_host/notices.rs`, Health's plugins part (`app/src/main_health*` / `core/src/health*` owner as the study names), `qml/Main.qml` (footer notice line only), `qml/WindowPlugins.qml` (item 3) |
| Q1 ELITEQML | Sonnet | `plugins/elite-dangerous/ui/Main.qml`, `plugins/elite-dangerous/plugin.json` |
| Q2 PIECES | Sonnet | `plugins/elite-dangerous/ui/{HardwareSection,CompareView}.qml`, new `{MissingDevices,SnapshotList,ConflictsView}.qml`, `theme/Gremlin/Shared/qmldir` + `FilePicker` made usable by plugins (item 13), `native/crates/app/tests/plugins_qml_guard.rs` |
| F2 DOCS | Sonnet | `claude/program-map/15-plugins.md`, `01-app-shell.md` (notices line, Health plugins part), map README, `claude/decisions.md`, `claude/glossary.md` ("Not bound" for game commands), `qml/help/plugins.js`, `docs/plugins/guide.md` (watch, tickSeconds, events, notices, pickFile/FilePicker), `release-notes/DRAFT-next.md` |
| T2 TESTS | Sonnet | `test/parity_ui/test_plugins_window.py` |

The lead owns this contract, merges, the batch build, timings, handover, to-do.

## Shared names and shapes

Plugin methods (P1 registers all in dispatch.rs; P2 implements its own in its modules with these signatures: `pub fn handle(plugin: &mut Plugin, args: &Value) -> Result<Value, PluginError>` per method, named `device_check::run`, `snapshots::{tick, list, restore_plan}`, `conflicts::run`):
- `list_commands` rows add `keyboard` and `controller` cells: `{possible: bool, items: [{slot, device, control, text}]}`; `possible:false` -> blank; possible and no items -> "—". Device named once per cell ("vJoy 1", control "Button 4 + Button 12"). Mouse goes in `controller`. Imported keybinds: items carry `theirs` and `mine` texts. (item 1; binds.rs keeps each command's shape: axis commands have no keyboard.)
- `areas` adds `unbound` per area (item 7).
- `hardware {keybinds, devices}` works for own keybinds too: devices `[{key, name, kind, vid, pid, commands, perArea, target, default, isDefault}]` (items 5, 12).
- `move_plan {keybinds, moves:[{from, to}], devices}` -> `{files, label, check:{moved, missing:[...], cleared}, text}` for own keybinds (moves.rs; never empties unmoved devices) (item 12).
- `device_check {keybinds, devices}` -> `{missing:[{name, vid, pid, perArea}], log:[{raw, plain}]}` (item 8; BindingLoadingErrors.log in the Bindings folder; unknown lines kept raw).
- `tick {}` and `files_changed {paths}` -> `{changed: bool, snapshot?: name, notices?: [{level, text}]}`; `snapshots {}` -> `{items:[{name, when, files}]}`; `restore_plan {name}` -> file plan (item 9; keep last 30 in the plugin data folder; a file with a hash the plugin planned is "ours").
- `conflicts {keybinds, devices}` -> `{pairs:[{control, a:{command,name,area}, b:{...}, expected: bool}]}` (item 10).
- `get_settings`/`set_settings` gain `watch` (default true) and `lastTab`; a save-only call `save_settings {watch?, lastTab?}` that doesn't reload.

Host (H1) — plugin interface unchanged (one-way): host pushes calls on the worker:
- manifest keys: `watch: ["%LOCALAPPDATA%\\...\\Bindings"]` (folders), `tickSeconds: N`, `events: ["running","devices","profile"]`.
- `Worker::push(method, args)`: queued, coalesced, not counted as busy, bounded by `timeoutMs`; runs for enabled plugins even with the window closed.
- folder watch: poll name/size/mtime every 2 s on one `clock.call_every` thread, two-poll debounce, sends `files_changed {paths}`; files.rs re-baselines after its own writes; test mode only under the test folder.
- tick: every `tickSeconds` when the queue is empty -> `tick {}`.
- events -> `event {kind:"running", running}` / `{kind:"devices", plugged:[...], unplugged:[...]}` / `{kind:"profile"}`.
- A reply's `notices: [{level:"info"|"warning", text}]` goes to H2's notices store.

Host UI (H2):
- notices store `notices::add(plugin_id, level, text)`, `notices::list()`, `notices::dismiss(id)`; `PortEvent::NoticesChanged`; footer line in Main.qml (newest, with the plugin's name; click opens Health); Health "Plugins" part listing them with Dismiss; not counted in the red number (pending the user's answer; one switch).
- bridge: `plugin.openPath(path) -> {ok,text}` (existing folders only), `plugin.pathExists(path) -> bool`, `plugin.saveNotice(level,text)` not needed (notices come from replies).
- file picker: Q2 makes `FilePicker` usable from plugin QML (Gremlin.Shared); if that's impossible, H2 adds `plugin.pickFile(title, filters) -> path`.

QML (Q1 Main.qml; Q2 pieces): items 1, 2, 4, 6, 7, 9 (setting "Watch Elite's keybinds in the background", Snapshots with Restore), 10 (Conflicts tab), 12, 13 per `study-qml.md`. Pieces: `MissingDevices { missing; log }`, `SnapshotList { items; signal restore(string name) }`, `ConflictsView { pairs; signal goTo(string commandId); signal change(string commandId) }`, `HardwareSection { devices; myDevices; own: bool; signal swapChosen(key, swap); signal resetToDefault(); signal apply() }`, `CompareView { result; emptyText }`.

## Rules (pass on)
Change control (page 15 / 01 updated by F2; `Spec:` line on every program commit); no temporary code without TMP-n; delete code made unused; tests fail on the old code (say why); gremlin threads, bounded waits, program clock; no cargo; never `find`/`ls -R`/`grep -r`/`du`/`tree` from a root (vJoy blue screen); files on E:; log through `tools/agent_log.py <NAME>`; no artifacts; never "scheme"; report start/end time.
