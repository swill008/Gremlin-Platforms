// SPDX-License-Identifier: GPL-3.0-only

//! Fixing a binding from Search (01 S195, D-01-SEARCH-FIX-BINDING): remove it, or point a
//! Map to vJoy at another vJoy output, on the open profile directly, so it works for a
//! device that isn't plugged in and has no card. Python `gremlin/binding_edit.py`.
//!
//! Each edit is noted as an unsaved change and announced ([`EditEnv::actions_changed`],
//! Python's `actionsChanged` signal), and returns an [`Undo`] that puts it back exactly.
//! Data only: nothing here touches a device or a driver. What lives outside the profile
//! (the run lock, device names from other sources, input names, what an action points at)
//! comes through [`EditEnv`]. Python's History is not written by these edits (Python's
//! `binding_edit` makes no History note), so there is no History hook.
//!
//! A [`RowRef`] is a Search result row; actions are found by their id in the profile's
//! library (Python holds the action objects, which the library's ids stand for).
//!
//! Python keeps action objects, the library keeps ids and data. Two things Python's objects
//! do are kept here by small registries, per profile: an action released from the library
//! stays editable (an Undo of a removed action can reach its parent after the parent's
//! binding was removed), and a Map to vJoy keeps the settings of a type it was changed away
//! from (a button's "inverted" survives a trip through an axis). Both live as long as the
//! program runs, as the Python objects live as long as a record holds them. Both are keyed by
//! the model's object generation of the action, so an action replaced by another object (a
//! History restore, an import, a different-type replace) starts with nothing.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{LazyLock, Mutex};

use crate::event::InputType;
use crate::profile_model::{actions, normalize_uuid, InputKey, ProfileModel};
use crate::profile_xml::{Binding, Element, Node};

const ROOT: &str = "root";
const VJOY: &str = "map-to-vjoy";

/// What a reference points at, each part as text (Python `Reference.target`).
pub type Target = Vec<String>;

/// An input's number as a Search row holds it (Python `id_key`): a joystick number, a key
/// as (scan code, extended), or anything else (text that is not a number).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputId {
    Number(i64),
    Key { scan: i64, extended: bool },
    Other(String),
}

impl InputId {
    /// Python `id_key(str)`: text that reads as a number is the number.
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
    /// Python `str(id)`.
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

/// The edit can't be made; the text says why, for the user (Python `EditError`).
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
    /// Python `binding_summary.editing_locked()`: nothing is edited while the profile runs.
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
            crate::health::action_name(tag)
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

/// A Search result row, or any object with its fields (Python `row_ref`).
#[derive(Debug, Clone, Default)]
pub struct RowRef {
    pub device_guid: String,
    pub mode: String,
    /// The mode the binding is defined in, for an inherited row.
    pub inherited_from: String,
    pub input_type: Option<InputType>,
    pub input_id: InputId,
    pub binding_index: usize,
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
    /// Python's `kind` text.
    pub fn name(&self) -> &'static str {
        match self {
            Self::RemoveAction => "remove-action",
            Self::RemoveBinding => "remove-binding",
            Self::Target => "target",
        }
    }
}

/// Python `Undo`.
#[derive(Debug, Clone)]
pub struct Undo {
    pub kind: UndoKind,
    /// `describe()` of the edited binding.
    pub text: String,
    key: InputKey,
    binding: Option<Binding>,
    parent: String,
    selector: String,
    index: usize,
    /// The removed action, or the Map to vJoy that was changed.
    pub action: String,
    /// Library entries the removal released, and the library's order before.
    released: Vec<Element>,
    copied: HashMap<String, String>,
    order: Vec<String>,
    /// The Map to vJoy as it was before the change.
    before: Option<Element>,
    pub done: bool,
}

impl Undo {
    fn new(kind: UndoKind, text: String, key: InputKey) -> Self {
        Self {
            kind,
            text,
            key,
            binding: None,
            parent: String::new(),
            selector: String::new(),
            index: 0,
            action: String::new(),
            released: Vec::new(),
            copied: HashMap::new(),
            order: Vec::new(),
            before: None,
            done: false,
        }
    }
}

// --- what Python's objects keep ----------------------------------------------------

/// Actions released from a profile's library, as the last record that released them saw
/// them, by (profile id, action id, object generation); an Undo edits them, and the restore puts them back.
type ObjectKey = (u64, String, u64);

static DETACHED: LazyLock<Mutex<HashMap<ObjectKey, Element>>> = LazyLock::new(Mutex::default);

/// The settings of each type a Map to vJoy was changed away from, by (profile id, action id,
/// object generation): an action replaced by another object starts from the defaults.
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

/// The ids and containers directly inside an action: `(child id, its container's tag)`, in
/// the order Python's `get_actions()` lists them.
fn children_of(action: &Element) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for container in action.elements() {
        if container.tag == "property" || !actions::is_container(container) {
            continue;
        }
        for entry in container.elements() {
            if let Some(text) = entry.text() {
                out.push((text.trim().to_owned(), container.tag.clone()));
            }
        }
    }
    out
}

