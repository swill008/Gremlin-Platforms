// SPDX-License-Identifier: GPL-3.0-only

//! The reason record (06 S196, 13 S147): why each binding of one input ran or did not. The
//! wiring builds one while the Trace tab's Path row is selected and the control is selected (a
//! PATH line, axes at the axis rate limit, 01 S148), or while an observer wants them
//! ([`RunObserver::wants_path`](super::observe::RunObserver::wants_path)); cleared, it makes one
//! check and builds nothing. `binding.explain` builds the same record without running anything
//! ([`Wiring::explain`](super::Wiring::explain)).
//!
//! What the wiring knows by itself: the raw value, the mode, every binding of the control
//! (another mode, paused, an axis or hat used as a button that is outside its range, ran),
//! the actions and outputs of the bindings that ran (as the profile names them) and the time
//! of each step. An action adds its own reason while a record is built with [`note_reason`]
//! (a Condition whose test is false and that has no false actions), and the list of actions
//! it ran with [`note_list`] (a Condition's true or false actions: the record lists that
//! list's actions and outputs below it); one check while none is built.

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use super::callbacks::{CallbackKind, MonitorAction, PathAction};
use super::observe::{BindingId, EventSeen};
use super::runtime::Dispatch;
use crate::clock::Clock;
use crate::event::{
    normalize_guid, Event, HatDirection, InputId, InputKey, InputType, InputValue, ModeType, Value,
};
use crate::trace;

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
    /// The actions of the bindings that ran, as the profile names them, each followed by the
    /// actions of the lists it ran ("Condition (false actions)", then those actions).
    pub actions: Vec<String>,
    /// Where those actions send ("vJoy 1 button 3", "Xbox 1 a").
    pub outputs: Vec<String>,
    /// Each binding's run and the whole input, in microseconds (none for `binding.explain`).
    pub steps_us: Vec<(String, u64)>,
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

/// One binding of the control and why it ran or not.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BindingReason {
    pub binding: BindingId,
    /// It ran (for `binding.explain`: it would run now).
    pub ran: bool,
    pub why: Reason,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    Ran,
    /// The binding is in `mode`, which is not the current mode and not inherited by it.
    AnotherMode {
        mode: String,
    },
    /// A Condition with no false actions whose test was false: the References list's words
    /// for its false conditions ("Condition: Throttle Button 3"); "" when they read nothing
    /// else (the binding's own input). One with false actions ran them.
    ConditionFalse {
        condition: String,
    },
    /// The Run is paused and the binding does not always run.
    Paused,
    /// An axis or hat used as a button: the value is outside its range.
    OutOfRange,
    Other {
        text: String,
    },
}

impl Reason {
    fn text(&self) -> String {
        match self {
            Self::Ran => "ran".to_owned(),
            Self::AnotherMode { mode } => format!("not run: another mode ({mode})"),
            Self::ConditionFalse { condition } if condition.is_empty() => {
                "not run: condition false".to_owned()
            }
            Self::ConditionFalse { condition } => format!("not run: condition false ({condition})"),
            Self::Paused => "not run: paused".to_owned(),
            Self::OutOfRange => "not run: out of range".to_owned(),
            Self::Other { text } => format!("not run: {text}"),
        }
    }
}

