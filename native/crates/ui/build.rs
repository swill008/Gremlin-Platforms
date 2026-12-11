// SPDX-License-Identifier: GPL-3.0-only

//! Builds the QML module `Gremlin.Backend` against the Qt that `QMAKE` names (feature
//! `qt` only). The URI must match `QML_URI` in `src/lib.rs`.

fn main() {
    #[cfg(feature = "qt")]
    cxx_qt_build::CxxQtBuilder::new_qml_module(cxx_qt_build::QmlModule::new("Gremlin.Backend"))
        .files([
            "src/option_models_model.rs",
            "src/whats_new_model.rs",
            "src/xbox_setup_model.rs",
        ])
        .cpp_file("src/whats_new_model.cpp")
        .include_dir("include")
        .build();
}
