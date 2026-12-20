// SPDX-License-Identifier: GPL-3.0-only

//! The wiring: the run-time bindings of a profile and the dispatch of one input event to
//! them. Python `gremlin/code_runner.py` (`CallbackObject`, the virtual buttons,
//! `_setup_profile`), `gremlin/event_handler.py` (`EventHandler`: lookup with mode
//! inheritance, pause, the pending table of spec 06 S38), `gremlin/mode_manager.py`
//! (the mode stack) and `gremlin/base_classes.py` (`AbstractFunctor`).
//!
//! Actions plug in through [`ActionFactory`]: one builder per action tag. The contract for
//! porting an action is `claude/plans/rust-action-contract.md`.
//!
//! Single-threaded: a [`Wiring`] lives on the input thread (06 S100).

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::clock::Clock;
use crate::error::{ErrorText, GremlinError, Result};
use crate::event::{
    normalize_guid, AxisButtonDirection, Event, HatDirection, InputId, InputKey, InputType,
    InputValue, ModeType, Value, UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_VIRTUAL,
};
use crate::input_monitor::{callback_text, ActionLabel, Callback as MonitorCallback};
use crate::keys::{KeyLayout, KeyTables};
use crate::log::panic_text;
use crate::mode_notice::{self, ModeCause};
use crate::modules::TraceTap;
use crate::output::{ButtonHolds, Key, OscRuntime, Outputs, VJoyReader};
use crate::profile_xml::{parse_py_float, Element, Profile};
use crate::pyfloat::python_float;
use crate::run_scope::{ActionTimer, ActionTimerFn, AtStop, RunScope};
use crate::sync::lock;
use crate::trace::{self, Tracer};

/// How deep containers may nest before the build gives up (a library that loops).
pub const BUILD_DEPTH_LIMIT: usize = 64;

/// Logical Device sends one after another before the next is dropped (`logical_loop.MAX_HOPS`).
pub const MAX_HOPS: usize = 8;

// ---- The context an action runs with ----------------------------------------------------

/// What an action writes through while it runs: outputs, Run timers, requests and Logical
/// Device sends. Made by the wiring for each binding (and each due timer) on the input thread.
pub struct ActionContext<'a> {
    pub outputs: &'a mut Outputs,
    dispatch: &'a mut Dispatch,
    /// False for the timers fired at Stop: input is cut, their sends are dropped.
    live: bool,
    /// What the parents pass down (Python's `properties` argument).
    properties: Vec<ActionProperty>,
}

impl<'a> ActionContext<'a> {
    fn new(outputs: &'a mut Outputs, dispatch: &'a mut Dispatch, live: bool) -> Self {
        Self {
            outputs,
            dispatch,
            live,
            properties: Vec::new(),
        }
    }

    /// The Run's clock (the input thread's; a `VirtualClock` in tests).
    pub fn clock(&self) -> Arc<dyn Clock> {
        self.dispatch.run_scope.clock()
    }

    /// Python `clock.monotonic()` on the Run's clock.
    pub fn monotonic(&self) -> Duration {
        self.clock().monotonic()
    }

    /// Python `clock.now()` on the Run's clock.
    pub fn now(&self) -> SystemTime {
        self.clock().now()
    }

    /// The properties the parents passed down; a binding starts with none, so does a timer
    /// (Python passes `[]` there).
    pub fn properties(&self) -> &[ActionProperty] {
        &self.properties
    }

    pub fn has_property(&self, property: ActionProperty) -> bool {
        self.properties.contains(&property)
    }

    /// Runs `f` (the children) with `property` added to what is passed down
    /// (`properties + [property]`, e.g. Smart Toggle's DisableAutoRelease).
    pub fn with_property<R>(
        &mut self,
        property: ActionProperty,
        f: impl FnOnce(&mut ActionContext<'_>) -> R,
    ) -> R {
        let len = self.properties.len();
        self.properties.push(property);
        let result = f(self);
        self.properties.truncate(len);
        result
    }

    /// Calls `f` at every mode change of this Run until it returns true (Python
    /// `ModeChangeActions.register`; 06 S88). A key already watched gets the new `f` in its
    /// place. Run start and Stop forget every watch; Stop's own mode change calls none.
    pub fn watch_mode_change<F>(&mut self, key: ModeWatchKey, f: F)
    where
        F: FnMut(&ModeChange<'_>) -> bool + Send + 'static,
    {
        let watchers = &mut self.dispatch.mode_watchers;
        match watchers.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = Box::new(f),
            None => watchers.push((key, Box::new(f))),
        }
    }

    /// `ModeChangeActions.unregister`.
    pub fn unwatch_mode_change(&mut self, key: &ModeWatchKey) {
        self.dispatch.mode_watchers.retain(|(k, _)| k != key);
    }

    /// Calls `f` on the input thread after `delay` (Python `run_scope.timer`); Stop cancels
    /// it, or runs it at once with [`AtStop::Fire`].
    pub fn timer<F>(&self, name: &str, delay: Duration, at_stop: AtStop, f: F) -> ActionTimer
    where
        F: FnOnce(&mut ActionContext<'_>) + Send + 'static,
    {
        // The chain of the event that set the timer goes on when it fires (`logical_loop`, 06
        // S94a: a macro step or a delayed send continues its event's chain).
        let path = self.dispatch.ld_path.clone();
        // A one-end parent (a press-only Condition) stays one-end when its timer fires: no
        // release would end a hold the timer's press started. Nothing else is carried.
        let one_end = self.has_property(ActionProperty::OneEnd);
        self.dispatch
            .run_scope
            .timer(name, delay, at_stop, move |ctx| {
                ctx.dispatch.ld_path = path;
                if one_end {
                    ctx.properties.push(ActionProperty::OneEnd);
                }
                f(ctx);
            })
    }

    /// Like [`timer`](Self::timer), but `f` runs with the properties the parents pass down
    /// now: Python's closure keeps `properties` (`_pulse_event`'s release). Other timers
    /// start with none.
    pub fn timer_keeping_properties<F>(
        &self,
        name: &str,
        delay: Duration,
        at_stop: AtStop,
        f: F,
    ) -> ActionTimer
    where
        F: FnOnce(&mut ActionContext<'_>) + Send + 'static,
    {
        let properties = self.properties.clone();
        self.timer(name, delay, at_stop, move |ctx| {
            ctx.properties = properties;
            f(ctx);
        })
    }

    pub fn run_scope(&self) -> &RunScope {
        &self.dispatch.run_scope
    }

    /// Other inputs' and outputs' state now (Condition's checks); a Logical Device control
    /// reads from the Run's Logical Device.
    pub fn inputs(&self) -> &dyn InputState {
        &self.dispatch.inputs
    }

    /// A mode or pause request, applied once the binding returns, or before its next
    /// Logical Device send.
    pub fn request(&self, request: Request) {
        self.dispatch.requests.push(request);
    }

    /// Sends `event` (a Logical Device input) into dispatch at once: its bindings run before
    /// this returns, as Python's emit on the input thread does (`modules/runtime.py`, 06
    /// S100); requests made so far are applied first. Leave `event.mode` empty for the
    /// current mode.
    ///
    /// Returns false when the send was dropped: the loop guard stopped it (a loop between
    /// controls, told once), or input is cut (Stop). A relative loop ends then (06 S94).
    pub fn send_logical(&mut self, mut event: Event) -> bool {
        if !self.live {
            return false;
        }
        event.synthetic = true;
        self.dispatch.send_logical(self.outputs, event)
    }

    /// The Logical Device controls the event under way came through (`logical_loop.chain_of`);
    /// an action that sends later, from its own timer, keeps this to continue the chain.
    pub fn logical_chain(&self) -> Vec<(InputType, u32)> {
        self.dispatch.ld_path.clone()
    }

    /// [`send_logical`](Self::send_logical) continuing `chain`, or this thread's chain when
    /// that is longer (`logical_loop.guarded(..., chain)`).
    pub fn send_logical_in_chain(&mut self, chain: &[(InputType, u32)], event: Event) -> bool {
        let current = &mut self.dispatch.ld_path;
        if chain.len() <= current.len() {
            return self.send_logical(event);
        }
        let before = std::mem::replace(current, chain.to_vec());
        let sent = self.send_logical(event);
        self.dispatch.ld_path = before;
        sent
    }
}

/// What an action passes down to its children (Python `ActionProperty`, gremlin/types.py:542).
/// Only the ones read at Run time are here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionProperty {
    /// The outputs below do not hold the binding pending for their release (Smart Toggle;
    /// Map to vJoy and Map to Logical Device read it).
    DisableAutoRelease,
    /// The parent acts on the press only, or on the release only: Map to vJoy sets its
    /// button without holding it, as no release would end the hold.
    OneEnd,
}

/// What a mode-change watch is kept under (Python's `Hashable` key): an owner (the action's
/// id) and an input.
pub type ModeWatchKey = (String, InputKey);

type ModeWatcher = Box<dyn FnMut(&ModeChange<'_>) -> bool + Send>;

/// A mode change as a watch sees it (`ModeChangeCallback(old_mode, new_mode)`).
pub struct ModeChange<'a> {
    pub old_mode: &'a str,
    pub new_mode: &'a str,
    lookup: &'a Table,
}

impl ModeChange<'_> {
    /// Whether both modes route `key` to the same binding (06 S88, `is_same_binding`).
    pub fn is_same_binding(&self, key: &InputKey, old_mode: &str, new_mode: &str) -> bool {
        same_binding(self.lookup, key, old_mode, new_mode)
    }
}

/// `EventHandler.is_same_binding` (gremlin/event_handler.py:689): an inheriting mode shares
/// its parent's list; no binding in either mode is not the same binding.
fn same_binding(lookup: &Table, key: &InputKey, old_mode: &str, new_mode: &str) -> bool {
    let list = |mode: &str| lookup.get(mode).and_then(|t| t.get(key)).copied();
    matches!((list(old_mode), list(new_mode)), (Some(a), Some(b)) if a == b)
}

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
struct StateTable {
    inputs: HashMap<InputKey, InputValue>,
    switched: HashSet<InputKey>,
    /// A Run is on: a press switches its button or key (02 S41a).
    switching: bool,
    connected: HashSet<String>,
    vjoy: HashMap<(u32, InputType, u32), InputValue>,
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
    fn read(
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

    fn key(scan_code: u32, extended: bool) -> InputKey {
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
struct Inputs {
    app: Box<dyn InputState>,
    logical: LogicalDevice,
}

impl Inputs {
    /// A Logical Device control's value (neutral when it has no such control); None for
    /// any other device.
    fn logical(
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

/// Why a Logical Device file row was not kept.
enum LoadRefusal {
    /// A `ValueError` of `_load_entry`: its text as is.
    Value(&'static str),
    /// A `GremlinError`: shown in its repr form (`'text'`); its text logs when made.
    Gremlin(crate::error::ErrorText),
    /// A `ValueError` with a text made for the row.
    Text(String),
}

impl LoadRefusal {
    fn shown(&self) -> String {
        match self {
            Self::Value(t) => (*t).to_owned(),
            Self::Text(t) => t.clone(),
            Self::Gremlin(t) => crate::py_repr::str_repr(t.as_str()),
        }
    }
}

/// One file row as `LogicalRows._load_entry` + `create` read it; `labels` gains the new
/// control's label only when the row is kept.
fn load_row(
    row: &serde_json::Value,
    kept: &[LogicalControl],
    labels: &mut HashMap<String, (InputType, u32)>,
    names: &mut HashMap<(InputType, u32), (String, bool)>,
) -> std::result::Result<LogicalControl, LoadRefusal> {
    use serde_json::Value as J;
    let J::Object(entry) = row else {
        return Err(LoadRefusal::Value("not a control"));
    };
    let input_type = match entry.get("type") {
        Some(J::String(name)) => {
            // `to_enum` lower-cases but doesn't trim.
            let ty = (name.trim() == name)
                .then(|| InputType::from_name(name).ok())
                .flatten()
                .ok_or_else(|| {
                    LoadRefusal::Gremlin(crate::error::ErrorText::made("Invalid type in lookup"))
                })?;
            if !matches!(
                ty,
                InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat
            ) {
                return Err(LoadRefusal::Value("unknown control type"));
            }
            ty
        }
        _ => return Err(LoadRefusal::Value("unknown control type")),
    };
    let not_number = LoadRefusal::Value("the control number isn't a number");
    let value: f64 = match entry.get("id") {
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        // Python `float(text)`: surrounding whitespace is allowed.
        Some(J::String(text)) => python_float(text).ok_or(not_number)?,
        _ => return Err(LoadRefusal::Value("no control number")),
    };
    if !value.is_finite() {
        return Err(LoadRefusal::Value("the control number isn't a number"));
    }
    if value.fract() != 0.0 || value < 1.0 {
        return Err(LoadRefusal::Value(
            "the control number isn't a whole number from 1",
        ));
    }
    // Python keeps any size of whole number; control numbers here are u32 (the profile
    // and event types are too), so a larger one can't be held (RUST-LD-BIGID).
    if value > f64::from(u32::MAX) {
        return Err(LoadRefusal::Value(
            "the control number is too large for this program",
        ));
    }
    let mut texts: [String; 4] = Default::default();
    for (slot, key) in texts
        .iter_mut()
        .zip(["label", "user-label", "group", "uid"])
    {
        match entry.get(key) {
            None | Some(J::Null) => {}
            Some(J::String(text)) => slot.clone_from(text),
            Some(_) => return Err(LoadRefusal::Text(format!("{key} isn't text"))),
        }
    }
    let [label, user_label, _, uid] = texts;
    if !uid.is_empty() && kept.iter().any(|c| c.uid == uid) {
        return Err(LoadRefusal::Value(
            "a control with the same uid is already there",
        ));
    }
    if !label.is_empty() && labels.contains_key(&label) {
        return Err(LoadRefusal::Gremlin(crate::error::ErrorText::made(
            format!("An input named {label} already exists"),
        )));
    }
    // A number already used by this type becomes the lowest free one.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut id = value as u32;
    let used = |id: u32| {
        kept.iter()
            .any(|c| c.input_type == input_type && c.id == id)
    };
    if used(id) {
        id = (1..).find(|n| !used(*n)).unwrap_or(id);
    }
    let label = if label.is_empty() {
        let word = match input_type {
            InputType::JoystickAxis => "Axis",
            InputType::JoystickButton => "Button",
            _ => "Hat",
        };
        let base = format!("{word} {id}");
        let (mut name, mut copy) = (base.clone(), 1);
        while labels.contains_key(&name) {
            copy += 1;
            name = format!("{base} ({copy})");
        }
        name
    } else {
        label
    };
    labels.insert(label, (input_type, id));
    // `second_name` (the user's name, when it says more than the system name) and
    // `hide_system` (only with a second name).
    let user_label = user_label.trim().to_owned();
    let second = !user_label.is_empty() && user_label != system_name(input_type, id);
    let hidden = matches!(entry.get("hide-system"), Some(J::Bool(true)));
    names.insert(
        (input_type, id),
        (
            if second { user_label } else { String::new() },
            hidden && second,
        ),
    );
    Ok(LogicalControl {
        input_type,
        id,
        uid,
    })
}

/// One Logical Device control (`LogicalRows.Input`): its type, number and permanent uid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalControl {
    pub input_type: InputType,
    pub id: u32,
    pub uid: String,
}

/// The Logical Device's controls and their values (`gremlin/logical_device.py`
/// `LogicalDevice`). A shared handle: clones see the same values, so Map to Logical
/// Device's writes are what Condition reads. The app hands in the controls of the
/// Logical Device module file (D-04-LD-FILE).
#[derive(Clone, Default)]
pub struct LogicalDevice {
    controls: Arc<Vec<LogicalControl>>,
    values: LogicalValues,
    /// Label -> control (`_label_lookup`), set by [`LogicalDevice::with_labels`].
    labels: Arc<HashMap<String, (InputType, u32)>>,
    /// Per control, the user's name (empty: none) and the hide-system flag, as the module file
    /// gives them (`second_name`, `hide_system`); only [`LogicalDevice::from_rows`] sets them.
    names: Arc<HashMap<(InputType, u32), (String, bool)>>,
    /// Who holds each button down through Map to Logical Device.
    holds: Arc<Mutex<ButtonHolds>>,
}

/// The Logical Device's live values, one map shared by the rows' owner
/// (`core::logical_device`) and every Run device made from it (`_VALUE_LOCK`).
pub type LogicalValues = Arc<Mutex<HashMap<(InputType, u32), InputValue>>>;

/// `Input.system_name`: "Button 3".
fn system_name(input_type: InputType, id: u32) -> String {
    let word = match input_type {
        InputType::JoystickAxis => "Axis",
        InputType::JoystickButton => "Button",
        _ => "Hat",
    };
    format!("{word} {id}")
}

impl LogicalDevice {
    pub fn new(controls: Vec<LogicalControl>) -> Self {
        Self {
            controls: Arc::new(controls),
            values: Arc::default(),
            labels: Arc::default(),
            names: Arc::default(),
            holds: Arc::default(),
        }
    }

    /// The Run's device over the rows' owner (J2-W7): its controls, labels and names as the
    /// rows hold them now, its values the owner's own map, so what the Run writes the
    /// Logical page reads and a Stop's reset reaches both.
    pub fn from_parts(
        controls: Vec<LogicalControl>,
        labels: HashMap<String, (InputType, u32)>,
        names: HashMap<(InputType, u32), (String, bool)>,
        values: LogicalValues,
    ) -> Self {
        Self {
            controls: Arc::new(controls),
            values,
            labels: Arc::new(labels),
            names: Arc::new(names),
            holds: Arc::default(),
        }
    }

    /// `Input.choice_label`: "Button 3 — Fire", the user's name alone when the system name is
    /// hidden, the system name when there is no user name.
    pub fn choice_label(&self, input_type: InputType, id: u32) -> String {
        let system = system_name(input_type, id);
        match self.names.get(&(input_type, id)) {
            Some((second, hidden)) if !second.is_empty() => {
                if *hidden {
                    second.clone()
                } else {
                    format!("{system} — {second}")
                }
            }
            _ => system,
        }
    }

    /// The controls' labels from the module file, one per control in order (None or ""
    /// when the file gives none), as `create` makes them: the given label, else
    /// "{Type} {number}" with the lowest free " (2)", " (3)"... when that name is taken. A
    /// given label already taken names nothing (Python refuses that control).
    #[must_use]
    pub fn with_labels(mut self, given: &[Option<String>]) -> Self {
        let mut labels: HashMap<String, (InputType, u32)> = HashMap::new();
        for (control, label) in self.controls.iter().zip(given) {
            let key = (control.input_type, control.id);
            match label.as_deref().filter(|l| !l.is_empty()) {
                Some(label) => {
                    labels.entry(label.to_owned()).or_insert(key);
                }
                None => {
                    let word = match control.input_type {
                        InputType::JoystickAxis => "Axis",
                        InputType::JoystickButton => "Button",
                        _ => "Hat",
                    };
                    let base = format!("{word} {}", control.id);
                    let (mut label, mut copy) = (base.clone(), 1);
                    while labels.contains_key(&label) {
                        copy += 1;
                        label = format!("{base} ({copy})");
                    }
                    labels.insert(label, key);
                }
            }
        }
        self.labels = Arc::new(labels);
        self
    }

    /// The Logical Device from the module file's control rows, one at a time and in order
    /// as `LogicalRows.load_dict` does (`_load_entry`, `create`): a row Python can't read, or
    /// refuses (a label already taken, a uid already there), is skipped and named in the
    /// returned warnings (also logged, at the `system` target, as Python does); a number
    /// already used by that type becomes the lowest free one; no label is "Button 3" with
    /// the lowest free " (2)", " (3)"...
    pub fn from_rows(rows: &[serde_json::Value]) -> (Self, Vec<String>) {
        let mut controls: Vec<LogicalControl> = Vec::new();
        let mut labels: HashMap<String, (InputType, u32)> = HashMap::new();
        let mut names = HashMap::new();
        let mut warnings = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            match load_row(row, &controls, &mut labels, &mut names) {
                Ok(control) => controls.push(control),
                Err(error) => {
                    let mut short = crate::py_repr::value_repr(row);
                    if short.chars().count() > 80 {
                        short = short.chars().take(77).collect::<String>() + "...";
                    }
                    let warning = format!(
                        "Logical Device control {} skipped ({short}): {}. It is kept in the file as it is.",
                        index + 1,
                        error.shown()
                    );
                    log::warn!(target: "system", "{warning}");
                    warnings.push(warning);
                }
            }
        }
        let ld = Self {
            controls: Arc::new(controls),
            values: Arc::default(),
            labels: Arc::new(labels),
            names: Arc::new(names),
            holds: Arc::default(),
        };
        (ld, warnings)
    }

    /// The control with this label (`device[label]`); None when no control has it.
    pub fn by_label(&self, label: &str) -> Option<(InputType, u32)> {
        self.labels.get(label).copied()
    }

    /// A control's value by its uid, else its label (`_logical`); None: there is none.
    pub fn value_by_name(&self, key: &str) -> Option<InputValue> {
        let (input_type, id) = match self.controls.iter().find(|c| c.uid == key) {
            Some(control) => (control.input_type, control.id),
            None => self.by_label(key)?,
        };
        self.value(input_type, id)
    }

    pub fn controls(&self) -> &[LogicalControl] {
        &self.controls
    }

    pub fn exists(&self, input_type: InputType, id: u32) -> bool {
        self.controls
            .iter()
            .any(|c| c.input_type == input_type && c.id == id)
    }

    /// `resolve_logical_reference`: a uid wins, and one the device lacks is missing (never
    /// re-targeted by number); no uid, the type and number when such a control exists.
    pub fn resolve(&self, uid: &str, input_type: InputType, id: u32) -> Option<(InputType, u32)> {
        if !uid.is_empty() {
            return self
                .controls
                .iter()
                .find(|c| c.uid == uid)
                .map(|c| (c.input_type, c.id));
        }
        self.exists(input_type, id).then_some((input_type, id))
    }

    /// The control's value now (neutral until written); None when there is no such control.
    pub fn value(&self, input_type: InputType, id: u32) -> Option<InputValue> {
        if !self.exists(input_type, id) {
            return None;
        }
        Some(
            lock(&self.values)
                .get(&(input_type, id))
                .copied()
                .unwrap_or(neutral(input_type)),
        )
    }

    /// `Input.update`: sets the control directly; a button let go here forgets who held it.
    pub fn update(&self, input_type: InputType, id: u32, value: InputValue) {
        if value == InputValue::Button(false) {
            lock(&self.holds).overrule(Self::HOLDS, id);
        }
        lock(&self.values).insert((input_type, id), value);
    }

    /// The device number [`ButtonHolds`] keeps this device's buttons under (it has only one).
    const HOLDS: u32 = 0;

    /// Map to Logical Device's button: `source` (one action on its input) holds it or lets
    /// go; the button lets go with its last holder. False when another input still holds it:
    /// nothing changes and nothing is sent.
    pub fn hold_button(&self, id: u32, source: u64, pressed: bool) -> bool {
        {
            let mut holds = lock(&self.holds);
            if pressed {
                holds.press(Self::HOLDS, id, source, true);
            } else if !holds.release(Self::HOLDS, id, source) {
                return false;
            }
        }
        lock(&self.values).insert((InputType::JoystickButton, id), InputValue::Button(pressed));
        true
    }

    /// Forgets every hold; the buttons stay as they are.
    pub fn forget_holds(&self) {
        lock(&self.holds).clear();
    }

    /// Every control back to rest, at Stop (`reset_values`, decision R1, 06 S85).
    pub fn reset_values(&self) {
        self.forget_holds();
        lock(&self.values).clear();
    }
}

// ---- Actions ---------------------------------------------------------------------------

/// A run-time action (Python `AbstractFunctor`).
pub trait Action: Send {
    /// Runs the action for one event. `value.current` may be changed for the actions after
    /// this one (Python passes the same `Value` on). True when the action acted; a parent
    /// still runs every child either way (`base_classes.py` `_process_event`, upstream
    /// e30732f8). Outputs, Run timers, requests and Logical Device sends go through `ctx`.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool;

    /// True while this action or a child still needs the event that ends the activation, so
    /// the binding stays pending across a mode change (06 S38; `AbstractFunctor.waits_for_end`).
    fn waits_for_end(&self) -> bool {
        false
    }

    /// Stops outputs that go on without input (relative axis motion); `AbstractFunctor.reset`.
    fn reset(&mut self) {}

    /// The action has `ActionProperty.AlwaysExecute` (it runs while paused: Pause / Resume).
    fn always_execute(&self) -> bool {
        false
    }

    /// The action works its output out from an axis of this stick (Merge Axis, Dual Axis
    /// Deadzone), so it is worked out again when the stick is unplugged (05 S105).
    fn reads_axes_of(&self, _device_guid: &str) -> bool {
        false
    }

    /// The stick was unplugged and its axes read centred: work out again, and only, what
    /// reads an axis of it, so nothing else in the binding fires (a press, a macro, a mode
    /// change). A reader works itself out; a container passes it on to the readers in the
    /// children that would take an axis event now ([`work_out_readers`]); the default does
    /// nothing (05 S105).
    fn work_out_centred(
        &mut self,
        _device_guid: &str,
        _event: &Event,
        _value: &mut Value,
        _ctx: &mut ActionContext<'_>,
    ) {
    }
}

/// [`Action::work_out_centred`] for the children that read an axis of the stick, each on its
/// own copy of the value.
pub fn work_out_readers(
    children: &mut [Box<dyn Action>],
    device_guid: &str,
    event: &Event,
    value: &Value,
    ctx: &mut ActionContext<'_>,
) {
    for child in children {
        if child.reads_axes_of(device_guid) {
            let mut own = *value;
            child.work_out_centred(device_guid, event, &mut own, ctx);
        }
    }
}

/// Children run in order with the same value (Python `RootFunctor`, `_process_event`).
#[derive(Default)]
pub struct ActionSequence {
    children: Vec<Box<dyn Action>>,
}

impl ActionSequence {
    pub fn new(children: Vec<Box<dyn Action>>) -> Self {
        Self { children }
    }

    pub fn children(&self) -> &[Box<dyn Action>] {
        &self.children
    }
}

impl Action for ActionSequence {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let mut acted = false;
        for child in &mut self.children {
            if child.process(event, value, ctx) {
                acted = true;
            }
        }
        acted
    }

    fn waits_for_end(&self) -> bool {
        self.children.iter().any(|c| c.waits_for_end())
    }

    fn reset(&mut self) {
        for child in &mut self.children {
            child.reset();
        }
    }

    /// Any direct child (Python `CallbackObject.always_execute` reads the root's children).
    fn always_execute(&self) -> bool {
        self.children.iter().any(|c| c.always_execute())
    }

    fn reads_axes_of(&self, device_guid: &str) -> bool {
        self.children.iter().any(|c| c.reads_axes_of(device_guid))
    }

    fn work_out_centred(
        &mut self,
        device_guid: &str,
        event: &Event,
        value: &mut Value,
        ctx: &mut ActionContext<'_>,
    ) {
        work_out_readers(&mut self.children, device_guid, event, value, ctx);
    }
}

/// An action type this program does not know: kept in the file, does nothing at Run, its
/// children never run (Python `gremlin/unknown_action.py` `UnknownFunctor`).
pub struct UnknownAction {
    pub tag: String,
}

impl Action for UnknownAction {
    fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
        false
    }
}

/// An action's activation mode (Python `ActionActivationMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationMode {
    Deactivated,
    Press,
    Release,
    Both,
    Disallowed,
}

impl ActivationMode {
    pub fn from_name(text: &str) -> Result<Self> {
        match text.trim() {
            "deactivated" => Ok(Self::Deactivated),
            "press" => Ok(Self::Press),
            "release" => Ok(Self::Release),
            "both" => Ok(Self::Both),
            "disallowed" => Ok(Self::Disallowed),
            other => Err(GremlinError::gremlin(format!(
                "Invalid action activation mode: {other}"
            ))),
        }
    }
}

/// The value that ends an activation: a release (a press when inverted) or a hat centre;
/// never an axis (`base_classes.py` `_is_end_value`).
pub fn is_end_value(current: InputValue, inverted: bool) -> bool {
    match current {
        InputValue::Hat(direction) => direction == HatDirection::Center,
        InputValue::Axis(_) => false,
        InputValue::Button(pressed) => pressed == inverted,
    }
}

/// `AbstractFunctor._should_execute` and `_awaiting_end`: whether an action runs for a
/// value, and whether it is waiting for the ending event (06 S38, S38a).
#[derive(Clone, Copy, Debug)]
pub struct Activation {
    pub mode: ActivationMode,
    awaiting_end: bool,
}

impl Activation {
    pub fn new(mode: ActivationMode) -> Self {
        Self {
            mode,
            awaiting_end: false,
        }
    }

