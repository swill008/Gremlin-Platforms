// SPDX-License-Identifier: GPL-3.0-only

//! The mode test's tests (16 S41-S46; 05 S195; 06 S46). Each fails on today's code: no Condition
//! knows the test `current_mode` (it is "A condition has no test set." and the whole Condition is
//! left out), no Condition reads the mode, and today's boxes keep lists instead of points.

use std::cell::RefCell;

use super::super::*;
use super::{point_label, ANY_OTHER_MODE, CURRENT_MODE};
use crate::condition::mode_rule::{self, NO_MODE};
use crate::testkit::*;
use gremlin_core::profile_xml::{parse_element, Mode, Profile};
use gremlin_core::wiring::{InputStateTable, Request, Wiring};

thread_local! {
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn seen() -> Vec<String> {
    SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// Records "label pressed" for every button value it gets.
struct Rec(String);

impl Action for Rec {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        let line = format!("{} {}", self.0, truthy(value.current));
        SEEN.with(|s| s.borrow_mut().push(line));
        true
    }
}

fn build_rec(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Rec(property_text(e, "label").unwrap()))))
}

fn rec(id: &str, label: &str) -> String {
    action(id, "rec", &prop("string", "label", label))
}

/// The mode test of `modes`, as format 17 saves it (3.1).
fn mode_test(modes: &[&str]) -> String {
    let listed: String = modes.iter().map(|m| format!("<mode>{m}</mode>")).collect();
    format!(
        "<condition>{}<modes>{listed}</modes></condition>",
        prop("string", "condition-type", CURRENT_MODE)
    )
}

/// A Joystick test: the Test Stick's button `id` is pressed.
fn stick_pressed(id: u32) -> String {
    format!(
        "<condition>{}<comparator>{}{}</comparator><input>{}{}{}</input></condition>",
        prop("string", "condition-type", "joystick"),
        prop("string", "comparator-type", "pressed"),
        prop("bool", "is-pressed", "True"),
        prop("uuid", "device-guid", STICK),
        prop("input_type", "input-type", "button"),
        prop("int", "input-id", &id.to_string())
    )
}

/// The Condition box "c" of `tests` joined by `op`: its true point to "t", its false point to "f".
fn condition_box(op: &str, tests: &[String]) -> String {
    action(
        "c",
        "condition",
        &format!(
            "{}{}{}{}{}",
            prop("string", "logical-operator", op),
            tests.concat(),
            prop("activation-mode", "activation-mode", "both"),
            connects("c", "true", &["t"]),
            connects("c", "false", &["f"])
        ),
    )
}

/// Button 1 of the Test Stick, bound in mode Default, runs the Condition of `tests`; the
/// profile's modes are `modes` (name, parent).
fn mode_profile(op: &str, tests: &[String], modes: &[(&str, Option<&str>)]) -> Profile {
    let mut p = profile(
        &[(STICK, "button", "1", "r")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition_box(op, tests),
            root("r", &["c"]),
        ],
    );
    p.modes = modes
        .iter()
        .map(|(name, parent)| Mode {
            name: (*name).to_owned(),
            parent: parent.map(str::to_owned),
        })
        .collect();
    p
}

/// Default and two modes that inherit it: the binding of Default runs in all three.
const FAMILY: [(&str, Option<&str>); 3] = [
    ("Default", None),
    ("Combat", Some("Default")),
    ("Third", Some("Default")),
];

/// A started wiring in mode Default reading `table`.
fn setup(p: &Profile, table: &InputStateTable) -> Wiring {
    let mut f = factory(&[register]);
    f.register("rec", build_rec);
    let (mut w, _) = wiring(p, &f, LogicalDevice::default());
    w.set_input_state(Box::new(table.clone()));
    w
}

fn switch(w: &mut Wiring, mode: &str) {
    w.apply(Request::SwitchMode(mode.to_owned()));
    assert_eq!(w.current_mode(), mode);
}

/// A press and a release of button 1, and what the boxes after the Condition saw.
fn tap(w: &mut Wiring) -> Vec<String> {
    w.process_event(button(STICK, 1, true));
    w.process_event(button(STICK, 1, false));
    seen()
}

/// 16 S41: one test of two modes is true in either of them and false in a third.
#[test]
fn a_mode_test_with_two_modes_is_true_in_either_and_false_in_a_third() {
    let table = InputStateTable::new();
    let mut w = setup(
        &mode_profile("all", &[mode_test(&["Default", "Combat"])], &FAMILY),
        &table,
    );
    assert_eq!(tap(&mut w), ["true true", "true false"]);
    switch(&mut w, "Combat");
    assert_eq!(tap(&mut w), ["true true", "true false"]);
    switch(&mut w, "Third");
    assert_eq!(tap(&mut w), ["false true", "false false"]);
}

