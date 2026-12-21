// SPDX-License-Identifier: GPL-3.0-only

//! Reference text in a file: ids in action XML, picture names, layers and the layout (08 S72-S79). Moved out of `device_pack.rs`, no change.

use crate::event::InputType;
use crate::modules::is_output_name;
use crate::profile_model::normalize_uuid;
use crate::profile_xml::Element;
use crate::profile_xml::Node;
use serde_json::Value;
use std::collections::BTreeSet;
use std::collections::HashMap;

use super::*;

/// UUID-shaped text in `text` (`_UUID_RE.findall`): (offset, text).
pub(super) fn uuid_spans(text: &str) -> Vec<(usize, &str)> {
    let bytes = text.as_bytes();
    let shape = [8usize, 4, 4, 4, 12];
    let mut out = Vec::new();
    let mut i = 0;
    while i + 36 <= bytes.len() {
        let mut pos = i;
        let mut ok = true;
        for (g, len) in shape.iter().enumerate() {
            if !bytes[pos..pos + len].iter().all(u8::is_ascii_hexdigit) {
                ok = false;
                break;
            }
            pos += len;
            if g < 4 {
                if bytes[pos] != b'-' {
                    ok = false;
                    break;
                }
                pos += 1;
            }
        }
        if ok {
            out.push((i, &text[i..i + 36]));
            i += 36;
        } else {
            i += 1;
        }
    }
    out
}

/// `_swap_ids`: the blocks with each moved action id replaced.
pub(super) fn swap_ids(blocks: &[String], moves: &[(String, String)]) -> Vec<String> {
    if moves.is_empty() {
        return blocks.to_vec();
    }
    // The first move of an id is the one that counts.
    let mut new_ids: HashMap<&str, &str> = HashMap::new();
    for (old, new) in moves {
        new_ids.entry(old).or_insert(new);
    }
    blocks
        .iter()
        .map(|block| {
            let mut out = String::with_capacity(block.len());
            let mut last = 0;
            for (at, found) in uuid_spans(block) {
                out.push_str(&block[last..at]);
                let key = found.to_ascii_lowercase();
                match new_ids.get(key.as_str()) {
                    Some(new) => out.push_str(new),
                    None => out.push_str(found),
                }
                last = at + found.len();
            }
            out.push_str(&block[last..]);
            out
        })
        .collect()
}

pub(super) fn find_child_mut<'a>(node: &'a mut Element, tag: &str) -> Option<&'a mut Element> {
    node.children.iter_mut().find_map(|n| match n {
        Node::Element(e) if e.tag == tag => Some(e),
        _ => None,
    })
}

/// `node.findtext(tag)`: "" for an empty element, None when there is none.
pub(super) fn find_text(node: &Element, tag: &str) -> Option<String> {
    node.child(tag).map(|c| c.text().unwrap_or_default())
}

/// A number the Python reads with `int(...)` of an `input-id`: digits, or a UUID's value.
pub(super) fn parse_id(text: &str) -> Option<u128> {
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
        return text.parse().ok();
    }
    let n = normalize_uuid(text);
    let hex: String = n.chars().filter(|c| *c != '-').collect();
    if hex.len() == 32 && n.len() == 36 {
        return u128::from_str_radix(&hex, 16).ok();
    }
    None
}

/// `(InputType, number)` of an input block (`read_subelement` twice); None on any error.
pub(super) fn input_ref(node: &Element) -> Option<(InputType, u128)> {
    let kind_text = node.child("input-type")?.text()?;
    if kind_text != kind_text.trim() {
        return None;
    }
    let kind = InputType::from_name(&kind_text).ok()?;
    let number = parse_id(&node.child("input-id")?.text()?)?;
    Some((kind, number))
}

pub(super) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
        None => String::new(),
    }
}

// ---- picture references and document helpers (store.py) ---------------------------

/// `store.normal_ref`: any stored picture reference as `pictures/<file name>`.
pub(super) fn normal_ref(stored: &str) -> String {
    let text = stored.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_lowercase();
    let b = text.as_bytes();
    let absolute = lower.starts_with("file:")
        || text.starts_with("\\\\")
        || text.starts_with("//")
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'/' | b'\\'));
    if absolute {
        return text.to_owned();
    }
    let name = path_name(&text.replace('\\', "/"));
    if name.is_empty() {
        String::new()
    } else {
        picture_ref(&name)
    }
}

/// `store.picture_ref`: `pictures/<name>`.
pub(super) fn picture_ref(name: &str) -> String {
    format!("{PICTURES}/{}", path_name(&name.replace('\\', "/")))
}

/// `store.device_image_ref`.
pub(super) fn device_image_ref(doc: &Doc) -> String {
    match doc.get(DEVICE_IMAGE_KEY) {
        Some(Value::String(s)) => normal_ref(s),
        _ => String::new(),
    }
}

/// `store.is_background`.
pub(super) fn is_background(node: &Value) -> bool {
    node.get("plane").and_then(Value::as_str) == Some("background")
}

pub(super) fn is_picture(node: &Value) -> bool {
    node.is_object()
        && (node.get("kind").and_then(Value::as_str) == Some("image")
            || node.get("shape").and_then(Value::as_str) == Some("image"))
}

