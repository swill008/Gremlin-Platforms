// SPDX-License-Identifier: GPL-3.0-only

//! The drivers the engine runs on (J3; D-RUST-J-TESTMODE: one program): the clock, the
//! joystick driver, vJoy and the Xbox bus. Test mode hands in the fakes (and keeps them for
//! the `test.*` calls, 13 S32-S37); normal mode hands in the real drivers, loaded by full
//! path. The engine builds the same runtime over either.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::owners::ConfigOwner;
use gremlin_drivers::abi::XusbReport;
use gremlin_drivers::dill::{self, Dill};
use gremlin_drivers::fakes::{FakeJoystickSource, FakeVJoy, FakeXbox, VJoySpec};
use gremlin_drivers::source::{DillSource, JoystickSource};
use gremlin_drivers::vigem::{self, ViGEm};
use gremlin_drivers::vjoy::{self, VJoy};
use gremlin_drivers::vjoy_output::{DllVJoy, VJoyDeviceState, VJoyOutput};
use gremlin_drivers::xbox_output::{DllXbox, XboxOutput};
use gremlin_drivers::xbox_own_pads::OwnPads;

use super::device_env;
use super::devices::{DeviceDriver, DeviceInfo};
use crate::test_mode::device_info;

/// vJoy as the output module and `test.read_outputs` read it: the driver's writes plus the
/// devices it has and their button counts.
pub(crate) trait VJoyDriver: VJoyOutput {
    /// The vJoy device ids there are, sorted.
    fn ids(&self) -> Vec<u32>;
    /// How many buttons device `vjoy_id` has.
    fn button_count(&self, vjoy_id: u32) -> u32;
    /// Every device's state, for `test.read_outputs` (a real driver keeps none).
    fn read(&self) -> BTreeMap<u32, VJoyDeviceState> {
        BTreeMap::new()
    }
    /// The raw value an axis holds, for `test.read_outputs`' changes (a real driver: none).
    fn axis_raw_value(&self, _vjoy_id: u32, _axis: u32) -> Option<i32> {
        None
    }
    /// Python `output.vjoy_layout`: (axes, buttons, hats); none when the driver can't say
    /// (the fakes: the joystick driver's listing of the vJoy device is read instead).
    fn layout(&self, _vjoy_id: u32) -> Option<(u32, u32, u32)> {
        None
    }
    /// Python `output.vjoy_hats_continuous` (the fakes' hats are continuous).
    fn hats_continuous(&self, _vjoy_id: u32) -> bool {
        true
    }
    /// Python `vjoy.held_by_another_program`.
    fn held_by_another_program(&self, _vjoy_id: u32) -> bool {
        false
    }
}

impl VJoyDriver for DllVJoy {
    fn ids(&self) -> Vec<u32> {
        gremlin_core::trace_response::timed("dev.vjoy_list", || self.device_ids())
    }

    fn button_count(&self, vjoy_id: u32) -> u32 {
        DllVJoy::layout(self, vjoy_id).1
    }

    fn layout(&self, vjoy_id: u32) -> Option<(u32, u32, u32)> {
        Some(DllVJoy::layout(self, vjoy_id))
    }

    fn hats_continuous(&self, vjoy_id: u32) -> bool {
        DllVJoy::hats_continuous(self, vjoy_id)
    }

    fn held_by_another_program(&self, vjoy_id: u32) -> bool {
        DllVJoy::held_by_another_program(self, vjoy_id)
    }
}

impl XboxDriver for DllXbox {}

/// The Xbox bus as the output module and `test.read_outputs` read it.
pub(crate) trait XboxDriver: XboxOutput {
    /// Every plugged pad's last report, for `test.read_outputs` (a real bus keeps none).
    fn read(&self) -> BTreeMap<u32, XusbReport> {
        BTreeMap::new()
    }
}

impl VJoyDriver for FakeVJoy {
    fn ids(&self) -> Vec<u32> {
        FakeVJoy::ids(self)
    }

    fn button_count(&self, vjoy_id: u32) -> u32 {
        FakeVJoy::button_count(self, vjoy_id)
    }

    fn read(&self) -> BTreeMap<u32, VJoyDeviceState> {
        FakeVJoy::read(self)
    }

    fn axis_raw_value(&self, vjoy_id: u32, axis: u32) -> Option<i32> {
        FakeVJoy::axis_raw_value(self, vjoy_id, axis)
    }

    fn held_by_another_program(&self, vjoy_id: u32) -> bool {
        FakeVJoy::held_by_another_program(self, vjoy_id)
    }
}

