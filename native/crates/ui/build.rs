// SPDX-License-Identifier: GPL-3.0-only

//! Builds the QML module `Gremlin.Backend` against the Qt that `QMAKE` names (feature
//! `qt` only). The URI must match `QML_URI` in `src/lib.rs`.

fn main() {
    #[cfg(feature = "qt")]
    cxx_qt_build::CxxQtBuilder::new_qml_module(cxx_qt_build::QmlModule::new("Gremlin.Backend"))
        .files([
            "src/option_models_model.rs",
            "src/update_model.rs",
            "src/whats_new_model.rs",
            "src/xbox_setup_model.rs",
            // H5 (Calibration window)
            "src/axis_calibration_model.rs",
            "src/module_calibration_model.rs",
            // H6 (Reset Devices window)
            "src/reset_devices_model.rs",
            // H7 (Options window list models)
            "src/options_window_model.rs",
            // H8 (Drivers window)
            "src/drivers_model.rs",
            // H9 (HidHide window)
            "src/hidhide_model.rs",
            // H12 (History window)
            "src/history_model.rs",
            // H23 (Device Mapping Editor)
            "src/mapped_model.rs",
            "src/device_map_options_model.rs",
            "src/hardware_profile_model.rs",
            "src/device_photo_model.rs",
            "src/space_key_model.rs",
            // H22 (Home status cards, Configure Module's list)
            "src/module_model.rs",
            // H24 (binding pages)
            "src/binding_catalog.rs",
            "src/control_layout_model.rs",
            "src/hardware_layout_model.rs",
            "src/keyboard_layout_model.rs",
            "src/logical_layout_model.rs",
            // H14 (Device Library window)
            "src/device_library_model.rs",
            // H13 (Screen Saver Mode window)
            "src/screen_saver_model.rs",
            // H10 (Search window)
            "src/search_model.rs",
            // H11 (Health window)
            "src/health_model.rs",
            // H18 (Auto Mapping Tool lists)
            "src/auto_mapping_tool_modules.rs",
            // H20 (Scripts models)
            "src/scripts_model.rs",
            // H25 (main window)
            "src/input_identifier_model.rs",
            "src/device_list_model.rs",
            "src/ui_state_model.rs",
            "src/device_model.rs",
            "src/logical_selector_model.rs",
            "src/axis_series_model.rs",
            "src/backend_model.rs",
            // H16 (Live Log Reader, Trace tab, Save Diagnostics, red debug mode)
            "src/debug_mode_model.rs",
            "src/diagnostics_model.rs",
            "src/live_debug_model.rs",
            "src/trace_model.rs",
            // H19 (Xbox page)
            "src/xbox_device_model.rs",
            // H23B (Export / Import Device)
            "src/device_pack_model.rs",
            // H15 (OSC Monitor, card line, Add window text)
            "src/osc_monitor_model.rs",
            "src/osc_card_model.rs",
            "src/osc_server_model.rs",
            "src/osc_companion_model.rs",
            "src/osc_feedback_model.rs",
            // H17 (vJoy Viewer)
            "src/input_viewer_model.rs",
            // H24 part b (action editor models)
            "src/action_editor_models.rs",
        ])
        // H16: the Debug view's QQuickTextDocument, the clipboard and the desktop services.
        .qt_module("Gui")
        .qt_module("Quick")
        // H25: the axes chart's QXYSeries::replace (DeviceAxisSeries).
        .qt_module("Charts")
        .cpp_file("src/update_model.cpp")
        .cpp_file("src/whats_new_model.cpp")
        // H7
        .cpp_file("src/options_window.cpp")
        // H23
        .cpp_file("src/device_map_live.cpp")
        .cpp_file("src/space_key.cpp")
        // H22
        .cpp_file("src/module_model_live.cpp")
        // H24
        .cpp_file("src/binding_pages.cpp")
        .cpp_file("src/keyboard_layout_model.cpp")
        .cpp_file("src/logical_layout_model.cpp")
        // H14
        .cpp_file("src/device_library_model.cpp")
        // H13 (direct delivery of the program's events to the Screen Saver Mode models)
        .cpp_file("src/screen_saver_live.cpp")
        // H20
        .cpp_file("src/scripts.cpp")
        // H25
        .cpp_file("src/input_identifier.cpp")
        .cpp_file("src/device_models.cpp")
        .cpp_file("src/ui_state.cpp")
        .cpp_file("src/device_model.cpp")
        .cpp_file("src/logical_selector.cpp")
        .cpp_file("src/registry.cpp")
        .cpp_file("src/axis_series.cpp")
        .cpp_file("src/backend.cpp")
        // H16
        .cpp_file("src/live_log.cpp")
        // H19
        .cpp_file("src/xbox_live.cpp")
        // H15
        .cpp_file("src/osc_live.cpp")
        // H17
        .cpp_file("src/input_viewer.cpp")
        // H24 part b
        .cpp_file("src/action_editors.cpp")
        .include_dir("include")
        .build();
}
