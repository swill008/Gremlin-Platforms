// SPDX-License-Identifier: GPL-3.0-only

//! What the control pages say about a binding (Python `gremlin/binding_summary.py` with the
//! row summary of `gremlin/sensitivity_shape.py`, 05 S14, S43, S121, S142, S155-S160): an
//! action's type label and destination, the leaves of a binding (walking through the
//! wrappers), one row per binding of an input, the bindings' Notes, whether a binding is one
//! plain map, the Type box's names, and the Sensitivity window's pieces recognised on an
//! axis binding.
//!
//! Over the open profile's document (`profile_xml::Profile`, held by the app's profile
//! owner) and what the program knows (`usages::UsageFacts`); the destinations are
//! `usages::actions::summarize`'s (the Bindings text Search shows). The edit lock
//! (`editing_locked`, `run_scope.running()`) is the run state's: the profile owner's env
//! answers it.

use crate::event::InputType;
use crate::modules::{guid_key, UUID_OSC};
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Element, Input, Profile};
use crate::references::{input_to_ui_string, IdKey};
use crate::usages::actions::{label_of, prop, prop_bool, prop_int, prop_type, tag_of};
use crate::usages::{children_of, UsageFacts};

/// One action of an input: (tag, type label, destination).
pub type Leaf = (String, String, String);

/// One row per binding: (binding index, type label, destination).
pub type SequenceRow = (usize, String, String);

/// A stick's own name for one of its inputs (`DeviceDatabase().get_mapping_by_uuid(guid)
/// .input_name((type, id))`), None when the device has no names (the condition's
/// `device_lookup` is None).
pub type InputName<'a> = &'a dyn Fn(&str, InputType, i64) -> Option<String>;

/// The Type box, in order: (filter key, the action tag it picks).
const TYPE_FILTERS: [(&str, &str); 8] = [
    ("all", ""),
    ("vjoy", "map-to-vjoy"),
    ("keyboard", "map-to-keyboard"),
    ("mouse", "map-to-mouse"),
    ("xbox", "map-to-xbox"),
    ("macro", "macro"),
    ("mode", "change-mode"),
    ("other", ""),
];

/// `action_name(tag)`: the plugin's name for an action tag, or the tag.
pub fn action_name(tag: &str) -> String {
    crate::health::action_name(tag)
}

/// `type_filter_names()`: the Type box's entries, in order.
pub fn type_filter_names() -> Vec<String> {
    TYPE_FILTERS
        .iter()
        .map(|(key, tag)| match *key {
            "all" => "All types".to_owned(),
            "other" => "Other".to_owned(),
            _ => action_name(tag),
        })
        .collect()
}

/// `summarize_action(action)`: (type label, destination) of a leaf action.
pub fn summarize_action(facts: &dyn UsageFacts, action: &Element) -> (String, String) {
    crate::usages::actions::summarize(facts, action)
}

/// `collect_leaves(action)`: (tag, type label, destination) of the actions that act,
/// walking through the wrappers.
pub fn collect_leaves(facts: &dyn UsageFacts, profile: &Profile, action: &Element) -> Vec<Leaf> {
    let mut out = Vec::new();
    crate::usages::collect_leaves(facts, profile, action, &mut out);
    out
}

/// The library action a binding's `root-action` names (Python keeps the action object).
fn find_action<'a>(profile: &'a Profile, id: &str) -> Option<&'a Element> {
    // A loaded profile has one spelling of every id: the other ones are looked for after it.
    profile.action(id).or_else(|| {
        let wanted = normalize_uuid(id);
        profile.library.iter().find(|a| {
            a.attribute("id")
                .is_some_and(|i| normalize_uuid(i) == wanted)
        })
    })
}

fn roots<'a>(profile: &'a Profile, item: &'a Input) -> impl Iterator<Item = Option<&'a Element>> {
    item.bindings
        .iter()
        .map(move |b| find_action(profile, &b.root_action))
}

