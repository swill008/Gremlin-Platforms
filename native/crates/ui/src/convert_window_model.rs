// SPDX-License-Identifier: GPL-3.0-only

//! `ConvertFiles` and `ConvertGate`: the window **Update your files for the Binding Flow
//! Editor** (16 S277-S301, S303, S304; `ConvertFiles {}` in `ConvertFilesWindow.qml`,
//! `ConvertGate {}` in `MainConvert.qml`, `import Gremlin.Backend`). The rules are
//! [`crate::convert_window::ConvertFiles`]; the files, the zip, the Recycle Bin and File Explorer
//! are the installed [`ConvertEnv`]. The Qt thread never touches the files in the window: the scan, the run and
//! the delete are jobs on a worker (the start's gate scans once on the start thread, to know
//! whether to open the window at all) ([`rules::start`]) and what each did comes back to this thread
//! ([`rules::ConvertFiles::apply`]), the progress file by file.
//!
//! `ConvertGate` is how the program opens the window by itself: at a start with files to update
//! (01 S263) and for the start that waits in the tray (01 S264). It makes no window; `MainConvert.qml`
//! hears its two signals.
//!
//! ONE-TIME (OT-8): removed with the converter when the user says so.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, phase, READ = get_phase, NOTIFY = changed)]
        #[qproperty(QString, intro_text, READ = get_intro_text, NOTIFY = changed)]
        #[qproperty(QString, zip_prompt, READ = get_zip_prompt, NOTIFY = changed)]
        #[qproperty(QString, check_step_text, READ = get_check_step_text, NOTIFY = changed)]
        #[qproperty(QString, history_note, READ = get_history_note, NOTIFY = changed)]
        #[qproperty(QString, elsewhere_note, READ = get_elsewhere_note, NOTIFY = changed)]
        #[qproperty(QString, files_json, READ = get_files_json, NOTIFY = changed)]
        #[qproperty(QString, zip_path, READ = get_zip_path, NOTIFY = changed)]
        #[qproperty(QString, zip_problem, READ = get_zip_problem, NOTIFY = changed)]
        #[qproperty(bool, can_convert, READ = get_can_convert, NOTIFY = changed)]
        #[qproperty(QString, progress_text, READ = get_progress_text, NOTIFY = changed)]
        #[qproperty(QString, report_json, READ = get_report_json, NOTIFY = changed)]
        #[qproperty(QString, cleanup_json, READ = get_cleanup_json, NOTIFY = changed)]
        #[qproperty(bool, can_close, READ = get_can_close, NOTIFY = changed)]
        #[qproperty(bool, closing, READ = get_closing, NOTIFY = changed)]
        #[qproperty(bool, ran, READ = get_ran, NOTIFY = changed)]
        #[qproperty(bool, converted_all, READ = get_converted_all, NOTIFY = changed)]
        type ConvertFiles = super::ConvertFilesRust;

        fn get_phase(self: &ConvertFiles) -> QString;
        fn get_intro_text(self: &ConvertFiles) -> QString;
        fn get_zip_prompt(self: &ConvertFiles) -> QString;
        fn get_check_step_text(self: &ConvertFiles) -> QString;
        fn get_history_note(self: &ConvertFiles) -> QString;
        fn get_elsewhere_note(self: &ConvertFiles) -> QString;
        fn get_files_json(self: &ConvertFiles) -> QString;
        fn get_zip_path(self: &ConvertFiles) -> QString;
        fn get_zip_problem(self: &ConvertFiles) -> QString;
        fn get_can_convert(self: &ConvertFiles) -> bool;
        fn get_progress_text(self: &ConvertFiles) -> QString;
        fn get_report_json(self: &ConvertFiles) -> QString;
        fn get_cleanup_json(self: &ConvertFiles) -> QString;
        fn get_can_close(self: &ConvertFiles) -> bool;
        fn get_closing(self: &ConvertFiles) -> bool;
        fn get_ran(self: &ConvertFiles) -> bool;
        fn get_converted_all(self: &ConvertFiles) -> bool;

        /// The state, a path box or a job's answer changed.
        #[qsignal]
        fn changed(self: Pin<&mut ConvertFiles>);

        /// Lists the files: every old file (`path` empty, 16 S277) or the one a person opened
        /// (16 S303). The window calls it once, when it has loaded.
        #[qinvokable]
        fn open_for(self: Pin<&mut ConvertFiles>, path: &QString);

        /// **Choose…** (a path from the Save dialog) or the path box: the zip's place.
        #[qinvokable]
        fn choose_zip(self: Pin<&mut ConvertFiles>, path: &QString);

        /// **Save Zip and Convert**: "" when it started, else the window's own line (16 S284,
        /// S285).
        #[qinvokable]
        fn save_zip_and_convert(self: Pin<&mut ConvertFiles>) -> QString;

        /// **Not Now**; false while converting (16 S294).
        #[qinvokable]
        fn not_now(self: Pin<&mut ConvertFiles>) -> bool;

        /// **Show Zip File**.
        #[qinvokable]
        fn show_zip_file(self: &ConvertFiles) -> bool;

        /// **Delete Old Files…**: the second question as JSON `{title, text, action}`; "" when no
        /// clean-up is offered (16 S299).
        #[qinvokable]
        fn delete_question(self: Pin<&mut ConvertFiles>) -> QString;

        /// **Cancel** at the second question.
        #[qinvokable]
        fn cancel_delete(self: Pin<&mut ConvertFiles>);

        /// **Delete**, after the question: "" when the folder is on its way to the Recycle Bin,
        /// else the line saying why not.
        #[qinvokable]
        fn delete_old_files(self: Pin<&mut ConvertFiles>) -> QString;

        /// **Keep Them**.
        #[qinvokable]
        fn keep_them(self: Pin<&mut ConvertFiles>) -> bool;

        /// The window closed (QML calls it once): the program goes on with its start.
        #[qinvokable]
        fn window_closed(self: &ConvertFiles);
    }

    impl cxx_qt::Initialize for ConvertFiles {}
    impl cxx_qt::Threading for ConvertFiles {}

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ConvertGate = super::ConvertGateRust;

        /// Open the window now; `path` is "" for every old file, else the one file (16 S303).
        #[qsignal]
        fn open_requested(self: Pin<&mut ConvertGate>, path: &QString);

        /// A start in the tray or minimized: open the window when the main window is opened
        /// (16 S281).
        #[qsignal]
        fn wait_requested(self: Pin<&mut ConvertGate>);
    }

    impl cxx_qt::Initialize for ConvertGate {}
    impl cxx_qt::Threading for ConvertGate {}
}

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::convert_window::{self as rules, ConvertEnv, Job};

