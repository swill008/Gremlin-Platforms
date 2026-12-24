// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the Axis Sensitivity window's Normal / Precision layout written in the old
//! layout (a Condition holding both, a Map to vJoy after the Condition), converted (16 S314) and
//! run on the real Run: each axis value gives the vJoy output the old list gave, the Precision
//! value while the button is held and the Normal value while it isn't (05 S80a). Made-up ids and
//! names only.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use gremlin_actions::math::{sensitivity, GentleEnd, SensitivityShape};
use gremlin_core::converter::{convert_profile_text, same_meaning};
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::output::{Outputs, Recorder, VJoyReader};
use gremlin_core::profile_xml::read;
use gremlin_core::wiring::{ActionFactory, InputStateTable, LogicalDevice, Wiring};

const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";
/// The axis the stick moves, the button that picks Precision, the vJoy axis written.
const AXIS: u32 = 1;
const PRECISION_BUTTON: u32 = 2;
const VJOY_AXIS: u32 = 3;
/// (curvature, output range) of each Axis Sensitivity.
const PRECISION: (i64, i64) = (40, 50);
const NORMAL: (i64, i64) = (10, 100);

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

/// The old profile: axis 1's Root runs the Condition (button 2 held: Precision, else Normal),
/// then the Map to vJoy axis 3.
fn old_profile() -> String {
    let test = format!(
        "<condition>{}<comparator>{}{}</comparator><input>{}{}{}</input></condition>",
        prop("string", "condition-type", "joystick"),
        prop("string", "comparator-type", "pressed"),
        prop("bool", "is-pressed", "True"),
        prop("uuid", "device-guid", STICK),
        prop("input_type", "input-type", "button"),
        prop("int", "input-id", &PRECISION_BUTTON.to_string()),
    );
    let condition = action(
        "k1",
        "condition",
        &format!(
            "{}{test}{}{}{}",
            prop("string", "logical-operator", "all"),
            prop("activation-mode", "activation-mode", "both"),
            list("true-actions", &["precision"]),
            list("false-actions", &["normal"])
        ),
    );
    let root = action(
        "r1",
        "root",
        &format!(
            "{}{}",
            list("actions", &["k1", "m1"]),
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
         <library>{root}{condition}{}{}{map}</library><modes><mode>Default</mode></modes>\
         <scripts/><devices/></profile>",
        sensitivity_action("precision", PRECISION),
        sensitivity_action("normal", NORMAL),
    )
}

/// The converted profile, started on the real Run with every built-in action, reading `table`.
fn run(text: &str) -> (Wiring, Recorder, InputStateTable) {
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
    wiring.set_input_state(Box::new(table.clone()));
    (wiring, rec, table)
}

/// The event into the input cache first, then into the Run.
fn send(wiring: &mut Wiring, table: &InputStateTable, event: Event) {
    table.set(&event);
    wiring.process_event(event);
}

fn event(input_type: InputType, id: u32, value: InputValue) -> Event {
    Event::new(input_type, InputId::Index(id), STICK, value)
}

/// What the old list wrote: the value through the branch's Axis Sensitivity.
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

/// 16 S314, 05 S80a: the converted Normal / Precision layout runs as the old list did.
#[test]
fn the_converted_precision_layout_gives_the_old_outputs() {
    gremlin_actions::registry::install();
    let old = old_profile();
    let mut n = 0;
    let mut new_id = move || {
        n += 1;
        format!("n{n}")
    };
    let done = convert_profile_text(&old, &mut new_id).expect("converts (16 S314)");
    same_meaning(&old, &done.text).expect("same meaning");
    let (mut wiring, rec, table) = run(&done.text);
    for x in [-0.8, -0.3, 0.25, 0.6, 1.0] {
        send(
            &mut wiring,
            &table,
            event(
                InputType::JoystickButton,
                PRECISION_BUTTON,
                InputValue::Button(false),
            ),
        );
        send(
            &mut wiring,
            &table,
            event(InputType::JoystickAxis, AXIS, InputValue::Axis(x)),
        );
        let normal = old_rule(x, NORMAL);
        assert!(
            (vjoy_axis(&rec) - normal).abs() < 1e-9,
            "button up, axis {x}: Normal gives {normal}, the Run wrote {}",
            vjoy_axis(&rec)
        );
        send(
            &mut wiring,
            &table,
            event(
                InputType::JoystickButton,
                PRECISION_BUTTON,
                InputValue::Button(true),
            ),
        );
        send(
            &mut wiring,
            &table,
            event(InputType::JoystickAxis, AXIS, InputValue::Axis(x)),
        );
        let precision = old_rule(x, PRECISION);
        assert!(
            (vjoy_axis(&rec) - precision).abs() < 1e-9,
            "button held, axis {x}: Precision gives {precision}, the Run wrote {}",
            vjoy_axis(&rec)
        );
        assert!(
            (precision - normal).abs() > 1e-3,
            "the two branches differ at {x}, so the test tells them apart"
        );
    }
}
