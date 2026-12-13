// SPDX-License-Identifier: GPL-3.0-only

//! Reference's own backend calls (`action_plugins/reference/model.py`): the library's
//! actions, inputs and pick list for the editor's list (`ref_state`, `ref_pick`), the list
//! handed to QML (`ref_listing`, held per editor by [`SelectionLists`]), whether an id is an
//! action of the library (`ref_exists`), the copy a Duplicate makes (`ref_prepare_duplicate`)
//! and the lines of the two flows that replace the placeholder (`library.get_action`,
//! `library.adopt`, `library.duplicate`, `binding.append_action`, `binding.remove_action`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::action_tree::get_actions;
use gremlin_core::action_write::{py_uuid, read_string};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::Input;

use crate::action_editor_host::{Handle, PyError};

use super::rest_world::{action_of, SelectionLists};
use super::{gremlin_py_error, icon, py_error, CallCx, Record, RustEditorBackend, TagCalls};

/// What the flows keep between their lines (Python `rec.extra["found"]` and `["ref"]`).
#[derive(Default)]
struct Flow {
    /// `library.get_action`'s answer: the action, or None for a missing one.
    found: Option<Option<String>>,
    /// The action `library.adopt` or `ref_prepare_duplicate` made ready for the append.
    made: Option<Option<String>>,
}

/// Reference's calls.
pub struct ReferenceCalls {
    lists: Arc<dyn SelectionLists>,
    flows: Mutex<HashMap<Handle, Flow>>,
    /// The behavior of each copy a Duplicate made (Python's copy kept the original's
    /// `behavior_type`; the profile model knows only the actions under a binding).
    copies: Mutex<HashMap<String, InputType>>,
}

/// Registers Reference's calls (`register_tag`).
pub fn register(backend: &RustEditorBackend, lists: Arc<dyn SelectionLists>) {
    backend.register_tag(
        "reference",
        Arc::new(ReferenceCalls {
            lists,
            flows: Mutex::new(HashMap::new()),
            copies: Mutex::new(HashMap::new()),
        }),
    );
}

/// `uuid.UUID(text)`.
fn key_of(text: &str) -> Result<String, PyError> {
    py_uuid(text).ok_or_else(|| py_error("ValueError", "badly formed hexadecimal UUID string"))
}

/// `_act`: an action as the rules read it.
fn act(
    m: &ProfileModel,
    id: &str,
    copies: &HashMap<String, InputType>,
    editor: InputType,
) -> Result<Value, PyError> {
    let a = action_of(m, id)?;
    let tag = a.attribute("type").unwrap_or_default();
    // An action under no binding yet was made for this editor's input.
    let behavior = m
        .behavior_of(id)
        .or_else(|| copies.get(id).copied())
        .unwrap_or(editor);
    Ok(json!({
        "id": id,
        "tag": tag,
        "behavior": behavior.name(),
        "label": read_string(a, "action-label").unwrap_or_default(),
        "icon": icon(tag),
        "children": get_actions(m, id).into_iter().map(|(c, _)| c).collect::<Vec<_>>(),
    }))
}

impl ReferenceCalls {
    /// `_input`: an input as the rules read it.
    fn input(cx: &CallCx<'_>, input: &Input, is_item: bool) -> Value {
        let uid = gremlin_core::action_write::py_uuid(&input.device_id)
            .unwrap_or_else(|| input.device_id.clone());
        let kind = InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid);
        let id = input.input_id.trim().parse::<i64>().unwrap_or(0);
        json!({
            "mode": input.mode,
            "device": cx.world().device_name(&uid),
            "name": cx.world().input_label(kind, id, &uid),
            "uid": uid,
            "roots": input.bindings.iter().map(|b| b.root_action.clone()).collect::<Vec<_>>(),
            "is_item": is_item,
        })
    }

    fn state(&self, cx: &CallCx<'_>) -> Result<Value, PyError> {
        let behavior = cx.behavior()?;
        let editor = InputType::from_name(&behavior).unwrap_or(InputType::JoystickButton);
        let copies = self
            .copies
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let selected = self.lists.selection(cx.record.handle, "actions");
        let item = cx.record.at.item.clone();
        cx.with_action(|m, own| {
            let acts = m
                .library()
                .iter()
                .filter_map(|a| a.attribute("id").map(str::to_owned))
                .map(|id| act(m, &id, &copies, editor))
                .collect::<Result<Vec<_>, _>>()?;
            let item_input = match &item {
                ItemRef::Input(key) => m.input(key),
                ItemRef::Draft(d) => m.draft(*d).map(|d| d.item()),
            };
            let item_key = match &item {
                ItemRef::Input(key) => Some(key.clone()),
                ItemRef::Draft(_) => None,
            };
            let inputs: Vec<Value> = m
                .inputs()
                .map(|i| {
                    let same = item_key
                        .as_ref()
                        .is_some_and(|k| *k == gremlin_core::profile_model::InputKey::of(i));
                    Self::input(cx, i, same)
                })
                .collect();
            Ok(json!({
                "own": own,
                "behavior": behavior,
                "acts": acts,
                "inputs": inputs,
                "item": item_input.map(|i| Self::input(cx, i, true)),
                "selected": selected,
            }))
        })
    }

    fn flow<T>(&self, handle: Handle, f: impl FnOnce(&mut Flow) -> T) -> T {
        let mut flows = self.flows.lock().unwrap_or_else(|e| e.into_inner());
        f(flows.entry(handle).or_default())
    }
}

