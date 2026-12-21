// SPDX-License-Identifier: GPL-3.0-only

//! Small helpers: Python-alike text and number rules, local time, and the XML text readers.

use super::*;

// ---- Python-alike helpers --------------------------------------------------------

/// Python truthiness of a JSON value.
pub(super) fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

use crate::py_repr::value_str as py_str_owner;

/// `str(v)`.
pub(super) fn py_str(v: &Value) -> String {
    py_str_owner(v)
}

/// A value as History's Before and After show it (gripe 100): a switch reads Off / On, not
/// Python's False / True.
pub fn shown_value(v: &Value) -> String {
    match v {
        Value::Bool(true) => "On".to_owned(),
        Value::Bool(false) => "Off".to_owned(),
        other => py_str(other),
    }
}

/// "button" -> "Button".
pub(super) fn capitalize_word(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// A property value as the action lines show it: a switch (stored as text, "True" or
/// "False") reads Off / On.
pub(super) fn shown_property(value: &str) -> &str {
    match value {
        "True" | "true" => "On",
        "False" | "false" => "Off",
        other => other,
    }
}

/// `str(v or "")`.
pub(super) fn py_or_empty(v: Option<&Value>) -> String {
    match v {
        Some(v) if truthy(v) => py_str(v),
        _ => String::new(),
    }
}

/// `_norm`: case, spacing and a GUID's braces don't matter.
pub(super) fn norm(v: Option<&Value>) -> String {
    py_or_empty(v)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(['{', '}'])
        .to_lowercase()
}

/// `_id`: a device id for comparing.
pub(super) fn id_of(v: Option<&Value>) -> String {
    norm(v).replace('-', "")
}

pub(super) fn str_of<'a>(m: &'a Entry, key: &str) -> &'a str {
    m.get(key).and_then(Value::as_str).unwrap_or("")
}

pub(super) fn obj(v: Option<&Value>) -> Option<&Entry> {
    v.and_then(Value::as_object)
}

/// A side the window reads as an object; any other type reads as not there.
pub(super) fn side_of(v: Option<&Value>) -> Option<&Entry> {
    obj(v)
}

/// Python `round` (half to even) for display sizes.
pub(super) fn py_round(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// Python `float(v)` for a stored value: a number, a bool, or a string of
/// one (surrounding spaces allowed); None where Python would raise.
pub(super) fn py_float(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::String(s) => crate::pyfloat::python_float(s),
        _ => None,
    }
}

/// Python `int(v or 0)` for a stored count; 0 where Python would raise.
pub(super) fn py_int_or_zero(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .unwrap_or(0),
        Some(Value::Bool(b)) => i64::from(*b),
        Some(Value::String(s)) => crate::pyfloat::python_int(s).unwrap_or(0),
        _ => 0,
    }
}

/// Python `float(entry.get("at") or 0)`.
pub(super) fn at_of(entry: &Entry) -> f64 {
    match entry.get("at") {
        Some(v) if truthy(v) => py_float(v).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Python `entry.get("at", 0)` read by `_when`: a missing `at` is 0, an
/// unreadable one is None (shown as "").
pub fn at_shown(entry: &Entry) -> Option<f64> {
    entry.get("at").map_or(Some(0.0), py_float)
}

// ---- local time -------------------------------------------------------------------

/// (year, month, day, hour, minute, second) of a Unix time shifted by `offset`.
pub(super) fn civil(at: f64, offset: i64) -> Option<(i64, u32, u32, u32, u32, u32)> {
    if !at.is_finite() || at.abs() >= 1e11 {
        return None;
    }
    let secs = at.floor() as i64 + offset;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    Some((
        y,
        m,
        d,
        (rem / 3600) as u32,
        (rem % 3600 / 60) as u32,
        (rem % 60) as u32,
    ))
}

pub(super) fn days_of(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `str(v or default)`.
pub(super) fn py_or_default(v: Option<&Value>, default: &str) -> String {
    let s = py_or_empty(v);
    if s.is_empty() {
        default.to_string()
    } else {
        s
    }
}

pub(super) fn is_cleared(entry: &Entry) -> bool {
    str_of(entry, "kind") == CLEARED_KIND
}

/// Only the newest SNAPSHOTS saves of each profile keep the whole profile
/// (kept as Python has it: it looks at `kind == "profile"`).
pub(super) fn trim_snapshots(kept: &mut [Entry]) {
    let mut order: Vec<usize> = (0..kept.len()).collect();
    order.sort_by(|a, b| at_of(&kept[*b]).total_cmp(&at_of(&kept[*a])));
    let mut seen: HashMap<String, usize> = HashMap::new();
    for i in order {
        if str_of(&kept[i], "kind") != "profile" {
            continue;
        }
        let name = py_or_empty(obj(kept[i].get("subject")).and_then(|s| s.get("profile")));
        let n = seen.entry(name).or_insert(0);
        *n += 1;
        if *n > SNAPSHOTS {
            kept[i].insert("before".into(), Value::Null);
            kept[i].insert("after".into(), Value::Null);
        }
    }
}

/// Kept file names an entry points at ({"keptFile": name} anywhere), walked
/// without recursion.
pub(super) fn file_refs(value: &Value, found: &mut HashSet<String>) {
    let mut stack = vec![value];
    while let Some(item) = stack.pop() {
        match item {
            Value::Object(m) => {
                if let Some(Value::String(name)) = m.get("keptFile") {
                    if !name.is_empty() {
                        found.insert(name.clone());
                    }
                }
                stack.extend(m.values());
            }
            Value::Array(a) => stack.extend(a.iter()),
            _ => {}
        }
    }
}

pub fn size_text(size: i64) -> String {
    if size >= 1024 * 1024 {
        format!("{} MB", py_round(size as f64 / (1024.0 * 1024.0)))
    } else if size >= 1024 {
        format!("{} KB", py_round(size as f64 / 1024.0))
    } else {
        format!("{size} bytes")
    }
}

pub(super) fn is_uuid(s: &str) -> bool {
    let groups: Vec<&str> = s.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(super) fn elem_children<'a, 'i>(
    node: roxmltree::Node<'a, 'i>,
    tag: &'static str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> {
    node.children()
        .filter(move |n| n.is_element() && n.tag_name().name() == tag)
}

/// ElementTree's `.text`: the text before the first child element.
pub(super) fn elem_text<'a>(node: roxmltree::Node<'a, '_>) -> &'a str {
    match node.first_child() {
        Some(c) if c.is_text() => c.text().unwrap_or(""),
        _ => "",
    }
}

/// `findtext(tag)`: the first matching child's text, "" when none.
pub(super) fn child_text<'a>(node: roxmltree::Node<'a, '_>, tag: &'static str) -> &'a str {
    elem_children(node, tag).next().map_or("", elem_text)
}
