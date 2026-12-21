// SPDX-License-Identifier: GPL-3.0-only

//! The action editor models (05): one Qt object per node of a binding's action tree, made
//! by [`crate::action_tree_editors`] through [`new_editor`] (`src/action_editors.cpp`; the
//! binding model is their Qt parent). The editor's record (binding, node, action, indices)
//! is kept by the editors' backend ([`crate::action_editor_backend`]) under the handle.
//! Each model carries the base `ActionModel`'s members (the `BEGIN BASE` blocks, kept by
//! hand; their Rust side is [`action_base!`]) and its own, on the rules in
//! [`crate::action_editors`]; [`crate::action_editor_host`] reads the action from the
//! backend, writes it back and replays each rule's effects.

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
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;

        include!("gremlin_ui_action_editors.h");

        /// A `QVariant` holding the `QObject*` at the address.
        #[cxx_name = "gremlin_ui_editor_object_variant"]
        fn editor_object_variant(address: usize) -> QVariant;
        /// The address of the `QObject*` a `QVariant` holds (0: none).
        #[cxx_name = "gremlin_ui_editor_variant_object"]
        fn editor_variant_object(value: &QVariant) -> usize;

        /// A new editor model for the action tag (0: none), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_action_editor"]
        fn new_action_editor(tag: &QString, handle: u64, parent: usize) -> usize;

        /// Emits the signal `name` of the QObject at `address` at once.
        #[cxx_name = "gremlin_ui_editor_emit"]
        fn editor_emit(address: usize, name: &QString);
        /// Deletes the QObject at `address` once control is back in the event loop.
        #[cxx_name = "gremlin_ui_editor_delete_later"]
        fn editor_delete_later(address: usize);
        /// The same with one `double` argument.
        #[cxx_name = "gremlin_ui_editor_emit_double"]
        fn editor_emit_double(address: usize, name: &QString, value: f64);

        /// Response Curve's `Deadzone` (`handle`: its editor's), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_rc_deadzone"]
        fn new_rc_deadzone(parent: usize, handle: u64) -> usize;
        /// One of Response Curve's dot objects (`id`: its number in the editor), a child of
        /// `parent`.
        #[cxx_name = "gremlin_ui_new_rc_point"]
        fn new_rc_point(parent: usize, handle: u64, id: u64) -> usize;
        /// A Condition editor (kind 0 Joystick, 1 Keyboard, 2 Current Input, 3 vJoy, 4
        /// Logical Device) of the condition `key` of the editor `handle`, a child of `parent`.
        #[cxx_name = "gremlin_ui_new_cond_editor"]
        fn new_cond_editor(kind: i32, parent: usize, handle: u64, key: i64) -> usize;
        /// A comparator's editor (kind 0 range, 1 pressed, 2 direction), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_cmp_editor"]
        fn new_cmp_editor(kind: i32, parent: usize, handle: u64, key: i64) -> usize;
        /// A direction comparator's hat list, a child of `parent`.
        #[cxx_name = "gremlin_ui_new_cond_hat"]
        fn new_cond_hat(parent: usize, handle: u64, key: i64) -> usize;
        /// Emits the signal `name` of the QObject at `address` with a QVariant argument.
        #[cxx_name = "gremlin_ui_editor_emit_variant"]
        fn editor_emit_variant(address: usize, name: &QString, value: &QVariant);
        /// Calls the invokable `name` of the QObject at `address` after `ms` ms on the Qt
        /// thread (a `QTimer` single shot; nothing when the object is gone by then).
        #[cxx_name = "gremlin_ui_editor_later"]
        fn editor_later(address: usize, ms: i32, name: &QString);
        /// Macro's step list model (`handle`: its editor's), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_macro_list"]
        fn new_macro_list(parent: usize, handle: u64) -> usize;
        /// One of Macro's step models (`key`: the step's number in the editor's record,
        /// `tag` its kind), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_macro_step"]
        fn new_macro_step(parent: usize, handle: u64, key: u64, tag: &QString) -> usize;
        /// The int property `name` of the QObject at `address` (-1: none such).
        #[cxx_name = "gremlin_ui_editor_int_property"]
        fn editor_int_property(address: usize, name: &QString) -> i32;
        /// Calls the slot or invokable `name` of the QObject at `address` with `args`.
        #[cxx_name = "gremlin_ui_editor_invoke"]
        fn editor_invoke(
            address: usize,
            name: &QString,
            args: &QList_QVariant,
            found: &mut bool,
        ) -> QVariant;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        // BEGIN EDITOR UnknownActionModel (hand-written)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, note, cxx_name = "note", READ = note_get, CONSTANT)]
        // BEGIN BASE UnknownActionModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type UnknownActionModel = super::UnknownActionModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut UnknownActionModel>);

        fn input_type_get(self: &UnknownActionModel) -> i32;

        fn name_get(self: &UnknownActionModel) -> QString;

        fn qml_path_get(self: &UnknownActionModel) -> QString;

        fn icon_get(self: &UnknownActionModel) -> QString;

        fn user_feedback_get(self: &UnknownActionModel) -> QList_QVariant;

        fn shared_with_get(self: &UnknownActionModel) -> QString;

        fn is_valid_get(self: &UnknownActionModel) -> bool;

        fn id_get(self: &UnknownActionModel) -> QString;

        fn sequence_index_get(self: &UnknownActionModel) -> i32;

        fn root_action_id_get(self: &UnknownActionModel) -> QString;

        fn last_in_container_get(self: &UnknownActionModel) -> bool;

        fn can_change_activation_get(self: &UnknownActionModel) -> bool;

        fn action_behavior_get(self: &UnknownActionModel) -> QString;

        fn compatible_actions_get(self: &UnknownActionModel) -> QStringList;

        fn action_label_get(self: &UnknownActionModel) -> QString;
        fn action_label_set(self: Pin<&mut UnknownActionModel>, value: &QString);

        fn activate_on_press_get(self: &UnknownActionModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut UnknownActionModel>, value: bool);

        fn activate_on_release_get(self: &UnknownActionModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut UnknownActionModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &UnknownActionModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut UnknownActionModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut UnknownActionModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut UnknownActionModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut UnknownActionModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut UnknownActionModel>, handle: u64, address: usize);
        // END BASE UnknownActionModel

        /// The warning of an action of a type this program doesn't have (04 Q7).
        fn note_get(self: &UnknownActionModel) -> QString;
        // END EDITOR UnknownActionModel
    }
}

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QPointF, QString, QStringList, QVariant};
use serde_json::{json, Map, Value};

