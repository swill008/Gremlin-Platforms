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
        ])
        .cpp_file("src/update_model.cpp")
        .cpp_file("src/whats_new_model.cpp")
        // H7
        .cpp_file("src/options_window.cpp")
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
        .include_dir("include")
        .build();
}
