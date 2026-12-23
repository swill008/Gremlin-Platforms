// SPDX-License-Identifier: GPL-3.0-only

//! 13 S144 and 01 S228 on the real path: the fire drills answered by the control API over a
//! test-mode engine. Every drill is `unknown_call` on the old code (none was registered), so
//! each test here fails there; none compiles on the old code because the module itself is new.
//! Every wait is bounded.

#![allow(clippy::disallowed_methods, reason = "tests wait in real time")]

use std::time::{Duration, Instant};

use gremlin_core::clock::{ShiftedClock, SystemClock};
use gremlin_core::trace::{self, Row};

use super::*;
use crate::test_mode::control_api;
use crate::test_mode::tests::engine;
use crate::watchdog::{Reporter, Watchdog};

const WAIT: Duration = Duration::from_secs(10);

fn args(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

/// Runs a call on its own thread (a drill stalls it) and hands back its answer on join.
fn dispatch_apart(
    api: &Arc<ControlApi>,
    call: &'static str,
    value: Value,
) -> std::thread::JoinHandle<Value> {
    let api = Arc::clone(api);
    std::thread::spawn(move || api.dispatch(call, Some(&value)))
}

#[test]
fn every_drill_is_listed_by_help_in_test_mode() {
    let (engine, _dir) = engine("drills-help");
    let api = control_api(&engine, "test");
    let help = api.dispatch("help", None).to_string();
    for call in [
        "test.stall",
        "test.panic",
        "test.log_flood",
        "test.power_event",
        "test.display",
    ] {
        assert!(help.contains(call), "{call} is not listed: {help}");
    }
}

#[test]
fn an_api_stall_lasts_as_long_as_asked_and_answers_with_the_thread() {
    let (engine, _dir) = engine("drills-api");
    let api = control_api(&engine, "test");
    let started = Instant::now();
    let answer = api.dispatch("test.stall", Some(&json!({"thread": "api", "ms": 250})));
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(answer["result"]["thread"], json!("api"));
    assert_eq!(answer["result"]["ms"], json!(250));
    assert!(started.elapsed() >= Duration::from_millis(240), "it waited");
}

#[test]
fn a_stall_outside_the_limits_or_on_an_unknown_thread_is_bad_args() {
    let (engine, _dir) = engine("drills-bad");
    let api = control_api(&engine, "test");
    for body in [
        json!({"thread": "api", "ms": 30_001}),
        json!({"thread": "api", "ms": 0}),
        json!({"thread": "network", "ms": 100}),
        json!({"ms": 100}),
    ] {
        let answer = api.dispatch("test.stall", Some(&body));
        assert_eq!(answer["ok"], json!(false), "{body}: {answer}");
        assert_eq!(answer["code"], json!("bad_args"), "{body}: {answer}");
    }
}

#[test]
fn a_window_stall_holds_the_window_queue_for_the_time_asked() {
    let (engine, _dir) = engine("drills-window");
    let api = control_api(&engine, "test");
    let call = dispatch_apart(&api, "test.stall", json!({"thread": "window", "ms": 300}));
    // This thread made the engine, so it is the window thread: it runs what is queued.
    let main = engine.main_thread();
    let deadline = Instant::now() + WAIT;
    let mut held = None;
    while held.is_none() && Instant::now() < deadline {
        let at = Instant::now();
        if main.run_pending() > 0 {
            held = Some(at.elapsed());
        } else {
            main.wait(Duration::from_millis(10));
        }
    }
    let held = held.expect("the stall job reached the window queue");
    assert!(
        held >= Duration::from_millis(280),
        "the queue was held {held:?}"
    );
    let answer = call.join().expect("the call ended");
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(answer["result"]["thread"], json!("window"));
}

#[test]
fn an_input_stall_keeps_the_input_thread_busy_while_other_calls_are_answered() {
    let (engine, _dir) = engine("drills-input");
    let api = control_api(&engine, "test");
    let call = dispatch_apart(&api, "test.stall", json!({"thread": "input", "ms": 800}));
    let deadline = Instant::now() + WAIT;
    let mut busy = false;
    while !busy && Instant::now() < deadline {
        // A call that waits for the input thread gives up while the stall holds it.
        busy = !engine.input.wait_idle(Duration::from_millis(50));
    }
    assert!(busy, "the input thread was held");
    // The stall is a waiting call: the one-call lock is free, so `hello` is answered.
    let hello = api.dispatch("hello", None);
    assert_eq!(hello["ok"], json!(true), "{hello}");
    let answer = call.join().expect("the call ended");
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert!(
        engine.input.wait_idle(WAIT),
        "the input thread is free again"
    );
}

/// The watchdog's system.log lines, kept; the rest of a report is left empty here.
#[derive(Default)]
struct Warnings(Mutex<Vec<String>>);

impl Warnings {
    /// The lines about the input thread.
    fn input(&self) -> Vec<String> {
        lock(&self.0)
            .iter()
            .filter(|line| line.starts_with("Input thread"))
            .cloned()
            .collect()
    }
}

impl Reporter for Warnings {
    fn warn(&self, text: &str) {
        lock(&self.0).push(text.to_owned());
    }
    fn note(&self, _area: &str, _text: &str) {}
    fn event(&self, _text: &str) {}
    fn thread_stacks(&self) -> String {
        String::new()
    }
    fn main_thread_blocks(&self) -> Vec<String> {
        Vec::new()
    }
    fn recent_block(&self) -> String {
        String::new()
    }
}

/// To-do 248 (01 S113, 13 S144, 13 S91): in test mode `test.stall {thread: input}` is an
/// input stall to Log When Not Responding. The watchdog runs on the program's clock as
/// `shell/program.rs` makes it in test mode (real time), here with a 1 s limit (twice the idle
/// loop's beat); while the drill holds the input thread, the heartbeat's silence (`silent_ms`
/// in `threads.list` and `program.ping`) grows past it, one "Input thread not responding" dump
/// is written, and one "responding again" once the drill ends. Fails on the old code: the
/// heartbeat was stamped and read on the fakes' clock, which only `test.step_clock` moves, so
/// its silence stayed 0 and nothing was written.
#[test]
fn an_input_stall_drill_is_reported_by_the_watchdog_on_the_programs_clock() {
    const LIMIT: Duration = Duration::from_secs(1);
    let (engine, _dir) = engine("drills-input-watchdog");
    let api = control_api(&engine, "test");
    let warnings = Arc::new(Warnings::default());
    let program_clock: Arc<dyn Clock> = Arc::new(ShiftedClock::new(Arc::new(SystemClock)));
    let dog = Watchdog::with_threshold(
        program_clock,
        Arc::clone(&warnings) as Arc<dyn Reporter>,
        LIMIT,
    );
    let heartbeat = engine.input_heartbeat();
    dog.watch_input(Arc::clone(&heartbeat));
    dog.apply_wanted(true);
    let call = dispatch_apart(&api, "test.stall", json!({"thread": "input", "ms": 2500}));
    let mut loudest = Duration::ZERO;
    let deadline = Instant::now() + WAIT;
    while !call.is_finished() && Instant::now() < deadline {
        // The window thread answers throughout: only the input thread is held.
        dog.beat();
        loudest = loudest.max(heartbeat.silent_for());
        std::thread::sleep(Duration::from_millis(20));
    }
    let answer = call.join().expect("the call ended");
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert!(
        loudest >= LIMIT,
        "the heartbeat fell silent while the drill held the thread: {loudest:?}"
    );
    let deadline = Instant::now() + WAIT;
    while warnings.input().len() < 2 && Instant::now() < deadline {
        dog.beat();
        std::thread::sleep(Duration::from_millis(20));
    }
    dog.apply_wanted(false);
    let input = warnings.input();
    assert_eq!(input.len(), 2, "one dump, then one recovery: {input:?}");
    assert!(
        input[0].starts_with("Input thread not responding for "),
        "{input:?}"
    );
    assert!(
        input[1].starts_with("Input thread responding again after "),
        "{input:?}"
    );
}

#[test]
fn a_panic_drill_ends_a_short_lived_thread_and_names_it() {
    let (engine, _dir) = engine("drills-panic");
    let api = control_api(&engine, "test");
    let answer = api.dispatch("test.panic", None);
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(answer["result"]["panicked"], json!(true));
    let name = answer["result"]["thread"].as_str().unwrap_or_default();
    assert!(name.contains("test-panic"), "the thread is named: {name}");
    assert!(
        !threads::running().iter().any(|n| n == name),
        "the thread has ended"
    );
}

#[test]
fn a_log_flood_writes_the_lines_asked_and_spreads_them_over_the_seconds() {
    let (engine, _dir) = engine("drills-flood");
    let api = control_api(&engine, "test");
    let quick = api.dispatch("test.log_flood", Some(&json!({"lines": 200})));
    assert_eq!(quick["result"]["written"], json!(200), "{quick}");
    let started = Instant::now();
    let slow = api.dispatch(
        "test.log_flood",
        Some(&json!({"lines": 100, "seconds": 0.3})),
    );
    assert_eq!(slow["result"]["written"], json!(100), "{slow}");
    assert!(
        started.elapsed() >= Duration::from_millis(280),
        "spread out"
    );
    for body in [
        json!({"lines": 100_001}),
        json!({"lines": 0}),
        json!({"lines": 5, "seconds": 61}),
    ] {
        let answer = api.dispatch("test.log_flood", Some(&body));
        assert_eq!(answer["code"], json!("bad_args"), "{body}: {answer}");
    }
}

#[cfg(feature = "qt")] // the program's log files (`crate::logs`) are built with the Qt program
#[test]
fn a_log_flood_reaches_the_system_log_file() {
    use ::log::Log;
    let clock: Arc<dyn Clock> = Arc::new(gremlin_core::clock::SystemClock);
    let lines = crate::log_capture::capture(|| {
        log_flood(&clock, &args(&json!({"lines": 50}))).unwrap();
    });
    assert_eq!(lines.len(), 50, "{lines:?}");
    let dir = std::env::temp_dir().join(format!("nf-flood-logs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let logs = Arc::new(crate::logs::ProgramLogs::new());
    logs.open(&dir).unwrap();
    // The process logger at the default Diagnostic logs level (Warning), the feed stopped.
    let feed = gremlin_core::log_feed::LiveFeed::new(
        clock.clone(),
        Box::new(|| "Warning".to_owned()),
        Box::new(|_| {}),
    );
    feed.apply_level("Warning");
    let process_logger = gremlin_core::log_feed::FeedLog::new(logs.clone(), feed);
    for line in &lines {
        process_logger.log(
            &::log::Record::builder()
                .target(&line.target)
                .level(line.level)
                .args(format_args!("{}", line.text))
                .build(),
        );
    }
    let system = std::fs::read_to_string(dir.join("system.log")).unwrap();
    assert_eq!(system.matches("log flood line").count(), 50, "{system}");
    drop(process_logger);
    drop(logs);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_power_and_display_drills_build_the_events_the_system_row_hears() {
    let (sleep, text) = power_event(&args(&json!({"event": "sleep"}))).unwrap();
    assert_eq!((sleep, text), (SystemEvent::Sleep, "sleep"));
    let (wake, _) = power_event(&args(&json!({"event": "wake"}))).unwrap();
    assert_eq!(wake, SystemEvent::Wake);
    assert!(power_event(&args(&json!({"event": "hibernate"}))).is_err());

    let mut known = BTreeMap::new();
    let drive = |known: &mut BTreeMap<String, ScreenState>, body: Value| {
        display_event(&args(&body), known).unwrap().0
    };
    assert_eq!(
        drive(
            &mut known,
            json!({"change": "added", "screen": "D2", "width": 2560, "height": 1440, "scale": 150})
        ),
        SystemEvent::ScreenAdded {
            name: "D2".into(),
            size: [2560, 1440],
            scale: 150
        }
    );
    // A change names the size before it (remembered) and keeps what was left out.
    assert_eq!(
        drive(
            &mut known,
            json!({"change": "changed", "screen": "D2", "scale": 200})
        ),
        SystemEvent::ScreenChanged {
            name: "D2".into(),
            before: ([2560, 1440], 150),
            after: ([2560, 1440], 200)
        }
    );
    assert_eq!(
        drive(&mut known, json!({"change": "removed", "screen": "D2"})),
        SystemEvent::ScreenRemoved { name: "D2".into() }
    );
    assert!(display_event(
        &args(&json!({"change": "moved", "screen": "D2"})),
        &mut known
    )
    .is_err());
    assert!(display_event(&args(&json!({"change": "added", "screen": ""})), &mut known).is_err());
}

/// 01 S228 end to end: with the System row ticked, both drills reach `system_row::handle` and
/// a SYSTEM line is written; unticked, nothing is.
#[test]
fn the_power_and_display_drills_write_system_lines_only_while_the_row_is_ticked() {
    let _tracer_lock = crate::test_mode::tests::GLOBAL_TRACER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (engine, _dir) = engine("drills-system");
    let api = control_api(&engine, "test");
    let tracer = trace::global();
    let was_enabled = tracer.enabled();
    let was_ticked = tracer.row_ticked(Row::System);
    tracer.set_enabled(true);

    tracer.set_row(Row::System, false);
    // The Trace tab's lines at the SYSTEM point that name a drilled screen.
    let drill_lines = |tracer: &trace::Tracer| {
        tracer
            .lines()
            .into_iter()
            .filter(|line| line.point == "SYSTEM")
            .map(|line| line.detail)
            .filter(|detail| detail.contains("DRILL-OFF") || detail.contains("DRILL-ON"))
            .collect::<Vec<_>>()
    };
    assert!(drill_lines(tracer).is_empty(), "no stale drill lines");
    let off = api.dispatch(
        "test.display",
        Some(&json!({"change": "added", "screen": "DRILL-OFF", "width": 800, "height": 600})),
    );
    assert_eq!(off["ok"], json!(true), "{off}");
    assert_eq!(
        off["result"],
        json!({"change": "added", "screen": "DRILL-OFF"})
    );
    assert!(drill_lines(tracer).is_empty(), "unticked: no line");

    tracer.set_row(Row::System, true);
    let slept = api.dispatch("test.power_event", Some(&json!({"event": "sleep"})));
    assert_eq!(slept["result"], json!({"event": "sleep"}), "{slept}");
    let shown = api.dispatch(
        "test.display",
        Some(&json!({"change": "added", "screen": "DRILL-ON", "width": 800, "height": 600})),
    );
    assert_eq!(shown["ok"], json!(true), "{shown}");
    let lines = drill_lines(tracer);
    assert!(
        lines.iter().any(|line| line.contains("DRILL-ON")),
        "a SYSTEM line names the screen: {lines:?}"
    );

    tracer.set_row(Row::System, was_ticked);
    tracer.set_enabled(was_enabled);
}
