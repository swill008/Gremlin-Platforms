// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport`: planning the wires and writing them into the open profile (`plan_wires`, `apply_wires`).

use crate::event::InputType;
use crate::flow::strip_places;
use crate::flow::FlowGraph;
use crate::modules::is_output_name;
use crate::pack_refs::refs_of;
use crate::pack_refs::PackRef;
use crate::pack_refs::RefMoves;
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
                // The mode's free control boxes (16 S63, S97), of controls the device has.
                let free = mode.get("free").and_then(Value::as_array);
                for entry in free.into_iter().flatten() {
                    let text = |key: &str| first_text(&[entry.get(key)]);
                    let (kind, number) = (text("inputType"), text("inputId"));
                    let place = |key: &str| {
                        entry
                            .get(key)
                            .and_then(Value::as_i64)
                            .and_then(|n| i32::try_from(n).ok())
                    };
                    let (Some(x), Some(y)) = (place("x"), place("y")) else {
                        continue;
                    };
                    let present = limits.is_none_or(|limits| {
                        limits.get(&kind).is_none_or(|has| {
                            number.trim().parse::<i64>().is_ok_and(|n| has.contains(&n))
                        })
                    });
                    if present && !kind.is_empty() {
                        plan.free.push(crate::flow::FreeControl {
                            device_id: String::new(),
                            input_type: kind,
                            input_id: number,
                            mode: name.clone(),
                            place: crate::flow::Place { x, y },
                            size: crate::flow::SavedSize {
                                w: place("w").map(|w| w.max(crate::flow::MIN_SIZE.w)),
                                h: place("h").map(|h| h.max(crate::flow::MIN_SIZE.h)),
                            },
                        });
                    }
                }
            }
        }
        let mut by_id: Vec<(String, String)> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        let mut times: HashMap<String, u32> = HashMap::new();
        for (place, block) in wires
            .get("actions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let text = py_str(block);
            let Ok(mut node) = parse_element(&text) else {
                continue;
            };
            if let Some(aid) = node.attribute("id").filter(|a| !a.is_empty()) {
                let mut key = id_key(aid);
                let mut text = text;
                let seen = times.entry(key.clone()).or_default();
                *seen += 1;
                if at.contains_key(&key) {
                    // P1: a later box with a box's id is kept, under a fresh id.
                    key = fresh_box_id(&mut node, place, *seen);
                    text = et_tostring(&node);
                    plan.fresh_boxes
                        .push((key.clone(), crate::profile_model::box_name(&node)));
                }
                at.insert(key.clone(), by_id.len());
                by_id.push((key, text));
            }
        }
        // The boxes the inputs reach, through the one list of ids (RF-5).
        let mut reach: HashSet<String> = HashSet::new();
        let mut pending: Vec<String> = plan.inputs.iter().flat_map(|b| ids_in(b)).collect();
        // A box given a fresh id is reached by nothing: it is kept, with what it reaches (P1).
        pending.extend(plan.fresh_boxes.iter().map(|(key, _)| key.clone()));
        while let Some(aid) = pending.pop() {
            if reach.contains(&aid) {
                continue;
            }
            let Some((_, block)) = at.get(&aid).map(|n| &by_id[*n]) else {
                continue;
            };
            reach.insert(aid);
            pending.extend(ids_in(block));
        }
        plan.actions = by_id
            .into_iter()
            .filter(|(aid, _)| reach.contains(aid))
            .map(|(_, block)| block)
            .collect();
        // P1's count: only the boxes the import brings (the lead's W3c).
        plan.file_boxes = plan.actions.len();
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
    /// the pack's. Returns the notes, what Restore Import needs and the ids the profile already
    /// had that the pack's boxes, starts and connections were given new ones for (08 S69, 04 S72;
    /// [`ProfileModel::add_inputs`]). All or nothing: when a step fails, everything it made or
    /// replaced is put back as it was (08 S79).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_wires(
        &self,
        plan: &Plan,
        tree: &Tree,
        target_guid: &str,
        target_name: &str,
        moves: &RefMoves,
        (create_logical, keep_places): (bool, bool),
        profile: Option<&mut ProfileModel>,
    ) -> WiresDone {
        let not_done = |note: &str| WiresDone {
            notes: vec![note.to_owned()],
            ..WiresDone::default()
        };
        if plan.modes.is_empty() {
            return WiresDone::default();
        }
        if target_guid.is_empty() {
            return not_done("The actions weren't imported because this device has no device id.");
        }
        let Some(profile) = profile else {
            return not_done(
                "The actions weren't imported because no profile is open. Open a profile first if \
                 you want them.",
            );
        };
        let Some(uid) = parse_guid(target_guid) else {
            return not_done("The actions weren't imported because this device has no device id.");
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
            keep_places,
        };
        match self.wire_steps(&steps, profile, &mut undo) {
            Ok((notes, moved)) => WiresDone {
                notes,
                undo: Some(undo),
                moved,
            },
            Err(why) => {
                self.undo_wire_steps(profile, &undo);
                not_done(&not_written(&why))
            }
        }
    }

    /// Takes back wires [`Self::apply_wires`] wrote when a later step of the import fails: the
    /// steps' one way back, and the Logical Device's and OSC's files saved again when they changed.
    pub(super) fn take_wires_back(&self, profile: &mut ProfileModel, undo: &WiresUndo) {
        self.undo_wire_steps(profile, undo);
        if !undo.logical.is_empty() {
            let _ = self.world.logical_save();
        }
        if !undo.osc.is_empty() {
            let _ = self.world.osc_save();
        }
    }

    /// The one way back for every step of [`Self::wire_steps`] that fails.
    pub(super) fn undo_wire_steps(&self, profile: &mut ProfileModel, undo: &WiresUndo) {
        let _ = put_inputs_back(profile, &undo.uid, &undo.restore, &undo.added);
        profile.drop_kept_boxes(&undo.kept_boxes);
        if let Some(free) = &undo.free {
            profile.set_free_controls(free.clone());
        }
        if undo.remembered {
            profile.forget_device_name(&undo.uid);
        }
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
    /// as it did. Returns the notes and the ids moved.
    pub(super) fn wire_steps(
        &self,
        steps: &WireSteps<'_>,
        profile: &mut ProfileModel,
        undo: &mut WiresUndo,
    ) -> Result<(Vec<String>, MovedIds), String> {
        let plan = steps.plan;
        let target_name = steps.target_name;
        let uid = undo.uid.clone();
        let moved = moved_actions(plan, &uid, steps.moves);
        let mut later: Vec<String> = Vec::new();
        // The "Added" line, taken back when the Logical Device's file isn't saved (C3).
        let mut added_line: Option<String> = None;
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
            let line = format!("Added to the Logical Device: {}.", made_names.join(", "));
            later.push(line.clone());
            added_line = Some(line);
        } else if !plan.missing_logical.is_empty() {
            later.push(not_here_yet_line(plan));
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
        let (osc_inputs, osc_left) = self.resolve_osc_inputs(&plan.inputs);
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
        // The shared ones are in the profile as they are: only the others are added, and every
        // id of theirs the profile still has gets a new one (08 S69, 04 S72).
        let fresh: Vec<String> = moved
            .into_iter()
            .filter(|block| block_id(block).is_none_or(|id| !shared.contains(&id)))
            .collect();
        // The device's free control boxes in those modes are the file's (16 S63, S97): the old
        // ones go first, so the places that come land beside what stays.
        undo.free = Some(profile.document().free_controls.clone());
        profile.replace_free_controls_of(&uid, &plan.modes, &[]);
        // The places are the file's profile's world points: all the incoming items move as one
        // block onto the first free rows below everything here (16 S97; 08 S148, D-16-NO-BANDS),
        // except Make Active of the program's own backup, which puts them back where they were,
        // like a restore (question 36 a).
        let mut free = plan.free.clone();
        let (osc_inputs, fresh) = if steps.keep_places {
            (osc_inputs, fresh)
        } else {
            profile
                .place_arrivals(&osc_inputs, &fresh, &mut free)
                .map_err(|e| e.to_string())?
        };
        let added = profile
            .add_inputs(&uid, &osc_inputs, &fresh, &shared)
            .map_err(|e| e.to_string())?;
        // W1's one owner's line for what add_inputs mended (two starts with one id, a box with a
        // start's id, a repeated connection id): said in the report, once.
        let mended = added.fresh_line;
        // P1's boxes with new ids that nothing reaches: the load's one rule (F4) keeps them, in the
        // first mode's lane; one with a lane of its own keeps it (the lead's W3c).
        let (kept, kept_ids) = keep_fresh_boxes(profile, &plan.fresh_boxes, &added.moved);
        undo.kept_boxes = kept_ids;
        undo.added = added.keys;
        profile.replace_free_controls_of(&uid, &plan.modes, &free);
        if !profile
            .document()
            .devices
            .iter()
            .any(|d| d.device_id == uid)
        {
            profile.remember_device(&uid, target_name);
            undo.remembered = true;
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
        notes.extend(fresh_boxes_line(plan));
        notes.extend(mended);
        notes.extend(kept);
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
                // C3 ("the report says 'Added' only when it really is"): the file wasn't saved, so
                // nothing was added: the inputs made go back out (memory matches the file), and
                // the actions send to inputs that aren't here yet.
                for made in std::mem::take(&mut undo.logical) {
                    self.world.logical_remove(&made);
                }
                for note in &mut notes {
                    if added_line.as_ref() == Some(note) {
                        *note = not_here_yet_line(plan);
                    }
                }
                notes.push(e);
            }
        }
        if !undo.osc.is_empty() {
            if let Err(e) = self.world.osc_save() {
                notes.push(e);
            }
        }
        Ok((notes, added.moved))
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
    /// Make Active of an autosave: the places stay as saved (`Selection::keep_places`).
    keep_places: bool,
}

