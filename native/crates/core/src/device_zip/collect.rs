// SPDX-License-Identifier: GPL-3.0-only

//! Collecting the wires of a profile (`_collect_wires`).

use super::*;
use crate::action_registry::shown_name;
use crate::device_pack::{base_name, mouse_word};
use crate::flow::xml::{connections_of, remove_connection};

/// [`WireEnv`] as the actions' write hooks see it (`WriteEnv`), with the key tables
/// the old program keeps in `keyboard`'s globals (one set for the whole build).
struct HookEnv<'a> {
    env: &'a dyn WireEnv,
    keys: std::cell::RefCell<crate::keys::KeyTables>,
}

impl crate::profile_model::WriteEnv for HookEnv<'_> {
    fn logical_identifier_of_uid(&self, uid: &str) -> Option<(String, i64)> {
        self.env.logical_identifier_of_uid(uid)
    }
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String> {
        self.env.logical_uid_of(kind, number)
    }
    fn osc_resolve(&self, uid: Option<&str>, kind: &str, number: i64) -> OscResolved {
        self.env.osc_resolve(uid, kind, number)
    }
    fn osc_target_name(&self, id: &str) -> Option<String> {
        self.env.osc_target_name(id)
    }
    fn key_from_code(&self, scan_code: u32, is_extended: bool) -> Option<crate::keys::Key> {
        let layout = self.env.key_layout()?;
        self.keys
            .borrow_mut()
            .key_from_code(layout, scan_code, is_extended)
            .ok()
    }
    fn key_from_name(&self, name: &str) -> Option<crate::keys::Key> {
        let layout = self.env.key_layout()?;
        self.keys.borrow_mut().key_from_name(layout, name).ok()
    }
}

/// A mode's collected wires while they are built: its inputs as they are, and as the file writes
/// them once every input is walked (only their connections into written boxes).
struct Bucket {
    name: String,
    lines: Vec<String>,
    held: Vec<Input>,
    inputs: Vec<Element>,
    /// The device's free control boxes in the mode (16 S63, S97; D-16-FREE-CONTROL).
    free: Vec<Value>,
}

/// The bucket of `mode`, made after the others when there is none yet.
fn bucket_of<'a>(buckets: &'a mut Vec<Bucket>, mode: &str) -> &'a mut Bucket {
    let at = match buckets.iter().position(|b| b.name == mode) {
        Some(at) => at,
        None => {
            buckets.push(Bucket {
                name: mode.to_owned(),
                lines: Vec::new(),
                held: Vec::new(),
                inputs: Vec::new(),
                free: Vec::new(),
            });
            buckets.len() - 1
        }
    };
    &mut buckets[at]
}

/// A key's name as this PC's layout gives it ("Key 30" when it can't be told).
fn key_name(id: &str, env: &dyn WireEnv) -> String {
    let number: u32 = id.trim().parse().unwrap_or(0);
    let (scan, extended) = (number & 0xFFFF, number >> 16 != 0);
    env.key_layout()
        .and_then(|layout| {
            crate::keys::KeyTables::new()
                .key_from_code(layout, scan, extended)
                .ok()
        })
        .map_or_else(|| format!("Key {scan}"), |key| key.name().to_owned())
}

/// The control as the pack file stores it; the import window names it (`describe::wire_lines`).
/// A key and a mouse input are named, never "Control N" (G11); an axis by its number. The
/// words come from the pack's own ([`base_name`], [`mouse_word`]).
pub(super) fn input_word(input: &Input, env: &dyn WireEnv) -> String {
    let id = &input.input_id;
    match input.input_type.as_str() {
        "key" => key_name(id, env),
        "mouse" => id
            .trim()
            .parse()
            .map_or_else(|_| format!("Mouse {}", id.trim()), mouse_word),
        kind => base_name(kind, id, true),
    }
}

/// The box `id` and the boxes its connections lead to, depth first in the order of its
/// connections, each once: `seen` is shared by the walks that must see a box once, so a looped
/// flow ends (06 S200). A box `stop` says yes to is listed, but the walk doesn't go past it (16
/// S124: what lies behind an unfinished box). Ids are matched in any spelling of the uuid; an id
/// that is no box of `library` leads nowhere.
pub(super) fn walk<'a>(
    library: &'a HashMap<String, Element>,
    id: &str,
    stop: &dyn Fn(&str) -> bool,
    seen: &mut HashSet<String>,
    out: &mut Vec<&'a Element>,
) {
    let key = normalize_uuid(id);
    let Some(found) = library.get(&key) else {
        return;
    };
    if !seen.insert(key.clone()) {
        return;
    }
    out.push(found);
    if stop(&key) {
        return;
    }
    for connection in connections_of(found) {
        walk(library, &connection.to, stop, seen, out);
    }
}

