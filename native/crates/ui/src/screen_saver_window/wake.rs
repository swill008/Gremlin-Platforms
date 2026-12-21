// SPDX-License-Identifier: GPL-3.0-only

//! The Wake PC list (S28-S33): cleaning, merging, ticking, the "in use now" highlight and the wake
//! steps ([`WakeState`]).

use gremlin_core::pytext::casefold;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use super::options::{how_note, HOW_CLICK, HOW_KEY, HOW_UNTICK, HOW_YOU, IN_USE_S, KINDS};
use super::parse::text_of;
use super::{py_strip, py_truthy};

/// A Wake PC row.
#[derive(Debug, Clone, PartialEq)]
pub struct WakeRow {
    pub id: String,
    pub name: String,
    pub kinds: Vec<String>,
    pub ticked: bool,
    pub how: String,
    pub connected: bool,
}

impl WakeRow {
    /// The row as a dict: `{"id", "name", "kinds", "ticked", "how"}` and, with
    /// `with_connected`, `"connected"` (merged rows have it, saved rows don't).
    pub fn to_json(&self, with_connected: bool) -> Value {
        let mut row = json!({
            "id": self.id,
            "name": self.name,
            "kinds": self.kinds,
            "ticked": self.ticked,
            "how": self.how,
        });
        if with_connected {
            row["connected"] = json!(self.connected);
        }
        row
    }
}

/// `_kinds_of`: keyboard and mouse, in that order, those the raw list holds.
pub fn kinds_of(raw: &Value) -> Vec<String> {
    let Value::Array(items) = raw else {
        return Vec::new();
    };
    KINDS
        .iter()
        .filter(|k| items.iter().any(|i| i.as_str() == Some(k)))
        .map(|k| (*k).to_owned())
        .collect()
}

/// `_wake_row`: a saved Wake PC row, cleaned; `None` when it isn't one.
pub fn wake_row(row: &Value) -> Option<WakeRow> {
    let row = row.as_object()?;
    let id = py_strip(&text_of(row, "id")).to_owned();
    if id.is_empty() {
        return None;
    }
    let how = text_of(row, "how");
    let known = !how_note(&how).is_empty();
    Some(WakeRow {
        id,
        name: text_of(row, "name"),
        kinds: kinds_of(row.get("kinds").unwrap_or(&Value::Null)),
        ticked: row.get("ticked").is_some_and(py_truthy),
        how: if known { how } else { String::new() },
        connected: true,
    })
}

/// `saved_wake_rows`: the saved list, a physical id once.
pub fn saved_wake_rows(raw: &Value) -> Vec<WakeRow> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if let Value::Array(items) = raw {
        for r in items.iter().filter_map(wake_row) {
            if seen.insert(r.id.clone()) {
                out.push(r);
            }
        }
    }
    out
}

/// `ticked_wake_ids`.
pub fn ticked_wake_ids(rows: &[WakeRow]) -> Vec<String> {
    rows.iter()
        .filter(|r| r.ticked)
        .map(|r| r.id.clone())
        .collect()
}

/// `save_wake_rows`: what is stored (rows ticked or with a how; the others are left out).
pub fn stored_wake_rows(rows: &[WakeRow]) -> Vec<Value> {
    rows.iter()
        .filter_map(|r| {
            wake_row(&json!({
                "id": r.id, "name": r.name, "kinds": r.kinds, "ticked": r.ticked, "how": r.how,
            }))
        })
        .filter(|r| r.ticked || !r.how.is_empty())
        .map(|r| {
            json!({
                "id": r.id,
                "name": r.name,
                "kinds": r.kinds,
                "ticked": r.ticked,
                "how": r.how,
            })
        })
        .collect()
}

/// A keyboard or mouse Windows reports (`screen_saver_mode.InputDevice`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputDevice {
    pub physical_id: String,
    pub name: String,
    pub kinds: Vec<String>,
}

