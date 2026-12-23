// SPDX-License-Identifier: GPL-3.0-only

//! The API row over a control API with test calls and a memory-only tracer.

use super::*;
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::control::{Arg, ArgType, CallSpec, Handler};
use gremlin_core::session_file::parse_line;
use gremlin_core::trace::{Line, API};
use serde_json::{json, Value};

/// A control API with `window.type` (off the safe list), `window.open` (on it) and a call
/// that fails, wired to a tracer with Tracing on and the API row ticked as given.
fn setup(ticked: bool) -> (Arc<ControlApi>, Tracer) {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    let echo: Handler = Arc::new(|_| Ok(json!({"body": "the answer's body"})));
    api.register(
        "window.type",
        CallSpec::new("Types text.")
            .arg("window", Arg::new(ArgType::Str))
            .arg("text", Arg::new(ArgType::Str)),
        echo.clone(),
    );
    api.register(
        "window.open",
        CallSpec::new("Opens a window.").arg("id", Arg::new(ArgType::Str)),
        echo,
    );
    let tracer = Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
    tracer.set_enabled(true);
    tracer.set_row(Row::Api, ticked);
    wire(&api, &tracer);
    (api, tracer)
}

fn api_lines(tracer: &Tracer) -> Vec<Line> {
    tracer
        .lines()
        .into_iter()
        .filter(|line| line.point == API)
        .collect()
}

/// The call entry an API line holds.
fn call_of(line: &Line) -> (u64, String, String, Value, f64, String) {
    match parse_line(&line.detail) {
        Ok(Entry::Call {
            t_ms,
            caller,
            call,
            args,
            ms,
            result,
        }) => (t_ms, caller, call, args, ms, result),
        other => panic!("not a call entry: {other:?} in {}", line.detail),
    }
}

// Fails on the old code (13 S138): there was no API row and no call observer; a call wrote
// nothing to the trace.
#[test]
fn a_call_with_the_row_ticked_writes_one_api_line_with_caller_name_time_and_result() {
    let (api, tracer) = setup(true);
    let request = json!({
        "call": "window.open",
        "args": {"id": "tools.options"},
        "client": "gremlin-ctl"
    });
    assert_eq!(api.handle_request(&request)["ok"], true);
    let lines = api_lines(&tracer);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "gremlin-ctl");
    assert!(!lines[0].warning);
    let (t_ms, caller, call, args, ms, result) = call_of(&lines[0]);
    // In ms since Tracing was switched on (a moment ago).
    assert!(t_ms < 60_000, "{t_ms}");
    assert_eq!(caller, "gremlin-ctl");
    assert_eq!(call, "window.open");
    // On the safe list: the value is written.
    assert_eq!(args, json!({"id": "tools.options"}));
    assert!(ms.is_finite());
    assert_eq!(result, "ok");
    // Never the answer's body.
    assert!(!lines[0].detail.contains("the answer's body"));
}

// Fails on the old code (13 S138, setting 10 a): no API row; the value of a call off the safe
// list must never be written, only its name.
#[test]
fn the_value_of_a_call_off_the_safe_list_is_not_written() {
    let (api, tracer) = setup(true);
    with_caller_plugin(&api);
    let lines = api_lines(&tracer);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "plugin:elite");
    assert!(
        !lines[0].detail.contains("my secret"),
        "{}",
        lines[0].detail
    );
    let (_, caller, call, args, _, result) = call_of(&lines[0]);
    assert_eq!(caller, "plugin:elite");
    assert_eq!(call, "window.type");
    assert_eq!(args, json!({"window": null, "text": null}));
    assert_eq!(result, "ok");
}

fn with_caller_plugin(api: &ControlApi) {
    let args = json!({"window": "Main", "text": "my secret"});
    gremlin_core::control::with_caller("plugin:elite", || {
        api.dispatch("window.type", Some(&args));
    });
}

// Fails on the old code (13 S138): no API row; an error writes its code only.
#[test]
fn a_failed_call_writes_its_error_code_and_an_unknown_client_is_unknown() {
    let (api, tracer) = setup(true);
    api.handle_request(&json!({"call": "no.such.call"}));
    let lines = api_lines(&tracer);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (_, caller, call, _, _, result) = call_of(&lines[0]);
    assert_eq!(caller, "unknown");
    assert_eq!(call, "no.such.call");
    assert_eq!(result, "unknown_call");
}

// Fails on the old code only by not compiling (no `wire`); it pins "unticked: nothing" (13
// S138, 01 S225): with the row unticked, or Tracing off, no API line.
#[test]
fn unticked_or_with_tracing_off_nothing_is_written() {
    let (api, tracer) = setup(false);
    api.dispatch("window.open", Some(&json!({"id": "tools.options"})));
    assert!(api_lines(&tracer).is_empty());
    tracer.set_row(Row::Api, true);
    tracer.set_enabled(false);
    api.dispatch("window.open", Some(&json!({"id": "tools.options"})));
    tracer.set_enabled(true);
    assert!(api_lines(&tracer).is_empty());
}

// Fails on the old code only by not compiling (no API row): the line's `ms` is the call's
// time to a tenth of a millisecond, as in `"ms": 41.2`.
#[test]
fn the_time_is_written_in_tenths_of_a_millisecond() {
    assert!((tenths_ms(Duration::from_micros(41_240)) - 41.2).abs() < 1e-9);
    assert!((tenths_ms(Duration::from_micros(41_260)) - 41.3).abs() < 1e-9);
    assert!(tenths_ms(Duration::ZERO).abs() < 1e-9);
}

/// A clock that counts `monotonic` reads over the real clock.
struct CountingClock(std::sync::atomic::AtomicUsize);

impl Clock for CountingClock {
    fn now(&self) -> std::time::SystemTime {
        SystemClock.now()
    }
    fn monotonic(&self) -> Duration {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        SystemClock.monotonic()
    }
    fn sleep(&self, duration: Duration) {
        SystemClock.sleep(duration);
    }
    fn wait_timeout(&self, event: &gremlin_core::sync::Event, duration: Duration) -> bool {
        SystemClock.wait_timeout(event, duration)
    }
    fn call_after(
        &self,
        name: &str,
        delay: Duration,
        f: gremlin_core::clock::TimerFn,
    ) -> gremlin_core::threads::TimerHandle {
        SystemClock.call_after(name, delay, f)
    }
}

// Fails on the old code (13 S138 "Unticked, one check per call"): the row's observer was told
// of every call, so each call read the clock twice even with the row unticked.
#[test]
fn an_unticked_row_costs_a_call_no_clock_reads() {
    let reads_with = |ticked: bool| {
        let clock = Arc::new(CountingClock(std::sync::atomic::AtomicUsize::new(0)));
        let api = ControlApi::new(clock.clone(), || true, "test");
        api.register(
            "window.open",
            CallSpec::new("Opens a window.").arg("id", Arg::new(ArgType::Str)),
            Arc::new(|_| Ok(json!(null))),
        );
        let tracer = Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
        tracer.set_enabled(true);
        tracer.set_row(Row::Api, ticked);
        wire(&api, &tracer);
        let before = clock.0.load(std::sync::atomic::Ordering::SeqCst);
        api.dispatch("window.open", Some(&json!({"id": "a"})));
        clock.0.load(std::sync::atomic::Ordering::SeqCst) - before
    };
    assert_eq!(reads_with(false) + 2, reads_with(true));
}
