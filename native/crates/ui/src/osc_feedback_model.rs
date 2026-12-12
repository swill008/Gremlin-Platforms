// SPDX-License-Identifier: GPL-3.0-only

//! `OscFeedbackModel`: the Feedback section of OSC's Module Setup (09 D-09-OSC-FEEDBACK),
//! made by QML (`OscFeedbackModel {}`, `import Gremlin.Backend`). Moved from
//! `gremlin/ui/osc_feedback_model.py`; the rules are in [`crate::osc_feedback_window`]. OSC's
//! file and the other owners stay in Python (`rust_install._OscFeedbackBackend`); Python's
//! `oscFeedbackChanged`, `oscServerSettingsChanged`, `oscDeviceReloaded` and
//! `logicalDeviceModified` notices reach every live model through
//! `gremlin_ui.osc_feedback_reload` and `osc_feedback_logical` (queued: they often come from
//! a write the model itself is making).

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
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
        include!("gremlin_ui_osc.h");

        /// Lists a model (a number above 0, in creation order) for direct delivery
        /// (`osc_live.cpp`).
        #[cxx_name = "gremlin_ui_osc_feedback_register"]
        fn osc_feedback_register(model: &OscFeedbackModel, id: u64);
        /// Calls model `id`'s `reload` now; false when this is not the models' thread.
        #[cxx_name = "gremlin_ui_osc_feedback_deliver"]
        fn osc_feedback_deliver(id: u64) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, feedback_enabled, READ = get_feedback_enabled, NOTIFY = changed)]
        #[qproperty(bool, resend_run, READ = get_resend_run, NOTIFY = changed)]
        #[qproperty(bool, resend_mode, READ = get_resend_mode, NOTIFY = changed)]
        #[qproperty(bool, resend_profile, READ = get_resend_profile, NOTIFY = changed)]
        #[qproperty(bool, sync_enabled, READ = get_sync_enabled, NOTIFY = changed)]
        #[qproperty(QString, sync_address, READ = get_sync_address, NOTIFY = changed)]
        #[qproperty(QString, feedback_rate, READ = get_feedback_rate, NOTIFY = changed)]
        #[qproperty(QString, message, READ = get_message, NOTIFY = message_changed)]
        #[qproperty(QList_QVariant, kind_choices, READ = get_kind_choices, CONSTANT)]
        #[qproperty(QList_QVariant, type_choices, READ = get_type_choices, CONSTANT)]
        #[qproperty(QList_QVariant, target_choices, READ = get_target_choices, NOTIFY = changed)]
        #[qproperty(QList_QVariant, vjoy_choices, READ = get_vjoy_choices, NOTIFY = changed)]
        #[qproperty(QList_QVariant, logical_choices, READ = get_logical_choices, NOTIFY = changed)]
        #[qproperty(QList_QVariant, osc_choices, READ = get_osc_choices, NOTIFY = changed)]
        #[qproperty(QList_QVariant, action_choices, READ = get_action_choices, NOTIFY = changed)]
        #[qproperty(QList_QVariant, rows, READ = get_rows, NOTIFY = changed)]
        type OscFeedbackModel = super::OscFeedbackModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut OscFeedbackModel>);
        #[qsignal]
        fn message_changed(self: Pin<&mut OscFeedbackModel>);

        fn get_feedback_enabled(self: &OscFeedbackModel) -> bool;
        fn get_resend_run(self: &OscFeedbackModel) -> bool;
        fn get_resend_mode(self: &OscFeedbackModel) -> bool;
        fn get_resend_profile(self: &OscFeedbackModel) -> bool;
        fn get_sync_enabled(self: &OscFeedbackModel) -> bool;
        fn get_sync_address(self: &OscFeedbackModel) -> QString;
        fn get_feedback_rate(self: &OscFeedbackModel) -> QString;
        fn get_message(self: &OscFeedbackModel) -> QString;
        fn get_kind_choices(self: &OscFeedbackModel) -> QList_QVariant;
        fn get_type_choices(self: &OscFeedbackModel) -> QList_QVariant;
        fn get_target_choices(self: &OscFeedbackModel) -> QList_QVariant;
        fn get_vjoy_choices(self: &OscFeedbackModel) -> QList_QVariant;
        fn get_logical_choices(self: &OscFeedbackModel) -> QList_QVariant;
        fn get_osc_choices(self: &OscFeedbackModel) -> QList_QVariant;
        fn get_action_choices(self: &OscFeedbackModel) -> QList_QVariant;
        fn get_rows(self: &OscFeedbackModel) -> QList_QVariant;

        #[qinvokable]
        fn reload(self: Pin<&mut OscFeedbackModel>);
        #[qinvokable]
        fn set_setting(self: Pin<&mut OscFeedbackModel>, key: &QString, value: &QVariant) -> bool;
        #[qinvokable]
        fn add_row(self: Pin<&mut OscFeedbackModel>) -> bool;
        #[qinvokable]
        fn add_template_row(
            self: Pin<&mut OscFeedbackModel>,
            kind: &QString,
            params: &QMap_QString_QVariant,
        ) -> QString;
        #[qinvokable]
        fn remove_row(self: Pin<&mut OscFeedbackModel>, index: i32) -> bool;
        #[qinvokable]
        fn set_row_value(
            self: Pin<&mut OscFeedbackModel>,
            index: i32,
            key: &QString,
            value: &QVariant,
        ) -> bool;
    }

    impl cxx_qt::Threading for OscFeedbackModel {}
    impl cxx_qt::Initialize for OscFeedbackModel {}
}

