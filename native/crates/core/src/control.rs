// SPDX-License-Identifier: GPL-3.0-only

//! The control API's call layer, pure: the call registry with declared arguments, argument
//! checking, dispatch and its answers, the switch-off refusal, the request size limit, the
//! `API:` log line and `hello`. The call half of the control API
//! (spec 13 S9, S12, S24-S31); the pipe is served by the app. Held to
//! `test/golden_files/control_answers.json`. Each call's caller (a request's `client`, or
//! [`with_caller`] inside the program) and the observers told of every call after it ran
//! (the Trace tab's API row, 13 S138).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde_json::{Map, Value};

use crate::clock::Clock;
use crate::sync::lock;

use crate::py_repr::format_g;

/// The calls' version (`hello`, `endpoint.json`).
pub const PROTOCOL_VERSION: u64 = 2;
pub const OFF_TEXT: &str = "Control from other programs is off in Options \u{203a} General.";
pub const SWITCH_REFUSED_TEXT: &str =
    "Only the user can change this setting, in Options \u{203a} General.";
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;
pub const IDLE: Duration = Duration::from_secs(120);
pub const MAX_CONNECTIONS: usize = 4;
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
pub const LONG_TIMEOUT: Duration = Duration::from_secs(30);
pub const LOG_LINES_MAX: i64 = 2000;
/// The most calls one `api.batch` runs.
pub const BATCH_MAX: usize = 50;
/// The `api.batch` call's name (a batch inside a batch is refused).
pub const BATCH_CALL: &str = "api.batch";
/// The request field naming the calling program (13 S138): gremlin-ctl sends `gremlin-ctl`,
/// the MCP client `mcp`.
pub const CLIENT_KEY: &str = "client";
/// The longest `client` taken; a longer one, or one with other characters than a-z, 0-9, `:`
/// and `-`, counts as [`UNKNOWN_CALLER`].
pub const CLIENT_MAX: usize = 40;
/// The caller of a request without a good `client`.
pub const UNKNOWN_CALLER: &str = "unknown";
/// The caller of a call made inside the program without [`with_caller`].
pub const PROGRAM_CALLER: &str = "program";

/// The error code of an answer (S25); clients read it, not the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    BadArgs,
    UnknownCall,
    NotFound,
    NotReady,
    Refused,
    Busy,
    Timeout,
    TooLarge,
    Failed,
}

impl Code {
    pub const ALL: [Code; 9] = [
        Code::BadArgs,
        Code::UnknownCall,
        Code::NotFound,
        Code::NotReady,
        Code::Refused,
        Code::Busy,
        Code::Timeout,
        Code::TooLarge,
        Code::Failed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Code::BadArgs => "bad_args",
            Code::UnknownCall => "unknown_call",
            Code::NotFound => "not_found",
            Code::NotReady => "not_ready",
            Code::Refused => "refused",
            Code::Busy => "busy",
            Code::Timeout => "timeout",
            Code::TooLarge => "too_large",
            Code::Failed => "failed",
        }
    }

    /// The code named `text`; an unknown one counts as `Failed`.
    pub fn from_text(text: &str) -> Code {
        Code::ALL
            .into_iter()
            .find(|c| c.as_str() == text)
            .unwrap_or(Code::Failed)
    }
}

/// A call that cannot be done: its text is the answer's error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallError {
    pub text: String,
    pub code: Code,
    /// More fields of the error answer beside `error` and `code` (a save that failed still says
    /// what it left out).
    pub extra: Map<String, Value>,
}

impl CallError {
    pub fn new(text: impl Into<String>, code: Code) -> Self {
        Self {
            text: text.into(),
            code,
            extra: Map::new(),
        }
    }

    /// The same error with one more field in its answer.
    #[must_use]
    pub fn with(mut self, key: &str, value: Value) -> Self {
        self.extra.insert(key.to_owned(), value);
        self
    }

    pub fn failed(text: impl Into<String>) -> Self {
        Self::new(text, Code::Failed)
    }
}

/// The time-out answer: `started` says the work began on the main thread and may still finish.
pub fn timeout_error(name: &str, limit: Duration, started: bool) -> CallError {
    let secs = format_g(limit.as_secs_f64());
    let text = if started {
        format!("{name} took over {secs} s; it may still finish.")
    } else {
        format!("{name} took over {secs} s and wasn't done.")
    };
    CallError::new(text, Code::Timeout)
}

/// An argument's type and the words an error uses for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgType {
    Str,
    Int,
    Float,
    Bool,
    Object,
    List,
    Any,
}

impl ArgType {
    pub fn name(self) -> &'static str {
        match self {
            ArgType::Str => "str",
            ArgType::Int => "int",
            ArgType::Float => "float",
            ArgType::Bool => "bool",
            ArgType::Object => "object",
            ArgType::List => "list",
            ArgType::Any => "any",
        }
    }

    fn words(self) -> &'static str {
        match self {
            ArgType::Str => "text",
            ArgType::Int => "a whole number",
            ArgType::Float => "a number",
            ArgType::Bool => "true or false",
            ArgType::Object => "an object",
            ArgType::List => "a list",
            ArgType::Any => "any value",
        }
    }
}

/// One argument a call takes (S26): type, required, help line and limits checked before the
/// handler. A required text refuses "" unless `allow_empty`.
#[derive(Clone, Debug)]
pub struct Arg {
    pub kind: ArgType,
    pub required: bool,
    pub help: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub choices: Option<Vec<Value>>,
    pub allow_empty: bool,
}

