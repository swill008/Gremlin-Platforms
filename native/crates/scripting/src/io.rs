// SPDX-License-Identifier: GPL-3.0-only

//! What the callback parameters `vjoy`, `joy` and `keyboard` read and write.
//!
//! The host is given one `ScriptIo`; the app supplies the real one later (vJoy through the
//! output module, device state from the input thread). Tests use a recording fake.

/// The kind of a vJoy or device control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Axis,
    Button,
    Hat,
}

/// A control's value: an axis position, a button state or a hat direction as `(x, y)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlValue {
    Axis(f64),
    Button(bool),
    Hat(i32, i32),
}

impl ControlValue {
    /// The resting value of a control of this kind.
    pub fn rest(control: Control) -> Self {
        match control {
            Control::Axis => Self::Axis(0.0),
            Control::Button => Self::Button(false),
            Control::Hat => Self::Hat(0, 0),
        }
    }
}

/// The outside world a script callback sees. Calls come from the input thread, with the
/// GIL held: keep them short and never call back into the script host.
pub trait ScriptIo: Send + Sync {
    /// `vjoy[id].axis(n).value = v`, `.button(n).is_pressed = v`, `.hat(n).direction = v`.
    /// An `Err` is raised in the script as `RuntimeError`.
    fn vjoy_write(
        &self,
        vjoy_id: i64,
        control: Control,
        index: i64,
        value: ControlValue,
    ) -> Result<(), String>;

    /// The current value of a vJoy control.
    fn vjoy_read(&self, vjoy_id: i64, control: Control, index: i64) -> ControlValue;

    /// The axis id behind `vjoy[id].axis(linear_index=n)`, `None` when there is none.
    fn vjoy_linear_axis(&self, vjoy_id: i64, linear_index: i64) -> Option<i64>;

    /// The current value of a control of the physical device `guid` (`joy[guid]...`).
    fn joy_read(&self, guid: &str, control: Control, index: i64) -> ControlValue;

    /// `keyboard.is_pressed(key)`.
    fn key_pressed(&self, key: &str) -> bool;
}

/// The default `ScriptIo`: reads give the resting value, writes fail.
pub struct NullIo;

impl ScriptIo for NullIo {
    fn vjoy_write(&self, _: i64, _: Control, _: i64, _: ControlValue) -> Result<(), String> {
        Err("no vJoy output is connected to the script host".into())
    }

    fn vjoy_read(&self, _: i64, control: Control, _: i64) -> ControlValue {
        ControlValue::rest(control)
    }

    fn vjoy_linear_axis(&self, _: i64, _: i64) -> Option<i64> {
        None
    }

    fn joy_read(&self, _: &str, control: Control, _: i64) -> ControlValue {
        ControlValue::rest(control)
    }

    fn key_pressed(&self, _: &str) -> bool {
        false
    }
}

/// One value of an OSC message a script sends.
#[derive(Debug, Clone, PartialEq)]
pub enum OscArg {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

/// The `osc` callback parameter (`osc.send("target", "/address", 1.0)`): sends to a target of
/// the program's OSC output by name. The app checks the address and the output switch and
/// returns whether the message went out, as Python's `ScriptOsc.send` does. Calls come from
/// the input thread with the GIL held: keep them short and never call back into the host.
pub trait OscOutput: Send + Sync {
    /// `types` names each value's type (auto/int/float/bool/text) when the script gave them.
    fn send(
        &self,
        target_name: &str,
        address: &str,
        values: &[OscArg],
        types: Option<&[String]>,
    ) -> bool;
}

/// The default `OscOutput`: nothing is sent.
pub struct NullOsc;

impl OscOutput for NullOsc {
    fn send(&self, _: &str, _: &str, _: &[OscArg], _: Option<&[String]>) -> bool {
        false
    }
}

/// One of OSC's inputs as a script's `OscRow` shows it (`gremlin.osc_rows.OscRow`).
#[derive(Debug, Clone, PartialEq)]
pub struct OscInput {
    pub uid: String,
    /// `gremlin.types.InputType` member name (`JoystickAxis` or `JoystickButton`).
    pub input_type: String,
    pub input_id: i64,
    /// The address.
    pub label: String,
    pub mode: String,
    pub cmd_mode: String,
    pub data: Vec<String>,
    pub source: i64,
    pub range_min: f64,
    pub range_max: f64,
    pub trigger: Option<bool>,
    pub delay_ms: Option<i64>,
    pub enc_format: String,
    pub enc_step: f64,
    pub enc_output: String,
    pub invert: bool,
    pub deadzone: (f64, f64),
    pub enc_accel: String,
}

/// OSC's inputs, which an `OscInputVariable` reads by its `uid` (`OscDevice().rows`). Calls
/// come from the script's thread with the GIL held: keep them short.
pub trait OscInputs: Send + Sync {
    /// Every input, in OSC's order.
    fn rows(&self) -> Vec<OscInput>;
}

/// The default `OscInputs`: OSC has no inputs.
pub struct NoOscInputs;

impl OscInputs for NoOscInputs {
    fn rows(&self) -> Vec<OscInput> {
        Vec::new()
    }
}

/// What a Logical Device control holds now: an axis' value, whether a button is pressed or a
/// hat's `(x, y)` (`LogicalRows.Axis.value`, `.Button.is_pressed`, `.Hat.direction`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LogicalState {
    Axis(f64),
    Button(bool),
    Hat(i8, i8),
}

/// One Logical Device control as a script's `LogicalDevice.Input` shows it
/// (`LogicalDeviceVariable.value`).
#[derive(Debug, Clone, PartialEq)]
pub struct LogicalInput {
    pub uid: String,
    /// `gremlin.types.InputType` member name (`JoystickAxis`, `JoystickButton`, `JoystickHat`).
    pub input_type: String,
    pub input_id: i64,
    pub label: String,
    pub user_label: String,
    pub group: String,
    pub hide_system: bool,
    pub state: LogicalState,
}

/// The Logical Device's controls, which a `LogicalDeviceVariable` looks its control up in
/// (`LogicalDevice()`: `by_uid`, `[identifier]`, `inputs_of_type`). Calls come from the
/// script's thread with the GIL held: keep them short.
pub trait LogicalInputs: Send + Sync {
    /// The control with the permanent id `uid` (`by_uid`).
    fn by_uid(&self, uid: &str) -> Option<LogicalInput>;
    /// The control of this type (a member name) and number.
    fn by_identifier(&self, input_type: &str, input_id: i64) -> Option<LogicalInput>;
    /// The first control of one of `types` (`inputs_of_type(types)[0]`); when there is none, a
    /// new one of the first type (`create(types[0])`, as the variable's constructor does).
    fn first_or_create(&self, types: &[String]) -> Option<LogicalInput>;
}

/// The default `LogicalInputs`: the Logical Device has no controls.
pub struct NoLogicalInputs;

impl LogicalInputs for NoLogicalInputs {
    fn by_uid(&self, _: &str) -> Option<LogicalInput> {
        None
    }
    fn by_identifier(&self, _: &str, _: i64) -> Option<LogicalInput> {
        None
    }
    fn first_or_create(&self, _: &[String]) -> Option<LogicalInput> {
        None
    }
}
