// SPDX-License-Identifier: GPL-3.0-only

//! The wires plan (`Plan`), the mode tree, the undo records and the moves of numbers and outputs.

use crate::event::InputType;
use crate::library_copy::MissingLogical;
use crate::modules::guid_key;
use crate::modules::is_gremlin_xbox_name;
use crate::modules::xbox_pad_of;
use crate::modules::UUID_OSC;
use crate::pack_refs::refs_of;
use crate::pack_refs::rewrite;
use crate::pack_refs::PackRef;
use crate::pack_refs::RefMoves;
use crate::profile_model::actions::et_tostring;
use crate::profile_model::normalize_uuid;
use crate::profile_model::InputKey;
use crate::profile_model::InputSnapshot;
use crate::profile_model::ProfileModel;
use crate::profile_xml::parse_element;
use crate::profile_xml::Element;
use crate::profile_xml::Input;
use crate::profile_xml::Node;
use serde_json::Value;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;

use super::*;

/// The wires plan's answer: what importing the selected modes would write.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub modes: Vec<String>,
    /// Wires per mode, in the order the modes came.
    pub counts: Vec<(String, i64)>,
    pub inputs: Vec<String>,
    pub actions: Vec<String>,
    pub left_out: Vec<String>,
    /// The Logical Device inputs any action names that aren't here.
    pub missing_logical: Vec<MissingLogical>,
    /// The OSC inputs a wire is on or any action names that aren't here.
    pub missing_osc: Vec<Doc>,
    /// The id of the device the file was made from ("": the file doesn't say).
    pub exported_guid: String,
    /// The ids of the other sticks the actions name (see `other_device_names`).
    pub other_devices: Vec<String>,
    /// The modes a Change Mode goes to that won't be in the profile (`match_modes` fills it).
    pub wrong_modes: Vec<String>,
    /// The Send OSC targets the import adds to OSC, as the file has them.
    pub osc_targets: Vec<Doc>,
    /// Each Send OSC target that is here under another id: the file's id, the id here.
    pub osc_target_moves: BTreeMap<String, String>,
    /// The Send OSC targets neither here nor in the file, by name.
    pub lost_osc_targets: Vec<String>,
    /// How many of the file's boxes the import brings (P1's line counts only these).
    pub file_boxes: usize,
    /// The boxes that had the id of a box before them in the file and were given a fresh one
    /// (P1): `(id_key of the fresh id, the box's name)`, in file order. Nothing reaches them: the
    /// load's one rule keeps each (a lane of its own stays; with none, the first mode's lane).
    pub fresh_boxes: Vec<(String, String)>,
    /// The file's free control boxes in the selected modes (16 S63, S97; D-16-FREE-CONTROL), each
    /// with no device: the import puts them on the device it imports onto.
    pub free: Vec<crate::flow::FreeControl>,
}

impl Plan {
    pub(super) fn count(&self, mode: &str) -> i64 {
        self.counts
            .iter()
            .find(|(m, _)| m == mode)
            .map_or(0, |(_, c)| *c)
    }

    pub(super) fn set_count(&mut self, mode: &str, count: i64) {
        match self.counts.iter_mut().find(|(m, _)| m == mode) {
            Some(slot) => slot.1 = count,
            None => self.counts.push((mode.to_owned(), count)),
        }
    }
}

/// A mode tree: each mode and its parent ("" at the top).
pub type Tree = Vec<(String, String)>;

