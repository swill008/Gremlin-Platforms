// SPDX-License-Identifier: GPL-3.0-only

//! What each action type says about itself, read from its XML as the loaded action
//! data would answer: `references()` (the action plugins, the macro steps, the
//! conditions), `search_texts()`, and the Bindings text
//! (`summarize_action`, `collect_leaves`).

use super::UsageFacts;
use crate::action_registry::shown_name;
use crate::event::InputType;
use crate::file_refs;
use crate::health::{osc_cant_send, vjoy_cant_send, xbox_cant_send, Facts};
use crate::modules::{guid_key, kind_of, Kind, UUID_OSC};
use crate::profile_xml::{Element, Profile};
use crate::references::{
    self as refs, axis_long_name, basename, device_name, in_condition, in_step, input_label,
    input_to_ui_string, IdKey, Reference,
};

/// A property's value text exactly as stored (`util.read_property`); None when the
/// action has no such property.
pub(crate) fn prop(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .map(|p| p.child("value").and_then(Element::text).unwrap_or_default())
}

pub(crate) fn prop_int(element: &Element, name: &str) -> Option<i64> {
    prop(element, name)?.trim().parse().ok()
}

pub(crate) fn prop_type(element: &Element, name: &str) -> Option<InputType> {
    InputType::from_name(&prop(element, name)?).ok()
}

pub(crate) fn prop_bool(element: &Element, name: &str) -> bool {
    prop(element, name).is_some_and(|t| matches!(t.trim().to_lowercase().as_str(), "true" | "1"))
}

/// `AbstractActionData.action_label`: what the user (or the program) named the action.
pub(crate) fn action_label(action: &Element) -> String {
    prop(action, "action-label").unwrap_or_default()
}

pub(crate) fn tag_of(action: &Element) -> &str {
    action.attribute("type").unwrap_or("")
}

/// The action's name as `getattr(action, "name") or tag or "Action"`.
pub(crate) fn label_of(action: &Element) -> String {
    let tag = tag_of(action);
    if tag.is_empty() {
        "Action".to_owned()
    } else {
        shown_name(tag)
    }
}

fn collect<'a>(element: &'a Element, tag: &str, out: &mut Vec<&'a Element>) {
    for child in element.elements() {
        if child.tag == tag {
            out.push(child);
        }
        collect(child, tag, out);
    }
}

/// An id read as `int(...)`: an integer, or the 128-bit number of a UUID.
fn wide_id(text: &str) -> Option<IdKey> {
    if let Some(n) = crate::pyfloat::python_int(text) {
        return Some(IdKey::Num(n));
    }
    let id = crate::profile_model::normalize_uuid(text.trim());
    (id.len() == 36 && id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()))
        .then(|| u128::from_str_radix(&id.replace('-', ""), 16).ok())
        .flatten()
        .map(IdKey::Wide)
}

fn why_reference(role: &'static str, target: refs::Target, why: Option<String>) -> Reference {
    let mut found = Reference::new(role, target);
    found.not_found = why.is_some();
    found.why = why.unwrap_or_default();
    found
}

fn logical_label(input_type: InputType, id: i64) -> String {
    format!("{} {id}", {
        let name = input_type.name();
        let mut chars = name.chars();
        chars.next().map_or_else(String::new, |c| {
            c.to_uppercase()
                .chain(chars.flat_map(char::to_lowercase))
                .collect()
        })
    })
}

fn logical_ref(
    facts: &dyn Facts,
    uid: &str,
    saved_type: InputType,
    saved_id: i64,
) -> (Option<(InputType, u32)>, Option<String>) {
    let resolved = u32::try_from(saved_id)
        .ok()
        .and_then(|id| facts.logical().resolve(uid, saved_type, id));
    let why = resolved
        .is_none()
        .then(|| logical_not_found(&logical_label(saved_type, saved_id)));
    (resolved, why)
}

/// The one "not Found" sentence for a Logical Device input that isn't there (`label`: how it is shown); the box's
/// "can't send" mark and a shared edit's refusal both say it.
pub(crate) fn logical_not_found(label: &str) -> String {
    format!("Logical Device {label} is not Found.")
}

// ---- references() --------------------------------------------------------------------------

