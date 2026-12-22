// SPDX-License-Identifier: GPL-3.0-only

//! The outputs (test mode): the `core::output` traits over the vJoy and Xbox drivers (the fakes in
//! test mode, `runtime::drivers`), and keys and mouse input remembered instead of sent. Each keeps
//! what `test.read_outputs` answers.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::event::{Event, HatDirection, InputId, InputType, InputValue, UUID_KEYBOARD};
use gremlin_core::modules::{
    guid_key, InputModules, Kind, OpenError, OutputModule, VJoyDevices, XboxPads, UUID_OSC,
};
use gremlin_core::output::{
    Key, KeySender, MouseButton, MouseSender, VJoyWrite, XboxTarget, XboxValue,
};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{ControlId, InputState, InputStateTable};
use gremlin_core::GremlinError;
use gremlin_drivers::fakes::{vjoy_guid, VJOY_AXIS_MAX};
use gremlin_drivers::hat::HatDirection as DriverHat;
use gremlin_drivers::xbox_output::MAX_PADS;
use gremlin_drivers::xbox_pad;
use gremlin_os_win::event_hook::KeyEvent;
use gremlin_os_win::sendinput::{
    Input, SendFn, WinKeySender, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
};
use serde_json::{json, Value};

use crate::osc_host::AppOscHost;
use crate::runtime::drivers::{VJoyDriver, XboxDriver};
use crate::test_mode::guid_text;

/// A core hat direction as the driver's.
pub fn driver_hat(direction: HatDirection) -> DriverHat {
    let (x, y) = direction.xy();
    DriverHat::from_xy(x, y).unwrap_or(DriverHat::Center)
}

/// A driver hat direction as the core's.
pub fn core_hat(direction: DriverHat) -> HatDirection {
    let (x, y) = direction.xy();
    HatDirection::from_xy(x, y).unwrap_or(HatDirection::Center)
}

/// How many recent outputs the ring keeps (13 S68).
pub const RECENT_LIMIT: usize = 500;

/// The control API's `outputs.recent` (13 S68): the last [`RECENT_LIMIT`] things the program
/// wrote to its outputs (vJoy, Xbox, keys, mouse), newest last, each with a number (`seq`).
/// Off until the first call asks for it (the Input Monitor's capture works the same way), so
/// a Run pays one atomic read per write until then. Keys are kept by scan code and
/// virtual key only, never as text (a macro may type a password; user 2026-12-19, 3a/4a).
#[derive(Clone)]
pub struct RecentOutputs(Arc<RecentShared>);

struct RecentShared {
    on: AtomicBool,
    clock: Arc<dyn Clock>,
    origin: std::time::Duration,
    ring: Mutex<Ring>,
}

struct Ring {
    entries: VecDeque<Value>,
    /// The number the next entry gets (the first is 1).
    next: u64,
}

impl Default for RecentOutputs {
    fn default() -> Self {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let origin = clock.monotonic();
        Self(Arc::new(RecentShared {
            on: AtomicBool::new(false),
            clock,
            origin,
            ring: Mutex::new(Ring {
                entries: VecDeque::new(),
                next: 1,
            }),
        }))
    }
}

impl RecentOutputs {
    /// Switches the ring on; true when it was off (the first ask).
    pub fn enable(&self) -> bool {
        !self.0.on.swap(true, Ordering::SeqCst)
    }

    pub fn is_on(&self) -> bool {
        self.0.on.load(Ordering::SeqCst)
    }

    /// Forgets what is kept (the numbers go on).
    pub fn clear(&self) {
        lock(&self.0.ring).entries.clear();
    }

    /// Keeps one output; `make` builds the entry's own fields and runs only when the ring is
    /// on. `kind` is "vjoy", "xbox", "keyboard" or "mouse".
    pub fn note(&self, kind: &'static str, make: impl FnOnce() -> Value) {
        if !self.is_on() {
            return;
        }
        let mut entry = make();
        let ms = self
            .0
            .clock
            .monotonic()
            .saturating_sub(self.0.origin)
            .as_millis();
        let mut ring = lock(&self.0.ring);
        if let Some(map) = entry.as_object_mut() {
            map.insert("seq".into(), json!(ring.next));
            map.insert("t_ms".into(), json!(u64::try_from(ms).unwrap_or(u64::MAX)));
            map.insert("kind".into(), json!(kind));
        }
        ring.next += 1;
        if ring.entries.len() >= RECENT_LIMIT {
            ring.entries.pop_front();
        }
        ring.entries.push_back(entry);
    }

    /// The entries numbered after `after` (all when none), of these kinds (all when empty),
    /// at most `limit`, oldest first. `next` is the number to give as `after` next time;
    /// `dropped` is how many entries after `after` fell out of the ring before they were read.
    pub fn read(&self, after: Option<u64>, limit: usize, kinds: &[String]) -> Value {
        let ring = lock(&self.0.ring);
        let oldest = ring
            .entries
            .front()
            .map_or(ring.next, |e| e["seq"].as_u64().unwrap_or(0));
        let from = after.map_or(0, |n| n.saturating_add(1));
        let dropped = after.map_or(0, |_| oldest.saturating_sub(from));
        let mut last = after.unwrap_or_else(|| ring.next.saturating_sub(1));
        let mut entries = Vec::new();
        for entry in &ring.entries {
            let seq = entry["seq"].as_u64().unwrap_or(0);
            if seq < from {
                continue;
            }
            if entries.len() >= limit {
                break;
            }
            last = seq;
            let kind = entry["kind"].as_str().unwrap_or_default();
            if kinds.is_empty() || kinds.iter().any(|k| k == kind) {
                entries.push(entry.clone());
            }
        }
        // Nothing new and no `after`: start from the newest, so the next call sees only later ones.
        if after.is_none() && entries.is_empty() {
            last = ring.next.saturating_sub(1);
        }
        json!({"entries": entries, "next": last, "dropped": dropped})
    }
}

