// SPDX-License-Identifier: GPL-3.0-only

//! Dispatching an event to the binding of the current mode.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::{
    action, axis, button, connects, factory, linked, profile, recorder, root, seen,
    two_mode_profile, wiring, MODES,
};
use crate::error::Result;
use crate::event::{Event, InputValue, ModeType, Value};
use crate::profile_xml::Element;
use crate::trace::{self, Tracer};
use crate::wiring::{
    Action, ActionContext, Activation, ActivationMode, BuildContext, Request, Wiring,
};

#[test]
fn dispatch_reaches_the_binding_of_the_current_mode() {
    let mut w = wiring(&two_mode_profile(), "Default");
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    assert_eq!(seen(), ["parent true Native", "parent false Native"]);
    w.process_event(button(9, true));
    assert!(seen().is_empty());
}

/// 01 S179: an event the pump stamped, handled by the wiring, gives the driver-to-emit,
/// queue-wait, gate-to-wiring and actions hops in the 10 s TIMING line; an unstamped
/// event counts nowhere.
#[test]
fn process_event_feeds_the_timing_probes() {
    use crate::trace_timing::{counter, RxStamp};
    let clock = crate::clock::VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock.clone()), None);
    tracer.set_timing(true);
    tracer.set_enabled(true);
    let mut w = wiring(&two_mode_profile(), "Default");
    w.set_tracer(tracer.clone());
    let mut stamped = button(1, true);
    let t0 = counter();
    stamped.t_rx = Some(RxStamp(t0, t0 + 500_000));
    w.process_event(stamped);
    w.process_event(button(2, true)); // not stamped by the pump
    assert_eq!(seen(), ["parent true Native", "base true Native"]);
    clock.step(Duration::from_secs(10));
    let lines: Vec<String> = tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == trace::TIMING)
        .map(|l| l.detail)
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains(" 10 s: 1 events (1 devices) · driver to emit median 0.50 ms"));
    for hop in ["hand-over", "gate to wiring", "actions"] {
        assert!(lines[0].contains(hop), "{hop}: {}", lines[0]);
    }
    // Timing off: the same call leaves no trace.
    tracer.set_timing(false);
    let before = tracer.lines().len();
    w.process_event(button(1, false));
    clock.step(Duration::from_secs(20));
    assert_eq!(tracer.lines().len(), before);
}

#[test]
fn a_press_only_action_does_not_wait_for_the_release() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Other", "1", "r2", ""),
        ],
        &[
            root("r1", &["a1"]),
            root("r2", &["a2"]),
            recorder("a1", "press", "press"),
            recorder("a2", "other", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Other".into()));
    w.process_event(button(1, false));
    assert_eq!(seen(), ["press true Native", "other false Native"]);
}

/// 16 S17, 05 S80: a value changer passes its changed value only along its `out` point; a box
/// beside it gets the value as it came. Fails on the old code: the list passed the changed value
/// to every action after it.
#[test]
fn a_changed_value_goes_only_along_the_out_point() {
    let p = profile(
        &[("axis", "Default", "1", "r1", "")],
        &[
            root("r1", &["a1", "d", "a2"]),
            recorder("a1", "before", "both"),
            linked(action("d", "doubler", &[]), &connects("d", "out", &["a3"])),
            recorder("a2", "beside", "both"),
            recorder("a3", "after", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(axis(1, 0.25));
    assert_eq!(
        seen(),
        [
            "before 0.25 Native",
            "after 0.5 Native",
            "beside 0.25 Native"
        ]
    );
}

/// 16 S40, S49: while paused, a press runs only the bindings with a box that keeps running
/// (here a kind the registry marks so); Resume runs the others again.
#[test]
fn paused_runs_only_the_bindings_with_a_box_that_keeps_running() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
        ],
        &[
            root("r1", &["a1"]),
            root("r2", &["a2"]),
            recorder("a1", "normal", "both"),
            action(
                "a2",
                "pause-resume",
                &[("label", "resume"), ("activation-mode", "both")],
            ),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.apply(Request::Pause);
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    assert_eq!(seen(), ["resume true Native"]);
    w.apply(Request::Resume);
    w.process_event(button(1, true));
    assert_eq!(seen(), ["normal true Native"]);
}

#[test]
fn a_panicking_action_does_not_stop_the_others() {
    struct Boom;
    impl Action for Boom {
        fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
            panic!("boom");
        }
    }
    fn build_boom(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Boom)))
    }
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "1", "r2", ""),
        ],
        &[
            root("r1", &["b"]),
            root("r2", &["a"]),
            action("b", "boom", &[]),
            recorder("a", "after", "both"),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("boom", build_boom);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["after true Native"]);
}

#[test]
fn activation_foreign_runs_only_the_ending_value_of_both() {
    let mut a = Activation::new(ActivationMode::Both);
    assert!(a.should_execute(
        &Value::new(InputValue::Button(true), ModeType::Native),
        false
    ));
    assert!(a.awaiting_end());
    let release = Value::new(InputValue::Button(false), ModeType::Foreign);
    assert!(a.should_execute(&release, false));
    assert!(!a.awaiting_end());
    let press = Value::new(InputValue::Button(true), ModeType::Foreign);
    assert!(!a.should_execute(&press, false));
    let axis = Value::new(InputValue::Axis(0.3), ModeType::Foreign);
    assert!(!a.should_execute(&axis, false));
    let mut r = Activation::new(ActivationMode::Release);
    assert!(!r.should_execute(&release, false));
}
