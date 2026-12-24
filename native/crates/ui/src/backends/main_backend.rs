// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS: the main window's `backend` over the Rust owners. [`RustBackendLink`] is the
//! `Backend` object's [`BackendLink`] (and makes the [`BackendHost`] its rules call): the
//! constructor and connected slots of the main window's `Backend`. [`RustFacts`] is the device models'
//! [`MainWindowFacts`].
//!
//! The owners come in through ports the app implements: [`ProfilePort`] (the open profile and
//! its recovery copies: `ProfileHost`), [`RunPort`] (the Run, the modes, input highlighting:
//! the runtime) and [`ProgramPort`] (program facts, folders, the shared Logical Device and OSC
//! files); the settings are the [`ConfigOwner`] and every program-wide signal goes to the
//! [`NoticeHub`]. What this file does on top of them is: the JSON form of a
//! setting the rules read and write, the Recent list's update, a chosen file's local path, the
//! folders' `file:` addresses, the properties and the Restore, Discard and profile change
//! steps, with the same signals in the same order.
//!
//! Qt-free and host-free: it builds and tests with no feature; the Qt objects are made by
//! `install` (`qt_base`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::config::{PropertyType, Value as ConfigValue};
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::references::{path_key, IdKey};
use serde_json::{json, Value};

use crate::main_window::backend::{
    BackendHost, BackendRules, HighlightEvent, InputCommand, JsResult, SaveIssue,
};
use crate::main_window::device::{
    DeviceFacts, DeviceInfo, DeviceInputFacts, DeviceSource, LogicalFacts,
};
use crate::main_window::hosts::{BackendLink, BackendObject, MainWindowFacts};
use crate::main_window::MainError;
use gremlin_core::event::InputType;

/// What Restore did (`ProfileHost::restore_recovery`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restored {
    /// Not the open profile's copy (or an Untitled one over a profile with edits).
    Refused,
    /// The copy couldn't be read.
    Unreadable,
    /// The open profile is now the copy, unsaved.
    Done,
}

/// The open profile and its recovery copies (`ProfileHost`).
pub trait ProfilePort: Send + Sync {
    /// `code_runner.profile_snapshot(profile)`: the Run's copy, as text.
    fn snapshot(&self) -> Result<String, MainError>;
    /// `profile.modes.mode_names()`.
    fn mode_names(&self) -> Vec<String>;
    /// `str(profile.fpath)`; `None` when it has none.
    fn path(&self) -> Option<String>;
    /// `profile.fpath = Path(path)`.
    fn set_path(&self, path: &str);
    /// `profile.has_unsaved_changes()`.
    fn has_unsaved_changes(&self) -> bool;
    /// `profile.looks_unsaved()`.
    fn looks_unsaved(&self) -> bool;
    /// The open profile was read with replaced characters and not saved since (04 S110).
    fn characters_replaced(&self) -> bool;
    /// `profile.to_xml(Path(path))`.
    fn save(&self, path: &str) -> Result<(), SaveIssue>;
    /// `profile.Profile()` to read into.
    fn create_pending(&self);
    /// `pending.from_xml(Path(path))`.
    fn read_pending(&self, path: &str) -> Result<(), MainError>;
    /// The pending profile becomes the open one.
    fn adopt_pending(&self);
    /// A new, empty profile is open.
    fn open_new(&self);
    /// `profile.mark_clean()`.
    fn mark_clean(&self);
    /// `profile.load_warnings`.
    fn load_warnings(&self) -> Vec<String>;
    /// `_recovery.saved(path)`.
    fn recovery_saved(&self, path: &str);
    /// `_recovery.forget_session()`.
    fn recovery_forget_session(&self);
    /// `_recovery.offer_for(path)` as its JSON form.
    fn recovery_offer_for(&self, path: Option<&str>) -> Option<Value>;
    /// `_recovery.discard(path)`.
    fn discard_recovery(&self, path: Option<&str>);
    /// `Backend._restore_recovery`'s read of the copy (kept, not open yet).
    fn read_recovery(&self, fpath: &str) -> Restored;
    /// `self.profile = restored`: the copy read becomes the open profile.
    fn adopt_restored(&self);
    /// `output.cant_send_bindings(profile)`: dictionaries with `device_guid`, `device_name`.
    fn cant_send_bindings(&self) -> Result<Vec<Value>, MainError>;
    /// `binding_edit.device_name(guid, profile)`.
    fn binding_device_name(&self, guid: &str) -> String;
    /// `profile.library.unfinished_actions()`.
    fn unfinished_actions(&self) -> Result<Vec<String>, MainError>;
    /// The same boxes named with their controls and modes (the control API's save, 13 S61).
    fn unfinished_boxes(&self) -> Result<Vec<String>, MainError>;
}

