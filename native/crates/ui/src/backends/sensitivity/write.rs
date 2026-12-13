// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's Save and Remove (05 S156, S159; piece C of
//! `claude/plans/rust-port-sensitivity-backend.md`; Python
//! `_SensitivityBackend.c_save_write`, `c_remove_write`, `_write`, `_new_piece`, `_ours`).
//!
//! Each axis is one Undo step on the Device Bindings page (S127): the write sets the page's
//! pending edit, asks the page for `applyEdit(key, label)` (the page snapshots the input
//! around the edit) and clears it again. The edit takes the window's pieces off the axis's
//! binding (found by `core::binding_summary::recognise`), keeps the other actions in order,
//! and puts the new pieces first: an Axis Sensitivity or a Response Curve for each of Normal
//! and Precision, and, with a Precision button, a Condition holding them (TRUE = Precision,
//! FALSE = Normal). The same new actions go to every ticked axis. The edit asks the page
//! nothing: what it needs of the page (device, mode, the items) is read first and held, as
//! Python's `rec.held` did, because the page's step is running while the edit runs.
//!
//! The functions are free functions over [`WriteEnv`] so the backend struct (piece B) plugs
//! them in: `save_write` and `remove_write` are the calls of the same names.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::{json, Value};

use gremlin_core::event::InputType;
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{CreateEnv, InputKey, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::usages::UsageFacts;

use crate::action_editor_backend::condition::{cond_element, insert_condition};
use crate::action_editor_backend::fields::{set_label, set_property};
use crate::action_editor_backend::response_curve::write_data;
use crate::action_editor_host::PyError;
use crate::action_editors::curve::Curve;
use crate::backends::hardware_layout::PendingEdit;
use crate::binding_pages::control_layout::{parent_key, Raise, Res};

/// `_SENS_NORMAL_LABEL`, `_SENS_PRECISION_LABEL`, `_SENS_CONDITION_LABEL`.
const NORMAL_LABEL: &str = "Normal";
const PRECISION_LABEL: &str = "Precision";
const CONDITION_LABEL: &str = "Precision";

/// One input of the Device Bindings page (`itemInfo`, `orderedItems`): `{kind, id,
/// choiceLabel}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageItem {
    pub kind: InputType,
    pub id: i64,
    pub choice_label: String,
}

impl PageItem {
    /// `_page_item(json.loads(text))`.
    pub fn from_json(info: &Value) -> Option<Self> {
        Some(Self {
            kind: InputType::from_name(info.get("kind")?.as_str()?).ok()?,
            id: info.get("id")?.as_i64()?,
            choice_label: info.get("choiceLabel")?.as_str()?.to_owned(),
        })
    }
}

/// What the write asks of the Device Bindings page (the layout asks of the golden's `layout`
/// lists), and the page's pending edit. The window's page world implements it over the page
/// model (`itemInfo`, `deviceUuid`, `layoutState`, `orderedItems`, `applyEdit`, and
/// [`set_page_pending_edit`](crate::backends::hardware_layout::set_page_pending_edit)).
pub trait WritePage {
    /// `itemInfo(key)`: None for no such item, or no page.
    fn item_info(&self, key: &str) -> Option<PageItem>;
    /// `deviceUuid()`.
    fn device_uuid(&self) -> String;
    /// `layoutState()`'s mode (`"Default"` when none).
    fn mode(&self) -> String;
    /// `orderedItems()`.
    fn ordered_items(&self) -> Vec<PageItem>;
    /// `backend.pending_edit = edit` (None clears it).
    fn set_pending_edit(&self, edit: Option<PendingEdit>);
    /// `applyEdit(key, label)`: the page runs the pending edit as one Undo step.
    fn apply_edit(&self, key: &str, label: &str) -> Result<bool, PyError>;
}

/// The precision button as the Condition tests it: `kind` is the condition's type
/// (`"joystick"` or `"keyboard"`), `state` its one input (`{"k": "joy", "guid", "t": "button",
/// "input"}` or `{"k": "key", "scan", "ext"}`).
#[derive(Clone, Debug)]
pub struct ButtonInput {
    pub kind: &'static str,
    pub state: Value,
}

