// SPDX-License-Identifier: GPL-3.0-only

//! The callback parameters `vjoy`, `joy`, `keyboard` and `osc`, as Rust classes over
//! `ScriptIo` and `OscOutput`.
//! The shapes are what the old script classes gave scripts: `vjoy[...]` and the input proxies.

use std::sync::Arc;

use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyTuple};

use crate::io::{Control, ControlValue, OscArg, OscOutput, ScriptIo};

type Io = Arc<dyn ScriptIo>;

fn hat_to_py(py: Python<'_>, x: i32, y: i32) -> PyResult<Py<PyAny>> {
    let hat = py.import("gremlin.types")?.getattr("HatDirection")?;
    Ok(hat.call1(((x, y),))?.unbind())
}

/// A `HatDirection` member or a bare `(x, y)` tuple.
fn hat_from_py(value: &Bound<'_, PyAny>) -> PyResult<(i32, i32)> {
    let raw = value.getattr("value").unwrap_or_else(|_| value.clone());
    raw.extract::<(i32, i32)>()
        .map_err(|_| PyValueError::new_err("a hat direction is a HatDirection or an (x, y) pair"))
}

fn axis_of(value: ControlValue) -> f64 {
    match value {
        ControlValue::Axis(v) => v,
        _ => 0.0,
    }
}

fn button_of(value: ControlValue) -> bool {
    matches!(value, ControlValue::Button(true))
}

fn hat_of(value: ControlValue) -> (i32, i32) {
    match value {
        ControlValue::Hat(x, y) => (x, y),
        _ => (0, 0),
    }
}

fn write(io: &Io, vjoy_id: i64, control: Control, index: i64, value: ControlValue) -> PyResult<()> {
    io.vjoy_write(vjoy_id, control, index, value)
        .map_err(PyRuntimeError::new_err)
}

/// `vjoy[id].axis(n)`.
#[pyclass(frozen, module = "gremlin.modules.output", name = "_ScriptAxis")]
pub struct VJoyAxis {
    io: Io,
    vjoy_id: i64,
    axis_id: i64,
}

#[pymethods]
impl VJoyAxis {
    #[getter]
    fn value(&self) -> f64 {
        axis_of(self.io.vjoy_read(self.vjoy_id, Control::Axis, self.axis_id))
    }

    #[setter]
    fn set_value(&self, value: f64) -> PyResult<()> {
        write(
            &self.io,
            self.vjoy_id,
            Control::Axis,
            self.axis_id,
            ControlValue::Axis(value),
        )
    }
}

/// `vjoy[id].button(n)`.
#[pyclass(frozen, module = "gremlin.modules.output", name = "_ScriptButton")]
pub struct VJoyButton {
    io: Io,
    vjoy_id: i64,
    button_id: i64,
}

#[pymethods]
impl VJoyButton {
    #[getter]
    fn is_pressed(&self) -> bool {
        button_of(
            self.io
                .vjoy_read(self.vjoy_id, Control::Button, self.button_id),
        )
    }

    #[setter]
    fn set_is_pressed(&self, value: bool) -> PyResult<()> {
        write(
            &self.io,
            self.vjoy_id,
            Control::Button,
            self.button_id,
            ControlValue::Button(value),
        )
    }
}

/// `vjoy[id].hat(n)`.
#[pyclass(frozen, module = "gremlin.modules.output", name = "_ScriptHat")]
pub struct VJoyHat {
    io: Io,
    vjoy_id: i64,
    hat_id: i64,
}

#[pymethods]
impl VJoyHat {
    #[getter]
    fn direction(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let (x, y) = hat_of(self.io.vjoy_read(self.vjoy_id, Control::Hat, self.hat_id));
        hat_to_py(py, x, y)
    }

    #[setter]
    fn set_direction(&self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let (x, y) = hat_from_py(value)?;
        write(
            &self.io,
            self.vjoy_id,
            Control::Hat,
            self.hat_id,
            ControlValue::Hat(x, y),
        )
    }
}

/// One vJoy device.
#[pyclass(frozen, module = "gremlin.modules.output", name = "_ScriptDevice")]
pub struct VJoyDevice {
    io: Io,
    #[pyo3(get)]
    vjoy_id: i64,
}

#[pymethods]
impl VJoyDevice {
    #[pyo3(signature = (axis_id=None, linear_index=None))]
    fn axis(&self, axis_id: Option<i64>, linear_index: Option<i64>) -> VJoyAxis {
        let axis_id = match (axis_id, linear_index) {
            (None, Some(n)) => self.io.vjoy_linear_axis(self.vjoy_id, n).unwrap_or(0),
            (id, _) => id.unwrap_or(0),
        };
        VJoyAxis {
            io: self.io.clone(),
            vjoy_id: self.vjoy_id,
            axis_id,
        }
    }

    fn button(&self, index: i64) -> VJoyButton {
        VJoyButton {
            io: self.io.clone(),
            vjoy_id: self.vjoy_id,
            button_id: index,
        }
    }

    fn hat(&self, index: i64) -> VJoyHat {
        VJoyHat {
            io: self.io.clone(),
            vjoy_id: self.vjoy_id,
            hat_id: index,
        }
    }
}

/// The `vjoy` parameter: `vjoy[1].button(3).is_pressed = True`.
#[pyclass(frozen, module = "gremlin.modules.output", name = "ScriptVJoy")]
pub struct ScriptVJoy {
    io: Io,
}