impl Arg {
    pub fn new(kind: ArgType) -> Self {
        Self {
            kind,
            required: false,
            help: String::new(),
            min: None,
            max: None,
            choices: None,
            allow_empty: false,
        }
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn help(mut self, help: &str) -> Self {
        self.help = help.to_string();
        self
    }

    pub fn min(mut self, min: f64) -> Self {
        self.min = Some(min);
        self
    }

    pub fn max(mut self, max: f64) -> Self {
        self.max = Some(max);
        self
    }

    pub fn choices(mut self, choices: Vec<Value>) -> Self {
        self.choices = Some(choices);
        self
    }

    pub fn allow_empty(mut self) -> Self {
        self.allow_empty = true;
        self
    }

    /// What `help` lists. Whole-number limits are shown as integers.
    pub fn describe(&self) -> Value {
        let mut map = Map::new();
        map.insert("type".into(), self.kind.name().into());
        map.insert("required".into(), self.required.into());
        map.insert("help".into(), self.help.clone().into());
        map.insert("min".into(), limit_value(self.min));
        map.insert("max".into(), limit_value(self.max));
        map.insert(
            "choices".into(),
            self.choices.clone().map_or(Value::Null, Value::Array),
        );
        Value::Object(map)
    }
}

fn limit_value(limit: Option<f64>) -> Value {
    match limit {
        None => Value::Null,
        Some(x) if x.fract() == 0.0 && x.abs() < 9.0e15 => Value::from(x as i64),
        Some(x) => Value::from(x),
    }
}

/// A call's work: checked arguments in, a JSON result or a [`CallError`] out.
pub type Handler = Arc<dyn Fn(&Map<String, Value>) -> Result<Value, CallError> + Send + Sync>;

/// Runs a handler where the call must run (the app's main thread); gives `timeout_error`
/// when the time runs out. Arguments: call name, handler, checked arguments, time left.
pub type MainRunner = Box<
    dyn Fn(&str, Handler, Map<String, Value>, Duration) -> Result<Value, CallError> + Send + Sync,
>;

/// What a declared `wait: true` runs after its call (`wait.idle`'s rules): bounded by the time
/// given, real time; its answer (`true` when settled) goes in the call's result as `settled`
/// (13 S64).
pub type IdleWaiter = Arc<dyn Fn(Duration) -> Result<Value, CallError> + Send + Sync>;

/// The argument a call declares with [`CallSpec::wait_flag`].
pub const WAIT_ARG: &str = "wait";
/// The key a `wait: true` adds to the call's result (13 S64): `false` when the wait ran out.
pub const SETTLED_KEY: &str = "settled";

/// Work a call leaves for after its answer has been written (`program.exit`'s quit, 13 S61).
pub type AfterJob = Box<dyn FnOnce() + Send>;

/// One call as an observer is told of it, after it ran (13 S138): who made it, the call, its
/// arguments as given, the time it took and its result (`ok` or the error code, never the
/// answer's body).
pub struct CallSeen<'a> {
    pub caller: &'a str,
    pub call: &'a str,
    pub args: &'a Value,
    pub took: Duration,
    pub result: &'a str,
}

