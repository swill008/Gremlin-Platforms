// SPDX-License-Identifier: GPL-3.0-only

//! Device history (spec 02 S154): a capped file of device arrivals and removals. Each line holds
//! the time, the device's name (the one name a screen shows, `DeviceList::shown_name`), its ids
//! and kind, and whether it was there when the program started ("present at start").
//!
//! - Always on (it is not a Trace row), and never History: the file is a log in the logs folder
//!   (`device-history.log`, one JSON object per line), so Save Diagnostics takes it with the
//!   logs (setting 24).
//! - The file shares one cap with the start environments (01 S238; setting 44, about 200 KB). The
//!   shared owner is `gremlin_core::start_records`: it names the file, writes each line and trims
//!   both files to the cap.
//! - `devices.history` (13 S141, `shell/devhist_calls.rs`) reads the file.
//!
//! The recorder works on lists of [`Seen`] devices; [`follow`] feeds it from the program's device
//! list at the start and after each device list change (the hot-plug's thread, after its update).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use gremlin_core::clock::{self, Clock};
use gremlin_core::start_records::{self, Record};
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use crate::runtime::devices::{DeviceInfo, DeviceList};
use crate::runtime::Runtime;
use crate::shell::ctl_calls::iso_utc;

pub(crate) const ARRIVED: &str = "arrived";
pub(crate) const REMOVED: &str = "removed";
pub(crate) const PRESENT: &str = "present at start";

/// One device as the history names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    /// The device's id (`str(guid)`, upper case with dashes).
    pub ids: String,
    /// The one shown name.
    pub name: String,
    pub vendor_id: u32,
    pub product_id: u32,
    /// "vjoy" for a vJoy device, else "physical".
    pub kind: &'static str,
}

impl Seen {
    pub(crate) fn of(device: &DeviceInfo, shown_name: String) -> Self {
        // The one naming rule (02 S151, S154): clean the shown name, and when nothing is left
        // the driver's cleaned name, else "Unnamed device"; case kept.
        let shown = gremlin_core::naming::clean(&shown_name);
        let name = if shown.is_empty() {
            gremlin_core::naming::clean(&device.name)
        } else {
            shown
        };
        let name = gremlin_core::modules::or_unnamed(&name);
        Self {
            ids: device.guid.clone(),
            name,
            vendor_id: device.vendor_id,
            product_id: device.product_id,
            kind: if device.is_virtual() {
                "vjoy"
            } else {
                "physical"
            },
        }
    }

    fn line(&self, time: &str, change: &str) -> String {
        json!({
            "time": time,
            "change": change,
            "name": self.name,
            "vendor_id": format!("{:04X}", self.vendor_id),
            "product_id": format!("{:04X}", self.product_id),
            "kind": self.kind,
            "ids": self.ids,
        })
        .to_string()
    }
}

/// Writes the history file.
pub(crate) struct Recorder {
    dir: PathBuf,
    clock: Arc<dyn Clock>,
    /// The devices of the last list; None before the first one (the start).
    known: Mutex<Option<BTreeMap<String, Seen>>>,
}

impl Recorder {
    pub(crate) fn new(logs_dir: &Path, clock: Arc<dyn Clock>) -> Self {
        Self {
            dir: logs_dir.to_path_buf(),
            clock,
            known: Mutex::new(None),
        }
    }

    /// The device list now. The first list is the start ("present at start"); each later one
    /// writes a line for every device that came or went since the one before.
    pub(crate) fn update(&self, now: Vec<Seen>) {
        let secs = self
            .clock
            .now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let time = iso_utc(secs);
        let now: BTreeMap<String, Seen> = now.into_iter().map(|d| (d.ids.clone(), d)).collect();
        let mut known = lock(&self.known);
        let mut lines: Vec<String> = Vec::new();
        match known.as_ref() {
            None => {
                for device in now.values() {
                    lines.push(device.line(&time, PRESENT));
                }
            }
            Some(before) => {
                for (ids, device) in &now {
                    if !before.contains_key(ids) {
                        lines.push(device.line(&time, ARRIVED));
                    }
                }
                for (ids, device) in before {
                    if !now.contains_key(ids) {
                        lines.push(device.line(&time, REMOVED));
                    }
                }
            }
        }
        *known = Some(now);
        for line in &lines {
            if let Err(error) =
                start_records::append(&self.dir, Record::DeviceHistory, line, &*self.clock)
            {
                log::warn!("Device history not written: {error}");
            }
        }
    }
}

/// The list as the history sees it: the shown names of the devices the program lists.
fn seen_of(list: &DeviceList) -> Vec<Seen> {
    list.joystick_devices()
        .iter()
        .map(|d| Seen::of(d, list.shown_name(&d.guid)))
        .collect()
}

/// Starts the history: the devices there now are written as "present at start", and every later
/// device list change (the engine's hot-plug, on its thread) writes what came or went. Does
/// nothing when the program has no device list or engine.
pub(crate) fn follow(runtime: &Runtime, logs_dir: &Path) {
    let (Some(list), Some(engine)) = (runtime.devices().cloned(), runtime.engine().cloned()) else {
        return;
    };
    let recorder = Arc::new(Recorder::new(logs_dir, clock::program()));
    recorder.update(seen_of(&list));
    engine.follow_device_changes(Arc::new(move || recorder.update(seen_of(&list))));
}

/// The file's lines as JSON, oldest first, and the file's size; a missing file is empty and
/// a line that is not JSON is skipped.
pub(crate) fn read(logs_dir: &Path) -> (Vec<Value>, u64) {
    let path = start_records::path(logs_dir, Record::DeviceHistory);
    let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
    let text = std::fs::read(&path)
        .map(|d| String::from_utf8_lossy(&d).into_owned())
        .unwrap_or_default();
    let lines = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .collect();
    (lines, bytes)
}

#[cfg(test)]
mod tests;
