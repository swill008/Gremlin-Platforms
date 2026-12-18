// SPDX-License-Identifier: GPL-3.0-only

//! LIB-VIEW: the vJoy Viewer's and the Device Mapping Editor's device list's Rust backend
//! (02 S122, D-01-OWNER-NOTICES), the [`ViewerBackend`] the models read through. It replaces
//! `rust_install._ViewerBackend`.
//!
//! The rules are `gremlin_core::module_pairing` (the source modules with vJoy wires, a
//! module's wired inputs, the Device Mapping Editor's list) and `gremlin_core::pairing` (which
//! vJoy devices a source sends to); this file turns their rows into the window's and keeps
//! what a claimed list read of a device until that list is dropped. What no Rust owner
//! has yet comes through [`ViewerOwners`]: the vJoy output module's state and holds, the
//! device list and its input names, the open profile's descriptions, the running program.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use gremlin_core::module_pairing::{
    claim_friendly, claim_of, device_map_rows, device_rows, ids, module_pair_rows,
    ModulePairingPort,
};
use gremlin_core::modules::guid_key;
use gremlin_core::pairing::{guid_text, mapped_rows};
use gremlin_core::sync::lock;

use crate::input_viewer_window::claimed::DeviceShape;
use crate::input_viewer_window::live_state::{LiveDevice, StateEntry};
use crate::input_viewer_window::{DeviceRow, Kind, MappedRow, ViewerBackend, ViewerRow};

/// What the viewer's backend takes from the program beyond the module lists.
pub trait ViewerOwners: ModulePairingPort {
    /// `_vjoy_ids_by_guid()`: (`guid_key` of the device, vJoy number) of each vJoy device, in
    /// the device list's order.
    fn vjoy_ids_by_guid(&self) -> Vec<(String, i64)>;
    /// `event_handler.EventListener().gremlin_active` (false when it can't be read).
    fn gremlin_running(&self) -> bool;
    /// `output.vjoy_state(vjoy_id)` without the hats: (kind, number, value).
    fn vjoy_state(&self, vjoy_id: i64) -> Vec<(String, i64, f64)>;
    /// `output.vjoy_state(vjoy_id, hats=True)`, a hat as its (x, y).
    fn vjoy_hat_state(&self, vjoy_id: i64) -> Vec<StateEntry>;
    /// `output.vjoy_held(vjoy_id)`.
    fn vjoy_held(&self, vjoy_id: i64) -> bool;
    /// `hardware.plugged_in(guid, name)`.
    fn plugged_in(&self, guid: &str, name: &str) -> bool;
    /// The last position (-1..1) the program saw on each axis of a hardware device: (axis
    /// number, position); empty when none.
    fn axis_positions(&self, guid: &str) -> Vec<(i64, f64)>;
    /// `hardware.device_info(guid)`: what the device reports; `None` when it can't be read.
    fn device_shape(&self, guid: &str) -> Option<DeviceShape>;
    /// The name the device's own database gives an input
    /// (`DeviceDatabase().get_mapping(device).input_name((type, id))`), `None` for none.
    fn input_name(&self, guid: &str, kind: &str, id: i64) -> Option<String>;
    /// `common.input_to_ui_string(type, id)`.
    fn input_ui_string(&self, kind: &str, id: i64) -> String;
    /// The open profile's description of an input in a mode (`_description_from_item`), ""
    /// for none or no profile.
    fn input_description(&self, guid: &str, kind: &str, id: i64, mode: &str) -> String;
    /// What `DeviceLiveState` reads of a device (`incoming` its UUID text).
    fn live_device(&self, guid: &str, incoming: &str) -> Option<LiveDevice>;
    /// `registry.resolve_vjoy_id` and the fallbacks `_ViewerBackend.resolve_vjoy` tried: the
    /// vJoy number of the device named so (0 when none).
    fn resolve_vjoy(&self, device_name: &str, guid: &str) -> i64;
    /// `shared_state.runtime_active()`.
    fn runtime_active(&self) -> bool;
    /// `threads.assert_main(what)`: `Some("Type: message")` when it raised.
    fn assert_main(&self, what: &str) -> Option<String>;
}

/// The viewer's backend over [`ViewerOwners`].
pub struct RustViewerBackend {
    owners: Arc<dyn ViewerOwners>,
    /// The device each claimed list read (`_claimed_devices`): its id, until the list is dropped.
    claimed: Mutex<HashMap<u64, String>>,
}

impl RustViewerBackend {
    pub fn new(owners: Arc<dyn ViewerOwners>) -> Arc<Self> {
        Arc::new(Self {
            owners,
            claimed: Mutex::new(HashMap::new()),
        })
    }

    /// The claimed lists dropped since the last call forget what they kept.
    fn forget_dropped(&self) {
        let dropped = crate::input_viewer_window::take_dropped();
        if dropped.is_empty() {
            return;
        }
        let mut held = lock(&self.claimed);
        for owner in dropped {
            held.remove(&owner);
        }
    }

    fn failed<T: Default>(&self, what: &str, e: impl std::fmt::Display) -> T {
        log::error!(target: "system", "vJoy Viewer: {what} failed: {e}");
        T::default()
    }
}

impl ViewerBackend for RustViewerBackend {
    fn device_rows(&self) -> Vec<DeviceRow> {
        match device_rows(&*self.owners) {
            Ok(rows) => rows
                .into_iter()
                .map(|r| DeviceRow {
                    guid: r.guid,
                    name: r.name,
                    device_name: r.device_name,
                    pair_label: r.pair_label,
                    dest_empty: r.dest_empty,
                })
                .collect(),
            Err(e) => self.failed("the device list", e),
        }
    }

