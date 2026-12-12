// SPDX-License-Identifier: GPL-3.0-only

//! `ModuleClaimedInputModel` (03; moved from `gremlin/ui/module_inputs.py`): the controls an
//! input module passes, in the order axes, buttons, hats, each with its place in the device's
//! own list. Which names to show, the module file and the descriptions stay with Python.

use std::sync::Mutex;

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

/// What the model tells Qt, at the point Python told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// `beginResetModel`: the rows are about to be replaced.
    BeginReset,
    /// `endResetModel`.
    EndReset,
    Count,
    Guid,
    DeviceName,
    /// Every row's data changed.
    Data,
}

/// How a cell is made.
#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    None,
    Cell(Cell),
    Describe {
        owner: u64,
        guid: String,
        kind: String,
        hw_id: i64,
        mode: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: String,
    pub hw_id: i64,
    pub device_index: i64,
    pub name: String,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The claimed list of one model (`owner` names it to Python, which keeps the device it
/// read for that model). Steps are free functions over the shared state: no lock is held
/// while a signal is sent or Python is called.
#[derive(Debug, Clone)]
pub struct ClaimedList {
    owner: u64,
    guid: String,
    device_name: String,
    mode: String,
    device: Option<DeviceShape>,
    rows: Vec<Row>,
}

impl ClaimedList {
    pub fn new(owner: u64) -> ClaimedList {
        ClaimedList {
            owner,
            guid: String::new(),
            device_name: String::new(),
            mode: "Default".into(),
            device: None,
            rows: Vec::new(),
        }
    }

    pub fn owner(&self) -> u64 {
        self.owner
    }

    pub fn guid(&self) -> &str {
        &self.guid
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// Whether the device was read (a test hook: Python's `_device is not None`).
    pub fn has_device(&self) -> bool {
        self.device.is_some()
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// What a cell needs: its value, or what Python is asked for the description.
    pub fn plan(&self, row: usize, role: i32) -> Plan {
        let Some(r) = self.rows.get(row) else {
            return Plan::None;
        };
        match role {
            ROLE_NAME => Plan::Cell(Cell::Text(r.name.clone())),
            ROLE_KIND => Plan::Cell(Cell::Text(r.kind.clone())),
            ROLE_HW_ID => Plan::Cell(Cell::Int(r.hw_id)),
            ROLE_DESCRIPTION => {
                if self.device.is_none() {
                    return Plan::Cell(Cell::Text(String::new()));
                }
                Plan::Describe {
                    owner: self.owner,
                    guid: self.guid.clone(),
                    kind: r.kind.clone(),
                    hw_id: r.hw_id,
                    mode: self.mode.clone(),
                }
            }
            _ => Plan::None,
        }
    }

    pub fn data(&self, be: &dyn ViewerBackend, row: usize, role: i32) -> Option<Cell> {
        match self.plan(row, role) {
            Plan::None => None,
            Plan::Cell(cell) => Some(cell),
            Plan::Describe {
                owner,
                guid,
                kind,
                hw_id,
                mode,
            } => Some(Cell::Text(
                be.description(owner, &guid, &kind, hw_id, &mode),
            )),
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

fn read_device(st: &Mutex<ClaimedList>, be: &dyn ViewerBackend) {
    let (owner, guid) = {
        let mut s = lock(st);
        s.device = None;
        (s.owner, s.guid.clone())
    };
    let lower = guid.to_lowercase();
    if !guid.is_empty() && lower != "unknown" {
        let device = be.read_device(owner, &guid);
        lock(st).device = device;
    }
}

/// The module file is read again: the rows are replaced.
pub fn reload(st: &Mutex<ClaimedList>, be: &dyn ViewerBackend, emit: &mut dyn FnMut(Note)) {
    emit(Note::BeginReset);
    let (owner, name, guid) = {
        let mut s = lock(st);
        s.rows.clear();
        (s.owner, s.device_name.clone(), s.guid.clone())
    };
    let claim = if name.is_empty() {
        None
    } else {
        be.claim_rows(owner, &name, &guid)
    };
    if let Some(items) = claim {
        let mut s = lock(st);
        for (kind, hw_id, name) in items {
            let device_index = s.device.as_ref().map_or(-1, |d| d.hid_index(&kind, hw_id));
            if device_index < 0 {
                continue;
            }
            s.rows.push(Row {
                kind,
                hw_id,
                device_index,
                name,
            });
        }
    }
    emit(Note::EndReset);
    emit(Note::Count);
}

pub fn set_guid(
    st: &Mutex<ClaimedList>,
    be: &dyn ViewerBackend,
    text: &str,
    emit: &mut dyn FnMut(Note),
) {
    {
        let mut s = lock(st);
        if text == s.guid {
            return;
        }
        s.guid = text.to_string();
    }
    read_device(st, be);
    reload(st, be, emit);
    emit(Note::Guid);
}

pub fn set_device_name(
    st: &Mutex<ClaimedList>,
    be: &dyn ViewerBackend,
    text: &str,
    emit: &mut dyn FnMut(Note),
) {
    {
        let mut s = lock(st);
        if text == s.device_name {
            return;
        }
        s.device_name = text.to_string();
    }
    reload(st, be, emit);
    emit(Note::DeviceName);
}

pub fn set_mode(
    st: &Mutex<ClaimedList>,
    be: &dyn ViewerBackend,
    mode: &str,
    emit: &mut dyn FnMut(Note),
) {
    let text = if mode.is_empty() { "Default" } else { mode };
    {
        let mut s = lock(st);
        if text == s.mode {
            return;
        }
        s.mode = text.to_string();
    }
    reload(st, be, emit);
}

/// The device list changed: a device that was unplugged is read now it is back.
pub fn device_list_changed(
    st: &Mutex<ClaimedList>,
    be: &dyn ViewerBackend,
    emit: &mut dyn FnMut(Note),
) {
    let wanted = {
        let s = lock(st);
        s.device.is_none() && !s.guid.is_empty()
    };
    if wanted {
        read_device(st, be);
        if lock(st).device.is_some() {
            reload(st, be, emit);
        }
    }
}

/// An input item changed somewhere: every row asks again.
pub fn refresh_one(st: &Mutex<ClaimedList>, emit: &mut dyn FnMut(Note)) {
    if !lock(st).rows.is_empty() {
        emit(Note::Data);
    }
}
