// SPDX-License-Identifier: GPL-3.0-only

//! Device history (spec 02 S154): a capped file of device arrivals and removals. Each line holds
//! the time, the device's name (the one name a screen shows, `DeviceList::shown_name`), its ids
//! and kind, and whether it was there when the program started ("present at start").
//!
//! - Always on (it is not a Trace row), and never History: the file is a log in the logs folder
//!   (`device_history.jsonl`, one JSON object per line), so Save Diagnostics takes it with the
//!   logs (setting 24).
//! - The file shares one cap with the start environments (01 S238; setting 44, about 200 KB):
//!   after each write the oldest lines go until this file and the environments file fit
//!   [`SHARED_CAP`] together. This file always keeps at least [`MIN_BUDGET`] bytes, so a large
//!   environments file can not empty it.
//! - `devices.history` (13 S141, `shell/devhist_calls.rs`) reads the file.
//!
//! The recorder works on lists of [`Seen`] devices; [`follow`] feeds it from the program's device
//! list at the start and after each device list change (the hot-plug's thread, after its update).

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use gremlin_core::clock::{self, Clock};
use gremlin_core::module_file_io::write_bytes_unnoted;
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use crate::runtime::devices::{DeviceInfo, DeviceList};
use crate::runtime::Runtime;

/// The history file in the logs folder.
pub(crate) const FILE: &str = "device_history.jsonl";
/// The start environments' file (FT-ENV's capped file) in the logs folder: its size counts
/// against the shared cap.
pub(crate) const OTHER_FILE: &str = "start_environments.jsonl";
/// The cap the two files share (setting 44: about 200 KB).
pub(crate) const SHARED_CAP: u64 = 200 * 1024;
/// The least this file may keep when the other file is large.
pub(crate) const MIN_BUDGET: u64 = 8 * 1024;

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
        Self {
            ids: device.guid.clone(),
            name: if shown_name.is_empty() {
                device.name.clone()
            } else {
                shown_name
            },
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
        let mut line = json!({
            "time": time,
            "change": change,
            "name": self.name,
            "vendor_id": format!("{:04X}", self.vendor_id),
            "product_id": format!("{:04X}", self.product_id),
            "kind": self.kind,
            "ids": self.ids,
        })
        .to_string();
        line.push('\n');
        line
    }
}

/// Writes the history file.
pub(crate) struct Recorder {
    path: PathBuf,
    other: PathBuf,
    cap: u64,
    clock: Arc<dyn Clock>,
    /// The devices of the last list; None before the first one (the start).
    known: Mutex<Option<BTreeMap<String, Seen>>>,
}

impl Recorder {
    pub(crate) fn new(logs_dir: &Path, clock: Arc<dyn Clock>) -> Self {
        Self {
            path: logs_dir.join(FILE),
            other: logs_dir.join(OTHER_FILE),
            cap: SHARED_CAP,
            clock,
            known: Mutex::new(None),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_cap(mut self, cap: u64) -> Self {
        self.cap = cap;
        self
    }

    /// The device list now. The first list is the start ("present at start"); each later one
    /// writes a line for every device that came or went since the one before.
    pub(crate) fn update(&self, now: Vec<Seen>) {
        let time = iso_utc(self.clock.now());
        let now: BTreeMap<String, Seen> = now.into_iter().map(|d| (d.ids.clone(), d)).collect();
        let mut known = lock(&self.known);
        let mut text = String::new();
        match known.as_ref() {
            None => {
                for device in now.values() {
                    text.push_str(&device.line(&time, PRESENT));
                }
            }
            Some(before) => {
                for (ids, device) in &now {
                    if !before.contains_key(ids) {
                        text.push_str(&device.line(&time, ARRIVED));
                    }
                }
                for (ids, device) in before {
                    if !now.contains_key(ids) {
                        text.push_str(&device.line(&time, REMOVED));
                    }
                }
            }
        }
        *known = Some(now);
        if !text.is_empty() {
            self.append(&text);
            self.trim();
        }
    }

    fn append(&self, text: &str) {
        let written = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut file| file.write_all(text.as_bytes()));
        if let Err(error) = written {
            log::warn!("Device history not written: {error}");
        }
    }

    /// The oldest whole lines go until this file and the other fit the shared cap; the newest
    /// line always stays.
    fn trim(&self) {
        let Ok(meta) = std::fs::metadata(&self.path) else {
            return;
        };
        let other = std::fs::metadata(&self.other).map_or(0, |m| m.len());
        let budget = self.cap.saturating_sub(other).max(MIN_BUDGET.min(self.cap));
        if meta.len() <= budget {
            return;
        }
        let Ok(data) = std::fs::read(&self.path) else {
            return;
        };
        let keep = usize::try_from(budget).unwrap_or(usize::MAX);
        let mut start = 0;
        while data.len() - start > keep {
            match data[start..].iter().position(|b| *b == b'\n') {
                Some(end) if start + end + 1 < data.len() => start += end + 1,
                _ => break,
            }
        }
        if start > 0 {
            if let Err(error) = write_bytes_unnoted(&self.path, &data[start..], &*self.clock) {
                log::warn!("Device history not trimmed: {error}");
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

/// `t` as UTC `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn iso_utc(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rest = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// The file's lines as JSON, oldest first, and the file's size; a missing file is empty and
/// a line that is not JSON is skipped.
pub(crate) fn read(logs_dir: &Path) -> (Vec<Value>, u64) {
    let path = logs_dir.join(FILE);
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
