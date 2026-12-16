// SPDX-License-Identifier: GPL-3.0-only

//! The shared row model behind the control pages (05 S142 and the page rules; moved from
//! `gremlin/ui/control_layout.py`, `ControlLayoutModel`): groups, parents (inputs), child rows
//! (actions plus the page's own rows), Find and the filters, page Undo (50 steps), selection,
//! ordering and the action pane's draft. Stage H, screen 24, part 2 (rules only: no QML switch).
//!
//! No Qt. A page (Logical Device, Device Bindings, Keyboard, OSC) is a [`Page`]: the layout
//! store (Python's duck-typed store), the hooks the pages override, and the profile questions
//! the rows ask (what Python reads through `shared_state.current_profile`). The engine is
//! [`ControlLayout`]; its slots return `Result`: an `Err(Raise)` is where Python's slot
//! *raises* (RUST-H8-SLOT-RAISE: the model logs `ERROR: <slot> raised: <Kind>: <message>`
//! and returns the slot's default). Everything the engine tells the outside (Python's signals,
//! row changes, notifications, log lines) goes through [`Page::event`], in Python's order, so
//! one stream shows the order of signals and backend calls together.
//!
//! Python facts mirrored on purpose (each is pinned by the golden test):
//! - `_clear_pane` emits `paneModelChanged` even when no pane model was open, so `endPane`
//!   always emits it.
//! - `setFilter` strips the search with Python's `str.strip`; `_matches` lower-cases with
//!   Python's `str.lower`.
//! - `groups` counts every type that is not a button or axis as a hat.
//! - `Undo` steps cap at 50 (the oldest goes first); a new step clears Redo.
//! - A store call that raises inside an edit leaves no step and no rebuild.

use std::collections::BTreeMap;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::modes::rename_mode_in_copy;
use gremlin_core::pytext;
use gremlin_core::search_tags;
use serde_json::{json, Value};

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

/// What the Find bar and the filters hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    pub search: String,
    pub type_filter: String,
    pub ungrouped_only: bool,
    pub no_writer: bool,
    pub no_actions: bool,
    pub cant_send_only: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            search: String::new(),
            type_filter: "all".into(),
            ungrouped_only: false,
            no_writer: false,
            no_actions: false,
            cant_send_only: false,
        }
    }
}

/// `_matches`.
pub fn default_matches(item: &Item, search: &str, type_filter: &str) -> bool {
    if !matches!(type_filter, "" | "all") && kind_word(item.kind) != type_filter {
        return false;
    }
    if search.is_empty() {
        return true;
    }
    let hay = [
        item.system_name.as_str(),
        item.second_name.as_str(),
        item.group_str(),
        item.label.as_str(),
    ]
    .join(" ");
    search_tags::finds(search, &hay)
}

/// `_visible_parent`.
pub fn default_visible_parent(
    filter: &Filter,
    item: &Item,
    extra_count: usize,
    action_count: usize,
) -> bool {
    if filter.ungrouped_only && !item.group_str().is_empty() {
        return false;
    }
    if filter.no_writer && extra_count > 0 {
        return false;
    }
    if filter.no_actions && action_count > 0 {
        return false;
    }
    default_matches(item, &filter.search, &filter.type_filter)
}

/// `_filtering`.
pub fn default_filtering(filter: &Filter) -> bool {
    !filter.search.is_empty()
        || !matches!(filter.type_filter.as_str(), "" | "all")
        || filter.ungrouped_only
        || filter.no_writer
        || filter.no_actions
        || filter.cant_send_only
}

/// A link record inside an Undo step: an input's copy before and after, or a page's own
/// record (`op` other than `"input"`, e.g. Logical's `"add"` and `"remove"`).
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub op: String,
    pub key: Option<InputKey>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    /// The mode a page record names (Python `link.get("mode")`).
    pub mode: Option<String>,
    /// The rest of a page's record.
    pub data: Value,
}

impl Link {
    pub fn input(key: InputKey, before: Option<Value>, after: Option<Value>) -> Self {
        Self {
            op: "input".into(),
            key: Some(key),
            before,
            after,
            mode: None,
            data: Value::Null,
        }
    }
}

/// One Undo or Redo step.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub before: Value,
    pub after: Value,
    pub links: Vec<Link>,
    pub label: String,
    /// The OSC page's `feedbackOnly` mark on a step (Undo and Redo of it work while a profile
    /// runs); false for every other page.
    pub feedback_only: bool,
}

/// The Change Mode actions in a step's kept input follow a renamed mode (04 S44).
fn rename_in_kept_input(side: Option<&mut Value>, old: &str, new: &str) {
    let actions = side
        .and_then(|s| s.get_mut("actions"))
        .and_then(Value::as_array_mut);
    for action in actions.into_iter().flatten() {
        if let Some(text) = action
            .as_str()
            .and_then(|a| rename_mode_in_copy(a, old, new))
        {
            *action = Value::String(text);
        }
    }
}

/// What the pane's draft holds (`gremlin.profile.Draft`).
#[derive(Debug, Clone, PartialEq)]
pub struct DraftInfo {
    pub whole: bool,
    /// `len(draft.item.action_sequences)`.
    pub sequences: usize,
    /// `bindings_fingerprint(draft.item.action_sequences)`.
    pub fingerprint: String,
    /// `draft.item.mode`.
    pub mode: String,
}

/// Everything the engine tells the outside, in Python's order.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    RevisionChanged,
    GroupsChanged,
    SelectionChanged,
    PaneModelChanged,
    PaneLost,
    /// `dataChanged(index(first), index(last))`.
    DataChanged(usize, usize),
    RowsRemoved(usize, usize),
    RowsInserted(usize, usize),
    /// `signal.showNotification.emit(title, text)`.
    Notify(String, String),
    /// `signal.actionsChanged.emit()`.
    ActionsChanged,
    /// A `system` log line: level (`info` or `warning`) and text.
    Log(&'static str, String),
    /// A pane model is made over the draft's input (`InputItemModel(shadow, 0, self)`).
    PaneModelCreated,
    /// The pane model goes (`deleteLater`).
    PaneModelDeleted,
}

/// A change to the shown rows, carrying the rows it brings ([`Page::rows_changed`]): what a Qt
/// model needs to bracket the change (`beginInsertRows` ...) and keep its own copy of the
/// shown rows in step. `first`/`last` are row indexes after the earlier changes of the same
/// publish.
#[derive(Debug, Clone, PartialEq)]
pub enum RowChange {
    /// Rows `first ..= first + rows.len() - 1` now read `rows` (`dataChanged`).
    /// `roles`: the role ids that changed (empty: all of them).
    Changed {
        first: usize,
        rows: Vec<Row>,
        roles: Vec<i32>,
    },
    /// Rows `first ..= last` went (`rowsRemoved`).
    Removed { first: usize, last: usize },
    /// `rows` were inserted at `first` (`rowsInserted`).
    Inserted { first: usize, rows: Vec<Row> },
}

impl RowChange {
    /// The row event Python's model sent for this change.
    pub fn event(&self) -> Event {
        match self {
            Self::Changed { first, rows, .. } => Event::DataChanged(*first, first + rows.len() - 1),
            Self::Removed { first, last } => Event::RowsRemoved(*first, *last),
            Self::Inserted { first, rows } => Event::RowsInserted(*first, first + rows.len() - 1),
        }
    }
}

