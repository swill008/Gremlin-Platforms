// SPDX-License-Identifier: GPL-3.0-only

//! `KeyboardLayoutModel`: the Keyboard page's row model (05 S128, S131, S142; moved from
//! `gremlin/ui/keyboard_layout.py`'s Qt side). A subclass of the shared
//! [`ControlLayoutModel`](crate::control_layout_model) (`#[base = ControlLayoutModel]`), made
//! by QML (`KeyboardLayoutModel {}`, `import Gremlin.Backend`). Every QML-facing name of the
//! Python model is kept: the base's roles, signals, properties and slots, plus the role
//! `liveIndex`, the signals `keyGroupsChanged`, `stampChanged` and `followInput(parentKey)`,
//! the property `stamp` and the slots `kindAt`, `valueAt`, `addKey(data, mode)` and
//! `canDelete(key)`.
//!
//! The page's rules are [`crate::binding_pages::keyboard_layout`]; the Qt-free core that holds
//! the engine, the live tint and the notice handling is
//! [`crate::binding_pages::keyboard_qt`]; the Python side (the profile, the Keyboard module
//! file's layout and names, the key table) is
//! [`crate::binding_pages::keyboard_python`]. The program's key events and unsaved-layout
//! notices reach every live model at once and directly (`keyboard_layout_model.cpp`), on the
//! main thread, as the queued connection to Python's slot did.

// cxx-qt's generated bridge code holds `unsafe` blocks and `export_name`; no pointer crosses
// into hand-written Rust.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("gremlin_ui/src/control_layout_model.cxxqt.h");
        type ControlLayoutModel = crate::control_layout_model::qobject::ControlLayoutModel;

        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;

        include!("gremlin_ui_keyboard.h");

        /// Lists a model so the program's events reach it at once.
        #[cxx_name = "gremlin_ui_keyboard_register"]
        fn keyboard_register(model: &KeyboardLayoutModel);
        /// Calls the model slot for `kind` (0 key event, 1 unsaved layout dropped) on every
        /// listed model, now; false when this is not the models' thread.
        #[cxx_name = "gremlin_ui_keyboard_deliver"]
        fn keyboard_deliver(kind: i32, ident: i64, pressed: bool, synthetic: bool) -> bool;
        /// Calls the model slot `onNotice` on every listed model, now; false when this is not
        /// the models' thread.
        #[cxx_name = "gremlin_ui_keyboard_notice"]
        fn keyboard_notice(name: &QString, a: &QString, b: &QString) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = ControlLayoutModel]
        #[qml_element]
        #[qproperty(i32, stamp, READ = get_stamp, NOTIFY = stamp_changed)]
        type KeyboardLayoutModel = super::KeyboardLayoutModelRust;

        #[qsignal]
        fn key_groups_changed(self: Pin<&mut KeyboardLayoutModel>);
        #[qsignal]
        fn stamp_changed(self: Pin<&mut KeyboardLayoutModel>);
        /// A key was pressed and the page should show its row (D-05-FOLLOW-ALL-PAGES): its
        /// parent key.
        #[qsignal]
        fn follow_input(self: Pin<&mut KeyboardLayoutModel>, parent_key: &QString);

        fn get_stamp(self: &KeyboardLayoutModel) -> i32;

        #[qinvokable]
        fn kind_at(self: &KeyboardLayoutModel, index: i32) -> QString;
        #[qinvokable]
        fn value_at(self: &KeyboardLayoutModel, index: i32) -> f64;
        /// Adds the pressed key to the mode being viewed (S73), one Undo step. `data`: the
        /// pressed keys, each a `[scan code, extended]` pair; returns the row key to select
        /// ("": nothing).
        #[qinvokable]
        fn add_key(
            self: Pin<&mut KeyboardLayoutModel>,
            data: &QList_QVariant,
            mode: &QString,
        ) -> QString;
        #[qinvokable]
        fn can_delete(self: &KeyboardLayoutModel, key: &QString) -> bool;

        /// A key event (`ident` is the key id): the tint, the stamp and the follow. Called by
        /// the program's key listener, directly.
        #[qinvokable]
        fn on_key(self: Pin<&mut KeyboardLayoutModel>, ident: i64, pressed: bool, synthetic: bool);
        /// The unsaved layout was discarded or replaced: read it again.
        #[qinvokable]
        fn on_pending(self: Pin<&mut KeyboardLayoutModel>);
        /// One of the program's change notices (`_on_profile`, `_on_mode_renamed(old, new)`,
        /// `_on_mode_deleted(mode)`, `_on_cant_send`).
        #[qinvokable]
        fn on_notice(self: Pin<&mut KeyboardLayoutModel>, name: &QString, a: &QString, b: &QString);
    }

    impl cxx_qt::Initialize for KeyboardLayoutModel {}
}

use std::pin::Pin;
use std::rc::Rc;

use cxx_qt::casting::Upcast;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString, QVariant};

use crate::binding_pages::keyboard_layout::KeyLive;
use crate::binding_pages::keyboard_python::{new_parts, PyKeyboard};
use crate::binding_pages::keyboard_qt::KeyboardCore;
use crate::binding_pages::qt_base::BaseCall;
use crate::control_layout_model::qobject::ControlLayoutModel;

