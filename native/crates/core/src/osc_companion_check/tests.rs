// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests: the lines and Trace calls Python's `osc_companion_check` gives
//! (`test/golden_files/make_osc_companion_check_expected.py`).

use std::cell::RefCell;
use std::sync::Arc;

use serde_json::Value;

use super::*;
use crate::clock::VirtualClock;

fn cases() -> Vec<Value> {
    let text = include_str!("testdata/cases.json");
    serde_json::from_str(text).expect("cases.json")
}

fn targets_of(case: &Value) -> Vec<Target> {
    case["targets"]
        .as_array()
        .expect("targets")
        .iter()
        .map(Target::from_value)
        .collect()
}

#[test]
fn lines_and_holder_calls_equal_python() {
    let all = cases();
    assert!(all.len() > 300);
    for case in &all {
        let name = case["name"].as_str().unwrap();
        let held = case["held"].as_array().map(|h| {
            (
                h[0].as_str().unwrap().to_owned(),
                u32::try_from(h[1].as_u64().unwrap()).unwrap(),
            )
        });
        let asked: RefCell<Vec<(i64, String)>> = RefCell::new(Vec::new());
        let is_open = case["is_open"].as_bool().unwrap();
        let lines = check(
            &Server::from_value(&case["server"]),
            &targets_of(case),
            usize::try_from(case["feedback_rows"].as_u64().unwrap()).unwrap(),
            &|| is_open,
            &|port, host| {
                asked.borrow_mut().push((port, host.to_owned()));
                held.clone()
            },
        );
        let got: Vec<Value> = lines.iter().map(Line::to_value).collect();
        assert_eq!(Value::Array(got), case["lines"], "lines of {name}");
        // `holder` is asked only when the port is not open, once.
        let want_asks: Vec<(i64, String)> = case["holder_calls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c[0].as_i64().unwrap(), c[1].as_str().unwrap().to_owned()))
            .collect();
        assert_eq!(*asked.borrow(), want_asks, "holder calls of {name}");
    }
}

#[test]
fn trace_calls_equal_python() {
    for case in &cases() {
        let name = case["name"].as_str().unwrap();
        let lines: Vec<Line> = case["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| Line::from_value(v).expect("line"))
            .collect();
        let got: Vec<Value> = trace_calls(&lines)
            .iter()
            .map(|c| {
                serde_json::json!({
                    "area": "setup", "text": c.text, "warning": c.warning, "key": c.key,
                })
            })
            .collect();
        assert_eq!(Value::Array(got), case["trace"], "trace of {name}");
    }
}

#[test]
fn trace_lines_reach_the_setup_area_only_when_it_is_on() {
    let lines = vec![
        Line::new("OSC is on.", true, "", false),
        Line::new("Port 1 is in use by x (PID 2).", false, "Close it.", false),
        Line::new("Target a's port is 5, not 12321.", true, "Match it.", true),
    ];
    let clock = Arc::new(VirtualClock::starting_now());
    let tracer = Tracer::new(clock, None);
    tracer.set_enabled(true);
    let before = tracer.lines().len();
    trace_lines(&tracer, &lines);
    assert_eq!(
        tracer.lines().len(),
        before,
        "Setup area is off: nothing traced"
    );

    tracer.set_osc(OscArea::Setup, true);
    let before = tracer.lines().len();
    trace_lines(&tracer, &lines);
    let got: Vec<(String, String, bool)> = tracer
        .lines()
        .into_iter()
        .skip(before)
        .map(|l| (l.control, l.detail, l.warning))
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "OSC Setup and files".into(),
                "Companion check: 1 to fix of 3".into(),
                false
            ),
            (
                "OSC Setup and files".into(),
                "Companion check OK: OSC is on.".into(),
                false
            ),
            (
                "OSC Setup and files".into(),
                "Companion check to fix: Port 1 is in use by x (PID 2). Close it.".into(),
                true
            ),
            (
                "OSC Setup and files".into(),
                "Companion check worth a look: Target a's port is 5, not 12321. Match it.".into(),
                false
            ),
        ]
    );
}

#[test]
fn a_fault_repeated_many_times_is_capped_with_the_note() {
    // Python's per-key repeat cap applies to the check's warning lines (same text, key).
    let lines = vec![Line::new("OSC is off.", false, "", false)];
    let clock = Arc::new(VirtualClock::starting_now());
    let tracer = Tracer::new(clock, None);
    tracer.set_enabled(true);
    tracer.set_osc(OscArea::Setup, true);
    for _ in 0..30 {
        trace_lines(&tracer, &lines);
    }
    let faults = tracer
        .lines()
        .iter()
        .filter(|l| l.detail.starts_with("Companion check to fix"))
        .count();
    assert_eq!(faults, 11);
}
