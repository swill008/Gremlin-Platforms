// SPDX-License-Identifier: GPL-3.0-only

//! What differs between two configurations (10 S79): bindings per mode, sensitivity, setup,
//! Device Map and calibration.

use super::canon::{take_id, tidy};
use super::*;
use crate::device_pack::{calibration_text, groups_lines, logical_lines, osc_lines, view_lines};

/// Shown for what a side doesn't have.
const NONE: &str = "\u{2014}";
/// Shown for what a side has and no words describe.
const SET: &str = "Set";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffRow {
    pub name: String,
    pub left: String,
    pub right: String,
    /// "changed", "added" (only on the right), "removed" or "same".
    pub change: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    pub rows: Vec<DiffRow>,
}

/// How many rows differ. The bindings by how they differ, the rest in all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub changed: usize,
    pub added: usize,
    pub removed: usize,
    pub curves: usize,
    pub names: usize,
    pub map: usize,
    pub calibration: usize,
}

impl Counts {
    pub fn json(&self) -> Value {
        json!({
            "bindings": {"changed": self.changed, "added": self.added, "removed": self.removed},
            "curves": self.curves,
            "names": self.names,
            "map": self.map,
            "calibration": self.calibration,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    /// Only sections that have rows; rows that are the same are in them too.
    pub sections: Vec<Section>,
    /// The parts with no difference, as a sentence.
    pub same: Vec<String>,
    pub counts: Counts,
}

impl Diff {
    pub fn json(&self) -> Value {
        let rows = |section: &Section| -> Vec<Value> {
            let rows = section.rows.iter();
            rows.map(
                |r| json!({"name": r.name, "left": r.left, "right": r.right, "change": r.change}),
            )
            .collect()
        };
        let sections: Vec<Value> = self
            .sections
            .iter()
            .map(|section| json!({"title": section.title, "rows": rows(section)}))
            .collect();
        json!({"sections": sections, "same": self.same, "counts": self.counts.json()})
    }
}

/// One side of a row: the words shown and the text compared.
type Side = Option<(String, String)>;

/// The rows of one input, on the left and on the right.
type Pair<'r> = (Option<&'r Row>, Option<&'r Row>);

/// The row of something each side has or not (None: neither has it).
fn row(name: &str, left: Side, right: Side) -> Option<DiffRow> {
    let (left, right, change) = match (left, right) {
        (None, None) => return None,
        (Some((left, _)), None) => (left, NONE.to_owned(), "removed"),
        (None, Some((right, _))) => (NONE.to_owned(), right, "added"),
        (Some((left, a)), Some((right, b))) if a == b => (left, right, "same"),
        (Some((left, _)), Some((right, _))) => {
            // It differs in something the words don't say.
            let right = if left == right {
                format!("{right} (different)")
            } else {
                right
            };
            (left, right, "changed")
        }
    };
    Some(DiffRow {
        name: name.to_owned(),
        left,
        right,
        change,
    })
}

/// The keys of both lists, each once, the left's first.
fn both<'k>(
    left: impl Iterator<Item = &'k String>,
    right: impl Iterator<Item = &'k String>,
) -> Vec<&'k String> {
    let mut seen: HashSet<&'k String> = HashSet::new();
    left.chain(right).filter(|key| seen.insert(*key)).collect()
}

/// What differs: `left` is the active configuration, `right` the other one ("added": only in
/// `right`).
pub fn compare(left: &Contents, right: &Contents) -> Diff {
    let mut counts = Counts::default();
    let mut sections = bindings(left, right);
    for found in sections.iter().flat_map(|s| &s.rows) {
        match found.change {
            "changed" => counts.changed += 1,
            "added" => counts.added += 1,
            "removed" => counts.removed += 1,
            _ => {}
        }
    }
    let mut same: Vec<String> = Vec::new();
    if counts == Counts::default() {
        same.push("bindings".to_owned());
    }
    let differences = |rows: &[DiffRow]| rows.iter().filter(|r| r.change != "same").count();
    let parts = [
        ("Sensitivity", "sensitivity", sensitivity(left, right)),
        ("Setup", "setup", setup(left, right)),
        ("Device Map", "Device Map", device_map(left, right)),
        ("Calibration", "calibration", calibration(left, right)),
    ];
    for (title, word, rows) in parts {
        let found = differences(&rows);
        match title {
            "Sensitivity" => counts.curves = found,
            "Setup" => counts.names = found,
            "Device Map" => counts.map = found,
            _ => counts.calibration = found,
        }
        if found == 0 {
            same.push(word.to_owned());
        }
        if !rows.is_empty() {
            let title = title.to_owned();
            sections.push(Section { title, rows });
        }
    }
    Diff {
        sections,
        same: same_text(&same),
        counts,
    }
}

/// "The Device Map and calibration are the same."
fn same_text(parts: &[String]) -> Vec<String> {
    let text = match parts {
        [] => return Vec::new(),
        all if all.len() == 5 => "Everything is the same.".to_owned(),
        [one] if one != "bindings" => format!("The {one} is the same."),
        some => format!("The {} are the same.", and_list(some)),
    };
    vec![text]
}

fn bindings(left: &Contents, right: &Contents) -> Vec<Section> {
    let mut modes = both(
        left.modes.iter().map(|(name, _)| name),
        right.modes.iter().map(|(name, _)| name),
    );
    modes.sort_by_key(|mode| mode.as_str() != DEFAULT);
    let mut out = Vec::new();
    for mode in modes {
        let mut keys: BTreeMap<((u8, i64), &str), Pair<'_>> = BTreeMap::new();
        for r in left.rows.iter().filter(|r| r.mode == *mode) {
            keys.entry((r.order, r.key.as_str())).or_default().0 = Some(r);
        }
        for r in right.rows.iter().filter(|r| r.mode == *mode) {
            keys.entry((r.order, r.key.as_str())).or_default().1 = Some(r);
        }
        let rows: Vec<DiffRow> = keys
            .into_values()
            .filter_map(|(a, b)| binding_row(a, b))
            .collect();
        if !rows.is_empty() {
            let title = format!("Bindings \u{b7} {mode} mode");
            out.push(Section { title, rows });
        }
    }
    out
}

fn binding_row(left: Option<&Row>, right: Option<&Row>) -> Option<DiffRow> {
    let shown = right.or(left)?;
    let mut friendly = [right, left].into_iter().flatten().map(|r| &r.friendly);
    let name = match friendly.find(|f| !f.is_empty()) {
        Some(friendly) => format!("{} \u{b7} {friendly}", shown.input),
        None => shown.input.clone(),
    };
    // The sensitivity of an axis only one side binds has no row of its own.
    let alone = left.is_none() || right.is_none();
    let side = |r: &Row| {
        let text = if alone && !r.curve.is_empty() {
            format!("{} \u{b7} {}", r.text(), r.curve)
        } else {
            r.text()
        };
        (text, r.canon.clone())
    };
    row(&name, left.map(side), right.map(side))
}

/// The axes both sides bind, where one of them has a curve.
fn sensitivity(left: &Contents, right: &Contents) -> Vec<DiffRow> {
    let mut out = Vec::new();
    for a in &left.rows {
        let mut rows = right.rows.iter();
        let Some(b) = rows.find(|b| b.mode == a.mode && b.key == a.key) else {
            continue;
        };
        if a.curve.is_empty() && b.curve.is_empty() {
            continue;
        }
        let name = if a.mode == DEFAULT {
            a.input.clone()
        } else {
            format!("{} in {}", a.input, a.mode)
        };
        let side = |r: &Row| {
            let words = if r.curve.is_empty() { LINEAR } else { &r.curve };
            Some((words.to_owned(), r.curve_canon.clone()))
        };
        out.extend(row(&name, side(a), side(b)));
    }
    out
}

fn plain(text: &str) -> String {
    text.to_owned()
}

/// A part of the module file as it is compared ("" when it holds nothing).
fn part(doc: &Doc, key: &str) -> String {
    let value = doc.get(key);
    value.map(|v| json_text(v, &plain)).unwrap_or_default()
}

/// A part no words describe: there or not.
fn set(canon: String) -> Side {
    (!canon.is_empty()).then(|| (SET.to_owned(), canon))
}

/// A part listed in lines: the lines only that side has.
fn lines_row(
    name: &str,
    left: (Vec<String>, String),
    right: (Vec<String>, String),
) -> Option<DiffRow> {
    let ((here, a), (there, b)) = (left, right);
    if a == b {
        return row(name, set(a), set(b));
    }
    let side = |own: &[String], other: &[String], canon: String| {
        // A line that ends in a full stop is the list's heading.
        let only = own
            .iter()
            .filter(|line| !other.contains(line) && !line.ends_with('.'));
        let text = only.cloned().collect::<Vec<_>>().join(", ");
        let text = if text.is_empty() { plain(SET) } else { text };
        (!canon.is_empty()).then_some((text, canon))
    };
    row(name, side(&here, &there, a), side(&there, &here, b))
}

/// The module file's parts with a row of their own; what is left is "Other settings".
const KNOWN_PARTS: [&str; 10] = [
    "claim",
    "deviceImage",
    "view",
    "layout",
    logical_store::KEY,
    "inputs",
    "server",
    "nodes",
    "ui",
    "calibration",
];

/// The words a document has for one list of its claim.
type ListOf = fn(&Doc) -> Vec<String>;

fn setup(left: &Contents, right: &Contents) -> Vec<DiffRow> {
    let mut out = Vec::new();
    let module = |side: &Contents| side.damaged.then(|| (plain("Damaged"), String::new()));
    out.extend(row("Module file", module(left), module(right)));
    let keys = both(
        left.names.iter().map(|(key, _, _)| key),
        right.names.iter().map(|(key, _, _)| key),
    );
    for key in keys {
        let find = |side: &Contents| side.names.iter().find(|(k, _, _)| k == key).cloned();
        let (a, b) = (find(left), find(right));
        let Some((_, control, _)) = b.as_ref().or(a.as_ref()) else {
            continue;
        };
        let name = format!("Name of {control}");
        let side = |found: Option<(String, String, String)>| found.map(|(_, _, n)| (n.clone(), n));
        out.extend(row(&name, side(a), side(b)));
    }
    let (here, there) = (tidy(&left.doc), tidy(&right.doc));
    let ticked = |side: &Contents, doc: &Doc| {
        let mut claim = doc.get("claim").cloned().unwrap_or_default();
        if let Some(claim) = claim.as_object_mut() {
            claim.shift_remove("friendly");
        }
        let canon = json_text(&claim, &plain);
        let text = if side.ticked.is_empty() {
            plain("None")
        } else {
            named(&side.ticked)
        };
        (!canon.is_empty()).then_some((text, canon))
    };
    let (a, b) = (ticked(left, &here), ticked(right, &there));
    out.extend(row("Selected controls", a, b));
    let image = |side: &Contents, doc: &Doc| {
        let stored = doc.get("deviceImage").and_then(Value::as_str)?;
        (!stored.trim().is_empty()).then(|| (plain("Picture"), side.picture_digest(stored)))
    };
    let (a, b) = (image(left, &here), image(right, &there));
    out.extend(row("Device image", a, b));
    let lists: [(&str, &str, ListOf); 3] = [
        ("Appearance", "view", view_lines),
        ("Groups and order", "layout", groups_lines),
        ("Logical Device inputs", logical_store::KEY, logical_lines),
    ];
    for (name, key, lines) in lists {
        let a = (lines(&here), part(&here, key));
        let b = (lines(&there), part(&there, key));
        out.extend(lines_row(name, a, b));
    }
    let osc = |doc: &Doc| {
        let canon = part(doc, "inputs") + &part(doc, "server");
        (osc_lines(doc), canon)
    };
    out.extend(lines_row("OSC inputs and server", osc(&here), osc(&there)));
    let rest = |doc: &Doc| {
        let mut doc = doc.clone();
        for key in KNOWN_PARTS {
            doc.shift_remove(key);
        }
        set(json_text(&Value::Object(doc), &plain))
    };
    out.extend(row("Other settings", rest(&here), rest(&there)));
    out
}

/// One layer of a map, ready to be compared.
struct Layer {
    /// The control, or the kind of layer, with its place among those of that name.
    name: String,
    friendly: String,
    /// The whole layer, and the layer without where it stands.
    canon: String,
    unplaced: String,
}

const PLACE: [&str; 8] = ["hotFx", "hotFy", "chipFx", "chipFy", "fx", "fy", "x", "y"];

fn text_of<'v>(node: &'v Value, key: &str) -> &'v str {
    node.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// What a layer of the map is called.
