// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's reads of the program, Rust backend (06): [`Pairing`]
//! (the open profile's inputs of a device and their uses, the device and vJoy names, the
//! module file's document and stamp, the ids a device reports) over the open profile, the
//! module files' owner ([`ModuleStoreOwner`]) and [`DeviceMapWorld`]. It reads
//! the pairing and usage rules, the output modules and the module store.
//!
//! The settings half (`cfg_*`) needs no backend: `device_map::options`
//! implements its `Settings` for the settings owner (`Config`) itself.
//!
//! The models get a use's target as `(kind, n1, n2, n3, text)`
//! and `item_view` reads it back: a vJoy target, an Xbox target, or nothing; the same
//! narrowing is done here so the models see the same refs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::owners::ModuleStoreOwner;
use gremlin_core::pairing::guid_text;
use gremlin_core::profile_xml::{Input, Profile};
use gremlin_core::references::{IdKey, Target};
use gremlin_core::usages::{input_id_of, item_usages_for, Ref, UsageFacts};
use serde_json::{Map, Value};

use crate::device_map::chips::{ItemKind, ItemView, Pairing};

/// The input ids a device reports or has connected: (buttons, axes, hats).
pub type IdSets = (Vec<i64>, Vec<i64>, Vec<i64>);

/// What only the program knows.
pub trait DeviceMapWorld: Send + Sync {
    /// Runs `read` over the open profile (`None` when none is open).
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>));
    /// Runs `read` over the open profile as far as the inputs of the device `uid` (a uuid
    /// text) are concerned: the profile may leave out what those inputs' uses never read (the
    /// other devices' inputs, the library's actions they don't reach), so the program need not
    /// copy the whole document. The default is the whole profile.
    fn with_device_profile(&self, _uid: &str, read: &mut dyn FnMut(Option<&Profile>)) {
        self.with_profile(read);
    }
    /// What the usage walk asks of the program.
    fn facts(&self) -> Arc<dyn UsageFacts>;
    /// `pairing._vjoy_guid(vjoy_id)`: "" when unknown.
    fn vjoy_guid(&self, vjoy_id: i64) -> String;
    /// `pairing.device_name(guid)`.
    fn device_name(&self, guid: &str) -> String;
    /// `output.vjoy_module_name(vjoy_id)`.
    fn vjoy_module_name(&self, vjoy_id: i64) -> String;
    /// `output.vjoy_claim(vjoy_id)`: the claim as a document (`{}` for none).
    fn vjoy_claim(&self, vjoy_id: i64) -> Value;
    /// `store.module_file(name, guid)`: where the device's module file is (or will be).
    fn module_file(&self, name: &str, guid: &str) -> PathBuf;
    /// `hardware_profile._device_input_ids(guid)`: what the connected device reports.
    fn reported_ids(&self, guid: &str) -> IdSets;
    /// `store.connected_input_ids(guid)`: `None` when the device is not connected.
    fn connected_ids(&self, guid: &str) -> Option<IdSets>;
    /// `hardware_profile._osc_names(guid)`.
    fn osc_names(&self, guid: &str) -> BTreeMap<String, String>;
    /// `hardware_profile._profile_generation`.
    fn profile_generation(&self) -> u64;
}

pub struct RustDeviceMapPairing {
    world: Arc<dyn DeviceMapWorld>,
    modules: Arc<dyn ModuleStoreOwner>,
}

/// `item_view`'s kind of an `InputType` value (anything but the joystick controls and a key
/// reads as a mouse control).
fn kind_of(input_type: &str) -> ItemKind {
    match input_type {
        "key" => ItemKind::Key,
        "axis" => ItemKind::Axis,
        "button" => ItemKind::Button,
        "hat" => ItemKind::Hat,
        _ => ItemKind::Mouse,
    }
}

/// A use as the models read it back from a target tuple.
fn narrowed(found: Ref) -> Ref {
    let target = match found.target {
        Target::Vjoy(id, kind, control) => Target::Vjoy(id, kind, control),
        Target::Xbox(pad, control) => Target::Xbox(pad, control),
        _ => Target::Mode(String::new()),
    };
    let mut usage = found.usage;
    usage.role = if usage.role == "sends-output" {
        "sends-output"
    } else {
        "other"
    };
    Ref { target, usage }
}

