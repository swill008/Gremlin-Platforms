// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy output edge: [`VJoyOutput`] and its vJoyInterface.dll implementation
//! (Python `vjoy/vjoy.py`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use gremlin_core::sync::lock;
use gremlin_core::{GremlinError, Result};

use crate::abi::Bool;
use crate::hat::HatDirection;
use crate::vjoy::VJoy;

/// Axis numbers run 1..=8 (X, Y, Z, RX, RY, RZ, SL0, SL1).
pub const AXIS_COUNT: u32 = 8;
/// vJoy `VjdStat` values.
pub const STATUS_OWNED: i32 = 0;
pub const STATUS_FREE: i32 = 1;
pub const STATUS_BUSY: i32 = 2;
pub const STATUS_MISSING: i32 = 3;
/// `VJD_STAT_UNKN`.
pub const STATUS_UNKNOWN: i32 = 4;
/// The vJoy device ids there can be (Python `range(1, 17)`).
pub const MAX_DEVICES: u32 = 16;
/// Oldest vJoy the program runs with (2.1.8).
pub const MIN_VERSION: i16 = 0x218;

/// The HID usage of axis `number` (1 is X, 0x30).
pub fn axis_usage(number: u32) -> u32 {
    0x2F + number
}

/// The vJoy value for `value` in -1..1 on an axis whose range is 0..=`max` (rounds half up).
pub fn axis_raw(value: f64, max: i32) -> i32 {
    let half = f64::from(max) / 2.0;
    let raw = (half + half * value.clamp(-1.0, 1.0) + 0.5).floor();
    // In 0..=max+1 after the clamp, so it fits.
    raw as i32
}

/// What a vJoy device holds, as the program set it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VJoyDeviceState {
    pub owned: bool,
    /// Axis number to value in -1..1.
    pub axes: BTreeMap<u32, f64>,
    /// Pressed buttons.
    pub buttons: BTreeSet<u32>,
    /// Hat number to direction.
    pub hats: BTreeMap<u32, HatDirection>,
}

/// vJoy devices the program writes to (vJoyInterface.dll, or a fake in tests).
pub trait VJoyOutput: Send + Sync {
    /// Takes device `vjoy_id` for this process and puts it at rest.
    fn acquire(&self, vjoy_id: u32) -> Result<()>;
    /// Puts the device at rest and gives it back.
    fn relinquish(&self, vjoy_id: u32);
    /// Sets axis `axis` (1..=8) to `value`, clamped to -1..1.
    fn set_axis(&self, vjoy_id: u32, axis: u32, value: f64) -> Result<()>;
    fn set_button(&self, vjoy_id: u32, button: u32, pressed: bool) -> Result<()>;
    fn set_hat(&self, vjoy_id: u32, hat: u32, direction: HatDirection) -> Result<()>;
    /// What the device holds; `None` for a device this output does not know.
    fn state(&self, vjoy_id: u32) -> Option<VJoyDeviceState>;
}

/// Python `_error_string`.
pub(crate) fn error_text(vjoy_id: u32, input: u32, value: impl std::fmt::Display) -> String {
    format!("vjoy: {vjoy_id} input: {input} value: {value}")
}

#[derive(Debug, Default)]
struct Acquired {
    /// Axis number to its maximum (minimum is 0).
    axis_max: BTreeMap<u32, i32>,
    buttons: u32,
    hats: u32,
    state: VJoyDeviceState,
}

/// The two driver reads the start-of-use check makes: vJoyInterface.dll in the program, a
/// counting fake in the tests.
trait DriverInfo {
    /// `vJoyEnabled`.
    fn enabled(&self) -> bool;
    /// `GetvJoyVersion`.
    fn version(&self) -> i16;
}

impl DriverInfo for VJoy {
    fn enabled(&self) -> bool {
        // SAFETY: a function of the loaded DLL, no arguments, plain return value.
        is_true(unsafe { (self.functions().vjoy_enabled)() })
    }

    fn version(&self) -> i16 {
        // SAFETY: as above.
        unsafe { (self.functions().get_vjoy_version)() }
    }
}

/// The driver checks, once per process (Python `VJoy._driver_verified`; `DllVJoy` is made
/// once, at program start). A failed check is made again at the next acquire, so a vJoy
/// started later is found.
#[derive(Debug, Default)]
struct DriverCheck {
    passed: bool,
}

