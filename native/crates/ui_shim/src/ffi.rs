// SPDX-License-Identifier: GPL-3.0-only

//! The bridge to `src/shim.cpp`.

#[cxx_qt::bridge(namespace = "gremlin_ui_shim")]
pub mod shim {
    unsafe extern "C++" {
        include!("gremlin_ui_shim.h");

        /// `QT_VERSION_STR` of the Qt headers this code was compiled against.
        fn qt_build_version() -> String;

        /// `qVersion()` of the Qt this code is bound to at run time.
        fn qt_version() -> String;

        /// Full path of the `Qt6Core.dll` this code is bound to at run time.
        fn qtcore_path() -> String;

        /// `engine->rootContext()->setContextProperty(name, object)`. `engine` must be a
        /// `QQmlEngine*` and `object` a `QObject*` (or 0); false when `engine` is not one.
        fn set_context_property(engine: usize, name: &str, object: usize) -> bool;
    }
}
