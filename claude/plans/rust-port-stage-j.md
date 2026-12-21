# Rust port, stage J: parity, then the switch (plan, not decided)

Written 2026-12-12 by agent J-PLAN (read-only study, 05:21 to 05:34 clock), on branch `rust-port` at HEAD
d793d373. Nothing was built, run or changed except this file and its README line. Two read-only helpers
read `gremlin/ui/rust_install.py` (9,886 lines) and `joystick_gremlin.py` (1,554 lines) in full; their
line numbers are quoted below. The main tree was mid-change while this was read, so a line number can be
off by a few. Builds on `claude/plans/rust-port.md` (Progress 2026-12-12), `rust-port-screen-order.md`,
`rust-port-packaging.md` (stage I, decided: all a), `claude/audits/2026-12-11-rust-port-study/README.md`
(J = "both programs pass the same behaviour suite in CI, then switch") and `claude/program-map/14-native.md`.

Nothing here is decided. The numbered questions in section 8 need the user. Two of them change spec
statements: question 2 (01 S100 crash.log) and question 3 (01 S98a and S182).

## 1. What "the Rust program" is (from the crates that exist)

| Piece | Today (facts) | At the switch |
|---|---|---|
| Entry point | `native/crates/app/src/main.rs` `main` → `run`: panic hook and system log (`start`, :51), then test mode only (`--test-api` or `GREMLIN_TEST_API=1`). Without test mode it prints that only test mode is built and exits with code 2 (:73-76). The main thread runs a 1 s bounded loop of main-thread jobs (`main_jobs.run_pending`, :111-122), then `server.close`, `engine.shutdown` and `threads::shutdown(2 s)` (:123-128). | The same `main`, with a normal mode. The main thread becomes the Qt GUI thread and runs the Qt event loop. Test mode becomes the same program with fakes (question 1). |
| Who owns the event loop | Test mode: no Qt; the main thread waits on `MainJobs`. The Python program: `QApplication.exec()` in `joystick_gremlin.py:1462`. | `QApplication::exec` on the Rust main thread. Precedent: `native/crates/input_tester/src/app.rs` already makes `QGuiApplication` and `QQmlApplicationEngine` in Rust (cxx-qt-lib), registers `Gremlin.Style` and loads QML. Its `Window` struct drops the engine before the application (:101-105). The main program needs `QApplication` (widgets) for the tray (`joystick_gremlin.py:1060`, `gremlin/ui/system_tray`). The workspace's `cxx-qt-lib` has only `qt_gui` and `qt_qml` (`native/Cargo.toml:53`), so `QApplication` and `QSystemTrayIcon` need the C++ shim or another route (question 6). |
| QML engine | Python makes it (`joystick_gremlin.py:1252`): the `theme` import path, the `Gremlin.Style` singleton, the `core_plugins` and `qml` paths, and the context properties `backend`, `uiState`, `signal`, `windowTrace`, `memoryRelease`, `whatsNew`, `updater`, `deviceLibrary`, `devicePhotoMaker` and `errorString` (:1253-1316, :1121-1131). `Gremlin.Backend` is registered by `gremlin_ui.init_qml` (`rust_ui.load`, :1242-1250). | `app::shell` (new) makes it as `input_tester/src/app.rs` does, then sets the same context properties to Rust objects (`ui_shim::set_context_property` exists). `backend` and `uiState` are screen 25 (H25, in progress). `signal` becomes the Rust notice hub's QObject (section 3, group B). `memoryRelease` is a Python-only workaround (PySide wrapper leak) and is dropped (question 7). |
| UI crate | `gremlin_ui` is `rlib` plus `cdylib`. Feature `qt` turns on cxx-qt **and pyo3** (`native/crates/ui/Cargo.toml:12, 19-27`). `src/python.rs` is the Python extension: `with_gil` and one `set_<screen>_backend` per screen, each wrapping a Python object in a Rust adapter for that screen's backend trait (`CalibrationBackend`, `DriversBackend`, `HidHideBackend`, `HistoryBackend`, `ViewerBackend`, `OptionBackend`, `OptionsBackend`, `ResetBackend`, `XboxBackend`, `PadBackend`, `UpdateBackend`, `AutoMappingBackend`, `ModulesBackend`, ... `python.rs:7-35`, `module_python.rs:15-23`). | Split the feature: `qt` (cxx-qt only) and `pyext` (the Python extension, used only while the hybrid exists). The app links `gremlin_ui` as an rlib with `qt` and installs **Rust** implementations of the same traits. The traits already are the contract for stage J, so no screen's rules change. |
| Python embedding | `gremlin_scripting` is the only crate that takes the GIL (`scripting/src/lib.rs:3-7`). It holds one embedded interpreter, scripts run on the input thread, the GIL is held only for a script call, and `sys.path` is isolated (`ISOLATE_SRC`). The app's Run uses it (`app/src/scripts.rs`, G-APP). Packaging: `python313._pth` with `python313.zip` and `DLLs` (RUST-PKG-PYD-DLLS). | Unchanged. After the switch no other Python runs in the process: `with_gil`, `start_tracked` and the PySide GIL workaround (RUST-UI-GIL) go with the `pyext` feature. |
| Core runtime (stage F) | `core::input_thread::InputThread`, `core::wiring::Wiring` (`build`, `start`, `stop`, `process_event`), `core::modules` (`InputModules`, `OutputModule`), `core::run_scope`, `core::threads`, `core::clock`, `drivers::{DillSource, DllVJoy, DllXbox}`, `os_win::{sendinput, event_hook, osc_manager, osc_net}`, `actions::register_all` (all 27 action folders). Built only in `app/src/test_mode.rs` today, on fakes (`Engine::new`, `start_here`, `after_input`). | One `app::runtime` (new) builds the same pieces over the real drivers: `DillSource`, `DllVJoy`, `DllXbox::with_own_pads`, `WinKeySender`, `KeyboardHook`/`MouseHook`, the real hosts. Test mode builds them over fakes. This follows the RUST-STAGE-J-WIRING list (14 section 10). |

## 2. The inventory: what Python still does in the running program

### 2a. Start-up, in order (`joystick_gremlin.py`; 88 steps)

