// SPDX-License-Identifier: GPL-3.0-only

//! The `gremlin_ui` Python extension module: the start-up guard, QML registration and the
//! helpers Python needs to use Rust QObjects. Pointers cross as integers
//! (`shiboken6.getCppPointer` in, `shiboken6.wrapInstance(ptr, QObject)` out).

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use crate::option_models::OptionBackend;
use crate::qt_guard::{self, PySideQt};
use crate::xbox_setup::PadBackend;

/// `(built, running, qtcore_path)` of the Qt this module is bound to.
#[pyfunction]
fn rust_qt() -> (String, String, String) {
    let qt = qt_guard::rust_qt();
    (qt.built, qt.running, qt.qtcore_path)
}

/// The start-up guard: raises `RuntimeError` unless PySide6 and this module run one Qt.
#[pyfunction]
fn check_qt(pyside_version: String, pyside_qtcore_path: String) -> PyResult<()> {
    let pyside = PySideQt {
        running: pyside_version,
        qtcore_path: pyside_qtcore_path,
    };
    qt_guard::check(&qt_guard::rust_qt(), &pyside)
        .map_err(|e| PyRuntimeError::new_err(e.to_string()))
}

/// Registers this crate's QML module (`Gremlin.Backend`) in Qt's global type registry.
#[pyfunction]
fn init_qml() {
    cxx_qt::init_crate!(gremlin_ui);
    cxx_qt::init_qml_module!("Gremlin.Backend");
}

/// The QML URI `init_qml` registers.
#[pyfunction]
fn qml_uri() -> &'static str {
    crate::QML_URI
}

/// A new parentless `WhatsNewModel` (01 S183); returns its `QObject*` address (the caller
/// owns it). `last_run` is "" on a first start.
#[pyfunction]
fn new_whats_new_model(current: &str, last_run: &str, notes_dir: &str) -> usize {
    crate::whats_new_model::new_address(current, last_run, notes_dir)
}

/// Installs the output module's side of Xbox Setup (06): `pad_count() -> int`,
/// `set_pad_count(n)`, `bindings_on_pads(pads: list[int]) -> list[str]`. Replaces an earlier
/// one.
#[pyfunction]
fn set_xbox_backend(pad_count: Py<PyAny>, set_pad_count: Py<PyAny>, bindings_on_pads: Py<PyAny>) {
    crate::xbox_setup::set_backend(std::sync::Arc::new(PyPadBackend {
        pad_count,
        set_pad_count,
        bindings_on_pads,
    }));
}

/// The Python signal hub's `xboxPadsChanged`: every live `XboxSetupModel` re-reads the
/// count.
#[pyfunction]
fn xbox_pads_changed() {
    crate::xbox_setup_model::pads_changed();
}

/// Installs the Python side of the Options window's small setting rows (01): one object with
/// the methods `ui_scale() -> int`, `set_ui_scale(n)`, `windows_scaling_active() -> bool`,
/// `windows_scale_disabled() -> bool`, `set_windows_scale_disabled(b)`,
/// `highlight_speed() -> str`, `set_highlight_speed(s)`, `log_level() -> str`,
/// `set_log_level(s)`. Replaces an earlier one.
#[pyfunction]
fn set_option_backend(backend: Py<PyAny>) {
    crate::option_models::set_backend(std::sync::Arc::new(PyOptionBackend { backend }));
}

/// Python changed an option elsewhere (History's Restore, the log level notifier): every
/// live option model re-reads its setting.
#[pyfunction]
fn options_changed() {
    crate::option_models_model::options_changed();
}

/// [`OptionBackend`] over one Python object. A raising method is logged and reads as the
/// setting's default (or does nothing for a write).
struct PyOptionBackend {
    backend: Py<PyAny>,
}

