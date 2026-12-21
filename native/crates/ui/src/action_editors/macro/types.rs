// SPDX-License-Identifier: GPL-3.0-only

//! The macro's value types: input and step kinds, hats, mouse buttons, property values,
//! keys, OSC rows, and what the model reads from outside ([`World`], [`Clocks`]).

use gremlin_core::py_repr::float_repr;

use crate::action_editors::{py_repr_str, SlotError};

/// `dill.UUID_Invalid`.
pub const UUID_INVALID: &str = "00000000-0000-0000-0000-000000000000";

/// `InputType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum It {
    Keyboard,
    Axis,
    Button,
    Hat,
    Mouse,
    Virtual,
    Invalid,
}

impl It {
    /// `InputType.to_string`.
    pub fn short(self) -> &'static str {
        match self {
            It::Keyboard => "key",
            It::Axis => "axis",
            It::Button => "button",
            It::Hat => "hat",
            It::Mouse => "mouse",
            It::Virtual => "virtual-button",
            It::Invalid => "invalid",
        }
    }

    pub(super) fn member(self) -> &'static str {
        match self {
            It::Keyboard => "Keyboard",
            It::Axis => "JoystickAxis",
            It::Button => "JoystickButton",
            It::Hat => "JoystickHat",
            It::Mouse => "Mouse",
            It::Virtual => "VirtualButton",
            It::Invalid => "Invalid",
        }
    }

    /// The golden files' text of the member: `InputType.JoystickAxis`.
    pub fn text(self) -> String {
        format!("InputType.{}", self.member())
    }

    /// `InputType.to_enum`.
    pub fn from_text(text: &str) -> Result<It, SlotError> {
        Ok(match text.to_lowercase().as_str() {
            "axis" => It::Axis,
            "button" => It::Button,
            "hat" => It::Hat,
            "key" => It::Keyboard,
            "mouse" => It::Mouse,
            "virtual-button" => It::Virtual,
            "invalid" => It::Invalid,
            _ => return Err(SlotError::gremlin("Invalid type in lookup")),
        })
    }

    /// The starting value of a step of this type (05 S116); none for the others.
    pub(super) fn start_value(self) -> Option<Pv> {
        match self {
            It::Axis => Some(Pv::F(0.0)),
            It::Button => Some(Pv::Bool(true)),
            It::Hat => Some(Pv::Hat(Hat::Center)),
            _ => None,
        }
    }
}

/// `HatDirection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hat {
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

pub(super) const HATS: [(Hat, &str, &str); 9] = [
    (Hat::Center, "center", "Center"),
    (Hat::North, "north", "North"),
    (Hat::NorthEast, "north-east", "NorthEast"),
    (Hat::East, "east", "East"),
    (Hat::SouthEast, "south-east", "SouthEast"),
    (Hat::South, "south", "South"),
    (Hat::SouthWest, "south-west", "SouthWest"),
    (Hat::West, "west", "West"),
    (Hat::NorthWest, "north-west", "NorthWest"),
];

impl Hat {
    /// `HatDirection.to_string`.
    pub fn short(self) -> &'static str {
        HATS.iter().find(|h| h.0 == self).map_or("", |h| h.1)
    }

    pub(super) fn member(self) -> &'static str {
        HATS.iter().find(|h| h.0 == self).map_or("", |h| h.2)
    }

    /// `HatDirection.to_enum` of a string.
    pub fn from_text(text: &str) -> Result<Hat, SlotError> {
        let lowered = text.to_lowercase();
        HATS.iter()
            .find(|h| h.1 == lowered)
            .map(|h| h.0)
            .ok_or_else(|| SlotError::gremlin("Invalid HatDirection in lookup"))
    }
}

/// `AxisMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Absolute,
    Relative,
}

