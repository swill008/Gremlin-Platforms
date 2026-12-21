// SPDX-License-Identifier: GPL-3.0-only

//! What a configuration of the Device Library holds, in words (10 S78, S79): its bindings as
//! Device Bindings lists them, where they send to, what they need on this PC, and its Device
//! Map. Also what differs between two configurations ([`compare`]), and whether a stick
//! changed since a configuration was saved ([`stick_digests`], S82).
//!
//! Reads only. A configuration is its device file (`.gmap`) as bytes; what the program knows
//! comes through [`UsageFacts`] and [`PackWorld`].

mod canon;
mod compare;
mod map;
#[cfg(test)]
mod speed_tests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde_json::{json, Value};

use crate::binding_summary::{item_does, recognise, Does, InputName, Shape};
use crate::device_pack::{
    and_list, base_name, mouse_word, named, path_name, read_zip, too_new, PackWorld,
};
use crate::device_zip::{
    collect_wires, contents, guid_hex, mode_name, normal_doc_with, picture_name, picture_ref,
    read_back, replace_strings, GmapEnv, DEVICE_PHOTO,
};
use crate::event::{InputType, UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use crate::file_refs::{is_unlinked, kept, shown};
use crate::logical_store;
use crate::modules::{guid_key, UUID_OSC};
use crate::pack_refs::{refs_of, PackRef};
use crate::profile_model::actions::child_ids;
use crate::profile_model::{normalize_uuid, ProfileModel};
use crate::profile_xml::{action_ids, parse_element, read_input, Element, Input, Node, Profile};
use crate::pyfloat::python_int;
use crate::references::{
    basename, control_friendly, control_word, friendly_name, friendly_names, has_numbered_axes,
    input_to_ui_string, Target,
};
use crate::usages::actions::{prop, prop_int, tag_of};
use crate::usages::{children_of, id_key, item_usages_alone, AskOnce, UsageFacts};

use canon::{digest, json_text, module_text, picture_word, Actions, Doc};
pub use compare::{compare, Counts, Diff, DiffRow, Section};
pub use map::{MapDoc, MapLabel};

const DEFAULT: &str = "Default";

// ---- what it needs ------------------------------------------------------------------

/// Something the bindings use that isn't in the configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    Vjoy(i64),
    Xbox(i64),
    /// A program's path, as the action holds it.
    Program(String),
    /// A profile's path.
    Profile(String),
    /// The path of a sound that isn't in the file.
    Sound(String),
    /// A Send OSC target. `brought`: the file has it, so Make Active adds it.
    OscTarget {
        id: String,
        name: String,
        brought: bool,
    },
    /// A Logical Device input: its permanent id, kind and number.
    Logical {
        uid: String,
        kind: String,
        number: i64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedState {
    Ready,
    Missing,
    /// A program or profile that came in a device file and isn't linked to a file here.
    Unlinked,
}

impl NeedState {
    fn name(self) -> &'static str {
        match self {
            NeedState::Ready => "ready",
            NeedState::Missing => "missing",
            NeedState::Unlinked => "unlinked",
        }
    }
}

/// Whether this PC has it.
pub fn need_state(need: &Need, facts: &dyn UsageFacts, world: &dyn PackWorld) -> NeedState {
    let here = match need {
        Need::Program(path) | Need::Profile(path) if is_unlinked(path) => {
            return NeedState::Unlinked;
        }
        Need::Vjoy(n) => world.vjoy_driver_problem().0.is_empty() && world.vjoy_exists(*n),
        Need::Xbox(n) => {
            world.xbox_driver_problem().0.is_empty() && i64::from(facts.xbox_pad_count()) >= *n
        }
        // Windows finds a program by its bare name.
        Need::Program(path) => !path.contains(['\\', '/']) || facts.file_accessible(path),
        Need::Profile(path) | Need::Sound(path) => facts.file_accessible(path),
        Need::OscTarget { id, brought, .. } => *brought || facts.osc_target_ids().contains(id),
        Need::Logical { uid, kind, number } => {
            (!uid.is_empty() && world.logical_by_uid(uid))
                || InputType::from_name(kind).is_ok_and(|k| world.logical_exists(k, *number))
        }
    };
    if here {
        NeedState::Ready
    } else {
        NeedState::Missing
    }
}

/// Everything the actions name that isn't in the file, each once.
fn needs_of(wires: &Doc, sounds: &HashMap<String, String>) -> Vec<Need> {
    let rows = |key: &str| {
        let rows = wires.get(key).and_then(Value::as_array);
        rows.into_iter().flatten()
    };
    let in_file =
        |path: &str| kept(path).is_some_and(|s| sounds.contains_key(&s.file.to_lowercase()));
    let mut out: Vec<Need> = Vec::new();
    for found in rows("actions").filter_map(Value::as_str).flat_map(refs_of) {
        let need = match found {
            PackRef::Vjoy(n) => Need::Vjoy(n),
            PackRef::Xbox(n) => Need::Xbox(n),
            PackRef::Program { path, .. } => Need::Program(path),
            PackRef::Profile(path) => Need::Profile(path),
            PackRef::Sound(path) if !in_file(&path) => Need::Sound(path),
            PackRef::OscTarget { id, name } => {
                let brought = rows("oscTargets").any(|t| t["id"].as_str() == Some(id.as_str()));
                Need::OscTarget { id, name, brought }
            }
            PackRef::Logical { uid, kind, number } => Need::Logical { uid, kind, number },
            PackRef::Sound(_)
            | PackRef::Stick(_)
            | PackRef::Osc { .. }
            | PackRef::Mode(_)
            | PackRef::Keys => continue,
        };
        if !out.contains(&need) {
            out.push(need);
        }
    }
    out.sort_by_key(|need| match need {
        Need::Vjoy(n) | Need::Xbox(n) | Need::Logical { number: n, .. } => *n,
        _ => 0,
    });
    out
}

// ---- a configuration ----------------------------------------------------------------

/// One bound input in one mode.
#[derive(Debug, Clone)]
struct Row {
    mode: String,
    /// "button", "axis", "hat", "key" or "mouse".
    kind: String,
    /// The same control in every file: "button:3", "osc:<uid>".
    key: String,
    /// Buttons, axes, hats, then the rest; each by number.
    order: (u8, i64),
    input: String,
    friendly: String,
    does: Vec<Does>,
    /// It has an action (one without leaves the parent mode's binding in place).
    acts: bool,
    /// What it does, for comparing; an axis's sensitivity is apart.
    canon: String,
    /// The sensitivity in words ("" when the axis has none) and for comparing.
    curve: String,
    curve_canon: String,
    /// The outputs it sends to: (their order, the name).
    sends: BTreeSet<(u8, i64, String)>,
}

/// A part of the configuration, with how much of it there is.
#[derive(Debug, Clone)]
struct Held {
    label: &'static str,
    detail: String,
}

/// A configuration, read from its device file.
#[derive(Debug, Clone)]
pub struct Contents {
    doc: Doc,
    damaged: bool,
    pictures: Vec<(String, Vec<u8>)>,
    /// Each mode and its parent ("" at the top), Default first.
    modes: Vec<(String, String)>,
    /// By mode, then by control.
    rows: Vec<Row>,
    holds: Vec<Held>,
    needs: Vec<Need>,
    /// The controls ticked in Module Setup: kind, number, name.
    ticked: Vec<(&'static str, i64, String)>,
    /// The user's names: the key in the file, the control, the name.
    names: Vec<(String, String, String)>,
}

impl Contents {
    /// Reads a device file. An `Err` says why it can't be read.
    pub fn read(bytes: &[u8], facts: &dyn UsageFacts) -> Result<Contents, String> {
        let facts = &AskOnce::new(facts);
        let loaded = read_zip(bytes)?;
        let newer = too_new(&loaded.doc);
        if !newer.is_empty() {
            return Err(newer);
        }
        let parts = contents(&read_back(bytes)?).holds;
        let mut doc = loaded.doc;
        let own = doc
            .get("pack")
            .and_then(|pack| pack.get("exportedGuid"))
            .and_then(Value::as_str)
            .and_then(guid_hex)
            .unwrap_or_default();
        doc.shift_remove("pack");
        let damaged = doc.shift_remove("damaged").is_some();
        let sounds: HashMap<String, String> = loaded
            .sounds
            .iter()
            .map(|(name, data)| (name.to_lowercase(), digest(data)))
            .collect();
        let needs = needs_of(&loaded.wires, &sounds);
        let sound_count = sounds.len();
        let osc = osc_labels(&doc, &loaded.wires);
        let bound = bound_inputs(&loaded.wires);
        let mut rows: Vec<Row> = {
            let reader = Reader {
                facts,
                profile: &bound.profile,
                actions: Actions::new(&bound.profile.library, &own, &loaded.wires, sounds),
                doc: &doc,
                osc: &osc,
            };
            bound.profile.inputs.iter().map(|i| reader.row(i)).collect()
        };
        let modes = bound.modes;
        let place = |mode: &str| modes.iter().position(|(name, _)| name == mode);
        rows.sort_by_cached_key(|r| (place(&r.mode), r.order, r.key.clone()));
        let mut out = Contents {
            damaged,
            pictures: loaded
                .files
                .iter()
                .map(|(name, data)| (name.clone(), data.clone()))
                .collect(),
            modes,
            rows,
            holds: Vec::new(),
            needs,
            ticked: ticked_controls(&doc, facts),
            names: given_names(&doc, &osc, facts),
            doc,
        };
        out.holds = out.held(&parts, sound_count);
        Ok(out)
    }

    /// The modes with bindings, Default first.
    pub fn mode_names(&self) -> Vec<String> {
        let bound = |name: &str| self.rows.iter().any(|r| r.mode == name);
        let modes = self.modes.iter().map(|(name, _)| name);
        modes.filter(|name| bound(name)).cloned().collect()
    }

    /// `{"holds": [{label, detail}], "sends": [{name, inputs}], "needs": [{text, state}],
    /// "bindings": [{mode, inputs, rows: [{input, friendly, action, output,
    /// more: [{action, output}]}]}], "hasMap"}`. `state` answers for each thing it needs
    /// (see [`need_state`]).
    pub fn json(&self, state: &dyn Fn(&Need) -> NeedState) -> Value {
        let holds: Vec<Value> = self
            .holds
            .iter()
            .map(|h| json!({"label": h.label, "detail": h.detail}))
            .collect();
        let mut sends: BTreeMap<&(u8, i64, String), usize> = BTreeMap::new();
        for output in self.rows.iter().flat_map(|r| &r.sends) {
            *sends.entry(output).or_default() += 1;
        }
        let sends: Vec<Value> = sends
            .into_iter()
            .map(|((_, _, name), inputs)| json!({"name": name, "inputs": inputs}))
            .collect();
        let bindings: Vec<Value> = self
            .mode_names()
            .into_iter()
            .map(|mode| {
                let rows = self.rows.iter().filter(|r| r.mode == mode);
                let rows: Vec<Value> = rows.map(Row::json).collect();
                json!({"mode": mode, "inputs": rows.len(), "rows": rows})
            })
            .collect();
        json!({
            "holds": holds,
            "sends": sends,
            "needs": self.need_rows(state),
            "bindings": bindings,
            "hasMap": self.has_map(),
        })
    }

    /// The vJoys, the pads and the Logical Device inputs are one row per state, the rest one
    /// row each.
    fn need_rows(&self, state: &dyn Fn(&Need) -> NeedState) -> Vec<Value> {
        const LOGICAL: u8 = 2;
        let file = |path: &str| basename(&shown(path));
        let mut rows: Vec<(u8, NeedState, Vec<String>)> = Vec::new();
        for need in &self.needs {
            let state = state(need);
            let (group, text) = match need {
                Need::Vjoy(n) => (0, format!("vJoy {n}")),
                Need::Xbox(n) => (1, format!("Xbox {n}")),
                Need::Logical { kind, number, .. } => {
                    let text = if *number > 0 {
                        control_word(UUID_LOGICAL_DEVICE, kind, &number.to_string())
                    } else {
                        "an input".to_owned()
                    };
                    (LOGICAL, text)
                }
                Need::Program(path) => (3, format!("Program: {}", file(path))),
                Need::Profile(path) => (4, format!("Profile: {}", file(path))),
                Need::Sound(path) => (5, format!("Sound: {}", file(path))),
                Need::OscTarget { id, name, .. } => {
                    let name = if name.is_empty() { id } else { name };
                    (6, format!("OSC target: {name}"))
                }
            };
            let same = rows
                .iter_mut()
                .find(|(g, s, _)| group <= LOGICAL && *g == group && *s == state);
            match same {
                Some((_, _, texts)) if texts.contains(&text) => {}
                Some((_, _, texts)) => texts.push(text),
                None => rows.push((group, state, vec![text])),
            }
        }
        rows.sort_by_key(|(group, _, _)| *group);
        rows.into_iter()
            .map(|(group, state, texts)| {
                let mut text = and_list(&texts);
                if group == LOGICAL {
                    text = format!("Logical Device: {text}");
                }
                json!({"text": text, "state": state.name()})
            })
            .collect()
    }

    /// `parts`: the parts it holds (`device_zip::contents`).
    fn held(&self, parts: &[String], sounds: usize) -> Vec<Held> {
        let has = |part: &str| parts.iter().any(|p| p == part);
        let mut out = Vec::new();
        let mut add = |label: &'static str, detail: String| out.push(Held { label, detail });
        if has("setup") {
            let detail = match (self.names.len(), self.ticked.len()) {
                (0, 0) => String::new(),
                (0, controls) => count(controls, "control"),
                (names, _) => count(names, "name"),
            };
            add("Setup (claims, friendly names)", detail);
        }
        if self.damaged {
            add("Setup (damaged file, kept as is)", String::new());
        }
        if has("device_map") {
            let controls = map::control_count(&self.doc);
            add(
                "Device Map and background image",
                count(controls, "control"),
            );
        }
        if has("appearance") {
            add("Appearance", String::new());
        }
        if has("calibration") {
            let axes = self.doc.get("calibration").and_then(Value::as_object);
            let axes = axes.map_or(0, serde_json::Map::len);
            let noun = if axes == 1 { "axis" } else { "axes" };
            add("Calibration", format!("{axes} {noun}"));
        }
        if has("bindings") {
            let modes = count(self.mode_names().len(), "mode");
            let actions = count(self.rows.len(), "action");
            add("Bindings", format!("{modes} \u{b7} {actions}"));
        }
        if sounds > 0 {
            add("Sounds", sounds.to_string());
        }
        out
    }
}

/// "1 name", "14 names".
fn count(number: usize, noun: &str) -> String {
    let s = if number == 1 { "" } else { "s" };
    format!("{number} {noun}{s}")
}

impl Row {
    fn json(&self) -> Value {
        let mut actions = self.does.iter().map(|does| {
            let action = if does.shape.is_empty() {
                does.action.clone()
            } else {
                format!("{} \u{b7} {}", does.action, does.shape)
            };
            let output = match (does.unlinked, does.output.as_str()) {
                (false, output) => output.to_owned(),
                (true, "") => "not linked".to_owned(),
                (true, output) => format!("{output} \u{b7} not linked"),
            };
            (action, output)
        });
        let first = actions.next();
        let (action, output) = first.unwrap_or_else(|| ("No actions".to_owned(), String::new()));
        let more: Vec<Value> = actions
            .map(|(action, output)| json!({"action": action, "output": output}))
            .collect();
        json!({
            "input": self.input,
            "friendly": self.friendly,
            "action": action,
            "output": output,
            "more": more,
        })
    }

    /// The whole row in one line: a plain map by where it sends to, any other action by its
    /// name too.
    fn text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for does in &self.does {
            let plain = matches!(does.action.as_str(), "Map to vJoy" | "Map to Xbox");
            let text = match does.output.as_str() {
                "" => does.action.clone(),
                output if plain => output.to_owned(),
                output => format!("{} \u{b7} {output}", does.action),
            };
            if !parts.contains(&text) {
                parts.push(text);
            }
        }
        parts.join(", ")
    }
}

// ---- reading the bindings -----------------------------------------------------------

/// The bindings of a device file as a profile, so they read as Device Bindings reads them.
struct Bound {
    profile: Profile,
    /// Each mode and its parent, Default first.
    modes: Vec<(String, String)>,
}

fn bound_inputs(wires: &Doc) -> Bound {
    let list = |key: &str| {
        let list = wires.get(key).and_then(Value::as_array);
        list.into_iter().flatten()
    };
    let mut library: Vec<Element> = list("actions")
        .filter_map(|block| parse_element(block.as_str()?).ok())
        .collect();
    library.iter_mut().for_each(plain_ids);
    let library = without_loops(library);
    let known = action_ids(&library);
    let mut modes: Vec<String> = Vec::new();
    let mut inputs: Vec<Input> = Vec::new();
    for mode in list("modes") {
        let name = mode_name(mode);
        if !modes.contains(&name) {
            modes.push(name.clone());
        }
        let blocks = mode.get("inputs").and_then(Value::as_array);
        for block in blocks.into_iter().flatten().filter_map(Value::as_str) {
            let Ok(mut node) = parse_element(block) else {
                continue;
            };
            // A binding whose action isn't in the file does nothing.
            node.children.retain(|child| match child {
                Node::Element(e) if e.tag == "action-configuration" => {
                    let root = e.child("root-action").and_then(Element::text);
                    root.is_some_and(|id| known.contains(&normalize_uuid(&id)))
                }
                _ => true,
            });
            let Ok(mut input) = read_input(&node, &known) else {
                continue;
            };
            input.mode.clone_from(&name);
            input.device_id = normalize_uuid(&input.device_id);
            input.input_type = input.input_type.trim().to_lowercase();
            if let Some(number) = python_int(&input.input_id) {
                input.input_id = number.to_string();
            }
            input.osc_uid = input.osc_uid.map(|uid| uid.to_lowercase());
            inputs.push(input);
        }
    }
    let tree = wires.get("tree").and_then(Value::as_object);
    for name in tree.into_iter().flat_map(serde_json::Map::keys) {
        if !name.is_empty() && !modes.contains(name) {
            modes.push(name.clone());
        }
    }
    modes.sort_by_key(|name| name.as_str() != DEFAULT);
    let modes = modes.into_iter().map(|name| {
        let parent = tree.and_then(|t| t.get(&name)).and_then(Value::as_str);
        let parent = parent.unwrap_or_default().to_owned();
        (name, parent)
    });
    Bound {
        modes: modes.collect(),
        profile: Profile {
            inputs,
            library,
            ..Profile::default()
        },
    }
}

/// Every action id in one spelling: a profile finds its actions by their text.
fn plain_ids(node: &mut Element) {
    if node.tag == "action-id" {
        let id = normalize_uuid(&node.text().unwrap_or_default());
        node.set_text(&id);
        return;
    }
    if node.tag == "action" {
        if let Some(id) = node.attribute("id").map(normalize_uuid) {
            node.set_attribute("id", &id);
        }
    }
    for child in &mut node.children {
        if let Node::Element(child) = child {
            plain_ids(child);
        }
    }
}

/// The actions without those that hold themselves, as a profile loads them.
fn without_loops(mut library: Vec<Element>) -> Vec<Element> {
    let id = |a: &Element| a.attribute("id").unwrap_or_default().to_owned();
    let known: HashSet<String> = library.iter().map(id).collect();
    let mut done: HashSet<String> = HashSet::new();
    loop {
        let before = done.len();
        for action in &library {
            let mut below = child_ids(action).into_iter();
            if below.all(|c| !known.contains(&c) || done.contains(&c)) {
                done.insert(id(action));
            }
        }
        if done.len() == before {
            break;
        }
    }
    library.retain(|action| done.contains(&id(action)));
    library
}

/// What names an input in every file: its kind with its number, or OSC's permanent id.
fn input_key(input: &Input) -> String {
    match &input.osc_uid {
        Some(uid) => format!("osc:{uid}"),
        None => format!("{}:{}", input.input_type, input.input_id),
    }
}

struct Reader<'a> {
    facts: &'a dyn UsageFacts,
    profile: &'a Profile,
    actions: Actions<'a>,
    doc: &'a Doc,
    /// An OSC input's address by its permanent id.
    osc: &'a HashMap<String, String>,
}