/// The Run, the modes and input highlighting (the runtime).
pub trait RunPort: Send + Sync {
    /// `runner.is_running()`.
    fn is_running(&self) -> bool;
    /// `not EventHandler().process_callbacks`.
    fn paused(&self) -> bool;
    /// `ModeManager().current.name`.
    fn current_mode(&self) -> String;
    /// `ModeManager().reset()`: the start mode.
    fn reset_modes(&self) -> String;
    /// `input_thread.is_running()`.
    fn input_is_running(&self) -> bool;
    /// `input_thread.is_inline()`.
    fn input_is_inline(&self) -> bool;
    /// `input_thread.call(fn, *args)`.
    fn input_call(&self, command: &InputCommand) -> Result<(), MainError>;
    /// `fn(*args)` on this thread.
    fn run_direct(&self, command: &InputCommand) -> Result<(), MainError>;
    /// `hold_input_highlighting(holder)`.
    fn hold_highlight(&self, holder: &str);
    /// `release_input_highlighting(holder)`.
    fn release_highlight(&self, holder: &str);
    /// `suspend_input_highlighting()`.
    fn suspend_highlight(&self) -> bool;
    /// `device_disable.devices_switching()`.
    fn devices_switching(&self) -> bool;
    /// `joystick_change_monitor.should_process(event)` for the event being highlighted.
    fn should_process(&self, event: &HighlightEvent) -> bool;
}

/// Program facts, folders and the shared files (the shell and the stores).
pub trait ProgramPort: Send + Sync {
    /// What reading the Logical Device and OSC files at start-up warned of (logical, osc),
    /// handed over once (read by the Backend's constructor: `_load_logical_device()`,
    /// `_load_osc_device()`).
    fn take_start_warnings(&self) -> (Vec<String>, Vec<String>) {
        (Vec::new(), Vec::new())
    }
    /// Whether the caller is on the main (window) thread.
    fn is_main_thread(&self) -> bool;
    /// The calling thread's name (for the wrong-thread text).
    fn thread_name(&self) -> String;
    /// `util.get_code_version()`.
    fn version(&self) -> String;
    /// The release line from `version.json`'s name ("R2").
    fn release_name(&self) -> String;
    /// `sys.executable`.
    fn executable(&self) -> String;
    /// `config.get_profile_with_regex(path)`.
    fn profile_regex(&self, path: &str) -> Option<String>;
    /// `health.broken_count()`.
    fn health_broken_count(&self) -> i32;
    /// `ui_scale_option.active_scale()`.
    fn ui_scale(&self) -> i32;
    /// `util.program_folder()`.
    fn program_folder(&self) -> String;
    /// `util.data_folder()`.
    fn data_folder(&self) -> String;
    /// `util.profiles_dir()`.
    fn profiles_dir(&self) -> PathBuf;
    /// `util.scripts_dir()`.
    fn scripts_dir(&self) -> PathBuf;
    /// `QDesktopServices.openUrl(QUrl.fromLocalFile(folder))`.
    fn open_folder(&self, folder: &str);
    /// `Backend.restart_on_exit = restart` (read by `main()` after the event loop).
    fn set_restart_on_exit(&self, restart: bool);
    /// Whether the QML debug server is on in this copy (01 S241).
    fn qml_debug_on(&self) -> bool;
    /// Why the QML Debug Server item must not end this copy, or "" (01 S241): the same check
    /// as `qml.debug.start`'s.
    fn qml_debug_restart_refusal(&self) -> String;
    /// Keeps what the next start gets from the Debug menu's QML Debug Server item: the server
    /// on with the default services and connection, or none (01 S241).
    fn set_next_start_qml_debug(&self, on: bool);
    /// `audio_player.AudioPlayer().refresh()`.
    fn refresh_audio(&self);
    /// `trace.screen_saver(text)`.
    fn trace_screen_saver(&self, text: &str);
    /// `hardware_profile.persist_log(text)`.
    fn persist_log(&self, text: &str);
    /// Whether a folder is on the user scripts' import path (`folder in sys.path`).
    fn script_path_contains(&self, folder: &str) -> bool;
    /// Puts a folder first on the user scripts' import path (`sys.path.insert(0, folder)`).
    fn script_path_insert(&self, folder: &str);
    /// `_profile_change_handler`'s first steps: the open profile is the shared current one
    /// and the scripts of other profiles are forgotten.
    fn profile_changed(&self);
    /// `_logical_unsaved()`: the Logical Device has edits its file doesn't have yet.
    fn logical_unsaved(&self) -> bool;
    /// `_osc_unsaved()`: OSC's address list has edits its file doesn't have yet.
    fn osc_unsaved(&self) -> bool;
    /// `_load_logical_device()`: reads the Logical Device's file again; the warnings.
    fn reload_logical_device(&self) -> Vec<String>;
    /// `_load_osc_device()`: reads OSC's file again; the warnings.
    fn reload_osc_device(&self) -> Vec<String>;
    /// `module_store.has_pending()` then `discard_pending()`.
    fn discard_pending_layouts(&self);
}

