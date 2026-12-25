// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the check of each converted file (16 S292, S314): read again, it has the
//! same controls, each with its name and OSC uid, each binding with the same Treat as, virtual
//! button, Note and plugin command, and from each binding the same boxes in the same places:
//! each point's list in its order, every place's box counted by itself (box review E-1, E-5,
//! E-6). A box that keeps a memory, or holds one, is in one place only, as each place had its
//! own memory before (16 S307). The actions no binding reached are kept as boxes nothing reaches
//! (box review E-4), compared the same way. A binding that reached nothing is not written in the
//! new layout (04 S68) and is not compared.
//!
//! The old lists handed one value along (05 S152): the actions after a Response Curve, an Axis
//! Sensitivity or a Merge Axis in a list got the changed value, so in the new layout they follow
//! its out point, after its own connections; the old side is read that way here. A Condition or
//! a Chain holding one handed the changed value on too: the actions after it are read as the end
//! of each of its branches or steps, and a Smart Toggle, Tempo or Double Tap that handed it on
//! only now and then can't be shown the same (`carry`, 16 S314, S296).

use std::collections::{BTreeMap, HashMap};

use super::carry;
use super::old_reader::{self, OldLibrary, CHANGED_THE_VALUE, REFERENCE, ROOT};
use crate::action_registry;
use crate::flow::{self, FlowGraph, OUT};
use crate::profile_model::actions::et_tostring;
use crate::profile_xml::{self, parse_element, Element, Profile};

/// A control: device, input type, input id, mode.
type Control = (String, String, String, String);

const HOLDS_ITSELF: &str = "An action holds itself, so this file can't be checked.";

/// One box at one place: its kind and settings, and on each point the boxes after it, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Placed {
    kind: String,
    settings: String,
    points: BTreeMap<String, Vec<Placed>>,
}

/// One binding as both layouts see it.
#[derive(Debug, PartialEq, Eq)]
struct BindingMeaning {
    behavior: String,
    virtual_button: String,
    note: String,
    plugin_command: Option<String>,
    /// The boxes after the start, in order, each place by itself.
    after: Vec<Placed>,
}

/// One control: the name and OSC uid of each of its written inputs, and its bindings.
#[derive(Debug, Default, PartialEq, Eq)]
struct InputMeaning {
    names: Vec<(String, Option<String>)>,
    bindings: Vec<BindingMeaning>,
}

#[derive(Debug, Default)]
struct Meaning {
    inputs: BTreeMap<Control, InputMeaning>,
    /// The boxes nothing reaches, each with what it holds, in file order.
    unreached: Vec<Placed>,
}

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

/// The name and OSC uid of an old input, as the converter reads them.
fn name_of(input: &Element) -> (String, Option<String>) {
    let text = |tag: &str| input.child(tag).and_then(Element::text);
    (
        text("action-name").unwrap_or_default(),
        text("osc-uid")
            .map(|u| u.trim().to_owned())
            .filter(|u| !u.is_empty()),
    )
}

/// An old list read as places: the actions after a value changer follow its out point, and the
/// actions after a Condition or a Chain holding one end each of its branches or steps. A Smart
/// Toggle, Tempo or Double Tap that handed a change on only now and then can't be shown (Err).
fn old_list(
    library: &OldLibrary<'_>,
    ids: &[String],
    behavior: &str,
    path: &mut Vec<String>,
) -> Result<Vec<Placed>, String> {
    let items: Vec<&Element> = ids
        .iter()
        .filter_map(|id| library.get(id))
        .filter(|a| old_reader::kind_of(a) != REFERENCE)
        .collect();
    let mut out = Vec::new();
    for (i, action) in items.iter().enumerate() {
        let rest: Vec<String> = items[i + 1..]
            .iter()
            .map(|a| a.attribute("id").unwrap_or_default().to_owned())
            .collect();
        if let Some(why) = carry::now_and_then(library, action, !rest.is_empty()) {
            return Err(why);
        }
        if let Some(why) = carry::chain_decides(library, action, behavior) {
            return Err(why);
        }
        let changes = CHANGED_THE_VALUE.contains(&old_reader::kind_of(action))
            || carry::carries(library, action);
        let carried = if changes { rest.as_slice() } else { &[] };
        out.push(old_place(library, action, carried, behavior, path)?);
        if !carried.is_empty() {
            break;
        }
    }
    Ok(out)
}

