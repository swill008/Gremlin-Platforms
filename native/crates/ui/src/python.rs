// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-8): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! The `gremlin_ui` Python extension module: the start-up guard, QML registration and the
//! helpers Python needs to use Rust QObjects. Pointers cross as integers
//! (`shiboken6.getCppPointer` in, `shiboken6.wrapInstance(ptr, QObject)` out).

use crate::update::{Cancelled, Progress, UpdateBackend};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use gremlin_core::modules::Curve;

use crate::auto_mapping_tool_window::{AutoMappingBackend, Kind as AutoMappingKind, RawRow}; // H18
use crate::calibration::{AxisInfo, CalibrationBackend, DeviceInfo, ModuleRow};
use crate::drivers_window::{BackendError, DriversBackend, LaunchError, Process as DriversProcess}; // H8
use crate::hidhide_window::{DillDevice, Game, HidHideBackend, Row, TesterRead}; // H9
use crate::history_window::{HistoryBackend, Item as HistoryItem}; // H12
use crate::input_viewer_window::{
    claimed::DeviceShape,
    live_state::{LiveDevice, StateEntry},
    DeviceRow, Kind as ViewerKind, MappedRow, ViewerBackend, ViewerRow,
}; // H17
use crate::option_models::OptionBackend;
use crate::options_window::{
    AutoLoad, DisplayGroup, EntryRole, GroupRow, Key, OptionsBackend as OptionsWindowBackend,
    Section, Value,
}; // H7
use crate::qt_guard::{self, PySideQt};
use crate::reset_devices::{Device, Entry as ResetEntry, ResetBackend};
use crate::xbox_device_window::{
    Device as XboxDevice, DriverStatus as XboxDriverStatus, InputKind as XboxInputKind,
    Item as XboxItem, XboxBackend as XboxPageBackend,
}; // H19
use crate::xbox_setup::PadBackend;
use gremlin_helper::drivers::VJoyDevice; // H8

/// Runs `f` with this thread truly holding the GIL; every backend call goes through it.
/// pyo3 counts its own attachments per thread, but PySide lets the GIL go inside its C++
/// calls (a signal emit, `QMetaObject.invokeMethod`, a QML expression) without telling
/// pyo3. So when a backend's Python code reaches another Rust model at once (a QML handler
/// on a Python signal calls its slot), that model runs with pyo3 "attached" and no GIL, and
/// calling Python then crashed (access violation, `test/unit/test_rust_backend_gil.py`;
/// also `test_device_library_rust_parity.py::
/// test_a_name_change_inside_another_models_call_refreshes_it_safely`).
/// There the GIL is taken back through CPython's own state API for the call.
#[allow(unsafe_code)] // three CPython GIL state calls, see SAFETY comments
pub(crate) fn with_gil<T>(f: impl for<'py> FnOnce(Python<'py>) -> T) -> T {
    Python::attach(|py| {
        // SAFETY: a read-only query of this thread's GIL state; the interpreter is running
        // (attach returned a token).
        if unsafe { pyo3::ffi::PyGILState_Check() } == 1 {
            return f(py);
        }
        // SAFETY: this thread has a Python thread state (PySide saved it when it let the GIL
        // go); PyGILState_Ensure takes the GIL for it and the matching PyGILState_Release
        // below runs on every path (a panic in `f` is caught first and resumed after).
        let state = unsafe { pyo3::ffi::PyGILState_Ensure() };
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(py)));
        // SAFETY: releases exactly the state taken above, on this thread.
        unsafe { pyo3::ffi::PyGILState_Release(state) };
        out.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// Starts `body` on a program thread (`gremlin_core::threads`) that Python sees as it saw
/// the thread Python's `threads.start(name, ...)` made: `gremlin.threads.running()` lists it
/// and `threads.shutdown()` waits for it (`threads.track`), and on it
/// `threading.current_thread().name` is `PREFIX + name`. The worker of a Rust model whose
/// Python model used `threads.start` goes through here.
pub(crate) fn start_tracked(
    name: &str,
    body: impl FnOnce() + Send + 'static,
) -> Result<(), String> {
    let work = with_gil(|py| {
        py.import("gremlin.threads")
            .and_then(|threads| threads.call_method1("track", (name,)))
            .map(Bound::unbind)
            .map_err(|e| log::error!("{name}: not listed in gremlin.threads: {}", e.value(py)))
            .ok()
    });
    let held = work.as_ref().map(|w| with_gil(|py| w.clone_ref(py)));
    let full = format!("{}{name}", gremlin_core::threads::PREFIX);
    let started = gremlin_core::threads::start(
        name,
        move || {
            // done() however the body ends (a panic too).
            let _listed = TrackedDone(work);
            // The thread keeps one Python thread state for the whole body (the GIL let go
            // meanwhile): Python's dummy thread for it, and so its name, last until the end.
            with_gil(|py| {
                let named = py
                    .import("threading")
                    .and_then(|t| t.call_method0("current_thread"))
                    .and_then(|t| t.setattr("name", &full));
                if let Err(e) = named {
                    log::error!("{full}: thread not named for Python: {}", e.value(py));
                }
                py.detach(body);
            });
        },
        None,
    );
    match started {
        Ok(_) => Ok(()),
        Err(e) => {
            drop(TrackedDone(held));
            Err(e.to_string())
        }
    }
}

/// `logging.getLogger("system").exception(text)` for a program thread that could not start,
/// as Python logged its `threads.start` failure: the message, then the exception as
/// `RuntimeError: <why>` (no Python frames: the failure happened in Rust).
pub(crate) fn log_start_failed(text: &str, why: &str) {
    with_gil(|py| {
        let logged = py
            .import("logging")
            .and_then(|logging| logging.call_method1("getLogger", ("system",)))
            .and_then(|logger| {
                let error = PyRuntimeError::new_err(why.to_owned());
                let kwargs = pyo3::types::PyDict::new(py);
                kwargs.set_item("exc_info", error.value(py))?;
                logger.call_method("error", (text,), Some(&kwargs))
            });
        if let Err(e) = logged {
            log::error!(target: "system", "{text}\nRuntimeError: {why}");
            e.print(py);
        }
    });
}

thread_local! {
    /// (type name, `str(exception)`) of the last exception a pack backend call caught on
    /// this thread, for [`log_exception`] to name the type as Python's traceback does.
    static LAST_RAISED: std::cell::RefCell<Option<(String, String)>> =
        const { std::cell::RefCell::new(None) };
}

/// `logging.getLogger("system").exception(text)` for an exception Python code raised and
/// Rust caught: the message, then the exception line `why` (`Type: message`, how a
/// traceback ends; no frames, the handler is Rust). Where Python is not there, the log
/// record goes out by target `system` with the same two lines.
// TEMP (TMP-651): removed at J3 (the pyext bridge goes with the hybrid)
#[allow(dead_code, reason = "hybrid only: no pyext caller is left (TMP-651)")]
pub(crate) fn log_exception(text: &str, why: &str) {
    // The exception's type, when `why` is the text of the last exception this thread
    // caught from a pack backend call (the backends hand over `str(exception)` only).
    let named = LAST_RAISED.with(|last| match &*last.borrow() {
        Some((kind, shown)) if shown == why => {
            if why.is_empty() {
                kind.clone()
            } else {
                format!("{kind}: {why}")
            }
        }
        _ => why.to_owned(),
    });
    let joined = format!(
        "{text}
{named}"
    );
    with_gil(|py| {
        let logged = py
            .import("logging")
            .and_then(|logging| logging.call_method1("getLogger", ("system",)))
            .and_then(|logger| logger.call_method1("error", (joined.as_str(),)));
        if let Err(e) = logged {
            log::error!(target: "system", "{joined}");
            e.print(py);
        }
    });
}

/// Calls `done()` on a `gremlin.threads.track` entry when dropped.
struct TrackedDone(Option<Py<PyAny>>);

impl Drop for TrackedDone {
    fn drop(&mut self) {
        if let Some(work) = self.0.take() {
            with_gil(|py| {
                if let Err(e) = work.bind(py).call_method0("done") {
                    log::error!("a tracked thread's done() raised: {}", e.value(py));
                }
            });
        }
    }
}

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

/// Installs the factory of the input listener's Python side (screen 25): `factory(address:
/// int) -> relay` per new `InputListenerModel`, the relay a child of the model
/// (`rust_install._ListenerRelay`). Replaces an earlier one.
#[pyfunction]
fn set_input_listener_backend(factory: Py<PyAny>) {
    crate::input_listener_python::set_factory(factory);
}

/// A new parentless `InputListenerModel` (screen 25); returns its `QObject*` address (the
/// caller owns it). Install the backend first.
#[pyfunction]
fn new_input_listener_model() -> usize {
    crate::input_listener_model::new_address()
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
        with_gil(|py| {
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
        with_gil(|py| {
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
        with_gil(|py| {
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
        with_gil(|py| {
            if let Err(e) = self.set_pad_count.call1(py, (n,)) {
                log::error!("Xbox Setup: apply {n} failed: {e}");
            }
        });
    }

    fn bindings_on_pads(&self, pads: &[i32]) -> Vec<String> {
        with_gil(|py| {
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

/// A new parentless `UpdateModel` (01 S115-S118), the context property `updater`; returns its
/// `QObject*` address (the caller owns it). Install the backend first.
#[pyfunction]
fn new_update_model() -> usize {
    crate::update_model::new_address()
}

/// Installs the Update window's Python side (see [`UpdateBackend`] for the methods, same
/// names): the settings, `fetch`, `download`, starting the installer and opening a page.
/// Replaces an earlier one.
#[pyfunction]
fn set_update_backend(backend: Py<PyAny>) {
    crate::update::set_backend(std::sync::Arc::new(PyUpdateBackend { backend }));
}

/// Starts the verified installer after the program shut down; false when none is to start.
#[pyfunction]
fn update_start_pending_install() -> bool {
    crate::update_model::start_pending_install()
}

/// Test isolation: forgets the verified installer and "install on exit" (process-wide state).
#[pyfunction]
fn update_reset_install() {
    crate::update::reset_install();
}

/// [`UpdateBackend`] over one Python object. A raising setting method is logged and reads as
/// its default (or does nothing for a write); `fetch` and `download` report their errors as
/// text.
struct PyUpdateBackend {
    backend: Py<PyAny>,
}

impl PyUpdateBackend {
    fn read<T>(&self, name: &str, default: T) -> T
    where
        for<'py> T: FromPyObject<'py, 'py>,
    {
        with_gil(|py| {
            self.backend
                .call_method0(py, name)
                .and_then(|v| v.extract::<T>(py).map_err(Into::into))
                .unwrap_or_else(|e| {
                    log::error!("Update: {name} failed: {e}");
                    default
                })
        })
    }

    fn write<A: for<'py> pyo3::call::PyCallArgs<'py>>(&self, name: &str, args: A) {
        with_gil(|py| {
            if let Err(e) = self.backend.bind(py).call_method1(name, args) {
                log::error!("Update: {name} failed: {e}");
            }
        });
    }
}

impl UpdateBackend for PyUpdateBackend {
    fn running_version(&self) -> String {
        self.read("running_version", String::new())
    }
    fn install_kind(&self) -> String {
        self.read("install_kind", "source".to_string())
    }
    fn updates_dir(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(self.read("updates_dir", String::new()))
    }
    fn offline(&self) -> bool {
        self.read("offline", true)
    }
    fn check_for_updates(&self) -> bool {
        self.read("check_for_updates", false)
    }
    fn feed_url(&self) -> String {
        self.read("feed_url", String::new())
    }
    fn skipped_version(&self) -> String {
        self.read("skipped_version", String::new())
    }
    fn set_skipped_version(&self, version: &str) {
        self.write("set_skipped_version", (version,));
    }
    fn last_run_version(&self) -> String {
        self.read("last_run_version", String::new())
    }
    fn set_last_run_version(&self, version: &str) {
        self.write("set_last_run_version", (version,));
    }
    fn pending(&self) -> (String, String) {
        self.read("pending", (String::new(), String::new()))
    }
    fn set_pending(&self, version: &str, setup: &str) {
        self.write("set_pending", (version, setup));
    }
    fn save_now(&self) {
        self.write("save_now", ());
    }
    fn fetch(&self, url: &str, timeout: std::time::Duration) -> Result<Vec<u8>, String> {
        with_gil(|py| {
            self.backend
                .call_method1(py, "fetch", (url, timeout.as_millis() as u64))
                .and_then(|v| v.extract::<Vec<u8>>(py))
                .map_err(|e| e.value(py).to_string())
        })
    }
    fn download(
        &self,
        url: &str,
        part: &std::path::Path,
        stall: std::time::Duration,
        progress: Progress,
        cancelled: Cancelled,
    ) -> gremlin_core::updater::TransferEnd {
        use gremlin_core::updater::TransferEnd;
        use pyo3::types::PyCFunction;
        with_gil(|py| {
            let on_progress = PyCFunction::new_closure(py, None, None, move |args, _| {
                if let Ok(n) = args.get_item(0).and_then(|n| n.extract::<u64>()) {
                    progress(n);
                }
            });
            let is_cancelled = PyCFunction::new_closure(py, None, None, move |_, _| cancelled());
            let result = match (on_progress, is_cancelled) {
                (Ok(on_progress), Ok(is_cancelled)) => self
                    .backend
                    .call_method1(
                        py,
                        "download",
                        (
                            url,
                            part.to_string_lossy().into_owned(),
                            stall.as_millis() as u64,
                            on_progress,
                            is_cancelled,
                        ),
                    )
                    .and_then(|v| v.extract::<(String, String)>(py)),
                (Err(e), _) | (_, Err(e)) => Err(e),
            };
            match result {
                Ok((kind, text)) => match kind.as_str() {
                    "finished" => TransferEnd::Finished,
                    "cancelled" => TransferEnd::Cancelled,
                    "write" => TransferEnd::WriteError(text),
                    _ => TransferEnd::NetworkError(text),
                },
                Err(e) => TransferEnd::NetworkError(e.value(py).to_string()),
            }
        })
    }
    fn start_detached(
        &self,
        program: &std::path::Path,
        args: &[String],
        cwd: &std::path::Path,
    ) -> bool {
        with_gil(|py| {
            self.backend
                .call_method1(
                    py,
                    "start_detached",
                    (
                        program.to_string_lossy().into_owned(),
                        args.to_vec(),
                        cwd.to_string_lossy().into_owned(),
                    ),
                )
                .and_then(|v| v.extract::<bool>(py))
                .unwrap_or_else(|e| {
                    log::error!("Update: start_detached failed: {e}");
                    false
                })
        })
    }
    fn open_url(&self, url: &str) {
        self.write("open_url", (url,));
    }
}

// ---- H5: Calibration window (kept apart from the other screens' blocks) ----------------------

/// Installs the module files' side of the Calibration window (03): one object with the
/// methods `modules() -> list[(name, slug, key, guid, path, rebind)]`,
/// `device_id_key(name, guid) -> str`, `open(slug) -> None | (guid, [(axis_id, label)])`,
/// `claimed_axes(slug) -> None | list[int]`, `saved_curve(slug, guid, axis_id) ->
/// (low, center_low, center_high, high, with_center)`, `write_axes(slug, [(axis_id, low,
/// center_low, center_high, high, with_center)]) -> bool`, `reload_calibration(guid,
/// axis_id)`, `module_file_path(slug) -> str` and `log(message)`. Replaces an earlier one.
#[pyfunction]
fn set_calibration_backend(backend: Py<PyAny>) {
    crate::calibration::set_backend(std::sync::Arc::new(PyCalibrationBackend { backend }));
}

/// Python's `joystick_event` for an axis (not a program-made one): every live
/// `AxisCalibration` of that stick shows the value and, while capturing, the new limits.
#[pyfunction]
fn calibration_axis_event(device_guid: &str, axis_id: u32, raw: i64) {
    crate::axis_calibration_model::axis_event(device_guid, axis_id, raw);
}

/// Python's `device_change_event`: the stick lists list again, and an `AxisCalibration`
/// that asked for an unplugged stick reads it.
#[pyfunction]
fn calibration_devices_changed() {
    crate::module_calibration_model::devices_changed();
    crate::axis_calibration_model::devices_changed();
}

/// [`CalibrationBackend`] over one Python object. A raising method is logged and reads as
/// "nothing there" (no sticks, no stick, the default curve, a failed write).
struct PyCalibrationBackend {
    backend: Py<PyAny>,
}

type CurveTuple = (i64, i64, i64, i64, bool);

fn curve_of((low, center_low, center_high, high, with_center): CurveTuple) -> Curve {
    Curve {
        low,
        center_low,
        center_high,
        high,
        with_center,
    }
}

impl PyCalibrationBackend {
    /// Calls `name(args)` and extracts the result, or logs and gives `default`.
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    log::error!("Calibration: {name} failed: {e}");
                    default
                })
        })
    }
}

impl CalibrationBackend for PyCalibrationBackend {
    fn modules(&self) -> Vec<ModuleRow> {
        self.call("modules", (), Vec::new(), |v| {
            let rows: Vec<(String, String, String, String, String, bool)> = v.extract()?;
            Ok(rows
                .into_iter()
                .map(|(name, slug, key, guid, path, rebind)| ModuleRow {
                    name,
                    slug,
                    key,
                    guid,
                    path,
                    rebind,
                })
                .collect())
        })
    }

    fn device_id_key(&self, name: &str, guid: &str) -> String {
        self.call("device_id_key", (name, guid), String::new(), |v| {
            v.extract()
        })
    }

    fn open(&self, slug: &str) -> Option<DeviceInfo> {
        self.call("open", (slug,), None, |v| {
            let found: Option<(String, Vec<(u32, String)>)> = v.extract()?;
            Ok(found.map(|(guid, axes)| DeviceInfo {
                guid,
                axes: axes
                    .into_iter()
                    .map(|(axis_id, label)| AxisInfo { axis_id, label })
                    .collect(),
            }))
        })
    }

    fn claimed_axes(&self, slug: &str) -> Option<Vec<u32>> {
        self.call("claimed_axes", (slug,), None, |v| v.extract())
    }

    fn saved_curve(&self, slug: &str, guid: &str, axis_id: u32) -> Curve {
        self.call(
            "saved_curve",
            (slug, guid, axis_id),
            Curve::default(),
            |v| v.extract::<CurveTuple>().map(curve_of),
        )
    }

    fn write_axes(&self, slug: &str, axes: &[(u32, Curve)]) -> bool {
        let axes: Vec<(u32, i64, i64, i64, i64, bool)> = axes
            .iter()
            .map(|(id, c)| {
                (
                    *id,
                    c.low,
                    c.center_low,
                    c.center_high,
                    c.high,
                    c.with_center,
                )
            })
            .collect();
        self.call("write_axes", (slug, axes), false, |v| v.extract())
    }

    fn reload_calibration(&self, guid: &str, axis_id: u32) {
        self.call("reload_calibration", (guid, axis_id), (), |_| Ok(()));
    }

    fn module_file_path(&self, slug: &str) -> String {
        self.call("module_file_path", (slug,), String::new(), |v| v.extract())
    }

    fn log(&self, message: &str) {
        self.call("log", (message,), (), |_| Ok(()));
    }
}

// ---- H6: Reset Devices window (kept apart from the other screens' blocks) --------------------

/// Installs the device work behind the Reset Devices window (02): one object with the methods
/// `list_devices(hidden: list[str], names: dict[str, str]) -> list[(usb_id, hid_ids, name,
/// windows_name, vid, pid, hidden, in_profile)]`, `running_games(games: list[str]) ->
/// list[str]`, `reset(devices: list[same tuple]) -> list[(usb_id, text, outcome,
/// back_after | None)]` and `report_back(device: same tuple)`. Replaces an earlier one.
#[pyfunction]
fn set_reset_devices_backend(backend: Py<PyAny>) {
    crate::reset_devices::set_backend(std::sync::Arc::new(PyResetBackend { backend }));
}

/// Python's `device_change_event`: every open Reset Devices window lists the devices again.
#[pyfunction]
fn reset_devices_changed() {
    crate::reset_devices_model::devices_changed();
}

/// [`ResetBackend`] over one Python object. A raising `list_devices` or `running_games` is
/// logged and reads as "not readable"; a raising `reset` is the failure text of every
/// device.
struct PyResetBackend {
    backend: Py<PyAny>,
}

type DeviceTuple = (String, Vec<String>, String, String, u32, u32, bool, bool);

fn device_tuple(d: &Device) -> DeviceTuple {
    (
        d.usb_id.clone(),
        d.hid_ids.clone(),
        d.name.clone(),
        d.windows_name.clone(),
        d.vid,
        d.pid,
        d.hidden,
        d.in_profile,
    )
}

fn device_of(
    (usb_id, hid_ids, name, windows_name, vid, pid, hidden, in_profile): DeviceTuple,
) -> Device {
    Device {
        usb_id,
        hid_ids,
        name,
        windows_name,
        vid,
        pid,
        hidden,
        in_profile,
    }
}

impl ResetBackend for PyResetBackend {
    fn list_devices(
        &self,
        hidden: &[String],
        names: &std::collections::HashMap<String, String>,
    ) -> Option<Vec<Device>> {
        with_gil(|py| {
            self.backend
                .call_method1(py, "list_devices", (hidden.to_vec(), names.clone()))
                .and_then(|v| v.extract::<Vec<DeviceTuple>>(py))
                .map(|rows| rows.into_iter().map(device_of).collect())
                .map_err(|e| log::error!("Reset Devices: device list failed: {e}"))
                .ok()
        })
    }

    fn running_games(&self, games: &[String]) -> Option<Vec<String>> {
        with_gil(|py| {
            self.backend
                .call_method1(py, "running_games", (games.to_vec(),))
                .and_then(|v| v.extract::<Vec<String>>(py))
                .map_err(|e| log::error!("Reset Devices: running games not read: {e}"))
                .ok()
        })
    }

    fn reset(&self, devices: &[Device]) -> Result<Vec<ResetEntry>, String> {
        with_gil(|py| {
            let sent: Vec<DeviceTuple> = devices.iter().map(device_tuple).collect();
            self.backend
                .call_method1(py, "reset", (sent,))
                .and_then(|v| v.extract::<Vec<(String, String, String, Option<f64>)>>(py))
                .map(|rows| {
                    rows.into_iter()
                        .map(|(usb_id, text, outcome, back_after)| ResetEntry {
                            usb_id,
                            text,
                            outcome,
                            back_after,
                        })
                        .collect()
                })
                .map_err(|e| e.value(py).to_string())
        })
    }

    fn report_back(&self, device: &Device) {
        with_gil(|py| {
            if let Err(e) = self
                .backend
                .call_method1(py, "report_back", (device_tuple(device),))
            {
                log::error!("Reset Devices: not logged: {e}");
            }
        });
    }
}

// ---- H7: Options window list models (kept apart from the other screens' blocks) --------------

/// Installs the Python side of the Options window's list models (01): one object with the
/// methods `sections() -> list[(title, groups | None)]`, `group_rows(section, groups) ->
/// list[(heading, keys | None, stored)]`, `entry_keys(section, group, keys) -> list[key]`,
/// `entry_value(key, role) -> object`, `entry_description(key) -> str`, `full_title(key) ->
/// str`, `search_text(text) -> str`, `set_entry(key, value) -> bool`, `depends_on(key,
/// changed) -> bool`, `action_priorities() -> list[(name, shown)]`,
/// `set_action_priorities(rows)`, `auto_loading() -> list[(profile, executable, enabled)]`,
/// `set_auto_loading(rows)`, `voices() -> list[str]`, `saved_voice() -> str`,
/// `set_voice(name)` and `processes() -> list[str]`; a key is `(section, group, name)`.
/// Replaces an earlier one.
#[pyfunction]
fn set_options_window_backend(backend: Py<PyAny>) {
    crate::options_window::set_backend(std::sync::Arc::new(PyOptionsWindowBackend { backend }));
}

/// A new parentless `ConfigSectionModel`; its `QObject*` address (the caller owns it).
#[pyfunction]
fn new_config_section_model() -> usize {
    crate::options_window_model::new_section_address()
}

/// A new parentless `ConfigGroupModel` for `section`; `groups` are display groups
/// `(title, keys)`, or `None` for the stored groups of the section.
#[pyfunction]
#[pyo3(signature = (section, groups=None))]
fn new_config_group_model(section: &str, groups: Option<Vec<(String, Vec<Key>)>>) -> usize {
    let groups = groups.map(|g| {
        g.into_iter()
            .map(|(title, keys)| DisplayGroup { title, keys })
            .collect()
    });
    crate::options_window_model::new_group_address(section, groups)
}

/// A new parentless `ConfigEntryModel` for a group; `keys` are exactly the settings to
/// list, or `None` for every stored setting of the group.
#[pyfunction]
#[pyo3(signature = (section, group, keys=None))]
fn new_config_entry_model(section: &str, group: &str, keys: Option<Vec<Key>>) -> usize {
    crate::options_window_model::new_entry_address(section, group, keys)
}

/// A new parentless `ActionSequenceOrdering`.
#[pyfunction]
fn new_action_sequence_ordering() -> usize {
    crate::options_window_model::new_ordering_address()
}

/// A new parentless `ProfileAutoLoadingModel`.
#[pyfunction]
fn new_profile_auto_loading_model() -> usize {
    crate::options_window_model::new_auto_loading_address()
}

/// A new parentless `TTSVoiceSelectionModel`.
#[pyfunction]
fn new_tts_voice_selection_model() -> usize {
    crate::options_window_model::new_voice_address()
}

/// A new parentless `ProcessListModel`.
#[pyfunction]
fn new_process_list_model() -> usize {
    crate::options_window_model::new_process_list_address()
}

/// A Python value as the models carry it (what PySide6 made a QVariant of).
fn value_of_py(obj: &Bound<'_, PyAny>) -> Value {
    use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
    if obj.is_none() {
        Value::None
    } else if let Ok(b) = obj.cast::<PyBool>() {
        Value::Bool(b.is_true())
    } else if obj.cast::<PyInt>().is_ok() {
        obj.extract::<i64>()
            .map_or_else(|_| Value::Text(obj.to_string()), Value::Int)
    } else if obj.cast::<PyFloat>().is_ok() {
        obj.extract::<f64>().map_or(Value::None, Value::Float)
    } else if let Ok(t) = obj.cast::<PyString>() {
        Value::Text(t.to_string())
    } else if let Ok(d) = obj.cast::<PyDict>() {
        Value::Map(
            d.iter()
                .map(|(k, v)| (k.to_string(), value_of_py(&v)))
                .collect(),
        )
    } else if obj.cast::<PyList>().is_ok() || obj.cast::<PyTuple>().is_ok() {
        Value::List(
            obj.try_iter()
                .map(|it| it.flatten().map(|v| value_of_py(&v)).collect())
                .unwrap_or_default(),
        )
    } else {
        Value::Text(obj.to_string())
    }
}

/// A model value as a Python object (a setting the user changed).
fn py_of_value(py: Python<'_>, value: &Value) -> PyResult<Py<PyAny>> {
    use pyo3::types::PyBool;
    Ok(match value {
        Value::None => py.None(),
        Value::Bool(b) => PyBool::new(py, *b).to_owned().into_any().unbind(),
        Value::Int(n) => n.into_pyobject(py)?.into_any().unbind(),
        Value::Float(f) => f.into_pyobject(py)?.into_any().unbind(),
        Value::Text(t) => t.into_pyobject(py)?.into_any().unbind(),
        Value::List(items) => {
            let items = items
                .iter()
                .map(|v| py_of_value(py, v))
                .collect::<PyResult<Vec<_>>>()?;
            items.into_pyobject(py)?.into_any().unbind()
        }
        Value::Map(pairs) => {
            let dict = pyo3::types::PyDict::new(py);
            for (key, item) in pairs {
                dict.set_item(key, py_of_value(py, item)?)?;
            }
            dict.into_any().unbind()
        }
    })
}

/// [`OptionsBackend`] over one Python object. A raising method is logged and reads as
/// "nothing there" (no sections, no value, no voices) or does nothing for a write.
struct PyOptionsWindowBackend {
    backend: Py<PyAny>,
}

type PyGroups = Vec<(String, Vec<Key>)>;

fn display_groups(groups: PyGroups) -> Vec<DisplayGroup> {
    groups
        .into_iter()
        .map(|(title, keys)| DisplayGroup { title, keys })
        .collect()
}

impl PyOptionsWindowBackend {
    /// Calls `name(args)` and extracts the result, or logs and gives `default`.
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    log::error!("Options: {name} failed: {e}");
                    default
                })
        })
    }
}

