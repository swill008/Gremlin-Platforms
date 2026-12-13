// SPDX-License-Identifier: GPL-3.0-only

//! `InputIdentifier` (H25 part b): the identifier of one input item, a QObject QML names (`signal
//! x(InputIdentifier identifier)`) and Python code makes, reads and hands around. Moved from
//! `gremlin/ui/device.py`; the rules are [`crate::main_window::device::InputIdentifier`].
//!
//! Python code does not read Python attributes (a Rust-made QObject wrapped by shiboken has
//! none): it reads the Qt property `fields` (and `label`, `isValid`, `linearIndex`) through
//! `gremlin/ui/input_identifier.py`. `fields` is a list of five texts: the device id ("" for
//! none), the input type ("axis", "button", "hat", "key"... or ""), "none" / "num" / "key" for
//! the number's form, the number (or the scan code) and "1" when the key is extended. Writing
//! it sets all three parts and sends `changed` once, as `AxisView.show` did.
//!
//! The label reads the device's shown name, so `changed` is also sent to every identifier when
//! Python's `signal.deviceNamesChanged` fires (`gremlin_ui.identifiers_names_changed()`, a
//! direct call in the sender's thread, as the Python connection was).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("gremlin_ui_identifier.h");

        /// A new identifier owned by the QObject at `parent` (0: none).
        #[cxx_name = "gremlin_ui_new_identifier"]
        fn new_identifier(parent: usize) -> *mut InputIdentifier;
        /// Lists an identifier for direct `changed` delivery (`input_identifier.cpp`).
        #[cxx_name = "gremlin_ui_identifier_register"]
        fn identifier_register(identifier: &InputIdentifier);
        /// A failed property read: throws `message` as a JavaScript error into the QML
        /// binding that is reading it and warns as PySide did (`input_identifier.cpp`).
        #[cxx_name = "gremlin_ui_identifier_raise"]
        fn identifier_raise(identifier: &InputIdentifier, property: &QString, message: &QString);
        /// `deleteLater` on the QObject at `address` (`input_identifier.cpp`).
        #[cxx_name = "gremlin_ui_delete_later"]
        fn delete_later(address: usize);
        /// Writes the `fields` property of the identifier at `address`.
        #[cxx_name = "gremlin_ui_identifier_set_fields"]
        fn identifier_set_fields(address: usize, fields: &QStringList);
        /// Reads the `fields` property of the identifier at `address`.
        #[cxx_name = "gremlin_ui_identifier_get_fields"]
        fn identifier_get_fields(address: usize) -> QStringList;
        /// Sends `changed` to every listed identifier now.
        #[cxx_name = "gremlin_ui_identifiers_names_changed"]
        fn identifiers_names_changed();
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, label, READ = get_label, NOTIFY = changed)]
        #[qproperty(bool, is_valid, READ = get_is_valid, NOTIFY = changed)]
        #[qproperty(i32, linear_index, READ = get_linear_index, NOTIFY = changed)]
        #[qproperty(QString, linear_index_error, READ = get_linear_index_error, NOTIFY = changed)]
        #[qproperty(QStringList, fields, READ = get_fields, WRITE = set_fields, NOTIFY = changed)]
        type InputIdentifier = super::InputIdentifierRust;

        #[qsignal]
        fn changed(self: Pin<&mut InputIdentifier>);

        fn get_label(self: &InputIdentifier) -> QString;
        fn get_is_valid(self: &InputIdentifier) -> bool;
        fn get_linear_index(self: &InputIdentifier) -> i32;
        fn get_linear_index_error(self: &InputIdentifier) -> QString;
        fn get_fields(self: &InputIdentifier) -> QStringList;
        fn set_fields(self: Pin<&mut InputIdentifier>, value: &QStringList);
    }

    impl cxx_qt::Initialize for InputIdentifier {}
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};
use gremlin_core::event::InputType;
use gremlin_core::references::IdKey;

use crate::main_window::device::{type_from_text, InputIdentifier as Rules};
use crate::main_window::hosts::facts;

/// Rust state behind `InputIdentifier`.
#[derive(Default)]
pub struct InputIdentifierRust {
    rules: Rules,
}

impl cxx_qt::Initialize for qobject::InputIdentifier {
    fn initialize(self: Pin<&mut Self>) {
        qobject::identifier_register(&self);
    }
}

/// The text form of the three parts (see the module doc).
pub fn encode_fields(rules: &Rules) -> Vec<String> {
    let (kind, number, ext) = match rules.input_id() {
        None => ("none", String::new(), "0"),
        Some(IdKey::Num(n)) => ("num", n.to_string(), "0"),
        Some(IdKey::Key(scan, ext)) => ("key", scan.to_string(), if *ext { "1" } else { "0" }),
        Some(other) => ("num", other.to_string(), "0"),
    };
    vec![
        rules.device_guid().unwrap_or("").to_owned(),
        rules
            .input_type()
            .map(InputType::name)
            .unwrap_or("")
            .to_owned(),
        kind.to_owned(),
        number,
        ext.to_owned(),
    ]
}

