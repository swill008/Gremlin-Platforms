// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox page's rules (06): the ViGEmBus check line, the Output View's list (one
//! parent row per pad control, one child row per bound source), the pad sections, the chip rows
//! of one pad and the live values of a pad. No Qt and no timers: a model calls these and owns
//! the timers (50 ms live poll, the axis repaint step), the signals.
//!
//! What the backend supplies ([`XboxBackend`]): reading
//! the open profile (which input maps to which pad control, the usages), the readable
//! device and input names (the pairing, the Logical Device registry), the output module
//! (`output.xbox_state`, `xbox_pads_on`, the driver checks) and opening the download page.
//! The backend hands the rules plain data ([`Device`], [`Item`], [`MapRef`]); the rules are
//! checked against saved answers over fakes (`xbox_device_window/testdata`).

use std::collections::{BTreeSet, HashMap};

use gremlin_core::pytext::{is_space, lower, strip};
use gremlin_core::search_tags;
use serde_json::{json, Value};

/// The live poll's step in milliseconds (`POLL_MS`).
pub const POLL_MS: u32 = 50;

/// Most pads (`vigem.xbox.MAX_PADS`).
pub const MAX_PADS: i64 = 4;

/// The Xbox controls in `XboxTarget` order: profile name, label.
pub const TARGETS: [(&str, &str); 22] = [
    ("left_stick_x", "Left Stick X"),
    ("left_stick_y", "Left Stick Y"),
    ("right_stick_x", "Right Stick X"),
    ("right_stick_y", "Right Stick Y"),
    ("left_trigger", "Left Trigger"),
    ("right_trigger", "Right Trigger"),
    ("a", "A"),
    ("b", "B"),
    ("x", "X"),
    ("y", "Y"),
    ("left_shoulder", "LB"),
    ("right_shoulder", "RB"),
    ("left_thumb", "LS"),
    ("right_thumb", "RS"),
    ("start", "Start"),
    ("back", "Back"),
    ("guide", "Guide"),
    ("dpad_up", "DPad Up"),
    ("dpad_down", "DPad Down"),
    ("dpad_left", "DPad Left"),
    ("dpad_right", "DPad Right"),
    ("dpad", "DPad"),
];

/// The Find bar's type choices: label, value.
pub const TYPE_CHOICES: [(&str, &str); 5] = [
    ("All types", "all"),
    ("Sticks", "stick"),
    ("Triggers", "trigger"),
    ("Buttons", "button"),
    ("D-Pad", "dpad"),
];

/// The Find bar's ticks: label, name.
pub const FILTERS: [(&str, &str); 1] = [("Show only bound controls", "sending")];

/// The Output View's row roles in id order (`UserRole + 1 + index`): `control_layout.ROW_DEFAULTS`
/// then `fixedGroup`, `liveIndex`, `sending`.
pub const ROLES: [&str; 35] = [
    "rowKind",
    "key",
    "title",
    "subtitle",
    "parentKey",
    "groupKey",
    "groupName",
    "systemName",
    "userName",
    "writerId",
    "axisMode",
    "axisScale",
    "inverted",
    "sequenceIndex",
    "canInvert",
    "childCount",
    "extraWriters",
    "cantSend",
    "bindingCount",
    "bindingTargets",
    "actionTypes",
    "outputNotFound",
    "otherModes",
    "hasCondition",
    "customName",
    "groupCounts",
    "groupNoBindings",
    "groupOutputNotFound",
    "groupOutputDevices",
    "groupActionTypes",
    "groupCustomNames",
    "groupOtherModes",
    "fixedGroup",
    "liveIndex",
    "sending",
];

/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;

/// The role id of a role name.
pub fn role_id(name: &str) -> Option<i32> {
    ROLES
        .iter()
        .position(|r| *r == name)
        .map(|i| USER_ROLE + 1 + i as i32)
}

/// The value a row has for a role it does not set.
pub fn role_default(name: &str) -> Value {
    match name {
        "axisScale" => json!(1.0),
        "sequenceIndex" | "liveIndex" => json!(-1),
        "childCount"
        | "extraWriters"
        | "bindingCount"
        | "groupNoBindings"
        | "groupOutputNotFound"
        | "groupCustomNames" => json!(0),
        "inverted" | "canInvert" | "outputNotFound" | "hasCondition" | "customName" | "sending" => {
            json!(false)
        }
        "fixedGroup" => json!(true),
        "bindingTargets" | "actionTypes" | "otherModes" | "groupCounts" | "groupOutputDevices"
        | "groupActionTypes" | "groupOtherModes" => json!([]),
        _ => json!(""),
    }
}

