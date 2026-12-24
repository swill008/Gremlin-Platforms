// SPDX-License-Identifier: GPL-3.0-only

//! Fixing a binding from Search (01 S195, D-01-SEARCH-FIX-BINDING): remove it, or point a
//! Map to vJoy at another vJoy output, on the open profile directly, so it works for a
//! device that isn't plugged in and has no card.
//!
//! Each edit is noted as an unsaved change and announced ([`EditEnv::actions_changed`],
//! the `actionsChanged` signal), and returns an [`Undo`] that puts it back exactly.
//! Data only: nothing here touches a device or a driver. What lives outside the profile
//! (the run lock, device names from other sources, input names, what an action points at)
//! comes through [`EditEnv`]. The old program's History is not written by these edits (its
//! `binding_edit` makes no History note), so there is no History hook.
//!
//! A [`RowRef`] is a Search result row; boxes are found by their id in the profile's library,
//! reached from the row's binding start through its connections (16 S2).
//!
//! Removing deletes the row's box and its connections; the boxes after it stay (16 S9), unless
//! the row is the only box its start connects to, when the whole binding goes, the start and the
//! boxes only it reaches (04 S71, as the Device Bindings page's delete does). An edit returns an
//! [`Undo`] that puts the input back as it was (the snapshot of its start and boxes, `put_input`).
//! One thing the old objects did is kept here by a small registry, per profile: a Map to vJoy
//! keeps the settings of a type it was changed away from (a button's "inverted" survives a trip
//! through an axis). It lives as long as the program runs, keyed by the model's object generation
//! of the box, so a box replaced by another object (a History restore, an import, a
//! different-type replace) starts with nothing.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{LazyLock, Mutex};

use crate::event::InputType;
use crate::flow::{remove_connection, settings_of, FlowGraph};
use crate::profile_model::{actions, normalize_uuid, InputKey, InputSnapshot, ProfileModel};
use crate::profile_xml::{Binding, Element, Node, Profile};

const VJOY: &str = "map-to-vjoy";

/// What a reference points at, each part as text.
pub type Target = Vec<String>;

/// An input's number as a Search row holds it: a joystick number, a key
/// as (scan code, extended), or anything else (text that is not a number).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputId {
    Number(i64),
    Key { scan: i64, extended: bool },
    Other(String),
}

impl InputId {
    /// Text that reads as a number is the number.
    pub fn from_text(text: &str) -> Self {
        text.trim()
            .parse()
            .map_or_else(|_| Self::Other(text.to_owned()), Self::Number)
    }

    /// The id a profile input holds, by its type (a key's id is `extended << 8 | scan`).
    fn of_input(input_type: InputType, id: i64) -> Self {
        if input_type == InputType::Keyboard {
            Self::Key {
                scan: id & 0xFF,
                extended: id >> 8 == 1,
            }
        } else {
            Self::Number(id)
        }
    }

    /// A text that tells ids apart, for tables keyed by id.
    pub fn table_key(&self) -> String {
        match self {
            Self::Number(n) => n.to_string(),
            Self::Key { scan, extended } => format!("k:{scan}:{}", u8::from(*extended)),
            Self::Other(text) => format!("s:{text}"),
        }
    }
}

impl Default for InputId {
    fn default() -> Self {
        Self::Number(0)
    }
}

impl From<i64> for InputId {
    fn from(number: i64) -> Self {
        Self::Number(number)
    }
}

impl fmt::Display for InputId {
    /// The id as text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(n) => write!(f, "{n}"),
            Self::Key { scan, extended } => {
                write!(f, "({scan}, {})", if *extended { "True" } else { "False" })
            }
            Self::Other(text) => f.write_str(text),
        }
    }
}

/// The edit can't be made; the text says why, for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditError(pub String);

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EditError {}

fn fail<T>(text: impl Into<String>) -> Result<T, EditError> {
    Err(EditError(text.into()))
}

