// SPDX-License-Identifier: GPL-3.0-only

//! Bulk capture against what Python's `osc_bulk` did over the same messages
//! (`osc_tosc_bulk_expected.json`, written by `test/golden_files/make_osc_tosc_bulk_expected.py`):
//! the debounce, the skipped addresses, the inputs made, the notices, the Setup trace lines.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Map, Value};

use super::*;
use crate::clock::VirtualClock;
use crate::osc_device::testkit::{golden_tosc_bulk, model_fixture, take_logs, traced};
use crate::trace::{OscArea, Tracer};

fn map(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

/// A JSON message value as the manager hands it over (a JSON integer is an int, a number
/// with a point a float).
fn payload_of(items: &[Value]) -> Vec<osc::Value> {
    items
        .iter()
        .map(|v| match v {
            Value::Bool(true) => osc::Value::True,
            Value::Bool(false) => osc::Value::False,
            Value::String(s) => osc::Value::Str(s.clone()),
            Value::Number(n) if n.is_i64() => osc::Value::Int64(n.as_i64().unwrap()),
            other => osc::Value::Double(other.as_f64().unwrap()),
        })
        .collect()
}

#[test]
fn bulk_capture_gives_pythons_skips_inputs_notices_and_traces() {
    let golden = golden_tosc_bulk();
    let mut checked = 0;
    for (name, sc) in golden["bulk"].as_object().unwrap() {
        let fx = model_fixture();
        // Python's golden lists every trace call; the tracer's own rate limit (one line per
        // key a second) would drop some, so this tracer's clock is stepped well past it after
        // each message (the limit itself is the tracer's tests').
        let trace_clock = VirtualClock::starting_now();
        let tracer = Tracer::new(Arc::new(trace_clock.clone()), None);
        tracer.set_enabled(true);
        tracer.set_osc(OscArea::Setup, true);
        let device = OscDevice::new(
            fx.device.state.clone(),
            fx.device.files.clone(),
            fx.hub.clone(),
            tracer.clone(),
            fx.device.ports.clone(),
        );
        device.load_dict(&json!({"inputs": sc["input"]["rows"].clone()}), false);
        assert_eq!(device.last_edit(), (0, String::new()), "{name}");
        take_logs();
        fx.hub.take();
        traced(&tracer);
        let clock = VirtualClock::starting_now();
        let mut at = Duration::ZERO;
        let mut bulk: Option<BulkCapture> = None;
        for (n, step) in sc["ops"].as_array().unwrap().iter().enumerate() {
            let op = &step["op"];
            let case = format!("{name} #{n} {op}");
            let mut notices: Vec<Value> = Vec::new();
            let mut result = json!({});
            match op[0].as_str().unwrap() {
                "start" => {
                    let given = op[1].as_object();
                    let started = BulkCapture::start(given, op[2].as_str().unwrap());
                    // The model's `setCaptureSettings` is given the normalized map; the model
                    // answers `capture_settings()` with it (what the Add window then shows).
                    let capture = started.capture_settings().unwrap_or_default();
                    assert_eq!(
                        json!({"capture": capture, "listen_called": true}),
                        step["result"],
                        "{case}"
                    );
                    bulk = Some(started);
                }
                "learn" => {
                    let target = Duration::from_secs_f64(op[3].as_f64().unwrap());
                    clock.step(target - at);
                    at = target;
                    let address = op[1].as_str().unwrap();
                    let payload = payload_of(op[2].as_array().unwrap());
                    let outcome =
                        device.bulk_learned(bulk.as_mut().unwrap(), &clock, address, &payload);
                    if let BulkOutcome::Captured { shown, created } = outcome {
                        // `commandCaptured` is said before the input's own notices.
                        notices.push(json!(["commandCaptured", address, shown]));
                        match created {
                            Ok(done) => {
                                let mut own = fx.hub.take();
                                if let Some(uid) = done.select {
                                    own.push(json!(["inputAdded", uid]));
                                }
                                notices.extend(own);
                            }
                            Err(e) => result = json!({"error": e.to_string(), "value": e.value}),
                        }
                    }
                    assert_eq!(result, step["result"], "{case}");
                }
                other => panic!("unknown op {other}"),
            }
            let state = &step["state"];
            assert_eq!(device.to_dict()["inputs"], state["inputs"], "{case}");
            assert_eq!(device.dirty(), state["dirty"], "{case}");
            assert_eq!(
                json!(bulk.as_ref().unwrap().skipped()),
                step["skipped"],
                "{case}"
            );
            assert_eq!(Value::Array(notices), step["notices"], "{case}");
            let (serial, label) = device.last_edit();
            assert_eq!(json!([serial, label]), step["edit"], "{case}");
            assert_eq!(json!(take_logs()), step["logs"], "{case}");
            assert_eq!(Value::Array(traced(&tracer)), step["traces"], "{case}");
            trace_clock.step(Duration::from_secs(5));
            checked += 1;
        }
    }
    assert!(checked > 30, "{checked}");
}

#[test]
fn a_repeat_inside_the_debounce_is_judged_on_the_first_time_not_the_last() {
    // Python keeps the time of the message that was let through: a stream every 0.2 s lets
    // every second message through (0 s taken, 0.2 s repeat, 0.4 s taken).
    let fx = model_fixture();
    let clock = VirtualClock::starting_now();
    let mut bulk = BulkCapture::start(Some(&map(&json!({"mode": "button"}))), "");
    let payload = payload_of(&[json!(1)]);
    let mut seen = Vec::new();
    for _ in 0..4 {
        let outcome = fx.device.bulk_learned(&mut bulk, &clock, "/s", &payload);
        seen.push(matches!(outcome, BulkOutcome::Repeat));
        clock.step(Duration::from_millis(200));
    }
    // The first makes the input; the later ones are repeats or answered (never made again).
    assert_eq!(fx.device.rows().len(), 1);
    assert_eq!(seen, vec![false, true, false, true]);
    assert_eq!(bulk.skipped(), 1);
}

/// 46: Bulk capture makes inputs of the window's mode: an Axis window makes Axis inputs,
/// whatever the message's value.
#[test]
fn bulk_capture_in_axis_mode_makes_axis_inputs() {
    let fx = model_fixture();
    let clock = VirtualClock::starting_now();
    let mut bulk = BulkCapture::start(Some(&map(&json!({"mode": "axis"}))), "");
    for (address, value) in [("/by1/a", 0.5), ("/by1/b", 0.25)] {
        let payload = payload_of(&[json!(value)]);
        fx.device.bulk_learned(&mut bulk, &clock, address, &payload);
        clock.step(Duration::from_secs(1));
    }
    let rows = fx.device.rows();
    assert_eq!(rows.len(), 2);
    assert!(rows
        .iter()
        .all(|r| r.input_type == crate::event::InputType::JoystickAxis));
}
