// SPDX-License-Identifier: GPL-3.0-only

//! Python's side of the device models (H25 part b): the device lists and shown names the
//! `DeviceListModel` reads (`gremlin/ui/device_models.py`'s backend object) and the functions
//! Python calls.

use std::sync::RwLock;

use pyo3::prelude::*;

use gremlin_core::event::InputType;
use gremlin_core::references::IdKey;

use crate::main_window::device::{
    type_name_of, DeviceFacts, DeviceInfo, DeviceInputFacts, DeviceRow, DeviceSource, LogicalFacts,
    LogicalInput,
};
use crate::main_window::hosts::MainWindowFacts;
use crate::main_window::PyError;
use crate::python::with_gil;

static BACKEND: RwLock<Option<Py<PyAny>>> = RwLock::new(None);

/// A device as Python hands it over: (guid, axes, buttons, hats, product id, vendor id, joystick
/// id, vJoy id).
type Row = (String, i64, i64, i64, i64, i64, i64, i64);

fn row_of(row: Row) -> DeviceRow {
    DeviceRow {
        guid: row.0,
        axis_count: row.1,
        button_count: row.2,
        hat_count: row.3,
        product_id: row.4,
        vendor_id: row.5,
        joystick_id: row.6,
        vjoy_id: row.7,
    }
}

/// The device lists, asked of the installed Python backend.
pub struct Source;

impl Source {
    fn call<T>(
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> Result<T, PyError> {
        crate::input_identifier_python::call_backend(&BACKEND, name, args, extract)
    }
}

impl DeviceSource for Source {
    fn input_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Self::call("devices", ("input",), |v| v.extract::<Vec<Row>>())
            .map(|rows| rows.into_iter().map(row_of).collect())
    }

    fn physical_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Self::call("devices", ("physical",), |v| v.extract::<Vec<Row>>())
            .map(|rows| rows.into_iter().map(row_of).collect())
    }

    fn vjoy_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Self::call("devices", ("virtual",), |v| v.extract::<Vec<Row>>())
            .map(|rows| rows.into_iter().map(row_of).collect())
    }

    fn joystick_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Self::call("devices", ("all",), |v| v.extract::<Vec<Row>>())
            .map(|rows| rows.into_iter().map(row_of).collect())
    }

    fn information_devices(&self) -> Result<Vec<(DeviceRow, String)>, PyError> {
        Self::call("information", (), |v| v.extract::<Vec<(Row, String)>>())
            .map(|rows| rows.into_iter().map(|(r, n)| (row_of(r), n)).collect())
    }

    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        Self::call("shown_name", (guid,), |v| v.extract())
    }
}

/// The hybrid's facts for the device models: Python's backends.
pub struct PyFacts;

impl MainWindowFacts for PyFacts {
    fn identifier(&self) -> &dyn DeviceFacts {
        &crate::input_identifier_python::Facts
    }
    fn device(&self) -> &dyn DeviceInputFacts {
        &DeviceFactsPy
    }
    fn source(&self) -> &dyn DeviceSource {
        &Source
    }
    fn logical(&self) -> &dyn LogicalFacts {
        &LogicalFactsPy
    }
    fn report(&self, error: &PyError) {
        report(error);
    }
    fn clock_now(&self) -> f64 {
        clock_now()
    }
    fn log_warning(&self, text: &str) {
        log_warning(text);
    }
}

/// Reports an exception a Python call raised, as PySide did for a Python slot or model
/// method that raised: `sys.excepthook`.
pub fn report(error: &PyError) {
    crate::input_identifier_python::print_error(error);
}

