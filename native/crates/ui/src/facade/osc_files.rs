// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-35): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-E: `gremlin.osc_device_file` over `core::osc_files::OscFiles` (D-RUST-J-HANDOVER,
//! claude/plans/rust-port-j0-contract.md section 4). The Python module keeps its public
//! names and the seams the program and the tests replace (`path`, `_rows`, `new_id`, `trace`,
//! `store`, `gremlin.signal.signal`); the cleaning rules, the file edits, the trace lines,
//! the notices and their order live here, in the Rust owner.
//!
//! One `RustOscFiles` per module. The owner reaches Python only through `hooks`, one Python
//! object whose methods look the module's current function up on each call:
//! `path()`, `write_path()`, `trace_on()`, `trace(text, warning)`, `new_id()`,
//! `read_path(path)` (the document as JSON text) and `update_path(path, change, who,
//! report)` (`change(text)` gives `(keep, text)`). The module store is Python's until its
//! own facade lands (J1-E, owner 3); the notices go to Python's `signal` through
//! [`PySignals`] until the Rust hub's bridge (J1-B) replaces it. An exception a hook raises
//! is kept and raised from the facade function that was running, as the Python code let it
//! go up. The Rust owner holds no lock while a hook runs.
//!
//! Structured values cross as JSON text (`gremlin_core::pyjson` here, Python's `json`
//! there), so Python's float, int and bool types come back as they went in.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::osc_files::{self, OscError, OscFiles, OscFilesHooks, OscResult, SaveRows};
use gremlin_core::owners::{Doc, FileOwner, OscFilesOwner};
use pyo3::exceptions::{PyOverflowError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use serde_json::Value as Json;

use super::py_bridge::{
    finish, guarded, json_text, keep, parse, PyHooks, PySignals, PyStore, Raised,
};
use crate::python::with_gil;

impl OscFilesHooks for PyHooks {
    fn path(&self) -> OscResult<PathBuf> {
        self.path_of("path")
    }

    fn write_path(&self) -> OscResult<PathBuf> {
        self.path_of("write_path")
    }

    fn trace_on(&self) -> OscResult<bool> {
        self.call(
            "trace_on",
            |py| pyo3::types::PyTuple::new(py, Vec::<Py<PyAny>>::new()),
            |r| r.is_truthy(),
        )
        .ok_or_else(|| OscError::Hook("trace_on failed".into()))
    }

    fn trace(&self, text: &str, warning: Option<bool>) -> OscResult<()> {
        self.call(
            "trace",
            |py| {
                pyo3::types::PyTuple::new(
                    py,
                    [
                        text.into_pyobject(py)?.into_any(),
                        match warning {
                            Some(w) => pyo3::types::PyBool::new(py, w).to_owned().into_any(),
                            None => py.None().into_bound(py),
                        },
                    ],
                )
            },
            |_| Ok(()),
        )
        .ok_or_else(|| OscError::Hook("trace failed".into()))
    }

    fn new_id(&self) -> OscResult<String> {
        self.call(
            "new_id",
            |py| pyo3::types::PyTuple::new(py, Vec::<Py<PyAny>>::new()),
            |r| r.extract::<String>(),
        )
        .ok_or_else(|| OscError::Hook("new_id failed".into()))
    }
}

/// OSC's module file.
#[pyclass(name = "RustOscFiles", module = "gremlin_ui")]
pub struct RustOscFiles {
    files: Arc<OscFiles>,
    raised: Raised,
}

impl RustOscFiles {
    fn finish<T>(&self, result: OscResult<T>) -> PyResult<T> {
        finish(&self.raised, result)
    }
}

fn doc_json(doc: &Doc) -> String {
    json_text(&Json::Object(doc.clone()))
}

fn docs_json(docs: &[Doc]) -> String {
    json_text(&Json::Array(
        docs.iter().cloned().map(Json::Object).collect(),
    ))
}

fn object_of(value: Json) -> Doc {
    match value {
        Json::Object(m) => m,
        _ => Doc::new(),
    }
}

#[pymethods]
impl RustOscFiles {
    /// The owner over the module's hooks (see the module text).
    #[new]
    fn new(hooks: Py<PyAny>) -> Self {
        let raised: Raised = Arc::new(Mutex::new(None));
        let py_hooks = Arc::new(PyHooks {
            hooks,
            raised: Arc::clone(&raised),
        });
        let files = OscFiles::new(
            Arc::new(PyStore {
                hooks: Arc::clone(&py_hooks),
            }),
            Arc::new(PySignals {
                raised: Arc::clone(&raised),
            }),
            py_hooks,
        );
        Self {
            files: Arc::new(files),
            raised,
        }
    }

    fn read_inputs(&self) -> PyResult<String> {
        guarded(|| {
            let rows = self.finish(self.files.read_inputs())?;
            Ok(docs_json(&rows))
        })
    }

    fn read_server(&self) -> PyResult<String> {
        guarded(|| {
            let doc = self.finish(self.files.read_server())?;
            Ok(doc_json(&doc))
        })
    }

    fn read_targets(&self) -> PyResult<String> {
        guarded(|| {
            let rows = self.finish(self.files.read_targets())?;
            Ok(docs_json(&rows))
        })
    }

    fn read_feedback(&self) -> PyResult<String> {
        guarded(|| {
            let rows = self.finish(self.files.read_feedback())?;
            Ok(docs_json(&rows))
        })
    }

    fn write_server(&self, settings: &str, who: &str) -> PyResult<bool> {
        guarded(|| {
            let settings = parse(settings)?;
            self.finish(self.files.write_server_json(&settings, who))
        })
    }

    fn write_targets(&self, targets: &str, who: &str) -> PyResult<bool> {
        guarded(|| {
            let targets = parse(targets)?;
            self.finish(self.files.write_targets_json(&targets, who))
        })
    }

    fn write_feedback(&self, rows: &str, who: &str) -> PyResult<bool> {
        guarded(|| {
            let rows = parse(rows)?;
            self.finish(self.files.write_feedback_json(&rows, who))
        })
    }

    /// `save(rows, who)`'s file edit: `rows` is JSON `{to_dict, unreadable, layout, names,
    /// loaded}` the module made from the page's rows.
    fn save(&self, rows: &str, who: &str) -> PyResult<bool> {
        guarded(|| {
            let Json::Object(mut given) = parse(rows)? else {
                return Err(PyValueError::new_err("rows are not a dict"));
            };
            let unreadable = match given.remove("unreadable") {
                Some(Json::Array(items)) => items
                    .into_iter()
                    .filter_map(|pair| match pair {
                        Json::Array(mut p) if p.len() == 2 => {
                            let entry = p.pop()?;
                            let index = p.pop()?.as_u64()?;
                            Some((usize::try_from(index).ok()?, entry))
                        }
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let save = SaveRows {
                to_dict: given.remove("to_dict").unwrap_or(Json::Null),
                unreadable,
                layout: given.remove("layout").unwrap_or(Json::Null),
                names: object_of(given.remove("names").unwrap_or(Json::Null)),
                loaded: object_of(given.remove("loaded").unwrap_or(Json::Null)),
            };
            self.finish(self.files.save_rows(&save, who))
        })
    }

    fn ensure_companion_target(&self, who: &str) -> PyResult<String> {
        guarded(|| {
            let target = self.finish(self.files.ensure_companion_target(who))?;
            Ok(doc_json(&target))
        })
    }

    /// `_note_cleaned(raw)`.
    fn trace_cleaned(&self, raw: &str) -> PyResult<()> {
        guarded(|| {
            let raw = parse(raw)?;
            self.finish(self.files.trace_cleaned(Some(&raw)))
        })
    }

    /// The "loaded" trace line of `load()`.
    fn trace_loaded(&self, doc: &str, unreadable: usize) -> PyResult<()> {
        guarded(|| {
            let doc = object_of(parse(doc)?);
            self.finish(self.files.trace_loaded(&doc, unreadable))
        })
    }

    /// `store._reload_osc`'s notices after the file was read again.
    fn reloaded(&self, warnings: Vec<String>) -> PyResult<()> {
        guarded(|| {
            self.files.reloaded(&warnings);
            self.finish(Ok(()))
        })
    }
}

/// `clean_server(raw)`.
#[pyfunction]
fn osc_file_clean_server(raw: &str) -> PyResult<String> {
    guarded(|| {
        let raw = parse(raw)?;
        osc_files::clean_server(Some(&raw))
            .map(|doc| doc_json(&doc))
            .map_err(|e| match e {
                OscError::Overflow(text) => PyOverflowError::new_err(text),
                OscError::Hook(text) => PyRuntimeError::new_err(text),
            })
    })
}

/// `clean_senders(raw)`.
#[pyfunction]
fn osc_file_clean_senders(raw: &str) -> PyResult<String> {
    guarded(|| {
        let raw = parse(raw)?;
        Ok(json_text(&Json::Array(osc_files::clean_senders(Some(
            &raw,
        )))))
    })
}

/// `sender_entry(text)`: None when it is neither an IP address nor a range.
#[pyfunction]
fn osc_file_sender_entry(raw: &str) -> PyResult<Option<String>> {
    guarded(|| {
        let value = parse(raw)?;
        let text = match &value {
            Json::Null => String::new(),
            Json::String(s) => s.clone(),
            other => gremlin_core::py_repr::value_str(other),
        };
        Ok(osc_files::sender_entry(&text))
    })
}

/// `clean_targets(raw)`; `new_id` is the module's current `new_id`.
#[pyfunction]
fn osc_file_clean_targets(raw: &str, new_id: Py<PyAny>) -> PyResult<String> {
    guarded(|| {
        let raw = parse(raw)?;
        let failed: Raised = Arc::new(Mutex::new(None));
        let rows = osc_files::clean_targets(Some(&raw), &mut || next_id(&new_id, &failed));
        let rows = finish(&failed, rows)?;
        Ok(docs_json(&rows))
    })
}

/// `clean_feedback(raw)`; `new_id` is the module's current `new_id`.
#[pyfunction]
fn osc_file_clean_feedback(raw: &str, new_id: Py<PyAny>) -> PyResult<String> {
    guarded(|| {
        let raw = parse(raw)?;
        let failed: Raised = Arc::new(Mutex::new(None));
        let rows = osc_files::clean_feedback(Some(&raw), &mut || next_id(&new_id, &failed));
        let rows = finish(&failed, rows)?;
        Ok(docs_json(&rows))
    })
}

fn next_id(new_id: &Py<PyAny>, failed: &Raised) -> OscResult<String> {
    with_gil(|py| {
        new_id
            .bind(py)
            .call0()
            .and_then(|r| r.extract::<String>())
            .map_err(|e| {
                keep(failed, e);
                OscError::Hook("new_id failed".into())
            })
    })
}

/// `default_target()`.
#[pyfunction]
fn osc_file_default_target() -> String {
    doc_json(&osc_files::default_target())
}

/// `find_companion_target(targets)` over targets the caller has.
#[pyfunction]
fn osc_file_find_companion_target(targets: &str) -> PyResult<Option<String>> {
    guarded(|| {
        let Json::Array(items) = parse(targets)? else {
            return Ok(None);
        };
        let docs: Vec<Doc> = items
            .into_iter()
            .map(|item| match item {
                Json::Object(m) => m,
                _ => Doc::new(),
            })
            .collect();
        Ok(osc_files::find_companion_target(&docs).map(|d| doc_json(&d)))
    })
}

/// `_read_names(doc)`.
#[pyfunction]
fn osc_file_read_names(doc: &str) -> PyResult<String> {
    guarded(|| {
        let doc = object_of(parse(doc)?);
        Ok(doc_json(&osc_files::read_names(&doc)))
    })
}

/// What a screen backend reads OSC's file through while the hybrid lives: the same owner,
/// but a Python exception a hook raised during the call is taken out of the facade's slot
/// (the next facade function would raise it for a call that did not fail) and is the
/// error's text, `Type: message`, as the Python backend's log line carried it.
// TEMP (TMP-35): removed at J3 (the switch); the hybrid's reads of the file for a Rust screen backend
struct UiOscFiles {
    files: Arc<OscFiles>,
    raised: Raised,
}

impl UiOscFiles {
    fn read<T>(&self, result: OscResult<T>) -> OscResult<T> {
        let held = self
            .raised
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        match held {
            Some(error) => Err(OscError::Hook(with_gil(|py| {
                let kind = error
                    .get_type(py)
                    .name()
                    .map_or_else(|_| "Exception".to_owned(), |n| n.to_string());
                format!("{kind}: {}", error.value(py))
            }))),
            None => result,
        }
    }
}

impl FileOwner for UiOscFiles {
    fn owner_name(&self) -> &'static str {
        self.files.owner_name()
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        self.files.owned_paths()
    }
    fn flush(&self) {
        self.files.flush();
    }
}

impl OscFilesOwner for UiOscFiles {
    fn read_server(&self) -> OscResult<Doc> {
        self.read(self.files.read_server())
    }
    fn read_targets(&self) -> OscResult<Vec<Doc>> {
        self.read(self.files.read_targets())
    }
    fn read_feedback(&self) -> OscResult<Vec<Doc>> {
        self.read(self.files.read_feedback())
    }
    fn read_inputs(&self) -> OscResult<Vec<Doc>> {
        self.read(self.files.read_inputs())
    }
    fn write_server(&self, settings: &Doc, who: &str) -> OscResult<bool> {
        self.read(self.files.write_server(settings, who))
    }
    fn write_targets(&self, targets: &[Doc], who: &str) -> OscResult<bool> {
        self.read(self.files.write_targets(targets, who))
    }
    fn write_feedback(&self, rows: &[Doc], who: &str) -> OscResult<bool> {
        self.read(self.files.write_feedback(rows, who))
    }
    fn save_if_dirty(&self, who: &str) -> OscResult<bool> {
        self.read(self.files.save_if_dirty(who))
    }
    fn new_id(&self) -> OscResult<String> {
        self.read(self.files.new_id())
    }
}

/// J2-W2A: the OSC Add window's Listening text reads OSC's file through the Rust backend
/// (`backends::osc_info`) over this owner; Python's `_OscInfoBackend` is gone.
#[pyfunction]
fn use_rust_osc_info_backend(files: PyRef<'_, RustOscFiles>) {
    crate::backends::osc_info::install(Arc::new(UiOscFiles {
        files: Arc::clone(&files.files),
        raised: Arc::clone(&files.raised),
    }));
}

/// The facade's names in the `gremlin_ui` module (one line in `python.rs`).
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustOscFiles>()?;
    m.add_function(wrap_pyfunction!(use_rust_osc_info_backend, m)?)?;
    m.add_function(wrap_pyfunction!(osc_file_clean_server, m)?)?;
    m.add_function(wrap_pyfunction!(osc_file_clean_senders, m)?)?;
    m.add_function(wrap_pyfunction!(osc_file_sender_entry, m)?)?;
    m.add_function(wrap_pyfunction!(osc_file_clean_targets, m)?)?;
    m.add_function(wrap_pyfunction!(osc_file_clean_feedback, m)?)?;
    m.add_function(wrap_pyfunction!(osc_file_default_target, m)?)?;
    m.add_function(wrap_pyfunction!(osc_file_find_companion_target, m)?)?;
    m.add_function(wrap_pyfunction!(osc_file_read_names, m)?)?;
    Ok(())
}