/// One action found by the walk: `(id, parent id, its container, path)`.
type Found = (String, Option<String>, String, Vec<String>);

/// Every action and everything inside it, depth first, as `gremlin.usages` walks (the
/// root's name is not in its children's paths).
struct Walk<'a> {
    model: &'a ProfileModel,
    env: &'a dyn EditEnv,
    seen: HashSet<String>,
    out: Vec<Found>,
}

impl Walk<'_> {
    fn visit(&mut self, id: &str, parent: Option<&str>, selector: &str, above: &[String]) {
        let Some(action) = self.model.action(id) else {
            return;
        };
        if !self.seen.insert(id.to_owned()) {
            return;
        }
        let mut here = above.to_vec();
        here.push(self.env.action_label(action));
        self.out.push((
            id.to_owned(),
            parent.map(str::to_owned),
            selector.to_owned(),
            here.clone(),
        ));
        let below: &[String] = if action.attribute("type") == Some(ROOT) {
            above
        } else {
            &here
        };
        for (child, sel) in children_of(action) {
            self.visit(&child, Some(id), &sel, below);
        }
    }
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

/// What `_locate` found: the input, the binding's index and its root, the action, its
/// parent (None: the action is the root) and the parent's container.
struct Located {
    key: InputKey,
    index: usize,
    binding: Binding,
    action: String,
    parent: Option<String>,
    selector: String,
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
    let Some(binding) = input.bindings.get(row.binding_index) else {
        return Err(gone());
    };
    let mut walker = Walk {
        model,
        env,
        seen: HashSet::new(),
        out: Vec::new(),
    };
    walker.visit(&binding.root_action, None, "", &[]);
    let all = walker.out;
    let found: Vec<&Found> = all
        .iter()
        .filter(|(id, _, _, here)| {
            let tag = model
                .action(id)
                .and_then(|a| a.attribute("type"))
                .unwrap_or_default();
            tag == row.action_tag && (row.path.is_empty() || *here == row.path)
        })
        .collect();
    if found.is_empty() {
        return Err(gone());
    }
    let exact = found.iter().find(|(id, _, _, _)| {
        let Some(action) = model.action(id) else {
            return false;
        };
        (!row.target_keys.is_empty() && env.targets(action) == row.target_keys)
            || (!row.file.is_empty() && file_of(action).as_deref() == Some(row.file.as_str()))
    });
    let (id, parent, selector, _) = exact.copied().unwrap_or(found[0]);
    Ok(Located {
        key,
        index: row.binding_index,
        binding: binding.clone(),
        action: id.clone(),
        parent: parent.clone(),
        selector: selector.clone(),
    })
}

// --- names ------------------------------------------------------------------------

/// A UUID as Python's `uuid.UUID(text)` reads it, in `str()` form; None when it isn't one.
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
        return name;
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
        let name = find();
        let name = name.trim();
        if !name.is_empty() {
            return name.to_owned();
        }
    }
    crate::modules::UNNAMED_DEVICE.to_owned()
}