/// `sequences_for_item(item)`: one row per binding (index, type label, destination). The
/// Sensitivity window's pieces give the row's detail, then where the binding's other
/// actions go (05 S160).
pub fn sequences_for_item(
    facts: &dyn UsageFacts,
    profile: &Profile,
    item: &Input,
    input_name: InputName<'_>,
) -> Vec<SequenceRow> {
    let mut out: Vec<SequenceRow> = Vec::new();
    for (index, root) in roots(profile, item).enumerate() {
        let leaves = root.map_or_else(Vec::new, |r| collect_leaves(facts, profile, r));
        match leaves.as_slice() {
            [(_, label, dest)] => out.push((index, label.clone(), dest.clone())),
            [] => {
                let kids = root.map_or_else(Vec::new, |r| children_of(profile, r));
                let label = kids.first().map(|k| label_of(k)).unwrap_or_default();
                let label = if label.is_empty() {
                    "No actions".to_owned()
                } else {
                    label
                };
                out.push((index, label, "No actions".to_owned()));
                continue;
            }
            many => {
                let dest: Vec<&str> = many
                    .iter()
                    .map(|(_, _, d)| d.as_str())
                    .filter(|d| !d.is_empty())
                    .collect();
                out.push((index, format!("{} actions", many.len()), dest.join(", ")));
            }
        }
        let Some(root) = root else { continue };
        let shaped = shape_summary(facts, profile, root, input_name);
        if shaped.is_empty() {
            continue;
        }
        let Some(found) = recognise(facts, profile, root, input_name) else {
            continue;
        };
        let dests: Vec<String> = found
            .others
            .iter()
            .flat_map(|other| collect_leaves(facts, profile, other))
            .map(|(_, _, d)| d)
            .filter(|d| !d.is_empty())
            .collect();
        let detail = if dests.is_empty() {
            shaped
        } else {
            format!("{shaped} \u{b7} {}", dests.join(", "))
        };
        if let Some(last) = out.last_mut() {
            last.2 = detail;
        }
    }
    out
}

/// One action of an input, as the Device Library's Bindings tab lists it (10 S79).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Does {
    pub action: String,
    /// Where it goes; "" when that says no more than `action`.
    pub output: String,
    /// The binding's sensitivity (`shape_summary`), on its first action.
    pub shape: String,
    /// A program or profile that waits to be linked.
    pub unlinked: bool,
}

/// Every action of every binding of an input, in the words of `sequences_for_item`; a binding
/// with nothing that acts is one row.
pub fn item_does(
    facts: &dyn UsageFacts,
    profile: &Profile,
    item: &Input,
    input_name: InputName<'_>,
) -> Vec<Does> {
    let mut out: Vec<Does> = Vec::new();
    for root in roots(profile, item) {
        let mut leaves: Vec<&Element> = Vec::new();
        let mut shape = String::new();
        if let Some(root) = root {
            match recognise(facts, profile, root, input_name) {
                Some(found) => {
                    shape = shape_summary(facts, profile, root, input_name);
                    for other in found.others {
                        crate::usages::leaf_actions(profile, other, &mut leaves);
                    }
                }
                None => crate::usages::leaf_actions(profile, root, &mut leaves),
            }
        }
        if leaves.is_empty() {
            let action = if shape.is_empty() {
                "No actions".to_owned()
            } else {
                shape
            };
            out.push(Does {
                action,
                ..Does::default()
            });
            continue;
        }
        for leaf in leaves {
            let (action, output) = summarize_action(facts, leaf);
            out.push(Does {
                output: if output == action {
                    String::new()
                } else {
                    output
                },
                action,
                shape: std::mem::take(&mut shape),
                unlinked: crate::usages::actions::unlinked(leaf).is_some(),
            });
        }
    }
    out
}

/// `binding_note(binding)`: the binding's Note (its root action's label), "" when none was
/// given (a new binding's root keeps the plugin name, "Root").
pub fn binding_note(root: Option<&Element>) -> String {
    let Some(root) = root else {
        return String::new();
    };
    let text = prop(root, "action-label").unwrap_or_default();
    let text = crate::pytext::strip(&text).to_owned();
    if text == label_of(root) {
        String::new()
    } else {
        text
    }
}

/// `item_note(item, indices)`: the Notes of an input's bindings (only those in `indices`,
/// when given), each once, ", "-joined.
pub fn item_note(profile: &Profile, item: &Input, indices: Option<&[usize]>) -> String {
    let mut notes: Vec<String> = Vec::new();
    for (index, root) in roots(profile, item).enumerate() {
        if indices.is_some_and(|wanted| !wanted.contains(&index)) {
            continue;
        }
        let note = binding_note(root);
        if !note.is_empty() && !notes.contains(&note) {
            notes.push(note);
        }
    }
    notes.join(", ")
}

