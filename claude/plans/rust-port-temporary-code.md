# Rust port: temporary code and its removal plan

Created 2026-12-12. Status: rule approved by the user (2026-12-12); inventory of main at 26d507ea.

## Purpose

The user, 2026-12-12: "any temporary code for testing or interfacing purposes needs to have a plan to remove the
code. I dont want dead code in the final product."

Any temporary code (a bridge, adapter, marker class, test shim, compatibility branch, hybrid-only path) is listed
here and marked where it lives, in the same commit that adds it. Code that a change makes unused is deleted in that
change, not left for later. Prefer designs that need no temporary code (build the Rust owner now, wire it when its
partner lands); never describe a temporary adapter as "no throwaway code". This is separate from the "One-time code"
section of `claude/todo.md` (OT-n: one-time data moves and readers of old layouts); the two schemes do not merge.

## Marker format

A comment where the code lives (Python `#`, Rust `//`, C++ `//`, QML `//`, TOML `#`):

    TEMP (TMP-n): removed at <stage or trigger>

- `<stage or trigger>` is one of: `J1 group X`, `J2 screen N`/`J2 <screen name>`, `J3 (the switch)`, a named merge,
  or `stays as a test reference until the user says so`.
- A file that J3 deletes wholesale has one marker comment at its top and one row here (not a marker on every line).
- A piece inside a file that survives its stage has a marker at the piece (the function, struct, call or gate).
- Test groups and frozen references (`test/rust_*.py`, `frozen_*.py`, goldens) have a row with a glob and no
  per-file comment (they are test-only and many files; a comment in each would only add merge conflicts).
- New entry: take the next free TMP number, add the row in the same commit, and put the marker at the code.
- When the code goes: delete it and its marker in one commit and set the row's status to `removed` (keep the row).

## The guard

`test/unit/test_temporary_code.py` (pure Python, no Qt):

1. every `TEMP (TMP-n)` comment under `gremlin/`, `native/crates/`, `qml/`, `test/`, `tools/`, `action_plugins/`,
   `joystick_gremlin.py` and `input_tester.py` is well formed and names a ref that has a row here;
2. every row's files exist (a glob must match at least one file); a `removed` row has no marker left in the code;
3. the J3 gate: when the gate is on, any row still `open` fails the test. The gate is on when the flag file
   `claude/plans/rust-port-j3-gate.flag` exists in the repository. The J3 batch creates it first (so it
   is the test that tells the batch what is left); until then the check is skipped. A row with status `kept`
   (test references that stay until the user says so) does not count as open.

## Table

Status: `open` (code still present), `removed`, `kept` (stays as a test reference until the user says so).
Removal stages are from `claude/plans/rust-port-stage-j.md` (J1 groups, J2 screen backends, J3 the switch;
decision D-RUST-J-PY-SOURCES: the Python sources leave the program at J3 and a frozen reference copy keeps the golden
generators working).