    /// From the action's `activation-mode` property.
    pub fn from_element(element: &Element) -> Result<Self> {
        let text = property_text(element, "activation-mode").ok_or_else(|| {
            GremlinError::profile(format!(
                "Action {} has no activation-mode",
                element.attribute("id").unwrap_or("?")
            ))
        })?;
        Ok(Self::new(ActivationMode::from_name(&text)?))
    }

    /// A Foreign value runs only activation Both with the end value; a Native run that
    /// starts a press and release pair waits for the end. Disallowed is an error in Python
    /// (raised and logged); here it does not run.
    pub fn should_execute(&mut self, value: &Value, inverted: bool) -> bool {
        if value.mode_type() == ModeType::Foreign {
            let run = self.mode == ActivationMode::Both && is_end_value(value.current, inverted);
            if run {
                self.awaiting_end = false;
            }
            return run;
        }
        let run = match self.mode {
            ActivationMode::Both => true,
            ActivationMode::Deactivated | ActivationMode::Disallowed => false,
            ActivationMode::Press => is_pressed(value.current),
            ActivationMode::Release => !is_pressed(value.current),
        };
        if run {
            self.awaiting_end = self.mode == ActivationMode::Both
                && !matches!(value.current, InputValue::Axis(_))
                && !is_end_value(value.current, inverted);
        }
        run
    }

    pub fn awaiting_end(&self) -> bool {
        self.awaiting_end
    }
}

/// Python truthiness of `value.current` for Press / Release: an axis is true unless 0.0,
/// a hat unless centred.
fn is_pressed(current: InputValue) -> bool {
    match current {
        InputValue::Button(pressed) => pressed,
        InputValue::Axis(v) => v != 0.0,
        InputValue::Hat(direction) => direction != HatDirection::Center,
    }
}

/// The text of `<property><name>name</name><value>...</value></property>` of an action.
pub fn property_text(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .map(|v| v.text().unwrap_or_default())
}

/// Every `action-id` below `element`, in file order (Python `util.read_action_ids`).
pub fn action_ids(element: &Element) -> Vec<String> {
    let mut ids = Vec::new();
    collect_ids(element, &mut ids);
    ids
}

fn collect_ids(element: &Element, ids: &mut Vec<String>) {
    for child in element.elements() {
        if child.tag == "action-id" {
            ids.push(child.text().unwrap_or_default().trim().to_owned());
        }
        collect_ids(child, ids);
    }
}

// ---- Building --------------------------------------------------------------------------

/// Builds one action from its library element. `Ok(None)`: the action is not finished and
/// is left out of the Run with one log line (05 Q3, `base_classes.is_unfinished`).
pub type ActionBuilder = fn(&Element, &BuildContext<'_>) -> Result<Option<Box<dyn Action>>>;

/// Called once at the start of every [`Wiring`] build, before any binding is built, with a
/// context of that build (the profile the wiring is built from). For parts of the app that
/// need what the builders reach (the Run's macro scheduler) without owning a binding.
pub type BuildHook = fn(&BuildContext<'_>);

/// The action builders by tag (the `type` attribute). `root` is built in.
pub struct ActionFactory {
    builders: HashMap<String, ActionBuilder>,
    build_hooks: Vec<BuildHook>,
    keys: KeyService,
    /// Options > Action > Macro > Default delay, as the app reads it from the settings
    /// (`profile.options_macro_delay`, the fallback 0.05 when unreadable).
    options_macro_delay: f64,
    /// The output module's read-back of vJoy values (`output.vjoy_value`), for actions
    /// that ask outside an event (`waits_for_end`).
    vjoy_reader: Option<Arc<dyn VJoyReader>>,
    osc_runtime: Option<Arc<dyn OscRuntime>>,
}

/// A keyboard with no keys beyond the built-in table: every other key is refused. The
/// default of a factory until the app sets the real layout.
struct NullKeyLayout;

impl KeyLayout for NullKeyLayout {
    fn scan_to_virtual(&self, _: u32) -> u32 {
        0xFF
    }
    fn virtual_to_scan(&self, _: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _: char) -> i16 {
        -1
    }
    fn to_unicode(&self, _: u32) -> Option<String> {
        None
    }
}

/// The keyboard layout service builders reach through [`BuildContext::keys`]: Python's
/// `keyboard.key_from_code` with its tables (`g_scan_code_to_key`), which every key of a
/// profile is looked up through when the profile loads.
pub struct KeyService {
    tables: Mutex<KeyTables>,
    layout: Arc<dyn KeyLayout + Send + Sync>,
}

impl KeyService {
    pub fn new(layout: Arc<dyn KeyLayout + Send + Sync>) -> Self {
        Self {
            tables: Mutex::new(KeyTables::new()),
            layout,
        }
    }

    /// The key for a scan code and extended flag, with its virtual code: the built-in
    /// table first, then the layout.
    ///
    /// # Errors
    /// `KeyboardError` ("Invalid scan code specified: (<scan>, <True|False>)") when Windows
    /// has no virtual key for it.
    pub fn key_from_code(&self, scan_code: u32, extended: bool) -> Result<Key> {
        let found = lock(&self.tables).key_from_code(self.layout.as_ref(), scan_code, extended)?;
        Ok(Key {
            scan_code,
            extended,
            virtual_code: found.virtual_code(),
        })
    }
}

impl Default for ActionFactory {
    fn default() -> Self {
        let mut factory = Self {
            builders: HashMap::new(),
            build_hooks: Vec::new(),
            keys: KeyService::new(Arc::new(NullKeyLayout)),
            options_macro_delay: 0.05,
            vjoy_reader: None,
            osc_runtime: None,
        };
        factory.register("root", build_root);
        factory
    }
}

impl ActionFactory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers (or replaces) the builder for `tag`.
    pub fn register(&mut self, tag: &str, builder: ActionBuilder) {
        self.builders.insert(tag.to_owned(), builder);
    }

    /// Adds a hook run at the start of every Wiring build (see [`BuildHook`]).
    pub fn on_build(&mut self, hook: BuildHook) {
        self.build_hooks.push(hook);
    }

    /// The action types registered, sorted (Python `PluginManager().tag_map`'s keys).
    pub fn tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self.builders.keys().cloned().collect();
        tags.sort();
        tags
    }

    pub fn is_registered(&self, tag: &str) -> bool {
        self.builders.contains_key(tag)
    }

    /// Sets the keyboard layout the builders look keys up on (the app passes the real one;
    /// a new factory knows only the built-in keys). Starts a fresh key table.
    pub fn set_key_layout(&mut self, layout: Arc<dyn KeyLayout + Send + Sync>) {
        self.keys = KeyService::new(layout);
    }

    /// Sets the Options default macro delay (Python reads
    /// `Configuration().value("action", "macro", "default-delay")` when the Run starts).
    pub fn set_options_macro_delay(&mut self, seconds: f64) {
        self.options_macro_delay = seconds;
    }

    /// Sets the read-back of vJoy values the output module gives (`output.vjoy_value`).
    pub fn set_vjoy_reader(&mut self, reader: Arc<dyn VJoyReader>) {
        self.vjoy_reader = Some(reader);
    }

    /// Sets OSC's rows for actions (`osc_persist.osc_rows()`): a Condition resolves its OSC
    /// input by uid.
    pub fn set_osc_runtime(&mut self, runtime: Arc<dyn OscRuntime>) {
        self.osc_runtime = Some(runtime);
    }
}

fn build_root(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    // RootData._from_xml reads the ids of its first <actions> (action_plugins/root:86).
    let ids = element.child("actions").map(action_ids).unwrap_or_default();
    Ok(Some(Box::new(ActionSequence::new(ctx.build_ids(&ids)?))))
}

/// What a builder can reach while it builds: the profile, its children, the request queue.
pub struct BuildContext<'a> {
    profile: &'a Profile,
    factory: &'a ActionFactory,
    requests: Requests,
    logical: &'a LogicalDevice,
    next_virtual: &'a Cell<u32>,
    place: String,
    /// The bound input's device id, profile device name and input word ("{GUID}", "EVO R",
    /// "Button 5"), for a Change Mode's cause (04 S101); None outside a binding.
    source: Option<(String, String, String)>,
    depth: Cell<usize>,
    /// The input type the action under construction works as: the binding's behaviour, or
    /// what a container such as Axis Delta sets for its children (05 S164).
    behavior: Cell<InputType>,
    /// The type each library action was first built as, across the whole Wiring build:
    /// a later binding of another type keeps the first (`Library._bound_types`).
    bound: &'a RefCell<HashMap<String, InputType>>,
    /// The ids already logged for a type clash (once each).
    clash_logged: &'a RefCell<HashSet<String>>,
    /// One shared value per type for the whole Wiring build (the singletons of a Run).
    slots: &'a RefCell<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl BuildContext<'_> {
    /// The device id, the profile's device name and the input word of the binding being
    /// built ("{GUID}", "EVO R", "Button 5"); None for a build hook. The id travels so the
    /// app can show the user's own name for the device (04 S102) without the input thread
    /// reading aliases.
    pub fn input_names(&self) -> Option<(&str, &str, &str)> {
        self.source
            .as_ref()
            .map(|(id, device, input)| (id.as_str(), device.as_str(), input.as_str()))
    }

    /// The Options default macro delay ([`ActionFactory::set_options_macro_delay`]).
    pub fn options_macro_delay(&self) -> f64 {
        self.factory.options_macro_delay
    }

    /// The vJoy read-back the app set, if any ([`ActionFactory::set_vjoy_reader`]).
    pub fn vjoy_reader(&self) -> Option<Arc<dyn VJoyReader>> {
        self.factory.vjoy_reader.clone()
    }

    /// OSC's rows the app set, if any ([`ActionFactory::set_osc_runtime`]).
    pub fn osc_runtime(&self) -> Option<Arc<dyn OscRuntime>> {
        self.factory.osc_runtime.clone()
    }

    /// The one `T` of this wiring, made on first ask: what Python keeps as a singleton for
    /// a Run (`MacroManager()`). Builders and build hooks of one wiring see the same one.
    pub fn slot<T: Default + Send + Sync + 'static>(&self) -> Arc<T> {
        let mut slots = self.slots.borrow_mut();
        let any = slots
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Arc::new(T::default()) as Arc<dyn Any + Send + Sync>)
            .clone();
        drop(slots);
        any.downcast::<T>()
            .unwrap_or_else(|_| unreachable!("slot keyed by its own type"))
    }

    pub fn profile(&self) -> &Profile {
        self.profile
    }

    /// The Logical Device the Run uses (a shared handle: clone it to keep it).
    pub fn logical_device(&self) -> &LogicalDevice {
        self.logical
    }

    /// A new identifier for a virtual button (`CallbackObject.c_next_virtual_identifier`,
    /// shared with the axis and hat buttons of the bindings).
    pub fn next_virtual_id(&self) -> u32 {
        let id = self.next_virtual.get();
        self.next_virtual.set(id + 1);
        id
    }

    /// The keyboard layout service: `key_from_code` as Python's profile load uses it.
    pub fn keys(&self) -> &KeyService {
        &self.factory.keys
    }

    /// A handle for asking the wiring to change mode or pause (Change Mode, Pause / Resume).
    pub fn requests(&self) -> Requests {
        self.requests.clone()
    }

    /// Builds an action element through its tag's builder; an unknown tag gives an
    /// [`UnknownAction`].
    pub fn build(&self, element: &Element) -> Result<Option<Box<dyn Action>>> {
        let tag = element.attribute("type").unwrap_or("unknown");
        let Some(builder) = self.factory.builders.get(tag) else {
            return Ok(Some(Box::new(UnknownAction {
                tag: tag.to_owned(),
            })));
        };
        let depth = self.depth.get();
        if depth >= BUILD_DEPTH_LIMIT {
            // UNLOGGED: Rust-only depth limit; Python has none.
            return Err(GremlinError::Profile(ErrorText::unlogged(format!(
                "Actions on {} nest deeper than {BUILD_DEPTH_LIMIT}",
                self.place
            ))));
        }
        self.depth.set(depth + 1);
        let built = builder(element, self);
        self.depth.set(depth);
        let built = built?;
        if built.is_none() {
            log::warn!(
                target: "system",
                "not finished: {tag} on {} (left out of the Run)",
                self.place
            );
        }
        Ok(built)
    }

    /// The input type the action being built works as (`data.behavior_type`, 05 S164): the
    /// binding's behaviour, or the one a container gave its children.
    pub fn behavior(&self) -> InputType {
        self.behavior.get()
    }

    /// Builds these library actions in order as `behavior`, then puts the previous
    /// behaviour back (`child_behavior`: Axis Delta and Hat Buttons hold button actions).
    pub fn build_ids_as(
        &self,
        ids: &[String],
        behavior: InputType,
    ) -> Result<Vec<Box<dyn Action>>> {
        let before = self.behavior.replace(behavior);
        let built = self.build_ids(ids);
        self.behavior.set(before);
        built
    }

    /// Builds the library action with this id as the current behaviour; an action an
    /// earlier binding built as another type keeps that type and is logged once
    /// (`Library.bind_behavior`).
    pub fn build_id(&self, id: &str) -> Result<Option<Box<dyn Action>>> {
        // A child the profile doesn't have is left out (05 S67); a binding's own root is not
        // (`build_binding_root`).
        if self.profile.action(id).is_none() {
            log::warn!(
                target: "system",
                "{}: the action {id} is missing from the profile and is left out.",
                self.place
            );
            return Ok(None);
        }
        let wanted = self.behavior.get();
        let first = *self
            .bound
            .borrow_mut()
            .entry(id.to_owned())
            .or_insert(wanted);
        if first == wanted {
            return self.build_id_unbound(id);
        }
        if self.clash_logged.borrow_mut().insert(id.to_owned()) {
            log::warn!(
                target: "system",
                "Action '{id}' is used by inputs of different types; at {} it keeps working as {}.",
                self.place,
                first.name()
            );
        }
        let before = self.behavior.replace(first);
        let built = self.build_id_unbound(id);
        self.behavior.set(before);
        built
    }

    /// A binding's root action: not entered in the first-type map (Python binds the root
    /// itself without it).
    fn build_binding_root(&self, id: &str) -> Result<Option<Box<dyn Action>>> {
        self.build_id_unbound(id)
    }

    fn build_id_unbound(&self, id: &str) -> Result<Option<Box<dyn Action>>> {
        let element = self.profile.action(id).ok_or_else(|| {
            GremlinError::profile(format!("{}: no library action {id}", self.place))
        })?;
        self.build(element)
    }

    /// Builds these library actions in order, leaving out unfinished ones.
    pub fn build_ids(&self, ids: &[String]) -> Result<Vec<Box<dyn Action>>> {
        let mut built = Vec::new();
        for id in ids {
            if let Some(action) = self.build_id(id)? {
                built.push(action);
            }
        }
        Ok(built)
    }
}

// ---- Requests from actions -------------------------------------------------------------

