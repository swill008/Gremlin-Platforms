// SPDX-License-Identifier: GPL-3.0-only

//! A table-driven editor's fields over the action's XML (Python `_simple_state` and
//! `_simple_write` over the data object: the attribute `_from_xml` read from a
//! `<property>`, written back as `_to_xml` writes it).
//!
//! The pattern (each action type is one [`FIELDS`] entry): a field (the Python attribute
//! the editor's table names) is a `<property>` of the action, read as `read_property`
//! reads it and given to the editor as `_field_value` gives it (an enum kept by its stored
//! text, a text enum by its value, another enum by its name: [`Kind::Named`]).
//!
//! Hidden values: Python's object keeps every attribute, but `_to_xml` writes some only in
//! one state (Map to vJoy's axis mode only for an axis, Map to Mouse's speeds only for
//! motion). A write therefore works on the action with every field present (from the
//! XML, else the values kept aside, else `__init__`'s default), then the action is written
//! back as `_to_xml` writes it (the action type's write hook, `ActionRules::write`), and
//! the properties that layout leaves out are kept aside ([`Hidden`]) for the next read, as
//! Python's object kept them. The saved file is then Python's.

use serde_json::{json, Map, Value};

use gremlin_core::action_write::{first_property, property_node, raw_value};
use gremlin_core::profile_model::actions as xml_actions;
use gremlin_core::profile_model::{NoWriteEnv, ProfileModel, WriteCtx, WriteEnv, Written};
use gremlin_core::profile_xml::{Element, Node};
use gremlin_core::py_repr::float_repr;
use gremlin_core::pyfloat::{python_float, PyInt};

use crate::action_editor_host::PyError;

use super::{gremlin_py_error, py_error};

/// How a field is stored and given to the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The text as it is (`PropertyType.String`, `InputType` / `AxisMode` / `MergeOperation`
    /// by their stored text, `ChangeType` / `PauseResumeType` / `MapToMouseMode` by name).
    Str,
    /// `PropertyType.Float`: `float(text)`, written as `str(value)`.
    Float,
    /// `PropertyType.Int`.
    Int,
    /// `PropertyType.Bool`: `True` / `False`.
    Bool,
    /// An enum whose stored text is not its name: (stored, name) pairs (`MouseButton`).
    Named(&'static [(&'static str, &'static str)]),
    /// Change Mode's `change_type`: a new type resets the target modes (the setter).
    ChangeType,
    /// Change Mode's `target_modes`: the `<target-mode>` entries; the setter checks the
    /// count for the type.
    TargetModes,
    /// Chain's `chain_sequences`: the ids of each `chain-<n>` container.
    ChainSequences,
}

/// One field of an action type.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// The Python attribute (the editor table's `field`).
    pub field: &'static str,
    /// The `<property>` name.
    pub property: &'static str,
    /// The `<property type=...>`.
    pub xml_type: &'static str,
    pub kind: Kind,
    /// `__init__`'s value, as stored text (None: `_from_xml` always reads it).
    pub default: Option<&'static str>,
}

const fn f(
    field: &'static str,
    property: &'static str,
    xml_type: &'static str,
    kind: Kind,
    default: Option<&'static str>,
) -> Field {
    Field {
        field,
        property,
        xml_type,
        kind,
        default,
    }
}

const fn s(field: &'static str, property: &'static str) -> Field {
    f(field, property, "string", Kind::Str, None)
}

const fn fl(field: &'static str, property: &'static str) -> Field {
    f(field, property, "float", Kind::Float, None)
}

const fn i(field: &'static str, property: &'static str) -> Field {
    f(field, property, "int", Kind::Int, None)
}

/// `MouseButton`: stored text, name.
const MOUSE_BUTTONS: &[(&str, &str)] = &[
    ("Left", "Left"),
    ("Right", "Right"),
    ("Middle", "Middle"),
    ("Forward", "Forward"),
    ("Back", "Back"),
    ("Wheel Up", "WheelUp"),
    ("Wheel Down", "WheelDown"),
];

