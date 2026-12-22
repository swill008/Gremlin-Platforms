// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server (01 S220; 13 S134): off by default and never remembered, started only
//! by `--qml-debug[=set]` (a `qml.debug.start` restart passes that flag on), before the first
//! QQmlEngine (`make_engine`), so the program's one engine joins it when it is made.
//!
//! It listens only on 127.0.0.1 (the host is a literal in `ui_shim/src/qml_debug.cpp`) at a port
//! picked at start, or connects out to the local socket a tool named, or uses the native
//! connector. A Qt tool that started the copy with its own `-qmljsdebugger` (kept from Qt
//! unless `--qml-debug` is given, `StartFlags::qt_argv`) configures the server itself, its host
//! fixed to 127.0.0.1. While on: one Warning line in system.log and the Live Log,
//! `qml.debug.status`, the doctor's warning (01 S236), and freeze reports say "QML debugger
//! on." It ends with the program.
//!
//! A copy started with `--qml-debug-ready` (13 S157; off by default) has QML debugging enabled
//! before its engine is made (`set_ready`), so `qml.debug.start {now}` can start the server in
//! the running copy (`start_now`): TCP on 127.0.0.1 only, shown as above. Without the flag
//! nothing is enabled and `now` is refused.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};

use crate::start_flags::{local_host, StartFlags};

/// What a freeze report adds while the server is on.
pub(crate) const FREEZE_NOTE: &str = "QML debugger on.";

/// The server as it runs (set once, at start).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QmlDebugStatus {
    pub on: bool,
    /// The set names (`["all"]`), or Qt's keys from a Qt tool's argument.
    pub services: Vec<String>,
    /// "tcp", "local", "native" or "qt-argument".
    pub transport: String,
    /// "127.0.0.1:<port>", "local:<name>", "native", or what a Qt tool's argument set.
    pub address: String,
    pub asked_by: String,
    /// When it started (ISO time, UTC).
    pub since: String,
}

static STATUS: OnceLock<QmlDebugStatus> = OnceLock::new();

/// `--qml-debug-ready` took effect: Qt enabled QML debugging before the engine was made.
static READY: AtomicBool = AtomicBool::new(false);

/// The Warning line of a copy started with `--qml-debug-ready` (nothing listens yet).
pub(crate) const READY_LINE: &str = "QML debugging ready (--qml-debug-ready): qml.debug.start \
     {now: true, confirm: true} can start the QML debug server in this copy without a restart";

/// The service sets that cannot see what was made before a start in a running copy (13 S157),
/// as read from Qt's code (unverified until a test copy shows it): the debugger's breakpoints
/// need QML compiled with the debugger on (QML loaded before runs without them), and the
/// inspector learns of a window only when the window is made. `qml.debug.start {now}` names the
/// started ones in its answer.
pub(crate) const MISSES_EARLIER: [&str; 2] = ["debugger", "inspector"];

/// The doctor's area and check for the server (01 S236).
pub(crate) const DOCTOR_AREA: &str = "qml-debug";
pub(crate) const DOCTOR_CHECK: &str = "QML debug server";
/// The doctor's fix line while the server is on.
pub(crate) const DOCTOR_FIX: &str = "Restart the program: a plain restart starts without the QML \
     debug server (it is never remembered).";

/// The server's state: None while it is off (the program started without it).
pub(crate) fn status() -> Option<QmlDebugStatus> {
    STATUS.get().cloned()
}

/// [`FREEZE_NOTE`] while the server is on (the watchdog's freeze line).
pub(crate) fn freeze_note() -> Option<&'static str> {
    STATUS.get().filter(|s| s.on).map(|_| FREEZE_NOTE)
}

/// Whether this copy was started with `--qml-debug-ready` and Qt enabled QML debugging for it.
pub(crate) fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// The sets of `services` (`["all"]` or set names) that miss what was made before a start in a
/// running copy ([`MISSES_EARLIER`]).
pub(crate) fn misses_earlier(services: &[String]) -> Vec<String> {
    MISSES_EARLIER
        .into_iter()
        .filter(|set| services.iter().any(|s| s == "all" || s == set))
        .map(str::to_owned)
        .collect()
}

/// The doctor's checks (01 S236): one, the server's state.
pub(crate) fn checks() -> Vec<DoctorCheck> {
    vec![DoctorCheck {
        page: "01",
        area: DOCTOR_AREA,
        name: DOCTOR_CHECK,
        run: Arc::new(|_: &Scope| vec![check_result(status().as_ref(), ready())]),
    }]
}

