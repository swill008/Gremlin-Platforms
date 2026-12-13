// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-FACTS (J3): what the main window's identifiers, devices and Logical Device selector
//! read from the program: the input labels, the OSC labels, the shown device names, the
//! hardware counts, the device database's mapping and the profile's input descriptions.
//! Python read them through `references.input_label`, `osc_persist.osc_label`,
//! `device_aliases.display_name`, `hardware.device_info`, `DeviceDatabase().get_mapping`
//! and `LogicalDevice()`; here they come from the owners of the Rust program, answering as
//! Python did (spec page 14, the main window's labels and names).
//!
//! [`MainFacts`] implements the three ports `gremlin_ui` asks for ([`DeviceFacts`],
//! [`DeviceInputFacts`], [`LogicalFacts`]) over a small private [`World`], so the tests drive
//! the rules over fakes; [`AppWorld`] is the program's: the device list, the open profile,
//! the program's device names ([`crate::device_names::program`]), the Logical Device and OSC
//! rows and the key table ([`crate::program_owners::program`]).

#![cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::device_aliases::{id_upper, DeviceAliases};
use gremlin_core::device_database::DeviceMapping;
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::health;
use gremlin_core::logical_rows::LogicalRow;
use gremlin_core::modules::guid_key;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::profile_model::InputKey;
use gremlin_core::references::{self, IdKey};
use gremlin_core::sync::lock;
use gremlin_core::wiring::LogicalDevice;
use gremlin_ui::main_window::device::{
    uuid_text, DeviceFacts, DeviceInfo, DeviceInputFacts, LogicalFacts, LogicalInput,
};
use gremlin_ui::main_window::PyError;

use crate::profile_host::ProfileHost;
use crate::runtime::devices::DeviceList;

// ---- what the facts read ------------------------------------------------------------------

/// The owners behind the facts: one method per thing Python asked of another module.
pub(crate) trait World: Send + Sync {
    /// `hardware.device_info(guid)` of a connected device (`guid`: any form of the id);
    /// `None` for a device that is not connected.
    fn device_info(&self, guid: &str) -> Option<DeviceInfo>;
    /// `device_initialization.shown_name(guid)`: the name before any alias.
    fn device_name(&self, guid: &str) -> String;
    /// `device_aliases.display_name(key, default)`.
    fn alias(&self, key: &str, default: &str) -> String;
    /// `DeviceDatabase().get_mapping_by_uuid(guid)`: `None` for a device it has no mapping
    /// for.
    fn mapping_of(&self, guid: &str) -> Option<DeviceMapping>;
    /// `mapping.input_name((kind, id))` under Options > Input names.
    fn mapped_name(&self, mapping: &DeviceMapping, kind: InputType, id: i64) -> Option<String>;
    /// `osc_rows().by_number(kind, id).label`.
    fn osc_row_label(&self, kind: InputType, id: i64) -> Option<String>;
    /// `LogicalDevice().inputs_of_type(types)`.
    fn logical_inputs(&self, types: &[InputType]) -> Vec<LogicalRow>;
    /// A key's name on the program's keyboard layout ("" when it has none).
    fn key_name(&self, scan: u32, extended: bool) -> String;
    /// The open profile's input: `None` when it has none, else its `action_name`.
    fn input_action_name(&self, guid: &str, kind: InputType, id: i64, mode: &str)
        -> Option<String>;
}

/// `ValueError` as `uuid.UUID(text)` raises it.
fn bad_uuid() -> PyError {
    PyError::new("ValueError", "badly formed hexadecimal UUID string")
}

/// `str.capitalize` of an input type's name (ASCII words).
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

/// `references._DEVICE_DB_TYPES`: the inputs the device database names.
fn database_type(kind: InputType) -> bool {
    matches!(
        kind,
        InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat
    )
}

/// The facts of the main window.
pub(crate) struct MainFacts {
    world: Arc<dyn World>,
    /// `Device._device_mapping`s: what `load_mapping` found, by device (`guid_key`).
    mappings: Mutex<HashMap<String, Option<DeviceMapping>>>,
}

