// SPDX-License-Identifier: GPL-3.0-only

//! The control API's plugin calls (13; 15 S5, S7, S33, S37; control API batch 1, C3):
//! `plugins.list`, `plugins.enable`, `plugins.disable`, `plugins.call`, `plugins.notices`,
//! `plugins.dismiss`, `plugins.snapshots` and `plugins.events`.
//!
//! They go through the same port the Plugins window uses ([`gremlin_ui::plugins_port`]), so the
//! rules are the window's: turning a plugin on records its DLL's hash and asks again when the
//! DLL changed (here the question is `confirm: true`, because the DLL is native code); a call
//! goes through the plugin's own thread and its manifest time limit. `plugins.call` reaches
//! enabled plugins only and never applies a reply that is a file plan (`files`): the plan is
//! returned and the plugin window's own confirmation stays the only way to write files.
//! The program's own methods (`start`, `stop`, `tick`, `files_changed`, `event`) are refused
//! (M5). The wait for a reply is on the program clock; a call given up before the plugin took
//! it is dropped from its queue, never run later.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{self, Clock};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use gremlin_core::plugins::Request;
use gremlin_core::sync::{lock, Event};
use gremlin_ui::plugins_port::{self, Answer, PluginNotice, PluginRow};
use serde_json::{json, Map, Value};

use crate::plugin_host::call_log;

/// The plugin `plugins.snapshots` asks when none is named: the Elite Dangerous plugin
/// (`plugin_elite::PLUGIN_ID`), whose `snapshots` method lists its keybind snapshots (15 S33).
const SNAPSHOT_PLUGIN: &str = "elite-dangerous";
/// A manifest's time limit is at most 30 s (`MAX_TIMEOUT_MS`); the worker always answers by
/// then (the reply or the timeout reply), so this wait is only a last bound.
const REPLY_WAIT: Duration = Duration::from_secs(35);
/// The call's own limit (the reply wait plus the queue).
const CALL_LIMIT: Duration = Duration::from_secs(40);
/// How many events `plugins.events` answers by default and at most.
const EVENTS_DEFAULT: i64 = 20;
const EVENTS_MAX: i64 = 100;

/// The request ids the API's calls use (apart from the window's and the host's own).
fn next_request_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(2_000_000_000);
    NEXT.fetch_add(1, Ordering::SeqCst)
}

/// What the calls need of the plugin host (the program: the installed port; tests: a fake).
pub(crate) trait Plugins: Send + Sync {
    fn rows(&self) -> Result<Vec<PluginRow>, CallError>;
    /// `{name, maker, version, dllPath}`.
    fn turn_on_question(&self, id: &str) -> Value;
    /// The host's turn-on (hash recorded, History, thread started): Ok(text) or Err(text).
    fn turn_on(&self, id: &str) -> Result<String, String>;
    fn turn_off(&self, id: &str);
    fn call(&self, id: &str, request_id: u64, method: &str, args_json: &str, answer: Answer);
    /// A call nobody waits for any more is dropped if the plugin hasn't taken it yet.
    fn cancel(&self, id: &str, request_id: u64);
    /// The clock the wait for a reply runs on (the program's).
    fn clock(&self) -> Arc<dyn Clock>;
    fn notices(&self) -> Vec<PluginNotice>;
    fn dismiss(&self, id: u64);
    fn events(&self, plugin: Option<&str>, limit: usize) -> Vec<Value>;
}

/// The program's plugin host through the installed port.
struct Live;

fn installed() -> Result<Arc<dyn plugins_port::PluginsPort>, CallError> {
    plugins_port::port()
        .ok_or_else(|| CallError::new("The plugins are not available yet.", Code::NotReady))
}

