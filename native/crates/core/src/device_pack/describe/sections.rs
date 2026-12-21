// SPDX-License-Identifier: GPL-3.0-only

//! The module rows and how they are placed in sections: the module items, the picture placing
//! and the split.

use super::super::*;
use super::control_text::{
    calibration_lines, chip_lines, control_lines, map_view_lines, name_lines, print_lines,
    view_lines,
};
use super::item_rows::{clip, image_item, item, PictureRow};
use super::wire_text::{groups_lines, logical_lines, osc_lines};

/// The rows of one module file, each id starting with `prefix`.
fn module_items(
    prefix: &str,
    doc: &Doc,
    pictures: &[PictureRow],
    urls: Option<&HashMap<String, String>>,
    world: &dyn PackWorld,
) -> Vec<Doc> {
    let mut items: Vec<Doc> = Vec::new();
    let mut add = |id: &str, title: &str, lines: Vec<String>, checked: bool| {
        if !lines.is_empty() {
            items.push(item(
                &format!("{prefix}{id}"),
                title,
                &clip(&lines),
                checked,
                "text",
            ));
        }
    };
    add(
        "checks",
        "Checked controls",
        control_lines(doc, &|ident| world.key_label(ident)),
        true,
    );
    add(
        "names",
        "Friendly names",
        name_lines(doc, &|ident| world.key_label(ident)),
        true,
    );
    add("calibration", "Calibration", calibration_lines(doc), true);
    add("view", "Output View Appearance", view_lines(doc), true);
    add("groups", "Device Bindings layout", groups_lines(doc), true);
    if let Some(image) = image_item(prefix, doc, urls) {
        items.push(image);
    }
    let mut add = |id: &str, title: &str, lines: Vec<String>, checked: bool| {
        if !lines.is_empty() {
            items.push(item(
                &format!("{prefix}{id}"),
                title,
                &clip(&lines),
                checked,
                "text",
            ));
        }
    };
    add("logical", "Logical Device layout", logical_lines(doc), true);
    add("osc", "OSC addresses and server", osc_lines(doc), true);
    let chips = chip_lines(doc);
    if !chips.is_empty() {
        let mut row = item(
            &format!("{prefix}layout"),
            "Map",
            &clip(&chips),
            true,
            "text",
        );
        let needs: Vec<Value> = pictures
            .iter()
            .filter(|r| r.on_map)
            .map(|r| r.item.get("id").cloned().unwrap_or(Value::Null))
            .collect();
        row.insert("needs".into(), Value::Array(needs));
        items.push(row);
    }
    for picture in pictures {
        items.push(picture.item.clone());
    }
    let mut add = |id: &str, title: &str, lines: Vec<String>, checked: bool| {
        if !lines.is_empty() {
            items.push(item(
                &format!("{prefix}{id}"),
                title,
                &clip(&lines),
                checked,
                "text",
            ));
        }
    };
    add("mapview", "Map view", map_view_lines(doc), false);
    add(
        "print",
        "Print area and print settings",
        print_lines(doc),
        false,
    );
    items
}

/// The module rows with the map picture rows put after the layout row, or at the end.
fn place_pictures(
    doc: &Doc,
    pictures: &[PictureRow],
    prefix: &str,
    urls: Option<&HashMap<String, String>>,
    world: &dyn PackWorld,
) -> Vec<Doc> {
    let items = module_items(prefix, doc, pictures, urls, world);
    let maps: Vec<Doc> = pictures.iter().map(|r| r.item.clone()).collect();
    let mut placed: Vec<Doc> = Vec::new();
    let mut inserted = false;
    for it in items {
        let id = it.get("id").map(py_str).unwrap_or_default();
        if id.starts_with("pic:") {
            continue;
        }
        placed.push(it);
        if id.ends_with("layout") {
            placed.extend(maps.iter().cloned());
            inserted = true;
        }
    }
    if !inserted {
        placed.extend(maps);
    }
    placed
}

/// The module rows, the Device Mapping Editor rows and the Map
/// settings rows.
pub(super) fn split_sections(
    doc: &Doc,
    pictures: &[PictureRow],
    prefix: &str,
    urls: Option<&HashMap<String, String>>,
    world: &dyn PackWorld,
) -> (Vec<Doc>, Vec<Doc>, Vec<Doc>) {
    let placed = place_pictures(doc, pictures, prefix, urls, world);
    let module_ids: Vec<String> = ["checks", "names", "calibration", "view", "groups", "image"]
        .iter()
        .map(|k| format!("{prefix}{k}"))
        .collect();
    let setting_ids: Vec<String> = ["mapview", "print"]
        .iter()
        .map(|k| format!("{prefix}{k}"))
        .collect();
    let id_of = |row: &Doc| row.get("id").map(py_str).unwrap_or_default();
    let pick = |wanted: &dyn Fn(&str) -> bool| -> Vec<Doc> {
        placed
            .iter()
            .filter(|r| wanted(&id_of(r)))
            .cloned()
            .collect()
    };
    (
        pick(&|id| module_ids.iter().any(|m| m == id)),
        pick(&|id| !module_ids.iter().any(|m| m == id) && !setting_ids.iter().any(|m| m == id)),
        pick(&|id| setting_ids.iter().any(|m| m == id)),
    )
}

pub(super) fn is_checks(item_id: &str) -> bool {
    item_id == "in.checks" || (item_id.starts_with("out:") && item_id.ends_with(".checks"))
}

pub(super) fn section(id: &str, title: &str, items: Vec<Doc>) -> Doc {
    let mut s = Doc::new();
    s.insert("id".into(), id.into());
    s.insert("title".into(), title.into());
    s.insert(
        "items".into(),
        Value::Array(items.into_iter().map(Value::Object).collect()),
    );
    s
}