fn model_error(error: &crate::error::GremlinError) -> EditError {
    EditError(error.to_string())
}

/// What the edits need from the rest of the program.
pub trait EditEnv {
    /// Nothing is edited while the profile runs.
    fn editing_locked(&self) -> bool;

    /// What the action points at (`[ref.target for ref in action.references()]`).
    fn targets(&self, action: &Element) -> Vec<Target>;

    /// An input as the program shows it (`references.input_label(type, id)`).
    fn input_label(&self, input_type: InputType, input_id: &InputId) -> String;

    /// The action's name as Search's row path holds it
    /// (`binding_summary.summarize_action(action)[0]`: its plugin name, else the tag).
    fn action_label(&self, action: &Element) -> String {
        let tag = action.attribute("type").unwrap_or_default();
        if tag.is_empty() {
            "Action".to_owned()
        } else {
            crate::action_registry::shown_name(tag)
        }
    }

    /// The name of a built-in input device (`device_class::INTERNAL_INPUTS`), by id.
    fn internal_name(&self, _uid: &str) -> Option<String> {
        None
    }

    /// The user's name for the device (`device_aliases.display_name`).
    fn alias_name(&self, _uid: &str) -> String {
        String::new()
    }

    /// The connected device's name; "" when it isn't connected.
    fn connected_name(&self, _uid: &str) -> String {
        String::new()
    }

    /// The device's Device Library module's name.
    fn module_name(&self, _uid: &str) -> String {
        String::new()
    }

    /// The driver's name for the device (`device_initialization.device_name`).
    fn driver_name(&self, _uid: &str) -> String {
        String::new()
    }

    /// The profile changed: the Device Bindings page's notice (`actionsChanged`).
    fn actions_changed(&self) {}
}

/// A Search result row, or any object with its fields.
#[derive(Debug, Clone, Default)]
pub struct RowRef {
    pub device_guid: String,
    pub mode: String,
    /// The mode the binding is defined in, for an inherited row.
    pub inherited_from: String,
    pub input_type: Option<InputType>,
    pub input_id: InputId,
    /// The binding start's place among its input's starts, from 0 (`BindingId.n - 1`).
    pub binding_index: usize,
    /// The box ids from the start to the row's box, in the order a press reaches them. The names
    /// Search shows for the same route (`Usage.path`) find the box too.
    pub path: Vec<String>,
    pub action_tag: String,
    /// Tells two actions of the same name apart.
    pub target_keys: Vec<Target>,
    /// "library" rows can't be edited.
    pub source: String,
    pub action_name: String,
    pub input_label: String,
    pub custom_name: String,
    /// A Run Command's program or a Load Profile's profile as the action holds it ("" for
    /// the others): tells two of them on one input apart.
    pub file: String,
}

impl RowRef {
    /// The mode the binding is defined in (an inherited row's parent mode).
    fn mode_of(&self) -> &str {
        if self.inherited_from.is_empty() {
            &self.mode
        } else {
            &self.inherited_from
        }
    }
}

/// What one edit changed, to put it back ([`undo`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoKind {
    RemoveAction,
    RemoveBinding,
    Target,
}

impl UndoKind {
    /// The kind as text.
    pub fn name(&self) -> &'static str {
        match self {
            Self::RemoveAction => "remove-action",
            Self::RemoveBinding => "remove-binding",
            Self::Target => "target",
        }
    }
}

/// Puts an edit back.
#[derive(Debug, Clone)]
pub struct Undo {
    pub kind: UndoKind,
    /// `describe()` of the edited binding.
    pub text: String,
    key: InputKey,
    /// The removed box, or the Map to vJoy that was changed.
    pub action: String,
    /// The input with its starts and boxes as they were before a removal.
    before_input: Option<InputSnapshot>,
    /// The box's settings as they were before a change.
    before: Option<Element>,
    pub done: bool,
}

