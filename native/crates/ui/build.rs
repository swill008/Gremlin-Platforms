// SPDX-License-Identifier: GPL-3.0-only

//! Builds the QML module `Gremlin.Backend` against the Qt that `QMAKE` names (feature
//! `qt_base`). The URI must match `QML_URI` in `src/lib.rs`.
//!
//! Stage J0 split (claude/plans/rust-port-j0-contract.md section 5): `QT_FILES` /
//! `QT_CPP` build with `qt_base`, `PYEXT_FILES` / `PYEXT_CPP` only with `pyext` too (their
//! Rust modules still hold a Python adapter). With `qt` (today's build) both lists build,
//! in the order they had before the split.

/// Bridge files of Qt models with no Python adapter (built with `qt_base`).
#[cfg(feature = "qt_base")]
const QT_FILES: &[&str] = &[
    // H19 (Xbox page): J3 WIRE-3, the Rust backend `backends::xbox_page` replaces the adapter
    "src/xbox_device_model.rs",
    // J1-B (the notice hub's way to the Qt main thread)
    "src/main_thread_qt.rs",
    // H26 / LISTEN-TRAY (the system tray: Rust flow over a TrayBackend)
    "src/system_tray.rs",
    // Screen 25 (the input listener: Rust relay)
    "src/input_listener_model.rs",
    // J2-W1A (Search, Health, Xbox Setup, Auto Mapping Tool lists)
    "src/xbox_setup_model.rs",
    "src/auto_mapping_tool_modules.rs",
    "src/search_model.rs",
    "src/health_model.rs",
    // J2-W1B (Options rows, Options window, Scripts)
    "src/option_models_model.rs",
    "src/options_window_model.rs",
    "src/scripts_model.rs",
    // J2-W2A (OSC Monitor, Home OSC card line and its Add window text: Rust backends)
    "src/osc_monitor_model.rs",
    "src/osc_card_model.rs",
    // J2-W2A (Calibration window)
    "src/axis_calibration_model.rs",
    "src/module_calibration_model.rs",
    // J2-W3A (OSC Server section, Companion check, Feedback section: Rust backends)
    "src/osc_server_model.rs",
    "src/osc_companion_model.rs",
    "src/osc_feedback_model.rs",
    // H25 part b (the main window's models); MAIN-HOSTS (J3): over installed hosts
    "src/input_identifier_model.rs",
    "src/control_picker_model.rs",
    "src/device_list_model.rs",
    "src/ui_state_model.rs",
    "src/device_model.rs",
    "src/logical_selector_model.rs",
    "src/axis_series_model.rs",
    "src/backend_model.rs",
    // MAIN-HOSTS (J3): the program's types under Python's URIs, ModelFactory
    "src/program_types.rs",
    "src/binding_catalog.rs",
    "src/window_placement_model.rs",
    "src/module_model.rs",
    "src/tools_model.rs",
    "src/input_viewer_model.rs",
    "src/xbox_device_model.rs",
    "src/device_library_model.rs",
    "src/mapped_model.rs",
    "src/device_map_options_model.rs",
    "src/hardware_profile_model.rs",
    "src/device_photo_model.rs",
    "src/space_key_model.rs",
    "src/folder_memory_model.rs",
    "src/input_tester_link_model.rs",
    // J3 WIRE-PAGES: the four binding pages' models over the Rust backends
    "src/control_layout_model.rs",
    "src/hardware_layout_model.rs",
    "src/osc_layout_model.rs",
    "src/keyboard_layout_model.rs",
    "src/logical_layout_model.rs",
    "src/osc_setup_link_model.rs",
    // MAIN-HOSTS (J3): the `signal` context property
    "src/signal_object.rs",
    "src/output_devices_model.rs", // MH-OUTDEV
    "src/device_names_model.rs",    // QML-TYPES
    "src/osc_device_model_qt.rs",   // QML-TYPES
    // J2-W4A (Reset Devices)
    "src/reset_devices_model.rs",
    // J2-W4A (Drivers)
    "src/drivers_model.rs",
    // J2-W4A (HidHide, Update, What's New)
    "src/hidhide_model.rs",
    "src/update_model.rs",
    "src/whats_new_model.rs",
    // LIB-VIEW (Device Library window: a Rust backend, no Python adapter)
    "src/device_library_model.rs",
    // J2-W5 (Live Log Reader, Trace tab, Save Diagnostics, red debug mode, Screen Saver Mode)
    "src/debug_mode_model.rs",
    "src/diagnostics_model.rs",
    "src/live_debug_model.rs",
    "src/trace_model.rs",
    "src/screen_saver_model.rs",
    // J2-W8 (History window: Rust backend)
    "src/history_model.rs",
    // H23B (Export / Import Device); J3 PACK-SENS: over the Rust backend `backends::device_pack`
    "src/device_pack_model.rs",
    // QML-PROFILE (the Gremlin.Profile types of gremlin/ui/profile.py)
    "src/profile_qml_model.rs",
    // H24 part b (action editor models; ACT-HOSTS: on qt_base, the backend is Rust's)
    "src/action_editor_models.rs",
    // MH-WIN (J3): the `memoryRelease` and `windowTrace` context properties
    "src/window_trace_model.rs",
    // 01 S57 (J3 WIRE-TITLE): the title bars, started by the Rust program too
    "src/title_bars.rs",
    // H21 part b (Sensitivity window); J3 PACK-SENS: over `sensitivity_backend`
    "src/sensitivity_model.rs",
    "src/sensitivity_world.rs",
];

