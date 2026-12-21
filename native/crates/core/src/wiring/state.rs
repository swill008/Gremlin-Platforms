// SPDX-License-Identifier: GPL-3.0-only

//! What actions read: other inputs, vJoy outputs and the Logical Device's values.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use super::logical::LogicalDevice;
use crate::event::{
    normalize_guid, Event, HatDirection, InputId, InputKey, InputType, InputValue, UUID_KEYBOARD,
    UUID_LOGICAL_DEVICE,
};
use crate::output::Key;
use crate::sync::lock;

// ---- What actions read: other inputs, vJoy outputs, the Logical Device -------------------

/// An input's id on its device as a profile names it for a read: a number, or a UUID (a
/// Logical Device control's uid; `inputs.axis_value(guid, id)` takes either).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ControlId {
    Index(u32),
    Uuid(String),
}

/// The state of inputs and outputs other than the event's own, as Condition reads it
/// (`gremlin/modules/inputs.py`, `modules/hardware.device_connected`, `output.vjoy_value`).
/// The app implements it over the input cache and the output modules: an input or output
/// the module does not allow reads neutral there, as in Python.
pub trait InputState: Send {
    fn axis_value(&self, device_guid: &str, axis: &ControlId) -> f64;
    fn button_pressed(&self, device_guid: &str, button: &ControlId) -> bool;
    /// The button's "Switched on" (02 S41a); off for inputs without one.
    fn button_switched_on(&self, device_guid: &str, button: &ControlId) -> bool;
    fn hat_direction(&self, device_guid: &str, hat: &ControlId) -> HatDirection;
    fn key_pressed(&self, scan_code: u32, extended: bool) -> bool;
    fn key_switched_on(&self, scan_code: u32, extended: bool) -> bool;
    /// The device is plugged in now (`hardware.device_connected`).
    fn device_connected(&self, device_guid: &str) -> bool;
    /// A vJoy output's axis (-1..1), button or hat now; asked only for those three types.
    fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue;
    /// Why the vJoy driver can't give this output's value: its device couldn't be opened.
    /// None for a missing or unclaimed output, which reads neutral.
    fn vjoy_failure(&self, _vjoy_id: u32, _input_type: InputType, _id: u32) -> Option<String> {
        None
    }
}

/// Reads everything as neutral and every device as unplugged (the default before the app
/// sets the real state).
pub struct NoInputState;

impl InputState for NoInputState {
    fn axis_value(&self, _: &str, _: &ControlId) -> f64 {
        0.0
    }
    fn button_pressed(&self, _: &str, _: &ControlId) -> bool {
        false
    }
    fn button_switched_on(&self, _: &str, _: &ControlId) -> bool {
        false
    }
    fn hat_direction(&self, _: &str, _: &ControlId) -> HatDirection {
        HatDirection::Center
    }
    fn key_pressed(&self, _: u32, _: bool) -> bool {
        false
    }
    fn key_switched_on(&self, _: u32, _: bool) -> bool {
        false
    }
    fn device_connected(&self, _: &str) -> bool {
        false
    }
    fn vjoy_value(&self, _: u32, input_type: InputType, _: u32) -> InputValue {
        neutral(input_type)
    }
}

/// A shared table of input and output states that implements [`InputState`]: clones see
/// the same table. Tests fill it; an app may fill it from the input events it receives.
#[derive(Clone, Default)]
pub struct InputStateTable(Arc<Mutex<StateTable>>);

/// One device's state in an [`InputStateTable`] ([`InputStateTable::snapshot`]), each list in
/// number order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceSnapshot {
    /// An event from the device has been seen (it counts as plugged in).
    pub connected: bool,
    pub axes: Vec<(u32, f64)>,
    /// The buttons down.
    pub buttons: Vec<u32>,
    /// The hats off centre.
    pub hats: Vec<(u32, HatDirection)>,
    /// The buttons switched on (02 S41a).
    pub switched: Vec<u32>,
}

