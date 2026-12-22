// SPDX-License-Identifier: GPL-3.0-only

//! 01 S235: a repeating timer's runs and overruns, the Windows id of each thread, and the last
//! threads that ended with their reason. Each test fails on the old code: none of these
//! existed (`timers`, `ended`, `set_os_id_source` and `ThreadInfo::os_id` do not compile there).

use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::clock::{Clock, SystemClock};
use crate::sync::Event;

const LONG: Duration = Duration::from_secs(5);

fn registry() -> &'static Registry {
    Box::leak(Box::new(Registry::new()))
}

/// Polls `check` (real time, at most [`LONG`]) until it is true.
fn until(check: impl Fn() -> bool) -> bool {
    let clock = SystemClock;
    let deadline = clock.monotonic() + LONG;
    while clock.monotonic() < deadline {
        if check() {
            return true;
        }
        clock.sleep(Duration::from_millis(5));
    }
    check()
}

#[test]
fn a_timer_that_overruns_shows_its_overruns() {
    let reg = registry();
    let slow = reg
        .repeat(
            "slow",
            Duration::from_millis(20),
            Arc::new(|| SystemClock.sleep(Duration::from_millis(80))),
        )
        .unwrap();
    let quick = reg
        .repeat("quick", Duration::from_millis(200), Arc::new(|| {}))
        .unwrap();
    let find = |name: &str| reg.timers().into_iter().find(|t| t.name == name);
    assert!(until(|| find("slow").is_some_and(|t| t.runs >= 2)));
    assert!(until(|| find("quick").is_some_and(|t| t.runs >= 1)));
    let slow_now = find("slow").unwrap();
    assert!(slow_now.overruns >= 2, "{slow_now:?}");
    assert!(slow_now.overruns + 1 >= slow_now.runs, "{slow_now:?}");
    assert_eq!(find("quick").unwrap().overruns, 0);
    slow.cancel();
    quick.cancel();
    assert!(
        until(|| reg.timers().is_empty()),
        "an ended timer is not listed"
    );
}

#[test]
fn a_panicking_thread_is_listed_ended_as_panicked() {
    let reg = registry();
    let _log = crate::log::tests::test_log();
    let ok = reg.start("calm", || {}, None).unwrap();
    assert!(ok.wait(LONG));
    let bad = reg
        .start("breaks", || panic!("boom in a worker 5510"), None)
        .unwrap();
    assert!(bad.wait(LONG));
    assert!(until(|| reg.ended().len() == 2));
    let ended = reg.ended();
    assert_eq!(ended[0].name, "breaks", "newest first, without the prefix");
    assert_eq!(ended[0].reason, EndReason::Panicked);
    assert_eq!(ended[0].reason.as_str(), "panicked");
    assert_eq!(ended[1].name, "calm");
    assert_eq!(ended[1].reason.as_str(), "ended");
    assert!(ended[0].at.contains('T'), "a time: {}", ended[0].at);
}

#[test]
fn only_the_last_twenty_ended_threads_are_kept() {
    let reg = registry();
    for n in 0..25 {
        let handle = reg.start(&format!("t{n}"), || {}, None).unwrap();
        assert!(handle.wait(LONG));
        // The end is noted as the thread's last step: wait for it before the next one starts.
        assert!(until(|| reg.ended().len() == (n + 1).min(ENDED_KEPT)));
    }
    let ended = reg.ended();
    assert_eq!(ended.len(), ENDED_KEPT);
    assert_eq!(ended[0].name, "t24");
    assert_eq!(ended[ENDED_KEPT - 1].name, "t5");
}

#[test]
fn a_thread_keeps_its_windows_id_from_its_start() {
    let reg = registry();
    reg.set_os_id_source(|| 4321);
    let release = Arc::new(Event::new());
    let r = Arc::clone(&release);
    let handle = reg
        .start(
            "numbered",
            move || {
                r.wait_timeout(LONG);
            },
            Some(stop_on(&release)),
        )
        .unwrap();
    assert!(until(|| reg.list().iter().any(|t| t.os_id == Some(4321))));
    release.set();
    assert!(handle.wait(LONG));
}

#[test]
fn without_a_source_no_thread_has_an_id() {
    let reg = registry();
    let release = Arc::new(Event::new());
    let r = Arc::clone(&release);
    let handle = reg
        .start(
            "plain",
            move || {
                r.wait_timeout(LONG);
            },
            Some(stop_on(&release)),
        )
        .unwrap();
    assert_eq!(reg.list()[0].os_id, None);
    release.set();
    assert!(handle.wait(LONG));
}
