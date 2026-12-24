// SPDX-License-Identifier: GPL-3.0-only

//! One `scan` of an input asks the program once per question, however many bindings the input
//! has, and the next scan asks afresh.

use super::*;
use crate::backends::device_map_pairing::count_facts::CountingFacts;
use gremlin_core::usages::AskOnce;

/// An action id the profile reader accepts.
fn uid(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// One button with `bindings` bindings (starts), each connected to a Map to vJoy box.
fn profile_text(bindings: usize) -> String {
    let mut starts = String::new();
    let mut library = String::new();
    for n in 1..=bindings {
        let (a, start, connection) = (uid(n), uid(n + 100), uid(n + 200));
        starts.push_str(&format!(
            "<binding id=\"{start}\"><behavior>button</behavior>\
             <connect id=\"{connection}\" to=\"{a}\"/></binding>"
        ));
        library.push_str(&format!(
            "<action id=\"{a}\" type=\"map-to-vjoy\">\
             <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
             <property type=\"int\"><name>vjoy-input-id</name><value>{n}</value></property>\
             <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value></property>\
             </action>"
        ));
    }
    format!(
        "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>{starts}</input>\
         </inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings>\
         <library>{library}</library><modes><mode>Default</mode></modes></profile>"
    )
}

/// `scan_counts_uses_over_connections`: one use per box the input's starts reach, so six
/// bindings to six Map to vJoy boxes are six uses. This is `details_of`'s walk over the new
/// layout (a regression pin: the old walk gave the same count over lists, so the test does not
/// fail on the old program except by not reading a version 17 profile).
#[test]
fn scan_counts_uses_over_connections() {
    let world = TestWorld::from_xml(&profile_text(6));
    world.set_facts(Arc::new(CountingFacts::new()));
    let layout = world.profile(STICK);
    let key = InputKey {
        device: STICK.to_owned(),
        kind: InputType::JoystickButton,
        id: 1,
        mode: "Default".to_owned(),
    };
    assert_eq!(layout.start_count(&key), 6);
    assert_eq!(
        scan_of_row(&layout, Some(&key), None).not_found,
        6,
        "six boxes to a vJoy that is off"
    );
}

/// Fails on the old code: the old per-input scan walked the input with the raw facts, so a
/// vJoy's off switch and claim were asked once per binding (6 times for 6 bindings); now once for
/// the scan.
#[test]
fn a_scan_asks_each_question_once() {
    let world = TestWorld::from_xml(&profile_text(6));
    let facts = Arc::new(CountingFacts::new());
    world.set_facts(facts.clone());
    let layout = world.profile(STICK);
    let key = InputKey {
        device: STICK.to_owned(),
        kind: InputType::JoystickButton,
        id: 1,
        mode: "Default".to_owned(),
    };
    let first = scan_of_row(&layout, Some(&key), None);
    assert_eq!(first.not_found, 6, "six bindings to a vJoy that is off");
    assert!(facts.total() > 0);
    assert_eq!(facts.most_asked(), 1, "{:?}", facts.repeated());
    // The next scan asks afresh and sees the vJoy as it is now.
    let asked = facts.total();
    facts.reset();
    facts.set_vjoy_off(false);
    let second = scan_of_row(&layout, Some(&key), None);
    assert!(facts.total() >= asked, "the second scan asked afresh");
    assert_ne!(first.cant, second.cant);
}

/// Fails on the old code: `scan` per input made one snapshot per input, so a vJoy's off switch
/// was asked once per input (5 times for 5 inputs); a build makes one `AskOnce` over
/// `build_facts` and passes it to `details_of` (as `rebuild_rows` does). The next build asks
/// afresh and sees the change.
#[test]
fn a_build_of_many_inputs_asks_each_question_once() {
    let world = TestWorld::from_xml(&profile_text(1));
    let facts = Arc::new(CountingFacts::new());
    world.set_facts(facts.clone());
    let layout = world.profile(STICK);
    let key = InputKey {
        device: STICK.to_owned(),
        kind: InputType::JoystickButton,
        id: 1,
        mode: "Default".to_owned(),
    };
    let build = |layout: &RustLayoutProfile| -> Vec<InputScan> {
        let source = layout.build_facts().expect("the world has facts");
        let once = AskOnce::new(source.as_ref());
        (0..5)
            .map(|_| scan_of_row(layout, Some(&key), Some(&once)))
            .collect()
    };
    let first = build(&layout);
    assert!(first.iter().all(|s| s.not_found == 1));
    assert_eq!(facts.most_asked(), 1, "{:?}", facts.repeated());
    facts.reset();
    facts.set_vjoy_off(false);
    let second = build(&layout);
    assert!(facts.total() > 0, "the next build asked afresh");
    assert_ne!(first[0].cant, second[0].cant);
}
