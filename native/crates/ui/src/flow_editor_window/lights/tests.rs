// SPDX-License-Identifier: GPL-3.0-only

//! `lights_json` of one reason record over a small profile (16 S107-S112): the lit
//! connections through the gates, a stop at a box against a binding that did not run, a Wait
//! round's later send, the chart's stop words against the Path row's, and where the event went
//! on the status line. Each record is as the core makes it: every box with the connection it
//! came in on, the start's own for a box reached straight from the start (06 S196), and none
//! only for the Wait box that begins a later send; one test takes its record from a real Run.
//! The quick tap's tests (16 S107, S112) hand a real Run's records to the window's `live`,
//! timed on the window's test clock.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::action_registry::WAIT;
use gremlin_core::binding_summary;
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::flow::FlowGraph;
use gremlin_core::health::Facts;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::profile_model::normalize_uuid;
use gremlin_core::profile_xml::{self, Profile};
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::path_record::{
    BindingReason, ClaimStep, PathRecord, PathStep, Reason, TakenConnection,
};
use gremlin_core::wiring::{
    ActionFactory, BindingId, LogicalDevice, ObserverSet, Observers, RunObserver, Wiring,
};
use serde_json::{json, Value};

use super::super::chart::{Known, Names};
use super::super::tests::{editor, fake_on, newest, parsed, Fake};
use super::super::FlowEditor;
use super::{lights_json, status_line, QUICK_TAP};
use crate::backends::flow_editor::{FlowRunState, LiveNews};

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Button 1 in Default → Tempo (short → Smart Toggle); X Axis in Default → Response Curve →
/// Map to vJoy X Axis; Button 1 in Combat, a child of Default, → Smart Toggle: two bindings
/// numbered 1 of one control; Hat 1 in Default → Map to vJoy Hat 1; Button 2 in Default → a
/// Wait box in a loop (through a second Smart Toggle) → Map to vJoy Button 5.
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
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>hat</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="s4">
                <behavior>hat</behavior>
                <connect id="c7" to="v2"/>
            </binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>2</input-id>
            <binding id="s5">
                <behavior>button</behavior>
                <connect id="c8" to="w1"/>
            </binding>
        </input>
    </inputs>
    <settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings>
    <library>
        <action id="t1" type="tempo">
            <property type="float"><name>threshold</name><value>0.75</value></property>
            <property type="string"><name>activate-on</name><value>press</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c3" point="short" to="st1"/>
        </action>
        <action id="rc1" type="response-curve">
            <deadzone>
                <property type="float"><name>low</name><value>-1.0</value></property>
                <property type="float"><name>center-low</name><value>0.0</value></property>
                <property type="float"><name>center-high</name><value>0.0</value></property>
                <property type="float"><name>high</name><value>1.0</value></property>
            </deadzone>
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
            <property type="input_type"><name>vjoy-input-type</name><value>axis</value></property>
            <property type="int"><name>vjoy-input-id</name><value>1</value></property>
            <property type="axis_mode"><name>axis-mode</name><value>absolute</value></property>
            <property type="float"><name>axis-scaling</name><value>1.0</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="v2" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>hat</value></property>
            <property type="int"><name>vjoy-input-id</name><value>1</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="v3" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>button</value></property>
            <property type="int"><name>vjoy-input-id</name><value>5</value></property>
            <property type="bool"><name>button-inverted</name><value>False</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="st1" type="smart-toggle">
            <property type="float"><name>delay</name><value>0.5</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="w1" type="wait">
            <property type="int"><name>wait-ms</name><value>100</value></property>
            <property type="string"><name>repeat-mode</name><value>hold</value></property>
            <property type="int"><name>repeat-count</name><value>3</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c9" to="v3"/>
            <connect id="c10" to="st2"/>
        </action>
        <action id="st2" type="smart-toggle">
            <property type="float"><name>delay</name><value>0.5</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c11" to="w1"/>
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

/// The program's facts with vJoy 1's X Axis, Button 5 and Hat 1 claimed. With vJoy 1 there
/// (`.0`) the Map to vJoy boxes can send (no ⚠); with it not found they can't.
struct Sendable(bool);

impl Facts for Sendable {
    fn plugged(&self, _: &str, _: &str) -> bool {
        true
    }
    fn device_name(&self, _: &str, held: &str) -> String {
        held.to_owned()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        !self.0
    }
    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim {
            buttons: BTreeSet::from([5]),
            axes: BTreeSet::from([1]),
            hats: BTreeSet::from([1]),
            ..Claim::default()
        }
    }
    fn vjoy_driver_ids(&self, _: u32, kind: Kind) -> BTreeSet<u32> {
        match kind {
            Kind::Button => BTreeSet::from([5]),
            Kind::Axis | Kind::Hat => BTreeSet::from([1]),
            Kind::Key => BTreeSet::new(),
        }
    }
    fn xbox_pad_count(&self) -> u32 {
        0
    }
    fn xbox_pad_label(&self, _: u32) -> String {
        String::new()
    }
    fn xbox_available(&self) -> bool {
        false
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        false
    }
    fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(Vec::new())
    }
    fn key_name(&self, _: u32, _: bool) -> String {
        String::new()
    }
}

impl UsageFacts for Sendable {}

/// No facts known, or [`Sendable`]'s with vJoy 1 there.
fn known(sendable: bool) -> Known {
    Known {
        facts: sendable.then(|| Arc::new(Sendable(true)) as Arc<dyn UsageFacts + Send + Sync>),
        run: FlowRunState::default(),
        values: Default::default(),
        text: Default::default(),
        wraps: Default::default(),
        names: None,
    }
}

/// [`Sendable`]'s facts with vJoy 1 not found: its Map to vJoy boxes can't send.
fn vjoy_not_found() -> Known {
    Known {
        facts: Some(Arc::new(Sendable(false)) as Arc<dyn UsageFacts + Send + Sync>),
        run: FlowRunState::default(),
        values: Default::default(),
        text: Default::default(),
        wraps: Default::default(),
        names: None,
    }
}

