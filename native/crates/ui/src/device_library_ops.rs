// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Device Library (10): the model's changes, plans and steps. Moved from
//! `gremlin/ui/device_library_model.py` (`_now`, `_start`, `_finish`, `_emit_done`, `_plan`,
//! `_run_plan`, `_take_plan`, `_measure`, `_take_size`, `_take_step`, `_grouped`, `_removing`,
//! `beginRemove`, `_end`) and `gremlin/library_undo.py` (`Steps`). No Qt: the cxx-qt model
//! ([`crate::device_library_model`]) is a [`Host`]; the tests drive one with a virtual clock.
//!
//! Threads (section 6, program thread rules), as in Python:
//! - [`Ops`] lives on the Qt thread, in a `RefCell` the host hands out. Its methods call the
//!   [`Backend`] for quick reads and writes (the list, a rename) and say what the host is to
//!   do next as [`Effect`]s: signals, a change to run, a timer. The host performs them after
//!   the borrow ends, so a QML handler that calls back finds the state free.
//! - A change that reaches what the main thread owns (`main=True`) is a [`Job`] the host runs
//!   at the next turn of the Qt event loop ([`run_main`]) inside `library_profiles.responsive()`,
//!   whose file work keeps the event loop going: nothing is borrowed while it runs, so whatever
//!   the event loop delivers meanwhile (a timer, a slot) finds the state free too. Its end
//!   ([`finish`]) runs at once, still inside responsive(), as Python's direct `_done` did.
//! - Work that reads nothing the main thread owns (the saved profiles' scan, the size measure)
//!   runs on a program thread (`gremlin_core::threads`); its value is queued back to the Qt
//!   thread. The backend takes the GIL only around each Python call; no Rust lock is held
//!   while Python runs ([`Steps`] lets go of its lock before a step runs).
//! - Plans wait [`PLAN_SETTLE_MS`] for the ticks to settle (one timer per plan op, restarted by
//!   each ask; a generation number drops a stale tick), run on the Qt thread inside
//!   responsive(), and never while a change runs: [`finish`] runs the ones that waited.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, Weak};

use serde_json::{json, Map, Value};

use crate::device_library_window::{
    self as win, get, py_int, py_str, result, truthy, Library, Reads, BUSY_TEXT, NOT_STEPS,
};

pub use crate::device_library_window::{GROUP_LIMIT_MS, PLAN_SETTLE_MS};

// ---- The backend ---------------------------------------------------------------------------

/// The refusal of an import onto a stick the Library no longer lists.
pub const STICK_GONE_TEXT: &str =
    "That stick isn't in the Device Library any more. Choose another one.";

/// A backend call that raised. `text` is Python's `str(e) or type(e).__name__`; [`log`]
/// writes it the way Python's `logging.getLogger("system").exception(message)` did (with its
/// traceback, for a Python backend).
///
/// [`log`]: Failure::log
pub struct Failure {
    pub text: String,
    /// The exception's type name (`type(e).__name__`).
    pub kind: String,
    /// `str(e)`, which may be empty.
    pub message: String,
    logger: Option<Logger>,
}

/// How a [`Failure`] logs itself.
pub type Logger = Box<dyn FnOnce(&str) + Send>;

impl std::fmt::Debug for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Failure").field("text", &self.text).finish()
    }
}

impl Failure {
    /// A raise of `kind` with `message` (`str(e)`).
    pub fn raised(kind: impl Into<String>, message: impl Into<String>) -> Failure {
        let (kind, message) = (kind.into(), message.into());
        let text = if message.is_empty() {
            kind.clone()
        } else {
            message.clone()
        };
        Failure {
            text,
            kind,
            message,
            logger: None,
        }
    }

    /// A failure of no particular exception type (tests, fakes).
    pub fn new(text: impl Into<String>) -> Failure {
        Failure::raised("Exception", text)
    }

    /// A raise that logs itself through `logger(message)`.
    pub fn with_logger(
        kind: impl Into<String>,
        message: impl Into<String>,
        logger: Logger,
    ) -> Failure {
        let mut failure = Failure::raised(kind, message);
        failure.logger = Some(logger);
        failure
    }

    /// The last line of the traceback PySide prints for it: `ValueError: ...`, or the type
    /// alone when `str(e)` is empty.
    pub fn printed(&self) -> String {
        if self.message.is_empty() {
            self.kind.clone()
        } else {
            format!("{}: {}", self.kind, self.message)
        }
    }

    /// Logs it with `message` (Python's `log.exception(message)`).
    pub fn log(self, message: &str) {
        match self.logger {
            Some(write) => write(message),
            None => log::error!(target: "system", "{message}\n{}", self.text),
        }
    }
}

/// The owners the model calls (`gremlin.ui.rust_install._DeviceLibraryBackend`): one Python
/// call per method, named as the backend's methods, with JSON arguments and value.
pub trait Backend: Send + Sync {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, Failure>;
}

/// `getattr(api..., name, None) is not None` (`has(name)` on the backend).
fn has(be: &dyn Backend, name: &str) -> bool {
    be.call("has", vec![json!(name)])
        .map(|v| truthy(Some(&v)))
        .unwrap_or(false)
}

/// A Python slot (or Qt callback) raised: PySide printed the traceback and the slot stopped
/// there. A Rust slot can't raise into Python (RUST-H8-SLOT-RAISE): it logs
/// `<name> raised: <Type>: <message>` and stops at the same point.
pub fn raised(name: &str, failure: &Failure) {
    log::error!(target: "system", "{name} raised: {}", failure.printed());
}

/// `library_undo.started()`: when an action starts (the program clock's seconds). Python let a
/// failure escape.
fn step_start(be: &dyn Backend) -> Result<f64, Failure> {
    be.call("started", vec![])
        .map(|v| v.as_f64().unwrap_or(0.0))
}

/// Python's `int(x)` with the exception it raises (type, message).
pub fn py_int_strict(v: &Value) -> Result<i64, Failure> {
    let name = json_type(v);
    match v {
        Value::Number(n) if n.as_i64().is_none() && n.as_u64().is_none() => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.is_nan() {
                Err(Failure::raised("ValueError", "cannot convert float NaN to integer"))
            } else if f.is_infinite() {
                Err(Failure::raised(
                    "OverflowError",
                    "cannot convert float infinity to integer",
                ))
            } else {
                Ok(f.trunc() as i64)
            }
        }
        Value::Bool(_) | Value::Number(_) => py_int(v).ok_or_else(|| {
            Failure::raised("OverflowError", "Python int too large to convert to C long")
        }),
        Value::String(t) => py_int(v).ok_or_else(|| {
            Failure::raised(
                "ValueError",
                format!(
                    "invalid literal for int() with base 10: {}",
                    gremlin_core::py_repr::str_repr(t)
                ),
            )
        }),
        _ => Err(Failure::raised(
            "TypeError",
            format!(
                "int() argument must be a string, a bytes-like object or a real number, not '{name}'"
            ),
        )),
    }
}

