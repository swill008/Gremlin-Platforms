// SPDX-License-Identifier: GPL-3.0-only

//! The boxes that use a shared item (16 S325, picture C-2: "Mixer is used by 3 boxes"): an OSC
//! target, a Logical Device input or a mode. One walk, the one [`iter_usages`] takes
//! (`walk_named`: each binding's boxes in the order a press first reaches them, past a box that
//! passes nothing on), asking each box what it uses through the same declarations
//! (`actions::references`), so "used by N boxes" counts what Search finds.
//!
//! [`iter_usages`]: super::iter_usages

use std::collections::{HashMap, HashSet};

use super::{actions, input_id_of, walk_named, AskOnce, UsageFacts};
use crate::event::InputType;
use crate::flow::FlowGraph;
use crate::health::Facts;
use crate::profile_xml::{Element, Input, Profile};
use crate::references::{self as refs, Target};

#[cfg(test)]
mod tests;

/// A shared item a box's value names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedRef {
    /// An OSC target, by its id.
    OscTarget(String),
    /// A Logical Device input, by its permanent id (uid).
    LogicalInput(String),
    /// A mode, by its name.
    Mode(String),
}

/// One box that uses the item, as the first binding that reaches it holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxUse {
    pub box_id: String,
    /// The box's kind (its action tag).
    pub kind: String,
    /// The control whose binding reaches it, "<device> · <control>" ("Test Stick · Button 3").
    pub control: String,
    /// That binding's mode.
    pub mode: String,
}

/// The boxes that use `item`, each once (a box reached from two bindings is one box), in the
/// order the walk first reaches them: devices in the order they first appear, then their
/// inputs, then each binding's boxes. A box no binding reaches is not counted, as Search
/// doesn't find it. A Logical Device input the program doesn't have is used by no box.
pub fn boxes_using(profile: &Profile, facts: &dyn UsageFacts, item: &SharedRef) -> Vec<BoxUse> {
    let facts = &AskOnce::new(facts);
    let logical = match item {
        SharedRef::LogicalInput(uid) => match logical_target(facts, uid) {
            Some(target) => Some(target),
            None => return Vec::new(),
        },
        _ => None,
    };
    let graph = FlowGraph::of(profile);
    let mut devices: Vec<&str> = Vec::new();
    for input in &profile.inputs {
        if !devices.contains(&input.device_id.as_str()) {
            devices.push(&input.device_id);
        }
    }
    let mut names: HashMap<&str, String> = HashMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut found = Vec::new();
    for device in devices {
        for input in profile.inputs.iter().filter(|i| i.device_id == device) {
            // Not read or created yet: it binds nothing (as `iter_usages`).
            let Ok(input_type) = InputType::from_name(&input.input_type) else {
                continue;
            };
            for binding in &input.bindings {
                let mut hits: Vec<&Element> = Vec::new();
                walk_named(
                    facts,
                    &graph,
                    profile,
                    binding,
                    &mut seen,
                    &mut |action, _| {
                        let uses = actions::references(facts, action, Some(profile))
                            .iter()
                            .any(|r| names_item(item, logical.as_ref(), &r.target));
                        if uses {
                            hits.push(action);
                        }
                    },
                );
                for action in hits {
                    let device_name = names
                        .entry(device)
                        .or_insert_with(|| refs::device_name(facts, device, Some(profile)));
                    found.push(BoxUse {
                        box_id: action.attribute("id").unwrap_or_default().to_owned(),
                        kind: action.attribute("type").unwrap_or_default().to_owned(),
                        control: control_text(facts, device_name, input, input_type),
                        mode: input.mode.clone(),
                    });
                }
            }
        }
    }
    found
}

/// The Logical Device input's target as a box that sends to it names it.
fn logical_target(facts: &dyn Facts, uid: &str) -> Option<Target> {
    facts
        .logical()
        .controls()
        .iter()
        .find(|c| c.uid == uid)
        .map(|c| refs::logical(c.input_type, i64::from(c.id)))
}

/// A reference's target is the item.
fn names_item(item: &SharedRef, logical: Option<&Target>, target: &Target) -> bool {
    match (item, target) {
        (SharedRef::OscTarget(id), Target::OscOut(target_id, _)) => target_id == id,
        (SharedRef::LogicalInput(_), _) => logical == Some(target),
        (SharedRef::Mode(name), Target::Mode(mode)) => mode == name,
        _ => false,
    }
}

/// "<device> · <control>" ("Test Stick · Button 3").
fn control_text(facts: &dyn Facts, device: &str, input: &Input, input_type: InputType) -> String {
    let label = refs::input_label(facts, input_type, &input_id_of(input));
    format!("{device} · {label}")
}
