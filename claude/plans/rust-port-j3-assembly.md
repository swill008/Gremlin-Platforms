# Rust port, J3: assembling the whole Rust program (plan and running list)

Started 2026-12-12 by agent J3-ASSEMBLY (J3-ASM), branch `fu21-j3` from 4240c882. Builds on
`rust-port-stage-j.md` (sections 2a, 2b, 5 "The switch"; decisions 11 D-RUST-J-BUILD-WHOLE and 14
D-RUST-J-ASSEMBLE-EARLY), `rust-port-j0-contract.md`, page 14's J-blocks and the code in
`native/crates/app/src/{main,context}.rs`, `runtime/`, `shell/`, `test_mode.rs`.

The goal: `gremlin_app.exe` starts as the whole program (shell, runtime, owners, the QML engine with
`qml/Main.qml`, every built screen backend's `install(..)`, the control API with the window tools) as
early as possible; screens still being built get loud TODO hooks and are added as their branches land.

## 1. What exists (facts, 2026-12-12)

| Piece | State |
|---|---|
| `main.rs` | Test mode only, headless: `Runtime::build_test_mode` over `Engine` (fakes), a 1 s `MainJobs` loop, `runtime.shutdown`, `threads::shutdown`. Without `--test-api` it exits with code 2. |
| `shell/` (J1-A) | `startup::run<P: Program>` is Python `main()`'s order (second copy, `qt.log`, build, OSC discovery, OSC always-listen, Screen Saver Mode, control API, exec, `about_to_quit` S1-S13, `after_exec` S14-S24). `qt_app.rs` (feature `qt`): `QtApplication` over `ui_shim::app_ffi` (QApplication, setup, exec, tear-down, `qt.log`). No `Program` implementation outside the tests (TMP-52). |
| `runtime/` (J1-C1) | `Runtime::build(&AppContext, Options)`: test mode over `Engine` (fakes); `Mode::Normal` returns `MissingImplementation`. `after_window` (vJoy notice, steps 83-87), `shutdown` (S3-S13). `TestInputs` / `build_test_mode` are TMP-38. |
| `context.rs` (J0) | `AppContext { mode, clock, config, history, notices, module_store, logical_store, osc_files }`; nothing builds it. `LogicalStoreOwner` has no implementation yet (moves with the Logical layout screen). |
| Owners in main | `Config`, `History::shared`, `Hub`, `StoreHost` (module store), `OscFiles`, `ProfileHost`, `LibraryHost` (J1-D2), device aliases / forget / pairing (J1-D1), the runtime's device list and hot-plug, `ssm.rs`, `osc_host.rs`, `osc_feedback.rs`, `scripts.rs`. |
| `gremlin_ui` with `qt_base` | QML types built without Python: `main_thread_qt`, Options rows, Options window, Scripts, OSC Monitor, OSC card, Calibration (two models), OSC Server, Companion, Feedback. `install(..)`: `option`, `scripts`, `osc_monitor`, `osc_card`, `osc_info`, `calibration`, `osc_server`, `osc_companion`, `osc_feedback`. Every other model (about 40 bridge files, including the main window's `Backend`, `UiState`, device list, device model, input identifier, logical selector, axis series, window plumbing, tray, input listener) is still behind `pyext` (a Python adapter inside). |
| Window tools | `ui_shim/src/window_tools.cpp` + `gremlin_ui::window_plumbing::tools` (`QtSeam`, `call`): `window.key/click/drag/resize/set`, `window.read` with details, `test.clipboard`, `test.fire_timers`, all `qt_base`. The older calls (`window.list/open/close/press/type/screenshot`, 13 S18, S25-S29) have Rust rules (`window_plumbing::windows`) but their Qt half is `window_plumbing.cpp` (pyext) and `window.open` runs the main window's menu commands. |

## 2. The blocker for "open the main window"

`qml/Main.qml` imports `Gremlin.Backend`, `Gremlin.Device`, `Gremlin.Profile`, `Gremlin.UI` (and its
pages `Gremlin.Config`). In the Rust program today:

1. `Gremlin.Profile` (13 types: `ActionModel`, `HatDirectionModel`, `InputItemBindingModel`,
   `InputItemModel`, `LabelValueSelectionModel`, `ModeHierarchyModel`, `ModeListModel`,
   `OutputVJoyInitialValuesModel`, `OutputVJoyListModel`, `ProfileSettingsModel`, `StartupModeModel`,
   `VJoyInputOrOutputModel`, `VirtualButtonModel`), `Gremlin.Device` (`DeviceModuleMarker`,
   `OutputModuleDevices`), `Gremlin.UI` (`FolderMemory`, `InputTesterLink`, `ModelFactory`) and
   `Gremlin.Config` (`OscModuleSetupLink`, `StatusResetModel`) are PySide `@QmlElement` classes in
   `gremlin/ui/*.py`. No Rust type exists for any of the 20; 15 are named in `qml/`.
2. The main window's context properties `backend` and `uiState` and the device models are Rust QObjects
   whose host is Python (`backend_python.rs`, `device_models_python.rs`, `pyext`). No Rust
   `BackendHost` / `DeviceSource` / `UiFacts` implementation exists.
3. The action editors (`action_editor_models.rs`) and the binding pages' models are `pyext` too.

So Python's rule (01 S15: Main.qml fails to load → "The main window could not be loaded." with the QML
errors, the start fails) is what the Rust program does today. Nobody is assigned the 20 Python QML types
or the main window's Rust hosts (the in-progress list: Device Library, Viewer, Keyboard / Logical /
Hardware / OSC layout, Device Pack, History, Modules, Xbox page, Device Map, edit lock). Decision needed
(section 6).

