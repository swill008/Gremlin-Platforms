// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox page's five QML types (06), made by QML (`import Gremlin.Backend`): `XboxDriverStatus`,
//! `XboxOutputListModel`, `XboxPadSectionsModel`, `XboxPadChipsModel` and `XboxPadLive`. Moved
//! from `gremlin/ui/xbox_device_model.py`, `xbox_output_list.py` and `xbox_viewer.py` under the
//! same QML names; the rules are in [`crate::xbox_device_window`] and the program's side is its
//! `XboxBackend` (`_XboxBackend` in `gremlin/ui/rust_install.py`).
//!
//! Python tells the page when something changed: `gremlin_ui.xbox_page_changed(kind)` for the
//! signal hub's `bindingsChanged` ("bindings"), `deviceNamesChanged` ("names"),
//! `logicalDeviceModified` ("logical") and `xboxPadsChanged` ("pads"), and
//! `gremlin_ui.xbox_live_event(...)` for each input module event (from the input thread).
//! Timers are program-clock timers (50 ms live polls and axis repaint step) that queue onto the
//! model's thread; no Rust lock is held while Python is called.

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
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("gremlin_ui_xbox.h");

        /// Lists a model for direct delivery (`xbox_live.cpp`).
        #[cxx_name = "gremlin_ui_xbox_register_list"]
        fn xbox_register_list(model: &XboxOutputListModel);
        #[cxx_name = "gremlin_ui_xbox_register_sections"]
        fn xbox_register_sections(model: &XboxPadSectionsModel);
        #[cxx_name = "gremlin_ui_xbox_register_chips"]
        fn xbox_register_chips(model: &XboxPadChipsModel);
        #[cxx_name = "gremlin_ui_xbox_register_live"]
        fn xbox_register_live(model: &XboxPadLive);
        #[cxx_name = "gremlin_ui_xbox_live_seen"]
        fn xbox_live_seen(model: &XboxPadLive) -> bool;
        /// A signal hub notice to the models' slots, as Python's connections took it.
        #[cxx_name = "gremlin_ui_xbox_notice"]
        fn xbox_notice(notice: i32);
        /// An input module event to every `XboxPadLive`.
        #[cxx_name = "gremlin_ui_xbox_event"]
        fn xbox_event(
            guid: &QString,
            identifier: &QString,
            kind: &QString,
            value: f64,
            has_value: bool,
            pressed: bool,
            queued: bool,
        );
    }

    // The ViGEmBus line.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, installed, READ, NOTIFY = changed)]
        #[qproperty(bool, ready, READ, NOTIFY = changed)]
        #[qproperty(QString, driver_version, READ, NOTIFY = changed)]
        #[qproperty(QString, status_text, READ, NOTIFY = changed)]
        #[qproperty(QString, hint, READ, NOTIFY = changed)]
        type XboxDriverStatus = super::XboxDriverStatusRust;

        #[qsignal]
        fn changed(self: Pin<&mut XboxDriverStatus>);

        #[qinvokable]
        fn reload(self: Pin<&mut XboxDriverStatus>);

        #[qinvokable]
        fn open_download(self: &XboxDriverStatus);

        #[qinvokable]
        fn open_game_controllers(self: &XboxDriverStatus);
    }

    // The Output View's list of one pad.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, pad_id, READ, WRITE = set_pad_id, NOTIFY = pad_id_changed)]
        #[qproperty(bool, live_active, READ, WRITE = set_live_active, NOTIFY = live_active_changed)]
        #[qproperty(i32, stamp, READ, NOTIFY = stamp_changed)]
        #[qproperty(i32, parent_count, READ, NOTIFY = revision_changed)]
        #[qproperty(bool, can_undo, READ, NOTIFY = revision_changed)]
        #[qproperty(bool, can_redo, READ, NOTIFY = revision_changed)]
        #[qproperty(QString, undo_tip, READ, NOTIFY = revision_changed)]
        #[qproperty(QString, redo_tip, READ, NOTIFY = revision_changed)]
        #[qproperty(QString, last_change, READ, NOTIFY = revision_changed)]
        #[qproperty(QString, undone, READ, NOTIFY = revision_changed)]
        #[qproperty(QList_QVariant, type_choices, READ, CONSTANT)]
        #[qproperty(QList_QVariant, filters, READ, CONSTANT)]
        type XboxOutputListModel = super::XboxOutputListModelRust;

        #[qsignal]
        fn pad_id_changed(self: Pin<&mut XboxOutputListModel>);

        #[qsignal]
        fn revision_changed(self: Pin<&mut XboxOutputListModel>);

        #[qsignal]
        fn stamp_changed(self: Pin<&mut XboxOutputListModel>);

        #[qsignal]
        fn live_active_changed(self: Pin<&mut XboxOutputListModel>);

        #[cxx_override]
        fn row_count(self: &XboxOutputListModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &XboxOutputListModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &XboxOutputListModel) -> QHash_i32_QByteArray;

        fn set_pad_id(self: Pin<&mut XboxOutputListModel>, pad_id: i32);

        fn set_live_active(self: Pin<&mut XboxOutputListModel>, on: bool);

        #[qinvokable]
        fn reload(self: Pin<&mut XboxOutputListModel>);

        /// Python's `_reload_soon` slot: one read for a burst of notices.
        #[qinvokable]
        #[cxx_name = "_reloadSoon"]
        fn reload_soon(self: Pin<&mut XboxOutputListModel>);

        /// Python's `_poll_once` slot: reads what the output module sends now.
        #[qinvokable]
        #[cxx_name = "_pollOnce"]
        fn poll_once(self: Pin<&mut XboxOutputListModel>);

        #[qinvokable]
        fn set_filter(
            self: Pin<&mut XboxOutputListModel>,
            search: &QString,
            type_name: &QString,
            sending_only: bool,
        );

        /// Not on this view (no "Can't be sent" tick); kept for the shared bar.
        #[qinvokable]
        fn set_cant_send_only(self: Pin<&mut XboxOutputListModel>, on: bool);

        /// View only: nothing to undo.
        #[qinvokable]
        fn undo(self: Pin<&mut XboxOutputListModel>);

        /// View only: nothing to redo.
        #[qinvokable]
        fn redo(self: Pin<&mut XboxOutputListModel>);

        #[qinvokable]
        fn set_selection(self: Pin<&mut XboxOutputListModel>, keys: &QStringList);

        #[qinvokable]
        fn key_at(self: &XboxOutputListModel, row: i32) -> QString;

        /// The selected parent rows' keys (Python's `selected()`; the tests read it).
        #[qinvokable]
        fn selected(self: &XboxOutputListModel) -> QStringList;

        #[qinvokable]
        fn kind_at(self: &XboxOutputListModel, index: i32) -> QString;

        #[qinvokable]
        fn value_at(self: &XboxOutputListModel, index: i32) -> f64;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut XboxOutputListModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut XboxOutputListModel>);
    }

    // The Output View's pad sections.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, count, READ, NOTIFY = count_changed)]
        #[qproperty(QList_QVariant, type_choices, READ, CONSTANT)]
        #[qproperty(QList_QVariant, filters, READ, CONSTANT)]
        type XboxPadSectionsModel = super::XboxPadSectionsModelRust;

        #[qsignal]
        fn count_changed(self: Pin<&mut XboxPadSectionsModel>);

        #[cxx_override]
        fn row_count(self: &XboxPadSectionsModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &XboxPadSectionsModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &XboxPadSectionsModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn reload(self: Pin<&mut XboxPadSectionsModel>);

        /// Python's `_reload_soon` slot: one read for a burst of notices.
        #[qinvokable]
        #[cxx_name = "_reloadSoon"]
        fn reload_soon(self: Pin<&mut XboxPadSectionsModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut XboxPadSectionsModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut XboxPadSectionsModel>);

        #[inherit]
        fn index(
            self: &XboxPadSectionsModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut XboxPadSectionsModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    // The chip rows of one pad section.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, pad_id, READ, WRITE = set_pad_id, NOTIFY = pad_id_changed)]
        #[qproperty(i32, count, READ, NOTIFY = count_changed)]
        #[qproperty(i32, axis_lines, READ, NOTIFY = count_changed)]
        #[qproperty(i32, button_lines, READ, NOTIFY = count_changed)]
        type XboxPadChipsModel = super::XboxPadChipsModelRust;

        #[qsignal]
        fn pad_id_changed(self: Pin<&mut XboxPadChipsModel>);

        #[qsignal]
        fn count_changed(self: Pin<&mut XboxPadChipsModel>);

        #[cxx_override]
        fn row_count(self: &XboxPadChipsModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &XboxPadChipsModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &XboxPadChipsModel) -> QHash_i32_QByteArray;

        fn set_pad_id(self: Pin<&mut XboxPadChipsModel>, pad_id: i32);

        #[qinvokable]
        fn reload(self: Pin<&mut XboxPadChipsModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut XboxPadChipsModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut XboxPadChipsModel>);
    }

    // The live values of one pad section.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i32, pad_id, READ, WRITE = set_pad_id, NOTIFY = pad_id_changed)]
        #[qproperty(bool, active, READ, WRITE = set_active, NOTIFY = active_changed)]
        #[qproperty(i32, axis_stamp, READ, NOTIFY = axis_stamp_changed)]
        #[qproperty(i32, button_stamp, READ, NOTIFY = button_stamp_changed)]
        #[qproperty(i32, xbox_stamp, READ, NOTIFY = xbox_stamp_changed)]
        type XboxPadLive = super::XboxPadLiveRust;

        #[qsignal]
        fn pad_id_changed(self: Pin<&mut XboxPadLive>);

        #[qsignal]
        fn active_changed(self: Pin<&mut XboxPadLive>);

        #[qsignal]
        fn axis_stamp_changed(self: Pin<&mut XboxPadLive>);

        #[qsignal]
        fn button_stamp_changed(self: Pin<&mut XboxPadLive>);

        #[qsignal]
        fn xbox_stamp_changed(self: Pin<&mut XboxPadLive>);

        fn set_pad_id(self: Pin<&mut XboxPadLive>, pad_id: i32);

        fn set_active(self: Pin<&mut XboxPadLive>, on: bool);

        #[qinvokable]
        fn hw_axis(self: &XboxPadLive, guid: &QString, identifier: i32) -> f64;

        #[qinvokable]
        fn hw_button(self: &XboxPadLive, guid: &QString, identifier: i32) -> f64;

        #[qinvokable]
        fn xbox_value(self: &XboxPadLive, pad_id: i32, target: &QString) -> f64;

        /// Python's `_poll_once` slot: reads what the output module sends now.
        #[qinvokable]
        #[cxx_name = "_pollOnce"]
        fn poll_once(self: Pin<&mut XboxPadLive>);

        /// The window can be seen again: a poll that rested goes on (01 S207).
        #[qinvokable]
        #[cxx_name = "_seenAgain"]
        fn seen_again(self: Pin<&mut XboxPadLive>);

        /// Python's `_on_event` slot: one input module event (`identifier` is the number as
        /// text, "" when it has none; `kind` "axis", "button" or other).
        #[qinvokable]
        #[cxx_name = "_onEvent"]
        fn on_event(
            self: Pin<&mut XboxPadLive>,
            guid: &QString,
            identifier: &QString,
            kind: &QString,
            value: f64,
            has_value: bool,
            pressed: bool,
        );
    }

    impl cxx_qt::Threading for XboxDriverStatus {}
    impl cxx_qt::Initialize for XboxDriverStatus {}
    impl cxx_qt::Threading for XboxOutputListModel {}
    impl cxx_qt::Initialize for XboxOutputListModel {}
    impl cxx_qt::Threading for XboxPadSectionsModel {}
    impl cxx_qt::Initialize for XboxPadSectionsModel {}
    impl cxx_qt::Threading for XboxPadChipsModel {}
    impl cxx_qt::Initialize for XboxPadChipsModel {}
    impl cxx_qt::Threading for XboxPadLive {}
    impl cxx_qt::Initialize for XboxPadLive {}
}

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QStringList, QVariant,
};
use gremlin_core::clock;
use serde_json::{json, Value};

