// SPDX-License-Identifier: GPL-3.0-only

//! The control API's option, command, trace, log, profile-save and test-rig calls in the Rust
//! program (13 S10, S17, S19, S20, S22, S47, S48). Same names, arguments, answers, error codes and
//! texts: `option.get`, `option.set`, `options.list`, `commands`, `command.run`, `trace.on`,
//! `trace.off`, `trace.status`, `log`, `devices`, `profile.save`, and in test mode
//! `test.answer_dialog` and `test.read_tray`.
//!
//! Control API batch 1 (13): `program.exit` / `restart` / `version` / `paths` (`program_calls`),
//! `events.tail` (`events`), `wait.until` / `wait.idle` and the `wait: true` settle (`waits`),
//! `api.batch` (`ControlApi::batch`), `log.mark` / `log.since` and the `log` call's errors view
//! `which: "errors"` (`log_calls`).
//!
//! The Options calls sit on the Options window's backend (`gremlin_ui::options_window`), which owns
//! the settings layout (the layout, the shown words, `change_setting`); the command calls go to the
//! main window's `Backend` rules over the menu's command list (`main_commands.js` through
//! `command_list` / `api_command_run`); `commands` adds the page and editor open ids from their
//! own `open_id_list` (`open_ids.js`, 13 S143).

use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Arc;

use crate::library_store::{LibraryStore, OutsideDevice};
use gremlin_core::config::{PropertyType, Value as Setting};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use gremlin_core::device_aliases::{python_uuid, uuid_text};
use gremlin_core::device_class::{can_kind, Can};
use gremlin_core::fingerprint::stored_guid_key;
use gremlin_core::history::History;
use gremlin_core::library_copy::StickPort;
use gremlin_core::modules::DeviceContext;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::pytext;
use gremlin_ui::backends::options_window::layout;
use gremlin_ui::options_window::{self as options, EntryRole, Key, OptionsBackend};
use serde_json::{json, Map, Value};

use gremlin_core::json_value::truthy;

/// `control_api.SWITCH_KEY` (only the user changes it, in Options).
const SWITCH_KEY: (&str, &str, &str) = ("global", "control", "allow-other-programs");
/// `control_api.BY_API`.
const BY_API: &str = "(by API)";
/// `settings_layout.LIVE_VALUES`' key: Windows' own sign-in list answers it.
const START_WITH_WINDOWS: (&str, &str, &str) = ("global", "general", "start-with-windows");

/// What the `devices` call reads: the joystick devices found at the start,
/// the store's known devices and the `device_class` rules. `LibraryStore` is the program's.
pub(crate) trait DeviceSource: Send + Sync {
    /// The devices plugged in now, with their counts.
    fn plugged(&self) -> Vec<OutsideDevice>;
    /// A device's name by the one naming rule (02 S151: alias, connected name with the vJoy
    /// number, ...), from its id.
    fn shown_name(&self, guid: &str) -> String;
    /// `store.known_devices()`: one row per device the program knows (`name`, `guid`,
    /// `connected`, `hasFile`, `fileName`, `label`).
    fn known(&self) -> Vec<Map<String, Value>>;
    /// What `device_class::device_kind` knows of the connected devices.
    fn context(&self) -> DeviceContext;
}