impl Plugins for Live {
    fn rows(&self) -> Result<Vec<PluginRow>, CallError> {
        Ok(installed()?.rows())
    }
    fn turn_on_question(&self, id: &str) -> Value {
        installed()
            .ok()
            .and_then(|p| serde_json::from_str(&p.turn_on_question(id)).ok())
            .unwrap_or_else(|| json!({}))
    }
    fn turn_on(&self, id: &str) -> Result<String, String> {
        let port = installed().map_err(|e| e.text)?;
        let answer: Value = serde_json::from_str(&port.turn_on(id)).unwrap_or_default();
        let text = answer["text"].as_str().unwrap_or_default().to_owned();
        if answer["ok"] == true {
            Ok(text)
        } else {
            Err(text)
        }
    }
    fn turn_off(&self, id: &str) {
        if let Ok(port) = installed() {
            port.turn_off(id);
        }
    }
    fn call(&self, id: &str, request_id: u64, method: &str, args_json: &str, answer: Answer) {
        match installed() {
            Ok(port) => port.call(id, request_id, method, args_json, answer),
            Err(e) => answer(
                json!({"id": request_id, "ok": false,
                       "error": {"code": "off", "text": e.text}})
                .to_string(),
            ),
        }
    }
    fn cancel(&self, id: &str, request_id: u64) {
        if let Ok(port) = installed() {
            port.cancel_call(id, request_id);
        }
    }
    fn clock(&self) -> Arc<dyn Clock> {
        clock::program()
    }
    fn notices(&self) -> Vec<PluginNotice> {
        installed().map(|p| p.notices()).unwrap_or_default()
    }
    fn dismiss(&self, id: u64) {
        if let Ok(port) = installed() {
            port.dismiss_notice(id);
        }
    }
    fn events(&self, plugin: Option<&str>, limit: usize) -> Vec<Value> {
        call_log::recent(plugin, limit)
            .iter()
            .map(call_log::Entry::to_json)
            .collect()
    }
}

fn plugin_arg(help: &str) -> Arg {
    Arg::new(ArgType::Str).required().help(help)
}

fn bad(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().filter(|l| !l.trim().is_empty()).collect()
}

fn row_json(row: &PluginRow) -> Value {
    json!({
        "id": row.id, "name": row.name, "version": row.version, "maker": row.maker,
        "description": row.description, "state": row.state, "note": row.note,
        "shipped": row.shipped, "sha256": row.sha256,
        "can": lines(&row.can), "reads": lines(&row.reads), "writes": lines(&row.writes),
    })
}

fn find_row(plugins: &dyn Plugins, id: &str) -> Result<PluginRow, CallError> {
    plugins
        .rows()?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| {
            CallError::new(
                format!("No plugin '{id}' (plugins.list lists them)."),
                Code::NotFound,
            )
        })
}

