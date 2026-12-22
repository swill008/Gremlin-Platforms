// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader's Config, Debug and Input Monitor tabs (01 S125):
//! `LiveLog`, `DebugLog` and `InputMonitor`,
//! made by `DialogLiveLog.qml` (`import Gremlin.Backend`). The rules are
//! [`crate::live_log_window`]; the files, settings, log feed and Input Monitor capture stay
//! the program's behind [`LogEnv`] and [`MonitorEnv`] (the live log backend).
//! The window's 400 ms refresh timer stays in the QML.
//!
//! Each step's [`Event`]s are delivered in order, a signal repeated in one step only once
//! ([`rules::signals_once`]: each `changed` redraws the whole view). Live's new rows, and a
//! log file's when it only grew, go straight into the Debug view's document (`attachView`):
//! the rows are inserted after its end (after a new block when rows were there) and the
//! oldest blocks removed, before `appended` is emitted. While the view holds its redraws
//! (`holdView`: text selected, or its tab not shown) a file's rows redraw it instead.
//! The document is held weakly; once its view has gone, Live redraws through `changed`
//! instead (a `textDocument()` on the deleted view would raise out of the slot).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("gremlin_ui_live_log.h");
        type GremlinDocHandle;

        #[cxx_name = "gremlin_ui_doc_handle"]
        fn doc_handle(document: &QVariant) -> UniquePtr<GremlinDocHandle>;
        #[cxx_name = "gremlin_ui_doc_available"]
        fn doc_available(handle: &GremlinDocHandle) -> bool;
        #[cxx_name = "gremlin_ui_doc_append"]
        fn doc_append(handle: &GremlinDocHandle, had: bool, html: &QString);
        #[cxx_name = "gremlin_ui_doc_drop"]
        fn doc_drop(handle: &GremlinDocHandle, count: i32);
        #[cxx_name = "gremlin_ui_set_clipboard"]
        fn set_clipboard_raw(text: &QString);
        #[cxx_name = "gremlin_ui_open_local"]
        fn open_local_raw(path: &QString);
        #[cxx_name = "gremlin_ui_local_file"]
        fn local_file(url: &QString) -> QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, text, READ = get_text, NOTIFY = text_changed)]
        #[qproperty(QString, path, READ = get_path, CONSTANT)]
        type LiveLog = super::LiveLogRust;

        fn get_text(self: &LiveLog) -> QString;
        fn get_path(self: &LiveLog) -> QString;

        #[qsignal]
        fn text_changed(self: Pin<&mut LiveLog>);

        #[qinvokable]
        fn refresh(self: Pin<&mut LiveLog>);
        #[qinvokable]
        fn clear(self: Pin<&mut LiveLog>);
        #[qinvokable]
        fn copy_all(self: &LiveLog);

        #[qobject]
        #[qml_element]
        #[qproperty(QString, file, READ = get_file, WRITE = set_file, NOTIFY = changed)]
        #[qproperty(QString, level, READ = get_level, WRITE = set_level, NOTIFY = changed)]
        #[qproperty(QString, find, READ = get_find, WRITE = set_find, NOTIFY = changed)]
        #[qproperty(QString, warning_color, READ = get_warning_color, WRITE = set_warning_color, NOTIFY = changed)]
        #[qproperty(QString, error_color, READ = get_error_color, WRITE = set_error_color, NOTIFY = changed)]
        #[qproperty(QString, divider_color, READ = get_divider_color, WRITE = set_divider_color, NOTIFY = changed)]
        #[qproperty(bool, live, READ = get_live, WRITE = set_live, NOTIFY = changed)]
        #[qproperty(bool, start_empty, READ = get_start_empty, WRITE = set_start_empty, NOTIFY = changed)]
        #[qproperty(bool, session, READ = get_session, NOTIFY = changed)]
        #[qproperty(QString, path, READ = get_path, NOTIFY = changed)]
        #[qproperty(i32, shown_count, READ = get_shown_count, NOTIFY = counts_changed)]
        #[qproperty(i32, total_count, READ = get_total_count, NOTIFY = counts_changed)]
        #[qproperty(bool, exists, READ = get_exists, NOTIFY = changed)]
        #[qproperty(bool, truncated, READ = get_truncated, NOTIFY = changed)]
        #[qproperty(i32, tail_kilobytes, READ = get_tail_kilobytes, CONSTANT)]
        #[qproperty(bool, logging_on, READ = get_logging_on, NOTIFY = changed)]
        #[qproperty(bool, running, READ = get_running, NOTIFY = changed)]
        #[qproperty(QString, html, READ = get_html, NOTIFY = changed)]
        type DebugLog = super::DebugLogRust;

        fn get_file(self: &DebugLog) -> QString;
        fn set_file(self: Pin<&mut DebugLog>, value: QString);
        fn get_level(self: &DebugLog) -> QString;
        fn set_level(self: Pin<&mut DebugLog>, value: QString);
        fn get_find(self: &DebugLog) -> QString;
        fn set_find(self: Pin<&mut DebugLog>, value: QString);
        fn get_warning_color(self: &DebugLog) -> QString;
        fn set_warning_color(self: Pin<&mut DebugLog>, value: QString);
        fn get_error_color(self: &DebugLog) -> QString;
        fn set_error_color(self: Pin<&mut DebugLog>, value: QString);
        fn get_divider_color(self: &DebugLog) -> QString;
        fn set_divider_color(self: Pin<&mut DebugLog>, value: QString);
        fn get_live(self: &DebugLog) -> bool;
        fn set_live(self: Pin<&mut DebugLog>, value: bool);
        fn get_start_empty(self: &DebugLog) -> bool;
        fn set_start_empty(self: Pin<&mut DebugLog>, value: bool);
        fn get_session(self: &DebugLog) -> bool;
        fn get_path(self: &DebugLog) -> QString;
        fn get_shown_count(self: &DebugLog) -> i32;
        fn get_total_count(self: &DebugLog) -> i32;
        fn get_exists(self: &DebugLog) -> bool;
        fn get_truncated(self: &DebugLog) -> bool;
        fn get_tail_kilobytes(self: &DebugLog) -> i32;
        fn get_logging_on(self: &DebugLog) -> bool;
        fn get_running(self: &DebugLog) -> bool;
        fn get_html(self: &DebugLog) -> QString;

        #[qsignal]
        fn changed(self: Pin<&mut DebugLog>);
        /// Live added rows straight to the view (no redraw).
        #[qsignal]
        fn appended(self: Pin<&mut DebugLog>);
        #[qsignal]
        fn counts_changed(self: Pin<&mut DebugLog>);

        /// The Debug view's document (`QQuickTextDocument`), so Live can add rows to it.
        #[qinvokable]
        fn attach_view(self: Pin<&mut DebugLog>, document: &QVariant);
        /// The Debug view holds its redraws (text selected, or its tab not shown): a file's
        /// new rows then redraw it instead of going into its document.
        #[qinvokable]
        fn hold_view(self: Pin<&mut DebugLog>, held: bool);
        /// The window's last tab, Log and Show choices; returns `{"tab": index}`.
        #[qinvokable]
        fn restore_choices(self: Pin<&mut DebugLog>) -> QVariant;
        #[qinvokable]
        fn save_tab(self: Pin<&mut DebugLog>, index: i32);
        #[qinvokable]
        fn refresh(self: Pin<&mut DebugLog>);
        #[qinvokable]
        fn load_whole(self: Pin<&mut DebugLog>);
        #[qinvokable]
        fn show_file(self: Pin<&mut DebugLog>);
        #[qinvokable]
        fn clear_view(self: Pin<&mut DebugLog>);
        #[qinvokable]
        fn clear(self: Pin<&mut DebugLog>);
        #[qinvokable]
        fn copy_shown(self: &DebugLog);
        #[qinvokable]
        fn save_to(self: Pin<&mut DebugLog>, url: &QString) -> bool;
        #[qinvokable]
        fn open_folder(self: Pin<&mut DebugLog>);

        #[qobject]
        #[qml_element]
        #[qproperty(bool, monitoring, READ = get_monitoring, WRITE = set_monitoring, NOTIFY = changed)]
        #[qproperty(QString, find, READ = get_find, WRITE = set_find, NOTIFY = changed)]
        #[qproperty(bool, show_unbound, READ = get_show_unbound, WRITE = set_show_unbound, NOTIFY = changed)]
        #[qproperty(QString, muted_color, READ = get_muted_color, WRITE = set_muted_color, NOTIFY = changed)]
        #[qproperty(bool, running, READ = get_running, NOTIFY = changed)]
        #[qproperty(i32, shown_count, READ = get_shown_count, NOTIFY = changed)]
        #[qproperty(i32, total_count, READ = get_total_count, NOTIFY = changed)]
        #[qproperty(QString, html, READ = get_html, NOTIFY = changed)]
        type InputMonitor = super::InputMonitorRust;

        fn get_monitoring(self: &InputMonitor) -> bool;
        fn set_monitoring(self: Pin<&mut InputMonitor>, value: bool);
        fn get_find(self: &InputMonitor) -> QString;
        fn set_find(self: Pin<&mut InputMonitor>, value: QString);
        fn get_show_unbound(self: &InputMonitor) -> bool;
        fn set_show_unbound(self: Pin<&mut InputMonitor>, value: bool);
        fn get_muted_color(self: &InputMonitor) -> QString;
        fn set_muted_color(self: Pin<&mut InputMonitor>, value: QString);
        fn get_running(self: &InputMonitor) -> bool;
        fn get_shown_count(self: &InputMonitor) -> i32;
        fn get_total_count(self: &InputMonitor) -> i32;
        fn get_html(self: &InputMonitor) -> QString;

        #[qsignal]
        fn changed(self: Pin<&mut InputMonitor>);

        #[qinvokable]
        fn refresh(self: Pin<&mut InputMonitor>);
        #[qinvokable]
        fn clear(self: Pin<&mut InputMonitor>);
        #[qinvokable]
        fn copy_shown(self: &InputMonitor);
    }

    impl cxx_qt::Initialize for LiveLog {}
    impl cxx_qt::Initialize for DebugLog {}
    impl cxx_qt::Initialize for InputMonitor {}
}

