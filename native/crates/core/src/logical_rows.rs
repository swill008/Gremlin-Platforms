// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device's rows as data: the
//! controls with their permanent uid, label, user name, group and hide flag, the groups and
//! the saved order, the edit rules (create, rename, regroup, place, sort, Undo's memento and
//! restore), the load of a `to_dict()` layout and the live values the Run writes.
//!
//! No lock, no notices, no file: [`crate::logical_device::LogicalDeviceRows`] holds one of
//! these behind its lock and says the changes. Each edit that the old program marked with
//! `_changed()` counts in [`LogicalRows::changes`], so the owner knows to note the edit and
//! send `logicalDeviceModified`.
//!
//! The old program's rules kept: the label lookup is an insertion-ordered dict (a rename moves
//! the label to the end); `inputs` keep the order they were made in; `_changed()` runs before
//! the checks, so an edit that raises still counts as a change; a `GremlinError` logs when made
//! (`osc_rows::RowError`); a lookup by an identifier that isn't there is the old program's
//! `KeyError`.

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::event::{HatDirection, InputType, InputValue};
use crate::osc_rows::{number_at_load, IdSource, RowError};
use crate::py_repr::value_repr;
use crate::pyfloat::python_float;
use crate::pytext::{casefold, is_space, natural_key, strip};
use crate::sync::lock;
use crate::wiring::{neutral, LogicalControl, LogicalValues};

/// What the Run's device is made of: the controls, the label lookup and each control's user
/// name and hide flag.
pub type RunParts = (
    Vec<LogicalControl>,
    HashMap<String, (InputType, u32)>,
    HashMap<(InputType, u32), (String, bool)>,
);

/// A control's type and number (`Input.Identifier`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ident {
    pub kind: InputType,
    pub id: i64,
}

impl Ident {
    pub fn new(kind: InputType, id: i64) -> Self {
        Self { kind, id }
    }

    /// The words the program shows when no control has this identifier.
    pub(crate) fn missing(self) -> RowsError {
        RowsError::Key(format!(
            "No such control: {} {}",
            self.kind.control_word(),
            self.id
        ))
    }

    /// The Run's key (control numbers are u32 there, RUST-LD-BIGID).
    fn run_key(self) -> Option<(InputType, u32)> {
        u32::try_from(self.id).ok().map(|id| (self.kind, id))
    }
}

/// How the start-up note names a control it skipped: "Axis 3" when its type and number can
/// be read, else its place in the file ("5").
pub(crate) fn skipped_name(index: usize, entry: &Value) -> String {
    let kind = match entry.get("type").and_then(Value::as_str) {
        Some(t) if t.eq_ignore_ascii_case("axis") => Some("Axis"),
        Some(t) if t.eq_ignore_ascii_case("button") => Some("Button"),
        Some(t) if t.eq_ignore_ascii_case("hat") => Some("Hat"),
        _ => None,
    };
    let number = match entry.get("id") {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(text)) => python_float(text),
        _ => None,
    };
    match (kind, number) {
        (Some(kind), Some(n)) if n.fract() == 0.0 && (1.0..=f64::from(u32::MAX)).contains(&n) => {
            format!("{kind} {n}")
        }
        _ => (index + 1).to_string(),
    }
}

/// The one note for a control a load of the Logical Device file skips, from both loads (the
/// editor's rows, [`LogicalRows::load_dict`], and the Run's, `wiring::LogicalDevice::from_rows`):
/// "Logical Device control Button 8 skipped: <reason>. It is kept in the file as it is."
pub(crate) fn skipped_line(index: usize, entry: &Value, reason: &str) -> String {
    format!(
        "Logical Device control {} skipped: {reason}. It is kept in the file as it is.",
        skipped_name(index, entry)
    )
}

/// Today's reason for a control whose uid an earlier control already has.
pub(crate) const SAME_UID_REASON: &str = "a control with the same uid is already there";

/// Why a control whose uid (in the canonical case, `pack_refs::canonical_logical_uid`) an
/// earlier control of the file has is skipped, for both loads: `first` is that earlier
/// control's place and entry. Its uid as written differs only in capitals: the reason names
/// it ("its uid differs from Button 7's only in capitals, so it is the same uid"); the same
/// text (spaces around it aside), or no earlier control of the file (a fresh uid made at load),
/// is today's reason.
pub(crate) fn same_uid_reason(entry: &Value, first: Option<(usize, &Value)>) -> String {
    // Spaces around a uid are not part of it (`canonical_logical_uid`): a copy that differs
    // only in them is a true duplicate.
    let written = |e: &Value| {
        e.get("uid")
            .and_then(Value::as_str)
            .map(|u| u.trim().to_owned())
    };
    match first {
        Some((at, earlier)) if written(earlier) != written(entry) => format!(
            "its uid differs from {}'s only in capitals, so it is the same uid",
            skipped_name(at, earlier)
        ),
        _ => SAME_UID_REASON.to_owned(),
    }
}

/// The earlier control of the file, of those a load kept (`kept`: their places), whose uid is
/// `uid` in the canonical case.
pub(crate) fn first_with_uid<'a>(
    rows: &'a [Value],
    kept: &[usize],
    uid: &str,
) -> Option<(usize, &'a Value)> {
    kept.iter().map(|&at| (at, &rows[at])).find(|(_, e)| {
        e.get("uid")
            .and_then(Value::as_str)
            .is_some_and(|u| crate::pack_refs::canonical_logical_uid(u) == uid)
    })
}