impl ButtonInput {
    /// The button an ident names (`["button", "<guid>", <id>, null]` or `["key", null, null,
    /// [scan, extended]]`, the text `make_button` answers).
    pub fn of_ident(ident: &str) -> Option<Self> {
        let parts: Value = serde_json::from_str(ident).ok()?;
        match parts.get(0)?.as_str()? {
            "key" => {
                let code = parts.get(3)?;
                Some(Self {
                    kind: "keyboard",
                    state: json!({
                        "k": "key",
                        "scan": code.get(0)?.as_i64()?,
                        "ext": code.get(1)?.as_bool()?,
                    }),
                })
            }
            "button" => Some(Self {
                kind: "joystick",
                state: json!({
                    "k": "joy",
                    "guid": parts.get(1)?.as_str()?,
                    "t": "button",
                    "input": parts.get(2)?.as_i64()?,
                }),
            }),
            _ => None,
        }
    }
}

/// A private Advanced curve and its deadzone (`ResponseCurveData`).
pub type CurveData = (Curve, [f64; 4]);

/// What the write needs from the window's backend and the program.
pub struct WriteEnv<'a> {
    /// The open profile and the facts `recognise` reads.
    pub world: Arc<dyn LayoutWorld>,
    pub page: &'a dyn WritePage,
    /// The window's private Advanced curve of a slot (`"normal"`, `"precision"`): its curve
    /// and deadzone (`rec.data[slot]`).
    pub data: &'a dyn Fn(&str) -> Option<CurveData>,
    /// The button the window made for this ident (`rec.buttons.get(ident)`).
    pub button: &'a dyn Fn(&str) -> Option<ButtonInput>,
}

/// `save_write`'s `state`.
struct State {
    precision_on: bool,
    button: Option<String>,
    works: String,
    shape: String,
    gentle_end: String,
    normal: [i64; 2],
    precision: [i64; 2],
    normal_advanced: bool,
    precision_advanced: bool,
}

fn key_error(name: &str) -> PyError {
    PyError {
        class: "KeyError".into(),
        text: format!("'{name}'"),
    }
}

fn pair(state: &Value, name: &str) -> Result<[i64; 2], PyError> {
    let list = state.get(name).ok_or_else(|| key_error(name))?;
    let at = |i: usize| {
        list.get(i)
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
            .ok_or_else(|| key_error(name))
    };
    Ok([at(0)?, at(1)?])
}

fn text(state: &Value, name: &str) -> Result<String, PyError> {
    state
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| key_error(name))
}

impl State {
    fn read(state: &Value) -> Result<Self, PyError> {
        let kind = state.get("kind").ok_or_else(|| key_error("kind"))?;
        Ok(Self {
            precision_on: state
                .get("precision_on")
                .and_then(Value::as_bool)
                .ok_or_else(|| key_error("precision_on"))?,
            button: state
                .get("button")
                .and_then(Value::as_str)
                .filter(|b| !b.is_empty())
                .map(str::to_owned),
            works: text(state, "works")?,
            shape: text(state, "shape")?,
            gentle_end: text(state, "gentle_end")?,
            normal: pair(state, "normal")?,
            precision: pair(state, "precision")?,
            normal_advanced: text(kind, "normal")? == "advanced",
            precision_advanced: text(kind, "precision")? == "advanced",
        })
    }
}

/// The new actions of one Save, made once for the first axis and shared by every ticked one.
struct Pieces {
    normal: String,
    precision: Option<String>,
}

fn raise(text: &str) -> Raise {
    Raise::new("GremlinError", text)
}