/// Told of each top-level call after it ran (see [`ControlApi::add_listening_observer`]).
pub type CallObserver = Arc<dyn Fn(&CallSeen<'_>) + Send + Sync>;

/// An observer's "is it listening now" check (see [`ControlApi::add_listening_observer`]).
pub type Listening = Arc<dyn Fn() -> bool + Send + Sync>;

/// One added observer and its listening check.
#[derive(Clone)]
struct Watcher {
    listening: Listening,
    observer: CallObserver,
}

impl Watcher {
    fn is_listening(&self) -> bool {
        (self.listening)()
    }
}

struct Call {
    handler: Handler,
    main_thread: bool,
    timeout: Duration,
    summary: String,
    args: Vec<(String, Arg)>,
    waits: bool,
    reads_when: Option<String>,
    wait_flag: bool,
    ends_program: bool,
}

/// What `register` takes besides the name and handler.
pub struct CallSpec {
    pub main_thread: bool,
    pub timeout: Duration,
    pub summary: String,
    pub args: Vec<(String, Arg)>,
    /// The call mostly waits (`wait.*`, a plugin's answer): it runs without the one-call lock,
    /// so other calls go on meanwhile (decision 1a).
    pub waits: bool,
    /// The call only reads: `wait.until` may poll it.
    pub reads: bool,
    /// The call only reads when this argument is true (`session.replay {status: true}`):
    /// `wait.until` may poll it with that argument.
    pub reads_when: Option<String>,
    /// The call takes `wait: true` (S-wait flag): after it, the program settles (`wait.idle`).
    pub wait_flag: bool,
    /// The call ends the program (`program.exit`): inside `api.batch` only as the last call.
    pub ends_program: bool,
}

impl CallSpec {
    pub fn new(summary: &str) -> Self {
        Self {
            main_thread: false,
            timeout: DEFAULT_TIMEOUT,
            summary: summary.to_string(),
            args: Vec::new(),
            waits: false,
            reads: false,
            reads_when: None,
            wait_flag: false,
            ends_program: false,
        }
    }

    pub fn main_thread(mut self) -> Self {
        self.main_thread = true;
        self
    }

    /// The call mostly waits: it does not hold the one-call lock (1a). Its handler must not
    /// need other calls kept out (it reads, or calls through [`ControlApi::poll`]).
    pub fn waits(mut self) -> Self {
        self.waits = true;
        self
    }

    /// The call only reads; `wait.until` may poll it.
    pub fn reads(mut self) -> Self {
        self.reads = true;
        self
    }

    /// The call only reads when the bool argument `arg` is true; `wait.until` may poll it
    /// with that argument (13 S148: `session.replay {status: true}`).
    pub fn reads_when(mut self, arg: &str) -> Self {
        self.reads_when = Some(arg.to_string());
        self
    }

    /// Declares the optional `wait` argument: `wait: true` settles the program after the call
    /// (the idle waiter, without the one-call lock) and adds `settled` to the result (13 S64).
    pub fn wait_flag(mut self) -> Self {
        self.wait_flag = true;
        self.args.push((
            WAIT_ARG.to_string(),
            Arg::new(ArgType::Bool)
                .help("true: answer once the program has settled after the call (wait.idle)."),
        ));
        self
    }

    /// The call ends the program: `api.batch` takes it only as its last call (M11), so no
    /// call is left to run after the quit has started.
    pub fn ends_program(mut self) -> Self {
        self.ends_program = true;
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn arg(mut self, name: &str, arg: Arg) -> Self {
        self.args.push((name.to_string(), arg));
        self
    }
}

thread_local! {
    // The running call's deadline on the clock's monotonic scale.
    static DEADLINE: Cell<Option<Duration>> = const { Cell::new(None) };
    // This thread holds the one-call lock (a call or a batch is running on it).
    static HOLDING: Cell<bool> = const { Cell::new(false) };
    // A batch is running on this thread (a batch inside it is refused).
    static IN_BATCH: Cell<bool> = const { Cell::new(false) };
    // How deep this thread is in `dispatch` (a batch's calls are one deeper).
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    // This thread is answering a served request: the after-answer work waits for `answered`.
    static SERVING: Cell<bool> = const { Cell::new(false) };
    // The after-answer work of the answer this thread is giving.
    static AFTER: RefCell<Vec<AfterJob>> = const { RefCell::new(Vec::new()) };
    // Who makes the calls on this thread (13 S138); none: the program itself.
    static CALLER: RefCell<Option<String>> = const { RefCell::new(None) };
    // The observers are being told of a call on this thread (a call they make isn't told).
    static OBSERVING: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` with `caller` as the caller of the calls it makes on this thread (13 S138): the
/// plugin host names a plugin `plugin:<name>`. The caller before comes back after, also when
/// `f` panics.
pub fn with_caller<R>(caller: &str, f: impl FnOnce() -> R) -> R {
    let before = CALLER.with(|c| c.replace(Some(caller.to_string())));
    let _restore = CallerRestore(before);
    f()
}

/// The caller of the calls on this thread: a request's `client`, what [`with_caller`] set,
/// else [`PROGRAM_CALLER`].
pub fn current_caller() -> String {
    CALLER
        .with(|c| c.borrow().clone())
        .unwrap_or_else(|| PROGRAM_CALLER.to_string())
}

/// Puts the caller before [`with_caller`] back when it ends.
struct CallerRestore(Option<String>);

impl Drop for CallerRestore {
    fn drop(&mut self) {
        let before = self.0.take();
        // `try_with`: the thread may be ending.
        let _ = CALLER.try_with(|c| *c.borrow_mut() = before);
    }
}

/// A request's `client`: 1 to [`CLIENT_MAX`] characters of a-z, 0-9, `:` and `-`; anything
/// else, or none, is [`UNKNOWN_CALLER`].
fn client_name(value: Option<&Value>) -> &str {
    let good = |name: &str| {
        (1..=CLIENT_MAX).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b':' || b == b'-')
    };
    match value.and_then(Value::as_str) {
        Some(name) if good(name) => name,
        _ => UNKNOWN_CALLER,
    }
}

/// The control API's calls and the way they run.
pub struct ControlApi {
    calls: Mutex<BTreeMap<String, Arc<Call>>>,
    busy: Mutex<bool>,
    freed: Condvar,
    clock: Arc<dyn Clock>,
    allowed: Box<dyn Fn() -> bool + Send + Sync>,
    // Shared so a call takes a copy and lets the lock go before it waits (H3).
    main_runner: Mutex<Option<Arc<MainRunner>>>,
    reads: Mutex<BTreeSet<String>>,
    idle_waiter: Mutex<Option<IdleWaiter>>,
    // After-answer work a handler left (it may run on the main thread); the call's own thread
    // takes it while it still holds the one-call lock.
    after: Mutex<Vec<AfterJob>>,
    observers: Mutex<Vec<Watcher>>,
    // An observer was added: a call's one check while there is none.
    observed: AtomicBool,
}

impl ControlApi {
    /// `allowed` reads the Options switch; `program_version` is what `hello` reports.
    pub fn new(
        clock: Arc<dyn Clock>,
        allowed: impl Fn() -> bool + Send + Sync + 'static,
        program_version: &str,
    ) -> Arc<Self> {
        let api = Arc::new(Self {
            calls: Mutex::new(BTreeMap::new()),
            busy: Mutex::new(false),
            freed: Condvar::new(),
            clock,
            allowed: Box::new(allowed),
            main_runner: Mutex::new(None),
            reads: Mutex::new(BTreeSet::new()),
            idle_waiter: Mutex::new(None),
            after: Mutex::new(Vec::new()),
            observers: Mutex::new(Vec::new()),
            observed: AtomicBool::new(false),
        });
        let version = program_version.to_string();
        api.register(
            "hello",
            CallSpec::new("The API and program versions."),
            Arc::new(move |_| {
                let mut map = Map::new();
                map.insert("version".into(), PROTOCOL_VERSION.into());
                map.insert("program_version".into(), version.clone().into());
                Ok(Value::Object(map))
            }),
        );
        let weak = Arc::downgrade(&api);
        api.register(
            "help",
            CallSpec::new("Every call with its arguments."),
            Arc::new(move |_| Ok(weak.upgrade().map_or(Value::Null, |a| a.calls_list()))),
        );
        api
    }

    /// Sets how main-thread calls run (without one they run on the calling thread).
    pub fn set_main_runner(&self, runner: MainRunner) {
        *lock(&self.main_runner) = Some(Arc::new(runner));
    }

    /// Sets what a call's `wait: true` runs after it (`wait.idle`'s rules).
    pub fn set_idle_waiter(&self, waiter: IdleWaiter) {
        *lock(&self.idle_waiter) = Some(waiter);
    }

    /// Adds an observer told of every top-level call after it ran (13 S138: the API row, a
    /// recording), on the calling thread, outside the one-call lock, before the after-answer
    /// work. It must not wait; a call it makes is not told to the observers. With none, a
    /// call does one check and reads no clock. `listening` checks whether the observer
    /// listens now (13 S138, 01 S225): a call is timed and told only when some observer
    /// listens, and only listening observers are told. The check must be quick and must
    /// not wait.
    pub fn add_listening_observer(&self, listening: Listening, observer: CallObserver) {
        self.push_watcher(Watcher {
            listening,
            observer,
        });
    }

    fn push_watcher(&self, watcher: Watcher) {
        lock(&self.observers).push(watcher);
        self.observed.store(true, Ordering::Release);
    }

    /// True when at least one observer listens now.
    fn any_listening(&self) -> bool {
        lock(&self.observers).iter().any(Watcher::is_listening)
    }

    /// The clock the calls' limits are on (real time in the program, also in test mode).
    pub fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.clock)
    }

    /// Adds a call; a second one with the same name replaces the first.
    pub fn register(&self, name: &str, spec: CallSpec, handler: Handler) {
        {
            let mut reads = lock(&self.reads);
            if spec.reads {
                reads.insert(name.to_string());
            } else {
                reads.remove(name);
            }
        }
        let call = Call {
            handler,
            main_thread: spec.main_thread,
            timeout: spec.timeout,
            summary: spec.summary,
            args: spec.args,
            waits: spec.waits,
            reads_when: spec.reads_when,
            wait_flag: spec.wait_flag,
            ends_program: spec.ends_program,
        };
        lock(&self.calls).insert(name.to_string(), Arc::new(call));
    }

    /// Marks calls registered elsewhere as read-only (`wait.until` may poll them); unknown
    /// names are ignored.
    pub fn mark_reads(&self, names: &[&str]) {
        let calls = lock(&self.calls);
        let mut reads = lock(&self.reads);
        for name in names {
            if calls.contains_key(*name) {
                reads.insert((*name).to_string());
            }
        }
    }

    /// Whether `name` is a registered read-only call.
    pub fn is_read(&self, name: &str) -> bool {
        // One lock at a time: `mark_reads` takes `calls` then `reads`, so holding `reads`
        // while taking `calls` here could deadlock against it.
        let read = lock(&self.reads).contains(name);
        let known = lock(&self.calls).contains_key(name);
        read && known
    }

    /// Whether `name` called with `args` only reads: a read-only call, or one whose
    /// [`reads_when`](CallSpec::reads_when) argument is true in `args`.
    pub fn reads_with(&self, name: &str, args: Option<&Value>) -> bool {
        if self.is_read(name) {
            return true;
        }
        let key = lock(&self.calls)
            .get(name)
            .and_then(|call| call.reads_when.clone());
        key.is_some_and(|key| args.and_then(|a| a.get(&key)) == Some(&Value::Bool(true)))
    }

    /// Whether `name` is a registered call.
    pub fn has_call(&self, name: &str) -> bool {
        lock(&self.calls).contains_key(name)
    }

    /// Whether `name` is a registered call that waits (runs without the one-call lock).
    pub fn is_waiting_call(&self, name: &str) -> bool {
        lock(&self.calls).get(name).is_some_and(|c| c.waits)
    }

    /// Every call, by name: `[{"name", "summary", "args": {name: {...}}}]`.
    pub fn calls_list(&self) -> Value {
        let calls = lock(&self.calls);
        let items = calls.iter().map(|(name, call)| {
            let mut args = Map::new();
            for (key, arg) in &call.args {
                args.insert(key.clone(), arg.describe());
            }
            let mut map = Map::new();
            map.insert("name".into(), name.clone().into());
            map.insert("summary".into(), call.summary.clone().into());
            map.insert("args".into(), Value::Object(args));
            Value::Object(map)
        });
        Value::Array(items.collect())
    }

    /// Time left before the running call's limit (`default` outside a call).
    pub fn time_left(&self, default: Duration) -> Duration {
        match DEADLINE.with(Cell::get) {
            None => default,
            Some(deadline) => deadline.saturating_sub(self.clock.monotonic()),
        }
    }

    /// Runs one call; returns the answer `{"ok": true, "result"}` or `{"ok": false, "error",
    /// "code"}`. Never fails. With the switch off nothing runs. Logs the call (S8) and, at the
    /// top level, tells the observers (S138).
    pub fn dispatch(&self, call: &str, args: Option<&Value>) -> Value {
        self.dispatch_logged(call, args, true)
    }

    /// One call as [`dispatch`](Self::dispatch) runs it, without its log line: what a waiting
    /// call (`wait.until`) polls with. The switch, the argument check and the one-call lock
    /// apply as for any call; the poll keeps to `limit` (the wait's own time left), not only
    /// to the polled call's own limit.
    pub fn poll(&self, call: &str, args: Option<&Value>, limit: Duration) -> Value {
        let outer = DEADLINE.with(Cell::get);
        let bound = self.clock.monotonic() + limit;
        DEADLINE.with(|d| d.set(Some(outer.map_or(bound, |o| o.min(bound)))));
        let reply = self.dispatch_logged(call, args, false);
        DEADLINE.with(|d| d.set(outer));
        reply
    }

    fn dispatch_logged(&self, call: &str, args: Option<&Value>, logged: bool) -> Value {
        // S138: only a logged top-level call is told (a batch's calls and polls are inside
        // one); with no observer, the first load is the one check.
        let told = self.observed.load(Ordering::Acquire)
            && logged
            && DEPTH.with(Cell::get) == 0
            && !OBSERVING.with(Cell::get)
            && self.any_listening();
        let started = told.then(|| self.clock.monotonic());
        DEPTH.with(|d| d.set(d.get() + 1));
        let reply = self.dispatch_inner(call, args, logged);
        let depth = DEPTH.with(|d| {
            d.set(d.get().saturating_sub(1));
            d.get()
        });
        if let Some(started) = started {
            self.tell_observers(call, args, started, &reply);
        }
        // Not served (a caller in the program): the answer is in the caller's hands now.
        if depth == 0 && !SERVING.with(Cell::get) {
            run_after_answer();
        }
        reply
    }

    /// Tells each observer of one finished call (S138), outside the one-call lock (the call
    /// let it go). A panicking observer is logged; the answer stands.
    fn tell_observers(&self, call: &str, args: Option<&Value>, started: Duration, reply: &Value) {
        let took = self.clock.monotonic().saturating_sub(started);
        let empty = Value::Object(Map::new());
        let args = match args {
            None | Some(Value::Null) => &empty,
            Some(other) => other,
        };
        let result = if reply.get("ok") == Some(&Value::Bool(true)) {
            "ok"
        } else {
            reply
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or(Code::Failed.as_str())
        };
        let caller = current_caller();
        let seen = CallSeen {
            caller: &caller,
            call,
            args,
            took,
            result,
        };
        let observers: Vec<Watcher> = lock(&self.observers).clone();
        OBSERVING.with(|o| o.set(true));
        for watcher in observers.into_iter().filter(Watcher::is_listening) {
            let observer = watcher.observer;
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| observer(&seen))) {
                let text = panic_text(panic.as_ref());
                ::log::error!(target: "system", "API: a call observer failed: {text}");
            }
        }
        OBSERVING.with(|o| o.set(false));
    }

    fn dispatch_inner(&self, call: &str, args: Option<&Value>, logged: bool) -> Value {
        let empty = Value::Object(Map::new());
        let args = match args {
            None | Some(Value::Null) => &empty,
            Some(other) => other,
        };
        let reply = if !(self.allowed)() {
            error_answer(OFF_TEXT, Code::Refused)
        } else if let Value::Object(map) = args {
            let entry = lock(&self.calls).get(call).cloned();
            match entry {
                None => error_answer(
                    &format!("No call '{call}' (the call 'help' lists them)."),
                    Code::UnknownCall,
                ),
                Some(entry) => self.run(call, &entry, map),
            }
        } else {
            error_answer("The request's args is an object.", Code::BadArgs)
        };
        if logged {
            if let Some(line) = log_line(call, args, &reply) {
                ::log::warn!(target: "system", "{line}");
            }
        }
        reply
    }

    /// One call: the lock rules are (1a) a call takes the one-call lock unless it waits or
    /// this thread holds it already (a batch); a waiting call inside a batch runs with the
    /// batch's lock let go. A call inside a batch keeps to the batch's time.
    fn run(&self, name: &str, entry: &Call, args: &Map<String, Value>) -> Value {
        let outer = DEADLINE.with(Cell::get);
        let now = self.clock.monotonic();
        let own = now + entry.timeout;
        let deadline = outer.map_or(own, |o| own.min(o));
        let checked = match checked_args(name, &entry.args, args) {
            Ok(checked) => checked,
            Err(error) => return error_answer_for(&error),
        };
        let held = HOLDING.with(Cell::get);
        let take = !entry.waits && !held;
        if take {
            if !self.acquire(deadline.saturating_sub(now)) {
                return error_answer("Busy with another call; try again.", Code::Busy);
            }
            HOLDING.with(|h| h.set(true));
        }
        DEADLINE.with(|d| d.set(Some(deadline)));
        let work = || {
            catch_unwind(AssertUnwindSafe(|| {
                let result = self.call_handler(name, entry, &checked, deadline)?;
                self.wait_after(entry, &checked, result)
            }))
        };
        let outcome = if entry.waits && held {
            self.unlocked(work)
        } else {
            work()
        };
        DEADLINE.with(|d| d.set(outer));
        if HOLDING.with(Cell::get) {
            // Under the one-call lock the after-answer work is this call's (M11).
            let jobs = std::mem::take(&mut *lock(&self.after));
            AFTER.with(|a| a.borrow_mut().extend(jobs));
        }
        if take && HOLDING.with(Cell::get) {
            HOLDING.with(|h| h.set(false));
            self.release();
        }
        match outcome {
            Ok(Ok(result)) => ok_answer(result),
            Ok(Err(error)) => error_answer_for(&error),
            Err(panic) => {
                let text = panic_text(panic.as_ref());
                ::log::error!(target: "system", "API: {name} failed: {text}");
                error_answer(&format!("Panic: {text}"), Code::Failed)
            }
        }
    }

    fn call_handler(
        &self,
        name: &str,
        entry: &Call,
        checked: &Map<String, Value>,
        deadline: Duration,
    ) -> Result<Value, CallError> {
        if entry.main_thread {
            // A copy of the runner: its lock is let go before the wait (H3), so another
            // caller's main-thread hop (`program.ping`) never queues behind this one.
            let runner = lock(&self.main_runner).clone();
            if let Some(runner) = runner {
                let left = deadline.saturating_sub(self.clock.monotonic());
                return runner(name, entry.handler.clone(), checked.clone(), left);
            }
        }
        (entry.handler)(checked)
    }

    /// `wait: true` on a call that declares it: the idle waiter runs with the one-call lock let
    /// go, bounded by the call's time left; its answer is the result's `settled` (13 S64). A
    /// result that isn't an object comes back as `{result, settled}`, so the wait's outcome is
    /// never lost.
    fn wait_after(
        &self,
        entry: &Call,
        checked: &Map<String, Value>,
        result: Value,
    ) -> Result<Value, CallError> {
        if !entry.wait_flag || checked.get(WAIT_ARG) != Some(&Value::Bool(true)) {
            return Ok(result);
        }
        let waiter = lock(&self.idle_waiter).clone();
        let settled = match waiter {
            None => Value::Bool(false),
            // The call itself was done: a program that didn't settle in time answers
            // `settled: false`, not an error.
            Some(waiter) => {
                let left = self.time_left(DEFAULT_TIMEOUT);
                self.unlocked(|| waiter(left)).unwrap_or(Value::Bool(false))
            }
        };
        let mut map = match result {
            Value::Object(map) => map,
            other => {
                let mut map = Map::new();
                map.insert("result".into(), other);
                map
            }
        };
        map.insert(SETTLED_KEY.into(), settled);
        Ok(Value::Object(map))
    }

    /// Runs `f` with the one-call lock let go when this thread holds it (1a: a call that waits
    /// lets other calls run), then takes it back within the running call's time left. When it
    /// can't be taken back the thread no longer holds it, and the calls after (a batch's) take
    /// it each for themselves.
    pub fn unlocked<T>(&self, f: impl FnOnce() -> T) -> T {
        if !HOLDING.with(Cell::get) {
            return f();
        }
        HOLDING.with(|h| h.set(false));
        self.release();
        let out = f();
        if self.acquire(self.time_left(DEFAULT_TIMEOUT)) {
            HOLDING.with(|h| h.set(true));
        }
        out
    }

    /// Runs `handler` on the main thread through the main runner (on this thread without one),
    /// waiting at most `limit`: a waiting call's short hop to the main thread.
    pub fn on_main(
        &self,
        name: &str,
        handler: Handler,
        args: Map<String, Value>,
        limit: Duration,
    ) -> Result<Value, CallError> {
        // A copy of the runner, its lock let go before the wait (H3).
        let runner = lock(&self.main_runner).clone();
        match runner {
            Some(runner) => runner(name, handler, args, limit),
            None => handler(&args),
        }
    }

    /// `api.batch`: the calls in order on this thread under one hold of the one-call lock
    /// (taken by the batch call itself), each logged and gated as on its own; a batch inside a
    /// batch is refused. `{results: [answer...], failed_at?}`; with `stop_on_error` the calls
    /// after the first error don't run.
    pub fn batch(&self, calls: &[Value], stop_on_error: bool) -> Result<Value, CallError> {
        if calls.len() > BATCH_MAX {
            return Err(CallError::new(
                format!("{BATCH_CALL} takes at most {BATCH_MAX} calls."),
                Code::BadArgs,
            ));
        }
        let mut requests = Vec::new();
        for (i, item) in calls.iter().enumerate() {
            let call = item
                .get("call")
                .and_then(Value::as_str)
                .filter(|c| !c.is_empty());
            let Some(call) = call.filter(|_| item.is_object()) else {
                return Err(CallError::new(
                    format!(
                        "{BATCH_CALL}: call {} is {{\"call\": name, \"args\": {{}}}}.",
                        i + 1
                    ),
                    Code::BadArgs,
                ));
            };
            if call == BATCH_CALL {
                return Err(CallError::new(
                    format!("{BATCH_CALL} can't hold another {BATCH_CALL}."),
                    Code::BadArgs,
                ));
            }
            requests.push((call.to_string(), item.get("args").cloned()));
        }
        // A call that ends the program only as the last one (M11): nothing is left to run
        // once the quit has started.
        let ends = |call: &str| lock(&self.calls).get(call).is_some_and(|c| c.ends_program);
        if let Some((call, _)) = requests.iter().rev().skip(1).find(|(call, _)| ends(call)) {
            return Err(CallError::new(
                format!("{BATCH_CALL}: {call} can only be the last call."),
                Code::BadArgs,
            ));
        }
        if IN_BATCH.with(Cell::get) {
            return Err(CallError::new(
                format!("{BATCH_CALL} can't hold another {BATCH_CALL}."),
                Code::BadArgs,
            ));
        }
        IN_BATCH.with(|b| b.set(true));
        let mut results = Vec::new();
        let mut failed_at = Value::Null;
        for (i, (call, args)) in requests.iter().enumerate() {
            let answer = if self.time_left(DEFAULT_TIMEOUT).is_zero() {
                error_answer(&format!("{BATCH_CALL} ran out of time."), Code::Timeout)
            } else {
                self.dispatch(call, args.as_ref())
            };
            let bad = answer.get("ok") != Some(&Value::Bool(true));
            results.push(answer);
            if bad && failed_at.is_null() {
                failed_at = Value::from(i);
                if stop_on_error {
                    break;
                }
            }
        }
        IN_BATCH.with(|b| b.set(false));
        let mut map = Map::new();
        map.insert("results".into(), Value::Array(results));
        map.insert("failed_at".into(), failed_at);
        Ok(Value::Object(map))
    }

    /// One call at a time: waits up to `timeout` for the one running.
    fn acquire(&self, timeout: Duration) -> bool {
        let guard = lock(&self.busy);
        let (mut guard, _) = self
            .freed
            .wait_timeout_while(guard, timeout, |busy| *busy)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *guard {
            return false;
        }
        *guard = true;
        true
    }

    fn release(&self) {
        *lock(&self.busy) = false;
        self.freed.notify_one();
    }

    /// One request (a frame's JSON object) to its answer. The server calls
    /// [`answered`](Self::answered) once it has written the answer (or failed to): the work a
    /// call left for after its answer (`program.exit`'s quit) runs then. The request's
    /// `client` is the caller of its call (13 S138; none: [`UNKNOWN_CALLER`]).
    pub fn handle_request(&self, request: &Value) -> Value {
        let stale = AFTER.with(|a| std::mem::take(&mut *a.borrow_mut()));
        if !stale.is_empty() {
            ::log::warn!(target: "system", "API: work left after an unwritten answer was dropped");
        }
        SERVING.with(|s| s.set(true));
        let caller = client_name(request.get(CLIENT_KEY));
        let reply = with_caller(caller, || {
            match request.get("call").and_then(Value::as_str) {
                Some(call) if request.is_object() => self.dispatch(call, request.get("args")),
                _ => error_answer(
                    "A request is {\"call\": name, \"args\": {}}.",
                    Code::BadArgs,
                ),
            }
        });
        SERVING.with(|s| s.set(false));
        reply
    }

    /// The answer [`handle_request`](Self::handle_request) gave was written (or couldn't be):
    /// runs the work its call left for after the answer, on this thread.
    pub fn answered(&self) {
        run_after_answer();
    }

    /// Leaves `job` to run once the running call's answer has been written (13 S61: the
    /// reply is sent before the quit starts). Called from a handler, on any thread; a call
    /// made from inside the program runs it as soon as its answer is back with the caller.
    pub fn after_answer(&self, job: AfterJob) {
        lock(&self.after).push(job);
    }

    /// One request's UTF-8 JSON to its answer's, size checked as the pipe checks a frame.
    #[cfg(test)]
    pub fn handle_bytes(&self, data: &[u8]) -> Vec<u8> {
        let reply = if data.len() > MAX_REQUEST_BYTES {
            ::log::warn!(target: "system", "API: a request over 1 MB was refused");
            error_answer("The request is over 1 MB.", Code::TooLarge)
        } else {
            match std::str::from_utf8(data)
                .ok()
                .and_then(|text| crate::pyjson::parse_refusing_constants(text).ok())
            {
                Some(request) => self.handle_request(&request),
                None => error_answer("The request isn't JSON.", Code::BadArgs),
            }
        };
        // `json.dumps(reply, ensure_ascii=False)`.
        crate::pyjson::dumps(&reply, &crate::pyjson::Style::DEFAULT.utf8()).into_bytes()
    }
}

/// Runs this thread's after-answer work.
fn run_after_answer() {
    let jobs = AFTER.with(|a| std::mem::take(&mut *a.borrow_mut()));
    for job in jobs {
        job();
    }
}

fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = panic.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = panic.downcast_ref::<String>() {
        text.clone()
    } else {
        "a handler panicked".to_string()
    }
}

