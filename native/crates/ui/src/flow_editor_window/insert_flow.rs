// SPDX-License-Identifier: GPL-3.0-only

//! The editor's insert of an Action Library flow (16 S189-S199, S202-S204; 13 S164, S172,
//! S176, S177; contract D 3.6): the item named by its key or its shown name, where it lands
//! (`InsertAt`), the S190 refusal, the plan (`plan_flow`) and the box **Before you insert
//! "<name>"** when a choice is needed (S194), its choices, and the insert as one step
//! "Insert <name>" (S198) through the core's `copy_for_insert` and `insert_flow`. A Plain action
//! keeps the stage 1 path in `edits.rs` (S194: it never opens the box). Also the Setup tree's
//! connection onto a box (`from_setup`, S204, 13 S172).
//!
//! What the program has (the store, this PC's facts) comes from the installed
//! [`FlowInsertWorld`], asked before the profile's lock (R7). Every text is made here or in the
//! core; QML only lays the box out.

use std::collections::BTreeMap;

use gremlin_core::action_library::SavedFlow;
use gremlin_core::event::InputType;
use gremlin_core::flow::{FlowGraph, Lane, OUT};
use gremlin_core::flow_insert::outside::MadeOutside;
use gremlin_core::flow_insert::plan::{plan_flow, FlowPlan};
use gremlin_core::flow_insert::plan_facts::PlanFacts;
use gremlin_core::flow_insert::{InsertAt, InsertChoices};
use gremlin_core::profile_model::{box_name, normalize_uuid, InputKey, Refusal, StepKind};
use serde_json::{json, Value};

use super::chart::{type_words, Names};
use super::edits::{offered, Target};
use super::library_panel::doesnt_fit;
use super::setup::{control_label, parse_control};
use super::{FlowEditor, Out};
use crate::action_library_window::rows::{lookup, Lookup, RowKey};

/// W1: an answer to the box's actions with no box open.
pub const NO_BOX: &str = "No Before you insert box is open.";

/// An insert waiting for the box's answer (contract D 3.6, `PendingInsert`).
#[derive(Clone, Debug)]
pub struct PendingInsert {
    pub flow: SavedFlow,
    pub at: InsertAt,
    /// The control it connects to as the editor shows it ("Button 4"), "" when none.
    pub control: String,
    pub facts: PlanFacts,
    pub choices: InsertChoices,
    pub plan: FlowPlan,
    /// The open profile's model it was planned on (05 S30: another profile closes it).
    pub profile: u64,
    /// The last refusal of **Insert**, shown in the box ("" for none).
    pub refused: String,
}

/// What an item argument names (13 S176, S124).
pub(super) enum Named {
    Plain(&'static str),
    Flow(Box<SavedFlow>),
}

fn refused(sentence: &str) -> String {
    json!({"refused": sentence}).to_string()
}

fn error(sentence: &str, code: &str) -> String {
    json!({"error": sentence, "code": code}).to_string()
}

/// `sendTo` (D-Q8 a): "vJoy 4=vJoy 1", several joined by commas.
fn send_to_pairs(text: &str) -> Option<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for pair in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (from, to) = pair.split_once('=')?;
        let (from, to) = (from.trim(), to.trim());
        if from.is_empty() || to.is_empty() {
            return None;
        }
        out.insert(from.to_owned(), to.to_owned());
    }
    Some(out)
}

