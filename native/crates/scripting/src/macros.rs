// SPDX-License-Identifier: GPL-3.0-only

//! `gremlin.macro` as scripts use it: `Macro`, its step classes, the repeat modes and
//! `MacroManager`, as Rust classes.
//!
//! A script builds a macro from these and runs it with `MacroManager().run_macro(m)`. The
//! host turns the macro into a `MacroDescription` and hands it to the app (`ScriptApp`),
//! which plays it. Not here (the program reads them, scripts do not): `from_xml`, `to_xml`,
//! `references`, `swap_uuid`, `is_valid`, `create`, `tag`, `is_missing`, `current_identifier`,
//! `row`.
//!
//! The host has no Logical Device or OSC input table, so `LogicalDeviceAction` and
//! `OscAction` carry what the script gave (uid, type, number) and the app resolves them.
//! Setting a Logical Device step's `input_type` or `input_id` clears its `uid`, as Python's
//! re-pointing does: the app then resolves it by type and number. `MouseButton` and `AxisMode`
//! are `gremlin.types` enums (`MouseButton.Left`, `AxisMode.Relative`), as in Python; a step
//! reaches the app with the member's name. `MacroManager.playing_threads` lists one
//! `PlayingMacro` (a `threading.Thread` subclass, stubs/playing_macro.py, kept as the private
//! `_PlayingMacro`: Python's `gremlin.macro` has no such name) per macro run the
//! app is playing now (the app plays macros on its own scheduler, not on Python threads).

use std::ffi::CString;
use std::sync::atomic::{AtomicI64, Ordering};

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PyTuple};

use crate::services::{current, sleep_detached};

const PLAYING_MACRO_SRC: &str = include_str!("stubs/playing_macro.py");

/// The value a joystick or vJoy step writes.
#[derive(Debug, Clone, PartialEq)]
pub enum StepValue {
    Button(bool),
    Axis(f64),
    Hat(i32, i32),
}

/// One step of a macro.
#[derive(Debug, Clone, PartialEq)]
pub enum MacroStep {
    /// A key name (or `Key.name`) pressed or released.
    Key {
        key: String,
        is_pressed: bool,
    },
    Pause {
        seconds: f64,
    },
    Joystick {
        device_guid: String,
        input_type: String,
        input_id: i64,
        value: StepValue,
    },
    VJoy {
        vjoy_id: i64,
        input_type: String,
        input_id: i64,
        value: StepValue,
        /// `Absolute` or `Relative` (a missing mode is `Absolute`).
        axis_mode: String,
    },
    MouseMotion {
        dx: i64,
        dy: i64,
    },
    /// `button` is a `MouseButton` member name: Left, Right, Middle, Forward, Back,
    /// WheelUp or WheelDown.
    MouseButton {
        button: String,
        is_pressed: bool,
    },
    /// A Logical Device control, by `uid` when the script set one, else by type and number
    /// (`input_id` `None`: no control chosen). `axis_mode` is `Absolute` or `Relative`.
    LogicalDevice {
        uid: Option<String>,
        input_type: String,
        input_id: Option<i64>,
        value: StepValue,
        axis_mode: String,
    },
    /// An OSC input played as if it had received a message; `value` is a button or an axis.
    Osc {
        uid: Option<String>,
        input_type: String,
        value: StepValue,
    },
}

/// How a macro repeats.
#[derive(Debug, Clone, PartialEq)]
pub enum MacroRepeat {
    Count { count: i64, delay: f64 },
    Toggle { delay: f64 },
    Hold { delay: f64 },
}

/// A macro as the script built it, for the app to play.
#[derive(Debug, Clone, PartialEq)]
pub struct MacroDescription {
    pub id: i64,
    pub is_exclusive: bool,
    pub is_preempting: bool,
    pub repeat: Option<MacroRepeat>,
    pub steps: Vec<MacroStep>,
}

static NEXT_MACRO_ID: AtomicI64 = AtomicI64::new(0);

/// Python's `AbstractAction`: the base of the steps.
#[pyclass(subclass, module = "gremlin.macro", name = "AbstractAction")]
pub struct AbstractAction;

/// Python's `AbstractRepeat`: the base of the repeat modes.
#[pyclass(subclass, module = "gremlin.macro", name = "AbstractRepeat")]
pub struct AbstractRepeat {
    #[pyo3(get, set)]
    delay: f64,
}