/// The doctor's line: a warning while the server is on (any program on this PC can connect to it
/// and run code in the program), ok while it is off.
pub(crate) fn check_result(status: Option<&QmlDebugStatus>, ready: bool) -> CheckResult {
    let (result, detail, fix) = match status.filter(|s| s.on) {
        Some(on) => (Outcome::Warning, status_line(on), DOCTOR_FIX.to_owned()),
        None if ready => (
            Outcome::Ok,
            "off; started with --qml-debug-ready, so qml.debug.start {now} can start it".to_owned(),
            String::new(),
        ),
        None => (Outcome::Ok, "off".to_owned(), String::new()),
    };
    CheckResult {
        area: DOCTOR_AREA.to_owned(),
        check: DOCTOR_CHECK.to_owned(),
        result,
        detail,
        fix,
        source: "qml.debug.status".to_owned(),
    }
}

/// What a start does for the flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    /// Qt's service keys comma-joined, "" for all.
    pub keys: String,
    /// The shim's transport: "tcp", "local:<name>", "native" or "qt-argument".
    pub transport: String,
    /// What `qml.debug.status` shows as services.
    pub services: Vec<String>,
    /// The address a Qt tool's argument sets (else the shim answers it).
    pub address: Option<String>,
}

impl Plan {
    /// "tcp", "local", "native" or "qt-argument".
    pub(crate) fn kind(&self) -> &str {
        self.transport.split(':').next().unwrap_or("")
    }
}

/// The start the flags ask for: None without `--qml-debug` (the shim is never called, so QML
/// debugging is never enabled and Qt ignores any `-qmljsdebugger`).
pub(crate) fn plan(flags: &StartFlags) -> Option<Plan> {
    let ask = flags.qml_debug.as_ref()?;
    if let Some(given) = &flags.qt_debugger_arg {
        let fixed = local_host(given);
        return Some(Plan {
            keys: String::new(),
            transport: "qt-argument".to_owned(),
            services: qt_argument_services(&fixed),
            address: Some(qt_argument_address(&fixed)),
        });
    }
    Some(Plan {
        keys: ask.services.qt_keys(),
        transport: ask.transport.text(),
        services: ask.services.names(),
        address: None,
    })
}

/// The `services:` list of a Qt tool's argument (Qt reads every token after it that is not one
/// of its other keys), `["all"]` without one.
fn qt_argument_services(arg: &str) -> Vec<String> {
    let mut services = Vec::new();
    let mut listing = false;
    for token in arg.split(',') {
        if let Some(first) = token.strip_prefix("services:") {
            listing = true;
            services.push(first.to_owned());
        } else if !(token.starts_with("port:")
            || token.starts_with("host:")
            || token.starts_with("file:")
            || token.starts_with("connector:")
            || token == "block")
            && listing
        {
            services.push(token.to_owned());
        }
    }
    if services.is_empty() {
        services.push("all".to_owned());
    }
    services
}

/// Where a Qt tool's argument puts the server: `127.0.0.1:<port>` (`<from>-<to>` for a range),
/// `local:<name>`, `native`, else "Qt argument".
fn qt_argument_address(arg: &str) -> String {
    let tokens: Vec<&str> = arg.split(',').collect();
    for (i, token) in tokens.iter().enumerate() {
        if let Some(port) = token.strip_prefix("port:") {
            return match tokens.get(i + 1).filter(|t| t.parse::<u16>().is_ok()) {
                Some(to) => format!("127.0.0.1:{port}-{to}"),
                None => format!("127.0.0.1:{port}"),
            };
        }
        if let Some(name) = token.strip_prefix("file:") {
            return format!("local:{name}");
        }
        if token.starts_with("connector:QQmlNativeDebugConnector") {
            return "native".to_owned();
        }
    }
    "Qt argument".to_owned()
}

/// The Warning line while the server is on.
pub(crate) fn status_line(status: &QmlDebugStatus) -> String {
    format!(
        "QML debug server on: services {}, {}, asked by {}",
        status.services.join(", "),
        status.address,
        status.asked_by
    )
}

/// How many ports a TCP start tries (a port taken between the pick and Qt's listen).
#[cfg(feature = "qt")]
const TCP_TRIES: usize = 3;

/// A port the system gives for 127.0.0.1 now. Qt listens on it right after; its own "Waiting
/// for connection on port" line confirms it (the shim waits for that line), and a port taken in
/// between is tried again with another.
#[cfg(feature = "qt")]
fn free_port() -> Option<u16> {
    std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .ok()
        .map(|address| address.port())
}

