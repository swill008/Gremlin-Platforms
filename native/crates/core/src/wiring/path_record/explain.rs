// SPDX-License-Identifier: GPL-3.0-only

//! `binding.explain` (13 S147): the record of one control at one value from the boxes' state now,
//! running nothing. Each binding's boxes are walked from its start as a press would go: each box
//! says what it would do ([`Explain`]: pass on, take some points, or stop with a reason), each
//! connection to its end before the next (16 S19), every connection once (06 S200).

use std::collections::HashSet;

use super::{not_run_reason, BindingReason, PathRecord, PathStep, Reason, TakenConnection};
use crate::event::{normalize_guid, Event, InputId, InputType, InputValue, ModeType, Value};
use crate::flow::{BoxConnection, BoxId, OUT};
use crate::wiring::actions::Explain;
use crate::wiring::callbacks::CallbackKind;
use crate::wiring::observe::BindingId;
use crate::wiring::runtime::Dispatch;

impl Dispatch {
    /// `binding.explain`: the record of `control` of `device` (its id or the profile's name for
    /// it) at `value`, from the tables and the boxes' state now; runs nothing. A device or a
    /// control the running profile does not have (no mode binds the control) is an error.
    pub(in crate::wiring) fn explain(
        &self,
        device: &str,
        control: &str,
        value: Option<f64>,
    ) -> std::result::Result<PathRecord, String> {
        let (input_type, identifier) = parse_control(control)?;
        let guid = self
            .device_of(device)
            .ok_or_else(|| format!("No device '{device}' in the running profile."))?;
        let mut event = Event::new(
            input_type,
            identifier,
            &guid,
            explain_value(input_type, value),
        );
        event.mode = self.modes.current().to_owned();
        let key = event.key();
        if !self.lookup.values().any(|table| table.contains_key(&key)) {
            return Err(format!(
                "No control '{}' of '{}' in the running profile: no mode binds it.",
                control.trim(),
                device.trim()
            ));
        }
        let mut bindings: Vec<BindingReason> = Vec::new();
        let mut steps: Vec<PathStep> = Vec::new();
        if let Some(&list) = self
            .lookup
            .get(&event.mode)
            .and_then(|table| table.get(&key))
        {
            for &cb in &self.lists[list] {
                let binding = &self.binding_ids[cb];
                if bindings.iter().any(|b| &b.binding == binding) {
                    continue;
                }
                let paused = !self.active;
                if paused && !self.record_boxes.runs_while_paused(binding) {
                    bindings.push(not_run_reason(self, cb, Reason::Paused));
                    continue;
                }
                if self.out_of_range(cb) {
                    bindings.push(not_run_reason(self, cb, Reason::OutOfRange));
                    continue;
                }
                // An axis or hat used as a button: its start's boxes get the press.
                let value = match &self.callbacks[cb].kind {
                    Some(CallbackKind::Virtual { .. }) => InputValue::Button(true),
                    _ => event.value,
                };
                let found = self.explain_start(binding, value, &event.mode, paused, &steps);
                let (ran, why) = super::outcome(&found, Vec::new(), false);
                steps.extend(found);
                bindings.push(BindingReason {
                    binding: binding.clone(),
                    ran,
                    why,
                });
            }
        }
        self.not_run(&key, &event.mode, &mut bindings);
        Ok(self.record(
            &event,
            super::raw_of(event.value),
            None,
            bindings,
            steps,
            Vec::new(),
        ))
    }

