// SPDX-License-Identifier: GPL-3.0-only
//! Which of Elite's vJoy numbers is which vJoy device (S19).
//!
//! Elite counts its vJoy devices from 0 (`DeviceIndex`) in its own order. Until the user has
//! confirmed the order, device index N is taken to be vJoy N + 1 and shown as not confirmed.
//! Kept in `<plugin data folder>/vjoy_order.json`.

use crate::util::{read_text_limited, write_atomic};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "vjoy_order.json";

/// One Elite vJoy device and the vJoy device it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub elite_index: u32,
    pub vjoy: u32,
    pub confirmed: bool,
}

/// The kept order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VjoyOrder {
    pub devices: Vec<Entry>,
}

fn file_in(data: &Path) -> PathBuf {
    data.join(FILE_NAME)
}

impl VjoyOrder {
    /// Reads the kept order; no file (or a damaged one) is the default order.
    pub fn load(data: &Path) -> VjoyOrder {
        let Ok(text) = read_text_limited(&file_in(data), 64 * 1024) else {
            return VjoyOrder::default();
        };
        let Ok(root) = serde_json::from_str::<Value>(&text) else {
            return VjoyOrder::default();
        };
        VjoyOrder {
            devices: parse_devices(root.get("devices")).unwrap_or_default(),
        }
    }

    /// Keeps the order.
    pub fn save(&self, data: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.to_json())
            .map_err(|e| e.to_string())?;
        write_atomic(&file_in(data), &text)
    }

    /// The vJoy device for one of Elite's device indexes.
    pub fn vjoy_for(&self, elite_index: u32) -> u32 {
        self.devices
            .iter()
            .find(|d| d.elite_index == elite_index)
            .map_or(elite_index.saturating_add(1), |d| d.vjoy)
    }

    /// Whether the user confirmed this device.
    pub fn is_confirmed(&self, elite_index: u32) -> bool {
        self.devices
            .iter()
            .any(|d| d.elite_index == elite_index && d.confirmed)
    }

    /// `{"devices": [{"eliteIndex", "vjoy", "confirmed"}]}` with every index in `seen` present
    /// (a default row for an index nobody confirmed) and at least index 0.
    pub fn with_seen(&self, seen: &[u32]) -> VjoyOrder {
        let mut devices = self.devices.clone();
        let mut wanted: Vec<u32> = seen.to_vec();
        if devices.is_empty() && wanted.is_empty() {
            wanted.push(0);
        }
        for idx in wanted {
            if !devices.iter().any(|d| d.elite_index == idx) {
                devices.push(Entry {
                    elite_index: idx,
                    vjoy: idx.saturating_add(1),
                    confirmed: false,
                });
            }
        }
        devices.sort_by_key(|d| d.elite_index);
        VjoyOrder { devices }
    }

    /// The reply shape of `vjoy_order`.
    pub fn to_json(&self) -> Value {
        let list: Vec<Value> = self
            .devices
            .iter()
            .map(|d| json!({"eliteIndex": d.elite_index, "vjoy": d.vjoy, "confirmed": d.confirmed}))
            .collect();
        json!({ "devices": list })
    }

    /// Checks and reads the `devices` of `set_vjoy_order`: indexes 0..=15 and vJoy 1..=16, none twice.
    pub fn from_args(devices: Option<&Value>) -> Result<VjoyOrder, String> {
        let list = parse_devices(devices).ok_or_else(|| {
            "The vJoy order needs a list of devices with eliteIndex 0-15 and vjoy 1-16, none twice."
                .to_string()
        })?;
        Ok(VjoyOrder { devices: list })
    }
}

fn parse_devices(value: Option<&Value>) -> Option<Vec<Entry>> {
    let list = value?.as_array()?;
    let mut out: Vec<Entry> = Vec::new();
    for item in list {
        let elite_index = u32::try_from(item.get("eliteIndex")?.as_u64()?).ok()?;
        let vjoy = u32::try_from(item.get("vjoy")?.as_u64()?).ok()?;
        let confirmed = item
            .get("confirmed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if elite_index > 15 || !(1..=16).contains(&vjoy) {
            return None;
        }
        if out
            .iter()
            .any(|d| d.elite_index == elite_index || d.vjoy == vjoy)
        {
            return None;
        }
        out.push(Entry {
            elite_index,
            vjoy,
            confirmed,
        });
    }
    Some(out)
}