/// 'the Map to vJoy binding from Z Axis of HID Remapper 2DGG (Default mode)', for the
/// Remove question and the Undo text.
pub fn describe(row: &RowRef, model: Option<&ProfileModel>, env: &dyn EditEnv) -> String {
    let action = [
        row.action_name.as_str(),
        row.path.last().map_or("", String::as_str),
        row.action_tag.as_str(),
    ]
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

/// `library.release(roots)`, noting what left and the order before, so undo puts each entry
/// back in its place.
fn release(model: &mut ProfileModel, roots: &[String], record: &mut Undo) {
    let id_of = |e: &Element| e.attribute("id").unwrap_or_default().to_owned();
    let before = model.entries();
    record.order = before.iter().map(id_of).collect();
    let copied = model.copy_marks();
    model.release(roots);
    let after: HashSet<String> = model.entries().iter().map(id_of).collect();
    record.released = before
        .into_iter()
        .filter(|e| !after.contains(&id_of(e)))
        .collect();
    let gone: HashSet<String> = record.released.iter().map(id_of).collect();
    let mut detached = locked(&DETACHED);
    for e in &record.released {
        let id = id_of(e);
        detached.insert(
            (model.id(), id.clone(), model.object_generation(&id)),
            e.clone(),
        );
    }
    drop(detached);
    record.copied = copied
        .into_iter()
        .filter(|(k, _)| gone.contains(k))
        .collect();
}

fn restore_library(model: &mut ProfileModel, record: &Undo) {
    let mut detached = locked(&DETACHED);
    let released: Vec<Element> = record
        .released
        .iter()
        .map(|e| {
            let id = e.attribute("id").unwrap_or_default().to_owned();
            detached
                .remove(&(model.id(), id.clone(), model.object_generation(&id)))
                .unwrap_or_else(|| e.clone())
        })
        .collect();
    drop(detached);
    model.put_back(&released, &record.order);
    model.put_copy_marks(record.copied.clone());
}

/// Removes the row's action from its input and mode; when it is the binding's only action
/// (or the row is the binding itself), the whole binding goes, as the Device Bindings
/// page's delete does.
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
    let root = at.binding.root_action.clone();
    let only_child = || {
        model.action(&root).is_some_and(|r| {
            let kids = children_of(r);
            kids.len() == 1 && kids[0].0 == at.action
        })
    };
    let whole = match &at.parent {
        None => true,
        Some(parent) => *parent == root && only_child(),
    };
    let record = if whole {
        let mut record = Undo::new(UndoKind::RemoveBinding, text, at.key.clone());
        record.index = at.index;
        record.binding = Some(at.binding.clone());
        model
            .remove_binding(&at.key, at.index)
            .map_err(|e| model_error(&e))?;
        release(model, std::slice::from_ref(&root), &mut record);
        record
    } else {
        let parent = at.parent.clone().unwrap_or_default();
        let mut record = Undo::new(UndoKind::RemoveAction, text, at.key.clone());
        let container = model.container(&parent, &at.selector).unwrap_or_default();
        let index = container
            .iter()
            .position(|id| *id == at.action)
            .unwrap_or_default();
        record.parent = parent.clone();
        record.selector = at.selector.clone();
        record.index = index;
        record.action = at.action.clone();
        model
            .remove_action(&parent, &at.selector, index)
            .map_err(|e| model_error(&e))?;
        release(model, std::slice::from_ref(&at.action), &mut record);
        record
    };
    changed(model, env);
    Ok(record)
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
    record.before = model.action(&at.action).cloned();
    model.edit_action(&at.action, |action| set_property_text(action, name, path));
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

/// Writes the three Map to vJoy values and the settings of the new type as Python's
/// `_to_xml` does: device, input, type, then an axis' mode and scaling or a button's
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
    record.before = model.action(&at.action).cloned();
    let key = (
        model.id(),
        at.action.clone(),
        model.object_generation(&at.action),
    );
    let mut hidden = locked(&HIDDEN).get(&key).cloned().unwrap_or_default();
    model.edit_action(&at.action, |action| {
        set_vjoy_target(action, vjoy_id, input_type, control_id, &mut hidden);
    });
    locked(&HIDDEN).insert(key, hidden);
    changed(model, env);
    Ok(record)
}

/// `parent.insert_action(child, selector, Prepend, index)` on an action held outside the
/// library (the end when `index` is past the container's last entry).
fn insert_entry(
    parent: &mut Element,
    selector: &str,
    index: usize,
    child: &str,
) -> Result<(), EditError> {
    let Some(container) = actions::container_mut(parent, selector) else {
        return fail(format!("no container '{selector}'"));
    };
    let places: Vec<usize> = container
        .children
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n, Node::Element(_)))
        .map(|(i, _)| i)
        .collect();
    let at = places
        .get(index)
        .copied()
        .unwrap_or(container.children.len());
    container
        .children
        .insert(at, Node::Element(Element::with_text("action-id", child)));
    container.children.retain(|n| matches!(n, Node::Element(_)));
    Ok(())
}

/// Puts the edit back exactly: the same actions (same ids) in the same places, the library
/// in its order. Each record undoes once.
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
                model.edit_action(&record.action, |action| *action = before);
            }
        }
        UndoKind::RemoveBinding => {
            if let Some(binding) = record.binding.clone() {
                model
                    .insert_binding(&record.key, record.index, binding)
                    .map_err(|e| model_error(&e))?;
            }
            restore_library(model, record);
        }
        UndoKind::RemoveAction => {
            if let Some(len) = model
                .container(&record.parent, &record.selector)
                .map(|c| c.len())
            {
                restore_library(model, record);
                let at = record.index.min(len);
                let place = (at < len).then_some(at);
                model
                    .insert_action(&record.parent, &record.selector, place, &record.action)
                    .map_err(|e| model_error(&e))?;
            } else {
                // The parent's binding was removed since: Python edits the parent where it
                // is held; here that is the detached copy.
                let key = (
                    model.id(),
                    record.parent.clone(),
                    model.object_generation(&record.parent),
                );
                let mut detached = locked(&DETACHED);
                let Some(parent) = detached.get_mut(&key) else {
                    return fail(format!(
                        "{}: no container '{}'",
                        record.parent, record.selector
                    ));
                };
                insert_entry(parent, &record.selector, record.index, &record.action)?;
                drop(detached);
                restore_library(model, record);
            }
        }
    }
    record.done = true;
    changed(model, env);
    Ok(())
}

#[cfg(test)]
mod tests;
