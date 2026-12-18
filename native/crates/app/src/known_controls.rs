// SPDX-License-Identifier: GPL-3.0-only

//! The one owner of "which controls does this device have" (03 S151): what Windows lists while
//! the device is plugged in, else what its folder keeps ([`gremlin_core::modules::known_controls`]).
//! Every window asks it, so a device that isn't plugged in can be edited (03 S150). Whether a
//! device is plugged in is another question (03 S90a), asked only for live things.

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::module_folders::dir_id;
use gremlin_core::modules::{
    find_device_dir, guid_key, known_controls, norm_id, read_folders, stored_guid_key, DeviceDir,
    KnownControls, MODULE_FILE,
};

use crate::runtime::devices::{DeviceInfo, DeviceList};
use crate::store_env::Devices;

pub(crate) struct DeviceControls {
    devices: Arc<DeviceList>,
    /// The modules folder.
    modules: PathBuf,
    /// What the connected devices are now (which folder is a device's).
    context: Devices,
}

impl DeviceControls {
    pub(crate) fn new(devices: Arc<DeviceList>, modules: PathBuf, context: Devices) -> Arc<Self> {
        Arc::new(Self {
            devices,
            modules,
            context,
        })
    }

    /// The device with this id in the list now; any spelling of the id matches.
    pub(crate) fn connected(&self, guid: &str) -> Option<DeviceInfo> {
        let key = guid_key(guid);
        if key.is_empty() {
            return None;
        }
        self.devices
            .joystick_devices()
            .into_iter()
            .find(|d| guid_key(&d.guid) == key)
    }

    /// The device's controls: the live list, else what its folder keeps. None for a device with
    /// no id, or one that is neither plugged in nor set up here. `name` ("" when not known)
    /// finds the folder of a device whose id changed (03 S109).
    pub(crate) fn of(&self, guid: &str, name: &str) -> Option<KnownControls> {
        if let Some(live) = self.connected(guid) {
            return Some(KnownControls::full(
                live.axes,
                live.button_count,
                live.hat_count,
            ));
        }
        let folder = self.folder(guid, name)?;
        folder
            .join(MODULE_FILE)
            .is_file()
            .then(|| known_controls(&folder))
    }

    /// The folder that holds this id, else the one the lookup by name finds.
    fn folder(&self, guid: &str, name: &str) -> Option<PathBuf> {
        let wanted = norm_id(&stored_guid_key(guid));
        if wanted.is_empty() {
            return None;
        }
        let folders = read_folders(&self.modules);
        if let Some(own) = folders.iter().find(|f| norm_id(&dir_id(&f.path)) == wanted) {
            return Some(own.path.clone());
        }
        if name.trim().is_empty() {
            return None;
        }
        match find_device_dir(&folders, &(self.context)(), name, guid) {
            DeviceDir::Existing(found) => Some(found.path.clone()),
            DeviceDir::New(_) => None,
        }
    }
}
