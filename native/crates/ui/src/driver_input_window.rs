// SPDX-License-Identifier: GPL-3.0-only

//! Configure Module's input list (03 S23-S52, S90a): the rules of `DriverInputModel`
//! that need no Qt, no hardware and no module file. The rows of a
//! stick, of Keyboard and of OSC from what the module file claims; the ticks, names and
//! lit row with their Undo / Redo; which press ticks which row; and the claim a Save writes
//! into the module file's document.
//!
//! No Qt. What stays behind the backend: the module file
//! reads and the store writes (the module file read, `store.update_path` / `commit_edit`,
//! `ensure_device_dir`), `hardware.device_info`, the plugged-in check, the keyboard tables
//! OSC's input rows, the device list (a re-plugged
//! stick's new id), the text box focus check, the joystick and keyboard event feeds, and the
//! persist log lines (`plog`: "open module", "save claim ...", which the model keeps
//! writing with the same texts).
//!
//! A slot can emit signals in the middle of a slot. Here a slot records [`Effect`]s in
//! order in [`Input::take_effects`]; the model runs them in that order when the slot returns.

use std::collections::{BTreeMap, BTreeSet};

use gremlin_core::modules::{self, Claim};
use gremlin_core::references::{axis_long_name, IdKey};
use serde_json::{json, Map, Value};

use crate::module_window::osc_friendly_key;

use gremlin_core::json_value::truthy;

/// The roles, in the order of their ids (`UserRole + 1 + index`).
pub const ROLES: [&str; 6] = ["kind", "hwId", "label", "claimed", "friendly", "lit"];
/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;
pub const ROLE_CLAIMED: i32 = USER_ROLE + 4;
pub const ROLE_FRIENDLY: i32 = USER_ROLE + 5;
pub const ROLE_LIT: i32 = USER_ROLE + 6;
/// Undo steps kept (each a check, a press that checks, or a name).
pub const UNDO_STEPS: usize = 100;
/// A joystick axis moves a row only past this much.
pub const AXIS_THRESHOLD: f64 = 0.35;
/// The module file's key for a device image (`store.DEVICE_IMAGE_KEY`).
pub const DEVICE_IMAGE_KEY: &str = "deviceImage";

/// The role id of a role name.
pub fn role_id(name: &str) -> Option<i32> {
    ROLES
        .iter()
        .position(|r| *r == name)
        .map(|i| USER_ROLE + 1 + i as i32)
}

/// One control of the loaded device.
#[derive(Debug, Clone, PartialEq)]
pub struct InputRow {
    pub kind: String,
    pub hw_id: i64,
    pub label: String,
    pub claimed: bool,
    /// As the row holds it: the module file's value as read (a number, a bool, null...),
    /// text once edited or put back by Undo.
    pub friendly: Value,
    pub lit: bool,
    /// OSC's input uid (names are kept by it).
    pub uid: Option<String>,
}

impl InputRow {
    fn new(kind: &str, hw_id: i64, label: String, claimed: bool, friendly: Value) -> Self {
        Self {
            kind: kind.to_string(),
            hw_id,
            label,
            claimed,
            friendly,
            lit: false,
            uid: None,
        }
    }

    /// `data(index, role)` as the dict row gives it.
    pub fn value(&self, role: &str) -> Value {
        match role {
            "kind" => json!(self.kind),
            "hwId" => json!(self.hw_id),
            "label" => json!(self.label),
            "claimed" => json!(self.claimed),
            "friendly" => self.friendly.clone(),
            "lit" => json!(self.lit),
            _ => Value::Null,
        }
    }
}

/// What the program knows of a stick's controls (03 S151): the ids of its axes, buttons and
/// hats in the order they are listed. Plugged in, it is what Windows lists. Not plugged in, it
/// is what the device's folder keeps, and `complete` says whether that is the whole list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceInfo {
    pub axis_ids: Vec<i64>,
    pub button_ids: Vec<i64>,
    pub hat_ids: Vec<i64>,
    /// The list is whole: false when only the selected and named controls are known.
    pub complete: bool,
}

impl DeviceInfo {
    /// A whole list: these axes, buttons 1..=`buttons` and hats 1..=`hats`.
    pub fn full(axis_ids: Vec<i64>, buttons: i64, hats: i64) -> Self {
        Self {
            axis_ids,
            button_ids: (1..=buttons).collect(),
            hat_ids: (1..=hats).collect(),
            complete: true,
        }
    }
}

