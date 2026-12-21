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
//! Also here: profile save (`saveProfile` and its texts), load (`_read_profile`, `_load_profile`,
//! `loadProfile`, `loadRecentProfile`, `openLastProfile`, `run_profile`), `newProfile`, the load
//! notices (`_cant_send_notice`, `_source_device_name`, `_load_notes`) and the recovery offer
//! state; the profile itself, its XML files, the recovery copies, the Library and the
//! Configuration are the host's.
//!
//! What the program's owners hold (part b contract, in the report): the constructor (config,
//! Logical Device and OSC files, process monitor, recovery timer, health), the connected slots
//! (`_profile_change_handler` runs on `profileChanged`: mode reset, user scripts, the Scripts
//! models; `_device_change`, `_on_mode_changed`, `_on_run_started`/`stopped` are connected to the
//! input thread and the EventListener), `restoreRecovery`, the three `discard*` slots,
//! `unfinishedActions`, `takeRecoveryOffer`, `profileContainsUnsavedChanges` /
//! `profileLooksUnsaved`, `useDarkMode`, `uiScale`, `healthBrokenCount`, `recentProfiles`, the
//! program folders and `minimize`; `setCommandBridge` keeps the two JavaScript functions (the rules
//! hold only whether each is set; the model holds and calls them through
//! [`BackendHost::js_call_list`] and [`BackendHost::js_call_run`]).
//!
//! Where Python raises, the rules return a [`PyError`]; nothing is changed that Python had
//! not changed before it raised (the Run state after `activate_gremlin`'s `finally` block,
//! for one).

use super::device::{DeviceFacts, InputIdentifier};
use super::ui_state::{CurrentInput, UiEmit, UiStateRules};
use super::{path_name, py_truthy, py_uuid, PyError};
use gremlin_core::event::{Event, HatDirection, InputId, InputType, InputValue};
use gremlin_core::modules::{guid_key, UUID_OSC};
use gremlin_core::profile_xml::py_bool;
use gremlin_core::py_repr::{str_repr, value_repr, value_str};
use gremlin_core::references::IdKey;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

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
    /// `event.value`: an axis' position, a button's state or a hat's direction.
    pub value: InputValue,
}

impl HighlightEvent {
    /// The call's fifth argument: an axis' position as a number, a button's state as a
    /// boolean, a hat's direction as its name.
    pub fn value_to_json(value: InputValue) -> Value {
        match value {
            InputValue::Axis(v) => Value::from(v),
            InputValue::Button(pressed) => Value::Bool(pressed),
            InputValue::Hat(direction) => Value::from(direction.name()),
        }
    }

    /// Reads [`Self::value_to_json`]. A missing or unreadable argument is the type's resting
    /// value: the caller that sends none (the Python host, which keeps the event itself and
    /// answers `should_process` from it) never has this value read.
    pub fn value_from_json(event_type: InputType, arg: Option<&Value>) -> InputValue {
        match event_type {
            InputType::JoystickAxis => InputValue::Axis(arg.and_then(Value::as_f64).unwrap_or(0.0)),
            InputType::JoystickHat => InputValue::Hat(
                arg.and_then(Value::as_str)
                    .and_then(|name| HatDirection::from_name(name).ok())
                    .unwrap_or_default(),
            ),
            _ => InputValue::Button(arg.and_then(Value::as_bool).unwrap_or(false)),
        }
    }

    /// The event as the program's significance check reads it (`None` when the identifier
    /// is not an input number or a key).
    pub fn to_event(&self) -> Option<Event> {
        let identifier = match &self.identifier {
            IdKey::Num(n) => InputId::Index(u32::try_from(*n).ok()?),
            IdKey::Key(scan_code, extended) => InputId::Key {
                scan_code: u32::try_from(*scan_code).ok()?,
                extended: *extended,
            },
            _ => return None,
        };
        let mut event = Event::new(self.event_type, identifier, &self.device_guid, self.value);
        event.synthetic = self.synthetic;
        Some(event)
    }
}

/// Why `profile.to_xml` did not simply succeed.
#[derive(Debug, Clone)]
pub enum SaveIssue {
    /// `profile.SaveIncomplete`: the profile was written, other files it saves were not.
    /// `message` is `str(error)`.
    Incomplete {
        message: String,
        failed: Vec<String>,
    },
    /// Any other exception.
    Failed(PyError),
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
    fn should_process(&mut self, event: &HighlightEvent) -> bool;
    /// `updated_recent_profiles(recent, path, limit)`.
    fn updated_recent_profiles(&mut self, recent: &[Value], path: &str, limit: i64) -> Vec<Value>;
    /// `to_local_path(url_or_path)`: the file's path as text (`str(Path)`); "." for none.
    fn to_local_path(&mut self, text: Option<&str>) -> String;
    /// `persist_log(message)`.
    fn persist_log(&mut self, text: &str);
    /// `logging.getLogger("system").<level>(text)`; `exception` also logs the traceback.
    fn log_system(&mut self, level: &str, text: &str);
    /// `display_error(message, details)`.
    fn display_error(&mut self, message: &str, details: &str);
    /// `self.profile.to_xml(path)`.
    fn profile_to_xml(&mut self, path: &str) -> Result<(), SaveIssue>;
    /// `self.profile.fpath = path`.
    fn set_profile_path(&mut self, path: &str);
    /// `self._recovery.saved(path)`.
    fn recovery_saved(&mut self, path: &str);
    /// `self._recovery.forget_session()`.
    fn recovery_forget_session(&mut self);
    /// `self._recovery.offer_for(path)`.
    fn recovery_offer_for(&mut self, path: Option<&str>) -> Option<Value>;
    /// `profile.Profile()` made to be read into (not the open one yet).
    fn profile_create_pending(&mut self);
    /// `new_profile.from_xml(Path(path))`; the pending profile has that path after it.
    fn profile_from_xml(&mut self, path: &str) -> Result<(), PyError>;
    /// `self.profile = new_profile`: the pending profile becomes the open one.
    fn profile_adopt_pending(&mut self);
    /// `self.profile = profile.Profile()`: a new, empty profile is open (no path).
    fn profile_open_new(&mut self);
    /// `self.profile.mark_clean()`.
    fn profile_mark_clean(&mut self);
    /// `getattr(new_profile, "load_warnings", [])`.
    fn profile_load_warnings(&mut self) -> Vec<String>;
    /// `profile_folder in sys.path`.
    fn sys_path_contains(&mut self, folder: &str) -> bool;
    /// `sys.path.insert(0, folder)`.
    fn sys_path_insert(&mut self, folder: &str);
    /// `output.cant_send_bindings(loaded)`: dictionaries with `device_guid`, `device_name`.
    fn cant_send_bindings(&mut self) -> Result<Vec<Value>, PyError>;
    /// `binding_edit.device_name(guid, loaded)`: a device's name even when unplugged.
    fn binding_device_name(&mut self, guid: &str) -> String;
    /// Whether the JavaScript function (`list` or `run`) is callable (`isCallable()`).
    fn js_callable(&mut self, which: &str) -> bool;
    /// `list_fn.call([])`.
    fn js_call_list(&mut self) -> JsResult;
    /// `run_fn.call([QJSValue(command_id)])`.
    fn js_call_run(&mut self, command_id: &str) -> JsResult;
}

