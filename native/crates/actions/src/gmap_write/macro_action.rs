// SPDX-License-Identifier: GPL-3.0-only

//! `macro`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/macro/__init__.py, with the steps of gremlin/macro.py and
//! gremlin/macro_raw.py), for the `.gmap` wires (RUST-GMAP-DIFFS).
//!
//! The world a step reads comes through `ctx.env`: a key step is the key
//! `keyboard.key_from_code` gives (its scan code and extended flag are the key's; a lookup
//! that raises makes the step unreadable, kept as saved), and a Logical Device step is
//! re-pointed by `resolve_logical_reference` as `LogicalDeviceAction.from_xml` does.

use gremlin_core::action_write::{
    action_node, bool_prop, float_prop, int_prop, property_node, push_all, py_uuid, read_action_id,
    read_bool, read_bool_or, read_float, read_int, read_string, read_text_of, string_prop, PyInt,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

const INPUT_TYPES: [&str; 7] = [
    "axis",
    "button",
    "hat",
    "key",
    "mouse",
    "virtual-button",
    "invalid",
];
const HAT_DIRECTIONS: [&str; 9] = [
    "center",
    "north",
    "north-east",
    "east",
    "south-east",
    "south",
    "south-west",
    "west",
    "north-west",
];
const MOUSE_BUTTONS: [&str; 7] = [
    "Left",
    "Right",
    "Middle",
    "Forward",
    "Back",
    "Wheel Up",
    "Wheel Down",
];
const ZERO_UUID: &str = "00000000-0000-0000-0000-000000000000";

/// An enum property read as `to_enum` does (the text lower-cased first when `fold`), and
/// as `to_string` writes it back.
fn read_enum(
    e: &Element,
    name: &str,
    kind: &str,
    table: &[&'static str],
    fold: bool,
) -> Option<&'static str> {
    let text = read_text_of(e, name, &[kind])?;
    let text = if fold {
        gremlin_core::pytext::lower(&text)
    } else {
        text
    };
    table.iter().copied().find(|t| *t == text)
}

fn input_type(e: &Element) -> Option<&'static str> {
    read_enum(e, "input-type", "input_type", &INPUT_TYPES, true)
}

fn axis_mode(e: &Element) -> Option<&'static str> {
    read_enum(e, "axis-mode", "axis_mode", &["absolute", "relative"], true)
}

/// The `value` (and `axis-mode`) properties a step writes for its input type.
fn value_props(e: &Element, kind: &str) -> Option<Vec<Element>> {
    Some(match kind {
        "axis" => vec![
            float_prop("value", read_float(e, "value")?),
            property_node("axis_mode", "axis-mode", axis_mode(e)?),
        ],
        "button" => vec![bool_prop("value", read_bool(e, "value")?)],
        "hat" => vec![property_node(
            "hat_direction",
            "value",
            read_enum(e, "value", "hat_direction", &HAT_DIRECTIONS, true)?,
        )],
        _ => Vec::new(),
    })
}

fn step_node(tag: &str) -> Element {
    let mut node = Element::new("macro-action");
    node.set_attribute("type", tag);
    node
}

/// A step read, then written: Ok(Some(node)) written, Ok(None) read but left out
/// (`_never_filled_in`), Err: Python raised while reading it.
fn step(entry: &Element, tag: &str, ctx: &WriteCtx<'_>) -> Result<Option<Element>, ()> {
    read_step(entry, tag, ctx).ok_or(())
}