use std::cell::RefCell;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx::UniquePtr;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QMap, QMapPair_QString_QVariant, QString, QVariant};

use crate::live_log_window::{self as rules, Event, LogEnv, MonitorEnv};

static LOG_BACKEND: Mutex<Option<Arc<dyn LogEnv>>> = Mutex::new(None);
static MONITOR_BACKEND: Mutex<Option<Arc<dyn MonitorEnv>>> = Mutex::new(None);

/// Installs the program's side of the Config and Debug tabs; replaces an earlier one.
pub fn set_log_backend(backend: Arc<dyn LogEnv>) {
    *LOG_BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// Installs the program's side of the Input Monitor tab; replaces an earlier one.
pub fn set_monitor_backend(backend: Arc<dyn MonitorEnv>) {
    *MONITOR_BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

fn log_backend() -> Option<Arc<dyn LogEnv>> {
    LOG_BACKEND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn monitor_backend() -> Option<Arc<dyn MonitorEnv>> {
    MONITOR_BACKEND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// `QUrl(url).toLocalFile()` ("" when `url` is not a file URL).
pub fn local_file(url: &str) -> String {
    qobject::local_file(&QString::from(url)).to_string()
}

/// Puts the text on the clipboard (when there is one). False, and nothing touched, unless
/// the real program enabled real mode: a test must never reach the user's clipboard
/// (SAFETY-REAL-MODE).
fn clipboard_put(text: &QString) -> bool {
    if gremlin_core::real_mode::refused() {
        return false;
    }
    qobject::set_clipboard_raw(text);
    true
}

/// Opens a local file or folder in the system's file manager. False, and nothing opened,
/// unless the real program enabled real mode (SAFETY-REAL-MODE).
fn open_local_path(path: &QString) -> bool {
    if gremlin_core::real_mode::refused() {
        return false;
    }
    qobject::open_local_raw(path);
    true
}

/// Puts the text on the clipboard (when there is one).
pub fn set_clipboard(text: &str) {
    clipboard_put(&QString::from(text));
}

/// `QDesktopServices.openUrl(QUrl.fromLocalFile(path))`.
pub fn open_local(path: &str) {
    open_local_path(&QString::from(path));
}

fn qs(text: &str) -> QString {
    QString::from(text)
}

// --- LiveLog -----------------------------------------------------------------------

/// Rust state behind `LiveLog` (no rules without a backend).
#[derive(Default)]
pub struct LiveLogRust {
    st: RefCell<Option<rules::LiveLog>>,
}

impl cxx_qt::Initialize for qobject::LiveLog {
    fn initialize(self: Pin<&mut Self>) {
        if let Some(env) = log_backend() {
            *self.st.borrow_mut() = Some(rules::LiveLog::new(env));
        }
    }
}

impl qobject::LiveLog {
    fn step(mut self: Pin<&mut Self>, f: impl FnOnce(&mut rules::LiveLog)) {
        let events = {
            let Ok(mut st) = self.st.try_borrow_mut() else {
                log::error!("Live Log Reader: a step started inside another");
                return;
            };
            let Some(st) = st.as_mut() else { return };
            f(st);
            rules::signals_once(st.take_events())
        };
        for event in events {
            if event == Event::TextChanged {
                self.as_mut().text_changed();
            }
        }
    }

    fn get_text(&self) -> QString {
        let Ok(st) = self.st.try_borrow() else {
            return QString::default();
        };
        qs(st.as_ref().map_or("", |st| st.text()))
    }
    fn get_path(&self) -> QString {
        let Ok(mut st) = self.st.try_borrow_mut() else {
            return QString::default();
        };
        qs(&st.as_mut().map(|st| st.path()).unwrap_or_default())
    }
    fn refresh(self: Pin<&mut Self>) {
        self.step(|st| st.refresh());
    }
    fn clear(self: Pin<&mut Self>) {
        self.step(|st| st.clear());
    }
    fn copy_all(&self) {
        clipboard_put(&self.get_text());
    }
}

// --- DebugLog ----------------------------------------------------------------------

/// Rust state behind `DebugLog`: the rules and the view's document.
pub struct DebugLogRust {
    st: RefCell<Option<rules::DebugLog>>,
    doc: UniquePtr<qobject::GremlinDocHandle>,
    held: bool,
}

impl Default for DebugLogRust {
    fn default() -> Self {
        Self {
            st: RefCell::new(None),
            doc: UniquePtr::null(),
            held: false,
        }
    }
}

impl cxx_qt::Initialize for qobject::DebugLog {
    fn initialize(self: Pin<&mut Self>) {
        if let Some(env) = log_backend() {
            *self.st.borrow_mut() = Some(rules::DebugLog::new(env));
        }
    }
}

impl qobject::DebugLog {
    fn doc_ok(&self) -> bool {
        self.doc.as_ref().is_some_and(qobject::doc_available)
    }

    /// A view was attached and its document has since been deleted.
    fn doc_deleted(&self) -> bool {
        self.doc
            .as_ref()
            .is_some_and(|doc| !qobject::doc_available(doc))
    }

    /// Runs a rules step, then delivers what it did (the document edits before the
    /// signals that follow them, in order).
    fn step<T: Default>(mut self: Pin<&mut Self>, f: impl FnOnce(&mut rules::DebugLog) -> T) -> T {
        let view = self.doc_ok();
        let deleted = self.doc_deleted();
        let held = self.held;
        let (out, events) = {
            let Ok(mut st) = self.st.try_borrow_mut() else {
                log::error!("Live Log Reader: a step started inside another");
                return T::default();
            };
            let Some(st) = st.as_mut() else {
                return T::default();
            };
            st.attach_view(view);
            st.set_view_deleted(deleted);
            st.set_view_held(held);
            let out = f(st);
            (out, rules::signals_once(st.take_events()))
        };
        for event in events {
            match event {
                Event::Changed => self.as_mut().changed(),
                Event::Appended => self.as_mut().appended(),
                Event::CountsChanged => self.as_mut().counts_changed(),
                Event::TextChanged => {}
                Event::DocAppend { had, html } => {
                    if let Some(doc) = self.doc.as_ref() {
                        qobject::doc_append(doc, had, &qs(&html));
                    }
                }
                Event::DocDrop(n) => {
                    if let Some(doc) = self.doc.as_ref() {
                        qobject::doc_drop(doc, n as i32);
                    }
                }
            }
        }
        out
    }

    // A property read while a step runs reads as
    // the default instead of panicking across the FFI boundary.
    fn read<T: Default>(&self, f: impl FnOnce(&rules::DebugLog) -> T) -> T {
        let Ok(st) = self.st.try_borrow() else {
            return T::default();
        };
        st.as_ref().map(f).unwrap_or_default()
    }

    fn read_mut<T: Default>(&self, f: impl FnOnce(&mut rules::DebugLog) -> T) -> T {
        let Ok(mut st) = self.st.try_borrow_mut() else {
            return T::default();
        };
        st.as_mut().map(f).unwrap_or_default()
    }

    // --- the properties --------------------------------------------------------

    fn get_file(&self) -> QString {
        qs(&self.read(|st| st.file().to_string()))
    }
    fn set_file(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_file(&value));
    }
    fn get_level(&self) -> QString {
        qs(&self.read(|st| st.level().to_string()))
    }
    fn set_level(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_level(&value));
    }
    fn get_find(&self) -> QString {
        qs(&self.read(|st| st.find().to_string()))
    }
    fn set_find(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_find(&value));
    }
    fn get_warning_color(&self) -> QString {
        qs(&self.read(|st| st.warning_color().to_string()))
    }
    fn set_warning_color(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_warning_color(&value));
    }
    fn get_error_color(&self) -> QString {
        qs(&self.read(|st| st.error_color().to_string()))
    }
    fn set_error_color(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_error_color(&value));
    }
    fn get_divider_color(&self) -> QString {
        qs(&self.read(|st| st.divider_color().to_string()))
    }
    fn set_divider_color(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_divider_color(&value));
    }
    fn get_live(&self) -> bool {
        self.read(|st| st.live())
    }
    fn set_live(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_live(on));
    }
    fn get_start_empty(&self) -> bool {
        self.read(|st| st.start_empty())
    }
    fn set_start_empty(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_start_empty(on));
    }
    fn get_session(&self) -> bool {
        self.read(|st| st.session())
    }
    fn get_path(&self) -> QString {
        qs(&self.read_mut(|st| st.path()))
    }
    fn get_shown_count(&self) -> i32 {
        self.read(|st| st.shown_count())
    }
    fn get_total_count(&self) -> i32 {
        self.read(|st| st.total_count())
    }
    fn get_exists(&self) -> bool {
        self.read_mut(|st| st.exists())
    }
    fn get_truncated(&self) -> bool {
        self.read(|st| st.truncated())
    }
    fn get_tail_kilobytes(&self) -> i32 {
        (rules::TAIL_BYTES / 1024) as i32
    }
    fn get_logging_on(&self) -> bool {
        // It starts True before the first refresh.
        self.st
            .try_borrow()
            .map_or(true, |st| st.as_ref().is_none_or(|st| st.logging_on()))
    }
    fn get_running(&self) -> bool {
        self.read(|st| st.running())
    }
    fn get_html(&self) -> QString {
        qs(&self.read(|st| st.html()))
    }

    // --- the slots -------------------------------------------------------------

    fn attach_view(mut self: Pin<&mut Self>, document: &QVariant) {
        let handle = qobject::doc_handle(document);
        self.as_mut().rust_mut().doc = handle;
    }
    fn hold_view(mut self: Pin<&mut Self>, held: bool) {
        self.as_mut().rust_mut().held = held;
    }
    fn restore_choices(self: Pin<&mut Self>) -> QVariant {
        let tab = self.step(|st| st.restore_choices());
        let mut map = QMap::<QMapPair_QString_QVariant>::default();
        map.insert(qs("tab"), QVariant::from(&tab));
        QVariant::from(&map)
    }
    fn save_tab(self: Pin<&mut Self>, index: i32) {
        self.step(|st| st.save_tab(index));
    }
    fn refresh(self: Pin<&mut Self>) {
        self.step(|st| st.refresh());
    }
    fn load_whole(self: Pin<&mut Self>) {
        self.step(|st| st.load_whole());
    }
    fn show_file(self: Pin<&mut Self>) {
        self.step(|st| st.show_file());
    }
    fn clear_view(self: Pin<&mut Self>) {
        self.step(|st| st.clear_view());
    }
    fn clear(self: Pin<&mut Self>) {
        self.step(|st| st.clear());
    }
    fn copy_shown(&self) {
        clipboard_put(&qs(&self.read(|st| st.shown_text())));
    }
    fn save_to(self: Pin<&mut Self>, url: &QString) -> bool {
        let url = url.to_string();
        self.step(|st| st.save_to(&url))
    }
    fn open_folder(self: Pin<&mut Self>) {
        let folder = self.read_mut(|st| st.folder());
        if let Err(e) = std::fs::create_dir_all(&folder) {
            // The error of `mkdir` left the slot.
            if let Some(env) = log_backend() {
                env.log_error(&format!(
                    "openFolder raised: file: the folder '{folder}' can't be made: {e}"
                ));
            }
            return;
        }
        open_local_path(&qs(&folder));
    }
}

