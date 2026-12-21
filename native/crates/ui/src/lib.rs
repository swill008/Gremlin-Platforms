// SPDX-License-Identifier: GPL-3.0-only

//! cxx-qt backend objects for the QML UI. The Qt parts are behind the `qt_base` feature; without
//! it only the Qt-free logic builds (the start-up guard's comparison, the What's New version
//! choice, the release-notes renderer) and its tests need no Qt.
//!
//! The Rust program (`native/crates/app`, feature `qt`) links this crate with `qt_base`:
//! the QML types registered under [`QML_URI`] and the C++ shim, no Python. Feature tests
//! (`cargo test -p gremlin_ui --features qt_base`) need the Qt `bin` folder on `PATH`.
//!
//! QML modules:
//! - cxx-qt-build 0.10 builds one QML module per crate (`CxxQtBuilder` holds a single
//!   `qml_module`), so the QML types made here register under one URI, [`QML_URI`]
//!   (`Gremlin.Backend` 1.0).
//! - The program's other URIs (`Gremlin.UI`, `.Device`, `.Config`, `.Profile`, `.Script`,
//!   `.Tools`, `.Util`, `Gremlin.ActionPlugins`) are registered by the Rust program itself
//!   (`program_types.rs`). A Rust type never registers into a URI that a static qmldir module
//!   also registers into (a static qmldir module and `qmlRegisterType` sharing one URI is
//!   untested).
//! - A type's screen imports it with `import Gremlin.Backend 1.0`, so each name lives in one
//!   URI only.
//! - One Rust module per screen or model (`whats_new_model.rs`), listed in `build.rs` `files`.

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
pub mod editor_error; // the editors' backend error, in the program's own words (question 19 a)
pub mod facade; // J0: the facades' error mapping (D-RUST-J-HANDOVER)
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
pub mod plugins_port; // 15 S1-S10: the program plugins' port (Qt-free; the app installs it)
pub mod profile_qml; // QML-PROFILE: the Gremlin.Profile models' rules (ui/profile.py)
pub mod py_value; // H15: Python ints and floats held in JSON values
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

// Voice Settings (09 S181-S193): the Options section's panel model.
#[cfg(feature = "qt_base")]
pub mod voice_settings_model;

// H8 (Drivers window); J2-W4A: no Python adapter of its own.
#[cfg(feature = "qt_base")]
pub mod drivers_model;

// H9 (HidHide window); J2-W4A: no Python adapter of its own.
#[cfg(feature = "qt_base")]
pub mod hidhide_model;
// H11 (Health window)
#[cfg(feature = "qt_base")]
pub mod health_model; // J2-W1A: Rust backend `backends::health`, no Python adapter
#[cfg(feature = "qt_base")]
pub mod system_tray;
#[cfg(feature = "qt_base")]
// 01 S57: the title bars' Qt part, started by the Rust program
pub mod title_bars;
// H26 / LISTEN-TRAY: the tray's flow over a TrayBackend (no Python inside)
// H10 (Search window)
#[cfg(feature = "qt_base")]
// J2-W1A: Rust backend `backends::search`, no Python adapter
pub mod search_model;
// 01 S141: the search boxes' rule for QML
#[cfg(feature = "qt_base")]
pub mod search_rule_model;
// H12 (History window); J2-W8: Rust backend `backends::history`, no Python adapter inside
#[cfg(feature = "qt_base")]
pub mod history_model;
// Screen 25 (the input listener): Rust relay
#[cfg(feature = "qt_base")]
pub mod input_listener_model;
// H23 (Device Mapping Editor)
// MAIN-HOSTS: no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod device_map_options_model;
// MAIN-HOSTS: no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod device_photo_model;
// MAIN-HOSTS: no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod hardware_profile_model;
// MAIN-HOSTS: no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod mapped_model;
// MAIN-HOSTS: no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod qjson;
#[cfg(feature = "qt_base")]
pub mod screen_saver_model; // H13; J2-W5: no Python adapter inside
                            // MAIN-HOSTS: no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod device_map_page_model; // 07 G13 (the page for QML)
#[cfg(feature = "qt_base")]
pub mod space_key_model; // H23 (Space key filter)

// H14 (Device Library window); LIB-VIEW: no Python adapter inside, `backends::device_library`
// H14 (Device Library window)
// MAIN-HOSTS: no Python inside (the hosts are traits).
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
// PILL (to-do 211): the mode badge's shared object
#[cfg(feature = "qt_base")]
pub mod diagnostics_model;
#[cfg(feature = "qt_base")]
pub mod live_debug_model;
#[cfg(feature = "qt_base")]
pub mod mode_notice_model;
#[cfg(feature = "qt_base")]
pub mod trace_model;

