// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): lists become numbered connections (16 S290). Each binding's root becomes its
//! start (the start keeps the root's id, its label becomes the Note), each list a point whose
//! connections are numbered in the list's order. The walk follows every place an action was
//! used: an action that keeps a memory, or holds one, gets its own box per place (16 S307,
//! S308); any other stays one box with several connections in (16 S309). A Reference placeholder
//! ran nothing and leaves nothing (16 S310: a shared action is a second connection into its box).
//!
//! The old lists handed one value along: a Response Curve, an Axis Sensitivity or a Merge Axis
//! changed it for the actions after it in its list (05 S152). A connection gives each box its own
//! copy (16 S17), so the actions after such a box are connected from its out point, after its
//! own; every press keeps its result (16 S314).

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::memory_split::{leaks_out_of_condition, MemoryRule};
use super::old_reader::{self, OldBinding, OldLibrary, CHANGED_THE_VALUE, REFERENCE, ROOT};
use super::{detect, ConvertError, Converted, KeptByHand, Unused};
use crate::device_zip::{dumps_indent2, GMAP_JSON, WIRES_ENTRY};
use crate::flow::{self, BoxConnection, FlowGraph, Lane, StartRef, OUT};
use crate::profile_model::actions::et_tostring;
use crate::profile_model::InputSnapshot;
use crate::profile_xml::{self, input_element, parse_element, Binding, Element, Input, Node};
use crate::stores::{ModuleFile, PackMembers, RecoveryCopy, GMAP_VERSION};

/// ONE-TIME (OT-8): why a file with a value changer inside a Condition can't be converted.
const LEAK: &str =
    "A Response Curve, Axis Sensitivity or Merge Axis inside a Condition changes the \
    value the actions after the Condition get, and connections can't keep that.";
const LOOP: &str =
    "An action holds itself, so its binding never ran; this file can't be converted.";

/// Where the next connection of a list leaves from.
#[derive(Clone, Debug)]
struct Source {
    from: String,
    point: String,
}

/// The converted pieces of one old document.
pub(super) struct Parts {
    /// Each old input with its new starts, in the old order.
    pub inputs: Vec<Input>,
    /// The new boxes, in the order they were made.
    pub boxes: Vec<Element>,
    pub kept: Vec<KeptByHand>,
    pub copies: HashMap<String, Vec<String>>,
    pub unused: Unused,
}

/// Every box made for one old action.
struct Made {
    old_id: String,
    kind: String,
    boxes: Vec<String>,
}

struct Walk<'a, 'n> {
    library: &'a OldLibrary<'a>,
    new_id: &'n mut dyn FnMut() -> String,
    memory: MemoryRule,
    boxes: Vec<Element>,
    at: HashMap<String, usize>,
    starts: HashMap<String, Vec<BoxConnection>>,
    shared: HashMap<String, String>,
    made: Vec<Made>,
    made_at: HashMap<String, usize>,
    taken: HashSet<String>,
    path: Vec<String>,
}

impl<'a, 'n> Walk<'a, 'n> {
    fn new(library: &'a OldLibrary<'a>, new_id: &'n mut dyn FnMut() -> String) -> Self {
        Self {
            library,
            new_id,
            memory: MemoryRule::default(),
            boxes: Vec::new(),
            at: HashMap::new(),
            starts: HashMap::new(),
            shared: HashMap::new(),
            made: Vec::new(),
            made_at: HashMap::new(),
            taken: HashSet::new(),
            path: Vec::new(),
        }
    }

    /// `wanted` when no box, start or connection has it yet, else a new id.
    fn fresh(&mut self, wanted: &str) -> String {
        let mut id = wanted.to_owned();
        while id.is_empty() || self.taken.contains(&old_reader::key(&id)) {
            id = (self.new_id)();
        }
        self.taken.insert(old_reader::key(&id));
        id
    }

    fn new_connection_id(&mut self) -> String {
        let wanted = (self.new_id)();
        self.fresh(&wanted)
    }

