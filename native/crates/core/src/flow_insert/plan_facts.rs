// SPDX-License-Identifier: GPL-3.0-only

//! What this PC and the program have for a flow's boxes, read before the profile's lock (R7):
//! the vJoys, the Xbox pads' driver, and for each Logical Device input, OSC input, OSC target,
//! sound and other device the boxes name, whether it is here (16 S194-S197, 08 S149, 09 S200).
//! The plan ([`super::plan::plan_flow`]) and the red marks ([`super::lacks::lacks`]) read it
//! inside the model's read and never touch the program's files themselves.
//!
//! The Logical Device, OSC and other-device lines come from the Device Pack's own builders
//! (`device_pack::plan_lines`, D-Q1 a), so a flow and a pack say the same things.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::action_library::{FlowOscTarget, OscInputRow, SavedFlow};
use crate::device_pack::plan_lines;
use crate::device_pack::{base_name, named, Facts, PackStore, PackWorld, Selection};
use crate::file_refs::shown;
use crate::library_copy::{vjoy_sends, MissingLogical};
use crate::pack_refs::{refs_of, PackRef};
use crate::profile_model::actions::et_tostring;
use crate::profile_model::Controls;
use crate::profile_xml::{parse_element, Element};

/// A row of OSC's file (an input or a target), as the Device Pack reads it.
pub type Doc = Map<String, Value>;

/// The vJoy numbers a profile can send to (`library_copy`'s range).
const VJOYS: std::ops::RangeInclusive<i64> = 1..=16;

/// What this PC and the program have for one set of boxes (contract D 3.5).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanFacts {
    /// This PC's vJoys, as `library_copy::output_uses` reads them (`vjoy_exists`).
    pub vjoys: Vec<i64>,
    /// Why the Xbox pads can't be used ("" when their driver works: every pad is here).
    pub xbox_problem: String,
    /// The controls each vJoy here has (a vJoy missing here: not known).
    pub vjoy_controls: BTreeMap<i64, Controls>,
    /// The Logical Device inputs the boxes name that aren't here (`plan_lines::missing_logical`).
    pub missing_logical: Vec<MissingLogical>,
    /// The OSC inputs the boxes name that OSC's file lacks (`plan_lines::missing_osc`).
    pub osc_missing: Vec<Doc>,
    /// OSC's targets, {id, name, host, port} each.
    pub osc_targets_here: Vec<Doc>,
    /// Each target the boxes name that is here under another id, by its name: the boxes' id ->
    /// the id here (09 S200; `plan_lines::plan_osc_targets`).
    pub osc_target_moves: BTreeMap<String, String>,
    /// The targets the boxes name that aren't here, made from the flow's own rows (D-Q9 a):
    /// what **Create** adds.
    pub osc_targets_new: Vec<Doc>,
    /// The targets the boxes name that are neither here nor in the flow's rows, by name: the
    /// ones the flow can't bring.
    pub osc_targets_lost: Vec<String>,
    /// The sounds the boxes name that aren't on this PC, as the boxes name them.
    pub sounds_missing: Vec<String>,
    /// The other sticks the boxes name: (id, the name this PC knows it by, else its id).
    pub other_devices: Vec<(String, String)>,
}

impl PlanFacts {
    /// The facts for a flow's boxes, with its own OSC target rows (D-Q9 a) and OSC input rows
    /// (the lead, 2026-12-24: a missing OSC input comes with the file's row, its address and
    /// settings, for its Create).
    pub fn gather(flow: &SavedFlow, world: &dyn PackWorld, store: &dyn PackStore) -> PlanFacts {
        PlanFacts::gather_rows(
            &flow.boxes,
            &flow.osc_targets,
            &flow.osc_inputs,
            world,
            store,
        )
    }

    /// The facts for any boxes (the chart's, for its red marks): `rows` are the OSC targets a
    /// Create could make (none for boxes already in the profile, nor OSC input rows).
    pub fn gather_boxes(
        boxes: &[Element],
        rows: &[FlowOscTarget],
        world: &dyn PackWorld,
        store: &dyn PackStore,
    ) -> PlanFacts {
        PlanFacts::gather_rows(boxes, rows, &[], world, store)
    }