/// Every control's own (type, number) as the file has them, read quietly (no log line):
/// what [`number_at_load`] keeps free.
pub(crate) fn claimed_numbers(controls: &[Value]) -> Vec<(InputType, i64)> {
    let _quiet = crate::error::Quiet::enter();
    controls
        .iter()
        .filter_map(|entry| LogicalRows::read_control(entry).ok())
        .map(|read| (read.kind, read.id))
        .collect()
}

/// How the load warning names a control given a new number: "<label> (Button 1 is now
/// Button 3)", or "Button 1 is now Button 3" when the file gave it no label.
pub(crate) fn moved_name(label: &str, kind: InputType, from: i64, to: i64) -> String {
    let kind = kind.control_word();
    let moved = format!("{kind} {from} is now {kind} {to}");
    if label.is_empty() {
        moved
    } else {
        format!("{label} ({moved})")
    }
}

/// The one load warning for the controls both loads gave a new number (C2), in the shared
/// form [`crate::osc_rows::renumbered_line`].
pub(crate) fn renumbered_warning(moved: &[String]) -> Option<String> {
    crate::osc_rows::renumbered_line("Logical Device control", "Logical Device controls", moved)
}

/// `InputType.name`: the sort key of `inputs_of_type`.
fn enum_name(kind: InputType) -> &'static str {
    match kind {
        InputType::JoystickAxis => "JoystickAxis",
        InputType::JoystickButton => "JoystickButton",
        InputType::JoystickHat => "JoystickHat",
        InputType::Keyboard => "Keyboard",
        InputType::Mouse => "Mouse",
        InputType::VirtualButton => "VirtualButton",
        InputType::Invalid => "Invalid",
    }
}

fn is_control_kind(kind: InputType) -> bool {
    matches!(
        kind,
        InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat
    )
}

/// `" ".join(text.split())`.
pub fn squash(text: &str) -> String {
    text.split(is_space)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `_same_group`: two group names that differ only in capitals or spacing.
pub fn same_group(first: &str, second: &str) -> bool {
    casefold(&squash(first)) == casefold(&squash(second))
}

/// One control (`LogicalRows.Input`).
#[derive(Clone, Debug, PartialEq)]
pub struct LogicalRow {
    pub kind: InputType,
    pub id: i64,
    pub label: String,
    pub uid: String,
    pub user_label: String,
    pub group: String,
    pub hide_system: bool,
}

impl LogicalRow {
    pub fn ident(&self) -> Ident {
        Ident::new(self.kind, self.id)
    }

    /// `system_name`: "Button 3".
    pub fn system_name(&self) -> String {
        format!("{} {}", self.kind.control_word(), self.id)
    }

    /// `second_name`: the user's name, empty when it is none or the system name.
    pub fn second_name(&self) -> String {
        let text = strip(&self.user_label);
        if !text.is_empty() && text != self.system_name() {
            text.to_owned()
        } else {
            String::new()
        }
    }

    /// `row_title`.
    pub fn row_title(&self) -> String {
        let second = self.second_name();
        match (second.is_empty(), self.hide_system) {
            (false, true) => second,
            (false, false) => format!("{}   {second}", self.system_name()),
            _ => self.system_name(),
        }
    }

    /// `choice_label`.
    pub fn choice_label(&self) -> String {
        let second = self.second_name();
        match (second.is_empty(), self.hide_system) {
            (false, true) => second,
            (false, false) => format!("{} — {second}", self.system_name()),
            _ => self.system_name(),
        }
    }

    /// `key()`: "button:3".
    pub fn key(&self) -> String {
        format!("{}:{}", self.kind.name(), self.id)
    }

    /// One `to_dict()` control.
    pub fn to_json(&self) -> Value {
        json!({
            "uid": self.uid,
            "type": self.kind.name(),
            "id": self.id,
            "label": self.label,
            "user-label": self.user_label,
            "group": self.group,
            "hide-system": self.hide_system,
        })
    }
}

/// What a call names a control by (`identifier_or_label`).
#[derive(Clone, Copy, Debug)]
pub enum Ref<'a> {
    Label(&'a str),
    Ident(Ident),
}

/// What an edit raised.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowsError {
    /// The program refused the step (logged when made).
    Gremlin(RowError),
    /// A control that isn't there, as the program shows it ("No such control: Button 3").
    Key(String),
}

impl RowsError {
    fn gremlin(text: String) -> Self {
        Self::Gremlin(RowError::new(text))
    }

    /// The text the program shows (`GremlinError.value`, or the missing control's words).
    pub fn value(&self) -> &str {
        match self {
            Self::Gremlin(e) => &e.value,
            Self::Key(text) => text,
        }
    }
}

impl std::fmt::Display for RowsError {
    /// `str(exception)`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gremlin(e) => e.fmt(f),
            Self::Key(text) => f.write_str(text),
        }
    }
}

impl std::error::Error for RowsError {}

impl From<RowsError> for crate::error::GremlinError {
    fn from(error: RowsError) -> Self {
        // UNLOGGED: a `RowError` was made (and logged) where the old program raised it; this
        // only carries it.
        crate::error::GremlinError::Gremlin(crate::error::ErrorText::unlogged(error.value()))
    }
}

pub type RowsResult<T> = Result<T, RowsError>;

