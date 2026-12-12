// SPDX-License-Identifier: GPL-3.0-only

//! The pure logic of `Backend` (`gremlin/ui/backend.py:364`, the context property `backend`)
//! as Qt-free rules (H25 part a; spec 01 S95 Run and Stop, 02 S89/S90 auto-load, 13 S17/S25
//! menu commands). Every method keeps Python's name in snake case, and makes the same calls
//! out, in the same order, through [`BackendHost`]: the golden file records those calls as
//! text and the test's host writes the same text.
//!
//! What this file owns: the Run/Stop state (`_starting`, `_wanted_active`), the device-change
//! behaviour, the toolbar mode pick, auto-load by the program in front, the input highlight
//! decision, the command bridge's answers, the control API's `commands` and `command.run`,
//! the window title and the save problem texts, the Action expanded state and the Recent list
//! updates. It owns a [`UiStateRules`] (`ui_state`); its signals reach the host interleaved
//! with Backend's own, as Python sends them.
//!
//! What stays Python until stage J (part b contract, in the report): the constructor (config,
//! Logical Device and OSC files, process monitor, recovery timer, health), profile load, save
//! and new (they need `profile.Profile`, the XML files, the recovery copies and the Library:
//! `_read_profile`, `_load_profile`, `saveProfile`, `loadProfile`, `newProfile`,
//! `restoreRecovery`, `openLastProfile`), the Options values read through the Configuration,
//! `useDarkMode`, `uiScale`, `healthBrokenCount`, the program folders, and `setCommandBridge`'s
//! storage of the two JavaScript functions (the rules hold only whether each is set; the model
//! holds and calls them through [`BackendHost::js_call_list`] and
//! [`BackendHost::js_call_run`]).
//!
//! Where Python raises, the rules return a [`PyError`]; nothing is changed that Python had
//! not changed before it raised (the Run state after `activate_gremlin`'s `finally` block,
//! for one).

use super::device::{DeviceFacts, InputIdentifier};
use super::ui_state::{CurrentInput, UiEmit, UiStateRules};
use super::{path_name, py_truthy, py_uuid, PyError};
use gremlin_core::event::InputType;
use gremlin_core::modules::{guid_key, UUID_OSC};
use gremlin_core::py_repr::value_str;
use gremlin_core::references::IdKey;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// `MAX_RECENT_PROFILES` in Python: the Recent list keeps this many.
pub const MAX_RECENT_PROFILES: i64 = 5;

/// What goes to the input thread (`_to_input(fn, *args)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputCommand {
    /// `RunControl.start(running, mode)`: a copy of the profile and the mode to start in.
    Start { snapshot: String, mode: String },
    /// `RunControl.stop()`.
    Stop,
    /// `_switch_mode(name)`.
    SwitchMode(String),
}

/// A hardware event as `_highlight_input` reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct HighlightEvent {
    pub device_guid: String,
    pub event_type: InputType,
    pub identifier: IdKey,
    pub synthetic: bool,
}

/// What the main window's QML answers a menu-command call with (`QJSValue`).
#[derive(Debug, Clone, Default)]
pub struct JsResult {
    pub is_error: bool,
    /// `toVariant()`; `None` when it has none.
    pub variant: Option<Value>,
    /// `toString()`.
    pub text: String,
    /// `toBool()`.
    pub bool_value: bool,
}

/// One main window menu command (`command_list`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRow {
    pub id: String,
    pub text: String,
    pub group: String,
    pub window: bool,
}

