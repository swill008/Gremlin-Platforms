// SPDX-License-Identifier: GPL-3.0-only

//! `Diagnostics`: Help > Save Diagnostics... and the Debug tab's button (01 S132; moved from
//! `gremlin/ui/diagnostics.py`, the same name, `Diagnostics {}` in `DialogSaveDiagnostics.qml`,
//! `import Gremlin.Backend`). The rules are [`crate::diagnostics_window::Diagnostics`]: the
//! collect runs on the calling (Qt) thread, the zip is written on a `gremlin_core::threads`
//! worker ("Save diagnostics") and `saved(ok, message)` comes back on the Qt thread. If the
//! window closed while the zip was written, the result is dropped (Python caught the
//! RuntimeError of the deleted object the same way).
//!
//! Stays Python's until stage J, behind [`DiagnosticsBackend`]: `gremlin.diagnostics` (what
//! a zip holds, where the Desktop is, the failure text) and `gremlin.ui.util.to_local_path`.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("gremlin_ui_live_log.h");
        #[cxx_name = "gremlin_ui_file_url"]
        fn file_url(path: &QString) -> QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, busy, READ = get_busy, NOTIFY = busy_changed)]
        #[qproperty(QString, message, READ = get_message, NOTIFY = busy_changed)]
        #[qproperty(QString, desktop_url, READ = get_desktop_url, CONSTANT)]
        type Diagnostics = super::DiagnosticsRust;

        fn get_busy(self: &Diagnostics) -> bool;
        fn get_message(self: &Diagnostics) -> QString;
        fn get_desktop_url(self: &Diagnostics) -> QString;

        #[qsignal]
        fn busy_changed(self: Pin<&mut Diagnostics>);

        /// Done, on the Qt thread: ok, and where the zip went or why it failed.
        #[qsignal]
        fn saved(self: Pin<&mut Diagnostics>, ok: bool, message: QString);

        /// The suggested zip on the Desktop.
        #[qinvokable]
        fn default_file_url(self: &Diagnostics) -> QString;

        /// Starts writing the zip at `url`; false, starting nothing, while one is being
        /// written.
        #[qinvokable]
        fn save_async(self: Pin<&mut Diagnostics>, url: &QString, include_profile: bool) -> bool;
    }

    impl cxx_qt::Threading for Diagnostics {}
    impl cxx_qt::Initialize for Diagnostics {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::diagnostics_window::{self as rules, DiagnosticsEnv, Event};

pub use crate::diagnostics_window::{DiagnosticsBackend, Plan};

static BACKEND: Mutex<Option<Arc<dyn DiagnosticsBackend>>> = Mutex::new(None);

/// Installs the Python side; replaces an earlier one.
pub fn set_backend(backend: Arc<dyn DiagnosticsBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

fn backend() -> Option<Arc<dyn DiagnosticsBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// TEMP (TMP-56): removed at J3 (the switch); the hook, `set_worker_starter` and its one caller.
/// How the worker thread is started: the program's own thread list by default; the hybrid
/// lists it in Python's `gremlin.threads` too (`python::start_tracked`, set when the Python
/// backends are installed).
pub type WorkerStarter = fn(&str, Box<dyn FnOnce() + Send>) -> Result<(), String>;

static STARTER: Mutex<Option<WorkerStarter>> = Mutex::new(None);

/// Replaces how the worker is started (the hybrid's Python-listed thread).
pub fn set_worker_starter(starter: Option<WorkerStarter>) {
    *STARTER.lock().unwrap_or_else(|e| e.into_inner()) = starter;
}

fn start_worker(name: &str, body: Box<dyn FnOnce() + Send>) -> Result<(), String> {
    let starter = *STARTER.lock().unwrap_or_else(|e| e.into_inner());
    match starter {
        Some(start) => start(name, body),
        None => gremlin_core::threads::start(name, body, None)
            .map(|_| ())
            .map_err(|e| e.to_string()),
    }
}

/// The rules' environment for one model: the backend, the plan collected for it, and the way
/// back to its thread.
struct ModelEnv {
    backend: Arc<dyn DiagnosticsBackend>,
    plan: Mutex<Option<Plan>>,
    handle: cxx_qt::CxxQtThread<qobject::Diagnostics>,
}

impl DiagnosticsEnv for ModelEnv {
    fn to_local_path(&self, url: &str) -> String {
        self.backend.to_local_path(url)
    }

    fn collect(&self, include_profile: bool) -> bool {
        let plan = self.backend.collect(include_profile);
        let ok = plan.is_some();
        *self.plan.lock().unwrap_or_else(|e| e.into_inner()) = plan;
        ok
    }

    fn failure_text(&self, dest: &str) -> String {
        self.backend.failure_text(dest)
    }

    fn start_save(&self, dest: &str) -> bool {
        let Some(plan) = self.plan.lock().unwrap_or_else(|e| e.into_inner()).take() else {
            return false;
        };
        let backend = self.backend.clone();
        let handle = self.handle.clone();
        let dest = dest.to_string();
        // Listed in Python's gremlin.threads as Python's threads.start listed it.
        let started = start_worker(
            "Save diagnostics",
            Box::new(move || {
                // Writes the zip; touches no window or profile.
                let Some((ok, message)) = backend.save(plan, &dest) else {
                    return;
                };
                // The window closed while it ran: nobody to tell.
                let _ = handle.queue(move |model| model.finish(ok, &message));
            }),
        );
        match started {
            Ok(()) => true,
            Err(e) => {
                self.backend.log_start_failed(&e);
                false
            }
        }
    }

    fn log_error(&self, text: &str) {
        log::error!("Diagnostics: {text}");
    }
}

/// Rust state behind `Diagnostics`.
#[derive(Default)]
pub struct DiagnosticsRust {
    st: Option<rules::Diagnostics>,
}

impl cxx_qt::Initialize for qobject::Diagnostics {
    fn initialize(mut self: Pin<&mut Self>) {
        let Some(backend) = backend() else {
            return;
        };
        let env = ModelEnv {
            backend,
            plan: Mutex::new(None),
            handle: self.qt_thread(),
        };
        self.as_mut().rust_mut().st = Some(rules::Diagnostics::new(Arc::new(env)));
    }
}

impl qobject::Diagnostics {
    fn get_busy(&self) -> bool {
        self.st.as_ref().is_some_and(|st| st.busy())
    }

    fn get_message(&self) -> QString {
        QString::from(self.st.as_ref().map_or("", |st| st.message()))
    }

    fn get_desktop_url(&self) -> QString {
        let folder = backend().map(|b| b.desktop_folder()).unwrap_or_default();
        qobject::file_url(&QString::from(folder.as_str()))
    }

    fn default_file_url(&self) -> QString {
        let file = backend().map(|b| b.default_file()).unwrap_or_default();
        qobject::file_url(&QString::from(file.as_str()))
    }

    fn save_async(mut self: Pin<&mut Self>, url: &QString, include_profile: bool) -> bool {
        let url = url.to_string();
        let started = match self.as_mut().rust_mut().st.as_mut() {
            Some(st) => st.save_async(&url, include_profile),
            None => return false,
        };
        self.deliver();
        started
    }

    fn finish(mut self: Pin<&mut Self>, ok: bool, message: &str) {
        if let Some(st) = self.as_mut().rust_mut().st.as_mut() {
            st.finish(ok, message);
        }
        self.deliver();
    }

    /// Emits what the step did, in Python's order.
    fn deliver(mut self: Pin<&mut Self>) {
        let events = match self.as_mut().rust_mut().st.as_mut() {
            Some(st) => st.take_events(),
            None => return,
        };
        for event in events {
            match event {
                Event::BusyChanged => self.as_mut().busy_changed(),
                Event::Saved { ok, message } => {
                    self.as_mut().saved(ok, QString::from(message.as_str()))
                }
            }
        }
    }
}
