// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window calls in the Rust program (13 S18, S25-S29, S38-S45; gap
//! RUST-WINDOW-TOOLS; includes `test.clipboard` / `test.fire_timers`). The rules and the Qt work
//! are `gremlin_ui::window_plumbing::tools` over `ui_shim/src/window_tools.cpp`, every call runs on
//! Qt's main thread through the API's main runner.
//!
//! `window.open` runs a main window command, or opens a page or editor by its open id (13 S143),
//! through the Backend's `command_list` / `run_command_id` and `open_id_list` / `run_open_id`
//! (by the address `register` is given); `window.close`, `window.press`, `window.type`,
//! `window.screenshot` and `window.read` (with or without details) are
//! `window_plumbing::tools::call` as well.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::control::{
    timeout_error, Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler,
};
use gremlin_core::device_class::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use gremlin_core::device_match::Candidate;
use gremlin_core::notices::MainThread;
use gremlin_ui::main_thread_qt::QtMainThread;
use gremlin_ui::window_plumbing::tools::{self, Command, Commands};
use gremlin_ui::window_plumbing::windows as cw;
use serde_json::{json, Map, Value};

use super::ctl_calls::DeviceSource;

/// The time each window call may take.
const WINDOW_TIMEOUT: Duration = Duration::from_secs(10);
/// `window.screenshot`'s.
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(30);

/// Runs main-thread calls on Qt's main thread: posted, then waited for within the time left.
pub(crate) fn set_qt_main_runner(api: &ControlApi) {
    api.set_main_runner(Box::new(
        |name: &str, handler: Handler, args: Map<String, Value>, left: Duration| {
            hop(&QtMainThread, left, move || handler(&args))
                .unwrap_or_else(|started| Err(timeout_error(name, left, started)))
        },
    ));
}

const PENDING: u8 = 0;
const STARTED: u8 = 1;
const DROPPED: u8 = 2;

/// Runs `job` once on the main thread and brings its answer back, waiting at most `left`
/// (at once when called on the main thread). A job the main thread hasn't started when the
/// caller gives up is dropped, never run late (S28): `Err(false)`. `Err(true)`: it started
/// and didn't finish in time (it may still finish; nobody reads its answer).
pub(crate) fn hop<T: Send + 'static>(
    main: &dyn MainThread,
    left: Duration,
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, bool> {
    if main.is_main() {
        return Ok(job());
    }
    let (send, answer) = mpsc::channel();
    let state = Arc::new(AtomicU8::new(PENDING));
    let mine = Arc::clone(&state);
    main.post(Box::new(move || {
        // The caller gave up first: the job is dropped.
        if mine
            .compare_exchange(PENDING, STARTED, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let _ = send.send(job());
    }));
    if let Ok(value) = answer.recv_timeout(left) {
        return Ok(value);
    }
    let dropped = state
        .compare_exchange(PENDING, DROPPED, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok();
    if dropped {
        return Err(false);
    }
    // It started: it may have just finished.
    answer.try_recv().map_err(|_| true)
}

/// One hop's limit: the main thread must pick the look up within this.
const HOP_LIMIT: Duration = Duration::from_secs(10);
/// `window.wait`'s call limit: its longest wait (13 S59: at most 30 s, one limit covering
/// everything; each look is clipped to the time left).
const WAIT_CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// `window.wait`: looks at the window every few milliseconds, each look one hop to Qt's main
/// thread within the time left, with real-time sleeps between (the program's clock is virtual
/// in test mode). The handler is a waiting call, not a main-thread call: neither the Qt thread
/// nor the API's one-call lock is held for the whole wait (H2, 13 S59).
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
        let elapsed = || u64::try_from((clock.monotonic() - began).as_millis()).unwrap_or(u64::MAX);
        let timed_out = |waited: u64| {
            let waiter = waiter.lock().unwrap_or_else(PoisonError::into_inner);
            let e = waiter.timeout_error(waited);
            CallError::new(e.text, Code::from_text(e.code))
        };
        loop {
            let left = look_limit(limit, elapsed());
            if left.is_zero() {
                return Err(timed_out(elapsed()));
            }
            let looking = Arc::clone(&waiter);
            let look = hop(&QtMainThread, left, move || {
                let mut waiter = looking.lock().unwrap_or_else(PoisonError::into_inner);
                waiter.poll(&tools::qt::QtSeam)
            });
            let waited = elapsed();
            match look {
                Ok(Ok(Some(mut answer))) => {
                    answer["waited_ms"] = json!(waited);
                    return Ok(answer);
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => return Err(CallError::new(e.text, Code::from_text(e.code))),
                // The look was dropped at the wait's own limit (it never ran, so the waiter is
                // free): the wait's timeout answer.
                Err(false) if waited >= limit => return Err(timed_out(waited)),
                Err(_) => {
                    return Err(CallError::new(
                        "The program's window thread did not answer a look in time.",
                        Code::Timeout,
                    ))
                }
            }
            if waited >= limit {
                return Err(timed_out(waited));
            }
            clock.sleep(Duration::from_millis(
                tools::WAIT_POLL_MS.min(limit - waited),
            ));
        }
    })
}