#[pyclass(extends=AbstractRepeat, module="gremlin.macro", name="CountRepeat")]
pub struct CountRepeat {
    #[pyo3(get, set)]
    count: i64,
}

#[pymethods]
impl CountRepeat {
    #[new]
    #[pyo3(signature = (count=1, delay=0.1))]
    fn new(count: i64, delay: f64) -> PyClassInitializer<Self> {
        PyClassInitializer::from(AbstractRepeat { delay }).add_subclass(Self { count })
    }
}

#[pyclass(extends=AbstractRepeat, module="gremlin.macro", name="ToggleRepeat")]
pub struct ToggleRepeat;

#[pymethods]
impl ToggleRepeat {
    #[new]
    #[pyo3(signature = (delay=0.1))]
    fn new(delay: f64) -> PyClassInitializer<Self> {
        PyClassInitializer::from(AbstractRepeat { delay }).add_subclass(Self)
    }
}

#[pyclass(extends=AbstractRepeat, module="gremlin.macro", name="HoldRepeat")]
pub struct HoldRepeat;

#[pymethods]
impl HoldRepeat {
    #[new]
    #[pyo3(signature = (delay=0.1))]
    fn new(delay: f64) -> PyClassInitializer<Self> {
        PyClassInitializer::from(AbstractRepeat { delay }).add_subclass(Self)
    }
}

#[pyclass(extends=AbstractAction, module="gremlin.macro", name="KeyAction")]
pub struct KeyAction {
    #[pyo3(get, set)]
    key: Py<PyAny>,
    #[pyo3(get, set)]
    is_pressed: bool,
}

#[pymethods]
impl KeyAction {
    #[new]
    fn new(key: Py<PyAny>, is_pressed: bool) -> PyClassInitializer<Self> {
        PyClassInitializer::from(AbstractAction).add_subclass(Self { key, is_pressed })
    }
}

#[pyclass(extends=AbstractAction, module="gremlin.macro", name="PauseAction")]
pub struct PauseAction {
    #[pyo3(get, set)]
    duration: f64,
}

#[pymethods]
impl PauseAction {
    #[new]
    fn new(duration: f64) -> PyClassInitializer<Self> {
        PyClassInitializer::from(AbstractAction).add_subclass(Self { duration })
    }
}

#[pyclass(extends=AbstractAction, module="gremlin.macro", name="MouseMotionAction")]
pub struct MouseMotionAction {
    #[pyo3(get, set)]
    dx: i64,
    #[pyo3(get, set)]
    dy: i64,
}

#[pymethods]
impl MouseMotionAction {
    /// Like Python, the distances are cut to whole numbers.
    #[new]
    fn new(dx: f64, dy: f64) -> PyClassInitializer<Self> {
        PyClassInitializer::from(AbstractAction).add_subclass(Self {
            dx: dx as i64,
            dy: dy as i64,
        })
    }
}

#[pyclass(extends=AbstractAction, module="gremlin.macro", name="JoystickAction")]
pub struct JoystickAction {
    #[pyo3(get, set)]
    device_guid: Py<PyAny>,
    #[pyo3(get, set)]
    input_type: Py<PyAny>,
    #[pyo3(get, set)]
    input_id: Py<PyAny>,
    #[pyo3(get, set)]
    value: Py<PyAny>,
    #[pyo3(get, set)]
    axis_mode: Py<PyAny>,
}

#[pymethods]
impl JoystickAction {
    #[new]
    #[pyo3(signature = (device_guid, input_type, input_id, value, axis_mode=None))]
    fn new(
        py: Python<'_>,
        device_guid: Py<PyAny>,
        input_type: Py<PyAny>,
        input_id: Py<PyAny>,
        value: Py<PyAny>,
        axis_mode: Option<Py<PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(PyClassInitializer::from(AbstractAction).add_subclass(Self {
            device_guid,
            input_type,
            input_id,
            value,
            axis_mode: absolute_default(py, axis_mode)?,
        }))
    }
}

#[pyclass(extends=AbstractAction, module="gremlin.macro", name="VJoyAction")]
pub struct VJoyAction {
    #[pyo3(get, set)]
    vjoy_id: i64,
    #[pyo3(get, set)]
    input_type: Py<PyAny>,
    #[pyo3(get, set)]
    input_id: i64,
    #[pyo3(get, set)]
    value: Py<PyAny>,
    #[pyo3(get, set)]
    axis_mode: Py<PyAny>,
}

