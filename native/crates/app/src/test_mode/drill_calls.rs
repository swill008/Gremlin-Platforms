// SPDX-License-Identifier: GPL-3.0-only

//! The fire drills of test mode (13 S144, FT-DRILLS): `test.stall`, `test.panic`,
//! `test.log_flood`, `test.power_event` and `test.display`. They are registered only over the
//! fakes (`register_calls` returns before them otherwise), so in normal mode each answers
//! `unknown_call` and `help` does not list it (13 S32). They prove, on the real program, that
//! Log When Not Responding, `program.ping`, `program.stacks`, the thread counters and the
//! doctor work; the last two drive the System row's handlers (01 S228).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::sync::{lock, Event as Signal};
use gremlin_core::threads;
use gremlin_core::trace_system::SystemEvent;
use serde_json::{json, Map, Value};

use super::Engine;

/// The longest a stall lasts (13 S144).
const STALL_MAX_MS: u32 = 30_000;
/// The most lines `test.log_flood` writes (13 S144).
const FLOOD_MAX_LINES: u32 = 100_000;
/// The longest a flood is spread over.
const FLOOD_MAX_SECONDS: f64 = 60.0;
/// Time beyond the drill's own that a call waits for its thread to take the work.
const GRACE: Duration = Duration::from_secs(10);
/// A flood paces itself once per this many lines.
const PACE_EVERY: u32 = 50;

/// A screen's size and scale (percent), as the display drill remembers them.
type ScreenState = ([u32; 2], u32);
/// What `test.display` assumes for a screen it has not driven before.
const DEFAULT_SIZE: [u32; 2] = [1920, 1080];
const DEFAULT_SCALE: u32 = 100;

fn bad(text: &str) -> CallError {
    CallError::new(text, Code::BadArgs)
}

/// Waits `pause` of real time (the control API's clock is the real one, also in test mode).
fn hold(clock: &dyn Clock, pause: Duration) {
    clock.wait_timeout(&Signal::new(), pause);
}

/// `test.stall {thread, ms}`: stalls the window, input or API thread for `ms` and answers when
/// it is over. The window and input threads are held by a job on their own queue; the API
/// thread is the one serving this call.
fn stall(
    engine: &Engine,
    clock: &Arc<dyn Clock>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let thread = args
        .get("thread")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let ms = args
        .get("ms")
        .and_then(Value::as_u64)
        .filter(|ms| (1..=u64::from(STALL_MAX_MS)).contains(ms))
        .ok_or_else(|| bad("test.stall: ms is a whole number from 1 to 30000."))?;
    let pause = Duration::from_millis(ms);
    let done = Arc::new(Signal::new());
    let job = {
        let (clock, done) = (Arc::clone(clock), Arc::clone(&done));
        move || {
            hold(clock.as_ref(), pause);
            done.set();
        }
    };
    match thread {
        "window" => engine.main.post(Box::new(job)),
        "input" => engine
            .input
            .call(job)
            .map_err(|e| CallError::failed(format!("test.stall: {e}")))?,
        "api" => job(),
        _ => return Err(bad("test.stall: thread is window, input or api.")),
    }
    if !clock.wait_timeout(&done, pause + GRACE) {
        return Err(CallError::new(
            format!("test.stall: the {thread} thread did not take the stall."),
            Code::Timeout,
        ));
    }
    Ok(json!({"thread": thread, "ms": ms}))
}

/// `test.panic`: a panic in a short-lived test thread (the thread helpers log it and list the
/// thread as ended by a panic).
fn panic_drill() -> Result<Value, CallError> {
    let handle = threads::start(
        "test-panic",
        || panic!("test.panic: a fire drill panic in a test thread"),
        None,
    )
    .map_err(|e| CallError::failed(format!("test.panic: {e}")))?;
    if !handle.wait(GRACE) {
        return Err(CallError::new(
            "test.panic: the test thread did not end.",
            Code::Timeout,
        ));
    }
    Ok(json!({"thread": handle.name(), "panicked": true}))
}

/// `test.log_flood {lines, seconds?}`: writes `lines` log lines, spread over `seconds` (none:
/// as fast as possible), and answers how many. The lines go to the system log at Warning, so
/// they pass the default Diagnostic logs level and reach system.log (a drill under another target
/// or a lower level is dropped by the log gates and proves nothing).
fn log_flood(clock: &Arc<dyn Clock>, args: &Map<String, Value>) -> Result<Value, CallError> {
    let lines = args
        .get("lines")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=FLOOD_MAX_LINES).contains(n))
        .ok_or_else(|| bad("test.log_flood: lines is a whole number from 1 to 100000."))?;
    let seconds = match args.get("seconds") {
        None | Some(Value::Null) => 0.0,
        Some(value) => value
            .as_f64()
            .filter(|s| (0.0..=FLOOD_MAX_SECONDS).contains(s))
            .ok_or_else(|| bad("test.log_flood: seconds is a number from 0 to 60."))?,
    };
    let started = clock.monotonic();
    let never = Signal::new();
    for n in 1..=lines {
        log::warn!(target: "system", "log flood line {n} of {lines}");
        if seconds > 0.0 && (n % PACE_EVERY == 0 || n == lines) {
            let due = Duration::from_secs_f64(seconds * f64::from(n) / f64::from(lines));
            let spent = clock.monotonic().saturating_sub(started);
            if due > spent {
                clock.wait_timeout(&never, due - spent);
            }
        }
    }
    Ok(json!({"written": lines}))
}

/// `test.power_event {event}` as the System row's event.
fn power_event(args: &Map<String, Value>) -> Result<(SystemEvent, &'static str), CallError> {
    match args.get("event").and_then(Value::as_str) {
        Some("sleep") => Ok((SystemEvent::Sleep, "sleep")),
        Some("wake") => Ok((SystemEvent::Wake, "wake")),
        _ => Err(bad("test.power_event: event is sleep or wake.")),
    }
}

