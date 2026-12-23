// SPDX-License-Identifier: GPL-3.0-only

//! Builds the C++ shim against the Qt that `QMAKE` names (feature `qt` only).

fn main() {
    #[cfg(feature = "qt")]
    {
        let mut builder = cxx_qt_build::CxxQtBuilder::new()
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
            .cpp_file("src/debug_frame.cpp");

        // Group H (Qt pictures): its bridge and C++ files, and the Qt modules they use: Gui
        // (images), Quick (the window grab), Widgets and PrintSupport (the print dialog).
        builder = builder
            .qt_module("PrintSupport")
            .files(["src/pictures_ffi.rs"]);
        for file in [
            "src/pictures.cpp",
            "src/print.cpp",
            "src/clipboard.cpp",
            "src/window_grab.cpp",
        ] {
            builder = builder.cpp_file(file);
        }

        // The control API's window tools (13 S38-S45).
        builder = builder
            .files(["src/window_tools_ffi.rs"])
            .cpp_file("src/window_tools.cpp");

        // 13 S157: the QML debug server in a running copy. Its C++ file calls the QML debug
        // start in gremlin_qt_tools (01 S220, 02 S155) through that crate's exported headers
        // (`gremlin_qt_tools/gremlin_qml_debug.h` and its bridge's generated header).
        builder = builder
            .files(["src/qml_debug_ready_ffi.rs"])
            .cpp_file("src/qml_debug_ready.cpp");

        builder.include_dir("include").build().export();
    }
}
