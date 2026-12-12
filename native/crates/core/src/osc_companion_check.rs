// SPDX-License-Identifier: GPL-3.0-only

//! The Companion setup check (09 S144, OX4): port of `gremlin/osc_companion_check.py`.
//! Line by line, what Bitfocus Companion needs from OSC's settings, each OK or what to
//! change. Reads only what it is given (OSC's server settings, targets and feedback rows,
//! whether the runtime has the port open, who holds the port); never changes any of them.
//!
//! [`check`] is `osc_companion_check.check` with the Python defaults left to the caller
//! (the file read and `OscRuntime().is_open` / `osc.port_holder` are closures). A line is
//! `{label, ok, warn, fix}` ([`Line::to_value`]). [`trace_calls`] / [`trace_lines`] are
//! `trace_lines`: the Setup-area Trace lines (D-09-OSC-TRACE).

use serde_json::{json, Value};

use crate::pytext::casefold;
use crate::trace::{OscArea, OscOpts, Tracer};

/// Companion's OSC listen port as it ships (`osc_device_file.COMPANION_PORT`).
pub const COMPANION_DEFAULT_PORT: i64 = 12321;
/// The Companion target's name and host (`COMPANION_TARGET`, `COMPANION_HOST`).
pub const COMPANION_TARGET: &str = "Companion";
pub const COMPANION_HOST: &str = "127.0.0.1";
/// The key the Trace lines that need attention share (rate limit per key).
pub const TRACE_KEY: &str = "companion-check";

/// Who holds the port: (program name, PID) (`osc.port_holder`).
pub type Holder = (String, u32);

/// One line of the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    /// False is a fault.
    pub ok: bool,
    /// With `ok`: worth a look.
    pub warn: bool,
    pub fix: String,
}

impl Line {
    fn new(label: impl Into<String>, ok: bool, fix: impl Into<String>, warn: bool) -> Self {
        Self {
            label: label.into(),
            ok,
            warn,
            fix: fix.into(),
        }
    }

    /// `{label, ok, warn, fix}`, keys in Python's order.
    pub fn to_value(&self) -> Value {
        json!({"label": self.label, "ok": self.ok, "warn": self.warn, "fix": self.fix})
    }

    pub fn from_value(v: &Value) -> Option<Self> {
        Some(Self {
            label: v.get("label")?.as_str()?.to_owned(),
            ok: v.get("ok")?.as_bool()?,
            warn: v.get("warn")?.as_bool()?,
            fix: v.get("fix")?.as_str()?.to_owned(),
        })
    }
}

/// The server settings the check reads (the cleaned `osc_device_file.read_server()` keys).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub enabled: bool,
    pub port: i64,
    pub host: String,
    pub output_enabled: bool,
    pub feedback_enabled: bool,
}

/// Python truthiness of a JSON value (`bool(value)`).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

impl Server {
    /// `server.get("enabled", True)` and the like: a missing key reads as the default.
    pub fn from_value(server: &Value) -> Self {
        let flag = |key: &str| server.get(key).is_none_or(truthy);
        // `int(server.get("port") or 0)`
        let port = match server.get("port") {
            Some(v) if truthy(v) => v
                .as_i64()
                .or_else(|| v.as_f64().map(|f| f as i64))
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                .unwrap_or(0),
            _ => 0,
        };
        // `str(server.get("host") or "")`
        let host = match server.get("host") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        Self {
            enabled: flag("enabled"),
            port,
            host,
            output_enabled: flag("output_enabled"),
            feedback_enabled: flag("feedback_enabled"),
        }
    }
}

/// One OSC target (`{id, name, host, port}`; the check reads name, host, port).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    pub host: String,
    pub port: i64,
}

impl Target {
    pub fn from_value(v: &Value) -> Self {
        Self {
            name: match v.get("name") {
                Some(Value::String(s)) => s.clone(),
                _ => String::new(),
            },
            host: match v.get("host") {
                Some(Value::String(s)) => s.clone(),
                _ => String::new(),
            },
            port: v.get("port").and_then(Value::as_i64).unwrap_or(0),
        }
    }
}

/// `osc_device_file.find_companion_target`: the target named "Companion" (case-folded),
/// else one at 127.0.0.1:12321.
pub fn find_companion_target(targets: &[Target]) -> Option<&Target> {
    let wanted = casefold(COMPANION_TARGET);
    targets
        .iter()
        .find(|t| casefold(&t.name) == wanted)
        .or_else(|| {
            targets
                .iter()
                .find(|t| t.host == COMPANION_HOST && t.port == COMPANION_DEFAULT_PORT)
        })
}