/// A friendly name as the row holds it: `claim["friendly"].get(key, "")`, the module
/// file's value as it is (a hand-edited file may hold a number, a bool or null).
fn friendly_of(claim: &Claim, key: &str) -> Value {
    claim
        .friendly
        .get(key)
        .cloned()
        .unwrap_or_else(|| Value::String(String::new()))
}

/// OSC's names: `str(friendly.get(key) or "")`.
fn osc_friendly_of(claim: &Claim, key: &str) -> Value {
    Value::String(text_or_empty(
        claim.friendly.get(key).unwrap_or(&Value::Null),
    ))
}

/// `str(value or "")`.
pub fn text_or_empty(value: &Value) -> String {
    if truthy(value) {
        gremlin_core::py_repr::value_str(value)
    } else {
        String::new()
    }
}

/// The rows of a stick (`loadDevice`): its axes, then its buttons, then its hats, as listed.
pub fn hardware_rows(info: &DeviceInfo, claim: &Claim) -> Vec<InputRow> {
    let mut rows = Vec::new();
    for &hid in &info.axis_ids {
        rows.push(InputRow::new(
            "axis",
            hid,
            // The one axis-name table (02 S150, gripe 94).
            axis_long_name(&IdKey::Num(hid)),
            claim.axes.contains(&(hid as u32)) && hid > 0,
            friendly_of(claim, &format!("axis:{hid}")),
        ));
    }
    for &hid in &info.button_ids {
        rows.push(InputRow::new(
            "button",
            hid,
            format!("Button {hid}"),
            claim.buttons.contains(&(hid as u32)),
            friendly_of(claim, &format!("button:{hid}")),
        ));
    }
    for &hid in &info.hat_ids {
        rows.push(InputRow::new(
            "hat",
            hid,
            format!("Hat {hid}"),
            claim.hats.contains(&(hid as u32)),
            friendly_of(claim, &format!("hat:{hid}")),
        ));
    }
    rows
}

/// One of OSC's inputs (`OscDevice().rows.rows()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscItem {
    pub axis: bool,
    pub input_id: i64,
    pub uid: String,
    pub label: String,
}

/// OSC's rows: names are kept by the input's uid; with nothing claimed at all,
/// every input shows selected.
pub fn osc_rows(items: &[OscItem], claim: &Claim) -> Vec<InputRow> {
    let nothing = claim.buttons.is_empty() && claim.axes.is_empty();
    items
        .iter()
        .map(|item| {
            let (kind, claimed) = if item.axis {
                ("axis", claim.axes.contains(&(item.input_id as u32)))
            } else {
                ("button", claim.buttons.contains(&(item.input_id as u32)))
            };
            let mut row = InputRow::new(
                kind,
                item.input_id,
                item.label.clone(),
                if nothing { true } else { claimed },
                osc_friendly_of(claim, &osc_friendly_key(&item.uid)),
            );
            row.uid = Some(item.uid.clone());
            row
        })
        .collect()
}

/// One key of the keyboard tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub scan_code: i64,
    pub extended: bool,
    pub name: String,
}

/// A Keyboard claim's key id (`claim.key_id`).
pub fn key_id(scan_code: i64, extended: bool) -> i64 {
    (scan_code & 0xFFFF) | (i64::from(extended) << 16)
}

/// Keyboard's rows. `listed` are the table's keys in the order
/// they are walked (the named keys but `noname`, `eraseeof` and `zoom`, then the typed characters
/// that have a key); `saved_extra` is the claim's keys in set order, `resolve(scan, ext)` the
/// table's key for a code (`key_from_code`) or `None` where the lookup failed.
pub fn keyboard_rows(
    claim: &Claim,
    listed: &[Key],
    saved_in_set_order: &[i64],
    resolve: &dyn Fn(i64, bool) -> Option<Key>,
) -> Vec<InputRow> {
    let saved: BTreeSet<i64> = claim.keys.iter().map(|k| i64::from(*k)).collect();
    // Never saved: every key selected (they all pass). Saved with none: none.
    let chosen = !saved.is_empty() || claim.keys_chosen;
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    let mut rows: Vec<InputRow> = Vec::new();
    let add = |key: &Key, rows: &mut Vec<InputRow>, seen: &mut BTreeSet<i64>| {
        let hid = key_id(key.scan_code, key.extended);
        if !seen.insert(hid) {
            return;
        }
        rows.push(InputRow::new(
            "key",
            hid,
            key.name.clone(),
            if chosen { saved.contains(&hid) } else { true },
            friendly_of(claim, &format!("key:{hid}")),
        ));
    };
    for key in listed {
        add(key, &mut rows, &mut seen);
    }
    for &hid in saved_in_set_order {
        if seen.contains(&hid) {
            continue;
        }
        let scan = hid & 0xFFFF;
        let ext = (hid >> 16) != 0;
        match resolve(scan, ext) {
            Some(key) => add(&key, &mut rows, &mut seen),
            None => rows.push(InputRow::new(
                "key",
                hid,
                format!("Key {scan}"),
                true,
                friendly_of(claim, &format!("key:{hid}")),
            )),
        }
    }
    rows
}

