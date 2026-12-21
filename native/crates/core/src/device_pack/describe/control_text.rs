// SPDX-License-Identifier: GPL-3.0-only

//! The control and settings lines of a pack document: names, calibration, view, chips, zoom, map view, print.

use super::super::*;
use crate::references::{control_friendly, friendly_name, friendly_names, has_numbered_axes};

/// `_KIND_WORD.get(kind, "Control")`.
fn kind_word(kind: &str) -> &'static str {
    match kind {
        "btn" | "button" => "Button",
        "axis" => "Axis",
        "hat" => "Hat",
        _ => "Control",
    }
}

/// A control before its own name: "X Axis", "Button 3"; an axis of OSC or the Logical Device
/// is "Axis 1" (`numbered`).
pub(crate) fn base_name(kind: &str, number: &str, numbered: bool) -> String {
    match number.parse() {
        Ok(n) if kind == "axis" && !numbered => {
            crate::references::axis_long_name(&crate::references::IdKey::Num(n))
        }
        _ => format!("{} {number}", kind_word(kind)),
    }
}

/// The labels of the view settings, in the order the window shows them.
const VIEW_LABELS: [(&str, &str); 16] = [
    ("layout", "Layout"),
    ("showPads", "Show pads"),
    ("showHats", "Show hats"),
    ("showMeters", "Show meters"),
    ("meterStyle", "Meter style"),
    ("meterWidth", "Meter width"),
    ("buttonSize", "Button size"),
    ("buttonColumns", "Button columns"),
    ("buttonWidth", "Button width"),
    ("colorLive", "Live color"),
    ("colorMeter", "Meter color"),
    ("colorPress", "Press color"),
    ("padAX", "Pad A horizontal axis"),
    ("padAY", "Pad A vertical axis"),
    ("padBX", "Pad B horizontal axis"),
    ("padBY", "Pad B vertical axis"),
];

/// A control's shown name: its base name, then its friendly name after a dash when it has one.
fn control_name(kind: &str, number: i64, names: &Doc, numbered: bool) -> String {
    let label = control_friendly(names, kind, number);
    let base = base_name(kind, &number.to_string(), numbered);
    if label.is_empty() {
        base
    } else {
        format!("{base} \u{2014} {label}")
    }
}

/// The control lines, with the Keyboard's keys by name in the order they were chosen
/// (D-XI-FIXES 10).
pub(in crate::device_pack) fn control_lines(
    doc: &Doc,
    key_label: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let claim = dict_of(doc.get("claim"));
    let names = friendly_names(doc);
    let mut lines = Vec::new();
    for (kind, bucket) in [("button", "buttons"), ("axis", "axes"), ("hat", "hats")] {
        for number in claim_ids(&claim, bucket) {
            lines.push(control_name(kind, number, &names, has_numbered_axes(doc)));
        }
    }
    let mut keys: Vec<i64> = Vec::new();
    for key in claim
        .get("keys")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(py_int)
        .filter(|n| *n > 0)
    {
        if !keys.contains(&key) {
            keys.push(key);
            lines.push(key_label(&key.to_string()));
        }
    }
    if keys.is_empty() && claim.get("keysChosen").is_some_and(truthy) {
        lines.push("No keyboard keys".to_owned());
    }
    lines
}