#[derive(Default)]
pub(super) struct StateTable {
    pub(super) inputs: HashMap<InputKey, InputValue>,
    switched: HashSet<InputKey>,
    /// A Run is on: a press switches its button or key (02 S41a).
    switching: bool,
    connected: HashSet<String>,
    pub(super) vjoy: HashMap<(u32, InputType, u32), InputValue>,
    /// Inputs named by uid (an OSC input, a Logical Device control): device, type, uid.
    by_uid: HashMap<(String, InputType, String), InputValue>,
}

impl InputStateTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the event's value as its input's state; its device counts as plugged in. While
    /// a Run is on, a press of a stick button or key (not the release, not a press without
    /// a release before it) flips its Switched on state (`Button.update`, `Keyboard.update`,
    /// 02 S41a); one lock keeps a flip and the Run start's reset apart.
    pub fn set(&self, event: &Event) {
        let key = event.key();
        let mut table = lock(&self.0);
        table.connected.insert(event.device_guid.clone());
        let switchable = matches!(
            event.event_type,
            InputType::JoystickButton | InputType::Keyboard
        );
        if table.switching && switchable && event.value == InputValue::Button(true) {
            let was_pressed = table.inputs.get(&key) == Some(&InputValue::Button(true));
            if !was_pressed && !table.switched.remove(&key) {
                table.switched.insert(key.clone());
            }
        }
        table.inputs.insert(key, event.value);
    }

    /// Run start (`input_cache.reset_switched`, `run_scope.begin`): every stick button and
    /// key is switched off, and presses switch them from now on (02 S41a).
    pub fn run_started(&self) {
        let mut table = lock(&self.0);
        table.switched.clear();
        table.switching = true;
    }

    /// Stop: presses no longer switch anything; the states stay as they are until the next
    /// Run start.
    pub fn run_stopped(&self) {
        lock(&self.0).switching = false;
    }

    /// Takes the event's value as its input's state and leaves "connected" alone (Python's
    /// `axis.update(value)` keeps a value; the driver's device list says who is plugged in).
    pub fn set_value(&self, event: &Event) {
        lock(&self.0).inputs.insert(event.key(), event.value);
    }

    pub fn set_switched(&self, key: InputKey, on: bool) {
        let mut table = lock(&self.0);
        if on {
            table.switched.insert(key);
        } else {
            table.switched.remove(&key);
        }
    }

    /// The last value of each axis of a device, by axis number (the state the events kept).
    pub fn axes_of(&self, device_guid: &str) -> Vec<(u32, f64)> {
        let guid = normalize_guid(device_guid);
        let table = lock(&self.0);
        table
            .inputs
            .iter()
            .filter_map(
                |(key, value)| match (key.input_type, &key.identifier, value) {
                    (InputType::JoystickAxis, InputId::Index(index), InputValue::Axis(v))
                        if key.device_guid == guid =>
                    {
                        Some((*index, *v))
                    }
                    _ => None,
                },
            )
            .collect()
    }

    /// What the table holds of one device now (control API `inputs.read`, 13 S66): the axes,
    /// the pressed buttons, the hats off centre and the switched buttons, as the events kept
    /// them. A control no event has reached since the program started is not in it.
    pub fn snapshot(&self, device_guid: &str) -> DeviceSnapshot {
        let guid = normalize_guid(device_guid);
        let table = lock(&self.0);
        let mut out = DeviceSnapshot {
            connected: table.connected.contains(&guid),
            ..DeviceSnapshot::default()
        };
        for (key, value) in &table.inputs {
            if key.device_guid != guid {
                continue;
            }
            let InputId::Index(index) = &key.identifier else {
                continue;
            };
            let index = *index;
            match (key.input_type, value) {
                (InputType::JoystickAxis, InputValue::Axis(v)) => out.axes.push((index, *v)),
                (InputType::JoystickButton, InputValue::Button(true)) => out.buttons.push(index),
                (InputType::JoystickHat, InputValue::Hat(d)) if *d != HatDirection::Center => {
                    out.hats.push((index, *d));
                }
                _ => {}
            }
        }
        for key in &table.switched {
            if let (true, InputType::JoystickButton, InputId::Index(index)) =
                (key.device_guid == guid, key.input_type, &key.identifier)
            {
                out.switched.push(*index);
            }
        }
        out.axes.sort_by_key(|(index, _)| *index);
        out.buttons.sort_unstable();
        out.hats.sort_by_key(|(index, _)| *index);
        out.switched.sort_unstable();
        out
    }

    /// An unplugged stick's axes read centred from now on (05 S105); buttons and hats stay for
    /// their own release.
    pub fn centre_axes(&self, device_guid: &str) {
        let guid = normalize_guid(device_guid);
        let mut table = lock(&self.0);
        for (key, value) in table.inputs.iter_mut() {
            if key.input_type == InputType::JoystickAxis && key.device_guid == guid {
                *value = InputValue::Axis(0.0);
            }
        }
    }

    pub fn set_connected(&self, device_guid: &str, connected: bool) {
        let guid = normalize_guid(device_guid);
        let mut table = lock(&self.0);
        if connected {
            table.connected.insert(guid);
        } else {
            table.connected.remove(&guid);
        }
    }

    pub fn set_vjoy(&self, vjoy_id: u32, input_type: InputType, id: u32, value: InputValue) {
        lock(&self.0).vjoy.insert((vjoy_id, input_type, id), value);
    }

    /// Sets an input named by its uid (`OscState.set_axis(uid, ...)`): read back through
    /// a [`ControlId::Uuid`]. The device counts as plugged in.
    pub fn set_uuid(&self, device_guid: &str, input_type: InputType, uid: &str, value: InputValue) {
        let guid = normalize_guid(device_guid);
        let mut table = lock(&self.0);
        table.connected.insert(guid.clone());
        table
            .by_uid
            .insert((guid, input_type, normalize_guid(uid)), value);
    }

    /// An input's state, by number or by uid.
    pub(super) fn read(
        &self,
        device_guid: &str,
        input_type: InputType,
        identifier: &ControlId,
    ) -> Option<InputValue> {
        let index = match identifier {
            ControlId::Index(index) => index,
            ControlId::Uuid(uid) => {
                let key = (normalize_guid(device_guid), input_type, normalize_guid(uid));
                return lock(&self.0).by_uid.get(&key).copied();
            }
        };
        let key = InputKey {
            device_guid: normalize_guid(device_guid),
            input_type,
            identifier: InputId::Index(*index),
        };
        lock(&self.0).inputs.get(&key).copied()
    }

    pub(super) fn key(scan_code: u32, extended: bool) -> InputKey {
        InputKey {
            device_guid: UUID_KEYBOARD.to_owned(),
            input_type: InputType::Keyboard,
            identifier: InputId::Key {
                scan_code,
                extended,
            },
        }
    }
}