/// A joystick event as the list reads it.
#[derive(Debug, Clone, PartialEq)]
pub enum JoyType {
    Axis,
    Hat,
    Button,
    Other,
}

/// An event's value as it is held.
#[derive(Debug, Clone, PartialEq)]
pub enum JoyValue {
    None,
    Num(f64),
    Pair(i64, i64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct JoyEvent {
    pub synthetic: bool,
    pub event_type: JoyType,
    pub value: JoyValue,
    pub is_pressed: Option<bool>,
    /// `int(event.identifier)`; `None` where the identifier is not a number.
    pub identifier: Option<i64>,
}

/// `on_joy` after the device check: the (kind, hardware id) a press ticks, or `None`
/// where it returned (a synthetic event, an axis under 0.35, a hat at rest, a release).
pub fn joy_press(event: &JoyEvent) -> Option<(&'static str, i64)> {
    if event.synthetic {
        return None;
    }
    let mut kind = "button";
    match event.event_type {
        JoyType::Axis => {
            kind = "axis";
            let value = match &event.value {
                JoyValue::Num(n) => *n,
                JoyValue::Text(t) => t.trim().parse::<f64>().ok()?,
                _ => return None,
            };
            if value.abs() < AXIS_THRESHOLD {
                return None;
            }
        }
        JoyType::Hat => {
            kind = "hat";
            let at_rest = match &event.value {
                JoyValue::None => true,
                JoyValue::Num(n) => *n == 0.0,
                JoyValue::Pair(a, b) => *a == 0 && *b == 0,
                JoyValue::Text(t) => t == "center",
            };
            if at_rest {
                return None;
            }
        }
        JoyType::Button => {
            if event.is_pressed == Some(false) {
                return None;
            }
        }
        JoyType::Other => {}
    }
    Some((kind, event.identifier?))
}

/// `on_key` before the row is found: the (scan code, extended) a key press ticks, or `None`
/// where it returned (a key the program sent, a release, a text box has the focus, an
/// identifier that is not (scan, extended)). The model has already checked the event exists
/// and the loaded device is Keyboard.
#[cfg(test)]
pub fn key_event_press(
    synthetic: bool,
    is_pressed: Option<bool>,
    typing_in_a_text_box: bool,
    identifier: Option<(i64, bool)>,
) -> Option<(i64, bool)> {
    if synthetic || is_pressed == Some(false) || typing_in_a_text_box {
        return None;
    }
    identifier
}

/// What a slot asks the model to do, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// `beginResetModel()`.
    BeginReset,
    /// `endResetModel()`.
    EndReset,
    /// `changed.emit()`.
    Changed,
    /// `userEdited.emit()`.
    UserEdited,
    /// `undoChanged.emit()`.
    UndoChanged,
    /// `rowActivated.emit(row)`.
    RowActivated(i64),
    /// `dataChanged.emit(index(first), index(last), roles)`.
    DataChanged {
        first: usize,
        last: usize,
        roles: Vec<i32>,
    },
    /// `beginInsertRows(len, len)` ... `endInsertRows()`: a row was added at the end.
    RowInserted(usize),
}

/// The checks and names by control.
pub type Marks = BTreeMap<(String, i64), (bool, String)>;

/// What a stick coming or going means for the open setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceListAction {
    Nothing,
    /// The stick is plugged in and its rows came from the folder: take the live list in
    /// around the work on screen ([`Input::merge_live`]).
    Merge {
        guid: String,
        device_name: String,
    },
}