pub(super) fn tree_of(wires: &Doc) -> Tree {
    wires
        .get("tree")
        .and_then(Value::as_object)
        .map(|t| {
            t.iter()
                .map(|(k, v)| (k.clone(), if truthy(v) { py_str(v) } else { String::new() }))
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn tree_get<'a>(tree: &'a Tree, name: &str) -> Option<&'a str> {
    tree.iter()
        .find(|(n, _)| n == name)
        .map(|(_, p)| p.as_str())
}

/// Whether an action block belongs to OSC: it has an `<osc-uid>` or names the OSC device.
pub(super) fn is_osc_block(node: &Element) -> bool {
    node.child("osc-uid").is_some()
        || guid_key(&find_text(node, "device-id").unwrap_or_default()) == guid_key(UUID_OSC)
}

pub(super) fn osc_uid_of_block(node: &Element) -> Option<String> {
    let text = find_text(node, "osc-uid")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    (!text.is_empty()).then_some(text)
}

/// The block's OSC input (type, number, `<osc-uid>` after `<input-id>`).
pub(super) fn set_osc_ref(node: &mut Element, kind: &str, number: i64, uid: &str) {
    if let Some(t) = find_child_mut(node, "input-type") {
        t.set_text(kind);
    }
    let mut id_at = None;
    for (i, child) in node.children.iter().enumerate() {
        if matches!(child, Node::Element(e) if e.tag == "input-id") {
            id_at = Some(i);
            break;
        }
    }
    if let Some(i) = id_at {
        if let Node::Element(e) = &mut node.children[i] {
            e.set_text(&number.to_string());
        }
    }
    if let Some(u) = find_child_mut(node, "osc-uid") {
        u.set_text(uid);
        return;
    }
    let at = id_at.map_or(node.children.len(), |i| i + 1);
    node.children
        .insert(at, Node::Element(Element::with_text("osc-uid", uid)));
}

pub(super) fn mode_here(profile: &ProfileModel, name: &str) -> String {
    if profile.mode_exists(name) {
        return name.to_owned();
    }
    let text = crate::pytext::casefold(&collapse(name));
    for existing in profile.mode_names() {
        if !text.is_empty() && crate::pytext::casefold(&collapse(&existing)) == text {
            return existing;
        }
    }
    name.to_owned()
}

/// The plan and mode tree with each pack mode under the name of the
/// look-alike mode this profile has (`add_mode` refuses look-alikes). A Change Mode goes to
/// the same names, and the modes it can't reach are in `wrong_modes`.
pub(super) fn match_modes(profile: &ProfileModel, plan: &Plan, tree: &Tree) -> (Plan, Tree) {
    let mut wanted: Vec<String> = plan.modes.clone();
    wanted.extend(tree.iter().map(|(n, _)| n.clone()));
    let mut names: HashMap<String, String> = HashMap::new();
    for name in &wanted {
        names.insert(name.clone(), mode_here(profile, name));
    }
    for (_, parent) in tree {
        if !parent.is_empty() {
            names.insert(parent.clone(), mode_here(profile, parent));
        }
    }
    let mut moves = RefMoves::default();
    let mut wrong: Vec<String> = Vec::new();
    let coming = modes_to_come(&plan.modes, tree);
    for found in plan.actions.iter().flat_map(|block| refs_of(block)) {
        let PackRef::Mode(name) = found else {
            continue;
        };
        let here = mode_here(profile, &name);
        if here != name {
            moves.modes.insert(name, here);
        } else if !profile.mode_exists(&name) && !coming.contains(&name) && !wrong.contains(&name) {
            wrong.push(name);
        }
    }
    let mut matched = plan.clone();
    matched.wrong_modes = wrong;
    matched.actions = moved_blocks(&plan.actions, &moves);
    if names.iter().all(|(old, new)| old == new) {
        return (matched, tree.clone());
    }
    let map = |m: &str| names.get(m).cloned().unwrap_or_else(|| m.to_owned());
    let mut inputs = Vec::new();
    for block in &plan.inputs {
        let Ok(mut node) = parse_element(block) else {
            inputs.push(block.clone());
            continue;
        };
        if let Some(mode) = find_child_mut(&mut node, "mode") {
            let current = mode.text().unwrap_or_default();
            if names.contains_key(&current) {
                mode.set_text(&names[&current]);
            }
        }
        inputs.push(et_tostring(&node));
    }
    let mut modes: Vec<String> = Vec::new();
    for m in &plan.modes {
        let new = map(m);
        if !modes.contains(&new) {
            modes.push(new);
        }
    }
    matched.modes = modes;
    matched.counts = Vec::new();
    for (mode, count) in &plan.counts {
        let key = map(mode);
        let now = matched.count(&key);
        matched.set_count(&key, now + count);
    }
    matched.inputs = inputs;
    for free in &mut matched.free {
        free.mode = map(&free.mode);
    }
    let new_tree = tree
        .iter()
        .map(|(name, parent)| {
            (
                map(name),
                if parent.is_empty() {
                    String::new()
                } else {
                    map(parent)
                },
            )
        })
        .collect();
    (matched, new_tree)
}

/// The selected modes and the parents made with them (`ensure_modes`).
pub(super) fn modes_to_come(modes: &[String], tree: &Tree) -> HashSet<String> {
    let mut coming: HashSet<String> = HashSet::new();
    let mut pending: Vec<String> = modes.to_vec();
    while let Some(name) = pending.pop() {
        let parent = tree_get(tree, &name).unwrap_or_default().to_owned();
        if coming.insert(name) && (modes.contains(&parent) || tree_get(tree, &parent).is_some()) {
            pending.push(parent);
        }
    }
    coming
}

/// What a wires import changed, for Restore Import (the wires apply's second answer).
#[derive(Debug, Clone, Default)]
pub struct WiresUndo {
    pub uid: String,
    /// Each replaced input as it was.
    pub restore: Vec<InputBack>,
    /// The inputs the import added.
    pub added: Vec<InputKey>,
    pub modes: Vec<String>,
    pub logical: Vec<String>,
    pub osc: Vec<String>,
    /// The ids of the Send OSC targets the import added.
    pub osc_targets: Vec<String>,
    /// The import put the device in the profile's device list: it wasn't there.
    pub remembered: bool,
    /// The boxes the import kept in a lane with nothing reaching them (P1's boxes given new ids),
    /// as the profile holds them: Restore Import takes them out too (rv4-S1).
    pub kept_boxes: Vec<String>,
    /// The profile's free control boxes before the import replaced the device's (None: it
    /// didn't get that far).
    pub free: Option<Vec<crate::flow::FreeControl>>,
}

/// What Restore Import needs to put a replaced input back.
#[derive(Debug, Clone)]
pub struct InputBack {
    pub key: InputKey,
    /// The input as it was, with no actions too (the input itself comes back).
    pub snapshot: InputSnapshot,
}

pub(super) fn key_of(input: &Input) -> InputKey {
    InputKey {
        device_id: input.device_id.clone(),
        input_type: InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid),
        input_id: input.input_id.trim().parse().unwrap_or(0),
        mode: input.mode.clone(),
    }
}

