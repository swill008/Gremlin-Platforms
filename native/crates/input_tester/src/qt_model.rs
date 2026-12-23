// SPDX-License-Identifier: GPL-3.0-only

//! `InputTesterModel`, the context property `tester` of `qml/tester/InputTester.qml`.
//! The same names, types and signals as the
//! previous model object, so the QML is unchanged; everything it does is in [`TesterCore`]
//! ([`crate::state`]). Lists and maps are handed over as QVariantList / QVariantMap, built
//! from the core's JSON values.
//!
//! The core is put in [`install_core`] before the object is made; the object takes it when
//! it is created and starts the timers (a tick ~60 times a second, the file poll every
//! second, the log poll every half second) on one thread of the program's thread list,
//! which only queues the calls onto the Qt thread.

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
    }

    #[namespace = "gremlin_tester_shim"]
    unsafe extern "C++" {
        include!("gremlin_tester_shim.h");

        /// A new `InputTesterModel` with no parent, made in C++; the caller owns it.
        pub fn new_model() -> *mut InputTesterModel;
        /// Registers `Style.qml` as the singleton `Gremlin.Style 1.0 Style`.
        pub fn register_style(path: &str);
        /// `engine->rootContext()->setContextProperty(name, object)` (0: null).
        pub fn set_context_property(engine: usize, name: &str, object: usize) -> bool;
        /// `engine->load(QUrl::fromLocalFile(path))` on a QQmlApplicationEngine.
        pub fn load_window(engine: usize, path: &str) -> bool;
        pub fn root_object_count(engine: usize) -> usize;
        pub fn root_text_property(engine: usize, name: &str) -> String;
        /// Qt's own messages go to stderr and are kept for [`take_messages`].
        pub fn install_message_handler();
        pub fn take_messages() -> String;
        pub fn quit_application();
        pub fn set_clipboard_text(text: &str);
        pub fn open_folder(path: &str) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(bool, compare_mode, READ = get_compare_mode, NOTIFY = verdict_changed)]
        #[qproperty(QString, verdict, READ = get_verdict, NOTIFY = verdict_changed)]
        #[qproperty(QString, verdict_text, READ = get_verdict_text, NOTIFY = verdict_changed)]
        #[qproperty(QString, summary, READ = get_summary, NOTIFY = verdict_changed)]
        #[qproperty(QString, context_line, READ = get_context_line, NOTIFY = verdict_changed)]
        #[qproperty(QString, steam_warning, READ = get_steam_warning, NOTIFY = verdict_changed)]
        #[qproperty(QString, version, READ = get_version, CONSTANT)]
        #[qproperty(QString, exe_path, READ = get_exe_path, CONSTANT)]
        #[qproperty(QString, qml_debug_sign, READ = get_qml_debug_sign, CONSTANT)]
        #[qproperty(QVariant, rows, READ = get_rows, NOTIFY = rows_changed)]
        #[qproperty(QVariant, activity, READ = get_activity, NOTIFY = activity_changed)]
        #[qproperty(QString, selected_key, READ = get_selected_key, WRITE = set_selected_key, NOTIFY = selected_changed)]
        #[qproperty(QVariant, selected, READ = get_selected, NOTIFY = selected_changed)]
        #[qproperty(QVariant, axes, READ = get_axes, NOTIFY = live_changed)]
        #[qproperty(QVariant, buttons, READ = get_buttons, NOTIFY = live_changed)]
        #[qproperty(QVariant, hats, READ = get_hats, NOTIFY = live_changed)]
        #[qproperty(QVariant, all_devices, READ = get_all_devices, NOTIFY = live_changed)]
        #[qproperty(QVariant, hid_devices, READ = get_hid_devices, NOTIFY = rows_changed)]
        #[qproperty(QVariant, hid_skipped, READ = get_hid_skipped, NOTIFY = rows_changed)]
        #[qproperty(QString, status_line, READ = get_status_line, NOTIFY = rows_changed)]
        #[qproperty(QVariant, log_sources, READ = get_log_sources, NOTIFY = log_sources_changed)]
        #[qproperty(QString, log_folder, READ = get_log_folder, NOTIFY = log_sources_changed)]
        #[qproperty(QString, log_source, READ = get_log_source, WRITE = set_log_source, NOTIFY = log_changed)]
        #[qproperty(QVariant, log_lines, READ = get_log_lines, NOTIFY = log_changed)]
        #[qproperty(QString, log_note, READ = get_log_note, NOTIFY = log_changed)]
        #[qproperty(QString, log_status, READ = get_log_status, NOTIFY = log_changed)]
        #[qproperty(bool, log_follow, READ = get_log_follow, WRITE = set_log_follow, NOTIFY = log_follow_changed)]
        #[qproperty(bool, log_warnings_only, READ = get_log_warnings_only, WRITE = set_log_warnings_only, NOTIFY = log_changed)]
        #[qproperty(QString, log_find, READ = get_log_find, WRITE = set_log_find, NOTIFY = log_changed)]
        #[qproperty(i32, log_find_count, READ = get_log_find_count, NOTIFY = log_changed)]
        #[qproperty(i32, log_find_pos, READ = get_log_find_pos, NOTIFY = log_changed)]
        #[qproperty(QString, stale_banner, READ = get_stale_banner, NOTIFY = stale_changed)]
        #[qproperty(bool, follow_input, READ = get_follow_input, WRITE = set_follow_input, NOTIFY = follow_input_changed)]
        #[qproperty(bool, all_devices_shown, READ = get_all_devices_shown, WRITE = set_all_devices_shown, NOTIFY = follow_input_changed)]
        type InputTesterModel = super::InputTesterModelRust;

        #[qsignal]
        fn rows_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn activity_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn selected_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn live_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn verdict_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn log_sources_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn log_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn log_follow_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn stale_changed(self: Pin<&mut InputTesterModel>);
        #[qsignal]
        fn follow_input_changed(self: Pin<&mut InputTesterModel>);
        /// Follow input picked a row: the list scrolls it into view.
        #[qsignal]
        fn input_followed(self: Pin<&mut InputTesterModel>, key: QString);

        fn get_compare_mode(self: &InputTesterModel) -> bool;
        fn get_verdict(self: &InputTesterModel) -> QString;
        fn get_verdict_text(self: &InputTesterModel) -> QString;
        fn get_summary(self: &InputTesterModel) -> QString;
        fn get_context_line(self: &InputTesterModel) -> QString;
        fn get_steam_warning(self: &InputTesterModel) -> QString;
        fn get_version(self: &InputTesterModel) -> QString;
        fn get_exe_path(self: &InputTesterModel) -> QString;
        fn get_qml_debug_sign(self: &InputTesterModel) -> QString;
        fn get_rows(self: &InputTesterModel) -> QVariant;
        fn get_activity(self: &InputTesterModel) -> QVariant;
        fn get_selected_key(self: &InputTesterModel) -> QString;
        fn set_selected_key(self: Pin<&mut InputTesterModel>, key: QString);
        fn get_selected(self: &InputTesterModel) -> QVariant;
        fn get_axes(self: &InputTesterModel) -> QVariant;
        fn get_buttons(self: &InputTesterModel) -> QVariant;
        fn get_hats(self: &InputTesterModel) -> QVariant;
        fn get_all_devices(self: &InputTesterModel) -> QVariant;
        fn get_hid_devices(self: &InputTesterModel) -> QVariant;
        fn get_hid_skipped(self: &InputTesterModel) -> QVariant;
        fn get_status_line(self: &InputTesterModel) -> QString;
        fn get_log_sources(self: &InputTesterModel) -> QVariant;
        fn get_log_folder(self: &InputTesterModel) -> QString;
        fn get_log_source(self: &InputTesterModel) -> QString;
        fn set_log_source(self: Pin<&mut InputTesterModel>, id: QString);
        fn get_log_lines(self: &InputTesterModel) -> QVariant;
        fn get_log_note(self: &InputTesterModel) -> QString;
        fn get_log_status(self: &InputTesterModel) -> QString;
        fn get_log_follow(self: &InputTesterModel) -> bool;
        fn set_log_follow(self: Pin<&mut InputTesterModel>, value: bool);
        fn get_log_warnings_only(self: &InputTesterModel) -> bool;
        fn set_log_warnings_only(self: Pin<&mut InputTesterModel>, value: bool);
        fn get_log_find(self: &InputTesterModel) -> QString;
        fn set_log_find(self: Pin<&mut InputTesterModel>, text: QString);
        fn get_log_find_count(self: &InputTesterModel) -> i32;
        fn get_log_find_pos(self: &InputTesterModel) -> i32;
        fn get_stale_banner(self: &InputTesterModel) -> QString;
        fn get_follow_input(self: &InputTesterModel) -> bool;
        fn set_follow_input(self: Pin<&mut InputTesterModel>, value: bool);
        fn get_all_devices_shown(self: &InputTesterModel) -> bool;
        fn set_all_devices_shown(self: Pin<&mut InputTesterModel>, value: bool);

        /// Re-enumerates devices, re-reads expected.json and compares.
        #[qinvokable]
        fn refresh(self: Pin<&mut InputTesterModel>);

        /// ~60 a second: live values and activity of every seen device.
        #[qinvokable]
        fn tick(self: Pin<&mut InputTesterModel>);

        #[qinvokable]
        fn select(self: Pin<&mut InputTesterModel>, key: &QString);

        #[qinvokable]
        fn find_next(self: Pin<&mut InputTesterModel>) -> i32;

        #[qinvokable]
        fn find_previous(self: Pin<&mut InputTesterModel>) -> i32;

        #[qinvokable]
        fn copy_log(self: Pin<&mut InputTesterModel>) -> QString;

        #[qinvokable]
        fn open_log_folder(self: Pin<&mut InputTesterModel>) -> bool;

        /// Starts the same program with the same arguments, then quits.
        #[qinvokable]
        fn restart_tester(self: Pin<&mut InputTesterModel>);

        #[qinvokable]
        fn result_text(self: &InputTesterModel) -> QString;

        #[qinvokable]
        fn copy_result(self: Pin<&mut InputTesterModel>) -> QString;

        #[qinvokable]
        fn copy_path(self: Pin<&mut InputTesterModel>);
    }

    impl cxx_qt::Threading for InputTesterModel {}
    impl cxx_qt::Initialize for InputTesterModel {}
}

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The sign's words (picture input-tester-qml-debug-sign.png; the full line goes to tester.log).
const QML_DEBUG_SIGN: &str = "QML debug server on";

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::Event;
use gremlin_core::threads;
use serde_json::Value;

