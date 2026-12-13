// SPDX-License-Identifier: GPL-3.0-only

//! cxx-qt backend objects for the QML UI. The Qt parts are behind the `qt` feature; without
//! it only the Qt-free logic builds (the start-up guard's comparison, the What's New version
//! choice, the release-notes renderer) and its tests need no Qt.
//!
//! Features (stage J0, claude/plans/rust-port-j0-contract.md section 5): `qt` is
//! `qt_base` (the Qt code) plus `pyext` (the Python extension and its adapters). Every Qt
//! model below is behind `pyext` today because it still holds a Python adapter; a J2 batch
//! moves a model to `qt_base` when its Rust backend replaces the adapter, and its
//! `build.rs` line from `PYEXT_FILES` to `QT_FILES` in the same commit.
//!
//! Building the Python module (dev flow, CI and the installer):
//! `python tools/build_ui.py` runs `cargo build --release -p gremlin_ui --features qt`
//! (`QMAKE` names the Qt to compile against, the same version as PySide6; `PYO3_PYTHON` is
//! the running Python) and copies `target/release/gremlin_ui.dll` to
//! `gremlin/gremlin_ui.pyd`. Python imports it as `gremlin.gremlin_ui` through
//! `gremlin/rust_ui.py` (`load()`), the app at start-up and the tests alike; PyInstaller
//! finds it as an extension module of the `gremlin` package. `gremlin/gremlin_ui.pyi` is
//! its typed interface. Feature tests (`cargo test -p gremlin_ui --features qt`) need the
//! Qt `bin` folder on `PATH`.
//!
//! Stage H runs these objects inside the PySide6 process: this crate is also the `gremlin_ui`
//! Python extension module (`python.rs`). Python adds PySide6's folder with
//! `os.add_dll_directory` before importing it, so it binds to PySide6's Qt DLLs, then calls
//! `check_qt` (the start-up guard) and `init_qml` before any QML engine loads.
//!
//! QML module naming plan:
//! - cxx-qt-build 0.10 builds one QML module per crate (`CxxQtBuilder` holds a single
//!   `qml_module`), so every Rust QML type registers under one URI, [`QML_URI`]
//!   (`Gremlin.Backend` 1.0), from this crate.
//! - Python's URIs (`Gremlin.UI`, `.Device`, `.Config`, `.Profile`, `.Script`, `.Tools`,
//!   `.Util`, `Gremlin.ActionPlugins`) stay Python's while both run. A Rust type never
//!   registers into a URI that Python also registers into (a static qmldir module and
//!   `qmlRegisterType` sharing one URI is untested).
//! - A moved type keeps its Python class name. Its screen's QML adds
//!   `import Gremlin.Backend 1.0` and the Python registration of that name goes in the same
//!   step, so each name lives in one URI only.
//! - One Rust module per moved Python file, named after it (`whats_new_model.py` becomes
//!   `whats_new_model.rs`), listed in `build.rs` `files`.
//! - Whether to split into one crate per URI is decided when PySide6 leaves (stage I/J).

