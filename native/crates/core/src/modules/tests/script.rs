// SPDX-License-Identifier: GPL-3.0-only

//! A script's vJoy goes through the output module; held buttons and hats.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::notices::tracing_rig;
use super::output::{rig, Rig};
use crate::event::{HatDirection, InputType};
use crate::modules::ScriptVJoy;
use crate::output::{VJoyHold, VJoyWrite, VJoyWriter};
use crate::sync::lock;
use crate::trace;

// test_output_guards.py: test_script_axis_lookup_unclaimed_opens_no_device,
// test_linear_axis_write_claimed_is_sent; ScriptVJoy reads and writes go through the
// output module.
#[test]
fn the_script_vjoy_goes_through_the_output_module() {
    let r = rig("script-vjoy");
    let (vjoy, failures) = script_vjoy(&r);
    // Not running: a write is blocked and a read is neutral.
    let button = vjoy.device(1).button(1);
    button.set_pressed(true);
    assert!(!button.is_pressed());
    assert!(lock(&r.devices.writes).is_empty());
    r.module.run_started(r.scope.clone());
    button.set_pressed(true);
    assert!(button.is_pressed());
    // Unclaimed: blocked; the linear lookup of an unclaimed device opens nothing.
    vjoy.device(1).button(7).set_pressed(true);
    assert!(!vjoy.device(1).button(7).is_pressed());
    let opened = *lock(&r.devices.acquired);
    let axis = vjoy.device(2).axis(None, Some(1));
    axis.set_value(0.5);
    assert_eq!(axis.value(), 0.0);
    assert_eq!(*lock(&r.devices.acquired), opened);
    // By place in the axis list: the first axis is id 1, claimed.
    let first = vjoy.device(1).axis(None, Some(1));
    first.set_value(0.5);
    assert_eq!(
        *lock(&r.devices.writes).last().unwrap(),
        (1, VJoyWrite::Axis(1, 0.5))
    );
    // The third place is axis 6, not claimed: blocked.
    vjoy.device(1).axis(None, Some(3)).set_value(0.5);
    assert_eq!(lock(&r.devices.writes).len(), 2);
    vjoy.device(1).hat(1).set_direction(HatDirection::North);
    assert_eq!(vjoy.device(1).hat(1).direction(), HatDirection::Center);
    assert!(
        lock(&failures).is_empty(),
        "blocked or missing is no driver failure"
    );
}

pub(super) type Failures = Arc<Mutex<Vec<String>>>;

/// A script's vJoy object and the driver failures it told.
pub(super) fn script_vjoy(r: &Rig) -> (ScriptVJoy, Failures) {
    let failures = Failures::default();
    let sink = Arc::clone(&failures);
    let vjoy = ScriptVJoy::new(
        r.module.clone(),
        Arc::new(move |reason| lock(&sink).push(reason)),
    );
    (vjoy, failures)
}