use std::cell::RefCell;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use gremlin_core::py_repr::float_repr;
use serde_json::{json, Map, Value};

use crate::osc_feedback_window::{self as win, Arg, Event, Feedback};
use crate::py_value::{is_held, plain_number, Raise};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `OscFeedbackModel`.
pub struct OscFeedbackModelRust {
    st: Feedback,
    /// This model's number in [`LIVE`], [`MIDSTEP`] and the C++ registry.
    id: u64,
}

impl Default for OscFeedbackModelRust {
    fn default() -> Self {
        Self {
            st: Feedback::default(),
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed) + 1,
        }
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

type Live = Vec<(u64, cxx_qt::CxxQtThread<qobject::OscFeedbackModel>)>;

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Live> = Mutex::new(Vec::new());

thread_local! {
    /// The models in the middle of a step on this thread, outermost first. A step calls into
    /// Python, whose signal handlers run inside the call: the notice for the model that made
    /// the call waits in [`PENDING`], and that model runs it right after the call.
    static MIDSTEP: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static PENDING: RefCell<Vec<win::Notice>> = const { RefCell::new(Vec::new()) };
    /// Notices for models that were mid-step but not the one that made the call: each gets
    /// them as it leaves its step.
    static OTHERS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// Marks a model as in the middle of a step until dropped.
struct Midstep;

impl Midstep {
    fn enter(id: u64) -> Midstep {
        MIDSTEP.with(|m| m.borrow_mut().push(id));
        Midstep
    }
}

impl Drop for Midstep {
    fn drop(&mut self) {
        MIDSTEP.with(|m| m.borrow_mut().pop());
    }
}

fn writer() -> u64 {
    MIDSTEP.with(|m| m.borrow().last().copied().unwrap_or(0))
}

/// The notices that came in during the call that just ended (for the model that made it).
pub fn take_notices() -> Vec<win::Notice> {
    PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

/// The notice reaches every model whose number passes `which`, in the order they were made:
/// on the Qt thread each takes it in the call; a model in the middle of a step gets it as it
/// leaves that step; from another thread it is queued to the model's thread.
fn fan_out(which: impl Fn(u64) -> bool) {
    let models: Live = LIVE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mid = MIDSTEP.with(|m| m.borrow().clone());
    for (id, handle) in models {
        if !which(id) {
            continue;
        }
        if mid.contains(&id) {
            OTHERS.with(|o| o.borrow_mut().push(id));
            continue;
        }
        if !qobject::osc_feedback_deliver(id) {
            let _ = handle.queue(|model| model.reload());
        }
    }
}

/// Python's feedback, server-settings and device-reload notices. While a model is in a call
/// into Python it takes the notice right after the call and the others hear it around that
/// (`notice_start`, `notice_done`); with no model mid-step every model takes it now.
pub fn reload_all() {
    if writer() == 0 {
        fan_out(|_| true);
    } else {
        PENDING.with(|p| p.borrow_mut().push(win::Notice::Reload));
    }
}

/// Python's `logicalDeviceModified`: the Logical Device names come from memory, so the page is
/// told its choices may have changed.
pub fn logical_all() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|(_, handle)| handle.queue(|model| model.changed()).is_ok());
}

impl cxx_qt::Initialize for qobject::OscFeedbackModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let id = self.id;
        if let Some(be) = win::backend() {
            let st = {
                let _mid = Midstep::enter(id);
                Feedback::new(be.as_ref())
            };
            take_notices();
            self.as_mut().rust_mut().st = st;
        }
        qobject::osc_feedback_register(&self, id);
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push((id, self.qt_thread()));
    }
}

