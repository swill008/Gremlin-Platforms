// SPDX-License-Identifier: GPL-3.0-only

//! `condition`: what writing this action to a `.gmap` file makes of it (RUST-GMAP-DIFFS).
//!
//! The world a state reads comes through `ctx.env`: a keyboard state is the key
//! `keyboard.key_from_code` gives (a lookup that raises fails the action), a Logical Device
//! state is re-pointed by `resolve_logical_reference` and an OSC input of a joystick state
//! by `resolve_osc_reference`, as the states' constructors do.

use gremlin_core::action_write::{
    self, action_node, first_property, property_node, push_all, raw_value, PyInt,
};
use gremlin_core::modules::UUID_OSC;
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

use crate::condition::mode_test::{self, CURRENT_MODE};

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
const DIRECTIONS: [&str; 9] = [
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

/// A property of one of `kinds` whose text is one of `allowed`.
fn read_enum(
    node: &Element,
    name: &str,
    kind: &str,
    allowed: &[&'static str],
) -> Option<&'static str> {
    let text = raw_value(first_property(node, name), &[kind])??;
    allowed.iter().copied().find(|a| *a == text)
}

use gremlin_core::action_write::read_bool;

fn input_type(node: &Element) -> Option<&'static str> {
    read_enum(node, "input-type", "input_type", &INPUT_TYPES)
}

fn input_id(node: &Element) -> Option<PyInt> {
    action_write::read_int(node, "input-id")
}

/// A comparator read from XML, then written.
fn comparator(condition: &Element) -> Option<Element> {
    let node = condition.elements().find(|e| e.tag == "comparator")?;
    let kind = action_write::read_string(node, "comparator-type")?;
    let mut out = Element::new("comparator");
    let mut props = vec![action_write::string_prop("comparator-type", &kind)];
    match kind.as_str() {
        "pressed" => {
            props.push(action_write::bool_prop(
                "is-pressed",
                read_bool(node, "is-pressed")?,
            ));
            let test = action_write::read_string_or(node, "test", "pressed")?;
            let test = if test == "switched" {
                "switched"
            } else {
                "pressed"
            };
            props.push(action_write::string_prop("test", test));
        }
        "range" => {
            props.push(action_write::float_prop(
                "lower-limit",
                action_write::read_float(node, "lower-limit")?,
            ));
            props.push(action_write::float_prop(
                "upper-limit",
                action_write::read_float(node, "upper-limit")?,
            ));
        }
        "direction" => {
            for p in action_write::all_properties(node, "direction") {
                let text = raw_value(Some(p), &["hat_direction"])??;
                let dir = DIRECTIONS.iter().copied().find(|d| *d == text)?;
                props.push(property_node("hat_direction", "direction", dir));
            }
        }
        _ => return None,
    }
    push_all(&mut out, props);
    Some(out)
}

/// One `<condition>` as `to_xml` writes it: `Ok(None)` when it is not valid (left out),
/// `None` when reading it raises.
fn condition(entry: &Element, ctx: &WriteCtx<'_>) -> Option<Option<Element>> {
    let kind = read_enum(
        entry,
        "condition-type",
        "string",
        &[
            "joystick",
            "keyboard",
            "current_input",
            "vjoy",
            "logical_device",
            CURRENT_MODE,
        ],
    );
    // The condition type of the text: only these six read.
    let kind = kind?;
    if kind == CURRENT_MODE {
        return Some(Some(mode_test_node(entry)));
    }
    // `is_valid`: a condition with no comparator (Current Input too, 05 S45, GC-ACTIONS-2-2),
    // or (keyboard, joystick) with no states, is a draft the editor made; `to_xml` leaves it
    // out (CONDITION-DRAFT-SAVE) before it reads anything else of it.
    let no_states =
        matches!(kind, "keyboard" | "joystick") && !entry.elements().any(|e| e.tag == "input");
    if no_states || !entry.elements().any(|e| e.tag == "comparator") {
        return Some(None);
    }
    let comparator = comparator(entry)?;
    let mut node = Element::new("condition");
    push_all(
        &mut node,
        [action_write::string_prop("condition-type", kind)],
    );
    node.children.push(Node::Element(comparator));
    let inputs = || entry.elements().filter(|e| e.tag == "input");
    match kind {
        "current_input" => {}
        "vjoy" => push_all(
            &mut node,
            [
                action_write::int_prop("vjoy-id", &action_write::read_int(entry, "vjoy-id")?),
                property_node("input_type", "input-type", input_type(entry)?),
                action_write::int_prop("input-id", &input_id(entry)?),
            ],
        ),
        "logical_device" => {
            let mut ty = input_type(entry)?;
            let mut id = input_id(entry)?;
            let saved = action_write::read_string_or(entry, "uid", "")?;
            // `resolve_logical_reference(uid, type, number)`.
            let uid = if !saved.is_empty() {
                if let Some((t, n)) = ctx.env.logical_identifier_of_uid(&saved) {
                    ty = INPUT_TYPES.iter().copied().find(|k| *k == t)?;
                    id = PyInt::from_i64(n);
                }
                saved
            } else {
                id.as_i64()
                    .and_then(|n| ctx.env.logical_uid_of(ty, n))
                    .unwrap_or_default()
            };
            let mut props = vec![
                property_node("input_type", "input-type", ty),
                action_write::int_prop("input-id", &id),
            ];
            if !uid.is_empty() {
                props.push(action_write::string_prop("uid", &uid));
            }
            push_all(&mut node, props);
        }
        "keyboard" => {
            let mut states = Vec::new();
            for input in inputs() {
                let scan = action_write::read_int(input, "scan-code")?;
                let extended = read_bool(input, "is-extended")?;
                let key = ctx
                    .env
                    .key_from_code(u32::try_from(scan.as_i64()?).ok()?, extended)?;
                let mut state = Element::new("input");
                push_all(
                    &mut state,
                    [
                        action_write::int_prop(
                            "scan-code",
                            &PyInt::from_i64(i64::from(key.scan_code())),
                        ),
                        action_write::bool_prop("is-extended", key.is_extended()),
                    ],
                );
                states.push(state);
            }
            push_all(&mut node, states);
        }
        _ => {
            let mut states = Vec::new();
            for input in inputs() {
                let guid = action_write::py_uuid(&raw_value(
                    first_property(input, "device-guid"),
                    &["uuid"],
                )??)?;
                let mut ty = input_type(input)?;
                let mut id = input_id(input)?;
                let saved_uid = action_write::read_string_or(input, "osc-uid", "")?;
                let mut osc_uid = String::new();
                if guid == UUID_OSC {
                    // `resolve_osc_reference(uid or None, type, number)`.
                    let found = ctx.env.osc_resolve(
                        Some(saved_uid.as_str()).filter(|u| !u.is_empty()),
                        ty,
                        id.as_i64().unwrap_or(i64::MIN),
                    );
                    if let Some((t, n)) = found.ident {
                        ty = INPUT_TYPES.iter().copied().find(|k| *k == t)?;
                        id = PyInt::from_i64(n);
                    }
                    osc_uid = found.uid.unwrap_or_default();
                }
                let mut state = Element::new("input");
                let mut props = vec![
                    property_node("uuid", "device-guid", &guid),
                    property_node("input_type", "input-type", ty),
                    action_write::int_prop("input-id", &id),
                ];
                if !osc_uid.is_empty() {
                    props.push(action_write::string_prop("osc-uid", &osc_uid));
                }
                push_all(&mut state, props);
                states.push(state);
            }
            push_all(&mut node, states);
        }
    }
    Some(Some(node))
}