/// What one action declares it uses (`action.references()`; its child actions are
/// walked by the finder). `held` is the profile holding the action (None when there is
/// none): the devices it reads are named as that profile stores them.
pub(crate) fn references(
    facts: &dyn Facts,
    action: &Element,
    held: Option<&Profile>,
) -> Vec<Reference> {
    match tag_of(action) {
        "change-mode" => change_mode(action),
        "condition" => conditions(facts, action, held),
        "dual-axis-deadzone" | "merge-axis" => axis_pair(facts, action, held),
        "load-profile" => load_profile(facts, action),
        "macro" => macro_steps(facts, action, held),
        "map-to-keyboard" => map_to_keyboard(action),
        "map-to-logical-device" => map_to_logical(facts, action),
        "map-to-mouse" => map_to_mouse(action),
        "map-to-vjoy" => map_to_vjoy(facts, action),
        "map-to-xbox" => map_to_xbox(facts, action),
        "send-osc" => send_osc(facts, action),
        _ => Vec::new(),
    }
}

fn change_mode(action: &Element) -> Vec<Reference> {
    let kind = match prop(action, "change-type").as_deref() {
        Some("Cycle") => "Cycle",
        Some("Previous") => "Previous",
        Some("Unwind") => "Unwind",
        Some("Temporary") => "Temporary",
        _ => "Switch",
    };
    let mut entries = Vec::new();
    collect(action, "target-mode", &mut entries);
    entries
        .into_iter()
        .map(|entry| {
            let name = prop(entry, "name").unwrap_or_default();
            Reference::new("switches-mode", refs::mode(&name))
                .with_text(format!("Change Mode ({kind}): {name}"))
        })
        .collect()
}

fn load_profile(facts: &dyn Facts, action: &Element) -> Vec<Reference> {
    let file = prop(action, "load-profile").unwrap_or_default();
    // A profile waiting to be linked isn't a missing file (05 S184; Health says it itself).
    if file.is_empty() || file_refs::is_unlinked(&file) {
        return Vec::new();
    }
    let mut found = Reference::new("loads-profile", refs::profile(&file));
    found.not_found = !facts.file_accessible(&file);
    vec![found]
}

fn map_to_keyboard(action: &Element) -> Vec<Reference> {
    action
        .elements()
        .filter(|e| e.tag == "input")
        .filter_map(|key| {
            let scan = prop_int(key, "scan-code")?;
            Some(Reference::new(
                "sends-output",
                refs::keyboard(scan, prop_bool(key, "is-extended")),
            ))
        })
        .collect()
}

fn map_to_mouse(action: &Element) -> Vec<Reference> {
    let target = if prop(action, "mode").as_deref() == Some("Button") {
        match prop(action, "button") {
            Some(button) => refs::mouse(&button),
            None => return Vec::new(),
        }
    } else {
        refs::mouse("Motion")
    };
    vec![Reference::new("sends-output", target)]
}

fn map_to_vjoy(facts: &dyn Facts, action: &Element) -> Vec<Reference> {
    let (Some(device), Some(control), Some(input_type)) = (
        prop_int(action, "vjoy-device-id"),
        prop_int(action, "vjoy-input-id"),
        prop_type(action, "vjoy-input-type"),
    ) else {
        return Vec::new();
    };
    let Some(kind) = kind_of(input_type) else {
        return Vec::new();
    };
    let why = vjoy_cant_send(facts, device, kind, control);
    vec![why_reference(
        "sends-output",
        refs::vjoy(device, input_type, control),
        why,
    )]
}

/// The Map to Xbox target as the action holds it (trimmed,
/// lower case, `-` read as `_`) of the saved `xbox-target`; a missing, empty or unknown one
/// is the default, `a` (`MapToXboxData._from_xml`). The default is `a` for every binding
/// type: an action read from a file is first built as a button action and only afterwards
/// given the binding's type (`bind_behavior` ->
/// `load_behavior_type`, which doesn't re-pick the target), so the default target's axis
/// (Left Stick X) and hat (DPad) answers are never reached from a file.
pub(crate) fn xbox_target_of(action: &Element) -> String {
    // A property of another type reads as missing (`util.read_property` raises, the action
    // takes its default).
    let saved = action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("xbox-target"))
        .filter(|p| p.attribute("type") == Some("string"))
        .and_then(|p| p.child("value").and_then(Element::text))
        .unwrap_or_default();
    let key = crate::pytext::lower(crate::pytext::strip(&saved)).replace('-', "_");
    if xbox_label(&key).is_some() {
        key
    } else {
        "a".to_owned()
    }
}

/// The Map to Xbox pad (clamped to 1..4 as it is read) and control value.
fn xbox_parts(action: &Element) -> (i64, String) {
    let pad = prop_int(action, "xbox-device-id").unwrap_or(1).clamp(1, 4);
    (pad, xbox_target_of(action))
}

