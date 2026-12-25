// SPDX-License-Identifier: GPL-3.0-only

//! One text for everything that means the same, so two configurations can be compared by what
//! they hold: ids, the order of keys and properties, the spelling of numbers, the names of
//! picture and sound files, what this PC adds to a module file, and where a box sits on the
//! canvas (16 S97; 10 S79, S82) are no difference. The order of the connections that leave one
//! point is a difference.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::binding_summary::Shape;
use crate::device_pack::{normalize_layout, MAP_VIEW_KEYS};
use crate::device_zip::{guid_hex, truthy};
use crate::file_refs::{kept, shown};
use crate::flow::{connections_of, lane_of, BoxConnection};
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Binding, Element};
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
            // A row the converter made for a split box lists every copy's id (09 S158).
            source.shift_remove("actions");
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

/// The Sensitivity window's boxes on an axis binding (05 S157), as its texts read them: they
/// are compared on their own (`curve_settings`, the Sensitivity row), and what follows them is
/// part of the binding (10 S79).
pub(super) struct CurvePart<'s, 'a> {
    pub(super) shape: &'s Shape<'a>,
}

/// The shape's curves: the Normal one, then the Precision one when there is one.
fn curves_of<'a>(shape: &Shape<'a>) -> impl Iterator<Item = &'a Element> {
    [Some(shape.normal), shape.precision].into_iter().flatten()
}

fn id_of(element: &Element) -> String {
    normalize_uuid(element.attribute("id").unwrap_or_default())
}