    /// The boxes `binding`'s start would run at `value` in `mode`, in run order. While paused,
    /// only those on its paths to a box that runs while paused (06 S36). `earlier` are the steps
    /// of the bindings asked before, for each box's count.
    fn explain_start(
        &self,
        binding: &BindingId,
        value: InputValue,
        mode: &str,
        paused: bool,
        earlier: &[PathStep],
    ) -> Vec<PathStep> {
        let boxes = &self.record_boxes;
        let Some(start) = boxes.start_of(binding) else {
            return Vec::new();
        };
        let allowed = if paused {
            boxes.paused_runs(binding)
        } else {
            None
        };
        let follows = |connection: &BoxConnection, seen: &HashSet<String>| {
            !seen.contains(&connection.id) && allowed.is_none_or(|a| a.contains(&connection.to))
        };
        let asked = Value::new(value, ModeType::Native);
        let value_in = match value {
            InputValue::Axis(v) => Some(v),
            _ => None,
        };
        let mut seen: HashSet<String> = HashSet::new();
        let mut steps: Vec<PathStep> = Vec::new();
        let first: Vec<&BoxConnection> = boxes
            .graph()
            .out(start, OUT)
            .iter()
            .filter(|c| follows(c, &seen))
            .collect();
        seen.extend(first.iter().map(|c| c.id.clone()));
        // (box, the connection that brings it the value; None from the start): the next is last.
        let mut stack: Vec<(BoxId, Option<String>)> =
            first.iter().rev().map(|c| (c.to.clone(), None)).collect();
        while let Some((id, came_in_on)) = stack.pop() {
            let runs = earlier
                .iter()
                .chain(&steps)
                .filter(|s| s.box_id == id)
                .count();
            let mut step = PathStep {
                binding: binding.n,
                box_id: id.clone(),
                kind: boxes.kind(&id),
                name: boxes.name(&id),
                came_in_on,
                took: Vec::new(),
                stop: None,
                value_in,
                value_out: None,
                runs: u32::try_from(runs + 1).unwrap_or(u32::MAX),
                us: 0,
            };
            let mut next: Vec<&BoxConnection> = Vec::new();
            if let Some(names) = boxes.left_out(&id) {
                step.stop = Some(Reason::LeftOut {
                    boxes: names.clone(),
                });
            } else {
                match self.explain_box(&id, &asked, mode) {
                    // Not in the Run: left out (unfinished, 05 S99).
                    None => {
                        step.stop = Some(Reason::LeftOut {
                            boxes: vec![step.name.clone()],
                        });
                    }
                    Some(Explain::Stop(reason)) => step.stop = Some(reason),
                    Some(Explain::Pass) => next = boxes.graph().outs(&id),
                    Some(Explain::Points(points)) => {
                        next = points
                            .iter()
                            .flat_map(|point| boxes.graph().out(&id, point))
                            .collect();
                    }
                }
            }
            let next: Vec<&BoxConnection> =
                next.into_iter().filter(|c| follows(c, &seen)).collect();
            for connection in &next {
                seen.insert(connection.id.clone());
                step.took.push(TakenConnection {
                    connection: connection.id.clone(),
                    point: connection.point.clone(),
                });
            }
            stack.extend(
                next.iter()
                    .rev()
                    .map(|c| (c.to.clone(), Some(c.id.clone()))),
            );
            steps.push(step);
        }
        steps
    }

    /// A device the running profile knows, by id or by the profile's name for it.
    fn device_of(&self, device: &str) -> Option<String> {
        let guid = normalize_guid(device);
        let bound = |g: &str| {
            self.device_names.contains_key(g)
                || self
                    .lookup
                    .values()
                    .any(|table| table.keys().any(|k| k.device_guid == g))
        };
        if bound(&guid) {
            return Some(guid);
        }
        self.device_names
            .iter()
            .find(|(_, name)| name.as_str() == device.trim())
            .map(|(id, _)| id.clone())
    }
}

/// The value `binding.explain` asks about: given, or a button pressed, an axis centred, a hat
/// pushed north.
fn explain_value(input_type: InputType, value: Option<f64>) -> InputValue {
    match input_type {
        InputType::JoystickAxis => InputValue::Axis(value.unwrap_or(0.0).clamp(-1.0, 1.0)),
        InputType::JoystickHat => InputValue::Hat(super::line::hat_of(value.unwrap_or(0.0))),
        _ => InputValue::Button(value.is_none_or(|v| v != 0.0)),
    }
}

/// The reverse of [`control_text`](super::control_text) for the controls `binding.explain` takes.
fn parse_control(text: &str) -> std::result::Result<(InputType, InputId), String> {
    let mut words = text.split_whitespace();
    let (Some(word), Some(number), None) = (words.next(), words.next(), words.next()) else {
        return Err(format!(
            "No control '{text}': give \"axis N\", \"button N\", \"hat N\" or \"key N\"."
        ));
    };
    let input_type = match word.to_lowercase().as_str() {
        "axis" => InputType::JoystickAxis,
        "button" => InputType::JoystickButton,
        "hat" => InputType::JoystickHat,
        "key" => InputType::Keyboard,
        _ => {
            return Err(format!(
                "No control kind '{word}': axis, button, hat or key."
            ))
        }
    };
    let identifier = InputId::parse(input_type, number).map_err(|e| e.to_string())?;
    Ok((input_type, identifier))
}
