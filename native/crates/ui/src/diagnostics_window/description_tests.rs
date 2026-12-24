// SPDX-License-Identifier: GPL-3.0-only

//! The description box's pause (01 S253, S240): the text is kept at once, and the check follows
//! once the typing pauses, once, for the last text. The pauses are a fake starter's, fired by the
//! test as the timer would fire them: no timer runs and nothing sleeps (TC-13).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use super::description::{CancelPause, Description, TYPING_PAUSE};
use crate::test_log::{capture_logs, logged};

/// One pause a box started: its delay, what runs when it ends, and whether it was cancelled.
struct Started {
    delay: Duration,
    paused: Option<Box<dyn FnOnce() + Send>>,
    cancelled: Arc<AtomicBool>,
}

/// The pauses a box started, in order.
#[derive(Clone, Default)]
struct Pauses(Arc<Mutex<Vec<Started>>>);

impl Pauses {
    fn list(&self) -> MutexGuard<'_, Vec<Started>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A box whose pauses are kept here.
    fn boxed(&self) -> Description {
        let pauses = self.clone();
        Description::with_pauses(Box::new(
            move |delay: Duration,
                  paused: Box<dyn FnOnce() + Send>|
                  -> Result<CancelPause, String> {
                let cancelled = Arc::new(AtomicBool::new(false));
                let flag = Arc::clone(&cancelled);
                pauses.list().push(Started {
                    delay,
                    paused: Some(paused),
                    cancelled,
                });
                let cancel: CancelPause = Box::new(move || flag.store(true, Ordering::SeqCst));
                Ok(cancel)
            },
        ))
    }

    fn delays(&self) -> Vec<Duration> {
        self.list().iter().map(|p| p.delay).collect()
    }

    fn cancelled(&self) -> Vec<bool> {
        self.list()
            .iter()
            .map(|p| p.cancelled.load(Ordering::SeqCst))
            .collect()
    }

    /// Pause `n` runs out, as its timer would end it: `paused` runs unless it was cancelled.
    fn fire(&self, n: usize) {
        let (paused, cancelled) = {
            let mut list = self.list();
            (
                list[n].paused.take(),
                list[n].cancelled.load(Ordering::SeqCst),
            )
        };
        if let Some(paused) = paused.filter(|_| !cancelled) {
            paused();
        }
    }
}

/// The texts whose pause ended, in order.
type Told = Arc<Mutex<Vec<String>>>;

fn told_of(told: &Told) -> Vec<String> {
    told.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Typing three keys quickly starts one pause per key, each cancelling the one before, so one
/// check follows, for the last text, and only when its pause ends; the same text again starts
/// nothing. Fails on the old code: `set` started a real timer with no way to give it another
/// (no `Description::with_pauses`), so the test waited on the real clock.
#[test]
fn the_check_waits_for_the_typing_to_pause_and_runs_once() {
    let pauses = Pauses::default();
    let told: Told = Arc::default();
    let mut box_ = pauses.boxed();
    for text in ["I", "It", "It froze"] {
        let (told, text_now) = (Arc::clone(&told), text.to_owned());
        assert!(box_.set(text, move || {
            told.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(text_now);
        }));
        assert_eq!(box_.text(), text, "kept at once");
    }
    assert_eq!(pauses.delays(), [TYPING_PAUSE; 3], "a pause per key");
    assert_eq!(
        pauses.cancelled(),
        [true, true, false],
        "each key cancels the pause before"
    );
    assert!(!box_.set("It froze", || {}), "the same text starts nothing");
    assert_eq!(pauses.delays().len(), 3);
    assert!(told_of(&told).is_empty(), "no check before the pause ends");
    for n in 0..3 {
        pauses.fire(n);
    }
    assert_eq!(
        told_of(&told),
        ["It froze"],
        "only the last text is checked"
    );
    box_.settled();
    drop(box_);
    assert_eq!(
        pauses.cancelled(),
        [true, true, false],
        "a pause that ran out isn't cancelled again"
    );
}

/// A box dropped while the person types (the window closed) cancels its pause, so no check
/// follows.
#[test]
fn a_box_dropped_mid_pause_starts_no_check() {
    let pauses = Pauses::default();
    let told: Told = Arc::default();
    let mut box_ = pauses.boxed();
    let telling = Arc::clone(&told);
    box_.set("half a sen", move || {
        telling
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push("half a sen".to_owned());
    });
    drop(box_);
    assert_eq!(pauses.cancelled(), [true]);
    pauses.fire(0);
    assert!(told_of(&told).is_empty());
}

/// A pause whose timer couldn't start: the text is still kept (a save takes it as it is), and
/// the log says why.
#[test]
fn a_pause_that_cannot_start_keeps_the_text_and_is_logged() {
    capture_logs();
    let mut box_ = Description::with_pauses(Box::new(|_, _| Err("no thread".to_owned())));
    assert!(box_.set("It froze", || {}));
    assert_eq!(box_.text(), "It froze");
    assert!(logged(
        "ERROR: Diagnostics: the description's pause didn't start: no thread"
    ));
}
