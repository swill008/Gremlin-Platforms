// SPDX-License-Identifier: GPL-3.0-only

//! `LogFiles`: Debug › Log Files… (01 S250; `LogFiles {}` in `WindowLogFiles.qml`,
//! `import Gremlin.Backend`). The rules are [`crate::log_files_window::LogFiles`]; the files,
//! the Recycle Bin and File Explorer are the installed [`LogFilesEnv`]
//! ([`crate::backends::log_files`]). The Qt thread never touches the files: the listing (at
//! open and Refresh), Clear and Empty are jobs on a worker ([`rules::start`]), and what each
//! did comes back to this thread ([`rules::LogFiles::apply`]). While one is out, Clear and
//! Empty wait.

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
        #[qproperty(QString, list_json, READ = get_list_json, NOTIFY = changed)]
        #[qproperty(QString, files_json, READ = get_files_json, NOTIFY = changed)]
        #[qproperty(QString, heading_text, READ = get_heading_text, NOTIFY = changed)]
        #[qproperty(QString, summary_text, READ = get_summary_text, NOTIFY = changed)]
        #[qproperty(QString, clear_text, READ = get_clear_text, NOTIFY = changed)]
        #[qproperty(QString, clear_all_text, READ = get_clear_all_text, NOTIFY = changed)]
        #[qproperty(bool, can_clear, READ = get_can_clear, NOTIFY = changed)]
        #[qproperty(bool, can_clear_all, READ = get_can_clear_all, NOTIFY = changed)]
        #[qproperty(bool, is_suggested, READ = get_is_suggested, NOTIFY = changed)]
        #[qproperty(QString, sort_column, READ = get_sort_column, NOTIFY = changed)]
        #[qproperty(bool, sort_descending, READ = get_sort_descending, NOTIFY = changed)]
        #[qproperty(QString, message, READ = get_message, NOTIFY = changed)]
        #[qproperty(bool, message_failed, READ = get_message_failed, NOTIFY = changed)]
        type LogFiles = super::LogFilesRust;

        fn get_list_json(self: &LogFiles) -> QString;
        fn get_files_json(self: &LogFiles) -> QString;
        fn get_heading_text(self: &LogFiles) -> QString;
        fn get_summary_text(self: &LogFiles) -> QString;
        fn get_clear_text(self: &LogFiles) -> QString;
        fn get_clear_all_text(self: &LogFiles) -> QString;
        fn get_can_clear(self: &LogFiles) -> bool;
        fn get_can_clear_all(self: &LogFiles) -> bool;
        fn get_is_suggested(self: &LogFiles) -> bool;
        fn get_sort_column(self: &LogFiles) -> QString;
        fn get_sort_descending(self: &LogFiles) -> bool;
        fn get_message(self: &LogFiles) -> QString;
        fn get_message_failed(self: &LogFiles) -> bool;

        /// The files, the selection, the sort or the last message changed.
        #[qsignal]
        fn changed(self: Pin<&mut LogFiles>);

        /// Lists the files again.
        #[qinvokable]
        fn refresh(self: Pin<&mut LogFiles>);

        /// Suggested: the older copies.
        #[qinvokable]
        fn select_suggested(self: Pin<&mut LogFiles>);

        #[qinvokable]
        fn select_all(self: Pin<&mut LogFiles>);

        #[qinvokable]
        fn select_none(self: Pin<&mut LogFiles>);

        /// One file's checkbox, by the row's key; false for a row that can't be selected.
        #[qinvokable]
        fn set_selected(self: Pin<&mut LogFiles>, key: &QString, on: bool) -> bool;

        /// A group's checkbox, by its key or title; false for a group that can't be selected.
        #[qinvokable]
        fn set_group_selected(self: Pin<&mut LogFiles>, group: &QString, on: bool) -> bool;

        /// Folds or unfolds a group; false for no such group.
        #[qinvokable]
        fn toggle_group(self: Pin<&mut LogFiles>, group: &QString) -> bool;

        /// A click on a heading (Name, Type, Date or Size).
        #[qinvokable]
        fn sort_by(self: Pin<&mut LogFiles>, column: &QString) -> bool;

        /// The shared question before Clear N Logs (`all` false) or Clear All Logs: JSON
        /// `{title, text, note, action}`.
        #[qinvokable]
        fn clear_question(self: &LogFiles, all: bool) -> QString;

        /// The shared question before Empty, as JSON; "" for a row that isn't a log in use.
        #[qinvokable]
        fn empty_question(self: &LogFiles, key: &QString) -> QString;

        /// Clear N Logs, after the question: the selected files go to the Recycle Bin.
        #[qinvokable]
        fn clear_selected(self: Pin<&mut LogFiles>);

        /// Clear All Logs, after the question.
        #[qinvokable]
        fn clear_all(self: Pin<&mut LogFiles>);

        /// Empty, after the question: a log in use is emptied in place (on a worker); false for
        /// a row that isn't a log in use, or while the files are being read or cleared.
        #[qinvokable]
        fn empty_log(self: Pin<&mut LogFiles>, key: &QString) -> bool;

        /// Show: File Explorer with the row's file selected.
        #[qinvokable]
        fn show_file(self: &LogFiles, key: &QString) -> bool;

        /// Open Logs Folder.
        #[qinvokable]
        fn open_folder(self: &LogFiles);
    }

    impl cxx_qt::Initialize for LogFiles {}
    impl cxx_qt::Threading for LogFiles {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::log_files_window::{self as rules, Column, Group, Job, LogFilesEnv};

static BACKEND: Mutex<Option<Arc<dyn LogFilesEnv>>> = Mutex::new(None);

/// Installs the program's side; replaces an earlier one.
pub fn set_backend(backend: Arc<dyn LogFilesEnv>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

fn backend() -> Option<Arc<dyn LogFilesEnv>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Rust state behind `LogFiles`: no list without an installed backend.
#[derive(Default)]
pub struct LogFilesRust {
    list: Option<rules::LogFiles>,
}

impl cxx_qt::Initialize for qobject::LogFiles {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(backend) = backend() {
            // The window shows at once; its files are listed off this thread.
            let (list, job) = rules::LogFiles::opened(backend);
            self.as_mut().rust_mut().list = Some(list);
            self.run_job(Some(job));
        }
    }
}

fn qs(text: &str) -> QString {
    QString::from(text)
}

impl qobject::LogFiles {
    fn read<T: Default>(&self, f: impl FnOnce(&rules::LogFiles) -> T) -> T {
        self.list.as_ref().map(f).unwrap_or_default()
    }

    /// Starts `job` on a worker; what it did comes back to [`Self::job_done`] on this thread.
    /// False when there is no job (none was due, or one is out).
    fn run_job(mut self: Pin<&mut Self>, job: Option<Job>) -> bool {
        let (Some(job), Some(env)) = (job, self.list.as_ref().map(rules::LogFiles::env)) else {
            return false;
        };
        let handle = self.qt_thread();
        let started = rules::start(env, job, move |done| {
            // The window may have closed meanwhile; then there is nothing to tell.
            let _ = handle.queue(move |model| model.job_done(done));
        });
        if let Err(why) = started {
            log::error!("Log Files: worker not started: {why}");
            self.as_mut().step(|l| l.not_started(&why));
            return false;
        }
        self.changed();
        true
    }

    fn job_done(self: Pin<&mut Self>, done: rules::Done) {
        self.step(|l| l.apply(done));
    }

    /// The job a change plans, started.
    fn plan(mut self: Pin<&mut Self>, f: impl FnOnce(&mut rules::LogFiles) -> Option<Job>) -> bool {
        let job = self.as_mut().rust_mut().list.as_mut().and_then(f);
        self.run_job(job)
    }

    /// Runs a change and tells the window.
    fn step<T: Default>(mut self: Pin<&mut Self>, f: impl FnOnce(&mut rules::LogFiles) -> T) -> T {
        let out = self
            .as_mut()
            .rust_mut()
            .list
            .as_mut()
            .map(f)
            .unwrap_or_default();
        self.changed();
        out
    }

    fn get_list_json(&self) -> QString {
        qs(&self
            .list
            .as_ref()
            .map_or("[]".to_owned(), |l| l.list_json().to_string()))
    }

    fn get_files_json(&self) -> QString {
        qs(&self
            .list
            .as_ref()
            .map_or("[]".to_owned(), |l| l.files_json().to_string()))
    }

    fn get_heading_text(&self) -> QString {
        qs(&self.read(rules::LogFiles::heading_text))
    }

    fn get_summary_text(&self) -> QString {
        qs(&self.read(rules::LogFiles::summary_text))
    }

    fn get_clear_text(&self) -> QString {
        qs(&self.read(rules::LogFiles::clear_text))
    }

    fn get_clear_all_text(&self) -> QString {
        qs(&self.read(rules::LogFiles::clear_all_text))
    }

    fn get_can_clear(&self) -> bool {
        self.read(rules::LogFiles::can_clear)
    }

    fn get_can_clear_all(&self) -> bool {
        self.read(rules::LogFiles::can_clear_all)
    }

    fn get_is_suggested(&self) -> bool {
        self.read(rules::LogFiles::is_suggested)
    }

    fn get_sort_column(&self) -> QString {
        qs(self.read(|l| l.sort().0.title()))
    }

    fn get_sort_descending(&self) -> bool {
        self.read(|l| l.sort().1)
    }

    fn get_message(&self) -> QString {
        qs(&self.read(|l| l.message().0.to_owned()))
    }

    fn get_message_failed(&self) -> bool {
        self.read(|l| l.message().1)
    }

    fn refresh(self: Pin<&mut Self>) {
        self.plan(rules::LogFiles::refresh);
    }

    fn select_suggested(self: Pin<&mut Self>) {
        self.step(rules::LogFiles::select_suggested);
    }

    fn select_all(self: Pin<&mut Self>) {
        self.step(rules::LogFiles::select_all);
    }

    fn select_none(self: Pin<&mut Self>) {
        self.step(rules::LogFiles::select_none);
    }

    fn set_selected(self: Pin<&mut Self>, key: &QString, on: bool) -> bool {
        let key = key.to_string();
        self.step(|l| l.set_selected(&key, on))
    }

    fn set_group_selected(self: Pin<&mut Self>, group: &QString, on: bool) -> bool {
        let Some(group) = Group::named(&group.to_string()) else {
            return false;
        };
        self.step(|l| l.set_group_selected(group, on))
    }

    fn toggle_group(self: Pin<&mut Self>, group: &QString) -> bool {
        let Some(group) = Group::named(&group.to_string()) else {
            return false;
        };
        self.step(|l| {
            l.toggle_open(group);
            true
        })
    }

    fn sort_by(self: Pin<&mut Self>, column: &QString) -> bool {
        let Some(column) = Column::named(&column.to_string()) else {
            return false;
        };
        self.step(|l| {
            l.sort_by(column);
            true
        })
    }

    fn clear_question(&self, all: bool) -> QString {
        qs(&self.read(|l| l.clear_question(all).to_string()))
    }

    fn empty_question(&self, key: &QString) -> QString {
        let key = key.to_string();
        qs(&self.read(|l| {
            l.empty_question(&key)
                .map(|q| q.to_string())
                .unwrap_or_default()
        }))
    }

    fn clear_selected(self: Pin<&mut Self>) {
        self.plan(rules::LogFiles::clear_selected);
    }

    fn clear_all(self: Pin<&mut Self>) {
        self.plan(rules::LogFiles::clear_all);
    }

    fn empty_log(self: Pin<&mut Self>, key: &QString) -> bool {
        let key = key.to_string();
        self.plan(|l| l.empty(&key))
    }

    fn show_file(&self, key: &QString) -> bool {
        let key = key.to_string();
        self.read(|l| l.show(&key))
    }

    fn open_folder(&self) {
        self.read(rules::LogFiles::open_folder);
    }
}
