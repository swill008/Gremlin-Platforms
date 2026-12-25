// SPDX-License-Identifier: GPL-3.0-only

//! The editor's insert of an Action Library flow (16 S189-S199, S202-S204; 13 S164, S172,
//! S176, S177; contract D 3.6): the item named by its key or its shown name, where it lands
//! (`InsertAt`), the S190 refusal, the plan (`plan_flow`) and its own picks (S194-S197: nothing
//! is asked), and the insert as one step "Insert <name>" (S198) through the core's
//! `copy_for_insert` and `insert_flow`. A Plain action keeps the stage 1 path in `edits.rs`.
//! Also the Setup tree's connection onto a box (`from_setup`, S204, 13 S172).
//!
//! What the program has (the store, this PC's facts) comes from the installed
//! [`FlowInsertWorld`], asked before the profile's lock (R7). Every text is made here or in the
//! core.

use std::collections::BTreeMap;

use gremlin_core::action_library::SavedFlow;
use gremlin_core::event::InputType;
use gremlin_core::flow::{FlowGraph, Lane, Place, OUT};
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
use super::FlowEditor;
use crate::action_library_window::rows::{lookup, Lookup, RowKey};

/// An insert being planned: the flow, where it lands, this PC's facts, the choices and the
/// plan made with them.
struct Planned {
    flow: SavedFlow,
    at: InsertAt,
    facts: PlanFacts,
    choices: InsertChoices,
    plan: FlowPlan,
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
    fn insert_at(&mut self, at: Option<Place>, onto: &str) -> Result<InsertAt, Refusal> {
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
                Some(Err(mode)) if at.is_none() => {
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
        Ok(match self.target(at, None, "")? {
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

    /// The plan again with the planned choices.
    fn replan(&self, planned: &mut Planned) {
        let plan = self.read(|m| {
            plan_flow(
                &planned.flow,
                m,
                &planned.facts,
                &planned.at,
                &planned.choices,
            )
        });
        if let Some(plan) = plan {
            planned.plan = plan;
        }
    }

    /// `flowEditor.flow.insert` for an item that is not a Plain action (13 S177; 16 S189,
    /// S194-S197, S202, S203): it goes in at once with the plan's own picks, nothing asked:
    /// `{"box", "boxes"}` when inserted; `{"refused"}` (S190, S199); `{"error", "code"}` for a
    /// name that names nothing or several. `send_to` and `create` are the API's own choices
    /// (D-Q8 a): `send_to` overrides the plan's pick for the outputs it names, `create` false
    /// makes nothing outside the profile and no mode.
    pub fn insert_library_item(
        &mut self,
        item: &str,
        at: Option<Place>,
        onto: &str,
        send_to: Option<&str>,
        create: Option<bool>,
    ) -> String {
        let flow = match self.named_item(item) {
            Ok(Named::Flow(flow)) => *flow,
            Ok(Named::Plain(tag)) => return self.insert_plain(tag, at, onto),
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
        let at = match self.insert_at(at, onto) {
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
        let mut planned = Planned {
            flow,
            at,
            facts,
            choices: InsertChoices::default(),
            plan: FlowPlan::default(),
        };
        self.replan(&mut planned);
        // S194-S197: the plan's own picks, nothing asked. Every Create selected (the modes the
        // flow tests, the Logical Device and OSC items it names), and each output this PC lacks
        // sent to the plan's pick (an unused vJoy here first); an output in use keeps the flow's
        // own vJoy.
        planned.choices = planned.plan.first_choices();
        self.replan(&mut planned);
        for output in &planned.plan.outputs {
            if output.to != output.name {
                planned
                    .choices
                    .outputs
                    .insert(output.name.clone(), output.to.clone());
            }
        }
        if let Some(pairs) = pairs {
            planned.choices.outputs.extend(pairs);
        }
        if create == Some(false) {
            let outputs = std::mem::take(&mut planned.choices.outputs);
            planned.choices = InsertChoices {
                outputs,
                ..InsertChoices::default()
            };
        }
        self.replan(&mut planned);
        match self.run_insert(&planned) {
            Ok(answer) => answer,
            Err(sentence) => refused(&sentence),
        }
    }

    /// The insert itself (S191-S198): the modes chosen, the copy with the plan's OSC target
    /// moves and the drop's stick (Q3 a), the boxes in, all as one step "Insert <name>". The
    /// answer `{"box", "boxes"}`, or the refusal's sentence (nothing changed, no step).
    fn run_insert(&mut self, planned: &Planned) -> Result<String, String> {
        if self.env.run_state().running {
            return Err(self.refuse(Refusal::running().0));
        }
        // D-OWNERS 3: what the Create boxes selected is made in memory first (before the lock),
        // and rides on the same step as its page part; a refused step takes it back.
        let world = self.insert_world.clone();
        let made = match &world {
            Some(world) => match world.make_outside(&planned.plan) {
                Ok(made) => made,
                Err(sentence) => return Err(self.refuse(sentence)),
            },
            None => MadeOutside::default(),
        };
        let page = world
            .as_ref()
            .and_then(|w| made.page_part().map(|part| (part, w.restore())));
        let label = format!("Insert {}", planned.flow.name);
        let result = self.edit_with_page(StepKind::Wiring, &label, page, |m| {
            m.make_modes_for_insert(&planned.choices.make_modes)?;
            let copied = m.copy_for_insert(
                &planned.flow,
                &planned.choices,
                &planned.plan.osc_target_moves,
                &planned.at,
            );
            m.insert_flow(copied, &planned.at)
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