/// `store._layer_refs`: the pictures the map's layers name, as stored.
pub(super) fn layer_refs(doc: &Doc) -> BTreeSet<String> {
    fn walk(v: &Value, refs: &mut BTreeSet<String>) {
        match v {
            Value::Object(map) => {
                let image = map.get("shape").and_then(Value::as_str) == Some("image")
                    || map.get("kind").and_then(Value::as_str) == Some("image");
                if image {
                    if let Some(src) = map.get("src").filter(|s| truthy(s)) {
                        refs.insert(py_str(src).trim().to_owned());
                    }
                }
                for inner in map.values() {
                    walk(inner, refs);
                }
            }
            Value::Array(items) => {
                for inner in items {
                    walk(inner, refs);
                }
            }
            _ => {}
        }
    }
    let mut refs = BTreeSet::new();
    if let Some(nodes) = doc.get("nodes") {
        walk(nodes, &mut refs);
    }
    refs.remove("");
    refs
}

/// `store.named_refs` without the device's background picture: that one is only ever in
/// the pack's files, never a string of the document, so it can't change a document.
pub(super) fn named_refs(doc: &Doc) -> BTreeSet<String> {
    let mut refs = layer_refs(doc);
    let image = device_image_ref(doc);
    if !image.is_empty() {
        refs.insert(image);
    }
    refs
}

/// `device_zip.replace_strings`.
pub(super) fn replace_strings(value: &Value, mapping: &HashMap<String, String>) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), replace_strings(v, mapping)))
                .collect(),
        ),
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| replace_strings(v, mapping)).collect())
        }
        Value::String(s) => match mapping.get(s) {
            Some(new) => Value::String(new.clone()),
            None => value.clone(),
        },
        other => other.clone(),
    }
}

/// `_gmap_ref`: a device folder's `pictures/x` as the import's `x`.
pub(super) fn gmap_ref(r: &str) -> String {
    let plain = r.replace('\\', "/");
    match plain.strip_prefix("pictures/") {
        Some(rest) => rest.to_owned(),
        None => r.to_owned(),
    }
}

pub(super) fn plain_refs(doc: &Doc) -> Doc {
    let mapping: HashMap<String, String> = named_refs(doc)
        .into_iter()
        .map(|r| {
            let plain = gmap_ref(&r);
            (r, plain)
        })
        .collect();
    match replace_strings(&Value::Object(doc.clone()), &mapping) {
        Value::Object(map) => map,
        _ => Doc::new(),
    }
}

/// `store.normalize_layout`.
pub fn normalize_layout(raw: &Value) -> Value {
    let raw = raw.as_object().cloned().unwrap_or_default();
    let clean = |v: &Value| {
        py_str(&if truthy(v) {
            v.clone()
        } else {
            Value::String(String::new())
        })
        .trim()
        .to_owned()
    };
    let mut groups: Vec<String> = Vec::new();
    if let Some(list) = raw.get("groups").and_then(Value::as_array) {
        for name in list {
            let text = clean(name);
            if !text.is_empty() && !groups.contains(&text) {
                groups.push(text);
            }
        }
    }
    let mut order: Vec<String> = Vec::new();
    if let Some(list) = raw.get("order").and_then(Value::as_array) {
        for key in list {
            let text = clean(key);
            if !text.is_empty() && !order.contains(&text) {
                order.push(text);
            }
        }
    }
    let mut group_of = Doc::new();
    if let Some(found) = raw.get("group_of").and_then(Value::as_object) {
        for (key, name) in found {
            let text = clean(name);
            if !key.trim().is_empty() && groups.contains(&text) {
                group_of.insert(key.trim().to_owned(), Value::String(text));
            }
        }
    }
    let mut out = Doc::new();
    out.insert(
        "groups".into(),
        Value::Array(groups.into_iter().map(Value::String).collect()),
    );
    out.insert(
        "order".into(),
        Value::Array(order.into_iter().map(Value::String).collect()),
    );
    out.insert("group_of".into(), Value::Object(group_of));
    Value::Object(out)
}

pub(super) fn layout_is_empty(layout: &Value) -> bool {
    let empty = |k: &str| match layout.get(k) {
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
        _ => true,
    };
    empty("groups") && empty("order") && empty("group_of")
}

/// `store.doc_direction`: "dest" or "source".
pub(super) fn doc_direction(doc: &Doc, exported_name: &str) -> &'static str {
    let label = dict_of(doc.get("pack"));
    let named = first_text(&[doc.get("device"), label.get("exportedName")]);
    let named = if named.is_empty() {
        exported_name.to_owned()
    } else {
        named
    };
    if is_output_name(&named) {
        return "dest";
    }
    let raw = doc
        .get("direction")
        .map(py_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    match raw.as_str() {
        "source" => "source",
        "dest" => "dest",
        _ => {
            if is_output_name(exported_name) {
                "dest"
            } else {
                "source"
            }
        }
    }
}

/// `store.safe_picture_name`.
pub fn safe_picture_name(name: &str, fallback: &str) -> String {
    let raw = path_name(&name.replace('\\', "/"));
    if raw.is_empty() {
        return fallback.to_owned();
    }
    let kept: String = raw
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut out = kept.trim_matches(|c| c == '.' || c == '_').to_owned();
    if out.is_empty() {
        out = fallback.to_owned();
    }
    if !PICTURE_EXT.contains(&suffix_of(&out).to_lowercase().as_str()) {
        out.push_str(suffix_of(fallback));
    }
    out
}

/// `member_kind(node, member)`: "btn", "axis" or "hat".
pub(crate) fn member_kind(node: &Value, member: &Value) -> &'static str {
    let own = member
        .get("kind")
        .filter(|v| truthy(v))
        .map(py_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    match own.as_str() {
        "axis" => "axis",
        "hat" => "hat",
        "btn" | "button" => "btn",
        _ => {
            if node.get("kind").and_then(Value::as_str) == Some("axis_stack") {
                "axis"
            } else {
                "btn"
            }
        }
    }
}
