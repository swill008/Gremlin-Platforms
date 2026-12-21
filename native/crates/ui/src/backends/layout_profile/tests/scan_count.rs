// SPDX-License-Identifier: GPL-3.0-only

//! One `scan` of an input asks the program once per question, however many bindings the input
//! has, and the next scan asks afresh.

use super::*;
use crate::backends::device_map_pairing::count_facts::CountingFacts;

/// An action id the profile reader accepts.
fn uid(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// One button with `bindings` bindings, each a Map to vJoy 1.
fn profile_text(bindings: usize) -> String {
    let mut configs = String::new();
    let mut library = String::new();
    for n in 1..=bindings {
        let (a, r) = (uid(n), uid(n + 100));
        configs.push_str(&format!(
            "<action-configuration><root-action>{r}</root-action><behavior>button</behavior>\
             </action-configuration>"
        ));
        library.push_str(&format!(
            "<action id=\"{a}\" type=\"map-to-vjoy\">\
             <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
             <property type=\"int\"><name>vjoy-input-id</name><value>{n}</value></property>\
             <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value></property>\
             </action><action id=\"{r}\" type=\"root\"><actions><action-id>{a}</action-id></actions></action>"
        ));
    }
    format!(
        "<profile version=\"16\"><inputs><input><device-id>{STICK}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>{configs}</input>\
         </inputs><library>{library}</library><modes><mode>Default</mode></modes></profile>"
    )
}

/// Fails on the old code: `input_scan` walked the input with the raw facts, so a vJoy's off
/// switch and claim were asked once per binding (6 times for 6 bindings); now once for the scan.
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
    let first = layout.scan(Some(&key));
    assert_eq!(first.not_found, 6, "six bindings to a vJoy that is off");
    assert!(facts.total() > 0);
    assert_eq!(facts.most_asked(), 1, "{:?}", facts.repeated());
    // The next scan asks afresh and sees the vJoy as it is now.
    let asked = facts.total();
    facts.reset();
    facts.set_vjoy_off(false);
    let second = layout.scan(Some(&key));
    assert!(facts.total() >= asked, "the second scan asked afresh");
    assert_ne!(first.cant, second.cant);
}