/// `Library.create(tag, JoystickAxis, item=real)` and its first edit.
fn create(
    model: &mut ProfileModel,
    tag: &str,
    key: &InputKey,
    set: impl FnOnce(&mut Element),
) -> Res<String> {
    let id = model
        .create_action(
            tag,
            InputType::JoystickAxis,
            Some(&ItemRef::Input(key.clone())),
            true,
            &CreateEnv::default(),
        )
        .ok_or_else(|| raise(&format!("Unable to create an action of type {tag}")))?;
    model.edit_action(&id, set);
    Ok(id)
}

/// `change(real, binding, others)` of Python's `_write`: rebuilds the binding's root children
/// (the root is empty); `others` are the actions that were on it besides the window's pieces.
type Change = dyn Fn(&mut ProfileModel, &InputKey, &str, &[String]) -> Res<()>;

/// The window's pieces on an input's bindings (`_ours`): the binding to rebuild (None: the
/// input has none), and, when `recognise` finds the pieces on it, the action to release (the
/// Condition, else the Normal action) and the other actions in order.
struct Ours {
    binding: Option<usize>,
    old: Option<String>,
    others: Vec<String>,
}

fn ours(
    model: &ProfileModel,
    key: &InputKey,
    facts: &dyn UsageFacts,
    world: &dyn LayoutWorld,
) -> Ours {
    let Some(input) = model.input(key) else {
        return Ours {
            binding: None,
            old: None,
            others: Vec::new(),
        };
    };
    let name = |device: &str, kind: InputType, id: i64| world.input_name(device, kind, id);
    for (index, binding) in input.bindings.iter().enumerate() {
        let Some(root) = model.action(&binding.root_action) else {
            continue;
        };
        if let Some(found) =
            gremlin_core::binding_summary::recognise(facts, model.document(), root, &name)
        {
            let id = |e: &Element| e.attribute("id").unwrap_or_default().to_owned();
            return Ours {
                binding: Some(index),
                old: Some(id(found.condition.unwrap_or(found.normal))),
                others: found.others.iter().map(|e| id(e)).collect(),
            };
        }
    }
    Ours {
        binding: (!input.bindings.is_empty()).then_some(0),
        old: None,
        others: Vec::new(),
    }
}

/// The edit of `_write`, run inside the page's `applyEdit`.
fn rebuild_in_world(world: &dyn LayoutWorld, key: &InputKey, change: &Change) -> Res<()> {
    let Some(facts) = world.facts() else {
        return Err(raise("The program's facts are not ready"));
    };
    let mut result: Res<()> = Ok(());
    world.with(&mut |model| {
        let Some(model) = model else {
            return;
        };
        result = rebuild(model, key, change, &*facts, world);
    });
    result
}

fn rebuild(
    model: &mut ProfileModel,
    key: &InputKey,
    change: &Change,
    facts: &dyn UsageFacts,
    world: &dyn LayoutWorld,
) -> Res<()> {
    let mut found = ours(model, key, facts, world);
    let index = match found.binding {
        Some(index) => index,
        None => {
            model.add_binding(key);
            model.input(key).map_or(0, |i| i.bindings.len() - 1)
        }
    };
    let root = model
        .input(key)
        .and_then(|i| i.bindings.get(index))
        .map(|b| b.root_action.clone())
        .ok_or_else(|| raise("The input has no binding"))?;
    if found.old.is_none() {
        // Not the window's: every action on the root is kept, in order.
        found.others = model.container(&root, "actions").unwrap_or_default();
    }
    while !model
        .container(&root, "actions")
        .unwrap_or_default()
        .is_empty()
    {
        model
            .remove_action(&root, "actions", 0)
            .map_err(|e| raise(&e.to_string()))?;
    }
    change(model, key, &root, &found.others)?;
    if model
        .container(&root, "actions")
        .unwrap_or_default()
        .is_empty()
    {
        model
            .remove_binding(key, index)
            .map_err(|e| raise(&e.to_string()))?;
        model.release(&[root]);
    }
    if let Some(old) = found.old {
        model.release(&[old]);
    }
    Ok(())
}

