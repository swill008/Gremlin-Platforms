# WIRE-AUDIT: every forwarder in `gremlin/ui/rust_install.py`, and who calls its Rust equivalent

Date 2026-12-13. Read only. Python read from the checkout (`gremlin/ui/rust_install.py`, 12316 lines;
`gremlin/rust_ui.py`, 91 lines; `gremlin/ui/debug_mode.py` for the red frame). Rust read with `git show` and
`git grep` on `fu21-j3` (2753a24a3), and compared on `fu21-b4`, `fu21-startwire`, `fu21-fgwatch`, `fu21-hlrow`.
No build, no cargo, no Python run. "Branch" below means "present there and not on fu21-j3".

Method: list every Python signal connection, timer, thread, callback registration and `gremlin_ui.<x>()` call in
the file (about 130); for each, find the Rust program's caller (`engine.follow_*` lists in
`native/crates/app/src/test_mode.rs`, the notice hub's `Topic` subscribers in `core/src/notices.rs`, and the
`*_wiring.rs` / `program_screens.rs` / `shell/program.rs` install functions); a Rust function that exists but is
only called from tests, or is called with empty arguments, counts as a GAP. The Rust `Topic` enum mirrors
`gremlin/signal.py` one to one, so hub notices are mostly wired inside each Rust backend's `follow`/`subscribe`;
the risk is in what is NOT a hub topic: the device-change event, the input module feeds, Run start/stop, the
raw joystick/keyboard/mouse streams and the stubs behind `TODO (TMP-n)`.

## Summary counts

| Class | Count |
|---|---|
| Numbered rows F1-F60 (forwarders, connections, timers, callbacks) | 60 |
| Wired on fu21-j3 | 49 |
| Wired only on an in-flight branch | 8 (F18 b4; F24, F25 b4; F34-F38 hlrow) |
| GAP rows (nothing in the Rust program calls it) | 3 (F41, F42, F57) |
| Not needed (pure Python glue), rows N1-N3 | 3 |
| Distinct GAPs in the list below | 8 (G1-G8): the 3 GAP rows make G1 and G7; G2-G6 are stubs found behind backend methods (`forget`, `move_folder`, `autosave`, `store_call` and friends); G8 is the known mouse gap |

Gaps the lead already knew about (red frame, live device state, start-up steps) are rows F24, F25 and F34-F38;
they are fixed on the named branches and are in the table so it is complete. New gaps found by this audit:
G1 (Home / Configure Module live presses), G2-G6 (Library, Pack and Home stubs). G7 (TMP-400) and G8
(RUST-LISTEN-MOUSE) were already tracked.

## Table of forwarders

Columns: Python (line in `rust_install.py`), what it does, Rust equivalent (file:line on fu21-j3 unless a branch
is named), class (W wired, B wired on branch, GAP, N not needed).

