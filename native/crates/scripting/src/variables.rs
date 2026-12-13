// SPDX-License-Identifier: GPL-3.0-only

//! The 11 script variable classes of `gremlin.user_script`, as Rust classes.
//!
//! They mirror `gremlin/user_script.py` for what scripts read and set: the constructor
//! arguments, `name`, `description`, `is_optional`, `is_set`, `value` and the type's own
//! properties. Not here (the program reads them, scripts do not): `from_xml`, `to_xml`,
//! `swap_uuid`, `is_valid`, `valid_types`, `device_guid`.
//!
//! Each class reads its saved value (`ScriptServices::saved_values`, by variable name) when
//! it is constructed, so top-level code sees it, as Python's `_initialize_from_registry`
//! does. Decorators bind a callback to the variable: a physical input to its device input,
//! a keyboard variable to its key (no key: a no-op), a Logical Device or OSC variable to its
//! `uid` (the app resolves it; a variable with no `uid` is listed with `uid: None`, unbound).

use pyo3::exceptions::{PyIndexError, PyKeyError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::pyclass::PyClass;
use pyo3::pyclass_init::PyClassInitializer;
use pyo3::types::{PyDict, PyTuple};

use gremlin_core::event::InputType;
use gremlin_core::script_list::{Declared, Shape};

use crate::decorators::{self, FixedInput};
use crate::io::{LogicalInput, LogicalState, OscInput};
use crate::key::Key;
use crate::services::{
    logical_by_identifier, logical_by_uid, logical_first_or_create, osc_inputs,
    saved_value as saved,
};

/// Python's `AbstractVariable`: the fields every variable has.
#[pyclass(subclass, module = "gremlin.user_script", name = "AbstractVariable")]
pub struct AbstractVariable {
    #[pyo3(get, set)]
    name: Option<String>,
    #[pyo3(get, set)]
    description: String,
    #[pyo3(get, set)]
    is_optional: bool,
    #[pyo3(get, set)]
    is_set: bool,
}

impl AbstractVariable {
    fn make(name: Option<String>, description: String, is_optional: bool) -> Self {
        Self {
            name,
            description,
            is_optional,
            is_set: false,
        }
    }
}

#[pymethods]
impl AbstractVariable {
    #[new]
    #[pyo3(signature = (name=None, description=String::new(), is_optional=true))]
    fn new(name: Option<String>, description: String, is_optional: bool) -> Self {
        Self::make(name, description, is_optional)
    }

    /// Abstract: every concrete variable class has its own `value`.
    #[getter]
    fn value(&self) -> PyResult<Py<PyAny>> {
        Err(pyo3::exceptions::PyNotImplementedError::new_err(
            "AbstractVariable has no value",
        ))
    }

    #[setter]
    fn set_value(&self, _value: Bound<'_, PyAny>) -> PyResult<()> {
        Err(pyo3::exceptions::PyNotImplementedError::new_err(
            "AbstractVariable has no value",
        ))
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "abstract"
    }
}

fn sub<T: PyClass<BaseType = AbstractVariable>>(
    sub: T,
    base: AbstractVariable,
) -> PyClassInitializer<T> {
    PyClassInitializer::from(base).add_subclass(sub)
}

/// `gremlin.user_script.clamp_value`.
#[pyfunction]
pub fn clamp_value(value: f64, min_val: f64, max_val: f64) -> f64 {
    let (lo, hi) = if min_val > max_val {
        (max_val, min_val)
    } else {
        (min_val, max_val)
    };
    hi.min(lo.max(value))
}

/// `@variable.decorator(mode)` for a variable with nothing to bind.
#[pyclass(frozen)]
struct NoDecorator;

#[pymethods]
impl NoDecorator {
    fn __call__(&self, callback: Py<PyAny>) -> Py<PyAny> {
        callback
    }
}

/// The decorator of an input variable: hands the callback, the variable and its mode
/// variable to the host's registry. The host reads the variable's input and mode when the
/// callbacks are listed, so values applied after the script loaded are what it sees.
#[pyclass(frozen)]
struct BindDecorator {
    register: Py<PyAny>,
    variable: Py<PyAny>,
    mode: Py<PyAny>,
}

#[pymethods]
impl BindDecorator {
    fn __call__(&self, py: Python<'_>, callback: Py<PyAny>) -> PyResult<Py<PyAny>> {
        self.register.call1(
            py,
            (
                callback.clone_ref(py),
                self.variable.clone_ref(py),
                self.mode.clone_ref(py),
            ),
        )?;
        Ok(callback)
    }
}

fn bind_decorator(variable: &Bound<'_, PyAny>, mode: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let py = variable.py();
    let register = py.import("gremlin.user_script")?.getattr("_register")?;
    if register.is_none() || !register.call_method0("active")?.is_truthy()? {
        return Err(PyRuntimeError::new_err(
            "a decorator only works while the script loads",
        ));
    }
    let decorator = BindDecorator {
        register: register.unbind(),
        variable: variable.clone().unbind(),
        mode: mode.clone().unbind(),
    };
    Ok(Py::new(py, decorator)?.into_any())
}

fn no_decorator(py: Python<'_>) -> PyResult<Py<PyAny>> {
    Ok(Py::new(py, NoDecorator)?.into_any())
}

/// The `InputType` members a variable accepts, in the order given.
fn valid_type_list(valid_types: &Bound<'_, PyAny>) -> PyResult<Vec<Py<PyAny>>> {
    let types: Vec<Py<PyAny>> = valid_types.extract()?;
    if types.is_empty() {
        return Err(PyIndexError::new_err("valid_types is empty"));
    }
    Ok(types)
}

/// `gremlin.error.PluginError(text)` as the error to raise (a `ValueError` if the class is
/// not there).
fn plugin_error(py: Python<'_>, text: String) -> PyErr {
    match py
        .import("gremlin.error")
        .and_then(|m| m.getattr("PluginError"))
        .and_then(|c| c.call1((text.clone(),)))
    {
        Ok(error) => PyErr::from_value(error),
        Err(_) => PyValueError::new_err(text),
    }
}

/// The member names (`JoystickAxis`, ...) of the `InputType`s a variable accepts.
fn type_names(py: Python<'_>, types: &[Py<PyAny>]) -> PyResult<Vec<String>> {
    types
        .iter()
        .map(|t| t.bind(py).getattr("name")?.extract())
        .collect()
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="BoolVariable")]
pub struct BoolVariable {
    #[pyo3(get, set)]
    value: bool,
}

