// SPDX-License-Identifier: GPL-3.0-only

//! What `gremlin.user_script.JoystickDecorator` (`stubs/decorator.py`, the class of
//! gremlin/user_script.py) hands out: `create_decorator(mode)` of an input variable returns
//! one, and a script can build one itself, `JoystickDecorator(name, device_guid, mode)
//! .button(3)`. The decorator binds a callback to the input it was built for, the same way
//! `@variable.decorator(mode)` does: the callback is registered with the load running on the
//! calling thread.

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

/// What a decorator binds: a device input. The registry reads it like a variable (`name`).
#[pyclass(frozen, module = "gremlin.user_script", name = "_FixedInput")]
pub struct FixedInput {
    pub(crate) device_guid: String,
    pub(crate) input_type: Py<PyAny>,
    pub(crate) input_id: i64,
}

#[pymethods]
impl FixedInput {
    #[getter]
    fn name(&self) -> &'static str {
        "JoystickDecorator"
    }
}

/// The mode a decorator is active in; the registry reads it like a `ModeVariable`.
#[pyclass(frozen, module = "gremlin.user_script", name = "_FixedMode")]
struct FixedMode {
    #[pyo3(get)]
    value: String,
}

/// The decorator for one input: registers the function it decorates.
#[pyclass(frozen, module = "gremlin.user_script", name = "_InputDecorator")]
struct InputDecorator {
    input: Py<FixedInput>,
    mode: Py<FixedMode>,
}

#[pymethods]
impl InputDecorator {
    fn __call__(&self, py: Python<'_>, callback: Py<PyAny>) -> PyResult<Py<PyAny>> {
        let register = py.import("gremlin.user_script")?.getattr("_register")?;
        if register.is_none() || !register.call_method0("active")?.is_truthy()? {
            return Err(PyRuntimeError::new_err(
                "a decorator only works while the script loads",
            ));
        }
        register.call1((
            callback.clone_ref(py),
            self.input.clone_ref(py),
            self.mode.clone_ref(py),
        ))?;
        Ok(callback)
    }
}

/// `gremlin.user_script._input_callback(input_id, device_guid, input_type, mode)`: the
/// decorator for one input of a device.
#[pyfunction]
pub fn _input_callback(
    py: Python<'_>,
    input_id: i64,
    device_guid: &Bound<'_, PyAny>,
    input_type: &Bound<'_, PyAny>,
    mode: String,
) -> PyResult<Py<PyAny>> {
    let decorator = InputDecorator {
        input: Py::new(
            py,
            FixedInput {
                device_guid: device_guid.str()?.to_string(),
                input_type: input_type.clone().unbind(),
                input_id,
            },
        )?,
        mode: Py::new(py, FixedMode { value: mode })?,
    };
    Ok(Py::new(py, decorator)?.into_any())
}

/// A line for the system log from the stub (`logging.getLogger("system").error`).
#[pyfunction]
pub fn _system_error(text: &str) {
    log::error!(target: "system", "{text}");
}

/// `JoystickDecorator(name, device_guid, mode)`.
pub fn joystick_decorator<'py>(
    py: Python<'py>,
    name: &str,
    device_guid: &str,
    mode: &str,
) -> PyResult<Bound<'py, PyAny>> {
    py.import("gremlin.user_script")?
        .getattr("JoystickDecorator")?
        .call1((name, device_guid, mode))
}

/// `create_decorator` of a variable that names no valid input (`dill.GUID_Invalid`).
pub fn invalid<'py>(py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
    joystick_decorator(py, "", "00000000-0000-0000-0000-000000000000", "")
}
