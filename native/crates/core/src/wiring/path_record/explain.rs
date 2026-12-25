// SPDX-License-Identifier: GPL-3.0-only

//! `binding.explain` (13 S147): the record of one control at one value from the boxes' state now,
//! running nothing. Each binding's boxes are walked from its start as a press would go, along the
//! Run's own box table (the engine's, the one graph of the Run): each box says what it would do
//! ([`Explain`]: pass on, take some points, or stop with a reason), each connection to its end
//! before the next (16 S19), every connection once (06 S200); while paused, only what the press
//! itself would reach (16 S39, S40).

use std::collections::HashSet;

use super::{not_run_reason, BindingReason, PathRecord, PathStep, Reason, TakenConnection};
use crate::event::{normalize_guid, Event, InputId, InputType, InputValue, ModeType, Value};
use crate::flow::OUT;
use crate::wiring::actions::Explain;
use crate::wiring::callbacks::{CallbackKind, StartRun};
use crate::wiring::context::BoxIndex;
use crate::wiring::graph::{Link, RunPoint, Walk};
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
                // A cut binding (a detached gate leader) runs nothing, paused or not.
                if let CallbackKind::Start(StartRun {
                    cut: Some(gate), ..
                }) = &self.callbacks[self.start_of(cb)].kind
                {
                    let why = Reason::GateDetached { gate: *gate };
                    bindings.push(not_run_reason(self, cb, why));
                    continue;
                }
                // While paused, what the press would reach: the way to a box that runs while
                // paused, and the release that ends a Hold loop (16 S39, S40).
                if self.walk_for(cb, &event).is_none() {
                    bindings.push(not_run_reason(self, cb, Reason::Paused));
                    continue;
                }
                if self.out_of_range(cb) {
                    bindings.push(not_run_reason(self, cb, Reason::OutOfRange));
                    continue;
                }
                // An axis or hat used as a button: its start's boxes get the press.
                let mut asked = event.clone();
                if matches!(self.callbacks[cb].kind, CallbackKind::Virtual { .. }) {
                    asked.value = InputValue::Button(true);
                }
                let start = self.start_of(cb);
                let found = match self.walk_for(start, &asked) {
                    Some(walk) => self.explain_start(start, &asked, &walk, binding, &steps),
                    None => {
                        bindings.push(not_run_reason(self, cb, Reason::Paused));
                        continue;
                    }
                };
                let (ran, why) = super::outcome(&found, Vec::new(), false);
                steps.extend(found);
                bindings.push(BindingReason {
                    binding: binding.clone(),
                    ran,
                    why,
                });
            }
        }
        self.not_run(&event, &mut bindings);
        Ok(self.record(
            &event,
            super::raw_of(event.value),
            None,
            bindings,
            steps,
            Vec::new(),
        ))
    }

    /// The boxes start callback `start` would run for `event` as `walk` lets it, in run order,
    /// walking the Run's own boxes and connections as a press goes (16 S19): each box says what
    /// it would do, every connection is followed once (06 S200), and a connection whose box the
    /// walk does not reach is taken but its box does not run, as in the live record; a false
    /// Condition says its words for `binding`'s device (16 S109). `earlier` are the steps of the
    /// bindings asked before, for each box's count.
    fn explain_start(
        &self,
        start: usize,
        event: &Event,
        walk: &Walk,
        binding: &BindingId,
        earlier: &[PathStep],
    ) -> Vec<PathStep> {
        let CallbackKind::Start(run) = &self.callbacks[start].kind else {
            return Vec::new();
        };
        let boxes = &self.record_boxes;
        let asked = Value::new(event.value, ModeType::Native);
        let value_in = match event.value {
            InputValue::Axis(v) => Some(v),
            _ => None,
        };
        let mut seen: HashSet<&str> = HashSet::new();
        let mut steps: Vec<PathStep> = Vec::new();
        let first: Vec<(&str, &Link)> = run.links.iter().map(|l| (OUT, l)).collect();
        // (box, the connection that brings it the value, the start's own for its first boxes,
        // 06 S196): the next is last.
        let mut stack: Vec<(BoxIndex, Option<&str>)> = follow(&first, walk, &mut seen)
            .1
            .into_iter()
            .rev()
            .map(|(to, c)| (to, Some(c)))
            .collect();
        while let Some((index, came_in_on)) = stack.pop() {
            let slot = &self.boxes[index.0 as usize];
            let id = slot.id.as_str();
            let runs = earlier
                .iter()
                .chain(&steps)
                .filter(|s| s.box_id == id)
                .count();
            let mut step = PathStep {
                binding: binding.n,
                box_id: id.to_owned(),
                kind: boxes.kind(id),
                name: boxes.name(id),
                came_in_on: came_in_on.map(str::to_owned),
                took: Vec::new(),
                stop: None,
                value_in,
                value_out: None,
                runs: u32::try_from(runs + 1).unwrap_or(u32::MAX),
                us: 0,
            };
            let links: Vec<(&str, &Link)> = match self.explain_box(index, &asked, &event.mode) {
                // Not in the Run: left out (16 S26, 05 S99).
                None => {
                    step.stop = Some(Reason::LeftOut {
                        boxes: boxes
                            .left_out(id)
                            .cloned()
                            .unwrap_or_else(|| vec![step.name.clone()]),
                    });
                    Vec::new()
                }
                Some(Explain::Stop(reason)) => {
                    step.stop = Some(reason);
                    Vec::new()
                }
                Some(Explain::ConditionFalse(tests)) => {
                    step.stop = Some(Reason::condition_false(&tests, Some(&binding.device)));
                    Vec::new()
                }
                Some(Explain::Pass) => slot.points.iter().flat_map(point_links).collect(),
                Some(Explain::Points(points)) => points
                    .iter()
                    .filter_map(|point| slot.points.iter().find(|p| &p.name == point))
                    .flat_map(point_links)
                    .collect(),
            };
            let (took, next) = follow(&links, walk, &mut seen);
            step.took = took;
            stack.extend(next.into_iter().rev().map(|(to, c)| (to, Some(c))));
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

/// The connections leaving a point, each with the point's name, lowest number first.
fn point_links(point: &RunPoint) -> impl Iterator<Item = (&str, &Link)> {
    point.links.iter().map(move |l| (point.name.as_str(), l))
}

/// The connections of `links` (each with its point) not followed yet, now taken, each once (06
/// S200); and the boxes among them the walk reaches, each with the connection that brings it. A
/// connection to a box the profile doesn't have, or one the pause doesn't let through, is taken
/// and runs nothing, as in the live record.
fn follow<'a>(
    links: &[(&'a str, &'a Link)],
    walk: &Walk,
    seen: &mut HashSet<&'a str>,
) -> (Vec<TakenConnection>, Vec<(BoxIndex, &'a str)>) {
    let mut took = Vec::new();
    let mut next = Vec::new();
    for &(point, link) in links {
        if !seen.insert(link.connection.as_str()) {
            continue;
        }
        took.push(TakenConnection {
            connection: link.connection.clone(),
            point: point.to_owned(),
        });
        if let Some(to) = link.to.filter(|&to| walk.reaches(to)) {
            next.push((to, link.connection.as_str()));
        }
    }
    (took, next)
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
