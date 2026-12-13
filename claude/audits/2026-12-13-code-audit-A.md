# Code audit A: Python program vs Rust program (pages 01 app shell, 02 devices and input, 04 profile and modes)

Auditor CODE-A, 2026-12-13, 08:48 to about 09:00 (clock). Read-only. Python = branch `fu21-j3`, Rust = branch `fu21-b9`
(both unpacked with `git archive` into the scratchpad, searched with Grep). Method: Python start-up (`joystick_gremlin.py`
`JoystickGremlinApp.__init__`, `main`, `shutdown_cleanup`), `gremlin/ui/backend.py` (every signal connection), the hybrid glue
`gremlin/ui/rust_install.py` (every `install_*`, forwarder and relay), `trace_model.py`, `error_report.py`, page 02/04 section 8
statements; for each, the Rust counterpart and a production caller path from `main.rs` -> `shell::program::run` ->
`build_app` / `install_screens` / `install_main_window`. A second, mechanical pass listed every `pub fn` in the `ui`, `app`,
`core`, `os_win` and `drivers` crates that has no caller outside tests and read the ones that match Python behaviour.

Coverage statement: the three pages hold hundreds of behaviours; this audit traced the whole start-up and quit order, every
signal connection of the Python Backend, every `install_*` of `rust_install.py`, the QML context properties and QML types,
and the two dead-function sweeps. It did not re-compare the inner logic of every parity-tested rule (the port has golden tests
for those). Anything not listed below as a finding was either traced OK or not examined (see "Not examined").

## Summary count per class

| Class | Count |
|---|---|
| NOT-WIRED (Rust part exists, no production caller) | 5 |
| MISSING (no Rust counterpart) | 2 |
| DIFFERS (behaves differently) | 1 |
| ACCEPTED (in rust-port-differences.md, not reported) | 0 found on these items |
| OK (ported and wired) | see the compressed list (about 60 checked behaviours) |
| UNVERIFIED | 0 in the table; "Not examined" lists what was not read |

## Findings (every non-OK item)

User-visible first. "Spec" = program-map statement the item implements.