| # | Python | What it does | Rust equivalent | Class |
|---|---|---|---|---|
| F1 | `install_xbox_setup` 137-154 | `xboxPadsChanged` to `xbox_pads_changed` | `ui/backends/xbox_setup.rs:226-241` `follow`, called by `app/xbox_wiring/install.rs:61` | W |
| F2 | `install_option_models` 219-245 | `uiScaleChanged` to `options_changed` | `ui/backends/option.rs:146` `subscribe`, via `option::install` at `app/shell/program.rs:373-380` | W |
| F3 | `options_changed` 264 and log-level notifier | level change tells the live models and the red frame | `shell/program.rs:798-806` `LogLevels::apply` calls `debug_mode_changed` | W |
| F4 | `install_options_window` 248 | Options window backend | `app/options_host.rs:352`, set at `shell/program.rs:~685` | W |
| F5 | `_calibration_axis_event` 399 | hardware axis (not synthetic) to Calibration models | `test_mode.rs:1856` `feed_calibration` (pump) to `CalibrationFeed::joystick_event`; feed set at `screen_ports.rs:261-262` | W |
| F6 | `install_calibration` 419-436 | `device_change_event` to `calibration_devices_changed` | `test_mode.rs:367` `calibration_device_change` (`EngineHotPlug::device_change`) | W |
| F7 | `install_reset_devices` 553-568 | device change to `reset_devices_changed` | `app/tool_hosts.rs:133` `devices_changed`, followed at `shell/program.rs:788` | W |
| F8 | `install_drivers` 645 | Drivers window backend (no connection) | `tool_hosts/drivers_tool.rs`, installed by `ToolBackends::install` | W |
| F9 | `install_hidhide` 1310-1327 | device change to `hidhide_devices_changed` | `tool_hosts.rs:134`, same follow | W |
| F10 | HidHide Input Tester watcher 1144 | `resultChanged` to `hidhide_result_changed` | `tool_hosts/hidhide_tool.rs:61,69` `on_result_changed` | W |
| F11 | `install_history` 1477 | History backend (no connection) | `program_screens.rs:295` `install_history_library` | W |
| F12 | `install_device_library`, `_library_history_cleared` 1784-1802 | History Clear to every Library model's Undo steps | `core/history.rs:1139` listener added at `ui/backends/device_library.rs:640` and `app/library_host.rs:149` | W |
| F13 | `new_device_library_model` 1805-1841 | `deviceNamesChanged` and device change to `refresh` | `program_screens.rs:354-364` (Topic + `follow_device_changes`) | W |
| F14 | `install_screen_saver` 2193-2213 | `configChanged` to `screen_saver_config_changed` | `app/ssm/window.rs:102-104` | W |
| F15 | same | device change to `screen_saver_devices_changed` (Wake PC) | `test_mode.rs:367` `screen_saver.device_change()`; `ssm.rs:502` `connect_device_change` | W |
| F16 | `install_search` 2568-2608 | profile, bindings, actions, modes to `search_notice`; index listener | `ui/backends/search.rs:293-296`; index listener `app/search_health.rs:471-523` | W |
| F17 | `_SearchBackend` 2505-2518 | Listen hears OSC `incoming` | `app/listener_host.rs` `OscSource` (RUST-LISTEN-OSC closed) | W |
| F18 | `install_tools` 3061 and `_ToolsBackend` (Auto Mapping Tool Create) | runs `generate_module_mappings` | j3: `main_window.rs:775-796` `run_mapper` is `todo(...)`, returns an error. b4: `app/mapper_wiring.rs` (commit bbdd0d821, closes TMP-83 for the mapper) | B (b4, startwire, fgwatch) |
| F19 | `install_auto_mapping_tool` 2964-2988 | profile, config, module files, device change to `auto_mapping_tool_changed` | `ui/backends/auto_mapping.rs:205-217`; device change `shell/program.rs:659` | W |
| F20 | `install_window_placement` 3111 | placement store backend | `main_window.rs:640` `AppPlacement`; `tool_hosts/placement.rs:57` | W |
| F21 | `install_scripts` 3400-3413 | `start_notifier.started` to `scripts_started` | `ui/backends/scripts.rs:403` over `core/script_list.rs:497-505` | W |
| F22 | `scripts_changed` 3416 | open profile changed to the Scripts lists | `app/scripts_wiring.rs:149` (`Topic::ProfileChanged`) | W |
| F23 | `install_live_log` 3982-4013 | `trace.on_change`, `log_feed.add_listener`, level notifier to `trace_changed` / `debug_mode_changed` | `ui/backends/trace.rs:300`; `ui/backends/debug_mode.rs:67`; level `shell/program.rs:805` | W |
| F24 | `debug_mode.install(app)` (`gremlin/ui/debug_mode.py` 74-80, `joystick_gremlin.py:1184`) | adds `DebugFrame.qml` to every window (focus change plus 1.5 s scan) | nothing on j3. b4: `shell/program.rs:1024` `app_shim::debug_frame_install` (commit e6d7a0f4d) | B (b4, startwire, fgwatch) |
| F25 | `hidden_frames` (debug_mode.py 83-96), eyedropper | hide the frame while the eyedropper samples | b4: `ui_shim/include/gremlin_debug_frame.h`, `ui_shim/src/window_grab.cpp`. Not on j3 | B (b4) |
| F26 | `install_xbox` 4195-4225 (4 notices) | bindings, names, logical, pads to `xbox_page_changed` | `ui/backends/xbox_page.rs:182-200` `subscribe`, called at `xbox_wiring/install.rs:56-59` | W |
| F27 | `_xbox_live_forward` 4161 | module feed to the live pad sections | `shell/program.rs:635-655` `follow_module_events` to `xbox_device_model::live_event` | W |
| F28 | `install_device_pack` 4558 | Export/Import Device backend | `program_screens.rs:~345` `device_pack::install` | W |
| F29 | `install_osc_monitor`, `_OscMonitorBackend` 4685 | OSC traffic listener | `ui/backends/osc_monitor.rs:127`; `shell/program.rs:~735` | W |
| F30 | `_OscCardRelay` 4745-4760 | `listenChanged`, `incoming` to the Home OSC card | `ui/backends/osc_card.rs:58-64` (followed at first read) | W |
| F31 | `install_osc_info`, `install_osc_companion` 4797, 5023 | OSC Add window text, Companion check | `shell/program.rs:~738-748` | W |
| F32 | `install_osc_server` 4979-4998 | OSC file and discovery notices to every Server model | `ui/backends/osc_server.rs:139-141`; discovery `app/screen_ports.rs:191,224` | W |
| F33 | `install_osc_feedback` 5178-5198 | OSC notices and `logicalDeviceModified` to Feedback models | `ui/backends/osc_feedback.rs:122-125` | W |
| F34 | `install_viewer` 5742-5755 (notices 0,1,2,5,6) | bindings, config, names, profile, input item to `viewer_notice` | j3: none (`input_viewer_model::notice` has no caller). hlrow: `program_screens.rs:444-465` `follow_viewer_notices` | B (hlrow) |
| F35 | same, notice 3 | device change to `viewer_notice(3)` | hlrow: `program_screens.rs:446` | B (hlrow) |
| F36 | `_viewer_live_forward` 5664 | module feed to the vJoy Viewer cards | hlrow: `program_screens.rs:429` to `input_viewer_model::event` | B (hlrow) |
| F37 | `_viewer_state_forward` 5687 (the live device state feed) | module feed to `DeviceLiveState` (Device Bindings row tint) | hlrow: `program_screens.rs:414` to `input_viewer_model::live_event` | B (hlrow) |
| F38 | `runStarted` / `runStopped` to `viewer_run_changed` 5763-5767 | Run changes the viewer's locked state | hlrow: `main_window.rs:427` `run_watch`, called at `main_run.rs:232,242` (unverified: only Runs started through `main_run`) | B (hlrow) |
| F39 | `install_modules` 6746-6753 notices | profile, config, bindings, names, files, logical, cant-send to `modules_notice` | `ui/backends/modules.rs:752-785` `follow`, called at `program_screens.rs:259` | W |
| F40 | same, 6740-6741 | device change to Home cards and the list | `program_screens.rs:261-264` | W |
| F41 | `_home_joy`, `home_event` 6611-6628, 6759 | module feed: the card of the event's device shows the press (`modules_notice(0, "joy")`) | nothing. `program_screens.rs:171` only calls `module_model::notice(class, kind, "", "", 0.0, false)`; no caller passes `"joy"` or `"joy-inline"` | GAP (G1) |
| F42 | `_input_joy`, `_input_key` 6669-6692, 6742-6743 | raw joystick and keyboard events to Configure Module's list (`modules_notice(1, "joy" / "key")`) | nothing (same reason) | GAP (G1) |
| F43 | `install_edit_lock` 6782 | pages' edit lock follows the Run | `program_screens.rs:482` | W |
| F44 | `connect_layout_notices` 7102-7116 | profile, mode renamed, mode deleted, cant-send to every layout model | `layout_pages/install.rs:249-272` `follow_hub` | W |
| F45 | `install_keyboard`, `_KeyForwarder` 7137-7195 | Keyboard module key events to the Keyboard page | `install.rs:414-419` `follow_key_events` | W |
| F46 | `install_hardware_layout` 7563-7578 | input item, config, device change, held (pending) changes | `ui/backends/hardware_layout.rs:468-469` and `follow` at `install.rs:~404`; device change `install.rs:411` | W |
| F47 | `_connect_logical_hub` 7748-7766 | logical modified/reloaded and module events to the Logical Device page | `install.rs:274-282` and `install.rs:422-432` | W |
| F48 | `install_device_map` 8752-8754 | bindings, config to the Device Mapping Editor models | `app/hardware_world.rs:306-311,358-368` | W |
| F49 | `_ProfileHardwareBackend` clipboard 9344 | `dataChanged` to `hardware_clipboard_changed` | `hardware_world.rs:327` | W |
| F50 | `new_device_photo_maker` 9520-9540 | module-files notice to the photo maker | `main_window.rs:605-618` `device_photo_model::new_following` | W |
| F51 | `install_osc_layout` 9974-10010, `schedule_release` 9955 | OSC found/live notices, delayed release | `install.rs:397-398` `add_recorder`; `ui/backends/osc_layout.rs:629` | W |
| F52 | `_SensRelay` 10241-10357 (two timers, `activityChanged`, Run start/stop, pane, edited) | Sensitivity window's relays | timers: `sensitivity_wiring.rs:~226` `SensitivityQt::new_real(.., clock)`; activity: `sensitivity_wiring.rs:124` `activity_owner`. Run start/stop reaches the window only through the edit lock's activity (unverified) | W |
| F53 | Sensitivity live input 10722-10730 | module event and key event to the window | `sensitivity_wiring.rs:102-115` `follow_input`, started by `ui/sensitivity_world/side.rs:265,392` | W |
| F54 | `new_title_bars` / `install_title_bars` 11061-11110 | title bars follow every shown window | `shell/program.rs:947` `title_bars::start` | W |
| F55 | `install_leave_text` 11082 | Esc / click leaves a text box | `main_window.rs:635` | W |
| F56 | `install_memory_release`, `release_unused`, `memory_release_expose` 11113-11178 | released after page unload / window close | `main_window.rs:597` `memory_release_expose` (QML side) | W |
| F57 | `enter_tray`, `leave_tray`, `tray_release`, `trim_working_set`, `let_hidden_window_release_graphics` 11191-11240 | hide to tray unloads pages, cleans up, releases graphics | `app/tray_host.rs:325-333` `WindowCalls`: `enter_tray`/`leave_tray` return true, `release_graphics` is empty (TMP-400) | GAP (G7) |
| F58 | `install_window_trace`, `window_trace_install` 11349-11405 | window trace taps, Save Window State text | `main_window.rs:592-598`; `shell/program.rs:1014` `window_trace_attach`; `ui/backends/window_trace.rs:149` | W |
| F59 | `_SystemTrayBackend` 11428-11541 (`activityChanged` to tray) | system tray | `app/tray_host.rs:379,392`; `tray_wiring.rs` | W |
| F60 | `register_window_api_calls` 11957-12040 and the `window_call_*` helpers | control API window tools | `app/shell/window_calls.rs`, `shell/ctl_calls.rs` | W |