// ---- What the page needs from the program ----

/// The program's side of the Xbox page: the open
/// profile, the output module and the two places the page can open. One call each; a
/// raising call is logged by the caller and reads as nothing there.
pub trait XboxBackend: Send + Sync {
    /// The devices of the open profile that have a Map to Xbox, with only the inputs that have
    /// one (no profile: none).
    fn devices(&self) -> Vec<Device>;
    /// Every Map to Xbox in the open profile, any mode (`pad_bindings`).
    fn bound(&self) -> Vec<BoundRef>;
    /// The pads that are on (`output.xbox_pads_on`).
    fn pads_on(&self) -> Vec<i64>;
    /// The pad's name in the output module (`output.xbox_pad_label`).
    fn pad_label(&self, pad: i64) -> String;
    /// What the Xbox output module sends to the pad (`output.xbox_state`).
    fn state(&self, pad: i64) -> HashMap<String, f64>;
    /// The ViGEmBus check: installed, version (read only when installed) and problem.
    fn driver(&self) -> DriverStatus;
    /// Opens the ViGEmBus releases page.
    fn open_download(&self);
    /// Opens the Windows game controllers panel (joy.cpl).
    fn open_game_controllers(&self);
}

static BACKEND: std::sync::Mutex<Option<std::sync::Arc<dyn XboxBackend>>> =
    std::sync::Mutex::new(None);

/// Installs the program's side (at start-up); replaces an earlier one.
pub fn set_backend(backend: std::sync::Arc<dyn XboxBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, `None` before the program installs one.
pub fn backend() -> Option<std::sync::Arc<dyn XboxBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// ---- The controls ----

fn target_index(value: &str) -> Option<usize> {
    TARGETS.iter().position(|(v, _)| *v == value)
}

/// `XboxTarget.kind`: stick, trigger, hat (the D-pad control) or button.
fn target_kind(value: &str) -> &'static str {
    match value {
        "left_stick_x" | "left_stick_y" | "right_stick_x" | "right_stick_y" => "stick",
        "left_trigger" | "right_trigger" => "trigger",
        "dpad" => "hat",
        _ => "button",
    }
}

/// The Find bar's type word (`type_of`): stick, trigger, button or dpad.
pub fn type_of(value: &str) -> &'static str {
    match value {
        "dpad_up" | "dpad_down" | "dpad_left" | "dpad_right" | "dpad" => "dpad",
        v => target_kind(v),
    }
}

/// The row's icon and live kind (`kind_of`): axis, button or hat.
pub fn kind_of(value: &str) -> &'static str {
    match type_of(value) {
        "stick" | "trigger" => "axis",
        "dpad" => "hat",
        _ => "button",
    }
}

/// `wiring.XBOX_SHORT` with its fallback for a name it does not know.
fn xbox_chip(target: &str) -> String {
    let key = lower(strip(target)).replace('-', "_");
    let short = match key.as_str() {
        "left_stick_x" => "LSX",
        "left_stick_y" => "LSY",
        "right_stick_x" => "RSX",
        "right_stick_y" => "RSY",
        "left_trigger" => "LT",
        "right_trigger" => "RT",
        "a" => "A",
        "b" => "B",
        "x" => "X",
        "y" => "Y",
        "left_shoulder" => "LB",
        "right_shoulder" => "RB",
        "left_thumb" => "LS",
        "right_thumb" => "RS",
        "start" => "Str",
        "back" => "Bak",
        "guide" => "G",
        "dpad_up" => "U",
        "dpad_down" => "D",
        "dpad_left" => "L",
        "dpad_right" => "R",
        "dpad" => "Hat",
        _ => "",
    };
    if !short.is_empty() {
        return short.to_string();
    }
    let head: String = key.chars().take(3).collect();
    if head.is_empty() {
        "xb".to_string()
    } else {
        head
    }
}

/// `axis_names.short_name`.
fn axis_short(number: i64) -> String {
    match number {
        1 => "X".into(),
        2 => "Y".into(),
        3 => "Z".into(),
        4 => "Rx".into(),
        5 => "Ry".into(),
        6 => "Rz".into(),
        7 => "S1".into(),
        8 => "S2".into(),
        n => format!("A{n}"),
    }
}