impl FlowEditor {
    /// The item `item` names: a key in its one text form (`plain:<tag>`, `builtIn:<n>`,
    /// `file:<file name>`) or a shown name exactly one row has (B's one lookup); a name that
    /// names nothing is `not_found` (D17) and one several rows share is `bad_args` (D18).
    pub(super) fn named_item(&self, item: &str) -> Result<Named, String> {
        let items = self
            .insert_world
            .as_ref()
            .and_then(|w| w.library())
            .map(|store| store.items())
            .unwrap_or_default();
        match lookup(item, &offered(None), &items) {
            Lookup::One(RowKey::Plain(tag)) => Ok(Named::Plain(tag)),
            Lookup::One(RowKey::Item(key)) => items
                .into_iter()
                .find(|i| i.key == key)
                .map(|i| Named::Flow(Box::new(i.flow)))
                .ok_or_else(|| {
                    error(
                        &format!("Nothing in the Action Library is called {item}."),
                        "not_found",
                    )
                }),
            Lookup::Missing(sentence) => Err(error(&sentence, "not_found")),
            Lookup::Several(sentence) => Err(error(&sentence, "bad_args")),
        }
    }

    /// Where a flow lands (contract D 3.1; D-Q5 a, detail 3.10 b and i): onto a control's box
    /// it connects to that control; onto another box, or on empty chart, it lands in the band
    /// under the point (with no point, the lane of the box, else the status bar's mode); with
    /// no point and one control shown, it connects to that control; else the current mode's
    /// lane.
    fn insert_at(&mut self, x: i32, y: i32, onto: &str) -> Result<InsertAt, Refusal> {
        if !onto.is_empty() {
            let known = self.known();
            let found = self.read(|m| {
                let doc = m.document().clone();
                let names = Names::new(&doc, known.facts());
                if let Some((input, _)) = names.start(onto) {
                    return Some(Ok(InputKey::of(input)));
                }
                doc.action(onto).map(|_| {
                    Err(FlowGraph::of(&doc)
                        .lane(onto)
                        .map(|l| l.mode.clone())
                        .unwrap_or_default())
                })
            });
            match found.flatten() {
                Some(Ok(key)) => return Ok(InsertAt::Control { key }),
                Some(Err(mode)) if x < 0 || y < 0 => {
                    let mode = if mode.is_empty() {
                        self.status_mode(&self.env.run_state())
                    } else {
                        mode
                    };
                    return Ok(InsertAt::Lane {
                        lane: Lane {
                            mode,
                            binding: None,
                        },
                    });
                }
                Some(Err(_)) => {}
                None => return Err(Refusal(format!("No box is named {onto}."))),
            }
        }
        Ok(match self.target(x, y, None, "")? {
            Target::Control { key } => InsertAt::Control { key },
            Target::Lane {
                lane,
                place: Some(place),
            } => InsertAt::Chart { lane, place },
            Target::Lane { lane, place: None } => InsertAt::Lane { lane },
            Target::After { from, .. } => {
                return Err(Refusal(format!("No box is named {from}.")));
            }
        })
    }

    /// What the control passes (its first binding's Treat as, else its type) and its shown
    /// name, for a connected insert.
    fn control_of(&self, key: &InputKey) -> (InputType, String) {
        let known = self.known();
        let input = self
            .read(|m| m.starts_of(key).first().and_then(|s| m.input_type_of(s)))
            .flatten()
            .unwrap_or(key.input_type);
        let label = control_label(known.facts(), &key.device_id, key.input_type, key.input_id);
        (input, label)
    }

    /// 16 S190 for a flow: "<name> doesn't fit <control>: it takes <a button / an axis / a
    /// hat>." when open end 1's box (every open end's) doesn't take what the control passes.
    fn flow_fit_problem(&self, flow: &SavedFlow, at: &InsertAt) -> Option<String> {
        let InsertAt::Control { key } = at else {
            return None;
        };
        let (input, control) = self.control_of(key);
        if flow.fits(input) {
            return None;
        }
        let mut takes: Vec<&str> = Vec::new();
        for t in flow.fits_inputs() {
            let words = type_words(t);
            if !takes.contains(&words) {
                takes.push(words);
            }
        }
        // A flow that fits no control: the core refuses it with the connection check's words.
        (!takes.is_empty()).then(|| {
            format!(
                "{} doesn't fit {control}: it takes {}.",
                flow.name,
                takes.join(" or ")
            )
        })
    }

