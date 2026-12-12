// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceLiveState` (03; moved from `gremlin/ui/live_input.py`): the live axis, button and hat
//! values of one device, from the input module feed or, for a vJoy output page, from what
//! the vJoy output module sent. The 33 ms axis repaint step and the 33 ms output poll are
//! the model's timers; this holds their rules.

use std::collections::HashMap;
use std::sync::Mutex;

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

/// How an event's number reads when Python does arithmetic with it (a button's or hat's row
/// is `axis_count + identifier - 1`).
#[derive(Debug, Clone, PartialEq)]
pub enum Number {
    Int(i64),
    /// A float: the arithmetic works, a list index with it does not.
    Float(f64),
    /// The arithmetic raised: "TypeError: unsupported operand type(s) ...".
    Error(String),
}

/// An event of the input module feed, read by Python.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveEvent {
    /// `guid_key` of the event's device.
    pub device_key: String,
    /// The event's device as a UUID (lower case) when it is one, else "".
    pub device_uuid: String,
    pub kind: Kind,
    /// The number as `int()` reads it (an axis's row), `None` when it is none.
    pub identifier: Option<i64>,
    /// The number as arithmetic reads it (a button's or hat's row).
    pub number: Number,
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

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The live values of one device. Steps are free functions over the shared state: no lock is
/// held while a signal is sent or Python is called.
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

/// What `locked` reads: false while live from an output page, else the flag or a Run.
pub fn locked(st: &Mutex<LiveState>, be: &dyn ViewerBackend) -> bool {
    let (live, flag) = {
        let s = lock(st);
        (s.live_while_active, s.locked)
    };
    if live {
        return false;
    }
    flag || be.runtime_active()
}

/// Reads `locked` once, so a later change is told.
pub fn start(st: &Mutex<LiveState>, be: &dyn ViewerBackend) {
    let value = locked(st, be);
    lock(st).reported_locked = value;
}

impl LiveState {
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

