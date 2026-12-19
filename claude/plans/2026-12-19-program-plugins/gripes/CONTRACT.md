# Build contract: plugins gripes 1-11 + step 2 + Rebind in Elite (2026-12-19)

Approved by the user: the gripe list (`claude/audits/2026-12-19-plugins-gripes/README.md`), the answers (`ANSWERS.md` beside this file), "do all of the plan", "as long as you have a backup its fine". Pictures: `pictures/` beside this file. Studies: `study-*.md` beside this file; research: `claude/audits/2026-12-19-plugins-gripes/research/`. Read the study for your area before writing code.

Base: branch `plugins/base` at the commit this file is in. Each agent works in its own worktree `E:\RustBuild\wt\g-<name>` on branch `g/<name>`, commits there, and does NOT run cargo (batch build by the lead). Python/QML tests that need no build may be run.

## What is being built (summary)

| # | What | Where it shows |
|---|---|---|
| G1 | Plugins window: Open button says **Settings** | WindowPlugins.qml |
| G2 | Plugins window details: one box per section, text wraps inside, heading line kept; no box per line, no "…" | WindowPlugins.qml (a plugin-window-only text card; LibraryCard untouched) |
| G3 | Game detection: every Steam library (libraryfolders.vdf, old and new form), Epic manifests, Frontier launcher folders + uninstall key, `%LOCALAPPDATA%\Frontier_Developments\Products`; a folder counts only when some `Products\*\ControlSchemes` exists; **Game folder** setting: a typed folder wins; empty shows the detected folder greyed with where it was found | plugin_elite `game_folder.rs`, settings; Elite window |
| G4 | "Elite folder" is named **Elite's Bindings folder** | Elite window |
| G5 | Header chip: green **Folder found** only when the read worked, else amber **Folder not found**, the reason in the error box | Elite window |
| G6 | After a failed read: list and counts cleared, list shows **Bindings Not Found** | Elite window |
| G7 | vJoy Order **Check**: hear a moved control, follow its bindings in the open profile (the window's Mode) to the Map to vJoy devices; replies "This control sends to vJoy device 2, not vJoy device 1." + **Use vJoy device 2** / press another; "This control doesn't send to a vJoy device in this profile."; "This control sends to vJoy devices 1 and 2. Pick one:" | host `controlTargets`, bridge, Elite window |
| G8 | Right-click menus. Command row: Map to Control… / **Bind Control…**, Find uses…, Go to Binding (mapped), Remove Binding (mapped), Copy Name, Copy Key, **Rebind in Elite…**, **Undo**. Group heading: Open All, Close All, Close Other Groups. Plugins list: Settings, Enable/Disable, Open Plugin's Folder, Remove…. Popup for any press: **Press a control…** / **Esc to cancel** (Esc closes, as every popup). No Send Once. | Elite window, WindowPlugins.qml, bridge, host |
| G9 | Map to Control's press button says **Press to Bind Control**; Rebind's says **Press to Rebind Key** | Elite window |
| G10 | Tags: none when it can be mapped; green **Mapped**; grey **Not offered** with "?" | Elite window |
| G11 | vJoy Order rows grouped on the left; button **Check** + "?" "Move a control that sends to this vJoy device. Gremlin checks it matches the order Elite expects." | Elite window |
| U7 | Any control or vJoy button already used: amber box "Button 5 is already used by Cargo Scoop in Ship." with **Use Anyway**, **Change Mine**, **Change <command>** (Map to Control, Rebind, imported rows). Picture `7-in-use.png` | Elite window, plugin `in_use` |
| S22 | Keybinds store: the game's own (read live) + imported (kept byte for byte in the plugin's data folder, `index.json`); one **Active** (what StartPreset.4.start says) | plugin `store.rs` |
| S23' | Import in the MAIN window (no separate screen): top **Keybinds** bar (picker, **Import Keybinds…**, **Make Active**, "Active in Elite: …"); right under it, for imported keybinds only, **Their hardware** (step 1): one line per device in their file, command count, drop-down of the user's devices or "Nothing: leave these empty"; keyboard needs none; their vJoy stays vJoy. Global swap (every command, every area, button for button). Same model chosen automatically. The command list shows **theirs → mine**; a row is changed with Press to Bind Control (exceptions). Picture `6c-swap-in-main-window.png` with the hardware section moved to the top | plugin `import.rs`, `hardware.rs`; Elite window |
| S24 | Recommendations (the chosen stick only) from the profile's other modes, other profiles, Library configurations (Search index facts), other imports, hand bindings; "?" says how found; **Used in <area>** tag | plugin `recommend.rs`, host `controlFacts`, core search index |
| S25 | Compare: the plugin draws its own (Library untouched), same JSON shape as the Library's Diff | plugin `compare.rs`, Elite QML `CompareView.qml` |
| S26 | Make Active: what changes in the open profile (the existing `changes` method), then writes | Elite window |
| S27' | Writing to Elite (Make Active and Rebind): allowed while Elite runs, no notice; backup of only the files being changed to `<plugin data>\backups\<yyyy-MM-dd_HH-mm-ss>\` + `backup.json`, last 30 kept; exact-text patch (bytes outside the slot identical: BOM, CRLF, comments, duplicates); read back (hash + plugin `verify`), on mismatch the backup goes straight back; Undo (Elite window button, right-click Undo, History Restore); one History entry of kind `plugin-file`; Make Active adds `<Name>.<major>.<minor>.binds` (PresetName patched, never overwrites, suffix on collision) then patches StartPreset.4.start (4 lines, keep line endings, no final newline) last. Rebind writes keyboard, mouse, vJoy and physical sticks (VID+PID 8 hex; DeviceIndex for twins); no Choose key… list. | plugin `patch.rs`, `control_text.rs`; host `files.rs`; core/app History |