pub(super) fn mode_or_default(input: &Input) -> &str {
    if input.mode.is_empty() {
        "Default"
    } else {
        &input.mode
    }
}

/// An input item as XML text.
pub(super) fn input_xml(input: &Input) -> String {
    et_tostring(&crate::profile_xml::input_element(input))
}

/// The binding starts of these inputs, in order: where their flows begin (16 S70). The pack
/// walks the boxes from them through `FlowGraph::reach`.
pub(super) fn roots_of<'a>(inputs: impl IntoIterator<Item = &'a Input>) -> Vec<String> {
    inputs
        .into_iter()
        .flat_map(|i| i.bindings.iter().map(|b| b.id.clone()))
        .collect()
}

/// `parse_guid(text)` as the model's normalised id (None: not a UUID).
pub fn parse_guid(text: &str) -> Option<String> {
    let n = normalize_uuid(text);
    let ok = n.len() == 36
        && n.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    ok.then_some(n)
}

/// The actions with everything they name moved, their Logical Device uids in the one canonical
/// case (C3) as the profile's boxes hold them, so "the same box already here?" compares like
/// with like.
pub(super) fn moved_blocks(blocks: &[String], moves: &RefMoves) -> Vec<String> {
    blocks
        .iter()
        .map(|block| crate::pack_refs::lower_logical_uids_in(&rewrite(block, moves)))
        .collect()
}

/// Moves everything the profile's actions name.
pub(super) fn move_library(profile: &mut ProfileModel, moves: &RefMoves) {
    let ids: Vec<String> = profile
        .library()
        .iter()
        .filter_map(|action| action.attribute("id").map(str::to_owned))
        .collect();
    for id in ids {
        profile.edit_action_unnoted(&id, |action| {
            let text = et_tostring(action);
            let moved = rewrite(&text, moves);
            if moved != text {
                if let Ok(node) = parse_element(&moved) {
                    *action = node;
                }
            }
        });
    }
}

