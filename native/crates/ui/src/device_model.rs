// SPDX-License-Identifier: GPL-3.0-only

//! `Device` (H25 part b): the inputs of one device as a list, made by QML
//! (`Device { }`, `import Gremlin.Backend`). Moved from `gremlin/ui/device.py`; the rules are
//! [`crate::main_window::device::DeviceRules`]. The device's counts, names, mapping and the
//! profile's input names come from Python through `gremlin/ui/device_models.py`; Python's three
//! signals (device change event, profile changed, input item changed) reach every live model
//! through `gremlin_ui.device_deliver`. `inputIdentifier(index)` gives one identifier object per
//! input, kept for the model's life (the model is its parent).
//!
//! A reset is sent around the change, as in the Python model. A Python slot that raised
//! (`inputIdentifier` on no device) went to `sys.excepthook` and gave QML no value; so here.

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
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        include!("gremlin_ui_device.h");
        include!("gremlin_ui_ui_state.h");

        #[cxx_name = "gremlin_ui_new_device"]
        fn new_device(parent: usize) -> *mut Device;
        #[cxx_name = "gremlin_ui_device_register"]
        fn device_register(device: &Device);
        #[cxx_name = "gremlin_ui_device_deliver"]
        fn device_deliver(kind: i32, index: i32);
        #[cxx_name = "gremlin_ui_new_identifier_for"]
        fn new_identifier_for(parent: &Device, fields: &QStringList) -> QVariant;
        #[cxx_name = "gremlin_ui_device_identifier"]
        fn device_identifier(address: usize, index: i32) -> usize;
        #[cxx_name = "gremlin_ui_keep_object"]
        fn dev_keep_object(address: usize) -> u64;
        #[cxx_name = "gremlin_ui_kept_variant"]
        fn dev_kept_variant(handle: u64) -> QVariant;
        #[cxx_name = "gremlin_ui_variant_object"]
        fn dev_variant_object(value: &QVariant) -> usize;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid, NOTIFY = device_changed)]
        type Device = super::DeviceRust;

        #[qsignal]
        fn device_changed(self: Pin<&mut Device>);

        fn get_guid(self: &Device) -> QString;
        fn set_guid(self: Pin<&mut Device>, value: &QString);

        #[cxx_override]
        fn row_count(self: &Device, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &Device, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &Device) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn device_change_event(self: Pin<&mut Device>);

        #[qinvokable]
        fn profile_changed(self: Pin<&mut Device>);

        /// `signal.inputItemChanged(index)`; also called by QML.
        #[qinvokable]
        fn refresh_input(self: Pin<&mut Device>, index: i32);

        /// Python's `inputItemChanged` handler name.
        #[qinvokable]
        fn input_item_changed(self: Pin<&mut Device>, index: i32);

        #[qinvokable]
        fn set_mode(self: Pin<&mut Device>, mode: &QString);

        #[qinvokable]
        fn kind_at(self: &Device, index: i32) -> QString;

        #[qinvokable]
        fn hw_id_at(self: &Device, index: i32) -> i32;

        /// The identifier object of the input at `index` (one per input, kept).
        #[qinvokable]
        fn input_identifier(self: Pin<&mut Device>, index: i32) -> QVariant;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut Device>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut Device>);

        #[inherit]
        fn index(self: &Device, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut Device>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Initialize for Device {}
}

use std::collections::{HashMap, VecDeque};
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QVariant,
};

use crate::input_identifier_model::encode_fields;
use crate::main_window::device::{Cell, DeviceRules, Emit};
use crate::main_window::hosts::facts;
use crate::main_window::PyError;

/// Reports an error as the program reports one (the installed facts).
fn report(error: &PyError) {
    facts().report(error);
}

/// Rust state behind `Device`.
#[derive(Default)]
pub struct DeviceRust {
    rules: Option<DeviceRules>,
    /// The identifier objects made, by what they name (`fields`): kept handles.
    identifiers: HashMap<Vec<String>, u64>,
    /// A reset is open: a change that arrives meanwhile waits in `queued`.
    resetting: bool,
    queued: VecDeque<Change>,
}

/// One change of the rules, made between `beginResetModel` and `endResetModel`.
type Change = Box<dyn FnOnce(&mut DeviceRules) -> Result<(), PyError>>;

impl cxx_qt::Initialize for qobject::Device {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().rules = Some(DeviceRules::new());
        qobject::device_register(&self);
    }
}

impl qobject::Device {
    fn rules(&self) -> Option<&DeviceRules> {
        self.rust().rules.as_ref()
    }