/// What the rows ask of the open profile (Python reads it through
/// `shared_state.current_profile`): inputs by mode, their actions, copies for Undo, and the
/// pane's draft. One owner for every page.
pub trait ProfileAccess {
    // --- The profile.
    fn has_profile(&self) -> bool;
    fn editing_locked(&self) -> bool;
    fn mode_names(&self) -> Vec<String>;
    /// The modes where the device has an input with actions
    /// (`{item.mode for item in profile.inputs[guid] if item.action_sequences}`).
    fn device_bound_modes(&self) -> Vec<String>;
    /// `profile.get_input_item(guid, kind, id, mode, create_if_missing=False)`.
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey>;
    /// The same with `create_if_missing=True`.
    fn create_input(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Option<InputKey>;
    /// `sequences_for_item(real)`: `(index, type label, destination)`; empty for `None`.
    fn sequences(&self, real: Option<&InputKey>) -> Vec<(usize, String, String)>;
    /// `item_leaves(real)`.
    fn leaves(&self, real: Option<&InputKey>) -> Vec<Leaf>;
    /// `input_scan(real)`.
    fn scan(&self, real: Option<&InputKey>) -> InputScan;
    /// `len(real.action_sequences)`.
    fn sequence_count(&self, real: &InputKey) -> usize;
    /// `profile.library.snapshot(item, keep_empty=True)`: `None` only for an input that is not in
    /// the profile; an input with no actions has a snapshot of no actions, so a restore of it
    /// (Redo of the Delete of its last action) keeps the input (KBD-REDO-LAST-ACTION).
    fn snapshot(&self, real: &InputKey) -> Option<Value>;
    /// `profile.library.restore(key, side, check_only=...)`; `ProfileError` is the kind a
    /// damaged copy raises.
    fn restore_input(&mut self, key: &InputKey, side: &Option<Value>, check_only: bool) -> Res<()>;
    /// `real.remove_item_binding(binding)` then `library.release([binding.root_action])`.
    fn remove_binding(&mut self, real: &InputKey, index: usize) -> Res<()>;
    /// The device's inputs in the profile (`profile.inputs.get(guid, [])`).
    fn device_inputs(&self) -> Vec<InputKey>;
    /// `profile.drop_inputs(guid, doomed)`.
    fn drop_inputs(&mut self, keys: &[InputKey]);

    // --- The pane's draft (one at a time).
    /// `profile.library.draft(real, seq, key=..., blank=...)`.
    fn draft_open(
        &mut self,
        real: Option<&InputKey>,
        seq: Option<usize>,
        key: &InputKey,
        blank: bool,
    ) -> Res<DraftInfo>;
    /// `library.draft(real, only_index)` over what OK just wrote.
    fn draft_reopen(&mut self, real: &InputKey, only: Option<usize>) -> Res<DraftInfo>;
    /// The open draft's sequences and fingerprint right now.
    fn draft_state(&self) -> Option<(usize, String)>;
    /// `library.commit(draft, real, where)`; kind `DraftOutdated` when the input changed.
    fn draft_commit(&mut self, real: &InputKey, place: Option<i64>) -> Res<i64>;
    /// `library.discard(draft)`.
    fn draft_discard(&mut self);
}

/// The page: its layout store and its hooks (the profile questions are [`ProfileAccess`]).
pub trait Page: ProfileAccess {
    // The signals of the engine, in order.
    fn event(&self, event: &Event);

    /// The shown rows changed (the engine's one row hook). The default sends the row event
    /// alone through [`Page::event`] (the golden tests' fake pages); a Qt page queues the change
    /// with its rows.
    fn rows_changed(&self, change: RowChange) {
        self.event(&change.event());
    }

    // --- Required hooks.
    fn device_guid(&self) -> String;
    fn identifier(&self, kind: InputType, input_id: i64) -> String;
    /// `_emit_store_changed`: tell the program the store changed. The engine holds
    /// [`ControlLayout::writing`] around the call.
    fn emit_store_changed(&mut self);

    // --- The layout store.
    fn memento(&self) -> Value;
    fn restore_memento(&mut self, memento: &Value) -> Res<()>;
    fn group_names(&self) -> Vec<String>;
    fn ordered(&self) -> Vec<Item>;
    fn exists(&self, identifier: &str) -> bool;
    fn item(&self, identifier: &str) -> Option<Item>;
    fn ensure_group(&mut self, name: &str) -> Res<()>;
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()>;
    fn delete_group(&mut self, name: &str) -> Res<()>;
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()>;
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()>;
    /// `"system"` or `"user"`.
    fn sort_within(&mut self, how: &str) -> Res<()>;
    fn sort_groups(&mut self) -> Res<()>;
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()>;
    fn delete(&mut self, identifier: &str) -> Res<()>;
    /// `setattr(item, "hide_system", hide)`; only called for items that have the attribute.
    fn set_hide_system(&mut self, identifier: &str, hide: bool);