The remaining rows in the Python file are covered above or are not needed:

| # | Python | Class | Why |
|---|---|---|---|
| N1 | `gremlin/rust_ui.py` (`load`, `wrap`, `loaded`, `pyside_qtcore_path`) | N | loads the Rust module into PySide6; the Rust program is the module (TMP-2, "hybrid-only, whole file") |
| N2 | `_default_install`, `install_defaults`, `_DEFAULT_ORDER`, `installed()` | N | Python's install bookkeeping; the Rust order is `shell/program.rs:345-750` |
| N3 | `_b64`, `_unb64`, `_osc_arg`, `osc_*_json`, `live_event_args`, `viewer_event_args`, `plain_events`, `_named`, `_tool`, `_w_*` | N | argument marshalling between Python and the Rust module |

## GAP list

Each gap: what the user sees missing, the Rust function that should be called, the spec statement, a one-line fix hint.

### G1. Home cards and Configure Module's list do not show live presses (F41, F42)
- Missing: on Home, a card does not show its device's press ("last pressed" line / activity); in Configure Module (Input Module Setup) pressing a control does not claim it, light its row or scroll to it.
- Rust function that exists: `gremlin_ui::module_model::notice(class, kind, a, b, n, queued)` (`ui/src/module_model.rs:886-910`, the `"joy"`, `"joy-inline"` and class-1 `"joy"` / `"key"` branches). Its only app caller, `program_screens.rs:171` (`ModelNotices`), always passes empty arguments.
- Spec: `claude/program-map/03-modules.md` S41 (pressing a control claims it, lights its row and scrolls to it; vJoy controls tick and light the row); the Home card press line (S53c names the OSC card's last-pressed line; check the page for the matching card statement).
- Fix hint: in `program_screens.rs` add `engine.follow_module_events` calling `module_model::notice(0, "joy", guid, kind, hid, false)`, and feed the program bus's raw joystick and keyboard events (`program_bus.rs` `connect_kind`) to `notice(1, "joy", spec_json, ...)` and `notice(1, "key", spec_json, ...)`, building the JSON as `_joy_spec` (6631) and `_input_key` (6675) did. Class 0 uses the module feed (claimed inputs), class 1 the raw feed.

### G2. Device Library: Forget does nothing (Python `_DeviceLibraryBackend.forget` 1739, `api.forget` 1495)
- Missing: Forget on a device in the Device Library logs an error and forgets nothing.
- Rust: `core::device_forget::forget_device(port, name, guid)` (`core/src/device_forget.rs:194`) exists; the stub is `app/library_wiring.rs:458-465` (TMP-311).
- Spec: `claude/program-map/10-device-library.md` (Forget statement; look up the S number for Forget).
- Fix hint: give `ProgramLibraryOs::forget` a `ForgetPort` over the module store, the device list and the profile, and call `forget_device`.

### G3. Device Library: folder cannot be moved, split position is not saved (TMP-311)
- Missing: "Move Library folder" answers "cannot be moved here yet"; the window's divider position is kept only in memory (lost at quit).
- Rust: stubs at `library_wiring.rs:473-496` (`split_ratio`, `save_split`, `move_folder`). `AppPlacement` (`main_window.rs:640`, `tool_hosts/placement.rs`) is the placement store they should use; the Library owner (`library_owners.rs`) should own the folder move (J2W8-LIB-MOVE).
- Spec: `10-device-library.md` (folder move and window state statements).
- Fix hint: `split_ratio` / `save_split` over `window_placement` (key = window name); `move_folder` over the Library owner's move.

### G4. Export / Import Device: automatic copy is not made (Python `_DevicePackBackend.autosave` 4454)
- Missing: before an import overwrites a device file the program should keep an automatic copy; here it answers "The automatic copy cannot be made here yet." and no copy is made.
- Rust: stub `library_wiring.rs:508-511` `ProgramPackOs::autosave` (TMP-312); Python's `hardware_profile._autosave`.
- Spec: `08-history-pack-automap.md` (Export / Import Device, automatic copy statement).
- Fix hint: call the hardware profile owner's autosave from `ProgramPackOs::autosave` and return its note text.

### G5. Home / Configure Module: module-file import, undo, delete and start fresh are stubbed (`_ModulesBackend` store calls)
- Missing: `store_call` returns null for `module_file_names`, `import_module_file`, `import_can_undo`, `drop_import_undo`, `undo_last_import`, `delete_preview`, `delete_device`, `start_fresh`, `delete_module_file`: Import from, Undo import, Delete device and Start fresh do nothing on Home.
- Rust: stub `app/modules_world.rs:381-388` (TMP-319, "J2W9A-IMPORT-STORE has no Rust owner yet"); the model methods exist (`ui/src/module_model.rs:1504-1604`).
- Spec: `03-modules.md` S59 (Undo on the import's message line) and the import / delete statements.
- Fix hint: give `ProgramModulesWorld::store_call` the module store owner's import / undo half.

### G6. Home: vJoy state, destination last change, vJoy in use elsewhere, split ratio are stubbed (TMP-319)
- Missing: the vJoy output module's claimed values and the gate's last-change line are empty (`vjoy_state` null, `dest_last_change` none); "vJoy in use by another program" never shows (`modules_world.rs:209-212`); the typing-in-a-text-box check always answers no (`:322-325`), so key-grab pages may react while typing; the Home divider position is kept in memory only (`:361-367`).
- Rust: `modules_world.rs:209,245,322,361` (TMP-319); the output module (`outputs.rs`) and `AppPlacement` hold the data.
- Spec: `03-modules.md` S41 (vJoy controls tick and light), Home divider statement.
- Fix hint: answer from the output module (`engine.output_module()`), the window plumbing's focus item and the placement store.

### G7. A window hidden to the tray keeps all its pages loaded (F57, TMP-400)
- Missing: Python unloads the pages when the window hides to the tray, cleans up 400 ms later, drops the scene graph and trims the working set; here memory stays high in the tray.
- Rust: `ui/src/window_plumbing_python.rs` has `trim_working_set`; the tray calls (`tray_enter_window`, `tray_release_now`, `tray_leave_window`, `release_hidden_graphics`) are in the window plumbing; `app/tray_host.rs:325-333` stubs them.
- Spec: `01-app-shell.md` S87 and S199 (D-01-RELEASE-UNUSED).
- Fix hint: implement `WindowCalls::enter_tray`, `leave_tray`, `release_graphics` over the window plumbing and remove the TEMP (TMP-400).

### G8. Record Inputs, the Keyboard page's Add Key and Search's Listen hear no mouse (F-listener, RUST-LISTEN-MOUSE)
- Missing: a listener that wants a mouse button or wheel hears nothing (Python `_mouse_event_cb` 12288).
- Rust: no mouse hook feed in `program_bus.rs` / the engine (`app/listener_host.rs` header: "Open gap (page 14, section 10)").
- Spec: `02-devices-input.md` / `14-native.md` (input listener).
- Fix hint: feed a mouse hook (`os_win`) into `ProgramBus` and let `ProgramSource` pass it to the mouse listener kind.

### Fixed on an in-flight branch (listed so the lead can see what each branch closes)
- fu21-hlrow: Viewer notices, Viewer cards, Device Bindings live state, Run changes (rows F34-F38).
- fu21-b4 (also in startwire and fgwatch): red debug frame and eyedropper hiding (F24, F25); Auto Mapping Tool mapper (F18).
- fu21-startwire and fu21-fgwatch: the start-up steps and the foreground-program watcher belong to `joystick_gremlin.py` / `event_handler.py`, not to `rust_install.py`; not part of this file's table.

### Not verified
- F38: `run_watch` is called from `main_run.rs`; Runs started by profile auto-load, the tray or the control API are assumed to go through the same path (not traced).
- F52: Sensitivity's Run start/stop refresh goes through the edit lock's activity owner on the Rust side; Python also connected `runStarted` / `runStopped` directly. Not traced end to end.
- Line numbers on fu21-b4 and hlrow are from those branches' tips at the time of reading.
