# Rust port, J3 gate: what goes when the hybrid is deleted

Written 2026-12-12 by DOCS-J3 from `claude/plans/rust-port-temporary-code.md` (the tracker; branch fu21-j3 at 1d170342c),
`claude/plans/rust-port-stage-j.md` section 5 "The switch (J3)" and the files on the branch. Nothing is deleted by this
list. The "hybrid" is the Rust UI loaded into the PySide6 process: `gremlin/rust_ui.py`, `gremlin/ui/rust_install.py`,
`joystick_gremlin.py`, the `pyext` Cargo feature and PySide6. Line counts are from `wc -l` on that commit.

Marks: **FLAG** = the code is still referenced by code the Rust program keeps, or a prerequisite is not done; read the
"Flags" section before deleting. Rows are tracker refs (TMP-n). The J3 gate guard (`test/unit/test_temporary_code.py`,
turned on by creating `claude/plans/rust-port-j3-gate.flag`, which does not exist yet) fails on any `open` row, so every
`open` J3 row below is also a gate item.

## Size in one table

| Area | Tracker rows | Files (about) | Lines (about) |
|---|---|---|---|
| A. Python hybrid layer and facades | 1-7, 34, 36, 40-47, 49, 51 | 30 named | 12316 (`rust_install.py`) + 1574 (`joystick_gremlin.py`) + about 4600 (the rest named here) |
| B. Rust code in the `ui` crate that exists for Python | 8-27, 33, 35, 48, 50, 61 | 45 | about 17000 (`python.rs` 5787, `*_python.rs` 4300, `facade/` 3600, the rest) |
| C. Hybrid tests and test helpers | 29, 30, 47, 54, 55, 57, 58, 60 | 31 (30 + `fake_tray.py`) + 33 (32 + `test_install_connects_once.py`) + about 25 named | not counted |
| D. Build, packaging, CI | 28 (and the unmarked ones in section D) | about 12 | `joystick_gremlin.spec` 474, `gremlin_platforms.iss` (rewritten, not deleted) |
| E. Not deletions: stand-ins and `allow(dead_code)` in `app` to replace or drop | 37, 38, 52, 59, 63, 80, 81, 83, 90, 92-95, 140, 310-312, 314 | 12 | n/a |
| F. Already removed, kept | 53, 56, 62, 64, 82, 91, 96, 97, 98, 313 removed; 31, 32 kept | n/a | n/a |