fn map_to_xbox(facts: &dyn Facts, action: &Element) -> Vec<Reference> {
    let (pad, control) = xbox_parts(action);
    vec![why_reference(
        "sends-output",
        refs::xbox(pad, &control),
        xbox_cant_send(facts, pad),
    )]
}

fn map_to_logical(facts: &dyn Facts, action: &Element) -> Vec<Reference> {
    let (Some(id), Some(saved_type)) = (
        prop_int(action, "logical-input-id"),
        prop_type(action, "logical-input-type"),
    ) else {
        return Vec::new();
    };
    let uid = prop(action, "logical-input-uid").unwrap_or_default();
    let (resolved, why) = logical_ref(facts, &uid, saved_type, id);
    let (input_type, id) = resolved.map_or((saved_type, id), |(t, i)| (t, i64::from(i)));
    vec![why_reference(
        "sends-output",
        refs::logical(input_type, id),
        why,
    )]
}

fn send_osc(facts: &dyn Facts, action: &Element) -> Vec<Reference> {
    let target = prop(action, "target").unwrap_or_else(|| "reply".to_owned());
    let name = prop(action, "target-name").unwrap_or_default();
    let address = prop(action, "address").unwrap_or_default();
    let why = osc_cant_send(facts, &target, &name);
    vec![why_reference(
        "sends-output",
        refs::osc_out(&target, &address),
        why,
    )]
}

/// `axis_pair.axis_references`: the two axes Merge Axis / Dual Axis Deadzone read.
fn axis_pair(facts: &dyn Facts, action: &Element, held: Option<&Profile>) -> Vec<Reference> {
    let name = label_of(action);
    let mut found = Vec::new();
    for number in ["axis1", "axis2"] {
        let (Some(guid), Some(axis)) = (
            prop(action, &format!("{number}-guid")),
            prop(action, &format!("{number}-axis")).and_then(|t| wide_id(&t)),
        ) else {
            continue;
        };
        let text = format!(
            "{name}: {} {}",
            device_name(facts, &guid, held),
            input_label(facts, InputType::JoystickAxis, &axis)
        );
        found.push(
            Reference::new(
                "reads-input",
                refs::input_ref(&guid, InputType::JoystickAxis, axis),
            )
            .with_text(text),
        );
    }
    found
}

/// A macro's steps (`MacroData.references`: each step's, numbered over all steps).
fn macro_steps(facts: &dyn Facts, action: &Element, held: Option<&Profile>) -> Vec<Reference> {
    let mut steps = Vec::new();
    collect(action, "macro-action", &mut steps);
    let mut found = Vec::new();
    for (index, step) in steps.into_iter().enumerate() {
        for reference in step_references(facts, step, held) {
            found.push(in_step(index + 1, reference));
        }
    }
    found
}

fn step_references(facts: &dyn Facts, step: &Element, held: Option<&Profile>) -> Vec<Reference> {
    match step.attribute("type").unwrap_or("") {
        "vjoy" => {
            let (Some(device), Some(control), Some(input_type)) = (
                prop_int(step, "vjoy-id"),
                prop_int(step, "input-id"),
                prop_type(step, "input-type"),
            ) else {
                return Vec::new();
            };
            let Some(kind) = kind_of(input_type) else {
                return Vec::new();
            };
            let why = vjoy_cant_send(facts, device, kind, control);
            let text = format!(
                "vJoy {device} {}",
                input_label(facts, input_type, &IdKey::Num(control))
            );
            vec![
                why_reference("sends-output", refs::vjoy(device, input_type, control), why)
                    .with_text(text),
            ]
        }
        "joystick" => {
            let (Some(guid), Some(input_type), Some(id)) = (
                prop(step, "device-guid"),
                prop_type(step, "input-type"),
                prop_int(step, "input-id"),
            ) else {
                return Vec::new();
            };
            let id = IdKey::Num(id);
            let text = format!(
                "{} {}",
                device_name(facts, &guid, held),
                input_label(facts, input_type, &id)
            );
            vec![
                Reference::new("sends-output", refs::input_ref(&guid, input_type, id))
                    .with_text(text),
            ]
        }
        "key" => {
            let Some(scan) = prop_int(step, "scan-code") else {
                return Vec::new();
            };
            let extended = prop_bool(step, "is-extended");
            let name = facts.key_name(u32::try_from(scan).unwrap_or(0), extended);
            vec![Reference::new("sends-output", refs::keyboard(scan, extended)).with_text(name)]
        }
        "mouse-button" => {
            let Some(button) = prop(step, "button") else {
                return Vec::new();
            };
            vec![Reference::new("sends-output", refs::mouse(&button))
                .with_text(format!("Mouse {button}"))]
        }
        "mouse-motion" => {
            vec![Reference::new("sends-output", refs::mouse("Motion")).with_text("Mouse motion")]
        }
        "logical-device" => {
            let (Some(id), Some(saved_type)) =
                (prop_int(step, "input-id"), prop_type(step, "input-type"))
            else {
                return Vec::new();
            };
            let uid = step.attribute("uid").unwrap_or("");
            let (resolved, why) = logical_ref(facts, uid, saved_type, id);
            let (input_type, id) = resolved.map_or((saved_type, id), |(t, i)| (t, i64::from(i)));
            let text = format!(
                "Logical Device {}",
                input_label(facts, input_type, &IdKey::Num(id))
            );
            vec![why_reference("sends-output", refs::logical(input_type, id), why).with_text(text)]
        }
        "osc" => {
            let Some((input_type, id)) = step
                .attribute("uid")
                .filter(|u| !u.is_empty())
                .and_then(|uid| facts.osc_input(uid))
            else {
                return Vec::new();
            };
            let text = format!("OSC {}", input_label(facts, input_type, &IdKey::Num(id)));
            vec![Reference::new("sends-output", refs::osc_input(input_type, id)).with_text(text)]
        }
        _ => Vec::new(),
    }
}