pub fn ok_answer(result: Value) -> Value {
    let mut map = Map::new();
    map.insert("ok".into(), true.into());
    map.insert("result".into(), result);
    Value::Object(map)
}

/// A call error's answer: `error`, `code` and its extra fields.
pub fn error_answer_for(error: &CallError) -> Value {
    let mut answer = error_answer(&error.text, error.code);
    if let Some(map) = answer.as_object_mut() {
        for (key, value) in &error.extra {
            map.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }
    answer
}

pub fn error_answer(text: &str, code: Code) -> Value {
    let mut map = Map::new();
    map.insert("ok".into(), false.into());
    map.insert("error".into(), text.into());
    map.insert("code".into(), code.as_str().into());
    Value::Object(map)
}

fn type_ok(kind: ArgType, value: &Value) -> bool {
    match kind {
        ArgType::Any => true,
        ArgType::Bool => value.is_boolean(),
        ArgType::Int => match value {
            Value::Number(n) => {
                n.is_i64()
                    || n.is_u64()
                    || n.as_f64()
                        .is_some_and(|f| f.is_finite() && f.fract() == 0.0)
            }
            _ => false,
        },
        ArgType::Float => value.is_number(),
        ArgType::Str => value.is_string(),
        ArgType::Object => value.is_object(),
        ArgType::List => value.is_array(),
    }
}

fn takes(name: &str, declared: &[(String, Arg)]) -> String {
    if declared.is_empty() {
        return format!("{name} takes no arguments");
    }
    let names: Vec<&str> = declared.iter().map(|(k, _)| k.as_str()).collect();
    format!("it takes: {}", names.join(", "))
}

/// The arguments as the call declared them (S26); `bad_args` when one is unknown, missing, of
/// the wrong type or out of range. A null value counts as not given.
pub fn checked_args(
    name: &str,
    declared: &[(String, Arg)],
    args: &Map<String, Value>,
) -> Result<Map<String, Value>, CallError> {
    if let Some(unknown) = args.keys().find(|k| !declared.iter().any(|(d, _)| d == *k)) {
        let text = if declared.is_empty() {
            format!("{name} takes no arguments ('{unknown}' given).")
        } else {
            format!(
                "{name} has no argument '{unknown}' ({}).",
                takes(name, declared)
            )
        };
        return Err(CallError::new(text, Code::BadArgs));
    }
    let mut result = Map::new();
    for (key, arg) in declared {
        let value = args.get(key.as_str()).unwrap_or(&Value::Null);
        let empty = arg.kind == ArgType::Str && value.as_str() == Some("") && !arg.allow_empty;
        if value.is_null() || (empty && arg.required) {
            if arg.required {
                return Err(CallError::new(
                    format!("{name} needs {key} ({}).", takes(name, declared)),
                    Code::BadArgs,
                ));
            }
            continue;
        }
        if !type_ok(arg.kind, value) {
            return Err(CallError::new(
                format!("{name}: '{key}' is {}.", arg.kind.words()),
                Code::BadArgs,
            ));
        }
        let mut value = value.clone();
        if matches!(arg.kind, ArgType::Int | ArgType::Float) {
            let number = value.as_f64().unwrap_or(f64::NAN);
            if arg.min.is_some_and(|low| number < low) || arg.max.is_some_and(|high| number > high)
            {
                return Err(CallError::new(
                    format!("{name}: '{key}' is {}.", range_text(arg)),
                    Code::BadArgs,
                ));
            }
            value = if arg.kind == ArgType::Int {
                if value.is_f64() {
                    Value::from(number as i64)
                } else {
                    value
                }
            } else {
                Value::from(number)
            };
        }
        if let Some(choices) = &arg.choices {
            if !choices.iter().any(|c| same_value(c, &value)) {
                let shown: Vec<String> = choices.iter().map(py_str).collect();
                return Err(CallError::new(
                    format!("{name}: '{key}' is one of: {}.", shown.join(", ")),
                    Code::BadArgs,
                ));
            }
        }
        result.insert(key.clone(), value);
    }
    Ok(result)
}

fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}

