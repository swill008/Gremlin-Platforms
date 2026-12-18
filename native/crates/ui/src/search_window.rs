// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's rules (D-01-SEARCH-INDEX layer 3, 01 S157-S170, S195; moved from
//! `gremlin/ui/search_model.py`): the typed text and toggles, Look in, the quick filters and
//! their counts, results grouped profile -> device as one flat list (header rows and result
//! rows), sort, folds, the detail pane's facts, Copy as text, Recent, suggestions, the
//! nothing-found hints, Listen's state and the fixing calls (Remove binding, Change target,
//! Undo).
//!
//! No Qt. Matching, scoring, spans, "Did you mean" and suggestions are
//! `gremlin_core::search_query`'s; the rows are `gremlin_core::search_index`'s (the window
//! reads them as [`WindowRow`], which is built from a core `SearchRow` or from the JSON of
//! Python's `SearchRow` while the index is still Python's). What stays with the program
//! comes through [`SearchBackend`]: the rows and the index status, the remembered state, the
//! clipboard, device facts (plugged in, device name, the open profile's mode chain), the
//! binding edits with their Undo records (`gremlin.binding_edit`) and Listen's listeners.
//! A change to the model is returned as [`Changes`]: which signals to emit, whether the list
//! reset, and how to arm the two timers (the model owns the timers, as Python's `QTimer`s).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use gremlin_core::pytext::casefold;
use gremlin_core::search_query::{self, Labels, Match, QueryRow, TargetKey};
use gremlin_core::search_tags;
use serde_json::{json, Map, Value};

/// Typing waits this long before searching (ms).
pub const DEBOUNCE_MS: i32 = 120;
/// Open-profile notices wait this long before the index rebuilds it (ms).
pub const REBUILD_MS: i32 = 300;
/// A search kept this long without typing goes into Recent (ms).
pub const RECENT_MS: i32 = 1500;
pub const RECENT_MAX: usize = 10;
/// The remembered state's name in `window_placement`'s tool-row store.
pub const STATE_NAME: &str = "search";

pub const LOOK_IN: [&str; 3] = ["all", "this", "library"];

/// Look in's choices as the window names them.
pub fn look_in_label(name: &str) -> Option<&'static str> {
    match name {
        "all" => Some("All profiles"),
        "this" => Some("This profile only"),
        "library" => Some("Device Library"),
        _ => None,
    }
}

/// Quick filters (Show): name, label. A row passes when its kinds hold the name.
pub const KIND_FILTERS: [(&str, &str); 6] = [
    ("key", "Keys"),
    ("action", "Actions"),
    ("name", "Names"),
    ("vjoy", "vJoy"),
    ("xbox", "Xbox"),
    ("osc", "OSC"),
];

fn is_kind_filter(name: &str) -> bool {
    KIND_FILTERS.iter().any(|(n, _)| *n == name)
}

/// The `SearchRow` fields shown as roles: (field, role name), in contract order.
pub const ROW_FIELDS: [(&str, &str); 21] = [
    ("source", "source"),
    ("source_name", "sourceName"),
    ("source_path", "sourcePath"),
    ("device_guid", "deviceGuid"),
    ("device_name", "deviceName"),
    ("mode", "mode"),
    ("input_type", "inputType"),
    ("input_id", "inputId"),
    ("input_label", "inputLabel"),
    ("custom_name", "customName"),
    ("action_tag", "actionTag"),
    ("action_name", "actionName"),
    ("text", "text"),
    ("targets", "targets"),
    ("target_keys", "targetKeys"),
    ("role", "role"),
    ("binding_index", "bindingIndex"),
    ("path", "path"),
    ("kinds", "kinds"),
    ("notes", "notes"),
    ("inherited_from", "inheritedFrom"),
];

/// The roles, in the order of their ids (`UserRole + 1 + index`).
pub const ROLES: [&str; 30] = [
    "rowKind",
    "title",
    "count",
    "folded",
    "groupKey",
    "depth",
    "source",
    "sourceName",
    "sourcePath",
    "deviceGuid",
    "deviceName",
    "mode",
    "inputType",
    "inputId",
    "inputLabel",
    "customName",
    "actionTag",
    "actionName",
    "text",
    "targets",
    "targetKeys",
    "role",
    "bindingIndex",
    "path",
    "kinds",
    "notes",
    "inheritedFrom",
    "highlights",
    "tags",
    "score",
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

/// The box's title when an edit can't be made (01 S195).
pub const REFUSED_TITLE: &str = "Can't change the binding";
/// The text when an edit fails without a reason of its own.
pub const REFUSED_GENERIC: &str =
    "The program couldn't change the binding. The log has the details.";
/// The action Change target... is for (Map to vJoy).
pub const VJOY_TAG: &str = "map-to-vjoy";

/// Python `str.strip()` / `isspace`.
fn is_space(c: char) -> bool {
    matches!(c as u32,
        0x09..=0x0d | 0x1c..=0x20 | 0x85 | 0xa0 | 0x1680 | 0x2000..=0x200a
        | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000)
}

fn py_strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// Python truthiness of a JSON value (the remembered state's flags).
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `str(value)` of a JSON value as the remembered state holds it.
fn py_str(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Null => "None".into(),
        other => other.to_string(),
    }
}

/// `'"' + text.replace('"', "") + '"'`.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', ""))
}

// ---------------------------------------------------------------- rows

/// One result row's facts: every field of Python's `SearchRow` the window shows (the health
/// fields are Health's, 01 S196). `input_id` and `target_keys` keep the JSON shape Python's
/// `_qml` gives them (a key as `[scan, extended]`, a target as a list).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowRow {
    pub source: String,
    pub source_name: String,
    pub source_path: String,
    pub device_guid: String,
    pub device_name: String,
    pub mode: String,
    pub input_type: i64,
    pub input_id: Value,
    pub input_label: String,
    pub custom_name: String,
    pub action_tag: String,
    pub action_name: String,
    pub text: String,
    pub targets: Vec<String>,
    pub target_keys: Vec<TargetKey>,
    pub role: String,
    pub binding_index: i64,
    pub path: Vec<String>,
    /// Sorted, as `_qml` writes a frozenset.
    pub kinds: Vec<String>,
    pub notes: Vec<String>,
    pub inherited_from: String,
    /// Which row of the backend's snapshot this is (`_handle`; -1 when it has none): the
    /// backend finds the program's own row again for an edit.
    pub handle: i64,
}

fn text_of(map: &Map<String, Value>, name: &str) -> String {
    match map.get(name) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => py_str(other),
    }
}

fn texts_of(map: &Map<String, Value>, name: &str) -> Vec<String> {
    match map.get(name) {
        Some(Value::Array(items)) => items.iter().map(py_str).collect(),
        _ => Vec::new(),
    }
}