    fn input(&mut self, node: &Element) -> Result<Input, ConvertError> {
        let text = |tag: &str| node.child(tag).and_then(Element::text);
        let required = |tag: &str| {
            text(tag).ok_or_else(|| ConvertError::Unreadable(format!("An input has no <{tag}>.")))
        };
        let mut input = Input {
            device_id: required("device-id")?,
            input_type: required("input-type")?,
            mode: required("mode")?,
            input_id: required("input-id")?,
            osc_uid: text("osc-uid")
                .map(|u| u.trim().to_owned())
                .filter(|u| !u.is_empty()),
            bindings: Vec::new(),
            action_name: text("action-name").unwrap_or_default(),
        };
        for old in old_reader::bindings_of(node) {
            let binding = self.binding(&old, &input)?;
            input.bindings.push(binding);
        }
        Ok(input)
    }

    /// One old binding as a start: the root's id and label, its list as connections from `out`.
    fn binding(&mut self, old: &OldBinding, input: &Input) -> Result<Binding, ConvertError> {
        let library = self.library;
        let root = library.get(&old.root).ok_or_else(|| {
            ConvertError::Unreadable(format!(
                "A binding of {} {} in mode {} names an action that isn't in the file.",
                input.input_type, input.input_id, input.mode
            ))
        })?;
        let start = self.fresh(root.attribute("id").unwrap_or(&old.root));
        self.starts.insert(start.clone(), Vec::new());
        let source = Source {
            from: start.clone(),
            point: OUT.to_owned(),
        };
        let note = if old_reader::kind_of(root) == ROOT {
            let ids = old_reader::lists_of(root)
                .into_iter()
                .find(|l| l.point == OUT)
                .map(|l| l.ids)
                .unwrap_or_default();
            self.path.push(old_reader::key(&old.root));
            let done = self.list(source, &ids, false);
            self.path.pop();
            done?;
            old_reader::root_note(root)
        } else {
            self.list(source, std::slice::from_ref(&old.root), false)?;
            String::new()
        };
        let needs_virtual_button =
            matches!(input.input_type.as_str(), "axis" | "hat") && old.behavior == "button";
        Ok(Binding {
            connections: self.starts.remove(&start).unwrap_or_default(),
            id: start,
            behavior: old.behavior.clone(),
            virtual_button: old.virtual_button.clone().filter(|_| needs_virtual_button),
            note,
            plugin_command: old_reader::plugin_command(root),
            place: None,
        })
    }

    /// One old list from `source`, in order. `continues`: the caller connects more after this
    /// list's end (a Merge Axis followed by other actions). Answers where the list ends.
    fn list(
        &mut self,
        source: Source,
        ids: &[String],
        continues: bool,
    ) -> Result<Source, ConvertError> {
        let library = self.library;
        // An id that names nothing and a Reference placeholder ran nothing (05 Q3).
        let items: Vec<&Element> = ids
            .iter()
            .filter_map(|id| library.get(id))
            .filter(|a| old_reader::kind_of(a) != REFERENCE)
            .collect();
        let mut current = source;
        for (i, action) in items.iter().enumerate() {
            let later = i + 1 < items.len() || continues;
            let kind = old_reader::kind_of(action);
            let id = action.attribute("id").unwrap_or_default();
            if later && kind == "condition" && leaks_out_of_condition(library, id, 0) {
                return Err(ConvertError::CheckFailed(LEAK.to_owned()));
            }
            if self.path.contains(&old_reader::key(id)) {
                return Err(ConvertError::Unreadable(LOOP.to_owned()));
            }
            let changes = CHANGED_THE_VALUE.contains(&kind);
            let own_box = self.memory.copied(library, id) || (changes && later);
            let (box_id, new) = self.box_for(action, own_box);
            self.connect(&current, &box_id);
            let end = if new {
                self.made_box(action, &box_id, later)?
            } else {
                None
            };
            if changes && later {
                current = end.unwrap_or(Source {
                    from: box_id,
                    point: OUT.to_owned(),
                });
            }
        }
        Ok(current)
    }

