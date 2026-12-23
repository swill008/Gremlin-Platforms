// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server in a running copy, the bridge to `src/qml_debug_ready.cpp` (13 S157).
//! The rules (`--qml-debug-ready`, `confirm`, the answer, the log line) are the program's
//! (`app/src/qml_debug.rs`, `app/src/shell/qml_debug_calls.rs`); these are the two Qt calls.
//! The listen itself is [`crate::qml_debug`]'s Qt start. Window (Qt) thread only, with the
//! application made.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge(namespace = "gremlin_qml_debug")]
pub mod ffi {
    unsafe extern "C++" {
        include!("gremlin_qml_debug_ready.h");

        /// `--qml-debug-ready`: enables QML debugging before the first QQmlEngine, so the server
        /// can start later; nothing listens yet. False when Qt has no QML debugging or no
        /// application.
        fn gremlin_qml_debug_ready() -> bool;

        /// Starts the server now on 127.0.0.1 at `port` (the host fixed in the C++ code),
        /// `services` "" = all, else Qt's keys comma-joined, and gives it the engines made
        /// before. The address text, "" on failure (no ready start, a port this PC already
        /// uses, or Qt could not listen, after which every later start answers "").
        fn gremlin_qml_debug_start_now(services: &str, port: u16) -> String;
    }
}
