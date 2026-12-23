// SPDX-License-Identifier: GPL-3.0-only

//! `bindings.stats {start | stop | read}` (13 S149; 06 S197): starts, ends and reads the binding
//! counters (`gremlin_core::wiring::binding_stats`).
//!
//! The call is not marked as a read: `start` and `stop` change what the wiring does, and a
//! `wait.until` poll of a read call must never start a count. `read` is the default.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::wiring::binding_stats::{BindingStats, Ended, Snapshot};
use gremlin_core::wiring::observe::BindingId;
use serde_json::{json, Map, Value};

use super::ctl_calls::iso_utc;

/// Every binding of the running profile; none when no profile runs.
pub(crate) type Bindings = Arc<dyn Fn() -> Option<Vec<BindingId>> + Send + Sync>;

/// The call's note while nothing is being counted: it says "not counting" and why.
const NOT_STARTED: &str = "not counting: start a count with {\"start\": true}.";

/// Registers `bindings.stats`; `bindings` lists the running profile's bindings (for the ones
/// that never ran).
pub(crate) fn register(api: &ControlApi, bindings: Bindings) {
    register_with(api, BindingStats::new(api.clock()), bindings);
}

fn register_with(api: &ControlApi, stats: Arc<BindingStats>, bindings: Bindings) {
    let flag = |text: &str| Arg::new(ArgType::Bool).help(text);
    api.register(
        "bindings.stats",
        CallSpec::new(
            "Counts how often each binding ran {start | stop | read}: start counts from now (up \
             to 1 h, or until the profile stops), stop ends it, read (the default) answers the \
             counts, the bindings that never ran and, per device, the events heard and dropped \
             (06 S197). Before a start it answers not counting.",
        )
        .arg(
            "start",
            flag("true: start counting (a profile must be running)."),
        )
        .arg(
            "stop",
            flag("true: end the count; its numbers stay readable."),
        )
        .arg("read", flag("true: answer the counts (the default).")),
        Arc::new(move |args: &Map<String, Value>| call(&stats, &bindings, args)),
    );
}

fn call(
    stats: &Arc<BindingStats>,
    bindings: &Bindings,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let given = |name: &str| args.get(name) == Some(&Value::Bool(true));
    let (start, stop, read) = (given("start"), given("stop"), given("read"));
    if [start, stop, read].iter().filter(|&&on| on).count() > 1 {
        return Err(CallError::new(
            "bindings.stats takes one of start, stop or read.",
            Code::BadArgs,
        ));
    }
    if start {
        let all = bindings().ok_or_else(|| {
            CallError::new(
                "bindings.stats start: the profile isn't running. Start the profile, then try again.",
                Code::NotReady,
            )
        })?;
        stats.start(all).map_err(|_| {
            CallError::new(
                "bindings.stats start: a count is already running; stop it first.",
                Code::Busy,
            )
        })?;
    } else if stop {
        stats.stop();
    }
    Ok(answer(&stats.read()))
}

/// The answer's note: none while counting; else why nothing is counted.
fn note(snapshot: &Snapshot) -> Option<&'static str> {
    if snapshot.counting {
        return None;
    }
    Some(match snapshot.ended {
        None => NOT_STARTED,
        Some(Ended::Stopped) => "not counting: stopped; these are the counts up to the stop.",
        Some(Ended::ProfileStopped) => {
            "not counting: the profile stopped; these are the counts up to then."
        }
        Some(Ended::HourPassed) => {
            "not counting: the 1 h limit passed; these are the counts up to then."
        }
    })
}

fn time_text(at: SystemTime) -> String {
    iso_utc(at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

fn binding_json(binding: &BindingId) -> Value {
    json!({
        "device": binding.device,
        "control": binding.control,
        "mode": binding.mode,
        "n": binding.n,
    })
}

/// The call's answer for `snapshot` (13 S149).
pub(crate) fn answer(snapshot: &Snapshot) -> Value {
    json!({
        "counting": snapshot.counting,
        "since": snapshot.since.map(time_text),
        "ends_at": snapshot.ends_at.map(time_text),
        "bindings": snapshot.bindings.iter().map(|b| json!({
            "binding": binding_json(&b.binding),
            "runs": b.runs,
            "last_run": time_text(b.last_run),
        })).collect::<Vec<_>>(),
        "never_ran": snapshot.never_ran.iter().map(binding_json).collect::<Vec<_>>(),
        "devices": snapshot.devices.iter().map(|d| json!({
            "device": d.device,
            "heard": d.heard,
            "dropped": d.dropped,
        })).collect::<Vec<_>>(),
        "note": note(snapshot),
    })
}

#[cfg(test)]
mod tests;
