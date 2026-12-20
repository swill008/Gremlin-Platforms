// SPDX-License-Identifier: GPL-3.0-only

//! Test-mode drivers (Python `gremlin/test_api.py`): a joystick source with one
//! "Test Stick", vJoy devices and Xbox pads that remember what the program sent.
//! No DLL, no thread.

use core::ffi::c_char;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use gremlin_core::sync::lock;
use gremlin_core::{GremlinError, Result};

use crate::abi::{AxisMap, DeviceSummary, Guid, JoystickInputData, XusbReport};
use crate::events::{DriverEvent, EventQueue, INPUT_AXIS, INPUT_BUTTON, INPUT_HAT};
use crate::hat::HatDirection;
use crate::source::JoystickSource;
use crate::vjoy_output::{
    axis_raw, axis_usage, error_text, VJoyDeviceState, VJoyOutput, AXIS_COUNT,
};
use crate::xbox_output::{check_pad_id, XboxOutput};

/// The fake stick's name.
pub const STICK_NAME: &str = "Test Stick";
/// The fake vJoy devices' name.
pub const VJOY_NAME: &str = "vJoy Device";
/// Every fake vJoy axis runs 0..=this.
pub const VJOY_AXIS_MAX: i32 = 32767;
/// Hats on the stick and on each fake vJoy device.
pub const HATS: u32 = 2;

/// A fake device's GUID (Python `_guid`): the stick is seed 1, vJoy N is 0x100 + N.
pub fn test_guid(seed: u32, is_virtual: bool) -> Guid {
    Guid {
        data1: 0x7E57_0000 + seed,
        data2: (seed & 0xFFFF) as u16,
        data3: 0x7E57,
        data4: [
            0x7E,
            0x57,
            u8::from(is_virtual),
            0,
            0,
            0,
            0,
            (seed & 0xFF) as u8,
        ],
    }
}

/// The GUID of the fake stick.
pub fn stick_guid() -> Guid {
    test_guid(1, false)
}

/// The GUID of fake vJoy device `vjoy_id`.
pub fn vjoy_guid(vjoy_id: u32) -> Guid {
    test_guid(0x100 + vjoy_id, true)
}

/// Buttons on fake vJoy device number `position` (0-based): 64, then 8 fewer each.
fn vjoy_buttons(position: usize) -> u32 {
    64u32.saturating_sub(8 * u32::try_from(position).unwrap_or(u32::MAX / 8))
}

/// The default devices for `vjoy_ids` (sorted, no repeats): `VJoySpec::default_at` by position.
fn default_specs(vjoy_ids: &[u32]) -> Vec<VJoySpec> {
    let mut ids = vjoy_ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    ids.iter()
        .enumerate()
        .map(|(position, &id)| VJoySpec::default_at(id, position))
        .collect()
}

/// Python `_summary`.
fn summary(
    name: &str,
    guid: Guid,
    is_virtual: bool,
    joystick_id: u32,
    buttons: u32,
) -> DeviceSummary {
    let axes = if is_virtual { 8 } else { 6 };
    summary_with(name, guid, is_virtual, joystick_id, buttons, axes, HATS)
}

/// [`summary`] with the axis and hat counts given (`test mode` vJoy devices, 13 S114).
fn summary_with(
    name: &str,
    guid: Guid,
    is_virtual: bool,
    joystick_id: u32,
    buttons: u32,
    axes: u32,
    hats: u32,
) -> DeviceSummary {
    let mut text = [0 as c_char; 260];
    for (slot, byte) in text.iter_mut().zip(name.bytes().take(259)) {
        *slot = byte as c_char;
    }
    // Linear index to DirectInput axis: vJoy has all 8; the stick X, Y, Z, RZ, SL0, SL1.
    let layout: [(u32, u32); 8] = if is_virtual {
        [
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 7),
            (8, 8),
        ]
    } else {
        [
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 6),
            (5, 7),
            (6, 8),
            (7, 0),
            (8, 0),
        ]
    };
    DeviceSummary {
        device_guid: guid,
        vendor_id: if is_virtual { 0x1234 } else { 0x7E57 },
        product_id: if is_virtual { 0xBEAD } else { 0x0001 },
        joystick_id,
        name: text,
        axis_count: axes,
        button_count: buttons,
        hat_count: hats,
        axis_map: layout.map(|(linear_index, axis_index)| AxisMap {
            linear_index,
            axis_index,
        }),
    }
}

/// dill's raw axis value for `value` in -1..1 (Python test mode `_raw_value`).
pub fn stick_axis_raw(value: f64) -> i32 {
    let value = value.clamp(-1.0, 1.0);
    let raw = if value >= 0.0 {
        value * 32767.0
    } else {
        value * 32768.0
    };
    // In -32768..=32767 after the clamp.
    raw.round_ties_even() as i32
}

