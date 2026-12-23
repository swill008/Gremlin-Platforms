// SPDX-License-Identifier: GPL-3.0-only

//! The Qt diagnostic tools the program and the Input Tester share (02 S155; one crate, not a
//! copy): the QML debug server start (01 S220) and its start in a running copy (13 S157, the
//! program only), the QML object census (01 S218, 13 S133) and the window walk behind the
//! Memory › Windows lines (01 S216). Everything that calls Qt is behind
//! the `qt` feature; without it only the Qt-free line texts build and nothing needs Qt.
//!
//! The rules around them stay with each program: the program's start flags, `qml.debug.*`, the
//! tracer's Memory row (`app/src/qml_debug.rs`, `app/src/memory_wiring.rs`); the tester's
//! tester.log lines (`input_tester/src/app.rs`, `memory_lines.rs`). The C++ names are unchanged
//! from when the files lived in `gremlin_ui` and `gremlin_ui_shim`.

// 01 S220: the QML debug server's Qt call and the start both programs make.
#[cfg(feature = "qt")]
pub mod qml_debug;
// 13 S157: the QML debug server in a running copy (the program's `--qml-debug-ready` and
// `qml.debug.start {now}`), over the start above.
#[cfg(feature = "qt")]
pub mod qml_debug_ready;
// 01 S220, 02 S155: the QML debug server's lines both programs write (Qt-free).
pub mod qml_debug_lines;

// 01 S218, 13 S133: the QML object census (core's `CensusSource` over Qt's object hooks).
#[cfg(feature = "qt")]
pub mod qml_census;

// 01 S216: the window walk (core's `WindowSource` over Qt).
#[cfg(feature = "qt")]
pub mod memory_walk;