pub mod action_editor_backend; // ACT-HOSTS part 2: the editors' backend on Rust (rust_action_editors.py)
pub mod action_editor_host; // H24 part b: backend and replay of the action editor models
pub mod action_editors; // H24: the action editors' model rules
pub mod auto_mapping_tool_window; // H18: Auto Mapping Tool lists
pub mod backends; // J2: the Rust screen backends (one file per screen)
pub mod binding_pages; // H24: the binding pages' row models
pub mod calibration; // H5: Calibration window rules
pub mod device_library_ops; // H14: Device Library changes, plans and Undo steps
pub mod device_library_window; // H14: Device Library window rules
pub mod device_map; // H23: Device Mapping Editor rules
pub mod device_pack_window; // H23B: Export / Import Device model rules
pub mod diagnostics_window; // H16: Save Diagnostics and red debug mode rules
pub mod driver_input_window; // H22: Configure Module input list rules
pub mod drivers_window; // H8: Drivers window rules
pub mod facade; // J0: the hybrid facades' error mapping (D-RUST-J-HANDOVER)
pub mod folder_memory; // MAIN-HOSTS: the last folder per kind of file (FolderMemory's rules)
pub mod health_window; // H11: Health window rules
pub mod hidhide_window; // H9: HidHide window rules
pub mod history_window; // H12: History window list rules
pub mod input_listener; // screen 25: the input listener's rules
pub mod input_viewer_window; // H17: vJoy Viewer rules
pub mod live_log_window; // H16: Live Log Reader rules (Config, Debug, Input Monitor tabs)
pub mod local_file; // the one `QUrl.toLocalFile()` reading of a `file:` URL (Qt)
#[cfg(feature = "qt_base")]
pub mod main_thread_qt; // J1-B: the notice hub's way to the Qt main thread
pub mod main_window; // H25: the main window's Python models (device.py, backend.py): rules
pub mod module_window; // H22: Home status cards (ModuleListModel) rules
pub mod modules_backend; // J2-W9A: the module models' backend trait (Qt-free)
pub mod notes;
pub mod option_models;
pub mod options_window; // H7: Options window list-model rules
pub mod osc_companion_window; // H15: Companion setup check rules
pub mod osc_feedback_window; // H15: OSC Module Setup Feedback section rules
pub mod osc_monitor_window; // H15: OSC Monitor, card line and Add window text rules
pub mod osc_server_window; // H15: OSC Module Setup server section rules
pub mod profile_qml; // QML-PROFILE: the Gremlin.Profile models' rules (ui/profile.py)
pub mod py_log; // Rust log records into Python's logging
pub mod py_value; // H15: Python ints and floats held in JSON values
pub mod qt_guard;
#[cfg(feature = "qt_base")]
pub mod qt_picture_probe; // R26: Qt's picture header reader for the module store (`StoreEnv::picture_probe`)
pub mod reset_devices; // H6: Reset Devices window rules
pub mod screen_saver_state; // H13: Screen Saver Mode window state
pub mod screen_saver_window; // H13: Screen Saver Mode window rules
pub mod scripts_window; // H20: Scripts window model rules
pub mod search_window; // H10: Search window rules
pub mod sensitivity_window; // H21: Sensitivity window rules
#[cfg(test)]
pub(crate) mod test_log; // J2-W3A: the one log capture of the tests
pub mod tools_window; // H25: Tools (Auto Mapping Tool dialog) rules
pub mod trace_window; // H16: Trace tab rules
pub mod update;
pub mod whats_new;
pub mod window_placement; // H25: WindowPlacement rules
pub mod window_plumbing; // H26: window plumbing rules (title bars, ...)
pub mod xbox_device_window; // H19: Xbox page rules
pub mod xbox_setup;

// J2-W1B: the Options rows' model has no Python adapter of its own (its backend is a trait).
#[cfg(feature = "qt_base")]
pub mod option_models_model;

// J2-W4A: the Update and What's New models have no Python adapter of their own.
#[cfg(feature = "qt_base")]
pub mod update_model;

#[cfg(feature = "qt_base")]
pub mod whats_new_model;

#[cfg(feature = "qt_base")]
pub mod xbox_setup_model; // J2-W1A: Rust backend `backends::xbox_setup`, no Python adapter

// H5 (Calibration window): block kept apart from the other screens' lines. J2-W2A: no
// Python adapter inside the models.
#[cfg(feature = "qt_base")]
pub mod axis_calibration_model;

#[cfg(feature = "qt_base")]
pub mod module_calibration_model;

// QML-PROFILE: the Gremlin.Profile types (no Python adapter; the port is the program's).
#[cfg(feature = "qt_base")]
pub mod profile_qml_model;

// H6 (Reset Devices window); J2-W4A: no Python adapter of its own.
#[cfg(feature = "qt_base")]
pub mod reset_devices_model;

// H7 (Options window list models); J2-W1B: no Python adapter of its own.
#[cfg(feature = "qt_base")]
pub mod options_window_model;

// H8 (Drivers window); J2-W4A: no Python adapter of its own.
#[cfg(feature = "qt_base")]
pub mod drivers_model;

// H9 (HidHide window); J2-W4A: no Python adapter of its own.
#[cfg(feature = "qt_base")]
pub mod hidhide_model;
// H11 (Health window)
#[cfg(feature = "pyext")]
mod action_editor_python;
#[cfg(feature = "qt_base")]
pub mod health_model; // J2-W1A: Rust backend `backends::health`, no Python adapter
#[cfg(feature = "pyext")]
mod health_python;
#[cfg(feature = "qt_base")]
pub mod title_bars; // 01 S57: the title bars' Qt part, started by the Rust program
                    // H26: window plumbing (Python entry points, C++ bridge)