/// One fake vJoy device (13 S114): its id and how many axes, buttons and hats it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VJoySpec {
    pub id: u32,
    pub axes: u32,
    pub buttons: u32,
    pub hats: u32,
}

impl VJoySpec {
    /// The default device at 0-based `position`: 8 axes, 64 buttons (8 fewer each next one), 2 hats.
    pub fn default_at(id: u32, position: usize) -> Self {
        Self {
            id,
            axes: AXIS_COUNT,
            buttons: vjoy_buttons(position),
            hats: HATS,
        }
    }

    /// `id:axes:buttons:hats` for each device, comma separated (`GREMLIN_TEST_VJOYS`, 13 S114).
    /// Ids 1-16 and not repeated, axes 0-8, buttons 0-128, hats 0-4.
    pub fn parse_list(text: &str) -> std::result::Result<Vec<Self>, String> {
        let mut specs: Vec<Self> = Vec::new();
        for item in text.split(',').map(str::trim).filter(|i| !i.is_empty()) {
            let parts: Vec<&str> = item.split(':').map(str::trim).collect();
            let [id, axes, buttons, hats] = parts[..] else {
                return Err(format!("'{item}' is not id:axes:buttons:hats"));
            };
            let number = |t: &str, name: &str| {
                t.parse::<u32>()
                    .map_err(|_| format!("'{item}': {name} '{t}' is not a number"))
            };
            let spec = Self {
                id: number(id, "id")?,
                axes: number(axes, "axes")?,
                buttons: number(buttons, "buttons")?,
                hats: number(hats, "hats")?,
            };
            spec.check()?;
            if specs.iter().any(|other| other.id == spec.id) {
                return Err(format!("vJoy {} is listed twice", spec.id));
            }
            specs.push(spec);
        }
        if specs.is_empty() {
            return Err("no vJoy device listed".to_string());
        }
        specs.sort_by_key(|spec| spec.id);
        Ok(specs)
    }

    /// The ranges `parse_list` keeps to.
    pub fn check(&self) -> std::result::Result<(), String> {
        if !(1..=16).contains(&self.id) {
            return Err(format!("vJoy id {} is outside 1-16", self.id));
        }
        if self.axes > 8 || self.buttons > 128 || self.hats > 4 {
            return Err(format!(
                "vJoy {}: axes 0-8, buttons 0-128 and hats 0-4 are the limits",
                self.id
            ));
        }
        Ok(())
    }
}

/// dill with one "Test Stick" and, when asked, the fake vJoy devices (Python `FakeDill`).
/// Its `send_*` calls are what `test.send_input` sends.
#[derive(Debug)]
pub struct FakeJoystickSource {
    /// The driver's list; `plug` / `unplug` change it (13 S47).
    devices: Mutex<Vec<DeviceSummary>>,
    queue: Mutex<Option<EventQueue>>,
    /// What `axis_raw` reads: (device, axis) to raw value (`set_axis_raw`).
    axes: Mutex<HashMap<(Guid, u32), i32>>,
}

impl Default for FakeJoystickSource {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeJoystickSource {
    /// The stick only.
    pub fn new() -> Self {
        Self::with_vjoy(&[])
    }

    /// The stick, then a "vJoy Device" per id in `vjoy_ids` (sorted).
    pub fn with_vjoy(vjoy_ids: &[u32]) -> Self {
        Self::with_vjoy_specs(&default_specs(vjoy_ids))
    }

    /// The stick, then a "vJoy Device" for each of `specs` (sorted by id) with its own
    /// axis, button and hat counts (13 S114).
    pub fn with_vjoy_specs(specs: &[VJoySpec]) -> Self {
        let mut specs = specs.to_vec();
        specs.sort_by_key(|spec| spec.id);
        specs.dedup_by_key(|spec| spec.id);
        let mut devices = vec![summary(STICK_NAME, stick_guid(), false, 0, 64)];
        for (position, spec) in specs.iter().enumerate() {
            let joystick_id = u32::try_from(position).unwrap_or(u32::MAX - 1) + 1;
            devices.push(summary_with(
                VJOY_NAME,
                vjoy_guid(spec.id),
                true,
                joystick_id,
                spec.buttons,
                spec.axes,
                spec.hats,
            ));
        }
        Self {
            devices: Mutex::new(devices),
            queue: Mutex::new(None),
            axes: Mutex::new(HashMap::new()),
        }
    }

    /// What the driver now reads for the axis (a poll; no input event is sent).
    pub fn set_axis_raw(&self, guid: Guid, axis: u32, raw: i32) {
        lock(&self.axes).insert((guid, axis), raw);
    }