use crate::state::{Signal, TesterCore, FILE_POLL_S, POLL_MS};

/// Rust state behind `InputTesterModel`.
#[derive(Default)]
pub struct InputTesterModelRust {
    core: Option<TesterCore>,
    stop: Option<Arc<Event>>,
}

/// The core the next `InputTesterModel` takes.
static NEXT_CORE: Mutex<Option<TesterCore>> = Mutex::new(None);

/// Puts the core the next `InputTesterModel` takes (made by [`new_model_address`]).
pub fn install_core(core: TesterCore) {
    *NEXT_CORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(core);
}

/// A new `InputTesterModel` as a `QObject*` address (the caller owns it). Install a core
/// first.
pub fn new_model_address() -> usize {
    qobject::new_model() as usize
}

pub use qobject::{
    install_message_handler, load_window, register_style, root_object_count, root_text_property,
    set_context_property, take_messages,
};

/// Qt's quit, the clipboard and the file manager (the core's outside calls).
pub mod outside {
    pub fn quit() {
        super::qobject::quit_application();
    }

    /// Puts the text on the clipboard. False, and nothing touched, unless the real program
    /// enabled real mode: a test must never reach the user's clipboard (SAFETY-REAL-MODE).
    pub fn set_clipboard(text: &str) -> bool {
        if gremlin_core::real_mode::refused() {
            return false;
        }
        super::qobject::set_clipboard_text(text);
        true
    }