#[pymethods]
impl VJoyAction {
    #[new]
    #[pyo3(signature = (vjoy_id, input_type, input_id, value, axis_mode=None))]
    fn new(
        py: Python<'_>,
        vjoy_id: i64,
        input_type: Py<PyAny>,
        input_id: i64,
        value: Py<PyAny>,
        axis_mode: Option<Py<PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(PyClassInitializer::from(AbstractAction).add_subclass(Self {
            vjoy_id,
            input_type,
            input_id,
            value,
            axis_mode: absolute_default(py, axis_mode)?,
        }))
    }
}

/// `gremlin.types.<class>` (the host's stub of `gremlin/types.py`).
fn types_member<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    py.import("gremlin.types")?.getattr(name)
}

/// A new `gremlin.error.<class>(text)` to raise.
pub(crate) fn gremlin_error(py: Python<'_>, class: &str, text: &str) -> PyErr {
    match py
        .import("gremlin.error")
        .and_then(|m| m.getattr(class))
        .and_then(|c| c.call1((text,)))
    {
        Ok(error) => PyErr::from_value(error),
        Err(_) => PyValueError::new_err(text.to_owned()),
    }
}

/// The step's `axis_mode`, `AxisMode.Absolute` when the script gave none.
fn absolute_default(py: Python<'_>, axis_mode: Option<Py<PyAny>>) -> PyResult<Py<PyAny>> {
    match axis_mode {
        Some(mode) => Ok(mode),
        None => Ok(types_member(py, "AxisMode")?.getattr("Absolute")?.unbind()),
    }
}

/// A member name given as text or as an object with a `name`.
fn member_name(value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(name) = value.extract::<String>() {
        return Ok(name);
    }
    value.getattr("name")?.extract()
}

#[pyclass(extends=AbstractAction, module="gremlin.macro", name="MouseButtonAction")]
pub struct MouseButtonAction {
    #[pyo3(get, set)]
    button: Py<PyAny>,
    #[pyo3(get, set)]
    is_pressed: bool,
}

#[pymethods]
impl MouseButtonAction {
    /// Like Python: only a `gremlin.types.MouseButton` is a button; anything else raises
    /// `gremlin.error.MouseError`.
    #[new]
    fn new(
        button: Py<PyAny>,
        is_pressed: bool,
        py: Python<'_>,
    ) -> PyResult<PyClassInitializer<Self>> {
        if !button
            .bind(py)
            .is_instance(&types_member(py, "MouseButton")?)?
        {
            return Err(gremlin_error(
                py,
                "MouseError",
                "Invalid mouse button provided",
            ));
        }
        Ok(PyClassInitializer::from(AbstractAction).add_subclass(Self { button, is_pressed }))
    }
}

#[pyclass(extends=AbstractAction, module="gremlin.macro", name="LogicalDeviceAction")]
pub struct LogicalDeviceAction {
    #[pyo3(get, set)]
    uid: Option<String>,
    input_type: Py<PyAny>,
    input_id: Option<i64>,
    #[pyo3(get, set)]
    value: Py<PyAny>,
    #[pyo3(get, set)]
    axis_mode: Py<PyAny>,
}

#[pymethods]
impl LogicalDeviceAction {
    #[new]
    #[pyo3(signature = (input_type, input_id, value, axis_mode=None))]
    fn new(
        py: Python<'_>,
        input_type: Py<PyAny>,
        input_id: Option<i64>,
        value: Py<PyAny>,
        axis_mode: Option<Py<PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(PyClassInitializer::from(AbstractAction).add_subclass(Self {
            uid: None,
            input_type,
            input_id,
            value,
            axis_mode: absolute_default(py, axis_mode)?,
        }))
    }

    #[getter]
    fn input_type(&self, py: Python<'_>) -> Py<PyAny> {
        self.input_type.clone_ref(py)
    }

    #[setter]
    fn set_input_type(&mut self, value: Py<PyAny>) {
        self.input_type = value;
        self.uid = None;
    }

    #[getter]
    fn input_id(&self) -> Option<i64> {
        self.input_id
    }

    #[setter]
    fn set_input_id(&mut self, value: Option<i64>) {
        self.input_id = value;
        self.uid = None;
    }
}

#[pyclass(extends=AbstractAction, module="gremlin.macro", name="OscAction")]
pub struct OscAction {
    #[pyo3(get, set)]
    uid: Option<String>,
    #[pyo3(get, set)]
    input_type: Py<PyAny>,
    #[pyo3(get, set)]
    value: Py<PyAny>,
}

