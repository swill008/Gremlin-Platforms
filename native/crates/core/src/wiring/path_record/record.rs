// SPDX-License-Identifier: GPL-3.0-only

//! What the record knows of the profile's boxes and starts ([`RecordBoxes`], built once with the
//! Run), and the record made from a run's steps: the bindings that did not run, the boxes' names,
//! where they send and the claim step (06 S196).

use std::collections::{HashMap, HashSet};

use super::{not_run_reason, BindingReason, ClaimStep, PathRecord, PathStep, Reason};
use crate::action_registry;
use crate::event::{normalize_guid, Event, InputId, InputKey, InputType};
use crate::flow::{BoxId, FlowGraph};
use crate::profile_xml::Profile;
use crate::wiring::callbacks::{monitor_action, CallbackKind};
use crate::wiring::observe::{BindingId, EventSeen};
use crate::wiring::runtime::Dispatch;

/// One box as the record names it.
#[derive(Clone, Debug)]
struct RecordBox {
    kind: String,
    name: String,
    /// Where it sends ("vJoy 1 button 3", "Xbox 1 a"), and whether that is an Xbox output.
    output: Option<(String, bool)>,
}

/// The profile's boxes and starts as the record reads them, built with the Run
/// ([`RecordBoxes::of`]): each box's kind, shown name and output; each binding's start; the boxes
/// the profile leaves out; and, per start, the boxes it runs while the profile is paused.
#[derive(Clone, Debug, Default)]
pub(in crate::wiring) struct RecordBoxes {
    graph: FlowGraph,
    boxes: HashMap<BoxId, RecordBox>,
    /// Each binding's start id.
    starts: HashMap<BindingId, BoxId>,
    /// Each box of a loop without a Wait box, with the shown names of that loop's boxes (16 S26).
    left_out: HashMap<BoxId, Vec<String>>,
    /// Per start, the boxes on its paths to a box that runs while paused (06 S36, 16 S40); a
    /// start with none is "not run: paused" while the profile is paused.
    paused_runs: HashMap<BoxId, HashSet<BoxId>>,
}

impl RecordBoxes {
    /// What the record needs of `profile`. A binding is named as the wiring names it: the
    /// device's id, the control's text, the mode, its place among the input's starts from 1.
    pub(in crate::wiring) fn of(profile: &Profile) -> Self {
        let graph = FlowGraph::of(profile);
        let mut boxes = HashMap::new();
        for element in &profile.library {
            let Some(id) = element.attribute("id") else {
                continue;
            };
            let action = monitor_action(element);
            let output = match (&action.vjoy, &action.xbox) {
                (Some((device, kind, input)), _) => {
                    Some((format!("vJoy {device} {} {input}", vjoy_kind(*kind)), false))
                }
                (None, Some((pad, target))) => Some((format!("Xbox {pad} {target}"), true)),
                (None, None) => None,
            };
            boxes.entry(id.to_owned()).or_insert_with(|| RecordBox {
                name: action_registry::shown_name(&action.tag),
                kind: action.tag,
                output,
            });
        }
        let mut starts = HashMap::new();
        for input in &profile.inputs {
            let Ok(input_type) = InputType::from_name(&input.input_type) else {
                continue;
            };
            let Ok(identifier) = InputId::parse(input_type, &input.input_id) else {
                continue;
            };
            for (binding, n) in input.bindings.iter().zip(1u32..) {
                let id = BindingId {
                    device: normalize_guid(&input.device_id),
                    control: super::control_text(input_type, identifier),
                    mode: input.mode.clone(),
                    n,
                };
                starts.entry(id).or_insert_with(|| binding.id.clone());
            }
        }
        let mut left_out = HashMap::new();
        for part in graph.loops_without_wait() {
            let names: Vec<String> = part
                .iter()
                .map(|id| boxes.get(id).map_or_else(|| id.clone(), |b| b.name.clone()))
                .collect();
            for id in part {
                left_out.insert(id, names.clone());
            }
        }
        let keeps_running = |id: &str| {
            graph
                .kind(id)
                .and_then(action_registry::get)
                .is_some_and(|d| d.runs_while_paused)
        };
        let paused_runs = starts
            .values()
            .map(|start| (start.clone(), graph.on_paths_to(start, &keeps_running)))
            .collect();
        Self {
            graph,
            boxes,
            starts,
            left_out,
            paused_runs,
        }
    }

    pub(super) fn graph(&self) -> &FlowGraph {
        &self.graph
    }

    /// The start of `binding`; none for a binding the profile does not have.
    pub(super) fn start_of(&self, binding: &BindingId) -> Option<&str> {
        self.starts.get(binding).map(String::as_str)
    }

    /// The boxes `binding` runs while the profile is paused (06 S36): empty when it runs none.
    pub(super) fn paused_runs(&self, binding: &BindingId) -> Option<&HashSet<BoxId>> {
        self.start_of(binding)
            .and_then(|start| self.paused_runs.get(start))
    }

    /// `binding` leads to a box that runs while the profile is paused.
    pub(super) fn runs_while_paused(&self, binding: &BindingId) -> bool {
        self.paused_runs(binding)
            .is_some_and(|boxes| !boxes.is_empty())
    }

    /// The kind of box `id` (its tag); "" for an id that is no box.
    pub(super) fn kind(&self, id: &str) -> String {
        self.boxes
            .get(id)
            .map(|b| b.kind.clone())
            .unwrap_or_default()
    }

    /// The shown name of box `id`; the id itself for an id that is no box.
    pub(super) fn name(&self, id: &str) -> String {
        self.boxes
            .get(id)
            .map_or_else(|| id.to_owned(), |b| b.name.clone())
    }

