// SPDX-License-Identifier: GPL-3.0-only

//! The `gremlin_ui` Python extension module: the start-up guard, QML registration and the
//! helpers Python needs to use Rust QObjects. Pointers cross as integers
//! (`shiboken6.getCppPointer` in, `shiboken6.wrapInstance(ptr, QObject)` out).

use crate::update::{Cancelled, Progress, UpdateBackend};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use gremlin_core::modules::Curve;

use crate::calibration::{AxisInfo, CalibrationBackend, DeviceInfo, ModuleRow};
use crate::drivers_window::{BackendError, DriversBackend, LaunchError, Process as DriversProcess}; // H8
use crate::hidhide_window::{DillDevice, Game, HidHideBackend, Row, TesterRead}; // H9
use crate::history_window::{HistoryBackend, Item as HistoryItem}; // H12
use crate::option_models::OptionBackend;
use crate::options_window::{
    AutoLoad, DisplayGroup, EntryRole, GroupRow, Key, OptionsBackend as OptionsWindowBackend,
    Section, Value,
}; // H7
use crate::qt_guard::{self, PySideQt};
use crate::reset_devices::{Device, Entry as ResetEntry, ResetBackend};
use crate::xbox_setup::PadBackend;
use gremlin_helper::drivers::VJoyDevice; // H8

/// Runs `f` with this thread truly holding the GIL; every backend call goes through it.
/// pyo3 counts its own attachments per thread, but PySide lets the GIL go inside its C++
/// calls (a signal emit, `QMetaObject.invokeMethod`, a QML expression) without telling
/// pyo3. So when a backend's Python code reaches another Rust model at once (a QML handler
/// on a Python signal calls its slot), that model runs with pyo3 "attached" and no GIL, and
/// calling Python then crashed (access violation, `test/unit/test_rust_backend_gil.py`).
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

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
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

/// Installs the Python side of the Rust HardwareProfile (`_HardwareBackend` in
/// `gremlin/ui/rust_install.py`): the module store and what the model reads besides it.
#[pyfunction]
fn set_hardware_backend(backend: Py<PyAny>) {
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
    fn show_folder(&self, url: &str) {
        self.call("show_folder", (url,), (), |_| Ok(()));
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
    fn new_pack_slots(
        &self,
        device_guid: Box<dyn Fn() -> String + Send + Sync>,
        done: Box<dyn Fn(String) + Send + Sync>,
        changed: Box<dyn Fn() + Send + Sync>,
    ) -> Option<std::sync::Arc<dyn crate::hardware_profile_model::PackForward>> {
        use pyo3::types::PyCFunction;
        let made = with_gil(|py| -> PyResult<Py<PyAny>> {
            let guid = PyCFunction::new_closure(py, None, None, move |_, _| device_guid())?;
            let done = PyCFunction::new_closure(py, None, None, move |args, _| -> PyResult<()> {
                done(args.get_item(0)?.extract::<String>()?);
                Ok(())
            })?;
            let changed = PyCFunction::new_closure(py, None, None, move |_, _| changed())?;
            Ok(self
                .backend
                .bind(py)
                .call_method1("new_pack_slots", (guid, done, changed))?
                .unbind())
        });
        match made {
            Ok(slots) => Some(std::sync::Arc::new(PyPackForward {
                backend: with_gil(|py| self.backend.clone_ref(py)),
                slots,
            })),
            Err(e) => {
                log::warn!("Device Mapping Editor: new_pack_slots failed: {e}");
                None
            }
        }
    }
}

/// [`PackForward`](crate::hardware_profile_model::PackForward) over one Python `PackSlots`.
struct PyPackForward {
    backend: Py<PyAny>,
    slots: Py<PyAny>,
}

impl crate::hardware_profile_model::PackForward for PyPackForward {
    fn call(&self, name: &str, args: Vec<serde_json::Value>) -> serde_json::Value {
        let args = gremlin_core::pyjson::dumps(
            &serde_json::Value::Array(args),
            &gremlin_core::pyjson::Style::DEFAULT,
        );
        let text = with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1("pack_call", (self.slots.bind(py), name, args))
                .and_then(|v| v.extract::<String>())
                .unwrap_or_else(|e| {
                    log::warn!("Device Pack: {name} failed: {e}");
                    "null".to_owned()
                })
        });
        gremlin_core::pyjson::parse(&text).unwrap_or(serde_json::Value::Null)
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
                    gremlin_core::error::GremlinError::Gremlin(text)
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
        let (_type_name, text): (String, String) = with_gil(|py| got.bind(py).extract())
            .map_err(|e: PyErr| gremlin_core::error::GremlinError::Gremlin(e.to_string()))?;
        let json = gremlin_core::pyjson::parse(&text).unwrap_or(serde_json::Value::Null);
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
            gremlin_core::error::GremlinError::Gremlin(format!("unknown data type {name}"))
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

    fn gremlin_error(&self, text: &str) {
        self.run("gremlin_error", (text,));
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
    m.add_function(wrap_pyfunction!(emit_log, m)?)?;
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
    m.add_function(wrap_pyfunction!(set_drivers_test_hooks, m)?)?;
    // H9 (HidHide window)
    m.add_function(wrap_pyfunction!(set_hidhide_backend, m)?)?;
    m.add_function(wrap_pyfunction!(hidhide_devices_changed, m)?)?;
    m.add_function(wrap_pyfunction!(hidhide_result_changed, m)?)?;
    // H12 (History window)
    m.add_function(wrap_pyfunction!(set_history_backend, m)?)?;
    m.add_function(wrap_pyfunction!(history_written, m)?)?;
    // H23 (Device Mapping Editor)
    m.add_function(wrap_pyfunction!(set_device_map_backend, m)?)?;
    m.add_function(wrap_pyfunction!(mapped_bindings_changed, m)?)?;
    m.add_function(wrap_pyfunction!(options_config_changed, m)?)?;
    m.add_function(wrap_pyfunction!(set_hardware_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_hardware_profile, m)?)?;
    m.add_function(wrap_pyfunction!(hardware_bindings_changed, m)?)?;
    m.add_function(wrap_pyfunction!(hardware_clipboard_changed, m)?)?;
    m.add_function(wrap_pyfunction!(set_photo_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_device_photo_maker, m)?)?;
    m.add_function(wrap_pyfunction!(device_photo_want, m)?)?;
    Ok(())
}