// 114 (06 Q10): a script's read or write tells a driver that can't open the device or
// refuses a write; a device in use by another program, one the driver doesn't list and an
// unclaimed output don't.
#[test]
fn a_script_is_told_only_of_a_failing_vjoy_driver() {
    let button = InputType::JoystickButton;
    let mut r = rig("script-failure");
    let (vjoy, failures) = script_vjoy(&r);
    let told = || std::mem::take(&mut *lock(&failures));
    *lock(&r.devices.failing) = Some("broken".into());
    r.module.run_started(r.scope.clone());
    let reason = "vJoy 1 unavailable: broken".to_owned();
    assert!(!vjoy.device(1).button(1).is_pressed());
    assert_eq!(told(), std::slice::from_ref(&reason), "a read");
    vjoy.device(1).button(1).set_pressed(true);
    assert_eq!(told(), std::slice::from_ref(&reason), "a write");
    vjoy.device(1).axis(None, Some(1));
    assert_eq!(
        told(),
        std::slice::from_ref(&reason),
        "an axis by its place"
    );
    assert_eq!(r.module.vjoy_failure(1, button, 1), Some(reason));
    assert_eq!(r.module.vjoy_failure(1, button, 7), None, "not claimed");
    vjoy.device(1).button(7).set_pressed(true);
    // Turned off in the vJoy configuration: missing.
    lock(&r.devices.driver_off).insert(1);
    assert_eq!(r.module.vjoy_failure(1, button, 1), None);
    vjoy.device(1).button(1).set_pressed(true);
    lock(&r.devices.driver_off).clear();
    assert!(told().is_empty());
    // It opens again: nothing to tell; then the driver refuses a write.
    *lock(&r.devices.failing) = None;
    r.clock.step(Duration::from_secs(60));
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    assert!(vjoy.device(1).button(1).is_pressed());
    assert!(told().is_empty());
    *lock(&r.devices.failing) = Some("refused".into());
    vjoy.device(1).button(1).set_pressed(false);
    assert_eq!(told(), ["refused".to_owned()]);
    // Turned off in the vJoy configuration while the program holds it: the refused write
    // is a missing device, not a failing driver.
    lock(&r.devices.driver_off).insert(1);
    vjoy.device(1).button(1).set_pressed(true);
    assert!(told().is_empty(), "turned off while held");
    lock(&r.devices.driver_off).clear();
    r.module.run_stopped();
    // A failed open, then another program takes the device: in use, not failing.
    *lock(&r.devices.failing) = Some("broken".into());
    r.module.run_started(r.scope.clone());
    r.clock.step(Duration::from_secs(60));
    vjoy.device(1).button(1).set_pressed(true);
    assert_eq!(told().len(), 1, "a failed open is told");
    lock(&r.devices.busy).insert(1);
    assert_eq!(r.module.vjoy_failure(1, button, 1), None, "held elsewhere");
    lock(&r.devices.busy).clear();
    r.module.run_stopped();
    // In use by another program: it keeps its own message.
    *lock(&r.devices.failing) = None;
    lock(&r.devices.busy).insert(1);
    r.module.run_started(r.scope.clone());
    vjoy.device(1).button(1).set_pressed(true);
    assert!(!vjoy.device(1).button(1).is_pressed());
    assert!(told().is_empty());
    assert!(r.module.vjoy_busy_told(1));
}

// D1: the output module counts who holds a button; a script's release lets go at once and
// a holder's later release then changes nothing; no hold outlives the devices' release.
#[test]
fn a_held_button_lets_go_with_its_last_holder_or_a_script() {
    let mut r = rig("button-holds");
    let (vjoy, _) = script_vjoy(&r);
    r.module.run_started(r.scope.clone());
    let script = vjoy.device(1).button(1);
    assert!(r.module.hold_vjoy_button(1, 1, 10, true));
    assert!(r.module.hold_vjoy_button(1, 1, 11, true));
    assert!(r.module.hold_vjoy_button(1, 2, 10, true), "its own count");
    assert!(r.module.hold_vjoy_button(1, 1, 10, false));
    assert!(script.is_pressed(), "11 still holds it");
    assert!(r.module.hold_vjoy_button(1, 1, 11, false));
    assert!(!script.is_pressed());
    assert!(vjoy.device(1).button(2).is_pressed());
    // The script lets go, then presses: the holder's release is past.
    r.module.hold_vjoy_button(1, 1, 10, true);
    script.set_pressed(false);
    assert!(!script.is_pressed());
    script.set_pressed(true);
    r.module.hold_vjoy_button(1, 1, 10, false);
    assert!(script.is_pressed());
    // A press that wasn't written holds nothing.
    *lock(&r.devices.failing) = Some("refused".into());
    assert!(!r.module.hold_vjoy_button(1, 1, 12, true));
    *lock(&r.devices.failing) = None;
    r.module.hold_vjoy_button(1, 1, 10, true);
    r.module.hold_vjoy_button(1, 1, 10, false);
    assert!(!script.is_pressed());
    // The vJoy devices changed: released, with every hold.
    r.module.hold_vjoy_button(1, 1, 10, true);
    r.module.reset_vjoy();
    r.module.hold_vjoy_button(1, 1, 11, true);
    r.module.hold_vjoy_button(1, 1, 11, false);
    assert!(!script.is_pressed());
}