// --- InputMonitor ------------------------------------------------------------------

/// Rust state behind `InputMonitor` (no rules without a backend).
#[derive(Default)]
pub struct InputMonitorRust {
    st: RefCell<Option<rules::InputMonitor>>,
}

impl cxx_qt::Initialize for qobject::InputMonitor {
    fn initialize(self: Pin<&mut Self>) {
        if let Some(env) = monitor_backend() {
            *self.st.borrow_mut() = Some(rules::InputMonitor::new(env));
        }
    }
}

impl qobject::InputMonitor {
    fn step(mut self: Pin<&mut Self>, f: impl FnOnce(&mut rules::InputMonitor)) {
        let events = {
            let Ok(mut st) = self.st.try_borrow_mut() else {
                log::error!("Live Log Reader: a step started inside another");
                return;
            };
            let Some(st) = st.as_mut() else { return };
            f(st);
            rules::signals_once(st.take_events())
        };
        for event in events {
            if event == Event::Changed {
                self.as_mut().changed();
            }
        }
    }

    fn read<T: Default>(&self, f: impl FnOnce(&rules::InputMonitor) -> T) -> T {
        let Ok(st) = self.st.try_borrow() else {
            return T::default();
        };
        st.as_ref().map(f).unwrap_or_default()
    }