    /// `test.plug` (13 S47): a stick of `axes` (DirectInput axes 1..=axes), `buttons` and
    /// `hats` with GUID seed `seed` joins the list and its "connected" event is sent.
    pub fn plug(&self, name: &str, seed: u32, axes: u32, buttons: u32, hats: u32) -> Guid {
        let guid = test_guid(seed, false);
        let mut device = {
            let devices = lock(&self.devices);
            summary(
                name,
                guid,
                false,
                u32::try_from(devices.len()).unwrap_or(u32::MAX),
                buttons,
            )
        };
        for (i, slot) in device.axis_map.iter_mut().enumerate() {
            let linear = u32::try_from(i).unwrap_or(0) + 1;
            slot.linear_index = linear;
            slot.axis_index = if linear <= axes { linear } else { 0 };
        }
        device.axis_count = axes;
        device.hat_count = hats;
        lock(&self.devices).push(device);
        self.push(DriverEvent::DeviceChange(
            Box::new(device),
            crate::events::DEVICE_CONNECTED,
        ));
        guid
    }

    /// `test.unplug` (13 S47): the device leaves the list and its "disconnected" event is
    /// sent; false when it isn't listed.
    pub fn unplug(&self, guid: Guid) -> bool {
        let gone = {
            let mut devices = lock(&self.devices);
            let at = devices.iter().position(|d| d.device_guid == guid);
            at.map(|i| devices.remove(i))
        };
        match gone {
            Some(device) => {
                self.push(DriverEvent::DeviceChange(
                    Box::new(device),
                    crate::events::DEVICE_DISCONNECTED,
                ));
                true
            }
            None => false,
        }
    }

    /// One raw event as dill sends it; false when not started or the queue is full.
    pub fn deliver(&self, guid: Guid, input_type: u8, index: u8, value: i32) -> bool {
        self.push(DriverEvent::Input(JoystickInputData {
            device_guid: guid,
            input_type,
            input_index: index,
            value,
        }))
    }

    /// Axis `index` at `value` in -1..1.
    pub fn send_axis(&self, guid: Guid, index: u8, value: f64) -> bool {
        self.deliver(guid, INPUT_AXIS, index, stick_axis_raw(value))
    }

    pub fn send_button(&self, guid: Guid, index: u8, pressed: bool) -> bool {
        self.deliver(guid, INPUT_BUTTON, index, i32::from(pressed))
    }

    pub fn send_hat(&self, guid: Guid, index: u8, direction: HatDirection) -> bool {
        self.deliver(guid, INPUT_HAT, index, direction.continuous())
    }

    /// A device-change event for listed device `position`.
    pub fn send_device_change(&self, position: usize, action: u8) -> bool {
        let device = lock(&self.devices).get(position).copied();
        match device {
            Some(device) => self.push(DriverEvent::DeviceChange(Box::new(device), action)),
            None => false,
        }
    }

    fn push(&self, event: DriverEvent) -> bool {
        lock(&self.queue)
            .as_ref()
            .is_some_and(|queue| queue.push(event))
    }
}

impl JoystickSource for FakeJoystickSource {
    fn devices(&self) -> Vec<DeviceSummary> {
        lock(&self.devices).clone()
    }

    fn start(&self, queue: EventQueue) -> Result<()> {
        *lock(&self.queue) = Some(queue);
        Ok(())
    }

    fn stop(&self) {
        *lock(&self.queue) = None;
    }

    fn axis_raw(&self, guid: &Guid, index: u32) -> Option<i32> {
        lock(&self.axes).get(&(*guid, index)).copied()
    }
}

#[derive(Debug, Default)]
struct FakeDevice {
    owned: bool,
    /// Held by another program (vJoy status busy).
    busy: bool,
    /// The driver fails: it can't be opened and refuses every write.
    failing: bool,
    buttons: u32,
    /// Axes and hats the device has (13 S114).
    axis_count: u32,
    hat_count: u32,
    /// Axis number to raw value.
    axes: BTreeMap<u32, i32>,
    pressed: BTreeMap<u32, bool>,
    /// Hat number to continuous value.
    hats: BTreeMap<u32, i32>,
}

impl FakeDevice {
    fn rest(&mut self) {
        let centre = (VJOY_AXIS_MAX + 1) / 2;
        self.axes = (1..=self.axis_count).map(|n| (n, centre)).collect();
        self.pressed.clear();
        self.hats = (1..=self.hat_count).map(|h| (h, -1)).collect();
    }