/// The input list's rules (the state of `DriverInputModel`).
#[derive(Debug, Default)]
pub struct Input {
    pub rows: Vec<InputRow>,
    undo: Vec<Marks>,
    redo: Vec<Marks>,
    pub guid: String,
    /// The loaded device is plugged in (a device with no id counts as plugged in).
    pub connected: bool,
    /// The rows are the device's whole list (03 S151); false when only the selected and named
    /// controls are known. Keyboard, OSC and Xbox lists are always whole.
    pub list_complete: bool,
    pub device_name: String,
    /// The names as read at load (by friendly key).
    pub names_loaded: BTreeMap<String, String>,
    /// The names as the one owner of names was last given them (LG19): what a rename, an Undo
    /// or a Redo still has to hand over is the difference.
    held_names: BTreeMap<String, String>,
    /// The rows are the live device's list (it is, or was, plugged in with them on screen).
    pub read_from_device: bool,
    lit_index: i64,
    pub last_saved_path: String,
    effects: Vec<Effect>,
}

/// `guid_key` compare.
fn same_guid(a: &str, b: &str) -> bool {
    modules::guid_key(a) == modules::guid_key(b)
}

impl Input {
    pub fn new() -> Self {
        Self {
            connected: true,
            list_complete: true,
            lit_index: -1,
            ..Self::default()
        }
    }