#[cfg(feature = "pyext")]
mod window_plumbing_python;
// H26: the system tray (Python entry points, C++ bridge)
#[cfg(feature = "qt_base")]
pub mod system_tray; // H26 / LISTEN-TRAY: the tray's flow over a TrayBackend (no Python inside)
#[cfg(feature = "pyext")]
mod system_tray_python;
// H10 (Search window)
#[cfg(feature = "qt_base")]
pub mod search_model; // J2-W1A: Rust backend `backends::search`, no Python adapter
#[cfg(feature = "pyext")]
mod search_python;
// H12 (History window); J2-W8: Rust backend `backends::history`, no Python adapter inside
#[cfg(feature = "qt_base")]
pub mod history_model;
// Screen 25 (the input listener)
#[cfg(feature = "qt_base")]
pub mod input_listener_model; // screen 25: Rust relay; the hybrid's Python relay is input_listener_python
#[cfg(feature = "pyext")]
mod input_listener_python;
// H23 (Device Mapping Editor)
// MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod device_map_options_model;
// MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod device_photo_model;
// MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod hardware_profile_model;
#[cfg(feature = "pyext")]
pub mod hardware_store;
// MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod mapped_model;
// MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod qjson;
#[cfg(feature = "qt_base")]
pub mod screen_saver_model; // H13; J2-W5: no Python adapter inside
                            // MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod space_key_model; // H23 (Space key filter)

// H14 (Device Library window); LIB-VIEW: no Python adapter inside, `backends::device_library`
// H14 (Device Library window)
// MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod device_library_model;
// H18 (Auto Mapping Tool lists)
#[cfg(feature = "qt_base")]
pub mod auto_mapping_tool_modules; // J2-W1A: Rust backend `backends::auto_mapping`

// H20 (Scripts models)
#[cfg(feature = "qt_base")]
pub mod action_editor_models; // H24 part b: the action editor models (ACT-HOSTS: no Python adapter inside)
#[cfg(feature = "qt_base")]
pub mod action_tree_editors; // ACT-HOSTS: one editor object per action-tree node
#[cfg(feature = "qt_base")]
pub mod scripts_model; // J2-W1B: no Python adapter of its own

// H16 (Live Log Reader, Trace tab, Save Diagnostics, red debug mode)
// J2-W5: no Python adapter inside these four models (their backends are traits).
#[cfg(feature = "qt_base")]
pub mod debug_mode_model;
#[cfg(feature = "qt_base")]
pub mod diagnostics_model;
#[cfg(feature = "qt_base")]
pub mod live_debug_model;
#[cfg(feature = "qt_base")]
pub mod trace_model;

// H19 (Xbox page); J3 WIRE-3: Rust backend `backends::xbox_page`, no Python adapter
// MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod xbox_device_model;

#[cfg(feature = "qt_base")]
pub mod device_pack_model; // H23B; J3 PACK-SENS: no Python adapter inside

// H15 (OSC Monitor, Home OSC card line, Add window text); J2-W2A: no Python adapter inside
#[cfg(feature = "qt_base")]
pub mod osc_card_model;

#[cfg(feature = "qt_base")]
pub mod osc_companion_model; // J2-W3A: no Python adapter inside

#[cfg(feature = "qt_base")]
pub mod osc_feedback_model; // J2-W3A: no Python adapter inside

#[cfg(feature = "qt_base")]
pub mod osc_monitor_model; // J2-W2A

#[cfg(feature = "qt_base")]
pub mod osc_server_model; // J2-W3A: no Python adapter inside

// H17 (vJoy Viewer)
// MAIN-HOSTS (J3): no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod input_viewer_model;

// H22 (Home status cards, Configure Module's list)
// MAIN-HOSTS (J3): no Python inside the models (the backend is a trait).
#[cfg(feature = "qt_base")]
pub mod module_model;
#[cfg(feature = "pyext")]
mod module_python;

