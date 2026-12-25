// SPDX-License-Identifier: GPL-3.0-only

//! The chart's words (16 S67, S74; picture 03): each box's settings line, the inherited chip's
//! control order and each lane's parent, built by [`build`] from a profile as the editor reads it.

use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::Value;

use super::*;

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const THROTTLE: &str = "22222222-2222-4222-8222-222222222222";

/// A binding of the Stick's `kind` `id` in `mode`, its start connected to `to`.
fn input(kind: &str, id: u32, mode: &str, start: &str, to: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type><mode>{mode}</mode>\
         <input-id>{id}</input-id><binding id=\"{start}\"><behavior>{kind}</behavior>\
         <connect id=\"{start}-c\" to=\"{to}\"/></binding></input>"
    )
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

/// A Joystick test: `device`'s button `id` held.
fn held(device: &str, id: u32) -> String {
    format!(
        "<condition>{}<comparator>{}{}</comparator><input>{}{}{}</input></condition>",
        prop("string", "condition-type", "joystick"),
        prop("string", "comparator-type", "pressed"),
        prop("bool", "is-pressed", "True"),
        prop("uuid", "device-guid", device),
        prop("input_type", "input-type", "button"),
        prop("int", "input-id", &id.to_string())
    )
}

fn mode_is(mode: &str) -> String {
    format!(
        "<condition>{}<modes><mode>{mode}</mode></modes></condition>",
        prop("string", "condition-type", "current_mode")
    )
}

/// A Condition box with these tests (joined by `op`) and an optional Label.
fn condition(id: &str, op: &str, tests: &[String], label: &str) -> String {
    let label = if label.is_empty() {
        String::new()
    } else {
        prop("string", "action-label", label)
    };
    format!(
        "<action id=\"{id}\" type=\"condition\">{}{}{label}{}</action>",
        prop("string", "logical-operator", op),
        tests.concat(),
        prop("activation-mode", "activation-mode", "both")
    )
}

/// Default binds X Axis, Button 3, Button 2 and Buttons 6-8 in that file order; Combat (a
/// child of Default) only Button 4, so its lane's chip shows Default's other bindings.
fn profile() -> String {
    let inputs = [
        input("axis", 1, "Default", "s-axis", "rc1"),
        input("button", 3, "Default", "s-b3", "t1"),
        input("button", 2, "Default", "s-b2", "cd1"),
        input("button", 6, "Default", "s-b6", "cd2"),
        input("button", 7, "Default", "s-b7", "cd3"),
        input("button", 8, "Default", "s-b8", "cd4"),
        input("button", 9, "Default", "s-b9", "st1"),
        input("button", 4, "Combat", "s-b4", "st2"),
    ]
    .concat();
    let library = [
        format!(
            "<action id=\"t1\" type=\"tempo\">{}{}{}</action>",
            prop("float", "threshold", "0.75"),
            prop("string", "action-label", "Fire"),
            prop("activation-mode", "activation-mode", "both")
        ),
        format!(
            "<action id=\"st1\" type=\"smart-toggle\">{}</action>",
            prop("activation-mode", "activation-mode", "both")
        ),
        format!(
            "<action id=\"st2\" type=\"smart-toggle\">{}</action>",
            prop("activation-mode", "activation-mode", "both")
        ),
        format!(
            "<action id=\"rc1\" type=\"response-curve\"><control-points>{}{}</control-points>{}{}{}</action>",
            prop("point2d", "point", "-1.0,-1.0"),
            prop("point2d", "point", "1.0,1.0"),
            prop("string", "curve-type", "CubicSpline"),
            prop("bool", "symmetric", "True"),
            prop("activation-mode", "activation-mode", "both")
        ),
        condition("cd1", "all", &[held(STICK, 5)], "Gate"),
        condition("cd2", "all", &[held(THROTTLE, 5)], ""),
        condition("cd3", "any", &[held(STICK, 5), mode_is("Combat")], ""),
        condition("cd4", "all", &[mode_is("Combat")], ""),
    ]
    .concat();
    profile_of(&inputs, &library)
}

