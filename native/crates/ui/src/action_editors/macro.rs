// SPDX-License-Identifier: GPL-3.0-only

//! `MacroModel` and its step models (`action_plugins/macro/model.py`), the list model of the
//! steps (`ActionListModel`) and the recorder (`MacroRecorder`, `gremlin/ui/util.py`): the step
//! list (add, remove, move), each step kind's properties and setters, the repeat settings,
//! the record settings and the whole recording flow: which captured event becomes which
//! step, the pause between steps, which axis changes count, Esc held (no inputs, nothing
//! changes). No Qt: see [`Effect`] and [`SlotError`].
//!
//! Part b contract (what the Qt model around this does):
//!
//! * Every call returns an [`Outcome`]: emit its effects in order, then raise the error if
//!   there is one (RUST-H8-SLOT-RAISE). `Signal("changed")` and `Signal("recordingChanged")`
//!   are signals of the macro model (each comes right after the `ActionsChanged` the base
//!   model sends for every property signal); `ItemSignal("step.changed", i)` is the
//!   `changed` signal of the step model at row `i` (a step model is no `ActionModel`: no
//!   `ActionsChanged` for it).
//! * List model: `Backend("list.rowsInserted", row)` / `list.rowsRemoved` /
//!   `list.rowsMoved` ("from>to", the destination as Qt's `rowsMoved` gives it) /
//!   `list.actionAdded` are the end of `beginInsertRows` / `beginRemoveRows` /
//!   `beginMoveRows` (the caller makes the matching "begin" itself) and `actionAdded`.
//!   `NoteEdit` is the list model's explicit `note_edit()` (append, remove, move);
//!   `EditNoted` is an `EditNoted` attribute of a step or of the macro data set to another
//!   value.
//! * Other backends, as `Backend(name, text)` lines in Python's order: `config.set`
//!   (`record-event-types=['key', 'mouse']`, `record-timings=True`: `Configuration().set`),
//!   `highlight.hold` / `highlight.release` (the recorder's holder name),
//!   `listener.connect` / `listener.disconnect` (`keyboard`, `mouse`, `joystick`; a
//!   disconnect is only attempted, failure is ignored), `mouse_hook.acquire` / `release`,
//!   `osc.add_recorder` / `osc.remove_recorder`, and `showNotification` ("Macro|text",
//!   `signal.showNotification.emit("Macro", text)`).
//! * What the model reads from outside comes through [`World`]: the Logical Device's
//!   controls and permanent ids, the OSC rows, the first claimed vJoy output, the joystick's
//!   label and the key table (`key_from_code`, with the layout). The caller reads them at
//!   the call, as Python did.
//! * The event hook: a hardware event is given to [`MacroEditor::queue_event`] (false: the
//!   event was synthetic and is dropped); when it returns true the caller calls
//!   [`MacroEditor::record_event`] on the next zero-delay timer turn (`QTimer.singleShot(0)`),
//!   with `now_ns` = `time.monotonic_ns()` then. OSC events: [`MacroEditor::record_osc`] the
//!   same way. A key the table can't resolve gives `KeyboardError` after a WARNING and an
//!   ERROR log (the error is the slot's, or the timer callback's, to print).
//! * The Qt property types coerce what QML sends (bool, float, int, string) before calling
//!   a setter; the setters here take them as [`Prop`].
//!
//! Left to the caller: the QML-side `Joystick` / `Key` / mouse listeners (they give the
//! recorded events; a Joystick step only takes joystick events, a Key step key events and a
//! Mouse button step mouse events, as the QML offers), and whatever "Esc held" does in the
//! listener itself (it sends no inputs, so these slots keep what the step has).

use std::collections::BTreeMap;

use gremlin_core::event::{UUID_LOGICAL_DEVICE, UUID_VIRTUAL};
use gremlin_core::profile_xml::py_float;

use super::{py_repr_str, Effect, Outcome, SlotError};