    fn read(&self) -> VJoyDeviceState {
        let half = f64::from(VJOY_AXIS_MAX) / 2.0;
        VJoyDeviceState {
            owned: self.owned,
            axes: self
                .axes
                .iter()
                .map(|(&n, &raw)| (n, ((f64::from(raw) - half) / half * 1e4).round() / 1e4))
                .collect(),
            buttons: self
                .pressed
                .iter()
                .filter(|(_, &on)| on)
                .map(|(&b, _)| b)
                .collect(),
            hats: self
                .hats
                .iter()
                .map(|(&h, &raw)| (h, HatDirection::from_continuous(raw)))
                .collect(),
        }
    }
}

/// vJoy devices that remember what was set (Python `FakeVJoyDriver` behind `vjoy.VJoy`):
/// 8 axes, 64 buttons on the first device and 8 fewer on each next one, 2 hats.
#[derive(Debug)]
pub struct FakeVJoy {
    devices: Mutex<BTreeMap<u32, FakeDevice>>,
}

impl FakeVJoy {
    pub fn new(vjoy_ids: &[u32]) -> Self {
        Self::with_specs(&default_specs(vjoy_ids))
    }

    /// One device for each of `specs`, with its own axis, button and hat counts (13 S114).
    pub fn with_specs(specs: &[VJoySpec]) -> Self {
        let mut specs = specs.to_vec();
        specs.sort_by_key(|spec| spec.id);
        specs.dedup_by_key(|spec| spec.id);
        let devices = specs
            .iter()
            .map(|spec| {
                let mut device = FakeDevice {
                    buttons: spec.buttons,
                    axis_count: spec.axes,
                    hat_count: spec.hats,
                    ..FakeDevice::default()
                };
                device.rest();
                (spec.id, device)
            })
            .collect();
        Self {
            devices: Mutex::new(devices),
        }
    }

    pub fn ids(&self) -> Vec<u32> {
        lock(&self.devices).keys().copied().collect()
    }

    pub fn button_count(&self, vjoy_id: u32) -> u32 {
        lock(&self.devices).get(&vjoy_id).map_or(0, |d| d.buttons)
    }

    /// Every control at rest (test.reset); ownership stays.
    pub fn reset(&self) {
        lock(&self.devices).values_mut().for_each(FakeDevice::rest);
    }

    /// Another program holds the device: marked busy and not this program's
    /// (`vjoy.held_by_another_program`).
    pub fn held_by_another_program(&self, vjoy_id: u32) -> bool {
        lock(&self.devices)
            .get(&vjoy_id)
            .is_some_and(|device| device.busy && !device.owned)
    }

    /// Marks the device as held by another program (or not): acquiring it fails as busy.
    pub fn set_busy(&self, vjoy_id: u32, busy: bool) {
        if let Some(device) = lock(&self.devices).get_mut(&vjoy_id) {
            device.busy = busy;
        }
    }

    /// Makes the driver fail for the device (or work again): opening it and every write to it
    /// give an error.
    pub fn set_failing(&self, vjoy_id: u32, failing: bool) {
        if let Some(device) = lock(&self.devices).get_mut(&vjoy_id) {
            device.failing = failing;
        }
    }

    /// The raw value last sent to axis `axis`.
    pub fn axis_raw_value(&self, vjoy_id: u32, axis: u32) -> Option<i32> {
        lock(&self.devices).get(&vjoy_id)?.axes.get(&axis).copied()
    }

    /// Every device's state, by id (Python `FakeVJoyDriver.read`).
    pub fn read(&self) -> BTreeMap<u32, VJoyDeviceState> {
        lock(&self.devices)
            .iter()
            .map(|(&id, device)| (id, device.read()))
            .collect()
    }

    fn with_owned<T>(
        &self,
        vjoy_id: u32,
        failure: impl FnOnce() -> String,
        f: impl FnOnce(&mut FakeDevice) -> Option<T>,
    ) -> Result<T> {
        let mut devices = lock(&self.devices);
        devices
            .get_mut(&vjoy_id)
            .filter(|device| device.owned && !device.failing)
            .and_then(f)
            .ok_or_else(|| GremlinError::vjoy(failure()))
    }
}

impl VJoyOutput for FakeVJoy {
    fn acquire(&self, vjoy_id: u32) -> Result<()> {
        let mut devices = lock(&self.devices);
        let Some(device) = devices.get_mut(&vjoy_id) else {
            return Err(GremlinError::vjoy(format!(
                "Requested vJoy device is not available - vid: {vjoy_id}"
            )));
        };
        if device.owned {
            return Err(GremlinError::vjoy_concurrency(format!(
                "vJoy device {vjoy_id} is already acquired by this process"
            )));
        }
        if device.busy {
            return Err(GremlinError::VJoyBusy(format!(
                "vJoy {vjoy_id} is in use by another program"
            )));
        }
        if device.failing {
            return Err(GremlinError::vjoy(format!(
                "Failed to acquire the vJoy device - vid: {vjoy_id}"
            )));
        }
        device.owned = true;
        device.rest();
        Ok(())
    }