    /// Opens the folder in the file manager. False, and nothing opened, unless real mode is on
    /// (SAFETY-REAL-MODE).
    pub fn open_folder(path: &str) -> bool {
        if gremlin_core::real_mode::refused() {
            return false;
        }
        super::qobject::open_folder(path)
    }
}

/// A JSON value as a QVariant: lists as QVariantList, objects as QVariantMap, `null` as
/// an invalid variant.
pub fn to_variant(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                QVariant::from(&i)
            } else {
                QVariant::from(&n.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(s) => QVariant::from(&QString::from(s.as_str())),
        Value::Array(items) => {
            let mut list = QList::<QVariant>::default();
            for item in items {
                list.append(to_variant(item));
            }
            QVariant::from(&list)
        }
        Value::Object(map) => {
            let mut out = QMap::<QMapPair_QString_QVariant>::default();
            for (key, item) in map {
                out.insert(QString::from(key.as_str()), to_variant(item));
            }
            QVariant::from(&out)
        }
    }
}

fn q(text: &str) -> QString {
    QString::from(text)
}

impl cxx_qt::Initialize for qobject::InputTesterModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let core = NEXT_CORE.lock().unwrap_or_else(|e| e.into_inner()).take();
        if core.is_none() {
            return;
        }
        self.as_mut().rust_mut().core = core;
        let stop = Arc::new(Event::new());
        self.as_mut().rust_mut().stop = Some(Arc::clone(&stop));
        start_timers(self.qt_thread(), stop);
    }
}