/// The boxes reached from these first boxes (the `to` of a binding start's connections, in
/// order), each once, in the order a press first reaches them ([`walk`]).
fn walk_from<'a, 'b>(
    library: &'a HashMap<String, Element>,
    first: impl IntoIterator<Item = &'b str>,
    stop: &dyn Fn(&str) -> bool,
) -> Vec<&'a Element> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<&Element> = Vec::new();
    for id in first {
        walk(library, id, stop, &mut seen, &mut out);
    }
    out
}

/// The first boxes of an input's binding starts: each start's connections, in order (16 S2).
fn start_targets(input: &Input) -> impl Iterator<Item = &str> {
    input
        .bindings
        .iter()
        .flat_map(|binding| binding.connections.iter().map(|c| c.to.as_str()))
}

/// The box (or a start's connections) as the file writes it: without its connections into boxes
/// the file doesn't get (16 S124), so nothing in the file leads to a box that isn't there.
fn only_written(action: &Element, written: &HashSet<String>) -> Element {
    let mut out = action.clone();
    for connection in connections_of(action) {
        if !written.contains(&normalize_uuid(&connection.to)) {
            remove_connection(&mut out, &connection.id);
        }
    }
    out
}

/// The input as the file writes it: each start keeps only its connections into written boxes.
fn input_written(input: &Input, written: &HashSet<String>) -> Element {
    let mut input = input.clone();
    for binding in &mut input.bindings {
        binding
            .connections
            .retain(|c| written.contains(&normalize_uuid(&c.to)));
    }
    input_element(&input)
}

/// `device_pack._mode_tree`: each mode's parent ("" at the top), for these modes and
/// their parents, in the order the old program fills it.
fn mode_tree(model: &ProfileModel, names: &[String]) -> Map<String, Value> {
    let mut tree: Vec<(String, String)> = Vec::new();
    let mut pending: Vec<String> = names.to_vec();
    while let Some(name) = pending.pop() {
        if tree.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let parent = model
            .document()
            .modes
            .iter()
            .find(|m| m.name == name)
            .and_then(|m| m.parent.clone())
            .unwrap_or_default();
        tree.push((name, parent.clone()));
        if !parent.is_empty() {
            pending.push(parent);
        }
    }
    tree.into_iter()
        .map(|(n, p)| (n, Value::String(p)))
        .collect()
}

/// `device_pack._with_logical_uids`: each Logical Device target with its permanent id.
pub(super) fn with_logical_uids(action: &mut Element, env: &dyn WireEnv) {
    if action.attribute("type") != Some("map-to-logical-device") {
        return;
    }
    if property_text(action, "logical-input-uid").is_some() {
        return;
    }
    let kind = property_text(action, "logical-input-type")
        .map(|t| t.trim().to_lowercase())
        .filter(|t| crate::event::InputType::from_name(t).is_ok());
    let number = property_text(action, "logical-input-id").and_then(|t| t.trim().parse().ok());
    let uid = match (kind, number) {
        (Some(kind), Some(number)) => env.logical_uid_of(&kind, number),
        _ => None,
    };
    if let Some(uid) = uid.filter(|u| !u.is_empty()) {
        // A setting: after the others, before the box's place and connections (3.1).
        let at = action
            .children
            .iter()
            .position(|n| {
                matches!(n, Node::Element(e) if matches!(e.tag.as_str(), "place" | "connect" | "lane"))
            })
            .unwrap_or(action.children.len());
        action.children.insert(
            at,
            Node::Element(property("string", "logical-input-uid", &uid)),
        );
    }
}

fn is_osc_block(node: &Element) -> bool {
    node.child("osc-uid").is_some()
        || node
            .child("device-id")
            .and_then(Element::text)
            .and_then(|t| guid_hex(&t))
            == guid_hex(crate::device_class::UUID_OSC)
}

