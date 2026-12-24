// SPDX-License-Identifier: GPL-3.0-only

//! The one maker of a new binding in the open profile (15 S9, S10; 13 S72, S187): the plugin
//! Applier (`plugin_host::apply`) and the control API's `bindings.add` and `bindings.connect`
//! (`shell::data_calls`) all build through [`build`] and [`fill_box`], over the model's own
//! edits (3.5): a start (`add_start`, Treat as, its virtual button, its Note and the plugin's
//! link as its `plugin-command`), then one box per action connected from the start's point
//! (`add_box_after`), given its own start ([`NewBoxes`], L5: 05 S115, S120) and then its
//! settings, written through `set_box_settings`. It only edits the
//! model it is lent; the caller holds the profile's lock, checks the refusals first, captures
//! the change for its own Undo (`capture_change`) and announces.
//!
//! The refusal sentences every writer of the open profile shows are here too, so the plugin
//! window and the API say the same words, and the one fact both refuse on: a settings dialog
//! with edits not applied ([`settings_have_edits`], 13 S58 (4), S68; 15 PLG-PANE-CHECK).

use gremlin_core::action_write::{first_property, property_node};
use gremlin_core::event::InputType;
use gremlin_core::flow::{self, BoxId, OUT};
use gremlin_core::profile_model::{CreateEnv, InputKey, ProfileModel, Refusal};
use gremlin_core::profile_xml::{py_bool, Element, Node};

pub(crate) const RUNNING: &str =
    "The profile is running. Stop it first: nothing in it can change while it runs.";
pub(crate) const PANE_OPEN: &str =
    "The action editor has changes not applied yet. Apply or discard them first.";
pub(crate) const NO_PROFILE: &str = "No profile is open.";

/// A settings dialog of the Binding Flow Editor holds edits not applied: a box's (its draft,
/// 05 S21) or the control box's (USER 1 a, read through the editor's env slot, EDBACK's
/// `FlowEditorEnv::control_box_has_edits`). Read inside the lend the caller already holds.
pub(crate) fn settings_have_edits(model: &ProfileModel) -> bool {
    model.box_drafts_have_edits()
        || gremlin_ui::backends::flow_editor::env().is_some_and(|e| e.control_box_has_edits())
}

/// What a new box needs from the program (addendum L5, one way for every adder): what its
/// template reads, asked before the profile's lock (R7), and its own start (a Map to vJoy's
/// free output, 05 S115; a Merge Axis' "<name> N", 05 S120), made inside the same change right
/// after the box and before the caller's settings, so a setting the caller gives wins.
pub(crate) trait NewBoxes: Send + Sync {
    fn env(&self, kind: &str, input: InputType) -> CreateEnv;
    fn start(&self, model: &mut ProfileModel, box_id: &str);
}

/// The program's: the installed editor backend's `new_box_env` and `start_new_box`; with none
/// installed, `CreateEnv::default()` and no start.
pub(crate) struct ProgramBoxes;

impl NewBoxes for ProgramBoxes {
    fn env(&self, kind: &str, input: InputType) -> CreateEnv {
        gremlin_ui::action_editor_backend::installed()
            .map_or_else(CreateEnv::default, |b| b.new_box_env(kind, input))
    }

    fn start(&self, model: &mut ProfileModel, box_id: &str) {
        if let Some(backend) = gremlin_ui::action_editor_backend::installed() {
            backend.start_new_box(model, box_id);
        }
    }
}

/// One box of a new binding: its kind, what its template reads (`NewBoxes::env`, asked before
/// the lend), and what is written into its settings once made and started.
pub(crate) struct NewAction<'a> {
    pub tag: String,
    pub env: CreateEnv,
    pub fill: Box<dyn FnOnce(&mut Element) + 'a>,
}

/// A new binding of one input.
pub(crate) struct NewBinding<'a> {
    pub key: InputKey,
    /// Treat as (a hat direction or an axis end works as a button).
    pub behavior: InputType,
    /// The virtual button the request names (a hat direction); None keeps the one `add_start`
    /// gives for its Treat as.
    pub virtual_button: Option<Element>,
    /// The input's other bindings go first (the plugin's "replace", 15 S18).
    pub replace: bool,
    /// The boxes, each connected from the start in this order.
    pub actions: Vec<NewAction<'a>>,
    /// The start's Note ("" for none).
    pub note: String,
    /// The plugin command it is made from, `<plugin id>:<command id>` (15 S10, 3.1).
    pub plugin_command: Option<String>,
}