/// The conditions of a Condition, numbered over all of them (`ConditionData.references`).
fn conditions(facts: &dyn Facts, action: &Element, held: Option<&Profile>) -> Vec<Reference> {
    let mut found = Vec::new();
    let mut number = 0;
    for own in condition_entries(facts, action, held).into_iter().flatten() {
        number += 1;
        for reference in own {
            found.push(in_condition(number, reference));
        }
    }
    found
}

/// Each `condition` of a Condition in file order with what it reads; None for an unknown
/// condition type (logged and not kept).
fn condition_entries(
    facts: &dyn Facts,
    action: &Element,
    held: Option<&Profile>,
) -> Vec<Option<Vec<Reference>>> {
    let mut entries = Vec::new();
    collect(action, "condition", &mut entries);
    entries
        .into_iter()
        .map(|entry| match prop(entry, "condition-type").as_deref() {
            Some("current_input") => Some(Vec::new()),
            // The mode test reads no input (16 S41). It is not yet a use of its modes in Who uses
            // what: that needs a new role, which is a spec question.
            Some("current_mode") => Some(Vec::new()),
            Some("joystick") => Some(joystick_condition(facts, entry, held)),
            Some("keyboard") => Some(keyboard_condition(facts, entry)),
            Some("vjoy") => Some(vjoy_condition(facts, entry)),
            Some("logical_device") => Some(logical_condition(facts, entry)),
            _ => None,
        })
        .collect()
}

/// What each `condition` of a Condition says when it is false, in file order (the order the
/// Condition action tests them), for a binding of any device: [`ConditionTest::when_false`]
/// with every device named, and again with each device it reads left out. The Path row, the
/// chart's stop reason and `binding.explain` name a false test with them (16 S109, 06 S196),
/// picked by the binding that ran ([`ConditionWords::for_binding`]): one box can be reached by
/// bindings of two devices. Which test types leave their own device out is `test_words`'s
/// rule; this walk repeats only the joystick case, so a new type with that rule needs it here too.
pub(crate) fn condition_words(
    facts: &dyn Facts,
    action: &Element,
    held: Option<&Profile>,
) -> Vec<ConditionWords> {
    let mut entries = Vec::new();
    collect(action, "condition", &mut entries);
    entries
        .into_iter()
        .map(|entry| {
            let when_false = |own: Option<&str>| {
                test_words(facts, entry, held, own).map_or_else(String::new, |t| t.when_false)
            };
            let mut own: Vec<(String, String)> = Vec::new();
            if prop(entry, "condition-type").as_deref() == Some("joystick") {
                for (guid, _, _) in joystick_states(facts, entry) {
                    let key = guid_key(&guid);
                    if !own.iter().any(|(seen, _)| *seen == key) {
                        own.push((key, when_false(Some(guid.as_str()))));
                    }
                }
            }
            ConditionWords {
                words: when_false(None),
                own,
            }
        })
        .collect()
}

// ---- A Condition's tests in words ----------------------------------------------------------

