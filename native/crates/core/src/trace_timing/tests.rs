// SPDX-License-Identifier: GPL-3.0-only

//! Timing probes. The text goldens are what the old program's `gremlin/trace_timing.py` makes from
//! the same samples (run once under a temp profile folder, hooks off).

use super::*;
use crate::clock::VirtualClock;
use crate::event::{InputId, InputType, InputValue};
use crate::trace::{Tracer, TIMING};
use std::time::UNIX_EPOCH;
use time::UtcOffset;

fn tracer() -> (Tracer, VirtualClock) {
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_millis(1_700_000_000_123),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock.clone()), None).with_offset(UtcOffset::UTC);
    (tracer, clock)
}

fn on() -> (Tracer, VirtualClock) {
    let (t, c) = tracer();
    t.set_timing(true);
    t.set_enabled(true);
    (t, c)
}

fn event(device: &str) -> Event {
    Event::new(
        InputType::JoystickButton,
        InputId::Index(1),
        device,
        InputValue::Button(true),
    )
}

fn timing_lines(t: &Tracer) -> Vec<(String, bool)> {
    t.lines()
        .into_iter()
        .filter(|l| l.point == TIMING)
        .map(|l| (l.detail, l.warning))
        .collect()
}

/// One event through the hops, as the pump, the wiring and the output module call them.
fn one_event(t: &Tracer, device: &str, queued_ms: u64) {
    let mut e = event(device);
    let t0 = counter();
    e.t_rx = Some(RxStamp(t0, t0 + 1_000_000));
    if queued_ms > 0 {
        e.t_rx = Some(RxStamp(
            t0.saturating_sub(queued_ms * 1_000_000),
            t0.saturating_sub(queued_ms * 1_000_000) + 1_000_000,
        ));
    }
    t.timing_dispatch(&e);
    t.timing_begin(&e);
    t.timing_output();
    t.timing_end();
}

// The old program: _num / percentile / median / summary text.
#[test]
fn the_summary_text_matches_python() {
    let text = summary_text(
        "DATE",
        1_234_567,
        2,
        &[
            (
                "driver to emit",
                vec![
                    0.05, 0.1, 0.2, 0.0123, 7.5, 12.3, 150.0, 1234.5, 99.95, 9.995,
                ],
            ),
            ("waited behind earlier events", vec![0.0; 5]),
            ("hand-over", vec![1.0, 2.0, 3.0, 4.0]),
            ("actions", vec![0.5, 100.0, 1_000_000.0, 55.55]),
        ],
    );
    assert_eq!(
        text,
        "DATE 10 s: 1,234,567 events (2 devices) · driver to emit median 8.75 ms p95 1,234 \
         p99 1,234 max 1,234 · waited behind earlier events median 0.00 ms p95 0.00 p99 0.00 \
         max 0.00 · hand-over median 2.50 ms p95 4.00 p99 4.00 max 4.00 · actions median \
         77.8 ms p95 1,000,000 p99 1,000,000 max 1,000,000"
    );
    let got: Vec<String> = [9.995, 99.95, 0.005, 2.675, 999.5, 1000.5, 1_234_567.4]
        .iter()
        .map(|v| num(*v))
        .collect();
    assert_eq!(
        got,
        [
            "9.99",
            "100.0",
            "0.01",
            "2.67",
            "1,000",
            "1,000",
            "1,234,567"
        ]
    );
}

// The old program: _end_stall text, with and without the Run phase.
#[test]
fn the_stall_line_matches_python() {
    let (t, _) = tracer();
    let first = UNIX_EPOCH + Duration::from_millis(1_767_323_045_067); // 03:04:05.067 UTC
    let full = Stall {
        max: 1234.4,
        held: 1500,
        first,
        why: Some("Run start".into()),
    };
    assert_eq!(
        stall_text(&t, &full),
        "queue wait 1,234 ms (events held: 1,500; first held at 03:04:05.067; \
         waited for Run start)"
    );
    let plain = Stall {
        max: 51.0,
        held: 3,
        first,
        why: None,
    };
    assert_eq!(
        stall_text(&t, &plain),
        "queue wait 51 ms (events held: 3; first held at 03:04:05.067)"
    );
}

