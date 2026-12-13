// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceListModel` (H25 part b): the basic information about the connected devices, made by QML
//! (`DeviceListModel { deviceType: "physical" }`, `import Gremlin.Backend`). Moved from
//! `gremlin/ui/device.py`; the rules are [`crate::main_window::device::DeviceListRules`].
//!
//! The device lists and shown names come from Python's `device_initialization` through the
//! backend `gremlin/ui/device_models.py` installs; its three signals (device change event,
//! profile changed, device names changed) reach every live model through
//! `gremlin_ui.device_list_deliver(kind)`, now in the sender's thread (a queued call from
//! another thread), as the Python connections did.
//!
//! A reset is sent around the change as Python did: `beginResetModel`, the lists are read and
//! the rules change, `endResetModel` (also when the read raised, so a reset never stays
//! open), so `modelAboutToBeReset` listeners still see the old list. The rules queue the same two signals for the golden tests;
//! the model skips those two and sends them itself at the right moments.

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
        include!("gremlin_ui_device_models.h");

        /// A new model owned by the QObject at `parent` (0: none).
        #[cxx_name = "gremlin_ui_new_device_list_model"]
        fn new_device_list_model(parent: usize) -> *mut DeviceListModel;
        /// Lists a model for direct delivery (`device_models.cpp`).
        #[cxx_name = "gremlin_ui_device_list_register"]
        fn device_list_register(model: &DeviceListModel);
        /// Calls the slot for `kind` on every listed model (`device_models.cpp`).
        #[cxx_name = "gremlin_ui_device_list_deliver"]
        fn device_list_deliver(kind: i32);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, device_type, READ = get_device_type, WRITE = set_device_type, NOTIFY = device_type_changed)]
        #[qproperty(i32, selected_index, READ = get_selected_index, WRITE = set_selected_index, NOTIFY = selected_index_changed)]
        type DeviceListModel = super::DeviceListModelRust;

        #[qsignal]
        fn device_type_changed(self: Pin<&mut DeviceListModel>);

        /// Declared and never sent, as in Python.
        #[qsignal]
        fn selected_index_changed(self: Pin<&mut DeviceListModel>);

        fn get_device_type(self: &DeviceListModel) -> QString;
        fn set_device_type(self: Pin<&mut DeviceListModel>, value: &QString);
        fn get_selected_index(self: &DeviceListModel) -> i32;
        fn set_selected_index(self: Pin<&mut DeviceListModel>, value: i32);

        #[cxx_override]
        fn row_count(self: &DeviceListModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &DeviceListModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &DeviceListModel) -> QHash_i32_QByteArray;

        /// `signal.deviceChangeEvent` / `signal.profileChanged`: the devices are listed again.
        #[qinvokable]
        fn device_change_event(self: Pin<&mut DeviceListModel>);

        #[qinvokable]
        fn profile_changed(self: Pin<&mut DeviceListModel>);

        /// `signal.deviceNamesChanged`: the rows' names are read again.
        #[qinvokable]
        fn names_changed(self: Pin<&mut DeviceListModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut DeviceListModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut DeviceListModel>);

        #[inherit]
        fn index(
            self: &DeviceListModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut DeviceListModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Initialize for DeviceListModel {}
}

use std::collections::VecDeque;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QVariant,
};

use crate::main_window::device::{Cell, DeviceListRules, Emit};
use crate::main_window::hosts::facts;

/// Reports an error as the program reports one (the installed facts).
fn report(error: &crate::main_window::PyError) {
    facts().report(error);
}

/// Rust state behind `DeviceListModel`.
#[derive(Default)]
pub struct DeviceListModelRust {
    rules: Option<DeviceListRules>,
    /// A reset is open: a change that arrives meanwhile waits in `queued`.
    resetting: bool,
    queued: VecDeque<Change>,
}

/// One change of the rules, made between `beginResetModel` and `endResetModel`.
type Change = Box<dyn FnOnce(&mut DeviceListRules) -> Result<(), crate::main_window::PyError>>;

impl cxx_qt::Initialize for qobject::DeviceListModel {
    fn initialize(mut self: Pin<&mut Self>) {
        // The first read of the lists (the constructor's `input_devices` then "all").
        match DeviceListRules::new(facts().source()) {
            Ok(rules) => self.as_mut().rust_mut().rules = Some(rules),
            Err(e) => report(&e),
        }
        qobject::device_list_register(&self);
    }
}