    // --- Optional hooks (defaults as Python's).
    fn type_order(&self) -> Vec<InputType> {
        TYPE_ORDER.to_vec()
    }
    /// The page's own roles and their defaults (Logical: `EXTRA_DEFAULTS`).
    fn extra_defaults(&self) -> Vec<(String, Value)> {
        Vec::new()
    }
    /// `mode` is the shown mode.
    fn extra_rows(&mut self, _item: &Item, _base: &Row, _mode: &str) -> Vec<Row> {
        Vec::new()
    }
    fn parent_title(&self, item: &Item) -> String {
        item.row_title.clone()
    }
    fn parent_subtitle(&self, _item: &Item, _extra: &[Row], _mode: &str) -> String {
        String::new()
    }
    fn parent_fields(&mut self, _item: &Item, _extra: &[Row], _mode: &str) -> Vec<(String, Value)> {
        Vec::new()
    }
    fn rows_before_actions(&mut self, _item: &Item, extra: &[Row]) -> Vec<Row> {
        extra.to_vec()
    }
    fn rows_after_actions(&mut self, _item: &Item, _extra: &[Row]) -> Vec<Row> {
        Vec::new()
    }
    fn rows_at_end(&mut self, _base: &Row) -> Vec<Row> {
        Vec::new()
    }
    /// [`Page::rows_at_end`] with the filter in force (the OSC page's bottom group follows it).
    fn rows_at_end_filtered(&mut self, base: &Row, _filter: &Filter) -> Vec<Row> {
        self.rows_at_end(base)
    }
    /// Child rows a page adds to a parent's `childCount` besides its actions (the OSC page's
    /// feedback rows, Python's `_row` override).
    fn extra_child_count(&self, _item: &Item) -> i64 {
        0
    }
    /// The profile's input behind a parent row in `mode` (Python `_real_item` with the
    /// shown mode set to `mode`).
    fn real_item(&self, item: &Item, mode: &str) -> Option<InputKey> {
        if !self.has_profile() {
            return None;
        }
        self.find_input(&self.device_guid(), item.kind, item.id, mode)
    }
    fn matches(&self, item: &Item, search: &str, type_filter: &str) -> bool {
        default_matches(item, search, type_filter)
    }
    fn visible_parent(
        &self,
        filter: &Filter,
        item: &Item,
        extra_count: usize,
        action_count: usize,
        _mode: &str,
    ) -> bool {
        if filter.ungrouped_only && !item.group_str().is_empty() {
            return false;
        }
        if filter.no_writer && extra_count > 0 {
            return false;
        }
        if filter.no_actions && action_count > 0 {
            return false;
        }
        self.matches(item, &filter.search, &filter.type_filter)
    }
    fn filtering(&self, filter: &Filter) -> bool {
        default_filtering(filter)
    }
    /// The child rows of a parent in the shown mode (`_child_rows`).
    fn child_rows(&self, item: &Item, mode: &str) -> Vec<Row> {
        default_child_rows(self, item, mode)
    }
    /// Runs at the start of every rebuild (Device Bindings: the Output choices).
    fn before_rebuild(&mut self, _mode: &str) {}
    /// Runs after a rebuild's signals (Device Bindings: `filtersChanged`).
    fn after_rebuild(&mut self) {}
    /// Tells the other views an Undo step's input links changed (Device Bindings).
    fn announce(&mut self, _links: &[Link]) {}
    fn sort_system_label(&self) -> String {
        "Sort by System Name".into()
    }
    /// True while the page lets an edit through a running profile (the OSC page's feedback
    /// steps, `_refused` returning False).
    fn edit_lock_bypassed(&self) -> bool {
        false
    }
    /// A group row's text under its name, over the parents it shows (`_counts` and
    /// `count_text`; the Keyboard page says "N keys").
    fn group_subtitle(&self, items: &[&Item]) -> String {
        let (b, a, h) = counts(items);
        count_text(b, a, h)
    }
    /// A group's line in the `groups` property, over all its members (every type that is not a
    /// button or axis counts as a hat).
    fn group_summary(&self, items: &[&Item]) -> String {
        let mut c = [0_i64; 3];
        for item in items {
            c[match item.kind {
                InputType::JoystickButton => 0,
                InputType::JoystickAxis => 1,
                _ => 2,
            }] += 1;
        }
        count_text(c[0], c[1], c[2])
    }
    fn can_remove(&self, _item: &Item, _mode: &str) -> bool {
        true
    }
    fn selection_name(&self, item: &Item) -> String {
        item.system_name.clone()
    }
    /// True while Undo and Redo must wait (Device Bindings: an action open in the pane).
    fn undo_waits(&self, _pane_open: bool) -> bool {
        false
    }
    /// Plays a page's own link record (`op` other than `"input"`).
    fn play_link(&mut self, _link: &Link, _forward: bool) -> Res<()> {
        Ok(())
    }
    /// `_steps_after_profile`: the store part of each step stays (the store is shared by every
    /// profile), links go, a step with nothing left goes too.
    fn steps_after_profile(&self, steps: Vec<Step>) -> Vec<Step> {
        steps
            .into_iter()
            .filter(|s| s.before != s.after)
            .map(|mut s| {
                s.links.clear();
                s
            })
            .collect()
    }
    /// `_delete_parent`: takes the page's own inputs (Undo copies), deletes the store entry.
    fn delete_parent(&mut self, item: &Item, _mode: &str) -> Res<Vec<Link>> {
        let links = take_own_items(self, item.kind, item.id);
        self.delete(&item.identifier)?;
        Ok(links)
    }
}

/// Python's `_pane_*` fields.
#[derive(Debug, Clone, Default)]
struct Pane {
    /// A draft is open (`_pane_draft is not None`).
    draft: bool,
    /// The shadow input's mode (`_pane_shadow.mode`); `None`: no shadow.
    shadow_mode: Option<String>,
    real: Option<InputKey>,
    seq: i64,
    key: String,
    base: String,
    whole: bool,
    new: bool,
    model: bool,
}

impl Pane {
    fn empty() -> Self {
        Self {
            seq: -1,
            ..Self::default()
        }
    }
}

/// The rules of a control page's row model.
pub struct ControlLayout<P: Page> {
    pub page: P,
    mode: String,
    rows: Vec<Row>,
    filter: Filter,
    selected: Vec<String>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    just_undid: bool,
    writing: bool,
    pane: Pane,
    /// How many steps were ever pushed (a push is told from "the same top step" by it).
    pushed: u64,
}

type Entry = (Item, Vec<Row>, Vec<Row>, Details);

/// One parent row's roles from the profile (`_parent_details`).
#[derive(Debug, Clone)]
struct Details {
    scan: InputScan,
    leaves: Vec<Leaf>,
    cant_send: String,
    binding_count: i64,
    binding_targets: Vec<String>,
    action_types: Vec<String>,
    output_not_found: bool,
    other_modes: Vec<String>,
    has_condition: bool,
    custom_name: bool,
}

impl<P: Page> ControlLayout<P> {
    /// The base does not rebuild when made: the page connects its signals, then calls
    /// [`Self::rebuild`].
    pub fn new(page: P) -> Self {
        Self {
            page,
            mode: "Default".into(),
            rows: Vec::new(),
            filter: Filter::default(),
            selected: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            just_undid: false,
            writing: false,
            pane: Pane::empty(),
            pushed: 0,
        }
    }