/// The ports of one [`RustBackendLink`].
#[derive(Clone)]
pub struct MainPorts {
    pub profile: Arc<dyn ProfilePort>,
    pub run: Arc<dyn RunPort>,
    pub program: Arc<dyn ProgramPort>,
    pub config: Arc<dyn ConfigOwner>,
    pub notices: Arc<dyn NoticeHub>,
    pub facts: Arc<dyn MainWindowFacts>,
}

/// A setting as `json.dumps(value, default=str)` gave it: text, numbers and bools as JSON;
/// a hat direction as `str(HatDirection.X)`; dictionaries and lists as they are.
pub fn config_json(value: &ConfigValue) -> Value {
    match value {
        ConfigValue::Text(s) | ConfigValue::Path(s) => Value::String(s.clone()),
        ConfigValue::Int(i) => json!(i),
        ConfigValue::Float(f) => {
            serde_json::Number::from_f64(*f).map_or(Value::Null, Value::Number)
        }
        ConfigValue::Bool(b) => Value::Bool(*b),
        // `str(HatDirection.X)`: the member name.
        ConfigValue::Hat(h) => Value::String(format!("HatDirection.{h:?}")),
        ConfigValue::Json(j) => j.clone(),
    }
}

/// The value `Configuration().set` stores for a JSON value the rules hand over, by the
/// setting's type; `None` when it does not fit (the old program's set raised).
pub fn config_value_of(data_type: PropertyType, value: &Value) -> Option<ConfigValue> {
    Some(match (data_type, value) {
        (PropertyType::Bool, Value::Bool(b)) => ConfigValue::Bool(*b),
        (PropertyType::Int, Value::Number(n)) => ConfigValue::Int(n.as_i64()?),
        (PropertyType::Float, Value::Number(n)) => ConfigValue::Float(n.as_f64()?),
        (PropertyType::Path, Value::String(s)) => ConfigValue::path(s),
        (PropertyType::String | PropertyType::Selection, Value::String(s)) => {
            ConfigValue::Text(s.clone())
        }
        (_, other) => ConfigValue::Json(other.clone()),
    })
}

/// `str(Path(path).resolve())` on Windows (`ntpath.realpath`, not strict): the longest part
/// of the path that exists is read back from the file system (links and junctions followed,
/// the stored case, `std::fs::canonicalize` = `GetFinalPathNameByHandleW` without the `\\?\`
/// prefix); the rest is kept as written, normalised.
pub fn resolved_text(path: &str) -> String {
    let written = normalised_abs(path);
    let mut head = PathBuf::from(&written);
    let mut tail: Vec<String> = Vec::new();
    loop {
        if let Ok(real) = std::fs::canonicalize(&head) {
            let mut text = without_verbatim(&real.to_string_lossy());
            for part in tail.iter().rev() {
                if !text.ends_with('\\') {
                    text.push('\\');
                }
                text.push_str(part);
            }
            return text;
        }
        match (head.parent(), head.file_name()) {
            (Some(parent), Some(name)) => {
                tail.push(name.to_string_lossy().into_owned());
                head = parent.to_path_buf();
            }
            _ => return written,
        }
    }
}

/// A `\\?\` path as the old program shows it: `\\?\C:\x` is `C:\x`, `\\?\UNC\s\x` is `\\s\x`.
fn without_verbatim(text: &str) -> String {
    if let Some(unc) = text.strip_prefix("\\\\?\\UNC\\") {
        format!("\\\\{unc}")
    } else if let Some(rest) = text.strip_prefix("\\\\?\\") {
        rest.to_owned()
    } else {
        text.to_owned()
    }
}

/// `ntpath.normpath(ntpath.abspath(path))` keeping the case.
fn normalised_abs(path: &str) -> String {
    let mut text = path.replace('/', "\\");
    let absolute = text.starts_with('\\')
        || (text.len() >= 2
            && text.as_bytes()[1] == b':'
            && text.as_bytes()[0].is_ascii_alphabetic());
    if !absolute {
        let cwd = std::env::current_dir()
            .map(|p| p.to_string_lossy().replace('/', "\\"))
            .unwrap_or_default();
        text = format!("{cwd}\\{text}");
    }
    let (prefix, rest) = if let Some(unc) = text.strip_prefix("\\\\") {
        let mut parts = unc.splitn(3, '\\');
        let server = parts.next().unwrap_or("");
        let share = parts.next().unwrap_or("");
        let after = parts.next().unwrap_or("");
        (format!("\\\\{server}\\{share}"), format!("\\{after}"))
    } else if text.len() >= 2 && text.as_bytes()[1] == b':' {
        (text[..2].to_owned(), text[2..].to_owned())
    } else {
        (String::new(), text.clone())
    };
    let mut stack: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    format!("{prefix}\\{}", stack.join("\\"))
}

