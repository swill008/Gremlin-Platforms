// SPDX-License-Identifier: GPL-3.0-only

//! The reason record (06 S196, 13 S147): why each binding of one input ran or did not, and the
//! boxes that ran, each with the connection it came in on and the connections it took out. The
//! wiring builds one while the Trace tab's Path row is selected and the control is selected (a
//! PATH line, axes at the axis rate limit, 01 S148), or while an observer wants them
//! ([`RunObserver::wants_path`](super::observe::RunObserver::wants_path)); cleared, it makes one
//! check and builds nothing. `binding.explain` builds the same record without running anything
//! ([`Wiring::explain`](super::Wiring::explain), which walks the boxes in `explain.rs`).
//!
//! What the wiring knows by itself: the raw value, the mode, every binding of the control
//! (another mode, paused, an axis or hat used as a button that is outside its range, ran) and the
//! time of each step. The engine notes each box it runs, never an action: [`note_step_begin`]
//! when a connection brings a box something, [`note_taken`] for each connection the running box
//! sends on, [`note_step_end`] when the box returns. An action adds its own reason with
//! [`note_reason`] (a Condition whose test is false and that has nothing on false): it is where
//! the press stopped. Each `note_*` is one check while no record is built.
//!
//! A Wait box's later sends are records of their own ([`PathBuilder::later`]), a loop's rounds
//! marked `round`, so a held loop never builds one record without end (06 S196, 16 S108).

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use super::observe::BindingId;
use super::runtime::Dispatch;
use crate::clock::Clock;
use crate::event::Event;
use crate::flow::Gate;
use crate::trace;
use crate::usages::ConditionWords;

mod explain;
mod line;
mod record;

pub(super) use line::{control_text, raw_of};
pub(super) use record::RecordBoxes;

/// One input's way through the wiring.
#[derive(Clone, Debug, Serialize)]
pub struct PathRecord {
    /// The device's id (uuid text).
    pub device: String,
    pub device_name: String,
    /// "button 3", "axis 2", "hat 1", "key 30".
    pub control: String,
    /// An axis -1..1, a button or key 1 or 0, a hat its direction in degrees (centre -1).
    pub raw: f64,
    pub claim: ClaimStep,
    pub mode: String,
    pub bindings: Vec<BindingReason>,
    /// Every box that ran, in run order: a box reached twice is listed twice (06 S196).
    pub steps: Vec<PathStep>,
    /// Some(n): this record is round n of a Wait loop (16 S108).
    pub round: Option<u32>,
    /// The shown names of `steps`, for the PATH line.
    pub actions: Vec<String>,
    /// Where the boxes that ran send ("vJoy 1 button 3", "Xbox 1 a").
    pub outputs: Vec<String>,
    /// Each binding's run and the whole input, in microseconds (none for `binding.explain`).
    pub steps_us: Vec<(String, u64)>,
}

/// One box that ran (or, for `binding.explain`, would run).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PathStep {
    /// The `BindingId.n` of the binding it belongs to.
    pub binding: u32,
    pub box_id: String,
    /// The box's kind (its tag).
    pub kind: String,
    /// The kind's shown name.
    pub name: String,
    /// The connection that brought it the value, the start's own for a box reached straight
    /// from the start (06 S196); None only for the sending box that begins a later
    /// send's record (a Wait, Tempo, Double Tap or Axis Delta timer).
    pub came_in_on: Option<String>,
    /// The connections it sent on, in the order it sent (16 S19).
    pub took: Vec<TakenConnection>,
    /// Where the press stopped, and why (16 S109).
    pub stop: Option<Reason>,
    /// An axis value into and out of the box (16 S110).
    pub value_in: Option<f64>,
    pub value_out: Option<f64>,
    /// 1, 2, 3… for a box this event reached again (16 S108).
    pub runs: u32,
    /// The box's own time, in microseconds (16 S111; 0 for `binding.explain`).
    pub us: u64,
}

/// One connection a box sent on, from its point.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TakenConnection {
    pub connection: String,
    pub point: String,
}

/// The claim step. The input gate runs before the wiring, so every input the wiring takes
/// has passed it; the outputs it sends to have their own check in the output module (its
/// OUTPUT or BLOCKED line).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClaimStep {
    /// The input passed the gate; vJoy outputs go through their claim check.
    Free,
    /// The input module named `by` claims the control (for a caller that reads the gate).
    Claimed { by: String },
    /// Every output is an Xbox output: Xbox outputs have no claims.
    NoClaimStep,
}

