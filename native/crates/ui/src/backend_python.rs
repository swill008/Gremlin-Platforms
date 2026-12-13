// SPDX-License-Identifier: GPL-3.0-only

//! Python's side of `Backend` (H25 part b): the hybrid's [`BackendLink`] ([`PyLink`]) and the
//! host the Backend rules call out to ([`PyHost`]). Every [`BackendHost`] method is one call on
//! the Python host object (`gremlin/ui/backend_host.py`) made by the same name; values that are
//! not plain text, numbers or lists cross as JSON text. A call that raises gives a [`PyError`]
//! (class, message, traceback); one whose rule has no way to report it goes to `sys.excepthook`
//! like a Python slot that raised.

use std::cell::RefCell;
use std::sync::{Arc, RwLock};

use gremlin_core::event::InputType;
use gremlin_core::references::IdKey;
use pyo3::prelude::*;
use serde_json::Value;

use crate::device_models_python::{report, DeviceFactsPy};
use crate::input_identifier_python::call_backend;
use crate::main_window::backend::{BackendHost, HighlightEvent, InputCommand, JsResult, SaveIssue};
use crate::main_window::device::{DeviceFacts, DeviceInfo};
use crate::main_window::hosts::{BackendLink, BackendObject};
use crate::main_window::PyError;

thread_local! {
    /// The exception the last failed `call` raised, for Python to raise again.
    static LAST_ERROR: RefCell<Option<Py<PyAny>>> = const { RefCell::new(None) };
}

/// The exception the last failed `call` answered with, once.
pub fn take_last_error() -> Option<Py<PyAny>> {
    LAST_ERROR.with(|e| e.borrow_mut().take())
}

/// The hybrid's link: the Python host object (`gremlin/ui/backend_host.py`).
pub struct PyLink {
    pub slot: Arc<RwLock<Option<Py<PyAny>>>>,
}

impl PyLink {
    fn host<'a>(&self, object: &'a dyn BackendObject) -> PyHost<'a> {
        PyHost {
            slot: self.slot.clone(),
            object,
        }
    }

    fn get<T>(
        &self,
        name: &str,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> Result<T, PyError> {
        call_backend(&self.slot, name, (), extract)
    }

    fn plain(&self, name: &str) -> Result<(), PyError> {
        call_backend(&self.slot, name, (), |_| Ok(()))
    }

    fn text(&self, name: &str, text: &str) -> Result<(), PyError> {
        call_backend(&self.slot, name, (text,), |_| Ok(()))
    }

    /// `host.name(text)` giving text; a failure goes to `sys.excepthook` and reads "".
    fn quiet_text(&self, name: &str, text: &str) -> String {
        call_backend(&self.slot, name, (text,), |v| v.extract()).unwrap_or_else(|e| {
            report(&e);
            String::new()
        })
    }
}