| Steps (lines) | What | Rust owner | Port or wiring |
|---|---|---|---|
| 1-2 (:42-44, 22-37) | Reads `configuration.json` by hand before Qt loads; sets `QT_ENABLE_HIGHDPI_SCALING=0` when Windows scaling is off | `app::shell` (new), reading through `core::config` | port (small rule) |
| 3-6, 12-13 (:46-97, 133-192) | Imports about 55 modules, some of which register settings or QML types on import; an import failure goes to `_startup_failure` | none needed: Rust has no import step. The registrations move to step 28. | removed |
| 7, 21 (:101-105, 1044-1059) | Test mode: fake drivers and clock before any driver loads; argparse (`--profile`, `--enable`, `--start-minimized`, `--test-api`) | `app::main` (exists for `--test-api`; the other flags are new) | port |
| 8-11, 14 (:107-126, 1551) | Install path and chdir, Qt style environment, data folder first on `sys.path`, user folder, `freeze_start_folders` | `core::data_folder` (`freeze_start_folders`, exists) plus `app::shell` | wiring; the `sys.path` step is dropped (scripts get their own path) |
| 15, 81 (:1392-1398, 1410-1419) | Start failure: log, MessageBox, `TerminateProcess` | `app::shell` plus `os_win` (MessageBox) | port |
| 16, 24 (:1399, 1065) | Off-screen: no hooks | `app::runtime` | port |
| 17-18 (:1319-1358) | Second-copy check: `QLockFile`, `EnumWindows`, Toolhelp32, a PowerShell `Get-CimInstance` scan, Yes/No/Cancel, `TerminateProcess` or taskkill | `os_win::process` (part exists: `process_alive`); the lock, the window scan and the dialog are new | port (question 8) |
| 19, 26-27, 31, 33-36 (:1405, 1070-1071, 1082, 1092-1101) | `qt.log`, the loggers (system, user, event), the activity log, the log level, the excepthook and error dialog, `error_report` (thread hook, faulthandler `crash.log`), watchdog ("Log When Not Responding"), trace and HidHide watches | `core::log` (exists; the panic hook exists), `core::trace` (exists; RUST-TRACE-CALLER-HOOKS open). Not on page 14, so these must be written (unverified that nothing exists): a Qt message handler into `qt.log`, the activity log, the watchdog, the crash file | port (question 2) |
| 22-23, 25, 67 (:1060-1068, 439-455, 1119) | `QApplication`; gc guard; `sys.setswitchinterval(0.0005)` and input thread start; runtime objects moved to the input thread | `app::shell` (QApplication), `core::input_thread` (exists). The gc guard and switch interval are Python-only. | wiring; the Python-only steps are dropped (question 3) |
| 28, 54, 69-72 (:776-994, 1263, 1134-1137) | `register_config_options`: about 30 settings by hand, plus each module's `register_options` (module_model, hidhide_setup, screen_saver_mode_model, trace, window_placement, device_map_options, hardware_profile, live_debug, update_model, highlight_option, control_api); `ensure_data_folders`; PluginManager; `action_models.register_all`; `purge_unused`; `update_action_priorities` | `core::config` (`Config`, `purge_unused` exist). Each owner's option list must be ported to Rust (one `register_options` per owner). Golden: a dump of Python's registry (section, group, name, type, default, description, order). | port with golden |
| 29-30, 32 (:1076-1091, 495-505) | Trace back on after a restart; Screen Saver Mode's `recover_at_start` (helper); HidHide `apply_on_start` | `core::trace::keep_on`, `core::screen_saver::disabler::recover_at_start`, `drivers::hidhide` (exist). The `hidhide_setup` rules (about 25 calls) are not on page 14. | wiring, plus a `hidhide_setup` port |
| 37-39 (:1103-1114) | `dill.DILL.init`; `joystick_devices_initialization` (vJoy too); `pairing.watch_bindings`, `device_aliases.watch_names` | `drivers::{DillSource, DllVJoy}` (exist), `core::modules`. A Rust device list owner ("device_initialization") is not on page 14: must be written. | port plus wiring |
| 40-53 (:1211-1261) | Qt set-up: logging filter rules, native text, AppUserModelID, icon, names, Segoe UI at `dp(15)`, BootstrapIcons font, `leave_text`, `window_titles`, the Rust UI module guard, the engine, the Style singleton, import paths | `app::shell` plus `ui_shim` (new C++: event filters, font database). `qt_guard` is not needed with one Qt. | port |
| 55-57, 74 (:1265-1270, 1178-1209) | `Backend` (EventListener, hooks, hot-plug timer), `profile_switch.use`, `newProfile`, then `--profile` / `openLastProfile` / `--enable` / `--start-minimized` | H25 `Backend` (in progress), `core::profile_model`, `os_win::event_hook` (exists), `app::runtime` | wiring (H25 is a prerequisite) |
| 58-66 (:1271-1316) | Context properties; What's New; `install_hardware_layout`; `install_defaults` (28 backends); Update model; Device Library model; DevicePhotoMaker | section 2b | per screen |
| 68 (:1121-1131) | Device initialization failed: `MainFailure.qml` with `errorString` | `app::shell` | port |
| 73, 75-80 (:1141-1176) | `Main.qml` with load warnings collected; update check at start; damaged settings, folder fallbacks and vJoy notices; window trace; debug frame; tray; `aboutToQuit` | `app::shell`, `core::updater` (exists; RUST-UPDATER-NET open), `core::config::take_notices`, `core::data_folder::announce_folder_fallbacks` (exist); window trace, debug frame and tray are screen 26 (H26, in progress) | wiring plus a C++ shim |
| 83-87 (:1424-1459) | OSC discovery (zeroconf); OSC always-listen port; Screen Saver Mode start; control API `attach_ui` and `start` | `os_win::osc_manager` (`open_always`, exists), `core::screen_saver` (exists), `core::control` plus `app::server` (exist for test mode; RUST-CTRL-WIRING normal mode open). Discovery has no Rust owner (question 5). | wiring; discovery is a port |
| 88 (:1462) | `app.exec()` | `app::shell` | wiring |

### 2b. Shutdown, in order (24 steps)

