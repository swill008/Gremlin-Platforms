// SPDX-License-Identifier: GPL-3.0-only

//! Input events and values: `InputType`, `HatDirection`, `AxisButtonDirection`, `ModeType`,
//! `Event` and `Value`.

use std::fmt;

use crate::error::{ErrorText, GremlinError, Result};

/// The device id of buttons made from an axis range or hat directions (`dill.UUID_Virtual`).
pub const UUID_VIRTUAL: &str = "89d5e905-1e26-4c52-ad46-7bcc06df4c20";
/// The Keyboard's and the Logical Device's device ids (owned by `device_class`, 03 S90b).
pub use crate::device_class::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE};

/// The kind of input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputType {
    Keyboard,
    JoystickAxis,
    JoystickButton,
    JoystickHat,
    Mouse,
    VirtualButton,
    Invalid,
}

const INPUT_TYPE_NAMES: [(InputType, &str); 7] = [
    (InputType::JoystickAxis, "axis"),
    (InputType::JoystickButton, "button"),
    (InputType::JoystickHat, "hat"),
    (InputType::Keyboard, "key"),
    (InputType::Mouse, "mouse"),
    (InputType::VirtualButton, "virtual-button"),
    (InputType::Invalid, "invalid"),
];

impl InputType {
    /// The profile name (`InputType.to_string`).
    pub fn name(self) -> &'static str {
        INPUT_TYPE_NAMES
            .iter()
            .find(|(t, _)| *t == self)
            .map_or("invalid", |(_, n)| n)
    }

    /// The word a row or a load line names this kind of control by, one owner for the OSC and
    /// the Logical Device pages: "Axis", "Button", "Hat", "Key", "Mouse button", "Virtual button",
    /// "Input" (never a code spelling like "Virtual_button").
    pub fn control_word(self) -> &'static str {
        match self {
            Self::JoystickAxis => "Axis",
            Self::JoystickButton => "Button",
            Self::JoystickHat => "Hat",
            Self::Keyboard => "Key",
            Self::Mouse => "Mouse button",
            Self::VirtualButton => "Virtual button",
            Self::Invalid => "Input",
        }
    }

    /// `InputType.to_enum`: case-insensitive.
    pub fn from_name(text: &str) -> Result<Self> {
        let lower = text.trim().to_lowercase();
        INPUT_TYPE_NAMES
            .iter()
            .find(|(_, n)| *n == lower)
            .map(|(t, _)| *t)
            .ok_or_else(|| GremlinError::gremlin("Invalid type in lookup"))
    }
}

/// A hat position; `(x, y)` each -1, 0 or 1, north is `(0, 1)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HatDirection {
    #[default]
    Center,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

const HAT_TABLE: [(HatDirection, (i8, i8), &str); 9] = [
    (HatDirection::Center, (0, 0), "center"),
    (HatDirection::North, (0, 1), "north"),
    (HatDirection::NorthEast, (1, 1), "north-east"),
    (HatDirection::East, (1, 0), "east"),
    (HatDirection::SouthEast, (1, -1), "south-east"),
    (HatDirection::South, (0, -1), "south"),
    (HatDirection::SouthWest, (-1, -1), "south-west"),
    (HatDirection::West, (-1, 0), "west"),
    (HatDirection::NorthWest, (-1, 1), "north-west"),
];

impl HatDirection {
    fn row(self) -> &'static (HatDirection, (i8, i8), &'static str) {
        // Every variant has a row; Center is the first.
        HAT_TABLE
            .iter()
            .find(|row| row.0 == self)
            .unwrap_or(&HAT_TABLE[0])
    }

    pub fn xy(self) -> (i8, i8) {
        self.row().1
    }

    pub fn from_xy(x: i8, y: i8) -> Option<Self> {
        HAT_TABLE.iter().find(|r| r.1 == (x, y)).map(|r| r.0)
    }

    /// The profile name (`HatDirection.to_string`).
    pub fn name(self) -> &'static str {
        self.row().2
    }

    /// `HatDirection.to_enum` for a name: case-insensitive.
    pub fn from_name(text: &str) -> Result<Self> {
        let lower = text.trim().to_lowercase();
        HAT_TABLE
            .iter()
            .find(|r| r.2 == lower)
            .map(|r| r.0)
            .ok_or_else(|| GremlinError::gremlin("Invalid HatDirection in lookup"))
    }
}

