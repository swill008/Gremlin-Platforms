// SPDX-License-Identifier: GPL-3.0-only

//! `Backend` (H25 part b): the main window's context property `backend`, as a Rust QObject.
//! The rules are [`crate::main_window::backend::BackendRules`]
//! (golden-tested) and everything the rules call out to is the object's
//! [`BackendLink`] (MAIN-HOSTS): the Rust program's (`backends::main_backend`, over the
//! owners).
//!
//! Every slot takes `&self`: the rules and this object's state are `Cell`/`RefCell` fields held
//! only for single reads and writes, so a handler that runs from a signal this object sent (a
//! QML binding reading `gremlinActive`, a script handler calling `loadProfile`) can read and
//! call this object again. Signals are sent in the order the rules
//! ask: by the link through [`BackendObject::emit_own`] (`src/backend.cpp`), or by the host
//! (`QMetaObject.invokeMethod` on the signal).
//!
//! `setCommandBridge(list, run)` keeps the two JavaScript functions (as QVariants of QJSValue)
//! here and calls them through C++ (`src/backend.cpp`); `setActionBridge(list, run)` keeps the
//! action list's two and `setOpenIdBridge(list, run)` the page and editor open ids' two (13
//! S143), each called with the request's JSON text.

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
        fn js_call(
            function: &QVariant,
            argument: &QString,
            with_argument: bool,
            second: &QString,
            with_second: bool,
        ) -> QString;
        #[cxx_name = "gremlin_ui_js_callable"]
        fn js_callable(function: &QVariant) -> bool;
        #[cxx_name = "gremlin_ui_json_variant"]
        fn json_variant(json: &QString) -> QVariant;
        #[cxx_name = "gremlin_ui_keep_object"]
        fn bk_keep_object(address: usize) -> u64;
        #[cxx_name = "gremlin_ui_kept_variant"]
        fn bk_kept_variant(handle: u64) -> QVariant;
        #[cxx_name = "gremlin_ui_object_emit"]
        fn object_emit(address: usize, name: &QString, args: &QStringList) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, gremlin_version, READ = get_gremlin_version, NOTIFY = property_changed)]
        #[qproperty(QString, release_name, READ = get_release_name, NOTIFY = property_changed)]
        #[qproperty(QVariant, ui_state, READ = get_ui_state, NOTIFY = ui_changed)]
        #[qproperty(bool, gremlin_paused, READ = get_gremlin_paused, NOTIFY = activity_changed)]
        #[qproperty(bool, gremlin_active, READ = get_gremlin_active, NOTIFY = activity_changed)]
        #[qproperty(bool, gremlin_starting, READ = get_gremlin_starting, NOTIFY = activity_changed)]
        #[qproperty(bool, use_dark_mode, READ = get_use_dark_mode, NOTIFY = property_changed)]
        #[qproperty(i32, health_broken_count, READ = get_health_broken_count, NOTIFY = health_changed)]
        #[qproperty(bool, qml_debug_on, READ = get_qml_debug_on, NOTIFY = property_changed)]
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
        fn get_release_name(self: &Backend) -> QString;
        fn get_ui_state(self: &Backend) -> QVariant;
        fn get_gremlin_paused(self: &Backend) -> bool;
        fn get_gremlin_active(self: &Backend) -> bool;
        fn get_gremlin_starting(self: &Backend) -> bool;
        fn get_use_dark_mode(self: &Backend) -> bool;
        fn get_health_broken_count(self: &Backend) -> i32;
        fn get_qml_debug_on(self: &Backend) -> bool;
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
        fn set_next_start_qml_debug(self: &Backend, on: bool);
        #[qinvokable]
        fn qml_debug_restart_refusal(self: &Backend) -> QString;
        #[qinvokable]
        fn emit_config_changed(self: &Backend);
        #[qinvokable]
        fn toggle_active_state(self: &Backend);
        #[qinvokable]
        fn set_command_bridge(self: &Backend, list_fn: &QVariant, run_fn: &QVariant);
        #[qinvokable]
        fn set_action_bridge(self: &Backend, list_fn: &QVariant, run_fn: &QVariant);
        #[qinvokable]
        fn set_open_id_bridge(self: &Backend, list_fn: &QVariant, run_fn: &QVariant);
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
        fn save_profile_confirmed(self: &Backend, qml_url: &QString) -> bool;
        #[qinvokable]
        fn characters_replaced(self: &Backend) -> bool;
        #[qinvokable]
        fn save_problem(self: &Backend) -> QString;
        #[qinvokable]
        fn last_write_failure(self: &Backend) -> QString;
        #[qinvokable]
        fn note_save(self: &Backend, text: &QString);
        #[qinvokable]
        fn profiles_folder_url(self: &Backend) -> QString;
        #[qinvokable]
        fn to_local_path(self: &Backend, url: &QString) -> QString;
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
        // ONE-TIME (OT-8): removed with the update window.
        /// Whether the file is a profile in the old layout (16 S279, S303): MainConvert.qml asks
        /// before a person's Load, Recent (MainProfileSave), Search or Device Pack import loads it.
        #[qinvokable]
        fn is_old_layout_profile(self: &Backend, path: &QString) -> bool;

        // ---- calls the program makes (answers are JSON text: {"ok": value} or {"error": ...}) ----
        #[qinvokable]
        fn call(self: &Backend, name: &QString, args_json: &QString) -> QString;
    }

    impl cxx_qt::Initialize for Backend {}
}