/// `_write`: one Undo step on the page; false when the page or the profile lacks the input.
fn write(env: &WriteEnv<'_>, key: &str, label: &str, change: Rc<Change>) -> Result<bool, PyError> {
    let Some(item) = env.page.item_info(key) else {
        return Ok(false);
    };
    let guid = env.page.device_uuid();
    let mode = env.page.mode();
    let real = InputKey::new(&guid, item.kind, item.id, &mode);
    // `get_input_item(..., create_if_missing=True)`: before the step, as in Python.
    let mut open = false;
    env.world.with(&mut |model| {
        if let Some(model) = model {
            model.get_or_create_input(&real);
            open = true;
        }
    });
    if !open {
        return Ok(false);
    }
    // What the edit reads of the page is read first (the page's step is running then).
    let held: Vec<(String, PageItem)> = env
        .page
        .ordered_items()
        .into_iter()
        .map(|i| (parent_key(i.kind, i.id), i))
        .collect();
    let held_guid = env.page.device_uuid();
    let held_mode = env.page.mode();
    let held_key = held
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, i)| InputKey::new(&held_guid, i.kind, i.id, &held_mode))
        .unwrap_or(real);
    let world = Arc::clone(&env.world);
    let edit: PendingEdit = Rc::new(move || rebuild_in_world(&*world, &held_key, &*change));
    env.page.set_pending_edit(Some(edit));
    let done = env.page.apply_edit(key, label);
    env.page.set_pending_edit(None);
    done
}

/// The page's item or Python's `AttributeError` on `None`.
fn item_of(env: &WriteEnv<'_>, key: &str) -> Result<PageItem, PyError> {
    env.page.item_info(key).ok_or_else(|| PyError {
        class: "AttributeError".into(),
        text: "'NoneType' object has no attribute 'choice_label'".into(),
    })
}

/// `save_write(keys, state)`: writes the axis and each ticked "Also use for" axis, one Undo
/// step each (S156); the outputs stay after the pieces, in order.
pub fn save_write(env: &WriteEnv<'_>, keys: &[String], state: &Value) -> Result<bool, PyError> {
    let state = Rc::new(State::read(state)?);
    let shared: Rc<RefCell<Option<Pieces>>> = Rc::new(RefCell::new(None));
    let button = state
        .button
        .as_deref()
        .and_then(|ident| (env.button)(ident));
    // The data is read now: the page's step is running when the edit asks.
    let data: Rc<std::collections::HashMap<&'static str, Option<CurveData>>> = Rc::new(
        ["normal", "precision"]
            .into_iter()
            .map(|slot| (slot, (env.data)(slot)))
            .collect(),
    );
    let lookup = {
        let data = Rc::clone(&data);
        move |slot: &str| data.get(slot).cloned().flatten()
    };
    let mut done = true;
    for key in keys {
        let item = item_of(env, key)?;
        let (state, shared, button, lookup) = (
            Rc::clone(&state),
            Rc::clone(&shared),
            button.clone(),
            lookup.clone(),
        );
        let change: Rc<Change> = Rc::new(move |model, real, root, others| {
            let made = pieces(model, &lookup, &state, real, &shared)?;
            let (normal, precision) = (made.0, made.1);
            match (&button, state.precision_on, precision) {
                (Some(button), true, Some(precision)) => {
                    let condition = condition_of(model, real, &state, button, &precision, &normal)?;
                    model
                        .insert_action(root, "actions", None, &condition)
                        .map_err(|e| raise(&e.to_string()))?;
                }
                _ => model
                    .insert_action(root, "actions", None, &normal)
                    .map_err(|e| raise(&e.to_string()))?,
            }
            for action in others {
                model
                    .insert_action(root, "actions", None, action)
                    .map_err(|e| raise(&e.to_string()))?;
            }
            Ok(())
        });
        let ok = write(
            env,
            key,
            &format!("Sensitivity of {}", item.choice_label),
            change,
        )?;
        done = ok && done;
    }
    Ok(done)
}

