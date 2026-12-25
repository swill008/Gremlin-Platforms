// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's profile checks that Health does not have (01 S237): modes no binding can reach
//! and actions with no target. Both read the open profile's document only and change nothing.
//! Bindings to vJoy outputs or devices that are not there are Health's own findings
//! (`notFound`, `notPlugged`); they reach the doctor through its "profile" part, not here.
//!
//! A mode counts as reached when it is the first mode of the profile (where a run starts with
//! nothing saved), the profile's startup mode, the target of a Change Mode action that a
//! binding reaches (Switch, Cycle and Temporary; Previous and Unwind go to no mode by name), or
//! a mode a script variable holds. An action counts when a binding reaches it through the
//! library; library actions no binding uses are not looked at.
//!
//! Leaders and unfinished boxes (to-do 271, 272; L6, L7 a: "the Health list names them"): one
//! line per loose leader (it carries nothing until both ends are on points) and one per
//! unfinished box the file holds, with the first problem its red mark on the chart shows.

use std::collections::HashSet;

use crate::flow::{FlowGraph, Gate, InEnd, LooseLeader, OutEnd, StartRef};
use crate::profile_model::{box_name_or, ProfileModel};
use crate::profile_xml::{Element, Profile};

#[cfg(test)]
mod tests;

/// An action a binding reaches that has nothing to act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoTarget {
    /// The library id.
    pub action_id: String,
    /// The action's type tag (`map-to-vjoy`).
    pub kind: String,
    /// Its label (the name the user gave it; empty when none).
    pub label: String,
    /// What is missing, in words.
    pub why: String,
}

/// The text of the `<property>` named `name` of an action (or of an entry inside it).
fn prop(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
}

fn prop_text(element: &Element, name: &str) -> String {
    prop(element, name)
        .map(|t| t.trim().to_owned())
        .unwrap_or_default()
}

fn kind_of(action: &Element) -> &str {
    action.attribute("type").unwrap_or_default()
}

/// The ids of the boxes the profile's binding starts reach, each once, in the order a press
/// first reaches them (06 S200: a loop is walked once).
fn reached_ids(profile: &Profile) -> Vec<String> {
    let starts: Vec<&str> = profile
        .inputs
        .iter()
        .flat_map(|input| input.bindings.iter().map(|b| b.id.as_str()))
        .collect();
    FlowGraph::of(profile).reach(&starts)
}

/// The mode names a Change Mode action names (none for Previous and Unwind).
fn mode_targets(action: &Element) -> Vec<String> {
    if matches!(
        prop(action, "change-type").as_deref().map(str::trim),
        Some("Previous" | "Unwind")
    ) {
        return Vec::new();
    }
    action
        .elements()
        .filter(|e| e.tag == "target-mode")
        .map(|entry| prop_text(entry, "name"))
        .filter(|name| !name.is_empty())
        .collect()
}

/// The mode names the scripts' mode variables hold.
fn script_modes(scripts: &Element) -> Vec<String> {
    scripts
        .elements()
        .flat_map(|script| script.elements())
        .filter(|v| v.tag == "variable" && v.attribute("type") == Some("mode"))
        .map(|v| prop_text(v, "value"))
        .filter(|name| !name.is_empty())
        .collect()
}

/// The modes no binding can reach (see the module text for what reaches one).
pub fn unreachable_modes(profile: &Profile) -> Vec<String> {
    let mut reached: HashSet<String> = HashSet::new();
    if let Some(first) = profile.modes.first() {
        reached.insert(first.name.clone());
    }
    if let Some(startup) = profile
        .settings
        .child("startup-mode")
        .and_then(Element::text)
    {
        reached.insert(startup.trim().to_owned());
    }
    for id in reached_ids(profile) {
        if let Some(action) = profile.action(&id) {
            if kind_of(action) == "change-mode" {
                reached.extend(mode_targets(action));
            }
        }
    }
    reached.extend(script_modes(&profile.scripts));
    profile
        .modes
        .iter()
        .filter(|mode| !reached.contains(&mode.name))
        .map(|mode| mode.name.clone())
        .collect()
}

/// Why the action has no target, or `None` when it has one (or is of a type with no target).
fn missing_target(action: &Element) -> Option<&'static str> {
    let has = |name: &str| !prop_text(action, name).is_empty();
    match kind_of(action) {
        "change-mode" => {
            let by_name = !matches!(
                prop(action, "change-type").as_deref().map(str::trim),
                Some("Previous" | "Unwind")
            );
            (by_name && mode_targets(action).is_empty()).then_some("it names no mode")
        }
        "map-to-vjoy" => {
            (!(has("vjoy-device-id") && has("vjoy-input-id") && has("vjoy-input-type")))
                .then_some("no vJoy output is chosen")
        }
        "map-to-logical-device" => (!(has("logical-input-id") && has("logical-input-type")))
            .then_some("no Logical Device input is chosen"),
        "map-to-keyboard" => {
            let keys = action
                .elements()
                .filter(|e| e.tag == "input")
                .any(|key| !prop_text(key, "scan-code").is_empty());
            (!keys).then_some("no key is chosen")
        }
        "map-to-mouse" => (prop(action, "mode").as_deref() == Some("Button") && !has("button"))
            .then_some("no mouse button is chosen"),
        "load-profile" => (!has("load-profile")).then_some("no profile file is chosen"),
        "run-command" => (!has("executable")).then_some("no program is chosen"),
        "play-sound" => (!has("filename")).then_some("no sound file is chosen"),
        _ => None,
    }
}

