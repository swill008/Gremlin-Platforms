// SPDX-License-Identifier: GPL-3.0-only

//! Python's side of `Backend` (H25 part b): the host the Backend rules call out to. Every
//! [`BackendHost`] method is one call on the Python host object (`gremlin/ui/backend_host.py`)
//! made by the same name; values that are not plain text, numbers or lists cross as JSON text.
//! A call that raises gives a [`PyError`] (class, message, traceback); one whose rule has no
//! way to report it goes to `sys.excepthook` like a Python slot that raised.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, RwLock};

use gremlin_core::event::InputType;
use gremlin_core::references::IdKey;
use pyo3::prelude::*;
use serde_json::Value;

use crate::device_models_python::{report, DeviceFactsPy};
use crate::input_identifier_python::call_backend;
use crate::main_window::backend::{BackendHost, InputCommand, JsResult, SaveIssue};
use crate::main_window::device::{DeviceFacts, DeviceInfo};
use crate::main_window::PyError;

/// The two JavaScript functions `setCommandBridge` was given (QVariants of QJSValue).
#[derive(Default)]
pub struct Bridge {
    pub list: Option<cxx_qt_lib::QVariant>,
    pub run: Option<cxx_qt_lib::QVariant>,
}

/// One call out: what the host object is and how to call a JavaScript function.
pub struct PyHost {
    pub slot: Arc<RwLock<Option<Py<PyAny>>>>,
    pub bridge: Rc<RefCell<Bridge>>,
    /// Asks C++ to call a JavaScript function: (function, argument or None) -> JSON result.
    pub js_call: fn(&cxx_qt_lib::QVariant, Option<&str>) -> String,
    pub js_callable: fn(&cxx_qt_lib::QVariant) -> bool,
}

impl PyHost {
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

impl PyHost {
    /// `threads.assert_main(what)`, with its error given back (the rules' own check cannot
    /// stop them, so the calls Python makes check first).
    pub fn assert_main_checked(&self, what: &str) -> Result<(), PyError> {
        self.call("assert_main", (what,), |_| Ok(()))
    }

    /// `host.name()`.
    pub fn call_plain(&self, name: &str) -> Result<(), PyError> {
        self.call(name, (), |_| Ok(()))
    }

    /// `host.name(flag)`.
    pub fn call_flag(&self, name: &str, flag: bool) -> Result<(), PyError> {
        self.call(name, (flag,), |_| Ok(()))
    }

    /// `host.name(text)`.
    pub fn call_text(&self, name: &str, text: &str) -> Result<(), PyError> {
        self.call(name, (text,), |_| Ok(()))
    }

    /// `host.name(text)` giving a bool; a failure goes to `sys.excepthook` and reads False.
    pub fn call_text_bool(&self, name: &str, text: &str) -> bool {
        self.quiet(name, (text,), |v| v.extract())
    }

    /// `host.name(text)` giving text (JSON for lists); a failure goes to `sys.excepthook` and
    /// reads as the empty text.
    pub fn call_text_string(&self, name: &str, text: &str) -> String {
        self.quiet(name, (text,), |v| v.extract())
    }
}

fn command_args(command: &InputCommand) -> (&'static str, String, String) {
    match command {
        InputCommand::Start { snapshot, mode } => ("start", snapshot.clone(), mode.clone()),
        InputCommand::Stop => ("stop", String::new(), String::new()),
        InputCommand::SwitchMode(name) => ("switch_mode", name.clone(), String::new()),
    }
}

impl DeviceFacts for PyHost {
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

impl BackendHost for PyHost {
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
    fn should_process(&mut self) -> bool {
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
        let function = {
            let bridge = self.bridge.borrow();
            if which == "list" {
                bridge.list.clone()
            } else {
                bridge.run.clone()
            }
        };
        function.is_some_and(|f| (self.js_callable)(&f))
    }
    fn js_call_list(&mut self) -> JsResult {
        let function = self.bridge.borrow().list.clone();
        function.map_or_else(JsResult::default, |f| js_result((self.js_call)(&f, None)))
    }
    fn js_call_run(&mut self, command_id: &str) -> JsResult {
        let function = self.bridge.borrow().run.clone();
        function.map_or_else(JsResult::default, |f| {
            js_result((self.js_call)(&f, Some(command_id)))
        })
    }
}

/// The JSON C++ gave for a JavaScript call: {"error", "variant", "text", "bool"}.
fn js_result(text: String) -> JsResult {
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    JsResult {
        is_error: value["error"].as_bool().unwrap_or(false),
        variant: value.get("variant").filter(|v| !v.is_null()).cloned(),
        text: value["text"].as_str().unwrap_or("").to_owned(),
        bool_value: value["bool"].as_bool().unwrap_or(false),
    }
}
