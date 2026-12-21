// SPDX-License-Identifier: GPL-3.0-only

//! The module layer: hardware -> input module -> wiring -> output module -> driver.
//!
//! - Module files (`gremlin/modules/registry.py`, `claim.py`, `store.py` lookup):
//!   [`Module`], [`read_modules`], [`for_device`], [`Claim`].
//! - Input modules (`gremlin/modules/runtime.py`, `gate.py`): [`InputGate`], the claim
//!   check the input thread makes before the wiring (06 S100); [`Calibrations`], the
//!   curve applied to a raw axis on the way in (`gremlin/modules/calibration.py`,
//!   `event_handler._apply_calibration`, `util.with_center_calibration`).
//!   [`InputModules`] holds both for the input thread.
//! - The output module (`gremlin/modules/output.py`): [`OutputModule`] between the actions
//!   ([`VJoyWriter`], [`XboxWriter`]) and the drivers ([`VJoyDevices`], [`XboxPads`]): vJoy
//!   claims, opening and holding devices, the keep-alive Run timer (06 S54), the Xbox
//!   pads that are on, nothing sent while stopped (06 S4).
//!
//! The Logical Device and OSC need no claim (03 S90b): their events pass the gate. No UI,
//! no driver: the app implements [`VJoyDevices`] and [`XboxPads`] over `drivers`.

/// OSC's device id (`gremlin/modules/ids.py` `OSC`).
pub const UUID_OSC: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";

/// A device's module file and id file in its folder (`store.MODULE_FILE`, `ID_FILE`).
pub const MODULE_FILE: &str = "module.json";

pub const ID_FILE: &str = "device.json";

/// The program's own folders in the modules folder, never a device's (`store.RESERVED`).
pub const RESERVED: [&str; 6] = [
    "cache",
    "templates",
    "library",
    "recovery",
    "imported",
    "backup",
];

mod calibration;
mod claims;
mod device;
mod files;
mod folders;
mod gate;
mod input;
mod names;
mod notices;
mod output;
mod output_write;
mod script;

pub use calibration::{
    default_calibration, CalibrationFallback, Calibrations, Curve, CurveProblem,
};
pub use claims::{claim_allows_key, guid_key, key_id, kind_of, stored_guid_key, Claim, Kind};
pub(crate) use device::strip_twin_number;
pub use device::{
    numbered_folder_name, numbered_name_of_folder, or_unnamed, ConnectedVJoy, DeviceContext,
    UNNAMED_DEVICE, UUID_XBOX_TAB,
};
pub(crate) use files::same_name;
pub use files::{folder_name_for, norm_id, read_modules, Module};
pub(crate) use folders::fits_stick;
pub use folders::{
    device_dirs, dir_of_id, find_device_dir, for_device, for_device_in, known_controls,
    read_folders, read_json_quiet, stored_axis_ids, stored_controls, unique_name,
    why_name_not_used, DeviceDir, FolderEntry, KnownControls,
};
pub use gate::{always_forwarded, ConnectedDevice, GateSources, InputGate};
pub use input::{dest_last_change, InputModules};
pub use names::{
    is_gremlin_xbox_name, is_internal_input_name, is_output_name, module_direction, plain_slug,
    vjoy_id_from_name, xbox_pad_name, xbox_pad_of, Direction,
};
pub use notices::{
    default_control_label, global_control_label, ControlLabeler, Notice, NoticeSink, TraceTap,
};
pub use output::{OpenError, OutputModule, VJoyDevices, WriteOutcome, XboxPads, KEEP_ALIVE};
pub use script::{ScriptAxis, ScriptButton, ScriptDevice, ScriptHat, ScriptVJoy, VJoyFailed};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod parity_tests;
