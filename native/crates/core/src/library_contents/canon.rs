// SPDX-License-Identifier: GPL-3.0-only

//! One text for everything that means the same, so two configurations can be compared by what
//! they hold: ids, the order of keys and properties, the spelling of numbers, the names of
//! picture and sound files, and what this PC adds to a module file are no difference.

use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::device_pack::{normalize_layout, MAP_VIEW_KEYS};
use crate::device_zip::{guid_hex, truthy};
use crate::file_refs::{kept, shown};
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Binding, Element, Node};
use crate::usages::actions::{label_of, prop};

pub(super) type Doc = Map<String, Value>;

pub(super) fn digest(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// A picture as two configurations compare it: by its bytes; one that can't be read by its
/// name (S79, S82).
pub(super) fn picture_word(name: &str, bytes: Option<&[u8]>) -> String {
    bytes.map_or_else(|| name.to_owned(), digest)
}

/// A number in one spelling ("1.0", "1" and "+1" are "1"); None for other text.
fn number(text: &str) -> Option<String> {
    let text = text.trim();
    if !text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) {
        return None;
    }
    if let Ok(whole) = text.parse::<i64>() {
        return Some(whole.to_string());
    }
    let value = text.parse::<f64>().ok().filter(|v| v.is_finite())?;
    Some(if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    })
}

// ---- module files -------------------------------------------------------------------

/// Nothing is in it: the same as not being there.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.values().all(is_empty),
        _ => false,
    }
}

/// `value` in one text ("" when it holds nothing), each string as `word` gives it.
pub(super) fn json_text(value: &Value, word: &dyn Fn(&str) -> String) -> String {
    fn write(value: &Value, word: &dyn Fn(&str) -> String, out: &mut String) {
        match value {
            Value::Null => out.push_str("null"),
            Value::Bool(on) => out.push_str(if *on { "true" } else { "false" }),
            Value::Number(n) => {
                let text = n.to_string();
                out.push_str(&number(&text).unwrap_or(text));
            }
            Value::String(text) => out.push_str(&format!("{:?}", word(text.trim()))),
            Value::Array(items) => {
                out.push('[');
                for item in items {
                    write(item, word, out);
                    out.push(',');
                }
                out.push(']');
            }
            Value::Object(map) => {
                let mut held: Vec<(&String, &Value)> =
                    map.iter().filter(|(_, v)| !is_empty(v)).collect();
                held.sort_by(|a, b| a.0.cmp(b.0));
                out.push('{');
                for (key, item) in held {
                    out.push_str(&format!("{key:?}:"));
                    write(item, word, out);
                    out.push(',');
                }
                out.push('}');
            }
        }
    }
    let mut out = String::new();
    if !is_empty(value) {
        write(value, word, &mut out);
    }
    out
}

/// A module file without what is no setting: which device it is, how the map was last viewed,
/// the ids of the actions OSC's feedback rows watch, and the order of the selected controls.
pub(super) fn tidy(doc: &Doc) -> Doc {
    let mut out = doc.clone();
    for key in [
        "kind",
        "device",
        "direction",
        "boundName",
        "boundGuidLocal",
        "pack",
        "damaged",
    ] {
        out.shift_remove(key);
    }
    if let Some(Value::Object(claim)) = out.get_mut("claim") {
        for bucket in ["buttons", "axes", "hats", "keys"] {
            if let Some(Value::Array(items)) = claim.get_mut(bucket) {
                items.sort_by_key(|v| v.as_i64().unwrap_or(0));
                items.dedup();
            }
        }
        if !truthy(claim.get("keysChosen")) {
            claim.shift_remove("keysChosen");
        }
    }
    if let Some(Value::Object(axes)) = out.get_mut("calibration") {
        for curve in axes.values_mut().filter_map(Value::as_array_mut) {
            // An older curve doesn't say whether the axis is inverted: it isn't.
            if curve.len() == 4 {
                curve.push(Value::Bool(false));
            }
            // "0.0 to 65535.0" reads as "0 to 65535".
            for end in curve.iter_mut().filter(|v| v.is_f64()) {
                let whole = number(&end.to_string()).and_then(|text| text.parse::<i64>().ok());
                if let Some(whole) = whole {
                    *end = whole.into();
                }
            }
        }
    }
    if let Some(Value::Object(ui)) = out.get_mut("ui") {
        for key in MAP_VIEW_KEYS {
            ui.shift_remove(key);
        }
    }
    if let Some(layout) = out.get_mut("layout") {
        *layout = normalize_layout(layout);
    }
    let rows = out.get_mut("feedback").and_then(Value::as_array_mut);
    for row in rows.into_iter().flatten() {
        if let Some(source) = row.get_mut("source").and_then(Value::as_object_mut) {
            source.shift_remove("action");
        }
    }
    out
}