/// The Rust side of `KeyboardLayoutModel`.
#[derive(Default)]
pub struct KeyboardLayoutModelRust {
    core: Option<Rc<KeyboardCore<PyKeyboard>>>,
}

impl cxx_qt::Initialize for qobject::KeyboardLayoutModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let Some(parts) = new_parts() else {
            return;
        };
        let live = KeyLive::new();
        let core = Rc::new(KeyboardCore::new(
            parts.backend,
            parts.queue,
            parts.hooks,
            live,
        ));
        self.as_mut().rust_mut().core = Some(core.clone());
        qobject::keyboard_register(&self);
        // The first rebuild, through the base.
        let base: Pin<&mut ControlLayoutModel> = self.upcast_pin();
        base.install(core.driver.clone(), parts.host);
    }
}

/// `[scan code, extended]` from one pressed key's value: a list of two numbers or flags.
fn code_of(value: &QVariant) -> Option<Vec<i64>> {
    let list = value.value::<QList<QVariant>>()?;
    let numbers: Vec<i64> = list
        .iter()
        .map(|v| {
            v.value::<i64>()
                .or_else(|| v.value::<bool>().map(i64::from))
                .unwrap_or(0)
        })
        .collect();
    (numbers.len() >= 2).then_some(numbers)
}

impl qobject::KeyboardLayoutModel {
    fn get_stamp(&self) -> i32 {
        self.rust()
            .core
            .as_ref()
            .map_or(0, |c| i32::try_from(c.live.stamp()).unwrap_or(i32::MAX))
    }

    fn kind_at(&self, index: i32) -> QString {
        self.rust()
            .core
            .as_ref()
            .map_or_else(QString::default, |c| {
                QString::from(c.live.kind_at(i64::from(index)).as_str())
            })
    }

    fn value_at(&self, index: i32) -> f64 {
        self.rust()
            .core
            .as_ref()
            .map_or(0.0, |c| c.live.value_at(i64::from(index)))
    }

    fn add_key(mut self: Pin<&mut Self>, data: &QList<QVariant>, mode: &QString) -> QString {
        let Some(core) = self.rust().core.clone() else {
            return QString::default();
        };
        // `data[0]`'s code; no key: nothing (`if not data: return ""`).
        let Some(code) = data.iter().next().and_then(code_of) else {
            return QString::default();
        };
        let mut sink = ControlLayoutModel::sink(self.as_mut().upcast_pin());
        QString::from(core.add_key(&mut sink, &code, &mode.to_string()).as_str())
    }

    fn can_delete(&self, key: &QString) -> bool {
        self.rust()
            .core
            .as_ref()
            .is_some_and(|c| c.can_delete(&key.to_string()))
    }

    fn on_key(mut self: Pin<&mut Self>, ident: i64, pressed: bool, synthetic: bool) {
        let Some(core) = self.rust().core.clone() else {
            return;
        };
        let mut sink = ControlLayoutModel::sink(self.as_mut().upcast_pin());
        core.on_key(&mut sink, Some(ident), pressed, synthetic);
    }

    fn on_pending(mut self: Pin<&mut Self>) {
        let Some(core) = self.rust().core.clone() else {
            return;
        };
        let mut sink = ControlLayoutModel::sink(self.as_mut().upcast_pin());
        core.pending_reloaded(&mut sink);
    }
}

impl qobject::KeyboardLayoutModel {
    fn on_notice(self: Pin<&mut Self>, name: &QString, a: &QString, b: &QString) {
        let (a, b) = (a.to_string(), b.to_string());
        let call = match name.to_string().as_str() {
            "_on_profile" => BaseCall::OnProfile,
            "_on_mode_renamed" => BaseCall::OnModeRenamed(a, b),
            "_on_mode_deleted" => BaseCall::OnModeDeleted(a),
            "_on_cant_send" => BaseCall::OnCantSend,
            other => {
                log::error!("KeyboardLayoutModel: no notice {other}");
                return;
            }
        };
        let base: Pin<&mut ControlLayoutModel> = self.upcast_pin();
        base.call(call);
    }
}

/// A key event for every live model, now (the program's key listener, on the main thread).
pub fn deliver_key(ident: i64, pressed: bool, synthetic: bool) {
    if !qobject::keyboard_deliver(0, ident, pressed, synthetic) {
        log::error!("KeyboardLayoutModel: a key event off the main thread");
    }
}

/// The unsaved Keyboard layout was dropped or replaced: every live model reads it again.
pub fn deliver_pending() {
    if !qobject::keyboard_deliver(1, 0, false, false) {
        log::error!("KeyboardLayoutModel: a layout notice off the main thread");
    }
}

/// One of the program's change notices for every live model, now.
pub fn deliver_notice(name: &str, a: &str, b: &str) {
    if !qobject::keyboard_notice(&QString::from(name), &QString::from(a), &QString::from(b)) {
        log::error!("KeyboardLayoutModel: a notice off the main thread");
    }
}