/// Each id the profile already had, as the pack writes it (made canonical), with the new one the
/// import gave it ([`ProfileModel::add_inputs`]).
pub(super) type MovedIds = Vec<(String, String)>;

/// What [`PackImport::apply_wires`] did: its notes, what Restore Import needs (None: nothing was
/// written), and the ids it moved.
#[derive(Default)]
pub(super) struct WiresDone {
    pub notes: Vec<String>,
    pub undo: Option<WiresUndo>,
    pub moved: MovedIds,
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

/// The plan's Logical Device inputs that aren't here (not made, or made and taken back when the
/// file wasn't saved): what their actions do until they are added.
fn not_here_yet_line(plan: &Plan) -> String {
    format!(
        "These actions send to Logical Device inputs that aren't here yet, so they do nothing \
         until you add those inputs: {}.",
        plan.missing_logical
            .iter()
            .map(|(k, n, _)| format!("{} {n}", capitalize(k)))
            .collect::<Vec<_>>()
            .join(", ")
    )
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

/// The id of an action block, as the import compares it ([`id_key`]).
pub(super) fn block_id(block: &str) -> Option<String> {
    let node = parse_element(block).ok()?;
    node.attribute("id").map(id_key)
}

/// The file's boxes that the device's `kept` inputs already reach and that are the same in the
/// profile, with every box after them: the import shares them, as the file does. One another
/// device reaches too is never shared: a change for one would change the other. Ids as
/// [`id_key`] gives them, found through the one list of ids ([`ids_in`]).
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
            .map(|id| id_key(id))
            .collect()
    };
    let (own, others) = (used_by(true), used_by(false));
    let mut in_file: HashSet<String> = HashSet::new();
    let mut shared: Vec<(String, &String)> = Vec::new();
    for block in blocks {
        let Ok(node) = parse_element(block) else {
            continue;
        };
        let Some(id) = node.attribute("id").map(id_key) else {
            continue;
        };
        // A box that only moved is the same box (16 S97): places aren't compared.
        let same = own.contains(&id)
            && !others.contains(&id)
            && profile.library().iter().any(|a| {
                a.attribute("id").is_some_and(|held| id_key(held) == id)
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
            ids_in(block)
                .iter()
                .all(|id| !in_file.contains(id) || ids.contains(id))
        });
        if shared.len() == before {
            return ids;
        }
    }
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

// ---- P1: boxes with one id ---------------------------------------------------------

/// P1 (the lead: "the same fresh-id rule as W1"): a box with the id of a box before it in the
/// file is given a fresh id, so both are kept (the first keeps the id; what reaches it reaches
/// that one). W1's one owner ([`crate::flow::fresh_duplicate_ids`]) leaves two boxes with one
/// id to each way in, so this is the import's. The fresh id is the owner's
/// ([`crate::flow::xml::repaired_id`]): from the id as read, the box's place among the file's actions
/// and which occurrence of the id it is, so the same file always gives the same ids. Returns it
/// as [`id_key`] gives it.
fn fresh_box_id(action: &mut Element, place: usize, occurrence: u32) -> String {
    let id = action.attribute("id").unwrap_or_default().to_owned();
    let fresh = crate::flow::xml::repaired_id("box", &id, &format!("box {place}"), occurrence);
    action.set_attribute("id", &fresh);
    id_key(&fresh)
}

/// The boxes [`fresh_box_id`] moved, as the profile holds them after `add_inputs` (which gave
/// any id the profile already had another, `moved`), handed to the load's one rule for boxes
/// nothing reaches ([`ProfileModel::keep_unreached_added_boxes`], W1's F4): one with no lane is
/// kept in the first mode's lane and named in the load's words; one with a lane of its own keeps
/// it, so nothing is moved silently. Returns that line (None when no box needed it) and the
/// boxes' ids as the profile holds them, for Restore Import (rv4-S1).
fn keep_fresh_boxes(
    profile: &mut ProfileModel,
    fresh: &[(String, String)],
    moved: &MovedIds,
) -> (Option<String>, Vec<String>) {
    if fresh.is_empty() {
        return (None, Vec::new());
    }
    let mut keys: HashSet<String> = fresh.iter().map(|(key, _)| key.clone()).collect();
    for (old, new) in moved {
        if keys.remove(&id_key(old)) {
            keys.insert(id_key(new));
        }
    }
    let ids: HashSet<String> = profile
        .library()
        .iter()
        .filter_map(|a| a.attribute("id"))
        .filter(|id| keys.contains(&id_key(id)))
        .map(str::to_owned)
        .collect();
    let line = profile
        .keep_unreached_added_boxes(&ids)
        .map(|warning| warning.text().to_owned());
    let mut ids: Vec<String> = ids.into_iter().collect();
    ids.sort();
    (line, ids)
}

/// The report's line for the boxes [`fresh_box_id`] moved, in the lead's shape (2026-12-24
/// follow-up): "M of the N actions from the file had the same id as others, so they were given
/// new ones: A, B."; for one, "1 of the 2 actions from the file had the same id as another, so
/// it was given a new one: Map to vJoy.". None when there were none.
fn fresh_boxes_line(plan: &Plan) -> Option<String> {
    let names: Vec<&str> = plan.fresh_boxes.iter().map(|(_, n)| n.as_str()).collect();
    let all = plan.file_boxes;
    match names.len() {
        0 => None,
        1 => Some(format!(
            "1 of the {all} actions from the file had the same id as another, so it was given a \
             new one: {}.",
            names[0]
        )),
        n => Some(format!(
            "{n} of the {all} actions from the file had the same id as others, so they were given \
             new ones: {}.",
            names.join(", ")
        )),
    }
}