    /// The box for one place of `action`: its own (`own`), or the one box every such place shares.
    fn box_for(&mut self, action: &Element, own: bool) -> (String, bool) {
        let id = action.attribute("id").unwrap_or_default().to_owned();
        let key = old_reader::key(&id);
        if !own {
            if let Some(shared) = self.shared.get(&key) {
                return (shared.clone(), false);
            }
        }
        let box_id = self.fresh(&id);
        if !own {
            self.shared.insert(key.clone(), box_id.clone());
        }
        let at = *self.made_at.entry(key).or_insert_with(|| {
            self.made.push(Made {
                old_id: id.clone(),
                kind: old_reader::kind_of(action).to_owned(),
                boxes: Vec::new(),
            });
            self.made.len() - 1
        });
        self.made[at].boxes.push(box_id.clone());
        (box_id, true)
    }

    /// Makes the box `box_id` from `action`: its settings, then its lists as connections. For a
    /// Merge Axis, answers where its list ends (the actions after it follow from there).
    fn made_box(
        &mut self,
        action: &Element,
        box_id: &str,
        later: bool,
    ) -> Result<Option<Source>, ConvertError> {
        let kind = old_reader::kind_of(action).to_owned();
        let mut element = old_reader::settings_of_old(action);
        element
            .attributes
            .insert(0, ("id".to_owned(), box_id.to_owned()));
        if kind == "chain" {
            add_steps(&mut element, old_reader::chain_steps(action));
        }
        self.at.insert(box_id.to_owned(), self.boxes.len());
        self.boxes.push(element);
        let key = old_reader::key(action.attribute("id").unwrap_or_default());
        let mut end = None;
        for list in old_reader::lists_of(action) {
            let merge_out = kind == "merge-axis" && list.point == OUT;
            let source = Source {
                from: box_id.to_owned(),
                point: list.point.clone(),
            };
            self.path.push(key.clone());
            let done = self.list(source, &list.ids, merge_out && later);
            self.path.pop();
            let done = done?;
            if merge_out {
                end = Some(done);
            }
        }
        Ok(end)
    }

    fn connect(&mut self, source: &Source, to: &str) {
        let id = self.new_connection_id();
        if let Some(list) = self.starts.get_mut(&source.from) {
            let order = u32::try_from(list.len())
                .unwrap_or(u32::MAX)
                .saturating_add(1);
            list.push(BoxConnection {
                id,
                from: source.from.clone(),
                point: OUT.to_owned(),
                to: to.to_owned(),
                order,
            });
        } else if let Some(&at) = self.at.get(&source.from) {
            flow::add_connection(&mut self.boxes[at], &id, &source.point, to, None);
        }
    }

    /// Each unreached head as a box nothing reaches in the lane `mode`, with no binding, and what
    /// it holds after it (box review E-4).
    fn keep_unreached(&mut self, heads: &[&Element], mode: &str) -> Result<(), ConvertError> {
        let library = self.library;
        for head in heads {
            let id = head.attribute("id").unwrap_or_default();
            let own = self.memory.copied(library, id);
            let (box_id, new) = self.box_for(head, own);
            if !new {
                continue;
            }
            self.made_box(head, &box_id, false)?;
            if let Some(&at) = self.at.get(&box_id) {
                let lane = Lane {
                    mode: mode.to_owned(),
                    binding: None,
                };
                flow::set_lane(&mut self.boxes[at], Some(lane));
            }
        }
        Ok(())
    }

    fn finish(self, inputs: Vec<Input>, unused: Unused) -> Parts {
        let mut kept = Vec::new();
        let mut copies = HashMap::new();
        for made in self.made {
            if made.boxes.len() > 1 {
                kept.push(KeptByHand {
                    kind: made.kind,
                    places: u32::try_from(made.boxes.len()).unwrap_or(u32::MAX),
                });
                copies.insert(made.old_id, made.boxes);
            }
        }
        Parts {
            inputs,
            boxes: self.boxes,
            kept,
            copies,
            unused,
        }
    }
}

