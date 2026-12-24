// SPDX-License-Identifier: GPL-3.0-only

//! What the Backend calls out to ([`BackendHost`]) and the JavaScript functions the action list
//! and the open ids are called through ([`ActionJs`]).

use super::*;

/// Everything the Backend calls out to. Each method is one call the Backend makes; the host does it
/// (and the golden test's host logs it).
pub trait BackendHost: DeviceFacts {
    /// `threads.assert_main(what)`.
    fn assert_main(&mut self, what: &str);
    /// `hold_input_highlighting(holder)`.
    fn hold_highlight(&mut self, holder: &str);
    /// `release_input_highlighting(holder)`.
    fn release_highlight(&mut self, holder: &str);
    /// `suspend_input_highlighting()`.
    fn suspend_highlight(&mut self) -> bool;
    /// `code_runner.profile_snapshot(self.profile)`: a copy of the open profile to run.
    fn profile_snapshot(&mut self) -> Result<String, MainError>;
    /// `input_thread.is_running()`.
    fn input_is_running(&mut self) -> bool;
    /// `input_thread.is_inline()`.
    fn input_is_inline(&mut self) -> bool;
    /// `input_thread.call(fn, *args)`: queued (or run at once when the thread is inline).
    fn input_call(&mut self, command: &InputCommand) -> Result<(), MainError>;
    /// `fn(*args)` on this thread.
    fn run_direct(&mut self, command: &InputCommand) -> Result<(), MainError>;
    /// `self.runner.is_running()`.
    fn runner_is_running(&mut self) -> bool;
    /// A Backend or global signal: `emit(name, args)`, the args as the old program writes them.
    fn emit(&mut self, name: &str, args: &[String]);
    /// `self.config.value(section, group, name)`, the key written "section.group.name".
    fn config_value(&mut self, key: &str) -> Value;
    /// `self.config.set(section, group, name, value)`.
    fn config_set(&mut self, key: &str, value: &Value);
    /// `device_disable.devices_switching()`.
    fn devices_switching(&mut self) -> bool;
    /// `trace.screen_saver(text)`.
    fn trace_screen_saver(&mut self, text: &str);
    /// `util.same_path(a, b)`; `None` is an absent path.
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
    /// The open profile was read with replaced characters and not saved since: its Save asks
    /// first (04 S110).
    fn profile_characters_replaced(&mut self) -> bool;
    /// `self.profile.to_xml(path)`.
    fn profile_to_xml(&mut self, path: &str) -> Result<(), SaveIssue>;
    /// `self.profile.fpath = path`.
    fn set_profile_path(&mut self, path: &str);
    /// `recovery.saved(path)`.
    fn recovery_saved(&mut self, path: &str);
    /// `recovery.forget_session()`.
    fn recovery_forget_session(&mut self);
    /// `recovery.offer_for(path)`.
    fn recovery_offer_for(&mut self, path: Option<&str>) -> Option<Value>;
    /// `profile.Profile()` made to be read into (not the open one yet).
    fn profile_create_pending(&mut self);
    /// `new_profile.from_xml(Path(path))`; the pending profile has that path after it.
    fn profile_from_xml(&mut self, path: &str) -> Result<(), MainError>;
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
    fn cant_send_bindings(&mut self) -> Result<Vec<Value>, MainError>;
    /// `binding_edit.device_name(guid, loaded)`: a device's name even when unplugged.
    fn binding_device_name(&mut self, guid: &str) -> String;
    /// Whether the JavaScript function (`list` or `run`) is callable (`isCallable()`).
    fn js_callable(&mut self, which: &str) -> bool;
    /// `list_fn.call([])`.
    fn js_call_list(&mut self) -> JsResult;
    /// `run_fn.call([QJSValue(command_id), QJSValue(args)])`: `args` is the command's arguments
    /// as JSON text ("" for none).
    fn js_call_run(&mut self, command_id: &str, args: &str) -> JsResult;
}

/// The JavaScript functions the Qt object keeps that take the request as JSON text: the action
/// list's two (`qml/action_bridge.js` `apiActionList` / `apiActionRun`, 13 S118), which answer
/// JSON text, and the open ids' two (Main.qml `_apiOpenIdList` / `_apiOpenIdRun`, 13 S143),
/// which answer the list and whether the page shows.
pub trait ActionJs {
    /// Whether the function (`action_list`, `action_run`, `open_id_list` or `run_open_id`) is
    /// callable.
    fn callable(&mut self, which: &str) -> bool;
    /// Calls the function with the request's JSON text.
    fn call(&mut self, which: &str, request: &str) -> JsResult;
}