/// `modules.ids.guid_key`: lower case, no braces, no dashes.
pub fn guid_key(value: &str) -> String {
    lower(
        &strip(value)
            .trim_matches(|c| c == '{' || c == '}')
            .replace('-', ""),
    )
}

// ---- What the backend hands over ----

/// The input kinds the page tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Axis,
    Button,
    Hat,
    /// Any other input type (keyboard, mouse, ...): listed as a source, never a chip.
    Other,
}

/// A Map to Xbox in an input's bindings (`xbox_maps_for_item`): pad and control name.
pub type MapRef = (i64, String);

/// One input of the open profile.
#[derive(Debug, Clone)]
pub struct Item {
    pub kind: InputKind,
    /// The input's number; `None` when it is not a number.
    pub id: Option<i64>,
    /// The readable name ("Button 1", "Button 1 — Name").
    pub text: String,
    pub maps: Vec<MapRef>,
}

/// One device of the open profile with its inputs, in profile order.
#[derive(Debug, Clone)]
pub struct Device {
    pub guid: String,
    /// `pairing.device_label`.
    pub name: String,
    pub items: Vec<Item>,
}

/// Every source bound to the pad's control, one "Device · Input" each (`incoming_list`).
pub fn incoming_list(devices: &[Device], pad: i64, target: &str) -> Vec<String> {
    let mut hits = Vec::new();
    for dev in devices {
        for item in &dev.items {
            if item.maps.iter().any(|(p, t)| *p == pad && t == target) {
                hits.push(format!("{} · {}", dev.name, item.text));
            }
        }
    }
    hits
}

// ---- The ViGEmBus line ----

/// The check line at the top of the Xbox Viewer (`XboxDriverStatus`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriverStatus {
    pub installed: bool,
    pub ready: bool,
    pub version: String,
    /// Xbox output is switched off (03 S147): the page says so instead of the driver line.
    pub output_off: bool,
    problem: (String, String),
}

impl DriverStatus {
    /// From the output module's answers: installed, version (only read when installed) and
    /// the problem pair (`("", "")` when the driver works).
    pub fn load(installed: bool, version: &str, problem: (String, String)) -> DriverStatus {
        DriverStatus {
            installed,
            ready: problem.0.is_empty(),
            version: if installed {
                version.to_string()
            } else {
                String::new()
            },
            output_off: false,
            problem,
        }
    }

    pub fn status_text(&self) -> String {
        if self.ready {
            "ViGEmBus driver found".to_string()
        } else {
            self.problem.0.clone()
        }
    }

    pub fn hint(&self) -> String {
        self.problem.1.clone()
    }
}

/// Where the ViGEmBus releases are.
pub const VIGEM_DOWNLOAD: &str = "https://github.com/nefarius/ViGEmBus/releases";

// ---- The Output View's list ----

/// The Find bar's state and the pad of one list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub search: String,
    pub type_filter: String,
    pub sending_only: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Filter {
            search: String::new(),
            type_filter: "all".into(),
            sending_only: false,
        }
    }
}

impl Filter {
    /// `setFilter`: the search is trimmed, an empty type means all.
    pub fn set(search: &str, type_name: &str, sending_only: bool) -> Filter {
        Filter {
            search: strip(search).to_string(),
            type_filter: if type_name.is_empty() {
                "all".into()
            } else {
                type_name.to_string()
            },
            sending_only,
        }
    }

    /// Whether a target row passes the type filter, the sending-only filter and the search text.
    fn matches(&self, target: &str, sources: &[String]) -> bool {
        if !matches!(self.type_filter.as_str(), "" | "all") && type_of(target) != self.type_filter {
            return false;
        }
        if self.sending_only && sources.is_empty() {
            return false;
        }
        let search = search_tags::split(&self.search);
        let lowered = lower(&search.text);
        let words: Vec<&str> = lowered.split(is_space).filter(|w| !w.is_empty()).collect();
        if search.is_blank() {
            return true;
        }
        let label = TARGETS[target_index(target).unwrap_or(0)].1;
        let mut parts = vec![label.to_string()];
        parts.extend(sources.iter().cloned());
        let shown = parts.join(" ");
        let hay = lower(&shown);
        search.tags_in(&shown) && words.iter().all(|w| hay.contains(w))
    }
}

