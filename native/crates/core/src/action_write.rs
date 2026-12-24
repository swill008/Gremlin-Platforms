// SPDX-License-Identifier: GPL-3.0-only

//! The shared pieces of the action write hooks (RUST-GMAP-DIFFS): what the
//! old program's property readers and writers do, so each action type's hook in
//! `gremlin_actions` reads and writes its XML the same way. `None` from a reader is an
//! error in the old program (the action fails to load and a `.gmap` leaves it out).

use crate::profile_xml::{py_bool, Element, Node};
use crate::py_repr::float_repr;
use crate::pyfloat::python_float;
pub use crate::pyfloat::PyInt;

/// The two properties every box's settings end with, in this order: `ActionRules::write` puts
/// them after the kind's own (`to_xml` appends them last).
pub const LABEL_AND_MODE: [&str; 2] = ["action-label", "activation-mode"];

/// Whether `element` is the box's label or activation mode property ([`LABEL_AND_MODE`]).
pub fn is_label_or_mode(element: &Element) -> bool {
    element.tag == "property"
        && element
            .child("name")
            .and_then(Element::text)
            .is_some_and(|name| LABEL_AND_MODE.contains(&name.as_str()))
}

/// The first `<property>` whose `<name>` is `name` (`./property/name[.='name']/..`).
pub fn first_property<'a>(action: &'a Element, name: &str) -> Option<&'a Element> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
}

/// Every `<property>` named `name` (`read_properties`).
pub fn all_properties<'a>(action: &'a Element, name: &str) -> Vec<&'a Element> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .filter(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .collect()
}

/// What the old property writer did, up to the conversion: the property must exist, have a `<value>`
/// and a `type` among `kinds`. The inner `None` is a value with no text (`v_node.text`
/// is None).
pub fn raw_value(property: Option<&Element>, kinds: &[&str]) -> Option<Option<String>> {
    let property = property?;
    let value = property.child("value")?;
    let kind = property.attribute("type")?;
    if !kinds.contains(&kind) {
        return None;
    }
    Some(value.text().filter(|t| !t.is_empty()))
}

/// `read_property(.., String)` (and Selection): no text reads as "".
pub fn read_string(action: &Element, name: &str) -> Option<String> {
    Some(raw_value(first_property(action, name), &["string"])?.unwrap_or_default())
}

/// Like [`read_string`] for a type list (`[PropertyType.String, ...]`).
pub fn read_text_of(action: &Element, name: &str, kinds: &[&str]) -> Option<String> {
    Some(raw_value(first_property(action, name), kinds)?.unwrap_or_default())
}

/// `read_property(.., Int)`: an integer read from the text (None: no text).
pub fn read_int(action: &Element, name: &str) -> Option<PyInt> {
    PyInt::parse(&raw_value(first_property(action, name), &["int"])??)
}

/// `read_property(.., Float)`: a float read from the text.
pub fn read_float(action: &Element, name: &str) -> Option<f64> {
    python_float(&raw_value(first_property(action, name), &["float"])??)
}

/// `read_property(.., Bool)`: `parse_bool(text, False)`.
pub fn read_bool(action: &Element, name: &str) -> Option<bool> {
    parse_bool(raw_value(first_property(action, name), &["bool"])?.as_deref())
}

/// `util.parse_bool(value, False)`: None is a profile error.
pub fn parse_bool(text: Option<&str>) -> Option<bool> {
    // No text (`<value/>`) is the default, False.
    let Some(text) = text else {
        return Some(false);
    };
    if !text.is_empty() && text.chars().all(char::is_numeric) {
        // `int()` of a numeric string of digits other than 0-9 reads those digits too;
        // only the ASCII ones are read here.
        return match PyInt::parse(text)?.as_i64()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
    }
    match crate::pytext::lower(text).as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// `read_property(.., ActionActivationMode)` as the text `to_string` writes back.
pub fn read_activation_mode(action: &Element) -> Option<&'static str> {
    let text = raw_value(
        first_property(action, "activation-mode"),
        &["activation-mode"],
    )??;
    ["deactivated", "press", "release", "both", "disallowed"]
        .into_iter()
        .find(|m| *m == text)
}

/// `read_property(.., Bool)` with a default for a missing property
/// (`read_property(node, name, type, default)`): a missing property is the default, a
/// present one must read.
pub fn read_bool_or(action: &Element, name: &str, default: bool) -> Option<bool> {
    match first_property(action, name) {
        None => Some(default),
        Some(_) => read_bool(action, name),
    }
}

/// The same for an int.
pub fn read_int_or(action: &Element, name: &str, default: PyInt) -> Option<PyInt> {
    match first_property(action, name) {
        None => Some(default),
        Some(_) => read_int(action, name),
    }
}

/// The same for a float.
pub fn read_float_or(action: &Element, name: &str, default: f64) -> Option<f64> {
    match first_property(action, name) {
        None => Some(default),
        Some(_) => read_float(action, name),
    }
}

/// The same for a string.
pub fn read_string_or(action: &Element, name: &str, default: &str) -> Option<String> {
    match first_property(action, name) {
        None => Some(default.to_owned()),
        Some(_) => read_string(action, name),
    }
}

/// `str(uuid.UUID(text))`: lower case with hyphens; None when `uuid.UUID` raises.
pub fn py_uuid(text: &str) -> Option<String> {
    let mut hex = text.replace("urn:", "").replace("uuid:", "");
    hex = hex.trim_matches(|c| c == '{' || c == '}').replace('-', "");
    if hex.chars().count() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let h = hex.to_ascii_lowercase();
    Some(format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    ))
}

/// `util.read_action_id`: the action element's `id`.
pub fn read_action_id(action: &Element) -> Option<String> {
    if action.tag != "action" {
        return None;
    }
    py_uuid(action.attribute("id")?)
}

/// `util.create_action_node(type, id)`.
pub fn action_node(tag: &str, id: &str) -> Element {
    let mut node = Element::new("action");
    node.set_attribute("id", id);
    node.set_attribute("type", tag);
    node
}

/// `util.create_property_node` with the value already as its text form.
pub fn property_node(kind: &str, name: &str, value: &str) -> Element {
    crate::profile_model::actions::property(kind, name, value)
}

pub fn string_prop(name: &str, value: &str) -> Element {
    property_node("string", name, value)
}

pub fn int_prop(name: &str, value: &PyInt) -> Element {
    property_node("int", name, &value.text())
}

pub fn float_prop(name: &str, value: f64) -> Element {
    property_node("float", name, &float_repr(value))
}

pub fn bool_prop(name: &str, value: bool) -> Element {
    property_node("bool", name, py_bool(value))
}

/// Appends each property to the node, in order.
pub fn push_all(node: &mut Element, children: impl IntoIterator<Item = Element>) {
    for child in children {
        node.children.push(Node::Element(child));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_bool_value_is_false() {
        assert_eq!(parse_bool(None), Some(false));
        assert_eq!(parse_bool(Some("٢")), None);
        assert_eq!(parse_bool(Some("TRUE")), Some(true));
    }
}

#[cfg(test)]
mod parity_tests;
