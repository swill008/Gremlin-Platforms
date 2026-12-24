// SPDX-License-Identifier: GPL-3.0-only

//! `Diagnostics`: Help > Save Diagnostics... and the Debug tab's button (01 S132; the same name,
//! `Diagnostics {}` in `DialogSaveDiagnostics.qml`,
//! `import Gremlin.Backend`). The rules are [`crate::diagnostics_window::Diagnostics`]: the Qt
//! thread takes only what it alone may read, and a `gremlin_core::threads` worker ("Save
//! diagnostics") gathers every selected part (Running now last), then ends a trace-first save's
//! countdown, and checks and writes the zip, its progress shown in the privacy box while it
//! gathers and checks (01 S212, S213, S240, S254); `saved(ok, message)` comes back on the Qt
//! thread. If the
//! window closed while the zip was written, the result is dropped (the deleted object's
//! error is caught).
//!
//! The file tree (01 S251) shows at once with the parts, and their files follow from a worker
//! ("Diagnostics list"); the privacy check (01 S240, S252) runs after it on its own worker
//! ("Diagnostics check"), one at a time, telling its progress; the description is checked too,
//! once the typing pauses. Show Zip File (01 S253) opens File Explorer at the zip the last save
//! wrote.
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
        #[qproperty(bool, can_show_zip, READ = get_can_show_zip, NOTIFY = busy_changed)]
        #[qproperty(QString, desktop_url, READ = get_desktop_url, CONSTANT)]
        #[qproperty(QString, tree_json, READ = get_tree_json, NOTIFY = tree_changed)]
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
        fn get_can_show_zip(self: &Diagnostics) -> bool;
        fn get_desktop_url(self: &Diagnostics) -> QString;
        fn get_tree_json(self: &Diagnostics) -> QString;
        fn get_total_text(self: &Diagnostics) -> QString;
        fn get_can_save(self: &Diagnostics) -> bool;
        fn get_trace_first(self: &Diagnostics) -> bool;
        fn get_minutes(self: &Diagnostics) -> i32;
        fn get_counting(self: &Diagnostics) -> bool;
        fn get_countdown_text(self: &Diagnostics) -> QString;
        fn get_preview_json(self: &Diagnostics) -> QString;

        #[qsignal]
        fn busy_changed(self: Pin<&mut Diagnostics>);

        /// A selection, the minutes, the total or the countdown changed.
        #[qsignal]
        fn choice_changed(self: Pin<&mut Diagnostics>);

        /// The file tree changed: its files arrived, a selection, the sort or a fold (01 S251).
        #[qsignal]
        fn tree_changed(self: Pin<&mut Diagnostics>);

        /// The privacy check (01 S240, S252) was asked for again, moved on or arrived.
        #[qsignal]
        fn preview_changed(self: Pin<&mut Diagnostics>);

        /// Done, on the Qt thread: ok, and where the zip went or why it failed.
        #[qsignal]
        fn saved(self: Pin<&mut Diagnostics>, ok: bool, message: QString);

        /// The suggested zip on the Desktop.
        #[qinvokable]
        fn default_file_url(self: &Diagnostics) -> QString;

        /// Selects or clears every file of a part (01 S251).
        #[qinvokable]
        fn select_part(self: Pin<&mut Diagnostics>, part: &QString, on: bool);

        /// Selects or clears one file of a part.
        #[qinvokable]
        fn select_file(self: Pin<&mut Diagnostics>, part: &QString, name: &QString, on: bool);

        /// **Suggested**, **All** or **None**: `which` is "suggested", "all" or "none".
        #[qinvokable]
        fn select_set(self: Pin<&mut Diagnostics>, which: &QString);

        /// A click on a heading ("Name", "Type", "Date" or "Size").
        #[qinvokable]
        fn sort_by(self: Pin<&mut Diagnostics>, column: &QString);

        /// Opens or folds a part's files.
        #[qinvokable]
        fn set_open(self: Pin<&mut Diagnostics>, part: &QString, open: bool);

        /// The text of "Please describe your issue here" (01 S253).
        #[qinvokable]
        fn set_description(self: Pin<&mut Diagnostics>, text: &QString);

        /// Show Zip File: File Explorer with the saved zip selected (01 S253).
        #[qinvokable]
        fn show_zip_file(self: &Diagnostics);

        /// The tick "Trace for N minutes first, then save" (01 S213).
        #[qinvokable]
        fn set_trace_first(self: Pin<&mut Diagnostics>, on: bool);

        /// The minutes box's text; a bad entry keeps the old number.
        #[qinvokable]
        fn set_minutes(self: Pin<&mut Diagnostics>, text: &QString);

        /// Writes the selected files to `url`: at once, or, with "Trace for", after the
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

