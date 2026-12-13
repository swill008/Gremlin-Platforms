# Hybrid-only recheck (HYBRID-AUDIT, 2026-12-13)

Why: the user's early look found the red debug frame missing in the Rust program, and the
coverage map had not flagged it. This pass reads every "hybrid-only" row of
`claude/audits/rust-port-coverage-map.md` (47 rows, read on branch fu21-b4) plus
`gremlin/ui/debug_mode.py`, and asks: does the Python file do something at run time that the
user sees or the program relies on, or is it only glue between Python and the Rust UI? For each
"does something" file the Rust owner is named (file:line, read on fu21-b4 at the time of the
audit) or the item is a GAP.

Method: Python read from this checkout; Rust read with `git show` / `git grep` on fu21-b4. Read only,
no build, no run. Verdicts that rest on the coverage map's own owner column and that I did not
re-read are marked **unverified**.

Note: while this audit ran, the lead merged `fu21-debugframe` into fu21-b4 (1af9d47f6, 06:46).
`debug_mode.py` is therefore listed as ported, with the new owner.

## Result in numbers

48 files (47 hybrid-only rows + debug_mode.py): glue 29, ported 16, GAP 3 files (6 gap items below).
Unverified detail: 8 files carry an "unverified" mark on part of their verdict (named in the table).
The 9 "data side" rows (condition, macro, map_to_keyboard, map_to_logical_device, map_to_xbox,
merge_axis, reference, response_curve, send_osc) are not hybrid-only rows and were not audited.

## Summary table