/// `type(x).__name__` of a value from QML.
fn json_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// `setSettings`'s cleaning as Python ran it, with the exception it raised: "keep" is
/// `max(1, int(keep))`, "default_parts" keeps the known parts of whatever it iterates (a
/// string's characters, a dict's keys), "folder" is a local path when truthy.
pub fn clean_settings(values: &Value) -> Result<Map<String, Value>, Failure> {
    let mut clean = Map::new();
    if let Some(keep) = get(values, "keep") {
        clean.insert("keep".to_owned(), json!(py_int_strict(keep)?.max(1)));
    }
    if let Some(parts) = get(values, "default_parts") {
        let items: Vec<Value> = match parts {
            Value::Array(list) => list.clone(),
            Value::String(t) => t.chars().map(|c| json!(c.to_string())).collect(),
            Value::Object(map) => map.keys().map(|k| json!(k)).collect(),
            other => {
                return Err(Failure::raised(
                    "TypeError",
                    format!("'{}' object is not iterable", json_type(other)),
                ))
            }
        };
        let kept: Vec<Value> = items
            .into_iter()
            .filter(|p| {
                p.as_str()
                    .is_some_and(|t| gremlin_core::library::PARTS.contains(&t))
            })
            .collect();
        clean.insert("default_parts".to_owned(), Value::Array(kept));
    }
    if let Some(folder) = get(values, "folder") {
        let text = if truthy(Some(folder)) {
            win::to_local_path(&py_str(folder)).0
        } else {
            String::new()
        };
        clean.insert("folder".to_owned(), json!(text));
    }
    Ok(clean)
}

/// `_moves(moves)`: `{int(k): int(v)}` in Python's dict order, with the exception it raised.
pub fn moves(moves: &Value) -> Result<Vec<(i64, i64)>, Failure> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    if let Some(map) = moves.as_object() {
        for (k, v) in map {
            let key = py_int_strict(&json!(k))?;
            let val = py_int_strict(v)?;
            match out.iter_mut().find(|(a, _)| *a == key) {
                Some(slot) => slot.1 = val,
                None => out.push((key, val)),
            }
        }
    }
    Ok(out)
}

/// `_export_dest(url)`: a picked ".gmap" stays, any other name gets ".gmap" added; a path
/// with no name raised `ValueError: WindowsPath('C:/') has an empty name`.
pub fn export_dest(url: &str) -> Result<String, Failure> {
    win::export_dest(url).ok_or_else(|| {
        let (path, _) = win::to_local_path(url);
        let posix = if path.is_empty() {
            ".".to_owned()
        } else {
            path.replace('\\', "/")
        };
        Failure::raised(
            "ValueError",
            format!(
                "WindowsPath({}) has an empty name",
                gremlin_core::py_repr::str_repr(&posix)
            ),
        )
    })
}

/// `self.api.library.last_change()`, `None` (null) when it fails.
fn last_change(be: &dyn Backend) -> Value {
    be.call("last_change", vec![]).unwrap_or_else(|f| {
        f.log("Device Library: no last change");
        Value::Null
    })
}

/// What an Undo put back: the profiles it changed, and the change as it recorded itself.
type PutBack = Option<(Value, Value)>;

/// A Copy, Make Active, Swap or Change vJoy Output run again (Redo, 10 S41): in the profiles
/// its Undo changed, under the names they have now. A file the change was never in stays as
/// it is.
fn followed(be: &dyn Backend, work: Work, undone: &PutBack) -> Work {
    let Work::Call { method, mut args } = work else {
        return work;
    };
    let at = match method.as_str() {
        "copy" | "change_output" => 4,
        "swap" => 3,
        "make_active" => 1,
        _ => return Work::Call { method, args },
    };
    if let (Some((changed, last)), true) = (undone, args.len() > at) {
        let now = match be.call("follow_profiles", vec![changed.clone(), last.clone()]) {
            Ok(now @ Value::Array(_)) => now,
            Ok(_) => changed.clone(),
            Err(f) => {
                f.log("Device Library: the profiles' new names");
                changed.clone()
            }
        };
        // Make Active finds its profiles itself: they are one of its choices.
        match args[at].as_object_mut() {
            Some(choices) => {
                choices.insert("profiles".to_owned(), now);
            }
            None => args[at] = now,
        }
    }
    Work::Call { method, args }
}

/// The reads the list rules make ([`Reads`]), through the backend.
pub struct BackendReads<'a>(pub &'a dyn Backend);

impl Reads for BackendReads<'_> {
    fn search(&mut self, text: &str) -> Option<Vec<String>> {
        match self.0.call("search", vec![json!(text)]) {
            Ok(Value::Array(keys)) => Some(keys.iter().map(py_str).collect()),
            Ok(Value::Object(keys)) => Some(keys.keys().cloned().collect()),
            Ok(Value::String(t)) => Some(t.chars().map(String::from).collect()),
            Ok(_) => {
                log::error!(target: "system", "Device Library: search failed");
                None
            }
            Err(f) => {
                f.log("Device Library: search failed");
                None
            }
        }
    }

    fn inputs(&mut self, key: &str) -> Option<Value> {
        match self.0.call("inputs", vec![json!(key)]) {
            Ok(v) => Some(v),
            Err(f) => {
                f.log("Device Library: inputs not read");
                None
            }
        }
    }

    fn photo(&mut self, key: &str) -> Option<String> {
        match self.0.call("photo", vec![json!(key)]) {
            Ok(v) => Some(if truthy(Some(&v)) {
                py_str(&v)
            } else {
                String::new()
            }),
            Err(f) => {
                f.log("Device Library: photo not read");
                None
            }
        }
    }

    fn device_photo(&mut self, folder: &str) -> Option<String> {
        match self.0.call("device_photo", vec![json!(folder)]) {
            Ok(v) => Some(if truthy(Some(&v)) {
                py_str(&v)
            } else {
                String::new()
            }),
            Err(f) => {
                f.log("Device Library: device picture not read");
                None
            }
        }
    }

    fn note_seen(&mut self, changed: &[String]) {
        if let Err(f) = self.0.call("note_seen", vec![json!(changed)]) {
            f.log("Device Library: seen not kept");
        }
    }

    fn edited(&mut self, device_key: &str) -> Option<Value> {
        match self.0.call("edited", vec![json!(device_key)]) {
            Ok(v) => Some(v),
            Err(f) => {
                f.log("Device Library: edits not read");
                None
            }
        }
    }
}

// ---- Work: what a change runs --------------------------------------------------------------

/// What a change, a plan or a step runs (Python's `fn(*args)` and its wrappers).
#[derive(Clone)]
pub enum Work {
    /// `backend.method(*args)`.
    Call {
        method: String,
        args: Vec<Value>,
    },
    /// `_grouped(title, fn)`: one History entry named `title`.
    Grouped {
        title: String,
        inner: Box<Work>,
    },
    /// `_removing(fn, *args)`: then each removed device forgotten. `targets`: each key's
    /// (name, guid), read when the change was asked for.
    Removing {
        inner: Box<Work>,
        keys: Vec<String>,
        targets: Vec<(String, (String, String))>,
    },
    /// `setSettings`'s `apply`.
    Settings(Map<String, Value>),
    Undo(Arc<Steps>),
    Redo(Arc<Steps>),
    /// `profilesUsing`'s background work.
    Profiles {
        guids: Vec<String>,
        open_path: String,
        row: Option<Value>,
    },
}