    /// Both: `inputs` go to `missing_osc` as a Device Pack's `osc` rows do.
    fn gather_rows(
        boxes: &[Element],
        rows: &[FlowOscTarget],
        inputs: &[OscInputRow],
        world: &dyn PackWorld,
        store: &dyn PackStore,
    ) -> PlanFacts {
        let blocks: Vec<String> = boxes.iter().map(et_tostring).collect();
        let rows = Value::Array(rows.iter().map(|t| Value::Object(row_of(t))).collect());
        let inputs = Value::Array(inputs.iter().cloned().map(Value::Object).collect());
        let mut facts = PlanFacts {
            vjoys: VJOYS.filter(|n| world.vjoy_exists(*n)).collect(),
            xbox_problem: world.xbox_driver_problem().0,
            vjoy_controls: VJOYS
                .filter_map(|n| Some((n, plan_lines::vjoy_controls(store, world, n)?)))
                .collect(),
            missing_logical: plan_lines::missing_logical(world, &blocks),
            osc_missing: plan_lines::missing_osc(world, &[], &blocks, Some(&inputs)),
            osc_targets_here: world.osc_targets(),
            ..PlanFacts::default()
        };
        plan_lines::plan_osc_targets(
            world,
            &blocks,
            Some(&rows),
            &mut facts.osc_target_moves,
            &mut facts.osc_targets_new,
            &mut facts.osc_targets_lost,
        );
        let mut sticks: Vec<String> = Vec::new();
        for found in blocks.iter().flat_map(|block| refs_of(block)) {
            match found {
                PackRef::Sound(path) => {
                    let missing = !plan_lines::sound_here(store, world, &path);
                    if missing && !facts.sounds_missing.contains(&path) {
                        facts.sounds_missing.push(path);
                    }
                }
                PackRef::Stick(id) if !sticks.contains(&id) => sticks.push(id),
                _ => {}
            }
        }
        for id in sticks {
            let name = plan_lines::other_device_names(store, std::slice::from_ref(&id), "");
            let name = name.into_iter().next().unwrap_or_else(|| id.clone());
            facts.other_devices.push((id, name));
        }
        facts
    }

    /// The listed name of an OSC input row: its label, else its permanent id, else "<Type> <n>"
    /// (as the import's note names one, `not_here_notes`). The text the box lists and its
    /// Create choice names (`InsertChoices::make_osc_inputs`).
    pub fn osc_input_name(row: &Doc) -> String {
        let label = plan_lines::row_text(row, "label");
        if !label.trim().is_empty() {
            return label;
        }
        let uid = plan_lines::row_text(row, "uid");
        let kind = plan_lines::kind_word(&plan_lines::row_text(row, "type"));
        let number = row.get("id").and_then(Value::as_i64).unwrap_or(0);
        match (uid.trim().is_empty(), number) {
            (false, _) => uid,
            (true, n) => format!("{kind} {n}"),
        }
    }
}

/// A flow's OSC target as OSC's file holds one (`osc_targets`: id, name, host, port).
fn row_of(target: &FlowOscTarget) -> Doc {
    let mut row = Doc::new();
    row.insert("id".into(), target.id.clone().into());
    row.insert("name".into(), target.name.clone().into());
    row.insert("host".into(), target.host.clone().into());
    row.insert("port".into(), target.port.into());
    row
}

// ---- the flow's "does" lines (08 S149: the S132, S137 and S139 lines that apply) ----------