/// A gate's name as the file and the chart write it ("mode", "claim").
fn gate_name<S: serde::Serializer>(gate: &Gate, out: S) -> std::result::Result<S::Ok, S::Error> {
    out.serialize_str(gate.name())
}

/// A gate's name in words ("Mode", "Claim").
fn gate_title(gate: Gate) -> &'static str {
    match gate {
        Gate::Mode => "Mode",
        Gate::Claim => "Claim",
    }
}

/// One binding of the control and why it ran or not.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BindingReason {
    pub binding: BindingId,
    /// It ran (for `binding.explain`: it would run now).
    pub ran: bool,
    pub why: Reason,
}

/// Why a binding did not run, or where a press stopped. The Path row writes "not run: <words>"
/// and the chart "stopped here: <words>", so both say the same words (16 S109).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    Ran,
    /// The binding is in `mode`, which is not the current mode and not inherited by it.
    AnotherMode {
        mode: String,
    },
    /// A Condition whose test was false and that has nothing on false: the test's own words for
    /// what is so ("Button 3 isn't held", the binding's own device left out); "" when they read
    /// nothing else (the binding's own input).
    ConditionFalse {
        condition: String,
    },
    /// The profile is paused and the binding leads to no box that runs while paused (06 S36).
    Paused,
    /// The leader into `gate` is detached (a cut, 16 S70): the Run follows nothing from the
    /// binding's control.
    GateDetached {
        #[serde(serialize_with = "gate_name")]
        gate: Gate,
    },
    /// An axis or hat used as a button: the value is outside its range.
    OutOfRange,
    /// The profile leaves these boxes out (a loop without a Wait box, 16 S26; an unfinished
    /// box, 05 S99): their shown names.
    LeftOut {
        boxes: Vec<String>,
    },
    /// The box failed (16 S22): only its own connection stopped.
    Failed {
        text: String,
    },
    Other {
        text: String,
    },
}

impl Reason {
    /// A false Condition's reason (06 S196) for a binding of `device` (None: a run no binding
    /// started): the words of its false tests, `false_tests`, with that device's controls named
    /// alone (16 S109); a test that reads only the binding's own input says nothing.
    pub fn condition_false<'w>(
        false_tests: impl IntoIterator<Item = &'w ConditionWords>,
        device: Option<&str>,
    ) -> Self {
        let condition = false_tests
            .into_iter()
            .map(|test| test.for_binding(device))
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        Self::ConditionFalse { condition }
    }

    /// The reason in words, with no "not run:" or "stopped here:" in front.
    pub fn words(&self) -> String {
        match self {
            Self::Ran => "ran".to_owned(),
            Self::AnotherMode { .. } => "another mode".to_owned(),
            Self::ConditionFalse { condition } if condition.is_empty() => {
                "condition false".to_owned()
            }
            Self::ConditionFalse { condition } => condition.clone(),
            Self::Paused => "paused".to_owned(),
            Self::GateDetached { gate } => {
                format!("the leader into its {} gate is detached", gate_title(*gate))
            }
            Self::OutOfRange => "out of range".to_owned(),
            Self::LeftOut { boxes } => format!("left out ({})", boxes.join(", ")),
            Self::Failed { text } => format!("failed: {text}"),
            Self::Other { text } => text.clone(),
        }
    }

    /// The reason where a press stopped (16 S109): the same words, and for a false Condition
    /// the empty point named too ("Button 5 isn't held (nothing on false)"), so the chart and
    /// Trace's Path row say the same.
    pub fn stop_words(&self) -> String {
        match self {
            Self::ConditionFalse { .. } => format!("{} (nothing on false)", self.words()),
            other => other.words(),
        }
    }
}

// ---- The notes the engine and the actions make while a record is built ---------------------

/// What was noted for the binding running (or asked about) now.
#[derive(Default)]
struct Notes {
    /// The boxes run so far, in run order, with only what the engine noted filled in.
    steps: Vec<PathStep>,
    /// The steps still running (a box's emit runs the next box inside it): indexes in `steps`.
    open: Vec<usize>,
    /// Reasons noted while no step was open.
    reasons: Vec<Reason>,
}