    fn relinquish(&self, vjoy_id: u32) {
        if let Some(device) = lock(&self.devices).get_mut(&vjoy_id) {
            if device.owned {
                device.rest();
            }
            device.owned = false;
        }
    }

    fn set_axis(&self, vjoy_id: u32, axis: u32, value: f64) -> Result<()> {
        let value = value.clamp(-1.0, 1.0);
        self.with_owned(
            vjoy_id,
            || {
                format!(
                    "Failed setting axis value - {}",
                    error_text(vjoy_id, axis_usage(axis), value)
                )
            },
            |device| {
                let slot = device.axes.get_mut(&axis)?;
                *slot = axis_raw(value, VJOY_AXIS_MAX);
                Some(())
            },
        )
    }

    fn set_button(&self, vjoy_id: u32, button: u32, pressed: bool) -> Result<()> {
        self.with_owned(
            vjoy_id,
            || {
                format!(
                    "Failed setting button value - {}",
                    error_text(vjoy_id, button, pressed)
                )
            },
            |device| {
                (1..=device.buttons).contains(&button).then(|| {
                    device.pressed.insert(button, pressed);
                })
            },
        )
    }

    fn set_hat(&self, vjoy_id: u32, hat: u32, direction: HatDirection) -> Result<()> {
        self.with_owned(
            vjoy_id,
            || {
                format!(
                    "Failed to set hat direction - {}",
                    error_text(vjoy_id, hat, format!("{direction:?}"))
                )
            },
            |device| {
                let slot = device.hats.get_mut(&hat)?;
                *slot = direction.continuous();
                Some(())
            },
        )
    }

    fn state(&self, vjoy_id: u32) -> Option<VJoyDeviceState> {
        lock(&self.devices).get(&vjoy_id).map(FakeDevice::read)
    }
}

#[derive(Debug, Default)]
struct FakeBus {
    next_target: u32,
    /// Pad id to target handle.
    pads: BTreeMap<u32, u32>,
    /// Target handle to slot (1-based; the XInput user index is slot - 1).
    slots: BTreeMap<u32, u32>,
    /// Slot to last report.
    reports: BTreeMap<u32, XusbReport>,
}

/// The ViGEm bus is there, pads plug in, reports are kept (Python `FakeViGEm`).
#[derive(Debug)]
pub struct FakeXbox {
    bus: Mutex<FakeBus>,
}

impl Default for FakeXbox {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeXbox {
    pub fn new() -> Self {
        Self {
            bus: Mutex::new(FakeBus {
                next_target: 0x100,
                ..FakeBus::default()
            }),
        }
    }

    /// Every plugged-in pad's report at rest (test.reset).
    pub fn reset(&self) {
        lock(&self.bus)
            .reports
            .values_mut()
            .for_each(|report| *report = XusbReport::default());
    }

    /// Slot to last report, for every plugged-in pad (Python `FakeViGEm.read`).
    pub fn read(&self) -> BTreeMap<u32, XusbReport> {
        lock(&self.bus).reports.clone()
    }

    fn slot_of(bus: &FakeBus, pad_id: u32) -> Option<u32> {
        bus.slots.get(bus.pads.get(&pad_id)?).copied()
    }
}

impl XboxOutput for FakeXbox {
    fn available(&self) -> bool {
        true
    }

    fn add_pad(&self, pad_id: u32) -> Result<()> {
        check_pad_id(pad_id)?;
        let mut bus = lock(&self.bus);
        if bus.pads.contains_key(&pad_id) {
            return Ok(());
        }
        bus.next_target += 1;
        let target = bus.next_target;
        // The lowest free slot (Python takes len(slots) + 1, which repeats a slot after an
        // unplug).
        let slot = (1..).find(|s| !bus.reports.contains_key(s)).unwrap_or(1);
        bus.pads.insert(pad_id, target);
        bus.slots.insert(target, slot);
        bus.reports.insert(slot, XusbReport::default());
        Ok(())
    }

    fn remove_pad(&self, pad_id: u32) {
        let mut bus = lock(&self.bus);
        if let Some(target) = bus.pads.remove(&pad_id) {
            if let Some(slot) = bus.slots.remove(&target) {
                bus.reports.remove(&slot);
            }
        }
    }

