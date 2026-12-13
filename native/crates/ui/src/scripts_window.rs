// SPDX-License-Identifier: GPL-3.0-only

//! Options > Scripts, the model rules (04 S84-S89, S96; moved from `gremlin/ui/script.py`): the
//! list of the profile's scripts (`ScriptListModel`) and the settings of one script, one
//! model per variable (`BoolVariableModel` ... `VirtualInputVariableModel`).
//!
//! No Qt. The scripts, their variables and the manager that adds, removes and renames them
//! stay with the Python owner (`profile.ScriptManager`, `user_script`) until the script host
//! owns them; the window reaches them through [`ScriptsBackend`], one handle per variable
//! ([`Handle`]). What lives here is what the Python models decided: which signal goes out
//! after which write, that a value is only written when it differs, the "Record" label, the
//! missing OSC entry shown last, the Esc-held (empty) events, and which errors pass through.
//! Errors are Python's: [`PyError`] carries the exception class and its text, unchanged.

use std::fmt;
use std::sync::{Arc, Mutex};

/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;

/// The list model's roles, in the order of their ids (`UserRole + 1 + index`).
pub const ROLES: [&str; 5] = ["path", "name", "variables", "loadError", "starting"];

/// The role id of a role name.
pub fn role_id(name: &str) -> Option<i32> {
    ROLES
        .iter()
        .position(|r| *r == name)
        .map(|i| USER_ROLE + 1 + i as i32)
}

/// A Python exception: its class name and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyError {
    pub kind: String,
    pub msg: String,
}

impl PyError {
    pub fn new(kind: &str, msg: impl Into<String>) -> PyError {
        PyError {
            kind: kind.to_owned(),
            msg: msg.into(),
        }
    }
}

impl PyError {
    /// The refusal of a script variable edit during a Run (`script_list.rs` `edit()`, 04 S49,
    /// D-04-NO-PROFILE-EDITS-RUNNING): the owner already wrote the INFO line, so it is not an
    /// error to log.
    pub fn is_edit_refusal(&self) -> bool {
        self.kind == "GremlinError" && self.msg == gremlin_core::profile_model::EDIT_REFUSED_TEXT
    }
}

/// What a failed backend call reads as: logged as `<what> raised: ...` at ERROR, except the
/// refusal of an edit during a Run, which is only the owner's INFO line (04 S49).
pub fn log_raise(what: &str, error: &PyError) {
    if !error.is_edit_refusal() {
        log::error!("{what} raised: {error}");
    }
}

impl fmt::Display for PyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.msg)
    }
}

/// What the backend calls return.
pub type Res<T> = Result<T, PyError>;

/// One variable of a script, as the backend knows it.
pub type Handle = u64;

/// The 11 variable classes the list model has a model for (`data_class_lookup`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Float,
    Int,
    Keyboard,
    LogicalDevice,
    OscInput,
    Mode,
    Selection,
    String,
    PhysicalInput,
    VirtualInput,
}

impl Kind {
    /// The QML type name of the model made for this kind.
    pub fn model_name(self) -> &'static str {
        match self {
            Kind::Bool => "BoolVariableModel",
            Kind::Float => "FloatVariableModel",
            Kind::Int => "IntegerVariableModel",
            Kind::Keyboard => "KeyboardVariableModel",
            Kind::LogicalDevice => "LogicalDeviceModel",
            Kind::OscInput => "OscInputVariableModel",
            Kind::Mode => "ModeVariableModel",
            Kind::Selection => "SelectionVariableModel",
            Kind::String => "StringVariableModel",
            Kind::PhysicalInput => "PhysicalInputVariableModel",
            Kind::VirtualInput => "VirtualInputVariableModel",
        }
    }
}