impl InputState for InputStateTable {
    fn axis_value(&self, device_guid: &str, axis: &ControlId) -> f64 {
        match self.read(device_guid, InputType::JoystickAxis, axis) {
            Some(InputValue::Axis(v)) => v,
            _ => 0.0,
        }
    }

    fn button_pressed(&self, device_guid: &str, button: &ControlId) -> bool {
        matches!(
            self.read(device_guid, InputType::JoystickButton, button),
            Some(InputValue::Button(true))
        )
    }

    fn button_switched_on(&self, device_guid: &str, button: &ControlId) -> bool {
        let ControlId::Index(button) = button else {
            return false;
        };
        let key = InputKey {
            device_guid: normalize_guid(device_guid),
            input_type: InputType::JoystickButton,
            identifier: InputId::Index(*button),
        };
        lock(&self.0).switched.contains(&key)
    }

    fn hat_direction(&self, device_guid: &str, hat: &ControlId) -> HatDirection {
        match self.read(device_guid, InputType::JoystickHat, hat) {
            Some(InputValue::Hat(d)) => d,
            _ => HatDirection::Center,
        }
    }

    fn key_pressed(&self, scan_code: u32, extended: bool) -> bool {
        let key = Self::key(scan_code, extended);
        matches!(
            lock(&self.0).inputs.get(&key),
            Some(InputValue::Button(true))
        )
    }

