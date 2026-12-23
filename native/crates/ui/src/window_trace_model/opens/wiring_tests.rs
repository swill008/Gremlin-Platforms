// SPDX-License-Identifier: GPL-3.0-only

//! The open steps through the tracer's gates (01 S229, S226), on a tracer of their own.

use std::sync::{Arc, Mutex};

use gremlin_core::clock::VirtualClock;
use gremlin_core::trace::Tracer;
use gremlin_core::trace_response::Part;

use super::super::{open_event_in, page_built};
use super::{Event, Opens, COMMAND, FIRST_FRAME};

fn tracer(on: bool, part_ticked: bool) -> Tracer {
    let tracer = Tracer::new(Arc::new(VirtualClock::starting_now()), None);
    tracer.set_enabled(on);
    tracer.set_response(Part::CallsPerWindowOpen, part_ticked);
    tracer
}

fn open_a_window(tracer: &Tracer, opens: &Mutex<Opens>) {
    open_event_in(tracer, opens, COMMAND, Event::Mark(COMMAND, "Options"));
    open_event_in(tracer, opens, COMMAND, Event::Since(COMMAND, "Options"));
    open_event_in(
        tracer,
        opens,
        FIRST_FRAME,
        Event::Mark(FIRST_FRAME, "Options"),
    );
    open_event_in(
        tracer,
        opens,
        FIRST_FRAME,
        Event::Since(FIRST_FRAME, "Options"),
    );
}

fn response_lines(tracer: &Tracer) -> Vec<String> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == "RESPONSE")
        .map(|l| format!("{}|{}", l.control, l.detail))
        .collect()
}

// 01 S229. Fails on the old code: the control column read "Response Times" and the window's
// name sat inside the text ("Response Times|Options: opened in ...").
#[test]
fn a_window_open_with_the_tick_writes_one_response_line() {
    let tracer = tracer(true, true);
    let opens = Mutex::new(Opens::new());
    open_a_window(&tracer, &opens);
    let lines = response_lines(&tracer);
    assert_eq!(lines.len(), 1, "{lines:?}");
    // The window's name is the control column; the detail starts at the steps (contract 2.2).
    assert!(lines[0].starts_with("Options|opened in "), "{lines:?}");
    assert!(lines[0].contains("command to component"), "{lines:?}");
    assert!(lines[0].contains("first frame"), "{lines:?}");
}

// Off means off: unticked, or Tracing off, nothing is kept or written.
#[test]
fn unticked_or_tracing_off_keeps_and_writes_nothing() {
    for (on, ticked) in [(true, false), (false, true)] {
        let tracer = tracer(on, ticked);
        let opens = Mutex::new(Opens::new());
        open_a_window(&tracer, &opens);
        assert!(response_lines(&tracer).is_empty());
        assert_eq!(opens.lock().unwrap().waiting(), 0);
    }
}

// Ticking this part does not tick another: a step of another id is not an open.
#[test]
fn a_step_of_another_part_is_not_an_open() {
    let tracer = tracer(true, true);
    let opens = Mutex::new(Opens::new());
    open_event_in(
        &tracer,
        &opens,
        "window.open",
        Event::Mark(COMMAND, "Options"),
    );
    assert_eq!(opens.lock().unwrap().waiting(), 0);
}

// 01 S226: a page loading is built, unloading torn down, a failed load neither.
#[test]
fn a_page_event_is_built_or_torn_down() {
    assert_eq!(page_built("loaded"), Some(true));
    assert_eq!(page_built("unloaded"), Some(false));
    assert_eq!(page_built("failed to load"), None);
}
