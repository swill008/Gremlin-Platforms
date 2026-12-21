// SPDX-License-Identifier: GPL-3.0-only

//! A module file in the words of the pack's rows, for History's Before and After.

use super::super::*;
use super::control_text::{
    calibration_lines, chip_lines, control_lines, map_view_lines, name_lines, print_lines,
    view_lines,
};
use super::import_doc::bottom_photo_ref;
use super::item_rows::clip;
use super::wire_text::groups_lines;

/// `module_text(doc, parts)`: a module file (or only its changed parts) in the words of the
/// pack's rows, for History's Before and After (08 Q13): "Checked controls", "Button 3 -
/// Fire", not raw JSON. `shown`: the parts to show (`None` or empty: all). `key_label` names a
/// Keyboard key from its id (`_key_label`).
pub fn history_module_text(
    doc: &Doc,
    shown: Option<&[String]>,
    key_label: &dyn Fn(&str) -> String,
) -> String {
    let wanted: BTreeSet<String> = match shown {
        Some(parts) if !parts.is_empty() => parts.iter().cloned().collect(),
        _ => doc.keys().cloned().collect(),
    };
    let has = |key: &str| wanted.contains(key);
    let mut sections: Vec<(&str, Vec<String>)> = Vec::new();
    if has("claim") {
        sections.push(("Checked controls", control_lines(doc, key_label)));
        let names = name_lines(doc, key_label);
        if !names.is_empty() {
            sections.push(("Friendly names", names));
        }
    }
    if has("calibration") {
        sections.push(("Calibration", calibration_lines(doc)));
    }
    if has("view") {
        sections.push(("Output View Appearance", view_lines(doc)));
    }
    if has("layout") {
        sections.push(("Device Bindings layout", groups_lines(doc)));
    }
    if has("nodes") {
        sections.push(("Map", chip_lines(doc)));
    }
    if has("photo") || has("image") {
        let photo = bottom_photo_ref(doc);
        sections.push((
            "Background image",
            if photo.is_empty() {
                Vec::new()
            } else {
                vec![path_name(&photo)]
            },
        ));
    }
    if has(DEVICE_IMAGE_KEY) {
        let image = device_image_ref(doc);
        sections.push((
            "Device Image",
            if image.is_empty() {
                Vec::new()
            } else {
                vec![path_name(&image)]
            },
        ));
    }
    if has("ui") {
        let mut lines = map_view_lines(doc);
        lines.extend(print_lines(doc));
        sections.push(("Map view", lines));
    }
    const SHOWN: [&str; 9] = [
        "claim",
        "calibration",
        "view",
        "layout",
        "nodes",
        "photo",
        "image",
        "ui",
        DEVICE_IMAGE_KEY,
    ];
    let other: Vec<String> = wanted
        .iter()
        .filter(|key| !SHOWN.contains(&key.as_str()))
        .filter_map(|key| {
            let value = doc.get(key)?;
            Some(match value {
                Value::String(_) | Value::Number(_) | Value::Bool(_) => {
                    format!("{key}: {}", py_str(value))
                }
                _ => key.clone(),
            })
        })
        .collect();
    if !other.is_empty() {
        sections.push(("Other settings", other));
    }
    sections
        .iter()
        .map(|(title, lines)| {
            let body = if lines.is_empty() {
                "None.".to_owned()
            } else {
                clip(lines)
            };
            format!("{title}:\n{body}")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}