/// 16 S42: "current mode" is the mode the program is in. A binding Child inherits from Default
/// runs in Child and sees Child: a mode that inherits Default doesn't count as Default.
#[test]
fn a_mode_that_inherits_default_does_not_count_as_default() {
    let table = InputStateTable::new();
    let modes = [("Default", None), ("Child", Some("Default"))];
    let mut w = setup(
        &mode_profile("all", &[mode_test(&["Default"])], &modes),
        &table,
    );
    assert_eq!(tap(&mut w), ["true true", "true false"]);
    switch(&mut w, "Child");
    assert_eq!(tap(&mut w), ["false true", "false false"]);
}

/// 16 S43 (05 S145): the release goes along the point the press took, the mode test included,
/// though the mode changed in between and the test now says false. Combat inherits the binding,
/// so the release comes to the same binding.
#[test]
fn the_release_goes_along_the_point_the_press_took_after_a_mode_change() {
    let table = InputStateTable::new();
    let modes = [("Default", None), ("Combat", Some("Default"))];
    let mut w = setup(
        &mode_profile("all", &[mode_test(&["Combat"])], &modes),
        &table,
    );
    switch(&mut w, "Combat");
    w.process_event(button(STICK, 1, true));
    switch(&mut w, "Default");
    w.process_event(button(STICK, 1, false));
    assert_eq!(seen(), ["true true", "true false"]);
    assert_eq!(tap(&mut w), ["false true", "false false"]);
}

/// 16 S43, 06 S38: a press in Default, then a mode with no binding for the control: the release
/// arrives from the other mode and still goes along the true point the press took.
#[test]
fn the_release_from_another_mode_goes_along_the_point_the_press_took() {
    let table = InputStateTable::new();
    let modes = [("Default", None), ("Other", None)];
    let mut w = setup(
        &mode_profile("all", &[mode_test(&["Default"])], &modes),
        &table,
    );
    w.process_event(button(STICK, 1, true));
    switch(&mut w, "Other");
    w.process_event(button(STICK, 1, false));
    assert_eq!(seen(), ["true true", "true false"]);
}

/// 16 S41: the mode test joins the Condition's other tests through its All / Any.
#[test]
fn the_mode_test_joins_the_other_tests_through_all_or_any() {
    let tests = [mode_test(&["Combat"]), stick_pressed(5)];
    let modes = [("Default", None), ("Combat", Some("Default"))];
    let table = InputStateTable::new();
    table.set_connected(STICK, true);
    let mut all = setup(&mode_profile("all", &tests, &modes), &table);
    table.set(&button(STICK, 5, true));
    assert_eq!(tap(&mut all), ["false true", "false false"], "Default");
    switch(&mut all, "Combat");
    assert_eq!(tap(&mut all), ["true true", "true false"]);
    table.set(&button(STICK, 5, false));
    assert_eq!(tap(&mut all), ["false true", "false false"]);

    let table = InputStateTable::new();
    table.set_connected(STICK, true);
    let mut any = setup(&mode_profile("any", &tests, &modes), &table);
    assert_eq!(tap(&mut any), ["false true", "false false"]);
    table.set(&button(STICK, 5, true));
    assert_eq!(tap(&mut any), ["true true", "true false"]);
    table.set(&button(STICK, 5, false));
    switch(&mut any, "Combat");
    assert_eq!(tap(&mut any), ["true true", "true false"]);
}

/// 16 S44, 05 S195: a mode test that lists no mode is unfinished, with its own sentence; one
/// that lists a mode is finished. `validity::condition_rule` calls the rule for each mode test
/// (3.4a), so the Condition is unfinished too, and nothing else is said of the test.
#[test]
fn an_empty_mode_list_is_unfinished() {
    let empty = parse_element(&mode_test(&[])).unwrap();
    assert_eq!(mode_rule::finished(&empty), [NO_MODE]);
    let one = parse_element(&mode_test(&["Default"])).unwrap();
    assert!(mode_rule::finished(&one).is_empty());
    let unfinished = parse_element(&condition_box("all", &[mode_test(&[])])).unwrap();
    assert_eq!(crate::validity::condition_rule(&unfinished), [NO_MODE]);
    let finished = parse_element(&condition_box("all", &[mode_test(&["Default"])])).unwrap();
    assert!(crate::validity::condition_rule(&finished).is_empty());
}

/// 16 S44, 05 S99: the Run leaves a Condition with an empty mode test out, whole, and the other
/// binding on the same control still runs.
#[test]
fn a_condition_with_an_empty_mode_test_is_left_out_and_the_rest_runs() {
    let p = profile(
        &[(STICK, "button", "1", "r"), (STICK, "button", "1", "r2")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition_box("any", &[mode_test(&[])]),
            root("r", &["c"]),
            rec("o", "other"),
            root("r2", &["o"]),
        ],
    );
    let mut w = setup(&p, &InputStateTable::new());
    assert_eq!(tap(&mut w), ["other true", "other false"]);
}