#[pymethods]
impl BoolVariable {
    #[new]
    fn new(
        name: String,
        description: String,
        is_optional: bool,
        initial_value: bool,
    ) -> PyClassInitializer<Self> {
        let value = match saved(&name) {
            Some(ScriptValue::Bool(v)) => v,
            _ => initial_value,
        };
        sub(
            Self { value },
            AbstractVariable::make(Some(name), description, is_optional),
        )
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "bool"
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="FloatVariable")]
pub struct FloatVariable {
    value: f64,
    min_value: f64,
    max_value: f64,
}

#[pymethods]
impl FloatVariable {
    #[new]
    fn new(
        name: String,
        description: String,
        is_optional: bool,
        initial_value: f64,
        min_value: f64,
        max_value: f64,
    ) -> PyClassInitializer<Self> {
        let mut var = Self {
            value: initial_value,
            min_value,
            max_value,
        };
        match saved(&name) {
            Some(ScriptValue::Float(v)) => var.set_value(v),
            Some(ScriptValue::Int(v)) => var.set_value(v as f64),
            _ => {}
        }
        sub(
            var,
            AbstractVariable::make(Some(name), description, is_optional),
        )
    }

    #[getter]
    fn value(&self) -> f64 {
        self.value
    }

    #[setter]
    fn set_value(&mut self, value: f64) {
        self.value = clamp_value(value, self.min_value, self.max_value);
    }

    #[getter]
    fn min_value(&self) -> f64 {
        self.min_value
    }

    #[getter]
    fn max_value(&self) -> f64 {
        self.max_value
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "float"
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="IntegerVariable")]
pub struct IntegerVariable {
    value: i64,
    min_value: i64,
    max_value: i64,
}

#[pymethods]
impl IntegerVariable {
    #[new]
    fn new(
        name: String,
        description: String,
        is_optional: bool,
        initial_value: i64,
        min_value: i64,
        max_value: i64,
    ) -> PyClassInitializer<Self> {
        let mut var = Self {
            value: initial_value,
            min_value,
            max_value,
        };
        if let Some(ScriptValue::Int(v)) = saved(&name) {
            var.set_value(v);
        }
        sub(
            var,
            AbstractVariable::make(Some(name), description, is_optional),
        )
    }

    #[getter]
    fn value(&self) -> i64 {
        self.value
    }

    #[setter]
    fn set_value(&mut self, value: i64) {
        let (lo, hi) = if self.min_value > self.max_value {
            (self.max_value, self.min_value)
        } else {
            (self.min_value, self.max_value)
        };
        self.value = value.clamp(lo, hi);
    }

    #[getter]
    fn min_value(&self) -> i64 {
        self.min_value
    }

    #[getter]
    fn max_value(&self) -> i64 {
        self.max_value
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "integer"
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="StringVariable")]
pub struct StringVariable {
    #[pyo3(get, set)]
    value: String,
}

#[pymethods]
impl StringVariable {
    #[new]
    fn new(
        name: String,
        description: String,
        is_optional: bool,
        initial_value: String,
    ) -> PyClassInitializer<Self> {
        let value = match saved(&name) {
            Some(ScriptValue::Text(v)) => v,
            _ => initial_value,
        };
        sub(
            Self { value },
            AbstractVariable::make(Some(name), description, is_optional),
        )
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "string"
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="SelectionVariable")]
pub struct SelectionVariable {
    options: Vec<String>,
    index: usize,
}

#[pymethods]
impl SelectionVariable {
    #[new]
    #[pyo3(signature = (name, description, is_optional, option_list, default_index=0))]
    fn new(
        py: Python<'_>,
        name: String,
        description: String,
        is_optional: bool,
        option_list: Vec<String>,
        default_index: i64,
    ) -> PyResult<PyClassInitializer<Self>> {
        let mut index = usize::try_from(default_index)
            .ok()
            .filter(|i| *i < option_list.len())
            .ok_or_else(|| {
                plugin_error(
                    py,
                    format!(
                        "Default index {default_index} is out of range for option list of length {} \
                         for selection variable '{name}'",
                        option_list.len()
                    ),
                )
            })?;
        // Saved as an index (`_from_xml`, user_script.py:1642); one out of range is ignored
        // with a warning (`_set_current_index`).
        if let Some(ScriptValue::Selection(saved_index)) = saved(&name) {
            match usize::try_from(saved_index)
                .ok()
                .filter(|i| *i < option_list.len())
            {
                Some(i) => index = i,
                None => log::warn!(
                    target: "system",
                    "Ignoring invalid index {saved_index} for selection variable '{name}'"
                ),
            }
        }
        Ok(sub(
            Self {
                options: option_list,
                index,
            },
            AbstractVariable::make(Some(name), description, is_optional),
        ))
    }