impl std::fmt::Debug for Work {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Work::Call { method, .. } => write!(f, "Call({method})"),
            Work::Grouped { title, inner } => write!(f, "Grouped({title}, {inner:?})"),
            Work::Removing { inner, .. } => write!(f, "Removing({inner:?})"),
            Work::Settings(_) => write!(f, "Settings"),
            Work::Undo(_) => write!(f, "Undo"),
            Work::Redo(_) => write!(f, "Redo"),
            Work::Profiles { .. } => write!(f, "Profiles"),
        }
    }
}

pub fn call(method: &str, args: Vec<Value>) -> Work {
    Work::Call {
        method: method.to_owned(),
        args,
    }
}

/// `_grouped(title, fn)`: `fn` itself when the owners have no History.
pub fn grouped(be: &dyn Backend, title: &str, work: Work) -> Work {
    if !has(be, "history") {
        return work;
    }
    Work::Grouped {
        title: title.to_owned(),
        inner: Box::new(work),
    }
}

impl Work {
    /// Runs it; a raise ends it there (the caller logs it once, as Python's `work()` did).
    pub fn run(&self, be: &dyn Backend) -> Result<Value, Failure> {
        match self {
            Work::Call { method, args } => be.call(method, args.clone()),
            Work::Grouped { title, inner } => {
                let token = be.call("begin_group", vec![json!(title)])?;
                let out = inner.run(be);
                be.call("end_group", vec![token])?;
                out
            }
            Work::Removing {
                inner,
                keys,
                targets,
            } => {
                let out = inner.run(be)?;
                if !has(be, "forget") || !out.is_object() || !truthy(get(&out, "ok")) {
                    return Ok(out);
                }
                let gone: Vec<String> = match get(&out, "removed") {
                    Some(Value::Array(list)) => list.iter().map(py_str).collect(),
                    _ => keys.clone(),
                };
                for key in gone {
                    let (name, guid) = targets
                        .iter()
                        .find(|(k, _)| *k == key)
                        .map(|(_, t)| t.clone())
                        .unwrap_or_default();
                    if !name.is_empty() || !guid.is_empty() {
                        be.call("forget", vec![json!(name), json!(guid)])?;
                    }
                }
                Ok(out)
            }
            Work::Settings(clean) => {
                be.call("set_settings", vec![Value::Object(clean.clone())])?;
                Ok(json!({"ok": true}))
            }
            Work::Undo(steps) => steps.undo(be),
            Work::Redo(steps) => steps.redo(be),
            Work::Profiles {
                guids,
                open_path,
                row,
            } => {
                let found = if guids.is_empty() {
                    Vec::new()
                } else {
                    match be.call("saved_profiles_using", vec![json!(guids), json!(open_path)])? {
                        Value::Array(list) => list,
                        _ => Vec::new(),
                    }
                };
                Ok(win::profiles_result(row.as_ref(), &found))
            }
        }
    }
}

/// A change to run: `_start`'s `work()`.
#[derive(Debug, Clone)]
pub struct Job {
    pub op: String,
    pub ticket: i64,
    pub work: Work,
    /// A change (`busy` while it runs); `profilesUsing` is not.
    pub change: bool,
}

impl Job {
    /// `work()`: the value, or the error map after logging "Device Library: <op> failed".
    pub fn execute(&self, be: &dyn Backend) -> Value {
        match self.work.run(be) {
            Ok(value) => value,
            Err(f) => {
                let text = f.text.clone();
                f.log(&format!("Device Library: {} failed", self.op));
                json!({"ok": false, "error": text})
            }
        }
    }
}

/// A plan to run: `_run_plan`'s `fn(*args(paths))`.
#[derive(Debug, Clone)]
pub struct PlanJob {
    pub op: String,
    pub ticket: i64,
    pub method: String,
    pub args: Vec<Value>,
}

impl PlanJob {
    pub fn execute(&self, be: &dyn Backend) -> Value {
        let value = match be.call(&self.method, self.args.clone()) {
            Ok(v) => v,
            Err(f) => {
                let text = f.text.clone();
                f.log(&format!("Device Library: {} failed", self.op));
                json!({"ok": false, "error": text})
            }
        };
        if value.is_object() {
            value
        } else {
            json!({"ok": truthy(Some(&value))})
        }
    }
}

// ---- Steps: Undo and Redo (library_undo.Steps) ---------------------------------------------

/// A step's own Undo or Redo (Copy, Swap, Change vJoy Output, Make Active).
pub type Own = Arc<dyn Fn(&dyn Backend) -> Result<Value, Failure> + Send + Sync>;

struct Step {
    ids: Vec<String>,
    title: String,
    undo: Option<Own>,
    redo: Option<Own>,
}

#[derive(Default)]
struct StepLists {
    done: Vec<Arc<Step>>,
    undone: Vec<Arc<Step>>,
}

/// One session's Undo and Redo steps (`library_undo.Steps`, S53). History's Clear empties
/// every live one ([`history_cleared`]) and tells its listener.
#[derive(Default)]
pub struct Steps {
    lists: Mutex<StepLists>,
    on_cleared: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

static ALL_STEPS: Mutex<Vec<Weak<Steps>>> = Mutex::new(Vec::new());

/// History was cleared (`library_undo._history_cleared`): every live Steps empties and tells
/// its listener. Any thread.
pub fn history_cleared() {
    let live: Vec<Arc<Steps>> = {
        let mut all = ALL_STEPS.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|w| w.strong_count() > 0);
        all.iter().filter_map(Weak::upgrade).collect()
    };
    for steps in live {
        steps.clear();
    }
}