    /// The shown names of the loop without a Wait box that box `id` is on, if it is on one.
    pub(super) fn left_out(&self, id: &str) -> Option<&Vec<String>> {
        self.left_out.get(id)
    }

    /// The steps one binding noted, with what the engine doesn't note filled in: the binding's
    /// number, each box's kind and name, its count among the boxes this event ran (`earlier`,
    /// then these), and a box the profile leaves out stopped there (16 S26).
    pub(super) fn fill(
        &self,
        mut steps: Vec<PathStep>,
        binding: u32,
        earlier: &[PathStep],
    ) -> Vec<PathStep> {
        for i in 0..steps.len() {
            let runs = earlier
                .iter()
                .chain(&steps[..i])
                .filter(|s| s.box_id == steps[i].box_id)
                .count();
            let step = &mut steps[i];
            step.binding = binding;
            step.kind = self.kind(&step.box_id);
            step.name = self.name(&step.box_id);
            step.runs = u32::try_from(runs + 1).unwrap_or(u32::MAX);
            if step.stop.is_none() {
                if let Some(names) = self.left_out(&step.box_id) {
                    step.stop = Some(Reason::LeftOut {
                        boxes: names.clone(),
                    });
                }
            }
        }
        steps
    }
}

/// A vJoy output's kind from the Input Monitor's input-type number.
fn vjoy_kind(kind: i64) -> &'static str {
    match kind {
        2 => "axis",
        4 => "hat",
        _ => "button",
    }
}

impl Dispatch {
    /// An axis or hat used as a button whose value is outside its range now.
    pub(in crate::wiring) fn out_of_range(&self, cb: usize) -> bool {
        matches!(
            &self.callbacks[cb].kind,
            Some(CallbackKind::Virtual { button, .. }) if !button.is_down()
        )
    }

    /// Adds the bindings of `key` that did not run: the current mode's while paused that lead to
    /// no box that runs while paused, and every other mode's.
    pub(in crate::wiring) fn not_run(
        &self,
        key: &InputKey,
        mode: &str,
        out: &mut Vec<BindingReason>,
    ) {
        let listed = |out: &[BindingReason], cb: usize| {
            out.iter().any(|c| c.binding == self.binding_ids[cb])
        };
        let current = self
            .lookup
            .get(mode)
            .and_then(|table| table.get(key))
            .copied();
        if let Some(list) = current {
            for &cb in &self.lists[list] {
                if !listed(out, cb)
                    && !self.active
                    && !self.record_boxes.runs_while_paused(&self.binding_ids[cb])
                {
                    out.push(not_run_reason(self, cb, Reason::Paused));
                }
            }
        }
        let mut others: Vec<usize> = self
            .lookup
            .values()
            .filter_map(|table| table.get(key).copied())
            .filter(|list| Some(*list) != current)
            .flat_map(|list| self.lists[list].iter().copied())
            .collect();
        others.sort_unstable();
        others.dedup();
        for cb in others {
            if !listed(out, cb) {
                let why = Reason::AnotherMode {
                    mode: self.binding_ids[cb].mode.clone(),
                };
                out.push(not_run_reason(self, cb, why));
            }
        }
    }

    /// The record from the bindings' reasons and the boxes that ran: their shown names, where
    /// those that did not stop send, and the claim step (none when every output is an Xbox
    /// output).
    pub(in crate::wiring) fn record(
        &self,
        event: &Event,
        raw: f64,
        round: Option<u32>,
        bindings: Vec<BindingReason>,
        steps: Vec<PathStep>,
        steps_us: Vec<(String, u64)>,
    ) -> PathRecord {
        let mut outputs: Vec<String> = Vec::new();
        let (mut vjoy, mut xbox) = (false, false);
        for step in steps.iter().filter(|s| s.stop.is_none()) {
            let Some((output, is_xbox)) = self
                .record_boxes
                .boxes
                .get(&step.box_id)
                .and_then(|b| b.output.as_ref())
            else {
                continue;
            };
            if *is_xbox {
                xbox = true;
            } else {
                vjoy = true;
            }
            if !outputs.contains(output) {
                outputs.push(output.clone());
            }
        }
        let claim = if xbox && !vjoy {
            ClaimStep::NoClaimStep
        } else {
            ClaimStep::Free
        };
        PathRecord {
            device: event.device_guid.clone(),
            device_name: self.device_label(&event.device_guid),
            control: super::control_text(event.event_type, event.identifier),
            raw,
            claim,
            mode: event.mode.clone(),
            bindings,
            actions: steps.iter().map(|s| s.name.clone()).collect(),
            steps,
            round,
            outputs,
            steps_us,
        }
    }

    /// The profile's name for a device; its id when the profile lists none.
    pub(in crate::wiring) fn device_label(&self, device_guid: &str) -> String {
        self.device_names
            .get(device_guid)
            .cloned()
            .unwrap_or_else(|| device_guid.to_owned())
    }

    /// What the run observers hear of an event from a device; none for an event the wiring
    /// makes itself (virtual buttons) or one with no device control (the mouse).
    pub(in crate::wiring) fn seen(&self, event: &Event) -> Option<EventSeen> {
        let kind = match event.event_type {
            InputType::JoystickAxis => "axis",
            InputType::JoystickButton | InputType::Keyboard => "button",
            InputType::JoystickHat => "hat",
            InputType::Mouse | InputType::VirtualButton | InputType::Invalid => return None,
        };
        Some(EventSeen {
            t_ms: u64::try_from(self.run_scope.clock().monotonic().as_millis()).unwrap_or(u64::MAX),
            device: event.device_guid.clone(),
            device_name: self.device_label(&event.device_guid),
            kind: kind.to_owned(),
            index: super::line::control_number(event.identifier),
            value: super::raw_of(event.value),
            keyboard: event.event_type == InputType::Keyboard,
        })
    }
}
