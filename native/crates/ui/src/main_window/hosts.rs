// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS: what the main window's Qt objects read from outside, as installed hosts,
//! so the objects themselves need no Qt base class (`qt_base`). Two kinds:
//!
//! - [`MainWindowFacts`]: the device lists, the identifier and device facts, the Logical
//!   Device's inputs, the clock and the error report every device model reads (`DeviceListModel`,
//!   `Device`, `InputIdentifier`, `LogicalDeviceSelectorModel`, `DeviceAxisSeries`, `UIState`).
//!   One per process, installed on start: the program installs its own over the owners
//!   (`backends::main_backend`).
//! - [`BackendLink`]: everything one `Backend` object calls besides its rules: the host the
//!   rules call (one per call), the properties and slots its host owns. Given to the object when
//!   it is made.
//!
//! Qt-free: the Qt objects implement [`BackendObject`] (the command bridge's JavaScript calls and
//! their own signals) and hand it to the link for each call.

use std::sync::{Arc, RwLock};

use gremlin_core::event::InputType;
use gremlin_core::references::IdKey;

use super::backend::{BackendHost, JsResult};
use super::device::{
    DeviceFacts, DeviceInfo, DeviceInputFacts, DeviceRow, DeviceSource, LogicalFacts, LogicalInput,
};
use super::MainError;

/// What the device models read (one per process, see the module doc).
pub trait MainWindowFacts: Send + Sync {
    /// `InputIdentifier`'s label and linear index.
    fn identifier(&self) -> &dyn DeviceFacts;
    /// `Device`, `DeviceAxisSeries` and the Backend's device facts.
    fn device(&self) -> &dyn DeviceInputFacts;
    /// The device lists (`DeviceListModel`, `UIState`).
    fn source(&self) -> &dyn DeviceSource;
    /// The Logical Device's inputs (`LogicalDeviceSelectorModel`).
    fn logical(&self) -> &dyn LogicalFacts;
    /// An error a model method, slot or getter raised, reported as the program reports one
    /// (the old program: `sys.excepthook`; Rust: the system log).
    fn report(&self, error: &MainError);
    /// `clock.monotonic()` in seconds.
    fn clock_now(&self) -> f64;
    /// A warning on the "system" log.
    fn log_warning(&self, text: &str);
}

static FACTS: RwLock<Option<Arc<dyn MainWindowFacts>>> = RwLock::new(None);

/// Installs the process's facts (a later install replaces an earlier one).
pub fn install_facts(facts: Arc<dyn MainWindowFacts>) {
    *FACTS.write().unwrap_or_else(|e| e.into_inner()) = Some(facts);
}

/// The installed facts; before any install, facts that raise "not installed" on every call
/// (what the old models did before their backend was installed).
pub fn facts() -> Arc<dyn MainWindowFacts> {
    FACTS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| Arc::new(NotInstalled))
}

/// The facts before any install.
struct NotInstalled;

fn not_installed<T>() -> Result<T, MainError> {
    Err(MainError::Internal(
        "the main window's facts are not installed".to_owned(),
    ))
}

impl DeviceFacts for NotInstalled {
    fn osc_label(&self, _: InputType, _: i64) -> Result<String, MainError> {
        not_installed()
    }
    fn shown_name(&self, _: &str) -> Result<String, MainError> {
        not_installed()
    }
    fn input_label(&self, _: InputType, _: &IdKey, _: &str) -> Result<String, MainError> {
        not_installed()
    }
    fn device_info(&self, _: &str) -> Result<DeviceInfo, MainError> {
        not_installed()
    }
    fn load_mapping(&self, _: &str) -> Result<(), MainError> {
        not_installed()
    }
}

impl DeviceInputFacts for NotInstalled {
    fn mapped_input_label(&self, _: InputType, _: i64, _: &str) -> Result<String, MainError> {
        not_installed()
    }
    fn input_description(
        &self,
        _: &str,
        _: InputType,
        _: i64,
        _: &str,
    ) -> Result<Option<String>, MainError> {
        not_installed()
    }
}

impl DeviceSource for NotInstalled {
    fn input_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        not_installed()
    }
    fn physical_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        not_installed()
    }
    fn vjoy_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        not_installed()
    }
    fn joystick_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        not_installed()
    }
    fn information_devices(&self) -> Result<Vec<(DeviceRow, String)>, MainError> {
        not_installed()
    }
    fn shown_name(&self, _: &str) -> Result<String, MainError> {
        not_installed()
    }
}

impl LogicalFacts for NotInstalled {
    fn label_count(&self, _: &[InputType]) -> usize {
        0
    }
    fn inputs_of_type(&self, _: &[InputType]) -> Vec<LogicalInput> {
        Vec::new()
    }
    fn device_guid(&self) -> String {
        String::new()
    }
}

impl MainWindowFacts for NotInstalled {
    fn identifier(&self) -> &dyn DeviceFacts {
        self
    }
    fn device(&self) -> &dyn DeviceInputFacts {
        self
    }
    fn source(&self) -> &dyn DeviceSource {
        self
    }
    fn logical(&self) -> &dyn LogicalFacts {
        self
    }
    fn report(&self, error: &MainError) {
        log::error!(target: "system", "{error}");
    }
    fn clock_now(&self) -> f64 {
        0.0
    }
    fn log_warning(&self, text: &str) {
        log::warn!(target: "system", "{text}");
    }
}

