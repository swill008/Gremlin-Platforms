// SPDX-License-Identifier: GPL-3.0-only

//! What the record knows of the profile's boxes and starts ([`RecordBoxes`], built once with the
//! Run), and the record made from a run's steps: the bindings that did not run, the boxes' names,
//! where they send and the claim step (06 S196).

use std::collections::HashMap;

use super::{not_run_reason, BindingReason, ClaimStep, PathRecord, PathStep, Reason};
use crate::action_registry;
use crate::event::{Event, InputType};
use crate::flow::BoxId;
use crate::keys::KeyTables;
use crate::profile_xml::{Element, Profile};
use crate::wiring::callbacks::{action_property, monitor_action, CallbackKind, StartRun};
use crate::wiring::graph::LeftOut;
use crate::wiring::observe::EventSeen;
use crate::wiring::runtime::Dispatch;

/// One box as the record names it.
#[derive(Clone, Debug)]
struct RecordBox {
    kind: String,
    name: String,
    /// Where it sends ("vJoy 1 button 3", "Xbox 1 a", "Keyboard F24", "Mouse Left") and what
    /// kind of output that is.
    output: Option<(String, OutputKind)>,
}

/// What an output is, for the claim step: only vJoy outputs have claims.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputKind {
    VJoy,
    Xbox,
    /// Keys and the mouse: they have no claim of their own.
    Other,
}

/// Where a Map to Keyboard or Map to Mouse box sends: "Keyboard F24" (several keys joined by
/// "+"; a key only the layout knows is "key <scan code>") or "Mouse Left" / "Mouse motion".
/// Every other box sends nowhere the record names.
fn other_output(element: &Element, tag: &str, keys: &KeyTables) -> Option<(String, OutputKind)> {
    match tag {
        "map-to-keyboard" => {
            let names: Vec<String> = element
                .elements()
                .filter(|e| e.tag == "input")
                .map(|input| {
                    let scan = action_property(input, "scan-code")
                        .and_then(|t| t.trim().parse().ok())
                        .unwrap_or(0);
                    let extended = action_property(input, "is-extended")
                        .is_some_and(|t| t.trim().eq_ignore_ascii_case("true"));
                    keys.static_name(scan, extended)
                        .map_or_else(|| format!("key {scan}"), str::to_owned)
                })
                .collect();
            (!names.is_empty())
                .then(|| (format!("Keyboard {}", names.join("+")), OutputKind::Other))
        }
        "map-to-mouse" => {
            let what = if action_property(element, "mode").as_deref() == Some("Motion") {
                "motion".to_owned()
            } else {
                action_property(element, "button").unwrap_or_default()
            };
            Some((
                format!("Mouse {what}").trim_end().to_owned(),
                OutputKind::Other,
            ))
        }
        _ => None,
    }
}

/// The profile's boxes as the record reads them, built with the Run ([`RecordBoxes::of`]): each
/// box's kind, shown name and output, and the boxes the Run leaves out. The connections are the
/// Run's own (the engine's box table): the record walks no graph of its own.
#[derive(Clone, Debug, Default)]
pub(in crate::wiring) struct RecordBoxes {
    boxes: HashMap<BoxId, RecordBox>,
    /// Each box the Run leaves out, with the shown names of what is left out with it: the boxes
    /// of its loop without a Wait box (16 S26), or itself when it is unfinished (05 S99).
    left_out: HashMap<BoxId, Vec<String>>,
}

impl RecordBoxes {
    /// What the record needs of `profile`'s boxes, with the boxes the Run leaves out
    /// (`left_out`, the build's).
    pub(in crate::wiring) fn of(profile: &Profile, left_out: &[LeftOut]) -> Self {
        let mut boxes = HashMap::new();
        let keys = KeyTables::new();
        for element in &profile.library {
            let Some(id) = element.attribute("id") else {
                continue;
            };
            let action = monitor_action(element);
            let output = match (&action.vjoy, &action.xbox) {
                (Some((device, kind, input)), _) => Some((
                    format!("vJoy {device} {} {input}", vjoy_kind(*kind)),
                    OutputKind::VJoy,
                )),
                (None, Some((pad, target))) => {
                    Some((format!("Xbox {pad} {target}"), OutputKind::Xbox))
                }
                (None, None) => other_output(element, &action.tag, &keys),
            };
            boxes.entry(id.to_owned()).or_insert_with(|| RecordBox {
                name: action_registry::shown_name(&action.tag),
                kind: action.tag,
                output,
            });
        }
        let mut record = Self {
            boxes,
            left_out: HashMap::new(),
        };
        for part in left_out {
            let names: Vec<String> = part.boxes.iter().map(|id| record.name(id)).collect();
            for id in &part.boxes {
                record.left_out.insert(id.clone(), names.clone());
            }
        }
        record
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

    /// The shown names of what the Run leaves out with box `id`, if it leaves it out: its loop
    /// without a Wait box, or the box itself, unfinished.
    pub(super) fn left_out(&self, id: &str) -> Option<&Vec<String>> {
        self.left_out.get(id)
    }

    /// The steps one binding noted, with what the engine doesn't note filled in: the binding's
    /// number, each box's kind and name, its count among the boxes this event ran (`earlier`,
    /// then these), and a box the Run leaves out stopped there (16 S26, 05 S99).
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
            CallbackKind::Virtual { button, .. } if !button.is_down()
        )
    }

    /// Adds the bindings of `event`'s control that did not run: the current mode's that the
    /// pause lets nothing of reach (the walk a press gets, 16 S39, S40), and every other mode's.
    pub(in crate::wiring) fn not_run(&self, event: &Event, out: &mut Vec<BindingReason>) {
        let key = event.key();
        let listed = |out: &[BindingReason], cb: usize| {
            out.iter().any(|c| c.binding == self.binding_ids[cb])
        };
        let current = self
            .lookup
            .get(&event.mode)
            .and_then(|table| table.get(&key))
            .copied();
        if let Some(list) = current {
            for &cb in &self.lists[list] {
                if listed(out, cb) {
                    continue;
                }
                if let CallbackKind::Start(StartRun {
                    cut: Some(gate), ..
                }) = &self.callbacks[self.start_of(cb)].kind
                {
                    let why = Reason::GateDetached { gate: *gate };
                    out.push(not_run_reason(self, cb, why));
                } else if self.walk_for(cb, event).is_none() {
                    out.push(not_run_reason(self, cb, Reason::Paused));
                }
            }
        }
        let mut others: Vec<usize> = self
            .lookup
            .values()
            .filter_map(|table| table.get(&key).copied())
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
            let Some((output, kind)) = self
                .record_boxes
                .boxes
                .get(&step.box_id)
                .and_then(|b| b.output.as_ref())
            else {
                continue;
            };
            match kind {
                OutputKind::Xbox => xbox = true,
                OutputKind::VJoy => vjoy = true,
                OutputKind::Other => {}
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