/// The lists of actions that ran inside a binding's actions: (the action's id, the list's tag).
type ListsRan = Vec<(String, &'static str)>;

/// What the actions noted for the binding running (or asked about) now.
#[derive(Default)]
struct Notes {
    reasons: Vec<Reason>,
    lists: ListsRan,
}

thread_local! {
    /// The notes for the binding running now, while a record is built.
    static NOTES: RefCell<Option<Notes>> = const { RefCell::new(None) };
}

/// An action's own reason for the binding that runs it (a Condition whose test is false),
/// made and kept only while the wiring builds a record on this thread: one check otherwise,
/// and `reason` is not called (no text is made while the Path row is cleared).
pub fn note_reason(reason: impl FnOnce() -> Reason) {
    if !NOTES.with(|notes| notes.borrow().is_some()) {
        return;
    }
    // Made with no borrow held, then kept.
    let reason = reason();
    NOTES.with(|notes| {
        if let Some(notes) = notes.borrow_mut().as_mut() {
            notes.reasons.push(reason);
        }
    });
}

/// The list `list` (its tag, `"false-actions"`) of the action with the profile id `action` ran,
/// for the binding that runs it, or would run for `binding.explain`: the record lists that
/// list's actions and outputs below the action (06 S196). Kept only while a record is built:
/// one check otherwise.
pub fn note_list(action: &str, list: &'static str) {
    NOTES.with(|notes| {
        if let Some(notes) = notes.borrow_mut().as_mut() {
            if !notes
                .lists
                .iter()
                .any(|(id, tag)| id == action && *tag == list)
            {
                notes.lists.push((action.to_owned(), list));
            }
        }
    });
}

/// `f`'s answer and what the actions noted while it ran.
fn noting<T>(f: impl FnOnce() -> T) -> (T, Notes) {
    let outer = NOTES.with(|notes| notes.replace(Some(Notes::default())));
    let answer = f();
    let notes = NOTES.with(|notes| notes.replace(outer)).unwrap_or_default();
    (answer, notes)
}

/// A binding a record considers: its callback, why it ran or not, the lists that ran inside
/// its actions.
pub(super) struct Considered {
    cb: usize,
    reason: BindingReason,
    lists: ListsRan,
}

impl Considered {
    fn not_run(dispatch: &Dispatch, cb: usize, why: Reason) -> Self {
        Self {
            cb,
            reason: BindingReason {
                binding: dispatch.binding_ids[cb].clone(),
                ran: false,
                why,
            },
            lists: Vec::new(),
        }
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

/// A record being built while one input runs.
pub(super) struct PathBuilder {
    clock: Arc<dyn Clock>,
    started: Duration,
    /// Write the PATH line (the Path row); else only the observers get it.
    line: bool,
    bindings: Vec<Considered>,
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
            bindings: Vec::new(),
            steps_us: Vec::new(),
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
        let took = self.clock.monotonic().saturating_sub(probe.start);
        let notes = NOTES
            .with(|notes| notes.replace(probe.outer))
            .unwrap_or_default();
        let binding = dispatch.binding_ids[cb].clone();
        let (ran, why) = match result {
            Err(text) => (false, Reason::Other { text: text.clone() }),
            Ok(_) => match notes.reasons.into_iter().next() {
                Some(reason) => (false, reason),
                None if dispatch.out_of_range(cb) => (false, Reason::OutOfRange),
                None => (true, Reason::Ran),
            },
        };
        self.steps_us
            .push((format!("binding {}", binding.n), micros(took)));
        if !self.bindings.iter().any(|seen| seen.cb == cb) {
            self.bindings.push(Considered {
                cb,
                reason: BindingReason { binding, ran, why },
                lists: notes.lists,
            });
        }
    }

    /// The record of `event` once its bindings ran.
    pub(super) fn finish(mut self, dispatch: &Dispatch, event: &Event) -> PathRecord {
        dispatch.not_run(&event.key(), &event.mode, &mut self.bindings);
        self.steps_us.push((
            "total".to_owned(),
            micros(self.clock.monotonic().saturating_sub(self.started)),
        ));
        dispatch.record(event, raw_of(event.value), self.bindings, self.steps_us)
    }
}

impl Dispatch {
    /// An axis or hat used as a button whose value is outside its range now.
    pub(super) fn out_of_range(&self, cb: usize) -> bool {
        matches!(
            &self.callbacks[cb].kind,
            Some(CallbackKind::Virtual { button, .. }) if !button.is_down()
        )
    }

    /// Adds the bindings of `key` that did not run: the current mode's while paused, and
    /// every other mode's.
    pub(super) fn not_run(&self, key: &InputKey, mode: &str, out: &mut Vec<Considered>) {
        let listed = |out: &[Considered], cb: usize| out.iter().any(|c| c.cb == cb);
        if let Some(&list) = self.lookup.get(mode).and_then(|table| table.get(key)) {
            for &cb in &self.lists[list] {
                if !listed(out, cb) && !self.active && !self.callbacks[cb].always_execute {
                    out.push(Considered::not_run(self, cb, Reason::Paused));
                }
            }
        }
        let current = self
            .lookup
            .get(mode)
            .and_then(|table| table.get(key))
            .copied();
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
                out.push(Considered::not_run(self, cb, why));
            }
        }
    }

    /// The record from the bindings' reasons: the actions and outputs of those that ran, with
    /// those of the lists that ran inside them.
    pub(super) fn record(
        &self,
        event: &Event,
        raw: f64,
        bindings: Vec<Considered>,
        steps_us: Vec<(String, u64)>,
    ) -> PathRecord {
        let mut actions = Vec::new();
        let mut outputs: Vec<String> = Vec::new();
        let (mut vjoy, mut xbox) = (false, false);
        for considered in bindings.iter().filter(|c| c.reason.ran) {
            let mut ran = Vec::new();
            for list in self.actions_of(&considered.reason.binding) {
                ran_actions(list, &considered.lists, &mut ran);
            }
            for (name, action) in ran {
                actions.push(name);
                let output = match (&action.vjoy, &action.xbox) {
                    (Some((device, kind, id)), _) => {
                        vjoy = true;
                        Some(format!("vJoy {device} {} {id}", vjoy_kind(*kind)))
                    }
                    (None, Some((pad, target))) => {
                        xbox = true;
                        Some(format!("Xbox {pad} {target}"))
                    }
                    (None, None) => None,
                };
                if let Some(output) = output.filter(|o| !outputs.contains(o)) {
                    outputs.push(output);
                }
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
            control: control_text(event.event_type, event.identifier),
            raw,
            claim,
            mode: event.mode.clone(),
            bindings: bindings.into_iter().map(|c| c.reason).collect(),
            actions,
            outputs,
            steps_us,
        }
    }

    /// The actions of a binding as the profile names them, with their lists (an axis or hat
    /// used as a button: those of its virtual button's binding).
    fn actions_of<'a>(&'a self, binding: &'a BindingId) -> impl Iterator<Item = &'a [PathAction]> {
        self.callbacks
            .iter()
            .zip(&self.binding_ids)
            .filter(move |(_, id)| *id == binding)
            .map(|(cb, _)| cb.path.as_slice())
    }

    /// The profile's name for a device; its id when the profile lists none.
    pub(super) fn device_label(&self, device_guid: &str) -> String {
        self.device_names
            .get(device_guid)
            .cloned()
            .unwrap_or_else(|| device_guid.to_owned())
    }

    /// What the run observers hear of an event from a device; none for an event the wiring
    /// makes itself (virtual buttons) or one with no device control (the mouse).
    pub(super) fn seen(&self, event: &Event) -> Option<EventSeen> {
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
            index: control_number(event.identifier),
            value: raw_of(event.value),
            keyboard: event.event_type == InputType::Keyboard,
        })
    }

    /// `binding.explain`: the record of `control` of `device` (its id or the profile's name for
    /// it) at `value`, from the tables and the bindings' state now; runs nothing. A device or
    /// a control the running profile does not have (no mode binds the control) is an error.
    pub(super) fn explain(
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
        let mut bindings = Vec::new();
        if let Some(&list) = self
            .lookup
            .get(&event.mode)
            .and_then(|table| table.get(&key))
        {
            for &cb in &self.lists[list] {
                let considered = if !self.active && !self.callbacks[cb].always_execute {
                    Considered::not_run(self, cb, Reason::Paused)
                } else if self.out_of_range(cb) {
                    Considered::not_run(self, cb, Reason::OutOfRange)
                } else {
                    match noting(|| self.actions_explain(cb, event.value)) {
                        (Some(why), _) => Considered::not_run(self, cb, why),
                        (None, notes) => Considered {
                            cb,
                            reason: BindingReason {
                                binding: self.binding_ids[cb].clone(),
                                ran: true,
                                why: Reason::Ran,
                            },
                            lists: notes.lists,
                        },
                    }
                };
                bindings.push(considered);
            }
        }
        self.not_run(&key, &event.mode, &mut bindings);
        Ok(self.record(&event, raw_of(event.value), bindings, Vec::new()))
    }

    /// What the actions of binding `cb` say would stop them at `value` now ([`Action::explain`],
    /// running nothing; the lists they would run are noted). An axis or hat used as a button
    /// asks its virtual button's actions, with the press they would get.
    ///
    /// [`Action::explain`]: super::Action::explain
    fn actions_explain(&self, cb: usize, value: InputValue) -> Option<Reason> {
        let ask = |root: &dyn super::Action, value: InputValue| {
            root.explain(&Value::new(value, ModeType::Native), &self.inputs)
        };
        match &self.callbacks[cb].kind {
            Some(CallbackKind::Actions(root)) => ask(&**root, value),
            Some(CallbackKind::Virtual { .. }) => {
                let binding = &self.binding_ids[cb];
                self.callbacks
                    .iter()
                    .zip(&self.binding_ids)
                    .find_map(|(other, id)| match &other.kind {
                        Some(CallbackKind::Actions(root)) if id == binding => {
                            ask(&**root, InputValue::Button(true))
                        }
                        _ => None,
                    })
            }
            None => None,
        }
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

/// The actions of `list` in order, each named as the profile names it and followed by the
/// actions of the lists it ran (`lists`), with the list names after its own ("Condition (false
/// actions)").
fn ran_actions<'a>(
    list: &'a [PathAction],
    lists: &ListsRan,
    out: &mut Vec<(String, &'a MonitorAction)>,
) {
    for action in list {
        let ran: Vec<&(String, Vec<PathAction>)> = action
            .lists
            .iter()
            .filter(|(tag, _)| lists.iter().any(|(id, t)| *id == action.id && t == tag))
            .collect();
        let name = crate::health::action_name(&action.action.tag);
        if ran.is_empty() {
            out.push((name, &action.action));
            continue;
        }
        let names: Vec<String> = ran.iter().map(|(tag, _)| tag.replace('-', " ")).collect();
        out.push((format!("{name} ({})", names.join(", ")), &action.action));
        for (_, inner) in ran {
            ran_actions(inner, lists, out);
        }
    }
}

/// The value `binding.explain` asks about: given, or a button pressed, an axis centred, a hat
/// pushed north.
fn explain_value(input_type: InputType, value: Option<f64>) -> InputValue {
    match input_type {
        InputType::JoystickAxis => InputValue::Axis(value.unwrap_or(0.0).clamp(-1.0, 1.0)),
        InputType::JoystickHat => InputValue::Hat(hat_of(value.unwrap_or(0.0))),
        _ => InputValue::Button(value.is_none_or(|v| v != 0.0)),
    }
}

/// A hat direction in degrees, north 0 and clockwise; the centre -1.
fn hat_degrees(direction: HatDirection) -> f64 {
    match direction {
        HatDirection::Center => -1.0,
        HatDirection::North => 0.0,
        HatDirection::NorthEast => 45.0,
        HatDirection::East => 90.0,
        HatDirection::SouthEast => 135.0,
        HatDirection::South => 180.0,
        HatDirection::SouthWest => 225.0,
        HatDirection::West => 270.0,
        HatDirection::NorthWest => 315.0,
    }
}

/// The direction nearest `degrees`; below 0 the centre.
fn hat_of(degrees: f64) -> HatDirection {
    const AROUND: [HatDirection; 8] = [
        HatDirection::North,
        HatDirection::NorthEast,
        HatDirection::East,
        HatDirection::SouthEast,
        HatDirection::South,
        HatDirection::SouthWest,
        HatDirection::West,
        HatDirection::NorthWest,
    ];
    if degrees < 0.0 || !degrees.is_finite() {
        return HatDirection::Center;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a finite angle from 0 up, rounded to one of eight steps"
    )]
    let step = ((degrees % 360.0) / 45.0).round() as usize % 8;
    AROUND[step]
}