    pub fn mode(&self) -> &str {
        &self.mode
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    /// The page's role names after the base ones, in role-id order.
    pub fn role_names(&self) -> Vec<String> {
        ROLES
            .iter()
            .map(|s| (*s).to_owned())
            .chain(self.page.extra_defaults().into_iter().map(|(n, _)| n))
            .collect()
    }
    /// True while the engine itself changes the store: a "changed elsewhere" notice then
    /// does nothing (`_writing`).
    pub fn writing(&self) -> bool {
        self.writing
    }
    pub fn filter(&self) -> &Filter {
        &self.filter
    }
    pub fn selected(&self) -> &[String] {
        &self.selected
    }
    /// `_pane_key`.
    pub fn pane_key(&self) -> &str {
        &self.pane.key
    }
    /// `_pane_shadow.mode` while a draft is open.
    pub fn pane_shadow_mode(&self) -> Option<&str> {
        self.pane.shadow_mode.as_deref()
    }
    /// `self._selected = []`, no signal.
    pub fn reset_selection(&mut self) {
        self.selected.clear();
    }
    pub fn has_pane_model(&self) -> bool {
        self.pane.model
    }
    pub fn undo_depth(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
    /// How many steps were ever pushed ("the top step is a new one" is a change of this).
    pub fn pushed(&self) -> u64 {
        self.pushed
    }
    /// The top Undo (or Redo) step's `feedbackOnly` mark.
    pub fn top_feedback_only(&self, redo: bool) -> bool {
        let steps = if redo { &self.redo } else { &self.undo };
        steps.last().is_some_and(|s| s.feedback_only)
    }
    /// Marks the top Undo step `feedbackOnly`.
    pub fn mark_top_feedback_only(&mut self) {
        if let Some(step) = self.undo.last_mut() {
            step.feedback_only = true;
        }
    }
    /// Changes one shown row in place and sends the one-row change (the OSC page's `_on_live`:
    /// `self._rows[index].update(...)` then `dataChanged`).
    pub fn update_row(&mut self, index: usize, roles: &[&str], change: impl FnOnce(&mut Row)) {
        let names = self.role_names();
        let ids: Vec<i32> = roles
            .iter()
            .filter_map(|r| names.iter().position(|n| n == r))
            .map(|i| USER_ROLE + 1 + i as i32)
            .collect();
        let Some(row) = self.rows.get_mut(index) else {
            return;
        };
        change(row);
        let rows = vec![row.clone()];
        self.page.rows_changed(RowChange::Changed {
            first: index,
            rows,
            roles: ids,
        });
    }
    /// A step the page made outside `apply` (the OSC page's `_on_external`: an edit made in a
    /// window): pushed like `apply`'s, the Redo steps dropped.
    pub fn push_external_step(&mut self, before: Value, after: Value, label: &str) {
        self.undo.push(Step {
            before,
            after,
            links: Vec::new(),
            label: label.to_owned(),
            feedback_only: false,
        });
        self.pushed += 1;
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.just_undid = false;
    }
    /// The Undo and Redo steps as the Python tests read `_undo` and `_redo`:
    /// `{label, links}` (the links' count), oldest first.
    pub fn step_summaries(&self) -> (Vec<Value>, Vec<Value>) {
        let one = |s: &Step| json!({"label": s.label, "links": s.links.len()});
        (
            self.undo.iter().map(one).collect(),
            self.redo.iter().map(one).collect(),
        )
    }
    /// The Undo and Redo steps, oldest first (the test helper reads their labels and links).
    pub fn steps(&self) -> (&[Step], &[Step]) {
        (&self.undo, &self.redo)
    }
    /// `_pane_whole`: the open draft holds the whole input.
    pub fn pane_whole(&self) -> bool {
        self.pane.whole
    }

    fn emit(&mut self, event: Event) {
        self.page.event(&event);
    }

    fn new_row(&self) -> Row {
        Row::new(&self.page.extra_defaults())
    }

    fn guid(&self) -> String {
        self.page.device_guid()
    }

    // --- Signals from the rest of the program.

    /// `_on_mode_renamed`.
    pub fn on_mode_renamed(&mut self, old: &str, new: &str) {
        for step in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            for link in &mut step.links {
                if let Some(key) = link.key.as_mut().filter(|k| k.mode == old) {
                    new.clone_into(&mut key.mode);
                }
                if link.mode.as_deref() == Some(old) {
                    link.mode = Some(new.to_owned());
                }
                for side in [&mut link.before, &mut link.after] {
                    rename_in_kept_input(side.as_mut(), old, new);
                }
            }
        }
        if self.pane.shadow_mode.as_deref() == Some(old) {
            self.pane.shadow_mode = Some(new.to_owned());
        }
    }

    /// `_on_mode_deleted`.
    pub fn on_mode_deleted(&mut self, name: &str) {
        if !self.undo.is_empty() || !self.redo.is_empty() {
            self.undo.clear();
            self.redo.clear();
            self.emit(Event::RevisionChanged);
        }
        if self.pane.shadow_mode.as_deref() == Some(name) {
            self.end_pane();
            self.emit(Event::PaneLost);
            self.emit(Event::Notify(
                "Action Editor Closed".into(),
                format!("The mode {name} was deleted, so its action editor closed."),
            ));
        }
    }

    /// `_on_profile` (profileChanged).
    pub fn on_profile(&mut self) {
        let undo = std::mem::take(&mut self.undo);
        self.undo = self.page.steps_after_profile(undo);
        let redo = std::mem::take(&mut self.redo);
        self.redo = self.page.steps_after_profile(redo);
        self.on_external();
    }

    pub fn drop_steps(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.just_undid = false;
        self.emit(Event::RevisionChanged);
    }

    /// `_on_reloaded`.
    pub fn on_reloaded(&mut self) {
        self.drop_steps();
        self.rebuild();
    }

    /// `_on_external`.
    pub fn on_external(&mut self) {
        if self.writing {
            return;
        }
        self.rebuild();
    }

    /// `_on_cant_send` (cantSendChanged).
    pub fn on_cant_send(&mut self) {
        self.rebuild();
    }

    fn changed(&mut self) {
        self.writing = true;
        self.page.emit_store_changed();
        self.writing = false;
        self.rebuild();
    }

    // --- Undo.

    /// `_refused`: the edit lock.
    pub fn refused(&mut self) -> bool {
        if self.page.edit_lock_bypassed() || !self.page.editing_locked() {
            return false;
        }
        self.emit(Event::Log(
            "info",
            "Edit refused: the profile is running".into(),
        ));
        true
    }

    /// `_apply`: `edit` runs as one Undo step named `label`. `Ok(false)`: refused (running).
    pub fn apply(&mut self, label: &str, edit: impl FnOnce(&mut P) -> Res<Vec<Link>>) -> Res<bool> {
        self.apply_engine(label, |e| edit(&mut e.page))
    }

    /// [`Self::apply`] with the whole engine in `edit`: a notice the page's own write caused
    /// (Python ran its handler inside the write) can be handled at that point, nested in the
    /// step (the OSC page's `update_settings`).
    pub fn apply_engine(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut Self) -> Res<Vec<Link>>,
    ) -> Res<bool> {
        let size = self.undo.len();
        let done = self.apply_step(label, edit)?;
        if done && !self.undo.is_empty() && (self.undo.len() != size || self.redo.is_empty()) {
            let links = self
                .undo
                .last()
                .map(|s| s.links.clone())
                .unwrap_or_default();
            self.page.announce(&links);
        }
        Ok(done)
    }

    fn apply_step(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut Self) -> Res<Vec<Link>>,
    ) -> Res<bool> {
        if self.refused() {
            return Ok(false);
        }
        let before = self.page.memento();
        let links = edit(self)?;
        let after = self.page.memento();
        if before == after && links.is_empty() {
            self.changed();
            return Ok(true);
        }
        self.undo.push(Step {
            before,
            after,
            links,
            label: label.to_owned(),
            feedback_only: false,
        });
        self.pushed += 1;
        self.just_undid = false;
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.changed();
        Ok(true)
    }

    fn play(&mut self, links: &[Link], reverse: bool) -> Res<()> {
        let ordered: Vec<&Link> = if reverse {
            links.iter().rev().collect()
        } else {
            links.iter().collect()
        };
        for link in ordered {
            if link.op == "input" {
                if self.page.has_profile() {
                    if let Some(key) = &link.key {
                        let side = if reverse { &link.before } else { &link.after };
                        self.page.restore_input(key, side, false)?;
                    }
                }
                continue;
            }
            self.page.play_link(link, !reverse)?;
        }
        Ok(())
    }

