// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport`: planning the wires and writing them into the open profile (`plan_wires`, `apply_wires`).

use crate::event::InputType;
use crate::flow::strip_places;
use crate::flow::xml::connections_of;
use crate::flow::FlowGraph;
use crate::modules::is_output_name;
use crate::pack_refs::refs_of;
use crate::pack_refs::PackRef;
use crate::pack_refs::RefMoves;
use crate::profile_model::normalize_uuid;
use crate::profile_model::Controls;
use crate::profile_model::InputKey;
use crate::profile_model::ProfileModel;
use crate::profile_xml::parse_element;
use crate::profile_xml::Input;
use crate::references::axis_name_in;
use crate::references::control_word;
use serde_json::Value;
use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;

use super::*;

impl<'a> PackImport<'a> {
    /// `_plan_wires(wires, chosen, limits)`: what importing the selected modes would write,
    /// before anything changes.
    pub fn plan_wires(
        &self,
        loaded: &Loaded,
        chosen: &HashSet<String>,
        limits: Option<&Controls>,
    ) -> Plan {
        let wires = &loaded.wires;
        let mut plan = Plan::default();
        if let Some(modes) = wires.get("modes").and_then(Value::as_array) {
            for mode in modes.iter().filter_map(Value::as_object) {
                let name = {
                    let n = first_text(&[mode.get("name")]);
                    if n.is_empty() {
                        "Default".to_owned()
                    } else {
                        n
                    }
                };
                if !chosen.contains(&format!("wire:{name}")) {
                    continue;
                }
                plan.modes.push(name.clone());
                plan.set_count(&name, 0);
                let blocks = mode.get("inputs").and_then(Value::as_array);
                for block in blocks.into_iter().flatten() {
                    let text = py_str(block);
                    let parsed = parse_element(&text).ok().and_then(|n| input_ref(&n));
                    let (kind, number) = match parsed {
                        Some((k, n)) => (k.name().to_owned(), n),
                        None => (String::new(), 0),
                    };
                    if let Some(limits) = limits {
                        if let Some(has) = limits.get(&kind) {
                            let present = i64::try_from(number).is_ok_and(|n| has.contains(&n));
                            if !present {
                                let label = if kind == "axis" {
                                    axis_name_in(
                                        &loaded.doc,
                                        i64::try_from(number).unwrap_or(i64::MAX),
                                    )
                                } else {
                                    control_word("", &kind, &number.to_string())
                                };
                                if !plan.left_out.contains(&label) {
                                    plan.left_out.push(label);
                                }
                                continue;
                            }
                        }
                    }
                    plan.inputs.push(text);
                    let now = plan.count(&name);
                    plan.set_count(&name, now + 1);
                }
            }
        }
        let mut by_id: Vec<(String, String)> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for block in wires
            .get("actions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let text = py_str(block);
            let Ok(node) = parse_element(&text) else {
                continue;
            };
            if let Some(aid) = node.attribute("id").filter(|a| !a.is_empty()) {
                let key = aid.to_lowercase();
                match at.get(&key) {
                    Some(n) => by_id[*n].1 = text,
                    None => {
                        at.insert(key.clone(), by_id.len());
                        by_id.push((key, text));
                    }
                }
            }
        }
        let mut reach: HashSet<String> = HashSet::new();
        let mut pending: Vec<String> = plan
            .inputs
            .iter()
            .flat_map(|b| uuid_spans(b).into_iter().map(|(_, f)| f.to_lowercase()))
            .collect();
        while let Some(aid) = pending.pop() {
            if reach.contains(&aid) {
                continue;
            }
            let Some((_, block)) = at.get(&aid).map(|n| &by_id[*n]) else {
                continue;
            };
            reach.insert(aid);
            pending.extend(uuid_spans(block).into_iter().map(|(_, f)| f.to_lowercase()));
        }
        plan.actions = by_id
            .into_iter()
            .filter(|(aid, _)| reach.contains(aid))
            .map(|(_, block)| block)
            .collect();
        plan.missing_logical = self.missing_logical(&plan.actions);
        plan.missing_osc = self.missing_osc(&plan.inputs, &plan.actions, wires.get("osc"));
        self.plan_osc_targets(&mut plan, wires.get("oscTargets"));
        let exported = first_text(&[pack_label(&loaded.doc).get("exportedGuid")]);
        plan.exported_guid = parse_guid(&exported).unwrap_or_default();
        let mut others: Vec<String> = Vec::new();
        for found in plan.actions.iter().flat_map(|block| refs_of(block)) {
            if let PackRef::Stick(id) = found {
                if id != plan.exported_guid && !others.contains(&id) {
                    others.push(id);
                }
            }
        }
        plan.other_devices = others;
        plan
    }

