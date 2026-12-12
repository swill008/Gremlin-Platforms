// SPDX-License-Identifier: GPL-3.0-only

//! H24 part b: the action editor models on Rust (05). Python's binding model makes them
//! through `gremlin_ui.new_action_editor(tag, handle, parent)` (`src/action_editors.cpp`,
//! the binding model is their Qt parent, as it was the Python models' parent) and keeps the
//! editor's record (data, binding, indices) in `gremlin/ui/rust_action_editors.py` under
//! the handle. Each model carries the base `ActionModel`'s members (the `BEGIN BASE` blocks,
//! written by `action_editor_models/gen_bridge.py`; their Rust side is [`action_base!`]) and
//! its own, on the rules in [`crate::action_editors`]; [`crate::action_editor_host`] reads
//! the Python data, writes it back and replays each rule's effects.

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

        /// A new editor model for the action tag (0: none), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_action_editor"]
        fn new_action_editor(tag: &QString, handle: u64, parent: usize) -> usize;

        /// Emits the signal `name` of the QObject at `address` at once.
        #[cxx_name = "gremlin_ui_editor_emit"]
        fn editor_emit(address: usize, name: &QString);
        /// The same with one `double` argument.
        #[cxx_name = "gremlin_ui_editor_emit_double"]
        fn editor_emit_double(address: usize, name: &QString, value: f64);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        // BEGIN BASE ResponseCurveModel (gen_bridge.py)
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
        type ResponseCurveModel = super::ResponseCurveModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut ResponseCurveModel>);

        fn input_type_get(self: &ResponseCurveModel) -> i32;

        fn name_get(self: &ResponseCurveModel) -> QString;

        fn qml_path_get(self: &ResponseCurveModel) -> QString;

        fn icon_get(self: &ResponseCurveModel) -> QString;

        fn user_feedback_get(self: &ResponseCurveModel) -> QList_QVariant;

        fn shared_with_get(self: &ResponseCurveModel) -> QString;

        fn is_valid_get(self: &ResponseCurveModel) -> bool;

        fn id_get(self: &ResponseCurveModel) -> QString;

        fn sequence_index_get(self: &ResponseCurveModel) -> i32;

        fn root_action_id_get(self: &ResponseCurveModel) -> QString;

        fn last_in_container_get(self: &ResponseCurveModel) -> bool;

        fn can_change_activation_get(self: &ResponseCurveModel) -> bool;

        fn action_behavior_get(self: &ResponseCurveModel) -> QString;

        fn compatible_actions_get(self: &ResponseCurveModel) -> QStringList;

        fn action_label_get(self: &ResponseCurveModel) -> QString;
        fn action_label_set(self: Pin<&mut ResponseCurveModel>, value: &QString);

        fn activate_on_press_get(self: &ResponseCurveModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut ResponseCurveModel>, value: bool);

        fn activate_on_release_get(self: &ResponseCurveModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut ResponseCurveModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &ResponseCurveModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut ResponseCurveModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut ResponseCurveModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut ResponseCurveModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut ResponseCurveModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut ResponseCurveModel>, handle: u64, address: usize);
        // END BASE ResponseCurveModel
    }
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QStringList, QVariant};
use serde_json::{Map, Value};

use crate::action_editor_host::{self as host, Handle, Sink};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// `gremlin_ui.new_action_editor`: the new model's address, or 0 for a tag with no Rust
/// editor.
pub fn new_editor(tag: &str, handle: u64, parent: usize) -> usize {
    qobject::new_action_editor(&QString::from(tag), handle, parent)
}

/// A JSON value as Python's value reached QML (an int fits 32 bits where it can).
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
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => QVariant::from(&map_of(map)),
    }
}

fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

fn map_of(map: &Map<String, Value>) -> VariantMap {
    let mut out = VariantMap::default();
    for (key, item) in map {
        out.insert(QString::from(key.as_str()), variant_of(item));
    }
    out
}

fn text_of(value: &Value) -> QString {
    QString::from(value.as_str().unwrap_or_default())
}

/// Emits a signal of the object at `address` (signals go out by name, so a property read
/// can send them as Python's did).
fn emit(address: usize, name: &str) {
    qobject::editor_emit(address, &QString::from(name));
}

/// Replays effects on a model whose signals all live on the model itself.
struct QtSink {
    address: usize,
}

impl Sink for QtSink {
    fn signal(&mut self, name: &'static str) {
        emit(self.address, name);
    }

    fn item_signal(&mut self, name: &'static str, index: usize) {
        log::error!("no signal {name}[{index}]");
    }
}