/// `device_pack._with_osc_uids`: each OSC input block with its permanent id, and the OSC
/// rows they are on, with the rows any written action names (a Condition, a Macro step: `refs`).
fn with_osc_uids(buckets: &mut [Bucket], refs: &[PackRef], env: &dyn WireEnv) -> Vec<Value> {
    let mut wanted: Vec<String> = Vec::new();
    for bucket in buckets.iter_mut() {
        for block in bucket.inputs.iter_mut() {
            if !is_osc_block(block) {
                continue;
            }
            let kind = block
                .child("input-type")
                .and_then(Element::text)
                .map(|t| t.trim().to_lowercase())
                .filter(|t| crate::event::InputType::from_name(t).is_ok());
            let number: Option<i64> = block
                .child("input-id")
                .and_then(Element::text)
                .and_then(|t| t.trim().parse().ok());
            let (Some(mut kind), Some(mut number)) = (kind, number) else {
                continue;
            };
            let have = block
                .child("osc-uid")
                .and_then(Element::text)
                .map(|t| t.trim().to_lowercase())
                .filter(|t| !t.is_empty());
            let found = env.osc_resolve(have.as_deref(), &kind, number);
            let Some(uid) = found.uid else {
                continue;
            };
            if let Some((k, n)) = found.ident {
                kind = k;
                number = n;
            }
            set_osc_ref(block, &kind, number, &uid);
            if !wanted.contains(&uid) {
                wanted.push(uid);
            }
        }
    }
    for named in refs {
        if let PackRef::Osc { uid, .. } = named {
            let uid = uid.trim().to_lowercase();
            if !uid.is_empty() && !wanted.contains(&uid) {
                wanted.push(uid);
            }
        }
    }
    let every = env.osc_rows();
    wanted
        .iter()
        .flat_map(|uid| {
            every
                .iter()
                .filter(move |row| row.get("uid").and_then(Value::as_str) == Some(uid.as_str()))
                .cloned()
        })
        .collect()
}

/// `device_pack._set_osc_ref`: type, number and `<osc-uid>` after `<input-id>`.
fn set_osc_ref(node: &mut Element, kind: &str, number: i64, uid: &str) {
    let mut id_at = None;
    for (i, child) in node.children.iter_mut().enumerate() {
        if let Node::Element(e) = child {
            match e.tag.as_str() {
                "input-type" => e.set_text(kind),
                "input-id" => {
                    e.set_text(&number.to_string());
                    id_at = Some(i);
                }
                "osc-uid" => {
                    e.set_text(uid);
                    return;
                }
                _ => {}
            }
        }
    }
    let at = id_at.map_or(node.children.len(), |i| i + 1);
    node.children
        .insert(at, Node::Element(Element::with_text("osc-uid", uid)));
}

/// What [`collect_wires_report`] makes: the wires, and what Export left out of them (said
/// after Export, D-XI-FIXES 8).
#[derive(Debug, Clone, PartialEq)]
pub struct Collected {
    pub wires: Value,
    pub left_out: Vec<String>,
}

/// "2 unfinished actions (A, B)": the sentence for something Export left out. At most five are
/// named.
pub(super) fn left_out_text(items: &[String], one: &str, many: &str) -> String {
    let mut list = items
        .iter()
        .take(5)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > 5 {
        list.push_str(&format!(", and {} more", items.len() - 5));
    }
    let word = if items.len() == 1 { one } else { many };
    format!("{} {word} ({list})", items.len())
}

/// `device_pack._collect_wires`: what a device's bindings in a profile become in
/// `bindings/wires.json`: its modes (a line and an input block per bound input), the
/// actions they reach, the outputs they send to, the mode tree and the OSC rows. `only`:
/// the modes to take (None: all).
pub fn collect_wires(
    profile: &ProfileModel,
    guid: &str,
    only: Option<&[String]>,
    env: &dyn WireEnv,
) -> Value {
    collect_wires_report(profile, guid, only, env).wires
}