    /// The effects recorded since the last call, in order.
    /// How many effects are recorded and not yet taken (where a notice comes among them).
    pub fn effect_count(&self) -> usize {
        self.effects.len()
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    fn fx(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    /// By the built-in id only: a stick named "Keyboard" or "OSC" is a stick (03 7.12, S23).
    pub fn is_keyboard(&self) -> bool {
        same_guid(&self.guid, gremlin_core::event::UUID_KEYBOARD)
    }

    pub fn is_osc(&self) -> bool {
        same_guid(&self.guid, modules::UUID_OSC)
    }

    pub fn is_xbox(&self) -> bool {
        same_guid(&self.guid, modules::UUID_XBOX_TAB)
    }

    /// `device_list_changed`: the stick came or went while its setup is open. `connected`
    /// is the plugged-in check by id (asked only where it was asked before). Unplugged: everything on
    /// screen stays and Save still works (03 S150). Plugged in with rows from its folder: the
    /// live list comes in around the work on screen.
    pub fn device_list_changed(&mut self, connected: &dyn Fn(&str) -> bool) -> DeviceListAction {
        if self.guid.is_empty() || self.is_keyboard() || self.is_osc() || self.is_xbox() {
            return DeviceListAction::Nothing;
        }
        let now = connected(&self.guid);
        if now != self.connected {
            self.connected = now;
            self.fx(Effect::Changed);
        }
        if now && !self.read_from_device {
            return DeviceListAction::Merge {
                guid: self.guid.clone(),
                device_name: self.device_name.clone(),
            };
        }
        DeviceListAction::Nothing
    }

    /// The device's setup shows the line "This device isn't connected." (03 S150): a stick
    /// with a list that isn't plugged in.
    pub fn shows_not_connected(&self) -> bool {
        !self.connected
            && !self.rows.is_empty()
            && !self.is_keyboard()
            && !self.is_osc()
            && !self.is_xbox()
    }

    /// The start of `loadDevice`: the device it loads.
    pub fn begin_load(&mut self, guid: &str, device_name: &str) {
        self.guid = guid.to_string();
        self.device_name = device_name.to_string();
        self.connected = true;
        self.list_complete = true;
        self.read_from_device = false;
    }

    /// `loadDevice` for a stick or the Xbox output: the rows are `hardware_rows` of the
    /// stick's controls (03 S151: plugged in or not; none for a device the program knows
    /// nothing of, and none for the Xbox output, which has no claims). `connected` is
    /// the plugged-in check (by id and name), asked here only for a device that has an id or a name.
    /// Keyboard and OSC load through [`Input::set_rows`] directly.
    pub fn load_device(
        &mut self,
        info: Option<&DeviceInfo>,
        claim: &Claim,
        connected: &dyn Fn(&str, &str) -> bool,
    ) {
        if info.is_none() && self.is_xbox() {
            self.set_rows(Vec::new());
            return;
        }
        self.connected = (self.guid.is_empty() && self.device_name.is_empty())
            || connected(&self.guid, &self.device_name);
        let mut rows = Vec::new();
        if let Some(info) = info {
            self.read_from_device = self.connected;
            self.list_complete = info.complete;
            rows = hardware_rows(info, claim);
        }
        self.set_rows(rows);
    }

    /// The stick was plugged in while its setup was open: its live list replaces the folder's
    /// around the work on screen (03 S46). Ticks, names and Undo steps not saved yet stay;
    /// a row the device doesn't list stays when it is selected or named. `saved` is the module
    /// file's claim, for the rows that are new.
    pub fn merge_live(&mut self, info: &DeviceInfo, saved: &Claim) {
        let old = std::mem::take(&mut self.rows);
        let same = |a: &InputRow, b: &InputRow| a.kind == b.kind && a.hw_id == b.hw_id;
        let mut added: Vec<InputRow> = Vec::new();
        let mut rows: Vec<InputRow> = hardware_rows(info, saved)
            .into_iter()
            .map(|mut row| {
                match old.iter().find(|o| same(o, &row)) {
                    Some(mine) => {
                        row.claimed = mine.claimed;
                        row.friendly = mine.friendly.clone();
                    }
                    None => added.push(row.clone()),
                }
                row
            })
            .collect();
        for mine in &old {
            let worth_keeping = mine.claimed || !text_or_empty(&mine.friendly).is_empty();
            if worth_keeping && !rows.iter().any(|r| same(r, mine)) {
                let mut kept = mine.clone();
                kept.lit = false;
                rows.push(kept);
            }
        }
        // What the file says of the new rows is what they were "loaded" as, and what an Undo
        // step from before them puts back.
        for row in &added {
            self.names_loaded
                .entry(Self::name_key(row))
                .or_insert_with(|| text_or_empty(&row.friendly));
            self.held_names
                .entry(Self::name_key(row))
                .or_insert_with(|| text_or_empty(&row.friendly));
        }
        let claimed = |row: &InputRow| (row.claimed, text_or_empty(&row.friendly));
        for steps in [&mut self.undo, &mut self.redo] {
            for marks in steps.iter_mut() {
                for row in &added {
                    marks
                        .entry((row.kind.clone(), row.hw_id))
                        .or_insert_with(|| claimed(row));
                }
            }
        }
        self.fx(Effect::BeginReset);
        self.rows = rows;
        self.lit_index = -1;
        self.connected = true;
        self.read_from_device = true;
        self.list_complete = info.complete;
        self.fx(Effect::EndReset);
        self.fx(Effect::Changed);
    }

    /// The end of every load: the rows are replaced, `loaded_now`, `changed`.
    pub fn set_rows(&mut self, rows: Vec<InputRow>) {
        self.fx(Effect::BeginReset);
        self.rows = rows;
        self.loaded_now();
        self.fx(Effect::EndReset);
        self.fx(Effect::Changed);
    }

    /// `name_key`: OSC's inputs by their uid (the number is only a name).
    pub fn name_key(row: &InputRow) -> String {
        match &row.uid {
            Some(uid) if !uid.is_empty() => osc_friendly_key(uid),
            _ => format!("{}:{}", row.kind, row.hw_id),
        }
    }

    /// `row_names`, in row order (a repeated key keeps its first place, as a dict does).
    pub fn row_names(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for row in &self.rows {
            let key = Self::name_key(row);
            match out.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = text_or_empty(&row.friendly),
                None => out.push((key, text_or_empty(&row.friendly))),
            }
        }
        out
    }

    /// The names the rows hold that the one owner of names was not last given (LG19), each once:
    /// a rename, or an Undo or Redo of one.
    pub fn take_name_changes(&mut self) -> Vec<(String, String)> {
        let mut changes = Vec::new();
        for (key, name) in self.row_names() {
            let was = self.held_names.get(&key).map_or("", String::as_str);
            if was != name {
                self.held_names.insert(key.clone(), name.clone());
                changes.push((key, name));
            }
        }
        changes
    }

    /// `marks`: by control, so a pressed key that wasn't listed adds a row.
    fn marks(&self) -> Marks {
        self.rows
            .iter()
            .map(|r| {
                (
                    (r.kind.clone(), r.hw_id),
                    (r.claimed, text_or_empty(&r.friendly)),
                )
            })
            .collect()
    }

    /// `loaded_now`: no Undo steps, and the names as read, so Save writes only the names
    /// changed here.
    fn loaded_now(&mut self) {
        self.names_loaded = self.row_names().into_iter().collect();
        self.held_names = self.names_loaded.clone();
        self.forget_steps();
    }

    fn forget_steps(&mut self) {
        if !self.undo.is_empty() || !self.redo.is_empty() {
            self.undo.clear();
            self.redo.clear();
            self.fx(Effect::UndoChanged);
        }
    }

    /// `step`: before an edit, keep how it was, for Undo.
    fn step(&mut self) {
        let marks = self.marks();
        self.undo.push(marks);
        if self.undo.len() > UNDO_STEPS {
            let extra = self.undo.len() - UNDO_STEPS;
            self.undo.drain(..extra);
        }
        self.redo.clear();
        self.fx(Effect::UndoChanged);
    }

    fn put_marks(&mut self, marks: &Marks) {
        for row in &mut self.rows {
            // A row added since (a key pressed): it wasn't claimed then.
            let (claimed, friendly) = marks
                .get(&(row.kind.clone(), row.hw_id))
                .cloned()
                .unwrap_or((false, String::new()));
            row.claimed = claimed;
            row.friendly = Value::String(friendly);
        }
        if !self.rows.is_empty() {
            let last = self.rows.len() - 1;
            self.fx(Effect::DataChanged {
                first: 0,
                last,
                roles: vec![ROLE_CLAIMED, ROLE_FRIENDLY],
            });
        }
        self.fx(Effect::UserEdited);
        self.fx(Effect::UndoChanged);
    }

    /// `undo`.
    pub fn undo(&mut self) {
        if let Some(back) = self.undo.pop() {
            let now = self.marks();
            self.redo.push(now);
            self.put_marks(&back);
        }
    }

    /// `redo`.
    pub fn redo(&mut self) {
        if let Some(forward) = self.redo.pop() {
            let now = self.marks();
            self.undo.push(now);
            self.put_marks(&forward);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn in_range(&self, index: i64) -> bool {
        index >= 0 && (index as usize) < self.rows.len()
    }

    /// `setClaimed`.
    pub fn set_claimed(&mut self, index: i64, claimed: bool) {
        if !self.in_range(index) || self.rows[index as usize].claimed == claimed {
            return;
        }
        self.step();
        let at = index as usize;
        self.rows[at].claimed = claimed;
        self.fx(Effect::DataChanged {
            first: at,
            last: at,
            roles: vec![ROLE_CLAIMED],
        });
        self.fx(Effect::UserEdited);
    }

    /// Select All / Clear All (gripe 80): every row's checkbox on screen, one Undo step. Nothing
    /// is written until Save. No step (and no signal) when every row already has that tick.
    pub fn set_all_claimed(&mut self, claimed: bool) {
        if self.rows.iter().all(|r| r.claimed == claimed) {
            return;
        }
        self.step();
        for row in &mut self.rows {
            row.claimed = claimed;
        }
        let last = self.rows.len() - 1;
        self.fx(Effect::DataChanged {
            first: 0,
            last,
            roles: vec![ROLE_CLAIMED],
        });
        self.fx(Effect::UserEdited);
    }

    /// `setFriendly`.
    pub fn set_friendly(&mut self, index: i64, name: &str) {
        if !self.in_range(index) || text_or_empty(&self.rows[index as usize].friendly) == name {
            return;
        }
        self.step();
        let at = index as usize;
        self.rows[at].friendly = Value::String(name.to_string());
        self.fx(Effect::DataChanged {
            first: at,
            last: at,
            roles: vec![ROLE_FRIENDLY],
        });
        self.fx(Effect::UserEdited);
    }

    fn set_lit(&mut self, index: i64, lit: bool) {
        if !self.in_range(index) || self.rows[index as usize].lit == lit {
            return;
        }
        let at = index as usize;
        self.rows[at].lit = lit;
        self.fx(Effect::DataChanged {
            first: at,
            last: at,
            roles: vec![ROLE_LIT],
        });
    }

    /// `markPressed`: ticks the row (an Undo step) and lights it.
    pub fn mark_pressed(&mut self, kind: &str, hw_id: i64) {
        let Some(i) = self
            .rows
            .iter()
            .position(|r| r.kind == kind && r.hw_id == hw_id)
        else {
            return;
        };
        if !self.rows[i].claimed {
            self.set_claimed(i as i64, true);
        }
        if self.lit_index == i as i64 {
            return;
        }
        if self.lit_index >= 0 {
            let old = self.lit_index;
            self.set_lit(old, false);
        }
        self.lit_index = i as i64;
        self.set_lit(i as i64, true);
        self.fx(Effect::RowActivated(i as i64));
    }

    /// `on_key` after the checks the model makes (the event exists, the loaded device is
    /// Keyboard, it is not synthetic, not a release, no text box has the focus): a key that
    /// was not listed is added selected, as an Undo step like a press. `label` is the key's
    /// name from the table, or "Key <scan>".
    pub fn key_pressed(&mut self, scan: i64, extended: bool, label: &str) {
        let hid = key_id(scan, extended);
        let found = self
            .rows
            .iter()
            .position(|r| r.kind == "key" && r.hw_id == hid);
        if found.is_none() {
            self.step();
            self.rows.push(InputRow::new(
                "key",
                hid,
                label.to_string(),
                true,
                Value::String(String::new()),
            ));
            let at = self.rows.len() - 1;
            self.fx(Effect::RowInserted(at));
            self.fx(Effect::Changed);
        }
        self.mark_pressed("key", hid);
    }

    /// Why Save writes nothing, "" when it may: a stick with an empty list would save an
    /// empty claim and wipe its ticks (DEV10). Keyboard, OSC and Xbox may have no rows.
    pub fn save_blocked_reason(&self) -> &str {
        if self.rows.is_empty() && !self.is_keyboard() && !self.is_osc() && !self.is_xbox() {
            "This device has no controls listed, so nothing was saved."
        } else {
            ""
        }
    }

    /// What `saveClaim` reads from the rows.
    pub fn save_input(&self) -> SaveInput {
        let ids = |kind: &str| -> Vec<i64> {
            self.rows
                .iter()
                .filter(|r| r.kind == kind && r.claimed)
                .map(|r| r.hw_id)
                .collect()
        };
        // The window is non-modal: only the names changed here are written; a name saved
        // elsewhere since it opened stays.
        let edited: Vec<(String, String)> = self
            .row_names()
            .into_iter()
            .filter(|(key, name)| name != self.names_loaded.get(key).map_or("", String::as_str))
            .collect();
        // A name is kept only for a claimed control (03 S42).
        let claimed_keys: BTreeSet<String> = self
            .rows
            .iter()
            .filter(|r| r.claimed)
            .map(Self::name_key)
            .collect();
        SaveInput {
            buttons: ids("button"),
            axes: ids("axis"),
            hats: ids("hat"),
            keys: ids("key"),
            edited,
            claimed_keys,
        }
    }
}

/// The ticks and names a Save writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveInput {
    pub buttons: Vec<i64>,
    pub axes: Vec<i64>,
    pub hats: Vec<i64>,
    pub keys: Vec<i64>,
    /// The names changed in this window, by friendly key (in row order of the names map).
    pub edited: Vec<(String, String)>,
    pub claimed_keys: BTreeSet<String>,
}

/// What a Save knows besides the rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveParams {
    pub name: String,
    pub direction: String,
    pub guid: String,
    /// The plugged-in check (by id and name), asked only where it was asked before: a device with an id
    /// that is not an output.
    pub connected: bool,
    pub keyboard: bool,
    /// The picture Add / Change Image kept in the window's edit ("" when none).
    pub photo: String,
    pub remove_image: bool,
}

/// `str(value)` of a JSON value as it is printed.
fn py_str(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Null => "None".to_string(),
        other => other.to_string(),
    }
}

