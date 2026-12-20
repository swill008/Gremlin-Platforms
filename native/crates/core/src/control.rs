// SPDX-License-Identifier: GPL-3.0-only

//! The control API's call layer, pure: the call registry with declared arguments, argument
//! checking, dispatch and its answers, the switch-off refusal, the request size limit, the
//! `API:` log line and `hello`. The Rust twin of the call half of `gremlin/control_api.py`
//! (spec 13 S9, S12, S24-S31); the pipe is served by the app. Held to
//! `test/golden_files/control_answers.json`.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde_json::{Map, Value};

use crate::clock::Clock;
use crate::sync::lock;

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
}

impl CallError {
    pub fn new(text: impl Into<String>, code: Code) -> Self {
        Self {
            text: text.into(),
            code,
        }
    }

    pub fn failed(text: impl Into<String>) -> Self {
        Self::new(text, Code::Failed)
    }
}

/// The time-out answer: `started` says the work began on the main thread and may still finish.
pub fn timeout_error(name: &str, limit: Duration, started: bool) -> CallError {
    let secs = fmt_g(limit.as_secs_f64());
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

struct Call {
    handler: Handler,
    main_thread: bool,
    timeout: Duration,
    summary: String,
    args: Vec<(String, Arg)>,
    waits: bool,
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
    /// "code"}`. Never fails. With the switch off nothing runs. Logs the call (S8).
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
        DEPTH.with(|d| d.set(d.get() + 1));
        let reply = self.dispatch_inner(call, args, logged);
        let depth = DEPTH.with(|d| {
            d.set(d.get().saturating_sub(1));
            d.get()
        });
        // Not served (a caller in the program): the answer is in the caller's hands now.
        if depth == 0 && !SERVING.with(Cell::get) {
            run_after_answer();
        }
        reply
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
            Err(error) => return error_answer(&error.text, error.code),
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
            Ok(Err(error)) => error_answer(&error.text, error.code),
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
    /// call left for after its answer (`program.exit`'s quit) runs then.
    pub fn handle_request(&self, request: &Value) -> Value {
        let stale = AFTER.with(|a| std::mem::take(&mut *a.borrow_mut()));
        if !stale.is_empty() {
            ::log::warn!(target: "system", "API: work left after an unwritten answer was dropped");
        }
        SERVING.with(|s| s.set(true));
        let reply = match request.get("call").and_then(Value::as_str) {
            Some(call) if request.is_object() => self.dispatch(call, request.get("args")),
            _ => error_answer(
                "A request is {\"call\": name, \"args\": {}}.",
                Code::BadArgs,
            ),
        };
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

/// Python `str()` of a JSON value, for the choices list.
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
        (Some(low), Some(high)) => format!("{} to {}", fmt_g(low), fmt_g(high)),
        (Some(low), None) => format!("at least {}", fmt_g(low)),
        (None, Some(high)) => format!("at most {}", fmt_g(high)),
        (None, None) => String::new(),
    }
}

/// Python `format(x, "g")`: six significant digits, no trailing zeros.
pub fn fmt_g(x: f64) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    if !x.is_finite() {
        return if x.is_nan() {
            "nan".to_string()
        } else if x > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    let sci = format!("{x:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let mantissa = strip_zeros(mantissa);
        let sign = if exp < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{:02}", exp.abs());
    }
    let decimals = usize::try_from(5 - exp).unwrap_or(0);
    strip_zeros(&format!("{x:.decimals$}"))
}

fn strip_zeros(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text.to_string()
    }
}

/// Python `json.dumps(value, ensure_ascii=False)`: `", "` and `": "` separators.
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
    if text.chars().count() > 120 {
        text = text.chars().take(117).collect::<String>() + "...";
    }
    format!(" {text}")
}