impl Reader<'_> {
    fn row(&self, input: &Input) -> Row {
        let no_names: InputName<'_> = &|_, _, _| None;
        let is_axis = input.input_type == "axis";
        let mut canon: Vec<String> = Vec::new();
        let mut curves: Vec<String> = Vec::new();
        let mut curve_canon: Vec<String> = Vec::new();
        let mut acts = false;
        for binding in &input.bindings {
            let root = self.profile.action(&normalize_uuid(&binding.root_action));
            let below = root.map_or_else(Vec::new, |r| children_of(self.profile, r));
            acts |= !below.is_empty();
            let shape = root
                .filter(|_| is_axis)
                .and_then(|r| recognise(self.facts, self.profile, r, no_names));
            let Some(shape) = shape else {
                canon.push(self.actions.binding(binding, None));
                continue;
            };
            // `recognise` finds the curve in the binding's first action.
            let first = below.first().and_then(|a| a.attribute("id"));
            canon.push(self.actions.binding(binding, first));
            let words = shape_words(&shape);
            // A linear curve leaves the axis as it is.
            if words != LINEAR {
                curves.push(words);
                let curve = first.unwrap_or_default();
                curve_canon.push(self.actions.action(curve, &mut Vec::new()));
            }
        }
        let number = python_int(&input.input_id).unwrap_or(i64::MAX);
        let rank = kind_rank(&input.input_type);
        Row {
            mode: input.mode.clone(),
            kind: input.input_type.clone(),
            key: input_key(input),
            order: (rank, number),
            input: self.input_words(input),
            friendly: self.friendly(input, number),
            does: item_does(self.facts, self.profile, input, no_names),
            acts,
            canon: canon.join(" "),
            curve: curves.join(", "),
            curve_canon: curve_canon.join(" "),
            sends: self.sends(input),
        }
    }

    fn input_words(&self, input: &Input) -> String {
        let address = input.osc_uid.as_ref().and_then(|uid| self.osc.get(uid));
        if let Some(address) = address.filter(|a| !a.is_empty()) {
            return address.clone();
        }
        match input.input_type.as_str() {
            "key" => key_words(self.facts, &input.input_id),
            "mouse" => mouse_word(input.input_id.parse().unwrap_or_default()),
            _ => control_word(&input.device_id, &input.input_type, &input.input_id),
        }
    }

    fn friendly(&self, input: &Input, number: i64) -> String {
        if guid_key(&input.device_id) == guid_key(UUID_LOGICAL_DEVICE) {
            return logical_name(self.doc, &input.input_type, number);
        }
        // "button:3", "key:30" and "osc:<uid>" are the file's keys too.
        friendly_name(&friendly_names(self.doc), &input_key(input))
    }

    fn sends(&self, input: &Input) -> BTreeSet<(u8, i64, String)> {
        let built_in = |guid: &str| {
            let found = [
                (UUID_KEYBOARD, "Keyboard"),
                (UUID_LOGICAL_DEVICE, "Logical Device"),
                (UUID_OSC, "OSC"),
            ]
            .into_iter()
            .find(|(id, _)| guid_key(id) == guid_key(guid));
            found.map(|(_, name)| name)
        };
        item_usages_alone(self.profile, self.facts, input)
            .into_iter()
            .filter(|found| found.usage.role == "sends-output")
            .filter_map(|found| {
                let name = match found.target {
                    Target::Vjoy(n, _, _) => return Some((0, n, format!("vJoy {n}"))),
                    Target::Xbox(n, _) => return Some((1, n, format!("Xbox {n}"))),
                    Target::Input(guid, _, _) => built_in(&guid)?,
                    Target::Mouse(_) => "Mouse",
                    Target::OscOut(..) => "OSC",
                    Target::Mode(_) | Target::Action(_) | Target::Profile(_) => return None,
                };
                Some((2, 0, name.to_owned()))
            })
            .collect()
    }
}