/// `sequence_is_simple(item, index)`: the binding is empty or one plain map (vJoy,
/// keyboard, mouse) with nothing inside it; an index out of range is simple.
pub fn sequence_is_simple(profile: &Profile, item: &Input, index: i64) -> bool {
    let Some(binding) = usize::try_from(index)
        .ok()
        .and_then(|i| item.bindings.get(i))
    else {
        return true;
    };
    let Some(root) = find_action(profile, &binding.root_action) else {
        return true;
    };
    let kids = children_of(profile, root);
    match kids.as_slice() {
        [] => true,
        [kid] => {
            matches!(
                tag_of(kid),
                "map-to-vjoy" | "map-to-keyboard" | "map-to-mouse"
            ) && children_of(profile, kid).is_empty()
        }
        _ => false,
    }
}

/// The Device Bindings page's `sequence_leaves`: `collect_leaves(sequences[index].root_action)`
/// of one binding; `[]` when it has no root action, `None` where Python raised `IndexError`
/// (no binding at `index`).
pub fn binding_leaves(
    facts: &dyn UsageFacts,
    profile: &Profile,
    item: &Input,
    index: usize,
) -> Option<Vec<Leaf>> {
    let binding = item.bindings.get(index)?;
    Some(
        find_action(profile, &binding.root_action)
            .map_or_else(Vec::new, |root| collect_leaves(facts, profile, root)),
    )
}

/// `item_leaves(item)`: every action of every binding of an input.
pub fn item_leaves(facts: &dyn UsageFacts, profile: &Profile, item: &Input) -> Vec<Leaf> {
    roots(profile, item)
        .flatten()
        .flat_map(|root| collect_leaves(facts, profile, root))
        .collect()
}

/// `binding_targets(leaves)`: one target text per action; an action with no target has
/// no box (it still counts in the row's number).
pub fn binding_targets(leaves: &[Leaf]) -> Vec<String> {
    leaves
        .iter()
        .filter(|l| !l.2.is_empty())
        .map(|l| l.2.clone())
        .collect()
}

/// `action_types(leaves)`: each action name of the leaves once, in order.
pub fn action_types(leaves: &[Leaf]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for leaf in leaves {
        if !names.contains(&leaf.1) {
            names.push(leaf.1.clone());
        }
    }
    names
}

// ---- the Sensitivity window's pieces (sensitivity_shape.py) ------------------------------

/// "basic" (Axis Sensitivity) or "advanced" (Response Curve) for an action that fills a
/// curve slot.
fn kind(action: &Element) -> Option<&'static str> {
    match tag_of(action) {
        "axis-sensitivity" => Some("basic"),
        "response-curve" => Some("advanced"),
        _ => None,
    }
}

/// The tested input of a Precision condition (`_button_test`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tested {
    /// "button" or "key".
    pub kind: &'static str,
    pub name: String,
    /// "pressed" or "switched".
    pub test: String,
}

/// What `recognise` finds on an axis binding.
#[derive(Debug, Clone)]
pub struct Shape<'a> {
    pub normal: &'a Element,
    pub precision: Option<&'a Element>,
    pub normal_kind: &'static str,
    pub precision_kind: Option<&'static str>,
    pub condition: Option<&'a Element>,
    pub condition_input: Option<Tested>,
    /// The binding's other actions, in order.
    pub others: Vec<&'a Element>,
}

/// The conditions a Condition keeps (an unknown condition type is not kept).
fn kept_conditions(action: &Element) -> Vec<&Element> {
    action
        .elements()
        .filter(|e| e.tag == "condition")
        .filter(|e| {
            matches!(
                prop(e, "condition-type").as_deref(),
                Some("current_input" | "joystick" | "keyboard" | "vjoy" | "logical_device")
            )
        })
        .collect()
}

