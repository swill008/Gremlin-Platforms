// SPDX-License-Identifier: GPL-3.0-only

//! The Qt-side helpers every action editor model shares: making an editor, calling and
//! emitting by address, JSON/QVariant conversion, the `action_base!` macro and `Behavior`.

use std::cell::RefCell;
use std::collections::HashMap;

use cxx_qt_lib::{QList, QString, QVariant};
use serde_json::{json, Map, Value};

use super::{qobject, VariantMap};
use crate::action_editor_backend::base_calls::BaseProp;
use crate::action_editor_host::{self as host, Handle, Sink};

/// Makes the editor model for an action tag (`gremlin_ui_new_action_editor`): the new
/// model's address, or 0 for a tag with no editor.
pub fn new_editor(tag: &str, handle: u64, parent: usize) -> usize {
    // An action of a type this program doesn't have is one model, whatever its tag
    // (Python `model_for` looks `UnknownActionData.tag` up).
    let tag = if crate::action_editor_backend::is_unknown(tag) {
        "unknown"
    } else {
        tag
    };
    let address = qobject::new_action_editor(&QString::from(tag), handle, parent);
    if address != 0 {
        EDITOR_MODELS.with(|map| map.borrow_mut().insert(handle, address));
    }
    address
}

thread_local! {
    /// The editors' models by handle (`rec.qobject`): the worlds' Qt objects are children
    /// of them, and the Macro recorder's queued events reach them. A Macro model's drop
    /// takes its entry out (an event may still be queued to it).
    static EDITOR_MODELS: RefCell<HashMap<Handle, usize>> = RefCell::new(HashMap::new());
}

/// The editor model of this handle (main thread). A Macro model's entry goes with the
/// model; the others stay until the editor's record is closed (their handle is not used
/// again).
pub fn editor_model_address(handle: Handle) -> Option<usize> {
    EDITOR_MODELS
        .try_with(|map| map.borrow().get(&handle).copied())
        .ok()
        .flatten()
}

/// The model of a Macro editor is gone.
pub(crate) fn macro_model_gone(handle: Handle) {
    let _ = EDITOR_MODELS.try_with(|map| map.borrow_mut().remove(&handle));
}

/// The slot or invokable `name` of the QObject at `address` called with JSON `args`
/// (`QMetaObject` call by the parameter types); false when it has no such method.
pub fn invoke_json(address: usize, name: &str, args: &[Value]) -> bool {
    invoke(address, name, &list_of(args)).is_some()
}

/// The int property `name` of the QObject at `address` (None: it has none).
pub fn int_property(address: usize, name: &str) -> Option<i32> {
    let value = qobject::editor_int_property(address, &QString::from(name));
    (value >= 0).then_some(value)
}

/// Deletes the QObject at `address` once control is back in the event loop.
pub fn delete_later(address: usize) {
    qobject::editor_delete_later(address);
}

/// Emits the signal `name` of the QObject at `address` from the event loop's next turn (what
/// Python's `QMetaObject.invokeMethod(model, "cantSendTextChanged")` and a signal-to-signal
/// connection did; `invoke` skips signals).
pub fn emit_signal(address: usize, name: &str) {
    qobject::editor_later(address, 0, &QString::from(name));
}

/// Calls a slot of the editor object at `address` by name (`gremlin_ui_editor_invoke`).
/// None: the object has no such method.
pub fn invoke(address: usize, name: &str, args: &QList<QVariant>) -> Option<QVariant> {
    let mut found = false;
    let result = qobject::editor_invoke(address, &QString::from(name), args, &mut found);
    found.then_some(result)
}

/// A JSON value as Python's value reached QML (an int fits 32 bits where it can).
pub(super) fn variant_of(value: &Value) -> QVariant {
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

pub(super) fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

pub(super) fn map_of(map: &Map<String, Value>) -> VariantMap {
    let mut out = VariantMap::default();
    for (key, item) in map {
        out.insert(QString::from(key.as_str()), variant_of(item));
    }
    out
}

/// What QML handed in, as JSON (Python got the same values from PySide6).
pub(super) fn json_of(variant: &QVariant) -> Value {
    match variant.type_name() {
        "" | "std::nullptr_t" => Value::Null,
        "bool" => json!(variant.value::<bool>().unwrap_or(false)),
        "int" | "short" | "qlonglong" | "uint" | "ushort" | "long" | "char" | "schar" | "uchar" => {
            json!(variant.value::<i64>().unwrap_or(0))
        }
        "qulonglong" | "ulong" => json!(variant.value::<u64>().unwrap_or(0)),
        "double" | "float" => {
            let f = variant.value::<f64>().unwrap_or(0.0);
            serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number)
        }
        "QVariantList" => json_list(&variant.value::<QList<QVariant>>().unwrap_or_default()),
        "QVariantMap" => Value::Object(
            variant
                .value::<VariantMap>()
                .unwrap_or_default()
                .iter()
                .map(|(k, v)| (k.to_string(), json_of(v)))
                .collect(),
        ),
        _ => variant
            .value::<QString>()
            .map_or(Value::Null, |t| json!(t.to_string())),
    }
}

pub(super) fn json_list(list: &QList<QVariant>) -> Value {
    Value::Array(list.iter().map(json_of).collect())
}

pub(super) fn text_of(value: &Value) -> QString {
    QString::from(value.as_str().unwrap_or_default())
}

/// Emits a signal of the object at `address` (signals go out by name, so a property read
/// can send them as Python's did; the binding model's `rootActionChanged`).
pub fn emit(address: usize, name: &str) {
    qobject::editor_emit(address, &QString::from(name));
}

/// Replays effects on a model whose signals all live on the model itself.
pub(super) struct QtSink {
    pub(super) address: usize,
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
                let v = host::base_get(self.handle(), BaseProp::InputType);
                i32::try_from(v.as_i64().unwrap_or(0)).unwrap_or(0)
            }

            fn name_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), BaseProp::Name))
            }

            fn qml_path_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), BaseProp::QmlPath))
            }

            fn icon_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), BaseProp::Icon))
            }

            fn user_feedback_get(&self) -> QList<QVariant> {
                match host::base_get(self.handle(), BaseProp::UserFeedback) {
                    Value::Array(items) => list_of(&items),
                    _ => QList::default(),
                }
            }

            fn shared_with_get(&self) -> QString {
                QString::from(host::shared_with(self.handle()).as_str())
            }

            fn is_valid_get(&self) -> bool {
                host::base_get(self.handle(), BaseProp::IsValid)
                    .as_bool()
                    .unwrap_or(false)
            }

            fn id_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), BaseProp::Id))
            }

            fn sequence_index_get(&self) -> i32 {
                let v = host::base_get(self.handle(), BaseProp::SequenceIndex);
                i32::try_from(v.as_i64().unwrap_or(0)).unwrap_or(0)
            }

            fn root_action_id_get(&self) -> QString {
                text_of(&host::base_get(self.handle(), BaseProp::RootActionId))
            }

            fn last_in_container_get(&self) -> bool {
                host::base_get(self.handle(), BaseProp::LastInContainer)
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
                let found = host::get_actions(self.handle(), &selector.to_string());
                let mut list = QList::<QVariant>::default();
                for address in found {
                    list.append(
                        $crate::action_editor_models::qobject::editor_object_variant(
                            usize::try_from(address).unwrap_or(0),
                        ),
                    );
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
pub(super) trait Behavior {
    fn behavior(&self, handle: Handle) -> String {
        host::base_get(handle, BaseProp::ActionBehavior)
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
}
