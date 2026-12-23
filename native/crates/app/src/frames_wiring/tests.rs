// SPDX-License-Identifier: GPL-3.0-only

//! The Redraws row's wiring with a fake window thread. Fails on the old code: there was no
//! Redraws row and nothing connected Qt's frame signals.

use std::sync::Mutex;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::lock;

use super::*;

fn followed() -> (Follow, Arc<Mutex<Vec<bool>>>) {
    let seen: Arc<Mutex<Vec<bool>>> = Arc::default();
    let sink = Arc::clone(&seen);
    (Arc::new(move |on| lock(&sink).push(on)), seen)
}

#[test]
fn unticked_the_frame_signals_are_never_connected() {
    let tracer = Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
    let (follow, seen) = followed();
    wire_with(&tracer, Frames::new(tracer.clone()), follow);
    // Tracing on and off, and other rows changing, never connect them.
    tracer.set_enabled(true);
    tracer.set_window(true);
    tracer.set_row(Row::Api, true);
    tracer.set_enabled(false);
    // Selected with Tracing off is off too.
    tracer.set_row(Row::Redraws, true);
    let seen = lock(&seen).clone();
    assert!(seen.is_empty(), "{seen:?}");
}

#[test]
fn the_window_thread_is_told_each_time_the_row_turns_on_or_off() {
    let tracer = Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
    let frames = Frames::new(tracer.clone());
    let (follow, seen) = followed();
    wire_with(&tracer, frames.clone(), follow);
    tracer.set_enabled(true);
    tracer.set_row(Row::Redraws, true);
    frames.frame("Main window", 5.0);
    assert_eq!(frames.counts(None, None).windows.len(), 1);
    // Another row changing tells it nothing.
    tracer.set_row(Row::Api, true);
    tracer.set_row(Row::Redraws, false);
    assert_eq!(*lock(&seen), [true, false]);
    tracer.set_row(Row::Redraws, true);
    assert!(
        frames.counts(None, None).windows.is_empty(),
        "the counts went when the row went off"
    );
    tracer.set_enabled(false);
    assert_eq!(*lock(&seen), [true, false, true, false]);
}

#[test]
fn a_row_already_on_when_wired_is_followed_at_once() {
    let tracer = Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
    tracer.set_enabled(true);
    tracer.set_row(Row::Redraws, true);
    let (follow, seen) = followed();
    wire_with(&tracer, Frames::new(tracer.clone()), follow);
    assert_eq!(*lock(&seen), [true]);
}