/// `_button_test(condition)`: the tested stick button or key of a condition that tests
/// exactly one of them for Pressed / Switched on (S157), else None.
fn button_test(
    facts: &dyn UsageFacts,
    condition: &Element,
    input_name: InputName<'_>,
) -> Option<Tested> {
    let comparator = condition.child("comparator")?;
    if prop(comparator, "comparator-type").as_deref() != Some("pressed") {
        return None;
    }
    let states: Vec<&Element> = condition.elements().filter(|e| e.tag == "input").collect();
    let [state] = states.as_slice() else {
        return None;
    };
    if !prop_bool(comparator, "is-pressed") {
        return None;
    }
    // `PressedComparator.from_xml`: a test it doesn't know (or none) reads as Pressed.
    let test = prop(comparator, "test")
        .filter(|t| t == "switched")
        .unwrap_or_else(|| "pressed".to_owned());
    match prop(condition, "condition-type").as_deref() {
        Some("joystick") => {
            let input_type = prop_type(state, "input-type")?;
            if input_type != InputType::JoystickButton {
                return None;
            }
            let guid = prop(state, "device-guid")?;
            if guid_key(&guid) == guid_key(UUID_OSC) {
                return None;
            }
            let id = prop_int(state, "input-id")?;
            let name = input_name(&guid, input_type, id)
                .or_else(|| input_to_ui_string(facts, input_type, &IdKey::Num(id)))
                .unwrap_or_default();
            Some(Tested {
                kind: "button",
                name,
                test,
            })
        }
        Some("keyboard") => {
            let scan = prop_int(state, "scan-code")?;
            let name = facts.key_name(u32::try_from(scan).ok()?, prop_bool(state, "is-extended"));
            if name.is_empty() {
                return None;
            }
            Some(Tested {
                kind: "key",
                name,
                test,
            })
        }
        _ => None,
    }
}

/// `_single_curve(actions)`: the one Axis Sensitivity or Response Curve in a container
/// holding only that.
fn single_curve<'a>(
    profile: &'a Profile,
    condition: &Element,
    container: &str,
) -> Option<&'a Element> {
    let ids = condition
        .child(container)
        .map(crate::profile_model::actions::child_ids)
        .unwrap_or_default();
    let [id] = ids.as_slice() else {
        return None;
    };
    let action = find_action(profile, id)?;
    kind(action).map(|_| action)
}

/// `recognise(root_action)`: the window's pieces on an axis binding's root action (05
/// S157): [curve, others...] or [Condition (one stick-button or key test; TRUE = one
/// curve, FALSE = one curve), others...]. None when the binding starts with neither.
pub fn recognise<'a>(
    facts: &dyn UsageFacts,
    profile: &'a Profile,
    root: &'a Element,
    input_name: InputName<'_>,
) -> Option<Shape<'a>> {
    let children = children_of(profile, root);
    let (first, others) = children.split_first()?;
    if let Some(normal_kind) = kind(first) {
        return Some(Shape {
            normal: first,
            precision: None,
            normal_kind,
            precision_kind: None,
            condition: None,
            condition_input: None,
            others: others.to_vec(),
        });
    }
    if tag_of(first) != "condition" {
        return None;
    }
    let conditions = kept_conditions(first);
    let [condition] = conditions.as_slice() else {
        return None;
    };
    let tested = button_test(facts, condition, input_name);
    let precision = single_curve(profile, first, "true-actions");
    let normal = single_curve(profile, first, "false-actions");
    let (Some(tested), Some(precision), Some(normal)) = (tested, precision, normal) else {
        return None;
    };
    Some(Shape {
        normal,
        precision: Some(precision),
        normal_kind: kind(normal)?,
        precision_kind: kind(precision),
        condition: Some(first),
        condition_input: Some(tested),
        others: others.to_vec(),
    })
}

/// `summary(root_action)`: "Sensitivity", "Sensitivity · Precision: <button> (hold)" or
/// "... (toggle)", each slot followed by " (Advanced)" when it holds a Response Curve; ""
/// for any other binding.
pub fn shape_summary(
    facts: &dyn UsageFacts,
    profile: &Profile,
    root: &Element,
    input_name: InputName<'_>,
) -> String {
    let Some(found) = recognise(facts, profile, root, input_name) else {
        return String::new();
    };
    let mark = |kind: Option<&str>| {
        if kind == Some("advanced") {
            " (Advanced)"
        } else {
            ""
        }
    };
    let normal = format!("Sensitivity{}", mark(Some(found.normal_kind)));
    let (Some(_), Some(tested)) = (found.precision, &found.condition_input) else {
        return normal;
    };
    let works = if tested.test == "switched" {
        "toggle"
    } else {
        "hold"
    };
    format!(
        "{normal} \u{b7} Precision{}: {} ({works})",
        mark(found.precision_kind),
        tested.name
    )
}

#[cfg(test)]
mod tests;