/// Why one control of a layout can't be loaded (`_load_entry`'s `ValueError` or
/// `GremlinError`).
enum LoadFail {
    Value(String),
    Gremlin(RowError),
    /// A uid (in the canonical case) an earlier control has: the load names the reason
    /// ([`same_uid_reason`]).
    SameUid(String),
}

/// What a layout's control holds, read but not made.
struct ReadControl {
    kind: InputType,
    id: i64,
    label: String,
    user_label: String,
    group: String,
    uid: String,
    hidden: bool,
}

impl LoadFail {
    fn shown(&self) -> String {
        match self {
            Self::Value(text) => text.clone(),
            // The note says the reason in plain words, as the OSC note does.
            Self::Gremlin(e) => e.value.clone(),
            Self::SameUid(_) => SAME_UID_REASON.to_owned(),
        }
    }
}

/// The rows (`LogicalRows` with its `_RowData`).
pub struct LogicalRows {
    /// `_inputs`, in the order they were made.
    inputs: Vec<LogicalRow>,
    /// `_label_lookup`, an insertion-ordered dict.
    labels: Vec<(String, Ident)>,
    groups: Vec<String>,
    order: Vec<Ident>,
    dirty: bool,
    /// Controls the last load couldn't read, with their place in the file's list (AD1).
    pub unreadable: Vec<(usize, Value)>,
    /// One line per control the last load skipped.
    pub load_warnings: Vec<String>,
    ids: IdSource,
    /// `_changed()` calls so far.
    changes: u64,
    values: LogicalValues,
}

impl LogicalRows {
    pub fn new(ids: IdSource, values: LogicalValues) -> Self {
        Self {
            inputs: Vec::new(),
            labels: Vec::new(),
            groups: Vec::new(),
            order: Vec::new(),
            dirty: false,
            unreadable: Vec::new(),
            load_warnings: Vec::new(),
            ids,
            changes: 0,
            values,
        }
    }

    /// `_changed()`: dirty, and the owner says it.
    fn changed(&mut self) {
        self.dirty = true;
        self.changes += 1;
    }