/// The Chain's step count as its setting (16 S23), after its own settings and before the
/// label and activation mode every box has, where the Chain's writer puts it
/// (`actions/gmap_write/chain.rs`: timeout, steps; job 56), so converted files and written ones
/// agree.
fn add_steps(element: &mut Element, steps: usize) {
    let mut property = Element::new("property");
    property.set_attribute("type", "int");
    property
        .children
        .push(Node::Element(Element::with_text("name", "steps")));
    property.children.push(Node::Element(Element::with_text(
        "value",
        &steps.to_string(),
    )));
    let common = |e: &Element| {
        e.tag == "property"
            && matches!(
                e.child("name").and_then(Element::text).as_deref(),
                Some("action-label" | "activation-mode")
            )
    };
    let at = element
        .children
        .iter()
        .position(|n| matches!(n, Node::Element(e) if common(e)))
        .or_else(|| {
            element
                .children
                .iter()
                .rposition(|n| matches!(n, Node::Element(e) if e.tag == "property"))
                .map(|i| i + 1)
        })
        .unwrap_or(element.children.len());
    element.children.insert(at, Node::Element(property));
}

/// Converts the inputs and library of an old document (a profile, or a pack's or a History
/// entry's blocks put together). `lane`: the mode lane the actions no binding reaches are kept
/// in (box review E-4); None leaves them out (a History entry holds what its input reaches).
pub(super) fn convert_root(
    root: &Element,
    new_id: &mut dyn FnMut() -> String,
    lane: Option<&str>,
) -> Result<Parts, ConvertError> {
    let actions: Vec<&Element> = old_reader::library_actions(root).collect();
    let library = OldLibrary::new(actions.iter().copied());
    let mut walk = Walk::new(&library, new_id);
    let mut inputs = Vec::new();
    let mut bound = Vec::new();
    for node in old_reader::inputs_of(root) {
        bound.extend(old_reader::bindings_of(node).into_iter().map(|b| b.root));
        inputs.push(walk.input(node)?);
    }
    let mut unused = Unused {
        inputs: inputs.iter().filter_map(dropped_input).collect(),
        ..Unused::default()
    };
    if let Some(mode) = lane {
        let unreached = old_reader::unreached(&library, &actions, &bound);
        walk.keep_unreached(&unreached.heads, mode)?;
        unused.kept = unreached
            .kept
            .iter()
            .map(|a| old_reader::kind_of(a).to_owned())
            .collect();
        unused.left_out = unreached
            .left_out
            .iter()
            .map(|(a, why)| (old_reader::kind_of(a).to_owned(), (*why).to_owned()))
            .collect();
    }
    Ok(walk.finish(inputs, unused))
}

/// An input the version 17 writer leaves out (no start with a connection, 04 S68) that had a
/// name or an OSC uid: its name, or its control and uid (box review E-5).
fn dropped_input(input: &Input) -> Option<String> {
    if input.bindings.iter().any(|b| !b.connections.is_empty()) {
        return None;
    }
    if !input.action_name.trim().is_empty() {
        return Some(input.action_name.clone());
    }
    let uid = input.osc_uid.as_ref()?;
    Some(format!(
        "{} {} in mode {} (OSC uid {uid})",
        input.input_type, input.input_id, input.mode
    ))
}

/// The old profile root with its inputs and library replaced by the converted ones, version 17.
fn new_root(old: &Element, parts: &Parts) -> Element {
    let mut inputs = Element::new("inputs");
    for input in &parts.inputs {
        inputs.children.push(Node::Element(input_element(input)));
    }
    let mut library = Element::new("library");
    for item in &parts.boxes {
        library.children.push(Node::Element(item.clone()));
    }
    let mut root = Element::new("profile");
    root.attributes = old.attributes.clone();
    root.set_attribute("version", &profile_xml::CURRENT_VERSION.to_string());
    let (mut inputs, mut library) = (Some(inputs), Some(library));
    for child in old.elements() {
        let replaced = match child.tag.as_str() {
            "inputs" => Some(inputs.take()),
            "library" => Some(library.take()),
            _ => None,
        };
        match replaced {
            Some(Some(new)) => root.children.push(Node::Element(new)),
            Some(None) => {}
            None => root.children.push(Node::Element(child.clone())),
        }
    }
    for left in [inputs, library].into_iter().flatten() {
        root.children.push(Node::Element(left));
    }
    root
}