/// `updated_recent_profiles(recent, Path(path), limit)`: the path first (resolved), the
/// others that are not the same file after it, at most `limit`.
pub fn updated_recent_profiles(recent: &[Value], path: &str, limit: i64) -> Vec<Value> {
    let new_path = resolved_text(path);
    let key = path_key(&new_path);
    let mut out = vec![Value::String(new_path)];
    for entry in recent {
        let text = match entry {
            Value::String(s) => s.clone(),
            other => gremlin_core::py_repr::value_str(other),
        };
        if path_key(&resolved_text(&text)) != key {
            out.push(entry.clone());
        }
    }
    // A negative limit cuts from the end, as a slice does.
    let len = out.len() as i64;
    let keep = if limit < 0 {
        (len + limit).max(0)
    } else {
        limit.min(len)
    };
    out.truncate(keep as usize);
    out
}

/// `str(to_local_path(text))`: "." for no path; a `file:` address as its local path.
pub fn to_local_path(text: Option<&str>) -> String {
    crate::backends::scripts::to_local_path(text.unwrap_or(""))
}

/// `util.same_path(a, b)`: the same file however written; an empty path is none.
pub fn same_path(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => {
            path_key(&resolved_text(a)) == path_key(&resolved_text(b))
        }
        _ => false,
    }
}

/// `Path(folder).as_uri()` of an absolute folder ("" for a relative one).
pub fn folder_uri(path: &Path) -> String {
    gremlin_core::library_build::as_uri(path)
}

/// The main window's link over the Rust owners.
pub struct RustBackendLink {
    ports: MainPorts,
}

impl RustBackendLink {
    pub fn new(ports: MainPorts) -> Self {
        Self { ports }
    }

    fn report(&self, error: &MainError) {
        self.ports.facts.report(error);
    }

    fn send(&self, notice: Notice) {
        self.ports.notices.send(notice, Origin::Rust);
    }

    fn config(&self, key: &str) -> Value {
        let mut parts = key.splitn(3, '.');
        let (section, group, name) = (
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
        );
        match self.ports.config.value(section, group, name) {
            Ok(value) => config_json(&value),
            Err(e) => {
                self.report(&MainError::Refused(e.to_string()));
                Value::Null
            }
        }
    }

    /// `_tell_load_warnings(notes(logical, osc))`.
    fn tell_load_warnings(&self, logical: &[String], osc: &[String]) {
        for (title, text) in BackendRules::load_notes(logical, osc) {
            self.send(Notice::ShowNotification { title, text });
        }
    }

    /// `_profile_change_handler`, then the Backend's own `profileChanged` (the relay to it is
    /// connected first, so it ran before QML's handlers).
    fn profile_changed(&self, object: &dyn BackendObject) {
        self.ports.program.profile_changed();
        let start = self.ports.run.reset_modes();
        object.set_ui_mode(&start);
        object.emit_own("windowTitleChanged", &[]);
        self.send(Notice::Plain(Topic::ProfileChanged));
        object.emit_own("profileChanged", &[]);
    }
}

impl BackendLink for RustBackendLink {
    fn host<'a>(&'a self, object: &'a dyn BackendObject) -> Box<dyn BackendHost + 'a> {
        Box::new(RustHost { link: self, object })
    }

    fn assert_main_checked(&self, what: &str) -> Result<(), MainError> {
        if self.ports.program.is_main_thread() {
            return Ok(());
        }
        Err(MainError::Internal(format!(
            "{what} must run on the main thread, not on {}",
            self.ports.program.thread_name()
        )))
    }

