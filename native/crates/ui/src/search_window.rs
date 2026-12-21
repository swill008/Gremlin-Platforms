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
//! a `SearchRow`). What stays with the program
//! comes through [`SearchBackend`]: the rows and the index status, the remembered state, the
//! clipboard, device facts (plugged in, device name, the open profile's mode chain), the
//! binding edits with their Undo records (`gremlin.binding_edit`) and Listen's listeners.
//! A change to the model is returned as [`Changes`]: which signals to emit, whether the list
//! reset, and how to arm the two timers (the model owns the timers, as Python's `QTimer`s).

use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::Value;

mod changes;
mod detail;
mod edits;
mod layout;
mod listen;
mod program;
mod properties;
mod recent;
mod rows;
mod search;

pub use self::changes::{Arm, Changes, Hint};
pub use self::edits::{refused, Refused};
use self::layout::Pair;
pub use self::listen::{heard_text, Heard, ListenStart};
pub use self::program::{
    backend, set_backend, EditFailure, IndexStatus, SearchBackend, UndoOutcome,
};
pub use self::rows::{spans_value, tags, target_text, Item, WindowRow};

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
}

#[cfg(test)]
mod tests;