/// A raw vJoy axis value as -1..1, 4 places (the fake's `read`).
fn axis_unit(raw: i32) -> f64 {
    let half = f64::from(VJOY_AXIS_MAX) / 2.0;
    ((f64::from(raw) - half) / half * 1e4).round() / 1e4
}

/// The fake vJoy driver under the output module; every write that lands is kept, in
/// order, per device (S34 `changes`).
#[derive(Clone)]
pub struct VJoyOut {
    fake: Arc<dyn VJoyDriver>,
    history: Arc<Mutex<BTreeMap<u32, Vec<Value>>>>,
    /// `outputs.recent`'s ring: every write that lands, while someone has asked for it.
    recent: RecentOutputs,
}

impl VJoyOut {
    pub fn new(fake: Arc<dyn VJoyDriver>) -> Self {
        Self {
            fake,
            history: Arc::default(),
            recent: RecentOutputs::default(),
        }
    }

    /// The ring of recent outputs: the one the key, mouse and Xbox senders share.
    pub fn recent(&self) -> &RecentOutputs {
        &self.recent
    }

    /// Forgets the writes (test.reset).
    pub fn clear(&self) {
        lock(&self.history).clear();
    }

    /// Every device as `test.read_outputs` answers it, by id.
    pub fn read(&self) -> Value {
        let history = lock(&self.history);
        let mut out = serde_json::Map::new();
        for (id, state) in self.fake.read() {
            let axes: serde_json::Map<String, Value> = state
                .axes
                .iter()
                .map(|(n, v)| (n.to_string(), json!(v)))
                .collect();
            let hats: serde_json::Map<String, Value> = state
                .hats
                .iter()
                .map(|(n, d)| {
                    let (x, y) = d.xy();
                    (n.to_string(), json!([x, y]))
                })
                .collect();
            out.insert(
                id.to_string(),
                json!({
                    "owned": state.owned,
                    "axes": axes,
                    "buttons": state.buttons.iter().collect::<Vec<_>>(),
                    "hats": hats,
                    "changes": history.get(&id).cloned().unwrap_or_default(),
                }),
            );
        }
        Value::Object(out)
    }

    fn note(&self, vjoy_id: u32, change: Value) {
        lock(&self.history).entry(vjoy_id).or_default().push(change);
    }

    fn set(&self, vjoy_id: u32, write: VJoyWrite) -> gremlin_core::Result<()> {
        match write {
            VJoyWrite::Axis(axis, value) => self.fake.set_axis(vjoy_id, axis, value),
            VJoyWrite::Button(button, pressed) => self.fake.set_button(vjoy_id, button, pressed),
            VJoyWrite::Hat(hat, direction) => {
                self.fake.set_hat(vjoy_id, hat, driver_hat(direction))
            }
        }
    }
}

impl VJoyDevices for VJoyOut {
    fn listed(&self, vjoy_id: u32) -> bool {
        self.fake.ids().contains(&vjoy_id)
    }

    fn vjoy_of_guid(&self, guid: &str) -> Option<u32> {
        self.vjoy_of_guid_in(&self.fake.ids(), guid)
    }

    fn listed_ids(&self) -> Vec<u32> {
        self.fake.ids()
    }

    fn vjoy_of_guid_in(&self, ids: &[u32], guid: &str) -> Option<u32> {
        let want = guid_key(guid);
        ids.iter()
            .copied()
            .find(|&id| guid_key(&guid_text(&vjoy_guid(id))) == want)
    }

    fn acquire(&self, vjoy_id: u32) -> Result<(), OpenError> {
        match self.fake.acquire(vjoy_id) {
            // Acquired: the device reset, then every control written with the value the
            // program last left on it, which is rest (open, then reset; the
            // state cache is forgotten at each release at rest, 06 S17).
            Ok(()) => {
                let state = self.fake.state(vjoy_id);
                let axes = state
                    .iter()
                    .flat_map(|s| s.axes.keys().copied().collect::<Vec<_>>());
                let buttons =
                    (1..=self.fake.button_count(vjoy_id)).map(|b| VJoyWrite::Button(b, false));
                let hats = state
                    .iter()
                    .flat_map(|s| s.hats.keys().copied().collect::<Vec<_>>());
                let writes: Vec<VJoyWrite> = axes
                    .map(|a| VJoyWrite::Axis(a, 0.0))
                    .chain(buttons)
                    .chain(hats.map(|h| VJoyWrite::Hat(h, HatDirection::Center)))
                    .collect();
                for write in writes {
                    // A control that can't be written is skipped, and the rest go on.
                    let _ = VJoyDevices::write(self, vjoy_id, write);
                }
                Ok(())
            }
            // Already this program's: held.
            Err(GremlinError::VJoyConcurrency(_)) => Ok(()),
            Err(GremlinError::VJoyBusy(text)) => Err(OpenError::Busy(text)),
            Err(other) => Err(OpenError::Failed(other.to_string())),
        }
    }

    /// Released at rest (06 S17): every button up, every hat centred, every axis centred,
    /// each a write that `changes` keeps (spec 13 S34).
    fn relinquish(&self, vjoy_id: u32) {
        if let Some(state) = self.fake.state(vjoy_id) {
            let buttons =
                (1..=self.fake.button_count(vjoy_id)).map(|b| VJoyWrite::Button(b, false));
            let hats = state
                .hats
                .keys()
                .map(|&h| VJoyWrite::Hat(h, HatDirection::Center));
            let axes = state.axes.keys().map(|&a| VJoyWrite::Axis(a, 0.0));
            for write in buttons.chain(hats).chain(axes) {
                // A control that can't be written is skipped, with a warning, and the rest go on.
                let _ = VJoyDevices::write(self, vjoy_id, write);
            }
        }
        self.fake.relinquish(vjoy_id);
    }