/// `merge_wake_rows`: the saved rows with the devices Windows reports (`None` before the
/// first read). A device not seen before is unticked; a saved one not reported stays, not
/// connected. Connected rows first, then by name.
pub fn merge_wake_rows(saved: &[WakeRow], found: Option<&[InputDevice]>) -> Vec<WakeRow> {
    let mut rows: Vec<WakeRow> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for r in saved {
        match index.get(&r.id) {
            Some(&i) => rows[i] = r.clone(),
            None => {
                index.insert(r.id.clone(), rows.len());
                rows.push(r.clone());
            }
        }
    }
    let mut connected: HashSet<String> = HashSet::new();
    for dev in found.unwrap_or(&[]) {
        let physical_id = py_strip(&dev.physical_id).to_owned();
        if physical_id.is_empty() {
            continue;
        }
        connected.insert(physical_id.clone());
        let kinds: Vec<String> = KINDS
            .iter()
            .filter(|k| dev.kinds.iter().any(|d| d == *k))
            .map(|k| (*k).to_owned())
            .collect();
        let at = *index.entry(physical_id.clone()).or_insert_with(|| {
            rows.push(WakeRow {
                id: physical_id.clone(),
                name: String::new(),
                kinds: Vec::new(),
                ticked: false,
                how: String::new(),
                connected: true,
            });
            rows.len() - 1
        });
        if !dev.name.is_empty() {
            rows[at].name = dev.name.clone();
        }
        if !kinds.is_empty() {
            rows[at].kinds = kinds;
        }
    }
    for r in &mut rows {
        r.connected = found.is_none() || connected.contains(&r.id);
    }
    rows.sort_by_cached_key(|r| {
        (
            !r.connected,
            casefold(if r.name.is_empty() { &r.id } else { &r.name }),
        )
    });
    rows
}

/// `_wake_view`: a Wake PC row as the tab shows it.
pub fn wake_view(row: &WakeRow, in_use: bool) -> Value {
    json!({
        "id": row.id,
        "name": if row.name.is_empty() { &row.id } else { &row.name },
        "kinds": row.kinds.join(", "),
        "ticked": row.ticked,
        "note": how_note(&row.how),
        "connected": row.connected,
        "inUse": in_use,
    })
}

/// What a step of the Wake PC tab asks the window to do next.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WakeStep {
    /// Trace line (the Screen Saver Mode trace), if any.
    pub trace: Option<String>,
    /// The rows changed in a way that must be saved (`_save_wake`).
    pub save: bool,
    /// Read the keyboards and mice again (`_read_input_devices`).
    pub read_devices: bool,
}

/// The Wake PC tab's state: its rows, whether it is open and the "in use now" highlights.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WakeState {
    pub open: bool,
    pub rows: Vec<WakeRow>,
    /// Physical id -> when its highlight ends (`clock.monotonic`).
    pub in_use: Vec<(String, f64)>,
}

/// What `_on_activity` asks of the window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActivityStep {
    /// `wakeRowsChanged` is emitted.
    pub changed: bool,
    /// The timer was idle: arm it (see [`WakeState::arm_ms`]).
    pub arm: bool,
}

impl WakeState {
    pub fn find(&self, physical_id: &str) -> Option<&WakeRow> {
        self.rows.iter().find(|r| r.id == physical_id)
    }

    /// `wakeRows`: the rows as shown.
    pub fn views(&self) -> Vec<Value> {
        self.rows
            .iter()
            .map(|r| wake_view(r, self.in_use.iter().any(|(id, _)| *id == r.id)))
            .collect()
    }

    /// `setWakeTicked` (S30): a tick set or cleared by hand; the trace line, and the caller
    /// saves. `None` for an unknown row.
    pub fn set_ticked(&mut self, physical_id: &str, ticked: bool) -> Option<WakeStep> {
        let row = self.rows.iter_mut().find(|r| r.id == physical_id)?;
        let trace = format!(
            "Wake PC: {} {} by hand",
            if row.name.is_empty() {
                &row.id
            } else {
                &row.name
            },
            if ticked { "ticked" } else { "unticked" }
        );
        row.ticked = ticked;
        row.how = if ticked { HOW_YOU } else { HOW_UNTICK }.into();
        Some(WakeStep {
            trace: Some(trace),
            save: true,
            read_devices: false,
        })
    }