/// A value from QML as Python's `str()` and `bool()` of it.
fn arg_of(v: &QVariant) -> Arg {
    match v.type_name() {
        "bool" => Arg::flag(v.value_or_default::<bool>()),
        "int" => {
            let n = v.value_or_default::<i32>();
            Arg {
                text: n.to_string(),
                truthy: n != 0,
            }
        }
        "qlonglong" => {
            let n = v.value_or_default::<i64>();
            Arg {
                text: n.to_string(),
                truthy: n != 0,
            }
        }
        "double" => {
            let d = v.value_or_default::<f64>();
            Arg {
                text: float_repr(d),
                truthy: d != 0.0,
            }
        }
        "QString" => Arg::text(&v.value_or_default::<QString>().to_string()),
        // None, or a type QML doesn't send here.
        _ => Arg {
            text: String::new(),
            truthy: false,
        },
    }
}

fn json_of(v: &QVariant) -> Value {
    match v.type_name() {
        "bool" => json!(v.value_or_default::<bool>()),
        "int" => json!(v.value_or_default::<i32>()),
        "qlonglong" => json!(v.value_or_default::<i64>()),
        "double" => json!(v.value_or_default::<f64>()),
        "QString" => json!(v.value_or_default::<QString>().to_string()),
        _ => Value::Null,
    }
}

fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => match i32::try_from(i) {
                Ok(small) => QVariant::from(&small),
                Err(_) => QVariant::from(&i),
            },
            None => QVariant::from(&n.as_f64().unwrap_or(0.0)),
        },
        // A held wide int or non-finite float: a number for QML.
        Value::String(s) if is_held(s) => QVariant::from(&plain_number(value).unwrap_or(0.0)),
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

fn list_of(values: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for v in values {
        list.append(variant_of(v));
    }
    list
}

fn pairs(p: &[(&str, &str)]) -> QList<QVariant> {
    list_of(
        &p.iter()
            .map(|(v, t)| json!({"value": v, "text": t}))
            .collect::<Vec<_>>(),
    )
}

impl qobject::OscFeedbackModel {
    fn get_feedback_enabled(&self) -> bool {
        self.st.flag("feedback_enabled")
    }
    fn get_resend_run(&self) -> bool {
        self.st.flag("resend_run")
    }
    fn get_resend_mode(&self) -> bool {
        self.st.flag("resend_mode")
    }
    fn get_resend_profile(&self) -> bool {
        self.st.flag("resend_profile")
    }
    fn get_sync_enabled(&self) -> bool {
        self.st.flag("sync_enabled")
    }
    fn get_sync_address(&self) -> QString {
        QString::from(self.st.text("sync_address").as_str())
    }
    fn get_feedback_rate(&self) -> QString {
        QString::from(self.st.text("feedback_rate").as_str())
    }
    fn get_message(&self) -> QString {
        QString::from(self.st.message())
    }
    fn get_kind_choices(&self) -> QList<QVariant> {
        pairs(&win::KIND_LABELS)
    }
    fn get_type_choices(&self) -> QList<QVariant> {
        pairs(&win::TYPE_LABELS)
    }
    fn get_target_choices(&self) -> QList<QVariant> {
        list_of(&self.st.target_choices())
    }
    fn get_vjoy_choices(&self) -> QList<QVariant> {
        let ids = win::backend().map(|b| b.vjoy_ids()).unwrap_or_default();
        list_of(
            &ids.iter()
                .map(|i| json!({"value": i, "text": format!("vJoy {i}")}))
                .collect::<Vec<_>>(),
        )
    }
    fn get_logical_choices(&self) -> QList<QVariant> {
        list_of(
            &win::backend()
                .map(|b| b.logical_choices())
                .unwrap_or_default(),
        )
    }
    fn get_osc_choices(&self) -> QList<QVariant> {
        list_of(&win::backend().map(|b| b.osc_choices()).unwrap_or_default())
    }
    fn get_action_choices(&self) -> QList<QVariant> {
        list_of(
            &win::backend()
                .map(|b| b.action_choices())
                .unwrap_or_default(),
        )
    }
    fn get_rows(&self) -> QList<QVariant> {
        list_of(&self.st.rows())
    }

