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

use std::collections::HashSet;

use crate::profile_model::actions::reachable;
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

/// What the profile checks found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileFindings {
    /// Modes no binding can reach, in the profile's saved order.
    pub unreachable_modes: Vec<String>,
    /// Actions with no target, in the order the bindings reach them.
    pub no_target: Vec<NoTarget>,
}

impl ProfileFindings {
    /// How many findings there are.
    pub fn count(&self) -> usize {
        self.unreachable_modes.len() + self.no_target.len()
    }
}

/// Both checks over one profile.
pub fn check(profile: &Profile) -> ProfileFindings {
    ProfileFindings {
        unreachable_modes: unreachable_modes(profile),
        no_target: actions_without_target(profile),
    }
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

/// The ids of the library actions the profile's bindings reach, each once, parents first.
fn reached_ids(profile: &Profile) -> Vec<String> {
    let roots: Vec<String> = profile
        .inputs
        .iter()
        .flat_map(|input| input.bindings.iter().map(|b| b.root_action.clone()))
        .collect();
    reachable(&profile.library, &roots)
        .into_iter()
        .map(str::to_owned)
        .collect()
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