/// `os.path.dirname` as Windows' `ntpath` splits it: the head without its trailing
/// separators, except a drive root.
pub fn ntpath_dirname(path: &str) -> String {
    let (drive, rest) = match path.as_bytes() {
        [_, b':', ..] => path.split_at(2),
        _ => ("", path),
    };
    let cut = rest.rfind(['\\', '/']).map_or(0, |i| i + 1);
    let head = &rest[..cut];
    let trimmed = head.trim_end_matches(['\\', '/']);
    let head = if trimmed.is_empty() { head } else { trimmed };
    format!("{drive}{head}")
}

/// `Backend`'s state and rules.
pub struct BackendRules {
    ui_state: Rc<RefCell<UiStateRules>>,
    starting: Cell<bool>,
    wanted_active: Cell<bool>,
    /// Run and Stop commands queued on the input thread whose answer is not back yet: an
    /// answer while a later one is still queued is stale and doesn't change the status
    /// (06 THR-QUICK-STOP).
    queued_runs: Cell<u32>,
    autoload_held: RefCell<Option<String>>,
    autoload_missing: RefCell<BTreeSet<String>>,
    /// The (profile, program) an auto-load start is waiting on, and the one whose start
    /// failed with which error text: auto-load tries again at every switch, but the error box
    /// shows once while the same profile fails for the same program with the same text
    /// (gripe 22). A start by the user always shows it.
    autoload_start: RefCell<Option<(String, String)>>,
    autoload_failed: RefCell<Option<((String, String), String)>>,
    load_problem: RefCell<String>,
    save_failure: RefCell<String>,
    /// What the box says when the profile itself was not written (gripe 93).
    save_notice: RefCell<String>,
    save_problem: RefCell<String>,
    action_state: RefCell<BTreeMap<(String, i64), bool>>,
    recovery_offer: RefCell<Option<Value>>,
    command_list_set: Cell<bool>,
    command_run_set: Cell<bool>,
    /// `setActionBridge(list_fn, run_fn)` (13 S118): whether each function was handed over.
    action_list_set: Cell<bool>,
    action_run_set: Cell<bool>,
}

/// The action list's two JavaScript functions (`qml/action_bridge.js` `apiActionList` /
/// `apiActionRun`), as the Qt object keeps them: each takes the request as JSON text and
/// answers JSON text (13 S118).
pub trait ActionJs {
    /// Whether the function (`action_list` or `action_run`) is callable.
    fn callable(&mut self, which: &str) -> bool;
    /// Calls the function with the request's JSON text.
    fn call(&mut self, which: &str, request: &str) -> JsResult;
}

impl Default for BackendRules {
    fn default() -> Self {
        Self::new()
    }
}

impl BackendRules {
    pub fn new() -> Self {
        Self::with_ui_state(Rc::new(RefCell::new(UiStateRules::new())))
    }

    /// Rules working on the UIState rules `ui_state` (the `UIState` Qt object's own).
    pub fn with_ui_state(ui_state: Rc<RefCell<UiStateRules>>) -> Self {
        Self {
            ui_state,
            starting: Cell::new(false),
            wanted_active: Cell::new(false),
            queued_runs: Cell::new(0),
            autoload_held: RefCell::new(None),
            autoload_missing: RefCell::new(BTreeSet::new()),
            autoload_start: RefCell::new(None),
            autoload_failed: RefCell::new(None),
            load_problem: RefCell::new(String::new()),
            save_failure: RefCell::new(String::new()),
            save_notice: RefCell::new(String::new()),
            save_problem: RefCell::new(String::new()),
            action_state: RefCell::new(BTreeMap::new()),
            recovery_offer: RefCell::new(None),
            command_list_set: Cell::new(false),
            command_run_set: Cell::new(false),
            action_list_set: Cell::new(false),
            action_run_set: Cell::new(false),
        }
    }

    // ---- state the model reads and writes ------------------------------------------------

    /// `_starting`: Run was pressed and `runStarted` is not back yet.
    pub fn starting(&self) -> bool {
        self.starting.get()
    }

