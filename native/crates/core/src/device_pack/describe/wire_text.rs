// SPDX-License-Identifier: GPL-3.0-only

//! A mode's wire sentences and the Device Bindings, Logical Device and OSC lines.

use super::super::*;
use super::control_text::{layout_input, mouse_word};
use crate::references::{friendly_names, has_numbered_axes};

/// The control an input block is on, by its shown name (02 S150): an axis from the device beside
/// it, a key by name. None: not a control.
pub(in crate::device_pack) fn control_label(
    node: &Element,
    world: &dyn PackWorld,
) -> Option<String> {
    let (kind, number) = input_ref(node)?;
    let device = find_text(node, "device-id").unwrap_or_default();
    Some(match kind {
        InputType::JoystickAxis => control_word(&device, "axis", &number.to_string()),
        InputType::JoystickButton => format!("Button {number}"),
        InputType::JoystickHat => format!("Hat {number}"),
        InputType::Keyboard => world.key_label(&number.to_string()),
        InputType::Mouse => mouse_word(number),
        _ => return None,
    })
}

/// A mode's wires as the import window lists them, one sentence per input. The sentence is
/// worked out here, on the importing PC, from the input and the actions it reaches (`library`:
/// the file's actions after any moves), not read from the line the exporting PC stored, which
/// stays only as the fallback (08 S120).
pub(in crate::device_pack) fn wire_lines(
    mode: &Doc,
    library: &HashMap<String, Element>,
    world: &dyn PackWorld,
) -> Vec<String> {
    let blocks = mode.get("inputs").and_then(Value::as_array);
    mode.get("lines")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(at, line)| {
            let line = py_str(line);
            let Some(block) = blocks.and_then(|b| b.get(at)).map(py_str) else {
                return line;
            };
            let Ok(node) = parse_element(&block) else {
                return line;
            };
            let Some(control) = control_label(&node, world) else {
                return line;
            };
            let dests = crate::device_zip::wire_dests(&block, library);
            if dests.is_empty() {
                control
            } else {
                format!("{control} \u{2192} {}", dests.join(" + "))
            }
        })
        .filter(|l| !l.trim().is_empty())
        .collect()
}

/// The Device Bindings layout (CF-Q1): its groups and their inputs.
pub(crate) fn groups_lines(doc: &Doc) -> Vec<String> {
    let Some(raw) = doc.get(LAYOUT_KEY).filter(|v| v.is_object()) else {
        return Vec::new();
    };
    let layout = normalize_layout(raw);
    if layout_is_empty(&layout) {
        return Vec::new();
    }
    let names = friendly_names(doc);
    let strings = |v: Option<&Value>| -> Vec<String> {
        v.and_then(Value::as_array)
            .map(|a| a.iter().map(py_str).collect())
            .unwrap_or_default()
    };
    let groups = strings(layout.get("groups"));
    let order = strings(layout.get("order"));
    let group_of = dict_of(layout.get("group_of"));
    let mut sorted_keys: Vec<&String> = group_of.keys().collect();
    sorted_keys.sort();
    let mut lines =
        vec!["The Device Bindings page's groups and the order of its inputs.".to_owned()];
    for group in &groups {
        let mut members: Vec<String> = Vec::new();
        let walk = order.iter().chain(sorted_keys.iter().copied());
        for key in walk {
            if group_of.get(key).map(py_str).as_deref() == Some(group.as_str()) {
                let shown = layout_input(key, &names, has_numbered_axes(doc));
                if !members.contains(&shown) {
                    members.push(shown);
                }
            }
        }
        lines.push(format!(
            "{group}: {}",
            if members.is_empty() {
                "empty".to_owned()
            } else {
                members.join(", ")
            }
        ));
    }
    if !order.is_empty() {
        lines.push(format!("Inputs in order: {}", order.len()));
    }
    lines
}

/// The Logical Device's controls and groups, one line each.
pub(crate) fn logical_lines(doc: &Doc) -> Vec<String> {
    let Some(layout) = doc.get(LOGICAL_KEY).and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut lines = vec!["The Logical Device's controls and groups.".to_owned()];
    if let Some(controls) = layout.get("controls").and_then(Value::as_array) {
        for row in controls.iter().filter_map(Value::as_object) {
            let kind = capitalize(&first_text(&[row.get("type")]));
            let label = first_text(&[row.get("label")]).trim().to_owned();
            let id = row.get("id").map_or_else(|| "None".to_owned(), py_str);
            let text = format!("{kind} {id}");
            lines.push(if label.is_empty() {
                text
            } else {
                format!("{text} \u{2014} {label}")
            });
        }
    }
    if let Some(groups) = layout.get("groups").and_then(Value::as_array) {
        if !groups.is_empty() {
            let shown: Vec<String> = groups.iter().map(py_str).collect();
            lines.push(format!("Groups: {}", shown.join(", ")));
        }
    }
    lines
}

/// OSC's addresses and server settings, one line each.
pub(crate) fn osc_lines(doc: &Doc) -> Vec<String> {
    let inputs = doc.get("inputs").and_then(Value::as_array);
    let server = doc.get("server").and_then(Value::as_object);
    if inputs.is_none() && server.is_none() {
        return Vec::new();
    }
    let mut lines = vec!["OSC's addresses and server settings.".to_owned()];
    for row in inputs.into_iter().flatten().filter_map(Value::as_object) {
        let kind = capitalize(&first_text(&[row.get("type")]));
        let id = row.get("id").map_or_else(|| "None".to_owned(), py_str);
        lines.push(format!(
            "{kind} {id} \u{2014} {}",
            first_text(&[row.get("label")])
        ));
    }
    if let Some(server) = server {
        lines.push(format!(
            "Server: port {}",
            server.get("port").map(py_str).unwrap_or_default()
        ));
    }
    lines
}