/// A profile of these inputs and library, the Stick and the Throttle named, modes Default and
/// its child Combat.
fn profile_of(inputs: &str, library: &str) -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{inputs}</inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings>\
         <library>{library}</library><modes><mode>Default</mode><mode parent=\"Default\">Combat</mode>\
         </modes><scripts/><devices><device><device-id>{STICK}</device-id><device-name>Stick</device-name>\
         </device><device><device-id>{THROTTLE}</device-id><device-name>Throttle</device-name></device>\
         </devices></profile>"
    )
}

fn chart() -> Value {
    chart_of(&profile())
}

/// The chart of the profile `xml`, as the editor builds it.
fn chart_of(xml: &str) -> Value {
    gremlin_actions::registry::install();
    let model = ProfileModel::load(xml, None, &LoadContext::default()).expect("loads");
    let known = Known {
        facts: None,
        run: FlowRunState::default(),
        values: Default::default(),
        text: Default::default(),
        wraps: Default::default(),
        names: None,
    };
    build(&model, &known, &View::everything(), "").json
}

fn line(chart: &Value, id: &str) -> String {
    chart["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == id)
        .map(crate::flow_editor_window::box_lines::joined_text)
        .unwrap_or_else(|| panic!("no box {id}: {chart}"))
}

/// 16 S67, S109 (CHECK-PF-TEXT should-fix 1-4): a box's settings line is its settings, never
/// its title again, a Label included; a Condition's line is its test in core's words, the
/// binding's own device left out ("Button 5 held?", picture 03), another device named; several
/// tests are counted; a Response Curve's curve type is the form's words. Fails on the old code:
/// the labelled Tempo and Condition repeated their Label ("Fire", "Gate"), a Condition read
/// "1 test", and the curve type was the file's "CubicSpline".
#[test]
fn each_box_line_says_its_own_settings_never_its_title() {
    let chart = chart();
    assert_eq!(line(&chart, "t1"), "750 ms");
    assert_eq!(line(&chart, "st1"), "one memory · 0.50 s");
    assert_eq!(line(&chart, "rc1"), "Cubic Spline");
    assert_eq!(line(&chart, "cd1"), "Button 5 held?");
    assert_eq!(line(&chart, "cd2"), "Throttle Button 5 held?");
    assert_eq!(line(&chart, "cd3"), "any of 2 tests");
    assert_eq!(line(&chart, "cd4"), "current mode is Combat?");
}

/// 16 S74 (PF fault N7, CHECK-PF-TEXT nit 2): through the real chart, the inherited chip names
/// buttons first, then axes, each by number, whatever order the profile and the lane hold them
/// in. Fails on the old code: the chip followed the lane's order ("X Axis, Button 3, Button 2,
/// ...").
#[test]
fn the_inherited_chip_names_buttons_then_axes_in_number_order() {
    let chart = chart();
    assert_eq!(
        chart["modes"][1]["inherited"]["text"],
        "Button 2, Button 3, Button 6, Button 7, Button 8, Button 9, X Axis · inherited from Default"
    );
}

/// Picture 03, CHECK-PF-VIEW nit: each mode sends its parent ("" for none), which the control
/// box's line keys on ("Combat's own" in a child mode, nothing in a root's: L22).
/// Fails on the old code: no lane had a parent.
#[test]
fn each_mode_names_its_parent() {
    let chart = chart();
    assert_eq!(chart["modes"][0]["mode"], "Default");
    assert_eq!(chart["modes"][0]["parent"], "");
    assert_eq!(chart["modes"][1]["mode"], "Combat");
    assert_eq!(chart["modes"][1]["parent"], "Default");
}

fn start(kind: &str, id: &str) -> StartRef {
    StartRef {
        device: "d".to_owned(),
        input_type: kind.to_owned(),
        input_id: id.to_owned(),
        mode: "Default".to_owned(),
        start: format!("{kind}{id}"),
        n: 1,
    }
}

/// 16 S74 (PF fault N7): buttons, then axes, then hats, each by number; the type read as
/// everywhere else, whatever its case (CHECK-PF-TEXT nit 1). Fails on the old code: an
/// "Axis" written with a capital ranked with the rest, after the hats.
#[test]
fn the_inherited_chip_names_buttons_first_then_axes_by_number() {
    let starts = [
        start("button", "3"),
        start("hat", "1"),
        start("Axis", "1"),
        start("button", "10"),
        start("button", "2"),
    ];
    let order: Vec<&str> = in_control_order(&starts)
        .iter()
        .map(|s| s.start.as_str())
        .collect();
    assert_eq!(order, ["button2", "button3", "button10", "Axis1", "hat1"]);
}

fn state_of(kind: &str, id: u32) -> String {
    format!(
        "<input>{}{}{}</input>",
        prop("uuid", "device-guid", STICK),
        prop("input_type", "input-type", kind),
        prop("int", "input-id", &id.to_string())
    )
}

fn test_of(kind: &str, comparator: &str, rest: &str) -> String {
    format!(
        "<condition>{}<comparator>{comparator}</comparator>{rest}</condition>",
        prop("string", "condition-type", kind)
    )
}

fn compare_pressed(is: &str, test: &str) -> String {
    prop("string", "comparator-type", "pressed")
        + &prop("bool", "is-pressed", is)
        + &prop("string", "test", test)
}

fn words(tests: &[String]) -> Vec<Option<(String, String)>> {
    let action = gremlin_core::profile_xml::parse_element(&format!(
        "<action id=\"c\" type=\"condition\">{}</action>",
        tests.concat()
    ))
    .unwrap();
    usages::condition_tests(&NothingKnown, &action, None, Some(STICK))
        .into_iter()
        .map(|t| t.map(|t| (t.asks, t.when_false)))
        .collect()
}

fn both(asks: &str, when_false: &str) -> Option<(String, String)> {
    Some((asks.to_owned(), when_false.to_owned()))
}

/// 16 S67, S109: each test of a Condition in core's words, what it asks and what is so when it
/// is false, the binding's own device left out (one owner for the chart's line and the stop
/// reason). Fails on the old code: there were no such words, only the References list's
/// "Condition: <control>".
#[test]
fn each_condition_test_says_what_it_asks_and_what_is_so_when_false() {
    let range = prop("string", "comparator-type", "range")
        + &prop("float", "lower-limit", "-0.5")
        + &prop("float", "upper-limit", "0.5");
    let direction = prop("string", "comparator-type", "direction")
        + &prop("hat_direction", "direction", "north")
        + &prop("hat_direction", "direction", "west");
    let modes = format!(
        "<condition>{}<modes><mode>Default</mode><mode>Combat</mode></modes></condition>",
        prop("string", "condition-type", "current_mode")
    );
    assert_eq!(
        words(&[
            test_of(
                "joystick",
                &compare_pressed("True", "pressed"),
                &state_of("button", 5)
            ),
            test_of(
                "joystick",
                &compare_pressed("False", "pressed"),
                &state_of("button", 5)
            ),
            test_of(
                "joystick",
                &compare_pressed("True", "switched"),
                &state_of("button", 5)
            ),
            test_of(
                "joystick",
                &compare_pressed("True", "pressed"),
                &(state_of("button", 5) + &state_of("button", 6))
            ),
            test_of("joystick", &range, &state_of("axis", 1)),
            test_of("joystick", &direction, &state_of("hat", 1)),
            modes,
            test_of("current_input", &compare_pressed("True", "pressed"), ""),
        ]),
        [
            both("Button 5 held?", "Button 5 isn't held"),
            both("Button 5 released?", "Button 5 isn't released"),
            both("Button 5 toggled on?", "Button 5 isn't toggled on"),
            both(
                "Button 5 and Button 6 held?",
                "Button 5 and Button 6 aren't all held"
            ),
            both(
                "X Axis between -0.5 and 0.5?",
                "X Axis isn't between -0.5 and 0.5"
            ),
            both("Hat 1 north or west?", "Hat 1 isn't north or west"),
            both(
                "current mode is Default or Combat?",
                "current mode isn't Default or Combat"
            ),
            None,
        ]
    );
}

/// Takes every reason record the Run builds, as the editor's observer does.
#[derive(Default)]
struct Watch(std::sync::Mutex<Vec<gremlin_core::wiring::path_record::PathRecord>>);

impl gremlin_core::wiring::RunObserver for Watch {
    fn path(&self, record: &gremlin_core::wiring::path_record::PathRecord) {
        self.0.lock().expect("records").push(record.clone());
    }
    fn wants_path(&self) -> bool {
        true
    }
}

/// 16 S67, S109, 06 S196 (CHECK-PF4-WORDS nit 3): for one Condition, the chart's box line and
/// the reason the Run gives where a press stopped there name its test the same way, the
/// binding's own device left out ("Button 5 held?" / "Button 5 isn't held") and another device
/// named ("Throttle Button 5 held?" / "Throttle Button 5 isn't held"): the real chart, and a
/// real Run of the same profile pressing the Stick buttons bound to them. A guard: it passes
/// since b11abe8b1 and fails on the code before it, where the Run said "condition false (Stick
/// Button 5 isn't held)", naming the binding's own device the line leaves out.
#[test]
fn a_conditions_box_line_and_its_run_reason_name_the_test_alike() {
    use gremlin_core::event::{Event, InputId, InputType, InputValue};
    use gremlin_core::wiring::{
        ActionFactory, LogicalDevice, ObserverSet, Observers, RunObserver, Wiring,
    };
    // Only the two Conditions, so the Run builds every box (the chart's profile has unfinished
    // ones).
    let xml = profile_of(
        &[
            input("button", 2, "Default", "s-b2", "cd1"),
            input("button", 6, "Default", "s-b6", "cd2"),
        ]
        .concat(),
        &[
            condition("cd1", "all", &[held(STICK, 5)], ""),
            condition("cd2", "all", &[held(THROTTLE, 5)], ""),
        ]
        .concat(),
    );
    let chart = chart_of(&xml);
    let profile = gremlin_core::profile_xml::read(&xml).expect("reads");
    let mut factory = ActionFactory::new();
    gremlin_actions::register_all(&mut factory);
    let own = std::sync::Arc::new(Observers::new());
    let watch = std::sync::Arc::new(Watch::default());
    own.add(std::sync::Arc::clone(&watch) as std::sync::Arc<dyn RunObserver>);
    let mut wiring = Wiring::build_with_observers(
        &profile,
        &factory,
        LogicalDevice::default(),
        ObserverSet::Own(own),
    )
    .expect("builds");
    wiring.start("Default");
    for (button, id) in [(2, "cd1"), (6, "cd2")] {
        let line = line(&chart, id);
        let control = line
            .strip_suffix(" held?")
            .unwrap_or_else(|| panic!("{id}: {line}"));
        wiring.process_event(Event::new(
            InputType::JoystickButton,
            InputId::Index(button),
            STICK,
            InputValue::Button(true),
        ));
        let records = std::mem::take(&mut *watch.0.lock().expect("records"));
        let stop = records
            .iter()
            .flat_map(|r| &r.steps)
            .find(|step| step.box_id == id)
            .and_then(|step| step.stop.as_ref())
            .unwrap_or_else(|| panic!("{id} did not stop: {records:?}"));
        assert_eq!(
            stop.stop_words(),
            format!("{control} isn't held (nothing on false)"),
            "{id}"
        );
    }
}
