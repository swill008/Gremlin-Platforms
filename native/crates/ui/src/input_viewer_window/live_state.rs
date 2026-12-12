// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceLiveState` (03; moved from `gremlin/ui/live_input.py`): the live axis, button and hat
//! values of one device, from the input module feed or, for a vJoy output page, from what
//! the vJoy output module sent. The 33 ms axis repaint step and the 33 ms output poll are
//! the model's timers; this holds their rules.

use std::collections::HashMap;

use super::ViewerBackend;

/// What a device reports, read by Python.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveDevice {
    pub axis_count: i64,
    /// The axis number of each of the `axis_count` axes, in the device's order.
    pub axis_ids: Vec<i64>,
    /// (axis number, position) pairs the device also answers to.
    pub lookup: Vec<(i64, i64)>,
    pub button_count: i64,
    pub hat_count: i64,
    /// The device's UUID text, lower case.
    pub uuid: String,
}

/// One entry of the vJoy output module's state: ("axis", "button" or "hat", number, value,
/// hat x, hat y).
#[derive(Debug, Clone, PartialEq)]
pub struct StateEntry {
    pub kind: String,
    pub id: i64,
    pub value: f64,
    pub hat: (i64, i64),
    /// Whether a hat entry exists (a missing hat is (0, 0)).
    pub present: bool,
}

/// What the model tells Qt and its timers, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    Guid,
    DeviceName,
    LiveWhileActive,
    Stamp,
    Locked,
    Driven,
    StartFlush,
    PollStart,
    PollStop,
}

/// An event of the input module feed, read by Python.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveEvent {
    /// `guid_key` of the event's device.
    pub device_key: String,
    /// The event's device as a UUID (lower case) when it is one, else "".
    pub device_uuid: String,
    pub kind: Kind,
    pub identifier: Option<i64>,
    /// The axis value as Python read it (`value`, else `raw_value`); `None` when it is none or
    /// no number.
    pub value: Option<f64>,
    pub pressed: bool,
    pub hat: (i64, i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Axis,
    Button,
    Hat,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Axis,
    Button,
    Hat,
}

/// The UUID of a text as Python's `_extract_uuid` finds it: the first UUID written in it, else
/// the text without braces, lower case.
pub fn extract_uuid(text: &str) -> String {
    let bytes = text.as_bytes();
    let groups = [8usize, 4, 4, 4, 12];
    let total: usize = groups.iter().sum::<usize>() + 4;
    if bytes.len() >= total {
        for start in 0..=bytes.len() - total {
            let mut at = start;
            let mut ok = true;
            for (n, len) in groups.iter().enumerate() {
                if n > 0 {
                    if bytes[at] != b'-' {
                        ok = false;
                        break;
                    }
                    at += 1;
                }
                if !bytes[at..at + len].iter().all(u8::is_ascii_hexdigit) {
                    ok = false;
                    break;
                }
                at += len;
            }
            if ok {
                return text[start..start + total].to_lowercase();
            }
        }
    }
    text.trim()
        .trim_matches(|c| c == '{' || c == '}')
        .to_lowercase()
}

/// An axis value as the page draws it: raw 16-bit values are scaled, everything is clamped.
pub fn axis_value(value: f64) -> f64 {
    let v = if !(-1.5..=1.5).contains(&value) {
        value / 32767.0
    } else {
        value
    };
    v.clamp(-1.0, 1.0)
}

const INVALID_UUID: &str = "00000000-0000-0000-0000-000000000000";

#[derive(Debug, Clone, Default)]
pub struct LiveState {
    device: Option<LiveDevice>,
    guid: String,
    wanted: String,
    locked: bool,
    live_while_active: bool,
    vjoy_id: i64,
    device_name: String,
    driven: bool,
    kinds: Vec<Cell>,
    values: Vec<f64>,
    hat_x: Vec<i64>,
    hat_y: Vec<i64>,
    axis_rows: HashMap<i64, usize>,
    stamp: i32,
    axis_dirty: bool,
    flush_active: bool,
    poll_active: bool,
    reported_locked: bool,
}

impl LiveState {
    /// A new state; `locked` is read once, as the start of what QML is told about.
    pub fn new(be: &dyn ViewerBackend) -> LiveState {
        let mut s = LiveState::default();
        s.start(be);
        s
    }

    /// Reads `locked` once, so a later change is told.
    pub fn start(&mut self, be: &dyn ViewerBackend) {
        self.reported_locked = self.locked(be);
    }