/// The one page size (the Device Mapping Editor's, GL-270): `hardware_profile.PAGE_SIZE`.
fn page_default(key: &str) -> Value {
    crate::device_map::hardware::page_size()
        .get(key)
        .cloned()
        .unwrap_or(Value::Null)
}

/// The module file's document after a Save (`saveClaim`'s `change(doc)`): the claim, the
/// kind, device, direction and bound name, the page defaults and the picture. Returns the
/// friendly names written. `set_device_photo(doc, photo)` is `store.set_device_photo` (an
/// output's photo is its map's bottom background picture) and `normal_ref` is
/// `store.normal_ref`; the module file is written by the store, not here.
pub fn apply_claim(
    doc: &mut Map<String, Value>,
    input: &SaveInput,
    p: &SaveParams,
    set_device_photo: &mut dyn FnMut(&mut Map<String, Value>, &str),
    normal_ref: &dyn Fn(&str) -> String,
) -> Map<String, Value> {
    let old_names = doc
        .get("claim")
        .and_then(Value::as_object)
        .and_then(|c| c.get("friendly"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut merged: Map<String, Value> = Map::new();
    for (key, value) in &old_names {
        if truthy(value) {
            merged.insert(key.clone(), Value::String(py_str(value)));
        }
    }
    for (key, text) in &input.edited {
        if text.is_empty() {
            merged.shift_remove(key);
        } else {
            merged.insert(key.clone(), Value::String(text.clone()));
        }
    }
    let friendly: Map<String, Value> = merged
        .into_iter()
        .filter(|(k, _)| input.claimed_keys.contains(k))
        .collect();
    doc.insert("kind".into(), json!("control.hardware"));
    // A device that isn't plugged in keeps the name and id its file has (03 S109, S150).
    let unplugged = !p.guid.is_empty() && !p.connected;
    if !unplugged || !doc.contains_key("device") {
        doc.insert("device".into(), json!(p.name));
    }
    let output = modules::is_output_name(&p.name);
    if output {
        doc.insert("direction".into(), json!("dest"));
    } else if !p.guid.is_empty() && p.connected {
        // A physical stick is an input (a file the old Output menu marked "dest" blocked
        // every input; saving here repairs it).
        doc.insert("direction".into(), json!("source"));
    } else if !matches!(
        doc.get("direction").and_then(Value::as_str),
        Some("source" | "dest")
    ) {
        let direction = if p.direction.is_empty() {
            "source"
        } else {
            &p.direction
        };
        doc.insert("direction".into(), json!(direction));
    }
    if !p.guid.is_empty() {
        // The id stays local-only; stored for this machine's bind, not exported.
        if !unplugged || !doc.contains_key("boundName") {
            doc.insert("boundName".into(), json!(p.name));
        }
        if !unplugged || !doc.contains_key("boundGuidLocal") {
            doc.insert("boundGuidLocal".into(), json!(p.guid));
        }
    }
    let mut claim = Map::new();
    claim.insert("buttons".into(), json!(input.buttons));
    claim.insert("axes".into(), json!(input.axes));
    claim.insert("hats".into(), json!(input.hats));
    claim.insert("keys".into(), json!(input.keys));
    claim.insert("friendly".into(), Value::Object(friendly.clone()));
    if p.keyboard && input.keys.is_empty() {
        claim.insert("keysChosen".into(), json!(true));
    }
    doc.insert("claim".into(), Value::Object(claim));
    if !doc.contains_key("space") {
        doc.insert("space".into(), json!("world"));
    }
    for key in ["pageW", "pageH", "photoWell"] {
        if !doc.contains_key(key) {
            doc.insert(key.into(), page_default(key));
        }
    }
    if !doc.contains_key("nodes") {
        doc.insert("nodes".into(), json!([]));
    }
    if output {
        if !p.photo.is_empty() {
            // An output's photo: the bottom background picture (07 S127).
            set_device_photo(doc, &p.photo);
        }
    } else if !p.photo.is_empty() {
        // An input's device image: its own file, not a map layer.
        doc.insert(DEVICE_IMAGE_KEY.into(), json!(normal_ref(&p.photo)));
    } else if p.remove_image {
        doc.shift_remove(DEVICE_IMAGE_KEY);
    }
    friendly
}

/// The check after a Save wrote the file (`saveClaim`): the field whose ids read back
/// differently from what was written, `None` when buttons, axes and hats all match.
pub fn claim_mismatch(written: &Value, input: &SaveInput) -> Option<&'static str> {
    let got = written.get("claim").filter(|c| c.is_object());
    let read = |key: &str| -> Option<Vec<i64>> {
        let list = got
            .and_then(|c| c.get(key))
            .filter(|v| truthy(v))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        list.iter().map(|v| v.as_i64()).collect()
    };
    for (field, wrote) in [
        ("buttons", &input.buttons),
        ("axes", &input.axes),
        ("hats", &input.hats),
    ] {
        if read(field).as_ref() != Some(wrote) {
            return Some(field);
        }
    }
    None
}

/// The `SaveInput` [`save_input_json`] wrote.
pub fn save_input_of(value: &Value) -> SaveInput {
    let ids = |key: &str| -> Vec<i64> {
        value[key]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default()
    };
    SaveInput {
        buttons: ids("buttons"),
        axes: ids("axes"),
        hats: ids("hats"),
        keys: ids("keys"),
        edited: value["edited"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|p| {
                        (
                            p[0].as_str().unwrap_or("").to_string(),
                            p[1].as_str().unwrap_or("").to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        claimed_keys: value["claimed_keys"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests;
