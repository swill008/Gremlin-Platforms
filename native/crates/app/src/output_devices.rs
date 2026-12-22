// SPDX-License-Identifier: GPL-3.0-only

//! MH-OUTDEV: the vJoy selector's port (`gremlin_ui::output_devices_model`): the output
//! modules, what the vJoy driver lists, and the OSC rows' names, read from the engine. In test
//! mode the driver is the fake one; in normal mode it is the real one.

use std::collections::BTreeMap;
use std::sync::Arc;

use gremlin_core::modules::Kind;
use gremlin_core::output_devices::{DriverIds, OscUids, OutputDevicesPort, OutputModuleInfo};

use crate::test_mode::Engine;

/// The port over the engine's output module.
struct AppOutputDevices {
    engine: Arc<Engine>,
}

impl OutputDevicesPort for AppOutputDevices {
    fn vjoy_modules(&self) -> Vec<OutputModuleInfo> {
        self.engine
            .vjoy_module_claims()
            .into_iter()
            .map(|(vjoy_id, name, claim)| OutputModuleInfo {
                vjoy_id,
                name,
                claim,
            })
            .collect()
    }

    fn vjoy_driver_snapshot(&self, vjoy_ids: &[u32]) -> BTreeMap<u32, DriverIds> {
        self.engine.vjoy_driver_snapshot(vjoy_ids)
    }

    fn osc_uid(&self, kind: Kind, number: u32) -> Option<String> {
        self.engine.osc_uid(kind, number)
    }

    fn osc_uids(&self) -> OscUids {
        self.engine.osc_uids()
    }
}

/// Installs the port the `OutputModuleDevices` objects read (before `Main.qml` loads).
pub(crate) fn install(engine: &Arc<Engine>) {
    gremlin_ui::output_devices_model::set_port(Arc::new(AppOutputDevices {
        engine: Arc::clone(engine),
    }));
}

#[cfg(test)]
mod tests {
    use std::fs;

    use gremlin_core::output_devices::OutputDevices;

    use super::*;

    const MODULE: &str = include_str!(
        "../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json"
    );
    const DEVICE: &str = include_str!(
        "../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json"
    );

