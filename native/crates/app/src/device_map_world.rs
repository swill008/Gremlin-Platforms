// SPDX-License-Identifier: GPL-3.0-only

//! Feature `qt`: what the Device Mapping Editor's pairing reads of the program
//! (`gremlin_ui::backends::device_map_pairing::DeviceMapWorld`): the open profile, the device
//! list, the Output module's claims and the module store's file names.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Weak};

use gremlin_core::dest_text::DestFacts;
use gremlin_core::device_pack::PackStore;
use gremlin_core::modules::{guid_key, KnownControls};
use gremlin_core::pairing::guid_text;
use gremlin_core::profile_xml::Profile;
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::device_map_pairing::{DeviceMapWorld, IdSets};
use serde_json::Value;

use crate::library_store::LibraryStore;
use crate::monitor_tap::Dest;
use crate::profile_host::ProfileHost;
use crate::runtime::devices::{DeviceInfo, DeviceList};
use crate::test_mode::Engine;

/// The pairing's world over the program's owners.
pub(crate) struct ProgramDeviceMapWorld {
    engine: Weak<Engine>,
    facts: Arc<dyn UsageFacts + Send + Sync>,
    devices: Arc<DeviceList>,
    profile: Arc<ProfileHost>,
    store: Arc<LibraryStore>,
    owners: Arc<crate::program_owners::ProgramOwners>,
    /// Which controls a device has, plugged in or not (03 S151).
    controls: Arc<crate::known_controls::DeviceControls>,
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
            controls: engine.device_controls(Arc::clone(&devices)),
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

/// The pool's buttons, axes and hats of a device's known controls (07 S46, 03 S151).
fn known_id_sets(known: KnownControls) -> IdSets {
    let ids = |list: Vec<u32>| list.into_iter().map(i64::from).collect();
    (ids(known.buttons), ids(known.axes), ids(known.hats))
}

impl DeviceMapWorld for ProgramDeviceMapWorld {
    /// The profile is copied, so the owner's lock is not held while the pairing reads (it
    /// asks for names, which read the profile too).
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>)) {
        let document = self.profile.with_open(|model| model.document().clone());
        read(Some(&document));
    }

    /// Only what the device's inputs' uses read is copied (`slice_for_uses`), not the whole
    /// document: this runs for every card build.
    fn with_device_profile(&self, uid: &str, read: &mut dyn FnMut(Option<&Profile>)) {
        let slice = self.profile.with_open(|model| {
            gremlin_core::usages::slice_for_uses(model.document(), &|input| {
                guid_text(&input.device_id).as_deref() == Some(uid)
            })
        });
        read(Some(&slice));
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

    /// The one naming rule's answer for the open profile (02 S151).
    fn device_name(&self, guid: &str) -> String {
        self.profile.device_name(guid, "")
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

    /// The device's controls for the pool (07 S46): what the device reports; when it isn't
    /// plugged in, what its folder knows of it (03 S151). Live input stays with
    /// [`Self::connected_ids`].
    fn reported_ids(&self, guid: &str) -> IdSets {
        if let Some(info) = self.connected(guid) {
            return Self::ids_of(&info);
        }
        let name = self.profile.device_name(guid, "");
        self.controls
            .of(guid, &name)
            .map(known_id_sets)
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

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::modules::known_controls;

    /// 07 S46 (D-OFFLINE-EDIT): a device that isn't plugged in fills the pool from what its
    /// folder knows (device.json's counts and axis ids), not from nothing. Fails on the old
    /// code: `reported_ids` answered only from the live list, so the pool was empty.
    #[test]
    fn the_pool_of_an_unplugged_device_is_its_known_controls() {
        let dir = std::env::temp_dir().join(format!("map-pool-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("device.json"),
            serde_json::json!({"format": 1, "id": "AAAA", "name": "Pilot", "controls":
                {"buttons": 3, "axes": 2, "hats": 1, "axisIds": [1, 7]}})
            .to_string(),
        )
        .unwrap();
        let sets = known_id_sets(known_controls(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(sets, (vec![1, 2, 3], vec![1, 7], vec![1]));
    }
}