    /// `_on_activity` (S33): any input from a device while the tab is open lights its row
    /// for [`IN_USE_S`] after the last one. Never ticks. `timer_active`: the one timer runs.
    pub fn on_activity(&mut self, physical_id: &str, now: f64, timer_active: bool) -> ActivityStep {
        if !self.open {
            return ActivityStep::default();
        }
        let id = py_strip(physical_id);
        if id.is_empty() || self.find(id).is_none() {
            return ActivityStep::default();
        }
        let until = now + IN_USE_S;
        let was = match self.in_use.iter_mut().find(|(i, _)| i == id) {
            Some(entry) => {
                entry.1 = until;
                true
            }
            None => {
                self.in_use.push((id.to_owned(), until));
                false
            }
        };
        ActivityStep {
            changed: !was,
            arm: !timer_active,
        }
    }

    /// `_arm_in_use`: the timer's interval in milliseconds for the first highlight to end,
    /// `None` = stop the timer.
    pub fn arm_ms(&self, now: f64) -> Option<i64> {
        let first = self.in_use.iter().map(|(_, u)| *u).reduce(f64::min)?;
        Some((((first - now) * 1000.0) as i64 + 1).max(50))
    }

    /// `_expire_in_use`: drops the ended highlights; true when any ended.
    pub fn expire(&mut self, now: f64) -> bool {
        let before = self.in_use.len();
        self.in_use.retain(|(_, until)| *until > now);
        self.in_use.len() != before
    }

    /// `_clear_in_use`: true when there was a highlight to clear (the timer stops either way).
    pub fn clear_in_use(&mut self) -> bool {
        let had = !self.in_use.is_empty();
        self.in_use.clear();
        had
    }

    /// `_on_press` (S30): a key or button pressed on a device while the tab is open ticks it.
    /// A device unticked by hand stays unticked. `kind` is "keyboard" or "mouse".
    pub fn on_press(
        &mut self,
        physical_id: &str,
        kind: &str,
        now: f64,
        timer_active: bool,
    ) -> (WakeStep, ActivityStep) {
        let none = (WakeStep::default(), ActivityStep::default());
        if !self.open {
            return none;
        }
        let id = py_strip(physical_id).to_owned();
        if id.is_empty() {
            return none;
        }
        let mut activity = ActivityStep::default();
        let mut step = WakeStep::default();
        if self.find(&id).is_some() {
            activity = self.on_activity(&id, now, timer_active);
        } else {
            self.rows.push(WakeRow {
                id: id.clone(),
                name: String::new(),
                kinds: kinds_of(&json!([kind])),
                ticked: false,
                how: String::new(),
                connected: true,
            });
            step.read_devices = true;
        }
        let Some(row) = self.rows.iter_mut().find(|r| r.id == id) else {
            return (step, activity);
        };
        if row.ticked || row.how == HOW_UNTICK {
            return (step, activity);
        }
        row.ticked = true;
        row.how = if kind == "keyboard" {
            HOW_KEY
        } else {
            HOW_CLICK
        }
        .into();
        step.trace = Some(format!(
            "Wake PC: {} ticked by a {kind} press",
            if row.name.is_empty() {
                &row.id
            } else {
                &row.name
            }
        ));
        step.save = true;
        (step, activity)
    }

    /// `_remerge`: the rows merged from the saved list and what Windows reported; true when
    /// the rows changed.
    pub fn remerge(&mut self, saved: &[WakeRow], input: Option<&[InputDevice]>) -> bool {
        let rows = merge_wake_rows(saved, input);
        if rows != self.rows {
            self.rows = rows;
            return true;
        }
        false
    }
}

/// `_take_input_devices`'s trace line.
pub fn wake_found_trace(count: usize) -> String {
    format!("Wake PC: {count} keyboards and mice found")
}

pub const WAKE_TAB_OPENED: &str = "Wake PC tab opened";
pub const WAKE_TAB_CLOSED: &str = "Wake PC tab closed";
pub const WAKE_NO_DETECTION_LOG: &str =
    "Screen Saver Mode: key and button presses can't be detected for Wake PC";