    /// The plan again with the pending choices (Copy re-plans the same way on a new pick).
    fn replan(&self, pending: &mut PendingInsert) {
        let planned = self.read(|m| {
            plan_flow(
                &pending.flow,
                m,
                &pending.facts,
                &pending.at,
                &pending.choices,
            )
        });
        if let Some(mut plan) = planned {
            if !pending.control.is_empty() {
                plan.control.clone_from(&pending.control);
            }
            pending.plan = plan;
        }
    }

    /// The box's model (`FlowPlan::before_json`) with the last refusal of **Insert**.
    /// `create` holds what each Create box shows selected, as the box lists it (an OSC target
    /// by its listed name, the plan's `addsOsc.targets`).
    fn before_of(pending: &PendingInsert) -> String {
        let mut json = pending.plan.before_json();
        json["refused"] = json!(pending.refused);
        let choices = &pending.choices;
        let targets: Vec<String> = pending
            .plan
            .osc_targets
            .iter()
            .filter_map(|row| {
                let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or_default();
                let id = text("id");
                choices.make_osc_targets.iter().any(|m| m == id).then(|| {
                    let name = text("name");
                    if name.trim().is_empty() { id } else { name }.to_owned()
                })
            })
            .collect();
        json["create"] = json!({
            "modes": choices.make_modes,
            "logical": choices.make_logical,
            "oscInputs": choices.make_osc_inputs,
            "oscTargets": targets,
        });
        json.to_string()
    }

    /// `flowEditor.flow.insert` for an item that is not a Plain action (13 S177; 16 S189,
    /// S202, S203): `{"box", "boxes"}` when inserted; `{"asked": "Before you insert
    /// \"<name>\""}` when the box opened (S194); `{"refused"}` (S190, S199); `{"error",
    /// "code"}` for a name that names nothing or several. `send_to` and `create` are the API's
    /// answers to the box (D-Q8 a): given, nothing is asked.
    pub fn insert_library_item(
        &mut self,
        item: &str,
        x: i32,
        y: i32,
        onto: &str,
        send_to: Option<&str>,
        create: Option<bool>,
    ) -> String {
        // Detail 3.10 d: while the box is open another insert answers the open box again.
        if let Some(open) = &self.before {
            let json = Self::before_of(open);
            let title = open.plan.title();
            self.out.push(Out::InsertBefore(json));
            return json!({"asked": title}).to_string();
        }
        let flow = match self.named_item(item) {
            Ok(Named::Flow(flow)) => *flow,
            Ok(Named::Plain(tag)) => return self.insert_plain(tag, x, y, onto),
            Err(answer) => {
                if let Ok(v) = serde_json::from_str::<Value>(&answer) {
                    self.refuse(v["error"].as_str().unwrap_or_default().to_owned());
                }
                return answer;
            }
        };
        if self.env.run_state().running {
            // 16 S199: refused with no new text.
            return refused(&self.refuse(Refusal::running().0));
        }
        let pairs = match send_to.map(send_to_pairs) {
            Some(None) => {
                let sentence = "sendTo takes pairs like vJoy 4=vJoy 1, joined by commas.";
                self.refuse(sentence.to_owned());
                return error(sentence, "bad_args");
            }
            Some(Some(pairs)) => Some(pairs),
            None => None,
        };
        let at = match self.insert_at(x, y, onto) {
            Ok(at) => at,
            Err(r) => return refused(&self.refuse(r.0)),
        };
        if let Some(sentence) = self.flow_fit_problem(&flow, &at) {
            return refused(&self.refuse(sentence));
        }
        let facts = self
            .insert_world
            .as_ref()
            .map(|w| w.facts(&flow))
            .unwrap_or_default();
        let control = match &at {
            InsertAt::Control { key } => self.control_of(key).1,
            _ => String::new(),
        };
        let mut pending = PendingInsert {
            flow,
            at,
            control,
            facts,
            choices: InsertChoices::default(),
            plan: FlowPlan::default(),
            profile: self.read(|m| m.id()).unwrap_or_default(),
            refused: String::new(),
        };
        self.replan(&mut pending);
        // S196, S197: every Create selected at first; then the plan with those choices.
        pending.choices = pending.plan.first_choices();
        self.replan(&mut pending);
        let answered = pairs.is_some() || create.is_some();
        if pending.plan.needs_choice() && !answered {
            let json = Self::before_of(&pending);
            let title = pending.plan.title();
            self.before = Some(pending);
            self.out.push(Out::InsertBefore(json));
            self.refusal.clear();
            return json!({"asked": title}).to_string();
        }
        if let Some(pairs) = pairs {
            pending.choices.outputs = pairs;
        }
        if create == Some(false) {
            let outputs = std::mem::take(&mut pending.choices.outputs);
            pending.choices = InsertChoices {
                outputs,
                ..InsertChoices::default()
            };
        }
        self.replan(&mut pending);
        match self.run_insert(&pending) {
            Ok(answer) => answer,
            Err(sentence) => refused(&sentence),
        }
    }