static BACKEND: Mutex<Option<Arc<dyn ConvertEnv>>> = Mutex::new(None);

/// Installs the program's side; replaces an earlier one.
pub fn set_backend(backend: Arc<dyn ConvertEnv>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

fn backend() -> Option<Arc<dyn ConvertEnv>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Rust state behind `ConvertFiles`: no window state without an installed backend.
#[derive(Default)]
pub struct ConvertFilesRust {
    window: Option<rules::ConvertFiles>,
}

impl cxx_qt::Initialize for qobject::ConvertFiles {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(backend) = backend() {
            self.as_mut().rust_mut().window = Some(rules::ConvertFiles::new(backend));
        }
    }
}

fn qs(text: &str) -> QString {
    QString::from(text)
}

fn json_text(value: &serde_json::Value) -> QString {
    if value.is_null() {
        qs("")
    } else {
        qs(&value.to_string())
    }
}

impl qobject::ConvertFiles {
    fn read<T: Default>(&self, f: impl FnOnce(&rules::ConvertFiles) -> T) -> T {
        self.window.as_ref().map(f).unwrap_or_default()
    }

    /// Runs a change and tells the window.
    fn step<T: Default>(
        mut self: Pin<&mut Self>,
        f: impl FnOnce(&mut rules::ConvertFiles) -> T,
    ) -> T {
        let out = self
            .as_mut()
            .rust_mut()
            .window
            .as_mut()
            .map(f)
            .unwrap_or_default();
        self.changed();
        out
    }

    /// Starts `job` on a worker; what it did comes back to [`Self::job_done`] on this thread.
    /// False when the worker didn't start.
    fn run_job(mut self: Pin<&mut Self>, job: Job) -> bool {
        let Some(env) = self.window.as_ref().map(rules::ConvertFiles::env) else {
            return false;
        };
        let (for_progress, for_done) = (self.qt_thread(), self.qt_thread());
        let started = rules::start(
            env,
            job,
            move |progress| {
                // The window may have closed meanwhile; then there is nothing to tell.
                let _ = for_progress.queue(move |model| model.step(|w| w.progress(progress)));
            },
            move |done| {
                let _ = for_done.queue(move |model| model.step(|w| w.apply(done)));
            },
        );
        if let Err(why) = started {
            log::error!("Update files: worker not started: {why}");
            self.as_mut().step(|w| w.not_started(&why));
            return false;
        }
        self.changed();
        true
    }

    fn get_phase(&self) -> QString {
        qs(self.read(|w| w.phase().word()))
    }

    fn get_intro_text(&self) -> QString {
        qs(rules::INTRO)
    }

    fn get_zip_prompt(&self) -> QString {
        qs(rules::ZIP_PROMPT)
    }

    fn get_check_step_text(&self) -> QString {
        qs(rules::CHECK_STEP)
    }

    fn get_history_note(&self) -> QString {
        qs(rules::HISTORY_NOTE)
    }

    fn get_elsewhere_note(&self) -> QString {
        qs(self.read(|w| w.elsewhere_note()))
    }

