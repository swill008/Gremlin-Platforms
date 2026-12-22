// SPDX-License-Identifier: GPL-3.0-only

//! `perf.frames` over a real tracer and counts on a virtual clock. Every test fails on the old
//! code: the call did not exist (`unknown_call`).

use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::trace::{Row, Tracer};
use serde_json::json;

use super::*;

struct Rig {
    api: Arc<ControlApi>,
    clock: VirtualClock,
    tracer: Tracer,
    frames: Frames,
}

fn rig() -> Rig {
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_766_000_000),
        Duration::from_secs(100),
    );
    let tracer = Tracer::new(Arc::new(clock.clone()), None);
    let frames = Frames::new(tracer.clone());
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register_with(&api, frames.clone());
    Rig {
        api,
        clock,
        tracer,
        frames,
    }
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

#[test]
fn perf_frames_is_registered_and_only_reads() {
    let blank = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    let answer = blank.dispatch("perf.frames", None);
    assert_eq!(answer["code"], json!("unknown_call"), "{answer}");
    let r = rig();
    assert!(r.api.has_call("perf.frames"));
    assert!(r.api.is_read("perf.frames"));
    assert!(r
        .api
        .dispatch("help", None)
        .to_string()
        .contains("perf.frames"));
}

#[test]
fn unticked_it_answers_measuring_false() {
    let r = rig();
    r.tracer.set_enabled(true);
    r.frames.frame("Main window", 5.0);
    let answer = r.api.dispatch("perf.frames", None);
    let read = result(&answer);
    assert_eq!(read["measuring"], json!(false));
    assert_eq!(read["windows"], json!([]));
}

#[test]
fn ticked_it_answers_the_counts_after_a_number_for_one_window() {
    let r = rig();
    r.tracer.set_enabled(true);
    r.tracer.set_row(Row::Redraws, true);
    r.frames.page_event("Options", "Interface", true);
    for window in ["Main window", "Options"] {
        for _ in 0..20 {
            r.frames.frame(window, 7.5);
            r.clock.step(Duration::from_millis(50));
        }
    }
    let answer = r.api.dispatch("perf.frames", None);
    let all = result(&answer);
    assert_eq!(all["measuring"], json!(true));
    assert_eq!(all["next"], json!(2));
    assert_eq!(all["windows"][0]["window"], json!("Main window"));
    assert_eq!(all["windows"][0]["frames"], json!(20));
    assert_eq!(all["windows"][0]["seconds"][0]["frames"], json!(20));
    assert_eq!(all["windows"][1]["pages_built"], json!(1));
    let answer = r.api.dispatch(
        "perf.frames",
        Some(&json!({"window": "OPTIONS", "after": 1})),
    );
    let one = result(&answer);
    assert_eq!(one["windows"].as_array().map(Vec::len), Some(1));
    assert_eq!(one["windows"][0]["window"], json!("Options"));
    assert_eq!(one["windows"][0]["seconds"][0]["n"], json!(2));
    let answer = r.api.dispatch("perf.frames", Some(&json!({"after": 2})));
    let none = result(&answer);
    assert_eq!(none["windows"][0]["seconds"], json!([]), "nothing newer");
}