impl DeviceSource for LibraryStore {
    fn plugged(&self) -> Vec<OutsideDevice> {
        self.live_devices_listed()
    }
    fn shown_name(&self, guid: &str) -> String {
        StickPort::device_name(self, guid, "")
    }
    fn known(&self) -> Vec<Map<String, Value>> {
        self.known_rows()
    }
    fn context(&self) -> DeviceContext {
        self.device_context()
    }
}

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
    /// The main window's `Backend` rules by name, as the command and save calls reach them (the
    /// program's: [`BackendAt`] `backend`).
    pub window: Arc<dyn MainWindowCalls>,
    /// Test mode (`--test-api`): the `test.*` calls join.
    pub test_mode: bool,
    /// The Options window's backend (installed before the calls register).
    pub options: Option<Arc<dyn OptionsBackend>>,
    /// The device lists (`devices`); none until the program gives them.
    pub devices: Option<Arc<dyn DeviceSource>>,
    /// The program's facts and quit (`program.*`); none: those calls answer not ready.
    pub program: Option<program_calls::ProgramParts>,
    /// The notice hub `events.tail` follows; none: only `log.mark` events.
    pub notices: Option<Arc<dyn NoticeHub>>,
    /// Extra settle steps of `wait.idle` after the main thread's (e.g. the input thread's).
    pub idle_steps: Vec<waits::IdleStep>,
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
            window: Arc::new(BackendAt(backend)),
            test_mode,
            options: options::backend(),
            devices: None,
            program: None,
            notices: None,
            idle_steps: Vec::new(),
        }
    }

    /// The program's facts and quit (`program.*`).
    pub(crate) fn with_program(mut self, program: program_calls::ProgramParts) -> Self {
        self.program = Some(program);
        self
    }

    /// The notice hub `events.tail` follows.
    pub(crate) fn with_notices(mut self, notices: Arc<dyn NoticeHub>) -> Self {
        self.notices = Some(notices);
        self
    }

    /// The device lists the `devices` call reads.
    pub(crate) fn with_devices(mut self, devices: Arc<dyn DeviceSource>) -> Self {
        self.devices = Some(devices);
        self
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

/// An owner's error as an unexpected fault answers it: the error's own text, code failed.
fn fault(error: &gremlin_core::error::GremlinError) -> CallError {
    failed(error.to_string())
}

/// The program's start: the calls, and in test mode each QML file or folder dialog takes the
/// queued answer (13 S48; the watch is installed when the calls register). On Qt's main
/// thread once the window is up, before the pipe opens.
pub(crate) fn start(api: &Arc<ControlApi>, mut parts: Parts) {
    let watch = parts.test_mode;
    if watch {
        // `wait.idle` also waits for a file dialog still awaiting the watch's answer (13 S63).
        // First: the answer starts work the other steps then wait for.
        parts.idle_steps.insert(0, Arc::new(dialogs_answered));
    }
    register(api, parts);
    if watch {
        gremlin_ui_shim::window_tools_ffi::dialog_watch_install();
    }
}

/// An idle step: true once no shown file or folder dialog awaits the watch's answer, within
/// `limit` (real time; the watch ticks every 100 ms).
fn dialogs_answered(limit: std::time::Duration) -> bool {
    let clock = gremlin_core::clock::program();
    let end = clock.monotonic() + limit;
    loop {
        if gremlin_ui_shim::window_tools_ffi::dialogs_pending() == 0 {
            return true;
        }
        if clock.monotonic() >= end {
            return false;
        }
        gremlin_core::sync::Event::new().wait_timeout(std::time::Duration::from_millis(10));
    }
}

/// Registers the calls.
pub(crate) fn register(api: &Arc<ControlApi>, parts: Parts) {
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
        main_spec(
            "The main window's menu commands (commands: id, text, group) and the ids of its pages \
             and editors (open_ids: id, kind, args) that window.open takes.",
        )
        .reads(),
        |p, _| commands(p),
    );
    add(
        "command.run",
        main_spec("Runs a main window menu command by its id, as the menus do.")
            .arg("id", text_arg("The menu command id, from 'commands'."))
            .wait_flag(),
        command_run,
    );
    add(
        "devices",
        main_spec("Devices, plugged in or not.").reads(),
        |p, _| devices(p),
    );
    add(
        "profile.save",
        main_spec(
            "Saves the open profile to its file {without_unfinished?}; busy, naming them, while \
             the profile has unfinished boxes (the save would leave them out), unless \
             without_unfinished. The answer lists what was left out (left_out).",
        )
        .arg(WITHOUT_UNFINISHED, without_unfinished_arg())
        .timeout(gremlin_core::control::LONG_TIMEOUT)
        .wait_flag(),
        profile_save,
    );
    add(
        "option.get",
        main_spec("Reads one Options setting {key}.")
            .arg("key", key_arg())
            .reads(),
        option_get,
    );
    add(
        "option.set",
        main_spec("Changes an Options setting {key, value}.")
            .arg("key", key_arg())
            .arg(
                "value",
                Arg::new(ArgType::Any).required().help("The new value."),
            )
            .wait_flag(),
        option_set,
    );
    add(
        "options.list",
        main_spec("Lists every Options setting.").reads(),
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
        main_spec("Tracing and its categories.").reads(),
        |p, _| Ok(trace_status(p)),
    );
    add(
        "log",
        CallSpec::new(
            "The last lines of a log {which, lines}; which: \"errors\" gives the system log's \
             error lines, Qt's last messages (QML warnings and errors) with the qt.log marker \
             after them (next), and the Health count (health).",
        )
        .reads()
        .arg(
            "which",
            Arg::new(ArgType::Str)
                .help("The system or trace log, or errors.")
                .choices(vec![json!("system"), json!("trace"), json!("errors")]),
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
    api.register(
        "qt.log",
        CallSpec::new(
            "Qt's own messages (QML warnings, binding loops) since the program started or since \
             a marker {after?}: lines, next, first (13 S54).",
        )
        .reads()
        .arg(
            "after",
            Arg::new(ArgType::Int)
                .min(0.0)
                .help("A marker: the next an earlier answer gave (0 or none: from the start)."),
        ),
        Arc::new(|args: &Map<String, Value>| {
            let after = args
                .get("after")
                .and_then(Value::as_u64)
                .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX));
            Ok(qt_log_since(&super::qt_log::recent(), after))
        }),
    );
    register_batch_1(api, &parts);
    if parts.test_mode {
        register_test_calls(api);
    }
}