/// What one test of a Condition says when it is false, for whichever binding runs it (16 S109,
/// 06 S196): every control with its device ("Throttle Button 3 isn't held"), and for each device
/// the test reads, the same with that device left out ("Button 3 isn't held"), the words a
/// binding of that device says. Empty for a test that reads only the binding's own input, or of
/// an unknown type. Made by [`condition_words`] from [`ConditionTest`]'s words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConditionWords {
    words: String,
    /// (the device's [`guid_key`], the words without it), one for each device the test reads.
    own: Vec<(String, String)>,
}

impl ConditionWords {
    /// The words for a binding of `device` (its id; None: a run no binding started): a control
    /// of that device named alone, as the binding's control box names it already.
    pub fn for_binding(&self, device: Option<&str>) -> &str {
        device
            .map(guid_key)
            .and_then(|key| self.own.iter().find(|(seen, _)| *seen == key))
            .map_or(self.words.as_str(), |(_, words)| words.as_str())
    }
}

/// One test of a Condition in words (16 S67, S109): what it asks ("Button 5 held?") and what
/// is so when it is false ("Button 5 isn't held"). The one owner of these words: the chart's
/// box line asks, and the reason the Condition notes where a press stopped says the false one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionTest {
    pub asks: String,
    pub when_false: String,
}

/// Each `condition` of a Condition in file order, in words; None for one that reads only the
/// binding's own input, or of an unknown type. A control of `own_device` (the binding's device,
/// which its control box already names) is named without the device ("Button 5"); any other
/// with it ("Throttle Button 5").
pub fn condition_tests(
    facts: &dyn Facts,
    action: &Element,
    held: Option<&Profile>,
    own_device: Option<&str>,
) -> Vec<Option<ConditionTest>> {
    let mut entries = Vec::new();
    collect(action, "condition", &mut entries);
    entries
        .into_iter()
        .map(|entry| test_words(facts, entry, held, own_device))
        .collect()
}

fn test_words(
    facts: &dyn Facts,
    entry: &Element,
    held: Option<&Profile>,
    own_device: Option<&str>,
) -> Option<ConditionTest> {
    let texts = |found: Vec<Reference>| found.into_iter().map(|r| r.text).collect();
    let kind = prop(entry, "condition-type");
    let controls: Vec<String> = match kind.as_deref() {
        Some("current_mode") => return mode_words(entry),
        Some("joystick") => joystick_states(facts, entry)
            .into_iter()
            .map(|(guid, input_type, id)| {
                let control = input_label(facts, input_type, &IdKey::Num(id));
                if own_device.is_some_and(|own| guid_key(own) == guid_key(&guid)) {
                    control
                } else {
                    format!("{} {control}", device_name(facts, &guid, held))
                }
            })
            .collect(),
        Some("keyboard") => texts(keyboard_condition(facts, entry)),
        Some("vjoy") => texts(vjoy_condition(facts, entry)),
        Some("logical_device") => texts(logical_condition(facts, entry)),
        _ => return None,
    };
    if controls.is_empty() {
        return None;
    }
    let switches = matches!(kind.as_deref(), Some("joystick" | "keyboard"));
    let state = state_words(entry, switches);
    let several = controls.len() > 1;
    let controls = controls.join(" and ");
    Some(ConditionTest {
        asks: format!("{controls} {state}?"),
        when_false: if several {
            format!("{controls} aren't all {state}")
        } else {
            format!("{controls} isn't {state}")
        },
    })
}

/// What a test's comparator asks of its controls, in the form's words: "held" / "released"
/// (Press / Release), "toggled on" (for keys and stick buttons, 05 S161), "between -0.5 and
/// 0.5", "north or west".
fn state_words(entry: &Element, switches: bool) -> String {
    let Some(comp) = entry.child("comparator") else {
        return String::new();
    };
    match prop(comp, "comparator-type").as_deref() {
        Some("range") => {
            let limit = |name| {
                prop(comp, name)
                    .and_then(|t| t.trim().parse::<f64>().ok())
                    .unwrap_or(0.0)
            };
            format!(
                "between {} and {}",
                limit("lower-limit"),
                limit("upper-limit")
            )
        }
        Some("direction") => comp
            .elements()
            .filter(|p| {
                p.tag == "property"
                    && p.child("name").and_then(Element::text).as_deref() == Some("direction")
            })
            .filter_map(|p| p.child("value").and_then(Element::text))
            .map(|d| d.trim().to_lowercase())
            .collect::<Vec<_>>()
            .join(" or "),
        _ if switches && prop(comp, "test").as_deref() == Some("switched") => {
            "toggled on".to_owned()
        }
        _ if prop_bool(comp, "is-pressed") => "held".to_owned(),
        _ => "released".to_owned(),
    }
}