    #[getter]
    fn options(&self) -> Vec<String> {
        self.options.clone()
    }

    #[getter]
    fn value(&self) -> String {
        self.options[self.index].clone()
    }

    #[setter]
    fn set_value(&mut self, value: &str) -> PyResult<()> {
        self.index = self
            .options
            .iter()
            .position(|o| o == value)
            .ok_or_else(|| PyValueError::new_err(format!("{value:?} is not in the option list")))?;
        Ok(())
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "selection"
    }
}

impl SelectionVariable {
    /// `_set_current_index`: an index out of range is ignored with a warning.
    fn set_index(&mut self, index: i64) {
        match usize::try_from(index)
            .ok()
            .filter(|i| *i < self.options.len())
        {
            Some(i) => self.index = i,
            None => log::warn!(
                target: "system",
                "Ignoring invalid index {index} for selection variable"
            ),
        }
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="ModeVariable")]
pub struct ModeVariable {
    mode: String,
}

#[pymethods]
impl ModeVariable {
    #[new]
    fn new(name: String, description: String, is_optional: bool) -> PyClassInitializer<Self> {
        let mode = match saved(&name) {
            Some(ScriptValue::Mode(v)) => v,
            _ => "Default".into(),
        };
        sub(
            Self { mode },
            AbstractVariable::make(Some(name), description, is_optional),
        )
    }

    #[getter]
    fn value(&self) -> String {
        self.mode.clone()
    }

    #[setter]
    fn set_value(&mut self, value: String) {
        self.mode = value;
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "mode"
    }
}

/// The `Key` a saved keyboard value stands for.
fn key_object(py: Python<'_>, value: &ScriptValue) -> Option<Py<PyAny>> {
    let ScriptValue::Keyboard {
        name,
        scan_code,
        is_extended,
        virtual_code,
    } = value
    else {
        return None;
    };
    let key = Key::new(name.clone(), *scan_code, *is_extended, *virtual_code);
    Py::new(py, key).ok().map(Py::into_any)
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="KeyboardVariable")]
pub struct KeyboardVariable {
    #[pyo3(get, set)]
    value: Option<Py<PyAny>>,
}

#[pymethods]
impl KeyboardVariable {
    #[new]
    fn new(
        py: Python<'_>,
        name: String,
        description: String,
        is_optional: bool,
    ) -> PyClassInitializer<Self> {
        let value = saved(&name).and_then(|v| key_object(py, &v));
        sub(
            Self { value },
            AbstractVariable::make(Some(name), description, is_optional),
        )
    }

    /// With a key: `keyboard(key, mode)`; without one, a no-op.
    fn decorator(&self, py: Python<'_>, mode: PyRef<'_, ModeVariable>) -> PyResult<Py<PyAny>> {
        match &self.value {
            None => no_decorator(py),
            Some(key) => Ok(py
                .import("gremlin.user_script")?
                .getattr("keyboard")?
                .call1((key.bind(py), mode.mode.as_str()))?
                .unbind()),
        }
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "keyboard"
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="LogicalDeviceVariable")]
pub struct LogicalDeviceVariable {
    #[pyo3(get, set)]
    uid: Option<String>,
    /// `_identifier`: the type (an `InputType` member name) and number last known for the
    /// control; none when the Logical Device had no control to start from.
    identifier: Option<(String, i64)>,
    /// The first of `valid_types`: the type the control has until the app resolves `uid`.
    input_type: Py<PyAny>,
    /// Every type it accepts, as `InputType` member names.
    valid_types: Vec<String>,
}

/// The `Identifier(type=.., id=..)` tuple of `LogicalDevice.Input`.
fn logical_identifier<'py>(
    py: Python<'py>,
    input_type: &str,
    input_id: i64,
) -> PyResult<Bound<'py, PyAny>> {
    py.import("gremlin.logical_device")?
        .getattr("LogicalRows")?
        .getattr("Input")?
        .getattr("Identifier")?
        .call1((input_type_member(py, input_type)?, input_id))
}

/// A control's state as the script's object holds it: a float, a bool or a `HatDirection`.
fn state_object<'py>(py: Python<'py>, state: &LogicalState) -> PyResult<Bound<'py, PyAny>> {
    Ok(match *state {
        LogicalState::Axis(value) => value.into_pyobject(py)?.into_any(),
        LogicalState::Button(value) => value.into_pyobject(py)?.to_owned().into_any(),
        LogicalState::Hat(x, y) => py
            .import("gremlin.types")?
            .getattr("HatDirection")?
            .call1(((i64::from(x), i64::from(y)),))?,
    })
}

/// A script's `LogicalDevice.Input` (`Axis`, `Button` or `Hat`) for one control. The stub's
/// `_live` gives the one object a uid has, so the object stays the same one, and its attributes
/// ask `_host_row` each time they are read.
fn logical_object(py: Python<'_>, row: &LogicalInput) -> PyResult<Py<PyAny>> {
    let class = match row.state {
        LogicalState::Axis(_) => "Axis",
        LogicalState::Button(_) => "Button",
        LogicalState::Hat(..) => "Hat",
    };
    Ok(py
        .import("gremlin.logical_device")?
        .getattr("_live")?
        .call1((
            class,
            row.label.as_str(),
            row.input_id,
            row.uid.as_str(),
            state_object(py, &row.state)?,
            row.user_label.as_str(),
            row.group.as_str(),
            row.hide_system,
        ))?
        .unbind())
}

