// SPDX-License-Identifier: GPL-3.0-only

//! `ModuleClaimedInputModel` (03; moved from `gremlin/ui/module_inputs.py`): the controls an
//! input module passes, in the order axes, buttons, hats, each with its place in the device's
//! own list. Which names to show, the module file and the descriptions stay with Python.

use super::{Cell, ViewerBackend};

/// Qt's `UserRole`.
const USER_ROLE: i32 = 0x0100;
pub const ROLE_NAME: i32 = USER_ROLE + 1;
pub const ROLE_DESCRIPTION: i32 = USER_ROLE + 5;
pub const ROLE_KIND: i32 = USER_ROLE + 7;
pub const ROLE_HW_ID: i32 = USER_ROLE + 8;

/// What a device reports: the axis numbers in its own order and the counts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceShape {
    pub axis_ids: Vec<i64>,
    pub axis_count: i64,
    pub button_count: i64,
    pub hat_count: i64,
}

impl DeviceShape {
    /// Where an input sits in the device's list; -1 when the device has no such input.
    pub fn hid_index(&self, kind: &str, hw_id: i64) -> i64 {
        if kind == "axis" {
            return self
                .axis_ids
                .iter()
                .position(|id| *id == hw_id)
                .map_or(-1, |i| i as i64);
        }
        if kind == "button" {
            if 1 <= hw_id && hw_id <= self.button_count {
                return self.axis_count + hw_id - 1;
            }
            return -1;
        }
        if 1 <= hw_id && hw_id <= self.hat_count {
            return self.axis_count + self.button_count + hw_id - 1;
        }
        -1
    }
}

/// What the model tells Qt, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// The rows were replaced.
    Reset,
    Count,
    Guid,
    DeviceName,
    /// Every row's data changed.
    Data,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: String,
    pub hw_id: i64,
    pub device_index: i64,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct ClaimedList {
    guid: String,
    device_name: String,
    mode: String,
    device: Option<DeviceShape>,
    rows: Vec<Row>,
}

impl Default for ClaimedList {
    fn default() -> Self {
        ClaimedList {
            guid: String::new(),
            device_name: String::new(),
            mode: "Default".into(),
            device: None,
            rows: Vec::new(),
        }
    }
}

impl ClaimedList {
    pub fn guid(&self) -> &str {
        &self.guid
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    /// Whether the device was read (a test hook: Python's `_device is not None`).
    pub fn has_device(&self) -> bool {
        self.device.is_some()
    }

    pub fn count(&self) -> usize {
        self.rows.len()
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    fn read_device(&mut self, be: &dyn ViewerBackend) {
        self.device = None;
        let lower = self.guid.to_lowercase();
        if !self.guid.is_empty() && lower != "unknown" {
            self.device = be.read_device(&self.guid);
        }
    }

    /// The module file is read again: the rows are replaced.
    pub fn reload(&mut self, be: &dyn ViewerBackend) -> Vec<Note> {
        self.rows.clear();
        let claim = if self.device_name.is_empty() {
            None
        } else {
            be.claim_rows(&self.device_name, &self.guid)
        };
        if let Some(items) = claim {
            for (kind, hw_id, name) in items {
                let device_index = self
                    .device
                    .as_ref()
                    .map_or(-1, |d| d.hid_index(&kind, hw_id));
                if device_index < 0 {
                    continue;
                }
                self.rows.push(Row {
                    kind,
                    hw_id,
                    device_index,
                    name,
                });
            }
        }
        vec![Note::Reset, Note::Count]
    }

    pub fn set_guid(&mut self, be: &dyn ViewerBackend, text: &str) -> Vec<Note> {
        if text == self.guid {
            return Vec::new();
        }
        self.guid = text.to_string();
        self.read_device(be);
        let mut notes = self.reload(be);
        notes.push(Note::Guid);
        notes
    }

    pub fn set_device_name(&mut self, be: &dyn ViewerBackend, text: &str) -> Vec<Note> {
        if text == self.device_name {
            return Vec::new();
        }
        self.device_name = text.to_string();
        let mut notes = self.reload(be);
        notes.push(Note::DeviceName);
        notes
    }

    pub fn set_mode(&mut self, be: &dyn ViewerBackend, mode: &str) -> Vec<Note> {
        let text = if mode.is_empty() { "Default" } else { mode };
        if text == self.mode {
            return Vec::new();
        }
        self.mode = text.to_string();
        self.reload(be)
    }

    /// The device list changed: a device that was unplugged is read now it is back.
    pub fn device_list_changed(&mut self, be: &dyn ViewerBackend) -> Vec<Note> {
        if self.device.is_none() && !self.guid.is_empty() {
            self.read_device(be);
            if self.device.is_some() {
                return self.reload(be);
            }
        }
        Vec::new()
    }

    /// An input item changed somewhere: every row asks again.
    pub fn refresh_one(&self) -> Vec<Note> {
        if self.rows.is_empty() {
            Vec::new()
        } else {
            vec![Note::Data]
        }
    }

    pub fn data(&self, be: &dyn ViewerBackend, row: usize, role: i32) -> Option<Cell> {
        let r = self.rows.get(row)?;
        match role {
            ROLE_NAME => Some(Cell::Text(r.name.clone())),
            ROLE_KIND => Some(Cell::Text(r.kind.clone())),
            ROLE_HW_ID => Some(Cell::Int(r.hw_id)),
            ROLE_DESCRIPTION => {
                if self.device.is_none() {
                    return Some(Cell::Text(String::new()));
                }
                Some(Cell::Text(
                    be.description(&self.guid, &r.kind, r.hw_id, &self.mode),
                ))
            }
            _ => None,
        }
    }

    pub fn device_index_at(&self, row: i64) -> i64 {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map_or(-1, |r| r.device_index)
    }

    pub fn kind_at(&self, row: i64) -> String {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map_or_else(String::new, |r| r.kind.clone())
    }

    pub fn hw_id_at(&self, row: i64) -> i64 {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map_or(0, |r| r.hw_id)
    }

    pub fn name_at(&self, row: i64) -> String {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map_or_else(String::new, |r| r.name.clone())
    }
}