impl XboxDriver for FakeXbox {
    fn read(&self) -> BTreeMap<u32, XusbReport> {
        FakeXbox::read(self)
    }
}

/// Test mode's fakes, kept for the `test.*` calls.
pub(crate) struct Fakes {
    /// The clock only `test.step_clock` moves.
    pub clock: VirtualClock,
    pub source: Arc<FakeJoystickSource>,
    pub vjoy: Arc<FakeVJoy>,
    pub xbox: Arc<FakeXbox>,
    /// The program's own clock (saved dates, History: `Program.clock`), whose wall time
    /// `test.clock.set` moves with this one's (13 S58); none until the runtime is given it.
    pub program_clock: Option<Arc<dyn Clock>>,
}

/// Normal mode's live output: keys and mouse sent, sound, speech and commands real, OSC's
/// port opens; the keyboard hook installed unless off-screen. Never made by a test.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Live {
    /// The low-level keyboard hook is installed (not off-screen, 01 S21).
    pub hooks: bool,
}

/// What the engine runs on.
pub(crate) struct Drivers {
    pub clock: Arc<dyn Clock>,
    pub source: Arc<dyn JoystickSource>,
    pub vjoy: Arc<dyn VJoyDriver>,
    pub xbox: Arc<dyn XboxDriver>,
    /// Test mode's fakes (none in normal mode: no `test.*` call is registered then).
    pub fakes: Option<Fakes>,
    /// Normal mode's live output; none: everything is remembered or recorded (test mode, and
    /// every test).
    pub live: Option<Live>,
    /// The pads the program plugged in (`vigem.own_pads`), shared by the real Xbox bus and
    /// the device list; none: the device list keeps its own (the fakes).
    pub own_pads: Option<Arc<OwnPads>>,
}

impl Drivers {
    /// Test mode: the "Test Stick", vJoy devices `vjoy_ids`, the Xbox bus and the test clock.
    /// The program builds through [`Drivers::fakes_with`] (13 S114); tests use this one.
    #[cfg(test)]
    pub(crate) fn fakes(vjoy_ids: &[u32]) -> Drivers {
        let specs: Vec<VJoySpec> = vjoy_ids
            .iter()
            .enumerate()
            .map(|(position, &id)| VJoySpec::default_at(id, position))
            .collect();
        Drivers::fakes_with(&specs)
    }

    /// Test mode with vJoy devices of their own sizes (13 S114, `GREMLIN_TEST_VJOYS`).
    pub(crate) fn fakes_with(vjoys: &[VJoySpec]) -> Drivers {
        let clock = VirtualClock::starting_now();
        let source = Arc::new(FakeJoystickSource::with_vjoy_specs(vjoys));
        let vjoy = Arc::new(FakeVJoy::with_specs(vjoys));
        let xbox = Arc::new(FakeXbox::new());
        Drivers {
            clock: Arc::new(clock.clone()),
            source: Arc::clone(&source) as Arc<dyn JoystickSource>,
            vjoy: Arc::clone(&vjoy) as Arc<dyn VJoyDriver>,
            xbox: Arc::clone(&xbox) as Arc<dyn XboxDriver>,
            fakes: Some(Fakes {
                clock,
                source,
                vjoy,
                xbox,
                program_clock: None,
            }),
            live: None,
            own_pads: None,
        }
    }

    /// Normal mode: dill.dll, vJoyInterface.dll and ViGEmClient.dll, each loaded by full path
    /// from the program folder (packaging's flat layout) or its own folder below `root` (a
    /// source tree), with the system clock. Never called by the tests: they hand the fakes in.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "normal mode runs with the Qt side")
    )]
    pub(crate) fn real(
        exe_dir: &Path,
        root: &Path,
        hooks: bool,
        config: Arc<dyn ConfigOwner>,
    ) -> Result<Drivers, String> {
        if cfg!(test) || gremlin_core::real_mode::refused() {
            vjoy::mark_test_run();
        }
        let dill = Dill::load(&dll_path(exe_dir, root, "dill", dill::DLL_NAME))
            .map_err(|e| e.to_string())?;
        let vjoy = VJoy::load(&dll_path(exe_dir, root, "vjoy", vjoy::DLL_NAME))
            .map_err(|e| e.to_string())?;
        let vigem = ViGEm::load(&dll_path(exe_dir, root, "vigem", vigem::DLL_NAME))
            .map_err(|e| e.to_string())?;
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let source: Arc<dyn JoystickSource> = Arc::new(DillSource::new(dill));
        // One own-pads list (`vigem.own_pads`): the Xbox bus notes the pads it plugs in, the
        // device list reads it; its "present" devices are the joystick driver's.
        let own_pads = Arc::new(device_env::own_pads(
            config,
            Arc::clone(&clock),
            Arc::new(SourceDevices(Arc::clone(&source))),
        ));
        Ok(Drivers {
            clock,
            source,
            vjoy: Arc::new(DllVJoy::new(vjoy)),
            xbox: Arc::new(DllXbox::new(vigem).with_own_pads(Arc::clone(&own_pads))),
            fakes: None,
            live: Some(Live { hooks }),
            own_pads: Some(own_pads),
        })
    }

    /// The same fakes as normal mode would hold real drivers: no `test.*` calls, the clock
    /// still the fakes' (so a test drives normal mode's path without any real driver).
    #[cfg(test)]
    pub(crate) fn fakes_as_normal(vjoy_ids: &[u32]) -> Drivers {
        let mut drivers = Drivers::fakes(vjoy_ids);
        drivers.fakes = None;
        drivers
    }
}