impl BackendLink for PyLink {
    fn host<'a>(&'a self, object: &'a dyn BackendObject) -> Box<dyn BackendHost + 'a> {
        Box::new(PyLink::host(self, object))
    }
    fn assert_main_checked(&self, what: &str) -> Result<(), PyError> {
        call_backend(&self.slot, "assert_main", (what,), |_| Ok(()))
    }
    fn keep_error(&self, error: &PyError) {
        let kept = error
            .source
            .as_ref()
            .and_then(|s| s.0.downcast_ref::<PyErr>())
            .map(|err| crate::python::with_gil(|py| err.value(py).clone().unbind().into_any()));
        LAST_ERROR.with(|slot| *slot.borrow_mut() = kept);
    }
    fn gremlin_version(&self) -> Result<String, PyError> {
        self.get("get_gremlin_version", |v| v.extract())
    }
    fn gremlin_paused(&self) -> Result<bool, PyError> {
        self.get("get_gremlin_paused", |v| v.extract())
    }
    fn gremlin_active(&self) -> Result<bool, PyError> {
        self.get("get_gremlin_active", |v| v.extract())
    }
    fn use_dark_mode(&self) -> Result<bool, PyError> {
        self.get("get_use_dark_mode", |v| v.extract())
    }
    fn health_broken_count(&self) -> Result<i32, PyError> {
        self.get("get_health_broken_count", |v| v.extract())
    }
    fn ui_scale(&self) -> Result<i32, PyError> {
        self.get("get_ui_scale", |v| v.extract())
    }
    fn recent_profiles(&self) -> Result<Vec<String>, PyError> {
        self.get("get_recent_profiles", |v| v.extract())
    }
    fn profile_contains_unsaved_changes(&self) -> Result<bool, PyError> {
        self.get("get_profile_contains_unsaved_changes", |v| v.extract())
    }
    fn profile_looks_unsaved(&self) -> Result<bool, PyError> {
        self.get("get_profile_looks_unsaved", |v| v.extract())
    }
    fn current_mode(&self) -> Result<String, PyError> {
        self.get("get_current_mode", |v| v.extract())
    }
    fn open_program_folder(&self) -> Result<(), PyError> {
        self.plain("open_program_folder")
    }
    fn open_data_folder(&self) -> Result<(), PyError> {
        self.plain("open_data_folder")
    }
    fn request_restart(&self, _object: &dyn BackendObject) -> Result<(), PyError> {
        self.plain("request_restart")
    }
    fn set_restart_on_exit(&self, restart: bool) -> Result<(), PyError> {
        call_backend(&self.slot, "set_restart_on_exit", (restart,), |_| Ok(()))
    }
    fn emit_config_changed(&self) -> Result<(), PyError> {
        self.plain("emit_config_changed")
    }
    fn note_save(&self, _object: &dyn BackendObject, text: &str) -> Result<(), PyError> {
        self.text("note_save", text)
    }
    fn restore_recovery(&self, _object: &dyn BackendObject, fpath: &str) -> bool {
        call_backend(&self.slot, "restore_recovery", (fpath,), |v| v.extract()).unwrap_or_else(
            |e| {
                report(&e);
                false
            },
        )
    }
    fn discard_logical_device(&self) -> Result<(), PyError> {
        self.plain("discard_logical_device")
    }
    fn discard_osc_device(&self) -> Result<(), PyError> {
        self.plain("discard_osc_device")
    }
    fn discard_device_bindings_layouts(&self) -> Result<(), PyError> {
        self.plain("discard_device_bindings_layouts")
    }
    fn discard_recovery(&self, fpath: &str) -> Result<(), PyError> {
        self.text("discard_recovery", fpath)
    }
    fn unfinished_actions(&self) -> String {
        self.quiet_text("unfinished_actions", "")
    }
    fn profiles_folder_url(&self) -> String {
        self.quiet_text("profiles_folder_url", "")
    }
    fn scripts_folder_url(&self) -> String {
        self.quiet_text("scripts_folder_url", "")
    }
}

/// One call out: the Python host object and the Backend object's side (the command bridge).
pub struct PyHost<'a> {
    pub slot: Arc<RwLock<Option<Py<PyAny>>>>,
    pub object: &'a dyn BackendObject,
}

impl PyHost<'_> {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> Result<T, PyError> {
        call_backend(&self.slot, name, args, extract)
    }

    /// A call whose failure the rule cannot report: excepthook, and the default.
    fn quiet<T: Default>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> T {
        self.call(name, args, extract).unwrap_or_else(|e| {
            report(&e);
            T::default()
        })
    }

    fn json_value(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> Value {
        let text: String = self.quiet(name, args, |v| v.extract());
        serde_json::from_str(&text).unwrap_or(Value::Null)
    }
}

fn command_args(command: &InputCommand) -> (&'static str, String, String) {
    match command {
        InputCommand::Start { snapshot, mode } => ("start", snapshot.clone(), mode.clone()),
        InputCommand::Stop => ("stop", String::new(), String::new()),
        InputCommand::SwitchMode(name) => ("switch_mode", name.clone(), String::new()),
    }
}

