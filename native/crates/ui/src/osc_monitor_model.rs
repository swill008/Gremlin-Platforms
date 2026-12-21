// SPDX-License-Identifier: GPL-3.0-only

//! `OscMonitorModel`: the OSC Monitor's list (09 S138, D-09-OSC-MONITOR), made by QML
//! (`OscMonitorModel {}`, `import Gremlin.Backend`) in `OscMonitorPanel.qml`. Moved from
//! `gremlin/ui/osc_monitor_model.py`; the rules are in [`crate::osc_monitor_window`].
//! While `active` it holds OSC's port open (the runtime's `hold_open`) and takes each message
//! the traffic log notes: Python's listener calls `gremlin_ui.osc_monitor_note` on the main
//! thread and every active model takes it at the end of that step (queued to its thread).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("gremlin_ui_osc_monitor.h");

        /// Lists a model for direct delivery (`osc_live.cpp`).
        #[cxx_name = "gremlin_ui_osc_monitor_register"]
        fn osc_monitor_register(model: &OscMonitorModel);
        /// Calls every listed model's `_onNote` now; false when this is not their thread.
        #[cxx_name = "gremlin_ui_osc_monitor_deliver"]
        fn osc_monitor_deliver(entry: &QString) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(bool, paused, READ, WRITE = set_paused, NOTIFY = paused_changed)]
        #[qproperty(QString, filter_text, READ, WRITE = set_filter_text, NOTIFY = filter_text_changed)]
        #[qproperty(bool, show_outgoing, READ, WRITE = set_show_outgoing, NOTIFY = show_outgoing_changed)]
        #[qproperty(bool, active, READ, WRITE = set_active, NOTIFY = active_changed)]
        #[qproperty(i32, count, READ, NOTIFY = count_changed)]
        type OscMonitorModel = super::OscMonitorModelRust;

        #[qsignal]
        fn paused_changed(self: Pin<&mut OscMonitorModel>);

        #[qsignal]
        fn filter_text_changed(self: Pin<&mut OscMonitorModel>);

        #[qsignal]
        fn show_outgoing_changed(self: Pin<&mut OscMonitorModel>);

        #[qsignal]
        fn active_changed(self: Pin<&mut OscMonitorModel>);

        #[qsignal]
        fn count_changed(self: Pin<&mut OscMonitorModel>);

        #[cxx_override]
        fn row_count(self: &OscMonitorModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &OscMonitorModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &OscMonitorModel) -> QHash_i32_QByteArray;

        /// The property setters.
        fn set_paused(self: Pin<&mut OscMonitorModel>, on: bool);
        fn set_filter_text(self: Pin<&mut OscMonitorModel>, text: &QString);
        fn set_show_outgoing(self: Pin<&mut OscMonitorModel>, on: bool);
        fn set_active(self: Pin<&mut OscMonitorModel>, on: bool);

        /// A message from the traffic log (the entry's JSON); the Python listener's call.
        #[qinvokable]
        #[cxx_name = "_onNote"]
        fn on_note(self: Pin<&mut OscMonitorModel>, entry: &QString);

        /// Lets go of the port when the panel goes away.
        #[qinvokable]
        fn release(self: Pin<&mut OscMonitorModel>);

        #[qinvokable]
        fn clear(self: Pin<&mut OscMonitorModel>);

        /// "Add as input...": the Add window's settings for a "no input" row ({} for any
        /// other row).
        #[qinvokable]
        fn add_settings(self: &OscMonitorModel, row: i32) -> QVariant;

        /// The row menu's "Allow this sender": "" when added or already there, else why.
        #[qinvokable]
        fn allow_sender(self: &OscMonitorModel, host: &QString) -> QString;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut OscMonitorModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut OscMonitorModel>);

        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut OscMonitorModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[inherit]
        fn end_insert_rows(self: Pin<&mut OscMonitorModel>);

        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut OscMonitorModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[inherit]
        fn end_remove_rows(self: Pin<&mut OscMonitorModel>);
    }

    impl cxx_qt::Threading for OscMonitorModel {}
    impl cxx_qt::Initialize for OscMonitorModel {}
}

use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QMap, QMapPair_QString_QVariant, QModelIndex,
    QString, QVariant,
};
use serde_json::Value;

use crate::osc_monitor_window::{self as win, Cell, Entry, Monitor, Step};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `OscMonitorModel`.
pub struct OscMonitorModelRust {
    st: Monitor,
    paused: bool,
    filter_text: QString,
    show_outgoing: bool,
    active: bool,
    count: i32,
}

/// Counts the models made (the port holder's token).
static MADE: AtomicU64 = AtomicU64::new(0);

