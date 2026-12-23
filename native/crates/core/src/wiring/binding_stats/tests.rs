// SPDX-License-Identifier: GPL-3.0-only

//! The binding counters (06 S197). Every case fails on the old code: `binding_stats` did not
//! exist, so nothing counted binding runs.

use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::clock::VirtualClock;

const STICK: &str = "{11111111-2222-3333-4444-555555555555}";
const PEDALS: &str = "{66666666-7777-8888-9999-000000000000}";

fn binding(control: &str) -> BindingId {
    BindingId {
        device: STICK.into(),
        control: control.into(),
        mode: "Default".into(),
        n: 0,
    }
}

fn press(device: &str) -> EventSeen {
    EventSeen {
        t_ms: 0,
        device: device.into(),
        device_name: "Stick".into(),
        kind: "button".into(),
        index: 1,
        value: 1.0,
        keyboard: false,
    }
}

fn counters() -> (VirtualClock, Arc<BindingStats>) {
    let clock = VirtualClock::starting_now();
    let stats = BindingStats::new(Arc::new(clock.clone()));
    (clock, stats)
}

fn all() -> Vec<BindingId> {
    vec![
        binding("button 1"),
        binding("button 2"),
        binding("button 3"),
    ]
}

/// One press of `button`: the event heard, then the binding run.
fn pressed(stats: &BindingStats, button: &BindingId) {
    stats.event(&press(&button.device));
    stats.binding_ran(button);
}

#[test]
fn before_start_nothing_is_counted() {
    let (_clock, stats) = counters();
    pressed(&stats, &binding("button 1"));
    stats.dropped(STICK, "paused");
    let got = stats.read();
    assert!(!got.counting);
    assert_eq!(got.since, None);
    assert!(got.bindings.is_empty() && got.devices.is_empty() && got.never_ran.is_empty());
}

#[test]
fn one_button_pressed_three_times_counts_three_and_the_others_never_ran() {
    let (_clock, stats) = counters();
    stats.start(all()).unwrap();
    for _ in 0..3 {
        pressed(&stats, &binding("button 1"));
    }
    let got = stats.read();
    assert!(got.counting);
    assert_eq!(got.bindings.len(), 1);
    assert_eq!(got.bindings[0].binding, binding("button 1"));
    assert_eq!(got.bindings[0].runs, 3);
    assert_eq!(
        got.never_ran,
        vec![binding("button 2"), binding("button 3")]
    );
    stats.stop();
}

#[test]
fn each_device_counts_events_heard_and_dropped() {
    let (_clock, stats) = counters();
    stats.start(all()).unwrap();
    stats.event(&press(STICK));
    stats.event(&press(STICK));
    stats.event(&press(PEDALS));
    stats.dropped(PEDALS, "no binding");
    stats.dropped(PEDALS, "no binding");
    stats.dropped(STICK, "paused");
    let got = stats.read();
    let counts: Vec<(&str, u64, u64)> = got
        .devices
        .iter()
        .map(|d| (d.device.as_str(), d.heard, d.dropped))
        .collect();
    assert_eq!(counts, vec![(STICK, 2, 1), (PEDALS, 1, 2)]);
    stats.stop();
}

#[test]
fn the_last_run_is_the_time_of_the_newest_run() {
    let (clock, stats) = counters();
    stats.start(all()).unwrap();
    pressed(&stats, &binding("button 2"));
    let first = stats.read().bindings[0].last_run;
    clock.step(Duration::from_secs(90));
    pressed(&stats, &binding("button 2"));
    let got = stats.read();
    assert_eq!(got.bindings[0].runs, 2);
    assert_eq!(
        got.bindings[0].last_run.duration_since(first).unwrap(),
        Duration::from_secs(90)
    );
    assert_eq!(got.since.unwrap(), first);
    stats.stop();
}

#[test]
fn stop_ends_counting_and_keeps_the_counts() {
    let (_clock, stats) = counters();
    stats.start(all()).unwrap();
    pressed(&stats, &binding("button 1"));
    stats.stop();
    pressed(&stats, &binding("button 1"));
    stats.event(&press(STICK));
    let got = stats.read();
    assert!(!got.counting);
    assert_eq!(got.ended, Some(Ended::Stopped));
    assert_eq!(got.ends_at, None);
    assert_eq!(got.bindings[0].runs, 1);
    assert_eq!(got.devices[0].heard, 1);
    stats.stop();
}

#[test]
fn a_second_start_while_counting_is_refused_and_a_start_after_stop_begins_again() {
    let (_clock, stats) = counters();
    stats.start(all()).unwrap();
    pressed(&stats, &binding("button 1"));
    assert_eq!(stats.start(all()), Err(AlreadyCounting));
    assert_eq!(stats.read().bindings[0].runs, 1);
    stats.stop();
    stats.start(all()).unwrap();
    let got = stats.read();
    assert!(got.counting && got.bindings.is_empty());
    assert_eq!(got.never_ran.len(), 3);
    stats.stop();
}

#[test]
fn counting_ends_by_itself_after_the_limit() {
    let (clock, stats) = counters();
    stats.start(all()).unwrap();
    let ends = stats.read().ends_at.unwrap();
    assert_eq!(
        ends.duration_since(stats.read().since.unwrap()).unwrap(),
        LIMIT
    );
    clock.step(LIMIT - Duration::from_secs(1));
    assert!(stats.read().counting);
    clock.step(Duration::from_secs(1));
    let got = stats.read();
    assert!(!got.counting);
    assert_eq!(got.ended, Some(Ended::HourPassed));
    pressed(&stats, &binding("button 1"));
    assert!(stats.read().bindings.is_empty());
}

#[test]
fn counting_ends_when_the_profile_stops() {
    let (clock, stats) = counters();
    stats.start(all()).unwrap();
    pressed(&stats, &binding("button 3"));
    stats.run_stopped();
    // Ended at once; the observer is taken out on a timer thread afterwards.
    let got = stats.read();
    assert!(!got.counting);
    assert_eq!(got.ended, Some(Ended::ProfileStopped));
    clock.step(Duration::ZERO);
    pressed(&stats, &binding("button 3"));
    assert_eq!(stats.read().bindings[0].runs, 1);
}