/// What an action asks of the wiring; applied right after the action's binding has run.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    SwitchMode(String),
    TemporaryMode(String),
    PreviousMode,
    UnwindMode,
    /// The end of a Temporary change: unwinds only while the current mode is this one and
    /// temporary (`ChangeModeFunctor._release_temporary_mode`).
    ReleaseTemporary(String),
    /// A cycle through these modes from the current one (a one-off sequence).
    CycleModes(Vec<String>),
    /// A Cycle change through the action's own sequence (`ModeManager.cycle(sequence)`).
    Cycle(SharedModeSequence),
    Pause,
    Resume,
    ToggleActive,
    /// A script or a Condition met a failing vJoy driver (the reason): an error box shows
    /// and the profile pauses; nothing while it is paused already (06 Q10).
    VJoyFailed(String),
    /// Load Profile: Stop, open this profile file and Run it, on the main thread
    /// (`load_profile._load_on_main`, 06 S16, S105). The wiring only keeps it for the app
    /// ([`Wiring::take_profile_loads`]); a Stop before then drops it.
    LoadProfile(String),
    /// What made the next mode request (04 S101): a Change Mode action pushes its input, and
    /// a script [`ModeCause::Script`], just before its mode request. One with none has no cause.
    Cause(ModeCause),
}

impl Request {
    /// Asks for a mode change (takes the waiting [`Request::Cause`]).
    fn is_mode(&self) -> bool {
        matches!(
            self,
            Self::SwitchMode(_)
                | Self::TemporaryMode(_)
                | Self::PreviousMode
                | Self::UnwindMode
                | Self::ReleaseTemporary(_)
                | Self::CycleModes(_)
                | Self::Cycle(_)
        )
    }
}

/// A shared queue of [`Request`]s, cloned into actions at build time.
#[derive(Clone, Debug, Default)]
pub struct Requests(Arc<Mutex<Vec<Request>>>);

impl Requests {
    pub fn push(&self, request: Request) {
        lock(&self.0).push(request);
    }

    fn take(&self) -> Vec<Request> {
        std::mem::take(&mut *lock(&self.0))
    }
}

// ---- Modes -----------------------------------------------------------------------------

/// One entry of the mode stack (`mode_manager.Mode`); equal when all three fields are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mode {
    pub name: String,
    pub previous: Option<String>,
    pub is_temporary: bool,
}

impl Mode {
    pub fn new(name: &str, previous: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            previous: previous.map(str::to_owned),
            is_temporary: false,
        }
    }
}

/// A Cycle action's modes and its position in them (`mode_manager.ModeSequence`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModeSequence {
    pub modes: Vec<String>,
    current_index: Option<usize>,
}

impl ModeSequence {
    pub fn new(modes: Vec<String>) -> Self {
        Self {
            modes,
            current_index: None,
        }
    }

    /// `ModeSequence.next(current, known)`: with `current`, the mode after it (the first
    /// when it is not in the list); without, the sequence's own next. Modes not in `known`
    /// (deleted since) are stepped over; an empty `known` checks nothing. None for an
    /// empty sequence.
    pub fn next(&mut self, current: Option<&str>, known: &HashSet<String>) -> Option<String> {
        let len = self.modes.len();
        if len == 0 {
            return None;
        }
        let mut idx = match current {
            Some(current) => self
                .modes
                .iter()
                .position(|m| m == current)
                .map_or(0, |i| (i + 1) % len),
            None => self.current_index.map_or(0, |i| (i + 1) % len),
        };
        if !known.is_empty() {
            for _ in 0..len {
                if known.contains(&self.modes[idx]) {
                    break;
                }
                idx = (idx + 1) % len;
            }
        }
        self.current_index = Some(idx);
        Some(self.modes[idx].clone())
    }

    /// Where the sequence is (`_current_index`; None before the first step).
    pub fn position(&self) -> Option<usize> {
        self.current_index
    }
}

/// A [`ModeSequence`] an action keeps and hands to the wiring in [`Request::Cycle`];
/// clones share it, equal when they are the same one.
#[derive(Clone, Debug, Default)]
pub struct SharedModeSequence(pub Arc<Mutex<ModeSequence>>);

impl SharedModeSequence {
    pub fn new(modes: Vec<String>) -> Self {
        Self(Arc::new(Mutex::new(ModeSequence::new(modes))))
    }
}

impl PartialEq for SharedModeSequence {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The option "action / change-mode / resolution-mode": where a mode loop goes back to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResolutionMode {
    #[default]
    Oldest,
    Newest,
}

/// The mode history (`mode_manager.ModeManager`). Each change returns true when Python
/// emits `mode_changed`.
#[derive(Clone, Debug)]
pub struct ModeStack {
    stack: Vec<Mode>,
    known: HashSet<String>,
    pub resolution: ResolutionMode,
}

impl ModeStack {
    /// `known`: the running profile's modes; a switch to any other is refused.
    pub fn new(known: HashSet<String>) -> Self {
        Self {
            stack: vec![Mode::new("Invalid", None)],
            known,
            resolution: ResolutionMode::default(),
        }
    }

    pub fn current(&self) -> &str {
        self.stack.last().map_or("Invalid", |m| m.name.as_str())
    }

    pub fn stack(&self) -> &[Mode] {
        &self.stack
    }

    /// A Run starts in `name` on a fresh stack (06 Q3, R3).
    pub fn start_run(&mut self, name: &str) -> bool {
        self.stack = vec![Mode::new(name, None)];
        true
    }

    /// At Stop temporary modes end, and the history with them.
    pub fn end_run(&mut self) -> bool {
        let before = self.current().to_owned();
        let name = self
            .stack
            .iter()
            .rev()
            .find(|m| !m.is_temporary)
            .map_or(before.clone(), |m| m.name.clone());
        self.stack = vec![Mode::new(&name, None)];
        name != before
    }

    pub fn cycle(&mut self, modes: &[String]) -> bool {
        self.cycle_sequence(&mut ModeSequence::new(modes.to_vec()))
    }

    /// `ModeManager.cycle(sequence)` (gremlin/mode_manager.py:429): the sequence steps on
    /// from the current mode; only the current mode left to go to, nothing changes.
    pub fn cycle_sequence(&mut self, sequence: &mut ModeSequence) -> bool {
        let current = self.current().to_owned();
        let Some(target) = sequence.next(Some(&current), &self.known) else {
            return false;
        };
        if target == current {
            return false;
        }
        self.switch_to(Mode::new(&target, Some(&current)))
    }

    /// Swaps the two top modes.
    pub fn previous(&mut self) -> bool {
        let n = self.stack.len();
        if n < 2 {
            return false;
        }
        self.stack.swap(n - 1, n - 2);
        true
    }

    /// Unwinds when the current mode is `name` and temporary; otherwise nothing.
    pub fn release_temporary(&mut self, name: &str) -> bool {
        match self.stack.last() {
            Some(top) if top.name == name && top.is_temporary => self.unwind(),
            _ => false,
        }
    }

    /// Drops the top mode.
    pub fn unwind(&mut self) -> bool {
        if self.stack.len() < 2 {
            return false;
        }
        self.stack.pop();
        true
    }

    pub fn switch_to(&mut self, mode: Mode) -> bool {
        if !self.known.is_empty() && !self.known.contains(&mode.name) {
            log::warn!(
                target: "system",
                "Mode '{}' is not in the profile: the mode was not changed.",
                mode.name
            );
            return false;
        }
        let mut stack = self.stack.clone();
        if let Some(idx) = stack.iter().position(|m| *m == mode) {
            match (mode.is_temporary, self.resolution) {
                (_, ResolutionMode::Oldest) => stack.truncate(idx),
                (false, ResolutionMode::Newest) => {
                    stack.drain(..=idx);
                }
                (true, ResolutionMode::Newest) => {
                    let mut idx2 = idx;
                    while idx2 > 0 && stack[idx2].is_temporary {
                        idx2 -= 1;
                    }
                    stack = stack[idx2..]
                        .iter()
                        .filter(|m| **m != mode)
                        .cloned()
                        .collect();
                    for i in 1..stack.len() {
                        let name = stack[i - 1].name.clone();
                        if stack[i].previous.as_deref() != Some(name.as_str()) {
                            stack[i].previous = Some(name);
                        }
                    }
                }
            }
        }
        stack.push(mode);
        self.stack = stack;
        true
    }

    pub fn temporary(&mut self, mut mode: Mode) -> bool {
        mode.is_temporary = true;
        self.switch_to(mode)
    }
}

// ---- Buttons made from an axis range or hat directions -----------------------------------

/// The up/down state of a virtual button (`code_runner.VirtualButton._fsm`).
#[derive(Clone, Copy, Debug, Default)]
struct ButtonState {
    down: bool,
}

impl ButtonState {
    fn press(&mut self) -> bool {
        !std::mem::replace(&mut self.down, true)
    }

    fn release(&mut self) -> bool {
        std::mem::replace(&mut self.down, false)
    }
}

/// An axis range as a button (06 S39; `code_runner.VirtualAxisButton`).
#[derive(Clone, Debug)]
pub struct VirtualAxisButton {
    lower_limit: f64,
    upper_limit: f64,
    direction: AxisButtonDirection,
    last_value: Option<f64>,
    held_from_start: bool,
    state: ButtonState,
}

impl VirtualAxisButton {
    pub fn new(lower_limit: f64, upper_limit: f64, direction: AxisButtonDirection) -> Self {
        Self {
            lower_limit,
            upper_limit,
            direction,
            last_value: None,
            held_from_start: false,
            state: ButtonState::default(),
        }
    }

    /// The button states this axis value sends, in order.
    pub fn update(&mut self, value: f64) -> Vec<bool> {
        let inside = self.lower_limit <= value && value <= self.upper_limit;
        let Some(last) = self.last_value.replace(value) else {
            // First value of the Run: nothing is sent, inside or not.
            self.held_from_start = inside;
            return Vec::new();
        };
        let moved = if last < value {
            AxisButtonDirection::Below
        } else if last > value {
            AxisButtonDirection::Above
        } else {
            AxisButtonDirection::Anywhere
        };
        let valid_direction =
            moved == self.direction || self.direction == AxisButtonDirection::Anywhere;
        let jumped = (last < self.lower_limit && value > self.upper_limit)
            || (last > self.upper_limit && value < self.lower_limit);
        if jumped {
            if !valid_direction {
                return Vec::new();
            }
            self.state.press();
            self.state.release();
            return vec![true, false];
        }
        if self.held_from_start {
            if !inside {
                self.held_from_start = false;
            }
            return Vec::new();
        }
        if inside && valid_direction {
            return if self.state.press() {
                vec![true]
            } else {
                Vec::new()
            };
        }
        if inside {
            return Vec::new();
        }
        if self.state.release() {
            vec![false]
        } else {
            Vec::new()
        }
    }
}

/// Hat directions as a button (`code_runner.VirtualHatButton`).
#[derive(Clone, Debug)]
pub struct VirtualHatButton {
    directions: Vec<HatDirection>,
    state: ButtonState,
}

impl VirtualHatButton {
    pub fn new(mut directions: Vec<HatDirection>) -> Self {
        // profile.VirtualHatButton keeps list(set(directions)).
        let mut seen = HashSet::new();
        directions.retain(|d| seen.insert(*d));
        Self {
            directions,
            state: ButtonState::default(),
        }
    }

    pub fn update(&mut self, value: Option<HatDirection>) -> Vec<bool> {
        let pressed = value.is_some_and(|d| self.directions.contains(&d));
        let changed = if pressed {
            self.state.press()
        } else {
            self.state.release()
        };
        if changed {
            vec![pressed]
        } else {
            Vec::new()
        }
    }
}

/// A virtual button of either kind.
#[derive(Clone, Debug)]
pub enum VirtualButton {
    Axis(VirtualAxisButton),
    Hat(VirtualHatButton),
}

impl VirtualButton {
    /// From a binding's `<virtual-button>` (`profile.VirtualAxisButton/VirtualHatButton.from_xml`).
    pub fn from_element(input_type: InputType, element: &Element) -> Result<Self> {
        let text = |tag: &str| {
            element
                .child(tag)
                .and_then(Element::text)
                // Python `read_subelement` raises ProfileError here (logged when made).
                .ok_or_else(|| GremlinError::profile(format!("<virtual-button> has no <{tag}>")))
        };
        let float = |tag: &str| -> Result<f64> {
            let t = text(tag)?;
            parse_py_float(&t)
                // UNLOGGED: Python's `float(x.text)` raises ValueError, not a GremlinError.
                .ok_or_else(|| {
                    GremlinError::Profile(ErrorText::unlogged(format!(
                        "<{tag}> '{t}' is not a number"
                    )))
                })
        };
        match input_type {
            InputType::JoystickAxis => Ok(Self::Axis(VirtualAxisButton::new(
                float("lower-limit")?,
                float("upper-limit")?,
                AxisButtonDirection::from_name(&text("axis-button-direction")?)
                    // UNLOGGED: `e` is Python's GremlinError from `to_enum`, already logged when made.
                    .map_err(|e| GremlinError::Profile(ErrorText::unlogged(e.to_string())))?,
            ))),
            InputType::JoystickHat => {
                let directions = element
                    .elements()
                    .filter(|e| e.tag == "hat-direction")
                    .map(|e| HatDirection::from_name(&e.text().unwrap_or_default()))
                    .collect::<Result<Vec<_>>>()
                    // UNLOGGED: `e` is Python's GremlinError from `to_enum`, already logged when made.
                    .map_err(|e| GremlinError::Profile(ErrorText::unlogged(e.to_string())))?;
                Ok(Self::Hat(VirtualHatButton::new(directions)))
            }
            // UNLOGGED: Rust-only guard; Python has no such text.
            other => Err(GremlinError::Profile(ErrorText::unlogged(format!(
                "A {} input has no virtual button",
                other.name()
            )))),
        }
    }

    fn update(&mut self, event: &Event) -> Vec<bool> {
        match self {
            Self::Axis(button) => button.update(match event.value {
                InputValue::Axis(v) => v,
                _ => 0.0,
            }),
            Self::Hat(button) => button.update(match event.value {
                InputValue::Hat(d) => Some(d),
                _ => None,
            }),
        }
    }

    fn is_down(&self) -> bool {
        match self {
            Self::Axis(b) => b.state.down,
            Self::Hat(b) => b.state.down,
        }
    }
}

// ---- The wiring ------------------------------------------------------------------------

enum CallbackKind {
    /// A binding's root action (`CallbackObject._physical_event_setup`).
    Actions(Box<dyn Action>),
    /// An axis or hat used as a button: sends button events to the virtual input that
    /// carries the actions (`VirtualButtonFunctor`).
    Virtual {
        button: VirtualButton,
        template: Event,
    },
}

/// One binding at run time (`CallbackObject`).
struct Callback {
    /// Taken out while the binding runs, so a Logical Device send can dispatch meanwhile.
    kind: Option<CallbackKind>,
    always_execute: bool,
    /// What the Input Monitor shows for it.
    monitor: MonitorBinding,
}

/// One action of a binding as the Input Monitor names it (`input_monitor.callback_text`:
/// the action's tag, and for Map to vJoy / Map to Xbox where it sends, read when recorded).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorAction {
    pub tag: String,
    /// Map to vJoy: (device, `InputType` value, input id).
    pub vjoy: Option<(i64, i64, i64)>,
    /// Map to Xbox: (pad, target as the data holds it).
    pub xbox: Option<(i64, String)>,
}

/// What the Input Monitor shows for a binding: a profile binding's own actions (its root's
/// children, `root_action.get_actions()[0]`), or nothing of its own (an axis or hat used as a
/// button, Python's `VirtualButtonFunctor`, has no `_binding`: it reads as a script).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonitorBinding {
    Script,
    Actions(Vec<MonitorAction>),
}

/// The Input Monitor's tap in the event handler (Python `EventHandler.process_event`: the
/// matching callbacks, then `input_monitor.record(event, callbacks, paused)` while it is on).
pub trait MonitorTap: Send + Sync {
    /// `input_monitor.enabled()`: one check per event while off.
    fn enabled(&self) -> bool;
    /// One processed event, the bindings that matched it, whether the Run is paused.
    fn record(&self, event: &Event, callbacks: &[MonitorBinding], paused: bool);
    /// `input_monitor.callback_text` of each binding, for the Trace tab's WIRING line (01
    /// S147); "" for a script. The default has no output module to say where Map to vJoy /
    /// Xbox send, so the program's tap overrides it.
    fn callback_texts(&self, callbacks: &[MonitorBinding]) -> Vec<String> {
        plain_texts(callbacks)
    }
}

/// [`MonitorTap::callback_texts`] without where the actions send.
fn plain_texts(callbacks: &[MonitorBinding]) -> Vec<String> {
    callbacks
        .iter()
        .map(|cb| {
            callback_text(&match cb {
                MonitorBinding::Script => MonitorCallback::Script,
                MonitorBinding::Actions(actions) => MonitorCallback::Binding(
                    actions
                        .iter()
                        .map(|a| ActionLabel {
                            name: crate::health::action_name(&a.tag),
                            dest: String::new(),
                        })
                        .collect(),
                ),
            })
        })
        .collect()
}

/// Python's `InputType` value (1 Keyboard ... 7 Invalid).
fn input_type_value(t: InputType) -> i64 {
    match t {
        InputType::Keyboard => 1,
        InputType::JoystickAxis => 2,
        InputType::JoystickButton => 3,
        InputType::JoystickHat => 4,
        InputType::Mouse => 5,
        InputType::VirtualButton => 6,
        InputType::Invalid => 7,
    }
}

/// A library action's `<property>` value (`<name>`, `<value>`).
fn action_property(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .map(|p| p.child("value").and_then(Element::text).unwrap_or_default())
}

/// The binding's root's actions as the Input Monitor names them.
fn monitor_binding(profile: &Profile, root_id: &str) -> MonitorBinding {
    let ids = profile
        .action(root_id)
        .and_then(|root| root.child("actions"))
        .map(action_ids)
        .unwrap_or_default();
    let int = |e: &Element, name: &str| -> Option<i64> {
        action_property(e, name).and_then(|t| t.trim().parse().ok())
    };
    let actions = ids
        .iter()
        .filter_map(|id| profile.action(id))
        .map(|element| {
            let tag = element.attribute("type").unwrap_or_default().to_owned();
            let vjoy = (tag == "map-to-vjoy").then(|| {
                let input_type = action_property(element, "vjoy-input-type")
                    .and_then(|t| InputType::from_name(&t).ok())
                    .unwrap_or(InputType::JoystickButton);
                (
                    int(element, "vjoy-device-id").unwrap_or(0),
                    input_type_value(input_type),
                    int(element, "vjoy-input-id").unwrap_or(1),
                )
            });
            let xbox = (tag == "map-to-xbox").then(|| {
                let target = action_property(element, "xbox-target")
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase()
                    .replace('-', "_");
                (
                    int(element, "xbox-device-id").unwrap_or(1).clamp(1, 4),
                    target,
                )
            });
            MonitorAction { tag, vjoy, xbox }
        })
        .collect();
    MonitorBinding::Actions(actions)
}

impl Callback {
    fn waits_for_end(&self) -> bool {
        match &self.kind {
            Some(CallbackKind::Actions(root)) => root.waits_for_end(),
            Some(CallbackKind::Virtual { button, .. }) => button.is_down(),
            None => false,
        }
    }
}

/// A binding reached by a Logical Device send while it is still running (a loop back to
/// itself). Python runs it again inside itself; here it runs right after it returns.
struct Reentry {
    cb: usize,
    event: Event,
    mode_type: ModeType,
    mode: String,
    path: LdPath,
}

/// Shows a notice: title, text.
pub type NoticeFn = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// The Logical Device controls a send has come through, in order (Python `logical_loop.Chain`).
type LdPath = Vec<(InputType, u32)>;

type Table = HashMap<String, HashMap<InputKey, usize>>;

/// A profile's bindings at run time and the dispatch of input events to them.
pub struct Wiring {
    dispatch: Dispatch,
    outputs: Outputs,
}

/// Everything but the outputs, so an action's context can hold both at once.
struct Dispatch {
    callbacks: Vec<Callback>,
    /// Callback lists; a mode that inherits an input shares its parent's list.
    lists: Vec<Vec<usize>>,
    /// Mode -> input -> list, after inheritance (`EventHandler.callbacks`).
    lookup: Table,
    modes: ModeStack,
    active: bool,
    /// Per input, the bindings waiting for the ending event, with their mode (06 S38).
    pending: HashMap<InputKey, Vec<(String, usize)>>,
    requests: Requests,
    /// The mode changes not yet drained, in order (04 S101).
    mode_changes: Vec<mode_notice::ModeChange>,
    /// The cause the next mode request carries ([`Request::Cause`]).
    pending_cause: Option<ModeCause>,
    run_scope: RunScope,
    /// Logical Device sends under way, one inside another (the loop guard's hops).
    ld_path: LdPath,
    /// The controls whose loop has been reported this Run (`log_once`'s keys).
    ld_loop_told: HashSet<(InputType, u32)>,
    /// The loop notice was shown this Run (`logical_loop._told`; reset at Run start and Stop).
    ld_notified: bool,
    /// Where the app wants the "Logical Device Loop" notice (title, text).
    notice: Option<NoticeFn>,
    /// Where the app wants an error box (title, details).
    error: Option<NoticeFn>,
    reentered: Vec<Reentry>,
    inputs: Inputs,
    logical: LogicalDevice,
    /// `ModeChangeActions`: called at each mode change, in the order they were made.
    mode_watchers: Vec<(ModeWatchKey, ModeWatcher)>,
    /// Load Profile requests the app has not taken yet.
    profile_loads: Vec<String>,
    /// The Input Monitor's tap (the app sets it).
    monitor: Option<Arc<dyn MonitorTap>>,
    /// The tracer the Timing probes use (none: the program's own).
    tracer: Option<Tracer>,
    /// The tracer and control names for the WIRING line and the current input (the app sets
    /// the module layer's; none: the program's own tracer).
    trace_tap: TraceTap,
}

