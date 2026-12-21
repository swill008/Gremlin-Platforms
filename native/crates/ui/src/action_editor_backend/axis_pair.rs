// SPDX-License-Identifier: GPL-3.0-only

//! What Merge Axis and Dual Axis Deadzone's editors share, built once
//! (`gremlin/ui/axis_pair_view.py` `calls(data_cls, axes)`), typed: the two axes as the
//! action keeps them and the QML views of them ([`AxisPairCalls::state`], `view_write`,
//! `view_address`, `axis_of`, `axis_write`), switching to another instance (`switch_facts`;
//! the lines of the switch rule, `library.used_elsewhere`, `library.get_action`,
//! `library.adopt`, `binding.append_action`, `binding.remove_action`,
//! `binding.rootActionChanged`, are still answered by name), "+" (`new_instance`) and the
//! instance pick list (`pick_list`). The models reach the calls of their editor's action
//! type through [`AxisPairFamily::of`]. Merge Axis adds its operation list and the label
//! and operation table (`merge_axis.rs`); Dual Axis Deadzone's label and limits are table
//! fields.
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
use crate::action_editors::axis_pair::AxisId;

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
    fn token(&self, id: &Value) -> Option<i64> {
        if id.is_null() {
            return None;
        }
        if let Some(n) = id.as_i64().filter(|n| (0..TOKEN_BASE).contains(n)) {
            return Some(n);
        }
        let mut tokens = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let index = tokens.iter().position(|t| t == id).unwrap_or_else(|| {
            tokens.push(id.clone());
            tokens.len() - 1
        });
        Some(TOKEN_BASE + i64::try_from(index).unwrap_or(0))
    }

    /// `_untoken`.
    fn untoken(&self, number: Option<i64>) -> Result<Value, PyError> {
        match number {
            Some(n) if n >= TOKEN_BASE => {
                let tokens = self.0.lock().unwrap_or_else(|e| e.into_inner());
                usize::try_from(n - TOKEN_BASE)
                    .ok()
                    .and_then(|i| tokens.get(i).cloned())
                    .ok_or_else(|| py_error("IndexError", "list index out of range"))
            }
            Some(n) => Ok(json!(n)),
            None => Ok(Value::Null),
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

/// The axes and the views of one axis pair editor (`ap_state`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AxisPairState {
    pub axes: [AxisId; 2],
    pub views: [AxisId; 2],
}

/// What switching to an instance needs to know (`ap_switch_facts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitchFacts {
    /// The instance is the editor's own action.
    Same,
    /// Another instance: whether this action is used elsewhere, the input the editor sits
    /// on and its node (sequence index).
    Other {
        used: bool,
        here: AxisId,
        seq: usize,
    },
}

/// The axis pair action types' calls, held by the backend.
pub struct AxisPairFamily {
    dual: Arc<DualAxisDeadzoneCalls>,
    merge: Arc<super::merge_axis::MergeAxisCalls>,
}

impl AxisPairFamily {
    /// The calls of the editor's action type.
    pub fn of(&self, cx: &CallCx<'_>) -> Result<&AxisPairCalls, PyError> {
        match cx.record.tag.as_str() {
            "dual-axis-deadzone" => Ok(&self.dual.0),
            "merge-axis" => Ok(self.merge.pair()),
            other => Err(py_error(
                "RuntimeError",
                format!("{other} is not an axis pair action"),
            )),
        }
    }

    /// Merge Axis' operation list (`ap_operation_list`): its address.
    pub fn operation_list(&self, cx: &CallCx<'_>) -> u64 {
        self.merge.operation_list(cx)
    }
}

impl RustEditorBackend {
    /// Merge Axis' and Dual Axis Deadzone's calls ([`register`]).
    pub fn axis_pair(&self) -> Result<Arc<AxisPairFamily>, PyError> {
        self.family()
    }
}

/// Registers Merge Axis' and Dual Axis Deadzone's calls with the backend; the lines of the
/// switch rule and Merge Axis' table calls are still answered by tag (`register_tag`).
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
    let dual = Arc::new(DualAxisDeadzoneCalls(make("dual-axis-deadzone")));
    let merge = Arc::new(super::merge_axis::MergeAxisCalls::new(
        make("merge-axis"),
        Arc::clone(&lists),
    ));
    backend.register_tag("dual-axis-deadzone", Arc::clone(&dual) as Arc<dyn TagCalls>);
    backend.register_tag("merge-axis", Arc::clone(&merge) as Arc<dyn TagCalls>);
    backend.set_family(Arc::new(AxisPairFamily { dual, merge }));
}