use crate::xbox_device_window::{
    self as win, ChipRow, Device, Filter, InputKind, ListLive, ListRow, LiveEmit, LiveEvent,
    PadLive, Section, SectionsUpdate, XboxBackend,
};

type VariantMap = QMap<QMapPair_QString_QVariant>;

fn step() -> Duration {
    Duration::from_millis(u64::from(win::POLL_MS))
}

fn backend() -> Option<Arc<dyn XboxBackend>> {
    win::backend()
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

/// `[{label, value}, ...]`, the Find bar's type choices.
fn type_choices() -> QList<QVariant> {
    let items: Vec<Value> = win::TYPE_CHOICES
        .iter()
        .map(|(label, value)| json!({"label": label, "value": value}))
        .collect();
    list_of(&items)
}

/// `[{label, name}, ...]`, the Find bar's ticks.
fn filters() -> QList<QVariant> {
    let items: Vec<Value> = win::FILTERS
        .iter()
        .map(|(label, name)| json!({"label": label, "name": name}))
        .collect();
    list_of(&items)
}

fn roles_of(names: &[&str]) -> QHash<QHashPair_i32_QByteArray> {
    let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
    for (i, name) in names.iter().enumerate() {
        roles.insert(win::USER_ROLE + 1 + i as i32, QByteArray::from(*name));
    }
    roles
}

fn row_of(row: i32) -> Option<usize> {
    usize::try_from(row).ok()
}

fn devices_now() -> Vec<Device> {
    backend().map(|b| b.devices()).unwrap_or_default()
}

// ---- XboxDriverStatus ----

/// Rust state behind `XboxDriverStatus`.
#[derive(Default)]
pub struct XboxDriverStatusRust {
    installed: bool,
    ready: bool,
    driver_version: QString,
    status_text: QString,
    hint: QString,
}

impl cxx_qt::Initialize for qobject::XboxDriverStatus {
    fn initialize(self: Pin<&mut Self>) {
        // Python read the driver while constructing, without sending `changed`.
        self.load(false);
    }
}

impl qobject::XboxDriverStatus {
    fn load(mut self: Pin<&mut Self>, announce: bool) {
        let status = backend().map(|b| b.driver()).unwrap_or_default();
        {
            let mut state = self.as_mut().rust_mut();
            state.installed = status.installed;
            state.ready = status.ready;
            state.driver_version = QString::from(status.version.as_str());
            state.status_text = QString::from(status.status_text().as_str());
            state.hint = QString::from(status.hint().as_str());
        }
        if announce {
            self.changed();
        }
    }

    fn reload(self: Pin<&mut Self>) {
        self.load(true);
    }

    fn open_download(&self) {
        if let Some(be) = backend() {
            be.open_download();
        }
    }

    fn open_game_controllers(&self) {
        if let Some(be) = backend() {
            be.open_game_controllers();
        }
    }
}

// ---- Which models hear the program's notices ----

/// What changed in Python (`gremlin_ui.xbox_page_changed`).
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Notice {
    Bindings,
    Names,
    Logical,
    Pads,
}

fn notice_of(kind: &str) -> Option<Notice> {
    match kind {
        "bindings" => Some(Notice::Bindings),
        "names" => Some(Notice::Names),
        "logical" => Some(Notice::Logical),
        "pads" => Some(Notice::Pads),
        _ => None,
    }
}

// ---- XboxOutputListModel ----

/// Rust state behind `XboxOutputListModel`.
pub struct XboxOutputListModelRust {
    live: ListLive,
    filter: Filter,
    rows: Vec<ListRow>,
    selected: Vec<String>,
    /// A coalesced reload is queued (one read for a burst of notices).
    soon: bool,
    /// Which start of the live poll a queued tick belongs to.
    poll_gen: u64,
    pad_id: i32,
    live_active: bool,
    stamp: i32,
    parent_count: i32,
    can_undo: bool,
    can_redo: bool,
    undo_tip: QString,
    redo_tip: QString,
    last_change: QString,
    undone: QString,
    type_choices: QList<QVariant>,
    filters: QList<QVariant>,
}

impl Default for XboxOutputListModelRust {
    fn default() -> Self {
        Self {
            live: ListLive::default(),
            filter: Filter::default(),
            rows: Vec::new(),
            selected: Vec::new(),
            soon: false,
            poll_gen: 0,
            pad_id: 1,
            live_active: false,
            stamp: 0,
            parent_count: 0,
            can_undo: false,
            can_redo: false,
            undo_tip: QString::default(),
            redo_tip: QString::default(),
            last_change: QString::default(),
            undone: QString::default(),
            type_choices: type_choices(),
            filters: filters(),
        }
    }
}

impl cxx_qt::Initialize for qobject::XboxOutputListModel {
    fn initialize(mut self: Pin<&mut Self>) {
        qobject::xbox_register_list(&self);
        self.as_mut().rebuild();
    }
}

impl qobject::XboxOutputListModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = row_of(index.row()).and_then(|i| self.rows.get(i)) else {
            return QVariant::default();
        };
        let Some(name) = usize::try_from(role - win::USER_ROLE - 1)
            .ok()
            .and_then(|i| win::ROLES.get(i))
        else {
            return QVariant::default();
        };
        row.role(name)
            .map_or_else(QVariant::default, |v| variant_of(&v))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&win::ROLES)
    }

    /// `_rebuild`: reads the profile and shows the rows again.
    fn rebuild(mut self: Pin<&mut Self>) {
        let devices = devices_now();
        let rows = win::build_rows(&devices, self.live.pad_id, &self.filter);
        self.as_mut().begin_reset_model();
        {
            let mut state = self.as_mut().rust_mut();
            state.parent_count = win::parent_count(&rows) as i32;
            state.rows = rows;
        }
        self.as_mut().end_reset_model();
        self.revision_changed();
    }

    fn reload(self: Pin<&mut Self>) {
        self.rebuild();
    }

    /// A notice came: read once for the burst (Python's zero-length single-shot timer).
    fn reload_soon(mut self: Pin<&mut Self>) {
        if self.soon {
            return;
        }
        self.as_mut().rust_mut().soon = true;
        let handle = self.qt_thread();
        let _ = handle.queue(|mut model| {
            model.as_mut().rust_mut().soon = false;
            model.reload();
        });
    }

    fn set_pad_id(mut self: Pin<&mut Self>, pad_id: i32) {
        let changes = self.as_mut().rust_mut().live.set_pad_id(i64::from(pad_id));
        if !changes.property {
            return;
        }
        let (pad, stamp) = {
            let state = self.as_mut().rust_mut();
            (state.live.pad_id as i32, state.live.stamp as i32)
        };
        {
            let mut state = self.as_mut().rust_mut();
            state.pad_id = pad;
            state.stamp = stamp;
        }
        self.as_mut().rebuild();
        self.as_mut().stamp_changed();
        self.pad_id_changed();
    }

    fn set_live_active(mut self: Pin<&mut Self>, on: bool) {
        let changes = self.as_mut().rust_mut().live.set_live_active(on);
        if !changes.property {
            return;
        }
        self.as_mut().rust_mut().live_active = on;
        match changes.poll {
            Some(true) => {
                self.as_mut().rust_mut().poll_gen += 1;
                let generation = self.poll_gen;
                self.as_mut().schedule_poll(generation);
                self.as_mut().poll_once();
            }
            _ => {
                self.as_mut().rust_mut().poll_gen += 1;
                if changes.stamp {
                    self.as_mut().sync_stamp();
                }
            }
        }
        self.live_active_changed();
    }

    fn sync_stamp(mut self: Pin<&mut Self>) {
        let stamp = self.live.stamp as i32;
        self.as_mut().rust_mut().stamp = stamp;
        self.stamp_changed();
    }

    /// Queues the next live read 50 ms on.
    fn schedule_poll(self: Pin<&mut Self>, generation: u64) {
        let handle = self.qt_thread();
        clock::program().call_after(
            "Xbox list poll",
            step(),
            Box::new(move || {
                // The page may have closed and the model gone: the timer ends then.
                let _ = handle.queue(move |model| model.tick(generation));
            }),
        );
    }

    fn tick(mut self: Pin<&mut Self>, generation: u64) {
        if !self.live_active || self.poll_gen != generation {
            return;
        }
        self.as_mut().poll_once();
        self.schedule_poll(generation);
    }

    fn poll_once(mut self: Pin<&mut Self>) {
        let pad = self.live.pad_id;
        let snap = backend().map(|b| b.state(pad)).unwrap_or_default();
        if self.as_mut().rust_mut().live.poll(&snap) {
            self.sync_stamp();
        }
    }

    fn set_filter(
        mut self: Pin<&mut Self>,
        search: &QString,
        type_name: &QString,
        sending_only: bool,
    ) {
        self.as_mut().rust_mut().filter =
            Filter::set(&search.to_string(), &type_name.to_string(), sending_only);
        self.rebuild();
    }

    fn set_cant_send_only(self: Pin<&mut Self>, _on: bool) {}

    fn undo(self: Pin<&mut Self>) {}

    fn redo(self: Pin<&mut Self>) {}

    fn set_selection(mut self: Pin<&mut Self>, keys: &QStringList) {
        let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
        self.as_mut().rust_mut().selected = win::selection_keys(&keys);
    }

    fn selected(&self) -> QStringList {
        self.selected
            .iter()
            .map(|k| QString::from(k.as_str()))
            .collect()
    }

    fn key_at(&self, row: i32) -> QString {
        QString::from(win::key_at(&self.rows, i64::from(row)).as_str())
    }

    fn kind_at(&self, index: i32) -> QString {
        QString::from(ListLive::kind_at(i64::from(index)))
    }

    fn value_at(&self, index: i32) -> f64 {
        self.live.value_at(i64::from(index))
    }
}