fn dimension(args: &Map<String, Value>, key: &str, default: u32) -> Result<u32, CallError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n >= 1)
            .ok_or_else(|| {
                bad(&format!(
                    "test.display: {key} is a whole number of 1 or more."
                ))
            }),
    }
}

/// `test.display {change, screen, width?, height?, scale?}` as the System row's event. The
/// screens driven so far are remembered in `known`, so a `changed` names the size before it.
/// A field left out of `changed` keeps its remembered value; a screen not driven before starts
/// at 1920x1080, 100 %.
fn display_event(
    args: &Map<String, Value>,
    known: &mut BTreeMap<String, ScreenState>,
) -> Result<(SystemEvent, String, String), CallError> {
    let change = args
        .get("change")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let name = args
        .get("screen")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("test.display: screen is the screen's name."))?
        .to_string();
    let before = known
        .get(&name)
        .copied()
        .unwrap_or((DEFAULT_SIZE, DEFAULT_SCALE));
    let after = (
        [
            dimension(args, "width", before.0[0])?,
            dimension(args, "height", before.0[1])?,
        ],
        dimension(args, "scale", before.1)?,
    );
    let event = match change {
        "added" => {
            known.insert(name.clone(), after);
            SystemEvent::ScreenAdded {
                name: name.clone(),
                size: after.0,
                scale: after.1,
            }
        }
        "removed" => {
            known.remove(&name);
            SystemEvent::ScreenRemoved { name: name.clone() }
        }
        "changed" => {
            known.insert(name.clone(), after);
            SystemEvent::ScreenChanged {
                name: name.clone(),
                before,
                after,
            }
        }
        _ => return Err(bad("test.display: change is added, removed or changed.")),
    };
    Ok((event, change.to_string(), name))
}

/// Registers the drills (only called over the fakes).
pub(super) fn register(api: &ControlApi, engine: &Arc<Engine>) {
    let clock = api.clock();
    let (e, c) = (Arc::clone(engine), Arc::clone(&clock));
    api.register(
        "test.stall",
        CallSpec::new(
            "Test mode: stalls the window, input or api thread for ms and answers when it is \
             over (the other calls are answered meanwhile).",
        )
        .waits()
        .timeout(Duration::from_millis(u64::from(STALL_MAX_MS)) + GRACE + GRACE)
        .arg(
            "thread",
            Arg::new(ArgType::Str)
                .required()
                .help("window, input or api.")
                .choices(vec![json!("window"), json!("input"), json!("api")]),
        )
        .arg(
            "ms",
            Arg::new(ArgType::Int)
                .required()
                .help("How long, in milliseconds.")
                .min(1.0)
                .max(f64::from(STALL_MAX_MS)),
        ),
        Arc::new(move |args| stall(&e, &c, args)),
    );
    api.register(
        "test.panic",
        CallSpec::new("Test mode: a panic in a short-lived test thread."),
        Arc::new(|_| panic_drill()),
    );
    let c = Arc::clone(&clock);
    api.register(
        "test.log_flood",
        CallSpec::new("Test mode: writes lines log lines, spread over seconds when given.")
            .waits()
            .timeout(Duration::from_secs_f64(FLOOD_MAX_SECONDS) + GRACE + GRACE)
            .arg(
                "lines",
                Arg::new(ArgType::Int)
                    .required()
                    .help("How many lines, 1 to 100000.")
                    .min(1.0)
                    .max(f64::from(FLOOD_MAX_LINES)),
            )
            .arg(
                "seconds",
                Arg::new(ArgType::Float)
                    .help("Spread them over this many seconds (0 to 60); none: at once.")
                    .min(0.0)
                    .max(FLOOD_MAX_SECONDS),
            ),
        Arc::new(move |args| log_flood(&c, args)),
    );
    api.register(
        "test.power_event",
        CallSpec::new("Test mode: the System row's handler hears the PC sleep or wake.").arg(
            "event",
            Arg::new(ArgType::Str)
                .required()
                .help("sleep or wake.")
                .choices(vec![json!("sleep"), json!("wake")]),
        ),
        Arc::new(|args| {
            let (event, text) = power_event(args)?;
            crate::system_row::handle(event);
            Ok(json!({"event": text}))
        }),
    );
    let known: Mutex<BTreeMap<String, ScreenState>> = Mutex::default();
    let size = |help: &str| Arg::new(ArgType::Int).help(help).min(1.0).max(100_000.0);
    api.register(
        "test.display",
        CallSpec::new(
            "Test mode: the System row's handler hears a screen added, removed or changed.",
        )
        .arg(
            "change",
            Arg::new(ArgType::Str)
                .required()
                .help("added, removed or changed.")
                .choices(vec![json!("added"), json!("removed"), json!("changed")]),
        )
        .arg(
            "screen",
            Arg::new(ArgType::Str)
                .required()
                .help("The screen's name, e.g. \\\\.\\DISPLAY2."),
        )
        .arg(
            "width",
            size("The screen's width in pixels (after the change)."),
        )
        .arg(
            "height",
            size("The screen's height in pixels (after the change)."),
        )
        .arg(
            "scale",
            Arg::new(ArgType::Int)
                .help("The screen's scale in percent (after the change).")
                .min(1.0)
                .max(1000.0),
        ),
        Arc::new(move |args| {
            let (event, change, screen) = display_event(args, &mut lock(&known))?;
            crate::system_row::handle(event);
            Ok(json!({"change": change, "screen": screen}))
        }),
    );
}

#[cfg(test)]
mod tests;