impl Mode {
    /// `AxisMode.to_string`.
    pub fn short(self) -> &'static str {
        match self {
            Mode::Absolute => "absolute",
            Mode::Relative => "relative",
        }
    }

    pub(super) fn text(self) -> String {
        match self {
            Mode::Absolute => "AxisMode.Absolute".to_owned(),
            Mode::Relative => "AxisMode.Relative".to_owned(),
        }
    }

    /// `AxisMode.to_enum`.
    pub fn from_text(text: &str) -> Result<Mode, SlotError> {
        match text.to_lowercase().as_str() {
            "absolute" => Ok(Mode::Absolute),
            "relative" => Ok(Mode::Relative),
            _ => Err(SlotError::gremlin("Invalid AxisMode in lookup")),
        }
    }
}

/// `MouseButton`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mb {
    Left,
    Right,
    Middle,
    Forward,
    Back,
    WheelUp,
    WheelDown,
}

const BUTTONS: [(Mb, &str, &str); 7] = [
    (Mb::Left, "Left", "Left"),
    (Mb::Right, "Right", "Right"),
    (Mb::Middle, "Middle", "Middle"),
    (Mb::Forward, "Forward", "Forward"),
    (Mb::Back, "Back", "Back"),
    (Mb::WheelUp, "Wheel Up", "WheelUp"),
    (Mb::WheelDown, "Wheel Down", "WheelDown"),
];

impl Mb {
    /// `MouseButton.to_string`.
    pub fn short(self) -> &'static str {
        BUTTONS.iter().find(|b| b.0 == self).map_or("", |b| b.1)
    }

    pub(super) fn text(self) -> String {
        let member = BUTTONS.iter().find(|b| b.0 == self).map_or("", |b| b.2);
        format!("MouseButton.{member}")
    }

    /// The member of a `MouseButton` value (`MouseButton.Left.value` is 1).
    pub fn from_value(value: i64) -> Option<Mb> {
        Some(match value {
            1 => Mb::Left,
            2 => Mb::Right,
            3 => Mb::Middle,
            4 => Mb::Forward,
            5 => Mb::Back,
            10 => Mb::WheelUp,
            11 => Mb::WheelDown,
            _ => return None,
        })
    }

    /// `MouseButton.to_enum`.
    pub fn from_text(text: &str) -> Option<Mb> {
        BUTTONS.iter().find(|b| b.1 == text).map(|b| b.0)
    }
}

/// The value a step keeps: a pressed flag, a float, or a hat direction. Equality is
/// by value: `True == 1.0`, and a direction equals only itself.
#[derive(Clone, Copy, Debug)]
pub enum Pv {
    Bool(bool),
    F(f64),
    Hat(Hat),
}

impl PartialEq for Pv {
    fn eq(&self, other: &Pv) -> bool {
        let num = |p: &Pv| match p {
            Pv::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Pv::F(f) => Some(*f),
            Pv::Hat(_) => None,
        };
        match (self, other) {
            (Pv::Hat(a), Pv::Hat(b)) => a == b,
            (a, b) => match (num(a), num(b)) {
                (Some(x), Some(y)) => x == y,
                _ => false,
            },
        }
    }
}

impl Pv {
    /// `repr(value)`.
    pub fn text(&self) -> String {
        match self {
            Pv::Bool(true) => "True".to_owned(),
            Pv::Bool(false) => "False".to_owned(),
            Pv::F(f) => float_repr(*f),
            Pv::Hat(h) => format!("HatDirection.{}", h.member()),
        }
    }

    /// `bool(value)` of a property value (`Pv`, not JSON; `json_value::truthy` owns the JSON rule).
    pub(super) fn truthy(&self) -> bool {
        match self {
            Pv::Bool(b) => *b,
            Pv::F(f) => *f != 0.0,
            Pv::Hat(_) => true,
        }
    }

    /// `float(value)`.
    pub(super) fn float(&self) -> f64 {
        match self {
            Pv::Bool(b) => f64::from(u8::from(*b)),
            Pv::F(f) => *f,
            Pv::Hat(_) => 0.0,
        }
    }