/// Everything the Backend calls out to. Each method is one Python call; the host does it
/// (and the golden test's host logs it).
pub trait BackendHost: DeviceFacts {
    /// `threads.assert_main(what)`.
    fn assert_main(&mut self, what: &str);
    /// `shared_state.hold_input_highlighting(holder)`.
    fn hold_highlight(&mut self, holder: &str);
    /// `shared_state.release_input_highlighting(holder)`.
    fn release_highlight(&mut self, holder: &str);
    /// `shared_state.suspend_input_highlighting()`.
    fn suspend_highlight(&mut self) -> bool;
    /// `code_runner.profile_snapshot(self.profile)`: a copy of the open profile to run.
    fn profile_snapshot(&mut self) -> Result<String, PyError>;
    /// `input_thread.is_running()`.
    fn input_is_running(&mut self) -> bool;
    /// `input_thread.is_inline()`.
    fn input_is_inline(&mut self) -> bool;
    /// `input_thread.call(fn, *args)`: queued (or run at once when the thread is inline).
    fn input_call(&mut self, command: &InputCommand) -> Result<(), PyError>;
    /// `fn(*args)` on this thread.
    fn run_direct(&mut self, command: &InputCommand) -> Result<(), PyError>;
    /// `self.runner.is_running()`.
    fn runner_is_running(&mut self) -> bool;
    /// A Backend or global signal: `emit(name, args)`, the args as Python writes them.
    fn emit(&mut self, name: &str, args: &[String]);
    /// `self.config.value(section, group, name)`, the key written "section.group.name".
    fn config_value(&mut self, key: &str) -> Value;
    /// `self.config.set(section, group, name, value)`.
    fn config_set(&mut self, key: &str, value: &Value);
    /// `device_disable.devices_switching()`.
    fn devices_switching(&mut self) -> bool;
    /// `trace.screen_saver(text)`.
    fn trace_screen_saver(&mut self, text: &str);
    /// `util.same_path(a, b)`; `None` is Python's `None`.
    fn same_path(&mut self, a: Option<&str>, b: Option<&str>) -> bool;
    /// `sys.executable`.
    fn executable(&self) -> String;
    /// `config.get_profile_with_regex(path)`: `None` or "" when no profile matches.
    fn profile_regex(&mut self, path: &str) -> Option<String>;
    /// `os.path.isfile(path)`.
    fn isfile(&mut self, path: &str) -> bool;
    /// `self.profile.modes.mode_names()`.
    fn mode_names(&mut self) -> Vec<String>;
    /// `self.profile.fpath` as text (`None` when there is none).
    fn profile_path(&self) -> Option<String>;
    /// `self.profile.has_unsaved_changes()`.
    fn has_unsaved_changes(&mut self) -> bool;
    /// `self.loadProfile(path)`: the slot, for the model to call into its profile loading.
    fn load_profile_slot(&mut self, path: &str);
    /// `self.joystick_change_monitor.should_process(event)`.
    fn should_process(&mut self) -> bool;
    /// `updated_recent_profiles(recent, path, limit)`.
    fn updated_recent_profiles(&mut self, recent: &[Value], path: &str, limit: i64) -> Vec<Value>;
    /// Whether the JavaScript function (`list` or `run`) is callable (`isCallable()`).
    fn js_callable(&mut self, which: &str) -> bool;
    /// `list_fn.call([])`.
    fn js_call_list(&mut self) -> JsResult;
    /// `run_fn.call([QJSValue(command_id)])`.
    fn js_call_run(&mut self, command_id: &str) -> JsResult;
}

fn py_bool(value: bool) -> String {
    if value { "True" } else { "False" }.to_owned()
}

/// `Backend`'s state and rules.
pub struct BackendRules {
    pub ui_state: UiStateRules,
    starting: bool,
    wanted_active: bool,
    autoload_held: Option<String>,
    autoload_missing: BTreeSet<String>,
    load_problem: String,
    save_failure: String,
    save_problem: String,
    action_state: BTreeMap<(String, i64), bool>,
    command_list_set: bool,
    command_run_set: bool,
}

impl Default for BackendRules {
    fn default() -> Self {
        Self::new()
    }
}

impl BackendRules {
    pub fn new() -> Self {
        Self {
            ui_state: UiStateRules::new(),
            starting: false,
            wanted_active: false,
            autoload_held: None,
            autoload_missing: BTreeSet::new(),
            load_problem: String::new(),
            save_failure: String::new(),
            save_problem: String::new(),
            action_state: BTreeMap::new(),
            command_list_set: false,
            command_run_set: false,
        }
    }

