// SPDX-License-Identifier: GPL-3.0-only

//! Builds the C++ shim against the Qt that `QMAKE` names (feature `qt` only).

fn main() {
    #[cfg(feature = "qt")]
    cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Qml")
        // J1-A (the program's Qt application: QApplication needs Widgets and Gui, the text
        // rendering type Quick)
        .qt_module("Gui")
        .qt_module("Widgets")
        .qt_module("Quick")
        .files(["src/ffi.rs"])
        .file("src/app_ffi.rs")
        .cpp_file("src/shim.cpp")
        .cpp_file("src/app.cpp")
        .include_dir("include")
        .build()
        .export();
}