/// `" ".join(text.split())`.
fn clean_title(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl Steps {
    pub fn new() -> Arc<Steps> {
        let steps = Arc::new(Steps::default());
        let mut all = ALL_STEPS.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|w| w.strong_count() > 0);
        all.push(Arc::downgrade(&steps));
        steps
    }

    fn lists(&self) -> std::sync::MutexGuard<'_, StepLists> {
        self.lists.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Who hears that History's Clear emptied the steps (the model's `stepsChanged`).
    pub fn set_on_cleared(&self, listener: Box<dyn Fn() + Send + Sync>) {
        *self.on_cleared.lock().unwrap_or_else(|e| e.into_inner()) = Some(listener);
    }

    /// No Undo or Redo any more: History was cleared.
    pub fn clear(&self) {
        {
            let mut lists = self.lists();
            lists.done.clear();
            lists.undone.clear();
        }
        let listener = self.on_cleared.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tell) = listener.as_ref() {
            tell();
        }
    }

    /// `note`: the action that started at `since` has ended. What History recorded since then
    /// is one step; `undo`/`redo` put it back and do it again instead of History. Nothing
    /// recorded and no undo: no step. A step clears Redo.
    pub fn note(
        &self,
        be: &dyn Backend,
        since: f64,
        title: &str,
        undo: Option<Own>,
        redo: Option<Own>,
    ) -> Result<bool, Failure> {
        let found = match be.call("recorded_since", vec![json!(since)])? {
            Value::Array(list) => list,
            _ => Vec::new(),
        };
        if found.is_empty() && undo.is_none() {
            return Ok(false);
        }
        let mut title = title.to_owned();
        if title.is_empty() && !found.is_empty() {
            let named = found
                .iter()
                .find(|e| {
                    matches!(
                        get(e, "kind").and_then(Value::as_str),
                        Some("group" | "library")
                    )
                })
                .unwrap_or(&found[0]);
            title = match get(named, "title") {
                Some(t) if truthy(Some(t)) => py_str(t),
                _ => String::new(),
            };
        }
        let step = Arc::new(Step {
            ids: found
                .iter()
                .map(|e| py_str(get(e, "id").unwrap_or(&Value::Null)))
                .collect(),
            title: clean_title(&title),
            undo,
            redo,
        });
        let mut lists = self.lists();
        lists.done.push(step);
        lists.undone.clear();
        Ok(true)
    }

    fn text(word: &str, steps: &[Arc<Step>]) -> String {
        match steps.last() {
            None => String::new(),
            Some(step) if step.title.is_empty() => word.to_owned(),
            Some(step) => format!("{word} {}", step.title),
        }
    }

    /// Edit > Undo: "Undo <title>" ("" when there is nothing).
    pub fn undo_text(&self) -> String {
        Self::text("Undo", &self.lists().done)
    }

    /// Edit > Redo: "Redo <title>" ("" when there is nothing).
    pub fn redo_text(&self) -> String {
        Self::text("Redo", &self.lists().undone)
    }

    fn run(step: &Step, which: &str, be: &dyn Backend) -> Result<Value, Failure> {
        let own = if which == "before" {
            &step.undo
        } else {
            &step.redo
        };
        if let Some(own) = own {
            let out = own(be)?;
            return Ok(if out.is_object() {
                out
            } else {
                json!({"ok": truthy(Some(&out))})
            });
        }
        if step.ids.is_empty() {
            return Ok(json!({"ok": false, "error": "That change can't be put back."}));
        }
        be.call(
            "put_back",
            vec![json!(step.ids), json!(which), json!(step.title)],
        )
    }

    /// The newest step's "before"; it moves to Redo. The lock is let go while it runs.
    pub fn undo(&self, be: &dyn Backend) -> Result<Value, Failure> {
        let Some(step) = self.lists().done.last().cloned() else {
            return Ok(json!({"ok": false, "error": "There's nothing to undo."}));
        };
        let out = Self::run(&step, "before", be)?;
        if truthy(get(&out, "ok")) {
            let mut lists = self.lists();
            if lists.done.last().is_some_and(|s| Arc::ptr_eq(s, &step)) {
                if let Some(s) = lists.done.pop() {
                    lists.undone.push(s);
                }
            }
        }
        Ok(out)
    }

    /// The last undone step's "after"; it moves back to Undo.
    pub fn redo(&self, be: &dyn Backend) -> Result<Value, Failure> {
        let Some(step) = self.lists().undone.last().cloned() else {
            return Ok(json!({"ok": false, "error": "There's nothing to redo."}));
        };
        let out = Self::run(&step, "after", be)?;
        if truthy(get(&out, "ok")) {
            let mut lists = self.lists();
            if lists.undone.last().is_some_and(|s| Arc::ptr_eq(s, &step)) {
                if let Some(s) = lists.undone.pop() {
                    lists.done.push(s);
                }
            }
        }
        Ok(out)
    }
}

// ---- Effects and the state -----------------------------------------------------------------

/// What the host does after a state change, in order.
#[derive(Debug, Clone)]
pub enum Effect {
    Changed,
    /// The list's data was read again (`revision` rose).
    RevisionChanged,
    /// The status line's text changed (the counts, the size).
    StatusChanged,
    BusyChanged,
    StepsChanged,
    PlanningChanged,
    /// `result(map)`.
    Result(Value),
    /// Run on the Qt thread at the next turn of the event loop ([`run_main`]).
    Main(Job),
    /// Run on a program thread; its value comes back to [`finish`] on the Qt thread.
    Thread(Job),
    /// (Re)start a plan's timer: after `delay_ms` ([`PLAN_SETTLE_MS`] for a plan, 0 for a
    /// read), [`plan_timeout`].
    PlanTimer {
        op: String,
        generation: u64,
        delay_ms: u64,
    },
    /// After [`GROUP_LIMIT_MS`], [`group_timeout`].
    GroupTimer {
        token: String,
    },
    /// Measure the Library's size on a program thread ([`measure`]), then [`take_size`].
    Measure,
}

/// What `_now` did before its step.
#[derive(Debug)]
pub enum Now {
    /// Refused (a change runs, an empty name): its Result went out.
    Refused,
    /// Ran from `since`, with this Result to send after the step and the refresh.
    Ran(f64, Value),
}

/// An action recorded for Undo with its own Undo and Redo (`_action`).
#[derive(Clone, Debug)]
pub struct Action {
    title: String,
    work: Work,
}

#[derive(Clone, Debug)]
struct Plan {
    ticket: i64,
    method: String,
    args: Vec<Value>,
}

#[derive(Clone, Debug, Default)]
struct PlanTimer {
    active: bool,
    generation: u64,
}

/// What the last refresh read: the devices and the settings.
type LastRead = (Vec<Value>, Option<Map<String, Value>>);

/// The model's state: the list ([`Library`]) and the changes, plans and steps.
pub struct Ops {
    pub lib: Library,
    ticket: i64,
    busy_op: String,
    busy_keys: Vec<String>,
    since: Option<f64>,
    action: Option<Action>,
    /// op -> the newest plan asked for, in the order first asked (Python's dict).
    plans: Vec<(String, Plan)>,
    plan_running: HashSet<String>,
    timers: Vec<(String, PlanTimer)>,
    /// The History group a Remove from Library is recorded in (S51-S52).
    group: String,
    sizing: bool,
    resize: bool,
    /// Counts the reads of the list that brought something new (QML's `revision`).
    revision: i32,
    /// The `devices()` and `settings()` of the last read.
    last_read: Option<LastRead>,
    /// The next read counts even when its JSON is the same: the stick or the open profile may
    /// have changed.
    stale: bool,
    pub steps: Arc<Steps>,
    out: Vec<Effect>,
}

impl Default for Ops {
    fn default() -> Self {
        Self::new()
    }
}

impl Ops {
    pub fn new() -> Ops {
        Ops {
            lib: Library::new(),
            ticket: 0,
            busy_op: String::new(),
            busy_keys: Vec::new(),
            since: None,
            action: None,
            plans: Vec::new(),
            plan_running: HashSet::new(),
            timers: Vec::new(),
            group: String::new(),
            sizing: false,
            resize: false,
            revision: 0,
            last_read: None,
            stale: false,
            steps: Steps::new(),
            out: Vec::new(),
        }
    }