fn text_of(args: &Map<String, Value>, key: &str) -> String {
    args.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn state_of(plugins: &dyn Plugins, id: &str) -> String {
    find_row(plugins, id).map(|r| r.state).unwrap_or_default()
}

fn list(plugins: &dyn Plugins) -> Result<Value, CallError> {
    let rows: Vec<Value> = plugins.rows()?.iter().map(row_json).collect();
    Ok(json!({"plugins": rows}))
}

/// `plugins.enable`: the window's turn-on (15 S5). Native code loads, so it needs
/// `confirm: true`; a plugin that is on already answers at once.
fn enable(plugins: &dyn Plugins, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_of(args, "plugin");
    let row = find_row(plugins, &id)?;
    if row.state == "on" {
        return Ok(json!({"plugin": id, "state": "on", "text": format!("{} is on.", row.name)}));
    }
    if args.get("confirm") != Some(&Value::Bool(true)) {
        let q = plugins.turn_on_question(&id);
        return Err(CallError::new(
            format!(
                "Turning on {} {} by {} loads its program file {} into Gremlin. Pass \
                 confirm: true to turn it on (the Plugins window asks the same).",
                q["name"].as_str().unwrap_or(&row.name),
                q["version"].as_str().unwrap_or(&row.version),
                q["maker"].as_str().unwrap_or(&row.maker),
                q["dllPath"].as_str().unwrap_or_default(),
            ),
            Code::Refused,
        ));
    }
    match plugins.turn_on(&id) {
        Ok(text) => Ok(json!({"plugin": id, "state": state_of(plugins, &id), "text": text})),
        Err(text) => Err(CallError::failed(text)),
    }
}

fn disable(plugins: &dyn Plugins, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_of(args, "plugin");
    let row = find_row(plugins, &id)?;
    if row.state != "off" {
        plugins.turn_off(&id);
    }
    Ok(json!({"plugin": id, "state": state_of(plugins, &id), "name": row.name}))
}

/// A plugin's reply as the call answers it: the result (a file plan marked, never applied) or
/// an error with the plugin's own code in its text.
pub(crate) fn reply_result(plugin: &str, method: &str, reply: &str) -> Result<Value, CallError> {
    let reply: Value = serde_json::from_str(reply)
        .map_err(|e| CallError::failed(format!("The plugin's reply could not be read: {e}")))?;
    if reply["ok"] == true {
        let result = reply["result"].clone();
        let plan = result.get("files").is_some_and(Value::is_array);
        return Ok(json!({
            "plugin": plugin, "method": method, "result": result,
            "filePlan": plan, "applied": false,
        }));
    }
    let code = reply["error"]["code"].as_str().unwrap_or("failed");
    let text = reply["error"]["text"]
        .as_str()
        .unwrap_or("The plugin could not do this.");
    let api_code = match code {
        "timeout" => Code::Timeout,
        "off" | "not_answering" => Code::NotReady,
        _ => Code::Failed,
    };
    Err(CallError::new(format!("{code}: {text}"), api_code))
}

/// One call to an enabled plugin, through its thread and time limit.
fn call_plugin(
    plugins: &dyn Plugins,
    id: &str,
    method: &str,
    args: &Value,
) -> Result<Value, CallError> {
    if !Request::valid_method(method) {
        return Err(bad(format!("\"{method}\" is not a method name.")));
    }
    if Request::is_program_method(method) {
        return Err(CallError::new(
            format!("\"{method}\" is the program's own call to the plugin; it can't be sent."),
            Code::Refused,
        ));
    }
    let row = find_row(plugins, id)?;
    if row.state != "on" {
        return Err(CallError::new(
            format!(
                "{} is {}; enable it first (plugins.enable).",
                row.name, row.state
            ),
            Code::NotReady,
        ));
    }
    let request_id = next_request_id();
    let reply: Arc<Mutex<Option<String>>> = Arc::default();
    let came = Arc::new(Event::new());
    let (slot, told) = (Arc::clone(&reply), Arc::clone(&came));
    plugins.call(
        id,
        request_id,
        method,
        &args.to_string(),
        Box::new(move |text| {
            *lock(&slot) = Some(text);
            told.set();
        }),
    );
    plugins.clock().wait_timeout(&came, REPLY_WAIT);
    let answered = lock(&reply).take();
    match answered {
        Some(text) => reply_result(id, method, &text),
        None => {
            // Not taken yet: dropped, so it never runs after the caller gave up.
            plugins.cancel(id, request_id);
            Err(CallError::new(
                format!("{} did not answer {method}.", row.name),
                Code::Timeout,
            ))
        }
    }
}

fn call(plugins: &dyn Plugins, args: &Map<String, Value>) -> Result<Value, CallError> {
    let method = text_of(args, "method");
    let call_args = match args.get("args") {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(_) => return Err(bad("args is an object.")),
    };
    call_plugin(plugins, &text_of(args, "plugin"), &method, &call_args)
}

fn notices(plugins: &dyn Plugins, args: &Map<String, Value>) -> Value {
    let only = args.get("plugin").and_then(Value::as_str);
    let rows: Vec<Value> = plugins
        .notices()
        .iter()
        .filter(|n| only.is_none_or(|id| n.plugin_id == id))
        .map(|n| {
            json!({"id": n.id, "plugin": n.plugin_id, "pluginName": n.plugin_name,
                   "level": n.level, "text": n.text})
        })
        .collect();
    json!({"notices": rows})
}

fn dismiss(plugins: &dyn Plugins, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = args.get("id").and_then(Value::as_u64).unwrap_or_default();
    if !plugins.notices().iter().any(|n| n.id == id) {
        return Err(CallError::new(
            format!("No notice {id} (plugins.notices lists them)."),
            Code::NotFound,
        ));
    }
    plugins.dismiss(id);
    Ok(json!({"dismissed": id}))
}

fn snapshots(plugins: &dyn Plugins, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = args
        .get("plugin")
        .and_then(Value::as_str)
        .unwrap_or(SNAPSHOT_PLUGIN);
    call_plugin(plugins, id, "snapshots", &json!({}))
}

fn events(plugins: &dyn Plugins, args: &Map<String, Value>) -> Result<Value, CallError> {
    let plugin = args.get("plugin").and_then(Value::as_str);
    if let Some(id) = plugin {
        find_row(plugins, id)?;
    }
    let limit = args
        .get("limit")
        .and_then(Value::as_i64)
        .unwrap_or(EVENTS_DEFAULT)
        .clamp(1, EVENTS_MAX);
    let rows = plugins.events(plugin, usize::try_from(limit).unwrap_or(1));
    Ok(json!({"events": rows}))
}

/// Registers the plugin calls over the program's plugin host (installed before the call
/// runs, not before it registers).
pub(crate) fn register(api: &ControlApi) {
    register_over(api, Arc::new(Live));
}

/// One call's work over a plugin host.
type PluginWork = fn(&dyn Plugins, &Map<String, Value>) -> Result<Value, CallError>;

/// The same over any host (the tests').
pub(crate) fn register_over(api: &ControlApi, plugins: Arc<dyn Plugins>) {
    let add = |name: &str, spec: CallSpec, work: PluginWork| {
        let plugins = Arc::clone(&plugins);
        let handler: Handler = Arc::new(move |args| work(&*plugins, args));
        api.register(name, spec, handler);
    };
    add(
        "plugins.list",
        CallSpec::new(
            "Every plugin found: id, name, version, state and what it can do, reads and writes.",
        ),
        |p, _| list(p),
    );
    add(
        "plugins.enable",
        CallSpec::new(
            "Turns a plugin on {plugin, confirm}: loads its program file (native code), so it \
             needs confirm: true; a changed file asks again.",
        )
        .main_thread()
        .wait_flag()
        .arg("plugin", plugin_arg("The plugin's id (plugins.list)."))
        .arg(
            "confirm",
            Arg::new(ArgType::Bool).help("true: yes, load this plugin's program file."),
        ),
        enable,
    );
    add(
        "plugins.disable",
        CallSpec::new("Turns a plugin off {plugin}.")
            .main_thread()
            .wait_flag()
            .arg("plugin", plugin_arg("The plugin's id (plugins.list).")),
        disable,
    );
    add(
        "plugins.call",
        CallSpec::new(
            "Calls a method of an enabled plugin {plugin, method, args}, on its own thread \
             under its time limit. A reply that is a file plan is returned, never applied.",
        )
        .timeout(CALL_LIMIT)
        .arg("plugin", plugin_arg("The plugin's id (plugins.list)."))
        .arg(
            "method",
            plugin_arg("The method name (lowercase, digits, _)."),
        )
        .arg(
            "args",
            Arg::new(ArgType::Object).help("The method's arguments (none: {})."),
        ),
        call,
    );
    add(
        "plugins.notices",
        CallSpec::new("The plugin notices not yet dismissed {plugin?}.")
            .arg("plugin", Arg::new(ArgType::Str).help("Only this plugin's.")),
        |p, args| Ok(notices(p, args)),
    );
    add(
        "plugins.dismiss",
        CallSpec::new("Dismisses one plugin notice {id}.")
            .main_thread()
            .arg(
                "id",
                Arg::new(ArgType::Int)
                    .required()
                    .min(0.0)
                    .help("The notice's id (plugins.notices)."),
            ),
        dismiss,
    );
    add(
        "plugins.snapshots",
        CallSpec::new(
            "The plugin's keybind snapshots (its snapshots method) {plugin?}; the Elite \
             Dangerous plugin when none is named.",
        )
        .timeout(CALL_LIMIT)
        .arg("plugin", Arg::new(ArgType::Str).help("The plugin's id.")),
        snapshots,
    );
    add(
        "plugins.events",
        CallSpec::new(
            "The last steps plugins ran with their times: window and API calls, the program's \
             pushed calls (event, files_changed, tick) {plugin?, limit?}.",
        )
        .arg("plugin", Arg::new(ArgType::Str).help("Only this plugin's."))
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .min(1.0)
                .max(100.0) // EVENTS_MAX
                .help("How many (20 if not given)."),
        ),
        events,
    );
}