    // ---- state the model reads and writes ------------------------------------------------

    /// `_starting`: Run was pressed and `runStarted` is not back yet.
    pub fn starting(&self) -> bool {
        self.starting
    }

    /// `_wanted_active`: what the last Run or Stop asked for.
    pub fn wanted_active(&self) -> bool {
        self.wanted_active
    }

    pub fn set_wanted_active(&mut self, value: bool) {
        self.wanted_active = value;
    }

    pub fn autoload_held(&self) -> Option<&str> {
        self.autoload_held.as_deref()
    }

    pub fn autoload_missing(&self) -> Vec<String> {
        self.autoload_missing.iter().cloned().collect()
    }

    /// `_load_problem`: why the last profile load failed (the profile loading, still
    /// Python's, sets it).
    pub fn load_problem(&self) -> &str {
        &self.load_problem
    }

    pub fn set_load_problem(&mut self, text: &str) {
        self.load_problem = text.to_owned();
    }

    pub fn save_failure(&self) -> &str {
        &self.save_failure
    }

    /// `saveProfile` starts with both cleared; its failure texts are set through these.
    pub fn set_save_texts(&mut self, problem: &str, failure: &str) {
        self.save_problem = problem.to_owned();
        self.save_failure = failure.to_owned();
    }

    /// `setCommandBridge(list_fn, run_fn)`: whether each function was handed over.
    pub fn set_command_bridge(&mut self, list_set: bool, run_set: bool) {
        self.command_list_set = list_set;
        self.command_run_set = run_set;
    }

    /// Hands the UIState's signals to the host in order, as Python sends them from inside the
    /// Backend's own methods.
    pub fn flush_ui(&mut self, host: &mut dyn BackendHost) {
        for emit in self.ui_state.take_emits() {
            let name = match emit {
                UiEmit::DeviceChanged => "ui:deviceChanged",
                UiEmit::InputChanged => "ui:inputChanged",
                UiEmit::ModeChanged => "ui:modeChanged",
                UiEmit::TabChanged => "ui:tabChanged",
                UiEmit::RoomChanged => "ui:roomChanged",
            };
            host.emit(name, &[]);
        }
    }

    // ---- Run and Stop (01 S95) -----------------------------------------------------------

    /// `_to_input(fn, *args)`: to the input thread as a command (no wait); before it runs
    /// (start-up, a test without it), here.
    fn to_input(host: &mut dyn BackendHost, command: &InputCommand) -> Result<(), PyError> {
        if host.input_is_running() || host.input_is_inline() {
            host.input_call(command)
        } else {
            host.run_direct(command)
        }
    }

    /// `_sync_run_highlight_hold(runner)`: Run holds input highlighting off while it runs.
    fn sync_run_highlight_hold(host: &mut dyn BackendHost) {
        if host.runner_is_running() {
            host.hold_highlight("run");
        } else {
            host.release_highlight("run");
        }
    }

    /// `toggleActiveState` (slot).
    pub fn toggle_active_state(&mut self, host: &mut dyn BackendHost) -> Result<(), PyError> {
        self.activate_gremlin(host, !self.wanted_active)
    }

    /// `activate_gremlin(activate)`: Run (true) or Stop (false), sent to the input thread
    /// without waiting. The `finally` block runs even when the body raised.
    pub fn activate_gremlin(
        &mut self,
        host: &mut dyn BackendHost,
        activate: bool,
    ) -> Result<(), PyError> {
        host.assert_main("Backend.activate_gremlin");
        let body = self.activate_body(host, activate);
        if !host.input_is_running() || host.input_is_inline() {
            // Done already, on this thread: show it now.
            self.starting = false;
            self.wanted_active = host.runner_is_running();
            Self::sync_run_highlight_hold(host);
        }
        host.emit("activityChanged", &[]);
        body
    }

