// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy notices and the trace of a vJoy write.

use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::output::{rig, Rig};
use super::{temp_folder, STICK};
use crate::clock::VirtualClock;
use crate::event::{HatDirection, InputId, InputType};
use crate::modules::{GateSources, InputModules, Notice, WriteOutcome, UUID_OSC};
use crate::output::{VJoyWrite, VJoyWriter, XboxTarget, XboxValue, XboxWriter};
use crate::sync::lock;
use crate::trace::{self, Tracer};

// ---- Notices, trace lines, linear axis ----

pub(super) fn collect_notices(r: &Rig) -> Arc<Mutex<Vec<Notice>>> {
    let notices = Arc::new(Mutex::new(Vec::new()));
    let sink = notices.clone();
    r.module
        .set_notice_sink(Arc::new(move |n: &Notice| lock(&sink).push(n.clone())));
    notices
}

pub(super) fn errors(notices: &Arc<Mutex<Vec<Notice>>>) -> Vec<(String, String)> {
    lock(notices)
        .iter()
        .filter_map(|n| match n {
            Notice::Error { title, detail } => Some((title.clone(), detail.clone())),
            Notice::CantSendChanged => None,
        })
        .collect()
}

// test_device_fixes.py: test_busy_vjoy_is_told_once_and_retried_every_few_seconds,
// test_a_new_run_tells_again.
#[test]
fn a_busy_vjoy_is_told_once_per_run() {
    let mut r = rig("busy-notice");
    let notices = collect_notices(&r);
    lock(&r.devices.busy).insert(1);
    r.module.run_started(r.scope.clone());
    for _ in 0..50 {
        assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    }
    let told = errors(&notices);
    assert_eq!(
        told,
        vec![(
            "vJoy 1 is in use by another program.".to_owned(),
            "Its outputs won't move until that program lets it go.".to_owned()
        )]
    );
    r.module.run_stopped();
    r.scope.stop();
    r.scope.begin();
    r.module.run_started(r.scope.clone());
    assert_eq!(errors(&notices).len(), 2, "a new Run tells again");
}

// test_device_fixes.py::test_other_vjoy_failures_are_not_called_in_use: no window notice.
#[test]
fn other_failures_send_no_error_notice() {
    let r = rig("fail-notice");
    let notices = collect_notices(&r);
    r.module.run_started(r.scope.clone());
    assert!(errors(&notices).is_empty());
}

// output._open_vjoy / clear_blocked_log (06 S47): a vJoy the driver turned off sends the
// can't-send notice once, again when it is back on, and at Stop.
#[test]
fn a_turned_off_vjoy_sends_the_cant_send_notice() {
    let mut r = rig("off-notice");
    r.module.run_started(r.scope.clone());
    lock(&r.devices.driver_off).insert(2);
    let notices = collect_notices(&r);
    r.module.run_started(r.scope.clone());
    r.module.run_stopped();
    lock(&notices).clear();
    // vJoy 1: claimed, the driver turns it off before the first write of this Run.
    r.scope.stop();
    r.scope.begin();
    r.module.run_started(r.scope.clone());
    r.module.run_stopped();
    r.module.run_started(r.scope.clone());
    lock(&r.devices.driver_off).insert(1);
    r.module.run_stopped();
    lock(&notices).clear();
    r.module.run_started(r.scope.clone());
    let count = |notices: &Arc<Mutex<Vec<Notice>>>| {
        lock(notices)
            .iter()
            .filter(|n| **n == Notice::CantSendChanged)
            .count()
    };
    // run_started refreshes (one notice) and finds vJoy 1 off (one more, once).
    assert_eq!(count(&notices), 2);
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert_eq!(count(&notices), 2, "said once");
    assert!(matches!(
        r.module.write_vjoy_outcome(1, VJoyWrite::Button(1, true)),
        WriteOutcome::Missing(m) if m == "vJoy 1 is not available"
    ));
    lock(&r.devices.driver_off).clear();
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert_eq!(count(&notices), 3, "back on");
    lock(&r.devices.driver_off).insert(1);
    r.module.run_stopped();
    r.clock.step(Duration::from_secs(10));
}

// output.refresh / notify_cant_send: the claim cache is dropped and the notice goes out.
#[test]
fn refresh_and_notify_send_the_cant_send_notice() {
    let r = rig("refresh-notice");
    let notices = collect_notices(&r);
    r.module.refresh();
    r.module.notify_cant_send();
    assert_eq!(
        *lock(&notices),
        vec![Notice::CantSendChanged, Notice::CantSendChanged]
    );
    // A read never sends one.
    r.module.vjoy_claim(1);
    assert_eq!(lock(&notices).len(), 2);
}

pub(super) fn tracing_rig(tag: &str) -> (Rig, Tracer, trace::DeviceKey) {
    let r = rig(tag);
    let tracer = Tracer::new(Arc::new(r.clock.clone()), None);
    r.module.trace_tap().set_tracer(tracer.clone());
    let device = trace::parse_uuid(STICK).unwrap();
    tracer.set_tick(device, trace::Kind::Button, 5, true);
    tracer.set_enabled(true);
    (r, tracer, device)
}