    /// The effects so far, in order; the host performs them.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.out)
    }

    fn emit(&mut self, effect: Effect) {
        self.out.push(effect);
    }

    fn result(&mut self, op: &str, value: &Value) {
        let res = result(op, value);
        self.emit(Effect::Result(res));
    }

    /// `changed` after a list or selection rule ran.
    pub fn out_changed(&mut self) {
        self.emit(Effect::Changed);
    }

    /// `result(_result(op, value))` for a refusal the shell decides (a wrong file type).
    pub fn out_result(&mut self, op: &str, value: Value) {
        self.result(op, &value);
    }

    // | Properties

    pub fn busy(&self) -> bool {
        self.lib.busy
    }

    pub fn revision(&self) -> i32 {
        self.revision
    }

    /// The next [`refresh`](Self::refresh) raises `revision` even when it reads the same
    /// lists (the stick, a module file or the open profile may have changed).
    pub fn mark_stale(&mut self) {
        self.stale = true;
    }

    /// `import_configuration` onto a stick that is not in the list any more: refused, never a
    /// separate device. True when it was refused (its Result went out).
    pub fn refuse_missing_stick(&mut self, stick_key: &str) -> bool {
        if stick_key.is_empty() || self.lib.device(stick_key).is_some() {
            return false;
        }
        self.result("import", &json!({"ok": false, "error": STICK_GONE_TEXT}));
        true
    }

    pub fn busy_keys(&self) -> &[String] {
        &self.busy_keys
    }

    pub fn busy_op(&self) -> &str {
        &self.busy_op
    }

    pub fn planning(&self) -> bool {
        !self.plans.is_empty() || !self.plan_running.is_empty()
    }

    pub fn group(&self) -> &str {
        &self.group
    }

    fn timer(&mut self, op: &str) -> &mut PlanTimer {
        if let Some(at) = self.timers.iter().position(|(o, _)| o == op) {
            return &mut self.timers[at].1;
        }
        self.timers.push((op.to_owned(), PlanTimer::default()));
        let last = self.timers.len() - 1;
        &mut self.timers[last].1
    }

    /// A plan for `op` waits and its timer has fired (`timer is not None and not
    /// timer.isActive()`).
    pub fn plan_waiting(&self, op: &str) -> bool {
        self.plans.iter().any(|(o, _)| o == op)
            && self.timers.iter().any(|(o, t)| o == op && !t.active)
    }

    // | Reading the Library

    /// `refresh`: reads the Library again; while a change runs it waits for it.
    pub fn refresh(&mut self, be: &dyn Backend) {
        if self.lib.busy {
            return;
        }
        let devices = match be.call("devices", vec![]) {
            Ok(Value::Array(list)) => Some(list),
            Ok(_) => {
                log::error!(target: "system", "Device Library: list failed");
                None
            }
            Err(f) => {
                f.log("Device Library: list failed");
                None
            }
        };
        let settings = match be.call("settings", vec![]) {
            Ok(Value::Object(map)) => Some(map),
            Ok(_) => {
                log::error!(target: "system", "Device Library: settings failed");
                None
            }
            Err(f) => {
                f.log("Device Library: settings failed");
                None
            }
        };
        let stale = std::mem::take(&mut self.stale);
        let read = (devices.clone().unwrap_or_default(), settings.clone());
        if !stale && self.last_read.as_ref() == Some(&read) {
            self.measure();
            return;
        }
        self.last_read = Some(read);
        self.lib.refresh(devices, settings, &mut BackendReads(be));
        self.revision += 1;
        self.emit(Effect::Changed);
        self.emit(Effect::RevisionChanged);
        self.emit(Effect::StatusChanged);
        self.measure();
    }

    /// `_measure`: the Library's size on disk, measured in the background (S4).
    fn measure(&mut self) {
        if self.sizing {
            self.resize = true;
            return;
        }
        self.sizing = true;
        self.resize = false;
        self.emit(Effect::Measure);
    }

    /// The size thread could not start.
    pub fn measure_failed(&mut self) {
        self.sizing = false;
    }

    /// `_take_size`.
    pub fn take_size(&mut self, value: i64) {
        self.sizing = false;
        self.lib.take_size(value);
        self.emit(Effect::StatusChanged);
        if self.resize {
            self.measure();
        }
    }

    // | Quick writes, done at once (S7, S13, S49)

    /// `rename`: a device's name can't be empty; a configuration's can (10 S73).
    pub fn rename(&mut self, be: &dyn Backend, key: &str, name: &str) -> Result<Now, Failure> {
        let name = win::python_strip(name);
        if name.is_empty() && self.lib.kind(key) == "device" {
            self.result(
                "rename",
                &json!({"ok": false, "error": "The name can't be empty. Type a name and try again."}),
            );
            return Ok(Now::Refused);
        }
        self.now(be, "rename", "rename", vec![json!(key), json!(name)])
    }

    /// Reset Name (10 S68): the same quick write as `rename`, with no name to give.
    pub fn reset_name(&mut self, be: &dyn Backend, key: &str) -> Result<Now, Failure> {
        self.now(be, "resetName", "reset_name", vec![json!(key)])
    }

    /// `_now`'s start: a quick write on the Qt thread, refused while a change runs. Its step,
    /// refresh and Result follow in [`now`] (each sends its signal before the next runs).
    pub fn now(
        &mut self,
        be: &dyn Backend,
        op: &str,
        method: &str,
        args: Vec<Value>,
    ) -> Result<Now, Failure> {
        if self.lib.busy {
            self.result(op, &json!({"ok": false, "error": BUSY_TEXT}));
            return Ok(Now::Refused);
        }
        let since = step_start(be)?;
        let res = match be.call(method, args) {
            Ok(v) => result(op, &v),
            Err(f) => {
                let text = f.text.clone();
                f.log(&format!("Device Library: {op} failed"));
                result(op, &json!({"ok": false, "error": text}))
            }
        };
        Ok(Now::Ran(since, res))
    }

    /// `_now`'s end: the Result; true when it is ok.
    pub fn now_end(&mut self, res: Value) -> bool {
        let ok = truthy(get(&res, "ok"));
        self.emit(Effect::Result(res));
        ok
    }

    // | Changes, one at a time

    /// `_start`: a change (or, `change` false, background work); its Result comes back with
    /// op and the returned ticket. A change is refused while another runs (0). `title`:
    /// one History entry, undone from its autosaves and redone by running it again.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        be: &dyn Backend,
        op: &str,
        work: Work,
        change: bool,
        main: bool,
        keys: &[String],
        title: &str,
    ) -> Result<i64, Failure> {
        if change && self.lib.busy {
            self.result(op, &json!({"ok": false, "error": BUSY_TEXT}));
            return Ok(0);
        }
        self.ticket += 1;
        let ticket = self.ticket;
        let mut work = work;
        if change {
            self.lib.busy = true;
            self.busy_op = op.to_owned();
            self.busy_keys = keys.iter().filter(|k| !k.is_empty()).cloned().collect();
            self.emit(Effect::BusyChanged);
            if !NOT_STEPS.contains(&op) {
                if self.since.is_none() {
                    // Python raised here: busy stays on, nothing runs.
                    self.since = Some(step_start(be)?);
                }
                if !title.is_empty() {
                    self.action = Some(Action {
                        title: title.to_owned(),
                        work: work.clone(),
                    });
                    work = grouped(be, title, work);
                }
            }
        }
        let job = Job {
            op: op.to_owned(),
            ticket,
            work,
            change,
        };
        self.emit(if main {
            Effect::Main(job)
        } else {
            Effect::Thread(job)
        });
        Ok(ticket)
    }

    /// `_finish`'s start: a Remove from Library's group ends, busy goes off. Returns the
    /// Result map (Python raised out of `_finish` when the group's end raised).
    pub fn finish_begin(
        &mut self,
        be: &dyn Backend,
        op: &str,
        ticket: i64,
        value: &Value,
        change: bool,
    ) -> Result<Value, Failure> {
        let mut res = result(op, value);
        if let Value::Object(map) = &mut res {
            map.insert("ticket".to_owned(), json!(ticket));
        }
        if op == "remove" || op == "deleteMany" {
            self.end_remove(be)?;
        }
        if change {
            self.lib.busy = false;
            self.busy_op.clear();
            self.busy_keys.clear();
            self.emit(Effect::BusyChanged);
        }
        Ok(res)
    }

    /// `_finish`'s step for Undo (a change only).
    pub fn finish_step(&mut self, be: &dyn Backend, op: &str, res: &Value) {
        if NOT_STEPS.contains(&op) {
            self.emit(Effect::StepsChanged);
        } else {
            let action = self.action.take();
            let since = self.since.take();
            let ok = truthy(get(res, "ok"));
            self.take_step(be, since, if ok { action } else { None });
        }
    }

    /// `_finish`'s end: the Result. Returns the plans that waited for a change.
    pub fn finish_end(&mut self, res: Value, change: bool) -> Vec<String> {
        self.emit(Effect::Result(res));
        if change {
            self.plans.iter().map(|(op, _)| op.clone()).collect()
        } else {
            Vec::new()
        }
    }

    // | Plans

    /// `_plan`: only the newest asked for each op runs, [`PLAN_SETTLE_MS`] after the last ask.
    pub fn plan(&mut self, op: &str, method: &str, args: Vec<Value>) -> i64 {
        self.plan_after(op, method, args, PLAN_SETTLE_MS)
    }

    /// A read the window waits for (what a configuration holds, its map, a comparison, what a
    /// file holds): the plan rule with nothing to settle, so it runs at the next turn of the
    /// event loop. Only the newest ticket of each op answers.
    pub fn read(&mut self, op: &str, method: &str, args: Vec<Value>) -> i64 {
        self.plan_after(op, method, args, 0)
    }

    fn plan_after(&mut self, op: &str, method: &str, args: Vec<Value>, delay_ms: u64) -> i64 {
        let was = self.planning();
        self.ticket += 1;
        let ticket = self.ticket;
        let plan = Plan {
            ticket,
            method: method.to_owned(),
            args,
        };
        match self.plans.iter_mut().find(|(o, _)| o == op) {
            Some(slot) => slot.1 = plan,
            None => self.plans.push((op.to_owned(), plan)),
        }
        let timer = self.timer(op);
        timer.generation += 1;
        timer.active = true;
        let generation = timer.generation;
        self.emit(Effect::PlanTimer {
            op: op.to_owned(),
            generation,
            delay_ms,
        });
        if !was {
            self.emit(Effect::PlanningChanged);
        }
        ticket
    }

    /// The settle timer fired; true when it is the op's current timer (then the plan runs).
    pub fn plan_fired(&mut self, op: &str, generation: u64) -> bool {
        let timer = self.timer(op);
        if !timer.active || timer.generation != generation {
            return false;
        }
        timer.active = false;
        true
    }

    /// `_run_plan`'s start: none while one of this op runs or a change does (the newest runs
    /// when that is back). The plan leaves the waiting ones and is marked running.
    pub fn begin_plan(&mut self, op: &str) -> Option<PlanJob> {
        if self.plan_running.contains(op) || self.lib.busy {
            return None;
        }
        let at = self.plans.iter().position(|(o, _)| o == op)?;
        let (_, plan) = self.plans.remove(at);
        self.plan_running.insert(op.to_owned());
        Some(PlanJob {
            op: op.to_owned(),
            ticket: plan.ticket,
            method: plan.method,
            args: plan.args,
        })
    }

    /// `_take_plan`'s first part: the Result. True when a newer plan of this op waits with its
    /// timer done (it runs now).
    pub fn take_plan(&mut self, op: &str, ticket: i64, value: &Value) -> bool {
        self.plan_running.remove(op);
        let mut res = result(op, value);
        if let Value::Object(map) = &mut res {
            map.insert("ticket".to_owned(), json!(ticket));
        }
        self.emit(Effect::Result(res));
        self.plan_waiting(op)
    }

    /// `_take_plan`'s end: `planningChanged` when nothing is planned any more.
    pub fn plans_settled(&mut self) {
        if !self.planning() {
            self.emit(Effect::PlanningChanged);
        }
    }

    // | Undo and Redo steps (S53)

    /// `_take_step`: the action that started at `since` has ended; what it recorded is a step
    /// for Undo. Copy, Swap, Change vJoy Output and Make Active (`action`) undo from the
    /// autosaves they kept and redo by running again.
    pub fn take_step(&mut self, be: &dyn Backend, since: Option<f64>, action: Option<Action>) {
        let Some(since) = since else {
            return;
        };
        let (mut undo, mut redo): (Option<Own>, Option<Own>) = (None, None);
        let title = action.as_ref().map(|a| a.title.clone()).unwrap_or_default();
        if let Some(action) = action {
            let kept = Arc::new(Mutex::new(last_change(be)));
            // What the last Undo changed, for the Redo after it.
            let put_back: Arc<Mutex<PutBack>> = Arc::default();
            let told = Arc::clone(&put_back);
            let undo_title = format!("Undid {}", action.title);
            let held = Arc::clone(&kept);
            undo = Some(Arc::new(move |be: &dyn Backend| {
                let change = held.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let work = if has(be, "undo_change") {
                    call("undo_change", vec![change])
                } else {
                    call("undo_last", vec![])
                };
                let out = grouped(be, &undo_title, work).run(be)?;
                if truthy(get(&out, "ok")) {
                    let changed = get(&out, "changed").filter(|c| c.is_array()).cloned();
                    *told.lock().unwrap_or_else(|e| e.into_inner()) =
                        changed.map(|c| (c, last_change(be)));
                }
                Ok(out)
            }));
            let (redo_title, work) = (action.title.clone(), action.work.clone());
            redo = Some(Arc::new(move |be: &dyn Backend| {
                let undone = put_back.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let again = followed(be, work.clone(), &undone);
                let out = grouped(be, &redo_title, again).run(be)?;
                if out.is_object() && truthy(get(&out, "ok")) {
                    let change = last_change(be);
                    *kept.lock().unwrap_or_else(|e| e.into_inner()) = change;
                }
                Ok(out)
            }));
        }
        if let Err(f) = self.steps.note(be, since, &title, undo, redo) {
            f.log("Device Library: no Undo step");
        }
        self.emit(Effect::StepsChanged);
    }

    /// `undo` / `redo`: 0 when there is nothing to put back or do again.
    pub fn undo(&mut self, be: &dyn Backend, redo: bool) -> Result<i64, Failure> {
        let text = if redo {
            self.steps.redo_text()
        } else {
            self.steps.undo_text()
        };
        if text.is_empty() {
            return Ok(0);
        }
        let steps = Arc::clone(&self.steps);
        let (op, work) = if redo {
            ("redo", Work::Redo(steps))
        } else {
            ("undo", Work::Undo(steps))
        };
        self.start(be, op, work, true, true, &[], "")
    }

    // | Remove from Library and Clear Setup: one History entry (S51-S52)

    /// `removalPlan`: what Remove from Library would remove.
    pub fn removal_plan(&self, be: &dyn Backend, key: &str) -> Value {
        match be.call("removal_plan", vec![json!(key)]) {
            Ok(Value::Object(map)) => Value::Object(map),
            Ok(v) if !truthy(Some(&v)) => json!({}),
            Ok(_) => {
                log::error!(target: "system", "Device Library: removal plan");
                win::removal_plan_fallback(self.lib.device(key))
            }
            Err(f) => {
                f.log("Device Library: removal plan");
                win::removal_plan_fallback(self.lib.device(key))
            }
        }
    }

    fn what(&self, be: &dyn Backend, key: &str) -> String {
        let plan = self.removal_plan(be, key);
        for name in ["shown", "name"] {
            if let Some(v) = get(&plan, name).filter(|v| truthy(Some(v))) {
                return py_str(v);
            }
        }
        "a device".to_owned()
    }

    /// `self._group = begin_group(title)`, `self._since = started()`, then the time limit.
    /// Python raised out of the slot when either raised (the group stays as far as it got).
    fn begin_group(&mut self, be: &dyn Backend, title: &str) -> Result<(), Failure> {
        let token = py_str(&be.call("begin_group", vec![json!(title)])?);
        self.group = token.clone();
        self.since = Some(step_start(be)?);
        // A window that never ends it doesn't hold History's records.
        self.emit(Effect::GroupTimer { token });
        Ok(())
    }

    /// `beginRemove`: everything recorded on the Qt thread from now joins one History entry
    /// until that removal's result, or [`end_remove`](Self::end_remove).
    pub fn begin_remove(&mut self, be: &dyn Backend, keys: &[Value]) -> Result<(), Failure> {
        if !has(be, "history") {
            return Ok(());
        }
        self.end_remove(be)?;
        let clean: Vec<String> = keys.iter().map(py_str).filter(|k| !k.is_empty()).collect();
        let what = if clean.len() == 1 {
            self.what(be, &clean[0])
        } else {
            format!("{} devices", clean.len())
        };
        self.begin_group(be, &format!("Removed {what} from the Device Library"))
    }

    /// `beginClearSetup` (S52): Clear Setup's autosave and module file delete are one entry.
    pub fn begin_clear_setup(&mut self, be: &dyn Backend, key: &str) -> Result<(), Failure> {
        if !has(be, "history") {
            return Ok(());
        }
        self.end_remove(be)?;
        let what = self.what(be, key);
        self.begin_group(be, &format!("Cleared the setup of {what}"))
    }

    pub fn end_remove(&mut self, be: &dyn Backend) -> Result<(), Failure> {
        let token = self.group.clone();
        self.end(be, &token)
    }

    /// `_end(token)`: the group's end (a stale token is ignored). Python let `end_group`'s
    /// raise escape (the group is already let go then, no step is taken).
    pub fn end(&mut self, be: &dyn Backend, token: &str) -> Result<(), Failure> {
        if token.is_empty() || token != self.group || !has(be, "history") {
            return Ok(());
        }
        self.group.clear();
        be.call("end_group", vec![json!(token)])?;
        if !self.lib.busy {
            // Clear Setup ends here, with no change of the model's own.
            let since = self.since.take();
            self.take_step(be, since, None);
        }
        Ok(())
    }

    /// `_removing(fn, *args)`'s targets: each key's (name, guid) now.
    pub fn removing(&self, inner: Work, keys: Vec<String>) -> Work {
        let targets = keys
            .iter()
            .map(|k| (k.clone(), self.lib.target(k)))
            .collect();
        Work::Removing {
            inner: Box::new(inner),
            keys,
            targets,
        }
    }

    // | Small reads

    /// `settings()`: the Library's settings, or the last read when it fails.
    pub fn settings(&self, be: &dyn Backend) -> Value {
        match be.call("settings", vec![]) {
            Ok(Value::Object(map)) => Value::Object(map),
            _ => Value::Object(self.lib.settings.clone()),
        }
    }

    /// `tidyPreview`: what Tidy would remove (nothing is removed here).
    pub fn tidy_preview(&self, be: &dyn Backend, months: i64) -> Value {
        match be.call("tidy_preview", vec![json!(months)]) {
            Ok(Value::Array(list)) => Value::Array(list),
            Ok(_) => {
                log::error!(target: "system", "Device Library: tidy preview failed");
                json!([])
            }
            Err(f) => {
                f.log("Device Library: tidy preview failed");
                json!([])
            }
        }
    }

    /// `vjoyNumbers`: the vJoy devices that exist, sorted, each once.
    pub fn vjoy_numbers(&self, be: &dyn Backend) -> Vec<i64> {
        if !has(be, "vjoy_ids") {
            return Vec::new();
        }
        let ids = match be.call("vjoy_ids", vec![]) {
            Ok(Value::Array(list)) => list.iter().map(py_int).collect::<Option<Vec<i64>>>(),
            Ok(_) => None,
            Err(f) => {
                f.log("Device Library: vJoy list");
                return Vec::new();
            }
        };
        match ids {
            Some(mut ids) => {
                ids.sort_unstable();
                ids.dedup();
                ids
            }
            None => {
                log::error!(target: "system", "Device Library: vJoy list");
                Vec::new()
            }
        }
    }

    /// `profilesUsing`: the open profile's row is read here; the saved ones in the background.
    pub fn profiles_using(&mut self, be: &dyn Backend, guids: &[Value], always_open: bool) -> i64 {
        let clean = win::clean_guids(guids);
        let row = match be.call("open_profile_row", vec![json!(clean), json!(true)]) {
            Ok(Value::Null) => None,
            Ok(v) => Some(v),
            Err(f) => {
                f.log("Device Library: open profile");
                None
            }
        };
        let (open_path, row) = win::profiles_open_row(row.as_ref(), always_open);
        let work = Work::Profiles {
            guids: clean,
            open_path,
            row,
        };
        // Background work (no change) never takes a start time: it can't fail.
        self.start(be, "profiles", work, false, false, &[], "")
            .unwrap_or(0)
    }
}