    fn get_files_json(&self) -> QString {
        qs(&self
            .window
            .as_ref()
            .map_or("[]".to_owned(), |w| w.files_json().to_string()))
    }

    fn get_zip_path(&self) -> QString {
        qs(&self.read(|w| w.zip().to_owned()))
    }

    fn get_zip_problem(&self) -> QString {
        qs(&self.read(|w| w.zip_problem().to_owned()))
    }

    fn get_can_convert(&self) -> bool {
        self.read(rules::ConvertFiles::can_convert)
    }

    fn get_progress_text(&self) -> QString {
        qs(&self.read(rules::ConvertFiles::progress_text))
    }

    fn get_report_json(&self) -> QString {
        json_text(&self.read(rules::ConvertFiles::report_json))
    }

    fn get_cleanup_json(&self) -> QString {
        json_text(&self.read(rules::ConvertFiles::cleanup_json))
    }

    fn get_can_close(&self) -> bool {
        self.window
            .as_ref()
            .is_none_or(rules::ConvertFiles::can_close)
    }

    fn get_closing(&self) -> bool {
        self.read(rules::ConvertFiles::closing)
    }

    fn get_ran(&self) -> bool {
        self.read(rules::ConvertFiles::ran)
    }

    fn get_converted_all(&self) -> bool {
        self.read(rules::ConvertFiles::converted_all)
    }

    fn open_for(mut self: Pin<&mut Self>, path: &QString) {
        let path = path.to_string();
        let only = (!path.is_empty()).then(|| PathBuf::from(path));
        let job = self
            .as_mut()
            .rust_mut()
            .window
            .as_mut()
            .and_then(|w| w.open_for(only));
        if let Some(job) = job {
            self.run_job(job);
        }
    }

    fn choose_zip(self: Pin<&mut Self>, path: &QString) {
        let path = path.to_string();
        self.step(|w| w.choose_zip(&path));
    }

    fn save_zip_and_convert(mut self: Pin<&mut Self>) -> QString {
        let started = self
            .as_mut()
            .rust_mut()
            .window
            .as_mut()
            .map(rules::ConvertFiles::save_zip_and_convert);
        match started {
            Some(Ok(job)) => {
                self.run_job(job);
                qs("")
            }
            Some(Err(line)) => qs(&line),
            None => qs("The window has nothing to convert."),
        }
    }

    fn not_now(self: Pin<&mut Self>) -> bool {
        self.step(rules::ConvertFiles::not_now)
    }

    fn show_zip_file(&self) -> bool {
        self.read(rules::ConvertFiles::show_zip_file)
    }

    fn delete_question(self: Pin<&mut Self>) -> QString {
        let question = self.step(rules::ConvertFiles::delete_question);
        match question {
            Some(question) => qs(&question.to_string()),
            None => qs(""),
        }
    }

    fn delete_old_files(mut self: Pin<&mut Self>) -> QString {
        let started = self
            .as_mut()
            .rust_mut()
            .window
            .as_mut()
            .map(rules::ConvertFiles::delete_old_files);
        match started {
            Some(Ok(job)) => {
                self.run_job(job);
                qs("")
            }
            Some(Err(line)) => qs(&line),
            None => qs("The window has nothing to delete."),
        }
    }

    fn cancel_delete(self: Pin<&mut Self>) {
        self.step(rules::ConvertFiles::cancel_delete);
    }

    fn keep_them(self: Pin<&mut Self>) -> bool {
        self.step(rules::ConvertFiles::keep_them)
    }

    fn window_closed(&self) {
        self.read(|w| w.closed());
    }
}

/// Rust state behind `ConvertGate`: nothing; the handle to the object is kept below.
#[derive(Default)]
pub struct ConvertGateRust;

/// The one gate the main window made (`MainConvert.qml`); the program asks it to open the window.
static GATE: Mutex<Option<CxxQtThread<qobject::ConvertGate>>> = Mutex::new(None);

impl cxx_qt::Initialize for qobject::ConvertGate {
    fn initialize(self: Pin<&mut Self>) {
        *GATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(self.qt_thread());
    }
}

fn gate() -> Option<CxxQtThread<qobject::ConvertGate>> {
    GATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Asks the main window to open the update window now: `only` None for every old file (01 S263),
/// else the one file (16 S303). False when the main window has no gate (nothing was asked).
pub fn request_open(only: Option<&str>) -> bool {
    let path = only.unwrap_or_default().to_owned();
    gate().is_some_and(|gate| {
        gate.queue(move |model| model.open_requested(&QString::from(&path)))
            .is_ok()
    })
}

/// Asks the main window to open the update window when the person opens the main window
/// (01 S264). False when the main window has no gate.
pub fn request_wait() -> bool {
    gate().is_some_and(|gate| gate.queue(|model| model.wait_requested()).is_ok())
}
