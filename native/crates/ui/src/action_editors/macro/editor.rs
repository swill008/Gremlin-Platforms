// SPDX-License-Identifier: GPL-3.0-only

//! [`MacroEditor`]: the step list, the repeat and record settings and the recording flow.

use std::collections::BTreeMap;

use gremlin_core::device_class::{UUID_LOGICAL_DEVICE, UUID_OSC};
use gremlin_core::event::UUID_VIRTUAL;
use gremlin_core::py_repr::float_repr;

use super::*;
use crate::action_editors::{py_repr_str, Effect, Outcome, SlotError};

/// The editor of one Macro action.
pub struct MacroEditor {
    pub(super) steps: Vec<Step>,
    pub(super) repeat_mode: Repeat,
    pub(super) count: i64,
    pub(super) delay: f64,
    pub(super) exclusive: bool,
    pub(super) preemptive: bool,
    events_to_record: Vec<It>,
    record_timings: bool,
    rec: Recorder,
    out: Vec<Effect>,
}

fn note(out: &mut Vec<Effect>, changed: bool) {
    if changed {
        out.push(Effect::EditNoted);
    }
}

fn lists_text(types: &[It]) -> String {
    let items: Vec<String> = types.iter().map(|t| format!("'{}'", t.short())).collect();
    format!("[{}]", items.join(", "))
}

fn bool_text(b: bool) -> &'static str {
    if b {
        "True"
    } else {
        "False"
    }
}

