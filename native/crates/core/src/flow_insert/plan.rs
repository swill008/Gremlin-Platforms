// SPDX-License-Identifier: GPL-3.0-only

//! The plan before inserting a flow (16 S194-S197, 08 S149, 09 S200, 10 S69, S83; contract D
//! 3.5, D-Q1 a): what the flow's boxes need from this profile and this PC, whether the box
//! **Before you insert "<name>"** must open, and the box's model in the one shape
//! `LibraryBefore.qml` reads for Copy and Restore.
//!
//! From the flow's boxes only. The world's answers come in [`PlanFacts`], read before the
//! profile's lock; this module reads the model and the facts and changes nothing.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{json, Map, Value};

use crate::action_library::flow::stick_id;
use crate::action_library::SavedFlow;
use crate::action_registry::modes_named;
use crate::device_pack::plan_lines::{self, LinkPlace};
use crate::device_pack::{vjoy_number, Facts, NoWorld, OscIdent, PackWorld};
use crate::event::InputType;
use crate::library_copy::{output_uses, vjoy_sends, Before, Choices, MissingLogical, OutputUse};
use crate::pack_refs::{rewrite, RefMoves};
use crate::profile_model::actions::et_tostring;
use crate::profile_model::modes::same_mode_name;
use crate::profile_model::{InputKey, ProfileModel};
use crate::references::control_word;

use super::plan_facts::{flow_facts, Doc, PlanFacts};
use super::{InsertAt, InsertChoices, MADE_MODES_GO_UNDER};

/// What inserting a flow needs (contract D 3.5).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlowPlan {
    pub name: String,
    pub boxes: usize,
    /// The control it connects to ("Button 4"), "" when nothing is connected (the closing
    /// line, S197). The editor may put its own shown name here before [`FlowPlan::before_json`].
    pub control: String,
    /// `library_copy::OutputUse` with `in_use`: the outputs this PC lacks, and the outputs the
    /// profile already sends to (S195).
    pub outputs: Vec<OutputUse>,
    /// The modes a Condition tests that the profile lacks (S196). A Change Mode target the
    /// profile lacks is not listed (08 S149; 05 S93).
    pub tests_modes: Vec<String>,
    /// The mode a created mode goes under: "Default", or "" (made at the top) when the profile
    /// has no mode called Default (detail 3.10 e).
    pub under: String,
    pub missing_logical: Vec<MissingLogical>,
    /// The OSC inputs the boxes name that OSC's file lacks (09 S200).
    pub osc_inputs: Vec<Doc>,
    /// The OSC targets the boxes name that OSC's file lacks, from the flow's own rows (D-Q9 a):
    /// what Create adds.
    pub osc_targets: Vec<Doc>,
    /// The targets here under another id, by name: the boxes' id -> the id here (the copy
    /// points the boxes at them, as an import does).
    pub osc_target_moves: BTreeMap<String, String>,
    /// The targets the flow names and can't bring (no row of its own), by name.
    pub lost_osc_targets: Vec<String>,
    /// The other devices the boxes use, by name (the control's own device is not another one,
    /// nor, on a control, open end 1's stick, which the copy moves to it).
    pub other_devices: Vec<String>,
    /// The S132, S137 and S139 lines that apply, worded as Copy's.
    pub facts: Facts,
    /// The choices the plan was made with.
    pub choices: InsertChoices,
}

