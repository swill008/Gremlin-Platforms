// SPDX-License-Identifier: GPL-3.0-only

//! DEV-DB: the names a known stick gives its inputs, for the screens that show them:
//! Python's `DeviceDatabase().get_mapping_by_uuid(guid).input_name((type, id))`, over the
//! core device database, the device list (the stick's vendor and product id, which Python
//! read from the driver by id) and the setting Options > Input names.
//!
//! The pages' own ports (`LayoutWorld::input_name`, the Hardware page's `DeviceFacts.names`,
//! the viewer's `ViewerOwners::input_name`, `binding_summary::InputName`) are answered by
//! [`AppInputNames::input_name`]; the ones that also need other owners are listed on page 14
//! (DEV-DB) for the switch (J3).

// TEMP (TMP-300): removed at J3 (the switch; nothing builds it before it)
#![cfg_attr(
    not(test),
    allow(dead_code, reason = "built at the switch (J3), TMP-300")
)]

use std::sync::Arc;

use gremlin_core::config::Config;
use gremlin_core::device_aliases::id_upper;
use gremlin_core::device_database::{DeviceDatabase, DeviceMapping, DisplayMode, DISPLAY_MODE};
use gremlin_core::event::InputType;

use crate::alias_port::json_of;
use crate::runtime::devices::DeviceList;

/// The vendor and product id of a device (`DILL.get_device_information_by_guid`).
pub(crate) trait DeviceIds: Send + Sync {
    /// `guid`: upper case with dashes.
    fn ids_of(&self, guid: &str) -> Option<(i64, i64)>;
}

impl DeviceIds for DeviceList {
    fn ids_of(&self, guid: &str) -> Option<(i64, i64)> {
        self.device_by_guid(guid)
            .map(|d| (i64::from(d.vendor_id), i64::from(d.product_id)))
    }
}

pub(crate) struct AppInputNames {
    database: Arc<DeviceDatabase>,
    devices: Arc<dyn DeviceIds>,
    config: Arc<Config>,
}

impl AppInputNames {
    pub(crate) fn new(
        database: Arc<DeviceDatabase>,
        devices: Arc<dyn DeviceIds>,
        config: Arc<Config>,
    ) -> Arc<Self> {
        Arc::new(Self {
            database,
            devices,
            config,
        })
    }

    /// `get_mapping_by_uuid(guid)`: `None` for text that is no id, a device the list does
    /// not hold or one the database has no mapping for.
    pub(crate) fn mapping_of(&self, guid: &str) -> Option<DeviceMapping> {
        let key = id_upper(guid)?;
        let (vendor, product) = self.devices.ids_of(&key)?;
        self.database.get_mapping(vendor, product)
    }

    /// Options > Input names, read now (Python reads it on each name). A setting that
    /// can't be read formats like any other unknown value: the base name.
    fn mode(&self) -> DisplayMode {
        let (s, g, n) = DISPLAY_MODE;
        self.config
            .value(s, g, n)
            .map_or(DisplayMode::Other, |v| DisplayMode::of(&json_of(v)))
    }

    /// `get_mapping_by_uuid(guid).input_name((kind, id))`; `None` when the device has no
    /// mapping.
    pub(crate) fn input_name(&self, guid: &str, kind: InputType, id: i64) -> Option<String> {
        self.mapping_of(guid)?.input_name(kind, id, self.mode())
    }

    /// The same for a type given by its profile name ("axis", "button", "hat"); `None` for
    /// another word.
    pub(crate) fn input_name_of_kind(&self, guid: &str, kind: &str, id: i64) -> Option<String> {
        self.input_name(guid, InputType::from_name(kind).ok()?, id)
    }
}

#[cfg(test)]
mod tests;