impl MacroEditor {
    /// The editor of a macro with these steps. `events_to_record` and `record_timings` are
    /// the Configuration's `record-event-types` and `record-timings`; `holder` is the
    /// recorder's input-highlighting holder name (`record-N`).
    pub fn new(
        steps: Vec<Step>,
        events_to_record: Vec<It>,
        record_timings: bool,
        config: RecordConfig,
        holder: &str,
    ) -> Self {
        MacroEditor {
            steps,
            repeat_mode: Repeat::Single,
            count: 1,
            delay: 0.1,
            exclusive: false,
            preemptive: false,
            events_to_record,
            record_timings,
            rec: Recorder {
                holder: holder.to_owned(),
                config,
                recording: false,
                valid: Vec::new(),
                aliased: false,
                timings: false,
                last_event_ns: 0,
                trackers: Vec::new(),
                osc_recording: false,
            },
            out: Vec::new(),
        }
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Takes in the macro's data as it is now (the action's data stays in the backend; the
    /// recorder's state and the record settings stay here).
    pub fn adopt(&mut self, steps: Vec<Step>, repeat: (Repeat, i64, f64), flags: (bool, bool)) {
        self.steps = steps;
        (self.repeat_mode, self.count, self.delay) = repeat;
        (self.exclusive, self.preemptive) = flags;
    }

    /// The Configuration's axis settings as they are now (Python read them each time it
    /// made an axis's tracker).
    pub fn set_record_config(&mut self, config: RecordConfig) {
        self.rec.config = config;
    }

    /// `isRecording`.
    pub fn is_recording(&self) -> bool {
        self.rec.recording
    }

    /// The input types recorded (`record-event-types`).
    pub fn events_to_record(&self) -> &[It] {
        &self.events_to_record
    }

    /// `recordTimings`.
    pub fn record_timings(&self) -> bool {
        self.record_timings
    }

    /// The recorder's input-highlighting holder name (`record-N`).
    pub fn holder(&self) -> &str {
        &self.rec.holder
    }

    /// The time of the last recorded step (`_last_event_time`), 0 for none yet.
    pub fn last_event_ns(&self) -> i64 {
        self.rec.last_event_ns
    }

    /// Puts back the time of the last recorded step (a step Python never appended).
    pub fn set_last_event_ns(&mut self, ns: i64) {
        self.rec.last_event_ns = ns;
    }

    /// The macro's `repeat_data`: count and delay as stored (`repeatCount` shows 1 and
    /// `repeatDelay` 0.0 where the mode doesn't use them).
    pub fn repeat_data(&self) -> (Repeat, i64, f64) {
        (self.repeat_mode, self.count, self.delay)
    }

    pub fn flags(&self) -> (bool, bool) {
        (self.exclusive, self.preemptive)
    }

    fn finish<T>(&mut self, result: Result<T, SlotError>) -> Outcome<T> {
        if let Err(SlotError {
            logged: Some(message),
            ..
        }) = &result
        {
            self.out.push(Effect::Log("ERROR", message.clone()));
        }
        Outcome {
            effects: std::mem::take(&mut self.out),
            result,
        }
    }

    fn changed(&mut self) {
        self.out.push(Effect::ActionsChanged);
        self.out.push(Effect::Signal("changed"));
    }

    fn recording_changed(&mut self) {
        self.out.push(Effect::ActionsChanged);
        self.out.push(Effect::Signal("recordingChanged"));
    }

    // ---- the macro's own properties ----

    /// The macro model's property, as text (errors as `ERR:class:text`).
    pub fn macro_props(&self) -> BTreeMap<String, String> {
        let has = |t| self.events_to_record.contains(&t);
        let b = |v: bool| bool_text(v).to_owned();
        let mut m = BTreeMap::new();
        let count = if self.repeat_mode == Repeat::Count {
            self.count
        } else {
            1
        };
        let delay = if self.repeat_mode == Repeat::Single {
            0.0
        } else {
            self.delay
        };
        m.insert("repeatCount".to_owned(), count.to_string());
        m.insert("repeatDelay".to_owned(), float_repr(delay));
        m.insert(
            "repeatMode".to_owned(),
            py_repr_str(self.repeat_mode.name()),
        );
        m.insert("isExclusive".to_owned(), b(self.exclusive));
        m.insert("isPreemptive".to_owned(), b(self.preemptive));
        m.insert("isRecording".to_owned(), b(self.rec.recording));
        m.insert("recordKeyboard".to_owned(), b(has(It::Keyboard)));
        m.insert("recordMouse".to_owned(), b(has(It::Mouse)));
        m.insert("recordJoystickButton".to_owned(), b(has(It::Button)));
        m.insert("recordJoystickAxis".to_owned(), b(has(It::Axis)));
        m.insert("recordJoystickHat".to_owned(), b(has(It::Hat)));
        m.insert("recordTimings".to_owned(), b(self.record_timings));
        m
    }

    /// Sets a macro property (`repeatCount`, `repeatDelay`, `repeatMode`, `isExclusive`,
    /// `isPreemptive`, `record*`, `recordTimings`).
    pub fn set_prop(&mut self, name: &str, value: Prop) -> Outcome {
        self.out.clear();
        let result = self.set_prop_inner(name, value);
        self.finish(result)
    }

    fn set_prop_inner(&mut self, name: &str, value: Prop) -> Result<(), SlotError> {
        match (name, value) {
            ("repeatCount", Prop::I(v)) => {
                if self.repeat_mode == Repeat::Count && v != self.count {
                    self.out.push(Effect::EditNoted);
                    self.count = v;
                    self.changed();
                }
            }
            ("repeatDelay", Prop::F(v)) => {
                if self.repeat_mode != Repeat::Single && v != self.delay {
                    self.out.push(Effect::EditNoted);
                    self.delay = v;
                    self.changed();
                }
            }
            ("repeatMode", Prop::S(v)) => {
                let mode = Repeat::lookup(&v)?;
                if mode != self.repeat_mode {
                    self.out.push(Effect::EditNoted);
                    self.repeat_mode = mode;
                    self.changed();
                }
            }
            ("isExclusive", Prop::B(v)) => {
                if v != self.exclusive {
                    self.out.push(Effect::EditNoted);
                    self.exclusive = v;
                    self.changed();
                }
            }
            ("isPreemptive", Prop::B(v)) => {
                if v != self.preemptive {
                    self.out.push(Effect::EditNoted);
                    self.preemptive = v;
                    self.changed();
                }
            }
            ("recordKeyboard", Prop::B(v)) => self.set_record_event(It::Keyboard, v),
            ("recordMouse", Prop::B(v)) => self.set_record_event(It::Mouse, v),
            ("recordJoystickButton", Prop::B(v)) => self.set_record_event(It::Button, v),
            ("recordJoystickAxis", Prop::B(v)) => self.set_record_event(It::Axis, v),
            ("recordJoystickHat", Prop::B(v)) => self.set_record_event(It::Hat, v),
            ("recordTimings", Prop::B(v)) => {
                if v != self.record_timings {
                    self.record_timings = v;
                    self.out.push(Effect::Backend(
                        "config.set",
                        format!("record-timings={}", bool_text(v)),
                    ));
                    self.recording_changed();
                }
            }
            _ => return Err(SlotError::new("AttributeError", "Attribute is read only")),
        }
        Ok(())
    }

    fn set_record_event(&mut self, event_type: It, value: bool) {
        if self.events_to_record.contains(&event_type) == value {
            return;
        }
        if value {
            // appended in place: a recorder that holds the same list sees it too
            self.events_to_record.push(event_type);
            if self.rec.aliased {
                self.rec.valid.push(event_type);
            }
        } else {
            // a new list: the recorder keeps the old one
            self.events_to_record.retain(|t| *t != event_type);
            self.rec.aliased = false;
        }
        self.out.push(Effect::Backend(
            "config.set",
            format!("record-event-types={}", lists_text(&self.events_to_record)),
        ));
        self.recording_changed();
    }

    // ---- the step list ----

    /// `ActionListModel.append`.
    fn append(&mut self, step: Step) {
        let row = self.steps.len();
        self.steps.push(step);
        self.out.push(Effect::NoteEdit);
        self.out
            .push(Effect::Backend("list.rowsInserted", row.to_string()));
        self.out
            .push(Effect::Backend("list.actionAdded", String::new()));
    }

    /// `addAction(name)`: a new step of that kind. A Logical Device or OSC step with
    /// nothing to point at is not added, only the notice shows (D-06-Q15, 118); a vJoy step
    /// with no claimed output is added with its notice.
    pub fn add_action(&mut self, name: &str, world: &dyn World) -> Outcome {
        self.out.clear();
        let result = self.add_action_inner(name, world);
        self.finish(result)
    }

    fn add_action_inner(&mut self, name: &str, world: &dyn World) -> Result<(), SlotError> {
        let kind =
            Kind::lookup(name).ok_or_else(|| SlotError::new("KeyError", py_repr_str(name)))?;
        let mut step = match kind {
            Kind::Joystick => Step::joystick(UUID_INVALID, It::Button, 0, Pv::Bool(true)),
            Kind::Key => Step::key(None, true),
            Kind::Logical => match world.logical_first() {
                None => {
                    self.notify("Add a Logical Device control first.");
                    return Ok(());
                }
                Some((t, id, value)) => {
                    // the constructor sets the number, then its permanent id: both edits
                    self.out.push(Effect::EditNoted);
                    let uid = world.logical_uid(t, id);
                    note(&mut self.out, uid.is_some());
                    let value = if t == It::Button {
                        Pv::Bool(true)
                    } else {
                        value
                    };
                    Step::logical(t, Some(id), uid, value)
                }
            },
            Kind::MouseButton => Step::mouse_button(Mb::Left, true),
            Kind::MouseMotion => Step::mouse_motion(0, 0),
            Kind::Osc => match world.osc_rows().first() {
                None => {
                    self.notify("Add an OSC input first.");
                    return Ok(());
                }
                Some(row) if row.input_type == It::Axis => {
                    Step::osc(Some(&row.uid), It::Axis, Pv::F(0.0))
                }
                Some(row) => Step::osc(Some(&row.uid), It::Button, Pv::Bool(true)),
            },
            Kind::Pause => Step::pause(0.0),
            Kind::VJoy => Step::vjoy(1, It::Button, 1, Pv::Bool(true), Mode::Absolute),
            Kind::Raw => unreachable!("lookup never gives a raw step"),
        };
        let no_claim = kind == Kind::VJoy && !self.start_on_claimed(&mut step, world);
        self.append(step.clone());
        self.changed();
        if no_claim {
            self.notify("Claim an output on a vJoy output module first.");
        }
        Ok(())
    }

    fn notify(&mut self, text: &str) {
        self.out
            .push(Effect::Backend("showNotification", format!("Macro|{text}")));
    }

    /// `_start_on_claimed`: points a new vJoy step at the first claimed output.
    fn start_on_claimed(&mut self, step: &mut Step, world: &dyn World) -> bool {
        let Some((vjoy_id, input_type, input_id)) = world.first_claimed() else {
            return false;
        };
        if input_type != step.input_type {
            self.out.push(Effect::EditNoted);
            step.input_type = input_type;
            let new = match input_type {
                It::Axis => Some(Pv::F(0.0)),
                It::Hat => Some(Pv::Hat(Hat::Center)),
                _ => None,
            };
            if let Some(v) = new {
                note(&mut self.out, step.value != v);
                step.value = v;
            }
        }
        note(&mut self.out, step.vjoy_id != vjoy_id);
        step.vjoy_id = vjoy_id;
        note(&mut self.out, step.input_id != Some(input_id));
        step.input_id = Some(input_id);
        true
    }

    /// `removeStep(index)`: out of range removes nothing (the model still says it changed).
    pub fn remove_step(&mut self, index: i64) -> Outcome {
        self.out.clear();
        if index >= 0 && (index as usize) < self.steps.len() {
            self.steps.remove(index as usize);
            self.out.push(Effect::NoteEdit);
            self.out
                .push(Effect::Backend("list.rowsRemoved", index.to_string()));
        }
        self.changed();
        self.finish(Ok(()))
    }

    /// `dropCallback(target, source, mode)`.
    pub fn drop_callback(&mut self, target: i64, source: i64, mode: &str) -> Outcome {
        self.out.clear();
        let result = match mode {
            "append" => {
                self.move_from_to(source, target + 1);
                Ok(())
            }
            "prepend" => {
                self.move_from_to(source, 0);
                Ok(())
            }
            _ => Err(SlotError::gremlin(format!(
                "Macro: Invalid insertion mode '{mode}'"
            ))),
        };
        if result.is_ok() {
            self.changed();
        }
        self.finish(result)
    }

    /// `ActionListModel.move_from_to`: Qt's `beginMoveRows` refuses a move to the same place
    /// (and Python's `list.insert` clamps a position past the end).
    fn move_from_to(&mut self, source: i64, destination: i64) {
        let len = self.steps.len() as i64;
        if !(0 <= source && source < len) {
            return;
        }
        // Qt (as the golden shows) takes a destination past the end: the step goes last.
        let valid = destination >= 0 && !(destination >= source && destination <= source + 1);
        if !valid {
            return;
        }
        let step = self.steps.remove(source as usize);
        let at = if destination > source {
            destination - 1
        } else {
            destination
        };
        let at = (at as usize).min(self.steps.len());
        self.steps.insert(at, step);
        self.out.push(Effect::NoteEdit);
        self.out.push(Effect::Backend(
            "list.rowsMoved",
            format!("{source}>{destination}"),
        ));
    }

    // ---- recording ----

    /// `startRecording`: nothing when already recording.
    pub fn start_recording(&mut self, world: &dyn World) -> Outcome {
        self.out.clear();
        if !self.rec.recording {
            self.rec.valid = self.events_to_record.clone();
            self.rec.aliased = true;
            self.rec.timings = self.record_timings;
            self.rec.trackers.clear();
            // a new recording has no step before its first one, so no pause
            self.rec.last_event_ns = 0;
            self.rec.recording = true;
            self.out
                .push(Effect::Backend("highlight.hold", self.rec.holder.clone()));
            let valid = &self.rec.valid;
            if valid.contains(&It::Keyboard) {
                self.out
                    .push(Effect::Backend("listener.connect", "keyboard".into()));
            }
            if valid.contains(&It::Mouse) {
                self.out
                    .push(Effect::Backend("mouse_hook.acquire", String::new()));
                self.out
                    .push(Effect::Backend("listener.connect", "mouse".into()));
            }
            if [It::Button, It::Axis, It::Hat]
                .iter()
                .any(|t| valid.contains(t))
            {
                self.out
                    .push(Effect::Backend("listener.connect", "joystick".into()));
                if !world.osc_rows().is_empty() {
                    self.out
                        .push(Effect::Backend("osc.add_recorder", String::new()));
                    self.rec.osc_recording = true;
                }
            }
            self.recording_changed();
        }
        self.finish(Ok(()))
    }

    /// `stopRecording`: nothing when not recording.
    pub fn stop_recording(&mut self) -> Outcome {
        self.out.clear();
        if self.rec.recording {
            for name in ["keyboard", "mouse", "joystick"] {
                self.out
                    .push(Effect::Backend("listener.disconnect", name.into()));
            }
            if self.rec.valid.contains(&It::Mouse) {
                self.out
                    .push(Effect::Backend("mouse_hook.release", String::new()));
            }
            if self.rec.osc_recording {
                self.out
                    .push(Effect::Backend("osc.remove_recorder", String::new()));
                self.rec.osc_recording = false;
            }
            self.out.push(Effect::Backend(
                "highlight.release",
                self.rec.holder.clone(),
            ));
            self.rec.recording = false;
            self.recording_changed();
        }
        self.finish(Ok(()))
    }

    /// `_queue_event_recording`: true when the event is to be recorded on the next
    /// zero-delay timer turn (false: made by the program, not the hardware).
    pub fn queue_event(&self, event: &Event) -> bool {
        !event.synthetic
    }

    /// `_record_event`: the step the event becomes, appended (with the pause before it when
    /// timings are on).
    pub fn record_event(&mut self, event: &Event, now_ns: i64, world: &dyn World) -> Outcome {
        self.record_event_with(event, &mut Fixed(now_ns), world)
    }

    /// [`Self::record_event`] reading the clocks only where Python did: the program clock
    /// for an axis's tracker, `time.monotonic_ns()` when a step is appended.
    pub fn record_event_with(
        &mut self,
        event: &Event,
        clocks: &mut dyn Clocks,
        world: &dyn World,
    ) -> Outcome {
        self.out.clear();
        let result = self.record_event_inner(event, clocks, world);
        self.finish(result)
    }

    fn record_event_inner(
        &mut self,
        event: &Event,
        clocks: &mut dyn Clocks,
        world: &dyn World,
    ) -> Result<(), SlotError> {
        if !self.rec.recording || !self.rec.valid.contains(&event.kind.input_type()) {
            return Ok(());
        }
        // not the program's own devices; OSC inputs come from the OSC runtime
        if [UUID_LOGICAL_DEVICE, UUID_VIRTUAL, UUID_OSC].contains(&event.guid.as_str()) {
            return Ok(());
        }
        if let EventKind::Axis { id, value } = &event.kind {
            let key = TrackerKey::Axis(event.guid.clone(), *id);
            if !self.axis_significant(key, *value, clocks) {
                return Ok(());
            }
        }
        let step = match &event.kind {
            EventKind::Key { scan, ext, pressed } => match world.key(*scan, *ext) {
                Ok(key) => Step::key(Some(key), *pressed),
                Err(message) => {
                    self.out.push(Effect::Log("WARNING", message.clone()));
                    return Err(SlotError {
                        class: "KeyboardError",
                        text: py_repr_str(&message),
                        logged: Some(message),
                    });
                }
            },
            EventKind::Mouse { button, pressed } => Step::mouse_button(*button, *pressed),
            EventKind::Button { id, pressed } => {
                Step::joystick(&event.guid, It::Button, *id, Pv::Bool(*pressed))
            }
            EventKind::Axis { id, value } => {
                Step::joystick(&event.guid, It::Axis, *id, Pv::F(*value))
            }
            EventKind::Hat { id, value } => {
                Step::joystick(&event.guid, It::Hat, *id, Pv::Hat(*value))
            }
            EventKind::Other(_) => return Ok(()),
        };
        self.append_recorded(step, clocks);
        Ok(())
    }

    /// `_record_osc`: one matched OSC input event (`kind` "axis" or anything else for a
    /// button).
    pub fn record_osc(&mut self, uid: &str, kind: &str, value: f64, now_ns: i64) -> Outcome {
        self.record_osc_with(uid, kind, value, &mut Fixed(now_ns))
    }

    /// [`Self::record_osc`] reading the clocks only where Python did.
    pub fn record_osc_with(
        &mut self,
        uid: &str,
        kind: &str,
        value: f64,
        clocks: &mut dyn Clocks,
    ) -> Outcome {
        self.out.clear();
        if self.rec.recording {
            if kind == "axis" {
                if self.rec.valid.contains(&It::Axis)
                    && self.axis_significant(TrackerKey::Osc(uid.to_owned()), value, clocks)
                {
                    self.append_recorded(Step::osc(Some(uid), It::Axis, Pv::F(value)), clocks);
                }
            } else if self.rec.valid.contains(&It::Button) {
                self.append_recorded(
                    Step::osc(Some(uid), It::Button, Pv::Bool(value != 0.0)),
                    clocks,
                );
            }
        }
        self.finish(Ok(()))
    }

    /// The tracker of an axis: a first event makes it (and counts); later ones must be a
    /// significant change.
    fn axis_significant(&mut self, key: TrackerKey, value: f64, clocks: &mut dyn Clocks) -> bool {
        let now = clocks.monotonic();
        if let Some((_, tracker)) = self.rec.trackers.iter_mut().find(|(k, _)| *k == key) {
            return tracker.is_significant(value, now);
        }
        let cfg = self.rec.config;
        self.rec.trackers.push((
            key,
            Tracker {
                last_time: now,
                last_value: value,
                min_change: cfg.min_change,
                min_interval: cfg.min_interval,
            },
        ));
        true
    }

    fn append_recorded(&mut self, step: Step, clocks: &mut dyn Clocks) {
        let now_ns = clocks.monotonic_ns();
        if self.rec.timings && self.rec.last_event_ns > 0 {
            let pause = (now_ns - self.rec.last_event_ns) as f64 / 1e9;
            self.append(Step::pause(pause));
        }
        self.rec.last_event_ns = now_ns;
        self.append(step);
    }

    // ---- the step models ----

    /// A step model's properties, as text (an error as `ERR:class:text`).
    pub fn step_props(&self, i: usize, world: &dyn World) -> BTreeMap<String, String> {
        let s = &self.steps[i];
        let mut m = BTreeMap::new();
        let b = |v: bool| bool_text(v).to_owned();
        let txt = |v: &str| py_repr_str(v);
        let err = |e: SlotError| format!("ERR:{}:{}", e.class, e.text);
        let mut put = |k: &str, v: String| {
            m.insert(k.to_owned(), v);
        };
        let pressed = |s: &Step| match s.input_type == It::Button {
            true => s.value.text(),
            false => "False".to_owned(),
        };
        let axis = |s: &Step| {
            if s.input_type == It::Axis {
                s.value.text()
            } else {
                "0.0".to_owned()
            }
        };
        match s.kind {
            Kind::Joystick => {
                put("inputType", txt(s.input_type.short()));
                put(
                    "label",
                    txt(&if s.device_guid == UUID_INVALID {
                        String::new()
                    } else {
                        world.joystick_label(&s.device_guid, s.input_type, s.input_id.unwrap_or(0))
                    }),
                );
                put("isPressed", pressed(s));
                put("axisValue", axis(s));
                put(
                    "hatDirection",
                    if s.input_type == It::Hat {
                        s.value.hat_text().map_or_else(err, txt)
                    } else {
                        txt("center")
                    },
                );
            }
            Kind::Key => {
                put("isPressed", b(s.pressed));
                put("key", txt(s.key.as_ref().map_or("", |k| k.name.as_str())));
            }
            Kind::Logical => {
                let (t, id) = self.shown_logical(s, world);
                put(
                    "logicalInputIdentifier",
                    format!(
                        "Identifier({},{},{})",
                        UUID_LOGICAL_DEVICE,
                        t.text(),
                        id.map_or("None".to_owned(), |n| n.to_string())
                    ),
                );
                put("inputType", txt(s.input_type.short()));
                put("needsControl", b(s.input_id.is_none()));
                put("isPressed", pressed(s));
                put("axisValue", axis(s));
                put("axisMode", txt(s.axis_mode.short()));
                put(
                    "hatDirection",
                    if s.input_type == It::Hat {
                        s.value.hat_text().map_or_else(err, txt)
                    } else {
                        txt("")
                    },
                );
            }
            Kind::Osc => {
                let rows = world.osc_rows();
                let choices: Vec<String> = rows
                    .iter()
                    .filter(|r| matches!(r.input_type, It::Button | It::Axis))
                    .map(|r| {
                        format!(
                            "{{'value': {}, 'text': {}, 'type': {}}}",
                            txt(&r.uid),
                            txt(&r.label),
                            txt(r.input_type.short())
                        )
                    })
                    .collect();
                put("inputChoices", format!("[{}]", choices.join(", ")));
                put("inputUid", txt(s.uid.as_deref().unwrap_or("")));
                let row_type = osc_type(s, &rows);
                put("inputType", txt(row_type.short()));
                put("needsInput", b(s.uid.is_none()));
                put(
                    "isMissing",
                    b(s.uid.is_some() && osc_row(s, &rows).is_none()),
                );
                put(
                    "isPressed",
                    if row_type == It::Button {
                        b(s.value.truthy())
                    } else {
                        "False".to_owned()
                    },
                );
                put(
                    "axisValue",
                    if row_type == It::Axis {
                        float_repr(s.value.float())
                    } else {
                        "0.0".to_owned()
                    },
                );
            }
            Kind::MouseButton => {
                put("isPressed", b(s.pressed));
                put("button", txt(s.button.short()));
            }
            Kind::MouseMotion => {
                put("dx", s.dx.to_string());
                put("dy", s.dy.to_string());
            }
            Kind::Pause => put("duration", float_repr(s.duration)),
            Kind::VJoy => {
                put("inputType", txt(s.input_type.short()));
                put(
                    "inputId",
                    s.input_id.map_or("None".to_owned(), |n| n.to_string()),
                );
                put("vjoyId", s.vjoy_id.to_string());
                put("isPressed", pressed(s));
                put("axisValue", axis(s));
                put("axisMode", txt(s.axis_mode.short()));
                put(
                    "hatDirection",
                    if s.input_type == It::Hat {
                        s.value.hat_text().map_or_else(err, txt)
                    } else {
                        txt("")
                    },
                );
            }
            Kind::Raw => put("problem", txt(&s.problem)),
        }
        m
    }

    /// `_shown_logical`: the current type and number of the control the stored id names;
    /// the saved ones when it is missing or unset.
    pub(super) fn shown_logical(&self, s: &Step, world: &dyn World) -> (It, Option<i64>) {
        shown_logical(s, world)
    }

    /// The step model's setter for a property (QML or a slot call).
    pub fn step_set(&mut self, i: usize, name: &str, value: Prop, world: &dyn World) -> Outcome {
        self.out.clear();
        let result = if i < self.steps.len() {
            self.step_set_inner(i, name, value, world)
        } else {
            Err(SlotError::index())
        };
        self.finish(result)
    }

    fn step_changed(&mut self, i: usize) {
        self.out.push(Effect::ItemSignal("step.changed", i));
    }

    fn step_set_inner(
        &mut self,
        i: usize,
        name: &str,
        value: Prop,
        world: &dyn World,
    ) -> Result<(), SlotError> {
        let kind = self.steps[i].kind;
        match (kind, name, value) {
            (Kind::Raw, "problem", _) => {
                return Err(SlotError::new("AttributeError", "Attribute is read only"))
            }
            // the joystick step: no type guards
            (Kind::Joystick, "isPressed", Prop::B(v)) => self.set_value(i, Pv::Bool(v), None),
            (Kind::Joystick, "axisValue", Prop::F(v)) => self.set_value(i, Pv::F(v), None),
            (Kind::Joystick, "hatDirection", Prop::S(v)) => {
                let d = Hat::from_text(&v)?;
                self.set_value(i, Pv::Hat(d), None);
            }
            (Kind::Key, "isPressed", Prop::B(v)) | (Kind::MouseButton, "isPressed", Prop::B(v)) => {
                if v != self.steps[i].pressed {
                    self.out.push(Effect::EditNoted);
                    self.steps[i].pressed = v;
                    self.step_changed(i);
                }
            }
            (Kind::MouseMotion, "dx", Prop::I(v)) => {
                if v != self.steps[i].dx {
                    self.out.push(Effect::EditNoted);
                    self.steps[i].dx = v;
                    self.step_changed(i);
                }
            }
            (Kind::MouseMotion, "dy", Prop::I(v)) => {
                if v != self.steps[i].dy {
                    self.out.push(Effect::EditNoted);
                    self.steps[i].dy = v;
                    self.step_changed(i);
                }
            }
            (Kind::Pause, "duration", Prop::F(v)) => {
                if v != self.steps[i].duration {
                    self.out.push(Effect::EditNoted);
                    self.steps[i].duration = v;
                    self.step_changed(i);
                }
            }
            (Kind::Logical | Kind::VJoy, "isPressed", Prop::B(v)) => {
                if self.steps[i].input_type == It::Button {
                    self.set_value(i, Pv::Bool(v), None);
                }
            }
            (Kind::Logical | Kind::VJoy, "axisValue", Prop::F(v)) => {
                if self.steps[i].input_type == It::Axis {
                    self.set_value(i, Pv::F(v), None);
                }
            }
            (Kind::Logical | Kind::VJoy, "axisMode", Prop::S(v)) => {
                let mode = Mode::from_text(&v)?;
                if mode != self.steps[i].axis_mode {
                    self.out.push(Effect::EditNoted);
                    self.steps[i].axis_mode = mode;
                    self.step_changed(i);
                }
            }
            (Kind::Logical | Kind::VJoy, "hatDirection", Prop::S(v)) => {
                if self.steps[i].input_type == It::Hat {
                    let d = Hat::from_text(&v)?;
                    self.set_value(i, Pv::Hat(d), None);
                }
            }
            (Kind::Logical, "logicalInputIdentifier", Prop::Ident(t, id)) => {
                self.set_logical_identifier(i, t, id, world);
            }
            (Kind::VJoy, "inputType", Prop::S(v)) => {
                let t = It::from_text(&v)?;
                if t != self.steps[i].input_type {
                    self.out.push(Effect::EditNoted);
                    self.steps[i].input_type = t;
                    if let Some(start) = t.start_value() {
                        self.set_value(i, start, Some(()));
                    }
                    self.step_changed(i);
                }
            }
            (Kind::VJoy, "inputId", Prop::I(v)) => {
                if Some(v) != self.steps[i].input_id {
                    self.out.push(Effect::EditNoted);
                    self.steps[i].input_id = Some(v);
                    self.step_changed(i);
                }
            }
            (Kind::VJoy, "vjoyId", Prop::I(v)) => {
                if v != self.steps[i].vjoy_id {
                    self.out.push(Effect::EditNoted);
                    self.steps[i].vjoy_id = v;
                    self.step_changed(i);
                }
            }
            (Kind::Osc, "inputUid", Prop::S(uid)) => self.set_osc_uid(i, &uid, world),
            (Kind::Osc, "isPressed", Prop::B(v)) => {
                let rows = world.osc_rows();
                let s = &self.steps[i];
                if osc_type(s, &rows) == It::Button && Pv::Bool(v) != s.value {
                    self.set_value(i, Pv::Bool(v), None);
                }
            }
            (Kind::Osc, "axisValue", Prop::F(v)) => {
                let rows = world.osc_rows();
                let s = &self.steps[i];
                if osc_type(s, &rows) == It::Axis && Pv::F(v) != s.value {
                    self.set_value(i, Pv::F(v), None);
                }
            }
            _ => return Err(SlotError::new("AttributeError", "Attribute is read only")),
        }
        Ok(())
    }

    /// Assigns the step's value (a note when it differs) and, unless `quiet`, says the
    /// step changed.
    fn set_value(&mut self, i: usize, v: Pv, quiet: Option<()>) {
        let s = &mut self.steps[i];
        if quiet.is_some() {
            // inside a larger setter: the value is set (noted) and the setter says changed
            note(&mut self.out, s.value != v);
            s.value = v;
            return;
        }
        if v != s.value {
            self.out.push(Effect::EditNoted);
            s.value = v;
            self.step_changed(i);
        }
    }

    /// `OscActionModel._set_input_uid`.
    fn set_osc_uid(&mut self, i: usize, uid: &str, world: &dyn World) {
        let rows = world.osc_rows();
        let row = if uid.is_empty() {
            None
        } else {
            rows.iter().find(|r| r.uid == uid)
        };
        let Some(row) = row else { return };
        if Some(uid) == self.steps[i].uid.as_deref() {
            return;
        }
        let s = &mut self.steps[i];
        self.out.push(Effect::EditNoted);
        s.uid = Some(row.uid.clone());
        if row.input_type != s.input_type {
            self.out.push(Effect::EditNoted);
            s.input_type = row.input_type;
            let value = if row.input_type == It::Axis {
                Pv::F(0.0)
            } else {
                Pv::Bool(true)
            };
            note(&mut self.out, s.value != value);
            s.value = value;
        }
        self.step_changed(i);
    }

    /// `_set_logical_input_identifier`: the step points at the chosen control's permanent
    /// id.
    fn set_logical_identifier(&mut self, i: usize, t: It, id: i64, world: &dyn World) {
        let uid = world.logical_uid(t, id);
        let s = &mut self.steps[i];
        if t == s.input_type && Some(id) == s.input_id && uid == s.uid {
            return;
        }
        // `input_id` setter: the number, then the permanent id it points at
        note(&mut self.out, s.input_id != Some(id));
        s.input_id = Some(id);
        let repoint = |s: &mut Step, out: &mut Vec<Effect>| {
            let new = s.input_id.and_then(|n| world.logical_uid(s.input_type, n));
            note(out, new != s.uid);
            s.uid = new;
        };
        repoint(s, &mut self.out);
        if t != s.input_type {
            note(&mut self.out, true);
            s.input_type = t;
            repoint(s, &mut self.out);
            if let Some(start) = t.start_value() {
                note(&mut self.out, s.value != start);
                s.value = start;
            }
        }
        // `_store_logical_uid`: `uid or None`
        let stored = uid.filter(|u| !u.is_empty());
        note(&mut self.out, stored != s.uid);
        s.uid = stored;
        self.step_changed(i);
    }

    /// `updateJoystick(data)`: the first event's device, type and number; the value starts
    /// at the new type's start value. Nothing recorded (Esc held): nothing changes.
    pub fn update_joystick(&mut self, i: usize, data: &[Event]) -> Outcome {
        self.out.clear();
        let result = if i >= self.steps.len() {
            Err(SlotError::index())
        } else {
            if let Some(first) = data.first() {
                let (t, id) = match &first.kind {
                    EventKind::Button { id, .. }
                    | EventKind::Axis { id, .. }
                    | EventKind::Hat { id, .. } => (first.kind.input_type(), Some(*id)),
                    other => (other.input_type(), None),
                };
                let s = &mut self.steps[i];
                note(&mut self.out, s.device_guid != first.guid);
                s.device_guid = first.guid.clone();
                note(&mut self.out, s.input_type != t);
                s.input_type = t;
                note(&mut self.out, s.input_id != id);
                s.input_id = id;
                if let Some(start) = t.start_value() {
                    note(&mut self.out, s.value != start);
                    s.value = start;
                }
                self.step_changed(i);
            }
            Ok(())
        };
        self.finish(result)
    }

    /// `updateKey(data)`: the first recorded key.
    pub fn update_key(&mut self, i: usize, data: &[Event], world: &dyn World) -> Outcome {
        self.out.clear();
        let result = if i >= self.steps.len() {
            Err(SlotError::index())
        } else if let Some(Event {
            kind: EventKind::Key { scan, ext, .. },
            ..
        }) = data.first()
        {
            match world.key(*scan, *ext) {
                Ok(key) => {
                    let s = &mut self.steps[i];
                    note(&mut self.out, s.key.as_ref() != Some(&key));
                    s.key = Some(key);
                    self.step_changed(i);
                    Ok(())
                }
                Err(message) => {
                    self.out.push(Effect::Log("WARNING", message.clone()));
                    Err(SlotError {
                        class: "KeyboardError",
                        text: py_repr_str(&message),
                        logged: Some(message),
                    })
                }
            }
        } else {
            Ok(())
        };
        self.finish(result)
    }

    /// `updateButton(data)`: the first recorded mouse button.
    pub fn update_button(&mut self, i: usize, data: &[Event]) -> Outcome {
        self.out.clear();
        let result = if i >= self.steps.len() {
            Err(SlotError::index())
        } else {
            if let Some(Event {
                kind: EventKind::Mouse { button, .. },
                ..
            }) = data.first()
            {
                let s = &mut self.steps[i];
                note(&mut self.out, s.button != *button);
                s.button = *button;
                self.step_changed(i);
            }
            Ok(())
        };
        self.finish(result)
    }
}