// H19 (Xbox page); WIRE-3: Rust backend `backends::xbox_page`, no Python adapter
// MAIN-HOSTS: no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod xbox_device_model;

#[cfg(feature = "qt_base")]
pub mod device_pack_model; // H23B; J3 PACK-SENS: no Python adapter inside

// H15 (OSC Monitor, Home OSC card line, Add window text); J2-W2A: no Python adapter inside
#[cfg(feature = "qt_base")]
pub mod osc_card_model;

// OSC-SWITCH (OSC test mode); no Python anywhere
#[cfg(feature = "qt_base")]
pub mod osc_test_model;

#[cfg(feature = "qt_base")]
pub mod osc_companion_model; // J2-W3A: no Python adapter inside

#[cfg(feature = "qt_base")]
pub mod osc_feedback_model; // J2-W3A: no Python adapter inside

#[cfg(feature = "qt_base")]
pub mod osc_monitor_model; // J2-W2A

#[cfg(feature = "qt_base")]
pub mod osc_server_model; // J2-W3A: no Python adapter inside

// H17 (vJoy Viewer)
// MAIN-HOSTS: no Python inside (the hosts are traits).
#[cfg(feature = "qt_base")]
pub mod input_viewer_model;

// H22 (Home status cards, Configure Module's list)
// MAIN-HOSTS: no Python inside the models (the backend is a trait).
#[cfg(feature = "qt_base")]
pub mod module_model;

// H24 (binding pages); MAIN-HOSTS: `EditLock` has no Python adapter (J2-W6 backend).
#[cfg(feature = "qt_base")]
pub mod binding_catalog;
// WIRE-PAGES: the four pages' models make their backends through `layout_pages` (no Python).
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

// H21 part b (Sensitivity window); PACK-SENS: the model builds with `qt_base`, over the
// backend port (`sensitivity_backend`).
pub mod sensitivity_backend;
#[cfg(feature = "qt_base")]
pub mod sensitivity_model;
// PACK-SENS piece E: the window's Qt side (the page, the timers, the feed, the editors' objects).
#[cfg(feature = "qt_base")]
pub mod sensitivity_world;

// H25 (Tools)
// MAIN-HOSTS: no Python inside (the backend is a trait).
#[cfg(feature = "qt_base")]
pub mod tools_model;
// MAIN-HOSTS: no Python adapter inside (the backend is a trait).
#[cfg(feature = "qt_base")]
pub mod window_placement_model;

// H25 part b (the main window's models); MAIN-HOSTS: the models read installed hosts
// (`main_window::hosts`), so they build with `qt_base`.
#[cfg(feature = "qt_base")]
pub mod axis_series_model;
#[cfg(feature = "qt_base")]
pub mod backend_model;
#[cfg(feature = "qt_base")]
pub mod control_picker_model;
#[cfg(feature = "qt_base")]
pub mod device_list_model;
#[cfg(feature = "qt_base")]
pub mod device_model;
#[cfg(feature = "qt_base")]
pub mod input_identifier_model;
#[cfg(feature = "qt_base")]
pub mod logical_selector_model;
#[cfg(feature = "qt_base")]
pub mod ui_state_model;

// MAIN-HOSTS: the QML types the Rust program registers under the program's URIs.
#[cfg(feature = "qt_base")]
pub mod folder_memory_model;
#[cfg(feature = "qt_base")]
pub mod imported_setup_model; // 03 S153: the question DialogImportedSetup.qml asks
#[cfg(feature = "qt_base")]
pub mod input_tester_link_model;
#[cfg(feature = "qt_base")]
#[cfg(feature = "qt_base")]
pub mod output_devices_model; // MH-OUTDEV
                              // QML-TYPES: DeviceNames, OscDeviceManagementModel, OscBulkCapture