fn read_step(e: &Element, tag: &str, ctx: &WriteCtx<'_>) -> Option<Option<Element>> {
    let mut node = step_node(tag);
    match tag {
        "joystick" => {
            let guid = py_uuid(&read_text_of(e, "device-guid", &["uuid"])?)?;
            let kind = input_type(e)?;
            let id = read_int(e, "input-id")?;
            let values = value_props(e, kind)?;
            if guid == ZERO_UUID {
                return Some(None);
            }
            push_all(
                &mut node,
                [
                    property_node("uuid", "device-guid", &guid),
                    property_node("input_type", "input-type", kind),
                    int_prop("input-id", &id),
                ],
            );
            push_all(&mut node, values);
        }
        "key" => {
            let scan = read_int(e, "scan-code")?;
            let extended = read_bool(e, "is-extended")?;
            // `keyboard.key_from_code(scan, extended)`: raises when Windows has no key.
            let key = ctx
                .env
                .key_from_code(u32::try_from(scan.as_i64()?).ok()?, extended)?;
            let pressed = read_bool(e, "is-pressed")?;
            push_all(
                &mut node,
                [
                    int_prop("scan-code", &PyInt::from_i64(i64::from(key.scan_code()))),
                    bool_prop("is-extended", key.is_extended()),
                    bool_prop("is-pressed", pressed),
                ],
            );
        }
        "logical-device" => {
            let mut kind = input_type(e)?;
            let mut id = read_int(e, "input-id")?;
            // `resolve_logical_reference(saved uid, type, number)`: a uid wins (a missing
            // control keeps what was saved); no uid: the control of that type and number.
            let saved = e.attribute("uid").filter(|u| !u.is_empty());
            let uid = match saved {
                Some(uid) => {
                    if let Some((t, n)) = ctx.env.logical_identifier_of_uid(uid) {
                        kind = INPUT_TYPES.iter().copied().find(|k| *k == t)?;
                        id = PyInt::from_i64(n);
                    }
                    Some(uid.to_owned())
                }
                None => match id.as_i64() {
                    Some(n) => ctx.env.logical_uid_of(kind, n),
                    None => None,
                },
            };
            let values = value_props(e, kind)?;
            push_all(
                &mut node,
                [
                    property_node("input_type", "input-type", kind),
                    int_prop("input-id", &id),
                ],
            );
            if let Some(uid) = uid.filter(|u| !u.is_empty()) {
                node.set_attribute("uid", &uid);
            }
            push_all(&mut node, values);
        }
        "osc" => {
            let uid = e.attribute("uid").filter(|u| !u.is_empty());
            let kind = input_type(e)?;
            let value = if kind == "axis" {
                float_prop("value", read_float(e, "value")?)
            } else {
                bool_prop("value", read_bool(e, "value")?)
            };
            let Some(uid) = uid else {
                return Some(None);
            };
            node.set_attribute("uid", uid);
            push_all(
                &mut node,
                [property_node("input_type", "input-type", kind), value],
            );
        }
        "mouse-button" => {
            let text = read_string(e, "button")?;
            let button = MOUSE_BUTTONS.iter().copied().find(|b| *b == text)?;
            let pressed = read_bool(e, "is-pressed")?;
            push_all(
                &mut node,
                [
                    string_prop("button", button),
                    bool_prop("is-pressed", pressed),
                ],
            );
        }
        "mouse-motion" => {
            let dx = read_int(e, "dx")?;
            let dy = read_int(e, "dy")?;
            push_all(&mut node, [int_prop("dx", &dx), int_prop("dy", &dy)]);
        }
        "pause" => {
            push_all(
                &mut node,
                [float_prop("duration", read_float(e, "duration")?)],
            );
        }
        "vjoy" => {
            let vjoy = read_int(e, "vjoy-id")?;
            let kind = input_type(e)?;
            let id = read_int(e, "input-id")?;
            let values = value_props(e, kind)?;
            push_all(
                &mut node,
                [
                    int_prop("vjoy-id", &vjoy),
                    property_node("input_type", "input-type", kind),
                    int_prop("input-id", &id),
                ],
            );
            push_all(&mut node, values);
        }
        _ => return None,
    }
    Some(Some(node))
}

/// Every `<macro-action>` below the node, any depth, document order (`node.iter`).
fn entries<'a>(node: &'a Element, out: &mut Vec<&'a Element>) {
    for child in node.elements() {
        if child.tag == "macro-action" {
            out.push(child);
        }
        entries(child, out);
    }
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let exclusive = read_bool(action, "is-exclusive")?;
    let preemptive = read_bool_or(action, "is-preemptive", false)?;
    let mode = gremlin_core::pytext::lower(&read_string(action, "repeat-mode")?);
    let mode = match mode.as_str() {
        "single" => "Single",
        "count" => "Count",
        "toggle" => "Toggle",
        "hold" => "Hold",
        _ => return None,
    };
    let count = read_int(action, "repeat-count")?;
    let delay = read_float(action, "repeat-delay")?;
    let mut node = action_node("macro", &id);
    push_all(
        &mut node,
        [
            bool_prop("is-exclusive", exclusive),
            bool_prop("is-preemptive", preemptive),
            string_prop("repeat-mode", mode),
            int_prop("repeat-count", &count),
            float_prop("repeat-delay", delay),
        ],
    );
    let mut found = Vec::new();
    entries(action, &mut found);
    for entry in found {
        // A step added but never filled in (`_never_filled_in`, 05 S117): the editor marks
        // it `unfinished="true"`; a save leaves it out.
        if entry.attribute("unfinished") == Some("true") {
            continue;
        }
        let tag = entry.attribute("type").unwrap_or("");
        let known = [
            "joystick",
            "key",
            "logical-device",
            "mouse-button",
            "mouse-motion",
            "osc",
            "pause",
            "vjoy",
        ]
        .contains(&tag);
        // A step that can't be read, or of an unknown type, is kept as it was.
        let written = if known {
            step(entry, tag, ctx).unwrap_or_else(|()| Some(entry.clone()))
        } else {
            Some(entry.clone())
        };
        if let Some(step) = written {
            node.children.push(Node::Element(step));
        }
    }
    Some(node)
}