impl Wiring {
    #[cfg(any(test, feature = "test-rules"))]
    /// TEST-RULES: what is still held (keys, mouse buttons) and the temporary modes still on
    /// the mode stack.
    pub fn rules_state(&self) -> (Vec<String>, Vec<String>, Vec<String>) {
        let (keys, buttons) = self.outputs.rules_held();
        let temporary = self
            .dispatch
            .modes
            .stack()
            .iter()
            .filter(|m| m.is_temporary)
            .map(|m| m.name.clone())
            .collect();
        (keys, buttons, temporary)
    }

    /// Builds every binding of `profile` (`CodeRunner._setup_profile`) and the lookup with
    /// mode inheritance (`EventHandler.build_event_lookup`).
    pub fn build(profile: &Profile, factory: &ActionFactory) -> Result<Self> {
        Self::build_with_logical_device(profile, factory, LogicalDevice::default())
    }

    /// [`Wiring::build`] with the Logical Device's controls (the app's module file).
    pub fn build_with_logical_device(
        profile: &Profile,
        factory: &ActionFactory,
        logical: LogicalDevice,
    ) -> Result<Self> {
        let requests = Requests::default();
        let mut callbacks = Vec::new();
        let mut lists: Vec<Vec<usize>> = Vec::new();
        let mut own: Table = HashMap::new();
        let next_virtual = Cell::new(1u32);
        let bound = RefCell::new(HashMap::new());
        let clash_logged = RefCell::new(HashSet::new());
        let slots = RefCell::new(HashMap::new());
        if !factory.build_hooks.is_empty() {
            let ctx = BuildContext {
                profile,
                factory,
                requests: requests.clone(),
                logical: &logical,
                next_virtual: &next_virtual,
                place: String::new(),
                source: None,
                depth: Cell::new(0),
                behavior: Cell::new(InputType::Keyboard),
                bound: &bound,
                clash_logged: &clash_logged,
                slots: &slots,
            };
            for hook in &factory.build_hooks {
                hook(&ctx);
            }
        }
        let mut add = |callbacks: &mut Vec<Callback>, mode: &str, key: InputKey, cb: Callback| {
            callbacks.push(cb);
            let index = callbacks.len() - 1;
            let modes = own.entry(mode.to_owned()).or_default();
            match modes.get(&key) {
                Some(&list) => lists[list].push(index),
                None => {
                    lists.push(vec![index]);
                    modes.insert(key, lists.len() - 1);
                }
            }
        };
        for input in &profile.inputs {
            let input_type = InputType::from_name(&input.input_type).map_err(|_| {
                // UNLOGGED: `from_name` already made (and logged) Python's "Invalid type in lookup".
                GremlinError::Profile(ErrorText::unlogged(format!(
                    "Bad input type {}",
                    input.input_type
                )))
            })?;
            let identifier = InputId::parse(input_type, &input.input_id)?;
            let device_guid = normalize_guid(&input.device_id);
            let place = describe_input(profile, &device_guid, input_type, identifier, &input.mode);
            let source = (
                device_guid.clone(),
                device_name(profile, &device_guid).to_owned(),
                mode_notice::input_word(input_type, identifier),
            );
            let key = InputKey {
                device_guid: device_guid.clone(),
                input_type,
                identifier,
            };
            for binding in &input.bindings {
                let ctx = BuildContext {
                    profile,
                    factory,
                    requests: requests.clone(),
                    logical: &logical,
                    next_virtual: &next_virtual,
                    place: place.clone(),
                    source: Some(source.clone()),
                    depth: Cell::new(0),
                    behavior: Cell::new(
                        InputType::from_name(&binding.behavior).unwrap_or(input_type),
                    ),
                    bound: &bound,
                    clash_logged: &clash_logged,
                    slots: &slots,
                };
                let root = ctx
                    .build_binding_root(&binding.root_action)?
                    .unwrap_or_else(|| Box::new(ActionSequence::default()));
                let always_execute = root.always_execute();
                let monitor = monitor_binding(profile, &binding.root_action);
                match &binding.virtual_button {
                    Some(element) => {
                        let button = VirtualButton::from_element(input_type, element)?;
                        let identifier = InputId::Index(ctx.next_virtual_id());
                        let mut template = Event::new(
                            InputType::VirtualButton,
                            identifier,
                            UUID_VIRTUAL,
                            InputValue::Button(false),
                        );
                        template.mode = input.mode.clone();
                        let virtual_key = template.key();
                        add(
                            &mut callbacks,
                            &input.mode,
                            virtual_key,
                            Callback {
                                kind: Some(CallbackKind::Actions(root)),
                                always_execute,
                                monitor,
                            },
                        );
                        add(
                            &mut callbacks,
                            &input.mode,
                            key.clone(),
                            Callback {
                                kind: Some(CallbackKind::Virtual { button, template }),
                                always_execute,
                                monitor: MonitorBinding::Script,
                            },
                        );
                    }
                    None => add(
                        &mut callbacks,
                        &input.mode,
                        key.clone(),
                        Callback {
                            kind: Some(CallbackKind::Actions(root)),
                            always_execute,
                            monitor,
                        },
                    ),
                }
            }
        }

        let mut lookup = own.clone();
        for mode in &profile.modes {
            let chain = profile.mode_chain(&mode.name);
            let entry = lookup.entry(mode.name.clone()).or_default();
            for ancestor in chain.iter().skip(1) {
                if let Some(inherited) = own.get(*ancestor) {
                    for (key, list) in inherited {
                        entry.entry(key.clone()).or_insert(*list);
                    }
                }
            }
        }
        let known = profile.modes.iter().map(|m| m.name.clone()).collect();
        Ok(Self {
            dispatch: Dispatch {
                callbacks,
                lists,
                lookup,
                modes: ModeStack::new(known),
                active: true,
                pending: HashMap::new(),
                requests,
                mode_changes: Vec::new(),
                pending_cause: None,
                run_scope: RunScope::new(),
                ld_path: Vec::new(),
                ld_loop_told: HashSet::new(),
                ld_notified: false,
                notice: None,
                error: None,
                reentered: Vec::new(),
                inputs: Inputs {
                    app: Box::new(NoInputState),
                    logical: logical.clone(),
                },
                logical,
                mode_watchers: Vec::new(),
                profile_loads: Vec::new(),
                monitor: None,
                tracer: None,
                trace_tap: TraceTap::default(),
            },
            outputs: Outputs::default(),
        })
    }

    /// Run start in `mode`: a fresh mode stack, nothing pending.
    pub fn start(&mut self, mode: &str) {
        let d = &mut self.dispatch;
        d.pending.clear();
        d.reentered.clear();
        d.requests.take();
        d.pending_cause = None;
        d.profile_loads.clear();
        d.ld_loop_told.clear();
        d.ld_notified = false;
        d.mode_watchers.clear();
        d.run_scope.begin();
        self.outputs.set_running(true);
        if d.modes.start_run(mode) {
            // Run start: no previous mode and no cause, so no pill (04 S102).
            d.note_mode_change(String::new(), None);
        }
    }

    /// Stop (`run_scope.stop` stages): nothing pending, Run timers cancelled and the
    /// fire-at-Stop ones run, every action reset, held keys and buttons released, temporary
    /// modes end. What the fired timers request or send to the Logical Device is dropped
    /// (input is already cut).
    pub fn stop(&mut self) {
        let d = &mut self.dispatch;
        d.pending.clear();
        d.ld_notified = false;
        // The listener goes before Stop's own mode change (`ModeChangeActions().reset()`).
        d.mode_watchers.clear();
        for f in d.run_scope.stop() {
            d.run_timer(&mut self.outputs, f, false);
        }
        d.requests.take();
        d.pending_cause = None;
        d.reentered.clear();
        for cb in &mut d.callbacks {
            if let Some(CallbackKind::Actions(root)) = &mut cb.kind {
                root.reset();
            }
        }
        self.outputs.release_held();
        self.outputs.set_running(false);
        d.profile_loads.clear();
        d.logical.reset_values();
        let before = d.modes.current().to_owned();
        if d.modes.end_run() {
            d.note_mode_change(before, None);
        }
    }

    /// The outputs actions write to (the app sets the real ones before the Run).
    pub fn set_outputs(&mut self, outputs: Outputs) {
        self.outputs = outputs;
    }

    pub fn outputs(&self) -> &Outputs {
        &self.outputs
    }

    /// Lets go of every key and mouse button the Run still holds down, last pressed first
    /// (`Outputs::release_held`, what Stop does); returns how many keys and buttons there were.
    /// vJoy buttons and axes are not held state: Stop puts them at rest.
    pub fn release_held(&mut self) -> (usize, usize) {
        let held = (
            self.outputs.held_keys().len(),
            self.outputs.held_mouse().len(),
        );
        self.outputs.release_held();
        held
    }

    /// Where the "Logical Device Loop" notice goes (Python `signal.showNotification`: a title
    /// and a text), once per Run. Without one it is only logged.
    pub fn set_notice_sink(&mut self, sink: NoticeFn) {
        self.dispatch.notice = Some(sink);
    }

    /// Where an error box's title and details go (a failing vJoy driver).
    pub fn set_error_sink(&mut self, sink: NoticeFn) {
        self.dispatch.error = Some(sink);
    }

    /// Where each processed event and its matching bindings go while the Input Monitor is on.
    pub fn set_monitor(&mut self, tap: Arc<dyn MonitorTap>) {
        self.dispatch.monitor = Some(tap);
    }

    /// The tracer whose Timing probes this wiring feeds (tests; the program's own by default).
    pub fn set_tracer(&mut self, tracer: Tracer) {
        self.dispatch.tracer = Some(tracer);
    }

    /// Where the Trace tab's WIRING line and current input come from (the module layer's
    /// tracer and control names; 02 S95).
    pub fn set_trace_tap(&mut self, tap: TraceTap) {
        self.dispatch.trace_tap = tap;
    }

    /// What actions read of other inputs and outputs (the app sets the real one).
    pub fn set_input_state(&mut self, inputs: Box<dyn InputState>) {
        self.dispatch.inputs.app = inputs;
    }

    pub fn logical_device(&self) -> &LogicalDevice {
        &self.dispatch.logical
    }

    /// The profile files Load Profile asked for since the last call, in order. The app
    /// hands the first to the main thread (Stop, open, Run: `profile_switch.run_profile`);
    /// that Stop ends this Run, so Python drops the rest (`run_scope.alive`).
    pub fn take_profile_loads(&mut self) -> Vec<String> {
        std::mem::take(&mut self.dispatch.profile_loads)
    }

    /// The Run's timers; the app sets its host and runner.
    pub fn run_scope(&self) -> &RunScope {
        &self.dispatch.run_scope
    }

    /// Runs the Run timers that are due, in the order they fell due; each one's requests
    /// follow it, as a binding's do, and its Logical Device sends run inside it. Call on the
    /// input thread.
    pub fn run_due_timers(&mut self) {
        let d = &mut self.dispatch;
        for f in d.run_scope.take_due() {
            d.run_timer(&mut self.outputs, f, true);
            d.apply_requests(&mut self.outputs);
        }
    }

    pub fn modes(&self) -> &ModeStack {
        &self.dispatch.modes
    }

    pub fn modes_mut(&mut self) -> &mut ModeStack {
        &mut self.dispatch.modes
    }

    pub fn current_mode(&self) -> &str {
        self.dispatch.modes.current()
    }

    /// The handle actions push requests into.
    pub fn requests(&self) -> Requests {
        self.dispatch.requests.clone()
    }

    /// The modes changed to since the last call, in order (Python `mode_changed`).
    /// How many mode changes wait for `drain_mode_changes`.
    pub fn pending_mode_changes(&self) -> usize {
        self.dispatch.mode_changes.len()
    }

    pub fn drain_mode_changes(&mut self) -> Vec<mode_notice::ModeChange> {
        std::mem::take(&mut self.dispatch.mode_changes)
    }

    pub fn is_active(&self) -> bool {
        self.dispatch.active
    }

    /// Pause (false) or resume (true): while paused only always-execute bindings run.
    pub fn set_active(&mut self, active: bool) {
        self.dispatch.set_active(&mut self.outputs, active);
    }

    /// Whether both modes route `key` to the same binding (06 S88, `is_same_binding`).
    pub fn is_same_binding(&self, key: &InputKey, old_mode: &str, new_mode: &str) -> bool {
        same_binding(&self.dispatch.lookup, key, old_mode, new_mode)
    }

    /// Applies one request now (as an action's request is after its binding runs). A mode
    /// change it makes has no cause unless a [`Request::Cause`] came first.
    pub fn apply(&mut self, request: Request) {
        self.dispatch.apply(&mut self.outputs, request);
    }

    /// Applies one mode request with its cause (the Mode box during a Run gives
    /// [`ModeCause::ModeList`], 04 S102).
    pub fn apply_with_cause(&mut self, request: Request, cause: ModeCause) {
        self.dispatch
            .apply(&mut self.outputs, Request::Cause(cause));
        self.dispatch.apply(&mut self.outputs, request);
    }

    /// A stick was unplugged (05 S105): every binding of the current mode with a Merge Axis or
    /// Dual Axis Deadzone that reads it works its output out again, as the event of the
    /// binding's own axis (the input state already reads the stick's axes centred); only the
    /// readers inside a binding run, nothing else in it. An axis used as a button that is
    /// pressed on this stick has its vJoy button holds forgotten (02 S28).
    pub fn centre_readers(&mut self, device_guid: &str) {
        self.dispatch.centre_readers(&mut self.outputs, device_guid);
    }

    /// Dispatches one event (`EventHandler.process_event`): the pending bindings of an
    /// earlier mode get it first as Foreign, then the current mode's bindings as Native.
    pub fn process_event(&mut self, event: Event) {
        // Timing probes (01 S179): dispatch start (t2), wiring start (t3), actions done (t4);
        // one atomic load when off.
        let timing = {
            let tracer = self
                .dispatch
                .tracer
                .as_ref()
                .unwrap_or_else(|| trace::global());
            tracer.timing_fast().then(|| tracer.clone())
        };
        if let Some(tracer) = &timing {
            tracer.timing_dispatch(&event);
            tracer.timing_begin(&event);
        }
        self.dispatch.process_event(&mut self.outputs, event);
        if let Some(tracer) = &timing {
            tracer.timing_end();
        }
    }
}

/// `logical_logical._loop_text` in `logical_loop.py`: the loop's controls, from the dropped
/// control's earlier hop on, named by `label`.
fn loop_text(
    path: &[(InputType, u32)],
    key: (InputType, u32),
    label: impl Fn((InputType, u32)) -> String,
) -> String {
    let start = path.iter().rposition(|hop| *hop == key).unwrap_or(0);
    let mut names: Vec<String> = path[start..].iter().map(|hop| label(*hop)).collect();
    names.push(label(key));
    names.join(" → ")
}

impl Dispatch {
    /// Runs one timer function; a panic is logged.
    fn run_timer(&mut self, outputs: &mut Outputs, f: ActionTimerFn, live: bool) {
        let path = self.ld_path.clone();
        let outcome = {
            let mut ctx = ActionContext::new(outputs, self, live);
            panic::catch_unwind(AssertUnwindSafe(|| f(&mut ctx)))
        };
        self.ld_path = path;
        if let Err(payload) = outcome {
            let text = panic_text(&*payload);
            log::error!(target: "system", "A timer failed: {text}");
        }
    }

    /// One Logical Device send, dispatched at once; once the chain holds [`MAX_HOPS`] sends the
    /// next is dropped, the loop told once per control and Run (`logical_loop.guarded`, 06
    /// S94).
    fn send_logical(&mut self, outputs: &mut Outputs, event: Event) -> bool {
        let key = match event.identifier {
            InputId::Index(id) => (event.event_type, id),
            InputId::Key { .. } => (event.event_type, 0),
        };
        if self.ld_path.len() >= MAX_HOPS {
            let text = format!(
                "Logical Device: a loop between controls was stopped ({})",
                loop_text(&self.ld_path, key, |(t, id)| self
                    .logical
                    .choice_label(t, id))
            );
            if self.ld_loop_told.insert(key) {
                log::warn!(target: "user", "{text} (shown once; it may keep happening)");
            }
            if !self.ld_notified {
                self.ld_notified = true;
                if let Some(notice) = &self.notice {
                    notice("Logical Device Loop", &text);
                }
            }
            return false;
        }
        // Python's Change Mode and Pause act at once, so they hold for the sent event.
        self.apply_requests(outputs);
        self.ld_path.push(key);
        self.process_event(outputs, event);
        self.ld_path.pop();
        true
    }

    /// Pause (false) or resume (true). A release while paused reaches no binding, so a vJoy
    /// or Logical Device button hold from before would stay behind: they are forgotten, and
    /// the next release lets the button go.
    fn set_active(&mut self, outputs: &mut Outputs, active: bool) {
        // A timer may press during a Pause (Tempo's long action), so a Resume forgets too.
        if self.active != active {
            outputs.forget_vjoy_holds();
            self.logical.forget_holds();
        }
        self.active = active;
    }

    fn apply(&mut self, outputs: &mut Outputs, request: Request) {
        let cause = if request.is_mode() {
            self.pending_cause.take()
        } else {
            None
        };
        let current = self.modes.current().to_owned();
        let held_before = self.modes_held();
        let changed = match request {
            Request::Cause(cause) => {
                self.pending_cause = Some(cause);
                false
            }
            Request::SwitchMode(name) => self.modes.switch_to(Mode::new(&name, Some(&current))),
            Request::TemporaryMode(name) => self.modes.temporary(Mode::new(&name, Some(&current))),
            Request::PreviousMode => self.modes.previous(),
            Request::UnwindMode => self.modes.unwind(),
            Request::ReleaseTemporary(name) => self.modes.release_temporary(&name),
            Request::CycleModes(modes) => self.modes.cycle(&modes),
            Request::Cycle(sequence) => self.modes.cycle_sequence(&mut lock(&sequence.0)),
            Request::Pause => {
                self.set_active(outputs, false);
                false
            }
            Request::Resume => {
                self.set_active(outputs, true);
                false
            }
            Request::ToggleActive => {
                self.set_active(outputs, !self.active);
                false
            }
            Request::VJoyFailed(reason) => {
                if self.active {
                    self.set_active(outputs, false);
                    log::error!(target: "system", "Profile paused, vJoy failed: {reason}");
                    if let Some(error) = &self.error {
                        error("Error encountered with vJoy.", &reason);
                    }
                }
                false
            }
            Request::LoadProfile(path) => {
                self.profile_loads.push(path);
                false
            }
        };
        if changed {
            let new = self.modes.current().to_owned();
            self.fire_mode_watchers(&current, &new);
            // A request that leaves the mode and its held mark as they were makes no
            // record, so no pill (04 S101, user 2026-12-20: answer a).
            if new != current || self.modes_held() != held_before {
                self.note_mode_change(current, cause);
            }
        }
    }

    /// The mode the program is in is a temporary one (the top of the mode stack).
    fn modes_held(&self) -> bool {
        self.modes.stack().last().is_some_and(|m| m.is_temporary)
    }

    /// The record of the change just made to the current mode (04 S101). Held while the mode
    /// the program is in is a temporary one (the top of the mode stack, 04 S102: the
    /// runtime's stack decides): a Switch made while a Temporary button is down is not held.
    fn note_mode_change(&mut self, previous: String, cause: Option<ModeCause>) {
        self.mode_changes.push(mode_notice::ModeChange {
            mode: self.modes.current().to_owned(),
            previous,
            held: self.modes_held(),
            cause,
            at_ms: mode_notice::now_ms(),
        });
    }

    /// `ModeChangeActions.fire`: each watch in turn; one that returns true (or panics,
    /// logged) is done and goes.
    fn fire_mode_watchers(&mut self, old_mode: &str, new_mode: &str) {
        if self.mode_watchers.is_empty() {
            return;
        }
        let change = ModeChange {
            old_mode,
            new_mode,
            lookup: &self.lookup,
        };
        self.mode_watchers.retain_mut(|(key, watcher)| {
            match panic::catch_unwind(AssertUnwindSafe(|| watcher(&change))) {
                Ok(done) => !done,
                Err(payload) => {
                    let text = panic_text(&*payload);
                    log::error!(
                        target: "system",
                        "Mode change callback for {} {} failed: {text}",
                        key.0,
                        key.1.identifier
                    );
                    false
                }
            }
        });
    }

    /// The requests a binding made, after it ran. Each mode request carries the
    /// [`Request::Cause`] its asker put before it (Change Mode, a script); none, no cause.
    fn apply_requests(&mut self, outputs: &mut Outputs) {
        for request in self.requests.take() {
            self.apply(outputs, request);
        }
    }

    fn centre_readers(&mut self, outputs: &mut Outputs, device_guid: &str) {
        let guid = normalize_guid(device_guid);
        let mode = self.modes.current().to_owned();
        let mut axes: Vec<(String, u32)> = self
            .lookup
            .get(&mode)
            .into_iter()
            .flat_map(|table| table.keys())
            .filter(|key| key.input_type == InputType::JoystickAxis)
            .filter_map(|key| match key.identifier {
                InputId::Index(index) => Some((key.device_guid.clone(), index)),
                InputId::Key { .. } => None,
            })
            .collect();
        axes.sort();
        for (device, index) in axes {
            let value = self.inputs.axis_value(&device, &ControlId::Index(index));
            let mut event = Event::new(
                InputType::JoystickAxis,
                InputId::Index(index),
                &device,
                InputValue::Axis(value),
            );
            event.mode = mode.clone();
            for cb in self.matching(&event) {
                let reads = matches!(
                    &self.callbacks[cb].kind,
                    Some(CallbackKind::Actions(root)) if root.reads_axes_of(&guid)
                );
                if !reads {
                    continue;
                }
                if let Err(text) = self.call_centred(outputs, cb, &event, &guid) {
                    log::error!(target: "system", "An action for {event} failed: {text}");
                }
            }
        }
        self.forget_holds_of_axis_buttons(outputs, &guid);
    }