impl OptionsWindowBackend for PyOptionsWindowBackend {
    fn sections(&self) -> Vec<Section> {
        self.call("sections", (), Vec::new(), |v| {
            let rows: Vec<(String, Option<PyGroups>)> = v.extract()?;
            Ok(rows
                .into_iter()
                .map(|(title, groups)| Section {
                    title,
                    groups: groups.map(display_groups),
                })
                .collect())
        })
    }

    fn group_rows(&self, section: &str, groups: Option<&[DisplayGroup]>) -> Vec<GroupRow> {
        let groups: Option<PyGroups> = groups.map(|g| {
            g.iter()
                .map(|d| (d.title.clone(), d.keys.clone()))
                .collect()
        });
        self.call("group_rows", (section, groups), Vec::new(), |v| {
            let rows: Vec<(String, Option<Vec<Key>>, String)> = v.extract()?;
            Ok(rows
                .into_iter()
                .map(|(heading, keys, stored)| GroupRow {
                    heading,
                    keys,
                    stored,
                })
                .collect())
        })
    }

    fn entry_keys(&self, section: &str, group: &str, keys: Option<&[Key]>) -> Vec<Key> {
        self.call(
            "entry_keys",
            (section, group, keys.map(<[Key]>::to_vec)),
            Vec::new(),
            |v| v.extract(),
        )
    }

    fn entry_value(&self, key: &Key, role: EntryRole) -> Value {
        self.call(
            "entry_value",
            (key.clone(), role.name()),
            Value::None,
            |v| Ok(value_of_py(&v)),
        )
    }

    fn entry_description(&self, key: &Key) -> String {
        self.call("entry_description", (key.clone(),), String::new(), |v| {
            v.extract()
        })
    }

    fn full_title(&self, key: &Key) -> String {
        self.call("full_title", (key.clone(),), String::new(), |v| v.extract())
    }

    fn search_text(&self, text: &str) -> String {
        self.call("search_text", (text,), String::new(), |v| v.extract())
    }

    fn set_entry(&self, key: &Key, value: Value) -> Option<bool> {
        with_gil(|py| {
            let value = py_of_value(py, &value).ok()?;
            self.call("set_entry", (key.clone(), value), None, |v| {
                v.is_truthy().map(Some)
            })
        })
    }

    fn change_entry(
        &self,
        key: &Key,
        value: Value,
    ) -> Result<bool, gremlin_core::error::GremlinError> {
        // The hybrid's backend has the one `set_entry`; the control API reads the error it
        // raises (the Rust owner splits the two).
        with_gil(|py| {
            let value = py_of_value(py, &value)
                // UNLOGGED: wraps the PyErr; a GremlinError raised in Python logged itself when made there.
                .map_err(|e| {
                    gremlin_core::error::GremlinError::Gremlin(
                        gremlin_core::error::ErrorText::unlogged(e.to_string()),
                    )
                })?;
            self.backend
                .bind(py)
                .call_method1("set_entry", (key.clone(), value))
                .and_then(|v| v.is_truthy())
                // UNLOGGED: wraps the PyErr; a GremlinError raised in Python logged itself when made there.
                .map_err(|e| {
                    gremlin_core::error::GremlinError::Gremlin(
                        gremlin_core::error::ErrorText::unlogged(e.to_string()),
                    )
                })
        })
    }

    fn depends_on(&self, key: &Key, changed: &Key) -> bool {
        self.call("depends_on", (key.clone(), changed.clone()), false, |v| {
            v.extract()
        })
    }

    fn action_priorities(&self) -> Vec<(String, bool)> {
        self.call("action_priorities", (), Vec::new(), |v| v.extract())
    }

    fn set_action_priorities(&self, rows: &[(String, bool)]) {
        self.call("set_action_priorities", (rows.to_vec(),), (), |_| Ok(()));
    }

    fn auto_loading(&self) -> Vec<AutoLoad> {
        self.call("auto_loading", (), Vec::new(), |v| v.extract())
    }

    fn set_auto_loading(&self, rows: &[AutoLoad]) {
        self.call("set_auto_loading", (rows.to_vec(),), (), |_| Ok(()));
    }

    fn voices(&self) -> Vec<String> {
        self.call("voices", (), Vec::new(), |v| v.extract())
    }

    fn saved_voice(&self) -> String {
        self.call("saved_voice", (), String::new(), |v| v.extract())
    }

    fn set_voice(&self, name: &str) {
        self.call("set_voice", (name,), (), |_| Ok(()));
    }

    fn processes(&self) -> Vec<String> {
        self.call("processes", (), Vec::new(), |v| v.extract())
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

// ---- H8: Tools > Drivers (kept apart from the other screens' blocks) -------------------------

/// Installs the Python side of the Drivers window (06 S185): one object with the methods
/// `installed_versions() -> list[(key, installed version or "")]`, `app_dir() -> str | None`,
/// `temp_dir() -> str`, `lost_path() -> str`, `vjoy_devices() -> list[(id, axes, buttons,
/// hats)]` (raises when vJoyConfig cannot be read), `busy_ids() -> list[int]`,
/// `launch(file, params) -> process` (raises `Refused` when the administrator prompt is
/// declined; the process has `running()` and `close()`) and `restart()`. Replaces an
/// earlier one.
#[pyfunction]
fn set_drivers_backend(backend: Py<PyAny>) {
    crate::drivers_window::set_backend(std::sync::Arc::new(PyDriversBackend { backend }));
}

/// Test hook: the Drivers window's poll interval in ms and whether its vJoyConfig reads run
/// on the Qt thread (the Python model's `poll_ms` and `background` arguments).
#[pyfunction]
fn set_drivers_test_hooks(poll_ms: u64, inline_reads: bool) {
    crate::drivers_window::set_test_hooks(poll_ms, inline_reads);
}

/// The installed version of a driver ("vjoy", "vigembus", "hidhide"; "" when it is not
/// installed), read from the registry by the helper's own rule (`gremlin_helper::drivers`).
#[pyfunction]
fn driver_installed_version(key: &str) -> String {
    gremlin_helper::drivers::installed_version(
        key,
        &gremlin_helper::drivers::WindowsRegistry,
        &gremlin_helper::drivers::vigembus_sys_path(),
    )
}

/// `test.set_driver` (13 S47, test mode only): the state the Rust driver checks read for
/// `key` ("vjoy", "vigembus", "hidhide"): "installed", "missing" or "old".
#[pyfunction]
fn driver_set_test_state(key: &str, state: &str) -> bool {
    use gremlin_core::test_drivers;
    let key = match key {
        "vjoy" => "vjoy",
        "vigembus" => "vigembus",
        "hidhide" => "hidhide",
        _ => return false,
    };
    match test_drivers::State::parse(state) {
        Some(s) => {
            test_drivers::set(key, s);
            true
        }
        None => false,
    }
}

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
pub(crate) fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

/// [`DriversBackend`] over one Python object. A raising call carries `str(exc)`; the window
/// decides, call by call, what the Python model did with it.
struct PyDriversBackend {
    backend: Py<PyAny>,
}

impl PyDriversBackend {
    fn try_call<T>(
        &self,
        name: &str,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> Result<T, BackendError> {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method0(name)
                .and_then(extract)
                .map_err(|e| {
                    let text = e.value(py).to_string();
                    if is_guard(py, &e) {
                        BackendError::guard(text)
                    } else {
                        BackendError::new(text)
                    }
                })
        })
    }

    /// The calls the Python model did not guard: a failure is logged and the default used.
    fn call<T>(
        &self,
        name: &str,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        self.try_call(name, extract).unwrap_or_else(|e| {
            if e.guard {
                panic!("{}", e.text);
            }
            log::error!("Drivers: {name} raised: {}", e.text);
            default
        })
    }
}

/// The started helper: the Python object `launch` returned.
struct PyProcess {
    process: Py<PyAny>,
}

impl DriversProcess for PyProcess {
    fn running(&mut self) -> bool {
        with_gil(|py| {
            let process = self.process.bind(py);
            if !process.hasattr("running").unwrap_or(false) {
                return true;
            }
            process
                .call_method0("running")
                .and_then(|v| v.extract::<bool>())
                .unwrap_or_else(|e| {
                    log::warn!("Drivers: running() failed: {e}");
                    true
                })
        })
    }

    fn close(&mut self) {
        with_gil(|py| {
            let process = self.process.bind(py);
            if process.hasattr("close").unwrap_or(false) {
                let _ = process.call_method0("close");
            }
        });
    }
}

impl DriversBackend for PyDriversBackend {
    fn installed_versions(&self) -> Result<Vec<(String, String)>, BackendError> {
        self.try_call("installed_versions", |v| v.extract())
    }

    fn app_dir(&self) -> Option<std::path::PathBuf> {
        self.call("app_dir", None, |v| {
            v.extract::<Option<String>>()
                .map(|p| p.map(std::path::PathBuf::from))
        })
    }

    fn temp_dir(&self) -> std::path::PathBuf {
        self.call("temp_dir", std::env::temp_dir(), |v| {
            v.extract::<String>().map(std::path::PathBuf::from)
        })
    }

    fn lost_path(&self) -> std::path::PathBuf {
        self.call("lost_path", std::path::PathBuf::new(), |v| {
            v.extract::<String>().map(std::path::PathBuf::from)
        })
    }

    fn vjoy_devices(&self) -> Result<Vec<VJoyDevice>, BackendError> {
        self.try_call("vjoy_devices", |v| {
            v.extract::<Vec<(i64, Vec<String>, i64, i64)>>()
                .map(|rows| {
                    rows.into_iter()
                        .map(|(id, axes, buttons, hats)| VJoyDevice::new(id, &axes, buttons, hats))
                        .collect()
                })
        })
    }

    fn busy_ids(&self) -> Result<Vec<i64>, BackendError> {
        self.try_call("busy_ids", |v| v.extract())
    }

    fn launch(&self, file: &str, params: &str) -> Result<Box<dyn DriversProcess>, LaunchError> {
        with_gil(
            |py| match self.backend.bind(py).call_method1("launch", (file, params)) {
                Ok(process) => Ok(Box::new(PyProcess {
                    process: process.unbind(),
                }) as Box<dyn DriversProcess>),
                Err(e) => {
                    let text = e.value(py).to_string();
                    if e.get_type(py).name().is_ok_and(|n| n == "Refused") {
                        Err(LaunchError::Refused)
                    } else if is_guard(py, &e) {
                        Err(LaunchError::Guard(text))
                    } else {
                        Err(LaunchError::Failed(text))
                    }
                }
            },
        )
    }

    fn restart(&self) -> Result<(), BackendError> {
        self.try_call("restart", |_| Ok(()))
    }
}

// ---- H9: Tools > Device Setup > HidHide (kept apart from the other screens' blocks) ----------

/// Installs the Python side of the HidHide window (02): one object whose methods are the
/// `HidHideBackend` trait's, one Python call each (see `HidHideBackend` in
/// `hidhide_window.rs` and `_HidHideBackend` in `gremlin/ui/rust_install.py`). Replaces an
/// earlier one.
#[pyfunction]
fn set_hidhide_backend(backend: Py<PyAny>) {
    crate::hidhide_window::set_backend(std::sync::Arc::new(PyHidHideBackend { backend }));
}

/// Python's `device_change_event`: every HidHide window lists the devices again.
#[pyfunction]
fn hidhide_devices_changed() {
    crate::hidhide_model::devices_changed();
}

/// The Input Tester's result watcher fired: the HidHide windows that watch it read it again.
#[pyfunction]
fn hidhide_result_changed() {
    crate::hidhide_model::result_changed();
}

/// [`HidHideBackend`] over one Python object. A raising method is logged and reads as
/// "nothing there" (the Python methods keep Python's own `try/except` and log lines).
struct PyHidHideBackend {
    backend: Py<PyAny>,
}

fn py_dict<'py>(py: Python<'py>, row: &Row) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
    let dict = pyo3::types::PyDict::new(py);
    for (key, value) in row {
        dict.set_item(key, py_of_value(py, value)?)?;
    }
    Ok(dict)
}

fn games_args(games: &[Game]) -> Vec<(String, String)> {
    games
        .iter()
        .map(|g| (g.name.clone(), g.path.clone()))
        .collect()
}

fn games_of(rows: Vec<(String, String)>) -> Vec<Game> {
    rows.into_iter()
        .map(|(name, path)| Game { name, path })
        .collect()
}