// ---- The host: who performs the effects ----------------------------------------------------

/// Who owns the state and performs the effects: the cxx-qt model, or a test's driver.
pub trait Host {
    fn ops(&self) -> &std::cell::RefCell<Ops>;
    fn backend(&self) -> Arc<dyn Backend>;
    /// Performs the effects in order (signals, queued jobs, timers). Never called with the
    /// state borrowed.
    fn perform(&mut self, effects: Vec<Effect>);
    /// A refresh asked for while the state was borrowed (see [`refresh`]).
    fn refresh_later(&self) -> &std::cell::Cell<bool>;
}

/// Runs `step` on the state, then performs what it asked for; `None` when the state is
/// already borrowed (a call back from inside a backend call: logged and skipped). A refresh
/// asked for during the step runs at its end, before its signals go out.
pub fn with<T>(host: &mut dyn Host, step: impl FnOnce(&mut Ops, &dyn Backend) -> T) -> Option<T> {
    let be = host.backend();
    let (out, effects) = {
        let Ok(mut ops) = host.ops().try_borrow_mut() else {
            log::error!(target: "system", "Device Library: a call came back while the model was busy");
            return None;
        };
        let out = step(&mut ops, be.as_ref());
        while host.refresh_later().replace(false) {
            // Asked for by a notice (a name, a device): it counts as new.
            ops.mark_stale();
            ops.refresh(be.as_ref());
        }
        (out, ops.take_effects())
    };
    host.perform(effects);
    Some(out)
}

