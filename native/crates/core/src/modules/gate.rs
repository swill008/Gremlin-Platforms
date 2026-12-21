// SPDX-License-Identifier: GPL-3.0-only

//! The input gate: the claim check the input thread makes before the wiring.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::claims::{claim_allows_key, guid_key, kind_of, Claim, Kind};
use super::device::{ConnectedVJoy, DeviceContext};
use super::files::Module;
use super::folders::{folders_of, for_device_in, FolderEntry};
use super::names::vjoy_id_from_name;
use super::UUID_OSC;
use crate::event::{InputId, InputType, UUID_LOGICAL_DEVICE};

// ---- Input modules -------------------------------------------------------------------------

/// A device the joystick driver lists now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedDevice {
    pub guid: String,
    pub name: String,
}

/// What the gate is built from besides the module files.
#[derive(Clone, Debug, Default)]
pub struct GateSources {
    /// Connected sticks (vJoy devices left out: `device_initialization.physical_devices`).
    pub sticks: Vec<ConnectedDevice>,
    /// Connected vJoy devices: (vJoy number, device id).
    pub vjoys: Vec<(u32, String)>,
    /// vJoy numbers the profile reads back as an input (`settings.vjoy_as_input`).
    pub vjoy_as_input: BTreeSet<u32>,
    /// The name the driver gives each vJoy ("vJoy Device"); missing: "vJoy Device".
    pub vjoy_names: BTreeMap<u32, String>,
    /// Device id -> stored twin name ("<name> (2)"): the folder lookup's twin names.
    pub twins: HashMap<String, String>,
    /// Device id -> the user's alias: the folder lookup's aliases.
    pub aliases: HashMap<String, String>,
    /// A connected stick's (guid key) buttons, axes and hats in number.
    pub counts: HashMap<String, (usize, usize, usize)>,
    /// A connected stick's (guid key) axis ids, in the driver's order.
    pub axis_ids: HashMap<String, Vec<u32>>,
}

impl GateSources {
    /// What the device-folder lookup knows of the connected devices.
    pub fn context(&self) -> DeviceContext {
        DeviceContext {
            sticks: self.sticks.clone(),
            vjoys: self
                .vjoys
                .iter()
                .map(|(vjoy_id, guid)| ConnectedVJoy {
                    vjoy_id: *vjoy_id,
                    guid: guid.clone(),
                    name: self
                        .vjoy_names
                        .get(vjoy_id)
                        .cloned()
                        .unwrap_or_else(|| "vJoy Device".to_owned()),
                })
                .collect(),
            twins: self.twins.clone(),
            aliases: self.aliases.clone(),
            counts: self.counts.clone(),
            axis_ids: self.axis_ids.clone(),
        }
    }
}

/// The claim check between the hardware and the wiring (`InputModuleRuntime._gate`,
/// `gate.should_forward`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputGate {
    pub(super) claims: HashMap<String, Claim>,
    dest: HashSet<String>,
    passthrough: HashSet<String>,
}

/// Devices whose inputs pass without a claim: OSC and the Logical Device
/// (`runtime.always_forwarded`, 03 S90b).
pub fn always_forwarded() -> HashSet<String> {
    [UUID_OSC, UUID_LOGICAL_DEVICE]
        .into_iter()
        .map(guid_key)
        .collect()
}

impl InputGate {
    /// `InputModuleRuntime._read_gate` with the folders of `modules` only.
    pub fn build(modules: &[Module], sources: &GateSources) -> Self {
        Self::build_with(modules, &folders_of(modules), sources)
    }

    /// `InputModuleRuntime._read_gate`: the modules bound to a device not connected keep
    /// their claims (an output one blocks its device, unless it is a vJoy read back as an
    /// input); each connected stick uses the module [`for_device_in`] finds, and only that.
    pub fn build_with(modules: &[Module], folders: &[FolderEntry], sources: &GateSources) -> Self {
        let ctx = sources.context();
        let mut claims = HashMap::new();
        let mut dest = HashSet::new();
        let mut passthrough = always_forwarded();
        passthrough.extend(
            sources
                .vjoys
                .iter()
                .filter(|(id, _)| sources.vjoy_as_input.contains(id))
                .map(|(_, guid)| guid_key(guid))
                .filter(|k| !k.is_empty()),
        );
        let connected: HashSet<String> = sources.sticks.iter().map(|s| guid_key(&s.guid)).collect();
        for module in modules {
            let guid = guid_key(&module.bound_guid);
            if guid.is_empty() || connected.contains(&guid) {
                continue;
            }
            if !module.is_output() {
                claims.insert(guid, module.claim.clone());
            } else if sources
                .vjoy_as_input
                .contains(&vjoy_id_from_name(&module.name))
            {
                passthrough.insert(guid);
            } else {
                dest.insert(guid);
            }
        }
        for stick in &sources.sticks {
            let guid = guid_key(&stick.guid);
            if guid.is_empty() || passthrough.contains(&guid) || stick.name.is_empty() {
                continue;
            }
            let Some(module) = for_device_in(modules, folders, &ctx, &stick.name, &stick.guid)
            else {
                continue;
            };
            if module.is_output() {
                dest.insert(guid);
            } else {
                claims.insert(guid, module.claim.clone());
            }
        }
        Self {
            claims,
            dest,
            passthrough,
        }
    }

    /// `gate.should_forward`: whether this input may enter the wiring.
    pub fn allows(&self, device_guid: &str, input_type: InputType, id: &InputId) -> bool {
        let key = guid_key(device_guid);
        if key.is_empty() {
            return false;
        }
        if self.passthrough.contains(&key) {
            return true;
        }
        if self.dest.contains(&key) {
            return false;
        }
        let claim = self.claims.get(&key);
        match (kind_of(input_type), id) {
            (
                Some(Kind::Key),
                InputId::Key {
                    scan_code,
                    extended,
                },
            ) => claim_allows_key(claim, *scan_code, *extended),
            (Some(Kind::Key), InputId::Index(n)) => {
                claim_allows_key(claim, n & 0xFFFF, n >> 16 == 1)
            }
            (Some(kind), InputId::Index(n)) => claim.is_some_and(|c| c.allows(kind, *n)),
            _ => false,
        }
    }

    /// The claim of a device's input module, if it has one.
    pub fn claim(&self, device_guid: &str) -> Option<&Claim> {
        self.claims.get(&guid_key(device_guid))
    }
}