fn seconds_arg(help: &str) -> Arg {
    Arg::new(ArgType::Float).min(0.1).max(30.0).help(help)
}

/// Control API batch 1's calls (13): program, events, waits, batch, log markers.
fn register_batch_1(api: &Arc<ControlApi>, parts: &Arc<Parts>) {
    use gremlin_core::control::{BATCH_MAX, LONG_TIMEOUT};
    let add = |name: &str,
               spec: CallSpec,
               work: fn(&Parts, &Map<String, Value>) -> Result<Value, CallError>| {
        let parts = Arc::clone(parts);
        let handler: Handler = Arc::new(move |args| work(&parts, args));
        api.register(name, spec, handler);
    };
    let save_args = |spec: CallSpec| {
        spec.arg(
            "save",
            Arg::new(ArgType::Bool).help("true: save the open profile's changes first."),
        )
        .arg(
            "discard",
            Arg::new(ArgType::Bool).help("true: end without saving any unsaved changes."),
        )
        .arg(WITHOUT_UNFINISHED, without_unfinished_arg())
    };
    // The exits leave their quit to the API, to start after the answer (M11); in api.batch
    // only as the last call.
    // Each exit is registered by its own name, so the guards (control_api_guard.rs and the
    // reference's) see it.
    let exit = |restart: bool| -> Handler {
        let parts = Arc::clone(parts);
        let weak = Arc::downgrade(api);
        Arc::new(move |args| {
            let api = weak
                .upgrade()
                .ok_or_else(|| failed("The control API has ended."))?;
            program_calls::exit(&parts, args, restart, &api)
        })
    };
    api.register(
        "program.exit",
        save_args(
            main_spec(
                "Ends the program the ordinary way (the profile stops running, the Device Helper closes, the \
                 window's place is saved) after answering; busy, naming them, while the profile \
                 or a window has unsaved changes, unless discard {save?, discard?, \
                 without_unfinished?}; save is busy, naming them, while the profile has \
                 unfinished boxes, unless without_unfinished. In api.batch only as the last \
                 call.",
            )
            .timeout(LONG_TIMEOUT),
        )
        .ends_program(),
        exit(false),
    );
    let qt_switches = crate::start_flags::QT_ENV_RULES
        .iter()
        .map(|r| r.name)
        .collect::<Vec<_>>()
        .join(", ");
    api.register(
        "program.restart",
        save_args(
            main_spec(
                "Ends the program and starts it again, as program.exit {save?, discard?, \
                 without_unfinished?, qt_env?}; refused in test mode.",
            )
            .timeout(LONG_TIMEOUT),
        )
        .arg(
            "qt_env",
            Arg::new(ArgType::Object).help(&format!(
                "Qt switches for the next start only {{NAME: VALUE}} (13 S135), never saved: \
                 {qt_switches}. Slow ones are only for test copies."
            )),
        )
        .ends_program(),
        exit(true),
    );
    // 13 S134: qml.debug.status, and qml.debug.start (a program.restart whose next start has
    // the QML debug server on).
    let restart_with: super::qml_debug_calls::Restart = {
        let parts = Arc::clone(parts);
        let weak = Arc::downgrade(api);
        Arc::new(move |args: &Map<String, Value>, next| {
            let api = weak
                .upgrade()
                .ok_or_else(|| failed("The control API has ended."))?;
            program_calls::restart_with(&parts, args, "qml.debug.start", next, &api)
        })
    };
    super::qml_debug_calls::register(api, parts.test_mode, restart_with, parts.backend);
    add(
        "program.version",
        CallSpec::new("The program's version, release, commit, build time and API version.")
            .reads(),
        |p, _| program_calls::version(p),
    );
    add(
        "program.paths",
        CallSpec::new(
            "The program's folders and files: program file, user folder, logs, profiles, ...",
        )
        .reads(),
        |p, _| program_calls::paths(p),
    );

    // events.tail: the ring follows the notice hub.
    let ring = events::Events::new(api.clock(), events::RING_SIZE);
    if let Some(hub) = parts.notices.as_ref() {
        ring.follow(hub);
    }
    let tail_ring = Arc::clone(&ring);
    api.register(
        "events.tail",
        CallSpec::new(
            "What happened in the program (notices such as profileChanged, modesChanged, log \
             marks) since a marker {after?, kinds?, limit?}: events, next, first.",
        )
        .reads()
        .arg(
            "after",
            Arg::new(ArgType::Int).min(0.0).help(
                "A marker: the next an earlier answer gave (0 or none: from the oldest kept).",
            ),
        )
        .arg(
            "kinds",
            Arg::new(ArgType::List).help("Only these kinds (e.g. [\"profileChanged\"])."),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .min(1.0)
                .max(events::RING_SIZE as f64)
                .help("The most events in the answer (500 if not given)."),
        ),
        Arc::new(move |args| Ok(events::tail(&tail_ring, args))),
    );

    // log.mark / log.since.
    let marks = Arc::new(AtomicU64::new(0));
    // Which file each marker handed out was in (M12: a rotation is found by the file).
    let markers = Arc::new(log_calls::Markers::default());
    let mark_markers = Arc::clone(&markers);
    let mark_ring = Arc::clone(&ring);
    let logs = parts.logs_dir.clone().unwrap_or_default();
    api.register(
        "log.mark",
        CallSpec::new(
            "Writes a marker line in the system log {text?}; mark is the marker log.since takes.",
        )
        .arg(
            "text",
            Arg::new(ArgType::Str)
                .allow_empty()
                .help("Words for the marker line."),
        ),
        Arc::new(move |args| {
            let text = log_calls::text_arg(args, "text");
            let answer = log_calls::mark(&logs, &marks, &mark_markers, text);
            mark_ring.push("mark", json!({"n": answer["n"], "text": text}));
            Ok(answer)
        }),
    );
    let logs = parts.logs_dir.clone().unwrap_or_default();
    // 13 S155: marker mode with `after`, the search without it.
    api.register(
        "log.since",
        log_calls::since_spec(),
        Arc::new(move |args| log_calls::since_call(&markers, &logs, args)),
    );

    // wait.until / wait.idle: waiting calls (no one-call lock, 1a).
    let weak = Arc::downgrade(api);
    api.register(
        "wait.until",
        CallSpec::new(
            "Waits until a read call's field meets a condition {what, field?, equals? | \
             not_equals? | exists?, args?, timeout_s?}: met, value, waited_ms.",
        )
        .waits()
        .timeout(LONG_TIMEOUT)
        .arg(
            "what",
            text_arg("The read call to poll, e.g. state (help lists the calls)."),
        )
        .arg(
            "field",
            Arg::new(ArgType::Str)
                .allow_empty()
                .help("The field in its answer, dotted (run, windows.0.title); none: all of it."),
        )
        .arg(
            "equals",
            Arg::new(ArgType::Any).help("Met when the field is this."),
        )
        .arg(
            "not_equals",
            Arg::new(ArgType::Any).help("Met when the field is not this (or is missing)."),
        )
        .arg(
            "exists",
            Arg::new(ArgType::Bool).help("Met when the field is there (true) or missing (false)."),
        )
        .arg(
            "args",
            Arg::new(ArgType::Object).help("The polled call's arguments."),
        )
        .arg(
            "timeout_s",
            seconds_arg("The longest wait in seconds (10 if not given)."),
        )
        .arg(
            "interval_ms",
            Arg::new(ArgType::Int)
                .min(10.0)
                .max(1000.0)
                .help("Time between polls (50 ms if not given)."),
        ),
        Arc::new(move |args| match weak.upgrade() {
            Some(api) => waits::until(&api, args),
            None => Err(failed("The control API has ended.")),
        }),
    );
    let weak = Arc::downgrade(api);
    let steps = Arc::new(parts.idle_steps.clone());
    let idle_steps = Arc::clone(&steps);
    api.register(
        "wait.idle",
        CallSpec::new(
            "Waits until the program has settled (the window's queued work done) {timeout_s?}.",
        )
        .waits()
        .timeout(LONG_TIMEOUT)
        .arg(
            "timeout_s",
            seconds_arg("The longest wait in seconds (10 if not given)."),
        ),
        Arc::new(move |args| match weak.upgrade() {
            Some(api) => waits::idle(&api, &idle_steps, args),
            None => Err(failed("The control API has ended.")),
        }),
    );
    // `wait: true` on a call runs the same settle.
    let weak = Arc::downgrade(api);
    api.set_idle_waiter(Arc::new(move |limit| match weak.upgrade() {
        Some(api) => Ok(Value::Bool(waits::settle(&api, &steps, limit))),
        None => Ok(Value::Bool(false)),
    }));

    // api.batch.
    let weak = Arc::downgrade(api);
    // The literal (`BATCH_CALL`) so the control API guard reads the name from this file.
    api.register(
        "api.batch",
        CallSpec::new(&format!(
            "Runs up to {BATCH_MAX} calls in order with no other caller in between \
             {{calls: [{{call, args}}], stop_on_error?}}: results, failed_at."
        ))
        .timeout(LONG_TIMEOUT)
        .arg(
            "calls",
            Arg::new(ArgType::List)
                .required()
                .help("The calls, each {\"call\": name, \"args\": {...}}."),
        )
        .arg(
            "stop_on_error",
            Arg::new(ArgType::Bool).help("true: the calls after the first error don't run."),
        ),
        Arc::new(move |args| {
            let api = weak
                .upgrade()
                .ok_or_else(|| failed("The control API has ended."))?;
            let calls = args
                .get("calls")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            api.batch(
                &calls,
                args.get("stop_on_error") == Some(&Value::Bool(true)),
            )
        }),
    );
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
        // The path is missing exactly when the dialog was cancelled.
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
/// reply when the program has no tray icon (the program's tray icon is `None`).
fn read_tray() -> Value {
    #[cfg(feature = "qt")]
    if let Some(state) = crate::tray_wiring::read().and_then(|t| serde_json::from_str(&t).ok()) {
        return state;
    }
    json!({"shown": false, "trayed": false, "tooltip": "", "menu": []})
}

// --- commands, command.run, profile.save -------------------------------------------------

/// The main window's `Backend` rules by name (main thread): the answer, or the call error it
/// raised.
pub(crate) trait MainWindowCalls: Send + Sync {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError>;
}

/// The `Backend` object at an address (the program's window).
pub(crate) struct BackendAt(pub(crate) usize);

impl MainWindowCalls for BackendAt {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        backend_call_at(self.0, name, args)
    }
}

