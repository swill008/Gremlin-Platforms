// SPDX-License-Identifier: GPL-3.0-only

//! The walk of one arrival after another (16 S10, S12, S19, S22): a box runs once for each
//! connection that brings it something, with that connection's value; the connections of one
//! point run one after another, each to its end; a box that fails stops only its own
//! connection. Each box's run is noted for the reason record while one is built (06 S196).

use std::collections::HashSet;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

use super::{Link, Reentry, Walk};
use crate::action_registry::WAIT;
use crate::event::{Event, InputValue, ModeType, Value};
use crate::log::panic_text;
use crate::output::Outputs;
use crate::wiring::actions::{is_end_value, Explain};
use crate::wiring::context::{ActionContext, ActionProperty, Arrival, BoxIndex, WaitRound};
use crate::wiring::path_record::{self, Reason};
use crate::wiring::runtime::Dispatch;

/// An axis value, for the reason record's steps.
fn axis_of(value: &Value) -> Option<f64> {
    match value.current {
        InputValue::Axis(v) => Some(v),
        InputValue::Button(_) | InputValue::Hat(_) => None,
    }
}

impl Dispatch {
    /// Runs the connections of a binding start (`links`, its one point): each box with its own
    /// copy of `value`, lowest number first, brought by the start's connection to it (06 S196:
    /// each box with the connection it came in on). True when any box acted.
    pub(in crate::wiring) fn run_start(
        &mut self,
        outputs: &mut Outputs,
        links: &Arc<[Link]>,
        event: &Event,
        value: Value,
        walk: &Walk,
    ) -> bool {
        let mut acted = false;
        for link in links.iter() {
            let Some(to) = link.to else {
                continue;
            };
            let arrival = Arrival {
                connection: Some(link.connection.clone()),
                around_loop: link.around_loop,
                round: None,
            };
            if self.run_box(outputs, to, event, value, arrival, &[], walk, true) {
                acted = true;
            }
        }
        acted
    }

