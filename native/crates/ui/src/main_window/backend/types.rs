// SPDX-License-Identifier: GPL-3.0-only

//! What goes to the input thread, the events and results the Backend rules read, and the save
//! issue, command row and open id row types.

use super::*;

/// What goes to the input thread (`_to_input(fn, *args)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputCommand {
    /// `RunControl.start(running, mode)`: a copy of the profile and the mode to start in.
    Start { snapshot: String, mode: String },
    /// `RunControl.stop()`.
    Stop,
    /// `_switch_mode(name)`.
    SwitchMode(String),
}

/// A hardware event as `_highlight_input` reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct HighlightEvent {
    pub device_guid: String,
    pub event_type: InputType,
    pub identifier: IdKey,
    pub synthetic: bool,
    /// `event.value`: an axis' position, a button's state or a hat's direction.
    pub value: InputValue,
}

impl HighlightEvent {
    /// The call's fifth argument: an axis' position as a number, a button's state as a
    /// boolean, a hat's direction as its name.
    pub fn value_to_json(value: InputValue) -> Value {
        match value {
            InputValue::Axis(v) => Value::from(v),
            InputValue::Button(pressed) => Value::Bool(pressed),
            InputValue::Hat(direction) => Value::from(direction.name()),
        }
    }

    /// Reads [`Self::value_to_json`]. A missing or unreadable argument is the type's resting
    /// value: the caller that sends none (the old host, which keeps the event itself and
    /// answers `should_process` from it) never has this value read.
    pub fn value_from_json(event_type: InputType, arg: Option<&Value>) -> InputValue {
        match event_type {
            InputType::JoystickAxis => InputValue::Axis(arg.and_then(Value::as_f64).unwrap_or(0.0)),
            InputType::JoystickHat => InputValue::Hat(
                arg.and_then(Value::as_str)
                    .and_then(|name| HatDirection::from_name(name).ok())
                    .unwrap_or_default(),
            ),
            _ => InputValue::Button(arg.and_then(Value::as_bool).unwrap_or(false)),
        }
    }

    /// The event as the program's significance check reads it (`None` when the identifier
    /// is not an input number or a key).
    pub fn to_event(&self) -> Option<Event> {
        let identifier = match &self.identifier {
            IdKey::Num(n) => InputId::Index(u32::try_from(*n).ok()?),
            IdKey::Key(scan_code, extended) => InputId::Key {
                scan_code: u32::try_from(*scan_code).ok()?,
                extended: *extended,
            },
            _ => return None,
        };
        let mut event = Event::new(self.event_type, identifier, &self.device_guid, self.value);
        event.synthetic = self.synthetic;
        Some(event)
    }
}

/// Why `profile.to_xml` did not simply succeed.
#[derive(Debug, Clone)]
pub enum SaveIssue {
    /// `profile.SaveIncomplete`: the profile was written, other files it saves were not.
    /// `message` is `str(error)`.
    Incomplete {
        message: String,
        failed: Vec<String>,
    },
    /// The file was not written: the profile owner's failure kind (which
    /// `gremlin_core::stores::plain_save_failure` turns into the window's words) and its text.
    Failed { class: String, text: String },
}

/// What the main window's QML answers a menu-command call with (`QJSValue`).
#[derive(Debug, Clone, Default)]
pub struct JsResult {
    pub is_error: bool,
    /// `toVariant()`; `None` when it has none.
    pub variant: Option<Value>,
    /// `toString()`.
    pub text: String,
    /// `toBool()`.
    pub bool_value: bool,
}

/// One main window menu command (`command_list`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRow {
    pub id: String,
    pub text: String,
    pub group: String,
    pub window: bool,
    /// The arguments the command may be given (`window.open`'s `args`, 13 S162).
    pub optional: Vec<String>,
}

/// One page or editor open id (`open_id_list`, 13 S143): never a menu command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenIdRow {
    pub id: String,
    /// "page" or "editor".
    pub kind: String,
    /// The arguments it needs (device, binding), all required.
    pub args: Vec<String>,
}