/// The actions of a configuration, each in one text with the actions inside it.
pub(super) struct Actions<'a> {
    library: HashMap<String, &'a Element>,
    /// The stick they are for (`guid_hex`): the same stick in every file.
    own: String,
    /// A Send OSC target's id -> what it sends to.
    targets: HashMap<String, String>,
    /// A sound of the file by its name (lower case) -> its bytes' digest.
    sounds: HashMap<String, String>,
    /// A start's id (normalised) -> the boxes whose `<lane binding>` names it: boxes no
    /// connection reaches that still belong to it (04 S14).
    lanes: HashMap<String, Vec<String>>,
    done: RefCell<HashMap<String, String>>,
    /// The lowest place in the stack of the box being read that a connection back round a loop
    /// went to (`usize::MAX`: none): a text that depends on a box above it is not kept.
    back: Cell<usize>,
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
        let library: HashMap<String, &'a Element> = library
            .iter()
            .filter_map(|a| Some((normalize_uuid(a.attribute("id")?), a)))
            .collect();
        let mut lanes: HashMap<String, Vec<String>> = HashMap::new();
        for (id, element) in &library {
            if let Some(start) = lane_of(element).and_then(|lane| lane.binding) {
                lanes
                    .entry(normalize_uuid(&start))
                    .or_default()
                    .push(id.clone());
            }
        }
        Actions {
            library,
            lanes,
            back: Cell::new(usize::MAX),
            own: own.to_owned(),
            targets,
            sounds,
            done: RefCell::default(),
        }
    }

    /// A binding start: how it is used, its Note and what its connections lead to; with
    /// `curve`, the Sensitivity window's boxes it connects to first are left out and what
    /// follows them stands in their place (`past_the_curve`). Ids, places and the ids of
    /// connections are left out; the order of the connections on a point is not.
    pub(super) fn binding(&self, binding: &Binding, curve: Option<&CurvePart<'_, '_>>) -> String {
        let mut parts = vec![binding.behavior.trim().to_lowercase()];
        if let Some(button) = &binding.virtual_button {
            parts.push(self.element(button, &mut Vec::new()));
        }
        let note = binding.note.trim();
        if !note.is_empty() {
            parts.push(format!("note {note}"));
        }
        match curve {
            Some(curve) => parts.extend(self.past_the_curve(binding, curve)),
            None => parts.push(self.points(&binding.connections, &mut Vec::new())),
        }
        // A cut gate leader is a difference (gates pass 35 a, 16 S97); its look, free ends and
        // the sizes are layout.
        for gate in crate::flow::Gate::ALL {
            if let Some(cut) = binding.gate_leaders.get(gate).cut {
                parts.push(format!("cut {} {}", gate.name(), cut.name()));
            }
        }
        // Boxes only its lane holds (no connection reaches them) are part of it too.
        let mut lane: Vec<String> = self
            .lanes
            .get(&normalize_uuid(&binding.id))
            .into_iter()
            .flatten()
            .map(|id| self.action(id, &mut Vec::new()))
            .collect();
        lane.sort();
        if !lane.is_empty() {
            parts.push(json!(lane).to_string());
        }
        digest(json!(parts).to_string().as_bytes())
    }

    /// What a start's connections lead to past the Sensitivity window's boxes (10 S79): what
    /// the curves connect to takes the place of the start's connection to the first box. The
    /// boxes after the curves get another value than the boxes beside them, which the start's
    /// later connections lead to (16 S17), even when the curve is Linear, so each list is kept
    /// apart: the Normal curve's, the start's later ones, the Precision curve's when they aren't
    /// the Normal's, and the Condition's other connections. With nothing beside it a Linear curve
    /// reads as no curve.
    fn past_the_curve(&self, binding: &Binding, curve: &CurvePart<'_, '_>) -> Vec<String> {
        let shape = curve.shape;
        let first = id_of(shape.condition.unwrap_or(shape.normal));
        let into_first = |c: &BoxConnection| normalize_uuid(&c.to) == first;
        let mut start: Vec<&BoxConnection> = binding.connections.iter().collect();
        start.sort_by_key(|c| (c.point.clone(), c.order));
        let normal = connections_of(shape.normal);
        let after = self.points(&normal, &mut Vec::new());
        let precision = shape
            .precision
            .map(|found| self.points(&connections_of(found), &mut Vec::new()))
            .filter(|text| *text != after);
        let mut parts = vec![after];
        let beside: Vec<BoxConnection> = start
            .into_iter()
            .filter(|c| !into_first(c))
            .cloned()
            .collect();
        if !beside.is_empty() {
            parts.push(format!("beside {}", self.points(&beside, &mut Vec::new())));
        }
        if let Some(text) = precision {
            parts.push(format!("precision {text}"));
        }
        if let Some(condition) = shape.condition {
            let curves: Vec<String> = curves_of(shape).map(id_of).collect();
            let mut own = connections_of(condition);
            own.retain(|c| !curves.contains(&normalize_uuid(&c.to)));
            if !own.is_empty() {
                parts.push(format!("condition {}", self.points(&own, &mut Vec::new())));
            }
        }
        parts
    }

    /// Where connections lead, point by point, each point's boxes in their order.
    fn points(&self, connections: &[BoxConnection], above: &mut Vec<String>) -> String {
        let mut ordered: Vec<&BoxConnection> = connections.iter().collect();
        ordered.sort_by_key(|c| (c.point.clone(), c.order));
        let mut by_point: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for connection in ordered {
            let to = self.action(&connection.to, above);
            by_point
                .entry(connection.point.as_str())
                .or_default()
                .push(to);
        }
        json!(by_point).to_string()
    }

    /// A box by its id, with the boxes after it; `above`: the boxes it is reached through.
    pub(super) fn action(&self, id: &str, above: &mut Vec<String>) -> String {
        let id = normalize_uuid(id);
        let known = self.done.borrow().get(&id).cloned();
        if let Some(text) = known {
            return text;
        }
        let Some(found) = self.library.get(&id) else {
            return "nothing".to_owned();
        };
        if let Some(at) = above.iter().position(|a| *a == id) {
            // A connection back round a loop: how far back, not which box.
            self.back.set(self.back.get().min(at));
            return format!("loop {}", above.len() - at);
        }
        let depth = above.len();
        let outer = self.back.replace(usize::MAX);
        above.push(id.clone());
        let text = digest(self.element(found, above).as_bytes());
        above.pop();
        let reached = self.back.get();
        let whole = reached >= depth;
        if whole {
            self.done.borrow_mut().insert(id, text.clone());
        }
        self.back
            .set(outer.min(if whole { usize::MAX } else { reached }));
        text
    }

    /// The Sensitivity window's boxes in one text (the Sensitivity row): each one's own
    /// settings, without the boxes it connects to (10 S79).
    pub(super) fn curve_settings(&self, shape: &Shape<'_>) -> String {
        let texts: Vec<String> = shape
            .condition
            .into_iter()
            .chain(curves_of(shape))
            .map(|found| self.element_in(found, &mut Vec::new(), false))
            .collect();
        digest(json!(texts).to_string().as_bytes())
    }

    fn element(&self, node: &Element, above: &mut Vec<String>) -> String {
        self.element_in(node, above, true)
    }

    /// `with_connections`: whether the boxes the box connects to are part of its text.
    fn element_in(
        &self,
        node: &Element,
        above: &mut Vec<String>,
        with_connections: bool,
    ) -> String {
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
                // Where a box sits, which lane it is in and its connections (read below)
                // are no setting (16 S97).
                "place" | "lane" | "connect" => {}
                tag => parts.push((format!("element {tag}"), self.element(child, above))),
            }
        }
        let connections = connections_of(node);
        if with_connections && !connections.is_empty() {
            parts.push(("connections".to_owned(), self.points(&connections, above)));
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

#[cfg(test)]
mod tests {
    //! What "the same configuration" means for boxes and connections (16 S97; 10 S79, S82). Old
    //! code: the text kept every attribute, so a box's `<place x y>` and its ids made two
    //! equal bindings differ, and it followed `<action-id>` lists, not connections.

    use super::*;
    use crate::flow::OUT;
    use crate::profile_xml::parse_element;

    fn boxed(
        id: &str,
        threshold: &str,
        place: Option<(i32, i32)>,
        wires: &[(&str, &str, &str)],
    ) -> Element {
        let place = place.map_or_else(String::new, |(x, y)| format!(r#"<place x="{x}" y="{y}"/>"#));
        let wires: String = wires
            .iter()
            .map(|(cid, point, to)| format!(r#"<connect id="{cid}" point="{point}" to="{to}"/>"#))
            .collect();
        parse_element(&format!(
            r#"<action id="{id}" type="tempo"><property type="float"><name>threshold</name><value>{threshold}</value></property>{place}{wires}</action>"#
        ))
        .unwrap()
    }

    fn start(id: &str, to: &[(&str, &str)]) -> Binding {
        Binding {
            id: id.to_owned(),
            behavior: "button".to_owned(),
            virtual_button: None,
            note: String::new(),
            place: None,
            gate_places: crate::flow::GatePlaces::default(),
            size: crate::flow::SavedSize::default(),
            gate_sizes: crate::flow::GateSizes::default(),
            gate_leaders: crate::flow::GateLeaders::default(),
            plugin_command: None,
            connections: to
                .iter()
                .zip(1u32..)
                .map(|((cid, to), order)| BoxConnection {
                    id: (*cid).to_owned(),
                    from: id.to_owned(),
                    point: OUT.to_owned(),
                    to: (*to).to_owned(),
                    order,
                    // Layout is never compared (16 S97): always the default look.
                    look: crate::flow::LeaderLook::default(),
                })
                .collect(),
        }
    }

    fn text(library: &[Element], binding: &Binding) -> String {
        Actions::new(library, "own", &Doc::new(), HashMap::new()).binding(binding, None)
    }

    /// A fork: a start into box 1, which sends `short` to box 2 and `long` to box 3.
    fn fork(
        ids: [&str; 3],
        places: [Option<(i32, i32)>; 3],
        cids: [&str; 3],
    ) -> (Vec<Element>, Binding) {
        let [a, b, c] = ids;
        let library = vec![
            boxed(
                a,
                "0.5",
                places[0],
                &[(cids[1], "short", b), (cids[2], "long", c)],
            ),
            boxed(b, "0.1", places[1], &[]),
            boxed(c, "0.2", places[2], &[]),
        ];
        (library, start("s1", &[(cids[0], a)]))
    }

    #[test]
    fn a_moved_box_and_new_ids_are_no_difference() {
        let none = [None; 3];
        let (lib1, s1) = fork(["a1", "b1", "c1"], none, ["k1", "k2", "k3"]);
        let moved = [Some((40, 120)), Some((-5, 9)), None];
        let (lib2, s2) = fork(["a9", "b9", "c9"], moved, ["z1", "z2", "z3"]);
        assert_eq!(text(&lib1, &s1), text(&lib2, &s2));
    }

    /// Gates pass 35 a (16 S97): a cut gate leader makes the Library's "differs"; its look, a
    /// moved free end and a size don't. Fails on a9e14cddf: `Binding` had no gate leaders.
    #[test]
    fn a_cut_gate_leader_is_a_difference_and_its_look_is_not() {
        use crate::flow::{GateCut, Place};
        let (lib, whole) = fork(["a1", "b1", "c1"], [None; 3], ["k1", "k2", "k3"]);
        let mut cut = whole.clone();
        cut.gate_leaders.claim.cut = Some(GateCut::Input(Place { x: 1, y: 2 }));
        assert_ne!(text(&lib, &whole), text(&lib, &cut));
        let mut moved = cut.clone();
        moved.gate_leaders.claim.cut = Some(GateCut::Input(Place { x: 9, y: 9 }));
        moved.gate_leaders.claim.look.color = "#ff0000".to_owned();
        moved.size.w = Some(300);
        assert_eq!(text(&lib, &cut), text(&lib, &moved));
        let mut styled = whole.clone();
        styled.gate_leaders.mode.look.weight = 20;
        assert_eq!(text(&lib, &whole), text(&lib, &styled));
    }

    #[test]
    fn a_different_order_among_the_connections_of_one_point_is_a_difference() {
        let two = |first: &str, second: &str| {
            let library = vec![boxed("x", "0.1", None, &[]), boxed("y", "0.2", None, &[])];
            let id = |name: &str| if name == "x" { "x" } else { "y" };
            (
                library,
                start("s", &[("k1", id(first)), ("k2", id(second))]),
            )
        };
        let (lib, xy) = two("x", "y");
        let (_, yx) = two("y", "x");
        assert_ne!(text(&lib, &xy), text(&lib, &yx));
    }

    #[test]
    fn another_point_or_another_setting_is_a_difference() {
        let none = [None; 3];
        let (lib, s) = fork(["a1", "b1", "c1"], none, ["k1", "k2", "k3"]);
        // The same boxes with the short and long points swapped.
        let swapped = vec![
            boxed(
                "a1",
                "0.5",
                None,
                &[("k2", "long", "b1"), ("k3", "short", "c1")],
            ),
            lib[1].clone(),
            lib[2].clone(),
        ];
        assert_ne!(text(&lib, &s), text(&swapped, &s));
        let mut changed = lib.clone();
        changed[2] = boxed("c1", "0.3", None, &[]);
        assert_ne!(text(&lib, &s), text(&changed, &s));
    }

    #[test]
    fn a_loop_is_read_by_its_shape_not_its_ids() {
        let ring = |a: &str, b: &str| {
            vec![
                boxed(a, "0.5", Some((1, 2)), &[("k1", OUT, b)]),
                boxed(b, "0.6", None, &[("k2", OUT, a)]),
            ]
        };
        let (one, two) = (ring("a1", "b1"), ring("a2", "b2"));
        assert_eq!(
            text(&one, &start("s", &[("c", "a1")])),
            text(&two, &start("t", &[("d", "a2")]))
        );
        let open = vec![
            boxed("a1", "0.5", None, &[("k1", OUT, "b1")]),
            boxed("b1", "0.6", None, &[]),
        ];
        assert_ne!(
            text(&one, &start("s", &[("c", "a1")])),
            text(&open, &start("s", &[("c", "a1")]))
        );
    }

    #[test]
    fn a_box_only_the_lane_of_a_start_holds_belongs_to_it() {
        let held = parse_element(
            r#"<action id="h" type="tempo"><lane mode="Default" binding="s1"/></action>"#,
        )
        .unwrap();
        let s = start("s1", &[]);
        assert_ne!(text(std::slice::from_ref(&held), &s), text(&[], &s));
        let other = start("s2", &[]);
        assert_eq!(text(&[held], &other), text(&[], &other));
    }

    /// The Sensitivity window's shape (05 S157) over these boxes: `curve` alone, or with
    /// `precision` (the Condition, the Precision curve) a Precision Condition whose false point
    /// leads to `curve`.
    fn shape<'a>(curve: &'a Element, precision: Option<(&'a Element, &'a Element)>) -> Shape<'a> {
        Shape {
            normal: curve,
            precision: precision.map(|(_, precision)| precision),
            normal_kind: "basic",
            precision_kind: precision.map(|_| "basic"),
            condition: precision.map(|(condition, _)| condition),
            condition_input: None,
            others: Vec::new(),
            beside: Vec::new(),
        }
    }

    /// The text of `binding` with `shape`'s boxes as its curve part.
    fn curved(library: &[Element], binding: &Binding, shape: &Shape<'_>) -> String {
        let actions = Actions::new(library, "own", &Doc::new(), HashMap::new());
        actions.binding(binding, Some(&CurvePart { shape }))
    }

    /// The curve's own settings are no part of the binding's text; what follows it is (10 S79).
    /// Old code: the start's connection to the curve was left out and nothing took its place,
    /// so another box after the curve read the same.
    #[test]
    fn the_curve_is_left_out_and_what_follows_it_is_not() {
        let library = |curve: &str, after: &str| {
            vec![
                boxed("g", curve, None, &[("k1", OUT, "x")]),
                boxed("x", after, None, &[]),
            ]
        };
        let s = start("s", &[("c", "g")]);
        let read = |library: &[Element]| curved(library, &s, &shape(&library[0], None));
        assert_eq!(read(&library("0.4", "0.1")), read(&library("0.8", "0.1")));
        assert_ne!(read(&library("0.4", "0.1")), read(&library("0.4", "0.2")));
    }

    /// A box after a curve gets the curve's value, a box beside it (a later connection of the
    /// start) the value as it came (16 S17): one moved from after the curve to beside it is a
    /// difference, a Linear curve too, which equals no curve only with nothing beside it. Old
    /// code: a Linear curve with a box beside it read as no curve, its boxes in one list.
    #[test]
    fn a_box_beside_a_curve_is_no_box_after_it() {
        let named = [
            ("x", "0.1"),
            ("y", "0.2"),
            ("z", "0.3"),
            ("w", "0.4"),
            ("v", "0.5"),
        ];
        let leaves: Vec<Element> = named
            .iter()
            .map(|(id, threshold)| boxed(id, threshold, None, &[]))
            .collect();
        let with = |wires: &[(&str, &str, &str)]| {
            let mut library = vec![boxed("g", "0.6", None, wires)];
            library.extend(leaves.iter().cloned());
            library
        };
        let gentle = |library: &[Element], binding: &Binding| {
            curved(library, binding, &shape(&library[0], None))
        };
        // g sends to x and y; or g sends to x and the start's next connection to y.
        let after = with(&[("k1", OUT, "x"), ("k2", OUT, "y")]);
        let beside = with(&[("k1", OUT, "x")]);
        assert_ne!(
            gentle(&after, &start("s", &[("c1", "g")])),
            gentle(&beside, &start("s", &[("c1", "g"), ("c2", "y")]))
        );
        // A Linear g sends to x, z and w; then the start goes on to y and v: those two get the
        // value as it came, so it is no list of five after no curve.
        let linear = with(&[("k1", OUT, "x"), ("k2", OUT, "z"), ("k3", OUT, "w")]);
        let s = start("s", &[("c1", "g"), ("c2", "y"), ("c3", "v")]);
        let plain = [
            ("c1", "x"),
            ("c2", "z"),
            ("c3", "w"),
            ("c4", "y"),
            ("c5", "v"),
        ];
        assert_ne!(gentle(&linear, &s), text(&leaves, &start("s", &plain)));
        // With nothing beside it the Linear g is no curve.
        let alone = start("s", &[("c1", "g")]);
        assert_eq!(
            gentle(&linear, &alone),
            text(&leaves, &start("s", &plain[..3]))
        );
    }

    /// A Precision Condition and its two curves are left out of the binding's text, and what
    /// the curves send to stays in it (05 S80a, 10 S79): the Precision curve's boxes count only
    /// when they aren't the Normal curve's, so both sending to one box reads as one curve
    /// sending to it. Old code: the Condition was left out with what follows it, so another box
    /// after the Precision curve read the same.
    #[test]
    fn a_precision_condition_and_its_curves_are_left_out_and_what_follows_them_is_not() {
        let library = |test: &str, precision: &str, to: &str| {
            vec![
                boxed(
                    "cond",
                    test,
                    None,
                    &[("t", "true", "p"), ("f", "false", "n")],
                ),
                boxed("n", "0.4", None, &[("k1", OUT, "a")]),
                boxed("p", precision, None, &[("k2", OUT, to)]),
                boxed("a", "0.1", None, &[]),
                boxed("b", "0.3", None, &[]),
            ]
        };
        let s = start("s", &[("c", "cond")]);
        let read = |library: &[Element]| {
            let found = shape(&library[1], Some((&library[0], &library[2])));
            curved(library, &s, &found)
        };
        let both_to_a = library("0.5", "0.2", "a");
        assert_ne!(read(&both_to_a), read(&library("0.5", "0.2", "b")));
        assert_eq!(read(&both_to_a), read(&library("0.9", "0.7", "a")));
        let lone = vec![
            boxed("n", "0.4", None, &[("k1", OUT, "a")]),
            boxed("a", "0.1", None, &[]),
        ];
        let one_curve = curved(&lone, &start("s", &[("c", "n")]), &shape(&lone[0], None));
        assert_eq!(read(&both_to_a), one_curve);
    }
}