| Steps (lines) | What | Rust owner |
|---|---|---|
| S1-S2 (:1314, 1174) | Close the DevicePhotoMaker; release the tray | `ui` models' drop; `app::shell` |
| S3-S13 (:343-427) | `shutdown_cleanup`, once: EventListener `terminate` (hooks, hot-plug); stop the Run on the input thread (5 s); process monitor; OSC always-listen close; OSC discovery; text-to-speech; Screen Saver Mode; control API; Device Helper; `output.reset_drivers` (vJoy and Xbox released) | `app::runtime::shutdown` (new), calling `Wiring::stop` / `InputThread::stop(timeout)`, `OscManager` shutdown, `ScreenSaverMode::shutdown`, `app::server::close`, `DeviceDisabler` helper stop, `OutputModule` release, `WinKeySender::wait_sent` (RUST-SENDINPUT-WAIT normal program) |
| S14-S19 (:1463-1477) | Log "Terminating Gremlin"; `threads.shutdown`; `deferred_write.flush_all`; `history.close`; flush again | `core::threads::shutdown` (exists), `Config::flush` (exists, RUST-CFG-CALLER-HOOKS), `History::shared` `close` (exists, RUST-HISTORY-WRITER) |
| S20-S22 (:1478-1501) | Unlock the instance lock; start a pending installer; restart with `QT_ENABLE_HIGHDPI_SCALING` put back | `app::shell`; `core::updater` plus `ui::update` (`update_start_pending_install` exists in `python.rs`) |
| S23-S24 (:1502-1537, 1505) | `release_qt` under a 3 s quit guard (hide windows, `engine.deleteLater`, gc, `app.shutdown`), then `os._exit(0)` | `app::shell`: drop the engine before the application (the input_tester `Window` order), the quit guard on a `core::threads` timer, then `std::process::exit` |

### 2c. The Rust screens' Python backends (`gremlin/ui/rust_install.py`)

There are 31 `install_*` functions: 28 default ones in `_DEFAULT_ORDER` (:62) plus `install_option_models`,
`install_options_window` and `install_device_library`. There are also 4 `new_*` factories, 35 backend classes
and 8 relay classes. Together they call about 105 distinct Python owner modules. The table groups the calls by
owner. The second column counts how many backends use that owner. "Rust owner" says what exists on page 14, or
"must write".

