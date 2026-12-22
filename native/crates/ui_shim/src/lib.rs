// SPDX-License-Identifier: GPL-3.0-only

//! C++ shim for Qt calls that cxx-qt-lib 0.10 does not bind (the "unbound" classes of
//! `claude/plans/rust-port-screen-order.md` section 4). Everything here is behind the
//! `qt` feature; without it the crate is empty and needs no Qt.
//!
//! Objects and engines cross as pointer-sized integers (`usize`), the form `shiboken6` gave
//! (`getCppPointer`). The caller must pass pointers it got from Qt; the C++
//! side checks the object's class with `qobject_cast` and reports a null or wrong-class
//! object as `false`.

#[cfg(feature = "qt")]
mod ffi;

// J1-A: the program's Qt application (QApplication, names, font, event loop, tear-down, the
// message handler behind qt.log).
#[cfg(feature = "qt")]
pub mod app_ffi;

#[cfg(feature = "qt")]
pub use ffi::shim::{qt_version, set_context_property};

// Stage J1 group H: the Device Mapping Editor's Qt picture work (gap H23-QT-PICTURES).
#[cfg(feature = "qt")]
pub mod pictures_ffi;

// The control API's window tools (13 S38-S45, D-RUST-J-WINDOW-TOOLS).
#[cfg(feature = "qt")]
pub mod window_tools_ffi;

// The QML debug server (01 S220): its one Qt call, before the first QQmlEngine.
#[cfg(feature = "qt")]
pub mod qml_debug_ffi;

// 13 S157: the QML debug server in a running copy (--qml-debug-ready, qml.debug.start {now}).
#[cfg(feature = "qt")]
pub mod qml_debug_ready_ffi;