    /// The behaviour suite's vJoy 1 output module over the fake driver: the selector lists
    /// vJoy 1's claimed buttons, and a vJoy the driver doesn't list is flagged "not Found".
    #[test]
    fn the_selector_reads_the_engines_output_module_and_fake_driver() {
        let dir = std::env::temp_dir().join(format!("gremlin-app-outdev-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let folder = dir.join("modules").join("vJoy 1");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("module.json"), MODULE).unwrap();
        fs::write(folder.join("device.json"), DEVICE).unwrap();
        let engine = Engine::new(&dir).unwrap();
        let port: Arc<dyn OutputDevicesPort> = Arc::new(AppOutputDevices { engine });

        let modules = port.vjoy_modules();
        assert_eq!(modules.len(), 1, "one vJoy output module");
        assert_eq!(
            (modules[0].vjoy_id, modules[0].name.as_str()),
            (1, "vJoy 1")
        );
        assert!(modules[0].claim.buttons.contains(&1));
        // The fake driver: 8 axes and 2 hats; nothing for a vJoy it doesn't list.
        let driver = port.vjoy_driver_snapshot(&[1, 9]);
        assert_eq!(driver[&1].axes.len(), 8);
        assert_eq!(driver[&1].hats.len(), 2);
        assert!(!driver[&1].buttons.is_empty());
        assert!(!driver.contains_key(&9), "a vJoy the driver doesn't list");
        assert_eq!(port.osc_uid(Kind::Button, 1), None, "no OSC file");

        let mut devices = OutputDevices::new(port);
        devices.set_valid_types(&["button".to_owned()]).unwrap();
        assert_eq!(devices.vjoy_devices(), ["vJoy 1"]);
        assert!(devices.has_valid());
        let _ = fs::remove_dir_all(&dir);
    }

    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    use gremlin_drivers::fakes::FakeVJoy;
    use gremlin_drivers::hat::HatDirection;
    use gremlin_drivers::vjoy_output::{VJoyDeviceState, VJoyOutput};

    use crate::runtime::drivers::{Drivers, VJoyDriver};
    use crate::runtime::main_jobs::MainJobs;

    /// The fake driver with its `ids()` and button-count (the layout read) calls counted.
    struct CountingVJoy {
        inner: Arc<FakeVJoy>,
        ids: Arc<AtomicUsize>,
        counts: Arc<AtomicUsize>,
    }

    impl VJoyOutput for CountingVJoy {
        fn acquire(&self, id: u32) -> gremlin_core::Result<()> {
            self.inner.acquire(id)
        }
        fn relinquish(&self, id: u32) {
            self.inner.relinquish(id);
        }
        fn set_axis(&self, id: u32, axis: u32, value: f64) -> gremlin_core::Result<()> {
            self.inner.set_axis(id, axis, value)
        }
        fn set_button(&self, id: u32, button: u32, pressed: bool) -> gremlin_core::Result<()> {
            self.inner.set_button(id, button, pressed)
        }
        fn set_hat(&self, id: u32, hat: u32, direction: HatDirection) -> gremlin_core::Result<()> {
            self.inner.set_hat(id, hat, direction)
        }
        fn state(&self, id: u32) -> Option<VJoyDeviceState> {
            self.inner.state(id)
        }
    }

    impl VJoyDriver for CountingVJoy {
        fn ids(&self) -> Vec<u32> {
            self.ids.fetch_add(1, SeqCst);
            self.inner.ids()
        }
        fn button_count(&self, vjoy_id: u32) -> u32 {
            self.counts.fetch_add(1, SeqCst);
            self.inner.button_count(vjoy_id)
        }
    }

    /// One snapshot over M = 3 vJoy modules reads the driver's list once and each device's
    /// buttons once (the old picker build did `ids()` 3 times and a layout once per module,
    /// so 9 and 3; and the old `vjoy_driver_ids` has no snapshot, so this fails there). The
    /// next-build-sees-a-change check is in `gremlin_core::output_devices`'s tests.
    #[test]
    fn a_snapshot_reads_the_driver_once() {
        let dir = std::env::temp_dir().join(format!("gremlin-app-outdev-n-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for n in 1..=3 {
            let folder = dir.join("modules").join(format!("vJoy {n}"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("module.json"),
                MODULE.replace("vJoy 1", &format!("vJoy {n}")),
            )
            .unwrap();
            fs::write(
                folder.join("device.json"),
                DEVICE
                    .replace("vJoy 1", &format!("vJoy {n}"))
                    .replace("vjoy_1", &format!("vjoy_{n}")),
            )
            .unwrap();
        }
        let (ids, counts) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let mut drivers = Drivers::fakes(&[1, 2, 3]);
        let fake = Arc::clone(&drivers.fakes.as_ref().unwrap().vjoy);
        drivers.vjoy = Arc::new(CountingVJoy {
            inner: fake,
            ids: Arc::clone(&ids),
            counts: Arc::clone(&counts),
        });
        let engine =
            Engine::over(drivers, &dir, Arc::new(MainJobs::default()), None, None).unwrap();
        let port: Arc<dyn OutputDevicesPort> = Arc::new(AppOutputDevices { engine });
        let modules = port.vjoy_modules();
        assert_eq!(modules.len(), 3);
        let wanted: Vec<u32> = modules.iter().map(|m| m.vjoy_id).collect();
        let (ids_before, counts_before) = (ids.load(SeqCst), counts.load(SeqCst));
        let snapshot = port.vjoy_driver_snapshot(&wanted);
        assert_eq!(snapshot.len(), 3);
        assert_eq!(ids.load(SeqCst) - ids_before, 1, "one device list");
        assert!(
            counts.load(SeqCst) - counts_before <= 3,
            "one layout per device"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