/// What the Logical Device holds now for the control `uid`, for a script's object to read
/// (`label`, `user_label`, `group`, `hide_system`, the value); none when the control is gone.
#[pyfunction]
pub(crate) fn _host_row(py: Python<'_>, uid: &str) -> PyResult<Option<Py<PyAny>>> {
    let Some(row) = logical_by_uid(uid) else {
        return Ok(None);
    };
    let state = state_object(py, &row.state)?;
    let tuple = (row.label, row.user_label, row.group, row.hide_system, state).into_pyobject(py)?;
    Ok(Some(tuple.into_any().unbind()))
}

impl LogicalDeviceVariable {
    /// `_current()`: the control `uid` names now, else the number last known for it.
    fn current(&self) -> Option<(String, i64)> {
        if let Some(row) = self.uid.as_deref().and_then(logical_by_uid) {
            return Some((row.input_type, row.input_id));
        }
        self.identifier.clone()
    }
}

#[pymethods]
impl LogicalDeviceVariable {
    #[new]
    fn new(
        py: Python<'_>,
        name: String,
        description: String,
        is_optional: bool,
        valid_types: &Bound<'_, PyAny>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let valid_types = valid_type_list(valid_types)?;
        let names = type_names(py, &valid_types)?;
        // The control it starts from: the Logical Device's first of its types, a new one when
        // there is none (`inputs[0]`).
        let first = logical_first_or_create(&names);
        // What the profile saved replaces both (`_initialize_from_registry`).
        let (uid, identifier) = match saved(&name) {
            Some(ScriptValue::Logical {
                uid,
                input_type,
                input_id,
            }) => (
                Some(uid).filter(|u| !u.is_empty()),
                Some((input_type, input_id)),
            ),
            _ => (
                first.as_ref().map(|row| row.uid.clone()),
                first.map(|row| (row.input_type, row.input_id)),
            ),
        };
        Ok(sub(
            Self {
                uid,
                identifier,
                input_type: valid_types[0].clone_ref(py),
                valid_types: names,
            },
            AbstractVariable::make(Some(name), description, is_optional),
        ))
    }

    /// The stored uid names a control the Logical Device doesn't have.
    fn is_missing(&self) -> bool {
        self.uid
            .as_deref()
            .is_some_and(|uid| logical_by_uid(uid).is_none())
    }

    /// The control exists: not missing, and the Logical Device has the number `_current()` names.
    fn is_valid(&self) -> bool {
        !self.is_missing()
            && self
                .current()
                .is_some_and(|(kind, id)| logical_by_identifier(&kind, id).is_some())
    }

    /// The named control (`LogicalDevice()[self._current()]`): a `KeyError` when the Logical
    /// Device has no control with the number last known either.
    #[getter]
    fn value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let Some((input_type, input_id)) = self.current() else {
            return Err(PyKeyError::new_err(py.None()));
        };
        match logical_by_identifier(&input_type, input_id) {
            Some(row) => logical_object(py, &row),
            None => Err(PyKeyError::new_err(
                logical_identifier(py, &input_type, input_id)?.unbind(),
            )),
        }
    }

    /// An `Identifier` (or a control): the variable names that control from now on.
    #[setter]
    fn set_value(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let input_type: String = value.getattr("type")?.getattr("name")?.extract()?;
        let input_id: i64 = value.getattr("id")?.extract()?;
        self.uid = logical_by_identifier(&input_type, input_id).map(|row| row.uid);
        self.identifier = Some((input_type, input_id));
        Ok(())
    }

    /// `create_decorator(mode)`: the Logical Device's decorators when the control exists
    /// (`is_valid()`), the invalid ones otherwise, a missing control included.
    fn create_decorator<'py>(&self, py: Python<'py>, mode: &str) -> PyResult<Bound<'py, PyAny>> {
        if self.is_valid() {
            decorators::joystick_decorator(
                py,
                "Logical Device",
                gremlin_core::event::UUID_LOGICAL_DEVICE,
                mode,
            )
        } else {
            decorators::invalid(py)
        }
    }

    /// Binds the callback to the control `uid` names (button, axis or hat).
    fn decorator(slf: &Bound<'_, Self>, mode: &Bound<'_, ModeVariable>) -> PyResult<Py<PyAny>> {
        let type_name: String = slf
            .borrow()
            .input_type
            .bind(slf.py())
            .getattr("name")?
            .extract()?;
        check_bindable(&type_name)?;
        bind_decorator(slf.as_any(), mode.as_any())
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "logical-device"
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="OscInputVariable")]
pub struct OscInputVariable {
    uid: Option<String>,
    /// The first of `valid_types`: the type the input has until the app resolves `uid`.
    input_type: Py<PyAny>,
    /// Every type it accepts, as `InputType` member names.
    valid_types: Vec<String>,
}

/// A script's `OscRow` for one of OSC's inputs.
fn osc_row(py: Python<'_>, row: &OscInput) -> PyResult<Py<PyAny>> {
    let class = py.import("gremlin.osc_rows")?.getattr("OscRow")?;
    let fields = PyDict::new(py);
    fields.set_item("mode", row.mode.as_str())?;
    fields.set_item("cmd_mode", row.cmd_mode.as_str())?;
    fields.set_item("data", row.data.clone())?;
    fields.set_item("source", row.source)?;
    fields.set_item("range_min", row.range_min)?;
    fields.set_item("range_max", row.range_max)?;
    fields.set_item("trigger", row.trigger)?;
    fields.set_item("delay_ms", row.delay_ms)?;
    fields.set_item("enc_format", row.enc_format.as_str())?;
    fields.set_item("enc_step", row.enc_step)?;
    fields.set_item("enc_output", row.enc_output.as_str())?;
    fields.set_item("invert", row.invert)?;
    fields.set_item("deadzone", row.deadzone)?;
    fields.set_item("enc_accel", row.enc_accel.as_str())?;
    Ok(class
        .call(
            (
                row.uid.as_str(),
                input_type_member(py, &row.input_type)?,
                row.input_id,
                row.label.as_str(),
            ),
            Some(&fields),
        )?
        .unbind())
}