    fn activate_body(&mut self, host: &mut dyn BackendHost, activate: bool) -> Result<(), PyError> {
        if activate {
            host.hold_highlight("run");
            // A copy taken now: edits apply at the next Run (answer 6a).
            let snapshot = host.profile_snapshot()?;
            self.starting = true;
            self.wanted_active = true;
            let mode = self.ui_state.current_mode().to_owned();
            // Inline: logged and shown by the runner, which has stopped.
            let _ = Self::to_input(host, &InputCommand::Start { snapshot, mode });
            Ok(())
        } else {
            self.starting = false;
            self.wanted_active = false;
            Self::to_input(host, &InputCommand::Stop)
        }
    }

    /// `_on_run_started(ok, error)`: the input thread has started the Run, or it failed and
    /// stopped.
    pub fn on_run_started(&mut self, host: &mut dyn BackendHost, ok: bool, error: &str) {
        host.assert_main("Backend._on_run_started");
        if !ok && self.starting {
            self.wanted_active = false;
        }
        self.starting = false;
        Self::sync_run_highlight_hold(host);
        host.emit("activityChanged", &[]);
        host.emit("runStartHandled", &[py_bool(ok), error.to_owned()]);
    }

    /// `_on_run_stopped()`.
    pub fn on_run_stopped(&mut self, host: &mut dyn BackendHost) {
        host.assert_main("Backend._on_run_stopped");
        if self.starting {
            // Stop then Run pressed quickly: the Stop's answer came first; the Run's
            // runStarted still follows.
            host.emit("runStopHandled", &[]);
            return;
        }
        Self::sync_run_highlight_hold(host);
        host.emit("activityChanged", &[]);
        host.emit("runStopHandled", &[]);
    }

    // ---- devices and modes ---------------------------------------------------------------