/// A variable's value as it crosses the backend (the Python types a model reads and writes).
/// Numbers compare by value, as Python's `1 == 1.0`.
#[derive(Debug, Clone)]
pub enum Val {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl Default for Val {
    fn default() -> Val {
        Val::Int(0)
    }
}

impl PartialEq for Val {
    fn eq(&self, other: &Val) -> bool {
        match (self, other) {
            (Val::Bool(a), Val::Bool(b)) => a == b,
            (Val::Text(a), Val::Text(b)) => a == b,
            (Val::Int(a), Val::Int(b)) => a == b,
            (Val::Float(a), Val::Float(b)) => a == b,
            (Val::Int(a), Val::Float(b)) | (Val::Float(b), Val::Int(a)) => *a as f64 == *b,
            _ => false,
        }
    }
}

impl Val {
    pub fn as_bool(&self) -> bool {
        match self {
            Val::Bool(b) => *b,
            Val::Int(i) => *i != 0,
            Val::Float(f) => *f != 0.0,
            Val::Text(t) => !t.is_empty(),
        }
    }

    pub fn as_i64(&self) -> i64 {
        match self {
            Val::Bool(b) => i64::from(*b),
            Val::Int(i) => *i,
            Val::Float(f) => *f as i64,
            Val::Text(_) => 0,
        }
    }

    pub fn as_f64(&self) -> f64 {
        match self {
            Val::Bool(b) => f64::from(u8::from(*b)),
            Val::Int(i) => *i as f64,
            Val::Float(f) => *f,
            Val::Text(_) => 0.0,
        }
    }

    pub fn into_text(self) -> String {
        match self {
            Val::Text(t) => t,
            _ => String::new(),
        }
    }
}

/// What never changes about a variable (`AbstractVariableModel`'s constant properties).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarInfo {
    pub description: String,
    pub name: String,
    /// The variable's `xml_tag` (`bool`, `float`, `int`, `keyboard`, ...), the QML `type`.
    pub tag: String,
    pub is_optional: bool,
}

/// An event the Input listener sends (only what the models read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    /// `Event.identifier`: the key's scan code and whether it is the extended one (0 or 1).
    pub identifier: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoystickEvent {
    pub device_guid: String,
    /// `InputType.to_string(event.event_type)`.
    pub event_type: String,
    pub identifier: i64,
}

/// A script's text fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Path,
    Name,
    /// `Script.shown_load_error`.
    LoadError,
}

/// What the window needs from the Python scripts owner (`profile.ScriptManager`,
/// `user_script`).
pub trait ScriptsBackend: Send + Sync {
    // ---- the list (ScriptManager) ----
    /// `len(manager.scripts)`.
    fn script_count(&self) -> usize;
    /// One text of the script in a row (`script.path` as `str`, `name`, `shown_load_error`).
    fn script_text(&self, row: usize, field: Field) -> Res<String>;
    /// `script.starting`.
    fn script_starting(&self, row: usize) -> Res<bool>;
    /// The handles of `script.shown_variables.values()`.
    fn script_variables(&self, row: usize) -> Res<Vec<Handle>>;
    /// The model class the variable has (`data_class_lookup[type(var)]`); a class without
    /// one is a `KeyError`.
    fn kind(&self, var: Handle) -> Res<Kind>;
    /// `manager.add_script(to_local_path(qml_url))`.
    fn add_script(&self, qml_url: &str) -> Res<()>;
    /// `manager.index_of(Path(path), name)`.
    fn index_of(&self, path: &str, name: &str) -> Res<i32>;
    /// `manager.remove_script(Path(path), name)`.
    fn remove_script(&self, path: &str, name: &str) -> Res<()>;
    /// `manager.rename_script(Path(path), old, new)`.
    fn rename_script(&self, path: &str, old_name: &str, new_name: &str) -> Res<()>;

    // ---- every variable ----
    fn info(&self, var: Handle) -> Res<VarInfo>;
    /// `variable.is_valid()`.
    fn is_valid(&self, var: Handle) -> Res<bool>;
    /// `variable.value` of a bool, float, int, string, mode or selection variable.
    fn value(&self, var: Handle) -> Res<Val>;
    /// `variable.value = value` (a float or int variable clamps to its range; a selection
    /// variable raises `ValueError` for text that is not one of its options).
    fn set_value(&self, var: Handle, value: Val) -> Res<()>;
    /// `(min_value, max_value)` of a float or int variable.
    fn range(&self, var: Handle) -> Res<(f64, f64)>;
    /// `SelectionVariable.options`.
    fn options(&self, var: Handle) -> Res<Vec<String>>;
    /// `[InputType.to_string(t) for t in variable.valid_types]`.
    fn valid_types(&self, var: Handle) -> Res<Vec<String>>;

