// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-33): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-F: `gremlin.config.Configuration` over `core::config::Config` (D-RUST-J-HANDOVER,
//! claude/plans/rust-port-j0-contract.md section 4). The Python class keeps its public names
//! and the Python seams the program and the tests replace (`use()`, `_trace`, `_title`,
//! `_write_text`, the deferred save in `gremlin.deferred_write`, `history.record`); the
//! settings themselves, their checks and error texts, the file text, the reads and the
//! History comparison live here, in the Rust owner.
//!
//! One `RustConfig` per `Configuration`. Values cross as (kind, text) pairs
//! (`Value::wire`): Python makes the pair from its object and builds its object from the
//! pair, so Path, HatDirection, floats and lists are Python's own types on both sides.
//! The hooks the owner calls back (`trace`, `title`, `recorder`, `writer`, `on_change`)
//! are Python callables that look the module's current function up on each call. They
//! run on the thread that changed or saved, with the GIL that thread already holds; the
//! Rust owner holds no lock while one runs. An exception a hook raises is kept and raised
//! from the facade function that was running, as the Python code let it go up.

use std::path::Path;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::SystemClock;
use gremlin_core::config::{
    settings_history_title, ChangeFn, Config, Entry, Key, PropertyType, RecordFn, TitleFn, TraceFn,
    Value, WriteFn,
};
use gremlin_core::error::GremlinError;
use gremlin_core::pyjson::{self, Style};
use pyo3::exceptions::{PyKeyError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
use serde_json::{Map, Value as Json};

use crate::facade::python_exception;
use crate::python::with_gil;

type Raised = Arc<Mutex<Option<PyErr>>>;

/// The Python exception for an owner error: the class `python_exception` names, the error's
/// own text.
fn raise(py: Python<'_>, error: &GremlinError) -> PyErr {
    let (module, class) = python_exception(error);
    let text = match error {
        GremlinError::Gremlin(text) => text.as_str().to_owned(),
        other => other.to_string(),
    };
    py.import(module)
        .and_then(|m| m.getattr(class))
        .and_then(|c| c.call1((text.clone(),)))
        .map_or_else(
            |_| pyo3::exceptions::PyRuntimeError::new_err(text),
            PyErr::from_value,
        )
}

fn key_of(section: &str, group: &str, name: &str) -> Key {
    (section.to_owned(), group.to_owned(), name.to_owned())
}

fn json_text(value: &Json) -> String {
    pyjson::dumps(value, &Style::DEFAULT)
}

/// Python's `json.loads` of a JSON value.
fn loads<'py>(py: Python<'py>, value: &Json) -> PyResult<Bound<'py, PyAny>> {
    py.import("json")?
        .call_method1("loads", (json_text(value),))
}

fn value_of(kind: &str, text: &str) -> PyResult<Value> {
    Value::from_wire(kind, text).map_err(PyValueError::new_err)
}

fn properties_of(text: &str) -> PyResult<Map<String, Json>> {
    match pyjson::parse(text) {
        Ok(Json::Object(map)) => Ok(map),
        Ok(_) => Err(PyValueError::new_err("properties are not a dict")),
        Err(e) => Err(PyValueError::new_err(e)),
    }
}

fn type_of(name: &str) -> PyResult<PropertyType> {
    PropertyType::from_name(name)
        .ok_or_else(|| PyValueError::new_err(format!("unknown data type: {name}")))
}

/// An entry as the tuple Python holds:
/// (kind, text, type name, description, properties JSON, expose, registered).
type EntryTuple = (String, String, String, String, String, bool, bool);

fn tuple_of(entry: &Entry) -> EntryTuple {
    let (kind, text) = entry.value.wire();
    (
        kind.to_owned(),
        text,
        entry.data_type.name().to_owned(),
        entry.description.clone(),
        json_text(&Json::Object(entry.properties.clone())),
        entry.expose,
        entry.registered,
    )
}