/// One old action at one place; `after` are the ids that follow its out point after its own (a
/// Condition's or a Chain's: that end each of its branches or steps).
fn old_place(
    library: &OldLibrary<'_>,
    action: &Element,
    after: &[String],
    behavior: &str,
    path: &mut Vec<String>,
) -> Result<Placed, String> {
    let kind = old_reader::kind_of(action).to_owned();
    let key = old_reader::key(action.attribute("id").unwrap_or_default());
    if path.contains(&key) {
        return Err(HOLDS_ITSELF.to_owned());
    }
    path.push(key);
    let branches = !after.is_empty() && carry::branched(&kind);
    let lists = if branches {
        carry::branches(action, after)
    } else {
        old_reader::lists_of(action)
    };
    let mut lists: Vec<(String, Vec<String>)> =
        lists.into_iter().map(|l| (l.point, l.ids)).collect();
    if !after.is_empty() && !branches {
        match lists.iter_mut().find(|(point, _)| point == OUT) {
            Some((_, ids)) => ids.extend_from_slice(after),
            None => lists.push((OUT.to_owned(), after.to_vec())),
        }
    }
    let mut points = BTreeMap::new();
    for (point, ids) in lists {
        let placed = old_list(library, &ids, behavior, path)?;
        if !placed.is_empty() {
            points.insert(point, placed);
        }
    }
    path.pop();
    Ok(Placed {
        settings: settings_text(&kind, old_reader::settings_of_old(action)),
        kind,
        points,
    })
}

/// What the old document means.
fn old_meaning(root: &Element) -> Result<Meaning, String> {
    let root = &old_reader::with_own_ids(root, &mut super::ids_from(""));
    let actions: Vec<&Element> = old_reader::library_actions(root).collect();
    let library = OldLibrary::new(actions.iter().copied());
    let mut out = Meaning::default();
    let mut bound = Vec::new();
    for input in old_reader::inputs_of(root) {
        let control = control_of(input);
        let needs_virtual_button = matches!(control.1.as_str(), "axis" | "hat");
        let mut written = false;
        for old in old_reader::bindings_of(input) {
            bound.push(old.root.clone());
            let Some(root_action) = library.get(&old.root) else {
                continue;
            };
            let is_root = old_reader::kind_of(root_action) == ROOT;
            let first: Vec<String> = if is_root {
                old_reader::lists_of(root_action)
                    .into_iter()
                    .filter(|l| l.point == OUT)
                    .flat_map(|l| l.ids)
                    .collect()
            } else {
                vec![old.root.clone()]
            };
            let after = old_list(&library, &first, &old.behavior, &mut Vec::new())?;
            if after.is_empty() {
                continue;
            }
            written = true;
            let virtual_button = if needs_virtual_button && old.behavior == "button" {
                text_of(old.virtual_button.as_ref())
            } else {
                String::new()
            };
            let note = if is_root {
                old_reader::root_note(root_action)
            } else {
                String::new()
            };
            out.inputs
                .entry(control.clone())
                .or_default()
                .bindings
                .push(BindingMeaning {
                    behavior: old.behavior,
                    virtual_button,
                    note,
                    plugin_command: old_reader::plugin_command(root_action),
                    after,
                });
        }
        if written {
            out.inputs
                .entry(control)
                .or_default()
                .names
                .push(name_of(input));
        }
    }
    let unreached = old_reader::unreached(&library, &actions, &bound);
    for head in unreached.heads {
        out.unreached
            .push(old_place(&library, head, &[], "", &mut Vec::new())?);
    }
    Ok(out)
}