/// `refresh()` for a read that must count even when it finds the same lists: a change ended,
/// or the stick, a module file or the open profile may have changed.
pub fn refresh_stale(host: &mut dyn Host) {
    if let Ok(mut ops) = host.ops().try_borrow_mut() {
        ops.mark_stale();
    }
    refresh(host);
}

/// `refresh()`, called at once (a device's name changed, a device came or went), as Python
/// connected it. When it arrives from inside a step that has the state borrowed (an owner
/// that sends `deviceNamesChanged` while the model calls it, as a rename does), it can't run
/// there: the step holds the only `&mut` to the state, and a second one would alias it. It
/// runs at the end of that step instead, before the step's signals go out
/// (`test_device_library_rust_parity.py::test_a_rename_that_tells_names_changed_refreshes_at_its_end`).
pub fn refresh(host: &mut dyn Host) {
    if host.ops().try_borrow_mut().is_err() {
        host.refresh_later().set(true);
        return;
    }
    with(host, |ops, be| ops.refresh(be));
}

/// `_now`: the quick write, then its step (stepsChanged), the refresh (changed) and the
/// Result, each sent before the next runs, as Python did. `slot` names it when Python raised.
pub fn now(
    host: &mut dyn Host,
    slot: &str,
    begin: impl FnOnce(&mut Ops, &dyn Backend) -> Result<Now, Failure>,
) -> bool {
    match with(host, begin) {
        Some(Ok(Now::Ran(since, res))) => {
            with(host, |ops, be| ops.take_step(be, Some(since), None));
            refresh(host);
            with(host, |ops, _| ops.now_end(res)).unwrap_or(false)
        }
        Some(Err(failure)) => {
            raised(slot, &failure);
            false
        }
        Some(Ok(Now::Refused)) | None => false,
    }
}