| Owner group (Python modules) | Backends | Main call sites (rust_install.py) | Rust owner | Kind |
|---|---|---|---|---|
| **Notice hub**: `gremlin.signal` (profileChanged, bindingsChanged, configChanged, moduleFilesChanged, deviceNamesChanged, logicalDevice*, osc*, xboxPadsChanged, inputItemChanged, actionsChanged, showNotification), `event_handler.EventListener` (joystick_event, device_change_event, keyboard_event), `InputModuleRuntime().event/key_event`, `code_runner.run_control()` runStarted/Stopped, relays (`_LibraryRelay`, `_OscCardRelay`, `_ModulesFeed`, `_KeyForwarder`, `_LogicalHub`) | signal 17, event_handler 9, runtime 5 | :149, 427-428, 6617-6636, 5623-5653, 7439-7456, 7624-7639, 7063, 4071-4079 | must write: `core::notices` (topic list, direct vs queued delivery, writer-order rule). The Rust side already exists as each screen's `*_notice` / `*_changed` entry (for example `module_python.rs:28`). | port; golden = the notice order the screens' tests already pin (page 03 section 12, OSC writer-order rule) |
| **Configuration**: `config.Configuration` value/set/register/exists/data_type, the option modules (`ui_scale_option`, `windows_scale_option`, `highlight_option`, `log_option`, `option.OptionsWindowBackend`), `window_placement.split_ratio/save_split`, `settings_layout` titles, `ui.live_debug` choices | config 8, others 1-3 | `_OptionBackend` :153-212, :256, 1218-1276, 5707-5729, 8549-8602, 3340-3370, 3831-3836 | `core::config` (exists; `use_hooks`, `defer_saves`, `flush` not called: RUST-CFG-CALLER-HOOKS). The option registrations are a port (2a step 28). `window_placement` is not on page 14: must write. | wiring plus port |
| **Open profile and profile model**: `shared_state.current_profile` (inputs, library snapshot/restore/release/draft/commit/discard/create/get_action, get_input_item, drop_inputs, bindings_fingerprint, scripts ScriptManager, settings), `profile.VirtualAxisButton`, `binding_summary` (editing_locked, item_note, leaves, sequences), `pairing`, `usages.iter_usages`, `input_cache.DeviceDatabase`, `profile_switch`, `has_unsaved_changes` | shared_state 13, pairing 5, binding_summary 4 | `_LayoutProfileBackend` :6681-6946, :3024-3255, 3905-3966, 5112-5404, 7964-8267, 8395-8448 | `core::profile_model` (`ProfileModel`, `library_ops`, `scripts`, `validity`: exist), `core::usages`, `core::references` (exist). `pairing`, `binding_summary`, `input_cache` and the editing-lock rule are not on page 14 (unverified; the H24 layout rules may hold parts). | wiring (RUST-STAGE-J-WIRING item 1: `validity::rules()` into `LoadContext.rules`, `note_outside_edit` = RUST-PROFILE-NOTE-OUTSIDE, `CreateEnv`); the rest is a port |
| **Device Library and its edits**: `device_library` (24 calls), `library_copy` (7), `library_swap`, `library_profiles`, `library_undo`, `device_forget`, `threads.track` | 1 (big) | `_DeviceLibraryBackend` :1524-1759 | `core::library`, `library_copy`, `library_swap`, `library_profiles`, `library_build` (exist). The ports `ProfilePort`, `PackPort`, `BuildPort`, `StickPort`, `SwapStore`, `LibraryEnv`, `HistoryPort` need app implementations (RUST-LIBRARY-PROFILE-OPS). `device_forget` is not on page 14. | wiring; `device_forget` is a port |
| **Module store**: `modules.store` (about 35 calls in `_ProfileHardwareBackend`, about 25 in `_ModulesBackend`), `module_file.write_bytes/report_refused`, `claim`, `registry`, `ids`, `hardware.device_info/plugged_in`, `calibration` (write_axes, values), `output` (vJoy state/claims, Xbox pads), `gate`, `logical_device_file`, `device_zip` (build/import gtemplate), `auto_mapping_tool` | store 11, claim 7, output 6, hardware 5, ids 4 | :289-370, 5816-6485, 7258-7372, 8454-8502, 8645-9146, 4133-4310, 9267-9342 | `core::module_store`, `module_file_io`, `history_modules` (MODFILE-IO, exist; `ModuleStoreHooks` and `ModuleHistoryEnv` not wired), `core::modules` (claims, gate, calibration, `OutputModule`: exist), `device_zip::template` (exists; RUST-GTEMPLATE-WIRE), `device_pack` (exists; RUST-PACK-IMPORT-WIRE: `PackStore`, `PackWorld`). Calibration write-back: RUST-H5-STORE. | mostly wiring; `update_path`'s side effects (`device.json` sync, output refresh, `moduleFilesChanged`) are a port (RUST-H5-STORE) |
| **Logical Device store**: `logical_device.LogicalDevice()` memento/restore/groups/place/sort/set_user_label/delete/create_many, `resolve_logical_reference` | logical_device 3 | :7659-7798, 3130-3163, 3894-3897 | `core::wiring::LogicalDevice::from_rows` (load only). The editing store must be written. | port with golden (store steps, as for MODFILE-IO's 32 store steps) |
| **OSC files and runtime**: `osc_device_file` read/write server, targets, feedback, inputs, `new_id`, companion target; `osc.OscDevice().rows` (rows/by_uid/layout/set_layout/to_dict/load_dict/delete); `OscRuntime` (listenInfo, incoming, live, take_press, send_test, hold_open/release_open); `osc_traffic`, `osc_pattern`, `osc_discovery`, `osc_companion_check`, `ui.osc_option` senders, `ui.osc_feedback_model`, `ui.osc_device_model` | osc 5, osc_device_file 4 | :4504-5079, 9517-9885 | `os_win::osc_manager`, `osc_net`, `osc_traffic`, `core::osc_rows` (load), `app::osc_host`, `app::osc_feedback` (exist). Writers: RUST-OSC-FILE-WRITERS (must write; each writer calls `Engine::osc_file_changed`). Row editing, discovery and the companion check are not on page 14: must write. | port (writers, row edits) plus wiring |
| **History**: `history` (entries, summary, clear_all, add_written_listener, add_cleared_listener, begin_group/end_group), `history_restore` (describe, restore, the private text helpers) | history 3 | `_HistoryBackend` :1328-1486, :1805, 6235-6239, 1738-1741 | `core::history` (`History::shared`, `describe`, `restore`: exist; RUST-HISTORY-WRITER). The listeners are the notice hub. | wiring |
| **Search, Health, binding edit**: `search_index.default_index` (rows, status, rebuild_open, refresh_sources, listeners), `search_query` labels, `health` (findings, counts, watch_devices), `binding_edit` (describe, remove_binding, change_vjoy_target, undo, device_name) | 2 each | `_SearchBackend` :2227-2586, `_HealthBackend` :2626-2917 | `core::search_index`, `search_query`, `health`, `binding_edit` (exist; `EditEnv` and `Labels` are the app's to implement) | wiring |
| **Screen Saver Mode**: `ui.screen_saver_mode_model` (the Python manager, disabler, test, detection, `WindowsApi().input_devices`), `hid_report_scan.scan`, `power_requests` | 1 (big) | `_ScreenSaverBackend` :1854-2214 | `core::screen_saver` (`ScreenSaverMode`, disabler), `os_win::{screen_saver_win, hid_report_scan, power_requests, device_watch_win}` (exist; RUST-SSM-REST: the one-instance managers, `MainTimer`, display-state routing and `recover_at_start` are not wired) | wiring |
| **OS and driver jobs**: `device_reset` (list, running games, reset with pnputil, `device_reset_log`), `drivers`/`driver_jobs` (vJoy devices, busy), `device_disable._real_launcher`, `shutdown.exe`, `hidhide_setup` (about 25), `hidhide_driver` (about 12), `process_paths` (running images, path problems, tester entry), `diagnostics` (collect, save), `QDesktopServices.openUrl`, `joy.cpl` | 1 each | :491-641, 568-641, 680-1319, 3764-3809, 4000-4012, 4413 | `drivers::hidhide` (driver client, exists), `helper::drivers`/`jobs` (exist), `drivers::tester_probe` (process list, read only). `device_reset`, `device_reset_log`, `hidhide_setup`, `process_paths`, `diagnostics.collect` and the start-up entry are not on page 14: must write. Opening a URL and starting `joy.cpl` go through `ui_shim` or `std::process`. | port |
| **Logs and trace**: `log_feed`, `input_monitor`, `activity_log`, `trace` (about 30 calls), `trace_targets`, `util.logs_dir`, the logging handler truncate | trace 6, activity_log 3 | `_LiveLogBackend` :3287-3452, `_InputMonitorBackend` :3458-3498, `_TraceBackend` :3501-3755, `_DebugModeBackend` :3812-3870 | `core::trace` (exists; RUST-TRACE-CALLER-HOOKS), `core::log::SystemLog` (ring, exists). `log_feed` (sequence numbers over the ring), `input_monitor` and `activity_log` are not on page 14: must write. | port plus wiring |
| **Qt picture and window work** (H23-QT-PICTURES, page 07 section 10): `ui.hardware_profile.color_at`, `start_area_export`, `print_area`, the clipboard functions, `png_bytes`, `adjusted_photo_url`, `_image_files`; `ui.device_photo._with_key`, `_temp_dir`; `QImage`/`QImageReader`/`QStandardPaths`; `shiboken6` wrap/unwrap (:3178-3212, 6650-6654, 6919-6920); `ui.backend.Backend.instance` (edit lock, :6650); `ui.profile.InputItemModel` (the pane stays Python, :6687); `ui.control_layout.input_scan` (:6796) | ui.hardware_profile 5, ui.device_photo 2 | :9165-9251, 9334-9393, 9046 | must write: C++ in `ui_shim` (pictures, print, clipboard, window grab). `shiboken6` goes away when every object is Rust. `InputItemModel` and `input_scan` must move (H24 or H25 follow-up). | port |
| **Scripts**: `user_script` variable kinds, `start_notifier.started`, `keyboard.key_from_code` | 1 | `_ScriptsBackend` :3001-3271 | `core::profile_model::scripts`, `core::keys`, `gremlin_scripting` (exist) | wiring |
| **Small leftovers**: `common.input_to_ui_string`, `axis_names`, `key_names`, `device_aliases.display_name`, `util.get_code_version/resource_path/export_dir`, `write_failure.export_failure`, `error.GremlinError`, `clock`, `threads.assert_main` | 1-4 | many | partly exist (`core::references::input_label`, `fingerprint`, `dest_text`); the rest are small ports | port |

### 2d. Open page-14 items this plan closes

RUST-STAGE-J-WIRING (items 1-5), RUST-RECOVERY-WIRING, RUST-PACK-IMPORT-WIRE, RUST-GTEMPLATE-WIRE,
RUST-MODULES-APP-CALLS, RUST-OSC-FILE-WRITERS, RUST-PROFILE-NOTE-OUTSIDE, H23-QT-PICTURES (page 07), and on
the way RUST-CTRL-WIRING (normal mode), RUST-CFG-CALLER-HOOKS, RUST-TRACE-CALLER-HOOKS, RUST-HISTORY-WRITER,
RUST-H5-STORE, RUST-HOST-TRAITS (real hosts), RUST-SSM-REST (app wiring), RUST-DRV-XBOX-OWN-PADS (app
side), RUST-UPDATER-NET and RUST-LIBRARY-PROFILE-OPS.

## 3. Rust owners: what exists, what must be written

A **port** follows the stage F and H pattern: the Python file is the reference, a `test/golden_files/make_*.py`
generator writes the expected values from Python, and a Rust test compares byte for byte. A frozen Python copy
goes under the crate's `testdata/` when the Python file is about to be deleted. **Wiring** means implementing a
trait that already exists over owners that already exist, tested through the app's tests and the behaviour suite.

| Group | New or changed files (one owner each) | Ports (golden) | Wiring |
|---|---|---|---|
| A Shell | `app/src/shell/{mod,startup,quit,instance,dialogs}.rs`; `ui_shim/src/app.cpp` (QApplication, tray, font, event filters, Qt message handler) | second-copy rules, start-failure path, quit order, `qt.log` handler, error dialog | QML engine, context properties, the flags |
| B Notice hub | `core/src/notices.rs` (+ tests) | `gremlin/signal.py` topics and delivery (direct or queued), with the writer-order rule | each `ui` model's notice entry subscribes |
| C Runtime | `app/src/runtime/{mod,devices,hosts}.rs`; `os_win` real hosts (speech, sound, launcher) | `device_initialization` (device list, vJoy check notices), `event_handler` hot-plug | `test_mode.rs`'s build over real drivers; `DllXbox::with_own_pads`; Screen Saver Mode wiring; control API normal mode |
| D Profile and Library | `app/src/profile_host.rs`, `app/src/library_host.rs` | `pairing`, `binding_summary`, `input_cache`, `device_forget` (if not covered by H24 rules) | `LoadContext.rules`, `note_outside_edit` at Python's `note_edit` sites, `CreateEnv`, recovery timer and hooks (RUST-RECOVERY-WIRING), the Library ports, `EditEnv`, `Labels` |
| E Stores | `app/src/store_host.rs`; `core/src/logical_store.rs`; `core/src/osc_files.rs` (writers) | Logical Device editing store, OSC file writers, `update_path` side effects | `ModuleStoreHooks`, `ModuleHistoryEnv`, `TemplateEnv`, `PackStore`/`PackWorld`, calibration write-back |
| F History, config and logs | `app/src/history_host.rs`; `core/src/log_feed.rs`; `core/src/activity_log.rs`; `core/src/input_monitor.rs`; `app/src/option_registry.rs` | option registry dump, `log_feed`, `activity_log`, `input_monitor`, watchdog | `History::shared` plus `close`, `Config::use_hooks/defer_saves/flush`, `trace::register_options/attach_config/init_global/keep_on` |
| G OS jobs | `os_win/src/{device_reset,process_paths,diagnostics,startup_entry}.rs`; `drivers/src/hidhide_setup.rs` | each Python module (golden from Python with fakes) | none |
| H Qt pictures and windows | `ui_shim/src/{pictures,print,clipboard,windows}.cpp` and their `ffi.rs` lines; H26 window plumbing | `hardware_profile` picture functions (golden PNG bytes where deterministic; the `photo_url` golden caveat on page 07) | the control API window tools |
| I Network | `core`/`os_win` modules for HTTP (updater), OSC discovery and the companion check | `updater` download, `osc_discovery`, `osc_companion_check` | none |
| J2 Screen backends | `ui/src/backends/<screen>.rs`: one file per screen, 31 in all, each implementing that screen's trait over groups A to I | none (the rules are already Rust) | all |
| T Tests (test-only) | `test/behaviour/*`, `tools/parity_corpus.py`, new `test/parity_ui/` | the option registry and notice-order goldens | the parity gate (section 5) |
| DOC Spec, map and Help | `claude/program-map/*`, Help topics that name Python | none | none |

## 4. Order and split

**Contract first (sequential, lead plus one study agent).** J0 writes `claude/plans/rust-port-stage-j-contract.md`.
It holds the `AppContext` shape (the owners the app holds, and which thread each lives on), the notice hub's API
(topics, payloads, direct or queued), the `ui` feature split (`qt` / `pyext`), the trait list per screen (from
`python.rs`), the file owners in the table above, and the answers to questions 1, 4 and 6.

**How the owners move (question 4, recommended a).** Each Python owner moves to Rust for the whole process while
the hybrid still runs. The Python module becomes a thin facade over the Rust owner through `gremlin_ui` (PyO3, the
`pyext` feature), so every file always has exactly one writer. Each move is live-tested in the installed hybrid,
like the stage H screens. The switch at the end then only deletes the facades and the PySide6 shell. This matters
because during the hybrid both Python's `Configuration` and a Rust `core::config` could write `configuration.json`;
moving one owner at a time keeps a single writer for each file.

| Wave | Agents (one owner per file) | Depends on | Parallel? |
|---|---|---|---|
| J0 | contract (lead plus 1 study agent) | the answers to questions 1, 4, 6 | no: everything waits on it |
| J1 | A Shell, B Notice hub, C Runtime, E Stores, F History/config/logs, G OS jobs, H Qt pictures, I Network, T tests, DOC (10) | J0 | yes. Only B is depended on by others: D and J2 subscribe to it, so B goes first in the wave with its API fixed by J0. |
| J1b | D Profile and Library | B, E (the module store hooks) | starts as soon as E's `store_host` API is in |
| J2 | screen backends in waves of 8 (4 waves): wave 1 = the screens whose owners are all wiring (Search, Health, History, Xbox Setup, Options rows, Options window, Auto Mapping, Scripts); wave 2 = Device Library, Calibration, Modules, Xbox page, Viewer, OSC Monitor/card/info; wave 3 = OSC server/companion/feedback/layout, Live Log/Trace/Diagnostics/Debug, Keyboard, Logical layout, Hardware layout, Screen Saver Mode; wave 4 = Reset Devices, Drivers, HidHide, Device Map + photo maker, Device Pack, Update, What's New, edit lock | each screen's owners from J1 | yes, within a wave (one file per screen) |
| J3 | the switch: `app::main` normal mode, packaging per `rust-port-packaging.md` (all a), the facades and PySide6 shell deleted | the parity gate (section 5) | no: one batch |

Must be sequential: J0 before everything; B before any screen backend; H25 (main window) and H26 (window
plumbing) must be finished before J3, and the stage H screens in progress (21, 24 rest, 25, 26) before their J2
backends; the parity gate before J3; J3 is one batch. Stay within about 8-10 agents at once (CLAUDE.md), so J1
runs as 10 agents with T and DOC light, and J2 runs in waves of 8.

## 5. Parity gate and the switch

Gate (all green before J3):
1. **Behaviour suite on both programs in CI.** `tools/parity_corpus.py` already runs `test/behaviour` (185 tests)
   on the Python program and on `gremlin_app.exe --test-api`, compares `test.read_outputs` and `state`, and
   `tools/parity_baseline.json` is empty (0/185 differences, PARITY-FIX). It stays the gate. It must still be
   0 once test mode builds through `app::runtime` (question 1).
2. **Saved files.** Every golden generator under `test/golden_files/` (profiles, config, module files, History,
   Library, packs, gmap, templates, keys) passes against the Rust owners, plus the new option-registry and
   notice-order goldens from J1.
3. **Screens.** Each screen's golden tests (frozen Python copies under `ui/src/**/testdata/`) pass with the Rust
   backend in place of the Python one. The window tests that drive PySide6 today are re-pointed to the control
   API window tools (`gremlin_window_*` calls) so they can run against both programs (question 5).
4. **Live check** (memory rule "build, install, test before CI"): build, silent install, `gremlin-ctl` state, Run
   start/stop, open/read/close of every window, clean logs.
5. **CI once at the end** (memory rule): one push, one CI run, fix what it finds.

The switch (J3):
- `joystick_gremlin.py`, `input_tester.py`, `gremlin/rust_ui.py`, `gremlin/ui/rust_install.py`, the `pyext`
  feature and the PySide6 dependency are retired. What happens to the rest of `gremlin/` is question 7.
- The program is `gremlin_app.exe`, renamed `gremlin_platforms.exe` by packaging. The installer follows
  `rust-port-packaging.md` (flat layout, `program-files.txt`, `qt.conf`, embedded Python with `._pth`, Qt by
  `qt_fetch.py` plus windeployqt). `joystick_gremlin.spec` and its two guards go in the same batch (packaging risk
  table). `release-exe.yml` builds with cargo and `tools/package_native.py`.
- Spec pages: every statement that names Python program internals is re-read (questions 2 and 3). Page 14 gains
  the app's normal mode. The map's file lists drop the deleted Python files (the guard
  `test_program_map_covers_files.py` checks this).

## 6. Risks and mitigations

| Risk | Why | Mitigation |
|---|---|---|
| Threads and the GIL | Today PySide lets the GIL go inside C++ calls, which gave the RUST-UI-GIL crash. During J1/J2 a facade (question 4 a) is a new Python-to-Rust-to-Python path. | Every facade goes through the one `with_gil`; no Rust lock is held across a Python call (rule from MERGE-B4/B5). After J3 only `gremlin_scripting` takes the GIL, on the input thread, for scripted inputs (decision 4a). |
| Shutdown order | Python ends with `os._exit(0)` after a 3 s quit guard (`release_qt`). Rust must drop QML objects before the engine, the engine before the application, stop the Run before the drivers are released, and close History after the threads stop. | `app::shell::quit` mirrors S1-S24 in order and gives each step a bound (`core::threads` timers). One test drives the order through log lines (the Python order is the golden). Python (scripts) is never finalized: the process exits with the interpreter alive, because finalizing with script threads still running can hang. |
| Crash handling | 01 S100 needs every thread's stack in `crash.log` (faulthandler). A Rust panic is caught by `install_panic_hook`, but a crash inside a driver DLL or Qt is not a panic. | Question 2. Either a minidump through `SetUnhandledExceptionFilter`/`MiniDumpWriteDump` (Windows feature `Win32_System_Diagnostics_Debug`; `unsafe` only in `os_win`) with a `crash.log` line naming it, or in-process stack walks. `.pdb` files are kept as CI artefacts (packaging plan). |
| Not responding | Python's watchdog logs the main thread's stack when the window stops answering. | Port `watchdog` (group F) as a `core::threads` watcher that pings the Qt thread. Its stack dump depends on question 2. |
| Notice semantics | The screens rely on Python signal order (direct vs queued, writer-order). | The hub's API is fixed in J0, and its order tests come from the existing screen goldens before any screen moves to it. |
| Widgets for the tray | `cxx-qt-lib` here has no `qt_widgets`. | Question 6. |
| DLL search order | PyInstaller's runtime hook hides this today. | `SetDefaultDllDirectories` first thing in `main`; drivers loaded by full path (packaging risk table). |
| Test coverage at the switch | Tests that import `gremlin.*` or drive PySide6 stop working when Python is gone. | Question 5: move them onto the control API before J3, so the gate (section 5 item 3) shows they pass on both programs. |
| Size | 31 backends, about 105 Python owner modules, 88 start-up steps. | Owner groups and waves (section 4). Each wave ends with quick tests and a map pass. |

## 7. Effort

Quoted from `claude/timings.md`, naming the kind. There is no timing data for stage J as a whole.

| Step | Kind in timings.md | Figure |
|---|---|---|
| J0 contract | "Review / read-only study" (rules of thumb): 5-10 min with parallel agents; J-PLAN itself took about 13 min | 5-10 min, plus a lead pass (no timing data; rough guess 10 min) |
| J1, per agent | "Rust port agent" (rules of thumb): 5-10 min. The bigger 2026-12-11 rows: GAP-* 5-24 min, MODFILE-IO 20 min, R-SSM 23 min, follow-ups 2-30 min | 5-25 min per agent; a wave of 10 with follow-ups about 30-60 min (rough guess built from those rows) |
| J1 merge | "agent merge" rows 2026-12-11/12: MERGE-B4 22, MERGE-B5B 48, MERGE-1517 36, MERGE-22 31 min | 20-50 min per merge |
| J2, per screen backend | "agent screen port" rows: H12 17, H18 15, H9 23, H8 24, H17 31, H19 49, H25 45-49 min | 15-50 min each; 4 waves of 8 plus a merge each: about 4 × (50-100 min) |
| Quick tests per batch | "quick tests" rows: 10-18 min | about 6 batches |
| Build, silent install, live test | row 2026-12-11 "Batch 3 rebuild + silent install + live test": 9 min | per batch |
| CI | rules of thumb about 25 min; rows 22-33 min | once at the end, plus fix runs |
| J3 switch (shell, packaging, deletions) | no timing data | rough guess 2-4 h |

Total: no timing data for stage J. Adding up the rows above gives a rough guess of 10-18 hours of agent and lead
time.

## 8. Questions for the user (none decided)

1. **What test mode is after the switch.**

   Today the Rust test mode is a headless engine on fakes (`app/src/test_mode.rs`, 1,319 lines). Python's test
   mode is the whole program, window included, on fake drivers and clock (13 S32-S37).

   - a) Recommended: one program. `--test-api` builds the same `app::runtime` and shell over fakes, as Python
     does. The headless engine's pieces move into `app::runtime` and test mode only swaps the fakes in, so parity
     tests what ships. Effort: no timing data; rough guess 1-2 "Rust port agent" slots (5-10 min each) plus a
     follow-up.
   - b) Keep the headless engine as it is and add the normal mode beside it. Less work now, but two build paths
     can drift apart, and parity then does not test the shipped path. Effort: none now.

