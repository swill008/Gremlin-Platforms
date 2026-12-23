// SPDX-License-Identifier: GPL-3.0-only

//! The description box's pause (01 S253, S240): the text is kept at once, and the check follows
//! once the typing pauses, once, for the last text.

use std::sync::mpsc;
use std::time::Duration;

use gremlin_core::clock::Clock;

use super::description::{Description, TYPING_PAUSE};

/// Typing three keys quickly starts one check, for the last text, no sooner than the pause after
/// the last key; the same text again starts nothing. Fails on the old code: the pause lived in
/// the Qt model (no `Description`), so nothing outside Qt could drive it.
#[test]
fn the_check_waits_for_the_typing_to_pause_and_runs_once() {
    let (tx, rx) = mpsc::channel::<String>();
    let mut box_ = Description::default();
    // The real clock: `gremlin_core::threads`' timers wait on real time.
    let clock = gremlin_core::clock::SystemClock;
    let mut last = clock.monotonic();
    for text in ["I", "It", "It froze"] {
        let tx = tx.clone();
        let told = text.to_owned();
        assert!(box_.set(text, move || {
            let _ = tx.send(told);
        }));
        assert_eq!(box_.text(), text, "kept at once");
        last = clock.monotonic();
    }
    assert!(!box_.set("It froze", || {}), "the same text starts nothing");
    let got = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the pause ended");
    let waited = clock.monotonic().saturating_sub(last);
    assert_eq!(got, "It froze", "only the last text is checked");
    assert!(
        waited + Duration::from_millis(50) >= TYPING_PAUSE,
        "{waited:?}"
    );
    box_.settled();
    assert!(
        rx.recv_timeout(TYPING_PAUSE * 2).is_err(),
        "the earlier pauses were stopped"
    );
}

/// A box dropped while the person types (the window closed) starts no check.
#[test]
fn a_box_dropped_mid_pause_starts_no_check() {
    let (tx, rx) = mpsc::channel::<()>();
    let mut box_ = Description::default();
    box_.set("half a sen", move || {
        let _ = tx.send(());
    });
    drop(box_);
    assert!(rx.recv_timeout(TYPING_PAUSE * 2).is_err());
}