impl Undo {
    fn new(kind: UndoKind, text: String, key: InputKey) -> Self {
        Self {
            kind,
            text,
            key,
            action: String::new(),
            before_input: None,
            before: None,
            done: false,
        }
    }
}

// --- what the old objects kept ----------------------------------------------------

/// The settings of each type a Map to vJoy was changed away from, by (profile id, box id,
/// object generation): a box replaced by another object starts from the defaults.
type ObjectKey = (u64, String, u64);

static HIDDEN: LazyLock<Mutex<HashMap<ObjectKey, Hidden>>> = LazyLock::new(Mutex::default);

#[derive(Clone)]
struct Hidden {
    mode: String,
    scaling: String,
    inverted: String,
}

impl Default for Hidden {
    /// `MapToVjoyData.__init__`.
    fn default() -> Self {
        Self {
            mode: "absolute".to_owned(),
            scaling: "1.0".to_owned(),
            inverted: "False".to_owned(),
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// --- the row ----------------------------------------------------------------------

fn check_editable(row: &RowRef, env: &dyn EditEnv) -> Result<(), EditError> {
    if row.source == "library" {
        return fail("A Device Library setup can't be changed from Search.");
    }
    if env.editing_locked() {
        return fail("The profile is running: stop it to change its bindings.");
    }
    Ok(())
}

fn item_of(model: &ProfileModel, row: &RowRef) -> Result<InputKey, String> {
    let guid = normalize_uuid(&row.device_guid);
    let mode = row.mode_of();
    for input in model.inputs() {
        if normalize_uuid(&input.device_id) != guid {
            continue;
        }
        let key = InputKey::of(input);
        if Some(key.input_type) == row.input_type
            && InputId::of_input(key.input_type, key.input_id) == row.input_id
            && key.mode == mode
        {
            return Ok(key);
        }
    }
    Err(String::new())
}

/// One box found by the walk of a start: its id and the route to it, as ids and as names.
struct Found {
    id: String,
    route: Vec<String>,
    names: Vec<String>,
}

/// What the lookup found: the input, the start, the box.
struct Located {
    key: InputKey,
    start: Binding,
    action: String,
    /// The box ids from the start to the box (the box last).
    route: Vec<String>,
}

/// Every box the start reaches, each once (06 S200), in reach order, with the route a press first
/// takes to it.
fn walk(model: &ProfileModel, env: &dyn EditEnv, graph: &FlowGraph, start: &Binding) -> Vec<Found> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    let mut stack: Vec<(String, Vec<String>, Vec<String>)> = start
        .connections
        .iter()
        .rev()
        .map(|c| (c.to.clone(), Vec::new(), Vec::new()))
        .collect();
    while let Some((id, above, above_names)) = stack.pop() {
        let Some(action) = model.action(&id) else {
            continue;
        };
        if !seen.insert(id.clone()) {
            continue;
        }
        let mut route = above;
        route.push(id.clone());
        let mut names = above_names;
        names.push(env.action_label(action));
        for connection in graph.outs(&id).into_iter().rev() {
            stack.push((connection.to.clone(), route.clone(), names.clone()));
        }
        out.push(Found { id, route, names });
    }
    out
}

fn locate(model: &ProfileModel, env: &dyn EditEnv, row: &RowRef) -> Result<Located, EditError> {
    let gone = || {
        EditError(format!(
            "{} is no longer in the profile.",
            describe(row, Some(model), env)
        ))
    };
    let key = item_of(model, row).map_err(|_| gone())?;
    let input = model.input(&key).ok_or_else(gone)?;
    let Some(start) = input.bindings.get(row.binding_index) else {
        return Err(gone());
    };
    let graph = FlowGraph::of(model.document());
    let all = walk(model, env, &graph, start);
    let found: Vec<&Found> = all
        .iter()
        .filter(|f| {
            let tag = model
                .action(&f.id)
                .and_then(|a| a.attribute("type"))
                .unwrap_or_default();
            tag == row.action_tag
                && (row.path.is_empty() || f.route == row.path || f.names == row.path)
        })
        .collect();
    if found.is_empty() {
        return Err(gone());
    }
    let exact = found.iter().find(|f| {
        let Some(action) = model.action(&f.id) else {
            return false;
        };
        (!row.target_keys.is_empty() && env.targets(action) == row.target_keys)
            || (!row.file.is_empty() && file_of(action).as_deref() == Some(row.file.as_str()))
    });
    let chosen = exact.copied().unwrap_or(found[0]);
    Ok(Located {
        key,
        start: start.clone(),
        action: chosen.id.clone(),
        route: chosen.route.clone(),
    })
}

// --- names ------------------------------------------------------------------------

/// A UUID as `uuid.UUID(text)` reads it, in `str()` form; None when it isn't one.
fn parse_uuid(text: &str) -> Option<String> {
    let normalized = normalize_uuid(text);
    let ok = normalized.len() == 36
        && normalized.char_indices().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    ok.then_some(normalized)
}

/// A device's name, plugged in or not: the user's name for it, the connected device's
/// name, its Device Library module's name, the name the profile stored, the driver's name,
/// else "Unnamed device" (02 S151). Never fails.
pub fn device_name(guid: &str, model: Option<&ProfileModel>, env: &dyn EditEnv) -> String {
    let Some(uid) = parse_uuid(guid) else {
        return guid.to_owned();
    };
    if let Some(name) = env.internal_name(&uid) {
        return crate::naming::clean(&name);
    }
    let stored = || {
        model
            .and_then(|m| {
                m.document()
                    .devices
                    .iter()
                    .find(|d| normalize_uuid(&d.device_id) == uid)
                    .map(|d| d.device_name.clone())
            })
            .unwrap_or_default()
    };
    let finds: [&dyn Fn() -> String; 5] = [
        &|| env.alias_name(&uid),
        &|| env.connected_name(&uid),
        &|| env.module_name(&uid),
        &stored,
        &|| env.driver_name(&uid),
    ];
    for find in finds {
        let name = crate::naming::clean(&find());
        if !name.is_empty() {
            return name;
        }
    }
    crate::modules::UNNAMED_DEVICE.to_owned()
}

/// 'the Map to vJoy binding from Z Axis of HID Remapper 2DGG (Default mode)', for the
/// Remove question and the Undo text.
pub fn describe(row: &RowRef, model: Option<&ProfileModel>, env: &dyn EditEnv) -> String {
    // The path holds box ids now, so the name comes from the kind (the name the path ended with).
    let shown = if row.action_tag.is_empty() {
        String::new()
    } else {
        crate::action_registry::shown_name(&row.action_tag)
    };
    let action = [row.action_name.as_str(), shown.as_str()]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or("action");
    let mut label = row.input_label.clone();
    if label.is_empty() {
        label = match row.input_type {
            Some(input_type) => env.input_label(input_type, &row.input_id),
            None => format!("None {}", row.input_id),
        };
    }
    if !row.custom_name.is_empty() && row.custom_name != label {
        label = format!("{label} ({})", row.custom_name);
    }
    let device = device_name(&row.device_guid, model, env);
    let mode = match row.mode_of() {
        "" => "Default",
        other => other,
    };
    format!("the {action} binding from {label} of {device} ({mode} mode)")
}

// --- edits ------------------------------------------------------------------------

/// The profile changed: an unsaved change, and the Device Bindings page's notice.
fn changed(model: &mut ProfileModel, env: &dyn EditEnv) {
    model.note_edit();
    env.actions_changed();
}

/// Removes this binding's way into the row's box (16 S8, S9): the connection that leads to it on
/// the route the row names goes, and the box itself is deleted only when no start covers it
/// afterwards ([`FlowGraph::is_covered`], the one delete rule: a start reaches it, or a box a
/// binding's lane keeps leads to it), the way the model deletes a box (the boxes after it stay).
/// A box something still covers stays with its other connections. When the box is the only one
/// its binding start connects to, the whole binding goes, as the Device Bindings page's delete
/// does: the start and the boxes only it reaches (04 S71).
///
/// Undo puts back this input as it was before (its start, its boxes and their connections, and
/// the boxes outside it that led into a deleted box), and nothing of any other control's.
///
/// # Errors
/// The row is a Device Library one, the profile runs, or the binding is no longer there.
pub fn remove_binding(
    model: &mut ProfileModel,
    env: &dyn EditEnv,
    row: &RowRef,
) -> Result<Undo, EditError> {
    check_editable(row, env)?;
    let at = locate(model, env, row)?;
    let text = describe(row, Some(model), env);
    let whole = at.start.connections.len() == 1 && at.start.connections[0].to == at.action;
    let mut record = Undo::new(
        if whole {
            UndoKind::RemoveBinding
        } else {
            UndoKind::RemoveAction
        },
        text,
        at.key.clone(),
    );
    record.before_input = model.input_snapshot_keeping_empty(&at.key);
    if whole {
        model
            .remove_start(&at.start.id)
            .map_err(|refused| EditError(refused.to_string()))?;
    } else {
        record.action = at.action.clone();
        let graph = FlowGraph::of(model.document());
        // The connections into the box from where this binding came to it.
        let parent = at
            .route
            .len()
            .checked_sub(2)
            .and_then(|n| at.route.get(n))
            .map_or(at.start.id.as_str(), String::as_str);
        let ways: Vec<String> = graph
            .ins(&at.action)
            .iter()
            .filter(|c| c.from == parent)
            .map(|c| c.id.clone())
            .collect();
        // Boxes outside this input whose connections into the box go with it if it is deleted.
        let mut outside: Vec<String> = graph
            .ins(&at.action)
            .iter()
            .filter(|c| c.from != at.start.id)
            .filter_map(|c| model.action(&c.from))
            .map(crate::profile_model::actions::et_tostring)
            .collect();
        outside.dedup();
        // Asked of the profile without these ways, before the model gives the box the lane that
        // records where it sat (04 S14): that lane names this binding and would cover it.
        let still_covered =
            FlowGraph::of(&without_connections(model.document(), &ways)).is_covered(&at.action);
        for way in &ways {
            if let Err(refused) = model.disconnect(way) {
                let _ = model.put_input(&at.key, record.before_input.as_ref(), false);
                return Err(EditError(refused.to_string()));
            }
        }
        if !still_covered {
            if let Some(snapshot) = record.before_input.as_mut() {
                for text in outside {
                    if !snapshot.actions.contains(&text) {
                        snapshot.actions.push(text);
                    }
                }
            }
            if let Err(refused) = model.delete_boxes(&[at.action.as_str()], &[]) {
                let _ = model.put_input(&at.key, record.before_input.as_ref(), false);
                return Err(EditError(refused.to_string()));
            }
        }
    }
    changed(model, env);
    Ok(record)
}

/// A copy of `profile` without the connections `ids` (from starts and from boxes).
fn without_connections(profile: &Profile, ids: &[String]) -> Profile {
    let mut after = profile.clone();
    for binding in after.inputs.iter_mut().flat_map(|i| i.bindings.iter_mut()) {
        binding.connections.retain(|c| !ids.contains(&c.id));
    }
    for action in &mut after.library {
        for id in ids {
            remove_connection(action, id);
        }
    }
    after
}

/// The vJoy input type of a `kind` ("axis", "button", "hat").
fn kind_type(kind: &str) -> Option<InputType> {
    match kind.to_lowercase().as_str() {
        "axis" => Some(InputType::JoystickAxis),
        "button" => Some(InputType::JoystickButton),
        "hat" => Some(InputType::JoystickHat),
        _ => None,
    }
}

/// The path property of a Run Command or a Load Profile.
fn file_property(action: &Element) -> Option<&'static str> {
    match action.attribute("type") {
        Some("run-command") => Some("executable"),
        Some("load-profile") => Some("load-profile"),
        _ => None,
    }
}

fn file_of(action: &Element) -> Option<String> {
    property_value(action, file_property(action)?)
}

/// Writes `text` as the value of the action's property `name`.
fn set_property_text(action: &mut Element, name: &str, text: &str) {
    for node in &mut action.children {
        let Node::Element(property) = node else {
            continue;
        };
        if property.tag != "property"
            || property.child("name").and_then(Element::text).as_deref() != Some(name)
        {
            continue;
        }
        for part in &mut property.children {
            if let Node::Element(value) = part {
                if value.tag == "value" {
                    value.set_text(text);
                }
            }
        }
    }
}

/// Link… of Health (01 S208, 05 S184): the row's Run Command or Load Profile now names the
/// file at `path` on this PC. Undo puts the action back as it was.
///
/// # Errors
/// The row can't be edited, `path` is empty, the binding is gone, or its action is neither
/// a Run Command nor a Load Profile.
pub fn link_file(
    model: &mut ProfileModel,
    env: &dyn EditEnv,
    row: &RowRef,
    path: &str,
) -> Result<Undo, EditError> {
    check_editable(row, env)?;
    if path.trim().is_empty() {
        return fail("Choose the file to link.");
    }
    let at = locate(model, env, row)?;
    let Some(name) = model.action(&at.action).and_then(file_property) else {
        return fail("Link\u{2026} is only for a Run Command or a Load Profile.");
    };
    let mut record = Undo::new(
        UndoKind::Target,
        describe(row, Some(model), env),
        at.key.clone(),
    );
    record.action = at.action.clone();
    let mut settings = settings_of(
        model
            .action(&at.action)
            .ok_or_else(|| EditError("That action is no longer in the profile.".to_owned()))?,
    );
    record.before = Some(settings.clone());
    set_property_text(&mut settings, name, path);
    model
        .set_box_settings(&at.action, &settings)
        .map_err(|refused| EditError(refused.to_string()))?;
    changed(model, env);
    Ok(record)
}

fn property_named<'a>(action: &'a Element, name: &str) -> Option<&'a Element> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
}

