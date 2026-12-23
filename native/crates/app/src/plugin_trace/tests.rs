// SPDX-License-Identifier: GPL-3.0-only

//! The Plugin activity row's lines (15 S55): what each hook writes while the row is selected and
//! that it writes nothing cleared. Every test uses its own [`Tracer`]. None of them compiles on
//! today's code: `Row`, `Tracer::row_on` and `plugin_trace` do not exist there.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::SystemClock;
use gremlin_core::plugins::Request;
use gremlin_core::trace::{Line, Row, Tracer};
use serde_json::json;

use super::*;
use crate::plugin_host::worker::{coalesce, MAX_PUSHES};

fn tracer(ticked: bool) -> Tracer {
    let tracer = Tracer::new(Arc::new(SystemClock), None);
    tracer.set_enabled(true);
    tracer.set_row(Row::PluginActivity, ticked);
    tracer
}

fn plugin_lines(tracer: &Tracer) -> Vec<Line> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == "PLUGIN")
        .collect()
}

fn a_call<'a>(method: &'a str, ok: bool, error: &'a str) -> Step<'a> {
    Step {
        kind: "call",
        method,
        detail: "",
        took: Duration::from_micros(2100),
        ok,
        code: if ok { "" } else { "failed" },
        error,
    }
}

/// S55: a call to a plugin writes one PLUGIN line naming the plugin, the call and its time.
/// Fails on the old code: no PLUGIN line existed.
#[test]
fn a_call_writes_a_plugin_line_naming_the_plugin() {
    let tracer = tracer(true);
    step(&tracer, "Elite plugin", &a_call("state", true, ""));
    let lines = plugin_lines(&tracer);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].control, "Elite plugin");
    assert_eq!(lines[0].detail, "call state · 2.1 ms · ok");
    assert!(!lines[0].warning);
}

/// S55: an event given to a plugin writes one PLUGIN line naming the event's kind.
/// Fails on the old code: no PLUGIN line existed.
#[test]
fn an_event_writes_a_plugin_line_naming_its_kind() {
    let tracer = tracer(true);
    let event = Step {
        kind: "push",
        method: "event",
        detail: "device_changed",
        took: Duration::from_micros(400),
        ok: true,
        code: "",
        error: "",
    };
    step(&tracer, "Elite plugin", &event);
    let lines = plugin_lines(&tracer);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].detail, "event device_changed · 0.4 ms");
}

/// S55: cleared, nothing is written (the row off, and tracing off with the row selected).
/// Fails on the old code: there was no row to leave cleared.
#[test]
fn unticked_writes_nothing() {
    let off = tracer(false);
    step(&off, "p", &a_call("state", false, "bad"));
    script(
        &off,
        "s.py",
        "periodic",
        Duration::from_millis(1),
        Some("x"),
    );
    dropped(&off, "p", || panic!("built while cleared"), "why");
    assert!(plugin_lines(&off).is_empty());
    assert!(!off.row_on(Row::PluginActivity));

    let tracing_off = tracer(true);
    tracing_off.set_enabled(false);
    step(&tracing_off, "p", &a_call("state", true, ""));
    assert!(plugin_lines(&tracing_off).is_empty());
}

/// S55: an error is a warning line, followed by one line with the plugin's text, cut to one line.
/// Fails on the old code: no PLUGIN line existed.
#[test]
fn an_error_writes_warning_lines_with_the_text_on_one_line() {
    let tracer = tracer(true);
    let long = format!("first\nsecond {}", "x".repeat(400));
    step(&tracer, "p", &a_call("state", false, &long));
    let lines = plugin_lines(&tracer);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].detail, "call state · 2.1 ms · failed");
    assert!(lines[0].warning && lines[1].warning);
    assert!(lines[1].detail.starts_with("error: first second x"));
    assert!(!lines[1].detail.contains('\n'));
    assert!(lines[1].detail.ends_with("..."));
}

/// S55: a script's event writes a line named by the script; its exception names the script.
/// Fails on the old code: no PLUGIN line existed.
#[test]
fn a_script_event_and_its_exception_name_the_script() {
    let tracer = tracer(true);
    script(
        &tracer,
        "fire.py",
        "event JoystickButton 3",
        Duration::from_micros(400),
        None,
    );
    script(
        &tracer,
        "fire.py",
        "periodic",
        Duration::from_millis(2),
        Some("NameError: x (fire.py line 12)"),
    );
    let lines = plugin_lines(&tracer);
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|l| l.control == "fire.py"));
    assert_eq!(lines[0].detail, "event JoystickButton 3 · 0.4 ms");
    assert_eq!(lines[1].detail, "periodic · 2.0 ms · failed");
    assert_eq!(
        lines[2].detail,
        "error: NameError: x (fire.py line 12) (fire.py)"
    );
    assert!(lines[1].warning && lines[2].warning && !lines[0].warning);
}

/// S55: events dropped write a warning line naming the plugin and what was lost.
/// Fails on the old code: no PLUGIN line existed.
#[test]
fn a_dropped_event_writes_a_warning_line() {
    let tracer = tracer(true);
    dropped(
        &tracer,
        "Elite plugin",
        || "event devices".to_owned(),
        "too many waiting",
    );
    let lines = plugin_lines(&tracer);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].control, "Elite plugin");
    assert_eq!(lines[0].detail, "dropped event devices: too many waiting");
    assert!(lines[0].warning);
}

/// S55: the queue says which calls it dropped: an event a newer one replaced, and the oldest
/// ones past the cap; merged and repeated calls lose nothing. Fails on the old code: `coalesce`
/// returned nothing, so no drop could be written.
#[test]
fn the_queue_reports_what_it_dropped() {
    let mut queue: VecDeque<Request> = VecDeque::new();
    let r = |m: &str, a: serde_json::Value| Request::new(0, m, a);
    assert!(coalesce(&mut queue, r("tick", json!({}))).is_empty());
    assert!(coalesce(&mut queue, r("tick", json!({}))).is_empty());
    assert!(coalesce(&mut queue, r("files_changed", json!({"paths": ["a"]}))).is_empty());
    assert!(coalesce(&mut queue, r("files_changed", json!({"paths": ["b"]}))).is_empty());
    assert!(coalesce(&mut queue, r("event", json!({"kind": "profile"}))).is_empty());
    let lost = coalesce(&mut queue, r("event", json!({"kind": "profile"})));
    assert_eq!(lost.len(), 1);
    assert_eq!(request_name(&lost[0].0), "event profile");
    assert_eq!(lost[0].1, "a newer one replaced it");

    let mut lost = Vec::new();
    for n in 0..(MAX_PUSHES + 3) {
        lost.extend(coalesce(&mut queue, r(&format!("other_{n}"), json!({}))));
    }
    assert!(lost.iter().all(|(_, why)| *why == "too many waiting"));
    assert!(!lost.is_empty());
}