use crate::action_editor_backend::base_calls::BaseProp;
use crate::action_editor_backend::{editor_call, editor_try, CallCx};
use crate::action_editor_host::{self as host, Handle, Sink};
use crate::action_editors::curve_json::{rc_curve_json, rc_curve_of};
use crate::action_editors::response_curve::{PointView, ResponseCurveEditor};
use crate::action_editors::simple::{self, SimpleEditor, Val};
use crate::action_editors::{Effect, Outcome, SlotError};
use crate::editor_error::EditorError;

type VariantMap = QMap<QMapPair_QString_QVariant>;

// ---- Qt-side helpers and the base macro (action_editor_models/qt_support.rs) -------------

#[macro_use]
mod qt_support;
use self::qt_support::*;
pub use self::qt_support::{
    delete_later, editor_model_address, emit, emit_signal, int_property, invoke, invoke_json,
    new_editor,
};

// ---- table-driven editors (action_editor_models/simple_support.rs) -------------------------

mod simple_support;
pub use self::simple_support::set_logical_target;
use self::simple_support::*;

// ---- the editors, each with its own bridge and Rust impl (action_editor_models/) -----------
//
// The shims above (and the Unknown action below) stay in this file's bridge; every other
// editor family has a bridge of its own, `src/action_editor_<family>_bridge.rs` (cxx-qt-build
// takes one folder of bridge files per QML module), declared as the `bridge` module of its
// family's file here, so no file holds more than one subject.

pub mod condition_model;
pub mod effect_editors;
pub mod group_b;
pub mod map_editors;
pub mod reference_model;
pub mod response_curve;
pub mod simple_editors;
pub use response_curve::{rc_kept_curves, rc_live_event, rc_restore_kept};

// ---- Unknown action (hand-written) ----------------------------------------------------------

/// Rust state behind `UnknownActionModel`: the editor of an action of a type this program
/// doesn't have, a note and nothing to edit (`gremlin/ui/unknown_action_model.py`).
#[derive(Default)]
pub struct UnknownActionModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for UnknownActionModelRust {}

action_base!(UnknownActionModel);

#[cfg(test)]
mod unknown_tests;

impl qobject::UnknownActionModel {
    fn note_get(&self) -> QString {
        text_of(&host::base_get(self.handle(), BaseProp::Note))
    }
}

// ---- Macro ---------------------------------------------------------------------------------

pub mod macro_editor;
pub use macro_editor::{macro_orphan_record, MacroModelRust, MacroStepListRust, MacroStepRust};