    // ---- keyboard ----
    /// The chosen key's name, none when no key is chosen.
    fn key_name(&self, var: Handle) -> Res<Option<String>>;
    /// `variable.value = keyboard.key_from_code(*identifier)`.
    fn set_key(&self, var: Handle, identifier: &[i64]) -> Res<()>;

    // ---- logical device ----
    /// `variable.value.label`.
    fn ld_label(&self, var: Handle) -> Res<String>;
    /// The type name and number of the control the variable shows (`_shown_logical`).
    fn ld_shown(&self, var: Handle) -> Res<(String, i64)>;
    /// Points the variable at the control (type name, number) when its type is one of the
    /// valid types and stores that control's permanent id; false (nothing written) for a
    /// type the variable doesn't take.
    fn ld_choose(&self, var: Handle, input_type: &str, input_id: i64) -> Res<bool>;
    /// A new `InputIdentifier` (a Python QObject) for the Logical Device's control (type
    /// name, number), a child of the QObject at address `parent`; its address.
    fn identifier_object(&self, parent: usize, input_type: &str, input_id: i64) -> Res<usize>;
    /// The (type name, number) of the `InputIdentifier` QObject at `address`.
    fn identifier_fields(&self, address: usize) -> Res<(String, i64)>;

    // ---- OSC input ----
    /// `variable.choices()` as (permanent id, label), in the order shown.
    fn osc_choices(&self, var: Handle) -> Res<Vec<(String, String)>>;
    /// `variable.is_missing()`.
    fn osc_is_missing(&self, var: Handle) -> Res<bool>;
    /// `variable.uid`.
    fn osc_uid(&self, var: Handle) -> Res<Option<String>>;
    fn set_osc_uid(&self, var: Handle, uid: &str) -> Res<()>;

    // ---- physical input ----
    /// `InputIdentifier(*variable.value).label`.
    fn physical_label(&self, var: Handle) -> Res<String>;
    /// `variable.value = (guid, event type, identifier)`.
    fn set_physical(&self, var: Handle, event: &JoystickEvent) -> Res<()>;

    // ---- vJoy input ----
    /// `InputType.to_string(InputType.to_enum(text))`; `GremlinError` for a text that is no type.
    fn canonical_input_type(&self, text: &str) -> Res<String>;
    fn virtual_type(&self, var: Handle) -> Res<String>;
    fn set_virtual_type(&self, var: Handle, input_type: &str) -> Res<()>;
    fn virtual_input_id(&self, var: Handle) -> Res<i64>;
    fn set_virtual_input_id(&self, var: Handle, id: i64) -> Res<()>;
    fn vjoy_id(&self, var: Handle) -> Res<i64>;
    fn set_vjoy_id(&self, var: Handle, id: i64) -> Res<()>;
}

static BACKEND: Mutex<Option<Arc<dyn ScriptsBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn ScriptsBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn ScriptsBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// ---- the list model ------------------------------------------------------------------------

/// What `ScriptListModel` tells Qt, in the order it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListSignal {
    LayoutAboutToChange,
    LayoutChanged,
    /// `beginRemoveRows(first, last)`.
    RemoveBegin(i32, i32),
    /// `endRemoveRows` (the rows are those of the begin).
    RemoveEnd(i32, i32),
    /// `dataChanged(first, last)`: rows `first` to `last` show other data.
    DataChanged(i32, i32),
}

/// A role's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Bool(bool),
    /// The variable models of the row: the kind of model and its variable.
    Variables(Vec<(Kind, Handle)>),
}

/// `ScriptListModel.rowCount`.
pub fn row_count(be: &dyn ScriptsBackend) -> i32 {
    be.script_count() as i32
}