use std::cell::RefCell;
use std::rc::Rc;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList, QVariant};
use serde_json::{json, Value};

use crate::main_window::backend::api_save::{api_save, BackendSave};
use crate::main_window::backend::{
    is_old_layout_file, ActionJs, BackendHost, BackendRules, HighlightEvent, JsResult,
};
use crate::main_window::hosts::{facts, BackendLink, BackendObject};
use crate::main_window::ui_state::UiStateRules;
use crate::main_window::MainError;

/// What `new_address` hands the object being made (read by its `initialize`).
struct Pending {
    link: Rc<dyn BackendLink>,
    ui_state: usize,
    ui_rules: Rc<RefCell<UiStateRules>>,
}

thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    /// Every `Backend` made on this thread, by its address (for [`call_address`]).
    static LIVE: RefCell<std::collections::HashMap<usize, std::rc::Weak<Inner>>> =
        RefCell::new(std::collections::HashMap::new());
}

/// The two JavaScript functions `setCommandBridge` was given (QVariants of QJSValue).
#[derive(Default)]
struct Bridge {
    list: Option<QVariant>,
    run: Option<QVariant>,
    /// `setActionBridge`'s two (13 S118).
    action_list: Option<QVariant>,
    action_run: Option<QVariant>,
    /// `setOpenIdBridge`'s two (13 S143).
    open_id_list: Option<QVariant>,
    open_id_run: Option<QVariant>,
}

impl Bridge {
    /// The function an [`ActionJs`] call names.
    fn function(&self, which: &str) -> Option<&QVariant> {
        match which {
            "action_list" => self.action_list.as_ref(),
            "action_run" => self.action_run.as_ref(),
            "open_id_list" => self.open_id_list.as_ref(),
            "run_open_id" => self.open_id_run.as_ref(),
            _ => None,
        }
    }
}

/// The action list's and the open ids' functions as the rules call them.
struct InnerActionJs<'a>(&'a Inner);

impl ActionJs for InnerActionJs<'_> {
    fn callable(&mut self, which: &str) -> bool {
        self.0
            .bridge
            .borrow()
            .function(which)
            .is_some_and(qobject::js_callable)
    }

    fn call(&mut self, which: &str, request: &str) -> JsResult {
        // Cloned first: the call may reach this object again.
        let function = self.0.bridge.borrow().function(which).cloned();
        function.map_or_else(JsResult::default, |f| js_call(&f, &[request]))
    }
}

/// Everything one `Backend` object works with.
pub struct Inner {
    rules: BackendRules,
    link: Rc<dyn BackendLink>,
    bridge: RefCell<Bridge>,
    /// The object's own address (for its signals).
    address: usize,
    /// Its `UIState`'s address (0: none) and the guarded handle to it.
    ui_state: usize,
    ui_state_handle: Option<u64>,
}

/// Rust state behind `Backend`.
#[derive(Default)]
pub struct BackendRust {
    inner: RefCell<Option<Rc<Inner>>>,
}