/// The friendly names of controls, the Keyboard's keys and OSC's addresses, one line each.
pub(super) fn name_lines(doc: &Doc, key_label: &dyn Fn(&str) -> String) -> Vec<String> {
    let names = friendly_names(doc);
    let claim = dict_of(doc.get("claim"));
    let mut lines = Vec::new();
    for (kind, bucket) in [("button", "buttons"), ("axis", "axes"), ("hat", "hats")] {
        for number in claim_ids(&claim, bucket) {
            let label = control_friendly(&names, kind, number);
            if !label.is_empty() {
                let base = base_name(kind, &number.to_string(), has_numbered_axes(doc));
                lines.push(format!("{base} \u{2014} {label}"));
            }
        }
    }
    // OSC's names are kept by each input's permanent id (D-09-OSC-FILE 2).
    let mut addresses: HashMap<String, String> = HashMap::new();
    if let Some(rows) = doc.get("inputs").and_then(Value::as_array) {
        for row in rows.iter().filter_map(Value::as_object) {
            let uid = row.get("uid").map_or_else(|| "None".to_owned(), py_str);
            let label = row
                .get("label")
                .filter(|v| truthy(v))
                .map(py_str)
                .unwrap_or_default();
            addresses.insert(uid, label);
        }
    }
    for key in names.keys() {
        let label = friendly_name(&names, key);
        if let Some(uid) = key.strip_prefix(OSC_NAME) {
            if !label.is_empty() {
                let shown = addresses
                    .get(uid)
                    .filter(|a| !a.is_empty())
                    .map_or(uid, String::as_str);
                lines.push(format!("{shown} \u{2014} {label}"));
            }
        }
    }
    // The Keyboard's names are kept by key id (S129).
    for key in names.keys() {
        let label = friendly_name(&names, key);
        if let Some(ident) = key.strip_prefix(KEY_NAME) {
            if !label.is_empty() {
                lines.push(format!("{} \u{2014} {label}", key_label(ident)));
            }
        }
    }
    lines
}

/// An axis's calibration in words: "0 to 65535, inverted" ("" when it can't be read).
pub(crate) fn calibration_text(value: &Value) -> String {
    match value {
        Value::Array(value) if value.len() >= 4 => {
            let mut text = format!("{} to {}", py_str(&value[0]), py_str(&value[3]));
            if value.len() >= 5 && truthy(&value[4]) {
                text.push_str(", inverted");
            }
            text
        }
        _ => String::new(),
    }
}

/// One line per calibrated axis, in axis-number order.
pub(super) fn calibration_lines(doc: &Doc) -> Vec<String> {
    let Some(raw) = doc.get("calibration").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut keys: Vec<&String> = raw.keys().collect();
    // sorted(raw, key=int if str.isdigit else 0): stable.
    keys.sort_by_key(|k| {
        if !k.is_empty() && k.chars().all(|c| c.is_ascii_digit()) {
            k.parse::<i64>().unwrap_or(0)
        } else {
            0
        }
    });
    let mut lines = Vec::new();
    for key in keys {
        let Some(number) = py_int(&Value::String(key.clone())) else {
            continue;
        };
        let axis = axis_name_in(doc, number);
        let text = calibration_text(&raw[key]);
        lines.push(if text.is_empty() {
            axis
        } else {
            format!("{axis}: {text}")
        });
    }
    lines
}

/// The view settings that are set, one "label: value" line each.
pub(crate) fn view_lines(doc: &Doc) -> Vec<String> {
    let Some(view) = doc.get("view").and_then(Value::as_object) else {
        return Vec::new();
    };
    if view.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for (key, label) in VIEW_LABELS {
        let Some(value) = view.get(key) else { continue };
        match value {
            Value::Bool(b) => lines.push(format!("{label}: {}", if *b { "Yes" } else { "No" })),
            other => lines.push(format!("{label}: {}", py_str(other))),
        }
    }
    let extra = view
        .keys()
        .filter(|k| !VIEW_WORDS.contains(&k.as_str()) && *k != "meters")
        .count();
    if let Some(meters) = view
        .get("meters")
        .and_then(Value::as_array)
        .filter(|m| !m.is_empty())
    {
        let shown: Vec<String> = meters.iter().map(py_str).collect();
        lines.push(format!("Meters: {}", shown.join(", ")));
    }
    if extra > 0 {
        lines.push(format!("Other settings: {extra}"));
    }
    lines
}