    fn has(&self, vjoy_id: u32, kind: Kind, id: u32) -> bool {
        let Some(state) = self.fake.state(vjoy_id) else {
            return false;
        };
        match kind {
            Kind::Axis => state.axes.contains_key(&id),
            Kind::Button => (1..=self.fake.button_count(vjoy_id)).contains(&id),
            Kind::Hat => state.hats.contains_key(&id),
            Kind::Key => false,
        }
    }

    fn write(&self, vjoy_id: u32, write: VJoyWrite) -> Result<(), String> {
        self.set(vjoy_id, write).map_err(|e| e.to_string())?;
        let change = match write {
            VJoyWrite::Axis(axis, _) => {
                let unit = self
                    .fake
                    .axis_raw_value(vjoy_id, axis)
                    .map_or(0.0, axis_unit);
                json!({"kind": "axis", "id": axis, "value": unit})
            }
            VJoyWrite::Button(button, pressed) => {
                json!({"kind": "button", "id": button, "value": pressed})
            }
            VJoyWrite::Hat(hat, direction) => {
                let (x, y) = direction.xy();
                json!({"kind": "hat", "id": hat, "value": [x, y]})
            }
        };
        self.recent.note("vjoy", || {
            json!({"vjoy": vjoy_id, "control": change["kind"], "id": change["id"],
                   "value": change["value"]})
        });
        self.note(vjoy_id, change);
        Ok(())
    }

    fn value(&self, vjoy_id: u32, kind: Kind, id: u32) -> Option<InputValue> {
        let state = self.fake.state(vjoy_id)?;
        match kind {
            Kind::Axis => state.axes.get(&id).map(|v| InputValue::Axis(*v)),
            Kind::Button => Some(InputValue::Button(state.buttons.contains(&id))),
            Kind::Hat => state.hats.get(&id).map(|d| InputValue::Hat(core_hat(*d))),
            Kind::Key => None,
        }
    }

    fn owned(&self, vjoy_id: u32) -> bool {
        self.fake.state(vjoy_id).is_some_and(|s| s.owned)
    }

    fn held_elsewhere(&self, vjoy_id: u32) -> bool {
        self.fake.held_by_another_program(vjoy_id)
    }

    /// `dev.is_axis_valid(linear_index=)` / `dev.axis_id(linear_index)`: the axes the device
    /// has in order of their ids (the fake has them all, so place n is axis n).
    fn axis_at(&self, vjoy_id: u32, linear_index: u32) -> Option<u32> {
        let state = self.fake.state(vjoy_id)?;
        let place = usize::try_from(linear_index.checked_sub(1)?).ok()?;
        state.axes.keys().nth(place).copied()
    }

