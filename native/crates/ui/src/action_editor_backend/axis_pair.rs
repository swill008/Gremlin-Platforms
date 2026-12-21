// SPDX-License-Identifier: GPL-3.0-only

//! What Merge Axis and Dual Axis Deadzone's editors share, built once
//! (`gremlin/ui/axis_pair_view.py` `calls(data_cls, axes)`): the two axes as the action
//! keeps them and the QML views of them (`ap_state`, `ap_view_write`, `ap_view_address`,
//! `ap_axis_of`, `ap_axis_write`), switching to another instance (`ap_switch_facts` and the
//! lines of the switch rule: `library.used_elsewhere`, `library.get_action`,
//! `library.adopt`, `binding.append_action`, `binding.remove_action`,
//! `binding.rootActionChanged`), "+" (`ap_new_instance`) and the instance pick list
//! (`ap_pick_list`). Merge Axis adds its operation list and the label and operation table
//! (`merge_axis.rs`); Dual Axis Deadzone's label and limits are table fields.
//!
//! An axis is the action's `axisN-guid` and `axisN-axis` properties. An axis not chosen is
//! stored as empty properties (Python kept `None`s and left the invalid action out of the
//! saved file); it reads back as `[null, null, null]`. An input number that is not a whole
//! number below 2^60 (a UUID of a Logical Device input) crosses to the editor as a number
//! this module hands out (`_token`): the editor only compares them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::action_write::{first_property, py_uuid, raw_value};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::Element;
use gremlin_core::pyfloat::PyInt;

use crate::action_editor_host::{Handle, PyError};

use super::fields::set_property;
use super::rest_world::{
    action_of, from_py_enum_name, py_enum_name, IdFields, Identifiers, SelectionLists,
};
use super::{
    display_name, gremlin_py_error, py_error, CallCx, Record, RustEditorBackend, TagCalls,
};

const TOKEN_BASE: i64 = 1 << 60;

/// The numbers handed out for input ids that are not small whole numbers (Python
/// `_tokens`), shared by every axis pair editor.
#[derive(Default)]
pub struct Tokens(Mutex<Vec<Value>>);

impl Tokens {
    /// `_token`.
    fn token(&self, id: &Value) -> Value {
        if id.is_null() || id.as_i64().is_some_and(|n| (0..TOKEN_BASE).contains(&n)) {
            return id.clone();
        }
        let mut tokens = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let index = tokens.iter().position(|t| t == id).unwrap_or_else(|| {
            tokens.push(id.clone());
            tokens.len() - 1
        });
        json!(TOKEN_BASE + i64::try_from(index).unwrap_or(0))
    }

    /// `_untoken`.
    fn untoken(&self, number: &Value) -> Result<Value, PyError> {
        match number.as_i64() {
            Some(n) if n >= TOKEN_BASE => {
                let tokens = self.0.lock().unwrap_or_else(|e| e.into_inner());
                usize::try_from(n - TOKEN_BASE)
                    .ok()
                    .and_then(|i| tokens.get(i).cloned())
                    .ok_or_else(|| py_error("IndexError", "list index out of range"))
            }
            _ => Ok(number.clone()),
        }
    }
}

/// The calls of one axis pair action type.
pub struct AxisPairCalls {
    tag: &'static str,
    ids: Arc<dyn Identifiers>,
    lists: Arc<dyn SelectionLists>,
    tokens: Arc<Tokens>,
    /// The instance `library.get_action` found, until `library.adopt` and
    /// `binding.append_action` have put it in place (Python `rec.extra["picked"]`).
    picked: Mutex<HashMap<Handle, String>>,
}

/// Registers Merge Axis' and Dual Axis Deadzone's calls (`register_tag`).
pub fn register(
    backend: &RustEditorBackend,
    ids: Arc<dyn Identifiers>,
    lists: Arc<dyn SelectionLists>,
) {
    let tokens = Arc::new(Tokens::default());
    let make = |tag| {
        AxisPairCalls::new(
            tag,
            Arc::clone(&ids),
            Arc::clone(&lists),
            Arc::clone(&tokens),
        )
    };
    backend.register_tag(
        "dual-axis-deadzone",
        Arc::new(DualAxisDeadzoneCalls(make("dual-axis-deadzone"))),
    );
    backend.register_tag(
        "merge-axis",
        Arc::new(super::merge_axis::MergeAxisCalls::new(
            make("merge-axis"),
            Arc::clone(&lists),
        )),
    );
}