impl PyOptionBackend {
    /// Calls the no-argument method `name` and extracts its result, or logs and gives
    /// `default`.
    fn read<T>(
        &self,
        name: &str,
        default: T,
        extract: impl FnOnce(Python<'_>, Py<PyAny>) -> PyResult<T>,
    ) -> T {
        Python::attach(|py| {
            self.backend
                .call_method0(py, name)
                .and_then(|v| extract(py, v))
                .unwrap_or_else(|e| {
                    log::error!("Options: {name} failed: {e}");
                    default
                })
        })
    }

    fn write<A: for<'py> IntoPyObject<'py>>(&self, name: &str, value: A) {
        Python::attach(|py| {
            let result = self
                .backend
                .bind(py)
                .call_method1(name, (value,))
                .map(|_| ());
            if let Err(e) = result {
                log::error!("Options: {name} failed: {e}");
            }
        });
    }
}

impl OptionBackend for PyOptionBackend {
    fn ui_scale(&self) -> i32 {
        self.read("ui_scale", crate::option_models::SCALE_DEFAULT, |py, v| {
            v.extract(py)
        })
    }
    fn set_ui_scale(&self, value: i32) {
        self.write("set_ui_scale", value);
    }
    fn windows_scaling_active(&self) -> bool {
        self.read("windows_scaling_active", true, |py, v| v.extract(py))
    }
    fn windows_scale_disabled(&self) -> bool {
        self.read("windows_scale_disabled", false, |py, v| v.extract(py))
    }
    fn set_windows_scale_disabled(&self, value: bool) {
        self.write("set_windows_scale_disabled", value);
    }
    fn highlight_speed(&self) -> String {
        self.read(
            "highlight_speed",
            crate::option_models::SPEED_DEFAULT.to_string(),
            |py, v| v.extract(py),
        )
    }
    fn set_highlight_speed(&self, value: &str) {
        self.write("set_highlight_speed", value);
    }
    fn log_level(&self) -> String {
        self.read("log_level", String::new(), |py, v| v.extract(py))
    }
    fn set_log_level(&self, value: &str) {
        self.write("set_log_level", value);
    }
}

/// [`PadBackend`] over three Python callables. A raising callable is logged and reads as
/// "no change": count 1, no bindings, nothing applied.
struct PyPadBackend {
    pad_count: Py<PyAny>,
    set_pad_count: Py<PyAny>,
    bindings_on_pads: Py<PyAny>,
}

impl PadBackend for PyPadBackend {
    fn pad_count(&self) -> i32 {
        Python::attach(|py| {
            self.pad_count
                .call0(py)
                .and_then(|v| v.extract::<i32>(py))
                .unwrap_or_else(|e| {
                    log::error!("Xbox Setup: pad count failed: {e}");
                    1
                })
        })
    }

    fn set_pad_count(&self, n: i32) {
        Python::attach(|py| {
            if let Err(e) = self.set_pad_count.call1(py, (n,)) {
                log::error!("Xbox Setup: apply {n} failed: {e}");
            }
        });
    }

    fn bindings_on_pads(&self, pads: &[i32]) -> Vec<String> {
        Python::attach(|py| {
            self.bindings_on_pads
                .call1(py, (pads.to_vec(),))
                .and_then(|v| v.extract::<Vec<String>>(py))
                .unwrap_or_else(|e| {
                    log::error!("Xbox Setup: bindings check failed: {e}");
                    Vec::new()
                })
        })
    }
}

/// Every version with a notes file in `notes_dir`, newest first.
#[pyfunction]
fn available_versions(notes_dir: &str) -> Vec<String> {
    crate::whats_new::available_versions(std::path::Path::new(notes_dir))
}

/// Release notes `(version, body)` as the Update and What's New windows' HTML (01 S133);
/// "" when none has a What's new part.
#[pyfunction]
fn notes_html(entries: Vec<(String, String)>) -> String {
    crate::notes::notes_html(&entries)
}

/// `engine.rootContext().setContextProperty(name, object)`; false if `engine` is not a
/// `QQmlEngine`.
#[pyfunction]
fn set_context_property(engine: usize, name: &str, object: usize) -> bool {
    gremlin_ui_shim::set_context_property(engine, name, object)
}

#[pymodule]
fn gremlin_ui(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(rust_qt, m)?)?;
    m.add_function(wrap_pyfunction!(check_qt, m)?)?;
    m.add_function(wrap_pyfunction!(init_qml, m)?)?;
    m.add_function(wrap_pyfunction!(qml_uri, m)?)?;
    m.add_function(wrap_pyfunction!(new_whats_new_model, m)?)?;
    m.add_function(wrap_pyfunction!(set_xbox_backend, m)?)?;
    m.add_function(wrap_pyfunction!(xbox_pads_changed, m)?)?;
    m.add_function(wrap_pyfunction!(set_option_backend, m)?)?;
    m.add_function(wrap_pyfunction!(options_changed, m)?)?;
    m.add_function(wrap_pyfunction!(available_versions, m)?)?;
    m.add_function(wrap_pyfunction!(notes_html, m)?)?;
    m.add_function(wrap_pyfunction!(set_context_property, m)?)?;
    Ok(())
}