    /// The insert itself (S191-S198): the modes chosen, the copy with the plan's OSC target
    /// moves and the drop's stick (Q3 a), the boxes in, all as one step "Insert <name>". The
    /// answer `{"box", "boxes"}`, or the refusal's sentence (nothing changed, no step).
    fn run_insert(&mut self, pending: &PendingInsert) -> Result<String, String> {
        if self.env.run_state().running {
            return Err(self.refuse(Refusal::running().0));
        }
        // D-OWNERS 3: what the Create boxes selected is made in memory first (before the lock),
        // and rides on the same step as its page part; a refused step takes it back.
        let world = self.insert_world.clone();
        let made = match &world {
            Some(world) => match world.make_outside(&pending.plan) {
                Ok(made) => made,
                Err(sentence) => return Err(self.refuse(sentence)),
            },
            None => MadeOutside::default(),
        };
        let page = world
            .as_ref()
            .and_then(|w| made.page_part().map(|part| (part, w.restore())));
        let label = format!("Insert {}", pending.flow.name);
        let result = self.edit_with_page(StepKind::Wiring, &label, page, |m| {
            m.make_modes_for_insert(&pending.choices.make_modes)?;
            let copied = m.copy_for_insert(
                &pending.flow,
                &pending.choices,
                &pending.plan.osc_target_moves,
                &pending.at,
            );
            m.insert_flow(copied, &pending.at)
        });
        match result {
            Ok(done) => Ok(json!({
                "box": done.boxes.first().cloned().unwrap_or_default(),
                "boxes": done.boxes,
            })
            .to_string()),
            Err(r) => {
                if let (Some(world), false) = (&world, made.is_empty()) {
                    world.take_back(&made);
                }
                Err(r.0)
            }
        }
    }

    /// The drop highlight's check for an item that is not a Plain action (16 S190, S200): ""
    /// when it can land on `onto` (a control's box) or on empty chart, else the sentence.
    /// Pure.
    pub fn check_library_item(&self, item: &str, onto: &str) -> String {
        let flow = match self.named_item(item) {
            Ok(Named::Flow(flow)) => flow,
            Ok(Named::Plain(_)) => return String::new(),
            Err(answer) => {
                return serde_json::from_str::<Value>(&answer)
                    .ok()
                    .and_then(|v| v["error"].as_str().map(str::to_owned))
                    .unwrap_or(answer);
            }
        };
        if self.env.run_state().running {
            return Refusal::running().0;
        }
        if onto.is_empty() {
            return String::new();
        }
        let known = self.known();
        let key = self
            .read(|m| {
                let doc = m.document().clone();
                let names = Names::new(&doc, known.facts());
                names.start(onto).map(|(input, _)| InputKey::of(input))
            })
            .flatten();
        match key {
            Some(key) => self
                .flow_fit_problem(&flow, &InsertAt::Control { key })
                .unwrap_or_default(),
            None => String::new(),
        }
    }