impl OscInputVariable {
    /// The input `uid` names now (`OscDevice().rows.by_uid`).
    fn row(&self) -> Option<OscInput> {
        let uid = self.uid.as_deref()?;
        osc_inputs().into_iter().find(|row| row.uid == uid)
    }
}

#[pymethods]
impl OscInputVariable {
    #[new]
    #[pyo3(signature = (name, description, is_optional, valid_types=None))]
    fn new(
        py: Python<'_>,
        name: String,
        description: String,
        is_optional: bool,
        valid_types: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let (input_type, names) = match valid_types {
            Some(types) => {
                let list = valid_type_list(types)?;
                (list[0].clone_ref(py), type_names(py, &list)?)
            }
            // Python's default is [JoystickAxis, JoystickButton].
            None => (
                input_type_member(py, "JoystickAxis")?.unbind(),
                vec!["JoystickAxis".to_owned(), "JoystickButton".to_owned()],
            ),
        };
        let uid = match saved(&name) {
            Some(ScriptValue::Uid(uid)) => Some(uid).filter(|u| !u.is_empty()),
            _ => None,
        };
        Ok(sub(
            Self {
                uid,
                input_type,
                valid_types: names,
            },
            AbstractVariable::make(Some(name), description, is_optional),
        ))
    }

    /// Permanent id of the chosen OSC input (`None`: none chosen).
    #[getter]
    fn uid(&self) -> Option<String> {
        self.uid.clone()
    }

    #[setter]
    fn set_uid(&mut self, value: Option<String>) {
        self.uid = value.filter(|u| !u.is_empty());
    }

    /// The chosen OSC input, `None` when none is chosen or it is gone.
    #[getter]
    fn value(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.row().map(|row| osc_row(py, &row)).transpose()
    }

    /// An `OscRow` (its `uid`), the `uid` text, or `None`.
    #[setter]
    fn set_value(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let class = value.py().import("gremlin.osc_rows")?.getattr("OscRow")?;
        let uid: Option<String> = if value.is_instance(&class)? {
            value.getattr("uid")?.extract()?
        } else {
            value.extract()?
        };
        self.uid = uid.filter(|u| !u.is_empty());
        Ok(())
    }

    #[getter]
    fn valid_types(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.valid_types
            .iter()
            .map(|name| Ok(input_type_member(py, name)?.unbind()))
            .collect()
    }

    /// The OSC inputs this variable can name, by address.
    fn choices(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        let mut rows: Vec<OscInput> = osc_inputs()
            .into_iter()
            .filter(|row| self.valid_types.contains(&row.input_type))
            .collect();
        rows.sort_by_cached_key(|row| gremlin_core::pytext::casefold(&row.label));
        rows.iter().map(|row| osc_row(py, row)).collect()
    }

    /// The stored uid names an OSC input that no longer exists.
    fn is_missing(&self) -> bool {
        self.uid.is_some() && self.row().is_none()
    }

    fn is_valid(&self) -> bool {
        self.row()
            .is_some_and(|row| self.valid_types.contains(&row.input_type))
    }

    /// `create_decorator(mode)`: OSC's own device.
    fn create_decorator<'py>(&self, py: Python<'py>, mode: &str) -> PyResult<Bound<'py, PyAny>> {
        decorators::joystick_decorator(py, "OSC", gremlin_core::modules::UUID_OSC, mode)
    }

    /// Binds the callback to the OSC input `uid` names; with none chosen the callback is
    /// listed unbound (`uid` `None`), as Python returns a no-op decorator.
    fn decorator(slf: &Bound<'_, Self>, mode: &Bound<'_, ModeVariable>) -> PyResult<Py<PyAny>> {
        bind_decorator(slf.as_any(), mode.as_any())
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "osc-input"
    }
}

fn check_bindable(type_name: &str) -> PyResult<()> {
    if matches!(type_name, "JoystickButton" | "JoystickAxis" | "JoystickHat") {
        Ok(())
    } else {
        Err(PyValueError::new_err(format!(
            "Received invalid input type '{type_name}'"
        )))
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="PhysicalInputVariable")]
pub struct PhysicalInputVariable {
    device_guid: Option<Py<PyAny>>,
    input_type: Py<PyAny>,
    input_id: i64,
    valid_types: Vec<String>,
}

#[pymethods]
impl PhysicalInputVariable {
    #[new]
    fn new(
        py: Python<'_>,
        name: String,
        description: String,
        is_optional: bool,
        valid_types: &Bound<'_, PyAny>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let valid_types = valid_type_list(valid_types)?;
        let mut var = Self {
            device_guid: None,
            input_type: valid_types[0].clone_ref(py),
            input_id: 1,
            valid_types: type_names(py, &valid_types)?,
        };
        if let Some(ScriptValue::Physical {
            device_guid,
            input_type,
            input_id,
        }) = saved(&name)
        {
            if let Ok((guid, kind)) = physical_parts(py, &device_guid, &input_type) {
                var.device_guid = Some(guid);
                var.input_type = kind;
                var.input_id = input_id;
            }
        }
        Ok(sub(
            var,
            AbstractVariable::make(Some(name), description, is_optional),
        ))
    }

    #[getter]
    fn input_type(&self, py: Python<'_>) -> Py<PyAny> {
        self.input_type.clone_ref(py)
    }