/// A **current mode is …** test (16 S41): "current mode is Combat?" / "current mode isn't
/// Combat"; None when it names no mode (unfinished, 16 S44).
fn mode_words(entry: &Element) -> Option<ConditionTest> {
    let modes: Vec<String> = entry
        .child("modes")
        .map(|modes| {
            modes
                .elements()
                .filter(|e| e.tag == "mode")
                .filter_map(Element::text)
                .filter(|name| !name.trim().is_empty())
                .collect()
        })
        .unwrap_or_default();
    if modes.is_empty() {
        return None;
    }
    let modes = modes.join(" or ");
    Some(ConditionTest {
        asks: format!("current mode is {modes}?"),
        when_false: format!("current mode isn't {modes}"),
    })
}

/// A Joystick test's inputs: device id, input type and number (an OSC input's current ones).
fn joystick_states(facts: &dyn Facts, entry: &Element) -> Vec<(String, InputType, i64)> {
    let mut found = Vec::new();
    for state in entry.elements().filter(|e| e.tag == "input") {
        let (Some(guid), Some(mut input_type), Some(mut id)) = (
            prop(state, "device-guid"),
            prop_type(state, "input-type"),
            prop_int(state, "input-id"),
        ) else {
            continue;
        };
        // An OSC input is kept by its permanent id; type and number are its current ones.
        if guid_key(&guid) == guid_key(UUID_OSC) {
            if let Some((t, i)) = prop(state, "osc-uid")
                .filter(|u| !u.is_empty())
                .and_then(|uid| facts.osc_input(&uid))
            {
                (input_type, id) = (t, i);
            }
        }
        found.push((guid, input_type, id));
    }
    found
}

fn joystick_condition(
    facts: &dyn Facts,
    entry: &Element,
    held: Option<&Profile>,
) -> Vec<Reference> {
    joystick_states(facts, entry)
        .into_iter()
        .map(|(guid, input_type, id)| {
            let id = IdKey::Num(id);
            let text = format!(
                "{} {}",
                device_name(facts, &guid, held),
                input_label(facts, input_type, &id)
            );
            Reference::new("checks-input", refs::input_ref(&guid, input_type, id)).with_text(text)
        })
        .collect()
}

fn keyboard_condition(facts: &dyn Facts, entry: &Element) -> Vec<Reference> {
    entry
        .elements()
        .filter(|e| e.tag == "input")
        .filter_map(|state| {
            let scan = prop_int(state, "scan-code")?;
            let extended = prop_bool(state, "is-extended");
            let name = facts.key_name(u32::try_from(scan).unwrap_or(0), extended);
            Some(Reference::new("checks-input", refs::keyboard(scan, extended)).with_text(name))
        })
        .collect()
}

fn vjoy_condition(facts: &dyn Facts, entry: &Element) -> Vec<Reference> {
    let (Some(device), Some(input_type), Some(id)) = (
        prop_int(entry, "vjoy-id"),
        prop_type(entry, "input-type"),
        prop_int(entry, "input-id"),
    ) else {
        return Vec::new();
    };
    let text = format!(
        "vJoy {device} {}",
        input_label(facts, input_type, &IdKey::Num(id))
    );
    vec![Reference::new("checks-output", refs::vjoy(device, input_type, id)).with_text(text)]
}

fn logical_condition(facts: &dyn Facts, entry: &Element) -> Vec<Reference> {
    let (Some(id), Some(saved_type)) =
        (prop_int(entry, "input-id"), prop_type(entry, "input-type"))
    else {
        return Vec::new();
    };
    let uid = prop(entry, "uid").unwrap_or_default();
    let (resolved, why) = logical_ref(facts, &uid, saved_type, id);
    let (input_type, id) = resolved.map_or((saved_type, id), |(t, i)| (t, i64::from(i)));
    let text = format!(
        "Logical Device {}",
        input_label(facts, input_type, &IdKey::Num(id))
    );
    vec![why_reference("checks-input", refs::logical(input_type, id), why).with_text(text)]
}

// ---- search_texts() ------------------------------------------------------------------------

/// The action's user-entered text for Search (`search_texts()`), empty ones left out.
pub(super) fn search_texts(action: &Element) -> Vec<String> {
    let names: &[&str] = match tag_of(action) {
        "description" => &["description"],
        "dual-axis-deadzone" | "merge-axis" => &["label"],
        "play-sound" => &["filename"],
        "run-command" => &["executable", "arguments"],
        "text-to-speech" => &["text"],
        _ => &[],
    };
    names
        .iter()
        .filter_map(|name| prop(action, name).map(|t| (name, t)))
        // A program waiting for its link and a kept sound by what windows show, never by the
        // mark or the device's id (03 S152, 05 S184).
        .map(|(name, text)| match *name {
            "executable" | "filename" => file_refs::shown(&text),
            _ => text,
        })
        .filter(|t| !t.is_empty())
        .collect()
}