/// The base `ActionModel` members of an editor model.
macro_rules! action_base {
    ($ty:ident) => {
        impl qobject::$ty {
            fn handle(&self) -> Handle {
                self.rust().handle
            }

            fn set_handle(mut self: Pin<&mut Self>, handle: u64, address: usize) {
                self.as_mut().rust_mut().handle = handle;
                self.as_mut().rust_mut().address = address;
            }

            fn sink(&self) -> QtSink {
                QtSink {
                    address: self.rust().address,
                }
            }

            fn input_type_get(&self) -> i32 {
                let v = host::base_get(self.handle(), "inputType");
                i32::try_from(v.as_i64().unwrap_or(0)).unwrap_or(0)
            }

            fn name_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), "name"))
            }

            fn qml_path_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), "qmlPath"))
            }

            fn icon_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), "icon"))
            }

            fn user_feedback_get(&self) -> QList<QVariant> {
                match host::base_get(self.handle(), "userFeedback") {
                    Value::Array(items) => list_of(&items),
                    _ => QList::default(),
                }
            }

            fn shared_with_get(&self) -> QString {
                QString::from(host::shared_with(self.handle()).as_str())
            }

            fn is_valid_get(&self) -> bool {
                host::base_get(self.handle(), "isValid")
                    .as_bool()
                    .unwrap_or(false)
            }

            fn id_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), "id"))
            }

            fn sequence_index_get(&self) -> i32 {
                let v = host::base_get(self.handle(), "sequenceIndex");
                i32::try_from(v.as_i64().unwrap_or(0)).unwrap_or(0)
            }

            fn root_action_id_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), "rootActionId"))
            }

            fn last_in_container_get(&self) -> bool {
                host::base_get(self.handle(), "lastInContainer")
                    .as_bool()
                    .unwrap_or(false)
            }

            fn can_change_activation_get(&self) -> bool {
                host::base_rules(self.handle(), "canChangeActivation")
                    .is_some_and(|b| b.can_change_activation())
            }

            fn action_behavior_get(&self) -> QString {
                QString::from(self.rust().behavior(self.handle()).as_str())
            }

            fn compatible_actions_get(&self) -> QStringList {
                let mut list = QList::<QString>::default();
                for name in host::compatible_actions(self.handle()) {
                    list.append(QString::from(name.as_str()));
                }
                QStringList::from(&list)
            }

            fn action_label_get(&self) -> QString {
                host::base_rules(self.handle(), "actionLabel")
                    .map(|b| QString::from(b.label()))
                    .unwrap_or_default()
            }

            fn action_label_set(self: Pin<&mut Self>, value: &QString) {
                let handle = self.handle();
                host::set_action_label(handle, &value.to_string(), &mut self.sink());
            }

            fn activate_on_press_get(&self) -> bool {
                host::base_rules(self.handle(), "activateOnPress")
                    .is_some_and(|b| b.activate_on_press())
            }

            fn activate_on_press_set(self: Pin<&mut Self>, value: bool) {
                let handle = self.handle();
                host::set_activation(handle, true, value, &mut self.sink());
            }

            fn activate_on_release_get(&self) -> bool {
                host::base_rules(self.handle(), "activateOnRelease")
                    .is_some_and(|b| b.activate_on_release())
            }

            fn activate_on_release_set(self: Pin<&mut Self>, value: bool) {
                let handle = self.handle();
                host::set_activation(handle, false, value, &mut self.sink());
            }

            fn get_actions(&self, selector: &QString) -> QList<QVariant> {
                let found = host::call(
                    self.handle(),
                    "getActions",
                    "get_actions",
                    vec![Value::from(selector.to_string())],
                );
                let mut list = QList::<QVariant>::default();
                for address in found.as_array().into_iter().flatten() {
                    let address = address.as_u64().unwrap_or(0);
                    list.append(qobject::editor_object_variant(
                        usize::try_from(address).unwrap_or(0),
                    ));
                }
                list
            }

            fn append_action(self: Pin<&mut Self>, action_name: &QString, selector: &QString) {
                let handle = self.handle();
                host::append_action(
                    handle,
                    &action_name.to_string(),
                    &selector.to_string(),
                    &mut self.sink(),
                );
            }

            fn drop_action(self: Pin<&mut Self>, source: i32, target: i32, method: &QString) {
                let handle = self.handle();
                host::drop_action(
                    handle,
                    i64::from(source),
                    i64::from(target),
                    &method.to_string(),
                    &mut self.sink(),
                );
            }

            fn remove_action(self: Pin<&mut Self>, index: i32) {
                let handle = self.handle();
                host::remove_action(handle, i64::from(index), &mut self.sink());
            }

            fn behavior_changed(self: Pin<&mut Self>) {
                let handle = self.handle();
                host::behavior_changed(handle, &mut self.sink());
            }
        }
    };
}

/// The action behavior an editor reports: by default its parent's (`_action_behavior`),
/// which the backend reads.
trait Behavior {
    fn behavior(&self, handle: Handle) -> String {
        host::base_get(handle, "actionBehavior")
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
}

// ---- Response Curve ------------------------------------------------------------------------

/// Rust state behind `ResponseCurveModel`.
#[derive(Default)]
pub struct ResponseCurveModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for ResponseCurveModelRust {}

action_base!(ResponseCurveModel);
