// SPDX-License-Identifier: GPL-3.0-only

//! The control API's option, command, trace, log, profile-save and test-rig calls in the Rust
//! program (13 S10, S17, S19, S20, S22, S47, S48; Python `control_api._register_own` / `Backend.register_api_calls`
//! and `test_api.register_calls`). Same names, arguments, answers, error codes and texts:
//! `option.get`, `option.set`, `options.list`, `commands`, `command.run`, `trace.on`,
//! `trace.off`, `trace.status`, `log`, `profile.save`, and in test mode `test.answer_dialog`
//! and `test.read_tray`.
//!
//! The Options calls sit on the Options window's backend (`gremlin_ui::options_window`), which
//! is Python's `settings_layout` (the layout, the shown words, `change_setting`); the command
//! calls go to the main window's `Backend` rules over the menu's command list (`main_commands.js`
//! through `command_list` / `api_command_run`), as Python does.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::config::{PropertyType, Value as Setting};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use gremlin_core::history::History;
use gremlin_core::owners::ConfigOwner;
use gremlin_ui::backends::options_window::layout;
use gremlin_ui::options_window::{self as options, EntryRole, Key, OptionsBackend};
use serde_json::{json, Map, Value};

/// `control_api.SWITCH_KEY` (only the user changes it, in Options).
const SWITCH_KEY: (&str, &str, &str) = ("global", "control", "allow-other-programs");
/// `control_api.BY_API`.
const BY_API: &str = "(by API)";
/// `settings_layout.LIVE_VALUES`' key: Windows' own sign-in list answers it.
const START_WITH_WINDOWS: (&str, &str, &str) = ("global", "general", "start-with-windows");

/// What the calls read from the program.
pub(crate) struct Parts {
    /// The settings.
    pub config: Arc<dyn ConfigOwner>,
    /// The program's History (the Options changes made here are marked "(by API)").
    pub history: Option<Arc<History>>,
    /// The logs folder (`log`).
    pub logs_dir: Option<PathBuf>,
    /// The main window's `Backend` object (0 before `Main.qml` is up).
    pub backend: usize,
    /// Test mode (`--test-api`): the `test.*` calls join.
    pub test_mode: bool,
    /// The Options window's backend (installed before the calls register).
    pub options: Option<Arc<dyn OptionsBackend>>,
}

impl Parts {
    /// The program's pieces; the Options backend is the one installed now.
    pub(crate) fn new(
        config: Arc<dyn ConfigOwner>,
        history: Option<Arc<History>>,
        logs_dir: Option<PathBuf>,
        backend: usize,
        test_mode: bool,
    ) -> Self {
        Self {
            config,
            history,
            logs_dir,
            backend,
            test_mode,
            options: options::backend(),
        }
    }
}

fn main_spec(summary: &str) -> CallSpec {
    CallSpec::new(summary).main_thread()
}

fn text_arg(help: &str) -> Arg {
    Arg::new(ArgType::Str).required().help(help)
}

fn key_arg() -> Arg {
    text_arg("The setting's key \"section/group/name\" (options.list lists them).")
}

fn failed(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::Failed)
}

/// An owner's error as an unexpected fault answers it (`"<Type>: <text>"`, code failed).
fn fault(error: &gremlin_core::error::GremlinError) -> CallError {
    failed(format!("GremlinError: {error}"))
}

/// The program's start: the calls, and in test mode each QML file or folder dialog takes the
/// queued answer (13 S48; Python installs the watch when the calls register). On Qt's main
/// thread once the window is up, before the pipe opens.
pub(crate) fn start(api: &ControlApi, parts: Parts) {
    let watch = parts.test_mode;
    register(api, parts);
    if watch {
        gremlin_ui_shim::window_tools_ffi::dialog_watch_install();
    }
}