/// A Backend call by name on the main window's rules (main thread): its answer, or the call
/// error it raised.
fn backend_call(p: &Parts, name: &str, args: &Value) -> Result<Value, CallError> {
    p.window.call(name, args)
}

/// [`backend_call`] for the `Backend` at `address`.
pub(crate) fn backend_call_at(
    address: usize,
    name: &str,
    args: &Value,
) -> Result<Value, CallError> {
    if address == 0 {
        return Err(CallError::new(
            "The program's window isn't ready yet. Wait a moment, then try again.",
            Code::NotReady,
        ));
    }
    let answer = gremlin_ui::backend_model::call_address(address, name, args);
    if let Some(ok) = answer.get("ok") {
        return Ok(ok.clone());
    }
    let error = &answer["error"];
    let message = error["message"].as_str().unwrap_or_default();
    let code = error["code"].as_str().unwrap_or_default();
    if code.is_empty() {
        let what = error["what"].as_str().unwrap_or("internal");
        return Err(failed(format!("{what}: {message}")));
    }
    Err(CallError::new(message, Code::from_text(code)))
}

/// `commands` (13 S17, S143): the menu commands, and beside them the open ids of the pages and
/// editors `window.open` takes, from their own list (they are never menu commands, so
/// `command.run` on one is `not_found`).
fn commands(p: &Parts) -> Result<Value, CallError> {
    let menu = backend_call(p, "command_list", &json!([]))?;
    let open_ids = backend_call(p, "open_id_list", &json!([]))?;
    Ok(json!({"commands": menu, "open_ids": open_ids}))
}

