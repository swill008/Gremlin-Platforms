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
mod tests;