pub(super) fn lines_of(tracer: &Tracer, point: &str) -> Vec<(String, String)> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == point)
        .map(|l| (l.control, l.detail))
        .collect()
}

// test_trace_taps_in.py / trace.output: the OUTPUT and BLOCKED lines follow a ticked input.
#[test]
fn a_vjoy_write_is_traced_for_a_ticked_input() {
    let (mut r, tracer, device) = tracing_rig("trace-output");
    r.module.run_started(r.scope.clone());
    trace::begin_input(device, trace::Kind::Button, 5);
    r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.5));
    r.module.write_vjoy(1, VJoyWrite::Axis(6, 0.5));
    r.module.write_vjoy(1, VJoyWrite::Button(2, true));
    r.module.write_vjoy(1, VJoyWrite::Button(7, true));
    r.module
        .write_vjoy(1, VJoyWrite::Hat(5, HatDirection::North));
    trace::end_input();
    assert_eq!(
        lines_of(&tracer, trace::OUTPUT),
        vec![
            (
                format!("{STICK} Button 5"),
                "vJoy 1 axis X = +0.500 · written".to_owned()
            ),
            (
                format!("{STICK} Button 5"),
                "vJoy 1 Button 2 = True · written".to_owned()
            ),
        ]
    );
    assert_eq!(
        lines_of(&tracer, trace::BLOCKED),
        vec![
            (
                format!("{STICK} Button 5"),
                "vJoy 1 axis Z Rotation = +0.500 · blocked (not claimed by the vJoy 1 module)"
                    .to_owned()
            ),
            (
                format!("{STICK} Button 5"),
                "vJoy 1 Button 7 = True · blocked (not claimed by the vJoy 1 module)".to_owned()
            ),
            (
                format!("{STICK} Button 5"),
                "vJoy 1 Hat 5 = HatDirection.North · missing (vJoy 1 has no hat 5)".to_owned()
            ),
        ]
    );
    // No input being handled: nothing is traced.
    let before = tracer.lines().len();
    r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.25));
    assert_eq!(tracer.lines().len(), before);
    // The app's names for the control column.
    r.module
        .trace_tap()
        .set_labeler(Arc::new(|_, kind, n| format!("Stick {} {n}", kind.text())));
    trace::begin_input(device, trace::Kind::Button, 5);
    r.module.write_vjoy(1, VJoyWrite::Button(1, false));
    trace::end_input();
    assert_eq!(
        lines_of(&tracer, trace::OUTPUT).last().unwrap().0,
        "Stick Button 5"
    );
}

// 06 S86, 09 S166, G-OSC65: an Xbox write is traced like a vJoy one: OUTPUT when written,
// BLOCKED when not sent (no Run, a pad off in Xbox Setup). Fails on the old code:
// `write_xbox_value` made no trace call, so neither list had an Xbox line.
#[test]
fn an_xbox_write_is_traced_for_a_ticked_input() {
    let (mut r, tracer, device) = tracing_rig("trace-xbox");
    trace::begin_input(device, trace::Kind::Button, 5);
    assert!(!r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    r.module.run_started(r.scope.clone());
    assert!(r
        .module
        .write_xbox(1, XboxTarget::LeftStickX, XboxValue::Axis(0.5)));
    assert!(!r
        .module
        .write_xbox(2, XboxTarget::A, XboxValue::Button(true)));
    trace::end_input();
    let control = format!("{STICK} Button 5");
    assert_eq!(
        lines_of(&tracer, trace::OUTPUT),
        vec![(
            control.clone(),
            "Xbox 360 Controller left_stick_x = +0.500 · written".to_owned()
        )]
    );
    assert_eq!(
        lines_of(&tracer, trace::BLOCKED),
        vec![
            (
                control.clone(),
                "Xbox 360 Controller a = True · blocked (not running)".to_owned()
            ),
            (
                control,
                "Xbox 360 2 a = True · blocked (Xbox 360 2 is off in Xbox Setup)".to_owned()
            ),
        ]
    );
    // No input being handled: nothing is traced.
    let before = tracer.lines().len();
    assert!(r
        .module
        .write_xbox(1, XboxTarget::B, XboxValue::Button(true)));
    assert_eq!(tracer.lines().len(), before);
}

// 01 S179: the first output write after an event's dispatch ends its end-to-end time;
// the next writes of the same event add nothing.
#[test]
fn the_first_output_write_ends_the_end_to_end_hop() {
    use crate::event::{Event, InputId, InputType, InputValue};
    use crate::trace_timing::{counter, RxStamp};
    let (mut r, tracer, _) = tracing_rig("timing-output");
    tracer.set_timing(true);
    r.module.run_started(r.scope.clone());
    let mut e = Event::new(
        InputType::JoystickButton,
        InputId::Index(5),
        STICK,
        InputValue::Button(true),
    );
    let t0 = counter();
    e.t_rx = Some(RxStamp(t0, t0 + 1_000));
    tracer.timing_dispatch(&e);
    tracer.timing_begin(&e);
    r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.5));
    r.module.write_vjoy(1, VJoyWrite::Button(2, true));
    tracer.timing_end();
    r.clock.step(Duration::from_secs(10));
    let line = lines_of(&tracer, trace::TIMING).remove(0).1;
    assert!(line.contains("end to end median"), "{line}");
    assert!(line.contains("1 events"), "{line}");
}

