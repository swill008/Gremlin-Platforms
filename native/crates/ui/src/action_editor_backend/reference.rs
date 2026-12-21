// SPDX-License-Identifier: GPL-3.0-only

//! Reference's own backend calls (`action_plugins/reference/model.py`), typed: the library's
//! actions, inputs and pick list for the editor's list ([`ReferenceCalls::state`], `pick`),
//! the list handed to QML (`listing`, held per editor by [`SelectionLists`]), whether an id
//! is an action of the library (`exists`), the copy a Duplicate makes (`prepare_duplicate`)
//! and the rules' lines of the two flows that replace the placeholder (`library.get_action`:
//! `get_action`, `library.adopt`: `adopt`, `binding.append_action`: `append_action`,
//! `binding.remove_action`: `remove_placeholder`; `library.duplicate` does nothing here).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::json;

use gremlin_core::action_tree::get_actions;
use gremlin_core::action_write::{py_uuid, read_string};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::Input as ProfileInput;

use crate::action_editor_host::{Handle, PyError};
use crate::action_editors::condition::It;
use crate::action_editors::reference::{Act, Input};

use super::rest_world::{action_of, SelectionLists};
use super::{gremlin_py_error, icon, py_error, CallCx, RustEditorBackend};

/// What the flows keep between their lines (Python `rec.extra["found"]` and `["ref"]`).
#[derive(Default)]
struct Flow {
    /// `library.get_action`'s answer: the action, or None for a missing one.
    found: Option<Option<String>>,
    /// The action `library.adopt` or `prepare_duplicate` made ready for the append.
    made: Option<Option<String>>,
}

/// What the editor's list is made from (`ref_state`).
#[derive(Debug, Clone, PartialEq)]
pub struct RefState {
    /// The editor's own action.
    pub own: String,
    /// The editor's input behavior.
    pub behavior: String,
    /// Every action of the library.
    pub acts: Vec<Act>,
    /// Every input of the profile.
    pub inputs: Vec<Input>,
    /// The pane's input (in a pane, its draft).
    pub item: Option<Input>,
    /// The row QML selected in the list the editor holds.
    pub selected: Option<i64>,
}

/// Reference's calls.
pub struct ReferenceCalls {
    lists: Arc<dyn SelectionLists>,
    flows: Mutex<HashMap<Handle, Flow>>,
}

/// Registers Reference's calls (Python `register_tag`).
pub fn register(backend: &RustEditorBackend, lists: Arc<dyn SelectionLists>) {
    backend.set_family(Arc::new(ReferenceCalls {
        lists,
        flows: Mutex::new(HashMap::new()),
    }));
}

impl RustEditorBackend {
    /// Reference's calls ([`register`]).
    pub fn reference(&self) -> Result<Arc<ReferenceCalls>, PyError> {
        self.family()
    }
}

/// `uuid.UUID(text)`.
fn key_of(text: &str) -> Result<String, PyError> {
    py_uuid(text).ok_or_else(|| py_error("ValueError", "badly formed hexadecimal UUID string"))
}

/// `_act`: an action as the rules read it.
fn act(m: &ProfileModel, id: &str, editor: InputType) -> Result<Act, PyError> {
    let a = action_of(m, id)?;
    let tag = a.attribute("type").unwrap_or_default();
    // An action under no binding yet was made for this editor's input; one made or copied
    // here has its own type in the model (Python `behavior_type`).
    let behavior = m.behavior_of(id).unwrap_or(editor);
    Ok(Act {
        id: id.to_owned(),
        tag: tag.to_owned(),
        behavior: It::from_name(behavior.name()).unwrap_or(It::Invalid),
        label: read_string(a, "action-label").unwrap_or_default(),
        icon: icon(tag).to_owned(),
        children: get_actions(m, id).into_iter().map(|(c, _)| c).collect(),
    })
}