// H24 (binding pages); MAIN-HOSTS (J3): `EditLock` has no Python adapter (J2-W6 backend).
#[cfg(feature = "qt_base")]
pub mod binding_catalog;
// J3 WIRE-PAGES: the four pages' models make their backends through `layout_pages` (no Python).
#[cfg(feature = "qt_base")]
pub mod control_layout_model; // H24 part A: the binding pages' base QObject
#[cfg(feature = "qt_base")]
pub mod hardware_layout_model; // H24 part D: the Device Bindings page's QObject
#[cfg(feature = "qt_base")]
pub mod keyboard_layout_model; // H24 part C: the Keyboard page's QObject
#[cfg(feature = "qt_base")]
pub mod layout_pages; // J3 WIRE-PAGES: what the program makes for a new page model
#[cfg(feature = "qt_base")]
pub mod logical_layout_model; // H24 part b: the Logical Device page's QObject
#[cfg(feature = "qt_base")]
pub mod osc_layout_model; // OSC page: the page's QObject

// H21 part b (Sensitivity window); J3 PACK-SENS: the model builds with `qt_base`, over the
// backend port (`sensitivity_backend`); only its Python adapter stays `pyext`.
pub mod sensitivity_backend;
#[cfg(feature = "qt_base")]
pub mod sensitivity_model;
// J3 PACK-SENS piece E: the window's Qt side (the page, the timers, the feed, the editors' objects).
#[cfg(feature = "pyext")]
mod sensitivity_python;
#[cfg(feature = "qt_base")]
pub mod sensitivity_world;

// H25 (Tools)
// MAIN-HOSTS (J3): no Python inside (the backend is a trait).
#[cfg(feature = "qt_base")]
pub mod tools_model;
#[cfg(feature = "pyext")]
mod tools_python;
// MAIN-HOSTS (J3): no Python adapter inside (the backend is a trait).
#[cfg(feature = "qt_base")]
pub mod window_placement_model;
#[cfg(feature = "pyext")]
mod window_placement_python;

// H25 part b (the main window's models); MAIN-HOSTS (J3): the models read installed hosts
// (`main_window::hosts`), so they build with `qt_base`; Python's hosts stay `pyext`.
#[cfg(feature = "qt_base")]
pub mod axis_series_model;
#[cfg(feature = "qt_base")]
pub mod backend_model;
#[cfg(feature = "pyext")]
pub mod backend_python;
#[cfg(feature = "qt_base")]
pub mod control_picker_model;
#[cfg(feature = "qt_base")]
pub mod device_list_model;
#[cfg(feature = "qt_base")]
pub mod device_model;
#[cfg(feature = "pyext")]
pub mod device_models_python;
#[cfg(feature = "qt_base")]
pub mod input_identifier_model;
#[cfg(feature = "pyext")]
pub mod input_identifier_python;
#[cfg(feature = "qt_base")]
pub mod logical_selector_model;
#[cfg(feature = "qt_base")]
pub mod ui_state_model;

// MAIN-HOSTS (J3): the QML types the Rust program registers under Python's URIs.
#[cfg(feature = "qt_base")]
pub mod folder_memory_model;
#[cfg(feature = "qt_base")]
pub mod input_tester_link_model;
#[cfg(feature = "qt_base")]
pub mod osc_setup_link_model;
#[cfg(feature = "qt_base")]
pub mod output_devices_model; // MH-OUTDEV
                              // QML-TYPES: DeviceNames, OscDeviceManagementModel, OscBulkCapture
#[cfg(feature = "qt_base")]
pub mod device_names_model;
#[cfg(feature = "qt_base")]
pub mod osc_device_model_qt;
pub mod osc_model_host;
#[cfg(feature = "qt_base")]
pub mod program_types;
#[cfg(test)]
mod qml_types_guard; // QML-TYPES: every type the QML files make is registered
#[cfg(all(test, feature = "qt_base"))]
mod qml_types_tests;
#[cfg(all(test, feature = "qt_base"))]
mod side_panel_state_qml_tests; // SIDE-PANELS: the kept side-panel state as QML reads it // QML-TYPES: the three types in QML, off-screen
                                                                                          // MAIN-HOSTS (J3): the `signal` context property over the notice hub.
#[cfg(feature = "qt_base")]
pub mod signal_object;
// MH-WIN (J3): the `memoryRelease` and `windowTrace` context properties (hosts are traits).
#[cfg(feature = "qt_base")]
pub mod window_trace_model;

#[cfg(feature = "pyext")]
mod python;

/// URI of the QML module this crate registers (must match `build.rs`).
pub const QML_URI: &str = "Gremlin.Backend";