impl WindowRow {
    /// A row from the JSON of Python's `SearchRow` (tuples as lists, the kinds as a list).
    pub fn from_json(value: &Value) -> Option<WindowRow> {
        let map = value.as_object()?;
        let mut kinds = texts_of(map, "kinds");
        kinds.sort();
        kinds.dedup();
        Some(WindowRow {
            source: text_of(map, "source"),
            source_name: text_of(map, "source_name"),
            source_path: text_of(map, "source_path"),
            device_guid: text_of(map, "device_guid"),
            device_name: text_of(map, "device_name"),
            mode: text_of(map, "mode"),
            input_type: map.get("input_type").and_then(Value::as_i64).unwrap_or(0),
            input_id: map.get("input_id").cloned().unwrap_or(Value::Null),
            input_label: text_of(map, "input_label"),
            custom_name: text_of(map, "custom_name"),
            action_tag: text_of(map, "action_tag"),
            action_name: text_of(map, "action_name"),
            text: text_of(map, "text"),
            targets: texts_of(map, "targets"),
            target_keys: match map.get("target_keys") {
                Some(Value::Array(keys)) => keys
                    .iter()
                    .map(|k| k.as_array().cloned().unwrap_or_default())
                    .collect(),
                _ => Vec::new(),
            },
            role: text_of(map, "role"),
            binding_index: map
                .get("binding_index")
                .and_then(Value::as_i64)
                .unwrap_or(0),
            path: texts_of(map, "path"),
            kinds,
            notes: texts_of(map, "notes"),
            inherited_from: text_of(map, "inherited_from"),
            handle: map.get("_handle").and_then(Value::as_i64).unwrap_or(-1),
        })
    }

    /// A row from the index's own (`gremlin_core::search_index::SearchRow`).
    pub fn from_search_row(row: &gremlin_core::search_index::SearchRow) -> WindowRow {
        let mut json = row.to_value();
        if let Some(map) = json.as_object_mut() {
            map.remove("references");
        }
        WindowRow::from_json(&json).unwrap_or_default()
    }

    /// `_qml(getattr(row, field))` of a `SearchRow` field.
    pub fn qml(&self, field: &str) -> Value {
        let strings = |v: &[String]| json!(v);
        match field {
            "source" => json!(self.source),
            "source_name" => json!(self.source_name),
            "source_path" => json!(self.source_path),
            "device_guid" => json!(self.device_guid),
            "device_name" => json!(self.device_name),
            "mode" => json!(self.mode),
            "input_type" => json!(self.input_type),
            "input_id" => self.input_id.clone(),
            "input_label" => json!(self.input_label),
            "custom_name" => json!(self.custom_name),
            "action_tag" => json!(self.action_tag),
            "action_name" => json!(self.action_name),
            "text" => json!(self.text),
            "targets" => strings(&self.targets),
            "target_keys" => json!(self.target_keys),
            "role" => json!(self.role),
            "binding_index" => json!(self.binding_index),
            "path" => strings(&self.path),
            "kinds" => strings(&self.kinds),
            "notes" => strings(&self.notes),
            "inherited_from" => json!(self.inherited_from),
            _ => Value::Null,
        }
    }
}

impl QueryRow for WindowRow {
    fn field(&self, name: &str) -> &str {
        match name {
            "input_label" => &self.input_label,
            "custom_name" => &self.custom_name,
            "action_name" => &self.action_name,
            "action_tag" => &self.action_tag,
            "text" => &self.text,
            "mode" => &self.mode,
            "device_name" => &self.device_name,
            "source_name" => &self.source_name,
            _ => "",
        }
    }
    fn notes(&self) -> &[String] {
        &self.notes
    }
    fn targets(&self) -> &[String] {
        &self.targets
    }
    fn target_keys(&self) -> &[TargetKey] {
        &self.target_keys
    }
    fn kinds(&self) -> &[String] {
        &self.kinds
    }
}

/// `_tags`: "inherited" for a binding seen from a child mode.
pub fn tags(row: &WindowRow) -> Vec<String> {
    let mut tags = Vec::new();
    if !row.inherited_from.is_empty() {
        tags.push("inherited".to_owned());
    }
    tags
}

/// `_spans`: a Match's highlight spans per field as `{qmlField: [[start, end], ...]}`.
pub fn spans_value(found: &Match) -> Value {
    let mut map = Map::new();
    for (field, spans) in &found.spans {
        let name = ROW_FIELDS
            .iter()
            .find(|(f, _)| f == field)
            .map_or(field.as_str(), |(_, n)| n);
        let list: Vec<Value> = spans.iter().map(|(a, b)| json!([a, b])).collect();
        map.insert(name.to_owned(), Value::Array(list));
    }
    Value::Object(map)
}

/// The quick-filter kind of a target kind (`search_index.TARGET_KINDS`).
fn target_prefix(kind: &str) -> &'static str {
    match kind {
        "vjoy" => "vjoy",
        "xbox" => "xbox",
        "osc-out" => "osc",
        "mouse" => "mouse",
        "mode" => "mode",
        _ => "",
    }
}

/// `target_text`: search text for every use of a row's target `i`: its kind's prefix and
/// quoted display text (`vjoy:"vJoy 2 Button 30"`) when that prefix reads the target, else
/// the quoted text alone.
pub fn target_text(row: &WindowRow, i: usize, labels: &dyn Labels) -> String {
    let Some(key) = row.target_keys.get(i) else {
        return String::new();
    };
    let label = row
        .targets
        .get(i)
        .cloned()
        .unwrap_or_else(|| search_query::display(key, labels));
    let kind = match key.first() {
        Some(Value::String(s)) => s.clone(),
        Some(other) => py_str(other),
        None => String::new(),
    };
    let prefix = target_prefix(&kind);
    if search_query::PREFIXES.iter().any(|(n, _, _)| *n == prefix) {
        let looked = search_query::prefix_texts(prefix, row, labels);
        let want = format!("targets:{i}");
        if looked.iter().any(|(k, _)| *k == want) {
            return format!("{prefix}:{}", quoted(&label));
        }
    }
    quoted(&label)
}

/// `heard_text`: a Listen event as (what was heard, search text). `label` is the input's
/// shown text (`common.input_to_ui_string`), `device` the device's label
/// (`pairing.device_label`, unused for a key).
pub fn heard_text(is_key: bool, label: &str, device: &str) -> (String, String) {
    if is_key {
        return (label.to_owned(), format!("key:{}", quoted(label)));
    }
    (
        format!("{device} {label}"),
        format!("device:{} {}", quoted(device), quoted(label)),
    )
}

/// `setSort`'s order test: Qt's DescendingOrder (1) or "desc" / "descending".
pub fn is_descending(order: &Value) -> bool {
    match order {
        Value::Number(n) => n.as_f64() == Some(1.0),
        Value::Bool(b) => *b,
        Value::String(s) => s == "desc" || s == "descending",
        _ => false,
    }
}

/// `InputType.to_string(InputType(n))` for the numbers Python's `InputType` has.
pub(crate) fn input_type_name(number: i64) -> Option<&'static str> {
    Some(match number {
        1 => "key",
        2 => "axis",
        3 => "button",
        4 => "hat",
        5 => "mouse",
        6 => "virtual-button",
        7 => "invalid",
        _ => return None,
    })
}

// ---------------------------------------------------------------- backend

/// Where the index stands (`SearchIndex.status()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexStatus {
    /// "ready" | "building"
    pub state: String,
    pub done: i64,
    pub total: i64,
    /// (file path or source name, why).
    pub unreadable: Vec<(String, String)>,
}

impl IndexStatus {
    /// What the window assumes when the index can't say.
    pub fn building() -> IndexStatus {
        IndexStatus {
            state: "building".into(),
            done: 0,
            total: 0,
            unreadable: Vec::new(),
        }
    }
}