/// Dual Axis Deadzone's calls: the shared ones.
struct DualAxisDeadzoneCalls(AxisPairCalls);

impl TagCalls for DualAxisDeadzoneCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        self.0.call(cx, name, args)
    }
}

fn axis_property(n: usize, what: &str) -> String {
    format!("axis{n}-{what}")
}

/// The axis `n` (1 or 2) as the action keeps it: device, type and input number.
fn axis_of(action: &Element, n: usize) -> IdFields {
    let guid = first_property(action, &axis_property(n, "guid"))
        .and_then(|p| raw_value(Some(p), &["uuid"]))
        .flatten()
        .and_then(|t| py_uuid(&t));
    let number = first_property(action, &axis_property(n, "axis")).and_then(|p| {
        let text = raw_value(Some(p), &["int", "uuid"])??;
        if p.attribute("type") == Some("int") {
            Some(json!(PyInt::parse(&text)?.as_i64()?))
        } else {
            Some(json!(py_uuid(&text)?))
        }
    });
    if guid.is_none() && number.is_none() {
        return IdFields {
            guid: None,
            kind: None,
            id: Value::Null,
        };
    }
    IdFields {
        guid,
        kind: Some(InputType::JoystickAxis),
        id: number.unwrap_or(Value::Null),
    }
}

/// The input the editor sits on (`AxisRef(item.device_id, item.input_type, item.input_id)`).
fn here_of(m: &ProfileModel, item: &ItemRef) -> IdFields {
    let (guid, kind, id) = match item {
        ItemRef::Input(key) => (
            Some(key.device_id.clone()),
            Some(key.input_type),
            json!(key.input_id),
        ),
        ItemRef::Draft(draft) => match m.draft(*draft) {
            Some(d) => {
                let input = d.item();
                (
                    py_uuid(&input.device_id),
                    InputType::from_name(&input.input_type).ok(),
                    input
                        .input_id
                        .trim()
                        .parse::<i64>()
                        .map_or(Value::Null, |n| json!(n)),
                )
            }
            None => (None, None, Value::Null),
        },
    };
    IdFields { guid, kind, id }
}

impl AxisPairCalls {
    pub fn new(
        tag: &'static str,
        ids: Arc<dyn Identifiers>,
        lists: Arc<dyn SelectionLists>,
        tokens: Arc<Tokens>,
    ) -> Self {
        Self {
            tag,
            ids,
            lists,
            tokens,
            picked: Mutex::new(HashMap::new()),
        }
    }

    /// `_wire`.
    fn wire(&self, fields: &IdFields) -> Value {
        json!([
            fields.guid,
            fields.kind.map(py_enum_name),
            self.tokens.token(&fields.id),
        ])
    }

    /// `_ref`: the axis a wire stands for.
    fn axis_of_wire(&self, wire: &Value) -> Result<IdFields, PyError> {
        let guid = wire
            .get(0)
            .and_then(Value::as_str)
            .map(|g| py_uuid(g).unwrap_or_else(|| g.to_owned()));
        let kind = match wire.get(1).and_then(Value::as_str) {
            None => None,
            Some(name) => Some(
                from_py_enum_name(name)
                    .ok_or_else(|| py_error("KeyError", gremlin_core::py_repr::str_repr(name)))?,
            ),
        };
        let id = self.tokens.untoken(wire.get(2).unwrap_or(&Value::Null))?;
        Ok(IdFields { guid, kind, id })
    }

    fn idx(args: &[Value]) -> Result<i64, PyError> {
        args.first()
            .and_then(Value::as_i64)
            .ok_or_else(|| py_error("TypeError", "argument 0 must be int"))
    }