/// ONE-TIME (OT-8): an old profile's text in the new layout, written by the version 17 writer
/// (16 S290). A file already in the new layout is [`ConvertError::NotOldLayout`] (16 S279).
pub fn convert_profile_text(
    old: &str,
    new_id: &mut dyn FnMut() -> String,
) -> Result<Converted, ConvertError> {
    let root = parse_element(old).map_err(|e| ConvertError::Unreadable(e.to_string()))?;
    if !detect::is_old_root(&root) {
        return Err(ConvertError::NotOldLayout);
    }
    let parts = convert_root(&root, new_id, Some(&old_reader::first_mode(&root)))?;
    let text = et_tostring(&new_root(&root, &parts));
    let profile = profile_xml::read(&text)
        .map_err(|e| ConvertError::CheckFailed(format!("The converted file can't be read: {e}")))?;
    Ok(Converted {
        text: profile_xml::write(&profile),
        kept: parts.kept,
        copies: parts.copies,
        unused: parts.unused,
    })
}

/// ONE-TIME (OT-8): an old History entry's input in the new layout, in memory (16 S302): the
/// input with its starts, and every box they reach, each once, in reach order (3.5).
pub fn convert_snapshot(
    old: &InputSnapshot,
    new_id: &mut dyn FnMut() -> String,
) -> Result<InputSnapshot, ConvertError> {
    let unreadable = |e: crate::error::GremlinError| ConvertError::Unreadable(e.to_string());
    let input = parse_element(&old.input).map_err(unreadable)?;
    let mut root = Element::new("profile");
    let mut inputs = Element::new("inputs");
    inputs.children.push(Node::Element(input));
    let mut library = Element::new("library");
    for text in &old.actions {
        library
            .children
            .push(Node::Element(parse_element(text).map_err(unreadable)?));
    }
    root.children.push(Node::Element(inputs));
    root.children.push(Node::Element(library));
    if !profile_xml::is_old_layout(&root) {
        return Err(ConvertError::NotOldLayout);
    }
    let parts = convert_root(&root, new_id, None)?;
    let Some(input) = parts.inputs.first() else {
        return Err(ConvertError::Unreadable(
            "The History entry holds no input.".to_owned(),
        ));
    };
    Ok(InputSnapshot {
        input: et_tostring(&input_element(input)),
        actions: reached_boxes(&parts, std::slice::from_ref(input))
            .into_iter()
            .map(et_tostring)
            .collect(),
    })
}

/// The boxes the starts of `inputs` reach, each once, in reach order.
fn reached_boxes<'p>(parts: &'p Parts, inputs: &[Input]) -> Vec<&'p Element> {
    let mut starts = Vec::new();
    for input in inputs {
        for (n, binding) in input.bindings.iter().enumerate() {
            let start = StartRef {
                device: input.device_id.clone(),
                input_type: input.input_type.clone(),
                input_id: input.input_id.clone(),
                mode: input.mode.clone(),
                start: binding.id.clone(),
                n: u32::try_from(n + 1).unwrap_or(u32::MAX),
            };
            starts.push((start, binding.connections.clone()));
        }
    }
    let from: Vec<String> = starts.iter().map(|(s, _)| s.start.clone()).collect();
    let graph = FlowGraph::from_parts(starts, &parts.boxes);
    let from: Vec<&str> = from.iter().map(String::as_str).collect();
    let by_id: HashMap<&str, &Element> = parts
        .boxes
        .iter()
        .filter_map(|b| Some((b.attribute("id")?, b)))
        .collect();
    graph
        .reach(&from)
        .iter()
        .filter_map(|id| by_id.get(id.as_str()).copied())
        .collect()
}