The plugin's manifest: drop "Read only"; add a `writes` list (Elite's Bindings folder) shown in the Plugins window's details and the Enable question ("It can change: …").

## Owners (one owner per file)

| Agent | Model | Owns (only these) |
|---|---|---|
| A1 DETECT | Sonnet | `native/crates/plugin_elite/src/game_folder.rs` (new), `settings.rs`, `native/crates/plugin_elite/Cargo.toml` (windows dep), tests `tests/game_folder.rs` (new) |
| A2 STORE | Opus | `native/crates/plugin_elite/src/{store,import,hardware,compare,recommend,in_use}.rs` (new), `dispatch.rs`, `lib.rs`, `offer.rs`, `binds.rs`, tests `tests/plugin_methods.rs`, `tests/keybinds.rs` (new), `tests/common/*`, fixtures |
| A3 WRITE | Opus | `native/crates/plugin_elite/src/{patch,control_text}.rs` (new), `keys.rs`, tests `tests/patch.rs` (new) |
| B1 FILES | Opus | `native/crates/app/src/plugin_host/files.rs` (new), the History restore for kind `plugin-file` (history owner files in app/core named in study-step2-write.md: `history.rs`, `history_host.rs`), `native/crates/os_win` process check (`process_running`), `core/src/plugins/manifest.rs` (`writes`) |
| B2 HOSTBIND | Sonnet | `native/crates/app/src/plugin_host/{apply,program,mod,worker}.rs`, `plugin_host/tests.rs`, `core/src/notices.rs` (`Topic::GoToBinding`), `ui/src/signal_object.rs` + `.cpp` topic list, `qml/Main.qml` (only the GoToBinding hook beside `onOpenOscModuleSetupAt`) |
| B3 SEARCH | Sonnet | `native/crates/core/src/search_index.rs` (+ its tests): rows carry the plugin link and the stick's VID/PID; the host fact query `controlFacts` lives in `app/src/plugin_host/facts.rs` (new, owned by B3) |
| C BRIDGE | Sonnet | `native/crates/ui/src/{plugin_bridge,plugins_port,plugins_model}.rs`, `native/crates/ui/src/plugin_bridge.cpp`, `native/crates/ui/include/gremlin_ui_plugin_bridge.h`, ui_shim only if needed |
| D1 ELITEUI | Sonnet | `plugins/elite-dangerous/ui/Main.qml`, `plugins/elite-dangerous/plugin.json` |
| D2 QMLPIECES | Sonnet | new `plugins/elite-dangerous/ui/{HardwareSection,CompareView,PressPopup,InUseBox,CommandMenu}.qml`, `qml/WindowPlugins.qml`, `native/crates/app/tests/plugins_qml_guard.rs` |
| F DOCS | Sonnet | `claude/program-map/15-plugins.md` (S4, S5, S12-S27 changed/added, sections 2-5, 10, 11, 12), map README counts, `claude/decisions.md`, `claude/glossary.md`, `qml/help/plugins.js`, `docs/plugins/guide.md`, `release-notes/DRAFT-next.md`, `CONTRACT.md` (the step 1 one) notes |

The lead owns: this contract, `claude/todo.md`, `claude/timings.md`, the handover, merges, the batch build, `test/parity_ui/*` (end-to-end tests after the merge).

## Shared names and shapes

