// SPDX-License-Identifier: GPL-3.0-only

//! `UpdateModel`: the Update window's model (01 S115-S118), the context property `updater`
//! in QML (`DialogUpdate.qml`, `Main.qml`, `main_commands.js`). Moved from
//! `gremlin/ui/update_model.py`; the rules are in [`crate::update`]. Python start-up code
//! makes it with `gremlin_ui.new_update_model` after installing the backend. The check and
//! the download run on worker threads (`gremlin_core::threads`) and their answers are queued
//! to the main thread.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_update.h");

        /// A new `UpdateModel` with no parent, made in C++; the caller owns it.
        #[cxx_name = "gremlin_ui_new_update_model"]
        fn new_update_model() -> *mut UpdateModel;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, state, READ, NOTIFY = changed)]
        #[qproperty(QString, error_text, READ, NOTIFY = changed)]
        #[qproperty(QString, current_version, READ, CONSTANT)]
        #[qproperty(QString, latest_version, READ, NOTIFY = changed)]
        #[qproperty(QString, release_page_url, READ, NOTIFY = changed)]
        #[qproperty(QString, failed_version, READ, NOTIFY = changed)]
        #[qproperty(QString, failed_log, READ, NOTIFY = changed)]
        #[qproperty(QString, install_kind, READ, CONSTANT)]
        #[qproperty(bool, can_install, READ, NOTIFY = changed)]
        #[qproperty(QString, release_notes, READ, NOTIFY = notes_changed)]
        #[qproperty(f64, progress, READ, NOTIFY = progress_changed)]
        type UpdateModel = super::UpdateModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut UpdateModel>);

        #[qsignal]
        fn progress_changed(self: Pin<&mut UpdateModel>);

        #[qsignal]
        fn notes_changed(self: Pin<&mut UpdateModel>);

        /// A newer release the user should hear about: QML opens the dialog.
        #[qsignal]
        fn offer_update(self: Pin<&mut UpdateModel>);

        /// The verified installer is ready: QML quits through the normal path.
        #[qsignal]
        fn install_requested(self: Pin<&mut UpdateModel>);

        /// Run once the main window is up: say so after an update, then check if the user
        /// wants start-up checks.
        #[qinvokable]
        fn startup(self: Pin<&mut UpdateModel>);

        #[qinvokable]
        fn check(self: Pin<&mut UpdateModel>, manual: bool);

        #[qinvokable]
        fn skip_version(self: &UpdateModel);

        #[qinvokable]
        fn open_release_page(self: &UpdateModel);

        #[qinvokable]
        fn download(self: Pin<&mut UpdateModel>);

        #[qinvokable]
        fn cancel(self: &UpdateModel);

        /// Try Again after a failed update: check, then download and install that version.
        #[qinvokable]
        fn retry_update(self: Pin<&mut UpdateModel>);

        /// Ask again to quit and install (after a cancelled quit).
        #[qinvokable]
        fn install(self: Pin<&mut UpdateModel>);

        /// The quit's choice: install the verified download when the program ends.
        #[qinvokable]
        fn set_install_on_exit(self: &UpdateModel, install: bool);
    }

    impl cxx_qt::Threading for UpdateModel {}
    impl cxx_qt::Initialize for UpdateModel {}
}

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use gremlin_core::updater::{CheckOutcome, TransferEnd};

use crate::update::{self, Begin, CheckJob, DownloadJob, DownloadStart, Effects, UpdateState};

/// Rust state behind `UpdateModel`: the rules' state and the values QML reads.
pub struct UpdateModelRust {
    st: UpdateState,
    cancel: Arc<AtomicBool>,
    state: QString,
    error_text: QString,
    current_version: QString,
    latest_version: QString,
    release_page_url: QString,
    failed_version: QString,
    failed_log: QString,
    install_kind: QString,
    can_install: bool,
    release_notes: QString,
    progress: f64,
}

