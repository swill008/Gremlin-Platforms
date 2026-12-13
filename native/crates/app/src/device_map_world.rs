// SPDX-License-Identifier: GPL-3.0-only

//! J3 (feature `qt`): what the Device Mapping Editor's pairing reads of the program
//! (`gremlin_ui::backends::device_map_pairing::DeviceMapWorld`): the open profile, the device
//! list, the Output module's claims and the module store's file names. Python:
//! `rust_install._DeviceMapBackend` over `gremlin.pairing`, `store` and `hardware_profile`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Weak};

use gremlin_core::dest_text::DestFacts;
use gremlin_core::device_pack::PackStore;
use gremlin_core::modules::guid_key;
use gremlin_core::profile_xml::Profile;
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::device_map_pairing::{DeviceMapWorld, IdSets};
use serde_json::Value;

use crate::library_store::LibraryStore;
use crate::monitor_tap::Dest;
use crate::profile_host::ProfileHost;
use crate::runtime::devices::{DeviceInfo, DeviceList};
use crate::test_mode::Engine;
use crate::xbox_wiring::ProgramNames;

/// The pairing's world over the program's owners.
pub(crate) struct ProgramDeviceMapWorld {
    engine: Weak<Engine>,
    facts: Arc<dyn UsageFacts + Send + Sync>,
    devices: Arc<DeviceList>,
    profile: Arc<ProfileHost>,
    store: Arc<LibraryStore>,
    owners: Arc<crate::program_owners::ProgramOwners>,
    names: ProgramNames,
}

impl ProgramDeviceMapWorld {
    pub(crate) fn new(
        engine: &Arc<Engine>,
        devices: Arc<DeviceList>,
        profile: Arc<ProfileHost>,
        store: Arc<LibraryStore>,
        owners: Arc<crate::program_owners::ProgramOwners>,
    ) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            facts: engine.program_facts(),
            names: ProgramNames::new(Some(Arc::clone(&devices)), Arc::clone(&profile)),
            devices,
            profile,
            store,
            owners,
        }
    }

    /// `hardware.device_info(guid)`: the connected device with this id.
    fn connected(&self, guid: &str) -> Option<DeviceInfo> {
        let key = guid_key(guid);
        if key.is_empty() {
            return None;
        }
        self.devices
            .physical_devices()
            .into_iter()
            .chain(self.devices.vjoy_devices())
            .find(|d| guid_key(&d.guid) == key)
    }

    /// `store.device_input_ids`: the buttons, axes and hats a device reports.
    fn ids_of(info: &DeviceInfo) -> IdSets {
        (
            (1..=i64::from(info.button_count)).collect(),
            info.axes.iter().map(|a| i64::from(*a)).collect(),
            (1..=i64::from(info.hat_count)).collect(),
        )
    }
}

impl DeviceMapWorld for ProgramDeviceMapWorld {
    /// The profile is copied, so the owner's lock is not held while the pairing reads (it
    /// asks for names, which read the profile too).
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>)) {
        let document = self.profile.with_open(|model| model.document().clone());
        read(Some(&document));
    }

    fn facts(&self) -> Arc<dyn UsageFacts> {
        let facts: Arc<dyn UsageFacts> = self.facts.clone();
        facts
    }

    /// `pairing._vjoy_guid(vjoy_id)`: the vJoy device's id, "" when it is not listed.
    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        self.devices
            .vjoy_devices()
            .into_iter()
            .find(|d| i64::from(d.vjoy_id) == vjoy_id)
            .map(|d| d.guid)
            .unwrap_or_default()
    }

    fn device_name(&self, guid: &str) -> String {
        self.names.device_name(guid)
    }

    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.engine
            .upgrade()
            .map(|e| Dest(&e.output_module()).vjoy_module_name(vjoy_id))
            .unwrap_or_default()
    }

    fn vjoy_claim(&self, vjoy_id: i64) -> Value {
        self.engine
            .upgrade()
            .map(|e| Dest(&e.output_module()).vjoy_claim(vjoy_id))
            .unwrap_or_else(|| Value::Object(serde_json::Map::new()))
    }

    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        PackStore::module_file(&*self.store, name, guid)
    }

    fn reported_ids(&self, guid: &str) -> IdSets {
        self.connected(guid)
            .map(|info| Self::ids_of(&info))
            .unwrap_or_default()
    }

    fn connected_ids(&self, guid: &str) -> Option<IdSets> {
        self.connected(guid).map(|info| Self::ids_of(&info))
    }

    /// `hardware_profile._osc_names(guid)`: {"btn:1": "/fire"} for OSC's own id; {} for any
    /// other device (`osc_persist.osc_addresses`).
    fn osc_names(&self, guid: &str) -> BTreeMap<String, String> {
        use gremlin_core::event::InputType;
        if guid_key(guid) != guid_key(gremlin_core::modules::UUID_OSC) {
            return BTreeMap::new();
        }
        self.owners
            .osc
            .rows()
            .into_iter()
            .filter_map(|row| {
                let word = match row.input_type {
                    InputType::JoystickAxis => "axis",
                    InputType::JoystickHat => "hat",
                    InputType::JoystickButton => "btn",
                    _ => return None,
                };
                Some((format!("{word}:{}", row.input_id), row.label))
            })
            .collect()
    }

    fn profile_generation(&self) -> u64 {
        // The notices that change what drives what (`hardware_world`'s hook), and the profile
        // that is open.
        crate::hardware_world::profile_generation().wrapping_add(self.profile.serial())
    }
}