    fn gremlin_version(&self) -> Result<String, MainError> {
        Ok(self.ports.program.version())
    }
    fn release_name(&self) -> Result<String, MainError> {
        Ok(self.ports.program.release_name())
    }
    fn gremlin_paused(&self) -> Result<bool, MainError> {
        Ok(self.ports.run.paused())
    }
    fn gremlin_active(&self) -> Result<bool, MainError> {
        Ok(self.ports.run.is_running())
    }
    fn use_dark_mode(&self) -> Result<bool, MainError> {
        Ok(crate::main_window::py_truthy(
            &self.config("ui.general.dark-mode"),
        ))
    }
    fn health_broken_count(&self) -> Result<i32, MainError> {
        Ok(self.ports.program.health_broken_count())
    }
    fn ui_scale(&self) -> Result<i32, MainError> {
        Ok(self.ports.program.ui_scale())
    }
    fn recent_profiles(&self) -> Result<Vec<String>, MainError> {
        // `list(value or [])`: a list's items as they are (QML reads them as texts).
        Ok(match self.config("global.internal.recent-profiles") {
            Value::Array(items) => items
                .iter()
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => gremlin_core::py_repr::value_str(other),
                })
                .collect(),
            _ => Vec::new(),
        })
    }
    fn profile_contains_unsaved_changes(&self) -> Result<bool, MainError> {
        Ok(self.ports.profile.has_unsaved_changes()
            || self.ports.program.logical_unsaved()
            || self.ports.program.osc_unsaved())
    }
    fn profile_looks_unsaved(&self) -> Result<bool, MainError> {
        Ok(self.ports.profile.looks_unsaved()
            || self.ports.program.logical_unsaved()
            || self.ports.program.osc_unsaved())
    }

    fn open_program_folder(&self) -> Result<(), MainError> {
        self.ports
            .program
            .open_folder(&self.ports.program.program_folder());
        Ok(())
    }
    fn open_data_folder(&self) -> Result<(), MainError> {
        self.ports
            .program
            .open_folder(&self.ports.program.data_folder());
        Ok(())
    }
    fn request_restart(&self, object: &dyn BackendObject) -> Result<(), MainError> {
        object.emit_own("restartRequested", &[]);
        Ok(())
    }
    fn set_restart_on_exit(&self, restart: bool) -> Result<(), MainError> {
        self.ports.program.set_restart_on_exit(restart);
        Ok(())
    }
    fn qml_debug_on(&self) -> Result<bool, MainError> {
        Ok(self.ports.program.qml_debug_on())
    }
    fn qml_debug_restart_refusal(&self) -> Result<String, MainError> {
        Ok(self.ports.program.qml_debug_restart_refusal())
    }
    fn set_next_start_qml_debug(&self, on: bool) -> Result<(), MainError> {
        self.ports.program.set_next_start_qml_debug(on);
        Ok(())
    }
    fn emit_config_changed(&self) -> Result<(), MainError> {
        self.send(Notice::Plain(Topic::ConfigChanged));
        self.ports.program.refresh_audio();
        Ok(())
    }
    fn note_save(&self, object: &dyn BackendObject, text: &str) -> Result<(), MainError> {
        object.emit_own("saveNoted", &[text.to_owned()]);
        Ok(())
    }
    fn restore_recovery(&self, object: &dyn BackendObject, fpath: &str) -> bool {
        match self.ports.profile.read_recovery(fpath) {
            Restored::Refused => false,
            Restored::Unreadable => {
                self.send(Notice::ShowNotification {
                    title: "Unsaved Edits Found".to_owned(),
                    text: "The program couldn't read your unsaved edits.".to_owned(),
                });
                false
            }
            Restored::Done => {
                let answer = object.call("activate_gremlin", &json!([false]));
                if let Some(error) = answer.get("error") {
                    // The slot answered nothing here (read as False).
                    self.report(&MainError::from_answer(
                        error["what"].as_str().unwrap_or_default(),
                        error["message"].as_str().unwrap_or_default(),
                        error["code"].as_str(),
                    ));
                    return false;
                }
                self.ports.profile.adopt_restored();
                if !fpath.is_empty() {
                    let folder = crate::main_window::backend::ntpath_dirname(fpath);
                    if !self.ports.program.script_path_contains(&folder) {
                        self.ports.program.script_path_insert(&folder);
                    }
                }
                self.profile_changed(object);
                object.emit_own("windowTitleChanged", &[]);
                object.emit_own("propertyChanged", &[]);
                self.send(Notice::Plain(Topic::ReloadCurrentInputItem));
                true
            }
        }
    }
    fn discard_logical_device(&self) -> Result<(), MainError> {
        if !self.ports.program.logical_unsaved() {
            return Ok(());
        }
        let warnings = self.ports.program.reload_logical_device();
        self.tell_load_warnings(&warnings, &[]);
        self.send(Notice::Plain(Topic::LogicalDeviceReloaded));
        self.send(Notice::Plain(Topic::LogicalDeviceModified));
        Ok(())
    }
    fn discard_osc_device(&self) -> Result<(), MainError> {
        if !self.ports.program.osc_unsaved() {
            return Ok(());
        }
        let warnings = self.ports.program.reload_osc_device();
        self.tell_load_warnings(&[], &warnings);
        self.send(Notice::Plain(Topic::OscDeviceReloaded));
        self.send(Notice::Plain(Topic::OscDeviceModified));
        Ok(())
    }
    fn discard_device_bindings_layouts(&self) -> Result<(), MainError> {
        self.ports.program.discard_pending_layouts();
        Ok(())
    }
    fn discard_recovery(&self, fpath: &str) -> Result<(), MainError> {
        self.ports
            .profile
            .discard_recovery(Some(fpath).filter(|p| !p.is_empty()));
        Ok(())
    }
    fn unfinished_actions(&self) -> String {
        match self.ports.profile.unfinished_actions() {
            Ok(list) => gremlin_core::pyjson::dumps(
                &Value::from(list),
                &gremlin_core::pyjson::Style::DEFAULT,
            ),
            Err(e) => {
                log::error!(target: "system", "Listing unfinished actions\n{e}");
                "[]".to_owned()
            }
        }
    }
    fn unfinished_boxes(&self) -> Result<Vec<String>, MainError> {
        self.ports.profile.unfinished_boxes()
    }
    fn profiles_folder_url(&self) -> String {
        folder_uri(&self.ports.program.profiles_dir())
    }
    fn scripts_folder_url(&self) -> String {
        folder_uri(&self.ports.program.scripts_dir())
    }
}

/// One call out of the rules (`BackendHost`, method by method).
struct RustHost<'a> {
    link: &'a RustBackendLink,
    object: &'a dyn BackendObject,
}