    // ---- the box Before you insert "<name>" (16 S194-S197; contract D 3.6, D-Q8 a) ---------

    /// The open box's model; "" when none.
    pub fn insert_before_json(&self) -> String {
        self.before
            .as_ref()
            .map(Self::before_of)
            .unwrap_or_default()
    }

    /// The box is open (QML greys the editor's insert drops meanwhile, detail 3.10 g).
    pub fn insert_open(&self) -> bool {
        self.before.is_some()
    }

    /// **Send them to** (S195): `output`'s actions go to `to` (the output itself leaves them as
    /// they are, red). The plan is made again (detail 3.10 g).
    pub fn insert_set_output(&mut self, output: &str, to: &str) -> String {
        let Some(mut pending) = self.before.take() else {
            return error(&self.refuse(NO_BOX.to_owned()), "not_found");
        };
        let row = pending.plan.outputs.iter().find(|o| o.name == output);
        let missing = match row {
            None => Some(output),
            Some(o) if o.name != to && !o.choices.iter().any(|c| c == to) => Some(to),
            Some(_) => None,
        };
        if let Some(what) = missing {
            let sentence = format!("The Before you insert box lists no {what}.");
            self.before = Some(pending);
            return error(&self.refuse(sentence), "not_found");
        }
        pending
            .choices
            .outputs
            .insert(output.to_owned(), to.to_owned());
        self.replan(&mut pending);
        self.reopen(pending)
    }

    /// A **Create** checkbox (S196, S197; 09 S200): `what` is a mode the flow tests, a Logical
    /// Device input ("Button 3"), an OSC input or an OSC target (its id or its name), as the
    /// box lists them.
    pub fn insert_set_create(&mut self, what: &str, on: bool) -> String {
        let Some(mut pending) = self.before.take() else {
            return error(&self.refuse(NO_BOX.to_owned()), "not_found");
        };
        let all = pending.plan.first_choices();
        let target_id = pending
            .plan
            .osc_targets
            .iter()
            .find(|row| {
                let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or_default();
                text("id") == what || text("name") == what
            })
            .and_then(|row| row.get("id").and_then(Value::as_str).map(str::to_owned));
        let choices = &mut pending.choices;
        let (list, entry) = if all.make_modes.iter().any(|m| m == what) {
            (&mut choices.make_modes, what.to_owned())
        } else if all.make_logical.iter().any(|m| m == what) {
            (&mut choices.make_logical, what.to_owned())
        } else if all.make_osc_inputs.iter().any(|m| m == what) {
            (&mut choices.make_osc_inputs, what.to_owned())
        } else if let Some(id) = target_id {
            (&mut choices.make_osc_targets, id)
        } else {
            self.before = Some(pending);
            let sentence = format!("The Before you insert box lists no {what}.");
            return error(&self.refuse(sentence), "not_found");
        };
        list.retain(|m| *m != entry);
        if on {
            list.push(entry);
        }
        self.replan(&mut pending);
        self.reopen(pending)
    }

    /// The box again with its new model.
    fn reopen(&mut self, pending: PendingInsert) -> String {
        self.out.push(Out::InsertBefore(Self::before_of(&pending)));
        self.before = Some(pending);
        self.refusal.clear();
        String::new()
    }

    /// **Insert** (S197): the insert with the box's choices; refused, the box stays open with
    /// the sentence.
    pub fn insert_ok(&mut self) -> String {
        let Some(mut pending) = self.before.take() else {
            return error(&self.refuse(NO_BOX.to_owned()), "not_found");
        };
        // Another window may have changed the profile since the box opened.
        self.replan(&mut pending);
        match self.run_insert(&pending) {
            Ok(answer) => {
                self.out.push(Out::CloseInsertBefore);
                answer
            }
            Err(sentence) => {
                pending.refused.clone_from(&sentence);
                self.out.push(Out::InsertBefore(Self::before_of(&pending)));
                self.before = Some(pending);
                refused(&sentence)
            }
        }
    }