/// The JSON C++ gave for a JavaScript call: {"error", "variant", "text", "bool"}.
fn js_result(text: &str) -> JsResult {
    let value: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    JsResult {
        is_error: value["error"].as_bool().unwrap_or(false),
        variant: value.get("variant").filter(|v| !v.is_null()).cloned(),
        text: value["text"].as_str().unwrap_or("").to_owned(),
        bool_value: value["bool"].as_bool().unwrap_or(false),
    }
}

/// Calls a bridge function with none, one or two text arguments (the run of a menu command
/// takes its id and its arguments as JSON text, 13 S162).
fn js_call(function: &QVariant, arguments: &[&str]) -> JsResult {
    let text = |at: usize| {
        arguments
            .get(at)
            .map_or_else(QString::default, |a| QString::from(*a))
    };
    js_result(
        &qobject::js_call(
            function,
            &text(0),
            !arguments.is_empty(),
            &text(1),
            arguments.len() > 1,
        )
        .to_string(),
    )
}

/// Sends the signal `name` of the QObject at `address` now, with the arguments given.
fn emit_signal(address: usize, name: &str, args: &[String]) {
    if address == 0 {
        return;
    }
    let mut list = QStringList::default();
    for arg in args {
        list.append(QString::from(arg.as_str()));
    }
    if !qobject::object_emit(address, &QString::from(name), &list) {
        log::error!(target: "system", "Backend: no signal {name} with {} arguments", args.len());
    }
}

impl BackendObject for Inner {
    fn js_callable(&self, which: &str) -> bool {
        let bridge = self.bridge.borrow();
        let function = if which == "list" {
            bridge.list.as_ref()
        } else {
            bridge.run.as_ref()
        };
        function.is_some_and(qobject::js_callable)
    }

    fn js_call_list(&self) -> JsResult {
        let function = self.bridge.borrow().list.clone();
        function.map_or_else(JsResult::default, |f| js_call(&f, &[]))
    }

    fn js_call_run(&self, command_id: &str, args: &str) -> JsResult {
        let function = self.bridge.borrow().run.clone();
        function.map_or_else(JsResult::default, |f| js_call(&f, &[command_id, args]))
    }

    fn emit_own(&self, name: &str, args: &[String]) {
        emit_signal(self.address, name, args);
        if name == "activityChanged" {
            // Copied first: a follower may add another.
            let followers: Vec<_> = lock_followers().clone();
            for follower in followers {
                follower();
            }
        }
    }

    fn emit_ui(&self, name: &str) {
        emit_signal(self.ui_state, name, &[]);
    }

    fn set_ui_mode(&self, name: &str) {
        self.rules.ui().set_current_mode(name);
        let mut host = self.link.host(self);
        self.rules.flush_ui(&mut *host);
    }

    fn call(&self, name: &str, args: &Value) -> Value {
        call_inner(Some(self), name, args)
    }
}

impl cxx_qt::Initialize for qobject::Backend {
    fn initialize(self: std::pin::Pin<&mut Self>) {
        let pending = PENDING.with(|p| p.borrow_mut().take());
        if let Some(pending) = pending {
            let address = &*self as *const Self as usize;
            let handle = (pending.ui_state != 0).then(|| qobject::bk_keep_object(pending.ui_state));
            let inner = Rc::new(Inner {
                rules: BackendRules::with_ui_state(pending.ui_rules),
                link: pending.link,
                bridge: RefCell::new(Bridge::default()),
                address,
                ui_state: pending.ui_state,
                ui_state_handle: handle,
            });
            LIVE.with(|live| {
                let mut live = live.borrow_mut();
                live.retain(|_, weak| weak.strong_count() > 0);
                live.insert(address, Rc::downgrade(&inner));
            });
            *self.rust().inner.borrow_mut() = Some(inner);
        }
    }
}

fn report(error: &MainError) {
    facts().report(error);
}

impl qobject::Backend {
    fn inner(&self) -> Option<Rc<Inner>> {
        self.rust().inner.borrow().clone()
    }