    /// `_replay`: `Ok(false)` when the step couldn't be played (a damaged copy).
    fn replay(&mut self, step: &Step, reverse: bool) -> Res<bool> {
        let result = (|| -> Res<()> {
            if self.page.has_profile() {
                for link in &step.links {
                    if link.op == "input" {
                        if let Some(key) = &link.key {
                            let side = if reverse { &link.before } else { &link.after };
                            self.page.restore_input(key, side, true)?;
                        }
                    }
                }
            }
            let memento = if reverse { &step.before } else { &step.after };
            self.page.restore_memento(memento)?;
            self.play(&step.links, reverse)
        })();
        match result {
            Ok(()) => Ok(true),
            Err(e) if e.kind == "ProfileError" => {
                self.emit(Event::Log(
                    "warning",
                    format!("Undo step not played: {}", e.message),
                ));
                self.emit(Event::Notify(
                    "Undo".into(),
                    "That change couldn't be put back.".into(),
                ));
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    pub fn undo(&mut self) -> Res<()> {
        if self.undo.is_empty() || self.refused() || self.page.undo_waits(self.pane.model) {
            return Ok(());
        }
        let Some(step) = self.undo.pop() else {
            return Ok(());
        };
        let mut moved = None;
        if self.replay(&step, true)? {
            moved = Some(step.links.clone());
            self.redo.push(step);
            self.just_undid = true;
        } else {
            self.undo.push(step);
        }
        self.changed();
        if let Some(links) = moved {
            self.page.announce(&links);
        }
        Ok(())
    }

    pub fn redo(&mut self) -> Res<()> {
        if self.redo.is_empty() || self.refused() || self.page.undo_waits(self.pane.model) {
            return Ok(());
        }
        let Some(step) = self.redo.pop() else {
            return Ok(());
        };
        let mut moved = None;
        if self.replay(&step, false)? {
            moved = Some(step.links.clone());
            self.undo.push(step);
            self.just_undid = false;
        } else {
            self.redo.push(step);
        }
        self.changed();
        if let Some(links) = moved {
            self.page.announce(&links);
        }
        Ok(())
    }

    /// `_take_own_items`: drops the device's own inputs of a parent, returns their Undo copies.
    pub fn take_own_items(&mut self, kind: InputType, id: i64) -> Vec<Link> {
        take_own_items(&mut self.page, kind, id)
    }

    // --- Rows.

    fn other_modes(&self) -> Vec<String> {
        if !self.page.has_profile() {
            return Vec::new();
        }
        let bound = self.page.device_bound_modes();
        self.page
            .mode_names()
            .into_iter()
            .filter(|m| *m != self.mode && bound.contains(m))
            .collect()
    }

    fn modes_bound(&self, item: &Item, modes: &[String]) -> Vec<String> {
        let mut found = Vec::new();
        for mode in modes {
            let real = self.page.real_item(item, mode);
            if real.is_some_and(|r| self.page.sequence_count(&r) > 0) {
                found.push(mode.clone());
            }
        }
        found
    }

    fn parent_details(&self, item: &Item, others: &[String]) -> Details {
        let real = self.page.real_item(item, &self.mode);
        let scan = self.page.scan(real.as_ref());
        let leaves = self.page.leaves(real.as_ref());
        Details {
            cant_send: parent_cant_text(&scan.cant),
            binding_count: leaves.len() as i64,
            binding_targets: binding_targets(&leaves),
            action_types: action_types(&leaves),
            output_not_found: !scan.cant.is_empty(),
            other_modes: self.modes_bound(item, others),
            has_condition: scan.condition,
            custom_name: !item.second_name.is_empty(),
            scan,
            leaves,
        }
    }

    fn group_details(&self, entries: &[Entry], row: &mut Row) {
        let details: Vec<&Details> = entries.iter().map(|e| &e.3).collect();
        let rank = |k: &InputType| {
            TYPE_ORDER
                .iter()
                .position(|t| t == k)
                .unwrap_or(TYPE_ORDER.len())
        };
        let mut kinds = self.page.type_order();
        kinds.sort_by_key(rank); // stable, as Python's sorted
        let mut counts = Vec::new();
        for kind in kinds {
            let of_kind: Vec<&Details> = entries
                .iter()
                .filter(|e| e.0.kind == kind)
                .map(|e| &e.3)
                .collect();
            if !of_kind.is_empty() {
                let word = if kind == InputType::Keyboard {
                    "key"
                } else {
                    kind_word(kind)
                };
                counts.push(GroupCount {
                    kind: word.into(),
                    controls: of_kind.len() as i64,
                    bindings: of_kind.iter().map(|d| d.binding_count).sum(),
                });
            }
        }
        let mut devices: Vec<String> = Vec::new();
        let mut names: Vec<(String, i64)> = Vec::new();
        let mut modes: Vec<String> = Vec::new();
        for d in &details {
            for device in &d.scan.devices {
                if !devices.contains(device) {
                    devices.push(device.clone());
                }
            }
            for (_tag, label, _dest) in &d.leaves {
                match names.iter_mut().find(|(n, _)| n == label) {
                    Some(entry) => entry.1 += 1,
                    None => names.push((label.clone(), 1)),
                }
            }
            for m in &d.other_modes {
                if !modes.contains(m) {
                    modes.push(m.clone());
                }
            }
        }
        modes.sort_by(|a, b| {
            pytext::casefold(a)
                .cmp(&pytext::casefold(b))
                .then_with(|| a.cmp(b))
        });
        row.group_counts = counts;
        row.group_no_bindings = details.iter().filter(|d| d.binding_count == 0).count() as i64;
        row.group_output_not_found = details.iter().map(|d| d.scan.not_found).sum();
        row.group_output_devices = devices;
        row.group_action_types = names;
        row.group_custom_names = details.iter().filter(|d| d.custom_name).count() as i64;
        row.group_other_modes = modes;
    }

    /// `_rebuild`.
    pub fn rebuild(&mut self) {
        let mode = self.mode.clone();
        self.page.before_rebuild(&mode);
        self.rebuild_rows();
        self.page.after_rebuild();
    }

    fn rebuild_rows(&mut self) {
        let mut rows: Vec<Row> = Vec::new();
        let mut folders: Vec<String> = vec![String::new()];
        folders.extend(self.page.group_names());
        let filtering = self.page.filtering(&self.filter);
        let order = self.page.type_order();
        let others = self.other_modes();
        if folders.len() == 1 && self.page.ordered().is_empty() {
            folders.clear();
        }
        for folder in &folders {
            let members: Vec<Item> = self
                .page
                .ordered()
                .into_iter()
                .filter(|i| i.group_str() == folder)
                .collect();
            let mut shown: Vec<Entry> = Vec::new();
            for item in members {
                let base = self.new_row();
                let extra = self.page.extra_rows(&item, &base, &self.mode);
                let mut children = self.page.child_rows(&item, &self.mode);
                let found = self.parent_details(&item, &others);
                for row in &mut children {
                    row.cant_send = found
                        .scan
                        .cant
                        .get(&(row.sequence_index.max(0) as usize))
                        .filter(|_| row.sequence_index >= 0)
                        .cloned()
                        .unwrap_or_default();
                }
                if filtering && self.filter.cant_send_only && found.scan.cant.is_empty() {
                    continue;
                }
                if !filtering
                    || self.page.visible_parent(
                        &self.filter,
                        &item,
                        extra.len(),
                        children.len(),
                        &self.mode,
                    )
                {
                    shown.push((item, extra, children, found));
                }
            }
            if filtering && shown.is_empty() {
                continue;
            }
            let mut head = self.new_row();
            head.row_kind = "group".into();
            head.key = group_key(Some(folder));
            head.title = if folder.is_empty() {
                "Ungrouped".into()
            } else {
                folder.clone()
            };
            let items: Vec<&Item> = shown.iter().map(|e| &e.0).collect();
            head.subtitle = self.page.group_subtitle(&items);
            head.group_key = group_key(Some(folder));
            head.group_name = folder.clone();
            head.child_count = shown.len() as i64;
            self.group_details(&shown, &mut head);
            rows.push(head);
            for kind in &order {
                for (item, extra, children, found) in shown.iter().filter(|e| e.0.kind == *kind) {
                    let key = parent_key(item.kind, item.id);
                    let mut row = self.new_row();
                    row.row_kind = "parent".into();
                    row.key = key.clone();
                    row.title = self.page.parent_title(item);
                    row.subtitle = self.page.parent_subtitle(item, extra, &self.mode);
                    row.parent_key = key;
                    row.group_key = group_key(item.group.as_deref());
                    row.group_name = item.group_str().to_owned();
                    row.system_name = item.system_name.clone();
                    row.user_name = item.second_name.clone();
                    row.child_count = children.len() as i64 + self.page.extra_child_count(item);
                    row.cant_send = found.cant_send.clone();
                    row.binding_count = found.binding_count;
                    row.binding_targets = found.binding_targets.clone();
                    row.action_types = found.action_types.clone();
                    row.output_not_found = found.output_not_found;
                    row.other_modes = found.other_modes.clone();
                    row.has_condition = found.has_condition;
                    row.custom_name = found.custom_name;
                    for (name, value) in self.page.parent_fields(item, extra, &self.mode) {
                        row.set(&name, value);
                    }
                    rows.push(row);
                    rows.extend(self.page.rows_before_actions(item, extra));
                    rows.extend(children.iter().cloned());
                    rows.extend(self.page.rows_after_actions(item, extra));
                }
            }
        }
        let base = self.new_row();
        rows.extend(self.page.rows_at_end_filtered(&base, &self.filter));
        self.publish(rows.clone());
        let alive: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
        self.selected.retain(|k| alive.contains(&k.as_str()));
        self.emit(Event::RevisionChanged);
        self.emit(Event::GroupsChanged);
        self.emit(Event::SelectionChanged);
    }

    /// `_publish`: the rows that differ are changed, removed or inserted, never a reset.
    fn publish(&mut self, rows: Vec<Row>) {
        if rows == self.rows {
            return;
        }
        let old_len = self.rows.len();
        let limit = old_len.min(rows.len());
        let mut start = 0;
        while start < limit && self.rows[start] == rows[start] {
            start += 1;
        }
        let mut tail = 0;
        while tail < limit - start && self.rows[old_len - 1 - tail] == rows[rows.len() - 1 - tail] {
            tail += 1;
        }
        let old_end = old_len - tail;
        let new_end = rows.len() - tail;
        let common = old_end.min(new_end) - start;
        if common > 0 {
            self.rows[start..start + common].clone_from_slice(&rows[start..start + common]);
            self.page.rows_changed(RowChange::Changed {
                first: start,
                rows: rows[start..start + common].to_vec(),
                roles: Vec::new(),
            });
        }
        if old_end > new_end {
            self.rows.drain(start + common..old_end);
            self.page.rows_changed(RowChange::Removed {
                first: start + common,
                last: old_end - 1,
            });
        } else if new_end > old_end {
            for (n, row) in rows[start + common..new_end].iter().enumerate() {
                self.rows.insert(start + common + n, row.clone());
            }
            self.page.rows_changed(RowChange::Inserted {
                first: start + common,
                rows: rows[start + common..new_end].to_vec(),
            });
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// `data(index, role)`; `None` for a row or role that doesn't exist.
    pub fn data(&self, row: i64, role: i32) -> Option<Value> {
        let row = usize::try_from(row).ok()?;
        let names = self.role_names();
        let index = usize::try_from(role - USER_ROLE - 1).ok()?;
        self.rows.get(row)?.get(names.get(index)?)
    }

    pub fn item_for(&self, key: &str) -> Option<Item> {
        item_for(&self.page, key)
    }

    // --- Slots.

    /// `findQuery`.
    pub fn find_query(&self, key: &str) -> Value {
        match self.item_for(key) {
            None => json!({}),
            Some(item) => json!({
                "kind": "input",
                "deviceGuid": self.guid(),
                "inputType": input_type_value(item.kind),
                "inputId": item.id,
            }),
        }
    }

    pub fn set_mode(&mut self, mode: &str) {
        self.mode = if mode.is_empty() {
            "Default".into()
        } else {
            mode.into()
        };
        self.rebuild();
    }

    /// `(item, the input in the shown mode)` for a parent key (`_spec`).
    pub(crate) fn spec(&self, key: &str) -> Option<(Item, Option<InputKey>)> {
        let item = self.item_for(key)?;
        if !self.page.has_profile() {
            return None;
        }
        let real = self
            .page
            .find_input(&self.guid(), item.kind, item.id, &self.mode);
        Some((item, real))
    }

    pub fn delete_action(&mut self, parent: &str, sequence_index: i64) -> Res<bool> {
        let Some((item, real)) = self.spec(parent) else {
            return Ok(false);
        };
        let Some(real) = real else {
            return Ok(false);
        };
        if sequence_index < 0 || sequence_index as usize >= self.page.sequence_count(&real) {
            return Ok(false);
        }
        let index = sequence_index as usize;
        let label = format!("Delete action from {}", item.choice_label);
        self.apply(&label, |page| {
            let before = page.snapshot(&real);
            page.remove_binding(&real, index)?;
            Ok(vec![Link::input(
                real.clone(),
                before,
                page.snapshot(&real),
            )])
        })
    }

    pub fn add_group(&mut self, name: &str) -> Res<()> {
        let n = name.to_owned();
        self.apply(&format!("New Group {name}"), |p| {
            p.ensure_group(&n)?;
            Ok(vec![])
        })?;
        Ok(())
    }

    /// `renameGroup`: a refused name (`GremlinError`) is shown as a notification.
    pub fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        let (o, n) = (old.to_owned(), new.to_owned());
        match self.apply(&format!("Rename Group {old} to {new}"), |p| {
            p.rename_group(&o, &n)?;
            Ok(vec![])
        }) {
            Err(e) if e.kind == "GremlinError" => {
                self.emit(Event::Notify("Rename Group".into(), e.message));
                Ok(())
            }
            other => other.map(|_| ()),
        }
    }

    pub fn remove_group(&mut self, name: &str) -> Res<()> {
        let n = name.to_owned();
        self.apply(&format!("Delete Group {name}"), |p| {
            p.delete_group(&n)?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn set_user_name(&mut self, key: &str, name: &str) -> Res<()> {
        self.set_row_label(key, name, false)
    }

    pub fn hides_system(&self, key: &str) -> bool {
        match self.item_for(key) {
            None => false,
            Some(item) => item.hide_system == Some(true) && !item.second_name.is_empty(),
        }
    }

    pub fn set_row_label(&mut self, key: &str, name: &str, hide_system: bool) -> Res<()> {
        let Some(item) = self.item_for(key) else {
            return Ok(());
        };
        let label = format!("Rename {}", item.system_name);
        let name = name.to_owned();
        let key = key.to_owned();
        self.apply(&label, |page| {
            page.set_user_label(&item.identifier, &name)?;
            // The item as it is now (the store may have changed it).
            if let Some(current) = item_for(page, &key) {
                if current.hide_system.is_some() {
                    let hide = hide_system && !current.second_name.is_empty();
                    page.set_hide_system(&current.identifier, hide);
                }
            }
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn move_selected(&mut self, group: &str) -> Res<()> {
        let keys: Vec<String> = self
            .selected
            .iter()
            .filter(|k| k.starts_with("parent:"))
            .cloned()
            .collect();
        if keys.is_empty() {
            return Ok(());
        }
        let label = format!(
            "Move to {}",
            if group.is_empty() { "Ungrouped" } else { group }
        );
        self.apply(&label, |page| {
            for key in &keys {
                if let Some(item) = item_for(page, key) {
                    page.place(&item.identifier, Some(group), None)?;
                }
            }
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn delete_parents(&mut self, keys: &[String]) -> Res<()> {
        let parents: Vec<String> = keys
            .iter()
            .filter(|k| k.starts_with("parent:"))
            .filter(|k| {
                self.item_for(k)
                    .is_none_or(|i| self.page.can_remove(&i, &self.mode))
            })
            .cloned()
            .collect();
        if parents.is_empty() {
            return Ok(());
        }
        let first = self.item_for(&parents[0]);
        let label = match (parents.len(), first) {
            (1, Some(first)) => format!("Delete {}", first.choice_label),
            _ => format!("Delete {} rows", parents.len()),
        };
        let mode = self.mode.clone();
        self.apply(&label, |page| {
            let mut links = Vec::new();
            for key in &parents {
                if let Some(item) = item_for(page, key) {
                    links.extend(page.delete_parent(&item, &mode)?);
                }
            }
            Ok(links)
        })?;
        Ok(())
    }

    pub fn move_row(&mut self, source: &str, target: &str) -> Res<()> {
        if source.is_empty() || source == target {
            return Ok(());
        }
        if let (Some(name), Some(before)) =
            (source.strip_prefix("group:"), target.strip_prefix("group:"))
        {
            if name.is_empty() || name == "Ungrouped" {
                return Ok(());
            }
            let (n, b) = (name.to_owned(), before.to_owned());
            self.apply(&format!("Move Group {name}"), |p| {
                p.move_group_before(&n, if b.is_empty() { None } else { Some(&b) })?;
                Ok(vec![])
            })?;
            return Ok(());
        }
        if !source.starts_with("parent:") {
            return Ok(());
        }
        let Some(item) = self.item_for(source) else {
            return Ok(());
        };
        let label = format!("Move {}", item.choice_label);
        if let Some(group) = target.strip_prefix("group:") {
            let g = group.to_owned();
            let ident = item.identifier.clone();
            self.apply(&label, |p| {
                p.place(&ident, Some(&g), None)?;
                Ok(vec![])
            })?;
            return Ok(());
        }
        let Some(other) = self.item_for(target) else {
            return Ok(());
        };
        let ident = item.identifier.clone();
        self.apply(&label, |p| {
            p.place(&ident, other.group.as_deref(), Some(&other.identifier))?;
            Ok(vec![])
        })?;
        Ok(())
    }

    fn next_in_group(&self, item: &Item) -> Option<String> {
        let mut seen = false;
        let group = item.group_str();
        for entry in self.page.ordered() {
            if entry.identifier == item.identifier {
                seen = true;
                continue;
            }
            if seen && entry.group_str() == group {
                return Some(entry.identifier);
            }
        }
        None
    }

    pub fn move_parent(&mut self, source: &str, target: &str, method: &str) -> Res<()> {
        if !source.starts_with("parent:") || source == target {
            return Ok(());
        }
        let Some(item) = self.item_for(source) else {
            return Ok(());
        };
        let label = format!("Move {}", item.choice_label);
        let ident = item.identifier.clone();
        if let Some(group) = target.strip_prefix("group:") {
            let g = group.to_owned();
            self.apply(&label, |p| {
                p.place(&ident, Some(&g), None)?;
                Ok(vec![])
            })?;
            return Ok(());
        }
        let Some(other) = self.item_for(target) else {
            return Ok(());
        };
        let before = if method == "after" {
            self.next_in_group(&other)
        } else {
            Some(other.identifier.clone())
        };
        if before.as_deref() == Some(item.identifier.as_str()) {
            return Ok(());
        }
        if method == "after"
            && before.is_none()
            && item.group_str() == other.group_str()
            && self.next_in_group(&item).is_none()
        {
            return Ok(());
        }
        self.apply(&label, |p| {
            match &before {
                None => p.place(&ident, other.group.as_deref(), None)?,
                Some(b) => p.place(&ident, other.group.as_deref(), Some(b))?,
            }
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn sort_by_system(&mut self) -> Res<()> {
        let label = self.page.sort_system_label();
        self.apply(&label, |p| {
            p.sort_within("system")?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn sort_by_name(&mut self) -> Res<()> {
        self.apply("Sort by Your Name", |p| {
            p.sort_within("user")?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn sort_group_names(&mut self) -> Res<()> {
        self.apply("Sort Group Names A to Z", |p| {
            p.sort_groups()?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn move_group_up(&mut self, name: &str) -> Res<()> {
        let names = self.page.group_names();
        let Some(index) = names.iter().position(|n| n == name) else {
            return Ok(());
        };
        if index == 0 {
            return Ok(());
        }
        let before = names[index - 1].clone();
        let n = name.to_owned();
        self.apply(&format!("Move Group {name} Up"), |p| {
            p.move_group_before(&n, Some(&before))?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn move_group_down(&mut self, name: &str) -> Res<()> {
        let names = self.page.group_names();
        let Some(index) = names.iter().position(|n| n == name) else {
            return Ok(());
        };
        if index + 1 >= names.len() {
            return Ok(());
        }
        let before = names.get(index + 2).cloned().unwrap_or_default();
        let n = name.to_owned();
        self.apply(&format!("Move Group {name} Down"), |p| {
            p.move_group_before(
                &n,
                if before.is_empty() {
                    None
                } else {
                    Some(&before)
                },
            )?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn set_filter(
        &mut self,
        search: &str,
        type_name: &str,
        ungrouped: bool,
        no_writer: bool,
        no_actions: bool,
    ) {
        self.filter.search = pytext::strip(search).to_owned();
        self.filter.type_filter = if type_name.is_empty() {
            "all".into()
        } else {
            type_name.into()
        };
        self.filter.ungrouped_only = ungrouped;
        self.filter.no_writer = no_writer;
        self.filter.no_actions = no_actions;
        self.rebuild();
    }

    pub fn set_cant_send_only(&mut self, on: bool) {
        if on == self.filter.cant_send_only {
            return;
        }
        self.filter.cant_send_only = on;
        self.rebuild();
    }

    pub fn set_selection(&mut self, keys: &[String]) {
        self.selected = keys
            .iter()
            .filter(|k| k.starts_with("parent:"))
            .cloned()
            .collect();
        self.emit(Event::SelectionChanged);
    }

    // --- The action pane.

    fn clear_pane(&mut self) {
        let had = std::mem::replace(&mut self.pane.model, false);
        self.emit(Event::PaneModelChanged);
        if had {
            self.emit(Event::PaneModelDeleted);
        }
    }

    pub fn begin_pane(&mut self, parent: &str, sequence_index: i64) -> Res<i64> {
        self.begin_pane_inner(parent, sequence_index, false)
    }

    pub fn begin_new_action(&mut self, parent: &str) -> Res<i64> {
        self.begin_pane_inner(parent, -1, true)
    }

    fn begin_pane_inner(&mut self, parent: &str, seq: i64, new: bool) -> Res<i64> {
        self.end_pane();
        let Some((item, real)) = self.spec(parent) else {
            return Ok(0);
        };
        if seq >= 0 {
            match &real {
                None => return Ok(0),
                Some(r) if seq as usize >= self.page.sequence_count(r) => return Ok(0),
                _ => {}
            }
        }
        let key = InputKey {
            device: self.guid(),
            kind: item.kind,
            id: item.id,
            mode: self.mode.clone(),
        };
        let draft = self.page.draft_open(
            real.as_ref(),
            if seq < 0 { None } else { Some(seq as usize) },
            &key,
            new,
        )?;
        self.pane.real = real;
        self.pane.draft = true;
        self.pane.shadow_mode = Some(draft.mode.clone());
        self.pane.seq = seq;
        self.pane.key = parent.to_owned();
        self.pane.whole = draft.whole;
        self.pane.new = new;
        self.pane.base = draft.fingerprint.clone();
        self.pane.model = true;
        self.emit(Event::PaneModelCreated);
        self.emit(Event::PaneModelChanged);
        Ok(if draft.whole {
            draft.sequences as i64
        } else {
            0
        })
    }

    pub fn pane_dirty(&self) -> bool {
        if self.pane.shadow_mode.is_none() {
            return false;
        }
        let Some((count, fingerprint)) = self.page.draft_state() else {
            return false;
        };
        if count == 0 {
            return self.pane.whole
                && self
                    .pane
                    .real
                    .as_ref()
                    .is_some_and(|r| self.page.sequence_count(r) > 0);
        }
        fingerprint != self.pane.base
    }

    pub fn commit_pane(&mut self) -> Res<i64> {
        if !self.pane.draft || !self.pane_dirty() {
            return Ok(self.pane.seq);
        }
        if self.refused() {
            return Ok(-1);
        }
        let shadow_mode = self.pane.shadow_mode.clone().unwrap_or_default();
        let mut real = self.pane.real.clone();
        if real.is_none() {
            let Some((item, _)) = self.spec(&self.pane.key.clone()) else {
                return Ok(-1);
            };
            let mode = if shadow_mode.is_empty() {
                self.mode.clone()
            } else {
                shadow_mode
            };
            real = self
                .page
                .create_input(&self.guid(), item.kind, item.id, &mode);
            self.pane.real = real.clone();
        }
        let Some(real) = real else {
            return Ok(-1);
        };
        let owner = self.item_for(&self.pane.key.clone());
        let item_label = owner.map(|o| o.choice_label).unwrap_or_default();
        let place: Option<i64> = if self.pane.new {
            Some(-1)
        } else if self.pane.whole || self.pane.seq < 0 {
            None
        } else {
            Some(self.pane.seq)
        };
        let label = if item_label.is_empty() {
            String::new()
        } else {
            format!("Edit actions of {item_label}")
        };
        let mut result: Option<i64> = None;
        let applied = self.apply(&label, |page| {
            let before = page.snapshot(&real);
            result = Some(page.draft_commit(&real, place)?);
            Ok(vec![Link::input(
                real.clone(),
                before,
                page.snapshot(&real),
            )])
        });
        match applied {
            Err(e) if e.kind == "DraftOutdated" => {
                self.emit(Event::Notify(
                    "Action Editor".into(),
                    "This input was changed while its action editor was open, so OK didn't \
                     write over that change. Close the editor and open it again."
                        .into(),
                ));
                return Ok(-1);
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        let mut index = result.unwrap_or(0);
        let only;
        if place.is_none() {
            self.pane.seq = -1;
            self.pane.whole = true;
            only = None;
            index = 0;
        } else {
            self.pane.new = false;
            self.pane.seq = index;
            self.pane.whole = false;
            only = Some(index);
        }
        self.pane.draft = false;
        self.show_saved(&real, only)?;
        self.rebuild();
        self.emit(Event::ActionsChanged);
        Ok(index)
    }

    /// `_show_saved`: the pane stays on a fresh copy of what OK just wrote.
    fn show_saved(&mut self, real: &InputKey, only: Option<i64>) -> Res<()> {
        if !self.page.has_profile() {
            return Ok(());
        }
        let draft = self
            .page
            .draft_reopen(real, only.and_then(|i| usize::try_from(i).ok()))?;
        let old = self.pane.model;
        self.pane.draft = true;
        self.pane.shadow_mode = Some(draft.mode);
        self.pane.real = Some(real.clone());
        self.pane.base = draft.fingerprint;
        self.pane.model = true;
        self.emit(Event::PaneModelCreated);
        self.emit(Event::PaneModelChanged);
        if old {
            self.emit(Event::PaneModelDeleted);
        }
        Ok(())
    }

    fn drop_draft(&mut self) {
        let had = std::mem::replace(&mut self.pane.draft, false);
        self.pane.shadow_mode = None;
        if had {
            self.page.draft_discard();
        }
    }

    pub fn discard_pane(&mut self) {
        self.drop_draft();
        self.pane.base.clear();
    }

    pub fn end_pane(&mut self) {
        self.drop_draft();
        self.pane.real = None;
        self.pane.seq = -1;
        self.pane.key.clear();
        self.pane.base.clear();
        self.pane.whole = false;
        self.pane.new = false;
        self.clear_pane();
    }

    // --- Properties.

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() && !self.page.undo_waits(self.pane.model)
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty() && !self.page.undo_waits(self.pane.model)
    }
    pub fn parent_count(&self) -> usize {
        self.rows.iter().filter(|r| r.row_kind == "parent").count()
    }
    pub fn parent_titles(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter(|r| r.row_kind == "parent")
            .map(|r| r.title.clone())
            .collect()
    }
    fn top_label(steps: &[Step]) -> &str {
        steps.last().map_or("", |s| s.label.as_str())
    }
    pub fn last_change(&self) -> String {
        let l = Self::top_label(&self.undo);
        if l.is_empty() {
            String::new()
        } else {
            format!("Last change: {l}")
        }
    }
    pub fn undone(&self) -> String {
        let l = Self::top_label(&self.redo);
        if !l.is_empty() && self.just_undid {
            format!("Undone: {l}")
        } else {
            String::new()
        }
    }
    pub fn undo_tip(&self) -> String {
        let l = Self::top_label(&self.undo);
        if l.is_empty() {
            String::new()
        } else {
            format!("Undo {l}")
        }
    }
    pub fn redo_tip(&self) -> String {
        let l = Self::top_label(&self.redo);
        if l.is_empty() {
            String::new()
        } else {
            format!("Redo {l}")
        }
    }
    pub fn selection_label(&self) -> String {
        match self.selected.len() {
            0 => "No rows selected".into(),
            1 => self.item_for(&self.selected[0]).map_or_else(
                || "1 row selected".into(),
                |item| self.page.selection_name(&item),
            ),
            n => format!("{n} rows selected"),
        }
    }
    pub fn key_at(&self, row: i64) -> String {
        usize::try_from(row)
            .ok()
            .and_then(|r| self.rows.get(r))
            .map(|r| r.key.clone())
            .unwrap_or_default()
    }

    /// The `groups` property: `[{name, title, summary}]`, Ungrouped first.
    pub fn groups(&self) -> Value {
        let names = self.page.group_names();
        let mut members: Vec<(String, Vec<Item>)> = vec![(String::new(), Vec::new())];
        for n in &names {
            if !members.iter().any(|(k, _)| k == n) {
                members.push((n.clone(), Vec::new()));
            }
        }
        for item in self.page.ordered() {
            let g = item.group_str().to_owned();
            match members.iter().position(|(k, _)| *k == g) {
                Some(i) => members[i].1.push(item),
                None => members.push((g, vec![item])),
            }
        }
        let summary = |name: &str| {
            let items: Vec<&Item> = members
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.iter().collect())
                .unwrap_or_default();
            self.page.group_summary(&items)
        };
        let mut rows = vec![json!({"name": "", "title": "Ungrouped", "summary": summary("")})];
        for name in &names {
            rows.push(json!({"name": name, "title": name, "summary": summary(name)}));
        }
        Value::Array(rows)
    }
}

/// `_item_for`.
pub fn item_for<P: Page + ?Sized>(page: &P, key: &str) -> Option<Item> {
    let (kind, id) = parse_parent_with(key, || page.event(&invalid_type_log()))?;
    let ident = page.identifier(kind, id);
    if !page.exists(&ident) {
        return None;
    }
    page.item(&ident)
}

/// `_child_rows` of the shared base.
pub fn default_child_rows<P: Page + ?Sized>(page: &P, item: &Item, mode: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    if !page.has_profile() {
        return rows;
    }
    let real = page.real_item(item, mode);
    let key = parent_key(item.kind, item.id);
    let group = group_key(item.group.as_deref());
    for (index, label, dest) in page.sequences(real.as_ref()) {
        let mut row = Row::new(&page.extra_defaults());
        row.row_kind = "child".into();
        row.key = format!("child:{}:{}:{}", kind_word(item.kind), item.id, index);
        row.title = if label.is_empty() {
            "Action".into()
        } else {
            label
        };
        row.subtitle = dest;
        row.parent_key = key.clone();
        row.group_key = group.clone();
        row.group_name = item.group_str().to_owned();
        row.system_name = item.system_name.clone();
        row.sequence_index = index as i64;
        rows.push(row);
    }
    rows
}

/// `(buttons, axes, hats)` of some parents (`_counts`).
fn counts(items: &[&Item]) -> (i64, i64, i64) {
    let n = |k: InputType| items.iter().filter(|i| i.kind == k).count() as i64;
    (
        n(InputType::JoystickButton),
        n(InputType::JoystickAxis),
        n(InputType::JoystickHat),
    )
}

/// `_take_own_items`.
pub fn take_own_items<P: Page + ?Sized>(page: &mut P, kind: InputType, id: i64) -> Vec<Link> {
    if !page.has_profile() {
        return Vec::new();
    }
    let mut taken = Vec::new();
    let mut doomed = Vec::new();
    for key in page.device_inputs() {
        if key.kind == kind && key.id == id {
            taken.push(Link::input(key.clone(), page.snapshot(&key), None));
            doomed.push(key);
        }
    }
    if !doomed.is_empty() {
        page.drop_inputs(&doomed);
    }
    taken
}

#[cfg(test)]
mod tests;