// ---- XboxPadSectionsModel ----

const SECTION_ROLES: [&str; 4] = ["padId", "title", "drivenBy", "boundCount"];

/// Rust state behind `XboxPadSectionsModel`.
pub struct XboxPadSectionsModelRust {
    rows: Vec<Section>,
    soon: bool,
    count: i32,
    type_choices: QList<QVariant>,
    filters: QList<QVariant>,
}

impl Default for XboxPadSectionsModelRust {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            soon: false,
            count: 0,
            type_choices: type_choices(),
            filters: filters(),
        }
    }
}

impl cxx_qt::Initialize for qobject::XboxPadSectionsModel {
    fn initialize(mut self: Pin<&mut Self>) {
        qobject::xbox_register_sections(&self);
        self.as_mut().reload();
    }
}

impl qobject::XboxPadSectionsModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = row_of(index.row()).and_then(|i| self.rows.get(i)) else {
            return QVariant::default();
        };
        match role - win::USER_ROLE - 1 {
            0 => QVariant::from(&(row.pad_id as i32)),
            1 => QVariant::from(&QString::from(row.title.as_str())),
            2 => QVariant::from(&QString::from(row.driven_by.as_str())),
            3 => QVariant::from(&(row.bound_count as i32)),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&SECTION_ROLES)
    }

    fn reload(mut self: Pin<&mut Self>) {
        let (bound, pads) = match backend() {
            Some(be) => (be.bound(), be.pads_on()),
            None => (Vec::new(), Vec::new()),
        };
        let rows = win::build_sections(&pads, &bound);
        match win::sections_update(&self.rows, &rows) {
            SectionsUpdate::Same => {}
            SectionsUpdate::DataChanged => {
                // The same pads: their sections stay (fold, scroll, live), only the header
                // facts change.
                let last = rows.len() as i32 - 1;
                self.as_mut().rust_mut().rows = rows;
                let top = self.index(0, 0, &QModelIndex::default());
                let bottom = self.index(last, 0, &QModelIndex::default());
                self.as_mut()
                    .data_changed(&top, &bottom, &QList::<i32>::default());
            }
            SectionsUpdate::Reset => {
                self.as_mut().begin_reset_model();
                {
                    let mut state = self.as_mut().rust_mut();
                    state.count = rows.len() as i32;
                    state.rows = rows;
                }
                self.as_mut().end_reset_model();
                self.count_changed();
            }
        }
    }

    fn reload_soon(mut self: Pin<&mut Self>) {
        if self.soon {
            return;
        }
        self.as_mut().rust_mut().soon = true;
        let handle = self.qt_thread();
        let _ = handle.queue(|mut model| {
            model.as_mut().rust_mut().soon = false;
            model.reload();
        });
    }
}