type Handle = cxx_qt::CxxQtThread<qobject::InputTesterModel>;

/// The three timers on one thread: only queues work onto the Qt thread, and never queues a
/// kind again while the last one is still waiting (a slow window can't pile them up).
fn start_timers(handle: Handle, stop: Arc<Event>) {
    let wait_stop = Arc::clone(&stop);
    let started = threads::start(
        "input tester timers",
        move || {
            let clock = SystemClock;
            let poll = Duration::from_millis(POLL_MS);
            let file = Duration::from_secs_f64(FILE_POLL_S);
            let log = Duration::from_secs_f64(crate::logfiles::FOLLOW_S);
            let begin = clock.monotonic();
            let (mut next_file, mut next_log) = (begin + file, begin + log);
            let busy = [
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(false)),
            ];
            while !wait_stop.is_set() {
                if clock.wait_timeout(&wait_stop, poll) {
                    return;
                }
                let now = clock.monotonic();
                let mut queued = vec![0usize];
                if now >= next_file {
                    next_file = now + file;
                    queued.push(1);
                }
                if now >= next_log {
                    next_log = now + log;
                    queued.push(2);
                }
                for kind in queued {
                    if busy[kind].swap(true, Ordering::SeqCst) {
                        continue;
                    }
                    let flag = Arc::clone(&busy[kind]);
                    let sent = handle.queue(move |mut model| {
                        match kind {
                            0 => model.as_mut().tick(),
                            1 => {
                                let _ = model.as_mut().run(|core| core.check_changes());
                            }
                            _ => {
                                let _ = model.as_mut().run(|core| core.poll_log());
                            }
                        }
                        flag.store(false, Ordering::SeqCst);
                    });
                    if sent.is_err() {
                        return; // the object is gone
                    }
                }
            }
        },
        Some(threads::stop_on(&stop)),
    );
    if let Err(error) = started {
        log::error!(target: "input_tester", "Timers not started: {error}");
    }
}

impl qobject::InputTesterModel {
    /// Calls the core, then emits the signals it queued.
    fn run<R>(mut self: Pin<&mut Self>, call: impl FnOnce(&mut TesterCore) -> R) -> Option<R> {
        let out = self.as_mut().rust_mut().core.as_mut().map(call);
        self.flush();
        out
    }