/// `ScriptListModel.data`: a role that isn't one of the five is a `GremlinError`; a row
/// outside the list is Python's `IndexError`.
pub fn data(be: &dyn ScriptsBackend, row: usize, role: i32) -> Res<Option<Cell>> {
    let Some(name) = ROLES
        .iter()
        .enumerate()
        .find(|(i, _)| USER_ROLE + 1 + *i as i32 == role)
        .map(|(_, n)| *n)
    else {
        return Err(PyError::new(
            "GremlinError",
            format!("Invalid role {role} in ScriptListModel"),
        ));
    };
    Ok(Some(match name {
        "path" => Cell::Text(be.script_text(row, Field::Path)?),
        "name" => Cell::Text(be.script_text(row, Field::Name)?),
        "variables" => {
            let mut out = Vec::new();
            for var in be.script_variables(row)? {
                out.push((be.kind(var)?, var));
            }
            Cell::Variables(out)
        }
        "loadError" => Cell::Text(be.script_text(row, Field::LoadError)?),
        "starting" => Cell::Bool(be.script_starting(row)?),
        _ => return Ok(None),
    }))
}

/// `dataChanged` over every row, or nothing for an empty list.
fn all_rows_changed(be: &dyn ScriptsBackend, sink: &mut dyn FnMut(ListSignal)) {
    let count = row_count(be);
    if count > 0 {
        sink(ListSignal::DataChanged(0, count - 1));
    }
}

/// `_script_started`: a script's code finished starting (or the start limit passed).
pub fn script_started(be: &dyn ScriptsBackend, sink: &mut dyn FnMut(ListSignal)) {
    all_rows_changed(be, sink);
}

/// `addScript`: the list is laid out again around the add.
pub fn add_script(
    be: &dyn ScriptsBackend,
    qml_url: &str,
    sink: &mut dyn FnMut(ListSignal),
) -> Res<()> {
    sink(ListSignal::LayoutAboutToChange);
    be.add_script(qml_url)?;
    sink(ListSignal::LayoutChanged);
    Ok(())
}

/// `removeScript`: the row is looked up first (an unknown script is a `GremlinError` and
/// nothing is announced).
pub fn remove_script(
    be: &dyn ScriptsBackend,
    path: &str,
    name: &str,
    sink: &mut dyn FnMut(ListSignal),
) -> Res<()> {
    let index = be.index_of(path, name)?;
    sink(ListSignal::RemoveBegin(index, index));
    be.remove_script(path, name)?;
    sink(ListSignal::RemoveEnd(index, index));
    Ok(())
}

/// `renameScript`: the list is sorted again, so every row may show another script (GL-159).
pub fn rename_script(
    be: &dyn ScriptsBackend,
    path: &str,
    old_name: &str,
    new_name: &str,
    sink: &mut dyn FnMut(ListSignal),
) -> Res<()> {
    be.rename_script(path, old_name, new_name)?;
    all_rows_changed(be, sink);
    Ok(())
}

// ---- the variable models -------------------------------------------------------------------

/// The signals of a variable model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarSignal {
    /// The model's own `changed` (its value or label moved).
    Changed,
    /// `validityChanged` (`isValid` may have moved).
    ValidityChanged,
}

/// One variable model: its kind and the variable it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Variable {
    pub kind: Kind,
    pub var: Handle,
}

/// A read of a property that isn't one of the model's.
fn no_prop(kind: Kind, prop: &str) -> PyError {
    PyError::new(
        "AttributeError",
        format!("'{}' object has no attribute '{prop}'", kind.model_name()),
    )
}

impl Variable {
    pub fn new(kind: Kind, var: Handle) -> Variable {
        Variable { kind, var }
    }

    pub fn description(&self, be: &dyn ScriptsBackend) -> Res<String> {
        Ok(be.info(self.var)?.description)
    }

    pub fn name(&self, be: &dyn ScriptsBackend) -> Res<String> {
        Ok(be.info(self.var)?.name)
    }

    /// The QML `type`: the variable's `xml_tag`.
    pub fn tag(&self, be: &dyn ScriptsBackend) -> Res<String> {
        Ok(be.info(self.var)?.tag)
    }