    /// The editor's views as they are now (made when first asked).
    fn view_wire(&self, handle: Handle, idx: i64) -> Value {
        let address = self.ids.view(handle, idx);
        self.ids
            .fields(address)
            .map_or_else(|| json!([null, null, null]), |f| self.wire(&f))
    }

    fn write_axis(action: &mut Element, n: usize, axis: &IdFields) {
        set_property(
            action,
            &axis_property(n, "guid"),
            "uuid",
            axis.guid.as_deref().unwrap_or_default(),
        );
        match &axis.id {
            Value::Number(num) => {
                set_property(action, &axis_property(n, "axis"), "int", &num.to_string());
            }
            Value::String(text) => set_property(action, &axis_property(n, "axis"), "uuid", text),
            _ => set_property(action, &axis_property(n, "axis"), "int", ""),
        }
    }

    /// `ap_new_instance`: always a new one, numbered after the action's name.
    fn new_instance(&self, cx: &CallCx<'_>) -> Result<Value, PyError> {
        let env = cx.world().create_env(InputType::JoystickAxis);
        let at = cx.record.at.clone();
        let tag = self.tag;
        cx.with_action(|m, _| {
            let kind = at
                .binding(m)
                .and_then(|b| InputType::from_name(&b.behavior).ok())
                .ok_or_else(|| py_error("AttributeError", "the binding has no behavior"))?;
            let Some(made) = m.create_action(tag, kind, None, false, &env) else {
                return Ok(Value::Null);
            };
            let name = display_name(tag);
            let taken: Vec<String> = m
                .library()
                .iter()
                .filter(|a| a.attribute("type") == Some(tag))
                .map(|a| gremlin_core::action_write::read_string(a, "label").unwrap_or_default())
                .collect();
            let label = (1..)
                .map(|n| format!("{name} {n}"))
                .find(|l| !taken.contains(l))
                .unwrap_or_default();
            m.edit_action(&made, |a| set_property(a, "label", "string", &label));
            Ok(json!(made))
        })
    }

    /// `ap_pick_list`: the instances the editor offers, by label.
    fn pick_list(&self, cx: &CallCx<'_>) -> Result<Value, PyError> {
        let tag = self.tag;
        let (labels, values) = cx.with_action(|m, id| {
            let ids = m.pick_list(
                |a| a.attribute("type") == Some(tag),
                Some(id),
                Some(&cx.record.at.item),
            );
            let mut found: Vec<(String, String)> = ids
                .into_iter()
                .map(|i| {
                    let label = m
                        .action(&i)
                        .and_then(|a| gremlin_core::action_write::read_string(a, "label"))
                        .unwrap_or_default();
                    (label, i)
                })
                .collect();
            found.sort_by(|a, b| a.0.cmp(&b.0));
            Ok(found.into_iter().unzip::<String, String, Vec<_>, Vec<_>>())
        })?;
        Ok(json!(self.lists.reuse_or_replace(
            cx.record.handle,
            "pick",
            &labels,
            &values,
            &[]
        )))
    }

    fn switch_facts(&self, cx: &CallCx<'_>, text: &str) -> Result<Value, PyError> {
        let wanted = py_uuid(text)
            .ok_or_else(|| py_error("ValueError", "badly formed hexadecimal UUID string"))?;
        let r = &cx.record;
        cx.with_action(|m, id| {
            if py_uuid(id).as_deref() == Some(wanted.as_str()) {
                return Ok(json!({"same": true}));
            }
            let used = m.used_elsewhere(id, Some(&r.at.item));
            Ok(json!({
                "same": false,
                "used": used,
                "here": self.wire(&here_of(m, &r.at.item)),
                "seq": r.node,
            }))
        })
    }

