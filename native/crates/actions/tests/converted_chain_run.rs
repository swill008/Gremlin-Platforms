// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): a Chain whose two steps each hold an Axis Sensitivity, with a Map to vJoy
//! after the Chain, written in the old layout, converted (16 S314, PF8-CHAIN-VALUE) and run on
//! the real Run. The old Chain handed the step it ran the value it was given, so the Map got that
//! step's value; a value that isn't 0 counts as a press and 0 as its release, which ends the step
//! and moves to the next. Each axis value gives the vJoy output the old list gave. Made-up ids
//! and names only.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use gremlin_actions::math::{sensitivity, GentleEnd, SensitivityShape};
use gremlin_core::converter::{convert_profile_text, same_meaning};
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::output::{Outputs, Recorder, VJoyReader};
use gremlin_core::profile_xml::read;
use gremlin_core::wiring::{ActionFactory, InputStateTable, LogicalDevice, Wiring};

const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";
const AXIS: u32 = 1;
const VJOY_AXIS: u32 = 3;
/// (curvature, output range) of the Axis Sensitivity in step 1 and in step 2.
const STEPS: [(i64, i64); 2] = [(40, 50), (10, 100)];

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn list(tag: &str, ids: &[&str]) -> String {
    let ids: String = ids
        .iter()
        .map(|id| format!("<action-id>{id}</action-id>"))
        .collect();
    format!("<{tag}>{ids}</{tag}>")
}

fn action(id: &str, kind: &str, body: &str) -> String {
    format!("<action id=\"{id}\" type=\"{kind}\">{body}</action>")
}

fn sensitivity_action(id: &str, (curvature, output): (i64, i64)) -> String {
    action(
        id,
        "axis-sensitivity",
        &format!(
            "{}{}{}{}{}",
            prop("string", "shape", "center"),
            prop("string", "gentle-end", "start"),
            prop("int", "curvature", &curvature.to_string()),
            prop("int", "output-range", &output.to_string()),
            prop("activation-mode", "activation-mode", "both")
        ),
    )
}

/// The old profile: axis 1's Root runs the Chain (step 1: s1, step 2: s2), then the Map to vJoy
/// axis 3.
fn old_profile() -> String {
    let chain = action(
        "c1",
        "chain",
        &format!(
            "{}{}{}{}",
            list("chain-0", &["s1"]),
            list("chain-1", &["s2"]),
            prop("float", "timeout", "0.0"),
            prop("activation-mode", "activation-mode", "disallowed")
        ),
    );
    let root = action(
        "r1",
        "root",
        &format!(
            "{}{}",
            list("actions", &["c1", "m1"]),
            prop("activation-mode", "activation-mode", "disallowed")
        ),
    );
    let map = action(
        "m1",
        "map-to-vjoy",
        &format!(
            "{}{}{}{}{}{}",
            prop("int", "vjoy-device-id", "1"),
            prop("int", "vjoy-input-id", &VJOY_AXIS.to_string()),
            prop("input_type", "vjoy-input-type", "axis"),
            prop("axis_mode", "axis-mode", "absolute"),
            prop("float", "axis-scaling", "1.0"),
            prop("activation-mode", "activation-mode", "both")
        ),
    );
    let input = format!(
        "<input><device-id>{STICK}</device-id><input-type>axis</input-type><mode>Default</mode>\
         <input-id>{AXIS}</input-id><action-configuration><root-action>r1</root-action>\
         <behavior>axis</behavior></action-configuration></input>"
    );
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs>{input}</inputs><settings/>\
         <library>{root}{chain}{}{}{map}</library><modes><mode>Default</mode></modes>\
         <scripts/><devices/></profile>",
        sensitivity_action("s1", STEPS[0]),
        sensitivity_action("s2", STEPS[1]),
    )
}

/// The converted profile, started on the real Run with every built-in action.
fn run(text: &str) -> (Wiring, Recorder) {
    let profile = read(text).expect("the version 17 reader reads it");
    let mut factory = ActionFactory::new();
    gremlin_actions::register_all(&mut factory);
    let (outputs, rec) = Outputs::recording();
    factory.set_vjoy_reader(std::sync::Arc::new(rec.clone()));
    let mut wiring =
        Wiring::build_with_logical_device(&profile, &factory, LogicalDevice::default()).unwrap();
    wiring.set_outputs(outputs);
    wiring.start("Default");
    wiring.drain_mode_changes();
    let table = InputStateTable::new();
    wiring.set_input_state(Box::new(table));
    (wiring, rec)
}

/// What the old list wrote: the value through the Axis Sensitivity of the step that ran.
fn old_rule(x: f64, (curvature, output): (i64, i64)) -> f64 {
    sensitivity(
        x,
        curvature as f64,
        output as f64,
        SensitivityShape::Center,
        GentleEnd::Start,
    )
}

fn vjoy_axis(rec: &Recorder) -> f64 {
    match rec.vjoy_value(1, InputType::JoystickAxis, VJOY_AXIS) {
        InputValue::Axis(v) => v,
        other => panic!("{other:?}"),
    }
}

/// 16 S314 (PF8-CHAIN-VALUE): the converted Chain runs as the old list did: the Map gets the
/// value of whichever step ran, step 1 until a 0 ends it, then step 2, then step 1 again.
#[test]
fn the_converted_chain_gives_the_old_outputs() {
    gremlin_actions::registry::install();
    let old = old_profile();
    let mut n = 0;
    let mut new_id = move || {
        n += 1;
        format!("n{n}")
    };
    let done = convert_profile_text(&old, &mut new_id).expect("converts (16 S314)");
    same_meaning(&old, &done.text).expect("same meaning");
    let (mut wiring, rec) = run(&done.text);
    let mut step = 0;
    for x in [-0.8, -0.3, 0.25, 0.6, 1.0, 0.0, -0.6, 0.4, 0.0, 0.7] {
        wiring.process_event(Event::new(
            InputType::JoystickAxis,
            InputId::Index(AXIS),
            STICK,
            InputValue::Axis(x),
        ));
        let expected = old_rule(x, STEPS[step]);
        let wrote = vjoy_axis(&rec);
        assert!(
            (wrote - expected).abs() < 1e-9,
            "axis {x} in step {}: the old list wrote {expected}, the Run wrote {wrote}",
            step + 1
        );
        if x != 0.0 {
            let other = old_rule(x, STEPS[1 - step]);
            assert!(
                (expected - other).abs() > 1e-3,
                "the steps differ at {x}, so the test tells them apart"
            );
        } else {
            step = 1 - step;
        }
    }
}