impl qobject::DeviceListModel {
    fn rules(&self) -> Option<&DeviceListRules> {
        self.rust().rules.as_ref()
    }

    /// Sends what the rules queued, in order.
    fn flush(mut self: Pin<&mut Self>) {
        let emits = match self.as_mut().rust_mut().rules.as_mut() {
            Some(rules) => rules.take_emits(),
            None => return,
        };
        for emit in emits {
            match emit {
                // Sent around the change by `reset_with`.
                Emit::BeginReset | Emit::EndReset => {}
                Emit::DeviceTypeChanged => self.as_mut().device_type_changed(),
                Emit::DataChanged { first, last, roles } => {
                    let top = self.index(first as i32, 0, &QModelIndex::default());
                    let bottom = self.index(last as i32, 0, &QModelIndex::default());
                    let mut list = QList::<i32>::default();
                    for role in roles {
                        list.append(role);
                    }
                    self.as_mut().data_changed(&top, &bottom, &list);
                }
                _ => {}
            }
        }
    }

    fn get_device_type(&self) -> QString {
        QString::from(self.rules().map_or("all", DeviceListRules::device_type))
    }

    fn set_device_type(self: Pin<&mut Self>, value: &QString) {
        let types = value.to_string();
        let Some(current) = self.rules().map(|r| r.device_type().to_owned()) else {
            return;
        };
        if types == current {
            return;
        }
        self.reset_with(move |rules| rules.set_device_type(facts().source(), &types));
    }

    /// `beginResetModel`, the change, `endResetModel`, the other signals. The reset is
    /// always closed, also when the change raised (Python left it open, and Qt warned
    /// "beginResetModel called ... without calling endResetModel first" at the next one:
    /// MODEL-RESET); a change that arrives while a reset is open waits and runs after it, so
    /// resets never nest.
    fn reset_with(
        mut self: Pin<&mut Self>,
        change: impl FnOnce(&mut DeviceListRules) -> Result<(), crate::main_window::PyError> + 'static,
    ) {
        if self.rust().resetting {
            self.as_mut().rust_mut().queued.push_back(Box::new(change));
            return;
        }
        self.as_mut().rust_mut().resetting = true;
        let mut next: Option<Change> = Some(Box::new(change));
        while let Some(change) = next {
            self.as_mut().begin_reset_model();
            let result = match self.as_mut().rust_mut().rules.as_mut() {
                Some(rules) => change(rules),
                None => Ok(()),
            };
            self.as_mut().end_reset_model();
            if let Err(e) = result {
                report(&e);
            }
            self.as_mut().flush();
            next = self.as_mut().rust_mut().queued.pop_front();
        }
        self.as_mut().rust_mut().resetting = false;
    }

    fn get_selected_index(&self) -> i32 {
        self.rules().map_or(-1, |r| r.selected_index() as i32)
    }

    fn set_selected_index(mut self: Pin<&mut Self>, value: i32) {
        if let Some(rules) = self.as_mut().rust_mut().rules.as_mut() {
            rules.set_selected_index(i64::from(value));
        }
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rules().map_or(0, |r| r.row_count() as i32)
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(rules) = self.rules() else {
            return QVariant::default();
        };
        match rules.data(facts().source(), i64::from(index.row()), role) {
            Ok(Cell::Text(t)) => QVariant::from(&QString::from(t.as_str())),
            Ok(Cell::Int(n)) => QVariant::from(&(n as i32)),
            Err(e) => {
                // A Python `data()` that raised: the traceback went to sys.excepthook and
                // the view got an invalid value.
                report(&e);
                QVariant::default()
            }
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (role, name) in DeviceListRules::role_names() {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }

    fn device_change_event(self: Pin<&mut Self>) {
        self.update();
    }

    fn profile_changed(self: Pin<&mut Self>) {
        self.update();
    }

    fn update(self: Pin<&mut Self>) {
        self.reset_with(|rules| rules.update_model(facts().source()));
    }

    fn names_changed(mut self: Pin<&mut Self>) {
        if let Some(rules) = self.as_mut().rust_mut().rules.as_mut() {
            rules.names_changed();
        }
        self.flush();
    }
}

/// A new model as a `QObject*` address, owned by the QObject at `parent` (0: none).
pub fn new_address(parent: usize) -> usize {
    qobject::new_device_list_model(parent) as usize
}

/// Python's signal `kind` (0 device change event, 1 profile changed, 2 device names changed):
/// every live model reads it now.
pub fn deliver(kind: i32) {
    qobject::device_list_deliver(kind);
}
