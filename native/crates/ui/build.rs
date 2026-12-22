// SPDX-License-Identifier: GPL-3.0-only

//! Builds the QML module `Gremlin.Backend` against the Qt that `QMAKE` names (feature
//! `qt_base`). The URI must match `QML_URI` in `src/lib.rs`.
//!
//! `QT_FILES` (the Rust bridge files) and `QT_CPP` (the C++ files) build with `qt_base`.

/// Bridge files of the Qt models (built with `qt_base`).
#[cfg(feature = "qt_base")]
const QT_FILES: &[&str] = &[
    // H19 (Xbox page): WIRE-3, the Rust backend `backends::xbox_page` replaces the adapter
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
    "src/search_rule_model.rs",
    "src/health_model.rs",
    // J2-W1B (Options rows, Options window, Scripts)
    "src/option_models_model.rs",
    "src/options_window_model.rs",
    // Voice Settings (09 S181-S193)
    "src/voice_settings_model.rs",
    "src/scripts_model.rs",
    // J2-W2A (OSC Monitor, Home OSC card line and its Add window text: Rust backends)
    "src/osc_monitor_model.rs",
    "src/osc_card_model.rs",
    // OSC-SWITCH (OSC test mode: switch, status line, Send test message)
    "src/osc_test_model.rs",
    // J2-W2A (Calibration window)
    "src/axis_calibration_model.rs",
    "src/module_calibration_model.rs",
    // J2-W3A (OSC Server section, Companion check, Feedback section: Rust backends)
    "src/osc_server_model.rs",
    "src/osc_companion_model.rs",
    "src/osc_feedback_model.rs",
    // H25 part b (the main window's models); MAIN-HOSTS: over installed hosts
    "src/input_identifier_model.rs",
    "src/control_picker_model.rs",
    "src/device_list_model.rs",
    "src/ui_state_model.rs",
    "src/device_model.rs",
    "src/logical_selector_model.rs",
    "src/axis_series_model.rs",
    "src/backend_model.rs",
    // MAIN-HOSTS: the program's types under the program's URIs, ModelFactory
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
    "src/device_map_page_model.rs", // 07 G13: the page for QML
    "src/folder_memory_model.rs",
    "src/input_tester_link_model.rs",
    "src/imported_setup_model.rs", // 03 S153
    // WIRE-PAGES: the four binding pages' models over the Rust backends
    "src/control_layout_model.rs",
    "src/hardware_layout_model.rs",
    "src/osc_layout_model.rs",
    "src/keyboard_layout_model.rs",
    "src/logical_layout_model.rs",
    // MAIN-HOSTS: the `signal` context property
    "src/signal_object.rs",
    "src/output_devices_model.rs", // MH-OUTDEV
    "src/device_names_model.rs",   // QML-TYPES
    "src/osc_device_model_qt.rs",  // QML-TYPES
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
    // PILL (to-do 211): the mode badge's shared object
    "src/mode_notice_model.rs",
    "src/diagnostics_model.rs",
    "src/live_debug_model.rs",
    "src/trace_model.rs",
    "src/screen_saver_model.rs",
    // J2-W8 (History window: Rust backend)
    "src/history_model.rs",
    // H23B (Export / Import Device); PACK-SENS: over the Rust backend `backends::device_pack`
    "src/device_pack_model.rs",
    // QML-PROFILE (the Gremlin.Profile types of gremlin/ui/profile.py)
    "src/profile_qml_model.rs",
    // H24 part b (action editor models; ACT-HOSTS: on qt_base, the backend is Rust's)
    "src/action_editor_models.rs",
    // one bridge for each editor family (split out of it 2026-12-21)
    "src/action_editor_response_curve_bridge.rs",
    "src/action_editor_condition_model_bridge.rs",
    "src/action_editor_reference_model_bridge.rs",
    "src/action_editor_group_b_bridge.rs",
    "src/action_editor_simple_editors_bridge.rs",
    "src/action_editor_effect_editors_bridge.rs",
    "src/action_editor_map_editors_bridge.rs",
    "src/action_editor_macro_editor_bridge.rs",
    // MH-WIN: the `memoryRelease` and `windowTrace` context properties
    "src/window_trace_model.rs",
    // 01 S57 (WIRE-TITLE): the title bars, started by the Rust program too
    "src/title_bars.rs",
    // H21 part b (Sensitivity window); PACK-SENS: over `sensitivity_backend`
    "src/sensitivity_model.rs",
    "src/sensitivity_world.rs",
    // 15 S4-S10 (program plugins): the Plugins window's list and a plugin window's bridge
    "src/plugins_model.rs",
    "src/plugin_bridge.rs",
    // 01 S218, 13 S133: the QML object census (Qt's object hooks)
    "src/qml_census.rs",
    // 01 S216: the Trace tab's Memory › Windows walk
    "src/memory_walk.rs",
    // 01 S221-S223: the graphics options at start
    "src/graphics_options.rs",
    // 01 S226, 13 S146: the Redraws row's frame signals
    "src/frame_counter.rs",
    // 01 S227: the User actions row's QML singleton
    "src/user_trace.rs",
    // 01 S231: Qt's graphics statistics per window
    "src/graphics_stats.rs",
];