    /// **Cancel** (S197): nothing changes.
    pub fn insert_cancel(&mut self) -> String {
        if self.before.take().is_none() {
            return error(&self.refuse(NO_BOX.to_owned()), "not_found");
        }
        self.out.push(Out::CloseInsertBefore);
        String::new()
    }

    /// The box closes as Cancel does (a Run starts, another profile is loaded: detail 3.10 f).
    pub(super) fn cancel_insert_quietly(&mut self) {
        if self.before.take().is_some() {
            self.out.push(Out::CloseInsertBefore);
        }
    }

    /// The model the open box was planned on, if one is open.
    pub(super) fn insert_profile(&self) -> Option<u64> {
        self.before.as_ref().map(|p| p.profile)
    }

    // ---- the Setup tree onto a box (16 S204; 13 S172) ---------------------------------------

    /// `flowEditor.connection.fromSetup {device, control, target}`: the control's first binding
    /// (made when there is none) in the mode of `target`'s lane is connected to `target`, as one
    /// step "Connect <control> to <box>" (D15). Refused with S190's sentence when the box
    /// doesn't take what the control passes, else with the connection check's (13 S173).
    pub fn from_setup(&mut self, device: &str, control: &str, target: &str) -> String {
        let Some((kind, id)) = parse_control(control) else {
            return refused(&self.refuse(format!("No control {control}.")));
        };
        if self.env.run_state().running {
            return refused(&self.refuse(Refusal::running().0));
        }
        let found = self
            .read(|m| {
                let doc = m.document();
                let action = doc.action(target)?;
                let graph = FlowGraph::of(doc);
                let mode = graph.lane(target).map(|l| l.mode.clone()).or_else(|| {
                    graph
                        .starts_reaching(target)
                        .into_iter()
                        .next()
                        .map(|s| s.mode)
                });
                Some((
                    action.attribute("type").unwrap_or_default().to_owned(),
                    box_name(action),
                    mode,
                ))
            })
            .flatten();
        let Some((tag, name, mode)) = found else {
            return refused(&self.refuse(format!("No box is named {target}.")));
        };
        let mode = mode.unwrap_or_else(|| self.status_mode(&self.env.run_state()));
        let key = InputKey::new(&normalize_uuid(device), kind, id, &mode);
        let (input, label) = self.control_of(&key);
        if let Some(sentence) = doesnt_fit(&tag, &label, input) {
            return refused(&self.refuse(sentence));
        }
        let step = format!("Connect {label} to {name}");
        let result = self.edit(StepKind::Wiring, &step, |m| {
            let start = match m.starts_of(&key).first() {
                Some(start) => start.clone(),
                None => m.add_start(&key, kind)?,
            };
            m.connect(&start, OUT, target).map(|_| ())
        });
        match result {
            Ok(()) => String::new(),
            Err(r) => refused(&r.0),
        }
    }

    /// The drop highlight's check for a Setup control over a box (16 S204, S200): "" or the
    /// sentence. Pure.
    pub fn check_from_setup(&self, device: &str, control: &str, target: &str) -> String {
        let Some((kind, id)) = parse_control(control) else {
            return format!("No control {control}.");
        };
        if self.env.run_state().running {
            return Refusal::running().0;
        }
        let found = self
            .read(|m| {
                let doc = m.document();
                let action = doc.action(target)?;
                let graph = FlowGraph::of(doc);
                let mode = graph.lane(target).map(|l| l.mode.clone());
                Some((
                    action.attribute("type").unwrap_or_default().to_owned(),
                    mode,
                ))
            })
            .flatten();
        let Some((tag, mode)) = found else {
            return format!("No box is named {target}.");
        };
        let mode = mode.unwrap_or_else(|| self.status_mode(&self.env.run_state()));
        let key = InputKey::new(&normalize_uuid(device), kind, id, &mode);
        let (input, label) = self.control_of(&key);
        doesnt_fit(&tag, &label, input).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
