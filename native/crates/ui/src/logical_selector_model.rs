// SPDX-License-Identifier: GPL-3.0-only

//! `LogicalDeviceSelectorModel` (H25 part b): the Logical Device's inputs of the wanted types, for
//! the selector combo box; made by QML (`LogicalDeviceSelectorModel {}`, `import
//! Gremlin.Backend`). Moved from `gremlin/ui/device.py`; the rules are
//! [`crate::main_window::device::LogicalSelectorRules`]. The inputs come from Python's
//! `LogicalDevice` through `gremlin/ui/device_models.py`; its `logicalDeviceModified` signal
//! reaches every live model through `gremlin_ui.registry_deliver(1, ...)`. A reset is sent
//! around the change; the current identifier is a new `InputIdentifier` object (a child of the
//! model) whenever the selection moves.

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
        include!("gremlin_ui_logical_selector.h");
        include!("gremlin_ui_registry.h");
        include!("gremlin_ui_ui_state.h");

        #[cxx_name = "gremlin_ui_new_logical_selector"]
        fn new_logical_selector(parent: usize) -> *mut LogicalDeviceSelectorModel;
        #[cxx_name = "gremlin_ui_registry_deliver"]
        fn registry_deliver(cls: i32, slot: i32);
        #[cxx_name = "gremlin_ui_registry_axis_event"]
        fn registry_axis_event(
            cls: i32,
            guid: &QString,
            kind: i32,
            identifier: i32,
            value: f64,
            synthetic: bool,
        );
        #[cxx_name = "gremlin_ui_registry_add_selector"]
        fn registry_add_selector(object: &LogicalDeviceSelectorModel);
        #[cxx_name = "gremlin_ui_new_identifier_for_selector"]
        fn new_identifier_for_selector(
            parent: &LogicalDeviceSelectorModel,
            fields: &QStringList,
        ) -> QVariant;
        #[cxx_name = "gremlin_ui_keep_object"]
        fn sel_keep_object(address: usize) -> u64;
        #[cxx_name = "gremlin_ui_kept_variant"]
        fn sel_kept_variant(handle: u64) -> QVariant;
        #[cxx_name = "gremlin_ui_variant_object"]
        fn sel_variant_object(value: &QVariant) -> usize;
        #[cxx_name = "gremlin_ui_object_fields"]
        fn sel_object_fields(address: usize) -> QStringList;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QStringList, valid_types, READ = get_valid_types, WRITE = set_valid_types, NOTIFY = inputs_changed)]
        #[qproperty(QVariant, current_identifier, READ = get_current_identifier, WRITE = set_current_identifier, NOTIFY = selection_changed)]
        #[qproperty(i32, current_index, READ = get_current_index, WRITE = set_current_index, NOTIFY = selection_changed)]
        type LogicalDeviceSelectorModel = super::LogicalDeviceSelectorModelRust;

        #[qsignal]
        fn inputs_changed(self: Pin<&mut LogicalDeviceSelectorModel>);

        #[qsignal]
        fn selection_changed(self: Pin<&mut LogicalDeviceSelectorModel>);

        fn get_valid_types(self: &LogicalDeviceSelectorModel) -> QStringList;
        fn set_valid_types(self: Pin<&mut LogicalDeviceSelectorModel>, value: &QStringList);
        fn get_current_identifier(self: &LogicalDeviceSelectorModel) -> QVariant;
        fn set_current_identifier(self: Pin<&mut LogicalDeviceSelectorModel>, value: &QVariant);
        fn get_current_index(self: &LogicalDeviceSelectorModel) -> i32;
        fn set_current_index(self: Pin<&mut LogicalDeviceSelectorModel>, value: i32);

        #[cxx_override]
        fn row_count(self: &LogicalDeviceSelectorModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &LogicalDeviceSelectorModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &LogicalDeviceSelectorModel) -> QHash_i32_QByteArray;

        /// `signal.logicalDeviceModified`: the whole list is read again.
        #[qinvokable]
        fn refresh_model(self: Pin<&mut LogicalDeviceSelectorModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut LogicalDeviceSelectorModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut LogicalDeviceSelectorModel>);
    }

    impl cxx_qt::Initialize for LogicalDeviceSelectorModel {}
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QStringList, QVariant,
};

use crate::input_identifier_model::{decode_fields, encode_fields};
use crate::main_window::device::{Emit, LogicalSelectorRules, SelectorCell};
use crate::main_window::hosts::facts;

/// Reports an error as the program reports one (the installed facts).
fn report(error: &crate::main_window::PyError) {
    facts().report(error);
}

/// Rust state behind `LogicalDeviceSelectorModel`.
#[derive(Default)]
pub struct LogicalDeviceSelectorModelRust {
    rules: LogicalSelectorRules,
    /// The current identifier object (a kept handle) and the generation it was made for.
    current: Option<(u64, u64)>,
}