/// 08 S149, 16 S194: the plan for inserting `flow` at `at`, from the flow's boxes only. "In
/// use" counts every mode of the profile (D-Q11 b).
pub fn plan_flow(
    flow: &SavedFlow,
    model: &ProfileModel,
    facts: &PlanFacts,
    at: &InsertAt,
    choices: &InsertChoices,
) -> FlowPlan {
    let blocks: Vec<String> = flow.boxes.iter().map(et_tostring).collect();
    let key = match at {
        InsertAt::Control { key } => Some(key),
        InsertAt::Chart { .. } | InsertAt::Lane { .. } => None,
    };
    let control = key.map(control_name).unwrap_or_default();
    let place = key.map(|key| LinkPlace {
        mode: key.mode.clone(),
        kind: key.input_type.name(),
        number: key.input_id,
        label: control.clone(),
    });
    let outputs = outputs_of(flow, &blocks, model, facts, choices);
    let moved = moved_blocks(&blocks, &outputs);
    let own_device = key.map(|k| stick_id(&k.device_id));
    // On a stick's control the copy moves open end 1's stick to the control's (Q3 a, 08 S120):
    // no other device either. On empty chart, a lane, or a Keyboard, Logical Device, OSC or vJoy
    // control it keeps its id, so it stays listed (the copy's one rule, `drop_stick`).
    let moved_stick = model
        .drop_stick(at)
        .and(flow.stick.as_deref())
        .map(stick_id);
    FlowPlan {
        name: flow.name.clone(),
        boxes: flow.boxes.len(),
        control,
        tests_modes: tests_modes(flow, model),
        under: if model.mode_exists(MADE_MODES_GO_UNDER) {
            MADE_MODES_GO_UNDER.to_owned()
        } else {
            String::new()
        },
        missing_logical: facts.missing_logical.clone(),
        osc_inputs: facts.osc_missing.clone(),
        osc_targets: facts.osc_targets_new.clone(),
        osc_target_moves: facts.osc_target_moves.clone(),
        lost_osc_targets: facts.osc_targets_lost.clone(),
        other_devices: facts
            .other_devices
            .iter()
            .filter(|(id, _)| {
                let id = Some(stick_id(id));
                id != own_device && id != moved_stick
            })
            .map(|(_, name)| name.clone())
            .collect(),
        facts: flow_facts(&moved, facts, place.as_ref()),
        outputs,
        choices: choices.clone(),
    }
}

impl FlowPlan {
    /// S194: a vJoy this PC lacks, a tested mode the profile lacks, an output in use, a missing
    /// Logical Device input, OSC input or OSC target. Keys, addresses, sounds and programs
    /// alone never open the box (S197).
    pub fn needs_choice(&self) -> bool {
        let output = |o: &OutputUse| (is_vjoy(&o.name) && !o.here) || o.in_use > 0;
        self.outputs.iter().any(output)
            || !self.tests_modes.is_empty()
            || !self.missing_logical.is_empty()
            || !self.osc_inputs.is_empty()
            || !self.osc_targets.is_empty()
            || !self.lost_osc_targets.is_empty()
    }

    /// The choices the box starts with: every Create selected (S196 "selected at first";
    /// S197, 09 S200 the same Create as 08 S122), no output moved yet (each `to` is the plan's
    /// own pick). Each entry is the text the box lists for it.
    pub fn first_choices(&self) -> InsertChoices {
        InsertChoices {
            outputs: BTreeMap::new(),
            make_modes: self.tests_modes.clone(),
            make_logical: self.logical_names(),
            make_osc_inputs: self
                .osc_inputs
                .iter()
                .map(PlanFacts::osc_input_name)
                .collect(),
            make_osc_targets: self
                .osc_targets
                .iter()
                .map(|row| plan_lines::row_text(row, "id"))
                .collect(),
        }
    }

    /// The Before box's model: `library_copy::Before::json`'s keys (so `LibraryBefore.qml`
    /// reads one shape) plus `title`, `whose: "profile"`, `testsModes`, `lostOscTargets` and
    /// `closing` (contract D 3.5). `makesModes` stays empty: a flow's modes are `testsModes`.
    pub fn before_json(&self) -> Value {
        let before = Before {
            facts: self.facts.clone(),
            outputs: self.outputs.clone(),
            missing_logical: self.logical_names(),
            makes_modes: Vec::new(),
            osc_inputs: self
                .osc_inputs
                .iter()
                .map(PlanFacts::osc_input_name)
                .collect(),
            osc_targets: self
                .osc_targets
                .iter()
                .map(|row| {
                    let name = plan_lines::row_text(row, "name");
                    if name.trim().is_empty() {
                        plan_lines::row_text(row, "id")
                    } else {
                        name
                    }
                })
                .collect(),
            other_devices: self.other_devices.clone(),
            refused: String::new(),
        };
        let modes: Vec<Value> = self
            .tests_modes
            .iter()
            .map(|mode| {
                json!({"mode": mode, "create": self.choices.make_modes.contains(mode),
                       "under": self.under})
            })
            .collect();
        let mut map: Map<String, Value> = Map::new();
        map.insert("title".into(), json!(self.title()));
        map.insert("whose".into(), json!("profile"));
        map.extend(before.json());
        map.insert("testsModes".into(), modes.into());
        map.insert("lostOscTargets".into(), json!(self.lost_osc_targets));
        map.insert("closing".into(), json!(self.closing()));
        Value::Object(map)
    }

