// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the check of each converted file (16 S292): read again, it has the same
//! controls, each binding with the same Treat as, virtual button and Note, reaching the same
//! actions (the same kinds with the same settings), outputs included. A copy made for a place
//! (16 S307) has the settings of its original, so copies count once. A binding that reached
//! nothing is not written in the new layout (04 S68) and is not compared.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::old_reader::{self, OldLibrary, REFERENCE, ROOT};
use crate::flow::{self, FlowGraph};
use crate::profile_model::actions::et_tostring;
use crate::profile_xml::{self, parse_element, Element, Profile};

/// A control: device, input type, input id, mode.
type Control = (String, String, String, String);

/// One binding as both layouts see it.
#[derive(Debug, PartialEq, Eq)]
struct BindingMeaning {
    behavior: String,
    virtual_button: String,
    note: String,
    /// Every action it reaches: kind and settings.
    reaches: BTreeSet<(String, String)>,
}

type Meaning = BTreeMap<Control, Vec<BindingMeaning>>;

/// Settings text with no id and, for a Chain, no `steps` (the new layout's form of its lists).
fn settings_text(kind: &str, mut settings: Element) -> String {
    settings.attributes.retain(|(name, _)| name != "id");
    if kind == "chain" {
        settings.children.retain(|node| match node {
            crate::profile_xml::Node::Element(e) => {
                !(e.tag == "property"
                    && e.child("name").and_then(Element::text).as_deref() == Some("steps"))
            }
            crate::profile_xml::Node::Text(_) => true,
        });
    }
    et_tostring(&settings)
}

fn text_of(element: Option<&Element>) -> String {
    element.map(et_tostring).unwrap_or_default()
}

fn control_of(input: &Element) -> Control {
    let text = |tag: &str| input.child(tag).and_then(Element::text).unwrap_or_default();
    (
        text("device-id"),
        text("input-type"),
        text("input-id"),
        text("mode"),
    )
}

/// What the old document means.
fn old_meaning(root: &Element) -> Meaning {
    let library = OldLibrary::new(old_reader::library_actions(root));
    let mut out = Meaning::new();
    for input in old_reader::inputs_of(root) {
        let control = control_of(input);
        let needs_virtual_button = matches!(control.1.as_str(), "axis" | "hat");
        for old in old_reader::bindings_of(input) {
            let Some(root_action) = library.get(&old.root) else {
                continue;
            };
            let is_root = old_reader::kind_of(root_action) == ROOT;
            let first: Vec<String> = if is_root {
                old_reader::lists_of(root_action)
                    .into_iter()
                    .flat_map(|l| l.ids)
                    .collect()
            } else {
                vec![old.root.clone()]
            };
            let mut reaches = BTreeSet::new();
            let mut seen = HashSet::new();
            let mut pending = first;
            while let Some(id) = pending.pop() {
                let Some(action) = library.get(&id) else {
                    continue;
                };
                let kind = old_reader::kind_of(action);
                if kind == REFERENCE || !seen.insert(old_reader::key(&id)) {
                    continue;
                }
                reaches.insert((
                    kind.to_owned(),
                    settings_text(kind, old_reader::settings_of_old(action)),
                ));
                pending.extend(old_reader::lists_of(action).into_iter().flat_map(|l| l.ids));
            }
            if reaches.is_empty() {
                continue;
            }
            let virtual_button = if needs_virtual_button && old.behavior == "button" {
                text_of(old.virtual_button.as_ref())
            } else {
                String::new()
            };
            let note = if is_root {
                old_reader::property_value(root_action, "action-label").unwrap_or_default()
            } else {
                String::new()
            };
            out.entry(control.clone())
                .or_default()
                .push(BindingMeaning {
                    behavior: old.behavior,
                    virtual_button,
                    note,
                    reaches,
                });
        }
    }
    out
}

/// What the converted profile means.
fn new_meaning(profile: &Profile) -> Meaning {
    let graph = FlowGraph::of(profile);
    let mut out = Meaning::new();
    for input in &profile.inputs {
        let control = (
            input.device_id.clone(),
            input.input_type.clone(),
            input.input_id.clone(),
            input.mode.clone(),
        );
        for binding in &input.bindings {
            let reaches: BTreeSet<(String, String)> = graph
                .reach(&[binding.id.as_str()])
                .iter()
                .filter_map(|id| profile.action(id))
                .map(|action| {
                    let kind = action.attribute("type").unwrap_or_default().to_owned();
                    let settings = settings_text(&kind, flow::settings_of(action));
                    (kind, settings)
                })
                .collect();
            if reaches.is_empty() {
                continue;
            }
            out.entry(control.clone())
                .or_default()
                .push(BindingMeaning {
                    behavior: binding.behavior.clone(),
                    virtual_button: text_of(binding.virtual_button.as_ref()),
                    note: binding.note.clone(),
                    reaches,
                });
        }
    }
    out
}

/// The first difference, in plain words.
fn compare(old: &Meaning, new: &Meaning) -> Result<(), String> {
    for (control, bindings) in old {
        let (_, kind, id, mode) = control;
        let Some(converted) = new.get(control) else {
            return Err(format!(
                "The {kind} {id} in mode {mode} lost its bindings in the update."
            ));
        };
        if converted.len() != bindings.len() {
            return Err(format!(
                "The {kind} {id} in mode {mode} has {} bindings after the update, not {}.",
                converted.len(),
                bindings.len()
            ));
        }
        for (n, (before, after)) in bindings.iter().zip(converted).enumerate() {
            if before.behavior != after.behavior || before.virtual_button != after.virtual_button {
                return Err(format!(
                    "Binding {} of the {kind} {id} in mode {mode} lost its Treat as setting.",
                    n + 1
                ));
            }
            if before.note != after.note {
                return Err(format!(
                    "Binding {} of the {kind} {id} in mode {mode} lost its label.",
                    n + 1
                ));
            }
            if before.reaches != after.reaches {
                return Err(format!(
                    "Binding {} of the {kind} {id} in mode {mode} doesn't reach the same actions \
                     and outputs after the update.",
                    n + 1
                ));
            }
        }
    }
    if let Some((_, kind, id, mode)) = new.keys().find(|c| !old.contains_key(*c)) {
        return Err(format!(
            "The {kind} {id} in mode {mode} has a binding after the update that it didn't have."
        ));
    }
    Ok(())
}

/// ONE-TIME (OT-8): Ok when the converted profile `new` means what the old `old` meant (16 S292),
/// else the first difference in plain words. `new` is read with the version 17 reader.
pub fn same_meaning(old: &str, new: &str) -> Result<(), String> {
    let old_root = parse_element(old).map_err(|e| e.to_string())?;
    let profile = profile_xml::read(new).map_err(|e| e.to_string())?;
    compare(&old_meaning(&old_root), &new_meaning(&profile))
}

/// [`same_meaning`] of two documents held as elements (a pack's blocks put together).
pub(super) fn same_meaning_roots(old: &Element, new: &Element) -> Result<(), String> {
    let mut new = new.clone();
    new.set_attribute("version", &profile_xml::CURRENT_VERSION.to_string());
    let profile = profile_xml::read(&et_tostring(&new)).map_err(|e| e.to_string())?;
    compare(&old_meaning(old), &new_meaning(&profile))
}
