// SPDX-License-Identifier: GPL-3.0-only

//! DEV-DB: the program's [`AliasPort`], what `gremlin_core::device_aliases::DeviceAliases`
//! asks of the other owners, answered over the Rust ones: the settings (`Config`), the device
//! list (`DeviceList`: names, plugged-in sticks) and the module store (`StoreHost`: the
//! device's folder). It is the Rust form of `gremlin/device_aliases._Hooks`.
//!
//! The seams the owner's own tests fake are the traits [`AliasDevices`] and [`AliasStore`];
//! the settings are a real `Config` over a temporary folder in the tests.
//!
//! Hooking up (J3): the device scan's end calls `DeviceAliases::scanned()`
//! ([`AppAliasPort::connect_device_change`] only notes that the owner listens), and the
//! settings' change notice calls `settings_changed()` (Python's `Configuration` change
//! signal reached `_settings_changed`); see page 14 DEV-DB.

#![cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_core::config::{Config, PropertyType, Value};
use gremlin_core::device_aliases::{
    python_uuid, uuid_text, AliasPort, Level, GROUP, NAME, SECTION,
};
use gremlin_core::device_database::DISPLAY_MODE;
use gremlin_core::error::Result;
use gremlin_core::event::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use gremlin_core::modules::{guid_key, UUID_OSC, UUID_XBOX_TAB};
use gremlin_core::store_host::StoreHost;
use serde_json::{json, Map, Value as Json};

use crate::runtime::devices::DeviceList;

/// What the aliases ask of the device list (`device_initialization`).
pub(crate) trait AliasDevices: Send + Sync {
    /// `device_name(uid)`: "" for none. `guid`: upper case with dashes, or other text.
    fn device_name(&self, guid: &str) -> String;
    /// `shown_name(uid)`.
    fn shown_name(&self, guid: &str) -> String;
    /// `device_for_uuid(uid).is_virtual`; `None` for a device not in the list.
    fn is_virtual(&self, guid: &str) -> Option<bool>;
    /// The ids of `joystick_devices()` (upper case with dashes).
    fn joystick_guids(&self) -> Vec<String>;
}

impl AliasDevices for DeviceList {
    fn device_name(&self, guid: &str) -> String {
        DeviceList::device_name(self, guid)
    }

    fn shown_name(&self, guid: &str) -> String {
        DeviceList::shown_name(self, guid)
    }

    fn is_virtual(&self, guid: &str) -> Option<bool> {
        self.device_by_guid(guid).map(|d| d.is_virtual())
    }

    fn joystick_guids(&self) -> Vec<String> {
        self.joystick_devices()
            .into_iter()
            .map(|d| d.guid)
            .collect()
    }
}

/// What the aliases ask of the module store (`store.rename_device_dir`, `sync_dir_name`).
pub(crate) trait AliasStore: Send + Sync {
    fn rename_device_dir(&self, name: &str, uid: &str, shown: &str) -> (bool, String);
    fn sync_dir_name(&self, name: &str, uid: &str);
}

impl AliasStore for StoreHost {
    fn rename_device_dir(&self, name: &str, uid: &str, shown: &str) -> (bool, String) {
        StoreHost::rename_device_dir(self, name, uid, shown)
    }

    fn sync_dir_name(&self, name: &str, uid: &str) {
        StoreHost::sync_dir_name(self, name, uid);
    }
}

pub(crate) struct AppAliasPort {
    config: Arc<Config>,
    devices: Arc<dyn AliasDevices>,
    store: Arc<dyn AliasStore>,
    listening: AtomicBool,
}

impl AppAliasPort {
    pub(crate) fn new(
        config: Arc<Config>,
        devices: Arc<dyn AliasDevices>,
        store: Arc<dyn AliasStore>,
    ) -> Arc<Self> {
        Arc::new(Self {
            config,
            devices,
            store,
            listening: AtomicBool::new(false),
        })
    }

    /// Whether the owner asked to hear the device scans (the program calls `scanned()` after
    /// each scan whether or not it did).
    #[cfg(test)]
    pub(crate) fn listens_to_scans(&self) -> bool {
        self.listening.load(Ordering::SeqCst)
    }
}

/// A device id as the device list keys it: `_uid(text)` is a UUID when the text reads as
/// one (the list's form is upper case with dashes), else the text itself.
pub(crate) fn list_key(uid: &str) -> String {
    python_uuid(uid).map_or_else(|| uid.to_owned(), |n| uuid_text(n).to_uppercase())
}

/// A setting as JSON (`json.dumps(value, default=str)`).
pub(crate) fn json_of(value: Value) -> Json {
    match value {
        Value::Text(t) | Value::Path(t) => Json::String(t),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::Bool(b) => Json::Bool(b),
        Value::Hat(h) => json!(format!("{h:?}")),
        Value::Json(j) => j,
    }
}

impl AliasPort for AppAliasPort {
    fn exists(&self) -> Result<bool> {
        Ok(self.config.exists(SECTION, GROUP, NAME))
    }

    fn register(&self) -> Result<()> {
        self.config.register(
            SECTION,
            GROUP,
            NAME,
            PropertyType::List,
            Value::Json(json!([])),
            "Friendly display names for devices and inputs.",
            Map::new(),
            false,
        )
    }

    fn value(&self) -> Result<Json> {
        self.config.value(SECTION, GROUP, NAME).map(json_of)
    }

    fn set(&self, rows: &Json) -> Result<()> {
        self.config
            .set(SECTION, GROUP, NAME, Value::Json(rows.clone()))
    }

    fn input_names(&self) -> Json {
        let (s, g, n) = DISPLAY_MODE;
        self.config.value(s, g, n).map_or(Json::Null, json_of)
    }

    fn shown_name(&self, uid: &str) -> Result<String> {
        Ok(self.devices.shown_name(&list_key(uid)))
    }

    fn device_name(&self, uid: &str) -> Result<String> {
        Ok(self.devices.device_name(&list_key(uid)))
    }

    fn is_virtual(&self, uid: &str) -> Result<Option<bool>> {
        Ok(self.devices.is_virtual(&list_key(uid)))
    }

    fn is_fixed_id(&self, uid: &str) -> Result<bool> {
        let key = guid_key(uid);
        Ok(
            [UUID_KEYBOARD, UUID_OSC, UUID_LOGICAL_DEVICE, UUID_XBOX_TAB]
                .iter()
                .any(|fixed| guid_key(fixed) == key),
        )
    }

    fn joystick_uids(&self) -> Result<Vec<String>> {
        Ok(self
            .devices
            .joystick_guids()
            .iter()
            .map(|guid| python_uuid(guid).map_or_else(|| guid.clone(), uuid_text))
            .collect())
    }

    fn rename_device_dir(
        &self,
        device_name: &str,
        uid: &str,
        shown: &str,
    ) -> Result<std::result::Result<(bool, String), String>> {
        Ok(Ok(self.store.rename_device_dir(device_name, uid, shown)))
    }

    fn sync_dir_name(&self, name: &str, uid: &str) -> Result<std::result::Result<(), String>> {
        self.store.sync_dir_name(name, uid);
        Ok(Ok(()))
    }

    fn connect_device_change(&self) -> std::result::Result<(), String> {
        self.listening.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn log(&self, level: Level, text: &str) {
        match level {
            Level::Warning => log::warn!(target: "system", "{text}"),
            Level::Debug => log::debug!(target: "system", "{text}"),
            Level::Exception => log::error!(target: "system", "{text}"),
        }
    }
}

#[cfg(test)]
mod tests;