    /// [`ActionContext::emit`]: the connections leaving `point` of `from`, in order.
    #[allow(
        clippy::too_many_arguments,
        reason = "the emit's whole context, passed on as is"
    )]
    pub(in crate::wiring) fn emit_point(
        &mut self,
        outputs: &mut Outputs,
        from: BoxIndex,
        point: &str,
        event: &Event,
        value: &Value,
        properties: &[ActionProperty],
        walk: &Walk,
        round: Option<WaitRound>,
        live: bool,
    ) -> bool {
        if self.recording && self.sent.is_none() {
            self.sent = Some(axis_of(value));
        }
        let Some(links) = self.boxes.get(from.0 as usize).and_then(|b| b.links(point)) else {
            return false;
        };
        let mut acted = false;
        for link in links.iter() {
            if self.recording {
                path_record::note_taken(point, &link.connection);
            }
            let Some(to) = link.to else {
                continue;
            };
            let arrival = Arrival {
                connection: Some(link.connection.clone()),
                around_loop: link.around_loop,
                round,
            };
            if self.run_box(outputs, to, event, *value, arrival, properties, walk, live) {
                acted = true;
            }
        }
        acted
    }

    /// [`ActionContext::emit_from`]: a timer's emit. A box's later send (a Wait box's, a Tempo's
    /// pulse release or long press, an exclusive Double Tap's single tap, an Axis Delta's pulse
    /// release) is a record of its own while one is wanted (06 S196, D-06-TIMER-RECORD): it starts
    /// with the sending box, no connection, so a held loop never builds one record without end. Only a
    /// Wait box in a loop (a connection leaving it is a loop return, 16 S31) numbers its sends,
    /// and only the presses: each is the next round of its loop (16 S108). A plain delay's send
    /// and a loop's closing release are not rounds. `live` is false for a timer fired at Stop:
    /// the boxes it reaches write their outputs, and their Logical Device sends are dropped.
    #[allow(
        clippy::too_many_arguments,
        reason = "the emit's whole context, passed on as is"
    )]
    pub(in crate::wiring) fn emit_round(
        &mut self,
        outputs: &mut Outputs,
        from: BoxIndex,
        point: &str,
        event: &Event,
        value: &Value,
        properties: &[ActionProperty],
        walk: &Walk,
        live: bool,
    ) -> bool {
        let Some(b) = self.boxes.get_mut(from.0 as usize) else {
            return false;
        };
        let round = if b.kind == WAIT && b.loops_back() && !is_end_value(value.current, false) {
            b.round = b.round.saturating_add(1);
            Some(b.round)
        } else {
            None
        };
        let (builder, held) = match self.later_record(event, round) {
            Some((builder, held)) => (Some(builder), held),
            None => (None, Vec::new()),
        };
        let round = round.map(|n| WaitRound { of: from, n });
        let before = std::mem::replace(&mut self.recording, builder.is_some());
        let acted = match builder {
            None => self.emit_point(
                outputs, from, point, event, value, properties, walk, round, live,
            ),
            Some(mut builder) => {
                let probe = walk.start.map(|_| builder.call_begin());
                // The record starts with the sending box, so the connections it takes are noted
                // (06 S196).
                let started = self.run_scope.clock().monotonic();
                if probe.is_some() {
                    path_record::note_step_begin(
                        &self.boxes[from.0 as usize].id,
                        None,
                        axis_of(value),
                    );
                }
                let outer = self.sent.take();
                let acted = self.emit_point(
                    outputs, from, point, event, value, properties, walk, round, live,
                );
                if probe.is_some() {
                    self.step_end(outer, value, started);
                } else {
                    self.sent = outer;
                }
                if let (Some(cb), Some(probe)) = (walk.start, probe) {
                    builder.call_end(self, cb, probe, &Ok(true));
                }
                self.path_end(builder, event, &held);
                acted
            }
        };
        self.recording = before;
        acted
    }

    /// Runs box `index` for one arrival (16 S10, S12); a box that fails is logged and brings
    /// nothing along its own connections (16 S22, 06 S35). A box running already gets the
    /// arrival right after it returns; a box left out, or one the pause doesn't let through,
    /// gets nothing.
    #[allow(clippy::too_many_arguments, reason = "the arrival's whole context")]
    pub(in crate::wiring) fn run_box(
        &mut self,
        outputs: &mut Outputs,
        index: BoxIndex,
        event: &Event,
        mut value: Value,
        arrival: Arrival,
        properties: &[ActionProperty],
        walk: &Walk,
        live: bool,
    ) -> bool {
        let i = index.0 as usize;
        let Some(slot) = self.boxes.get_mut(i) else {
            return false;
        };
        if !walk.reaches(index) {
            return false;
        }
        if slot.left_out {
            // The press stops at it: the record marks the box left out (16 S26, 06 S196).
            if self.recording {
                path_record::note_step_begin(
                    &slot.id,
                    arrival.connection.as_deref(),
                    axis_of(&value),
                );
                path_record::note_step_end(None, 0);
            }
            return false;
        }
        let is_wait = slot.kind == WAIT;
        let Some(mut action) = slot.action.take() else {
            self.reentered.push(Reentry {
                index,
                event: event.clone(),
                value,
                arrival,
                properties: properties.to_vec(),
                walk: walk.clone(),
                live,
                path: self.ld_path.clone(),
            });
            return false;
        };
        let recording = self.recording;
        let outer = self.sent.take();
        let started = recording.then(|| {
            path_record::note_step_begin(
                &self.boxes[i].id,
                arrival.connection.as_deref(),
                axis_of(&value),
            );
            self.run_scope.clock().monotonic()
        });
        // A fresh arrival that a Wait box acts on while no loop of it runs starts its count
        // again; one that came round its own loop, or meets a running loop, keeps it (16 S108).
        // A round of another Wait box's loop is a fresh arrival here: each box counts its own.
        let fresh = is_wait
            && arrival.round.is_none_or(|round| round.of != index)
            && !action.waits_for_end();
        let path = self.ld_path.clone();
        let outcome = {
            let mut ctx = ActionContext {
                outputs: &mut *outputs,
                dispatch: self,
                live,
                properties: properties.to_vec(),
                current: index,
                arrival,
                walk: walk.clone(),
            };
            panic::catch_unwind(AssertUnwindSafe(|| {
                action.process(event, &mut value, &mut ctx)
            }))
        };
        self.ld_path = path;
        let acted = match outcome {
            Ok(acted) => acted,
            Err(payload) => {
                let text = panic_text(&*payload);
                if recording {
                    path_record::note_reason(|| Reason::Failed { text: text.clone() });
                }
                log::error!(target: "system", "An action for {event} failed: {text}");
                false
            }
        };
        let slot = &mut self.boxes[i];
        slot.action = Some(action);
        if fresh && acted {
            slot.round = 0;
        }
        match started {
            Some(started) => self.step_end(outer, &value, started),
            None => self.sent = outer,
        }
        self.run_box_reentries(outputs, index);
        acted
    }

    /// The end of the running box's step in the record (06 S196): its time since `started`
    /// and, as its value out, the value it sent on first (a Response Curve's changed copy, not
    /// the value it was given; 16 S110), else `value` as it left the box (a Map to box sends
    /// to its output, not on). `outer` is the value the box around it sent, put back.
    fn step_end(&mut self, outer: Option<Option<f64>>, value: &Value, started: Duration) {
        let sent = std::mem::replace(&mut self.sent, outer);
        let took = self.run_scope.clock().monotonic().saturating_sub(started);
        path_record::note_step_end(
            sent.unwrap_or_else(|| axis_of(value)),
            u64::try_from(took.as_micros()).unwrap_or(u64::MAX),
        );
    }

    /// Runs what reached box `index` while it ran, in order, each at the hop depth it was sent
    /// at.
    fn run_box_reentries(&mut self, outputs: &mut Outputs, index: BoxIndex) {
        while let Some(pos) = self.reentered.iter().position(|r| r.index == index) {
            let r = self.reentered.remove(pos);
            let path = std::mem::replace(&mut self.ld_path, r.path);
            self.run_box(
                outputs,
                index,
                &r.event,
                r.value,
                r.arrival,
                &r.properties,
                &r.walk,
                r.live,
            );
            self.ld_path = path;
        }
    }

    /// A start's boxes still need the event that ends the activation (06 S38).
    pub(in crate::wiring) fn reach_waits_for_end(&self, reach: &[BoxIndex]) -> bool {
        reach.iter().any(|i| {
            self.boxes
                .get(i.0 as usize)
                .and_then(|b| b.action.as_ref())
                .is_some_and(|a| a.waits_for_end())
        })
    }

    /// Stop: every box let go of what goes on without input, and no Wait round is counted.
    pub(in crate::wiring) fn reset_boxes(&mut self) {
        for b in &mut self.boxes {
            if let Some(action) = &mut b.action {
                action.reset();
            }
            b.round = 0;
        }
    }

    /// [`ActionContext::reset_point`]: each box the connections leaving `point` of `from` reach,
    /// and the boxes after them, is reset ([`Action::reset`](crate::wiring::Action::reset)) once,
    /// in connection order (05 S145). A box left out and an unknown box are skipped, and so is
    /// what lies only past them. So is a box that leads back to `from`, with what lies only past
    /// it: it is part of a loop `from` sits in (a Wait loop through a Condition), which goes on.
    pub(in crate::wiring) fn reset_from(&mut self, from: BoxIndex, point: &str) {
        let Some(links) = self.boxes.get(from.0 as usize).and_then(|b| b.links(point)) else {
            return;
        };
        let around = self.leading_to(from);
        let mut seen: HashSet<BoxIndex> = HashSet::new();
        let mut stack: Vec<BoxIndex> = links.iter().rev().filter_map(|l| l.to).collect();
        while let Some(index) = stack.pop() {
            if around.contains(&index) || !seen.insert(index) {
                continue;
            }
            let Some(slot) = self.boxes.get_mut(index.0 as usize) else {
                continue;
            };
            if slot.passes_nothing_on() {
                continue;
            }
            if let Some(action) = &mut slot.action {
                action.reset();
            }
            let next = slot
                .points
                .iter()
                .rev()
                .flat_map(|p| p.links.iter().rev().filter_map(|l| l.to));
            stack.extend(next);
        }
    }

    /// `to` and each box whose connections lead to it, at once or through other boxes. A box
    /// left out or of an unknown kind passes nothing on, so no way through one counts (16 S5).
    fn leading_to(&self, to: BoxIndex) -> HashSet<BoxIndex> {
        let mut before: Vec<Vec<BoxIndex>> = vec![Vec::new(); self.boxes.len()];
        for (i, b) in self.boxes.iter().enumerate() {
            if b.passes_nothing_on() {
                continue;
            }
            let from = BoxIndex(u32::try_from(i).unwrap_or(u32::MAX));
            for link in b.points.iter().flat_map(|p| p.links.iter()) {
                if let Some(slot) = link.to.and_then(|t| before.get_mut(t.0 as usize)) {
                    slot.push(from);
                }
            }
        }
        let mut found = HashSet::from([to]);
        let mut stack = vec![to];
        while let Some(index) = stack.pop() {
            for &b in before.get(index.0 as usize).into_iter().flatten() {
                if found.insert(b) {
                    stack.push(b);
                }
            }
        }
        found
    }

    /// The unplug (05 S105): from a start, the first box on each way that reads an axis of the
    /// stick works out again (it passes its output on itself); nothing else runs.
    pub(in crate::wiring) fn centre_from(
        &mut self,
        outputs: &mut Outputs,
        links: &Arc<[Link]>,
        event: &Event,
        guid: &str,
        walk: &Walk,
    ) {
        let mut seen: HashSet<BoxIndex> = HashSet::new();
        let mut stack: Vec<BoxIndex> = links.iter().rev().filter_map(|l| l.to).collect();
        while let Some(index) = stack.pop() {
            if !seen.insert(index) {
                continue;
            }
            let Some(slot) = self.boxes.get_mut(index.0 as usize) else {
                continue;
            };
            // A box left out gets nothing, and an unknown box passes nothing on (16 S5).
            if slot.passes_nothing_on() {
                continue;
            }
            let reads = slot.action.as_ref().is_some_and(|a| a.reads_axes_of(guid));
            if !reads {
                let next: Vec<BoxIndex> = slot
                    .points
                    .iter()
                    .flat_map(|p| p.links.iter().filter_map(|l| l.to))
                    .collect();
                stack.extend(next.into_iter().rev());
                continue;
            }
            let Some(mut action) = slot.action.take() else {
                continue;
            };
            let path = self.ld_path.clone();
            let outcome = {
                let mut ctx = ActionContext {
                    outputs: &mut *outputs,
                    dispatch: self,
                    live: true,
                    properties: Vec::new(),
                    current: index,
                    arrival: Arrival::default(),
                    walk: walk.clone(),
                };
                panic::catch_unwind(AssertUnwindSafe(|| {
                    let mut value = Value::new(event.value, ModeType::Native);
                    action.work_out_centred(guid, event, &mut value, &mut ctx);
                }))
            };
            self.ld_path = path;
            self.boxes[index.0 as usize].action = Some(action);
            if let Err(payload) = outcome {
                let text = panic_text(&*payload);
                log::error!(target: "system", "An action for {event} failed: {text}");
            }
            self.run_box_reentries(outputs, index);
        }
    }

    /// `binding.explain` (13 S147) at one box, running nothing: what box `index` would do with
    /// `value` in `mode` ([`Action::explain`](crate::wiring::Action::explain)). None when the box
    /// is not in the Run (left out, 16 S26, 05 S99); the reason record walks the connections.
    pub(in crate::wiring) fn explain_box(
        &self,
        index: BoxIndex,
        value: &Value,
        mode: &str,
    ) -> Option<Explain> {
        let slot = self.boxes.get(index.0 as usize)?;
        if slot.left_out {
            return None;
        }
        slot.action
            .as_ref()
            .map(|action| action.explain(value, &self.inputs, mode))
    }
}