/// One look's limit: the wait's time left, at most a hop's.
fn look_limit(limit_ms: u64, waited_ms: u64) -> Duration {
    Duration::from_millis(limit_ms.saturating_sub(waited_ms)).min(HOP_LIMIT)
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

/// The main window's menu commands and open ids, through the Backend's own calls by name.
struct BackendCommands {
    backend: usize,
    /// The program's devices (the `devices` call's source); none until the window is ready.
    devices: Option<Arc<dyn DeviceSource>>,
}

impl BackendCommands {
    fn ask(&self, name: &str, args: &Value) -> Result<Value, cw::CallError> {
        let answer = gremlin_ui::backend_model::call_address(self.backend, name, args);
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

/// What `window.open` chooses from (13 S29, S143): the Backend's `command_list` rows as menu
/// commands, then its `open_id_list` rows (`{id, kind, args}`) as the page and editor open ids.
pub(crate) fn commands_of(menu: &Value, open_ids: &Value) -> Vec<Command> {
    let rows = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let text = |r: &Value, key: &str| r[key].as_str().unwrap_or("").to_owned();
    let strings = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let menu = rows(menu).into_iter().map(|r| Command {
        id: text(&r, "id"),
        window: r["window"].as_bool().unwrap_or(false),
        kind: String::new(),
        args: Vec::new(),
        optional: strings(&r["optional"]),
    });
    let opens = rows(open_ids).into_iter().map(|r| Command {
        id: text(&r, "id"),
        window: false,
        kind: text(&r, "kind"),
        args: strings(&r["args"]),
        optional: Vec::new(),
    });
    menu.chain(opens).collect()
}

impl Commands for BackendCommands {
    fn list(&self) -> Result<Vec<Command>, cw::CallError> {
        let menu = self.ask("command_list", &json!([]))?;
        let open_ids = self.ask("open_id_list", &json!([]))?;
        Ok(commands_of(&menu, &open_ids))
    }

    fn run(&self, row: &Command, args: &Map<String, Value>) -> Result<bool, cw::CallError> {
        let answer = if row.kind.is_empty() {
            // The arguments ride as JSON text, "" for none (Backend.run_command_id).
            let given = if args.is_empty() {
                String::new()
            } else {
                Value::Object(args.clone()).to_string()
            };
            self.ask("run_command_id", &json!([row.id, given]))?
        } else {
            self.ask("run_open_id", &json!([{"id": row.id, "args": args}]))?
        };
        Ok(answer.as_bool().unwrap_or(false))
    }

    fn devices(&self) -> Result<Vec<Candidate>, cw::CallError> {
        let source = self.devices.as_ref().ok_or(cw::CallError {
            text: "The program's window isn't ready yet. Wait a moment, then try again.".to_owned(),
            code: Code::NotReady.as_str(),
        })?;
        Ok(candidates_of(&super::ctl_calls::device_rows(
            source.as_ref(),
        )))
    }
}

/// The devices of the `devices` call's rows as the one device match reads them: each id with
/// its name and label, then the Keyboard and the Logical Device, which have no row there.
pub(crate) fn candidates_of(rows: &[Value]) -> Vec<Candidate> {
    let text = |r: &Value, k: &str| r[k].as_str().unwrap_or_default().to_owned();
    let mut out: Vec<Candidate> = rows
        .iter()
        .map(|r| Candidate {
            guid: text(r, "guid"),
            names: vec![text(r, "name"), text(r, "label")],
        })
        .collect();
    out.push(Candidate::new(UUID_KEYBOARD, &["Keyboard"]));
    out.push(Candidate::new(UUID_LOGICAL_DEVICE, &["Logical Device"]));
    out
}

/// `window.open` (13 S29) through the shared rules; its "... by API" line logged.
fn open(backend: usize, devices: Option<Arc<dyn DeviceSource>>) -> Handler {
    Arc::new(move |args: &Map<String, Value>| {
        let commands = BackendCommands {
            backend,
            devices: devices.clone(),
        };
        let done = tools::open_call(&commands, &Value::Object(args.clone()))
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
pub(crate) fn register(
    api: &ControlApi,
    program: &str,
    test_mode: bool,
    backend: usize,
    devices: Option<Arc<dyn DeviceSource>>,
) {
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
            "Opens a window by its menu command id, or a page or editor by its open id, {id, \
             args?}; answers when it shows (commands lists the ids).",
            WINDOW_TIMEOUT,
        )
        .arg(
            "id",
            Arg::new(ArgType::Str)
                .required()
                .help("a menu command id or an open id from commands"),
        )
        .arg(
            "args",
            Arg::new(ArgType::Object)
                .help("the arguments an open id needs (its args in open_ids), such as device"),
        )
        .wait_flag(),
        open(backend, devices),
    );
    api.register(
        "window.close",
        spec(
            "Closes a window {window} (not the main window).",
            WINDOW_TIMEOUT,
        )
        .arg("window", window_arg())
        .wait_flag(),
        tool("window.close", Arc::clone(&program)),
    );
    api.register(
        "window.read",
        spec(
            "A window's shown text, buttons, checks and fields {window}; the Binding Flow Editor also gives its chart as flowEditor.",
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
        .waits()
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
/// mode only).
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
        register(&api, "Program", true, 0, None);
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

    /// Fails on the old code (H2): `window.wait` was registered without `waits()` (it held
    /// the one-call lock for up to 41 s) and each look waited a whole 10 s hop whatever time
    /// was left.
    #[test]
    fn window_wait_is_a_waiting_call_with_looks_clipped_to_the_time_left() {
        let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
        register(&api, "Program", true, 0, None);
        assert!(api.is_waiting_call("window.wait"));
        // M18: window.open and window.close take `wait: true` (13 S64).
        let help = api.calls_list();
        for name in ["window.open", "window.close"] {
            let call = help
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["name"] == name)
                .unwrap();
            assert!(call["args"].get("wait").is_some(), "{name}");
        }
        assert_eq!(look_limit(30_000, 0), HOP_LIMIT);
        assert_eq!(look_limit(30_000, 29_900), Duration::from_millis(100));
        assert_eq!(look_limit(500, 900), Duration::ZERO);
    }

    /// A main thread that keeps the jobs posted to it until the test runs them.
    #[derive(Default)]
    struct Later(Mutex<Vec<Box<dyn FnOnce() + Send>>>);

    impl MainThread for Later {
        fn is_main(&self) -> bool {
            false
        }

        fn post(&self, job: Box<dyn FnOnce() + Send>) {
            self.0.lock().unwrap().push(job);
        }
    }

    /// Fails on the old code (S28): the posted job ran whenever the main thread got to it,
    /// also after its caller had given up (a late export, a late write).
    #[test]
    fn a_hop_the_main_thread_had_not_started_is_dropped() {
        let main = Later::default();
        let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mark = Arc::clone(&ran);
        let got = hop(&main, Duration::from_millis(20), move || {
            mark.store(true, Ordering::SeqCst);
        });
        assert_eq!(got, Err(false));
        let jobs: Vec<_> = main.0.lock().unwrap().drain(..).collect();
        for job in jobs {
            job();
        }
        assert!(!ran.load(Ordering::SeqCst));
    }

    /// Fails on the old code (S143, gap FT-OPENIDS-RUN): the open ids rode in the command list
    /// as rows of their own group. Now the menu rows are menu commands and the open ids come from
    /// their own list, with their kind and arguments, and a menu command (the Binding Flow Editor,
    /// 13 S162) carries the arguments it may be given (`optional`). Does not compile on the old
    /// code (`commands_of` is new).
    #[test]
    fn window_open_takes_the_menu_commands_then_the_open_ids_from_their_own_list() {
        let menu = json!([
            {"id": "tools.options", "text": "Options", "group": "Tools", "window": true},
            {"id": "file.save", "text": "Save Profile", "group": "File", "window": false},
            {"id": "tools.bindingFlowEditor", "text": "Binding Flow Editor", "group": "Tools",
             "window": true, "optional": ["device", "control", "mode"]},
        ]);
        let open_ids = json!([
            {"id": "page.keyboard", "kind": "page", "args": []},
            {"id": "editor.sensitivity", "kind": "editor", "args": ["device"]},
        ]);
        let command = |id: &str, window: bool, kind: &str, args: &[&str], optional: &[&str]| {
            let owned = |names: &[&str]| names.iter().map(|a| (*a).to_owned()).collect();
            Command {
                id: id.to_owned(),
                window,
                kind: kind.to_owned(),
                args: owned(args),
                optional: owned(optional),
            }
        };
        assert_eq!(
            commands_of(&menu, &open_ids),
            vec![
                command("tools.options", true, "", &[], &[]),
                command("file.save", false, "", &[], &[]),
                command(
                    "tools.bindingFlowEditor",
                    true,
                    "",
                    &[],
                    &["device", "control", "mode"]
                ),
                command("page.keyboard", false, "page", &[], &[]),
                command("editor.sensitivity", false, "editor", &["device"], &[]),
            ]
        );
        assert!(commands_of(&json!([]), &json!(null)).is_empty());
    }

    /// Fails on the old code (S143): `window.open` took no `args`.
    #[test]
    fn window_open_takes_args() {
        let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
        register(&api, "Program", true, 0, None);
        let help = api.calls_list();
        let call = help
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "window.open")
            .unwrap();
        assert!(call["args"].get("args").is_some());
    }
}