/// A whole module file in one text: the map's layers are known by their place, not their ids.
pub(super) fn module_text(doc: &Doc) -> String {
    let mut doc = tidy(doc);
    let mut places: HashMap<String, String> = HashMap::new();
    let nodes = doc.get_mut("nodes").and_then(Value::as_array_mut);
    for (at, node) in nodes.into_iter().flatten().enumerate() {
        if let Some(id) = take_id(node) {
            places.insert(id, format!("layer {at}"));
        }
    }
    json_text(&Value::Object(doc), &|text| {
        places.get(text).cloned().unwrap_or_else(|| text.to_owned())
    })
}

/// Takes a map layer's id out of it.
pub(super) fn take_id(node: &mut Value) -> Option<String> {
    match node.as_object_mut()?.shift_remove("id")? {
        Value::String(id) if !id.is_empty() => Some(id),
        _ => None,
    }
}

// ---- actions ------------------------------------------------------------------------

/// The actions of a configuration, each in one text with the actions inside it.
pub(super) struct Actions<'a> {
    library: HashMap<String, &'a Element>,
    /// The stick they are for (`guid_hex`): the same stick in every file.
    own: String,
    /// A Send OSC target's id -> what it sends to.
    targets: HashMap<String, String>,
    /// A sound of the file by its name (lower case) -> its bytes' digest.
    sounds: HashMap<String, String>,
    done: RefCell<HashMap<String, String>>,
}

