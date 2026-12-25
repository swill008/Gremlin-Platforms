// SPDX-License-Identifier: GPL-3.0-only

//! The port the page asks of the rest of the program ([`ModulesWorld`]): the app implements it, the
//! tests use fakes.

use std::path::{Path, PathBuf};

use gremlin_core::module_file_io::ModuleFileDamaged;
use gremlin_core::modules::{Claim, Kind};
use serde_json::Value;

use crate::driver_input_window::{DeviceInfo, Key, OscItem};
use crate::module_window::{CantSend, PhysicalDevice, UsageReport, VJoyDevice, VJoyUse, Wire};

/// What the page asks of the rest of the program, until each owner is built in Rust.
pub trait ModulesWorld: Send + Sync {
    // ---- devices and their photos ----
    /// `device_initialization.physical_devices()`.
    fn physical_devices(&self) -> Vec<PhysicalDevice>;
    /// `device_initialization.vjoy_devices()`.
    fn vjoy_devices(&self) -> Vec<VJoyDevice>;
    /// `HardwareProfile.profilePhotoUrl(name)` for the device with `guid`.
    fn photo(&self, name: &str, guid: &str) -> String;
    /// [`Self::photo`] over the device's module document the caller already read, so one build
    /// reads the file once.
    fn photo_from(&self, name: &str, guid: &str, doc: &gremlin_core::owners::Doc) -> String;
    /// `device_initialization.joystick_devices()` as (name, guid): the plugged-in sticks.
    fn joystick_devices(&self) -> Vec<(String, String)>;
    /// `device_aliases.display_name(key, raw)`.
    fn display_name(&self, key: &str, raw: &str) -> String;
    /// The device's controls (03 S151): its live list when plugged in, else the folder's;
    /// `None` for a device that is neither plugged in nor set up here. `name` ("" when not
    /// known) finds the folder of a device whose id changed (03 S109).
    fn device_info(&self, guid: &str, name: &str) -> Option<DeviceInfo>;
    /// `hardware.plugged_in(guid, name)`.
    fn device_connected(&self, guid: &str, name: &str) -> bool;
    // ---- the open profile and the output module ----
    /// `module_model._profile_wire_maps()`.
    fn wires(&self) -> Vec<Wire>;
    /// `output.cant_send_bindings()`.
    fn cant_send_bindings(&self) -> Vec<CantSend>;
    /// What sends to each vJoy (number, device id) and which used outputs its output module
    /// doesn't claim (03 S159).
    fn vjoy_uses(&self, vjoys: &[(i64, String)]) -> Vec<VJoyUse>;
    /// [`wires`](Self::wires), [`cant_send_bindings`](Self::cant_send_bindings) and
    /// [`vjoy_uses`](Self::vjoy_uses) from one walk of the open profile's usages (what a card
    /// build or refresh asks). The default asks the three one by one.
    fn usage_report(&self, vjoys: &[(i64, String)]) -> UsageReport {
        UsageReport {
            wires: self.wires(),
            cant_send: self.cant_send_bindings(),
            vjoy_uses: self.vjoy_uses(vjoys),
        }
    }
    /// `output.vjoy_in_use_elsewhere(id)`.
    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool;
    /// The identity of the current profile.
    fn profile_id(&self) -> u64;
    /// True while a profile runs.
    fn runtime_active(&self) -> bool;
    /// `registry.resolve_vjoy_id(name, guid)`; 0 when the module has none.
    fn resolve_vjoy_id(&self, name: &str, guid: &str) -> i64;
    /// `output.vjoy_state(vjoy_id, claim)`: the claimed outputs' values, as the snapshot
    /// [`dest_last_change`](Self::dest_last_change) compares.
    fn vjoy_state(&self, vjoy_id: i64, claim: &Claim) -> Value;
    /// `gate.dest_last_change(prev, snap)`: the (kind, id) that changed.
    fn dest_last_change(&self, prev: &Value, snap: &Value) -> Option<(String, i64)>;
    /// `gate.status_last_from_hid(direction)`.
    fn last_from_hid(&self, direction: &str) -> bool;
    // ---- names, tables and the keyboard ----
    /// `axis_names.short_name(number)`.
    fn axis_short(&self, number: i64) -> String;
    /// `osc_persist.osc_address(type_of(kind), hid)`; "" for no OSC rows.
    fn osc_address(&self, kind: &str, hid: i64) -> String;
    /// `claim._osc_uid(kind, number)`: the OSC input's uid.
    fn osc_uid_of(&self, kind: Kind, number: u32) -> Option<String>;
    /// `OscDevice().rows.rows()`.
    fn osc_items(&self) -> Vec<OscItem>;
    /// The keys the keyboard load walks, in its order.
    fn keyboard_listed(&self) -> Vec<Key>;
    /// `keyboard.key_from_code(scan, extended)`.
    fn key_from_code(&self, scan: i64, extended: bool) -> Option<Key>;
    /// `module_model._typing_in_a_text_box()`.
    fn typing_in_a_text_box(&self) -> bool;
    // ---- program seams ----
    /// The one owner of a device's names (LG19; the app answers from the held layouts): the
    /// names waiting for File > Save Profile, key by key (`""`: waiting to be removed).
    fn waiting_names(&self, _guid: &str, _name: &str) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Holds one name with the owner (a rename); `""` removes it.
    fn hold_name(&self, _guid: &str, _name: &str, _key: &str, _text: &str) {}
    /// A Configure Module Save wrote the device's waiting names into its module file.
    fn names_written(&self, _guid: &str, _name: &str) {}
    /// `persist_log(line)`.
    fn persist_log(&self, line: &str);
    /// `signal.configChanged.emit()`.
    fn config_changed(&self);
    /// `activity_log.trace(action, window, function, path, result)`.
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str);
    /// `module_file.report_refused(error)`: the refused-save message in the error dialog
    /// (`module_file_io::refused_report(error)` is its text).
    fn report_refused(&self, error: &ModuleFileDamaged);
    /// What the Qt toolkit printed when a slot's `int` result overflowed (see
    /// [`ModulesBackend::slot_overflow`]).
    fn slot_overflow(&self, value: &str, past_64_bits: bool);
    /// `window_placement.split_ratio("home", old)`.
    fn split_ratio(&self, old: f64) -> f64;
    /// `window_placement.save_split("home", ratio)`.
    fn save_split(&self, ratio: f64) -> Result<(), String>;
    /// `logical_device_file.path()`.
    fn logical_file(&self) -> PathBuf;
    // ---- the store's import and undo half (not in core yet: J2W9A-IMPORT-STORE) ----
    /// The store-only slots that stand on `store.import_choices`, `import_file`,
    /// `resolve_import_source`, `can_undo_file_import`, `drop_file_import_undo`,
    /// `undo_file_import`, `move_aside`, `hardware_profile.delete_preview`,
    /// `delete_device` and `delete_module_file`: `module_file_names`, `import_module_file`,
    /// `import_can_undo`, `drop_import_undo`, `import_undo_question`, `undo_last_import`,
    /// `undo_last_import_anyway`, `delete_preview`,
    /// `delete_device`, `start_fresh`, `delete_module_file`. `Value::Null` for any other.
    fn store_call(&self, name: &str, args: &[&str]) -> Value;
}