impl ReferenceCalls {
    /// `_input`: an input as the rules read it.
    fn input(cx: &CallCx<'_>, input: &ProfileInput, is_item: bool) -> Input {
        let uid = py_uuid(&input.device_id).unwrap_or_else(|| input.device_id.clone());
        let kind = InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid);
        let id = input.input_id.trim().parse::<i64>().unwrap_or(0);
        Input {
            mode: input.mode.clone(),
            device: cx.world().device_name(&uid),
            name: cx.world().input_label(kind, id, &uid),
            roots: input
                .bindings
                .iter()
                .map(|b| b.root_action.clone())
                .collect(),
            uid,
            is_item,
        }
    }

    /// `ref_state`: the library's actions and inputs, the pane's input and the row selected.
    pub fn state(&self, cx: &CallCx<'_>) -> Result<RefState, PyError> {
        let behavior = cx.behavior()?;
        let editor = InputType::from_name(&behavior).unwrap_or(InputType::JoystickButton);
        let selected = self.lists.selection(cx.record.handle, "actions");
        let item = cx.record.at.item.clone();
        cx.with_action(|m, own| {
            let acts = m
                .library()
                .iter()
                .filter_map(|a| a.attribute("id").map(str::to_owned))
                .map(|id| act(m, &id, editor))
                .collect::<Result<Vec<_>, _>>()?;
            let item_input = match &item {
                ItemRef::Input(key) => m.input(key),
                ItemRef::Draft(d) => m.draft(*d).map(|d| d.item()),
            };
            let item_key = match &item {
                ItemRef::Input(key) => Some(key.clone()),
                ItemRef::Draft(_) => None,
            };
            let inputs: Vec<Input> = m
                .inputs()
                .map(|i| {
                    let same = item_key
                        .as_ref()
                        .is_some_and(|k| *k == gremlin_core::profile_model::InputKey::of(i));
                    Self::input(cx, i, same)
                })
                .collect();
            Ok(RefState {
                own: own.to_owned(),
                behavior,
                acts,
                inputs,
                item: item_input.map(|i| Self::input(cx, i, true)),
                selected,
            })
        })
    }

    /// `ref_pick`: the library's pick list over the actions `wanted` names.
    pub fn pick(&self, cx: &CallCx<'_>, wanted: &[String]) -> Result<Vec<Act>, PyError> {
        let editor = cx
            .behavior()
            .ok()
            .and_then(|b| InputType::from_name(&b).ok())
            .unwrap_or(InputType::JoystickButton);
        cx.with_action(|m, own| {
            let picked = m.pick_list(
                |a| {
                    a.attribute("id")
                        .is_some_and(|i| wanted.iter().any(|w| w == i))
                },
                Some(own),
                Some(&cx.record.at.item),
            );
            picked.iter().map(|id| act(m, id, editor)).collect()
        })
    }

    /// `ref_listing`: the list handed to QML, the held one when `reused`; its address.
    pub fn listing(
        &self,
        cx: &CallCx<'_>,
        labels: &[String],
        values: &[String],
        icons: &[String],
        reused: bool,
        selected: i64,
    ) -> u64 {
        let handle = cx.record.handle;
        match self.lists.held(handle, "actions") {
            Some(held) if reused => held,
            _ => self
                .lists
                .replace(handle, "actions", labels, values, icons, selected),
        }
    }

    /// `ref_exists`: whether `value` is the id of an action of the library.
    pub fn exists(&self, cx: &CallCx<'_>, value: &str) -> bool {
        match py_uuid(value) {
            None => false,
            Some(key) => cx
                .with_action(|m, _| Ok(m.action(&key).is_some()))
                .unwrap_or(false),
        }
    }

    /// `ref_prepare_duplicate`: the copy a Duplicate puts in (None: it can't be copied).
    pub fn prepare_duplicate(
        &self,
        cx: &CallCx<'_>,
        value: &str,
    ) -> Result<Option<String>, PyError> {
        let key = key_of(value)?;
        let copy = cx.with_action(|m, _| {
            if m.action(&key).is_none() {
                return Err(gremlin_py_error(
                    "GremlinError",
                    &format!("Invalid key for library action: {key}"),
                ));
            }
            // The copy takes the original's input type in the model itself.
            Ok(m.duplicate(&key))
        })?;
        self.flow(cx.record.handle, |f| f.made = Some(copy.clone()));
        Ok(copy)
    }

    /// The rules' `library.get_action` line. A missing action is the rules' own logged
    /// error: nothing is raised here.
    pub fn get_action(&self, cx: &CallCx<'_>, id: &str) -> Result<(), PyError> {
        let key = key_of(id)?;
        let found = cx.with_action(|m, _| Ok(m.action(&key).map(|_| key.clone())))?;
        self.flow(cx.record.handle, |f| f.found = Some(found));
        Ok(())
    }

    /// The rules' `library.adopt` line: the action `get_action` found, adopted.
    pub fn adopt(&self, cx: &CallCx<'_>) -> Result<(), PyError> {
        let found = self
            .flow(cx.record.handle, |f| f.found.take())
            .ok_or_else(|| py_error("KeyError", "'found'"))?;
        let draft = match &cx.record.at.item {
            ItemRef::Draft(d) => Some(*d),
            ItemRef::Input(_) => None,
        };
        let made = match found {
            Some(id) => Some(cx.with_action(|m, _| Ok(m.adopt(draft, &id)))?),
            None => None,
        };
        self.flow(cx.record.handle, |f| f.made = Some(made));
        Ok(())
    }

    /// The rules' `binding.append_action` line: the action made ready, after the editor's.
    pub fn append_action(&self, cx: &CallCx<'_>) -> Result<(), PyError> {
        let made = self
            .flow(cx.record.handle, |f| f.made.take())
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
        })
    }

    /// The rules' `binding.remove_action` line: the placeholder (this editor's own node)
    /// taken out of the binding.
    pub fn remove_placeholder(&self, cx: &CallCx<'_>) -> Result<(), PyError> {
        let mut record = cx.record.clone();
        let index = json!(cx.record.node.to_string());
        cx.backend
            .base_call(&mut record, "binding.remove_action", &[index])
            .map(|_| ())
    }

    fn flow<T>(&self, handle: Handle, f: impl FnOnce(&mut Flow) -> T) -> T {
        let mut flows = self.flows.lock().unwrap_or_else(|e| e.into_inner());
        f(flows.entry(handle).or_default())
    }
}