    #[getter]
    fn input_id(&self) -> i64 {
        self.input_id
    }

    /// `(device_guid, input_type, input_id)`.
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let guid = match &self.device_guid {
            Some(g) => g.clone_ref(py),
            None => py.None(),
        };
        PyTuple::new(
            py,
            [
                guid,
                self.input_type.clone_ref(py),
                self.input_id.into_pyobject(py)?.into_any().unbind(),
            ],
        )
    }

    #[setter]
    fn set_value(&mut self, value: (Py<PyAny>, Py<PyAny>, i64)) {
        self.device_guid = Some(value.0);
        self.input_type = value.1;
        self.input_id = value.2;
    }

    fn decorator(slf: &Bound<'_, Self>, mode: &Bound<'_, ModeVariable>) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let type_name: String = slf
            .borrow()
            .input_type
            .bind(py)
            .getattr("name")?
            .extract()?;
        check_bindable(&type_name)?;
        bind_decorator(slf.as_any(), mode.as_any())
    }

    /// `create_decorator(mode)`: the decorators of the input named now; a variable with no
    /// valid input gets the invalid ones.
    fn create_decorator<'py>(&self, py: Python<'py>, mode: &str) -> PyResult<Bound<'py, PyAny>> {
        let type_name: String = self.input_type.bind(py).getattr("name")?.extract()?;
        let valid = self.device_guid.is_some() && self.valid_types.contains(&type_name);
        match (&self.device_guid, valid) {
            (Some(guid), true) => decorators::joystick_decorator(
                py,
                "device name",
                &guid.bind(py).str()?.to_string(),
                mode,
            ),
            _ => decorators::invalid(py),
        }
    }

    /// The device the input is on, once a value has been set.
    #[getter]
    fn device_guid(&self, py: Python<'_>) -> Py<PyAny> {
        match &self.device_guid {
            Some(g) => g.clone_ref(py),
            None => py.None(),
        }
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "physical-input"
    }
}

#[pyclass(extends=AbstractVariable, module="gremlin.user_script", name="VirtualInputVariable")]
pub struct VirtualInputVariable {
    input_type: Py<PyAny>,
    #[pyo3(get)]
    vjoy_id: i64,
    #[pyo3(get)]
    input_id: i64,
    valid_types: Vec<String>,
}

#[pymethods]
impl VirtualInputVariable {
    #[new]
    fn new(
        py: Python<'_>,
        name: String,
        description: String,
        is_optional: bool,
        valid_types: &Bound<'_, PyAny>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let valid_types = valid_type_list(valid_types)?;
        let mut var = Self {
            input_type: valid_types[0].clone_ref(py),
            vjoy_id: 1,
            input_id: 1,
            valid_types: type_names(py, &valid_types)?,
        };
        if let Some(ScriptValue::VJoy {
            vjoy_id,
            input_type,
            input_id,
        }) = saved(&name)
        {
            if let Ok(kind) = input_type_member(py, &input_type) {
                var.vjoy_id = vjoy_id;
                var.input_type = kind.unbind();
                var.input_id = input_id;
            }
        }
        Ok(sub(
            var,
            AbstractVariable::make(Some(name), description, is_optional),
        ))
    }

    #[getter]
    fn input_type(&self, py: Python<'_>) -> Py<PyAny> {
        self.input_type.clone_ref(py)
    }

    /// Nothing to read or set: a vJoy variable names an output.
    #[getter]
    fn value(&self) -> Option<bool> {
        None
    }

    #[setter]
    fn set_value(&self, _value: Bound<'_, PyAny>) {}

    /// Writes `value` to the vJoy output this variable names, through the host's `ScriptIo`
    /// (the host puts the `vjoy` object in `gremlin.user_script._vjoy` during a callback).
    fn remap(&self, py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let target = py.import("gremlin.user_script")?.getattr("_vjoy")?;
        if target.is_none() {
            return Err(PyRuntimeError::new_err("no vJoy output is connected"));
        }
        let type_name: String = self.input_type.bind(py).getattr("name")?.extract()?;
        let device = target.get_item(self.vjoy_id)?;
        match type_name.as_str() {
            "JoystickButton" => device
                .call_method1("button", (self.input_id,))?
                .setattr("is_pressed", value.is_truthy()?),
            "JoystickAxis" => device
                .call_method1("axis", (self.input_id,))?
                .setattr("value", value),
            "JoystickHat" => device
                .call_method1("hat", (self.input_id,))?
                .setattr("direction", value),
            _ => Err(PyValueError::new_err(format!(
                "Received invalid input type '{type_name}'"
            ))),
        }
    }

    #[classattr]
    fn xml_tag() -> &'static str {
        "vjoy"
    }
}

/// A saved value for one script variable, as the profile holds it (Python reads these in
/// `Script._apply_saved`). The variant must fit the variable's class.
#[derive(Debug, Clone, PartialEq)]
pub enum ScriptValue {
    /// `BoolVariable`.
    Bool(bool),
    /// `IntegerVariable`, or a `FloatVariable` (Python reads a float or an int for it).
    Int(i64),
    /// `FloatVariable`.
    Float(f64),
    /// `StringVariable`.
    Text(String),
    /// `SelectionVariable`: the saved index into the script's own option list.
    Selection(i64),
    /// `ModeVariable`.
    Mode(String),
    /// `PhysicalInputVariable`: the device's GUID text, an `InputType` member name, the id.
    Physical {
        device_guid: String,
        input_type: String,
        input_id: i64,
    },
    /// `VirtualInputVariable`: the vJoy device, an `InputType` member name, the id.
    VJoy {
        vjoy_id: i64,
        input_type: String,
        input_id: i64,
    },
    /// `OscInputVariable`: the saved input's uid.
    Uid(String),
    /// `LogicalDeviceVariable`: the saved uid (empty: none) and the type (an `InputType` member
    /// name) and number it names now, or the saved ones when the Logical Device has no such
    /// control (`_from_xml`'s `_identifier`).
    Logical {
        uid: String,
        input_type: String,
        input_id: i64,
    },
    /// `KeyboardVariable`: the saved key (the app looks it up from the saved scan code).
    Keyboard {
        name: String,
        scan_code: i64,
        is_extended: bool,
        virtual_code: i64,
    },
}

