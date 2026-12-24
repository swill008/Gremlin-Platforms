// SPDX-License-Identifier: GPL-3.0-only

//! `lights_json` of one reason record over a small profile (16 S107, S109-S111): the lit
//! connections through the gates, a stop at a box against a binding that did not run, and the
//! chart's stop words against the Path row's.

use gremlin_core::flow::FlowGraph;
use gremlin_core::profile_xml::{self, Profile};
use gremlin_core::wiring::path_record::{
    BindingReason, ClaimStep, PathRecord, PathStep, Reason, TakenConnection,
};
use gremlin_core::wiring::BindingId;
use serde_json::{json, Value};

use super::super::chart::{Known, Names};
use super::lights_json;
use crate::backends::flow_editor::FlowRunState;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Button 1 in Default → Tempo (short → Smart Toggle); X Axis in Default → Response Curve →
/// Map to vJoy; Button 1 in Combat, a child of Default, → Smart Toggle: two bindings numbered 1
/// of one control.
const PROFILE: &str = r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="s1">
                <behavior>button</behavior>
                <connect id="c1" to="t1"/>
            </binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>axis</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="s2">
                <behavior>axis</behavior>
                <connect id="c2" to="rc1"/>
            </binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Combat</mode>
            <input-id>1</input-id>
            <binding id="s3">
                <behavior>button</behavior>
                <connect id="c5" to="st1"/>
            </binding>
        </input>
    </inputs>
    <settings/>
    <library>
        <action id="t1" type="tempo">
            <property type="float"><name>threshold</name><value>0.75</value></property>
            <property type="string"><name>activate-on</name><value>press</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c3" point="short" to="st1"/>
        </action>
        <action id="rc1" type="response-curve">
            <control-points>
                <property type="point2d"><name>point</name><value>-1.0,-1.0</value></property>
                <property type="point2d"><name>point</name><value>1.0,1.0</value></property>
            </control-points>
            <property type="string"><name>curve-type</name><value>CubicSpline</value></property>
            <property type="bool"><name>symmetric</name><value>True</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c6" to="v1"/>
        </action>
        <action id="v1" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="string"><name>vjoy-input-type</name><value>axis</value></property>
            <property type="int"><name>vjoy-input-id</name><value>1</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="st1" type="smart-toggle">
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
    </library>
    <modes>
        <mode>Default</mode>
        <mode parent="Default">Combat</mode>
    </modes>
    <scripts/>
    <devices>
        <device>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <device-name>Stick</device-name>
        </device>
    </devices>
</profile>
"#;

fn profile() -> Profile {
    gremlin_actions::registry::install();
    profile_xml::read(PROFILE).expect("reads")
}

/// The lights of `record` over the profile, with no facts known.
fn lights(record: &PathRecord) -> Value {
    let profile = profile();
    let known = Known {
        facts: None,
        run: FlowRunState::default(),
    };
    let names = Names::new(&profile, known.facts());
    lights_json(record, &FlowGraph::of(&profile), &names, 0)
}

fn binding(mode: &str, ran: bool, why: Reason) -> BindingReason {
    BindingReason {
        binding: BindingId {
            device: STICK.to_owned(),
            control: "button 1".to_owned(),
            mode: mode.to_owned(),
            n: 1,
        },
        ran,
        why,
    }
}

/// Box `id` of binding 1, reached straight from the start as the engine notes it (no
/// connection, 06 S196), 20 µs.
fn step(id: &str, kind: &str, name: &str) -> PathStep {
    PathStep {
        binding: 1,
        box_id: id.to_owned(),
        kind: kind.to_owned(),
        name: name.to_owned(),
        came_in_on: None,
        took: Vec::new(),
        stop: None,
        value_in: None,
        value_out: None,
        runs: 1,
        us: 20,
    }
}

/// A press of Button 1 in Default that ran `steps`.
fn press(steps: Vec<PathStep>) -> PathRecord {
    PathRecord {
        device: STICK.to_owned(),
        device_name: "Stick".to_owned(),
        control: "button 1".to_owned(),
        raw: 1.0,
        claim: ClaimStep::Free,
        mode: "Default".to_owned(),
        bindings: vec![binding("Default", true, Reason::Ran)],
        actions: steps.iter().map(|s| s.name.clone()).collect(),
        steps,
        round: None,
        outputs: Vec::new(),
        steps_us: vec![("total".to_owned(), 30)],
    }
}