impl DriverCheck {
    fn verify(&mut self, driver: &impl DriverInfo) -> Result<()> {
        if self.passed {
            return Ok(());
        }
        if !driver.enabled() {
            return Err(DllVJoy::fail("vJoy is not currently running".into()));
        }
        if driver.version() < MIN_VERSION {
            return Err(DllVJoy::fail(
                "This vJoy version isn't supported. Install vJoy 2.1.8 or later.".into(),
            ));
        }
        self.passed = true;
        Ok(())
    }
}

#[derive(Debug, Default)]
struct DllState {
    check: DriverCheck,
    devices: BTreeMap<u32, Acquired>,
}

/// vJoyInterface.dll as the [`VJoyOutput`].
pub struct DllVJoy {
    vjoy: VJoy,
    state: Mutex<DllState>,
}

fn is_true(value: Bool) -> bool {
    value != 0
}

impl DllVJoy {
    pub fn new(vjoy: VJoy) -> Self {
        Self {
            vjoy,
            state: Mutex::new(DllState::default()),
        }
    }

    /// A `VJoyError` Python logs twice: `vjoy.py` writes `logging.getLogger("system").error(msg)`
    /// itself and then raises, and `GremlinError.__init__` logs the text again. This line is
    /// Python's own explicit call; the constructor writes the second. Errors Python only raises
    /// use `GremlinError::vjoy` alone.
    fn fail(message: String) -> GremlinError {
        ::log::error!(target: "system", "{message}");
        GremlinError::vjoy(message)
    }

    /// Python `vjoy.held_by_another_program`: the device's status is busy and its owner is
    /// not this process.
    pub fn held_by_another_program(&self, vjoy_id: u32) -> bool {
        let f = self.vjoy.functions();
        // SAFETY: plain argument and return values.
        let busy = unsafe { (f.get_vjd_status)(vjoy_id) } == STATUS_BUSY;
        // SAFETY: as above.
        busy && i64::from(unsafe { (f.get_owner_pid)(vjoy_id) }) != i64::from(std::process::id())
    }

    /// Python `output.vjoy_ids`: the devices 1-16 whose status is neither missing nor
    /// unknown (`vjoy.device_exists`).
    pub fn device_ids(&self) -> Vec<u32> {
        let f = self.vjoy.functions();
        (1..=MAX_DEVICES)
            .filter(|&id| {
                // SAFETY: plain argument and return value.
                let status = unsafe { (f.get_vjd_status)(id) };
                status != STATUS_MISSING && status != STATUS_UNKNOWN
            })
            .collect()
    }

    /// Python `output.vjoy_layout`: (axes, buttons, hats) of the device.
    pub fn layout(&self, vjoy_id: u32) -> (u32, u32, u32) {
        let f = self.vjoy.functions();
        // SAFETY: plain arguments and return values.
        let (axes, buttons, hats) = unsafe {
            let axes = (1..=AXIS_COUNT)
                .filter(|&n| is_true((f.get_vjd_axis_exist)(vjoy_id, axis_usage(n))))
                .count();
            (
                axes,
                (f.get_vjd_button_number)(vjoy_id),
                (f.get_vjd_cont_pov_number)(vjoy_id),
            )
        };
        (
            u32::try_from(axes).unwrap_or(0),
            u32::try_from(buttons).unwrap_or(0),
            u32::try_from(hats).unwrap_or(0),
        )
    }

    /// Python `vjoy.hat_configuration_valid`: continuous hats at least as many as discrete.
    pub fn hats_continuous(&self, vjoy_id: u32) -> bool {
        let f = self.vjoy.functions();
        // SAFETY: plain arguments and return values.
        unsafe { (f.get_vjd_cont_pov_number)(vjoy_id) >= (f.get_vjd_disc_pov_number)(vjoy_id) }
    }