    /// One call of the axis pair editors; None for a name this does not have.
    pub fn call(
        &self,
        cx: &CallCx<'_>,
        name: &str,
        args: &[Value],
    ) -> Option<Result<Value, PyError>> {
        let handle = cx.record.handle;
        Some(match name {
            "init" => {
                self.ids.view(handle, 1);
                self.ids.view(handle, 2);
                Ok(Value::Null)
            }
            "ap_state" => cx
                .with_action(|m, id| {
                    let a = action_of(m, id)?;
                    Ok([axis_of(a, 1), axis_of(a, 2)])
                })
                .map(|axes| {
                    json!({
                        "axes": [self.wire(&axes[0]), self.wire(&axes[1])],
                        "views": [self.view_wire(handle, 1), self.view_wire(handle, 2)],
                    })
                }),
            "ap_view_write" => (|| {
                let idx = Self::idx(args)?;
                let fields = self.axis_of_wire(args.get(1).unwrap_or(&Value::Null))?;
                self.ids.set_fields(self.ids.view(handle, idx), fields);
                Ok(Value::Null)
            })(),
            "ap_view_address" => Self::idx(args).map(|i| json!(self.ids.view(handle, i))),
            "ap_axis_of" => {
                let address = args.first().and_then(Value::as_u64).unwrap_or(0);
                Ok(self
                    .ids
                    .fields(address)
                    .map_or_else(|| json!([null, null, null]), |f| self.wire(&f)))
            }
            "ap_axis_write" => (|| {
                let idx = usize::try_from(Self::idx(args)?)
                    .ok()
                    .filter(|i| (1..=2).contains(i))
                    .ok_or_else(|| py_error("IndexError", "tuple index out of range"))?;
                let axis = self.axis_of_wire(args.get(1).unwrap_or(&Value::Null))?;
                cx.with_action(|m, id| {
                    m.edit_action(id, |a| Self::write_axis(a, idx, &axis));
                    Ok(Value::Null)
                })
            })(),
            "ap_switch_facts" => {
                self.switch_facts(cx, args.first().and_then(Value::as_str).unwrap_or_default())
            }
            "ap_new_instance" => self.new_instance(cx),
            "ap_pick_list" => self.pick_list(cx),
            // Lines of the switch rule (see axis_pair.rs of the editors).
            "library.used_elsewhere" => Ok(Value::Null),
            "library.get_action" => (|| {
                let text = args.first().and_then(Value::as_str).unwrap_or_default();
                let key = py_uuid(text).ok_or_else(|| {
                    py_error("ValueError", "badly formed hexadecimal UUID string")
                })?;
                let found = cx.with_action(|m, _| Ok(m.action(&key).is_some()))?;
                if !found {
                    return Err(gremlin_py_error(
                        "GremlinError",
                        &format!("Invalid key for library action: {key}"),
                    ));
                }
                self.picked
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(handle, key);
                Ok(Value::Null)
            })(),
            "library.adopt" => (|| {
                let picked = self
                    .picked
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(&handle)
                    .cloned()
                    .ok_or_else(|| py_error("KeyError", "'picked'"))?;
                let draft = match &cx.record.at.item {
                    ItemRef::Draft(d) => Some(*d),
                    ItemRef::Input(_) => None,
                };
                let adopted = cx.with_action(|m, _| Ok(m.adopt(draft, &picked)))?;
                self.picked
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(handle, adopted);
                Ok(Value::Null)
            })(),
            "binding.append_action" => (|| {
                let picked = self
                    .picked
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&handle)
                    .ok_or_else(|| py_error("KeyError", "'picked'"))?;
                let tree = cx.backend.tree(&cx.record.at);
                cx.with_action(|m, _| {
                    tree.tree()
                        .append_action(m, &picked, cx.record.node, None)
                        .map_err(|e| super::gremlin_err(&e))
                })?;
                Ok(Value::Null)
            })(),
            "binding.remove_action" => {
                let mut record: Record = cx.record.clone();
                let index = json!(cx.record.node.to_string());
                cx.backend
                    .base_call(&mut record, "binding.remove_action", &[index])
            }
            "binding.rootActionChanged" => {
                cx.backend.redraw(&cx.record.at);
                // `Signal.emit()` answers True.
                Ok(json!(true))
            }
            _ => return None,
        })
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer.
#[cfg(test)]
pub(crate) fn golden(
    _backend: &super::RustEditorBackend,
    _handle: crate::action_editor_host::Handle,
    _name: &str,
    _args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::action_editor_host::PyError>> {
    None
}