impl ScriptValue {
    fn tag(&self) -> &'static str {
        match self {
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::Text(_) => "string",
            Self::Selection(_) => "selection",
            Self::Mode(_) => "mode",
            Self::Physical { .. } => "physical-input",
            Self::VJoy { .. } => "vjoy",
            Self::Uid(_) => "osc-input",
            Self::Logical { .. } => "logical-device",
            Self::Keyboard { .. } => "keyboard",
        }
    }
}

pub(crate) fn input_type_member<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    py.import("gremlin.types")?
        .getattr("InputType")?
        .get_item(name)
}

/// A device GUID and an `InputType` member from their text.
fn physical_parts(
    py: Python<'_>,
    device_guid: &str,
    input_type: &str,
) -> PyResult<(Py<PyAny>, Py<PyAny>)> {
    let guid = py.import("uuid")?.getattr("UUID")?.call1((device_guid,))?;
    Ok((guid.unbind(), input_type_member(py, input_type)?.unbind()))
}

/// The variable's `name`, or `None` when `var` is no script variable.
pub fn variable_name(var: &Bound<'_, PyAny>) -> Option<String> {
    let base = var.cast::<AbstractVariable>().ok()?;
    base.borrow().name.clone()
}

/// What a bound input variable names, for the callback list.
pub struct InputSource {
    pub kind: InputKind,
    /// `InputType` member name (for Logical Device and OSC: the first valid type).
    pub input_type: String,
    pub input_id: i64,
    pub device_guid: Option<String>,
    pub uid: Option<String>,
}

/// Which variable class a callback was bound from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Physical,
    LogicalDevice,
    Osc,
}

/// Reads the input an input variable (`PhysicalInputVariable`, `LogicalDeviceVariable` or
/// `OscInputVariable`) names now.
pub fn input_source(var: &Bound<'_, PyAny>) -> PyResult<InputSource> {
    let py = var.py();
    let type_name = |t: &Py<PyAny>| -> PyResult<String> { t.bind(py).getattr("name")?.extract() };
    if let Ok(fixed) = var.cast::<FixedInput>() {
        let f = fixed.get();
        return Ok(InputSource {
            kind: InputKind::Physical,
            input_type: type_name(&f.input_type)?,
            input_id: f.input_id,
            device_guid: Some(f.device_guid.clone()),
            uid: None,
        });
    }
    if let Ok(physical) = var.cast::<PhysicalInputVariable>() {
        let p = physical.borrow();
        return Ok(InputSource {
            kind: InputKind::Physical,
            input_type: type_name(&p.input_type)?,
            input_id: p.input_id,
            device_guid: match &p.device_guid {
                Some(g) => Some(g.bind(py).str()?.to_string()),
                None => None,
            },
            uid: None,
        });
    }
    if let Ok(logical) = var.cast::<LogicalDeviceVariable>() {
        let l = logical.borrow();
        return Ok(InputSource {
            kind: InputKind::LogicalDevice,
            input_type: type_name(&l.input_type)?,
            input_id: 0,
            device_guid: None,
            uid: l.uid.clone(),
        });
    }
    if let Ok(osc) = var.cast::<OscInputVariable>() {
        let o = osc.borrow();
        return Ok(InputSource {
            kind: InputKind::Osc,
            input_type: type_name(&o.input_type)?,
            input_id: 0,
            device_guid: None,
            uid: o.uid.clone(),
        });
    }
    Err(PyValueError::new_err("not an input variable"))
}

/// An `InputType` member name as the program's type.
fn member_type(name: &str) -> Option<InputType> {
    Some(match name {
        "JoystickAxis" => InputType::JoystickAxis,
        "JoystickButton" => InputType::JoystickButton,
        "JoystickHat" => InputType::JoystickHat,
        "Keyboard" => InputType::Keyboard,
        "Mouse" => InputType::Mouse,
        "VirtualButton" => InputType::VirtualButton,
        "Invalid" => InputType::Invalid,
        _ => return None,
    })
}

fn member_types(names: &[String]) -> Vec<InputType> {
    names.iter().filter_map(|n| member_type(n)).collect()
}