    fn update(&self, pad_id: u32, report: XusbReport) -> Result<()> {
        self.add_pad(pad_id)?;
        let mut bus = lock(&self.bus);
        if let Some(slot) = Self::slot_of(&bus, pad_id) {
            bus.reports.insert(slot, report);
        }
        Ok(())
    }

    fn report(&self, pad_id: u32) -> Option<XusbReport> {
        let bus = lock(&self.bus);
        let slot = Self::slot_of(&bus, pad_id)?;
        bus.reports.get(&slot).copied()
    }

    fn user_index(&self, pad_id: u32) -> Option<u32> {
        Self::slot_of(&lock(&self.bus), pad_id).map(|slot| slot - 1)
    }
}

#[cfg(test)]
mod tests {
    use core::ffi::CStr;
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;
    use crate::events::{event_queue, DEVICE_CONNECTED};

    fn name(device: &DeviceSummary) -> String {
        // SAFETY: `summary` writes a NUL within the 260 characters.
        unsafe { CStr::from_ptr(device.name.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn stick_matches_test_api() {
        let source = FakeJoystickSource::new();
        let devices = source.devices();
        assert_eq!(devices.len(), 1);
        let stick = &devices[0];
        assert_eq!(name(stick), STICK_NAME);
        assert_eq!(stick.device_guid, stick_guid());
        assert_eq!(stick.device_guid.data1, 0x7E57_0001);
        assert_eq!(stick.device_guid.data4, [0x7E, 0x57, 0, 0, 0, 0, 0, 1]);
        assert_eq!((stick.vendor_id, stick.product_id), (0x7E57, 0x0001));
        assert_eq!(
            (stick.axis_count, stick.button_count, stick.hat_count),
            (6, 64, 2)
        );
        let axes: Vec<u32> = stick
            .axis_map
            .iter()
            .take(stick.axis_count as usize)
            .map(|m| m.axis_index)
            .collect();
        assert_eq!(axes, [1, 2, 3, 6, 7, 8]);
    }

    #[test]
    fn vjoy_devices_follow_the_stick() {
        let devices = FakeJoystickSource::with_vjoy(&[2, 1]).devices();
        assert_eq!(devices.len(), 3);
        assert_eq!(name(&devices[1]), VJOY_NAME);
        assert_eq!(devices[1].device_guid, vjoy_guid(1));
        assert_eq!(devices[1].device_guid.data4[2], 1);
        assert_eq!((devices[1].joystick_id, devices[1].button_count), (1, 64));
        assert_eq!((devices[2].joystick_id, devices[2].button_count), (2, 56));
        assert_eq!(devices[2].axis_count, 8);
        assert_eq!(devices[2].axis_map[7].axis_index, 8);
    }

    #[test]
    fn sent_input_arrives_in_order_only_while_started() {
        let source = FakeJoystickSource::new();
        let guid = stick_guid();
        assert!(!source.send_button(guid, 1, true), "not started yet");

        let (queue, receiver) = event_queue(16);
        source.start(queue).unwrap();
        assert!(source.send_axis(guid, 1, -1.0));
        assert!(source.send_axis(guid, 2, 0.5));
        assert!(source.send_button(guid, 3, true));
        assert!(source.send_hat(guid, 1, HatDirection::NorthEast));
        assert!(source.send_device_change(0, DEVICE_CONNECTED));
        source.stop();
        assert!(!source.send_button(guid, 3, false), "stopped");

        let mut got = Vec::new();
        while let Some(event) = receiver.recv_timeout(Duration::from_millis(10)) {
            got.push(event);
        }
        let inputs: Vec<(u8, u8, i32)> = got
            .iter()
            .filter_map(|e| match e {
                DriverEvent::Input(d) => Some((d.input_type, d.input_index, d.value)),
                DriverEvent::DeviceChange(..) | DriverEvent::Wake => None,
            })
            .collect();
        assert_eq!(
            inputs,
            [
                (INPUT_AXIS, 1, -32768),
                (INPUT_AXIS, 2, 16384),
                (INPUT_BUTTON, 3, 1),
                (INPUT_HAT, 1, 4500),
            ]
        );
        assert!(matches!(
            got.last(),
            Some(DriverEvent::DeviceChange(_, DEVICE_CONNECTED))
        ));
    }

    #[test]
    fn stick_axis_raw_matches_python_rounding() {
        assert_eq!(stick_axis_raw(1.0), 32767);
        assert_eq!(stick_axis_raw(-1.0), -32768);
        assert_eq!(stick_axis_raw(0.0), 0);
        // Python round() is half-to-even: 0.5 * 32767 = 16383.5 -> 16384.
        assert_eq!(stick_axis_raw(0.5), 16384);
        assert_eq!(stick_axis_raw(3.0), 32767);
    }

    #[test]
    fn vjoy_rest_state_and_counts() {
        let vjoy = FakeVJoy::new(&[1, 2]);
        assert_eq!(vjoy.ids(), [1, 2]);
        assert_eq!((vjoy.button_count(1), vjoy.button_count(2)), (64, 56));
        let state = vjoy.state(1).unwrap();
        assert!(!state.owned);
        assert_eq!(state.axes.len(), 8);
        assert!(state.axes.values().all(|&v| v == 0.0));
        assert!(state.buttons.is_empty());
        assert_eq!(state.hats.len(), 2);
        assert!(vjoy.state(3).is_none());
    }

    #[test]
    fn vjoy_writes_need_ownership() {
        let vjoy = FakeVJoy::new(&[1]);
        assert!(matches!(
            vjoy.set_axis(1, 1, 0.5),
            Err(GremlinError::VJoy(_))
        ));
        assert!(matches!(
            vjoy.set_button(1, 1, true),
            Err(GremlinError::VJoy(_))
        ));
        assert!(matches!(
            vjoy.set_hat(1, 1, HatDirection::North),
            Err(GremlinError::VJoy(_))
        ));
        assert!(matches!(vjoy.acquire(9), Err(GremlinError::VJoy(_))));
    }

    #[test]
    fn vjoy_acquire_set_read_relinquish() {
        let vjoy = FakeVJoy::new(&[1]);
        vjoy.acquire(1).unwrap();
        assert!(matches!(
            vjoy.acquire(1),
            Err(GremlinError::VJoyConcurrency(_))
        ));

        vjoy.set_axis(1, 1, -1.0).unwrap();
        vjoy.set_axis(1, 2, 1.0).unwrap();
        vjoy.set_axis(1, 3, 0.5).unwrap();
        vjoy.set_axis(1, 4, 7.0).unwrap();
        vjoy.set_button(1, 64, true).unwrap();
        vjoy.set_button(1, 2, true).unwrap();
        vjoy.set_button(1, 2, false).unwrap();
        vjoy.set_hat(1, 2, HatDirection::SouthWest).unwrap();
        assert!(vjoy.set_axis(1, 9, 0.0).is_err());
        assert!(vjoy.set_button(1, 65, true).is_err());
        assert!(vjoy.set_hat(1, 3, HatDirection::North).is_err());

        assert_eq!(vjoy.axis_raw_value(1, 1), Some(0));
        assert_eq!(vjoy.axis_raw_value(1, 2), Some(32767));
        assert_eq!(vjoy.axis_raw_value(1, 3), Some(24575));
        let state = vjoy.state(1).unwrap();
        assert!(state.owned);
        assert_eq!(state.axes[&1], -1.0);
        assert_eq!(state.axes[&2], 1.0);
        assert_eq!(state.axes[&3], 0.5);
        assert_eq!(state.axes[&4], 1.0);
        assert_eq!(state.buttons.iter().copied().collect::<Vec<_>>(), [64]);
        assert_eq!(state.hats[&1], HatDirection::Center);
        assert_eq!(state.hats[&2], HatDirection::SouthWest);
        assert_eq!(vjoy.read()[&1], state);

        vjoy.relinquish(1);
        let state = vjoy.state(1).unwrap();
        assert!(!state.owned);
        assert!(state.buttons.is_empty());
        assert!(state.axes.values().all(|&v| v == 0.0));
    }

    /// G6: busy and not this program's is "held by another program"; the program's own
    /// hold is not. Fails on old code: there was no such question to ask the driver.
    #[test]
    fn a_vjoy_is_held_by_another_program_only_while_busy_and_not_owned() {
        let vjoy = FakeVJoy::new(&[1]);
        assert!(!vjoy.held_by_another_program(1));
        vjoy.set_busy(1, true);
        assert!(vjoy.held_by_another_program(1));
        assert!(!vjoy.held_by_another_program(2));
        vjoy.set_busy(1, false);
        vjoy.acquire(1).unwrap();
        vjoy.set_busy(1, true);
        assert!(!vjoy.held_by_another_program(1));
    }

    #[test]
    fn vjoy_busy_and_reset() {
        let vjoy = FakeVJoy::new(&[1]);
        vjoy.set_busy(1, true);
        assert!(matches!(vjoy.acquire(1), Err(GremlinError::VJoyBusy(_))));
        vjoy.set_busy(1, false);
        vjoy.acquire(1).unwrap();
        vjoy.set_button(1, 5, true).unwrap();
        vjoy.reset();
        let state = vjoy.state(1).unwrap();
        assert!(state.owned && state.buttons.is_empty());
    }

    /// 13 S114: `id:axes:buttons:hats` lists build devices with their own counts; bad ones refuse.
    #[test]
    fn vjoy_specs_give_each_device_its_own_counts() {
        let specs = VJoySpec::parse_list("1:8:128:1, 2:8:52:1,3:6:32:0,4:4:16:4").unwrap();
        assert_eq!(specs.len(), 4);
        let source = FakeJoystickSource::with_vjoy_specs(&specs);
        let list = source.devices();
        assert_eq!(list.len(), 5, "the stick and four vJoys");
        assert_eq!(
            list[1..]
                .iter()
                .map(|d| (d.axis_count, d.button_count, d.hat_count))
                .collect::<Vec<_>>(),
            vec![(8, 128, 1), (8, 52, 1), (6, 32, 0), (4, 16, 4)]
        );
        let vjoy = FakeVJoy::with_specs(&specs);
        assert_eq!(vjoy.ids(), vec![1, 2, 3, 4]);
        assert_eq!(vjoy.button_count(2), 52);
        vjoy.acquire(4).unwrap();
        assert_eq!(vjoy.state(4).unwrap().axes.len(), 4);
        assert_eq!(vjoy.state(3).unwrap().hats.len(), 0);
        for bad in [
            "",
            "1:8:128",
            "0:8:8:1",
            "17:8:8:1",
            "1:9:8:1",
            "1:8:129:1",
            "1:8:8:5",
            "1:8:8:1,1:8:8:1",
            "a:8:8:1",
        ] {
            assert!(VJoySpec::parse_list(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fakes_work_behind_the_traits() {
        let vjoy: Arc<dyn VJoyOutput> = Arc::new(FakeVJoy::new(&[1]));
        let xbox: Arc<dyn XboxOutput> = Arc::new(FakeXbox::new());
        let source: Arc<dyn JoystickSource> = Arc::new(FakeJoystickSource::new());
        vjoy.acquire(1).unwrap();
        xbox.add_pad(1).unwrap();
        assert_eq!(source.devices().len(), 1);
    }

    #[test]
    fn xbox_pads_plug_in_keep_reports_and_unplug() {
        let xbox = FakeXbox::new();
        assert!(xbox.available());
        assert!(xbox.add_pad(0).is_err());
        assert!(xbox.add_pad(5).is_err());
        assert!(xbox.report(1).is_none());

        xbox.add_pad(1).unwrap();
        assert_eq!(xbox.report(1), Some(XusbReport::default()));
        assert_eq!(xbox.user_index(1), Some(0));

        let report = XusbReport {
            w_buttons: 0x1000,
            b_left_trigger: 255,
            s_thumb_lx: -32768,
            s_thumb_ry: 32767,
            ..XusbReport::default()
        };
        // Updating pad 2 plugs it in first.
        xbox.update(2, report).unwrap();
        assert_eq!(xbox.report(2), Some(report));
        assert_eq!(xbox.user_index(2), Some(1));
        assert_eq!(xbox.read().keys().copied().collect::<Vec<_>>(), [1, 2]);

        xbox.reset();
        assert_eq!(xbox.report(2), Some(XusbReport::default()));

        xbox.remove_pad(1);
        assert!(xbox.report(1).is_none());
        xbox.add_pad(3).unwrap();
        assert_eq!(xbox.user_index(3), Some(0), "the freed slot is reused");
        assert_eq!(xbox.read().len(), 2);
    }

    #[test]
    fn xbox_slot_reuse_matches_python_fake_vigem() {
        // Python `FakeViGEm.add`: the lowest slot not taken, so a gap left by an unplug
        // is filled first, then the next number.
        let xbox = FakeXbox::new();
        for pad in 1..=3 {
            xbox.add_pad(pad).unwrap();
        }
        xbox.remove_pad(2);
        xbox.add_pad(4).unwrap();
        assert_eq!(xbox.user_index(4), Some(1), "pad 4 takes the freed slot 2");
        xbox.remove_pad(1);
        xbox.remove_pad(3);
        xbox.add_pad(1).unwrap();
        xbox.add_pad(3).unwrap();
        assert_eq!(xbox.user_index(1), Some(0));
        assert_eq!(xbox.user_index(3), Some(2));
        assert_eq!(xbox.read().keys().copied().collect::<Vec<_>>(), [1, 2, 3]);
        // A removed pad's old report does not come back with a reused slot.
        let report = XusbReport {
            w_buttons: 1,
            ..XusbReport::default()
        };
        xbox.update(3, report).unwrap();
        xbox.remove_pad(3);
        xbox.add_pad(3).unwrap();
        assert_eq!(xbox.report(3), Some(XusbReport::default()));
    }
}
