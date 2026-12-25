// SPDX-License-Identifier: GPL-3.0-only

//! `wait.until` and `wait.idle` (13, control API batch 1). Both are waiting calls: they run
//! without the one-call lock (decision 1a), so other callers go on meanwhile; both are bounded
//! in real time (the API's clock, never test mode's fake clock, which may stand still).
//!
//! * `wait.until {what, field?, equals? | not_equals? | exists?, args?, timeout_s?,
//!   interval_ms?}` polls the read call `what` (a call registered as read-only, or one that
//!   reads with an argument `args` gives, such as `session.replay {status: true}`) through the
//!   ordinary dispatch, without its log line, until the value at `field` (dotted, numbers index
//!   lists; none: the whole result) meets the condition. No condition: the value is truthy.
//! * `wait.idle {timeout_s?}`: the program has settled: the main thread ran what was queued
//!   (two hops: the first runs the queue, the second what the first queued), then each extra
//!   settle step the program gives (`Parts::idle_steps`; test mode's first one waits for a
//!   file dialog still awaiting its answer, 13 S63), then two hops again.

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::control::{CallError, Code, ControlApi, Handler};
use serde_json::{json, Map, Value};

use gremlin_core::json_value::truthy;
use gremlin_core::py_repr::format_g;

/// The time a wait takes when `timeout_s` isn't given.
pub(crate) const DEFAULT_WAIT: Duration = Duration::from_secs(10);
/// The time between polls when `interval_ms` isn't given.
pub(crate) const DEFAULT_INTERVAL: Duration = Duration::from_millis(50);

/// One extra settle step: true when settled within the time given.
pub(crate) type IdleStep = Arc<dyn Fn(Duration) -> bool + Send + Sync>;

