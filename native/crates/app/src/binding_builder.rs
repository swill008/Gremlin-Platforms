// SPDX-License-Identifier: GPL-3.0-only

//! The one maker of a new binding in the open profile (15 S9, S10; 13, control API batch 1):
//! the plugin Applier (`plugin_host::apply`) and the control API's `bindings.add`
//! (`shell::data_calls`) both build through [`build`], the same calls the Auto Mapping Tool
//! makes (`add_binding`, the behaviour and virtual button, `create_action`, the properties,
//! `insert_action`, the root's properties). It only edits the model it is lent; the caller
//! holds the profile's lock, checks the refusals first, keeps the Undo step and announces.
//!
//! The refusal sentences every writer of the open profile shows are here too, so the plugin
//! window and the API say the same words.

use gremlin_core::action_write::{first_property, property_node};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::{CreateEnv, InputKey, ItemRef, ProfileModel};
use gremlin_core::profile_xml::{Element, Node};

pub(crate) const RUNNING: &str =
    "The profile is running. Stop it first: nothing in it can change while it runs.";
pub(crate) const PANE_OPEN: &str =
    "The action editor has changes not applied yet. Apply or discard them first.";
pub(crate) const PANE_ON_INPUT: &str =
    "This control's actions are open in the action editor. Close it first.";
pub(crate) const NO_PROFILE: &str = "No profile is open.";

/// One action of a new binding: its type, what `create_action` reads, and what is written
/// into it once made.
pub(crate) struct NewAction<'a> {
    pub tag: String,
    pub env: CreateEnv,
    pub fill: Box<dyn FnOnce(&mut Element) + 'a>,
}

/// A new binding of one input.
pub(crate) struct NewBinding<'a> {
    pub key: InputKey,
    /// The binding's behaviour (a hat direction or an axis end works as a button).
    pub behavior: InputType,
    pub virtual_button: Option<Element>,
    /// The input's other bindings go first (the plugin's "replace", 15 S18).
    pub replace: bool,
    pub actions: Vec<NewAction<'a>>,
    /// The root's Note ("" for none).
    pub note: String,
    /// More root properties: (name, type, text).
    pub root_properties: Vec<(String, String, String)>,
}

/// What [`build`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Built {
    pub root: String,
    /// The binding's place in its input.
    pub index: usize,
    /// The made actions' ids, in the request's order.
    pub actions: Vec<String>,
}

/// Makes the binding in the model (the profile's lock is held by the caller). On an error
/// the caller puts the input back as it was (`put_input` of its snapshot): half a binding
/// is never left behind.
pub(crate) fn build(model: &mut ProfileModel, binding: NewBinding<'_>) -> Result<Built, String> {
    let key = &binding.key;
    if binding.replace {
        let roots: Vec<String> = model
            .input(key)
            .map(|i| i.bindings.iter().map(|b| b.root_action.clone()).collect())
            .unwrap_or_default();
        for index in (0..roots.len()).rev() {
            model
                .remove_binding(key, index)
                .map_err(|e| e.to_string())?;
        }
        model.release(&roots);
    }
    let root = model.add_binding(key);
    if root.is_empty() {
        return Err(RUNNING.to_owned());
    }
    let index = model
        .input(key)
        .map_or(0, |i| i.bindings.len().saturating_sub(1));
    if binding.behavior != key.input_type {
        model
            .set_behavior(key, index, binding.behavior)
            .map_err(|e| e.to_string())?;
    }
    if let Some(vb) = binding.virtual_button {
        model
            .set_virtual_button(key, index, vb)
            .map_err(|e| e.to_string())?;
    }
    let item = ItemRef::Input(key.clone());
    let mut made = Vec::new();
    for action in binding.actions {
        let id = model
            .create_action(
                &action.tag,
                binding.behavior,
                Some(&item),
                false,
                &action.env,
            )
            .ok_or_else(|| format!("{} could not be made.", action_title(&action.tag)))?;
        model.edit_action_unnoted(&id, action.fill);
        model
            .insert_action(&root, "actions", None, &id)
            .map_err(|e| e.to_string())?;
        made.push(id);
    }
    let note = binding.note;
    let more = binding.root_properties;
    model.edit_action(&root, |a| {
        if !note.is_empty() {
            set_property(a, "action-label", "string", &note);
        }
        for (name, kind, text) in &more {
            set_property(a, name, kind, text);
        }
    });
    Ok(Built {
        root,
        index,
        actions: made,
    })
}

/// "Map to Keyboard" for "map-to-keyboard" (the plugin table's name, else the tag).
pub(crate) fn action_title(tag: &str) -> String {
    gremlin_actions::plugin_table::PLUGINS
        .iter()
        .find(|(t, _, _)| *t == tag)
        .map_or_else(|| tag.to_owned(), |(_, name, _)| (*name).to_owned())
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

/// Python's spelling of a bool in a profile.
pub(crate) fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}