/// One row of the list; the roles it does not set have their [`role_default`].
#[derive(Debug, Clone, PartialEq)]
pub struct ListRow {
    pub parent: bool,
    pub key: String,
    pub title: String,
    pub system_name: String,
    pub child_count: i64,
    pub live_index: i64,
    pub sending: bool,
    pub parent_key: String,
    pub sequence_index: i64,
}

impl ListRow {
    /// The value of a role (`data`); `None` for a name that is no role.
    pub fn role(&self, name: &str) -> Option<Value> {
        if !ROLES.contains(&name) {
            return None;
        }
        Some(match name {
            "rowKind" => json!(if self.parent { "parent" } else { "child" }),
            "key" => json!(self.key),
            "title" => json!(self.title),
            "systemName" => json!(self.system_name),
            "childCount" => json!(self.child_count),
            "liveIndex" => json!(self.live_index),
            "sending" => json!(self.sending),
            "parentKey" => json!(self.parent_key),
            "sequenceIndex" => json!(self.sequence_index),
            other => role_default(other),
        })
    }

    /// The whole row as roles in id order.
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        for name in ROLES {
            if let Some(v) = self.role(name) {
                map.insert(name.to_string(), v);
            }
        }
        Value::Object(map)
    }
}

/// The rows for a pad, controls in pad order.
pub fn build_rows(devices: &[Device], pad: i64, filter: &Filter) -> Vec<ListRow> {
    let mut rows = Vec::new();
    for (index, (value, label)) in TARGETS.iter().enumerate() {
        let sources = incoming_list(devices, pad, value);
        if !filter.matches(value, &sources) {
            continue;
        }
        let key = format!("parent:{}:{}", kind_of(value), value);
        rows.push(ListRow {
            parent: true,
            key: key.clone(),
            title: (*label).to_string(),
            system_name: (*label).to_string(),
            child_count: sources.len() as i64,
            live_index: index as i64,
            sending: !sources.is_empty(),
            parent_key: String::new(),
            sequence_index: -1,
        });
        for (n, text) in sources.iter().enumerate() {
            rows.push(ListRow {
                parent: false,
                key: format!("child:{value}:{n}"),
                title: text.clone(),
                system_name: String::new(),
                child_count: 0,
                live_index: -1,
                sending: true,
                parent_key: key.clone(),
                sequence_index: n as i64,
            });
        }
    }
    rows
}

/// `setSelection`: only parent rows stay selected.
pub fn selection_keys(keys: &[String]) -> Vec<String> {
    keys.iter()
        .filter(|k| k.starts_with("parent:"))
        .cloned()
        .collect()
}

/// `parentCount`.
pub fn parent_count(rows: &[ListRow]) -> i64 {
    rows.iter().filter(|r| r.parent).count() as i64
}

/// `keyAt`: "" outside the rows.
pub fn key_at(rows: &[ListRow], row: i64) -> String {
    usize::try_from(row)
        .ok()
        .and_then(|i| rows.get(i))
        .map(|r| r.key.clone())
        .unwrap_or_default()
}

/// What a setter did, for the model to emit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Changes {
    /// The rows were rebuilt (model reset, `revisionChanged`).
    pub rebuilt: bool,
    /// `stampChanged`.
    pub stamp: bool,
    /// The pad id / live flag property changed.
    pub property: bool,
    /// The poll timer: `Some(true)` start, `Some(false)` stop.
    pub poll: Option<bool>,
    /// Read the live values at once.
    pub poll_now: bool,
}

/// The live part of one pad's list (`XboxOutputListModel`): pad, live flag, last values, stamp.
#[derive(Debug, Clone)]
pub struct ListLive {
    pub pad_id: i64,
    pub live_active: bool,
    pub stamp: i64,
    values: HashMap<String, f64>,
}

impl Default for ListLive {
    fn default() -> Self {
        ListLive {
            pad_id: 1,
            live_active: false,
            stamp: 0,
            values: HashMap::new(),
        }
    }
}

impl ListLive {
    /// Clamped 1..=4; the same pad changes nothing.
    pub fn set_pad_id(&mut self, pad_id: i64) -> Changes {
        let ident = pad_id.clamp(1, MAX_PADS);
        if ident == self.pad_id {
            return Changes::default();
        }
        self.pad_id = ident;
        self.values.clear();
        self.stamp += 1;
        Changes {
            rebuilt: true,
            stamp: true,
            property: true,
            ..Changes::default()
        }
    }