/// Installs the Python backend: `devices(kind) -> [row]` with kind "input", "physical",
/// "virtual" or "all", `information() -> [(row, note)]` and `shown_name(guid) -> str`.
#[pyfunction]
pub fn set_device_list_backend(backend: Py<PyAny>) {
    *BACKEND.write().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// A new `DeviceListModel` as a `QObject*` address, owned by the QObject at `parent` (0:
/// none, and the caller owns it).
#[pyfunction]
pub fn new_device_list_model(parent: usize) -> usize {
    with_gil(|_| crate::device_list_model::new_address(parent))
}

/// Python's signal `kind` (0 device change event, 1 profile changed, 2 device names changed).
#[pyfunction]
pub fn device_list_deliver(kind: i32) {
    crate::device_list_model::deliver(kind);
}

/// A new `UIState` as a `QObject*` address, owned by the QObject at `parent`.
#[pyfunction]
pub fn new_ui_state(parent: usize) -> usize {
    with_gil(|_| crate::ui_state_model::new_address(parent))
}

/// Python's signal `kind` (0 device change event, 1 profile changed) for every `UIState`.
#[pyfunction]
pub fn ui_state_deliver(kind: i32) {
    crate::ui_state_model::deliver(kind);
}

/// Calls a `UIState` slot now: `slot` 0 setCurrentDevice, 1 setCurrentInput, 2
/// clearKeyboardInput, 3 setCurrentMode, 4 setCurrentTab, 5 setCurrentRoom; `text`, `index` and
/// the identifier's address (0 for none) are the arguments the slot takes.
#[pyfunction]
pub fn ui_state_call(address: usize, slot: i32, text: &str, index: i32, object: usize) {
    crate::ui_state_model::call(address, slot, text, index, object);
}

/// What `Device` reads: the identifier facts for names and labels, and this backend for the
/// device's counts, its database mapping and the profile's input names.
pub struct DeviceFactsPy;

impl DeviceFacts for DeviceFactsPy {
    fn osc_label(&self, input_type: InputType, input_id: i64) -> Result<String, PyError> {
        crate::input_identifier_python::Facts.osc_label(input_type, input_id)
    }

    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        crate::input_identifier_python::Facts.shown_name(guid)
    }

    fn input_label(
        &self,
        input_type: InputType,
        input_id: &IdKey,
        guid: &str,
    ) -> Result<String, PyError> {
        crate::input_identifier_python::Facts.input_label(input_type, input_id, guid)
    }

    fn device_info(&self, guid: &str) -> Result<DeviceInfo, PyError> {
        Source::call("device_info", (guid,), |v| {
            let (axis_count, button_count, hat_count, axis_indices, guid_text): (
                i64,
                i64,
                i64,
                Vec<i64>,
                String,
            ) = v.extract()?;
            Ok(DeviceInfo {
                axis_count,
                button_count,
                hat_count,
                axis_indices,
                guid_text,
            })
        })
    }

    fn load_mapping(&self, guid: &str) -> Result<(), PyError> {
        Source::call("load_mapping", (guid,), |_| Ok(()))
    }
}

impl DeviceInputFacts for DeviceFactsPy {
    fn mapped_input_label(
        &self,
        input_type: InputType,
        input_id: i64,
        guid: &str,
    ) -> Result<String, PyError> {
        Source::call(
            "mapped_input_label",
            (input_type.name(), input_id, guid),
            |v| v.extract(),
        )
    }

    fn input_description(
        &self,
        guid: &str,
        input_type: InputType,
        input_id: i64,
        mode: &str,
    ) -> Result<Option<String>, PyError> {
        Source::call(
            "input_description",
            (guid, input_type.name(), input_id, mode),
            |v| v.extract(),
        )
    }
}

/// A new `Device` as a `QObject*` address, owned by the QObject at `parent`.
#[pyfunction]
pub fn new_device(parent: usize) -> usize {
    with_gil(|_| crate::device_model::new_address(parent))
}

/// Python's signal `kind` (0 device change event, 1 profile changed, 2 input item changed with
/// `index`) for every `Device`.
#[pyfunction]
pub fn device_deliver(kind: i32, index: i32) {
    crate::device_model::deliver(kind, index);
}

