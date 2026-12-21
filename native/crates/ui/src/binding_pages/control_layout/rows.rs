// SPDX-License-Identifier: GPL-3.0-only

//! The rows' vocabulary: [`Raise`] and [`Res`] (an error a slot raises), the parent and group keys,
//! the input kinds and their texts, [`Item`], [`InputKey`], [`GroupCount`] and [`Row`] with its
//! roles (`get`, `set`, `to_json`).

use gremlin_core::event::InputType;
use gremlin_core::pytext;
use serde_json::{json, Value};
use std::collections::BTreeMap;

use super::events::Event;

/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;

/// Python's exception reaching a slot: the class name (`GremlinError`, `ProfileError`,
/// `DraftOutdated`, `KeyError`, ...) and `str(exception)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raise {
    pub kind: String,
    pub message: String,
}

impl Raise {
    pub fn new(kind: &str, message: &str) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
        }
    }
    /// The log line the model writes for a slot that raised.
    pub fn slot_line(&self, slot: &str) -> String {
        format!("{slot} raised: {}: {}", self.kind, self.message)
    }
}

pub type Res<T> = Result<T, Raise>;

/// The page's button, axis and hat order.
pub const TYPE_ORDER: [InputType; 3] = [
    InputType::JoystickButton,
    InputType::JoystickAxis,
    InputType::JoystickHat,
];

/// `kind_word`.
pub fn kind_word(kind: InputType) -> &'static str {
    match kind {
        InputType::JoystickAxis => "axis",
        InputType::JoystickHat => "hat",
        _ => "button",
    }
}

/// `InputType.value` (what Search's query carries).
pub fn input_type_value(kind: InputType) -> i64 {
    match kind {
        InputType::Keyboard => 1,
        InputType::JoystickAxis => 2,
        InputType::JoystickButton => 3,
        InputType::JoystickHat => 4,
        InputType::Mouse => 5,
        InputType::VirtualButton => 6,
        InputType::Invalid => 7,
    }
}

/// `InputType.to_enum` for a profile name (case-insensitive, no trimming); `None` where
/// Python raises `GremlinError`.
pub fn type_of_name(name: &str) -> Option<InputType> {
    match pytext::lower(name).as_str() {
        "axis" => Some(InputType::JoystickAxis),
        "button" => Some(InputType::JoystickButton),
        "hat" => Some(InputType::JoystickHat),
        "key" => Some(InputType::Keyboard),
        "mouse" => Some(InputType::Mouse),
        "virtual-button" => Some(InputType::VirtualButton),
        "invalid" => Some(InputType::Invalid),
        _ => None,
    }
}

/// Python `int(text)` for text (spaces around, a sign, digits of any script, single `_`
/// between digits); `None` where it raises `ValueError` or the number leaves `i64` (Python's
/// number would then name no input anyway).
pub fn py_int(text: &str) -> Option<i64> {
    let t = pytext::strip(text);
    let (neg, body) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if body.is_empty() || body.starts_with('_') || body.ends_with('_') || body.contains("__") {
        return None;
    }
    let mut value: i64 = 0;
    for c in body.chars() {
        if c == '_' {
            continue;
        }
        let digit = pytext::decimal_digit(c)?;
        value = value.checked_mul(10)?.checked_add(i64::from(digit))?;
    }
    Some(if neg { -value } else { value })
}

/// `parse_parent`: `"parent:<word>:<id>"` or `"<word>:<id>"`. Python's `InputType.to_enum`
/// logs an ERROR line (`Invalid type in lookup`) when the word is unknown; `on_invalid` is
/// called then, before the number is read.
pub fn parse_parent_with(key: &str, on_invalid: impl FnOnce()) -> Option<(InputType, i64)> {
    let text = key.strip_prefix("parent:").unwrap_or(key);
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let Some(kind) = type_of_name(parts[0]) else {
        on_invalid();
        return None;
    };
    Some((kind, py_int(parts[1])?))
}

/// [`parse_parent_with`] for a caller that does not log.
pub fn parse_parent(key: &str) -> Option<(InputType, i64)> {
    parse_parent_with(key, || {})
}