#[cfg(feature = "qt")]
fn shim(keys: &str, transport: &str, port: u16) -> String {
    gremlin_ui_shim::qml_debug_ffi::qml_debug::gremlin_qml_debug_start(keys, transport, port)
}

/// Starts the server the flags ask for (nothing without `--qml-debug`). Window thread, after the
/// application is made and before the first QQmlEngine.
#[cfg(feature = "qt")]
pub(crate) fn start(flags: &StartFlags, since: String) {
    let Some(plan) = plan(flags) else {
        return;
    };
    let address = if plan.transport == "tcp" {
        (0..TCP_TRIES)
            .filter_map(|_| free_port())
            .map(|port| shim(&plan.keys, "tcp", port))
            .find(|address| !address.is_empty())
            .unwrap_or_default()
    } else {
        shim(&plan.keys, &plan.transport, 0)
    };
    if address.is_empty() {
        ::log::error!(
            target: "system",
            "The QML debug server couldn't start ({}); it stays off",
            plan.transport
        );
        return;
    }
    let status = QmlDebugStatus {
        on: true,
        transport: plan.kind().to_owned(),
        address: plan.address.clone().unwrap_or(address),
        services: plan.services,
        asked_by: flags.who().to_owned(),
        since,
    };
    ::log::warn!(target: "system", "{}", status_line(&status));
    let _ = STATUS.set(status);
}

/// `--qml-debug-ready` (13 S157): enables QML debugging for a later start. Window thread, after
/// the application is made and before the first QQmlEngine; without the flag it does nothing.
#[cfg(feature = "qt")]
pub(crate) fn set_ready(on: bool) {
    if !on {
        return;
    }
    if gremlin_ui_shim::qml_debug_ready_ffi::qml_debug_ready::gremlin_qml_debug_ready() {
        READY.store(true, Ordering::Relaxed);
        ::log::warn!(target: "system", "{READY_LINE}");
    } else {
        ::log::error!(
            target: "system",
            "--qml-debug-ready: Qt has no QML debugging here; qml.debug.start {{now}} stays refused"
        );
    }
}

/// Starts the server in this running copy (`qml.debug.start {now}`, 13 S157): TCP on 127.0.0.1
/// at a port picked now, the engine made before joining it. Window thread; only after
/// [`set_ready`] took effect and while the server is off (the caller checks both). On success
/// the server is on as if started at start: the status, the Warning line, the freeze note.
#[cfg(feature = "qt")]
pub(crate) fn start_now(
    services: &crate::start_flags::Services,
    asked_by: &str,
    since: String,
) -> Result<QmlDebugStatus, String> {
    let keys = services.qt_keys();
    let address = (0..TCP_TRIES)
        .filter_map(|_| free_port())
        .map(|port| {
            gremlin_ui_shim::qml_debug_ready_ffi::qml_debug_ready::gremlin_qml_debug_start_now(
                &keys, port,
            )
        })
        .find(|address| !address.is_empty())
        .unwrap_or_default();
    if address.is_empty() {
        ::log::error!(
            target: "system",
            "The QML debug server couldn't start in this copy (tcp); it stays off"
        );
        return Err("no port on 127.0.0.1 could be listened on".to_owned());
    }
    let status = QmlDebugStatus {
        on: true,
        services: services.names(),
        transport: "tcp".to_owned(),
        address,
        asked_by: asked_by.to_owned(),
        since,
    };
    ::log::warn!(target: "system", "{}", status_line(&status));
    let _ = STATUS.set(status.clone());
    Ok(status)
}

/// Who asked, as the restarted copy's log line and status say it, when the Debug menu's QML
/// Debug Server item did (01 S241).
pub(crate) const MENU_ASKED_BY: &str = "Debug menu (QML Debug Server)";

/// Whether the server is on in this copy (the Debug menu item's tick and the main window's
/// "QML debug server on" line, 01 S241).
pub(crate) fn is_on() -> bool {
    status().is_some_and(|s| s.on)
}

/// What the next start gets when the Debug menu's QML Debug Server item is ticked (`on`: the
/// server with the default services, all, and connection, tcp on 127.0.0.1) or unticked (none:
/// a plain restart starts without it).
pub(crate) fn menu_next_start(on: bool) -> crate::start_flags::NextStart {
    crate::start_flags::NextStart {
        qml_debug: on.then(|| crate::start_flags::QmlDebugAsk {
            services: crate::start_flags::Services::All,
            transport: crate::start_flags::Transport::Tcp,
        }),
        qt_env: Vec::new(),
        asked_by: MENU_ASKED_BY.to_owned(),
    }
}

#[cfg(test)]
mod tests;