#[cfg(test)]
mod tests {
    use gremlin_core::clock::{SystemClock, VirtualClock};

    use super::*;

    /// A host with one plugin of each state; a call is answered by `reply`.
    struct Fake {
        rows: Mutex<Vec<PluginRow>>,
        reply: Mutex<Option<String>>,
        called: Mutex<Vec<(String, String, String)>>,
        notices: Mutex<Vec<PluginNotice>>,
        turned_on: Mutex<Vec<String>>,
        cancelled: Mutex<Vec<(String, u64)>>,
        clock: Arc<dyn Clock>,
    }

    fn row(id: &str, state: &str) -> PluginRow {
        PluginRow {
            id: id.to_owned(),
            name: format!("Plugin {id}"),
            version: "1.0.0".to_owned(),
            maker: "Tests".to_owned(),
            can: "Reads\nWrites".to_owned(),
            state: state.to_owned(),
            ..PluginRow::default()
        }
    }

    impl Fake {
        fn new(reply: Option<&str>) -> Arc<Self> {
            Arc::new(Self {
                rows: Mutex::new(vec![row("on1", "on"), row("off1", "off")]),
                reply: Mutex::new(reply.map(str::to_owned)),
                called: Mutex::new(Vec::new()),
                notices: Mutex::new(vec![PluginNotice {
                    id: 7,
                    plugin_id: "on1".to_owned(),
                    plugin_name: "Plugin on1".to_owned(),
                    level: "warning".to_owned(),
                    text: "A stick is missing".to_owned(),
                }]),
                turned_on: Mutex::new(Vec::new()),
                cancelled: Mutex::new(Vec::new()),
                clock: Arc::new(SystemClock),
            })
        }
    }