impl PyHidHideBackend {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    log::warn!("HidHide: {name} failed: {e}");
                    default
                })
        })
    }

    fn flag(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> bool {
        self.call(name, args, false, |v| v.extract())
    }

    fn text(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> String {
        self.call(name, args, String::new(), |v| v.extract())
    }

    fn run(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) {
        self.call(name, args, (), |_| Ok(()));
    }

    fn rows_call(&self, name: &str, rows: &[Row]) -> Py<PyAny> {
        with_gil(|py| {
            let list: PyResult<Vec<Bound<'_, pyo3::types::PyDict>>> =
                rows.iter().map(|r| py_dict(py, r)).collect();
            match list {
                Ok(list) => self
                    .backend
                    .bind(py)
                    .call_method1(name, (list,))
                    .map(Bound::unbind)
                    .unwrap_or_else(|e| {
                        log::warn!("HidHide: {name} failed: {e}");
                        py.None()
                    }),
                Err(e) => {
                    log::warn!("HidHide: {name}: rows not converted: {e}");
                    py.None()
                }
            }
        })
    }
}

type DillTuple = (String, bool, Option<i64>, Option<i64>, Option<i64>, String);

impl HidHideBackend for PyHidHideBackend {
    fn clear_settings_error(&self) {
        self.run("clear_settings_error", ());
    }
    fn ensure_options(&self) {
        self.run("ensure_options", ());
    }
    fn settings_error(&self) -> String {
        self.text("settings_error", ())
    }
    fn saved_gaming_only(&self) -> bool {
        self.flag("saved_gaming_only", ())
    }
    fn save_gaming_only(&self, on: bool) {
        self.run("save_gaming_only", (on,));
    }
    fn saved_cloak(&self) -> Option<bool> {
        self.call("saved_cloak", (), None, |v| v.extract())
    }
    fn save_cloak(&self, on: bool) {
        self.run("save_cloak", (on,));
    }
    fn saved_block_list(&self) -> Option<bool> {
        self.call("saved_block_list", (), None, |v| v.extract())
    }
    fn save_list_mode(&self, block: bool) {
        self.run("save_list_mode", (block,));
    }
    fn saved_hidden(&self) -> Option<Vec<String>> {
        self.call("saved_hidden", (), None, |v| v.extract())
    }
    fn save_hidden(&self, ids: &[String]) {
        self.run("save_hidden", (ids.to_vec(),));
    }
    fn hidhide_managed(&self) -> bool {
        self.flag("hidhide_managed", ())
    }
    fn mark_managed(&self) {
        self.run("mark_managed", ());
    }
    fn clear_managed(&self) {
        self.run("clear_managed", ());
    }
    fn start_enabled(&self) -> bool {
        self.flag("start_enabled", ())
    }
    fn save_start(&self, on: bool) {
        self.run("save_start", (on,));
    }
    fn apply_saved_list(&self) {
        self.run("apply_saved_list", ());
    }
    fn tell_link_hidhide_changed(&self, what: &str) {
        self.run("tell_link_hidhide_changed", (what,));
    }
    fn load_games(&self) -> Vec<Game> {
        self.call("load_games", (), Vec::new(), |v| {
            v.extract::<Vec<(String, String)>>().map(games_of)
        })
    }
    fn save_games(&self, games: &[Game]) {
        self.run("save_games", (games_args(games),));
    }
    fn load_photos(&self) -> Vec<(String, String)> {
        self.call("load_photos", (), Vec::new(), |v| v.extract())
    }
    fn save_photos(&self, photos: &[(String, String)]) {
        self.run("save_photos", (photos.to_vec(),));
    }
    fn load_links(&self) -> Vec<(String, String)> {
        self.call("load_links", (), Vec::new(), |v| v.extract())
    }
    fn save_links(&self, links: &[(String, String)]) {
        self.run("save_links", (links.to_vec(),));
    }
    fn card_photo(&self, stored: &str) -> Option<String> {
        self.call("card_photo", (stored,), None, |v| v.extract())
    }
    fn forget_unlisted_photos(&self, rows: &[Row]) {
        self.rows_call("forget_unlisted_photos", rows);
    }
    fn driver_present(&self) -> bool {
        self.flag("driver_present", ())
    }
    fn access_denied(&self) -> bool {
        self.flag("access_denied", ())
    }
    fn get_active(&self) -> bool {
        self.flag("get_active", ())
    }
    fn driver_version(&self) -> String {
        self.text("driver_version", ())
    }
    fn get_blacklist(&self) -> Vec<String> {
        self.call("get_blacklist", (), Vec::new(), |v| v.extract())
    }
    fn set_active(&self, on: bool) -> bool {
        self.flag("set_active", (on,))
    }
    fn set_inverse(&self, on: bool) -> bool {
        self.flag("set_inverse", (on,))
    }
    fn set_blacklist(&self, ids: &[String]) -> bool {
        self.flag("set_blacklist", (ids.to_vec(),))
    }
    fn last_error(&self) -> String {
        self.text("last_error", ())
    }
    fn list_hid_devices(&self, gaming_only: bool) -> Vec<Row> {
        self.call("list_hid_devices", (gaming_only,), Vec::new(), |v| {
            Ok(v.try_iter()?
                .flatten()
                .filter_map(|row| match value_of_py(&row) {
                    Value::Map(pairs) => Some(pairs),
                    _ => None,
                })
                .collect())
        })
    }
    fn vid_pid(&self, instance: &str) -> (Option<i64>, Option<i64>) {
        self.call("vid_pid", (instance,), (None, None), |v| v.extract())
    }
    fn display_name(&self, row_name: &str, device_name: &str) -> String {
        self.text("display_name", (row_name, device_name))
    }
    fn hh_log(&self, message: &str, level: i32) {
        self.run("hh_log", (message, level));
    }
    fn log_set_hidden(&self, hidden: bool, instance_id: &str, group: &[String], kept: &[String]) {
        self.run(
            "log_set_hidden",
            (hidden, instance_id, group.to_vec(), kept.to_vec()),
        );
    }
    fn dill_devices(&self) -> Vec<DillDevice> {
        self.call("dill_devices", (), Vec::new(), |v| {
            v.extract::<Vec<DillTuple>>().map(|rows| {
                rows.into_iter()
                    .map(
                        |(label, is_virtual, vjoy_id, vendor_id, product_id, name)| DillDevice {
                            label,
                            is_virtual,
                            vjoy_id,
                            vendor_id,
                            product_id,
                            name,
                        },
                    )
                    .collect()
            })
        })
    }
    fn photo_begin(&self) {
        self.run("photo_begin", ());
    }
    fn module_photo(&self, module: &str) -> String {
        self.text("module_photo", (module,))
    }
    fn picture_source(&self, path: &str) -> Option<String> {
        self.call("picture_source", (path,), None, |v| v.extract())
    }
    fn reset_available(&self, rows: &[Row]) -> bool {
        with_gil(|py| {
            self.rows_call("reset_available", rows)
                .bind(py)
                .extract::<bool>()
                .unwrap_or(false)
        })
    }
    fn add_game_rows(&self, games: &[Game], name: &str, path: &str) -> Option<Vec<Game>> {
        self.call(
            "add_game_rows",
            (games_args(games), name, path),
            None,
            |v| {
                v.extract::<Option<Vec<(String, String)>>>()
                    .map(|rows| rows.map(games_of))
            },
        )
    }
    fn same_path(&self, a: &str, b: &str) -> bool {
        self.flag("same_path", (a, b))
    }
    fn old_tester_entry(&self, paths: &[String], current: &str) -> String {
        self.text("old_tester_entry", (paths.to_vec(), current))
    }
    fn tester_path(&self) -> String {
        self.text("tester_path", ())
    }
    fn tester_link_present(&self) -> bool {
        self.flag("tester_link_present", ())
    }
    fn tester_result(&self) -> TesterRead {
        self.call("tester_result", (), TesterRead::default(), |v| {
            v.extract::<(Option<(String, String)>, Option<String>, bool)>()
                .map(|(result, clock, stale)| TesterRead {
                    result,
                    clock,
                    stale,
                })
        })
    }
    fn launch_tester(&self, fresh: bool) -> (bool, String) {
        self.call("launch_tester", (fresh,), (true, String::new()), |v| {
            v.extract()
        })
    }
    fn watch_results(&self) -> bool {
        self.flag("watch_results", ())
    }
    fn game_path_problems(&self, games: &[Game]) -> Vec<String> {
        self.call(
            "game_path_problems",
            (games_args(games),),
            Vec::new(),
            |v| v.extract(),
        )
    }
    fn tester_path_problem(&self, game_paths: &[String]) -> String {
        self.text("tester_path_problem", (game_paths.to_vec(),))
    }
    fn stale_programs(&self, games: &[Game]) -> (Vec<String>, String) {
        self.call(
            "stale_programs",
            (games_args(games),),
            (Vec::new(), String::new()),
            |v| v.extract(),
        )
    }
    fn window_width(&self) -> i64 {
        self.call("window_width", (), 720, |v| v.extract())
    }
    fn window_height(&self) -> i64 {
        self.call("window_height", (), 640, |v| v.extract())
    }
    fn save_window_size(&self, width: i64, height: i64) {
        self.run("save_window_size", (width, height));
    }
    fn split_share(&self) -> f64 {
        self.call("split_share", (), 0.6, |v| v.extract())
    }
    fn save_split_share(&self, share: f64) {
        self.run("save_split_share", (share,));
    }
    fn open_url(&self, url: &str) {
        self.run("open_url", (url,));
    }
    fn open_game_controllers(&self) {
        self.run("open_game_controllers", ());
    }
}

// ---- H14: Tools > Device Library (kept apart from the other screens' blocks) ----------------

/// A new parentless `DeviceLibraryModel` (10), the context property `deviceLibrary`, over its
/// own backend (`_DeviceLibraryBackend` in `gremlin/ui/rust_install.py`: one Python call per
/// method, see `device_library_ops::Backend`); returns its `QObject*` address (the caller
/// owns it). Python connects its refreshes (`deviceNamesChanged`, device changes) to it.
#[pyfunction]
fn new_device_library_model(backend: Py<PyAny>) -> usize {
    crate::device_library_model::new_address(std::sync::Arc::new(PyLibraryBackend { backend }))
}

/// History's Clear (`history.add_cleared_listener`): every model's Undo steps empty. Python
/// then sends each model's `stepsChanged`.
#[pyfunction]
fn device_library_history_cleared() {
    crate::device_library_model::history_cleared();
}

static LIBRARY_CLOCK: std::sync::Mutex<Option<gremlin_core::clock::VirtualClock>> =
    std::sync::Mutex::new(None);

/// Test hook: the Device Library models' timers (plan settle, History group limit) wait on a
/// virtual program clock (`gremlin_core::clock::program`) from now on (`on`), or on real
/// time again.
#[pyfunction]
fn device_library_use_virtual_clock(on: bool) {
    let mut held = LIBRARY_CLOCK.lock().unwrap_or_else(|e| e.into_inner());
    if on {
        let clock = gremlin_core::clock::VirtualClock::starting_now();
        gremlin_core::clock::set_program(Some(std::sync::Arc::new(clock.clone())));
        *held = Some(clock);
    } else {
        gremlin_core::clock::set_program(None);
        *held = None;
    }
}

/// Test hook: moves the virtual clock on by `ms` (its due timers queue their work to the Qt
/// thread). The GIL is let go meanwhile.
#[pyfunction]
fn device_library_step_clock(py: Python<'_>, ms: u64) -> bool {
    let clock = LIBRARY_CLOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    match clock {
        Some(clock) => {
            py.detach(|| clock.step(std::time::Duration::from_millis(ms)));
            true
        }
        None => false,
    }
}

/// [`crate::device_library_ops::Backend`] over one Python object: `backend.<method>(*args)`
/// with the JSON arguments as Python values and the value back as JSON (anything else as its
/// `str()`). A raise is a `Failure` that logs through Python's logging with its traceback.
struct PyLibraryBackend {
    backend: Py<PyAny>,
}

pub(crate) fn json_of_py(obj: &Bound<'_, PyAny>) -> serde_json::Value {
    use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
    use serde_json::Value as J;
    if obj.is_none() {
        J::Null
    } else if let Ok(b) = obj.cast::<PyBool>() {
        J::Bool(b.is_true())
    } else if obj.cast::<PyInt>().is_ok() {
        obj.extract::<i64>()
            .map_or_else(|_| J::String(obj.to_string()), J::from)
    } else if obj.cast::<PyFloat>().is_ok() {
        obj.extract::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map_or(J::Null, J::Number)
    } else if let Ok(t) = obj.cast::<PyString>() {
        J::String(t.to_string())
    } else if let Ok(d) = obj.cast::<PyDict>() {
        J::Object(
            d.iter()
                .map(|(k, v)| (k.to_string(), json_of_py(&v)))
                .collect(),
        )
    } else if obj.cast::<PyList>().is_ok() || obj.cast::<PyTuple>().is_ok() {
        J::Array(
            obj.try_iter()
                .map(|it| it.flatten().map(|v| json_of_py(&v)).collect())
                .unwrap_or_default(),
        )
    } else {
        J::String(obj.to_string())
    }
}

pub(crate) fn py_of_json(py: Python<'_>, value: &serde_json::Value) -> PyResult<Py<PyAny>> {
    use pyo3::types::PyBool;
    use serde_json::Value as J;
    Ok(match value {
        J::Null => py.None(),
        J::Bool(b) => PyBool::new(py, *b).to_owned().into_any().unbind(),
        J::Number(n) => match n.as_i64() {
            Some(i) => i.into_pyobject(py)?.into_any().unbind(),
            None => n
                .as_f64()
                .unwrap_or(0.0)
                .into_pyobject(py)?
                .into_any()
                .unbind(),
        },
        J::String(t) => t.into_pyobject(py)?.into_any().unbind(),
        J::Array(items) => {
            let items = items
                .iter()
                .map(|v| py_of_json(py, v))
                .collect::<PyResult<Vec<_>>>()?;
            pyo3::types::PyList::new(py, items)?.into_any().unbind()
        }
        J::Object(map) => {
            let dict = pyo3::types::PyDict::new(py);
            for (key, item) in map {
                dict.set_item(key, py_of_json(py, item)?)?;
            }
            dict.into_any().unbind()
        }
    })
}

/// A raise as a `Failure`: Python's `str(e) or type(e).__name__`, logged later through
/// `logging.getLogger("system").error(message, exc_info=e)` (the traceback included).
fn library_failure(py: Python<'_>, err: PyErr) -> crate::device_library_ops::Failure {
    let value = err.value(py);
    let message = value.to_string();
    let kind = err
        .get_type(py)
        .name()
        .map(|n| n.to_string())
        .unwrap_or_default();
    crate::device_library_ops::Failure::with_logger(
        kind,
        message,
        Box::new(move |message: &str| {
            with_gil(|py| {
                let logged = py
                    .import("logging")
                    .and_then(|logging| logging.call_method1("getLogger", ("system",)))
                    .and_then(|logger| {
                        let kwargs = pyo3::types::PyDict::new(py);
                        kwargs.set_item("exc_info", err.value(py))?;
                        logger.call_method("error", (message,), Some(&kwargs))
                    });
                if let Err(e) = logged {
                    e.print(py);
                }
            });
        }),
    )
}

impl crate::device_library_ops::Backend for PyLibraryBackend {
    fn call(
        &self,
        method: &str,
        args: Vec<serde_json::Value>,
    ) -> Result<serde_json::Value, crate::device_library_ops::Failure> {
        with_gil(|py| {
            let args = args
                .iter()
                .map(|a| py_of_json(py, a))
                .collect::<PyResult<Vec<_>>>()
                .and_then(|a| pyo3::types::PyTuple::new(py, a));
            match args.and_then(|a| self.backend.bind(py).call_method1(method, a)) {
                Ok(value) => Ok(json_of_py(&value)),
                Err(e) => Err(library_failure(py, e)),
            }
        })
    }
}

/// Test seam: logs one record through the Rust `log` macros (`level` is error, warn, info,
/// debug or trace), optionally from another thread joined while the GIL is held.
#[pyfunction]
fn emit_log(target: &str, level: &str, message: &str, from_thread: bool) {
    crate::py_log::emit(target, level, message, from_thread);
}

// ---- H12: Tools > History (kept apart from the other screens' blocks) -----------------------

/// Installs the Python side of the History window (08 S12): one object with the methods
/// `read(replace: bool)`, `tags() -> list[(id, tag)]`, `visible(filter, search) ->
/// list[(id, danger)]`, `grouping(ids) -> list[(thing, day)]`, `text(id, name) -> str`,
/// `normalise_filter(text) -> str`, `detail(id, tag) -> (json, diff rows json, diff blocks
/// json)`, `restore(id, which, outside) -> (json, ok)`, `summary() -> str` and
/// `clear_all() -> str`. Replaces an earlier one.
#[pyfunction]
fn set_history_backend(backend: Py<PyAny>) {
    crate::history_window::set_backend(std::sync::Arc::new(PyHistoryBackend { backend }));
}

/// The History writer wrote an entry (`history.add_written_listener`; any thread): every live
/// `HistoryModel` reads again once the writes settle.
#[pyfunction]
fn history_written() {
    crate::history_model::written();
}

/// [`HistoryBackend`] over one Python object. A raising call is logged and reads as nothing
/// (the Python model let the exception go to QML, which shows the same: no value).
struct PyHistoryBackend {
    backend: Py<PyAny>,
}

impl PyHistoryBackend {
    fn call<T>(
        &self,
        name: &str,
        default: T,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>, Python<'py>) -> PyResult<Bound<'py, PyAny>>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            run(self.backend.bind(py), py)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!("History: {name} raised: {}", e.value(py));
                    default
                })
        })
    }
}

impl HistoryBackend for PyHistoryBackend {
    fn read(&self, replace: bool) {
        self.call(
            "read",
            (),
            |b, _| b.call_method1("read", (replace,)),
            |_| Ok(()),
        );
    }

    fn tags(&self) -> Vec<(String, String)> {
        self.call(
            "tags",
            Vec::new(),
            |b, _| b.call_method0("tags"),
            |v| v.extract(),
        )
    }

    fn visible(&self, filter: &str, search: &str) -> Vec<HistoryItem> {
        self.call(
            "visible",
            Vec::new(),
            |b, _| b.call_method1("visible", (filter, search)),
            |v| {
                v.extract::<Vec<(String, bool)>>().map(|rows| {
                    rows.into_iter()
                        .map(|(id, danger)| HistoryItem { id, danger })
                        .collect()
                })
            },
        )
    }

    fn grouping(&self, ids: &[String]) -> Vec<(String, String)> {
        self.call(
            "grouping",
            Vec::new(),
            |b, _| b.call_method1("grouping", (ids.to_vec(),)),
            |v| v.extract(),
        )
    }

    fn text(&self, id: &str, name: &str) -> String {
        self.call(
            "text",
            String::new(),
            |b, _| b.call_method1("text", (id, name)),
            |v| v.extract(),
        )
    }

    fn normalise_filter(&self, text: &str) -> String {
        self.call(
            "normalise_filter",
            "{}".to_string(),
            |b, _| b.call_method1("normalise_filter", (text,)),
            |v| v.extract(),
        )
    }

    fn detail(&self, id: &str, tag: Option<&str>) -> (String, String, String) {
        self.call(
            "detail",
            ("{}".to_string(), "[]".to_string(), "[]".to_string()),
            |b, _| b.call_method1("detail", (id, tag)),
            |v| v.extract(),
        )
    }

    fn restore(&self, id: &str, which: &str, outside: bool) -> (String, bool) {
        self.call(
            "restore",
            (String::new(), false),
            |b, _| b.call_method1("restore", (id, which, outside)),
            |v| v.extract(),
        )
    }

    fn summary(&self) -> String {
        self.call(
            "summary",
            String::new(),
            |b, _| b.call_method0("summary"),
            |v| v.extract(),
        )
    }

    fn clear_all(&self) -> String {
        self.call(
            "clear_all",
            String::new(),
            |b, _| b.call_method0("clear_all"),
            |v| v.extract(),
        )
    }
}

// ---- H13: Tools > Screen Saver Mode (kept apart from the other screens' blocks) -------------

/// Installs the Python side of the Screen Saver Mode window (12): one object with the methods
/// of [`crate::screen_saver_state::ScreenSaverBackend`] (`_ScreenSaverBackend` in
/// `gremlin/ui/rust_install.py`). Replaces an earlier one.
#[pyfunction]
fn set_screen_saver_backend(backend: Py<PyAny>) {
    crate::screen_saver_state::set_backend(std::sync::Arc::new(PyScreenSaverBackend { backend }));
}

/// Python's `signal.configChanged`: every Screen Saver Mode window reads its settings again.
#[pyfunction]
fn screen_saver_config_changed() {
    crate::screen_saver_model::config_changed();
}

/// Python's `device_change_event`: a window with Wake PC open reads the keyboards and mice.
#[pyfunction]
fn screen_saver_devices_changed() {
    crate::screen_saver_model::devices_changed();
}

/// The core's press listener (S30).
#[pyfunction]
fn screen_saver_press(physical_id: String, kind: String) {
    crate::screen_saver_model::press(&physical_id, &kind);
}

/// The core's activity listener (S33).
#[pyfunction]
fn screen_saver_activity(physical_id: String) {
    crate::screen_saver_model::activity(&physical_id);
}

/// The stop test handed to `hid_report_scan.scan`: true once the window closed or the
/// program stops its threads.
#[pyclass]
struct ScreenSaverStop(std::sync::Arc<std::sync::atomic::AtomicBool>);

#[pymethods]
impl ScreenSaverStop {
    fn __call__(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// [`ScreenSaverBackend`](crate::screen_saver_state::ScreenSaverBackend) over one Python
/// object. The Python methods keep Python's own `try/except` and log lines; a call that still
/// raises is logged here and reads as the fallback.
struct PyScreenSaverBackend {
    backend: Py<PyAny>,
}

type SsmList = (String, String, Vec<(String, String, f64)>);
type SsmRequests = (
    String,
    String,
    Vec<(String, String, Vec<String>, bool, String, String, bool)>,
);

impl PyScreenSaverBackend {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!("Screen Saver Mode: {name} raised: {}", e.value(py));
                    default
                })
        })
    }

    fn run(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) {
        self.call(name, args, (), |_| Ok(()));
    }

    fn json(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
    ) -> serde_json::Value {
        let text: String = self.call(name, args, "null".into(), |v| v.extract());
        serde_json::from_str(&text).unwrap_or(serde_json::Value::Null)
    }
}

impl crate::screen_saver_state::ScreenSaverBackend for PyScreenSaverBackend {
    fn setup(&self) {
        self.run("setup", ());
    }
    fn value(&self, name: &str) -> serde_json::Value {
        self.json("value", (name,))
    }
    fn set(&self, name: &str, value: &serde_json::Value) -> Result<(), String> {
        let error: String = self.call(
            "set",
            (name, value.to_string()),
            "the call failed".into(),
            |v| v.extract(),
        );
        if error.is_empty() {
            Ok(())
        } else {
            Err(error)
        }
    }
    fn save_wake(&self, stored: &serde_json::Value) -> bool {
        self.call("save_wake", (stored.to_string(),), false, |v| v.extract())
    }
    fn changed(&self) {
        self.run("changed", ());
    }
    fn snapshot_changed(&self) {
        self.run("snapshot_changed", ());
    }
    fn set_ignored_names(&self, which: &str, names: &[String]) {
        self.run("set_ignored_names", (which, names.to_vec()));
    }
    fn trace(&self, text: &str) {
        self.run("trace", (text,));
    }
    fn log(&self, level: &str, text: &str) {
        self.run("log", (level, text));
    }
    fn log_exception(&self, text: &str, error: &str) {
        self.run("log_exception", (text, error));
    }
    fn status(&self) -> Option<gremlin_core::screen_saver::Status> {
        crate::screen_saver_state::status_from_json(&self.json("status", ()))
    }
    fn test_remaining(&self) -> i64 {
        self.call("test_remaining", (), 0, |v| v.extract())
    }
    fn pending_device_names(&self) -> Vec<String> {
        self.call("pending_device_names", (), Vec::new(), |v| v.extract())
    }
    fn helper_message(&self) -> String {
        self.call("helper_message", (), String::new(), |v| v.extract())
    }
    fn trace_lines(&self) -> Option<Vec<String>> {
        self.call("trace_lines", (), None, |v| v.extract())
    }
    fn second_of_day(&self, t: f64) -> i64 {
        self.call("second_of_day", (t,), 0, |v| v.extract())
    }
    fn now_local(&self) -> crate::screen_saver_window::LocalTime {
        let (year, month, day, hour, minute, second): (i32, u32, u32, u32, u32, u32) =
            self.call("now_local", (), (1970, 1, 1, 0, 0, 0), |v| v.extract());
        crate::screen_saver_window::LocalTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
        }
    }
    fn monotonic(&self) -> f64 {
        self.call("monotonic", (), 0.0, |v| v.extract())
    }
    fn start_test(&self) {
        self.run("start_test", ());
    }
    fn cancel_test(&self) {
        self.run("cancel_test", ());
    }
    fn retry_devices(&self) {
        self.run("retry_devices", ());
    }
    fn try_again(&self) {
        self.run("try_again", ());
    }
    fn ensure_helper(&self) {
        self.run("ensure_helper", ());
    }
    fn save_devices(&self, rows: &[serde_json::Value]) -> bool {
        let text = serde_json::Value::Array(rows.to_vec()).to_string();
        self.call("save_devices", (text,), false, |v| v.extract())
    }
    fn wake_manager(&self) -> bool {
        self.call("wake_manager", (), false, |v| v.extract())
    }
    fn wake_tab(&self, open: bool) {
        self.run("wake_tab", (open,));
    }
    fn scan_devices(
        &self,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> crate::screen_saver_window::DevicesResult {
        use crate::screen_saver_window::DevicesResult;
        let (what, text, found): SsmList =
            with_gil(|py| match Py::new(py, ScreenSaverStop(stop)) {
                Ok(flag) => self.call("scan_devices", (flag,), Default::default(), |v| v.extract()),
                Err(e) => ("message".into(), e.to_string(), Vec::new()),
            });
        match what.as_str() {
            "found" => DevicesResult::Found(found),
            "stopped" => DevicesResult::Stopped,
            _ => DevicesResult::Message(if text.is_empty() {
                crate::screen_saver_window::DEVICES_NO_START_TEXT.into()
            } else {
                text
            }),
        }
    }
    fn input_devices(&self) -> Option<Vec<crate::screen_saver_window::InputDevice>> {
        let rows: Option<Vec<(String, String, Vec<String>)>> =
            self.call("input_devices", (), None, |v| v.extract());
        rows.map(|rows| {
            rows.into_iter()
                .map(
                    |(physical_id, name, kinds)| crate::screen_saver_window::InputDevice {
                        physical_id,
                        name,
                        kinds,
                    },
                )
                .collect()
        })
    }
    fn list_requests(&self, which: &str) -> crate::screen_saver_window::RequestsResult {
        use crate::screen_saver_window::{ProgramInfo, RequestsResult};
        let (what, text, rows): SsmRequests =
            self.call("list_requests", (which,), Default::default(), |v| {
                v.extract()
            });
        match what.as_str() {
            "rows" => RequestsResult::Rows(
                rows.into_iter()
                    .map(
                        |(name, path, kinds, ignored, kind, detail, also_awake)| ProgramInfo {
                            name,
                            path,
                            kinds,
                            ignored,
                            kind,
                            detail,
                            also_awake,
                        },
                    )
                    .collect(),
            ),
            "refused" => RequestsResult::Refused(text),
            "raised" => RequestsResult::Raised(text),
            _ => RequestsResult::Message(if text.is_empty() {
                crate::screen_saver_window::list_no_start_text(which)
            } else {
                text
            }),
        }
    }
    fn set_ignored(&self, name: &str, ignored: bool, kind: &str) -> (bool, String) {
        self.call(
            "set_ignored",
            (name, ignored, kind),
            (false, String::new()),
            |v| v.extract(),
        )
    }
}