/// A value as a number: an axis as it is, a button 1 or 0, a hat in degrees.
pub(super) fn raw_of(value: InputValue) -> f64 {
    match value {
        InputValue::Axis(v) => v,
        InputValue::Button(pressed) => f64::from(u8::from(pressed)),
        InputValue::Hat(direction) => hat_degrees(direction),
    }
}

/// A control's number: a key as the profile stores it (`extended << 8 | scan code`).
fn control_number(identifier: InputId) -> u32 {
    match identifier {
        InputId::Index(n) => n,
        InputId::Key {
            scan_code,
            extended,
        } => (u32::from(extended) << 8) | scan_code,
    }
}

/// "button 3", "axis 2", "hat 1", "key 30".
pub(super) fn control_text(input_type: InputType, identifier: InputId) -> String {
    let word = match input_type {
        InputType::JoystickAxis => "axis",
        InputType::JoystickButton => "button",
        InputType::JoystickHat => "hat",
        InputType::Keyboard => "key",
        InputType::Mouse => "mouse",
        InputType::VirtualButton => "virtual button",
        InputType::Invalid => "input",
    };
    format!("{word} {}", control_number(identifier))
}

/// The reverse of [`control_text`] for the controls `binding.explain` takes.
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

/// A vJoy output's kind from the Input Monitor's input-type number.
fn vjoy_kind(kind: i64) -> &'static str {
    match kind {
        2 => "axis",
        4 => "hat",
        _ => "button",
    }
}