fn list_of(texts: &[String]) -> QStringList {
    let mut list = QStringList::default();
    for text in texts {
        list.append(QString::from(text.as_str()));
    }
    list
}

impl cxx_qt::Initialize for qobject::LogicalDeviceSelectorModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::registry_add_selector(&self);
        // The empty identifier Python made in the constructor.
        self.sync_identifier();
    }
}

impl qobject::LogicalDeviceSelectorModel {
    /// Makes the current identifier object when the rules made a new one.
    fn sync_identifier(mut self: Pin<&mut Self>) {
        let generation = self.rust().rules.identifier_generation();
        if self.rust().current.is_some_and(|(_, g)| g == generation) {
            return;
        }
        let fields = list_of(&encode_fields(self.rust().rules.current_identifier()));
        let variant = qobject::new_identifier_for_selector(&self, &fields);
        let handle = qobject::sel_keep_object(qobject::sel_variant_object(&variant));
        self.as_mut().rust_mut().current = Some((handle, generation));
    }

    /// Sends what the rules queued (the resets are sent around the change).
    fn flush(mut self: Pin<&mut Self>) {
        self.as_mut().sync_identifier();
        let emits = self.as_mut().rust_mut().rules.take_emits();
        for emit in emits {
            match emit {
                Emit::InputsChanged => self.as_mut().inputs_changed(),
                Emit::SelectionChanged => self.as_mut().selection_changed(),
                _ => {}
            }
        }
    }

    fn get_valid_types(&self) -> QStringList {
        list_of(&self.rust().rules.valid_types())
    }

    fn set_valid_types(mut self: Pin<&mut Self>, value: &QStringList) {
        let kinds: Vec<String> = value.iter().map(|s| s.to_string()).collect();
        match self.rust().rules.types_change(&kinds) {
            Err(e) => {
                report(&e);
                return;
            }
            Ok(false) => return,
            Ok(true) => {}
        }
        self.as_mut().begin_reset_model();
        let result = self
            .as_mut()
            .rust_mut()
            .rules
            .set_valid_types(facts().logical(), &kinds);
        match result {
            Ok(()) => self.as_mut().end_reset_model(),
            Err(e) => {
                // The reset ended before the selection moved, as in Python.
                self.as_mut().end_reset_model();
                report(&e);
            }
        }
        self.flush();
    }

    fn get_current_identifier(&self) -> QVariant {
        match self.rust().current {
            Some((handle, _)) => qobject::sel_kept_variant(handle),
            None => QVariant::default(),
        }
    }

    fn set_current_identifier(mut self: Pin<&mut Self>, value: &QVariant) {
        let address = qobject::sel_variant_object(value);
        let fields: Vec<String> = qobject::sel_object_fields(address)
            .iter()
            .map(|s| s.to_string())
            .collect();
        let Some(identifier) = decode_fields(&fields) else {
            return;
        };
        let result = self
            .as_mut()
            .rust_mut()
            .rules
            .set_current_identifier(facts().logical(), &identifier);
        if let Err(e) = result {
            report(&e);
        }
        self.flush();
    }

    fn get_current_index(&self) -> i32 {
        self.rust().rules.current_index() as i32
    }

    fn set_current_index(mut self: Pin<&mut Self>, value: i32) {
        let result = self
            .as_mut()
            .rust_mut()
            .rules
            .set_current_index(facts().logical(), i64::from(value));
        if let Err(e) = result {
            report(&e);
        }
        self.flush();
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rust().rules.row_count(facts().logical()) as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        match self
            .rust()
            .rules
            .data(facts().logical(), i64::from(index.row()), role)
        {
            Ok(Some(SelectorCell::Text(t))) => QVariant::from(&QString::from(t.as_str())),
            Ok(Some(SelectorCell::Int(n))) => QVariant::from(&(n as i32)),
            Ok(None) => QVariant::default(),
            Err(e) => {
                report(&e);
                QVariant::default()
            }
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (role, name) in LogicalSelectorRules::role_names() {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }

    fn refresh_model(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().rules.refresh_model();
        self.as_mut().end_reset_model();
        // The rules queued their own reset signals; only the others are sent.
        self.flush();
    }
}

/// A new model as a `QObject*` address, owned by the QObject at `parent` (0: none).
pub fn new_address(parent: usize) -> usize {
    qobject::new_logical_selector(parent) as usize
}

/// Python's signal for the live objects of `cls`: slot 0 `refreshModel` (selectors, class 1),
/// slot 1 `refreshSeries` (axis series, class 2).
pub fn deliver(cls: i32, slot: i32) {
    qobject::registry_deliver(cls, slot);
}

/// A joystick event for every live axis series (class 2).
pub fn axis_event(guid: &str, kind: i32, identifier: i32, value: f64, synthetic: bool) {
    qobject::registry_axis_event(2, &QString::from(guid), kind, identifier, value, synthetic);
}