// 05 S185, S186, 06 S195: the output module holds hat directions and axis ends from
// buttons: two cardinal neighbours give the diagonal, a release returns to what is still
// held, a script's write overrules, and no hold outlives Stop's forgetting.
#[test]
fn hat_directions_and_axis_ends_held_by_buttons() {
    let mut r = rig("value-holds");
    let (vjoy, _) = script_vjoy(&r);
    r.module.run_started(r.scope.clone());
    // The fake device lists no hats, so a hat reads centred: check what is written.
    let hat = vjoy.device(1).hat(1);
    let last = |r: &Rig| lock(&r.devices.writes).last().cloned();
    let wrote = |d: HatDirection| Some((1, VJoyWrite::Hat(1, d)));
    let north = VJoyHold::Hat(1, HatDirection::North);
    let east = VJoyHold::Hat(1, HatDirection::East);
    assert!(r.module.hold_vjoy_value(1, north, 10, true));
    assert_eq!(last(&r), wrote(HatDirection::North));
    assert!(r.module.hold_vjoy_value(1, east, 11, true));
    assert_eq!(last(&r), wrote(HatDirection::NorthEast));
    assert!(r.module.hold_vjoy_value(1, north, 10, false));
    assert_eq!(last(&r), wrote(HatDirection::East));
    assert!(r.module.hold_vjoy_value(1, east, 11, false));
    assert_eq!(last(&r), wrote(HatDirection::Center));
    // A script's write overrules: the holder's release changes nothing.
    r.module.hold_vjoy_value(1, north, 10, true);
    hat.set_direction(HatDirection::South);
    assert_eq!(last(&r), wrote(HatDirection::South));
    let writes = lock(&r.devices.writes).len();
    r.module.hold_vjoy_value(1, north, 10, false);
    assert_eq!(
        lock(&r.devices.writes).len(),
        writes,
        "the release wrote nothing"
    );
    // An axis end; Stop (and Pause) forget the holds: the forgotten one is not returned to.
    // (Checked by what is written, as for the hat: the fake device reads nothing back.)
    let axis_at = |r: &Rig| match lock(&r.devices.writes).last() {
        Some((1, VJoyWrite::Axis(1, v))) => Some(*v),
        _ => None,
    };
    r.module
        .hold_vjoy_value(1, VJoyHold::Axis(1, 1.0), 10, true);
    assert_eq!(axis_at(&r), Some(1.0));
    r.module.forget_vjoy_holds();
    r.module
        .hold_vjoy_value(1, VJoyHold::Axis(1, -1.0), 11, true);
    assert_eq!(axis_at(&r), Some(-1.0));
    r.module
        .hold_vjoy_value(1, VJoyHold::Axis(1, -1.0), 11, false);
    assert_eq!(
        axis_at(&r),
        Some(0.0),
        "back to the middle, not to the forgotten +1"
    );
}

// trace.output: the last value written is kept for buttons too (a bool is a number in
// Python), not for hats.
#[test]
fn the_trace_keeps_the_last_button_written() {
    let (mut r, tracer, _) = tracing_rig("trace-button-last");
    r.module.run_started(r.scope.clone());
    r.module.write_vjoy(1, VJoyWrite::Button(2, true));
    assert_eq!(
        tracer.last_written(1, trace::Kind::Button, 2).unwrap().0,
        1.0
    );
    r.module.write_vjoy(1, VJoyWrite::Button(2, false));
    assert_eq!(
        tracer.last_written(1, trace::Kind::Button, 2).unwrap().0,
        0.0
    );
    r.module
        .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::North));
    assert!(tracer.last_written(1, trace::Kind::Hat, 1).is_none());
}