thread_local! {
    /// The notes for the binding running now, while a record is built.
    static NOTES: RefCell<Option<Notes>> = const { RefCell::new(None) };
}

/// Whether a record is being built on this thread: the one check every `note_*` makes first.
fn noting() -> bool {
    NOTES.with(|notes| notes.borrow().is_some())
}

/// `f` on the notes, only while a record is built.
fn with_notes(f: impl FnOnce(&mut Notes)) {
    NOTES.with(|notes| {
        if let Some(notes) = notes.borrow_mut().as_mut() {
            f(notes);
        }
    });
}

/// An action's own reason for stopping the press here (a Condition whose test is false), made
/// and kept only while the wiring builds a record on this thread: one check otherwise, and
/// `reason` is not called (no text is made while the Path row is cleared). It is the stop of the
/// box running now; the first one noted counts.
pub fn note_reason(reason: impl FnOnce() -> Reason) {
    if !noting() {
        return;
    }
    // Made with no borrow held, then kept.
    let reason = reason();
    with_notes(|notes| match notes.open.last() {
        Some(&open) => {
            let step = &mut notes.steps[open];
            if step.stop.is_none() {
                step.stop = Some(reason);
            }
        }
        None => notes.reasons.push(reason),
    });
}

/// The engine runs box `box_id`, brought by the connection `came_in_on` (the start's own from
/// the start; None for the Wait box whose timer sends), with the axis value `value_in`. One
/// check while no record is built.
pub fn note_step_begin(box_id: &str, came_in_on: Option<&str>, value_in: Option<f64>) {
    if !noting() {
        return;
    }
    with_notes(|notes| {
        notes.open.push(notes.steps.len());
        notes.steps.push(PathStep {
            binding: 0,
            box_id: box_id.to_owned(),
            kind: String::new(),
            name: String::new(),
            came_in_on: came_in_on.map(str::to_owned),
            took: Vec::new(),
            stop: None,
            value_in,
            value_out: None,
            runs: 0,
            us: 0,
        });
    });
}

/// The box running now sends on `connection` from its point `point`. One check while no record
/// is built.
pub fn note_taken(point: &str, connection: &str) {
    if !noting() {
        return;
    }
    with_notes(|notes| {
        if let Some(&open) = notes.open.last() {
            notes.steps[open].took.push(TakenConnection {
                connection: connection.to_owned(),
                point: point.to_owned(),
            });
        }
    });
}

/// The box running now returned, with the axis value `value_out`, after `us` microseconds.
/// One check while no record is built.
pub fn note_step_end(value_out: Option<f64>, us: u64) {
    if !noting() {
        return;
    }
    with_notes(|notes| {
        if let Some(open) = notes.open.pop() {
            let step = &mut notes.steps[open];
            step.value_out = value_out;
            step.us = us;
        }
    });
}

// ---- Building a record while one input runs --------------------------------------------------

/// The reason of binding `cb` that did not run.
fn not_run_reason(dispatch: &Dispatch, cb: usize, why: Reason) -> BindingReason {
    BindingReason {
        binding: dispatch.binding_ids[cb].clone(),
        ran: false,
        why,
    }
}