// 01 S179 through the real hops: the 10 s timer on the clock writes one TIMING line with
// every hop; nothing per event.
#[test]
fn events_through_the_hops_give_one_summary_line_every_ten_seconds() {
    let (t, clock) = on();
    for _ in 0..3 {
        one_event(&t, "{11111111-1111-1111-1111-111111111111}", 0);
    }
    one_event(&t, "{22222222-2222-2222-2222-222222222222}", 0);
    assert!(timing_lines(&t).is_empty(), "no per-event lines");
    clock.step(Duration::from_secs(10));
    let lines = timing_lines(&t);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (text, warning) = &lines[0];
    assert!(!warning);
    assert!(
        text.contains(" 10 s: 4 events (2 devices) · driver to emit median"),
        "{text}"
    );
    for hop in HOPS {
        assert!(text.contains(&format!("{hop} median")), "{hop} in {text}");
    }
    // Nothing in the next interval: no line.
    clock.step(Duration::from_secs(10));
    assert_eq!(timing_lines(&t).len(), 1);
}

#[test]
fn a_long_queue_wait_is_one_stall_line_per_episode() {
    let (t, _) = on();
    one_event(&t, "{11111111-1111-1111-1111-111111111111}", 200);
    one_event(&t, "{11111111-1111-1111-1111-111111111111}", 300);
    assert!(timing_lines(&t).is_empty(), "the episode is still going");
    one_event(&t, "{11111111-1111-1111-1111-111111111111}", 0);
    let lines = timing_lines(&t);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].1, "a stall is a warning");
    let ms: u32 = lines[0].0["queue wait ".len()..]
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!((250..=400).contains(&ms), "{}", lines[0].0);
    assert!(
        lines[0].0.contains("(events held: 2; first held at "),
        "{}",
        lines[0].0
    );
}

#[test]
fn a_run_phase_is_named_in_the_stall_line() {
    let (t, _) = on();
    // A Run start that ended 90 ms ago; the event was queued during it (t1 inside) and
    // dispatched after.
    let base = counter() - 100_000_000;
    t.timing_data().phases.push(Phase {
        name: "Run start".into(),
        start: base,
        end: Some(base + 10_000_000),
    });
    let mut e = event("{11111111-1111-1111-1111-111111111111}");
    e.t_rx = Some(RxStamp(base, base + 5_000_000));
    t.timing_dispatch(&e);
    t.timing_begin(&e);
    t.timing_end();
    one_event(&t, "{11111111-1111-1111-1111-111111111111}", 0);
    let lines = timing_lines(&t);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].0.ends_with("; waited for Run start)"),
        "{}",
        lines[0].0
    );
}

// Tracing off writes the last summary first (on_closing); Timing unticked writes nothing.
#[test]
fn tracing_off_flushes_and_unticked_writes_nothing() {
    let (t, _) = on();
    one_event(&t, "{11111111-1111-1111-1111-111111111111}", 0);
    t.set_enabled(false);
    let lines = timing_lines(&t);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].0.contains("1 events (1 devices)"));

    let (t, clock) = tracer();
    t.set_enabled(true);
    one_event(&t, "{11111111-1111-1111-1111-111111111111}", 0);
    clock.step(Duration::from_secs(10));
    t.set_enabled(false);
    assert!(timing_lines(&t).is_empty());
}

#[test]
fn the_cpu_figure_follows_the_reading() {
    let (t, clock) = on();
    let readings = Arc::new(Mutex::new(vec![(0.0_f64, 0.0_f64), (0.5, 1.0)]));
    let r = readings.clone();
    t.set_timing_cpu(Some(Arc::new(move || {
        let mut v = lock(&r);
        let (thread_s, process_s) = if v.len() > 1 { v.remove(0) } else { v[0] };
        Some(CpuReading {
            which: "input",
            thread_s,
            process_s,
        })
    })));
    one_event(&t, "{11111111-1111-1111-1111-111111111111}", 0);
    clock.step(Duration::from_secs(10));
    let text = timing_lines(&t).remove(0).0;
    assert!(text.contains(" · CPU input "), "{text}");
    assert!(text.contains(" % · process "), "{text}");
}

#[test]
fn stamps_never_make_events_differ() {
    let mut a = event("{11111111-1111-1111-1111-111111111111}");
    let b = a.clone();
    a.t_rx = Some(RxStamp(1, 2));
    assert_eq!(a, b);
}