/// Buttons, axes, hats, then the rest.
fn kind_rank(kind: &str) -> u8 {
    match kind {
        "button" => 0,
        "axis" => 1,
        "hat" => 2,
        _ => 3,
    }
}

const LINEAR: &str = "Linear";

/// A curve by the name the Sensitivity window gives it.
fn curve_words(curve: &Element) -> String {
    if tag_of(curve) == "response-curve" {
        return "Advanced".to_owned();
    }
    let curvature = prop_int(curve, "curvature").unwrap_or(0);
    let range = prop_int(curve, "output-range").unwrap_or(100);
    let words = match (curvature, range) {
        (0, 100) => LINEAR.to_owned(),
        (40, 100) => "Gentle".to_owned(),
        (80, 100) => "Very gentle".to_owned(),
        (0, 50) => "Half speed".to_owned(),
        _ => format!("Curvature {curvature}, Output range {range} %"),
    };
    if curvature == 0 || prop(curve, "shape").as_deref() != Some("one-end") {
        return words;
    }
    let end = prop(curve, "gentle-end").as_deref() == Some("end");
    format!("{words}, Gentle at {}", if end { "End" } else { "Start" })
}

fn shape_words(shape: &Shape<'_>) -> String {
    let normal = curve_words(shape.normal);
    match (shape.precision, &shape.condition_input) {
        (Some(precision), Some(tested)) => {
            let precision = curve_words(precision);
            format!("{normal} \u{b7} Precision: {precision} ({})", tested.name)
        }
        _ => normal,
    }
}

