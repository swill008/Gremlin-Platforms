// SPDX-License-Identifier: GPL-3.0-only

//! `threads.list` version 2 (13 S145) and its counters (01 S235): processor time and Windows id
//! per thread, timers, the input queue and the ended threads. Each test fails on the old code:
//! the row functions did not exist, and the answer had none of these fields.

use super::*;
use crate::shell::diag_calls::ports::InputBeat;
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::Event;
use gremlin_core::threads::{stop_on, EndReason, Registry, PREFIX};
use std::time::Duration;

const LONG: Duration = Duration::from_secs(5);

fn info(name: &str, timer: bool, os_id: Option<u32>) -> ThreadInfo {
    ThreadInfo {
        name: name.to_owned(),
        timer,
        alive: true,
        os_id,
    }
}

fn os(os_id: u32, name: Option<&str>, cpu_s: f64) -> OsThread {
    OsThread {
        os_id,
        name: name.map(str::to_owned),
        cpu_s,
    }
}

#[test]
fn each_thread_shows_its_windows_id_and_processor_time() {
    let list = [info("Input thread", false, Some(11))];
    let rows = thread_rows(&list, &[os(10, None, 9.0), os(11, Some("x"), 1.23456)]);
    assert_eq!(rows[0]["os_id"], json!(11));
    assert_eq!(rows[0]["cpu_s"], json!(1.235));
    assert_eq!(rows[0]["kind"], json!("thread"));
}

#[test]
fn a_thread_without_a_noted_id_is_matched_by_its_one_name() {
    let full = format!("{PREFIX}worker");
    let list = [info("worker", false, None)];
    let rows = thread_rows(&list, &[os(5, Some(&full), 0.5)]);
    assert_eq!(rows[0]["os_id"], json!(5));
    assert_eq!(rows[0]["cpu_s"], json!(0.5));
    // Two threads with that name: no guess.
    let rows = thread_rows(&list, &[os(5, Some(&full), 0.5), os(6, Some(&full), 0.7)]);
    assert_eq!(rows[0]["os_id"], Value::Null);
    assert_eq!(rows[0]["cpu_s"], Value::Null);
}

#[test]
fn a_test_clock_timer_has_no_processor_time() {
    let full = format!("{PREFIX}tick");
    let rows = thread_rows(&[info("tick", true, None)], &[os(5, Some(&full), 0.5)]);
    assert_eq!(rows[0]["kind"], json!("timer"));
    assert_eq!(rows[0]["cpu_s"], Value::Null);
}

#[test]
fn timers_show_runs_and_overruns() {
    let rows = timer_rows(&[TimerInfo {
        name: "poll".to_owned(),
        runs: 12,
        overruns: 3,
    }]);
    assert_eq!(
        rows,
        vec![json!({"name": "poll", "runs": 12, "overruns": 3})]
    );
}

struct QueueHealth;

impl HealthPort for QueueHealth {
    fn input(&self) -> Option<InputBeat> {
        None
    }
    fn window_silent(&self) -> Option<Duration> {
        None
    }
    fn watchdog_running(&self) -> bool {
        false
    }
    fn input_answers(&self, _limit: Duration) -> bool {
        true
    }
    fn dropped_events(&self) -> u64 {
        0
    }
    fn input_queue(&self) -> (u64, u64) {
        (2, 17)
    }
}

#[test]
fn the_input_queue_shows_its_depth_and_highest() {
    assert_eq!(
        queue_row(Some(&QueueHealth)),
        json!({"depth": 2, "highest": 17})
    );
    assert_eq!(queue_row(None), json!({"depth": 0, "highest": 0}));
}

#[test]
fn a_panicked_thread_is_listed_ended_with_its_reason() {
    let reg: &'static Registry = Box::leak(Box::new(Registry::new()));
    let release = Arc::new(Event::new());
    let r = Arc::clone(&release);
    let calm = reg
        .start(
            "calm",
            move || {
                r.wait_timeout(LONG);
            },
            Some(stop_on(&release)),
        )
        .unwrap();
    release.set();
    assert!(calm.wait(LONG));
    let bad = reg
        .start("breaks", || panic!("boom in a worker 8802"), None)
        .unwrap();
    assert!(bad.wait(LONG));
    let clock = SystemClock;
    let deadline = clock.monotonic() + LONG;
    while reg.ended().len() < 2 && clock.monotonic() < deadline {
        clock.sleep(Duration::from_millis(5));
    }
    let rows = ended_rows(&reg.ended());
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], json!("breaks"));
    assert_eq!(rows[0]["reason"], json!(EndReason::Panicked.as_str()));
    assert_eq!(rows[1]["reason"], json!("ended"));
    assert!(rows[0]["at"].as_str().is_some_and(|t| t.contains('T')));
}