// ---- H18: Tools > Mapping > Auto Mapping Tool (kept apart from the other screens' blocks) ---

/// Installs the Python side of the Auto Mapping Tool's lists (08 S90): one object with the
/// methods `input_modules()` and `output_modules()`, each a list of `(name, slug, guid or None,
/// vjoyId or None)`. Replaces an earlier one.
#[pyfunction]
fn set_auto_mapping_tool_backend(backend: Py<PyAny>) {
    crate::auto_mapping_tool_window::set_backend(std::sync::Arc::new(PyAutoMappingBackend {
        backend,
    }));
}

/// One of Python's notices (`profileChanged`, `configChanged`, `moduleFilesChanged`, the device
/// change event): every live Auto Mapping Tool list reads again.
#[pyfunction]
fn auto_mapping_tool_changed() {
    crate::auto_mapping_tool_modules::changed();
}

/// [`AutoMappingBackend`] over one Python object; a raising loader carries `Type: text`.
struct PyAutoMappingBackend {
    backend: Py<PyAny>,
}

impl AutoMappingBackend for PyAutoMappingBackend {
    fn modules(&self, kind: AutoMappingKind) -> Result<Vec<RawRow>, String> {
        let method = match kind {
            AutoMappingKind::Input => "input_modules",
            AutoMappingKind::Output => "output_modules",
        };
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method0(method)
                .and_then(|v| v.extract::<Vec<(String, String, Option<String>, Option<i64>)>>())
                .map(|rows| {
                    rows.into_iter()
                        .map(|(name, slug, guid, vjoy_id)| RawRow {
                            name,
                            slug,
                            guid,
                            vjoy_id,
                        })
                        .collect()
                })
                .map_err(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    let kind = e
                        .get_type(py)
                        .name()
                        .map_or_else(|_| "Exception".to_string(), |n| n.to_string());
                    format!("{kind}: {}", e.value(py))
                })
        })
    }
}

// ---- H20 (Scripts models) --------------------------------------------------------------------

/// Installs the Python side of the Scripts page (04 S84-S89): one object with the methods
/// `script_count()`, `script_text(row, field)`, `script_starting(row)`,
/// `script_variables(row)`, `kind(var)`, `add_script(url)`, `index_of(path, name)`,
/// `remove_script(path, name)`, `rename_script(path, old, new)` and the per-variable methods
/// of `ScriptsBackend` (`gremlin.ui.rust_install._ScriptsBackend`). Replaces an earlier one.
#[pyfunction]
fn set_scripts_backend(backend: Py<PyAny>) {
    crate::scripts_window::set_backend(std::sync::Arc::new(PyScriptsBackend { backend }));
}

/// The open profile (or its scripts) changed: every `ScriptListModel` shows the scripts again.
#[pyfunction]
fn scripts_changed() {
    crate::scripts_model::changed();
}

/// A script finished starting (any thread): every `ScriptListModel` shows its rows again.
#[pyfunction]
fn scripts_started() {
    crate::scripts_model::started();
}

/// [`ScriptsBackend`] over one Python object. A raising call carries the exception's class
/// and its first argument, as the Python models let them out.
struct PyScriptsBackend {
    backend: Py<PyAny>,
}

fn script_error(py: Python<'_>, e: &PyErr) -> crate::scripts_window::PyError {
    let kind = e
        .get_type(py)
        .name()
        .map_or_else(|_| "Exception".to_string(), |n| n.to_string());
    let value = e.value(py);
    let msg = value
        .getattr("args")
        .and_then(|args| args.get_item(0))
        .map_or_else(|_| value.to_string(), |first| first.to_string());
    crate::scripts_window::PyError { kind, msg }
}

fn kind_of_index(index: usize) -> Option<crate::scripts_window::Kind> {
    use crate::scripts_window::Kind;
    Some(match index {
        0 => Kind::Bool,
        1 => Kind::Float,
        2 => Kind::Int,
        3 => Kind::Keyboard,
        4 => Kind::LogicalDevice,
        5 => Kind::OscInput,
        6 => Kind::Mode,
        7 => Kind::Selection,
        8 => Kind::String,
        9 => Kind::PhysicalInput,
        10 => Kind::VirtualInput,
        _ => return None,
    })
}

fn val_of_py(obj: &Bound<'_, PyAny>) -> PyResult<crate::scripts_window::Val> {
    use crate::scripts_window::Val;
    if let Ok(b) = obj.cast::<pyo3::types::PyBool>() {
        return Ok(Val::Bool(b.is_true()));
    }
    if let Ok(i) = obj.extract::<i64>() {
        return Ok(Val::Int(i));
    }
    if let Ok(f) = obj.extract::<f64>() {
        return Ok(Val::Float(f));
    }
    obj.extract::<String>().map(Val::Text)
}

impl PyScriptsBackend {
    fn call<T>(
        &self,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> crate::scripts_window::Res<T> {
        with_gil(|py| {
            run(self.backend.bind(py)).and_then(extract).map_err(|e| {
                if is_guard(py, &e) {
                    panic!("{}", e.value(py));
                }
                script_error(py, &e)
            })
        })
    }

    fn get<T: for<'a, 'py> FromPyObject<'a, 'py, Error = PyErr>>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
    ) -> crate::scripts_window::Res<T> {
        self.call(|b| b.call_method1(name, args), |v| v.extract())
    }

    fn put(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
    ) -> crate::scripts_window::Res<()> {
        self.call(|b| b.call_method1(name, args), |_| Ok(()))
    }
}

impl crate::scripts_window::ScriptsBackend for PyScriptsBackend {
    fn script_count(&self) -> usize {
        self.get("script_count", ()).unwrap_or_default()
    }
    fn script_text(
        &self,
        row: usize,
        field: crate::scripts_window::Field,
    ) -> crate::scripts_window::Res<String> {
        use crate::scripts_window::Field;
        let name = match field {
            Field::Path => "path",
            Field::Name => "name",
            Field::LoadError => "load_error",
        };
        self.get("script_text", (row, name))
    }
    fn script_starting(&self, row: usize) -> crate::scripts_window::Res<bool> {
        self.get("script_starting", (row,))
    }
    fn script_variables(&self, row: usize) -> crate::scripts_window::Res<Vec<u64>> {
        self.get("script_variables", (row,))
    }
    fn kind(&self, var: u64) -> crate::scripts_window::Res<crate::scripts_window::Kind> {
        let index: usize = self.get("kind", (var,))?;
        kind_of_index(index).ok_or_else(|| crate::scripts_window::PyError::new("KeyError", "kind"))
    }
    fn add_script(&self, qml_url: &str) -> crate::scripts_window::Res<()> {
        self.put("add_script", (qml_url,))
    }
    fn index_of(&self, path: &str, name: &str) -> crate::scripts_window::Res<i32> {
        self.get("index_of", (path, name))
    }
    fn remove_script(&self, path: &str, name: &str) -> crate::scripts_window::Res<()> {
        self.put("remove_script", (path, name))
    }
    fn rename_script(
        &self,
        path: &str,
        old_name: &str,
        new_name: &str,
    ) -> crate::scripts_window::Res<()> {
        self.put("rename_script", (path, old_name, new_name))
    }

    fn info(&self, var: u64) -> crate::scripts_window::Res<crate::scripts_window::VarInfo> {
        let (description, name, tag, is_optional): (String, String, String, bool) =
            self.get("info", (var,))?;
        Ok(crate::scripts_window::VarInfo {
            description,
            name,
            tag,
            is_optional,
        })
    }
    fn is_valid(&self, var: u64) -> crate::scripts_window::Res<bool> {
        self.get("is_valid", (var,))
    }
    fn value(&self, var: u64) -> crate::scripts_window::Res<crate::scripts_window::Val> {
        self.call(|b| b.call_method1("value", (var,)), |v| val_of_py(&v))
    }
    fn set_value(
        &self,
        var: u64,
        value: crate::scripts_window::Val,
    ) -> crate::scripts_window::Res<()> {
        use crate::scripts_window::Val;
        match value {
            Val::Bool(b) => self.put("set_value", (var, b)),
            Val::Int(i) => self.put("set_value", (var, i)),
            Val::Float(f) => self.put("set_value", (var, f)),
            Val::Text(t) => self.put("set_value", (var, t)),
        }
    }
    fn range(&self, var: u64) -> crate::scripts_window::Res<(f64, f64)> {
        self.get("range", (var,))
    }
    fn options(&self, var: u64) -> crate::scripts_window::Res<Vec<String>> {
        self.get("options", (var,))
    }
    fn valid_types(&self, var: u64) -> crate::scripts_window::Res<Vec<String>> {
        self.get("valid_types", (var,))
    }
    fn key_name(&self, var: u64) -> crate::scripts_window::Res<Option<String>> {
        self.get("key_name", (var,))
    }
    fn set_key(&self, var: u64, identifier: &[i64]) -> crate::scripts_window::Res<()> {
        self.put("set_key", (var, identifier.to_vec()))
    }
    fn ld_label(&self, var: u64) -> crate::scripts_window::Res<String> {
        self.get("ld_label", (var,))
    }
    fn ld_shown(&self, var: u64) -> crate::scripts_window::Res<(String, i64)> {
        self.get("ld_shown", (var,))
    }
    fn ld_choose(
        &self,
        var: u64,
        input_type: &str,
        input_id: i64,
    ) -> crate::scripts_window::Res<bool> {
        self.get("ld_choose", (var, input_type, input_id))
    }
    fn identifier_object(
        &self,
        parent: usize,
        input_type: &str,
        input_id: i64,
    ) -> crate::scripts_window::Res<usize> {
        self.get("identifier_object", (parent, input_type, input_id))
    }
    fn identifier_fields(&self, address: usize) -> crate::scripts_window::Res<(String, i64)> {
        self.get("identifier_fields", (address,))
    }
    fn osc_choices(&self, var: u64) -> crate::scripts_window::Res<Vec<(String, String)>> {
        self.get("osc_choices", (var,))
    }
    fn osc_is_missing(&self, var: u64) -> crate::scripts_window::Res<bool> {
        self.get("osc_is_missing", (var,))
    }
    fn osc_uid(&self, var: u64) -> crate::scripts_window::Res<Option<String>> {
        self.get("osc_uid", (var,))
    }
    fn set_osc_uid(&self, var: u64, uid: &str) -> crate::scripts_window::Res<()> {
        self.put("set_osc_uid", (var, uid))
    }
    fn physical_label(&self, var: u64) -> crate::scripts_window::Res<String> {
        self.get("physical_label", (var,))
    }
    fn set_physical(
        &self,
        var: u64,
        event: &crate::scripts_window::JoystickEvent,
    ) -> crate::scripts_window::Res<()> {
        self.put(
            "set_physical",
            (
                var,
                event.device_guid.as_str(),
                event.event_type.as_str(),
                event.identifier,
            ),
        )
    }
    fn canonical_input_type(&self, text: &str) -> crate::scripts_window::Res<String> {
        self.get("canonical_input_type", (text,))
    }
    fn virtual_type(&self, var: u64) -> crate::scripts_window::Res<String> {
        self.get("virtual_type", (var,))
    }
    fn set_virtual_type(&self, var: u64, input_type: &str) -> crate::scripts_window::Res<()> {
        self.put("set_virtual_type", (var, input_type))
    }
    fn virtual_input_id(&self, var: u64) -> crate::scripts_window::Res<i64> {
        self.get("virtual_input_id", (var,))
    }
    fn set_virtual_input_id(&self, var: u64, id: i64) -> crate::scripts_window::Res<()> {
        self.put("set_virtual_input_id", (var, id))
    }
    fn vjoy_id(&self, var: u64) -> crate::scripts_window::Res<i64> {
        self.get("vjoy_id", (var,))
    }
    fn set_vjoy_id(&self, var: u64, id: i64) -> crate::scripts_window::Res<()> {
        self.put("set_vjoy_id", (var, id))
    }
}

// ---- H16: Live Log Reader, Trace tab, Save Diagnostics, red debug mode ---------------------

/// One Python backend object of the H16 models. A raising call is logged (with the area and
/// method) and reads as the default: the Python model let the exception leave its slot,
/// which QML logged and carried on from (RUST-H8-SLOT-RAISE).
struct PyH16 {
    area: &'static str,
    backend: Py<PyAny>,
}

impl PyH16 {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!("{}: {name} raised: {}", self.area, e.value(py));
                    default
                })
        })
    }

    fn get<T>(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>, default: T) -> T
    where
        for<'py> T: FromPyObject<'py, 'py>,
    {
        self.call(name, args, default, |v| {
            v.extract::<T>().map_err(Into::into)
        })
    }

    fn run(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) {
        self.call(name, args, (), |_| Ok(()));
    }
}

/// `str(exc)` lines Python's slots raised, logged like the other Rust models' slot errors.
fn h16_slot_error(area: &str, text: &str) {
    log::error!("{area}: {text}");
}

/// [`LogEnv`] over Python (`gremlin.ui.rust_install._LiveLogBackend`).
struct PyLogEnv(PyH16);

impl crate::live_log_window::LogEnv for PyLogEnv {
    fn logs_dir(&self) -> String {
        self.0.get("logs_dir", (), String::new())
    }
    fn activity_path(&self) -> String {
        self.0.get("activity_path", (), String::new())
    }
    fn stat(&self, path: &str) -> Option<(u64, i64)> {
        self.0.get("stat", (path,), None)
    }
    fn is_file(&self, path: &str) -> bool {
        self.0.get("is_file", (path,), false)
    }
    fn read_from(&self, path: &str, offset: u64) -> Option<Vec<u8>> {
        self.0.get("read_from", (path, offset), None)
    }
    fn write_text(&self, path: &str, text: &str) -> bool {
        self.0.get("write_text", (path, text), false)
    }
    fn local_file(&self, url: &str) -> String {
        crate::live_debug_model::local_file(url)
    }
    fn load_choice(&self, name: &str) -> String {
        self.0.get("load_choice", (name,), String::new())
    }
    fn save_choice(&self, name: &str, value: &str) {
        self.0.run("save_choice", (name, value));
    }
    fn start_empty(&self) -> bool {
        self.0.get("start_empty", (), false)
    }
    fn set_start_empty(&self, value: bool) {
        self.0.run("set_start_empty", (value,));
    }
    fn logging_on(&self) -> bool {
        self.0.get("logging_on", (), true)
    }
    fn profile_running(&self) -> bool {
        self.0.get("profile_running", (), false)
    }
    fn hms(&self) -> String {
        self.0.get("hms", (), String::new())
    }
    fn feed_last_seq(&self) -> u64 {
        self.0.get("feed_last_seq", (), 0)
    }
    fn feed_start(&self) {
        self.0.run("feed_start", ());
    }
    fn feed_stop(&self) {
        self.0.run("feed_stop", ());
    }
    fn feed_entries_after(&self, seq: u64) -> Vec<crate::live_log_window::FeedEntry> {
        let rows: Vec<(i32, String, String, u64)> =
            self.0.get("feed_entries_after", (seq,), Vec::new());
        rows.into_iter()
            .map(
                |(rank, source, text, seq)| crate::live_log_window::FeedEntry {
                    rank,
                    source,
                    text,
                    seq,
                },
            )
            .collect()
    }
    fn feed_clear(&self) {
        self.0.run("feed_clear", ());
    }
    fn truncate_through_handler(&self, key: &str, path: &str) -> bool {
        self.0.get("truncate_through_handler", (key, path), false)
    }
    fn write_empty(&self, path: &str) {
        self.0.run("write_empty", (path,));
    }
    fn activity_flush(&self) {
        self.0.run("activity_flush", ());
    }
    fn activity_empty(&self, path: &str) -> bool {
        self.0.get("activity_empty", (path,), false)
    }
    fn log_error(&self, text: &str) {
        h16_slot_error("Live Log Reader", text);
    }
}

/// [`MonitorEnv`] over Python (`gremlin.ui.rust_install._InputMonitorBackend`).
struct PyMonitorEnv(PyH16);

impl crate::live_log_window::MonitorEnv for PyMonitorEnv {
    fn enabled(&self) -> bool {
        self.0.get("enabled", (), false)
    }
    fn set_enabled(&self, on: bool) {
        self.0.run("set_enabled", (on,));
    }
    fn version(&self) -> i64 {
        self.0.get("version", (), 0)
    }
    fn entries(&self) -> Vec<(bool, String)> {
        self.0.get("entries", (), Vec::new())
    }
    fn clear(&self) {
        self.0.run("clear", ());
    }
    fn profile_running(&self) -> bool {
        self.0.get("profile_running", (), false)
    }
}

/// [`TraceEnv`] over Python (`gremlin.ui.rust_install._TraceBackend`).
struct PyTraceEnv(PyH16);

type PyDevice = (String, String, Vec<i32>, i32, i32);
type PyTicks = (bool, Vec<i32>, Vec<i32>, Vec<i32>);

impl crate::trace_window::TraceEnv for PyTraceEnv {
    fn enabled(&self) -> bool {
        self.0.get("enabled", (), false)
    }
    fn set_enabled(&self, on: bool) {
        self.0.run("set_enabled", (on,));
    }
    fn since(&self) -> Option<f64> {
        self.0.get("since", (), None)
    }
    fn now(&self) -> f64 {
        self.0.get("now", (), 0.0)
    }
    fn local_hms(&self, t: f64) -> String {
        self.0.get("local_hms", (t,), String::new())
    }
    fn notice(&self) -> String {
        self.0.get("notice", (), String::new())
    }
    fn clear_notice(&self) {
        self.0.run("clear_notice", ());
    }
    fn file_size(&self) -> u64 {
        self.0.get("file_size", (), 0)
    }
    fn file_path(&self) -> String {
        self.0.get("file_path", (), String::new())
    }
    fn main_is_file(&self) -> bool {
        self.0.get("main_is_file", (), false)
    }
    fn older_is_file(&self) -> bool {
        self.0.get("older_is_file", (), false)
    }
    fn older_size(&self) -> Option<u64> {
        self.0.get("older_size", (), None)
    }
    fn max_mb(&self) -> i64 {
        self.0.get("max_mb", (), 0)
    }
    fn axis_rate(&self) -> f64 {
        self.0.get("axis_rate", (), 0.0)
    }
    fn version(&self) -> i64 {
        self.0.get("version", (), 0)
    }
    fn lines(&self) -> Vec<crate::trace_window::Line> {
        self.0.get("lines", (), Vec::new())
    }
    fn keep_on(&self) -> bool {
        self.0.get("keep_on", (), false)
    }
    fn set_keep_on(&self, on: bool) {
        self.0.run("set_keep_on", (on,));
    }
    fn connected_devices(&self) -> Vec<crate::trace_window::Device> {
        let rows: Vec<PyDevice> = self.0.get("connected_devices", (), Vec::new());
        rows.into_iter()
            .map(
                |(uid, name, axes, buttons, hats)| crate::trace_window::Device {
                    uid,
                    name,
                    axes,
                    buttons,
                    hats,
                },
            )
            .collect()
    }
    fn targets(&self, device: &str) -> std::collections::HashMap<(String, i32), String> {
        self.0.get("targets", (device,), Default::default())
    }
    fn device_ticks(&self, device: &str) -> crate::trace_window::Ticks {
        let (all, axis, button, hat): PyTicks =
            self.0.get("device_ticks", (device,), Default::default());
        crate::trace_window::Ticks {
            all,
            axis: axis.into_iter().collect(),
            button: button.into_iter().collect(),
            hat: hat.into_iter().collect(),
        }
    }
    fn oos_ticked(&self, device: &str) -> bool {
        self.0.get("oos_ticked", (device,), false)
    }
    fn hidhide_ticked(&self) -> bool {
        self.0.get("hidhide_ticked", (), false)
    }
    fn screen_saver_ticked(&self) -> bool {
        self.0.get("screen_saver_ticked", (), false)
    }
    fn window_ticked(&self) -> bool {
        self.0.get("window_ticked", (), false)
    }
    fn timing_ticked(&self) -> bool {
        self.0.get("timing_ticked", (), false)
    }
    fn osc_ticked(&self) -> Vec<String> {
        self.0.get("osc_ticked", (), Vec::new())
    }
    fn set_device(&self, device: &str, on: bool) {
        self.0.run("set_device", (device, on));
    }
    fn set_tick(&self, device: &str, kind: &str, index: i32, on: bool) {
        self.0.run("set_tick", (device, kind, index, on));
    }
    fn set_oos(&self, device: &str, on: bool) {
        self.0.run("set_oos", (device, on));
    }
    fn set_hidhide(&self, on: bool) {
        self.0.run("set_hidhide", (on,));
    }
    fn set_screen_saver(&self, on: bool) {
        self.0.run("set_screen_saver", (on,));
    }
    fn set_window(&self, on: bool) {
        self.0.run("set_window", (on,));
    }
    fn set_timing(&self, on: bool) {
        self.0.run("set_timing", (on,));
    }
    fn set_osc(&self, area: &str, on: bool) {
        self.0.run("set_osc", (area, on));
    }
    fn set_osc_all(&self, on: bool) {
        self.0.run("set_osc_all", (on,));
    }
    fn clear_view(&self) {
        self.0.run("clear_view", ());
    }
    fn clear_file(&self) -> String {
        self.0.get("clear_file", (), String::new())
    }
    fn set_max_mb(&self, text: &str) -> String {
        self.0.get("set_max_mb", (text,), String::new())
    }
    fn set_axis_rate(&self, text: &str) -> String {
        self.0.get("set_axis_rate", (text,), String::new())
    }
}

/// [`DiagnosticsBackend`] over Python (`gremlin.ui.rust_install._DiagnosticsBackend`).
struct PyDiagnostics(PyH16);

impl crate::diagnostics_model::DiagnosticsBackend for PyDiagnostics {
    fn to_local_path(&self, url: &str) -> String {
        self.0.get("to_local_path", (url,), ".".to_string())
    }
    fn collect(&self, include_profile: bool) -> Option<crate::diagnostics_model::Plan> {
        let plan: Option<Py<PyAny>> = self.0.get("collect", (include_profile,), None);
        plan.map(|p| Box::new(p) as crate::diagnostics_model::Plan)
    }
    fn failure_text(&self, dest: &str) -> String {
        self.0.get("failure_text", (dest,), String::new())
    }
    fn save(&self, plan: crate::diagnostics_model::Plan, dest: &str) -> Option<(bool, String)> {
        let plan = plan.downcast::<Py<PyAny>>().ok()?;
        self.0.get("save", (*plan, dest), None)
    }
    fn desktop_folder(&self) -> String {
        self.0.get("desktop_folder", (), String::new())
    }
    fn default_file(&self) -> String {
        self.0.get("default_file", (), String::new())
    }
    fn log_start_failed(&self, error: &str) {
        log_start_failed("Diagnostics: could not start", error);
    }
}