#[cfg(all(test, feature = "qt_base"))]
mod config_group_heading_qml_tests;
#[cfg(all(test, feature = "qt_base"))]
mod device_map_gg3a_qml_tests; // GG3-A: gripes 30, 31, 65, 71, 73, 74 of the mapping editor, as QML runs them
#[cfg(feature = "qt_base")]
pub mod device_names_model;
#[cfg(all(test, feature = "qt_base"))]
mod export_import_fix_tests; // D-XI-FIXES: the Export / Import Device window loaded whole, off-screen, over a pretend backend
#[cfg(all(test, feature = "qt_base"))]
mod find_pool_qml_tests; // FIND-POOL: Press to find for a control with no chip, as QML runs it
#[cfg(test)]
mod gg4_x4_gripes_tests; // GRIPES 74/71/38/32/111: check-fix QML wiring
#[cfg(all(test, feature = "qt_base"))]
mod gg4c_qml_tests; // GG4-C: Screen Saver status wrap, Calibration captions, Scripts rows
#[cfg(all(test, feature = "qt_base"))]
mod gg4g_qml_tests; // GG4-G: reasons on greyed controls, light grey tabs, larger small text, scroll bars only when needed
#[cfg(test)]
mod gripes_95_words_tests; // GG4-F: batch 95 words (image, not photo or picture; › menu paths) in the QML sources
#[cfg(test)]
mod gripes_answers_tests;
#[cfg(test)]
mod gripes_batch2a_tests; // GG2-A: gripes 15, 17, 70, 88, 108, 109 pinned in the QML sources
#[cfg(test)]
mod gripes_batch4e_tests; // GG4-E: gripes 94, 99, 101 wording pinned in the QML sources
#[cfg(test)]
mod gripes_batch4x2_tests; // GG4-X2: gripe 93 style / template failures name the file in the QML sources
#[cfg(test)]
mod gripes_gg4_x1_tests; // GG4-X1: gaps found in batches 2 and 4 (17, 87/108, 113, 84, 85, 80, 35) pinned in the sources
#[cfg(test)]
mod gui_gripes_gg4b_tests; // GG4-B: gripes 62, 83, 84, 85 as their QML sources ship
#[cfg(test)]
mod imported_setup_qml_tests; // 03 S153: the question's words and when it may open
#[cfg(all(test, feature = "qt_base"))]
mod layout_qml_tests; // W-LAYOUT: narrow rows stay inside the window
#[cfg(test)]
mod module_setup_gripes_tests; // GRIPES 35/64/80/81 and 32's leftover: Module Setup's QML wiring
#[cfg(all(test, feature = "qt_base"))]
mod one_card_qml_tests; // ONE-CARD: one map card per device change, as QML runs it
#[cfg(feature = "qt_base")]
pub mod osc_device_model_qt;
pub mod osc_model_host;
#[cfg(test)]
mod print_export_gripes_tests; // GRIPES 32/34/72: picture refusal, print-area restore, export failure in Print & Export
#[cfg(feature = "qt_base")]
pub mod program_types;
#[cfg(test)]
#[allow(dead_code)] // each test file uses some of the helpers; which ones depends on the features
mod qml_text_tests; // the shared helpers of the tests that read QML source text
#[cfg(test)]
mod qml_types_guard; // QML-TYPES: every type the QML files make is registered
#[cfg(all(test, feature = "qt_base"))]
mod qml_types_tests; // QML-TYPES: the three types in QML, off-screen
#[cfg(test)]
mod reset_name_tests; // 10 S68: Reset Name pinned in the QML source and the model
#[cfg(all(test, feature = "qt_base"))]
mod seen_tests; // 01 S207: live values only to a window that can be seen
#[cfg(all(test, feature = "qt_base"))]
mod side_panel_state_qml_tests; // SIDE-PANELS: the kept side-panel state as QML reads it
#[cfg(all(test, feature = "qt_base"))]
mod sub_option_qml_tests; // SUB-OPTIONS: a sub-option's row under its parent, off while the parent is off
#[cfg(test)]
mod window_gripes_qml_tests; // GRIPES 2D: Esc, HidHide's note and size, Device Information, the vJoy Viewer's name columns, pinned in the QML sources
#[cfg(test)]
mod window_loops_tests; // WIN-LOOPS: two binding loops and the pool filter overflow, pinned in the QML sources // F-UI17: Options group headings keep their capitals

// 15 S4-S10 (program plugins): the Plugins window's list and a plugin window's `plugin`.
#[cfg(feature = "qt_base")]
pub mod plugin_bridge;
#[cfg(feature = "qt_base")]
pub mod plugins_model;

// MAIN-HOSTS: the `signal` context property over the notice hub.
#[cfg(feature = "qt_base")]
pub mod signal_object;
// MH-WIN: the `memoryRelease` and `windowTrace` context properties (hosts are traits).
#[cfg(feature = "qt_base")]
pub mod window_trace_model;

/// URI of the QML module this crate registers (must match `build.rs`).
pub const QML_URI: &str = "Gremlin.Backend";
