// SPDX-License-Identifier: GPL-3.0-only

//! `Diagnostics`: Help > Save Diagnostics... and the Debug tab's button (01 S132; the same name,
//! `Diagnostics {}` in `DialogSaveDiagnostics.qml`,
//! `import Gremlin.Backend`). The rules are [`crate::diagnostics_window::Diagnostics`]: the
//! collect runs on the calling (Qt) thread, the zip is written on a `gremlin_core::threads`
//! worker ("Save diagnostics") and `saved(ok, message)` comes back on the Qt thread. If the
//! window closed while the zip was written, the result is dropped (the deleted object's
//! error is caught).
//!
//! Behind [`DiagnosticsBackend`] (the program's owners implement it): what a zip holds,
//! where the Desktop is, the failure text, and the local path of a picked URL.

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
        #[qproperty(QString, parts_json, READ = get_parts_json, NOTIFY = choice_changed)]
        #[qproperty(QString, total_text, READ = get_total_text, NOTIFY = choice_changed)]
        #[qproperty(bool, can_save, READ = get_can_save, NOTIFY = choice_changed)]
        #[qproperty(bool, trace_first, READ = get_trace_first, NOTIFY = choice_changed)]
        #[qproperty(i32, minutes, READ = get_minutes, NOTIFY = choice_changed)]
        #[qproperty(bool, counting, READ = get_counting, NOTIFY = choice_changed)]
        #[qproperty(QString, countdown_text, READ = get_countdown_text, NOTIFY = choice_changed)]
        #[qproperty(QString, preview_json, READ = get_preview_json, NOTIFY = preview_changed)]
        type Diagnostics = super::DiagnosticsRust;

        fn get_busy(self: &Diagnostics) -> bool;
        fn get_message(self: &Diagnostics) -> QString;
        fn get_desktop_url(self: &Diagnostics) -> QString;
        fn get_parts_json(self: &Diagnostics) -> QString;
        fn get_total_text(self: &Diagnostics) -> QString;
        fn get_can_save(self: &Diagnostics) -> bool;
        fn get_trace_first(self: &Diagnostics) -> bool;
        fn get_minutes(self: &Diagnostics) -> i32;
        fn get_counting(self: &Diagnostics) -> bool;
        fn get_countdown_text(self: &Diagnostics) -> QString;
        fn get_preview_json(self: &Diagnostics) -> QString;

        #[qsignal]
        fn busy_changed(self: Pin<&mut Diagnostics>);

        /// A tick, the minutes, the total or the countdown changed.
        #[qsignal]
        fn choice_changed(self: Pin<&mut Diagnostics>);

        /// The file list and the privacy check (01 S240) were asked for again or arrived.
        #[qsignal]
        fn preview_changed(self: Pin<&mut Diagnostics>);

        /// Done, on the Qt thread: ok, and where the zip went or why it failed.
        #[qsignal]
        fn saved(self: Pin<&mut Diagnostics>, ok: bool, message: QString);

        /// The suggested zip on the Desktop.
        #[qinvokable]
        fn default_file_url(self: &Diagnostics) -> QString;

        /// Ticks or unticks one part of the list (01 S212).
        #[qinvokable]
        fn set_ticked(self: Pin<&mut Diagnostics>, id: &QString, on: bool);

        /// The tick "Trace for N minutes first, then save" (01 S213).
        #[qinvokable]
        fn set_trace_first(self: Pin<&mut Diagnostics>, on: bool);

        /// The minutes box's text; a bad entry keeps the old number.
        #[qinvokable]
        fn set_minutes(self: Pin<&mut Diagnostics>, text: &QString);

        /// Writes the ticked parts to `url`: at once, or, with the trace tick, after the
        /// countdown. False, starting nothing, while one is being written or counted.
        #[qinvokable]
        fn save_async(self: Pin<&mut Diagnostics>, url: &QString) -> bool;

        /// Close during the countdown: stops it and puts tracing back as it was.
        #[qinvokable]
        fn stop_countdown(self: Pin<&mut Diagnostics>);

        /// One second of the countdown (the program's repeating timer queues this).
        #[qinvokable]
        fn countdown_tick(self: Pin<&mut Diagnostics>);
    }

    impl cxx_qt::Threading for Diagnostics {}
    impl cxx_qt::Initialize for Diagnostics {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::diagnostics_window::choice::Choice;
use crate::diagnostics_window::preview::{Preview, Previews};
use crate::diagnostics_window::{self as rules, DiagnosticsEnv, Event};

pub use crate::diagnostics_window::{DiagnosticsBackend, Plan};

static BACKEND: Mutex<Option<Arc<dyn DiagnosticsBackend>>> = Mutex::new(None);

/// Installs the program's side; replaces an earlier one.
pub fn set_backend(backend: Arc<dyn DiagnosticsBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend (the control API's `support.bundle` writes the same zip); `None`
/// before the program installs one.
pub fn installed_backend() -> Option<Arc<dyn DiagnosticsBackend>> {
    backend()
}

fn backend() -> Option<Arc<dyn DiagnosticsBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn start_worker(name: &str, body: Box<dyn FnOnce() + Send>) -> Result<(), String> {
    gremlin_core::threads::start(name, body, None)
        .map(|_| ())
        .map_err(|e| e.to_string())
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

    fn collect(&self, ticked: &[String]) -> bool {
        let plan = self.backend.collect_parts(ticked);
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
    choice: Option<Choice>,
    /// The file list and the privacy check of the ticked parts (01 S240).
    previews: Previews,
    /// The 1 s repeating timer of a countdown (`gremlin_core::threads`).
    timer: Option<gremlin_core::threads::TimerHandle>,
}

impl Drop for DiagnosticsRust {
    fn drop(&mut self) {
        // The window went away mid-countdown: no more ticks; `Choice` puts tracing back.
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
    }
}

impl cxx_qt::Initialize for qobject::Diagnostics {
    fn initialize(mut self: Pin<&mut Self>) {
        let Some(backend) = backend() else {
            return;
        };
        self.as_mut().rust_mut().choice = Some(Choice::unsized_parts(backend.parts()));
        // The sizes build the device exports: worked out off this thread, shown on arrival.
        let sized = backend.clone();
        let handle = self.qt_thread();
        let _ = start_worker(
            "Diagnostics sizes",
            Box::new(move || {
                let sizes = sized.sizes();
                let _ = handle.queue(move |model| model.sizes_arrived(&sizes));
            }),
        );
        let env = ModelEnv {
            backend,
            plan: Mutex::new(None),
            handle: self.qt_thread(),
        };
        self.as_mut().rust_mut().st = Some(rules::Diagnostics::new(Arc::new(env)));
        self.as_mut().request_preview();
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

    fn get_parts_json(&self) -> QString {
        QString::from(
            self.choice
                .as_ref()
                .map_or("[]".into(), |c| c.parts_json())
                .as_str(),
        )
    }

    fn get_total_text(&self) -> QString {
        QString::from(
            self.choice
                .as_ref()
                .map_or(String::new(), |c| c.total_text())
                .as_str(),
        )
    }

    fn get_can_save(&self) -> bool {
        self.choice.as_ref().is_some_and(|c| c.can_save())
    }

    fn get_trace_first(&self) -> bool {
        self.choice.as_ref().is_some_and(|c| c.trace_first())
    }

    fn get_minutes(&self) -> i32 {
        self.choice.as_ref().map_or(2, |c| c.minutes() as i32)
    }

    fn get_counting(&self) -> bool {
        self.choice.as_ref().is_some_and(|c| c.counting())
    }

    fn get_countdown_text(&self) -> QString {
        QString::from(
            self.choice
                .as_ref()
                .map_or(String::new(), |c| c.countdown_text())
                .as_str(),
        )
    }

    fn get_preview_json(&self) -> QString {
        QString::from(self.previews.to_json().as_str())
    }

    fn set_ticked(mut self: Pin<&mut Self>, id: &QString, on: bool) {
        let id = id.to_string();
        if let Some(c) = self.as_mut().rust_mut().choice.as_mut() {
            c.set_ticked(&id, on);
        }
        self.as_mut().choice_changed();
        self.request_preview();
    }

    /// The ticks changed (or the window opened): the file list and the privacy check are
    /// worked out again, off this thread, one at a time (01 S240).
    fn request_preview(mut self: Pin<&mut Self>) {
        let start = self.as_mut().rust_mut().previews.request();
        self.as_mut().preview_changed();
        if start {
            self.start_preview();
        }
    }

    fn start_preview(mut self: Pin<&mut Self>) {
        let ticked = self.choice.as_ref().map(|c| c.ticked_ids());
        let (Some(backend), Some(ticked)) = (backend(), ticked) else {
            self.as_mut().rust_mut().previews.failed();
            return;
        };
        // Made here (it reads the window state on this thread); run on the worker.
        let job = backend.preview(&ticked);
        let handle = self.qt_thread();
        let started = start_worker(
            "Diagnostics preview",
            Box::new(move || {
                let preview = job();
                // The window closed meanwhile: nobody to show it to.
                let _ = handle.queue(move |model| model.preview_arrived(preview));
            }),
        );
        if started.is_err() {
            self.as_mut().rust_mut().previews.failed();
            self.preview_changed();
        }
    }

    fn preview_arrived(mut self: Pin<&mut Self>, preview: Preview) {
        if self.as_mut().rust_mut().previews.arrived(preview) {
            // The ticks changed while it was worked out.
            self.start_preview();
        } else {
            self.preview_changed();
        }
    }

    fn set_trace_first(mut self: Pin<&mut Self>, on: bool) {
        if let Some(c) = self.as_mut().rust_mut().choice.as_mut() {
            c.set_trace_first(on);
        }
        self.choice_changed();
    }

    fn set_minutes(mut self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        if let Some(c) = self.as_mut().rust_mut().choice.as_mut() {
            c.set_minutes(&text);
        }
        self.choice_changed();
    }

    fn save_async(mut self: Pin<&mut Self>, url: &QString) -> bool {
        let url = url.to_string();
        let Some(ticked) = self.choice.as_ref().map(|c| c.ticked_ids()) else {
            return false;
        };
        if self.choice.as_ref().is_some_and(|c| c.counting()) {
            return false;
        }
        if !self.choice.as_ref().is_some_and(|c| c.trace_first()) {
            return self.write_now(&url, &ticked);
        }
        // Trace first: the file is chosen now; tracing starts; the zip is written when the
        // countdown reaches zero.
        let Some(backend) = backend() else {
            return false;
        };
        if self.get_busy() {
            return false;
        }
        let control = backend.trace();
        if let Some(c) = self.as_mut().rust_mut().choice.as_mut() {
            c.begin_countdown(&control, &url);
        }
        let handle = self.qt_thread();
        let period = std::time::Duration::from_secs(1);
        let started = gremlin_core::threads::repeat(
            "Diagnostics countdown",
            period,
            Arc::new(move || {
                let _ = handle.queue(|model| model.countdown_tick());
            }),
        );
        match started {
            Ok(timer) => self.as_mut().rust_mut().timer = Some(timer),
            Err(e) => {
                backend.log_start_failed(&e.to_string());
                if let Some(c) = self.as_mut().rust_mut().choice.as_mut() {
                    c.end_countdown();
                }
                self.as_mut().choice_changed();
                return false;
            }
        }
        self.choice_changed();
        true
    }

    fn stop_countdown(mut self: Pin<&mut Self>) {
        if let Some(timer) = self.as_mut().rust_mut().timer.take() {
            timer.cancel();
        }
        if let Some(c) = self.as_mut().rust_mut().choice.as_mut() {
            c.end_countdown();
        }
        self.choice_changed();
    }

    fn countdown_tick(mut self: Pin<&mut Self>) {
        let done = self
            .as_mut()
            .rust_mut()
            .choice
            .as_mut()
            .and_then(|c| c.tick());
        let Some(dest) = done else {
            self.choice_changed();
            return;
        };
        if let Some(timer) = self.as_mut().rust_mut().timer.take() {
            timer.cancel();
        }
        let ticked = self
            .choice
            .as_ref()
            .map(|c| c.ticked_ids())
            .unwrap_or_default();
        // The zip is collected (the trace is read) before tracing goes back.
        self.as_mut().write_now(&dest, &ticked);
        if let Some(c) = self.as_mut().rust_mut().choice.as_mut() {
            c.end_countdown();
        }
        self.choice_changed();
    }

    fn write_now(mut self: Pin<&mut Self>, url: &str, ticked: &[String]) -> bool {
        let started = match self.as_mut().rust_mut().st.as_mut() {
            Some(st) => st.save_async(url, ticked),
            None => return false,
        };
        self.deliver();
        started
    }

    fn sizes_arrived(mut self: Pin<&mut Self>, sizes: &[(String, u64)]) {
        if let Some(c) = self.as_mut().rust_mut().choice.as_mut() {
            c.set_sizes(sizes);
        }
        self.choice_changed();
    }

    fn finish(mut self: Pin<&mut Self>, ok: bool, message: &str) {
        if let Some(st) = self.as_mut().rust_mut().st.as_mut() {
            st.finish(ok, message);
        }
        self.deliver();
    }

    /// Emits what the step did, in order.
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