/// What a script variable declares (its class, name, description and own arguments, with
/// the defaults it was built with), or `None` for something that is no script variable.
pub fn declare(var: &Bound<'_, PyAny>) -> Option<Declared> {
    let base = var.cast::<AbstractVariable>().ok()?.borrow();
    let name = base.name.clone()?;
    let description = base.description.clone();
    let is_optional = base.is_optional;
    drop(base);
    let shape = if let Ok(v) = var.cast::<BoolVariable>() {
        Shape::Bool {
            value: v.borrow().value,
        }
    } else if let Ok(v) = var.cast::<FloatVariable>() {
        let v = v.borrow();
        Shape::Float {
            value: v.value,
            min: v.min_value,
            max: v.max_value,
        }
    } else if let Ok(v) = var.cast::<IntegerVariable>() {
        let v = v.borrow();
        Shape::Int {
            value: v.value,
            min: v.min_value,
            max: v.max_value,
        }
    } else if var.cast::<KeyboardVariable>().is_ok() {
        Shape::Keyboard
    } else if let Ok(v) = var.cast::<LogicalDeviceVariable>() {
        Shape::LogicalDevice {
            valid_types: member_types(&v.borrow().valid_types),
        }
    } else if let Ok(v) = var.cast::<OscInputVariable>() {
        Shape::OscInput {
            valid_types: member_types(&v.borrow().valid_types),
        }
    } else if var.cast::<ModeVariable>().is_ok() {
        Shape::Mode
    } else if let Ok(v) = var.cast::<SelectionVariable>() {
        let v = v.borrow();
        Shape::Selection {
            options: v.options.clone(),
            index: v.index,
        }
    } else if let Ok(v) = var.cast::<StringVariable>() {
        Shape::String {
            value: v.borrow().value.clone(),
        }
    } else if let Ok(v) = var.cast::<PhysicalInputVariable>() {
        Shape::PhysicalInput {
            valid_types: member_types(&v.borrow().valid_types),
        }
    } else if let Ok(v) = var.cast::<VirtualInputVariable>() {
        Shape::VirtualInput {
            valid_types: member_types(&v.borrow().valid_types),
        }
    } else {
        return None;
    };
    Some(Declared {
        name,
        description,
        is_optional,
        shape,
    })
}

/// Gives the variable `var` the saved `value`.
pub fn apply(var: &Bound<'_, PyAny>, value: &ScriptValue) -> PyResult<()> {
    let py = var.py();
    let mismatch = || {
        let expects: String = var
            .getattr("xml_tag")
            .and_then(|t| t.extract())
            .unwrap_or_default();
        PyValueError::new_err(format!(
            "Type mismatch, profile contains '{}' while script expects '{expects}'",
            value.tag()
        ))
    };
    match value {
        ScriptValue::Bool(v) => {
            var.cast::<BoolVariable>()
                .map_err(|_| mismatch())?
                .borrow_mut()
                .value = *v;
        }
        ScriptValue::Int(v) => {
            if let Ok(int) = var.cast::<IntegerVariable>() {
                int.borrow_mut().set_value(*v);
            } else if let Ok(float) = var.cast::<FloatVariable>() {
                float.borrow_mut().set_value(*v as f64);
            } else {
                return Err(mismatch());
            }
        }
        ScriptValue::Float(v) => {
            var.cast::<FloatVariable>()
                .map_err(|_| mismatch())?
                .borrow_mut()
                .set_value(*v);
        }
        ScriptValue::Text(v) => {
            var.cast::<StringVariable>()
                .map_err(|_| mismatch())?
                .borrow_mut()
                .value = v.clone();
        }
        ScriptValue::Selection(v) => {
            var.cast::<SelectionVariable>()
                .map_err(|_| mismatch())?
                .borrow_mut()
                .set_index(*v);
        }
        ScriptValue::Mode(v) => {
            var.cast::<ModeVariable>()
                .map_err(|_| mismatch())?
                .borrow_mut()
                .mode = v.clone();
        }
        ScriptValue::Physical {
            device_guid,
            input_type,
            input_id,
        } => {
            let target = var
                .cast::<PhysicalInputVariable>()
                .map_err(|_| mismatch())?;
            let (guid, kind) = physical_parts(py, device_guid, input_type)?;
            let mut target = target.borrow_mut();
            target.device_guid = Some(guid);
            target.input_type = kind;
            target.input_id = *input_id;
        }
        ScriptValue::VJoy {
            vjoy_id,
            input_type,
            input_id,
        } => {
            let target = var.cast::<VirtualInputVariable>().map_err(|_| mismatch())?;
            let kind = input_type_member(py, input_type)?;
            let mut target = target.borrow_mut();
            target.vjoy_id = *vjoy_id;
            target.input_type = kind.unbind();
            target.input_id = *input_id;
        }
        ScriptValue::Keyboard { .. } => {
            let keyboard = var.cast::<KeyboardVariable>().map_err(|_| mismatch())?;
            keyboard.borrow_mut().value = key_object(py, value);
        }
        ScriptValue::Logical {
            uid,
            input_type,
            input_id,
        } => {
            let logical = var
                .cast::<LogicalDeviceVariable>()
                .map_err(|_| mismatch())?;
            let mut logical = logical.borrow_mut();
            logical.uid = Some(uid.clone()).filter(|u| !u.is_empty());
            logical.identifier = Some((input_type.clone(), *input_id));
        }
        ScriptValue::Uid(uid) => {
            let osc = var.cast::<OscInputVariable>().map_err(|_| mismatch())?;
            osc.borrow_mut().uid = Some(uid.clone());
        }
    }
    Ok(())
}

/// Adds the variable classes and `clamp_value` to the module `gremlin.user_script`.
pub fn add_to(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<AbstractVariable>()?;
    module.add_class::<BoolVariable>()?;
    module.add_class::<FloatVariable>()?;
    module.add_class::<IntegerVariable>()?;
    module.add_class::<StringVariable>()?;
    module.add_class::<SelectionVariable>()?;
    module.add_class::<ModeVariable>()?;
    module.add_class::<KeyboardVariable>()?;
    module.add_class::<LogicalDeviceVariable>()?;
    module.add_class::<OscInputVariable>()?;
    module.add_class::<PhysicalInputVariable>()?;
    module.add_class::<VirtualInputVariable>()?;
    module.add_function(wrap_pyfunction!(clamp_value, module)?)?;
    Ok(())
}
