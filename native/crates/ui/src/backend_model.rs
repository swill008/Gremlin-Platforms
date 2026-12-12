// SPDX-License-Identifier: GPL-3.0-only

//! `Backend` (H25 part b): the main window's context property `backend`, as a Rust QObject.
//! Moved from `gremlin/ui/backend.py`; the rules are [`crate::main_window::backend::BackendRules`]
//! (golden-tested against the Python class) and everything the rules call out to is the Python
//! host (`gremlin/ui/backend_host.py`, see [`crate::backend_python`]). What Python keeps: the
//! profile, the configuration, the Run itself, the process monitor, the recovery timer, health,
//! and the connections of Python signals to this object (`gremlin/ui/backend.py`'s facade).
//!
//! Every slot takes `&self`: the rules and this object's state are `Cell`/`RefCell` fields held
//! only for single reads and writes, so a handler that runs from a signal this object sent (a
//! QML binding reading `gremlinActive`, a Python handler calling `loadProfile`) can read and
//! call this object again, as it could the Python class. Signals are sent by the Python host
//! (`QMetaObject.invokeMethod` on the signal), in the order the rules ask.
//!
//! `setCommandBridge(list, run)` keeps the two JavaScript functions (as QVariants of QJSValue)
//! here and calls them through C++ (`src/backend.cpp`).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("gremlin_ui_backend.h");
        include!("gremlin_ui_ui_state.h");

        #[cxx_name = "gremlin_ui_new_backend"]
        fn new_backend(parent: usize) -> *mut Backend;
        #[cxx_name = "gremlin_ui_backend_raise"]
        fn backend_raise(object: &Backend, property: &QString, message: &QString);
        #[cxx_name = "gremlin_ui_js_call"]
        fn js_call(function: &QVariant, argument: &QString, with_argument: bool) -> QString;
        #[cxx_name = "gremlin_ui_js_callable"]
        fn js_callable(function: &QVariant) -> bool;
        #[cxx_name = "gremlin_ui_json_variant"]
        fn json_variant(json: &QString) -> QVariant;
        #[cxx_name = "gremlin_ui_keep_object"]
        fn bk_keep_object(address: usize) -> u64;
        #[cxx_name = "gremlin_ui_kept_variant"]
        fn bk_kept_variant(handle: u64) -> QVariant;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, gremlin_version, READ = get_gremlin_version, NOTIFY = property_changed)]
        #[qproperty(QVariant, ui_state, READ = get_ui_state, NOTIFY = ui_changed)]
        #[qproperty(bool, gremlin_paused, READ = get_gremlin_paused, NOTIFY = activity_changed)]
        #[qproperty(bool, gremlin_active, READ = get_gremlin_active, NOTIFY = activity_changed)]
        #[qproperty(bool, gremlin_starting, READ = get_gremlin_starting, NOTIFY = activity_changed)]
        #[qproperty(bool, use_dark_mode, READ = get_use_dark_mode, NOTIFY = property_changed)]
        #[qproperty(i32, health_broken_count, READ = get_health_broken_count, NOTIFY = health_changed)]
        #[qproperty(i32, ui_scale, READ = get_ui_scale, NOTIFY = ui_scale_changed)]
        #[qproperty(QStringList, recent_profiles, READ = get_recent_profiles, NOTIFY = recent_profiles_changed)]
        #[qproperty(bool, profile_contains_unsaved_changes, READ = get_profile_contains_unsaved_changes, NOTIFY = property_changed)]
        #[qproperty(bool, profile_looks_unsaved, READ = get_profile_looks_unsaved, NOTIFY = property_changed)]
        #[qproperty(QString, current_mode, READ = get_current_mode, NOTIFY = property_changed)]
        #[qproperty(QString, window_title, READ = get_window_title, NOTIFY = window_title_changed)]
        type Backend = super::BackendRust;

        #[qsignal]
        fn window_title_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn profile_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn recent_profiles_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn activity_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn run_start_handled(self: Pin<&mut Backend>, ok: bool, error: &QString);
        #[qsignal]
        fn run_stop_handled(self: Pin<&mut Backend>);
        #[qsignal]
        fn property_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn ui_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn quit_requested(self: Pin<&mut Backend>);
        #[qsignal]
        fn save_noted(self: Pin<&mut Backend>, text: &QString);
        #[qsignal]
        fn last_profile_failed(self: Pin<&mut Backend>, path: &QString, why: &QString);
        #[qsignal]
        fn recent_profile_failed(self: Pin<&mut Backend>, path: &QString, why: &QString);
        #[qsignal]
        fn ui_scale_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn restart_requested(self: Pin<&mut Backend>);
        #[qsignal]
        fn recovery_offer_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn unsaved_changed(self: Pin<&mut Backend>);
        #[qsignal]
        fn health_changed(self: Pin<&mut Backend>);

        fn get_gremlin_version(self: &Backend) -> QString;
        fn get_ui_state(self: &Backend) -> QVariant;
        fn get_gremlin_paused(self: &Backend) -> bool;
        fn get_gremlin_active(self: &Backend) -> bool;
        fn get_gremlin_starting(self: &Backend) -> bool;
        fn get_use_dark_mode(self: &Backend) -> bool;
        fn get_health_broken_count(self: &Backend) -> i32;
        fn get_ui_scale(self: &Backend) -> i32;
        fn get_recent_profiles(self: &Backend) -> QStringList;
        fn get_profile_contains_unsaved_changes(self: &Backend) -> bool;
        fn get_profile_looks_unsaved(self: &Backend) -> bool;
        fn get_current_mode(self: &Backend) -> QString;
        fn get_window_title(self: &Backend) -> QString;

        // ---- slots QML calls ----
        #[qinvokable]
        fn select_mode(self: &Backend, mode_name: &QString);
        #[qinvokable]
        fn open_program_folder(self: &Backend);
        #[qinvokable]
        fn open_data_folder(self: &Backend);
        #[qinvokable]
        fn request_restart(self: &Backend);
        #[qinvokable]
        fn set_restart_on_exit(self: &Backend, restart: bool);
        #[qinvokable]
        fn emit_config_changed(self: &Backend);
        #[qinvokable]
        fn toggle_active_state(self: &Backend);
        #[qinvokable]
        fn set_command_bridge(self: &Backend, list_fn: &QVariant, run_fn: &QVariant);
        #[qinvokable]
        fn pause_input_highlighting(self: &Backend, holder: &QString);
        #[qinvokable]
        fn resume_input_highlighting(self: &Backend, holder: &QString);
        #[qinvokable]
        fn is_action_expanded(self: &Backend, uuid_str: &QString, index: i32) -> bool;
        #[qinvokable]
        fn set_is_action_expanded(self: &Backend, uuid_str: &QString, index: i32, expanded: bool);
        #[qinvokable]
        fn take_recovery_offer(self: &Backend) -> QVariant;
        #[qinvokable]
        fn restore_recovery(self: &Backend, fpath: &QString) -> bool;
        #[qinvokable]
        fn discard_logical_device(self: &Backend);
        #[qinvokable]
        fn discard_osc_device(self: &Backend);
        #[qinvokable]
        fn discard_device_bindings_layouts(self: &Backend);
        #[qinvokable]
        fn discard_recovery(self: &Backend, fpath: &QString);
        #[qinvokable]
        fn new_profile(self: &Backend);
        #[qinvokable]
        fn unfinished_actions(self: &Backend) -> QVariant;
        #[qinvokable]
        fn save_profile(self: &Backend, qml_url: &QString) -> bool;
        #[qinvokable]
        fn save_problem(self: &Backend) -> QString;
        #[qinvokable]
        fn note_save(self: &Backend, text: &QString);
        #[qinvokable]
        fn profiles_folder_url(self: &Backend) -> QString;
        #[qinvokable]
        fn scripts_folder_url(self: &Backend) -> QString;
        #[qinvokable]
        fn profile_path(self: &Backend) -> QString;
        #[qinvokable]
        fn load_recent_profile(self: &Backend, fpath: &QString);
        #[qinvokable]
        fn load_profile(self: &Backend, fpath: &QString);
        #[qinvokable]
        fn forget_profile(self: &Backend, fpath: &QString);

        // ---- calls Python makes (answers are JSON text: {"ok": value} or {"error": ...}) ----
        #[qinvokable]
        fn call(self: &Backend, name: &QString, args_json: &QString) -> QString;
    }

    impl cxx_qt::Initialize for Backend {}
}

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, RwLock};

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList, QVariant};
use pyo3::prelude::*;
use serde_json::{json, Value};