/// Every read of an input panics: a test that asks an input module fails here.
struct NoInputs;

impl InputState for NoInputs {
    fn axis_value(&self, _: &str, _: &ControlId) -> f64 {
        panic!("an axis was read")
    }
    fn button_pressed(&self, _: &str, _: &ControlId) -> bool {
        panic!("a button was read")
    }
    fn button_switched_on(&self, _: &str, _: &ControlId) -> bool {
        panic!("a button's on/off was read")
    }
    fn hat_direction(&self, _: &str, _: &ControlId) -> HatDirection {
        panic!("a hat was read")
    }
    fn key_pressed(&self, _: u32, _: bool) -> bool {
        panic!("a key was read")
    }
    fn key_switched_on(&self, _: u32, _: bool) -> bool {
        panic!("a key's on/off was read")
    }
    fn device_connected(&self, _: &str) -> bool {
        panic!("a device was looked for")
    }
    fn vjoy_value(&self, _: u32, _: InputType, _: u32) -> InputValue {
        panic!("a vJoy output was read")
    }
    fn vjoy_failure(&self, _: u32, _: InputType, _: u32) -> Option<String> {
        panic!("a vJoy output was asked")
    }
}

/// A Condition holding only a mode test of `modes`, acting on press and release.
fn mode_only(modes: &[&str], false_connected: bool) -> Condition {
    let test = parse_element(&mode_test(modes)).unwrap();
    Condition {
        activation: Activation::new(ActivationMode::Both),
        behavior: InputType::JoystickButton,
        operator: Operator::All,
        tests: vec![Test::Mode(ModeTest::from_element(&test))],
        words: vec![ConditionWords::default()],
        logical: LogicalDevice::new(Vec::new()),
        osc: None,
        false_connected,
        cache: None,
        stopped: None,
    }
}

/// 06 S46: the mode test reads the running mode it is given and never an input.
#[test]
fn the_mode_test_reads_the_mode_and_no_input() {
    let cond = mode_only(&["Combat"], true);
    let press = Value::new(InputValue::Button(true), ModeType::Native);
    let point = |mode| {
        cond.select(&press, &NoInputs, mode)
            .map(|(branch, _)| branch)
    };
    assert_eq!(point("Combat"), Ok(Branch::True));
    assert_eq!(point("Default"), Ok(Branch::False));
}

/// 13 S147: `binding.explain` asks the test in the mode it is given: the point a press would
/// take, or, with nothing on the false point, a stop whose reason is "condition false" with no
/// words (the mode test reads no other input).
#[test]
fn explain_answers_for_the_mode_it_is_given() {
    let press = Value::new(InputValue::Button(true), ModeType::Native);
    let points = |explain: Explain| match explain {
        Explain::Points(points) => points,
        _ => panic!("expected the points a press would take"),
    };
    let cond = mode_only(&["Combat"], true);
    assert_eq!(points(cond.explain(&press, &NoInputs, "Combat")), ["true"]);
    assert_eq!(
        points(cond.explain(&press, &NoInputs, "Default")),
        ["false"]
    );
    let stops = mode_only(&["Combat"], false);
    match stops.explain(&press, &NoInputs, "Default") {
        Explain::ConditionFalse(tests) => assert_eq!(
            Reason::condition_false(&tests, None),
            Reason::ConditionFalse {
                condition: String::new()
            }
        ),
        _ => panic!("a false test with nothing on the false point stops the press"),
    }
}

/// 16 S46, S76: the chart labels the false point **any other mode** only when every test of the
/// Condition is a mode test; joined with another test it keeps its plain label, as does the true
/// point.
#[test]
fn the_false_point_is_any_other_mode_only_when_the_condition_tests_only_the_mode() {
    let only = parse_element(&condition_box("all", &[mode_test(&["Default"])])).unwrap();
    assert_eq!(point_label(&only, "false").as_deref(), Some(ANY_OTHER_MODE));
    assert_eq!(ANY_OTHER_MODE, "any other mode");
    assert_eq!(point_label(&only, "true"), None);
    let two = parse_element(&condition_box(
        "any",
        &[mode_test(&["Default"]), mode_test(&["Combat"])],
    ))
    .unwrap();
    assert_eq!(point_label(&two, "false").as_deref(), Some(ANY_OTHER_MODE));
    for op in ["all", "any"] {
        let joined = parse_element(&condition_box(
            op,
            &[mode_test(&["Default"]), stick_pressed(2)],
        ))
        .unwrap();
        assert_eq!(point_label(&joined, "false"), None, "{op}");
    }
    let none = parse_element(&condition_box("all", &[])).unwrap();
    assert_eq!(point_label(&none, "false"), None);
    let other_kind = parse_element(&action("x", "tempo", &mode_test(&["Default"]))).unwrap();
    assert_eq!(point_label(&other_kind, "false"), None);
}