/// Dual Axis Deadzone's calls: the shared ones.
struct DualAxisDeadzoneCalls(AxisPairCalls);

impl TagCalls for DualAxisDeadzoneCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        self.0.rule_line(cx, name, args)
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

    /// `_wire`: the axis as the editor holds it.
    fn wire(&self, fields: &IdFields) -> AxisId {
        AxisId {
            device_guid: fields.guid.clone(),
            input_type: fields.kind.map(|k| py_enum_name(k).to_owned()),
            input_id: self.tokens.token(&fields.id),
        }
    }

    /// `_ref`: the axis a wire stands for.
    fn axis_of_wire(&self, wire: &AxisId) -> Result<IdFields, PyError> {
        let guid = wire
            .device_guid
            .as_deref()
            .map(|g| py_uuid(g).unwrap_or_else(|| g.to_owned()));
        let kind = match wire.input_type.as_deref() {
            None => None,
            Some(name) => Some(
                from_py_enum_name(name)
                    .ok_or_else(|| py_error("KeyError", gremlin_core::py_repr::str_repr(name)))?,
            ),
        };
        let id = self.tokens.untoken(wire.input_id)?;
        Ok(IdFields { guid, kind, id })
    }

    /// The editor's views as they are now (made when first asked).
    fn view_wire(&self, handle: Handle, idx: i64) -> AxisId {
        let address = self.ids.view(handle, idx);
        self.ids
            .fields(address)
            .map_or_else(AxisId::default, |f| self.wire(&f))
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

    /// `ap_state`: the action's two axes and the editor's two views.
    pub fn state(&self, cx: &CallCx<'_>) -> Result<AxisPairState, PyError> {
        let handle = cx.record.handle;
        let axes = cx.with_action(|m, id| {
            let a = action_of(m, id)?;
            Ok([axis_of(a, 1), axis_of(a, 2)])
        })?;
        Ok(AxisPairState {
            axes: [self.wire(&axes[0]), self.wire(&axes[1])],
            views: [self.view_wire(handle, 1), self.view_wire(handle, 2)],
        })
    }

    /// `ap_view_write`: the view `idx` shows `axis`.
    pub fn view_write(&self, cx: &CallCx<'_>, idx: i64, axis: &AxisId) -> Result<(), PyError> {
        let fields = self.axis_of_wire(axis)?;
        let handle = cx.record.handle;
        self.ids.set_fields(self.ids.view(handle, idx), fields);
        Ok(())
    }

    /// `ap_view_address`: the address of the view `idx` (made when first asked).
    pub fn view_address(&self, cx: &CallCx<'_>, idx: i64) -> u64 {
        self.ids.view(cx.record.handle, idx)
    }

    /// `ap_axis_of`: the axis the identifier at `address` holds (none when there is no
    /// such object).
    pub fn axis_of(&self, address: u64) -> AxisId {
        self.ids
            .fields(address)
            .map_or_else(AxisId::default, |f| self.wire(&f))
    }

    /// `ap_axis_write`: the action's axis `idx` (1 or 2) is `axis`.
    pub fn axis_write(&self, cx: &CallCx<'_>, idx: i64, axis: &AxisId) -> Result<(), PyError> {
        let idx = usize::try_from(idx)
            .ok()
            .filter(|i| (1..=2).contains(i))
            .ok_or_else(|| py_error("IndexError", "tuple index out of range"))?;
        let axis = self.axis_of_wire(axis)?;
        cx.with_action(|m, id| {
            m.edit_action(id, |a| Self::write_axis(a, idx, &axis));
            Ok(())
        })
    }

    /// `ap_new_instance`: always a new one, numbered after the action's name; its id (None
    /// when none could be made).
    pub fn new_instance(&self, cx: &CallCx<'_>) -> Result<Option<String>, PyError> {
        let env = cx.world().create_env(InputType::JoystickAxis);
        let at = cx.record.at.clone();
        let tag = self.tag;
        cx.with_action(|m, _| {
            let kind = at
                .binding(m)
                .and_then(|b| InputType::from_name(&b.behavior).ok())
                .ok_or_else(|| py_error("AttributeError", "the binding has no behavior"))?;
            let Some(made) = m.create_action(tag, kind, None, false, &env) else {
                return Ok(None);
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
            Ok(Some(made))
        })
    }

    /// `ap_pick_list`: the instances the editor offers, by label; the list's address.
    pub fn pick_list(&self, cx: &CallCx<'_>) -> Result<u64, PyError> {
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
        Ok(self
            .lists
            .reuse_or_replace(cx.record.handle, "pick", &labels, &values, &[]))
    }

    /// `ap_switch_facts`: what switching to the instance `text` needs to know.
    pub fn switch_facts(&self, cx: &CallCx<'_>, text: &str) -> Result<SwitchFacts, PyError> {
        let wanted = py_uuid(text)
            .ok_or_else(|| py_error("ValueError", "badly formed hexadecimal UUID string"))?;
        let r = &cx.record;
        cx.with_action(|m, id| {
            if py_uuid(id).as_deref() == Some(wanted.as_str()) {
                return Ok(SwitchFacts::Same);
            }
            Ok(SwitchFacts::Other {
                used: m.used_elsewhere(id, Some(&r.at.item)),
                here: self.wire(&here_of(m, &r.at.item)),
                seq: r.node,
            })
        })
    }

    /// One line of the switch rule (the rule's `Effect::Backend`, run by name); None for a
    /// name that is not one.
    pub fn rule_line(
        &self,
        cx: &CallCx<'_>,
        name: &str,
        args: &[Value],
    ) -> Option<Result<Value, PyError>> {
        let handle = cx.record.handle;
        Some(match name {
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
    backend: &super::RustEditorBackend,
    handle: crate::action_editor_host::Handle,
    name: &str,
    args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::action_editor_host::PyError>> {
    // An axis as it was recorded: `[device guid or null, input type name or null, number or
    // null]`.
    let axis = |v: &Value| AxisId {
        device_guid: v.get(0).and_then(Value::as_str).map(str::to_owned),
        input_type: v.get(1).and_then(Value::as_str).map(str::to_owned),
        input_id: v.get(2).and_then(Value::as_i64),
    };
    let wire = |a: &AxisId| json!([a.device_guid, a.input_type, a.input_id]);
    let idx = || {
        args.first()
            .and_then(Value::as_i64)
            .ok_or_else(|| py_error("TypeError", "argument 0 must be int"))
    };
    let second = || axis(args.get(1).unwrap_or(&Value::Null));
    let answer = |f: &dyn Fn(&CallCx<'_>, &AxisPairCalls) -> Result<Value, PyError>| {
        backend
            .on_editor(handle, |cx| {
                let family = cx.backend.axis_pair()?;
                let pair = family.of(cx)?;
                f(cx, pair)
            })
            .map(|answer| answer.unwrap_or(Value::Null))
    };
    Some(match name {
        "ap_state" => answer(&|cx, pair| {
            let state = pair.state(cx)?;
            Ok(json!({
                "axes": [wire(&state.axes[0]), wire(&state.axes[1])],
                "views": [wire(&state.views[0]), wire(&state.views[1])],
            }))
        }),
        "ap_view_write" => answer(&|cx, pair| {
            pair.view_write(cx, idx()?, &second())?;
            Ok(Value::Null)
        }),
        "ap_view_address" => answer(&|cx, pair| Ok(json!(pair.view_address(cx, idx()?)))),
        "ap_axis_of" => answer(&|_, pair| {
            let address = args.first().and_then(Value::as_u64).unwrap_or(0);
            Ok(wire(&pair.axis_of(address)))
        }),
        "ap_axis_write" => answer(&|cx, pair| {
            pair.axis_write(cx, idx()?, &second())?;
            Ok(Value::Null)
        }),
        "ap_switch_facts" => answer(&|cx, pair| {
            let text = args.first().and_then(Value::as_str).unwrap_or_default();
            Ok(match pair.switch_facts(cx, text)? {
                SwitchFacts::Same => json!({"same": true}),
                SwitchFacts::Other { used, here, seq } => json!({
                    "same": false,
                    "used": used,
                    "here": wire(&here),
                    "seq": seq,
                }),
            })
        }),
        "ap_new_instance" => answer(&|cx, pair| Ok(json!(pair.new_instance(cx)?))),
        "ap_pick_list" => answer(&|cx, pair| Ok(json!(pair.pick_list(cx)?))),
        _ => return None,
    })
}
