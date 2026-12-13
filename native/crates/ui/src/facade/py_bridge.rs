// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-35): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-E: the pieces the store facades share (D-RUST-J-HANDOVER): the Python object whose
//! methods the Rust owner calls back ([`PyHooks`]), Python's module store as a
//! `ModuleStoreOwner` ([`PyStore`], until the module store's own Rust owner is wired in),
//! Python's `signal` as a `NoticeHub` ([`PySignals`], until the Rust hub's bridge (J1-B)
//! replaces it) and the error and panic rules every facade keeps. An exception a hook raises
//! is kept and raised from the facade function that was running. No lock of the Rust owner is
//! held while a hook runs.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::error::{ErrorText, GremlinError, Result as CoreResult};
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::osc_files::{OscError, OscResult};
use gremlin_core::owners::{Doc, FileOwner, ModuleStoreOwner};
use gremlin_core::pyjson::{self, Style};
use pyo3::exceptions::{PyOverflowError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyCFunction;
use serde_json::Value as Json;

use crate::python::with_gil;

pub(crate) type Raised = Arc<Mutex<Option<PyErr>>>;

/// Keeps what a hook raised for the facade function to raise; the first one wins.
pub(crate) fn keep(raised: &Raised, error: PyErr) {
    let mut slot = raised
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if slot.is_none() {
        *slot = Some(error);
    }
}

pub(crate) fn json_text(value: &Json) -> String {
    pyjson::dumps(value, &Style::DEFAULT)
}

pub(crate) fn parse(text: &str) -> PyResult<Json> {
    pyjson::parse(text).map_err(PyValueError::new_err)
}

/// A panic in the owner is a `RuntimeError`, never an unwind into Python.
pub(crate) fn guarded<T>(body: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)).unwrap_or_else(|_| {
        Err(PyRuntimeError::new_err(
            "OSC file owner: an internal error (panic)",
        ))
    })
}

/// The module's hooks (the Python object) as the Rust owner's hooks.
pub(crate) struct PyHooks {
    pub(crate) hooks: Py<PyAny>,
    pub(crate) raised: Raised,
}

impl PyHooks {
    pub(crate) fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyTuple>>,
        read: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> Option<T> {
        with_gil(|py| {
            let called = (|| {
                let result = self.hooks.bind(py).call_method1(name, args(py)?)?;
                read(result)
            })();
            match called {
                Ok(v) => Some(v),
                Err(e) => {
                    keep(&self.raised, e);
                    None
                }
            }
        })
    }

    pub(crate) fn path_of(&self, name: &str) -> OscResult<PathBuf> {
        self.call(
            name,
            |py| pyo3::types::PyTuple::new(py, Vec::<Py<PyAny>>::new()),
            |r| r.str()?.extract::<String>(),
        )
        .map(PathBuf::from)
        .ok_or_else(|| OscError::Hook(format!("{name} failed")))
    }
}

