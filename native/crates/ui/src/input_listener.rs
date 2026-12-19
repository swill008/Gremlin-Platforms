// SPDX-License-Identifier: GPL-3.0-only

//! The input listener's rules (screen 25; moved from `gremlin/ui/util.py`'s
//! `InputListenerModel`, the Record Inputs prompt of `InputListener.qml`, the Keyboard page's
//! Add Key and Search's Listen): which events count, single or multiple inputs, the press and
//! release rules, the Esc rules, and what ends listening.
//!
//! No Qt, no Python. What the program does stays Python's behind [`Effect`]s, which the model
//! carries out in the order given: holding input highlighting, connecting to and
//! disconnecting from the program's event signals (and the shared mouse hook), the 1 s Esc
//! abort timer, and releasing highlighting. The stateful input-thread filters (the
//! synthetic check, the program's own outputs, `JoystickInputSignificant`) and the Esc timer
//! decision stay in Python's relay (`rust_install._ListenerRelay`); it forwards each event that
//! passed as one call below. The rules are compared with the real Python class over a recorded
//! script (`testdata/golden.json`, written by `testdata/gen_golden.py` over a frozen copy).

use serde_json::{json, Value};

pub mod relay;
pub mod significance;

/// The listened types by name, as `InputType.to_string` writes them.
const TYPE_NAMES: [&str; 7] = [
    "axis",
    "button",
    "hat",
    "key",
    "mouse",
    "virtual-button",
    "invalid",
];

/// One heard input as the plain map QML gets (`InputListenerModel.plain`): the device's text,
/// the input type's name and the identifier (a key's scan code and extended flag, or the
/// input's number).
#[derive(Debug, Clone)]
pub struct Heard {
    pub guid: String,
    pub event_type: String,
    pub identifier: Vec<i64>,
    /// The hat direction's name (`north` ... `north-west`) when a hat was pressed, kept for the
    /// plugins' `controlPressed` (PLG-HAT-PRESS). Not part of equality or of [`Heard::to_json`]:
    /// the rules count one hat once, whatever direction, as before.
    pub direction: Option<String>,
}

impl PartialEq for Heard {
    fn eq(&self, other: &Self) -> bool {
        self.guid == other.guid
            && self.event_type == other.event_type
            && self.identifier == other.identifier
    }
}

impl Eq for Heard {}

impl Heard {
    /// `{deviceGuid, eventType, identifier}`.
    pub fn to_json(&self) -> Value {
        json!({
            "deviceGuid": self.guid,
            "eventType": self.event_type,
            "identifier": self.identifier,
        })
    }

    /// Reads the relay's text: `{"g": guid, "t": type name, "id": [ints]}`.
    pub fn from_json(v: &Value) -> Option<Heard> {
        Some(Heard {
            guid: v["g"].as_str()?.to_owned(),
            event_type: v["t"].as_str()?.to_owned(),
            identifier: v["id"]
                .as_array()?
                .iter()
                .map(Value::as_i64)
                .collect::<Option<Vec<_>>>()?,
            direction: None,
        })
    }
}

/// What the program does for the listener, in the order the rules list it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// `shared_state.hold_input_highlighting(holder)`.
    Hold,
    /// Connect the program's event signals (and take the shared mouse hook for Mouse).
    Connect,
    /// Cancel the Esc abort timer.
    CancelAbort,
    /// Disconnect them (and let go of the hook); nothing when not listening.
    Disconnect,
    /// `shared_state.release_input_highlighting(holder, LISTEN_RELEASE_DELAY)`.
    Release,
    /// `listeningTerminated(inputs)`: each input once, in press order.
    Terminated(Vec<Heard>),
}

/// What setting `enabled` did: the effects, in order, and whether it changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub changed: bool,
    pub effects: Vec<Effect>,
}

/// The listener's state.
#[derive(Debug, Default)]
pub struct ListenerRules {
    event_types: Vec<String>,
    multiple: bool,
    enabled: bool,
    inputs: Vec<Heard>,
}