/// The mode test (16 S41) as it is saved: its type and the modes it lists, in order. One that
/// lists none is unfinished (16 S44), so the Condition never gets here.
fn mode_test_node(entry: &Element) -> Element {
    let mut node = Element::new("condition");
    push_all(
        &mut node,
        [action_write::string_prop("condition-type", CURRENT_MODE)],
    );
    let mut modes = Element::new("modes");
    push_all(
        &mut modes,
        mode_test::modes_of(entry)
            .iter()
            .map(|name| Element::with_text("mode", name)),
    );
    node.children.push(Node::Element(modes));
    node
}

/// Every `<condition>` below the node, document order.
fn conditions<'a>(node: &'a Element, out: &mut Vec<&'a Element>) {
    for child in node.elements() {
        if child.tag == "condition" {
            out.push(child);
        }
        conditions(child, out);
    }
}

/// The settings written (no `action-label` / `activation-mode`: the core adds them; the
/// connections of the true and false points are not settings, 3.1); None: this action cannot be
/// loaded or written.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = action_write::read_action_id(action)?;
    let operator = read_enum(action, "logical-operator", "string", &["any", "all"])?;
    let mut found = Vec::new();
    conditions(action, &mut found);
    let mut written = Vec::new();
    for entry in found {
        if let Some(node) = condition(entry, ctx)? {
            written.push(node);
        }
    }
    let mut node = action_node("condition", &id);
    push_all(
        &mut node,
        [action_write::string_prop("logical-operator", operator)],
    );
    push_all(&mut node, written);
    Some(node)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::profile_model::NoWriteEnv;
    use gremlin_core::profile_xml::parse_element;

    /// 29: a Current Input condition with no test is a draft, left out of the save like the
    /// others (old code: the write failed, so the whole action was reported unwritable).
    #[test]
    fn a_current_input_condition_with_no_test_is_left_out_alone() {
        let has = |_: &str| true;
        let ctx = WriteCtx {
            has_action: &has,
            env: &NoWriteEnv,
        };
        let draft = parse_element(
            "<condition><property type=\"string\"><name>condition-type</name><value>current_input</value></property></condition>",
        )
        .unwrap();
        assert_eq!(condition(&draft, &ctx), Some(None));
    }

    /// 16 S41 (3.1): a Condition box writes its settings, the mode test with the modes it lists
    /// in their order, and no lists of actions; its place and connections are not settings, so
    /// the hook leaves them out. Fails on today's code: the writer needs `true-actions` and
    /// `false-actions` (a format 17 box has none, so it was unwritable) and knows no
    /// `current_mode` test.
    #[test]
    fn a_mode_test_is_written_with_its_modes_and_no_lists() {
        let has = |_: &str| true;
        let ctx = WriteCtx {
            has_action: &has,
            env: &NoWriteEnv,
        };
        let id = "0000020b-0000-4000-8000-000000abc20c";
        let operator =
            "<property type=\"string\"><name>logical-operator</name><value>any</value></property>";
        let mode = "<condition><property type=\"string\"><name>condition-type</name><value>current_mode</value></property><modes><mode>Combat</mode><mode>Default</mode></modes></condition>";
        let saved = format!(
            "<action id=\"{id}\" type=\"condition\">{operator}{mode}\
             <property type=\"string\"><name>action-label</name><value>x</value></property>\
             <property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>\
             <place x=\"40\" y=\"80\"/>\
             <connect id=\"k1\" point=\"true\" to=\"t\"/><connect id=\"k2\" point=\"false\" to=\"f\"/>\
             </action>"
        );
        let expected = format!("<action id=\"{id}\" type=\"condition\">{operator}{mode}</action>");
        assert_eq!(
            write(&parse_element(&saved).unwrap(), &ctx),
            Some(parse_element(&expected).unwrap())
        );
    }
}
