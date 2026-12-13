// SPDX-License-Identifier: GPL-3.0-only

//! What family 4's tag calls (Response Curve, Reference, Send OSC, Map to Keyboard, Map to
//! Logical Device, Map to Xbox, Merge Axis, Dual Axis Deadzone) need from outside the
//! profile, as small traits each tag's constructor takes (the app implements them at J3;
//! the tests use fakes): the editors' list and identifier objects (Qt objects whose
//! addresses QML gets) and a few helpers the calls share.

use serde_json::Value;

use gremlin_core::event::InputType;
use gremlin_core::profile_xml::Element;

use crate::action_editor_host::{Handle, PyError};

use super::{key_error, Record};

/// The selection lists an editor holds and hands to QML (Python `LabelValueSelectionModel`
/// kept in `rec.extra`). A list is the editor's own, under a key such as `"actions"`.
pub trait SelectionLists: Send + Sync {
    /// `reuse_or_replace_selection_model(held, labels, values, parent, bootstrap)`: the
    /// held list when it holds the same entries, else a new one owned by the editor
    /// (the old one is deleted later, its selection kept when the new entries have it).
    /// The list's address.
    fn reuse_or_replace(
        &self,
        handle: Handle,
        key: &str,
        labels: &[String],
        values: &[String],
        bootstrap: &[String],
    ) -> u64;
    /// The held list's address (None: none held yet).
    fn held(&self, handle: Handle, key: &str) -> Option<u64>;
    /// The held list's selected row (`_current_index`), as QML last set it.
    fn selection(&self, handle: Handle, key: &str) -> Option<i64>;
    /// A new list owned by the editor in place of the held one (which is deleted later),
    /// its selected row set to `selected`. The list's address.
    fn replace(
        &self,
        handle: Handle,
        key: &str,
        labels: &[String],
        values: &[String],
        bootstrap: &[String],
        selected: i64,
    ) -> u64;
}

/// What an `InputIdentifier` holds (`input_identifier.fields`): the device (None: none), the
/// input type, and the input number (null; an int; `[scan code, extended]` for a key; a
/// UUID text).
#[derive(Clone, Debug, PartialEq)]
pub struct IdFields {
    pub guid: Option<String>,
    pub kind: Option<InputType>,
    pub id: Value,
}

/// What the control picker's rules need from the program (Python `ControlPicker._choices`
/// and `output.logical_cant_send_text`): the Logical Device's own answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PickerFacts {
    /// The Logical Device's controls of the action's type, in the list's order: number and
    /// `choice_label`.
    pub controls: Vec<(i64, String)>,
    /// The Logical Device control this action sits on (None: another device's input).
    pub own: Option<(InputType, i64)>,
    /// The saved control is not on the Logical Device (`logical_missing`).
    pub missing: bool,
}

/// The `InputIdentifier` objects the editors make and read (Python `input_identifier`).
pub trait Identifiers: Send + Sync {
    /// `input_identifier.make(guid, kind, id, parent=editor)`: a new identifier owned by the
    /// editor `handle`; its address.
    fn make(&self, handle: Handle, guid: Option<&str>, kind: Option<InputType>, id: &Value) -> u64;
    /// The one identifier of an axis pair editor's axis `idx` (1 or 2), made when first
    /// asked (`axis_pair_view._view`); its address.
    fn view(&self, handle: Handle, idx: i64) -> u64;
    /// `input_identifier.fields` of the object at `address` (None: no such object).
    fn fields(&self, address: u64) -> Option<IdFields>;
    /// `input_identifier.set_fields`.
    fn set_fields(&self, address: u64, fields: IdFields);
    /// Map to Logical Device's control picker object of this editor (made with the editor).
    fn control_picker(&self, record: &Record) -> u64;
    /// What the picker's rules read for the editor's action, which drives control `id` of
    /// `kind` (`uid`: its saved permanent id, if any).
    fn picker_facts(
        &self,
        record: &Record,
        kind: InputType,
        id: i64,
        uid: Option<&str>,
    ) -> PickerFacts;
}

/// Python's name of an `InputType` (`InputType.name`).
pub fn py_enum_name(kind: InputType) -> &'static str {
    match kind {
        InputType::Keyboard => "Keyboard",
        InputType::JoystickAxis => "JoystickAxis",
        InputType::JoystickButton => "JoystickButton",
        InputType::JoystickHat => "JoystickHat",
        InputType::Mouse => "Mouse",
        InputType::VirtualButton => "VirtualButton",
        InputType::Invalid => "Invalid",
    }
}

/// `InputType[name]`.
pub fn from_py_enum_name(name: &str) -> Option<InputType> {
    [
        InputType::Keyboard,
        InputType::JoystickAxis,
        InputType::JoystickButton,
        InputType::JoystickHat,
        InputType::Mouse,
        InputType::VirtualButton,
        InputType::Invalid,
    ]
    .into_iter()
    .find(|k| py_enum_name(*k) == name)
}

/// The editor's action in the open profile.
pub fn action_of<'a>(
    model: &'a gremlin_core::profile_model::ProfileModel,
    id: &str,
) -> Result<&'a Element, PyError> {
    model.action(id).ok_or_else(|| key_error(id))
}

/// A float as an editor sends it (`float(value)` of an int or float; a text as Python reads
/// it).
pub fn py_float_of(value: &Value) -> Result<f64, PyError> {
    match value {
        Value::Number(n) => n
            .as_f64()
            .ok_or_else(|| super::py_error("OverflowError", "int too large to convert to float")),
        Value::Bool(b) => Ok(f64::from(u8::from(*b))),
        Value::String(s) => gremlin_core::pyfloat::python_float(s).ok_or_else(|| {
            super::py_error(
                "ValueError",
                format!(
                    "could not convert string to float: {}",
                    gremlin_core::py_repr::str_repr(s)
                ),
            )
        }),
        other => Err(super::py_error(
            "TypeError",
            format!(
                "float() argument must be a string or a real number, not '{}'",
                match other {
                    Value::Null => "NoneType",
                    Value::Array(_) => "list",
                    _ => "dict",
                }
            ),
        )),
    }
}

/// Changes the editor's action as Python's attribute assignments did, then keeps it as
/// `_to_xml` writes it (what that leaves out stays aside for later; `fields::write` with
/// no field values): for an action type with a table in `fields::FIELDS`.
pub fn commit(
    cx: &super::CallCx<'_>,
    tag: &str,
    edit: impl FnOnce(&mut Element),
) -> Result<(), PyError> {
    let hidden = cx.backend.hidden_of(&cx.record.action);
    let kept = cx.with_action(|m, id| {
        let mut action = action_of(m, id)?.clone();
        edit(&mut action);
        let first_mode = m.first_mode();
        let ids: std::collections::HashSet<String> = m
            .library()
            .iter()
            .filter_map(|a| a.attribute("id").map(str::to_owned))
            .collect();
        let has = |i: &str| ids.contains(i);
        let wcx = super::fields::WriteCx {
            first_mode: &first_mode,
            has_action: &has,
        };
        let (new, kept, _released, _error) = super::fields::write(
            m.rules(),
            tag,
            &action,
            &hidden,
            &serde_json::Map::new(),
            &wcx,
        );
        m.edit_action(id, |a| *a = new);
        Ok(kept)
    })?;
    cx.backend.set_hidden(&cx.record.action, kept);
    Ok(())
}