    /// The UIState's rules; a borrow is held only for the one call made on it, never across a
    /// call out to the host, so a handler may read or change it from inside a signal.
    pub fn ui(&self) -> std::cell::RefMut<'_, UiStateRules> {
        self.ui_state.borrow_mut()
    }

    /// `Backend.currentMode` and the control API's `state.mode` (01 S63): the mode the toolbar's
    /// Mode box shows, which is the UIState's, and which the Run starts in. The Run's own copy
    /// (the engine's mode, the stopped mode) is not read: it kept the old value after a
    /// profile load or a deleted mode.
    pub fn window_mode(&self) -> String {
        self.ui_state.borrow().current_mode().to_owned()
    }

    /// `_wanted_active`: what the last Run or Stop asked for.
    pub fn wanted_active(&self) -> bool {
        self.wanted_active.get()
    }

    /// A test sets the Run state it starts from.
    pub fn set_starting(&self, value: bool) {
        self.starting.set(value);
    }

    /// A test sets what auto-load already said.
    pub fn set_autoload(&self, held: Option<String>, missing: Vec<String>) {
        *self.autoload_held.borrow_mut() = held;
        *self.autoload_missing.borrow_mut() = missing.into_iter().collect();
    }

    pub fn set_wanted_active(&self, value: bool) {
        self.wanted_active.set(value);
    }

    /// `takeRecoveryOffer()`: the offer, once.
    pub fn take_recovery_offer(&self) -> Option<Value> {
        self.recovery_offer.borrow_mut().take()
    }

    /// `_recovery_offer`: the recovery copy waiting to be offered.
    pub fn recovery_offer(&self) -> Option<Value> {
        self.recovery_offer.borrow().clone()
    }

    pub fn autoload_held(&self) -> Option<String> {
        self.autoload_held.borrow().clone()
    }

    pub fn autoload_missing(&self) -> Vec<String> {
        self.autoload_missing.borrow().iter().cloned().collect()
    }

    /// `_load_problem`: why the last profile load failed (the profile loading, still
    /// Python's, sets it).
    pub fn load_problem(&self) -> String {
        self.load_problem.borrow().clone()
    }

    pub fn set_load_problem(&self, text: &str) {
        *self.load_problem.borrow_mut() = text.to_owned();
    }

    pub fn save_failure(&self) -> String {
        self.save_failure.borrow().clone()
    }

    /// `saveProfile` starts with both cleared; its failure texts are set through these.
    #[cfg(test)]
    pub fn set_save_texts(&self, problem: &str, failure: &str) {
        *self.save_problem.borrow_mut() = problem.to_owned();
        *self.save_failure.borrow_mut() = failure.to_owned();
    }

    /// `setCommandBridge(list_fn, run_fn)`: whether each function was handed over.
    pub fn set_command_bridge(&self, list_set: bool, run_set: bool) {
        self.command_list_set.set(list_set);
        self.command_run_set.set(run_set);
    }

    /// `setActionBridge(list_fn, run_fn)`: whether each function was handed over (13 S118).
    pub fn set_action_bridge(&self, list_set: bool, run_set: bool) {
        self.action_list_set.set(list_set);
        self.action_run_set.set(run_set);
    }

    /// Hands the UIState's signals to the host in order, as Python sends them from inside the
    /// Backend's own methods.
    pub fn flush_ui(&self, host: &mut dyn BackendHost) {
        let emits = self.ui_state.borrow_mut().take_emits();
        for emit in emits {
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
    /// (start-up, a test without it), here. True when it was queued on the running thread
    /// (its answer comes later).
    fn to_input(host: &mut dyn BackendHost, command: &InputCommand) -> Result<bool, PyError> {
        if host.input_is_running() {
            host.input_call(command).map(|()| true)
        } else if host.input_is_inline() {
            host.input_call(command).map(|()| false)
        } else {
            host.run_direct(command).map(|()| false)
        }
    }

    /// A Run or Stop went to the input thread: one more answer to wait for.
    fn note_queued(&self, queued: bool) {
        if queued {
            self.queued_runs
                .set(self.queued_runs.get().saturating_add(1));
        }
    }

    /// A Run or Stop answer arrived: true when a later command is still queued, so this
    /// answer is stale (the status waits for the last one; 06 THR-QUICK-STOP).
    fn answer_is_stale(&self) -> bool {
        let left = self.queued_runs.get().saturating_sub(1);
        self.queued_runs.set(left);
        left > 0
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
    pub fn toggle_active_state(&self, host: &mut dyn BackendHost) -> Result<(), PyError> {
        self.activate_gremlin(host, !self.wanted_active.get())
    }

    /// `activate_gremlin(activate)`: Run (true) or Stop (false), sent to the input thread
    /// without waiting. The `finally` block runs even when the body raised.
    pub fn activate_gremlin(
        &self,
        host: &mut dyn BackendHost,
        activate: bool,
    ) -> Result<(), PyError> {
        host.assert_main("Backend.activate_gremlin");
        let body = self.activate_body(host, activate);
        if !host.input_is_running() || host.input_is_inline() {
            // Done already, on this thread: show it now (nothing is left queued).
            self.queued_runs.set(0);
            self.starting.set(false);
            let running = host.runner_is_running();
            self.wanted_active.set(running);
            Self::sync_run_highlight_hold(host);
        }
        host.emit("activityChanged", &[]);
        body
    }

    fn activate_body(&self, host: &mut dyn BackendHost, activate: bool) -> Result<(), PyError> {
        if activate {
            host.hold_highlight("run");
            // A copy taken now: edits apply at the next Run (answer 6a).
            let snapshot = host.profile_snapshot()?;
            self.starting.set(true);
            self.wanted_active.set(true);
            let mode = self.ui_state.borrow().current_mode().to_owned();
            // Inline: logged and shown by the runner, which has stopped.
            if let Ok(queued) = Self::to_input(host, &InputCommand::Start { snapshot, mode }) {
                self.note_queued(queued);
            }
            Ok(())
        } else {
            self.starting.set(false);
            self.wanted_active.set(false);
            let queued = Self::to_input(host, &InputCommand::Stop)?;
            self.note_queued(queued);
            Ok(())
        }
    }

    /// `_on_run_started(ok, error)`: the input thread has started the Run, or it failed and
    /// stopped.
    /// Returns whether the start-failed error box is to be shown: not for an auto-load start
    /// that fails again with the same profile, program and error text (gripe 22).
    /// A stale answer (a Stop or Run pressed after it is still queued) leaves the status to
    /// the last answer (06 THR-QUICK-STOP).
    pub fn on_run_started(&self, host: &mut dyn BackendHost, ok: bool, error: &str) -> bool {
        host.assert_main("Backend._on_run_started");
        let stale = self.answer_is_stale();
        if !ok && self.starting.get() && !stale {
            self.wanted_active.set(false);
        }
        let by_auto_load = self.autoload_start.borrow_mut().take();
        let repeat = !ok
            && by_auto_load.as_ref().is_some_and(|key| {
                self.autoload_failed
                    .borrow()
                    .as_ref()
                    .is_some_and(|(k, e)| k == key && e == error)
            });
        *self.autoload_failed.borrow_mut() = if ok {
            None
        } else {
            by_auto_load.map(|key| (key, error.to_owned()))
        };
        if !stale {
            self.starting.set(false);
            Self::sync_run_highlight_hold(host);
            host.emit("activityChanged", &[]);
        }
        host.emit(
            "runStartHandled",
            &[py_bool(ok).to_owned(), error.to_owned()],
        );
        !repeat
    }

    /// `_on_run_stopped()`.
    pub fn on_run_stopped(&self, host: &mut dyn BackendHost) {
        host.assert_main("Backend._on_run_stopped");
        let stale = self.answer_is_stale();
        if self.starting.get() || stale {
            // Stop then Run pressed quickly: the Stop's answer came first; the Run's
            // runStarted still follows. Or a later Run or Stop is still queued.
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
    pub fn device_change(&self, host: &mut dyn BackendHost, what: &str) -> Result<(), PyError> {
        if host.devices_switching() {
            host.trace_screen_saver(
                "device change: profile kept running (devices being \
                 switched by Screen Saver Mode)",
            );
            return Ok(());
        }
        let behavior = host.config_value("global.general.device-change-behavior");
        match behavior.as_str() {
            Some("Disable") => {
                // Only a Run that is stopped by it says so, naming the device (06 S42).
                let stops = self.wanted_active.get();
                self.activate_gremlin(host, false)?;
                if stops && !what.is_empty() {
                    host.emit(
                        "notify",
                        &[
                            "Profile Stopped".to_owned(),
                            format!("Profile stopped: {what}"),
                        ],
                    );
                }
            }
            Some("Ignore") => {}
            Some("Reload") if self.wanted_active.get() => {
                self.activate_gremlin(host, false)?;
                self.activate_gremlin(host, true)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// `_on_mode_changed(name)`; `None` is Python's `None`.
    pub fn on_mode_changed(&self, host: &mut dyn BackendHost, name: Option<&str>) {
        host.assert_main("Backend._on_mode_changed");
        self.ui_state
            .borrow_mut()
            .set_current_mode(name.unwrap_or(""));
        self.flush_ui(host);
        host.emit("propertyChanged", &[]);
    }

    /// `profile._follow_editor(old, new)`: the mode shown in the main window follows a renamed
    /// or deleted mode (the new name; for a delete, the profile's first mode). Nothing when
    /// it shows another mode or there is no new name.
    pub fn follow_editor(&self, host: &mut dyn BackendHost, old_name: &str, new_name: &str) {
        let follows = self.ui_state.borrow().current_mode() == old_name && !new_name.is_empty();
        if follows {
            self.ui_state.borrow_mut().set_current_mode(new_name);
            self.flush_ui(host);
        }
    }

    /// `selectMode(mode_name)`: the toolbar's mode pick.
    pub fn select_mode(
        &self,
        host: &mut dyn BackendHost,
        mode_name: Option<&str>,
    ) -> Result<(), PyError> {
        host.assert_main("Backend.selectMode");
        let name = mode_name.unwrap_or("");
        if !host.mode_names().iter().any(|n| n == name) {
            return Ok(());
        }
        self.ui_state.borrow_mut().set_current_mode(name);
        self.flush_ui(host);
        // The stack changes on the input thread; mode_changed comes back. The command may
        // run here; Python does not catch what it raises.
        Self::to_input(host, &InputCommand::SwitchMode(name.to_owned())).map(|_| ())
    }

    // ---- auto-load (02 S89, S90) ---------------------------------------------------------

    /// `_no_profile_action`: "stop", "keep" or "default".
    fn no_profile_action(host: &mut dyn BackendHost) -> String {
        value_str(&host.config_value("profile.automation.no-profile-action"))
    }

    /// `_note_missing_once`: the missing-file notice, once per file.
    fn note_missing_once(&self, host: &mut dyn BackendHost, profile_path: &str) {
        let first = self
            .autoload_missing
            .borrow_mut()
            .insert(profile_path.to_owned());
        if first {
            host.emit(
                "notify",
                &[
                    "Auto-load".to_owned(),
                    format!(
                        "{} wasn't loaded, because the file is missing.",
                        path_name(profile_path)
                    ),
                ],
            );
        }
    }

    /// `_active_process_changed_cb(path)`: the program in front changed.
    pub fn active_process_changed(
        &self,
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
            if self.wanted_active.get() && Self::no_profile_action(host) != "keep" {
                self.activate_gremlin(host, false)?;
            }
            return Ok(());
        };
        let open = host.profile_path();
        if !host.same_path(open.as_deref(), Some(&profile_path)) {
            if host.has_unsaved_changes() {
                // The open profile isn't this program's: it stops, as when the file is
                // missing (GL-150, 04 Q3).
                if self.wanted_active.get() && Self::no_profile_action(host) != "keep" {
                    self.activate_gremlin(host, false)?;
                }
                // Never switch over unsaved edits; say so once per profile.
                let held = self.autoload_held.borrow().clone();
                if held.as_deref() != Some(profile_path.as_str()) {
                    *self.autoload_held.borrow_mut() = Some(profile_path.clone());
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
                *self.autoload_held.borrow_mut() = None;
                self.autoload_missing.borrow_mut().clear();
            }
            self.activate_gremlin(host, false)?;
            host.load_profile_slot(&profile_path);
        }
        if !self.wanted_active.get() {
            *self.autoload_start.borrow_mut() = Some((profile_path.clone(), path.to_owned()));
            let started = self.activate_gremlin(host, true);
            if started.is_err() {
                // No `on_run_started` follows: nothing is waiting on this start.
                *self.autoload_start.borrow_mut() = None;
            }
            started?;
        }
        Ok(())
    }

    // ---- input highlight -----------------------------------------------------------------

    /// `_highlight_input(event)`: the device page that is open moves its highlight to the
    /// input the stick moved.
    pub fn highlight_input(&self, host: &mut dyn BackendHost, event: &HighlightEvent) {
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
        if !host.should_process(event) {
            return;
        }
        if self.ui_state.borrow().current_room() == "status" {
            return;
        }
        // Highlighting stays on the device page that is open.
        let same_device = matches!(self.ui_state.borrow().current_input(), CurrentInput::Set(_))
            && self
                .ui_state
                .borrow()
                .current_input_guid()
                .is_some_and(|g| guid_key(g) == guid_key(&event.device_guid));
        if self.ui_state.borrow().current_tab() != "physical" || !same_device {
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
    pub fn command_bridge(&self, host: &mut dyn BackendHost) -> bool {
        if !self.command_list_set.get() || !self.command_run_set.get() {
            return false;
        }
        host.js_callable("list") && host.js_callable("run")
    }

    /// `command_list()`: [{id, text, group, window}] in menu order.
    pub fn command_list(&self, host: &mut dyn BackendHost) -> Result<Vec<CommandRow>, PyError> {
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
        &self,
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
    #[cfg(test)]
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

    /// The control API call `command.run` {id}: an id that isn't a main window command is an
    /// error; a known one that can't be used now answers ran false.
    pub fn api_command_run(
        &self,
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

    // ---- the one action list (13 S118-S123) ---------------------------------------------

    /// The control API's answer while Main.qml hasn't handed over the action list yet.
    fn actions_not_ready() -> PyError {
        PyError::call_error("The window actions aren't ready yet.", "not_ready")
    }

    /// `action_bridge`: both functions handed over and callable.
    pub fn action_bridge(&self, js: &mut dyn ActionJs) -> bool {
        if !self.action_list_set.get() || !self.action_run_set.get() {
            return false;
        }
        js.callable("action_list") && js.callable("action_run")
    }

    /// A text argument, trimmed ("" when absent); `bad_args` when it is there but not text.
    fn text_of(args: Option<&Value>, key: &str, call: &str) -> Result<String, PyError> {
        match args.and_then(|a| a.get(key)) {
            None | Some(Value::Null) => Ok(String::new()),
            Some(Value::String(s)) => Ok(s.trim().to_owned()),
            Some(_) => Err(PyError::call_error(
                &format!("{call}: '{key}' must be text."),
                "bad_args",
            )),
        }
    }

    /// One bridge call: the JSON answer, or the `{error, code}` it gave as a call error.
    fn action_call(
        &self,
        host: &mut dyn BackendHost,
        js: &mut dyn ActionJs,
        which: &str,
        request: &Value,
    ) -> Result<Value, PyError> {
        host.assert_main(if which == "action_list" {
            "Backend.api_action_list"
        } else {
            "Backend.api_action_run"
        });
        if !self.action_bridge(js) {
            return Err(Self::actions_not_ready());
        }
        let result = js.call(which, &request.to_string());
        if result.is_error {
            let text = result.text.trim().trim_end_matches('.').to_owned();
            return Err(PyError::call_error(
                &format!("The window actions failed: {text}."),
                "failed",
            ));
        }
        let text = match &result.variant {
            Some(Value::String(s)) => s.clone(),
            _ => result.text.clone(),
        };
        let answer: Value = serde_json::from_str(&text).map_err(|_| {
            PyError::call_error(
                "The window actions gave an answer that isn't JSON.",
                "failed",
            )
        })?;
        if let Some(error) = answer.get("error").filter(|e| !e.is_null()) {
            let code = answer
                .get("code")
                .and_then(Value::as_str)
                .filter(|c| !c.is_empty())
                .unwrap_or("failed");
            return Err(PyError::call_error(&value_str(error), code));
        }
        if !answer.is_object() {
            return Err(PyError::call_error(
                "The window actions gave an answer that isn't an object.",
                "failed",
            ));
        }
        Ok(answer)
    }

    /// The control API call `action.list` {window, page?} (S118, S119, S121): the window's
    /// actions as records; a closed window is opened first by the QML side.
    pub fn api_action_list(
        &self,
        host: &mut dyn BackendHost,
        js: &mut dyn ActionJs,
        args: Option<&Value>,
    ) -> Result<Value, PyError> {
        let window = Self::text_of(args, "window", "action.list")?;
        if window.is_empty() {
            return Err(PyError::call_error("action.list needs window.", "bad_args"));
        }
        let page = Self::text_of(args, "page", "action.list")?;
        let request = serde_json::json!({ "window": window, "page": page });
        self.action_call(host, js, "action_list", &request)
    }

    /// The control API call `action.run` {window, action, args?, confirm?} (S118, S121-S123):
    /// `{ran: true, result?, asked?, answered?}` or `{ran: false, reason}`; an unknown id is
    /// `not_found`, wrong arguments `bad_args` (checked against the record by the QML side).
    pub fn api_action_run(
        &self,
        host: &mut dyn BackendHost,
        js: &mut dyn ActionJs,
        args: Option<&Value>,
    ) -> Result<Value, PyError> {
        let window = Self::text_of(args, "window", "action.run")?;
        let action = Self::text_of(args, "action", "action.run")?;
        if window.is_empty() || action.is_empty() {
            return Err(PyError::call_error(
                "action.run needs window and action.",
                "bad_args",
            ));
        }
        let given = match args.and_then(|a| a.get("args")) {
            None | Some(Value::Null) => Value::Object(serde_json::Map::new()),
            Some(v @ Value::Object(_)) => v.clone(),
            Some(_) => {
                return Err(PyError::call_error(
                    "action.run: 'args' must be an object, e.g. {\"row\": \"Button 5\"}.",
                    "bad_args",
                ))
            }
        };
        let confirm = match args.and_then(|a| a.get("confirm")) {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => {
                return Err(PyError::call_error(
                    "action.run: 'confirm' must be true or false.",
                    "bad_args",
                ))
            }
        };
        let request = serde_json::json!({
            "window": window, "action": action, "args": given, "confirm": confirm,
        });
        let answer = self.action_call(host, js, "action_run", &request)?;
        if !answer.get("ran").is_some_and(Value::is_boolean) {
            return Err(PyError::call_error(
                &format!("The action '{action}' gave no answer."),
                "failed",
            ));
        }
        Ok(answer)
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
        let problem = self.save_problem.borrow().clone();
        if !problem.is_empty() {
            problem
        } else {
            self.save_failure.borrow().clone()
        }
    }

    /// `saveProblem()` (slot).
    pub fn save_problem(&self) -> String {
        self.save_problem.borrow().clone()
    }

    /// What the save box says: the file a save also writes that failed, else the plain
    /// sentence for the profile's own failed write (empty when neither).
    pub fn save_notice(&self) -> String {
        let problem = self.save_problem.borrow().clone();
        if problem.is_empty() {
            self.save_notice.borrow().clone()
        } else {
            problem
        }
    }

    /// `isActionExpanded(uuid_str, index)`: expanded unless it was closed.
    pub fn is_action_expanded(&self, uuid_str: &str, index: i64) -> Result<bool, PyError> {
        let key = (py_uuid(uuid_str)?, index);
        Ok(self
            .action_state
            .borrow()
            .get(&key)
            .copied()
            .unwrap_or(true))
    }

    /// `setIsActionExpanded(uuid_str, index, is_expanded)`.
    pub fn set_is_action_expanded(
        &self,
        uuid_str: &str,
        index: i64,
        is_expanded: bool,
    ) -> Result<(), PyError> {
        let key = (py_uuid(uuid_str)?, index);
        self.action_state.borrow_mut().insert(key, is_expanded);
        Ok(())
    }

    /// `_record_profile_use(path)`: the profile is the most recently used one.
    pub fn record_profile_use(&self, host: &mut dyn BackendHost, path: &str) {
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

    // ---- profile files: save, load, new (04 S19, S94, GL-157) -------------------------

    /// `_set_recovery_offer(offer)`.
    pub fn set_recovery_offer(&self, host: &mut dyn BackendHost, offer: Option<Value>) {
        *self.recovery_offer.borrow_mut() = offer;
        host.emit("recoveryOfferChanged", &[]);
    }

    /// `saveProfile(qml_url)` (slot): false when anything was not written; when the profile
    /// was but another file its Save writes was not, the profile still counts as saved at
    /// the path and the message naming that file is shown and kept in `saveProblem`. Never
    /// raises.
    pub fn save_profile(&self, host: &mut dyn BackendHost, qml_url: Option<&str>) -> bool {
        gremlin_core::trace_response::timed("profile.save", || {
            self.save_profile_steps(host, qml_url)
        })
    }

    fn save_profile_steps(&self, host: &mut dyn BackendHost, qml_url: Option<&str>) -> bool {
        *self.save_problem.borrow_mut() = String::new();
        // Why the profile itself wasn't written, for last_save_problem only.
        *self.save_failure.borrow_mut() = String::new();
        *self.save_notice.borrow_mut() = String::new();
        let path = host.to_local_path(qml_url);
        if path.is_empty() || path == "." {
            *self.save_failure.borrow_mut() =
                "The profile wasn't saved because it has no file yet. Save it with a file name first.".to_owned();
            return false;
        }
        // Written first: a save that fails leaves the profile on its file.
        let mut incomplete: Option<(String, Vec<String>)> = None;
        match host.profile_to_xml(&path) {
            Ok(()) => {}
            Err(SaveIssue::Incomplete { message, failed }) => incomplete = Some((message, failed)),
            Err(SaveIssue::Failed(error)) => {
                host.persist_log(&format!(
                    "Persist profile save failed path={}",
                    qml_url.map_or("None".to_owned(), str_repr)
                ));
                let reason = error.message.trim().trim_end_matches('.').to_owned();
                let exact = if reason.is_empty() {
                    error.class.clone()
                } else {
                    reason
                };
                // Gripe 93: the box names the file and says why in plain words; the exact
                // cause goes to the log.
                host.log_system(
                    "exception",
                    &format!("Failed to save profile {path}: {exact}"),
                );
                *self.save_notice.borrow_mut() =
                    gremlin_core::stores::plain_save_failure(&path, &error.class, &error.message);
                *self.save_failure.borrow_mut() =
                    format!("The profile wasn't saved. {exact}. Check the folder and try again.");
                return false;
            }
        }
        host.set_profile_path(&path);
        let now = host.profile_path().unwrap_or_default();
        if !host.isfile(&now) {
            host.persist_log(&format!(
                "Persist profile save failed path=WindowsPath({}) reason='file missing after write'",
                str_repr(&path.replace('\\', "/"))
            ));
            *self.save_failure.borrow_mut() =
                format!("The profile wasn't saved: the file '{path}' isn't there after saving. Try saving again.");
            return false;
        }
        self.record_profile_use(host, &path);
        host.recovery_saved(&path);
        host.emit("windowTitleChanged", &[]);
        if let Some((message, failed)) = incomplete {
            *self.save_problem.borrow_mut() = message;
            let failed = Value::Array(failed.into_iter().map(Value::String).collect());
            host.persist_log(&format!(
                "Persist profile save incomplete path={path} failed={}",
                value_repr(&failed)
            ));
            host.emit(
                "notify",
                &["Save".to_owned(), self.save_problem.borrow().clone()],
            );
            return false;
        }
        host.persist_log(&format!("Persist profile save ok path={path}"));
        true
    }

    /// `_source_device_name(binding, loaded)`: a source device's name, even unplugged (04
    /// S32a): Gremlin's live name, then its module's name, then the profile's stored name;
    /// the id only when nothing names it.
    fn source_device_name(host: &mut dyn BackendHost, binding: &Value) -> String {
        let text = |key: &str| {
            binding
                .get(key)
                .filter(|v| py_truthy(v))
                .map(value_str)
                .unwrap_or_default()
        };
        let guid = text("device_guid");
        let live = text("device_name").trim().to_owned();
        let strip = |s: &str| s.trim_matches(|c| c == '{' || c == '}').to_lowercase();
        if !live.is_empty() && strip(&live) != strip(&guid) {
            return live;
        }
        if !guid.is_empty() {
            return host.binding_device_name(&guid);
        }
        if live.is_empty() {
            "?".to_owned()
        } else {
            live
        }
    }

    /// `_cant_send_notice(loaded)`: the load notice for bindings that can't be sent, per
    /// source device with its count; "" when there are none.
    pub fn cant_send_notice(host: &mut dyn BackendHost) -> String {
        let found = match host.cant_send_bindings() {
            Ok(found) => found,
            Err(_) => {
                host.log_system("exception", "Could not check what can't be sent");
                return String::new();
            }
        };
        let mut counts: Vec<(String, usize)> = Vec::new();
        for binding in &found {
            let name = Self::source_device_name(host, binding);
            match counts.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 += 1,
                None => counts.push((name, 1)),
            }
        }
        let mut parts: Vec<String> = Vec::new();
        for (name, count) in counts {
            if parts.is_empty() {
                let noun = if count == 1 {
                    "binding output"
                } else {
                    "binding outputs"
                };
                parts.push(format!("{name}: {count} {noun} not found."));
            } else {
                parts.push(format!("{name}: {count}."));
            }
        }
        parts.join(" ")
    }

    /// `_load_notes(logical, osc)`: (title, text) per file with warnings.
    pub fn load_notes(logical: &[String], osc: &[String]) -> Vec<(String, String)> {
        let mut notes = Vec::new();
        if !logical.is_empty() {
            notes.push(("Logical Device".to_owned(), logical.join("\n")));
        }
        if !osc.is_empty() {
            notes.push(("OSC".to_owned(), osc.join("\n")));
        }
        notes
    }

    /// `_read_profile(fpath)`: makes the profile at fpath the open one; raises when it can't
    /// be read (the open profile stays then).
    pub fn read_profile(&self, host: &mut dyn BackendHost, fpath: &str) -> Result<(), PyError> {
        self.read_pending(host, fpath)?;
        self.adopt_pending(host, fpath);
        Ok(())
    }

    /// The first half of `_read_profile`: reads the file into the pending profile and
    /// changes nothing else, so the open profile (and a Run of it) stays whole.
    fn read_pending(&self, host: &mut dyn BackendHost, fpath: &str) -> Result<(), PyError> {
        host.profile_create_pending();
        gremlin_core::trace_response::timed("profile.read", || host.profile_from_xml(fpath))?;
        Ok(())
    }

    /// The second half: the pending profile becomes the open one.
    fn adopt_pending(&self, host: &mut dyn BackendHost, fpath: &str) {
        gremlin_core::trace_response::timed("profile.adopt", || {
            self.adopt_pending_steps(host, fpath);
        });
    }

    fn adopt_pending_steps(&self, host: &mut dyn BackendHost, fpath: &str) {
        let folder = ntpath_dirname(fpath);
        // Added once, in front; the rest keeps its order.
        if !host.sys_path_contains(&folder) {
            host.sys_path_insert(&folder);
        }
        host.profile_adopt_pending();
        host.persist_log(&format!("Persist profile load path={fpath}"));
        // What opened but won't run as saved (actions of an unknown type, GL-105): said
        // once, at load.
        // One message, all of it: what was repaired, what was left out (gripe 87) and what
        // can't be sent; the window has one notice, so a second would replace the first.
        let mut warnings = host.profile_load_warnings();
        for warning in &warnings {
            host.log_system("warning", warning);
        }
        let notice = Self::cant_send_notice(host);
        if !notice.is_empty() {
            warnings.push(notice);
        }
        if !warnings.is_empty() {
            host.emit(
                "notify",
                &["Open Profile".to_owned(), warnings.join("\n\n")],
            );
        }
    }

    /// `_load_profile(fpath, report)`: opens a profile; false if it couldn't. With
    /// `report` false the reason is kept in `load_problem` for the caller to show.
    pub fn load_profile_file(
        &self,
        host: &mut dyn BackendHost,
        fpath: &str,
        report: bool,
    ) -> Result<bool, PyError> {
        gremlin_core::trace_response::timed("profile.load", || {
            self.load_profile_file_steps(host, fpath, report)
        })
    }

    /// Gripe 92: a profile that didn't load, as the window says it: a plain sentence. The
    /// exact cause (the parser's own words) goes to the log.
    fn plain_load_failure(host: &mut dyn BackendHost, fpath: &str, error: PyError) -> String {
        let exact = if error.message.is_empty() {
            error.class
        } else {
            error.message
        };
        host.log_system(
            "exception",
            &format!("Failed to load profile {fpath}: {exact}"),
        );
        gremlin_core::device_pack::xml_error::plain_read_reason(
            gremlin_core::device_pack::xml_error::FileKind::Profile,
            &exact,
        )
    }

    fn load_profile_file_steps(
        &self,
        host: &mut dyn BackendHost,
        fpath: &str,
        report: bool,
    ) -> Result<bool, PyError> {
        *self.load_problem.borrow_mut() = String::new();
        if !host.isfile(fpath) {
            *self.load_problem.borrow_mut() = "That file isn't there anymore.".to_owned();
            if report {
                host.display_error(
                    &format!("The program couldn't load the profile {fpath}, because the file doesn't exist."),
                    "",
                );
            }
            return Ok(false);
        }
        self.activate_gremlin(host, false)?;
        let previous = host.profile_path().unwrap_or_default();
        if let Err(error) = self.read_profile(host, fpath) {
            // Any failure (bad XML, content this version can't read, a missing plugin...):
            // say so, and put back what was open, read again from its file.
            let reason = Self::plain_load_failure(host, fpath, error);
            let mut reopened = false;
            if !previous.is_empty() && previous != fpath && host.isfile(&previous) {
                match self.read_profile(host, &previous) {
                    Ok(()) => reopened = true,
                    Err(_) => host
                        .log_system("exception", &format!("Failed to reopen profile {previous}")),
                }
            }
            if !reopened {
                self.new_profile(host)?;
            }
            *self.load_problem.borrow_mut() = reason.clone();
            if report {
                let tail = if reopened {
                    format!("The profile you had open ({previous}) is open again.")
                } else {
                    "A new, empty profile is open instead.".to_owned()
                };
                host.display_error(
                    &format!("The program couldn't load the profile {fpath}."),
                    &format!("{reason}\n\n{tail}"),
                );
            }
            return Ok(false);
        }
        Ok(true)
    }

    /// `newProfile()` (slot).
    pub fn new_profile(&self, host: &mut dyn BackendHost) -> Result<(), PyError> {
        self.activate_gremlin(host, false)?;
        // The open profile's edits were saved or discarded (or there were none): this
        // session's recovery copies go.
        host.recovery_forget_session();
        host.profile_open_new();
        host.profile_mark_clean();
        let offer = host.recovery_offer_for(None);
        self.set_recovery_offer(host, offer);
        host.emit("profileChanged", &[]);
        host.emit("windowTitleChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        Ok(())
    }

    /// `_opened_by_user(path)`: a profile opened after Save / Discard: the copies this
    /// session kept of the one before go, and this one's copy (a crash's) is offered.
    fn opened_by_user(&self, host: &mut dyn BackendHost, path: &str) {
        host.recovery_forget_session();
        let offer = gremlin_core::trace_response::timed("profile.recovery_check", || {
            host.recovery_offer_for(Some(path))
        });
        self.set_recovery_offer(host, offer);
    }

    /// `loadProfile(fpath)` (slot; the real one, not the auto-load seam).
    pub fn load_profile(&self, host: &mut dyn BackendHost, fpath: &str) -> Result<(), PyError> {
        let local = host.to_local_path(Some(fpath));
        if self.load_profile_file(host, &local, true)? {
            self.record_profile_use(host, &local);
            self.opened_by_user(host, &local);
        }
        host.emit("profileChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        Ok(())
    }

    /// `loadRecentProfile(fpath)` (slot): as `load_profile`, but one that doesn't open is
    /// reported through `recentProfileFailed` (GL-157, 04 Q15, S19).
    pub fn load_recent_profile(
        &self,
        host: &mut dyn BackendHost,
        fpath: &str,
    ) -> Result<(), PyError> {
        let local = host.to_local_path(Some(fpath));
        if self.load_profile_file(host, &local, false)? {
            self.record_profile_use(host, &local);
            self.opened_by_user(host, &local);
        } else {
            host.emit(
                "recentProfileFailed",
                &[local.clone(), self.load_problem.borrow().clone()],
            );
        }
        host.emit("profileChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        Ok(())
    }

    /// `openLastProfile(fpath)`: at start, open the profile used last; if it won't open,
    /// say why once (`lastProfileFailed`).
    pub fn open_last_profile(
        &self,
        host: &mut dyn BackendHost,
        fpath: &str,
    ) -> Result<(), PyError> {
        let local = host.to_local_path(Some(fpath));
        if self.load_profile_file(host, &local, false)? {
            self.record_profile_use(host, &local);
            // At start: this profile's copy, else an Untitled one (offered by newProfile
            // before it).
            let offer = host.recovery_offer_for(Some(&local));
            if offer.is_some() {
                self.set_recovery_offer(host, offer);
            }
        } else {
            host.emit(
                "lastProfileFailed",
                &[local.clone(), self.load_problem.borrow().clone()],
            );
        }
        host.emit("profileChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        Ok(())
    }

    /// `run_profile(fpath)`: open the profile at fpath, then Stop and Run it; false when it
    /// didn't open. Nothing stops before the new file is read (04 S38): over unsaved
    /// changes nothing is loaded and a notice says so; a file that is missing or can't be
    /// read shows its error and the current Run goes on.
    pub fn run_profile(&self, host: &mut dyn BackendHost, fpath: &str) -> Result<bool, PyError> {
        host.assert_main("Backend.run_profile");
        // A Run of a profile leaves no earlier load problem behind.
        *self.load_problem.borrow_mut() = String::new();
        let local = host.to_local_path(Some(fpath));
        if host.has_unsaved_changes() {
            host.emit(
                "notify",
                &[
                    "Load Profile Waited".to_owned(),
                    format!(
                        "{} was not loaded because the open profile has unsaved changes. \
                         Save or discard them first.",
                        path_name(&local)
                    ),
                ],
            );
            return Ok(false);
        }
        if !host.isfile(&local) {
            *self.load_problem.borrow_mut() = "That file isn't there anymore.".to_owned();
            host.display_error(
                &format!("The program couldn't load the profile {local}, because the file doesn't exist."),
                "",
            );
            return Ok(false);
        }
        // Read first: a failure leaves the open profile and its Run alone.
        if let Err(error) = self.read_pending(host, &local) {
            let reason = Self::plain_load_failure(host, &local, error);
            host.display_error(
                &format!("The program couldn't load the profile {local}."),
                &format!("{reason}\n\nThe profile you had open is still open."),
            );
            return Ok(false);
        }
        // Stop the open profile whole (its Screen Saver Mode, scripts, vJoy at rest and last
        // mode see it), and only then take the new one in.
        self.activate_gremlin(host, false)?;
        self.adopt_pending(host, &local);
        self.record_profile_use(host, &local);
        host.emit("profileChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        self.activate_gremlin(host, true)?;
        Ok(true)
    }

    /// `forgetProfile(fpath)`: takes a profile off the start-up and Recent lists.
    pub fn forget_profile(&self, host: &mut dyn BackendHost, fpath: &str) {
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