fn entry_of(tuple: EntryTuple) -> PyResult<Entry> {
    let (kind, text, type_name, description, properties, expose, registered) = tuple;
    Ok(Entry {
        value: value_of(&kind, &text)?,
        data_type: type_of(&type_name)?,
        description,
        properties: properties_of(&properties)?,
        expose,
        registered,
    })
}

fn view_text(view: &std::collections::BTreeMap<String, Json>) -> String {
    json_text(&Json::Object(
        view.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
    ))
}

/// The settings of one `Configuration`.
#[pyclass(name = "RustConfig", module = "gremlin_ui")]
pub struct RustConfig {
    config: Arc<Config>,
    raised: Raised,
}

impl RustConfig {
    /// Raises what a hook raised during the call that just ended.
    fn finish<T>(&self, result: PyResult<T>) -> PyResult<T> {
        let held = self
            .raised
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        match (result, held) {
            (Err(e), _) | (Ok(_), Some(e)) => Err(e),
            (Ok(v), None) => Ok(v),
        }
    }
}

/// Keeps what a hook raised for the facade function to raise; the first one wins.
fn keep(raised: &Raised, error: PyErr) {
    let mut slot = raised
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if slot.is_none() {
        *slot = Some(error);
    }
}

#[pymethods]
impl RustConfig {
    /// The settings of `path`, not read yet (`load_now` reads them).
    #[new]
    fn new(path: &str) -> Self {
        Self {
            config: Arc::new(Config::unloaded(path, Arc::new(SystemClock))),
            raised: Arc::new(Mutex::new(None)),
        }
    }

    fn path(&self) -> String {
        self.config.path().display().to_string()
    }