    /// An axis used as a button whose stick is unplugged while inside its range sends no
    /// release (02 S28) and goes on holding its vJoy button, so no other input's release
    /// frees it: when one is down, every vJoy button hold is forgotten (the buttons stay as
    /// they are; the next release lets go). A latched Smart Toggle stays on.
    fn forget_holds_of_axis_buttons(&mut self, outputs: &mut Outputs, guid: &str) {
        let down = self
            .lookup
            .values()
            .flat_map(|table| table.iter())
            .filter(|(key, _)| key.input_type == InputType::JoystickAxis && key.device_guid == guid)
            .flat_map(|(_, &list)| self.lists[list].iter())
            .any(|&cb| {
                matches!(
                    &self.callbacks[cb].kind,
                    Some(CallbackKind::Virtual { button, .. }) if button.is_down()
                )
            });
        if down {
            outputs.forget_vjoy_holds();
            self.logical.forget_holds();
        }
    }

    /// [`call`](Self::call) for the unplug: the binding's root works out again only what
    /// reads the stick ([`Action::work_out_centred`]); nothing else in it runs.
    fn call_centred(
        &mut self,
        outputs: &mut Outputs,
        cb: usize,
        event: &Event,
        guid: &str,
    ) -> std::result::Result<(), String> {
        let Some(mut kind) = self.callbacks[cb].kind.take() else {
            return Ok(());
        };
        let path = self.ld_path.clone();
        let outcome = {
            let mut ctx = ActionContext::new(outputs, self, true);
            panic::catch_unwind(AssertUnwindSafe(|| {
                if let CallbackKind::Actions(root) = &mut kind {
                    let mut value = Value::new(event.value, ModeType::Native);
                    root.work_out_centred(guid, event, &mut value, &mut ctx);
                }
            }))
        };
        self.ld_path = path;
        self.callbacks[cb].kind = Some(kind);
        match outcome {
            Ok(()) => {
                self.apply_requests(outputs);
                self.run_reentries(outputs, cb);
                Ok(())
            }
            Err(payload) => Err(panic_text(&*payload)),
        }
    }

    fn process_event(&mut self, outputs: &mut Outputs, mut event: Event) {
        let current = self.modes.current();
        // A virtual button of the press mode reaches the current mode (06 S38d).
        if event.mode.is_empty()
            || (event.event_type == InputType::VirtualButton && event.mode != current)
        {
            event.mode = current.to_owned();
        }
        let natives = self.matching(&event);
        // Input Monitor (Live Log Reader): read-only, one check when off.
        if let Some(tap) = self.monitor.as_ref().filter(|tap| tap.enabled()) {
            let matched: Vec<MonitorBinding> = natives
                .iter()
                .map(|&cb| self.callbacks[cb].monitor.clone())
                .collect();
            tap.record(&event, &matched, !self.active);
        }
        // Trace tab (D-01-TRACE): outputs written from here on belong to this input.
        let traced = self.trace_ticked(&event);
        if let Some((device, kind, index)) = traced {
            self.trace_wiring(&event, device, kind, index, &natives);
        }
        self.run_callbacks(outputs, &event, &natives);
        if traced.is_some() {
            trace::end_input();
        }
    }

    /// `trace_ticked`: the stick input's (device, kind, index) when tracing is on and it is
    /// ticked, or an OSC input while the OSC Inputs area is ticked.
    fn trace_ticked(&self, event: &Event) -> Option<(trace::DeviceKey, trace::Kind, u32)> {
        let tracer = self.trace_tap.tracer();
        if !tracer.enabled() {
            return None;
        }
        let kind = match event.event_type {
            InputType::JoystickAxis => trace::Kind::Axis,
            InputType::JoystickButton => trace::Kind::Button,
            InputType::JoystickHat => trace::Kind::Hat,
            _ => return None,
        };
        let InputId::Index(index) = event.identifier else {
            return None;
        };
        let device = trace::parse_uuid(&event.device_guid)?;
        (tracer.ticked(device, kind, index) || tracer.osc_input_on(device))
            .then_some((device, kind, index))
    }

    /// `EventHandler._trace_wiring`: marks the input and writes "claimed · mode M · ran ...".
    fn trace_wiring(
        &self,
        event: &Event,
        device: trace::DeviceKey,
        kind: trace::Kind,
        index: u32,
        natives: &[usize],
    ) {
        trace::begin_input(device, kind, index);
        let bindings: Vec<MonitorBinding> = natives
            .iter()
            .map(|&cb| self.callbacks[cb].monitor.clone())
            .collect();
        let texts = match &self.monitor {
            Some(tap) => tap.callback_texts(&bindings),
            None => plain_texts(&bindings),
        };
        let ran: Vec<String> = texts.into_iter().filter(|t| !t.is_empty()).collect();
        let done = if !ran.is_empty() {
            format!("ran {}", ran.join("; "))
        } else if !natives.is_empty() {
            "ran script".to_owned()
        } else if !self.active {
            "paused".to_owned()
        } else {
            "no actions".to_owned()
        };
        self.trace_tap.tracer().wiring(
            device,
            kind,
            index,
            &format!("claimed · mode {} · {done}", event.mode),
            || self.trace_tap.label(device, kind, index),
        );
    }

    fn matching(&self, event: &Event) -> Vec<usize> {
        let Some(&list) = self
            .lookup
            .get(&event.mode)
            .and_then(|table| table.get(&event.key()))
        else {
            return Vec::new();
        };
        self.lists[list]
            .iter()
            .copied()
            .filter(|&cb| self.active || self.callbacks[cb].always_execute)
            .collect()
    }

    fn run_callbacks(&mut self, outputs: &mut Outputs, event: &Event, natives: &[usize]) {
        let key = event.key();
        let mut still = Vec::new();
        for (mode, cb) in self.pending.remove(&key).unwrap_or_default() {
            if natives.contains(&cb) {
                continue;
            }
            if !self.active && !self.callbacks[cb].always_execute {
                still.push((mode, cb));
                continue;
            }
            match self.call(outputs, cb, event, ModeType::Foreign, &mode) {
                Ok(true) => {
                    if self.callbacks[cb].waits_for_end() {
                        still.push((mode, cb));
                    }
                }
                // Re-entered: noted as waiting when it runs.
                Ok(false) => {}
                Err(text) => {
                    log::error!(target: "system", "A release action for {event} failed: {text}");
                }
            }
        }
        for &cb in natives {
            match self.call(outputs, cb, event, ModeType::Native, &event.mode) {
                Ok(true) => {
                    if self.callbacks[cb].waits_for_end() {
                        still.push((event.mode.clone(), cb));
                    }
                }
                Ok(false) => {}
                Err(text) => {
                    // One failing binding doesn't stop the others.
                    log::error!(target: "system", "An action for {event} failed: {text}");
                }
            }
        }
        if !still.is_empty() {
            self.pending.insert(key, still);
        }
    }

    /// Runs one binding (`CallbackObject.__call__`); a panic is caught and returned. False
    /// when the binding is running already: it gets the event right after it returns.
    fn call(
        &mut self,
        outputs: &mut Outputs,
        cb: usize,
        event: &Event,
        mode_type: ModeType,
        mode: &str,
    ) -> std::result::Result<bool, String> {
        let Some(mut kind) = self.callbacks[cb].kind.take() else {
            self.reentered.push(Reentry {
                cb,
                event: event.clone(),
                mode_type,
                mode: mode.to_owned(),
                path: self.ld_path.clone(),
            });
            return Ok(false);
        };
        let mut event = event.clone();
        if mode_type == ModeType::Foreign && event.event_type == InputType::JoystickHat {
            // The press mode's binding is centred (06 S38c).
            event.value = InputValue::Hat(HatDirection::Center);
        }
        let path = self.ld_path.clone();
        let outcome = {
            let mut ctx = ActionContext::new(outputs, self, true);
            panic::catch_unwind(AssertUnwindSafe(|| match &mut kind {
                CallbackKind::Actions(root) => {
                    let mut value = Value::new(generate_value(&event)?, mode_type);
                    // Logical Device sends run inside, before the next action.
                    root.process(&event, &mut value, &mut ctx);
                    Ok(Vec::new())
                }
                CallbackKind::Virtual { button, template } => {
                    let mut states = button.update(&event);
                    if mode_type == ModeType::Foreign {
                        // From the press mode only the release goes on (06 S38a, S38d).
                        states.retain(|pressed| !pressed);
                    }
                    Ok(states
                        .into_iter()
                        .map(|pressed| {
                            let mut e = template.clone();
                            e.value = InputValue::Button(pressed);
                            e
                        })
                        .collect())
                }
            }))
        };
        self.ld_path = path;
        self.callbacks[cb].kind = Some(kind);
        let result = match outcome {
            Ok(Ok(emitted)) => {
                self.apply_requests(outputs);
                for virtual_event in emitted {
                    self.process_event(outputs, virtual_event);
                }
                Ok(true)
            }
            Ok(Err(text)) => Err(text),
            Err(payload) => Err(panic_text(&*payload)),
        };
        self.run_reentries(outputs, cb);
        result
    }

    /// Runs what reached `cb` while it ran, in order, each at the hop depth it was sent at.
    fn run_reentries(&mut self, outputs: &mut Outputs, cb: usize) {
        while let Some(pos) = self.reentered.iter().position(|r| r.cb == cb) {
            let r = self.reentered.remove(pos);
            let path = std::mem::replace(&mut self.ld_path, r.path);
            match self.call(outputs, cb, &r.event, r.mode_type, &r.mode) {
                Ok(_) => {
                    if self.callbacks[cb].waits_for_end() {
                        let waiting = self.pending.entry(r.event.key()).or_default();
                        if !waiting.iter().any(|(m, c)| *c == cb && *m == r.mode) {
                            waiting.push((r.mode, cb));
                        }
                    }
                }
                Err(text) => {
                    log::error!(target: "system", "An action for {} failed: {text}", r.event);
                }
            }
            self.ld_path = path;
        }
    }
}

/// `CallbackObject._generate_values`: axis and hat give their value, buttons and keys their
/// pressed state; anything else is an error.
fn generate_value(event: &Event) -> std::result::Result<InputValue, String> {
    match event.event_type {
        InputType::JoystickAxis
        | InputType::JoystickHat
        | InputType::JoystickButton
        | InputType::Keyboard
        | InputType::VirtualButton => Ok(event.value),
        InputType::Mouse | InputType::Invalid => Err("Invalid event type".into()),
    }
}

/// "<device> <type> <id> (<mode>)" for the log (`code_runner._where`).
fn describe_input(
    profile: &Profile,
    device_guid: &str,
    input_type: InputType,
    identifier: InputId,
    mode: &str,
) -> String {
    let device = device_name(profile, device_guid);
    format!("{device} {} {identifier} ({mode})", input_type.name())
}