/// C++ files of those models.
#[cfg(feature = "qt_base")]
const QT_CPP: &[&str] = &[
    // Screen 25 (the input listener; its factory is the hybrid's, TMP-25)
    "src/input_listener_model.cpp",
    "src/system_tray.cpp",
    "src/xbox_live.cpp",
    // J1-B
    "src/main_thread_qt.cpp",
    // Leaving a text box (01 S134): the Rust program installs it too (not only pyext)
    "src/leave_text.cpp",
    // J2-W1B
    "src/options_window.cpp",
    "src/scripts.cpp",
    // J2-W2A
    "src/osc_monitor_live.cpp",
    // J2-W3A
    "src/osc_live.cpp",
    // H25 part b; MAIN-HOSTS (J3)
    "src/input_identifier.cpp",
    "src/control_picker.cpp",
    "src/device_models.cpp",
    "src/ui_state.cpp",
    "src/device_model.cpp",
    "src/logical_selector.cpp",
    "src/registry.cpp",
    "src/axis_series.cpp",
    "src/backend.cpp",
    // MAIN-HOSTS (J3); the header is a hand-written QObject (moc runs on it)
    "src/program_types.cpp",
    "src/edit_lock.cpp",
    "src/placement.cpp",
    "src/module_model_live.cpp",
    "src/input_viewer.cpp",
    "src/xbox_live.cpp",
    "src/device_library_model.cpp",
    "src/device_map_live.cpp",
    "src/space_key.cpp",
    "include/gremlin_ui_model_factory.h",
    "src/signal_object.cpp",
    "include/gremlin_ui_signal.h",
    // J2-W4A (Update, What's New)
    "src/update_model.cpp",
    "src/whats_new_model.cpp",
    // J2-W5
    "src/live_log.cpp",
    "src/screen_saver_live.cpp",
    // QML-PROFILE
    "src/profile_qml.cpp",
    // LIB-VIEW
    "src/device_library_model.cpp",
    // H24 part b / ACT-HOSTS
    "src/action_editors.cpp",
    // H21 part b; J3 PACK-SENS
    "src/sensitivity_live.cpp",
    // J3 WIRE-PAGES: the four binding pages' models over the Rust backends
    "src/binding_pages.cpp",
    "src/keyboard_layout_model.cpp",
    "src/logical_layout_model.cpp",
    // MH-WIN (J3)
    "src/window_trace.cpp",
    // 01 S57 (J3 WIRE-TITLE)
    "src/title_bars.cpp",
];

/// Bridge files of Qt models that still hold a Python adapter (built with `pyext`).
#[cfg(feature = "pyext")]
// TEMP (TMP-27): removed at J3 (the switch); the pyext file lists
const PYEXT_FILES: &[&str] = &[
    // H23 (Device Mapping Editor)
    // H22 (Home status cards, Configure Module's list)
    // H24 (binding pages)
    // H19 (Xbox page)
    // H15 (OSC Monitor, card line, Add window text)
    // H17 (vJoy Viewer)
    // H25 (Tools)
    // H26 (window plumbing)
    "src/window_plumbing_python.rs",
];

/// C++ files of those models.
#[cfg(feature = "pyext")]
const PYEXT_CPP: &[&str] = &[
    // H23
    // H22
    // H24
    // H19
    // H17
    // H25 (WindowPlacement's screens and windows)
    // H26
    "src/window_plumbing.cpp",
];

/// The `pyext` lists, or none without `pyext`.
#[cfg(feature = "qt_base")]
fn pyext_lists() -> (&'static [&'static str], &'static [&'static str]) {
    #[cfg(feature = "pyext")]
    return (PYEXT_FILES, PYEXT_CPP);
    #[cfg(not(feature = "pyext"))]
    return (&[], &[]);
}

fn main() {
    #[cfg(feature = "qt_base")]
    {
        let (pyext_files, pyext_cpp) = pyext_lists();
        let files: Vec<&str> = QT_FILES.iter().chain(pyext_files).copied().collect();
        let cpp: Vec<&str> = QT_CPP.iter().chain(pyext_cpp).copied().collect();
        if files.is_empty() {
            // No QML type to build yet (`qt_base` alone before J2's first model).
            return;
        }
        let mut builder = cxx_qt_build::CxxQtBuilder::new_qml_module(cxx_qt_build::QmlModule::new(
            "Gremlin.Backend",
        ))
        .files(files)
        // H16: the Debug view's QQuickTextDocument, the clipboard and the desktop services.
        .qt_module("Gui")
        // H25: the axes chart's QXYSeries::replace (DeviceAxisSeries).
        .qt_module("Quick")
        .qt_module("Charts");
        for file in cpp {
            builder = builder.cpp_file(file);
        }
        // MAIN-HOSTS (J3): the program's Qt resources (`qrc:///BootstrapIcons`, the icon
        // font QML loads), the same file Python compiles (`resources.qrc`).
        builder = builder.qrc("../../../resources.qrc");
        println!("cargo:rerun-if-changed=../../../resources.qrc");
        println!("cargo:rerun-if-changed=../../../gfx/bootstrap-icons.otf");
        builder.include_dir("include").build();
    }
}