// test_trace_additions.py::test_a_keep_alive_reset_writes_an_output_trace_line.
#[test]
fn a_keep_alive_reset_is_traced() {
    let (r, tracer, _) = tracing_rig("trace-keep-alive");
    r.module.set_keep_alive(true);
    r.module.run_started(r.scope.clone());
    let token = lock(&r.module.state).keep_alive[&1].0;
    r.clock.step(Duration::from_secs(60));
    r.module.keep_alive_check(1, token);
    assert_eq!(
        lines_of(&tracer, trace::OUTPUT),
        vec![(
            "vjoy 1".to_owned(),
            "vJoy 1 keep-alive reset (idle 60 s)".to_owned()
        )]
    );
}

// test_trace_rest_on_stop.py::test_stop_rest_is_not_out_of_step: the rest on Stop counts
// as written.
#[test]
fn stop_rests_the_trace_of_released_devices() {
    let (mut r, tracer, device) = tracing_rig("trace-rested");
    r.module.run_started(r.scope.clone());
    trace::begin_input(device, trace::Kind::Button, 5);
    r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.913));
    trace::end_input();
    assert_eq!(
        tracer.last_written(1, trace::Kind::Axis, 1).unwrap().0,
        0.913
    );
    r.module.run_stopped();
    assert_eq!(tracer.last_written(1, trace::Kind::Axis, 1).unwrap().0, 0.0);
}

// test_trace_taps_in.py::test_an_unclaimed_ticked_input_is_traced_as_dropped.
#[test]
fn an_unclaimed_ticked_input_is_traced_as_dropped() {
    let base = temp_folder("trace-dropped");
    let modules = InputModules::new();
    modules.reload(&base, &GateSources::default(), None);
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(
            SystemTime::UNIX_EPOCH,
            Duration::from_secs(1000),
        )),
        None,
    );
    modules.trace_tap().set_tracer(tracer.clone());
    let device = trace::parse_uuid(STICK).unwrap();
    tracer.set_tick(device, trace::Kind::Button, 5, true);
    tracer.set_enabled(true);
    let button = |n| InputId::Index(n);
    assert!(!modules.forward_joystick(STICK, InputType::JoystickButton, &button(5)));
    assert!(!modules.forward_joystick(STICK, InputType::JoystickButton, &button(6)));
    assert!(modules.forward_joystick(UUID_OSC, InputType::JoystickButton, &button(5)));
    assert_eq!(
        lines_of(&tracer, trace::WIRING),
        vec![(
            format!("{STICK} Button 5"),
            "not claimed, dropped".to_owned()
        )]
    );
    let _ = fs::remove_dir_all(&base);
}

// test_output_guards.py: test_linear_axis_write_unclaimed_opens_no_device,
// test_linear_axis_write_claimed_is_sent.
#[test]
fn a_linear_axis_write_opens_a_device_only_for_a_claimed_axis() {
    let r = rig("linear");
    r.module.run_started(r.scope.clone());
    let opened = *lock(&r.devices.acquired);
    assert!(
        !r.module.write_vjoy_axis_linear(2, 1, 0.5),
        "vJoy 2 claims nothing"
    );
    assert_eq!(*lock(&r.devices.acquired), opened);
    assert_eq!(r.module.linear_axis_id(2, 1), None);
    // vJoy 1 claims axis 1 only; its axes are 1, 2, 6.
    assert_eq!(r.module.linear_axis_id(1, 3), Some(6));
    assert_eq!(r.module.linear_axis_id(1, 4), None);
    assert!(r.module.write_vjoy_axis_linear(1, 1, 0.5));
    assert!(
        !r.module.write_vjoy_axis_linear(1, 3, 0.5),
        "axis 6 is not claimed"
    );
    assert_eq!(*lock(&r.devices.writes), vec![(1, VJoyWrite::Axis(1, 0.5))]);
}

// test_vjoy_keep_alive_option.py: a device held when the option is turned on arms its
// keep-alive at its next write (Python re-arms on every open call).
#[test]
fn the_option_turned_on_mid_run_arms_at_the_next_write() {
    let mut r = rig("keep-mid");
    r.module.run_started(r.scope.clone());
    r.module.set_keep_alive(true);
    assert!(r.module.keep_alive_armed().is_empty());
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert_eq!(r.module.keep_alive_armed(), vec![1]);
    r.module.write_vjoy(1, VJoyWrite::Button(1, false));
    assert_eq!(lock(&r.host.delays).len(), 1, "one timer per device");
}