fn layer_name(node: &Value, numbered: bool) -> String {
    let controls: Vec<String> = map::controls_of(node)
        .into_iter()
        .map(|(kind, number)| base_name(kind, &number.to_string(), numbered))
        .collect();
    let picture = text_of(node, "shape") == "image" || text_of(node, "kind") == "image";
    let background = text_of(node, "plane") == "background";
    match controls.as_slice() {
        [] => plain(match (background, picture) {
            (true, true) => "Background image",
            (true, false) => "Background layer",
            (false, true) => "Map image",
            (false, false) => "Drawing",
        }),
        [one] if node.get("members").is_none() => one.clone(),
        many => format!("Group of {}", and_list(many)),
    }
}

impl Contents {
    /// A picture by its bytes; one that isn't in the file by its name.
    fn picture_digest(&self, stored: &str) -> String {
        let name = path_name(stored);
        let found = self.pictures.iter().find(|(file, _)| *file == name);
        picture_word(stored, found.map(|(_, data)| data.as_slice()))
    }

    fn layers(&self) -> Vec<Layer> {
        let numbered = has_numbered_axes(&self.doc);
        let nodes = self.doc.get("nodes").and_then(Value::as_array);
        let nodes = nodes.into_iter().flatten().filter(|n| n.is_object());
        let nodes: Vec<&Value> = nodes.collect();
        let mut times: HashMap<String, usize> = HashMap::new();
        let mut names: Vec<String> = Vec::new();
        for node in &nodes {
            let name = layer_name(node, numbered);
            let time = times.entry(name.clone()).or_default();
            *time += 1;
            names.push(match *time {
                1 => name,
                again => format!("{name} ({again})"),
            });
        }
        // A layer that names another one (a line to a chip) names it by its control.
        let ids: HashMap<&str, &String> = nodes
            .iter()
            .map(|node| text_of(node, "id"))
            .zip(&names)
            .filter(|(id, _)| !id.is_empty())
            .collect();
        let pictures: HashMap<&str, String> = self
            .pictures
            .iter()
            .map(|(name, data)| (name.as_str(), picture_word(name, Some(data))))
            .collect();
        let word = |text: &str| match (ids.get(text), pictures.get(text)) {
            (Some(name), _) => (*name).clone(),
            (None, Some(picture)) => picture.clone(),
            (None, None) => text.to_owned(),
        };
        let mut out = Vec::new();
        for (node, name) in nodes.iter().zip(&names) {
            let mut layer = (*node).clone();
            take_id(&mut layer);
            let canon = json_text(&layer, &word);
            if let Some(layer) = layer.as_object_mut() {
                for key in PLACE {
                    layer.shift_remove(key);
                }
            }
            out.push(Layer {
                name: name.clone(),
                friendly: text_of(node, "friendly").trim().to_owned(),
                canon,
                unplaced: json_text(&layer, &word),
            });
        }
        out
    }
}

