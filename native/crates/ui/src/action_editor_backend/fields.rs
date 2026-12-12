// SPDX-License-Identifier: GPL-3.0-only

//! A table-driven editor's fields over the action's XML (Python `_simple_state` and
//! `_simple_write` over the data object: the attribute `_from_xml` read from a
//! `<property>`, written back as `_to_xml` writes it).
//!
//! The pattern (each action type is one [`FIELDS`] entry): a field (the Python attribute
//! the editor's table names) is a `<property>` of the action, read as `read_property`
//! reads it (a missing one is `_from_xml`'s default) and given to the editor as
//! `_field_value` gives it (an enum kept by its stored text, a text enum by its value,
//! another enum by its name); a write puts Python's `property_to_string` text back into
//! that property (made, with its `type`, when the file left it out). A field that isn't a
//! plain property (Chain's sequences, Change Mode's target modes) has its own kind.

use serde_json::{json, Map, Value};

use gremlin_core::action_write::{first_property, property_node, raw_value};
use gremlin_core::profile_xml::{py_float, Element, Node};
use gremlin_core::pyfloat::{python_float, PyInt};

use crate::action_editor_host::PyError;

use super::py_error;

/// How a field is stored and given to the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `PropertyType.String`: the text as it is.
    Str,
    /// `PropertyType.Float`: `float(text)`, written as `str(value)`.
    Float,
    /// `PropertyType.Int`.
    Int,
    /// `PropertyType.Bool`: `True` / `False`.
    Bool,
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
    /// `_from_xml`'s value for a missing property, as JSON text (None: it must be there).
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

/// Every table-driven action type's fields (simple.rs `MODELS`).
pub const FIELDS: &[(&str, &[Field])] = &[
    (
        "description",
        &[f("description", "description", "string", Kind::Str, None)],
    ),
    ("root", &[]),
];

/// The fields of an action type (None: not table-driven here).
pub fn fields_of(tag: &str) -> Option<&'static [Field]> {
    FIELDS.iter().find(|(t, _)| *t == tag).map(|(_, f)| *f)
}

fn bad_value(field: &Field) -> PyError {
    py_error(
        "ProfileError",
        format!("Property '{}' can't be read", field.property),
    )
}

/// A field's value as the editor gets it.
fn read_one(action: &Element, field: &Field) -> Result<Value, PyError> {
    let property = first_property(action, field.property);
    if property.is_none() {
        if let Some(d) = field.default {
            return serde_json::from_str(d).map_err(|_| bad_value(field));
        }
    }
    let text = raw_value(property, &[field.xml_type])
        .ok_or_else(|| bad_value(field))?
        .unwrap_or_default();
    Ok(match field.kind {
        Kind::Str => json!(text),
        Kind::Float => {
            let v = python_float(&text).ok_or_else(|| bad_value(field))?;
            if v.is_nan() {
                Value::Null
            } else {
                serde_json::Number::from_f64(v).map_or(Value::Null, Value::Number)
            }
        }
        Kind::Int => {
            let v = PyInt::parse(&text)
                .and_then(|i| i.as_i64())
                .ok_or_else(|| bad_value(field))?;
            json!(v)
        }
        Kind::Bool => {
            json!(gremlin_core::action_write::parse_bool(Some(&text))
                .ok_or_else(|| bad_value(field))?)
        }
    })
}

/// Python `_simple_state`'s `fields`: each wanted field the action has.
pub fn read(tag: &str, action: &Element, wanted: &[String]) -> Result<Map<String, Value>, PyError> {
    let mut out = Map::new();
    let Some(table) = fields_of(tag) else {
        return Ok(out);
    };
    for name in wanted {
        if let Some(field) = table.iter().find(|f| f.field == name) {
            out.insert(name.clone(), read_one(action, field)?);
        }
    }
    Ok(out)
}

/// Python `property_to_string` of an editor value.
fn text_of(field: &Field, value: &Value) -> Result<String, PyError> {
    let wrong = || {
        py_error(
            "ProfileError",
            format!(
                "Property '{}' has wrong type, got '{value}'",
                field.property
            ),
        )
    };
    Ok(match (field.kind, value) {
        (Kind::Str, Value::String(s)) => s.clone(),
        (Kind::Float, Value::Number(n)) => py_float(n.as_f64().ok_or_else(wrong)?),
        (Kind::Float, Value::Null) => py_float(f64::NAN),
        (Kind::Int, Value::Number(n)) => n.as_i64().ok_or_else(wrong)?.to_string(),
        (Kind::Bool, Value::Bool(b)) => if *b { "True" } else { "False" }.to_owned(),
        _ => return Err(wrong()),
    })
}

/// Puts `text` into the property `name` (made with its type when missing).
pub fn set_property(action: &mut Element, name: &str, xml_type: &str, text: &str) {
    for node in &mut action.children {
        let Node::Element(p) = node else { continue };
        if p.tag != "property" || p.child("name").and_then(Element::text).as_deref() != Some(name) {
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

/// Python `_simple_write`: the changed fields into the action. Returns the ids a list
/// field took out (for the `library.release` that follows).
pub fn write(
    tag: &str,
    action: &mut Element,
    values: &Map<String, Value>,
) -> Result<Vec<String>, PyError> {
    let table = fields_of(tag).ok_or_else(|| py_error("KeyError", format!("'{tag}'")))?;
    for (name, value) in values {
        let field = table
            .iter()
            .find(|f| f.field == name)
            .ok_or_else(|| py_error("AttributeError", format!("no field '{name}'")))?;
        let text = text_of(field, value)?;
        set_property(action, field.property, field.xml_type, &text);
    }
    Ok(Vec::new())
}

/// The `ActionActivationMode` name of the action's `activation-mode`.
pub fn activation_name(action: &Element) -> &'static str {
    match gremlin_core::action_write::read_activation_mode(action) {
        Some("both") => "Both",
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