use crate::backend_python::{Bridge, PyHost};
use crate::device_models_python::report;
use crate::main_window::backend::{BackendRules, HighlightEvent};
use crate::main_window::ui_state::UiStateRules;
use crate::main_window::PyError;

/// What `new_address` hands the object being made (read by its `initialize`).
struct Pending {
    host: Py<PyAny>,
    ui_state: usize,
    ui_rules: Rc<RefCell<UiStateRules>>,
}

thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    /// The exception the last failed `call` raised, for Python to raise again.
    static LAST_ERROR: RefCell<Option<Py<PyAny>>> = const { RefCell::new(None) };
}

/// The exception the last failed `call` answered with, once.
pub fn take_last_error() -> Option<Py<PyAny>> {
    LAST_ERROR.with(|e| e.borrow_mut().take())
}

/// Everything one `Backend` object works with.
pub struct Inner {
    rules: BackendRules,
    slot: Arc<RwLock<Option<Py<PyAny>>>>,
    bridge: Rc<RefCell<Bridge>>,
    ui_state_handle: Option<u64>,
}

/// Rust state behind `Backend`.
#[derive(Default)]
pub struct BackendRust {
    inner: RefCell<Option<Rc<Inner>>>,
}

fn js_call(function: &QVariant, argument: Option<&str>) -> String {
    let text = argument.map_or_else(QString::default, QString::from);
    qobject::js_call(function, &text, argument.is_some()).to_string()
}

