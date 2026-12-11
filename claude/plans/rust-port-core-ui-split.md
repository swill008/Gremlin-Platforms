# Rust port: splitting the core from the UI before stage F (2026-12-11)

## Status (2026-12-11)

All 16 splits landed (S1-S16). The guard `test/unit/test_core_imports_no_ui.py` now has an empty allow-list. Behaviour unchanged (Spec: none).

Planning only, not approved to build. Written by agent F-SPLIT (read-only study).
Answers risk 1 of `claude/plans/rust-port-screen-order.md` ("Core code imports nine UI
files"). Stage F moves the core (driver wrappers, input thread, wiring, the actions' run-time
logic) to Rust; the UI (`gremlin/ui/`, the actions' editor models) moves later, screen by
screen. The core cannot move while it imports Qt UI objects, so these splits come first.

Every claim below names the file and line it was read from (branch `rust-port`, working tree
of 2026-12-11). Other agents were editing `gremlin/control_api.py`, `gremlin_ctl/`,
`gremlin/device_disable.py`, `gremlin/test_api.py` and `gremlin/macro.py` while this was
written; their line numbers may move.

## 1. What imports the UI today

Searched with ripgrep over `gremlin/` (outside `gremlin/ui/`), `action_plugins/` and
`joystick_gremlin.py`, for `from gremlin.ui`, `import gremlin.ui` and `from gremlin import ui`,
at module level and inside functions. Dynamic look-ups (`sys.modules.get("gremlin.ui…")`,
`importlib`) were searched too: none in core files.

| Where | Import sites | Files | UI modules reached |
|---|---|---|---|
| Core `gremlin/*.py` and `gremlin/modules/` | **45** (7 at module level, 38 inside functions) | 22 | 17 |
| `action_plugins/` (the 28 built-in actions) | **78** (42 at module level, 35 type-only under `if TYPE_CHECKING:`, 1 inside a function) | 31 | 6 |
| `joystick_gremlin.py` (the application shell) | 52 | 1 | about 45 |

The screen-order plan counted "nine UI files"; the full count is 17 UI modules reached from
core files. The shell's 52 imports are expected (it starts the UI) and are not a stage F
problem; they only need updating when a split renames what they import.

One more coupling that is not an import: `gremlin/plugin_manager.py:172-178` calls
`QtQml.qmlRegisterType(action.model, …)` for every action, so the core's plugin loader
registers QML editor types.

### 1a. Core files (45 sites)

| UI module | Core site (file:line) | Names used | What for |
|---|---|---|---|
| `live_debug` | `history.py:526`, `library_profiles.py:337`, `modules/registry.py:136`, `profile.py:1586`, `profile.py:1730`, `profile.py:1758` | `trace` | One activity line per file read or save, to logs.txt |
| `binding_catalog` | `binding_edit.py:96`, `binding_edit.py:397` | `editing_locked` | Refuse Search edits and undo while the profile runs |
| `binding_catalog` | `binding_edit.py:104`, `usages.py:104` | `summarize_action` | An action's name and destination text |
| `binding_catalog` | `usages.py:111` | `collect_leaves` | The leaf actions of a binding, as text |
| `device_names` | `device_initialization.py:540` | `forget` (re-exported from `gremlin.device_aliases`) | Drop the aliases of a forgotten device |
| `device_names` | `input_monitor.py:117`, `references.py:193` | `shown_name` | The name every screen shows for a device |
| `hidhide` | `device_initialization.py:546` | `forget_devices` | Drop HidHide photos and links of a forgotten device |
| `hidhide` | `hidhide_watch.py:182`, `hidhide_watch.py:200`, `hidhide_watch.py:310` | `_load_games`, `_hidhide_managed`, `_saved_cloak` and the other `_saved_*` readers | Compare HidHide with the saved setup; warn about game paths |
| `hidhide` | `input_tester_link.py:116`, `input_tester_link.py:509` | `_hidhide_managed`, `_saved_cloak`, `_saved_block_list`, `_saved_hidden`, `_load_games` | The HidHide state and fingerprint the Input Tester shows |
| `trace_model` | `input_tester_link.py:166` | `targets` | Which vJoy devices a stick's Map to vJoy actions reach |
| `type_aliases` | `input_tester_link.py:35` | `ta.QmlElement`, `ta.OQO` | Registers the `InputTesterLink` QML object defined in the same file (`input_tester_link.py:638`) |
| `device_pack` | `device_library.py:1240` | `collect_wires` | The wires that go into a saved setup's `.gmap` |
| `device_pack` | `device_library.py:2347`, `device_library.py:2618` | pack helpers | Export Saved Setup |
| `device_pack` | `library_copy.py:33` (module level) | `pack_item_ids`, `_read_zip`, `_device_limits`, `_checked_ids`, `_plan_wires`, `apply_zip`, `_input_word`, `_retarget_vjoy` (`library_copy.py:305-1211`) | Copy, Swap and Change vJoy Output across profiles |
| `window_trace` | `diagnostics.py:221` | `state_text` | The window state block in Save Diagnostics |
| `window_trace` | `watchdog.py:700`, `watchdog.py:715` | `last_known`, `note` | The Not responding dump; one window event |
| `hardware_profile` | `diagnostics.py:375` | `export_failure` | "Which file, which folder and why" text |
| `input_pairing` | `library_profiles.py:440` | `notify_bindings` | Announce that bindings changed (D-01-OWNER-NOTICES) |
| `history_model` | `library_undo.py:47` | `restore` (`library_undo.py:60`) | History's Restore of Device Library entries |
| `log_option` | `log_feed.py:121` | `apply_log_level` | Put the logger levels back when the Live feed stops |
| `option` | `control_api.py:1116`, `:1131`, `:1173`, `:1226` | `main_layout`, `entry_title`, `shown_setting`, `shown_choice`, `change_setting` | The control API's options calls |
| `backend` | `control_api.py:722`, `control_api.py:778` | `Backend.instance`, `register_api_calls` | Menu command calls join; calls that need the window (`control_api.py:824`, `:987`, `:1044`, `:1070`) |
| `control_windows` | `control_api.py:735` | `register_api_calls` | Window calls (open, read, press, type, screenshot) join |
| `device` | `osc_bulk.py:11` | `QML_IMPORT_NAME`, `QML_IMPORT_MAJOR_VERSION` | Registers the `OscBulkCapture` QML object (`osc_bulk.py:110`) |
| `type_aliases` | `osc_bulk.py:8`, `osc_companion_check.py:16` | `ta.QmlElement` | Registers `OscBulkCapture` and `OscCompanionCheck` (`osc_companion_check.py:133`) |
| `device` | `osc_persist.py:20` (module level) | `InputIdentifier` | Patches `InputIdentifier.label` and `.linear_index` for the OSC device at import (`osc_persist.py:22-104`) |
| `action_model` | `unknown_action.py:19` (module level) | `ActionModel` | The editor model of an action whose plugin is unknown |

Note: `osc_persist` is imported by core code (`input_cache.py:597`, `macro.py:1067`,
`profile.py:2144`, `validate.py:359`), so importing those pulls in `gremlin.ui.device` and its
Qt object types.

`gremlin/signal.py:54` only names `gremlin.ui.input_pairing` in a comment.

### 1b. Action plugins (78 sites)

- Every action (`action_plugins/<name>/__init__.py`) holds three things in one file: the
  data class (`AbstractActionData`), the run-time functor (`AbstractFunctor`) and the editor
  model (`ActionModel` subclass, a Qt object for QML). The data class points at its model
  (`action_plugins/chain/__init__.py:177`: `model = ChainModel`), and
  `gremlin/ui/profile.py:339` builds the model from `action.model`.
- The type-only imports (`InputItemBindingModel` under `if TYPE_CHECKING:`) cost nothing at
  run time but still name UI types.
- Deeper mixes, where the data objects themselves are Qt objects:
  `action_plugins/condition/condition.py:103` (`AbstractCondition(EditNoted, QtCore.QObject)`,
  QML elements at `:344`, `:502`, `:608`), `action_plugins/response_curve/__init__.py:119` and
  `:179` (`Deadzone`, `ControlPoint` as QObjects), `action_plugins/macro/__init__.py:68-675`
  (a QObject per macro step kind), `action_plugins/map_to_logical_device/__init__.py:343`
  (`ControlPicker`).
- One run-time call into the UI: Load Profile's functor hands off to
  `_load_on_main` (`action_plugins/load_profile/__init__.py:72-101`), which calls
  `backend.Backend()` for the unsaved-changes check and `Backend().run_profile(path)`.
- `action_plugins/condition/condition.py:746` calls `device_names.shown_name`.
- `action_plugins/macro/__init__.py:61` uses `gremlin.ui.util.MacroRecorder` in the model
  only (`:942`).

### 1c. Precedents already in the code

- The settings core is handed its UI helpers instead of importing them:
  `joystick_gremlin.py:60-93` passes `trace`, `title` and `write_text` to
  `gremlin.config.use` (`gremlin/config.py:55`).
- `gremlin/modules/pack_checks.py` was moved out of `device_pack` "so the modules package
  imports no UI" (`claude/program-map/08-history-pack-automap.md:19`).
- `gremlin.device_aliases` already owns the device names; `gremlin/ui/device_names.py:17-29`
  only re-exports them and adds `shown_name` and the `DeviceNames` QML object.

## 2. Each UI file: pure part, Qt part, proposed split

"Pure" means no Qt UI types (no QObject subclasses for QML, no windows, no QML engine). Use of
`gremlin.signal` (the core's own signal hub) and `QtCore` value types is noted but counted as
core, because core files already use them today.

| # | UI file | Pure part (moves to core) | Qt UI part (stays) | Proposed split |
|---|---|---|---|---|
| S1 | `ui/live_debug.py` (948 lines) | `log_path`, `start`, `trace`, `_write_buffer`, `flush` and the buffer (`:29-88`); uses only `deferred_write` | `LiveLog`, `DebugLog`, `InputMonitor` (`:90`, `:333`, `:849`) | New core module **`gremlin/activity_log.py`**; every caller (6 core sites, `ui/device_pack.py:33`, `ui/hardware_profile.py:27`, `ui/module_model.py:27`, `joystick_gremlin.py:66`, `:1079`) imports from it. |
| S2 | `ui/binding_catalog.py` (276) | Everything above `:253`: action names, type filters, `summarize_action`, `collect_leaves`, `sequences_for_item`, notes, `editing_locked` (imports only `run_scope`, `sensitivity_shape`, `wiring`) | `EditLock` (`:253-276`) | New core module **`gremlin/binding_summary.py`**; `binding_catalog.py` keeps `EditLock` only; UI importers (`control_layout`, `hardware_layout`, `keyboard_layout`, `sensitivity_window`, `ui/profile.py:908`) switch. |
| S3 | `ui/device_names.py` (58) | `shown_name` (`:37-44`); everything else is already in `gremlin.device_aliases` | `DeviceNames` (`:47`) | Move `shown_name` into **`gremlin/device_aliases.py`** (its owner). Core callers (`device_initialization.py:540`, `input_monitor.py:117`, `references.py:193`, `condition.py:746`) and `ui/input_pairing.py:157`, `ui/device.py:86` import from `device_aliases`. |
| S4 | `ui/input_pairing.py` (334) | `:21-240`: refs, maps, labels, `parse_guid`, `device_label`, `_mapped_rows`, `walk_actions` alias, `watch_bindings`/`notify_bindings` (the `BurstNotice` on `signal.bindingsChanged`) | `_MappedModel` and the three `Mapped*Model` QML types (`:243-334`) | New core module **`gremlin/pairing.py`**; the UI file keeps the models. 13 UI importers switch (`device_pack`, `hardware_profile`, `history_model`, `module_model`, `module_pairing`, `pair_live`, `viewer_devices`, `xbox_viewer`, `xbox_device_model`, `xbox_output_list`, `search_model`, `trace_model`, `device_map_labels`, `live_input`) plus `library_profiles.py:440` and `joystick_gremlin.py:1119`. |
| S5 | `ui/window_trace.py` (503) | `note`, `warn`, `_remember`, `last_known`, `set_tray_state_reader`, `_tray_says`, the `_last` store (`:51-112`, `:488-495`) | `WindowTrace`, `state_text` (reads the `QQuickWindow` and the QML context, `:395-455`), `install`, `expose` | New core module **`gremlin/window_state.py`** with the plain store and a registered reader: the UI registers `state_text` when `window_trace` is imported (it is imported at `joystick_gremlin.py:1172`, before any Save Diagnostics). `diagnostics.py:221` and `watchdog.py:700/715` call `window_state`. `_clock_text` uses `QtCore.QTime` (`:107-111`); it can stay as is in the move. |
| S6 | `ui/log_option.py` (132) | `LEVEL_NAMES`, `normalize_level`, `apply_log_level` (`:20-73`) | `_LevelNotifier`, `LogLevelModel` (`:76-132`) | New core module **`gremlin/log_level.py`**; `log_feed.py:121`, `ui/live_debug.py:643`, `ui/debug_mode.py:55`, `ui/history_model.py:746`, `joystick_gremlin.py:1090` switch. The two-way call with `log_feed.reassert` stays as today (both lazy). |
| S7 | `ui/hardware_profile.py` (2,457) | `_write_problem`, `export_failure` (`:175-215`) | The rest (`HardwareProfile` QML type, image and print helpers) | New core module **`gremlin/write_failure.py`**; `diagnostics.py:375`, `ui/device_pack.py:909` and `hardware_profile` itself import it. Only these two functions move; `hardware_profile` is otherwise a screen backend (stage H). |
| S8 | `ui/trace_model.py` (849) | `targets` (`:176-215`) and `_devices` (`:152-173`) | `TraceTree`, `TraceLines`, `TraceSwitch`, `TraceView`, `_Signals` | New core module **`gremlin/trace_targets.py`** (or into `gremlin/trace.py`; option b below); `input_tester_link.py:166` and `trace_model` import it. `targets` walks with `usages.walk_actions` directly instead of the `input_pairing` alias. |
| S9 | `ui/hidhide.py` (1,344) | The saved HidHide setup: `_ensure_options`, games, photos, links, `forget_devices`, the `_saved_*`/`_save_*` pairs, managed flag, `_apply_saved_*`, `apply_on_start`, `apply_saved_list` (`:60-470`, `:1279-1344`) | `HidHideModel` (`:708-1278`) and the device-list helpers only it uses (`:480-707`, to be confirmed per function) | New core module **`gremlin/hidhide_setup.py`** beside `hidhide_driver.py` and `hidhide_watch.py`. Callers: `device_initialization.py:546`, `hidhide_watch.py:182/200/310`, `input_tester_link.py:116/509`, `joystick_gremlin.py:986/1096`. The leading underscores become public names (the core reads them). `_card_photo` uses `QtCore.QUrl.toLocalFile` (`:239`); keep it in the move. |
| S10 | `ui/history_model.py` (1,229) | Describe and restore: `:66-890` (`describe`, `restore`, `_restore_*`) | `HistoryModel` (`:891`) | New core module **`gremlin/history_restore.py`**. Needs S4 (`parse_guid`), S12 (`entry_title`, `shown_choice`), S13 (`module_text`) and S6 first. `_apply_at_once` (`:742-765`) imports `ui_scale_option` to apply a UI scale change at once: invert it with a small registry ("apply now" callbacks per setting key) that the UI fills at start-up. `library_undo.py:47` then imports the core module. |
| S11 | `ui/backend.py`, `ui/control_windows.py` (control API) | none (both are UI by nature: the menu command bridge and the window driver) | all | Invert: `control_api.attach_ui` (`control_api.py:715-740`) stops importing the UI; the shell (`joystick_gremlin.py:1424`) passes the two registrars in, as `config.use` does. `_backend()` (`:777-783`) becomes a registered getter. See question 2 for whether this is needed in stage F at all. |
| S12 | `ui/option.py` (1,186) | The Options layout and setting helpers: tables (`:32-186`), `setting_enabled`, start-with-Windows read/write, `shown_choice`, `stored_choice`, `main_layout`, `entry_title`, `group_title`, `shown_setting`, `change_setting` (`:187-469`) | `ConfigSectionModel`, `ConfigGroupModel`, `ConfigEntryModel`, the option widgets (`:470-1186`) | New core module **`gremlin/settings_layout.py`**. Callers: `control_api.py` (4 sites), `ui/history_model.py:32/301`, `joystick_gremlin.py:72`, `ui/device_map_options.py:25` and the option models. |
| S13 | `ui/device_pack.py` (3,188) | Nearly all of it: no Qt classes; one `QtCore.QBuffer`/`QtGui.QImageReader` read of a PNG text chunk (`:1672-1676`) | none | **Move the file to `gremlin/device_pack.py`** (as `pack_checks` was). Its own UI imports must go first: `live_debug.trace` (S1), `input_pairing` (S4), `hardware_profile.export_failure` (S7), `keyboard_layout.key_name`/`key_code` (`:140`, pure functions at `ui/keyboard_layout.py:59-74`, move to a core **`gremlin/key_names.py`**), and `ui/profile.delete_mode` (`:2659`; `ui/profile.py:974`, uses `ModeManager` and signals, to be confirmed pure, then moved to a core **`gremlin/mode_delete.py`**). Callers: `device_library.py` (3), `library_copy.py:33`, `ui/history_model.py:291`, `ui/hardware_profile.py` (15 sites). |
| S14 | `gremlin/osc_bulk.py`, `gremlin/osc_companion_check.py`, `gremlin/input_tester_link.py` (UI objects living in core files) | `osc_companion_check.check` (`:51`) and the checks; `input_tester_link` above `:439` | `osc_bulk.py` is model code throughout (it emits the OSC model's signals, `:98-106`; only `ui/osc_device_model.py:19` uses it); `OscCompanionCheck` (`:133`); `_Watcher` and `InputTesterLink` (`input_tester_link.py:439`, `:638`) | Reverse direction: move `osc_bulk.py` into `gremlin/ui/`; move `OscCompanionCheck` and `InputTesterLink` (with `_Watcher`) into UI files (**`gremlin/ui/osc_companion_model.py`**, **`gremlin/ui/input_tester_model.py`**); the core files keep the logic. |
| S15 | `gremlin/osc_persist.py` patching `ui/device.InputIdentifier` | `osc_label`, `osc_linear_index`, references | the patch (`:22-104`) | Invert: `InputIdentifier.label` and `.linear_index` in `ui/device.py` ask `osc_persist` for the OSC device; `osc_persist` no longer imports the UI. |
| S16 | `ui/action_model.py` and the 28 actions | Data classes and functors | Every `*Model(ActionModel)` and the QObject helpers in 1b | Per action, a **`model.py`** next to `__init__.py` holding the model; the data class drops its `model` attribute; a UI registry (**`gremlin/ui/action_models.py`**, tag to model class) replaces `action.model`, and QML registration moves from `plugin_manager.py:172` to that UI registry. Same for `unknown_action.py`. Load Profile's main-thread hand-off calls a registered "run this profile" hook instead of `Backend()`. Condition, Response Curve, Macro and Map to Logical Device need their Qt data objects split into plain data plus a QML wrapper. |

## 3. Order, tests that pin each piece, map pages

Effort figures: `claude/timings.md` has a "Refactor" kind (5-10 min per agent). It has no
rows for splits the size of S9, S13 or S16; those are marked as rough guesses. Each split also
needs its pre-commit quick tests (`run_tests.py --changed`, targeted tests, the pyright
baseline).

### Wave 1: independent, small (can run in parallel; one agent each)

| Split | Tests that pin it today (test/unit) | Map pages (section 2 files, section 3 owns) | Effort |
|---|---|---|---|
| S1 activity log | `test_live_log_debug.py`, `test_write_less.py`, `test_modules_layer.py`, `test_log_feed.py`, `test_program_fixes.py`, `test_settings_file_damage.py`, `test_final_01.py`, `test_batch2_B1.py`, `test_input_monitor.py`, `test_qt_log.py` | 01 (live_debug), 03 and 04 (callers) | 5-10 min (timings.md: refactor) |
| S2 binding summary | `test_binding_catalog.py`, `test_binding_edit.py`, `test_catalog_actions.py`, `test_catalog_display.py`, `test_row_bindings.py`, `test_labels_and_limits.py`, and 9 more files that name `binding_catalog` | 05 (binding_catalog), 01 (binding_edit, usages) | 5-10 min (timings.md: refactor) |
| S3 shown name | `test_device_label.py`; 32 files name `device_names` (several smoke tests and `conftest.py` patch it; each patch target moves) | 02 (device_names, device_aliases), 10 | 5-10 min (timings.md: refactor) |
| S5 window state | `test_window_trace.py`, `test_watchdog_recent.py`, `test_watchdog_input_thread.py`, `test_diagnostics_window.py`, `test_tray_window_sync.py`, `test_tray_display_notify_warn.py`, `test_memory_release.py`, `test_page_loaders_traced.py`, `test_sensitivity_window_model.py` | 01 (window_trace, diagnostics, watchdog) | 5-10 min (timings.md: refactor) |
| S6 log level | `test_log_feed.py`, `test_handson_F6_log_level_history.py`, `test_final_01.py`, `test_final_02.py`, `test_batch2_b7.py`, `test_startup_messages.py` | 01 (log_option, log_feed) | 5-10 min (timings.md: refactor) |
| S7 write failure | `test_export_background.py` | 07 and 03 (hardware_profile), 01 (diagnostics) | 3-8 min (timings.md: agent fix) |

### Wave 2: after wave 1 (still independent of each other)

| Split | Needs | Tests | Map pages | Effort |
|---|---|---|---|---|
| S4 pairing | S3 | `test_device_label.py`, `test_owner_notices_senders.py`, `test_walkers_on_usages.py`, `test_wiring_labels.py`, `test_search_model.py`, `test_driven_by_follows_edits.py`, and 8 more | 07 (input_pairing), 01 (D-01-OWNER-NOTICES names the sender) | 5-10 min (timings.md: refactor) |
| S8 trace targets | none (can join wave 1) | `test_input_tester_link.py`, `test_input_tester_e2e.py`, `test_input_tester_e2e2.py`, `test_trace_tab.py`, `test_trace_snapshot.py` | 01, 02 (trace_model, input_tester_link) | 3-8 min (timings.md: agent fix) |
| S12 settings layout | none | 28 files name `ui.option`, among them `test_control_api.py`, `test_control_api_e2e.py`, `test_config_pages_shared_pieces.py`, `test_device_map_options.py` | 01 (option.py), and the pages that list it in section 2: 02, 04, 05, 09, 12, 13 | 5-10 min (timings.md: refactor); waits for the control API agents to finish with `control_api.py` |
| S14 UI objects out of core files | none | `test_osc_companion_check.py`, `test_trace_osc_output.py`, the 7 `osc_bulk` files, the 14 `input_tester_link` files | 09 (osc_bulk, osc_companion_check), 02 (input_tester_link), 01 | 5-10 min (timings.md: refactor) |
| S15 OSC label inversion | none | `test_osc_refs.py`, `test_program_imports.py`, `test_trace_osc_setup.py` | 09, 07 (osc_persist), 02 (ui/device.py) | 3-8 min (timings.md: agent fix) |
| S9 HidHide setup | none | 24 files name `ui.hidhide` (`test_hidhide_busy.py`, `test_hidhide_restart_warnings.py`, `test_device_reset_e2e.py`, …); many monkeypatch `hh._load_games` and the `_saved_*` readers, so every patch target moves | 02 (hidhide, hidhide_watch), 07 | no timing data for a split this size; rough guess 20-30 min |

### Wave 3: depends on waves 1-2

| Split | Needs | Tests | Map pages | Effort |
|---|---|---|---|---|
| S13 Device Pack to core | S1, S4, S7, `key_names`, `mode_delete` | 56 files name `device_pack` (`test_b2_PACK.py`, `test_b2_zip.py`, `test_b2_lib.py`, `test_b2_e2e.py`, …) | 03, 08, 09, 10 (device_pack in section 2), 01 | no timing data; rough guess 30-45 min (mostly test import updates) |
| S10 History restore to core | S4, S6, S12, S13 | 42 files name `history_model` | 08 (history_model), 01, 10 | no timing data; rough guess 20-30 min |

### Wave 4: last, larger

| Split | Needs | Tests | Map pages | Effort |
|---|---|---|---|---|
| S11 control API registrars | question 2; the control API agents finished | `test_control_api.py`, `test_control_api_e2e.py`, `test_control_api_windows.py` | 13, 01 | 5-10 min (timings.md: refactor) |
| S16 action models apart | S3; question 3 | `plugin_manager` or `qmlRegisterType` appear in 99 test files; every action's tests; `test_golden_profile.py`, `test_references_declared.py`, `test_data_safety.py` for `unknown_action` | 05 (plugin_manager, action_model, unknown_action), 06 | no timing data; rough guess 2-4 h across parallel agents (28 actions; Condition, Response Curve, Macro and Map to Logical Device are the hard ones) |

A guard test belongs with the first batch: a test that fails when a file outside
`gremlin/ui/` (and outside the shell) imports `gremlin.ui`, with an allow-list that shrinks as
each split lands. It keeps the count from growing back during the freeze.

## 4. Pure moves and what needs the user

| Split | Kind | Spec line |
|---|---|---|
| S1, S2, S3, S4, S6, S7, S8, S12, S13, S14 | Pure moves: code moves file, callers re-point, nothing is shown or done differently | `Spec: none (no behaviour change)`; map section 2/3/4 entries updated in the same batch |
| S5 window state | Inversion; same output in the program. Only a process that never imports `window_trace` (some tests) would get the "not available" text instead of the "window trace not installed" block | `Spec: none`; mention in the report |
| S15 OSC label | Inversion; the label is applied always instead of after `osc_persist` is imported. In the program it is always imported (`joystick_gremlin.py:195`), so no visible change | `Spec: none` |
| S9 HidHide setup | Pure move, but the underscore readers become public names and many tests re-point | `Spec: none` |
| S10 History restore | Pure move plus the "apply now" registry for the UI scale | `Spec: none`; the registry is an internal hook |
| S11 control API | Inversion of who joins whom; same calls offered | `Spec: none` if question 2 is a); 13 section 3/4 text changes |
| S16 action models | Needs the user: it changes how actions are registered (05 S1, "an action that can't be imported or registered stops start-up", `plugin_manager.py:149-150`) and the Load Profile hand-off (Run/Stop order, page 06). Behaviour is meant to stay the same, but the spec statements that name the registration path must be re-read first | Spec page 05 (S1) and 06, after the user's answer |

None of the splits leave a shim or a re-export of the old name: the program is unreleased, so
callers re-point in the same batch (the clean design first, per CLAUDE.md).

## Questions for the user

Answered 2026-12-11 (user: "approved as recommended"): 1a, 2a, 3a. Spec re-read for S16 (lead, 2026-12-11): 05 S1 (every built-in action loads at start; a broken one stops start-up) and 06 S16 / S105 (the Load Profile Stop-load-Run hand-off on the main thread) state behaviour, not the registration path, and stay true after S16; S16 changes map sections 2-4 (plugin_manager, action_model, the new UI registry) only, so its commits carry `Spec: none (no behaviour change)` unless a split shows otherwise.

1. **Where do the pure parts go: new small core modules, or the existing owners?**

   Most pure parts have an obvious home. The plan above uses new small modules
   (`activity_log`, `binding_summary`, `pairing`, `window_state`, `log_level`,
   `write_failure`, `trace_targets`, `hidhide_setup`, `settings_layout`, `history_restore`,
   `key_names`, `mode_delete`) and folds two into existing owners (`shown_name` into
   `device_aliases`, Device Pack moved whole).

   - a) New small core modules, one per moved job, as listed (recommended: one owner per
     job, each later becomes one Rust module).
   - b) Fold into existing owners where one fits (`trace_targets` into `gremlin/trace.py`,
     `log_level` into `log_feed`, `write_failure` into `diagnostics`), fewer files but larger
     ones.

2. **Does the control API's link to the UI have to be cut in stage F?**

   `control_api.py` reaches the window, the menu commands and Options. In
   `claude/plans/rust-port-pipe-protocol.md` (proposal, not decided) the pipe moves to Rust.

   - a) Cut it now with registrars (S11): the shell hands the UI's calls in, so the control
     API server can move with the core (recommended; small, and it matches the
     `config.use` precedent).
   - b) Treat the control API as UI-side until stage H and leave its 7 imports.

3. **When are the actions' editor models split off (S16)?**

   - a) In stage F, before the actions' run-time logic moves, one agent per few actions,
     with Condition, Response Curve, Macro and Map to Logical Device as their own agents
     (recommended: stage F moves the functors, which cannot carry Qt models along).
   - b) Keep data, functor and model together and move each action whole in stage H.

## Unverified

- Which helpers in `ui/hidhide.py:480-707` are used only by `HidHideModel` (read by name
  only).
- Whether `ui/profile.py:974` `delete_mode` has any QML-side dependency besides signals.
- Whether every `TYPE_CHECKING` block in `action_plugins/` holds only UI types.
- Test counts are files that name the module, not tests that would break.
