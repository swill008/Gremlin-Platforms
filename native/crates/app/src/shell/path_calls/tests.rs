// SPDX-License-Identifier: GPL-3.0-only

//! `binding.explain` through the control API (13 S147).

use std::sync::{Arc, Mutex};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::control::{CallError, Code, ControlApi};
use gremlin_core::wiring::{
    BindingId, BindingReason, ClaimStep, PathRecord, PathStep, Reason, TakenConnection,
};
use serde_json::json;

use super::{register, Explain};

fn record() -> PathRecord {
    PathRecord {
        device: "22222222-2222-4222-8222-222222222222".into(),
        device_name: "Test Stick".into(),
        control: "button 1".into(),
        raw: 1.0,
        claim: ClaimStep::Free,
        mode: "Other".into(),
        bindings: vec![BindingReason {
            binding: BindingId {
                device: "22222222-2222-4222-8222-222222222222".into(),
                control: "button 1".into(),
                mode: "Default".into(),
                n: 1,
            },
            ran: false,
            why: Reason::AnotherMode {
                mode: "Default".into(),
            },
        }],
        steps: vec![PathStep {
            binding: 1,
            box_id: "1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112".into(),
            kind: "condition".into(),
            name: "Condition".into(),
            came_in_on: None,
            took: vec![TakenConnection {
                connection: "0b7e".into(),
                point: "true".into(),
            }],
            stop: None,
            value_in: None,
            value_out: None,
            runs: 1,
            us: 0,
        }],
        round: None,
        actions: vec!["Condition".into()],
        outputs: Vec::new(),
        steps_us: Vec::new(),
    }
}

/// The call answers the Run's record as JSON, with the reasons tagged by kind and each box with
/// its connections (13 S147), and passes the arguments on as given; the Run's errors keep their
/// codes; it is a read. Fails on the old code: the record had no `steps` (no box, connection or
/// point).
#[test]
fn binding_explain_answers_the_runs_record_and_its_errors() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asked);
    let explain: Explain = Arc::new(move |device, control, value| {
        seen.lock()
            .unwrap()
            .push((device.to_owned(), control.to_owned(), value));
        match device {
            "none" => Err(CallError::new("No profile is running.", Code::NotReady)),
            "gone" => Err(CallError::new("No device 'gone'.", Code::NotFound)),
            _ => Ok(record()),
        }
    });
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    assert_eq!(
        api.dispatch(
            "binding.explain",
            Some(&json!({"device": "Test Stick", "control": "button 1"}))
        )["code"],
        json!("unknown_call")
    );
    register(&api, explain);
    let answer = api.dispatch(
        "binding.explain",
        Some(&json!({"device": "Test Stick", "control": "button 1", "value": 0.0})),
    );
    assert_eq!(answer["ok"], json!(true), "{answer}");
    let result = &answer["result"];
    assert_eq!(result["control"], json!("button 1"));
    assert_eq!(result["claim"], json!({"kind": "free"}));
    assert_eq!(
        result["bindings"][0]["why"],
        json!({"kind": "another_mode", "mode": "Default"})
    );
    assert_eq!(result["bindings"][0]["ran"], json!(false));
    // 13 S147: each box with the connection it came in on and the ones it took.
    let step = &result["steps"][0];
    assert_eq!(
        step["box_id"],
        json!("1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112")
    );
    assert_eq!(step["name"], json!("Condition"));
    assert_eq!(step["came_in_on"], json!(null));
    assert_eq!(
        step["took"],
        json!([{"connection": "0b7e", "point": "true"}])
    );
    assert_eq!(step["stop"], json!(null));
    assert_eq!(result["round"], json!(null));
    assert_eq!(
        asked.lock().unwrap()[0],
        ("Test Stick".to_owned(), "button 1".to_owned(), Some(0.0))
    );
    let not_ready = api.dispatch(
        "binding.explain",
        Some(&json!({"device": "none", "control": "button 1"})),
    );
    assert_eq!(not_ready["code"], json!("not_ready"), "{not_ready}");
    let not_found = api.dispatch(
        "binding.explain",
        Some(&json!({"device": "gone", "control": "button 1"})),
    );
    assert_eq!(not_found["code"], json!("not_found"), "{not_found}");
    let missing = api.dispatch("binding.explain", Some(&json!({"device": "Test Stick"})));
    assert_eq!(missing["code"], json!("bad_args"), "{missing}");
    assert!(api
        .dispatch("help", None)
        .to_string()
        .contains("binding.explain"));
}