fn command_run(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    if !p.test_mode {
        // 6a (control API batch 2): the tray's "Turn displays off now" switches the user's real
        // monitors off, so it is not run through the API outside test mode.
        let id = args.get("id").and_then(Value::as_str).unwrap_or_default();
        let text = backend_call(p, "command_list", &json!([]))
            .ok()
            .and_then(|rows| {
                rows.as_array()?
                    .iter()
                    .find(|row| row["id"].as_str() == Some(id))
                    .and_then(|row| row["text"].as_str().map(str::to_owned))
            })
            .unwrap_or_default();
        if is_refused_command(id) || is_refused_command(&text) {
            return Err(CallError::new(DISPLAYS_OFF_REFUSED, Code::Refused));
        }
    }
    backend_call(p, "api_command_run", &json!([Value::Object(args.clone())]))
}

/// What `command.run` and `action.run` say about the command that turns the real displays off
/// (6a).
pub(crate) const DISPLAYS_OFF_REFUSED: &str =
    "Turning the displays off switches off the real monitors, so it runs in test mode only.";

/// The one refusal list (13 S104, S118): a command or action id, or its shown text, that is
/// refused through the API outside test mode ("Turn displays off now": letters and digits
/// only, any case). `command.run` and `action.run` both look here.
pub(crate) fn is_refused_command(name: &str) -> bool {
    let plain: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_lowercase();
    plain.contains("displaysoff") || plain.contains("displayoff")
}

