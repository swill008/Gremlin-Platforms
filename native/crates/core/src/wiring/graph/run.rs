// SPDX-License-Identifier: GPL-3.0-only

//! The walk of one arrival after another (16 S10, S12, S19, S22): a box runs once for each
//! connection that brings it something, with that connection's value; the connections of one
//! point run one after another, each to its end; a box that fails stops only its own
//! connection. Each box's run is noted for the reason record while one is built (06 S196).

use std::collections::HashSet;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use super::{Link, Reentry, Walk};
use crate::action_registry::WAIT;
use crate::event::{Event, InputValue, ModeType, Value};
use crate::flow::ConnectionId;
use crate::log::panic_text;
use crate::output::Outputs;
use crate::wiring::actions::Explain;
use crate::wiring::context::{ActionContext, ActionProperty, Arrival, BoxIndex};
use crate::wiring::path_record::{self, Reason};
use crate::wiring::runtime::Dispatch;

/// One box `binding.explain` would reach (13 S147), running nothing.
#[derive(Clone, Debug)]
pub(in crate::wiring) struct Explained {
    pub(in crate::wiring) index: BoxIndex,
    pub(in crate::wiring) came_in_on: Option<ConnectionId>,
    /// The points it would take, each with its connections' ids, lowest number first.
    pub(in crate::wiring) took: Vec<(String, Vec<ConnectionId>)>,
    /// Where the press would stop.
    pub(in crate::wiring) stop: Option<Reason>,
}

/// An axis value, for the reason record's steps.
fn axis_of(value: &Value) -> Option<f64> {
    match value.current {
        InputValue::Axis(v) => Some(v),
        InputValue::Button(_) | InputValue::Hat(_) => None,
    }
}

impl Dispatch {
    /// Runs the connections of a binding start (`links`, its one point): each box with its own
    /// copy of `value`, lowest number first. True when any box acted.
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
            if self.run_box(
                outputs,
                to,
                event,
                value,
                Arrival::default(),
                &[],
                walk,
                true,
            ) {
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
        round: u32,
        live: bool,
    ) -> bool {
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

    /// [`ActionContext::emit_from`]: a timer's emit. From a Wait box it is the next round of
    /// its loop (16 S108): the round is numbered and, while a record is wanted, gets a record of
    /// its own marked with it (06 S196), so a held loop never builds one record without end.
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
    ) -> bool {
        let Some(b) = self.boxes.get(from.0 as usize) else {
            return false;
        };
        if b.kind != WAIT {
            return self.emit_point(
                outputs, from, point, event, value, properties, walk, 0, true,
            );
        }
        let round = b.round.saturating_add(1);
        let builder = self.round_record(event, round);
        let before = std::mem::replace(&mut self.recording, builder.is_some());
        let acted = match builder {
            None => self.emit_point(
                outputs, from, point, event, value, properties, walk, round, true,
            ),
            Some(mut builder) => {
                let probe = walk.start.map(|_| builder.call_begin());
                let acted = self.emit_point(
                    outputs, from, point, event, value, properties, walk, round, true,
                );
                if let (Some(cb), Some(probe)) = (walk.start, probe) {
                    builder.call_end(self, cb, probe, &Ok(true));
                }
                self.path_end(builder, event, &[]);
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
        if slot.left_out || !walk.reaches(index) {
            return false;
        }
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
        let started = recording.then(|| {
            path_record::note_step_begin(
                &self.boxes[i].id,
                arrival.connection.as_deref(),
                axis_of(&value),
            );
            self.run_scope.clock().monotonic()
        });
        let around_loop = arrival.around_loop;
        let came_round = arrival.round;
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
        if slot.kind == WAIT {
            if around_loop {
                slot.round = came_round;
            } else if acted {
                slot.round = 0;
            }
        }
        if let Some(started) = started {
            let took = self.run_scope.clock().monotonic().saturating_sub(started);
            path_record::note_step_end(
                axis_of(&value),
                u64::try_from(took.as_micros()).unwrap_or(u64::MAX),
            );
        }
        self.run_box_reentries(outputs, index);
        acted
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
            if slot.left_out {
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

    /// `binding.explain` (13 S147) from a start, running nothing: each box a press of `value`
    /// would reach, each once, in run order, with the points it would take
    /// ([`Action::explain`](crate::wiring::Action::explain)) and where it would stop.
    pub(in crate::wiring) fn explain_walk(
        &self,
        links: &[Link],
        value: InputValue,
    ) -> Vec<Explained> {
        let mode = self.modes.current();
        let asked = Value::new(value, ModeType::Native);
        let mut seen: HashSet<BoxIndex> = HashSet::new();
        let mut found = Vec::new();
        let mut stack: Vec<(BoxIndex, Option<ConnectionId>)> = links
            .iter()
            .rev()
            .filter_map(|l| l.to.map(|to| (to, None)))
            .collect();
        while let Some((index, came_in_on)) = stack.pop() {
            if !seen.insert(index) {
                continue;
            }
            let Some(slot) = self.boxes.get(index.0 as usize) else {
                continue;
            };
            let answer = if slot.left_out {
                Explain::Stop(Reason::LeftOut {
                    boxes: vec![slot.id.clone()],
                })
            } else {
                slot.action
                    .as_ref()
                    .map_or(Explain::Pass, |a| a.explain(&asked, &self.inputs, mode))
            };
            let (points, stop): (Vec<&str>, Option<Reason>) = match &answer {
                Explain::Pass => (slot.points.iter().map(|p| p.name.as_str()).collect(), None),
                Explain::Points(names) => (names.iter().map(String::as_str).collect(), None),
                Explain::Stop(reason) => (Vec::new(), Some(reason.clone())),
            };
            let mut took = Vec::new();
            let mut next = Vec::new();
            for point in points {
                let Some(point_links) = slot.links(point) else {
                    continue;
                };
                took.push((
                    point.to_owned(),
                    point_links.iter().map(|l| l.connection.clone()).collect(),
                ));
                next.extend(
                    point_links
                        .iter()
                        .filter_map(|l| l.to.map(|to| (to, Some(l.connection.clone())))),
                );
            }
            stack.extend(next.into_iter().rev());
            found.push(Explained {
                index,
                came_in_on,
                took,
                stop,
            });
        }
        found
    }
}
