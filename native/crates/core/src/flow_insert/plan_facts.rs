// SPDX-License-Identifier: GPL-3.0-only

//! What this PC and the program have for a flow's boxes, read before the profile's lock (R7):
//! the vJoys, the Xbox pads' driver, and for each Logical Device input, OSC input, OSC target,
//! sound and other device the boxes name, whether it is here (16 S194-S197, 08 S149, 09 S200).
//! The plan ([`super::plan::plan_flow`]) and the red marks ([`super::lacks::lacks`]) read it
//! inside the model's read and never touch the program's files themselves.
//!
//! The Logical Device, OSC and other-device lines come from the Device Pack's own builders
//! (`device_pack::plan_lines`, D-Q1 a), so a flow and a pack say the same things.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::action_library::{FlowOscTarget, OscInputRow, SavedFlow};
use crate::device_pack::plan_lines;
use crate::device_pack::{PackStore, PackWorld};
use crate::library_copy::MissingLogical;
use crate::pack_refs::{refs_of, PackRef};
use crate::profile_model::actions::et_tostring;
use crate::profile_xml::Element;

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
    /// The sounds the boxes name that aren't on this PC, as the boxes name them.
    pub sounds_missing: Vec<String>,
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
            missing_logical: plan_lines::missing_logical(world, &blocks),
            osc_missing: plan_lines::missing_osc(world, &[], &blocks, Some(&inputs)),
            osc_targets_here: world.osc_targets(),
            ..PlanFacts::default()
        };
        // The targets the flow can't bring (no row of its own) are no part of the plan.
        let mut lost: Vec<String> = Vec::new();
        plan_lines::plan_osc_targets(
            world,
            &blocks,
            Some(&rows),
            &mut facts.osc_target_moves,
            &mut facts.osc_targets_new,
            &mut lost,
        );
        for found in blocks.iter().flat_map(|block| refs_of(block)) {
            if let PackRef::Sound(path) = found {
                let missing = !plan_lines::sound_here(store, world, &path);
                if missing && !facts.sounds_missing.contains(&path) {
                    facts.sounds_missing.push(path);
                }
            }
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
