// SPDX-License-Identifier: GPL-3.0-only

//! PACK-SENS piece E: the Sensitivity window's Qt side (05 S155-S160). What the old program's
//! Sensitivity backend did with Qt objects (`c_created`, `c_set_layout`, `c_connect_feed`,
//! `c_cached_live`, `c_timer`, the editors' Qt objects and the
//! page's slots) is [`SensitivityQt`], over two ports:
//! - [`QtOps`]: the Qt calls (this file's [`RealQt`] over `sensitivity_live.cpp`; a fake in
//!   tests);
//! - [`WindowWorld`]: what the program answers (the edit lock, the input feed and cache;
//!   `app/src/sensitivity_wiring.rs`).
//!
//! The page (the Device Bindings model) is asked by slot name over its address
//! (`gremlin_ui_editor_invoke`), the model is called back by its invokables, the two timers
//! run on the program clock and reach the model on the main thread. The backend's own calls
//! (read, write, buttons, the editors' data) are piece B, C and D's: they call this through
//! [`SensitivityQt::call`] (the calls named in the contract that are Qt's) and
//! [`SensitivityQt::page`].

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

use cxx_qt_lib::{QList, QString, QVariant};
use serde_json::Value;

use crate::action_editor_models as editors_rs;

mod side;
mod window;

pub use side::{FeedEvent, QtOps, QtPage, SensitivityQt, WindowWorld};
pub use window::SensitivityWindow;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;

        include!("gremlin_ui_sensitivity.h");

        #[cxx_name = "gremlin_ui_sens_watch"]
        fn sens_watch(model: usize, handle: u64);
        #[cxx_name = "gremlin_ui_sens_alive"]
        fn sens_alive(model: usize) -> bool;
        #[cxx_name = "gremlin_ui_sens_set_layout"]
        fn sens_set_layout(model: usize, layout: usize) -> bool;
        #[cxx_name = "gremlin_ui_sens_follow_activity"]
        fn sens_follow_activity(model: usize, owner: usize) -> bool;
        #[cxx_name = "gremlin_ui_sens_page_invoke"]
        fn sens_page_invoke(
            model: usize,
            name: &QString,
            args: &QList_QVariant,
            found: &mut bool,
        ) -> QVariant;
        #[cxx_name = "gremlin_ui_sens_page_property"]
        fn sens_page_property(model: usize, name: &QString) -> QVariant;
        #[cxx_name = "gremlin_ui_sens_variant_text"]
        fn sens_variant_text(value: &QVariant) -> QString;
        #[cxx_name = "gremlin_ui_sens_variant_bool"]
        fn sens_variant_bool(value: &QVariant) -> bool;
        #[cxx_name = "gremlin_ui_sens_wire_editor"]
        fn sens_wire_editor(editor: usize, model: usize, slot: &QString) -> bool;
    }

    extern "Rust" {
        /// The window model at the watched address was destroyed.
        #[cxx_name = "gremlin_ui_sens_model_gone"]
        fn model_gone(handle: u64);
    }
}

/// The model's `handle` is gone: every Qt side forgets its record.
fn model_gone(handle: u64) {
    side::model_gone(handle);
}

/// A JSON value as the Qt value a slot takes (an int fits 32 bits where it can).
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
        Value::String(t) => QVariant::from(&QString::from(t.as_str())),
        other => QVariant::from(&QString::from(other.to_string().as_str())),
    }
}

fn list_of(args: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for arg in args {
        list.append(variant_of(arg));
    }
    list
}

/// The Qt calls over the real objects (main thread only).
pub struct RealQt;

impl QtOps for RealQt {
    fn watch(&self, model: usize, handle: u64) {
        ffi::sens_watch(model, handle);
    }

    fn alive(&self, model: usize) -> bool {
        ffi::sens_alive(model)
    }

    fn set_layout(&self, model: usize, layout: usize) -> bool {
        ffi::sens_set_layout(model, layout)
    }

    fn follow_activity(&self, model: usize, owner: usize) -> bool {
        ffi::sens_follow_activity(model, owner)
    }

    fn page_invoke(&self, model: usize, name: &str, args: &[Value]) -> Option<Value> {
        let mut found = false;
        let value = ffi::sens_page_invoke(model, &QString::from(name), &list_of(args), &mut found);
        if !found {
            return None;
        }
        // The slots the page answers: text, a flag, or nothing.
        Some(match name {
            "canDelete" | "paneDirty" | "applyEdit" => Value::Bool(ffi::sens_variant_bool(&value)),
            "endPane" => Value::Null,
            _ => Value::String(ffi::sens_variant_text(&value).to_string()),
        })
    }

    fn page_property(&self, model: usize, name: &str) -> Option<String> {
        let value = ffi::sens_page_property(model, &QString::from(name));
        value
            .is_valid()
            .then(|| ffi::sens_variant_text(&value).to_string())
    }

    fn model_invoke(&self, model: usize, name: &str, args: &[Value]) {
        if editors_rs::invoke(model, name, &list_of(args)).is_none() {
            log::error!("Sensitivity: the window model has no {name}");
        }
    }

    fn new_editor(&self, model: usize, handle: u64) -> usize {
        editors_rs::new_editor("response-curve", handle, model)
    }

    fn wire_editor(&self, editor: usize, model: usize, slot: &str) -> bool {
        ffi::sens_wire_editor(editor, model, &QString::from(slot))
    }

    fn editor_invoke(&self, editor: usize, name: &str, args: &[Value]) {
        if editors_rs::invoke(editor, name, &list_of(args)).is_none() {
            log::error!("Sensitivity: the curve editor has no {name}");
        }
    }

    fn delete_editor(&self, editor: usize) {
        editors_rs::delete_later(editor);
    }
}

#[cfg(test)]
mod qt; // the Qt objects, off-screen, in a child process
#[cfg(test)]
mod tests;