2. **Crash file (01 S100: "every thread's stack to crash.log").**

   This is a spec change: Rust has no faulthandler.

   - a) Recommended: a minidump (`crash-<time>.dmp`) through `SetUnhandledExceptionFilter`, plus one `crash.log`
     line naming it, with `.pdb` files kept by CI. S100 is reworded. Effort: "Rust port agent", 5-10 min.
   - b) Walk every thread's stack in the crashing process and write text to `crash.log` (dbghelp; riskier inside
     a crashing process). Effort: no timing data; rough guess 30-60 min.
   - c) The panic hook only. Driver and Qt crashes would not be recorded. Effort: none.

3. **Spec statements that name Python (01 S98a, S182, and any others the DOC agent finds).**

   S182 sets Python's thread switch interval. S98a says "Errors in Python code run by windows".

   - a) Recommended: reword both in J3 to what the Rust program does. S182 becomes "the input thread never waits
     on the window's code; scripts take the GIL only for scripted inputs". S98a becomes "errors in window code and
     QML warnings reach system.log and qt.log". Script errors stay as today. Effort: "agent docs", 3-8 min.
   - b) Drop S182, keep S98a for script errors only. Effort: 3-8 min.

4. **How owners move during the hybrid.**

   - a) Recommended: owner by owner. Each Python owner (Configuration, module store, History, ...) becomes a facade
     over its Rust owner inside today's PySide program, so there is always one writer per file, and each step is
     live-tested. Effort: the J1 figures plus about 1 extra "Rust port agent" (5-10 min) per owner for its facade.
   - b) Build the Rust owners only inside `gremlin_app` and switch everything at once in J3. Less facade code, but
     nothing is live-tested until the switch, and a failure at the switch is large. Effort: J1 without the
     facades; J3 grows (no timing data).