/// One line per chip or background layer the device map has.
pub(super) fn chip_lines(doc: &Doc) -> Vec<String> {
    let mut lines = Vec::new();
    let Some(nodes) = doc.get("nodes").and_then(Value::as_array) else {
        return lines;
    };
    for node in nodes.iter().filter(|n| n.is_object()) {
        let kind = node.get("kind").map(py_str).unwrap_or_default();
        if is_background(node) {
            // A layer of the background plane (07 S111).
            let picture = node.get("shape").and_then(Value::as_str) == Some("image");
            lines.push(
                if picture {
                    "Background image"
                } else {
                    "Background layer"
                }
                .to_owned(),
            );
            continue;
        }
        if kind == "image" {
            lines.push("Map image".into());
            continue;
        }
        if kind == "stack" {
            let mut parts = Vec::new();
            if let Some(members) = node.get("members").and_then(Value::as_array) {
                for member in members.iter().filter(|m| m.is_object()) {
                    let label = first_text(&[member.get("friendly")]).trim().to_owned();
                    let number = member.get("hwId").map_or_else(|| "None".to_owned(), py_str);
                    parts.push(if label.is_empty() { number } else { label });
                }
            }
            if !parts.is_empty() {
                lines.push(format!("Stack: {}", parts.join(", ")));
            }
            continue;
        }
        let word = kind_word(&kind);
        let mut text = match node.get("hwId") {
            Some(Value::Null) | None => word.to_owned(),
            Some(number) => base_name(&kind, &py_str(number), has_numbered_axes(doc)),
        };
        let label = first_text(&[node.get("friendly")]).trim().to_owned();
        if !label.is_empty() {
            text.push_str(&format!(" \u{2014} {label}"));
        }
        lines.push(text);
    }
    lines
}

fn ui_of(doc: &Doc) -> Doc {
    dict_of(doc.get("ui"))
}

/// The zoom the way the editor shows it: `viewPct` is a fraction of the fitted size, 2.43 is
/// "243%" (G11).
pub(in crate::device_pack) fn zoom_text(value: &Value) -> String {
    match value.as_f64().filter(|f| f.is_finite()) {
        Some(fraction) => format!("{}%", (fraction * 100.0 + 0.5).floor() as i64),
        None => format!("{}%", py_str(value)),
    }
}

/// How the map was last viewed (zoom and grid), when it was recorded.
pub(super) fn map_view_lines(doc: &Doc) -> Vec<String> {
    let ui = ui_of(doc);
    if !MAP_VIEW_KEYS.iter().any(|k| ui.contains_key(*k)) {
        return Vec::new();
    }
    let mut lines = vec!["Pan, zoom, grid and guides: how the map was last viewed.".to_owned()];
    if let Some(v) = ui.get("viewPct") {
        lines.push(format!("Zoom: {}", zoom_text(v)));
    }
    if let Some(v) = ui.get("gridSize") {
        lines.push(format!("Grid size: {}", py_str(v)));
    }
    lines
}

/// The print area and Print & Export settings, when they were recorded.
pub(super) fn print_lines(doc: &Doc) -> Vec<String> {
    let ui = ui_of(doc);
    if !PRINT_KEYS.iter().any(|k| ui.contains_key(*k)) {
        return Vec::new();
    }
    let mut lines = vec!["The print area and the Print & Export settings.".to_owned()];
    let area = ui.get("printArea").is_some_and(Value::is_object);
    lines.push(format!("Print area: {}", if area { "set" } else { "none" }));
    let setup = dict_of(ui.get("print"));
    if let Some(paper) = setup.get("paper").filter(|v| truthy(v)) {
        lines.push(format!("Size: {}", py_str(paper)));
    }
    lines
}

/// A Device Bindings layout key ("kind:number") as a control name; other keys as they are.
pub(super) fn layout_input(key: &str, names: &Doc, numbered: bool) -> String {
    let (kind, raw) = match key.split_once(':') {
        Some((k, r)) => (k, r),
        None => (key, ""),
    };
    match py_int(&Value::String(raw.to_owned())) {
        Some(n) => {
            let fk = friendly_kind(kind);
            control_name(if fk.is_empty() { kind } else { fk }, n, names, numbered)
        }
        None => key.to_owned(),
    }
}

/// A mouse input by name ("Mouse Left").
pub(crate) fn mouse_word(number: u128) -> String {
    let word = match number {
        1 => "Left",
        2 => "Right",
        3 => "Middle",
        4 => "Forward",
        5 => "Back",
        10 => "Wheel Up",
        11 => "Wheel Down",
        other => return format!("Mouse {other}"),
    };
    format!("Mouse {word}")
}
