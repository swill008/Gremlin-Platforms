// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `gremlin/threads.py` (J3 checklist item 3). Golden:
//! `test/golden_files/parity2_expected.json` (saved answers, kept by hand, which starts real
//! the old program threads through `gremlin.threads` and records `running()` and `shutdown()`).
//!
//! Not covered (needs the Qt event loop or is old-program-only): `QtTimer`, `main_timer`,
//! `main_call`, `assert_main`, `Tracked`/`track`, the "Could not ask X to stop" log line
//! (the Rust text is the same; no log capture here).

use std::sync::Arc;
use std::time::Duration;

use super::*;

const LONG: Duration = Duration::from_secs(5);

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity2_expected.json"
    );
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("parity2_expected.json"))
            .expect("valid JSON");
    all["threads"].clone()
}

fn strings(v: &serde_json::Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_name_prefix_is_python_s() {
    assert_eq!(PREFIX, golden()["prefix"].as_str().unwrap());
}

/// Each scenario starts the same threads as the old program did: `running()` lists the live ones
/// sorted by name, and `shutdown()` returns the ones that did not stop (a stop request that
/// does nothing or fails leaves its thread, a thread with no stop request is only waited
/// for, one that ended by itself is not listed).
#[test]
fn running_and_shutdown_match_python_for_every_scenario() {
    for sc in golden()["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let reg: &'static Registry = Box::leak(Box::new(Registry::new()));
        let release = Arc::new(Event::new());
        let mut handles = Vec::new();
        for spec in sc["threads"].as_array().unwrap() {
            let thread_name = spec[0].as_str().unwrap();
            let own = Arc::new(Event::new());
            let handle = match spec[1].as_str().unwrap() {
                "stops" => {
                    let o = Arc::clone(&own);
                    reg.start(
                        thread_name,
                        move || {
                            o.wait_timeout(LONG);
                        },
                        Some(stop_on(&own)),
                    )
                }
                kind @ ("stubborn" | "stop_noop" | "stop_raises") => {
                    let r = Arc::clone(&release);
                    let stop: Option<StopFn> = match kind {
                        "stop_noop" => Some(Box::new(|| {})),
                        "stop_raises" => Some(Box::new(|| panic!("stop request failed"))),
                        _ => None,
                    };
                    reg.start(
                        thread_name,
                        move || {
                            r.wait_timeout(LONG);
                        },
                        stop,
                    )
                }
                "self_ending" => {
                    let h = reg.start(thread_name, || {}, None).unwrap();
                    assert!(h.wait(LONG), "{name}: {thread_name} should end by itself");
                    Ok(h)
                }
                other => panic!("unknown kind {other}"),
            }
            .unwrap();
            handles.push(handle);
        }
        assert_eq!(
            reg.running(),
            strings(&sc["running_before"]),
            "{name}: running() before shutdown"
        );
        let left = reg.shutdown(Duration::from_secs_f64(sc["timeout"].as_f64().unwrap()));
        assert_eq!(left, strings(&sc["left"]), "{name}: left after shutdown");
        release.set();
        for h in &handles {
            assert!(h.wait(LONG), "{name}: {} never ended", h.name());
        }
        assert!(
            reg.running().is_empty(),
            "{name}: list not empty at the end"
        );
    }
}

/// The time limit shows as `{timeout:.0f}` in the old program's "Still running after N s: ..." line;
/// Rust's `{:.0}` of the same number (half to even: 0.5 -> 0, 2.5 -> 2, 1.5 -> 2, 3.5 -> 4).
#[test]
fn the_still_running_line_rounds_the_time_limit_like_python() {
    for row in golden()["still_running"].as_array().unwrap() {
        let limit = Duration::from_secs_f64(row["timeout"].as_f64().unwrap());
        let text = format!(
            "Still running after {:.0} s: {}",
            limit.as_secs_f64(),
            ["a", "b"].join(", ")
        );
        assert_eq!(text, row["text"].as_str().unwrap(), "limit {limit:?}");
    }
}
