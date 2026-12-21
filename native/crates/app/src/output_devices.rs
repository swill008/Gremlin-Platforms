// SPDX-License-Identifier: GPL-3.0-only

//! MH-OUTDEV (J3): the vJoy selector's port (`gremlin_ui::output_devices_model`): the output
//! modules, what the vJoy driver lists, and the OSC rows' names, read from the engine. In test
//! mode the driver is the fake one; the real drivers are the ones the program has open.

use std::collections::BTreeSet;
use std::sync::Arc;

use gremlin_core::modules::Kind;
use gremlin_core::output_devices::{OutputDevicesPort, OutputModuleInfo};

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

    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.engine.vjoy_driver_ids(vjoy_id, kind)
    }

    fn osc_uid(&self, kind: Kind, number: u32) -> Option<String> {
        self.engine.osc_uid(kind, number)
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
        assert_eq!(port.vjoy_driver_ids(1, Kind::Axis).len(), 8);
        assert_eq!(port.vjoy_driver_ids(1, Kind::Hat).len(), 2);
        assert!(!port.vjoy_driver_ids(1, Kind::Button).is_empty());
        assert!(port.vjoy_driver_ids(9, Kind::Axis).is_empty());
        assert_eq!(port.osc_uid(Kind::Button, 1), None, "no OSC file");

        let mut devices = OutputDevices::new(port);
        devices.set_valid_types(&["button".to_owned()]).unwrap();
        assert_eq!(devices.vjoy_devices(), ["vJoy 1"]);
        assert!(devices.has_valid());
        let _ = fs::remove_dir_all(&dir);
    }
}
