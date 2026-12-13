// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window calls in the Rust program (13 S18, S25-S29, S38-S45; gap
//! RUST-WINDOW-TOOLS; Python `rust_install.register_window_api_calls` and `test_api`'s
//! `test.clipboard` / `test.fire_timers`). The rules and the Qt work are
//! `gremlin_ui::window_plumbing::tools` over `ui_shim/src/window_tools.cpp`, shared with the
//! Python program; every call runs on Qt's main thread through the API's main runner.
//!
//! `window.open` runs a main window command through the Backend's `command_list` /
//! `run_command_id` (by the address `register` is given); `window.close`, `window.press`,
//! `window.type`, `window.screenshot` and `window.read` (with or without details) are
//! `window_plumbing::tools::call` as well.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::control::{
    timeout_error, Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler,
};
use gremlin_core::notices::MainThread;
use gremlin_ui::main_thread_qt::QtMainThread;
use gremlin_ui::window_plumbing::tools::{self, Command, Commands, Seam};
use gremlin_ui::window_plumbing::windows as cw;
use serde_json::{json, Map, Value};

/// The time each window call may take (Python's `timeout_s`).
const WINDOW_TIMEOUT: Duration = Duration::from_secs(10);
/// `window.screenshot`'s.
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(30);

/// Runs main-thread calls on Qt's main thread: posted, then waited for within the time left.
pub(crate) fn set_qt_main_runner(api: &ControlApi) {
    api.set_main_runner(Box::new(
        |name: &str, handler: Handler, args: Map<String, Value>, left: Duration| {
            let main = QtMainThread;
            if main.is_main() {
                return handler(&args);
            }
            let (send, answer) = mpsc::channel();
            let started = Arc::new(AtomicBool::new(false));
            let began = Arc::clone(&started);
            main.post(Box::new(move || {
                began.store(true, Ordering::SeqCst);
                // The caller may have stopped waiting: then nobody reads the answer.
                let _ = send.send(handler(&args));
            }));
            answer
                .recv_timeout(left)
                .unwrap_or_else(|_| Err(timeout_error(name, left, started.load(Ordering::SeqCst))))
        },
    ));
}

fn window_arg() -> Arg {
    Arg::new(ArgType::Str)
        .required()
        .help("the window's shown title, any case")
}

fn button_arg() -> Arg {
    Arg::new(ArgType::Str)
        .choices(vec![json!("left"), json!("right"), json!("middle")])
        .help("left (default), right or middle")
}

/// One window tool (13 S38-S45) through the shared rules; its "... by API" line logged.
fn tool(name: &'static str, program: Arc<str>) -> Handler {
    Arc::new(move |args: &Map<String, Value>| {
        let done = tools::call(
            &tools::qt::QtSeam,
            name,
            &Value::Object(args.clone()),
            &program,
        )
        .map_err(|e| CallError::new(e.text, Code::from_text(e.code)))?;
        if let Some(line) = done.log {
            ::log::warn!(target: "system", "{line} by API");
        }
        Ok(done.result)
    })
}

/// `window.list`: every titled window, shown or not.
fn list(seam: &dyn Seam) -> Value {
    let all = seam
        .windows()
        .into_iter()
        .enumerate()
        .map(|(id, w)| cw::Win {
            id,
            title: w.title,
            visible: w.visible,
        })
        .collect();
    Value::Array(
        cw::titled(all)
            .into_iter()
            .map(|w| json!({"title": w.title, "visible": w.visible}))
            .collect(),
    )
}

/// The main window's menu commands, through the Backend's own calls by name.
struct BackendCommands(usize);

impl BackendCommands {
    fn ask(&self, name: &str, args: &Value) -> Result<Value, cw::CallError> {
        let answer = gremlin_ui::backend_model::call_address(self.0, name, args);
        if let Some(ok) = answer.get("ok") {
            return Ok(ok.clone());
        }
        let error = answer.get("error");
        let text = |k: &str| error.and_then(|e| e.get(k)).and_then(Value::as_str);
        Err(cw::CallError {
            text: text("message")
                .unwrap_or("The backend can't be reached.")
                .to_owned(),
            code: Code::from_text(text("code").unwrap_or("failed")).as_str(),
        })
    }
}