    impl Plugins for Fake {
        fn rows(&self) -> Result<Vec<PluginRow>, CallError> {
            Ok(lock(&self.rows).clone())
        }
        fn turn_on_question(&self, id: &str) -> Value {
            json!({"name": format!("Plugin {id}"), "maker": "Tests", "version": "1.0.0",
                   "dllPath": format!("C:\\p\\{id}.dll")})
        }
        fn turn_on(&self, id: &str) -> Result<String, String> {
            lock(&self.turned_on).push(id.to_owned());
            for r in lock(&self.rows).iter_mut().filter(|r| r.id == id) {
                r.state = "on".to_owned();
            }
            Ok(format!("Plugin {id} is on."))
        }
        fn turn_off(&self, id: &str) {
            for r in lock(&self.rows).iter_mut().filter(|r| r.id == id) {
                r.state = "off".to_owned();
            }
        }
        fn call(&self, id: &str, request_id: u64, method: &str, args_json: &str, answer: Answer) {
            lock(&self.called).push((id.to_owned(), method.to_owned(), args_json.to_owned()));
            let reply = lock(&self.reply).clone();
            if let Some(reply) = reply {
                answer(reply.replace("$ID", &request_id.to_string()));
            }
            // none: the answer is dropped, as a plugin that never answers would.
        }
        fn cancel(&self, id: &str, request_id: u64) {
            lock(&self.cancelled).push((id.to_owned(), request_id));
        }
        fn clock(&self) -> Arc<dyn Clock> {
            Arc::clone(&self.clock)
        }
        fn notices(&self) -> Vec<PluginNotice> {
            lock(&self.notices).clone()
        }
        fn dismiss(&self, id: u64) {
            lock(&self.notices).retain(|n| n.id != id);
        }
        fn events(&self, plugin: Option<&str>, limit: usize) -> Vec<Value> {
            call_log::recent(plugin, limit)
                .iter()
                .map(call_log::Entry::to_json)
                .collect()
        }
    }

