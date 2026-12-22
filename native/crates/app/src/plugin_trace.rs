// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's Plugin activity row (15 S55; 01 S225): while it is ticked, an event given
//! to a plugin or script, a call and the time it took, an error or exception, and events
//! dropped each write one PLUGIN line, named by the plugin or script in the line's control
//! column. Unticked, each hook costs one atomic load ([`Tracer::row_on`]) and builds, reads
//! and keeps nothing. The lines are Trace lines only: never History.
//!
//! The plugin host's worker ([`crate::plugin_host::worker`]) writes a step's line after each
//! step it ran, the host's event sender writes the events it could not hand over, and the
//! script event path ([`crate::scripts`]) writes a script's event and periodic callbacks.

use std::time::Duration;

use gremlin_core::plugins::Request;
use gremlin_core::trace::{Row, Tracer};

/// The longest error text one line carries (longer is cut, with "...").
const MAX_ERROR_CHARS: usize = 200;

/// One step a plugin ran, as the worker saw it.
pub(crate) struct Step<'a> {
    /// `call`, `push` or `own` (`call_log::kind_of`).
    pub kind: &'static str,
    pub method: &'a str,
    /// An `event` push's kind (`running`, `devices`, `profile`), else empty.
    pub detail: &'a str,
    pub took: Duration,
    pub ok: bool,
    /// The plugin's (or the host's) error code when not ok.
    pub code: &'a str,
    /// The plugin's error text when it gave one.
    pub error: &'a str,
}

/// Milliseconds with one decimal ("0.4").
fn millis(took: Duration) -> String {
    format!("{:.1}", took.as_secs_f64() * 1000.0)
}

/// One line of text: line breaks become spaces, long text is cut.
fn one_line(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.trim();
    if flat.chars().count() <= MAX_ERROR_CHARS {
        return flat.to_owned();
    }
    let cut: String = flat.chars().take(MAX_ERROR_CHARS).collect();
    format!("{cut}...")
}

/// What the step is called on the line: "event devices", "call state", "tick", "start".
fn step_name(kind: &str, method: &str, detail: &str) -> String {
    match (kind, method) {
        ("push", "event") if !detail.is_empty() => format!("event {detail}"),
        ("call", method) => format!("call {method}"),
        (_, method) => method.to_owned(),
    }
}

/// A queued program call as the line names it ("event devices", "tick").
pub(crate) fn request_name(request: &Request) -> String {
    let detail = request
        .args
        .get("kind")
        .and_then(serde_json::Value::as_str)
        .filter(|_| request.method == "event")
        .unwrap_or_default();
    step_name("push", &request.method, detail)
}

/// The line for one finished step: `call state · 2.1 ms · ok`, `event devices · 0.4 ms`; a
/// step that failed ends with its code and is a warning, and a failed step with an error text
/// also writes `error: <text>`.
pub(crate) fn step(tracer: &Tracer, plugin: &str, step: &Step<'_>) {
    if !tracer.row_on(Row::PluginActivity) {
        return;
    }
    let mut text = format!("{} · {} ms", step_name(step.kind, step.method, step.detail), millis(step.took));
    if !step.ok {
        text.push_str(" · ");
        text.push_str(if step.code.is_empty() {
            "failed"
        } else {
            step.code
        });
    } else if step.kind == "call" {
        text.push_str(" · ok");
    }
    tracer.row_line(Row::PluginActivity, plugin, &text, !step.ok);
    if !step.ok && !step.error.is_empty() {
        let error = format!("error: {}", one_line(step.error));
        tracer.row_line(Row::PluginActivity, plugin, &error, true);
    }
}

/// An event or periodic callback a script ran: `what` is "event JoystickButton 3" or
/// "periodic"; a script's error text (its exception, with the file and line the script
/// engine names) is written after it as `error: <text> (<script>)`.
pub(crate) fn script(
    tracer: &Tracer,
    name: &str,
    what: &str,
    took: Duration,
    error: Option<&str>,
) {
    if !tracer.row_on(Row::PluginActivity) {
        return;
    }
    let mut text = format!("{what} · {} ms", millis(took));
    if error.is_some() {
        text.push_str(" · failed");
    }
    tracer.row_line(Row::PluginActivity, name, &text, error.is_some());
    if let Some(error) = error {
        let error = format!("error: {} ({name})", one_line(error));
        tracer.row_line(Row::PluginActivity, name, &error, true);
    }
}

/// A call or event the plugin did not get: `what` names it ("event devices", "tick"; built
/// only when the row is ticked) and `reason` says why ("too many waiting", "a newer one
/// replaced it").
pub(crate) fn dropped(
    tracer: &Tracer,
    plugin: &str,
    what: impl FnOnce() -> String,
    reason: &str,
) {
    if !tracer.row_on(Row::PluginActivity) {
        return;
    }
    let text = format!("dropped {}: {reason}", what());
    tracer.row_line(Row::PluginActivity, plugin, &text, true);
}

#[cfg(test)]
mod tests;
