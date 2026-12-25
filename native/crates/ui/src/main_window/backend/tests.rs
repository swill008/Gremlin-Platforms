// SPDX-License-Identifier: GPL-3.0-only

//! The rules against saved answers of the old `Backend` methods (golden.json, saved answers, kept
//! by hand; first recorded over a stand-in `self`): the op list and each op's environment are in
//! the file; the test replays them against a host that logs the same call texts, and compares the
//! whole log (every call out, in order), the result or the exception, and the Backend's state after
//! each op.

use super::*;
use crate::main_window::device::{DeviceFacts, DeviceInfo};
use crate::main_window::ui_state::Handle;
use serde_json::{json, Map};
use std::collections::BTreeMap;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json")
}

const STICK: &str = "11111111-2222-3333-4444-555555555555";

/// The old program's `json.dumps` (", " and ": " separators).
fn py_json(value: &Value) -> String {
    match value {
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(py_json).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", serde_json::to_string(k).unwrap(), py_json(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        other => serde_json::to_string(other).unwrap(),
    }
}

struct Host {
    env: Value,
    log: Vec<String>,
    config: BTreeMap<String, Value>,
    set_keys: Vec<String>,
    exe: String,
    /// The two JavaScript functions' specs, kept across ops (the model holds them).
    bridge: (Option<Value>, Option<Value>),
    /// The open profile's path, the pending one (read, not adopted yet), `sys.path`.
    path: Option<String>,
    pending: Option<String>,
    sys_path: Vec<String>,
    /// The events `should_process` was asked about, in order.
    asked: Vec<HighlightEvent>,
    /// The open profile's path at the moment of each Stop.
    path_at_stop: Vec<Option<String>>,
}

impl Host {
    fn flag(&self, key: &str) -> bool {
        self.env[key].as_bool().unwrap_or(false)
    }

    fn note(&mut self, text: String) {
        self.log.push(text);
    }

    fn spec(&self, which: &str) -> Value {
        let spec = if which == "list" {
            &self.bridge.0
        } else {
            &self.bridge.1
        };
        spec.clone().unwrap_or(Value::Null)
    }

    fn run_now(&mut self, command: &InputCommand) -> Result<(), MainError> {
        match command {
            InputCommand::Start { snapshot, mode } => {
                self.note(format!("start:{snapshot}:{mode}"));
                if self.flag("start_raises") {
                    return Err(MainError::Internal("start failed".to_owned()));
                }
            }
            InputCommand::Stop => {
                self.note("stop".to_owned());
                self.path_at_stop.push(self.path.clone());
                if self.flag("stop_raises") {
                    return Err(MainError::Internal("stop failed".to_owned()));
                }
            }
            InputCommand::SwitchMode(name) => self.note(format!("switch_mode:{name}")),
        }
        Ok(())
    }
}

impl DeviceFacts for Host {
    fn osc_label(&self, _t: InputType, _id: i64) -> Result<String, MainError> {
        unreachable!("the highlight uses linear_index only")
    }
    fn shown_name(&self, _guid: &str) -> Result<String, MainError> {
        unreachable!()
    }
    fn input_label(&self, _t: InputType, _id: &IdKey, _guid: &str) -> Result<String, MainError> {
        unreachable!()
    }
    fn device_info(&self, guid: &str) -> Result<DeviceInfo, MainError> {
        if guid_key(guid) == guid_key(STICK) {
            return Ok(DeviceInfo {
                axis_count: 3,
                button_count: 5,
                hat_count: 2,
                axis_indices: vec![1, 2, 4],
                ..Default::default()
            });
        }
        Err(MainError::BadValue("device not found".to_owned()))
    }
    fn load_mapping(&self, _guid: &str) -> Result<(), MainError> {
        unreachable!()
    }
}