fn property_value(action: &Element, name: &str) -> Option<String> {
    property_named(action, name)
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
}

fn is_property(node: &Node, names: &[&str]) -> bool {
    matches!(node, Node::Element(e) if e.tag == "property"
        && e.child("name").and_then(Element::text).is_some_and(|n| names.contains(&n.as_str())))
}

/// Writes the three Map to vJoy values and the settings of the new type as the old
/// The old XML writer did: device, input, type, then an axis' mode and scaling or a button's
/// "inverted"; settings the action already holds are kept, the rest start at the
/// defaults.
fn set_vjoy_target(
    action: &mut Element,
    device: i64,
    input_type: InputType,
    control: i64,
    hidden: &mut Hidden,
) {
    // What the action holds now is the truth for its current type.
    match property_value(action, "vjoy-input-type").as_deref() {
        Some("axis") => {
            if let Some(v) = property_value(action, "axis-mode") {
                hidden.mode = v;
            }
            if let Some(v) = property_value(action, "axis-scaling") {
                hidden.scaling = v;
            }
        }
        Some("button") => {
            if let Some(v) = property_value(action, "button-inverted") {
                hidden.inverted = v;
            }
        }
        _ => {}
    }
    let owned = [
        "vjoy-device-id",
        "vjoy-input-id",
        "vjoy-input-type",
        "axis-mode",
        "axis-scaling",
        "button-inverted",
    ];
    let at = action
        .children
        .iter()
        .position(|n| is_property(n, &owned))
        .unwrap_or(0);
    action.children.retain(|n| !is_property(n, &owned));
    let at = at.min(action.children.len());
    let mut fresh = vec![
        actions::property("int", "vjoy-device-id", &device.to_string()),
        actions::property("int", "vjoy-input-id", &control.to_string()),
        actions::property("input_type", "vjoy-input-type", input_type.name()),
    ];
    match input_type {
        InputType::JoystickAxis => {
            fresh.push(actions::property("axis_mode", "axis-mode", &hidden.mode));
            fresh.push(actions::property("float", "axis-scaling", &hidden.scaling));
        }
        InputType::JoystickButton => fresh.push(actions::property(
            "bool",
            "button-inverted",
            &hidden.inverted,
        )),
        _ => {}
    }
    for (offset, property) in fresh.into_iter().enumerate() {
        action.children.insert(at + offset, Node::Element(property));
    }
}

