// SPDX-License-Identifier: GPL-3.0-only

//! `threads.list` and `program.ping`.

use super::ports::HealthPort;
use super::{ms, not_ready, Parts, PING_DEFAULT_S, STALL_LINES};
use gremlin_core::control::{CallError, ControlApi, Handler};
use gremlin_core::threads::{EndedThread, ThreadInfo, TimerInfo};
use gremlin_os_win::thread_times::OsThread;
use serde_json::{json, Map, Value};
use std::sync::{Arc, Weak};
use std::time::Duration;

pub(super) fn threads_list(p: &Parts, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let list = p.threads.list();
    let input = p.health.as_ref().and_then(|h| h.input());
    let window = p.health.as_ref().and_then(|h| h.window_silent());
    let os = gremlin_os_win::thread_times::process_threads();
    Ok(json!({
        "threads": thread_rows(&list, &os),
        "count": list.len(),
        "started_total": p.threads.started().saturating_sub(1),
        "input": input.map_or(Value::Null, |i| json!({
            "running": i.running,
            "silent_ms": ms(i.silent),
            "dropped_events": p.health.as_ref().map_or(0, |h| h.dropped_events()),
        })),
        "window": json!({"silent_ms": window.map(ms)}),
        "watchdog": json!({"running": p.health.as_ref().is_some_and(|h| h.watchdog_running())}),
        "timers": timer_rows(&p.threads.timers()),
        "input_queue": queue_row(p.health.as_deref()),
        "ended": ended_rows(&p.threads.ended()),
        "not_kept": ["other threads' beats", "thread stacks"],
    }))
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// Each listed thread with its Windows id and processor time (01 S235). A thread without a
/// noted id is matched by its name, when exactly one thread of the process has that name; a
/// thread not found gives null for both.
fn thread_rows(list: &[ThreadInfo], os: &[OsThread]) -> Vec<Value> {
    list.iter()
        .map(|t| {
            let full = format!("{}{}", gremlin_core::threads::PREFIX, t.name);
            let found = match t.os_id {
                Some(id) => os.iter().find(|o| o.os_id == id),
                None if t.timer => None,
                None => {
                    let mut same = os
                        .iter()
                        .filter(|o| o.name.as_deref() == Some(full.as_str()));
                    match (same.next(), same.next()) {
                        (Some(one), None) => Some(one),
                        _ => None,
                    }
                }
            };
            json!({
                "name": t.name,
                "kind": if t.timer { "timer" } else { "thread" },
                "alive": t.alive,
                "os_id": found.map(|o| o.os_id),
                "cpu_s": found.map(|o| round3(o.cpu_s)),
            })
        })
        .collect()
}

fn timer_rows(timers: &[TimerInfo]) -> Vec<Value> {
    timers
        .iter()
        .map(|t| json!({"name": t.name, "runs": t.runs, "overruns": t.overruns}))
        .collect()
}

fn ended_rows(ended: &[EndedThread]) -> Vec<Value> {
    ended
        .iter()
        .map(|e| json!({"name": e.name, "reason": e.reason.as_str(), "at": e.at}))
        .collect()
}

/// The input thread's queue now and its highest (zero when the program has none).
fn queue_row(health: Option<&dyn HealthPort>) -> Value {
    let (depth, highest) = health.map_or((0, 0), |h| h.input_queue());
    json!({"depth": depth, "highest": highest})
}

pub(super) fn ping(
    p: &Parts,
    api: &Weak<ControlApi>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let api = api.upgrade().ok_or_else(|| not_ready("The control API"))?;
    let limit = Duration::from_secs_f64(
        args.get("timeout_s")
            .and_then(Value::as_f64)
            .unwrap_or(PING_DEFAULT_S),
    );
    let clock = api.clock();
    let started = clock.monotonic();
    let elapsed = || clock.monotonic().saturating_sub(started);
    // The window thread: a no-op on the main thread. A time-out is the answer, not an error.
    let hop: Handler = Arc::new(|_| Ok(Value::Null));
    let main = match api.on_main("program.ping", hop, Map::new(), limit) {
        Ok(_) => json!({"answered": true, "ms": ms(elapsed())}),
        Err(error) => json!({
            "answered": false,
            "waited_ms": ms(elapsed()),
            "why": error.text,
        }),
    };
    let mid = clock.monotonic();
    // The main thread's wait and the input check share the one limit.
    let left = limit.saturating_sub(elapsed());
    let input = p.health.as_ref().and_then(|h| h.input()).map(|beat| {
        if !beat.running {
            return json!({"running": false, "answered": false});
        }
        let answered = p.health.as_ref().is_some_and(|h| h.input_answers(left));
        json!({
            "running": true,
            "answered": answered,
            "ms": ms(clock.monotonic().saturating_sub(mid)),
            "silent_ms": ms(beat.silent),
        })
    });
    let stalls: Vec<String> = p
        .tracer
        .recent_lines()
        .into_iter()
        .filter(|l| l.contains("Main window") || l.contains("Input thread"))
        .collect();
    let stalls = &stalls[stalls.len().saturating_sub(STALL_LINES)..];
    Ok(json!({
        "ok": true,
        "api_ms": 0,
        "main": main,
        "input": input,
        "window_silent_ms": p.health.as_ref().and_then(|h| h.window_silent()).map(ms),
        "watchdog": {"running": p.health.as_ref().is_some_and(|h| h.watchdog_running())},
        "recent_stalls": stalls,
        "stacks": "Not kept in memory; the system log has them under its \"Not responding for N s. \
                   Where every thread is:\" line: log {which: \"system\", lines: 2000} reads the latest.",
    }))
}

#[cfg(test)]
mod tests;
