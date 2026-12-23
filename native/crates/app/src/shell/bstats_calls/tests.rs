// SPDX-License-Identifier: GPL-3.0-only

//! `bindings.stats` (13 S149; 06 S197). Every case fails on the old code: the call was not
//! registered (`unknown_call`).

use std::sync::Mutex;

use gremlin_core::clock::VirtualClock;
use gremlin_core::wiring::observe::{EventSeen, RunObserver};

use super::*;

const STICK: &str = "{11111111-2222-3333-4444-555555555555}";

fn binding(control: &str) -> BindingId {
    BindingId {
        device: STICK.into(),
        control: control.into(),
        mode: "Default".into(),
        n: 0,
    }
}

fn press() -> EventSeen {
    EventSeen {
        t_ms: 0,
        device: STICK.into(),
        device_name: "Stick".into(),
        kind: "button".into(),
        index: 1,
        value: 1.0,
        keyboard: false,
    }
}

struct Rig {
    api: Arc<ControlApi>,
    stats: Arc<BindingStats>,
    clock: VirtualClock,
    /// What the profile lists; none: no profile is running.
    profile: Arc<Mutex<Option<Vec<BindingId>>>>,
}

fn rig() -> Rig {
    let clock = VirtualClock::starting_now();
    let api = ControlApi::new(Arc::new(clock.clone()), || true, "test");
    let stats = BindingStats::new(Arc::new(clock.clone()));
    let profile = Arc::new(Mutex::new(Some(vec![
        binding("button 1"),
        binding("button 2"),
        binding("button 3"),
    ])));
    let listed = Arc::clone(&profile);
    register_with(
        &api,
        Arc::clone(&stats),
        Arc::new(move || listed.lock().unwrap().clone()),
    );
    Rig {
        api,
        stats,
        clock,
        profile,
    }
}

fn ask(rig: &Rig, args: Value) -> Value {
    rig.api.dispatch("bindings.stats", Some(&args))
}

#[test]
fn a_read_before_start_says_not_counting_and_lists_nothing() {
    let rig = rig();
    for args in [json!({}), json!({"read": true})] {
        let got = ask(&rig, args);
        let result = &got["result"];
        assert_eq!(result["counting"], false);
        assert!(result["note"].as_str().unwrap().contains("not counting"));
        assert_eq!(result["since"], Value::Null);
        assert_eq!(result["bindings"], json!([]));
        assert_eq!(result["never_ran"], json!([]));
        assert_eq!(result["devices"], json!([]));
    }
}

#[test]
fn after_start_three_presses_count_three_and_the_others_never_ran() {
    let rig = rig();
    let got = ask(&rig, json!({"start": true}));
    assert_eq!(got["result"]["counting"], true);
    assert_eq!(got["result"]["note"], Value::Null);
    assert_eq!(got["result"]["ends_at"].as_str().unwrap().len(), 20);
    for _ in 0..3 {
        rig.stats.event(&press());
        rig.stats.binding_ran(&binding("button 1"));
    }
    rig.stats.dropped(STICK, "paused");
    let result = ask(&rig, json!({"read": true}))["result"].clone();
    assert_eq!(result["bindings"].as_array().unwrap().len(), 1);
    assert_eq!(result["bindings"][0]["runs"], 3);
    assert_eq!(
        result["bindings"][0]["binding"],
        json!({"device": STICK, "control": "button 1", "mode": "Default", "n": 0})
    );
    assert_eq!(
        result["bindings"][0]["last_run"].as_str().unwrap().len(),
        20
    );
    assert_eq!(
        result["never_ran"],
        json!([
            {"device": STICK, "control": "button 2", "mode": "Default", "n": 0},
            {"device": STICK, "control": "button 3", "mode": "Default", "n": 0},
        ])
    );
    assert_eq!(
        result["devices"],
        json!([{"device": STICK, "heard": 3, "dropped": 1}])
    );
    ask(&rig, json!({"stop": true}));
}

#[test]
fn stop_ends_the_count_and_the_numbers_stay() {
    let rig = rig();
    ask(&rig, json!({"start": true}));
    rig.stats.binding_ran(&binding("button 2"));
    let got = ask(&rig, json!({"stop": true}));
    assert_eq!(got["result"]["counting"], false);
    assert!(got["result"]["note"]
        .as_str()
        .unwrap()
        .contains("not counting"));
    rig.stats.binding_ran(&binding("button 2"));
    let result = ask(&rig, json!({}))["result"].clone();
    assert_eq!(result["bindings"][0]["runs"], 1);
    // Stopping when nothing counts is not an error.
    assert_eq!(ask(&rig, json!({"stop": true}))["ok"], true);
}

#[test]
fn the_count_ends_after_an_hour() {
    let rig = rig();
    ask(&rig, json!({"start": true}));
    rig.clock.step(gremlin_core::wiring::binding_stats::LIMIT);
    let result = ask(&rig, json!({}))["result"].clone();
    assert_eq!(result["counting"], false);
    assert!(result["note"].as_str().unwrap().contains("1 h"));
}

#[test]
fn start_without_a_profile_is_not_ready_and_a_second_start_is_busy() {
    let rig = rig();
    *rig.profile.lock().unwrap() = None;
    let got = ask(&rig, json!({"start": true}));
    assert_eq!(got["code"], "not_ready");
    *rig.profile.lock().unwrap() = Some(vec![binding("button 1")]);
    assert_eq!(ask(&rig, json!({"start": true}))["ok"], true);
    assert_eq!(ask(&rig, json!({"start": true}))["code"], "busy");
    ask(&rig, json!({"stop": true}));
}

#[test]
fn more_than_one_flag_is_bad_args() {
    let rig = rig();
    let got = ask(&rig, json!({"start": true, "stop": true}));
    assert_eq!(got["code"], "bad_args");
    assert!(!rig.stats.is_counting());
}
