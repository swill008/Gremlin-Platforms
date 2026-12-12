// SPDX-License-Identifier: GPL-3.0-only

//! The Companion check backend over OSC's file in memory. Expected values come from
//! `rust_install._OscCompanionBackend` over the real OSC file
//! (`test/golden_files/make_osc_companion_backend_expected.py`).

use std::sync::Mutex;

use gremlin_core::osc_files::OscError;
use gremlin_core::sync::lock;
use serde_json::json;

use super::*;
use crate::backends::osc_support::tracer;
use crate::backends::osc_test_files::Files;

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/osc_companion_backend_expected.json");

type Calls = Arc<Mutex<Vec<(i64, String)>>>;

fn backend(
    files: &Arc<Files>,
    is_open: bool,
    held: Option<(String, u32)>,
) -> (RustOscCompanionBackend, Calls, Tracer) {
    let calls: Calls = Arc::default();
    let seen = Arc::clone(&calls);
    let tracer = tracer();
    let be = RustOscCompanionBackend::new(
        files.clone(),
        Arc::new(move || is_open),
        Arc::new(move |port, host| {
            lock(&seen).push((port, host.to_owned()));
            held.clone()
        }),
        tracer.clone(),
    );
    (be, calls, tracer)
}

#[test]
fn the_check_and_its_trace_lines_are_the_python_backends_for_every_state_of_the_file() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).unwrap();
    assert_eq!(golden.len(), 200);
    for case in &golden {
        let name = case["name"].as_str().unwrap();
        let files = Files::from(&case["file"]);
        let held = case["held"].as_array().map(|h| {
            (
                h[0].as_str().unwrap().to_owned(),
                h[1].as_u64().unwrap() as u32,
            )
        });
        let (be, calls, tracer) = backend(&files, case["is_open"].as_bool().unwrap(), held);
        let lines = be.check();
        assert_eq!(Value::Array(lines.clone()), case["lines"], "{name}");
        let asked: Vec<Value> = lock(&calls).iter().map(|(p, h)| json!([p, h])).collect();
        assert_eq!(Value::Array(asked), case["holder_calls"], "{name}");

        // The Setup area on: every call the Python backend made reaches the trace.
        tracer.clear_view();
        be.trace_lines(&lines);
        let got: Vec<(String, bool)> = tracer
            .lines()
            .into_iter()
            .map(|l| (l.detail, l.warning))
            .collect();
        let want: Vec<(String, bool)> = case["trace"]["on"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t[0].as_str().unwrap().to_owned(), t[1].as_bool().unwrap()))
            .collect();
        assert_eq!(got, want, "{name}");

        // The Setup area off: nothing.
        let (be, _, quiet) = backend(&files, true, None);
        quiet.set_osc_all(false);
        quiet.clear_view();
        be.trace_lines(&lines);
        assert!(quiet.lines().is_empty(), "{name}");
        assert!(
            case["trace"]["off"].as_array().unwrap().is_empty(),
            "{name}"
        );
    }
}

#[test]
fn an_unreadable_file_makes_no_lines_and_the_slot_logs_it() {
    let files = Files::from(&json!({}));
    *lock(&files.read_fails) = Some(OscError::Hook("no file".to_owned()));
    let (be, _, tracer) = backend(&files, true, None);
    tracer.clear_view();
    assert!(be.check().is_empty());
    // The model still traces what it got: no lines.
    be.trace_lines(&[]);
    let lines: Vec<String> = tracer.lines().into_iter().map(|l| l.detail).collect();
    assert_eq!(lines, ["Companion check: 0 to fix of 0"]);
}

#[test]
fn the_real_holder_knows_no_port_outside_the_range() {
    let holder = real_holder();
    assert!(holder(-1, "").is_none());
    assert!(holder(70_000, "").is_none());
}