| File | Verdict | Evidence |
|---|---|---|
| `gremlin/ui/debug_mode.py` | ported (owner: ui_shim/src/debug_frame.cpp) | Python adds `DebugFrame.qml` to every QQuickWindow on focus change plus a 1500 ms scan (`_Installer`). Rust: `debug_frame.cpp:29-32` (focusWindowChanged + 1500 ms QTimer), installed at `app/src/shell/program.rs:1024` (`app_shim::debug_frame_install`); `window_grab.cpp` hides the frame for the eyedropper. Was a GAP at the start of this audit (`debug_mode_model.rs:14` said "Stays Python's"); fixed by e6d7a0f4d. Spec 01 S110. |
| `gremlin/activity_log.py` | ported (core/activity_log.rs, app/src/activity.rs) | Python file is a facade; `ActivityWriter::start` is called at `program.rs` after the window loads (`activity_log.start()`). |
| `gremlin/deferred_write.py` | ported (core/config.rs `defer_saves`/`flush` line ~714; quit step S17/S19 `flush_deferred_writes` in `shell/mod.rs`, `shell/quit.rs`) | Timer-coalesced write and flush on quit both exist in Rust. `hold` marker is TMP-49. |
| `gremlin/log_file.py` | ported (core/src/log_file.rs, log.rs; loggers set up at `program.rs:899`) | Python handler only forwards formatted lines to the Rust file owner. Rotation behaviour itself not re-read: unverified. |
| `gremlin/rust_ui.py` | glue | Loads the `gremlin_ui` module into PySide6, Qt version check. Nothing the Rust program needs. |
| `gremlin/signal.py` | glue | Qt signal object plus forwarders to the Rust notice hub (`attach_hub`, `close_hub`). Rust owner is core/notices (hub). No behaviour of its own. |
| `gremlin/ui/backend.py` | ported with GAPS (see G1, G2) | `Backend.__init__` does: load warnings (Rust `main_backend.rs:381` `tell_load_warnings`), recovery timer (`profile_host.rs:719-741` `start_recovery_timer`, started `main_window.rs:384`), clean-close forget (`profile_host.rs:778-780`), Health count (`main_window.rs:451`, `main_health.rs:62-74`), joystick significance (`main_run.rs:288`), device-change/profile/name deliveries (`main_backend.rs:875-954`). **Not ported:** the `ProcessMonitor` start/sync and its `process_changed` feed (G1); `openLastProfile` / `loadProfile` from the command line (G2). |
| `gremlin/ui/backend_host.py` | glue | One method per call the Rust Backend rules make (`BackendHost`); Rust side is `app/src/main_window.rs` host. `sys_path_insert` etc. are Python-only concerns. |
| `gremlin/ui/rust_install.py` (12316 lines) | glue (sampled; the rest **unverified**) | ~100 `install_*` functions wiring Python callbacks into Rust models. Sampled the ones that touch windows or the OS: title bars (`program.rs:952` `title_bars::start`), memory release and window trace (`main_window.rs:574-583`), leave text (`main_window.rs:620`), system tray (`tray_wiring::make`, `program.rs:1023`), window placement (`app/src/tool_hosts/placement.rs`), Sensitivity relay timers (`app/src/sensitivity_wiring.rs`). Not all 100 functions were traced. |
| `gremlin/ui/rust_objects.py` | glue | shiboken wrapper lifetime helper. |
| `gremlin/ui/type_aliases.py` | glue | `QmlElement` decorator, PySide6 only. |
| `gremlin/ui/ui_state.py` | ported (ui/src/ui_state_model.rs; deliveries `main_backend.rs:875,929`) | Python wires `device_change_event` and `profileChanged` to `ui_state_deliver`; Rust does the same from the Backend. |
| `joystick_gremlin.py` | ported (app/src/shell/*) with GAPS (G2 to G6) | Start-up steps checked one by one against `shell/program.rs`; steps present: Qt init (`app.cpp:110-123`), MainFailure.qml (`program.rs:999`), purge_unused (`program.rs:892`), vJoy notice (`program.rs:1080`), tray, window trace, debug frame, quit order (`shell/quit.rs`). Steps with no Rust caller: see G2 to G6. |
| `gremlin/device_aliases.py` | ported (core/device_aliases.rs; `watch()` started at `app/src/program_screens.rs:97`) | Body not re-read: unverified. |
| `gremlin/device_forget.py` | ported (core/device_forget.rs) | Not re-read: unverified. |
| `gremlin/pairing.py` | ported (core/pairing.rs) | `watch_bindings` has no separate Rust caller, but `Burst::notify` starts the watch itself (`core/src/burst.rs:123-124`). |
| `gremlin/logical_device_file.py` | ported (core/logical_store.rs) | Not re-read: unverified. |
| `gremlin/osc_device_file.py` | ported (core/osc_files.rs) | Not re-read: unverified. |
| `gremlin/history.py` | ported (core/history.rs, app/src/history_host.rs) | Not re-read: unverified. |
| `gremlin/history_modules.py` | ported (core/history_modules.rs) | Not re-read: unverified. |
| `gremlin/history_profile.py` | ported (core/history_profile.rs) | Python side only queues the compare; read: glue over the owner. |
| `gremlin/modules/store.py` | ported (core/module_store.rs, store_host.rs) | Not re-read: unverified. |
| `gremlin/modules/store_bridge.py` | glue | JSON adapter for `store.read_path` / `update_path` (TMP-36). |
| `gremlin/config.py` | ported with a GAP (G4) | Rust `core/config.rs`, `settings_registry/table.rs`. `take_notices` (Settings Reset message) exists at `config.rs:659` but nothing in `app/` calls it. |
| `gremlin/input_fields.py` | glue | Reader of the Python-side `InputIdentifier` QObject. |
| `gremlin/ui/device.py` | ported (`display-mode` setting: `core/settings_registry/table.rs:64`) | Python file only registers that setting and a marker class. |
| `gremlin/ui/device_models.py` | ported | `install()` connects device-change, profile, names and joystick events to the Rust models. Rust: `main_backend.rs:875-954` (deliveries), `app/src/main_run.rs:98` (`logical_selector_model::axis_event` for the axis series). |
| `gremlin/ui/input_identifier.py` | glue | Python face of the Rust `InputIdentifier`; labels come from the Rust model. Body only skimmed (signatures): partly unverified. |
| `gremlin/ui/rust_action_editors.py` | glue | Editor bridge; the one timer (`_later`, line 296, deferred `inputItemChanged`) is the Python-side bridge. Rust editor worlds: `app/src/editor_worlds/`. |
| 19 `action_plugins/*/model.py` stubs (axis_delta, axis_sensitivity, chain, change_mode, description, double_tap, dual_axis_deadzone, hat_buttons, load_profile, map_to_mouse, map_to_vjoy, pause_resume, play_sound, root, run_command, smart_toggle, split_axis, tempo, text_to_speech) | glue | 26 to 47 lines each; grep for `Configuration`, `QTimer`, `connect(`, `signal.`, `open(` finds nothing. Each only calls `register_tag` and builds a `RustModel`. |

## Gaps

G1. **Auto-load by foreground program: nobody watches the foreground program.**
Python: `gremlin/process_monitor.py` `ProcessMonitor` (1 s loop, `win32gui` foreground window, emits
`process_changed`), started by `Backend._sync_process_monitor` while auto-load is on, relayed to
`_active_process_changed_cb`. Rust: `main_window/backend.rs:589` `active_process_changed` exists and
`runtime/mod.rs:76` has a shutdown step named ProcessMonitor, but no non-test code calls
`active_process_changed` or reads the foreground window for this purpose (`git grep GetForegroundWindow`
finds only `os_win/src/screen_saver_win.rs`, which is Screen Saver Mode). The coverage map marks
`process_monitor.py` "ported" because only `list_current_processes` is ported
(`app/src/options_host.rs:225`). Spec: page 02 Q19 (start only while auto-load is on) and G21 (connect
before start so the first program is not missed); Options > Profile > Auto-loading.

G2. **Command line and "open the last profile" are not done.**
Python: `process_cmd_args` (`--profile` with a path relative to the launch folder, "Profile not found."
notice, otherwise `openLastProfile`; `--enable` starts Run; `--start-minimized` minimizes, to the tray when
Minimize to tray is on). Rust: `main_window/backend.rs:1196` `open_last_profile` and `activate_gremlin`
exist, but `shell/program.rs` (build_app, lines 995-1100) and `shell/startup.rs` never parse `--profile`,
`--enable` or `--start-minimized`, and nothing calls `open_last_profile` outside `backend_model.rs`
dispatch (`git grep openLastProfile` on qml: no hit). Effect: the program starts with an empty profile
instead of the last one, and the Windows sign-in entry (`--start-minimized`) does nothing. Spec: 01 S7,
S8, S9, S10, S85, S194.

G3. **Update check at start does not run.**
Python: `gremlin.ui.update_model.startup(self.updater)` after Main.qml loads (cleans old installers, checks
when wanted). Rust: `update_model.rs:308` `fn startup` exists as an invokable, but `program_screens.rs:371`
`install_updater_model` only makes the model; no caller of `startup` in `app/` or in the QML.
Spec: 01 S11 (the update check comes at most once, once the main window is up).

G4. **Two start-of-session notices are never delivered.**
Python: `config.announce_damaged_settings()` ("Settings Reset", copy path) and
`util.announce_folder_fallbacks()` ("Folder Not Found"), both after the window is up. Rust owners exist
(`core/config.rs:659` `take_notices`; `core/data_folder.rs:96` `announce_folder_fallbacks`) but `git grep`
finds no caller in `app/` or `ui/` outside tests. Spec: 01 S11, S26, Q5/S126.

G5. **"Keep tracing on after a restart" is not restored.**
Python: `trace_model.start()` in `JoystickGremlinApp.__init__` (01 S186). Rust: `core/trace.rs:1888`
`restore_at_start` is called only from tests (`trace.rs:2767,2775`). Spec: 01 S186 (and S185 state snapshot).

G6. **HidHide settings are not applied at start (outside the 47 rows, found in the same start-up read).**
Python: `hidhide_setup.apply_on_start()` (not off-screen). Rust: `drivers/src/hidhide_setup.rs:701`
`apply_on_start` exists; its only callers are in `hidhide_setup/tests.rs`, none in `app/src`. Spec page:
HidHide settings, not looked up (unverified which section).

## Not decided or not read

- The rest of `rust_install.py` (about 100 install functions), `history.py`, `store.py`, `osc_device_file.py`,
  `logical_device_file.py`, `device_forget.py`, `device_aliases.py`, `history_modules.py`, `log_file.py` rotation:
  verdict taken from the coverage map's owner column plus the existence of the Rust owner; bodies not re-read.
- `joystick_gremlin.py` was compared only for the `JoystickGremlinApp.__init__` start-up sequence and the quit
  order; `main()`'s other steps (lock file, second copy, restart) are covered by `shell_expected.json` goldens per the map.
- The 9 "data side" rows were not audited.