impl BackendHost for Host {
    fn assert_main(&mut self, what: &str) {
        self.note(format!("assert_main:{what}"));
    }
    fn hold_highlight(&mut self, holder: &str) {
        self.note(format!("hold:{holder}"));
    }
    fn release_highlight(&mut self, holder: &str) {
        self.note(format!("release:{holder}"));
    }
    fn suspend_highlight(&mut self) -> bool {
        self.note("suspend_input_highlighting".to_owned());
        self.flag("suspend_highlight")
    }
    fn profile_snapshot(&mut self) -> Result<String, MainError> {
        self.note("profile_snapshot".to_owned());
        if self.flag("snapshot_raises") {
            return Err(MainError::Internal("snapshot failed".to_owned()));
        }
        Ok("SNAP".to_owned())
    }
    fn input_is_running(&mut self) -> bool {
        self.note("input_thread.is_running".to_owned());
        self.flag("thread_running")
    }
    fn input_is_inline(&mut self) -> bool {
        self.note("input_thread.is_inline".to_owned());
        self.flag("thread_inline")
    }
    fn input_call(&mut self, command: &InputCommand) -> Result<(), MainError> {
        let (name, args) = match command {
            InputCommand::Start { snapshot, mode } => ("start", format!("{snapshot},{mode}")),
            InputCommand::Stop => ("stop", String::new()),
            InputCommand::SwitchMode(name) => ("_switch_mode", name.clone()),
        };
        self.note(format!("call:{name}:{args}"));
        if self.flag("queue_full") {
            return Err(MainError::Refused(
                "The input thread's queue is full".to_owned(),
            ));
        }
        if self.flag("thread_inline") {
            return self.run_now(command);
        }
        Ok(())
    }
    fn run_direct(&mut self, command: &InputCommand) -> Result<(), MainError> {
        self.run_now(command)
    }
    fn runner_is_running(&mut self) -> bool {
        self.note("runner.is_running".to_owned());
        self.flag("runner_running")
    }
    fn emit(&mut self, name: &str, args: &[String]) {
        let text = if name == "notify" {
            format!("notify:{}:{}", args[0], args[1])
        } else if name == "setInputIndex" {
            format!("setInputIndex:{}", args[0])
        } else if name.starts_with("ui:") || name == "reloadCurrentInputItem" {
            name.to_owned()
        } else {
            let mut text = format!("emit:{name}");
            for arg in args {
                text.push(':');
                text.push_str(arg);
            }
            text
        };
        self.note(text);
    }
    fn config_value(&mut self, key: &str) -> Value {
        self.note(format!("config:{key}"));
        self.config.get(key).cloned().unwrap_or(Value::Null)
    }
    fn config_set(&mut self, key: &str, value: &Value) {
        self.note(format!("config_set:{key}:{}", py_json(value)));
        self.config.insert(key.to_owned(), value.clone());
        self.set_keys.push(key.to_owned());
    }
    fn devices_switching(&mut self) -> bool {
        self.note("devices_switching".to_owned());
        self.flag("devices_switching")
    }
    fn trace_screen_saver(&mut self, text: &str) {
        self.note(format!("trace.screen_saver:{text}"));
    }
    fn same_path(&mut self, a: Option<&str>, b: Option<&str>) -> bool {
        self.note(format!(
            "same_path:{}:{}",
            a.unwrap_or("None"),
            b.unwrap_or("None")
        ));
        match (a, b) {
            (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => {
                a.to_lowercase() == b.to_lowercase()
            }
            _ => false,
        }
    }
    fn executable(&self) -> String {
        self.exe.clone()
    }
    fn profile_regex(&mut self, path: &str) -> Option<String> {
        self.note(format!("get_profile_with_regex:{path}"));
        self.env["regex"][path].as_str().map(str::to_owned)
    }
    fn isfile(&mut self, path: &str) -> bool {
        self.note(format!("isfile:{path}"));
        self.env["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f.as_str() == Some(path))
    }
    fn mode_names(&mut self) -> Vec<String> {
        self.note("mode_names".to_owned());
        self.env["mode_names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_str().unwrap().to_owned())
            .collect()
    }
    fn profile_path(&self) -> Option<String> {
        // `str(PurePath(text))`: an empty text is ".".
        self.path.as_ref().map(|p| {
            if p.is_empty() {
                ".".to_owned()
            } else {
                p.clone()
            }
        })
    }
    fn profile_characters_replaced(&mut self) -> bool {
        self.flag("characters_replaced")
    }
    fn has_unsaved_changes(&mut self) -> bool {
        self.note("has_unsaved_changes".to_owned());
        self.flag("unsaved")
    }
    fn load_profile_slot(&mut self, path: &str) {
        self.note(format!("loadProfile:{path}"));
    }
    fn should_process(&mut self, event: &HighlightEvent) -> bool {
        self.asked.push(event.clone());
        self.note("should_process".to_owned());
        self.flag("should_process")
    }
    fn updated_recent_profiles(&mut self, recent: &[Value], path: &str, limit: i64) -> Vec<Value> {
        self.note(format!(
            "updated_recent_profiles:{}:{path}:{limit}",
            py_json(&Value::Array(recent.to_vec()))
        ));
        let mut out = vec![Value::String(path.to_owned())];
        out.extend(recent.iter().filter(|r| r.as_str() != Some(path)).cloned());
        out.truncate(limit as usize);
        out
    }
    fn to_local_path(&mut self, text: Option<&str>) -> String {
        self.note(format!("to_local_path:{}", text.unwrap_or("None")));
        match text {
            None | Some("") => ".".to_owned(),
            Some(t) => t.strip_prefix("file:///").unwrap_or(t).replace('/', "\\"),
        }
    }
    fn persist_log(&mut self, text: &str) {
        self.note(format!("persist_log:{text}"));
    }
    fn log_system(&mut self, level: &str, text: &str) {
        self.note(format!("system.{level}:{text}"));
    }
    fn display_error(&mut self, message: &str, details: &str) {
        self.note(format!("display_error:{message}:{details}"));
    }
    fn profile_to_xml(&mut self, path: &str) -> Result<(), SaveIssue> {
        self.note(format!("to_xml:{path}"));
        match self.env["to_xml"].as_str() {
            Some("incomplete") => Err(SaveIssue::Incomplete {
                message: format!(
                    "The profile was saved to {}, but this was not written: Device Library; \
                     OSC.xml. Its changes are kept; save again to try once more.",
                    path_name(path)
                ),
                failed: vec!["Device Library".to_owned(), "OSC.xml".to_owned()],
            }),
            Some("error") => Err(SaveIssue::Failed {
                class: "RuntimeError".to_owned(),
                text: "disk full.".to_owned(),
            }),
            Some("error_empty") => Err(SaveIssue::Failed {
                class: "RuntimeError".to_owned(),
                text: String::new(),
            }),
            Some("refused") => Err(SaveIssue::Failed {
                class: "PermissionError".to_owned(),
                text: "[WinError 5] Access is denied: 'C:\\p\\a.xml'".to_owned(),
            }),
            _ => Ok(()),
        }
    }
    fn set_profile_path(&mut self, path: &str) {
        self.note(format!("set_fpath:{path}"));
        self.path = Some(path.to_owned());
    }
    fn recovery_saved(&mut self, path: &str) {
        self.note(format!("recovery.saved:{path}"));
    }
    fn recovery_forget_session(&mut self) {
        self.note("recovery.forget_session".to_owned());
    }
    fn recovery_offer_for(&mut self, path: Option<&str>) -> Option<Value> {
        self.note(format!("recovery.offer_for:{}", path.unwrap_or("None")));
        Some(self.env["offer"].clone()).filter(|v| !v.is_null())
    }
    fn profile_create_pending(&mut self) {
        self.note("Profile()".to_owned());
        self.pending = None;
    }
    fn profile_from_xml(&mut self, path: &str) -> Result<(), MainError> {
        self.note(format!("from_xml:{path}"));
        let mode = match &self.env["from_xml"] {
            Value::Object(by_path) => by_path.get(path).and_then(Value::as_str).map(str::to_owned),
            other => other.as_str().map(str::to_owned),
        };
        match mode.as_deref() {
            Some("error") => return Err(MainError::BadValue("bad xml".to_owned())),
            Some("error_empty") => return Err(MainError::Internal("".to_owned())),
            _ => {}
        }
        self.pending = Some(path.to_owned());
        Ok(())
    }
    fn profile_adopt_pending(&mut self) {
        self.path = self.pending.take();
    }
    fn profile_open_new(&mut self) {
        self.note("Profile()".to_owned());
        self.path = None;
    }
    fn profile_mark_clean(&mut self) {
        self.note("mark_clean".to_owned());
    }
    fn profile_load_warnings(&mut self) -> Vec<String> {
        self.env["load_warnings"]
            .as_array()
            .map(|a| a.iter().map(|w| w.as_str().unwrap().to_owned()).collect())
            .unwrap_or_default()
    }
    fn sys_path_contains(&mut self, folder: &str) -> bool {
        self.sys_path.iter().any(|f| f == folder)
    }
    fn sys_path_insert(&mut self, folder: &str) {
        self.note(format!("sys.path.insert:0:{folder}"));
        self.sys_path.insert(0, folder.to_owned());
    }
    fn cant_send_bindings(&mut self) -> Result<Vec<Value>, MainError> {
        self.note("cant_send_bindings".to_owned());
        match &self.env["cant_send"] {
            Value::String(_) => Err(MainError::Internal("no list".to_owned())),
            Value::Array(items) => Ok(items.clone()),
            _ => Ok(Vec::new()),
        }
    }
    fn binding_device_name(&mut self, guid: &str) -> String {
        self.note(format!("binding_edit.device_name:{guid}"));
        format!("Name of {}", guid.chars().take(4).collect::<String>())
    }
    fn js_callable(&mut self, which: &str) -> bool {
        self.spec(which)["callable"].as_bool().unwrap_or(true)
    }
    fn js_call_list(&mut self) -> JsResult {
        self.note("js:list:".to_owned());
        let spec = self.spec("list");
        js_result(&spec)
    }
    fn js_call_run(&mut self, command_id: &str, args: &str) -> JsResult {
        // The goldens' line is the id alone; arguments follow after a space.
        let given = if args.is_empty() {
            String::new()
        } else {
            format!(" {args}")
        };
        self.note(format!("js:run:{command_id}{given}"));
        let spec = self.spec("run");
        js_result(&spec)
    }
}

fn js_result(spec: &Value) -> JsResult {
    JsResult {
        is_error: spec["error"].as_bool().unwrap_or(false),
        variant: spec.get("variant").cloned(),
        text: spec["text"].as_str().unwrap_or("").to_owned(),
        bool_value: spec["bool"].as_bool().unwrap_or(false),
    }
}

fn error_json(error: &MainError) -> Value {
    let mut out = Map::new();
    out.insert("error".to_owned(), json!(error.what()));
    out.insert("message".to_owned(), json!(error.detail()));
    if let Some(code) = error.code() {
        out.insert("code".to_owned(), json!(code));
    }
    Value::Object(out)
}

fn rows_json(rows: Vec<CommandRow>) -> Value {
    Value::Array(
        rows.into_iter()
            .map(|r| json!({ "id": r.id, "text": r.text, "group": r.group, "window": r.window }))
            .collect(),
    )
}

fn type_of(name: &str) -> InputType {
    match name {
        "axis" => InputType::JoystickAxis,
        "button" => InputType::JoystickButton,
        "hat" => InputType::JoystickHat,
        "key" => InputType::Keyboard,
        other => panic!("type {other}"),
    }
}

fn event_of(spec: &Value) -> HighlightEvent {
    let identifier = match &spec["identifier"] {
        Value::Array(a) => IdKey::Key(a[0].as_i64().unwrap(), a[1].as_bool().unwrap()),
        n => IdKey::Num(n.as_i64().unwrap()),
    };
    HighlightEvent {
        device_guid: spec["guid"].as_str().unwrap().to_owned(),
        event_type: type_of(spec["type"].as_str().unwrap()),
        identifier,
        synthetic: spec["synthetic"].as_bool().unwrap_or(false),
        // The golden's fake monitor ignores the value; each type's resting one.
        value: HighlightEvent::value_from_json(type_of(spec["type"].as_str().unwrap()), None),
    }
}

#[test]
fn backend_matches_python_op_by_op() {
    let golden = golden();
    let defaults = golden["defaults"].clone();
    let rules = BackendRules::new();
    let mut persistent: BTreeMap<String, Value> = defaults["config"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut bridge: (Option<Value>, Option<Value>) = (None, None);
    let mut kept = 0u64;
    let mut host = Host {
        env: Value::Null,
        log: Vec::new(),
        config: BTreeMap::new(),
        set_keys: Vec::new(),
        exe: golden["exe"].as_str().unwrap().to_owned(),
        bridge: (None, None),
        path: None,
        pending: None,
        sys_path: vec!["C:\\known".to_owned()],
        asked: Vec::new(),
        path_at_stop: Vec::new(),
    };
    for (n, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
        let name = step["op"].as_str().unwrap();
        let args = step["args"].as_array().unwrap();
        let at = format!("step {n} {name} {args:?} {}", step["env"]);
        // The op's environment: the defaults, then its own keys.
        let mut env = defaults.clone();
        let mut config = persistent.clone();
        for (key, value) in step["env"].as_object().unwrap() {
            match key.as_str() {
                "config" => {
                    for (k, v) in value.as_object().unwrap() {
                        config.insert(k.clone(), v.clone());
                    }
                }
                "wanted" => rules.set_wanted_active(value.as_bool().unwrap()),
                "profile_path" => {}
                _ => env[key] = value.clone(),
            }
        }
        if let Some(path) = step["env"].get("profile_path") {
            host.path = path.as_str().map(str::to_owned);
        }
        host.env = env;
        host.log.clear();
        host.config = config;
        host.set_keys.clear();
        host.bridge = bridge.clone();
        let mut result = Value::Null;
        let mut error: Option<MainError> = None;
        let keep = |r: Result<Value, MainError>,
                    result: &mut Value,
                    error: &mut Option<MainError>| match r {
            Ok(v) => *result = v,
            Err(e) => *error = Some(e),
        };
        match name {
            "activate" => {
                let r = rules.activate_gremlin(&mut host, args[0].as_bool().unwrap());
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "toggle" => {
                let r = rules.toggle_active_state(&mut host);
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "runStarted" => {
                rules.on_run_started(
                    &mut host,
                    args[0].as_bool().unwrap(),
                    args[1].as_str().unwrap(),
                );
            }
            "runStopped" => rules.on_run_stopped(&mut host),
            "deviceChange" => {
                let r = rules.device_change(&mut host, "");
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "setConfig" => {
                persistent.insert(args[0].as_str().unwrap().to_owned(), args[1].clone());
                host.config
                    .insert(args[0].as_str().unwrap().to_owned(), args[1].clone());
            }
            "modeChanged" => rules.on_mode_changed(&mut host, args[0].as_str()),
            "selectMode" => {
                let r = rules.select_mode(&mut host, args[0].as_str());
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "processChanged" => {
                let r = rules.active_process_changed(&mut host, args[0].as_str().unwrap());
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "highlight" => rules.highlight_input(&mut host, &event_of(&args[0])),
            "setRoom" => {
                rules.ui().set_current_room(args[0].as_str().unwrap());
                rules.flush_ui(&mut host);
            }
            "setTab" => {
                rules.ui().set_current_tab(args[0].as_str().unwrap());
                rules.flush_ui(&mut host);
            }
            "setDevice" => {
                let guid = args[0].as_str().unwrap();
                rules.ui().set_current_device(guid);
                kept += 1;
                let ident = InputIdentifier::new(
                    Some(guid),
                    Some(InputType::JoystickAxis),
                    Some(IdKey::Num(1)),
                );
                rules
                    .ui()
                    .set_current_input(Some((kept as Handle, ident)), 0);
                rules.flush_ui(&mut host);
            }
            "setBridge" => {
                bridge = (
                    (!args[0].is_null()).then(|| args[0].clone()),
                    (!args[1].is_null()).then(|| args[1].clone()),
                );
                host.bridge = bridge.clone();
                rules.set_command_bridge(bridge.0.is_some(), bridge.1.is_some());
            }
            "commandList" | "apiCommands" => {
                let r = rules.command_list(&mut host);
                keep(r.map(rows_json), &mut result, &mut error);
            }
            "runCommand" => {
                let r = rules.run_command_id(&mut host, args[0].as_str().unwrap(), "");
                keep(r.map(Value::Bool), &mut result, &mut error);
            }
            "apiRegister" => {
                for (call, summary) in BackendRules::api_calls() {
                    host.note(format!("register:{call}:True:{summary}"));
                }
            }
            "apiRun" => {
                let r = rules.api_command_run(&mut host, Some(&args[0]).filter(|a| !a.is_null()));
                keep(r.map(|ran| json!({ "ran": ran })), &mut result, &mut error);
            }
            "windowTitle" => result = json!(rules.window_title(&host)),
            "lastSaveProblem" => result = json!(rules.last_save_problem()),
            "saveProblem" => result = json!(rules.save_problem()),
            "setSave" => rules.set_save_texts(args[0].as_str().unwrap(), args[1].as_str().unwrap()),
            "profilePath" => result = json!(rules.profile_path(&host)),
            "isExpanded" => {
                let r =
                    rules.is_action_expanded(args[0].as_str().unwrap(), args[1].as_i64().unwrap());
                keep(r.map(Value::Bool), &mut result, &mut error);
            }
            "setExpanded" => {
                let truthy = py_truthy(&args[2]);
                let r = rules.set_is_action_expanded(
                    args[0].as_str().unwrap(),
                    args[1].as_i64().unwrap(),
                    truthy,
                );
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "recordUse" => rules.record_profile_use(&mut host, args[0].as_str().unwrap()),
            "save" => {
                let saved = rules.save_profile(&mut host, args[0].as_str());
                result = json!(saved);
            }
            "loadProfileReal" => {
                let r = rules.load_profile(&mut host, args[0].as_str().unwrap());
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "loadRecent" => {
                let r = rules.load_recent_profile(&mut host, args[0].as_str().unwrap());
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "newProfile" => {
                let r = rules.new_profile(&mut host);
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "openLast" => {
                let r = rules.open_last_profile(&mut host, args[0].as_str().unwrap());
                keep(r.map(|()| Value::Null), &mut result, &mut error);
            }
            "runProfile" => {
                let r = rules.run_profile(&mut host, args[0].as_str().unwrap());
                keep(r.map(Value::Bool), &mut result, &mut error);
            }
            "loadNotes" => {
                let list = |v: &Value| -> Vec<String> { texts(v) };
                let notes = BackendRules::load_notes(&list(&args[0]), &list(&args[1]));
                result = Value::Array(notes.into_iter().map(|(a, b)| json!([a, b])).collect());
            }
            "forget" => rules.forget_profile(&mut host, args[0].as_str().unwrap()),
            other => panic!("op {other}"),
        }
        assert_eq!(host.log, texts(&step["log"]), "{at}: calls out, in order");
        assert_eq!(result, step["result"], "{at}: result");
        match (&error, &step["error"]) {
            (None, Value::Null) => {}
            (Some(e), want) => assert_eq!(&error_json(e), want, "{at}: exception"),
            (None, want) => panic!("{at}: Python raised {want}"),
        }
        for key in &host.set_keys {
            persistent.insert(key.clone(), host.config[key].clone());
        }
        let state = &step["state"];
        assert_eq!(
            rules.starting(),
            state["starting"].as_bool().unwrap(),
            "{at}: starting"
        );
        assert_eq!(
            rules.wanted_active(),
            state["wanted_active"].as_bool().unwrap(),
            "{at}: wanted"
        );
        assert_eq!(
            rules.autoload_held().as_deref(),
            state["autoload_held"].as_str(),
            "{at}: held"
        );
        assert_eq!(
            json!(rules.autoload_missing()),
            state["autoload_missing"],
            "{at}: missing"
        );
        assert_eq!(
            rules.load_problem(),
            state["load_problem"].as_str().unwrap(),
            "{at}"
        );
        assert_eq!(
            rules.save_failure(),
            state["save_failure"].as_str().unwrap(),
            "{at}"
        );
        assert_eq!(
            rules.ui().current_mode(),
            state["ui_mode"].as_str().unwrap(),
            "{at}"
        );
        assert_eq!(
            rules.ui().current_device(),
            state["ui_device"].as_str().unwrap(),
            "{at}"
        );
        assert_eq!(
            rules.ui().current_room(),
            state["ui_room"].as_str().unwrap(),
            "{at}"
        );
        assert_eq!(
            rules.ui().current_tab(),
            state["ui_tab"].as_str().unwrap(),
            "{at}"
        );
        assert_eq!(
            Value::Object(
                persistent
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            ),
            state["config"],
            "{at}: config"
        );
        assert_eq!(
            bridge.0.is_some(),
            state["bridge"].as_bool().unwrap(),
            "{at}: bridge"
        );
    }
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_owned())
        .collect()
}

// ---- the contract the golden run cannot show (the old host's fake ignores the event) ----

fn plain_host() -> Host {
    Host {
        env: json!({"should_process": true}),
        log: Vec::new(),
        config: BTreeMap::from([("ui.general.input-highlighting".to_owned(), json!(true))]),
        set_keys: Vec::new(),
        exe: String::new(),
        bridge: (None, None),
        path: None,
        pending: None,
        sys_path: Vec::new(),
        asked: Vec::new(),
        path_at_stop: Vec::new(),
    }
}

/// `joystick_change_monitor.should_process(event)` is asked about the very event being
/// highlighted, with its value (an axis' position decides it).
#[test]
fn the_highlight_asks_should_process_about_its_event() {
    let rules = BackendRules::new();
    let mut host = plain_host();
    let event = HighlightEvent {
        device_guid: STICK.to_owned(),
        event_type: InputType::JoystickAxis,
        identifier: IdKey::Num(4),
        synthetic: false,
        value: InputValue::Axis(0.75),
    };
    rules.highlight_input(&mut host, &event);
    assert_eq!(host.asked, [event]);
}

/// The fifth argument of the `highlight_input` call carries the value: a number for an axis, a
/// boolean for a button, a hat's name; a missing one is the type's resting value.
#[test]
fn the_value_travels_as_the_fifth_argument() {
    for value in [
        InputValue::Axis(-0.5),
        InputValue::Button(true),
        InputValue::Hat(HatDirection::SouthWest),
    ] {
        let event_type = match value {
            InputValue::Axis(_) => InputType::JoystickAxis,
            InputValue::Button(_) => InputType::JoystickButton,
            InputValue::Hat(_) => InputType::JoystickHat,
        };
        let json = HighlightEvent::value_to_json(value);
        assert_eq!(
            HighlightEvent::value_from_json(event_type, Some(&json)),
            value
        );
    }
    assert_eq!(
        HighlightEvent::value_from_json(InputType::JoystickHat, None),
        InputValue::Hat(HatDirection::Center)
    );
}

/// `to_event` is the event the significance check reads: the device, type, identifier, value
/// and the synthetic flag.
#[test]
fn a_highlight_event_becomes_the_core_event() {
    let event = HighlightEvent {
        device_guid: STICK.to_owned(),
        event_type: InputType::JoystickAxis,
        identifier: IdKey::Num(2),
        synthetic: true,
        value: InputValue::Axis(0.4),
    }
    .to_event()
    .expect("event");
    assert_eq!(event.event_type, InputType::JoystickAxis);
    assert_eq!(event.identifier, InputId::Index(2));
    assert_eq!(event.value, InputValue::Axis(0.4));
    assert!(event.synthetic);
    assert!(HighlightEvent {
        device_guid: STICK.to_owned(),
        event_type: InputType::JoystickAxis,
        identifier: IdKey::Num(-1),
        synthetic: false,
        value: InputValue::Axis(0.0),
    }
    .to_event()
    .is_none());
}

/// `_follow_editor(old, new)`: the main window follows a renamed mode, a deleted one (to the
/// first mode), and ignores any other; no new name changes nothing.
#[test]
fn the_window_follows_the_editor_mode() {
    let rules = BackendRules::new();
    let mut host = plain_host();
    rules.ui().set_current_mode("Flight");
    rules.flush_ui(&mut host);
    host.log.clear();
    // Another mode was renamed: nothing.
    rules.follow_editor(&mut host, "Combat", "Battle");
    assert_eq!(rules.ui().current_mode(), "Flight");
    assert!(host.log.is_empty(), "{:?}", host.log);
    // The shown mode was deleted but there is no mode to go to: nothing.
    rules.follow_editor(&mut host, "Flight", "");
    assert_eq!(rules.ui().current_mode(), "Flight");
    // The shown mode was renamed: the window follows, and tells QML.
    rules.follow_editor(&mut host, "Flight", "Cruise");
    assert_eq!(rules.ui().current_mode(), "Cruise");
    assert_eq!(host.log, ["ui:modeChanged", "ui:inputChanged"]);
    // Deleted: the first mode.
    rules.follow_editor(&mut host, "Cruise", "Default");
    assert_eq!(rules.ui().current_mode(), "Default");
}

/// C cleanup (EDBACK gap): a mode picked in the main window tells the mode followers (the
/// program's `ModeShown` notice) when the window's own signals go out; a pick of the mode
/// already shown tells no one. Fails on the old code: there was no follower. (Counted per
/// thread: the tests of one batch share the follower list.)
#[test]
fn a_mode_pick_tells_the_mode_followers_when_the_signals_go_out() {
    use std::cell::Cell;
    use std::sync::Arc;
    thread_local! {
        static TOLD: Cell<usize> = const { Cell::new(0) };
    }
    crate::main_window::ui_state::follow_mode(Arc::new(|| TOLD.with(|n| n.set(n.get() + 1))));
    let rules = BackendRules::new();
    let mut host = plain_host();
    rules.ui().set_current_mode("Flight");
    assert_eq!(TOLD.with(Cell::get), 0, "the set alone tells no one");
    rules.flush_ui(&mut host);
    assert_eq!(TOLD.with(Cell::get), 1);
    rules.ui().set_current_mode("Flight");
    rules.flush_ui(&mut host);
    assert_eq!(
        TOLD.with(Cell::get),
        1,
        "the same mode again changes nothing"
    );
}

/// 01 S63 (F-UI17): `Backend.currentMode`, which the control API's `state.mode` reads, is the
/// Mode box's own mode (the UIState's), after a mode pick, a renamed mode and a deleted mode.
/// On the old code it was the Run port's copy, which kept the old mode ("Default") after a
/// profile load or a deleted mode while the box showed the new one.
#[test]
fn the_window_mode_is_the_mode_box() {
    let rules = BackendRules::new();
    let mut host = plain_host();
    rules.ui().set_current_mode("alpha");
    rules.flush_ui(&mut host);
    assert_eq!(rules.window_mode(), "alpha");
    rules.follow_editor(&mut host, "alpha", "Independant");
    assert_eq!(rules.window_mode(), "Independant");
    rules.on_mode_changed(&mut host, Some("beta"));
    assert_eq!(rules.window_mode(), "beta");
}

/// 01 S241: a server started in the running copy (13 S157) sends `propertyChanged`, so the
/// footer line and the menu tick read `qmlDebugOn` again. On the old code nothing sent it then
/// (`qml_debug_changed` did not exist: this does not compile there).
#[test]
fn an_in_place_qml_debug_start_sends_property_changed() {
    let rules = BackendRules::new();
    let mut host = plain_host();
    rules.qml_debug_changed(&mut host);
    assert_eq!(
        host.log,
        [
            "assert_main:Backend.qml_debug_changed",
            "emit:propertyChanged"
        ]
    );
}

// ---- Load Profile through the window (04 S38; gripes 1 and 24) ----

fn load_host(unsaved: bool, from_xml: Option<&str>) -> Host {
    let mut host = plain_host();
    host.env = json!({
        "unsaved": unsaved,
        "files": ["C:\\p\\a.xml"],
        "from_xml": from_xml,
        "thread_running": false,
        "thread_inline": false,
        "runner_running": true,
        "mode_names": ["Default"],
        "config": {},
        "regex": {},
    });
    host.path = Some("C:\\p\\open.xml".to_owned());
    host
}

/// 87: opening a profile that was repaired in several ways says it in ONE message. Old code
/// opened one box per warning.
#[test]
fn several_load_warnings_make_one_message_at_opening() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["load_warnings"] = json!(["Mode 'B' was moved.", "Startup Mode 'X' was reset."]);
    rules.read_profile(&mut host, "C:\\p\\a.xml").unwrap();
    let notices: Vec<&String> = host
        .log
        .iter()
        .filter(|l| l.starts_with("notify:"))
        .collect();
    assert_eq!(
        notices,
        ["notify:Open Profile:Mode 'B' was moved.\n\nStartup Mode 'X' was reset."]
    );
}

/// Repairs and bindings that can't be sent come in the same message: the window shows one notice,
/// and a second replaced the first.
#[test]
fn repairs_and_what_cannot_be_sent_make_one_message_at_opening() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["load_warnings"] = json!(["Mode 'B' was moved."]);
    host.env["cant_send"] = json!([{}]);
    rules.read_profile(&mut host, "C:\\p\\a.xml").unwrap();
    let notices: Vec<&String> = host
        .log
        .iter()
        .filter(|l| l.starts_with("notify:"))
        .collect();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(notices[0].starts_with("notify:Open Profile:Mode 'B' was moved.\n\n"));
    assert!(notices[0].contains("1 binding output not found"));
}

/// Over unsaved changes nothing is loaded and nothing stops: the notice shows. Fails on the old
/// code, which stopped the Run and replaced the profile without asking.
#[test]
fn load_profile_over_unsaved_changes_waits_and_stops_nothing() {
    let rules = BackendRules::new();
    let mut host = load_host(true, None);
    assert!(!rules.run_profile(&mut host, "C:\\p\\a.xml").unwrap());
    assert!(host
        .log
        .iter()
        .any(|l| l.starts_with("notify:Load Profile Waited:")));
    assert!(!host
        .log
        .iter()
        .any(|l| l == "stop" || l.starts_with("from_xml")));
    assert_eq!(host.path.as_deref(), Some("C:\\p\\open.xml"));
}

/// A file that can't be read: its error shows and the Run goes on (no stop, no restore). Fails
/// on the old code, which stopped the Run first.
#[test]
fn load_profile_of_an_unreadable_file_keeps_the_run_going() {
    let rules = BackendRules::new();
    let mut host = load_host(false, Some("error"));
    assert!(!rules.run_profile(&mut host, "C:\\p\\a.xml").unwrap());
    assert!(host.log.iter().any(
        |l| l.starts_with("display_error:The program couldn't load the profile C:\\p\\a.xml.")
    ));
    assert!(!host
        .log
        .iter()
        .any(|l| l == "stop" || l.starts_with("start:")));
    assert_eq!(host.path.as_deref(), Some("C:\\p\\open.xml"));
}

/// Gripe 92: the box says it in plain words; the parser's own words go to the log. Fails on the
/// old code, which showed the reason as the loader gave it and logged no reason.
#[test]
fn a_profile_that_did_not_load_is_said_plainly_and_the_cause_is_logged() {
    let rules = BackendRules::new();
    let mut host = load_host(false, Some("error"));
    assert!(!rules.run_profile(&mut host, "C:\\p\\a.xml").unwrap());
    assert!(host.log.iter().any(|l| l.starts_with(
        "display_error:The program couldn't load the profile C:\\p\\a.xml.:This file can't be read. Check that it's the right file and try again.\n\n"
    )));
    assert!(host
        .log
        .iter()
        .any(|l| l == "system.exception:Failed to load profile C:\\p\\a.xml: bad xml"));
}

/// Gripe 93: a profile that can't be written says which file and why, and the box reads that
/// sentence; the exact cause is in the log. Fails on the old code: the box said "Not written.
/// It is still only on this screen." and the log line had no reason.
#[test]
fn a_failed_profile_save_names_the_file_and_says_why() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["to_xml"] = json!("error");
    assert!(!rules.save_profile(&mut host, Some("C:\\p\\a.xml")));
    assert_eq!(
        rules.save_notice(),
        "a.xml wasn't saved: it couldn't be written. Your changes are still open."
    );
    assert!(host
        .log
        .iter()
        .any(|l| l == "system.exception:Failed to save profile C:\\p\\a.xml: disk full"));
    // Question 22 a: what last_save_problem says (the control API's answer) is plain words;
    // the exact text stays in the log. Fails on the old code: it said the exact text.
    let said = rules.last_save_problem();
    assert_eq!(
        said,
        "a.xml wasn't saved: it couldn't be written. Check the folder and try again."
    );
    assert!(!said.contains("disk full"), "{said}");
}

/// Question 22 a: a refused write (Windows' own "[WinError 5] Access is denied") reads in
/// plain words, never the old program's form. Fails on the old code: it said the exact text.
#[test]
fn a_refused_profile_save_says_it_in_plain_words() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["to_xml"] = json!("refused");
    assert!(!rules.save_profile(&mut host, Some("C:\\p\\a.xml")));
    let said = rules.last_save_problem();
    assert_eq!(
        said,
        "a.xml wasn't saved: access was refused, because it's read-only or the program isn't allowed to write there. Check the folder and try again."
    );
    for word in ["WinError", "Errno", "Permission denied", "Access is denied"] {
        assert!(!said.contains(word), "{said}");
    }
    assert!(host
        .log
        .iter()
        .any(|l| l.contains("[WinError 5] Access is denied")));
}

/// A file that reads: only then Stop, then Run.
#[test]
fn load_profile_stops_only_after_the_new_file_is_read() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    assert!(rules.run_profile(&mut host, "C:\\p\\a.xml").unwrap());
    let at = |what: &str| host.log.iter().position(|l| l.starts_with(what)).unwrap();
    assert!(at("from_xml") < at("stop"));
    assert!(at("stop") < at("start:"));
}

/// The Stop sees the old profile: the new one is taken in after it. Fails on the old code, which
/// adopted the new file before the Stop (Screen Saver Mode, scripts and the last mode of the
/// old profile then met the new one).
#[test]
fn load_profile_stops_the_old_profile_before_taking_the_new_one_in() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    assert!(rules.run_profile(&mut host, "C:\\p\\a.xml").unwrap());
    assert_eq!(host.path_at_stop, [Some("C:\\p\\open.xml".to_owned())]);
    assert_eq!(host.path.as_deref(), Some("C:\\p\\a.xml"));
}

// ---- auto-load: a profile that can't start says so once per program (gripe 22) ----

fn auto_load_host() -> Host {
    let mut host = load_host(false, None);
    host.env["regex"] =
        json!({"C:\\g\\one.exe": "C:\\p\\open.xml", "C:\\g\\two.exe": "C:\\p\\open.xml"});
    host.env["files"] = json!(["C:\\p\\open.xml"]);
    // The start fails: nothing runs after it.
    host.env["runner_running"] = json!(false);
    host.config.insert(
        "profile.automation.enable-auto-loading".to_owned(),
        json!(true),
    );
    host.exe = "C:\\gremlin.exe".to_owned();
    host
}

fn starts(host: &Host) -> usize {
    host.log.iter().filter(|l| l.starts_with("start:")).count()
}

/// Auto-load tries again at every switch to the program (the user may have fixed the script);
/// only the box is held back for the same error. Fails on the old code, which never tried the
/// same profile and program again.
#[test]
fn auto_load_tries_again_and_shows_the_same_error_once() {
    let rules = BackendRules::new();
    let mut host = auto_load_host();
    let one = "C:\\g\\one.exe";
    rules.active_process_changed(&mut host, one).unwrap();
    assert_eq!(starts(&host), 1);
    assert!(
        rules.on_run_started(&mut host, false, "boom"),
        "first failure: box"
    );
    rules.active_process_changed(&mut host, one).unwrap();
    assert_eq!(starts(&host), 2, "tried again");
    assert!(
        !rules.on_run_started(&mut host, false, "boom"),
        "same error: no second box"
    );
    rules.active_process_changed(&mut host, one).unwrap();
    assert!(
        rules.on_run_started(&mut host, false, "other"),
        "another error: box"
    );
    // Another program shows it again.
    rules
        .active_process_changed(&mut host, "C:\\g\\two.exe")
        .unwrap();
    assert!(
        rules.on_run_started(&mut host, false, "other"),
        "another program: box"
    );
    // The script is fixed: the next switch starts it, and a later failure shows the box.
    rules.active_process_changed(&mut host, one).unwrap();
    assert!(rules.on_run_started(&mut host, true, ""));
    rules.set_wanted_active(false);
    rules.active_process_changed(&mut host, one).unwrap();
    assert!(
        rules.on_run_started(&mut host, false, "other"),
        "after a success: box"
    );
}

/// A start by the user always shows the box, even right after the same auto-load failure.
#[test]
fn a_start_by_the_user_always_shows_the_error_box() {
    let rules = BackendRules::new();
    let mut host = auto_load_host();
    rules
        .active_process_changed(&mut host, "C:\\g\\one.exe")
        .unwrap();
    assert!(rules.on_run_started(&mut host, false, "boom"));
    rules.activate_gremlin(&mut host, true).unwrap();
    assert!(rules.on_run_started(&mut host, false, "boom"));
}

// ---- a device change that stops the Run names the device (06 S42; gripe 23) ----

fn disable_host() -> Host {
    let mut host = load_host(false, None);
    host.config.insert(
        "global.general.device-change-behavior".to_owned(),
        json!("Disable"),
    );
    host
}

/// Fails on the old code, which stopped silently (and whose `device_change` took no text).
#[test]
fn a_device_change_that_stops_the_run_says_which_device() {
    let rules = BackendRules::new();
    rules.set_wanted_active(true);
    let mut host = disable_host();
    rules
        .device_change(&mut host, "Stick One was unplugged.")
        .unwrap();
    assert!(host.log.iter().any(|l| l == "stop"));
    assert!(host
        .log
        .contains(&"notify:Profile Stopped:Profile stopped: Stick One was unplugged.".to_owned()));
}

/// No Run to stop, or Reload / Ignore: no notice.
#[test]
fn a_device_change_that_stops_nothing_stays_silent() {
    let rules = BackendRules::new();
    let mut host = disable_host();
    rules
        .device_change(&mut host, "Stick One was unplugged.")
        .unwrap();
    assert!(!host.log.iter().any(|l| l.starts_with("notify:")));
    rules.set_wanted_active(true);
    host.config.insert(
        "global.general.device-change-behavior".to_owned(),
        json!("Ignore"),
    );
    rules
        .device_change(&mut host, "Stick One was unplugged.")
        .unwrap();
    assert!(!host.log.iter().any(|l| l.starts_with("notify:")));
}

// ---- the one action list (13 S118-S123) -------------------------------------------------

/// The action list's JavaScript functions: callable or not, the requests they were given and
/// the answer (JSON text) each gives.
#[derive(Default)]
struct FakeActions {
    callable: bool,
    answer: String,
    thrown: bool,
    requests: Vec<(String, Value)>,
}

impl ActionJs for FakeActions {
    fn callable(&mut self, _which: &str) -> bool {
        self.callable
    }
    fn call(&mut self, which: &str, request: &str) -> JsResult {
        self.requests
            .push((which.to_owned(), serde_json::from_str(request).unwrap()));
        JsResult {
            is_error: self.thrown,
            variant: Some(Value::String(self.answer.clone())),
            text: self.answer.clone(),
            bool_value: false,
        }
    }
}

fn actions_answering(answer: Value) -> (BackendRules, FakeActions) {
    let rules = BackendRules::new();
    rules.set_action_bridge(true, true);
    let js = FakeActions {
        callable: true,
        answer: answer.to_string(),
        ..FakeActions::default()
    };
    (rules, js)
}

fn code_of(e: &MainError) -> &str {
    e.code().unwrap_or("")
}

/// Before Main.qml hands the bridge over, both calls answer not_ready. Old code: no action
/// list at all (`api_action_list` didn't exist; the calls were unknown).
#[test]
fn the_action_calls_are_not_ready_before_the_bridge() {
    let rules = BackendRules::new();
    let mut host = plain_host();
    let mut js = FakeActions {
        callable: true,
        ..FakeActions::default()
    };
    let e = rules
        .api_action_list(
            &mut host,
            &mut js,
            Some(&json!({"window": "Device Library"})),
        )
        .unwrap_err();
    assert_eq!(code_of(&e), "not_ready");
    rules.set_action_bridge(true, true);
    js.callable = false;
    let e = rules
        .api_action_run(
            &mut host,
            &mut js,
            Some(&json!({"window": "Device Library", "action": "library.delete"})),
        )
        .unwrap_err();
    assert_eq!(code_of(&e), "not_ready");
    assert!(js.requests.is_empty());
}

/// action.list hands the window and page to the QML side and answers its records. Old code:
/// no such call.
#[test]
fn action_list_forwards_the_window_and_page() {
    let records = json!({"window": "Gremlin", "key": "main", "actions": [
        {"id": "file.save", "text": "Save", "window": "main", "args": [], "enabled": false,
         "reason": "Open a profile first.", "destructive": false, "undoable": false}]});
    let (rules, mut js) = actions_answering(records.clone());
    let mut host = plain_host();
    let got = rules
        .api_action_list(
            &mut host,
            &mut js,
            Some(&json!({"window": " Gremlin ", "page": "home"})),
        )
        .unwrap();
    assert_eq!(got, records);
    assert_eq!(
        js.requests,
        vec![(
            "action_list".to_owned(),
            json!({"window": "Gremlin", "page": "home"})
        )]
    );
    // A disabled action carries its reason (S121).
    assert_eq!(got["actions"][0]["reason"], "Open a profile first.");
    assert!(host
        .log
        .iter()
        .any(|l| l == "assert_main:Backend.api_action_list"));
}

/// The QML side's {error, code} becomes that call error: an unknown id is not_found with
/// its sentence (S118). Old code: no such call.
#[test]
fn an_unknown_action_is_not_found() {
    let (rules, mut js) = actions_answering(json!({
        "error": "No action called 'library.nope' in Device Library.", "code": "not_found"}));
    let mut host = plain_host();
    let e = rules
        .api_action_run(
            &mut host,
            &mut js,
            Some(&json!({"window": "Device Library", "action": "library.nope"})),
        )
        .unwrap_err();
    assert_eq!(code_of(&e), "not_found");
    assert_eq!(
        e.detail(),
        "No action called 'library.nope' in Device Library."
    );
}

/// Arguments are checked before anything runs (S122): missing window or action, args that
/// aren't an object, confirm that isn't true or false are bad_args and reach no QML. Old
/// code: no such call.
#[test]
fn action_run_checks_its_arguments_first() {
    let (rules, mut js) = actions_answering(json!({"ran": true}));
    let mut host = plain_host();
    for bad in [
        json!({"window": "Device Library"}),
        json!({"action": "library.delete"}),
        json!({"window": "Device Library", "action": "library.delete", "args": [1]}),
        json!({"window": "Device Library", "action": "library.delete", "confirm": "yes"}),
        json!({"window": 3, "action": "library.delete"}),
    ] {
        let e = rules
            .api_action_run(&mut host, &mut js, Some(&bad))
            .unwrap_err();
        assert_eq!(code_of(&e), "bad_args", "{bad}");
    }
    assert!(js.requests.is_empty());
    // The QML side's own args check (a value not in choices) comes back as bad_args too.
    let (rules, mut js) = actions_answering(json!({
        "error": "'mode' must be one of: a, b.", "code": "bad_args"}));
    let e = rules
        .api_action_run(
            &mut host,
            &mut js,
            Some(&json!({"window": "W", "action": "w.set", "args": {"mode": "c"}})),
        )
        .unwrap_err();
    assert_eq!(code_of(&e), "bad_args");
}

/// A disabled action answers ran false with its reason; confirm and args reach the QML side
/// as given; a question it answered comes back (S121, S123). Old code: no such call.
#[test]
fn action_run_answers_disabled_and_confirmed() {
    let (rules, mut js) =
        actions_answering(json!({"ran": false, "reason": "Select a device first."}));
    let mut host = plain_host();
    let got = rules
        .api_action_run(
            &mut host,
            &mut js,
            Some(&json!({"window": "Device Library", "action": "library.delete"})),
        )
        .unwrap();
    assert_eq!(
        got,
        json!({"ran": false, "reason": "Select a device first."})
    );
    assert_eq!(
        js.requests[0].1,
        json!({"window": "Device Library", "action": "library.delete", "args": {}, "confirm": false})
    );

    let (rules, mut js) = actions_answering(json!({"ran": true, "answered": "Delete EVO R?"}));
    let got = rules
        .api_action_run(
            &mut host,
            &mut js,
            Some(
                &json!({"window": "Device Library", "action": "library.delete",
                         "args": {"row": "EVO R"}, "confirm": true}),
            ),
        )
        .unwrap();
    assert_eq!(got["answered"], "Delete EVO R?");
    assert_eq!(js.requests[0].1["confirm"], true);
    assert_eq!(js.requests[0].1["args"], json!({"row": "EVO R"}));
}

/// A thrown JavaScript error or an answer that isn't JSON is failed, never a silent success.
/// Old code: no such call.
#[test]
fn a_broken_action_answer_is_failed() {
    let (rules, mut js) = actions_answering(json!({"ran": true}));
    js.thrown = true;
    js.answer = "TypeError: x is undefined".to_owned();
    let mut host = plain_host();
    let args = json!({"window": "W", "action": "w.go"});
    let e = rules
        .api_action_run(&mut host, &mut js, Some(&args))
        .unwrap_err();
    assert_eq!(code_of(&e), "failed");
    js.thrown = false;
    js.answer = "not json".to_owned();
    let e = rules
        .api_action_run(&mut host, &mut js, Some(&args))
        .unwrap_err();
    assert_eq!(code_of(&e), "failed");
    js.answer = json!({"result": 1}).to_string();
    let e = rules
        .api_action_run(&mut host, &mut js, Some(&args))
        .unwrap_err();
    assert_eq!(code_of(&e), "failed");
}

// ---- a quick Stop, Run, Stop shows only the last answer (06 THR-QUICK-STOP) ----

fn activity_emits(host: &Host) -> usize {
    host.log
        .iter()
        .filter(|l| *l == "emit:activityChanged")
        .count()
}

/// Stop, Run, Stop pressed quickly while the input thread runs: the first two answers are
/// stale and leave the status alone; only the last Stop's answer shows. The Run's answer
/// still says it was handled (the control API waits on it). Fails on the old code: the
/// Run's answer emitted `activityChanged` while the later Stop was still queued, so the
/// status flickered to running.
#[test]
fn a_quick_stop_run_stop_shows_only_the_last_answer() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["thread_running"] = json!(true);
    rules.set_wanted_active(true);
    rules.activate_gremlin(&mut host, false).unwrap();
    rules.activate_gremlin(&mut host, true).unwrap();
    rules.activate_gremlin(&mut host, false).unwrap();
    assert!(!rules.starting() && !rules.wanted_active());

    host.log.clear();
    rules.on_run_stopped(&mut host);
    assert_eq!(
        activity_emits(&host),
        0,
        "first Stop's answer: {:?}",
        host.log
    );
    host.log.clear();
    rules.on_run_started(&mut host, true, "");
    assert_eq!(activity_emits(&host), 0, "the Run's answer: {:?}", host.log);
    assert!(host
        .log
        .iter()
        .any(|l| l.starts_with("emit:runStartHandled")));
    assert!(!rules.wanted_active(), "the later Stop stays wanted");
    host.log.clear();
    host.env["runner_running"] = json!(false);
    rules.on_run_stopped(&mut host);
    assert_eq!(
        activity_emits(&host),
        1,
        "last Stop's answer: {:?}",
        host.log
    );
    assert!(!rules.starting() && !rules.wanted_active());
}

/// After a stale answer the count is back to nothing queued: the next single Run shows its
/// answer. Passes on the old code too: it pins that the count of queued answers drains.
#[test]
fn after_the_queued_answers_a_single_run_shows_its_answer() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["thread_running"] = json!(true);
    rules.activate_gremlin(&mut host, true).unwrap();
    rules.activate_gremlin(&mut host, false).unwrap();
    rules.on_run_started(&mut host, true, "");
    rules.on_run_stopped(&mut host);
    rules.activate_gremlin(&mut host, true).unwrap();
    host.log.clear();
    rules.on_run_started(&mut host, true, "");
    assert_eq!(activity_emits(&host), 1, "{:?}", host.log);
    assert!(!rules.starting());
}

// ---- the start's recovery dialog: copies kept aside (04 S94; W3's R2) ----

/// R2 (W3's `take_set_aside`, the lead's calls on DISPLAY questions 3 and 4): what a check says
/// of copies kept aside joins the offer still waiting, so at start the last profile's unreadable
/// copy doesn't push the Untitled offer out, and a check with nothing to offer keeps the
/// sentences until the dialog takes them, once. FAILS on ea1c74c7f: each check replaced the
/// offer waiting (the Untitled offer was lost, and a later check with none dropped the sentence).
#[test]
fn copies_kept_aside_join_the_offer_waiting_and_are_taken_once() {
    let rules = BackendRules::new();
    let mut host = plain_host();
    let untitled = json!({"path": "", "name": "Untitled", "savedAt": "2026-12-24T07:00:00"});
    let first = "A recovery copy couldn't be read and was kept as C:\\r\\a (couldn't be read 2026-12-24 070000).json.";
    let second = "A recovery copy was kept as C:\\r\\b (kept 2026-12-24 070100).json.";
    rules.set_recovery_offer(&mut host, Some(untitled.clone()));
    rules.set_recovery_offer(&mut host, Some(json!({"setAside": [first]})));
    let mut want = untitled.clone();
    want["setAside"] = json!([first]);
    assert_eq!(rules.take_recovery_offer(), Some(want));
    assert_eq!(rules.take_recovery_offer(), None, "taken once");

    rules.set_recovery_offer(&mut host, Some(json!({"setAside": [first]})));
    rules.set_recovery_offer(&mut host, None);
    rules.set_recovery_offer(&mut host, Some(json!({"setAside": [second]})));
    assert_eq!(
        rules.take_recovery_offer(),
        Some(json!({"setAside": [first, second]}))
    );
    // An offer of its own replaces the one waiting, as before, and keeps the sentences.
    rules.set_recovery_offer(&mut host, Some(json!({"setAside": [first]})));
    rules.set_recovery_offer(&mut host, Some(untitled.clone()));
    let mut want = untitled.clone();
    want["setAside"] = json!([first]);
    assert_eq!(rules.take_recovery_offer(), Some(want));
}

mod api_save_backend;
mod commands_run;
mod run_queue;

/// 04 S110: the one save every path comes through writes a profile read with replaced characters
/// only once confirmed: the plain save says the question and writes nothing; the confirmed one
/// writes. Fails on the old code: the plain save wrote it (and there was no confirmed save).
#[test]
fn a_profile_read_with_replaced_characters_is_saved_only_when_confirmed() {
    let rules = BackendRules::new();
    let mut host = plain_host();
    host.env = json!({"characters_replaced": true, "files": ["a.xml"]});
    host.path = Some("a.xml".to_owned());
    assert!(!rules.save_profile(&mut host, Some("a.xml")));
    assert_eq!(
        rules.last_save_problem(),
        "This file had characters that couldn't be read; saving replaces them with a placeholder. Save anyway?"
    );
    assert!(
        !host.log.iter().any(|l| l.starts_with("to_xml:")),
        "{:?}",
        host.log
    );
    assert!(rules.save_profile_confirmed(&mut host, Some("a.xml")));
    assert!(host.log.iter().any(|l| l == "to_xml:a.xml"));
}
