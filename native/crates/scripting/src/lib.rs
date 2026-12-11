// SPDX-License-Identifier: GPL-3.0-only

//! PyO3 embedding and the script bindings. The only crate that takes the GIL.
//!
//! User scripts stay Python and run in one embedded interpreter on the input thread
//! (claude/plans/rust-port.md, decision 4a). The GIL is taken only inside `ScriptHost`
//! calls: loading a script and calling one of its callbacks.
//!
//! Which Python: PyO3 builds against the interpreter named by `PYO3_PYTHON` (or `python`
//! on `PATH`) and links its `python3XY.dll`. For tests that is the Poetry venv's base
//! Python (3.13); `python313.dll` must be on `PATH` when the tests run. The packaged
//! program ships `python313.dll`, the standard library (`python313.zip`, `DLLs\*.pyd`)
//! and a `python313._pth` file beside the DLL. A `._pth` file puts Python in isolated
//! mode on Windows (no `PYTHONPATH`, `PYTHONHOME` or user site-packages, `sys.path`
//! exactly as listed), with no `unsafe` init code here. `isolate_sys_path` below also
//! resets `sys.path` after start-up, so a development build is isolated the same way.

#![deny(unsafe_code)]

use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use gremlin_core::{GremlinError, Result};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyModule};

const TYPES_SRC: &str = include_str!("stubs/types.py");
const USER_SCRIPT_SRC: &str = include_str!("stubs/user_script.py");

/// Resets `sys.path` to the standard library plus the host's folders. Run once after start-up.
const ISOLATE_SRC: &str = r#"
import os as _os, sys as _sys
_lib = _os.path.normcase(_os.path.dirname(_os.__file__))
_keep = {
    _lib,
    _os.path.normcase(_os.path.join(_sys.base_prefix, "DLLs")),
    _os.path.normcase(_os.path.join(
        _sys.base_prefix, "python%d%d.zip" % _sys.version_info[:2])),
}
_sys.path[:] = [p for p in _sys.path if _os.path.normcase(p) in _keep] + list(host_path)
_sys.path_importer_cache.clear()
"#;

/// Index of a callback in `ScriptHost::callbacks`.
pub type CallbackId = usize;

/// Where a script callback is bound: the variable's name, its input and the mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackInfo {
    pub variable: String,
    /// `gremlin.types.InputType` member name, e.g. `JoystickButton`.
    pub input_type: String,
    pub input_id: i64,
    pub mode: String,
}

/// The input event handed to a callback as a `gremlin.types.Event`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptEvent {
    /// `gremlin.types.InputType` member name.
    pub input_type: String,
    pub identifier: i64,
    pub mode: String,
    pub value: Option<f64>,
    pub is_pressed: Option<bool>,
}

struct Registered {
    info: CallbackInfo,
    func: Py<PyAny>,
}

/// `gremlin.user_script._register`: the decorators hand each callback to the host here.
#[pyclass(frozen)]
struct Registry {
    entries: Mutex<Vec<Registered>>,
}

#[pymethods]
impl Registry {
    fn __call__(
        &self,
        callback: Py<PyAny>,
        variable: String,
        input_type: String,
        input_id: i64,
        mode: String,
    ) -> PyResult<()> {
        let mut entries = self
            .entries
            .try_lock()
            .map_err(|_| pyo3::exceptions::PyRuntimeError::new_err("script registry busy"))?;
        entries.push(Registered {
            info: CallbackInfo {
                variable,
                input_type,
                input_id,
                mode,
            },
            func: callback,
        });
        Ok(())
    }
}

fn py_err(context: &str, err: PyErr) -> GremlinError {
    GremlinError::Gremlin(format!("{context}: {err}"))
}

fn c_string(text: &str) -> Result<CString> {
    CString::new(text).map_err(|e| GremlinError::Gremlin(format!("NUL in Python source: {e}")))
}

/// Runs `src` in a new module `name` and enters it in `sys.modules`.
fn stub_module<'py>(py: Python<'py>, name: &str, src: &str) -> Result<Bound<'py, PyModule>> {
    let module = PyModule::new(py, name).map_err(|e| py_err(name, e))?;
    let modules = py
        .import("sys")
        .and_then(|sys| sys.getattr("modules"))
        .map_err(|e| py_err("sys.modules", e))?;
    modules
        .set_item(name, &module)
        .map_err(|e| py_err(name, e))?;
    py.run(c_string(src)?.as_c_str(), Some(&module.dict()), None)
        .map_err(|e| py_err(name, e))?;
    Ok(module)
}