#[pymethods]
impl OscAction {
    /// An empty `uid` means none chosen, as in Python.
    #[new]
    fn new(
        uid: Option<String>,
        input_type: Py<PyAny>,
        value: Py<PyAny>,
    ) -> PyClassInitializer<Self> {
        PyClassInitializer::from(AbstractAction).add_subclass(Self {
            uid: uid.filter(|u| !u.is_empty()),
            input_type,
            value,
        })
    }
}

/// `gremlin.macro.Macro`.
#[pyclass(module = "gremlin.macro", name = "Macro")]
pub struct Macro {
    id: i64,
    sequence: Py<PyList>,
    #[pyo3(get, set)]
    repeat: Option<Py<PyAny>>,
    #[pyo3(get, set)]
    is_exclusive: bool,
    #[pyo3(get, set)]
    is_preempting: bool,
}

/// A key as a macro step names it: a string, or a key object with a `name`.
pub(crate) fn key_name(key: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(name) = key.extract::<String>() {
        return Ok(name);
    }
    key.getattr("name")
        .and_then(|n| n.extract())
        .map_err(|_| PyValueError::new_err("Invalid key specified"))
}

#[pymethods]
impl Macro {
    #[new]
    fn new(py: Python<'_>) -> Self {
        Self {
            id: NEXT_MACRO_ID.fetch_add(1, Ordering::Relaxed),
            sequence: PyList::empty(py).unbind(),
            repeat: None,
            is_exclusive: false,
            is_preempting: false,
        }
    }

    #[getter]
    fn id(&self) -> i64 {
        self.id
    }

    #[getter]
    fn sequence(&self, py: Python<'_>) -> Py<PyList> {
        self.sequence.clone_ref(py)
    }

    fn add_action(&self, py: Python<'_>, action: Bound<'_, PyAny>) -> PyResult<()> {
        self.sequence.bind(py).append(action)
    }

    fn pause(&self, py: Python<'_>, duration: f64) -> PyResult<()> {
        let step = Bound::new(py, PauseAction::new(duration))?;
        self.sequence.bind(py).append(step)
    }

    fn press(&self, py: Python<'_>, key: Bound<'_, PyAny>) -> PyResult<()> {
        self.action(py, key, true)
    }

    fn release(&self, py: Python<'_>, key: Bound<'_, PyAny>) -> PyResult<()> {
        self.action(py, key, false)
    }

    fn tap(&self, py: Python<'_>, key: Bound<'_, PyAny>) -> PyResult<()> {
        self.action(py, key.clone(), true)?;
        self.action(py, key, false)
    }

    fn action(&self, py: Python<'_>, key: Bound<'_, PyAny>, is_pressed: bool) -> PyResult<()> {
        let name = key_name(&key)?;
        let step = Bound::new(
            py,
            KeyAction::new(name.into_pyobject(py)?.into_any().unbind(), is_pressed),
        )?;
        self.sequence.bind(py).append(step)
    }
}

/// How long `PlayingMacro.join` waits when the script gives no timeout (seconds): the app's
/// waits are bounded.
const JOIN_LIMIT: f64 = 30.0;

/// Whether the app is still playing macro run `run`: `PlayingMacro.is_alive`
/// (stubs/playing_macro.py, a `threading.Thread` subclass).
#[pyfunction]
fn _run_alive(run: u64) -> PyResult<bool> {
    Ok(current()?.app.playing_macros().contains(&run))
}

/// Waits until the app's macro run `run` ends, at most `timeout` seconds (`JOIN_LIMIT`
/// without one): `PlayingMacro.join`.
#[pyfunction]
#[pyo3(signature = (run, timeout=None))]
fn _run_join(py: Python<'_>, run: u64, timeout: Option<f64>) -> PyResult<()> {
    let services = current()?;
    let limit = timeout.unwrap_or(JOIN_LIMIT).min(JOIN_LIMIT);
    let start = services.clock.monotonic();
    while services.app.playing_macros().contains(&run) {
        if services
            .clock
            .monotonic()
            .saturating_sub(start)
            .as_secs_f64()
            >= limit
        {
            break;
        }
        sleep_detached(py, 0.005)?;
    }
    Ok(())
}