    /// `_device_change`: what a device change does to a running profile
    /// (D-12-SWITCH-OFF-NO-RELOAD).
    pub fn device_change(&mut self, host: &mut dyn BackendHost) -> Result<(), PyError> {
        if host.devices_switching() {
            host.trace_screen_saver(
                "device change: profile kept running (devices being \
                 switched by Screen Saver Mode)",
            );
            return Ok(());
        }
        let behavior = host.config_value("global.general.device-change-behavior");
        match behavior.as_str() {
            Some("Disable") => self.activate_gremlin(host, false)?,
            Some("Ignore") => {}
            Some("Reload") if self.wanted_active => {
                self.activate_gremlin(host, false)?;
                self.activate_gremlin(host, true)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// `_on_mode_changed(name)`; `None` is Python's `None`.
    pub fn on_mode_changed(&mut self, host: &mut dyn BackendHost, name: Option<&str>) {
        host.assert_main("Backend._on_mode_changed");
        self.ui_state.set_current_mode(name.unwrap_or(""));
        self.flush_ui(host);
        host.emit("propertyChanged", &[]);
    }

    /// `selectMode(mode_name)`: the toolbar's mode pick.
    pub fn select_mode(
        &mut self,
        host: &mut dyn BackendHost,
        mode_name: Option<&str>,
    ) -> Result<(), PyError> {
        host.assert_main("Backend.selectMode");
        let name = mode_name.unwrap_or("");
        if !host.mode_names().iter().any(|n| n == name) {
            return Ok(());
        }
        self.ui_state.set_current_mode(name);
        self.flush_ui(host);
        // The stack changes on the input thread; mode_changed comes back. The command may
        // run here; Python does not catch what it raises.
        Self::to_input(host, &InputCommand::SwitchMode(name.to_owned()))
    }

    // ---- auto-load (02 S89, S90) ---------------------------------------------------------

    /// `_no_profile_action`: "stop", "keep" or "default".
    fn no_profile_action(host: &mut dyn BackendHost) -> String {
        value_str(&host.config_value("profile.automation.no-profile-action"))
    }

    /// `_note_missing_once`: the missing-file notice, once per file.
    fn note_missing_once(&mut self, host: &mut dyn BackendHost, profile_path: &str) {
        if self.autoload_missing.insert(profile_path.to_owned()) {
            host.emit(
                "notify",
                &[
                    "Auto-load".to_owned(),
                    format!(
                        "{} was not loaded: the file is missing.",
                        path_name(profile_path)
                    ),
                ],
            );
        }
    }

    /// `_active_process_changed_cb(path)`: the program in front changed.
    pub fn active_process_changed(
        &mut self,
        host: &mut dyn BackendHost,
        path: &str,
    ) -> Result<(), PyError> {
        if !py_truthy(&host.config_value("profile.automation.enable-auto-loading")) {
            return Ok(());
        }
        // The program's own window is no change: clicking into it stopped the Run (GL-130).
        let exe = host.executable();
        if host.same_path(Some(path), Some(&exe)) {
            return Ok(());
        }
        let mut profile_path = host.profile_regex(path).filter(|p| !p.is_empty());
        let mut own = profile_path.is_some();
        if let Some(found) = profile_path.clone() {
            if !host.isfile(&found) {
                // Its profile is gone: say so once, then as a program with no profile
                // (02 S89): it never runs the last game's bindings.
                self.note_missing_once(host, &found);
                profile_path = None;
                own = false;
            }
        }
        if profile_path.is_none() && Self::no_profile_action(host) == "default" {
            // 02 S90a: the default profile; a missing one is said once. An empty Path reads
            // back as "." once saved: no default set.
            let value = host.config_value("profile.automation.default-profile");
            let mut default = if py_truthy(&value) {
                value_str(&value)
            } else {
                String::new()
            };
            if default.is_empty() || default == "." {
                default = String::new();
            }
            if !default.is_empty() && host.isfile(&default) {
                profile_path = Some(default);
            } else if !default.is_empty() {
                self.note_missing_once(host, &default);
            }
        }
        let Some(profile_path) = profile_path else {
            // Stop the profile, or Keep running (02 S90).
            if self.wanted_active && Self::no_profile_action(host) != "keep" {
                self.activate_gremlin(host, false)?;
            }
            return Ok(());
        };
        let open = host.profile_path();
        if !host.same_path(open.as_deref(), Some(&profile_path)) {
            if host.has_unsaved_changes() {
                // The open profile isn't this program's: it stops, as when the file is
                // missing (GL-150, 04 Q3).
                if self.wanted_active && Self::no_profile_action(host) != "keep" {
                    self.activate_gremlin(host, false)?;
                }
                // Never switch over unsaved edits; say so once per profile.
                if self.autoload_held.as_deref() != Some(profile_path.as_str()) {
                    self.autoload_held = Some(profile_path.clone());
                    host.emit(
                        "notify",
                        &[
                            "Auto-load Waited".to_owned(),
                            format!(
                                "{} was not loaded because the open profile has unsaved \
                                 changes. Save or discard them and auto-load switches next \
                                 time.",
                                path_name(&profile_path)
                            ),
                        ],
                    );
                }
                return Ok(());
            }
            if own {
                // A program's own profile opened: notices may show again. Not for the
                // default, which stands in for a missing file.
                self.autoload_held = None;
                self.autoload_missing.clear();
            }
            self.activate_gremlin(host, false)?;
            host.load_profile_slot(&profile_path);
        }
        if !self.wanted_active {
            self.activate_gremlin(host, true)?;
        }
        Ok(())
    }

    // ---- input highlight -----------------------------------------------------------------

    /// `_highlight_input(event)`: the device page that is open moves its highlight to the
    /// input the stick moved.
    pub fn highlight_input(&mut self, host: &mut dyn BackendHost, event: &HighlightEvent) {
        host.assert_main("Backend._highlight_input");
        if !py_truthy(&host.config_value("ui.general.input-highlighting"))
            || host.suspend_highlight()
        {
            return;
        }
        if guid_key(&event.device_guid) == guid_key(UUID_OSC) {
            return;
        }
        // Events the program makes (macro steps, refresh axes, Hat as Buttons) are not the
        // hardware moving (GL-244).
        if event.synthetic {
            return;
        }
        if !host.should_process() {
            return;
        }
        if self.ui_state.current_room() == "status" {
            return;
        }
        // Highlighting stays on the device page that is open.
        let same_device = matches!(self.ui_state.current_input(), CurrentInput::Set(_))
            && self
                .ui_state
                .current_input_guid()
                .is_some_and(|g| guid_key(g) == guid_key(&event.device_guid));
        if self.ui_state.current_tab() != "physical" || !same_device {
            return;
        }
        let identifier = InputIdentifier::new(
            Some(&event.device_guid),
            Some(event.event_type),
            Some(event.identifier.clone()),
        );
        if let Ok(index) = identifier.linear_index(host) {
            host.emit("setInputIndex", &[index.to_string()]);
        }
    }

    // ---- the main window's menu commands (13 S17, S25, S27) ------------------------------

    /// `_commands_not_ready`: the control API's answer while Main.qml hasn't handed over its
    /// menu commands yet.
    fn commands_not_ready() -> PyError {
        PyError::call_error("The menu commands aren't ready yet.", "not_ready")
    }

    /// `_command_bridge`: both functions handed over and callable.
    fn command_bridge(&self, host: &mut dyn BackendHost) -> bool {
        if !self.command_list_set || !self.command_run_set {
            return false;
        }
        host.js_callable("list") && host.js_callable("run")
    }

    /// `command_list()`: [{id, text, group, window}] in menu order.
    pub fn command_list(&mut self, host: &mut dyn BackendHost) -> Result<Vec<CommandRow>, PyError> {
        host.assert_main("Backend.command_list");
        if !self.command_bridge(host) {
            return Err(Self::commands_not_ready());
        }
        let value = host.js_call_list();
        let rows = if value.is_error { None } else { value.variant };
        let Some(Value::Array(rows)) = rows else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for row in rows {
            let Value::Object(row) = row else { continue };
            if !row.get("id").is_some_and(py_truthy) {
                continue;
            }
            let text = |key: &str| value_str(row.get(key).unwrap_or(&Value::String(String::new())));
            out.push(CommandRow {
                id: text("id"),
                text: text("text"),
                group: text("group"),
                window: row.get("window").is_some_and(py_truthy),
            });
        }
        Ok(out)
    }

    /// `run_command_id(command_id)`: runs a menu command by its id; false when it can't be
    /// used now.
    pub fn run_command_id(
        &mut self,
        host: &mut dyn BackendHost,
        command_id: &str,
    ) -> Result<bool, PyError> {
        host.assert_main("Backend.run_command_id");
        if !self.command_bridge(host) {
            return Err(Self::commands_not_ready());
        }
        let value = host.js_call_run(command_id);
        if value.is_error {
            let text = value.text.trim().trim_end_matches('.').to_owned();
            return Err(PyError::call_error(
                &format!("The command '{command_id}' failed: {text}."),
                "failed",
            ));
        }
        Ok(value.bool_value)
    }

    /// What `register_api_calls` registers: (call, summary).
    pub fn api_calls() -> [(&'static str, &'static str); 2] {
        [
            (
                "commands",
                "The main window's menu commands: id, text and group.",
            ),
            (
                "command.run",
                "Runs a main window menu command by its id, as the menus do.",
            ),
        ]
    }

    /// The control API call `commands`.
    pub fn api_commands(&mut self, host: &mut dyn BackendHost) -> Result<Vec<CommandRow>, PyError> {
        self.command_list(host)
    }

    /// The control API call `command.run` {id}: an id that isn't a main window command is an
    /// error; a known one that can't be used now answers ran false.
    pub fn api_command_run(
        &mut self,
        host: &mut dyn BackendHost,
        args: Option<&Value>,
    ) -> Result<bool, PyError> {
        let id = args
            .and_then(|a| a.get("id"))
            .filter(|v| py_truthy(v))
            .map(value_str)
            .unwrap_or_default();
        let command_id = id.trim().to_owned();
        if command_id.is_empty() {
            return Err(PyError::call_error("command.run needs id.", "bad_args"));
        }
        let known: Vec<String> = self.command_list(host)?.into_iter().map(|r| r.id).collect();
        if !known.contains(&command_id) {
            return Err(PyError::call_error(
                &format!("No command called '{command_id}'."),
                "not_found",
            ));
        }
        self.run_command_id(host, &command_id)
    }

    // ---- texts and small state -----------------------------------------------------------

    /// `windowTitle`: the profile's file name, or "Untitled" before its first save.
    pub fn window_title(&self, host: &dyn BackendHost) -> String {
        match host.profile_path() {
            Some(path) => path_name(&path),
            None => "Untitled".to_owned(),
        }
    }

    /// `profilePath()` (slot).
    pub fn profile_path(&self, host: &dyn BackendHost) -> String {
        host.profile_path().unwrap_or_default()
    }

    /// `last_save_problem()`: the file a save could not write, or why the profile's own
    /// write failed.
    pub fn last_save_problem(&self) -> String {
        if !self.save_problem.is_empty() {
            self.save_problem.clone()
        } else {
            self.save_failure.clone()
        }
    }

    /// `saveProblem()` (slot).
    pub fn save_problem(&self) -> String {
        self.save_problem.clone()
    }

    /// `isActionExpanded(uuid_str, index)`: expanded unless it was closed.
    pub fn is_action_expanded(&self, uuid_str: &str, index: i64) -> Result<bool, PyError> {
        let key = (py_uuid(uuid_str)?, index);
        Ok(self.action_state.get(&key).copied().unwrap_or(true))
    }

    /// `setIsActionExpanded(uuid_str, index, is_expanded)`.
    pub fn set_is_action_expanded(
        &mut self,
        uuid_str: &str,
        index: i64,
        is_expanded: bool,
    ) -> Result<(), PyError> {
        let key = (py_uuid(uuid_str)?, index);
        self.action_state.insert(key, is_expanded);
        Ok(())
    }

    /// `_record_profile_use(path)`: the profile is the most recently used one.
    pub fn record_profile_use(&mut self, host: &mut dyn BackendHost, path: &str) {
        host.config_set(
            "global.internal.last-profile",
            &Value::String(path.to_owned()),
        );
        let recent = host.config_value("global.internal.recent-profiles");
        let recent: Vec<Value> = match recent {
            Value::Array(items) => items,
            _ => Vec::new(),
        };
        let updated = host.updated_recent_profiles(&recent, path, MAX_RECENT_PROFILES);
        host.config_set("global.internal.recent-profiles", &Value::Array(updated));
        host.emit("recentProfilesChanged", &[]);
    }

    /// `forgetProfile(fpath)`: takes a profile off the start-up and Recent lists.
    pub fn forget_profile(&mut self, host: &mut dyn BackendHost, fpath: &str) {
        let value = host.config_value("global.internal.last-profile");
        let last = if py_truthy(&value) {
            value_str(&value)
        } else {
            String::new()
        };
        if host.same_path(Some(&last), Some(fpath)) {
            host.config_set(
                "global.internal.last-profile",
                &Value::String(String::new()),
            );
        }
        let value = host.config_value("global.internal.recent-profiles");
        let recent: Vec<Value> = match value {
            Value::Array(items) => items,
            _ => Vec::new(),
        };
        let mut kept = Vec::new();
        for entry in &recent {
            let text = value_str(entry);
            if !host.same_path(Some(&text), Some(fpath)) {
                kept.push(entry.clone());
            }
        }
        if kept != recent {
            host.config_set("global.internal.recent-profiles", &Value::Array(kept));
            host.emit("recentProfilesChanged", &[]);
        }
    }
}

#[cfg(test)]
mod tests;