impl RustDeviceMapPairing {
    pub fn new(world: Arc<dyn DeviceMapWorld>, modules: Arc<dyn ModuleStoreOwner>) -> Self {
        Self { world, modules }
    }

    /// The device's inputs (of `kind` when given) as the models read them; `uses`: also what
    /// each one sends, all worked out in one pass with one answer from the program per question
    /// (`item_usages_for`); the answers are thrown away after the pass, so the next build asks
    /// the program afresh.
    fn views(&self, guid: &str, kind: Option<ItemKind>, uses: bool) -> Vec<ItemView> {
        let Some(uid) = guid_text(guid) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        self.world.with_device_profile(&uid, &mut |profile| {
            out.clear();
            let Some(profile) = profile else {
                return;
            };
            let chosen: Vec<&Input> = profile
                .inputs
                .iter()
                .filter(|i| guid_text(&i.device_id).as_deref() == Some(uid.as_str()))
                .filter(|i| kind.is_none_or(|k| kind_of(&i.input_type) == k))
                .collect();
            let found = if uses {
                let facts = self.world.facts();
                gremlin_core::trace_response::timed("map.usages_batch", || {
                    item_usages_for(profile, facts.as_ref(), &chosen)
                })
            } else {
                chosen.iter().map(|_| Vec::new()).collect()
            };
            out = chosen
                .into_iter()
                .zip(found)
                .map(|(item, refs)| ItemView {
                    kind: kind_of(&item.input_type),
                    input_id: match input_id_of(item) {
                        IdKey::Num(n) => Some(n),
                        IdKey::Text(t) => gremlin_core::pyfloat::python_int(&t),
                        _ => None,
                    },
                    refs: refs.into_iter().map(narrowed).collect(),
                })
                .collect();
        });
        out
    }
}

impl Pairing for RustDeviceMapPairing {
    fn items_for_guid(&self, guid: &str) -> Vec<ItemView> {
        self.views(guid, None, true)
    }

    fn inputs_for_guid(&self, guid: &str) -> Vec<ItemView> {
        self.views(guid, None, false)
    }

    fn items_of_kind(&self, guid: &str, kind: ItemKind) -> Vec<ItemView> {
        self.views(guid, Some(kind), true)
    }

    fn vjoy_guid(&self, vjoy_id: i64) -> String;
    /// `pairing.device_name(guid)`.
    fn device_name(&self, guid: &str) -> String;
    /// `output.vjoy_module_name(vjoy_id)`.
    fn vjoy_module_name(&self, vjoy_id: i64) -> String;
    /// `output.vjoy_claim(vjoy_id)`: the claim as a document (`{}` for none).
    fn vjoy_claim(&self, vjoy_id: i64) -> Value;
    /// `store.module_file(name, guid)`: where the device's module file is (or will be).
    fn module_file(&self, name: &str, guid: &str) -> PathBuf;
    /// `hardware_profile._device_input_ids(guid)`: what the connected device reports.
    fn reported_ids(&self, guid: &str) -> IdSets;
    /// `store.connected_input_ids(guid)`: `None` when the device is not connected.
    fn connected_ids(&self, guid: &str) -> Option<IdSets>;
    /// `hardware_profile._osc_names(guid)`.
    fn osc_names(&self, guid: &str) -> BTreeMap<String, String>;
    /// `hardware_profile._profile_generation`.
    fn profile_generation(&self) -> u64;
}

pub struct RustDeviceMapPairing {
    world: Arc<dyn DeviceMapWorld>,
    modules: Arc<dyn ModuleStoreOwner>,
}

/// `item_view`'s kind of an `InputType` value (anything but the joystick controls and a key
/// reads as a mouse control).
fn kind_of(input_type: &str) -> ItemKind {
    match input_type {
        "key" => ItemKind::Key,
        "axis" => ItemKind::Axis,
        "button" => ItemKind::Button,
        "hat" => ItemKind::Hat,
        _ => ItemKind::Mouse,
    }
}

/// A use as the models read it back from a target tuple.
fn narrowed(found: Ref) -> Ref {
    let target = match found.target {
        Target::Vjoy(id, kind, control) => Target::Vjoy(id, kind, control),
        Target::Xbox(pad, control) => Target::Xbox(pad, control),
        _ => Target::Mode(String::new()),
    };
    let mut usage = found.usage;
    usage.role = if usage.role == "sends-output" {
        "sends-output"
    } else {
        "other"
    };
    Ref { target, usage }
}

