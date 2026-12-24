# Golden files

Saved answers (JSON, XML, text) that the Rust tests read and compare with. They were first
written by the Python program; the Python program, its tests and the generators
(`make_*.py`, `golden_boot.py`, `compare.py`) are retired (user decision
D-RUST-J-PY-SOURCES, 2026-12-21), so **every file here is kept by hand**: it is the expected
result of the Rust test that reads it. Change one only when the Rust program's behaviour
changes on purpose (a spec change), and edit the file itself.

Unread data was deleted on 2026-12-21: ten files no test read (`activity_log_expected`,
`config_facade_expected`, `history_facade_expected`, `logical_file_facade_expected`,
`module_folders_expected`, `module_pictures_expected`, `modules_backend_expected`,
`notice_order`, `osc_feedback_python_steps`, `osc_files_facade_expected`) and two unread files
under `stores/samples/`.

The one exception to "Rust tests only" is `pipe_wire_handshake.json`: Python
`test/unit/test_pipe_wire.py` (the control API client `tools/gremlin_mcp/pipe_wire.py`) also reads it, and
`python test/unit/test_pipe_wire.py --update` still writes it.

## File -> the tests that read it

Paths are under `native/crates/` (or as written). A file used by several tests lists them all.

| File or folder | Read by |
|---|---|
| `action_registry.json` | `core/src/action_registry/tests.rs` (core's stand-in table), `actions/tests/registry.rs` (the real table must equal it) |
| `axis_math.json` | `actions/src/math.rs` |
| `calibration_expected.json` | `ui/src/backends/calibration/tests.rs` |
| `control_answers.json` | `core/src/control.rs`, `core/src/control/tests.rs` |
| `ctl_option_answers.json` | `app/src/shell/ctl_calls/tests.rs` |
| `debug_mode_expected.json` | `ui/src/backends/debug_mode/tests.rs` |
| `device_aliases_expected.json` | `core/src/device_aliases.rs`, `core/src/device_aliases/tests.rs` |
| `device_database_expected.json` | `core/src/device_database.rs`, `core/src/device_database/tests.rs` |
| `device_forget_expected.json` | `core/src/device_forget.rs`, `core/src/device_forget/tests.rs` |
| `device_init_expected.json` | `app/src/runtime/devices.rs`, `app/src/runtime/tests.rs` |
| `device_map_pairing_expected.json` | `ui/src/backends/device_map_pairing/tests.rs` |
| `device_paths_expected.json` | `drivers/src/device_paths.rs`, `drivers/src/device_paths/tests.rs` |
| `device_reset_expected.json` | `drivers/src/hidhide_setup/tests.rs`, `os_win/src/device_reset/tests.rs` |
| `diagnostics_backend_expected.json` | `ui/src/backends/diagnostics/tests.rs` |
| `diagnostics_expected.json` | `os_win/src/diagnostics/tests.rs` |
| `diagnostics_rows_expected.json` | `os_win/src/diagnostics/tests.rs` |
| `driver_abi.json` | `drivers/src/abi.rs`, `drivers/src/dill.rs`, `drivers/src/dll.rs`, `drivers/src/golden_tests.rs`, `drivers/src/lib.rs`, `os_win/src/sendinput.rs` |
| `drivers_backend.json` | `ui/src/backends/drivers/tests.rs` |
| `edit_lock_expected.json` | `ui/src/backends/edit_lock/tests.rs` |
| `folder_memory_expected.json` | `ui/src/folder_memory/tests.rs` |
| `hardware_host_expected.json` | `ui/src/backends/hardware_host/tests.rs` |
| `hardware_page_backend_expected.json` | `ui/src/backends/hardware_layout/tests.rs` |
| `helper_vectors.json` | `helper/tests/common/mod.rs`, `helper/tests/vectors.rs` |
| `hidhide_backend.json` | `ui/src/backends/hidhide/tests.rs` |
| `hidhide_setup_expected.json` | `drivers/src/hidhide_setup/tests.rs`, `ui/src/backends/hidhide/tests.rs`, `ui/src/backends/scripts/tests.rs`, `ui/src/device_library_window/tests.rs`, `ui/src/device_pack_window/tests.rs` |
| `hidhide_watch_expected.json` | `drivers/src/hidhide_watch/tests.rs` |
| `history_describe.json` | `core/tests/history_golden.rs` |
| `history_window_backend_expected.json` | `ui/src/backends/history/tests.rs` |
| `input_monitor_expected.json` | `core/src/input_monitor/tests.rs` |
| `input_tester_link_expected.json` | `os_win/src/input_tester_link/tests.rs` |
| `key_tables.json` | `actions/tests/gmap_write.rs`, `core/src/keys.rs` |
| `keyboard_page_backend_expected.json` | `ui/src/backends/keyboard_layout/tests.rs` |
| `launcher_expected.json` | `os_win/src/launcher.rs` |
| `library_backend_expected.json` | `app/src/library_owners/tests.rs` |
| `library_history_expected.json` | `app/src/library_owners/history_tests.rs` |
| `library_import_text_expected.json` | `core/src/library/tests/configurations.rs` |
| `live_log_backend_expected.json` | `ui/src/backends/live_log/tests.rs` |
| `log_feed_expected.json` | `core/src/log_feed/tests.rs` |
| `logical_page_backend_expected.json` | `ui/src/backends/logical_layout/tests.rs` |
| `logical_page_links_expected.json` | `ui/src/backends/logical_layout/tests.rs` |
| `logical_rows_expected.json` | `core/src/logical_device/tests.rs` |
| `main_backend_expected.json` | `ui/src/backends/main_backend/tests.rs` |
| `map_store_expected.json` | `ui/src/backends/map_store/tests.rs` |
| `module_pairing_expected.json` | `core/src/module_pairing.rs`, `core/src/module_pairing/tests.rs`, `ui/src/backends/viewer/tests.rs` |
| `options_backend.json` | `app/src/options_host.rs`, `app/src/options_host/tests.rs`, `ui/src/backends/options_window.rs`, `ui/src/backends/options_window/tests.rs` |
| `osc_companion_backend_expected.json` | `ui/src/backends/osc_companion/tests.rs` |
| `osc_feedback_backend_expected.json` | `ui/src/backends/osc_feedback/tests.rs` |
| `osc_page_backend_expected.json` | `ui/src/backends/osc_layout/tests.rs` |
| `osc_rows_expected.json` | `core/src/osc_device/testkit.rs`, `core/src/osc_device/tests.rs`, `core/src/osc_device_model/tests.rs`, `core/src/osc_rows/tests.rs` |
| `osc_server_backend_expected.json` | `ui/src/backends/osc_server/tests.rs` |
| `osc_tosc_bulk_expected.json` | `core/src/osc_bulk/tests.rs`, `core/src/osc_device/testkit.rs`, `core/src/osc_tosc/tests.rs` |
| `osc_vectors.json` | `core/src/osc.rs` |
| `output_module_devices_expected.json` | `core/src/output_devices/tests.rs` |
| `pack_backend_expected.json` | `app/src/pack_owners/tests.rs`, `core/src/stores/pack_bytes_tests.rs` |
| `pairing_expected.json` | `core/src/module_pairing.rs`, `core/src/module_pairing/tests.rs`, `core/src/pairing.rs`, `core/src/pairing/tests.rs`, `ui/src/backends/device_map_pairing/tests.rs`, `ui/src/backends/viewer/tests.rs` |
| `parity2_expected.json` | `app/src/options_host/parity_tests.rs`, `app/src/trace_targets/parity_tests.rs`, `core/src/threads/parity_tests.rs`, `os_win/src/event_hook/parity_tests.rs`, `ui/src/action_editors/macro/parity_tests.rs`, `ui/src/input_listener/significance/parity_tests.rs` |
| `parity_helpers_expected.json` | `actions/src/action_feedback/parity_tests.rs`, `actions/src/math/parity_tests.rs`, `app/src/logs.rs`, `core/src/action_write/parity_tests.rs`, `core/src/error/parity_tests.rs`, `core/src/fingerprint/parity_tests.rs`, `core/src/modules/parity_tests.rs`, `core/src/pytext/parity_tests.rs`, `core/src/references/parity_tests.rs`, `core/src/updater/parity_tests.rs`, `ui/src/diagnostics_window/parity_tests.rs` |
| `pipe_wire_handshake.json` | `core/src/wire.rs`, `test/unit/test_pipe_wire.py`, `tools/gremlin_mcp/pipe_wire.py` |
| `plugin_table_expected.json` | `actions/src/plugin_table.rs` |
| `process_paths_expected.json` | `os_win/src/process_paths/tests.rs` |
| `profile_qml_expected.json` | `ui/src/profile_qml/tests.rs` |
| `reset_devices_backend.json` | `ui/src/backends/reset_devices/tests.rs` |
| `runtime_order_expected.json` | `app/src/runtime/mod.rs`, `app/src/runtime/tests.rs` |
| `script_api.json` | `scripting/tests/host.rs`, `test/unit/test_package_lists.py` |
| `script_host_parts.json` | `scripting/tests/host_golden.rs` |
| `scripts_owner_expected.json` | `app/src/script_owner_tests.rs` |
| `settings_registry_expected.json` | `core/src/settings_registry.rs`, `core/src/settings_registry/table.rs`, `core/src/settings_registry/tests.rs` |
| `shell_expected.json` | `app/src/shell/dialogs.rs`, `app/src/shell/qt_log.rs`, `app/src/shell/tests.rs`, `os_win/src/instance_win.rs`, `os_win/src/instance_win/tests.rs` |
| `snapshot_check_expected.json` | `core/src/profile_model/tests.rs` |
| `sound_expected.json` | `os_win/src/sound.rs`, `os_win/src/sound/tests.rs` |
| `speech_expected.json` | `os_win/src/speech/tests.rs` |
| `ssm_backend_expected.json` | `ui/src/backends/screen_saver/tests.rs` |
| `ssm_scan.json` | `os_win/src/hid_report_scan/tests.rs`, `os_win/src/power_requests/tests.rs` |
| `ssm_start_expected.json` | `ui/src/backends/screen_saver/program.rs`, `ui/src/backends/screen_saver/program/tests.rs` |
| `startup_entry_expected.json` | `os_win/src/startup_entry/tests.rs` |
| `text_diff_expected.json` | `core/src/text_diff.rs` |
| `trace_backend_expected.json` | `ui/src/backends/trace/tests.rs` |
| `update_backend.json` | `ui/src/backends/update/tests.rs` |
| `whats_new_backend.json` | `ui/src/backends/whats_new/tests.rs` |
| `xbox_page_backend_expected.json` | `app/src/xbox_wiring/tests.rs`, `ui/src/backends/xbox_page/tests.rs` |
| `profile/` (`actions_all.xml`, `devices_mixed.xml`, `empty.xml`, `raw_xml.xml`, `v17_sample.xml`) | `core` `profile_model`, `profile_xml`, `action_analysis`, `search_index`, `history_profile` tests; `actions` `action_feedback` tests; `app` `editor_install`, `xbox_wiring`, `scripts_wiring` tests (found by name: `git grep actions_all native`) |
| `profile_sections/` (`sections_in.xml`, `sections_out.xml`) | `core/src/profile_model/tests.rs` (unknown top-level sections are dropped on save) |
| `stores/samples/` (see `stores/README.md`) | `core/src/config/tests.rs`, `core/src/history/tests.rs`, `core/src/library/tests/mod.rs`, `core/src/library_copy/support.rs`, `core/src/recovery.rs` and others (`git grep stores/samples native`) |
| `scripts_owner_fixtures/` | `app/src/script_owner_tests.rs` |

Files kept next to their tests (not in this folder): `core/src/device_pack/testdata/`,
`core/src/device_zip/testdata/`, `core/src/library_copy/testdata/`,
`core/src/library_profiles/testdata/`, `core/src/health/testdata/`,
`ui_shim/testdata/pictures.json`, `ui/src/backends/layout_profile/testdata/expected.json`.

## Profile samples (`profile/`)

- `v17_sample.xml`: the version 17 layout written by hand (16 S3): starts with Treat as, a virtual button, a Note, a place and connections; two starts on one input; boxes with places, two numbered connections on one point in file order, a box reached by two connections, a loop through a Wait box, a Chain with `steps`, a Condition's mode test, boxes nothing reaches with `<lane mode binding>` and with `<lane mode>` only, and an unknown kind with its connections and place; saved byte for byte (`core/src/profile_xml/tests.rs`, `tests_v17.rs`).

- `actions_all.xml`: every built-in action that a profile can save (27 types;
  `reference` is an editor placeholder and is never written) with non-default
  settings, nested containers, four modes with parents, an axis button map,
  float text in Python `str()` form (`1e-05`, `0.30000000000000004`,
  `1e+16`, `inf`), `True`/`False`, text that needs escaping.
- `devices_mixed.xml`: a stick, a throttle, pedals, the keyboard and the
  Logical Device, axis-as-button and hat-as-button virtual buttons, the
  device list, and scripts with variables (bool, float incl. `inf`, int,
  keyboard, mode, selection, string).
- `raw_xml.xml`: an action of a type this program doesn't have and macro
  steps it can't read, kept as raw XML.
- `empty.xml`: a new profile.

Not in the samples: script variables of type physical-input, vJoy,
Logical Device and OSC (they need devices or module files; their XML is
covered by the program's own tests), and a Cubic Bezier response curve.

The Rust program is held to the MEANING of these files (load, save, same meaning), not to
the byte layout the Python writer used; raw XML kept as it was does not grow on save.
