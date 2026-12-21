// SPDX-License-Identifier: GPL-3.0-only

//! The index's row (`SearchRow`) and its fields as the query reads them.

use super::*;

/// One action of one binding, where it is and what it uses (`SearchRow`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchRow {
    /// "profile" | "open" | "library"
    pub source: String,
    pub source_name: String,
    pub source_path: String,
    pub device_guid: String,
    pub device_name: String,
    pub mode: String,
    pub input_type: i64,
    pub input_id: IdKey,
    /// The system's name for the input.
    pub input_label: String,
    /// The user's name for the input.
    pub custom_name: String,
    pub action_tag: String,
    pub action_name: String,
    /// The binding's text.
    pub text: String,
    /// Display text of each target.
    pub targets: Vec<String>,
    pub target_keys: Vec<Target>,
    pub role: String,
    pub binding_index: usize,
    pub path: Vec<String>,
    /// Quick-filter kinds, sorted (Python's frozenset).
    pub kinds: Vec<String>,
    /// User-entered text of the action (`search_texts()`).
    pub notes: Vec<String>,
    /// The mode the binding is defined in, when this row is that binding seen from a child
    /// mode that inherits it ("" for the binding's own mode).
    pub inherited_from: String,
    /// What the action declared it uses; Health reads them.
    pub references: Vec<Reference>,
    /// The program or profile the action waits to have linked (05 S184); Health reads it.
    pub unlinked: Option<Unlinked>,
    /// The program command the binding is linked to: the binding root's `plugin-command`
    /// property (15 S10, S24). Neutral data: the index never reads a game's meaning. Not in
    /// [`SearchRow::to_value`] (Python has no such field).
    pub link: Option<Link>,
    /// The device's USB vendor and product id, when the program knew them as the rows were
    /// made (the device was plugged in); `None` otherwise. Not in `to_value`.
    pub vid_pid: Option<(u16, u16)>,
    /// When the place the row came from last changed (file modified time, milliseconds since
    /// 1970); `None` when it has no file or the time is unknown. Not in `to_value`.
    pub stamp_ms: Option<u64>,
    /// `target_keys` as the query reads them (JSON tuples).
    pub(super) key_values: Vec<TargetKey>,
}

impl SearchRow {
    /// The row as JSON, field for field in Python's order (the golden files' form).
    pub fn to_value(&self) -> Value {
        json!({
            "source": self.source,
            "source_name": self.source_name,
            "source_path": self.source_path,
            "device_guid": self.device_guid,
            "device_name": self.device_name,
            "mode": self.mode,
            "input_type": self.input_type,
            "input_id": self.input_id.to_value(),
            "input_label": self.input_label,
            "custom_name": self.custom_name,
            "action_tag": self.action_tag,
            "action_name": self.action_name,
            "text": self.text,
            "targets": self.targets,
            "target_keys": self.key_values,
            "role": self.role,
            "binding_index": self.binding_index,
            "path": self.path,
            "kinds": self.kinds,
            "notes": self.notes,
            "inherited_from": self.inherited_from,
            "references": self.references.iter().map(|r| json!({
                "role": r.role,
                "target": r.target.to_value(),
                "text": r.text,
                "not_found": r.not_found,
                "where": r.where_,
                "why": r.why,
            })).collect::<Vec<_>>(),
        })
    }
}

impl QueryRow for SearchRow {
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
        &self.key_values
    }
    fn kinds(&self) -> &[String] {
        &self.kinds
    }
}