/// The links and the "does" lines of a flow's boxes, worded as the import's (`device_pack::Facts`):
/// programs and profiles with Link... (`keep_links` false: every one, 16 S197, S182), the keys it
/// types, the network addresses it sends to, the sounds it plays (" (not on this PC)" where this
/// PC lacks one) and the vJoy controls the vJoy here lacks. `blocks` are the boxes with their
/// outputs where they are put. `at`: the control the flow connects to, which the "where" texts
/// name (None: they name nothing). Whole-device lines (each mode's counts, map pictures, the
/// backup) are never made.
pub(crate) fn flow_facts(
    blocks: &[String],
    facts: &PlanFacts,
    at: Option<&plan_lines::LinkPlace>,
) -> Facts {
    let places: Vec<&plan_lines::LinkPlace> = at.into_iter().collect();
    let selection = Selection::default();
    let mut out = Facts::default();
    let mut typed = false;
    let mut addresses: Vec<String> = Vec::new();
    let mut played: Vec<String> = Vec::new();
    for found in blocks.iter().flat_map(|block| refs_of(block)) {
        match found {
            PackRef::Program { path, arguments } => {
                out.link("program", &path, &arguments, &places, &selection);
            }
            PackRef::Profile(path) => out.link("profile", &path, "", &places, &selection),
            PackRef::Keys => typed = true,
            PackRef::OscTarget { id, .. } => {
                if let Some(text) = address_of(facts, &id) {
                    push_new(&mut addresses, text);
                }
            }
            PackRef::Sound(path) => {
                let missing = if facts.sounds_missing.contains(&path) {
                    " (not on this PC)"
                } else {
                    ""
                };
                push_new(
                    &mut played,
                    format!("Plays a sound: {}{missing}", shown(&path)),
                );
            }
            _ => {}
        }
    }
    if typed {
        out.does.push(match at {
            Some(place) => format!("Types keys: {} in {}", place.label, place.mode),
            None => "Types keys".to_owned(),
        });
    }
    out.does.extend(addresses);
    out.does.extend(played);
    out.does.extend(missing_on_vjoy(blocks, facts));
    out
}

fn push_new(list: &mut Vec<String>, text: String) {
    if !list.contains(&text) {
        list.push(text);
    }
}

/// Where a Send OSC target sends once the flow is in: the target here (by its id, or the one
/// of the same name it is pointed at), else the one Create adds from the flow's row.
fn address_of(facts: &PlanFacts, id: &str) -> Option<String> {
    let id = facts.osc_target_moves.get(id).map_or(id, String::as_str);
    let row = facts
        .osc_targets_here
        .iter()
        .chain(&facts.osc_targets_new)
        .find(|row| plan_lines::row_text(row, "id") == id)?;
    let host = plan_lines::row_text(row, "host");
    let port = plan_lines::row_text(row, "port");
    Some(format!(
        "Sends to a network address: {host}, port {port} (Send OSC)"
    ))
}

/// The vJoy controls the boxes send to that the vJoy here doesn't have, as the import says
/// them. A vJoy that isn't here at all is the outputs' line, not this one.
fn missing_on_vjoy(blocks: &[String], facts: &PlanFacts) -> Vec<String> {
    let mut sends: BTreeMap<i64, BTreeSet<(usize, i64)>> = BTreeMap::new();
    for block in blocks {
        let Ok(node) = parse_element(block) else {
            continue;
        };
        for (vjoy, kind, number) in vjoy_sends(&node) {
            // Map to vJoy treats keys as buttons.
            let kind = match kind.trim().to_lowercase().as_str() {
                "button" | "key" => 0,
                "axis" => 1,
                "hat" => 2,
                _ => continue,
            };
            if number > 0 {
                sends.entry(vjoy).or_default().insert((kind, number));
            }
        }
    }
    let mut said = Vec::new();
    for (vjoy, controls) in sends {
        let Some(has) = facts.vjoy_controls.get(&vjoy) else {
            continue;
        };
        let missing: Vec<(&str, i64, String)> = controls
            .into_iter()
            .map(|(kind, number)| (["button", "axis", "hat"][kind], number))
            .filter(|(kind, number)| !has.get(*kind).is_some_and(|h| h.contains(number)))
            .map(|(kind, number)| (kind, number, base_name(kind, &number.to_string(), false)))
            .collect();
        if missing.is_empty() {
            continue;
        }
        let them = if missing.len() == 1 { "it" } else { "them" };
        said.push(format!(
            "vJoy {vjoy} here doesn't have {}. Actions that send to {them} do nothing.",
            named(&missing)
        ));
    }
    said
}
