// SPDX-License-Identifier: GPL-3.0-only

//! Builds the shared Qt tools against the Qt that `QMAKE` names (feature `qt` only).

fn main() {
    #[cfg(feature = "qt")]
    {
        let mut builder = cxx_qt_build::CxxQtBuilder::new()
            .qt_module("Qml")
            .qt_module("Gui")
            .qt_module("Quick");

        // 01 S220: the QML debug server, its one Qt call.
        builder = builder
            .files(["src/qml_debug.rs"])
            .cpp_file("src/qml_debug.cpp");

        // 13 S157: the QML debug server in a running copy (its C++ calls the start above).
        builder = builder
            .files(["src/qml_debug_ready.rs"])
            .cpp_file("src/qml_debug_ready.cpp");

        // 01 S218, 13 S133: the census declares Qt's exported `qtHookData` itself (no private
        // include path).
        builder = builder
            .files(["src/qml_census.rs"])
            .cpp_file("src/qml_census.cpp");

        // 01 S216: the window walk (items, pictures, graphics device per window).
        builder = builder
            .files(["src/memory_walk.rs"])
            .cpp_file("src/memory_walk.cpp");

        builder.include_dir("include").build();
    }
}