/// A pointer to the closure `update_path` was given, valid only while the Python
/// `store.update_path` call that runs it is running.
struct ChangePtr(*mut (dyn FnMut(&mut Doc) -> bool + 'static));

// SAFETY: the pointer is used only by `call_change`, on the thread that is inside the
// `update_path` call below, which clears it before it returns.
#[allow(unsafe_code)]
unsafe impl Send for ChangePtr {}

/// The module store (Python's, until its own facade lands) as a `ModuleStoreOwner`.
pub(crate) struct PyStore {
    pub(crate) hooks: Arc<PyHooks>,
}

impl FileOwner for PyStore {
    fn owner_name(&self) -> &'static str {
        "module_store (Python)"
    }

    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn flush(&self) {}
}

impl ModuleStoreOwner for PyStore {
    fn read_path(&self, path: &Path) -> Doc {
        let text = path.display().to_string();
        let held = self.hooks.call(
            "read_path",
            |py| pyo3::types::PyTuple::new(py, [text.into_pyobject(py)?]),
            |r| r.extract::<String>(),
        );
        match held.and_then(|t| pyjson::parse(&t).ok()) {
            Some(Json::Object(doc)) => doc,
            _ => Doc::new(),
        }
    }

    #[allow(unsafe_code)] // one lifetime erase for the change closure, see SAFETY below
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        who: &str,
        report: bool,
    ) -> CoreResult<bool> {
        // SAFETY: the erased borrow is used only while `result` is being computed (Python's
        // `store.update_path` runs `change` before it returns) and is cleared right after.
        let erased: &'static mut (dyn FnMut(&mut Doc) -> bool + 'static) =
            unsafe { std::mem::transmute(change) };
        let slot = Arc::new(Mutex::new(Some(ChangePtr(erased as *mut _))));
        let text = path.display().to_string();
        let who = who.to_owned();
        let raised = Arc::clone(&self.hooks.raised);
        let result = self.hooks.call(
            "update_path",
            {
                let slot = Arc::clone(&slot);
                move |py| {
                    let callback = PyCFunction::new_closure(py, None, None, {
                        let slot = Arc::clone(&slot);
                        move |args, _kwargs| -> PyResult<(bool, String)> {
                            let doc_text: String = args.get_item(0)?.extract()?;
                            let Json::Object(mut doc) = parse(&doc_text)? else {
                                return Err(PyValueError::new_err("a module file is a dict"));
                            };
                            let mut guard = slot
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            let Some(ptr) = guard.as_mut() else {
                                return Err(PyRuntimeError::new_err("the change is over"));
                            };
                            // SAFETY: see `ChangePtr`; the pointer is live inside the call.
                            #[allow(unsafe_code)]
                            let keep_it = unsafe { (*ptr.0)(&mut doc) };
                            Ok((keep_it, json_text(&Json::Object(doc))))
                        }
                    })?;
                    pyo3::types::PyTuple::new(
                        py,
                        [
                            text.into_pyobject(py)?.into_any(),
                            callback.into_any(),
                            who.into_pyobject(py)?.into_any(),
                            pyo3::types::PyBool::new(py, report).to_owned().into_any(),
                        ],
                    )
                }
            },
            |r| r.is_truthy(),
        );
        slot.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        result.ok_or_else(|| {
            let _ = &raised;
            // UNLOGGED: stands for the exception the module store raised, which logged itself in Python.
            GremlinError::Gremlin(ErrorText::unlogged("the module store failed"))
        })
    }

    fn delete_path(&self, _path: &Path, _who: &str) -> CoreResult<()> {
        Err(Self::not_here("delete_path"))
    }

    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        Self::not_here("delete").to_string()
    }

    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> CoreResult<PathBuf> {
        Err(Self::not_here("ensure_device_dir"))
    }

    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

/// What the OSC and Logical Device owners never ask of the module store: the device-folder
/// calls belong to `core::store_host::StoreHost` (the Python module reaches it through
/// `facade/module_store.rs`).
impl PyStore {
    fn not_here(what: &str) -> GremlinError {
        // UNLOGGED: Rust-only guard for a call no owner makes; Python has no such error.
        GremlinError::MissingImplementation(ErrorText::unlogged(format!(
            "the module store's {what} (not asked here)"
        )))
    }
}

/// Notices into Python's `gremlin.signal.signal`, looked up on each send (a test replaces
/// it); a topic Python's signal does not have is skipped, as `getattr(signal, name, None)`.
pub(crate) struct PySignals {
    pub(crate) raised: Raised,
}

impl NoticeHub for PySignals {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }

    fn unsubscribe(&self, _: SubscriptionId) {}

    fn send(&self, notice: Notice, _origin: Origin) {
        let (name, args): (&str, Vec<String>) = match &notice {
            Notice::Plain(topic) => (topic.python_name(), Vec::new()),
            Notice::ShowNotification { title, text } => {
                ("showNotification", vec![title.clone(), text.clone()])
            }
            other => (other.topic().python_name(), Vec::new()),
        };
        with_gil(|py| {
            let sent = (|| -> PyResult<()> {
                let signal = py.import("gremlin.signal")?.getattr("signal")?;
                let Ok(topic) = signal.getattr(name) else {
                    return Ok(());
                };
                if topic.is_none() {
                    return Ok(());
                }
                topic.call_method1("emit", pyo3::types::PyTuple::new(py, args)?)?;
                Ok(())
            })();
            if let Err(e) = sent {
                keep(&self.raised, e);
            }
        });
    }
}

/// What `finish` raises for an owner error with no kept exception.
pub(crate) fn raise_for(error: OscError) -> PyErr {
    match error {
        OscError::Overflow(text) => PyOverflowError::new_err(text),
        OscError::Hook(text) => PyRuntimeError::new_err(text),
    }
}

/// Raises what a hook raised during the call that just ended, else the owner's error.
pub(crate) fn finish<T>(raised: &Raised, result: OscResult<T>) -> PyResult<T> {
    let held = raised
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    match (result, held) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(raise_for(e)),
    }
}