impl ScriptVJoy {
    pub fn new(io: Io) -> Self {
        Self { io }
    }
}

#[pymethods]
impl ScriptVJoy {
    fn __getitem__(&self, vjoy_id: i64) -> VJoyDevice {
        VJoyDevice {
            io: self.io.clone(),
            vjoy_id,
        }
    }
}

/// `joy[guid].axis(n)`.
#[pyclass(frozen, module = "gremlin.modules.inputs", name = "_ScriptAxis")]
pub struct JoyAxis {
    io: Io,
    guid: String,
    axis_id: i64,
}

#[pymethods]
impl JoyAxis {
    #[getter]
    fn value(&self) -> f64 {
        axis_of(self.io.joy_read(&self.guid, Control::Axis, self.axis_id))
    }
}

/// `joy[guid].button(n)`.
#[pyclass(frozen, module = "gremlin.modules.inputs", name = "_ScriptButton")]
pub struct JoyButton {
    io: Io,
    guid: String,
    button_id: i64,
}

#[pymethods]
impl JoyButton {
    #[getter]
    fn is_pressed(&self) -> bool {
        button_of(
            self.io
                .joy_read(&self.guid, Control::Button, self.button_id),
        )
    }
}

/// `joy[guid].hat(n)`.
#[pyclass(frozen, module = "gremlin.modules.inputs", name = "_ScriptHat")]
pub struct JoyHat {
    io: Io,
    guid: String,
    hat_id: i64,
}

#[pymethods]
impl JoyHat {
    #[getter]
    fn direction(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let (x, y) = hat_of(self.io.joy_read(&self.guid, Control::Hat, self.hat_id));
        hat_to_py(py, x, y)
    }
}

/// One physical device.
#[pyclass(frozen, module = "gremlin.modules.inputs", name = "_ScriptDevice")]
pub struct JoyDevice {
    io: Io,
    guid: String,
}

#[pymethods]
impl JoyDevice {
    fn axis(&self, index: i64) -> JoyAxis {
        JoyAxis {
            io: self.io.clone(),
            guid: self.guid.clone(),
            axis_id: index,
        }
    }

    fn button(&self, index: i64) -> JoyButton {
        JoyButton {
            io: self.io.clone(),
            guid: self.guid.clone(),
            button_id: index,
        }
    }

    fn hat(&self, index: i64) -> JoyHat {
        JoyHat {
            io: self.io.clone(),
            guid: self.guid.clone(),
            hat_id: index,
        }
    }
}

/// The `joy` parameter: `joy[guid].button(3).is_pressed`.
#[pyclass(frozen, module = "gremlin.modules.inputs", name = "ScriptJoystick")]
pub struct ScriptJoystick {
    io: Io,
}

impl ScriptJoystick {
    pub fn new(io: Io) -> Self {
        Self { io }
    }
}

#[pymethods]
impl ScriptJoystick {
    /// `device_guid` is a `uuid.UUID` or its text.
    fn __getitem__(&self, device_guid: &Bound<'_, PyAny>) -> PyResult<JoyDevice> {
        Ok(JoyDevice {
            io: self.io.clone(),
            guid: device_guid.str()?.to_string().to_lowercase(),
        })
    }
}

/// The `keyboard` parameter: `keyboard.is_pressed("a")`.
#[pyclass(frozen, module = "gremlin.modules.inputs", name = "ScriptKeyboard")]
pub struct ScriptKeyboard {
    io: Io,
}

impl ScriptKeyboard {
    pub fn new(io: Io) -> Self {
        Self { io }
    }
}

#[pymethods]
impl ScriptKeyboard {
    fn is_pressed(&self, key: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.io.key_pressed(&key.str()?.to_string()))
    }
}

/// The `osc` parameter, and `gremlin.user_script.osc`: `osc.send("target", "/a", 1.0)`.
#[pyclass(frozen, module = "gremlin.user_script", name = "ScriptOsc")]
pub struct ScriptOsc {
    osc: Arc<dyn OscOutput>,
}

impl ScriptOsc {
    pub fn new(osc: Arc<dyn OscOutput>) -> Self {
        Self { osc }
    }
}

fn osc_arg(value: &Bound<'_, PyAny>) -> PyResult<OscArg> {
    if value.is_instance_of::<PyBool>() {
        return Ok(OscArg::Bool(value.extract()?));
    }
    if let Ok(int) = value.extract::<i64>() {
        return Ok(OscArg::Int(int));
    }
    if let Ok(float) = value.extract::<f64>() {
        return Ok(OscArg::Float(float));
    }
    if let Ok(text) = value.extract::<String>() {
        return Ok(OscArg::Text(text));
    }
    Err(PyTypeError::new_err(format!(
        "an OSC value is a bool, int, float or str, not {}",
        value.get_type().name()?
    )))
}

#[pymethods]
impl ScriptOsc {
    /// Sends `address` with `values` to the target named `target_name`; `True` when the
    /// message went out.
    #[pyo3(signature = (target_name, address, *values, types=None))]
    fn send(
        &self,
        target_name: &str,
        address: &str,
        values: &Bound<'_, PyTuple>,
        types: Option<Vec<String>>,
    ) -> PyResult<bool> {
        let args = values
            .iter()
            .map(|v| osc_arg(&v))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(self.osc.send(target_name, address, &args, types.as_deref()))
    }
}
