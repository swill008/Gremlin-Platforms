// SPDX-License-Identifier: GPL-3.0-only

//! `ScreenSaverModeModel`: Tools > Screen Saver Mode (12), made by QML
//! (`ScreenSaverModeModel {}` in `WindowScreenSaverMode.qml`, `import Gremlin.Backend`). The
//! QML-facing names are kept, including the
//! overloaded `isIgnored(name[, kind])` and `setIgnored(name, ignored[, kind])`. The state is
//! [`crate::screen_saver_state`], the rules [`crate::screen_saver_window`].
//!
//! Threads: Refresh Devices, the keyboards-and-mice read, Refresh Programs / System and Ignore
//! run on program threads (`gremlin_core::threads`, named by what they do); each calls the
//! backend there (the GIL is taken only inside those calls) and queues its result back to the
//! Qt thread, where it is applied (`take_*`). A result for a model that has gone is dropped.
//! No Rust lock is held while the backend runs. The 1 s status poll and the one-shot "in use now"
//! timer are program-clock timers whose ticks are queued to the Qt thread and carry the arming
//! they belong to, so a tick after a stop or restart does nothing. `configChanged`,
//! `device_change_event` and the core's press and activity listeners reach every live model
//! through `screen_saver_*`.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("gremlin_ui_screen_saver.h");

        /// Lists a model (an id above 0) for direct delivery (`screen_saver_live.cpp`).
        #[cxx_name = "gremlin_ui_ssm_register"]
        fn ssm_register(model: &ScreenSaverModeModel, id: u64);
        /// Calls the model slot for `kind` on every listed model but `skip`, now; false when
        /// this is not the models' thread.
        #[cxx_name = "gremlin_ui_ssm_deliver"]
        fn ssm_deliver(kind: i32, id: &QString, what: &QString, now: f64, skip: u64) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        // settingsChanged
        #[qproperty(bool, enabled, READ = get_enabled, NOTIFY = settings_changed)]
        #[qproperty(bool, saver_on, READ = get_saver_on, NOTIFY = settings_changed)]
        #[qproperty(bool, off_on, READ = get_off_on, NOTIFY = settings_changed)]
        #[qproperty(bool, hold_fullscreen, READ = get_hold_fullscreen, NOTIFY = settings_changed)]
        #[qproperty(bool, hold_controller, READ = get_hold_controller, NOTIFY = settings_changed)]
        #[qproperty(i32, controller_movement_pct, READ = get_controller_movement_pct, NOTIFY = settings_changed)]
        #[qproperty(i32, controller_hold_min, READ = get_controller_hold_min, NOTIFY = settings_changed)]
        #[qproperty(i32, devices_wait_s, READ = get_devices_wait_s, NOTIFY = settings_changed)]
        #[qproperty(bool, can_test, READ = get_can_test, NOTIFY = settings_changed)]
        #[qproperty(QString, saver_wait_text, READ = get_saver_wait_text, NOTIFY = settings_changed)]
        #[qproperty(QString, off_wait_text, READ = get_off_wait_text, NOTIFY = settings_changed)]
        // statusChanged
        #[qproperty(i32, test_countdown, READ = get_test_countdown, NOTIFY = status_changed)]
        #[qproperty(QString, saver_windows_wait_text, READ = get_saver_windows_wait_text, NOTIFY = status_changed)]
        #[qproperty(QString, saver_windows_wait_label, READ = get_saver_windows_wait_label, NOTIFY = status_changed)]
        #[qproperty(QString, off_windows_wait_text, READ = get_off_windows_wait_text, NOTIFY = status_changed)]
        #[qproperty(QString, off_windows_wait_label, READ = get_off_windows_wait_label, NOTIFY = status_changed)]
        #[qproperty(QString, order_warning, READ = get_order_warning, NOTIFY = status_changed)]
        #[qproperty(bool, listening, READ = get_listening, NOTIFY = status_changed)]
        #[qproperty(QString, listening_text, READ = get_listening_text, NOTIFY = status_changed)]
        #[qproperty(QString, idle_text, READ = get_idle_text, NOTIFY = status_changed)]
        #[qproperty(QString, last_reset_text, READ = get_last_reset_text, NOTIFY = status_changed)]
        #[qproperty(QString, windows_idle_text, READ = get_windows_idle_text, NOTIFY = status_changed)]
        #[qproperty(QString, hold_text, READ = get_hold_text, NOTIFY = status_changed)]
        #[qproperty(bool, on_hold, READ = get_on_hold, NOTIFY = status_changed)]
        #[qproperty(QString, saver_countdown_text, READ = get_saver_countdown_text, NOTIFY = status_changed)]
        #[qproperty(QString, off_countdown_text, READ = get_off_countdown_text, NOTIFY = status_changed)]
        #[qproperty(QString, wake_text, READ = get_wake_text, NOTIFY = status_changed)]
        #[qproperty(QString, problem_text, READ = get_problem_text, NOTIFY = status_changed)]
        #[qproperty(QString, saver_problem_text, READ = get_saver_problem_text, NOTIFY = status_changed)]
        #[qproperty(QString, off_problem_text, READ = get_off_problem_text, NOTIFY = status_changed)]
        #[qproperty(QList_QVariant, status_rows, READ = get_status_rows, NOTIFY = status_changed)]
        #[qproperty(bool, devices_back_retry, READ = get_devices_back_retry, NOTIFY = status_changed)]
        #[qproperty(QString, helper_message, READ = get_helper_message, NOTIFY = status_changed)]
        // busyChanged
        #[qproperty(bool, scanning_devices, READ = get_scanning_devices, NOTIFY = busy_changed)]
        #[qproperty(bool, scanning_programs, READ = get_scanning_programs, NOTIFY = busy_changed)]
        #[qproperty(bool, scanning_system, READ = get_scanning_system, NOTIFY = busy_changed)]
        #[qproperty(QString, pending_ignore, READ = get_pending_ignore, NOTIFY = busy_changed)]
        // devicesChanged
        #[qproperty(QList_QVariant, devices, READ = get_devices, NOTIFY = devices_changed)]
        #[qproperty(QString, devices_summary, READ = get_devices_summary, NOTIFY = devices_changed)]
        #[qproperty(QString, devices_message, READ = get_devices_message, NOTIFY = devices_changed)]
        // wakeRowsChanged
        #[qproperty(QList_QVariant, wake_rows, READ = get_wake_rows, NOTIFY = wake_rows_changed)]
        // programsChanged, systemChanged
        #[qproperty(QList_QVariant, programs, READ = get_programs, NOTIFY = programs_changed)]
        #[qproperty(QString, programs_message, READ = get_programs_message, NOTIFY = programs_changed)]
        #[qproperty(QList_QVariant, system, READ = get_system, NOTIFY = system_changed)]
        #[qproperty(QString, system_message, READ = get_system_message, NOTIFY = system_changed)]
        type ScreenSaverModeModel = super::ScreenSaverModeModelRust;

        #[qsignal]
        fn settings_changed(self: Pin<&mut ScreenSaverModeModel>);
        #[qsignal]
        fn status_changed(self: Pin<&mut ScreenSaverModeModel>);
        #[qsignal]
        fn devices_changed(self: Pin<&mut ScreenSaverModeModel>);
        #[qsignal]
        fn programs_changed(self: Pin<&mut ScreenSaverModeModel>);
        #[qsignal]
        fn system_changed(self: Pin<&mut ScreenSaverModeModel>);
        #[qsignal]
        fn busy_changed(self: Pin<&mut ScreenSaverModeModel>);
        #[qsignal]
        fn wake_rows_changed(self: Pin<&mut ScreenSaverModeModel>);

        fn get_enabled(self: &ScreenSaverModeModel) -> bool;
        fn get_saver_on(self: &ScreenSaverModeModel) -> bool;
        fn get_off_on(self: &ScreenSaverModeModel) -> bool;
        fn get_hold_fullscreen(self: &ScreenSaverModeModel) -> bool;
        fn get_hold_controller(self: &ScreenSaverModeModel) -> bool;
        fn get_controller_movement_pct(self: &ScreenSaverModeModel) -> i32;
        fn get_controller_hold_min(self: &ScreenSaverModeModel) -> i32;
        fn get_devices_wait_s(self: &ScreenSaverModeModel) -> i32;
        fn get_can_test(self: &ScreenSaverModeModel) -> bool;
        fn get_saver_wait_text(self: &ScreenSaverModeModel) -> QString;
        fn get_off_wait_text(self: &ScreenSaverModeModel) -> QString;
        fn get_test_countdown(self: &ScreenSaverModeModel) -> i32;
        fn get_saver_windows_wait_text(self: &ScreenSaverModeModel) -> QString;
        fn get_saver_windows_wait_label(self: &ScreenSaverModeModel) -> QString;
        fn get_off_windows_wait_text(self: &ScreenSaverModeModel) -> QString;
        fn get_off_windows_wait_label(self: &ScreenSaverModeModel) -> QString;
        fn get_order_warning(self: &ScreenSaverModeModel) -> QString;
        fn get_listening(self: &ScreenSaverModeModel) -> bool;
        fn get_listening_text(self: &ScreenSaverModeModel) -> QString;
        fn get_idle_text(self: &ScreenSaverModeModel) -> QString;
        fn get_last_reset_text(self: &ScreenSaverModeModel) -> QString;
        fn get_windows_idle_text(self: &ScreenSaverModeModel) -> QString;
        fn get_hold_text(self: &ScreenSaverModeModel) -> QString;
        fn get_on_hold(self: &ScreenSaverModeModel) -> bool;
        fn get_saver_countdown_text(self: &ScreenSaverModeModel) -> QString;
        fn get_off_countdown_text(self: &ScreenSaverModeModel) -> QString;
        fn get_wake_text(self: &ScreenSaverModeModel) -> QString;
        fn get_problem_text(self: &ScreenSaverModeModel) -> QString;
        fn get_saver_problem_text(self: &ScreenSaverModeModel) -> QString;
        fn get_off_problem_text(self: &ScreenSaverModeModel) -> QString;
        fn get_status_rows(self: &ScreenSaverModeModel) -> QList_QVariant;
        fn get_devices_back_retry(self: &ScreenSaverModeModel) -> bool;
        fn get_helper_message(self: &ScreenSaverModeModel) -> QString;
        fn get_scanning_devices(self: &ScreenSaverModeModel) -> bool;
        fn get_scanning_programs(self: &ScreenSaverModeModel) -> bool;
        fn get_scanning_system(self: &ScreenSaverModeModel) -> bool;
        fn get_pending_ignore(self: &ScreenSaverModeModel) -> QString;
        fn get_devices(self: &ScreenSaverModeModel) -> QList_QVariant;
        fn get_devices_summary(self: &ScreenSaverModeModel) -> QString;
        fn get_devices_message(self: &ScreenSaverModeModel) -> QString;
        fn get_wake_rows(self: &ScreenSaverModeModel) -> QList_QVariant;
        fn get_programs(self: &ScreenSaverModeModel) -> QList_QVariant;
        fn get_programs_message(self: &ScreenSaverModeModel) -> QString;
        fn get_system(self: &ScreenSaverModeModel) -> QList_QVariant;
        fn get_system_message(self: &ScreenSaverModeModel) -> QString;

        #[qinvokable]
        fn set_enabled(self: Pin<&mut ScreenSaverModeModel>, on: bool);
        #[qinvokable]
        fn set_saver_on(self: Pin<&mut ScreenSaverModeModel>, on: bool);
        #[qinvokable]
        fn set_off_on(self: Pin<&mut ScreenSaverModeModel>, on: bool);
        #[qinvokable]
        fn set_hold_fullscreen(self: Pin<&mut ScreenSaverModeModel>, on: bool);
        #[qinvokable]
        fn set_hold_controller(self: Pin<&mut ScreenSaverModeModel>, on: bool);
        #[qinvokable]
        fn set_controller_movement_pct(self: Pin<&mut ScreenSaverModeModel>, pct: i32);
        #[qinvokable]
        fn set_controller_hold_min(self: Pin<&mut ScreenSaverModeModel>, minutes: i32);
        #[qinvokable]
        fn set_devices_wait_s(self: Pin<&mut ScreenSaverModeModel>, seconds: i32);
        #[qinvokable]
        fn test_now(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn cancel_test(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn set_saver_wait_text(self: Pin<&mut ScreenSaverModeModel>, text: &QString) -> bool;
        #[qinvokable]
        fn clear_saver_wait(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn set_off_wait_text(self: Pin<&mut ScreenSaverModeModel>, text: &QString) -> bool;
        #[qinvokable]
        fn clear_off_wait(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn set_open(self: Pin<&mut ScreenSaverModeModel>, is_open: bool);
        #[qinvokable]
        fn refresh_status(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn retry_devices(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn try_again(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn set_device_choice(self: Pin<&mut ScreenSaverModeModel>, key: &QString, choice: &QString);
        #[qinvokable]
        fn remove_device(self: Pin<&mut ScreenSaverModeModel>, key: &QString);
        #[qinvokable]
        fn refresh_devices(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn set_wake_selected(
            self: Pin<&mut ScreenSaverModeModel>,
            physical_id: &QString,
            selected: bool,
        );
        #[qinvokable]
        fn wake_tab_open(self: Pin<&mut ScreenSaverModeModel>, is_open: bool);
        /// `isIgnored(name)`: kind "" matches any kind.
        #[qinvokable]
        #[cxx_name = "isIgnored"]
        fn is_ignored_any(self: &ScreenSaverModeModel, name: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "isIgnored"]
        fn is_ignored(self: &ScreenSaverModeModel, name: &QString, kind: &QString) -> bool;
        #[qinvokable]
        fn refresh_programs(self: Pin<&mut ScreenSaverModeModel>);
        #[qinvokable]
        fn refresh_system(self: Pin<&mut ScreenSaverModeModel>);
        /// `setIgnored(name, ignored)`: a program (`PROCESS`).
        #[qinvokable]
        #[cxx_name = "setIgnored"]
        fn set_ignored_program(self: Pin<&mut ScreenSaverModeModel>, name: &QString, ignored: bool);
        #[qinvokable]
        #[cxx_name = "setIgnored"]
        fn set_ignored(
            self: Pin<&mut ScreenSaverModeModel>,
            name: &QString,
            ignored: bool,
            kind: &QString,
        );

        // The private slots, kept for the tests that drive them.
        /// The settings changed: reads them again (kept for the tests).
        #[qinvokable]
        #[cxx_name = "_onConfig"]
        fn on_config(self: Pin<&mut ScreenSaverModeModel>);
        /// `_on_press(physical_id, kind)`, with the time the core reported it.
        #[qinvokable]
        #[cxx_name = "_onPress"]
        fn on_press(
            self: Pin<&mut ScreenSaverModeModel>,
            physical_id: &QString,
            kind: &QString,
            now: f64,
        );
        /// `_on_activity(physical_id)`, with the time the core reported it.
        #[qinvokable]
        #[cxx_name = "_onActivity"]
        fn on_activity(self: Pin<&mut ScreenSaverModeModel>, physical_id: &QString, now: f64);
        /// `device_change_event` (the Wake PC tab reads the keyboards and mice again).
        #[qinvokable]
        #[cxx_name = "_onDevicesChanged"]
        fn devices_replugged(self: Pin<&mut ScreenSaverModeModel>);
        /// The "in use now" timer fires now.
        #[qinvokable]
        #[cxx_name = "_expireInUse"]
        fn expire_in_use_now(self: Pin<&mut ScreenSaverModeModel>);
        /// `_in_use_timer.isActive()`.
        #[qinvokable]
        #[cxx_name = "_inUseTimerActive"]
        fn in_use_timer_active(self: &ScreenSaverModeModel) -> bool;
        /// `_in_use_timer.interval()`.
        #[qinvokable]
        #[cxx_name = "_inUseTimerInterval"]
        fn in_use_timer_interval(self: &ScreenSaverModeModel) -> i32;
        /// Whether the wake input devices are being read now (kept for the tests).
        #[qinvokable]
        #[cxx_name = "_readingInputs"]
        fn reading_inputs(self: &ScreenSaverModeModel) -> bool;
    }

    impl cxx_qt::Threading for ScreenSaverModeModel {}
    impl cxx_qt::Initialize for ScreenSaverModeModel {}
}

use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::threads::{self, TimerHandle};
use serde_json::Value;

use crate::screen_saver_state::error::ScreenSaverError;
use crate::screen_saver_state::{
    self as state, Done, Job, ScreenSaverBackend, ScreenSaverState, Sig, TimerReq,
};
use crate::screen_saver_window::{self as w, View, PROGRAMS, SYSTEM};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `ScreenSaverModeModel`.
#[derive(Default)]
pub struct ScreenSaverModeModelRust {
    st: ScreenSaverState,
    /// Which start of the status poll a queued tick belongs to (0 = stopped).
    poll_gen: u64,
    /// The armed "in use now" timer.
    in_use_timer: Option<TimerHandle>,
    /// This model's number (above 0) in [`LIVE`] and in the direct delivery.
    id: u64,
}

impl Drop for ScreenSaverModeModelRust {
    fn drop(&mut self) {
        if let Some(timer) = self.in_use_timer.take() {
            timer.cancel();
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<(u64, cxx_qt::CxxQtThread<qobject::ScreenSaverModeModel>)>> =
    Mutex::new(Vec::new());

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// What the program tells every window (the notice handlers and the core's listeners).
#[derive(Clone)]
enum Core {
    Config,
    Devices,
    Press { id: String, kind: String, now: f64 },
    Activity { id: String, now: f64 },
}

/// The model a step is running on this thread, and whether its end can still take events.
#[derive(Clone, Copy)]
struct Busy {
    model: u64,
    /// A changing step (`with`) takes the events at its end; a read (`read`) cannot.
    changing: bool,
}

thread_local! {
    static BUSY: std::cell::Cell<Option<Busy>> = const { std::cell::Cell::new(None) };
    /// Events that came while a changing step ran, for the model that ran it.
    static PENDING: std::cell::RefCell<Vec<(u64, Core)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

impl cxx_qt::Initialize for qobject::ScreenSaverModeModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let handle = self.qt_thread();
        if let Some(be) = state::backend() {
            self.as_mut().rust_mut().st = ScreenSaverState::new(be.as_ref());
        }
        let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.as_mut().rust_mut().id = id;
        qobject::ssm_register(&self, id);
        LIVE.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, handle));
    }
}

fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => match (n.is_f64(), n.as_i64()) {
            (false, Some(i)) => match i32::try_from(i) {
                Ok(small) => QVariant::from(&small),
                Err(_) => QVariant::from(&i),
            },
            _ => QVariant::from(&n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => QVariant::from(&QString::from(s.as_str())),
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => {
            let mut out = VariantMap::default();
            for (key, value) in map {
                out.insert(QString::from(key.as_str()), variant_of(value));
            }
            QVariant::from(&out)
        }
    }
}

fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

fn small(n: i64) -> i32 {
    i32::try_from(n).unwrap_or(if n < 0 { i32::MIN } else { i32::MAX })
}

impl qobject::ScreenSaverModeModel {
    // Reading -----------------------------------------------------------------------------

    fn read<T>(
        &self,
        default: T,
        f: impl FnOnce(&ScreenSaverState, &dyn ScreenSaverBackend) -> T,
    ) -> T {
        match state::backend() {
            Some(be) => {
                // An event that comes while the program is read here can't be taken at the end of
                // a read: it is queued to this model (one pass later).
                let before = BUSY.replace(Some(Busy {
                    model: self.id,
                    changing: false,
                }));
                let out = f(&self.st, be.as_ref());
                BUSY.set(before);
                out
            }
            None => default,
        }
    }

    fn view_text(&self, f: impl FnOnce(&View<'_>) -> String) -> QString {
        let text = self.read(String::new(), |st, be| st.with_view(be, f));
        QString::from(text.as_str())
    }

    fn view_flag(&self, f: impl FnOnce(&View<'_>) -> bool) -> bool {
        self.read(false, |st, be| st.with_view(be, f))
    }

    fn get_enabled(&self) -> bool {
        self.read(false, |_, be| ScreenSaverState::enabled(be))
    }
    fn get_saver_on(&self) -> bool {
        self.read(false, |_, be| ScreenSaverState::saver_on(be))
    }
    fn get_off_on(&self) -> bool {
        self.read(false, |_, be| ScreenSaverState::off_on(be))
    }
    fn get_hold_fullscreen(&self) -> bool {
        self.read(false, |_, be| ScreenSaverState::hold_fullscreen(be))
    }
    fn get_hold_controller(&self) -> bool {
        self.read(false, |_, be| ScreenSaverState::hold_controller(be))
    }
    fn get_controller_movement_pct(&self) -> i32 {
        self.read(small(w::CONTROLLER_MOVEMENT_DEFAULT), |_, be| {
            small(ScreenSaverState::controller_movement_pct(be))
        })
    }
    fn get_controller_hold_min(&self) -> i32 {
        self.read(small(w::CONTROLLER_HOLD_DEFAULT), |_, be| {
            small(ScreenSaverState::controller_hold_min(be))
        })
    }
    fn get_devices_wait_s(&self) -> i32 {
        self.read(small(w::DEVICES_WAIT_DEFAULT), |_, be| {
            small(ScreenSaverState::devices_wait_s(be))
        })
    }
    fn get_can_test(&self) -> bool {
        self.get_enabled()
    }
    fn get_saver_wait_text(&self) -> QString {
        QString::from(
            self.read(String::new(), |_, be| ScreenSaverState::saver_wait_text(be))
                .as_str(),
        )
    }
    fn get_off_wait_text(&self) -> QString {
        QString::from(
            self.read(String::new(), |_, be| ScreenSaverState::off_wait_text(be))
                .as_str(),
        )
    }
    fn get_test_countdown(&self) -> i32 {
        small(self.st.test_countdown())
    }
    fn get_saver_windows_wait_text(&self) -> QString {
        self.view_text(|v| v.saver_windows_wait_text())
    }
    fn get_saver_windows_wait_label(&self) -> QString {
        self.view_text(|v| v.saver_windows_wait_label())
    }
    fn get_off_windows_wait_text(&self) -> QString {
        self.view_text(|v| v.off_windows_wait_text())
    }
    fn get_off_windows_wait_label(&self) -> QString {
        self.view_text(|v| v.off_windows_wait_label())
    }
    fn get_order_warning(&self) -> QString {
        self.view_text(|v| v.order_warning())
    }
    fn get_listening(&self) -> bool {
        self.view_flag(|v| v.listening())
    }
    fn get_listening_text(&self) -> QString {
        self.view_text(|v| v.listening_text())
    }
    fn get_idle_text(&self) -> QString {
        self.view_text(|v| v.idle_text())
    }
    fn get_last_reset_text(&self) -> QString {
        self.view_text(|v| v.last_reset_text())
    }
    fn get_windows_idle_text(&self) -> QString {
        self.view_text(|v| v.windows_idle_text())
    }
    fn get_hold_text(&self) -> QString {
        self.view_text(|v| v.hold_text())
    }
    fn get_on_hold(&self) -> bool {
        self.view_flag(|v| v.on_hold())
    }
    fn get_saver_countdown_text(&self) -> QString {
        self.view_text(|v| v.saver_countdown_text())
    }
    fn get_off_countdown_text(&self) -> QString {
        self.view_text(|v| v.off_countdown_text())
    }
    fn get_wake_text(&self) -> QString {
        self.view_text(|v| v.wake_text())
    }
    fn get_problem_text(&self) -> QString {
        self.view_text(|v| v.problem_text())
    }
    fn get_saver_problem_text(&self) -> QString {
        self.view_text(|v| v.saver_problem_text())
    }
    fn get_off_problem_text(&self) -> QString {
        self.view_text(|v| v.off_problem_text())
    }
    fn get_status_rows(&self) -> QList<QVariant> {
        let rows = self.read(Vec::new(), |st, be| st.status_rows(be));
        let json: Vec<Value> = rows.iter().map(|r| r.to_json()).collect();
        list_of(&json)
    }
    fn get_devices_back_retry(&self) -> bool {
        self.view_flag(|v| v.devices_back_retry())
    }
    fn get_helper_message(&self) -> QString {
        QString::from(self.st.helper_message())
    }
    fn get_scanning_devices(&self) -> bool {
        self.st.scanning_devices()
    }
    fn get_scanning_programs(&self) -> bool {
        self.st.scanning_programs()
    }
    fn get_scanning_system(&self) -> bool {
        self.st.scanning_system()
    }
    fn get_pending_ignore(&self) -> QString {
        QString::from(self.st.pending_ignore())
    }
    fn get_devices(&self) -> QList<QVariant> {
        list_of(&self.read(Vec::new(), |st, be| st.device_views(be)))
    }
    fn get_devices_summary(&self) -> QString {
        QString::from(self.st.devices_summary().as_str())
    }
    fn get_devices_message(&self) -> QString {
        QString::from(self.st.devices_message())
    }
    fn get_wake_rows(&self) -> QList<QVariant> {
        list_of(&self.st.wake_views())
    }
    fn get_programs(&self) -> QList<QVariant> {
        list_of(&self.st.rows_json(PROGRAMS))
    }
    fn get_programs_message(&self) -> QString {
        QString::from(self.st.message(PROGRAMS))
    }
    fn get_system(&self) -> QList<QVariant> {
        list_of(&self.st.rows_json(SYSTEM))
    }
    fn get_system_message(&self) -> QString {
        QString::from(self.st.message(SYSTEM))
    }

    // Changing ----------------------------------------------------------------------------

    /// Runs `step` against the state and the backend, then sends the signals, starts the work
    /// and arms the timers it asked for (nothing without a backend).
    fn with<T>(
        mut self: Pin<&mut Self>,
        default: T,
        step: impl FnOnce(&mut ScreenSaverState, &dyn ScreenSaverBackend) -> T,
    ) -> T {
        let Some(be) = state::backend() else {
            return default;
        };
        let id = self.id;
        let before = BUSY.replace(Some(Busy {
            model: id,
            changing: true,
        }));
        let out = step(&mut self.as_mut().rust_mut().st, be.as_ref());
        // What the program told the window during the step is taken now, at the end of the
        // step and before its signals (the handlers ran at once, inside the call).
        self.as_mut().take_core(&be);
        self.after(&be);
        BUSY.set(before);
        out
    }

    /// Takes the events that came while a step of this model ran.
    fn take_core(mut self: Pin<&mut Self>, be: &std::sync::Arc<dyn ScreenSaverBackend>) {
        let id = self.id;
        let mine: Vec<Core> = PENDING.with(|pending| {
            let mut all = pending.borrow_mut();
            let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|(model, _)| *model == id);
            *all = rest;
            mine.into_iter().map(|(_, core)| core).collect()
        });
        for core in mine {
            apply(&mut self.as_mut().rust_mut().st, be.as_ref(), core);
        }
    }

    /// Sends the signals, starts the jobs and the timers the last step asked for.
    fn after(mut self: Pin<&mut Self>, be: &std::sync::Arc<dyn ScreenSaverBackend>) {
        loop {
            self.as_mut().take_core(be);
            let (emits, jobs, timer) = {
                let mut rust = self.as_mut().rust_mut();
                (
                    rust.st.take_emits(),
                    rust.st.take_jobs(),
                    rust.st.take_timer(),
                )
            };
            if emits.is_empty() && jobs.is_empty() && timer.is_empty() {
                break;
            }
            for sig in emits {
                match sig {
                    Sig::Settings => self.as_mut().settings_changed(),
                    Sig::Status => self.as_mut().status_changed(),
                    Sig::Devices => self.as_mut().devices_changed(),
                    Sig::Programs => self.as_mut().programs_changed(),
                    Sig::System => self.as_mut().system_changed(),
                    Sig::Busy => self.as_mut().busy_changed(),
                    Sig::WakeRows => self.as_mut().wake_rows_changed(),
                }
            }
            for req in timer {
                self.as_mut().set_in_use_timer(req);
            }
            for job in jobs {
                self.as_mut().start_job(be, job);
            }
        }
    }

    /// Starts `job` on a program thread; its result is queued back here. One that can't start
    /// is logged and taken at once.
    fn start_job(mut self: Pin<&mut Self>, be: &std::sync::Arc<dyn ScreenSaverBackend>, job: Job) {
        let handle = self.qt_thread();
        let name = job.thread_name();
        let worker_be = be.clone();
        let worker_job = job.clone();
        let stop = self.st.stop_flag();
        let started = threads::start(
            &name,
            move || {
                let done = worker_job.run(worker_be.as_ref());
                // The window may have closed and the model gone: the result is dropped then.
                let _ = handle.queue(move |model| model.take_done(done));
            },
            Some(Box::new(move || {
                stop.store(true, std::sync::atomic::Ordering::SeqCst)
            })),
        );
        if let Err(err) = started {
            // `threads.start` raised and `_log.exception` logged it with its traceback.
            be.log_exception(
                &format!("Screen Saver Mode: {name} could not start"),
                &ScreenSaverError::CouldNotStart(err.to_string()).to_string(),
            );
            let done = job.no_start();
            self.as_mut().rust_mut().st.take(be.as_ref(), done);
        }
    }

    fn take_done(self: Pin<&mut Self>, done: Done) {
        self.with((), |st, be| st.take(be, done));
    }

    fn set_in_use_timer(mut self: Pin<&mut Self>, req: TimerReq) {
        if let Some(old) = self.as_mut().rust_mut().in_use_timer.take() {
            old.cancel();
        }
        if let TimerReq::Start { ms, generation } = req {
            let handle = self.qt_thread();
            let timer = SystemClock.call_after(
                "Screen Saver Mode in use",
                Duration::from_millis(u64::try_from(ms).unwrap_or(50)),
                Box::new(move || {
                    let _ = handle.queue(move |model| model.expire_in_use(generation));
                }),
            );
            self.as_mut().rust_mut().in_use_timer = Some(timer);
        }
    }

    fn expire_in_use(self: Pin<&mut Self>, generation: u64) {
        self.with((), |st, be| st.expire_in_use(be, generation));
    }

    fn expire_in_use_now(self: Pin<&mut Self>) {
        let generation = self.st.in_use_generation();
        self.expire_in_use(generation);
    }

    fn in_use_timer_active(&self) -> bool {
        self.st.in_use_active()
    }

    fn in_use_timer_interval(&self) -> i32 {
        small(self.st.in_use_interval())
    }

    fn reading_inputs(&self) -> bool {
        self.st.reading_inputs()
    }

    fn set_enabled(self: Pin<&mut Self>, on: bool) {
        self.with((), |st, be| st.set_bool(be, w::ENABLED, on));
    }
    fn set_saver_on(self: Pin<&mut Self>, on: bool) {
        self.with((), |st, be| st.set_bool(be, w::SAVER_ON, on));
    }
    fn set_off_on(self: Pin<&mut Self>, on: bool) {
        self.with((), |st, be| st.set_bool(be, w::OFF_ON, on));
    }
    fn set_hold_fullscreen(self: Pin<&mut Self>, on: bool) {
        self.with((), |st, be| st.set_bool(be, w::HOLD_FULLSCREEN, on));
    }
    fn set_hold_controller(self: Pin<&mut Self>, on: bool) {
        self.with((), |st, be| st.set_hold_controller(be, on));
    }
    fn set_controller_movement_pct(self: Pin<&mut Self>, pct: i32) {
        self.with((), |st, be| {
            st.set_clamped(be, w::CONTROLLER_MOVEMENT, i64::from(pct))
        });
    }
    fn set_controller_hold_min(self: Pin<&mut Self>, minutes: i32) {
        self.with((), |st, be| {
            st.set_clamped(be, w::CONTROLLER_HOLD, i64::from(minutes))
        });
    }
    fn set_devices_wait_s(self: Pin<&mut Self>, seconds: i32) {
        self.with((), |st, be| {
            st.set_clamped(be, w::DEVICES_WAIT, i64::from(seconds))
        });
    }
    fn test_now(self: Pin<&mut Self>) {
        self.with((), |st, be| st.test_now(be));
    }
    fn cancel_test(self: Pin<&mut Self>) {
        self.with((), |st, be| st.cancel_test(be));
    }
    fn set_saver_wait_text(self: Pin<&mut Self>, text: &QString) -> bool {
        let text = text.to_string();
        self.with(false, |st, be| {
            st.set_wait(be, "setSaverWaitText", w::SAVER_WAIT, &text)
        })
    }
    fn clear_saver_wait(self: Pin<&mut Self>) {
        self.with((), |st, be| {
            st.set_wait(be, "clearSaverWait", w::SAVER_WAIT, "");
        });
    }
    fn set_off_wait_text(self: Pin<&mut Self>, text: &QString) -> bool {
        let text = text.to_string();
        self.with(false, |st, be| {
            st.set_wait(be, "setOffWaitText", w::OFF_WAIT, &text)
        })
    }
    fn clear_off_wait(self: Pin<&mut Self>) {
        self.with((), |st, be| {
            st.set_wait(be, "clearOffWait", w::OFF_WAIT, "");
        });
    }

    fn set_open(mut self: Pin<&mut Self>, is_open: bool) {
        self.as_mut().with((), |st, be| st.set_open(be, is_open));
        if is_open {
            // QTimer.start() restarts a running timer.
            let generation = {
                let mut rust = self.as_mut().rust_mut();
                rust.poll_gen += 1;
                rust.poll_gen
            };
            self.schedule_poll(generation);
        } else {
            self.as_mut().rust_mut().poll_gen += 1;
        }
    }

    /// Queues the next status read after 1 s (the poll interval).
    fn schedule_poll(self: Pin<&mut Self>, generation: u64) {
        let handle = self.qt_thread();
        let _ = SystemClock.call_after(
            "Screen Saver Mode status",
            Duration::from_millis(w::POLL_MS),
            Box::new(move || {
                let _ = handle.queue(move |model| model.poll(generation));
            }),
        );
    }

    fn poll(mut self: Pin<&mut Self>, generation: u64) {
        if self.poll_gen != generation || !self.st.polling() {
            return;
        }
        self.as_mut().refresh_status();
        self.schedule_poll(generation);
    }

    fn refresh_status(self: Pin<&mut Self>) {
        self.with((), |st, be| st.refresh_status(be));
    }
    fn retry_devices(self: Pin<&mut Self>) {
        self.with((), |st, be| st.retry_devices(be));
    }
    fn try_again(self: Pin<&mut Self>) {
        self.with((), |st, be| st.try_again(be));
    }
    fn set_device_choice(self: Pin<&mut Self>, key: &QString, choice: &QString) {
        let (key, choice) = (key.to_string(), choice.to_string());
        self.with((), |st, be| st.set_device_choice(be, &key, &choice));
    }
    fn remove_device(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with((), |st, be| st.remove_device(be, &key));
    }
    fn refresh_devices(self: Pin<&mut Self>) {
        self.with((), |st, be| st.refresh_devices(be));
    }
    fn set_wake_selected(self: Pin<&mut Self>, physical_id: &QString, selected: bool) {
        let id = physical_id.to_string();
        self.with((), |st, be| st.set_wake_selected(be, &id, selected));
    }
    fn wake_tab_open(self: Pin<&mut Self>, is_open: bool) {
        self.with((), |st, be| st.wake_tab_open(be, is_open));
    }
    fn is_ignored_any(&self, name: &QString) -> bool {
        self.st.is_ignored(&name.to_string(), "")
    }
    fn is_ignored(&self, name: &QString, kind: &QString) -> bool {
        self.st.is_ignored(&name.to_string(), &kind.to_string())
    }
    fn refresh_programs(self: Pin<&mut Self>) {
        self.with((), |st, be| st.refresh(be, PROGRAMS));
    }
    fn refresh_system(self: Pin<&mut Self>) {
        self.with((), |st, be| st.refresh(be, SYSTEM));
    }
    fn set_ignored_program(self: Pin<&mut Self>, name: &QString, ignored: bool) {
        let name = name.to_string();
        self.with((), |st, be| {
            st.set_ignored(be, &name, ignored, w::KIND_PROCESS)
        });
    }
    fn set_ignored(self: Pin<&mut Self>, name: &QString, ignored: bool, kind: &QString) {
        let (name, kind) = (name.to_string(), kind.to_string());
        self.with((), |st, be| st.set_ignored(be, &name, ignored, &kind));
    }
    fn on_config(self: Pin<&mut Self>) {
        self.with((), |st, be| st.on_config(be));
    }
    fn on_press(self: Pin<&mut Self>, physical_id: &QString, kind: &QString, now: f64) {
        let (id, kind) = (physical_id.to_string(), kind.to_string());
        self.with((), |st, be| st.on_press(be, &id, &kind, now));
    }
    fn on_activity(self: Pin<&mut Self>, physical_id: &QString, now: f64) {
        let id = physical_id.to_string();
        self.with((), |st, be| st.on_activity(be, &id, now));
    }
    fn devices_replugged(self: Pin<&mut Self>) {
        self.with((), |st, _| st.devices_changed());
    }
    /// An event the program sent, from another thread (queued to this model's thread).
    fn take_event(self: Pin<&mut Self>, core: Core) {
        self.with((), |st, be| apply(st, be, core));
    }
}

/// Does what the program told the window.
fn apply(st: &mut ScreenSaverState, be: &dyn ScreenSaverBackend, core: Core) {
    match core {
        Core::Config => st.on_config(be),
        Core::Devices => st.devices_changed(),
        Core::Press { id, kind, now } => st.on_press(be, &id, &kind, now),
        Core::Activity { id, now } => st.on_activity(be, &id, now),
    }
}

/// Runs `f` on every live model (queued to its Qt thread; any thread may call this).
fn each(f: impl Fn(Pin<&mut qobject::ScreenSaverModeModel>) + Clone + Send + 'static) {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|(_, handle)| {
        let f = f.clone();
        handle.queue(f).is_ok()
    });
}

/// Tells every window what the program told it, at once as the notice handlers and the
/// core's listeners ran: on the Qt thread each model takes it in the call. A model in the
/// middle of a changing step takes it at the end of that step, before the step's signals
/// (the model's state can't be entered twice); one in the middle of a read has it queued to
/// it (one event-loop pass later). From another thread it is queued to every model.
fn deliver(core: Core) {
    let (kind, id, what, now) = match &core {
        Core::Config => (0, String::new(), String::new(), 0.0),
        Core::Devices => (1, String::new(), String::new(), 0.0),
        Core::Press { id, kind, now } => (2, id.clone(), kind.clone(), *now),
        Core::Activity { id, now } => (3, id.clone(), String::new(), *now),
    };
    let busy = BUSY.get();
    let skip = busy.map_or(0, |b| b.model);
    let (id, what) = (QString::from(id.as_str()), QString::from(what.as_str()));
    if !qobject::ssm_deliver(kind, &id, &what, now, skip) {
        each(move |model| model.take_event(core.clone()));
        return;
    }
    match busy {
        Some(Busy {
            model,
            changing: true,
        }) => PENDING.with(|pending| pending.borrow_mut().push((model, core))),
        Some(Busy { model, .. }) => {
            let live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((_, handle)) = live.iter().find(|(id, _)| *id == model) {
                let _ = handle.queue(move |m| m.take_event(core));
            }
        }
        None => {}
    }
}

/// `signal.configChanged` (History put settings back): every live model reads again.
pub fn config_changed() {
    deliver(Core::Config);
}

/// `device_change_event`: a model with the Wake PC tab open reads the keyboards and
/// mice again.
pub fn devices_changed() {
    deliver(Core::Devices);
}

/// `clock.monotonic()` now (0 without a backend): the time a listener call happened.
fn now() -> f64 {
    state::backend().map_or(0.0, |be| be.monotonic())
}

/// The core's press listener (S30): a key or button pressed on `physical_id`.
pub fn press(physical_id: &str, kind: &str) {
    deliver(Core::Press {
        id: physical_id.to_owned(),
        kind: kind.to_owned(),
        now: now(),
    });
}

/// The core's activity listener (S33): any input from `physical_id`.
pub fn activity(physical_id: &str) {
    deliver(Core::Activity {
        id: physical_id.to_owned(),
        now: now(),
    });
}

#[cfg(test)]
mod tests {
    use gremlin_os_win::power_requests::{
        merge, parse_override_types, parse_overrides, parse_requests, split,
    };

    use crate::screen_saver_window::{self as w, ProgramInfo, RequestsResult, PROGRAMS, SYSTEM};

    /// A Refresh Programs scan the way the backend reads it: powercfg's requests and overrides
    /// text through parse, merge and split, then each list through the real row builder.
    fn both_lists(requests: &str, overrides: &str) -> Vec<w::ProgramRow> {
        let rows = merge(
            parse_requests(requests),
            &parse_overrides(overrides),
            Some(&parse_override_types(overrides)),
        );
        let (display, system) = split(&rows, &|_| {});
        let mut out = Vec::new();
        for (which, list) in [(PROGRAMS, display), (SYSTEM, system)] {
            let infos: Vec<ProgramInfo> = list
                .into_iter()
                .map(|p| ProgramInfo {
                    name: p.name,
                    path: p.path,
                    kinds: p.kinds,
                    ignored: p.ignored,
                    kind: p.kind,
                    detail: p.detail,
                    also_awake: p.also_awake,
                })
                .collect();
            let step = w::take_requests(which, &RequestsResult::Rows(infos), "12:00");
            out.extend(step.rows.unwrap_or_default());
        }
        out
    }

    /// The QML row key is `<kind>:<name>` and a lookup finds the row by it, so no two rows of the
    /// Programs and System lists may share a kind and a name (in any letter case). The sample has
    /// one name under three kinds, one process asked twice (the scan keeps one), and an ignored
    /// caller that is not asking now.
    #[test]
    fn programs_and_system_rows_never_share_kind_and_name() {
        let requests = "DISPLAY:\n[PROCESS] C:\\Games\\a.exe\n[PROCESS] D:\\Old\\A.exe\n[SERVICE] a.exe\nSYSTEM:\n[SERVICE] Svc\n[DRIVER] a.exe\n";
        let overrides = "[PROCESS]\nold.exe DISPLAY\n[SERVICE]\nSvc SYSTEM\n";
        let rows = both_lists(requests, overrides);
        assert_eq!(rows.len(), 5, "{rows:?}");
        let mut keys: Vec<(String, String)> = rows
            .iter()
            .map(|r| (r.kind.clone(), r.name.to_lowercase()))
            .collect();
        keys.sort();
        let total = keys.len();
        keys.dedup();
        assert_eq!(
            keys.len(),
            total,
            "two rows share a kind and name: {rows:?}"
        );
    }
}