    /// Reads the device's axes, buttons and hats (Python `_init_axes` / `_init_hats`).
    fn describe(&self, vjoy_id: u32) -> Result<Acquired> {
        let f = self.vjoy.functions();
        let mut device = Acquired::default();
        for number in 1..=AXIS_COUNT {
            let usage = axis_usage(number);
            // SAFETY: plain arguments; the out-pointers point at live locals.
            let (exists, min, max) = unsafe {
                let exists = is_true((f.get_vjd_axis_exist)(vjoy_id, usage));
                let (mut min, mut max) = (0i32, 0i32);
                if exists {
                    (f.get_vjd_axis_min)(vjoy_id, usage, &mut min);
                    (f.get_vjd_axis_max)(vjoy_id, usage, &mut max);
                }
                (exists, min, max)
            };
            if !exists {
                continue;
            }
            if min != 0 {
                // Python `Axis.__init__` raises without its own log line.
                return Err(GremlinError::vjoy(format!(
                    "vJoy axis minimum value is not 0  - {}",
                    error_text(vjoy_id, usage, min)
                )));
            }
            device.axis_max.insert(number, max);
        }
        // SAFETY: plain arguments and return values.
        let (discrete, continuous, buttons) = unsafe {
            (
                (f.get_vjd_disc_pov_number)(vjoy_id),
                (f.get_vjd_cont_pov_number)(vjoy_id),
                (f.get_vjd_button_number)(vjoy_id),
            )
        };
        if discrete > 0 {
            return Err(Self::fail(
                "vJoy is configured incorrectly. \n\nPlease ensure hats are configured as \
                 'Continuous' rather then '4 Directions'."
                    .into(),
            ));
        }
        device.hats = u32::try_from(continuous).unwrap_or(0);
        device.buttons = u32::try_from(buttons).unwrap_or(0);
        device.state.owned = true;
        device.state.axes = device.axis_max.keys().map(|&n| (n, 0.0)).collect();
        device.state.hats = (1..=device.hats)
            .map(|h| (h, HatDirection::Center))
            .collect();
        Ok(device)
    }

    /// Takes the device back if vJoy reset it (Python `ensure_ownership`).
    fn ensure_ownership(&self, vjoy_id: u32) -> Result<()> {
        let f = self.vjoy.functions();
        // SAFETY: plain arguments and return values.
        let owner = unsafe { (f.get_owner_pid)(vjoy_id) };
        if i64::from(owner) == i64::from(std::process::id()) {
            return Ok(());
        }
        // SAFETY: as above.
        if is_true(unsafe { (f.acquire_vjd)(vjoy_id) }) {
            return Ok(());
        }
        Err(Self::fail(format!(
            "Failed to re-acquire the vJoy device - vid: {vjoy_id}"
        )))
    }

    fn write_axis(&self, vjoy_id: u32, number: u32, max: i32, value: f64) -> bool {
        let raw = axis_raw(value, max);
        // SAFETY: plain arguments and return value.
        is_true(unsafe { (self.vjoy.functions().set_axis)(raw, vjoy_id, axis_usage(number)) })
    }

    fn write_button(&self, vjoy_id: u32, button: u32, pressed: bool) -> bool {
        let Ok(button) = u8::try_from(button) else {
            return false;
        };
        // SAFETY: plain arguments and return value.
        is_true(unsafe { (self.vjoy.functions().set_btn)(Bool::from(pressed), vjoy_id, button) })
    }

    fn write_hat(&self, vjoy_id: u32, hat: u32, direction: HatDirection) -> bool {
        let Ok(hat) = u8::try_from(hat) else {
            return false;
        };
        let raw = u32::try_from(direction.continuous()).unwrap_or(u32::MAX);
        // SAFETY: plain arguments and return value.
        is_true(unsafe { (self.vjoy.functions().set_cont_pov)(raw, vjoy_id, hat) })
    }

    /// Every control to rest, logging the ones that refuse (Python `VJoy.rest`).
    fn rest(&self, vjoy_id: u32, device: &mut Acquired) {
        for button in 1..=device.buttons {
            if !self.write_button(vjoy_id, button, false) {
                ::log::warn!(target: "system", "vJoy {vjoy_id}: button {button} not put at rest");
            }
        }
        for hat in 1..=device.hats {
            if !self.write_hat(vjoy_id, hat, HatDirection::Center) {
                ::log::warn!(target: "system", "vJoy {vjoy_id}: hat {hat} not put at rest");
            }
        }
        for (&number, &max) in &device.axis_max {
            if !self.write_axis(vjoy_id, number, max, 0.0) {
                ::log::warn!(target: "system", "vJoy {vjoy_id}: axis {number} not put at rest");
            }
        }
        device.state.buttons.clear();
        device
            .state
            .hats
            .values_mut()
            .for_each(|d| *d = HatDirection::Center);
        device.state.axes.values_mut().for_each(|v| *v = 0.0);
    }

    fn not_acquired(vjoy_id: u32) -> GremlinError {
        GremlinError::vjoy(format!("vJoy device {vjoy_id} is not acquired"))
    }
}