/// Why an edit or an Undo could not be made: the reason when it is an `EditError` with a
/// text (the box shows it), `None` for anything else (the box shows [`REFUSED_GENERIC`]).
pub type EditFailure = Option<String>;

/// What Undo came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoOutcome {
    /// Put back; the window shows the results again.
    Done,
    /// Nothing could be undone (no record, or the profile was saved or closed). `ended` is
    /// true when records were dropped (the Undo button's state changed).
    Nothing { ended: bool },
    /// Refused; the record stays when it can be undone later.
    Refused(EditFailure),
}

/// What the Search window needs from the program (Python's index, `window_placement`,
/// `shared_state`, `binding_edit`, `hardware` and the clipboard).
pub trait SearchBackend: Send + Sync {
    /// `search_index().rows()` (nothing when there is no index yet).
    fn rows(&self) -> Vec<Arc<WindowRow>>;
    /// `search_index().status()`; `None` when there is no index yet.
    fn status(&self) -> Option<IndexStatus>;
    /// The program's names for controls and devices, as the query reads them.
    fn labels(&self) -> &dyn Labels;
    /// The remembered state (`window_placement.tool_row_state("search")`; `{}` early).
    fn load_state(&self) -> Value;
    fn save_state(&self, state: &Value);
    /// Text on the clipboard (the GUI thread only).
    fn set_clipboard(&self, text: &str);
    /// Whether Open can go to the row's device page: it is plugged in, or it has a module
    /// here (03 S151, D-OFFLINE-EDIT).
    fn can_open(&self, row: &WindowRow) -> bool;
    /// `binding_edit.device_name(guid)`; `None` when it can't say.
    fn device_name(&self, guid: &str) -> Option<String>;
    /// The modes the open profile's `mode` inherits from, nearest first (the hidden root
    /// left out); empty when there is no open profile or no such mode.
    fn parent_modes(&self, mode: &str) -> Vec<String>;
    /// `binding_edit.describe(row)`.
    fn describe(&self, row: &WindowRow) -> String;
    /// `binding_edit.remove_binding(row)`; the backend keeps the Undo record.
    fn remove_binding(&self, row: &WindowRow) -> Result<(), EditFailure>;
    /// `binding_edit.change_vjoy_target(row, vjoy_id, kind, control)`.
    fn change_vjoy_target(
        &self,
        row: &WindowRow,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> Result<(), EditFailure>;
    /// Search's edits can be undone until the profile is saved or closed.
    fn can_undo(&self) -> bool;
    fn undo(&self) -> UndoOutcome;
    /// Index the open profile again (`_rebuild_open`).
    fn rebuild_open(&self);
    /// A window opens: follow the index (it may be older than the window, so the open
    /// profile and the Device Library's setups are read again).
    fn follow(&self) {}
    /// An open window becomes active again: files new, changed or gone in the profiles
    /// folder are read.
    fn look_again(&self) {}
    /// Listen starts: the input listener is enabled; true when the OSC runtime is listening
    /// (the backend then forwards its messages).
    fn listen_start(&self) -> bool {
        false
    }
    /// Listen stopped: the listener is disabled and, when `unhook_osc`, OSC is let go.
    fn listen_stop(&self, _unhook_osc: bool) {}
}

static BACKEND: Mutex<Option<Arc<dyn SearchBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn SearchBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn SearchBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// ---------------------------------------------------------------- results

/// What a timer should do after a change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arm {
    #[default]
    Keep,
    Start,
    Stop,
}

/// What a call changed: the signals to emit, whether the list reset, the timers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub text: bool,
    pub toggles: bool,
    pub look_in: bool,
    pub results: bool,
    /// The list was rebuilt (`beginResetModel` / `endResetModel`).
    pub reset: bool,
    pub status: bool,
    pub recent: bool,
    pub suggestions: bool,
    pub listen: bool,
    pub detail_open: bool,
    pub undo: bool,
    pub debounce: Arm,
    pub recent_timer: Arm,
    pub rebuild_timer: Arm,
}

impl Changes {
    fn merge(&mut self, other: Changes) {
        self.text |= other.text;
        self.toggles |= other.toggles;
        self.look_in |= other.look_in;
        self.results |= other.results;
        self.reset |= other.reset;
        self.status |= other.status;
        self.recent |= other.recent;
        self.suggestions |= other.suggestions;
        self.listen |= other.listen;
        self.detail_open |= other.detail_open;
        self.undo |= other.undo;
        for (mine, theirs) in [
            (&mut self.debounce, other.debounce),
            (&mut self.recent_timer, other.recent_timer),
            (&mut self.rebuild_timer, other.rebuild_timer),
        ] {
            if theirs != Arm::Keep {
                *mine = theirs;
            }
        }
    }
}

/// An edit or Undo that was refused: the box's title and text, and a log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub title: &'static str,
    pub text: String,
}

/// A nothing-found hint: its text and the action `apply_hint` does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub text: String,
    pub action: String,
}

/// One row of the flat list.
#[derive(Clone, Debug)]
pub enum Item {
    /// "profile" or "device".
    Header {
        kind: &'static str,
        title: String,
        count: i64,
        folded: bool,
        key: String,
        depth: i64,
        /// The matched letters of the title, as a result's (`{"title": [[start, end], ...]}`).
        highlights: Value,
    },
    Result {
        key: String,
        row: Arc<WindowRow>,
        highlights: Value,
        score: f64,
    },
}

impl Item {
    /// `_plain`: the row's roles as a map.
    pub fn plain(&self) -> Map<String, Value> {
        let mut map = Map::new();
        for name in ROLES {
            if let Some(value) = self.role(name) {
                map.insert(name.to_owned(), value);
            }
        }
        map
    }

    /// One role's value; `None` for a role the row doesn't carry (a header's fact roles).
    pub fn role(&self, name: &str) -> Option<Value> {
        match self {
            Item::Header {
                kind,
                title,
                count,
                folded,
                key,
                depth,
                highlights,
            } => Some(match name {
                "rowKind" => json!(kind),
                "title" => json!(title),
                "count" => json!(count),
                "folded" => json!(folded),
                "groupKey" => json!(key),
                "depth" => json!(depth),
                "highlights" => highlights.clone(),
                _ => return None,
            }),
            Item::Result {
                key,
                row,
                highlights,
                score,
            } => Some(match name {
                "rowKind" => json!("result"),
                "title" => json!(if row.custom_name.is_empty() {
                    &row.input_label
                } else {
                    &row.custom_name
                }),
                "count" => json!(0),
                "folded" => json!(false),
                "groupKey" => json!(key),
                "depth" => json!(2),
                "highlights" => highlights.clone(),
                "tags" => json!(tags(row)),
                "score" => json!(score),
                other => {
                    let (field, _) = ROW_FIELDS.iter().find(|(_, n)| *n == other)?;
                    row.qml(field)
                }
            }),
        }
    }

    /// The row's `SearchRow` when it is a result.
    pub fn result_row(&self) -> Option<&Arc<WindowRow>> {
        match self {
            Item::Result { row, .. } => Some(row),
            Item::Header { .. } => None,
        }
    }
}