    pub fn is_optional(&self, be: &dyn ScriptsBackend) -> Res<bool> {
        Ok(be.info(self.var)?.is_optional)
    }

    pub fn is_valid(&self, be: &dyn ScriptsBackend) -> Res<bool> {
        be.is_valid(self.var)
    }

    /// `evaluate_validity`.
    fn evaluate_validity(sink: &mut dyn FnMut(VarSignal)) {
        sink(VarSignal::ValidityChanged);
    }

    /// `value` of a bool, float, int, string, mode or selection model.
    pub fn value(&self, be: &dyn ScriptsBackend) -> Res<Val> {
        match self.kind {
            Kind::Bool | Kind::Float | Kind::Int | Kind::String | Kind::Mode | Kind::Selection => {
                be.value(self.var)
            }
            _ => Err(no_prop(self.kind, "value")),
        }
    }

    /// The `value` setter: written (and announced) only when it differs from what the
    /// variable holds; a float or int variable clamps what it is given, and the announcement
    /// follows the write even when the clamped value equals the old one.
    pub fn set_value(
        &self,
        be: &dyn ScriptsBackend,
        value: Val,
        sink: &mut dyn FnMut(VarSignal),
    ) -> Res<()> {
        if self.value(be)? != value {
            be.set_value(self.var, value)?;
            sink(VarSignal::Changed);
            Self::evaluate_validity(sink);
        }
        Ok(())
    }

    /// `minValue`, `maxValue` of a float or int model (both as floats).
    pub fn range(&self, be: &dyn ScriptsBackend) -> Res<(f64, f64)> {
        match self.kind {
            Kind::Float | Kind::Int => be.range(self.var),
            _ => Err(no_prop(self.kind, "minValue")),
        }
    }

    /// `options` of a selection model.
    pub fn options(&self, be: &dyn ScriptsBackend) -> Res<Vec<String>> {
        be.options(self.var)
    }

    /// `validTypes` of a logical device, physical input or vJoy input model.
    pub fn valid_types(&self, be: &dyn ScriptsBackend) -> Res<Vec<String>> {
        be.valid_types(self.var)
    }

    /// `label`.
    pub fn label(&self, be: &dyn ScriptsBackend) -> Res<String> {
        match self.kind {
            Kind::Keyboard => Ok(be
                .key_name(self.var)?
                .unwrap_or_else(|| "Record".to_owned())),
            Kind::LogicalDevice => be.ld_label(self.var),
            Kind::PhysicalInput => be.physical_label(self.var),
            Kind::VirtualInput => Ok("Bla 123".to_owned()),
            _ => Err(no_prop(self.kind, "label")),
        }
    }

    /// `updateKeyboard`: only the first event counts; none (Esc held) keeps the key.
    pub fn update_keyboard(
        &self,
        be: &dyn ScriptsBackend,
        events: &[KeyEvent],
        sink: &mut dyn FnMut(VarSignal),
    ) -> Res<()> {
        let Some(first) = events.first() else {
            return Ok(());
        };
        be.set_key(self.var, &first.identifier)?;
        sink(VarSignal::Changed);
        Self::evaluate_validity(sink);
        Ok(())
    }

    /// `updateJoystick`: only the first event counts; none (Esc held) keeps the input.
    pub fn update_joystick(
        &self,
        be: &dyn ScriptsBackend,
        events: &[JoystickEvent],
        sink: &mut dyn FnMut(VarSignal),
    ) -> Res<()> {
        let Some(first) = events.first() else {
            return Ok(());
        };
        be.set_physical(self.var, first)?;
        sink(VarSignal::Changed);
        Self::evaluate_validity(sink);
        Ok(())
    }

    /// `logicalInputIdentifier` read: the (type name, number) of the control shown; the
    /// model puts the Logical Device's guid in front.
    pub fn logical_input(&self, be: &dyn ScriptsBackend) -> Res<(String, i64)> {
        be.ld_shown(self.var)
    }