    /// Sends what the rules queued, in order (the resets are sent by `reset_with`).
    fn flush(mut self: Pin<&mut Self>) {
        let emits = match self.as_mut().rust_mut().rules.as_mut() {
            Some(rules) => rules.take_emits(),
            None => return,
        };
        for emit in emits {
            match emit {
                Emit::DeviceChanged => self.as_mut().device_changed(),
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

    /// `beginResetModel`, the change, `endResetModel`, the other signals. The reset is
    /// always closed, also when the change raised (Python left it open, and Qt warned
    /// "beginResetModel called ... without calling endResetModel first" at the next one:
    /// MODEL-RESET); a change that arrives while a reset is open waits and runs after it, so
    /// resets never nest.
    fn reset_with(
        mut self: Pin<&mut Self>,
        change: impl FnOnce(&mut DeviceRules) -> Result<(), PyError> + 'static,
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

    fn get_guid(&self) -> QString {
        QString::from(
            self.rules()
                .map_or_else(|| "Unknown".to_owned(), DeviceRules::guid)
                .as_str(),
        )
    }

    fn set_guid(self: Pin<&mut Self>, value: &QString) {
        let guid = value.to_string();
        if self.rules().is_none_or(|r| r.guid_is_current(&guid)) {
            return;
        }
        self.reset_with(move |rules| rules.set_guid(facts().device(), &guid));
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rules().map_or(0, |r| r.row_count() as i32)
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(rules) = self.rules() else {
            return QVariant::default();
        };
        match rules.data(facts().device(), i64::from(index.row()), role) {
            Ok(Cell::Text(t)) => QVariant::from(&QString::from(t.as_str())),
            Ok(Cell::Int(n)) => QVariant::from(&(n as i32)),
            Err(e) => {
                report(&e);
                QVariant::default()
            }
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (role, name) in DeviceRules::role_names() {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }

    fn device_change_event(self: Pin<&mut Self>) {
        // `_device_list_changed`: the device asked for comes back.
        let wanted = self.rules().is_some_and(DeviceRules::wants_device);
        if wanted {
            self.reset_with(|rules| rules.device_list_changed(facts().device()));
        }
    }

    fn profile_changed(self: Pin<&mut Self>) {
        self.reset_with(|rules| {
            rules.profile_changed();
            Ok(())
        });
    }

    fn refresh_input(mut self: Pin<&mut Self>, index: i32) {
        if let Some(rules) = self.as_mut().rust_mut().rules.as_mut() {
            rules.refresh_input(i64::from(index));
        }
        self.flush();
    }

    fn input_item_changed(self: Pin<&mut Self>, index: i32) {
        self.refresh_input(index);
    }

    fn set_mode(mut self: Pin<&mut Self>, mode: &QString) {
        if let Some(rules) = self.as_mut().rust_mut().rules.as_mut() {
            rules.set_mode(&mode.to_string());
        }
        self.flush();
    }

    fn kind_at(&self, index: i32) -> QString {
        match self.rules().map(|r| r.kind_at(i64::from(index))) {
            Some(Ok(kind)) => QString::from(kind.as_str()),
            Some(Err(e)) => {
                report(&e);
                QString::default()
            }
            None => QString::default(),
        }
    }

    fn hw_id_at(&self, index: i32) -> i32 {
        match self.rules().map(|r| r.hw_id_at(i64::from(index))) {
            Some(Ok(id)) => id as i32,
            Some(Err(e)) => {
                report(&e);
                0
            }
            None => 0,
        }
    }

    fn input_identifier(mut self: Pin<&mut Self>, index: i32) -> QVariant {
        let lookup = match self.as_mut().rust_mut().rules.as_mut() {
            Some(rules) => rules.input_identifier(i64::from(index)),
            None => return QVariant::default(),
        };
        let found = match lookup {
            Ok(found) => found,
            Err(e) => {
                // A Python slot that raised: sys.excepthook, no value for the caller.
                report(&e);
                return QVariant::default();
            }
        };
        let fields = encode_fields(&found.identifier);
        let handle = match self.rust().identifiers.get(&fields).copied() {
            Some(handle) if !found.created => handle,
            _ => {
                let mut list = cxx_qt_lib::QStringList::default();
                for part in &fields {
                    list.append(QString::from(part.as_str()));
                }
                let variant = qobject::new_identifier_for(&self, &list);
                let handle = qobject::dev_keep_object(qobject::dev_variant_object(&variant));
                self.as_mut().rust_mut().identifiers.insert(fields, handle);
                handle
            }
        };
        qobject::dev_kept_variant(handle)
    }
}

/// A new `Device` as a `QObject*` address, owned by the QObject at `parent` (0: none).
pub fn new_address(parent: usize) -> usize {
    qobject::new_device(parent) as usize
}

/// Python's signal `kind` (0 device change event, 1 profile changed, 2 input item changed).
pub fn deliver(kind: i32, index: i32) {
    qobject::device_deliver(kind, index);
}

// TEMP (TMP-27): removed at J3 (the switch); only the Python entry points call it
/// `inputIdentifier(index)` of the model at `address`: the identifier's address (0 for none).
pub fn identifier_address(address: usize, index: i32) -> usize {
    qobject::device_identifier(address, index)
}

#[cfg(test)]
mod tests; // MODEL-RESET: a change that raises still closes its reset