/// The log line `InputType.to_enum` writes when a word is no input type.
pub fn invalid_type_log() -> Event {
    Event::Log("error", "Invalid type in lookup".into())
}

pub fn parent_key(kind: InputType, input_id: i64) -> String {
    format!("parent:{}:{}", kind_word(kind), input_id)
}

pub fn group_key(name: Option<&str>) -> String {
    format!("group:{}", name.unwrap_or(""))
}

/// `count_text`: "2 buttons · 1 axis", "Empty".
pub fn count_text(buttons: i64, axes: i64, hats: i64) -> String {
    let mut parts = Vec::new();
    if buttons != 0 {
        parts.push(if buttons == 1 {
            format!("{buttons} button")
        } else {
            format!("{buttons} buttons")
        });
    }
    if axes != 0 {
        parts.push(if axes == 1 {
            format!("{axes} axis")
        } else {
            format!("{axes} axes")
        });
    }
    if hats != 0 {
        parts.push(if hats == 1 {
            format!("{hats} hat")
        } else {
            format!("{hats} hats")
        });
    }
    if parts.is_empty() {
        "Empty".into()
    } else {
        parts.join(" · ")
    }
}

/// What an input's actions in the shown mode use and lack (`InputScan`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputScan {
    /// Sequence index to the reasons it can't be sent (one per line).
    pub cant: BTreeMap<usize, String>,
    pub not_found: i64,
    pub devices: Vec<String>,
    pub condition: bool,
}

/// An input row's warning tooltip: each different reason once, in sequence order.
pub fn parent_cant_text(cant: &BTreeMap<usize, String>) -> String {
    let mut texts: Vec<&str> = Vec::new();
    for text in cant.values() {
        for line in text.split('\n') {
            if !texts.contains(&line) {
                texts.push(line);
            }
        }
    }
    texts.join("\n")
}

/// One action of an input: (tag, label, target).
pub type Leaf = (String, String, String);

/// `binding_targets`: one target text per action; an action with no target has no box.
pub fn binding_targets(leaves: &[Leaf]) -> Vec<String> {
    leaves
        .iter()
        .filter(|l| !l.2.is_empty())
        .map(|l| l.2.clone())
        .collect()
}

/// `action_types`: each action name once, in order.
pub fn action_types(leaves: &[Leaf]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for l in leaves {
        if !names.contains(&l.1) {
            names.push(l.1.clone());
        }
    }
    names
}

/// A parent as the page's store hands it out (`LayoutItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub kind: InputType,
    pub id: i64,
    pub identifier: String,
    pub group: Option<String>,
    pub system_name: String,
    pub second_name: String,
    pub label: String,
    pub row_title: String,
    pub choice_label: String,
    /// `None`: the store's items have no such attribute (Python `getattr` default).
    pub hide_system: Option<bool>,
    /// The Keyboard page's key as the profile holds it: (scan code, extended).
    pub code: Option<(i64, bool)>,
}

impl Item {
    pub fn group_str(&self) -> &str {
        self.group.as_deref().unwrap_or("")
    }
}

/// An input in a mode (Python `(device_id, input_type, input_id, mode)`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InputKey {
    pub device: String,
    pub kind: InputType,
    pub id: i64,
    pub mode: String,
}

/// A group row's per-type line.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupCount {
    pub kind: String,
    pub controls: i64,
    pub bindings: i64,
}

/// Every role of a row, in `ROW_DEFAULTS` order, plus the page's own roles (`extra`).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub row_kind: String,
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub parent_key: String,
    pub group_key: String,
    pub group_name: String,
    pub system_name: String,
    pub user_name: String,
    pub writer_id: String,
    pub axis_mode: String,
    pub axis_scale: f64,
    pub inverted: bool,
    pub sequence_index: i64,
    pub can_invert: bool,
    pub child_count: i64,
    pub extra_writers: i64,
    pub cant_send: String,
    pub binding_count: i64,
    pub binding_targets: Vec<String>,
    pub action_types: Vec<String>,
    pub output_not_found: bool,
    pub other_modes: Vec<String>,
    pub has_condition: bool,
    pub custom_name: bool,
    pub group_counts: Vec<GroupCount>,
    pub group_no_bindings: i64,
    pub group_output_not_found: i64,
    pub group_output_devices: Vec<String>,
    pub group_action_types: Vec<(String, i64)>,
    pub group_custom_names: i64,
    pub group_other_modes: Vec<String>,
    pub extra: BTreeMap<String, Value>,
    /// Roles this row does not have at all (a page's own plain row: Python built it as a
    /// dict without them, so the QML side reads `undefined`, not a default).
    pub absent: Vec<String>,
}