impl RustHost<'_> {
    fn ports(&self) -> &MainPorts {
        &self.link.ports
    }
}

impl DeviceFacts for RustHost<'_> {
    fn osc_label(&self, input_type: InputType, input_id: i64) -> Result<String, MainError> {
        self.ports().facts.device().osc_label(input_type, input_id)
    }
    fn shown_name(&self, guid: &str) -> Result<String, MainError> {
        self.ports().facts.device().shown_name(guid)
    }
    fn input_label(
        &self,
        input_type: InputType,
        input_id: &IdKey,
        guid: &str,
    ) -> Result<String, MainError> {
        self.ports()
            .facts
            .device()
            .input_label(input_type, input_id, guid)
    }
    fn device_info(&self, guid: &str) -> Result<DeviceInfo, MainError> {
        self.ports().facts.device().device_info(guid)
    }
    fn load_mapping(&self, guid: &str) -> Result<(), MainError> {
        self.ports().facts.device().load_mapping(guid)
    }
}

impl BackendHost for RustHost<'_> {
    fn assert_main(&mut self, what: &str) {
        if let Err(e) = self.link.assert_main_checked(what) {
            self.link.report(&e);
        }
    }
    fn hold_highlight(&mut self, holder: &str) {
        self.ports().run.hold_highlight(holder);
    }
    fn release_highlight(&mut self, holder: &str) {
        self.ports().run.release_highlight(holder);
    }
    fn suspend_highlight(&mut self) -> bool {
        self.ports().run.suspend_highlight()
    }
    fn profile_snapshot(&mut self) -> Result<String, MainError> {
        self.ports().profile.snapshot()
    }
    fn input_is_running(&mut self) -> bool {
        self.ports().run.input_is_running()
    }
    fn input_is_inline(&mut self) -> bool {
        self.ports().run.input_is_inline()
    }
    fn input_call(&mut self, command: &InputCommand) -> Result<(), MainError> {
        self.ports().run.input_call(command)
    }
    fn run_direct(&mut self, command: &InputCommand) -> Result<(), MainError> {
        self.ports().run.run_direct(command)
    }
    fn runner_is_running(&mut self) -> bool {
        self.ports().run.is_running()
    }
    fn emit(&mut self, name: &str, args: &[String]) {
        let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
        if let Some(ui) = name.strip_prefix("ui:") {
            self.object.emit_ui(ui);
        } else if name == "notify" {
            self.link.send(Notice::ShowNotification {
                title: arg(0),
                text: arg(1),
            });
        } else if name == "setInputIndex" {
            match arg(0).parse::<i32>() {
                Ok(index) => self.link.send(Notice::SetInputIndex(index)),
                Err(_) => self.link.report(&MainError::BadValue(format!(
                    "not a whole number: '{}'",
                    arg(0)
                ))),
            }
        } else if name == "reloadCurrentInputItem" {
            self.link.send(Notice::Plain(Topic::ReloadCurrentInputItem));
        } else if name == "profileChanged" {
            self.link.profile_changed(self.object);
        } else {
            self.object.emit_own(name, args);
        }
    }
    fn config_value(&mut self, key: &str) -> Value {
        self.link.config(key)
    }
    fn config_set(&mut self, key: &str, value: &Value) {
        let mut parts = key.splitn(3, '.');
        let (section, group, name) = (
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
        );
        let config = &self.ports().config;
        let result = config
            .data_type(section, group, name)
            .map_err(|e| e.to_string())
            .and_then(|t| {
                config_value_of(t, value).ok_or_else(|| format!("{key}: {value} does not fit"))
            })
            .and_then(|v| {
                config
                    .set(section, group, name, v)
                    .map_err(|e| e.to_string())
            });
        if let Err(text) = result {
            self.link.report(&MainError::Refused(text));
        }
    }
    fn devices_switching(&mut self) -> bool {
        self.ports().run.devices_switching()
    }
    fn trace_screen_saver(&mut self, text: &str) {
        self.ports().program.trace_screen_saver(text);
    }
    fn same_path(&mut self, a: Option<&str>, b: Option<&str>) -> bool {
        same_path(a, b)
    }
    fn executable(&self) -> String {
        self.ports().program.executable()
    }
    fn profile_regex(&mut self, path: &str) -> Option<String> {
        self.ports()
            .program
            .profile_regex(path)
            .filter(|p| !p.is_empty())
    }
    fn isfile(&mut self, path: &str) -> bool {
        Path::new(path).is_file()
    }
    fn mode_names(&mut self) -> Vec<String> {
        self.ports().profile.mode_names()
    }
    fn profile_path(&self) -> Option<String> {
        self.ports().profile.path()
    }
    fn has_unsaved_changes(&mut self) -> bool {
        self.ports().profile.has_unsaved_changes()
    }
    fn load_profile_slot(&mut self, path: &str) {
        let answer = self.object.call("load_profile", &json!([path]));
        if let Some(error) = answer.get("error") {
            self.link.report(&MainError::from_answer(
                error["what"].as_str().unwrap_or_default(),
                error["message"].as_str().unwrap_or_default(),
                error["code"].as_str(),
            ));
        }
    }
    fn should_process(&mut self, event: &HighlightEvent) -> bool {
        self.ports().run.should_process(event)
    }
    fn updated_recent_profiles(&mut self, recent: &[Value], path: &str, limit: i64) -> Vec<Value> {
        updated_recent_profiles(recent, path, limit)
    }
    fn to_local_path(&mut self, text: Option<&str>) -> String {
        to_local_path(text)
    }
    fn persist_log(&mut self, text: &str) {
        self.ports().program.persist_log(text);
    }
    fn log_system(&mut self, level: &str, text: &str) {
        // "exception": an error; the traceback is not printed here
        // (user 2026-12-12).
        match level {
            "debug" => log::debug!(target: "system", "{text}"),
            "info" => log::info!(target: "system", "{text}"),
            "warning" => log::warn!(target: "system", "{text}"),
            _ => log::error!(target: "system", "{text}"),
        }
    }
    fn display_error(&mut self, message: &str, details: &str) {
        self.link.send(Notice::ShowError {
            message: message.to_owned(),
            details: details.to_owned(),
        });
    }
    fn profile_characters_replaced(&mut self) -> bool {
        self.ports().profile.characters_replaced()
    }
    fn profile_to_xml(&mut self, path: &str) -> Result<(), SaveIssue> {
        self.ports().profile.save(path)
    }
    fn set_profile_path(&mut self, path: &str) {
        self.ports().profile.set_path(path);
    }
    fn recovery_saved(&mut self, path: &str) {
        self.ports().profile.recovery_saved(path);
    }
    fn recovery_forget_session(&mut self) {
        self.ports().profile.recovery_forget_session();
    }
    fn recovery_offer_for(&mut self, path: Option<&str>) -> Option<Value> {
        self.ports().profile.recovery_offer_for(path)
    }
    fn profile_create_pending(&mut self) {
        self.ports().profile.create_pending();
    }
    fn profile_from_xml(&mut self, path: &str) -> Result<(), MainError> {
        self.ports().profile.read_pending(path)
    }
    fn profile_adopt_pending(&mut self) {
        self.ports().profile.adopt_pending();
    }
    fn profile_open_new(&mut self) {
        self.ports().profile.open_new();
    }
    fn profile_mark_clean(&mut self) {
        self.ports().profile.mark_clean();
    }
    fn profile_load_warnings(&mut self) -> Vec<String> {
        self.ports().profile.load_warnings()
    }
    fn sys_path_contains(&mut self, folder: &str) -> bool {
        self.ports().program.script_path_contains(folder)
    }
    fn sys_path_insert(&mut self, folder: &str) {
        self.ports().program.script_path_insert(folder);
    }
    fn cant_send_bindings(&mut self) -> Result<Vec<Value>, MainError> {
        self.ports().profile.cant_send_bindings()
    }
    fn binding_device_name(&mut self, guid: &str) -> String {
        self.ports().profile.binding_device_name(guid)
    }
    fn js_callable(&mut self, which: &str) -> bool {
        self.object.js_callable(which)
    }
    fn js_call_list(&mut self) -> JsResult {
        self.object.js_call_list()
    }
    fn js_call_run(&mut self, command_id: &str, args: &str) -> JsResult {
        self.object.js_call_run(command_id, args)
    }
}