/// Starts Python (once per process), isolates `sys.path` and installs the `gremlin` package.
fn start_python(search_path: &[PathBuf]) -> Result<()> {
    static STARTED: Mutex<bool> = Mutex::new(false);
    let mut started = STARTED
        .try_lock()
        .map_err(|_| GremlinError::Gremlin("Python start-up already running".into()))?;
    if *started {
        return Ok(());
    }
    Python::initialize();
    Python::attach(|py| -> Result<()> {
        let host_path: Vec<String> = search_path
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let globals = PyDict::new(py);
        globals
            .set_item("host_path", host_path)
            .map_err(|e| py_err("host_path", e))?;
        py.run(c_string(ISOLATE_SRC)?.as_c_str(), Some(&globals), None)
            .map_err(|e| py_err("sys.path", e))?;

        let package = PyModule::new(py, "gremlin").map_err(|e| py_err("gremlin", e))?;
        package
            .setattr("__path__", PyList::empty(py))
            .map_err(|e| py_err("gremlin", e))?;
        py.import("sys")
            .and_then(|sys| sys.getattr("modules"))
            .and_then(|m| m.set_item("gremlin", &package))
            .map_err(|e| py_err("gremlin", e))?;
        let types = stub_module(py, "gremlin.types", TYPES_SRC)?;
        package
            .setattr("types", types)
            .map_err(|e| py_err("gremlin", e))?;
        let user_script = stub_module(py, "gremlin.user_script", USER_SCRIPT_SRC)?;
        package
            .setattr("user_script", user_script)
            .map_err(|e| py_err("gremlin", e))?;
        Ok(())
    })?;
    *started = true;
    Ok(())
}

/// One loaded user script and the callbacks it registered.
pub struct ScriptHost {
    module: Py<PyModule>,
    callbacks: Vec<Registered>,
}

impl ScriptHost {
    /// Loads and runs the script at `path`. Python starts on the first load with
    /// `search_path` after the standard library on `sys.path`; later calls ignore it.
    pub fn load(path: &Path, search_path: &[PathBuf]) -> Result<Self> {
        start_python(search_path)?;
        let source = std::fs::read_to_string(path)
            .map_err(|e| GremlinError::Gremlin(format!("{}: {e}", path.display())))?;
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let module_name = format!("gremlin_script_{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let file_name = path.to_string_lossy().into_owned();
        let context = file_name.as_str();

        Python::attach(|py| -> Result<Self> {
            let user_script = py
                .import("gremlin.user_script")
                .map_err(|e| py_err(context, e))?;
            let registry = Bound::new(
                py,
                Registry {
                    entries: Mutex::new(Vec::new()),
                },
            )
            .map_err(|e| py_err(context, e))?;
            user_script
                .setattr("_register", &registry)
                .map_err(|e| py_err(context, e))?;
            let loaded = PyModule::from_code(
                py,
                c_string(&source)?.as_c_str(),
                c_string(&file_name)?.as_c_str(),
                c_string(&module_name)?.as_c_str(),
            );
            // Like the Python loader: each load is a fresh module, kept out of sys.modules.
            let _ = py
                .import("sys")
                .and_then(|sys| sys.getattr("modules"))
                .and_then(|m| m.del_item(&module_name));
            let _ = user_script.setattr("_register", py.None());
            let module = loaded.map_err(|e| py_err(context, e))?;
            let callbacks = std::mem::take(
                &mut *registry
                    .get()
                    .entries
                    .try_lock()
                    .map_err(|_| GremlinError::Gremlin("script registry busy".into()))?,
            );
            log::info!(target: "system", "Script {context}: {} callback(s)", callbacks.len());
            Ok(Self {
                module: module.unbind(),
                callbacks,
            })
        })
    }

    /// The registered callbacks; the index is the `CallbackId`.
    pub fn callbacks(&self) -> Vec<CallbackInfo> {
        self.callbacks.iter().map(|r| r.info.clone()).collect()
    }

    /// Calls one callback with `event`, holding the GIL only for this call.
    pub fn call(&self, id: CallbackId, event: &ScriptEvent) -> Result<()> {
        let entry = self
            .callbacks
            .get(id)
            .ok_or_else(|| GremlinError::Gremlin(format!("no script callback {id}")))?;
        Python::attach(|py| -> PyResult<()> {
            let types = py.import("gremlin.types")?;
            let input_type = types
                .getattr("InputType")?
                .getattr(event.input_type.as_str())?;
            let kwargs = PyDict::new(py);
            kwargs.set_item("value", event.value)?;
            kwargs.set_item("is_pressed", event.is_pressed)?;
            let py_event = types.getattr("Event")?.call(
                (input_type, event.identifier, py.None(), event.mode.as_str()),
                Some(&kwargs),
            )?;
            entry.func.call1(py, (py_event,))?;
            Ok(())
        })
        .map_err(|e| py_err(&entry.info.variable, e))
    }

    /// `repr()` of a global of the script, for tests and diagnostics.
    pub fn global_repr(&self, name: &str) -> Result<String> {
        Python::attach(|py| -> PyResult<String> {
            Ok(self.module.bind(py).getattr(name)?.repr()?.to_string())
        })
        .map_err(|e| py_err(name, e))
    }

    /// Public names of a module of the host's `gremlin` package (`types`, `user_script`).
    pub fn gremlin_names(module: &str) -> Result<Vec<String>> {
        start_python(&[])?;
        Python::attach(|py| -> PyResult<Vec<String>> {
            let module = py.import(format!("gremlin.{module}"))?;
            let mut names: Vec<String> = module
                .dict()
                .keys()
                .iter()
                .map(|k| k.to_string())
                .filter(|k| !k.starts_with('_'))
                .collect();
            names.sort();
            Ok(names)
        })
        .map_err(|e| py_err(module, e))
    }

    /// The interpreter's `sys.path`, for tests.
    pub fn sys_path() -> Result<Vec<String>> {
        start_python(&[])?;
        Python::attach(|py| -> PyResult<Vec<String>> {
            py.import("sys")?.getattr("path")?.extract()
        })
        .map_err(|e| py_err("sys.path", e))
    }
}