/// C++ files of those models.
#[cfg(feature = "qt_base")]
const QT_CPP: &[&str] = &[
    // Screen 25 (the input listener)
    "src/input_listener_model.cpp",
    "src/system_tray.cpp",
    "src/xbox_live.cpp",
    // J1-B
    "src/main_thread_qt.cpp",
    // Leaving a text box (01 S134): the Rust program installs it
    "src/leave_text.cpp",
    // J2-W1B
    "src/options_window.cpp",
    "src/scripts.cpp",
    // J2-W2A
    "src/osc_monitor_live.cpp",
    // J2-W3A
    "src/osc_live.cpp",
    // H25 part b; MAIN-HOSTS
    "src/input_identifier.cpp",
    "src/control_picker.cpp",
    "src/device_models.cpp",
    "src/ui_state.cpp",
    "src/device_model.cpp",
    "src/logical_selector.cpp",
    "src/registry.cpp",
    "src/axis_series.cpp",
    "src/backend.cpp",
    // MAIN-HOSTS; the header is a hand-written QObject (moc runs on it)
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
    // H21 part b; PACK-SENS
    "src/sensitivity_live.cpp",
    // WIRE-PAGES: the four binding pages' models over the Rust backends
    "src/binding_pages.cpp",
    "src/keyboard_layout_model.cpp",
    "src/logical_layout_model.cpp",
    // MH-WIN
    "src/window_trace.cpp",
    // 01 S207: live values only to a window that can be seen
    "src/seen.cpp",
    // 01 S57 (WIRE-TITLE)
    "src/title_bars.cpp",
    // 15 S8 (program plugins): the bridge's factory
    "src/plugin_bridge.cpp",
    // 01 S218, 13 S133: the census declares Qt's exported `qtHookData` itself (no private
    // include path)
    "src/qml_census.cpp",
    // 01 S216: the window walk (items, pictures, graphics device per window)
    "src/memory_walk.cpp",
    // 01 S221-S223: the window filter for hidden-window release and the shared device
    "src/graphics_options.cpp",
    // 01 S226, 13 S146: the frame signals, connected only while the Redraws row is on
    "src/frame_counter.cpp",
    // 01 S231: `QRhi::statistics()` per window (needs QtGui's versioned include folder, below)
    "src/graphics_stats.cpp",
];

fn main() {
    #[cfg(feature = "qt_base")]
    {
        let files: Vec<&str> = QT_FILES.to_vec();
        let cpp: Vec<&str> = QT_CPP.to_vec();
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
        // MAIN-HOSTS: the program's Qt resources (`qrc:///BootstrapIcons`, the icon
        // font QML loads), the same file Python compiles (`resources.qrc`).
        builder = builder.qrc("../../../resources.qrc");
        println!("cargo:rerun-if-changed=../../../resources.qrc");
        println!("cargo:rerun-if-changed=../../../gfx/bootstrap-icons.otf");
        // 01 S231: graphics_stats.cpp includes <rhi/qrhi.h>, which Qt ships only in QtGui's
        // versioned include folder (`<headers>/QtGui/<version>/QtGui`); qt-build-utils has no
        // switch for it. Qt is pinned, so the folder is stable for a build.
        println!("cargo:rerun-if-env-changed=QMAKE");
        builder = builder.include_dir(qt_gui_versioned_include());
        builder.include_dir("include").build();
    }
}

/// QtGui's versioned include folder of the Qt that `QMAKE` names (`qmake` on `PATH` without it).
#[cfg(feature = "qt_base")]
fn qt_gui_versioned_include() -> String {
    let qmake = std::env::var("QMAKE").unwrap_or_else(|_| "qmake".to_owned());
    let query = |name: &str| match std::process::Command::new(&qmake)
        .args(["-query", name])
        .output()
    {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_owned(),
        Ok(out) => panic!(
            "{qmake} -query {name} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ),
        Err(error) => panic!("{qmake} -query {name} could not run: {error}"),
    };
    format!(
        "{}/QtGui/{}/QtGui",
        query("QT_INSTALL_HEADERS"),
        query("QT_VERSION")
    )
}
