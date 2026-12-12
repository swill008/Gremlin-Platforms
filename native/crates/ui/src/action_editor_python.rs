// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-9): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! H24 part b: the Python side of the action editor models: `gremlin_ui.
//! set_action_editor_backend(backend)` (`rust_action_editors.Backend`: `call(handle, name,
//! *args)`) and `gremlin_ui.new_action_editor(tag, handle, parent) -> address`. Kept apart
//! from `python.rs`, which holds the other screens' blocks.

use std::sync::Arc;

use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use pyo3::prelude::*;
use pyo3::IntoPyObjectExt;
use serde_json::Value;

use crate::action_editor_host::{self as host, EditorBackend, Handle, PyError};
use crate::python::{json_of_py, py_of_json, with_gil};

/// [`EditorBackend`] over one Python object. Every call takes the GIL through the shared
/// `with_gil` (a call can arrive from Qt with pyo3 attached and no GIL) and holds no Rust
/// lock while Python runs.
struct PyEditorBackend {
    backend: Py<PyAny>,
}

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

impl EditorBackend for PyEditorBackend {
    fn call(&self, handle: Handle, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
        with_gil(|py| {
            let mut items: Vec<Py<PyAny>> = Vec::with_capacity(args.len() + 2);
            items.push(handle.into_py_any(py).map_err(err(py))?);
            items.push(name.into_py_any(py).map_err(err(py))?);
            for arg in &args {
                items.push(py_of_json(py, arg).map_err(err(py))?);
            }
            let tuple = pyo3::types::PyTuple::new(py, items).map_err(err(py))?;
            match self.backend.bind(py).call_method1("call", tuple) {
                Ok(v) => Ok(json_of_py(&v)),
                Err(e) => {
                    if is_guard(py, &e) {
                        panic!("{e}");
                    }
                    Err(err(py)(e))
                }
            }
        })
    }
}