    /// The pack's box, start and connection ids the profile still holds once the selected
    /// modes' wires are gone, each with the new id the import gives it (08 S69, 04 S72): the ids
    /// in the boxes the import adds and in the inputs' blocks. A box the same device's other
    /// modes still use, unchanged but for its place, keeps its id: it stays shared (08 S69).
    /// `moves`: what the outputs follow.
    pub(super) fn action_id_moves(
        &self,
        plan: &Plan,
        tree: &Tree,
        target_guid: &str,
        profile: Option<&ProfileModel>,
        moves: &RefMoves,
    ) -> Vec<(String, String)> {
        if plan.modes.is_empty() || target_guid.is_empty() {
            return Vec::new();
        }
        let (Some(profile), Some(uid)) = (profile, parse_guid(target_guid)) else {
            return Vec::new();
        };
        let (plan, _tree) = match_modes(profile, plan, tree);
        let (removed, kept) = split_inputs(profile, &uid, &plan.modes);
        let shared = shared_actions(profile, &moved_actions(&plan, &uid, moves), &uid, &kept);
        let taken = taken_ids(profile, &removed, &kept);
        // What the import adds: the boxes that aren't shared (a shared box stays as it is), and
        // the inputs with their starts and the starts' connections.
        let added = plan
            .actions
            .iter()
            .filter(|block| block_id(block).is_none_or(|id| !shared.contains(&id)));
        let mut seen: HashSet<String> = HashSet::new();
        let mut moves: Vec<(String, String)> = Vec::new();
        for block in added.chain(&plan.inputs) {
            for (_, found) in uuid_spans(block) {
                let key = found.to_lowercase();
                if !seen.insert(key.clone()) {
                    continue;
                }
                let id = normalize_uuid(found);
                if taken.contains(&id) && !shared.contains(&id) {
                    moves.push((key, (self.new_id)()));
                }
            }
        }
        moves
    }

