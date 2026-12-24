// SPDX-License-Identifier: GPL-3.0-only

//! `ActionRegistry`: the action kinds as the QML sees them (16 S47, L16). `ActionRegistry {}`
//! (`import Gremlin.Backend`) has two read-only properties: `kindsJson`, every declaration of
//! [`gremlin_core::action_registry`] in its JSON form plus the heading's shown words
//! (`heading_title`), and `headingsJson`, the headings in the order the Add Action Menu shows
//! them. It is not called `ActionKinds`: every form imports `qml/action_kinds.js as ActionKinds`.
//! No thread: both are read on the Qt thread and never change.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

use serde_json::{json, Value};

use gremlin_core::action_registry;

use crate::action_editors::offered::HEADING_ORDER;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, kinds_json, cxx_name = "kindsJson", READ = kinds_json_get, CONSTANT)]
        #[qproperty(QString, headings_json, cxx_name = "headingsJson", READ = headings_json_get, CONSTANT)]
        type ActionRegistry = super::ActionRegistryRust;

        fn kinds_json_get(self: &ActionRegistry) -> QString;
        fn headings_json_get(self: &ActionRegistry) -> QString;
    }
}

use cxx_qt_lib::QString;

/// Rust state behind `ActionRegistry` (none: the registry is read each time).
#[derive(Default)]
pub struct ActionRegistryRust {}

/// Every kind as JSON: [`ActionDeclaration::to_json`](action_registry::ActionDeclaration::to_json)
/// with `heading_title`, in `all()` order.
pub fn kinds_json() -> String {
    let kinds: Vec<Value> = action_registry::all()
        .iter()
        .map(|d| {
            let mut one = d.to_json();
            one["heading_title"] = json!(d.heading.title());
            one
        })
        .collect();
    Value::Array(kinds).to_string()
}

/// The headings as JSON, `[{"heading": "map_to", "title": "Map to"}, ...]`, in the menu's order.
pub fn headings_json() -> String {
    let headings: Vec<Value> = HEADING_ORDER
        .iter()
        .map(|h| json!({"heading": json!(h), "title": h.title()}))
        .collect();
    Value::Array(headings).to_string()
}

impl qobject::ActionRegistry {
    fn kinds_json_get(&self) -> QString {
        QString::from(kinds_json().as_str())
    }

    fn headings_json_get(&self) -> QString {
        QString::from(headings_json().as_str())
    }
}

#[cfg(test)]
mod tests;
