// SPDX-License-Identifier: GPL-3.0-only

//! One macro step, the repeat modes, the setter values, the recorded events and the
//! recorder's state.

use std::collections::BTreeMap;

use gremlin_core::py_repr::float_repr;

use super::*;
use crate::action_editors::{py_repr_str, SlotError};

/// One macro step (the action's fields; which are used depends on the kind).
#[derive(Clone, Debug)]
pub struct Step {
    pub kind: Kind,
    /// Joystick: the device.
    pub device_guid: String,
    pub input_type: It,
    pub input_id: Option<i64>,
    pub value: Pv,
    pub axis_mode: Mode,
    /// vJoy: the device number.
    pub vjoy_id: i64,
    /// Logical Device and OSC: the control's permanent id.
    pub uid: Option<String>,
    /// Key step.
    pub key: Option<Key>,
    /// Key and mouse button steps.
    pub pressed: bool,
    pub button: Mb,
    pub dx: i64,
    pub dy: i64,
    pub duration: f64,
    /// A step kept as saved: why it does nothing.
    pub problem: String,
}

impl Step {
    fn blank(kind: Kind) -> Step {
        Step {
            kind,
            device_guid: UUID_INVALID.to_owned(),
            input_type: It::Button,
            input_id: Some(0),
            value: Pv::Bool(true),
            axis_mode: Mode::Absolute,
            vjoy_id: 1,
            uid: None,
            key: None,
            pressed: true,
            button: Mb::Left,
            dx: 0,
            dy: 0,
            duration: 0.0,
            problem: String::new(),
        }
    }

    pub fn joystick(guid: &str, input_type: It, input_id: i64, value: Pv) -> Step {
        Step {
            device_guid: guid.to_owned(),
            input_type,
            input_id: Some(input_id),
            value,
            ..Step::blank(Kind::Joystick)
        }
    }

    pub fn key(key: Option<Key>, pressed: bool) -> Step {
        Step {
            key,
            pressed,
            ..Step::blank(Kind::Key)
        }
    }

    /// `LogicalDeviceAction(type, id, value)` as read from a profile (uid as saved).
    pub fn logical(input_type: It, input_id: Option<i64>, uid: Option<String>, value: Pv) -> Step {
        Step {
            input_type,
            input_id,
            uid,
            value,
            ..Step::blank(Kind::Logical)
        }
    }

    pub fn osc(uid: Option<&str>, input_type: It, value: Pv) -> Step {
        Step {
            uid: uid.filter(|u| !u.is_empty()).map(str::to_owned),
            input_type,
            value,
            ..Step::blank(Kind::Osc)
        }
    }

    pub fn mouse_button(button: Mb, pressed: bool) -> Step {
        Step {
            button,
            pressed,
            ..Step::blank(Kind::MouseButton)
        }
    }

    pub fn mouse_motion(dx: i64, dy: i64) -> Step {
        Step {
            dx,
            dy,
            ..Step::blank(Kind::MouseMotion)
        }
    }

    pub fn pause(duration: f64) -> Step {
        Step {
            duration,
            ..Step::blank(Kind::Pause)
        }
    }

    pub fn vjoy(vjoy_id: i64, input_type: It, input_id: i64, value: Pv, mode: Mode) -> Step {
        Step {
            vjoy_id,
            input_type,
            input_id: Some(input_id),
            value,
            axis_mode: mode,
            ..Step::blank(Kind::VJoy)
        }
    }

    pub fn raw(problem: &str) -> Step {
        Step {
            problem: problem.to_owned(),
            ..Step::blank(Kind::Raw)
        }
    }

    /// The fields as text (the golden files' text: Python's `repr`, members as
    /// `Class.Member`).
    pub fn fields(&self) -> BTreeMap<String, String> {
        let id = |v: Option<i64>| v.map_or("None".to_owned(), |n| n.to_string());
        let uid = |v: &Option<String>| v.as_deref().map_or("None".to_owned(), py_repr_str);
        let mut f = BTreeMap::new();
        let mut put = |k: &str, v: String| {
            f.insert(k.to_owned(), v);
        };
        match self.kind {
            Kind::Joystick => {
                put("device_guid", self.device_guid.clone());
                put("input_type", self.input_type.text());
                put("input_id", id(self.input_id));
                put("value", self.value.text());
                put("axis_mode", self.axis_mode.text());
            }
            Kind::Key => {
                put(
                    "key",
                    self.key.as_ref().map_or("None".to_owned(), Key::text),
                );
                put("is_pressed", Pv::Bool(self.pressed).text());
            }
            Kind::Logical => {
                put("_uid", uid(&self.uid));
                put("_input_type", self.input_type.text());
                put("_input_id", id(self.input_id));
                put("value", self.value.text());
                put("axis_mode", self.axis_mode.text());
            }
            Kind::Osc => {
                put("uid", uid(&self.uid));
                put("input_type", self.input_type.text());
                put("value", self.value.text());
            }
            Kind::MouseButton => {
                put("button", self.button.text());
                put("is_pressed", Pv::Bool(self.pressed).text());
            }
            Kind::MouseMotion => {
                put("dx", self.dx.to_string());
                put("dy", self.dy.to_string());
            }
            Kind::Pause => put("duration", float_repr(self.duration)),
            Kind::VJoy => {
                put("vjoy_id", self.vjoy_id.to_string());
                put("input_type", self.input_type.text());
                put("input_id", id(self.input_id));
                put("value", self.value.text());
                put("axis_mode", self.axis_mode.text());
            }
            Kind::Raw => put("problem", py_repr_str(&self.problem)),
        }
        f
    }
}

