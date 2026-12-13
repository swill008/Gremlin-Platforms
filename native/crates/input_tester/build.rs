// SPDX-License-Identifier: GPL-3.0-only

//! The exe's icon, version resource and (with `qt`) Windows GUI subsystem; and builds the QML object `InputTesterModel` (feature `qt` only) against the Qt that
//! `QMAKE` names.

include!("../../build_support/resource.rs");

fn main() {
    embed(&ExeResource {
        description: "Gremlin-Platforms Input Tester",
        original_name: "Gremlin Input Tester.exe",
        windowed: std::env::var_os("CARGO_FEATURE_QT").is_some(),
    });
    #[cfg(feature = "qt")]
    cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Qml")
        .qt_module("Gui")
        .files(["src/qt_model.rs"])
        .cpp_file("src/shim.cpp")
        .include_dir("include")
        .build();
}