#[cfg(test)]
thread_local! {
    /// Records started on this thread (the tests' count: cleared, none).
    static BUILT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn records_built() -> u32 {
    BUILT.with(std::cell::Cell::get)
}

/// A record being built while one input (or one round of a Wait loop) runs.
pub(super) struct PathBuilder {
    clock: Arc<dyn Clock>,
    started: Duration,
    /// Write the PATH line (the Path row); else only the observers get it.
    line: bool,
    round: Option<u32>,
    /// The sending box's later send: only the binding it belongs to, no other binding of
    /// the control.
    later: bool,
    bindings: Vec<BindingReason>,
    steps: Vec<PathStep>,
    steps_us: Vec<(String, u64)>,
}

/// One binding's run being timed, with the notes of the record around it.
pub(super) struct CallProbe {
    start: Duration,
    outer: Option<Notes>,
}

fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

impl PathBuilder {
    pub(super) fn new(clock: Arc<dyn Clock>, line: bool) -> Self {
        #[cfg(test)]
        BUILT.with(|n| n.set(n.get() + 1));
        let started = clock.monotonic();
        Self {
            clock,
            started,
            line,
            round: None,
            later: false,
            bindings: Vec::new(),
            steps: Vec::new(),
            steps_us: Vec::new(),
        }
    }

    /// The record of the sending box's later send: the boxes its timer runs, for the binding it
    /// belongs to, with no other binding of the control. `round`: round n of its loop (the first
    /// is 1, 16 S108); None for a plain delay's send or a loop's closing release.
    pub(super) fn later(clock: Arc<dyn Clock>, line: bool, round: Option<u32>) -> Self {
        Self {
            round,
            later: true,
            ..Self::new(clock, line)
        }
    }

    pub(super) fn line(&self) -> bool {
        self.line
    }

    pub(super) fn call_begin(&self) -> CallProbe {
        CallProbe {
            start: self.clock.monotonic(),
            outer: NOTES.with(|notes| notes.replace(Some(Notes::default()))),
        }
    }

    /// After binding `cb` ran (`result` is the wiring's: false when it waits to run again).
    pub(super) fn call_end(
        &mut self,
        dispatch: &Dispatch,
        cb: usize,
        probe: CallProbe,
        result: &std::result::Result<bool, String>,
    ) {
        let binding = dispatch.binding_ids[cb].clone();
        let out_of_range = dispatch.out_of_range(cb);
        self.binding_end(dispatch, binding, out_of_range, probe, result);
    }

    /// [`call_end`](Self::call_end) for a run that belongs to `binding` with no callback of its
    /// own (a Wait round: the binding its loop started from). A binding keeps its first reason.
    pub(super) fn binding_end(
        &mut self,
        dispatch: &Dispatch,
        binding: BindingId,
        out_of_range: bool,
        probe: CallProbe,
        result: &std::result::Result<bool, String>,
    ) {
        let took = self.clock.monotonic().saturating_sub(probe.start);
        let notes = NOTES
            .with(|notes| notes.replace(probe.outer))
            .unwrap_or_default();
        let steps = dispatch
            .record_boxes
            .fill(notes.steps, binding.n, &self.steps);
        let (ran, why) = match result {
            Err(text) => (false, Reason::Failed { text: text.clone() }),
            Ok(_) => outcome(&steps, notes.reasons, out_of_range),
        };
        self.steps.extend(steps);
        self.steps_us
            .push((format!("binding {}", binding.n), micros(took)));
        if !self.bindings.iter().any(|seen| seen.binding == binding) {
            self.bindings.push(BindingReason { binding, ran, why });
        }
    }

    /// The record of `event` (a later send: the event the Wait box sends) once its bindings ran.
    pub(super) fn finish(mut self, dispatch: &Dispatch, event: &Event) -> PathRecord {
        if !self.later {
            dispatch.not_run(event, &mut self.bindings);
        }
        self.steps_us.push((
            "total".to_owned(),
            micros(self.clock.monotonic().saturating_sub(self.started)),
        ));
        dispatch.record(
            event,
            raw_of(event.value),
            self.round,
            self.bindings,
            self.steps,
            self.steps_us,
        )
    }
}

/// Whether a binding ran, from its steps: the first reason noted outside a box; else, when no
/// box of it ran to its end (a box that sent nothing on and did not stop), the first stop; else
/// an axis or hat used as a button outside its range; else it ran. A binding with nothing after
/// its start ran.
fn outcome(steps: &[PathStep], reasons: Vec<Reason>, out_of_range: bool) -> (bool, Reason) {
    if let Some(reason) = reasons.into_iter().next() {
        return (false, reason);
    }
    let ended = steps
        .iter()
        .any(|step| step.stop.is_none() && step.took.is_empty());
    match steps.iter().find_map(|step| step.stop.clone()) {
        Some(stop) if !ended => (false, stop),
        _ if out_of_range => (false, Reason::OutOfRange),
        _ => (true, Reason::Ran),
    }
}

/// Writes the PATH line of a record (the control column is the device's name).
pub(super) fn write_line(tracer: &trace::Tracer, record: &PathRecord) {
    tracer.row_line(
        trace::Row::Path,
        &record.device_name,
        &record.line_text(),
        false,
    );
}

#[cfg(test)]
mod tests;
