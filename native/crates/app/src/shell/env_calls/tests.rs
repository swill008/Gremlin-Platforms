// SPDX-License-Identifier: GPL-3.0-only

//! `env.changes` over a real start-records file in a temporary logs folder. Every test fails on
//! the old code: the call did not exist (`unknown_call`).

use std::sync::atomic::{AtomicU32, Ordering};

use gremlin_core::clock::{Clock, SystemClock};

use super::*;

/// A fresh logs folder, removed when dropped.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        Self(std::env::temp_dir().join(format!("gremlin-env-calls-{}-{n}", std::process::id())))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn api_over(dir: &Dir) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register(&api, dir.0.clone());
    api
}

fn start(dir: &Dir, time: &str, driver: &str, admin: bool) {
    let environment = json!({
        "administrator": admin,
        "graphics": [{"name": "NVIDIA", "driver_version": driver}],
    });
    start_records::append_start(&dir.0, time, &environment, &SystemClock).unwrap();
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

#[test]
fn the_call_is_registered_and_only_reads() {
    let blank = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    assert_eq!(code(&blank.dispatch("env.changes", None)), "unknown_call");
    let dir = Dir::new();
    let api = api_over(&dir);
    assert!(api.has_call("env.changes"));
    assert!(api.is_read("env.changes"));
}

#[test]
fn two_starts_with_a_changed_driver_name_that_field_by_default() {
    let dir = Dir::new();
    start(&dir, "2026-12-20T10:00:00Z", "32.0.1", false);
    start(&dir, "2026-12-21T10:00:00Z", "32.0.2", false);
    let got = api_over(&dir).dispatch("env.changes", None);
    let result = &got["result"];
    assert_eq!(got["ok"], json!(true), "{got}");
    assert_eq!(result["a"], json!("2026-12-20T10:00:00Z"));
    assert_eq!(result["b"], json!("2026-12-21T10:00:00Z"));
    assert_eq!(
        result["differences"],
        json!([{
            "path": "environment.graphics.0.driver_version",
            "a": "32.0.1",
            "b": "32.0.2",
        }])
    );
    assert_eq!(result["same"], json!(2));
}

#[test]
fn a_and_b_count_back_from_the_newest() {
    let dir = Dir::new();
    start(&dir, "t0", "1", false);
    start(&dir, "t1", "1", true);
    start(&dir, "t2", "1", true);
    let api = api_over(&dir);
    let newest_two = api.dispatch("env.changes", None);
    assert_eq!(newest_two["result"]["differences"], json!([]));
    let wide = api.dispatch("env.changes", Some(&json!({"a": 2, "b": 0})));
    assert_eq!(wide["result"]["a"], json!("t0"));
    assert_eq!(wide["result"]["b"], json!("t2"));
    assert_eq!(
        wide["result"]["differences"][0]["path"],
        json!("environment.administrator")
    );
}

#[test]
fn fewer_than_two_starts_is_not_ready_and_a_start_out_of_range_is_not_found() {
    let dir = Dir::new();
    let api = api_over(&dir);
    assert_eq!(code(&api.dispatch("env.changes", None)), "not_ready");
    start(&dir, "t0", "1", false);
    assert_eq!(code(&api.dispatch("env.changes", None)), "not_ready");
    start(&dir, "t1", "1", false);
    let got = api.dispatch("env.changes", Some(&json!({"a": 5})));
    assert_eq!(code(&got), "not_found");
    assert!(got["error"].to_string().contains("2 starts"), "{got}");
}