The tracker's own summary says 67 open and 5 removed J3 rows, plus 3 open rows for J2 screen backends (25, 26, 39). Since
the summary was written TMP-53, 56, 62, 64, 82, 91, 96, 97, 98 and 313 were closed; the summary table in the tracker is
stale (not corrected here: the tracker is the lead's file).

## Flags (read first)

1. **FLAG, the `pyext`-gated Qt models and C++ that the Rust program needs.** `native/crates/ui/build.rs` builds these
   only with `pyext`: `control_layout_model.rs`, `hardware_layout_model.rs`, `osc_layout_model.rs`,
   `keyboard_layout_model.rs`, `logical_layout_model.rs`, `device_pack_model.rs`, `sensitivity_model.rs`,
   `input_listener_model.rs`, plus `binding_pages.cpp`, `keyboard_layout_model.cpp`, `logical_layout_model.cpp`,
   `sensitivity_live.cpp`, `input_listener_model.cpp`, `window_plumbing.cpp`, `leave_text.cpp`, `system_tray.cpp`, and
   `window_plumbing_python.rs` / `system_tray_python.rs` (the tray and the window plumbing, which are marked TMP-16 as
   Python entry points but hold the Qt halves too: `window_plumbing.cpp`, `system_tray.cpp`). `native/crates/app/Cargo.toml`
   feature `qt` enables only `gremlin_ui/qt_base`, so the Rust program does not get them. The Device Bindings,
   Keyboard, Logical Device and OSC pages, Export / Import Device, the Sensitivity window, the Record Inputs
   listener, the tray and the window plumbing therefore have no Qt model in the Rust program until each gate moves to
   `qt_base` and its Python adapter (TMP-16 to 20, 25, 26, 13, 21) is replaced by a Rust backend. TMP-27 says "After J3 the
   models are `qt_base` only"; that is a rewrite, not a deletion. Related tracker rows already say so (TMP-80 "the
   screens' backends", TMP-81 "window plumbing's Qt half"), but the list of eight models is the J3 work list to read.
2. **FLAG TMP-23 `python_exception`** (`native/crates/ui/src/facade.rs`): still called by three screen backends the Rust
   program keeps: `backends/option.rs` (line 236), `backends/options_window.rs` (167), `backends/scripts.rs` (148, builds a
   `PyError`). They use the returned Python class name as the error's prefix text. Deleting the function needs those
   three call sites rewritten to the Rust error's own text, and the goldens that pin the prefix text (unverified which).
3. **FLAG TMP-25 and TMP-92** (`input_listener_model.rs` `FACTORY`; `search_health.rs` `NoListen`): the Record Inputs
   model is a Python relay today; the Rust program's Search "Listen" answers false with a TODO error (TMP-92).
   Deleting TMP-25 without a Rust listener owner removes the only listener model.
4. **FLAG TMP-26, TMP-39** (J2 rows still open): `PyLayoutProfile` in `hardware_layout_model.rs` and `osc_layout_model.rs`;
   the `dead_code` allows on the device list readers in `app/src/runtime/devices.rs`. The first needs the Rust layout owner,
   the second goes when the Device Information and vJoy screens read them. Both are tracker rows for J2 that have not closed.
5. **FLAG, golden generators import the hybrid.** 30 files in `test/golden_files/make_*_expected.py` (and `make_*_backend.py`)
   import `gremlin.ui.rust_install` (for example `make_calibration_expected.py` line 36 uses
   `rust_install._CalibrationBackend()`), because the frozen Python is the reference. D-RUST-J-PY-SOURCES keeps a copy of the
   Python sources under `reference/python/` (does not exist yet) so generators keep working: that copy must then include
   `rust_install.py`, `rust_ui.py` and the other TMP-1 to 7 files, or the generators must be re-pointed at the frozen
   `testdata/frozen_*.py` copies (TMP-31). This contradicts "delete the hybrid" for those files; ask the user which
   (see "Questions").
6. **FLAG, shared test infrastructure imports the hybrid:** `test/conftest.py`, `test/unit/conftest.py`,
   `test/inert_drivers.py`, `test/journeys/_harness.py`, `test/fake_tray.py` (TMP-29), `test/unit/frozen_backend.py`
   (TMP-31, a kept reference). 129 test files outside TMP-29/30 import `rust_ui`, `rust_install` or `gremlin_ui`
   (95 in `test/unit/` including `test/unit/conftest.py`, 30 generators, 1 journey harness, `test/conftest.py`, `test/inert_drivers.py`, `test/fake_tray.py`); they are Python tests of the hybrid program. Whether each is
   deleted, re-pointed to the control API window tools (D-RUST-J-WINDOW-TESTS) or kept for the reference is the J3
   test triage, not decided here. The list is regenerated with the search shown at the end of this file.
7. **FLAG, the parity corpus needs the Python program.** `ci.yml` runs `tools/parity_corpus.py` (Python program against
   `gremlin_app.exe --test-api`) in the `check` job after `poetry sync` and a PySide6 import check. Deleting PySide6, Poetry's
   environment or the Python sources before that gate passes leaves nothing to compare; after the gate it needs the
   frozen reference or goes (gate item 1 in `rust-port-stage-j.md` section 5).
8. **FLAG, `py_value.rs` and `core::pyjson` / `py_repr`** are not on the tracker. `native/crates/ui/src/py_value.rs`
   (175 lines, "Python's numbers as the OSC pages hold them in JSON values") is used by `backends/osc_info.rs`,
   `osc_server`, `osc_feedback`, `binding_edits.rs`, `osc_layout`, `window_placement.rs` and others: it holds Python
   integer semantics for saved OSC values (wide ints, `inf`, `nan`) that the files themselves contain. It is permanent
   program code despite its name; do not delete it with the hybrid. Same for `action_editor_host::PyError` (named for
   Python's exception, used by `action_editor_backend/fields.rs` and others): permanent, a name only.
9. **FLAG, `qml/` files for Python-registered types.** TMP-40 says the 41 QML files that import `Gremlin.Device` need no
   marker in the Rust program (`program_types::install` registers the module). Not checked here: whether any QML file
   imports a Python-only module that has no Rust registration (the J3 assembly plan, section 2, listed 20 types and
   MAIN-HOSTS / QML-PROFILE have covered them; `rust-port-j3-assembly.md` is the live list).

## A. Python hybrid layer (goes with the PySide6 shell and the Python sources)

All J3 (the switch), status `open`. The sources go from the program (D-RUST-J-PY-SOURCES) and a frozen copy goes under
`reference/python/` (not yet made; see flag 5).

| Ref | Files | Notes |
|---|---|---|
| TMP-1 | `gremlin/ui/rust_install.py` (12316 lines) | Every `_*Backend`, relay, forwarder, `install_*`, `plain_events`. Tests use `plain_events` (TMP-30). FLAG 5, 6. |
| TMP-2 | `gremlin/rust_ui.py` (91) | Loader of the Rust module into PySide6's process. |
| TMP-3 | `gremlin/gremlin_ui.pyi` (1366) | Stub of the extension module. |
| TMP-4 | `gremlin/ui/rust_action_editors.py` (780) | `RustEditor`, `Backend.call`. |
| TMP-5 | `gremlin/signal.py` (151): `_hub_send`, `_forwarder`, `attach_hub`, `close_hub` | The file itself is a Python source; the hub (`core/src/notices.rs`) stays. |
| TMP-6 | markers in `gremlin/ui/device_map_options.py`, `hardware_profile.py`, `log_option.py`, `ui_scale_option.py`, `device_names.py`, `backend.py`, `device_photo.py`, `update_model.py`, `gremlin/updater.py`, `action_plugins/macro/model.py`, `action_plugins/response_curve/model.py` | One-line markers; the files go with the Python sources. |
| TMP-7 | `joystick_gremlin.py` (1574) | The whole PySide6 shell; also `input_tester.py` (84, per stage J) and `gremlin_device_helper.py` (the Helper is Rust now; not on the tracker, check). |
| TMP-34 | `gremlin/activity_log.py`, `gremlin/config.py`, `gremlin/log_file.py` | Python facades. |
| TMP-36 | `gremlin/modules/store_bridge.py`, `gremlin/logical_device_file.py`, `gremlin/osc_device_file.py`, `gremlin/modules/store.py` | Python facades. |
| TMP-40 | `gremlin/ui/device.py` (47): `DeviceModuleMarker` | |
| TMP-41 | `gremlin/ui/backend.py` (871) | |
| TMP-42 | `gremlin/ui/backend_host.py` (350) | |
| TMP-43 | `gremlin/ui/ui_state.py` (140) | |
| TMP-44 | `gremlin/ui/input_identifier.py` (185) | |
| TMP-45 | `gremlin/ui/device_models.py` (241) | |
| TMP-46 | `gremlin/ui/rust_objects.py` (92) | |
| TMP-49 | `gremlin/history.py`, `gremlin/history_modules.py`, `gremlin/history_profile.py`, `gremlin/deferred_write.py` (marker at `hold` only) | Python facades over History's owner. `gremlin/history_restore.py` exists and is not on the tracker (check). |
| TMP-51 | `gremlin/device_aliases.py`, `gremlin/device_forget.py`, `gremlin/pairing.py` | Python facades. |

Python files that use these and are not named by the tracker (the DOC / PY-SOURCES pass lists them): `gremlin/control_api.py`,
`gremlin/test_api.py`, `gremlin/ui/debug_mode.py`, `gremlin/ui/highlight_option.py`, `gremlin/ui/keyboard_layout.py` and about
35 more under `gremlin/` and `action_plugins/` (40 files under `gremlin/` and 2 under `action_plugins/` import `rust_ui`,
`rust_install` or `gremlin_ui`; PySide6 is imported by 73 files in `gremlin/`, 28 in `action_plugins/`, 7 in `tools/`).

## B. Rust code in the `ui` crate that exists for Python

All `native/crates/ui/src/`, J3 unless the row says J2. Whole file unless noted.

| Ref | Files | Notes |
|---|---|---|
| TMP-8 | `python.rs` (5787 lines; the row says 5690) | PyO3 module init, QML registration, `with_gil`, the `set_*_backend` adapters. |
| TMP-9 | `action_editor_python.rs` (246) | |
| TMP-10 | `health_python.rs` (289) | |
| TMP-11 | `module_python.rs` (414) | |
| TMP-12 | `search_python.rs` (380) | |
| TMP-13 | `sensitivity_python.rs` (89) | FLAG 1 (Sensitivity window's Qt model is `pyext`). |
| TMP-14 | `tools_python.rs` (122) | |
| TMP-15 | `window_placement_python.rs` (78) | |
| TMP-16 | `window_plumbing_python.rs` (1155), `system_tray_python.rs` (1095) | FLAG 1: the Qt halves (`window_plumbing.cpp`, `system_tray.cpp`, `leave_text.cpp`) stay and move to `qt_base`. |
| TMP-17 | `binding_pages/hardware_python.rs` (224) | FLAG 1. |
| TMP-18 | `binding_pages/keyboard_python.rs` (245) | FLAG 1. |
| TMP-19 | `binding_pages/logical_python.rs` (475) | FLAG 1. |
| TMP-20 | `binding_pages/osc_python.rs` (363) | FLAG 1. |
| TMP-21 | `hardware_store.rs` (298) | Replaced by the Rust store owner (J1 E / J2 Device Map). |
| TMP-22 | `py_log.rs` (168) | The Qt-free mapping above it stays "until J3 with it". |
| TMP-23 | `facade.rs` (90): `python_exception` | **FLAG 2.** |
| TMP-24 | `facade/notices.rs` (258) | |
| TMP-25 | `input_listener_model.rs`: `FACTORY`, `set_factory`, `relay` | J2 screen 25. **FLAG 3.** The rules in `input_listener.rs` stay. |
| TMP-26 | `hardware_layout_model.rs`, `osc_layout_model.rs`: `PyLayoutProfile` via `with_gil` | J2 layout screens. **FLAG 4.** |
| TMP-27 | `Cargo.toml` (`pyext`, `qt = [qt_base, pyext]`, crate-type `cdylib`), `lib.rs`, `binding_pages.rs`, `build.rs` (`PYEXT_FILES`, `PYEXT_CPP`), `device_model.rs` (`identifier_address`), `input_identifier_model.rs` (`delete_object_later`), `ui_state_model.rs` (`call`); also gates in `facade.rs`, `py_log.rs`, `backends/map_store.rs`, `backends/device_map_pairing.rs`, `binding_pages/qt_base.rs` | **FLAG 1.** Gates go, code stays. `core/src/owners.rs` mentions `pyext` in a comment only. |
| TMP-33 | `facade/activity_log.rs` (74), `facade/config.rs` (537), `facade/log_file.rs` (60) | |
| TMP-35 | `facade/logical_store.rs` (112), `facade/osc_files.rs` (457), `facade/py_bridge.rs` (280) | Includes `UiOscFiles` (W2A). |
| TMP-48 | `facade/history.rs` (835) | |
| TMP-50 | `facade/device_aliases.rs` (342), `facade/device_forget.rs` (139), `facade/pairing.rs` (291), `facade/hooks.rs` (134) | `gremlin_ui_next_turn` in `main_thread_qt.{cpp,h,rs}` stays. |
| TMP-61 | `diagnostics_model.rs` (`set_worker_starter`, `WorkerStarter`, `start_worker`'s `Some` branch), caller in `python.rs` | `start_worker` becomes the plain thread start. |
| (not marked) | `Cargo.toml`: `pyo3 = { optional }` and the `pyext` feature | `pyo3` stays in the workspace for `gremlin_scripting` only. |

## C. Hybrid tests and test helpers

| Ref | Files | Notes |
|---|---|---|
| TMP-29 | `test/rust_*.py` (30 files: `rust_auto_mapping`, `rust_axis_pair`, `rust_calibration`, `rust_condition`, `rust_device_library`, `rust_device_map`, `rust_device_pack`, `rust_drivers`, `rust_hardware_layout`, `rust_health`, `rust_hidhide`, `rust_history`, `rust_keyboard_layout`, `rust_layout`, `rust_listener`, `rust_live_log`, `rust_macro`, `rust_models`, `rust_modules`, `rust_osc`, `rust_osc_layout`, `rust_response_curve`, `rust_screen_saver`, `rust_scripts`, `rust_search`, `rust_sensitivity`, `rust_update`, `rust_viewer`, `rust_window_placement`, `rust_xbox`), `test/fake_tray.py` | Re-point to window tools first where a test covers behaviour. |
| TMP-30 | `test/unit/test_*rust*.py` (32 files: `test_auto_mapping_tool_lists_rust`, `test_condition_editor_rust_parity`, `test_control_layout_model_rust`, `test_device_axis_series_rust`, `test_device_library_rust_parity`, `test_group_b_editors_rust_parity`, `test_input_listener_rust`, `test_input_viewer_rust`, `test_live_log_rust_races`, `test_logical_layout_model_rust`, `test_macro_rust_parity`, `test_module_models_rust`, `test_osc_feedback_rust_parity`, `test_osc_info_rust_backend`, `test_osc_monitor_rust_parity`, `test_reference_editor_rust_parity`, `test_response_curve_rust_parity`, `test_response_curve_rust_sync`, `test_rust_backend_gil`, `test_rust_device_map_options`, `test_rust_device_photo_maker`, `test_rust_hardware_profile`, `test_rust_history_model`, `test_rust_mapped_models`, `test_rust_page_backends_default`, `test_rust_space_key`, `test_rust_ui_log`, `test_simple_editor_rust_parity`, `test_ssm_rust_differences`, `test_ui_rust_bridge`), `test/unit/test_install_connects_once.py` | `test_rust_backend_gil.py` is the RUST-UI-GIL regression and ends with the PySide shell. |
| TMP-47 | `test/unit/backend_fakes.py` (204) | |
| TMP-54 | `test/unit/test_option_models.py`, `test/unit/option_models_smoke.py` | Goes when the UI scale slider is listed by `window.read`. |
| TMP-55 | `test/journeys/test_j11_random_list_pages.py` | After window-tool tests cover Save / reopen. |
| TMP-57 | `test/unit/test_one_help_window.py`, `one_help_window_smoke.py`, `test_diagnostics_ui.py`, `handson_D11_diagnostics_smoke.py` | |
| TMP-58 | `test/unit/test_b2_e2e.py`, `b2_e2e_smoke.py`, `test_b2_win.py`, `b2_win_smoke.py`, `test_device_pack_window.py`, `device_pack_window_smoke.py`, `test_handson_G3_pack_window.py`, `handson_G3_pack_smoke.py` | The tracker says "Number to be renumbered by the lead at merge". |
| TMP-60 | `test/unit/test_card_cant_send.py`, `test_device_folders_setup_ui.py`, `test_device_image_e2e.py`, `test_device_image_setup.py`, `test_b2_card.py`, `device_image_e2e_smoke.py` (cases, not whole files, for some) | |
| (not marked) | the 129 other test files that import `rust_ui` / `rust_install` / `gremlin_ui` | **FLAG 5, 6.** |
| (not marked) | `test/unit/test_spec_hidden_imports.py`, `test/unit/test_spec_excludes_unused.py` | Retired with `joystick_gremlin.spec` (packaging plan section 5, risk "Stale .spec rules"). The QML half moved to `test_package_lists.py`. |
| (not marked) | `test/unit/test_installer_closes_program.py` and its siblings: rewritten for the new layout, not deleted | |

Kept, not deleted (status `kept`): TMP-31 (`native/crates/ui/src/**/testdata/frozen_*.py`, `test/unit/frozen_backend.py`,
`test/unit/frozen_input_identifier.py`) and TMP-32 (`gen_*.py` and `golden.json` beside them) stay as test references
until the user says so (D-RUST-J-PY-SOURCES).

## D. Build, packaging, CI (not on the tracker except TMP-28)

| Item | Files | Notes |
|---|---|---|
| TMP-28 | `tools/build_ui.py` (80) | Builds `gremlin_ui.pyd` next to the Python sources. `tools/build_input_tester.py` (53) is the same kind (the tester's PyInstaller build): check. |
| PyInstaller recipe | `joystick_gremlin.spec` (474), `packaging/pyi_rth_native_dlls.py` | Plus `test_spec_*` guards (section C). |
| Packaging script | `tools/package_native.py`: `UI_EXTENSION`, `QT_TARGETS` of `gremlin_ui.dll`, `QT_PACKAGES` of `gremlin_ui`, `required_files.txt` line `dll gremlin_ui.pyd`, `drop_pyd` case in `test_package_manifest.py` | Edited, not deleted. See `rust-port-packaging-check.md` item P1. |
| Dependencies | `pyproject.toml`: `PySide6`, `PyInstaller`, `pytest-qt`, `pywin32`, `miniaudio`, `python-osc`, `zeroconf`, `jsonschema`; `poetry.lock` | Which of these go depends on flag 5 to 7: PySide6 and PyInstaller go with the shell; the rest go only if the frozen reference and the Python tests that stay (goldens, parity) do not need them. Not decided here. |
| CI `check` job | `.github/workflows/ci.yml`: steps "Build the Rust UI module (gremlin/gremlin_ui.pyd)" (`poetry run python tools/build_ui.py`), `import pytest, PySide6` check, the Python test run, "Parity corpus" | After the switch the job shrinks (packaging plan section 4); flag 7. The `rust` job's `--features gremlin_ui/qt` lines (`clippy` and `test`) need the new feature name once `qt` no longer means `pyext`. |
| Release workflow | `.github/workflows/release-exe.yml`: Poetry steps, "Build the Rust UI module", "Build executable" (`pyinstaller`), the exe check (`dist\gremlin_platforms`), zip | Replaced by `package_native.py`; see the packaging check. |
| Installer | `installer/build_installer.ps1`, `installer/gremlin_platforms.iss` (`_internal` move-aside) | Rewritten, not deleted. |
| Root files | `resources.py` (generated), `resources.qrc` | Open question in packaging check item 8 / P5. |
| `gremlin_ctl/` | the Python gremlin-ctl package (4 files) | Replaced by the Rust `native/crates/ctl`; the Python one is spec section "gremlin-ctl.exe" source. It imports only `gremlin.pipe_wire`; not on the tracker: it goes with the Python sources or stays for the reference. |
| Tools using PySide6 | 7 files in `tools/` import PySide6 (for example `tools/qt_pause_test.py`, `tools/memory_probe.py`); `tools/memory_probe.py` also mentions the hybrid | Decide per file. |
| Docs | `claude/program-map/*.md` file lists, section 2/3/4/11, README counts | Map guard `test_program_map_covers_files.py` fails on a deleted file still listed; the J3 batch updates all pages. |

## E. Not deletions: stand-ins in the Rust `app` crate that the J3 wiring replaces

These are marked TMP rows whose code is the Rust program's own, not the hybrid. The J3 gate counts them as open, but the work
is "wire the real owner" (see `rust-port-j3-assembly.md`), not "delete a file".

| Ref | Where | What goes |
|---|---|---|
| TMP-37 | `app/src/runtime/mod.rs` | `dead_code` allows (code stays). |
| TMP-38 | `app/src/runtime/mod.rs`, `app/src/main.rs` | Test mode's own build (`TestInputs`, `Runtime::build_test_mode`) once `main` builds a full `AppContext`. |
| TMP-39 | `app/src/runtime/devices.rs`, `runtime/mod.rs` | `dead_code` allows, J2 Device Information. **FLAG 4.** |
| TMP-52 | `app/src/main.rs` | `allow(dead_code)` on `mod shell;`. |
| TMP-59 | `app/src/library_store.rs`, `library_store/pictures.rs` | `cfg_attr(not(test), allow(dead_code))`. |
| TMP-63 | `app/src/main.rs` | The same on `mod layout_world`. |
| TMP-80, 81 | `app/src/shell/program.rs`, `shell/window_calls.rs` | Loud TODO steps and the "not built" window calls (`window.open`, `.close`, `.press`, `.type`, `.screenshot`). |
| TMP-83 | `app/src/main_window.rs` | The main window's ports that answer loudly (`NoRun`, ...). |
| TMP-90, 92 | `app/src/search_health.rs` | The minimal open profile and `NoListen`. **FLAG 3.** |
| TMP-93 | `app/src/diag_source.rs` | `no_window_state`. |
| TMP-94, 95 | `app/src/tool_hosts/hidhide_tool.rs`, `tool_hosts/reset.rs` | `NoTesterLink`, `NoPhotos`, the tester's `expected.json` answers. |
| TMP-140 | `app/src/test_mode/screens.rs` | `Engine::logical_controls` reads the file. |
| TMP-310, 311, 312, 314 | `app/src/library_wiring.rs` | `ProgramWorld` / `ProgramWires` Logical Device and OSC halves, `set_alias`, `forget`, `split_ratio`, `move_folder`, `autosave`, the `library_owners` allow. |

Already removed (status `removed`; keep the rows): TMP-53, 56, 62, 64, 82, 91, 96, 97, 98, 313.

## Questions for the user (nothing here is decided)

1. Do the 30 golden generators and the shared test infrastructure keep working against a frozen copy of the hybrid
   (`rust_install.py` and friends under `reference/python/`), or are they re-pointed at the frozen `testdata/frozen_*.py`
   copies, or do the goldens become fixed files (stage J question 7 option b)? Flag 5, 6.
2. Which of the eight `pyext`-gated models (flag 1) are built as Rust backends before J3, and which is the J3 batch's own work?
3. Does `gremlin_ctl/` (Python), `gremlin_device_helper.py`, `input_tester.py` and `tools/build_input_tester.py` go with the
   hybrid or stay as references? (Not on the tracker.)
4. `pyproject.toml` dependencies: delete all Program-only Python packages, or keep what the reference and the Python tests
   still import? (flag 7).

## How the 129-file list was found (re-run before deleting)

Grep, in `test/`, for `rust_ui|rust_install|import gremlin_ui|gremlin\.gremlin_ui` in `*.py`, minus `test/rust_*.py`,
`test/unit/test_*rust*.py` and `test_install_connects_once.py`; the 40 files in `gremlin/` and 2 in `action_plugins/` by the
same search over those folders. The 30 generators are the matches under `test/golden_files/`.

## Frozen copy `reference/python/`: done (GATE-REF, 2026-12-13)

D-J3-GATE-2026-12-13 answer 1 (stage J question 7 option a). Flags 5 and 6 are answered: 263 plain copies (the originals stay
until the gate deletes them) are under `reference/python/`, keeping their package paths and listed in
`reference/python/FILES.txt`: `gremlin/` 191, `action_plugins/` 61 (every `.py`; the plugin manager discovers them by folder),
`vigem/` 6, `vjoy/` 3, `dill/` 1, `gremlin_device_helper.py`. It is the static import closure (Python `ast`, relative imports,
`importlib.import_module` literals and `"gremlin" / "x.py"` path reads) of the 117 `test/golden_files/make_*.py` generators
(34 import the hybrid), the generator helpers, `test/conftest.py`, `inert_drivers.py`, `fake_tray.py`, `fake_hardware.py`,
`journeys/_harness.py`, `test/unit/frozen_*.py` and the `gen_*.py` / `frozen_*.py` files under `native/` (TMP-31, 32).
It includes `gremlin/rust_ui.py`, `gremlin/ui/rust_install.py`, `rust_action_editors.py` and `rust_objects.py`.

How it is found: the generators already put the repo root on `sys.path`; run them with `PYTHONPATH=reference/python` (after the
gate that is the only place `gremlin` exists). pytest: `pyproject.toml` `pythonpath = [".", "reference/python"]` (the program's own
folder first, so nothing changes today). Not copied, and needed at the gate: `joystick_gremlin.py` and `resources.py` (the shell;
`test/conftest.py` and `journeys/_harness.py` import it, so they go or change with the shell), the DLLs (`dill.dll`,
`vJoyInterface.dll`, `ViGEmClient.dll`; the generators use fakes), and the built `gremlin_ui.pyd`: `gremlin/rust_ui.py` imports
`from gremlin import gremlin_ui`, so the generators need that file in `reference/python/gremlin/` (`tools/build_ui.py` writes it
to `gremlin/` today; it must write there after the gate). Nearly every generator needs PySide6 (98 copied files mention it,
24 generators import it directly), so answer 3 must keep PySide6 for the frozen copy.