/// 16 S107, S110, S111 (N1): the box a press reaches straight from the start lights the
/// start's own connection, the one line through the Mode and Claim gates, with its tip and, for
/// an axis, the value into the box. Fails on the old code: a step with no `came_in_on` lit no
/// connection, so the control → gates → first box line stayed grey.
#[test]
fn the_starts_connection_lights_with_its_tip_and_value() {
    let mut tempo = step("t1", "tempo", "Tempo");
    tempo.took = vec![TakenConnection {
        connection: "c3".to_owned(),
        point: "short".to_owned(),
    }];
    let mut toggle = step("st1", "smart-toggle", "Smart Toggle");
    toggle.came_in_on = Some("c3".to_owned());
    let lit = lights(&press(vec![tempo, toggle]));
    assert_eq!(lit["boxes"][0], json!({"id": "s1"}));
    assert_eq!(
        lit["connections"],
        json!([
            {"id": "c1", "tip": "Button 1 → Tempo · 0.02 ms"},
            {"id": "c3", "tip": "Tempo → Smart Toggle · 0.02 ms"},
        ]),
        "{lit}"
    );

    // X Axis → Response Curve → Map to vJoy: 0.42 into the curve on the start's connection,
    // 0.31 out of it on the next.
    let mut moved = press(Vec::new());
    moved.control = "axis 1".to_owned();
    moved.raw = 0.42;
    moved.bindings[0].binding.control = "axis 1".to_owned();
    let mut curve = step("rc1", "response-curve", "Response Curve");
    curve.value_in = Some(0.42);
    curve.value_out = Some(0.31);
    curve.took = vec![TakenConnection {
        connection: "c6".to_owned(),
        point: "out".to_owned(),
    }];
    let mut vjoy = step("v1", "map-to-vjoy", "Map to vJoy");
    vjoy.came_in_on = Some("c6".to_owned());
    vjoy.value_in = Some(0.31);
    moved.steps = vec![curve, vjoy];
    let lit = lights(&moved);
    assert_eq!(lit["event"], "move");
    assert_eq!(lit["boxes"][0], json!({"id": "s2"}));
    assert_eq!(lit["connections"][0]["id"], "c2", "{lit}");
    assert_eq!(lit["connections"][0]["value"], "0.42");
    assert_eq!(lit["boxes"][1]["value_out"], "0.31");
    assert_eq!(lit["connections"][1]["id"], "c6");
    assert_eq!(lit["connections"][1]["value"], "0.31");
}

/// 16 S107 (N1, CHECK-PF-LIGHTS nit 9): two bindings numbered 1 of one control, in Default and
/// in Combat, that both ran (a release reaching the press mode's binding after a mode change,
/// 06 S38) each light their own start's connection: a step finds its start by the connection,
/// not by the binding's number alone. Fails on the old code: neither connection lit.
#[test]
fn two_modes_bindings_of_one_number_each_light_their_own_start() {
    let mut record = press(vec![
        step("t1", "tempo", "Tempo"),
        step("st1", "smart-toggle", "Smart Toggle"),
    ]);
    record.raw = 0.0;
    record.mode = "Combat".to_owned();
    record.bindings = vec![
        binding("Default", true, Reason::Ran),
        binding("Combat", true, Reason::Ran),
    ];
    let lit = lights(&record);
    assert_eq!(lit["event"], "release");
    assert_eq!(lit["boxes"][0], json!({"id": "s1"}));
    assert_eq!(lit["boxes"][1], json!({"id": "s3"}));
    let ids: Vec<&Value> = lit["connections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["id"])
        .collect();
    assert_eq!(ids, [&json!("c1"), &json!("c5")], "{lit}");
}

/// 16 S109 (fault 8): a binding that ran up to a box that stopped it (its record's reason is
/// that box's stop, the Path row's "not run") lights its control and gates, and only that box
/// is red with the reason; a binding no box of which ran has the reason on its Mode gate and
/// an unlit control. Fails on the old code: the binding stopped at the Condition had "not run:
/// condition false" on its Mode gate and its control unlit.
#[test]
fn a_binding_stopped_at_a_box_lights_its_gates_and_only_the_box_is_red() {
    let stop = Reason::ConditionFalse {
        condition: String::new(),
    };
    let mut tempo = step("t1", "tempo", "Tempo");
    // The connection given, so only the gate's rule is tested here.
    tempo.came_in_on = Some("c1".to_owned());
    tempo.stop = Some(stop.clone());
    let mut stopped = press(vec![tempo]);
    stopped.bindings = vec![binding("Default", false, stop)];
    let lit = lights(&stopped);
    assert_eq!(lit["gates"], json!([]), "{lit}");
    assert_eq!(lit["boxes"][0], json!({"id": "s1"}));
    assert_eq!(
        lit["boxes"][1]["stop"],
        "stopped here: condition false (nothing on false)"
    );
    assert_eq!(lit["connections"][0]["id"], "c1");

    // No box ran: the reason is on the gate, and nothing else lights.
    let mut not_run = press(Vec::new());
    not_run.bindings = vec![binding("Default", false, Reason::Paused)];
    let lit = lights(&not_run);
    assert_eq!(
        lit["gates"],
        json!([{"start": "s1", "gate": "mode", "text": "not run: paused"}])
    );
    assert_eq!(lit["boxes"], json!([]));
    assert_eq!(lit["connections"], json!([]));
}

/// 16 S109 (CHECK-PF-TEXT should-fix 5): where a press stopped, the chart's words are the Path
/// row's for the same record, "(nothing on false)" included. Fails on a022898f3 (before
/// pf/text): the chart wrote the reason with no "(nothing on false)".
#[test]
fn the_charts_stop_says_the_path_rows_words() {
    let stop = Reason::ConditionFalse {
        condition: "Condition: Stick Button 2".to_owned(),
    };
    let mut tempo = step("t1", "tempo", "Tempo");
    tempo.stop = Some(stop.clone());
    let mut stopped = press(vec![tempo]);
    stopped.bindings = vec![binding("Default", false, stop)];
    let lit = lights(&stopped);
    let words = "condition false (Condition: Stick Button 2) (nothing on false)";
    let tempo = lit["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == "t1")
        .unwrap();
    assert_eq!(tempo["stop"], format!("stopped here: {words}"), "{lit}");
    let line = stopped.line_text();
    assert!(
        line.contains(&format!("Tempo (stopped here: {words})")),
        "{line}"
    );
}