impl DeviceFacts for PyHost<'_> {
    fn osc_label(&self, input_type: InputType, input_id: i64) -> Result<String, PyError> {
        DeviceFactsPy.osc_label(input_type, input_id)
    }
    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        DeviceFactsPy.shown_name(guid)
    }
    fn input_label(
        &self,
        input_type: InputType,
        input_id: &IdKey,
        guid: &str,
    ) -> Result<String, PyError> {
        DeviceFactsPy.input_label(input_type, input_id, guid)
    }
    fn device_info(&self, guid: &str) -> Result<DeviceInfo, PyError> {
        DeviceFactsPy.device_info(guid)
    }
    fn load_mapping(&self, guid: &str) -> Result<(), PyError> {
        DeviceFactsPy.load_mapping(guid)
    }
}

impl BackendHost for PyHost<'_> {
    fn assert_main(&mut self, what: &str) {
        self.quiet("assert_main", (what,), |_| Ok(()));
    }
    fn hold_highlight(&mut self, holder: &str) {
        self.quiet("hold_highlight", (holder,), |_| Ok(()));
    }
    fn release_highlight(&mut self, holder: &str) {
        self.quiet("release_highlight", (holder,), |_| Ok(()));
    }
    fn suspend_highlight(&mut self) -> bool {
        self.quiet("suspend_highlight", (), |v| v.extract())
    }
    fn profile_snapshot(&mut self) -> Result<String, PyError> {
        self.call("profile_snapshot", (), |v| v.extract())
    }
    fn input_is_running(&mut self) -> bool {
        self.quiet("input_is_running", (), |v| v.extract())
    }
    fn input_is_inline(&mut self) -> bool {
        self.quiet("input_is_inline", (), |v| v.extract())
    }
    fn input_call(&mut self, command: &InputCommand) -> Result<(), PyError> {
        let (kind, a, b) = command_args(command);
        self.call("input_call", (kind, a, b), |_| Ok(()))
    }
    fn run_direct(&mut self, command: &InputCommand) -> Result<(), PyError> {
        let (kind, a, b) = command_args(command);
        self.call("run_direct", (kind, a, b), |_| Ok(()))
    }
    fn runner_is_running(&mut self) -> bool {
        self.quiet("runner_is_running", (), |v| v.extract())
    }
    fn emit(&mut self, name: &str, args: &[String]) {
        self.quiet("emit", (name, args.to_vec()), |_| Ok(()));
    }
    fn config_value(&mut self, key: &str) -> Value {
        self.json_value("config_value", (key,))
    }
    fn config_set(&mut self, key: &str, value: &Value) {
        self.quiet("config_set", (key, value.to_string()), |_| Ok(()));
    }
    fn devices_switching(&mut self) -> bool {
        self.quiet("devices_switching", (), |v| v.extract())
    }
    fn trace_screen_saver(&mut self, text: &str) {
        self.quiet("trace_screen_saver", (text,), |_| Ok(()));
    }
    fn same_path(&mut self, a: Option<&str>, b: Option<&str>) -> bool {
        self.quiet("same_path", (a, b), |v| v.extract())
    }
    fn executable(&self) -> String {
        self.quiet("executable", (), |v| v.extract())
    }
    fn profile_regex(&mut self, path: &str) -> Option<String> {
        self.quiet("profile_regex", (path,), |v| v.extract())
    }
    fn isfile(&mut self, path: &str) -> bool {
        self.quiet("isfile", (path,), |v| v.extract())
    }
    fn mode_names(&mut self) -> Vec<String> {
        self.quiet("mode_names", (), |v| v.extract())
    }
    fn profile_path(&self) -> Option<String> {
        self.quiet("profile_path", (), |v| v.extract())
    }
    fn has_unsaved_changes(&mut self) -> bool {
        self.quiet("has_unsaved_changes", (), |v| v.extract())
    }
    fn load_profile_slot(&mut self, path: &str) {
        self.quiet("load_profile_slot", (path,), |_| Ok(()));
    }
    fn should_process(&mut self, _event: &HighlightEvent) -> bool {
        // The Python host keeps the event `_highlight_input` is deciding about and asks the
        // monitor with it, so the event is not passed again.
        self.quiet("should_process", (), |v| v.extract())
    }
    fn updated_recent_profiles(&mut self, recent: &[Value], path: &str, limit: i64) -> Vec<Value> {
        let text: String = self.quiet(
            "updated_recent_profiles",
            (Value::Array(recent.to_vec()).to_string(), path, limit),
            |v| v.extract(),
        );
        serde_json::from_str(&text).unwrap_or_default()
    }
    fn to_local_path(&mut self, text: Option<&str>) -> String {
        self.quiet("to_local_path", (text,), |v| v.extract())
    }
    fn persist_log(&mut self, text: &str) {
        self.quiet("persist_log", (text,), |_| Ok(()));
    }
    fn log_system(&mut self, level: &str, text: &str) {
        self.quiet("log_system", (level, text), |_| Ok(()));
    }
    fn display_error(&mut self, message: &str, details: &str) {
        self.quiet("display_error", (message, details), |_| Ok(()));
    }
    fn profile_to_xml(&mut self, path: &str) -> Result<(), SaveIssue> {
        // None: written; ("incomplete", text, [failed]); ("failed", class, message).
        type Answer = Option<(String, String, Vec<String>)>;
        match self.call::<Answer>("profile_to_xml", (path,), |v| v.extract()) {
            Ok(None) => Ok(()),
            Ok(Some((kind, text, failed))) if kind == "incomplete" => Err(SaveIssue::Incomplete {
                message: text,
                failed,
            }),
            Ok(Some((_, class, message))) => Err(SaveIssue::Failed(PyError::new(
                &class,
                message.into_iter().next().unwrap_or_default(),
            ))),
            Err(e) => Err(SaveIssue::Failed(e)),
        }
    }
    fn set_profile_path(&mut self, path: &str) {
        self.quiet("set_profile_path", (path,), |_| Ok(()));
    }
    fn recovery_saved(&mut self, path: &str) {
        self.quiet("recovery_saved", (path,), |_| Ok(()));
    }
    fn recovery_forget_session(&mut self) {
        self.quiet("recovery_forget_session", (), |_| Ok(()));
    }
    fn recovery_offer_for(&mut self, path: Option<&str>) -> Option<Value> {
        let text: String = self.quiet("recovery_offer_for", (path,), |v| v.extract());
        serde_json::from_str::<Value>(&text)
            .ok()
            .filter(|v| !v.is_null())
    }
    fn profile_create_pending(&mut self) {
        self.quiet("profile_create_pending", (), |_| Ok(()));
    }
    fn profile_from_xml(&mut self, path: &str) -> Result<(), PyError> {
        self.call("profile_from_xml", (path,), |_| Ok(()))
    }
    fn profile_adopt_pending(&mut self) {
        self.quiet("profile_adopt_pending", (), |_| Ok(()));
    }
    fn profile_open_new(&mut self) {
        self.quiet("profile_open_new", (), |_| Ok(()));
    }
    fn profile_mark_clean(&mut self) {
        self.quiet("profile_mark_clean", (), |_| Ok(()));
    }
    fn profile_load_warnings(&mut self) -> Vec<String> {
        self.quiet("profile_load_warnings", (), |v| v.extract())
    }
    fn sys_path_contains(&mut self, folder: &str) -> bool {
        self.quiet("sys_path_contains", (folder,), |v| v.extract())
    }
    fn sys_path_insert(&mut self, folder: &str) {
        self.quiet("sys_path_insert", (folder,), |_| Ok(()));
    }
    fn cant_send_bindings(&mut self) -> Result<Vec<Value>, PyError> {
        let text: String = self.call("cant_send_bindings", (), |v| v.extract())?;
        Ok(serde_json::from_str(&text).unwrap_or_default())
    }
    fn binding_device_name(&mut self, guid: &str) -> String {
        self.quiet("binding_device_name", (guid,), |v| v.extract())
    }
    fn js_callable(&mut self, which: &str) -> bool {
        self.object.js_callable(which)
    }
    fn js_call_list(&mut self) -> JsResult {
        self.object.js_call_list()
    }
    fn js_call_run(&mut self, command_id: &str) -> JsResult {
        self.object.js_call_run(command_id)
    }
}
