// SPDX-License-Identifier: GPL-3.0-only

//! `perf.latency`: presses a made-up input several times and times the answer.

use super::{flag, not_ready, Parts, ROUNDS_DEFAULT, ROUND_LIMIT, SETTLE_LIMIT};
use crate::test_mode::Engine;
use gremlin_core::control::{CallError, Code, ControlApi};
use serde_json::{json, Map, Value};
use std::sync::Weak;
use std::time::Duration;

pub(super) fn perf_latency(
    p: &Parts,
    api: &Weak<ControlApi>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let api = api.upgrade().ok_or_else(|| not_ready("The control API"))?;
    let engine = p.engine.as_ref().ok_or_else(|| not_ready("The engine"))?;
    if !engine.run_active() {
        return Err(CallError::new(
            "The profile isn't running. Start the profile, then try again (perf.latency measures a running profile).",
            Code::NotReady,
        ));
    }
    if !p.test_mode && !flag(args, "confirm") {
        return Err(CallError::new(
            "This presses and releases a button of a plugged-in device several times, so the \
             bindings' real outputs happen. Call again with confirm: true.",
            Code::Refused,
        ));
    }
    let rounds = args
        .get("count")
        .and_then(Value::as_u64)
        .unwrap_or(ROUNDS_DEFAULT);
    let mut simulate = Map::new();
    simulate.insert(
        "device".into(),
        args.get("device").cloned().unwrap_or(Value::Null),
    );
    simulate.insert("kind".into(), json!("button"));
    simulate.insert("id".into(), args.get("id").cloned().unwrap_or(Value::Null));
    let budget = api.time_left(gremlin_core::control::LONG_TIMEOUT);
    let done = measure(
        engine.as_ref(),
        &simulate,
        rounds,
        budget,
        (ROUND_LIMIT, SETTLE_LIMIT),
    )?;
    let mut samples = done.samples;
    let missed = done.missed;
    samples.sort_by(f64::total_cmp);
    let round3 = |x: f64| (x * 1000.0).round() / 1000.0;
    let median = match samples.len() {
        0 => None,
        n if n % 2 == 1 => Some(samples[n / 2]),
        n => Some((samples[n / 2 - 1] + samples[n / 2]) / 2.0),
    };
    Ok(json!({
        "rounds": done.rounds,
        "asked": rounds,
        "stopped_early": done.stopped_early,
        "answered": samples.len(),
        "missed": missed,
        "min_ms": samples.first().map(|x| round3(*x)),
        "median_ms": median.map(round3),
        "max_ms": samples.last().map(|x| round3(*x)),
        "samples_ms": samples.iter().map(|x| round3(*x)).collect::<Vec<_>>(),
        "enabled_now": done.enabled_now,
        "method": "Real time (monotonic clock) from just before the simulated button press enters at the \
                   input module layer (input.simulate) until the first new entry is in the \
                   outputs ring (outputs.recent). Includes the input thread's handling; leaves \
                   out the device, the Windows driver and the receiving program.",
        "note": if done.stopped_early {
            json!("Stopped before the rounds asked for were done: the call's time limit is near (the button was let go).")
        } else if missed > 0 {
            json!("A missed round had no output within 0.5 s: the button may have no binding that writes an output.")
        } else {
            Value::Null
        },
    }))
}

/// What `perf.latency` presses and reads: the engine (a fake in the tests).
pub(super) trait LatencyPort {
    /// A simulated input.
    fn simulate(&self, args: &Map<String, Value>) -> Result<(), CallError>;
    /// The outputs ring after `after` (the engine's `live_recent_outputs`).
    fn outputs(&self, after: Option<u64>, limit: usize) -> Value;
    /// Lets the input thread finish what was started, for at most `limit`.
    fn settle(&self, limit: Duration);
}

impl LatencyPort for Engine {
    fn simulate(&self, args: &Map<String, Value>) -> Result<(), CallError> {
        self.live_simulate(args).map(|_| ())
    }

    fn outputs(&self, after: Option<u64>, limit: usize) -> Value {
        self.live_recent_outputs(after, limit, &[], false)
    }

    fn settle(&self, limit: Duration) {
        self.settle_input(limit);
    }
}

/// What the rounds found.
pub(super) struct Measured {
    samples: Vec<f64>,
    missed: u64,
    /// Rounds that ran to the end.
    pub(super) rounds: u64,
    pub(super) stopped_early: bool,
    enabled_now: bool,
}

/// Runs up to `rounds` press/release rounds (`base` names the button) within `budget`: a round
/// starts only while its worst case (`limits`: the wait for an output, then the settle) still
/// fits, so the call ends inside its own time limit. A press is always followed by its release,
/// whatever happened to the press or the wait.
pub(super) fn measure(
    port: &dyn LatencyPort,
    base: &Map<String, Value>,
    rounds: u64,
    budget: Duration,
    limits: (Duration, Duration),
) -> Result<Measured, CallError> {
    let (round_limit, settle_limit) = limits;
    let clock = gremlin_core::clock::program();
    let begun = clock.monotonic();
    let mut simulate = base.clone();
    // The ring switches on at the first read; the cursor starts at what is there now.
    let first = port.outputs(None, 1);
    let enabled_now = first["enabled_now"] == json!(true);
    let mut cursor = first["next"].as_u64().unwrap_or(0);
    let mut found = Measured {
        samples: Vec::new(),
        missed: 0,
        rounds: 0,
        stopped_early: false,
        enabled_now,
    };
    for _ in 0..rounds {
        let left = budget.saturating_sub(clock.monotonic().saturating_sub(begun));
        if left < round_limit + settle_limit {
            found.stopped_early = true;
            break;
        }
        simulate.insert("value".into(), json!(true));
        let sent = clock.monotonic();
        let pressed = port.simulate(&simulate);
        let took = if pressed.is_ok() {
            wait_for_output(port, &mut cursor, sent, round_limit)
        } else {
            None
        };
        // Let go and let the program finish, so the next round starts quiet.
        simulate.insert("value".into(), json!(false));
        let released = port.simulate(&simulate);
        port.settle(settle_limit);
        let drain = port.outputs(Some(cursor), 500);
        cursor = drain["next"].as_u64().unwrap_or(cursor);
        pressed?;
        released?;
        match took {
            Some(took) => found.samples.push(took.as_secs_f64() * 1000.0),
            None => found.missed += 1,
        }
        found.rounds += 1;
    }
    Ok(found)
}

/// Polls the outputs ring until it holds an entry after `cursor`; the time since `sent`, or
/// `None` after `limit`. `cursor` moves to what was read.
fn wait_for_output(
    port: &dyn LatencyPort,
    cursor: &mut u64,
    sent: Duration,
    limit: Duration,
) -> Option<Duration> {
    let clock = gremlin_core::clock::program();
    let elapsed = || clock.monotonic().saturating_sub(sent);
    loop {
        let read = port.outputs(Some(*cursor), 50);
        let found = read["entries"].as_array().is_some_and(|e| !e.is_empty());
        if found {
            let took = elapsed();
            *cursor = read["next"].as_u64().unwrap_or(*cursor);
            return Some(took);
        }
        if elapsed() >= limit {
            return None;
        }
        clock.sleep(Duration::from_micros(200));
    }
}