impl VJoyOutput for DllVJoy {
    fn acquire(&self, vjoy_id: u32) -> Result<()> {
        let mut state = lock(&self.state);
        state.check.verify(&self.vjoy)?;
        let f = self.vjoy.functions();
        // SAFETY: plain arguments and return values.
        let status = unsafe { (f.get_vjd_status)(vjoy_id) };
        if status != STATUS_FREE {
            // SAFETY: as above.
            let owner = unsafe { (f.get_owner_pid)(vjoy_id) };
            if i64::from(owner) == i64::from(std::process::id()) {
                return Err(GremlinError::vjoy_concurrency(format!(
                    "vJoy device {vjoy_id} is already acquired by this process"
                )));
            }
            if status == STATUS_BUSY {
                ::log::debug!(target: "system", "Requested vJoy device is not available - vid: {vjoy_id}");
                return Err(GremlinError::VJoyBusy(format!(
                    "vJoy {vjoy_id} is in use by another program"
                )));
            }
            return Err(Self::fail(format!(
                "Requested vJoy device is not available - vid: {vjoy_id}"
            )));
        }
        // SAFETY: as above.
        if !is_true(unsafe { (f.acquire_vjd)(vjoy_id) }) {
            return Err(Self::fail(format!(
                "Failed to acquire the vJoy device - vid: {vjoy_id}"
            )));
        }
        let mut device = match self.describe(vjoy_id) {
            Ok(device) => device,
            Err(err) => {
                // SAFETY: as above; gives back the device taken just now.
                unsafe { (f.relinquish_vjd)(vjoy_id) };
                return Err(err);
            }
        };
        // SAFETY: as above.
        if !is_true(unsafe { (f.reset_vjd)(vjoy_id) }) {
            ::log::info!(target: "system", "Could not reset vJoy device, are we using it?");
        }
        self.rest(vjoy_id, &mut device);
        state.devices.insert(vjoy_id, device);
        Ok(())
    }

    fn relinquish(&self, vjoy_id: u32) {
        let mut state = lock(&self.state);
        let Some(mut device) = state.devices.remove(&vjoy_id) else {
            return;
        };
        self.rest(vjoy_id, &mut device);
        // SAFETY: plain argument; the device was acquired by this value.
        unsafe { (self.vjoy.functions().relinquish_vjd)(vjoy_id) };
    }

    fn set_axis(&self, vjoy_id: u32, axis: u32, value: f64) -> Result<()> {
        let mut state = lock(&self.state);
        let device = state
            .devices
            .get_mut(&vjoy_id)
            .ok_or_else(|| Self::not_acquired(vjoy_id))?;
        let Some(&max) = device.axis_max.get(&axis) else {
            return Err(GremlinError::vjoy(format!(
                "Invalid axis index requested - {}",
                error_text(vjoy_id, axis, "")
            )));
        };
        self.ensure_ownership(vjoy_id)?;
        if 1.0 - value.abs() < -0.001 {
            ::log::warn!(
                target: "system",
                "Wrong data type provided, has to be float in [-1, 1], provided value was {value:.2}"
            );
        }
        let value = value.clamp(-1.0, 1.0);
        device.state.axes.insert(axis, value);
        if !self.write_axis(vjoy_id, axis, max, value) {
            return Err(GremlinError::vjoy(format!(
                "Failed setting axis value - {}",
                error_text(vjoy_id, axis_usage(axis), value)
            )));
        }
        Ok(())
    }

    fn set_button(&self, vjoy_id: u32, button: u32, pressed: bool) -> Result<()> {
        let mut state = lock(&self.state);
        let device = state
            .devices
            .get_mut(&vjoy_id)
            .ok_or_else(|| Self::not_acquired(vjoy_id))?;
        self.ensure_ownership(vjoy_id)?;
        if pressed {
            device.state.buttons.insert(button);
        } else {
            device.state.buttons.remove(&button);
        }
        if !self.write_button(vjoy_id, button, pressed) {
            return Err(GremlinError::vjoy(format!(
                "Failed setting button value - {}",
                error_text(vjoy_id, button, pressed)
            )));
        }
        Ok(())
    }