/// `MacroRepeatModes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Single,
    Count,
    Toggle,
    Hold,
}

impl Repeat {
    /// `mode.name.lower()`.
    pub fn name(self) -> &'static str {
        match self {
            Repeat::Single => "single",
            Repeat::Count => "count",
            Repeat::Toggle => "toggle",
            Repeat::Hold => "hold",
        }
    }

    /// The member of its name (`Single`, `Count` ...).
    pub fn from_member(name: &str) -> Option<Repeat> {
        [Repeat::Single, Repeat::Count, Repeat::Toggle, Repeat::Hold]
            .into_iter()
            .find(|r| r.name() == name.to_lowercase())
    }

    /// `MacroRepeatModes.lookup`.
    pub(super) fn lookup(value: &str) -> Result<Repeat, SlotError> {
        Ok(match value.to_lowercase().as_str() {
            "single" => Repeat::Single,
            "count" => Repeat::Count,
            "toggle" => Repeat::Toggle,
            "hold" => Repeat::Hold,
            _ => {
                return Err(SlotError::gremlin(format!(
                    "Invalid macro repeat mode: {value}"
                )))
            }
        })
    }
}

/// A value QML sends to a setter, already coerced to the property's type.
#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    B(bool),
    F(f64),
    I(i64),
    S(String),
    /// A `logicalInputIdentifier`: type and number.
    Ident(It, i64),
}

/// A recorded event as the event hook gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub kind: EventKind,
    pub guid: String,
    /// Made by the program (a macro step, a refresh, a hat as buttons): never recorded.
    pub synthetic: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventKind {
    Key {
        scan: u32,
        ext: bool,
        pressed: bool,
    },
    Mouse {
        button: Mb,
        pressed: bool,
    },
    Button {
        id: i64,
        pressed: bool,
    },
    Axis {
        id: i64,
        value: f64,
    },
    Hat {
        id: i64,
        value: Hat,
    },
    /// Any other input type (a virtual button).
    Other(It),
}

impl EventKind {
    pub(super) fn input_type(&self) -> It {
        match self {
            EventKind::Key { .. } => It::Keyboard,
            EventKind::Mouse { .. } => It::Mouse,
            EventKind::Button { .. } => It::Button,
            EventKind::Axis { .. } => It::Axis,
            EventKind::Hat { .. } => It::Hat,
            EventKind::Other(t) => *t,
        }
    }
}

/// `device_helpers.AxisChangeSignificanceTracker` (crossings recorded).
#[derive(Clone, Debug)]
pub(super) struct Tracker {
    pub(super) last_time: f64,
    pub(super) last_value: f64,
    pub(super) min_change: f64,
    pub(super) min_interval: f64,
}

impl Tracker {
    pub(super) fn is_significant(&mut self, new: f64, now: f64) -> bool {
        let time_delta = now - self.last_time;
        let value_delta = (new - self.last_value).abs();
        let zero_crossed = (new > 0.0) != (self.last_value > 0.0);
        let extrema = self.last_value.abs() != 1.0 && new.abs() == 1.0;
        if zero_crossed
            || extrema
            || (time_delta >= self.min_interval && value_delta >= self.min_change)
        {
            self.last_time = now;
            self.last_value = new;
            return true;
        }
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TrackerKey {
    Axis(String, i64),
    Osc(String),
}

/// What the recorder needs from the Configuration (`action.macro.*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordConfig {
    pub min_change: f64,
    pub min_interval: f64,
}

/// `MacroRecorder`.
pub(super) struct Recorder {
    pub(super) holder: String,
    pub(super) config: RecordConfig,
    pub(super) recording: bool,
    /// The recorder's list of event types: the model's own list while it is recording
    /// (`aliased`), until a type is switched off (the model then makes a new list).
    pub(super) valid: Vec<It>,
    pub(super) aliased: bool,
    pub(super) timings: bool,
    pub(super) last_event_ns: i64,
    pub(super) trackers: Vec<(TrackerKey, Tracker)>,
    pub(super) osc_recording: bool,
}