/// The program or profile this action waits to have linked to a file on this PC (05 S184).
pub(crate) fn unlinked(action: &Element) -> Option<super::Unlinked> {
    let (kind, name) = match tag_of(action) {
        "run-command" => ("program", "executable"),
        "load-profile" => ("profile", "load-profile"),
        _ => return None,
    };
    let path = prop(action, name)?;
    file_refs::is_unlinked(&path).then(|| super::Unlinked {
        kind,
        path,
        arguments: prop(action, "arguments").unwrap_or_default(),
    })
}

// ---- Bindings text ----------------------------------------------------

/// `wiring.vjoy_dest` (long form), its parts joined by `joiner` ([`CHIP_JOINER`] or
/// [`LINE_JOINER`]).
fn vjoy_dest(
    facts: &dyn UsageFacts,
    device: i64,
    input_type: InputType,
    id: i64,
    joiner: &str,
) -> String {
    let input_type = if input_type == InputType::Keyboard {
        InputType::JoystickButton
    } else {
        input_type
    };
    let Some(kind) = kind_of(input_type) else {
        return String::new();
    };
    let Ok(device_id) = u32::try_from(device) else {
        return String::new();
    };
    let claim = facts.vjoy_claim(device_id);
    if crate::health::vjoy_cant_send(facts, device, kind, id).is_some() {
        return format!("\u{26a0} vJoy {device} {}", control_label(&claim, kind, id));
    }
    let name = facts.vjoy_module_name(device_id);
    let name = if name.is_empty() {
        format!("vJoy {device}")
    } else {
        name
    };
    let long =
        input_to_ui_string(facts, input_type, &IdKey::Num(id)).unwrap_or_else(|| id.to_string());
    let text = format!("{name}{joiner}{long}");
    let named = u32::try_from(id)
        .map(|n| claim.friendly(kind, n))
        .unwrap_or_default();
    if named.is_empty() {
        text
    } else {
        format!("{text} ({named})")
    }
}

/// `output.control_label`: a vJoy control as the Map to vJoy drop-down names it.
fn control_label(claim: &crate::modules::Claim, kind: Kind, control: i64) -> String {
    let custom = u32::try_from(control)
        .map(|id| claim.friendly(kind, id))
        .unwrap_or_default();
    if !custom.is_empty() {
        return custom;
    }
    match kind {
        Kind::Axis => axis_long_name(&IdKey::Num(control)),
        Kind::Hat => format!("Hat {control}"),
        _ => format!("Button {control}"),
    }
}

/// The label an Xbox target has (`XboxTarget.label`), or None for an unknown one.
fn xbox_label(value: &str) -> Option<&'static str> {
    Some(match value {
        "left_stick_x" => "Left Stick X",
        "left_stick_y" => "Left Stick Y",
        "right_stick_x" => "Right Stick X",
        "right_stick_y" => "Right Stick Y",
        "left_trigger" => "Left Trigger",
        "right_trigger" => "Right Trigger",
        "a" => "A",
        "b" => "B",
        "x" => "X",
        "y" => "Y",
        "left_shoulder" => "LB",
        "right_shoulder" => "RB",
        "left_thumb" => "LS",
        "right_thumb" => "RS",
        "start" => "Start",
        "back" => "Back",
        "guide" => "Guide",
        "dpad_up" => "DPad Up",
        "dpad_down" => "DPad Down",
        "dpad_left" => "DPad Left",
        "dpad_right" => "DPad Right",
        "dpad" => "DPad",
        _ => return None,
    })
}

/// `wiring.xbox_dest` (long form) of a target [`xbox_target_of`] gave, its parts joined by
/// `joiner`.
fn xbox_dest(facts: &dyn UsageFacts, pad: i64, target: &str, joiner: &str) -> String {
    let label = xbox_label(target).unwrap_or("A");
    format!(
        "{}{joiner}{label}",
        facts.xbox_pad_label(u32::try_from(pad).unwrap_or(0))
    )
}

/// How the row chips join an output's parts: "vJoy 1 \u{b7} Button 5" (05 S142).
pub const CHIP_JOINER: &str = " \u{b7} ";
/// How the Binding Flow Editor's status line joins them: "vJoy 1 Button 5" (16 S112).
pub const LINE_JOINER: &str = " ";