    /// Runs `f` with the rules and a host; `None` while the object has no link.
    fn with<T>(&self, f: impl FnOnce(&BackendRules, &mut dyn BackendHost) -> T) -> Option<T> {
        let inner = self.inner()?;
        let mut host = inner.link.host(&*inner);
        Some(f(&inner.rules, &mut *host))
    }

    /// Runs `f` with the link and this object's side.
    fn with_link<T>(&self, f: impl FnOnce(&dyn BackendLink, &dyn BackendObject) -> T) -> Option<T> {
        let inner = self.inner()?;
        Some(f(&*inner.link, &*inner))
    }

    /// A slot QML calls: an error is reported as a failed slot is.
    fn slot(&self, f: impl FnOnce(&BackendRules, &mut dyn BackendHost) -> Result<(), MainError>) {
        if let Some(Err(e)) = self.with(f) {
            report(&e);
        }
    }

    /// A slot the link does.
    fn link_slot(
        &self,
        f: impl FnOnce(&dyn BackendLink, &dyn BackendObject) -> Result<(), MainError>,
    ) {
        if let Some(Err(e)) = self.with_link(f) {
            report(&e);
        }
    }

    /// Reads one property the link owns; a failure is reported like any property
    /// getter that raised (a warning, a JavaScript error in QML).
    fn read<T: Default>(
        &self,
        property: &str,
        get: impl FnOnce(&dyn BackendLink) -> Result<T, MainError>,
    ) -> T {
        let Some(inner) = self.inner() else {
            return T::default();
        };
        match get(&*inner.link) {
            Ok(value) => value,
            Err(e) => {
                report(&e);
                qobject::backend_raise(self, &QString::from(property), &QString::from(e.detail()));
                T::default()
            }
        }
    }

    fn get_gremlin_version(&self) -> QString {
        QString::from(
            self.read("gremlinVersion", |l| l.gremlin_version())
                .as_str(),
        )
    }

    fn get_release_name(&self) -> QString {
        QString::from(self.read("releaseName", |l| l.release_name()).as_str())
    }

    fn get_ui_state(&self) -> QVariant {
        match self.inner().and_then(|i| i.ui_state_handle) {
            Some(handle) => qobject::bk_kept_variant(handle),
            None => QVariant::default(),
        }
    }

    fn get_gremlin_paused(&self) -> bool {
        self.read("gremlinPaused", |l| l.gremlin_paused())
    }

    fn get_gremlin_active(&self) -> bool {
        self.read("gremlinActive", |l| l.gremlin_active())
    }

    fn get_gremlin_starting(&self) -> bool {
        self.inner().is_some_and(|i| i.rules.starting())
    }

    fn get_use_dark_mode(&self) -> bool {
        self.read("useDarkMode", |l| l.use_dark_mode())
    }

    fn get_health_broken_count(&self) -> i32 {
        self.read("healthBrokenCount", |l| l.health_broken_count())
    }

    fn get_qml_debug_on(&self) -> bool {
        self.read("qmlDebugOn", |l| l.qml_debug_on())
    }

    fn get_ui_scale(&self) -> i32 {
        self.read("uiScale", |l| l.ui_scale())
    }

    fn get_recent_profiles(&self) -> QStringList {
        let items = self.read("recentProfiles", |l| l.recent_profiles());
        let mut list = QStringList::default();
        for item in items {
            list.append(QString::from(item.as_str()));
        }
        list
    }

    fn get_profile_contains_unsaved_changes(&self) -> bool {
        self.read("profileContainsUnsavedChanges", |l| {
            l.profile_contains_unsaved_changes()
        })
    }

    fn get_profile_looks_unsaved(&self) -> bool {
        self.read("profileLooksUnsaved", |l| l.profile_looks_unsaved())
    }

    fn get_current_mode(&self) -> QString {
        let mode = self
            .with(|rules, _| rules.window_mode())
            .unwrap_or_default();
        QString::from(mode.as_str())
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
        self.link_slot(|l, _| l.open_program_folder());
    }

    fn open_data_folder(&self) {
        self.link_slot(|l, _| l.open_data_folder());
    }

    fn request_restart(&self) {
        self.link_slot(|l, o| l.request_restart(o));
    }

    fn set_restart_on_exit(&self, restart: bool) {
        self.link_slot(|l, _| l.set_restart_on_exit(restart));
    }

