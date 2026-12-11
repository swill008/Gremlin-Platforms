// SPDX-License-Identifier: GPL-3.0-only

//! Builds the C++ shim against the Qt that `QMAKE` names (feature `qt` only).

fn main() {
    #[cfg(feature = "qt")]
    cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Qml")
        .files(["src/ffi.rs"])
        .cpp_file("src/shim.cpp")
        .include_dir("include")
        .build()
        .export();
}
