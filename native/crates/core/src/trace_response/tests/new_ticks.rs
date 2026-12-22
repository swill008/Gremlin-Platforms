// SPDX-License-Identifier: GPL-3.0-only

//! The two Response Times ticks of 01 S225: Calls per window open (S229) and Startup (S230).
//! They measure only their own steps: ticked alone they start no freeze detection and no stack
//! sampling (setting 38). Every Startup step is written; the start's one figure once. All of
//! these fail on the old code: the two parts, `startup_figure` and the step ids did not exist
//! (it does not compile there).
//!
//! The steps are timed through [`timed_for`], never with a quoted id written straight in the
//! call: the guard that every step has a call site reads this folder too, and a test is not
//! the program's call site.

use super::*;
use crate::clock::Clock;
use crate::trace_response::{startup_figure, step_of, Part, STEPS};
use std::time::Duration;

/// Tracing on with only `part` ticked.
fn only(part: Part) -> (Tracer, VirtualClock) {
    let (t, clock) = traced();
    t.set_response_all(false);
    t.set_response(part, true);
    (t, clock)
}

fn timed_for(t: &Tracer, clock: &VirtualClock, id: &'static str, ms: u64) {
    t.timed(id, || wait(clock, ms));
}

/// Setting 38 a: a frozen window with only Calls per window open or only Startup ticked is
/// not sampled and writes no freeze; a part that freezes, ticked too, does (the same harness).
#[test]
fn ticked_alone_the_two_ticks_start_no_freeze_sampling() {
    for part in [Part::CallsPerWindowOpen, Part::Startup] {
        assert!(!part.freezes(), "{part:?}");
        let (t, clock) = only(part);
        let sampler = FakeSampler::same(&["a.exe+0x1"]);
        freeze_for(&t, &clock, &sampler, 20); // 5 s without an answer
        t.response_beat();
        assert_eq!(sampler.calls(), 0, "{part:?}: no stack sample");
        assert!(lines(&t).is_empty(), "{part:?}: {:?}", lines(&t));
        assert!(t.response_pending_freeze().is_empty(), "{part:?}");
    }
    let (t, clock) = only(Part::Startup);
    t.set_response(Part::Devices, true);
    let sampler = FakeSampler::same(&["a.exe+0x1"]);
    freeze_for(&t, &clock, &sampler, 20);
    assert!(sampler.calls() > 0, "a part that freezes samples");
    t.response_beat();
    assert!(
        lines(&t)
            .iter()
            .any(|l| l.starts_with("Not responding for 5000 ms.")),
        "{:?}",
        lines(&t)
    );
}

/// A freeze's entry (no part) is written only while a part that freezes is ticked.
#[test]
fn a_freeze_entry_needs_a_part_that_freezes() {
    let (t, _clock) = only(Part::Startup);
    t.response_line(None, "Not responding for 900 ms.", true);
    assert!(lines(&t).is_empty(), "{:?}", lines(&t));
    t.set_response(Part::Devices, true);
    t.response_line(None, "Not responding for 900 ms.", true);
    assert_eq!(lines(&t), ["Not responding for 900 ms."]);
}

/// 01 S230: with Startup ticked the start is split into its steps, each written in order
/// whatever its length (not only from SLOW_MS); a start step inside another measured step is
/// both its own line and a part of that step's line.
#[test]
fn every_startup_step_is_written_in_order_whatever_its_length() {
    let (t, clock) = only(Part::Startup);
    timed_for(&t, &clock, "startup.devices", 4);
    timed_for(&t, &clock, "startup.drivers", 12);
    timed_for(&t, &clock, "startup.qml_engine", 0);
    assert_eq!(
        lines(&t),
        [
            "devices found: 4 ms",
            "output drivers opened: 12 ms",
            "QML engine made: 0 ms"
        ]
    );
    let (t, clock) = only(Part::Startup);
    t.set_response(Part::WindowsPages, true);
    let outer: &'static str = "start.build_app";
    t.timed(outer, || {
        timed_for(&t, &clock, "startup.qml_engine", 30);
        timed_for(&t, &clock, "startup.main_window", 90);
    });
    assert_eq!(
        lines(&t),
        [
            "QML engine made: 30 ms",
            "main window loaded: 90 ms",
            "Build the program, its engine and its main window: 120 ms",
            "    main window loaded: 90 ms",
            "    QML engine made: 30 ms",
        ]
    );
}

