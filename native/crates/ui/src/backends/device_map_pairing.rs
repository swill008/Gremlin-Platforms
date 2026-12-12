// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's reads of the program, Rust backend (J2-W6; 06): [`Pairing`]
//! (the open profile's inputs of a device and their uses, the device and vJoy names, the
//! module file's document and stamp, the ids a device reports) over the open profile, the
//! module files' owner ([`ModuleStoreOwner`]) and [`DeviceMapWorld`]. Python:
//! `rust_install._DeviceMapBackend` over `gremlin.pairing`, `gremlin.usages`,
//! `gremlin.modules.output` and `store`.
//!
//! The settings half of that Python class (`cfg_*`) needs no backend: `device_map::options`
//! implements its `Settings` for the settings owner (`Config`) itself.
//!
//! Python hands the models a use's target as `(kind, n1, n2, n3, text)` (`_target_tuple`)
//! and `item_view` reads it back: a vJoy target, an Xbox target, or nothing; the same
//! narrowing is done here so the models see the same refs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::health::action_name;
use gremlin_core::owners::ModuleStoreOwner;
use gremlin_core::pairing::guid_text;
use gremlin_core::profile_xml::{Input, Profile};
use gremlin_core::references::{IdKey, Target};
use gremlin_core::usages::{input_id_of, item_usages_alone, walk_actions, Ref, UsageFacts};
use serde_json::{Map, Value};

use crate::device_map::chips::{ItemKind, ItemView, Pairing};

/// The input ids a device reports or has connected: (buttons, axes, hats).
pub type IdSets = (Vec<i64>, Vec<i64>, Vec<i64>);

/// What only the program knows.
pub trait DeviceMapWorld: Send + Sync {
    /// Runs `read` over the open profile (`None` when none is open).
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>));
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

/// A use as the models read it back from `_target_tuple`.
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

    fn view(profile: &Profile, facts: &dyn UsageFacts, item: &Input) -> ItemView {
        let input_id = match input_id_of(item) {
            IdKey::Num(n) => Some(n),
            IdKey::Text(t) => gremlin_core::pyfloat::python_int(&t),
            _ => None,
        };
        let sequences = item
            .bindings
            .iter()
            .map(|binding| {
                profile.action(&binding.root_action).map(|root| {
                    walk_actions(profile, root)
                        .into_iter()
                        .map(|action| {
                            let tag = action.attribute("type").unwrap_or("").to_owned();
                            let name = action_name(&tag);
                            (tag, name)
                        })
                        .collect()
                })
            })
            .collect();
        ItemView {
            kind: kind_of(&item.input_type),
            input_id,
            refs: item_usages_alone(profile, facts, item)
                .into_iter()
                .map(narrowed)
                .collect(),
            sequences,
        }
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

    fn gremlin_error(&self, text: &str) {
        // `GremlinError(text)` logs it to the system log as it is made.
        log::error!(target: "system", "{text}");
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

/// The program's wiring (J3): the mapped-control models read through this. Installing again
/// replaces the first. The gate goes with the model's (`mapped_model` is `pyext` until J3,
/// TMP-27).
#[cfg(feature = "pyext")]
pub fn install(pairing: Arc<RustDeviceMapPairing>) {
    crate::mapped_model::set_pairing(pairing);
}

#[cfg(test)]
mod tests;