impl Default for OscMonitorModelRust {
    fn default() -> Self {
        let n = MADE.fetch_add(1, Ordering::Relaxed) + 1;
        Self {
            st: Monitor::new(format!("osc-monitor-{n}")),
            paused: false,
            filter_text: QString::default(),
            show_outgoing: true,
            active: false,
            count: 0,
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::OscMonitorModel>>> = Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::OscMonitorModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::osc_monitor_register(&self);
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

thread_local! {
    /// Models in the middle of a call to the monitor backend (they can't be entered again at
    /// once).
    static IN_BACKEND_CALL: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Marks the current thread as inside a model's call to the monitor backend until dropped:
/// a message noted meanwhile is queued, not delivered into the busy model.
struct InBackendCall;

impl InBackendCall {
    fn enter() -> InBackendCall {
        IN_BACKEND_CALL.with(|n| n.set(n.get() + 1));
        InBackendCall
    }
}

impl Drop for InBackendCall {
    fn drop(&mut self) {
        IN_BACKEND_CALL.with(|n| n.set(n.get() - 1));
    }
}

/// The traffic log noted a message (Python's listener): on the Qt thread every active model
/// takes it in the call, as the Python model did; from another thread, or while a model is
/// in the middle of a backend call (it can't be entered twice), it is queued to every
/// model and arrives at the end of the current step.
pub fn note(entry: &Entry, json: &str) {
    if IN_BACKEND_CALL.with(std::cell::Cell::get) == 0
        && qobject::osc_monitor_deliver(&QString::from(json))
    {
        return;
    }
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        let entry = entry.clone();
        handle.queue(move |model| model.took(entry)).is_ok()
    });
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
        Value::String(s) => QVariant::from(&QString::from(s.as_str())),
        Value::Array(items) => {
            let mut list = cxx_qt_lib::QList::<QVariant>::default();
            for item in items {
                list.append(variant_of(item));
            }
            QVariant::from(&list)
        }
        Value::Object(map) => {
            let mut out = VariantMap::default();
            for (key, value) in map {
                out.insert(QString::from(key.as_str()), variant_of(value));
            }
            QVariant::from(&out)
        }
    }
}

impl qobject::OscMonitorModel {
    fn row_count(&self, parent: &QModelIndex) -> i32 {
        if parent.is_valid() {
            0
        } else {
            self.st.row_count() as i32
        }
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        if !index.is_valid() {
            return QVariant::default();
        }
        match self.st.data(row, role) {
            Some(Cell::Text(t)) => QVariant::from(&QString::from(t.as_str())),
            Some(Cell::Bool(b)) => QVariant::from(&b),
            None => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (i, name) in win::ROLES.iter().enumerate() {
            roles.insert(win::USER_ROLE + 1 + i as i32, QByteArray::from(*name));
        }
        roles
    }

    /// `countChanged` (always announced, like the Python model).
    fn sync_count(mut self: Pin<&mut Self>) {
        let n = self.st.count() as i32;
        self.as_mut().rust_mut().count = n;
        self.count_changed();
    }

    /// `_rebuild`.
    fn rebuild(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().st.rebuild();
        self.as_mut().end_reset_model();
        self.sync_count();
    }

    fn set_paused(mut self: Pin<&mut Self>, on: bool) {
        if self.as_mut().rust_mut().st.set_paused(on) {
            self.as_mut().rust_mut().paused = on;
            self.paused_changed();
        }
    }

    fn set_filter_text(mut self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        if self.as_mut().rust_mut().st.set_filter(&text) {
            self.as_mut().rebuild();
            self.as_mut().rust_mut().filter_text = QString::from(text.as_str());
            self.filter_text_changed();
        }
    }

    fn set_show_outgoing(mut self: Pin<&mut Self>, on: bool) {
        if self.as_mut().rust_mut().st.set_show_outgoing(on) {
            self.as_mut().rebuild();
            self.as_mut().rust_mut().show_outgoing = on;
            self.show_outgoing_changed();
        }
    }

    /// `_set_active`: on, the messages kept so far show and the port is held open.
    fn set_active(mut self: Pin<&mut Self>, on: bool) {
        let _call = InBackendCall::enter();
        let backend = win::monitor_backend();
        let changed = self.as_mut().rust_mut().st.set_active(on, || {
            backend.as_ref().map(|b| b.recent()).unwrap_or_default()
        });
        if !changed {
            return;
        }
        self.as_mut().rust_mut().active = on;
        let token = self.st.token().to_owned();
        if on {
            self.as_mut().rebuild();
            if let Some(be) = &backend {
                be.listen(true);
                be.hold_open(&token);
            }
        } else if let Some(be) = &backend {
            be.listen(false);
            be.release_open(&token);
        }
        self.active_changed();
    }

    /// `_on_note`.
    fn on_note(self: Pin<&mut Self>, entry: &QString) {
        if let Some(entry) = Entry::from_json(&entry.to_string()) {
            self.took(entry);
        }
    }

    fn release(self: Pin<&mut Self>) {
        self.set_active(false);
    }

    fn clear(mut self: Pin<&mut Self>) {
        let _call = InBackendCall::enter();
        if let Some(be) = win::monitor_backend() {
            be.clear();
        }
        self.as_mut().rust_mut().st.forget_all();
        self.rebuild();
    }

    fn add_settings(&self, row: i32) -> QVariant {
        variant_of(&self.st.add_settings(row))
    }

    fn allow_sender(&self, host: &QString) -> QString {
        let _call = InBackendCall::enter();
        let why = win::monitor_backend().map(|b| b.allow_sender(&host.to_string()));
        QString::from(why.unwrap_or_default().as_str())
    }

    /// `_on_note`: a message arrived (only while active).
    fn took(mut self: Pin<&mut Self>, entry: Entry) {
        if !self.st.active() {
            return;
        }
        let address = entry.address.clone();
        let Some(steps) = self.as_mut().rust_mut().st.note(entry) else {
            let _call = InBackendCall::enter();
            if let Some(be) = win::monitor_backend() {
                be.paused_note(&address);
            }
            return;
        };
        for step in steps {
            match step {
                Step::RemoveHead => {
                    self.as_mut()
                        .begin_remove_rows(&QModelIndex::default(), 0, 0);
                    self.as_mut().rust_mut().st.apply(step);
                    self.as_mut().end_remove_rows();
                }
                Step::Insert(_) => {
                    let row = self.st.row_count() as i32;
                    self.as_mut()
                        .begin_insert_rows(&QModelIndex::default(), row, row);
                    self.as_mut().rust_mut().st.apply(step);
                    self.as_mut().end_insert_rows();
                }
            }
        }
        self.sync_count();
    }
}