/// The device models' facts over the Rust owners: the four fact ports the app gives, the
/// clock, and the system log for reports and warnings.
pub struct RustFacts {
    pub identifier: Arc<dyn DeviceFacts + Send + Sync>,
    pub device: Arc<dyn DeviceInputFacts + Send + Sync>,
    pub source: Arc<dyn DeviceSource + Send + Sync>,
    pub logical: Arc<dyn LogicalFacts + Send + Sync>,
    pub clock: Arc<dyn gremlin_core::clock::Clock>,
}

impl MainWindowFacts for RustFacts {
    fn identifier(&self) -> &dyn DeviceFacts {
        &*self.identifier
    }
    fn device(&self) -> &dyn DeviceInputFacts {
        &*self.device
    }
    fn source(&self) -> &dyn DeviceSource {
        &*self.source
    }
    fn logical(&self) -> &dyn LogicalFacts {
        &*self.logical
    }
    fn report(&self, error: &MainError) {
        log::error!(target: "system", "{error}");
    }
    fn clock_now(&self) -> f64 {
        self.clock.monotonic().as_secs_f64()
    }
    fn log_warning(&self, text: &str) {
        log::warn!(target: "system", "{text}");
    }
}

/// The main window's objects the Rust program made ([`install`]): the context properties
/// `backend` and `uiState` are these addresses.
#[cfg(feature = "qt_base")]
pub struct Installed {
    pub backend: usize,
    pub ui_state: usize,
    notices: Arc<dyn NoticeHub>,
    subscriptions: Vec<gremlin_core::notices::SubscriptionId>,
}