Plugin methods (JSON in/out through `gremlin_plugin_call`; registered in `dispatch.rs` by A2; implemented in the owner's module):
- A1: `settings` reply adds `bindingsFolder`, `bindingsFound` (StartPreset present), `gameFolder` (typed, "" if none), `detectedGame`, `detectedFrom` ("Steam"/"Epic"/"Frontier launcher"/"Frontier products"/""), `gameFound`; `set_settings {bindingsFolder?, gameFolder?}` (refuses a game folder with no ControlSchemes: code `not_a_game_folder`). `schemesFolder` is removed. Error codes: `bindings_folder_missing`, `no_start_preset`, `game_not_found`, `game_folder_invalid`, `preset_missing_in_game`. Functions for A2: `game_folder::find(machine:&dyn Machine) -> Option<(PathBuf, &'static str)>`, `game_folder::schemes_dirs(game:&Path) -> Vec<PathBuf>`.
- A2: `keybinds {}` -> `{active, items:[{id, name, from, date, note, source:"game"|"imported", active}]}`; `import_keybinds {path}`; `rename_keybinds`, `delete_keybinds`; `hardware {keybinds}` -> `{devices:[{key, name, vid, pid, commands, kind:"stick"|"keyboard"|"mouse"|"vjoy"|"gamepad", swap:{guid?, name?, empty?}, auto:bool}]}`; `set_hardware {keybinds, key, swap}`; every reading method takes optional `keybinds` (default the active); `list_commands` rows add `theirs`, `mine`, `mineFrom:"swap"|"you"|"empty"|"recommended"`; `compare {left, right, area, onlyDifferent}` -> `{sections:[{title, rows:[{name, left, right, change}]}], counts}`; `recommend {command, stick, facts}`; `in_use {control, area, keybinds}` -> `{used:[{command, name, area}]}`; `rebind_plan {command, slot, control}` and `make_active_plan {keybinds, name}` -> `{files:[{path, bytes_b64, expectHash}], label}` (built with A3's `patch`); `verify {path, bytes_b64}`.
- A3: `patch::set_slot(raw:&[u8], command:&str, slot:Slot, text:&ControlText) -> Result<Vec<u8>, PatchError>`, `patch::set_preset_name`, `patch::start_preset_lines`, `patch::verify(raw, expect) -> bool`; `control_text::from_heard(heard:&Value, devices:&[DeviceId]) -> Result<ControlText, String>` (Keyboard `Key_*`, Mouse, vJoy, sticks `VVVVPPPP` + DeviceIndex).

Host / bridge (C exposes to QML as `plugin.<name>`; B1/B2/B3 implement the port side):
- `controlTargets(controlJson, mode)` -> `{targets:[{vjoy, kind, id}]}` (B2, `Applier::targets`)
- `findUses(command)` -> `{bindings:[{device, input, mode, bindingIndex}]}`; `goToBinding(json)` (B2, notice `GoToBinding`); `removeBindings(command)` with Undo (B2)
- `devices()` -> `[{guid, name, vid, pid, plugged}]` (B2)
- `controlFacts(stickVidPid)` -> facts for recommendations (B3)
- `applyFiles(planJson)` -> `{ok, backup, error?}`; `undoFiles()`; History kind `plugin-file` (B1)
- `pressControl(kinds)` gains key and mouse kinds for Rebind (C)
- Plugins window: `PluginsModel.openFolder(id)` (C)

## Rules for every agent (pass on)
- Change control: the spec is page 15; F writes the changed statements from ANSWERS.md and this contract. Every commit touching program code has `Spec: 15-plugins <S/G refs>`.
- Temporary code: none expected; any gets `TEMP (TMP-n)` + tracker entry. Delete code made unused (e.g. `schemesFolder`, the "Can map" pill).
- Tests: each new test fails on the old code; say why in the report. Tests never touch the real Elite folder, registry, Steam or Epic: fakes and folders under the test temp dir only; test mode refuses the real standard folder.
- Threads: `gremlin_core::threads`, bounded waits, program clock.
- Never run cargo (batch build). Never `find`/`ls -R`/`grep -r`/`du`/`tree` from `/`, `/dev`, `/proc`, `/cygdrive` or a drive root (vJoy blue screen); files on E: only.
- Live log: `PYTHONUNBUFFERED=1 <cmd> 2>&1 | python E:/RustBuild/wt/plg-merge/tools/agent_log.py <AGENT>`.
- No artifacts. Never call keybinds a "scheme". UI words from the glossary and this contract.
- Commit on your branch; report files changed, tests added (and why each fails on the old code), anything needed from another owner, start/end time.