impl ListenerRules {
    pub fn new() -> Self {
        Self::default()
    }

    /// The listened types, sorted by name.
    pub fn event_types(&self) -> &[String] {
        &self.event_types
    }

    pub fn multiple_inputs(&self) -> bool {
        self.multiple
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// The received inputs (what `currentInput` counts); not yet deduplicated.
    pub fn inputs(&self) -> &[Heard] {
        &self.inputs
    }

    /// `_set_event_types`: names as `InputType.to_enum` reads them (any case), kept sorted by
    /// name. `Err` carries Python's error text for a name it does not know; `Ok(changed)`.
    pub fn set_event_types(&mut self, names: &[String]) -> Result<bool, String> {
        let mut types = Vec::with_capacity(names.len());
        for name in names {
            let lower = name.to_lowercase();
            match TYPE_NAMES.iter().find(|n| **n == lower) {
                Some(found) => types.push((*found).to_owned()),
                None => return Err("Invalid type in lookup".to_owned()),
            }
        }
        types.sort();
        if types == self.event_types {
            return Ok(false);
        }
        self.event_types = types;
        Ok(true)
    }

    /// `_set_multiple_inputs`; true when it changed.
    pub fn set_multiple_inputs(&mut self, value: bool) -> bool {
        let changed = value != self.multiple;
        self.multiple = value;
        changed
    }

    /// `_set_is_enabled`: on holds highlighting, forgets the inputs and connects; off stops
    /// the timer, disconnects and lets go of highlighting after a delay.
    pub fn set_enabled(&mut self, on: bool) -> Outcome {
        if on == self.enabled {
            return Outcome::default();
        }
        self.enabled = on;
        let effects = if on {
            self.inputs.clear();
            vec![Effect::Hold, Effect::Connect]
        } else {
            vec![Effect::CancelAbort, Effect::Disconnect, Effect::Release]
        };
        Outcome {
            changed: true,
            effects,
        }
    }

    fn listens(&self, event_type: &str) -> bool {
        self.event_types.iter().any(|t| t == event_type)
    }

    /// `_listening_done`.
    fn done(&self) -> Vec<Effect> {
        let mut once: Vec<Heard> = Vec::new();
        for input in &self.inputs {
            if !once.contains(input) {
                once.push(input.clone());
            }
        }
        vec![
            Effect::CancelAbort,
            Effect::Disconnect,
            Effect::Terminated(once),
        ]
    }

    /// `_process_button`: a joystick button, a mouse button or a key that is not Esc.
    pub fn button(&mut self, heard: Heard, pressed: bool) -> Vec<Effect> {
        if !self.listens(&heard.event_type) {
            return Vec::new();
        }
        if self.multiple && pressed {
            self.inputs.push(heard);
            Vec::new()
        } else if self.multiple {
            self.done()
        } else if pressed {
            self.inputs = vec![heard];
            self.done()
        } else {
            Vec::new()
        }
    }

    /// `_process_single_input_only`: an axis, a hat or the mouse wheel ends listening.
    pub fn single(&mut self, heard: Heard) -> Vec<Effect> {
        self.inputs = vec![heard];
        self.done()
    }

    /// The recording half of `_kb_event_cb` (the abort timer is the relay's): Esc records on
    /// press for several inputs, and for one input on release.
    pub fn key(&mut self, heard: Heard, pressed: bool, is_esc: bool) -> Vec<Effect> {
        if !is_esc {
            return self.button(heard, pressed);
        }
        if !self.listens(&heard.event_type) {
            return Vec::new();
        }
        if self.multiple && pressed {
            self.inputs.push(heard);
            Vec::new()
        } else if self.multiple || !pressed {
            if !self.multiple {
                self.inputs = vec![heard];
            }
            self.done()
        } else {
            Vec::new()
        }
    }

    /// `_abort_listening` after the relay cleared its timer and disconnected: no inputs.
    pub fn aborted(&self) -> Vec<Effect> {
        vec![Effect::Terminated(Vec::new())]
    }
}

#[cfg(test)]
mod tests;