/// [`collect_wires`] with what was left out. The wires carry, for each chosen mode, the boxes
/// and connections the device's controls start, with the box places (08 S148). A box whose write
/// hook says no (unfinished) is not written, and neither is a box reached only through one, with
/// the connections into them (08 S124); an input none of whose boxes is written is left out
/// whole, so an import never replaces a working wire with an empty one (D-XI-FIXES 8). The
/// outputs, OSC rows and OSC targets come from every box that is written, whatever its kind (08
/// S117-S120).
pub fn collect_wires_report(
    profile: &ProfileModel,
    guid: &str,
    only: Option<&[String]>,
    env: &dyn WireEnv,
) -> Collected {
    let empty = || Collected {
        wires: json!({"modes": [], "actions": [], "outputs": [], "tree": {}}),
        left_out: Vec::new(),
    };
    let text = guid.trim();
    if text.is_empty() {
        return empty();
    }
    let Some(want) = guid_hex(text) else {
        return empty();
    };
    // Each action as the old program writes it; the walks below read these.
    let hook_env = HookEnv {
        env,
        keys: std::cell::RefCell::new(crate::keys::KeyTables::new()),
    };
    let write_ctx = WriteCtx { env: &hook_env };
    // Every box is walked but only those whose `to_xml()` gives a node are written; the others
    // (unfinished, or failing to load) are left out and said, and the walk stops at them.
    let mut dropped: HashSet<String> = HashSet::new();
    let library: HashMap<String, Element> = profile
        .library()
        .iter()
        .map(|a| {
            let id = normalize_uuid(a.attribute("id").unwrap_or(""));
            let (node, gone) = normal_action(a, profile.rules(), &write_ctx);
            if gone {
                dropped.insert(id.clone());
            }
            (id, node)
        })
        .collect();
    let id_of = |a: &Element| normalize_uuid(a.attribute("id").unwrap_or(""));
    let mut buckets: Vec<Bucket> = Vec::new();
    let mut actions: Vec<&Element> = Vec::new();
    let mut action_seen: HashSet<String> = HashSet::new();
    let mut unfinished: Vec<String> = Vec::new();
    let mut unfinished_seen: HashSet<String> = HashSet::new();
    let mut unwritten_inputs: Vec<String> = Vec::new();
    // Boxes reached only through a left-out box (08 S124): id, and the box on its control.
    let mut behind: Vec<(String, String)> = Vec::new();
    let stop_at_dropped = |id: &str| dropped.contains(id);
    for input in profile.inputs() {
        if guid_hex(&input.device_id).as_deref() != Some(want.as_str()) {
            continue;
        }
        if input.bindings.is_empty() {
            continue;
        }
        let mode = if input.mode.is_empty() {
            "Default".to_owned()
        } else {
            input.mode.clone()
        };
        if only.is_some_and(|m| !m.contains(&mode)) {
            continue;
        }
        // Every box the input's starts reach, each once, in the order a press first reaches
        // them, stopping at a left-out box; and every box behind those.
        let reached = walk_from(&library, start_targets(input), &stop_at_dropped);
        let every = walk_from(&library, start_targets(input), &|_| false);
        let control = input_word(input, env);
        let place = if mode == "Default" {
            String::new()
        } else {
            format!(" in {mode}")
        };
        let named = |action: &Element| {
            let name = shown_name(action.attribute("type").unwrap_or(""));
            format!("{name} on {control}{place}")
        };
        for action in reached
            .iter()
            .copied()
            .filter(|a| dropped.contains(&id_of(a)))
        {
            if unfinished_seen.insert(id_of(action)) {
                unfinished.push(named(action));
            }
        }
        let alive: HashSet<String> = reached.iter().map(|a| id_of(a)).collect();
        for action in every.iter().copied().filter(|a| !alive.contains(&id_of(a))) {
            if !behind.iter().any(|(id, _)| *id == id_of(action)) {
                behind.push((id_of(action), named(action)));
            }
        }
        if !reached.is_empty() && reached.iter().all(|a| dropped.contains(&id_of(a))) {
            unwritten_inputs.push(format!("{control}{place}"));
            continue;
        }
        // The fallback line: where the written actions send to (the importing PC works its
        // own sentence out from the actions, 08 S120).
        let labels: Vec<String> = reached
            .iter()
            .copied()
            .filter(|a| !dropped.contains(&id_of(a)))
            .filter_map(|action| match action.attribute("type") {
                Some("map-to-vjoy") => vjoy_label(action, env),
                Some("map-to-xbox") => xbox_label(action),
                _ => None,
            })
            .collect();
        let dest = labels.join(" + ");
        let line = if dest.is_empty() {
            control
        } else {
            format!("{control} \u{2192} {dest}")
        };
        let bucket = bucket_of(&mut buckets, &mode);
        bucket.lines.push(line);
        bucket.held.push(input.clone());
        for action in reached {
            if action_seen.insert(id_of(action)) {
                actions.push(action);
            }
        }
    }
    // The device's free control boxes travel with its wires, each in its mode at its place (16
    // S63, S97; D-16-FREE-CONTROL).
    for free in &profile.document().free_controls {
        if guid_hex(&free.device_id).as_deref() != Some(want.as_str()) {
            continue;
        }
        let mode = if free.mode.is_empty() {
            "Default".to_owned()
        } else {
            free.mode.clone()
        };
        if only.is_some_and(|m| !m.contains(&mode)) {
            continue;
        }
        let mut entry = json!({
            "inputType": free.input_type,
            "inputId": free.input_id,
            "x": free.place.x,
            "y": free.place.y,
        });
        // Its size travels with its place (gates pass 31 a), each side only when given.
        for (key, side) in [("w", free.size.w), ("h", free.size.h)] {
            if let Some(side) = side {
                entry[key] = json!(side);
            }
        }
        bucket_of(&mut buckets, &mode).free.push(entry);
    }
    // What the file gets: the boxes some start reaches with no left-out box on the way, and the
    // connections between them (and from the starts) only.
    let written: HashSet<String> = actions
        .iter()
        .map(|a| id_of(a))
        .filter(|id| !dropped.contains(id))
        .collect();
    behind.retain(|(id, _)| !action_seen.contains(id));
    let behind: Vec<String> = behind.into_iter().map(|(_, text)| text).collect();
    for bucket in &mut buckets {
        bucket.inputs = bucket
            .held
            .iter()
            .map(|input| input_written(input, &written))
            .collect();
    }
    let mut action_blocks: Vec<Element> = actions
        .iter()
        .copied()
        .filter(|a| written.contains(&id_of(a)))
        .map(|a| only_written(a, &written))
        .collect();
    let texts: Vec<String> = action_blocks.iter().map(et_tostring).collect();
    let refs: Vec<PackRef> = texts.iter().flat_map(|text| refs_of(text)).collect();
    // The outputs: every vJoy and pad any written action names, in the order they come.
    let mut outputs: Vec<String> = Vec::new();
    for named in &refs {
        let title = match named {
            PackRef::Vjoy(n) => format!("vJoy {n}"),
            PackRef::Xbox(n) => format!("Xbox {n}"),
            _ => continue,
        };
        if !outputs.contains(&title) {
            outputs.push(title);
        }
    }
    // The Send OSC targets they aim at, as OSC's file has them.
    let mut osc_targets: Vec<Value> = Vec::new();
    let mut lost_targets: Vec<String> = Vec::new();
    let mut target_seen: HashSet<String> = HashSet::new();
    for named in &refs {
        let PackRef::OscTarget { id, name } = named else {
            continue;
        };
        if id.is_empty() || !target_seen.insert(id.clone()) {
            continue;
        }
        match env.osc_target(id) {
            Some(t) => osc_targets
                .push(json!({"id": t.id, "name": t.name, "host": t.host, "port": t.port})),
            None => lost_targets.push(if name.is_empty() { id } else { name }.clone()),
        }
    }
    for action in &mut action_blocks {
        with_logical_uids(action, env);
    }
    let names: Vec<String> = buckets.iter().map(|b| b.name.clone()).collect();
    let osc = with_osc_uids(&mut buckets, &refs, env);
    let modes: Vec<Value> = buckets
        .iter()
        .map(|b| {
            let mut mode = json!({
                "name": b.name,
                "lines": b.lines,
                "inputs": b.inputs.iter().map(et_tostring).collect::<Vec<_>>(),
            });
            if !b.free.is_empty() {
                mode["free"] = Value::Array(b.free.clone());
            }
            mode
        })
        .collect();
    let mut out = Map::new();
    out.insert("modes".into(), Value::Array(modes));
    out.insert(
        "actions".into(),
        Value::Array(
            action_blocks
                .iter()
                .map(|a| Value::String(et_tostring(a)))
                .collect(),
        ),
    );
    out.insert("outputs".into(), json!(outputs));
    out.insert("tree".into(), Value::Object(mode_tree(profile, &names)));
    if !osc.is_empty() {
        out.insert("osc".into(), Value::Array(osc));
    }
    if !osc_targets.is_empty() {
        out.insert("oscTargets".into(), Value::Array(osc_targets));
    }
    let mut left_out = Vec::new();
    if !unfinished.is_empty() {
        left_out.push(left_out_text(
            &unfinished,
            "unfinished action",
            "unfinished actions",
        ));
    }
    if !behind.is_empty() {
        left_out.push(left_out_text(
            &behind,
            "action after an unfinished action",
            "actions after an unfinished action",
        ));
    }
    if !unwritten_inputs.is_empty() {
        left_out.push(left_out_text(
            &unwritten_inputs,
            "control with no finished action",
            "controls with no finished action",
        ));
    }
    if !lost_targets.is_empty() {
        left_out.push(left_out_text(
            &lost_targets,
            "Send OSC target that OSC doesn't have",
            "Send OSC targets that OSC doesn't have",
        ));
    }
    Collected {
        wires: Value::Object(out),
        left_out,
    }
}