    fn qml_debug_restart_refusal(&self) -> QString {
        QString::from(
            self.read("qmlDebugRestartRefusal", |l| l.qml_debug_restart_refusal())
                .as_str(),
        )
    }

    fn set_next_start_qml_debug(&self, on: bool) {
        self.link_slot(|l, _| l.set_next_start_qml_debug(on));
    }

    fn emit_config_changed(&self) {
        self.link_slot(|l, _| l.emit_config_changed());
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

    fn set_action_bridge(&self, list_fn: &QVariant, run_fn: &QVariant) {
        let Some(inner) = self.inner() else { return };
        let valid = |v: &QVariant| (!v.is_null()).then(|| v.clone());
        {
            let mut bridge = inner.bridge.borrow_mut();
            bridge.action_list = valid(list_fn);
            bridge.action_run = valid(run_fn);
        }
        inner
            .rules
            .set_action_bridge(!list_fn.is_null(), !run_fn.is_null());
    }

    fn set_open_id_bridge(&self, list_fn: &QVariant, run_fn: &QVariant) {
        let Some(inner) = self.inner() else { return };
        let valid = |v: &QVariant| (!v.is_null()).then(|| v.clone());
        {
            let mut bridge = inner.bridge.borrow_mut();
            bridge.open_id_list = valid(list_fn);
            bridge.open_id_run = valid(run_fn);
        }
        inner
            .rules
            .set_open_id_bridge(!list_fn.is_null(), !run_fn.is_null());
    }

    fn pause_input_highlighting(&self, holder: &QString) {
        let holder = holder.to_string();
        self.slot(|_, h| {
            h.hold_highlight(&holder);
            Ok(())
        });
    }

    fn resume_input_highlighting(&self, holder: &QString) {
        let holder = holder.to_string();
        self.slot(|_, h| {
            h.release_highlight(&holder);
            Ok(())
        });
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
        self.with_link(|l, o| l.restore_recovery(o, &path))
            .unwrap_or(false)
    }

    fn discard_logical_device(&self) {
        self.link_slot(|l, _| l.discard_logical_device());
    }

    fn discard_osc_device(&self) {
        self.link_slot(|l, _| l.discard_osc_device());
    }

    fn discard_device_bindings_layouts(&self) {
        self.link_slot(|l, _| l.discard_device_bindings_layouts());
    }

    fn discard_recovery(&self, fpath: &QString) {
        let path = fpath.to_string();
        self.link_slot(|l, _| l.discard_recovery(&path));
    }

    fn new_profile(&self) {
        self.slot(|r, h| r.new_profile(h));
    }

    fn unfinished_actions(&self) -> QVariant {
        let text = self
            .with_link(|l, _| l.unfinished_actions())
            .unwrap_or_else(|| "[]".to_owned());
        qobject::json_variant(&QString::from(text.as_str()))
    }

    fn characters_replaced(&self) -> bool {
        self.with(|_, h| h.profile_characters_replaced())
            .unwrap_or(false)
    }

    fn save_profile_confirmed(&self, qml_url: &QString) -> bool {
        let url = qml_url.to_string();
        self.with(|r, h| r.save_profile_confirmed(h, Some(&url)))
            .unwrap_or(false)
    }

    fn save_profile(&self, qml_url: &QString) -> bool {
        let url = qml_url.to_string();
        self.with(|r, h| r.save_profile(h, Some(&url)))
            .unwrap_or(false)
    }

    fn save_problem(&self) -> QString {
        QString::from(
            self.inner()
                .map_or_else(String::new, |i| i.rules.save_notice())
                .as_str(),
        )
    }

    /// Gripe 93: "<file> wasn't saved: <reason>. Your changes are still open." for the last
    /// module-file write that failed, for the windows whose save only returns false.
    fn last_write_failure(&self) -> QString {
        QString::from(gremlin_core::stores::last_write_failure_notice().as_str())
    }

    fn note_save(&self, text: &QString) {
        let text = text.to_string();
        self.link_slot(|l, o| l.note_save(o, &text));
    }

    /// A chooser's file URL as the local path text (the shared converter).
    fn to_local_path(&self, url: &QString) -> QString {
        QString::from(crate::backends::scripts::to_local_path(&url.to_string()).as_str())
    }

    fn profiles_folder_url(&self) -> QString {
        QString::from(
            self.with_link(|l, _| l.profiles_folder_url())
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn scripts_folder_url(&self) -> QString {
        QString::from(
            self.with_link(|l, _| l.scripts_folder_url())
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

    // ONE-TIME (OT-8): removed with the update window.
    fn is_old_layout_profile(&self, path: &QString) -> bool {
        // CONVWIN's reader of the file (`profile_files.rs`): false for a file that can't be read.
        is_old_layout_file(&path.to_string())
    }

    /// The calls the program makes: `{"ok": value}` or `{"error": {"what", "message", "code"}}`
    /// ([`MainError::from_answer`] reads it back).
    fn call(&self, name: &QString, args_json: &QString) -> QString {
        let name = name.to_string();
        let args: Value = serde_json::from_str(&args_json.to_string()).unwrap_or(Value::Null);
        QString::from(
            call_inner(self.inner().as_deref(), &name, &args)
                .to_string()
                .as_str(),
        )
    }
}

/// One call by name on a `Backend`'s rules (see `call`).
fn call_inner(inner: Option<&Inner>, name: &str, args: &Value) -> Value {
    let answer = match inner {
        Some(inner) => {
            let checked =
                main_only(name).map_or(Ok(()), |what| inner.link.assert_main_checked(what));
            checked.and_then(|()| {
                // CTL-CALLS: `profileContainsUnsavedChanges` for the control API's `state`
                // and `profile.load`.
                // R31: `gremlinPaused`, `gremlinActive` and `currentMode` for `state` too.
                match name {
                    "contains_unsaved" => {
                        return inner
                            .link
                            .profile_contains_unsaved_changes()
                            .map(Value::Bool);
                    }
                    "gremlin_paused" => return inner.link.gremlin_paused().map(Value::Bool),
                    "gremlin_active" => return inner.link.gremlin_active().map(Value::Bool),
                    // 13 S20, S61: the control API's one save: the unfinished-box question, the
                    // save and what it left out.
                    "api_save" => {
                        let mut host = inner.link.host(inner);
                        return api_save(
                            &mut BackendSave {
                                rules: &inner.rules,
                                host: &mut *host,
                                unfinished: &|| inner.link.unfinished_boxes(),
                            },
                            args.get(0),
                        );
                    }
                    "current_mode" => return Ok(Value::String(inner.rules.window_mode())),
                    // 13 S118: the action list, over the two functions this object keeps.
                    "action_list" | "action_run" | "action_bridge" => {
                        let mut host = inner.link.host(inner);
                        let mut js = InnerActionJs(inner);
                        return match name {
                            "action_list" => {
                                inner
                                    .rules
                                    .api_action_list(&mut *host, &mut js, args.get(0))
                            }
                            "action_run" => {
                                inner.rules.api_action_run(&mut *host, &mut js, args.get(0))
                            }
                            _ => Ok(Value::Bool(inner.rules.action_bridge(&mut js))),
                        };
                    }
                    // 13 S143: the page and editor open ids (never in `command_list`).
                    "open_id_list" | "run_open_id" => return open_id_call(inner, name, args),
                    _ => {}
                }
                let mut host = inner.link.host(inner);
                dispatch(&inner.rules, &mut *host, name, args)
            })
        }
        None => Err(MainError::Internal("the backend has no host".to_owned())),
    };
    match answer {
        Ok(value) => json!({ "ok": value }),
        Err(e) => json!({"error": {"what": e.what(), "message": e.detail(), "code": e.code()}}),
    }
}

/// `open_id_list` (`[{id, kind, args}]`) or `run_open_id` [{id, args}] (whether the page
/// shows), over the two functions `setOpenIdBridge` was given (13 S143).
fn open_id_call(inner: &Inner, name: &str, args: &Value) -> Result<Value, MainError> {
    let mut js = InnerActionJs(inner);
    if name == "open_id_list" {
        let rows = inner.rules.open_id_list(&mut js)?;
        return Ok(Value::Array(
            rows.into_iter()
                .map(|r| json!({"id": r.id, "kind": r.kind, "args": r.args}))
                .collect(),
        ));
    }
    let spec = args.get(0);
    let id = spec.and_then(|s| s.get("id")).and_then(Value::as_str);
    let given = spec
        .and_then(|s| s.get("args"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    inner
        .rules
        .run_open_id(&mut js, id.unwrap_or(""), &given)
        .map(Value::Bool)
}

/// The calls that must run on the main thread, each with the text it answers when it does not.
fn main_only(name: &str) -> Option<&'static str> {
    match name {
        "activate_gremlin" => Some("Backend.activate_gremlin"),
        "on_run_started" => Some("Backend._on_run_started"),
        "on_run_stopped" => Some("Backend._on_run_stopped"),
        "on_mode_changed" => Some("Backend._on_mode_changed"),
        "qml_debug_changed" => Some("Backend.qml_debug_changed"),
        "select_mode" => Some("Backend.selectMode"),
        "run_profile" => Some("Backend.run_profile"),
        "command_list" => Some("Backend.command_list"),
        "run_command_id" => Some("Backend.run_command_id"),
        "action_list" => Some("Backend.api_action_list"),
        "action_run" => Some("Backend.api_action_run"),
        "open_id_list" => Some("Backend.open_id_list"),
        "run_open_id" => Some("Backend.run_open_id"),
        _ => None,
    }
}

/// The calls the program makes by name.
fn dispatch(
    rules: &BackendRules,
    host: &mut dyn BackendHost,
    name: &str,
    args: &Value,
) -> Result<Value, MainError> {
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("").to_owned();
    let flag = |i: usize| args.get(i).and_then(Value::as_bool).unwrap_or(false);
    match name {
        // `{"refused": true}` when the input thread refused it (the control API's Stop ends
        // at once, 06 section 12, question 15 a); nothing otherwise.
        "activate_gremlin" => rules.activate_gremlin(host, flag(0)).map(|()| {
            if rules.last_run_command_refused() {
                json!({"refused": true})
            } else {
                Value::Null
            }
        }),
        "on_run_started" => {
            Ok(Value::Bool(rules.on_run_started(host, flag(0), &text(1))))
        }
        "on_run_stopped" => {
            rules.on_run_stopped(host);
            Ok(Value::Null)
        }
        "activity_changed" => {
            // The Run was paused or resumed (`EventHandler.is_active`).
            host.emit("activityChanged", &[]);
            Ok(Value::Null)
        }
        "device_change" => {
            let what = args.get(0).and_then(Value::as_str).unwrap_or("");
            rules.device_change(host, what).map(|()| Value::Null)
        }
        "on_mode_changed" => {
            let given = args.get(0).and_then(Value::as_str);
            rules.on_mode_changed(host, given);
            Ok(Value::Null)
        }
        "qml_debug_changed" => {
            rules.qml_debug_changed(host);
            Ok(Value::Null)
        }
        "active_process_changed" => rules
            .active_process_changed(host, &text(0))
            .map(|()| Value::Null),
        "highlight_input" => {
            let event_type = crate::main_window::device::type_from_text(&text(1))?;
            let event = HighlightEvent {
                device_guid: text(0),
                event_type,
                identifier: gremlin_core::references::IdKey::Num(
                    args.get(2).and_then(Value::as_i64).unwrap_or(0),
                ),
                synthetic: flag(3),
                value: HighlightEvent::value_from_json(event_type, args.get(4)),
            };
            rules.highlight_input(host, &event);
            Ok(Value::Null)
        }
        "follow_editor" => {
            rules.follow_editor(host, &text(0), &text(1));
            Ok(Value::Null)
        }
        "command_list" => rules.command_list(host).map(|rows| {
            Value::Array(
                rows.into_iter()
                    .map(|r| {
                        let mut row =
                            json!({"id": r.id, "text": r.text, "group": r.group, "window": r.window});
                        // Only a command that takes arguments says which (13 S162).
                        if !r.optional.is_empty() {
                            row["optional"] = json!(r.optional);
                        }
                        row
                    })
                    .collect(),
            )
        }),
        "run_command_id" => rules.run_command_id(host, &text(0), &text(1)).map(Value::Bool),
        "api_command_run" => rules
            .api_command_run(host, args.get(0))
            .map(|ran| json!({ "ran": ran })),
        "run_profile" => rules.run_profile(host, &text(0)).map(Value::Bool),
        // CTL-CALLS: the open profile's file, for `state`, `profile.load` and the snapshots.
        "profile_path" => Ok(Value::String(rules.profile_path(host))),
        // The control API's `state`: `backend.windowTitle` (the file's name, or "Untitled").
        "window_title" => Ok(Value::String(rules.window_title(host))),
        "open_last_profile" => rules.open_last_profile(host, &text(0)).map(|()| Value::Null),
        "load_profile_file" => rules
            .load_profile_file(host, &text(0), args.get(1).and_then(Value::as_bool).unwrap_or(true))
            .map(Value::Bool),
        "select_mode" => rules
            .select_mode(host, args.get(0).and_then(Value::as_str))
            .map(|()| Value::Null),
        "toggle_active_state" => rules.toggle_active_state(host).map(|()| Value::Null),
        "load_profile" => rules.load_profile(host, &text(0)).map(|()| Value::Null),
        // The control API's `profile.load` says what the read of the open profile noted (replaced characters).
        "load_warnings" => Ok(json!(host.profile_load_warnings())),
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
        // The program's start.
        "profile_changed" => {
            host.emit("profileChanged", &[]);
            Ok(Value::Null)
        }
        other => Err(MainError::NoSuchPart(format!("no call {other}"))),
    }
}

/// A new `Backend` as a `QObject*` address, owned by the QObject at `parent` (0: none). `link`
/// is what it calls out to and `ui_state` the address of its `UIState` (whose rules it shares).
pub fn new_address(link: Rc<dyn BackendLink>, ui_state: usize, parent: usize) -> usize {
    let ui_rules = crate::ui_state_model::shared_rules(ui_state)
        .unwrap_or_else(|| Rc::new(RefCell::new(UiStateRules::new())));
    PENDING.with(|p| {
        *p.borrow_mut() = Some(Pending {
            link,
            ui_state,
            ui_rules,
        });
    });
    qobject::new_backend(parent) as usize
}

type ActivityFollower = std::sync::Arc<dyn Fn() + Send + Sync>;

/// What follows `Backend.activityChanged` (the tray's icon); called on the thread that sent it.
static ACTIVITY_FOLLOWERS: std::sync::Mutex<Vec<ActivityFollower>> =
    std::sync::Mutex::new(Vec::new());

fn lock_followers() -> std::sync::MutexGuard<'static, Vec<ActivityFollower>> {
    ACTIVITY_FOLLOWERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `Backend.activityChanged` connected to `follower` (the main window's `Backend` object
/// signal), for the program's life.
pub fn follow_activity(follower: ActivityFollower) {
    lock_followers().push(follower);
}

/// A `Backend` with no link, only its signals (tests of what follows them).
#[cfg(test)]
pub(crate) fn bare_address() -> usize {
    qobject::new_backend(0) as usize
}

/// Sends a signal of a [`bare_address`] Backend.
#[cfg(test)]
pub(crate) fn emit_bare(address: usize, name: &str, args: &[String]) {
    emit_signal(address, name, args);
}

/// `Backend.call(name, args)` on the `Backend` at `address`, made on this thread (the program's connected slots:
/// a run started or stopped, a mode or device change, the program in front, an input to
/// highlight; the control API's command calls): the JSON answer `call` gives.
pub fn call_address(address: usize, name: &str, args: &Value) -> Value {
    let inner = LIVE.with(|live| live.borrow().get(&address).and_then(std::rc::Weak::upgrade));
    call_inner(inner.as_deref(), name, args)
}

/// Sends the signal `name` of the `Backend` at `address` now (a program-wide notice the
/// `Backend` constructor connected: `uiScaleChanged`, `unsavedChanged`, `activityChanged`,
/// `healthChanged`), with the arguments given.
pub fn emit_address(address: usize, name: &str, args: &[String]) {
    let live = LIVE.with(|live| {
        live.borrow()
            .get(&address)
            .is_some_and(|w| w.strong_count() > 0)
    });
    if live {
        emit_signal(address, name, args);
    }
}