    fn api_over(fake: &Arc<Fake>) -> Arc<ControlApi> {
        let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
        register_over(&api, Arc::clone(fake) as Arc<dyn Plugins>);
        api
    }

    fn ok(api: &ControlApi, call: &str, args: Value) -> Value {
        let a = api.dispatch(call, Some(&args));
        assert_eq!(a["ok"], true, "{call}: {a}");
        a["result"].clone()
    }

    fn err(api: &ControlApi, call: &str, args: Value) -> (String, String) {
        let a = api.dispatch(call, Some(&args));
        assert_eq!(a["ok"], false, "{call} should fail: {a}");
        (
            a["code"].as_str().unwrap_or_default().to_owned(),
            a["error"].as_str().unwrap_or_default().to_owned(),
        )
    }

    /// Fails on the old code: no `plugins.*` call was registered (`unknown_call`).
    #[test]
    fn list_shows_each_plugin_with_its_state_and_what_it_can_do() {
        let api = api_over(&Fake::new(None));
        let list = ok(&api, "plugins.list", json!({}));
        let plugins = list["plugins"].as_array().unwrap();
        assert_eq!(plugins.len(), 2);
        assert_eq!(plugins[0]["id"], "on1");
        assert_eq!(plugins[0]["state"], "on");
        assert_eq!(plugins[0]["can"], json!(["Reads", "Writes"]));
        assert_eq!(plugins[0]["version"], "1.0.0");
    }

    /// Fails on the old code: no `plugins.enable` (2b: native code loads only on `confirm`).
    #[test]
    fn enable_needs_confirm_and_then_uses_the_windows_turn_on() {
        let fake = Fake::new(None);
        let api = api_over(&fake);
        let (code, text) = err(&api, "plugins.enable", json!({"plugin": "off1"}));
        assert_eq!(code, "refused");
        assert!(
            text.contains("confirm: true") && text.contains("off1.dll"),
            "{text}"
        );
        let (code, _) = err(
            &api,
            "plugins.enable",
            json!({"plugin": "off1", "confirm": false}),
        );
        assert_eq!(code, "refused");
        assert!(lock(&fake.turned_on).is_empty(), "nothing turned on yet");

        let done = ok(
            &api,
            "plugins.enable",
            json!({"plugin": "off1", "confirm": true}),
        );
        assert_eq!(done["state"], "on");
        assert_eq!(*lock(&fake.turned_on), vec!["off1".to_owned()]);
        // On already: answers without another turn-on.
        ok(&api, "plugins.enable", json!({"plugin": "on1"}));
        assert_eq!(lock(&fake.turned_on).len(), 1);
        assert_eq!(
            err(
                &api,
                "plugins.enable",
                json!({"plugin": "nope", "confirm": true})
            )
            .0,
            "not_found"
        );
    }

    #[test]
    fn disable_turns_a_plugin_off() {
        let api = api_over(&Fake::new(None));
        let r = ok(&api, "plugins.disable", json!({"plugin": "on1"}));
        assert_eq!(r["state"], "off");
        assert_eq!(
            err(&api, "plugins.disable", json!({"plugin": "zzz"})).0,
            "not_found"
        );
    }