/// Reads the converted profile's boxes as places, counting the places of each box.
struct NewWalk<'p> {
    profile: &'p Profile,
    graph: FlowGraph,
    places: HashMap<String, u32>,
    path: Vec<String>,
}

impl NewWalk<'_> {
    fn list(&mut self, from: &str, point: &str) -> Result<Vec<Placed>, String> {
        let to: Vec<String> = self
            .graph
            .out(from, point)
            .iter()
            .map(|c| c.to.clone())
            .collect();
        to.iter().map(|id| self.place(id)).collect()
    }

    fn place(&mut self, id: &str) -> Result<Placed, String> {
        if self.path.iter().any(|p| p == id) {
            return Err("A box holds itself after the update.".to_owned());
        }
        let Some(element) = self.profile.action(id) else {
            return Err("A connection leads to a box that isn't in the file.".to_owned());
        };
        *self.places.entry(id.to_owned()).or_default() += 1;
        let kind = element.attribute("type").unwrap_or_default().to_owned();
        let mut names: Vec<String> = Vec::new();
        for connection in flow::connections_of(element) {
            if !names.contains(&connection.point) {
                names.push(connection.point);
            }
        }
        self.path.push(id.to_owned());
        let mut points = BTreeMap::new();
        for point in names {
            let placed = self.list(id, &point)?;
            if !placed.is_empty() {
                points.insert(point, placed);
            }
        }
        self.path.pop();
        Ok(Placed {
            settings: settings_text(&kind, flow::settings_of(element)),
            kind,
            points,
        })
    }

    /// True when the box keeps a memory itself or holds one below it.
    fn holds_memory(&self, id: &str, seen: &mut Vec<String>) -> bool {
        if seen.iter().any(|s| s == id) {
            return false;
        }
        seen.push(id.to_owned());
        let own = self
            .graph
            .kind(id)
            .and_then(action_registry::get)
            .is_some_and(|d| d.keeps_memory);
        own || self
            .graph
            .outs(id)
            .iter()
            .any(|c| self.holds_memory(&c.to, seen))
    }
}

/// What the converted profile means; Err when a box that keeps a memory is in two places.
fn new_meaning(profile: &Profile) -> Result<Meaning, String> {
    let mut walk = NewWalk {
        profile,
        graph: FlowGraph::of(profile),
        places: HashMap::new(),
        path: Vec::new(),
    };
    let mut out = Meaning::default();
    let mut starts = Vec::new();
    for input in &profile.inputs {
        let control = (
            input.device_id.clone(),
            input.input_type.clone(),
            input.input_id.clone(),
            input.mode.clone(),
        );
        let mut written = false;
        for binding in &input.bindings {
            starts.push(binding.id.clone());
            let after = walk.list(&binding.id, OUT)?;
            if after.is_empty() {
                continue;
            }
            written = true;
            out.inputs
                .entry(control.clone())
                .or_default()
                .bindings
                .push(BindingMeaning {
                    behavior: binding.behavior.clone(),
                    virtual_button: text_of(binding.virtual_button.as_ref()),
                    note: binding.note.clone(),
                    plugin_command: binding.plugin_command.clone(),
                    after,
                });
        }
        if written {
            out.inputs
                .entry(control)
                .or_default()
                .names
                .push((input.action_name.clone(), input.osc_uid.clone()));
        }
    }
    let from: Vec<&str> = starts.iter().map(String::as_str).collect();
    let reached = walk.graph.reach(&from);
    let heads: Vec<String> = profile
        .library
        .iter()
        .filter_map(|a| a.attribute("id"))
        .filter(|id| !reached.iter().any(|r| r == id) && walk.graph.ins(id).is_empty())
        .map(str::to_owned)
        .collect();
    for head in heads {
        let placed = walk.place(&head)?;
        out.unreached.push(placed);
    }
    let mut shared: Vec<(&String, &u32)> = walk.places.iter().filter(|(_, n)| **n > 1).collect();
    shared.sort();
    for (id, places) in shared {
        if walk.holds_memory(id, &mut Vec::new()) {
            let kind = walk.graph.kind(id).unwrap_or_default();
            return Err(format!(
                "The {kind} box {id} is used in {places} places after the update; each place had \
                 its own memory before."
            ));
        }
    }
    Ok(out)
}