/// `inputIdentifier(index)` of the `Device` at `address`: the identifier's address, 0 for none.
#[pyfunction]
pub fn device_identifier_address(address: usize, index: i32) -> usize {
    crate::device_model::identifier_address(address, index)
}

/// The Logical Device's inputs, asked of the Python backend.
pub struct LogicalFactsPy;

fn names_of(types: &[InputType]) -> Vec<String> {
    types.iter().map(|t| type_name_of(*t).to_owned()).collect()
}

impl LogicalFacts for LogicalFactsPy {
    fn label_count(&self, types: &[InputType]) -> usize {
        Source::call("logical_label_count", (names_of(types),), |v| v.extract())
            .map(|n: usize| n)
            .unwrap_or_else(|e| {
                report(&e);
                0
            })
    }

    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalInput> {
        let rows: Result<Vec<(String, i64, String)>, PyError> =
            Source::call("logical_inputs", (names_of(types),), |v| v.extract());
        match rows {
            Ok(rows) => rows
                .into_iter()
                .filter_map(|(label, id, kind)| {
                    Some(LogicalInput {
                        choice_label: label,
                        id,
                        input_type: crate::main_window::device::type_from_text(&kind).ok()?,
                    })
                })
                .collect(),
            Err(e) => {
                report(&e);
                Vec::new()
            }
        }
    }

    fn device_guid(&self) -> String {
        Source::call("logical_guid", (), |v| v.extract()).unwrap_or_else(|e| {
            report(&e);
            String::new()
        })
    }
}

/// A new `LogicalDeviceSelectorModel` as a `QObject*` address, owned by the QObject at `parent`.
#[pyfunction]
pub fn new_logical_selector(parent: usize) -> usize {
    with_gil(|_| crate::logical_selector_model::new_address(parent))
}

/// Python's signal `kind` for the live objects of a class: `cls` 1 (selectors) with `kind` 0
/// `logicalDeviceModified`.
#[pyfunction]
pub fn registry_deliver(cls: i32, kind: i32) {
    crate::logical_selector_model::deliver(cls, kind);
}

/// Python's `clock.monotonic()` (tests may set the clock).
pub fn clock_now() -> f64 {
    Source::call("clock_now", (), |v| v.extract()).unwrap_or_else(|e| {
        report(&e);
        0.0
    })
}

/// A warning on Python's "system" log.
pub fn log_warning(text: &str) {
    if let Err(e) = Source::call("log_warning", (text,), |_| Ok(())) {
        report(&e);
    }
}

/// A new `DeviceAxisSeries` as a `QObject*` address, owned by the QObject at `parent`.
#[pyfunction]
pub fn new_axis_series(parent: usize) -> usize {
    with_gil(|_| crate::axis_series_model::new_address(parent))
}

/// A joystick event for every `DeviceAxisSeries`: `kind` 1 axis, 0 anything else.
#[pyfunction]
pub fn registry_axis_event(guid: &str, kind: i32, identifier: i32, value: f64, synthetic: bool) {
    crate::logical_selector_model::axis_event(guid, kind, identifier, value, synthetic);
}

/// A new `Backend` as a `QObject*` address, owned by the QObject at `parent` (0: none): `host` is
/// the Python host object (`gremlin/ui/backend_host.py`), `ui_state` the address of its `UIState`.
#[pyfunction]
pub fn new_backend(host: Py<PyAny>, ui_state: usize, parent: usize) -> usize {
    let link = crate::backend_python::PyLink {
        slot: std::sync::Arc::new(RwLock::new(Some(host))),
    };
    with_gil(|_| crate::backend_model::new_address(std::rc::Rc::new(link), ui_state, parent))
}

/// The exception the last failed `Backend.call` answered with (once), or `None`.
#[pyfunction]
pub fn backend_last_error() -> Option<Py<PyAny>> {
    crate::backend_python::take_last_error()
}