/// `on_main`: a change's work on the Qt thread inside `library_profiles.responsive()`, then
/// its end. Nothing is borrowed while it runs. Python's scope raising stopped `on_main` there
/// (the change stays busy, as it did).
pub fn run_main(host: &mut dyn Host, job: Job) {
    let be = host.backend();
    if let Err(failure) = be.call("responsive_enter", vec![]) {
        raised("on_main", &failure);
        return;
    }
    let value = job.execute(be.as_ref());
    finish(host, &job.op, job.ticket, &value, job.change);
    if let Err(failure) = be.call("responsive_exit", vec![]) {
        raised("on_main", &failure);
    }
}

/// `_finish`: a change's value is back (on the Qt thread). Busy goes off (busyChanged), the
/// step is taken (stepsChanged), the list is read again (changed), the Result goes out, each
/// sent before the next runs as Python did; then the plans asked for meanwhile run.
pub fn finish(host: &mut dyn Host, op: &str, ticket: i64, value: &Value, change: bool) {
    let res = match with(host, |ops, be| {
        ops.finish_begin(be, op, ticket, value, change)
    }) {
        Some(Ok(res)) => res,
        Some(Err(failure)) => {
            raised("_finish", &failure);
            return;
        }
        None => return,
    };
    if change {
        with(host, |ops, be| ops.finish_step(be, op, &res));
        refresh_stale(host);
    }
    let waiting = with(host, |ops, _| ops.finish_end(res, change)).unwrap_or_default();
    for plan_op in waiting {
        let ready = host
            .ops()
            .try_borrow()
            .is_ok_and(|ops| ops.plan_waiting(&plan_op));
        if ready {
            run_plan(host, &plan_op);
        }
    }
}

/// A plan's settle timer fired.
pub fn plan_timeout(host: &mut dyn Host, op: &str, generation: u64) {
    if with(host, |ops, _| ops.plan_fired(op, generation)) == Some(true) {
        run_plan(host, op);
    }
}

/// `_run_plan` and `_take_plan`: the plan runs on the Qt thread inside responsive(), with
/// nothing borrowed; its Result goes out; a newer plan of the op whose timer is done runs.
/// The scope raising is the plan's failure, as Python's `try` around it caught it.
pub fn run_plan(host: &mut dyn Host, op: &str) {
    let Some(Some(job)) = with(host, |ops, _| ops.begin_plan(op)) else {
        return;
    };
    let be = host.backend();
    let failed = |failure: Failure| {
        let text = failure.text.clone();
        failure.log(&format!("Device Library: {op} failed"));
        json!({"ok": false, "error": text})
    };
    let value = match be.call("responsive_enter", vec![]) {
        Err(failure) => failed(failure),
        Ok(_) => {
            let value = job.execute(be.as_ref());
            match be.call("responsive_exit", vec![]) {
                Ok(_) => value,
                Err(failure) => failed(failure),
            }
        }
    };
    let again = with(host, |ops, _| ops.take_plan(op, job.ticket, &value));
    if again == Some(true) {
        run_plan(host, op);
    }
    with(host, |ops, _| ops.plans_settled());
}

/// The Remove from Library group's time limit ran out (Python's single shot `_end`).
pub fn group_timeout(host: &mut dyn Host, token: &str) {
    if let Some(Err(failure)) = with(host, |ops, be| ops.end(be, token)) {
        raised("_end", &failure);
    }
}

/// The size measure's value is back.
pub fn take_size(host: &mut dyn Host, value: i64) {
    with(host, |ops, _| ops.take_size(value));
}

/// The size measure (on a program thread): `int(size_bytes())`, -1 when unknown.
pub fn measure(be: &dyn Backend) -> i64 {
    match be.call("size_bytes", vec![]) {
        Ok(v) => py_int(&v).unwrap_or(-1),
        Err(_) => -1,
    }
}

#[cfg(test)]
mod tests;