impl Commands for BackendCommands {
    fn list(&self) -> Result<Vec<Command>, cw::CallError> {
        let rows = self.ask("command_list", &json!([]))?;
        Ok(rows
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| Command {
                        id: r["id"].as_str().unwrap_or("").to_owned(),
                        window: r["window"].as_bool().unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    fn run(&self, id: &str) -> Result<bool, cw::CallError> {
        Ok(self
            .ask("run_command_id", &json!([id]))?
            .as_bool()
            .unwrap_or(false))
    }
}

/// `window.open` (13 S29) through the shared rules; its "... by API" line logged.
fn open(backend: usize) -> Handler {
    Arc::new(move |args: &Map<String, Value>| {
        let done = tools::open_call(&BackendCommands(backend), &Value::Object(args.clone()))
            .map_err(|e| CallError::new(e.text, Code::from_text(e.code)))?;
        if let Some(line) = done.log {
            ::log::warn!(target: "system", "{line} by API");
        }
        Ok(done.result)
    })
}

fn spec(summary: &str, timeout: Duration) -> CallSpec {
    CallSpec::new(summary).main_thread().timeout(timeout)
}

/// Registers the window calls (and in test mode `test.clipboard` and `test.fire_timers`).
/// `program` is the program's title (windows may be named by their title bar text);
/// `backend` the main window's `Backend` address (0: none, `window.open` is not ready).
pub(crate) fn register(api: &ControlApi, program: &str, test_mode: bool, backend: usize) {
    let program: Arc<str> = Arc::from(program);
    api.register(
        "window.list",
        spec(
            "Every window: title and whether it is shown.",
            WINDOW_TIMEOUT,
        ),
        Arc::new(|_| Ok(list(&tools::qt::QtSeam))),
    );
    api.register(
        "window.open",
        spec(
            "Opens a window by its menu command id {id} (commands lists them).",
            WINDOW_TIMEOUT,
        )
        .arg(
            "id",
            Arg::new(ArgType::Str)
                .required()
                .help("a menu command id from commands"),
        ),
        open(backend),
    );
    api.register(
        "window.close",
        spec(
            "Closes a window {window} (not the main window).",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg()),
        tool("window.close", Arc::clone(&program)),
    );
    api.register(
        "window.read",
        spec(
            "A window's shown text, buttons, checks and fields {window}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg(
            "details",
            Arg::new(ArgType::Bool).help(
                "also geometry, colour, focus, selection, tool tips, popups, values and named \
                 items (13 S42)",
            ),
        ),
        tool("window.read", Arc::clone(&program)),
    );
    api.register(
        "window.screenshot",
        spec("A PNG of one window {window, path}.", SCREENSHOT_TIMEOUT)
            .arg("window", window_arg())
            .arg(
                "path",
                Arg::new(ArgType::Str)
                    .required()
                    .help("the full path of a .png file"),
            ),
        tool("window.screenshot", Arc::clone(&program)),
    );
    api.register(
        "window.press",
        spec(
            "Presses a button {window, button} (text or objectName).",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg(
            "button",
            Arg::new(ArgType::Str)
                .required()
                .help("its text or objectName"),
        ),
        tool("window.press", Arc::clone(&program)),
    );
    api.register(
        "window.type",
        spec("Types into a field {window, field, text}.", WINDOW_TIMEOUT)
            .arg("window", window_arg())
            .arg(
                "field",
                Arg::new(ArgType::Str)
                    .required()
                    .help("its objectName or placeholder text"),
            )
            .arg(
                "text",
                Arg::new(ArgType::Str)
                    .required()
                    .allow_empty()
                    .help("the text; \"\" clears the field"),
            ),
        tool("window.type", Arc::clone(&program)),
    );
    api.register(
        "window.key",
        spec(
            "Presses keys in a window {window, keys, item?}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg(
            "keys",
            Arg::new(ArgType::Str)
                .required()
                .help("key names separated by spaces, e.g. \"Ctrl+F Esc\""),
        )
        .arg(
            "item",
            Arg::new(ArgType::Str).help("an item that takes the focus first"),
        ),
        tool("window.key", Arc::clone(&program)),
    );
    api.register(
        "window.click",
        spec(
            "Clicks an item or a point in a window {window, at, button?, count?}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg(
            "at",
            Arg::new(ArgType::Any)
                .required()
                .help("an item's objectName or text, or a point [x, y]"),
        )
        .arg("button", button_arg())
        .arg(
            "count",
            Arg::new(ArgType::Int)
                .min(1.0)
                .max(2.0)
                .help("1 (default) or 2 for a double click"),
        ),
        tool("window.click", Arc::clone(&program)),
    );
    api.register(
        "window.drag",
        spec(
            "Drags from one item or point to another {window, from, to, button?}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg(
            "from",
            Arg::new(ArgType::Any)
                .required()
                .help("an item or a point [x, y]"),
        )
        .arg(
            "to",
            Arg::new(ArgType::Any)
                .required()
                .help("an item or a point [x, y]"),
        )
        .arg("button", button_arg()),
        tool("window.drag", Arc::clone(&program)),
    );
    api.register(
        "window.resize",
        spec("Resizes a window {window, width, height}.", WINDOW_TIMEOUT)
            .arg("window", window_arg())
            .arg(
                "width",
                Arg::new(ArgType::Int)
                    .required()
                    .min(1.0)
                    .max(10000.0)
                    .help("pixels"),
            )
            .arg(
                "height",
                Arg::new(ArgType::Int)
                    .required()
                    .min(1.0)
                    .max(10000.0)
                    .help("pixels"),
            ),
        tool("window.resize", Arc::clone(&program)),
    );
    api.register(
        "window.set",
        spec(
            "Sets a combo box, spin box, slider or tab bar {window, item, value}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg(
            "item",
            Arg::new(ArgType::Str).required().help("its objectName"),
        )
        .arg(
            "value",
            Arg::new(ArgType::Any)
                .required()
                .help("an entry's text or index, or a number"),
        ),
        tool("window.set", Arc::clone(&program)),
    );
    if test_mode {
        register_test_calls(api, &program);
    }
}

/// `test.clipboard` and `test.fire_timers` (13 S45; test mode only; Python `test_api`).
fn register_test_calls(api: &ControlApi, program: &Arc<str>) {
    api.register(
        "test.clipboard",
        CallSpec::new(
            "Test mode: reads the program's clipboard, or sets it {text?}; off-screen window              system only.",
        )
        .main_thread()
        .arg(
            "text",
            Arg::new(ArgType::Str)
                .allow_empty()
                .help("The text to put on it."),
        ),
        tool("test.clipboard", Arc::clone(program)),
    );
    api.register(
        "test.fire_timers",
        CallSpec::new("Test mode: the window's running QML Timers fire now {window, timer?}.")
            .main_thread()
            .arg(
                "window",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The window's shown title."),
            )
            .arg(
                "timer",
                Arg::new(ArgType::Str).help("Only the Timer with this objectName."),
            ),
        tool("test.fire_timers", Arc::clone(program)),
    );
}