    /// Hands the owner the Python functions it calls back (see the module text).
    fn use_hooks(
        &self,
        trace: Py<PyAny>,
        title: Py<PyAny>,
        recorder: Py<PyAny>,
        writer: Py<PyAny>,
        on_change: Py<PyAny>,
    ) {
        let raised = Arc::clone(&self.raised);
        let trace_fn: TraceFn = Arc::new({
            let raised = Arc::clone(&raised);
            move |action, window, function, path, result| {
                with_gil(|py| {
                    if let Err(e) = trace
                        .bind(py)
                        .call1((action, window, function, path, result))
                    {
                        keep(&raised, e);
                    }
                });
            }
        });
        let title_fn: TitleFn = Arc::new({
            let raised = Arc::clone(&raised);
            move |name, key| {
                with_gil(|py| {
                    title
                        .bind(py)
                        .call1((name, key))
                        .and_then(|t| t.extract::<String>())
                        .unwrap_or_else(|e| {
                            keep(&raised, e);
                            name.to_owned()
                        })
                })
            }
        });
        self.config.use_hooks(Some(trace_fn), Some(title_fn), None);
        let record_fn: RecordFn = Arc::new({
            let raised = Arc::clone(&raised);
            move |title, subject, before, after| {
                with_gil(|py| {
                    let called = (|| {
                        recorder.bind(py).call1((
                            title,
                            loads(py, &subject)?,
                            loads(py, &before)?,
                            loads(py, &after)?,
                        ))
                    })();
                    if let Err(e) = called {
                        keep(&raised, e);
                    }
                });
            }
        });
        self.config.use_recorder(Some(record_fn));
        let write_fn: WriteFn = Arc::new({
            let raised = Arc::clone(&raised);
            move |path: &Path, text: &str| {
                with_gil(|py| {
                    let path = path.display().to_string();
                    match writer.bind(py).call1((path, text)) {
                        Ok(_) => Ok(()),
                        Err(e) if e.is_instance_of::<pyo3::exceptions::PyOSError>(py) => {
                            // Python's `e.strerror or str(e)` is what the failure is told as.
                            let reason = e
                                .value(py)
                                .getattr("strerror")
                                .ok()
                                .and_then(|s| s.extract::<String>().ok())
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| e.value(py).to_string());
                            Err(std::io::Error::other(reason))
                        }
                        Err(e) => {
                            let text = e.value(py).to_string();
                            keep(&raised, e);
                            Err(std::io::Error::other(text))
                        }
                    }
                })
            }
        });
        self.config.use_writer(Some(write_fn));
        let change_fn: ChangeFn = Arc::new(move || {
            with_gil(|py| {
                if let Err(e) = on_change.bind(py).call0() {
                    keep(&raised, e);
                }
            });
        });
        self.config.use_on_change(Some(change_fn));
    }

    /// Reads the file now (the skip within a second and the waiting write are Python's).
    fn load_now(&self) -> PyResult<()> {
        self.config.load_now();
        self.finish(Ok(()))
    }

    /// Where the unreadable file was kept, once ("" when none was damaged).
    fn take_damaged_copy(&self) -> String {
        self.config.take_damaged_copy()
    }

    #[allow(clippy::too_many_arguments)]
    fn register(
        &self,
        py: Python<'_>,
        section: &str,
        group: &str,
        name: &str,
        type_name: &str,
        kind: &str,
        text: &str,
        description: &str,
        properties: &str,
        expose: bool,
    ) -> PyResult<()> {
        let result = self
            .config
            .register(
                section,
                group,
                name,
                type_of(type_name)?,
                value_of(kind, text)?,
                description,
                properties_of(properties)?,
                expose,
            )
            .map_err(|e| raise(py, &e));
        self.finish(result)
    }

    fn set(
        &self,
        py: Python<'_>,
        section: &str,
        group: &str,
        name: &str,
        kind: &str,
        text: &str,
    ) -> PyResult<()> {
        let result = self
            .config
            .set(section, group, name, value_of(kind, text)?)
            .map_err(|e| raise(py, &e));
        self.finish(result)
    }

    fn purge_unused(&self, py: Python<'_>, version: &str) -> PyResult<()> {
        let result = self.config.purge_unused(version).map_err(|e| raise(py, &e));
        self.finish(result)
    }

    /// The value as (kind, text).
    fn value(
        &self,
        py: Python<'_>,
        section: &str,
        group: &str,
        name: &str,
    ) -> PyResult<(String, String)> {
        self.config
            .value(section, group, name)
            .map(|v| {
                let (kind, text) = v.wire();
                (kind.to_owned(), text)
            })
            .map_err(|e| raise(py, &e))
    }

    fn data_type(
        &self,
        py: Python<'_>,
        section: &str,
        group: &str,
        name: &str,
    ) -> PyResult<String> {
        self.config
            .data_type(section, group, name)
            .map(|t| t.name().to_owned())
            .map_err(|e| raise(py, &e))
    }

    fn description(
        &self,
        py: Python<'_>,
        section: &str,
        group: &str,
        name: &str,
    ) -> PyResult<String> {
        self.config
            .description(section, group, name)
            .map_err(|e| raise(py, &e))
    }

    /// The properties as JSON text.
    fn properties(
        &self,
        py: Python<'_>,
        section: &str,
        group: &str,
        name: &str,
    ) -> PyResult<String> {
        self.config
            .properties(section, group, name)
            .map(|p| json_text(&Json::Object(p)))
            .map_err(|e| raise(py, &e))
    }

    fn expose(&self, py: Python<'_>, section: &str, group: &str, name: &str) -> PyResult<bool> {
        self.config
            .expose(section, group, name)
            .map_err(|e| raise(py, &e))
    }

    fn exists(&self, section: &str, group: &str, name: &str) -> bool {
        self.config.exists(section, group, name)
    }

    fn count(&self) -> usize {
        self.config.count()
    }

    fn sections(&self, only_exposed: bool) -> Vec<String> {
        self.config.sections(only_exposed)
    }

    fn groups(&self, section: &str, only_exposed: bool) -> Vec<String> {
        self.config.groups(section, only_exposed)
    }

    fn entries(&self, section: &str, group: &str, only_exposed: bool) -> Vec<String> {
        self.config.entries(section, group, only_exposed)
    }

    /// Writes the file now to `path`; None when it was written, else why it was not.
    fn save_now_to(&self, path: &str) -> PyResult<Option<String>> {
        let result = Ok(self
            .config
            .save_now_to(Path::new(path))
            .err()
            .map(|e| match e {
                GremlinError::Io { source, .. } => source.to_string(),
                other => other.to_string(),
            }));
        self.finish(result)
    }

    /// What History compares as of the last read or save, as JSON text (None: nothing yet).
    fn history_view(&self) -> Option<String> {
        self.config.history_view().map(|v| view_text(&v))
    }

    fn set_history_view(&self, view: Option<&str>) -> PyResult<()> {
        let parsed = match view {
            None => None,
            Some(text) => Some(properties_of(text)?.into_iter().collect()),
        };
        self.config.set_history_view(parsed);
        Ok(())
    }

    /// What History compares now, as JSON text.
    fn current_view(&self) -> String {
        view_text(&self.config.current_view())
    }

    /// One setting's History form as JSON text, None when History leaves it out.
    fn view_entry(&self, section: &str, group: &str, name: &str) -> Option<String> {
        let key = key_of(section, group, name);
        let wanted = format!("{section}/{group}/{name}");
        self.config.entry_raw(&key)?;
        self.config.current_view().get(&wanted).map(json_text)
    }

    /// Every setting as ((section, group, name), entry tuple), in key order.
    fn snapshot<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let items: Vec<Bound<'py, PyTuple>> = self
            .config
            .snapshot()
            .into_iter()
            .map(|(key, entry)| {
                PyTuple::new(
                    py,
                    [
                        key.into_pyobject(py)?.into_any(),
                        tuple_of(&entry).into_pyobject(py)?.into_any(),
                    ],
                )
            })
            .collect::<PyResult<_>>()?;
        PyList::new(py, items)
    }

    /// Puts every setting back as `snapshot` gave them (no checks, no save).
    fn restore(&self, entries: Vec<(Key, EntryTuple)>) -> PyResult<()> {
        let mut parsed = Vec::with_capacity(entries.len());
        for (key, tuple) in entries {
            parsed.push((key, entry_of(tuple)?));
        }
        self.config.restore(parsed);
        Ok(())
    }

    fn entry_raw(&self, section: &str, group: &str, name: &str) -> Option<EntryTuple> {
        self.config
            .entry_raw(&key_of(section, group, name))
            .map(|e| tuple_of(&e))
    }

    fn put_raw(&self, section: &str, group: &str, name: &str, entry: EntryTuple) -> PyResult<()> {
        self.config
            .put_raw(key_of(section, group, name), entry_of(entry)?);
        Ok(())
    }

    fn remove_raw(&self, section: &str, group: &str, name: &str) -> PyResult<()> {
        let key = key_of(section, group, name);
        let mut kept = self.config.snapshot();
        let before = kept.len();
        kept.retain(|(k, _)| *k != key);
        if kept.len() == before {
            return Err(PyKeyError::new_err(format!("{section}/{group}/{name}")));
        }
        self.config.restore(kept);
        Ok(())
    }
}

/// `gremlin.config.settings_history_title(keys)`: the names Options shows, a repeated name
/// once; `title(name, key)` is Python's `_title`.
#[pyfunction]
fn config_settings_history_title(keys: Vec<String>, title: Py<PyAny>) -> PyResult<String> {
    let failed: Raised = Arc::new(Mutex::new(None));
    let title_fn: TitleFn = Arc::new({
        let failed = Arc::clone(&failed);
        move |name, key| {
            with_gil(|py| {
                title
                    .bind(py)
                    .call1((name, key))
                    .and_then(|t| t.extract::<String>())
                    .unwrap_or_else(|e| {
                        keep(&failed, e);
                        name.to_owned()
                    })
            })
        }
    });
    let text = settings_history_title(Some(&title_fn), &keys);
    let held = failed
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    held.map_or(Ok(text), Err)
}

/// The facade's names in the `gremlin_ui` module (one line in `python.rs`).
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustConfig>()?;
    m.add_function(wrap_pyfunction!(config_settings_history_title, m)?)?;
    Ok(())
}