#[cfg(test)]
fn act_json(a: &Act) -> serde_json::Value {
    json!({
        "id": a.id,
        "tag": a.tag,
        "behavior": a.behavior.name(),
        "label": a.label,
        "icon": a.icon,
        "children": a.children,
    })
}

#[cfg(test)]
fn input_json(i: &Input) -> serde_json::Value {
    json!({
        "mode": i.mode,
        "device": i.device,
        "name": i.name,
        "uid": i.uid,
        "roots": i.roots,
        "is_item": i.is_item,
    })
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer
/// (another type's editor: the rules' lines are shared names).
#[cfg(test)]
pub(crate) fn golden(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, PyError>> {
    use serde_json::Value;

    /// A typed call of the editor as a golden step (a gone binding answers null).
    fn on(
        backend: &RustEditorBackend,
        handle: Handle,
        f: impl FnOnce(&CallCx<'_>) -> Result<Value, PyError>,
    ) -> Result<Value, PyError> {
        backend
            .on_editor(handle, f)
            .map(|answer| answer.unwrap_or(Value::Null))
    }

    if backend.record(handle)?.tag != "reference" {
        return None;
    }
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
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or_default();
    Some(match name {
        "ref_state" => on(backend, handle, |cx| {
            let s = cx.backend.reference()?.state(cx)?;
            Ok(json!({
                "own": s.own,
                "behavior": s.behavior,
                "acts": s.acts.iter().map(act_json).collect::<Vec<_>>(),
                "inputs": s.inputs.iter().map(input_json).collect::<Vec<_>>(),
                "item": s.item.as_ref().map(input_json),
                "selected": s.selected,
            }))
        }),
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
            on(backend, handle, |cx| {
                let picked = cx.backend.reference()?.pick(cx, &wanted)?;
                Ok(Value::Array(picked.iter().map(act_json).collect()))
            })
        }
        "ref_listing" => {
            let (labels, values, icons) = (strings(0), strings(1), strings(2));
            let reused = args.get(3).and_then(Value::as_bool).unwrap_or(false);
            let selected = args.get(4).and_then(Value::as_i64).unwrap_or(0);
            on(backend, handle, |cx| {
                let calls = cx.backend.reference()?;
                Ok(json!(
                    calls.listing(cx, &labels, &values, &icons, reused, selected)
                ))
            })
        }
        "ref_exists" => on(backend, handle, |cx| {
            Ok(json!(cx.backend.reference()?.exists(cx, text(0))))
        }),
        "ref_prepare_duplicate" => on(backend, handle, |cx| {
            Ok(json!(cx
                .backend
                .reference()?
                .prepare_duplicate(cx, text(0))?))
        }),
        "library.get_action" => on(backend, handle, |cx| {
            cx.backend.reference()?.get_action(cx, text(0))?;
            Ok(Value::Null)
        }),
        "library.adopt" => on(backend, handle, |cx| {
            cx.backend.reference()?.adopt(cx)?;
            Ok(Value::Null)
        }),
        "library.duplicate" => on(backend, handle, |_| Ok(Value::Null)),
        "binding.append_action" => on(backend, handle, |cx| {
            cx.backend.reference()?.append_action(cx)?;
            Ok(Value::Null)
        }),
        "binding.remove_action" => on(backend, handle, |cx| {
            cx.backend.reference()?.remove_placeholder(cx)?;
            Ok(Value::Null)
        }),
        _ => return None,
    })
}