impl<'a> Actions<'a> {
    pub(super) fn new(
        library: &'a [Element],
        own: &str,
        wires: &Doc,
        sounds: HashMap<String, String>,
    ) -> Actions<'a> {
        let text = |row: &Value, key: &str| row.get(key).map(word_of).unwrap_or_default();
        let targets = wires
            .get("oscTargets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|row| {
                let to = [text(row, "name"), text(row, "host"), text(row, "port")];
                (text(row, "id"), json!(to).to_string())
            })
            .collect();
        let library = library
            .iter()
            .filter_map(|a| Some((normalize_uuid(a.attribute("id")?), a)))
            .collect();
        Actions {
            library,
            own: own.to_owned(),
            targets,
            sounds,
            done: RefCell::default(),
        }
    }

    /// A binding: how it is used and what it runs, without the first action in it when that is
    /// `curve` (compared on its own).
    pub(super) fn binding(&self, binding: &Binding, curve: Option<&str>) -> String {
        let mut parts = vec![binding.behavior.trim().to_lowercase()];
        if let Some(button) = &binding.virtual_button {
            parts.push(self.element(button, &mut Vec::new()));
        }
        let root = self.library.get(&normalize_uuid(&binding.root_action));
        let mut root = root.map(|root| (*root).clone());
        if let (Some(root), Some(curve)) = (&mut root, curve) {
            drop_child(root, &normalize_uuid(curve));
        }
        if let Some(root) = &root {
            parts.push(self.element(root, &mut Vec::new()));
        }
        digest(json!(parts).to_string().as_bytes())
    }

    /// An action by its id; `above`: the actions it is inside.
    pub(super) fn action(&self, id: &str, above: &mut Vec<String>) -> String {
        let id = normalize_uuid(id);
        let known = self.done.borrow().get(&id).cloned();
        if let Some(text) = known {
            return text;
        }
        let Some(found) = self.library.get(&id).filter(|_| !above.contains(&id)) else {
            return "nothing".to_owned();
        };
        above.push(id.clone());
        let text = digest(self.element(found, above).as_bytes());
        above.pop();
        self.done.borrow_mut().insert(id, text.clone());
        text
    }

    fn element(&self, node: &Element, above: &mut Vec<String>) -> String {
        // An input that has its number: the permanent id beside it differs between PCs.
        let numbered = ["input-id", "logical-input-id"]
            .iter()
            .any(|n| prop(node, n).is_some_and(|v| !v.trim().is_empty()));
        let mut parts: Vec<(String, String)> = node
            .attributes
            .iter()
            .filter(|(key, _)| key != "id" && !(key == "uid" && numbered))
            .map(|(key, value)| (format!("attribute {key}"), self.word(value)))
            .collect();
        for child in node.elements() {
            match child.tag.as_str() {
                "property" => {
                    let text = |tag: &str| child.child(tag).and_then(Element::text);
                    let name = text("name").unwrap_or_default();
                    let value = text("value").unwrap_or_default();
                    let skip = match name.as_str() {
                        "uid" | "osc-uid" | "logical-input-uid" => numbered,
                        // A Send OSC target is known by what it sends to.
                        "target-name" => true,
                        // An action nobody named has its type's name, or none.
                        "action-label" => value.trim().is_empty() || value == label_of(node),
                        _ => false,
                    };
                    if !skip {
                        let kind = child.attribute("type").unwrap_or_default();
                        parts.push((format!("property {name}"), self.value(kind, &name, &value)));
                    }
                }
                "action-id" => {
                    let id = child.text().unwrap_or_default();
                    parts.push(("action".to_owned(), self.action(id.trim(), above)));
                }
                tag => parts.push((format!("element {tag}"), self.element(child, above))),
            }
        }
        if node.elements().next().is_none() {
            let text = node.text().unwrap_or_default();
            parts.push((
                "text".to_owned(),
                number(&text).unwrap_or_else(|| self.word(&text)),
            ));
        }
        // Stable: entries of one name keep their order (a macro's steps).
        parts.sort_by(|a, b| a.0.cmp(&b.0));
        json!(parts).to_string()
    }

    fn value(&self, kind: &str, name: &str, value: &str) -> String {
        match (kind, name) {
            ("int" | "float", _) => number(value).unwrap_or_else(|| value.to_owned()),
            ("bool", _) => match value.trim().to_lowercase().as_str() {
                "1" | "true" => "true".to_owned(),
                "0" | "false" => "false".to_owned(),
                other => other.to_owned(),
            },
            ("point2d", _) => value
                .split(',')
                .map(|part| number(part).unwrap_or_else(|| part.to_owned()))
                .collect::<Vec<_>>()
                .join(","),
            (_, "executable" | "load-profile") => shown(value),
            (_, "filename") => self.sound(value),
            (_, "target") => {
                let known = self.targets.get(value.trim()).cloned();
                known.unwrap_or_else(|| value.to_owned())
            }
            _ => self.word(value),
        }
    }

    /// A sound by its bytes when the file brings it, else by its name.
    fn sound(&self, path: &str) -> String {
        let Some(sound) = kept(path) else {
            return path.to_owned();
        };
        let own = sound.device.is_empty()
            || guid_hex(&sound.device).as_deref() == Some(self.own.as_str());
        let known = self.sounds.get(&sound.file.to_lowercase()).filter(|_| own);
        known.cloned().unwrap_or(sound.file)
    }

    /// A device id in one spelling, the stick's own as "this device".
    fn word(&self, text: &str) -> String {
        match guid_hex(text) {
            Some(id) if id == self.own => "this device".to_owned(),
            Some(id) => id,
            None => text.to_owned(),
        }
    }
}

fn word_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_owned(),
        other if truthy(Some(other)) => other.to_string(),
        _ => String::new(),
    }
}

/// Takes the first `<action-id>` of this action out of `node`; true when it was there.
fn drop_child(node: &mut Element, id: &str) -> bool {
    let at = node.children.iter().position(|child| {
        matches!(child, Node::Element(e) if e.tag == "action-id"
            && e.text().is_some_and(|t| normalize_uuid(&t) == id))
    });
    if let Some(at) = at {
        node.children.remove(at);
        return true;
    }
    node.children.iter_mut().any(|child| match child {
        Node::Element(e) => drop_child(e, id),
        Node::Text(_) => false,
    })
}