impl RustDeviceMapPairing {
    pub fn new(world: Arc<dyn DeviceMapWorld>, modules: Arc<dyn ModuleStoreOwner>) -> Self {
        Self { world, modules }
    }

    /// The device's inputs (of `kind` when given) as the models read them; `uses`: also what
    /// each one sends, all worked out in one pass with one answer from the program per question
    /// (`item_usages_for`); the answers are thrown away after the pass, so the next build asks
    /// the program afresh.
    fn views(&self, guid: &str, kind: Option<ItemKind>, uses: bool) -> Vec<ItemView> {
        let Some(uid) = guid_text(guid) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        self.world.with_device_profile(&uid, &mut |profile| {
            out.clear();
            let Some(profile) = profile else {
                return;
            };
            let chosen: Vec<&Input> = profile
                .inputs
                .iter()
                .filter(|i| guid_text(&i.device_id).as_deref() == Some(uid.as_str()))
                .filter(|i| kind.is_none_or(|k| kind_of(&i.input_type) == k))
                .collect();
            let found = if uses {
                let facts = self.world.facts();
                gremlin_core::trace_response::timed("map.usages_batch", || {
                    item_usages_for(profile, facts.as_ref(), &chosen)
                })
            } else {
                chosen.iter().map(|_| Vec::new()).collect()
            };
            out = chosen
                .into_iter()
                .zip(found)
                .map(|(item, refs)| ItemView {
                    kind: kind_of(&item.input_type),
                    input_id: match input_id_of(item) {
                        IdKey::Num(n) => Some(n),
                        IdKey::Text(t) => gremlin_core::pyfloat::python_int(&t),
                        _ => None,
                    },
                    refs: refs.into_iter().map(narrowed).collect(),
                })
                .collect();
        });
        out
    }
}

impl Pairing for RustDeviceMapPairing {
    fn items_for_guid(&self, guid: &str) -> Vec<ItemView> {
        let Some(uid) = guid_text(guid) else {
            return Vec::new();
        };
        let facts = self.world.facts();
        let mut out = Vec::new();
        self.world.with_profile(&mut |profile| {
            out.clear();
            let Some(profile) = profile else {
                return;
            };
            out = profile
                .inputs
                .iter()
                .filter(|i| guid_text(&i.device_id).as_deref() == Some(uid.as_str()))
                .map(|i| Self::view(profile, facts.as_ref(), i))
                .collect();
        });
        out
    }

    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        self.world.vjoy_guid(vjoy_id)
    }

    fn device_name(&self, guid: &str) -> String {
        self.world.device_name(guid)
    }

    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.world.vjoy_module_name(vjoy_id)
    }

    fn vjoy_claim(&self, vjoy_id: i64) -> Value {
        match self.world.vjoy_claim(vjoy_id) {
            Value::Null => Value::Object(Map::new()),
            claim => claim,
        }
    }

    fn read_doc(&self, name: &str, guid: &str) -> Map<String, Value> {
        self.modules.read_path(&self.world.module_file(name, guid))
    }

    fn reported_ids(&self, guid: &str) -> IdSets {
        self.world.reported_ids(guid)
    }

    fn connected_ids(&self, guid: &str) -> Option<(BTreeSet<i64>, BTreeSet<i64>, BTreeSet<i64>)> {
        self.world.connected_ids(guid).map(|(b, a, h)| {
            (
                b.into_iter().collect(),
                a.into_iter().collect(),
                h.into_iter().collect(),
            )
        })
    }

    fn osc_names(&self, guid: &str) -> BTreeMap<String, String> {
        self.world.osc_names(guid)
    }

    fn module_stamp(&self, name: &str, guid: &str) -> Option<(i128, u64)> {
        let meta = std::fs::metadata(self.world.module_file(name, guid)).ok()?;
        let nanos = meta
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        Some((i128::try_from(nanos).ok()?, meta.len()))
    }

    fn profile_generation(&self) -> u64 {
        self.world.profile_generation()
    }
}

/// The program's wiring: the mapped-control models read through this. Installing again
/// replaces the first.
#[cfg(feature = "qt_base")]
pub fn install(pairing: Arc<RustDeviceMapPairing>) {
    crate::mapped_model::set_pairing(pairing);
}

#[cfg(test)]
mod card_tests;
#[cfg(test)]
pub(crate) mod count_facts;
#[cfg(test)]
mod tests;
