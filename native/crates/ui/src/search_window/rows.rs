// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's rows: one result row's facts ([`WindowRow`]), the quick-filter and
//! target search texts, and the flat list's items (headers and results).

use std::sync::Arc;

use gremlin_core::search_query::{self, Labels, Match, QueryRow, TargetKey};
use serde_json::{json, Map, Value};

use super::{py_str, quoted, ROLES, ROW_FIELDS};

/// One result row's facts: every field of `SearchRow` the window shows (the health
/// fields are Health's, 01 S196). `input_id` and `target_keys` keep the JSON shape the QML side
/// gives them (a key as `[scan, extended]`, a target as a list).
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
    /// Sorted, as the old program wrote a frozenset.
    pub kinds: Vec<String>,
    pub notes: Vec<String>,
    pub inherited_from: String,
    /// Which row of the backend's snapshot this is (-1 when it has none): the
    /// backend finds the program's own row again for an edit.
    pub handle: i64,
    /// Health's "in <mode>" row of a mode's parts no binding reaches (04 S111, L25 a): no
    /// binding of the index, so no snapshot row.
    pub mode_line: bool,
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
    /// A row from the JSON of `SearchRow` (tuples as lists, the kinds as a list).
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
            mode_line: false,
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

/// "inherited" for a binding seen from a child mode.
pub fn tags(row: &WindowRow) -> Vec<String> {
    let mut tags = Vec::new();
    if !row.inherited_from.is_empty() {
        tags.push("inherited".to_owned());
    }
    tags
}

/// A Match's highlight spans per field as `{qmlField: [[start, end], ...]}`.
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
    /// The row's roles as a map.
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