/// A keyboard key by name.
fn key_words(facts: &dyn UsageFacts, id: &str) -> String {
    input_to_ui_string(facts, InputType::Keyboard, &id_key("key", id))
        .unwrap_or_else(|| format!("Key {id}"))
}

/// OSC's inputs by their permanent id: the address each is known by.
fn osc_labels(doc: &Doc, wires: &Doc) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for rows in [wires.get("osc"), doc.get("inputs")] {
        for row in rows.and_then(Value::as_array).into_iter().flatten() {
            let text = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or_default();
            if !text("uid").is_empty() {
                out.insert(text("uid").to_lowercase(), text("label").trim().to_owned());
            }
        }
    }
    out
}

/// The name the user gave a Logical Device input.
fn logical_name(doc: &Doc, kind: &str, number: i64) -> String {
    let controls = doc
        .get(logical_store::KEY)
        .and_then(|layout| layout.get("controls"))
        .and_then(Value::as_array);
    let text = |row: &Value, key: &str| {
        let text = row.get(key).and_then(Value::as_str);
        text.unwrap_or_default().trim().to_owned()
    };
    controls
        .into_iter()
        .flatten()
        .find(|row| {
            text(row, "type").eq_ignore_ascii_case(kind)
                && row.get("id").and_then(Value::as_i64) == Some(number)
        })
        .map(|row| text(row, "label"))
        .unwrap_or_default()
}