/// Made once: every ticked axis gets the same actions (S156). `(normal, precision)`.
fn pieces(
    model: &mut ProfileModel,
    data: &dyn Fn(&str) -> Option<CurveData>,
    state: &State,
    key: &InputKey,
    shared: &RefCell<Option<Pieces>>,
) -> Res<(String, Option<String>)> {
    if shared.borrow().is_none() {
        let normal = new_piece(model, data, state, key, "normal")?;
        let precision = if state.precision_on {
            Some(new_piece(model, data, state, key, "precision")?)
        } else {
            None
        };
        *shared.borrow_mut() = Some(Pieces { normal, precision });
    }
    let made = shared.borrow();
    let made = made.as_ref().ok_or_else(|| raise("no pieces"))?;
    Ok((made.normal.clone(), made.precision.clone()))
}

/// `_new_piece`: the slot's action, a Response Curve copied from the private data (Advanced)
/// or an Axis Sensitivity (Basic) (S156): the selected kind only; a kept other side is never
/// written.
fn new_piece(
    model: &mut ProfileModel,
    data: &dyn Fn(&str) -> Option<CurveData>,
    state: &State,
    key: &InputKey,
    slot: &str,
) -> Res<String> {
    let (advanced, label, values) = if slot == "normal" {
        (state.normal_advanced, NORMAL_LABEL, state.normal)
    } else {
        (state.precision_advanced, PRECISION_LABEL, state.precision)
    };
    let data = if advanced { data(slot) } else { None };
    build_piece(model, state, key, label, values, data)
}

fn build_piece(
    model: &mut ProfileModel,
    state: &State,
    key: &InputKey,
    label: &str,
    values: [i64; 2],
    data: Option<CurveData>,
) -> Res<String> {
    match data {
        None => create(model, "axis-sensitivity", key, |action| {
            set_property(action, "shape", "string", &state.shape);
            set_property(action, "gentle-end", "string", &state.gentle_end);
            set_property(action, "curvature", "int", &values[0].to_string());
            set_property(action, "output-range", "int", &values[1].to_string());
            set_label(action, label);
        }),
        Some((curve, deadzone)) => create(model, "response-curve", key, |action| {
            write_data(action, Some(&curve), &deadzone);
            set_label(action, label);
        }),
    }
}

/// The Condition that tests the button: TRUE = Precision, FALSE = Normal.
fn condition_of(
    model: &mut ProfileModel,
    key: &InputKey,
    state: &State,
    button: &ButtonInput,
    precision: &str,
    normal: &str,
) -> Res<String> {
    let test = if state.works == "switched" {
        "switched"
    } else {
        "pressed"
    };
    let cond = cond_element(&json!({
        "kind": button.kind,
        "comparator": {"type": "pressed", "is_pressed": true, "test": test},
        "states": [button.state],
    }))
    .map_err(|e| raise(&e.to_string()))?;
    let id = create(model, "condition", key, |action| {
        set_label(action, CONDITION_LABEL);
        insert_condition(action, cond);
    })?;
    model
        .insert_action(&id, "true-actions", None, precision)
        .map_err(|e| raise(&e.to_string()))?;
    model
        .insert_action(&id, "false-actions", None, normal)
        .map_err(|e| raise(&e.to_string()))?;
    Ok(id)
}

/// `remove_write(key, label)`: takes the window's pieces off the axis, keeps the rest (S159).
/// Without a label it is Python's own: asked of the page's item.
pub fn remove_write(env: &WriteEnv<'_>, key: &str, label: Option<&str>) -> Result<bool, PyError> {
    let label = match label.filter(|l| !l.is_empty()) {
        Some(label) => label.to_owned(),
        None => format!("Remove sensitivity of {}", item_of(env, key)?.choice_label),
    };
    let change: Rc<Change> = Rc::new(|model, _key, root, others| {
        for action in others {
            model
                .insert_action(root, "actions", None, action)
                .map_err(|e| raise(&e.to_string()))?;
        }
        Ok(())
    });
    write(env, key, &label, change)
}

#[cfg(test)]
mod tests;