impl MainFacts {
    pub(crate) fn new(world: Arc<dyn World>) -> Self {
        Self {
            world,
            mappings: Mutex::new(HashMap::new()),
        }
    }

    /// The facts over the program's owners.
    pub(crate) fn over_program(
        devices: Option<Arc<DeviceList>>,
        profile: Arc<ProfileHost>,
    ) -> Self {
        Self::new(Arc::new(AppWorld { devices, profile }))
    }

    /// `references.input_label(type, id, device, mapping)`: the program's one input naming.
    fn label_with(
        &self,
        input_type: InputType,
        input_id: &IdKey,
        mapping: Option<&DeviceMapping>,
    ) -> String {
        let plain = references::input_label(&KeyNames(&*self.world), input_type, input_id);
        let (Some(mapping), IdKey::Num(id), true) = (mapping, input_id, database_type(input_type))
        else {
            return plain;
        };
        // A mapping that cannot name it shows the plain name (Python logs it on debug).
        self.world
            .mapped_name(mapping, input_type, *id)
            .unwrap_or(plain)
    }
}

impl DeviceFacts for MainFacts {
    /// `osc_persist.osc_label`: "OSC - <address>"; an input OSC's file lacks: "OSC - Button 3".
    fn osc_label(&self, input_type: InputType, input_id: i64) -> Result<String, PyError> {
        Ok(match self.world.osc_row_label(input_type, input_id) {
            Some(label) => format!("OSC - {label}"),
            None => format!("OSC - {} {input_id}", capitalize(input_type.name())),
        })
    }

    /// `device_names.shown_name`: the user's alias, else the device's own name.
    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        let upper = id_upper(guid).ok_or_else(bad_uuid)?;
        let own = self.world.device_name(&upper);
        Ok(self.world.alias(&uuid_text(guid), &own))
    }

    /// `references.input_label(type, id, device_guid)`: the device's database name applied.
    fn input_label(
        &self,
        input_type: InputType,
        input_id: &IdKey,
        guid: &str,
    ) -> Result<String, PyError> {
        let mapping = if database_type(input_type) {
            self.world.mapping_of(guid)
        } else {
            None
        };
        Ok(self.label_with(input_type, input_id, mapping.as_ref()))
    }

    /// `hardware.device_info(guid)`: `ValueError` for a device that is not connected.
    fn device_info(&self, guid: &str) -> Result<DeviceInfo, PyError> {
        id_upper(guid).ok_or_else(bad_uuid)?;
        self.world
            .device_info(guid)
            .ok_or_else(|| PyError::new("ValueError", format!("Device {guid} is not connected")))
    }

    /// `DeviceDatabase().get_mapping(hardware.device_info(guid))`, kept for the device's
    /// input names.
    fn load_mapping(&self, guid: &str) -> Result<(), PyError> {
        self.device_info(guid)?;
        let mapping = self.world.mapping_of(guid);
        lock(&self.mappings).insert(guid_key(guid), mapping);
        Ok(())
    }
}

impl DeviceInputFacts for MainFacts {
    /// `references.input_label(type, id, mapping=the device's mapping)`.
    fn mapped_input_label(
        &self,
        input_type: InputType,
        input_id: i64,
        guid: &str,
    ) -> Result<String, PyError> {
        let mapping = lock(&self.mappings).get(&guid_key(guid)).cloned().flatten();
        Ok(self.label_with(input_type, &IdKey::Num(input_id), mapping.as_ref()))
    }

    /// `_description_from_item(profile.get_input_item(...))`: `None` for no item.
    fn input_description(
        &self,
        guid: &str,
        input_type: InputType,
        input_id: i64,
        mode: &str,
    ) -> Result<Option<String>, PyError> {
        Ok(self
            .world
            .input_action_name(guid, input_type, input_id, mode))
    }
}

impl LogicalFacts for MainFacts {
    fn label_count(&self, types: &[InputType]) -> usize {
        self.world.logical_inputs(types).len()
    }

    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalInput> {
        self.world
            .logical_inputs(types)
            .iter()
            .map(|row| LogicalInput {
                choice_label: row.choice_label(),
                id: row.id,
                input_type: row.kind,
            })
            .collect()
    }