/// [`DebugModeEnv`] over Python (`gremlin.ui.rust_install._DebugModeBackend`).
struct PyDebugMode(PyH16);

impl crate::diagnostics_window::DebugModeEnv for PyDebugMode {
    fn feed_active(&self) -> bool {
        self.0.get("feed_active", (), false)
    }
    fn tracing(&self) -> bool {
        self.0.get("tracing", (), false)
    }
    fn saved_level(&self) -> Option<String> {
        self.0.get("saved_level", (), None)
    }
}

/// Installs the Python side of the Live Log Reader (Config, Debug, Input Monitor and Trace
/// tabs), Save Diagnostics and red debug mode: one object per part (the methods of
/// `LogEnv`, `MonitorEnv`, `TraceEnv`, `DiagnosticsBackend` and `DebugModeEnv`, see
/// `gremlin/ui/rust_install.py`). Replaces earlier ones.
#[pyfunction]
fn set_live_log_backends(
    log: Py<PyAny>,
    monitor: Py<PyAny>,
    trace: Py<PyAny>,
    diagnostics: Py<PyAny>,
    debug_mode: Py<PyAny>,
) {
    let part = |area: &'static str, backend: Py<PyAny>| PyH16 { area, backend };
    crate::live_debug_model::set_log_backend(std::sync::Arc::new(PyLogEnv(part(
        "Live Log Reader",
        log,
    ))));
    crate::live_debug_model::set_monitor_backend(std::sync::Arc::new(PyMonitorEnv(part(
        "Input Monitor",
        monitor,
    ))));
    crate::trace_model::set_backend(std::sync::Arc::new(PyTraceEnv(part("Trace", trace))));
    crate::diagnostics_model::set_backend(std::sync::Arc::new(PyDiagnostics(part(
        "Diagnostics",
        diagnostics,
    ))));
    // TEMP (TMP-61): removed at J3 (the switch); the hybrid lists the worker in Python's
    // gremlin.threads, as threads.start did.
    crate::diagnostics_model::set_worker_starter(Some(start_tracked));
    crate::debug_mode_model::set_backend(std::sync::Arc::new(PyDebugMode(part(
        "Debug mode",
        debug_mode,
    ))));
}

/// The trace owner changed (`trace.on_change`; any thread): every `TraceSwitch`,
/// `TraceView` and `DebugMode` follows, at once on the Qt thread, queued from another.
#[pyfunction]
fn trace_changed() {
    crate::debug_mode_model::trace_changed();
}

/// The Live log feed started or stopped, or Diagnostic logs changed (any thread): every
/// `DebugMode` tells QML.
#[pyfunction]
fn debug_mode_changed() {
    crate::debug_mode_model::debug_mode_changed();
}

// ---- H19: the Xbox page (kept apart from the other screens' blocks) -------------------------

/// Installs the Python side of the Xbox page (06): one object whose methods are the
/// `XboxBackend` trait's, one Python call each (see `xbox_device_window.rs` and `_XboxBackend`
/// in `gremlin/ui/rust_install.py`). Replaces an earlier one.
#[pyfunction]
fn set_xbox_page_backend(backend: Py<PyAny>) {
    crate::xbox_device_window::set_backend(std::sync::Arc::new(PyXboxPageBackend { backend }));
}

/// The signal hub told the Xbox page something changed: `kind` is "bindings", "names",
/// "logical" or "pads".
#[pyfunction]
fn xbox_page_changed(kind: &str) {
    crate::xbox_device_model::page_changed(kind);
}

/// An input module event for the live pad sections (any thread): the device guid, the input's
/// number (None when it is not one), "axis" / "button" / other, an axis value, whether a
/// button is pressed and whether the connection is a queued one (Python's, when the input
/// thread is not inline; otherwise the call is direct on the Qt thread).
#[pyfunction]
#[pyo3(signature = (guid, identifier, kind, value, pressed, queued = false))]
fn xbox_live_event(
    guid: &str,
    identifier: Option<i64>,
    kind: &str,
    value: Option<f64>,
    pressed: bool,
    queued: bool,
) {
    crate::xbox_device_model::live_event(guid, identifier, kind, value, pressed, queued);
}

/// [`XboxBackend`] over one Python object. A raising method is logged and reads as "nothing
/// there".
struct PyXboxPageBackend {
    backend: Py<PyAny>,
}

type PyItem = (String, Option<i64>, String, Vec<(i64, String)>);

impl PyXboxPageBackend {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    log::error!("Xbox page: {name} failed: {e}");
                    default
                })
        })
    }
}

impl XboxPageBackend for PyXboxPageBackend {
    fn devices(&self) -> Vec<XboxDevice> {
        self.call("devices", (), Vec::new(), |v| {
            let rows: Vec<(String, String, Vec<PyItem>)> = v.extract()?;
            Ok(rows
                .into_iter()
                .map(|(guid, name, items)| XboxDevice {
                    guid,
                    name,
                    items: items
                        .into_iter()
                        .map(|(kind, id, text, maps)| XboxItem {
                            kind: match kind.as_str() {
                                "axis" => XboxInputKind::Axis,
                                "button" => XboxInputKind::Button,
                                "hat" => XboxInputKind::Hat,
                                _ => XboxInputKind::Other,
                            },
                            id,
                            text,
                            maps,
                        })
                        .collect(),
                })
                .collect())
        })
    }
    fn bound(&self) -> Vec<(i64, String, String, String)> {
        self.call("bound", (), Vec::new(), |v| v.extract())
    }
    fn pads_on(&self) -> Vec<i64> {
        self.call("pads_on", (), vec![1], |v| v.extract())
    }
    fn pad_label(&self, pad: i64) -> String {
        self.call("pad_label", (pad,), String::new(), |v| v.extract())
    }
    fn state(&self, pad: i64) -> std::collections::HashMap<String, f64> {
        self.call("state", (pad,), Default::default(), |v| v.extract())
    }
    fn driver(&self) -> XboxDriverStatus {
        self.call("driver", (), XboxDriverStatus::default(), |v| {
            let (installed, version, problem): (bool, String, (String, String)) = v.extract()?;
            Ok(XboxDriverStatus::load(installed, &version, problem))
        })
    }
    fn open_download(&self) {
        self.call("open_download", (), (), |_| Ok(()));
    }
    fn open_game_controllers(&self) {
        self.call("open_game_controllers", (), (), |_| Ok(()));
    }
}

// ---- H23B: Export / Import Device (kept apart from the other screens' blocks) ---------------

/// Installs the owners of the Export / Import Device window (08): one object whose methods
/// have the names and arguments of `device_pack_window::PackBackend` (a dict travels as JSON
/// text, a failure is the Python exception raised). Replaces an earlier one.
#[pyfunction]
fn set_device_pack_backend(backend: Py<PyAny>) {
    crate::device_pack_window::set_backend(std::sync::Arc::new(PyPackBackend {
        backend: std::sync::Arc::new(backend),
    }));
}

/// [`crate::device_pack_window::PackBackend`] over one Python object.
#[derive(Clone)]
struct PyPackBackend {
    backend: std::sync::Arc<Py<PyAny>>,
}

type Json = serde_json::Value;

impl PyPackBackend {
    /// One call; `Err` is `str(exception)`.
    fn call<T>(
        &self,
        name: &str,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>, Python<'py>) -> PyResult<Bound<'py, PyAny>>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> Result<T, String> {
        with_gil(|py| {
            run(self.backend.bind(py), py)
                .and_then(extract)
                .map_err(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::debug!("Export / Import Device: {name} raised: {}", e.value(py));
                    let shown = e.value(py).to_string();
                    if let Ok(kind) = e.get_type(py).qualname() {
                        LAST_RAISED.with(|last| {
                            *last.borrow_mut() = Some((kind.to_string(), shown.clone()))
                        });
                    }
                    shown
                })
        })
    }

    fn string(
        &self,
        name: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> Bound<'py, pyo3::types::PyTuple>,
    ) -> Result<String, String> {
        self.call(
            name,
            |b, py| b.call_method1(name, args(py)),
            |v| v.extract(),
        )
    }

    fn json(
        &self,
        name: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> Bound<'py, pyo3::types::PyTuple>,
    ) -> Result<Json, String> {
        let text = self.string(name, args)?;
        gremlin_core::pyjson::parse(&text).map_err(|e| format!("{name}: bad JSON ({e})"))
    }

    fn flag(
        &self,
        name: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> Bound<'py, pyo3::types::PyTuple>,
    ) -> Result<bool, String> {
        self.call(
            name,
            |b, py| b.call_method1(name, args(py)),
            |v| v.extract(),
        )
    }

    fn unit(
        &self,
        name: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> Bound<'py, pyo3::types::PyTuple>,
    ) -> Result<(), String> {
        self.call(name, |b, py| b.call_method1(name, args(py)), |_| Ok(()))
    }

    fn built(
        &self,
        name: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> Bound<'py, pyo3::types::PyTuple>,
    ) -> Result<crate::device_pack_window::Assembled, String> {
        use crate::device_pack_window::Assembled;
        self.call(
            name,
            |b, py| b.call_method1(name, args(py)),
            |v| {
                let (refused, handle): (Option<String>, u64) = v.extract()?;
                Ok(match refused {
                    Some(text) => Assembled::Refused(text),
                    None => Assembled::Built(handle),
                })
            },
        )
    }
}

fn tup<'py>(
    py: Python<'py>,
    items: impl pyo3::IntoPyObject<
        'py,
        Target = pyo3::types::PyTuple,
        Output = Bound<'py, pyo3::types::PyTuple>,
    >,
) -> Bound<'py, pyo3::types::PyTuple> {
    items
        .into_pyobject(py)
        .unwrap_or_else(|_| unreachable!("a tuple of text and numbers"))
}

fn doc_json(doc: &serde_json::Map<String, Json>) -> String {
    Json::Object(doc.clone()).to_string()
}

impl crate::device_pack_window::PackBackend for PyPackBackend {
    fn is_file(&self, path: &str) -> Result<bool, String> {
        self.flag("is_file", |py| tup(py, (path,)))
    }
    fn is_inside(&self, path: &str) -> Result<bool, String> {
        self.flag("is_inside", |py| tup(py, (path,)))
    }
    fn export_dir(&self) -> Result<String, String> {
        self.string("export_dir", |py| tup(py, ()))
    }
    fn shown_name_of(&self, name: &str, guid: &str) -> Result<String, String> {
        self.string("shown_name_of", |py| tup(py, (name, guid)))
    }
    fn folder_name_for(&self, shown: &str) -> Result<String, String> {
        self.string("folder_name_for", |py| tup(py, (shown,)))
    }
    fn known_devices(&self) -> Result<Vec<serde_json::Map<String, Json>>, String> {
        match self.json("known_devices", |py| tup(py, ()))? {
            Json::Array(rows) => Ok(rows
                .into_iter()
                .filter_map(|r| r.as_object().cloned())
                .collect()),
            _ => Ok(Vec::new()),
        }
    }
    fn module_file(&self, name: &str, guid: &str) -> Result<String, String> {
        self.string("module_file", |py| tup(py, (name, guid)))
    }
    fn damage_of(&self, path: &str) -> Result<String, String> {
        self.string("damage_of", |py| tup(py, (path,)))
    }
    fn match_device(
        &self,
        name: &str,
        guid: Option<&str>,
    ) -> Result<Option<serde_json::Map<String, Json>>, String> {
        Ok(self
            .json("match_device", |py| tup(py, (name, guid)))?
            .as_object()
            .cloned())
    }
    fn export_refusal(&self, path: &str) -> Result<String, String> {
        self.string("export_refusal", |py| tup(py, (path,)))
    }
    fn read_module(&self, path: &str) -> Result<serde_json::Map<String, Json>, String> {
        Ok(self
            .json("read_module", |py| tup(py, (path,)))?
            .as_object()
            .cloned()
            .unwrap_or_default())
    }
    fn file_size(&self, path: &str) -> Result<u64, String> {
        self.call(
            "file_size",
            |b, _| b.call_method1("file_size", (path,)),
            |v| v.extract(),
        )
    }
    fn shown_photo_ref(
        &self,
        name: &str,
        guid: &str,
        doc: &serde_json::Map<String, Json>,
    ) -> Result<String, String> {
        self.string("shown_photo_ref", |py| tup(py, (name, guid, doc_json(doc))))
    }
    fn named_refs(&self, doc: &serde_json::Map<String, Json>) -> Result<Vec<String>, String> {
        self.call(
            "named_refs",
            |b, _| b.call_method1("named_refs", (doc_json(doc),)),
            |v| v.extract(),
        )
    }
    fn resolve(&self, name: &str, guid: &str, reference: &str) -> Result<Option<String>, String> {
        self.call(
            "resolve",
            |b, _| b.call_method1("resolve", (name, guid, reference)),
            |v| v.extract(),
        )
    }
    fn profile_inputs(&self, guid: &str) -> Result<Option<Vec<(String, bool)>>, String> {
        self.call(
            "profile_inputs",
            |b, _| b.call_method1("profile_inputs", (guid,)),
            |v| v.extract(),
        )
    }
    fn describe_zip(&self, path: &str) -> Result<Json, String> {
        self.json("describe_zip", |py| tup(py, (path,)))
    }
    fn apply_zip(
        &self,
        path: &str,
        target: &str,
        chosen: &serde_json::Map<String, Json>,
        guid: &str,
    ) -> Result<Json, String> {
        self.json("apply_zip", |py| {
            tup(py, (path, target, doc_json(chosen), guid))
        })
    }
    fn import_as_new(
        &self,
        path: &str,
        target: &str,
        chosen: &serde_json::Map<String, Json>,
    ) -> Result<Json, String> {
        self.json("import_as_new", |py| {
            tup(py, (path, target, doc_json(chosen)))
        })
    }
    fn preview_import(
        &self,
        path: &str,
        target: &str,
        chosen: &serde_json::Map<String, Json>,
        guid: &str,
    ) -> Result<Json, String> {
        self.json("preview_import", |py| {
            tup(py, (path, target, doc_json(chosen), guid))
        })
    }
    fn preview_new(
        &self,
        path: &str,
        target: &str,
        chosen: &serde_json::Map<String, Json>,
    ) -> Result<Json, String> {
        self.json("preview_new", |py| {
            tup(py, (path, target, doc_json(chosen)))
        })
    }
    fn direction_for(&self, name: &str, guid: &str) -> Result<String, String> {
        self.string("direction_for", |py| tup(py, (name, guid)))
    }
    fn autosave(&self, name: &str, guid: &str, label: &str) -> Result<String, String> {
        self.string("autosave", |py| tup(py, (name, guid, label)))
    }
    fn undo_import(&self, force: bool) -> Result<Json, String> {
        self.json("undo_import", |py| tup(py, (force,)))
    }
    fn drop_import_undo(&self) -> Result<(), String> {
        self.unit("drop_import_undo", |py| tup(py, ()))
    }
    fn drop_preview(&self) -> Result<(), String> {
        self.unit("drop_preview", |py| tup(py, ()))
    }
    fn can_undo_import(&self) -> Result<bool, String> {
        self.flag("can_undo_import", |py| tup(py, ()))
    }
    fn assemble(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &serde_json::Map<String, Json>,
        guid: &str,
    ) -> Result<crate::device_pack_window::Assembled, String> {
        let modes = modes.map(|m| serde_json::to_string(m).unwrap_or_default());
        self.built("assemble", |py| {
            tup(py, (name, modes, doc_json(notes), guid))
        })
    }
    fn save_pack(&self, built: u64, dest: &str) -> Result<Json, String> {
        self.json("save_pack", |py| tup(py, (built, dest)))
    }
    fn plan_pack(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &serde_json::Map<String, Json>,
        guid: &str,
    ) -> Result<crate::device_pack_window::Assembled, String> {
        let modes = modes.map(|m| serde_json::to_string(m).unwrap_or_default());
        self.built("plan_pack", |py| {
            tup(py, (name, modes, doc_json(notes), guid))
        })
    }
    fn start_export(
        &self,
        plan: u64,
        dest: &str,
        finish: crate::device_pack_window::Finish,
    ) -> Result<(), String> {
        let me = self.clone();
        let dest = dest.to_owned();
        start_tracked("Export / Import Device export", move || {
            let written = me.write_pack(plan, &dest);
            finish(&me, written);
        })
    }
    fn write_pack(&self, plan: u64, dest: &str) -> Result<Json, String> {
        self.json("write_pack", |py| tup(py, (plan, dest)))
    }
    fn export_failure(&self, dest: &str, fallback: &str) -> Result<String, String> {
        self.string("export_failure", |py| tup(py, (dest, fallback)))
    }
    fn show_folder(&self, folder_url: &str) -> Result<(), String> {
        self.unit("show_folder", |py| tup(py, (folder_url,)))
    }
}

// ---- H15: OSC Monitor, Home OSC card line, Add window text (kept apart from the others) ----

use crate::osc_monitor_window::{CardBackend, Entry as OscEntry, ListenInfo, MonitorBackend};

/// Installs the Python side of the OSC Monitor (09 S138): one object with the methods
/// `recent() -> json list of entries`, `listen(on)`, `hold_open(token)`, `release_open(token)`,
/// `paused_note(address)`, `clear()` and `allow_sender(host) -> str`. Replaces an earlier one.
#[pyfunction]
fn set_osc_monitor_backend(backend: Py<PyAny>) {
    crate::osc_monitor_window::set_monitor_backend(std::sync::Arc::new(PyOscBackend { backend }));
}

/// The OSC traffic log noted a message (the Python listener, on the main thread): `entry` is
/// its JSON; every active `OscMonitorModel` takes it.
#[pyfunction]
fn osc_monitor_note(entry: &str) {
    let json = entry;
    if let Some(entry) = OscEntry::from_json(entry) {
        crate::osc_monitor_model::note(&entry, json);
    }
}

/// Installs the Python side of the Home OSC card line: an object with `listen_info() -> json`.
#[pyfunction]
fn set_osc_card_backend(backend: Py<PyAny>) {
    crate::osc_monitor_window::set_card_backend(std::sync::Arc::new(PyOscBackend { backend }));
}

/// The OSC runtime's listen state changed (`listenChanged`, main thread).
#[pyfunction]
fn osc_card_listen_changed() {
    crate::osc_card_model::listen_changed();
}

/// A message arrived (`incoming`, main thread): its address, the first value tagged
/// (`osc_first_value_json`; "" for none) and the sender's host.
#[pyfunction]
fn osc_card_message(address: &str, first: &str, sender: Option<&str>) {
    crate::osc_card_model::message(address, first, sender);
}

/// The OSC objects' Python side. A raising call is logged as `<slot> raised: <Type>:
/// <message>` and reads as nothing (RUST-H8-SLOT-RAISE: the slot ends, the model keeps its
/// state, like a PySide slot that raised).
struct PyOscBackend {
    backend: Py<PyAny>,
}

impl PyOscBackend {
    fn call<T>(
        &self,
        name: &str,
        default: T,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            run(self.backend.bind(py))
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    let kind = e
                        .get_type(py)
                        .name()
                        .map_or_else(|_| "Exception".to_owned(), |n| n.to_string());
                    log::error!("{name} raised: {kind}: {}", e.value(py));
                    default
                })
        })
    }
}

impl MonitorBackend for PyOscBackend {
    fn recent(&self) -> Vec<OscEntry> {
        let text: String = self.call(
            "OscMonitorModel.active",
            "[]".to_owned(),
            |b| b.call_method0("recent"),
            |v| v.extract(),
        );
        serde_json::from_str::<Vec<serde_json::Value>>(&text)
            .unwrap_or_default()
            .iter()
            .filter_map(|v| OscEntry::from_json(&v.to_string()))
            .collect()
    }

    fn listen(&self, on: bool) {
        self.call(
            "OscMonitorModel.active",
            (),
            |b| b.call_method1("listen", (on,)),
            |_| Ok(()),
        );
    }

    fn hold_open(&self, token: &str) {
        self.call(
            "OscMonitorModel.active",
            (),
            |b| b.call_method1("hold_open", (token,)),
            |_| Ok(()),
        );
    }

    fn release_open(&self, token: &str) {
        self.call(
            "OscMonitorModel.active",
            (),
            |b| b.call_method1("release_open", (token,)),
            |_| Ok(()),
        );
    }

    fn paused_note(&self, address: &str) {
        self.call(
            "OscMonitorModel._on_note",
            (),
            |b| b.call_method1("paused_note", (address,)),
            |_| Ok(()),
        );
    }

    fn clear(&self) {
        self.call(
            "OscMonitorModel.clear",
            (),
            |b| b.call_method0("clear"),
            |_| Ok(()),
        );
    }

    fn allow_sender(&self, host: &str) -> String {
        self.call(
            "OscMonitorModel.allowSender",
            String::new(),
            |b| b.call_method1("allow_sender", (host,)),
            |v| v.extract(),
        )
    }
}

impl CardBackend for PyOscBackend {
    fn listen_info(&self) -> ListenInfo {
        let text: String = self.call(
            "OscCardStatus._on_listen",
            "{}".to_owned(),
            |b| b.call_method0("listen_info"),
            |v| v.extract(),
        );
        ListenInfo::from_json(&text)
    }
}

// ---- H15: OSC Module Setup server section ----------------------------------------------

/// Installs the Python side of OSC's Module Setup Server section: an object with the methods
/// `read_server() -> json`, `read_targets() -> json`, `write_server(json) -> bool`,
/// `write_targets(json) -> bool`, `new_id() -> str`, `add_sender(text) -> json`,
/// `remove_sender(entry) -> json`, `apply_discovery(key, port, announce, find) -> bool`,
/// `found() -> json`, `discovery_available() -> bool`, `pc_addresses() -> json` and
/// `copy_text(text) -> bool`. Replaces an earlier one.
#[pyfunction]
fn set_osc_server_backend(backend: Py<PyAny>) {
    crate::osc_server_window::set_backend(std::sync::Arc::new(PyOscBackend { backend }));
}

/// Python's `oscServerSettingsChanged` / `oscDeviceReloaded`: every `OscServerModel` reads OSC's
/// file again at the end of the current step.
#[pyfunction]
fn osc_server_reload() {
    crate::osc_server_model::reload_all();
}

/// Python's `oscDevicesFound`: every `OscServerModel` reads the found list again.
#[pyfunction]
fn osc_server_found() {
    crate::osc_server_model::found_all();
}