/// `dill.UUID_Invalid`.
pub const UUID_INVALID: &str = "00000000-0000-0000-0000-000000000000";
/// `ids.OSC` (`gremlin.osc.OSC_DEVICE_UUID`).
pub const UUID_OSC: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";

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

    fn member(self) -> &'static str {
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
    fn start_value(self) -> Option<Pv> {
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

const HATS: [(Hat, &str, &str); 9] = [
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

    fn member(self) -> &'static str {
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

    fn text(self) -> String {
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

    fn text(self) -> String {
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
/// Python's: `True == 1.0`, and a direction equals only itself.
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
            Pv::F(f) => py_float(*f),
            Pv::Hat(h) => format!("HatDirection.{}", h.member()),
        }
    }

    /// `bool(value)`.
    fn truthy(&self) -> bool {
        match self {
            Pv::Bool(b) => *b,
            Pv::F(f) => *f != 0.0,
            Pv::Hat(_) => true,
        }
    }

    /// `float(value)`.
    fn float(&self) -> f64 {
        match self {
            Pv::Bool(b) => f64::from(u8::from(*b)),
            Pv::F(f) => *f,
            Pv::Hat(_) => 0.0,
        }
    }

    /// `HatDirection.to_string(value)`.
    fn hat_text(&self) -> Result<&'static str, SlotError> {
        match self {
            Pv::Hat(h) => Ok(h.short()),
            _ => Err(SlotError::gremlin("Invalid HatDirection in lookup")),
        }
    }
}

/// A key as the key table resolved it (Python's cached `Key`: the same scan code and
/// extended flag are the same key).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: String,
    pub scan: u32,
    pub ext: bool,
}