    /// How many changes so far (the owner compares before and after a call).
    pub fn changes(&self) -> u64 {
        self.changes
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    /// The live values' map the Run shares.
    pub fn values(&self) -> &LogicalValues {
        &self.values
    }

    // -- lookups ---------------------------------------------------------------------

    fn position(&self, ident: Ident) -> Option<usize> {
        self.inputs.iter().position(|r| r.ident() == ident)
    }

    fn label_of(&self, label: &str) -> Option<Ident> {
        self.labels
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, ident)| *ident)
    }

    /// `_resolve_to_identifier`.
    fn resolve(&self, what: Ref<'_>) -> RowsResult<Ident> {
        match what {
            Ref::Ident(ident) => Ok(ident),
            Ref::Label(label) => self
                .label_of(label)
                .ok_or_else(|| RowsError::gremlin(format!("No input exists for '{label}'."))),
        }
    }

    /// `self[identifier_or_label]`: the control's place.
    fn index(&self, what: Ref<'_>) -> RowsResult<usize> {
        let ident = self.resolve(what)?;
        self.position(ident).ok_or_else(|| ident.missing())
    }

    /// `self[identifier_or_label]`.
    pub fn get(&self, what: Ref<'_>) -> RowsResult<&LogicalRow> {
        let at = self.index(what)?;
        Ok(&self.inputs[at])
    }

    /// `exists(identifier_or_label)`. An unknown label is the old program's caught `GremlinError`,
    /// which logged when it was made.
    pub fn exists(&self, what: Ref<'_>) -> bool {
        self.resolve(what)
            .is_ok_and(|ident| self.position(ident).is_some())
    }

    /// `by_uid(uid)`.
    pub fn by_uid(&self, uid: &str) -> Option<&LogicalRow> {
        self.inputs.iter().find(|r| r.uid == uid)
    }

    /// `uid_of(type, id)`.
    pub fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        self.position(Ident::new(kind, id))
            .map(|at| self.inputs[at].uid.clone())
    }

    /// `identifier_of_uid(uid)`.
    pub fn identifier_of_uid(&self, uid: &str) -> Option<Ident> {
        self.by_uid(uid).map(LogicalRow::ident)
    }

    /// `resolve_logical_reference(uid, type, id)`: a uid wins (one the rows lack is missing,
    /// never re-targeted by number); no uid, the type and number.
    pub fn resolve_reference(
        &self,
        uid: Option<&str>,
        kind: Option<InputType>,
        id: Option<i64>,
    ) -> (Option<Ident>, Option<String>) {
        if let Some(uid) = uid.filter(|u| !u.is_empty()) {
            return (self.identifier_of_uid(uid), Some(uid.to_owned()));
        }
        let (Some(kind), Some(id)) = (kind, id) else {
            return (None, None);
        };
        match self.uid_of(kind, id) {
            Some(found) => (Some(Ident::new(kind, id)), Some(found)),
            None => (None, None),
        }
    }

    /// The label lookup in its order (label, identifier).
    pub fn label_lookup(&self) -> &[(String, Ident)] {
        &self.labels
    }

    /// `inputs_of_type(types)`: by type name, then the label's natural order (stable).
    pub fn inputs_of_type(&self, types: &[InputType]) -> Vec<&LogicalRow> {
        let types: Vec<InputType> = if types.is_empty() {
            vec![
                InputType::JoystickAxis,
                InputType::JoystickButton,
                InputType::JoystickHat,
            ]
        } else {
            types.to_vec()
        };
        let mut rows: Vec<&LogicalRow> = self.inputs.iter().collect();
        rows.sort_by_cached_key(|r| (enum_name(r.kind), natural_key(&r.label)));
        rows.into_iter()
            .filter(|r| types.contains(&r.kind))
            .collect()
    }

    /// `labels_of_type(types)`.
    pub fn labels_of_type(&self, types: &[InputType]) -> Vec<String> {
        self.inputs_of_type(types)
            .into_iter()
            .map(|r| r.label.clone())
            .collect()
    }

    /// `axis_count`, `button_count`, `hat_count`.
    pub fn count_of(&self, kind: InputType) -> usize {
        self.inputs.iter().filter(|r| r.kind == kind).count()
    }

    /// `axis(i)`, `button(i)`, `hat(i)`.
    pub fn control(&self, kind: InputType, id: i64) -> RowsResult<&LogicalRow> {
        if !self.inputs.iter().any(|r| r.kind == kind && r.id == id) {
            return Err(RowsError::gremlin(format!(
                "No logical {} with id {id} exists.",
                kind.name()
            )));
        }
        self.get(Ref::Ident(Ident::new(kind, id)))
    }

    /// `ordered()`: the saved order, then any control it lacks in the order they were made.
    pub fn ordered(&self) -> Vec<&LogicalRow> {
        let mut seen: Vec<Ident> = Vec::new();
        let mut rows = Vec::new();
        for ident in &self.order {
            if seen.contains(ident) {
                continue;
            }
            if let Some(at) = self.position(*ident) {
                rows.push(&self.inputs[at]);
                seen.push(*ident);
            }
        }
        for row in &self.inputs {
            if !seen.contains(&row.ident()) {
                rows.push(row);
            }
        }
        rows
    }

    pub fn group_names(&self) -> Vec<String> {
        self.groups.clone()
    }

    /// `to_dict()`: the layout as the module file stores it.
    pub fn to_dict(&self) -> Value {
        json!({
            "controls": self.ordered().into_iter().map(LogicalRow::to_json).collect::<Vec<_>>(),
            "groups": self.groups,
        })
    }

    /// `memento()`: the whole state, for Undo (types as `InputType.to_string`).
    pub fn memento(&self) -> Map<String, Value> {
        let inputs: Vec<Value> = self
            .ordered()
            .into_iter()
            .map(|r| {
                json!({
                    "type": r.kind.name(),
                    "id": r.id,
                    "label": r.label,
                    "user": r.user_label,
                    "group": r.group,
                    "hide": r.hide_system,
                    "uid": r.uid,
                })
            })
            .collect();
        let mut out = Map::new();
        out.insert("groups".into(), json!(self.groups));
        out.insert("inputs".into(), Value::Array(inputs));
        out
    }

    /// The Run's view: controls in the order they were made, the label lookup and each
    /// control's user name and hide flag (`wiring::LogicalDevice::from_parts`).
    pub fn run_parts(&self) -> RunParts {
        let mut controls = Vec::new();
        let mut names = HashMap::new();
        for row in &self.inputs {
            let Some((kind, id)) = row.ident().run_key() else {
                continue;
            };
            controls.push(LogicalControl {
                input_type: kind,
                id,
                uid: row.uid.clone(),
            });
            let second = row.second_name();
            let hidden = row.hide_system && !second.is_empty();
            names.insert((kind, id), (second, hidden));
        }
        let labels = self
            .labels
            .iter()
            .filter_map(|(label, ident)| ident.run_key().map(|key| (label.clone(), key)))
            .collect();
        (controls, labels, names)
    }

    // -- edits -------------------------------------------------------------------------

    /// `_lowest_available_id(type)`.
    fn lowest_free(&self, kind: InputType) -> i64 {
        let mut next = 1;
        while self.inputs.iter().any(|r| r.kind == kind && r.id == next) {
            next += 1;
        }
        next
    }

    fn forget_value(&self, ident: Ident) {
        if let Some(key) = ident.run_key() {
            lock(&self.values).remove(&key);
        }
    }

    /// `create(type, input_id, label, user_label, group, uid)`: the new control.
    pub fn create(
        &mut self,
        kind: InputType,
        input_id: Option<i64>,
        label: Option<&str>,
        user_label: &str,
        group: &str,
        uid: Option<&str>,
    ) -> RowsResult<LogicalRow> {
        self.changed();
        if let Some(label) = label {
            if self.inputs.iter().any(|r| r.label == label) {
                return Err(RowsError::gremlin(format!(
                    "An input named {label} already exists"
                )));
            }
        }
        if !is_control_kind(kind) {
            return Err(RowsError::Key("there is no such control".to_owned()));
        }
        let id = match input_id {
            Some(id) if !self.inputs.iter().any(|r| r.kind == kind && r.id == id) => id,
            _ => self.lowest_free(kind),
        };
        let label = match label {
            Some(label) => label.to_owned(),
            None => {
                let base = format!("{} {id}", kind.control_word());
                let (mut label, mut copy) = (base.clone(), 1);
                while self.label_of(&label).is_some() {
                    copy += 1;
                    label = format!("{base} ({copy})");
                }
                label
            }
        };
        // An `Input` takes a fresh uid even when one is given.
        let fresh = (self.ids)();
        let uid = uid.filter(|u| !u.is_empty()).map_or(fresh, str::to_owned);
        let group = strip(group).to_owned();
        if !group.is_empty() && !self.groups.contains(&group) {
            self.groups.push(group.clone());
        }
        let row = LogicalRow {
            kind,
            id,
            label: label.clone(),
            uid,
            user_label: strip(user_label).to_owned(),
            group,
            hide_system: false,
        };
        let ident = row.ident();
        self.forget_value(ident);
        self.inputs.push(row.clone());
        self.labels.push((label, ident));
        if !self.order.contains(&ident) {
            self.order.push(ident);
        }
        Ok(row)
    }

    /// The control with `row`'s uid set to `row` where it is: its place in the list, the label lookup and the order
    /// keep their positions (an Undo of an in-place edit gives the list back exactly). Ok(false), nothing changed,
    /// when no control has that uid; Ok(true) when it is there (changed or already the same). Refused, nothing
    /// changed, when another control has its label or its type and number.
    pub fn replace(&mut self, row: &LogicalRow) -> RowsResult<bool> {
        let Some(at) = self.inputs.iter().position(|r| r.uid == row.uid) else {
            return Ok(false);
        };
        let old = self.inputs[at].clone();
        if old == *row {
            return Ok(true);
        }
        let (was, now) = (old.ident(), row.ident());
        if self
            .inputs
            .iter()
            .enumerate()
            .any(|(i, r)| i != at && (r.label == row.label || r.ident() == now))
        {
            return Err(RowsError::gremlin(format!(
                "Input with label '{}' already exists",
                row.label
            )));
        }
        self.changed();
        let mut row = row.clone();
        row.group = strip(&row.group).to_owned();
        if !row.group.is_empty() && !self.groups.contains(&row.group) {
            self.groups.push(row.group.clone());
        }
        for (label, ident) in &mut self.labels {
            if *ident == was {
                label.clone_from(&row.label);
                *ident = now;
            }
        }
        for ident in &mut self.order {
            if *ident == was {
                *ident = now;
            }
        }
        if was != now {
            self.forget_value(was);
            self.forget_value(now);
        }
        self.inputs[at] = row;
        Ok(true)
    }

    /// `reset()`: no controls, no groups.
    pub fn reset(&mut self) {
        self.changed();
        self.inputs.clear();
        self.labels.clear();
        self.groups.clear();
        self.order.clear();
        lock(&self.values).clear();
    }

    /// `set_label(old, new)`.
    pub fn set_label(&mut self, old: &str, new: &str) -> RowsResult<()> {
        self.changed();
        if old == new {
            return Ok(());
        }
        let Some(ident) = self.label_of(old) else {
            return Err(RowsError::gremlin(format!(
                "No input with label '{old}' exists"
            )));
        };
        if self.label_of(new).is_some() {
            return Err(RowsError::gremlin(format!(
                "Input with label '{new}' already exists"
            )));
        }
        let at = self.position(ident).ok_or_else(|| ident.missing())?;
        new.clone_into(&mut self.inputs[at].label);
        self.labels.push((new.to_owned(), ident));
        self.labels.retain(|(l, _)| l != old);
        Ok(())
    }

    /// `delete(identifier_or_label)`.
    pub fn delete(&mut self, what: Ref<'_>) -> RowsResult<()> {
        self.changed();
        let at = self.index(what)?;
        let row = self.inputs.remove(at);
        let ident = row.ident();
        self.labels.retain(|(l, _)| *l != row.label);
        self.order.retain(|i| *i != ident);
        self.forget_value(ident);
        Ok(())
    }

    /// `set_groups(names)`.
    pub fn set_groups(&mut self, names: &[String]) {
        self.changed();
        self.groups.clear();
        for name in names {
            let text = strip(name).to_owned();
            if !text.is_empty() && !self.groups.contains(&text) {
                self.groups.push(text);
            }
        }
    }

    /// `ensure_group(name)`: the group for a typed name, made only when it is new.
    pub fn ensure_group(&mut self, name: &str) -> String {
        let text = squash(name);
        if text.is_empty() {
            return text;
        }
        if let Some(existing) = self.groups.iter().find(|g| same_group(g, &text)) {
            return existing.clone();
        }
        self.changed();
        self.groups.push(text.clone());
        text
    }

    /// `create_many(type, count, group, user_label)`: up to 180, the group the folder.
    pub fn create_many(
        &mut self,
        kind: InputType,
        count: i64,
        group: &str,
        user_label: &str,
    ) -> RowsResult<Vec<LogicalRow>> {
        self.changed();
        let total = count.clamp(0, 180);
        let folder = self.ensure_group(group);
        let mut made = Vec::new();
        for _ in 0..total {
            made.push(self.create(kind, None, None, user_label, &folder, None)?);
        }
        Ok(made)
    }

    /// `set_user_label(identifier_or_label, text)`.
    pub fn set_user_label(&mut self, what: Ref<'_>, text: &str) -> RowsResult<()> {
        self.changed();
        let at = self.index(what)?;
        let row = &mut self.inputs[at];
        let mut cleaned = strip(text).to_owned();
        if cleaned == row.system_name() {
            cleaned.clear();
        }
        row.user_label = cleaned;
        if row.second_name().is_empty() {
            row.hide_system = false;
        }
        Ok(())
    }

    /// `item.hide_system = hide` (the property: a change only when it differs).
    pub fn set_hide_system(&mut self, what: Ref<'_>, hide: bool) -> RowsResult<()> {
        let at = self.index(what)?;
        if self.inputs[at].hide_system != hide {
            self.inputs[at].hide_system = hide;
            self.changed();
        }
        Ok(())
    }

    /// `set_member_group(identifier_or_label, group)`.
    #[cfg(test)]
    pub fn set_member_group(&mut self, what: Ref<'_>, group: &str) -> RowsResult<()> {
        self.changed();
        let at = self.index(what)?;
        let group = self.ensure_group(group);
        self.inputs[at].group = group;
        Ok(())
    }

    /// `rename_group(old, new)`.
    pub fn rename_group(&mut self, old_name: &str, new_name: &str) -> RowsResult<()> {
        self.changed();
        let old = strip(old_name).to_owned();
        let new = squash(new_name);
        if old.is_empty() || !self.groups.contains(&old) {
            return Err(RowsError::gremlin(format!(
                "No group named '{old_name}' exists"
            )));
        }
        if new.is_empty() {
            return Err(RowsError::gremlin("A group needs a name".to_owned()));
        }
        if let Some(clash) = self
            .groups
            .iter()
            .find(|name| **name != old && same_group(name, &new))
        {
            return Err(RowsError::gremlin(format!(
                "A group named '{clash}' already exists"
            )));
        }
        for name in &mut self.groups {
            if *name == old {
                name.clone_from(&new);
            }
        }
        for row in &mut self.inputs {
            if row.group == old {
                row.group.clone_from(&new);
            }
        }
        Ok(())
    }

    /// `delete_group(name)`: the folder goes, its controls stay in Ungrouped.
    pub fn delete_group(&mut self, name: &str) {
        self.changed();
        let text = strip(name).to_owned();
        self.groups.retain(|g| *g != text);
        for row in &mut self.inputs {
            if row.group == text {
                row.group.clear();
            }
        }
    }

    /// `place(identifier_or_label, group, before)`.
    pub fn place(&mut self, what: Ref<'_>, group: &str, before: Option<Ident>) -> RowsResult<()> {
        self.changed();
        let at = self.index(what)?;
        let group = self.ensure_group(group);
        self.inputs[at].group = group;
        let ident = self.inputs[at].ident();
        self.order.retain(|i| *i != ident);
        match before.and_then(|b| {
            (b != ident)
                .then(|| self.order.iter().position(|i| *i == b))
                .flatten()
        }) {
            Some(place) => self.order.insert(place, ident),
            None => self.order.push(ident),
        }
        Ok(())
    }

    /// `move_group_before(name, before)`.
    pub fn move_group_before(&mut self, name: &str, before: Option<&str>) {
        self.changed();
        let text = strip(name).to_owned();
        if !self.groups.contains(&text) {
            return;
        }
        self.groups.retain(|g| *g != text);
        match before
            .filter(|b| !b.is_empty())
            .and_then(|b| self.groups.iter().position(|g| g == b))
        {
            Some(place) => self.groups.insert(place, text),
            None => self.groups.push(text),
        }
    }

    /// `sort_within(key_name)`: each group's controls by number ("system") or by the name
    /// shown ("user"), buttons, then axes, then hats; a control whose group isn't listed
    /// drops out of the saved order (it shows after the others, as the old program's did).
    pub fn sort_within(&mut self, key_name: &str) {
        self.changed();
        let mut folders = vec![String::new()];
        folders.extend(self.groups.iter().cloned());
        let ordered: Vec<LogicalRow> = self.ordered().into_iter().cloned().collect();
        let mut new_order = Vec::new();
        for folder in &folders {
            for kind in [
                InputType::JoystickButton,
                InputType::JoystickAxis,
                InputType::JoystickHat,
            ] {
                let mut bucket: Vec<&LogicalRow> = ordered
                    .iter()
                    .filter(|r| r.group == *folder && r.kind == kind)
                    .collect();
                if key_name == "user" {
                    bucket.sort_by_cached_key(|r| {
                        let second = r.second_name();
                        let shown = if second.is_empty() {
                            r.system_name()
                        } else {
                            second
                        };
                        (natural_key(&shown), r.id)
                    });
                } else {
                    bucket.sort_by_key(|r| r.id);
                }
                new_order.extend(bucket.into_iter().map(LogicalRow::ident));
            }
        }
        self.order = new_order;
    }

    /// `sort_groups()`.
    pub fn sort_groups(&mut self) {
        self.changed();
        self.groups.sort_by_cached_key(|g| natural_key(g));
    }

    /// `restore(memo)`: back to a [`LogicalRows::memento`]. A control missing from it goes, one
    /// it names and the rows lack is made again (its uid kept), then names, groups, the hide
    /// flag and the order are put back. A label another control took stays as it is.
    pub fn restore(&mut self, memo: &Map<String, Value>) -> RowsResult<()> {
        self.changed();
        let empty = Vec::new();
        let entries = match memo.get("inputs") {
            Some(Value::Array(items)) => items,
            _ => &empty,
        };
        let parsed: Vec<(Ident, &Map<String, Value>)> = entries
            .iter()
            .filter_map(|entry| {
                let entry = entry.as_object()?;
                let kind = InputType::from_name(entry.get("type")?.as_str()?).ok()?;
                let id = entry.get("id")?.as_i64()?;
                Some((Ident::new(kind, id), entry))
            })
            .collect();
        let text = |entry: &Map<String, Value>, key: &str| -> String {
            entry
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let doomed: Vec<Ident> = self
            .ordered()
            .into_iter()
            .map(LogicalRow::ident)
            .filter(|ident| !parsed.iter().any(|(i, _)| i == ident))
            .collect();
        for ident in doomed {
            self.delete(Ref::Ident(ident))?;
        }
        let mut ordered_inputs = Vec::new();
        for (ident, entry) in &parsed {
            let label = text(entry, "label");
            let uid = text(entry, "uid");
            if !self.exists(Ref::Ident(*ident)) {
                self.create(
                    ident.kind,
                    Some(ident.id),
                    Some(&label),
                    &text(entry, "user"),
                    &text(entry, "group"),
                    Some(&uid),
                )?;
            }
            let at = self.index(Ref::Ident(*ident))?;
            let hide = crate::history_modules::truthy(entry.get("hide"));
            let before = self.inputs[at].clone();
            {
                let row = &mut self.inputs[at];
                if !uid.is_empty() {
                    row.uid.clone_from(&uid);
                }
                row.user_label = text(entry, "user");
                row.group = text(entry, "group");
                row.hide_system = hide && !row.second_name().is_empty();
            }
            if self.inputs[at] != before {
                self.changed();
            }
            if self.inputs[at].label != label {
                let current = self.inputs[at].label.clone();
                // A label another control holds stays (the GremlinError is logged).
                let _ = self.set_label(&current, &label);
            }
            ordered_inputs.push(*ident);
        }
        let groups: Vec<String> = match memo.get("groups") {
            Some(Value::Array(items)) => items
                .iter()
                .map(|g| g.as_str().map_or_else(|| value_repr(g), str::to_owned))
                .collect(),
            _ => Vec::new(),
        };
        self.set_groups(&groups);
        let extra: Vec<String> = self
            .inputs
            .iter()
            .map(|r| r.group.clone())
            .filter(|g| !g.is_empty())
            .collect();
        for group in extra {
            if !self.groups.contains(&group) {
                self.groups.push(group);
            }
        }
        self.order = ordered_inputs;
        Ok(())
    }

    /// `load_dict(data, keep_unreadable)`: the rows from a `to_dict()` layout, then saved. A
    /// control that can't be read is skipped, named in `load_warnings` and kept in
    /// `unreadable` (or the ones already held stay, `keep_unreadable`).
    ///
    /// Numbers (C2): each control keeps its own number while no earlier row has it. One whose
    /// number an earlier row has takes the lowest number no row and no control of the file
    /// has, so no later control is moved; each one moved is named in one load warning
    /// ([`crate::osc_rows::renumbered_line`]).
    pub fn load_dict(&mut self, data: &Value, keep_unreadable: bool) {
        let held = std::mem::take(&mut self.unreadable);
        self.reset();
        let empty = Map::new();
        let data = data.as_object().unwrap_or(&empty);
        let groups: Vec<String> = match data.get("groups") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|g| g.as_str().map(str::to_owned))
                .collect(),
            _ => Vec::new(),
        };
        self.set_groups(&groups);
        let controls: &[Value] = match data.get("controls") {
            Some(Value::Array(items)) => items,
            _ => &[],
        };
        let claimed = claimed_numbers(controls);
        let mut skipped = Vec::new();
        let mut warnings = Vec::new();
        let mut moved = Vec::new();
        let mut kept = Vec::new();
        for (index, entry) in controls.iter().enumerate() {
            match self.load_entry(entry, &claimed) {
                Ok(line) => {
                    kept.push(index);
                    moved.extend(line);
                }
                Err(error) => {
                    skipped.push((index, entry.clone()));
                    let reason = match &error {
                        LoadFail::SameUid(uid) => {
                            same_uid_reason(entry, first_with_uid(controls, &kept, uid))
                        }
                        other => other.shown(),
                    };
                    warnings.push(skipped_line(index, entry, &reason));
                }
            }
        }
        warnings.extend(renumbered_warning(&moved));
        self.unreadable = if keep_unreadable { held } else { skipped };
        self.load_warnings = warnings;
        self.mark_saved();
    }

    /// `_load_entry(entry)`: one control, nothing changed when it can't be read. `Some(name)`:
    /// it was given a new number, named for the load warning ("<label> (Button 1 is now
    /// Button 3)", or "Button 1 is now Button 3" when the file gave it no label).
    fn load_entry(
        &mut self,
        entry: &Value,
        claimed: &[(InputType, i64)],
    ) -> Result<Option<String>, LoadFail> {
        let read = Self::read_control(entry)?;
        if !read.uid.is_empty() && self.by_uid(&read.uid).is_some() {
            return Err(LoadFail::SameUid(read.uid));
        }
        let id = number_at_load(
            read.kind,
            Some(read.id),
            |n| self.inputs.iter().any(|r| r.kind == read.kind && r.id == n),
            claimed,
        );
        let made = self
            .create(
                read.kind,
                Some(id),
                (!read.label.is_empty()).then_some(read.label.as_str()),
                &read.user_label,
                &read.group,
                (!read.uid.is_empty()).then_some(read.uid.as_str()),
            )
            .map_err(|e| match e {
                RowsError::Gremlin(e) => LoadFail::Gremlin(e),
                RowsError::Key(text) => LoadFail::Value(text),
            })?;
        let show = read.hidden && !made.second_name().is_empty();
        let _ = self.set_hide_system(Ref::Ident(made.ident()), show);
        Ok((id != read.id).then(|| moved_name(&read.label, made.kind, read.id, id)))
    }

    /// `_load_entry`'s reading half: the control's type, number and texts, as the file has
    /// them.
    fn read_control(entry: &Value) -> Result<ReadControl, LoadFail> {
        let value_fail = |text: &str| LoadFail::Value(text.to_owned());
        let Value::Object(entry) = entry else {
            return Err(value_fail("not a control"));
        };
        let kind = match entry.get("type") {
            // `InputType.to_enum` lower-cases but doesn't trim.
            Some(Value::String(name)) => {
                let kind = (strip(name) == name && name.trim() == name)
                    .then(|| {
                        // Quiet: the one ERROR line is the `RowError` below.
                        let _quiet = crate::error::Quiet::enter();
                        InputType::from_name(name).ok()
                    })
                    .flatten()
                    .ok_or_else(|| {
                        LoadFail::Gremlin(RowError::new(
                            "the type isn't one the program knows".to_owned(),
                        ))
                    })?;
                if !is_control_kind(kind) {
                    return Err(value_fail("unknown control type"));
                }
                kind
            }
            _ => return Err(value_fail("unknown control type")),
        };
        let not_number = || value_fail("the control number isn't a number");
        let number = match entry.get("id") {
            Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
            Some(Value::String(text)) => python_float(text).ok_or_else(not_number)?,
            _ => return Err(value_fail("no control number")),
        };
        if !number.is_finite() {
            return Err(not_number());
        }
        if number.fract() != 0.0 || number < 1.0 {
            return Err(value_fail("the control number isn't a whole number from 1"));
        }
        // The Run's control numbers are u32 (RUST-LD-BIGID, as `wiring::LogicalDevice`).
        if number > f64::from(u32::MAX) {
            return Err(value_fail(
                "the control number is too large for this program",
            ));
        }
        let mut texts: [String; 4] = Default::default();
        for (slot, key) in texts
            .iter_mut()
            .zip(["label", "user-label", "group", "uid"])
        {
            match entry.get(key) {
                None | Some(Value::Null) => {}
                // C3: a uid in the one canonical case, as the actions hold it.
                Some(Value::String(text)) if key == "uid" => {
                    *slot = crate::pack_refs::canonical_logical_uid(text);
                }
                Some(Value::String(text)) => slot.clone_from(text),
                Some(_) => return Err(LoadFail::Value(format!("{key} isn't text"))),
            }
        }
        let [label, user_label, group, uid] = texts;
        #[allow(clippy::cast_possible_truncation)]
        let id = number as i64;
        Ok(ReadControl {
            kind,
            id,
            label,
            user_label,
            group,
            uid,
            hidden: crate::history_modules::truthy(entry.get("hide-system")),
        })
    }

    // -- live values (06 RB11: written by the Run's threads under the one value lock) ----

    /// `item._value`: the value now (neutral until written).
    pub fn value(&self, what: Ref<'_>) -> RowsResult<InputValue> {
        let row = self.get(what)?;
        let kind = row.kind;
        Ok(row
            .ident()
            .run_key()
            .and_then(|key| lock(&self.values).get(&key).copied())
            .unwrap_or_else(|| neutral(kind)))
    }

    /// `item.update(value)`.
    pub fn update(&self, what: Ref<'_>, value: InputValue) -> RowsResult<()> {
        let ident = self.get(what)?.ident();
        if let Some(key) = ident.run_key() {
            lock(&self.values).insert(key, value);
        }
        Ok(())
    }

    /// `item.nudge(delta)`: an axis moved by `delta`, kept in -1..1, in one step.
    pub fn nudge(&self, what: Ref<'_>, delta: f64) -> RowsResult<f64> {
        let ident = self.get(what)?.ident();
        let Some(key) = ident.run_key() else {
            return Ok(0.0);
        };
        let mut values = lock(&self.values);
        let was = match values.get(&key) {
            Some(InputValue::Axis(v)) => *v,
            Some(InputValue::Button(true)) => 1.0,
            Some(InputValue::Hat(h)) if *h != HatDirection::Center => {
                f64::from(h.xy().0) // never asked of a hat; Python raised TypeError
            }
            _ => 0.0,
        };
        let moved = (was + delta).clamp(-1.0, 1.0);
        values.insert(key, InputValue::Axis(moved));
        Ok(moved)
    }

    /// `item.to_neutral()`.
    #[cfg(test)]
    pub fn to_neutral(&self, what: Ref<'_>) -> RowsResult<()> {
        let ident = self.get(what)?.ident();
        if let Some(key) = ident.run_key() {
            lock(&self.values).remove(&key);
        }
        Ok(())
    }

    /// `reset_values()`: every control back to rest, at Stop (R1, 06 S85).
    pub fn reset_values(&self) {
        lock(&self.values).clear();
    }
}

/// The type of a memento entry or a page's text (`InputType.to_enum`).
pub fn kind_of(text: &str) -> Option<InputType> {
    InputType::from_name(text)
        .ok()
        .filter(|k| is_control_kind(*k))
}