    fn announce_events(mut self: Pin<&mut Self>, events: Vec<Event>) {
        let me = self.id;
        for event in events {
            match event {
                Event::Changed => self.as_mut().changed(),
                Event::Message => self.as_mut().message_changed(),
                Event::NoticeStart => fan_out(|id| id < me),
                Event::NoticeDone => fan_out(|id| id > me),
            }
        }
    }

    /// Runs `f` on the state with the backend; no backend reads as refused.
    fn with<T: Default>(
        mut self: Pin<&mut Self>,
        f: impl FnOnce(&mut Feedback, &dyn win::FeedbackBackend) -> (T, Vec<Event>),
    ) -> T {
        let Some(be) = win::backend() else {
            return T::default();
        };
        let id = self.id;
        let (out, events) = {
            let _mid = Midstep::enter(id);
            let st = &mut self.as_mut().rust_mut().st;
            let (out, mut events) = f(st, be.as_ref());
            // What came in outside a call's own handling, as the step ends.
            st.drain(be.as_ref(), &mut events);
            let mine = OTHERS.with(|o| {
                let mut all = o.borrow_mut();
                let before = all.len();
                all.retain(|i| *i != id);
                before - all.len()
            });
            for _ in 0..mine {
                events.extend(st.reload(be.as_ref()));
            }
            (out, events)
        };
        self.announce_events(events);
        out
    }

    /// As [`with`](Self::with) for a slot that can raise where Python's did: the slot ends,
    /// the state stays, and the raise is logged as `<slot> raised: <Type>: <message>`
    /// (RUST-H8-SLOT-RAISE).
    fn with_raise<T: Default>(
        self: Pin<&mut Self>,
        slot: &str,
        f: impl FnOnce(&mut Feedback, &dyn win::FeedbackBackend) -> Result<(T, Vec<Event>), Raise>,
    ) -> T {
        let mut raised = None;
        let out = self.with(|st, be| match f(st, be) {
            Ok(done) => done,
            Err(raise) => {
                raised = Some(raise);
                (T::default(), Vec::new())
            }
        });
        if let Some(r) = raised {
            log::error!("OscFeedbackModel.{slot} raised: {}: {}", r.kind, r.message);
        }
        out
    }

    fn reload(self: Pin<&mut Self>) {
        self.with(|st, be| ((), st.reload(be)));
    }

    fn set_setting(self: Pin<&mut Self>, key: &QString, value: &QVariant) -> bool {
        let (key, arg) = (key.to_string(), arg_of(value));
        self.with_raise("setSetting", |st, be| st.set_setting(be, &key, &arg))
    }

    fn add_row(self: Pin<&mut Self>) -> bool {
        self.with(|st, be| st.add_row(be))
    }

    fn add_template_row(
        self: Pin<&mut Self>,
        kind: &QString,
        params: &QMap<QMapPair_QString_QVariant>,
    ) -> QString {
        let kind = kind.to_string();
        let mut map = Map::new();
        for (key, value) in params.iter() {
            map.insert(key.to_string(), json_of(value));
        }
        let text: String = self.with_raise("addTemplateRow", |st, be| {
            st.add_template_row(be, &kind, &map)
        });
        QString::from(text.as_str())
    }

    fn remove_row(self: Pin<&mut Self>, index: i32) -> bool {
        self.with(|st, be| st.remove_row(be, i64::from(index)))
    }

    fn set_row_value(self: Pin<&mut Self>, index: i32, key: &QString, value: &QVariant) -> bool {
        let (key, arg) = (key.to_string(), arg_of(value));
        self.with_raise("setRowValue", |st, be| {
            st.set_row_value(be, i64::from(index), &key, &arg)
        })
    }
}