/// The argument that saves without the unfinished boxes (13 S61; 04 S11 "Save without them").
pub(crate) const WITHOUT_UNFINISHED: &str = "without_unfinished";

/// `without_unfinished`'s declaration (`profile.save`, `program.exit`, `program.restart`,
/// `qml.debug.start`).
pub(crate) fn without_unfinished_arg() -> Arg {
    Arg::new(ArgType::Bool).help(
        "true: save without the unfinished boxes, as the window's \"Save without them\" does \
         (the answer's left_out names them).",
    )
}

/// `profile.save {without_unfinished?}` (13 S20, S61; 04 S11).
fn profile_save(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    save_checked(
        p,
        args.get(WITHOUT_UNFINISHED) == Some(&Value::Bool(true)),
        "The profile wasn't saved",
        "",
    )
}

/// Saves the open profile as `profile.save` does, after the window's question (04 S11): while
/// the save would leave unfinished boxes out it is `busy`, naming each ("<box name> in <control>
/// (<mode>): <first error>", the window's list, `unfinished_boxes`), and nothing is saved or
/// changed, unless `without` (the window's "Save without them"); the answer's `left_out` names
/// what was left out. `refused` opens the busy text and `other` adds the caller's other way out.
pub(crate) fn save_checked(
    p: &Parts,
    without: bool,
    refused: &str,
    other: &str,
) -> Result<Value, CallError> {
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
    let left_out: Vec<String> = backend_call(p, "unfinished_boxes", &json!([]))?
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if !left_out.is_empty() && !without {
        return Err(CallError::new(
            unfinished_text(&left_out, refused, other, "save"),
            Code::Busy,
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
            "The profile wasn't saved.".to_owned()
        } else {
            format!("The profile wasn't saved: {reason}")
        }));
    }
    Ok(json!({"profile": path, "saved": true, "left_out": left_out}))
}

/// The busy answer naming the unfinished boxes a save would leave out (13 S61).
pub(crate) fn unfinished_text(boxes: &[String], refused: &str, other: &str, verb: &str) -> String {
    let (count, them) = if boxes.len() == 1 {
        (
            "1 box isn't finished and would be left out".to_owned(),
            "it",
        )
    } else {
        (
            format!(
                "{} boxes aren't finished and would be left out",
                boxes.len()
            ),
            "them",
        )
    };
    let list: Vec<&str> = boxes
        .iter()
        .map(|b| b.trim().trim_end_matches('.'))
        .collect();
    format!(
        "{refused}: {count}: {}. Finish {them} first, or give without_unfinished: true to {verb} \
         without {them}{other}.",
        list.join("; ")
    )
}