impl Default for UpdateModelRust {
    fn default() -> Self {
        Self {
            st: UpdateState::new(String::new(), String::new()),
            cancel: Arc::new(AtomicBool::new(false)),
            state: QString::from("idle"),
            error_text: QString::default(),
            current_version: QString::default(),
            latest_version: QString::default(),
            release_page_url: QString::default(),
            failed_version: QString::default(),
            failed_log: QString::default(),
            install_kind: QString::default(),
            can_install: false,
            release_notes: QString::default(),
            progress: 0.0,
        }
    }
}

impl cxx_qt::Initialize for qobject::UpdateModel {
    fn initialize(mut self: Pin<&mut Self>) {
        update::reset_install();
        if let Some(backend) = update::backend() {
            let running = backend.running_version();
            let kind = backend.install_kind();
            let mut state = self.as_mut().rust_mut();
            state.current_version = QString::from(running.as_str());
            state.install_kind = QString::from(kind.as_str());
            state.st = UpdateState::new(running, kind);
        }
    }
}

/// Sets a mirror string; true when it changed.
fn set(field: &mut QString, value: &str) -> bool {
    if field.to_string() == value {
        return false;
    }
    *field = QString::from(value);
    true
}

impl qobject::UpdateModel {
    /// Copies the rules' state into what QML reads and emits what changed.
    fn sync(mut self: Pin<&mut Self>) {
        let (mut changed, mut notes, mut progress) = (false, false, false);
        {
            let mut rust = self.as_mut().rust_mut();
            let rust = &mut *rust;
            let st = &rust.st;
            // The control API's `updates.status` reads this copy from any thread.
            crate::update::publish_status(crate::update::StatusSnapshot {
                phase: st.phase.name().to_owned(),
                latest_version: st.latest_version(),
                can_install: st.can_install(),
                received: st.received,
                total: st
                    .release
                    .as_ref()
                    .and_then(|r| r.setup.as_ref())
                    .map_or(0, |setup| setup.size),
                failed_version: st.failed_version.clone(),
                error: st.error.clone(),
            });
            changed |= set(&mut rust.state, st.phase.name());
            changed |= set(&mut rust.error_text, &st.error);
            changed |= set(&mut rust.latest_version, &st.latest_version());
            changed |= set(&mut rust.release_page_url, &st.release_page_url());
            changed |= set(&mut rust.failed_version, &st.failed_version);
            changed |= set(&mut rust.failed_log, &st.failed_log);
            let can = st.can_install();
            if rust.can_install != can {
                rust.can_install = can;
                changed = true;
            }
            notes |= set(&mut rust.release_notes, &st.notes);
            let value = st.progress();
            if (rust.progress - value).abs() > f64::EPSILON {
                rust.progress = value;
                progress = true;
            }
        }
        if progress {
            self.as_mut().progress_changed();
        }
        if notes {
            self.as_mut().notes_changed();
        }
        if changed {
            self.as_mut().changed();
        }
    }

    /// Syncs, then does what a step asked for.
    fn apply(mut self: Pin<&mut Self>, effects: Effects) {
        self.as_mut().sync();
        if effects.download {
            self.as_mut().download();
        }
        if effects.install_requested {
            self.as_mut().install_requested();
        }
        if effects.offer {
            self.as_mut().offer_update();
        }
    }

    fn begin(mut self: Pin<&mut Self>, begin: Begin) {
        match begin {
            Begin::Nothing => {}
            Begin::Done(effects) => self.apply(effects),
            Begin::Run(job) => {
                self.as_mut().sync();
                self.run_check(job);
            }
        }
    }

    fn run_check(mut self: Pin<&mut Self>, job: CheckJob) {
        let Some(backend) = update::backend() else {
            return;
        };
        let handle = self.qt_thread();
        let started = gremlin_core::threads::start(
            "update-check",
            move || {
                let outcome = job.run(backend.as_ref());
                let _ = handle.queue(move |model| model.finish_check(outcome));
            },
            None,
        );
        if let Err(e) = started {
            self.as_mut().finish_check(CheckOutcome::Failed(format!(
                "Could not start the check: {e}"
            )));
        }
    }