/// `gremlin.macro.MacroManager`: scripts run macros through it; the app plays them.
#[pyclass(module = "gremlin.macro", name = "MacroManager")]
pub struct MacroManager {
    #[pyo3(get, set)]
    default_delay: f64,
}

#[pymethods]
impl MacroManager {
    #[new]
    fn new() -> Self {
        Self { default_delay: 0.1 }
    }

    #[pyo3(signature = (r#macro, chain=None))]
    fn run_macro(
        &self,
        r#macro: &Bound<'_, Macro>,
        chain: Option<Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let _ = chain;
        let description = describe(r#macro)?;
        current()?.app.run_macro(description, self.default_delay);
        Ok(())
    }

    #[pyo3(signature = (r#macro, chain=None))]
    fn toggle_macro(
        &self,
        r#macro: &Bound<'_, Macro>,
        chain: Option<Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let _ = chain;
        let description = describe(r#macro)?;
        current()?.app.toggle_macro(description, self.default_delay);
        Ok(())
    }

    fn stop_macro(&self, r#macro: &Bound<'_, Macro>) -> PyResult<()> {
        current()?.app.stop_macro(r#macro.borrow().id);
        Ok(())
    }

    /// A new Run: macros are accepted again.
    fn start(&self) -> PyResult<()> {
        current()?.app.start_macros();
        Ok(())
    }

    /// Ends every macro at once.
    fn stop(&self) -> PyResult<()> {
        current()?.app.stop_all_macros();
        Ok(())
    }

    /// The macro runs being played now, except those held behind a preemptive macro
    /// (Python's `playing_threads`: the threads of the running macros). Each is a
    /// `PlayingMacro` (stubs/playing_macro.py), a `threading.Thread` that was never started.
    fn playing_threads(&self, py: Python<'_>) -> PyResult<Py<PyList>> {
        let runs = current()?.app.playing_macros();
        let class = py.import("gremlin.macro")?.getattr("_PlayingMacro")?;
        let list = PyList::empty(py);
        for run in runs {
            list.append(class.call1((run,))?)?;
        }
        Ok(list.unbind())
    }

    /// A pause outside a macro run.
    fn sleep(&self, py: Python<'_>, seconds: f64) -> PyResult<()> {
        sleep_detached(py, seconds)
    }
}

fn input_type_name(value: &Bound<'_, PyAny>) -> PyResult<String> {
    value.getattr("name")?.extract()
}

fn step_value(value: &Bound<'_, PyAny>) -> PyResult<StepValue> {
    if value.is_instance_of::<PyBool>() {
        return Ok(StepValue::Button(value.extract()?));
    }
    if let Ok(axis) = value.extract::<f64>() {
        return Ok(StepValue::Axis(axis));
    }
    // A hat: an `(x, y)` tuple, or a `HatDirection` whose value is one.
    let pair = if value.is_instance_of::<PyTuple>() {
        value.clone()
    } else {
        value.getattr("value")?
    };
    let (x, y): (i32, i32) = pair.extract()?;
    Ok(StepValue::Hat(x, y))
}

fn describe_step(step: &Bound<'_, PyAny>) -> PyResult<MacroStep> {
    if let Ok(key) = step.cast::<KeyAction>() {
        let key = key.borrow();
        return Ok(MacroStep::Key {
            key: key_name(key.key.bind(step.py()))?,
            is_pressed: key.is_pressed,
        });
    }
    if let Ok(pause) = step.cast::<PauseAction>() {
        return Ok(MacroStep::Pause {
            seconds: pause.borrow().duration,
        });
    }
    if let Ok(motion) = step.cast::<MouseMotionAction>() {
        let motion = motion.borrow();
        return Ok(MacroStep::MouseMotion {
            dx: motion.dx,
            dy: motion.dy,
        });
    }
    if let Ok(mouse) = step.cast::<MouseButtonAction>() {
        let mouse = mouse.borrow();
        return Ok(MacroStep::MouseButton {
            button: member_name(mouse.button.bind(step.py()))?,
            is_pressed: mouse.is_pressed,
        });
    }
    if let Ok(logical) = step.cast::<LogicalDeviceAction>() {
        let logical = logical.borrow();
        let py = step.py();
        let axis_mode = logical.axis_mode.bind(py);
        return Ok(MacroStep::LogicalDevice {
            uid: logical.uid.clone(),
            input_type: input_type_name(logical.input_type.bind(py))?,
            input_id: logical.input_id,
            value: step_value(logical.value.bind(py))?,
            axis_mode: if axis_mode.is_none() {
                "Absolute".into()
            } else {
                member_name(axis_mode)?
            },
        });
    }
    if let Ok(osc) = step.cast::<OscAction>() {
        let osc = osc.borrow();
        let py = step.py();
        return Ok(MacroStep::Osc {
            uid: osc.uid.clone(),
            input_type: input_type_name(osc.input_type.bind(py))?,
            value: step_value(osc.value.bind(py))?,
        });
    }
    if let Ok(joystick) = step.cast::<JoystickAction>() {
        let joystick = joystick.borrow();
        let py = step.py();
        return Ok(MacroStep::Joystick {
            device_guid: joystick.device_guid.bind(py).str()?.to_string(),
            input_type: input_type_name(joystick.input_type.bind(py))?,
            input_id: joystick.input_id.bind(py).extract()?,
            value: step_value(joystick.value.bind(py))?,
        });
    }
    if let Ok(vjoy) = step.cast::<VJoyAction>() {
        let vjoy = vjoy.borrow();
        let py = step.py();
        return Ok(MacroStep::VJoy {
            vjoy_id: vjoy.vjoy_id,
            input_type: input_type_name(vjoy.input_type.bind(py))?,
            input_id: vjoy.input_id,
            value: step_value(vjoy.value.bind(py))?,
            axis_mode: {
                let mode = vjoy.axis_mode.bind(py);
                if mode.is_none() {
                    "Absolute".into()
                } else {
                    member_name(mode)?
                }
            },
        });
    }
    Err(PyValueError::new_err(format!(
        "unknown macro action {}",
        step.get_type().name()?
    )))
}

fn describe_repeat(repeat: &Bound<'_, PyAny>) -> PyResult<MacroRepeat> {
    let delay: f64 = repeat.getattr("delay")?.extract()?;
    if let Ok(count) = repeat.cast::<CountRepeat>() {
        return Ok(MacroRepeat::Count {
            count: count.borrow().count,
            delay,
        });
    }
    if repeat.cast::<ToggleRepeat>().is_ok() {
        return Ok(MacroRepeat::Toggle { delay });
    }
    if repeat.cast::<HoldRepeat>().is_ok() {
        return Ok(MacroRepeat::Hold { delay });
    }
    Err(PyValueError::new_err("unknown macro repeat mode"))
}

/// The macro as the app plays it.
fn describe(macro_: &Bound<'_, Macro>) -> PyResult<MacroDescription> {
    let py = macro_.py();
    let source = macro_.borrow();
    let mut steps = Vec::new();
    for step in source.sequence.bind(py).iter() {
        steps.push(describe_step(&step)?);
    }
    let repeat = match &source.repeat {
        Some(r) if !r.bind(py).is_none() => Some(describe_repeat(r.bind(py))?),
        _ => None,
    };
    Ok(MacroDescription {
        id: source.id,
        is_exclusive: source.is_exclusive,
        is_preempting: source.is_preempting,
        repeat,
        steps,
    })
}

/// Adds the classes to the module `gremlin.macro`.
pub fn add_to(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    module.add_class::<AbstractAction>()?;
    module.add_class::<AbstractRepeat>()?;
    module.add_class::<CountRepeat>()?;
    module.add_class::<ToggleRepeat>()?;
    module.add_class::<HoldRepeat>()?;
    module.add_class::<KeyAction>()?;
    module.add_class::<PauseAction>()?;
    module.add_class::<MouseMotionAction>()?;
    module.add_class::<JoystickAction>()?;
    module.add_class::<VJoyAction>()?;
    module.add_class::<MouseButtonAction>()?;
    module.add_class::<LogicalDeviceAction>()?;
    module.add_class::<OscAction>()?;
    module.add_class::<Macro>()?;
    module.add_class::<MacroManager>()?;
    // The bases only anchor the subclasses; the script API lists them as bases, not names.
    module.delattr("AbstractAction")?;
    module.delattr("AbstractRepeat")?;
    module.add_function(wrap_pyfunction!(_run_alive, module)?)?;
    module.add_function(wrap_pyfunction!(_run_join, module)?)?;
    // `PlayingMacro`, the thread `playing_threads` lists, is Python: it subclasses
    // `threading.Thread`.
    py.run(
        &CString::new(PLAYING_MACRO_SRC).map_err(|e| PyValueError::new_err(e.to_string()))?,
        Some(&module.dict()),
        None,
    )?;
    Ok(())
}