| # | Page | Python file:function | Rust file:item | Class | Evidence | User-visible effect | Suggested fix |
|---|---|---|---|---|---|---|---|
| 1 | 01 (and 09) | `joystick_gremlin.py:1381` `_osc_open_always` (called at `:1452`), quit `:384` `OscRuntime.close_always()` | `native/crates/os_win/src/osc_manager.rs:385` `open_always`, `:395` `close_always`; start step `shell/program.rs:1204` `start(Step::OscAlwaysListen)` | NOT-WIRED | `Step::OscAlwaysListen` has no part: `runtime/mod.rs:505-560` inserts EventListener, RunStop, TextToSpeech, ScreenSaverMode, DeviceHelper, ControlApi, Drivers, NoticeHub only; `screen_ports.rs:274` adds only `OscDiscovery`; `Runtime::start_step` (`runtime/mod.rs:770`) returns Ok for a step not built. `open_always` / `close_always` are called only from tests (`grep` over `native/crates`). `always` is set only by `open_always` (`osc_manager.rs:388`). | With "Listen for OSC messages" on, the OSC port is not opened at program start (D-09-OSC-ALWAYS-LISTEN). It opens only when a Run uses OSC inputs, a Listen is on, or a window holds it. This is a likely root cause of early-look finding 9 ("OSC does not fire"). The Home OSC card would show "closed" until then. | Insert a `Step::OscAlwaysListen` part in `Runtime::build_with` (start: `engine.osc_manager().open_always()`; stop: `close_always()`), plus a test that drives `start_step` and reads the manager. |
| 2 | 02 / 04 | `backend.py:335` `EventListener().device_change_event.connect(self._relay.device_change)` -> `Backend._device_change` (Device change behavior), `UIState._device_change`, `DeviceListModel`, `Device`, `LogicalDeviceSelectorModel`, axis series (`device_models.install`) | `native/crates/ui/src/backends/main_backend.rs:874-880` `Installed::device_change` | NOT-WIRED | `Installed::device_change` has no caller outside its own tests. `follow_device_changes` is called for Auto Mapping, HidHide/Drivers, SSM, Search/Health, layout pages, the Library, the Viewer, the tester and the scan (`program.rs:711,836`, `program_screens.rs:111,298,400,484`, `layout_pages/install.rs:427`, `search_health.rs:92`, `tester_wiring.rs:467`), but never for the main window's `installed` (`main_window.rs` has no `follow_device_changes`). | Spec 02 S32 (Reload / Ignore / Stop while a profile runs when a controller is plugged in or removed) and S33 (the selected device disappears: the page moves to the first physical device or the Logical tab) do nothing in the Rust program; the device strip, Device Information list, device inputs and Logical Device selector are not refreshed on hot-plug (names/profile notices still refresh them). A running profile is not reloaded after a plug event. | In `install_main_window` after `main_window::build`: `engine.follow_device_changes(Arc::new(move || installed.device_change()))` on the main thread (queue through `QtMainThread`), with a test that sends a hot-plug through the engine and reads `UIState` / the Backend's `device_change` call. |
| 3 | 01 / 02 | `error_report.py:70-76` `install` -> `enable_crash_log` (faulthandler to `logs/crash.log`) | `native/crates/os_win/src/crash_dump.rs:221` `install(folder)`; `main.rs:261,278` `install_panic_hook(None)` | NOT-WIRED | No caller of `crash_dump::install` anywhere in `native/crates` (only `crash_dump/tests.rs`). `install_panic_hook` is given `None` for the crash log. No `SetUnhandledExceptionFilter` in app or ui crates. | Spec 01 S100 (a hard crash writes every thread's stack to `crash.log` in the logs folder, appending) is not met: a native crash (access violation) leaves no `crash.log` line and no `crash-<time>.dmp`. | Call `crash_dump::install(&folders.logs_dir())` in `AppProgram::early_failure` after the logs folder is known (not in test mode unless a test needs it; log failure as Python does: "Could not open the crash log"). |
| 4 | 01 | `joystick_gremlin.py:1029-1054` `update_action_priorities` (called at `:1151`): fills `action/general/action-priorities` with every plugin name (Map to vJoy, Macro, Response Curve first, the rest sorted), drops names of plugins that are gone | none. `settings_registry/table.rs:384` registers the setting with default `[]`; `ui/src/options_window.rs:366` `default_order` only reorders the rows already in the list (used by `options_window_model.rs:778` Reset to defaults). | MISSING | `grep` for the setting name finds no writer in `app/` or `core/`; `RustOptionsWindowBackend::action_priorities` (`backends/options_window.rs:514`) only reads. | Options > Action sequence order list is empty on a fresh settings file (nothing to reorder or hide, and Reset to defaults has no rows to default). The action chooser (`compatible_actions`, `action_editors/base.rs:314`) then lists actions in plugin-table order, not "Map to vJoy, Macro, Response Curve, then A-Z" (05 S6, S7). | Add the sync in `start_steps` (after settings registered, before Main loads) from `plugin_table`, with a test: empty list -> filled; removed plugin -> dropped; hidden flag kept. |
| 5 | 01 | `ui/trace_model.py:17-72` `_program_snapshot` registered with `trace.register_snapshot("Program", ...)` (S146-S150, S185): Program version/build, Profile name and running, Log When Not Responding, Diagnostic logs, Trace rows ticked, Keep tracing on | `native/crates/ui/src/trace_window.rs:998` `program_snapshot(&ProgramInfo)` | MISSING (provider not registered) | The only `register_snapshot` callers in production are Screen Saver Mode (`backends/screen_saver.rs:587`, `screen_saver/program.rs:124`). `ProgramInfo` is built only in `trace_window/tests.rs`. `core/trace.rs:1331,1920` call `snapshot_changed("Program")`, which finds no section. | The trace's state snapshot (written when tracing turns on, at start, and after Profile started/stopped; shown in the Trace tab and in `trace.log`) has no "Program:" block. Only the Screen Saver Mode section appears. | Register a "Program" provider in `install_screens` next to the Trace backend, filling `ProgramInfo` from the version, the open profile and run hint, the settings and the tracer; test against the Python golden lines already used by `program_snapshot_matches_python`. |
| 6 | 04 | `backend.py:296-306` `Backend.__init__`: `_load_logical_device()` / `_load_osc_device()` warnings are told once the window is up (`QTimer.singleShot(0, _tell_load_warnings)`) | `ui/src/backends/main_backend.rs:382` `tell_load_warnings`; `app/src/program_owners.rs:233-238` | NOT-WIRED (result dropped) | At start `logical.load_file()` / `osc.load_file()` return `Ok(warnings)`; `program_owners.rs:233-238` only handles `Err` and discards the warnings. `tell_load_warnings` is called only from the discard-Logical-Device path (`main_backend.rs:534`). | Rows of the Logical Device file or OSC's file that cannot be read at start are silently skipped; Python said so once in a notice (04 S2 / D-04-LD-FILE, D-09-OSC-FILE). | Keep the warnings from the two `load_file()` calls and send them as the `load_notes` notices once `Main.qml` is loaded (in `after_main_loaded`). |
| 7 | 01 | `rust_install.py:11544-11551` `set_tray_reader`: `window_state.set_tray_state_reader(lambda: tray "trayed")` | `ui/src/window_plumbing/state.rs:156` `set_tray_state_reader`; `app/src/tray_host.rs:244` `set_tray_reader` | NOT-WIRED | `tray_host.rs:244` only stores the tray's address. No production caller of `set_tray_state_reader`, so `tray_says()` (`state.rs:161`) is always `None`. | Diagnostics only: the Save Window State block and the Not-Responding dump's `tray_says_trayed` mark are always "unknown"; no behaviour change for the user. | In `set_tray_reader` call `window_state.set_tray_state_reader(Some(Arc::new(move || system_tray_get(tray, "trayed") == 1)))`. |
| 8 | 04 | `mode_manager.py:362` `deferred_write.schedule("last-mode", flush_last_modes, 3_600_000, hold=True)` (S55: saved on Stop, quit, or at most hourly) | `app/src/mode_manager.rs:141` `flush`; `main_run.rs:251`, `test_mode.rs:1539` (Run stop) | DIFFERS (low) | Rust flushes the last mode at Run stop and quit only; no hourly safety net (no timer calls `flush`). Not in `rust-port-differences.md`. | After a crash during a long Run the last mode per profile is the one from before the Run; the Run's own stop/quit path is unchanged. | Either add an hourly `flush` on the program's timer thread or record it as an accepted difference (user decision needed). |

## Cross-checks done on the QML side

- Context properties set by Python: `backend`, `uiState`, `signal`, `whatsNew`, `updater`, `deviceLibrary`, `devicePhotoMaker`,
  `windowTrace`, `memoryRelease`, `errorString`. Rust sets all of them (`shell/program.rs:307-330`, `program_screens.rs:411`,
  `program_screens.rs` What's New / Library). A scan of all root-level lowercase objects used by `qml/` and `theme/` found no
  other context property that Python provided and Rust does not.
- Python `@QmlElement` types used from QML via `ModelFactory.create`: `DeviceNames`, `FolderMemory`, `InputTesterLink`,
  `ModeHierarchyModel`, `ModeListModel`, `OscBulkCapture`, `OscDeviceManagementModel`, `OscModuleSetupLink`, `OutputModuleDevices`,
  `OutputVJoyListModel`, `ProfileSettingsModel`, `StartupModeModel`, `VJoyInputOrOutputModel` each have a Rust type
  (`profile_qml.rs:41-54` lists the 12 `Gremlin.Profile` names; `device_names_model.rs`, `folder_memory_model.rs`,
  `input_tester_link_model.rs`, `osc_setup_link_model.rs`, `osc_device_model_qt.rs`, `output_devices_model` exist). This audit did
  not load them in a running program (no running allowed): their registration under the right module URI is UNVERIFIED here
  (the QML-TYPES fix of early-look finding 7 owns that). `ActionModel`, `DeviceModuleMarker`, `StatusResetModel` have no QML use.
- No lowercase QML helper object other than the listed context properties and JS modules is used in `qml/` (the scan's other hits
  are ids, properties and JS imports).

## OK list (compressed, one line per area)

- Start-up order (`startup.rs::run` vs `main()`): early failure, no-hooks off-screen, second-copy check (test mode skips it), qt.log, build app, OSC discovery, OSC always (step exists, see #1), SSM, control API, exec, aboutToQuit, after-exec tail (threads, flush, History close, installer start, restart): OK.
- `JoystickGremlinApp.__init__` order (`program.rs::early_failure` / `build_app`): logs, activity log, SET-REG settings, trace restore (S186), `recover_devices` (SSM `recover_at_start`, `runtime/mod.rs:454`), log level, HidHide apply-on-start (not off-screen), watchdog + configChanged, trace_watch / hidhide_watch install (`tester_wiring`, engine), dill init (`Drivers::real`), first device scan (`device_error` -> `MainFailure.qml` with `errorString`), owners' notices (`install_bindings_notice`, aliases), engine, context properties, Main.qml load with error collection, `process_cmd_args` (`start_steps.rs`, parity with argparse), `update_model.startup`, damaged-settings and folder-fallback notices, vJoy notice, window trace, debug frame, tray: OK.
- `main_window.rs::build`: Backend/UIState install, `profile_changed` start call, recovery timer + forget-session, health follow, `uiScaleChanged`, `logicalDeviceModified` / `oscDeviceModified` -> `unsavedChanged`, mode follow (`_follow_editor`): OK.
- Backend relays (`backend.py:_Relay`): `process_changed` + `configChanged` sync (`process_watch.rs`), `mode_changed`, `runStarted`/`runStopped`, `is_active` (`main_run.rs:229-248`), joystick highlight (`main_run.rs:107`), `health` poke: OK. `device_change`: see #2.
- Shutdown (`shutdown_cleanup`): listener terminate, Run stop (5 s limit), process monitor (`shutdown_cleanup` of the program), OSC discovery, TTS close, SSM stop, control API, device helper, drivers reset, notice hub; order matches `Step::SHUTDOWN`. OSC close_always: see #1.
- `rust_install.install_defaults` list (all 34 installs): each has a production install in `install_screens` / `layout_pages::install_program` / `screen_ports::install` / `tool_hosts` / `xbox_wiring` / `tester_wiring` / `ssm::window::install` / `search_health::install_program` / `scripts_wiring` / `sensitivity_wiring` / `mapper_wiring`; OK (edit lock, window placement, memory release, window trace, input listener included).
- Title bars (`title_bars::start` watches every shown window), leave-text filter, system tray (activity follow, enter/leave tray, release graphics, working-set trim, `window_trace.cpp`), memory release exposure, device photo maker (child of the engine): OK.
- Update window (`install_updater_model`, `RustUpdateBackend` in `tool_hosts/update_tool.rs`, `startup` call, pending install at exit): OK.
- Settings (`open_config` with the 1 s deferred write, flush at quit, purge unused, `last-folders`, window placement keys and defaults): OK.
- Page 04: Load Profile action (unsaved check, missing-file notice, Stop/open/Run in `Backend.run_profile`: `main_window/backend.rs:580,655`), `--profile` / last profile / `--enable` / `--start-minimized`, recovery copies timer, rename/delete mode follow (`mode_manager::set_follow`), `profile_qml` 12 model types, Profile Settings and Scripts as Options pages, auto-load watcher, stored last mode flush at Run stop: OK.
- Page 02: device scan and twin naming (`runtime/devices.rs`, parity tests), hot-plug 0.2 s debounce (`HotPlug`, `set_hot_plug`), own-pad filtering, vJoy left-out notice (`announce_vjoy_problems`, again on change), module reload on device change (`engine.modules.on_device_change`), SSM / calibration / tester / HidHide / Search / Health / layout-page follow-ups of `device_change_event`, process list for auto-load (`ProgramProcesses`), Listen/`InputListener` plain events: OK.

## Not examined (named so nothing is hidden)

- The inner rules of each parity-tested port (device naming, mode-cycle resolution, profile XML load/save, recovery copy format): the golden tests own them.
- Pages 03, 05-14 owned by other auditors (Search/Health, Library, OSC, Screen Saver Mode, Xbox, History, Device Mapping Editor were only checked for their install call, not their behaviour).
- Live behaviour of the QML (this audit never ran the program): context properties and types were checked by name in code and QML, not by loading.

## Top findings for the lead

1. OSC always-listen never starts (#1): a missing `Step::OscAlwaysListen` part; this fits early-look finding 9.
2. The main window never hears `device_change_event` (#2): Device change behavior (Reload/Ignore/Stop), selected-device fallback, and device-strip refresh on hot-plug are dead in the Rust program.
3. `crash.log` / crash dump is never installed (#3).
4. Action-priorities list is never filled (#4) and the trace's Program snapshot is never registered (#5).
5. Start-up load warnings for the Logical Device and OSC files are dropped (#6).