    pub fn driven(&self) -> bool {
        if !self.live_while_active {
            return true;
        }
        self.driven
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
}

fn bump(st: &Mutex<LiveState>, emit: &mut dyn FnMut(Note)) {
    lock(st).stamp += 1;
    emit(Note::Stamp);
}

pub fn notify_locked(st: &Mutex<LiveState>, be: &dyn ViewerBackend, emit: &mut dyn FnMut(Note)) {
    let value = locked(st, be);
    {
        let mut s = lock(st);
        if value == s.reported_locked {
            return;
        }
        s.reported_locked = value;
    }
    emit(Note::Locked);
}

pub fn set_locked(
    st: &Mutex<LiveState>,
    be: &dyn ViewerBackend,
    value: bool,
    emit: &mut dyn FnMut(Note),
) {
    {
        let mut s = lock(st);
        if value == s.locked {
            return;
        }
        s.locked = value;
    }
    notify_locked(st, be, emit);
}

fn set_driven(st: &Mutex<LiveState>, value: bool, emit: &mut dyn FnMut(Note)) {
    {
        let mut s = lock(st);
        if value == s.driven {
            return;
        }
        s.driven = value;
    }
    emit(Note::Driven);
    bump(st, emit);
}

pub fn set_live_while_active(
    st: &Mutex<LiveState>,
    be: &dyn ViewerBackend,
    value: bool,
    emit: &mut dyn FnMut(Note),
) {
    {
        let mut s = lock(st);
        if value == s.live_while_active {
            return;
        }
        s.live_while_active = value;
    }
    emit(Note::LiveWhileActive);
    notify_locked(st, be, emit);
    sync_poll(st, be, emit);
}

pub fn set_device_name(
    st: &Mutex<LiveState>,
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
    resolve_vjoy(st, be);
    sync_poll(st, be, emit);
    emit(Note::DeviceName);
}

fn clear(st: &Mutex<LiveState>, be: &dyn ViewerBackend, emit: &mut dyn FnMut(Note)) {
    let had_guid = {
        let mut s = lock(st);
        let had = !s.guid.is_empty();
        s.device = None;
        s.guid.clear();
        s.vjoy_id = 0;
        s.kinds.clear();
        s.values.clear();
        s.hat_x.clear();
        s.hat_y.clear();
        s.axis_rows.clear();
        had
    };
    sync_poll(st, be, emit);
    if had_guid {
        emit(Note::Guid);
    }
    bump(st, emit);
}

/// The device list changed: a device asked for while it was unplugged is read now.
pub fn device_list_changed(
    st: &Mutex<LiveState>,
    be: &dyn ViewerBackend,
    emit: &mut dyn FnMut(Note),
) {
    let wanted = {
        let s = lock(st);
        if s.device.is_none() && !s.wanted.is_empty() {
            Some(s.wanted.clone())
        } else {
            None
        }
    };
    if let Some(w) = wanted {
        set_guid(st, be, &w, emit);
    }
}

pub fn set_guid(
    st: &Mutex<LiveState>,
    be: &dyn ViewerBackend,
    guid: &str,
    emit: &mut dyn FnMut(Note),
) {
    let incoming = extract_uuid(guid);
    if incoming.is_empty() || incoming == "unknown" || incoming == INVALID_UUID {
        lock(st).wanted.clear();
        clear(st, be, emit);
        return;
    }
    {
        let s = lock(st);
        if s.guid == incoming && s.device.is_some() {
            return;
        }
    }
    let previous = {
        let mut s = lock(st);
        s.wanted = guid.to_string();
        s.guid.clone()
    };
    let Some(dev) = be.live_device(guid, &incoming) else {
        clear(st, be, emit);
        return;
    };
    {
        let mut s = lock(st);
        s.guid = incoming.clone();
        s.kinds.clear();
        s.values.clear();
        s.hat_x.clear();
        s.hat_y.clear();
        s.axis_rows.clear();
        let push = |s: &mut LiveState, cell: Cell| {
            s.kinds.push(cell);
            s.values.push(0.0);
            s.hat_x.push(0);
            s.hat_y.push(0);
        };
        for i in 0..dev.axis_count {
            push(&mut s, Cell::Axis);
            let axis_id = dev.axis_ids.get(i as usize).copied().unwrap_or(i + 1);
            s.axis_rows.insert(axis_id, i as usize);
        }
        for (axis_id, position) in &dev.lookup {
            let row = position - 1;
            if 0 <= row && row < dev.axis_count {
                s.axis_rows.insert(*axis_id, row as usize);
            }
        }
        for _ in 0..dev.button_count {
            push(&mut s, Cell::Button);
        }
        for _ in 0..dev.hat_count {
            push(&mut s, Cell::Hat);
        }
        s.device = Some(dev);
    }
    resolve_vjoy(st, be);
    if previous != incoming {
        emit(Note::Guid);
    }
    bump(st, emit);
    sync_poll(st, be, emit);
}

fn resolve_vjoy(st: &Mutex<LiveState>, be: &dyn ViewerBackend) {
    let (name, guid) = {
        let s = lock(st);
        (s.device_name.clone(), s.guid.clone())
    };
    let id = be.resolve_vjoy(&name, &guid);
    lock(st).vjoy_id = id;
}

fn sync_poll(st: &Mutex<LiveState>, be: &dyn ViewerBackend, emit: &mut dyn FnMut(Note)) {
    let live = lock(st).live_while_active;
    if live {
        let start = {
            let mut s = lock(st);
            if s.poll_active {
                false
            } else {
                s.poll_active = true;
                true
            }
        };
        if start {
            emit(Note::PollStart);
        }
        poll_output(st, be, emit);
    } else {
        lock(st).poll_active = false;
        emit(Note::PollStop);
        set_driven(st, false, emit);
    }
}

/// One tick of the output poll.
pub fn poll_output(st: &Mutex<LiveState>, be: &dyn ViewerBackend, emit: &mut dyn FnMut(Note)) {
    let (live, mut vjoy_id) = {
        let s = lock(st);
        (s.live_while_active, s.vjoy_id)
    };
    if !live {
        return;
    }
    if vjoy_id == 0 {
        resolve_vjoy(st, be);
        vjoy_id = lock(st).vjoy_id;
    }
    if !be.gremlin_running() {
        set_driven(st, false, emit);
        return;
    }
    if !be.vjoy_held(vjoy_id) {
        set_driven(st, false, emit);
        return;
    }
    set_driven(st, true, emit);
    if lock(st).values.is_empty() {
        return;
    }
    let state = be.vjoy_hat_state(vjoy_id);
    let find = |kind: &str, id: i64| state.iter().find(|e| e.kind == kind && e.id == id);
    let changed = {
        let mut s = lock(st);
        let (axis_count, button_count) = s
            .device
            .as_ref()
            .map_or((0, 0), |d| (d.axis_count, d.button_count));
        let mut changed = false;
        for i in 0..s.kinds.len() {
            let value = match s.kinds[i] {
                Cell::Axis => {
                    let axis_id = s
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
                    if (s.hat_x[i], s.hat_y[i]) != hat {
                        s.hat_x[i] = hat.0;
                        s.hat_y[i] = hat.1;
                        changed = true;
                    }
                    if hat == (0, 0) {
                        0.0
                    } else {
                        1.0
                    }
                }
            };
            if (s.values[i] - value).abs() > 0.002 {
                s.values[i] = value;
                changed = true;
            }
        }
        changed
    };
    if changed {
        bump(st, emit);
    }
}

/// The axis repaint step ran.
pub fn flush_axes(st: &Mutex<LiveState>, be: &dyn ViewerBackend, emit: &mut dyn FnMut(Note)) {
    lock(st).flush_active = false;
    if locked(st, be) {
        lock(st).axis_dirty = false;
        return;
    }
    let dirty = {
        let mut s = lock(st);
        if s.axis_dirty {
            s.axis_dirty = false;
            true
        } else {
            false
        }
    };
    if dirty {
        bump(st, emit);
    }
}

/// One input module event. `Err` is what Python's slot raised (its type and message).
pub fn on_event(
    st: &Mutex<LiveState>,
    be: &dyn ViewerBackend,
    ev: &LiveEvent,
    emit: &mut dyn FnMut(Note),
) -> Result<(), String> {
    if lock(st).live_while_active || locked(st, be) {
        return Ok(());
    }
    let note = {
        let mut s = lock(st);
        let Some(dev) = &s.device else {
            return Ok(());
        };
        let same = (!dev.uuid.is_empty() && ev.device_uuid == dev.uuid)
            || ev.device_key == super::guid_key(&s.guid);
        if !same {
            return Ok(());
        }
        let (axis_count, button_count) = (dev.axis_count, dev.button_count);
        let len = s.values.len();
        // A button's or hat's row: `axis_count + identifier - 1`, then a list index.
        let row_of = |base: i64| -> Result<Option<usize>, String> {
            match &ev.number {
                Number::Error(text) => Err(text.clone()),
                Number::Int(id) => {
                    let row = base + id - 1;
                    Ok((0 <= row && (row as usize) < len).then_some(row as usize))
                }
                Number::Float(f) => {
                    let row = base as f64 + f - 1.0;
                    if 0.0 <= row && row < len as f64 {
                        Err("TypeError: list indices must be integers or slices, not float".into())
                    } else {
                        Ok(None)
                    }
                }
            }
        };
        match ev.kind {
            Kind::Axis => {
                let Some(row) = ev.identifier.and_then(|i| s.axis_rows.get(&i).copied()) else {
                    return Ok(());
                };
                let Some(raw) = ev.value else {
                    return Ok(());
                };
                s.values[row] = axis_value(raw);
                s.axis_dirty = true;
                if s.flush_active {
                    None
                } else {
                    s.flush_active = true;
                    Some(Note::StartFlush)
                }
            }
            Kind::Button => {
                let Some(row) = row_of(axis_count)? else {
                    return Ok(());
                };
                s.values[row] = if ev.pressed { 1.0 } else { 0.0 };
                s.stamp += 1;
                Some(Note::Stamp)
            }
            Kind::Hat => {
                let Some(row) = row_of(axis_count + button_count)? else {
                    return Ok(());
                };
                s.hat_x[row] = ev.hat.0;
                s.hat_y[row] = ev.hat.1;
                s.values[row] = if ev.hat == (0, 0) { 0.0 } else { 1.0 };
                s.stamp += 1;
                Some(Note::Stamp)
            }
            Kind::Other => None,
        }
    };
    if let Some(n) = note {
        emit(n);
    }
    Ok(())
}

pub fn flush_pending(st: &Mutex<LiveState>) -> bool {
    lock(st).flush_active
}

pub fn poll_pending(st: &Mutex<LiveState>) -> bool {
    lock(st).poll_active
}