    fn finish_check(mut self: Pin<&mut Self>, outcome: CheckOutcome) {
        let effects = self.as_mut().rust_mut().st.finish_check(outcome);
        self.apply(effects);
    }

    fn run_download(mut self: Pin<&mut Self>, job: DownloadJob) {
        let Some(backend) = update::backend() else {
            return;
        };
        let cancel = Arc::clone(&self.cancel);
        cancel.store(false, Ordering::SeqCst);
        let stop = Arc::clone(&cancel);
        let handle = self.qt_thread();
        let spare = job.clone();
        let started = gremlin_core::threads::start(
            "update-download",
            move || {
                let progress_handle = handle.clone();
                let progress: update::Progress = Arc::new(move |received| {
                    let _ = progress_handle.queue(move |model| model.on_progress(received));
                });
                let flag = Arc::clone(&cancel);
                let cancelled: update::Cancelled = Arc::new(move || flag.load(Ordering::SeqCst));
                let (end, matches) = job.run(backend.as_ref(), progress, cancelled);
                let _ = handle.queue(move |model| model.finish_download(&job, &end, matches));
            },
            Some(Box::new(move || stop.store(true, Ordering::SeqCst))),
        );
        if let Err(e) = started {
            let text = format!("The program couldn't start the download: {e}. Try again.");
            let effects = self.as_mut().rust_mut().st.finish_download(
                &spare,
                &TransferEnd::NetworkError(text),
                false,
            );
            self.apply(effects);
        }
    }

    fn on_progress(mut self: Pin<&mut Self>, received: u64) {
        self.as_mut().rust_mut().st.on_progress(received);
        self.sync();
    }

    fn finish_download(
        mut self: Pin<&mut Self>,
        job: &DownloadJob,
        end: &TransferEnd,
        matches: bool,
    ) {
        let effects = self
            .as_mut()
            .rust_mut()
            .st
            .finish_download(job, end, matches);
        self.apply(effects);
    }

    fn startup(mut self: Pin<&mut Self>) {
        let Some(backend) = update::backend() else {
            return;
        };
        let begin = self.as_mut().rust_mut().st.startup(backend.as_ref());
        self.begin(begin);
    }

    fn check(mut self: Pin<&mut Self>, manual: bool) {
        let Some(backend) = update::backend() else {
            return;
        };
        let begin = self
            .as_mut()
            .rust_mut()
            .st
            .begin_check(backend.as_ref(), manual);
        self.begin(begin);
    }

    fn skip_version(&self) {
        if let Some(backend) = update::backend() {
            self.st.skip_version(backend.as_ref());
        }
    }

    fn open_release_page(&self) {
        if let Some(backend) = update::backend() {
            self.st.open_release_page(backend.as_ref());
        }
    }

    fn download(mut self: Pin<&mut Self>) {
        let Some(backend) = update::backend() else {
            return;
        };
        match self.as_mut().rust_mut().st.begin_download(backend.as_ref()) {
            DownloadStart::Nothing => {}
            DownloadStart::Done(effects) => self.apply(effects),
            DownloadStart::Run(job) => {
                self.as_mut().sync();
                self.as_mut().progress_changed();
                self.run_download(job);
            }
        }
    }

    fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    fn retry_update(mut self: Pin<&mut Self>) {
        let Some(backend) = update::backend() else {
            return;
        };
        let begin = self.as_mut().rust_mut().st.retry_update(backend.as_ref());
        self.begin(begin);
    }

    fn install(mut self: Pin<&mut Self>) {
        let effects = self.as_mut().rust_mut().st.install_again();
        self.apply(effects);
    }

    fn set_install_on_exit(&self, install: bool) {
        update::set_install_on_exit(install);
    }
}

/// A new `UpdateModel` as a `QObject*` address, for `shiboken6.wrapInstance(ptr, QObject)`.
pub fn new_address() -> usize {
    qobject::new_update_model() as usize
}

/// Starts the verified installer after the program shut down (`main()`); false without a
/// backend, a verified download or the user's choice.
pub fn start_pending_install() -> bool {
    update::backend().is_some_and(|b| update::start_pending_install(b.as_ref()))
}