/// Where an axis range used as a button presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisButtonDirection {
    Anywhere,
    Below,
    Above,
}

impl AxisButtonDirection {
    pub fn name(self) -> &'static str {
        match self {
            Self::Anywhere => "anywhere",
            Self::Below => "below",
            Self::Above => "above",
        }
    }

    /// `AxisButtonDirection.to_enum`: exact, as the old lookup was.
    pub fn from_name(text: &str) -> Result<Self> {
        match text.trim() {
            "anywhere" => Ok(Self::Anywhere),
            "below" => Ok(Self::Below),
            "above" => Ok(Self::Above),
            other => Err(GremlinError::gremlin(format!(
                "Invalid AxisButtonDirection lookup, {other}"
            ))),
        }
    }
}

/// How a binding was reached (spec 06 S38, S38a).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModeType {
    /// The binding belongs to the current mode.
    #[default]
    Native,
    /// The binding belongs to the mode of the press; it gets only the ending event.
    Foreign,
}

/// The source of an event within its device: an index, or a key's scan code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputId {
    Index(u32),
    Key { scan_code: u32, extended: bool },
}

impl InputId {
    /// The id as the profile stores it:
    /// a key is `extended << 8 | scan_code`, extended when the high part is exactly 1.
    pub fn parse(input_type: InputType, text: &str) -> Result<Self> {
        let number: u32 = text.trim().parse().map_err(|_| {
            // UNLOGGED: the integer parser fails here with its own error, not a GremlinError.
            GremlinError::Profile(ErrorText::unlogged(format!("Invalid input id '{text}'")))
        })?;
        Ok(if input_type == InputType::Keyboard {
            Self::Key {
                scan_code: number & 0xFF,
                extended: number >> 8 == 1,
            }
        } else {
            Self::Index(number)
        })
    }
}

impl fmt::Display for InputId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index(i) => write!(f, "{i}"),
            Self::Key {
                scan_code,
                extended,
            } => write!(
                f,
                "({scan_code}, {})",
                if *extended { "True" } else { "False" }
            ),
        }
    }
}

/// A device GUID as `str(uuid)` writes it: lower case, no braces.
pub fn normalize_guid(text: &str) -> String {
    text.trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .to_lowercase()
}

/// Which input an event comes from (device, type, identifier):
/// the key of the binding table and of the pending table.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InputKey {
    pub device_guid: String,
    pub input_type: InputType,
    pub identifier: InputId,
}

/// An input's state: axis -1..1, button or key pressed, hat position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputValue {
    Axis(f64),
    Button(bool),
    Hat(HatDirection),
}

/// One input event.
///
/// Not ported yet: `raw_value` (the uncalibrated axis), `osc_address`, `ld_chain`.
#[derive(Clone, Debug)]
pub struct Event {
    pub event_type: InputType,
    pub identifier: InputId,
    /// Normalised with [`normalize_guid`].
    pub device_guid: String,
    /// Empty until the event handler sets the current mode.
    pub mode: String,
    pub value: InputValue,
    /// Made by the program, not the hardware.
    pub synthetic: bool,
    /// The Timing probes' stamps (`t_rx`); not part of equality.
    pub t_rx: Option<crate::trace_timing::RxStamp>,
}

impl PartialEq for Event {
    fn eq(&self, other: &Self) -> bool {
        self.event_type == other.event_type
            && self.identifier == other.identifier
            && self.device_guid == other.device_guid
            && self.mode == other.mode
            && self.value == other.value
            && self.synthetic == other.synthetic
    }
}