fn err(py: Python<'_>) -> impl Fn(PyErr) -> PyError + '_ {
    move |e: PyErr| PyError {
        class: e
            .get_type(py)
            .name()
            .map_or_else(|_| "Exception".to_owned(), |n| n.to_string()),
        text: e.value(py).to_string(),
    }
}

/// Installs the editors' Python backend (replaces an earlier one).
#[pyfunction]
fn set_action_editor_backend(backend: Py<PyAny>) {
    host::install(Arc::new(PyEditorBackend { backend }));
}

/// A new Rust editor model for the action `tag` with backend record `handle`, a child of the
/// `QObject` at `parent`; its address (0: the tag has no Rust editor).
#[pyfunction]
fn new_action_editor(tag: &str, handle: u64, parent: usize) -> usize {
    crate::action_editor_models::new_editor(tag, handle, parent)
}

/// A new Rust editor of one condition that is in no Condition action (`key`: its number in
/// the record `handle`, `kind`: its type name), a child of the `QObject` at `parent`.
#[pyfunction]
fn new_condition_editor(handle: u64, key: i64, kind: &str, parent: usize) -> usize {
    crate::action_editor_models::new_solo_condition_editor(handle, key, kind, parent)
}

/// A new Rust editor of one comparator that is in no condition (`kind`: "range", "pressed"
/// or "direction"), a child of the `QObject` at `parent`.
#[pyfunction]
fn new_comparator_editor(handle: u64, key: i64, kind: &str, parent: usize) -> usize {
    crate::action_editor_models::new_solo_comparator_editor(handle, key, kind, parent)
}

/// Calls the slot `name` of the editor object at `address` with `args` (lists, dicts and
/// numbers as JSON-like values); its value. Raises AttributeError for no such method.
#[pyfunction]
fn editor_invoke(
    py: Python<'_>,
    address: usize,
    name: &str,
    args: Vec<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let mut list = QList::<QVariant>::default();
    for arg in &args {
        list.append(variant_of_py(arg));
    }
    match crate::action_editor_models::invoke(address, name, &list) {
        Some(v) => py_of_variant(py, &v),
        None => Err(pyo3::exceptions::PyAttributeError::new_err(format!(
            "no method {name}"
        ))),
    }
}

/// A Python value as PySide hands it to a slot (a float keeps NaN and infinities).
fn variant_of_py(obj: &Bound<'_, PyAny>) -> QVariant {
    use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
    if obj.is_none() {
        QVariant::default()
    } else if let Ok(b) = obj.cast::<PyBool>() {
        QVariant::from(&b.is_true())
    } else if obj.cast::<PyInt>().is_ok() {
        match obj.extract::<i64>() {
            Ok(i) => match i32::try_from(i) {
                Ok(small) => QVariant::from(&small),
                Err(_) => QVariant::from(&i),
            },
            Err(_) => QVariant::from(&obj.extract::<f64>().unwrap_or(f64::NAN)),
        }
    } else if obj.cast::<PyFloat>().is_ok() {
        QVariant::from(&obj.extract::<f64>().unwrap_or(f64::NAN))
    } else if let Ok(t) = obj.cast::<PyString>() {
        QVariant::from(&QString::from(t.to_string().as_str()))
    } else if let Ok(d) = obj.cast::<PyDict>() {
        let mut map = QMap::<QMapPair_QString_QVariant>::default();
        for (k, v) in d.iter() {
            map.insert(QString::from(k.to_string().as_str()), variant_of_py(&v));
        }
        QVariant::from(&map)
    } else if obj.cast::<PyList>().is_ok() || obj.cast::<PyTuple>().is_ok() {
        let mut list = QList::<QVariant>::default();
        if let Ok(items) = obj.try_iter() {
            for item in items.flatten() {
                list.append(variant_of_py(&item));
            }
        }
        QVariant::from(&list)
    } else {
        QVariant::from(&QString::from(obj.to_string().as_str()))
    }
}

/// A slot's return value for Python.
fn py_of_variant(py: Python<'_>, v: &QVariant) -> PyResult<Py<PyAny>> {
    Ok(match v.type_name() {
        "bool" => v.value::<bool>().unwrap_or(false).into_py_any(py)?,
        "int" | "qlonglong" | "short" | "uint" => v.value::<i64>().unwrap_or(0).into_py_any(py)?,
        "double" | "float" => v.value::<f64>().unwrap_or(f64::NAN).into_py_any(py)?,
        "QString" => v
            .value::<QString>()
            .map(|t| t.to_string())
            .unwrap_or_default()
            .into_py_any(py)?,
        // A list: its items as these rules (a QObject item as ("__qobject__", address)).
        "QVariantList" | "QList<QVariant>" => {
            let items = v
                .value::<QList<QVariant>>()
                .unwrap_or_default()
                .iter()
                .map(|item| py_of_variant(py, item))
                .collect::<PyResult<Vec<_>>>()?;
            pyo3::types::PyList::new(py, items)?.into_any().unbind()
        }
        // A QObject as ("__qobject__", address): Python wraps it (rust_action_editors.invoke).
        "QObject*" => (
            "__qobject__",
            crate::action_editor_models::variant_address(v),
        )
            .into_py_any(py)?,
        _ => py.None(),
    })
}

/// Response Curve: an axis value for the editor `handle`'s live dot (`_on_event`, after
/// Python checked the event).
#[pyfunction]
fn rc_live_event(handle: u64, value: f64) {
    crate::action_editor_models::rc_live_event(handle, value);
}

/// Response Curve's `keptCurves()`: `[(type name, curve)]`, each curve as `rc_write` takes
/// it (`{"kind", "symmetric", "points" | "knots"}`).
#[pyfunction]
fn rc_kept_curves(py: Python<'_>, handle: u64) -> PyResult<Vec<(String, Py<PyAny>)>> {
    let kept = crate::action_editor_models::rc_kept_curves(handle).unwrap_or_default();
    kept.into_iter()
        .map(|(name, curve)| Ok((name, py_of_json(py, &curve)?)))
        .collect()
}

/// Response Curve's `restoreKept(kept)` from `rc_kept_curves` items; raises as Python did
/// (`KeyError` for an unknown type name).
#[pyfunction]
fn rc_restore_kept(handle: u64, kept: Vec<(String, Bound<'_, PyAny>)>) -> PyResult<()> {
    use crate::action_editors::curve::Kind;
    let mut items = Vec::new();
    for (name, curve) in kept {
        // `by_name[n]`: an unknown type name is a KeyError of the name.
        if Kind::from_name(&name).is_none() {
            return Err(pyo3::exceptions::PyKeyError::new_err(name));
        }
        items.push((name, json_of_py(&curve)));
    }
    crate::action_editor_models::rc_restore_kept(handle, items)
        .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.text))
}

/// Response Curve's `widget_size` (the editor's own number; tests read it).
#[pyfunction]
fn rc_widget_size(handle: u64) -> i64 {
    crate::action_editor_models::rc_widget_size(handle)
}

/// Macro: an event queued for an editor that was deleted while it recorded (`kind`
/// "event" or "osc", `args` as `recordEvent` / `recordOsc` take them). Raises what Python's
/// queued call raised on the deleted step list.
#[pyfunction]
fn macro_orphan_record(handle: u64, kind: &str, args: Bound<'_, PyAny>) -> PyResult<()> {
    match crate::action_editor_models::macro_orphan_record(handle, kind, &json_of_py(&args)) {
        Some(text) => Err(pyo3::exceptions::PyRuntimeError::new_err(text)),
        None => Ok(()),
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_action_editor_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_action_editor, m)?)?;
    m.add_function(wrap_pyfunction!(editor_invoke, m)?)?;
    m.add_function(wrap_pyfunction!(new_condition_editor, m)?)?;
    m.add_function(wrap_pyfunction!(new_comparator_editor, m)?)?;
    m.add_function(wrap_pyfunction!(rc_live_event, m)?)?;
    m.add_function(wrap_pyfunction!(rc_widget_size, m)?)?;
    m.add_function(wrap_pyfunction!(rc_kept_curves, m)?)?;
    m.add_function(wrap_pyfunction!(rc_restore_kept, m)?)?;
    m.add_function(wrap_pyfunction!(macro_orphan_record, m)?)?;
    Ok(())
}