    /// "Before you insert "<name>"" (10 S69, 16 S194).
    pub fn title(&self) -> String {
        format!("Before you insert \"{}\"", self.name)
    }

    /// S197's last line, with n and the control filled in; with nothing connected it leaves
    /// "connected to <control>" out (detail 3.10 c).
    pub fn closing(&self) -> String {
        let boxes = match self.boxes {
            1 => "1 box".to_owned(),
            n => format!("{n} boxes"),
        };
        let connected = if self.control.is_empty() {
            ",".to_owned()
        } else {
            format!(", connected to {}", self.control)
        };
        format!(
            "Inserting only adds: copies of the flow's {boxes}{connected} where you dropped it. \
             Nothing in your profile is replaced. One Undo takes the whole insert back."
        )
    }

    /// "Button 3": the Logical Device inputs as the box lists them (Copy's words).
    fn logical_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for (kind, number, _) in &self.missing_logical {
            let name = logical_name(kind, *number);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }
}

/// How the Before box lists a missing Logical Device input, "Button 3" (the one rule: the box's rows, the
/// choices that name them, and the Create that reads them back).
pub(crate) fn logical_name(kind: &str, number: i64) -> String {
    format!("{} {number}", plan_lines::kind_word(kind))
}

/// The control as the box names it: "Button 4", "X Axis", "Hat 1" (keys by their number; the
/// editor may name them better, see [`FlowPlan::control`]).
fn control_name(key: &InputKey) -> String {
    control_word(
        &key.device_id,
        key.input_type.name(),
        &key.input_id.to_string(),
    )
}

fn is_vjoy(name: &str) -> bool {
    name.starts_with("vJoy ")
}

/// The outputs the flow sends to (S195): Copy's `output_uses` over the flow's boxes, then for
/// each vJoy how many actions of the profile, in any mode, already send to the same button,
/// axis or hat (`in_use`, D-Q11 b), and "Send them to" with the vJoys the profile and the flow
/// don't use first. An output in use keeps the flow's own vJoy, chosen first.
fn outputs_of(
    flow: &SavedFlow,
    blocks: &[String],
    model: &ProfileModel,
    facts: &PlanFacts,
    choices: &InsertChoices,
) -> Vec<OutputUse> {
    let copy_choices = Choices {
        outputs: choices.outputs.clone(),
        ..Choices::default()
    };
    let mut uses = output_uses(blocks, &copy_choices, &FactsWorld(facts));
    // What the profile sends to, in every mode: (vjoy, type, control) once per use.
    let profile: Vec<(i64, InputType, i64)> = model
        .mode_list()
        .iter()
        .flat_map(|mode| model.vjoy_outputs_used(&mode.name))
        .map(|u| (u.vjoy_id, u.input_type, u.input_id))
        .collect();
    let mut flow_sends: HashSet<(i64, InputType, i64)> = HashSet::new();
    for action in &flow.boxes {
        for (vjoy, kind, number) in vjoy_sends(action) {
            if vjoy <= 0 || number <= 0 || kind.trim().is_empty() {
                continue;
            }
            if let Ok(input_type) = InputType::from_name(&kind) {
                flow_sends.insert((vjoy, input_type, number));
            }
        }
    }
    let flow_vjoys: BTreeSet<i64> = uses
        .iter()
        .filter(|o| is_vjoy(&o.name))
        .map(|o| vjoy_number(&o.name))
        .collect();
    let used = |n: i64| flow_vjoys.contains(&n) || profile.iter().any(|(v, _, _)| *v == n);
    // This PC's vJoys, the unused ones first (S195 "those the profile doesn't use first").
    let mut on_offer: Vec<i64> = facts.vjoys.clone();
    on_offer.sort_by_key(|n| used(*n));
    let on_offer: Vec<String> = on_offer.iter().map(|n| format!("vJoy {n}")).collect();
    let mut given: Vec<String> = choices.outputs.values().cloned().collect();
    let actions_on: BTreeMap<String, usize> =
        uses.iter().map(|o| (o.name.clone(), o.actions)).collect();
    for output in uses.iter_mut().filter(|o| is_vjoy(&o.name)) {
        let number = vjoy_number(&output.name);
        output.in_use = profile
            .iter()
            .filter(|(v, t, c)| *v == number && flow_sends.contains(&(*v, *t, *c)))
            .count();
        let asks = !output.here || output.in_use > 0;
        if asks {
            output.choices.clone_from(&on_offer);
        }
        let chosen = choices.outputs.get(&output.name).cloned();
        output.to = match chosen {
            Some(to) => to,
            None if output.here => output.name.clone(),
            None => {
                let next = output.choices.iter().find(|o| !given.contains(o));
                let next = next.or(output.choices.first()).cloned();
                next.unwrap_or_else(|| output.name.clone())
            }
        };
        output.shared = if output.to == output.name {
            0
        } else {
            actions_on.get(&output.to).copied().unwrap_or_default()
        };
        given.push(output.to.clone());
    }
    uses
}