/// `MouseButton` values, by name (the recorded events' identifiers).
pub const MOUSE_BUTTON_VALUES: &[(i64, &str)] = &[
    (1, "Left"),
    (2, "Right"),
    (3, "Middle"),
    (4, "Forward"),
    (5, "Back"),
    (10, "WheelUp"),
    (11, "WheelDown"),
];

/// Every table-driven action type's fields (simple.rs `MODELS`).
pub const FIELDS: &[(&str, &[Field])] = &[
    ("axis-delta", &[fl("change_threshold", "threshold")]),
    (
        "axis-sensitivity",
        &[
            s("shape", "shape"),
            s("gentle_end", "gentle-end"),
            i("curvature", "curvature"),
            i("output_range", "output-range"),
        ],
    ),
    (
        "chain",
        &[
            fl("timeout", "timeout"),
            f("chain_sequences", "", "", Kind::ChainSequences, None),
        ],
    ),
    (
        "change-mode",
        &[
            f(
                "change_type",
                "change-type",
                "string",
                Kind::ChangeType,
                None,
            ),
            f("target_modes", "", "", Kind::TargetModes, None),
        ],
    ),
    ("description", &[s("description", "description")]),
    (
        "double-tap",
        &[
            fl("threshold", "threshold"),
            s("activate_on", "activate-on"),
        ],
    ),
    (
        "dual-axis-deadzone",
        &[
            fl("inner_deadzone", "inner-deadzone"),
            s("label", "label"),
            fl("outer_deadzone", "outer-deadzone"),
        ],
    ),
    ("hat-buttons", &[i("button_count", "button-count")]),
    ("load-profile", &[s("profile_filename", "load-profile")]),
    (
        "map-to-logical-device",
        &[
            f(
                "logical_input_type",
                "logical-input-type",
                "input_type",
                Kind::Str,
                None,
            ),
            f(
                "axis_mode",
                "axis-mode",
                "axis_mode",
                Kind::Str,
                Some("absolute"),
            ),
            f(
                "axis_scaling",
                "axis-scaling",
                "float",
                Kind::Float,
                Some("1.0"),
            ),
            f(
                "button_inverted",
                "button-inverted",
                "bool",
                Kind::Bool,
                Some("False"),
            ),
            i("logical_input_id", "logical-input-id"),
        ],
    ),
    (
        "map-to-mouse",
        &[
            s("mode", "mode"),
            f(
                "button",
                "button",
                "string",
                Kind::Named(MOUSE_BUTTONS),
                Some("Left"),
            ),
            f("direction", "direction", "int", Kind::Int, Some("0")),
            f("min_speed", "min-speed", "int", Kind::Int, Some("50")),
            f("max_speed", "max-speed", "int", Kind::Int, Some("250")),
            f(
                "time_to_max_speed",
                "time-to-max-speed",
                "float",
                Kind::Float,
                Some("1.0"),
            ),
        ],
    ),
    (
        "map-to-vjoy",
        &[
            i("vjoy_device_id", "vjoy-device-id"),
            i("vjoy_input_id", "vjoy-input-id"),
            f(
                "vjoy_input_type",
                "vjoy-input-type",
                "input_type",
                Kind::Str,
                None,
            ),
            f(
                "axis_mode",
                "axis-mode",
                "axis_mode",
                Kind::Str,
                Some("absolute"),
            ),
            f(
                "axis_scaling",
                "axis-scaling",
                "float",
                Kind::Float,
                Some("1.0"),
            ),
            f(
                "button_inverted",
                "button-inverted",
                "bool",
                Kind::Bool,
                Some("False"),
            ),
            // 05 S185, S186: written only for a hat, and an Absolute axis; "" not set.
            f(
                "vjoy_hat_direction",
                "vjoy-hat-direction",
                "string",
                Kind::Str,
                Some(""),
            ),
            f(
                "axis_button_end",
                "axis-button-end",
                "string",
                Kind::Str,
                Some(""),
            ),
        ],
    ),
    (
        "map-to-xbox",
        &[
            i("xbox_device_id", "xbox-device-id"),
            f(
                "button_inverted",
                "button-inverted",
                "bool",
                Kind::Bool,
                Some("False"),
            ),
            s("trigger_range", "trigger-range"),
        ],
    ),
    (
        "merge-axis",
        &[s("label", "label"), s("operation", "operation")],
    ),
    ("pause-resume", &[s("operation", "operation")]),
    (
        "play-sound",
        &[s("sound_filename", "filename"), i("sound_volume", "volume")],
    ),
    ("root", &[]),
    (
        "run-command",
        &[s("executable", "executable"), s("arguments", "arguments")],
    ),
    ("smart-toggle", &[fl("delay", "delay")]),
    ("split-axis", &[fl("split_value", "split-value")]),
    (
        "tempo",
        &[
            fl("threshold", "threshold"),
            s("activate_on", "activate-on"),
        ],
    ),
    (
        "text-to-speech",
        &[
            s("text", "text"),
            s("queue_mode", "queue-mode"),
            fl("playback_rate", "playback-rate"),
            fl("playback_volume", "playback-volume"),
            fl("playback_pitch", "playback-pitch"),
        ],
    ),
];

