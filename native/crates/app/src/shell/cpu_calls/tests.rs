// SPDX-License-Identifier: GPL-3.0-only

//! `perf.cpu` (13 S145). Each test fails on the old code: the call did not exist (the file is new).

use super::*;
use gremlin_core::clock::SystemClock;
use gremlin_core::control::ControlApi;

fn os(os_id: u32, name: &str, cpu_s: f64) -> OsThread {
    OsThread {
        os_id,
        name: Some(name.to_owned()),
        cpu_s,
    }
}

fn args(seconds: f64) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("seconds".into(), json!(seconds));
    map
}

#[test]
fn the_busiest_thread_comes_first_with_its_share() {
    let first = [os(1, "idle", 5.0), os(2, "busy", 5.0)];
    let last = [os(1, "idle", 5.01), os(2, "busy", 5.5), os(3, "new", 0.1)];
    let rows = rows(&first, &last, 1.0);
    assert_eq!(rows[0]["name"], json!("busy"));
    assert_eq!(rows[0]["share_percent"], json!(50.0));
    assert_eq!(rows[0]["cpu_s"], json!(0.5));
    assert_eq!(
        rows[1]["name"],
        json!("new"),
        "a new thread counts from zero"
    );
    assert_eq!(rows[2]["name"], json!("idle"));
}

#[test]
fn the_program_s_prefix_is_left_off_a_name() {
    let rows = rows(&[], &[os(1, &format!("{PREFIX}Input thread"), 0.0)], 1.0);
    assert_eq!(rows[0]["name"], json!("Input thread"));
}

#[test]
fn a_real_busy_thread_is_listed_with_a_share() {
    let busy = AtomicBool::new(false);
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let spinner = std::thread::Builder::new()
        .name("perf-cpu-test-busy".to_owned())
        .spawn(move || {
            let mut x = 0u64;
            while !flag.load(Ordering::Relaxed) {
                x = x.wrapping_add(std::hint::black_box(1));
            }
            std::hint::black_box(x);
        })
        .unwrap();
    let answer = perf_cpu(&busy, &SystemClock, &process_threads, &args(0.5)).unwrap();
    stop.store(true, Ordering::Relaxed);
    spinner.join().unwrap();
    assert_eq!(answer["seconds"], json!(0.5));
    // Another busy test in the same process may outrank it, so it is looked up by name,
    // not taken as first (FT-THREADS-2).
    let mine = answer["threads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == json!("perf-cpu-test-busy"))
        .expect("the busy thread is listed");
    assert!(mine["share_percent"].as_f64().unwrap() > 5.0);
    assert!(!busy.load(Ordering::SeqCst), "the flag is let go after");
}

#[test]
fn it_waits_for_the_time_asked() {
    let busy = AtomicBool::new(false);
    let began = SystemClock.monotonic();
    perf_cpu(&busy, &SystemClock, &Vec::new, &args(0.3)).unwrap();
    assert!(SystemClock.monotonic() - began >= Duration::from_millis(290));
}

#[test]
fn a_second_call_while_one_runs_is_busy() {
    let busy = AtomicBool::new(true);
    let error = perf_cpu(&busy, &SystemClock, &Vec::new, &args(0.1)).unwrap_err();
    assert_eq!(error.code, Code::Busy);
    assert!(
        busy.load(Ordering::SeqCst),
        "the first call's flag is not touched"
    );
}

#[test]
fn seconds_outside_the_range_are_refused() {
    let busy = AtomicBool::new(false);
    for bad in [0.0, 0.05, 61.0] {
        let error = perf_cpu(&busy, &SystemClock, &Vec::new, &args(bad)).unwrap_err();
        assert_eq!(error.code, Code::BadArgs, "{bad}");
    }
    assert_eq!(
        perf_cpu(&busy, &SystemClock, &Vec::new, &Map::new())
            .unwrap_err()
            .code,
        Code::BadArgs
    );
}

#[test]
fn the_call_is_registered_as_a_waiting_read_and_answers() {
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register(&api);
    assert!(api.has_call("perf.cpu"));
    assert!(api.is_waiting_call("perf.cpu"));
    let answer = api.dispatch("perf.cpu", Some(&json!({"seconds": 0.1})));
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert!(!answer["result"]["threads"].as_array().unwrap().is_empty());
    let bad = api.dispatch("perf.cpu", Some(&json!({"seconds": 600})));
    assert_eq!(bad["ok"], json!(false));
    assert_eq!(bad["code"], json!("bad_args"));
}