fn js_callable(function: &QVariant) -> bool {
    qobject::js_callable(function)
}

impl cxx_qt::Initialize for qobject::Backend {
    fn initialize(self: std::pin::Pin<&mut Self>) {
        let pending = PENDING.with(|p| p.borrow_mut().take());
        if let Some(pending) = pending {
            let slot = Arc::new(RwLock::new(Some(pending.host)));
            let handle = (pending.ui_state != 0).then(|| qobject::bk_keep_object(pending.ui_state));
            *self.rust().inner.borrow_mut() = Some(Rc::new(Inner {
                rules: BackendRules::with_ui_state(pending.ui_rules),
                slot,
                bridge: Rc::new(RefCell::new(Bridge::default())),
                ui_state_handle: handle,
            }));
        }
    }
}

impl qobject::Backend {
    fn inner(&self) -> Option<Rc<Inner>> {
        self.rust().inner.borrow().clone()
    }

    fn host(inner: &Inner) -> PyHost {
        PyHost {
            slot: inner.slot.clone(),
            bridge: inner.bridge.clone(),
            js_call,
            js_callable,
        }
    }

    /// Runs `f` with the rules and a host; `None` while the object has no Python host.
    fn with<T>(&self, f: impl FnOnce(&BackendRules, &mut PyHost) -> T) -> Option<T> {
        let inner = self.inner()?;
        let mut host = Self::host(&inner);
        Some(f(&inner.rules, &mut host))
    }

    /// A slot QML calls: an exception goes to `sys.excepthook` like a Python slot that raised.
    fn slot(&self, f: impl FnOnce(&BackendRules, &mut PyHost) -> Result<(), PyError>) {
        if let Some(Err(e)) = self.with(f) {
            report(&e);
        }
    }