    /// Turns the Live view on or off; reports the property change and the polling to start or stop.
    pub fn set_live_active(&mut self, on: bool) -> Changes {
        if on == self.live_active {
            return Changes::default();
        }
        self.live_active = on;
        if on {
            Changes {
                property: true,
                poll: Some(true),
                poll_now: true,
                ..Changes::default()
            }
        } else {
            let mut c = Changes {
                property: true,
                poll: Some(false),
                ..Changes::default()
            };
            if !self.values.is_empty() {
                self.values.clear();
                self.stamp += 1;
                c.stamp = true;
            }
            c
        }
    }

    /// A poll with the output module's snapshot; true when the stamp moved.
    pub fn poll(&mut self, snap: &HashMap<String, f64>) -> bool {
        if *snap != self.values {
            self.values = snap.clone();
            self.stamp += 1;
            return true;
        }
        false
    }

    /// `kindAt`.
    pub fn kind_at(index: i64) -> &'static str {
        usize::try_from(index)
            .ok()
            .and_then(|i| TARGETS.get(i))
            .map(|(v, _)| kind_of(v))
            .unwrap_or("")
    }

    /// `valueAt`: a trigger sends 0..1, the row's bar reads -1..1 from the left.
    pub fn value_at(&self, index: i64) -> f64 {
        let Some((value, _)) = usize::try_from(index).ok().and_then(|i| TARGETS.get(i)) else {
            return 0.0;
        };
        let v = self.values.get(*value).copied().unwrap_or(0.0);
        if type_of(value) == "trigger" {
            v * 2.0 - 1.0
        } else {
            v
        }
    }
}

// ---- The pad sections ----

/// A Map to Xbox seen anywhere in the open profile (`pad_bindings`): pad, device guid, the
/// device's shown name and the control.
pub type BoundRef = (i64, String, String, String);

/// One pad section row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub pad_id: i64,
    pub title: String,
    pub driven_by: String,
    pub bound_count: i64,
}

impl Section {
    pub fn to_json(&self) -> Value {
        json!({
            "padId": self.pad_id,
            "title": self.title,
            "drivenBy": self.driven_by,
            "boundCount": self.bound_count,
        })
    }
}

/// `XboxPadSectionsModel.reload`'s rows: one per pad that is on and has a Map to Xbox.
pub fn build_sections(pads_on: &[i64], bound: &[BoundRef]) -> Vec<Section> {
    let mut rows = Vec::new();
    for &pad in pads_on {
        let mine: Vec<&BoundRef> = bound.iter().filter(|b| b.0 == pad).collect();
        if mine.is_empty() {
            continue;
        }
        let mut names: Vec<String> = mine
            .iter()
            .map(|b| b.2.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        names.sort_by_key(|n| lower(n));
        let controls: BTreeSet<&str> = mine.iter().map(|b| b.3.as_str()).collect();
        rows.push(Section {
            pad_id: pad,
            title: format!("Xbox 360 {pad}"),
            driven_by: names.join(", "),
            bound_count: controls.len() as i64,
        });
    }
    rows
}

/// What a sections reload does to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionsUpdate {
    /// The same pads and facts: nothing.
    Same,
    /// The same pads, new header facts: `dataChanged` over every row, no reset.
    DataChanged,
    /// Other pads: a model reset and `countChanged`.
    Reset,
}

pub fn sections_update(old: &[Section], new: &[Section]) -> SectionsUpdate {
    let same_pads =
        old.len() == new.len() && old.iter().zip(new).all(|(a, b)| a.pad_id == b.pad_id);
    if same_pads {
        if old != new {
            SectionsUpdate::DataChanged
        } else {
            SectionsUpdate::Same
        }
    } else {
        SectionsUpdate::Reset
    }
}

// ---- The chip rows of one pad ----

/// One chip: a source input and the pad control it drives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    pub identifier: i64,
    pub label: String,
    pub kind: &'static str,
    pub xbox_target: String,
    pub xbox_label: String,
    pub xbox_chip: String,
}

impl Chip {
    fn to_json(&self) -> Value {
        json!({
            "identifier": self.identifier,
            "label": self.label,
            "kind": self.kind,
            "xboxTarget": self.xbox_target,
            "xboxLabel": self.xbox_label,
            "xboxChip": self.xbox_chip,
        })
    }
}

/// One device row of the chips: its axes and its buttons (and hats).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChipRow {
    pub guid: String,
    pub name: String,
    pub axes: Vec<Chip>,
    pub buttons: Vec<Chip>,
}