| Ref | What it is | Files | Removed at | Status | Notes |
|---|---|---|---|---|---|
| TMP-1 | The hybrid's install layer: every `_*Backend` class (the Python side of a Rust screen), the relays (`_ListenerRelay`, `_LibraryRelay`, `_OscCardRelay`, `_LogicalRelay`, `_LogicalHub`, `_SensRelay`, `_ModulesFeed`), the forwarders (`_NoticeForwarder`, `_KeyForwarder`), every `install_*` function and `plain_events` | `gremlin/ui/rust_install.py` | J3 (the switch) | open | Each screen's section leaves earlier when its J2 Rust backend lands; the file goes at J3. 12000 lines. Tests use `plain_events` (TMP-30). `_OscInfoBackend` left at J2-W2A. |
| TMP-2 | Loader of the Rust module into PySide6's process (`load`, `wrap`, `loaded`, DLL search path, Qt start-up guard call) | `gremlin/rust_ui.py` | J3 (the switch) | open | Python and Rust share one process only in the hybrid. |
| TMP-3 | Type stub of the `gremlin_ui` extension module | `gremlin/gremlin_ui.pyi` | J3 (the switch) | open | |
| TMP-4 | Python side of the action editor models on Rust: a record per handle, `Backend.call`, `RustEditor` | `gremlin/ui/rust_action_editors.py` | J3 (the switch) | open | The action data itself moves with the Python sources; the editors' Rust models stay. |
| TMP-5 | `gremlin.signal` bridge to the Rust notice hub: `_hub_send`, `_forwarder`, `attach_hub`, `close_hub` | `gremlin/signal.py` | J3 (the switch) | open | J1 group B. The hub itself (`core/src/notices.rs`) is permanent. |
| TMP-6 | Python call sites of the hybrid: import-time `install_*` calls, `rust_ui.load()` calls, Python editor models over Rust ones | `gremlin/ui/device_map_options.py`, `gremlin/ui/hardware_profile.py`, `gremlin/ui/log_option.py`, `gremlin/ui/ui_scale_option.py`, `gremlin/ui/device_names.py`, `gremlin/ui/backend.py`, `gremlin/ui/device_photo.py`, `gremlin/ui/update_model.py`, `gremlin/updater.py`, `action_plugins/macro/model.py`, `action_plugins/response_curve/model.py` | J3 (the switch) | open | Each is a one-line marker at the call or import. |
| TMP-7 | `joystick_gremlin.py` hybrid blocks: module load, the `install_*` calls and `new_*_model` makers, window-trace install, control API window calls | `joystick_gremlin.py` | J3 (the switch) | open | The whole PySide6 shell goes at J3; three markers at the blocks. |
| TMP-8 | The PyO3 extension: module init, QML registration, the one `with_gil` (PySide GIL workaround, RUST-UI-GIL), every `set_<screen>_backend` adapter and the Python-backed trait implementations | `native/crates/ui/src/python.rs` | J3 (the switch) | open | 5690 lines. Each screen's adapter leaves at its J2 batch; the file at J3. |
| TMP-9 | Python adapter of the action editor models | `native/crates/ui/src/action_editor_python.rs` | J3 (the switch) | open | |
| TMP-10 | Python adapter of the Health window | `native/crates/ui/src/health_python.rs` | J3 (the switch) | open | J2 wave 1 (Health) removes its part. |
| TMP-11 | Python adapter of the Configure Module window | `native/crates/ui/src/module_python.rs` | J3 (the switch) | open | |
| TMP-12 | Python adapter of the Search window | `native/crates/ui/src/search_python.rs` | J3 (the switch) | open | J2 wave 1 (Search). |
| TMP-13 | Python adapter of the Sensitivity window | `native/crates/ui/src/sensitivity_python.rs` | J3 (the switch) | open | |
| TMP-14 | Python adapter of the Tools (Auto Mapping Tool dialog) | `native/crates/ui/src/tools_python.rs` | J3 (the switch) | open | |
| TMP-15 | Python adapter of WindowPlacement | `native/crates/ui/src/window_placement_python.rs` | J3 (the switch) | open | |
| TMP-16 | Python entry points of the window plumbing (title bars, tray hand-over, C++ bridge) | `native/crates/ui/src/window_plumbing_python.rs`, `native/crates/ui/src/system_tray_python.rs` | J3 (the switch) | open | `system_tray_python.rs` (the system tray, merged as 5r) is marked TMP-16. |
| TMP-17 | Python side of the Device Bindings page | `native/crates/ui/src/binding_pages/hardware_python.rs` | J3 (the switch) | open | |
| TMP-18 | Python backend of the Keyboard page | `native/crates/ui/src/binding_pages/keyboard_python.rs` | J3 (the switch) | open | |
| TMP-19 | Python backend of the Logical Device page | `native/crates/ui/src/binding_pages/logical_python.rs` | J3 (the switch) | open | |
| TMP-20 | Python side of the OSC page | `native/crates/ui/src/binding_pages/osc_python.rs` | J3 (the switch) | open | |
| TMP-21 | `MapStore` over Python's module store (`PyMapStore` and the Python hardware-profile calls) | `native/crates/ui/src/hardware_store.rs` | J3 (the switch) | open | Replaced by the Rust store owner (J1 group E / J2 Device Map). |
| TMP-22 | `PyLogger`: the Rust `log::Log` that forwards into Python's logging (the Qt-free mapping above it stays until J3 with it) | `native/crates/ui/src/py_log.rs` | J3 (the switch) | open | |
| TMP-23 | `python_exception`: the Rust-error to Python-exception name mapping for facades | `native/crates/ui/src/facade.rs` | J3 (the switch) | open | The module doc and its tests go with it. |
| TMP-24 | The Python-to-Rust notice bridge (hub forwarder, echo drop) | `native/crates/ui/src/facade/notices.rs` | J3 (the switch) | open | J1 group B. |
| TMP-25 | Python relay factory of the Record Inputs model: `FACTORY`, `set_factory`, `relay` | `native/crates/ui/src/input_listener_model.rs` | J2 screen 25 (Record Inputs backend) | open | The rules in `input_listener.rs` stay. |
| TMP-26 | Python layout-profile adapter held by the Device Bindings and OSC page models (`PyLayoutProfile` via `with_gil`) | `native/crates/ui/src/hardware_layout_model.rs`, `native/crates/ui/src/osc_layout_model.rs` | J2 Hardware layout and OSC layout screens | open | Marker at each `with_gil` construction. |
| TMP-27 | The `pyext` feature: Cargo feature, every `#[cfg(feature = "pyext")]` gate in `lib.rs` and `binding_pages.rs`, the `PYEXT_FILES` and `PYEXT_CPP` lists in `build.rs`; the three functions only the Python entry points call (`device_model::identifier_address`, `input_identifier_model::delete_object_later`, `ui_state_model::call`, MAIN-HOSTS) | `native/crates/ui/Cargo.toml`, `native/crates/ui/src/lib.rs`, `native/crates/ui/src/binding_pages.rs`, `native/crates/ui/build.rs`, `native/crates/ui/src/device_model.rs`, `native/crates/ui/src/input_identifier_model.rs`, `native/crates/ui/src/ui_state_model.rs` | J3 (the switch) | open | After J3 the models are `qt_base` only; the gates and the `qt = [qt_base, pyext]` feature go. |
| TMP-28 | Builds `gremlin_ui.pyd` and puts it next to the Python sources | `tools/build_ui.py` | J3 (the switch) | open | Packaging then follows `rust-port-packaging.md`. |
| TMP-29 | Hybrid test helpers: one module per Rust screen or editor that loads the extension, installs a Python backend and drives the QML models | `test/rust_*.py`, `test/fake_tray.py` | J3 (the switch) | open | Re-pointed to the control API window tools first where a test covers behaviour (D-RUST-J-WINDOW-TESTS); retired where it tests Python internals. |
| TMP-30 | Hybrid tests: Python-versus-Rust parity and bridge tests, the GIL regression, the install-twice guard | `test/unit/test_*rust*.py`, `test/unit/test_install_connects_once.py` | J3 (the switch) | open | `test_rust_backend_gil.py` is the RUST-UI-GIL regression; it ends with the PySide shell. Same re-point rule as TMP-29. |
| TMP-31 | Frozen copies of Python modules, the references the screens' golden tests were made from | `native/crates/ui/src/**/testdata/frozen_*.py`, `test/unit/frozen_backend.py`, `test/unit/frozen_input_identifier.py` | stays as a test reference until the user says so | kept | D-RUST-J-PY-SOURCES: not program code, not shipped. |
| TMP-32 | Golden generators and goldens that run the frozen Python | `native/crates/ui/src/**/testdata/gen_*.py`, `native/crates/ui/src/**/testdata/golden.json` | stays as a test reference until the user says so | kept | Same rule as TMP-31. |