/// The role names, in role-id order (`UserRole + 1 + index`).
pub const ROLES: [&str; 32] = [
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
];

fn strings(v: &[String]) -> Value {
    Value::Array(v.iter().map(|s| Value::String(s.clone())).collect())
}

impl Row {
    /// A row with every role at its default (`ROW_DEFAULTS` plus the page's defaults).
    pub fn new(extra_defaults: &[(String, Value)]) -> Self {
        Self {
            row_kind: String::new(),
            key: String::new(),
            title: String::new(),
            subtitle: String::new(),
            parent_key: String::new(),
            group_key: String::new(),
            group_name: String::new(),
            system_name: String::new(),
            user_name: String::new(),
            writer_id: String::new(),
            axis_mode: String::new(),
            axis_scale: 1.0,
            inverted: false,
            sequence_index: -1,
            can_invert: false,
            child_count: 0,
            extra_writers: 0,
            cant_send: String::new(),
            binding_count: 0,
            binding_targets: Vec::new(),
            action_types: Vec::new(),
            output_not_found: false,
            other_modes: Vec::new(),
            has_condition: false,
            custom_name: false,
            group_counts: Vec::new(),
            group_no_bindings: 0,
            group_output_not_found: 0,
            group_output_devices: Vec::new(),
            group_action_types: Vec::new(),
            group_custom_names: 0,
            group_other_modes: Vec::new(),
            extra: extra_defaults.iter().cloned().collect(),
            absent: Vec::new(),
        }
    }

    /// A row that has only these roles (Python built it from a dict literal): every other
    /// role, the page's own included, reads as missing.
    pub fn only(extra_defaults: &[(String, Value)], present: &[&str]) -> Self {
        let mut row = Self::new(extra_defaults);
        row.absent = ROLES
            .iter()
            .map(|r| (*r).to_owned())
            .chain(extra_defaults.iter().map(|(n, _)| n.clone()))
            .filter(|r| !present.contains(&r.as_str()))
            .collect();
        row
    }