    fn mapped_rows(&self, guid: &str, device_name: &str, kind: Kind) -> Vec<MappedRow> {
        let input_type = if kind == Kind::Axis { 2 } else { 3 };
        match module_pair_rows(&*self.owners, guid, device_name, input_type) {
            Ok(rows) => rows
                .into_iter()
                .map(|r| MappedRow {
                    identifier: r.identifier,
                    label: r.label,
                    vjoy_id: r.vjoy_id,
                    vjoy_input: r.vjoy_input,
                    vjoy_label: r.vjoy_label,
                    vjoy_guid: r.vjoy_guid,
                    dest_claimed: r.dest_claimed,
                })
                .collect(),
            Err(e) => self.failed("a module's inputs", e),
        }
    }

    fn hardware_key(&self, guid: &str) -> Option<String> {
        guid_text(guid).map(|uid| guid_key(&uid))
    }

    fn watched_vjoy(&self, guid: &str) -> Vec<(String, i64)> {
        let mut watched: HashSet<String> = HashSet::new();
        // Axes, buttons and hats.
        for input_type in [2, 3, 4] {
            match mapped_rows(&*self.owners, guid, input_type) {
                Ok(rows) => {
                    for row in rows {
                        let key = guid_key(&row.vjoy_guid);
                        if !key.is_empty() {
                            watched.insert(key);
                        }
                    }
                }
                Err(e) => return self.failed("the vJoy devices a module sends to", e),
            }
        }
        self.owners
            .vjoy_ids_by_guid()
            .into_iter()
            .filter(|(key, _)| watched.contains(key))
            .collect()
    }

    fn gremlin_running(&self) -> bool {
        self.owners.gremlin_running()
    }

    fn vjoy_state(&self, vjoy_id: i64) -> Vec<(String, i64, f64)> {
        self.owners.vjoy_state(vjoy_id)
    }

    fn viewer_device_rows(&self) -> Vec<ViewerRow> {
        match device_map_rows(&*self.owners) {
            Ok(rows) => rows
                .into_iter()
                .map(|r| ViewerRow {
                    guid: r.guid,
                    name: r.name,
                    pair_label: r.pair_label,
                    mapped: r.mapped,
                    connected: r.connected,
                })
                .collect(),
            Err(e) => self.failed("the device list", e),
        }
    }

    fn plugged_in(&self, guid: &str, name: &str) -> bool {
        self.owners.plugged_in(guid, name)
    }

    fn axis_positions(&self, guid: &str) -> Vec<(i64, f64)> {
        self.owners.axis_positions(guid)
    }

    fn read_device(&self, owner: u64, guid: &str) -> Option<DeviceShape> {
        self.forget_dropped();
        let shape = self.owners.device_shape(guid);
        let mut held = lock(&self.claimed);
        held.remove(&owner);
        if shape.is_some() {
            held.insert(owner, guid.to_owned());
        }
        shape
    }

    fn claim_rows(
        &self,
        owner: u64,
        device_name: &str,
        guid: &str,
    ) -> Option<Vec<(String, i64, String)>> {
        self.forget_dropped();
        let doc = self.owners.store_read(device_name, guid)?;
        let claim = claim_of(Some(&doc));
        let device = lock(&self.claimed).get(&owner).cloned();
        let mut out = Vec::new();
        for kind in ["axis", "button", "hat"] {
            for hid in ids(&claim, kind) {
                let Ok(hid) = i64::try_from(hid) else {
                    continue;
                };
                let mut label = claim_friendly(&*self.owners, &claim, kind, hid);
                if label.is_empty() {
                    label = device
                        .as_deref()
                        .and_then(|g| self.owners.input_name(g, kind, hid))
                        .unwrap_or_else(|| self.owners.input_ui_string(kind, hid));
                }
                out.push((kind.to_owned(), hid, label));
            }
        }
        Some(out)
    }

    fn description(&self, owner: u64, _guid: &str, kind: &str, hw_id: i64, mode: &str) -> String {
        self.forget_dropped();
        let Some(device) = lock(&self.claimed).get(&owner).cloned() else {
            return String::new();
        };
        self.owners.input_description(&device, kind, hw_id, mode)
    }

    fn live_device(&self, guid: &str, incoming: &str) -> Option<LiveDevice> {
        self.owners.live_device(guid, incoming)
    }

    fn resolve_vjoy(&self, device_name: &str, guid: &str) -> i64 {
        self.owners.resolve_vjoy(device_name, guid)
    }

    fn vjoy_held(&self, vjoy_id: i64) -> bool {
        self.owners.vjoy_held(vjoy_id)
    }

    fn vjoy_hat_state(&self, vjoy_id: i64) -> Vec<StateEntry> {
        self.owners.vjoy_hat_state(vjoy_id)
    }

    fn runtime_active(&self) -> bool {
        self.owners.runtime_active()
    }

    fn assert_main(&self, what: &str) -> Option<String> {
        self.owners.assert_main(what)
    }
}

/// Installs the Rust backend as the viewer's (replaces any earlier one); the app calls it once
/// at start-up, before any QML loads.
pub fn install(owners: Arc<dyn ViewerOwners>) -> Arc<RustViewerBackend> {
    let backend = RustViewerBackend::new(owners);
    crate::input_viewer_window::set_backend(backend.clone());
    backend
}

#[cfg(test)]
mod tests;