/// The three parts of an identifier from its `fields` texts.
pub fn decode_fields(parts: &[String]) -> Option<Rules> {
    let [guid, kind, id_kind, number, ext] = parts else {
        return None;
    };
    let input_type = if kind.is_empty() {
        None
    } else {
        Some(type_from_text(kind).ok()?)
    };
    let id = match id_kind.as_str() {
        "none" => None,
        "num" => Some(IdKey::Num(number.parse().ok()?)),
        "key" => Some(IdKey::Key(number.parse().ok()?, ext == "1")),
        _ => return None,
    };
    Some(Rules::new(
        (!guid.is_empty()).then_some(guid.as_str()),
        input_type,
        id,
    ))
}

impl qobject::InputIdentifier {
    fn get_label(&self) -> QString {
        match self.rust().rules.label(facts().identifier()) {
            Ok(text) => QString::from(text.as_str()),
            Err(e) => {
                // What PySide did for a Python property getter that raised: the exception
                // went to `sys.excepthook` (the traceback), Qt got a warning, QML's binding got the exception
                // as a JavaScript error, and a read from Python gave an empty text.
                facts().report(&e);
                qobject::identifier_raise(
                    self,
                    &QString::from("label"),
                    &QString::from(e.message.as_str()),
                );
                QString::default()
            }
        }
    }

    fn get_is_valid(&self) -> bool {
        self.rust().rules.is_valid()
    }

    fn get_linear_index(&self) -> i32 {
        self.rust()
            .rules
            .linear_index(facts().identifier())
            .ok()
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1)
    }

    fn get_linear_index_error(&self) -> QString {
        match self.rust().rules.linear_index(facts().identifier()) {
            Ok(_) => QString::default(),
            Err(e) => QString::from(format!("{}\n{}", e.class, e.message).as_str()),
        }
    }

    fn get_fields(&self) -> QStringList {
        let mut list = QStringList::default();
        for part in encode_fields(&self.rust().rules) {
            list.append(QString::from(part.as_str()));
        }
        list
    }

    fn set_fields(mut self: Pin<&mut Self>, value: &QStringList) {
        let parts: Vec<String> = value.iter().map(|s| s.to_string()).collect();
        let Some(rules) = decode_fields(&parts) else {
            log::error!("InputIdentifier.fields: not understood: {parts:?}");
            return;
        };
        self.as_mut().rust_mut().rules = rules;
        self.as_mut().changed();
    }
}

/// A new identifier as a `QObject*` address, owned by the QObject at `parent` (0: none).
pub fn new_address(parent: usize) -> usize {
    qobject::new_identifier(parent) as usize
}

/// `signal.deviceNamesChanged`: every identifier's label may read differently now.
pub fn names_changed() {
    qobject::identifiers_names_changed();
}

/// The three parts of the identifier at `address` (None: there is none, or its `fields` are
/// not understood).
pub fn rules_at(address: usize) -> Option<Rules> {
    let parts: Vec<String> = qobject::identifier_get_fields(address)
        .iter()
        .map(|s| s.to_string())
        .collect();
    decode_fields(&parts)
}

/// Writes all three parts of the identifier at `address` (`changed` once).
pub fn set_rules_at(address: usize, rules: &Rules) {
    let mut parts = QStringList::default();
    for part in encode_fields(rules) {
        parts.append(QString::from(part.as_str()));
    }
    qobject::identifier_set_fields(address, &parts);
}

// TEMP (TMP-27): removed at J3 (the switch); only the Python entry points call it
/// `deleteLater` on the QObject at `address` (the object must still exist).
pub fn delete_object_later(address: usize) {
    qobject::delete_later(address);
}

/// The identifier objects the Scripts page's Logical Device model hands to QML
/// (`rust_install._ScriptsBackend.identifier_object` / `identifier_fields`): a new
/// `InputIdentifier` of the Logical Device's control, owned by the QObject at `parent`, and
/// the type and number of one. Main thread only.
pub struct QtIdentifiers;

impl crate::backends::scripts::IdentifierObjects for QtIdentifiers {
    fn create(
        &self,
        parent: usize,
        input_type: InputType,
        input_id: i64,
    ) -> crate::scripts_window::Res<usize> {
        let address = new_address(parent);
        let rules = Rules::new(
            Some(gremlin_core::event::UUID_LOGICAL_DEVICE),
            Some(input_type),
            Some(IdKey::Num(input_id)),
        );
        let mut parts = QStringList::default();
        for part in encode_fields(&rules) {
            parts.append(QString::from(part.as_str()));
        }
        qobject::identifier_set_fields(address, &parts);
        Ok(address)
    }

    fn fields(&self, address: usize) -> crate::scripts_window::Res<(InputType, i64)> {
        let parts: Vec<String> = qobject::identifier_get_fields(address)
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rules = decode_fields(&parts).ok_or_else(|| {
            crate::scripts_window::PyError::new("ValueError", "not an input identifier")
        })?;
        match (rules.input_type(), rules.input_id()) {
            (Some(kind), Some(IdKey::Num(id))) => Ok((kind, *id)),
            _ => Err(crate::scripts_window::PyError::new(
                "TypeError",
                "the identifier has no type or number",
            )),
        }
    }
}