impl Event {
    pub fn new(
        event_type: InputType,
        identifier: InputId,
        device_guid: &str,
        value: InputValue,
    ) -> Self {
        Self {
            event_type,
            identifier,
            device_guid: normalize_guid(device_guid),
            mode: String::new(),
            value,
            synthetic: false,
            t_rx: None,
        }
    }

    pub fn key(&self) -> InputKey {
        InputKey {
            device_guid: self.device_guid.clone(),
            input_type: self.event_type,
            identifier: self.identifier,
        }
    }

    /// Whether a button or key event is a press.
    pub fn is_pressed(&self) -> Option<bool> {
        match self.value {
            InputValue::Button(pressed) => Some(pressed),
            _ => None,
        }
    }
}

impl fmt::Display for Event {
    /// The event as text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} {}",
            self.device_guid,
            self.event_type.name(),
            self.identifier
        )
    }
}

/// The value an action sees: the raw value, the current
/// one an action may change for those after it, and how the binding was reached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    raw: InputValue,
    pub current: InputValue,
    mode_type: ModeType,
}

impl Value {
    pub fn new(raw: InputValue, mode_type: ModeType) -> Self {
        Self {
            raw,
            current: raw,
            mode_type,
        }
    }

    pub fn raw(&self) -> InputValue {
        self.raw
    }

    pub fn mode_type(&self) -> ModeType {
        self.mode_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_type_names_round_trip() {
        for (t, n) in INPUT_TYPE_NAMES {
            assert_eq!(t.name(), n);
            assert_eq!(InputType::from_name(n).unwrap(), t);
        }
        assert_eq!(
            InputType::from_name("AXIS").unwrap(),
            InputType::JoystickAxis
        );
        assert!(InputType::from_name("stick").is_err());
    }

    #[test]
    fn hat_names_and_xy() {
        assert_eq!(HatDirection::from_name("North-East").unwrap().xy(), (1, 1));
        assert_eq!(HatDirection::from_xy(-1, 0), Some(HatDirection::West));
        assert_eq!(HatDirection::SouthWest.name(), "south-west");
        assert!(HatDirection::from_name("up").is_err());
    }

    #[test]
    fn axis_button_direction_names() {
        assert_eq!(
            AxisButtonDirection::from_name("below").unwrap(),
            AxisButtonDirection::Below
        );
        assert!(AxisButtonDirection::from_name("Below").is_err());
    }

    #[test]
    fn key_ids_split_the_extended_bit() {
        assert_eq!(
            InputId::parse(InputType::Keyboard, "30").unwrap(),
            InputId::Key {
                scan_code: 30,
                extended: false
            }
        );
        assert_eq!(
            InputId::parse(InputType::Keyboard, "284").unwrap(),
            InputId::Key {
                scan_code: 28,
                extended: true
            }
        );
        assert_eq!(
            InputId::parse(InputType::JoystickAxis, " 2 ").unwrap(),
            InputId::Index(2)
        );
        assert!(InputId::parse(InputType::JoystickButton, "x").is_err());
    }

    #[test]
    fn events_of_one_input_share_a_key() {
        let a = Event::new(
            InputType::JoystickAxis,
            InputId::Index(1),
            "{AAAAAAAA-1111-4111-8111-111111111111}",
            InputValue::Axis(0.5),
        );
        let mut b = a.clone();
        b.value = InputValue::Axis(-1.0);
        b.mode = "Other".into();
        assert_eq!(a.key(), b.key());
        assert_eq!(a.device_guid, "aaaaaaaa-1111-4111-8111-111111111111");
        assert_eq!(
            a.to_string(),
            "aaaaaaaa-1111-4111-8111-111111111111: axis 1"
        );
    }

    #[test]
    fn value_keeps_raw_when_current_changes() {
        let mut value = Value::new(InputValue::Axis(0.25), ModeType::Foreign);
        value.current = InputValue::Axis(0.5);
        assert_eq!(value.raw(), InputValue::Axis(0.25));
        assert_eq!(value.mode_type(), ModeType::Foreign);
    }
}