use crate::diagnostics_window::choice::{Choice, TraceHold};
use crate::diagnostics_window::description::Description;
use crate::diagnostics_window::preview::{Preview, Previews, Progress};
use crate::diagnostics_window::tree::{Column, Listing, Tree};
use crate::diagnostics_window::{self as rules, DiagnosticsEnv, Event, Held, Saved, Selection};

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

/// The rules' environment for one model: the backend, the plan collected for it, a
/// trace-first save's tracing, and the way back to its thread.
struct ModelEnv {
    backend: Arc<dyn DiagnosticsBackend>,
    plan: Mutex<Option<Plan>>,
    /// A countdown that reached zero: tracing as it set it, until its save has read Running now
    /// (01 S213, S254).
    countdown: Mutex<Option<TraceHold>>,
    handle: cxx_qt::CxxQtThread<qobject::Diagnostics>,
}

/// Tells a worker's check progress on the model's thread through `deliver`: when the file
/// changes, or every 1% ([`Told`]).
fn progress_teller(
    handle: cxx_qt::CxxQtThread<qobject::Diagnostics>,
    deliver: fn(Pin<&mut qobject::Diagnostics>, Progress),
) -> impl Fn(u64, u64, &str) + Sync {
    let told = Mutex::new((Told::default(), handle));
    move |done: u64, total: u64, file: &str| {
        let mut told = told.lock().unwrap_or_else(|e| e.into_inner());
        if told.0.worth_telling(done, total, file) {
            let progress = Progress {
                done,
                total,
                file: file.to_owned(),
            };
            let _ = told.1.queue(move |model| deliver(model, progress));
        }
    }
}

impl DiagnosticsEnv for ModelEnv {
    fn to_local_path(&self, url: &str) -> String {
        self.backend.to_local_path(url)
    }