    /// A role's value as the QML side sees it.
    /// Every role the row has, by name (the test helper's `_rows`).
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        let names = ROLES
            .iter()
            .map(|s| (*s).to_owned())
            .chain(self.extra.keys().cloned());
        for name in names {
            if let Some(v) = self.get(&name) {
                map.insert(name, v);
            }
        }
        Value::Object(map)
    }

    pub fn get(&self, role: &str) -> Option<Value> {
        if self.absent.iter().any(|a| a == role) {
            return None;
        }
        Some(match role {
            "rowKind" => json!(self.row_kind),
            "key" => json!(self.key),
            "title" => json!(self.title),
            "subtitle" => json!(self.subtitle),
            "parentKey" => json!(self.parent_key),
            "groupKey" => json!(self.group_key),
            "groupName" => json!(self.group_name),
            "systemName" => json!(self.system_name),
            "userName" => json!(self.user_name),
            "writerId" => json!(self.writer_id),
            "axisMode" => json!(self.axis_mode),
            "axisScale" => json!(self.axis_scale),
            "inverted" => json!(self.inverted),
            "sequenceIndex" => json!(self.sequence_index),
            "canInvert" => json!(self.can_invert),
            "childCount" => json!(self.child_count),
            "extraWriters" => json!(self.extra_writers),
            "cantSend" => json!(self.cant_send),
            "bindingCount" => json!(self.binding_count),
            "bindingTargets" => strings(&self.binding_targets),
            "actionTypes" => strings(&self.action_types),
            "outputNotFound" => json!(self.output_not_found),
            "otherModes" => strings(&self.other_modes),
            "hasCondition" => json!(self.has_condition),
            "customName" => json!(self.custom_name),
            "groupCounts" => Value::Array(
                self.group_counts
                    .iter()
                    .map(
                        |c| json!({"type": c.kind, "controls": c.controls, "bindings": c.bindings}),
                    )
                    .collect(),
            ),
            "groupNoBindings" => json!(self.group_no_bindings),
            "groupOutputNotFound" => json!(self.group_output_not_found),
            "groupOutputDevices" => strings(&self.group_output_devices),
            "groupActionTypes" => Value::Array(
                self.group_action_types
                    .iter()
                    .map(|(n, c)| json!({"name": n, "count": c}))
                    .collect(),
            ),
            "groupCustomNames" => json!(self.group_custom_names),
            "groupOtherModes" => strings(&self.group_other_modes),
            other => return self.extra.get(other).cloned(),
        })
    }

    /// Sets a role from a value (a page's `_parent_fields` dict); a name that is none of the
    /// base roles goes to the page's own roles. A value of the wrong type is left out.
    pub fn set(&mut self, role: &str, v: Value) {
        let text = |v: &Value| v.as_str().map(str::to_owned);
        let list = |v: &Value| -> Option<Vec<String>> {
            v.as_array()?
                .iter()
                .map(|s| s.as_str().map(str::to_owned))
                .collect()
        };
        match role {
            "rowKind" => set_s(&mut self.row_kind, text(&v)),
            "key" => set_s(&mut self.key, text(&v)),
            "title" => set_s(&mut self.title, text(&v)),
            "subtitle" => set_s(&mut self.subtitle, text(&v)),
            "parentKey" => set_s(&mut self.parent_key, text(&v)),
            "groupKey" => set_s(&mut self.group_key, text(&v)),
            "groupName" => set_s(&mut self.group_name, text(&v)),
            "systemName" => set_s(&mut self.system_name, text(&v)),
            "userName" => set_s(&mut self.user_name, text(&v)),
            "writerId" => set_s(&mut self.writer_id, text(&v)),
            "axisMode" => set_s(&mut self.axis_mode, text(&v)),
            "axisScale" => {
                if let Some(f) = v.as_f64() {
                    self.axis_scale = f;
                }
            }
            "inverted" => set_b(&mut self.inverted, &v),
            "sequenceIndex" => set_i(&mut self.sequence_index, &v),
            "canInvert" => set_b(&mut self.can_invert, &v),
            "childCount" => set_i(&mut self.child_count, &v),
            "extraWriters" => set_i(&mut self.extra_writers, &v),
            "cantSend" => set_s(&mut self.cant_send, text(&v)),
            "bindingCount" => set_i(&mut self.binding_count, &v),
            "bindingTargets" => {
                if let Some(l) = list(&v) {
                    self.binding_targets = l;
                }
            }
            "actionTypes" => {
                if let Some(l) = list(&v) {
                    self.action_types = l;
                }
            }
            "outputNotFound" => set_b(&mut self.output_not_found, &v),
            "otherModes" => {
                if let Some(l) = list(&v) {
                    self.other_modes = l;
                }
            }
            "hasCondition" => set_b(&mut self.has_condition, &v),
            "customName" => set_b(&mut self.custom_name, &v),
            "groupNoBindings" => set_i(&mut self.group_no_bindings, &v),
            "groupOutputNotFound" => set_i(&mut self.group_output_not_found, &v),
            "groupCustomNames" => set_i(&mut self.group_custom_names, &v),
            "groupOutputDevices" => {
                if let Some(l) = list(&v) {
                    self.group_output_devices = l;
                }
            }
            "groupOtherModes" => {
                if let Some(l) = list(&v) {
                    self.group_other_modes = l;
                }
            }
            "groupCounts" | "groupActionTypes" => {} // built by the engine only
            other => {
                self.extra.insert(other.to_owned(), v);
            }
        }
    }
}

fn set_s(slot: &mut String, v: Option<String>) {
    if let Some(v) = v {
        *slot = v;
    }
}
fn set_b(slot: &mut bool, v: &Value) {
    if let Some(v) = v.as_bool() {
        *slot = v;
    }
}
fn set_i(slot: &mut i64, v: &Value) {
    if let Some(v) = v.as_i64() {
        *slot = v;
    }
}