// ---- XboxPadChipsModel ----

const CHIP_ROLES: [&str; 4] = ["guid", "name", "axes", "buttons"];

/// Rust state behind `XboxPadChipsModel`.
pub struct XboxPadChipsModelRust {
    rows: Vec<ChipRow>,
    pad: i64,
    pad_id: i32,
    count: i32,
    axis_lines: i32,
    button_lines: i32,
}

impl Default for XboxPadChipsModelRust {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            pad: 1,
            pad_id: 1,
            count: 0,
            axis_lines: 0,
            button_lines: 0,
        }
    }
}

impl cxx_qt::Initialize for qobject::XboxPadChipsModel {
    fn initialize(mut self: Pin<&mut Self>) {
        qobject::xbox_register_chips(&self);
        self.as_mut().reload();
    }
}

impl qobject::XboxPadChipsModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = row_of(index.row()).and_then(|i| self.rows.get(i)) else {
            return QVariant::default();
        };
        let json = row.to_json();
        match role - win::USER_ROLE - 1 {
            0 => variant_of(&json["guid"]),
            1 => variant_of(&json["name"]),
            2 => variant_of(&json["axes"]),
            3 => variant_of(&json["buttons"]),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&CHIP_ROLES)
    }

    fn reload(mut self: Pin<&mut Self>) {
        let pad = self.pad;
        let (devices, label) = match backend() {
            Some(be) => (be.devices(), be.pad_label(pad)),
            None => (Vec::new(), String::new()),
        };
        let rows = win::pad_chips(&devices, pad, &label);
        self.as_mut().begin_reset_model();
        {
            let mut state = self.as_mut().rust_mut();
            state.count = rows.len() as i32;
            state.axis_lines = win::axis_lines(&rows) as i32;
            state.button_lines = win::button_lines(&rows) as i32;
            state.rows = rows;
        }
        self.as_mut().end_reset_model();
        self.count_changed();
    }

    fn set_pad_id(mut self: Pin<&mut Self>, pad_id: i32) {
        if i64::from(pad_id) == self.pad {
            return;
        }
        {
            let mut state = self.as_mut().rust_mut();
            state.pad = i64::from(pad_id);
            state.pad_id = pad_id;
        }
        self.as_mut().reload();
        self.pad_id_changed();
    }
}