    /// The keep-alive (`VJoy.reset`): what the device holds, sent again (not a change).
    fn refresh(&self, vjoy_id: u32) -> Result<(), String> {
        let state = self
            .fake
            .state(vjoy_id)
            .ok_or_else(|| format!("vJoy {vjoy_id} is not available"))?;
        let writes = state
            .axes
            .iter()
            .map(|(&n, &v)| VJoyWrite::Axis(n, v))
            .chain(state.buttons.iter().map(|&b| VJoyWrite::Button(b, true)))
            .chain(
                state
                    .hats
                    .iter()
                    .map(|(&h, &d)| VJoyWrite::Hat(h, core_hat(d))),
            );
        for write in writes {
            self.set(vjoy_id, write).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// What the fake joystick driver reads for an axis.
const FAKE_DRIVER_AXIS: i64 = 0;

/// What actions read of other inputs and outputs: the input table through the input
/// modules (an unclaimed input reads neutral, the input modules' rule), and vJoy
/// outputs through the output module (`output.vjoy_value`).
pub struct AppInputs {
    pub table: InputStateTable,
    pub modules: InputModules,
    pub output: OutputModule,
    /// Whether the driver lists a device now (`hardware.device_connected`, dill's
    /// `device_exists`): the device list, not the input table.
    pub devices: DeviceList,
    /// OSC's last values (`input_cache.OscState`): a Condition, script or macro reading an
    /// OSC input by its number gets them, not the input table's.
    pub osc: Option<Arc<AppOscHost>>,
}

/// Asks the driver's device list whether a device (by GUID text) is plugged in.
pub type DeviceList = Arc<dyn Fn(&str) -> bool + Send + Sync>;

impl AppInputs {
    /// The OSC host when `device_guid` is OSC's (`Joystick()[OSC]` is `OscState`).
    fn osc_for(&self, device_guid: &str) -> Option<&AppOscHost> {
        let osc = self.osc.as_deref()?;
        (guid_key(device_guid) == guid_key(UUID_OSC)).then_some(osc)
    }

    fn allows(&self, device_guid: &str, input_type: InputType, id: &ControlId) -> bool {
        // A uid names a Logical Device control: its device needs no claim; index 0 is never
        // claimed, so only a device that passes unfiltered passes it.
        let index = match id {
            ControlId::Index(n) => *n,
            ControlId::Uuid(_) => 0,
        };
        self.modules
            .allows(device_guid, input_type, &InputId::Index(index))
    }

    fn key_allowed(&self, scan_code: u32, extended: bool) -> bool {
        self.modules.allows(
            UUID_KEYBOARD,
            InputType::Keyboard,
            &InputId::Key {
                scan_code,
                extended,
            },
        )
    }
}

impl InputState for AppInputs {
    fn axis_value(&self, device_guid: &str, axis: &ControlId) -> f64 {
        if let Some(osc) = self.osc_for(device_guid) {
            return match axis {
                ControlId::Index(n) => osc.axis_by_number(*n),
                ControlId::Uuid(_) => 0.0,
            };
        }
        if !self.allows(device_guid, InputType::JoystickAxis, axis) {
            return 0.0;
        }
        // An axis that has not moved since the program started is read from the driver once
        // and kept (the axis value path, D-02-Q7).
        if let ControlId::Index(index) = axis {
            if let Some(value) = self
                .modules
                .first_axis_read(device_guid, *index, || FAKE_DRIVER_AXIS)
            {
                // `axis.update(value)` only keeps the value: whether a device is connected
                // is the driver's device list (`hardware.device_connected`), not an input.
                self.table.set_value(&Event::new(
                    InputType::JoystickAxis,
                    InputId::Index(*index),
                    device_guid,
                    InputValue::Axis(value),
                ));
            }
        }
        self.table.axis_value(device_guid, axis)
    }
    fn button_pressed(&self, device_guid: &str, button: &ControlId) -> bool {
        if let Some(osc) = self.osc_for(device_guid) {
            return matches!(button, ControlId::Index(n) if osc.button_by_number(*n));
        }
        self.allows(device_guid, InputType::JoystickButton, button)
            && self.table.button_pressed(device_guid, button)
    }
    fn button_switched_on(&self, device_guid: &str, button: &ControlId) -> bool {
        // An OSC input has no "Switched on" (`JoystickCondition.State.get_switched`).
        if self.osc_for(device_guid).is_some() {
            return false;
        }
        self.allows(device_guid, InputType::JoystickButton, button)
            && self.table.button_switched_on(device_guid, button)
    }
    fn hat_direction(&self, device_guid: &str, hat: &ControlId) -> HatDirection {
        // OSC has no hats (`OscState.hat` raises).
        if self.osc_for(device_guid).is_some() {
            return HatDirection::Center;
        }
        if !self.allows(device_guid, InputType::JoystickHat, hat) {
            return HatDirection::Center;
        }
        self.table.hat_direction(device_guid, hat)
    }
    fn key_pressed(&self, scan_code: u32, extended: bool) -> bool {
        self.key_allowed(scan_code, extended) && self.table.key_pressed(scan_code, extended)
    }
    fn key_switched_on(&self, scan_code: u32, extended: bool) -> bool {
        self.key_allowed(scan_code, extended) && self.table.key_switched_on(scan_code, extended)
    }
    fn device_connected(&self, device_guid: &str) -> bool {
        // An OSC input always counts as there (its own missing case is E8).
        if self.osc_for(device_guid).is_some() {
            return true;
        }
        (self.devices)(device_guid)
    }
    fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        self.output.vjoy_value(vjoy_id, input_type, id)
    }
    fn vjoy_failure(&self, vjoy_id: u32, input_type: InputType, id: u32) -> Option<String> {
        self.output.vjoy_failure(vjoy_id, input_type, id)
    }
}

/// Xbox pads through the fake ViGEm, below the output module (the pad's apply on the fake ViGEm).
#[derive(Clone)]
pub struct XboxOut {
    fake: Arc<dyn XboxDriver>,
    recent: RecentOutputs,
}

impl XboxOut {
    pub fn new(fake: Arc<dyn XboxDriver>) -> Self {
        Self {
            fake,
            recent: RecentOutputs::default(),
        }
    }

    /// Writes into the ring of recent outputs `recent` (`outputs.recent`).
    #[must_use]
    pub fn with_recent(mut self, recent: RecentOutputs) -> Self {
        self.recent = recent;
        self
    }

    /// Slot to report, as `test.read_outputs` answers it.
    pub fn read(&self) -> Value {
        let out: serde_json::Map<String, Value> = self
            .fake
            .read()
            .into_iter()
            .map(|(slot, r)| {
                (
                    slot.to_string(),
                    json!({
                        "wButtons": r.w_buttons,
                        "bLeftTrigger": r.b_left_trigger,
                        "bRightTrigger": r.b_right_trigger,
                        "sThumbLX": r.s_thumb_lx,
                        "sThumbLY": r.s_thumb_ly,
                        "sThumbRX": r.s_thumb_rx,
                        "sThumbRY": r.s_thumb_ry,
                    }),
                )
            })
            .collect();
        Value::Object(out)
    }
}

impl XboxPads for XboxOut {
    fn apply(&self, pad_id: u32, target: XboxTarget, value: XboxValue) -> Result<(), String> {
        let mut report = self.fake.report(pad_id).unwrap_or_default();
        xbox_pad::apply(&mut report, target, value);
        self.fake
            .update(pad_id, report)
            .map_err(|e| e.to_string())?;
        self.recent.note("xbox", || {
            json!({"pad": pad_id, "control": format!("{target:?}"), "value": format!("{value:?}")})
        });
        Ok(())
    }

    fn plugged(&self) -> Vec<u32> {
        (1..=MAX_PADS)
            .filter(|&pad| self.fake.report(pad).is_some())
            .collect()
    }

    fn user_index(&self, pad_id: u32) -> Option<u32> {
        self.fake.user_index(pad_id)
    }

    /// One pad unplugged at once (03 S142, S161); nothing when it is not in.
    fn remove(&self, pad: u8) {
        self.fake.remove_pad(u32::from(pad));
    }

    fn remove_all(&self) {
        for pad in 1..=MAX_PADS {
            self.fake.remove_pad(pad);
        }
    }
}

#[derive(Default)]
struct SentLists {
    keys: Vec<Value>,
    mouse: Vec<Value>,
}

/// Keys and mouse input the program sent, in order; nothing reaches
/// the PC.
#[derive(Clone, Default)]
pub struct Sent(Arc<Mutex<SentLists>>);

impl Sent {
    pub fn clear(&self) {
        let mut lists = lock(&self.0);
        lists.keys.clear();
        lists.mouse.clear();
    }

    pub fn keys(&self) -> Value {
        Value::Array(lock(&self.0).keys.clone())
    }

    /// Remembers one key (`SentInput.key`).
    pub fn record_key(&self, key: Key, down: bool) {
        lock(&self.0).keys.push(json!({
            "scan_code": key.scan_code,
            "extended": key.extended,
            "pressed": down,
        }));
    }

    pub fn mouse(&self) -> Value {
        Value::Array(lock(&self.0).mouse.clone())
    }

    fn mouse_input(&self, events: &[&str], dx: i32, dy: i32, data: i32) {
        lock(&self.0)
            .mouse
            .push(json!({"events": events, "dx": dx, "dy": dy, "data": data}));
    }
}

impl KeySender for Sent {
    fn send_key(&mut self, key: Key, down: bool) {
        self.record_key(key, down);
    }
}

/// The program's key sender in test mode (the fake key event, called by the keyboard's sender
/// loop): the key is remembered, then heard by the keyboard hook's queue as an injected key that is
/// not marked own (`KeyEvent(.., True)`).
pub fn fake_key_send(sent: Sent, heard: Arc<dyn Fn(KeyEvent) + Send + Sync>) -> SendFn {
    Arc::new(move |inputs: &[Input]| {
        for input in inputs {
            let Some(key) = input.as_keyboard() else {
                continue;
            };
            let extended = key.flags & KEYEVENTF_EXTENDEDKEY != 0;
            let down = key.flags & KEYEVENTF_KEYUP == 0;
            let scan_code = u32::from(key.scan);
            sent.record_key(
                Key {
                    scan_code,
                    extended,
                    virtual_code: u32::from(key.vk),
                },
                down,
            );
            heard(KeyEvent {
                scan_code: scan_code & 0xFF,
                is_extended: extended,
                is_pressed: down,
                is_injected: true,
                is_own: false,
            });
        }
        u32::try_from(inputs.len()).unwrap_or(u32::MAX)
    })
}

/// The key sender the actions write to: `WinKeySender`'s queue and sender thread over the
/// fake send function, shared so Stop can wait for it (`keyboard.wait_sent`).
#[derive(Clone)]
pub struct SharedKeys(pub Arc<WinKeySender>, pub RecentOutputs);

impl KeySender for SharedKeys {
    fn send_key(&mut self, key: Key, down: bool) {
        self.1.note("keyboard", || key_entry(key, down));
        self.0.send_key_shared(key, down);
    }
}

/// A key in `outputs.recent`: the scan code and virtual key, never the character.
fn key_entry(key: Key, down: bool) -> Value {
    json!({"scan_code": key.scan_code, "extended": key.extended,
           "virtual_key": key.virtual_code, "pressed": down})
}

/// A mouse sender that also keeps what it sends in the ring of recent outputs
/// (`outputs.recent`); the real one in the program, the recording one in test mode.
pub struct RecordedMouse {
    inner: Box<dyn MouseSender>,
    recent: RecentOutputs,
}

impl RecordedMouse {
    pub fn new(inner: Box<dyn MouseSender>, recent: RecentOutputs) -> Self {
        Self { inner, recent }
    }
}

impl MouseSender for RecordedMouse {
    fn button(&mut self, button: MouseButton, pressed: bool) {
        self.recent.note(
            "mouse",
            || json!({"action": "button", "button": format!("{button:?}"), "pressed": pressed}),
        );
        self.inner.button(button, pressed);
    }

    fn wheel(&mut self, motion: i32) {
        self.recent
            .note("mouse", || json!({"action": "wheel", "motion": motion}));
        self.inner.wheel(motion);
    }

    fn motion(&mut self, dx: i32, dy: i32) {
        self.recent
            .note("mouse", || json!({"action": "move", "dx": dx, "dy": dy}));
        self.inner.motion(dx, dy);
    }
}

/// `XBUTTON1` / `XBUTTON2` and `WHEEL_DELTA`.
const XBUTTON1: i32 = 0x0001;
const XBUTTON2: i32 = 0x0002;
const WHEEL_DELTA: i32 = 120;

impl MouseSender for Sent {
    fn button(&mut self, button: MouseButton, pressed: bool) {
        let (event, data) = match (button, pressed) {
            (MouseButton::Left, true) => ("left_down", 0),
            (MouseButton::Left, false) => ("left_up", 0),
            (MouseButton::Right, true) => ("right_down", 0),
            (MouseButton::Right, false) => ("right_up", 0),
            (MouseButton::Middle, true) => ("middle_down", 0),
            (MouseButton::Middle, false) => ("middle_up", 0),
            (MouseButton::Back, true) => ("x_down", XBUTTON1),
            (MouseButton::Back, false) => ("x_up", XBUTTON1),
            (MouseButton::Forward, true) => ("x_down", XBUTTON2),
            (MouseButton::Forward, false) => ("x_up", XBUTTON2),
            // Nothing is sent for the wheel "buttons" here.
            (MouseButton::WheelUp | MouseButton::WheelDown, _) => return,
        };
        self.mouse_input(&[event], 0, 0, data);
    }

    fn wheel(&mut self, motion: i32) {
        self.mouse_input(&["wheel"], 0, 0, motion.saturating_mul(-WHEEL_DELTA));
    }

    fn motion(&mut self, dx: i32, dy: i32) {
        self.mouse_input(&["move"], dx, dy, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use gremlin_core::clock::{Clock, VirtualClock};
    use gremlin_core::modules::GateSources;
    use gremlin_core::output::{VJoyWriter, XboxWriter};
    use gremlin_core::run_scope::RunScope;
    use gremlin_drivers::fakes::{FakeVJoy, FakeXbox};
    use gremlin_drivers::vjoy_output::VJoyOutput;
    use std::path::{Path, PathBuf};

    /// A modules folder with the behaviour suite's vJoy 1 output module (claims buttons
    /// 1-3, axis 1, hat 1) and the Test Stick's input module (button 1, axis 1).
    fn folder(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gremlin-app-outputs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let write = |name: &str, doc: Value| {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            std::fs::write(dir.join(name).join("module.json"), doc.to_string()).unwrap();
        };
        write(
            "vJoy 1",
            json!({"device": "vJoy 1", "direction": "dest",
                   "claim": {"buttons": [1, 2, 3], "axes": [1], "hats": [1]}}),
        );
        write(
            "Test Stick",
            json!({"device": "Test Stick", "claim": {"buttons": [1], "axes": [1]}}),
        );
        dir
    }

    fn module(dir: &Path, vjoy: &Arc<FakeVJoy>, xbox: &Arc<FakeXbox>) -> (OutputModule, VJoyOut) {
        let out = VJoyOut::new(vjoy.clone());
        let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
        let module = OutputModule::new(
            Arc::new(out.clone()),
            Arc::new(XboxOut::new(xbox.clone())),
            clock,
            dir,
        );
        (module, out)
    }

    #[test]
    fn vjoy_writes_go_through_the_output_module_and_are_kept_in_order() {
        let dir = folder("vjoy");
        let fake = Arc::new(FakeVJoy::new(&[1]));
        let (mut module, out) = module(&dir, &fake, &Arc::new(FakeXbox::new()));
        assert!(
            !module.write_vjoy(1, VJoyWrite::Button(3, true)),
            "not running"
        );
        assert_eq!(module.run_started(RunScope::new()), vec![1]);
        // Opened: every control written at rest first (open, then reset).
        assert_eq!(
            out.read()["1"]["changes"].as_array().unwrap().len(),
            8 + 64 + 2
        );
        out.clear();
        assert!(module.write_vjoy(1, VJoyWrite::Button(3, true)));
        assert!(module.write_vjoy(1, VJoyWrite::Axis(1, 0.5)));
        assert!(module.write_vjoy(1, VJoyWrite::Hat(1, HatDirection::NorthWest)));
        assert!(
            !module.write_vjoy(1, VJoyWrite::Button(4, true)),
            "not claimed"
        );
        assert!(!module.write_vjoy(2, VJoyWrite::Button(1, true)));
        let read = out.read();
        let one = &read["1"];
        assert_eq!(one["owned"], json!(true));
        assert_eq!(one["buttons"], json!([3]));
        assert!((one["axes"]["1"].as_f64().unwrap() - 0.5).abs() < 1e-3);
        assert_eq!(one["hats"]["1"], json!([-1, 1]));
        let kinds: Vec<&str> = one["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["button", "axis", "hat"]);
        module.run_stopped();
        assert_eq!(out.read()["1"]["owned"], json!(false));
        assert_eq!(out.read()["1"]["buttons"], json!([]), "released at rest");
        out.clear();
        assert_eq!(out.read()["1"]["changes"], json!([]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_go_through_the_input_and_output_modules() {
        let dir = folder("reads");
        let fake = Arc::new(FakeVJoy::new(&[1]));
        let (mut module, _) = module(&dir, &fake, &Arc::new(FakeXbox::new()));
        let modules = InputModules::new();
        let stick = guid_text(&gremlin_drivers::fakes::stick_guid());
        modules.reload(
            &dir,
            &GateSources {
                sticks: vec![gremlin_core::modules::ConnectedDevice {
                    guid: stick.clone(),
                    name: "Test Stick".into(),
                }],
                ..GateSources::default()
            },
            None,
        );
        let table = InputStateTable::new();
        // The axis has moved (had a value), so it is not read from the driver.
        modules.calibrate(&stick, 1, 0);
        for (t, n, v) in [
            (InputType::JoystickButton, 1, InputValue::Button(true)),
            (InputType::JoystickButton, 2, InputValue::Button(true)),
            (InputType::JoystickAxis, 1, InputValue::Axis(0.5)),
        ] {
            table.set(&gremlin_core::event::Event::new(
                t,
                InputId::Index(n),
                &stick,
                v,
            ));
        }
        let inputs = AppInputs {
            table,
            modules,
            output: module.clone(),
            devices: Arc::new(|_| false),
            osc: None,
        };
        assert!(inputs.button_pressed(&stick, &ControlId::Index(1)));
        assert!(
            !inputs.button_pressed(&stick, &ControlId::Index(2)),
            "unclaimed: neutral"
        );
        assert_eq!(inputs.axis_value(&stick, &ControlId::Index(1)), 0.5);
        module.run_started(RunScope::new());
        module.write_vjoy(1, VJoyWrite::Axis(1, 0.25));
        let InputValue::Axis(v) = inputs.vjoy_value(1, InputType::JoystickAxis, 1) else {
            panic!("not an axis");
        };
        assert!((v - 0.25).abs() < 1e-3);
        fake.reset();
        assert_eq!(
            inputs.vjoy_value(1, InputType::JoystickAxis, 1),
            InputValue::Axis(0.0)
        );
        module.run_stopped();
        assert_eq!(
            inputs.vjoy_value(1, InputType::JoystickButton, 1),
            InputValue::Button(false),
            "not held"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_axis_by_its_place_in_the_axis_list_is_found_on_the_held_device() {
        let dir = folder("axis-at");
        let fake = Arc::new(FakeVJoy::new(&[1]));
        let (module, out) = module(&dir, &fake, &Arc::new(FakeXbox::new()));
        assert_eq!(out.axis_at(1, 1), Some(1));
        assert_eq!(out.axis_at(1, 8), Some(8));
        assert_eq!(out.axis_at(1, 9), None, "the fake has eight axes");
        assert_eq!(out.axis_at(1, 0), None, "places count from 1");
        assert_eq!(out.axis_at(2, 1), None, "no such device");
        // The module opens the device only for a claimed axis (vJoy 1 claims axis 1).
        module.run_started(RunScope::new());
        assert_eq!(module.linear_axis_id(1, 1), Some(1));
        assert_eq!(module.linear_axis_id(1, 9), None);
        module.run_stopped();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_axis_that_has_not_moved_is_read_from_the_driver_once() {
        let dir = folder("first-read");
        let (module, _) = module(
            &dir,
            &Arc::new(FakeVJoy::new(&[1])),
            &Arc::new(FakeXbox::new()),
        );
        let modules = InputModules::new();
        let stick = guid_text(&gremlin_drivers::fakes::stick_guid());
        let sources = GateSources {
            sticks: vec![gremlin_core::modules::ConnectedDevice {
                guid: stick.clone(),
                name: "Test Stick".into(),
            }],
            ..GateSources::default()
        };
        modules.reload(&dir, &sources, None);
        let table = InputStateTable::new();
        let inputs = AppInputs {
            table: table.clone(),
            modules: modules.clone(),
            output: module,
            devices: Arc::new(|_| false),
            osc: None,
        };
        // Axis 1 is claimed; it has not moved, so the driver's 0 is read once (centre).
        assert!(!modules.axis_seen(&stick, 1));
        assert_eq!(inputs.axis_value(&stick, &ControlId::Index(1)), 0.0);
        assert!(modules.axis_seen(&stick, 1));
        assert!(
            !table.device_connected(&stick),
            "reading the driver does not make a device connected"
        );
        // A later value is kept: the driver is not read again.
        table.set(&gremlin_core::event::Event::new(
            InputType::JoystickAxis,
            InputId::Index(1),
            &stick,
            InputValue::Axis(0.75),
        ));
        assert_eq!(inputs.axis_value(&stick, &ControlId::Index(1)), 0.75);
        // An axis nothing claims is neutral and not read.
        assert_eq!(inputs.axis_value(&stick, &ControlId::Index(2)), 0.0);
        assert!(!modules.axis_seen(&stick, 2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_device_is_connected_when_the_device_list_has_it_not_when_the_table_does() {
        let dir = folder("connected");
        let (module, _) = module(
            &dir,
            &Arc::new(FakeVJoy::new(&[1])),
            &Arc::new(FakeXbox::new()),
        );
        let stick = guid_text(&gremlin_drivers::fakes::stick_guid());
        let table = InputStateTable::new();
        let listed = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let on_list = Arc::clone(&listed);
        let wanted = stick.clone();
        let inputs = AppInputs {
            table: table.clone(),
            modules: InputModules::new(),
            output: module,
            devices: Arc::new(move |guid| {
                guid == wanted && on_list.load(std::sync::atomic::Ordering::SeqCst)
            }),
            osc: None,
        };
        // Listed, though no input of it was ever seen (`dill.device_exists`).
        assert!(!table.device_connected(&stick));
        assert!(inputs.device_connected(&stick));
        assert!(!inputs.device_connected("some-other-device"));
        // Unplugged: gone from the list, though the table still saw its inputs.
        table.set(&gremlin_core::event::Event::new(
            InputType::JoystickButton,
            InputId::Index(1),
            &stick,
            InputValue::Button(true),
        ));
        listed.store(false, std::sync::atomic::Ordering::SeqCst);
        assert!(table.device_connected(&stick));
        assert!(!inputs.device_connected(&stick));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn xbox_targets_reach_the_pad_through_the_output_module() {
        let dir = folder("xbox");
        let xbox = Arc::new(FakeXbox::new());
        let (mut module, _) = module(&dir, &Arc::new(FakeVJoy::new(&[1])), &xbox);
        let out = XboxOut::new(xbox.clone());
        module.run_started(RunScope::new());
        assert!(module.write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
        assert!(module.write_xbox(1, XboxTarget::LeftStickX, XboxValue::Axis(1.0)));
        assert!(module.write_xbox(1, XboxTarget::LeftTrigger, XboxValue::Axis(1.0)));
        assert!(module.write_xbox(1, XboxTarget::Dpad, XboxValue::Hat(HatDirection::NorthEast)));
        assert!(
            !module.write_xbox(2, XboxTarget::A, XboxValue::Button(true)),
            "pad 2 is off"
        );
        let pad = &out.read()["1"];
        assert_eq!(
            pad["wButtons"],
            json!(0x1000 | xbox_pad::DPAD_UP | xbox_pad::DPAD_RIGHT)
        );
        assert_eq!(pad["sThumbLX"], json!(32767));
        assert_eq!(pad["bLeftTrigger"], json!(255));
        module.run_stopped();
        assert_eq!(out.read(), json!({}), "unplugged at Stop");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 03 S142 fix 1, S161: the output module unplugs one pad through the bus's own unplug,
    /// and the other pads stay in. Fails on the old code: `XboxOut` had no `remove`.
    #[test]
    fn xbox_out_remove_unplugs_one_pad() {
        let out = XboxOut::new(Arc::new(FakeXbox::new()));
        out.apply(1, XboxTarget::A, XboxValue::Button(true))
            .unwrap();
        out.apply(2, XboxTarget::A, XboxValue::Button(true))
            .unwrap();
        assert_eq!(out.plugged(), vec![1, 2]);
        out.remove(2);
        assert_eq!(out.plugged(), vec![1], "only pad 2 is unplugged");
        assert!(out.read().get("2").is_none(), "pad 2 keeps no report");
        out.remove(3);
        assert_eq!(out.plugged(), vec![1], "a pad not in: nothing");
    }

    #[test]
    fn stop_rests_every_control_through_the_recorded_write_path() {
        let dir = folder("rest");
        let fake = Arc::new(FakeVJoy::new(&[1]));
        let (mut module, out) = module(&dir, &fake, &Arc::new(FakeXbox::new()));
        module.run_started(RunScope::new());
        assert!(module.write_vjoy(1, VJoyWrite::Button(3, true)));
        out.clear();
        module.run_stopped();
        let changes = out.read()["1"]["changes"].as_array().unwrap().clone();
        let buttons = fake.button_count(1) as usize;
        let hats = fake.state(1).unwrap().hats.len();
        let axes = fake.state(1).unwrap().axes.len();
        assert_eq!(changes.len(), buttons + hats + axes);
        assert_eq!(
            changes[0],
            json!({"kind": "button", "id": 1, "value": false})
        );
        assert_eq!(
            changes[buttons],
            json!({"kind": "hat", "id": 1, "value": [0, 0]})
        );
        assert_eq!(
            changes[buttons + hats],
            json!({"kind": "axis", "id": 1, "value": 0.0})
        );
        assert_eq!(out.read()["1"]["owned"], json!(false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_fake_send_function_remembers_keys_and_the_hook_queue_hears_them() {
        use gremlin_os_win::sendinput::key_input;
        let sent = Sent::default();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hear = Arc::clone(&heard);
        let send = fake_key_send(sent.clone(), Arc::new(move |event| lock(&hear).push(event)));
        let key = Key {
            scan_code: 0x1DE,
            extended: true,
            virtual_code: 0x41,
        };
        assert_eq!(send(&[key_input(key, true), key_input(key, false)]), 2);
        assert_eq!(
            sent.keys(),
            json!([
                {"scan_code": 0x1DE, "extended": true, "pressed": true},
                {"scan_code": 0x1DE, "extended": true, "pressed": false},
            ]),
            "remembered as sent"
        );
        // As the hook hears it: the scan code cut to a byte, injected, and not marked own
        // (`test_api._install_input`).
        let events = lock(&heard).clone();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].scan_code, 0xDE);
        assert!(events[0].is_extended && events[0].is_pressed && events[0].is_injected);
        assert!(!events[0].is_own && !events[1].is_pressed);
    }

    #[test]
    fn keys_and_mouse_are_remembered() {
        let mut sent = Sent::default();
        sent.send_key(
            Key {
                scan_code: 30,
                extended: false,
                virtual_code: 0,
            },
            true,
        );
        sent.button(MouseButton::Forward, true);
        sent.wheel(1);
        assert_eq!(
            sent.keys(),
            json!([{"scan_code": 30, "extended": false, "pressed": true}])
        );
        assert_eq!(sent.mouse()[0]["data"], json!(2));
        assert_eq!(sent.mouse()[1]["data"], json!(-120));
        sent.clear();
        assert_eq!(sent.keys(), json!([]));
    }
    /// `outputs.recent`'s ring (13 S68): nothing is kept until it is switched on, it keeps the
    /// last `RECENT_LIMIT` entries with numbers that go on, `after` and `dropped` tell what
    /// fell out unread, and a kind filter narrows without losing its place. The mouse sender
    /// keeps what it forwards. Fails on the old code: there is no ring.
    #[test]
    fn the_recent_outputs_ring_is_off_until_asked_and_bounded() {
        let ring = RecentOutputs::default();
        ring.note("vjoy", || json!({"id": 1}));
        assert!(!ring.is_on());
        assert!(ring.enable(), "the first ask switches it on");
        assert!(!ring.enable());
        assert_eq!(
            ring.read(None, 10, &[])["entries"],
            json!([]),
            "nothing before"
        );
        for n in 0..(RECENT_LIMIT + 20) {
            ring.note(
                if n % 2 == 0 { "vjoy" } else { "keyboard" },
                || json!({"n": n}),
            );
        }
        let all = ring.read(None, 1000, &[]);
        let entries = all["entries"].as_array().unwrap();
        assert_eq!(entries.len(), RECENT_LIMIT);
        assert_eq!(entries[0]["seq"], json!(21), "the oldest 20 fell out");
        assert_eq!(all["next"], json!(RECENT_LIMIT + 20));
        let late = ring.read(Some(5), 1000, &[]);
        assert_eq!(late["dropped"], json!(15), "entries 6..=20 were never read");
        let page = ring.read(Some(100), 3, &["keyboard".to_owned()]);
        let seqs: Vec<u64> = page["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["seq"].as_u64().unwrap())
            .collect();
        assert!(seqs.iter().all(|s| s % 2 == 0), "kind filter: {seqs:?}");
        assert_eq!(page["dropped"], json!(0));
        ring.clear();
        assert_eq!(ring.read(Some(0), 10, &[])["entries"], json!([]));

        let mut mouse = RecordedMouse::new(Box::new(Sent::default()), ring.clone());
        mouse.button(MouseButton::Left, true);
        mouse.motion(3, -2);
        let seen = ring.read(None, 10, &["mouse".to_owned()]);
        assert_eq!(
            seen["entries"].as_array().unwrap().len(),
            2,
            "no `after`: everything kept"
        );
        mouse.wheel(1);
        let seen = ring.read(
            Some(all["next"].as_u64().unwrap()),
            10,
            &["mouse".to_owned()],
        );
        assert_eq!(seen["entries"].as_array().unwrap().len(), 3);
        assert_eq!(seen["entries"][0]["button"], json!("Left"));
    }
}
