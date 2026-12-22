// SPDX-License-Identifier: GPL-3.0-only

//! `qml.debug.status` and `qml.debug.start` (13 S134; 01 S220).
//!
//! `qml.debug.status` answers the server as `qml_debug` started it (off unless this start had
//! `--qml-debug`). `qml.debug.start` is a `program.restart` (the same checks for unsaved work,
//! the quit after the answer) whose next start gets `--qml-debug` with the asked set and
//! connection: the server starts only at a start, before the QML engine is made, and is never
//! remembered (a later plain restart starts without it). It is refused in test mode (a test
//! copy gets the flag from whoever starts it) and without `confirm: true` (a connected tool can
//! run code in the program).

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, LONG_TIMEOUT};
use serde_json::{json, Map, Value};

use crate::qml_debug::{self, QmlDebugStatus};
use crate::start_flags::{NextStart, QmlDebugAsk, Services, Transport};

/// What `qml.debug.status` says about measuring with the server on (01 S220).
pub(crate) const MEASURING_NOTE: &str = "memory and speed figures: profiler set alone";
/// Who asked, as the restarted copy's log line and status say it.
pub(crate) const ASKED_BY: &str = "control API (qml.debug.start)";

/// `program.restart` with the next start's flags: the call's `save` / `discard` arguments
/// and the flags; its answer.
pub(crate) type Restart =
    Arc<dyn Fn(&Map<String, Value>, NextStart) -> Result<Value, CallError> + Send + Sync>;

/// Registers both calls; `restart` is `program.restart`'s own path (ctl_calls).
pub(crate) fn register(api: &ControlApi, test_mode: bool, restart: Restart) {
    api.register(
        "qml.debug.status",
        CallSpec::new(
            "Whether the QML debug server is on, its services, its connection and who asked \
             (13 S134).",
        )
        .reads(),
        Arc::new(|_: &Map<String, Value>| Ok(status_answer(qml_debug::status().as_ref()))),
    );
    api.register(
        "qml.debug.start",
        CallSpec::new(
            "Restarts the program with the QML debug server on {services?, transport?, save?, \
             discard?, confirm}: services all (the default) or a comma list of debugger, \
             inspector, profiler, native, preview, messages, eventreplay; transport tcp (the \
             default: 127.0.0.1 at a port picked at start), local:<name> or native. The same \
             checks for unsaved work as program.restart; refused in test mode and without \
             confirm: true.",
        )
        .main_thread()
        .arg(
            "services",
            Arg::new(ArgType::Str).help("all (the default) or a comma list of service sets."),
        )
        .arg(
            "transport",
            Arg::new(ArgType::Str).help("tcp (the default), local:<name> or native."),
        )
        .arg(
            "save",
            Arg::new(ArgType::Bool).help("true: save the open profile's changes first."),
        )
        .arg(
            "discard",
            Arg::new(ArgType::Bool).help("true: end without saving any unsaved changes."),
        )
        .arg(
            "confirm",
            Arg::new(ArgType::Bool)
                .help("true: start it (a connected tool can run code in the program)."),
        )
        .timeout(LONG_TIMEOUT)
        .ends_program(),
        Arc::new(move |args: &Map<String, Value>| start(args, test_mode, &restart)),
    );
}

/// `qml.debug.status`'s answer.
pub(crate) fn status_answer(status: Option<&QmlDebugStatus>) -> Value {
    match status.filter(|s| s.on) {
        Some(s) => json!({
            "on": true,
            "services": s.services,
            "transport": s.transport,
            "address": s.address,
            "asked_by": s.asked_by,
            "since": s.since,
            "measuring_note": MEASURING_NOTE,
        }),
        None => json!({
            "on": false,
            "services": [],
            "transport": null,
            "address": null,
            "asked_by": null,
            "since": null,
            "measuring_note": MEASURING_NOTE,
        }),
    }
}

fn start(
    args: &Map<String, Value>,
    test_mode: bool,
    restart: &Restart,
) -> Result<Value, CallError> {
    if test_mode {
        return Err(CallError::new(
            "qml.debug.start is refused in test mode; start the test copy with --qml-debug.",
            Code::Refused,
        ));
    }
    if args.get("confirm") != Some(&Value::Bool(true)) {
        return Err(CallError::new(
            "qml.debug.start needs confirm: true: the program restarts with the QML debug \
             server on, and a tool connected to it can run code in the program.",
            Code::Refused,
        ));
    }
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    let services = Services::parse(text("services").unwrap_or("all"))
        .map_err(|why| CallError::new(format!("services: {why}."), Code::BadArgs))?;
    let transport = Transport::parse(text("transport").unwrap_or("tcp"))
        .map_err(|why| CallError::new(format!("transport: {why}."), Code::BadArgs))?;
    let shown = json!({"services": services.names(), "transport": transport.text()});
    let next = NextStart {
        qml_debug: Some(QmlDebugAsk {
            services,
            transport,
        }),
        qt_env: Vec::new(),
        asked_by: ASKED_BY.to_owned(),
    };
    let mut answer = restart(args, next)?;
    if let Value::Object(map) = &mut answer {
        map.insert("qml_debug".to_owned(), shown);
    }
    Ok(answer)
}

#[cfg(test)]
mod tests;