impl ChipRow {
    pub fn to_json(&self) -> Value {
        json!({
            "guid": self.guid,
            "name": self.name,
            "axes": self.axes.iter().map(Chip::to_json).collect::<Vec<_>>(),
            "buttons": self.buttons.iter().map(Chip::to_json).collect::<Vec<_>>(),
        })
    }
}

fn source_label(kind: InputKind, id: i64) -> String {
    match kind {
        InputKind::Axis => axis_short(id),
        InputKind::Hat => format!("H{id}"),
        _ => id.to_string(),
    }
}

/// `pad_chips`: one row per device that drives the pad, rows by shown name. `pad_label` is the
/// output module's name of the pad (`output.xbox_pad_label`).
pub fn pad_chips(devices: &[Device], pad: i64, pad_label: &str) -> Vec<ChipRow> {
    let mut rows: Vec<ChipRow> = Vec::new();
    for dev in devices {
        let mut axes: Vec<Chip> = Vec::new();
        let mut buttons: Vec<Chip> = Vec::new();
        let mut seen: Vec<(&'static str, i64, String)> = Vec::new();
        for item in &dev.items {
            let kind = match item.kind {
                InputKind::Axis => "axis",
                InputKind::Button => "button",
                InputKind::Hat => "hat",
                InputKind::Other => continue,
            };
            let Some(id) = item.id else { continue };
            for (pid, target) in &item.maps {
                let key = (kind, id, target.clone());
                if *pid != pad || seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                // `wiring.xbox_dest`: the target's label, else its name with spaces.
                let name = lower(target);
                let label = target_index(&strip(&name).replace('-', "_"))
                    .map(|i| TARGETS[i].1.to_string())
                    .unwrap_or_else(|| name.replace('_', " "));
                let label = if label.is_empty() {
                    "Xbox".to_string()
                } else {
                    label
                };
                let chip = Chip {
                    identifier: id,
                    label: source_label(item.kind, id),
                    kind,
                    xbox_target: target.clone(),
                    xbox_label: format!("{pad_label} · {label}"),
                    xbox_chip: xbox_chip(target),
                };
                if kind == "axis" {
                    axes.push(chip);
                } else {
                    buttons.push(chip);
                }
            }
        }
        if axes.is_empty() && buttons.is_empty() {
            continue;
        }
        let order = |k: &str| match k {
            "axis" => 0,
            "button" => 1,
            _ => 2,
        };
        for chips in [&mut axes, &mut buttons] {
            chips.sort_by(|a, b| {
                (order(a.kind), a.identifier, &a.xbox_target).cmp(&(
                    order(b.kind),
                    b.identifier,
                    &b.xbox_target,
                ))
            });
        }
        rows.push(ChipRow {
            guid: dev.guid.clone(),
            name: dev.name.clone(),
            axes,
            buttons,
        });
    }
    rows.sort_by_key(|r| lower(&r.name));
    rows
}

/// `axisLines`.
pub fn axis_lines(rows: &[ChipRow]) -> i64 {
    rows.iter().filter(|r| !r.axes.is_empty()).count() as i64
}

/// `buttonLines`.
pub fn button_lines(rows: &[ChipRow]) -> i64 {
    rows.iter().filter(|r| !r.buttons.is_empty()).count() as i64
}

// ---- The live values of one pad section ----

/// What an input module event tells (`XboxPadLive._on_event`): device, input, its value.
#[derive(Debug, Clone)]
pub struct LiveEvent {
    pub guid: String,
    pub identifier: Option<i64>,
    pub kind: InputKind,
    /// An axis value (`None` when it is not a number).
    pub value: Option<f64>,
    pub pressed: bool,
}

/// What a `PadLive` call asks the model to emit or do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LiveEmit {
    pub pad_id: bool,
    pub active: bool,
    pub axis_stamp: bool,
    pub button_stamp: bool,
    pub xbox_stamp: bool,
    /// Start the single-shot axis repaint timer.
    pub start_axis_timer: bool,
    /// Stop the axis timer.
    pub stop_axis_timer: bool,
    /// The poll timer: `Some(true)` start, `Some(false)` stop.
    pub poll: Option<bool>,
    /// Read the Xbox side at once.
    pub poll_now: bool,
}