    /// `str(LogicalDevice().device_guid)`.
    fn device_guid(&self) -> String {
        UUID_LOGICAL_DEVICE.to_owned()
    }
}

// ---- key names for `references` ------------------------------------------------------------

/// What `references::input_label` reads besides the input: a key's name. Nothing else of the
/// program's facts is asked for an input's label.
struct KeyNames<'a>(&'a dyn World);

impl health::Facts for KeyNames<'_> {
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.0.key_name(scan_code, extended)
    }
    fn plugged(&self, _: &str, _: &str) -> bool {
        false
    }
    fn device_name(&self, _: &str) -> String {
        String::new()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        false
    }
    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _: u32, _: Kind) -> std::collections::BTreeSet<u32> {
        std::collections::BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        0
    }
    fn xbox_pad_label(&self, _: u32) -> String {
        String::new()
    }
    fn xbox_available(&self) -> bool {
        false
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        false
    }
    fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::default()
    }
}

// ---- the program's owners ---------------------------------------------------------------------

/// The program's user names for devices (`device_aliases`), kept once at start-up.
static ALIASES: OnceLock<Arc<DeviceAliases>> = OnceLock::new();

/// Keeps the program's device aliases (once): the shown names put the user's alias on top of
/// the device's own name. Called where `program_screens::install_device_names` made them.
// TEMP (TMP-740): removed at J3 (program.rs calls it after `install_device_names`; until then
// a shown name is the device's own name, never the user's alias)
#[allow(dead_code, reason = "shell/program.rs calls it at J3 (TMP-740)")]
pub(crate) fn set_aliases(aliases: Arc<DeviceAliases>) {
    let _ = ALIASES.set(aliases);
}

struct AppWorld {
    devices: Option<Arc<DeviceList>>,
    profile: Arc<ProfileHost>,
}

impl World for AppWorld {
    fn device_info(&self, guid: &str) -> Option<DeviceInfo> {
        let device = self.devices.as_ref()?.device_by_guid(&id_upper(guid)?)?;
        Some(DeviceInfo {
            axis_count: i64::try_from(device.axes.len()).unwrap_or(0),
            button_count: i64::from(device.button_count),
            hat_count: i64::from(device.hat_count),
            axis_indices: device.axes.iter().map(|a| i64::from(*a)).collect(),
            // `str(dill.GUID)`: upper case with dashes.
            guid_text: device.guid,
        })
    }

    fn device_name(&self, guid: &str) -> String {
        self.devices
            .as_ref()
            .map(|d| d.shown_name(guid))
            .unwrap_or_default()
    }

    fn alias(&self, key: &str, default: &str) -> String {
        match ALIASES.get() {
            Some(aliases) => aliases
                .display_name(key, default)
                .unwrap_or_else(|_| default.to_owned()),
            None => default.to_owned(),
        }
    }

    fn mapping_of(&self, guid: &str) -> Option<DeviceMapping> {
        crate::device_names::program()?.mapping_of(guid)
    }

    fn mapped_name(&self, mapping: &DeviceMapping, kind: InputType, id: i64) -> Option<String> {
        crate::device_names::program()?.name_in(mapping, kind, id)
    }

    fn osc_row_label(&self, kind: InputType, id: i64) -> Option<String> {
        let owners = crate::program_owners::program()?;
        owners.osc.by_number(kind, id).map(|row| row.label)
    }

    fn logical_inputs(&self, types: &[InputType]) -> Vec<LogicalRow> {
        crate::program_owners::program()
            .map(|owners| owners.logical.inputs_of_type(types))
            .unwrap_or_default()
    }

    fn key_name(&self, scan: u32, extended: bool) -> String {
        let Some(owners) = crate::program_owners::program() else {
            return String::new();
        };
        let mut keys = lock(&owners.keys);
        keys.key_from_code(&*owners.key_layout, scan, extended)
            .map(|key| key.name().to_owned())
            .unwrap_or_default()
    }

    fn input_action_name(
        &self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Option<String> {
        let key = InputKey::new(guid, kind, id, mode);
        self.profile
            .with_open(|model| model.input(&key).map(|input| input.action_name.clone()))
    }
}

#[cfg(test)]
mod tests;