/// A heard Listen event, as the backend resolved it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub is_key: bool,
    /// `common.input_to_ui_string(kind, identifier)`.
    pub label: String,
    /// `pairing.device_label(guid)`.
    pub device: String,
}

/// How a Listen start went: the backend then hooks its listeners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListenStart {
    /// False when it was already listening (nothing to do).
    pub started: bool,
    /// Hook the OSC runtime's `incoming` (it is listening).
    pub hook_osc: bool,
}

/// How the window sorts a profile's devices' results (`SORT_COLUMNS`).
fn sort_text(row: &WindowRow, column: &str) -> (String, String) {
    match column {
        "input" => (casefold(&row.input_label), row.custom_name.clone()),
        "mode" => (casefold(&row.mode), String::new()),
        "action" => (casefold(&row.action_name), row.text.clone()),
        _ => (String::new(), String::new()),
    }
}

fn is_sort_column(name: &str) -> bool {
    matches!(name, "input" | "mode" | "action")
}

type Pair = (Arc<WindowRow>, Option<Match>);
/// A profile's results: its key (source, path), the row that names it, its devices.
type ProfileGroup = (
    (String, String),
    Arc<WindowRow>,
    Vec<((String, String), Vec<Pair>)>,
);

/// The window's state (the Python model's fields).
pub struct SearchWindow {
    pub text: String,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
    pub look_in: String,
    pub filters_on: BTreeSet<String>,
    pub suggestions_on: bool,
    pub detail_open: bool,
    pub recent: Vec<String>,
    sort_column: String,
    sort_descending: bool,
    folded: HashSet<String>,
    rows: Vec<Item>,
    /// The list `layout` worked out, waiting for the model to announce the reset
    /// ([`SearchWindow::commit`]).
    staged: Option<Vec<Item>>,
    matched: Vec<Pair>,
    counts: HashMap<String, i64>,
    profile_count: i64,
    result_count: i64,
    did_you_mean: String,
    hints: Vec<Hint>,
    nothing_text: String,
    suggestions: Vec<String>,
    status_text: String,
    unreadable: Vec<(String, String)>,
    query_error: String,
    listening: bool,
    heard: String,
    listen_error: String,
    osc_hooked: bool,
}

impl Default for SearchWindow {
    fn default() -> Self {
        SearchWindow {
            text: String::new(),
            case: false,
            word: false,
            regex: false,
            look_in: "all".into(),
            filters_on: BTreeSet::new(),
            suggestions_on: false,
            detail_open: true,
            recent: Vec::new(),
            sort_column: String::new(),
            sort_descending: false,
            folded: HashSet::new(),
            rows: Vec::new(),
            staged: None,
            matched: Vec::new(),
            counts: HashMap::new(),
            profile_count: 0,
            result_count: 0,
            did_you_mean: String::new(),
            hints: Vec::new(),
            nothing_text: String::new(),
            suggestions: Vec::new(),
            status_text: String::new(),
            unreadable: Vec::new(),
            query_error: String::new(),
            listening: false,
            heard: String::new(),
            listen_error: String::new(),
            osc_hooked: false,
        }
    }
}

impl SearchWindow {
    /// `__init__` up to the index: loads the remembered state (the caller then follows the
    /// index and calls [`SearchWindow::run`]).
    pub fn new(be: &dyn SearchBackend) -> SearchWindow {
        let mut window = SearchWindow::default();
        window.load_state(&be.load_state());
        window
    }

    // ---- remembered state