/// The actions a binding reaches that have no target.
pub fn actions_without_target(profile: &Profile) -> Vec<NoTarget> {
    reached_ids(profile)
        .into_iter()
        .filter_map(|id| {
            let action = profile.action(&id)?;
            let why = missing_target(action)?;
            Some(NoTarget {
                kind: kind_of(action).to_owned(),
                label: prop_text(action, "action-label"),
                why: why.to_owned(),
                action_id: id,
            })
        })
        .collect()
}

/// "<control> (<mode>)", a start as the Health lines name it.
fn control_of(start: &StartRef) -> String {
    let control =
        crate::references::control_word(&start.device, &start.input_type, &start.input_id);
    format!("{control} ({})", start.mode)
}

/// A box or start by the name a line gives it: a box by its own name (its label, else its
/// kind's), a start by its control.
fn named(profile: &Profile, graph: &FlowGraph, id: &str) -> String {
    if let Some(start) = graph.starts().iter().find(|s| s.start == id) {
        return control_of(start);
    }
    profile.action(id).map_or_else(
        || id.to_owned(),
        |action| box_name_or(action, crate::action_registry::shown_name),
    )
}

/// One line per loose leader (L6, L7), in the order drawn: "Loose leader from <A>: its input
/// end is free, so it carries nothing." / "Loose leader into <B>: its output end is free, so it
/// carries nothing." / "Loose leader: both ends are free, so it carries nothing."
pub fn loose_leader_lines(profile: &Profile) -> Vec<String> {
    let graph = FlowGraph::of(profile);
    profile
        .leaders
        .iter()
        .map(|leader| loose_leader_line(profile, &graph, leader))
        .collect()
}

/// One loose leader's line ([`loose_leader_lines`]; Health's "Unfinished and loose parts" line
/// on its box's row reads it too, `health::boxes`).
pub fn loose_leader_line(profile: &Profile, graph: &FlowGraph, leader: &LooseLeader) -> String {
    match (&leader.out, &leader.into) {
        (OutEnd::Point { from, .. }, _) => format!(
            "Loose leader from {}: its input end is free, so it carries nothing.",
            named(profile, graph, from)
        ),
        (OutEnd::Free(_), InEnd::Box(to)) => format!(
            "Loose leader into {}: its output end is free, so it carries nothing.",
            named(profile, graph, to)
        ),
        (OutEnd::Free(_), InEnd::Free(_)) => {
            "Loose leader: both ends are free, so it carries nothing.".to_owned()
        }
    }
}

/// The line of a binding whose leader into a gate is detached (44 a; G3's status line): "Button 3:
/// the leader into its Claim gate is detached." None for a whole path, and for a Claim cut while
/// the path has no Claim gate (an Xbox-only path keeps the cut, unused).
pub fn cut_gate_line(graph: &FlowGraph, start: &StartRef) -> Option<String> {
    let gate = graph.gate_cut(&start.start)?;
    let control =
        crate::references::control_word(&start.device, &start.input_type, &start.input_id);
    let name = match gate {
        Gate::Mode => "Mode",
        Gate::Claim => "Claim",
    };
    Some(format!(
        "{control}: the leader into its {name} gate is detached."
    ))
}

/// One line per cut binding ([`cut_gate_line`]), in the order of the profile's starts.
pub fn cut_gate_lines(profile: &Profile) -> Vec<String> {
    let graph = FlowGraph::of(profile);
    graph
        .starts()
        .iter()
        .filter_map(|start| cut_gate_line(&graph, start))
        .collect()
}

/// One line per unfinished box the file holds (to-do 271, L7 a), in the library's order:
/// "Unfinished box: <box name> on <control> - <its first problem>", the first problem being the
/// one its red mark on the chart shows ([`crate::profile_model::ActionRules::errors`]). A box
/// several bindings reach names them all ("on X Axis (Default), Button 2 (Default)"); a box no
/// binding reaches is named by the binding its lane came from, else by its lane's mode ("in
/// Default"). None without the action rules.
pub fn unfinished_box_lines(model: &ProfileModel) -> Vec<String> {
    let Some(rules) = model.rules() else {
        return Vec::new();
    };
    let profile = model.document();
    let graph = FlowGraph::of(profile);
    let held: HashSet<String> = graph.held().into_iter().collect();
    profile
        .library
        .iter()
        .filter(|a| a.attribute("id").is_some_and(|id| held.contains(id)))
        .filter_map(|action| {
            let errors = rules.errors(action);
            let first = errors.first()?;
            let id = action.attribute("id").unwrap_or_default();
            let name = box_name_or(action, |kind| {
                rules
                    .name_of(kind)
                    .map_or_else(|| kind.to_owned(), str::to_owned)
            });
            let mut controls: Vec<String> =
                graph.starts_reaching(id).iter().map(control_of).collect();
            let lane = graph.lane(id);
            if controls.is_empty() {
                let came_from = lane.and_then(|l| l.binding.as_deref()).and_then(|b| {
                    graph
                        .starts()
                        .iter()
                        .find(|s| s.start.eq_ignore_ascii_case(b))
                });
                controls.extend(came_from.map(control_of));
            }
            Some(match (controls.is_empty(), lane) {
                (false, _) => format!(
                    "Unfinished box: {name} on {} - {first}",
                    controls.join(", ")
                ),
                (true, Some(lane)) => format!("Unfinished box: {name} in {} - {first}", lane.mode),
                (true, None) => format!("Unfinished box: {name} - {first}"),
            })
        })
        .collect()
}
