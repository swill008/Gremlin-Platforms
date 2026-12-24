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
//!
//! `qml.debug.start {now: true}` (13 S157) starts the server in this running copy instead, with
//! no restart: only in a copy started with `--qml-debug-ready` (else refused), still only with
//! `confirm: true`, allowed in a test copy (setting 35), TCP on 127.0.0.1 only. It answers as
//! `qml.debug.status`, plus the started sets that cannot see what was made before the start.
//! The Debug menu's QML Debug Server item (01 S241) uses the restart form with the default
//! services and connection, and `program.restart` to turn it off.

use std::sync::Arc;
use std::time::UNIX_EPOCH;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, LONG_TIMEOUT};
use serde_json::{json, Map, Value};

use super::ctl_calls::MainWindowCalls;
use crate::qml_debug::{self, QmlDebugStatus};
use crate::start_flags::{NextStart, QmlDebugAsk, Services, Transport};

/// What `qml.debug.status` says about measuring with the server on (01 S220).
pub(crate) const MEASURING_NOTE: &str = "memory and speed figures: profiler set alone";
/// Who asked, as the restarted copy's log line and status say it.
pub(crate) const ASKED_BY: &str = "control API (qml.debug.start)";
/// Who asked for a start in the running copy (`now`), as its log line and status say it.
pub(crate) const NOW_ASKED_BY: &str = "control API (qml.debug.start now)";

/// `program.restart` with the next start's flags: the call's `save` / `discard` arguments
/// and the flags; its answer.
pub(crate) type Restart =
    Arc<dyn Fn(&Map<String, Value>, NextStart) -> Result<Value, CallError> + Send + Sync>;

/// The start itself: the services in, the server's state or the reason it did not start out.
pub(crate) type StartFn = Arc<dyn Fn(&Services) -> Result<QmlDebugStatus, String> + Send + Sync>;

/// A start in the running copy (13 S157): whether the copy was started ready, the server's state
/// now, and the start itself (Qt's, on the window thread).
pub(crate) struct Now {
    pub ready: Arc<dyn Fn() -> bool + Send + Sync>,
    pub status: Arc<dyn Fn() -> Option<QmlDebugStatus> + Send + Sync>,
    pub start: StartFn,
    /// Said after a start in this copy took effect, so the window shows the server on (the
    /// footer line and the Debug menu's check mark, 01 S241).
    pub changed: Arc<dyn Fn() + Send + Sync>,
}

impl Now {
    /// The program's own: `qml_debug`'s flag, state and start, its time from the API's clock.
    fn program(api: &ControlApi, window: Arc<dyn MainWindowCalls>) -> Self {
        let clock = api.clock();
        Self {
            ready: Arc::new(qml_debug::ready),
            status: Arc::new(qml_debug::status),
            start: Arc::new(move |services: &Services| {
                let since = clock
                    .now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                qml_debug::start_now(services, NOW_ASKED_BY, super::ctl_calls::iso_utc(since))
            }),
            changed: Arc::new(move || {
                // No window yet: it reads the state when it is made.
                let _ = window.call("qml_debug_changed", &json!([]));
            }),
        }
    }
}

/// Registers both calls; `restart` is `program.restart`'s own path (ctl_calls).
pub(crate) fn register(
    api: &ControlApi,
    test_mode: bool,
    restart: Restart,
    window: Arc<dyn MainWindowCalls>,
) {
    register_with(api, test_mode, restart, Now::program(api, window));
}