impl TagCalls for ReferenceCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        let handle = cx.record.handle;
        let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or_default();
        Some(match name {
            "ref_state" => self.state(cx),
            "ref_pick" => {
                let wanted: Vec<String> = args
                    .first()
                    .and_then(Value::as_array)
                    .map(|l| {
                        l.iter()
                            .filter_map(|v| v.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                let editor = cx
                    .behavior()
                    .ok()
                    .and_then(|b| InputType::from_name(&b).ok())
                    .unwrap_or(InputType::JoystickButton);
                let copies = self
                    .copies
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                cx.with_action(|m, own| {
                    let picked = m.pick_list(
                        |a| {
                            a.attribute("id")
                                .is_some_and(|i| wanted.iter().any(|w| w == i))
                        },
                        Some(own),
                        Some(&cx.record.at.item),
                    );
                    picked
                        .iter()
                        .map(|id| act(m, id, &copies, editor))
                        .collect::<Result<Vec<_>, _>>()
                        .map(Value::Array)
                })
            }
            "ref_listing" => {
                let strings = |i: usize| -> Vec<String> {
                    args.get(i)
                        .and_then(Value::as_array)
                        .map(|l| {
                            l.iter()
                                .map(|v| v.as_str().unwrap_or_default().to_owned())
                                .collect()
                        })
                        .unwrap_or_default()
                };
                let reused = args.get(3).and_then(Value::as_bool).unwrap_or(false);
                let selected = args.get(4).and_then(Value::as_i64).unwrap_or(0);
                Ok(json!(match self.lists.held(handle, "actions") {
                    Some(held) if reused => held,
                    _ => self.lists.replace(
                        handle,
                        "actions",
                        &strings(0),
                        &strings(1),
                        &strings(2),
                        selected
                    ),
                }))
            }
            "ref_exists" => Ok(json!(match py_uuid(text(0)) {
                None => false,
                Some(key) => cx
                    .with_action(|m, _| Ok(m.action(&key).is_some()))
                    .unwrap_or(false),
            })),
            "ref_prepare_duplicate" => (|| {
                let key = key_of(text(0))?;
                let copy = cx.with_action(|m, _| {
                    if m.action(&key).is_none() {
                        return Err(gremlin_py_error(
                            "GremlinError",
                            &format!("Invalid key for library action: {key}"),
                        ));
                    }
                    let behavior = m.behavior_of(&key);
                    let copy = m.duplicate(&key);
                    if let (Some(copy), Some(behavior)) = (&copy, behavior) {
                        self.copies
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(copy.clone(), behavior);
                    }
                    Ok(copy)
                })?;
                self.flow(handle, |f| f.made = Some(copy.clone()));
                Ok(json!(copy))
            })(),
            // A missing action is the rules' own logged error: nothing is raised here.
            "library.get_action" => (|| {
                let key = key_of(text(0))?;
                let found = cx.with_action(|m, _| Ok(m.action(&key).map(|_| key.clone())))?;
                self.flow(handle, |f| f.found = Some(found));
                Ok(Value::Null)
            })(),
            "library.adopt" => (|| {
                let found = self
                    .flow(handle, |f| f.found.take())
                    .ok_or_else(|| py_error("KeyError", "'found'"))?;
                let draft = match &cx.record.at.item {
                    ItemRef::Draft(d) => Some(*d),
                    ItemRef::Input(_) => None,
                };
                let made = match found {
                    Some(id) => Some(cx.with_action(|m, _| Ok(m.adopt(draft, &id)))?),
                    None => None,
                };
                self.flow(handle, |f| f.made = Some(made));
                Ok(Value::Null)
            })(),
            "library.duplicate" => Ok(Value::Null),
            "binding.append_action" => (|| {
                let made = self
                    .flow(handle, |f| f.made.take())
                    .ok_or_else(|| py_error("KeyError", "'ref'"))?;
                let Some(made) = made else {
                    return Err(py_error(
                        "AttributeError",
                        "'NoneType' object has no attribute 'insert_action'",
                    ));
                };
                let tree = cx.backend.tree(&cx.record.at);
                cx.with_action(|m, _| {
                    tree.tree()
                        .append_action(m, &made, cx.record.node, None)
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
            _ => return None,
        })
    }
}