    /// Reads one Python-owned property: `host.get(name)`; a failure is what PySide did for a
    /// property getter that raised (excepthook, a warning, a JavaScript error in QML).
    fn read<T: Default>(
        &self,
        name: &str,
        property: &str,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> T {
        let Some(inner) = self.inner() else {
            return T::default();
        };
        match crate::input_identifier_python::call_backend(&inner.slot, name, (), extract) {
            Ok(value) => value,
            Err(e) => {
                report(&e);
                qobject::backend_raise(
                    self,
                    &QString::from(property),
                    &QString::from(e.message.as_str()),
                );
                T::default()
            }
        }
    }

    fn get_gremlin_version(&self) -> QString {
        QString::from(
            self.read("get_gremlin_version", "gremlinVersion", |v| {
                v.extract::<String>()
            })
            .as_str(),
        )
    }

    fn get_ui_state(&self) -> QVariant {
        match self.inner().and_then(|i| i.ui_state_handle) {
            Some(handle) => qobject::bk_kept_variant(handle),
            None => QVariant::default(),
        }
    }

    fn get_gremlin_paused(&self) -> bool {
        self.read("get_gremlin_paused", "gremlinPaused", |v| v.extract())
    }

    fn get_gremlin_active(&self) -> bool {
        self.read("get_gremlin_active", "gremlinActive", |v| v.extract())
    }

    fn get_gremlin_starting(&self) -> bool {
        self.inner().is_some_and(|i| i.rules.starting())
    }

    fn get_use_dark_mode(&self) -> bool {
        self.read("get_use_dark_mode", "useDarkMode", |v| v.extract())
    }

    fn get_health_broken_count(&self) -> i32 {
        self.read("get_health_broken_count", "healthBrokenCount", |v| {
            v.extract()
        })
    }

    fn get_ui_scale(&self) -> i32 {
        self.read("get_ui_scale", "uiScale", |v| v.extract())
    }

    fn get_recent_profiles(&self) -> QStringList {
        let items: Vec<String> =
            self.read("get_recent_profiles", "recentProfiles", |v| v.extract());
        let mut list = QStringList::default();
        for item in items {
            list.append(QString::from(item.as_str()));
        }
        list
    }

    fn get_profile_contains_unsaved_changes(&self) -> bool {
        self.read(
            "get_profile_contains_unsaved_changes",
            "profileContainsUnsavedChanges",
            |v| v.extract(),
        )
    }

    fn get_profile_looks_unsaved(&self) -> bool {
        self.read("get_profile_looks_unsaved", "profileLooksUnsaved", |v| {
            v.extract()
        })
    }

    fn get_current_mode(&self) -> QString {
        QString::from(
            self.read("get_current_mode", "currentMode", |v| v.extract::<String>())
                .as_str(),
        )
    }

    fn get_window_title(&self) -> QString {
        self.with(|rules, host| rules.window_title(host))
            .map_or_else(QString::default, |t| QString::from(t.as_str()))
    }

    // ---- slots QML calls ----

    fn select_mode(&self, mode_name: &QString) {
        let name = mode_name.to_string();
        self.slot(|r, h| r.select_mode(h, Some(&name)));
    }

    fn open_program_folder(&self) {
        self.slot(|_, h| h.call_plain("open_program_folder"));
    }

    fn open_data_folder(&self) {
        self.slot(|_, h| h.call_plain("open_data_folder"));
    }

    fn request_restart(&self) {
        self.slot(|_, h| h.call_plain("request_restart"));
    }

    fn set_restart_on_exit(&self, restart: bool) {
        self.slot(|_, h| h.call_flag("set_restart_on_exit", restart));
    }

    fn emit_config_changed(&self) {
        self.slot(|_, h| h.call_plain("emit_config_changed"));
    }

    fn toggle_active_state(&self) {
        self.slot(|r, h| r.toggle_active_state(h));
    }

    fn set_command_bridge(&self, list_fn: &QVariant, run_fn: &QVariant) {
        let Some(inner) = self.inner() else { return };
        let valid = |v: &QVariant| (!v.is_null()).then(|| v.clone());
        {
            let mut bridge = inner.bridge.borrow_mut();
            bridge.list = valid(list_fn);
            bridge.run = valid(run_fn);
        }
        inner
            .rules
            .set_command_bridge(!list_fn.is_null(), !run_fn.is_null());
    }

    fn pause_input_highlighting(&self, holder: &QString) {
        let holder = holder.to_string();
        self.slot(|_, h| h.call_text("hold_highlight", &holder));
    }

    fn resume_input_highlighting(&self, holder: &QString) {
        let holder = holder.to_string();
        self.slot(|_, h| h.call_text("release_highlight", &holder));
    }

    fn is_action_expanded(&self, uuid_str: &QString, index: i32) -> bool {
        let text = uuid_str.to_string();
        match self.with(|r, _| r.is_action_expanded(&text, i64::from(index))) {
            Some(Ok(value)) => value,
            Some(Err(e)) => {
                report(&e);
                false
            }
            None => false,
        }
    }

    fn set_is_action_expanded(&self, uuid_str: &QString, index: i32, expanded: bool) {
        let text = uuid_str.to_string();
        self.slot(|r, _| r.set_is_action_expanded(&text, i64::from(index), expanded));
    }

    fn take_recovery_offer(&self) -> QVariant {
        let offer = self.inner().and_then(|i| i.rules.take_recovery_offer());
        let text = offer.map_or_else(|| "{}".to_owned(), |v| v.to_string());
        qobject::json_variant(&QString::from(text.as_str()))
    }

    fn restore_recovery(&self, fpath: &QString) -> bool {
        let path = fpath.to_string();
        self.with(|_, h| h.call_text_bool("restore_recovery", &path))
            .unwrap_or(false)
    }

    fn discard_logical_device(&self) {
        self.slot(|_, h| h.call_plain("discard_logical_device"));
    }

    fn discard_osc_device(&self) {
        self.slot(|_, h| h.call_plain("discard_osc_device"));
    }

    fn discard_device_bindings_layouts(&self) {
        self.slot(|_, h| h.call_plain("discard_device_bindings_layouts"));
    }

    fn discard_recovery(&self, fpath: &QString) {
        let path = fpath.to_string();
        self.slot(|_, h| h.call_text("discard_recovery", &path));
    }

    fn new_profile(&self) {
        self.slot(|r, h| r.new_profile(h));
    }

    fn unfinished_actions(&self) -> QVariant {
        let text = self
            .with(|_, h| h.call_text_string("unfinished_actions", ""))
            .unwrap_or_else(|| "[]".to_owned());
        qobject::json_variant(&QString::from(text.as_str()))
    }

    fn save_profile(&self, qml_url: &QString) -> bool {
        let url = qml_url.to_string();
        self.with(|r, h| r.save_profile(h, Some(&url)))
            .unwrap_or(false)
    }

    fn save_problem(&self) -> QString {
        QString::from(
            self.inner()
                .map_or_else(String::new, |i| i.rules.save_problem())
                .as_str(),
        )
    }

    fn note_save(&self, text: &QString) {
        let text = text.to_string();
        self.slot(|_, h| h.call_text("note_save", &text));
    }

    fn profiles_folder_url(&self) -> QString {
        QString::from(
            self.with(|_, h| h.call_text_string("profiles_folder_url", ""))
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn scripts_folder_url(&self) -> QString {
        QString::from(
            self.with(|_, h| h.call_text_string("scripts_folder_url", ""))
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn profile_path(&self) -> QString {
        QString::from(
            self.with(|r, h| r.profile_path(h))
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn load_recent_profile(&self, fpath: &QString) {
        let path = fpath.to_string();
        self.slot(|r, h| r.load_recent_profile(h, &path));
    }

    fn load_profile(&self, fpath: &QString) {
        let path = fpath.to_string();
        self.slot(|r, h| r.load_profile(h, &path));
    }

    fn forget_profile(&self, fpath: &QString) {
        let path = fpath.to_string();
        self.slot(|r, h| {
            r.forget_profile(h, &path);
            Ok(())
        });
    }

    /// The calls Python makes: `{"ok": value}` or `{"error": {"class", "message", "code"}}`
    /// (the exception itself is kept for `take_last_error`).
    fn call(&self, name: &QString, args_json: &QString) -> QString {
        let name = name.to_string();
        let args: Value = serde_json::from_str(&args_json.to_string()).unwrap_or(Value::Null);
        let answer = self
            .with(|rules, host| dispatch(rules, host, &name, &args))
            .unwrap_or_else(|| Err(PyError::new("RuntimeError", "the backend has no host")));
        let text = match answer {
            Ok(value) => json!({ "ok": value }),
            Err(e) => {
                let kept = e
                    .source
                    .as_ref()
                    .and_then(|s| s.0.downcast_ref::<PyErr>())
                    .map(|err| {
                        crate::python::with_gil(|py| err.value(py).clone().unbind().into_any())
                    });
                LAST_ERROR.with(|slot| *slot.borrow_mut() = kept);
                json!({"error": {"class": e.class, "message": e.message, "code": e.code}})
            }
        };
        QString::from(text.to_string().as_str())
    }
}

/// The calls Python makes by name.
fn dispatch(
    rules: &BackendRules,
    host: &mut PyHost,
    name: &str,
    args: &Value,
) -> Result<Value, PyError> {
    // What Python's own `threads.assert_main` said first in each of these.
    let main_only = match name {
        "activate_gremlin" => Some("Backend.activate_gremlin"),
        "on_run_started" => Some("Backend._on_run_started"),
        "on_run_stopped" => Some("Backend._on_run_stopped"),
        "on_mode_changed" => Some("Backend._on_mode_changed"),
        "select_mode" => Some("Backend.selectMode"),
        "run_profile" => Some("Backend.run_profile"),
        "command_list" => Some("Backend.command_list"),
        "run_command_id" => Some("Backend.run_command_id"),
        _ => None,
    };
    if let Some(what) = main_only {
        host.assert_main_checked(what)?;
    }
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("").to_owned();
    let flag = |i: usize| args.get(i).and_then(Value::as_bool).unwrap_or(false);
    match name {
        "activate_gremlin" => rules.activate_gremlin(host, flag(0)).map(|()| Value::Null),
        "on_run_started" => {
            rules.on_run_started(host, flag(0), &text(1));
            Ok(Value::Null)
        }
        "on_run_stopped" => {
            rules.on_run_stopped(host);
            Ok(Value::Null)
        }
        "device_change" => rules.device_change(host).map(|()| Value::Null),
        "on_mode_changed" => {
            let given = args.get(0).and_then(Value::as_str);
            rules.on_mode_changed(host, given);
            Ok(Value::Null)
        }
        "active_process_changed" => rules
            .active_process_changed(host, &text(0))
            .map(|()| Value::Null),
        "highlight_input" => {
            let event = HighlightEvent {
                device_guid: text(0),
                event_type: crate::main_window::device::type_from_text(&text(1))?,
                identifier: gremlin_core::references::IdKey::Num(
                    args.get(2).and_then(Value::as_i64).unwrap_or(0),
                ),
                synthetic: flag(3),
            };
            rules.highlight_input(host, &event);
            Ok(Value::Null)
        }
        "command_list" => rules.command_list(host).map(|rows| {
            Value::Array(
                rows.into_iter()
                    .map(|r| json!({"id": r.id, "text": r.text, "group": r.group, "window": r.window}))
                    .collect(),
            )
        }),
        "run_command_id" => rules.run_command_id(host, &text(0)).map(Value::Bool),
        "api_command_run" => rules
            .api_command_run(host, args.get(0))
            .map(|ran| json!({ "ran": ran })),
        "run_profile" => rules.run_profile(host, &text(0)).map(Value::Bool),
        "open_last_profile" => rules.open_last_profile(host, &text(0)).map(|()| Value::Null),
        "load_profile_file" => rules
            .load_profile_file(host, &text(0), args.get(1).and_then(Value::as_bool).unwrap_or(true))
            .map(Value::Bool),
        "select_mode" => rules
            .select_mode(host, args.get(0).and_then(Value::as_str))
            .map(|()| Value::Null),
        "toggle_active_state" => rules.toggle_active_state(host).map(|()| Value::Null),
        "load_profile" => rules.load_profile(host, &text(0)).map(|()| Value::Null),
        "load_recent_profile" => rules
            .load_recent_profile(host, &text(0))
            .map(|()| Value::Null),
        "new_profile" => rules.new_profile(host).map(|()| Value::Null),
        "forget_profile" => {
            rules.forget_profile(host, &text(0));
            Ok(Value::Null)
        }
        "is_action_expanded" => rules
            .is_action_expanded(&text(0), args.get(1).and_then(Value::as_i64).unwrap_or(0))
            .map(Value::Bool),
        "set_is_action_expanded" => rules
            .set_is_action_expanded(&text(0), args.get(1).and_then(Value::as_i64).unwrap_or(0), flag(2))
            .map(|()| Value::Null),
        "cant_send_notice" => Ok(Value::String(BackendRules::cant_send_notice(host))),
        "load_notes" => {
            let list = |i: usize| -> Vec<String> {
                args.get(i)
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default()
            };
            Ok(Value::Array(
                BackendRules::load_notes(&list(0), &list(1))
                    .into_iter()
                    .map(|(title, text)| json!([title, text]))
                    .collect(),
            ))
        }
        "read_profile" => rules.read_profile(host, &text(0)).map(|()| Value::Null),
        "command_bridge" => Ok(Value::Bool(rules.command_bridge(host))),
        "record_profile_use" => {
            rules.record_profile_use(host, &text(0));
            Ok(Value::Null)
        }
        "set_recovery_offer" => {
            let offer = args.get(0).filter(|v| !v.is_null()).cloned();
            rules.set_recovery_offer(host, offer);
            Ok(Value::Null)
        }
        "state" => Ok(json!({
            "starting": rules.starting(),
            "wanted_active": rules.wanted_active(),
            "autoload_held": rules.autoload_held(),
            "autoload_missing": rules.autoload_missing(),
            "load_problem": rules.load_problem(),
            "save_failure": rules.save_failure(),
            "save_problem": rules.save_problem(),
            "last_save_problem": rules.last_save_problem(),
            "recovery_offer": rules.recovery_offer(),
        })),
        "set_state" => {
            if let Some(v) = args.get(0).and_then(|a| a.get("wanted_active")).and_then(Value::as_bool) {
                rules.set_wanted_active(v);
            }
            if let Some(v) = args.get(0).and_then(|a| a.get("starting")).and_then(Value::as_bool) {
                rules.set_starting(v);
            }
            if let Some(state) = args.get(0).filter(|a| a.get("autoload_missing").is_some()) {
                let held = state.get("autoload_held").and_then(Value::as_str).map(str::to_owned);
                let missing = state["autoload_missing"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default();
                rules.set_autoload(held, missing);
            }
            if let Some(v) = args.get(0).and_then(|a| a.get("load_problem")).and_then(Value::as_str) {
                rules.set_load_problem(v);
            }
            Ok(Value::Null)
        }
        "flush_ui" => {
            rules.flush_ui(host);
            Ok(Value::Null)
        }
        other => Err(PyError::new("AttributeError", format!("no call {other}"))),
    }
}

/// A new `Backend` as a `QObject*` address, owned by the QObject at `parent` (0: none). `host` is
/// the Python host object and `ui_state` the address of its `UIState` (whose rules it shares).
pub fn new_address(host: Py<PyAny>, ui_state: usize, parent: usize) -> usize {
    let ui_rules = crate::ui_state_model::shared_rules(ui_state)
        .unwrap_or_else(|| Rc::new(RefCell::new(UiStateRules::new())));
    PENDING.with(|p| {
        *p.borrow_mut() = Some(Pending {
            host,
            ui_state,
            ui_rules,
        });
    });
    qobject::new_backend(parent) as usize
}