/// The boxes with their outputs where the plan puts them, as Copy says what they do there.
fn moved_blocks(blocks: &[String], outputs: &[OutputUse]) -> Vec<String> {
    let numbers = |word: &str| -> BTreeMap<i64, i64> {
        outputs
            .iter()
            .filter_map(|o| {
                let from = o.name.strip_prefix(word)?.trim().parse().ok()?;
                let to = o.to.strip_prefix(word)?.trim().parse().ok()?;
                Some((from, to))
            })
            .filter(|(from, to)| from != to)
            .collect()
    };
    let moves = RefMoves {
        vjoys: numbers("vJoy "),
        xboxes: numbers("Xbox "),
        ..RefMoves::default()
    };
    blocks.iter().map(|block| rewrite(block, &moves)).collect()
}

/// S196: the modes the flow's Condition boxes test that the profile lacks, each once, in box
/// order. The registry's `modes` hook also names a Change Mode's target, which is no reason
/// (08 S149; 05 S93), so only Condition boxes are read.
fn tests_modes(flow: &SavedFlow, model: &ProfileModel) -> Vec<String> {
    let mut missing: Vec<String> = Vec::new();
    for action in flow
        .boxes
        .iter()
        .filter(|a| a.attribute("type") == Some("condition"))
    {
        // Case-blind, as the profile's own mode check (review s2 finding 4).
        for mode in modes_named(action) {
            if !model.has_mode_like(&mode) && !missing.iter().any(|m| same_mode_name(m, &mode)) {
                missing.push(mode);
            }
        }
    }
    missing
}

/// The facts as the `PackWorld` Copy's `output_uses` reads (the vJoys and the pads' driver);
/// everything else is nothing here.
struct FactsWorld<'a>(&'a PlanFacts);

impl PackWorld for FactsWorld<'_> {
    fn logical_by_uid(&self, uid: &str) -> bool {
        NoWorld.logical_by_uid(uid)
    }
    fn logical_exists(&self, kind: InputType, number: i64) -> bool {
        NoWorld.logical_exists(kind, number)
    }
    fn logical_create(
        &self,
        kind: InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        NoWorld.logical_create(kind, number, uid)
    }
    fn logical_remove(&self, uid: &str) {
        NoWorld.logical_remove(uid);
    }
    fn logical_save(&self) -> Result<(), String> {
        NoWorld.logical_save()
    }
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        kind: InputType,
        number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        NoWorld.osc_resolve(uid, kind, number)
    }
    fn osc_create(&self, row: &Doc) -> Option<String> {
        NoWorld.osc_create(row)
    }
    fn osc_save(&self) -> Result<(), String> {
        NoWorld.osc_save()
    }
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
        NoWorld.logical_ident_of_uid(uid)
    }
    fn logical_delete(&self, kind: InputType, number: i64) {
        NoWorld.logical_delete(kind, number);
    }
    fn osc_row_of_uid(&self, uid: &str) -> Option<(OscIdent, String)> {
        NoWorld.osc_row_of_uid(uid)
    }
    fn osc_delete(&self, uid: &str) {
        NoWorld.osc_delete(uid);
    }
    fn osc_targets(&self) -> Vec<Doc> {
        self.0.osc_targets_here.clone()
    }
    fn osc_target_add(&self, target: &Doc) -> Result<(), String> {
        NoWorld.osc_target_add(target)
    }
    fn osc_target_remove(&self, id: &str) {
        NoWorld.osc_target_remove(id);
    }
    fn vjoy_driver_problem(&self) -> (String, String) {
        NoWorld.vjoy_driver_problem()
    }
    fn vjoy_exists(&self, number: i64) -> bool {
        self.0.vjoys.contains(&number)
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        (self.0.xbox_problem.clone(), String::new())
    }
    fn key_label(&self, ident: &str) -> String {
        NoWorld.key_label(ident)
    }
}