/// What a `Backend` object gives its link for one call: the command bridge's two JavaScript
/// functions and its own signals.
pub trait BackendObject {
    /// Whether the JavaScript function (`list` or `run`) is set and callable.
    fn js_callable(&self, which: &str) -> bool;
    /// `list_fn.call([])`.
    fn js_call_list(&self) -> JsResult;
    /// `run_fn.call([command_id, args])`: `args` is the command's arguments as JSON text ("" for none).
    fn js_call_run(&self, command_id: &str, args: &str) -> JsResult;
    /// Sends one of the object's own signals now (`Backend.emit_own`): the arguments as
    /// The old program writes them ("True"/"False" for a bool).
    fn emit_own(&self, name: &str, args: &[String]);
    /// Sends a signal of the object's `UIState` now ("deviceChanged", "inputChanged",
    /// "modeChanged", "tabChanged", "roomChanged").
    fn emit_ui(&self, name: &str);
    /// `ui_state.setCurrentMode(name)` on the object's `UIState` (its signals sent now).
    fn set_ui_mode(&self, name: &str);
    /// One call by name on the object's rules (`Backend.call`): the JSON answer,
    /// `{"ok": value}` or `{"error": {...}}`.
    fn call(&self, name: &str, args: &serde_json::Value) -> serde_json::Value;
}

/// Everything one `Backend` object calls besides its rules (see the module doc). Each method
/// is one call the Backend makes outside its rules (the properties and slots it owns).
pub trait BackendLink {
    /// The host the rules call out to, for one call.
    fn host<'a>(&'a self, object: &'a dyn BackendObject) -> Box<dyn BackendHost + 'a>;
    /// `threads.assert_main(what)` with its error given back.
    fn assert_main_checked(&self, what: &str) -> Result<(), MainError>;

    // ---- properties ----
    fn gremlin_version(&self) -> Result<String, MainError>;
    /// The release line from `version.json`'s name ("R2"), shown by About before the version.
    fn release_name(&self) -> Result<String, MainError>;
    fn gremlin_paused(&self) -> Result<bool, MainError>;
    fn gremlin_active(&self) -> Result<bool, MainError>;
    fn use_dark_mode(&self) -> Result<bool, MainError>;
    fn health_broken_count(&self) -> Result<i32, MainError>;
    fn ui_scale(&self) -> Result<i32, MainError>;
    fn recent_profiles(&self) -> Result<Vec<String>, MainError>;
    fn profile_contains_unsaved_changes(&self) -> Result<bool, MainError>;
    fn profile_looks_unsaved(&self) -> Result<bool, MainError>;

    // ---- slots ----
    fn open_program_folder(&self) -> Result<(), MainError>;
    fn open_data_folder(&self) -> Result<(), MainError>;
    /// `requestRestart`: the Backend's `restartRequested` (sent through `object`).
    fn request_restart(&self, object: &dyn BackendObject) -> Result<(), MainError>;
    fn set_restart_on_exit(&self, restart: bool) -> Result<(), MainError>;
    /// Whether the QML debug server is on in this copy (the Debug menu's tick and the main
    /// window's "QML debug server on" line, 01 S241).
    fn qml_debug_on(&self) -> Result<bool, MainError>;
    /// Why the Debug menu's QML Debug Server item must not end this copy (a restart cannot
    /// happen here, as in a test copy), or "" when it can (01 S241).
    fn qml_debug_restart_refusal(&self) -> Result<String, MainError>;
    /// What the next start gets from the Debug menu's QML Debug Server item: `on`, the server
    /// with the default services and connection; off, none (01 S241).
    fn set_next_start_qml_debug(&self, on: bool) -> Result<(), MainError>;
    fn emit_config_changed(&self) -> Result<(), MainError>;
    /// `noteSave(text)`: the Backend's `saveNoted(text)` (sent through `object`).
    fn note_save(&self, object: &dyn BackendObject, text: &str) -> Result<(), MainError>;
    /// `restoreRecovery(fpath)`; a failure reads False.
    fn restore_recovery(&self, object: &dyn BackendObject, fpath: &str) -> bool;
    fn discard_logical_device(&self) -> Result<(), MainError>;
    fn discard_osc_device(&self) -> Result<(), MainError>;
    fn discard_device_bindings_layouts(&self) -> Result<(), MainError>;
    fn discard_recovery(&self, fpath: &str) -> Result<(), MainError>;
    /// `unfinishedActions()` as JSON text (a list of texts; "[]" on a failure).
    fn unfinished_actions(&self) -> String;
    /// The same boxes as `unfinished_actions`, each "<box name> in <control> (<mode>): <first
    /// error>" (the control API's `profile.save` and `program.exit {save}`, 13 S61).
    fn unfinished_boxes(&self) -> Result<Vec<String>, MainError>;
    /// `profilesFolderUrl()` ("" on a failure).
    fn profiles_folder_url(&self) -> String;
    /// `scriptsFolderUrl()` ("" on a failure).
    fn scripts_folder_url(&self) -> String;
}
