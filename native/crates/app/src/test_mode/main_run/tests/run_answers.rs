// SPDX-License-Identifier: GPL-3.0-only

//! Every queued Run and Stop answers once, and a command the input thread refused answers
//! never and says so (06 S102, THR-QUICK-STOP): the window counts one answer per queued
//! command, so a missing or extra one would leave its Run indicator behind the real state.

use std::sync::mpsc;

use gremlin_core::input_thread::QUEUE_LIMIT;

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
    let (open, gate) = mpsc::channel::<()>();
    w.engine
        .input
        .call(move || {
            let _ = gate.recv_timeout(WAIT);
        })
        .unwrap();
    let mut refused = false;
    for _ in 0..=QUEUE_LIMIT {
        if w.engine.input.call(|| {}).is_err() {
            refused = true;
            break;
        }
    }
    assert!(refused, "the queue never filled");
    assert!(w
        .engine
        .run_snapshot(PROFILE.to_owned(), None, "Default".to_owned())
        .is_err());
    assert!(w.engine.run_stop().is_err());
    open.send(()).unwrap();
    assert!(w.heard().is_empty(), "no answer for a refused command");
    assert!(!w.engine.run_active());
}