    pub fn guid(&self) -> &str {
        &self.guid
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn live_while_active(&self) -> bool {
        self.live_while_active
    }

    pub fn stamp(&self) -> i32 {
        self.stamp
    }

    pub fn locked(&self, be: &dyn ViewerBackend) -> bool {
        if self.live_while_active {
            return false;
        }
        self.locked || be.runtime_active()
    }

    pub fn driven(&self) -> bool {
        if !self.live_while_active {
            return true;
        }
        self.driven
    }

    fn bump(&mut self, notes: &mut Vec<Note>) {
        self.stamp += 1;
        notes.push(Note::Stamp);
    }

    pub fn notify_locked(&mut self, be: &dyn ViewerBackend) -> Vec<Note> {
        let value = self.locked(be);
        if value == self.reported_locked {
            return Vec::new();
        }
        self.reported_locked = value;
        vec![Note::Locked]
    }

    pub fn set_locked(&mut self, be: &dyn ViewerBackend, value: bool) -> Vec<Note> {
        if value == self.locked {
            return Vec::new();
        }
        self.locked = value;
        self.notify_locked(be)
    }

    fn set_driven(&mut self, value: bool, notes: &mut Vec<Note>) {
        if value == self.driven {
            return;
        }
        self.driven = value;
        notes.push(Note::Driven);
        self.bump(notes);
    }

    pub fn set_live_while_active(&mut self, be: &dyn ViewerBackend, value: bool) -> Vec<Note> {
        if value == self.live_while_active {
            return Vec::new();
        }
        self.live_while_active = value;
        let mut notes = vec![Note::LiveWhileActive];
        notes.extend(self.notify_locked(be));
        self.sync_poll(be, &mut notes);
        notes
    }

    pub fn set_device_name(&mut self, be: &dyn ViewerBackend, text: &str) -> Vec<Note> {
        if text == self.device_name {
            return Vec::new();
        }
        self.device_name = text.to_string();
        self.resolve_vjoy(be);
        let mut notes = Vec::new();
        self.sync_poll(be, &mut notes);
        notes.push(Note::DeviceName);
        notes
    }

    fn clear(&mut self, be: &dyn ViewerBackend, notes: &mut Vec<Note>) {
        let had_guid = !self.guid.is_empty();
        self.device = None;
        self.guid.clear();
        self.vjoy_id = 0;
        self.kinds.clear();
        self.values.clear();
        self.hat_x.clear();
        self.hat_y.clear();
        self.axis_rows.clear();
        self.sync_poll(be, notes);
        if had_guid {
            notes.push(Note::Guid);
        }
        self.bump(notes);
    }

    /// The device list changed: a device asked for while it was unplugged is read now.
    pub fn device_list_changed(&mut self, be: &dyn ViewerBackend) -> Vec<Note> {
        if self.device.is_none() && !self.wanted.is_empty() {
            let wanted = self.wanted.clone();
            return self.set_guid(be, &wanted);
        }
        Vec::new()
    }

    pub fn set_guid(&mut self, be: &dyn ViewerBackend, guid: &str) -> Vec<Note> {
        let mut notes = Vec::new();
        let incoming = extract_uuid(guid);
        if incoming.is_empty() || incoming == "unknown" || incoming == INVALID_UUID {
            self.wanted.clear();
            self.clear(be, &mut notes);
            return notes;
        }
        if self.guid == incoming && self.device.is_some() {
            return notes;
        }
        self.wanted = guid.to_string();
        let previous = self.guid.clone();
        let Some(dev) = be.live_device(guid, &incoming) else {
            self.clear(be, &mut notes);
            return notes;
        };
        self.guid = incoming;
        self.kinds.clear();
        self.values.clear();
        self.hat_x.clear();
        self.hat_y.clear();
        self.axis_rows.clear();
        let push = |s: &mut LiveState, cell: Cell| {
            s.kinds.push(cell);
            s.values.push(0.0);
            s.hat_x.push(0);
            s.hat_y.push(0);
        };
        for i in 0..dev.axis_count {
            push(self, Cell::Axis);
            let axis_id = dev.axis_ids.get(i as usize).copied().unwrap_or(i + 1);
            self.axis_rows.insert(axis_id, i as usize);
        }
        for (axis_id, position) in &dev.lookup {
            let row = position - 1;
            if 0 <= row && row < dev.axis_count {
                self.axis_rows.insert(*axis_id, row as usize);
            }
        }
        for _ in 0..dev.button_count {
            push(self, Cell::Button);
        }
        for _ in 0..dev.hat_count {
            push(self, Cell::Hat);
        }
        self.device = Some(dev);
        self.resolve_vjoy(be);
        if self.guid != previous {
            notes.push(Note::Guid);
        }
        self.bump(&mut notes);
        self.sync_poll(be, &mut notes);
        notes
    }

    fn resolve_vjoy(&mut self, be: &dyn ViewerBackend) {
        self.vjoy_id = be.resolve_vjoy(&self.device_name, &self.guid);
    }

    fn sync_poll(&mut self, be: &dyn ViewerBackend, notes: &mut Vec<Note>) {
        if self.live_while_active {
            if !self.poll_active {
                self.poll_active = true;
                notes.push(Note::PollStart);
            }
            self.poll_output_into(be, notes);
        } else {
            self.poll_active = false;
            notes.push(Note::PollStop);
            self.set_driven(false, notes);
        }
    }

    /// One tick of the output poll.
    pub fn poll_output(&mut self, be: &dyn ViewerBackend) -> Vec<Note> {
        let mut notes = Vec::new();
        self.poll_output_into(be, &mut notes);
        notes
    }

    fn poll_output_into(&mut self, be: &dyn ViewerBackend, notes: &mut Vec<Note>) {
        if !self.live_while_active {
            return;
        }
        if self.vjoy_id == 0 {
            self.resolve_vjoy(be);
        }
        if !be.gremlin_running() {
            self.set_driven(false, notes);
            return;
        }
        if !be.vjoy_held(self.vjoy_id) {
            self.set_driven(false, notes);
            return;
        }
        self.set_driven(true, notes);
        if self.values.is_empty() {
            return;
        }
        let state = be.vjoy_hat_state(self.vjoy_id);
        let find = |kind: &str, id: i64| state.iter().find(|e| e.kind == kind && e.id == id);
        let (axis_count, button_count) = self
            .device
            .as_ref()
            .map_or((0, 0), |d| (d.axis_count, d.button_count));
        let mut changed = false;
        for i in 0..self.kinds.len() {
            let value = match self.kinds[i] {
                Cell::Axis => {
                    let axis_id = self
                        .device
                        .as_ref()
                        .and_then(|d| d.axis_ids.get(i).copied())
                        .unwrap_or(i as i64 + 1);
                    find("axis", axis_id).map_or(0.0, |e| e.value)
                }
                Cell::Button => find("button", i as i64 - axis_count + 1).map_or(0.0, |e| e.value),
                Cell::Hat => {
                    let hat_id = i as i64 - axis_count - button_count + 1;
                    let hat = find("hat", hat_id)
                        .filter(|e| e.present)
                        .map_or((0, 0), |e| e.hat);
                    if (self.hat_x[i], self.hat_y[i]) != hat {
                        self.hat_x[i] = hat.0;
                        self.hat_y[i] = hat.1;
                        changed = true;
                    }
                    if hat == (0, 0) {
                        0.0
                    } else {
                        1.0
                    }
                }
            };
            if (self.values[i] - value).abs() > 0.002 {
                self.values[i] = value;
                changed = true;
            }
        }
        if changed {
            self.bump(notes);
        }
    }

    /// The axis repaint step ran.
    pub fn flush_axes(&mut self, be: &dyn ViewerBackend) -> Vec<Note> {
        self.flush_active = false;
        let mut notes = Vec::new();
        if self.locked(be) {
            self.axis_dirty = false;
            return notes;
        }
        if self.axis_dirty {
            self.axis_dirty = false;
            self.bump(&mut notes);
        }
        notes
    }

    /// One input module event.
    pub fn on_event(&mut self, be: &dyn ViewerBackend, ev: &LiveEvent) -> Vec<Note> {
        let mut notes = Vec::new();
        if self.live_while_active || self.locked(be) {
            return notes;
        }
        let Some(dev) = &self.device else {
            return notes;
        };
        let same = (!dev.uuid.is_empty() && ev.device_uuid == dev.uuid)
            || ev.device_key == super::guid_key(&self.guid);
        if !same {
            return notes;
        }
        let (axis_count, button_count) = (dev.axis_count, dev.button_count);
        match ev.kind {
            Kind::Axis => {
                let Some(row) = ev.identifier.and_then(|i| self.axis_rows.get(&i).copied()) else {
                    return notes;
                };
                let Some(raw) = ev.value else {
                    return notes;
                };
                self.values[row] = axis_value(raw);
                self.axis_dirty = true;
                if !self.flush_active {
                    self.flush_active = true;
                    notes.push(Note::StartFlush);
                }
            }
            Kind::Button => {
                let Some(id) = ev.identifier else {
                    return notes;
                };
                let row = axis_count + id - 1;
                if 0 <= row && (row as usize) < self.values.len() {
                    self.values[row as usize] = if ev.pressed { 1.0 } else { 0.0 };
                    self.bump(&mut notes);
                }
            }
            Kind::Hat => {
                let Some(id) = ev.identifier else {
                    return notes;
                };
                let row = axis_count + button_count + id - 1;
                if 0 <= row && (row as usize) < self.values.len() {
                    let r = row as usize;
                    self.hat_x[r] = ev.hat.0;
                    self.hat_y[r] = ev.hat.1;
                    self.values[r] = if ev.hat == (0, 0) { 0.0 } else { 1.0 };
                    self.bump(&mut notes);
                }
            }
            Kind::Other => {}
        }
        notes
    }

    pub fn kind_at(&self, index: i64) -> &'static str {
        match usize::try_from(index).ok().and_then(|i| self.kinds.get(i)) {
            Some(Cell::Axis) => "axis",
            Some(Cell::Button) => "button",
            Some(Cell::Hat) => "hat",
            None => "",
        }
    }

    pub fn value_at(&self, index: i64) -> f64 {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.values.get(i))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn hat_x_at(&self, index: i64) -> i64 {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.hat_x.get(i))
            .copied()
            .unwrap_or(0)
    }

    pub fn hat_y_at(&self, index: i64) -> i64 {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.hat_y.get(i))
            .copied()
            .unwrap_or(0)
    }

    pub fn flush_pending(&self) -> bool {
        self.flush_active
    }

    pub fn poll_pending(&self) -> bool {
        self.poll_active
    }
}