/// ONE-TIME (OT-8): an old recovery copy with its inner profile converted (16 S306); its path and
/// time stay.
pub fn convert_recovery(
    old: &str,
    new_id: &mut dyn FnMut() -> String,
) -> Result<(String, Vec<KeptByHand>), ConvertError> {
    recovery_with_unused(old, new_id).map(|(text, kept, _)| (text, kept))
}

/// [`convert_recovery`], with what no binding used (the report lists it).
pub(super) fn recovery_with_unused(
    old: &str,
    new_id: &mut dyn FnMut() -> String,
) -> Result<(String, Vec<KeptByHand>, Unused), ConvertError> {
    let mut copy = RecoveryCopy::read(old).map_err(|e| ConvertError::Unreadable(e.to_string()))?;
    let converted = convert_profile_text(&copy.xml, new_id)?;
    copy.xml = converted.text;
    Ok((copy.write(), converted.kept, converted.unused))
}

/// A pack member's JSON text.
fn json_of(bytes: &[u8]) -> Result<Value, ConvertError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| ConvertError::Unreadable(format!("The pack can't be read: {e}")))?;
    serde_json::from_str(text)
        .map_err(|e| ConvertError::Unreadable(format!("The pack can't be read: {e}")))
}

fn json_bytes(value: &Value) -> Vec<u8> {
    let mut text = dumps_indent2(value);
    text.push('\n');
    text.into_bytes()
}

/// A block of `wires.json` as text (a string, or any other value as its text).
pub(super) fn block_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The input blocks of every mode and the action blocks of a pack's wires, as one old document.
pub(super) fn wires_root(wires: &Value) -> Result<Element, ConvertError> {
    let unreadable = |e: crate::error::GremlinError| ConvertError::Unreadable(e.to_string());
    let mut inputs = Element::new("inputs");
    for mode in wires["modes"].as_array().into_iter().flatten() {
        for block in mode["inputs"].as_array().into_iter().flatten() {
            let element = parse_element(&block_text(block)).map_err(unreadable)?;
            inputs.children.push(Node::Element(element));
        }
    }
    let mut library = Element::new("library");
    for block in wires["actions"].as_array().into_iter().flatten() {
        let element = parse_element(&block_text(block)).map_err(unreadable)?;
        library.children.push(Node::Element(element));
    }
    let mut root = Element::new("profile");
    root.children.push(Node::Element(inputs));
    root.children.push(Node::Element(library));
    Ok(root)
}

/// ONE-TIME (OT-8): a pack's `bindings/wires.json` with its blocks converted: each mode keeps its
/// inputs that still have a binding, and the actions are the new boxes; the rest stays.
pub fn convert_wires(
    wires: &Value,
    new_id: &mut dyn FnMut() -> String,
) -> Result<(Value, Vec<KeptByHand>), ConvertError> {
    wires_with_unused(wires, new_id).map(|(wires, kept, _)| (wires, kept))
}

/// [`convert_wires`], with what no binding used. The actions no binding reaches are kept in the
/// lane of the pack's first mode (box review E-4).
pub(super) fn wires_with_unused(
    wires: &Value,
    new_id: &mut dyn FnMut() -> String,
) -> Result<(Value, Vec<KeptByHand>, Unused), ConvertError> {
    let root = wires_root(wires)?;
    let mode = wires["modes"][0]["name"]
        .as_str()
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or("Default");
    let parts = convert_root(&root, new_id, Some(mode))?;
    let mut out = wires.clone();
    let mut converted = parts.inputs.iter();
    if let Some(modes) = out.get_mut("modes").and_then(Value::as_array_mut) {
        for mode in modes {
            let Some(blocks) = mode.get_mut("inputs").and_then(Value::as_array_mut) else {
                continue;
            };
            let mut kept_blocks = Vec::new();
            for _ in 0..blocks.len() {
                let Some(input) = converted.next() else {
                    break;
                };
                let mut input = input.clone();
                input.bindings.retain(|b| !b.connections.is_empty());
                if !input.bindings.is_empty() {
                    kept_blocks.push(Value::String(et_tostring(&input_element(&input))));
                }
            }
            *blocks = kept_blocks;
        }
    }
    let boxes: Vec<Value> = parts
        .boxes
        .iter()
        .map(|b| Value::String(et_tostring(b)))
        .collect();
    if let Some(map) = out.as_object_mut() {
        map.insert("actions".into(), Value::Array(boxes));
    }
    Ok((out, parts.kept, parts.unused))
}