/// 01 S230 (setting 1 a): with Startup unticked nothing of the start is kept, even inside a
/// measured step of another part; with Tracing off nothing at all.
#[test]
fn with_startup_unticked_no_start_step_is_written() {
    let (t, clock) = only(Part::Devices);
    timed_for(&t, &clock, "startup.devices", 150);
    assert!(lines(&t).is_empty(), "{:?}", lines(&t));
    let (t, clock) = only(Part::WindowsPages);
    let outer: &'static str = "start.build_app";
    t.timed(outer, || timed_for(&t, &clock, "startup.qml_engine", 150));
    assert_eq!(
        lines(&t),
        [
            "Build the program, its engine and its main window: 150 ms",
            "    QML engine made: 150 ms",
        ]
    );
    let (t, clock) = only(Part::Startup);
    t.set_enabled(false);
    timed_for(&t, &clock, "startup.devices", 150);
    t.set_enabled(true);
    assert!(
        lines(&t).iter().all(|l| !l.starts_with("devices found")),
        "{:?}",
        lines(&t)
    );
}

/// 01 S230: the one figure from the process start to the logs opening, written once and only
/// while Tracing is on and Startup is ticked.
#[test]
fn the_start_figure_is_written_once_and_only_while_startup_is_ticked() {
    let (t, _clock) = only(Part::Startup);
    let process_start = t.clock().now() - Duration::from_millis(812);
    startup_figure(&t, process_start);
    startup_figure(&t, process_start);
    assert_eq!(lines(&t), ["process start until the logs opened: 812 ms"]);
    let (u, _clock) = only(Part::Devices);
    startup_figure(&u, process_start);
    assert!(lines(&u).is_empty(), "{:?}", lines(&u));
    let (v, _clock) = only(Part::Startup);
    v.set_enabled(false);
    startup_figure(&v, process_start);
    v.set_enabled(true);
    assert!(
        lines(&v).iter().all(|l| !l.starts_with("process start")),
        "{:?}",
        lines(&v)
    );
}

/// The steps of the two ticks, as the contract lists them (FT-STARTUP and FT-WINOPEN time
/// them at their call sites), and nothing else in the two parts.
#[test]
fn the_two_ticks_hold_the_listed_steps() {
    let table: [(&str, Part, &str); 14] = [
        (
            "startup.before_logs",
            Part::Startup,
            "process start until the logs opened",
        ),
        ("startup.settings", Part::Startup, "settings read"),
        ("startup.qt_app", Part::Startup, "Qt application made"),
        ("startup.devices", Part::Startup, "devices found"),
        ("startup.drivers", Part::Startup, "output drivers opened"),
        ("startup.qml_engine", Part::Startup, "QML engine made"),
        ("startup.main_window", Part::Startup, "main window loaded"),
        (
            "startup.first_frame",
            Part::Startup,
            "main window's first frame",
        ),
        ("startup.profile", Part::Startup, "profile loaded"),
        (
            "startup.services",
            Part::Startup,
            "control API, OSC and plugins started",
        ),
        ("startup.run", Part::Startup, "Run started"),
        (
            "open.command",
            Part::CallsPerWindowOpen,
            "command to component",
        ),
        ("open.create", Part::CallsPerWindowOpen, "window made"),
        ("open.first_frame", Part::CallsPerWindowOpen, "first frame"),
    ];
    for (id, part, what) in table {
        let step = step_of(id).expect(id);
        assert_eq!((step.part, step.what), (part, what), "{id}");
    }
    for part in [Part::Startup, Part::CallsPerWindowOpen] {
        assert_eq!(
            STEPS.iter().filter(|s| s.part == part).count(),
            table.iter().filter(|row| row.1 == part).count(),
            "{part:?} holds only the listed steps"
        );
    }
}

/// `trace.set {rows}` and `trace.on {category}` name the two ticks; the Response Times row's
/// own tick takes all nine.
#[test]
fn the_two_ticks_are_set_by_name() {
    let (t, _clock) = tracer();
    assert!(t.set_category("response-times/calls-per-window-open", true));
    assert!(t.set_category("response-times/startup", true));
    assert_eq!(
        t.response_ticked(),
        [Part::CallsPerWindowOpen, Part::Startup]
    );
    assert_eq!(Part::from_key("startup"), Some(Part::Startup));
    assert_eq!(Part::Startup.name(), "Startup");
    assert_eq!(Part::CallsPerWindowOpen.name(), "Calls per window open");
    assert!(t.set_category("response-times", true));
    assert_eq!(t.response_ticked().len(), 9);
}