/// The joystick driver's list as the device list reads it (the own-pads list's "present").
struct SourceDevices(Arc<dyn JoystickSource>);

impl DeviceDriver for SourceDevices {
    fn devices(&self) -> Vec<DeviceInfo> {
        gremlin_core::trace_response::timed("dev.scan_list", || {
            self.0.devices().iter().map(device_info).collect()
        })
    }

    fn device_name(&self, guid: &str) -> String {
        self.0.device_name(guid)
    }
}

/// Where a driver DLL is: beside the program, else in its folder below `root`.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "normal mode runs with the Qt side")
)]
pub(crate) fn dll_path(exe_dir: &Path, root: &Path, folder: &str, name: &str) -> PathBuf {
    let beside = exe_dir.join(name);
    if beside.is_file() {
        return beside;
    }
    root.join(folder).join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R19: the program's device list asks the joystick driver for a device's own name
    /// (`DILL.get_device_name`); the engine's adapter used to answer "" for every guid, so a
    /// device missing from the list was named only from the open profile.
    #[test]
    fn the_engines_device_driver_names_a_device_as_the_joystick_driver_does() {
        let dir = std::env::temp_dir().join(format!("j3-devname-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let engine = crate::test_mode::Engine::new(&dir).unwrap();
        let driver = engine.device_driver();
        let listed = driver.devices();
        let stick = listed
            .iter()
            .find(|d| !d.is_virtual() && !d.name.is_empty())
            .expect("the fake driver lists a stick");
        assert_eq!(driver.device_name(&stick.guid), stick.name);
        // Any spelling of the id, as `DILL.get_device_name` reads it.
        assert_eq!(driver.device_name(&stick.guid.to_lowercase()), stick.name);
        assert_eq!(driver.device_name("not an id"), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_fakes_never_go_live() {
        // No SendInput, no hook, no real host or OSC port: only `Drivers::real` sets `live`.
        assert!(Drivers::fakes(&[1]).live.is_none());
        assert!(Drivers::fakes_as_normal(&[1]).live.is_none());
    }

    #[test]
    fn test_runs_refuse_the_real_vjoy_dll() {
        // The app's tests and test mode (the fakes) are test runs; the real DLL by its name
        // is refused before anything is loaded (unless GREMLIN_REAL_VJOY=1).
        let _ = Drivers::fakes(&[1]);
        assert!(vjoy::is_test_run());
        let absent = std::env::temp_dir()
            .join(format!("j3-no-vjoy-{}", std::process::id()))
            .join(vjoy::DLL_NAME);
        let error = VJoy::load(&absent)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        if std::env::var(vjoy::REAL_VJOY_ENV).as_deref() != Ok("1") {
            assert!(error.starts_with("Refused to load"), "{error}");
        }
    }

    #[test]
    fn a_dll_beside_the_program_comes_before_its_folder() {
        let dir = std::env::temp_dir().join(format!("j3-dll-{}", std::process::id()));
        let (exe, root) = (dir.join("exe"), dir.join("root"));
        std::fs::create_dir_all(&exe).unwrap();
        assert_eq!(
            dll_path(&exe, &root, "dill", "dill.dll"),
            root.join("dill").join("dill.dll")
        );
        std::fs::write(exe.join("dill.dll"), b"").unwrap();
        assert_eq!(
            dll_path(&exe, &root, "dill", "dill.dll"),
            exe.join("dill.dll")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