// ---- XboxPadLive ----

/// Rust state behind `XboxPadLive`.
#[derive(Default)]
pub struct XboxPadLiveRust {
    live: PadLive,
    /// Which start of the live poll a queued tick belongs to.
    poll_gen: u64,
    /// The poll that rests while the window can't be seen (01 S207).
    resting: Option<u64>,
    /// Which start of the axis repaint timer a queued flush belongs to.
    axis_gen: u64,
    pad_id: i32,
    active: bool,
    axis_stamp: i32,
    button_stamp: i32,
    xbox_stamp: i32,
}

impl cxx_qt::Initialize for qobject::XboxPadLive {
    fn initialize(mut self: Pin<&mut Self>) {
        {
            let mut state = self.as_mut().rust_mut();
            state.pad_id = 1;
        }
        qobject::xbox_register_live(&self);
    }
}

impl qobject::XboxPadLive {
    fn hw_axis(&self, guid: &QString, identifier: i32) -> f64 {
        self.live.hw_axis(&guid.to_string(), i64::from(identifier))
    }

    fn hw_button(&self, guid: &QString, identifier: i32) -> f64 {
        self.live
            .hw_button(&guid.to_string(), i64::from(identifier))
    }

    fn xbox_value(&self, pad_id: i32, target: &QString) -> f64 {
        self.live.xbox_value(i64::from(pad_id), &target.to_string())
    }