/// JSON as Python wrote it: an int past 64 bits and `NaN` / `Infinity` are held as the core's
/// wide values (`gremlin_core::pyjson`).
fn json_map(text: &str) -> serde_json::Map<String, serde_json::Value> {
    gremlin_core::pyjson::parse(text)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn json_maps(text: &str) -> Vec<serde_json::Map<String, serde_json::Value>> {
    match gremlin_core::pyjson::parse(text) {
        Ok(serde_json::Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_object().cloned())
            .collect(),
        _ => Vec::new(),
    }
}

/// `json.dumps(value)`, held values written as Python writes them.
fn json_text(value: &serde_json::Value) -> String {
    gremlin_core::pyjson::dumps(value, &gremlin_core::pyjson::Style::DEFAULT)
}

fn json_maps_text(maps: &[serde_json::Map<String, serde_json::Value>]) -> String {
    json_text(&serde_json::Value::Array(
        maps.iter()
            .cloned()
            .map(serde_json::Value::Object)
            .collect(),
    ))
}

fn sender_result(text: &str) -> crate::osc_server_window::SenderResult {
    let v = json_map(text);
    crate::osc_server_window::SenderResult {
        ok: v
            .get("ok")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        why: v
            .get("why")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned(),
        error: v
            .get("error")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
    }
}

impl crate::osc_server_window::ServerBackend for PyOscBackend {
    fn take_notices(&self) -> Vec<crate::osc_server_window::Notice> {
        crate::osc_server_model::take_notices()
    }

    fn read_server(&self) -> serde_json::Map<String, serde_json::Value> {
        let text: String = self.call(
            "OscServerModel.reload",
            "{}".to_owned(),
            |b| b.call_method0("read_server"),
            |v| v.extract(),
        );
        json_map(&text)
    }

    fn read_targets(&self) -> Vec<serde_json::Map<String, serde_json::Value>> {
        let text: String = self.call(
            "OscServerModel.reload",
            "[]".to_owned(),
            |b| b.call_method0("read_targets"),
            |v| v.extract(),
        );
        json_maps(&text)
    }

    fn write_server(&self, settings: &serde_json::Map<String, serde_json::Value>) -> bool {
        let text = json_text(&serde_json::Value::Object(settings.clone()));
        self.call(
            "OscServerModel.setValue",
            false,
            |b| b.call_method1("write_server", (text,)),
            |v| v.extract(),
        )
    }

    fn write_targets(&self, targets: &[serde_json::Map<String, serde_json::Value>]) -> bool {
        let text = json_maps_text(targets);
        self.call(
            "OscServerModel.addTarget",
            false,
            |b| b.call_method1("write_targets", (text,)),
            |v| v.extract(),
        )
    }

    fn new_id(&self) -> String {
        self.call(
            "OscServerModel.addTarget",
            String::new(),
            |b| b.call_method0("new_id"),
            |v| v.extract(),
        )
    }

    fn add_sender(&self, text: &str) -> crate::osc_server_window::SenderResult {
        let answer: String = self.call(
            "OscServerModel.addSender",
            "{}".to_owned(),
            |b| b.call_method1("add_sender", (text,)),
            |v| v.extract(),
        );
        sender_result(&answer)
    }

    fn remove_sender(&self, entry: &str) -> crate::osc_server_window::SenderResult {
        let answer: String = self.call(
            "OscServerModel.removeSender",
            "{}".to_owned(),
            |b| b.call_method1("remove_sender", (entry,)),
            |v| v.extract(),
        );
        sender_result(&answer)
    }

    fn apply_discovery(&self, key: &str, port: &str, announce: bool, find: bool) -> bool {
        self.call(
            "OscServerModel.setValue",
            false,
            |b| b.call_method1("apply_discovery", (key, port, announce, find)),
            |v| v.extract(),
        )
    }

    fn found(&self) -> Vec<crate::osc_server_window::Found> {
        let text: String = self.call(
            "OscServerModel.refreshFound",
            "[]".to_owned(),
            |b| b.call_method0("found"),
            |v| v.extract(),
        );
        json_maps(&text)
            .iter()
            .map(|d| crate::osc_server_window::Found {
                name: d
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                host: d
                    .get("host")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                port: d
                    .get("port")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(0),
            })
            .collect()
    }

    fn discovery_available(&self) -> bool {
        self.call(
            "OscServerModel.discoveryAvailable",
            false,
            |b| b.call_method0("discovery_available"),
            |v| v.extract(),
        )
    }

    fn pc_addresses(&self) -> Vec<String> {
        let text: String = self.call(
            "OscServerModel.refreshPcAddresses",
            "[]".to_owned(),
            |b| b.call_method0("pc_addresses"),
            |v| v.extract(),
        );
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn copy_text(&self, text: &str) -> bool {
        self.call(
            "OscServerModel.copyText",
            false,
            |b| b.call_method1("copy_text", (text,)),
            |v| v.extract(),
        )
    }
}

// ---- H15: OSC Companion setup check -----------------------------------------------------

/// Installs the Python side of the Companion setup check: an object with `check() -> json
/// list of lines` and `trace_lines(json)`. Replaces an earlier one.
#[pyfunction]
fn set_osc_companion_backend(backend: Py<PyAny>) {
    crate::osc_companion_window::set_backend(std::sync::Arc::new(PyOscBackend { backend }));
}

impl crate::osc_companion_window::CompanionBackend for PyOscBackend {
    fn check(&self) -> Vec<serde_json::Value> {
        let text: String = self.call(
            "OscCompanionCheck.run",
            "[]".to_owned(),
            |b| b.call_method0("check"),
            |v| v.extract(),
        );
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn trace_lines(&self, lines: &[serde_json::Value]) {
        let text = serde_json::Value::Array(lines.to_vec()).to_string();
        self.call(
            "OscCompanionCheck.run",
            (),
            |b| b.call_method1("trace_lines", (text,)),
            |_| Ok(()),
        );
    }
}

// ---- H15: OSC Module Setup Feedback section ---------------------------------------------

/// Installs the Python side of OSC's Module Setup Feedback section: an object with
/// `read_server()`, `read_feedback()`, `read_targets()` (JSON), `write_server(json) -> bool`,
/// `write_feedback(json) -> bool`, `new_row() -> json`, `check_pattern(address) -> str`,
/// `vjoy_ids() -> json`, `companion_target(targets json) -> str` ("" when the file can't be
/// written), `logical_choices()`, `osc_choices()` and `action_choices()` (JSON lists).
#[pyfunction]
fn set_osc_feedback_backend(backend: Py<PyAny>) {
    crate::osc_feedback_window::set_backend(std::sync::Arc::new(PyOscBackend { backend }));
}

/// Python's `oscFeedbackChanged`, `oscServerSettingsChanged` and `oscDeviceReloaded`: every
/// `OscFeedbackModel` reads OSC's file again at the end of the current step.
#[pyfunction]
fn osc_feedback_reload() {
    crate::osc_feedback_model::reload_all();
}

/// Python's `logicalDeviceModified`: every `OscFeedbackModel` announces `changed`.
#[pyfunction]
fn osc_feedback_logical() {
    crate::osc_feedback_model::logical_all();
}

impl PyOscBackend {
    fn text_call(&self, slot: &str, default: &str, method: &str) -> String {
        self.call(
            slot,
            default.to_owned(),
            |b| b.call_method0(method),
            |v| v.extract(),
        )
    }
}

impl crate::osc_feedback_window::FeedbackBackend for PyOscBackend {
    fn take_notices(&self) -> Vec<crate::osc_feedback_window::Notice> {
        crate::osc_feedback_model::take_notices()
    }

    fn read_server(&self) -> serde_json::Map<String, serde_json::Value> {
        json_map(&self.text_call("OscFeedbackModel.reload", "{}", "read_server"))
    }

    fn read_feedback(&self) -> Vec<serde_json::Map<String, serde_json::Value>> {
        json_maps(&self.text_call("OscFeedbackModel.reload", "[]", "read_feedback"))
    }

    fn read_targets(&self) -> Vec<serde_json::Map<String, serde_json::Value>> {
        json_maps(&self.text_call("OscFeedbackModel.reload", "[]", "read_targets"))
    }

    fn write_server(&self, settings: &serde_json::Map<String, serde_json::Value>) -> bool {
        let text = json_text(&serde_json::Value::Object(settings.clone()));
        self.call(
            "OscFeedbackModel.setSetting",
            false,
            |b| b.call_method1("write_server", (text,)),
            |v| v.extract(),
        )
    }

    fn write_feedback(&self, rows: &[serde_json::Map<String, serde_json::Value>]) -> bool {
        let text = json_maps_text(rows);
        self.call(
            "OscFeedbackModel._write",
            false,
            |b| b.call_method1("write_feedback", (text,)),
            |v| v.extract(),
        )
    }

    fn new_row(&self) -> serde_json::Map<String, serde_json::Value> {
        json_map(&self.text_call("OscFeedbackModel.addRow", "{}", "new_row"))
    }

    fn check_pattern(&self, address: &str) -> String {
        self.call(
            "OscFeedbackModel.check_address",
            String::new(),
            |b| b.call_method1("check_pattern", (address,)),
            |v| v.extract(),
        )
    }

    fn vjoy_ids(&self) -> Vec<i64> {
        let text = self.text_call("OscFeedbackModel.vjoyChoices", "[]", "vjoy_ids");
        let ids: Vec<i64> = serde_json::from_str(&text).unwrap_or_default();
        if ids.is_empty() {
            (1..=16).collect()
        } else {
            ids
        }
    }

    fn companion_target(
        &self,
        targets: &[serde_json::Map<String, serde_json::Value>],
    ) -> Option<String> {
        let text = json_maps_text(targets);
        let id: String = self.call(
            "OscFeedbackModel.addTemplateRow",
            String::new(),
            |b| b.call_method1("companion_target", (text,)),
            |v| v.extract(),
        );
        if id.is_empty() {
            None
        } else {
            Some(id)
        }
    }

    fn logical_choices(&self) -> Vec<serde_json::Value> {
        serde_json::from_str(&self.text_call(
            "OscFeedbackModel.logicalChoices",
            "[]",
            "logical_choices",
        ))
        .unwrap_or_default()
    }

    fn osc_choices(&self) -> Vec<serde_json::Value> {
        serde_json::from_str(&self.text_call("OscFeedbackModel.oscChoices", "[]", "osc_choices"))
            .unwrap_or_default()
    }

    fn action_choices(&self) -> Vec<serde_json::Value> {
        serde_json::from_str(&self.text_call(
            "OscFeedbackModel.actionChoices",
            "[]",
            "action_choices",
        ))
        .unwrap_or_default()
    }
}

// ---- H17: the vJoy Viewer (kept apart from the other screens' blocks) -----------------------

/// Installs the Python side of the vJoy Viewer (02 S122): one object with the methods
/// `device_rows() -> list[(guid, name, device_name, pair_label, dest_empty)]`,
/// `mapped_rows(guid, device_name, kind) -> list[(identifier, label, vjoy_id, vjoy_input,
/// vjoy_label, vjoy_guid, dest_claimed)]` (kind "axis" or "button"), `hardware_key(guid) ->
/// str | None`, `watched_vjoy(guid) -> list[(guid key, vjoy id)]`, `gremlin_running() -> bool`
/// and `vjoy_state(vjoy_id) -> list[(kind, number, value)]`. Replaces an earlier one.
#[pyfunction]
fn set_viewer_backend(backend: Py<PyAny>) {
    crate::input_viewer_window::set_backend(std::sync::Arc::new(PyViewerBackend { backend }));
}

/// Python's signal hub or the device list told the viewer's models something changed: 0
/// bindingsChanged, 1 configChanged, 2 deviceNamesChanged, 3 a device change, 4
/// logicalDeviceModified.
#[pyfunction]
fn viewer_notice(kind: i32) {
    crate::input_viewer_model::notice(kind);
}

/// An input module event for the viewer's live cards (any thread): the event's device key
/// (`guid_key`), "axis" / "button" / "hat" / other, its number (None when it is not one), an
/// axis value, a button's state, the hat value as ("pair", a, b) / ("pair_bad", ..) /
/// ("neutral", ..) / ("other", ..) and whether the connection is a queued one (Python's, when
/// the input thread is not inline; otherwise the call is direct on the Qt thread).
#[pyfunction]
#[pyo3(signature = (device_key, kind, identifier, value, pressed, hat, hat_a, hat_b, queued = false))]
#[allow(clippy::too_many_arguments)]
fn viewer_event(
    device_key: &str,
    kind: &str,
    identifier: Option<i64>,
    value: Option<f64>,
    pressed: Option<bool>,
    hat: &str,
    hat_a: f64,
    hat_b: f64,
    queued: bool,
) {
    crate::input_viewer_model::event(
        device_key, kind, identifier, value, pressed, hat, hat_a, hat_b, queued,
    );
}

/// An input module event for the live device states (any thread): the event's device key
/// (`guid_key`), its device as UUID text ("" when it has none), "axis" / "button" / "hat" /
/// other, its number as `int()` reads it (None when it is not one), the number as arithmetic
/// reads it ("int", "float" with its value, or "error" with Python's `Type: message`), an
/// axis value (None when none), a button's state, a hat's (x, y) and whether the connection
/// is a queued one.
#[pyfunction]
#[pyo3(signature = (device_key, device_uuid, kind, identifier, number_kind, number, number_error, value, pressed, hat_x, hat_y, queued = false))]
#[allow(clippy::too_many_arguments)]
fn viewer_live_event(
    device_key: &str,
    device_uuid: &str,
    kind: &str,
    identifier: Option<i64>,
    number_kind: &str,
    number: f64,
    number_error: &str,
    value: Option<f64>,
    pressed: bool,
    hat_x: i64,
    hat_y: i64,
    queued: bool,
) {
    crate::input_viewer_model::live_event(
        device_key,
        device_uuid,
        kind,
        identifier,
        (number_kind, number, number_error),
        value,
        pressed,
        (hat_x, hat_y),
        queued,
    );
}

/// A Run started or stopped (`code_runner.run_control()`): every live device state asks
/// again whether it is locked, queued when Python's connection was.
#[pyfunction]
#[pyo3(signature = (queued = false))]
fn viewer_run_changed(queued: bool) {
    crate::input_viewer_model::run_changed(queued);
}

/// [`ViewerBackend`] over one Python object. A raising call is logged and reads as nothing (the
/// Python models let the exception go to Qt, which printed it and went on).
struct PyViewerBackend {
    backend: Py<PyAny>,
}

impl PyViewerBackend {
    fn call<T>(
        &self,
        name: &str,
        default: T,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>, Python<'py>) -> PyResult<Bound<'py, PyAny>>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            // The claimed lists dropped since the last call: Python forgets their devices
            // first (this call holds the GIL; a live list's entry is never touched).
            let gone = crate::input_viewer_window::take_dropped();
            if !gone.is_empty() {
                if let Err(e) = self.backend.bind(py).call_method1("forget_owners", (gone,)) {
                    log::error!("vJoy Viewer: forget_owners raised: {}", e.value(py));
                }
            }
            run(self.backend.bind(py), py)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!("vJoy Viewer: {name} raised: {}", e.value(py));
                    default
                })
        })
    }
}

impl ViewerBackend for PyViewerBackend {
    fn device_rows(&self) -> Vec<DeviceRow> {
        self.call(
            "device_rows",
            Vec::new(),
            |b, _| b.call_method0("device_rows"),
            |v| {
                v.extract::<Vec<(String, String, String, String, bool)>>()
                    .map(|rows| {
                        rows.into_iter()
                            .map(
                                |(guid, name, device_name, pair_label, dest_empty)| DeviceRow {
                                    guid,
                                    name,
                                    device_name,
                                    pair_label,
                                    dest_empty,
                                },
                            )
                            .collect()
                    })
            },
        )
    }

    fn mapped_rows(&self, guid: &str, device_name: &str, kind: ViewerKind) -> Vec<MappedRow> {
        let word = match kind {
            ViewerKind::Axis => "axis",
            ViewerKind::Button => "button",
        };
        self.call(
            "mapped_rows",
            Vec::new(),
            |b, _| b.call_method1("mapped_rows", (guid, device_name, word)),
            |v| {
                v.extract::<Vec<(i64, String, i64, i64, String, String, bool)>>()
                    .map(|rows| {
                        rows.into_iter()
                            .map(
                                |(
                                    identifier,
                                    label,
                                    vjoy_id,
                                    vjoy_input,
                                    vjoy_label,
                                    vjoy_guid,
                                    dest_claimed,
                                )| MappedRow {
                                    identifier,
                                    label,
                                    vjoy_id,
                                    vjoy_input,
                                    vjoy_label,
                                    vjoy_guid,
                                    dest_claimed,
                                },
                            )
                            .collect()
                    })
            },
        )
    }

    fn hardware_key(&self, guid: &str) -> Option<String> {
        self.call(
            "hardware_key",
            None,
            |b, _| b.call_method1("hardware_key", (guid,)),
            |v| v.extract(),
        )
    }

    fn watched_vjoy(&self, guid: &str) -> Vec<(String, i64)> {
        self.call(
            "watched_vjoy",
            Vec::new(),
            |b, _| b.call_method1("watched_vjoy", (guid,)),
            |v| v.extract(),
        )
    }

    fn gremlin_running(&self) -> bool {
        self.call(
            "gremlin_running",
            false,
            |b, _| b.call_method0("gremlin_running"),
            |v| v.extract(),
        )
    }

    fn vjoy_state(&self, vjoy_id: i64) -> Vec<(String, i64, f64)> {
        self.call(
            "vjoy_state",
            Vec::new(),
            |b, _| b.call_method1("vjoy_state", (vjoy_id,)),
            |v| v.extract(),
        )
    }
    fn viewer_device_rows(&self) -> Vec<ViewerRow> {
        self.call(
            "viewer_device_rows",
            Vec::new(),
            |b, _| b.call_method0("viewer_device_rows"),
            |v| {
                v.extract::<Vec<(String, String, String, bool)>>()
                    .map(|rows| {
                        rows.into_iter()
                            .map(|(guid, name, pair_label, mapped)| ViewerRow {
                                guid,
                                name,
                                pair_label,
                                mapped,
                            })
                            .collect()
                    })
            },
        )
    }

    fn plugged_in(&self, guid: &str, name: &str) -> bool {
        self.call(
            "plugged_in",
            false,
            |b, _| b.call_method1("plugged_in", (guid, name)),
            |v| v.extract(),
        )
    }

    fn read_device(&self, owner: u64, guid: &str) -> Option<DeviceShape> {
        self.call(
            "read_device",
            None,
            |b, _| b.call_method1("read_device", (owner, guid)),
            |v| {
                v.extract::<Option<(Vec<i64>, i64, i64, i64)>>()
                    .map(|shape| {
                        shape.map(
                            |(axis_ids, axis_count, button_count, hat_count)| DeviceShape {
                                axis_ids,
                                axis_count,
                                button_count,
                                hat_count,
                            },
                        )
                    })
            },
        )
    }

    fn claim_rows(
        &self,
        owner: u64,
        device_name: &str,
        guid: &str,
    ) -> Option<Vec<(String, i64, String)>> {
        self.call(
            "claim_rows",
            None,
            |b, _| b.call_method1("claim_rows", (owner, device_name, guid)),
            |v| v.extract(),
        )
    }

    fn description(&self, owner: u64, guid: &str, kind: &str, hw_id: i64, mode: &str) -> String {
        self.call(
            "description",
            String::new(),
            |b, _| b.call_method1("description", (owner, guid, kind, hw_id, mode)),
            |v| v.extract(),
        )
    }

    fn live_device(&self, guid: &str, incoming: &str) -> Option<LiveDevice> {
        self.call(
            "live_device",
            None,
            |b, _| b.call_method1("live_device", (guid, incoming)),
            |v| {
                v.extract::<Option<(i64, Vec<i64>, Vec<(i64, i64)>, i64, i64, String)>>()
                    .map(|dev| {
                        dev.map(
                            |(axis_count, axis_ids, lookup, button_count, hat_count, uuid)| {
                                LiveDevice {
                                    axis_count,
                                    axis_ids,
                                    lookup,
                                    button_count,
                                    hat_count,
                                    uuid,
                                }
                            },
                        )
                    })
            },
        )
    }

    fn resolve_vjoy(&self, device_name: &str, guid: &str) -> i64 {
        self.call(
            "resolve_vjoy",
            0,
            |b, _| b.call_method1("resolve_vjoy", (device_name, guid)),
            |v| v.extract(),
        )
    }

    fn vjoy_held(&self, vjoy_id: i64) -> bool {
        self.call(
            "vjoy_held",
            false,
            |b, _| b.call_method1("vjoy_held", (vjoy_id,)),
            |v| v.extract(),
        )
    }

    fn vjoy_hat_state(&self, vjoy_id: i64) -> Vec<StateEntry> {
        self.call(
            "vjoy_hat_state",
            Vec::new(),
            |b, _| b.call_method1("vjoy_hat_state", (vjoy_id,)),
            |v| {
                v.extract::<Vec<(String, i64, f64, i64, i64, bool)>>()
                    .map(|rows| {
                        rows.into_iter()
                            .map(|(kind, id, value, hx, hy, present)| StateEntry {
                                kind,
                                id,
                                value,
                                hat: (hx, hy),
                                present,
                            })
                            .collect()
                    })
            },
        )
    }

    fn assert_main(&self, what: &str) -> Option<String> {
        self.call(
            "assert_main",
            None,
            |b, _| b.call_method1("assert_main", (what,)),
            |v| v.extract(),
        )
    }

    fn runtime_active(&self) -> bool {
        self.call(
            "runtime_active",
            false,
            |b, _| b.call_method0("runtime_active"),
            |v| v.extract(),
        )
    }
}

// --- H24 (binding pages) ---

/// Installs the Python side of `EditLock` (06 S13): `locked()` is
/// `gremlin.binding_summary.editing_locked`, `owner()` the `QObject*` address of
/// `Backend.instance` (0 when there is none). Replaces an earlier one.
#[pyfunction]
fn set_edit_lock_backend(locked: Py<PyAny>, owner: Py<PyAny>) {
    crate::binding_catalog::set_backend(std::sync::Arc::new(PyEditLockBackend { locked, owner }));
}

/// [`crate::binding_catalog::EditLockBackend`] over two Python callables. A raising call is
/// logged; it reads as unlocked (Python's property let the exception go to QML, which read no
/// value: falsy) and as no owner (Python's lock then followed nothing).
struct PyEditLockBackend {
    locked: Py<PyAny>,
    owner: Py<PyAny>,
}

impl crate::binding_catalog::EditLockBackend for PyEditLockBackend {
    fn locked(&self) -> bool {
        with_gil(|py| {
            self.locked
                .call0(py)
                .and_then(|v| v.bind(py).is_truthy())
                .unwrap_or_else(|e| {
                    log::error!("EditLock: locked failed: {e}");
                    false
                })
        })
    }

    fn owner(&self) -> usize {
        with_gil(|py| {
            self.owner
                .call0(py)
                .and_then(|v| v.extract::<usize>(py))
                .unwrap_or_else(|e| {
                    log::error!("EditLock: owner failed: {e}");
                    0
                })
        })
    }
}