    fn set_hat(&self, vjoy_id: u32, hat: u32, direction: HatDirection) -> Result<()> {
        let mut state = lock(&self.state);
        let device = state
            .devices
            .get_mut(&vjoy_id)
            .ok_or_else(|| Self::not_acquired(vjoy_id))?;
        self.ensure_ownership(vjoy_id)?;
        device.state.hats.insert(hat, direction);
        if !self.write_hat(vjoy_id, hat, direction) {
            return Err(GremlinError::vjoy(format!(
                "Failed to set hat direction - {}",
                error_text(vjoy_id, hat, format!("{direction:?}"))
            )));
        }
        Ok(())
    }

    fn state(&self, vjoy_id: u32) -> Option<VJoyDeviceState> {
        lock(&self.state)
            .devices
            .get(&vjoy_id)
            .map(|device| device.state.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_raw_matches_python() {
        // Python: int(half + half * value + 0.5) with half = 32767 / 2.
        assert_eq!(axis_raw(-1.0, 32767), 0);
        assert_eq!(axis_raw(0.0, 32767), 16384);
        assert_eq!(axis_raw(1.0, 32767), 32767);
        assert_eq!(axis_raw(0.5, 32767), 24575);
        assert_eq!(axis_raw(-0.5, 32767), 8192);
        assert_eq!(axis_raw(2.0, 32767), 32767);
    }

    /// D-14-ERRORS-LOG-WHEN-MADE: `fail` is Python's explicit `.error(msg)` line plus the line
    /// `GremlinError.__init__` writes (two lines, as Python); an error Python only raises
    /// (`GremlinError::vjoy`) is one line. Pins the rule after the sweep (the axis-minimum
    /// error moved from `fail` to the plain constructor; `DllVJoy` needs the real DLL, so
    /// that path is not driven here).
    #[test]
    fn explicit_log_calls_and_made_errors_each_log_once() {
        crate::test_log::capture_logs();
        let _ = DllVJoy::fail("g4 explicit and made".into());
        let _ = GremlinError::vjoy("g4 made only");
        let lines = crate::test_log::lines();
        let count = |text: &str| lines.iter().filter(|l| l.as_str() == text).count();
        assert_eq!(count("ERROR: g4 explicit and made"), 2);
        assert_eq!(count("ERROR: g4 made only"), 1);
    }

    /// A driver that counts the check's reads.
    struct CountingDriver {
        enabled: bool,
        version: i16,
        enabled_calls: std::cell::Cell<u32>,
        version_calls: std::cell::Cell<u32>,
    }

    impl CountingDriver {
        fn new(enabled: bool, version: i16) -> Self {
            Self {
                enabled,
                version,
                enabled_calls: std::cell::Cell::new(0),
                version_calls: std::cell::Cell::new(0),
            }
        }
    }

    impl DriverInfo for CountingDriver {
        fn enabled(&self) -> bool {
            self.enabled_calls.set(self.enabled_calls.get() + 1);
            self.enabled
        }

        fn version(&self) -> i16 {
            self.version_calls.set(self.version_calls.get() + 1);
            self.version
        }
    }

    /// UP-VJOY-CHECKS (06): `vJoyEnabled` and the driver version are read once per process,
    /// not at every acquire (a busy device is retried every 3 s through a long Run).
    #[test]
    fn driver_checked_once_per_process() {
        let driver = CountingDriver::new(true, MIN_VERSION);
        let mut check = DriverCheck::default();
        for _ in 0..3 {
            check.verify(&driver).unwrap();
        }
        assert_eq!(driver.enabled_calls.get(), 1);
        assert_eq!(driver.version_calls.get(), 1);
    }

    /// A failed check is not remembered: the next acquire checks again (Python sets
    /// `_driver_verified` only on success), and once it passes it is not made again.
    #[test]
    fn failed_driver_check_is_made_again() {
        let mut check = DriverCheck::default();
        let off = CountingDriver::new(false, MIN_VERSION);
        assert!(check.verify(&off).is_err());
        assert!(check.verify(&off).is_err());
        assert_eq!(off.enabled_calls.get(), 2);
        assert_eq!(off.version_calls.get(), 0);

        let old = CountingDriver::new(true, MIN_VERSION - 1);
        assert!(check.verify(&old).is_err());
        assert_eq!(old.version_calls.get(), 1);

        let good = CountingDriver::new(true, MIN_VERSION);
        check.verify(&good).unwrap();
        check.verify(&good).unwrap();
        assert_eq!(good.enabled_calls.get(), 1);
        assert_eq!(good.version_calls.get(), 1);
    }

    #[test]
    fn axis_usages() {
        assert_eq!(axis_usage(1), 0x30);
        assert_eq!(axis_usage(8), 0x37);
    }
}