/// the device-change event, to everything connected to it, in the
/// connection order: the UIState (02 S33), the device list, the device models, the Logical
/// Device selector, then the Backend at `backend`'s `_device_change` (02 S32), given what
/// changed ("Name was unplugged."). Main thread only (the app queues each device change here).
#[cfg(feature = "qt_base")]
pub fn device_change(backend: usize, what: &str) {
    crate::ui_state_model::deliver(0);
    crate::device_list_model::deliver(0);
    crate::device_model::deliver(0, 0);
    crate::logical_selector_model::deliver(2, 1);
    crate::backend_model::call_address(backend, "device_change", &json!([what]));
}

#[cfg(feature = "qt_base")]
impl Installed {
    /// A Backend call by name (`run_started`: `on_run_started` [ok, error]; `on_run_stopped`;
    /// `on_mode_changed` [name]; `active_process_changed` [path]; `run_profile` [path];
    /// `open_last_profile` [path]; `command_list`; `api_command_run` [{"id"}]; ...): the
    /// JSON answer.
    pub fn call(&self, name: &str, args: &Value) -> Value {
        crate::backend_model::call_address(self.backend, name, args)
    }

    /// A Backend signal the program sends (`activityChanged` when the Run's activity
    /// changes, `healthChanged` when Health's results change).
    pub fn emit(&self, name: &str) {
        crate::backend_model::emit_address(self.backend, name, &[]);
    }
}

#[cfg(feature = "qt_base")]
impl Drop for Installed {
    fn drop(&mut self) {
        for id in self.subscriptions.drain(..) {
            self.notices.unsubscribe(id);
        }
    }
}

/// Makes the main window's `UIState` and `Backend` (owned by the QObject at `parent`, 0:
/// none) over the Rust owners, installs the device models' facts, and connects the
/// program-wide notices the Backend's constructor connects (`device_models.install`, the UIState
/// and InputIdentifier code), in that order. Main thread only. The caller sets
/// the context properties `backend` and `uiState` to the two addresses, then sends the start's
/// `profileChanged` (`installed.call("profile_changed", &json!([]))`) once QML is loaded.
#[cfg(feature = "qt_base")]
pub fn install(ports: MainPorts, parent: usize) -> Installed {
    use gremlin_core::notices::{Delivery, MainThread};

    crate::main_window::hosts::install_facts(Arc::clone(&ports.facts));
    let notices = Arc::clone(&ports.notices);
    // `QTimer.singleShot(0, _tell_load_warnings)`: said when the event loop starts, after QML
    // has connected to `showNotification` (AD1).
    let (logical, osc) = ports.program.take_start_warnings();
    let notes = BackendRules::load_notes(&logical, &osc);
    if !notes.is_empty() {
        let hub = Arc::clone(&notices);
        crate::main_thread_qt::QtMainThread.post(Box::new(move || {
            for (title, text) in notes {
                hub.send(Notice::ShowNotification { title, text }, Origin::Rust);
            }
        }));
    }
    let ui_state = crate::ui_state_model::new_address(parent);
    let link = std::rc::Rc::new(RustBackendLink::new(ports));
    let backend = crate::backend_model::new_address(link, ui_state, parent);
    let mut subscriptions = Vec::new();
    let mut on = |topic: Topic, handler: gremlin_core::notices::Handler| {
        subscriptions.push(notices.subscribe(topic, Delivery::Auto, handler));
    };
    // The old ui_state code, `device_models.install`: profileChanged, in that order.
    on(
        Topic::ProfileChanged,
        Arc::new(|_| {
            crate::ui_state_model::deliver(1);
            crate::device_list_model::deliver(1);
            crate::device_model::deliver(1, 0);
        }),
    );
    // The old input_identifier code, `device_models.install`: deviceNamesChanged.
    on(
        Topic::DeviceNamesChanged,
        Arc::new(|_| {
            crate::input_identifier_model::names_changed();
            crate::device_list_model::deliver(2);
        }),
    );
    on(
        Topic::InputItemChanged,
        Arc::new(|notice| {
            if let Notice::InputItemChanged(index) = notice {
                crate::device_model::deliver(2, *index);
            }
        }),
    );
    // `device_models.install`, then the constructor's `unsaved` relay.
    on(
        Topic::LogicalDeviceModified,
        Arc::new(move |_| {
            crate::logical_selector_model::deliver(1, 0);
            crate::backend_model::emit_address(backend, "unsavedChanged", &[]);
        }),
    );
    on(
        Topic::OscDeviceModified,
        Arc::new(move |_| {
            crate::backend_model::emit_address(backend, "unsavedChanged", &[]);
        }),
    );
    on(
        Topic::UiScaleChanged,
        Arc::new(move |_| {
            crate::backend_model::emit_address(backend, "uiScaleChanged", &[]);
        }),
    );
    Installed {
        backend,
        ui_state,
        notices,
        subscriptions,
    }
}

#[cfg(test)]
mod tests;