    /// Copies the stamps to the properties and sends what `emit` says, in Python's order:
    /// the stamps a clear bumped, a read at once, then the pad or active change.
    fn apply(mut self: Pin<&mut Self>, emit: LiveEmit) {
        if emit.stop_axis_timer {
            self.as_mut().rust_mut().axis_gen += 1;
        }
        if emit.start_axis_timer {
            let generation = {
                let mut state = self.as_mut().rust_mut();
                state.axis_gen += 1;
                state.axis_gen
            };
            let handle = self.qt_thread();
            clock::program().call_after(
                "Xbox axis repaint",
                step(),
                Box::new(move || {
                    let _ = handle.queue(move |model| model.flush(generation));
                }),
            );
        }
        match emit.poll {
            Some(true) => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.poll_gen += 1;
                    state.poll_gen
                };
                self.as_mut().schedule_poll(generation);
            }
            Some(false) => self.as_mut().rust_mut().poll_gen += 1,
            None => {}
        }
        {
            let mut state = self.as_mut().rust_mut();
            state.axis_stamp = state.live.axis_stamp as i32;
            state.button_stamp = state.live.button_stamp as i32;
            state.xbox_stamp = state.live.xbox_stamp as i32;
        }
        if emit.axis_stamp {
            self.as_mut().axis_stamp_changed();
        }
        if emit.button_stamp {
            self.as_mut().button_stamp_changed();
        }
        if emit.xbox_stamp {
            self.as_mut().xbox_stamp_changed();
        }
        if emit.poll_now {
            self.as_mut().poll_once();
        }
        if emit.pad_id {
            self.as_mut().pad_id_changed();
        }
        if emit.active {
            self.active_changed();
        }
    }

    fn set_pad_id(mut self: Pin<&mut Self>, pad_id: i32) {
        let emit = self.as_mut().rust_mut().live.set_pad_id(i64::from(pad_id));
        if emit.pad_id {
            self.as_mut().rust_mut().pad_id = pad_id;
        }
        self.apply(emit);
    }

    fn set_active(mut self: Pin<&mut Self>, on: bool) {
        let emit = self.as_mut().rust_mut().live.set_active(on);
        if emit.active {
            self.as_mut().rust_mut().active = on;
        }
        self.apply(emit);
    }

    fn schedule_poll(self: Pin<&mut Self>, generation: u64) {
        let handle = self.qt_thread();
        clock::program().call_after(
            "Xbox pad poll",
            step(),
            Box::new(move || {
                // The page may have closed and the model gone: the timer ends then.
                let _ = handle.queue(move |model| model.tick(generation));
            }),
        );
    }

    /// The window can be seen again (01 S207): the held values are on their way; the poll
    /// that rested goes on.
    fn seen_again(mut self: Pin<&mut Self>) {
        if let Some(generation) = self.as_mut().rust_mut().resting.take() {
            self.tick(generation);
        }
    }

    fn tick(mut self: Pin<&mut Self>, generation: u64) {
        if !self.active || self.poll_gen != generation {
            return;
        }
        if !qobject::xbox_live_seen(&self) {
            self.as_mut().rust_mut().resting = Some(generation);
            return;
        }
        self.as_mut().poll_once();
        self.schedule_poll(generation);
    }

    fn poll_once(mut self: Pin<&mut Self>) {
        let pad = self.live.pad_id;
        let snap = backend().map(|b| b.state(pad)).unwrap_or_default();
        let emit = self.as_mut().rust_mut().live.poll(&snap);
        self.apply(emit);
    }

    fn flush(mut self: Pin<&mut Self>, generation: u64) {
        if self.axis_gen != generation {
            return;
        }
        let emit = self.as_mut().rust_mut().live.flush_axes();
        self.apply(emit);
    }

    fn on_event(
        mut self: Pin<&mut Self>,
        guid: &QString,
        identifier: &QString,
        kind: &QString,
        value: f64,
        has_value: bool,
        pressed: bool,
    ) {
        let input = match kind.to_string().as_str() {
            "axis" => InputKind::Axis,
            "button" => InputKind::Button,
            _ => return,
        };
        let ev = LiveEvent {
            guid: guid.to_string(),
            identifier: identifier.to_string().parse().ok(),
            kind: input,
            value: has_value.then_some(value),
            pressed,
        };
        let emit = self.as_mut().rust_mut().live.on_event(&ev);
        self.apply(emit);
    }
}

// ---- What the program calls ----

/// Python's signal hub told the page something changed: each model's slot is called now on
/// the models' thread, queued from another thread (Python's bound-slot connections).
pub fn page_changed(kind: &str) {
    let Some(notice) = notice_of(kind) else {
        return;
    };
    qobject::xbox_notice(notice as i32);
}

/// An input module event: every live `XboxPadLive` takes it as the Python connection did.
/// `queued` is Python's queued connection (the program's mode); otherwise a direct call on
/// the models' thread and queued from another thread. `kind` is "axis", "button" or other.
pub fn live_event(
    guid: &str,
    identifier: Option<i64>,
    kind: &str,
    value: Option<f64>,
    pressed: bool,
    queued: bool,
) {
    let id = identifier.map(|i| i.to_string()).unwrap_or_default();
    qobject::xbox_event(
        &QString::from(guid),
        &QString::from(id.as_str()),
        &QString::from(kind),
        value.unwrap_or(0.0),
        value.is_some(),
        pressed,
        queued,
    );
}
