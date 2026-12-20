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

#![cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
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

/// The program's input names, made once at start-up (`program_screens::install_device_names`).
static PROGRAM: std::sync::OnceLock<Arc<AppInputNames>> = std::sync::OnceLock::new();

/// Keeps the program's input names (once).
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program builds it (feature qt)")
)]
pub(crate) fn set_program(names: Arc<AppInputNames>) {
    let _ = PROGRAM.set(names);
}

/// The program's input names (None before start-up built them): the main window's facts
/// (`main_facts`) read through it; the pages take [`port`] and the Viewer the names itself.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program calls it (feature qt)")
)]
pub(crate) fn program() -> Option<Arc<AppInputNames>> {
    PROGRAM.get().cloned()
}

/// The program's device aliases (the user's own names), made once at start-up.
static ALIASES: std::sync::OnceLock<Arc<gremlin_core::device_aliases::DeviceAliases>> =
    std::sync::OnceLock::new();

/// Keeps the program's device aliases (once).
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program builds it (feature qt)")
)]
pub(crate) fn set_program_aliases(aliases: Arc<gremlin_core::device_aliases::DeviceAliases>) {
    let _ = ALIASES.set(aliases);
}

/// The program's device aliases (None before start-up built them): the mode pill names a
/// device through them (04 S102).
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program calls it (feature qt)")
)]
pub(crate) fn program_aliases() -> Option<Arc<gremlin_core::device_aliases::DeviceAliases>> {
    ALIASES.get().cloned()
}

/// The names as the layout pages' port takes them: (device id, input type word, id).
#[cfg(feature = "qt")]
pub(crate) fn port(names: &Arc<AppInputNames>) -> crate::layout_pages::InputNamesPort {
    let names = Arc::clone(names);
    Arc::new(move |guid, kind, id| names.input_name_of_kind(guid, kind, id))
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

    /// `mapping.input_name((kind, id))` of a mapping already in hand (a `Device`'s own),
    /// under Options > Input names read now.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt program's main facts call it (feature qt)")
    )]
    pub(crate) fn name_in(
        &self,
        mapping: &DeviceMapping,
        kind: InputType,
        id: i64,
    ) -> Option<String> {
        mapping.input_name(kind, id, self.mode())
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
pub(crate) mod tests;