/// A JSON value as text, for the choices list.
fn py_str(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Null => "None".to_string(),
        other => other.to_string(),
    }
}

fn range_text(arg: &Arg) -> String {
    match (arg.min, arg.max) {
        (Some(low), Some(high)) => format!("{} to {}", format_g(low), format_g(high)),
        (Some(low), None) => format!("at least {}", format_g(low)),
        (None, Some(high)) => format!("at most {}", format_g(high)),
        (None, None) => String::new(),
    }
}

/// `", "` and `": "` separators.
fn py_dumps(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push_str(": ");
                py_dumps(v, out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                py_dumps(v, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// The log line's text cut to 120 characters.
fn cut(text: String) -> String {
    if text.chars().count() > 120 {
        return text.chars().take(117).collect::<String>() + "...";
    }
    text
}

/// The names of the call's arguments for its log line, `{path, text}`, with the space
/// before them ("" for none or for arguments that aren't an object).
fn names_text(args: &Value) -> String {
    match args {
        Value::Object(map) if !map.is_empty() => {
            let names: Vec<&str> = map.keys().map(String::as_str).collect();
            format!(" {}", cut(format!("{{{}}}", names.join(", "))))
        }
        _ => String::new(),
    }
}

/// The call's arguments for its log line, with the space before them ("" for none).
fn short(args: &Value) -> String {
    let none = match args {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
    };
    if none {
        return String::new();
    }
    let mut text = String::new();
    py_dumps(args, &mut text);
    format!(" {}", cut(text))
}

/// The arguments' text of a call's log line (S8; setting 32 a): the values of a call on the
/// safe list ([`crate::control_safe`]), the names only of the others.
fn args_text(name: &str, args: &Value) -> String {
    if crate::control_safe::values_shown(name) {
        short(&crate::control_safe::shown_args(name, args))
    } else {
        names_text(args)
    }
}

/// The system-log line of one call (`API: <call> <args> -> ok|error: ...`), argument values
/// only for a call on the safe list, else their names (`{path, text}`); none for a good
/// `hello` (the version handshake before every call is not logged, S8).
pub fn log_line(name: &str, args: &Value, reply: &Value) -> Option<String> {
    if reply.get("ok") == Some(&Value::Bool(true)) {
        if name == "hello" {
            return None;
        }
        return Some(format!("API: {name}{} -> ok", args_text(name, args)));
    }
    let error = reply.get("error").and_then(Value::as_str).unwrap_or("");
    Some(format!(
        "API: {name}{} -> error: {error}",
        args_text(name, args)
    ))
}

#[cfg(test)]
mod tests;
