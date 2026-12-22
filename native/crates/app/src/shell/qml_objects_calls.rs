// SPDX-License-Identifier: GPL-3.0-only

//! The control API's QML object calls (13 S133; 01 S218): `qml.objects {mark?, since?, top?}`
//! sets the census's mark or answers the QML objects made, ended and alive by type and file
//! since it; `qml.objects.now {top?}` counts every QML object that exists now, with no mark,
//! no hooks and no restart.
//!
//! Both only read and run on the window thread (the census reads types there). The census is
//! counted only while Memory › QML objects is ticked with Tracing on, or from the start with
//! `--qml-census`; a call never starts it (`not_ready` while it is off).

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use gremlin_core::trace_memory::{CensusRead, CensusSource};
use gremlin_ui::qml_census::{self, QtCensus};
use serde_json::{json, Map, Value};

/// How many types an answer lists by default and at most.
const TOP_DEFAULT: usize = 20;
const TOP_MAX: usize = 200;

/// The answer while the census is off.
pub(crate) const OFF_TEXT: &str = "The census is off: tick Memory \u{203a} QML objects and turn \
                                   Tracing on, or start with --qml-census.";

/// What the calls need of the census (the program: Qt's; tests: a fake). Window thread.
pub(crate) trait Census: Send + Sync {
    fn counting(&self) -> bool;
    /// Sets the mark; false while off.
    fn mark(&self) -> bool;
    fn read(&self, top: usize) -> Result<CensusRead, String>;
    /// `{"total", "windows", "took_ms", "types": [{"type_name", "file", "count"}]}`.
    fn now(&self, top: usize) -> Result<Value, String>;
}

/// The program's census over Qt's object hooks.
struct Live;

impl Census for Live {
    fn counting(&self) -> bool {
        qml_census::counting()
    }
    fn mark(&self) -> bool {
        qml_census::mark()
    }
    fn read(&self, top: usize) -> Result<CensusRead, String> {
        QtCensus.read(top)
    }
    fn now(&self, top: usize) -> Result<Value, String> {
        qml_census::now(top)
    }
}

fn off() -> CallError {
    CallError::new(OFF_TEXT, Code::NotReady)
}

fn flag(args: &Map<String, Value>, name: &str) -> bool {
    args.get(name).and_then(Value::as_bool).unwrap_or(false)
}

fn top_of(args: &Map<String, Value>) -> usize {
    args.get("top")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .map_or(TOP_DEFAULT, |n| n.clamp(1, TOP_MAX))
}

fn top_arg() -> Arg {
    Arg::new(ArgType::Int)
        .min(1.0)
        .max(200.0) // TOP_MAX
        .help("How many types, most first (20 if not given).")
}

fn objects(census: &dyn Census, args: &Map<String, Value>) -> Result<Value, CallError> {
    let mark = flag(args, "mark");
    if mark && flag(args, "since") {
        return Err(CallError::new(
            "Give mark or since, not both: set the mark first, then ask since it.",
            Code::BadArgs,
        ));
    }
    if !census.counting() {
        return Err(off());
    }
    if mark {
        if !census.mark() {
            return Err(off());
        }
        return Ok(json!({"counting": true, "marked": true}));
    }
    let top = top_of(args);
    let read = census.read(top).map_err(CallError::failed)?;
    if !read.counting {
        return Err(off());
    }
    let mut answer = serde_json::to_value(&read).map_err(|e| CallError::failed(e.to_string()))?;
    answer["top"] = json!(top);
    Ok(answer)
}

fn objects_now(census: &dyn Census, args: &Map<String, Value>) -> Result<Value, CallError> {
    census.now(top_of(args)).map_err(CallError::failed)
}

/// Registers the two calls over the program's census.
pub(crate) fn register(api: &ControlApi) {
    register_over(api, Arc::new(Live));
}

/// One call's work over a census.
type CensusWork = fn(&dyn Census, &Map<String, Value>) -> Result<Value, CallError>;

/// The same over any census (the tests').
pub(crate) fn register_over(api: &ControlApi, census: Arc<dyn Census>) {
    let add = |name: &str, spec: CallSpec, work: CensusWork| {
        let census = Arc::clone(&census);
        let handler: Handler = Arc::new(move |args| work(&*census, args));
        api.register(name, spec, handler);
    };
    add(
        "qml.objects",
        CallSpec::new(
            "QML objects made, ended and alive by type and file since the mark {mark?, since?, \
             top?}; mark: true sets the mark. Needs the census on (Memory \u{203a} QML objects \
             ticked with Tracing on, or --qml-census).",
        )
        .reads()
        .main_thread()
        .arg(
            "mark",
            Arg::new(ArgType::Bool).help("true: set the mark (every count starts again)."),
        )
        .arg(
            "since",
            Arg::new(ArgType::Bool).help("true: the counts since the mark (also the default)."),
        )
        .arg("top", top_arg()),
        objects,
    );
    add(
        "qml.objects.now",
        CallSpec::new(
            "Every QML object that exists now, counted by type and file in all windows and the \
             engines' root objects {top?}; no mark, no restart, works with the census off.",
        )
        .reads()
        .main_thread()
        .arg("top", top_arg()),
        objects_now,
    );
}

#[cfg(test)]
mod tests;