## 3. Order of construction (normal mode = test mode with the real drivers; D-RUST-J-TESTMODE)

Built with `--features qt` (the app's Qt side). Without it `gremlin_app --test-api` stays the headless
engine CI's parity corpus runs (`tools/parity_corpus.py`), until the switch.

| # | Step (Python line, plan 2a) | Rust |
|---|---|---|
| 1 | panic hook, system log (steps 19, 26) | `main::start` |
| 2 | display-scaling pre-read (1-2) | `shell::startup::windows_scaling_disabled` |
| 3 | early failure: user folder (01 S16) | `Program::early_failure` |
| 4 | off-screen: no hooks (16, 24) | `Program::no_hooks_off_screen` → `Options.no_hooks` |
| 5 | second copy (17-18) | `Program::check_second_copy` (`shell::instance`) |
| 6 | `qt.log` (19) | `Program::install_qt_log` (`qt_app::install_qt_log`) |
| 7 | QApplication, names, font (22, 40-53) | `QtApplication::create` + `setup` |
| 8 | the owners (28-39): config, History, notice hub (main thread = `QtMainThread`), module store, OSC files, device list | `AppContext` |
| 9 | runtime (37-38, 55): device scan, event listener | `Runtime::build(&AppContext)` |
| 10 | engine: `theme` import path, `Gremlin.Style` singleton, `core_plugins` / `qml` search paths, context properties (58-66) | `ui_shim` engine functions |
| 11 | screen backends' `install(..)` (64) | section 4 |
| 12 | `MainFailure.qml` when the device scan failed (68), else `Main.qml` (73); no root object → start failure (01 S15) | `Program::build_app` |
| 13 | steps 83-87 | `Runtime::after_window` through the `Program` hooks |
| 14 | `exec`, then S1-S24 | `shell::quit` |

## 4. Screens: what each `install(..)` needs

| Screen | install | Needs from the app | State |
|---|---|---|---|
| Options rows | `backends::option::install(&RustOptionBackend)` | `ConfigOwner`, the hub, a `LogLevelApplier` (`app/src/logs.rs`) | **installed** (step 3b) |
| Options window | `backends::options_window` | `ConfigOwner` | build at J3 step 3 |
| Scripts | `backends::scripts::install(&RustScriptsBackend)` | a `ScriptHost` over `ProfileHost`'s scripts | build at J3 step 3 |
| OSC Monitor / card / info | `osc_monitor::install(manager, files, tracer)`, `osc_card::install(manager)`, `osc_info::install(files)` | the `OscManager`, `OscFiles` | **installed** (step 3a) |
| Calibration | `calibration::install(world, modules, config)` → `CalibrationFeed` | `CalibrationWorld` over the device list; the runtime feeds joystick events and device changes | build at J3 step 3 |
| OSC Companion check | `osc_companion::install(files, is_open, real_holder(), tracer)` | `OscManager::is_open` | **installed** (step 3a) |
| OSC Server / Feedback | `osc_server::install(..)`, `osc_companion::install(..)`, `osc_feedback::install(..)` | discovery, `SystemHost`, the Qt clipboard, `OscManager::is_open`, Logical / vJoy / action ports | build at J3 step 3 |
| Main window, device models | none in Rust (pyext hosts) | Rust `BackendHost`, `UiFacts`, `DeviceSource`, ... | **missing (section 2)** |
| Device Library, Viewer, Keyboard / Logical / Hardware / OSC layout, Device Pack, History, Modules, Xbox page, Device Map, edit lock | not in main | — | TODO hooks (TMP), added as their branches land |
| Search, Health, Reset Devices, Drivers, HidHide, Screen Saver Mode, Live Log / Trace / Diagnostics / Debug, Auto Mapping, Xbox Setup, Update, What's New, tray, window plumbing | `pyext` models, no Rust backend in main | — | TODO hooks (TMP) |

## 5. Running list of problems

| # | What | Kind | State |
|---|---|---|---|
| 1 | Main.qml cannot load in the Rust program (section 2): checked live, the load stops at `Gremlin.UI`, `Gremlin.Profile`, `Gremlin.Device` "is not installed" | needs a decision | closed by MAIN-HOSTS (2026-12-12 16:51: Main.qml loads; left: context properties `signal`, `whatsNew`, `updater` and the rest, two settings not registered, the icon font resource; page 14 MAIN-HOSTS) |
| 2 | `profile_host::tests::every_scenario_matches_the_python_record` failed once (step 11 of `crash_copy_offer_restore`: a recovery copy listed one tick early) while the whole app test binary ran under load; passed alone twice and in the `qt` run. Not touched by J3; looks timing-dependent | flaky test, report | open |
| 3 | A cargo run with a temporary USERPROFILE makes sccache panic ("Unable to get config directory") and cargo caches that answer in `<target>/.rustc_info.json`; later runs fail until the file is deleted. Run cargo with the real USERPROFILE; give the temporary one only to `gremlin_app` | tooling note | worked around |
| 5 | `VJoy::load` refuses the real `vJoyInterface.dll` unless `GREMLIN_REAL_VJOY=1` (the tests' guard): the shipped normal mode can't load vJoy as it stands | decided (a): the guard is a test-run rule (step 4b) | fixed |
| 4 | The guard tests need `gremlin/gremlin_ui.pyd` in the worktree (conftest imports it); copied from the main tree (git-ignored) | tooling note | worked around |

## 6. Decisions needed

1. Who ports the 20 Python QML types (`Gremlin.Profile`, `Gremlin.Device`, `Gremlin.UI`, `Gremlin.Config`)
   and the main window's Rust hosts (`BackendHost`, `UiFacts`, `DeviceSource` and the device models),
   which Main.qml needs before any window can open in the Rust program.

## 7. Clock

- J3-ASM start 12:16; PC froze about 12:42 (six heavy builds) and restarted; resumed 14:08.
- Step 1 (this plan) 12:16-12:40. Step 2 (the program starts, control API, quit) 14:08-14:24.
- Merge of rust-port (cfda4e5a) 14:26-14:29. Step 3a (OSC file owner, four OSC screens) 14:29-14:34.
  Step 3b (the three logs, Options rows) 14:34-14:45.
- Merge of rust-port (b61b9db0) 14:46. Step 4a (the engine given its drivers; normal mode's runtime over
  `Drivers::real`, its build path tested over the fakes) 14:46-15:01. Step 4b (vJoy guard for test runs only)
  15:02-15:04. Step 4c (live keys, mouse, keyboard hook, real hosts, OSC port) 15:04-15:10.
  Step 4d (OSC output) 15:10-15:15. Step 4e (own pads, mouse hook checked) 15:15-15:20.
- Merge of rust-port (e07b504f) 15:21. Step 5a (logs over the Live feed, red debug mode) 15:21-15:35.
  Step 5b (Live Log, activity log, Input Monitor owner) 15:35-15:43. Step 5c (the monitor tap) 15:44-15:55.
  Step 5d (Trace tab) 15:57-16:02. Merges of fu21-wire2 (c6314c93) and fu21-ssmreal (658a6160) 16:03-16:15.
  Step 5e (Save Diagnostics, D-J3-DIAG-VERSIONS) 16:14-16:30.

## 9. What is left (not window work; QML-PROFILE and MAIN-HOSTS own the main window)

| Piece | What it needs | Size (no timing data; rough guess) |
|---|---|---|
| History's app host | `HistoryHost` (about 15 methods: entry titles, module and Library texts, the restores of inputs, Library and module files, settings values) over the profile host, Library host, module store and config; `FolderFiles` exists | 1-2 h |
| Full `AppContext` | History's host, the Logical Device rows owner (fu21-j2w7 / MERGE-JB), `Runtime::build` over the context instead of `build_test_mode` (TMP-38) | 30-60 min after History |
| Normal mode's runtime | drivers (4a), the vJoy guard (4b), keys, mouse, keyboard hook, sound, speech, commands, OSC's port (4c), OSC output (4d), the shared own-pads list (4e) done; the mouse hook belongs to the input listener (Python starts none); left (TMP-82): the real Screen Saver Mode | no timing data; rough guess 1-2 h left (Screen Saver Mode is most of it) |
| The other built backends | each needs app ports: Options window (`StartupEntry`, `Speech`, `ProcessList`, the rows; test mode must not touch the real startup entry or speak), Scripts (`ScriptHost`, `KeyLookup`, `IdentifierObjects`), Calibration (`CalibrationWorld`, the runtime's feed), OSC Server (discovery, Qt clipboard), OSC Feedback (Logical / vJoy / action ports), Search, Health, Xbox Setup, Auto Mapping, Reset Devices, Drivers, HidHide, Update, What's New, edit lock, Xbox page, Device Map pairing | 10-30 min each |

## 8. How to start it (test mode, off-screen, never the real folder)

    cargo build -p gremlin_app --features qt          (QMAKE = the Qt 6.11.2 qmake; Qt bin on PATH)
    USERPROFILE=<temp folder> QT_QPA_PLATFORM=offscreen GREMLIN_RESOURCE_DIR=<repo>
      GREMLIN_TEST_HANG_LIMIT=25 GREMLIN_ASSEMBLY_KEEP_RUNNING=1 gremlin_app.exe --test-api
    USERPROFILE=<same temp folder> python -m gremlin_ctl state | windows | call help

## 10. J3-BACKEND-WIRING: who wires which backend (coordinator, 2026-12-12)

`shell/program.rs` and the fu21-j3 merges stay J3-ASM's; each group adds its implementations under
`app/src/` and one marked install block (or sends it), reconciled at merge.

| Group | Backends | Owner | State |
|---|---|---|---|
| 1 | Live Log + Input Monitor, Trace tab, Save Diagnostics; the input path's Input Monitor tap; one program activity log | J3-ASM | Live Log, activity log, Input Monitor owner (5b), its tap (5c), Trace tab (5d), Save Diagnostics (5e; window state waits for MAIN-HOSTS, TMP-93) done |
| 2 | Search, Health | WIRE-2 | installed (merged 3526dbaf; its TMP rows renumbered 90-92) |
| 3 | Xbox page, Xbox Setup, Auto Mapping | WIRE-3 | installed (merged; the program's one ProfileHost passed in, TMP-97 removed; NoGroups History is TMP-98; Auto Mapping follows device changes; the Xbox page's live view follows the input module feed) |
| 4 | Reset Devices, Drivers, HidHide, Update | WIRE-4 | installed (merged; TMP rows 94-96, 96 removed; one ProfileHost, one DataFolders, device changes followed) |
| 5 | Options window, Scripts | WIRE-5 (Options window); Scripts to its own agent (WIRE5-SCRIPTS) | Options window installed (merged); Scripts: `scripts_wiring::install_program` built (WIRE-SCRIPTS, fu21-wirescripts), J3 adds the call |
| 6 | Calibration, OSC Server, OSC Feedback | WIRE-6 (fu21-wire6) | installed (merged) (`app/src/screen_ports.rs`); merge pending (J3-ASM reconciles the `WIRE-6` block in `shell/program.rs`) |
| 7 | Device Bindings, Keyboard, Logical Device, OSC pages | WIRE-PAGES (fu21-wirepages) | built and tested (`app/src/layout_pages.rs`, `install_program`); the call in `program.rs` is J3-WIRE's (TMP-390) |
| 8 | Action editors (Condition, Macro, Response Curve, Map to Keyboard, lists, identifiers) | WIRE-ACT (fu21-wireact) | built and tested (`app/src/editor_install.rs` `install_program` + `close`, `app/src/profile_port.rs` the program's `ProfilePort`, also the main window's `Gremlin.Profile` port); the call in `shell/program.rs` is J3's (TMP-660); gaps TMP-661 to 663 |
| - | Device Map pairing, map store, photo maker | waits for MAIN-HOSTS' model hosts (their installs are still `pyext`) | blocked |
| - | edit lock | needs one program-wide Run scope and the main window's `Backend` address (MAIN-HOSTS) | blocked |
| - | Screen Saver Mode (real) | SSM-REAL | installed (merged); left for J3-ASM: RUST-SSM-CONTROLLER-FEED, RUST-SSM-OUTPUT-INFO, RUST-SSM-TRAY |

## 11. Handover from J3-WIRE (Sonnet) to the next agent (2026-12-12, 21:10; branch `fu21-j3`)

Worktree `C:\Users\Stacie\AppData\Local\Temp\claude\906eff5ad66bc77c\92da7f9b-4d46-40ac-95ec-690942d95479\scratchpad\wt\j3`. You own `app/src/shell/program.rs` (`install_screens`, `install_main_window`, `build_app`), `program_screens.rs` and the merges into fu21-j3. Never push or switch branches. Rules: `claude/plans/rust-port-j3-assembly.md` section 10, `scratchpad/wt_rules.md`, `rust_rules.md`; tests only through `cargo test` (never a test exe), program runs off-screen with the temporary USERPROFILE.

### Build and checks (what I run before every commit)

    cd <worktree>\native ; source <scratchpad>/j3env.sh     (PATH has the Qt bin; CARGO_TARGET_DIR=E:/RustBuild/j3; sccache; CARGO_INCREMENTAL=0)
    cargo fmt -p gremlin_app -p gremlin_ui -p gremlin_drivers -p gremlin_core
    cargo clippy -p gremlin_app --all-targets --locked -- -D warnings
    cargo clippy -p gremlin_app --features qt --all-targets --locked -- -D warnings
    cargo test -p gremlin_app --features qt --locked          (plain: cargo test -p gremlin_app --locked)
    <poetry venv>/Scripts/python.exe -m pytest test/unit/test_spec_line.py test/unit/test_program_map_covers_files.py test/unit/test_temporary_code.py test/unit/test_real_mode_guard.py -q -p no:cacheprovider

`j3env.sh` is `scratchpad/j3env.sh` (PATH with `$HOME/.cargo/bin` and `/c/Qt/6.11.2/msvc2022_64/bin`, `CARGO_TARGET_DIR=E:/RustBuild/j3 RUSTC_WRAPPER=E:/Tools/sccache/sccache.exe SCCACHE_DIR=E:/RustBuild/sccache-cache SCCACHE_CACHE_SIZE=80G CARGO_INCREMENTAL=0 QMAKE=C:/Qt/6.11.2/msvc2022_64/bin/qmake.exe`). Pipe commands through `python E:/Users/Stacie/Documents/GitHub/Gremlin-Platforms/tools/agent_log.py J3-WIRE`. Merge conflicts are almost always page 14, the tracker, `main.rs` module lines and `runtime/mod.rs`; `scratchpad/resolve_docs.py <branch>` unions the two docs and keeps a row's `removed` status.

### Smoke (one instance, off-screen, always ends by itself)

    cd <worktree>/native ; cargo build -p gremlin_app --features qt --locked
    W=<scratchpad path>; UP="$W/smoke_profile"; rm -rf "$UP"; mkdir "$UP"
    export PATH="/c/Qt/6.11.2/msvc2022_64/bin:$PATH"
    QT_PLUGIN_PATH=C:/Qt/6.11.2/msvc2022_64/plugins USERPROFILE="$UP" QT_QPA_PLATFORM=offscreen GREMLIN_RESOURCE_DIR="$W/wt/j3" GREMLIN_TEST_HANG_LIMIT=25 GREMLIN_ASSEMBLY_KEEP_RUNNING=1 E:/RustBuild/j3/debug/gremlin_app.exe --test-api > smoke_out.txt 2>&1 &
    sleep 12 ; (cd <main repo> && USERPROFILE="$UP" <poetry venv>/Scripts/python.exe -m gremlin_ctl state)   # a short start check first; wait for the app to quit itself (exit 0)
    grep -h "ReferenceError\|ERROR" smoke_out.txt "$UP/Gremlin Platforms/logs/system.log"

Last smoke (before the 8j merge): exit 0, `Main.qml` loads, no `signal`/`updater` ReferenceError; the log's TMP-80 line lists what is not installed.

### Merged into fu21-j3 (all green unless said)

main (rust-port) through batch 8j (real-port guard, `real_mode::enable()` in `main.rs`), fu21-ssmgaps, mlaneb (viewerapp, libhist, testerlink, devdb, hhwatch), mlanec (scripts, dmehost, signal, outdev, actfb, edrest), wirepages, mhwin, ssmfix, owners, ctlwin, ctlcalls.

### Installed by me (page 14 groups 7, 7b-7e)

History (one host, recorder, closed at S18), Device Library owners + `deviceLibrary` model (refresh on device and name change, `stepsChanged` after History's Clear), Export / Import Device, What's New (`install_screens`, before the Update model), the `updater` model, edit lock, Device Map pairing, DEV-DB (database once, `AppAliasPort` + `DeviceAliases`, `scanned()` after every scan, `device_names::program()`, real driver `device_name`), vJoy Viewer (`AppViewerOwners`), Input Tester link + HidHide watch (`tester_wiring.rs`, one driver/link/watch), the settings (`open_config`: save 1 s after a change, flushed at quit; `install_config_hooks`: trace, titles, History), window trace attach + Screen Saver Mode text, the program's owners (`program_screens::install_owners`: Logical rows, OSC rows, key table; used by the layout pages, the packs' world, the Viewer's OSC uids, Device Map names, the main window's unsaved checks, reloads, Discard and the profile's Save; `close_owners` at quit), the four binding pages (`layout_pages::install_program`, input names passed), control API `state` and `profile.load` from the main window's profile (`shell/profile_calls.rs`, 13 S20, tests with a fake window; two Backend arms `contains_unsaved`, `window_title` in `ui/src/backend_model.rs`).

### In progress when I stopped (check `git status` first)

- Home cards (Modules page): `app/src/modules_world.rs` (`ProgramModulesWorld`, TMP-319) and `program_screens::install_modules` (called in `install_screens`) are written and `cargo check --features qt` passes; clippy/tests were running; **not committed, not smoked**: check Home shows devices after `test.plug` (FAM-RUN). Before this the 8j merge needed my own guard fixes: `drivers/src/vjoy.rs` (`is_test_run()` = `cfg!(test) || real_mode::refused()`, `mark_test_run` deleted), `app/src/ssm.rs` `under_test`, `runtime/drivers.rs`, `main.rs` (the three `mark_test_run` calls gone), and `tool_hosts/hidhide_tool.rs` (`local_file: qt_local_file`). PACK-SENS fixed the same three guard lines in `f64c97731` on fu21-packsens: when you merge that branch, take ITS version of those lines and drop mine (conflicts are small).

### Queued by the lead, not started

1. Merge fu21-optfix (options_host::rows_in resolves the `qml:` rows; `leave_text.cpp` always built, `main_thread_qt::install_leave_text()` from `main_window::install_program_types`; one line in program.rs marked `// OPT-FIX` passing `&self.root` to `options_host::backend`).
2. Merge fu21-listentray (477593c61, 3323f457a; conflicts in main.rs, runtime/mod.rs, test_mode.rs, tracker, page 14). Its J3 list: `listener_host::install(&engine, Arc<HighlightHolds::new(clock)>, clock)` before QML loads; `TrayHost::new(config, WindowCalls{active,toggle,quit,save_window}, Some(SsmTray{backend,manager,notices}), startup, install_root)`; `make_tray(main_window_address, native, &host)` with `native` true ONLY in normal mode (behind `real_mode`); `tray_host::activity_changed` on `Backend.activityChanged`; `release_tray` at quit; then close TMP-450 (`test.read_tray`), TMP-92.
3. Title bars: the Rust program never calls `install_title_bars` (Python 01 S57): wire it.
4. ACT-INSTALL (batch 8i, on main): `editor_world::install` is to be called by the switch (TMP-340, the allow on `mod editor_world`).
5. Scripts: SCRIPTS-OWN's J3 list (one `ScriptList` over `ProfileHost` + `ScriptDeclarer` + `LogicalDeviceRows` + `OscDevice` + `TableKeys` — the owners now exist in `program_owners`; reload after load/new/Restore then `scripts_model::changed`; `ScriptsParts` install; drop `app::scripts::begin_profile_load`'s second load if the list's load error covers it).
6. DME-HOST's J3 list (`RustHardwareHost::new` + `HardwareWorld` + `label_profile` over core `dest_text`'s short wording through a small `dest_label` tag dispatch + `hook_profile_generation` + `hook_clipboard` on the Qt thread); it gives Home's cards their photos (`ProgramModulesWorld::photo`, TMP-319).
7. TMP-316 leftovers: pass `device_names::program()` (`AppInputNames`) to the main window's device facts (`main_window` `DeviceFacts::load_mapping`/`input_label`), the Hardware page's names and `binding_summary::InputName` (the layout pages and the Viewer already get it).
8. Key layout: the engine still uses `WinKeyLayout` at five places in `test_mode.rs` (lines ~381, 671, 1202, 1282, 2154); OWNERS' `program_owners::layout_for(test_mode)` gives test mode the no-keys layout. I did NOT switch the engine: key-name resolution in test mode changes (existing tests and goldens expect this PC's layout). Needs the lead's decision.
9. Lead's note: the main window's Run (`NoRun`, TMP-83) is still not the engine's; `profile.load` therefore loads the file twice (main window, then `engine.profile_load`).
10. Normal mode (TMP-82) and the real tray stay behind `real_mode`; nothing was ever run in normal mode.

### Open TMP rows (see the tracker for the full list)

TMP-80 (the loud TODO line and `GREMLIN_ASSEMBLY_KEEP_RUNNING`), TMP-83 (main window's ports: Run, modes, Health, scripts step, layouts...), TMP-82, TMP-90, TMP-91, TMP-93 (window state), TMP-96, TMP-311 (forget, split in memory, move), TMP-312 (pack autosave), TMP-316 (names still to pass), TMP-318 (stick HID path, Xbox slot), TMP-319 (Home cards' stand-ins), TMP-340, TMP-450 (`test.read_tray`). Removed by me: 53, 62, 64, 94, 98, 240, 258, 300, 310, 313, 314, 315, 317, 390, 460 (and TMP-140 by OWNERS).

### Gaps and differences I found

`history_close` runs at S18; the Device Photo Maker goes with the engine (no `close` call); the window state's "Not responding" dump has no consumer in the Rust program; `OptionsHost`/`whatsNew` are made once in `install_screens` (the main window's own copy was deleted).

Final line (J3-WIRE, 21:30): the Home cards (`modules_world.rs`, `install_modules`, TMP-319) and the 8j guard fixes passed clippy (plain and qt), 351 `cargo test --features qt` tests and the four guard tests; committed 24b277b9f and 5148e5e5a (the "In progress" item above is done; Home's smoke on `test.plug` is still not run). No queue item started.

## 12. Handover from J3-OWN (Sonnet) to the next agent (2026-12-12, ~22:50; branch `fu21-j3`, tip `50aacb075`)

Same worktree, rules and checks as section 11. New helper scripts in the scratchpad: `j3_checks.sh` (fmt, clippy plain and qt, `cargo test -p gremlin_app --features qt`, the four guard pytest files; ~8-12 min) and `j3_smoke.sh [cmd...]` (one off-screen instance with a plugged stick, then runs `cmd` against it). **Smoke note:** since batch 8h the exe limits its DLL search to its own folder (`dll_search`), so the smoke runs a copy of the exe from `scratchpad/smoke_app/` where the release Qt DLLs are hard-linked; `QML2_IMPORT_PATH` is needed too.

### Done (all green: clippy plain+qt, 417 tests, four guards)

`bc2f3edde` Home cards smoked (Twin Stick card after `test.plug`), stale TODO lines removed. `42788df47` merge optfix. `5fcd8337e` merge listentray, `5d5874bb3` listener + tray installed (`listener_host::install` with one `HighlightHolds`, `tray_wiring.rs`, `backend_model::follow_activity`, `window_placement_model::save_window_at`; `test.read_tray` real; TMP-450, TMP-401 closed). `98deb32fa` merge ssmlist. `ed913a61e` merge ctldev + `Parts::with_devices` (TMP-500 closed, `devices` smoked). `678ddaca0` merge packsens (guard lines: packsens' `vjoy.rs` and `runtime/drivers.rs`, HEAD's `ssm.rs` and `hidhide_tool.rs`). `4af18ab84` merge actworlds. `50aacb075` merge rust-port 8n (+ QT-PROBE probe in `AppStoreEnv`, the tray's real-mode guard moved to `system_tray.rs`, `test_real_mode_guard.py` table updated).

### Not done, in order

1. **ACT-WORLDS' install** (`claude`-scratchpad `actworlds_j3_list.md`, 11 items) plus **TMP-340** (`editor_world::install`; the old switch is now `editor_worlds::install_editors`). Item 4 needs a `gremlin_ui::profile_qml::ProfilePort` over the program's `ProfileHost`; the same port is the main window's `Gremlin.Profile` models' port (TMP-83 line "profile_qml::install"), so build it once. Larger than 30 min.
2. Scripts: SCRIPTS-OWN's J3 list (`ScriptList` over `ProfileHost` + owners; reload after load/new/Restore) and **SCRIPT-HOST** (`scratchpad/scripthost_j3_list.md`: `LoadWith.osc_output = AppScriptOsc` per Run, `osc_inputs = AppOscInputs`, same sender as Send OSC).
3. DME-HOST's J3 list (photos for Home's cards, TMP-319).
4. TMP-316 names (`device_names::program()` into the main window's device facts, the Hardware page, `binding_summary::InputName`).
5. **Title bars (01 S57)**: the Rust program never starts them. `gremlin_ui_title_bars_new` lives in `window_plumbing.cpp`, which is built only under `pyext` and includes the Python bridge header; plan: move the `TitleBars` class into a new `title_bars.cpp` on `qt_base` (QT_CPP) with a `title_bars.rs` bridge that exports `gremlin_ui_wp_format_title` (now exported by `window_plumbing_python.rs`; move it, the Python file calls `titles::format_title`), make the C++ take `app == 0` as `QCoreApplication::instance()`, and call it from `build_app` when `qt.platform_name() == "windows"` with `program_title()`. Off-screen nothing is written, so smoke through `title_bars_last` in a test.
6. Merge the Sensitivity trio `fu21-sensbd` (84263d8b4), `fu21-sensef` (c8f249dbc) and `fu21-senswc` (ccab7445c) together once the lead says they are all finished (conflict expected on `backends/sensitivity.rs` and the `mod` line in `backends.rs`). Not merged.
7. Item 8 (key layout in test mode) is untouched: it needs the lead's decision.

### Things to know

- The full `cargo test` run failed once or twice per run on `profile_host::tests::every_scenario_matches_the_python_record` (step `tick` of `crash_copy_offer_restore`) in 3 of 8 runs after the listentray merge; it passes alone. Not investigated; looks like an order or timing flake in the full run.
- Merging rust-port: `response_curve.rs` took rust-port's int-zero helpers (`with_kept_ints`) over PACK-SENS' version of the file; `num_of`/`point_of` are gone in favour of `curve_json::rc_num` (same code). The merge of packsens had silently dropped `output_devices::install` from `install_main_window`; restored.
- Python: no program edits made. Python test files changed: `test/parity_ui/test_screen_saver_window.py` (theirs from ssmlist), `test/unit/test_real_mode_guard.py`.
- Open TMP rows I touched: closed 401, 450, 500; TMP-319 and TMP-83 stay open (their text is current).

## 13. Handover from J3-OWN2 (Sonnet) (2026-12-12, ~23:40; branch `fu21-j3`)

Same worktree, rules and checks as sections 11 and 12; `j3_checks.sh` plus `cargo clippy -p gremlin_ui --features qt --all-targets --locked -- -D warnings` (the pyext build) is the check round now. Last round: clippy plain, qt and ui qt clean, 440 tests, four guard pytests green (the profile_host golden flake is fixed by fu21-phflake, merged).

### Done

DME-HOST's J3 list (`hardware_world.rs`, `program_screens::install_hardware`, shim `pictures_location` and `clipboard_changed_connect`, Home's cards' photos, TMP-319 part, DMEHOST-LABEL-PROFILE closed). Merged: fu21-sensef (TMP-550 closed; its difference row is D105), fu21-wireact (editors installed in the Library block, `editor_install::close()` first in `close_owners`; TMP-660 closed; the returned port is kept as `_profile_qml_port` for TMP-83), fu21-wirescripts and fu21-scriptsfin (Scripts installed after the layout pages; TMP-670, TMP-671 closed; row D106), fu21-wiretitle (title bars started in `build_app`, TITLE-WIRE closed), fu21-speechavail, fu21-phflake. Fixes: pyext `change_entry`, the duplicate `leave_text_install` symbol (`main_thread_qt::install_leave_text_on`), TMP-651 (two dead-code allows in the pyext bridge). Smoke: starts, exit 0, no ERROR but the TMP-83 TODO lines; no editor or Sensitivity window was opened.

### Not done

1. TMP-316 names (queue item 2): CLOSED by MAIN-FACTS (2026-12-12): the main window's facts are `main_facts::MainFacts` over `device_names::program()` and the other owners; `NoFacts` is deleted. The Hardware page's names and `binding_summary::InputName` were already passed. What waits: one line in `shell/program.rs` (`main_facts::set_aliases`, TMP-740).
2. Item 7 (key layout in test mode): DECIDED by the user 2026-12-12 (D-J3-TEST-KEY-LAYOUT): keep this PC's layout in test mode for now, re-check at the J3 gate. Nothing was changed.
3. Title bars off-screen are not smoked (nothing is written off-screen).
4. The main window's `Gremlin.Profile` port (TMP-83) is not installed.

## 14. State at 2026-12-13 03:05 (DOCS-CATCHUP; branch `fu21-j3`, tip dc359ea99)

Written from the lead's handover (claude/plans/rust-port-handover-2026-12-12-b.md, lines since 21:20 on 2026-12-12) and the smoke results. The J3 owner's own handovers are sections 11 to 13; this section only records what happened after section 13 and where the work stands.

### Merged since section 13

- J3-OWN3 (6d236abcb, 00:24-01:46): fu21-createdeco (`LogicalDeviceVariable.create_decorator`, D106), fu21-ctrlpicker (the control picker, TMP-480 class), fu21-mainfacts (`NoFacts` gone; `main_facts::set_aliases`, TMP-740), fu21-modelreset (Device model `beginResetModel` nesting), fu21-mainrun (contains enginerun, mainfacts, mainhealth, runerrmsg: the real Run, `profile.load` once, Health, failed-start message; TMP-83 narrowed), fu21-dialogfix (`test.answer_dialog` and the QML Add Script dialog), and the `profile_qml::install` line (the `Gremlin.Profile` models' port).
- J3-OWN4 (70b8534ab, 01:55-02:05): fu21-fixkeys (finding A: the test-mode key layout, program_owners.rs), fu21-fixhl (finding D: not a bug, the Run holds highlighting off, 05 S131), fu21-cardphoto (finding E: offscreen font artefact, not a program bug), fu21-checkbc (findings B and C match Python).
- J3-OWN5 (dc359ea99, 02:36-02:44): fu21-flakecond (contains fu21-logerrs: the Button 1 and Button 2 pane log errors) and the other finished branches: fu21-uicontract, fu21-audiorefresh, fu21-rune2e. All finished branches are merged.
- J3-OWN6 (05:44-): the second wave: fu21-docscatch, coverage, hookc, loadwindow (with hooka, b, d, e), watchdog, oscgaps, threadstest, testrules, parity, editlock (with modelock) merged; J3 lines: `set_program_bus`, `set_program_hooks`, `watchdog::wire`; TMP-930, TMP-923, TMP-970 removed, `Options.no_hooks` deleted. Not merged (still running): devpaths, tracegaps, unknownact.
- Never on fu21-j3 yet (not built): the hook feeds, the mode lock, Load Profile through the window, the mapper.

### Smoke results

- claude/audits/2026-12-12-j3-smoke-results.md (J3-SMOKE, tip a942874a8): 2 of 6 pass (Home, title bars); the editors, Sensitivity, Scripts and Text to Speech were blocked because `profile.load` failed (the Run was not built, TMP-83).
- claude/audits/2026-12-13-j3-smoke2-results.md (J3-SMOKE2, tip 6d236abcb): 6 of 6 pass. Findings: A key layout (fixed), B and C (match Python), D (not a bug), E (offscreen fonts; `QT_QPA_FONTDIR=C:/Windows/Fonts` added to the smoke scripts).
- J3-SMOKE3 (02:50): the pane-opening fix is live; the Map to Xbox pane's disabled-looking fields are Qt's ComboBox text field, the same reader as Python (XBOX-DISABLED, 02:57). Smoke tip: press "Open Profile" OK after `profile.load` before clicking; use the J3-SMOKE2 route (window resize 1700x3000, double-click the action row).

### Open temporary-code rows that touch J3

TMP-83 (the main window's remaining stand-ins: the mapper, and the audio refresh is wired; user 2026-12-13: the mapper is ported later as its own batch), TMP-661 (the mode manager's stopped-state part and `follow_editor`; the running-mode rename and drop go, user 2026-12-13), TMP-760 (Load Profile through the window, to build), TMP-662 (`NoRecorderHooks`, closes with the hook feeds), TMP-400, TMP-651, TMP-316, TMP-318, TMP-319, TMP-37 (the hooks half closes with the hook feeds), and the family of J3-gate rows in claude/plans/rust-port-temporary-code.md (the file is the source; the guard test fails at the J3 gate on any open item).

### Next queue

1. Hook feeds (decisions 1-6, claude/plans/rust-port-hook-feeds.md section 7): HOOK-A (`ProgramBus`), HOOK-B (`HookHost`), HOOK-C (OSC incoming, recorder hooks); the J3 install lines are listed in that study, section 3 ("J3-OWN files").
2. MODE-LOCK (04 S49 rewritten 2026-12-13): the program-wide refusal of mode edits while a Run is going, plus the `follow_editor` wiring; the refusal message's exact words are open for the user.
3. Load Profile through the main window (TMP-760), then the mapper batch.
4. The J3 gate steps: parity check and families rerun, hybrid delete (4 user questions), packaging check, spec rewording drafts, the differences list with the user, the key layout re-check.
5. End of the port: build, hand uninstall of the old Python install, silent install, live test, one push, one CI run.