/// Points the row's Map to vJoy at vJoy `vjoy_id`'s `kind` ("axis", "button", "hat")
/// number `control_id`.
///
/// # Errors
/// The row can't be edited, `kind` is none of the three, the binding is gone, or its action
/// is not a Map to vJoy.
pub fn change_vjoy_target(
    model: &mut ProfileModel,
    env: &dyn EditEnv,
    row: &RowRef,
    vjoy_id: i64,
    kind: &str,
    control_id: i64,
) -> Result<Undo, EditError> {
    check_editable(row, env)?;
    let Some(input_type) = kind_type(kind) else {
        return fail(format!(
            "A vJoy output is an axis, a button or a hat, not {}.",
            crate::py_repr::str_repr(kind)
        ));
    };
    let at = locate(model, env, row)?;
    let is_vjoy = model
        .action(&at.action)
        .is_some_and(|a| a.attribute("type") == Some(VJOY));
    if !is_vjoy {
        return fail("Change target\u{2026} is only for a Map to vJoy action.");
    }
    let mut record = Undo::new(
        UndoKind::Target,
        describe(row, Some(model), env),
        at.key.clone(),
    );
    record.action = at.action.clone();
    let mut settings = settings_of(
        model
            .action(&at.action)
            .ok_or_else(|| EditError("That action is no longer in the profile.".to_owned()))?,
    );
    record.before = Some(settings.clone());
    let key = (
        model.id(),
        at.action.clone(),
        model.object_generation(&at.action),
    );
    let mut hidden = locked(&HIDDEN).get(&key).cloned().unwrap_or_default();
    set_vjoy_target(&mut settings, vjoy_id, input_type, control_id, &mut hidden);
    model
        .set_box_settings(&at.action, &settings)
        .map_err(|refused| EditError(refused.to_string()))?;
    locked(&HIDDEN).insert(key, hidden);
    changed(model, env);
    Ok(record)
}

/// Puts the edit back exactly: a removal puts the input back with its starts and boxes as they
/// were (`put_input`), a change puts the box's settings back. Each record undoes once.
///
/// # Errors
/// The record was already undone, the profile runs, or the place it came from is gone.
pub fn undo(
    model: &mut ProfileModel,
    env: &dyn EditEnv,
    record: &mut Undo,
) -> Result<(), EditError> {
    if record.done {
        return fail("That change was already undone.");
    }
    if env.editing_locked() {
        return fail("The profile is running: stop it to undo.");
    }
    match record.kind {
        UndoKind::Target => {
            if let Some(before) = record.before.clone() {
                model
                    .set_box_settings(&record.action, &before)
                    .map_err(|refused| EditError(refused.to_string()))?;
            }
        }
        UndoKind::RemoveBinding | UndoKind::RemoveAction => {
            model
                .put_input(&record.key, record.before_input.as_ref(), false)
                .map_err(|e| model_error(&e))?;
        }
    }
    record.done = true;
    changed(model, env);
    Ok(())
}

#[cfg(test)]
mod tests;
