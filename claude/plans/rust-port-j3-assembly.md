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
| 5 | Options window, Scripts | WIRE-5 (Options window); Scripts to its own agent (WIRE5-SCRIPTS) | Options window installed (merged); Scripts open |
| 6 | Calibration, OSC Server, OSC Feedback | WIRE-6 (fu21-wire6) | installed (merged) (`app/src/screen_ports.rs`); merge pending (J3-ASM reconciles the `WIRE-6` block in `shell/program.rs`) |
| 7 | Device Bindings, Keyboard, Logical Device, OSC pages | WIRE-PAGES (fu21-wirepages) | built and tested (`app/src/layout_pages.rs`, `install_program`); the call in `program.rs` is J3-WIRE's (TMP-390) |
| - | Device Map pairing, map store, photo maker | waits for MAIN-HOSTS' model hosts (their installs are still `pyext`) | blocked |
| - | edit lock | needs one program-wide Run scope and the main window's `Backend` address (MAIN-HOSTS) | blocked |
| - | Screen Saver Mode (real) | SSM-REAL | installed (merged); left for J3-ASM: RUST-SSM-CONTROLLER-FEED, RUST-SSM-OUTPUT-INFO, RUST-SSM-TRAY |