/// The check's lines. `feedback_rows` is how many feedback rows the file has;
/// `is_open` says whether the runtime has OSC's port open; `holder(port, host)` is
/// `osc.port_holder` ((program, PID) of a program using the port).
pub fn check(
    server: &Server,
    targets: &[Target],
    feedback_rows: usize,
    is_open: &dyn Fn() -> bool,
    holder: &dyn Fn(i64, &str) -> Option<Holder>,
) -> Vec<Line> {
    let mut lines = Vec::new();
    if server.enabled {
        lines.push(Line::new("OSC is on.", true, "", false));
    } else {
        lines.push(Line::new(
            "OSC is off.",
            false,
            "Tick \"Listen for OSC messages\" on the Server tab.",
            false,
        ));
    }

    let port = server.port;
    if is_open() {
        lines.push(Line::new(
            format!("Port {port} is open for OSC messages."),
            true,
            "",
            false,
        ));
    } else if let Some((name, pid)) = holder(port, &server.host) {
        lines.push(Line::new(
            format!("Port {port} is in use by {name} (PID {pid})."),
            false,
            "Close that program, or choose another port on the Server tab and send to it \
             from Companion.",
            false,
        ));
    } else {
        lines.push(Line::new(
            format!(
                "Port {port} is free. It opens while a profile with OSC inputs runs or the \
                 OSC Monitor is shown."
            ),
            true,
            "",
            false,
        ));
    }

    if server.output_enabled {
        lines.push(Line::new("OSC output is on.", true, "", false));
    } else {
        lines.push(Line::new(
            "OSC output is off.",
            false,
            "Tick \"OSC output\" above.",
            false,
        ));
    }

    match find_companion_target(targets) {
        None => lines.push(Line::new(
            "There is no Companion target.",
            false,
            "Click Add Companion.",
            false,
        )),
        Some(target) => {
            // `str(target.get("name") or "Companion")`
            let name = if target.name.is_empty() {
                "Companion"
            } else {
                target.name.as_str()
            };
            let there = format!("{}:{}", target.host, target.port);
            lines.push(Line::new(
                format!("Target {name} ({there}) is ready."),
                true,
                "",
                false,
            ));
            let tport = target.port;
            if tport == COMPANION_DEFAULT_PORT {
                lines.push(Line::new(
                    format!(
                        "Target {name}'s port is {tport}, Companion's OSC listen port \
                         ({COMPANION_DEFAULT_PORT} by default)."
                    ),
                    true,
                    "",
                    false,
                ));
            } else {
                lines.push(Line::new(
                    format!("Target {name}'s port is {tport}, not {COMPANION_DEFAULT_PORT}."),
                    true,
                    format!(
                        "It must match Companion's OSC listen port ({COMPANION_DEFAULT_PORT} \
                         by default; Companion's Settings \u{203A} OSC). If you didn't change it \
                         there, click Add Companion."
                    ),
                    true,
                ));
            }
        }
    }

    if feedback_rows > 0 {
        if server.feedback_enabled {
            lines.push(Line::new("Feedback is on.", true, "", false));
        } else {
            lines.push(Line::new(
                format!("Feedback is off, so its {feedback_rows} row(s) send nothing."),
                false,
                "Tick \"Send feedback to OSC devices\" on the Feedback tab.",
                false,
            ));
        }
    }
    lines
}

/// One `trace.osc("setup", text, warning=, key=)` call of `trace_lines`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceCall {
    pub text: String,
    pub warning: bool,
    pub key: Option<&'static str>,
}

/// The Trace calls `trace_lines` makes for these lines (the caller has checked that the
/// Setup area is on).
pub fn trace_calls(lines: &[Line]) -> Vec<TraceCall> {
    let faults = lines.iter().filter(|l| !l.ok).count();
    let mut calls = vec![TraceCall {
        text: format!("Companion check: {faults} to fix of {}", lines.len()),
        warning: false,
        key: None,
    }];
    for line in lines {
        if line.ok && !line.warn {
            calls.push(TraceCall {
                text: format!("Companion check OK: {}", line.label),
                warning: false,
                key: None,
            });
        } else {
            let word = if line.ok { "worth a look" } else { "to fix" };
            // `f"... {label} {fix}".rstrip()`
            let text = format!("Companion check {word}: {} {}", line.label, line.fix);
            calls.push(TraceCall {
                text: text.trim_end().to_owned(),
                warning: !line.ok,
                key: Some(TRACE_KEY),
            });
        }
    }
    calls
}

/// `trace_lines`: the check's results as Setup lines in Trace (D-09-OSC-TRACE); nothing
/// when the Setup area is off.
pub fn trace_lines(tracer: &Tracer, lines: &[Line]) {
    if !tracer.osc_on(OscArea::Setup) {
        return;
    }
    for call in trace_calls(lines) {
        tracer.osc(
            OscArea::Setup,
            &call.text,
            OscOpts {
                warning: call.warning,
                key: call.key,
                ..OscOpts::default()
            },
        );
    }
}

#[cfg(test)]
mod tests;
