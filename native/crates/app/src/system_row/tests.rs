// SPDX-License-Identifier: GPL-3.0-only

//! The System row's wiring (01 S228). Every test needs `Row::System` and the new module, so
//! none compiles on today's code.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use gremlin_core::clock::SystemClock;

use super::*;

fn tracer() -> Tracer {
    Tracer::new(Arc::new(SystemClock), None)
}

/// The tracer's SYSTEM lines (Tracing on also writes its own date, EVENT and snapshot lines).
fn system_lines(t: &Tracer) -> Vec<trace::Line> {
    t.lines()
        .into_iter()
        .filter(|l| l.point == "SYSTEM")
        .collect()
}

/// A watch stand-in that counts its drops.
struct Fake(Arc<AtomicU32>);

impl Drop for Fake {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_ticked_row_writes_system_lines_naming_the_change() {
    let t = tracer();
    t.set_enabled(true);
    t.set_row(Row::System, true);
    handle_on(&t, &SystemEvent::Sleep);
    handle_on(
        &t,
        &SystemEvent::ScreenChanged {
            name: r"\\.\DISPLAY2".to_owned(),
            before: ([2560, 1440], 150),
            after: ([3840, 2160], 150),
        },
    );
    let lines = system_lines(&t);
    assert_eq!(lines.len(), 2, "{:?}", t.lines());
    assert_eq!(lines[0].control, "Program");
    assert_eq!(lines[0].detail, "PC going to sleep");
    assert_eq!(
        lines[1].detail,
        r"display \\.\DISPLAY2 changed: 2560x1440 at 150 % -> 3840x2160 at 150 %"
    );
}

#[test]
fn an_unticked_row_writes_nothing() {
    let t = tracer();
    t.set_enabled(true);
    handle_on(&t, &SystemEvent::Sleep);
    t.set_row(Row::System, true);
    t.set_row(Row::System, false);
    handle_on(&t, &SystemEvent::Wake);
    assert!(system_lines(&t).is_empty(), "{:?}", t.lines());
}

#[test]
fn the_watch_exists_only_while_the_row_is_on() {
    let slot: Mutex<Option<Fake>> = Mutex::new(None);
    let drops = Arc::new(AtomicU32::new(0));
    let starts = AtomicU32::new(0);
    let make = || {
        starts.fetch_add(1, Ordering::SeqCst);
        Ok(Fake(Arc::clone(&drops)))
    };
    follow(false, &slot, make);
    assert_eq!(starts.load(Ordering::SeqCst), 0, "unticked starts nothing");
    follow(true, &slot, make);
    follow(true, &slot, make);
    assert_eq!(starts.load(Ordering::SeqCst), 1, "one watch, not two");
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    follow(false, &slot, make);
    assert_eq!(drops.load(Ordering::SeqCst), 1, "unticking drops the watch");
    assert!(lock(&slot).is_none());
}

#[test]
fn a_failed_start_is_tried_again_at_the_next_change() {
    let slot: Mutex<Option<Fake>> = Mutex::new(None);
    follow(true, &slot, || Err::<Fake, _>("no window".to_owned()));
    assert!(lock(&slot).is_none());
    let drops = Arc::new(AtomicU32::new(0));
    follow(true, &slot, || Ok(Fake(Arc::clone(&drops))));
    assert!(lock(&slot).is_some());
}