    /// Fails on the old code: no `plugins.call`. A disabled plugin is `not_ready`.
    #[test]
    fn call_reaches_enabled_plugins_only() {
        let fake = Fake::new(Some(r#"{"id":$ID,"ok":true,"result":{"echo":1}}"#));
        let api = api_over(&fake);
        let r = ok(
            &api,
            "plugins.call",
            json!({"plugin": "on1", "method": "echo", "args": {"a": 1}}),
        );
        assert_eq!(r["result"]["echo"], 1);
        assert_eq!(r["filePlan"], false);
        assert_eq!(lock(&fake.called)[0].1, "echo");
        assert_eq!(lock(&fake.called)[0].2, r#"{"a":1}"#);

        let (code, text) = err(
            &api,
            "plugins.call",
            json!({"plugin": "off1", "method": "echo"}),
        );
        assert_eq!(code, "not_ready");
        assert!(text.contains("enable it first"), "{text}");
        assert_eq!(
            lock(&fake.called).len(),
            1,
            "the disabled plugin got nothing"
        );
        assert_eq!(
            err(
                &api,
                "plugins.call",
                json!({"plugin": "on1", "method": "Bad Name"})
            )
            .0,
            "bad_args"
        );
        assert_eq!(
            err(
                &api,
                "plugins.call",
                json!({"plugin": "on1", "method": "echo", "args": 5})
            )
            .0,
            "bad_args"
        );
    }

    /// M5: the program's own methods can't be sent from the API (`start {dataFolder}` would
    /// point the plugin anywhere). Fails on the old code: only the characters were checked, so
    /// `start` reached the plugin.
    #[test]
    fn the_programs_own_methods_are_refused() {
        let fake = Fake::new(Some(r#"{"id":$ID,"ok":true,"result":{}}"#));
        let api = api_over(&fake);
        for method in ["start", "stop", "tick", "files_changed", "event"] {
            let (code, _) = err(
                &api,
                "plugins.call",
                json!({"plugin": "on1", "method": method, "args": {"dataFolder": "C:\\x"}}),
            );
            assert_eq!(code, "refused", "{method}");
        }
        assert!(lock(&fake.called).is_empty(), "nothing reached the plugin");
    }

    /// The wait for a reply is on the program clock; a call that never came back is dropped
    /// from the plugin's queue when the wait gives up. Fails on the old code: the wait was
    /// std time (`recv_timeout`) and nothing was cancelled, so the call could still run later.
    #[test]
    fn a_call_given_up_is_cancelled_on_the_program_clock() {
        let virtual_clock = Arc::new(VirtualClock::starting_now());
        let mut fake = Fake::new(None);
        Arc::get_mut(&mut fake).expect("one owner").clock =
            Arc::clone(&virtual_clock) as Arc<dyn Clock>;
        let api = api_over(&fake);
        let (tx, rx) = std::sync::mpsc::channel();
        let caller = Arc::clone(&api);
        let _thread = gremlin_core::threads::start(
            "test plugins.call",
            move || {
                let a = caller.dispatch(
                    "plugins.call",
                    Some(&json!({"plugin": "on1", "method": "echo"})),
                );
                let _ = tx.send(a);
            },
            None,
        )
        .unwrap();
        let mut waited = 0;
        while virtual_clock.sleeping() == 0 {
            assert!(waited < 1000, "the call never waited on the program clock");
            SystemClock.sleep(Duration::from_millis(10));
            waited += 1;
        }
        let _ = virtual_clock.step(REPLY_WAIT);
        let a = rx.recv_timeout(Duration::from_secs(10)).expect("an answer");
        assert_eq!(a["code"], "timeout", "{a}");
        let cancelled = lock(&fake.cancelled).clone();
        assert_eq!(cancelled.len(), 1, "{cancelled:?}");
        assert_eq!(cancelled[0].0, "on1");
    }

    /// M18: `plugins.enable` and `plugins.disable` take `wait: true`. Fails on the old code:
    /// they didn't declare it, so `wait` was an unknown argument (`bad_args`).
    #[test]
    fn enable_and_disable_take_the_wait_flag() {
        let api = api_over(&Fake::new(None));
        ok(
            &api,
            "plugins.disable",
            json!({"plugin": "on1", "wait": true}),
        );
        ok(
            &api,
            "plugins.enable",
            json!({"plugin": "off1", "confirm": true, "wait": true}),
        );
    }

    /// A reply that is a file plan comes back marked and is never applied: the call has no way
    /// to write (it never touches `apply_files`). Fails on the old code: no call existed.
    #[test]
    fn a_file_plan_is_returned_not_applied() {
        let plan = r#"{"id":$ID,"ok":true,"result":{"files":[{"path":"x","bytes_b64":"","expectHash":""}],"label":"l"}}"#;
        let api = api_over(&Fake::new(Some(plan)));
        let r = ok(
            &api,
            "plugins.call",
            json!({"plugin": "on1", "method": "restore_plan"}),
        );
        assert_eq!(r["filePlan"], true);
        assert_eq!(r["applied"], false);
        assert_eq!(r["result"]["files"][0]["path"], "x");
    }

    #[test]
    fn a_plugin_error_keeps_its_code_and_a_timeout_is_timeout() {
        let reply = |code: &str| {
            json!({"id": 1, "ok": false, "error": {"code": code, "text": "No."}}).to_string()
        };
        let e = reply_result("p", "m", &reply("timeout")).unwrap_err();
        assert_eq!(e.code, Code::Timeout);
        let e = reply_result("p", "m", &reply("not_answering")).unwrap_err();
        assert_eq!(e.code, Code::NotReady);
        let e = reply_result("p", "m", &reply("bad_thing")).unwrap_err();
        assert_eq!((e.code, e.text.as_str()), (Code::Failed, "bad_thing: No."));
        assert!(reply_result("p", "m", "not json").is_err());
    }

    #[test]
    fn notices_list_and_dismiss() {
        let api = api_over(&Fake::new(None));
        let n = ok(&api, "plugins.notices", json!({}));
        assert_eq!(n["notices"][0]["text"], "A stick is missing");
        assert_eq!(n["notices"][0]["level"], "warning");
        assert_eq!(
            ok(&api, "plugins.notices", json!({"plugin": "other"}))["notices"],
            json!([])
        );
        assert_eq!(
            err(&api, "plugins.dismiss", json!({"id": 99})).0,
            "not_found"
        );
        ok(&api, "plugins.dismiss", json!({"id": 7}));
        assert_eq!(ok(&api, "plugins.notices", json!({}))["notices"], json!([]));
    }

    #[test]
    fn snapshots_calls_the_snapshots_method_of_an_enabled_plugin() {
        let fake = Fake::new(Some(r#"{"id":$ID,"ok":true,"result":{"snapshots":[]}}"#));
        let api = api_over(&fake);
        let r = ok(&api, "plugins.snapshots", json!({"plugin": "on1"}));
        assert_eq!(r["result"]["snapshots"], json!([]));
        assert_eq!(lock(&fake.called)[0].1, "snapshots");
        // The Elite plugin is the default and is not in this fake: not_found.
        assert_eq!(err(&api, "plugins.snapshots", json!({})).0, "not_found");
    }

    #[test]
    fn events_read_the_call_log() {
        let api = api_over(&Fake::new(None));
        for n in 0..3 {
            call_log::record(call_log::Entry {
                plugin: "on1".to_owned(),
                method: "tick".to_owned(),
                kind: "push",
                detail: String::new(),
                request_id: n,
                at_ms: 1000 + n,
                took_ms: 2,
                ok: true,
                code: String::new(),
            });
        }
        let r = ok(&api, "plugins.events", json!({"plugin": "on1", "limit": 2}));
        let list = r["events"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1]["requestId"], 2);
        assert_eq!(list[1]["kind"], "push");
        assert_eq!(
            err(&api, "plugins.events", json!({"plugin": "zzz"})).0,
            "not_found"
        );
    }

    /// With the switch off nothing runs (13 S8): the plugin calls are behind it like the rest.
    #[test]
    fn the_calls_are_registered_and_listed_by_help() {
        let api = api_over(&Fake::new(None));
        let help = api.dispatch("help", None).to_string();
        for name in [
            "plugins.list",
            "plugins.enable",
            "plugins.disable",
            "plugins.call",
            "plugins.notices",
            "plugins.dismiss",
            "plugins.snapshots",
            "plugins.events",
        ] {
            assert!(help.contains(name), "{name} missing from help");
        }
    }
}
