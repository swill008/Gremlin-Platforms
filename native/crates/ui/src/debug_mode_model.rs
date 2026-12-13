// SPDX-License-Identifier: GPL-3.0-only

//! `DebugMode`: whether red debug mode is on (01 S125; moved from `gremlin/ui/debug_mode.py`,
//! the same name, `DebugMode {}` in `DebugFrame.qml`, `import Gremlin.Backend`). The rule is
//! [`crate::diagnostics_window::debug_mode_active`]; what it reads stays Python's behind
//! [`DebugModeEnv`] (installed by `gremlin.ui.rust_install.install_live_log`).
//!
//! `GremlinUiNotifier` carries Python's change notices to the models: `trace.on_change`
//! (`gremlin_ui.trace_changed()`), and the log feed's listener and the log level notifier
//! (`gremlin_ui.debug_mode_changed()`). The models follow it through Qt connections
//! (`src/live_log.cpp`), so a notice on the Qt thread reaches them at once and one from
//! another thread is queued to it, as Python's `_Signals` connections did.
//!
//! Not here: adding `DebugFrame.qml` to every window (`debug_mode._Installer`, its 1500 ms scan)
//! and `hidden_frames` are `ui_shim/src/debug_frame.cpp` and `include/gremlin_debug_frame.h`
//! (installed by `app/src/shell/program.rs`).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("gremlin_ui_live_log.h");

        #[cxx_name = "gremlin_ui_follow_debug_mode"]
        fn follow_debug_mode(model: Pin<&mut DebugMode>);
        #[cxx_name = "gremlin_ui_notify_trace"]
        fn notify_trace();
        #[cxx_name = "gremlin_ui_notify_debug_mode"]
        fn notify_debug_mode();
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, active, READ = get_active, NOTIFY = active_changed)]
        type DebugMode = super::DebugModeRust;

        fn get_active(self: &DebugMode) -> bool;

        #[qsignal]
        fn active_changed(self: Pin<&mut DebugMode>);

        /// Python's change notices, on the Qt thread's object (see the module text).
        #[qobject]
        type GremlinUiNotifier = super::NotifierRust;

        #[qsignal]
        fn trace_changed(self: Pin<&mut GremlinUiNotifier>);

        #[qsignal]
        fn debug_mode_changed(self: Pin<&mut GremlinUiNotifier>);
    }

    impl cxx_qt::Initialize for DebugMode {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use crate::diagnostics_window::{debug_mode_active, DebugModeEnv};

static BACKEND: Mutex<Option<Arc<dyn DebugModeEnv>>> = Mutex::new(None);

/// Installs what red debug mode reads; replaces an earlier one.
pub fn set_backend(backend: Arc<dyn DebugModeEnv>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

fn backend() -> Option<Arc<dyn DebugModeEnv>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The trace owner told a change (`trace.on_change`; any thread).
pub fn trace_changed() {
    qobject::notify_trace();
}

/// The Live log feed started or stopped, or the Diagnostic logs level changed (any thread).
pub fn debug_mode_changed() {
    qobject::notify_debug_mode();
}

/// Rust state behind `DebugMode` (none: `active` is read each time).
#[derive(Default)]
pub struct DebugModeRust {}

/// Rust state behind `GremlinUiNotifier` (none).
#[derive(Default)]
pub struct NotifierRust {}

impl cxx_qt::Initialize for qobject::DebugMode {
    fn initialize(self: Pin<&mut Self>) {
        qobject::follow_debug_mode(self);
    }
}

impl qobject::DebugMode {
    fn get_active(&self) -> bool {
        // No backend (never in the app): read as off.
        backend().is_some_and(|env| debug_mode_active(env.as_ref()))
    }
}