/// An output module's name in the window's answers (`Selection::outputs`).
pub(super) fn slug_of(output: &Doc, folder_name: &dyn Fn(&str) -> String) -> String {
    let slug = first_text(&[dict_of(output.get("pack")).get("slug")]);
    if slug.is_empty() {
        folder_name(&output.get("device").map(py_str).unwrap_or_default())
    } else {
        slug
    }
}

/// The device an output module was exported from.
pub(super) fn exported_name_of(output: &Doc) -> String {
    first_text(&[
        dict_of(output.get("pack")).get("exportedName"),
        output.get("device"),
    ])
}

/// The pad of an Xbox output's name (0: not one): "Xbox 360 2", "Xbox 2".
pub(super) fn xbox_number(name: &str) -> i64 {
    if is_gremlin_xbox_name(name) {
        return i64::from(xbox_pad_of(name));
    }
    name.trim()
        .to_lowercase()
        .strip_prefix("xbox ")
        .and_then(|rest| rest.trim().parse::<i64>().ok())
        .filter(|pad| (1..=4).contains(pad))
        .unwrap_or(0)
}

/// The numbers the wires follow when an output is put on another one, as `number` reads
/// them from its name.
pub(super) fn number_moves(
    outputs: &[Doc],
    targets: &BTreeMap<String, String>,
    folder_name: &dyn Fn(&str) -> String,
    number: fn(&str) -> i64,
) -> BTreeMap<i64, i64> {
    let mut moves = BTreeMap::new();
    for output in outputs {
        let target = targets.get(&slug_of(output, folder_name));
        let old = number(&exported_name_of(output));
        let new = number(target.map_or("", String::as_str));
        if old != 0 && new != 0 && old != new {
            moves.insert(old, new);
        }
    }
    moves
}

/// The vJoy device numbers the wires follow when an output is put on
/// another vJoy.
pub(super) fn vjoy_moves(
    outputs: &[Doc],
    targets: &BTreeMap<String, String>,
    folder_name: &dyn Fn(&str) -> String,
) -> BTreeMap<i64, i64> {
    number_moves(outputs, targets, folder_name, vjoy_number)
}

/// What the wires follow when outputs are put on another vJoy or Xbox pad (08 S118).
pub(super) fn output_moves(
    outputs: &[Doc],
    targets: &BTreeMap<String, String>,
    folder_name: &dyn Fn(&str) -> String,
) -> RefMoves {
    RefMoves {
        vjoys: vjoy_moves(outputs, targets, folder_name),
        xboxes: number_moves(outputs, targets, folder_name, xbox_number),
        ..RefMoves::default()
    }
}

/// Why the outputs can't go where they are put: two of them on one vJoy or pad (08 S118).
/// "" when they can. An output counts when a piece of it is selected, and every one does when
/// wires are selected, as the wires follow them all.
pub(super) fn output_clash(
    outputs: &[Doc],
    selection: &Selection,
    folder_name: &dyn Fn(&str) -> String,
) -> String {
    let key = |name: &str| match (vjoy_number(name), xbox_number(name)) {
        (0, 0) => collapse(name).to_lowercase(),
        (0, pad) => format!("xbox {pad}"),
        (vjoy, _) => format!("vjoy {vjoy}"),
    };
    let wires = selection.items.iter().any(|i| i.starts_with("wire:"));
    // (the name in the file, the name it goes onto, whether that is another one)
    let mut put: Vec<(String, String, bool)> = Vec::new();
    for output in outputs {
        let slug = slug_of(output, folder_name);
        let prefix = format!("out:{slug}.");
        if !wires && !selection.items.iter().any(|i| i.starts_with(&prefix)) {
            continue;
        }
        let from = exported_name_of(output);
        let onto = selection
            .outputs
            .get(&slug)
            .filter(|n| !n.trim().is_empty())
            .map_or_else(|| from.clone(), |n| collapse(n));
        let moved = key(&from) != key(&onto);
        let clash = put
            .iter()
            .find(|(_, other, was_moved)| key(other) == key(&onto) && (moved || *was_moved));
        if let Some((other, _, _)) = clash {
            return format!(
                "{other} and {from} can't both go onto {onto}. Choose another output for one \
                 of them."
            );
        }
        put.push((from, onto, moved));
    }
    String::new()
}