    /// `HatDirection.to_string(value)`.
    pub(super) fn hat_text(&self) -> Result<&'static str, SlotError> {
        match self {
            Pv::Hat(h) => Ok(h.short()),
            _ => Err(SlotError::gremlin("Invalid HatDirection in lookup")),
        }
    }
}

/// A key as the key table resolved it (a cached `Key`: the same scan code and
/// extended flag are the same key).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: String,
    pub scan: u32,
    pub ext: bool,
}

impl Key {
    pub(super) fn text(&self) -> String {
        format!(
            "Key({},{},{})",
            py_repr_str(&self.name),
            self.scan,
            if self.ext { "True" } else { "False" }
        )
    }
}

/// An OSC input row (`OscDevice().rows`).
#[derive(Clone, Debug, PartialEq)]
pub struct OscRow {
    pub uid: String,
    pub label: String,
    pub input_type: It,
}

/// What the model reads from outside itself.
pub trait World {
    /// `common.joystick_label(guid, type, id)`.
    fn joystick_label(&self, guid: &str, input_type: It, input_id: i64) -> String;
    /// `LogicalDevice().uid_of(type, id)`.
    fn logical_uid(&self, input_type: It, input_id: i64) -> Option<String>;
    /// `LogicalDevice().identifier_of_uid(uid)`: the control's current type and number.
    fn logical_ident(&self, uid: &str) -> Option<(It, i64)>;
    /// The first of `LogicalDevice().inputs_of_type()`: type, number and its value.
    fn logical_first(&self) -> Option<(It, i64, Pv)>;
    /// `OscDevice().rows.rows()`.
    fn osc_rows(&self) -> Vec<OscRow>;
    /// `output.first_claimed_output(button, axis, hat)`: vJoy id, type, number.
    fn first_claimed(&self) -> Option<(i64, It, i64)>;
    /// `keyboard.key_from_code(scan, ext)`; the error is `KeyboardError`'s text.
    fn key(&self, scan: u32, ext: bool) -> Result<Key, String>;
}

/// The clocks the recorder reads: `gremlin.clock.monotonic()` (an axis's tracker) and
/// `time.monotonic_ns()` (the time of a recorded step), each read only where the recorder reads it.
pub trait Clocks {
    fn monotonic(&mut self) -> f64;
    fn monotonic_ns(&mut self) -> i64;
}

/// One instant for both clocks (the golden runs: the fakes read the same counter).
pub(super) struct Fixed(pub(super) i64);

impl Clocks for Fixed {
    fn monotonic(&mut self) -> f64 {
        self.0 as f64 / 1e9
    }

    fn monotonic_ns(&mut self) -> i64 {
        self.0
    }
}

/// The kinds of step (`macro.STEP_TYPES` and a step kept as saved).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Joystick,
    Key,
    Logical,
    MouseButton,
    MouseMotion,
    Osc,
    Pause,
    VJoy,
    Raw,
}

impl Kind {
    pub fn tag(self) -> &'static str {
        match self {
            Kind::Joystick => "joystick",
            Kind::Key => "key",
            Kind::Logical => "logical-device",
            Kind::MouseButton => "mouse-button",
            Kind::MouseMotion => "mouse-motion",
            Kind::Osc => "osc",
            Kind::Pause => "pause",
            Kind::VJoy => "vjoy",
            Kind::Raw => "unreadable",
        }
    }

    /// The kind of a step's tag (a step kept as saved too).
    pub fn from_tag(tag: &str) -> Option<Kind> {
        if tag == Kind::Raw.tag() {
            return Some(Kind::Raw);
        }
        Kind::lookup(tag)
    }

    pub(super) fn lookup(tag: &str) -> Option<Kind> {
        [
            Kind::Joystick,
            Kind::Key,
            Kind::Logical,
            Kind::MouseButton,
            Kind::MouseMotion,
            Kind::Osc,
            Kind::Pause,
            Kind::VJoy,
        ]
        .into_iter()
        .find(|k| k.tag() == tag)
    }
}
