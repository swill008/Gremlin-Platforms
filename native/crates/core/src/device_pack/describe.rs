// SPDX-License-Identifier: GPL-3.0-only

//! What the import window shows before it applies a pack (`gremlin/device_pack.py`:
//! `describe_zip` / `_describe`, `_module_items` and the line builders, `_zip_pictures`,
//! `_split_sections`, `_place_pictures`, `preview_import`, `preview_new`, `_titles`,
//! `driver_notes`, `_needs`, `_pack_drivers`).
//!
//! The answers are the Python dicts as JSON ([`Doc`]), so the window and the golden tests
//! read the same keys.

use super::*;
use crate::references::has_numbered_axes;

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
fn base_name(kind: &str, number: &str, numbered: bool) -> String {
    match number.parse() {
        Ok(n) if kind == "axis" && !numbered => {
            crate::references::axis_long_name(&crate::references::IdKey::Num(n))
        }
        _ => format!("{} {number}", kind_word(kind)),
    }
}

/// The labels of the view settings (`_VIEW_WORDS`), in Python's order.
const VIEW_LABELS: [(&str, &str); 17] = [
    ("layout", "Layout"),
    ("showPads", "Show pads"),
    ("showHats", "Show hats"),
    ("showMeters", "Show meters"),
    ("meterStyle", "Meter style"),
    ("meterWidth", "Meter width"),
    ("buttonStyle", "Button style"),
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

fn friendly(doc: &Doc) -> Doc {
    dict_of(dict_of(doc.get("claim")).get("friendly"))
}

/// `str(names.get(key) or "").strip()`.
fn label_of(names: &Doc, key: &str) -> String {
    names
        .get(key)
        .filter(|v| truthy(v))
        .map(py_str)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// `_control_name`.
fn control_name(kind: &str, number: i64, names: &Doc, numbered: bool) -> String {
    let fk = friendly_kind(kind);
    let key = format!("{}:{number}", if fk.is_empty() { kind } else { fk });
    let label = label_of(names, &key);
    let base = base_name(kind, &number.to_string(), numbered);
    if label.is_empty() {
        base
    } else {
        format!("{base} \u{2014} {label}")
    }
}

/// `_control_lines`, with the Keyboard's keys by name in the order they were chosen
/// (D-XI-FIXES 10).
pub(super) fn control_lines(doc: &Doc, key_label: &dyn Fn(&str) -> String) -> Vec<String> {
    let claim = dict_of(doc.get("claim"));
    let names = friendly(doc);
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

/// `_name_lines`.
fn name_lines(doc: &Doc, key_label: &dyn Fn(&str) -> String) -> Vec<String> {
    let names = friendly(doc);
    let claim = dict_of(doc.get("claim"));
    let mut lines = Vec::new();
    for (kind, bucket) in [("button", "buttons"), ("axis", "axes"), ("hat", "hats")] {
        for number in claim_ids(&claim, bucket) {
            let label = label_of(&names, &format!("{kind}:{number}"));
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
    for (key, label) in &names {
        if let Some(uid) = key.strip_prefix(OSC_NAME) {
            if truthy(label) && !py_str(label).trim().is_empty() {
                let shown = addresses
                    .get(uid)
                    .filter(|a| !a.is_empty())
                    .map_or(uid, String::as_str);
                lines.push(format!("{shown} \u{2014} {}", py_str(label).trim()));
            }
        }
    }
    // The Keyboard's names are kept by key id (S129).
    for (key, label) in &names {
        if let Some(ident) = key.strip_prefix(KEY_NAME) {
            if truthy(label) && !py_str(label).trim().is_empty() {
                lines.push(format!(
                    "{} \u{2014} {}",
                    key_label(ident),
                    py_str(label).trim()
                ));
            }
        }
    }
    lines
}

/// `_calibration_lines`.
fn calibration_lines(doc: &Doc) -> Vec<String> {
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
        match &raw[key] {
            Value::Array(value) if value.len() >= 4 => {
                let mut text = format!(
                    "{}: {} to {}",
                    axis_name_in(doc, number),
                    py_str(&value[0]),
                    py_str(&value[3])
                );
                if value.len() >= 5 && truthy(&value[4]) {
                    text.push_str(", inverted");
                }
                lines.push(text);
            }
            _ => lines.push(axis_name_in(doc, number)),
        }
    }
    lines
}

/// `_view_lines`.
fn view_lines(doc: &Doc) -> Vec<String> {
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

/// `_chip_lines`.
fn chip_lines(doc: &Doc) -> Vec<String> {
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
pub(super) fn zoom_text(value: &Value) -> String {
    match value.as_f64().filter(|f| f.is_finite()) {
        Some(fraction) => format!("{}%", (fraction * 100.0 + 0.5).floor() as i64),
        None => format!("{}%", py_str(value)),
    }
}

/// `_map_view_lines`.
fn map_view_lines(doc: &Doc) -> Vec<String> {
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

/// `_print_lines`.
fn print_lines(doc: &Doc) -> Vec<String> {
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

/// `_layout_input`.
fn layout_input(key: &str, names: &Doc, numbered: bool) -> String {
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
fn mouse_word(number: u128) -> String {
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

/// A mode's wires as the import window lists them, one sentence per input. The sentence is
/// worked out here, on the importing PC, from the input and the actions it reaches (`library`:
/// the file's actions after any moves), not read from the line the exporting PC stored, which
/// stays only as the fallback (08 S120). The control gets its shown name (02 S150): an axis from
/// the device beside it, a key by name.
pub(super) fn wire_lines(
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
            let Some((kind, number)) = input_ref(&node) else {
                return line;
            };
            let device = find_text(&node, "device-id").unwrap_or_default();
            let control = match kind {
                InputType::JoystickAxis => control_word(&device, "axis", &number.to_string()),
                InputType::JoystickButton => format!("Button {number}"),
                InputType::JoystickHat => format!("Hat {number}"),
                InputType::Keyboard => world.key_label(&number.to_string()),
                InputType::Mouse => mouse_word(number),
                _ => return line,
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

/// `_groups_lines`: the Device Bindings layout (CF-Q1): its groups and their inputs.
fn groups_lines(doc: &Doc) -> Vec<String> {
    let Some(raw) = doc.get(LAYOUT_KEY).filter(|v| v.is_object()) else {
        return Vec::new();
    };
    let layout = normalize_layout(raw);
    if layout_is_empty(&layout) {
        return Vec::new();
    }
    let names = friendly(doc);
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

/// `_logical_lines`.
fn logical_lines(doc: &Doc) -> Vec<String> {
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

/// `_osc_lines`.
fn osc_lines(doc: &Doc) -> Vec<String> {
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

/// `_clip`: at most 40 lines, then "And N more.".
fn clip(lines: &[String]) -> String {
    const LIMIT: usize = 40;
    if lines.len() <= LIMIT {
        return lines.join("\n");
    }
    let hidden = lines.len() - LIMIT;
    let mut shown: Vec<String> = lines[..LIMIT].to_vec();
    shown.push(format!("And {hidden} more."));
    shown.join("\n")
}

/// `_item`.
fn item(id: &str, title: &str, body: &str, checked: bool, kind: &str) -> Doc {
    let mut row = Doc::new();
    row.insert("id".into(), id.into());
    row.insert("title".into(), title.into());
    row.insert("body".into(), body.into());
    row.insert("checked".into(), checked.into());
    row.insert("kind".into(), kind.into());
    row.insert("needs".into(), Value::Array(Vec::new()));
    row
}

/// A picture row of a pack document (`_zip_pictures`'s dicts).
#[derive(Debug, Clone)]
struct PictureRow {
    arc: String,
    on_map: bool,
    item: Doc,
}

/// `_picture_item`.
fn picture_item(arc: &str, title: &str, url: &str, on_map: bool) -> Doc {
    let mut row = item(&format!("pic:{arc}"), title, title, true, "image");
    row.insert("url".into(), url.into());
    row.insert("onMap".into(), on_map.into());
    row
}

/// `_zip_pictures`: map pictures the Map row needs (08 S113), the bottom background
/// picture too (it goes with the background, 08 S75).
fn zip_pictures(doc: &Doc, urls: &HashMap<String, String>) -> Vec<PictureRow> {
    let mut pictures: Vec<PictureRow> = Vec::new();
    let mut map_count = 0;
    for node in doc
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !is_picture(node) {
            continue;
        }
        let arc = path_name(&node.get("src").map(py_str).unwrap_or_default());
        // The device's background picture is made, never a map picture (07 S157).
        if arc.is_empty() || !urls.contains_key(&arc) || arc == DEVICE_PHOTO {
            continue;
        }
        if let Some(row) = pictures.iter_mut().find(|r| r.arc == arc) {
            row.on_map = true;
            row.item.insert("onMap".into(), true.into());
            continue;
        }
        map_count += 1;
        pictures.push(PictureRow {
            item: picture_item(
                &arc,
                &format!("Map image {map_count}"),
                urls.get(&arc).map_or("", String::as_str),
                true,
            ),
            arc,
            on_map: true,
        });
    }
    pictures
}

/// `_image_item`: the "Device image" row (08 S75, 03 S52).
fn image_item(prefix: &str, doc: &Doc, urls: Option<&HashMap<String, String>>) -> Option<Doc> {
    let reference = device_image_ref(doc);
    let arc = if reference.is_empty() {
        String::new()
    } else {
        path_name(&reference)
    };
    if arc.is_empty() || urls.is_some_and(|u| !u.contains_key(&arc)) {
        return None;
    }
    let mut row = item(
        &format!("{prefix}image"),
        "Device Image",
        "Device Image",
        true,
        "image",
    );
    row.insert(
        "url".into(),
        urls.and_then(|u| u.get(&arc))
            .cloned()
            .unwrap_or_default()
            .into(),
    );
    Some(row)
}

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

/// `_module_items`.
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

/// `_place_pictures`.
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

/// `_split_sections`: the module rows, the Device Mapping Editor rows and the Map
/// settings rows.
fn split_sections(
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

fn is_checks(item_id: &str) -> bool {
    item_id == "in.checks" || (item_id.starts_with("out:") && item_id.ends_with(".checks"))
}

fn section(id: &str, title: &str, items: Vec<Doc>) -> Doc {
    let mut s = Doc::new();
    s.insert("id".into(), id.into());
    s.insert("title".into(), title.into());
    s.insert(
        "items".into(),
        Value::Array(items.into_iter().map(Value::Object).collect()),
    );
    s
}

/// The action blocks a file's wires hold.
fn action_blocks(wires: &Doc) -> Vec<String> {
    wires
        .get("actions")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(py_str).collect())
        .unwrap_or_default()
}

/// `_needs`: the vJoy devices these actions send to, and whether one sends to Xbox: every
/// action that names a vJoy or a pad counts, not only Map to vJoy (08 S117). `Err`: an action
/// block that is not XML (Python raises).
pub fn needs(action_xml: &[String]) -> Result<(BTreeSet<i64>, bool), String> {
    let mut vjoys = BTreeSet::new();
    let mut xbox = false;
    for block in action_xml {
        parse_element(block).map_err(|e| {
            super::xml_error::parse_error_text(block).unwrap_or_else(|| e.to_string())
        })?;
        for named in crate::pack_refs::refs_of(block) {
            match named {
                crate::pack_refs::PackRef::Vjoy(n) => {
                    vjoys.insert(n);
                }
                crate::pack_refs::PackRef::Xbox(_) => xbox = true,
                _ => {}
            }
        }
    }
    Ok((vjoys, xbox))
}

/// The file's actions as they will be after the outputs move: each vJoy an action names
/// follows its output, Macro steps and Conditions too (08 S118).
pub(super) fn moved_actions(actions: &[String], moves: &BTreeMap<i64, i64>) -> Vec<String> {
    let moved = crate::pack_refs::RefMoves {
        vjoys: moves.clone(),
        ..crate::pack_refs::RefMoves::default()
    };
    actions
        .iter()
        .map(|block| crate::pack_refs::rewrite(block, &moved))
        .collect()
}

/// `driver_notes`: what is missing for these outputs to work: the vJoy driver, a vJoy
/// device it doesn't have, the Xbox driver (ViGEmBus).
pub fn driver_notes(world: &dyn PackWorld, vjoys: &BTreeSet<i64>, xbox: bool) -> Vec<String> {
    let mut notes = Vec::new();
    if !vjoys.is_empty() {
        let (problem, hint) = world.vjoy_driver_problem();
        if !problem.is_empty() {
            notes.push(format!(
                "{problem}: wires to vJoy won't do anything. {hint}"
            ));
        } else {
            let absent: Vec<i64> = vjoys
                .iter()
                .copied()
                .filter(|n| !world.vjoy_exists(*n))
                .collect();
            if !absent.is_empty() {
                let names: Vec<String> = absent.iter().map(|n| format!("vJoy {n}")).collect();
                let verb = if absent.len() == 1 { "isn't" } else { "aren't" };
                notes.push(format!(
                    "{} {verb} set up in the vJoy driver, so wires to it won't do anything. \
                     Add it in Configure vJoy.",
                    names.join(", ")
                ));
            }
        }
    }
    let (problem, hint) = if xbox {
        world.xbox_driver_problem()
    } else {
        (String::new(), String::new())
    };
    if !problem.is_empty() {
        notes.push(format!(
            "{problem}: wires to Xbox won't do anything. {hint}"
        ));
    }
    notes
}

fn strings_value(items: &[String]) -> Value {
    Value::Array(items.iter().cloned().map(Value::String).collect())
}

/// `shown_photo_ref`'s bottom background picture: `device_photo_ref`.
fn bottom_photo_ref(doc: &Doc) -> String {
    doc.get("nodes")
        .and_then(Value::as_array)
        .and_then(|nodes| {
            nodes.iter().find(|n| {
                is_background(n) && n.get("shape").and_then(Value::as_str) == Some("image")
            })
        })
        .map(|n| normal_ref(&n.get("src").map(py_str).unwrap_or_default()))
        .unwrap_or_default()
}

/// `visible_background(doc)` is not empty: a background node that is not hidden.
fn has_visible_background(doc: &Doc) -> bool {
    doc.get("nodes")
        .and_then(Value::as_array)
        .is_some_and(|nodes| {
            nodes
                .iter()
                .any(|n| is_background(n) && !n.get("hidden").is_some_and(truthy))
        })
}

/// The shown names of rows ("label", else "uid").
fn row_labels(rows: &[Doc], keys: &[&str]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let wanted: Vec<Option<&Value>> = keys.iter().map(|k| row.get(*k)).collect();
            first_text(&wanted)
        })
        .collect()
}

/// What a file brings that works on another PC only when the same thing is there: a program
/// it runs, a sound it plays, a profile it loads (G13). `actions`: the file's actions after the
/// moves.
pub(super) fn brings(actions: &[String]) -> Vec<String> {
    use crate::pack_refs::{refs_of, PackRef};
    let mut said: Vec<String> = Vec::new();
    for block in actions {
        for named in refs_of(block) {
            let text = match named {
                PackRef::Program(path) if !path.trim().is_empty() => {
                    format!("Runs a program: {path}")
                }
                PackRef::Sound(path) if !path.trim().is_empty() => {
                    let there = if Path::new(&path).exists() {
                        ""
                    } else {
                        " (not on this PC)"
                    };
                    format!("Plays a sound: {path}{there}")
                }
                PackRef::Profile(path) if !path.trim().is_empty() => {
                    let there = if Path::new(&path).exists() {
                        ""
                    } else {
                        " (not on this PC)"
                    };
                    format!("Loads a profile: {path}{there}")
                }
                _ => continue,
            };
            if !said.contains(&text) {
                said.push(text);
            }
        }
    }
    said
}

impl<'a> PackImport<'a> {
    /// Why the import of these pieces can't be done, in words ("" when it can): the same
    /// refusals `apply_zip` makes, asked before the question (G1).
    fn refusal(
        &self,
        loaded: &Loaded,
        target: &str,
        selection: &Selection,
        chosen: &HashSet<String>,
    ) -> String {
        if target.is_empty() {
            return "Choose the device this file is for.".to_owned();
        }
        let exported = first_text(&[
            pack_label(&loaded.doc).get("exportedName"),
            loaded.doc.get("device"),
        ])
        .trim()
        .to_owned();
        let doc_dir = doc_direction(&loaded.doc, &exported);
        if !exported.is_empty() && doc_dir != self.direction_for(target) {
            return if doc_dir == "dest" {
                "A vJoy file cannot be copied onto a stick."
            } else {
                "A stick file cannot be copied onto a vJoy."
            }
            .to_owned();
        }
        // Two outputs of the file can't both be put on one vJoy.
        let mut taken: Vec<i64> = Vec::new();
        for output in &loaded.outputs {
            let label = pack_label(output);
            let slug = first_text(&[label.get("slug")]);
            let slug = if slug.is_empty() {
                self.store
                    .folder_name_for(&output.get("device").map(py_str).unwrap_or_default())
            } else {
                slug
            };
            if !chosen
                .iter()
                .any(|i| i.starts_with(&format!("out:{slug}.")))
            {
                continue;
            }
            let name = selection.outputs.get(&slug).cloned().unwrap_or_default();
            let name = if name.trim().is_empty() {
                first_text(&[label.get("exportedName")])
            } else {
                name
            };
            let number = vjoy_number(&name);
            if number == 0 {
                continue;
            }
            if taken.contains(&number) {
                return format!(
                    "Two outputs would be put on vJoy {number}. Put one of them on another vJoy."
                );
            }
            taken.push(number);
        }
        String::new()
    }

    /// The refusal `import_device` makes for a new device whose id already has a folder, said
    /// before the question ("" when a new folder can be made). `preview_new` adds it as
    /// `refused`.
    pub(super) fn refusal_as_new(&self, name: &str, guid: &str) -> String {
        let key = self.store.id_key(name, guid);
        let Some(found) = self.store.existing_device_folder(name, guid, &key) else {
            return String::new();
        };
        if !found.join("module.json").is_file() {
            return String::new();
        }
        let shown = self.store.shown_name_of(name, guid);
        let folder_name = found
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        format!(
            "Nothing was imported: {shown} already has a device folder, {folder_name}. \
             Delete it first, or import the file onto another device."
        )
    }

    /// `store.shown_photo_ref(doc, exists)`.
    pub fn shown_photo_ref(&self, doc: &Doc, exists: &dyn Fn(&str) -> bool) -> String {
        if self.store.makes_device_photo(doc) {
            let image = device_image_ref(doc);
            if !image.is_empty() && exists(&image) {
                return image;
            }
            let reference = picture_ref(DEVICE_PHOTO);
            if has_visible_background(doc) && exists(&reference) {
                return reference;
            }
        }
        bottom_photo_ref(doc)
    }

    /// `store.suggest_device_name(exported)`: the one known device of this name, or "".
    fn suggest_name(&self, exported: &str) -> String {
        let want = collapse(exported).to_lowercase();
        if want.is_empty() {
            return String::new();
        }
        let hits: Vec<String> = self
            .store
            .known_device_names()
            .into_iter()
            .filter(|n| collapse(n).to_lowercase() == want)
            .collect();
        if hits.len() == 1 {
            hits[0].clone()
        } else {
            String::new()
        }
    }

    /// `_has_module_file`: the device has a module file here: by its id when it has one
    /// (a twin of the same name with another id has none), else by its name.
    pub(super) fn has_module_file(&self, name: &str, guid: &str) -> bool {
        if !guid.is_empty() {
            let key = self.store.id_key(name, guid);
            return self
                .store
                .dir_of_id(&key)
                .is_some_and(|dir| dir.join("module.json").is_file());
        }
        self.store.module_file(name, "").is_file()
    }

    /// `_pack_drivers`: the drivers the whole pack needs (its wires and output modules).
    fn pack_drivers(&self, loaded: &Loaded) -> Result<Vec<String>, String> {
        let actions: Vec<String> = loaded
            .wires
            .get("actions")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(py_str).collect())
            .unwrap_or_default();
        let (mut vjoys, mut xbox) = needs(&actions)?;
        for output in &loaded.outputs {
            let label = pack_label(output);
            let name = first_text(&[label.get("exportedName"), output.get("device")]);
            let number = vjoy_number(&name);
            if number != 0 {
                vjoys.insert(number);
            } else if name.to_lowercase().contains("xbox") {
                xbox = true;
            }
        }
        Ok(driver_notes(self.world, &vjoys, xbox))
    }

    /// `describe_zip(path)`: what the Device Pack window lists for the pack, or why it
    /// can't be read (`Err`). Read only, so anything unexpected in the pack is a refusal.
    pub fn describe(&self, pack: &str) -> Result<Doc, String> {
        let loaded = self.load(pack)?;
        let doc = &loaded.doc;
        let newer = too_new(doc);
        if !newer.is_empty() {
            return Err(newer);
        }
        let label = pack_label(doc);
        let exported = first_text(&[label.get("exportedName"), doc.get("device")])
            .trim()
            .to_owned();
        if exported.is_empty() {
            return Err("This file has no device name.".into());
        }
        let urls = self.store.stage_images(&loaded.files);
        let pictures = zip_pictures(doc, &urls);
        // The preview: the device's background picture (07 S157), the bottom background
        // picture when the file has none (07 S127).
        let photo_arc =
            path_name(&self.shown_photo_ref(doc, &|r| urls.contains_key(&path_name(r))));
        let mut sections: Vec<Doc> = Vec::new();
        let (module_rows, map_rows, setting_rows) =
            split_sections(doc, &pictures, "in.", Some(&urls), self.world);
        if !module_rows.is_empty() {
            sections.push(section("input", "Input module", module_rows));
        }
        if !map_rows.is_empty() {
            sections.push(section("map", "Device map", map_rows));
        }
        if !setting_rows.is_empty() {
            sections.push(section("mapset", "Map settings", setting_rows));
        }
        let tree = dict_of(loaded.wires.get("tree"));
        let library = crate::device_zip::action_library(&action_blocks(&loaded.wires));
        let mut wire_items: Vec<Doc> = Vec::new();
        for mode in loaded
            .wires
            .get("modes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
        {
            let name = {
                let n = first_text(&[mode.get("name")]);
                if n.is_empty() {
                    "Default".to_owned()
                } else {
                    n
                }
            };
            let lines = wire_lines(mode, &library, self.world);
            if lines.is_empty() {
                continue;
            }
            let parent = first_text(&[tree.get(&name)]);
            let title = if parent.is_empty() {
                name.clone()
            } else {
                format!("{name} (under {parent})")
            };
            wire_items.push(item(
                &format!("wire:{name}"),
                &title,
                &clip(&lines),
                true,
                "text",
            ));
        }
        if !wire_items.is_empty() {
            sections.push(section("wires", "Wires", wire_items));
        }
        for output in &loaded.outputs {
            let out_label = pack_label(output);
            let out_name = {
                let n = first_text(&[out_label.get("exportedName"), output.get("device")])
                    .trim()
                    .to_owned();
                if n.is_empty() {
                    "Output".to_owned()
                } else {
                    n
                }
            };
            let slug = {
                let s = first_text(&[out_label.get("slug")]);
                if s.is_empty() {
                    self.store
                        .folder_name_for(&output.get("device").map(py_str).unwrap_or_default())
                } else {
                    s
                }
            };
            let out_pictures = zip_pictures(output, &urls);
            let (a, b, c) = split_sections(
                output,
                &out_pictures,
                &format!("out:{slug}."),
                Some(&urls),
                self.world,
            );
            let rows: Vec<Doc> = a.into_iter().chain(b).chain(c).collect();
            let suggested = self.suggest_name(&out_name);
            let mut s = section(&format!("out:{slug}"), &out_name, rows);
            s.insert("kind".into(), "output".into());
            s.insert(
                "target".into(),
                if suggested.is_empty() {
                    out_name.clone()
                } else {
                    suggested
                }
                .into(),
            );
            sections.push(s);
        }
        let photo_url = if photo_arc.is_empty() {
            String::new()
        } else {
            urls.get(&photo_arc).cloned().unwrap_or_default()
        };
        let exported_guid = first_text(&[label.get("exportedGuid")]);
        let modes: Vec<Value> = loaded
            .wires
            .get("modes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .map(|m| {
                let n = first_text(&[m.get("name")]);
                Value::String(if n.is_empty() {
                    "Default".to_owned()
                } else {
                    n
                })
            })
            .collect();
        let drivers = self
            .pack_drivers(&loaded)
            .map_err(|e| plain_pack_problem(&e))?;
        let mut out = Doc::new();
        out.insert("ok".into(), true.into());
        out.insert("exportedName".into(), exported.clone().into());
        out.insert("exportedGuid".into(), exported_guid.clone().into());
        out.insert("suggestedName".into(), self.suggest_name(&exported).into());
        out.insert("photoUrl".into(), photo_url.into());
        out.insert("direction".into(), doc_direction(doc, &exported).into());
        out.insert(
            "sections".into(),
            Value::Array(
                sections
                    .into_iter()
                    .filter(|s| s.get("items").is_some_and(truthy))
                    .map(Value::Object)
                    .collect(),
            ),
        );
        out.insert("drivers".into(), strings_value(&drivers));
        // Import's default target: "existing" when the file's device has a module file
        // here, else "new" (D-FIXLIST-B2 3a).
        out.insert(
            "deviceHasFolder".into(),
            self.has_module_file(&exported, &exported_guid).into(),
        );
        out.insert("madeBy".into(), first_text(&[label.get("author")]).into());
        out.insert("note".into(), first_text(&[label.get("note")]).into());
        out.insert("modes".into(), Value::Array(modes));
        let mut notes = Doc::new();
        for key in ["author", "note", "exportedOn", "program"] {
            notes.insert(key.into(), first_text(&[label.get(key)]).into());
        }
        out.insert("notes".into(), Value::Object(notes));
        Ok(out)
    }

    /// `_titles`: the pieces' names for the warning, per section.
    fn titles(
        &self,
        pack: &str,
        chosen: &HashSet<String>,
        outputs: &BTreeMap<String, String>,
    ) -> Vec<String> {
        let Ok(described) = self.describe(pack) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for section in described
            .get("sections")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
        {
            // Wires are listed per mode, with their counts, by the warning.
            if section.get("id").and_then(Value::as_str) == Some("wires") {
                continue;
            }
            // Checked controls are added, not replaced: said on their own line (addsChecks).
            let names: Vec<String> = section
                .get("items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_object)
                .filter(|it| {
                    let id = it.get("id").map(py_str).unwrap_or_default();
                    chosen.contains(&id) && !is_checks(&id)
                })
                .map(|it| it.get("title").map(py_str).unwrap_or_default())
                .collect();
            if !names.is_empty() {
                // An output put on another vJoy is listed under the name it goes to (G3).
                let slug = section
                    .get("id")
                    .map(py_str)
                    .and_then(|id| id.strip_prefix("out:").map(str::to_owned));
                let moved = slug
                    .and_then(|slug| outputs.get(&slug).cloned())
                    .filter(|target| !target.trim().is_empty());
                out.push(format!(
                    "{}: {}",
                    moved.unwrap_or_else(|| section.get("title").map(py_str).unwrap_or_default()),
                    names.join(", ")
                ));
            }
        }
        out
    }

    /// `preview_import`: what Import would replace, for the warning before it. `target_guid`
    /// (or the selection's): the chosen row's id, which decides the device when twins share
    /// a name (08 S106a). `profile`: the open profile (None: none is open).
    pub fn preview_import(
        &self,
        pack: &str,
        target_name: &str,
        selection: &Selection,
        target_guid: &str,
        profile: Option<&ProfileModel>,
    ) -> Result<Doc, String> {
        let fail = |error: String| {
            let mut d = Doc::new();
            d.insert("ok".into(), false.into());
            d.insert("error".into(), error.into());
            d
        };
        let mut target = collapse(target_name);
        let target_guid = {
            let given = target_guid.trim();
            if given.is_empty() {
                selection.target_guid.trim().to_owned()
            } else {
                given.to_owned()
            }
        };
        let loaded = match self.load(pack) {
            Ok(l) => l,
            Err(e) => return Ok(fail(e)),
        };
        let newer = too_new(&loaded.doc);
        if !newer.is_empty() {
            return Ok(fail(newer));
        }
        let chosen: HashSet<String> = selection.items.iter().cloned().collect();
        let found = if target_guid.is_empty() {
            self.store.match_known_device(&target, "")
        } else {
            let m = self
                .store
                .match_known_device(&target, &target_guid)
                .unwrap_or(KnownDevice {
                    name: target.clone(),
                    guid: target_guid.clone(),
                    connected: false,
                });
            if !m.name.is_empty() {
                target = m.name.clone();
            }
            Some(m)
        };
        let guid = found.map(|m| m.guid).unwrap_or_default();
        let limits = device_limits(&self.store.live_devices(), &guid);
        let plan = self.plan_wires(&loaded, &chosen, limits.as_ref());
        let mut here: HashMap<String, i64> = HashMap::new();
        let profile_open = profile.is_some();
        if let (Some(profile), Some(uid)) = (profile, parse_guid(&guid)) {
            for input in profile.inputs().filter(|i| i.device_id == uid) {
                let mode = mode_or_default(input);
                if plan.modes.iter().any(|m| m == mode) && !input.bindings.is_empty() {
                    *here.entry(mode.to_owned()).or_insert(0) += 1;
                }
            }
        }
        let mut left_out = plan.left_out.clone();
        if let Some(limits) = limits.as_ref().filter(|_| chosen.contains("in.checks")) {
            let (buttons, axes, hats) = checked_ids(&loaded.doc);
            for (word, ids) in [("Button", &buttons), ("Axis", &axes), ("Hat", &hats)] {
                let have = limits.get(&word.to_lowercase());
                for number in ids.iter().filter(|n| !have.is_some_and(|h| h.contains(n))) {
                    let label = if word == "Axis" {
                        axis_name_in(&loaded.doc, *number)
                    } else {
                        format!("{word} {number}")
                    };
                    if !left_out.contains(&label) {
                        left_out.push(label);
                    }
                }
            }
        }
        let moves = vjoy_moves(&loaded.outputs, &selection.outputs, &|n| {
            self.store.folder_name_for(n)
        });
        let driver_text = (|| -> Result<Vec<String>, String> {
            let moved = moved_actions(&plan.actions, &moves);
            let (mut vjoys, mut xbox) = needs(&moved)?;
            for output in &loaded.outputs {
                let label = pack_label(output);
                let slug = {
                    let s = first_text(&[label.get("slug")]);
                    if s.is_empty() {
                        self.store
                            .folder_name_for(&output.get("device").map(py_str).unwrap_or_default())
                    } else {
                        s
                    }
                };
                if !chosen
                    .iter()
                    .any(|i| i.starts_with(&format!("out:{slug}.")))
                {
                    continue;
                }
                let name = {
                    let t = selection.outputs.get(&slug).cloned().unwrap_or_default();
                    if t.is_empty() {
                        first_text(&[label.get("exportedName")])
                    } else {
                        t
                    }
                };
                let number = vjoy_number(&name);
                if number != 0 {
                    vjoys.insert(number);
                } else if name.to_lowercase().contains("xbox") {
                    xbox = true;
                }
            }
            Ok(driver_notes(self.world, &vjoys, xbox))
        })();
        let drivers = driver_text?;
        let mut out = Doc::new();
        out.insert("drivers".into(), strings_value(&drivers));
        out.insert("ok".into(), true.into());
        out.insert("device".into(), target.clone().into());
        out.insert(
            "pieces".into(),
            strings_value(&self.titles(pack, &chosen, &selection.outputs)),
        );
        // Checked controls are added to the ones checked here (08 Q3).
        out.insert(
            "addsChecks".into(),
            chosen.iter().any(|i| is_checks(i)).into(),
        );
        out.insert(
            "modes".into(),
            Value::Array(
                plan.modes
                    .iter()
                    .map(|name| {
                        let mut m = Doc::new();
                        m.insert("name".into(), name.clone().into());
                        m.insert("here".into(), here.get(name).copied().unwrap_or(0).into());
                        m.insert("pack".into(), plan.count(name).into());
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
        let has_file = if target.is_empty() {
            false
        } else {
            let arg = if target_guid.is_empty() {
                ""
            } else {
                guid.as_str()
            };
            self.store
                .module_file(&target, &self.guid_by_name(&target, arg))
                .is_file()
        };
        out.insert("hasModuleFile".into(), has_file.into());
        out.insert("profileOpen".into(), profile_open.into());
        out.insert(
            "missingLogical".into(),
            Value::Array(
                plan.missing_logical
                    .iter()
                    .map(|(kind, number, _)| {
                        Value::String(format!("{} {number}", capitalize(kind)))
                    })
                    .collect(),
            ),
        );
        out.insert("leftOut".into(), strings_value(&left_out));
        out.insert(
            "moves".into(),
            Value::Array(
                moves
                    .iter()
                    .map(|(a, b)| {
                        let mut m = Doc::new();
                        m.insert("from".into(), format!("vJoy {a}").into());
                        m.insert("to".into(), format!("vJoy {b}").into());
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
        out.insert("deviceKnown".into(), limits.is_some().into());
        // What the importer needs to know before it presses Import (D-XI-FIXES 6, 7, 4, 16).
        out.insert(
            "refused".into(),
            self.refusal(&loaded, &target, selection, &chosen).into(),
        );
        out.insert(
            "missingOsc".into(),
            strings_value(&row_labels(&plan.missing_osc, &["label", "uid"])),
        );
        out.insert(
            "oscTargets".into(),
            strings_value(&row_labels(&plan.osc_targets, &["name", "id"])),
        );
        out.insert("otherDevices".into(), strings_value(&plan.other_devices));
        out.insert("wrongModes".into(), strings_value(&plan.wrong_modes));
        let moved = moved_actions(&action_blocks(&loaded.wires), &moves);
        out.insert(
            "brings".into(),
            strings_value(&brings(&moved_actions(&plan.actions, &moves))),
        );
        // The wire sentences after the outputs move.
        let library = crate::device_zip::action_library(&moved);
        let wires: Vec<Value> = loaded
            .wires
            .get("modes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .map(|mode| {
                let mut row = Doc::new();
                let name = first_text(&[mode.get("name")]);
                row.insert(
                    "name".into(),
                    if name.is_empty() {
                        "Default".to_owned()
                    } else {
                        name
                    }
                    .into(),
                );
                row.insert(
                    "lines".into(),
                    strings_value(&wire_lines(mode, &library, self.world)),
                );
                Value::Object(row)
            })
            .collect();
        out.insert("wireLines".into(), Value::Array(wires));
        // Import would change nothing on the device: the window says so (08 S116).
        let unchanged = self.changes_nothing(
            &loaded,
            &target,
            &target_guid,
            &guid,
            selection,
            &chosen,
            &plan,
            limits.as_ref(),
            profile,
        );
        out.insert("unchanged".into(), unchanged.into());
        Ok(out)
    }
}
