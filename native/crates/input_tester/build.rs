// SPDX-License-Identifier: GPL-3.0-only

//! Builds the QML object `InputTesterModel` (feature `qt` only) against the Qt that
//! `QMAKE` names.

fn main() {
    #[cfg(feature = "qt")]
    cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Qml")
        .qt_module("Gui")
        .files(["src/qt_model.rs"])
        .cpp_file("src/shim.cpp")
        .include_dir("include")
        .build();
}