/// `summarize_action`: (type label, destination) of an action, as the row chips write it.
pub(crate) fn summarize(facts: &dyn UsageFacts, action: &Element) -> (String, String) {
    (label_of(action), destination(facts, action, CHIP_JOINER))
}

/// Where an action sends, the one naming of every output (the row chips, Search's Bindings
/// text, the Binding Flow Editor's status line): an output's parts joined by `joiner`.
pub(crate) fn destination(facts: &dyn UsageFacts, action: &Element, joiner: &str) -> String {
    let tag = tag_of(action);
    let own = action_label(action);
    match tag {
        "map-to-vjoy" => match (
            prop_int(action, "vjoy-device-id"),
            prop_type(action, "vjoy-input-type"),
            prop_int(action, "vjoy-input-id"),
        ) {
            (Some(device), Some(input_type), Some(id)) => {
                vjoy_dest(facts, device, input_type, id, joiner)
            }
            _ => String::new(),
        },
        "map-to-xbox" => {
            let (pad, target) = xbox_parts(action);
            xbox_dest(facts, pad, &target, joiner)
        }
        "map-to-keyboard" => {
            let names: Vec<String> = action
                .elements()
                .filter(|e| e.tag == "input")
                .filter_map(|key| {
                    let scan = prop_int(key, "scan-code")?;
                    let name = facts.key_name(
                        u32::try_from(scan).unwrap_or(0),
                        prop_bool(key, "is-extended"),
                    );
                    Some(name)
                })
                .collect();
            if names.is_empty() {
                "Keyboard".to_owned()
            } else {
                names.join(" + ")
            }
        }
        "map-to-mouse" => {
            if prop(action, "mode").as_deref() == Some("Button") {
                prop(action, "button")
                    .map(|b| b.replace(' ', ""))
                    .filter(|b| !b.is_empty())
                    .unwrap_or_else(|| "Mouse".to_owned())
            } else {
                "Motion".to_owned()
            }
        }
        "map-to-logical-device" => {
            if own.is_empty() {
                "Logical device".to_owned()
            } else {
                own
            }
        }
        "macro" => {
            if !own.is_empty() && own != "Macro" {
                own
            } else {
                "Macro".to_owned()
            }
        }
        "change-mode" => {
            let mut entries = Vec::new();
            collect(action, "target-mode", &mut entries);
            let names: Vec<String> = entries
                .into_iter()
                .map(|e| prop(e, "name").unwrap_or_default())
                .collect();
            if names.is_empty() {
                "Mode".to_owned()
            } else {
                names.join(", ")
            }
        }
        "load-profile" => {
            let path = prop(action, "load-profile").unwrap_or_default();
            if path.is_empty() {
                "Profile".to_owned()
            } else {
                basename(&file_refs::shown(&path))
            }
        }
        "text-to-speech" => {
            let text = prop(action, "text").unwrap_or_default();
            let text = if text.is_empty() {
                "Speech".to_owned()
            } else {
                text
            };
            text.chars().take(40).collect()
        }
        "run-command" => {
            let exe = prop(action, "executable").unwrap_or_default();
            if exe.is_empty() {
                "Command".to_owned()
            } else {
                basename(&file_refs::shown(&exe))
            }
        }
        "play-sound" => {
            let sound = prop(action, "filename").unwrap_or_default();
            if sound.is_empty() {
                "Sound".to_owned()
            } else {
                basename(&sound)
            }
        }
        _ => {
            if own.is_empty() {
                label_of(action)
            } else {
                own
            }
        }
    }
}

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn wide_id_is_read_as_python_int() {
        assert_eq!(wide_id("1_0"), Some(IdKey::Num(10)));
        assert_eq!(wide_id("\u{ff17}"), Some(IdKey::Num(7)));
    }

    fn sound(path: &str) -> Element {
        crate::profile_xml::parse_element(&format!(
            "<action id=\"a\" type=\"play-sound\"><property type=\"string\"><name>filename</name><value>{path}</value></property></action>"
        ))
        .unwrap()
    }

    /// 03 S152: Search finds a kept sound by its file name, never by its device's id.
    #[test]
    fn a_kept_sound_is_searched_by_its_file_name() {
        let kept = sound("&lt;device 03357ca0-a6e3-11f1-8001-444553540000&gt;\\sounds\\beep.wav");
        assert_eq!(search_texts(&kept), ["beep.wav"]);
        assert_eq!(
            search_texts(&sound("C:\\Sounds\\horn.wav")),
            ["C:\\Sounds\\horn.wav"]
        );
    }
}