    fn get_monitoring(&self) -> bool {
        self.read(|st| st.monitoring())
    }
    fn set_monitoring(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_monitoring(on));
    }
    fn get_find(&self) -> QString {
        qs(&self.read(|st| st.find().to_string()))
    }
    fn set_find(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_find(&value));
    }
    fn get_show_unbound(&self) -> bool {
        self.st
            .try_borrow()
            .map_or(true, |st| st.as_ref().is_none_or(|st| st.show_unbound()))
    }
    fn set_show_unbound(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_show_unbound(on));
    }
    fn get_muted_color(&self) -> QString {
        qs(&self.read(|st| st.muted_color().to_string()))
    }
    fn set_muted_color(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_muted_color(&value));
    }
    fn get_running(&self) -> bool {
        self.read(|st| st.running())
    }
    fn get_shown_count(&self) -> i32 {
        self.read(|st| st.shown_count())
    }
    fn get_total_count(&self) -> i32 {
        self.read(|st| st.total_count())
    }
    fn get_html(&self) -> QString {
        qs(&self.read(|st| st.html()))
    }
    fn refresh(self: Pin<&mut Self>) {
        self.step(|st| st.refresh());
    }
    fn clear(self: Pin<&mut Self>) {
        self.step(|st| st.clear());
    }
    fn copy_shown(&self) {
        clipboard_put(&qs(&self.read(|st| st.shown_text())));
    }
}
