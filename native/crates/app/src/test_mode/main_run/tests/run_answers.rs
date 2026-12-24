// SPDX-License-Identifier: GPL-3.0-only

//! Every queued Run and Stop answers once, and a command the input thread refused answers
//! never and says so (06 S102, THR-QUICK-STOP): the window counts one answer per queued
//! command, so a missing or extra one would leave its Run indicator behind the real state.

use std::panic::{catch_unwind, AssertUnwindSafe};

use gremlin_core::clock::Clock as _;
use gremlin_core::sync::lock;

use super::super::answer::{Answer, START_ENDED};
use super::*;

/// The window's events, but saving the last mode panics (a Stop that ended a Run calls it
/// on the input thread, after the Run is down).
struct PanicOnFlush(Arc<Heard>);

impl RunEvents for PanicOnFlush {
    fn on_run_started(&self, ok: bool, error: &str) {
        self.0.on_run_started(ok, error);
    }
    fn on_run_stopped(&self) {
        self.0.on_run_stopped();
    }
    fn on_mode_changed(&self, change: &gremlin_core::mode_notice::ModeChange) {
        self.0.on_mode_changed(change);
    }
    fn run_profile(&self, path: &str) {
        self.0.run_profile(path);
    }
    fn on_activity_changed(&self) {
        self.0.on_activity_changed();
    }
    fn flush_last_modes(&self) {
        panic!("test: saving the last mode failed");
    }
}

/// A Stop whose job panics still answers. Fails on the old code: the panic (caught and
/// logged by the input thread) skipped `on_run_stopped`, so the window waited for good.
#[test]
fn a_stop_that_panics_still_answers() {
    let w = World::new("panic-stop", PROFILE);
    w.engine
        .run_snapshot(PROFILE.to_owned(), None, "Default".to_owned())
        .unwrap();
    assert_eq!(w.heard(), ["mode Default", "started true "]);
    w.engine
        .set_run_events(Arc::new(PanicOnFlush(Arc::clone(&w.heard))) as Arc<dyn RunEvents>);
    w.engine.run_stop().unwrap();
    assert_eq!(w.heard(), ["stopped"]);
    assert!(!w.engine.run_active());
}

/// The input thread's queue is full: Run and Stop are refused with an error (the window
/// then doesn't count them) and no answer comes for them. Fails on the old code: both
/// returned nothing, so the window counted an answer that never came.
#[test]
fn a_refused_run_or_stop_is_an_error_and_never_answers() {
    let w = World::new("queue-full", PROFILE);
    let open = w.engine.fill_input_queue();
    assert!(w
        .engine
        .run_snapshot(PROFILE.to_owned(), None, "Default".to_owned())
        .is_err());
    assert!(w.engine.run_stop().is_err());
    open.send(()).unwrap();
    // The held queue is still full for a moment after the gate opens: a wait asked then is
    // refused like Run and Stop were (at once, not after the wait), so ask again until the
    // thread has drained it. A refusal comes back at once, so each ask is followed by a real
    // 2 ms wait, up to a deadline of 5 s on the clock: under load the input thread can need
    // longer to run than a few hundred instant refusals take. The deadline stays below the
    // gate's own 10 s timeout in `fill_input_queue`, so a failure here still means the thread
    // did not drain, not that the gate let itself go.
    let clock = gremlin_core::clock::SystemClock;
    let deadline = clock.monotonic() + Duration::from_secs(5);
    let pause = gremlin_core::sync::Event::new();
    let mut drained = false;
    while clock.monotonic() < deadline {
        if w.engine.wait_input(Duration::from_millis(50)) {
            drained = true;
            break;
        }
        pause.wait_timeout(Duration::from_millis(2));
    }
    assert!(drained, "the input thread never drained its queue");
    assert!(w.heard().is_empty(), "no answer for a refused command");
    assert!(!w.engine.run_active());
}

/// A start that panics after the Run was marked running answers a failure, not a Run that
/// started. Fails on the old code: the answer read the running flag and said it started.
#[test]
fn a_start_that_panics_after_marking_the_run_running_answers_failed() {
    let w = World::new("start-panics", PROFILE);
    let engine = Arc::clone(&w.engine);
    let ended = catch_unwind(AssertUnwindSafe(|| {
        let _answer = Answer::started(&engine);
        lock(&engine.state).running = true;
        panic!("test: the start failed after the Run was marked running");
    }));
    assert!(ended.is_err());
    lock(&w.engine.state).running = false;
    assert_eq!(w.heard(), [format!("started false {START_ENDED}")]);
}