/// The fields of an action type (None: not table-driven here).
pub fn fields_of(tag: &str) -> Option<&'static [Field]> {
    FIELDS.iter().find(|(t, _)| *t == tag).map(|(_, f)| *f)
}

/// The properties `_to_xml` left out but Python's object still holds, per action.
pub type Hidden = Vec<Element>;

fn bad_value(field: &Field) -> PyError {
    gremlin_py_error(
        "ProfileError",
        &format!("Property '{}' can't be read", field.property),
    )
}

fn property_name(p: &Element) -> String {
    p.child("name").and_then(Element::text).unwrap_or_default()
}

/// The field's property: in the action, else kept aside.
fn find<'a>(action: &'a Element, hidden: &'a [Element], name: &str) -> Option<&'a Element> {
    first_property(action, name).or_else(|| hidden.iter().find(|p| property_name(p) == name))
}

fn number(v: f64) -> Value {
    if v.is_nan() {
        Value::Null
    } else {
        serde_json::Number::from_f64(v).map_or(Value::Null, Value::Number)
    }
}

/// A stored text as the editor gets it.
fn value_of(field: &Field, text: &str) -> Result<Value, PyError> {
    Ok(match field.kind {
        Kind::Str | Kind::ChangeType => json!(text),
        Kind::Float => number(python_float(text).ok_or_else(|| bad_value(field))?),
        Kind::Int => json!(PyInt::parse(text)
            .and_then(|i| i.as_i64())
            .ok_or_else(|| bad_value(field))?),
        Kind::Bool => {
            json!(gremlin_core::action_write::parse_bool(Some(text))
                .ok_or_else(|| bad_value(field))?)
        }
        Kind::Named(pairs) => json!(pairs
            .iter()
            .find(|(stored, _)| *stored == text)
            .map(|(_, name)| *name)
            .ok_or_else(|| bad_value(field))?),
        Kind::TargetModes | Kind::ChainSequences => return Err(bad_value(field)),
    })
}