/// Registers the calls.
pub(crate) fn register(api: &ControlApi, parts: Parts) {
    let parts = Arc::new(parts);
    let add = |name: &str,
               spec: CallSpec,
               work: fn(&Parts, &Map<String, Value>) -> Result<Value, CallError>| {
        let parts = Arc::clone(&parts);
        let handler: Handler = Arc::new(move |args| work(&parts, args));
        api.register(name, spec, handler);
    };
    add(
        "commands",
        main_spec("The main window's menu commands: id, text and group."),
        |p, _| commands(p),
    );
    add(
        "command.run",
        main_spec("Runs a main window menu command by its id, as the menus do.")
            .arg("id", text_arg("The menu command id, from 'commands'.")),
        command_run,
    );
    add(
        "profile.save",
        main_spec("Saves the open profile to its file.")
            .timeout(gremlin_core::control::LONG_TIMEOUT),
        profile_save,
    );
    add(
        "option.get",
        main_spec("Reads one Options setting {key}.").arg("key", key_arg()),
        option_get,
    );
    add(
        "option.set",
        main_spec("Changes an Options setting {key, value}.")
            .arg("key", key_arg())
            .arg(
                "value",
                Arg::new(ArgType::Any).required().help("The new value."),
            ),
        option_set,
    );
    add(
        "options.list",
        main_spec("Lists every Options setting."),
        |p, _| options_list(p),
    );
    let category = || {
        Arg::new(ArgType::Str).help("One category (trace.status lists them); none: all of tracing.")
    };
    add(
        "trace.on",
        main_spec("Turns tracing on, or one category {category}.").arg("category", category()),
        |_, args| trace_switch(args, true),
    );
    add(
        "trace.off",
        main_spec("Turns tracing off, or one category {category}.").arg("category", category()),
        |_, args| trace_switch(args, false),
    );
    add(
        "trace.status",
        main_spec("Tracing and its categories."),
        |p, _| Ok(trace_status(p)),
    );
    add(
        "log",
        CallSpec::new("The last lines of a log {which, lines}.")
            .arg(
                "which",
                Arg::new(ArgType::Str)
                    .help("The system or trace log.")
                    .choices(vec![json!("system"), json!("trace")]),
            )
            .arg(
                "lines",
                Arg::new(ArgType::Int)
                    .help("How many lines (50 if not given).")
                    .min(1.0)
                    .max(gremlin_core::control::LOG_LINES_MAX as f64),
            ),
        log_lines,
    );
    if parts.test_mode {
        register_test_calls(api);
    }
}

/// `test.answer_dialog` and `test.read_tray` (13 S46, S48; test mode only).
fn register_test_calls(api: &ControlApi) {
    api.register(
        "test.answer_dialog",
        CallSpec::new(
            "Test mode: the answer for the next file, folder or print dialog {path | cancel}.",
        )
        .arg(
            "path",
            Arg::new(ArgType::Str).help("The full path the dialog answers."),
        )
        .arg(
            "cancel",
            Arg::new(ArgType::Bool).help("true: the dialog is cancelled."),
        ),
        Arc::new(answer_dialog),
    );
    api.register(
        "test.read_tray",
        main_spec("Test mode: the tray icon's state: shown, tool tip, menu."),
        Arc::new(|_| Ok(read_tray())),
    );
}

// --- test.answer_dialog, test.read_tray ------------------------------------------------

fn answer_dialog(args: &Map<String, Value>) -> Result<Value, CallError> {
    let path = args.get("path").filter(|v| !v.is_null());
    let cancel = args.get("cancel").is_some_and(truthy);
    if path.is_none() == !cancel {
        // Python: `(path is None) == (not cancel)`.
        return Err(CallError::new(
            "test.answer_dialog takes path or cancel: true.",
            Code::BadArgs,
        ));
    }
    if let Some(path) = path {
        let text = path.as_str().unwrap_or_default();
        if !Path::new(text).is_absolute() {
            return Err(CallError::new("Give the full path.", Code::BadArgs));
        }
    }
    let answer = if cancel {
        None
    } else {
        path.and_then(Value::as_str).map(str::to_owned)
    };
    let shown = answer.clone().unwrap_or_else(|| "cancel".to_owned());
    gremlin_ui_shim::window_tools_ffi::push_dialog_answer(answer);
    Ok(json!({ "answer": shown }))
}

