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
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::control::{
    timeout_error, Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler,
};
use gremlin_core::notices::MainThread;
use gremlin_ui::main_thread_qt::QtMainThread;
use gremlin_ui::window_plumbing::tools::{self, Command, Commands};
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

/// Runs `job` once on Qt's main thread and brings its answer back, waiting at most `left`;
/// None when it did not run in time. (A hop of `window.wait`: the main thread is free between
/// two hops.)
fn on_main<T: Send + 'static>(
    left: Duration,
    job: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let main = QtMainThread;
    if main.is_main() {
        return Some(job());
    }
    let (send, answer) = mpsc::channel();
    main.post(Box::new(move || {
        let _ = send.send(job());
    }));
    answer.recv_timeout(left).ok()
}

/// One hop's limit: the main thread must pick the look up within this.
const HOP_LIMIT: Duration = Duration::from_secs(10);
/// `window.wait`'s call limit: its longest wait plus a hop.
const WAIT_CALL_TIMEOUT: Duration = Duration::from_secs(41);

/// `window.wait`: looks at the window every few milliseconds, each look one hop to Qt's main
/// thread, with real-time sleeps between (the program's clock is virtual in test mode). The
/// handler is not a main-thread call: the Qt thread is never held for the whole wait.
fn wait(program: Arc<str>) -> Handler {
    Arc::new(move |args: &Map<String, Value>| {
        let args = Value::Object(args.clone());
        let limit = tools::wait_timeout_ms(&args)
            .map_err(|e| CallError::new(e.text, Code::from_text(e.code)))?;
        let waiter = tools::Waiter::new(&args, &program)
            .map_err(|e| CallError::new(e.text, Code::from_text(e.code)))?;
        let waiter = Arc::new(Mutex::new(waiter));
        let clock = SystemClock;
        let began = clock.monotonic();
        loop {
            let looking = Arc::clone(&waiter);
            let look = on_main(HOP_LIMIT, move || {
                let mut waiter = looking.lock().unwrap_or_else(PoisonError::into_inner);
                waiter.poll(&tools::qt::QtSeam)
            });
            let waited = u64::try_from((clock.monotonic() - began).as_millis()).unwrap_or(u64::MAX);
            match look {
                Some(Ok(Some(mut answer))) => {
                    answer["waited_ms"] = json!(waited);
                    return Ok(answer);
                }
                Some(Ok(None)) => {}
                Some(Err(e)) => return Err(CallError::new(e.text, Code::from_text(e.code))),
                None => {
                    return Err(CallError::new(
                        "The program's window thread did not answer a look in time.",
                        Code::Timeout,
                    ))
                }
            }
            if waited >= limit {
                let waiter = waiter.lock().unwrap_or_else(PoisonError::into_inner);
                let e = waiter.timeout_error(waited);
                return Err(CallError::new(e.text, Code::from_text(e.code)));
            }
            clock.sleep(Duration::from_millis(
                tools::WAIT_POLL_MS.min(limit - waited),
            ));
        }
    })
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
            "Every window: title and whether it is shown; also each open popup (popup: true, in \
             window) (13 S53).",
            WINDOW_TIMEOUT,
        ),
        tool("window.list", Arc::clone(&program)),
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
                "also geometry, colour, focus, selection, tool tips, popups, values, named \
                 items, visible, opacity and a side panel's open and panelWidth (13 S42, S52)",
            ),
        ),
        tool("window.read", Arc::clone(&program)),
    );
    api.register(
        "window.screenshot",
        spec(
            "A PNG of one window, or of one item {window, path, item?, margin?}.",
            SCREENSHOT_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg("item", opt_str("an item (objectName or text) to cut out"))
        .arg(
            "margin",
            Arg::new(ArgType::Int).help("pixels around the item, 0-200 (with item)"),
        )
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
    register_batch1(api, &program);
    if test_mode {
        register_test_calls(api, &program);
    }
}

fn opt_str(help: &str) -> Arg {
    Arg::new(ArgType::Str).help(help)
}

fn opt_window(help: &str) -> Arg {
    opt_str(help)
}

/// Control API batch 1: `window.popups`, `menu.read`, `window.errors`, `window.find`,
/// `window.scroll` and `window.wait` (the last without the main-thread flag: it loops on the
/// API thread and hops).
fn register_batch1(api: &ControlApi, program: &Arc<str>) {
    api.register(
        "window.popups",
        spec(
            "Every open popup, menu and dialog with its entries {window?}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", opt_window("only this window (its shown title)")),
        tool("window.popups", Arc::clone(program)),
    );
    api.register(
        "menu.read",
        spec(
            "The open menus and their entries, or one QML Menu by its objectName {window?, menu?}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", opt_window("only this window (its shown title)"))
        .arg(
            "menu",
            opt_str("a Menu's objectName: read it even when it is closed"),
        ),
        tool("menu.read", Arc::clone(program)),
    );
    api.register(
        "window.errors",
        spec(
            "Qt warnings and QML errors since the program started (known harmless ones hidden) \
             {since?, clear?, all?, window?, component?, allow?}.",
            WINDOW_TIMEOUT,
        )
        .arg(
            "since",
            Arg::new(ArgType::Int)
                .min(0.0)
                .help("only messages after this number (the last answer's next)"),
        )
        .arg(
            "clear",
            Arg::new(ArgType::Bool).help("empty the list after reading it"),
        )
        .arg(
            "all",
            Arg::new(ArgType::Bool).help("also the known harmless messages"),
        )
        .arg(
            "window",
            opt_window("only messages that name this window's QML file or title"),
        )
        .arg(
            "component",
            opt_str("only messages naming this QML file (a part)"),
        )
        .arg(
            "allow",
            Arg::new(ArgType::List).help("more harmless texts for this call (parts of a line)"),
        ),
        tool("window.errors", Arc::clone(program)),
    );
    api.register(
        "window.find",
        spec(
            "Every shown item called {item} (objectName or text) with its position {window, item, by?, limit?}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg(
            "item",
            Arg::new(ArgType::Str)
                .required()
                .help("an objectName or the shown text"),
        )
        .arg(
            "by",
            Arg::new(ArgType::Str)
                .choices(vec![json!("name"), json!("text")])
                .help("only objectNames or only texts (default: names, else texts)"),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .min(1.0)
                .max(500.0)
                .help("at most this many (default 50)"),
        ),
        tool("window.find", Arc::clone(program)),
    );
    api.register(
        "window.scroll",
        spec(
            "Scrolls a list {window, item?, to?, by?, target?}.",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .arg(
            "item",
            opt_str("the list's objectName (default: the one around target, or the only one)"),
        )
        .arg(
            "to",
            Arg::new(ArgType::Str)
                .choices(vec![json!("top"), json!("bottom"), json!("item")])
                .help("top, bottom, or item (until target shows)"),
        )
        .arg(
            "by",
            Arg::new(ArgType::Any).help("pixels down (negative up), or \"page\" / \"-page\""),
        )
        .arg(
            "target",
            opt_str("an item that must show (its name or text)"),
        ),
        tool("window.scroll", Arc::clone(program)),
    );
    api.register(
        "window.wait",
        CallSpec::new(
            "Waits until a window shows an item or text, a popup, or a turned-on item, or an item is gone, or it stays still {window, item?, text?, popup?, enabled?, gone?, stable?, timeout_ms?}.",
        )
        .timeout(WAIT_CALL_TIMEOUT)
        .arg("window", window_arg())
        .arg("item", opt_str("an objectName or shown text that shows"))
        .arg("text", opt_str("a text (a part, any case) that shows anywhere"))
        .arg("popup", opt_str("a popup or menu name that is open"))
        .arg(
            "enabled",
            Arg::new(ArgType::Bool).help("with item: it is turned on (true) or off (false)"),
        )
        .arg(
            "gone",
            Arg::new(ArgType::Bool).help("the conditions turn false instead (no item: the window closes)"),
        )
        .arg(
            "stable",
            Arg::new(ArgType::Bool).help("and two looks 40 ms apart show the same"),
        )
        .arg(
            "timeout_ms",
            Arg::new(ArgType::Int)
                .min(1.0)
                .max(30_000.0)
                .help("at most this long (default 10000, longest 30000)"),
        ),
        wait(Arc::clone(program)),
    );
}

/// `test.clipboard`, `test.fire_timers`, `window.close_all` and `test.animations` (13 S45; test
/// mode only; Python `test_api`).
fn register_test_calls(api: &ControlApi, program: &Arc<str>) {
    api.register(
        "window.close_all",
        spec(
            "Test mode: closes every window but the main one; lists the ones that stayed (asking) and the popups still open.",
            WINDOW_TIMEOUT,
        ),
        tool("window.close_all", Arc::clone(program)),
    );
    api.register(
        "test.animations",
        spec(
            "Test mode: QML animations finish at once (default) or run again {off?}; set when the program starts.",
            WINDOW_TIMEOUT,
        )
        .arg(
            "off",
            Arg::new(ArgType::Bool).help("true (default): finish them; false: run them"),
        ),
        tool("test.animations", Arc::clone(program)),
    );
    // Animations are off from the start in test mode; GREMLIN_TEST_ANIMATIONS=1 keeps them.
    if std::env::var_os("GREMLIN_TEST_ANIMATIONS").is_none() {
        gremlin_ui_shim::window_tools_ffi::animations_set(true);
    }
    api.register(
        "test.clipboard",
        CallSpec::new(
            "Test mode: reads the program's clipboard, or sets it {text?}; off-screen window system only.",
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

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::SystemClock;

    /// Fails on the old code: `window.screenshot` declared only `window` and `path`, so the
    /// handler's `item` and `margin` were refused as `bad_args` before it ran (13 S81).
    #[test]
    fn screenshot_takes_item_and_margin() {
        let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
        register(&api, "Program", true, 0);
        let answer = api.dispatch(
            "window.screenshot",
            Some(&json!({"window": "Nothing", "path": "x.png", "item": "Save", "margin": 4})),
        );
        let code = answer.get("code").and_then(Value::as_str).unwrap_or("");
        assert_ne!(code, "bad_args", "{answer}");
        let calls = api.calls_list();
        let shot = calls
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "window.screenshot")
            .unwrap();
        assert!(shot["args"].get("item").is_some() && shot["args"].get("margin").is_some());
    }
}