/// `XboxPadLive`'s state.
#[derive(Debug, Clone)]
pub struct PadLive {
    pub pad_id: i64,
    pub active: bool,
    pub axis_stamp: i64,
    pub button_stamp: i64,
    pub xbox_stamp: i64,
    hw_axis: HashMap<(String, i64), f64>,
    hw_button: HashMap<(String, i64), f64>,
    xbox: HashMap<String, f64>,
    axis_dirty: bool,
    axis_timer_active: bool,
}

impl Default for PadLive {
    fn default() -> Self {
        PadLive {
            pad_id: 1,
            active: false,
            axis_stamp: 0,
            button_stamp: 0,
            xbox_stamp: 0,
            hw_axis: HashMap::new(),
            hw_button: HashMap::new(),
            xbox: HashMap::new(),
            axis_dirty: false,
            axis_timer_active: false,
        }
    }
}

impl PadLive {
    /// A live input event: updates the shown values while the window is active.
    pub fn on_event(&mut self, ev: &LiveEvent) -> LiveEmit {
        let mut out = LiveEmit::default();
        if !self.active {
            return out;
        }
        let Some(id) = ev.identifier else { return out };
        let key = (guid_key(&ev.guid), id);
        match ev.kind {
            InputKind::Axis => {
                let Some(v) = ev.value else { return out };
                self.hw_axis.insert(key, v);
                self.axis_dirty = true;
                if !self.axis_timer_active {
                    self.axis_timer_active = true;
                    out.start_axis_timer = true;
                }
            }
            InputKind::Button => {
                self.hw_button
                    .insert(key, if ev.pressed { 1.0 } else { 0.0 });
                self.button_stamp += 1;
                out.button_stamp = true;
            }
            _ => {}
        }
        out
    }

    /// The axis timer fired.
    pub fn flush_axes(&mut self) -> LiveEmit {
        self.axis_timer_active = false;
        let mut out = LiveEmit::default();
        if self.axis_dirty {
            self.axis_dirty = false;
            self.axis_stamp += 1;
            out.axis_stamp = true;
        }
        out
    }

    /// `hwAxis`.
    pub fn hw_axis(&self, guid: &str, id: i64) -> f64 {
        self.hw_axis
            .get(&(guid_key(guid), id))
            .copied()
            .unwrap_or(0.0)
    }

    /// `hwButton`.
    pub fn hw_button(&self, guid: &str, id: i64) -> f64 {
        self.hw_button
            .get(&(guid_key(guid), id))
            .copied()
            .unwrap_or(0.0)
    }

    /// A poll with the output module's snapshot.
    pub fn poll(&mut self, snap: &HashMap<String, f64>) -> LiveEmit {
        let mut out = LiveEmit::default();
        if *snap != self.xbox {
            self.xbox = snap.clone();
            self.xbox_stamp += 1;
            out.xbox_stamp = true;
        }
        out
    }

    /// `xboxValue`.
    pub fn xbox_value(&self, pad_id: i64, target: &str) -> f64 {
        if pad_id != self.pad_id {
            return 0.0;
        }
        let key = lower(strip(target)).replace('-', "_");
        self.xbox.get(&key).copied().unwrap_or(0.0)
    }

    fn clear(&mut self, out: &mut LiveEmit) {
        self.hw_axis.clear();
        self.hw_button.clear();
        self.xbox.clear();
        self.axis_stamp += 1;
        self.button_stamp += 1;
        self.xbox_stamp += 1;
        out.axis_stamp = true;
        out.button_stamp = true;
        out.xbox_stamp = true;
    }

    /// Sets the pad id (no clamp here: the pad sections ask for the pad they show).
    pub fn set_pad_id(&mut self, pad_id: i64) -> LiveEmit {
        let mut out = LiveEmit::default();
        if pad_id == self.pad_id {
            return out;
        }
        self.pad_id = pad_id;
        self.clear(&mut out);
        out.poll_now = self.active;
        out.pad_id = true;
        out
    }

    /// Makes the window active or inactive; polling follows, and going inactive clears the values.
    pub fn set_active(&mut self, on: bool) -> LiveEmit {
        let mut out = LiveEmit::default();
        if on == self.active {
            return out;
        }
        self.active = on;
        if on {
            out.poll = Some(true);
            out.poll_now = true;
        } else {
            out.poll = Some(false);
            out.stop_axis_timer = true;
            self.axis_timer_active = false;
            self.clear(&mut out);
        }
        out.active = true;
        out
    }
}

#[cfg(test)]
mod tests;
