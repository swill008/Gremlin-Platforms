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
            // H15 (OSC Monitor, card line, Add window text)
            "src/osc_monitor_model.rs",
            "src/osc_card_model.rs",
            "src/osc_server_model.rs",
            "src/osc_companion_model.rs",
            "src/osc_feedback_model.rs",
        ])
        .cpp_file("src/update_model.cpp")
        .cpp_file("src/whats_new_model.cpp")
        // H7
        .cpp_file("src/options_window.cpp")
        // H15
        .cpp_file("src/osc_live.cpp")
        .include_dir("include")
        .build();
}