// --- devices ---------------------------------------------------------------------------

/// `_device_id`: a device id in the Library's form (lower case, dashes, no braces), whether
/// DILL's upper-case text or a stored one ("" for none; text that isn't an id as it is).
fn device_id(raw: &str) -> String {
    let text = pytext::strip(raw);
    if text.is_empty() || text.eq_ignore_ascii_case("none") {
        return String::new();
    }
    python_uuid(text).map_or_else(|| text.to_owned(), uuid_text)
}

/// `_devices`: the devices plugged in now, then the other hardware the program knows (the open
/// profile's, saved module files), each once with `plugged_in`. Known rows without an id and
/// the built-in devices (`Can::LibraryDevice`: external devices only) are
/// not listed; an unplugged one's counts are null.
fn devices(p: &Parts) -> Result<Value, CallError> {
    let source = p.devices.clone().ok_or_else(|| {
        CallError::new(
            "The program's window isn't ready yet. Wait a moment, then try again.",
            Code::NotReady,
        )
    })?;
    let mut found: Vec<Value> = Vec::new();
    let mut plugged: HashSet<String> = HashSet::new();
    for dev in source.plugged() {
        let guid = device_id(&dev.live.guid);
        plugged.insert(stored_guid_key(&guid));
        // The one naming rule (02 S151), not the driver's name: a vJoy device reads "vJoy Device
        // N" and a renamed one its own name.
        let shown = source.shown_name(&guid);
        let shown = if shown.trim().is_empty() {
            dev.name.clone()
        } else {
            shown
        };
        found.push(json!({
            "name": shown,
            "label": shown,
            "guid": guid,
            "virtual": dev.live.is_virtual,
            "vjoy_id": if dev.live.is_virtual { json!(dev.live.vjoy_id) } else { Value::Null },
            "axes": dev.live.axis_count,
            "buttons": dev.live.button_count,
            "hats": dev.live.hat_count,
            "plugged_in": true,
        }));
    }
    let context = source.context();
    let text = |row: &Map<String, Value>, key: &str| {
        row.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    for row in source.known() {
        let guid = device_id(&text(&row, "guid"));
        let key = stored_guid_key(&guid);
        let name = text(&row, "name");
        let connected = row.get("connected").is_some_and(truthy);
        if connected || key.is_empty() || plugged.contains(&key) {
            continue;
        }
        // An external device only (03 S90b).
        if !can_kind(Can::LibraryDevice, context.device_kind(&guid, &name)) {
            continue;
        }
        plugged.insert(key);
        let label = text(&row, "label");
        found.push(json!({
            "name": name,
            "label": if label.is_empty() { name.clone() } else { label },
            "guid": guid,
            "virtual": Value::Null,
            "vjoy_id": Value::Null,
            "axes": Value::Null,
            "buttons": Value::Null,
            "hats": Value::Null,
            "plugged_in": false,
        }));
    }
    Ok(Value::Array(found))
}

// --- options ------------------------------------------------------------------------------

fn options_backend(p: &Parts) -> Result<Arc<dyn OptionsBackend>, CallError> {
    p.options.clone().ok_or_else(|| {
        CallError::new(
            "The program's window isn't ready yet. Wait a moment, then try again.",
            Code::NotReady,
        )
    })
}

fn key_text(key: &Key) -> String {
    format!("{}/{}/{}", key.0, key.1, key.2)
}

/// `_option_keys`: the settings Options shows that are stored settings: key -> (sidebar
/// section, group title), in Options' order.
pub(super) fn option_keys(p: &Parts, b: &dyn OptionsBackend) -> Vec<(Key, (String, String))> {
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
                format!("There's no Options setting named '{text}'. Run options.list to see them."),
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
        return Ok(live_value(b, key));
    }
    let stored = p
        .config
        .value(&key.0, &key.1, &key.2)
        .map_err(|e| fault(&e))?;
    Ok(shown_value(Some(b), key, props, stored))
}

