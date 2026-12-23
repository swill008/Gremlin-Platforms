// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's API row (13 S138): while it is selected, each control call writes one API
//! line with the caller, the call, its argument names (values only for calls on the safe
//! list, `control_safe`), the time it took and the result (ok or the error code, never the
//! answer's body). The line is one session-file call entry (13 S148), so a recording can read
//! it. Cleared, the observer's one check per call (`row_on`).

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::control::{CallSeen, ControlApi};
use gremlin_core::control_safe::shown_args;
use gremlin_core::session_file::{to_line, Entry};
use gremlin_core::trace::{Row, Tracer};

/// Adds the API row's observer to the control API (once, at start).
pub(crate) fn wire(api: &ControlApi, tracer: &Tracer) {
    let on = tracer.clone();
    let tracer = tracer.clone();
    api.add_listening_observer(
        Arc::new(move || on.row_on(Row::Api)),
        Arc::new(move |seen: &CallSeen<'_>| write(&tracer, seen)),
    );
}

/// One call's API line; nothing unless the row is on.
fn write(tracer: &Tracer, seen: &CallSeen<'_>) {
    if !tracer.row_on(Row::Api) {
        return;
    }
    let entry = Entry::Call {
        t_ms: started_ms(tracer, seen.took),
        caller: seen.caller.to_string(),
        call: seen.call.to_string(),
        args: shown_args(seen.call, seen.args),
        ms: tenths_ms(seen.took),
        result: seen.result.to_string(),
    };
    tracer.row_line(Row::Api, seen.caller, &to_line(&entry), false);
}

/// When the call started, in ms since Tracing was switched on (0 if that isn't known).
fn started_ms(tracer: &Tracer, took: Duration) -> u64 {
    let Some(since) = tracer.since() else {
        return 0;
    };
    let now = tracer.clock().now();
    let after = now.duration_since(since).unwrap_or_default();
    u64::try_from(after.saturating_sub(took).as_millis()).unwrap_or(u64::MAX)
}

/// The time a call took in ms, to a tenth.
fn tenths_ms(took: Duration) -> f64 {
    (took.as_secs_f64() * 10_000.0).round() / 10.0
}

#[cfg(test)]
mod tests;