    fn flush(mut self: Pin<&mut Self>) {
        let signals = self
            .as_mut()
            .rust_mut()
            .core
            .as_mut()
            .map(TesterCore::take_signals)
            .unwrap_or_default();
        for signal in signals {
            match signal {
                Signal::RowsChanged => self.as_mut().rows_changed(),
                Signal::ActivityChanged => self.as_mut().activity_changed(),
                Signal::SelectedChanged => self.as_mut().selected_changed(),
                Signal::LiveChanged => self.as_mut().live_changed(),
                Signal::VerdictChanged => self.as_mut().verdict_changed(),
                Signal::LogSourcesChanged => self.as_mut().log_sources_changed(),
                Signal::LogChanged => self.as_mut().log_changed(),
                Signal::LogFollowChanged => self.as_mut().log_follow_changed(),
                Signal::StaleChanged => self.as_mut().stale_changed(),
                Signal::FollowInputChanged => self.as_mut().follow_input_changed(),
                Signal::InputFollowed(key) => self.as_mut().input_followed(q(&key)),
            }
        }
    }

    fn read<R: Default>(&self, call: impl FnOnce(&TesterCore) -> R) -> R {
        self.rust().core.as_ref().map(call).unwrap_or_default()
    }

    fn get_compare_mode(&self) -> bool {
        self.read(TesterCore::compare_mode)
    }

    fn get_verdict(&self) -> QString {
        q(self.read(|c| c.verdict()))
    }

    fn get_verdict_text(&self) -> QString {
        q(self.read(|c| c.verdict_text()))
    }

    fn get_summary(&self) -> QString {
        q(&self.read(TesterCore::summary))
    }

    fn get_context_line(&self) -> QString {
        q(&self.read(TesterCore::context_line))
    }

    fn get_steam_warning(&self) -> QString {
        q(self.read(|c| c.steam_warning()))
    }

    fn get_version(&self) -> QString {
        q(self.read(|c| c.version()))
    }

    fn get_exe_path(&self) -> QString {
        q(&self.read(|c| c.exe_path().to_owned()))
    }

    /// 02 S155 (setting 36 a): the status bar's "QML debug server on" sign; empty while the
    /// server is off. The server starts before the window's engine, so this never changes.
    fn get_qml_debug_sign(&self) -> QString {
        q(crate::app::qml_debug_server_on().map_or("", |_| QML_DEBUG_SIGN))
    }

    fn variant(&self, call: impl FnOnce(&TesterCore) -> Value) -> QVariant {
        self.rust()
            .core
            .as_ref()
            .map_or_else(QVariant::default, |c| to_variant(&call(c)))
    }

    fn get_rows(&self) -> QVariant {
        self.variant(TesterCore::rows)
    }

    fn get_activity(&self) -> QVariant {
        self.variant(TesterCore::activity)
    }

    fn get_selected_key(&self) -> QString {
        q(&self.read(|c| c.selected_key().to_owned()))
    }

    fn set_selected_key(self: Pin<&mut Self>, key: QString) {
        let key = key.to_string();
        self.run(|c| c.set_selected_key(&key));
    }

    fn get_selected(&self) -> QVariant {
        self.variant(TesterCore::selected)
    }

    fn get_axes(&self) -> QVariant {
        self.variant(TesterCore::axes)
    }

    fn get_buttons(&self) -> QVariant {
        self.variant(TesterCore::buttons)
    }

    fn get_hats(&self) -> QVariant {
        self.variant(TesterCore::hats)
    }

    fn get_all_devices(&self) -> QVariant {
        self.variant(TesterCore::all_devices)
    }

    fn get_hid_devices(&self) -> QVariant {
        self.variant(TesterCore::hid_devices)
    }

    fn get_hid_skipped(&self) -> QVariant {
        self.variant(TesterCore::hid_skipped)
    }

    fn get_status_line(&self) -> QString {
        q(&self.read(TesterCore::status_line))
    }

    fn get_log_sources(&self) -> QVariant {
        self.variant(TesterCore::log_sources)
    }

    fn get_log_folder(&self) -> QString {
        q(&self.read(TesterCore::log_folder))
    }

    fn get_log_source(&self) -> QString {
        q(self.read(|c| c.log_source()))
    }