    /// `logicalInputIdentifier` write: a type the variable doesn't take is ignored, and
    /// only `changed` goes out (no `validityChanged`).
    pub fn set_logical_input(
        &self,
        be: &dyn ScriptsBackend,
        input_type: &str,
        input_id: i64,
        sink: &mut dyn FnMut(VarSignal),
    ) -> Res<()> {
        if be.ld_choose(self.var, input_type, input_id)? {
            sink(VarSignal::Changed);
        }
        Ok(())
    }
}

/// What an OSC input model keeps between calls: the permanent ids behind the options as they
/// stood at the last read of `options` or `currentIndex` (`select` takes its index in them).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OscState {
    uids: Vec<String>,
}

impl OscState {
    /// `options` (read again each time): the addresses, a missing input shown last.
    pub fn options(&mut self, var: Handle, be: &dyn ScriptsBackend) -> Res<Vec<String>> {
        let rows = be.osc_choices(var)?;
        self.uids = rows.iter().map(|(uid, _)| uid.clone()).collect();
        let mut labels: Vec<String> = rows.into_iter().map(|(_, label)| label).collect();
        if be.osc_is_missing(var)? {
            self.uids.push(be.osc_uid(var)?.unwrap_or_default());
            labels.push("(missing OSC input)".to_owned());
        }
        Ok(labels)
    }

    /// `currentIndex`: where the chosen input is in the options, -1 when it is not.
    pub fn current_index(&mut self, var: Handle, be: &dyn ScriptsBackend) -> Res<i32> {
        self.options(var, be)?;
        let uid = be.osc_uid(var)?;
        Ok(uid
            .and_then(|u| self.uids.iter().position(|x| *x == u))
            .map_or(-1, |i| i as i32))
    }

    /// `select`: picks the option at `index` (out of range, or the one already chosen:
    /// nothing).
    pub fn select(
        &self,
        var: Handle,
        be: &dyn ScriptsBackend,
        index: i32,
        sink: &mut dyn FnMut(VarSignal),
    ) -> Res<()> {
        let Some(uid) = usize::try_from(index).ok().and_then(|i| self.uids.get(i)) else {
            return Ok(());
        };
        if be.osc_uid(var)?.as_deref() == Some(uid.as_str()) {
            return Ok(());
        }
        be.set_osc_uid(var, uid)?;
        sink(VarSignal::Changed);
        sink(VarSignal::ValidityChanged);
        Ok(())
    }
}

impl Variable {
    /// `inputType` read (vJoy input).
    pub fn input_type(&self, be: &dyn ScriptsBackend) -> Res<String> {
        be.virtual_type(self.var)
    }

    /// `inputType` write: a text that is no type is the backend's `GremlinError`.
    pub fn set_input_type(
        &self,
        be: &dyn ScriptsBackend,
        text: &str,
        sink: &mut dyn FnMut(VarSignal),
    ) -> Res<()> {
        let wanted = be.canonical_input_type(text)?;
        if be.virtual_type(self.var)? != wanted {
            be.set_virtual_type(self.var, &wanted)?;
            sink(VarSignal::Changed);
            Self::evaluate_validity(sink);
        }
        Ok(())
    }

    pub fn input_id(&self, be: &dyn ScriptsBackend) -> Res<i64> {
        be.virtual_input_id(self.var)
    }

    pub fn set_input_id(
        &self,
        be: &dyn ScriptsBackend,
        id: i64,
        sink: &mut dyn FnMut(VarSignal),
    ) -> Res<()> {
        if be.virtual_input_id(self.var)? != id {
            be.set_virtual_input_id(self.var, id)?;
            sink(VarSignal::Changed);
            Self::evaluate_validity(sink);
        }
        Ok(())
    }

    pub fn vjoy_id(&self, be: &dyn ScriptsBackend) -> Res<i64> {
        be.vjoy_id(self.var)
    }

    pub fn set_vjoy_id(
        &self,
        be: &dyn ScriptsBackend,
        id: i64,
        sink: &mut dyn FnMut(VarSignal),
    ) -> Res<()> {
        if be.vjoy_id(self.var)? != id {
            be.set_vjoy_id(self.var, id)?;
            sink(VarSignal::Changed);
            Self::evaluate_validity(sink);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