5. **The PySide6-driven window and journey tests.**

   - a) Recommended: before J3, re-point the window and journey tests to the control API window tools
     (`window.open/read/press/close`), so they run against both programs and form gate item 3. Retire only the
     tests that test Python internals. Effort: no timing data; rough guess several "agent fix" slots (3-8 min each)
     per test family.
   - b) Leave them on the hybrid and delete them at J3. Coverage drops at the switch. Effort: none now.
   - c) Rewrite them as Rust tests. Effort: no timing data; large.

6. **Tray and widgets.**

   - a) Recommended: a C++ `QApplication` plus `QSystemTrayIcon` in `ui_shim` (Qt6Widgets.dll stays in the
     package), the same as today's tray. Effort: "Rust port agent", 5-10 min, plus a follow-up.
   - b) A Win32 tray (`Shell_NotifyIcon`) in `os_win` and `QGuiApplication` only (Qt6Widgets.dll dropped). The
     menus would have to be redrawn the same way; the tray rules on page 01 would be re-checked. Effort: no timing
     data; rough guess 30-60 min.

7. **The Python sources after the switch (`gremlin/`, `action_plugins/` and so on).**

   Golden generators (`make_*.py`) import them to write the expected values.

   - a) Recommended: delete them from the program and keep a frozen copy as reference under `reference/python/`.
     It is not shipped and not mapped as program code, and the generators keep working against it. It is removed
     when the user says so. Effort: "agent docs/refactor", 5-10 min.
   - b) Delete them at J3. The goldens become fixed files that can no longer be regenerated. Effort: 3-8 min.
   - c) Leave them in place, unused. The map guard and the spec-line rule keep treating them as program code.
     Effort: none.

