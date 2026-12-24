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

// ---- Through a running wiring ---------------------------------------------------------------

/// The counters' own stick, so other tests' wirings are told apart.
const COUNTED: &str = "6a6a6a6a-6a6a-4a6a-8a6a-6a6a6a6a6a6a";
/// The stick of a wiring with observers of its own.
const OWN: &str = "7b7b7b7b-7b7b-4b7b-8b7b-7b7b7b7b7b7b";

/// A box that does nothing (a leaf: nothing leaves it).
struct Leaf;

impl crate::wiring::Action for Leaf {
    fn process(
        &mut self,
        _: &crate::event::Event,
        _: &mut crate::event::Value,
        _: &mut crate::wiring::ActionContext<'_>,
    ) -> bool {
        true
    }
}

fn leaf_factory() -> crate::wiring::ActionFactory {
    fn leaf(
        _: &crate::profile_xml::Element,
        _: &crate::wiring::BuildContext<'_>,
    ) -> crate::error::Result<Option<Box<dyn crate::wiring::Action>>> {
        Ok(Some(Box::new(Leaf)))
    }
    let mut f = crate::wiring::ActionFactory::new();
    f.register("leaf", leaf);
    f
}

/// Button 1 of `stick` with two bindings in Default, each its own start and box.
fn two_bindings(stick: &str) -> crate::profile_xml::Profile {
    crate::profile_xml::read(&format!(
        "<profile version=\"17\"><inputs><input><device-id>{stick}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"s1\"><behavior>button</behavior><connect id=\"c1\" to=\"a\"/></binding>\
         <binding id=\"s2\"><behavior>button</behavior><connect id=\"c2\" to=\"b\"/></binding>\
         </input></inputs><library><action id=\"a\" type=\"leaf\"/><action id=\"b\" type=\"leaf\"/>\
         </library><modes><mode>Default</mode></modes></profile>"
    ))
    .unwrap()
}

fn button_1(stick: &str, pressed: bool) -> crate::event::Event {
    crate::event::Event::new(
        crate::event::InputType::JoystickButton,
        crate::event::InputId::Index(1),
        stick,
        crate::event::InputValue::Button(pressed),
    )
}

/// 06 S197 with S201: a control with two bindings in one mode counts each binding (a binding is
/// a start); a press on a wiring with observers of its own (Preview's) is neither heard nor
/// counted. Fails on the old code: there is no wiring with observers of its own
/// (`ObserverSet`), every wiring reported to the one program-wide list.
#[test]
fn two_bindings_of_one_control_count_each_and_a_wiring_of_its_own_counts_nothing() {
    let factory = leaf_factory();
    let mut run = crate::wiring::Wiring::build(&two_bindings(COUNTED), &factory).unwrap();
    run.start("Default");
    let own = Arc::new(crate::wiring::Observers::new());
    let mut preview = crate::wiring::Wiring::build_with_observers(
        &two_bindings(OWN),
        &factory,
        crate::wiring::LogicalDevice::default(),
        crate::wiring::ObserverSet::Own(Arc::clone(&own)),
    )
    .unwrap();
    preview.start("Default");
    let (_clock, stats) = counters();
    let mut all = run.binding_ids();
    all.extend(preview.binding_ids());
    stats.start(all).unwrap();
    run.process_event(button_1(COUNTED, true));
    preview.process_event(button_1(OWN, true));
    let snapshot = stats.read();
    stats.stop();
    let counted = crate::event::normalize_guid(COUNTED);
    let own_stick = crate::event::normalize_guid(OWN);
    let mut runs: Vec<(u32, u64)> = snapshot
        .bindings
        .iter()
        .filter(|b| b.binding.device == counted)
        .map(|b| (b.binding.n, b.runs))
        .collect();
    runs.sort_unstable();
    assert_eq!(runs, [(1, 1), (2, 1)], "{:?}", snapshot.bindings);
    assert!(
        snapshot
            .bindings
            .iter()
            .all(|b| b.binding.device != own_stick),
        "a press on a wiring of its own was counted: {:?}",
        snapshot.bindings
    );
    assert!(
        snapshot.devices.iter().all(|d| d.device != own_stick),
        "a press on a wiring of its own was heard: {:?}",
        snapshot.devices
    );
    assert_eq!(
        snapshot
            .never_ran
            .iter()
            .filter(|b| b.device == own_stick)
            .count(),
        2
    );
}