// --- H24 part A: the binding pages' profile backend ---

/// An input key as the profile backend takes it: `(device, type name, id, mode)`.
pub(crate) type PyKey = (String, &'static str, i64, String);

pub(crate) fn py_key(key: &crate::binding_pages::control_layout::InputKey) -> PyKey {
    (
        key.device.clone(),
        key.kind.name(),
        key.id,
        key.mode.clone(),
    )
}

fn rust_key(
    (device, kind, id, mode): (String, String, i64, String),
) -> Option<crate::binding_pages::control_layout::InputKey> {
    crate::binding_pages::qt_base::input_key(device, &kind, id, mode)
}

/// The binding pages' questions to the open profile ([`ProfileAccess`]) and the program's side
/// of a page model ([`LayoutHost`]) over one Python object
/// (`gremlin.ui.rust_install._LayoutProfileBackend`), for the device `guid`. A call that
/// raises where Python's model let the exception reach the slot returns it as a
/// [`Raise`](crate::binding_pages::control_layout::Raise) (class name, `str(exc)`); elsewhere
/// it is logged and reads as nothing.
///
/// [`ProfileAccess`]: crate::binding_pages::control_layout::ProfileAccess
/// [`LayoutHost`]: crate::binding_pages::qt_base::LayoutHost
pub(crate) struct PyLayoutProfile {
    backend: Py<PyAny>,
    /// The page's device; the Device Bindings page follows its device (`set_guid`).
    guid: std::sync::Mutex<String>,
}

impl PyLayoutProfile {
    pub(crate) fn new(backend: Py<PyAny>, guid: &str) -> Self {
        Self {
            backend,
            guid: std::sync::Mutex::new(guid.to_owned()),
        }
    }

    fn guid(&self) -> String {
        self.guid.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The page shows another device (its uuid text).
    // TEMP (TMP-651): removed at J3 (the pyext bridge goes with the hybrid)
    #[allow(dead_code, reason = "hybrid only: no pyext caller is left (TMP-651)")]
    pub(crate) fn set_guid(&self, guid: &str) {
        guid.clone_into(&mut self.guid.lock().unwrap_or_else(|e| e.into_inner()));
    }

    pub(crate) fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!("Binding page: {name} raised: {}", e.value(py));
                    default
                })
        })
    }

    pub(crate) fn call_res<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> crate::binding_pages::control_layout::Res<T> {
        with_gil(|py| {
            let result = self.backend.bind(py).call_method1(name, args);
            match result.and_then(extract) {
                Ok(v) => Ok(v),
                Err(e) => {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    let kind = e
                        .get_type(py)
                        .name()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|_| "Exception".into());
                    let message = e.value(py).str().map(|s| s.to_string()).unwrap_or_default();
                    Err(crate::binding_pages::control_layout::Raise::new(
                        &kind, &message,
                    ))
                }
            }
        })
    }

    fn json_of(v: &Bound<'_, PyAny>) -> PyResult<Option<serde_json::Value>> {
        let text: Option<String> = v.extract()?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
    }

    fn draft_info(
        v: Bound<'_, PyAny>,
    ) -> PyResult<crate::binding_pages::control_layout::DraftInfo> {
        let (whole, sequences, fingerprint, mode): (bool, usize, String, String) = v.extract()?;
        Ok(crate::binding_pages::control_layout::DraftInfo {
            whole,
            sequences,
            fingerprint,
            mode,
        })
    }
}

impl crate::binding_pages::control_layout::ProfileAccess for PyLayoutProfile {
    fn has_profile(&self) -> bool {
        self.call("has_profile", (), false, |v| v.extract())
    }
    fn editing_locked(&self) -> bool {
        self.call("editing_locked", (), false, |v| v.extract())
    }
    fn mode_names(&self) -> Vec<String> {
        self.call("mode_names", (), Vec::new(), |v| v.extract())
    }
    fn device_bound_modes(&self) -> Vec<String> {
        self.call(
            "device_bound_modes",
            (self.guid().as_str(),),
            Vec::new(),
            |v| v.extract(),
        )
    }
    fn find_input(
        &self,
        guid: &str,
        kind: gremlin_core::event::InputType,
        id: i64,
        mode: &str,
    ) -> Option<crate::binding_pages::control_layout::InputKey> {
        self.call("find_input", (guid, kind.name(), id, mode), None, |v| {
            v.extract::<Option<(String, String, i64, String)>>()
        })
        .and_then(rust_key)
    }
    fn create_input(
        &mut self,
        guid: &str,
        kind: gremlin_core::event::InputType,
        id: i64,
        mode: &str,
    ) -> Option<crate::binding_pages::control_layout::InputKey> {
        self.call("create_input", (guid, kind.name(), id, mode), None, |v| {
            v.extract::<Option<(String, String, i64, String)>>()
        })
        .and_then(rust_key)
    }
    fn sequences(
        &self,
        real: Option<&crate::binding_pages::control_layout::InputKey>,
    ) -> Vec<(usize, String, String)> {
        self.call("sequences", (real.map(py_key),), Vec::new(), |v| {
            v.extract()
        })
    }
    fn leaves(
        &self,
        real: Option<&crate::binding_pages::control_layout::InputKey>,
    ) -> Vec<crate::binding_pages::control_layout::Leaf> {
        self.call("leaves", (real.map(py_key),), Vec::new(), |v| v.extract())
    }
    fn scan(
        &self,
        real: Option<&crate::binding_pages::control_layout::InputKey>,
    ) -> crate::binding_pages::control_layout::InputScan {
        type Scan = (
            std::collections::BTreeMap<usize, String>,
            i64,
            Vec<String>,
            bool,
        );
        let (cant, not_found, devices, condition): Scan =
            self.call("scan", (real.map(py_key),), Default::default(), |v| {
                v.extract()
            });
        crate::binding_pages::control_layout::InputScan {
            cant,
            not_found,
            devices,
            condition,
        }
    }
    fn sequence_count(&self, real: &crate::binding_pages::control_layout::InputKey) -> usize {
        self.call("sequence_count", (py_key(real),), 0, |v| v.extract())
    }
    fn snapshot(
        &self,
        real: &crate::binding_pages::control_layout::InputKey,
    ) -> Option<serde_json::Value> {
        self.call("snapshot", (py_key(real),), None, |v| Self::json_of(&v))
    }
    fn restore_input(
        &mut self,
        key: &crate::binding_pages::control_layout::InputKey,
        side: &Option<serde_json::Value>,
        check_only: bool,
    ) -> crate::binding_pages::control_layout::Res<()> {
        let side = side.as_ref().map(serde_json::Value::to_string);
        self.call_res("restore_input", (py_key(key), side, check_only), |_| Ok(()))
    }
    fn remove_binding(
        &mut self,
        real: &crate::binding_pages::control_layout::InputKey,
        index: usize,
    ) -> crate::binding_pages::control_layout::Res<()> {
        self.call_res("remove_binding", (py_key(real), index), |_| Ok(()))
    }
    fn device_inputs(&self) -> Vec<crate::binding_pages::control_layout::InputKey> {
        let keys: Vec<(String, String, i64, String)> =
            self.call("device_inputs", (self.guid().as_str(),), Vec::new(), |v| {
                v.extract()
            });
        keys.into_iter().filter_map(rust_key).collect()
    }
    fn drop_inputs(&mut self, keys: &[crate::binding_pages::control_layout::InputKey]) {
        let keys: Vec<PyKey> = keys.iter().map(py_key).collect();
        self.call("drop_inputs", (self.guid().as_str(), keys), (), |_| Ok(()));
    }
    fn draft_open(
        &mut self,
        real: Option<&crate::binding_pages::control_layout::InputKey>,
        seq: Option<usize>,
        key: &crate::binding_pages::control_layout::InputKey,
        blank: bool,
    ) -> crate::binding_pages::control_layout::Res<crate::binding_pages::control_layout::DraftInfo>
    {
        self.call_res(
            "draft_open",
            (real.map(py_key), seq, py_key(key), blank),
            Self::draft_info,
        )
    }
    fn draft_reopen(
        &mut self,
        real: &crate::binding_pages::control_layout::InputKey,
        only: Option<usize>,
    ) -> crate::binding_pages::control_layout::Res<crate::binding_pages::control_layout::DraftInfo>
    {
        self.call_res("draft_reopen", (py_key(real), only), Self::draft_info)
    }
    fn draft_state(&self) -> Option<(usize, String)> {
        self.call("draft_state", (), None, |v| v.extract())
    }
    fn draft_commit(
        &mut self,
        real: &crate::binding_pages::control_layout::InputKey,
        place: Option<i64>,
    ) -> crate::binding_pages::control_layout::Res<i64> {
        self.call_res("draft_commit", (py_key(real), place), |v| v.extract())
    }
    fn draft_discard(&mut self) {
        self.call("draft_discard", (), (), |_| Ok(()));
    }
}

impl crate::binding_pages::qt_base::LayoutHost for PyLayoutProfile {
    fn make_pane_model(&self, model: usize) -> usize {
        self.call("make_pane_model", (model,), 0, |v| v.extract())
    }
    fn drop_pane_model(&self, pane: usize) {
        self.call("drop_pane_model", (pane,), (), |_| Ok(()));
    }
    fn notify(&self, title: &str, text: &str) {
        self.call("notify", (title, text), (), |_| Ok(()));
    }
    fn actions_changed(&self) {
        self.call("actions_changed", (), (), |_| Ok(()));
    }
    fn mode_renamed(&self, old: &str, new: &str) {
        self.call("mode_renamed", (old, new), (), |_| Ok(()));
    }
}

/// Test hook (the smoke test): a parentless `ControlLayoutModel` over an in-memory layout store
/// (`groups`, `items_json`: `[{kind, id, system_name, group?, second_name?}]`) for the device
/// `guid`, its profile questions and pane model answered by `backend`
/// (`_LayoutProfileBackend`); its `QObject*` address.
#[pyfunction]
fn new_control_layout_test_model(
    backend: Py<PyAny>,
    guid: String,
    groups: Vec<String>,
    items_json: String,
) -> PyResult<usize> {
    use crate::binding_pages::control_layout::ControlLayout;
    use crate::binding_pages::qt_base::{Driver, EventQueue, LayoutDriver, LayoutHost, MemoryPage};
    let items: serde_json::Value = serde_json::from_str(&items_json)
        .map_err(|e| PyRuntimeError::new_err(format!("items_json: {e}")))?;
    let host: std::sync::Arc<dyn LayoutHost> =
        with_gil(|py| std::sync::Arc::new(PyLayoutProfile::new(backend.clone_ref(py), &guid)));
    let profile = PyLayoutProfile::new(backend, &guid);
    let queue = EventQueue::new();
    let page = MemoryPage::new(profile, queue.clone(), &guid, &groups, &items);
    let driver: std::rc::Rc<dyn LayoutDriver> =
        std::rc::Rc::new(Driver::new(ControlLayout::new(page), queue));
    Ok(crate::control_layout_model::new_address(driver, host))
}

/// One of the program's change notices for every live binding-page model, in creation order
/// (`_on_profile`, `_on_mode_renamed(a, b)`, `_on_mode_deleted(a)`, `_on_cant_send`, and the
/// Device Bindings page's own `_on_config_changed`, `_on_devices_changed`, `_on_input_changed`
/// (the index) and `_on_pending` (what, device)). At once on the Qt thread, queued from any other.
#[pyfunction]
fn layout_notice(name: &str, a: &str, b: &str) {
    crate::control_layout_model::deliver_notice(name, a, b);
}

// ---- H23: Device Mapping Editor (kept apart from the other screens' blocks) -----------------

/// Installs the Python side of the Device Mapping Editor's models: one object whose methods
/// are the [`Pairing`](crate::device_map::chips::Pairing) trait's, one Python call each
/// (`_DeviceMapBackend` in `gremlin/ui/rust_install.py`), and its `watch_bindings`, which a
/// mapped-control model calls when it is made (as the Python model did).
#[pyfunction]
fn set_device_map_backend(backend: Py<PyAny>) {
    let backend = std::sync::Arc::new(PyPairing { backend });
    let watcher = backend.clone();
    crate::mapped_model::set_watch(std::sync::Arc::new(move || {
        watcher.run("watch_bindings", ());
    }));
    crate::mapped_model::set_pairing(backend.clone());
    crate::device_map_options_model::set_host(backend);
}

/// Installs the Python side of the Rust HardwareProfile (`_ProfileHardwareBackend` in
/// `gremlin/ui/rust_install.py`): the module store and what the model reads besides it.
#[pyfunction]
fn set_hardware_profile_backend(backend: Py<PyAny>) {
    let store = crate::hardware_store::PyMapStore {
        backend: with_gil(|py| backend.clone_ref(py)),
    };
    crate::hardware_profile_model::set_host(std::sync::Arc::new(PyHardwareHost { store, backend }));
}

/// A new Rust HardwareProfile (H23 slice a: not a QML type yet), as an address for
/// `shiboken6.wrapInstance`; the caller owns it.
#[pyfunction]
fn new_hardware_profile() -> usize {
    crate::hardware_profile_model::new_address()
}

/// Installs the Python side of the Rust DevicePhotoMaker (`_PhotoBackend` in
/// `gremlin/ui/rust_install.py`).
#[pyfunction]
fn set_photo_backend(backend: Py<PyAny>) {
    crate::device_photo_model::set_host(std::sync::Arc::new(PyPhotoHost { backend }));
}

/// A new Rust DevicePhotoMaker as an address for `shiboken6.wrapInstance`; the caller owns
/// it.
#[pyfunction]
fn new_device_photo_maker() -> usize {
    crate::device_photo_model::new_address()
}

/// `device_photo.want(name, guid)`: the running Rust maker's `request`; false without one.
#[pyfunction]
fn device_photo_want(name: String, guid: String) -> bool {
    crate::device_photo_model::want(&name, &guid)
}

/// [`PhotoHost`](crate::device_photo_model::PhotoHost) over one Python object.
struct PyPhotoHost {
    backend: Py<PyAny>,
}

impl PyPhotoHost {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    log::warn!("Device photo: {name} failed: {e}");
                    default
                })
        })
    }

    fn text(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> String {
        self.call(name, args, String::new(), |v| v.extract())
    }

    fn status(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
    ) -> Result<(), String> {
        let error = self.call(name, args, "failed".to_owned(), |v| v.extract::<String>());
        if error.is_empty() {
            Ok(())
        } else {
            Err(error)
        }
    }
}

fn path_text(path: &std::path::Path) -> String {
    path.display().to_string()
}

impl crate::device_map::photo::PhotoStore for PyPhotoHost {
    fn device_dir(&self, name: &str, guid: &str) -> Result<std::path::PathBuf, String> {
        let (ok, text): (bool, String) =
            self.call("device_dir", (name, guid), (false, String::new()), |v| {
                v.extract()
            });
        if ok {
            Ok(text.into())
        } else {
            Err(text)
        }
    }
    fn device_dirs(&self) -> Vec<std::path::PathBuf> {
        let dirs: Vec<String> = self.call("device_dirs", (), Vec::new(), |v| v.extract());
        dirs.into_iter().map(Into::into).collect()
    }
    fn read_doc(&self, folder: &std::path::Path) -> serde_json::Value {
        gremlin_core::pyjson::parse(&self.text("read_doc", (path_text(folder),)))
            .unwrap_or_else(|_| serde_json::json!({}))
    }
    fn background_key(&self, doc: &serde_json::Value, folder: &std::path::Path) -> String {
        let doc = gremlin_core::pyjson::dumps(doc, &gremlin_core::pyjson::Style::DEFAULT);
        self.text("background_key", (doc, path_text(folder)))
    }
    fn device_photo_key(&self, folder: &std::path::Path) -> String {
        self.text("device_photo_key", (path_text(folder),))
    }
    fn device_photo_exists(&self, folder: &std::path::Path) -> bool {
        self.call("device_photo_exists", (path_text(folder),), false, |v| {
            v.extract()
        })
    }
    fn remove_device_photo(&self, folder: &std::path::Path) -> Result<(), String> {
        self.status("remove_device_photo", (path_text(folder),))
    }
    fn notify_module_files(&self) {
        self.call("notify_module_files", (), (), |_| Ok(()));
    }
    fn temp_dir(&self) -> std::path::PathBuf {
        self.text("temp_dir", ()).into()
    }
    fn write_device_photo(&self, folder: &std::path::Path, png: &[u8]) -> Result<(), String> {
        let error = with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(
                    "write_device_photo",
                    (path_text(folder), pyo3::types::PyBytes::new(py, png)),
                )
                .and_then(|v| v.extract::<String>())
                .unwrap_or_else(|e| e.to_string())
        });
        if error.is_empty() {
            Ok(())
        } else {
            Err(error)
        }
    }
    fn new_token(&self) -> String {
        self.text("new_token", ())
    }
    fn local_file_url(&self, path: &std::path::Path) -> String {
        self.text("local_file_url", (path_text(path),))
    }
    fn log_exception(&self, text: &str) {
        self.call("log_exception", (text,), (), |_| Ok(()));
    }
    fn warn(&self, text: &str) {
        self.call("warn", (text,), (), |_| Ok(()));
    }
}

impl crate::device_photo_model::PhotoHost for PyPhotoHost {
    fn start_delay_ms(&self) -> Option<u64> {
        self.call("start_delay_ms", (), None, |v| v.extract())
    }
    fn job_timeout_ms(&self) -> Option<u64> {
        self.call("job_timeout_ms", (), None, |v| v.extract())
    }
    fn with_key(
        &self,
        on_black: &std::path::Path,
        on_white: &std::path::Path,
        key: &str,
    ) -> Option<Vec<u8>> {
        self.call(
            "with_key",
            (path_text(on_black), path_text(on_white), key),
            None,
            |v| v.extract::<Option<Vec<u8>>>(),
        )
    }
}

/// The clipboard changed: every HardwareProfile counts it and sends clipboardChanged.
#[pyfunction]
fn hardware_clipboard_changed() {
    crate::hardware_profile_model::clipboard_changed();
}

/// Python's `signal.bindingsChanged`: every HardwareProfile restarts its labels timer.
#[pyfunction]
fn hardware_bindings_changed() {
    crate::hardware_profile_model::bindings_changed();
}

/// [`HardwareHost`](crate::hardware_profile_model::HardwareHost) over one Python object.
struct PyHardwareHost {
    store: crate::hardware_store::PyMapStore,
    backend: Py<PyAny>,
}

impl PyHardwareHost {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    log::warn!("Device Mapping Editor: {name} failed: {e}");
                    default
                })
        })
    }

    fn text(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> String {
        self.call(name, args, String::new(), |v| v.extract())
    }
}

impl crate::hardware_profile_model::HardwareHost for PyHardwareHost {
    fn store(&self) -> &dyn crate::device_map::hardware::MapStore {
        &self.store
    }
    fn now(&self) -> String {
        self.text("now", ())
    }
    fn install_root(&self) -> std::path::PathBuf {
        self.text("install_root", ()).into()
    }
    fn persist_log(&self, message: &str) {
        self.call("persist_log", (message,), (), |_| Ok(()));
    }
    fn to_local_path(&self, url: &str) -> std::path::PathBuf {
        self.text("to_local_path", (url,)).into()
    }
    fn local_image(&self, url: &str) -> Option<std::path::PathBuf> {
        let found: Option<String> = self.call("local_image", (url,), None, |v| v.extract());
        found.map(Into::into)
    }
    fn pictures_location(&self) -> String {
        self.text("pictures_location", ())
    }
    fn home(&self) -> std::path::PathBuf {
        self.text("home", ()).into()
    }
    fn label_profile(&self, guid: &str) -> serde_json::Value {
        gremlin_core::pyjson::parse(&self.text("label_profile", (guid,)))
            .unwrap_or(serde_json::Value::Null)
    }
    fn hook_profile_generation(&self) {
        self.call("hook_profile_generation", (), (), |_| Ok(()));
    }
    fn plane(&self) -> &dyn crate::device_map::photo_url::PlaneStore {
        self
    }
    fn picture_files(&self, urls: &serde_json::Value) -> Vec<std::path::PathBuf> {
        let urls: Vec<String> = match urls {
            serde_json::Value::Array(items) => items
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| v.to_string())
                })
                .collect(),
            _ => Vec::new(),
        };
        let found: Vec<String> = self.call("picture_files", (urls,), Vec::new(), |v| v.extract());
        found.into_iter().map(Into::into).collect()
    }
    fn qrc_size(&self, source: &str) -> (i64, i64) {
        self.call("qrc_size", (source,), (0, 0), |v| v.extract())
    }
    fn export_dir(&self) -> std::path::PathBuf {
        self.text("export_dir", ()).into()
    }
    fn export_template(&self, name: &str, url: &str) -> String {
        self.call(
            "export_template",
            (name, url),
            "Export failed.".to_owned(),
            |v| v.extract(),
        )
    }
    fn import_template(&self, url: &str) -> String {
        self.text("import_template", (url,))
    }
    fn hook_clipboard(&self) {
        self.call("hook_clipboard", (), (), |_| Ok(()));
    }
    fn color_at(&self, address: u64, x: f64, y: f64) -> String {
        self.text("color_at", (address, x, y))
    }
    fn start_area_export(
        &self,
        raw: &[u8],
        width: i32,
        height: i32,
        url: &str,
        fmt: &str,
        setup_json: &str,
        done: Box<dyn Fn(bool, String) + Send + Sync>,
    ) -> bool {
        use pyo3::types::{PyBytes, PyCFunction};
        with_gil(|py| -> PyResult<bool> {
            let done = PyCFunction::new_closure(py, None, None, move |args, _| -> PyResult<()> {
                done(
                    args.get_item(0)?.extract::<bool>()?,
                    args.get_item(1)?.extract::<String>()?,
                );
                Ok(())
            })?;
            self.backend
                .bind(py)
                .call_method1(
                    "start_area_export",
                    (
                        PyBytes::new(py, raw),
                        width,
                        height,
                        url,
                        fmt,
                        setup_json,
                        done,
                    ),
                )?
                .extract()
        })
        .unwrap_or_else(|e| {
            log::warn!("Device Mapping Editor: start_area_export failed: {e}");
            false
        })
    }
    fn print_area(&self, raw: &[u8], width: i32, height: i32, title: &str, setup: &str) -> bool {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(
                    "print_area",
                    (
                        pyo3::types::PyBytes::new(py, raw),
                        width,
                        height,
                        title,
                        setup,
                    ),
                )
                .and_then(|v| v.extract())
                .unwrap_or_else(|e| {
                    log::warn!("Device Mapping Editor: print_area failed: {e}");
                    false
                })
        })
    }
    fn clipboard_has_image(&self) -> bool {
        self.call("clipboard_has_image", (), false, |v| v.extract())
    }
    fn clipboard_pictures(&self) -> (bool, Vec<std::path::PathBuf>, Option<Vec<u8>>) {
        let (there, files, png): (bool, Vec<String>, Option<Vec<u8>>) =
            self.call("clipboard_pictures", (), (false, Vec::new(), None), |v| {
                v.extract()
            });
        (there, files.into_iter().map(Into::into).collect(), png)
    }
    fn png_of(&self, raw: &[u8]) -> Option<Vec<u8>> {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1("png_of", (pyo3::types::PyBytes::new(py, raw),))
                .and_then(|v| v.extract::<Option<Vec<u8>>>())
                .unwrap_or_else(|e| {
                    log::warn!("Device Mapping Editor: png_of failed: {e}");
                    None
                })
        })
    }
    fn adjusted_photo_url(&self, url: &str, look: &serde_json::Value) -> String {
        let look = gremlin_core::pyjson::dumps(look, &gremlin_core::pyjson::Style::DEFAULT);
        self.text("adjusted_photo_url", (url, look))
    }
    fn default_export_url(&self, device_name: &str, guid: &str) -> String {
        self.text("default_export_url", (device_name, guid))
    }
}