/// Change Mode's `<target-mode>` names, at any depth (`node.iter("target-mode")`).
fn target_modes(action: &Element) -> Vec<String> {
    fn walk(e: &Element, out: &mut Vec<String>) {
        for c in e.elements() {
            if c.tag == "target-mode" {
                out.push(
                    first_property(c, "name")
                        .and_then(|p| p.child("value"))
                        .and_then(Element::text)
                        .unwrap_or_default(),
                );
            } else {
                walk(c, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(action, &mut out);
    out
}

/// Chain's sequences: each `chain-<n>` container's ids, by `n` (one empty one when none).
fn chain_sequences(model: &ProfileModel, action: &Element) -> Vec<Vec<String>> {
    let sels = gremlin_core::action_tree::selectors(action);
    sels.iter()
        .map(|s| gremlin_core::action_tree::container_ids(model, action, s).unwrap_or_default())
        .collect()
}

fn read_one(
    model: &ProfileModel,
    action: &Element,
    hidden: &[Element],
    field: &Field,
) -> Result<Value, PyError> {
    match field.kind {
        Kind::TargetModes => return Ok(json!(target_modes(action))),
        Kind::ChainSequences => return Ok(json!(chain_sequences(model, action))),
        _ => {}
    }
    let property = find(action, hidden, field.property);
    if property.is_none() {
        if let Some(d) = field.default {
            return value_of(field, d);
        }
    }
    let text = raw_value(property, &[field.xml_type])
        .ok_or_else(|| bad_value(field))?
        .unwrap_or_default();
    value_of(field, &text)
}

/// Python `_simple_state`'s `fields`: each wanted field the action has.
pub fn read(
    model: &ProfileModel,
    tag: &str,
    action: &Element,
    hidden: &[Element],
    wanted: &[String],
) -> Result<Map<String, Value>, PyError> {
    let mut out = Map::new();
    let Some(table) = fields_of(tag) else {
        return Ok(out);
    };
    for name in wanted {
        if let Some(field) = table.iter().find(|f| f.field == name) {
            out.insert(name.clone(), read_one(model, action, hidden, field)?);
        }
    }
    Ok(out)
}

/// Python `property_to_string` of an editor value.
fn text_of(field: &Field, value: &Value) -> Result<String, PyError> {
    let wrong = || {
        gremlin_py_error(
            "ProfileError",
            &format!(
                "Property '{}' has wrong type, got '{value}'",
                field.property
            ),
        )
    };
    Ok(match (field.kind, value) {
        (Kind::Str | Kind::ChangeType, Value::String(s)) => s.clone(),
        (Kind::Float, Value::Number(n)) => float_repr(n.as_f64().ok_or_else(wrong)?),
        (Kind::Float, Value::Null) => float_repr(f64::NAN),
        (Kind::Int, Value::Number(n)) => n.as_i64().ok_or_else(wrong)?.to_string(),
        (Kind::Bool, Value::Bool(b)) => if *b { "True" } else { "False" }.to_owned(),
        (Kind::Named(pairs), Value::String(name)) => pairs
            .iter()
            .find(|(_, n)| n == name)
            .map(|(stored, _)| (*stored).to_owned())
            .ok_or_else(|| py_error("KeyError", format!("'{name}'")))?,
        _ => return Err(wrong()),
    })
}

/// Puts `text` into the property `name` (made with its type when missing).
pub fn set_property(action: &mut Element, name: &str, xml_type: &str, text: &str) {
    for node in &mut action.children {
        let Node::Element(p) = node else { continue };
        if p.tag != "property" || property_name(p) != name {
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

fn set_target_modes(action: &mut Element, modes: &[String]) {
    action
        .children
        .retain(|n| !matches!(n, Node::Element(e) if e.tag == "target-mode"));
    for m in modes {
        let mut t = Element::new("target-mode");
        t.children
            .push(Node::Element(property_node("string", "name", m)));
        action.children.push(Node::Element(t));
    }
}

fn set_chain(action: &mut Element, sequences: &[Vec<String>]) {
    let first = action.children.iter().position(
        |n| matches!(n, Node::Element(e) if e.tag.starts_with("chain-") && e.attributes.is_empty()),
    );
    action.children.retain(
        |n| !matches!(n, Node::Element(e) if e.tag.starts_with("chain-") && e.attributes.is_empty()),
    );
    let at = first.unwrap_or(0).min(action.children.len());
    for (k, seq) in sequences.iter().enumerate().rev() {
        let mut c = Element::new(&format!("chain-{k}"));
        for id in seq {
            c.children
                .push(Node::Element(Element::with_text("action-id", id)));
        }
        action.children.insert(at, Node::Element(c));
    }
}

/// What a write needs beyond the action.
pub struct WriteCx<'a> {
    /// The profile's first mode (Change Mode's reset).
    pub first_mode: &'a str,
    /// The ids in the library (the write hook reads the children through it).
    pub has_action: &'a dyn Fn(&str) -> bool,
}

/// The action with every field present: the XML's, else kept aside, else the default.
fn whole(action: &Element, hidden: &[Element], table: &[Field]) -> Element {
    let mut out = action.clone();
    for field in table {
        if field.property.is_empty() || first_property(&out, field.property).is_some() {
            continue;
        }
        if let Some(p) = hidden.iter().find(|p| property_name(p) == field.property) {
            out.children.push(Node::Element(p.clone()));
        } else if let Some(d) = field.default {
            out.children.push(Node::Element(property_node(
                field.xml_type,
                field.property,
                d,
            )));
        }
    }
    out
}

/// One field written into the whole action (Python's attribute assignment and setter).
fn write_one(
    action: &mut Element,
    field: &Field,
    value: &Value,
    cx: &WriteCx<'_>,
) -> Result<Vec<String>, PyError> {
    match field.kind {
        Kind::ChangeType => {
            let new = value.as_str().ok_or_else(|| bad_value(field))?;
            let old = first_property(action, field.property)
                .and_then(|p| p.child("value"))
                .and_then(Element::text)
                .unwrap_or_default();
            if new != old {
                set_property(action, field.property, field.xml_type, new);
                match new {
                    "Switch" | "Temporary" => {
                        set_target_modes(action, &[cx.first_mode.to_owned()]);
                    }
                    _ => set_target_modes(action, &[]),
                }
            }
        }
        Kind::TargetModes => {
            let modes: Vec<String> = value
                .as_array()
                .ok_or_else(|| bad_value(field))?
                .iter()
                .map(|m| m.as_str().unwrap_or_default().to_owned())
                .collect();
            let kind = first_property(action, "change-type")
                .and_then(|p| p.child("value"))
                .and_then(Element::text)
                .unwrap_or_default();
            if !modes.is_empty() && matches!(kind.as_str(), "Previous" | "Unwind") {
                return Err(gremlin_py_error(
                    "GremlinError",
                    "Too many modes for change type",
                ));
            }
            if modes.len() != 1 && matches!(kind.as_str(), "Switch" | "Temporary") {
                return Err(gremlin_py_error(
                    "GremlinError",
                    "Incorrect number of modes for change type",
                ));
            }
            set_target_modes(action, &modes);
        }
        Kind::ChainSequences => {
            let new: Vec<Vec<String>> = value
                .as_array()
                .ok_or_else(|| bad_value(field))?
                .iter()
                .map(|l| {
                    l.as_array()
                        .map(|ids| {
                            ids.iter()
                                .map(|id| id.as_str().unwrap_or_default().to_owned())
                                .collect()
                        })
                        .unwrap_or_default()
                })
                .collect();
            let old: Vec<String> = xml_actions::child_ids(action);
            set_chain(action, &new);
            // `_actions_by_id`: the actions the rule took out, for library.release.
            let left: std::collections::HashSet<&String> = new.iter().flatten().collect();
            let mut released: Vec<String> = Vec::new();
            for id in old {
                if !left.contains(&id) && !released.contains(&id) {
                    released.push(id);
                }
            }
            return Ok(released);
        }
        _ => {
            let text = text_of(field, value)?;
            set_property(action, field.property, field.xml_type, &text);
        }
    }
    Ok(Vec::new())
}

/// Python `_simple_write`: the changed fields into the action, in order (an assignment
/// that raises stops the rest; the ones before it stay), then the action as `_to_xml`
/// writes it. Gives the new action, the properties to keep aside, the ids a list field
/// took out (for `library.release`) and the error, if one was raised.
pub fn write(
    rules: Option<&gremlin_core::profile_model::ActionRules>,
    tag: &str,
    action: &Element,
    hidden: &[Element],
    values: &Map<String, Value>,
    cx: &WriteCx<'_>,
) -> (Element, Hidden, Vec<String>, Option<PyError>) {
    let Some(table) = fields_of(tag) else {
        return (
            action.clone(),
            hidden.to_vec(),
            Vec::new(),
            Some(py_error("KeyError", format!("'{tag}'"))),
        );
    };
    let mut full = whole(action, hidden, table);
    let mut released = Vec::new();
    let mut error = None;
    for (name, value) in values {
        let Some(field) = table.iter().find(|f| f.field == name) else {
            error = Some(py_error(
                "AttributeError",
                format!("object has no attribute '{name}'"),
            ));
            break;
        };
        match write_one(&mut full, field, value, cx) {
            Ok(r) => released.extend(r),
            Err(e) => {
                error = Some(e);
                break;
            }
        }
    }
    let (written, kept) = canonical(rules, &full, cx);
    (written, kept, released, error)
}

/// The action as `_to_xml` writes it, and the properties that leaves out.
pub fn canonical(
    rules: Option<&gremlin_core::profile_model::ActionRules>,
    full: &Element,
    cx: &WriteCx<'_>,
) -> (Element, Hidden) {
    let env: &dyn WriteEnv = &NoWriteEnv;
    let ctx = WriteCtx {
        has_action: cx.has_action,
        env,
    };
    match rules.map(|r| r.write(full, &ctx)) {
        Some(Written::Node(node)) => {
            let names: Vec<String> = node
                .elements()
                .filter(|e| e.tag == "property")
                .map(property_name)
                .collect();
            let kept = full
                .elements()
                .filter(|e| e.tag == "property" && !names.contains(&property_name(e)))
                .cloned()
                .collect();
            (node, kept)
        }
        _ => (full.clone(), Vec::new()),
    }
}

/// The `ActionActivationMode` name of the action's `activation-mode`.
pub fn activation_name(action: &Element) -> &'static str {
    match gremlin_core::action_write::read_activation_mode(action) {
        Some("press") => "Press",
        Some("release") => "Release",
        Some("deactivated") => "Deactivated",
        Some("disallowed") => "Disallowed",
        _ => "Both",
    }
}

/// The action's `action-label`.
pub fn label(action: &Element) -> String {
    gremlin_core::action_write::read_string(action, "action-label").unwrap_or_default()
}

pub fn set_label(action: &mut Element, value: &str) {
    set_property(action, "action-label", "string", value);
}

pub fn set_activation(action: &mut Element, stored: &str) {
    set_property(action, "activation-mode", "activation-mode", stored);
}

/// Hat Buttons' `set_button_count(count)`: the directions both counts have keep their
/// actions; the others' containers go.
pub fn set_hat_count(action: &mut Element, count: i64) -> Result<(), PyError> {
    let names: &[&str] = match count {
        4 => &["North", "East", "South", "West", "Center"],
        8 => &[
            "North",
            "North-East",
            "East",
            "South-East",
            "South",
            "South-West",
            "West",
            "North-West",
            "Center",
        ],
        _ => {
            return Err(gremlin_py_error(
                "GremlinError",
                &format!("Invalid button count {count} for HatButtons"),
            ))
        }
    };
    let old: Vec<(String, Element)> = action
        .elements()
        .filter(|e| e.tag != "property" && xml_actions::is_container(e))
        .map(|e| (e.tag.clone(), e.clone()))
        .collect();
    action.children.retain(
        |n| !matches!(n, Node::Element(e) if e.tag != "property" && xml_actions::is_container(e)),
    );
    set_property(action, "button-count", "int", &count.to_string());
    for name in names {
        let kept = old
            .iter()
            .find(|(t, _)| t == name)
            .map(|(_, e)| e.clone())
            .unwrap_or_else(|| Element::new(name));
        action.children.push(Node::Element(kept));
    }
    Ok(())
}

/// Hat Buttons' `actions_dropped_by(count)`: actions in directions `count` doesn't have.
pub fn hat_dropped_by(model: &ProfileModel, action: &Element, count: i64) -> i64 {
    let keep: &[&str] = match count {
        4 => &["North", "East", "South", "West", "Center"],
        8 => &[
            "North",
            "North-East",
            "East",
            "South-East",
            "South",
            "South-West",
            "West",
            "North-West",
            "Center",
        ],
        _ => &[],
    };
    gremlin_core::action_tree::selectors(action)
        .iter()
        .filter(|s| !keep.contains(&s.as_str()))
        .map(|s| {
            gremlin_core::action_tree::container_ids(model, action, s)
                .map_or(0, |ids| ids.len() as i64)
        })
        .sum()
}