/// The first difference, in plain words.
fn compare(old: &Meaning, new: &Meaning) -> Result<(), String> {
    for (control, before_input) in &old.inputs {
        let (_, kind, id, mode) = control;
        let Some(after_input) = new.inputs.get(control) else {
            return Err(format!(
                "The {kind} {id} in mode {mode} lost its bindings in the update."
            ));
        };
        let (bindings, converted) = (&before_input.bindings, &after_input.bindings);
        if converted.len() != bindings.len() {
            return Err(format!(
                "The {kind} {id} in mode {mode} has {} bindings after the update, not {}.",
                converted.len(),
                bindings.len()
            ));
        }
        let (names, new_names) = (&before_input.names, &after_input.names);
        let lost = |part: fn(&(String, Option<String>)) -> String| {
            names.iter().map(part).ne(new_names.iter().map(part))
        };
        if lost(|n| n.0.clone()) {
            return Err(format!(
                "The {kind} {id} in mode {mode} lost its name in the update."
            ));
        }
        if lost(|n| n.1.clone().unwrap_or_default()) {
            return Err(format!(
                "The {kind} {id} in mode {mode} lost its OSC uid in the update."
            ));
        }
        for (n, (before, after)) in bindings.iter().zip(converted).enumerate() {
            let n = n + 1;
            if before.behavior != after.behavior || before.virtual_button != after.virtual_button {
                return Err(format!(
                    "Binding {n} of the {kind} {id} in mode {mode} lost its Treat as setting."
                ));
            }
            if before.note != after.note {
                return Err(format!(
                    "Binding {n} of the {kind} {id} in mode {mode} lost its label."
                ));
            }
            if before.plugin_command != after.plugin_command {
                return Err(format!(
                    "Binding {n} of the {kind} {id} in mode {mode} lost its plugin command."
                ));
            }
            if before.after != after.after {
                return Err(format!(
                    "Binding {n} of the {kind} {id} in mode {mode} doesn't reach the same \
                     actions and outputs after the update."
                ));
            }
        }
    }
    if let Some((_, kind, id, mode)) = new.inputs.keys().find(|c| !old.inputs.contains_key(*c)) {
        return Err(format!(
            "The {kind} {id} in mode {mode} has a binding after the update that it didn't have."
        ));
    }
    if old.unreached != new.unreached {
        return Err(
            "The actions no binding used were not all kept, as they were, in the update."
                .to_owned(),
        );
    }
    Ok(())
}

/// ONE-TIME (OT-8): Ok when the converted profile `new` means what the old `old` meant (16 S292),
/// else the first difference in plain words. `new` is read with the version 17 reader.
pub fn same_meaning(old: &str, new: &str) -> Result<(), String> {
    let old_root = parse_element(old).map_err(|e| e.to_string())?;
    let profile = profile_xml::read(new).map_err(|e| e.to_string())?;
    compare(&old_meaning(&old_root)?, &new_meaning(&profile)?)
}

/// [`same_meaning`] of two documents held as elements (a pack's blocks put together).
pub(super) fn same_meaning_roots(old: &Element, new: &Element) -> Result<(), String> {
    let mut new = new.clone();
    new.set_attribute("version", &profile_xml::CURRENT_VERSION.to_string());
    let profile = profile_xml::read(&et_tostring(&new)).map_err(|e| e.to_string())?;
    compare(&old_meaning(old)?, &new_meaning(&profile)?)
}