    /// Creates the modes that aren't in the profile, under their parent
    /// from the pack (a parent that isn't here: under Default). `created` has each mode made,
    /// also when a later one fails.
    pub(super) fn ensure_modes(
        &self,
        profile: &mut ProfileModel,
        names: &[String],
        tree: &Tree,
        notes: &mut Vec<String>,
        created: &mut Vec<String>,
    ) -> Result<(), String> {
        fn ensure(
            profile: &mut ProfileModel,
            name: &str,
            chain: &[String],
            names: &[String],
            tree: &Tree,
            notes: &mut Vec<String>,
            created: &mut Vec<String>,
        ) -> Result<(), String> {
            if profile.mode_exists(name) || chain.iter().any(|c| c == name) {
                return Ok(());
            }
            let mut parent = tree_get(tree, name).unwrap_or("").to_owned();
            if !parent.is_empty()
                && !profile.mode_exists(&parent)
                && (names.contains(&parent) || tree_get(tree, &parent).is_some())
            {
                let mut deeper = chain.to_vec();
                deeper.push(name.to_owned());
                ensure(profile, &parent, &deeper, names, tree, notes, created)?;
            }
            if !parent.is_empty() && !profile.mode_exists(&parent) {
                let fallback = if profile.mode_exists("Default") {
                    "Default"
                } else {
                    ""
                };
                let place = if fallback.is_empty() {
                    "at the top level.".to_owned()
                } else {
                    format!("under {fallback}.")
                };
                notes.push(format!(
                    "{parent} isn't in this profile, so {name} was added {place}"
                ));
                parent = fallback.to_owned();
            }
            profile.add_mode(name).map_err(|e| e.to_string())?;
            created.push(name.to_owned());
            if !parent.is_empty() {
                profile
                    .set_parent(name, Some(&parent))
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        for name in names {
            ensure(profile, name, &[], names, tree, notes, created)?;
        }
        if !created.is_empty() {
            notes.push(format!(
                "Added these modes to the profile: {}.",
                created.join(", ")
            ));
        }
        Ok(())
    }

    /// Replaces the device's wires and actions in each selected mode with
    /// the pack's. Returns the notes and what Restore Import needs. All or nothing: when a
    /// step fails, everything it made or replaced is put back as it was (08 S79).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_wires(
        &self,
        plan: &Plan,
        tree: &Tree,
        target_guid: &str,
        target_name: &str,
        moves: &RefMoves,
        create_logical: bool,
        profile: Option<&mut ProfileModel>,
        id_moves: &[(String, String)],
    ) -> (Vec<String>, Option<WiresUndo>) {
        if plan.modes.is_empty() {
            return (Vec::new(), None);
        }
        if target_guid.is_empty() {
            return (
                vec!["The actions weren't imported because this device has no device id.".into()],
                None,
            );
        }
        let Some(profile) = profile else {
            return (
                vec!["The actions weren't imported because no profile is open. Open a profile first if you \
                     want them."
                    .into()],
                None,
            );
        };
        let Some(uid) = parse_guid(target_guid) else {
            return (
                vec!["The actions weren't imported because this device has no device id.".into()],
                None,
            );
        };
        let (plan, tree) = match_modes(profile, plan, tree);
        let mut undo = WiresUndo {
            uid,
            ..WiresUndo::default()
        };
        let steps = WireSteps {
            plan: &plan,
            tree: &tree,
            target_name,
            moves,
            create_logical,
            id_moves,
        };
        match self.wire_steps(&steps, profile, &mut undo) {
            Ok(notes) => (notes, Some(undo)),
            Err(why) => {
                self.undo_wire_steps(profile, &undo);
                (vec![not_written(&why)], None)
            }
        }
    }

    /// The one way back for every step of [`Self::wire_steps`] that fails.
    pub(super) fn undo_wire_steps(&self, profile: &mut ProfileModel, undo: &WiresUndo) {
        let _ = put_inputs_back(profile, &undo.uid, &undo.restore, &undo.added);
        for mode in undo.modes.iter().rev() {
            let _ = profile.delete_mode(mode);
        }
        for target in &undo.osc_targets {
            self.world.osc_target_remove(target);
        }
        for made in &undo.osc {
            self.world.osc_delete(made);
        }
        for made in &undo.logical {
            self.world.logical_remove(made);
        }
    }

    /// The steps of [`Self::apply_wires`]; `undo` has what each one made or replaced as soon
    /// as it did. Returns the notes.
    pub(super) fn wire_steps(
        &self,
        steps: &WireSteps<'_>,
        profile: &mut ProfileModel,
        undo: &mut WiresUndo,
    ) -> Result<Vec<String>, String> {
        let plan = steps.plan;
        let target_name = steps.target_name;
        let uid = undo.uid.clone();
        let moved = moved_actions(plan, &uid, steps.moves);
        let mut later: Vec<String> = Vec::new();
        if !plan.missing_logical.is_empty() && steps.create_logical {
            let mut made_names: Vec<String> = Vec::new();
            for (kind, number, pack_uid) in &plan.missing_logical {
                let uid_arg = (!pack_uid.is_empty()).then_some(pack_uid.as_str());
                let input_type = InputType::from_name(kind).map_err(|e| e.to_string())?;
                let (made_uid, made_id) =
                    self.world.logical_create(input_type, *number, uid_arg)?;
                undo.logical.push(made_uid);
                made_names.push(format!("{} {made_id}", capitalize(kind)));
            }
            later.push(format!(
                "Added to the Logical Device: {}.",
                made_names.join(", ")
            ));
        } else if !plan.missing_logical.is_empty() {
            later.push(format!(
                "These actions send to Logical Device inputs that aren't here yet, so they do \
                 nothing until you add those inputs: {}.",
                plan.missing_logical
                    .iter()
                    .map(|(k, n, _)| format!("{} {n}", capitalize(k)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let mut added_osc: Vec<String> = Vec::new();
        for row in &plan.missing_osc {
            if let Some(made) = self.world.osc_create(row) {
                added_osc.push(first_text(&[
                    row.get("label"),
                    Some(&Value::from(made.as_str())),
                ]));
                undo.osc.push(made);
            }
        }
        if !added_osc.is_empty() {
            later.push(format!("Added to OSC: {}.", added_osc.join(", ")));
        }
        let mut added_targets: Vec<String> = Vec::new();
        for target in &plan.osc_targets {
            self.world.osc_target_add(target)?;
            undo.osc_targets.push(first_text(&[target.get("id")]));
            added_targets.push(first_text(&[target.get("name"), target.get("id")]));
        }
        if !added_targets.is_empty() {
            later.push(format!(
                "Added to OSC's targets: {}.",
                added_targets.join(", ")
            ));
        }
        let (osc_inputs, osc_left) =
            self.resolve_osc_inputs(&swap_ids(&plan.inputs, steps.id_moves));
        if !osc_left.is_empty() {
            later.push(format!(
                "These actions use OSC inputs that aren't here, so they were left out: {}.",
                osc_left.join(", ")
            ));
        }
        // From here the profile changes.
        self.ensure_modes(
            profile,
            &plan.modes,
            steps.tree,
            &mut later,
            &mut undo.modes,
        )?;
        let (removed, kept) = split_inputs(profile, &uid, &plan.modes);
        let shared = shared_actions(profile, &moved, &uid, &kept);
        let removed_keys: Vec<InputKey> = removed.into_iter().map(key_of).collect();
        let had = removed_keys
            .iter()
            .filter(|k| profile.input(k).is_some_and(|i| !i.bindings.is_empty()))
            .count();
        undo.restore = removed_keys
            .iter()
            .filter_map(|key| {
                profile
                    .input_snapshot_keeping_empty(key)
                    .map(|snapshot| InputBack {
                        key: key.clone(),
                        snapshot,
                    })
            })
            .collect();
        profile.drop_inputs(&uid, &removed_keys);
        // The shared ones are in the profile as they are: only the others are added.
        let fresh: Vec<String> = moved
            .into_iter()
            .filter(|block| block_id(block).is_none_or(|id| !shared.contains(&id)))
            .collect();
        let fresh = swap_ids(&fresh, steps.id_moves);
        undo.added = profile
            .add_inputs(&uid, &osc_inputs, &fresh, shared.is_empty())
            .map_err(|e| e.to_string())?;
        if !profile
            .document()
            .devices
            .iter()
            .any(|d| d.device_id == uid)
        {
            profile.remember_device(&uid, target_name);
        }
        let mut notes = vec![format!(
            "Replaced the actions of {target_name} in {}. {had} {} had actions there before. Save \
             the profile to keep the new ones.",
            plan.modes.join(", "),
            if had == 1 { "control" } else { "controls" }
        )];
        for mode in &plan.modes {
            let count = plan.count(mode);
            let noun = if count == 1 { "action" } else { "actions" };
            notes.push(format!("{mode}: {count} {noun} from the file."));
        }
        notes.extend(later);
        if !plan.left_out.is_empty() {
            notes.push(format!(
                "Left out actions for controls that {target_name} doesn't have: {}.",
                plan.left_out.join(", ")
            ));
        }
        notes.extend(self.not_here_notes(plan, &uid));
        if !undo.logical.is_empty() {
            if let Err(e) = self.world.logical_save() {
                notes.push(e);
            }
        }
        if !undo.osc.is_empty() {
            if let Err(e) = self.world.osc_save() {
                notes.push(e);
            }
        }
        Ok(notes)
    }

    /// What the imported actions use that isn't on this PC or in this profile.
    pub(super) fn not_here_notes(&self, plan: &Plan, uid: &str) -> Vec<String> {
        let mut notes = Vec::new();
        let others = self.other_device_names(plan, uid);
        if !others.is_empty() {
            notes.push(format!("Uses another device: {}.", others.join(", ")));
        }
        // OSC inputs the file has no row for, or whose row OSC refused.
        let osc: Vec<String> = self
            .missing_osc(&[], &plan.actions, None)
            .iter()
            .map(|row| {
                let kind = capitalize(&row.get("type").map(py_str).unwrap_or_default());
                match row.get("id").and_then(py_int).unwrap_or(0) {
                    0 => format!("{kind} {}", first_text(&[row.get("uid")])),
                    number => format!("{kind} {number}"),
                }
            })
            .collect();
        if !osc.is_empty() {
            notes.push(format!(
                "These actions use OSC inputs that aren't here, so they do nothing until you \
                 add them: {}.",
                osc.join(", ")
            ));
        }
        if !plan.lost_osc_targets.is_empty() {
            notes.push(format!(
                "Send OSC goes to a target that isn't here, so it does nothing until you \
                 choose another: {}.",
                plan.lost_osc_targets.join(", ")
            ));
        }
        if !plan.wrong_modes.is_empty() {
            notes.push(format!(
                "Change Mode points to a mode that isn't in this profile: {}. Add that mode or choose \
                 another.",
                plan.wrong_modes.join(", ")
            ));
        }
        notes
    }
}

/// What [`PackImport::wire_steps`] works from.
pub(super) struct WireSteps<'p> {
    plan: &'p Plan,
    tree: &'p Tree,
    target_name: &'p str,
    moves: &'p RefMoves,
    create_logical: bool,
    id_moves: &'p [(String, String)],
}

/// The plan's actions as they go onto device `uid`: the file's own device is that one now,
/// the outputs are where they were put, and the Send OSC targets are the ones here.
pub(super) fn moved_actions(plan: &Plan, uid: &str, moves: &RefMoves) -> Vec<String> {
    let mut moves = moves.clone();
    if !plan.exported_guid.is_empty() {
        moves
            .sticks
            .insert(plan.exported_guid.clone(), uid.to_owned());
    }
    moves.osc_targets.clone_from(&plan.osc_target_moves);
    moved_blocks(&plan.actions, &moves)
}

/// The inputs an import of these modes onto device `uid` replaces, and all the others.
pub(super) fn split_inputs<'p>(
    profile: &'p ProfileModel,
    uid: &str,
    modes: &[String],
) -> (Vec<&'p Input>, Vec<&'p Input>) {
    profile
        .inputs()
        .partition(|i| i.device_id == uid && modes.iter().any(|m| m == mode_or_default(i)))
}

/// The id of an action block, as the profile spells it.
pub(super) fn block_id(block: &str) -> Option<String> {
    let node = parse_element(block).ok()?;
    node.attribute("id").map(normalize_uuid)
}

/// The file's boxes that the device's `kept` inputs already reach and that are the same in the
/// profile, with every box after them: the import shares them, as the file does. One another
/// device reaches too is never shared: a change for one would change the other.
pub(super) fn shared_actions(
    profile: &ProfileModel,
    blocks: &[String],
    uid: &str,
    kept: &[&Input],
) -> HashSet<String> {
    let used_by = |own: bool| -> HashSet<String> {
        let inputs = kept.iter().copied().filter(|i| (i.device_id == uid) == own);
        reached_by(profile, inputs)
            .iter()
            .map(|id| normalize_uuid(id))
            .collect()
    };
    let (own, others) = (used_by(true), used_by(false));
    let mut in_file: HashSet<String> = HashSet::new();
    let mut shared: Vec<(String, &String)> = Vec::new();
    for block in blocks {
        let Ok(node) = parse_element(block) else {
            continue;
        };
        let Some(id) = node.attribute("id").map(normalize_uuid) else {
            continue;
        };
        // A box that only moved is the same box (16 S97): places aren't compared.
        let same = own.contains(&id)
            && !others.contains(&id)
            && profile.library().iter().any(|a| {
                a.attribute("id")
                    .is_some_and(|held| normalize_uuid(held) == id)
                    && strip_places(a) == strip_places(&node)
            });
        if same {
            shared.push((id.clone(), block));
        }
        in_file.insert(id);
    }
    loop {
        let ids: HashSet<String> = shared.iter().map(|(id, _)| id.clone()).collect();
        let before = shared.len();
        // An action with one below it that is not shared is not the same action.
        shared.retain(|(_, block)| {
            uuid_spans(block).into_iter().all(|(_, found)| {
                let id = normalize_uuid(found);
                !in_file.contains(&id) || ids.contains(&id)
            })
        });
        if shared.len() == before {
            return ids;
        }
    }
}

/// The box, start and connection ids the profile keeps once the import has replaced the device's
/// `removed` inputs (08 S69, 04 S72): an incoming box, start or connection with one of these ids
/// gets a new id. The removed inputs' starts and their connections, and the boxes only they
/// reach with their connections, are free again; every other box stays (04 S71).
fn taken_ids(profile: &ProfileModel, removed: &[&Input], kept: &[&Input]) -> HashSet<String> {
    let keep: HashSet<String> = reached_by(profile, kept.iter().copied())
        .into_iter()
        .collect();
    let gone: HashSet<String> = reached_by(profile, removed.iter().copied())
        .into_iter()
        .filter(|id| !keep.contains(id))
        .collect();
    let mut taken: HashSet<String> = HashSet::new();
    for binding in kept.iter().flat_map(|input| &input.bindings) {
        taken.insert(normalize_uuid(&binding.id));
        taken.extend(binding.connections.iter().map(|c| normalize_uuid(&c.id)));
    }
    for action in profile.library() {
        let Some(id) = action.attribute("id").filter(|id| !gone.contains(*id)) else {
            continue;
        };
        taken.insert(normalize_uuid(id));
        taken.extend(connections_of(action).iter().map(|c| normalize_uuid(&c.id)));
    }
    taken
}

/// The ids of the boxes these inputs' binding starts reach through their connections, each
/// once, in the order a press first reaches them (16 S2; the walk has a seen-set, 06 S200).
fn reached_by<'a>(
    profile: &ProfileModel,
    inputs: impl IntoIterator<Item = &'a Input>,
) -> Vec<String> {
    let starts = roots_of(inputs);
    let from: Vec<&str> = starts.iter().map(String::as_str).collect();
    FlowGraph::of(profile.document()).reach(&from)
}

pub(super) fn not_written(why: &str) -> String {
    format!("The actions weren't imported, and your profile is unchanged. {why}")
}

/// The imported inputs go, the replaced ones come back, each under its
/// mode's name now (04 S44: a rename since the import is followed, as Undo does). An input
/// whose mode is gone is never put back (04 S48); the answer names those modes, once each.
pub fn put_inputs_back(
    profile: &mut ProfileModel,
    uid: &str,
    restore: &[InputBack],
    added: &[InputKey],
) -> Vec<String> {
    if !added.is_empty() {
        profile.drop_inputs(uid, added);
    }
    let mut left_out: Vec<String> = Vec::new();
    for back in restore {
        let mode = profile.mode_now_called(&back.key.mode);
        if !profile.mode_exists(&mode) {
            if !left_out.contains(&mode) {
                left_out.push(mode);
            }
            continue;
        }
        let key = InputKey {
            mode,
            ..back.key.clone()
        };
        let _ = profile.put_input(&key, Some(&back.snapshot), false);
    }
    left_out
}

// ---- merging a module file ---------------------------------------------------------

pub(super) fn skeleton(name: &str, direction: &str, guid: &str) -> Doc {
    let mut claim = Doc::new();
    for key in ["buttons", "axes", "hats", "keys"] {
        claim.insert(key.into(), Value::Array(Vec::new()));
    }
    claim.insert("friendly".into(), Value::Object(Doc::new()));
    let mut doc = Doc::new();
    doc.insert("kind".into(), "control.hardware".into());
    doc.insert("device".into(), name.into());
    doc.insert("direction".into(), direction.into());
    doc.insert("claim".into(), Value::Object(claim));
    doc.insert("nodes".into(), Value::Array(Vec::new()));
    if !guid.is_empty() && !is_output_name(name) {
        doc.insert("boundName".into(), name.into());
        doc.insert("boundGuidLocal".into(), guid.into());
    }
    doc
}

pub(super) fn ids_value(set: &BTreeSet<i64>) -> Value {
    Value::Array(set.iter().map(|n| Value::from(*n)).collect())
}

/// Copies the device names onto the nodes. A `hwId` that is not a
/// number fails the import, with the exception's message.
pub(super) fn copy_names_onto_nodes(nodes: &mut [Value], names: &Doc) -> Result<(), String> {
    for node in nodes.iter_mut() {
        if !node.is_object() {
            continue;
        }
        let kind = node.get("kind").map(py_str).unwrap_or_default();
        let word = friendly_kind(&kind);
        if !word.is_empty() {
            if let Some(raw) = node.get("hwId").filter(|v| !v.is_null()) {
                let n = py_int_strict(raw)?;
                let label = names
                    .get(&format!("{word}:{n}"))
                    .filter(|v| truthy(v))
                    .map(py_str)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !label.is_empty() {
                    node["friendly"] = label.into();
                }
            }
        }
        let snapshot = node.clone();
        if let Some(members) = node.get_mut("members").and_then(Value::as_array_mut) {
            for member in members.iter_mut() {
                if !member.is_object() {
                    continue;
                }
                let Some(raw) = member.get("hwId").filter(|v| !v.is_null()) else {
                    continue;
                };
                let n = py_int_strict(raw)?;
                let word = friendly_kind(member_kind(&snapshot, member));
                let label = names
                    .get(&format!("{word}:{n}"))
                    .filter(|v| truthy(v))
                    .map(py_str)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !label.is_empty() {
                    member["friendly"] = label.into();
                }
            }
        }
    }
    Ok(())
}
