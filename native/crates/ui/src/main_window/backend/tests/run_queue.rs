// SPDX-License-Identifier: GPL-3.0-only

//! The count of queued Run and Stop answers never stays high, and a stale failed start shows
//! no box (06 S102, THR-QUICK-STOP; 06 section 12, question 12 a).

use super::*;

/// A Run the input thread refused (its queue full) is not counted: no answer will come, so
/// the status shows what runs now, and the next Run's answer is shown. Fails on the old code:
/// `starting` stayed true after the refused Run.
#[test]
fn a_run_that_was_not_queued_is_not_counted() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["thread_running"] = json!(true);
    host.env["runner_running"] = json!(false);
    host.env["queue_full"] = json!(true);
    rules.activate_gremlin(&mut host, true).unwrap();
    assert!(!rules.starting(), "no answer will come: not Starting");
    assert!(!rules.wanted_active(), "nothing runs");

    host.env["queue_full"] = json!(false);
    rules.activate_gremlin(&mut host, true).unwrap();
    assert!(rules.starting());
    host.log.clear();
    host.env["runner_running"] = json!(true);
    rules.on_run_started(&mut host, true, "");
    assert_eq!(activity_emits(&host), 1, "{:?}", host.log);
    assert!(!rules.starting() && rules.wanted_active());
}

/// A queued Run whose job failed without its own answer still gets one (the engine's guard
/// answers a panicked job): the count drains to nothing queued and the next Run's answer is
/// shown. Passes on the old code too: it pins that one answer per queued command drains.
#[test]
fn a_failed_answer_drains_the_count() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["thread_running"] = json!(true);
    host.env["runner_running"] = json!(false);
    rules.activate_gremlin(&mut host, true).unwrap();
    rules.on_run_started(&mut host, false, "The start failed with an internal error.");
    assert!(!rules.starting() && !rules.wanted_active());
    rules.activate_gremlin(&mut host, true).unwrap();
    host.log.clear();
    rules.on_run_started(&mut host, true, "");
    assert_eq!(activity_emits(&host), 1, "{:?}", host.log);
}

/// Run then Stop pressed quickly, and the Run fails to start: its answer is stale, so the
/// start-failed box is not shown (the failure is logged); the status follows the Stop.
/// Fails on the old code: `on_run_started` returned true (show the box) for the stale answer.
#[test]
fn a_stale_failed_start_shows_no_box() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["thread_running"] = json!(true);
    host.env["runner_running"] = json!(false);
    rules.activate_gremlin(&mut host, true).unwrap();
    rules.activate_gremlin(&mut host, false).unwrap();
    host.log.clear();
    assert!(
        !rules.on_run_started(&mut host, false, "boom"),
        "stale failed start: no box"
    );
    assert_eq!(activity_emits(&host), 0, "{:?}", host.log);
    rules.on_run_stopped(&mut host);
    assert_eq!(activity_emits(&host), 1, "{:?}", host.log);
    assert!(!rules.starting() && !rules.wanted_active());
}

/// A refused Run gives the input highlighting back (Run took it first) and tells the window.
/// Fails on the old code: the hold taken for the Run was never released.
#[test]
fn a_refused_run_releases_the_highlight_hold() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["thread_running"] = json!(true);
    host.env["runner_running"] = json!(false);
    host.env["queue_full"] = json!(true);
    rules.activate_gremlin(&mut host, true).unwrap();
    let hold = host.log.iter().position(|l| l == "hold:run").expect("held");
    let release = host.log.iter().rposition(|l| l == "release:run");
    assert!(release.is_some_and(|r| r > hold), "{:?}", host.log);
    assert_eq!(activity_emits(&host), 1, "{:?}", host.log);
}

/// A refused Stop leaves the Run going and says so: no error, the status stays Running, and
/// the next toggle asks for a Stop again. Fails on the old code: an error came back and
/// the status said Stopped while the Run went on.
#[test]
fn a_refused_stop_keeps_the_status_running() {
    let rules = BackendRules::new();
    let mut host = load_host(false, None);
    host.env["thread_running"] = json!(true);
    host.env["runner_running"] = json!(true);
    rules.set_wanted_active(true);
    host.env["queue_full"] = json!(true);
    rules.activate_gremlin(&mut host, false).unwrap();
    assert!(rules.wanted_active(), "the Run goes on");
    assert!(!rules.starting());
    assert!(host.log.iter().any(|l| l == "hold:run"), "{:?}", host.log);
    host.env["queue_full"] = json!(false);
    host.log.clear();
    rules.toggle_active_state(&mut host).unwrap();
    assert!(host.log.iter().any(|l| l == "call:stop:"), "{:?}", host.log);
}
