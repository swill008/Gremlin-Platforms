// SPDX-License-Identifier: GPL-3.0-only

//! The wiring trace line and the Input Monitor.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::{
    action, button, profile, recorder, root, seen, seen_input, two_mode_profile, wiring, MODES,
    STICK,
};
use crate::event::Event;
use crate::modules::TraceTap;
use crate::sync::lock;
use crate::trace::{self, Tracer};
use crate::wiring::{MonitorAction, MonitorBinding, MonitorTap, Request, Wiring};

/// The Input Monitor tap's records: (event, bindings, paused).
#[derive(Default)]
pub(super) struct Tap(Mutex<Vec<(Event, Vec<MonitorBinding>, bool)>>, bool);

impl MonitorTap for Tap {
    fn enabled(&self) -> bool {
        self.1
    }

    fn record(&self, event: &Event, callbacks: &[MonitorBinding], paused: bool) {
        lock(&self.0).push((event.clone(), callbacks.to_vec(), paused));
    }
}

/// A wiring over `two_mode_profile` whose Trace tab is on, with `ticked` buttons ticked.
pub(super) fn traced(ticked: &[u32]) -> (Wiring, Tracer) {
    let clock = crate::clock::VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock), None);
    let device = trace::parse_uuid(STICK).unwrap();
    for &id in ticked {
        tracer.set_tick(device, trace::Kind::Button, id, true);
    }
    tracer.set_enabled(true);
    let tap = TraceTap::default();
    tap.set_tracer(tracer.clone());
    let mut w = wiring(&two_mode_profile(), "Default");
    w.set_trace_tap(tap);
    (w, tracer)
}

pub(super) fn wiring_lines(tracer: &Tracer) -> Vec<(String, String)> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == trace::WIRING)
        .map(|l| (l.control, l.detail))
        .collect()
}

/// 02 S95, 01 S147 (TRACE-WIRING-TAP): a ticked control's event writes one WIRING line
/// ("claimed · mode M · ran <actions>") and its actions run with that input current; the
/// input is let go after. Fails on the old code: no line, no current input.
#[test]
fn a_ticked_input_writes_the_wiring_line_and_is_current_while_it_runs() {
    let (mut w, tracer) = traced(&[1]);
    w.process_event(button(1, true));
    let device = trace::parse_uuid(STICK).unwrap();
    assert_eq!(seen_input(), [Some((device, trace::Kind::Button, 1))]);
    assert_eq!(trace::current_input(), None);
    let ran = crate::health::action_name("recorder");
    assert_eq!(
        wiring_lines(&tracer),
        [(
            format!("{STICK} Button 1"),
            format!("claimed · mode Default · ran {ran}")
        )]
    );
}

/// An unticked control writes no WIRING line and no input is current while it runs.
/// (Passes on the old code too: the guard against a line for every input.)
#[test]
fn an_unticked_input_writes_no_wiring_line_and_is_not_current() {
    let (mut w, tracer) = traced(&[1]);
    w.process_event(button(2, true));
    assert_eq!(seen_input(), [None]);
    assert!(wiring_lines(&tracer).is_empty());
    // Tracing off: a ticked control writes nothing either.
    tracer.set_enabled(false);
    w.process_event(button(1, true));
    assert_eq!(seen_input(), [None]);
    assert!(wiring_lines(&tracer).is_empty());
}

/// With no binding the line says so, and a paused Run says "paused" (the old program's wording).
/// Fails on the old code: no line.
#[test]
fn the_wiring_line_names_no_actions_and_paused() {
    let (mut w, tracer) = traced(&[7]);
    w.process_event(button(7, true));
    w.apply(Request::Pause);
    w.process_event(button(7, false));
    assert_eq!(
        wiring_lines(&tracer)
            .into_iter()
            .map(|(_, detail)| detail)
            .collect::<Vec<_>>(),
        [
            "claimed · mode Default · no actions",
            "claimed · mode Default · paused"
        ]
    );
}

#[test]
fn the_input_monitor_sees_each_event_with_its_bindings_actions() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["a1", "v1", "x1"]),
            recorder("a1", "rec", "both"),
            action(
                "v1",
                "map-to-vjoy",
                &[
                    ("vjoy-device-id", "2"),
                    ("vjoy-input-type", "axis"),
                    ("vjoy-input-id", "3"),
                ],
            ),
            action(
                "x1",
                "map-to-xbox",
                &[("xbox-device-id", "1"), ("xbox-target", "Left-Trigger")],
            ),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    let tap = Arc::new(Tap(Mutex::default(), true));
    w.set_monitor(Arc::clone(&tap) as Arc<dyn MonitorTap>);
    w.process_event(button(1, true));
    w.process_event(button(9, true));
    let _ = seen();
    let got = lock(&tap.0);
    assert_eq!(got.len(), 2);
    assert_eq!(
        got[0].1,
        vec![MonitorBinding::Actions(vec![
            MonitorAction {
                tag: "recorder".into(),
                vjoy: None,
                xbox: None
            },
            MonitorAction {
                tag: "map-to-vjoy".into(),
                vjoy: Some((2, 2, 3)),
                xbox: None
            },
            MonitorAction {
                tag: "map-to-xbox".into(),
                vjoy: None,
                xbox: Some((1, "left_trigger".into()))
            },
        ])]
    );
    assert!(!got[0].2, "not paused");
    assert_eq!(got[1].1, Vec::new(), "no bindings");
    // The event is recorded in the current mode.
    assert_eq!(got[0].0.mode, "Default");
}

#[test]
fn the_input_monitor_costs_one_check_while_off() {
    let mut w = wiring(&two_mode_profile(), "Default");
    let tap = Arc::new(Tap(Mutex::default(), false));
    w.set_monitor(Arc::clone(&tap) as Arc<dyn MonitorTap>);
    w.process_event(button(1, true));
    let _ = seen();
    assert!(lock(&tap.0).is_empty());
}