/// What [`build`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Built {
    /// The binding's id: its start.
    pub start: BoxId,
    /// The start's place among its input's starts, from 0.
    pub index: usize,
    /// The boxes made, in the request's order.
    pub boxes: Vec<BoxId>,
}

/// Makes the binding in the model (the profile's lock is held by the caller); each box gets its
/// own start from `boxes` before its settings are written. On a refusal the caller plays its
/// captured change back: half a binding is never left behind.
pub(crate) fn build(
    model: &mut ProfileModel,
    binding: NewBinding<'_>,
    boxes: &dyn NewBoxes,
) -> Result<Built, Refusal> {
    let key = &binding.key;
    if binding.replace {
        for start in model.starts_of(key) {
            model.remove_start(&start)?;
        }
    }
    let start = model.add_start(key, binding.behavior)?;
    if binding.virtual_button.is_some() {
        model.set_virtual_button(&start, binding.virtual_button)?;
    }
    if !binding.note.is_empty() {
        model.set_note(&start, &binding.note)?;
    }
    if let Some(link) = &binding.plugin_command {
        model.set_plugin_command(&start, Some(link.as_str()))?;
    }
    let index = model.starts_of(key).len().saturating_sub(1);
    let mut made = Vec::new();
    for action in binding.actions {
        let (id, _) = model.add_box_after(&start, OUT, &action.tag, &action.env)?;
        boxes.start(model, &id);
        fill_box(model, &id, action.fill)?;
        made.push(id);
    }
    Ok(Built {
        start,
        index,
        boxes: made,
    })
}

/// Writes into a box's settings through the model's one settings edit, so its place,
/// connections and lane stay (`set_box_settings`).
pub(crate) fn fill_box<T>(
    model: &mut ProfileModel,
    id: &str,
    fill: impl FnOnce(&mut Element) -> T,
) -> Result<T, Refusal> {
    let Some(element) = model.action(id) else {
        return Err(Refusal(format!("The box {id} isn't in the profile.")));
    };
    let mut settings = flow::settings_of(element);
    let out = fill(&mut settings);
    model.set_box_settings(id, &settings)?;
    Ok(out)
}

/// Map to Keyboard's keys, modifiers first as given: one `<input>` per key.
pub(crate) fn write_keys(action: &mut Element, keys: &[(u16, bool)]) {
    for (at, (scan, extended)) in keys.iter().enumerate() {
        let mut input = Element::new("input");
        input.children.push(Node::Element(property_node(
            "int",
            "scan-code",
            &scan.to_string(),
        )));
        input.children.push(Node::Element(property_node(
            "bool",
            "is-extended",
            py_bool(*extended),
        )));
        action.children.insert(at, Node::Element(input));
    }
}

/// Puts `text` into the property `name` (made with its type when missing).
pub(crate) fn set_property(action: &mut Element, name: &str, xml_type: &str, text: &str) {
    for node in &mut action.children {
        let Node::Element(p) = node else { continue };
        if p.tag != "property" || p.child("name").and_then(Element::text).as_deref() != Some(name) {
            continue;
        }
        for inner in &mut p.children {
            if let Node::Element(v) = inner {
                if v.tag == "value" {
                    v.set_text(text);
                    return;
                }
            }
        }
        p.children
            .push(Node::Element(Element::with_text("value", text)));
        return;
    }
    action
        .children
        .push(Node::Element(property_node(xml_type, name, text)));
}

/// Takes the property `name` away.
pub(crate) fn drop_property(action: &mut Element, name: &str) {
    action.children.retain(|node| match node {
        Node::Element(p) => {
            p.tag != "property" || p.child("name").and_then(Element::text).as_deref() != Some(name)
        }
        Node::Text(_) => true,
    });
}

/// A property's text, None when it isn't there.
pub(crate) fn property_text(action: &Element, name: &str) -> Option<String> {
    first_property(action, name)
        .and_then(|p| p.child("value"))
        .map(|v| v.text().unwrap_or_default())
}