/// A live setting's value as Options reads it (Start with Windows: Windows' own list).
pub(super) fn live_value(b: &dyn OptionsBackend, key: &Key) -> Value {
    json_of(&b.entry_value(key, EntryRole::Value))
}

/// A stored value (the setting's own or its registered default) as Options shows it: a choice
/// in its shown words, a path as text; a hat as the Options backend words it (its name
/// without one).
pub(super) fn shown_value(
    b: Option<&dyn OptionsBackend>,
    key: &Key,
    props: &Map<String, Value>,
    stored: Setting,
) -> Value {
    match stored {
        Setting::Bool(v) => json!(v),
        Setting::Int(v) => json!(v),
        Setting::Float(v) => json!(v),
        Setting::Text(text) => json!(layout::shown_choice(key, &text)),
        Setting::Path(text) => {
            let folder = props.get("is_folder").is_some_and(truthy);
            json!(if text == "." && !folder { "" } else { &text })
        }
        Setting::Json(v) => v,
        Setting::Hat(h) => b.map_or_else(
            || json!(h.name()),
            |b| json_of(&b.entry_value(key, EntryRole::Value)),
        ),
    }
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

/// The text of a number, as the control API has always shown it (`1`, `0.5`, `1.0`).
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

/// Whether `key` is HidHide's saved setup (6a): the "display/hidhide" settings (the cloak, the
/// list mode, the hidden devices, the programs, "controls HidHide") and "HidHide on start".
/// The program applies these to the real driver, so the API does not change them outside test
/// mode (the places the HidHide window remembers for itself stay open).
fn is_hidhide_setup(key: &str) -> bool {
    const PLACES: [&str; 4] = [
        "window-width",
        "window-height",
        "split-ratio",
        "pane-splits",
    ];
    let parts: Vec<&str> = key.split('/').map(str::trim).collect();
    match parts.as_slice() {
        ["display", "hidhide", name] => !PLACES.contains(name),
        ["global", "general", "hidhide-on-start"] => true,
        _ => false,
    }
}

fn option_set(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    if !p.test_mode && is_hidhide_setup(args.get("key").and_then(Value::as_str).unwrap_or_default())
    {
        return Err(CallError::new(
            "HidHide's saved setup changes what the real driver hides from your games, so it is \
             changed in the HidHide window only.",
            Code::Refused,
        ));
    }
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
    // When `change_setting` fails, the answer is the fault: the error's own text.
    let done = by_api(p, &title, "settings", || b.change_entry(&key, value));
    match done {
        Ok(true) => describe(p, &*b, &key, &place),
        Ok(false) => Err(failed(
            "The setting wasn't changed, because Windows keeps its own.",
        )),
        Err(error) => Err(fault(&error)),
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
                    "There's no trace category '{category}'. Choose one of: {}.",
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

/// `qt.log` (13 S54): the lines from marker `after` on.
fn qt_log_since(recent: &super::qt_log::Recent, after: usize) -> Value {
    let (lines, next, first) = recent.since(after);
    json!({"lines": lines, "next": next, "first": first})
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
    if which == "errors" {
        // Decision 5a: the errors view of the log call. The error lines among the system log's
        // last lines (LOG_LINES_MAX of them are scanned) and Qt's last messages.
        let path = log_calls::log_path(&dir, "system");
        let scanned = tail(&path, gremlin_core::control::LOG_LINES_MAX as usize);
        let (qt, next, _) = super::qt_log::recent().since(0);
        let health = crate::main_health::program_health().map(|h| h.count());
        let mut answer = log_calls::errors(scanned, qt, next, health, count);
        answer["file"] = json!(path.display().to_string());
        return Ok(answer);
    }
    if which == "trace" {
        // The trace's lines written before the call are on disk first (the writer's queue,
        // bounded; this call runs on the control thread, never the window's).
        gremlin_core::trace::global().file_sync();
    }
    let path = log_calls::log_path(&dir, which);
    Ok(json!({"file": path.display().to_string(), "lines": tail(&path, count)}))
}

mod events;
mod log_calls;
mod program_calls;
mod waits;

pub(crate) use events::{send_event, DeviceWatch, WindowWatch};
pub(crate) use program_calls::{iso_utc, real_unsaved, ProgramParts};

#[cfg(test)]
mod tests;