    fn collect(&self, selection: &Selection) -> bool {
        let plan = self.backend.collect_parts(selection);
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
        // A trace-first save: tracing stays as the countdown set it until Running now is read
        // (if the worker doesn't start, it goes back here, with the closure).
        let hold = self
            .countdown
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let backend = self.backend.clone();
        let handle = self.handle.clone();
        let dest = dest.to_string();
        let started = start_worker(
            "Save diagnostics",
            Box::new(move || {
                // Gathers every part (Running now last), ends the countdown, checks the zip and
                // writes it; what the window's thread owns is read through bounded hops.
                let tell = progress_teller(handle.clone(), |model, p| model.save_progress(p));
                let read = Box::new(move || drop(hold));
                // Always told, a panic included (the dialog is never left busy); the window
                // closed while it ran: nobody to tell.
                crate::diagnostics_window::run_save(
                    backend.as_ref(),
                    plan,
                    &dest,
                    read,
                    &tell,
                    |saved| {
                        let _ = handle.queue(move |model| model.finish(saved));
                    },
                );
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
    /// The parts and their files (01 S251).
    tree: Option<Tree>,
    /// "Please describe your issue here" and its typing pause (01 S253).
    description: Description,
    /// The privacy check of the selected files (01 S240, S252).
    previews: Previews,
    /// What the file list kept for the checks (the parts a selection can't change); dropped
    /// with the window.
    held: Held,
    /// The rules' environment, for a trace-first save's tracing ([`ModelEnv::countdown`]).
    env: Option<Arc<ModelEnv>>,
    /// The 1 s repeating timer of a countdown (`gremlin_core::threads`).
    timer: Option<gremlin_core::threads::TimerHandle>,
}

impl Drop for DiagnosticsRust {
    fn drop(&mut self) {
        // The window went away mid-countdown: no more ticks; `Choice` puts tracing back (the
        // description's pause stops with its `Description`).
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
        self.as_mut().rust_mut().choice = Some(Choice::new());
        // The parts show at once; their files are listed off this thread (01 S252).
        self.as_mut().rust_mut().tree = Some(Tree::waiting(backend.parts()));
        let (first, job) = (backend.list_first(), backend.list());
        let handle = self.qt_thread();
        let started = start_worker(
            "Diagnostics list",
            Box::new(move || {
                // The quick listing at once, then the complete one with the slow reads; always
                // told, a panic included (the tree is never left waiting).
                rules::run_listing(first, job, |listing| {
                    let _ = handle.queue(move |model| model.listing_arrived(listing));
                });
            }),
        );
        let env = Arc::new(ModelEnv {
            backend,
            plan: Mutex::new(None),
            countdown: Mutex::new(None),
            handle: self.qt_thread(),
        });
        self.as_mut().rust_mut().env = Some(Arc::clone(&env));
        self.as_mut().rust_mut().st = Some(rules::Diagnostics::new(env));
        // The list worker didn't start: the tree would show "..." forever, so say why.
        if let Err(why) = started {
            log::error!("Diagnostics: list worker not started");
            self.listing_arrived(Listing::failure(&format!(
                "The files couldn't be listed: {why}."
            )));
        }
    }
}

impl qobject::Diagnostics {
    fn get_busy(&self) -> bool {
        self.st.as_ref().is_some_and(|st| st.busy())
    }

    fn get_message(&self) -> QString {
        QString::from(self.st.as_ref().map_or("", |st| st.message()))
    }

    fn get_can_show_zip(&self) -> bool {
        self.st.as_ref().is_some_and(|st| st.saved_path().is_some())
    }

    fn show_zip_file(&self) {
        let saved = self.st.as_ref().and_then(|st| st.saved_path());
        if let (Some(backend), Some(path)) = (backend(), saved) {
            backend.show_file(path);
        }
    }

    fn get_desktop_url(&self) -> QString {
        let folder = backend().map(|b| b.desktop_folder()).unwrap_or_default();
        qobject::file_url(&QString::from(folder.as_str()))
    }

    fn default_file_url(&self) -> QString {
        let file = backend().map(|b| b.default_file()).unwrap_or_default();
        qobject::file_url(&QString::from(file.as_str()))
    }

    fn get_tree_json(&self) -> QString {
        QString::from(
            self.tree
                .as_ref()
                .map_or("{}".into(), Tree::to_json)
                .as_str(),
        )
    }

    fn get_total_text(&self) -> QString {
        QString::from(
            self.tree
                .as_ref()
                .map_or(String::new(), Tree::total_text)
                .as_str(),
        )
    }

    /// Save… works with a file besides the report selected and no countdown running.
    fn get_can_save(&self) -> bool {
        self.tree.as_ref().is_some_and(Tree::can_save) && !self.get_counting()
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

    /// The files arrived: the tree opens on Suggested and the privacy check starts.
    fn listing_arrived(mut self: Pin<&mut Self>, mut listing: Listing) {
        let (failed, complete) = (listing.failed.clone(), listing.pending.is_empty());
        if failed.is_none() {
            self.as_mut().rust_mut().held = std::mem::take(&mut listing.held);
        }
        if let Some(tree) = self.as_mut().rust_mut().tree.as_mut() {
            // A failed listing leaves the tree as it is (its parts, no files).
            tree.set_listing(listing);
        }
        self.as_mut().tree_changed();
        self.as_mut().choice_changed();
        if let Some(why) = &failed {
            if let Some(st) = self.as_mut().rust_mut().st.as_mut() {
                st.note_problem(why);
            }
            self.as_mut().deliver();
        }
        // The privacy check runs after the list (01 S252), once the whole list is in (or when
        // it failed: the check then says why in its own box).
        if complete {
            self.request_check();
        }
    }

    /// Changes the tree; a change of selection starts the check again (only what is new is
    /// read, 01 S252).
    fn change_tree(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Tree)) {
        let moved = {
            let mut rust = self.as_mut().rust_mut();
            let Some(tree) = rust.tree.as_mut() else {
                return;
            };
            let before = tree.selected();
            change(tree);
            tree.selected() != before
        };
        self.as_mut().tree_changed();
        self.as_mut().choice_changed();
        if moved {
            self.request_check();
        }
    }

    fn select_part(self: Pin<&mut Self>, part: &QString, on: bool) {
        let part = part.to_string();
        self.change_tree(|tree| {
            tree.select_part(&part, on);
        });
    }

    fn select_file(self: Pin<&mut Self>, part: &QString, name: &QString, on: bool) {
        let (part, name) = (part.to_string(), name.to_string());
        self.change_tree(|tree| {
            tree.select_file(&part, &name, on);
        });
    }

    fn select_set(self: Pin<&mut Self>, which: &QString) {
        let which = which.to_string();
        self.change_tree(|tree| match which.as_str() {
            "suggested" => tree.select_suggested(),
            "all" => tree.select_all(),
            "none" => tree.select_none(),
            _ => {}
        });
    }

    fn sort_by(self: Pin<&mut Self>, column: &QString) {
        let column = Column::from_label(&column.to_string());
        self.change_tree(|tree| {
            if let Some(column) = column {
                tree.sort_by(column);
            }
        });
    }

    fn set_open(self: Pin<&mut Self>, part: &QString, open: bool) {
        let part = part.to_string();
        self.change_tree(|tree| {
            tree.set_open(&part, open);
        });
    }

    /// The description changed: kept at once (a save takes it as it is), and checked once the
    /// typing pauses ([`Description`]; README.txt holds it, 01 S240, S253).
    fn set_description(mut self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        let handle = self.qt_thread();
        self.as_mut().rust_mut().description.set(&text, move || {
            let _ = handle.queue(|model| model.description_settled());
        });
    }

    /// The typing paused: the check runs again with the description (after the file list).
    fn description_settled(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().description.settled();
        if self.tree.as_ref().is_some_and(Tree::listed) {
            self.request_check();
        }
    }

    /// The selection changed (or the files arrived): the privacy check is worked out again, off
    /// this thread, one at a time (01 S240, S252).
    fn request_check(mut self: Pin<&mut Self>) {
        let start = self.as_mut().rust_mut().previews.request();
        self.as_mut().preview_changed();
        if start {
            self.start_check();
        }
    }

    fn start_check(mut self: Pin<&mut Self>) {
        let (Some(backend), Some(selection)) = (backend(), self.selection()) else {
            self.as_mut()
                .rust_mut()
                .previews
                .failed("the program gave the dialog nothing to check");
            self.preview_changed();
            return;
        };
        // Made here (it reads the window state on this thread); run on the worker.
        let job = backend.check(&selection, &self.held);
        let handle = self.qt_thread();
        let started = start_worker(
            "Diagnostics check",
            Box::new(move || {
                let tell = progress_teller(handle.clone(), |model, p| model.check_progress(p));
                // Always told, a panic included (the spinner never runs for good); the window
                // closed meanwhile: nobody to show it to.
                rules::run_check(job, &tell, |preview| {
                    let _ = handle.queue(move |model| model.check_arrived(preview));
                });
            }),
        );
        if started.is_err() {
            self.as_mut()
                .rust_mut()
                .previews
                .failed("its worker couldn't start");
            self.preview_changed();
        }
    }

    fn check_progress(mut self: Pin<&mut Self>, progress: Progress) {
        self.as_mut().rust_mut().previews.progress(progress);
        self.preview_changed();
    }

    /// How far a save's check of its zip is (01 S240, S252).
    fn save_progress(mut self: Pin<&mut Self>, progress: Progress) {
        self.as_mut().rust_mut().previews.save_progress(progress);
        self.preview_changed();
    }

    fn check_arrived(mut self: Pin<&mut Self>, preview: Preview) {
        if self.as_mut().rust_mut().previews.arrived(preview) {
            // The selection changed while it was worked out.
            self.start_check();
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

    /// What the zip holds now ([`Selection::of`]): the selected files and the description;
    /// while a countdown runs, the trace it records (01 S213).
    fn selection(&self) -> Option<Selection> {
        self.tree
            .as_ref()
            .map(|tree| Selection::of(tree, self.description.text(), self.choice.as_ref()))
    }

    fn save_async(mut self: Pin<&mut Self>, url: &QString) -> bool {
        let url = url.to_string();
        if !self.get_can_save() {
            return false;
        }
        let Some(selection) = self.selection() else {
            return false;
        };
        if !self.choice.as_ref().is_some_and(|c| c.trace_first()) {
            return self.write_now(&url, &selection);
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
        // The selection and description as they are now (the person may have changed them
        // during the countdown), with the trace written since it started. The countdown stops,
        // but tracing stays as it set it until the save worker has read Running now (01 S213,
        // S254).
        let selection = self.selection().unwrap_or_default();
        let hold = self
            .as_mut()
            .rust_mut()
            .choice
            .as_mut()
            .and_then(Choice::hold_tracing);
        let env = self.env.clone();
        if let Some(env) = &env {
            *env.countdown.lock().unwrap_or_else(|e| e.into_inner()) = hold;
        }
        self.as_mut().write_now(&dest, &selection);
        // No save took it (the collect failed, or the worker didn't start): tracing goes back.
        if let Some(env) = &env {
            drop(
                env.countdown
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take(),
            );
        }
        self.choice_changed();
    }

    fn write_now(mut self: Pin<&mut Self>, url: &str, selection: &Selection) -> bool {
        let started = match self.as_mut().rust_mut().st.as_mut() {
            Some(st) => st.save_async(url, selection),
            None => return false,
        };
        if started {
            // The save gathers the parts, then checks the zip it writes: the box shows its
            // progress from now on (01 S212, S240, S252).
            self.as_mut().rust_mut().previews.save_started();
            self.as_mut().preview_changed();
        }
        self.deliver();
        started
    }

    /// The save's result, back on this thread: its check of the zip shows in the box (unless the
    /// selection changed meanwhile), and the result line says what it found (01 S213, S240).
    fn finish(mut self: Pin<&mut Self>, saved: Saved) {
        let start = self.as_mut().rust_mut().previews.saved(&saved);
        self.as_mut().preview_changed();
        if start {
            self.as_mut().start_check();
        }
        if let Some(st) = self.as_mut().rust_mut().st.as_mut() {
            st.finish_saved(&saved);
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

/// How often a check's progress goes to the window: when the file changes, or every 1% of the
/// bytes, so a big log doesn't flood the window's thread.
#[derive(Default)]
struct Told {
    file: String,
    done: u64,
}

impl Told {
    fn worth_telling(&mut self, done: u64, total: u64, file: &str) -> bool {
        let step = (total / 100).max(1);
        if file != self.file || done >= self.done + step || done == total {
            self.file = file.to_owned();
            self.done = done;
            return true;
        }
        false
    }
}