impl PathRecord {
    /// The PATH line's detail (01 S225: control, then the steps, ` · ` between).
    pub fn line_text(&self) -> String {
        let value = if self.control.starts_with("axis") {
            format!("{:+.3}", self.raw)
        } else if self.control.starts_with("hat") {
            hat_of(self.raw).name().to_owned()
        } else {
            format!("{}", self.raw)
        };
        let claim = match &self.claim {
            ClaimStep::Free => "claim free".to_owned(),
            ClaimStep::Claimed { by } => format!("claimed by {by}"),
            ClaimStep::NoClaimStep => "no claim step".to_owned(),
        };
        let mut parts = vec![
            format!("{} = {value}", self.control),
            claim,
            format!("mode {}", self.mode),
        ];
        if self.bindings.is_empty() {
            parts.push("no binding".to_owned());
        }
        for reason in &self.bindings {
            parts.push(format!(
                "binding {} ({}) {}",
                reason.binding.n,
                reason.binding.mode,
                reason.why.text()
            ));
        }
        if !self.actions.is_empty() {
            parts.push(self.actions.join(", "));
        }
        if !self.outputs.is_empty() {
            parts.push(self.outputs.join(", "));
        }
        if let Some((_, us)) = self.steps_us.iter().find(|(step, _)| step == "total") {
            #[allow(
                clippy::cast_precision_loss,
                reason = "microseconds of one input, far below 2^52"
            )]
            let ms = *us as f64 / 1000.0;
            parts.push(format!("{ms:.2} ms"));
        }
        parts.join(" · ")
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