impl Key {
    fn text(&self) -> String {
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
/// `time.monotonic_ns()` (the time of a recorded step), each read only where Python read it.
pub trait Clocks {
    fn monotonic(&mut self) -> f64;
    fn monotonic_ns(&mut self) -> i64;
}

/// One instant for both clocks (the golden runs: the fakes read the same counter).
struct Fixed(i64);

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

    fn lookup(tag: &str) -> Option<Kind> {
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
            Kind::Pause => put("duration", py_float(self.duration)),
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
    fn lookup(value: &str) -> Result<Repeat, SlotError> {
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
    fn input_type(&self) -> It {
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
struct Tracker {
    last_time: f64,
    last_value: f64,
    min_change: f64,
    min_interval: f64,
}

impl Tracker {
    fn is_significant(&mut self, new: f64, now: f64) -> bool {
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
enum TrackerKey {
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
struct Recorder {
    holder: String,
    config: RecordConfig,
    recording: bool,
    /// The recorder's list of event types: the model's own list while it is recording
    /// (`aliased`), until a type is switched off (the model then makes a new list).
    valid: Vec<It>,
    aliased: bool,
    timings: bool,
    last_event_ns: i64,
    trackers: Vec<(TrackerKey, Tracker)>,
    osc_recording: bool,
}

/// The editor of one Macro action.
pub struct MacroEditor {
    steps: Vec<Step>,
    repeat_mode: Repeat,
    count: i64,
    delay: f64,
    exclusive: bool,
    preemptive: bool,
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

    /// Takes in the macro's data as it is now (the action's data stays in Python; the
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
        m.insert("repeatDelay".to_owned(), py_float(delay));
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

    /// `addAction(name)`: a new step of that kind; a Logical Device, OSC or vJoy step with
    /// nothing to point at is added all the same with a notice.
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
                None => Step::logical(It::Button, None, None, Pv::Bool(true)),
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
                None => Step::osc(None, It::Button, Pv::Bool(true)),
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
        if kind == Kind::Logical && step.input_id.is_none() {
            self.notify("Add a Logical Device control first.");
        }
        if kind == Kind::Osc && step.uid.is_none() {
            self.notify("Add an OSC input first.");
        }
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
                        py_float(s.value.float())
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
            Kind::Pause => put("duration", py_float(s.duration)),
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
    fn shown_logical(&self, s: &Step, world: &dyn World) -> (It, Option<i64>) {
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

/// A step model's property value as Qt hands it to QML (the property's type applied).
#[derive(Clone, Debug, PartialEq)]
pub enum Sv {
    B(bool),
    F(f64),
    I(i64),
    S(String),
    /// `logicalInputIdentifier`: the Logical Device's control, type and number.
    Ident(It, Option<i64>),
    /// `inputChoices`: the OSC button and axis inputs.
    Choices(Vec<OscRow>),
}

/// The step model's property `name` for the step `s` (as the step model of its kind gives
/// it); None: its kind has no such property. An error is what the Python getter raised.
pub fn step_value(s: &Step, name: &str, world: &dyn World) -> Option<Result<Sv, SlotError>> {
    let pressed = |s: &Step| Sv::B(s.input_type == It::Button && s.value.truthy());
    let axis = |s: &Step| {
        Sv::F(if s.input_type == It::Axis {
            s.value.float()
        } else {
            0.0
        })
    };
    let hat = |s: &Step, other: &str| {
        if s.input_type == It::Hat {
            s.value.hat_text().map(|t| Sv::S(t.to_owned()))
        } else {
            Ok(Sv::S(other.to_owned()))
        }
    };
    let text = |t: &str| Sv::S(t.to_owned());
    if name == "actionType" {
        return Some(Ok(text(s.kind.tag())));
    }
    let v = match (s.kind, name) {
        (Kind::Joystick, "inputType") => text(s.input_type.short()),
        (Kind::Joystick, "label") => Sv::S(if s.device_guid == UUID_INVALID {
            String::new()
        } else {
            world.joystick_label(&s.device_guid, s.input_type, s.input_id.unwrap_or(0))
        }),
        (Kind::Joystick, "isPressed") => pressed(s),
        (Kind::Joystick, "axisValue") => axis(s),
        (Kind::Joystick, "hatDirection") => return Some(hat(s, "center")),
        (Kind::Key | Kind::MouseButton, "isPressed") => Sv::B(s.pressed),
        (Kind::Key, "key") => text(s.key.as_ref().map_or("", |k| k.name.as_str())),
        (Kind::Logical, "logicalInputIdentifier") => {
            let (t, id) = shown_logical(s, world);
            Sv::Ident(t, id)
        }
        (Kind::Logical | Kind::VJoy, "inputType") => text(s.input_type.short()),
        (Kind::Logical, "needsControl") => Sv::B(s.input_id.is_none()),
        (Kind::Logical | Kind::VJoy, "isPressed") => pressed(s),
        (Kind::Logical | Kind::VJoy, "axisValue") => axis(s),
        (Kind::Logical | Kind::VJoy, "axisMode") => text(s.axis_mode.short()),
        (Kind::Logical | Kind::VJoy, "hatDirection") => return Some(hat(s, "")),
        (Kind::Osc, _) => {
            let rows = world.osc_rows();
            let row_type = osc_type(s, &rows);
            match name {
                "inputChoices" => Sv::Choices(
                    rows.into_iter()
                        .filter(|r| matches!(r.input_type, It::Button | It::Axis))
                        .collect(),
                ),
                "inputUid" => text(s.uid.as_deref().unwrap_or("")),
                "inputType" => text(row_type.short()),
                "needsInput" => Sv::B(s.uid.is_none()),
                "isMissing" => Sv::B(s.uid.is_some() && osc_row(s, &rows).is_none()),
                "isPressed" => Sv::B(row_type == It::Button && s.value.truthy()),
                "axisValue" => Sv::F(if row_type == It::Axis {
                    s.value.float()
                } else {
                    0.0
                }),
                _ => return None,
            }
        }
        (Kind::MouseButton, "button") => text(s.button.short()),
        (Kind::MouseMotion, "dx") => Sv::I(s.dx),
        (Kind::MouseMotion, "dy") => Sv::I(s.dy),
        (Kind::Pause, "duration") => Sv::F(s.duration),
        (Kind::VJoy, "inputId") => Sv::I(s.input_id.unwrap_or(0)),
        (Kind::VJoy, "vjoyId") => Sv::I(s.vjoy_id),
        (Kind::Raw, "problem") => text(&s.problem),
        _ => return None,
    };
    Some(Ok(v))
}

/// `_shown_logical`: the current type and number of the control the stored id names; the
/// saved ones when it is missing or unset.
fn shown_logical(s: &Step, world: &dyn World) -> (It, Option<i64>) {
    if let (Some(uid), Some(_)) = (s.uid.as_deref().filter(|u| !u.is_empty()), s.input_id) {
        if let Some((t, id)) = world.logical_ident(uid) {
            return (t, Some(id));
        }
    }
    (s.input_type, s.input_id)
}

/// `OscAction.row()`.
fn osc_row<'a>(s: &Step, rows: &'a [OscRow]) -> Option<&'a OscRow> {
    let uid = s.uid.as_deref()?;
    rows.iter().find(|r| r.uid == uid)
}

/// `OscActionModel._get_input_type`: the row's type, else the step's.
fn osc_type(s: &Step, rows: &[OscRow]) -> It {
    osc_row(s, rows).map_or(s.input_type, |r| r.input_type)
}

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod tests;
