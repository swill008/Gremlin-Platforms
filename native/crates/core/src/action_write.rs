// SPDX-License-Identifier: GPL-3.0-only

//! The shared pieces of the action write hooks (RUST-GMAP-DIFFS): what Python's
//! `util.read_property` and `util.create_property_node` do, so each action type's hook in
//! `gremlin_actions` reads its XML as `_from_xml` does and writes it as `_to_xml` does.
//! `None` from a reader is a Python exception (the action fails to load and a
//! `.gmap` leaves it out).
//!
//! Reference: `gremlin/util.py` (`read_property`, `_process_property`, `parse_bool`,
//! `create_property_node`, `read_action_ids`, `create_action_ids`, `read_action_id`) and
//! `gremlin/base_classes.py` (`AbstractActionData.from_xml` / `to_xml`).

use crate::profile_xml::{py_bool, py_float, Element, Node};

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

/// `_process_property` up to the conversion: the property must exist, have a `<value>`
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

/// `read_property(.., Int)`: Python `int(text)` (None: no text is a TypeError).
pub fn read_int(action: &Element, name: &str) -> Option<PyInt> {
    PyInt::parse(&raw_value(first_property(action, name), &["int"])??)
}

/// `read_property(.., Float)`: Python `float(text)`.
pub fn read_float(action: &Element, name: &str) -> Option<f64> {
    parse_py_float(&raw_value(first_property(action, name), &["float"])??)
}

/// `read_property(.., Bool)`: `parse_bool(text, False)`.
pub fn read_bool(action: &Element, name: &str) -> Option<bool> {
    parse_bool(raw_value(first_property(action, name), &["bool"])?.as_deref())
}

/// `util.parse_bool(value, False)`: None is Python's `ProfileError`.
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

/// A Python `int`: sign and decimal digits, no leading zeros (any size).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyInt {
    negative: bool,
    digits: String,
}

impl PyInt {
    pub fn from_i64(value: i64) -> Self {
        Self {
            negative: value < 0,
            digits: value.unsigned_abs().to_string(),
        }
    }

    /// Python `int(text)`: whitespace around, `+`/`-`, decimal digits of any script with
    /// single `_` between digits.
    pub fn parse(text: &str) -> Option<Self> {
        let ascii = ascii_number_text(text)?;
        let t = crate::pytext::strip(&ascii);
        let (negative, body) = match t.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, t.strip_prefix('+').unwrap_or(t)),
        };
        if body.is_empty()
            || body.starts_with('_')
            || body.ends_with('_')
            || body.contains("__")
            || !body.chars().all(|c| c.is_ascii_digit() || c == '_')
        {
            return None;
        }
        let digits: String = body.chars().filter(|c| *c != '_').collect();
        let trimmed = digits.trim_start_matches('0');
        let digits = if trimmed.is_empty() { "0" } else { trimmed };
        Some(Self {
            negative: negative && digits != "0",
            digits: digits.to_owned(),
        })
    }

    /// `str(int)`.
    pub fn text(&self) -> String {
        if self.negative {
            format!("-{}", self.digits)
        } else {
            self.digits.clone()
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        self.text().parse().ok()
    }

    /// `float(int)` (None: Python raises OverflowError).
    pub fn as_f64(&self) -> Option<f64> {
        let v: f64 = self.text().parse().ok()?;
        v.is_finite().then_some(v)
    }

    /// `max(low, min(high, self))` kept exact for any size.
    pub fn clamp(&self, low: i64, high: i64) -> i64 {
        match self.as_i64() {
            Some(v) => v.clamp(low, high),
            None if self.negative => low,
            None => high,
        }
    }
}

/// What CPython does to the text before `int()` and `float()` read it
/// (`_PyUnicode_TransformDecimalAndSpaceToASCII`): white space becomes a space, a decimal
/// digit of any script its ASCII digit; any other non-ASCII character fails the read.
fn ascii_number_text(text: &str) -> Option<String> {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                Some(c)
            } else if crate::pytext::is_space(c) {
                Some(' ')
            } else {
                crate::pytext::decimal_digit(c).and_then(|d| char::from_digit(d, 10))
            }
        })
        .collect()
}

/// Python `float(text)`: whitespace around, `_` between digits, `inf`, `infinity`, `nan`.
pub fn parse_py_float(text: &str) -> Option<f64> {
    let ascii = ascii_number_text(text)?;
    let t = crate::pytext::strip(&ascii);
    if t.is_empty() {
        return None;
    }
    let chars: Vec<char> = t.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == '_' {
            let before = i.checked_sub(1).map(|j| chars[j]);
            let after = chars.get(i + 1).copied();
            if !(before.is_some_and(|b| b.is_ascii_digit())
                && after.is_some_and(|a| a.is_ascii_digit()))
            {
                return None;
            }
        }
    }
    let cleaned: String = t.chars().filter(|c| *c != '_').collect();
    // Rust reads the same forms Python does (`1e5`, `.5`, `5.`, `+1`, `inf`, `infinity`,
    // `nan`, any case); it also reads nothing Python refuses.
    cleaned.parse::<f64>().ok()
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

/// `util.read_action_ids`: every `<action-id>` below the node (any depth), in order.
pub fn read_action_ids(node: &Element) -> Option<Vec<String>> {
    fn walk(node: &Element, out: &mut Vec<Option<String>>) {
        for child in node.elements() {
            if child.tag == "action-id" {
                out.push(
                    child
                        .text()
                        .filter(|t| !t.is_empty())
                        .and_then(|t| py_uuid(&t)),
                );
            }
            walk(child, out);
        }
    }
    let mut found = Vec::new();
    walk(node, &mut found);
    found.into_iter().collect()
}

/// `util.create_action_node(type, id)`.
pub fn action_node(tag: &str, id: &str) -> Element {
    let mut node = Element::new("action");
    node.set_attribute("id", id);
    node.set_attribute("type", tag);
    node
}

/// `util.create_action_ids(name, ids)`.
pub fn action_ids_node(name: &str, ids: &[String]) -> Element {
    let mut node = Element::new(name);
    for id in ids {
        node.children
            .push(Node::Element(Element::with_text("action-id", id)));
    }
    node
}

/// `util.create_property_node` with the value already as Python's `str()` of it.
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
    property_node("float", name, &py_float(value))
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
    fn python_int_reads_other_scripts_digits_and_python_white_space() {
        assert_eq!(
            PyInt::parse("\u{1c} +٣٤ \u{1f}").map(|v| v.text()),
            Some("34".into())
        );
        assert_eq!(PyInt::parse("１_０").map(|v| v.text()), Some("10".into()));
        assert_eq!(
            PyInt::parse("\u{3000}-0\u{a0}").map(|v| v.text()),
            Some("0".into())
        );
        assert!(PyInt::parse("1__0").is_none());
        assert!(PyInt::parse("0x10").is_none());
        assert!(PyInt::parse("½").is_none());
    }

    #[test]
    fn python_float_reads_other_scripts_digits_and_python_white_space() {
        assert_eq!(parse_py_float("\u{1e}٣.٥\u{1d}"), Some(3.5));
        assert_eq!(parse_py_float(" Infinity\u{85}"), Some(f64::INFINITY));
        assert!(parse_py_float("1_.5").is_none());
        assert!(parse_py_float("\u{1c}").is_none());
    }

    #[test]
    fn an_empty_bool_value_is_false() {
        assert_eq!(parse_bool(None), Some(false));
        assert_eq!(parse_bool(Some("٢")), None);
        assert_eq!(parse_bool(Some("TRUE")), Some(true));
    }
}