/// `test.read_tray`: the tray's recorded state (`window_plumbing::tray::read_state`); the no-tray
/// reply when the program has no tray icon (Python: `app.tray_icon` is None).
fn read_tray() -> Value {
    #[cfg(feature = "qt")]
    if let Some(state) = crate::tray_wiring::read().and_then(|t| serde_json::from_str(&t).ok()) {
        return state;
    }
    json!({"shown": false, "trayed": false, "tooltip": "", "menu": []})
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

// --- commands, command.run, profile.save -------------------------------------------------

/// A Backend call by name on the main window's rules (main thread): its answer, or the call
/// error it raised.
fn backend_call(p: &Parts, name: &str, args: &Value) -> Result<Value, CallError> {
    if p.backend == 0 {
        return Err(CallError::new(
            "The program's window isn't ready yet.",
            Code::NotReady,
        ));
    }
    let answer = gremlin_ui::backend_model::call_address(p.backend, name, args);
    if let Some(ok) = answer.get("ok") {
        return Ok(ok.clone());
    }
    let error = &answer["error"];
    let message = error["message"].as_str().unwrap_or_default();
    let code = error["code"].as_str().unwrap_or_default();
    if code.is_empty() {
        let class = error["class"].as_str().unwrap_or("Error");
        return Err(failed(format!("{class}: {message}")));
    }
    Err(CallError::new(message, Code::from_text(code)))
}

fn commands(p: &Parts) -> Result<Value, CallError> {
    backend_call(p, "command_list", &json!([]))
}

fn command_run(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    backend_call(p, "api_command_run", &json!([Value::Object(args.clone())]))
}

fn profile_save(p: &Parts, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let path = backend_call(p, "profile_path", &json!([]))?
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if path.is_empty() {
        return Err(CallError::new(
            "The open profile has no file yet, so save it in the program first (File \u{203a} Save As).",
            Code::NotReady,
        ));
    }
    // Not grouped in History: a profile save is several entries; each is marked "(by API)".
    let saved =
        gremlin_core::history::made_by("api", || backend_call(p, "save_profile", &json!([path])))?;
    if saved.as_bool() != Some(true) {
        let state = backend_call(p, "state", &json!([]))?;
        let problem = |key: &str| {
            state[key]
                .as_str()
                .unwrap_or_default()
                .trim()
                .trim_end_matches('.')
                .to_owned()
        };
        let mut reason = problem("last_save_problem");
        if reason.is_empty() {
            reason = problem("save_problem");
        }
        return Err(failed(if reason.is_empty() {
            "The profile was not saved.".to_owned()
        } else {
            format!("The profile was not saved: {reason}.")
        }));
    }
    Ok(json!({"profile": path, "saved": true}))
}

// --- options ------------------------------------------------------------------------------

fn options_backend(p: &Parts) -> Result<Arc<dyn OptionsBackend>, CallError> {
    p.options
        .clone()
        .ok_or_else(|| CallError::new("The program's window isn't ready yet.", Code::NotReady))
}

fn key_text(key: &Key) -> String {
    format!("{}/{}/{}", key.0, key.1, key.2)
}

/// `_option_keys`: the settings Options shows that are stored settings: key -> (sidebar
/// section, group title), in Options' order.
fn option_keys(p: &Parts, b: &dyn OptionsBackend) -> Vec<(Key, (String, String))> {
    let mut found: Vec<(Key, (String, String))> = Vec::new();
    for section in b.sections() {
        for group in section.groups.unwrap_or_default() {
            for key in group.keys {
                if !p.config.exists(&key.0, &key.1, &key.2) {
                    continue;
                }
                let place = (section.title.clone(), group.title.clone());
                match found.iter_mut().find(|(k, _)| *k == key) {
                    Some(slot) => slot.1 = place,
                    None => found.push((key, place)),
                }
            }
        }
    }
    found
}

fn parse_key(
    p: &Parts,
    b: &dyn OptionsBackend,
    args: &Map<String, Value>,
) -> Result<(Key, (String, String)), CallError> {
    let text = args.get("key").and_then(Value::as_str).unwrap_or_default();
    let parts: Vec<&str> = text.split('/').collect();
    if parts.len() != 3 || parts.iter().any(|s| s.is_empty()) {
        return Err(CallError::new(
            "A setting key is \"section/group/name\" (options.list lists them).",
            Code::BadArgs,
        ));
    }
    let key: Key = (
        parts[0].to_owned(),
        parts[1].to_owned(),
        parts[2].to_owned(),
    );
    option_keys(p, b)
        .into_iter()
        .find(|(k, _)| *k == key)
        .ok_or_else(|| {
            CallError::new(
                format!("No Options setting '{text}' (options.list lists them)."),
                Code::NotFound,
            )
        })
}

/// An Options value as JSON.
fn json_of(value: &options::Value) -> Value {
    match value {
        options::Value::None => Value::Null,
        options::Value::Bool(b) => json!(b),
        options::Value::Int(i) => json!(i),
        options::Value::Float(f) => json!(f),
        options::Value::Text(t) => json!(t),
        options::Value::List(items) => Value::Array(items.iter().map(json_of).collect()),
        options::Value::Map(pairs) => {
            Value::Object(pairs.iter().map(|(k, v)| (k.clone(), json_of(v))).collect())
        }
    }
}

/// `_describe`.
fn describe(
    p: &Parts,
    b: &dyn OptionsBackend,
    key: &Key,
    place: &(String, String),
) -> Result<Value, CallError> {
    let (s, g, n) = (key.0.as_str(), key.1.as_str(), key.2.as_str());
    let data_type = p.config.data_type(s, g, n).map_err(|e| fault(&e))?;
    let props = p.config.properties(s, g, n).map_err(|e| fault(&e))?;
    let mut item = Map::new();
    item.insert("key".into(), json!(key_text(key)));
    item.insert("title".into(), json!(b.full_title(key)));
    item.insert("section".into(), json!(place.0));
    item.insert("group".into(), json!(place.1));
    item.insert("type".into(), json!(data_type.name()));
    item.insert("value".into(), shown_setting(p, b, key, &props)?);
    item.insert(
        "description".into(),
        json!(p.config.description(s, g, n).map_err(|e| fault(&e))?),
    );
    if data_type == PropertyType::Selection {
        item.insert("choices".into(), Value::Array(choices(key, &props)));
    }
    for limit in ["min", "max"] {
        if let Some(value) = props.get(limit) {
            item.insert(limit.into(), value.clone());
        }
    }
    Ok(Value::Object(item))
}

/// `shown_setting`: a setting's value as Options shows it (a live value's reader, a choice in
/// its shown words, a path as text). Read from the settings, not from the row: a custom row
/// has the same key and its `Value` role is its QML file.
fn shown_setting(
    p: &Parts,
    b: &dyn OptionsBackend,
    key: &Key,
    props: &Map<String, Value>,
) -> Result<Value, CallError> {
    if (key.0.as_str(), key.1.as_str(), key.2.as_str()) == START_WITH_WINDOWS {
        return Ok(json_of(&b.entry_value(key, EntryRole::Value)));
    }
    let stored = p
        .config
        .value(&key.0, &key.1, &key.2)
        .map_err(|e| fault(&e))?;
    Ok(match stored {
        Setting::Bool(v) => json!(v),
        Setting::Int(v) => json!(v),
        Setting::Float(v) => json!(v),
        Setting::Text(text) => json!(layout::shown_choice(key, &text)),
        Setting::Path(text) => {
            let folder = props.get("is_folder").is_some_and(truthy);
            json!(if text == "." && !folder { "" } else { &text })
        }
        Setting::Json(v) => v,
        Setting::Hat(_) => json_of(&b.entry_value(key, EntryRole::Value)),
    })
}

/// A selection's choices in the words Options shows.
fn choices(key: &Key, props: &Map<String, Value>) -> Vec<Value> {
    props
        .get("valid_options")
        .and_then(Value::as_array)
        .map(|options| {
            options
                .iter()
                .map(|v| match v.as_str() {
                    Some(text) => json!(layout::shown_choice(key, text)),
                    None => v.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn options_list(p: &Parts) -> Result<Value, CallError> {
    let b = options_backend(p)?;
    let mut out = Vec::new();
    for (key, place) in option_keys(p, &*b) {
        out.push(describe(p, &*b, &key, &place)?);
    }
    Ok(Value::Array(out))
}

fn option_get(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let b = options_backend(p)?;
    let (key, place) = parse_key(p, &*b, args)?;
    describe(p, &*b, &key, &place)
}

/// Python's text of a number (`str(1)`, `str(0.5)`, `str(1.0)`).
fn number_text(value: &Value) -> String {
    value.to_string()
}

/// `_converted`: the value (often text from the command line) as the setting's type.
fn converted(p: &Parts, key: &Key, value: &Value) -> Result<options::Value, CallError> {
    let (s, g, n) = (key.0.as_str(), key.1.as_str(), key.2.as_str());
    let data_type = p.config.data_type(s, g, n).map_err(|e| fault(&e))?;
    let props = p.config.properties(s, g, n).map_err(|e| fault(&e))?;
    let title = layout::entry_title(n, &key_text(key));
    let refuse = |what: &str| CallError::new(format!("'{title}' is {what}."), Code::BadArgs);
    match data_type {
        PropertyType::Bool => {
            if let Value::Bool(b) = value {
                return Ok(options::Value::Bool(*b));
            }
            let text = match value {
                Value::String(t) => t.trim().to_lowercase(),
                Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string(),
                _ => String::new(),
            };
            match text.as_str() {
                "true" | "on" | "yes" | "1" => Ok(options::Value::Bool(true)),
                "false" | "off" | "no" | "0" => Ok(options::Value::Bool(false)),
                _ => Err(refuse("on or off: true or false")),
            }
        }
        PropertyType::Int | PropertyType::Float => {
            let whole = data_type == PropertyType::Int;
            let word = if whole { "a whole number" } else { "a number" };
            let number = match value {
                Value::String(t) => t.trim().parse::<f64>().ok(),
                Value::Number(n) => n.as_f64(),
                _ => None,
            }
            .ok_or_else(|| refuse(word))?;
            if !number.is_finite() || (whole && number.fract() != 0.0) {
                return Err(refuse(word));
            }
            let (low, high) = (props.get("min"), props.get("max"));
            let below = low.and_then(Value::as_f64).is_some_and(|l| number < l);
            let above = high.and_then(Value::as_f64).is_some_and(|h| number > h);
            if below || above {
                return Err(match (low, high) {
                    (Some(l), Some(h)) => {
                        refuse(&format!("from {} to {}", number_text(l), number_text(h)))
                    }
                    (Some(l), None) => refuse(&format!("at least {}", number_text(l))),
                    (None, Some(h)) => refuse(&format!("at most {}", number_text(h))),
                    (None, None) => refuse(word),
                });
            }
            Ok(if whole {
                options::Value::Int(number as i64)
            } else {
                options::Value::Float(number)
            })
        }
        PropertyType::Selection => {
            let Value::String(text) = value else {
                return Err(refuse("text"));
            };
            let shown = choices(key, &props);
            if !shown.is_empty() && !shown.iter().any(|c| c.as_str() == Some(text)) {
                let words: Vec<String> = shown
                    .iter()
                    .map(|c| c.as_str().map_or_else(|| c.to_string(), str::to_owned))
                    .collect();
                return Err(refuse(&format!("one of: {}", words.join(", "))));
            }
            Ok(options::Value::Text(text.clone()))
        }
        PropertyType::String | PropertyType::Path => match value {
            Value::String(text) => Ok(options::Value::Text(text.clone())),
            _ => Err(refuse("text")),
        },
        _ => Err(CallError::new(
            format!("'{title}' is changed in Options only."),
            Code::Refused,
        )),
    }
}

fn option_set(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let b = options_backend(p)?;
    let (key, place) = parse_key(p, &*b, args)?;
    if (key.0.as_str(), key.1.as_str(), key.2.as_str()) == SWITCH_KEY {
        return Err(CallError::new(
            gremlin_core::control::SWITCH_REFUSED_TEXT,
            Code::Refused,
        ));
    }
    let value = converted(p, &key, args.get("value").unwrap_or(&Value::Null))?;
    let full = key_text(&key);
    let title = history_title(&full);
    let done = by_api(p, &title, "settings", || b.set_entry(&key, value));
    match done {
        Some(true) => describe(p, &*b, &key, &place),
        Some(false) => Err(failed(
            "The setting was not changed (Windows kept its own).",
        )),
        None => Err(failed("The setting was not changed.")),
    }
}

/// `settings_history_title([key])`: "Changed UI scale".
fn history_title(full: &str) -> String {
    let title: gremlin_core::config::TitleFn =
        Arc::new(|name: &str, key: &str| layout::entry_title(name, key));
    gremlin_core::config::settings_history_title(Some(&title), &[full.to_owned()])
}

/// `_by_api`: `work` inside a History group titled "<title> (by API)" with `{"by": "api"}` on
/// its entry.
fn by_api<R>(p: &Parts, title: &str, area: &str, work: impl FnOnce() -> R) -> R {
    let Some(history) = p.history.as_ref() else {
        return work();
    };
    let mut extra = Map::new();
    extra.insert("by".into(), json!("api"));
    let token = history.begin_group(&format!("{title} {BY_API}"), area, Some(extra));
    let out = work();
    history.end_group(&token);
    out
}

// --- trace and log --------------------------------------------------------------------------

fn trace_switch(args: &Map<String, Value>, on: bool) -> Result<Value, CallError> {
    let tracer = gremlin_core::trace::global();
    let category = args
        .get("category")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if category.is_empty() {
        tracer.set_enabled(on);
    } else {
        let found = tracer.categories();
        if !tracer.set_category(category, on) {
            let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
            return Err(CallError::new(
                format!(
                    "No trace category '{category}' (one of: {}).",
                    names.join(", ")
                ),
                Code::BadArgs,
            ));
        }
    }
    Ok(trace_status_now())
}

fn trace_status(_p: &Parts) -> Value {
    trace_status_now()
}

fn trace_status_now() -> Value {
    let tracer = gremlin_core::trace::global();
    let categories: Map<String, Value> = tracer
        .categories()
        .into_iter()
        .map(|c| (c.name, json!(c.ticked)))
        .collect();
    let file = tracer
        .file_path()
        .unwrap_or_else(|| PathBuf::from(gremlin_core::trace::FILE_NAME));
    json!({
        "tracing": tracer.enabled(),
        "categories": categories,
        "file": file.display().to_string(),
    })
}

/// `_tail`: the last `count` lines of a text file (only its end is read).
fn tail(path: &Path, count: usize) -> Vec<String> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let Ok(size) = file.metadata().map(|m| m.len()) else {
        return Vec::new();
    };
    let chunk = size.min(std::cmp::max(64 * 1024, count as u64 * 400));
    if file.seek(SeekFrom::Start(size - chunk)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if file.take(chunk).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if chunk < size && !lines.is_empty() {
        lines.remove(0); // the first may be cut
    }
    let skip = lines.len().saturating_sub(count);
    lines.split_off(skip)
}

fn log_lines(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let which = args
        .get("which")
        .and_then(Value::as_str)
        .unwrap_or("system");
    let count = args
        .get("lines")
        .and_then(Value::as_u64)
        .map_or(50, |n| n as usize);
    let dir = p.logs_dir.clone().unwrap_or_default();
    let path = if which == "system" {
        dir.join("system.log")
    } else {
        dir.join(gremlin_core::trace::FILE_NAME)
    };
    Ok(json!({"file": path.display().to_string(), "lines": tail(&path, count)}))
}

#[cfg(test)]
mod tests;