/// The controls ticked in Module Setup, each once.
fn ticked_controls(doc: &Doc, facts: &dyn UsageFacts) -> Vec<(&'static str, i64, String)> {
    let numbered = has_numbered_axes(doc);
    let mut out = Vec::new();
    for (kind, bucket) in [
        ("button", "buttons"),
        ("axis", "axes"),
        ("hat", "hats"),
        ("key", "keys"),
    ] {
        let ids = doc.get("claim").and_then(|claim| claim.get(bucket));
        let ids = ids.and_then(Value::as_array).into_iter().flatten();
        let ids: BTreeSet<i64> = ids.filter_map(Value::as_i64).filter(|n| *n > 0).collect();
        for id in ids {
            let name = if kind == "key" {
                key_words(facts, &id.to_string())
            } else {
                base_name(kind, &id.to_string(), numbered)
            };
            out.push((kind, id, name));
        }
    }
    out
}

/// The names the user gave the controls, by control.
fn given_names(
    doc: &Doc,
    osc: &HashMap<String, String>,
    facts: &dyn UsageFacts,
) -> Vec<(String, String, String)> {
    let numbered = has_numbered_axes(doc);
    let names = friendly_names(doc);
    let mut out: Vec<(String, String, String)> = Vec::new();
    for key in names.keys() {
        let name = friendly_name(&names, key);
        if name.is_empty() {
            continue;
        }
        let control = match key.split_once(':') {
            Some(("osc", id)) => {
                let address = osc.get(&id.to_lowercase()).filter(|a| !a.is_empty());
                address
                    .cloned()
                    .unwrap_or_else(|| "an OSC input".to_owned())
            }
            Some(("key", id)) => key_words(facts, id),
            Some((kind, id)) => base_name(kind, id, numbered),
            None => key.clone(),
        };
        out.push((key.clone(), control, name));
    }
    out.sort_by_cached_key(|(key, _, _)| {
        let (kind, id) = key.split_once(':').unwrap_or((key, ""));
        (kind_rank(kind), python_int(id).unwrap_or(0), key.clone())
    });
    out
}