    fn set_log_source(self: Pin<&mut Self>, id: QString) {
        let id = id.to_string();
        self.run(|c| c.set_log_source(&id));
    }

    fn get_log_lines(&self) -> QVariant {
        self.variant(TesterCore::log_lines)
    }

    fn get_log_note(&self) -> QString {
        q(&self.read(TesterCore::log_note))
    }

    fn get_log_status(&self) -> QString {
        q(&self.read(TesterCore::log_status))
    }

    fn get_log_follow(&self) -> bool {
        self.read(TesterCore::log_follow)
    }

    fn set_log_follow(self: Pin<&mut Self>, value: bool) {
        self.run(|c| c.set_log_follow(value));
    }

    fn get_log_warnings_only(&self) -> bool {
        self.read(TesterCore::log_warnings_only)
    }

    fn set_log_warnings_only(self: Pin<&mut Self>, value: bool) {
        self.run(|c| c.set_log_warnings_only(value));
    }

    fn get_log_find(&self) -> QString {
        q(&self.read(|c| c.log_find().to_owned()))
    }

    fn set_log_find(self: Pin<&mut Self>, text: QString) {
        let text = text.to_string();
        self.run(|c| c.set_log_find(&text));
    }

    fn get_log_find_count(&self) -> i32 {
        i32::try_from(self.read(TesterCore::log_find_count)).unwrap_or(0)
    }

    fn get_log_find_pos(&self) -> i32 {
        i32::try_from(self.read(TesterCore::log_find_pos)).unwrap_or(-1)
    }

    fn get_stale_banner(&self) -> QString {
        q(&self.read(TesterCore::stale_banner))
    }

    fn get_follow_input(&self) -> bool {
        self.read(TesterCore::follow_input)
    }

    fn set_follow_input(self: Pin<&mut Self>, value: bool) {
        self.run(|c| c.set_follow_input(value));
    }

    fn get_all_devices_shown(&self) -> bool {
        self.read(TesterCore::all_devices_shown)
    }

    fn set_all_devices_shown(self: Pin<&mut Self>, value: bool) {
        self.run(|c| c.set_all_devices_shown(value));
    }

    fn refresh(self: Pin<&mut Self>) {
        self.run(TesterCore::refresh);
    }

    fn tick(self: Pin<&mut Self>) {
        self.run(TesterCore::tick);
    }

    fn select(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.run(|c| c.set_selected_key(&key));
    }

    fn find_next(self: Pin<&mut Self>) -> i32 {
        i32::try_from(self.run(TesterCore::find_next).unwrap_or(-1)).unwrap_or(-1)
    }

    fn find_previous(self: Pin<&mut Self>) -> i32 {
        i32::try_from(self.run(TesterCore::find_previous).unwrap_or(-1)).unwrap_or(-1)
    }

    fn copy_log(self: Pin<&mut Self>) -> QString {
        q(&self.run(TesterCore::copy_log).unwrap_or_default())
    }

    fn open_log_folder(self: Pin<&mut Self>) -> bool {
        self.run(TesterCore::open_log_folder).unwrap_or(false)
    }

    fn restart_tester(self: Pin<&mut Self>) {
        self.run(TesterCore::restart_tester);
    }

    fn result_text(&self) -> QString {
        q(&self.read(TesterCore::result_text))
    }

    fn copy_result(self: Pin<&mut Self>) -> QString {
        q(&self.run(TesterCore::copy_result).unwrap_or_default())
    }

    fn copy_path(self: Pin<&mut Self>) {
        self.run(TesterCore::copy_path);
    }
}

impl Drop for InputTesterModelRust {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            stop.set();
        }
    }
}

#[cfg(test)]
mod real_mode_tests {
    use super::outside;

    /// Each call is chosen so that even a missing guard does nothing: a folder that is not
    /// there (Qt rejects the empty URL it makes), and an empty text on a clipboard that does
    /// not exist without an application.
    #[test]
    fn the_clipboard_and_the_file_manager_refuse() {
        assert!(!outside::open_folder(""));
        assert!(!outside::set_clipboard(""));
    }
}