8. **Second-copy check.**

   Today it uses `QLockFile` plus `EnumWindows`, Toolhelp32, a PowerShell `Get-CimInstance` scan and taskkill
   (`joystick_gremlin.py:1319-1358`).

   - a) Recommended: port it as it is (lock file, window scan, Toolhelp32, `TerminateProcess`), with the same
     prompt. Keep the PowerShell scan only if the Python code shows a case Toolhelp32 misses. That is unverified;
     the port agent checks and reports. Effort: "Rust port agent", 5-10 min.
   - b) A named mutex in place of the lock file. Simpler, but it changes how a stale lock behaves, which would be
     a spec check on page 01. Effort: 5-10 min plus a spec read.

Also needed before J1: the Rust crates for the network jobs (updater HTTP, OSC discovery/zeroconf, sound,
text-to-speech; RUST-UPDATER-NET, RUST-HOST-TRAITS). A short study can name them, with `cargo deny` checked,
for the user to choose from. Effort: "read-only study", 5-10 min.

## Decisions (user, 2026-12-12: "approved." to the 8 questions as restated, all option a)
1. D-RUST-J-TESTMODE: a) one program; test mode builds the real runtime and shell over fakes.
2. D-RUST-J-CRASH: a) minidump crash-<time>.dmp plus one crash.log line naming it; CI keeps .pdb files; 01 S100 reworded at J3.
3. D-RUST-J-PYSPEC: a) 01 S182 and S98a reworded at J3 to what the Rust program does (texts in section 8 question 3).
4. D-RUST-J-HANDOVER: a) owner by owner; each Python owner becomes a facade over its Rust owner inside today's program, one writer per file, each step live-tested; then the switch.
5. D-RUST-J-WINDOW-TESTS: a) window and journey tests move onto the control API window tools before J3 and join the parity gate; only tests of Python internals retire.
6. D-RUST-J-TRAY: a) Qt's QSystemTrayIcon through a C++ QApplication in ui_shim; Qt6Widgets stays in the package.
7. D-RUST-J-PY-SOURCES: a) after J3 the Python sources leave the program; a frozen reference copy under reference/python/ (not shipped, not program code) keeps the golden generators working; removed only when the user says so. **2026-12-21 (user): the Python program is no longer maintained; reference/python, the frozen copies and the generators are retired; the saved answers stay as the Rust tests' expected results, kept by hand.** (TMP-31, TMP-32 removed.)
8. D-RUST-J-SECOND-COPY: a) ported as is (lock file, window scan, Toolhelp32, TerminateProcess, same prompt); the PowerShell scan kept only if the port agent shows a case Toolhelp32 misses.
9. D-RUST-J-CRATES (user, 2026-12-12: "approved as recommended"): a) updater over WinHTTP (the `windows` crate; keeps Python's Windows proxy and certificate trust); OSC discovery mdns-sd 0.22; Play Sound rodio 0.23 with only playback, wav, mp3, vorbis, flac; text to speech through the `windows` crate's WinRT SpeechSynthesizer (same voices as Python's QTextToSpeech winrt). Added by the lead with `cargo deny` before groups C and I start (claude/audits/2026-12-12-rust-crates-network).
10. D-RUST-J-WINDOW-TOOLS (user 2026-12-12, "approved as recommended", all a): (1) the control API gains the missing window tools listed in `rust-port-window-tests.md` (keys and focus, row/canvas/right-click/drag, geometry and colour in window.read, resize, combo/spin/slider set, open popups, tray read, safe clipboard; test-only ones — device rig, driver states, dialog answers, QML timer stepping, restart on the same folder — only in test mode), recorded on page 13 (S37 area) before code; the window/journey families move onto them through J2 in the list's order. (2) The 50 stand-alone QML piece tests (family N) move to Qt Quick Test (qmltestrunner), no Python. (3) Journey j11's random model walks move to Rust tests over the Rust models.
11. D-RUST-J-BUILD-WHOLE (user 2026-12-12, "approved."; replaces the owner-by-owner live-tested approach of decisions 4 and the J1/J2 hybrid wiring): the rest of the port builds the Rust program completely. Each remaining owner and screen backend is proven by golden tests against the frozen Python program (and race tests) only — no thin Python covers, no early switch-on in the hybrid, no hybrid-only fixes (wrap-point moves stopped; module store and profile facades dropped; recovery-copies early move dropped). Then the Rust program is assembled (J3: app::main normal mode, the shell, the runtime, every screen installed) and tested as a whole: the parity check, the screen tests moved onto the control API window tools (D-RUST-J-WINDOW-TOOLS), a silent install and live check; then fix what they find. The Python program stays untouched as the reference. Work already done (facades in main) is deleted at J3 as planned.
12. D-RUST-J-FIX-BOTH (user 2026-12-12, "b, yes fix them both when we find a bug"): decision 11's 'Python stays untouched as the reference' does not cover bugs — a Python bug the port finds is still fixed in BOTH programs, test first, with a section 10 line, so the two stay identical until the switch.
13. D-RUST-J-PY-BUG-LOG (user 2026-12-12, "approved"; replaces decision 12): stop changing the Python program on the rust-port (hybrid) branch. Every Python bug the port finds is recorded in `claude/audits/python-bug-log.md` (what goes wrong and how to trigger it, cause with file and function, the fix, the test with its code where we have it, the rust-port commit if one exists) so it can be applied in the main Python repository. Rust gets the correct behaviour (test first) and the log notes that Rust differs from the frozen Python on purpose. Test files under `test/` may still change when a Rust move needs it. The Python fixes already committed on rust-port stay and are back-filled into the log.
14. D-RUST-J-ASSEMBLE-EARLY (user 2026-12-12, "a"): stop testing on the hybrid. The screen-test family conversions pause after FAM-4 and resume once the Rust program starts, checked against both programs side by side then. Merges run Rust tests, golden tests and the guard tests only (no Python tests of the hybrid). J3 assembly starts now: app::main normal mode with the shell, the runtime and every built screen backend's install(), the rest added as they land, so the Rust program starts as early as possible.
