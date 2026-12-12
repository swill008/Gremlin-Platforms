// SPDX-License-Identifier: GPL-3.0-only

//! The `gremlin_ui` Python extension module: the start-up guard, QML registration and the
//! helpers Python needs to use Rust QObjects. Pointers cross as integers
//! (`shiboken6.getCppPointer` in, `shiboken6.wrapInstance(ptr, QObject)` out).

use crate::update::{Cancelled, Progress, UpdateBackend};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use gremlin_core::modules::Curve;

use crate::calibration::{AxisInfo, CalibrationBackend, DeviceInfo, ModuleRow};
use crate::option_models::OptionBackend;
use crate::qt_guard::{self, PySideQt};
use crate::reset_devices::{Device, Entry as ResetEntry, ResetBackend};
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
        Python::attach(|py| {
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
        Python::attach(|py| {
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
        Python::attach(|py| {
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
        Python::attach(|py| {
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
        Python::attach(|py| {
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
        Python::attach(|py| {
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
        Python::attach(|py| {
            self.backend
                .call_method1(py, "list_devices", (hidden.to_vec(), names.clone()))
                .and_then(|v| v.extract::<Vec<DeviceTuple>>(py))
                .map(|rows| rows.into_iter().map(device_of).collect())
                .map_err(|e| log::error!("Reset Devices: device list failed: {e}"))
                .ok()
        })
    }

    fn running_games(&self, games: &[String]) -> Option<Vec<String>> {
        Python::attach(|py| {
            self.backend
                .call_method1(py, "running_games", (games.to_vec(),))
                .and_then(|v| v.extract::<Vec<String>>(py))
                .map_err(|e| log::error!("Reset Devices: running games not read: {e}"))
                .ok()
        })
    }

    fn reset(&self, devices: &[Device]) -> Result<Vec<ResetEntry>, String> {
        Python::attach(|py| {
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
        Python::attach(|py| {
            if let Err(e) = self
                .backend
                .call_method1(py, "report_back", (device_tuple(device),))
            {
                log::error!("Reset Devices: not logged: {e}");
            }
        });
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
    // H5 (Calibration window)
    m.add_function(wrap_pyfunction!(new_update_model, m)?)?;
    m.add_function(wrap_pyfunction!(set_update_backend, m)?)?;
    m.add_function(wrap_pyfunction!(update_start_pending_install, m)?)?;
    m.add_function(wrap_pyfunction!(set_calibration_backend, m)?)?;
    m.add_function(wrap_pyfunction!(calibration_axis_event, m)?)?;
    m.add_function(wrap_pyfunction!(calibration_devices_changed, m)?)?;
    // H6 (Reset Devices window)
    m.add_function(wrap_pyfunction!(set_reset_devices_backend, m)?)?;
    m.add_function(wrap_pyfunction!(reset_devices_changed, m)?)?;
    Ok(())
}
