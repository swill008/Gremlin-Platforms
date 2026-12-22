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
//! `qml.debug.status`, and freeze reports say "QML debugger on." It ends with the program.

use std::sync::OnceLock;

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

/// The server's state: None while it is off (the program started without it).
pub(crate) fn status() -> Option<QmlDebugStatus> {
    STATUS.get().cloned()
}

/// [`FREEZE_NOTE`] while the server is on (the watchdog's freeze line).
pub(crate) fn freeze_note() -> Option<&'static str> {
    STATUS.get().filter(|s| s.on).map(|_| FREEZE_NOTE)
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

#[cfg(test)]
mod tests;