    fn key_switched_on(&self, scan_code: u32, extended: bool) -> bool {
        lock(&self.0)
            .switched
            .contains(&Self::key(scan_code, extended))
    }

    fn device_connected(&self, device_guid: &str) -> bool {
        lock(&self.0)
            .connected
            .contains(&normalize_guid(device_guid))
    }

    fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        lock(&self.0)
            .vjoy
            .get(&(vjoy_id, input_type, id))
            .copied()
            .unwrap_or(neutral(input_type))
    }
}

/// The rest value of an input type: axis 0, button up, hat centre.
pub fn neutral(input_type: InputType) -> InputValue {
    match input_type {
        InputType::JoystickAxis => InputValue::Axis(0.0),
        InputType::JoystickHat => InputValue::Hat(HatDirection::Center),
        _ => InputValue::Button(false),
    }
}

/// What actions read: the Logical Device's controls from the Run's [`LogicalDevice`] (in
/// Python it is one more device of the input cache), everything else from the app's state.
pub(super) struct Inputs {
    pub(super) app: Box<dyn InputState>,
    pub(super) logical: LogicalDevice,
}

impl Inputs {
    /// A Logical Device control's value (neutral when it has no such control); None for
    /// any other device.
    pub(super) fn logical(
        &self,
        device_guid: &str,
        input_type: InputType,
        id: &ControlId,
    ) -> Option<InputValue> {
        if normalize_guid(device_guid) != UUID_LOGICAL_DEVICE {
            return None;
        }
        let control = match id {
            ControlId::Index(index) => Some((input_type, *index)),
            ControlId::Uuid(uid) => {
                let uid = normalize_guid(uid);
                self.logical
                    .controls()
                    .iter()
                    .find(|c| normalize_guid(&c.uid) == uid)
                    .map(|c| (c.input_type, c.id))
            }
        };
        Some(
            control
                .filter(|(t, _)| *t == input_type)
                .and_then(|(t, n)| self.logical.value(t, n))
                .unwrap_or(neutral(input_type)),
        )
    }
}

impl InputState for Inputs {
    fn axis_value(&self, device_guid: &str, axis: &ControlId) -> f64 {
        match self.logical(device_guid, InputType::JoystickAxis, axis) {
            Some(InputValue::Axis(v)) => v,
            Some(_) => 0.0,
            None => self.app.axis_value(device_guid, axis),
        }
    }
    fn button_pressed(&self, device_guid: &str, button: &ControlId) -> bool {
        match self.logical(device_guid, InputType::JoystickButton, button) {
            Some(value) => value == InputValue::Button(true),
            None => self.app.button_pressed(device_guid, button),
        }
    }
    /// A Logical Device button has no "Switched on" (`inputs.button_switched_on`).
    fn button_switched_on(&self, device_guid: &str, button: &ControlId) -> bool {
        if normalize_guid(device_guid) == UUID_LOGICAL_DEVICE {
            return false;
        }
        self.app.button_switched_on(device_guid, button)
    }
    fn hat_direction(&self, device_guid: &str, hat: &ControlId) -> HatDirection {
        match self.logical(device_guid, InputType::JoystickHat, hat) {
            Some(InputValue::Hat(d)) => d,
            Some(_) => HatDirection::Center,
            None => self.app.hat_direction(device_guid, hat),
        }
    }
    fn key_pressed(&self, scan_code: u32, extended: bool) -> bool {
        self.app.key_pressed(scan_code, extended)
    }
    fn key_switched_on(&self, scan_code: u32, extended: bool) -> bool {
        self.app.key_switched_on(scan_code, extended)
    }
    fn device_connected(&self, device_guid: &str) -> bool {
        self.app.device_connected(device_guid)
    }
    fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        self.app.vjoy_value(vjoy_id, input_type, id)
    }
    fn vjoy_failure(&self, vjoy_id: u32, input_type: InputType, id: u32) -> Option<String> {
        self.app.vjoy_failure(vjoy_id, input_type, id)
    }
}