    /// `_load_state`.
    pub fn load_state(&mut self, state: &Value) {
        let get = |name: &str| state.get(name);
        self.text = get("text")
            .filter(|v| truthy(v))
            .map(py_str)
            .unwrap_or_default();
        self.case = get("matchCase").is_some_and(truthy);
        self.word = get("wholeWord").is_some_and(truthy);
        self.regex = get("regex").is_some_and(truthy);
        let look_in = get("lookIn").map_or_else(|| "all".to_owned(), py_str);
        self.look_in = if LOOK_IN.contains(&look_in.as_str()) {
            look_in
        } else {
            "all".into()
        };
        self.filters_on = get("filters")
            .and_then(Value::as_array)
            .map(|names| {
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|n| is_kind_filter(n))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        self.suggestions_on = get("suggestionsOn").is_some_and(truthy);
        self.detail_open = get("detailOpen").is_none_or(truthy);
        self.recent = get("recent")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter(|t| truthy(t))
                    .map(py_str)
                    .take(RECENT_MAX)
                    .collect()
            })
            .unwrap_or_default();
    }

    /// `_save_state`'s value.
    pub fn state_value(&self) -> Value {
        json!({
            "text": self.text,
            "matchCase": self.case,
            "wholeWord": self.word,
            "regex": self.regex,
            "lookIn": self.look_in,
            "filters": self.filters_on.iter().collect::<Vec<_>>(),
            "suggestionsOn": self.suggestions_on,
            "detailOpen": self.detail_open,
            "recent": self.recent,
        })
    }

    fn save_state(&self, be: &dyn SearchBackend) {
        be.save_state(&self.state_value());
    }

    // ---- properties

    /// Puts the list the last call worked out in place (the model brackets this with
    /// `beginResetModel` / `endResetModel`); false when there was none.
    pub fn commit(&mut self) -> bool {
        match self.staged.take() {
            Some(rows) => {
                self.rows = rows;
                true
            }
            None => false,
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn result_count(&self) -> i64 {
        self.result_count
    }

    pub fn profile_count(&self) -> i64 {
        self.profile_count
    }

    pub fn did_you_mean(&self) -> &str {
        &self.did_you_mean
    }

    pub fn nothing_found_hints(&self) -> &[Hint] {
        &self.hints
    }

    pub fn nothing_found_text(&self) -> &str {
        &self.nothing_text
    }

    pub fn query_error(&self) -> &str {
        &self.query_error
    }

    pub fn status_text(&self) -> &str {
        &self.status_text
    }

    /// `unreadable`: (path, reason) of profiles the index couldn't read.
    pub fn unreadable(&self) -> &[(String, String)] {
        &self.unreadable
    }

    pub fn suggestions(&self) -> &[String] {
        &self.suggestions
    }

    pub fn listening(&self) -> bool {
        self.listening
    }

    pub fn heard_text(&self) -> &str {
        &self.heard
    }

    pub fn listen_error(&self) -> &str {
        &self.listen_error
    }

    /// `filters`: `[{name, label, group "show", on, count}]`.
    pub fn filters(&self) -> Value {
        Value::Array(
            KIND_FILTERS
                .iter()
                .map(|(name, label)| {
                    json!({
                        "name": name,
                        "label": label,
                        "group": "show",
                        "on": self.filters_on.contains(*name),
                        "count": self.counts.get(*name).copied().unwrap_or(0),
                    })
                })
                .collect(),
        )
    }

    /// `prefixes`: `[{name, description}]` (the ? popup).
    pub fn prefixes() -> Value {
        Value::Array(
            search_query::PREFIXES
                .iter()
                .map(|(name, _, description)| json!({"name": name, "description": description}))
                .collect(),
        )
    }

    /// The row's roles as a map (`get`, `_plain`); empty for a row that isn't there.
    pub fn plain(&self, row: i64) -> Map<String, Value> {
        self.item(row).map(Item::plain).unwrap_or_default()
    }

    /// `data`: one role of one row.
    pub fn data(&self, row: usize, role: i32) -> Option<Value> {
        let name = ROLES.get(usize::try_from(role - USER_ROLE - 1).ok()?)?;
        self.rows.get(row)?.role(name)
    }

    pub fn item(&self, row: i64) -> Option<&Item> {
        usize::try_from(row).ok().and_then(|i| self.rows.get(i))
    }

    fn found(&self, row: i64) -> Option<Arc<WindowRow>> {
        self.item(row)?.result_row().cloned()
    }

    /// `_editable`: the row's `SearchRow` when it is an action of the open profile.
    fn editable(&self, row: i64) -> Option<Arc<WindowRow>> {
        self.found(row)
            .filter(|f| f.source == "open" && !f.action_tag.is_empty())
    }

    // ---- query properties

    /// `text = value`: the model then starts both timers.
    pub fn set_text(&mut self, be: &dyn SearchBackend, value: &str) -> Changes {
        if value == self.text {
            return Changes::default();
        }
        self.text = value.to_owned();
        let mut changes = Changes {
            text: true,
            debounce: Arm::Start,
            recent_timer: Arm::Start,
            ..Changes::default()
        };
        changes.suggestions = self.update_suggestions(be);
        changes
    }

    /// matchCase (0), wholeWord (1) and regex (2): `_toggle`.
    pub fn set_toggle(&mut self, be: &dyn SearchBackend, which: usize, value: bool) -> Changes {
        let field = match which {
            0 => &mut self.case,
            1 => &mut self.word,
            _ => &mut self.regex,
        };
        if value == *field {
            return Changes::default();
        }
        *field = value;
        let mut changes = Changes {
            toggles: true,
            ..Changes::default()
        };
        changes.merge(self.changed(be));
        changes
    }

    pub fn set_suggestions_on(&mut self, be: &dyn SearchBackend, value: bool) -> Changes {
        if value == self.suggestions_on {
            return Changes::default();
        }
        self.suggestions_on = value;
        let changes = Changes {
            toggles: true,
            suggestions: self.update_suggestions(be),
            ..Changes::default()
        };
        self.save_state(be);
        changes
    }

    /// `lookIn = value` (an unknown name or the same one does nothing).
    pub fn set_look_in(&mut self, be: &dyn SearchBackend, value: &str) -> Changes {
        if !LOOK_IN.contains(&value) || value == self.look_in {
            return Changes::default();
        }
        self.look_in = value.to_owned();
        let mut changes = Changes {
            look_in: true,
            ..Changes::default()
        };
        changes.merge(self.changed(be));
        changes
    }

    pub fn set_detail_open(&mut self, be: &dyn SearchBackend, value: bool) -> Changes {
        if value == self.detail_open {
            return Changes::default();
        }
        self.detail_open = value;
        self.save_state(be);
        Changes {
            detail_open: true,
            ..Changes::default()
        }
    }

    /// `_changed`: a toggle, scope or filter changed: search now and remember it.
    fn changed(&mut self, be: &dyn SearchBackend) -> Changes {
        let mut changes = Changes {
            debounce: Arm::Stop,
            ..Changes::default()
        };
        changes.merge(self.run(be));
        self.save_state(be);
        changes
    }

    /// `setFilter`.
    pub fn set_filter(&mut self, be: &dyn SearchBackend, name: &str, on: bool) -> Changes {
        if !is_kind_filter(name) || on == self.filters_on.contains(name) {
            return Changes::default();
        }
        if on {
            self.filters_on.insert(name.to_owned());
        } else {
            self.filters_on.remove(name);
        }
        self.changed(be)
    }

    /// `clearFilters`.
    pub fn clear_filters(&mut self, be: &dyn SearchBackend) -> Changes {
        if self.filters_on.is_empty() {
            return Changes::default();
        }
        self.filters_on.clear();
        self.changed(be)
    }

    // ---- the search

    /// `search`: search now (no debounce).
    pub fn search(&mut self, be: &dyn SearchBackend) -> Changes {
        let mut changes = Changes {
            debounce: Arm::Stop,
            ..Changes::default()
        };
        changes.merge(self.run(be));
        changes
    }

    /// `_in_scope`.
    fn in_scope(&self, rows: &[Arc<WindowRow>]) -> Vec<Arc<WindowRow>> {
        match self.look_in.as_str() {
            "this" => rows
                .iter()
                .filter(|r| r.source == "open")
                .cloned()
                .collect(),
            "library" => rows
                .iter()
                .filter(|r| r.source == "library")
                .cloned()
                .collect(),
            _ => {
                // The open profile stands for its file (its unsaved changes count).
                let open: HashSet<&str> = rows
                    .iter()
                    .filter(|r| r.source == "open")
                    .map(|r| r.source_path.as_str())
                    .collect();
                rows.iter()
                    .filter(|r| !(r.source == "profile" && open.contains(r.source_path.as_str())))
                    .cloned()
                    .collect()
            }
        }
    }

    /// `_passes`.
    fn passes(&self, row: &WindowRow) -> bool {
        let kinds: Vec<&String> = self
            .filters_on
            .iter()
            .filter(|n| is_kind_filter(n))
            .collect();
        kinds.is_empty() || kinds.iter().any(|k| row.kinds.contains(k))
    }

    /// `_run`: match the in-scope rows, count the kinds, then lay the results out.
    pub fn run(&mut self, be: &dyn SearchBackend) -> Changes {
        let rows = self.in_scope(&be.rows());
        let text = py_strip(&self.text).to_owned();
        let mut matched: Vec<Pair> = Vec::new();
        // Python's `parse` gives a bad pattern as `Query.error` and never raises, so
        // `_query_error` stays empty (every row then fails to match).
        self.query_error = String::new();
        if !text.is_empty() {
            let query = search_query::parse(&text, self.case, self.word, self.regex);
            for row in &rows {
                if let Some(found) = search_query::match_one(row.as_ref(), &query, be.labels()) {
                    matched.push((row.clone(), Some(found)));
                }
            }
        } else if !self.filters_on.is_empty() {
            matched = rows.iter().map(|r| (r.clone(), None)).collect();
        }
        let mut counts: HashMap<String, i64> = HashMap::new();
        for (row, _) in &matched {
            for (name, _) in KIND_FILTERS {
                if row.kinds.iter().any(|k| k == name) {
                    *counts.entry(name.to_owned()).or_insert(0) += 1;
                }
            }
        }
        self.counts = counts;
        self.matched = matched
            .into_iter()
            .filter(|(row, _)| self.passes(row))
            .collect();
        self.result_count = self.matched.len() as i64;
        self.profile_count = self
            .matched
            .iter()
            .map(|(r, _)| (r.source.as_str(), r.source_path.as_str()))
            .collect::<HashSet<_>>()
            .len() as i64;
        self.nothing_found(&text, &rows);
        let status = self.update_status(be);
        self.layout();
        Changes {
            results: true,
            reset: true,
            status,
            ..Changes::default()
        }
    }

    /// `_vocabulary`: every name the rows hold, sorted by `casefold`.
    fn vocabulary(rows: &[Arc<WindowRow>]) -> Vec<String> {
        let mut words: BTreeSet<String> = BTreeSet::new();
        for row in rows {
            for value in [
                &row.custom_name,
                &row.input_label,
                &row.action_name,
                &row.device_name,
                &row.mode,
                &row.source_name,
            ]
            .into_iter()
            .chain(row.targets.iter())
            {
                if !value.is_empty() {
                    words.insert(value.clone());
                }
            }
        }
        let mut words: Vec<String> = words.into_iter().collect();
        // Python's sort is stable over a set (hash order for equal keys); here equal keys
        // stay in text order.
        words.sort_by_cached_key(|w| casefold(w));
        words
    }

    /// `_nothing_found`.
    fn nothing_found(&mut self, text: &str, rows: &[Arc<WindowRow>]) {
        self.did_you_mean = String::new();
        self.hints = Vec::new();
        self.nothing_text = String::new();
        if text.is_empty() || !self.matched.is_empty() {
            return;
        }
        let where_ = look_in_label(&self.look_in).unwrap_or("All profiles");
        let asked = search_tags::split(text);
        self.nothing_text = format!("Nothing found for '{}' in {where_}.", asked.shown());
        let typed = py_strip(&asked.text);
        if !self.regex && !typed.is_empty() {
            self.did_you_mean =
                search_query::did_you_mean(typed, &Self::vocabulary(rows)).unwrap_or_default();
        }
        let mut hints = Vec::new();
        if !self.did_you_mean.is_empty() {
            hints.push(Hint {
                text: format!("Did you mean {}?", self.did_you_mean),
                action: format!("text:{}", self.did_you_mean),
            });
        }
        if self.look_in != "all" {
            hints.push(Hint {
                text: "Search all profiles".into(),
                action: "lookIn:all".into(),
            });
        }
        if !self.filters_on.is_empty() {
            hints.push(Hint {
                text: "Clear filters".into(),
                action: "filters:clear".into(),
            });
        }
        for (on, field, label) in [
            (self.case, "_case", "Match case"),
            (self.word, "_word", "Whole word"),
            (self.regex, "_regex", "Regular expression"),
        ] {
            if on {
                hints.push(Hint {
                    text: format!("Turn off {label}"),
                    action: format!("off:{field}"),
                });
            }
        }
        self.hints = hints;
    }

    /// `applyHint`: do a nothing-found hint's action.
    pub fn apply_hint(&mut self, be: &dyn SearchBackend, action: &str) -> Changes {
        let (kind, value) = action.split_once(':').unwrap_or((action, ""));
        match kind {
            // The typed text changes; the tags stay.
            "text" => {
                let tags = search_tags::split(&self.text).tags;
                self.search_for(be, &search_tags::join(&tags, value))
            }
            "lookIn" => self.set_look_in(be, value),
            "filters" => self.clear_filters(be),
            "off" if matches!(value, "_case" | "_word" | "_regex") => {
                match value {
                    "_case" => self.case = false,
                    "_word" => self.word = false,
                    _ => self.regex = false,
                }
                let mut changes = Changes {
                    toggles: true,
                    ..Changes::default()
                };
                changes.merge(self.changed(be));
                changes
            }
            _ => Changes::default(),
        }
    }

    /// `_update_status`: true when the status text or the unreadable list changed.
    fn update_status(&mut self, be: &dyn SearchBackend) -> bool {
        let status = be.status().unwrap_or_else(IndexStatus::building);
        let bad = status.unreadable;
        let text = if status.state == "building" {
            format!(
                "Indexing {} of {} profiles\u{2026}",
                status.done, status.total
            )
        } else {
            let (uses, profiles) = (self.result_count, self.profile_count);
            format!(
                "{uses} {} in {profiles} {}",
                if uses == 1 { "use" } else { "uses" },
                if profiles == 1 { "profile" } else { "profiles" }
            )
        };
        let text = match bad.len() {
            0 => text,
            1 => format!("{text} \u{b7} 1 couldn't be read"),
            n => format!("{text} \u{b7} {n} couldn't be read"),
        };
        if text != self.status_text || bad != self.unreadable {
            self.status_text = text;
            self.unreadable = bad;
            return true;
        }
        false
    }

    // ---- layout: profile -> device -> results

    /// `_layout`: the flat list from the matches, the sort and the folds.
    fn layout(&mut self) {
        fn order(source: &str) -> i32 {
            match source {
                "open" => 0,
                "profile" => 1,
                "library" => 2,
                _ => 3,
            }
        }
        // Profiles and their devices in the order first met (Python's dicts).
        let mut profiles: Vec<ProfileGroup> = Vec::new();
        for pair in &self.matched {
            let row = &pair.0;
            let pkey = (row.source.clone(), row.source_path.clone());
            let at = match profiles.iter().position(|p| p.0 == pkey) {
                Some(at) => at,
                None => {
                    profiles.push((pkey, row.clone(), Vec::new()));
                    profiles.len() - 1
                }
            };
            // The last row met names the profile.
            profiles[at].1 = row.clone();
            let dkey = (row.device_guid.clone(), row.device_name.clone());
            let devices = &mut profiles[at].2;
            match devices.iter().position(|d| d.0 == dkey) {
                Some(d) => devices[d].1.push(pair.clone()),
                None => devices.push((dkey, vec![pair.clone()])),
            }
        }
        profiles.sort_by_cached_key(|p| (order(&p.0 .0), casefold(&p.1.source_name)));
        let mut flat: Vec<Item> = Vec::new();
        for (pkey, first, mut devices) in profiles {
            let pkey_text = format!("{}|{}", pkey.0, pkey.1);
            let mut title = first.source_name.clone();
            if first.source == "open" {
                title = format!("{title} (open)");
            }
            let total: usize = devices.iter().map(|d| d.1.len()).sum();
            let lit = title_spans(devices.iter().flat_map(|d| &d.1), "source_name");
            flat.push(self.header("profile", title, &pkey_text, 0, total as i64, lit));
            if self.folded.contains(&pkey_text) {
                continue;
            }
            devices.sort_by_cached_key(|d| casefold(&d.0 .1));
            for (device_key, mut pairs) in devices {
                let dkey = format!("{pkey_text}|{}", device_key.0);
                if is_sort_column(&self.sort_column) {
                    pairs.sort_by_cached_key(|p| sort_text(&p.0, &self.sort_column));
                } else {
                    pairs.sort_by(|a, b| {
                        let (a, b) = (-score_of(&a.1), -score_of(&b.1));
                        a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
                    });
                }
                if self.sort_descending && !self.sort_column.is_empty() {
                    pairs.reverse();
                }
                flat.push(self.header(
                    "device",
                    device_key.1.clone(),
                    &dkey,
                    1,
                    pairs.len() as i64,
                    title_spans(pairs.iter(), "device_name"),
                ));
                if self.folded.contains(&dkey) {
                    continue;
                }
                for (row, found) in pairs {
                    flat.push(Item::Result {
                        key: dkey.clone(),
                        highlights: found.as_ref().map_or_else(|| json!({}), spans_value),
                        score: score_of(&found),
                        row,
                    });
                }
            }
        }
        self.staged = Some(flat);
    }

    fn header(
        &self,
        kind: &'static str,
        title: String,
        key: &str,
        depth: i64,
        count: i64,
        highlights: Value,
    ) -> Item {
        Item::Header {
            kind,
            title,
            count,
            folded: self.folded.contains(key),
            key: key.to_owned(),
            depth,
            highlights,
        }
    }

    /// `setSort`: `column` is "input", "mode" or "action" ("" = best match first);
    /// `descending` is Qt's DescendingOrder (1) or "desc".
    pub fn set_sort(&mut self, column: &str, descending: bool) -> Changes {
        self.sort_column = if is_sort_column(column) {
            column.to_owned()
        } else {
            String::new()
        };
        self.sort_descending = descending;
        self.layout();
        Changes {
            results: true,
            reset: true,
            ..Changes::default()
        }
    }

    /// `toggleFold`.
    pub fn toggle_fold(&mut self, row: i64) -> Changes {
        let Some(Item::Header { key, .. }) = self.item(row) else {
            return Changes::default();
        };
        let key = key.clone();
        if !self.folded.remove(&key) {
            self.folded.insert(key);
        }
        self.layout();
        Changes {
            results: true,
            reset: true,
            ..Changes::default()
        }
    }

    /// `foldAll`.
    pub fn fold_all(&mut self, folded: bool) -> Changes {
        self.folded = if folded {
            self.matched
                .iter()
                .map(|(r, _)| format!("{}|{}", r.source, r.source_path))
                .collect()
        } else {
            HashSet::new()
        };
        self.layout();
        Changes {
            results: true,
            reset: true,
            ..Changes::default()
        }
    }

    // ---- the detail pane

    /// `detail`: the row's fields, its binding text, the mode chain, its notes.
    pub fn detail(&self, be: &dyn SearchBackend, row: i64) -> Map<String, Value> {
        let Some(found) = self.found(row) else {
            return Map::new();
        };
        let mut info = self.plain(row);
        let mut lines = vec![found.text.clone()];
        lines.extend(found.targets.iter().map(|t| format!("\u{2192} {t}")));
        info.insert("bindingText".into(), json!(lines.join("\n")));
        info.insert("modeChain".into(), json!(Self::mode_chain(be, &found)));
        info.insert("notes".into(), json!(found.notes));
        info.insert("inheritedFrom".into(), json!(found.inherited_from));
        info
    }

    /// `_mode_chain`: the row's mode and the modes it inherits from (open profile only).
    fn mode_chain(be: &dyn SearchBackend, row: &WindowRow) -> Vec<String> {
        let mut chain = vec![row.mode.clone()];
        if row.source == "open" {
            chain.extend(be.parent_modes(&row.mode));
        }
        chain
    }

    /// `copyText`: a result as one line of text, also put on the clipboard.
    pub fn copy_text(&self, be: &dyn SearchBackend, row: i64) -> String {
        let Some(found) = self.found(row) else {
            return String::new();
        };
        let mut name = found.input_label.clone();
        if !found.custom_name.is_empty() {
            name = format!("{} ({})", found.custom_name, found.input_label);
        }
        let mut mode = found.mode.clone();
        if !found.inherited_from.is_empty() {
            mode = format!("{mode} (Inherited from {})", found.inherited_from);
        }
        let parts: Vec<&str> = [
            found.source_name.as_str(),
            found.device_name.as_str(),
            mode.as_str(),
            name.as_str(),
        ]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
        let mut line = parts.join(" \u{203a} ");
        if !found.text.is_empty() {
            line.push_str(&format!(": {}", found.text));
        }
        if !found.targets.is_empty() {
            line.push_str(&format!(" \u{2192} {}", found.targets.join(", ")));
        }
        let notes: Vec<&str> = found
            .notes
            .iter()
            .map(String::as_str)
            .filter(|n| !n.is_empty())
            .collect();
        if !notes.is_empty() {
            line.push_str(&format!(" \u{b7} Notes: {}", notes.join("; ")));
        }
        be.set_clipboard(&line);
        line
    }

    /// `searchForTarget`: search for every use of the row's first target.
    pub fn search_for_target(&mut self, be: &dyn SearchBackend, row: i64) -> Changes {
        let Some(found) = self.found(row) else {
            return Changes::default();
        };
        let text = target_text(&found, 0, be.labels());
        if text.is_empty() {
            return Changes::default();
        }
        self.search_for(be, &text)
    }

    // ---- fixing a binding (01 S195)

    /// `fixes`: `{remove, changeTarget}`.
    pub fn fixes(&self, row: i64) -> Value {
        let found = self.editable(row);
        json!({
            "remove": found.is_some(),
            "changeTarget": found.is_some_and(|f| f.action_tag == VJOY_TAG),
        })
    }

    /// `removeQuestion`: Remove binding...'s question ("" for a row that can't be removed).
    pub fn remove_question(&self, be: &dyn SearchBackend, row: i64) -> String {
        match self.editable(row) {
            Some(found) => format!("Remove {}?", be.describe(&found)),
            None => String::new(),
        }
    }

    /// `removeBinding`: (done, signals, the box to show when refused).
    pub fn remove_binding(
        &mut self,
        be: &dyn SearchBackend,
        row: i64,
    ) -> (bool, Changes, Option<Refused>) {
        let Some(found) = self.editable(row) else {
            return (false, Changes::default(), None);
        };
        let result = be.remove_binding(&found);
        self.edited(be, result)
    }

    /// `changeTargetOf`: `{vjoyId, inputType, inputId}` of the row's vJoy target (`{}` when
    /// it has none).
    pub fn change_target_of(&self, row: i64) -> Value {
        let Some(found) = self.editable(row) else {
            return json!({});
        };
        if found.action_tag != VJOY_TAG {
            return json!({});
        }
        for key in &found.target_keys {
            if key.len() == 4 && key[0].as_str() == Some("vjoy") {
                let Some(kind) = key[2].as_i64().and_then(input_type_name) else {
                    continue;
                };
                return json!({
                    "vjoyId": key[1].as_i64().unwrap_or(0),
                    "inputType": kind,
                    "inputId": key[3].as_i64().unwrap_or(0),
                });
            }
        }
        json!({})
    }

    /// `changeTarget`.
    pub fn change_target(
        &mut self,
        be: &dyn SearchBackend,
        row: i64,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> (bool, Changes, Option<Refused>) {
        let Some(found) = self.editable(row) else {
            return (false, Changes::default(), None);
        };
        if found.action_tag != VJOY_TAG || vjoy_id <= 0 {
            return (false, Changes::default(), None);
        }
        let result = be.change_vjoy_target(&found, vjoy_id, kind, control);
        self.edited(be, result)
    }

    /// `_edited`: after an edit, show the results again; a failure says why.
    fn edited(
        &mut self,
        be: &dyn SearchBackend,
        result: Result<(), EditFailure>,
    ) -> (bool, Changes, Option<Refused>) {
        match result {
            Ok(()) => (true, self.refresh_now(be), None),
            Err(why) => (false, Changes::default(), Some(refused(why))),
        }
    }

    /// `_refresh_now`: index the open profile again and search (results and counts).
    fn refresh_now(&mut self, be: &dyn SearchBackend) -> Changes {
        be.rebuild_open();
        let mut changes = Changes {
            rebuild_timer: Arm::Stop,
            undo: true,
            ..Changes::default()
        };
        changes.merge(self.run(be));
        changes
    }

    /// The index changed (`_on_index_changed`): search again; a save or another profile ends
    /// Undo.
    pub fn on_index_changed(&mut self, be: &dyn SearchBackend) -> Changes {
        let mut changes = self.run(be);
        changes.undo = true;
        changes
    }

    /// `undo`: (done, signals, the box to show when refused).
    pub fn undo(&mut self, be: &dyn SearchBackend) -> (bool, Changes, Option<Refused>) {
        match be.undo() {
            UndoOutcome::Done => (true, self.refresh_now(be), None),
            UndoOutcome::Nothing { ended } => (
                false,
                Changes {
                    undo: ended,
                    ..Changes::default()
                },
                None,
            ),
            UndoOutcome::Refused(why) => (
                false,
                Changes {
                    undo: true,
                    ..Changes::default()
                },
                Some(refused(why)),
            ),
        }
    }

    /// `openMessage`: why Open can't go to the row's page ("" when it can): its device isn't
    /// plugged in and has no module here.
    pub fn open_message(&self, be: &dyn SearchBackend, row: i64) -> String {
        let Some(found) = self.found(row) else {
            return String::new();
        };
        if found.source == "library" || be.can_open(&found) {
            return String::new();
        }
        let mut name = found.device_name.clone();
        if let Some(given) = be.device_name(&found.device_guid) {
            if !given.is_empty() {
                name = given;
            }
        }
        format!(
            "{name} isn't plugged in, so its page can't open. Use Remove binding\u{2026} or \
             Change target\u{2026} here, or plug it in."
        )
    }

    // ---- Recent and suggestions

    /// `searchFor`: fill the box and search now (Find uses..., Listen, a hint, Recent).
    pub fn search_for(&mut self, be: &dyn SearchBackend, text: &str) -> Changes {
        let mut changes = Changes::default();
        if text != self.text {
            self.text = text.to_owned();
            changes.text = true;
        }
        changes.suggestions = self.update_suggestions(be);
        changes.merge(self.search(be));
        changes.merge(self.add_recent(be));
        changes
    }

    /// `_add_recent`: (the recent timer stops).
    pub fn add_recent(&mut self, be: &dyn SearchBackend) -> Changes {
        let mut changes = Changes {
            recent_timer: Arm::Stop,
            ..Changes::default()
        };
        let text = py_strip(&self.text).to_owned();
        if text.is_empty() {
            self.save_state(be);
            return changes;
        }
        let mut recent: Vec<String> = self
            .recent
            .iter()
            .filter(|t| **t != text)
            .cloned()
            .collect();
        // Typing on from the last search replaces it.
        if recent
            .first()
            .is_some_and(|first| text.starts_with(first.as_str()))
        {
            recent.remove(0);
        }
        recent.insert(0, text);
        recent.truncate(RECENT_MAX);
        self.recent = recent;
        changes.recent = true;
        self.save_state(be);
        changes
    }

    /// `clearRecent`.
    pub fn clear_recent(&mut self, be: &dyn SearchBackend) -> Changes {
        self.recent = Vec::new();
        self.save_state(be);
        Changes {
            recent: true,
            ..Changes::default()
        }
    }

    /// `_update_suggestions`: true when the list changed.
    fn update_suggestions(&mut self, be: &dyn SearchBackend) -> bool {
        // Names for the text being typed; a recent search with tags is no name.
        let typed = search_tags::split(&self.text).text;
        let found: Vec<String> = if self.suggestions_on && !py_strip(&typed).is_empty() {
            let recent: Vec<String> = self
                .recent
                .iter()
                .filter(|t| !t.contains(search_tags::TAG_END))
                .cloned()
                .collect();
            search_query::suggestions(&typed, &Self::vocabulary(&be.rows()), &recent, 8)
        } else {
            Vec::new()
        };
        if found != self.suggestions {
            self.suggestions = found;
            return true;
        }
        false
    }

    // ---- Listen

    /// `listen`: wait for a stick control, a key or an OSC message; the first one fills the
    /// box. `osc_listening` is whether the OSC runtime says it is listening.
    pub fn listen(&mut self, osc_listening: bool) -> (ListenStart, Changes) {
        if self.listening {
            return (
                ListenStart {
                    started: false,
                    hook_osc: false,
                },
                Changes::default(),
            );
        }
        self.listening = true;
        self.heard = String::new();
        self.listen_error = String::new();
        if osc_listening {
            self.osc_hooked = true;
        } else {
            self.listen_error =
                "OSC isn't listening, because Listen for OSC messages is off".into();
        }
        (
            ListenStart {
                started: true,
                hook_osc: osc_listening,
            },
            Changes {
                listen: true,
                ..Changes::default()
            },
        )
    }

    /// `stopListen`: (whether the OSC hook is to be unhooked, signals).
    pub fn stop_listen(&mut self) -> (bool, Changes) {
        if !self.listening {
            return (false, Changes::default());
        }
        self.listening = false;
        let unhook = std::mem::replace(&mut self.osc_hooked, false);
        (
            unhook,
            Changes {
                listen: true,
                ..Changes::default()
            },
        )
    }

    /// `_heard_it`: stops listening, says what was heard and searches for it. The first
    /// value is whether to unhook OSC.
    fn heard_it(&mut self, be: &dyn SearchBackend, heard: &str, text: &str) -> (bool, Changes) {
        let (unhook, mut changes) = self.stop_listen();
        self.heard = format!("Heard: {heard}");
        changes.listen = true;
        changes.merge(self.search_for(be, text));
        (unhook, changes)
    }

    /// `_on_listened`: the listener ended with `inputs` (empty: Esc held, cancelled).
    pub fn on_listened(&mut self, be: &dyn SearchBackend, inputs: &[Heard]) -> (bool, Changes) {
        if !self.listening {
            return (false, Changes::default());
        }
        let Some(first) = inputs.first() else {
            return self.stop_listen();
        };
        let (heard, text) = heard_text(first.is_key, &first.label, &first.device);
        self.heard_it(be, &heard, &text)
    }

    /// `_on_osc`.
    pub fn on_osc(&mut self, be: &dyn SearchBackend, address: &str) -> (bool, Changes) {
        if self.listening && !address.is_empty() {
            return self.heard_it(
                be,
                &format!("OSC {address}"),
                &format!("osc:{}", quoted(address)),
            );
        }
        (false, Changes::default())
    }
}

/// A heading's highlights: where the search matched the profile's or device's name.
fn title_spans<'a>(pairs: impl IntoIterator<Item = &'a Pair>, field: &str) -> Value {
    let lit = pairs
        .into_iter()
        .filter_map(|(_, found)| found.as_ref())
        .find_map(|m| m.spans.iter().find(|(f, _)| f == field));
    match lit {
        Some((_, spans)) => {
            json!({"title": spans.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>()})
        }
        None => json!({}),
    }
}

fn score_of(found: &Option<Match>) -> f64 {
    found.as_ref().map_or(0.0, |m| m.score)
}

/// `_refused`: an edit or Undo that can't be made; the box says why (01 S195). The log line
/// (a warning with the traceback) is the Python backend's, which has the exception.
pub fn refused(why: EditFailure) -> Refused {
    let text = match why {
        Some(text) if !text.is_empty() => text,
        _ => REFUSED_GENERIC.to_owned(),
    };
    Refused {
        title: REFUSED_TITLE,
        text,
    }
}

#[cfg(test)]
mod tests;
