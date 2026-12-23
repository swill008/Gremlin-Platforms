// SPDX-License-Identifier: GPL-3.0-only

//! `perf.cpu {seconds}` (13 S145): which threads of the program use the processor over a
//! stretch of time, busiest first. All threads of the process count, the program's own and
//! Qt's and the drivers'. A waiting call (13 S59): other calls are answered while it measures.
//! Reads thread times twice; keeps nothing and starts no thread.

use gremlin_core::clock::{self, Clock};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::threads::PREFIX;
use gremlin_os_win::thread_times::{process_threads, OsThread};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The shortest and longest stretch (seconds) `perf.cpu` measures.
const SECONDS_MIN: f64 = 0.1;
const SECONDS_MAX: f64 = 60.0;
/// The call's time limit: the longest stretch plus room for the two reads.
const LIMIT: Duration = Duration::from_secs(70);

/// Registers `perf.cpu`.
pub(crate) fn register(api: &Arc<ControlApi>) {
    let busy = Arc::new(AtomicBool::new(false));
    api.register(
        "perf.cpu",
        CallSpec::new(
            "Which threads of the program use the processor over {seconds} (0.1 to 60), busiest \
             first: name, Windows id, share_percent (of one processor core over those seconds) and \
             cpu_s (processor seconds used in them). Every thread of the process counts, the \
             program's, Qt's and the drivers'. Other calls are answered while it measures; a \
             second perf.cpu while one runs is refused (busy).",
        )
        .waits()
        .reads()
        .timeout(LIMIT)
        .arg(
            "seconds",
            Arg::new(ArgType::Float)
                .required()
                .help("How long to measure.")
                .min(SECONDS_MIN)
                .max(SECONDS_MAX),
        ),
        Arc::new(move |args| {
            let clock = clock::program();
            perf_cpu(&busy, clock.as_ref(), &process_threads, args)
        }),
    );
}

/// Sets the flag for one measurement and clears it when done, also on an early return.
struct BusyGuard<'a>(&'a AtomicBool);

impl<'a> BusyGuard<'a> {
    /// The guard only when this call set the flag. (`then_some(Self(flag))` made the guard
    /// either way, and dropping the unused one cleared the running call's flag.)
    fn take(flag: &'a AtomicBool) -> Option<Self> {
        if flag.swap(true, Ordering::SeqCst) {
            None
        } else {
            Some(Self(flag))
        }
    }
}

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn perf_cpu(
    busy: &AtomicBool,
    clock: &dyn Clock,
    sample: &dyn Fn() -> Vec<OsThread>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let seconds = args
        .get("seconds")
        .and_then(Value::as_f64)
        .filter(|s| (SECONDS_MIN..=SECONDS_MAX).contains(s))
        .ok_or_else(|| CallError::new("seconds must be a number from 0.1 to 60.", Code::BadArgs))?;
    let Some(_guard) = BusyGuard::take(busy) else {
        return Err(CallError::new(
            "perf.cpu is measuring already. Wait for it to answer, then ask again.",
            Code::Busy,
        ));
    };
    let first = sample();
    let began = clock.monotonic();
    clock.sleep(Duration::from_secs_f64(seconds));
    let elapsed = clock
        .monotonic()
        .saturating_sub(began)
        .as_secs_f64()
        .max(SECONDS_MIN / 10.0);
    let last = sample();
    Ok(json!({
        "seconds": seconds,
        "threads": rows(&first, &last, elapsed),
    }))
}

fn round(x: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (x * scale).round() / scale
}

/// Each thread alive at the end with the processor time it used since the first read (a thread
/// that began in between counts from zero), busiest first, then by name and id.
fn rows(first: &[OsThread], last: &[OsThread], elapsed: f64) -> Vec<Value> {
    let mut used: Vec<(&OsThread, f64)> = last
        .iter()
        .map(|t| {
            let before = first
                .iter()
                .find(|f| f.os_id == t.os_id)
                .map_or(0.0, |f| f.cpu_s);
            (t, (t.cpu_s - before).max(0.0))
        })
        .collect();
    used.sort_by(|a, b| {
        b.1.total_cmp(&a.1)
            .then_with(|| a.0.name.cmp(&b.0.name))
            .then_with(|| a.0.os_id.cmp(&b.0.os_id))
    });
    used.into_iter()
        .map(|(t, delta)| {
            let name = t
                .name
                .as_deref()
                .map(|n| n.strip_prefix(PREFIX).unwrap_or(n));
            json!({
                "name": name,
                "os_id": t.os_id,
                "share_percent": round(delta / elapsed * 100.0, 1),
                "cpu_s": round(delta, 3),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