impl Layer {
    /// The words on it.
    fn shown(&self) -> String {
        if self.friendly.is_empty() {
            self.name.clone()
        } else {
            self.friendly.clone()
        }
    }
}

fn device_map(left: &Contents, right: &Contents) -> Vec<DiffRow> {
    let (here, there) = (left.layers(), right.layers());
    let on_map = || plain("On the map");
    let mut out = Vec::new();
    for name in both(here.iter().map(|l| &l.name), there.iter().map(|l| &l.name)) {
        let a = here.iter().find(|l| l.name == *name);
        let b = there.iter().find(|l| l.name == *name);
        let (left, right) = match (a, b) {
            (Some(a), Some(b)) if a.friendly != b.friendly => (a.shown(), b.shown()),
            (Some(a), Some(b)) if a.canon != b.canon && a.unplaced == b.unplaced => {
                (on_map(), plain("Moved"))
            }
            _ => (on_map(), on_map()),
        };
        out.extend(row(
            name,
            a.map(|l| (left, l.canon.clone())),
            b.map(|l| (right, l.canon.clone())),
        ));
    }
    // Which layer is in front of which.
    let order = |own: &[Layer], other: &[Layer]| -> Vec<String> {
        let shared = own
            .iter()
            .filter(|l| other.iter().any(|o| o.name == l.name));
        shared.map(|l| l.name.clone()).collect()
    };
    let (a, b) = (order(&here, &there), order(&there, &here));
    if a != b {
        let (a, b) = (set(a.join("\n")), set(b.join("\n")));
        out.extend(row("Order of the layers", a, b));
    }
    let print = |side: &Contents| set(part(&tidy(&side.doc), "ui"));
    out.extend(row("Print settings", print(left), print(right)));
    out
}

fn calibration(left: &Contents, right: &Contents) -> Vec<DiffRow> {
    let of = |side: &Contents| {
        let doc = tidy(&side.doc);
        let held = doc.get("calibration").and_then(Value::as_object);
        held.cloned().unwrap_or_default()
    };
    let (here, there) = (of(left), of(right));
    let mut axes = both(here.keys(), there.keys());
    axes.sort_by_key(|axis| axis.parse::<i64>().unwrap_or(i64::MAX));
    let numbered = has_numbered_axes(&left.doc);
    let side = |held: &Doc, axis: &str| {
        let value = held.get(axis)?;
        let words = calibration_text(value);
        let words = if words.is_empty() { plain(SET) } else { words };
        Some((words, json_text(value, &plain)))
    };
    axes.into_iter()
        .filter_map(|axis| {
            let name = base_name("axis", axis, numbered);
            row(&name, side(&here, axis), side(&there, axis))
        })
        .collect()
}