impl crate::device_map::photo_url::PlaneStore for PyHardwareHost {
    fn makes_device_photo(
        &self,
        doc: &serde_json::Value,
        folder: Option<&std::path::Path>,
    ) -> bool {
        let doc = gremlin_core::pyjson::dumps(doc, &gremlin_core::pyjson::Style::DEFAULT);
        let folder = folder.map(|f| f.display().to_string());
        self.call("makes_device_photo", (doc, folder), false, |v| v.extract())
    }
    fn device_photo_current(&self, folder: &std::path::Path, doc: &serde_json::Value) -> bool {
        let doc = gremlin_core::pyjson::dumps(doc, &gremlin_core::pyjson::Style::DEFAULT);
        self.call(
            "device_photo_current",
            (folder.display().to_string(), doc),
            false,
            |v| v.extract(),
        )
    }
    fn want_device_photo(&self, device_name: &str, guid: &str) {
        self.call("want_device_photo", (device_name, guid), (), |_| Ok(()));
    }
}

/// Python's `signal.configChanged`: every DeviceMapOptions runs `_on_config`.
#[pyfunction]
fn options_config_changed() {
    crate::device_map_options_model::config_changed();
}

/// Python's `signal.bindingsChanged`: every mapped-control model reads its rows again.
#[pyfunction]
fn mapped_bindings_changed() {
    crate::mapped_model::bindings_changed();
}

/// [`Pairing`](crate::device_map::chips::Pairing) over one Python object. A raising method is
/// logged and reads as "nothing there".
struct PyPairing {
    backend: Py<PyAny>,
}

/// One input of the open profile as the backend hands it: (input type value, `int(input_id)`
/// or None, refs as (role, own, action tag, (target kind, n1, n2, n3, text)), each sequence's
/// walked (tag, name) or None).
type ItemTuple = (
    Option<i64>,
    Option<i64>,
    Vec<(String, bool, String, (String, i64, i64, i64, String))>,
    Vec<Option<Vec<(String, String)>>>,
);

type IdLists = (Vec<i64>, Vec<i64>, Vec<i64>);

fn item_view(t: ItemTuple) -> crate::device_map::chips::ItemView {
    use crate::device_map::chips::{ItemKind, ItemView};
    use gremlin_core::references::{IdKey, Target};
    use gremlin_core::usages::{Ref, Usage};
    let kind = match t.0 {
        Some(1) => ItemKind::Key,
        Some(2) => ItemKind::Axis,
        Some(3) => ItemKind::Button,
        Some(4) => ItemKind::Hat,
        _ => ItemKind::Mouse,
    };
    let refs =
        t.2.into_iter()
            .map(|(role, own, tag, (target, n1, n2, n3, text))| Ref {
                target: match target.as_str() {
                    "vjoy" => Target::Vjoy(n1, n2, n3),
                    "xbox" => Target::Xbox(n1, text),
                    _ => Target::Mode(String::new()),
                },
                usage: Usage {
                    device_guid: String::new(),
                    device_name: String::new(),
                    mode: String::new(),
                    input_type: 0,
                    input_id: IdKey::Num(0),
                    input_label: String::new(),
                    binding_index: 0,
                    role: if role == "sends-output" {
                        "sends-output"
                    } else {
                        "other"
                    },
                    text: String::new(),
                    path: Vec::new(),
                    not_found: false,
                    why: String::new(),
                    action_tag: tag,
                    own,
                    texts: Vec::new(),
                },
            })
            .collect();
    ItemView {
        kind,
        input_id: t.1,
        refs,
        sequences: t.3,
    }
}

impl PyPairing {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    log::warn!("Device Mapping Editor: {name} failed: {e}");
                    default
                })
        })
    }

    fn text(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> String {
        self.call(name, args, String::new(), |v| v.extract())
    }

    fn json(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
    ) -> serde_json::Value {
        // Python's json.dumps: big integers and NaN / Infinity held as Python reads them.
        gremlin_core::pyjson::parse(&self.text(name, args)).unwrap_or(serde_json::Value::Null)
    }

    fn run(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) {
        self.call(name, args, (), |_| Ok(()));
    }
}

/// A setting value as (kind, JSON text) for the backend's `cfg_set` / `cfg_register`.
fn setting_args(value: &gremlin_core::config::Value) -> (String, String) {
    use gremlin_core::config::Value as V;
    let (kind, json) = match value {
        V::Text(t) => ("text", serde_json::Value::String(t.clone())),
        V::Path(t) => ("path", serde_json::Value::String(t.clone())),
        V::Int(i) => ("int", serde_json::Value::from(*i)),
        V::Float(f) => (
            "float",
            serde_json::Number::from_f64(*f)
                .map_or(serde_json::Value::Null, serde_json::Value::Number),
        ),
        V::Bool(b) => ("bool", serde_json::Value::Bool(*b)),
        V::Hat(h) => ("hat", serde_json::Value::String(h.name().to_owned())),
        V::Json(j) => ("json", j.clone()),
    };
    let style = gremlin_core::pyjson::Style::DEFAULT;
    (kind.to_owned(), gremlin_core::pyjson::dumps(&json, &style))
}

/// A stored value as Python holds it, from the JSON text Python dumped: by the value's own
/// kind (a whole number in a float setting stays an int, as Python's object is).
fn setting_of(json: serde_json::Value) -> gremlin_core::config::Value {
    use gremlin_core::config::Value as V;
    match json {
        serde_json::Value::Bool(b) => V::Bool(b),
        serde_json::Value::Number(n) if n.is_i64() => V::Int(n.as_i64().unwrap_or(0)),
        serde_json::Value::Number(n) if n.is_f64() => V::Float(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(t) if gremlin_core::pyjson::held_literal(&t).is_none() => {
            V::Text(t)
        }
        other => V::Json(other),
    }
}

impl PyPairing {
    /// A settings call: Ok, or the `GremlinError` text Python raised (`exc.value`).
    fn settings_call(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
    ) -> gremlin_core::Result<Py<PyAny>> {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .map(Bound::unbind)
                .map_err(|e| {
                    let value = e.value(py);
                    let text = value
                        .getattr("value")
                        .and_then(|v| v.extract::<String>())
                        .or_else(|_| value.str().map(|s| s.to_string()))
                        .unwrap_or_default();
                    // UNLOGGED: wraps the backend's Python exception, which logged itself when made there.
                    gremlin_core::error::GremlinError::Gremlin(
                        gremlin_core::error::ErrorText::unlogged(text),
                    )
                })
        })
    }
}

impl crate::device_map::options::Settings for PyPairing {
    fn register(
        &self,
        section: &str,
        group: &str,
        name: &str,
        data_type: gremlin_core::config::PropertyType,
        initial: gremlin_core::config::Value,
        description: &str,
        properties: serde_json::Map<String, serde_json::Value>,
        expose: bool,
    ) -> gremlin_core::Result<()> {
        let (kind, json) = setting_args(&initial);
        let props = gremlin_core::pyjson::dumps(
            &serde_json::Value::Object(properties),
            &gremlin_core::pyjson::Style::DEFAULT,
        );
        self.settings_call(
            "cfg_register",
            (
                section,
                group,
                name,
                data_type.name(),
                (kind, json),
                description,
                props,
                expose,
            ),
        )
        .map(|_| ())
    }

    fn set(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: gremlin_core::config::Value,
    ) -> gremlin_core::Result<()> {
        self.settings_call("cfg_set", (section, group, name, setting_args(&value)))
            .map(|_| ())
    }

    fn exists(&self, section: &str, group: &str, name: &str) -> bool {
        self.call("cfg_exists", (section, group, name), false, |v| v.extract())
    }

    fn value(
        &self,
        section: &str,
        group: &str,
        name: &str,
    ) -> gremlin_core::Result<gremlin_core::config::Value> {
        let got = self.settings_call("cfg_value", (section, group, name))?;
        let (type_name, text): (String, String) = with_gil(|py| got.bind(py).extract())
            // UNLOGGED: wraps the PyErr; the Python side logged what it raised.
            .map_err(|e: PyErr| {
                gremlin_core::error::GremlinError::Gremlin(
                    gremlin_core::error::ErrorText::unlogged(e.to_string()),
                )
            })?;
        let json = gremlin_core::pyjson::parse(&text).unwrap_or(serde_json::Value::Null);
        // A Path setting holds Python's Path: its text as str(Path) prints it.
        if type_name == "path" {
            if let serde_json::Value::String(t) = &json {
                return Ok(gremlin_core::config::Value::Path(t.clone()));
            }
        }
        Ok(setting_of(json))
    }

    fn data_type(
        &self,
        section: &str,
        group: &str,
        name: &str,
    ) -> gremlin_core::Result<gremlin_core::config::PropertyType> {
        let got = self.settings_call("cfg_data_type", (section, group, name))?;
        let name: String = with_gil(|py| got.bind(py).extract()).unwrap_or_default();
        gremlin_core::config::PropertyType::from_name(&name).ok_or_else(|| {
            // UNLOGGED: a name Python's `PropertyType` never sent; bridge plumbing with no Python GremlinError.
            gremlin_core::error::GremlinError::Gremlin(gremlin_core::error::ErrorText::unlogged(
                format!("unknown data type {name}"),
            ))
        })
    }
}

impl crate::device_map_options_model::OptionsHost for PyPairing {
    fn settings(&self) -> &dyn crate::device_map::options::Settings {
        self
    }

    fn group_title(&self, key: &str) -> String {
        self.text("group_title", (key,))
    }

    fn entry_title(&self, name: &str) -> String {
        self.text("entry_title", (name,))
    }

    fn config_changed(&self) {
        self.run("config_changed", ());
    }
}

impl crate::device_map::chips::Pairing for PyPairing {
    fn items_for_guid(&self, guid: &str) -> Vec<crate::device_map::chips::ItemView> {
        let items: Vec<ItemTuple> =
            self.call("items_for_guid", (guid,), Vec::new(), |v| v.extract());
        items.into_iter().map(item_view).collect()
    }

    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        self.text("vjoy_guid", (vjoy_id,))
    }

    fn device_name(&self, guid: &str) -> String {
        self.text("device_name", (guid,))
    }

    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.text("vjoy_module_name", (vjoy_id,))
    }

    fn vjoy_claim(&self, vjoy_id: i64) -> serde_json::Value {
        match self.json("vjoy_claim", (vjoy_id,)) {
            serde_json::Value::Null => serde_json::json!({}),
            v => v,
        }
    }

    fn read_doc(&self, name: &str, guid: &str) -> serde_json::Map<String, serde_json::Value> {
        match self.json("read_doc", (name, guid)) {
            serde_json::Value::Object(map) => map,
            _ => serde_json::Map::new(),
        }
    }

    fn reported_ids(&self, guid: &str) -> IdLists {
        self.call(
            "reported_ids",
            (guid,),
            (Vec::new(), Vec::new(), Vec::new()),
            |v| v.extract(),
        )
    }

    fn connected_ids(
        &self,
        guid: &str,
    ) -> Option<(
        std::collections::BTreeSet<i64>,
        std::collections::BTreeSet<i64>,
        std::collections::BTreeSet<i64>,
    )> {
        let ids: Option<IdLists> = self.call("connected_ids", (guid,), None, |v| v.extract());
        ids.map(|(b, a, h)| {
            (
                b.into_iter().collect(),
                a.into_iter().collect(),
                h.into_iter().collect(),
            )
        })
    }

    fn osc_names(&self, guid: &str) -> std::collections::BTreeMap<String, String> {
        self.call("osc_names", (guid,), Default::default(), |v| v.extract())
    }

    fn module_stamp(&self, name: &str, guid: &str) -> Option<(i128, u64)> {
        self.call("module_stamp", (name, guid), None, |v| v.extract())
    }

    fn profile_generation(&self) -> u64 {
        self.call("profile_generation", (), 0, |v| v.extract())
    }
}

#[pymodule]
fn gremlin_ui(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::py_log::install();
    // MAIN-HOSTS: the device models read Python's device lists and facts.
    crate::main_window::hosts::install_facts(std::sync::Arc::new(
        crate::device_models_python::PyFacts,
    ));
    // J1-F: the settings facade
    crate::facade::config::register(m)?;
    crate::facade::activity_log::register(m)?;
    crate::facade::log_file::register(m)?;
    // J1-E: the stores' facades
    crate::facade::osc_files::register(m)?;
    crate::facade::logical_store::register(m)?;
    // J1-D1: the names, forgetting and pairing facades
    crate::facade::device_forget::register(m)?;
    crate::facade::device_aliases::register(m)?;
    crate::facade::pairing::register(m)?;
    // J1-F2: the History facade
    crate::facade::history::register(m)?;
    m.add_function(wrap_pyfunction!(emit_log, m)?)?;
    m.add_function(wrap_pyfunction!(rust_qt, m)?)?;
    m.add_function(wrap_pyfunction!(check_qt, m)?)?;
    m.add_function(wrap_pyfunction!(init_qml, m)?)?;
    m.add_function(wrap_pyfunction!(qml_uri, m)?)?;
    crate::facade::notices::register(m)?; // J1-B
    m.add_function(wrap_pyfunction!(new_whats_new_model, m)?)?;
    m.add_function(wrap_pyfunction!(set_input_listener_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_input_listener_model, m)?)?;
    m.add_function(wrap_pyfunction!(set_xbox_backend, m)?)?;
    m.add_function(wrap_pyfunction!(xbox_pads_changed, m)?)?;
    m.add_function(wrap_pyfunction!(set_option_backend, m)?)?;
    m.add_function(wrap_pyfunction!(options_changed, m)?)?;
    m.add_function(wrap_pyfunction!(available_versions, m)?)?;
    m.add_function(wrap_pyfunction!(notes_html, m)?)?;
    m.add_function(wrap_pyfunction!(set_context_property, m)?)?;
    // H5 (Calibration window)
    m.add_function(wrap_pyfunction!(new_update_model, m)?)?;
    m.add_function(wrap_pyfunction!(set_update_backend, m)?)?;
    m.add_function(wrap_pyfunction!(update_start_pending_install, m)?)?;
    m.add_function(wrap_pyfunction!(update_reset_install, m)?)?;
    m.add_function(wrap_pyfunction!(set_calibration_backend, m)?)?;
    m.add_function(wrap_pyfunction!(calibration_axis_event, m)?)?;
    m.add_function(wrap_pyfunction!(calibration_devices_changed, m)?)?;
    // H6 (Reset Devices window)
    m.add_function(wrap_pyfunction!(set_reset_devices_backend, m)?)?;
    m.add_function(wrap_pyfunction!(reset_devices_changed, m)?)?;
    // H7 (Options window list models)
    m.add_function(wrap_pyfunction!(set_options_window_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_config_section_model, m)?)?;
    m.add_function(wrap_pyfunction!(new_config_group_model, m)?)?;
    m.add_function(wrap_pyfunction!(new_config_entry_model, m)?)?;
    m.add_function(wrap_pyfunction!(new_action_sequence_ordering, m)?)?;
    m.add_function(wrap_pyfunction!(new_profile_auto_loading_model, m)?)?;
    m.add_function(wrap_pyfunction!(new_tts_voice_selection_model, m)?)?;
    m.add_function(wrap_pyfunction!(new_process_list_model, m)?)?;
    // H8 (Drivers window)
    m.add_function(wrap_pyfunction!(set_drivers_backend, m)?)?;
    m.add_function(wrap_pyfunction!(driver_installed_version, m)?)?;
    m.add_function(wrap_pyfunction!(driver_set_test_state, m)?)?;
    m.add_function(wrap_pyfunction!(set_drivers_test_hooks, m)?)?;
    // H9 (HidHide window)
    m.add_function(wrap_pyfunction!(set_hidhide_backend, m)?)?;
    m.add_function(wrap_pyfunction!(hidhide_devices_changed, m)?)?;
    m.add_function(wrap_pyfunction!(hidhide_result_changed, m)?)?;
    // H12 (History window)
    m.add_function(wrap_pyfunction!(set_history_backend, m)?)?;
    m.add_function(wrap_pyfunction!(history_written, m)?)?;
    // H22 (Home status cards, Configure Module's list)
    crate::module_python::register(m)?;
    // H14 (Device Library window)
    m.add_function(wrap_pyfunction!(new_device_library_model, m)?)?;
    m.add_function(wrap_pyfunction!(device_library_history_cleared, m)?)?;
    m.add_function(wrap_pyfunction!(device_library_use_virtual_clock, m)?)?;
    m.add_function(wrap_pyfunction!(device_library_step_clock, m)?)?;
    // H13 (Screen Saver Mode window)
    m.add_function(wrap_pyfunction!(set_screen_saver_backend, m)?)?;
    m.add_function(wrap_pyfunction!(screen_saver_config_changed, m)?)?;
    m.add_function(wrap_pyfunction!(screen_saver_devices_changed, m)?)?;
    m.add_function(wrap_pyfunction!(screen_saver_press, m)?)?;
    m.add_function(wrap_pyfunction!(screen_saver_activity, m)?)?;
    m.add_class::<ScreenSaverStop>()?;
    // H10 (Search window)
    crate::search_python::register(m)?;
    // H11 (Health window)
    crate::health_python::register(m)?;
    // H18 (Auto Mapping Tool lists)
    m.add_function(wrap_pyfunction!(set_auto_mapping_tool_backend, m)?)?;
    m.add_function(wrap_pyfunction!(auto_mapping_tool_changed, m)?)?;
    // H25 (main window): InputIdentifier
    m.add_function(wrap_pyfunction!(
        crate::input_identifier_python::set_identifier_backend,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::input_identifier_python::new_identifier,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::input_identifier_python::identifiers_names_changed,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::input_identifier_python::delete_later,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::set_device_list_backend,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::new_device_list_model,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::device_list_deliver,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::new_ui_state,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::ui_state_deliver,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::ui_state_call,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::new_device,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::new_logical_selector,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::registry_deliver,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::new_axis_series,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::registry_axis_event,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::new_backend,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::backend_last_error,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::device_deliver,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        crate::device_models_python::device_identifier_address,
        m
    )?)?;
    // H25 (Tools)
    crate::tools_python::register(m)?;
    crate::window_placement_python::register(m)?;
    // H20 (Scripts models)
    m.add_function(wrap_pyfunction!(set_scripts_backend, m)?)?;
    m.add_function(wrap_pyfunction!(scripts_changed, m)?)?;
    m.add_function(wrap_pyfunction!(scripts_started, m)?)?;
    // H16 (Live Log Reader, Trace tab, Save Diagnostics, red debug mode)
    m.add_function(wrap_pyfunction!(set_live_log_backends, m)?)?;
    m.add_function(wrap_pyfunction!(trace_changed, m)?)?;
    m.add_function(wrap_pyfunction!(debug_mode_changed, m)?)?;
    // H19 (Xbox page)
    m.add_function(wrap_pyfunction!(set_xbox_page_backend, m)?)?;
    m.add_function(wrap_pyfunction!(xbox_page_changed, m)?)?;
    m.add_function(wrap_pyfunction!(xbox_live_event, m)?)?;
    // H23B (Export / Import Device)
    m.add_function(wrap_pyfunction!(set_device_pack_backend, m)?)?;
    // H15 (OSC Monitor, card line, Add window text)
    m.add_function(wrap_pyfunction!(set_osc_monitor_backend, m)?)?;
    m.add_function(wrap_pyfunction!(osc_monitor_note, m)?)?;
    m.add_function(wrap_pyfunction!(set_osc_card_backend, m)?)?;
    m.add_function(wrap_pyfunction!(osc_card_listen_changed, m)?)?;
    m.add_function(wrap_pyfunction!(osc_card_message, m)?)?;
    // H15 (OSC Module Setup server section)
    m.add_function(wrap_pyfunction!(set_osc_server_backend, m)?)?;
    m.add_function(wrap_pyfunction!(osc_server_reload, m)?)?;
    m.add_function(wrap_pyfunction!(osc_server_found, m)?)?;
    m.add_function(wrap_pyfunction!(set_osc_companion_backend, m)?)?;
    m.add_function(wrap_pyfunction!(set_osc_feedback_backend, m)?)?;
    m.add_function(wrap_pyfunction!(osc_feedback_reload, m)?)?;
    m.add_function(wrap_pyfunction!(osc_feedback_logical, m)?)?;
    // H17 (vJoy Viewer)
    m.add_function(wrap_pyfunction!(set_viewer_backend, m)?)?;
    m.add_function(wrap_pyfunction!(viewer_notice, m)?)?;
    m.add_function(wrap_pyfunction!(viewer_event, m)?)?;
    m.add_function(wrap_pyfunction!(viewer_live_event, m)?)?;
    m.add_function(wrap_pyfunction!(viewer_run_changed, m)?)?;
    // H24 (binding pages)
    m.add_function(wrap_pyfunction!(set_edit_lock_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_control_layout_test_model, m)?)?;
    m.add_function(wrap_pyfunction!(layout_notice, m)?)?;
    // H23 (Device Mapping Editor)
    m.add_function(wrap_pyfunction!(set_device_map_backend, m)?)?;
    m.add_function(wrap_pyfunction!(mapped_bindings_changed, m)?)?;
    m.add_function(wrap_pyfunction!(options_config_changed, m)?)?;
    m.add_function(wrap_pyfunction!(set_hardware_profile_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_hardware_profile, m)?)?;
    m.add_function(wrap_pyfunction!(hardware_bindings_changed, m)?)?;
    m.add_function(wrap_pyfunction!(hardware_clipboard_changed, m)?)?;
    m.add_function(wrap_pyfunction!(set_photo_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_device_photo_maker, m)?)?;
    m.add_function(wrap_pyfunction!(device_photo_want, m)?)?;
    // H24 part b: action editor models
    crate::action_editor_python::register(m)?;
    // H21 part b (Sensitivity window)
    crate::sensitivity_python::register(m)?;
    // H26: window plumbing
    crate::window_plumbing_python::register(m)?;
    crate::system_tray_python::register(m)?;
    Ok(())
}