/// ONE-TIME (OT-8): an old Device Pack or Library configuration (`.gmap`) with its bindings in the
/// new layout, written with pack number [`GMAP_VERSION`] (08 S55). Its other parts stay.
pub fn convert_pack(
    old: &[u8],
    new_id: &mut dyn FnMut() -> String,
) -> Result<(Vec<u8>, Vec<KeptByHand>), ConvertError> {
    pack_with_unused(old, new_id).map(|(bytes, kept, _)| (bytes, kept))
}

/// [`convert_pack`], with what no binding used (the report lists it).
pub(super) fn pack_with_unused(
    old: &[u8],
    new_id: &mut dyn FnMut() -> String,
) -> Result<(Vec<u8>, Vec<KeptByHand>, Unused), ConvertError> {
    if !detect::is_old_layout_pack(old) {
        return Err(ConvertError::NotOldLayout);
    }
    let mut pack = PackMembers::read(old).map_err(|e| ConvertError::Unreadable(e.to_string()))?;
    let mut kept = Vec::new();
    let mut unused = Unused::default();
    for (name, bytes) in &mut pack.members {
        if name.as_str() == WIRES_ENTRY {
            let (wires, k, u) = wires_with_unused(&json_of(bytes)?, new_id)?;
            *bytes = json_bytes(&wires);
            kept = k;
            unused = u;
        } else if name.as_str() == GMAP_JSON {
            let mut label = json_of(bytes)?;
            if let Some(map) = label.as_object_mut() {
                map.insert("version".into(), Value::from(GMAP_VERSION));
            }
            *bytes = json_bytes(&label);
        }
    }
    let bytes = pack
        .write()
        .map_err(|e| ConvertError::CheckFailed(format!("The pack can't be written: {e}")))?;
    Ok((bytes, kept, unused))
}

/// ONE-TIME (OT-8): OSC's module file with every Feedback row that named a split action naming all
/// its copies (`actions`, 16 S311, S312); every other setting stays (16 S313). None when no row
/// changes.
pub(super) fn convert_osc(
    old: &str,
    copies: &HashMap<String, Vec<String>>,
) -> Result<Option<String>, ConvertError> {
    let mut file = ModuleFile::read(old).map_err(|e| ConvertError::Unreadable(e.to_string()))?;
    let by_key: HashMap<String, &Vec<String>> = copies
        .iter()
        .map(|(id, all)| (old_reader::key(id), all))
        .collect();
    let mut changed = false;
    if let Some(rows) = file
        .doc
        .get_mut(crate::osc_files::FEEDBACK_KEY)
        .and_then(Value::as_array_mut)
    {
        for row in rows {
            let Some(source) = row.get_mut("source").and_then(Value::as_object_mut) else {
                continue;
            };
            if source.get("kind").and_then(Value::as_str) != Some("action_state") {
                continue;
            }
            let Some(all) = source
                .get("action")
                .and_then(Value::as_str)
                .and_then(|id| by_key.get(&old_reader::key(id)))
            else {
                continue;
            };
            source.remove("action");
            let ids = all.iter().map(|id| Value::String(id.clone())).collect();
            source.insert("actions".into(), Value::Array(ids));
            changed = true;
        }
    }
    Ok(changed.then(|| file.write()))
}

/// ONE-TIME (OT-8): adds the copies of one converted file to `all`, each old id's list merged
/// with what earlier files made, each id once (box review E-13: two files with the same old ids,
/// a duplicated profile, both keep their copies).
pub(super) fn merge_copies(
    all: &mut HashMap<String, Vec<String>>,
    more: HashMap<String, Vec<String>>,
) {
    for (old, ids) in more {
        let list = all.entry(old).or_default();
        for id in ids {
            if !list.contains(&id) {
                list.push(id);
            }
        }
    }
}