/// The system-log line of one call (`API: <call> <args> -> ok|error: ...`); none for a good
/// `hello` (the version handshake before every call is not logged, S8).
pub fn log_line(name: &str, args: &Value, reply: &Value) -> Option<String> {
    if reply.get("ok") == Some(&Value::Bool(true)) {
        if name == "hello" {
            return None;
        }
        return Some(format!("API: {name}{} -> ok", short(args)));
    }
    let error = reply.get("error").and_then(Value::as_str).unwrap_or("");
    Some(format!("API: {name}{} -> error: {error}", short(args)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{SystemClock, VirtualClock};
    use serde_json::json;

    const GOLDEN: &str = include_str!("../../../../test/golden_files/control_answers.json");

    fn s(v: &str) -> Value {
        Value::String(v.to_string())
    }

    /// The test calls `make_control_answers.py` registers, with the same declarations.
    fn build(on: Arc<Mutex<bool>>, version: &str) -> Arc<ControlApi> {
        let api = ControlApi::new(Arc::new(SystemClock), move || *lock(&on), version);
        let echo: Handler = Arc::new(|args| Ok(json!({ "args": args })));
        api.register(
            "t.echo",
            CallSpec::new("Echoes its checked arguments.")
                .arg("s", Arg::new(ArgType::Str).required().help("Some text."))
                .arg(
                    "e",
                    Arg::new(ArgType::Str)
                        .help("Text that may be empty.")
                        .allow_empty(),
                )
                .arg(
                    "n",
                    Arg::new(ArgType::Int).help("A count.").min(1.0).max(10.0),
                )
                .arg(
                    "f",
                    Arg::new(ArgType::Float).help("A ratio.").min(0.5).max(2.5),
                )
                .arg("lo", Arg::new(ArgType::Int).help("At least.").min(3.0))
                .arg("hi", Arg::new(ArgType::Float).help("At most.").max(7.5))
                .arg("b", Arg::new(ArgType::Bool).help("A flag."))
                .arg("o", Arg::new(ArgType::Object).help("An object."))
                .arg("l", Arg::new(ArgType::List).help("A list."))
                .arg("a", Arg::new(ArgType::Any).help("Anything."))
                .arg(
                    "c",
                    Arg::new(ArgType::Str)
                        .help("A choice.")
                        .choices(vec![s("x"), s("y")]),
                ),
            echo.clone(),
        );
        api.register(
            "t.noargs",
            CallSpec::new("Takes nothing."),
            Arc::new(|_| Ok(json!([1, 2, "three"]))),
        );
        api.register(
            "t.fail",
            CallSpec::new("Always fails with {code}.")
                .arg("code", Arg::new(ArgType::Str).help("The error code.")),
            Arc::new(|args| {
                let code = args.get("code").and_then(Value::as_str).unwrap_or("failed");
                Err(CallError::new("it broke", Code::from_text(code)))
            }),
        );
        api.register(
            "t.text",
            CallSpec::new("Plain text."),
            Arc::new(|_| Ok(s("plain"))),
        );
        api.register(
            "t.req",
            CallSpec::new("Two required arguments.")
                .arg("a", Arg::new(ArgType::Int).required())
                .arg("b", Arg::new(ArgType::Str).required()),
            echo,
        );
        api
    }

    /// Equal JSON, numbers by value (`1` and `1.0` are the same here).
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
            (Value::Array(x), Value::Array(y)) => {
                x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
            }
            (Value::Object(x), Value::Object(y)) => {
                x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
            }
            _ => a == b,
        }
    }

    /// The log lines a request gives (none when it is not a call).
    fn log_of(request: &Value, reply: &Value) -> Vec<Value> {
        let call = request.get("call").and_then(Value::as_str);
        match call {
            Some(call) if request.is_object() => {
                let args = request.get("args").cloned().unwrap_or(Value::Null);
                let args = if args.is_null() { json!({}) } else { args };
                log_line(call, &args, reply)
                    .map(Value::String)
                    .into_iter()
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    #[test]
    fn answers_match_the_python_golden() {
        let gold: Value = serde_json::from_str(GOLDEN).unwrap();
        let on = Arc::new(Mutex::new(true));
        let api = build(on.clone(), gold["program_version"].as_str().unwrap());
        assert_eq!(gold["protocol_version"], json!(PROTOCOL_VERSION));
        assert_eq!(gold["max_request_bytes"], json!(MAX_REQUEST_BYTES));
        assert_eq!(gold["off_text"], s(OFF_TEXT));
        assert!(same(&gold["calls"], &api.calls_list()), "help list differs");
        let cases = gold["cases"].as_array().unwrap();
        assert!(cases.len() > 60);
        for case in cases {
            *lock(&on) = case["switch"].as_bool().unwrap();
            let kind = case["kind"].as_str().unwrap();
            let (answer, log) = if kind == "request" {
                let reply = api.handle_request(&case["request"]);
                let log = log_of(&case["request"], &reply);
                (reply, log)
            } else {
                let data: Vec<u8> = match kind {
                    "bytes" => case["text"].as_str().unwrap().as_bytes().to_vec(),
                    "bytes_hex" => hex::decode(case["hex"].as_str().unwrap()).unwrap(),
                    _ => {
                        let size = case["size"].as_u64().unwrap() as usize;
                        let mut data = vec![b' '; size - 20];
                        data.extend_from_slice(br#"{"call": "t.text"}  "#);
                        data.truncate(size);
                        data
                    }
                };
                let reply: Value = serde_json::from_slice(&api.handle_bytes(&data)).unwrap();
                // The log line of a request that got as far as a call.
                let log = match kind {
                    "bytes" => serde_json::from_slice::<Value>(&data)
                        .map(|r| log_of(&r, &reply))
                        .unwrap_or_default(),
                    "bytes_size" if data.len() > MAX_REQUEST_BYTES => {
                        vec![s("API: a request over 1 MB was refused")]
                    }
                    "bytes_size" => vec![s("API: t.text -> ok")],
                    _ => Vec::new(),
                };
                (reply, log)
            };
            assert!(
                same(&case["answer"], &answer),
                "answer differs for {case}: got {answer}"
            );
            assert_eq!(case["log"], Value::Array(log), "log differs for {case}");
        }
    }

    #[test]
    fn g_format_matches_python() {
        let cases = [
            (0.0, "0"),
            (1.0, "1"),
            (2.5, "2.5"),
            (7.6, "7.6"),
            (30.0, "30"),
            (0.5, "0.5"),
            (123_456.0, "123456"),
            (1_234_567.0, "1.23457e+06"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (-0.25, "-0.25"),
            (0.1 + 0.2, "0.3"),
            (1e16, "1e+16"),
        ];
        for (x, text) in cases {
            assert_eq!(fmt_g(x), text, "{x}");
        }
    }

    #[test]
    fn an_off_switch_refuses_everything() {
        let api = build(Arc::new(Mutex::new(false)), "v");
        let reply = api.dispatch("hello", None);
        assert_eq!(reply["code"], "refused");
        assert_eq!(reply["error"], OFF_TEXT);
    }

    #[test]
    fn the_log_line_has_the_python_form() {
        assert_eq!(
            log_line("state", &json!({}), &json!({"ok": true})).unwrap(),
            "API: state -> ok"
        );
        assert_eq!(log_line("hello", &json!({}), &json!({"ok": true})), None);
        let long = json!({"x": "y".repeat(200)});
        let line = log_line("t", &long, &json!({"ok": true})).unwrap();
        assert!(line.ends_with("... -> ok"));
        assert_eq!(line.chars().count(), "API: t ".len() + 120 + " -> ok".len());
        let args = json!({"k": [1, 2.5, "\u{e9}"], "n": null});
        assert_eq!(
            log_line("t", &args, &json!({"ok": false, "error": "no"})).unwrap(),
            "API: t {\"k\": [1, 2.5, \"\u{e9}\"], \"n\": null} -> error: no"
        );
    }

    #[test]
    fn a_panicking_handler_answers_failed() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        api.register(
            "t.panic",
            CallSpec::new("Panics."),
            Arc::new(|_| panic!("kaboom")),
        );
        let reply = api.dispatch("t.panic", None);
        assert_eq!(reply["code"], "failed");
        assert_eq!(reply["error"], "Panic: kaboom");
        // The busy lock was released.
        assert_eq!(api.dispatch("t.text", None)["ok"], true);
    }

    #[test]
    fn a_second_call_waits_then_answers_busy() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        let gate = Arc::new(crate::sync::Event::new());
        let started = Arc::new(crate::sync::Event::new());
        let (g, st) = (gate.clone(), started.clone());
        api.register(
            "t.slow",
            CallSpec::new("Waits."),
            Arc::new(move |_| {
                st.set();
                g.wait_timeout(Duration::from_secs(5));
                Ok(Value::Null)
            }),
        );
        api.register(
            "t.quick",
            CallSpec::new("Quick.").timeout(Duration::from_millis(50)),
            Arc::new(|_| Ok(Value::Null)),
        );
        let (tx, rx) = std::sync::mpsc::channel();
        let _first = {
            let api = api.clone();
            crate::threads::start(
                "control test slow call",
                move || {
                    let _ = tx.send(api.dispatch("t.slow", None));
                },
                None,
            )
            .unwrap()
        };
        assert!(started.wait_timeout(Duration::from_secs(5)));
        let reply = api.dispatch("t.quick", None);
        assert_eq!(reply["code"], "busy");
        gate.set();
        let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(first["ok"], true);
        assert_eq!(api.dispatch("t.quick", None)["ok"], true);
    }

    #[test]
    fn main_thread_calls_use_the_runner_and_time_left_counts_down() {
        let clock = VirtualClock::starting_now();
        let api = ControlApi::new(Arc::new(clock), || true, "v");
        api.set_main_runner(Box::new(|name, handler, args, left| {
            if left.is_zero() {
                return Err(timeout_error(name, Duration::from_secs(10), false));
            }
            handler(&args)
        }));
        let weak = Arc::downgrade(&api);
        api.register(
            "t.left",
            CallSpec::new("Time left.").main_thread(),
            Arc::new(move |_| {
                let left = weak.upgrade().unwrap().time_left(Duration::from_secs(1));
                Ok(json!(left.as_secs_f64()))
            }),
        );
        assert_eq!(api.dispatch("t.left", None)["result"], json!(10.0));
        assert_eq!(
            api.time_left(Duration::from_secs(7)),
            Duration::from_secs(7)
        );
        let err = timeout_error("t.x", Duration::from_secs(10), true);
        assert_eq!(err.text, "t.x took over 10 s; it may still finish.");
        assert_eq!(err.code, Code::Timeout);
        assert_eq!(
            timeout_error("t.x", Duration::from_millis(2500), false).text,
            "t.x took over 2.5 s and wasn't done."
        );
    }

    /// Runs `call` on its own thread; the answer comes on the receiver.
    fn in_background(
        api: &Arc<ControlApi>,
        call: &'static str,
        args: Value,
    ) -> std::sync::mpsc::Receiver<Value> {
        let (tx, rx) = std::sync::mpsc::channel();
        let api = api.clone();
        let _thread = crate::threads::start(
            "control test background call",
            move || {
                let _ = tx.send(api.dispatch(call, Some(&args)));
            },
            None,
        )
        .unwrap();
        rx
    }

    fn quick(api: &ControlApi) {
        api.register(
            "t.quick",
            CallSpec::new("Quick.").timeout(Duration::from_millis(50)),
            Arc::new(|_| Ok(json!({"quick": true}))),
        );
    }

    // Fails on the old code: there `CallSpec::waits` didn't exist and every call held the one
    // lock while it waited, so `t.quick` answered `busy` (1a).
    #[test]
    fn a_waiting_call_lets_other_calls_run() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        quick(&api);
        let gate = Arc::new(crate::sync::Event::new());
        let started = Arc::new(crate::sync::Event::new());
        let (g, st) = (gate.clone(), started.clone());
        api.register(
            "t.wait",
            CallSpec::new("Waits.").waits(),
            Arc::new(move |_| {
                st.set();
                g.wait_timeout(Duration::from_secs(5));
                Ok(json!("waited"))
            }),
        );
        let answer = in_background(&api, "t.wait", json!({}));
        assert!(started.wait_timeout(Duration::from_secs(5)));
        assert_eq!(api.dispatch("t.quick", None)["ok"], true);
        gate.set();
        let first = answer.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(first["result"], "waited");
    }

    // Fails on the old code: `ControlApi::unlocked` didn't exist; a call holding the lock kept
    // every other call out for its whole wait.
    #[test]
    fn a_call_can_let_the_lock_go_while_it_waits() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        quick(&api);
        let gate = Arc::new(crate::sync::Event::new());
        let started = Arc::new(crate::sync::Event::new());
        let (g, st) = (gate.clone(), started.clone());
        let weak = Arc::downgrade(&api);
        api.register(
            "t.held",
            CallSpec::new("Lets the lock go while it waits."),
            Arc::new(move |_| {
                let api = weak.upgrade().unwrap();
                api.unlocked(|| {
                    st.set();
                    g.wait_timeout(Duration::from_secs(5));
                });
                Ok(json!("done"))
            }),
        );
        let answer = in_background(&api, "t.held", json!({}));
        assert!(started.wait_timeout(Duration::from_secs(5)));
        assert_eq!(api.dispatch("t.quick", None)["ok"], true);
        gate.set();
        assert_eq!(
            answer.recv_timeout(Duration::from_secs(5)).unwrap()["result"],
            "done"
        );
        // The lock came back and went again: the next call runs.
        assert_eq!(api.dispatch("t.quick", None)["ok"], true);
    }

    fn with_batch(api: &Arc<ControlApi>) {
        let weak = Arc::downgrade(api);
        api.register(
            BATCH_CALL,
            CallSpec::new("Calls in order.")
                .timeout(LONG_TIMEOUT)
                .arg("calls", Arg::new(ArgType::List).required())
                .arg("stop_on_error", Arg::new(ArgType::Bool)),
            Arc::new(move |args| {
                let calls = args["calls"].as_array().cloned().unwrap_or_default();
                let stop = args.get("stop_on_error") == Some(&Value::Bool(true));
                weak.upgrade().unwrap().batch(&calls, stop)
            }),
        );
    }

    // Fails on the old code: there was no `api.batch`, and a call made from inside a call
    // waited for the lock its own thread held (`busy`).
    #[test]
    fn a_batch_runs_its_calls_in_order_under_one_hold() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        with_batch(&api);
        let order = Arc::new(Mutex::new(Vec::new()));
        let seen = order.clone();
        api.register(
            "t.note",
            CallSpec::new("Notes its n.").arg("n", Arg::new(ArgType::Int).required()),
            Arc::new(move |args| {
                lock(&seen).push(args["n"].as_i64().unwrap());
                Ok(args["n"].clone())
            }),
        );
        let calls = json!([
            {"call": "t.note", "args": {"n": 1}},
            {"call": "t.fail", "args": {"code": "not_found"}},
            {"call": "t.note", "args": {"n": 2}},
            {"call": "no.such"}
        ]);
        let got = api.dispatch(BATCH_CALL, Some(&json!({ "calls": calls })));
        assert_eq!(got["ok"], true, "{got}");
        let results = got["result"]["results"].as_array().unwrap();
        assert_eq!(results.len(), 4);
        assert_eq!(results[0]["result"], 1);
        assert_eq!(results[1]["code"], "not_found");
        assert_eq!(results[2]["result"], 2);
        assert_eq!(results[3]["code"], "unknown_call");
        assert_eq!(got["result"]["failed_at"], 1);
        assert_eq!(*lock(&order), vec![1, 2]);
        // stop_on_error: nothing runs after the first error.
        let got = api.dispatch(
            BATCH_CALL,
            Some(&json!({ "calls": calls, "stop_on_error": true })),
        );
        assert_eq!(got["result"]["results"].as_array().unwrap().len(), 2);
        assert_eq!(*lock(&order), vec![1, 2, 1]);
        // Nested, too many and malformed are refused before anything runs.
        for calls in [
            json!([{"call": "t.note", "args": {"n": 9}}, {"call": BATCH_CALL, "args": {"calls": []}}]),
            Value::Array(vec![json!({"call": "t.text"}); BATCH_MAX + 1]),
            json!([{"args": {}}]),
        ] {
            let got = api.dispatch(BATCH_CALL, Some(&json!({ "calls": calls })));
            assert_eq!(got["code"], "bad_args", "{got}");
        }
        assert_eq!(*lock(&order), vec![1, 2, 1]);
        // The lock is free after a batch.
        assert_eq!(api.dispatch("t.text", None)["ok"], true);
    }

    // Fails on the old code: `wait_flag` and the idle waiter didn't exist.
    #[test]
    fn wait_true_settles_after_the_call_without_the_lock() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        quick(&api);
        api.register(
            "t.act",
            CallSpec::new("Acts.").wait_flag(),
            Arc::new(|_| Ok(json!({"done": true}))),
        );
        let waited = Arc::new(Mutex::new(0));
        let (count, weak) = (waited.clone(), Arc::downgrade(&api));
        api.set_idle_waiter(Arc::new(move |left| {
            *lock(&count) += 1;
            assert!(left > Duration::ZERO);
            // The waiter runs without the one-call lock: another call gets in.
            let other = weak.upgrade().unwrap().dispatch("t.quick", None);
            assert_eq!(other["ok"], true);
            Ok(Value::Bool(true))
        }));
        let got = api.dispatch("t.act", Some(&json!({"wait": true})));
        assert_eq!(got["result"], json!({"done": true, "settled": true}));
        assert_eq!(*lock(&waited), 1);
        let got = api.dispatch("t.act", None);
        assert_eq!(got["result"], json!({"done": true}));
        assert_eq!(*lock(&waited), 1);
        // `wait` is declared, so help lists it, and calls without the flag refuse it.
        let help = api.calls_list().to_string();
        assert!(help.contains("\"wait\""));
        assert_eq!(
            api.dispatch("t.text", Some(&json!({"wait": true})))["code"],
            "bad_args"
        );
    }

    // Fails on the old code: `reads`, `mark_reads`, `is_read` and `poll` didn't exist.
    #[test]
    fn read_calls_are_marked_and_polled() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        api.register(
            "t.read",
            CallSpec::new("Reads.").reads(),
            Arc::new(|_| Ok(json!(7))),
        );
        assert!(api.is_read("t.read"));
        assert!(!api.is_read("t.text"));
        api.mark_reads(&["t.text", "no.such"]);
        assert!(api.is_read("t.text"));
        assert!(!api.is_read("no.such"));
        assert!(api.has_call("t.text") && !api.has_call("no.such"));
        assert_eq!(api.poll("t.read", None, DEFAULT_TIMEOUT)["result"], 7);
        // A call registered again without `reads` is no longer one.
        api.register(
            "t.read",
            CallSpec::new("Writes."),
            Arc::new(|_| Ok(json!(8))),
        );
        assert!(!api.is_read("t.read"));
        let off = Arc::new(Mutex::new(true));
        let gated = build(off.clone(), "v");
        *lock(&off) = false;
        assert_eq!(
            gated.poll("t.text", None, DEFAULT_TIMEOUT)["code"],
            "refused"
        );
    }

    #[test]
    fn codes_round_trip_and_unknown_is_failed() {
        for code in Code::ALL {
            assert_eq!(Code::from_text(code.as_str()), code);
        }
        assert_eq!(Code::from_text("bogus"), Code::Failed);
    }

    // Fails on the old code (H3): the runner's lock was held for the whole main-thread wait,
    // so a second caller's `on_main` hop (`program.ping`) waited for the first call to end:
    // the first call's gate timed out and it answered "stuck".
    #[test]
    fn a_main_thread_wait_does_not_hold_the_runner() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        let entered = Arc::new(crate::sync::Event::new());
        let pinged = Arc::new(crate::sync::Event::new());
        let (inside, heard) = (entered.clone(), pinged.clone());
        api.set_main_runner(Box::new(move |name, handler, args, _left| {
            if name == "t.frozen" {
                // The window thread is frozen until the other caller's hop got through.
                inside.set();
                if !heard.wait_timeout(Duration::from_secs(3)) {
                    return Ok(json!("stuck"));
                }
            }
            handler(&args)
        }));
        api.register(
            "t.frozen",
            CallSpec::new("Main thread.").main_thread(),
            Arc::new(|_| Ok(json!("done"))),
        );
        let answer = in_background(&api, "t.frozen", json!({}));
        assert!(entered.wait_timeout(Duration::from_secs(5)));
        let ping = api.on_main(
            "t.ping",
            Arc::new(|_| Ok(json!("pong"))),
            Map::new(),
            Duration::from_secs(1),
        );
        assert_eq!(ping.unwrap(), "pong");
        pinged.set();
        let first = answer.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(first["result"], "done");
    }

    fn with_exit(api: &Arc<ControlApi>, quits: &Arc<Mutex<u32>>) {
        let (weak, count) = (Arc::downgrade(api), quits.clone());
        api.register(
            "t.exit",
            CallSpec::new("Ends the program.").ends_program(),
            Arc::new(move |_| {
                let count = count.clone();
                weak.upgrade().unwrap().after_answer(Box::new(move || {
                    *lock(&count) += 1;
                }));
                Ok(json!({"exiting": true}))
            }),
        );
    }

    // Fails on the old code (M11): `ends_program`, `after_answer` and `answered` didn't exist;
    // the quit ran on a fixed timer, so a batch's answer could be lost, and an exit in the
    // middle of a batch let the later calls run while the program was quitting.
    #[test]
    fn an_exit_runs_after_its_answer_and_only_last_in_a_batch() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        with_batch(&api);
        let quits = Arc::new(Mutex::new(0));
        with_exit(&api, &quits);
        // Served: nothing runs until the server says the answer was written.
        let got = api.handle_request(&json!({"call": "t.exit"}));
        assert_eq!(got["result"]["exiting"], true);
        assert_eq!(*lock(&quits), 0);
        api.answered();
        assert_eq!(*lock(&quits), 1);
        // A caller inside the program: after its answer is back.
        api.dispatch("t.exit", None);
        assert_eq!(*lock(&quits), 2);
        // In a batch: only as the last call, and the quit waits for the batch's answer.
        let early = json!([{"call": "t.exit"}, {"call": "t.text"}]);
        let got = api.handle_request(&json!({"call": BATCH_CALL, "args": {"calls": early}}));
        assert_eq!(got["code"], "bad_args", "{got}");
        api.answered();
        assert_eq!(*lock(&quits), 2);
        let last = json!([{"call": "t.text"}, {"call": "t.exit"}]);
        let got = api.handle_request(&json!({"call": BATCH_CALL, "args": {"calls": last}}));
        assert_eq!(
            got["result"]["results"][1]["result"]["exiting"], true,
            "{got}"
        );
        assert_eq!(*lock(&quits), 2);
        api.answered();
        assert_eq!(*lock(&quits), 3);
    }

    // Fails on the old code (wait.until's bound): a poll kept only to the polled call's own
    // limit (10 s here), so one slow poll could outlast the wait's own `timeout_s`.
    #[test]
    fn a_poll_keeps_to_the_wait_s_time_left() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        let seen = Arc::new(Mutex::new(Duration::ZERO));
        let given = seen.clone();
        api.set_main_runner(Box::new(move |_name, handler, args, left| {
            *lock(&given) = left;
            handler(&args)
        }));
        api.register(
            "t.main_read",
            CallSpec::new("Reads on the main thread.")
                .main_thread()
                .reads(),
            Arc::new(|_| Ok(json!(1))),
        );
        let got = api.poll("t.main_read", None, Duration::from_millis(500));
        assert_eq!(got["result"], 1);
        let left = *lock(&seen);
        assert!(
            left > Duration::ZERO && left <= Duration::from_millis(500),
            "{left:?}"
        );
    }

    // Fails on the old code (M18): the key was `idle`, and a result that wasn't an object
    // came back without the wait's outcome.
    #[test]
    fn wait_true_reports_settled_on_any_result() {
        let api = build(Arc::new(Mutex::new(true)), "v");
        api.register(
            "t.number",
            CallSpec::new("Answers a number.").wait_flag(),
            Arc::new(|_| Ok(json!(5))),
        );
        api.set_idle_waiter(Arc::new(|_| Ok(Value::Bool(false))));
        let got = api.dispatch("t.number", Some(&json!({"wait": true})));
        assert_eq!(got["result"], json!({"result": 5, "settled": false}));
        assert_eq!(api.dispatch("t.number", None)["result"], 5);
    }
}

#[cfg(test)]
mod json_reader_tests {
    #[test]
    fn requests_follow_python_json_loads() {
        // json.loads takes big ints and lone surrogates, parse_constant refuses NaN.
        let refused = crate::pyjson::parse_refusing_constants(r#"{"a": NaN}"#);
        assert_eq!(refused.unwrap_err(), "NaN is not valid JSON");
        assert!(crate::pyjson::parse_refusing_constants(
            r#"{"call": "t.text", "n": 123456789012345678901234567890, "s": "\ud800"}"#
        )
        .is_ok());
    }
}