/// The value at a dotted path ("" is the value itself); numbers index lists.
pub(crate) fn at_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut here = value;
    for part in path.split('.').filter(|p| !p.is_empty()) {
        here = match here {
            Value::Object(map) => map.get(part)?,
            Value::Array(items) => items.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(here)
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}

/// Whether the value found meets the condition in the arguments.
pub(crate) fn met(found: Option<&Value>, args: &Map<String, Value>) -> bool {
    if let Some(want) = args.get("equals") {
        return found.is_some_and(|v| same(v, want));
    }
    if let Some(other) = args.get("not_equals") {
        return !found.is_some_and(|v| same(v, other));
    }
    if let Some(Value::Bool(exists)) = args.get("exists") {
        return found.is_some() == *exists;
    }
    found.is_some_and(truthy)
}

fn seconds(args: &Map<String, Value>, default: Duration) -> Duration {
    args.get("timeout_s")
        .and_then(Value::as_f64)
        .map_or(default, Duration::from_secs_f64)
}

/// The wait's limit: what was asked, within the call's own time left.
fn limit(api: &ControlApi, asked: Duration) -> Duration {
    asked.min(api.time_left(asked))
}

/// A short real-time pause (bounded; nothing ever sets the event).
fn pause(time: Duration) {
    gremlin_core::sync::Event::new().wait_timeout(time);
}

/// `wait.until`.
pub(crate) fn until(api: &ControlApi, args: &Map<String, Value>) -> Result<Value, CallError> {
    let what = args.get("what").and_then(Value::as_str).unwrap_or_default();
    if !api.has_call(what) {
        return Err(CallError::new(
            format!("No call '{what}' (the call 'help' lists them)."),
            Code::UnknownCall,
        ));
    }
    // A call that reads only with one argument (`session.replay {status: true}`) counts
    // when the polled args give it.
    if !api.reads_with(what, args.get("args")) || api.is_waiting_call(what) {
        return Err(CallError::new(
            format!("wait.until polls a call that only reads; '{what}' isn't one."),
            Code::Refused,
        ));
    }
    let field = args
        .get("field")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let call_args = args.get("args").cloned();
    let interval = args
        .get("interval_ms")
        .and_then(Value::as_u64)
        .map_or(DEFAULT_INTERVAL, Duration::from_millis);
    let clock = api.clock();
    let start = clock.monotonic();
    let wait = limit(api, seconds(args, DEFAULT_WAIT));
    let mut polls = 0u64;
    // What the polls last read: the timeout's text names it (S59, S63).
    let mut last = String::new();
    loop {
        // Each poll keeps to the wait's own time left, not the 30 s call limit; none starts
        // with no time left (a main-thread read, `state`, can't hop to the main thread in none).
        let left = wait.saturating_sub(clock.monotonic().saturating_sub(start));
        if polls > 0 && left.is_zero() {
            return Err(ran_out(what, wait, &last));
        }
        let answer = api.poll(what, call_args.as_ref(), left);
        polls += 1;
        if answer["ok"] == Value::Bool(true) {
            let found = at_path(&answer["result"], field);
            if met(found, args) {
                let waited = clock.monotonic().saturating_sub(start);
                return Ok(json!({
                    "met": true,
                    "value": found.cloned().unwrap_or(Value::Null),
                    "waited_ms": u64::try_from(waited.as_millis()).unwrap_or(u64::MAX),
                    "polls": polls,
                }));
            }
            last = found.cloned().unwrap_or(Value::Null).to_string();
        } else {
            let code = answer["code"].as_str().unwrap_or("failed");
            let text = answer["error"].as_str().unwrap_or_default().to_owned();
            // A wrong request never comes right by waiting.
            if matches!(code, "bad_args" | "unknown_call" | "refused") {
                return Err(CallError::new(text, Code::from_text(code)));
            }
            // A poll the wait's own end cut short read nothing: what was read before stays.
            let cut = code == "timeout" && clock.monotonic().saturating_sub(start) >= wait;
            if !(cut && !last.is_empty()) {
                last = text;
            }
        }
        let waited = clock.monotonic().saturating_sub(start);
        if waited >= wait {
            return Err(ran_out(what, wait, &last));
        }
        pause(interval.min(wait - waited));
    }
}

/// `wait.until`'s `timeout`: the wait ran out; the text names what was last read.
fn ran_out(what: &str, wait: Duration, last: &str) -> CallError {
    let mut shown: String = last.chars().take(200).collect();
    if shown.is_empty() {
        shown = "nothing".to_owned();
    }
    CallError::new(
        format!(
            "wait.until: '{what}' didn't meet the condition within {} s (last: {shown}).",
            format_g(wait.as_secs_f64())
        ),
        Code::Timeout,
    )
}

/// The settle steps of `wait.idle` and of a call's `wait: true`, in order, within `limit`;
/// false when one didn't finish in time.
pub(crate) fn settle(api: &ControlApi, steps: &[IdleStep], limit: Duration) -> bool {
    let clock = api.clock();
    let start = clock.monotonic();
    let left = || limit.saturating_sub(clock.monotonic().saturating_sub(start));
    let hop: Handler = Arc::new(|_| Ok(Value::Null));
    let hops = |count: usize| {
        (0..count).all(|_| {
            api.on_main("wait.idle", Arc::clone(&hop), Map::new(), left())
                .is_ok()
        })
    };
    if !hops(2) {
        return false;
    }
    if !steps.iter().all(|step| step(left())) {
        return false;
    }
    // A step may have set work going on the main thread (a dialog's answer starts a load).
    steps.is_empty() || hops(2)
}

/// `wait.idle`.
pub(crate) fn idle(
    api: &ControlApi,
    steps: &[IdleStep],
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let clock = api.clock();
    let start = clock.monotonic();
    let wait = limit(api, seconds(args, DEFAULT_WAIT));
    if settle(api, steps, wait) {
        let waited = clock.monotonic().saturating_sub(start);
        return Ok(json!({
            "idle": true,
            "waited_ms": u64::try_from(waited.as_millis()).unwrap_or(u64::MAX),
        }));
    }
    Err(CallError::new(
        format!(
            "wait.idle: the program didn't settle within {} s.",
            format_g(wait.as_secs_f64())
        ),
        Code::Timeout,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fails on the old code: there was no wait.until (nothing to resolve a field or a
    // condition).
    #[test]
    fn paths_and_conditions() {
        let v = json!({"run": "running", "list": [{"t": "A"}], "n": 2});
        assert_eq!(at_path(&v, "run"), Some(&json!("running")));
        assert_eq!(at_path(&v, "list.0.t"), Some(&json!("A")));
        assert_eq!(at_path(&v, "list.9"), None);
        assert_eq!(at_path(&v, ""), Some(&v));
        let args = |a: Value| a.as_object().unwrap().clone();
        assert!(met(Some(&json!(2.0)), &args(json!({"equals": 2}))));
        assert!(!met(None, &args(json!({"equals": 2}))));
        assert!(met(None, &args(json!({"not_equals": 2}))));
        assert!(met(None, &args(json!({"exists": false}))));
        assert!(!met(Some(&json!("")), &args(json!({}))));
        assert!(met(Some(&json!("x")), &args(json!({}))));
    }
}