/// The profile's name for a device; its GUID when the profile lists none.
fn device_name<'a>(profile: &'a Profile, device_guid: &'a str) -> &'a str {
    profile
        .devices
        .iter()
        .find(|d| normalize_guid(&d.device_id) == device_guid)
        .map_or(device_guid, |d| d.device_name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_xml::read;
    use std::cell::RefCell;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    /// The new modes of drained mode-change records.
    fn modes_of(changes: Vec<mode_notice::ModeChange>) -> Vec<String> {
        changes.into_iter().map(|c| c.mode).collect()
    }

    thread_local! {
        static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    thread_local! {
        /// The input the Trace tab holds as current each time a recorder runs.
        static SEEN_INPUT: RefCell<Vec<Option<(trace::DeviceKey, trace::Kind, u32)>>> =
            const { RefCell::new(Vec::new()) };
    }

    fn seen_input() -> Vec<Option<(trace::DeviceKey, trace::Kind, u32)>> {
        SEEN_INPUT.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }

    fn seen() -> Vec<String> {
        SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }

    /// Records "label value mode-type" for every value its activation lets through.
    struct Recorder {
        label: String,
        activation: Activation,
        always: bool,
    }

    impl Action for Recorder {
        fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
            if !self.activation.should_execute(value, false) {
                return false;
            }
            let text = match value.current {
                InputValue::Axis(v) => format!("{v}"),
                InputValue::Button(p) => format!("{p}"),
                InputValue::Hat(d) => d.name().to_owned(),
            };
            let line = format!("{} {text} {:?}", self.label, value.mode_type());
            SEEN.with(|s| s.borrow_mut().push(line));
            SEEN_INPUT.with(|s| s.borrow_mut().push(trace::current_input()));
            true
        }

        fn waits_for_end(&self) -> bool {
            self.activation.awaiting_end()
        }

        fn always_execute(&self) -> bool {
            self.always
        }
    }

    fn build_recorder(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Recorder {
            label: property_text(e, "label").unwrap_or_default(),
            activation: Activation::from_element(e)?,
            always: property_text(e, "always").as_deref() == Some("True"),
        })))
    }

    fn build_unfinished(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(None)
    }

    /// Doubles the value for the actions after it.
    struct Doubler;

    impl Action for Doubler {
        fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
            if let InputValue::Axis(v) = value.current {
                value.current = InputValue::Axis(v * 2.0);
            }
            true
        }
    }

    fn build_doubler(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Doubler)))
    }

    /// Asks for a switch to its mode on press (a stand-in for Change Mode).
    struct Switcher {
        mode: String,
        requests: Requests,
    }

    impl Action for Switcher {
        fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
            if value.current == InputValue::Button(true) {
                self.requests.push(Request::SwitchMode(self.mode.clone()));
            }
            true
        }
    }

    fn build_switcher(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Switcher {
            mode: property_text(e, "mode").unwrap_or_default(),
            requests: ctx.requests(),
        })))
    }

    fn factory() -> ActionFactory {
        let mut f = ActionFactory::new();
        f.register("recorder", build_recorder);
        f.register("unfinished", build_unfinished);
        f.register("doubler", build_doubler);
        f.register("switcher", build_switcher);
        f
    }

    fn prop(name: &str, value: &str) -> String {
        format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
    }

    /// A library action of `tag` with these properties.
    fn action(id: &str, tag: &str, props: &[(&str, &str)]) -> String {
        let body: String = props.iter().map(|(n, v)| prop(n, v)).collect();
        format!("<action id=\"{id}\" type=\"{tag}\">{body}</action>")
    }

    fn recorder(id: &str, label: &str, activation: &str) -> String {
        action(
            id,
            "recorder",
            &[("label", label), ("activation-mode", activation)],
        )
    }

    fn root(id: &str, children: &[&str]) -> String {
        let ids: String = children
            .iter()
            .map(|c| format!("<action-id>{c}</action-id>"))
            .collect();
        format!(
            "<action id=\"{id}\" type=\"root\"><actions>{ids}</actions>{}</action>",
            prop("activation-mode", "disallowed")
        )
    }

    /// One input: (type, mode, id, root id, virtual-button XML or "").
    type In<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str);

    fn profile(inputs: &[In<'_>], library: &[String], modes: &str) -> Profile {
        let mut xml = String::from("<profile version=\"16\"><inputs>");
        for (kind, mode, id, root, vb) in inputs {
            let behavior = if vb.is_empty() { kind } else { &"button" };
            xml.push_str(&format!(
                "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
                 <mode>{mode}</mode><input-id>{id}</input-id><action-configuration>\
                 <root-action>{root}</root-action><behavior>{behavior}</behavior>{vb}\
                 </action-configuration></input>"
            ));
        }
        xml.push_str("</inputs><library>");
        for a in library {
            xml.push_str(a);
        }
        xml.push_str(&format!("</library><modes>{modes}</modes></profile>"));
        read(&xml).unwrap()
    }

    fn wiring(p: &Profile, mode: &str) -> Wiring {
        let mut w = Wiring::build(p, &factory()).unwrap();
        w.start(mode);
        w
    }

    fn button(id: u32, pressed: bool) -> Event {
        Event::new(
            InputType::JoystickButton,
            InputId::Index(id),
            STICK,
            InputValue::Button(pressed),
        )
    }

    fn axis(id: u32, v: f64) -> Event {
        Event::new(
            InputType::JoystickAxis,
            InputId::Index(id),
            STICK,
            InputValue::Axis(v),
        )
    }

    fn hat(id: u32, d: HatDirection) -> Event {
        Event::new(
            InputType::JoystickHat,
            InputId::Index(id),
            STICK,
            InputValue::Hat(d),
        )
    }

    const MODES: &str = "<mode>Default</mode><mode parent=\"Default\">Child</mode>\
                         <mode parent=\"Child\">Grandchild</mode><mode>Other</mode>";

    /// Button 1: "parent" in Default, "own" in Child. Button 2: "base" in Default only.
    fn two_mode_profile() -> Profile {
        profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Child", "1", "r2", ""),
                ("button", "Default", "2", "r3", ""),
            ],
            &[
                root("r1", &["a1"]),
                root("r2", &["a2"]),
                root("r3", &["a3"]),
                recorder("a1", "parent", "both"),
                recorder("a2", "own", "both"),
                recorder("a3", "base", "both"),
            ],
            MODES,
        )
    }

    #[test]
    fn dispatch_reaches_the_binding_of_the_current_mode() {
        let mut w = wiring(&two_mode_profile(), "Default");
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(seen(), ["parent true Native", "parent false Native"]);
        w.process_event(button(9, true));
        assert!(seen().is_empty());
    }

    /// 01 S179: an event the pump stamped, handled by the wiring, gives the driver-to-emit,
    /// queue-wait, gate-to-wiring and actions hops in the 10 s TIMING line; an unstamped
    /// event counts nowhere.
    #[test]
    fn process_event_feeds_the_timing_probes() {
        use crate::trace_timing::{counter, RxStamp};
        let clock = crate::clock::VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            Duration::from_secs(1000),
        );
        let tracer = Tracer::new(Arc::new(clock.clone()), None);
        tracer.set_timing(true);
        tracer.set_enabled(true);
        let mut w = wiring(&two_mode_profile(), "Default");
        w.set_tracer(tracer.clone());
        let mut stamped = button(1, true);
        let t0 = counter();
        stamped.t_rx = Some(RxStamp(t0, t0 + 500_000));
        w.process_event(stamped);
        w.process_event(button(2, true)); // not stamped by the pump
        assert_eq!(seen(), ["parent true Native", "base true Native"]);
        clock.step(Duration::from_secs(10));
        let lines: Vec<String> = tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == trace::TIMING)
            .map(|l| l.detail)
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains(" 10 s: 1 events (1 devices) · driver to emit median 0.50 ms"));
        for hop in ["hand-over", "gate to wiring", "actions"] {
            assert!(lines[0].contains(hop), "{hop}: {}", lines[0]);
        }
        // Timing off: the same call leaves no trace.
        tracer.set_timing(false);
        let before = tracer.lines().len();
        w.process_event(button(1, false));
        clock.step(Duration::from_secs(20));
        assert_eq!(tracer.lines().len(), before);
    }

    /// The Input Monitor tap's records: (event, bindings, paused).
    #[derive(Default)]
    struct Tap(Mutex<Vec<(Event, Vec<MonitorBinding>, bool)>>, bool);

    impl MonitorTap for Tap {
        fn enabled(&self) -> bool {
            self.1
        }

        fn record(&self, event: &Event, callbacks: &[MonitorBinding], paused: bool) {
            lock(&self.0).push((event.clone(), callbacks.to_vec(), paused));
        }
    }

    /// A wiring over `two_mode_profile` whose Trace tab is on, with `ticked` buttons ticked.
    fn traced(ticked: &[u32]) -> (Wiring, Tracer) {
        let clock = crate::clock::VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            Duration::from_secs(1000),
        );
        let tracer = Tracer::new(Arc::new(clock), None);
        let device = trace::parse_uuid(STICK).unwrap();
        for &id in ticked {
            tracer.set_tick(device, trace::Kind::Button, id, true);
        }
        tracer.set_enabled(true);
        let tap = TraceTap::default();
        tap.set_tracer(tracer.clone());
        let mut w = wiring(&two_mode_profile(), "Default");
        w.set_trace_tap(tap);
        (w, tracer)
    }

    fn wiring_lines(tracer: &Tracer) -> Vec<(String, String)> {
        tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == trace::WIRING)
            .map(|l| (l.control, l.detail))
            .collect()
    }

    /// 02 S95, 01 S147 (TRACE-WIRING-TAP): a ticked control's event writes one WIRING line
    /// ("claimed · mode M · ran <actions>") and its actions run with that input current; the
    /// input is let go after. Fails on the old code: no line, no current input.
    #[test]
    fn a_ticked_input_writes_the_wiring_line_and_is_current_while_it_runs() {
        let (mut w, tracer) = traced(&[1]);
        w.process_event(button(1, true));
        let device = trace::parse_uuid(STICK).unwrap();
        assert_eq!(seen_input(), [Some((device, trace::Kind::Button, 1))]);
        assert_eq!(trace::current_input(), None);
        let ran = crate::health::action_name("recorder");
        assert_eq!(
            wiring_lines(&tracer),
            [(
                format!("{STICK} Button 1"),
                format!("claimed · mode Default · ran {ran}")
            )]
        );
    }

    /// An unticked control writes no WIRING line and no input is current while it runs.
    /// (Passes on the old code too: the guard against a line for every input.)
    #[test]
    fn an_unticked_input_writes_no_wiring_line_and_is_not_current() {
        let (mut w, tracer) = traced(&[1]);
        w.process_event(button(2, true));
        assert_eq!(seen_input(), [None]);
        assert!(wiring_lines(&tracer).is_empty());
        // Tracing off: a ticked control writes nothing either.
        tracer.set_enabled(false);
        w.process_event(button(1, true));
        assert_eq!(seen_input(), [None]);
        assert!(wiring_lines(&tracer).is_empty());
    }

    /// With no binding the line says so, and a paused Run says "paused" (Python's wording).
    /// Fails on the old code: no line.
    #[test]
    fn the_wiring_line_names_no_actions_and_paused() {
        let (mut w, tracer) = traced(&[7]);
        w.process_event(button(7, true));
        w.apply(Request::Pause);
        w.process_event(button(7, false));
        assert_eq!(
            wiring_lines(&tracer)
                .into_iter()
                .map(|(_, detail)| detail)
                .collect::<Vec<_>>(),
            [
                "claimed · mode Default · no actions",
                "claimed · mode Default · paused"
            ]
        );
    }

    #[test]
    fn the_input_monitor_sees_each_event_with_its_bindings_actions() {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[
                root("r1", &["a1", "v1", "x1"]),
                recorder("a1", "rec", "both"),
                action(
                    "v1",
                    "map-to-vjoy",
                    &[
                        ("vjoy-device-id", "2"),
                        ("vjoy-input-type", "axis"),
                        ("vjoy-input-id", "3"),
                    ],
                ),
                action(
                    "x1",
                    "map-to-xbox",
                    &[("xbox-device-id", "1"), ("xbox-target", "Left-Trigger")],
                ),
            ],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        let tap = Arc::new(Tap(Mutex::default(), true));
        w.set_monitor(Arc::clone(&tap) as Arc<dyn MonitorTap>);
        w.process_event(button(1, true));
        w.process_event(button(9, true));
        let _ = seen();
        let got = lock(&tap.0);
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[0].1,
            vec![MonitorBinding::Actions(vec![
                MonitorAction {
                    tag: "recorder".into(),
                    vjoy: None,
                    xbox: None
                },
                MonitorAction {
                    tag: "map-to-vjoy".into(),
                    vjoy: Some((2, 2, 3)),
                    xbox: None
                },
                MonitorAction {
                    tag: "map-to-xbox".into(),
                    vjoy: None,
                    xbox: Some((1, "left_trigger".into()))
                },
            ])]
        );
        assert!(!got[0].2, "not paused");
        assert_eq!(got[1].1, Vec::new(), "no bindings");
        // The event is recorded in the current mode.
        assert_eq!(got[0].0.mode, "Default");
    }

    #[test]
    fn the_input_monitor_costs_one_check_while_off() {
        let mut w = wiring(&two_mode_profile(), "Default");
        let tap = Arc::new(Tap(Mutex::default(), false));
        w.set_monitor(Arc::clone(&tap) as Arc<dyn MonitorTap>);
        w.process_event(button(1, true));
        let _ = seen();
        assert!(lock(&tap.0).is_empty());
    }

    #[test]
    fn a_child_mode_inherits_what_it_leaves_empty() {
        let mut w = wiring(&two_mode_profile(), "Child");
        w.process_event(button(2, true));
        assert_eq!(seen(), ["base true Native"]);
        let mut w = wiring(&two_mode_profile(), "Grandchild");
        w.process_event(button(2, true));
        assert_eq!(seen(), ["base true Native"]);
    }

    #[test]
    fn a_childs_own_binding_wins() {
        let mut w = wiring(&two_mode_profile(), "Child");
        w.process_event(button(1, true));
        assert_eq!(seen(), ["own true Native"]);
        // Grandchild inherits from its nearest parent, Child.
        let mut w = wiring(&two_mode_profile(), "Grandchild");
        w.process_event(button(1, true));
        assert_eq!(seen(), ["own true Native"]);
    }

    #[test]
    fn a_top_level_mode_inherits_nothing() {
        let mut w = wiring(&two_mode_profile(), "Other");
        w.process_event(button(1, true));
        w.process_event(button(2, true));
        assert!(seen().is_empty());
    }

    #[test]
    fn same_binding_follows_inheritance() {
        let w = wiring(&two_mode_profile(), "Default");
        let b2 = button(2, true).key();
        let b1 = button(1, true).key();
        assert!(w.is_same_binding(&b2, "Default", "Grandchild"));
        assert!(!w.is_same_binding(&b1, "Default", "Child"));
        assert!(!w.is_same_binding(&b2, "Default", "Other"));
    }

    #[test]
    fn a_mode_switch_changes_which_binding_runs() {
        let mut w = wiring(&two_mode_profile(), "Default");
        w.apply(Request::SwitchMode("Child".into()));
        assert_eq!(w.current_mode(), "Child");
        w.process_event(button(1, true));
        assert_eq!(seen(), ["own true Native"]);
        w.apply(Request::PreviousMode);
        assert_eq!(w.current_mode(), "Default");
        w.process_event(button(1, true));
        assert_eq!(seen(), ["parent true Native"]);
        assert_eq!(
            modes_of(w.drain_mode_changes()),
            ["Default", "Child", "Default"]
        );
    }

    #[test]
    fn an_action_request_switches_mode_after_its_binding() {
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Child", "2", "r2", ""),
            ],
            &[
                root("r1", &["s"]),
                root("r2", &["a"]),
                action("s", "switcher", &[("mode", "Child")]),
                recorder("a", "child", "both"),
            ],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        w.process_event(button(1, true));
        assert_eq!(w.current_mode(), "Child");
        w.process_event(button(2, true));
        assert_eq!(seen(), ["child true Native"]);
    }

    /// 04 S101: Run start is a record with no previous mode and no cause (no pill); a mode
    /// request with no cause before it carries none (scripts name themselves, scripts.rs);
    /// the Mode box gives its own cause; Stop's own change has none.
    #[test]
    fn mode_change_records_carry_previous_mode_and_cause() {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[
                root("r1", &["s"]),
                action("s", "switcher", &[("mode", "Child")]),
            ],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        let start = w.drain_mode_changes();
        assert_eq!(start.len(), 1);
        assert_eq!(
            (start[0].mode.as_str(), start[0].previous.as_str()),
            ("Default", "")
        );
        assert_eq!(start[0].cause, None);
        assert!(mode_notice::pill_text(&start[0], &|_, n| n.to_owned()).is_none());

        w.process_event(button(1, true));
        let script = w.drain_mode_changes();
        assert_eq!(script.len(), 1);
        assert_eq!(
            (script[0].previous.as_str(), script[0].mode.as_str()),
            ("Default", "Child")
        );
        assert_eq!(script[0].cause, None);
        assert!(!script[0].held);

        w.apply_with_cause(Request::SwitchMode("Other".into()), ModeCause::ModeList);
        let list = w.drain_mode_changes();
        assert_eq!(list[0].cause, Some(ModeCause::ModeList));
        assert_eq!(
            mode_notice::pill_text(&list[0], &|_, n| n.to_owned()).as_deref(),
            Some("Child → Other · Mode list")
        );

        w.apply(Request::TemporaryMode("Child".into()));
        let held = w.drain_mode_changes();
        assert!(held[0].held);
        assert_eq!(held[0].cause, None);
        w.stop();
        let stop = w.drain_mode_changes();
        assert_eq!(
            (stop[0].previous.as_str(), stop[0].mode.as_str()),
            ("Child", "Other")
        );
        assert!(!stop[0].held);
        assert_eq!(stop[0].cause, None);
    }

    /// A cause waits only for the next mode request: one that changes nothing (a mode the
    /// profile doesn't have) uses it up.
    #[test]
    fn a_cause_is_used_by_the_next_mode_request_only() {
        let mut w = wiring(&two_mode_profile(), "Default");
        w.drain_mode_changes();
        w.apply_with_cause(Request::SwitchMode("Missing".into()), ModeCause::ModeList);
        assert!(w.drain_mode_changes().is_empty());
        w.apply(Request::SwitchMode("Child".into()));
        assert_eq!(w.drain_mode_changes()[0].cause, None);
    }

    #[test]
    fn a_release_after_a_mode_change_reaches_the_press_mode() {
        // 06 S38: the press mode's binding gets the release as Foreign; the new mode's
        // binding gets it as Native.
        let mut w = wiring(&two_mode_profile(), "Default");
        w.process_event(button(1, true));
        w.apply(Request::SwitchMode("Child".into()));
        w.process_event(button(1, false));
        assert_eq!(
            seen(),
            [
                "parent true Native",
                "parent false Foreign",
                "own false Native"
            ]
        );
        // Spent: the next release goes only to the current mode.
        w.process_event(button(1, false));
        assert_eq!(seen(), ["own false Native"]);
    }

    #[test]
    fn a_press_only_action_does_not_wait_for_the_release() {
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Other", "1", "r2", ""),
            ],
            &[
                root("r1", &["a1"]),
                root("r2", &["a2"]),
                recorder("a1", "press", "press"),
                recorder("a2", "other", "both"),
            ],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        w.process_event(button(1, true));
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(1, false));
        assert_eq!(seen(), ["press true Native", "other false Native"]);
    }

    #[test]
    fn axis_as_button_presses_inside_the_range() {
        let vb = "<virtual-button><lower-limit>0.5</lower-limit><upper-limit>1.0</upper-limit>\
                  <axis-button-direction>anywhere</axis-button-direction></virtual-button>";
        let p = profile(
            &[("axis", "Default", "1", "r1", vb)],
            &[root("r1", &["a1"]), recorder("a1", "vb", "both")],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        w.process_event(axis(1, 0.0)); // first value: nothing
        w.process_event(axis(1, 0.7)); // enters
        w.process_event(axis(1, 0.8)); // still inside
        w.process_event(axis(1, 0.1)); // leaves
        w.process_event(axis(1, -1.0));
        assert_eq!(seen(), ["vb true Native", "vb false Native"]);
    }

    #[test]
    fn axis_inside_the_range_at_run_gives_no_press() {
        let mut b = VirtualAxisButton::new(-0.1, 0.1, AxisButtonDirection::Anywhere);
        assert!(b.update(0.0).is_empty());
        assert!(b.update(0.05).is_empty());
        assert!(b.update(0.5).is_empty());
        assert_eq!(b.update(0.0), [true]);
        assert_eq!(b.update(0.9), [false]);
        // A jump across the range presses and releases.
        assert_eq!(b.update(-0.9), [true, false]);
    }

    #[test]
    fn axis_button_direction_limits_the_press() {
        let mut b = VirtualAxisButton::new(0.0, 0.5, AxisButtonDirection::Below);
        b.update(1.0);
        assert!(b.update(0.2).is_empty()); // moving down: "above" in Python's naming
        b.update(-1.0);
        assert_eq!(b.update(0.2), [true]); // moving up
    }

    #[test]
    fn hat_as_button_and_its_release_after_a_mode_change() {
        let vb = "<virtual-button><hat-direction>north</hat-direction>\
                  <hat-direction>north-east</hat-direction></virtual-button>";
        let p = profile(
            &[("hat", "Default", "1", "r1", vb)],
            &[root("r1", &["a1"]), recorder("a1", "hb", "both")],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        w.process_event(hat(1, HatDirection::North));
        w.process_event(hat(1, HatDirection::NorthEast)); // still pressed
        w.apply(Request::SwitchMode("Other".into()));
        // 06 S38c/S38d: the old mode's hat button lets go though Other binds nothing.
        w.process_event(hat(1, HatDirection::East));
        assert_eq!(seen(), ["hb true Native", "hb false Foreign"]);
        w.process_event(hat(1, HatDirection::North));
        assert!(seen().is_empty());
    }

    #[test]
    fn axis_values_pass_through_and_actions_change_them_for_the_next() {
        let p = profile(
            &[("axis", "Default", "1", "r1", "")],
            &[
                root("r1", &["a1", "d", "a2"]),
                recorder("a1", "before", "both"),
                action("d", "doubler", &[]),
                recorder("a2", "after", "both"),
            ],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        w.process_event(axis(1, 0.25));
        assert_eq!(seen(), ["before 0.25 Native", "after 0.5 Native"]);
    }

    #[test]
    fn unknown_and_unfinished_actions_are_skipped() {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[
                root("r1", &["u", "n", "a1"]),
                "<action id=\"u\" type=\"from-the-future\"><actions>\
                 <action-id>a2</action-id></actions></action>"
                    .to_owned(),
                action("n", "unfinished", &[]),
                recorder("a1", "known", "both"),
                recorder("a2", "inside-unknown", "both"),
            ],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        w.process_event(button(1, true));
        assert_eq!(seen(), ["known true Native"]);
    }

    #[test]
    fn a_missing_child_action_is_left_out_of_the_build() {
        // 05 S67 (list 25): the link to the missing action is left out; the one beside it runs.
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[
                root("r1", &["gone", "known"]),
                recorder("known", "known", "both"),
            ],
            MODES,
        );
        assert!(
            Wiring::build(&p, &factory()).is_ok(),
            "a missing child doesn't fail the build"
        );
        let mut w = wiring(&p, "Default");
        w.process_event(button(1, true));
        assert_eq!(seen(), ["known true Native"]);
    }

    #[test]
    fn a_library_loop_fails_the_build() {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[root("r1", &["r1"])],
            MODES,
        );
        assert!(Wiring::build(&p, &factory()).is_err());
    }

    #[test]
    fn paused_runs_only_always_execute_bindings() {
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Default", "2", "r2", ""),
            ],
            &[
                root("r1", &["a1"]),
                root("r2", &["a2"]),
                recorder("a1", "normal", "both"),
                action(
                    "a2",
                    "recorder",
                    &[
                        ("label", "resume"),
                        ("activation-mode", "both"),
                        ("always", "True"),
                    ],
                ),
            ],
            MODES,
        );
        let mut w = wiring(&p, "Default");
        w.apply(Request::Pause);
        w.process_event(button(1, true));
        w.process_event(button(2, true));
        assert_eq!(seen(), ["resume true Native"]);
        w.apply(Request::Resume);
        w.process_event(button(1, true));
        assert_eq!(seen(), ["normal true Native"]);
    }

    #[test]
    fn a_panicking_action_does_not_stop_the_others() {
        struct Boom;
        impl Action for Boom {
            fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
                panic!("boom");
            }
        }
        fn build_boom(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(Boom)))
        }
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Default", "1", "r2", ""),
            ],
            &[
                root("r1", &["b"]),
                root("r2", &["a"]),
                action("b", "boom", &[]),
                recorder("a", "after", "both"),
            ],
            MODES,
        );
        let mut f = factory();
        f.register("boom", build_boom);
        let mut w = Wiring::build(&p, &f).unwrap();
        w.start("Default");
        w.process_event(button(1, true));
        assert_eq!(seen(), ["after true Native"]);
    }

    #[test]
    fn mode_stack_loops_resolve_to_the_oldest_or_newest() {
        let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
        let mut s = ModeStack::new(known.clone());
        s.start_run("A");
        assert!(s.switch_to(Mode::new("B", Some("A"))));
        assert!(s.switch_to(Mode::new("C", Some("B"))));
        // B again with the same previous: Oldest cuts back to before it.
        s.switch_to(Mode::new("B", Some("A")));
        let names: Vec<&str> = s.stack().iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["A", "B"]);

        let mut s = ModeStack::new(known.clone());
        s.resolution = ResolutionMode::Newest;
        s.start_run("A");
        s.switch_to(Mode::new("B", Some("A")));
        s.switch_to(Mode::new("C", Some("B")));
        s.switch_to(Mode::new("B", Some("A")));
        let names: Vec<&str> = s.stack().iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["C", "B"]);

        assert!(!s.switch_to(Mode::new("Nowhere", None)));
        assert_eq!(s.current(), "B");
    }

    #[test]
    fn mode_stack_previous_unwind_cycle_and_end_run() {
        let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
        let mut s = ModeStack::new(known);
        s.start_run("A");
        assert!(!s.previous());
        assert!(!s.unwind());
        let cycle: Vec<String> = ["A", "Gone", "C"].iter().map(|s| s.to_string()).collect();
        assert!(s.cycle(&cycle));
        assert_eq!(s.current(), "C"); // "Gone" is stepped over
        assert!(s.cycle(&cycle));
        assert_eq!(s.current(), "A");
        assert!(s.temporary(Mode::new("B", Some("A"))));
        assert!(s.unwind());
        assert_eq!(s.current(), "A");
        s.temporary(Mode::new("B", Some("A")));
        assert!(s.end_run());
        assert_eq!(s.current(), "A");
        assert_eq!(s.stack().len(), 1);
    }

    #[test]
    fn release_temporary_unwinds_only_its_own_temporary_mode() {
        let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
        let mut s = ModeStack::new(known);
        s.start_run("A");
        s.switch_to(Mode::new("B", Some("A")));
        // B is current but not temporary.
        assert!(!s.release_temporary("B"));
        s.temporary(Mode::new("C", Some("B")));
        assert!(!s.release_temporary("B"));
        assert_eq!(s.current(), "C");
        assert!(s.release_temporary("C"));
        assert_eq!(s.current(), "B");
    }

    #[test]
    fn activation_foreign_runs_only_the_ending_value_of_both() {
        let mut a = Activation::new(ActivationMode::Both);
        assert!(a.should_execute(
            &Value::new(InputValue::Button(true), ModeType::Native),
            false
        ));
        assert!(a.awaiting_end());
        let release = Value::new(InputValue::Button(false), ModeType::Foreign);
        assert!(a.should_execute(&release, false));
        assert!(!a.awaiting_end());
        let press = Value::new(InputValue::Button(true), ModeType::Foreign);
        assert!(!a.should_execute(&press, false));
        let axis = Value::new(InputValue::Axis(0.3), ModeType::Foreign);
        assert!(!a.should_execute(&axis, false));
        let mut r = Activation::new(ActivationMode::Release);
        assert!(!r.should_execute(&release, false));
    }

    #[test]
    fn golden_profiles_build_with_every_action_unknown() {
        for text in [
            include_str!("../../../../test/golden_files/profile/actions_all.xml"),
            include_str!("../../../../test/golden_files/profile/devices_mixed.xml"),
        ] {
            let p = read(text).unwrap();
            let mut w = Wiring::build(&p, &ActionFactory::new()).unwrap();
            w.start("Default");
            w.process_event(button(1, true));
        }
    }

    // ---- The action context: outputs, Logical Device sends, Run timers ----------------

    use crate::clock::VirtualClock;
    use crate::input_thread::InputThread;
    use crate::output::{Recorder as OutputLog, VJoyWrite, Write};
    use std::time::SystemTime;

    fn number(e: &Element, name: &str) -> u32 {
        property_text(e, name)
            .and_then(|t| t.parse().ok())
            .unwrap_or(0)
    }

    /// Writes its value to vJoy 1 button `button`.
    struct VJoyButton(u32);

    impl Action for VJoyButton {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            let InputValue::Button(pressed) = value.current else {
                return false;
            };
            ctx.outputs
                .write_vjoy(1, VJoyWrite::Button(self.0, pressed))
        }
    }

    /// Sends its value to button `target` of the stick (a stand-in for Map to Logical Device).
    struct LogicalSend(u32);

    impl Action for LogicalSend {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            ctx.send_logical(Event::new(
                InputType::JoystickButton,
                InputId::Index(self.0),
                STICK,
                value.current,
            ));
            true
        }
    }

    /// On press, writes vJoy button `button` after `ms` (a Run timer).
    struct Delayed {
        button: u32,
        ms: u64,
        at_stop: AtStop,
    }

    impl Action for Delayed {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            if value.current != InputValue::Button(true) {
                return false;
            }
            let button = self.button;
            ctx.timer(
                "delayed",
                Duration::from_millis(self.ms),
                self.at_stop,
                move |ctx| {
                    let on_input = std::thread::current()
                        .name()
                        .is_some_and(|n| n.ends_with(crate::input_thread::NAME));
                    ctx.outputs
                        .write_vjoy(1, VJoyWrite::Button(button, on_input));
                },
            );
            true
        }
    }

    /// On press, sends button `target` of the stick to the Logical Device after `ms`, from a
    /// Run timer (a macro's step is one).
    struct DelayedSend {
        target: u32,
        ms: u64,
    }

    impl Action for DelayedSend {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            if value.current != InputValue::Button(true) {
                return false;
            }
            let target = self.target;
            ctx.timer(
                "delayed send",
                Duration::from_millis(self.ms),
                AtStop::Cancel,
                move |ctx| {
                    ctx.send_logical(Event::new(
                        InputType::JoystickButton,
                        InputId::Index(target),
                        STICK,
                        InputValue::Button(true),
                    ));
                },
            );
            true
        }
    }

    fn context_factory() -> ActionFactory {
        fn vjoy(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(VJoyButton(number(e, "button")))))
        }
        fn ld(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(LogicalSend(number(e, "target")))))
        }
        fn dsend(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(DelayedSend {
                target: number(e, "target"),
                ms: u64::from(number(e, "ms")),
            })))
        }
        fn delayed(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            let at_stop = match property_text(e, "at-stop").as_deref() {
                Some("fire") => AtStop::Fire,
                _ => AtStop::Cancel,
            };
            Ok(Some(Box::new(Delayed {
                button: number(e, "button"),
                ms: u64::from(number(e, "ms")),
                at_stop,
            })))
        }
        let mut f = factory();
        f.register("vjoy", vjoy);
        f.register("ld", ld);
        f.register("delayed", delayed);
        f.register("dsend", dsend);
        f
    }

    fn recorded(p: &Profile) -> (Wiring, OutputLog) {
        let mut w = Wiring::build(p, &context_factory()).unwrap();
        let (outputs, r) = Outputs::recording();
        w.set_outputs(outputs);
        w.start("Default");
        (w, r)
    }

    fn vjoy_buttons(r: &OutputLog) -> Vec<(u32, bool)> {
        r.take()
            .into_iter()
            .map(|w| match w {
                Write::VJoy(1, VJoyWrite::Button(b, p)) => (b, p),
                other => panic!("unexpected write {other:?}"),
            })
            .collect()
    }

    #[test]
    fn actions_write_outputs_through_the_context() {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[root("r1", &["v"]), action("v", "vjoy", &[("button", "7")])],
            MODES,
        );
        let (mut w, r) = recorded(&p);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(vjoy_buttons(&r), [(7, true), (7, false)]);
    }

    #[test]
    fn a_logical_device_send_runs_at_once_inside_the_sending_action() {
        // Button 1: binding A sends to button 5, then writes 1; binding B writes 2.
        // Button 5 writes 5 and sends to button 6, which writes 6. Python order: the sent
        // input's bindings run inside the send, before the sender's next action.
        let p = profile(
            &[
                ("button", "Default", "1", "ra", ""),
                ("button", "Default", "1", "rb", ""),
                ("button", "Default", "5", "r5", ""),
                ("button", "Default", "6", "r6", ""),
            ],
            &[
                root("ra", &["send5", "v1"]),
                root("rb", &["v2"]),
                root("r5", &["v5", "send6"]),
                root("r6", &["v6"]),
                action("send5", "ld", &[("target", "5")]),
                action("send6", "ld", &[("target", "6")]),
                action("v1", "vjoy", &[("button", "1")]),
                action("v2", "vjoy", &[("button", "2")]),
                action("v5", "vjoy", &[("button", "5")]),
                action("v6", "vjoy", &[("button", "6")]),
            ],
            MODES,
        );
        let (mut w, r) = recorded(&p);
        w.process_event(button(1, true));
        assert_eq!(
            vjoy_buttons(&r),
            [(5, true), (6, true), (1, true), (2, true)]
        );
    }

    #[test]
    fn nested_logical_device_sends_return_to_the_action_after_each_send() {
        // 1: v1, send 5, v3.  5: v5, send 6, v7.  6: v6.
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Default", "5", "r5", ""),
                ("button", "Default", "6", "r6", ""),
            ],
            &[
                root("r1", &["v1", "send5", "v3"]),
                root("r5", &["v5", "send6", "v7"]),
                root("r6", &["v6"]),
                action("send5", "ld", &[("target", "5")]),
                action("send6", "ld", &[("target", "6")]),
                action("v1", "vjoy", &[("button", "1")]),
                action("v3", "vjoy", &[("button", "3")]),
                action("v5", "vjoy", &[("button", "5")]),
                action("v6", "vjoy", &[("button", "6")]),
                action("v7", "vjoy", &[("button", "7")]),
            ],
            MODES,
        );
        let (mut w, r) = recorded(&p);
        w.process_event(button(1, true));
        assert_eq!(
            vjoy_buttons(&r),
            [(1, true), (5, true), (6, true), (7, true), (3, true)]
        );
    }

    #[test]
    fn a_mode_change_before_a_send_holds_for_the_sent_input() {
        // Python's Change Mode acts at once: button 5 is sent in Child (writes 8), not
        // Default (writes 5).
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Default", "5", "r5", ""),
                ("button", "Child", "5", "r8", ""),
            ],
            &[
                root("r1", &["s", "send5"]),
                root("r5", &["v5"]),
                root("r8", &["v8"]),
                action("s", "switcher", &[("mode", "Child")]),
                action("send5", "ld", &[("target", "5")]),
                action("v5", "vjoy", &[("button", "5")]),
                action("v8", "vjoy", &[("button", "8")]),
            ],
            MODES,
        );
        let (mut w, r) = recorded(&p);
        w.process_event(button(1, true));
        assert_eq!(vjoy_buttons(&r), [(8, true)]);
        assert_eq!(w.current_mode(), "Child");
    }

    #[test]
    fn a_logical_device_loop_stops_after_max_hops() {
        let p = profile(
            &[("button", "Default", "5", "r5", "")],
            &[
                root("r5", &["v5", "send5"]),
                action("send5", "ld", &[("target", "5")]),
                action("v5", "vjoy", &[("button", "5")]),
            ],
            MODES,
        );
        let (mut w, r) = recorded(&p);
        w.process_event(button(5, true));
        assert_eq!(vjoy_buttons(&r).len(), 1 + MAX_HOPS);
        // A fresh press starts a new chain.
        w.process_event(button(5, true));
        assert_eq!(vjoy_buttons(&r).len(), 1 + MAX_HOPS);
    }

    #[test]
    fn a_loop_between_two_controls_counts_every_hop() {
        // 1 sends to 2, 2 back to 1 (06 S94): the first press and MAX_HOPS sends run.
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Default", "2", "r2", ""),
            ],
            &[
                root("r1", &["v1", "send2"]),
                root("r2", &["v2", "send1"]),
                action("send1", "ld", &[("target", "1")]),
                action("send2", "ld", &[("target", "2")]),
                action("v1", "vjoy", &[("button", "1")]),
                action("v2", "vjoy", &[("button", "2")]),
            ],
            MODES,
        );
        let (mut w, r) = recorded(&p);
        w.process_event(button(1, true));
        let written: Vec<u32> = vjoy_buttons(&r).into_iter().map(|(b, _)| b).collect();
        assert_eq!(written, [1, 2, 1, 2, 1, 2, 1, 2, 1]);
    }

    #[test]
    fn the_loop_notice_names_the_controls_from_the_dropped_ones_earlier_hop() {
        // `logical_loop._loop_text`.
        let b = |id| (InputType::JoystickButton, id);
        let path = [b(9), b(1), b(2), b(1), b(2)];
        let name = |(_, id): (InputType, u32)| format!("Button {id}");
        assert_eq!(
            loop_text(&path, b(1), name),
            "Button 1 → Button 2 → Button 1"
        );
        assert_eq!(
            loop_text(&path, b(7), name),
            "Button 9 → Button 1 → Button 2 → Button 1 → Button 2 → Button 7"
        );
    }

    #[test]
    fn the_choice_label_is_pythons_with_the_users_name_and_the_hide_flag() {
        use InputType::JoystickButton as B;
        let (ld, _) = load_rows(serde_json::json!([
            {"type": "button", "id": 1},
            {"type": "button", "id": 2, "user-label": " Fire "},
            {"type": "button", "id": 3, "user-label": "Jump", "hide-system": true},
            {"type": "button", "id": 4, "user-label": "Button 4", "hide-system": true},
            {"type": "axis", "id": 1, "user-label": "Throttle"},
        ]));
        assert_eq!(ld.choice_label(B, 1), "Button 1");
        assert_eq!(ld.choice_label(B, 2), "Button 2 — Fire");
        assert_eq!(ld.choice_label(B, 3), "Jump");
        assert_eq!(ld.choice_label(B, 4), "Button 4");
        assert_eq!(
            ld.choice_label(InputType::JoystickAxis, 1),
            "Axis 1 — Throttle"
        );
    }

    #[test]
    fn the_loop_notice_is_shown_once_per_run_and_stop_resets_it() {
        let p = profile(
            &[("button", "Default", "5", "r5", "")],
            &[
                root("r5", &["send5"]),
                action("send5", "ld", &[("target", "5")]),
            ],
            MODES,
        );
        let (mut w, _r) = recorded(&p);
        let seen: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let sink = seen.clone();
        w.set_notice_sink(Arc::new(move |title, text| {
            lock(&sink).push((title.to_owned(), text.to_owned()));
        }));
        w.process_event(button(5, true));
        w.process_event(button(5, true));
        assert_eq!(
            *lock(&seen),
            [(
                "Logical Device Loop".to_owned(),
                "Logical Device: a loop between controls was stopped (Button 5 → Button 5)"
                    .to_owned()
            )]
        );
        w.stop();
        w.start("Default");
        w.process_event(button(5, true));
        assert_eq!(lock(&seen).len(), 2);
    }

    #[test]
    fn a_loop_through_a_run_timer_keeps_its_chain() {
        // Python's chain travels with the event, however slowly (06 S94a): a macro step or a
        // delayed send continues the chain of the event that started it, so a loop that
        // goes through a pause is stopped too.
        let p = profile(
            &[("button", "Default", "5", "r5", "")],
            &[
                root("r5", &["v5", "d5"]),
                action("d5", "dsend", &[("target", "5"), ("ms", "10")]),
                action("v5", "vjoy", &[("button", "5")]),
            ],
            MODES,
        );
        let (w, clock, t, r) = on_input_thread(&p);
        lock(&w).process_event(button(5, true));
        for _ in 0..40 {
            assert!(t.wait_idle(LONG));
            clock.step(Duration::from_millis(10));
        }
        assert!(t.wait_idle(LONG));
        assert_eq!(vjoy_buttons(&r).len(), 1 + MAX_HOPS);
        lock(&w).stop();
        assert!(t.stop(LONG).unwrap());
    }

    const LONG: Duration = Duration::from_secs(5);

    /// The wiring on a started input thread under a virtual clock, its Run timers there.
    fn on_input_thread(
        p: &Profile,
    ) -> (
        Arc<Mutex<Wiring>>,
        VirtualClock,
        InputThread<u32>,
        OutputLog,
    ) {
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
        t.start().unwrap();
        let (w, r) = recorded(p);
        let scope = w.run_scope().clone();
        let w = Arc::new(Mutex::new(w));
        scope.set_host(Arc::new(t.clone()));
        let weak = Arc::downgrade(&w);
        scope.set_runner(Arc::new(move || {
            if let Some(w) = weak.upgrade() {
                lock(&w).run_due_timers();
            }
        }));
        (w, clock, t, r)
    }

    fn delayed(id: &str, button: &str, ms: &str, at_stop: &str) -> String {
        action(
            id,
            "delayed",
            &[("button", button), ("ms", ms), ("at-stop", at_stop)],
        )
    }

    #[test]
    fn run_timers_fire_on_the_input_thread_in_time_order() {
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Default", "2", "r2", ""),
                ("button", "Default", "3", "r3", ""),
            ],
            &[
                root("r1", &["d1"]),
                root("r2", &["d2"]),
                root("r3", &["d3"]),
                delayed("d1", "1", "30", "cancel"),
                delayed("d2", "2", "10", "cancel"),
                delayed("d3", "3", "20", "cancel"),
            ],
            MODES,
        );
        let (w, clock, t, r) = on_input_thread(&p);
        for id in 1..=3 {
            lock(&w).process_event(button(id, true));
        }
        assert_eq!(lock(&w).run_scope().pending(), 3);
        assert_eq!(clock.step(Duration::from_millis(25)).fired, 2);
        // The flag is "ran on the input thread".
        assert_eq!(vjoy_buttons(&r), [(2, true), (3, true)]);
        clock.step(Duration::from_millis(10));
        assert_eq!(vjoy_buttons(&r), [(1, true)]);
        assert_eq!(lock(&w).run_scope().pending(), 0);
        assert!(t.stop(LONG).unwrap());
    }

    #[test]
    fn stop_cancels_every_run_timer_and_fires_the_fire_at_stop_ones() {
        let p = profile(
            &[
                ("button", "Default", "1", "r1", ""),
                ("button", "Default", "2", "r2", ""),
            ],
            &[
                root("r1", &["d1"]),
                root("r2", &["d2"]),
                delayed("d1", "1", "10", "cancel"),
                delayed("d2", "2", "10", "fire"),
            ],
            MODES,
        );
        let (w, clock, t, r) = on_input_thread(&p);
        lock(&w).process_event(button(1, true));
        lock(&w).process_event(button(2, true));
        lock(&w).stop();
        // The pulse release ran at Stop (here, on the test thread), the other never.
        assert_eq!(vjoy_buttons(&r), [(2, false)]);
        assert_eq!(lock(&w).run_scope().pending(), 0);
        clock.step(Duration::from_millis(50));
        assert!(vjoy_buttons(&r).is_empty());
        assert!(t.stop(LONG).unwrap());
    }

    #[test]
    fn a_cancelled_run_timer_never_runs() {
        let scope = RunScope::new();
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
        t.start().unwrap();
        scope.set_host(Arc::new(t.clone()));
        scope.begin();
        let timer = scope.timer("x", Duration::from_millis(10), AtStop::Cancel, |_| {
            panic!("cancelled timer ran")
        });
        assert!(timer.is_alive());
        timer.cancel();
        assert!(!timer.is_alive());
        assert_eq!(clock.step(Duration::from_millis(20)).fired, 0);
        assert!(scope.take_due().is_empty());
        assert!(t.stop(LONG).unwrap());
    }

    /// Reads other inputs through the context into SEEN.
    struct Reader;

    impl Action for Reader {
        fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            let i = ctx.inputs();
            let line = format!(
                "{} {} {} {}",
                i.button_pressed(STICK, &ControlId::Index(2)),
                i.axis_value(STICK, &ControlId::Index(1)),
                i.hat_direction(STICK, &ControlId::Index(1)).name(),
                i.key_pressed(30, false)
            );
            SEEN.with(|s| s.borrow_mut().push(line));
            true
        }
    }

    fn build_reader(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Reader)))
    }

    #[test]
    fn actions_read_other_inputs_through_the_context() {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[root("r1", &["a"]), action("a", "reader", &[])],
            MODES,
        );
        let mut f = factory();
        f.register("reader", build_reader);
        let mut w = Wiring::build(&p, &f).unwrap();
        w.start("Default");
        // Before the app sets the state everything reads neutral.
        w.process_event(button(1, true));
        assert_eq!(seen(), ["false 0 center false"]);
        let table = InputStateTable::new();
        w.set_input_state(Box::new(table.clone()));
        table.set(&button(2, true));
        table.set(&axis(1, 0.5));
        table.set(&hat(1, HatDirection::East));
        table.set(&Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code: 30,
                extended: false,
            },
            UUID_KEYBOARD,
            InputValue::Button(true),
        ));
        w.process_event(button(1, true));
        assert_eq!(seen(), ["true 0.5 east true"]);
        assert!(table.device_connected(&STICK.to_uppercase()));
        table.set_connected(STICK, false);
        assert!(!table.device_connected(STICK));
        assert_eq!(
            table.vjoy_value(1, InputType::JoystickHat, 1),
            InputValue::Hat(HatDirection::Center)
        );
    }

    /// 02 S41a (`Button.update`, `Keyboard.update`, `reset_switched`): a press flips the
    /// Switched on state only while a Run is on; a release, a press without a release
    /// before it and an axis flip nothing; the Run start switches every one off.
    #[test]
    fn a_press_switches_a_button_or_key_only_while_a_run_is_on() {
        let table = InputStateTable::new();
        let key = |pressed: bool| {
            Event::new(
                InputType::Keyboard,
                InputId::Key {
                    scan_code: 30,
                    extended: false,
                },
                UUID_KEYBOARD,
                InputValue::Button(pressed),
            )
        };
        let on = |t: &InputStateTable| t.button_switched_on(STICK, &ControlId::Index(2));
        // No Run: nothing switches.
        table.set(&button(2, true));
        table.set(&button(2, false));
        assert!(!on(&table));
        table.run_started();
        table.set(&button(2, true));
        assert!(on(&table), "a press switches it on");
        table.set(&button(2, true));
        assert!(
            on(&table),
            "a press with no release before it is not a new press"
        );
        table.set(&button(2, false));
        assert!(on(&table), "a release switches nothing");
        table.set(&button(2, true));
        assert!(!on(&table), "the next press switches it off");
        table.set(&button(2, false));
        table.set(&key(true));
        assert!(table.key_switched_on(30, false));
        table.set(&key(false));
        table.set(&axis(1, 0.5));
        table.set(&button(2, true));
        assert!(on(&table));
        // Stop: presses switch nothing; the states stay.
        table.run_stopped();
        table.set(&button(2, false));
        table.set(&button(2, true));
        assert!(on(&table) && table.key_switched_on(30, false));
        // The next Run starts with every one off.
        table.run_started();
        assert!(!on(&table) && !table.key_switched_on(30, false));
    }

    #[test]
    fn set_value_keeps_a_value_and_leaves_connected_alone() {
        let table = InputStateTable::new();
        table.set_value(&axis(1, 0.25));
        assert_eq!(table.axis_value(STICK, &ControlId::Index(1)), 0.25);
        assert!(!table.device_connected(STICK), "a value is not a plug-in");
        table.set_connected(STICK, true);
        table.set_value(&axis(1, -0.5));
        assert!(table.device_connected(STICK), "and does not unplug either");
        assert_eq!(table.axis_value(STICK, &ControlId::Index(1)), -0.5);
    }

    #[test]
    fn logical_device_resolves_by_uid_then_number_and_resets_at_stop() {
        let ld = LogicalDevice::new(vec![
            LogicalControl {
                input_type: InputType::JoystickButton,
                id: 1,
                uid: "u1".into(),
            },
            LogicalControl {
                input_type: InputType::JoystickAxis,
                id: 2,
                uid: "u2".into(),
            },
        ]);
        // A uid wins over the number; one the device lacks is missing (D-04-LD-FILE).
        assert_eq!(
            ld.resolve("u2", InputType::JoystickButton, 1),
            Some((InputType::JoystickAxis, 2))
        );
        assert_eq!(ld.resolve("gone", InputType::JoystickButton, 1), None);
        assert_eq!(
            ld.resolve("", InputType::JoystickButton, 1),
            Some((InputType::JoystickButton, 1))
        );
        assert_eq!(ld.resolve("", InputType::JoystickButton, 9), None);
        assert_eq!(
            ld.value(InputType::JoystickAxis, 2),
            Some(InputValue::Axis(0.0))
        );
        assert_eq!(ld.value(InputType::JoystickHat, 1), None);

        let p = two_mode_profile();
        let mut w = Wiring::build_with_logical_device(&p, &factory(), ld.clone()).unwrap();
        w.start("Default");
        w.logical_device()
            .update(InputType::JoystickAxis, 2, InputValue::Axis(0.7));
        assert_eq!(
            ld.value(InputType::JoystickAxis, 2),
            Some(InputValue::Axis(0.7))
        );
        w.stop();
        assert_eq!(
            ld.value(InputType::JoystickAxis, 2),
            Some(InputValue::Axis(0.0))
        );
    }

    #[test]
    fn a_load_profile_request_waits_for_the_app_and_stop_drops_it() {
        let mut w = wiring(&two_mode_profile(), "Default");
        // Applied after the binding that asked (here any binding).
        w.requests().push(Request::LoadProfile("b.xml".into()));
        w.process_event(button(1, true));
        seen();
        assert_eq!(w.take_profile_loads(), ["b.xml"]);
        assert!(w.take_profile_loads().is_empty());
        w.apply(Request::LoadProfile("c.xml".into()));
        w.stop();
        assert!(w.take_profile_loads().is_empty());
    }

    /// On a press, watches mode changes under its label and records each; done on "Other".
    /// A release stops the watch.
    struct Watcher {
        label: String,
    }

    impl Action for Watcher {
        fn process(
            &mut self,
            event: &Event,
            value: &mut Value,
            ctx: &mut ActionContext<'_>,
        ) -> bool {
            let key = (self.label.clone(), event.key());
            if value.current != InputValue::Button(true) {
                ctx.unwatch_mode_change(&key);
                return false;
            }
            let label = self.label.clone();
            let input = event.key();
            let started_in = event.mode.clone();
            ctx.watch_mode_change(key, move |change| {
                let same = change.is_same_binding(&input, &started_in, change.new_mode);
                let line = format!("{label} {}>{} {same}", change.old_mode, change.new_mode);
                SEEN.with(|s| s.borrow_mut().push(line));
                change.new_mode == "Other"
            });
            true
        }
    }

    fn build_watcher(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Watcher {
            label: property_text(e, "label").unwrap_or_default(),
        })))
    }

    fn watcher_wiring() -> Wiring {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[
                root("r1", &["a"]),
                action("a", "watcher", &[("label", "w")]),
            ],
            MODES,
        );
        let mut f = factory();
        f.register("watcher", build_watcher);
        let mut w = Wiring::build(&p, &f).unwrap();
        w.start("Default");
        w
    }

    /// 06 S88, `ModeChangeActions`: a watch sees each change, with the binding test, until
    /// it is done; a repeated press replaces it rather than adding one.
    #[test]
    fn mode_watches_run_at_each_change_until_done() {
        let mut w = watcher_wiring();
        w.process_event(button(1, true));
        w.process_event(button(1, true));
        w.apply(Request::SwitchMode("Child".into()));
        w.apply(Request::SwitchMode("Other".into()));
        w.apply(Request::SwitchMode("Default".into()));
        assert_eq!(seen(), ["w Default>Child true", "w Child>Other false"]);
    }

    #[test]
    fn a_mode_watch_can_be_dropped() {
        let mut w = watcher_wiring();
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        w.apply(Request::SwitchMode("Child".into()));
        assert!(seen().is_empty());
    }

    /// `ModeChangeActions().reset()` at Stop and start: Stop's own mode change calls none.
    #[test]
    fn stop_and_start_forget_the_mode_watches() {
        let mut w = watcher_wiring();
        w.process_event(button(1, true));
        w.apply(Request::TemporaryMode("Child".into()));
        assert_eq!(seen(), ["w Default>Child true"]);
        w.stop();
        assert!(modes_of(w.drain_mode_changes()).contains(&"Default".to_owned()));
        w.start("Default");
        w.apply(Request::SwitchMode("Child".into()));
        assert!(seen().is_empty());
    }

    /// Records whether DisableAutoRelease reached it.
    struct PropertyProbe;

    impl Action for PropertyProbe {
        fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            let line = format!(
                "{} {}",
                ctx.has_property(ActionProperty::DisableAutoRelease),
                ctx.properties().len()
            );
            SEEN.with(|s| s.borrow_mut().push(line));
            true
        }
    }

    /// Runs its children with DisableAutoRelease added (as Smart Toggle does).
    struct Holder(ActionSequence);

    impl Action for Holder {
        fn process(
            &mut self,
            event: &Event,
            value: &mut Value,
            ctx: &mut ActionContext<'_>,
        ) -> bool {
            ctx.with_property(ActionProperty::DisableAutoRelease, |ctx| {
                self.0.process(event, value, ctx)
            })
        }
    }

    fn build_probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(PropertyProbe)))
    }

    fn build_holder(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        let ids = e.child("actions").map(action_ids).unwrap_or_default();
        Ok(Some(Box::new(Holder(ActionSequence::new(
            ctx.build_ids(&ids)?,
        )))))
    }

    /// Python's `properties` argument: what a parent adds reaches every action below it,
    /// nested parents add up, and the actions after the parent see none of it.
    #[test]
    fn properties_pass_down_to_the_children_only() {
        let holder = |id: &str, children: &str| {
            format!(
                "<action id=\"{id}\" type=\"holder\"><actions>{children}</actions>{}</action>",
                prop("activation-mode", "disallowed")
            )
        };
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[
                root("r1", &["h", "p3"]),
                holder("h", "<action-id>p1</action-id><action-id>h2</action-id>"),
                holder("h2", "<action-id>p2</action-id>"),
                action("p1", "probe", &[]),
                action("p2", "probe", &[]),
                action("p3", "probe", &[]),
            ],
            MODES,
        );
        let mut f = factory();
        f.register("probe", build_probe);
        f.register("holder", build_holder);
        let mut w = Wiring::build(&p, &f).unwrap();
        w.start("Default");
        w.process_event(button(1, true));
        assert_eq!(seen(), ["true 1", "true 2", "false 0"]);
    }

    /// Reads Logical Device controls by uid and by number through the context.
    struct LogicalReader;

    const LD_AXIS_UID: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const LD_BUTTON_UID: &str = "aaaaaaaa-0000-4000-8000-000000000002";

    impl Action for LogicalReader {
        fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            let i = ctx.inputs();
            let ld = UUID_LOGICAL_DEVICE;
            let braced = format!("{{{}}}", LD_AXIS_UID.to_uppercase());
            let line = format!(
                "{} {} {} {} {} {}",
                i.axis_value(ld, &ControlId::Uuid(braced)),
                i.axis_value(ld, &ControlId::Index(1)),
                i.button_pressed(ld, &ControlId::Uuid(LD_BUTTON_UID.into())),
                i.button_switched_on(ld, &ControlId::Index(1)),
                i.hat_direction(ld, &ControlId::Index(1)).name(),
                i.axis_value(ld, &ControlId::Uuid(LD_BUTTON_UID.into())),
            );
            SEEN.with(|s| s.borrow_mut().push(line));
            true
        }
    }

    fn build_logical_reader(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(LogicalReader)))
    }

    /// `inputs.axis_value(guid, id)` takes a number or a UUID; a Logical Device control
    /// reads the Run's Logical Device (it read centred before); a uid of another type reads
    /// neutral; a Logical Device button has no "Switched on".
    #[test]
    fn logical_device_controls_read_by_uid_or_number() {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[root("r1", &["a"]), action("a", "ld-reader", &[])],
            MODES,
        );
        let mut f = factory();
        f.register("ld-reader", build_logical_reader);
        let ld = LogicalDevice::new(vec![
            LogicalControl {
                input_type: InputType::JoystickAxis,
                id: 1,
                uid: LD_AXIS_UID.into(),
            },
            LogicalControl {
                input_type: InputType::JoystickButton,
                id: 1,
                uid: LD_BUTTON_UID.into(),
            },
            LogicalControl {
                input_type: InputType::JoystickHat,
                id: 1,
                uid: "aaaaaaaa-0000-4000-8000-000000000003".into(),
            },
        ]);
        let mut w = Wiring::build_with_logical_device(&p, &f, ld.clone()).unwrap();
        w.set_input_state(Box::new(InputStateTable::new()));
        w.start("Default");
        ld.update(InputType::JoystickAxis, 1, InputValue::Axis(0.25));
        ld.update(InputType::JoystickButton, 1, InputValue::Button(true));
        ld.update(
            InputType::JoystickHat,
            1,
            InputValue::Hat(HatDirection::North),
        );
        w.process_event(button(1, true));
        assert_eq!(seen(), ["0.25 0.25 true false north 0"]);
    }

    /// `ModeSequence.next`: from the current mode (the first when it is not in the list),
    /// else from its own position; deleted modes are stepped over.
    #[test]
    fn mode_sequence_steps_as_python() {
        let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let known: HashSet<String> = names(&["A", "C"]).into_iter().collect();
        let mut seq = ModeSequence::new(names(&["A", "B", "C"]));
        assert_eq!(seq.position(), None);
        assert_eq!(seq.next(None, &HashSet::new()).as_deref(), Some("A"));
        assert_eq!(seq.next(None, &HashSet::new()).as_deref(), Some("B"));
        assert_eq!(seq.next(Some("A"), &known).as_deref(), Some("C"));
        assert_eq!(seq.position(), Some(2));
        assert_eq!(seq.next(Some("X"), &known).as_deref(), Some("A"));
        assert_eq!(seq.next(None, &known).as_deref(), Some("C"));
        assert_eq!(ModeSequence::new(Vec::new()).next(Some("A"), &known), None);
    }

    /// `ModeManager.cycle(sequence)` through a [`Request::Cycle`]: the action's sequence
    /// keeps its position; a cycle left with only the current mode stays put.
    #[test]
    fn a_cycle_request_steps_the_actions_own_sequence() {
        let mut w = wiring(&two_mode_profile(), "Default");
        let seq = SharedModeSequence::new(vec!["Child".into(), "Other".into()]);
        w.apply(Request::Cycle(seq.clone()));
        assert_eq!(w.current_mode(), "Child");
        assert_eq!(lock(&seq.0).position(), Some(0));
        w.apply(Request::Cycle(seq.clone()));
        assert_eq!(w.current_mode(), "Other");
        assert_eq!(lock(&seq.0).position(), Some(1));
        let one = SharedModeSequence::new(vec!["Other".into()]);
        w.drain_mode_changes();
        w.apply(Request::Cycle(one.clone()));
        assert!(w.drain_mode_changes().is_empty());
        assert_eq!(Request::Cycle(one.clone()), Request::Cycle(one));
        assert_ne!(
            Request::Cycle(seq.clone()),
            Request::Cycle(SharedModeSequence::default())
        );
    }

    thread_local! {
        static BUILT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// Records "<id>:<behaviour>" as it is built, then builds its own `<actions>`.
    fn build_typed(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        let id = e.attribute("id").unwrap_or("?");
        BUILT.with(|b| {
            b.borrow_mut()
                .push(format!("{id}:{}", ctx.behavior().name()))
        });
        let ids = e.child("actions").map(action_ids).unwrap_or_default();
        Ok(Some(Box::new(ActionSequence::new(ctx.build_ids(&ids)?))))
    }

    /// Like `build_typed`, but its children are buttons (`child_behavior`).
    fn build_button_holder(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        let id = e.attribute("id").unwrap_or("?");
        BUILT.with(|b| {
            b.borrow_mut()
                .push(format!("{id}:{}", ctx.behavior().name()))
        });
        let ids = e.child("actions").map(action_ids).unwrap_or_default();
        let kids = ctx.build_ids_as(&ids, InputType::JoystickButton)?;
        BUILT.with(|b| {
            b.borrow_mut()
                .push(format!("after {id}:{}", ctx.behavior().name()))
        });
        Ok(Some(Box::new(ActionSequence::new(kids))))
    }

    fn typed_wiring(inputs: &[In<'_>], library: &[String]) -> Vec<String> {
        BUILT.with(|b| b.borrow_mut().clear());
        let p = profile(inputs, library, MODES);
        let mut f = factory();
        f.register("typed", build_typed);
        f.register("holder", build_button_holder);
        Wiring::build(&p, &f).unwrap();
        BUILT.with(|b| b.borrow().clone())
    }

    fn typed(id: &str, children: &[&str]) -> String {
        let ids: String = children
            .iter()
            .map(|c| format!("<action-id>{c}</action-id>"))
            .collect();
        format!("<action id=\"{id}\" type=\"typed\"><actions>{ids}</actions></action>")
    }

    fn holder(id: &str, children: &[&str]) -> String {
        typed(id, children).replace("type=\"typed\"", "type=\"holder\"")
    }

    /// 05 S164: the binding's behaviour reaches the root's children, and a container's
    /// `build_ids_as` gives its children another type and restores this one.
    #[test]
    fn actions_are_built_as_their_bindings_behavior() {
        let built = typed_wiring(
            &[("axis", "Default", "1", "r", "")],
            &[
                root("r", &["h", "t"]),
                holder("h", &["k"]),
                typed("k", &[]),
                typed("t", &[]),
            ],
        );
        assert_eq!(built, ["h:axis", "k:button", "after h:axis", "t:axis"]);
    }

    /// An action two bindings of different types share keeps the first type
    /// (`Library.bind_behavior`), also for what it holds.
    #[test]
    fn a_shared_action_keeps_the_first_bindings_type() {
        let built = typed_wiring(
            &[
                ("axis", "Default", "1", "r1", ""),
                ("hat", "Default", "1", "r2", ""),
            ],
            &[
                root("r1", &["t"]),
                root("r2", &["t"]),
                typed("t", &["k"]),
                typed("k", &[]),
            ],
        );
        assert_eq!(built, ["t:axis", "k:axis", "t:axis", "k:axis"]);
    }

    /// A virtual-button binding on an axis works as a button.
    #[test]
    fn a_virtual_button_binding_builds_its_actions_as_buttons() {
        let vb = "<virtual-button><lower-limit>0.2</lower-limit><upper-limit>1.0</upper-limit>                  <axis-button-direction>anywhere</axis-button-direction></virtual-button>";
        let built = typed_wiring(
            &[("axis", "Default", "1", "r", vb)],
            &[root("r", &["t"]), typed("t", &[])],
        );
        assert_eq!(built, ["t:button"]);
    }

    /// `inputs.axis_value(guid, uid)`: an input named by its uid (OSC, Logical Device) reads
    /// back what was set; another uid or type reads neutral.
    #[test]
    fn the_state_table_holds_inputs_named_by_uid() {
        let table = InputStateTable::new();
        let osc = "{AAAAAAAA-0000-0000-0000-000000000001}";
        let uid = ControlId::Uuid("{11111111-2222-3333-4444-555555555555}".to_owned());
        assert_eq!(table.axis_value(osc, &uid), 0.0);
        table.set_uuid(
            osc,
            InputType::JoystickAxis,
            "{11111111-2222-3333-4444-555555555555}",
            InputValue::Axis(0.4),
        );
        table.set_uuid(
            osc,
            InputType::JoystickButton,
            "{11111111-2222-3333-4444-555555555555}",
            InputValue::Button(true),
        );
        assert_eq!(table.axis_value(osc, &uid), 0.4);
        assert!(table.button_pressed(osc, &uid));
        assert!(table.device_connected(osc));
        let other = ControlId::Uuid("{11111111-2222-3333-4444-555555555556}".to_owned());
        assert_eq!(table.axis_value(osc, &other), 0.0);
        assert_eq!(table.hat_direction(osc, &uid), HatDirection::Center);
    }

    /// Python's `OscState` is keyed by uid, the number tables by number: the two never answer
    /// for each other, a uid matches in any case and with or without braces, and an input read
    /// by uid has no "Switched on".
    #[test]
    fn a_uid_and_a_number_are_separate_and_a_uid_matches_in_any_spelling() {
        let table = InputStateTable::new();
        let osc = "{AAAAAAAA-0000-0000-0000-000000000001}";
        table.set_uuid(
            osc,
            InputType::JoystickButton,
            "{ABCDEF00-2222-3333-4444-555555555555}",
            InputValue::Button(true),
        );
        let spelled = ControlId::Uuid("abcdef00-2222-3333-4444-555555555555".to_owned());
        assert!(table.button_pressed(osc, &spelled));
        assert!(!table.button_switched_on(osc, &spelled));
        // The numbered input 1 of the same device is another input.
        assert!(!table.button_pressed(osc, &ControlId::Index(1)));
        table.set_value(&Event::new(
            InputType::JoystickButton,
            InputId::Index(1),
            osc,
            InputValue::Button(true),
        ));
        assert!(table.button_pressed(osc, &ControlId::Index(1)));
        let other = ControlId::Uuid("{ABCDEF00-2222-3333-4444-555555555556}".to_owned());
        assert!(!table.button_pressed(osc, &other), "a uid nobody set is up");
        // A uid set on one device is not on another.
        assert!(!table.button_pressed(STICK, &spelled));
        // Unplugging keeps the value, as Python's OSC state does.
        table.set_connected(osc, false);
        assert!(table.button_pressed(osc, &spelled));
    }

    // --- Logical Device file loading (gremlin/logical_device.py load_dict, _load_entry,
    // create); expected values are what Python prints for the same rows.

    fn load_rows(rows: serde_json::Value) -> (LogicalDevice, Vec<String>) {
        LogicalDevice::from_rows(rows.as_array().expect("rows"))
    }

    fn kept(ld: &LogicalDevice) -> Vec<(InputType, u32)> {
        ld.controls().iter().map(|c| (c.input_type, c.id)).collect()
    }

    /// ERR-G1 (D-14-ERRORS-LOG-WHEN-MADE): a refused Logical Device row's `GremlinError` writes
    /// exactly one ERROR line with Python's text (the hand-written copy is gone, the made text
    /// logs it). A second copy would make this two.
    #[test]
    fn a_refused_logical_row_logs_its_error_once() {
        let _ = crate::log::tests::test_log();
        let _ = crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
        let _ = load_rows(serde_json::json!([
            {"type": "button", "id": 1, "label": "errg1-dup-label"},
            {"type": "button", "id": 2, "label": "errg1-dup-label"}
        ]));
        let lines = crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
        assert_eq!(
            lines,
            ["ERROR: An input named errg1-dup-label already exists"]
        );
    }

    #[test]
    fn load_refuses_duplicate_labels_and_uids_and_renumbers_used_numbers() {
        use InputType::JoystickButton as B;
        let (ld, warnings) = load_rows(serde_json::json!([
            {"type": "button", "id": 3, "label": "Fire", "uid": "a"},
            {"type": "button", "id": 3, "label": "Fire"},
            {"type": "button", "id": 3, "uid": "a"},
            {"type": "button", "id": 3},
            {"type": "button", "id": 3},
            {"type": "button", "id": 1, "label": "Button 3"}
        ]));
        assert_eq!(kept(&ld), vec![(B, 3), (B, 1), (B, 2), (B, 4)]);
        assert_eq!(ld.by_label("Fire"), Some((B, 3)));
        assert_eq!(ld.by_label("Button 1"), Some((B, 1)));
        assert_eq!(ld.by_label("Button 2"), Some((B, 2)));
        assert_eq!(ld.by_label("Button 3"), Some((B, 4)));
        assert_eq!(
            warnings,
            vec![
                "Logical Device control 2 skipped ({'type': 'button', 'id': 3, 'label': 'Fire'}): 'An input named Fire already exists'. It is kept in the file as it is.",
                "Logical Device control 3 skipped ({'type': 'button', 'id': 3, 'uid': 'a'}): a control with the same uid is already there. It is kept in the file as it is.",
            ]
        );
    }

    #[test]
    fn load_skips_unreadable_rows_with_pythons_reasons() {
        use InputType::{JoystickAxis as A, JoystickHat as H};
        let (ld, warnings) = load_rows(serde_json::json!([
            {"type": "Axis", "id": "2"},
            {"type": "axis", "id": 2.0},
            {"type": "axis", "id": 2.5},
            {"type": "axis", "id": 0},
            {"type": "axis", "id": true},
            {"type": "key", "id": 1},
            {"type": "bogus", "id": 1},
            {"type": "hat"},
            5,
            {"type": "hat", "id": 1, "label": 7},
            {"type": "hat", "id": " 4 ", "label": "it's", "group": "g", "uid": "u1",
             "extra": null, "z": [1, 2.0, "x"]}
        ]));
        assert_eq!(kept(&ld), vec![(A, 2), (A, 1), (H, 4)]);
        assert_eq!(ld.by_label("Axis 2"), Some((A, 2)));
        assert_eq!(ld.by_label("Axis 1"), Some((A, 1)));
        assert_eq!(ld.by_label("it's"), Some((H, 4)));
        let tail = " It is kept in the file as it is.";
        let expected = [
            (
                "3",
                "{'type': 'axis', 'id': 2.5}",
                "the control number isn't a whole number from 1",
            ),
            (
                "4",
                "{'type': 'axis', 'id': 0}",
                "the control number isn't a whole number from 1",
            ),
            ("5", "{'type': 'axis', 'id': True}", "no control number"),
            ("6", "{'type': 'key', 'id': 1}", "unknown control type"),
            (
                "7",
                "{'type': 'bogus', 'id': 1}",
                "'Invalid type in lookup'",
            ),
            ("8", "{'type': 'hat'}", "no control number"),
            ("9", "5", "not a control"),
            (
                "10",
                "{'type': 'hat', 'id': 1, 'label': 7}",
                "label isn't text",
            ),
        ];
        let want: Vec<String> = expected
            .iter()
            .map(|(n, row, why)| {
                format!("Logical Device control {n} skipped ({row}): {why}.{tail}")
            })
            .collect();
        assert_eq!(warnings, want);
    }

    #[test]
    fn load_names_a_control_after_the_lowest_free_copy_and_number() {
        use InputType::JoystickButton as B;
        let (ld, warnings) = load_rows(serde_json::json!([
            {"type": "button", "id": 2, "label": "Button 1"},
            {"type": "button", "id": 1},
            {"type": "button", "id": 1, "label": ""}
        ]));
        assert!(warnings.is_empty());
        assert_eq!(kept(&ld), vec![(B, 2), (B, 1), (B, 3)]);
        assert_eq!(ld.by_label("Button 1"), Some((B, 2)));
        assert_eq!(ld.by_label("Button 1 (2)"), Some((B, 1)));
        assert_eq!(ld.by_label("Button 3"), Some((B, 3)));
    }

    #[test]
    fn load_cuts_a_long_row_in_the_warning_to_eighty_characters() {
        let long = "x".repeat(100);
        let (_, warnings) = load_rows(serde_json::json!([{"type": "hat", "id": 0, "label": long}]));
        let shown = warnings[0]
            .strip_prefix("Logical Device control 1 skipped (")
            .and_then(|r| r.split_once("): "))
            .map(|(row, _)| row.to_owned())
            .expect("warning shape");
        assert_eq!(shown.chars().count(), 80);
        assert!(shown.ends_with("..."));
    }

    #[test]
    fn number_text_reads_as_pythons_float_does() {
        // Python 3.13 `float(text)`; None is its ValueError.
        let cases: [(&str, Option<f64>); 46] = [
            ("1_0", Some(10.0)),
            (" 7 ", Some(7.0)),
            ("\t7\n", Some(7.0)),
            ("\u{a0}7\u{a0}", Some(7.0)),
            ("\u{2003}7\u{2003}", Some(7.0)),
            ("+3", Some(3.0)),
            ("-3", Some(-3.0)),
            ("3.", Some(3.0)),
            ("3.0", Some(3.0)),
            (".5", Some(0.5)),
            ("1e2", Some(100.0)),
            ("1E2", Some(100.0)),
            ("1e+2", Some(100.0)),
            ("1e-0", Some(1.0)),
            ("1_0e1_0", Some(1e11)),
            ("1__0", None),
            ("_1", None),
            ("1_", None),
            ("1_.0", None),
            ("1._0", None),
            ("1.0_1", Some(1.01)),
            ("inf", Some(f64::INFINITY)),
            ("-inf", Some(f64::NEG_INFINITY)),
            ("Infinity", Some(f64::INFINITY)),
            ("0x10", None),
            ("1,0", None),
            ("", None),
            ("  ", None),
            ("\u{663}", Some(3.0)),
            ("\u{661}\u{662}", Some(12.0)),
            ("1\u{a0}", Some(1.0)),
            ("1 0", None),
            ("+ 3", None),
            ("++3", None),
            ("1e", None),
            ("e1", None),
            ("1e2.5", None),
            ("2e0_1", Some(20.0)),
            ("1_0.0_0", Some(10.0)),
            ("\u{1c}7", None),
            ("\u{180e}7", None),
            ("\u{200b}7", None),
            ("\u{feff}7", None),
            ("1d2", None),
            ("00012", Some(12.0)),
            ("4294967296", Some(4_294_967_296.0)),
        ];
        for (text, want) in cases {
            assert_eq!(python_float(text), want, "{text:?}");
        }
        assert!(python_float("nan").is_some_and(f64::is_nan));
        assert_eq!(python_float("1e400"), Some(f64::INFINITY));
    }

    #[test]
    fn load_reads_number_text_and_skips_numbers_a_u32_cannot_hold() {
        use InputType::JoystickAxis as A;
        let (ld, warnings) = load_rows(serde_json::json!([
            {"type": "axis", "id": " 1_0 "},
            {"type": "axis", "id": "4294967296"},
            {"type": "axis", "id": "1__0"}
        ]));
        assert_eq!(kept(&ld), vec![(A, 10)]);
        assert_eq!(warnings.len(), 2);
        assert!(warnings[0].ends_with(
            ": the control number is too large for this program. It is kept in the file as it is."
        ));
        assert!(warnings[1].contains(": the control number isn't a number."));
    }

    /// 21: the table gives back each axis's last value of one device (the vJoy Viewer's bars
    /// start there); another device's axes and a device's buttons are not in it.
    #[test]
    fn the_table_gives_the_last_axis_positions_of_a_device() {
        let table = InputStateTable::new();
        let put = |guid: &str, kind: InputType, index: u32, value: InputValue| {
            table.set(&Event::new(kind, InputId::Index(index), guid, value));
        };
        put("{AAAA}", InputType::JoystickAxis, 1, InputValue::Axis(0.5));
        put("{AAAA}", InputType::JoystickAxis, 1, InputValue::Axis(0.75));
        put("{AAAA}", InputType::JoystickAxis, 2, InputValue::Axis(-1.0));
        put(
            "{AAAA}",
            InputType::JoystickButton,
            1,
            InputValue::Button(true),
        );
        put("{BBBB}", InputType::JoystickAxis, 1, InputValue::Axis(0.1));
        let mut got = table.axes_of("aaaa");
        got.sort_by_key(|(index, _)| *index);
        assert_eq!(got, vec![(1, 0.75), (2, -1.0)]);
    }
}