/// The lights of `record` over the profile, with these facts.
fn lights_with(record: &PathRecord, known: &Known) -> Value {
    let profile = profile();
    let names = Names::new(&profile, known.facts());
    lights_json(record, &FlowGraph::of(&profile), &names, 0)
}

/// The lights of `record` over the profile, with no facts known.
fn lights(record: &PathRecord) -> Value {
    lights_with(record, &known(false))
}

/// The status line of `record` over the profile, with these facts.
fn status_with(record: &PathRecord, known: &Known) -> String {
    let profile = profile();
    status_line(record, &Names::new(&profile, known.facts()))
}

/// The ids of the lit connections, in order.
fn lit_ids(lit: &Value) -> Vec<String> {
    lit["connections"]
        .as_array()
        .expect("connections")
        .iter()
        .map(|c| c["id"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn binding_of(control: &str, mode: &str, ran: bool, why: Reason) -> BindingReason {
    BindingReason {
        binding: BindingId {
            device: STICK.to_owned(),
            control: control.to_owned(),
            mode: mode.to_owned(),
            n: 1,
        },
        ran,
        why,
    }
}

fn binding(mode: &str, ran: bool, why: Reason) -> BindingReason {
    binding_of("button 1", mode, ran, why)
}

/// Box `id` of binding 1, brought by `came_in_on` as the core notes it (06 S196: the start's
/// own connection for a box reached straight from the start), 20 µs.
fn step(id: &str, kind: &str, name: &str, came_in_on: &str) -> PathStep {
    PathStep {
        binding: 1,
        box_id: id.to_owned(),
        kind: kind.to_owned(),
        name: name.to_owned(),
        came_in_on: Some(came_in_on.to_owned()),
        took: Vec::new(),
        stop: None,
        value_in: None,
        value_out: None,
        runs: 1,
        us: 20,
    }
}

fn took(connection: &str, point: &str) -> Vec<TakenConnection> {
    vec![TakenConnection {
        connection: connection.to_owned(),
        point: point.to_owned(),
    }]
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

/// A move of X Axis to 0.42 through Response Curve (0.31 out) and Map to vJoy X Axis.
fn moved() -> PathRecord {
    let mut moved = press(Vec::new());
    moved.control = "axis 1".to_owned();
    moved.raw = 0.42;
    moved.bindings = vec![binding_of("axis 1", "Default", true, Reason::Ran)];
    let mut curve = step("rc1", "response-curve", "Response Curve", "c2");
    curve.value_in = Some(0.42);
    curve.value_out = Some(0.31);
    curve.took = took("c6", "out");
    let mut vjoy = step("v1", "map-to-vjoy", "Map to vJoy", "c6");
    vjoy.value_in = Some(0.31);
    moved.steps = vec![curve, vjoy];
    moved.outputs = vec!["vJoy 1 axis 1".to_owned()];
    moved
}

/// Takes every reason record the Run builds, as the editor's observer does.
#[derive(Default)]
struct Watch(Mutex<Vec<PathRecord>>);

impl RunObserver for Watch {
    fn path(&self, record: &PathRecord) {
        self.0.lock().expect("records").push(record.clone());
    }
    fn wants_path(&self) -> bool {
        true
    }
}

/// The records a Run of the profile builds for `events` (its outputs go nowhere).
fn run_records(events: Vec<Event>) -> Vec<PathRecord> {
    run_records_on(&profile(), events)
}

/// The records a Run of `profile` builds for `events` (its outputs go nowhere).
fn run_records_on(profile: &Profile, events: Vec<Event>) -> Vec<PathRecord> {
    let mut factory = ActionFactory::new();
    gremlin_actions::register_all(&mut factory);
    let own = Arc::new(Observers::new());
    let watch = Arc::new(Watch::default());
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let mut wiring = Wiring::build_with_observers(
        profile,
        &factory,
        LogicalDevice::default(),
        ObserverSet::Own(own),
    )
    .expect("builds");
    wiring.start("Default");
    for event in events {
        wiring.process_event(event);
    }
    let records = watch.0.lock().expect("records").clone();
    records
}

/// 16 S107, S110, S111 (N1): the box a press reaches straight from the start came in on the
/// start's own connection (06 S196), which lights as the one line through the Mode and Claim
/// gates, with its tip and, for an axis, the value into the box.
#[test]
fn the_starts_connection_lights_with_its_tip_and_value() {
    let mut tempo = step("t1", "tempo", "Tempo", "c1");
    tempo.took = took("c3", "short");
    let toggle = step("st1", "smart-toggle", "Smart Toggle", "c3");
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
    let lit = lights(&moved());
    assert_eq!(lit["event"], "move");
    assert_eq!(lit["boxes"][0], json!({"id": "s2"}));
    assert_eq!(lit["connections"][0]["id"], "c2", "{lit}");
    assert_eq!(lit["connections"][0]["value"], "0.42");
    assert_eq!(lit["boxes"][1]["value_out"], "0.31");
    assert_eq!(lit["connections"][1]["id"], "c6");
    assert_eq!(lit["connections"][1]["value"], "0.31");
}

/// 16 S107, S112, 06 S196: a real Run's record of an axis move lights the start's connection
/// with the value into the first box and names where the move went as S112 writes it. Fails on
/// 202e7924a's Run (`run_start`): the record gave the first box no connection, so with the
/// editor's guess gone the line through the gates stayed grey (only c6 lit).
#[test]
fn a_real_runs_record_lights_the_starts_connection_and_names_where_it_went() {
    let records = run_records(vec![Event::new(
        InputType::JoystickAxis,
        InputId::Index(1),
        STICK,
        InputValue::Axis(0.42),
    )]);
    assert_eq!(records.len(), 1, "{records:?}");
    let record = &records[0];
    let lit = lights_with(record, &known(true));
    assert_eq!(lit["boxes"][0], json!({"id": "s2"}), "{lit}");
    assert_eq!(lit_ids(&lit), ["c2", "c6"], "{record:?}");
    assert_eq!(lit["connections"][0]["value"], "0.42");
    let tip = lit["connections"][0]["tip"].as_str().unwrap_or_default();
    assert!(tip.starts_with("X Axis → Response Curve · "), "{tip}");
    let status = lit["status"].as_str().unwrap_or_default();
    assert!(
        status.starts_with("Last move: X Axis → vJoy 1 X Axis in ")
            && status.ends_with(" ms end to end"),
        "{status}"
    );
}

/// 16 S107 (N1, CHECK-PF-LIGHTS nit 9): two bindings numbered 1 of one control, in Default and
/// in Combat, that both ran (a release reaching the press mode's binding after a mode change,
/// 06 S38) each light their own start's connection: the start is found by the connection the
/// record carries, not by the binding's number.
#[test]
fn two_modes_bindings_of_one_number_each_light_their_own_start() {
    let mut record = press(vec![
        step("t1", "tempo", "Tempo", "c1"),
        step("st1", "smart-toggle", "Smart Toggle", "c5"),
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
    assert_eq!(lit_ids(&lit), ["c1", "c5"], "{lit}");
    assert_eq!(
        lit["connections"][1]["tip"],
        "Button 1 → Smart Toggle · 0.02 ms"
    );
}

/// 16 S107, S108 (CHECK-PF2-LIGHTS should-fix 2): a Wait round's later send starts at the Wait
/// box, which no connection brought, so only what it sends on lights: not the start's
/// connection to the Wait box, which this event never took. Fails on the lights' guess
/// (4664ce0be): a step with no connection took the start's own to it, so c8 lit as well.
#[test]
fn a_wait_rounds_later_send_lights_no_connection_into_the_wait_box() {
    let mut wait = step("w1", "wait", "Wait", "c8");
    wait.came_in_on = None;
    wait.took = took("c9", "out");
    let mut round = press(vec![wait, step("v3", "map-to-vjoy", "Map to vJoy", "c9")]);
    round.control = "button 2".to_owned();
    round.round = Some(2);
    round.bindings = vec![binding_of("button 2", "Default", true, Reason::Ran)];
    let lit = lights(&round);
    assert_eq!(lit_ids(&lit), ["c9"], "{lit}");
    assert_eq!(lit["round"], 2);
    let wait = lit["boxes"]
        .as_array()
        .expect("boxes")
        .iter()
        .find(|b| b["id"] == "w1")
        .expect("the Wait box");
    assert_eq!(wait["count"], "round 2");
}

/// 16 S107, S108 (PF3-RECORD, found 2): in a Wait box's later send no press happened, so the
/// control's start box stays grey and its gates say nothing: only the Wait box and what it
/// sent on light, for a round of its loop and a plain delay's send alike. The press that
/// reached the Wait box from the control lights the start box. Fails on 69f6115b1: the later
/// send's binding counts as ran, so its start box s5 lit.
#[test]
fn a_wait_boxs_later_send_lights_no_start_box() {
    let box_ids = |lit: &Value| -> Vec<String> {
        lit["boxes"]
            .as_array()
            .expect("boxes")
            .iter()
            .map(|b| b["id"].as_str().unwrap_or_default().to_owned())
            .collect()
    };
    for round in [Some(2), None] {
        let mut wait = step("w1", "wait", "Wait", "c8");
        wait.came_in_on = None;
        wait.took = took("c9", "out");
        let mut send = press(vec![wait, step("v3", "map-to-vjoy", "Map to vJoy", "c9")]);
        send.control = "button 2".to_owned();
        send.round = round;
        send.bindings = vec![binding_of("button 2", "Default", true, Reason::Ran)];
        let lit = lights(&send);
        assert_eq!(box_ids(&lit), ["w1", "v3"], "{round:?}: {lit}");
        assert_eq!(lit["gates"], json!([]), "{round:?}");
        assert_eq!(lit_ids(&lit), ["c9"], "{round:?}");
    }

    let mut wait = step("w1", "wait", "Wait", "c8");
    wait.took = took("c9", "out");
    let mut pressed = press(vec![wait, step("v3", "map-to-vjoy", "Map to vJoy", "c9")]);
    pressed.control = "button 2".to_owned();
    pressed.bindings = vec![binding_of("button 2", "Default", true, Reason::Ran)];
    let lit = lights(&pressed);
    assert_eq!(box_ids(&lit), ["s5", "w1", "v3"], "{lit}");
    assert_eq!(lit_ids(&lit), ["c8", "c9"]);
}

/// 16 S109 (fault 8): a binding that ran up to a box that stopped it (its record's reason is
/// that box's stop, the Path row's "not run") lights its control and gates, and only that box
/// is red with the reason; a binding no box of which ran has the reason on the gate that held
/// it and lights up to that gate. Fails on the old code: the binding stopped at the Condition
/// had "not run: condition false" on its Mode gate and its control unlit.
#[test]
fn a_binding_stopped_at_a_box_lights_its_gates_and_only_the_box_is_red() {
    let stop = Reason::ConditionFalse {
        condition: String::new(),
    };
    let mut tempo = step("t1", "tempo", "Tempo", "c1");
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

    // No box ran: the reason is on the gate that held it (the Pause gate for paused, 16 S109),
    // and the path lights up to that gate (question 4 a): its start is in `boxes` with `held`;
    // its connections stay grey.
    let mut not_run = press(Vec::new());
    not_run.bindings = vec![binding("Default", false, Reason::Paused)];
    let lit = lights(&not_run);
    assert_eq!(
        lit["gates"],
        json!([{"start": "s1", "gate": "pause", "text": "not run: paused"}])
    );
    assert_eq!(lit["boxes"], json!([{"id": "s1", "held": "pause"}]));
    assert_eq!(lit["connections"], json!([]));
}

/// 16 S109 (CHECK-PF-TEXT should-fix 5): where a press stopped, the chart's words are the Path
/// row's for the same record, "(nothing on false)" included. Fails on a022898f3 (before
/// pf/text): the chart wrote the reason with no "(nothing on false)".
#[test]
fn the_charts_stop_says_the_path_rows_words() {
    let stop = Reason::ConditionFalse {
        condition: "Stick Button 2 isn't held".to_owned(),
    };
    let mut tempo = step("t1", "tempo", "Tempo", "c1");
    tempo.stop = Some(stop.clone());
    let mut stopped = press(vec![tempo]);
    stopped.bindings = vec![binding("Default", false, stop)];
    let lit = lights(&stopped);
    let words = "Stick Button 2 isn't held (nothing on false)";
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

/// 16 S112 (CHECK-PF-TEXT should-fix 6): the status line names where the event went by the row
/// chips' owner, with S112's joiner: "vJoy 1 X Axis" and "vJoy 1 Hat 1" where the chips write
/// "vJoy 1 · X Axis" and "vJoy 1 · Hat 1". Fails on 202e7924a: the status line re-cased the
/// record's own words, "vJoy 1 Axis 1".
#[test]
fn the_status_line_names_an_axis_and_a_hat_output_as_s112_writes_them() {
    let sendable = known(true);
    assert_eq!(
        status_with(&moved(), &sendable),
        "Last move: X Axis → vJoy 1 X Axis in 0.03 ms end to end"
    );

    let mut hat = press(vec![step("v2", "map-to-vjoy", "Map to vJoy", "c7")]);
    hat.control = "hat 1".to_owned();
    hat.raw = 90.0;
    hat.bindings = vec![binding_of("hat 1", "Default", true, Reason::Ran)];
    hat.outputs = vec!["vJoy 1 hat 1".to_owned()];
    assert_eq!(
        status_with(&hat, &sendable),
        "Last press: Hat 1 → vJoy 1 Hat 1 in 0.03 ms end to end"
    );

    // One naming owner: the chips' words are the same but for the joiner.
    let profile = profile();
    let chip = |id: &str| {
        let action = profile.action(id).expect("box");
        binding_summary::summarize_action(sendable.facts(), action).1
    };
    assert_eq!(chip("v1"), "vJoy 1 \u{b7} X Axis");
    assert_eq!(chip("v2"), "vJoy 1 \u{b7} Hat 1");
}

/// 16 S107, S112 (PF3-RECORD, found 1): a hat's raw value is in degrees with its centre -1, so
/// north (0) is a press and the centre a release, in the lights and on the status line. Fails
/// on 69f6115b1: the word came from the size of the raw value, so north read "release" and
/// the centre "press".
#[test]
fn a_hat_north_is_a_press_and_its_centre_a_release() {
    let sendable = known(true);
    let mut hat = press(vec![step("v2", "map-to-vjoy", "Map to vJoy", "c7")]);
    hat.control = "hat 1".to_owned();
    hat.bindings = vec![binding_of("hat 1", "Default", true, Reason::Ran)];
    hat.raw = 0.0;
    assert_eq!(lights(&hat)["event"], "press");
    assert_eq!(
        status_with(&hat, &sendable),
        "Last press: Hat 1 → vJoy 1 Hat 1 in 0.03 ms end to end"
    );
    hat.raw = -1.0;
    assert_eq!(lights(&hat)["event"], "release");
    assert_eq!(
        status_with(&hat, &sendable),
        "Last release: Hat 1 → vJoy 1 Hat 1 in 0.03 ms end to end"
    );
}

/// 16 S112 (the lead's answer to PF3-RECORD's decision 1): when vJoy can't send, the status
/// line keeps the naming owner's ⚠ in front of the output, as the row chips show it. A guard
/// that pins the choice: it passes on 69f6115b1 too.
#[test]
fn the_status_line_keeps_the_chips_warning_when_vjoy_cant_send() {
    let off = vjoy_not_found();
    assert_eq!(
        status_with(&moved(), &off),
        "Last move: X Axis → \u{26a0} vJoy 1 X Axis in 0.03 ms end to end"
    );
    let profile = profile();
    let action = profile.action("v1").expect("box");
    assert_eq!(
        binding_summary::summarize_action(off.facts(), action).1,
        "\u{26a0} vJoy 1 \u{b7} X Axis"
    );
}

/// Button 3 → Tempo (on press; short → Smart Toggle → Map to vJoy Button 5) and Button 4 →
/// Map to vJoy Button 5, for the quick tap (16 S107, S112). The Tempo's threshold and the
/// Smart Toggle's delay are 1 s, so a press held 0.6 s is a short tap of the toggle too.
const TAP_PROFILE: &str = r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>3</input-id>
            <binding id="s3">
                <behavior>button</behavior>
                <connect id="c1" to="t3"/>
            </binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>4</input-id>
            <binding id="s4">
                <behavior>button</behavior>
                <connect id="c4" to="p5"/>
            </binding>
        </input>
    </inputs>
    <settings>
        <startup-mode>Last Active</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
    </settings>
    <library>
        <action id="t3" type="tempo">
            <property type="float"><name>threshold</name><value>1.0</value></property>
            <property type="string"><name>activate-on</name><value>press</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c2" point="short" to="st3"/>
        </action>
        <action id="st3" type="smart-toggle">
            <property type="float"><name>delay</name><value>1.0</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c3" to="v5"/>
        </action>
        <action id="v5" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>button</value></property>
            <property type="int"><name>vjoy-input-id</name><value>5</value></property>
            <property type="bool"><name>button-inverted</name><value>False</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="p5" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>button</value></property>
            <property type="int"><name>vjoy-input-id</name><value>5</value></property>
            <property type="bool"><name>button-inverted</name><value>False</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
    </library>
    <modes>
        <mode>Default</mode>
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

/// The records a Run of [`TAP_PROFILE`] builds for these presses (true) and releases (false)
/// of Stick buttons, one record each, in order.
fn tap_records(events: &[(u32, bool)]) -> Vec<PathRecord> {
    let profile = profile_xml::read(TAP_PROFILE).expect("reads");
    let events = events
        .iter()
        .map(|&(button, pressed)| {
            Event::new(
                InputType::JoystickButton,
                InputId::Index(button),
                STICK,
                InputValue::Button(pressed),
            )
        })
        .collect::<Vec<_>>();
    let count = events.len();
    let records = run_records_on(&profile, events);
    assert_eq!(records.len(), count, "{records:?}");
    records
}

/// The Binding Flow Editor over [`TAP_PROFILE`], vJoy 1 there and the profile running.
fn tap_window() -> (Arc<Fake>, FlowEditor) {
    let facts = Arc::new(Sendable(true)) as Arc<dyn UsageFacts + Send + Sync>;
    let env = fake_on(TAP_PROFILE, Vec::new(), Some(facts));
    env.set_running(true);
    let ed = editor(&env);
    (env, ed)
}

/// The ids of the lit boxes, in order.
fn lit_boxes(lit: &Value) -> Vec<String> {
    lit["boxes"]
        .as_array()
        .expect("boxes")
        .iter()
        .map(|b| b["id"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// The status line of `lit`, checked to name the control, where it went and end to end.
fn status_of<'v>(lit: &'v Value, head: &str) -> &'v str {
    let status = lit["status"].as_str().unwrap_or_default();
    assert!(
        status.starts_with(head) && status.ends_with(" ms end to end"),
        "{head}: {status}"
    );
    status
}

/// 16 S107, S112 (PF8-TAPLIGHT): a real Run's records of a tap that switches a Smart Toggle
/// on: its press goes on to Map to vJoy, its release stops at the toggle. With the release 60
/// ms after the press on the window's clock, the press's path stays lit beside the release's,
/// Map to vJoy included, each box once; the time is the release's, so the fade runs from it,
/// and the status line names where the press went: "Last press and release: Button 3 → vJoy 1
/// Button 5 in … ms end to end". Fails on 4e03530e3: the release replaced the press's lights,
/// so Map to vJoy was dark and the line read "Last release: Button 3 in … ms end to end".
#[test]
fn a_quick_tap_keeps_the_presss_path_lit_beside_the_releases() {
    let mut records = tap_records(&[(3, true), (3, false)]);
    // Set by hand, so the two times differ by construction, not by what the Run measured.
    for (record, us) in records.iter_mut().zip([40, 7]) {
        record.steps_us = vec![("total".to_owned(), us)];
    }
    assert_ne!(
        records[0].time_text(),
        records[1].time_text(),
        "{records:?}"
    );
    let (press, release) = (records[0].clone(), records[1].clone());
    assert!(press.steps.iter().any(|s| s.box_id == "v5"), "{press:?}");
    assert!(
        !release.steps.iter().any(|s| s.box_id == "v5"),
        "{release:?}"
    );

    let (env, mut ed) = tap_window();
    ed.live(LiveNews::Path(press), env.stamp());
    env.step(Duration::from_millis(60));
    ed.live(LiveNews::Path(release), env.stamp());
    let lit = newest(&ed);
    assert_eq!(lit_boxes(&lit), ["s3", "t3", "st3", "v5"], "{lit}");
    assert_eq!(lit_ids(&lit), ["c1", "c2", "c3"], "{lit}");
    assert_eq!(lit["event"], "release");
    assert_eq!(lit["at_ms"], 1_000_000_060_u64, "the release's time");
    let status = status_of(
        &lit,
        "Last press and release: Button 3 \u{2192} vJoy 1 Button 5 in ",
    );
    assert_eq!(parsed(&ed.status_json())["last"], status);
    // The release reached no output, so the time is the press's, whose outputs the line names.
    assert!(
        status.ends_with(&format!(" in {} ms end to end", records[0].time_text())),
        "{status}"
    );
}

/// 16 S107: a release half a second or more after its press replaces the press's lights, as
/// any newer event does: the switch-on tap's release 0.6 s (and exactly 0.5 s) after its press
/// lights only its own path, and the status line is its own. A guard: it passes on 4e03530e3
/// too, and fails on a join that ignores the time.
#[test]
fn a_release_half_a_second_after_its_press_replaces_the_lights() {
    let records = tap_records(&[(3, true), (3, false)]);
    for after in [Duration::from_millis(600), QUICK_TAP] {
        let (env, mut ed) = tap_window();
        ed.live(LiveNews::Path(records[0].clone()), env.stamp());
        env.step(after);
        ed.live(LiveNews::Path(records[1].clone()), env.stamp());
        let lit = newest(&ed);
        assert_eq!(lit_boxes(&lit), ["s3", "t3", "st3"], "{after:?}: {lit}");
        assert_eq!(lit_ids(&lit), ["c1", "c2"], "{after:?}");
        status_of(&lit, "Last release: Button 3 in ");
    }
}

/// 16 S107, S112: a plain binding's quick tap (Button 4 → Map to vJoy Button 5, which its
/// press and its release both reach) lights what its release alone lights; only the status
/// line's words change, to "Last press and release". Fails on 4e03530e3: the line read "Last
/// release".
#[test]
fn a_plain_bindings_quick_tap_changes_only_the_words() {
    let records = tap_records(&[(4, true), (4, false)]);
    let (alone_env, mut alone) = tap_window();
    alone.live(LiveNews::Path(records[1].clone()), alone_env.stamp());
    let alone = newest(&alone);

    let (env, mut ed) = tap_window();
    ed.live(LiveNews::Path(records[0].clone()), env.stamp());
    env.step(Duration::from_millis(60));
    ed.live(LiveNews::Path(records[1].clone()), env.stamp());
    let lit = newest(&ed);
    assert_eq!(lit_boxes(&lit), ["s4", "p5"], "{lit}");
    for key in ["event", "boxes", "connections", "gates"] {
        assert_eq!(lit[key], alone[key], "{key}");
    }
    let words = status_of(
        &alone,
        "Last release: Button 4 \u{2192} vJoy 1 Button 5 in ",
    );
    assert_eq!(
        lit["status"],
        words.replacen("Last release", "Last press and release", 1)
    );
}

/// 16 S107: a press and a release of different controls never join, however close: Button
/// 3's press, then Button 4's release 60 ms later, lights only that release as Button 4's.
/// Another control's press no longer replaces a press's lights (each control has its own,
/// D-16-LIGHTS-PER-CONTROL): Button 3's press, Button 4's press, then Button 3's release 80 ms
/// after its press joins Button 3's own tap, and Button 4's press stays lit beside it. The first
/// half is a guard (it fails on a join by time alone); the second fails on c06d2e475, where
/// Button 4's press replaced Button 3's lights, so its release lit only itself.
#[test]
fn a_press_and_a_release_of_different_controls_never_join() {
    let records = tap_records(&[(3, true), (4, true), (3, false), (4, false)]);
    let (env, mut ed) = tap_window();
    ed.live(LiveNews::Path(records[0].clone()), env.stamp());
    env.step(Duration::from_millis(60));
    ed.live(LiveNews::Path(records[3].clone()), env.stamp());
    let lit = newest(&ed);
    assert_eq!(lit_boxes(&lit), ["s4", "p5"], "{lit}");
    status_of(&lit, "Last release: Button 4 \u{2192} vJoy 1 Button 5 in ");

    let (env, mut ed) = tap_window();
    for record in &records[..3] {
        ed.live(LiveNews::Path(record.clone()), env.stamp());
        env.step(Duration::from_millis(40));
    }
    let lit = newest(&ed);
    assert_eq!(lit_boxes(&lit), ["s3", "t3", "st3", "v5"], "{lit}");
    status_of(
        &lit,
        "Last press and release: Button 3 \u{2192} vJoy 1 Button 5 in ",
    );
    let all = parsed(&ed.lights_json());
    assert_eq!(lit_boxes(&all["controls"][0]), ["s4", "p5"], "{all}");
}

/// The tap's lights for `release` handed 60 ms after `press` on the test clock, and the
/// status line.
fn lit_after(press: PathRecord, release: PathRecord) -> Value {
    let (env, mut ed) = tap_window();
    ed.live(LiveNews::Path(press), env.stamp());
    env.step(Duration::from_millis(60));
    ed.live(LiveNews::Path(release), env.stamp());
    newest(&ed)
}

/// 16 S107 (QUICKTAP-2 should-fix 1): the half second is the time each record was made, read
/// on the Run's thread, not the time the window's thread handles it. A press and a release
/// queued together, 0.8 s apart by their stamps, do not join even though the window handles
/// them in the same instant; a press and a release 0.3 s apart by their stamps join even when
/// the window handles the release long after. Fails on 520eb95fa, which read the clock when
/// the window handled each record.
#[test]
fn the_half_second_is_when_the_records_were_made() {
    let records = tap_records(&[(3, true), (3, false)]);
    let (env, mut ed) = tap_window();
    let made = env.stamp();
    env.step(Duration::from_millis(800));
    let later = env.stamp();
    ed.live(LiveNews::Path(records[0].clone()), made);
    ed.live(LiveNews::Path(records[1].clone()), later);
    let lit = newest(&ed);
    assert_eq!(lit_boxes(&lit), ["s3", "t3", "st3"], "{lit}");
    status_of(&lit, "Last release: Button 3 in ");

    let (env, mut ed) = tap_window();
    let made = env.stamp();
    env.step(Duration::from_millis(300));
    let later = env.stamp();
    ed.live(LiveNews::Path(records[0].clone()), made);
    env.step(Duration::from_secs(2));
    ed.live(LiveNews::Path(records[1].clone()), later);
    let lit = newest(&ed);
    assert_eq!(lit_boxes(&lit), ["s3", "t3", "st3", "v5"], "{lit}");
    status_of(&lit, "Last press and release: ");
}

/// The entry of box `id` in `lit`.
fn box_entry(lit: &Value, id: &str) -> Value {
    lit["boxes"]
        .as_array()
        .and_then(|b| b.iter().find(|b| b["id"] == id))
        .cloned()
        .unwrap_or_default()
}

/// The switch-on tap's records with the Smart Toggle's step stopped by `press_stop` in the
/// press and `release_stop` in the release (a stop as a real Run records one), and the tap's
/// lights beside the release's alone.
fn stopped_at_the_toggle(press_stop: Option<&str>, release_stop: Option<&str>) -> (Value, Value) {
    let records = tap_records(&[(3, true), (3, false)]);
    let stopped = |record: &PathRecord, text: Option<&str>| {
        let mut record = record.clone();
        for step in record.steps.iter_mut().filter(|s| s.box_id == "st3") {
            step.stop = text.map(|text| Reason::Other {
                text: text.to_owned(),
            });
        }
        record
    };
    let (press, release) = (
        stopped(&records[0], press_stop),
        stopped(&records[1], release_stop),
    );
    let (alone_env, mut alone) = tap_window();
    alone.live(LiveNews::Path(release.clone()), alone_env.stamp());
    (lit_after(press, release), newest(&alone))
}

/// 16 S107 (QUICKTAP-2 nits 1-2, the lead's call): in a joined tap a box the press passed on
/// keeps the press's green entry and the release's stop note is not shown there. Here the
/// release is made to stop at the Smart Toggle the press passed on.
#[test]
fn a_box_the_press_passed_on_stays_green_in_a_joined_tap() {
    let (lit, alone) = stopped_at_the_toggle(None, Some("held"));
    assert!(box_entry(&alone, "st3").get("stop").is_some(), "{alone}");
    let toggle = box_entry(&lit, "st3");
    assert_eq!(toggle, json!({"id": "st3"}), "{lit}");
}

/// 16 S107, S108: a box one record ran twice shows its own last run, as it does alone: the
/// release passes the Smart Toggle and then stops at it (x2), the press never reached it, and the
/// joined tap shows "x2, stopped here" for it. Fails on 0e718d7ea: the press-then-release rule
/// ran over the release's own two entries, so its later stop never replaced its earlier pass.
#[test]
fn a_boxs_own_last_run_shows_in_a_joined_tap() {
    let records = tap_records(&[(3, true), (3, false)]);
    let mut press = records[0].clone();
    press
        .steps
        .retain(|s| s.box_id != "st3" && s.box_id != "v5");
    let mut release = records[1].clone();
    let at = release
        .steps
        .iter()
        .position(|s| s.box_id == "st3")
        .expect("the toggle step");
    let mut again = release.steps[at].clone();
    release.steps[at].stop = None;
    release.steps[at].runs = 1;
    again.runs = 2;
    again.stop = Some(Reason::Other {
        text: "held".to_owned(),
    });
    release.steps.insert(at + 1, again);
    let (alone_env, mut alone) = tap_window();
    alone.live(LiveNews::Path(release.clone()), alone_env.stamp());
    // A list names the box twice; QML shows the last (16 S108).
    let alone = newest(&alone);
    let alone = alone["boxes"]
        .as_array()
        .and_then(|b| b.iter().rev().find(|b| b["id"] == "st3"))
        .cloned()
        .unwrap_or_default();
    assert_eq!(alone["count"], "\u{d7}2", "{alone}");
    assert!(alone.get("stop").is_some(), "{alone}");
    let lit = lit_after(press, release);
    assert_eq!(box_entry(&lit, "st3"), alone, "{lit}");
}

/// 16 S107: a box both events stopped at shows the release's own entry, its own stop note.
#[test]
fn a_box_both_events_stopped_at_shows_the_releases_entry() {
    let (lit, alone) = stopped_at_the_toggle(Some("first"), Some("second"));
    let note = box_entry(&alone, "st3");
    assert!(note.get("stop").is_some(), "{note}");
    assert_eq!(box_entry(&lit, "st3"), note);
}

/// 16 S107 (QUICKTAP-2 nit 3): a Wait box's later send is no press and no release of the
/// control, so it never joins: not as the press a release joins, and not as the release that
/// joins a press. Each is the switch-on tap with the first step of one record made a Wait
/// box that no connection brought.
#[test]
fn a_wait_boxs_later_send_never_joins() {
    let records = tap_records(&[(3, true), (3, false)]);
    let later = |record: &PathRecord| {
        let mut send = record.clone();
        send.steps[0].kind = WAIT.to_owned();
        send.steps[0].came_in_on = None;
        send
    };
    let lit = lit_after(later(&records[0]), records[1].clone());
    assert!(!lit_boxes(&lit).contains(&"v5".to_owned()), "{lit}");
    status_of(&lit, "Last release: Button 3 ");
    let lit = lit_after(records[0].clone(), later(&records[1]));
    assert_eq!(lit["event"], "release");
    assert!(
        !lit["status"]
            .as_str()
            .unwrap_or_default()
            .starts_with("Last press and release"),
        "{lit}"
    );
    assert!(!lit_boxes(&lit).contains(&"v5".to_owned()), "{lit}");
}

/// 16 S107 (QUICKTAP-2 nit 3): a press and a release of the same control on another device,
/// or through another binding, never join, however close. Each is the switch-on tap with the
/// release's device or binding changed.
#[test]
fn a_press_and_a_release_on_another_device_or_binding_never_join() {
    let records = tap_records(&[(3, true), (3, false)]);
    let mut other_device = records[1].clone();
    other_device.device = "22222222-2222-4222-8222-222222222222".to_owned();
    let mut other_binding = records[1].clone();
    for reason in &mut other_binding.bindings {
        reason.binding.n += 7;
    }
    for (what, release) in [("device", other_device), ("binding", other_binding)] {
        let lit = lit_after(records[0].clone(), release);
        assert!(!lit_boxes(&lit).contains(&"v5".to_owned()), "{what}: {lit}");
        status_of(&lit, "Last release: Button 3 ");
    }
}

/// The switch-off tap of [`TAP_PROFILE`]'s Smart Toggle, as a Run records it: its press and
/// release both stop at the toggle (v5 dark), and the later send of the Tempo's pulse release,
/// a record of its own that begins at the Tempo box (no connection brought it) and reaches
/// Map to vJoy (the engine's shape, 06 S196, as a Wait box's later send has).
fn off_tap_and_pulse_release() -> (PathRecord, PathRecord, PathRecord) {
    let on = tap_records(&[(3, true), (3, false)]);
    let mut press = on[1].clone();
    press.raw = 1.0;
    let release = on[1].clone();
    let mut later = on[0].clone();
    later.raw = 0.0;
    later.steps[0].came_in_on = None;
    (press, release, later)
}

/// 16 S107, S112 (item 13, D-16-LATER-LIGHTS): a box's later timer send, a Tempo's pulse
/// release that lets go of the vJoy button after a switch-off tap, is a record of its own with
/// no press or release of the control, and it adds its output to the tap's lights: Map to vJoy
/// lights beside the tap's boxes and the line reads "Last press and release: Button 3 → vJoy 1
/// Button 5 in … ms end to end". Fails on 648d35666: only a Wait box's later send was known as
/// one, so the Tempo's was shown as a release of its own that replaced the tap's lights and the
/// line read "Last release: Button 3 → …".
#[test]
fn a_tempo_pulse_that_switches_a_toggle_off_lights_map_to_vjoy() {
    let (press, release, later) = off_tap_and_pulse_release();
    assert!(!lit_boxes(&lit_after(press.clone(), release.clone())).contains(&"v5".to_owned()));
    let (env, mut ed) = tap_window();
    ed.live(LiveNews::Path(press), env.stamp());
    env.step(Duration::from_millis(60));
    ed.live(LiveNews::Path(release), env.stamp());
    env.step(Duration::from_millis(50));
    ed.live(LiveNews::Path(later), env.stamp());
    let lit = newest(&ed);
    assert_eq!(lit_boxes(&lit), ["s3", "t3", "st3", "v5"], "{lit}");
    assert!(lit_ids(&lit).contains(&"c1".to_owned()), "{lit}");
    assert_eq!(lit["at_ms"], 1_000_000_110_u64, "the later send's time");
    status_of(
        &lit,
        "Last press and release: Button 3 \u{2192} vJoy 1 Button 5 in ",
    );
    assert_eq!(
        parsed(&ed.status_json())["last"],
        lit["status"],
        "the status bar says the same"
    );
}

/// 16 S107: a box's later send adds only to the control and binding whose lights are shown.
/// One of another control replaces the lights as any newer record does; so does a Wait box's
/// round (16 S108). A guard: it passes on 648d35666 too.
#[test]
fn a_later_send_of_another_control_or_a_wait_box_replaces_the_lights() {
    let (press, release, later) = off_tap_and_pulse_release();
    let mut other = later.clone();
    other.control = "button 4".to_owned();
    for reason in &mut other.bindings {
        reason.binding.control = "button 4".to_owned();
    }
    let mut wait = later.clone();
    wait.steps[0].kind = WAIT.to_owned();
    for (what, next) in [("control", other), ("wait", wait)] {
        let (env, mut ed) = tap_window();
        ed.live(LiveNews::Path(press.clone()), env.stamp());
        env.step(Duration::from_millis(60));
        ed.live(LiveNews::Path(release.clone()), env.stamp());
        env.step(Duration::from_millis(50));
        ed.live(LiveNews::Path(next), env.stamp());
        let lit = newest(&ed);
        assert!(
            !lit["status"]
                .as_str()
                .unwrap_or_default()
                .starts_with("Last press and release"),
            "{what}: {lit}"
        );
        assert!(!lit_boxes(&lit).contains(&"s3".to_owned()), "{what}: {lit}");
    }
}

/// The Setup tree's row id of a Stick control (`setup.rs`), the key of its lights.
fn key_of(control: &str) -> String {
    format!("{}/{control}", normalize_uuid(STICK))
}

/// 16 S107 (D-16-LIGHTS-PER-CONTROL; the user, 2026-12-24: "each control and rows should light
/// up to show both being activated, since button 1 and 2 are active"): two controls pressed
/// together each keep their own lights, however long apart (QML fades each one; the window
/// keeps them until that control's next event), each under its Setup row's key, the newest
/// last, and the status bar names the newest press. A new event on Button 3 then replaces only
/// Button 3's lights and comes last. Fails on c06d2e475: Button 4's press replaced Button 3's
/// lights (`lights_json` held one record, with no `controls`).
#[test]
fn two_controls_pressed_together_both_stay_lit() {
    let records = tap_records(&[(3, true), (4, true), (3, false)]);
    let (env, mut ed) = tap_window();
    ed.live(LiveNews::Path(records[0].clone()), env.stamp());
    env.step(Duration::from_secs(3));
    ed.live(LiveNews::Path(records[1].clone()), env.stamp());
    let all = parsed(&ed.lights_json());
    let keys = |all: &Value| -> Vec<String> {
        all["controls"]
            .as_array()
            .expect("controls")
            .iter()
            .map(|c| c["key"].as_str().unwrap_or_default().to_owned())
            .collect()
    };
    assert_eq!(
        keys(&all),
        [key_of("button 3"), key_of("button 4")],
        "{all}"
    );
    assert_eq!(
        lit_boxes(&all["controls"][0]),
        ["s3", "t3", "st3", "v5"],
        "{all}"
    );
    assert_eq!(lit_boxes(&all["controls"][1]), ["s4", "p5"], "{all}");
    assert!(
        all["controls"][0]["n"].as_u64() < all["controls"][1]["n"].as_u64(),
        "a newer event has a higher n: {all}"
    );
    status_of(&all, "Last press: Button 4 \u{2192} vJoy 1 Button 5 in ");
    assert_eq!(parsed(&ed.status_json())["last"], all["status"]);

    env.step(Duration::from_millis(600));
    ed.live(LiveNews::Path(records[2].clone()), env.stamp());
    let all = parsed(&ed.lights_json());
    assert_eq!(
        keys(&all),
        [key_of("button 4"), key_of("button 3")],
        "{all}"
    );
    assert_eq!(
        lit_boxes(&all["controls"][0]),
        ["s4", "p5"],
        "Button 4's stay: {all}"
    );
    assert_eq!(lit_boxes(&all["controls"][1]), ["s3", "t3", "st3"], "{all}");
    status_of(&all, "Last release: Button 3 in ");
}

/// D-16-LIGHTS-PER-CONTROL (the user, 2026-12-24: "give the input and output a diffrent color
/// so it stands out"): a lit box that sends an output (under the **Map to** heading) is marked
/// `output`, which QML draws bright as it draws the control's box; the boxes between them are
/// not. Fails on c06d2e475: no box was marked.
#[test]
fn a_lit_output_box_is_marked_and_a_middle_box_is_not() {
    let records = tap_records(&[(3, true)]);
    let (env, mut ed) = tap_window();
    ed.live(LiveNews::Path(records[0].clone()), env.stamp());
    let lit = newest(&ed);
    assert_eq!(box_entry(&lit, "v5")["output"], true, "{lit}");
    for id in ["s3", "t3", "st3"] {
        assert!(box_entry(&lit, id).get("output").is_none(), "{id}: {lit}");
    }
}

/// 16 S112 (D-16-LIGHTS-PER-CONTROL): the status bar names the newest press or release; an
/// axis move names itself only when no press or release came in the 2 s before it, though it
/// lights its own path at once. Fails on c06d2e475: every record's line replaced the last, so
/// a move 1 s after a press read "Last move".
#[test]
fn an_axis_move_names_itself_only_2_s_after_a_press() {
    let facts = Arc::new(Sendable(true)) as Arc<dyn UsageFacts + Send + Sync>;
    let env = fake_on(PROFILE, Vec::new(), Some(facts));
    env.set_running(true);
    let mut ed = editor(&env);
    let mut tempo = step("t1", "tempo", "Tempo", "c1");
    tempo.took = took("c3", "short");
    ed.live(LiveNews::Path(press(vec![tempo])), env.stamp());
    let pressed = parsed(&ed.status_json())["last"].clone();
    assert!(
        pressed
            .as_str()
            .unwrap_or_default()
            .starts_with("Last press: Button 1 "),
        "{pressed}"
    );
    env.step(Duration::from_secs(1));
    ed.live(LiveNews::Path(moved()), env.stamp());
    assert_eq!(
        parsed(&ed.status_json())["last"],
        pressed,
        "a move 1 s after the press"
    );
    assert_eq!(parsed(&ed.lights_json())["status"], pressed);
    assert_eq!(newest(&ed)["event"], "move", "the move lights its own path");
    env.step(Duration::from_millis(1100));
    ed.live(LiveNews::Path(moved()), env.stamp());
    assert_eq!(
        parsed(&ed.status_json())["last"],
        "Last move: X Axis \u{2192} vJoy 1 X Axis in 0.03 ms end to end"
    );
}