/// [`register`] with the running copy's start given (the tests' fakes).
pub(crate) fn register_with(api: &ControlApi, test_mode: bool, restart: Restart, now: Now) {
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
             discard?, without_unfinished?, confirm}: services all (the default) or a comma list of debugger, \
             inspector, profiler, native, preview, messages, eventreplay; transport tcp (the \
             default: 127.0.0.1 at a port picked at start), local:<name> or native. The same \
             checks for unsaved work as program.restart; refused in test mode and without \
             confirm: true. With now: true it starts the server in this running copy instead \
             (13 S157): only in a copy started with --qml-debug-ready, still with confirm: \
             true, allowed in a test copy, tcp on 127.0.0.1 only, and it takes none of save, discard \
             or without_unfinished (bad_args); it answers as \
             qml.debug.status, plus cannot_see_earlier: the started sets that cannot see what \
             was made before the start.",
        )
        .main_thread()
        .arg(
            "now",
            Arg::new(ArgType::Bool).help(
                "true: start the server in this running copy, without a restart (a copy \
                 started with --qml-debug-ready).",
            ),
        )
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
            super::ctl_calls::WITHOUT_UNFINISHED,
            super::ctl_calls::without_unfinished_arg(),
        )
        .arg(
            "confirm",
            Arg::new(ArgType::Bool)
                .help("true: start it (a connected tool can run code in the program)."),
        )
        .timeout(LONG_TIMEOUT)
        .ends_program(),
        Arc::new(move |args: &Map<String, Value>| start(args, test_mode, &restart, &now)),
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
    now: &Now,
) -> Result<Value, CallError> {
    if args.get("now") == Some(&Value::Bool(true)) {
        // A start in this copy ends nothing, saves nothing and asks no save question: say so
        // before any other refusal.
        for key in ["save", "discard", super::ctl_calls::WITHOUT_UNFINISHED] {
            if args.get(key).is_some_and(|v| v != &Value::Bool(false)) {
                return Err(CallError::new(
                    format!(
                        "qml.debug.start {{now: true}} starts the server in this copy and ends \
                         nothing, so it takes no {key}."
                    ),
                    Code::BadArgs,
                ));
            }
        }
        return start_now(args, now);
    }
    if test_mode {
        return Err(CallError::new(
            "qml.debug.start is refused in test mode (now: true is allowed); start the test copy \
             with --qml-debug, or with --qml-debug-ready and use now: true.",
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
    let services = services_arg(args)?;
    let transport = args
        .get("transport")
        .and_then(Value::as_str)
        .unwrap_or("tcp");
    let transport = Transport::parse(transport)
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

/// The `services` argument (all by default).
fn services_arg(args: &Map<String, Value>) -> Result<Services, CallError> {
    Services::parse(
        args.get("services")
            .and_then(Value::as_str)
            .unwrap_or("all"),
    )
    .map_err(|why| CallError::new(format!("services: {why}."), Code::BadArgs))
}

/// `qml.debug.start {now: true}` (13 S157): the server in this running copy.
fn start_now(args: &Map<String, Value>, now: &Now) -> Result<Value, CallError> {
    if !(now.ready)() {
        return Err(CallError::new(
            "qml.debug.start {now: true} needs a copy started with --qml-debug-ready; without \
             it, use the restart form (no now).",
            Code::Refused,
        ));
    }
    if args.get("confirm") != Some(&Value::Bool(true)) {
        return Err(CallError::new(
            "qml.debug.start needs confirm: true: the QML debug server starts in this copy, and \
             a tool connected to it can run code in the program.",
            Code::Refused,
        ));
    }
    let services = services_arg(args)?;
    let transport = args.get("transport").and_then(Value::as_str);
    if transport.is_some_and(|given| given != "tcp") {
        return Err(CallError::new(
            "transport: now: true listens on 127.0.0.1 (tcp) only.",
            Code::BadArgs,
        ));
    }
    // Already on (this start's --qml-debug, or an earlier now): Qt has one server; it stays.
    let status = match (now.status)().filter(|s| s.on) {
        Some(on) => on,
        None => {
            let started = (now.start)(&services).map_err(|why| {
                CallError::new(
                    format!("The QML debug server couldn't start in this copy: {why}."),
                    Code::Failed,
                )
            })?;
            (now.changed)();
            started
        }
    };
    let mut answer = status_answer(Some(&status));
    if let Value::Object(map) = &mut answer {
        map.insert(
            "cannot_see_earlier".to_owned(),
            json!(qml_debug::misses_earlier(&status.services)),
        );
    }
    Ok(answer)
}

#[cfg(test)]
mod tests;