// ---- edited since saved -------------------------------------------------------------

/// A stick's settings and its bindings in `profile` as two digests: (module file, bindings),
/// "" for what it doesn't have. The same state gives the same digests whatever its ids, key
/// order and number spelling; how the map was last viewed and the device's name are not in
/// them. A picture counts by its bytes, as Compare's does, so one replaced under the same name
/// is an edit; the device photo the map makes counts by its name (S82).
pub fn stick_digests(
    env: &dyn GmapEnv,
    own_name: &str,
    guid: &str,
    profile: Option<&ProfileModel>,
) -> (String, String) {
    let module = match env.module_source(own_name, guid) {
        None => String::new(),
        Some(module) if !module.damaged.is_empty() => digest(&module.bytes),
        Some(module) => {
            let (doc, refs) = normal_doc_with(&module.doc, &|d| env.makes_device_photo(d));
            let made = picture_ref(DEVICE_PHOTO);
            let pictures: HashMap<String, String> = refs
                .into_iter()
                .filter(|reference| *reference != made)
                .map(|reference| {
                    let inside = (!picture_name(&reference).is_empty())
                        .then(|| env.picture(own_name, guid, &reference))
                        .flatten();
                    let bytes = inside.or_else(|| env.source_picture(own_name, guid, &reference));
                    let word = picture_word(&reference, bytes.as_deref());
                    (reference, word)
                })
                .collect();
            let doc = replace_strings(&doc, &pictures);
            let doc = doc.as_object().cloned().unwrap_or_default();
            digest(module_text(&doc).as_bytes())
        }
    };
    let bindings = profile.map_or_else(String::new, |profile| {
        let wires = collect_wires(profile, guid, None, env);
        let wires = wires.as_object().cloned().unwrap_or_default();
        bindings_digest(&wires, &guid_hex(guid).unwrap_or_default())
    });
    (module, bindings)
}

fn bindings_digest(wires: &Doc, own: &str) -> String {
    let bound = bound_inputs(wires);
    let actions = Actions::new(&bound.profile.library, own, wires, HashMap::new());
    let inputs = bound.profile.inputs.iter();
    let mut lines: Vec<String> = inputs
        .map(|input| {
            let does = input.bindings.iter().map(|b| actions.binding(b, None));
            let does: Vec<String> = does.collect();
            json!([input.mode, input_key(input), does]).to_string()
        })
        .collect();
    lines.sort();
    digest(lines.join("\n").as_bytes())
}