| TMP-33 | Rust facades of the J1-F owners: settings, `logs.txt`, the log files | `native/crates/ui/src/facade/activity_log.rs`, `native/crates/ui/src/facade/config.rs`, `native/crates/ui/src/facade/log_file.rs` | J3 (the switch) | open | J1 group F. The owners (`core/src/config.rs`, `activity_log.rs`, `log_file.rs`) are permanent. Merged as 5s. |
| TMP-34 | Python facades over those owners (the Python side of settings, the activity log and the log handlers) | `gremlin/activity_log.py`, `gremlin/config.py`, `gremlin/log_file.py` | J3 (the switch) | open | J1 group F; goes with the Python sources. |

| TMP-35 | Rust facades of the J1-E store owners (OSC files, Logical Device file) and what they share (Python store hooks, `PySignals`) | `native/crates/ui/src/facade/logical_store.rs`, `native/crates/ui/src/facade/osc_files.rs`, `native/crates/ui/src/facade/py_bridge.rs` | J3 (the switch) | open | J1 group E. The owners (`core/src/logical_store.rs`, `osc_files.rs`, `module_store.rs`) are permanent. The facades keep `PySignals` (Python's `signal` as the notice hub): swapping it for the J1-B hub is not a straight swap, because the hub reaches Python only after `attach_hub()` and the facade tests run without it. J2-W2A adds `UiOscFiles` in `facade/osc_files.rs` (marked in the code): the Add window's Rust backend reads OSC's file through the facade's owner and takes a hook's Python exception out of the facade's slot; goes with the file. |
| TMP-36 | Python facades over the store owners | `gremlin/modules/store_bridge.py`, `gremlin/logical_device_file.py`, `gremlin/osc_device_file.py`, `gremlin/modules/store.py` | J3 (the switch) | open | J1 group E; goes with the Python sources. |
| TMP-37 | `dead_code` allows on the runtime's normal entry and readers that only the switch calls: `Runtime::build(&AppContext)`, `Options::no_hooks`, `Runtime::device_error` and its field | `native/crates/app/src/runtime/mod.rs` | J3 (the switch) | open | J1 group C (J1-C1). The code is permanent; only the allows go, when `main` builds the full `AppContext` and the shell reads the failed scan (`MainFailure.qml`). |
| TMP-38 | Test mode's build from what `main` holds today (`TestInputs`, `Runtime::build_test_mode`): no `AppContext` yet | `native/crates/app/src/runtime/mod.rs`, `native/crates/app/src/main.rs` | J3 (the switch) | open | J1 group C (J1-C1). Missing for a full `AppContext`: a `LogicalStoreOwner` (moves with J2 wave 3) and the app's History host, `StoreEnv`, `ModuleHistoryEnv`, `OscFilesHooks` and `LogicalFileHooks` implementations. Then `main` calls `Runtime::build` and this goes. J3-ASM: with feature `qt` the shell (`shell/program.rs`) builds test mode through it too; the headless loop in `main` (and `Runtime::after_window`, `MainJobs::wait`) is built only without `qt`. |
| TMP-39 | `dead_code` allows on the device list's readers for the screens: `vjoy_devices`, `information_devices`, `vjoy_problems`, `NOTE_LEFT_OUT`, `NOTE_OWN_PAD`, `Runtime::devices` | `native/crates/app/src/runtime/devices.rs`, `native/crates/app/src/runtime/mod.rs` | J2 Device Information | open | J1 group C (J1-C1). The readers are permanent (Python `device_initialization`'s); the allows go when the Device Information and vJoy screens' Rust backends read them. |
| TMP-40 | `DeviceModuleMarker`: keeps the QML module `Gremlin.Device` registered | `gremlin/ui/device.py` | J3 (the switch) | open | Remove sooner when the 41 QML files stop importing `Gremlin.Device`. The Rust program needs no marker: it registers `Gremlin.Device` (and `Gremlin.UI`, `Gremlin.Config`) as modules (`program_types::install`, MAIN-HOSTS), so the Python class just goes at J3. |
| TMP-41 | The Python face of the Rust `Backend` (`_Relay`, `_SignalProxy`, state shims) | `gremlin/ui/backend.py` | J3 (the switch) | open | H25 part b. |
| TMP-42 | `BackendHost`: what the Rust Backend calls out to in Python | `gremlin/ui/backend_host.py` | J3 | open | H25 part b. |
| TMP-43 | The Python face of the Rust `UIState` | `gremlin/ui/ui_state.py` | J3 | open | H25 part b. |
| TMP-44 | The Python face of the Rust `InputIdentifier` | `gremlin/ui/input_identifier.py` | J3 | open | H25 part b. |
| TMP-45 | Python facts and signal forwarding behind the Rust device models | `gremlin/ui/device_models.py` | J3 | open | H25 part b. |
| TMP-46 | `wrap` / `adopt` of Rust objects made from Python | `gremlin/ui/rust_objects.py` | J3 | open | H25 part b. |
| TMP-47 | Test shim: the real Backend with stand-ins | `test/unit/backend_fakes.py` | J3 | open | H25 part b. |
| TMP-48 | Rust facade of History's owner (`History::shared`): the per-call folder, time, `made_by`, quit flag and clean-up limits from Python, the empty window/Restore host, the queued module-file and profile jobs | `native/crates/ui/src/facade/history.rs` | J3 (the switch) | open | J1-F2. The owner (`core/src/history.rs`, `history/files.rs`, `history_modules.rs`, `history_profile.rs`) and `os_win/src/file_identity.rs` are permanent. |
| TMP-49 | Python facades over History's owner, and `deferred_write.hold` (the History writer's activity lines wait for the log's write as `trace()` off the main thread did) | `gremlin/history.py`, `gremlin/history_modules.py`, `gremlin/history_profile.py`, `gremlin/deferred_write.py` | J3 (the switch) | open | J1-F2; goes with the Python sources. `deferred_write.py` carries the marker at `hold` only. |
| TMP-50 | Rust facades of the J1-D1 owners (device names, forgetting a device, pairing) and what they share (the Python hooks, the Qt event loop for the burst notice) | `native/crates/ui/src/facade/device_aliases.rs`, `native/crates/ui/src/facade/device_forget.rs`, `native/crates/ui/src/facade/pairing.rs`, `native/crates/ui/src/facade/hooks.rs` | J3 (the switch) | open | J1 group D part 1. The owners (`core/src/device_aliases.rs`, `device_forget.rs`, `pairing.rs`, `burst.rs`) are permanent; so is `gremlin_ui_next_turn` in `main_thread_qt.{cpp,h,rs}` (the zero-length timer behind `Turns::next_turn`). The facades reach Python's settings, device list, module store, output claims and the open profile through hooks until those owners move (J1 D2, E, G; J3). |
| TMP-51 | Python facades over the J1-D1 owners | `gremlin/device_aliases.py`, `gremlin/device_forget.py`, `gremlin/pairing.py` | J3 (the switch) | open | J1 group D part 1; goes with the Python sources. `device_aliases` keeps the test seams `_app_instance`, `_snapshot`, `_restore`, `_drop_cache`, `_announce_stored`; `pairing` keeps `_app_instance`. |
| TMP-52 | The `allow(dead_code)` on `mod shell;`: the shell (`app::shell`) is built and tested but `main`'s normal mode is off until J3, so nothing outside its tests calls it | `native/crates/app/src/main.rs` | J3 (the switch) | open | J1-A. Only the attribute is temporary; the shell itself is permanent. J3 calls `shell::startup::run` over a `Program` and deletes the attribute. |
| TMP-53 | The `allow(dead_code)` on `AppModuleHistoryEnv` (struct, impl) and its two helpers `doc_direction` and `makes_device_photo`: the module History's view of the store is built and tested but nothing builds it until the real History owner is wired | `native/crates/app/src/store_env.rs` | J3 (the switch) | open | J1 module store finish (fu21-msfinish). Only the attributes go; the code stays. |
| TMP-54 | Python test of the option models' internals that the window tests cannot reach (UI scale range and clamping, the hub signal, a second model following, the loggers' level, History's Restore reaching the models, the models' class names) | `test/unit/test_option_models.py`, `test/unit/option_models_smoke.py` | J3 (the switch) | open | Family H (FAM-H). Goes when the UI scale slider is listed by `window.read` (it has no objectName) and the rest are Rust model tests. The moved cases are in `test/parity_ui/test_options_window.py`. |
| TMP-55 | Journey j11's Python walk, kept for what the Rust walks cannot reach: Save and reopen, Discard and reopen, the title's "*", Qt / QML warnings, through the real window | `test/journeys/test_j11_random_list_pages.py` | window-level tests (the control API's window tools, D-RUST-J-WINDOW-TESTS) cover Save/reopen, Discard/reopen and the title star | open | J11 (2026-12-12). The page models' own random steps moved to Rust (`binding_pages/random_walk.rs`, permanent). |
| TMP-56 | The `allow(dead_code)` on `StoreWorld` and on the Library host's `build`, copy, restore and swap entry points: their module-store ports are built and tested but no implementation of them exists until the store's folder rules are wired (RUST-LIBRARY-PROFILE-OPS) | `native/crates/app/src/library_host.rs` | J3 (the switch) | removed | J1-D2. Removed by LIB-VIEW (fu21-libview): `AppLibraryOwners` (`library_owners.rs`) uses `StoreWorld` and the copy, restore and swap entry points, so the attributes are gone. |
| TMP-57 | Old PySide6 window tests kept for two cases the control API's window tools can't make yet: the shortcut hints beside the Help menu items and a link click in a topic's rich text, the Save dialog's start folder and the guide and glossary text | `test/unit/test_one_help_window.py`, `test/unit/one_help_window_smoke.py`, `test/unit/test_diagnostics_ui.py`, `test/unit/handson_D11_diagnostics_smoke.py` | J3 (the switch) | open | FAM-2, family L. Each file shrinks to those cases; goes when the tools exist or the cases are dropped with the Python UI. |
| TMP-58 | Python tests of Export / Import Device cases the window tools cannot reach yet (file dialog filters, default name and last folder; a failed module write; the missing-driver message; Logical Device inputs created; the write-failure message colour; the hold of the background export and the photo's decoded size; two identical sticks) | `test/unit/test_b2_e2e.py`, `test/unit/b2_e2e_smoke.py`, `test/unit/test_b2_win.py`, `test/unit/b2_win_smoke.py`, `test/unit/test_device_pack_window.py`, `test/unit/device_pack_window_smoke.py`, `test/unit/test_handson_G3_pack_window.py`, `test/unit/handson_G3_pack_smoke.py` | J3 (the switch) | open | Family D (FAM-3). Number to be renumbered by the lead at merge. Goes when the tools named in the window-tests doc, family D, exist. The moved cases are in `test/parity_ui/test_device_pack_window.py`. |
| TMP-59 | The `#![cfg_attr(not(test), allow(dead_code))]` at the top of `library_store.rs` and `library_store/pictures.rs`: the Library's store ports (`LibraryStore`: PackStore, PackWorld, StickPort, SwapStore, GmapEnv, LibraryEnv) are built and tested but nothing builds them until `AppContext` exists | `native/crates/app/src/library_store.rs` | J3 (the switch) | open | LIB-STORE (fu21-libstore). Only the attribute goes; the code stays. |
| TMP-60 | Old PySide6 tests of family C's first half kept for what the window tools can't reach: the card model, the card's outline colour, the Device Mapping Editor's Save keeping the image, the Logical Device card's own picture, the device folder functions, source scans | `test/unit/test_card_cant_send.py`, `test/unit/test_device_folders_setup_ui.py`, `test/unit/test_device_image_e2e.py` (2), `test/unit/test_device_image_setup.py` (model cases), `test/unit/test_b2_card.py` (1), `test/unit/device_image_e2e_smoke.py` | J3 (the switch) | open | FAM-4, family C. Each goes when the tools exist or the case is dropped with the Python UI. |
| TMP-61 | The worker starter hook of Save Diagnostics (`diagnostics_model::set_worker_starter`, `WorkerStarter`, `start_worker`'s `Some` branch) and its one caller in `python.rs` (`set_live_log_backends`): the hybrid lists the worker in Python's `gremlin.threads` through `python::start_tracked`; the Rust program starts it on `gremlin_core::threads` | `native/crates/ui/src/diagnostics_model.rs`, `native/crates/ui/src/python.rs` | J3 (the switch) | open | Added by J2-W5 so the model can move to `qt_base`; at J3 the hook and its caller go and `start_worker` is the plain thread start. |
| TMP-62 | The `#![cfg_attr(not(test), allow(dead_code))]` at the top of `pack_owners.rs`: `AppPackOwners` (Export / Import Device's owners over the store, the profile owner and the disk) is built and tested but nothing builds it until `AppContext` exists | `native/crates/app/src/pack_owners.rs` | J3 (the switch) | open | J2-W8. Only the attribute goes; the code stays. |
| TMP-63 | The `#[cfg_attr(not(test), allow(dead_code))]` on `mod layout_world` in `main.rs`: the layout pages' world (`AppLayoutWorld`, `LayoutWorld` over `ProfileHost`) is built and tested but nothing builds it until `AppContext` exists | `native/crates/app/src/main.rs` | J3 (the switch) | open | PG-P (fu21-pgP). Only the attribute goes; the code stays. Number to be renumbered by the lead at merge. |
| TMP-64 | The `#![cfg_attr(not(test), allow(dead_code))]` at the top of `library_owners.rs`: `AppLibraryOwners` (the Device Library window's owners over the Library's owner, the module store, History and the open profile) is built and tested but nothing builds it until `AppContext` exists | `native/crates/app/src/library_owners.rs` | J3 (the switch) | open | LIB-VIEW. Only the attribute goes; the code stays. Number to be renumbered by the lead at merge. |
| TMP-80 | J3 assembly hooks for what the Rust program does not have yet: the switch `GREMLIN_ASSEMBLY_KEEP_RUNNING=1` that keeps the program running when Main.qml cannot load (so the control API can be checked; without it the start fails as Python's does, 01 S15), and the loud TODO steps for the screens' backends, the Device Photo Maker, the tray and History at quit | `native/crates/app/src/shell/program.rs` | J3 (each piece when it lands; the switch when Main.qml loads) | open | J3-ASM. Blocker: Main.qml imports 20 Python QML types and the main window's pyext models (`claude/plans/rust-port-j3-assembly.md` section 2). Number to be renumbered by the lead at merge. |
| TMP-81 | The window calls the Rust program cannot do yet (`window.open`, `window.close`, `window.press`, `window.type`, `window.screenshot` answer "not built"; `window.read` always gives the details) | `native/crates/app/src/shell/window_calls.rs` | J3 (the window plumbing's Qt half and the main window's command list in Rust) | open | J3-ASM; gap RUST-WINDOW-TOOLS. |
| TMP-82 | Normal mode's runtime refuses to start ("not built yet"): the runtime over the real drivers is not written | `native/crates/app/src/shell/program.rs` | J3 (normal mode's runtime) | open | J3-ASM. The program is only started in test mode (fake drivers) until then. |
| TMP-83 | The main window's ports the Rust program cannot fill yet, answering loudly (`TODO (TMP-83)` once per piece on the system log, the default value): the Run, the modes and the input highlight's significance check (`NoRun`), History's record of a save (`NoHistory`), the identifier and device facts other than the device lists and the Logical Device's inputs (`NoFacts`), Health's count, the audio refresh, the Logical Device / OSC files' reload, the Device Bindings layouts' discard, the profile change's scripts step, vJoy-as-input in `input_devices`, unplugged device names, the cant-send check, the Input Tester's start (`AppTester::launch`), the `Gremlin.Profile` models' port (`profile_qml::install`), Home's status cards' `ModulesBackend`, the Auto Mapping Tool's mapper (`AppTools::run_mapper`), the edit lock's Run scope | `native/crates/app/src/main_window.rs` | J3 (each owner wired: the runtime's Run over `ProfileHost`, History's app host, Health, the stores, the device facts) | open | MAIN-HOSTS. Number to be renumbered by the lead at merge. |
## Summary

| Removed at | Open | Removed | Kept |
|---|---|---|---|
| J2 screen backends (TMP-25, 26, 39) | 3 | 0 | 0 |
| J3 (the switch) (TMP-1 to 24, 27 to 30, 33 to 38, 40 to 64, 80 to 83; TMP-56 removed) | 62 | 1 | 0 |
| stays as a test reference until the user says so (TMP-31, 32) | 0 | 0 | 2 |

Items on unmerged branches are added at their merge (the lead lists them in the merge note): see the final
section of the batch report that created this file; branch rows go here when the branch merges.

## Dead code deleted with this inventory

- `native/crates/ui/src/input_viewer.cpp`: `case 4` (the direct `logicalDeviceModified` notice) became unused
  when d3368926 removed that notice; deleted with its header and doc comments. Nothing else used it
  (`_reloadSoon` is still called by `case 0`).
