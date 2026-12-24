// SPDX-License-Identifier: GPL-3.0-only

//! Condition's tests: the Condition behaviour, the condition part of
//! the tempo behaviour, the memory of the point a press took,
//! unplugged inputs, and reading a Condition. The mode test's are in `mode_test/tests.rs`.

use std::cell::RefCell;

use super::*;
use crate::testkit::*;
use gremlin_core::event::{InputId, UUID_KEYBOARD};
use gremlin_core::modules::UUID_OSC;
use gremlin_core::output::{Recorder, VJoyWrite};
use gremlin_core::profile_xml::Profile;
use gremlin_core::wiring::{InputStateTable, LogicalControl, Request, Wiring};

thread_local! {
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn seen() -> Vec<String> {
    SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// Records "label value" for every value, and "label reset" (BranchRecorder).
struct Rec(String);

impl Action for Rec {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        let text = match value.current {
            InputValue::Axis(v) => format!("{v}"),
            InputValue::Button(p) => format!("{p}"),
            InputValue::Hat(d) => d.name().to_owned(),
        };
        let line = format!("{} {text}", self.0);
        SEEN.with(|s| s.borrow_mut().push(line));
        true
    }

    fn reset(&mut self) {
        let line = format!("{} reset", self.0);
        SEEN.with(|s| s.borrow_mut().push(line));
    }
}

fn build_rec(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Rec(property_text(e, "label").unwrap()))))
}

fn build_axis(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(build_with(e, ctx, InputType::JoystickAxis)?)))
}

fn build_hat(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(build_with(e, ctx, InputType::JoystickHat)?)))
}

fn rec(id: &str, label: &str) -> String {
    action(id, "rec", &prop("string", "label", label))
}

fn comparator(kind: &str, body: &str) -> String {
    format!(
        "<comparator>{}{body}</comparator>",
        prop("string", "comparator-type", kind)
    )
}

fn pressed(is: bool) -> String {
    comparator(
        "pressed",
        &prop("bool", "is-pressed", if is { "True" } else { "False" }),
    )
}

fn check(kind: &str, body: &str) -> String {
    format!(
        "<condition>{}{body}</condition>",
        prop("string", "condition-type", kind)
    )
}

/// A Joystick test on the Test Stick's `kind` input `id`.
fn stick_check(kind: &str, id: u32, comp: &str) -> String {
    check(
        "joystick",
        &format!(
            "{comp}<input>{}{}{}</input>",
            prop("uuid", "device-guid", STICK),
            prop("input_type", "input-type", kind),
            prop("int", "input-id", &id.to_string())
        ),
    )
}

/// A Condition box: its settings, then the connections of its true point (to `t`) and of its
/// false point (to `f`), as format 17 writes them (3.1).
fn condition(id: &str, tag: &str, op: &str, checks: &[String], t: &[&str], f: &[&str]) -> String {
    action(
        id,
        tag,
        &format!(
            "{}{}{}{}{}",
            prop("string", "logical-operator", op),
            checks.concat(),
            prop("activation-mode", "activation-mode", "both"),
            connects(id, "true", t),
            connects(id, "false", f)
        ),
    )
}

fn factory_all() -> ActionFactory {
    // The kinds' shown names, as `register_all` installs them first: the record names a box by
    // the registry's table, and a test that runs alone would see only the tags.
    crate::registry::install();
    let mut f = factory(&[register]);
    f.register("rec", build_rec);
    f.register("condition-axis", build_axis);
    f.register("condition-hat", build_hat);
    f
}

/// A wiring reading `table`, with the harness's Logical Device (button 1, axis 1).
fn setup(p: &Profile, table: &InputStateTable) -> (Wiring, Recorder) {
    let ld = LogicalDevice::new(vec![
        LogicalControl {
            input_type: InputType::JoystickButton,
            id: 1,
            uid: "b1".into(),
        },
        LogicalControl {
            input_type: InputType::JoystickAxis,
            id: 1,
            uid: "a1".into(),
        },
    ]);
    let (mut w, rec) = wiring(p, &factory_all(), ld);
    w.set_input_state(Box::new(table.clone()));
    (w, rec)
}

/// Presses or releases a stick button: the input cache first, then the event.
fn send(w: &mut Wiring, table: &InputStateTable, event: Event) {
    table.set(&event);
    w.process_event(event);
}

/// test/behaviour/profiles/condition_untimed.xml: button 1's Condition (button 2
/// pressed) maps vJoy 1 when true, vJoy 2 when false; button 3's Condition on its own
/// input sends to a press-only map when true, a release-only one when false.
fn untimed() -> Profile {
    profile(
        &[(STICK, "button", "1", "r1"), (STICK, "button", "3", "r3")],
        &[
            probe("v1", 1, "both"),
            probe("v2", 2, "both"),
            condition(
                "c1",
                "condition",
                "all",
                &[stick_check("button", 2, &pressed(true))],
                &["v1"],
                &["v2"],
            ),
            probe("press3", 3, "press"),
            probe("release3", 3, "release"),
            condition(
                "c3",
                "condition",
                "all",
                &[check("current_input", &pressed(true))],
                &["press3"],
                &["release3"],
            ),
            root("r1", &["c1"]),
            root("r3", &["c3"]),
        ],
    )
}

#[test]
fn basic() {
    let table = InputStateTable::new();
    let (mut w, rec) = setup(&untimed(), &table);
    // Button 2 is up: the false point's map writes vJoy 2.
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(writes(&rec), [VJoyWrite::Button(2, true)]);
    send(&mut w, &table, button(STICK, 1, false));
    rec.take();
    // Button 2 is down: the true point's map writes vJoy 1.
    send(&mut w, &table, button(STICK, 2, true));
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(writes(&rec), [VJoyWrite::Button(1, true)]);
}

#[test]
fn release_during() {
    // The release follows the press along the true point (05 S145).
    let table = InputStateTable::new();
    let (mut w, rec) = setup(&untimed(), &table);
    send(&mut w, &table, button(STICK, 2, true));
    send(&mut w, &table, button(STICK, 1, true));
    send(&mut w, &table, button(STICK, 2, false));
    send(&mut w, &table, button(STICK, 1, false));
    send(&mut w, &table, button(STICK, 1, true));
    send(&mut w, &table, button(STICK, 1, false));
    assert_eq!(
        writes(&rec),
        [
            VJoyWrite::Button(1, true),
            VJoyWrite::Button(1, false),
            VJoyWrite::Button(2, true),
            VJoyWrite::Button(2, false)
        ]
    );
}

#[test]
fn current_input() {
    // The release follows the press along the true point, whose map is press-only: the
    // output stays on.
    let table = InputStateTable::new();
    let (mut w, rec) = setup(&untimed(), &table);
    send(&mut w, &table, button(STICK, 3, true));
    send(&mut w, &table, button(STICK, 3, false));
    assert_eq!(writes(&rec), [VJoyWrite::Button(3, true)]);
}

#[test]
fn condition_in_front_of_a_timed_action_keeps_the_press_point() {
    // The tempo behaviour, the condition part: button 2's Condition (button 4
    // pressed); button 4 let go before button 2 still sends the release along the true point.
    // The Tempo itself is P-TIMED's.
    let p = profile(
        &[(STICK, "button", "2", "r")],
        &[
            rec("t", "true"),
            condition(
                "c",
                "condition",
                "all",
                &[stick_check("button", 4, &pressed(true))],
                &["t"],
                &[],
            ),
            root("r", &["c"]),
        ],
    );
    let table = InputStateTable::new();
    let (mut w, _) = setup(&p, &table);
    send(&mut w, &table, button(STICK, 4, true));
    send(&mut w, &table, button(STICK, 2, true));
    send(&mut w, &table, button(STICK, 4, false));
    send(&mut w, &table, button(STICK, 2, false));
    send(&mut w, &table, button(STICK, 2, true));
    assert_eq!(seen(), ["true true", "true false"]);
}

/// One binding on `kind` input 1 whose Condition (`tag`) tests stick button 9.
fn memory(kind: &str, tag: &str) -> (Wiring, InputStateTable) {
    let p = profile(
        &[(STICK, kind, "1", "r")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition(
                "c",
                tag,
                "all",
                &[stick_check("button", 9, &pressed(true))],
                &["t"],
                &["f"],
            ),
            root("r", &["c"]),
        ],
    );
    let table = InputStateTable::new();
    table.set_connected(STICK, true);
    let (w, _) = setup(&p, &table);
    (w, table)
}

fn truth(table: &InputStateTable, on: bool) {
    table.set(&button(STICK, 9, on));
}

#[test]
fn button_release_follows_press() {
    let (mut w, table) = memory("button", "condition");
    truth(&table, true);
    w.process_event(button(STICK, 1, true));
    truth(&table, false);
    w.process_event(button(STICK, 1, false));
    assert_eq!(seen(), ["true true", "true false"]);
    w.process_event(button(STICK, 1, true));
    truth(&table, true);
    w.process_event(button(STICK, 1, false));
    assert_eq!(seen(), ["false true", "false false"]);
}

#[test]
fn key_release_follows_press() {
    let p = profile(
        &[(UUID_KEYBOARD, "key", "30", "r")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition(
                "c",
                "condition",
                "all",
                &[stick_check("button", 9, &pressed(true))],
                &["t"],
                &["f"],
            ),
            root("r", &["c"]),
        ],
    );
    let table = InputStateTable::new();
    let (mut w, _) = setup(&p, &table);
    let key = |pressed| {
        Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code: 30,
                extended: false,
            },
            UUID_KEYBOARD,
            InputValue::Button(pressed),
        )
    };
    truth(&table, true);
    w.process_event(key(true));
    truth(&table, false);
    w.process_event(key(false));
    assert_eq!(seen(), ["true true", "true false"]);
}

#[test]
fn button_release_without_press_evaluates() {
    let (mut w, table) = memory("button", "condition");
    truth(&table, false);
    w.process_event(button(STICK, 1, false));
    assert_eq!(seen(), ["false false"]);
}

#[test]
fn hat_branch_change_centres_old_branch() {
    let (mut w, table) = memory("hat", "condition-hat");
    truth(&table, true);
    w.process_event(hat(STICK, 1, HatDirection::North));
    truth(&table, false);
    w.process_event(hat(STICK, 1, HatDirection::NorthEast));
    truth(&table, true);
    w.process_event(hat(STICK, 1, HatDirection::Center));
    assert_eq!(
        seen(),
        [
            "true north",
            "true center",
            "false north-east",
            "false center"
        ]
    );
}

#[test]
fn axis_evaluates_every_event_and_a_point_change_resets_the_boxes_after_the_old_point() {
    let (mut w, table) = memory("axis", "condition-axis");
    truth(&table, true);
    w.process_event(axis(STICK, 1, 0.5));
    w.process_event(axis(STICK, 1, 0.6));
    truth(&table, false);
    w.process_event(axis(STICK, 1, 0.25));
    assert_eq!(seen(), ["true 0.5", "true 0.6", "true reset", "false 0.25"]);
}

// A Condition read from a profile works as its binding's input type (05 S164), as
// the axis and hat Condition checks, as the old program ran them.
#[test]
fn a_loaded_condition_on_an_axis_switches_points_mid_move() {
    let (mut w, table) = memory("axis", "condition");
    truth(&table, true);
    w.process_event(axis(STICK, 1, 0.5));
    truth(&table, false);
    // Back to the centre goes along the point the test now picks, not the last one.
    w.process_event(axis(STICK, 1, 0.0));
    w.process_event(axis(STICK, 1, -0.4));
    truth(&table, true);
    w.process_event(axis(STICK, 1, 0.25));
    assert_eq!(
        seen(),
        [
            "true 0.5",
            "true reset",
            "false 0",
            "false -0.4",
            "false reset",
            "true 0.25"
        ]
    );
}

#[test]
fn a_loaded_condition_on_a_hat_rechecks_on_every_push() {
    let (mut w, table) = memory("hat", "condition");
    truth(&table, true);
    w.process_event(hat(STICK, 1, HatDirection::North));
    truth(&table, false);
    w.process_event(hat(STICK, 1, HatDirection::East));
    truth(&table, true);
    w.process_event(hat(STICK, 1, HatDirection::South));
    assert_eq!(
        seen(),
        [
            "true north",
            "true center",
            "false east",
            "false center",
            "true south"
        ]
    );
}

#[test]
fn an_error_takes_neither_point() {
    // A vJoy test on a key: "Invalid InputType", logged, no point.
    let bad = check(
        "vjoy",
        &format!(
            "{}{}{}{}",
            pressed(true),
            prop("int", "vjoy-id", "1"),
            prop("input_type", "input-type", "key"),
            prop("int", "input-id", "1")
        ),
    );
    let p = profile(
        &[(STICK, "button", "1", "r")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition("c", "condition", "all", &[bad], &["t"], &["f"]),
            root("r", &["c"]),
        ],
    );
    let table = InputStateTable::new();
    let (mut w, _) = setup(&p, &table);
    w.process_event(button(STICK, 1, true));
    w.process_event(button(STICK, 1, false));
    assert!(seen().is_empty());
}

#[test]
fn a_check_on_an_unplugged_stick_is_false() {
    // Unplugged input: "Button 1 is Released" is true while plugged in,
    // false once unplugged, whatever it checks (05 S146).
    let p = profile(
        &[(STICK, "button", "1", "r")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition(
                "c",
                "condition",
                "all",
                &[stick_check("button", 5, &pressed(false))],
                &["t"],
                &["f"],
            ),
            root("r", &["c"]),
        ],
    );
    let table = InputStateTable::new();
    let (mut w, _) = setup(&p, &table);
    table.set_connected(STICK, true);
    w.process_event(button(STICK, 1, true));
    table.set_connected(STICK, false);
    w.process_event(button(STICK, 1, false));
    w.process_event(button(STICK, 1, true));
    assert_eq!(seen(), ["true true", "true false", "false true"]);
}

/// One button binding whose Condition is `checks` joined by `op`.
fn single(op: &str, checks: &[String]) -> (Wiring, InputStateTable) {
    let p = profile(
        &[(STICK, "button", "1", "r")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition("c", "condition", op, checks, &["t"], &["f"]),
            root("r", &["c"]),
        ],
    );
    let table = InputStateTable::new();
    table.set_connected(STICK, true);
    let (w, _) = setup(&p, &table);
    (w, table)
}

fn tap(w: &mut Wiring) -> Vec<String> {
    w.process_event(button(STICK, 1, true));
    w.process_event(button(STICK, 1, false));
    seen()
}

#[test]
fn all_needs_every_test_and_any_one() {
    let checks = [
        stick_check("button", 5, &pressed(true)),
        stick_check("button", 6, &pressed(true)),
    ];
    let (mut all, table) = single("all", &checks);
    table.set(&button(STICK, 5, true));
    assert_eq!(tap(&mut all), ["false true", "false false"]);
    let (mut any, table) = single("any", &checks);
    table.set(&button(STICK, 5, true));
    assert_eq!(tap(&mut any), ["true true", "true false"]);
}

#[test]
fn range_and_direction_tests_read_axes_and_hats() {
    let range = stick_check(
        "axis",
        2,
        &comparator(
            "range",
            &format!(
                "{}{}",
                prop("float", "lower-limit", "0.2"),
                prop("float", "upper-limit", "0.8")
            ),
        ),
    );
    let direction = stick_check(
        "hat",
        1,
        &comparator(
            "direction",
            &format!(
                "{}{}",
                prop("hat_direction", "direction", "north"),
                prop("hat_direction", "direction", "east")
            ),
        ),
    );
    let (mut w, table) = single("all", &[range, direction]);
    table.set(&axis(STICK, 2, 0.5));
    table.set(&hat(STICK, 1, HatDirection::East));
    assert_eq!(tap(&mut w), ["true true", "true false"]);
    table.set(&hat(STICK, 1, HatDirection::South));
    assert_eq!(tap(&mut w), ["false true", "false false"]);
}

#[test]
fn keyboard_and_switched_on_tests() {
    let keys = |test: &str| {
        check(
            "keyboard",
            &format!(
                "{}<input>{}{}</input>",
                comparator(
                    "pressed",
                    &format!(
                        "{}{}",
                        prop("bool", "is-pressed", "True"),
                        prop("string", "test", test)
                    )
                ),
                prop("int", "scan-code", "30"),
                prop("bool", "is-extended", "False")
            ),
        )
    };
    let (mut w, table) = single("all", &[keys("pressed")]);
    table.set(&Event::new(
        InputType::Keyboard,
        InputId::Key {
            scan_code: 30,
            extended: false,
        },
        UUID_KEYBOARD,
        InputValue::Button(true),
    ));
    assert_eq!(tap(&mut w), ["true true", "true false"]);
    // Switched on reads the on/off, not the pressed state (05 S161).
    let (mut w, table) = single("all", &[keys("switched")]);
    assert_eq!(tap(&mut w), ["false true", "false false"]);
    // A press and release while a Run is on switch the key on (02 S41a), as the program does.
    table.run_started();
    for down in [true, false] {
        table.set(&Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code: 30,
                extended: false,
            },
            UUID_KEYBOARD,
            InputValue::Button(down),
        ));
    }
    assert_eq!(tap(&mut w), ["true true", "true false"]);
}

#[test]
fn vjoy_and_logical_device_tests_read_the_outputs() {
    let vjoy = check(
        "vjoy",
        &format!(
            "{}{}{}{}",
            pressed(true),
            prop("int", "vjoy-id", "2"),
            prop("input_type", "input-type", "button"),
            prop("int", "input-id", "7")
        ),
    );
    let logical = |uid: &str| {
        check(
            "logical_device",
            &format!(
                "{}{}{}{}",
                comparator(
                    "range",
                    &format!(
                        "{}{}",
                        prop("float", "lower-limit", "0.5"),
                        prop("float", "upper-limit", "1.0")
                    )
                ),
                prop("input_type", "input-type", "axis"),
                prop("int", "input-id", "1"),
                prop("string", "uid", uid)
            ),
        )
    };
    let (mut w, table) = single("all", &[vjoy.clone(), logical("a1")]);
    assert_eq!(tap(&mut w), ["false true", "false false"]);
    table.set_vjoy(2, InputType::JoystickButton, 7, InputValue::Button(true));
    w.logical_device()
        .update(InputType::JoystickAxis, 1, InputValue::Axis(0.75));
    assert_eq!(tap(&mut w), ["true true", "true false"]);
    // A control the Logical Device lacks never fulfils the test.
    let (mut w, table) = single("any", &[logical("gone")]);
    table.set_vjoy(2, InputType::JoystickButton, 7, InputValue::Button(true));
    assert_eq!(tap(&mut w), ["false true", "false false"]);
}

#[test]
fn the_release_after_a_mode_change_goes_to_the_press_point() {
    // 06 S38: the Condition waits for the end, and the Foreign release goes along the point
    // that took the press, never a newly picked one.
    let (mut w, table) = memory("button", "condition");
    truth(&table, true);
    w.process_event(button(STICK, 1, true));
    w.apply(Request::SwitchMode("Other".into()));
    truth(&table, false);
    w.process_event(button(STICK, 1, false));
    assert_eq!(seen(), ["true true", "true false"]);
}

#[test]
fn a_condition_with_an_unknown_comparator_fails_the_build() {
    // 29: one with no comparator at all is left out instead (the test below); a finished one
    // whose comparator type does not exist still fails the build.
    let comp = format!(
        "<comparator>{}</comparator>",
        prop("string", "comparator-type", "bogus")
    );
    let p = profile(
        &[(STICK, "button", "1", "r")],
        &[
            condition(
                "c",
                "condition",
                "all",
                &[check("current_input", &comp)],
                &[],
                &[],
            ),
            root("r", &["c"]),
        ],
    );
    assert!(crate::testkit::strict(Wiring::build(&p, &factory_all())).is_err());
}

fn range_comparator() -> String {
    comparator(
        "range",
        &(prop("float", "lower-limit", "-1.0") + &prop("float", "upper-limit", "1.0")),
    )
}

/// `RangeComparator` on a hat input raises a TypeError in the old program, which
/// the Condition does not catch (it catches `GremlinError` only, select functors): the
/// call ends with the error and no point is taken. Not the same as a `GremlinError` (below),
/// which is caught and logged by the Condition itself.
#[test]
fn a_range_test_on_a_hat_is_raised_as_python_does() {
    let table = InputStateTable::new();
    table.set_connected(STICK, true);
    let check = Check {
        kind: ConditionType::Joystick,
        comparator: Comparator::Range {
            lower: -1.0,
            upper: 1.0,
        },
        states: vec![State::Joystick {
            device: normalize_guid(STICK),
            input_type: InputType::JoystickHat,
            id: 1,
            osc_uid: None,
        }],
    };
    let logical = LogicalDevice::new(Vec::new());
    let reads = Reads {
        inputs: &table,
        logical: &logical,
        osc: None,
        mode: "Default",
    };
    let value = Value::new(InputValue::Button(true), ModeType::Native);
    assert_eq!(
        check.evaluate(&value, &reads),
        Err(Failure::Raised(
            "a range can't be tested against a hat direction".to_owned()
        ))
    );
    // `states[0]` of no states is an IndexError.
    for comp in [
        Comparator::Range {
            lower: -1.0,
            upper: 1.0,
        },
        Comparator::Direction(Vec::new()),
    ] {
        let none = Check {
            kind: ConditionType::CurrentInput,
            comparator: comp,
            states: Vec::new(),
        };
        assert_eq!(
            none.evaluate(&value, &reads),
            Err(Failure::Raised("index out of range".to_owned()))
        );
    }
    // A wrong input type is a `GremlinError`: caught by the Condition.
    let bad = Check {
        kind: ConditionType::Joystick,
        comparator: Comparator::Pressed {
            is_pressed: true,
            switched: false,
        },
        states: vec![State::Joystick {
            device: normalize_guid(STICK),
            input_type: InputType::Keyboard,
            id: 1,
            osc_uid: None,
        }],
    };
    assert!(matches!(
        bad.evaluate(&value, &reads),
        Err(Failure::Gremlin(_))
    ));
}

/// `select` panics with the old program's text for a raised error, and takes no point and keeps
/// the last point for a `GremlinError`; through the wiring the binding ends and nothing runs.
#[test]
fn a_raised_test_ends_the_binding_and_takes_neither_point() {
    let bad = stick_check("hat", 1, &range_comparator());
    let p = profile(
        &[(STICK, "button", "1", "r")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition("c", "condition", "all", &[bad], &["t"], &["f"]),
            root("r", &["c"]),
        ],
    );
    let table = InputStateTable::new();
    table.set_connected(STICK, true);
    let (mut w, _) = setup(&p, &table);
    // An error is logged by the event handler; the loop goes on.
    w.process_event(button(STICK, 1, true));
    w.process_event(button(STICK, 1, false));
    assert!(seen().is_empty());

    let cond = Condition {
        activation: Activation::new(ActivationMode::Both),
        behavior: InputType::JoystickButton,
        operator: Operator::All,
        tests: vec![Test::State(Check {
            kind: ConditionType::CurrentInput,
            comparator: Comparator::Direction(Vec::new()),
            states: Vec::new(),
        })],
        words: vec![ConditionWords::default()],
        logical: LogicalDevice::new(Vec::new()),
        osc: None,
        false_connected: false,
        cache: None,
        stopped: None,
    };
    let value = Value::new(InputValue::Button(true), ModeType::Native);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cond.select(&value, &table, "Default")
    }))
    .expect_err("the condition raises");
    assert_eq!(
        gremlin_core::log::panic_text(caught.as_ref()),
        "index out of range"
    );
}

/// Everything neutral; vJoy 1 couldn't be opened, vJoy 2 is only missing.
struct FailedVJoy;

impl InputState for FailedVJoy {
    fn axis_value(&self, _: &str, _: &ControlId) -> f64 {
        0.0
    }
    fn button_pressed(&self, _: &str, _: &ControlId) -> bool {
        false
    }
    fn button_switched_on(&self, _: &str, _: &ControlId) -> bool {
        false
    }
    fn hat_direction(&self, _: &str, _: &ControlId) -> HatDirection {
        HatDirection::Center
    }
    fn key_pressed(&self, _: u32, _: bool) -> bool {
        false
    }
    fn key_switched_on(&self, _: u32, _: bool) -> bool {
        false
    }
    fn device_connected(&self, _: &str) -> bool {
        true
    }
    fn vjoy_value(&self, _: u32, input_type: InputType, _: u32) -> InputValue {
        gremlin_core::wiring::neutral(input_type)
    }
    fn vjoy_failure(&self, vjoy_id: u32, _: InputType, _: u32) -> Option<String> {
        (vjoy_id == 1).then(|| "vJoy 1 unavailable: broken".to_owned())
    }
}

/// 114 (06 Q10): a Condition on a vJoy output whose driver fails takes neither point, pauses
/// the profile and shows one error box; an output that is only missing reads neutral (S48).
#[test]
fn a_condition_on_a_failing_vjoy_pauses_the_profile_once() {
    use std::sync::Mutex;
    for (vjoy_id, pauses) in [("1", true), ("2", false)] {
        let on_vjoy = check(
            "vjoy",
            &format!(
                "{}{}{}{}",
                pressed(false),
                prop("int", "vjoy-id", vjoy_id),
                prop("input_type", "input-type", "button"),
                prop("int", "input-id", "3"),
            ),
        );
        let p = profile(
            &[(STICK, "button", "1", "r")],
            &[
                root("r", &["c"]),
                condition("c", "condition", "all", &[on_vjoy], &["yes"], &["no"]),
                rec("yes", "yes"),
                rec("no", "no"),
            ],
        );
        let (mut w, _) = setup(&p, &InputStateTable::new());
        w.set_input_state(Box::new(FailedVJoy));
        let shown: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let sink = Arc::clone(&shown);
        w.set_error_sink(Arc::new(move |title: &str, text: &str| {
            let mut shown = gremlin_core::sync::lock(&sink);
            shown.push((title.to_owned(), text.to_owned()));
        }));
        seen();
        for _ in 0..3 {
            w.process_event(button(STICK, 1, true));
            w.process_event(button(STICK, 1, false));
        }
        assert_eq!(w.is_active(), !pauses);
        let shown = gremlin_core::sync::lock(&shown).clone();
        if pauses {
            assert!(seen().is_empty(), "neither point is taken");
            assert_eq!(
                shown,
                [(
                    "Error encountered with vJoy.".to_owned(),
                    "vJoy 1 unavailable: broken".to_owned()
                )]
            );
        } else {
            assert_eq!(seen().len(), 6, "the true point, as before");
            assert!(shown.is_empty());
        }
    }
}

// ---- An OSC input by its uid (09 S159) -------------

/// A Joystick test on an OSC input: saved as `kind` number `id`, with `uid` when given.
fn osc_check(kind: &str, id: u32, uid: Option<&str>, comp: &str) -> String {
    let uid = uid
        .map(|u| prop("string", "osc-uid", u))
        .unwrap_or_default();
    check(
        "joystick",
        &format!(
            "{comp}<input>{}{}{}{uid}</input>",
            prop("uuid", "device-guid", UUID_OSC),
            prop("input_type", "input-type", kind),
            prop("int", "input-id", &id.to_string())
        ),
    )
}

/// A Condition on button 1 (the Test Stick) testing `check`, reading OSC's rows `osc`.
fn osc_setup(
    check: String,
    osc: &std::sync::Arc<FakeOsc>,
    table: &InputStateTable,
) -> (Wiring, Recorder) {
    let p = profile(
        &[(STICK, "button", "1", "r")],
        &[
            rec("t", "true"),
            rec("f", "false"),
            condition("c", "condition", "all", &[check], &["t"], &["f"]),
            root("r", &["c"]),
        ],
    );
    let mut f = factory_all();
    f.set_osc_runtime(osc.clone());
    let (mut w, rec) = wiring(&p, &f, LogicalDevice::default());
    w.set_input_state(Box::new(table.clone()));
    (w, rec)
}

fn osc_button(number: u32, pressed: bool) -> Event {
    button(UUID_OSC, number, pressed)
}

#[test]
fn an_osc_condition_follows_its_uid_not_the_saved_number() {
    // Saved as button 5, uid "fire"; OSC's file now numbers "fire" 7: the test reads 7.
    let osc = FakeOsc::with_rows(&[("fire", InputType::JoystickButton, 7)]);
    let table = InputStateTable::new();
    let (mut w, _) = osc_setup(
        osc_check("button", 5, Some("fire"), &pressed(true)),
        &osc,
        &table,
    );
    send(&mut w, &table, osc_button(5, true));
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(seen(), ["false true"]);
    send(&mut w, &table, button(STICK, 1, false));
    send(&mut w, &table, osc_button(7, true));
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(seen().last().map(String::as_str), Some("true true"));
    // The input is renumbered while the Run goes on: the next test reads the new number.
    send(&mut w, &table, button(STICK, 1, false));
    send(&mut w, &table, osc_button(7, false));
    osc.renumber("fire", 9);
    send(&mut w, &table, osc_button(9, true));
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(seen().last().map(String::as_str), Some("true true"));
}

#[test]
fn an_osc_condition_with_no_uid_binds_to_the_input_of_its_number() {
    // resolve_osc_reference(None, type, number): the input with that number, and its uid.
    let osc = FakeOsc::with_rows(&[("fire", InputType::JoystickButton, 5)]);
    let table = InputStateTable::new();
    let (mut w, _) = osc_setup(osc_check("button", 5, None, &pressed(true)), &osc, &table);
    osc.renumber("fire", 8);
    send(&mut w, &table, osc_button(8, true));
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(seen().last().map(String::as_str), Some("true true"));
}

#[test]
fn an_osc_condition_whose_input_is_gone_takes_neither_point() {
    // The uid is not in OSC's file: never re-targeted by number (D-09-OSC-FILE 2), the
    // host is told (trace), and neither point is taken (MissingOscInput is a GremlinError).
    let osc = FakeOsc::with_rows(&[("other", InputType::JoystickButton, 5)]);
    let table = InputStateTable::new();
    let (mut w, _) = osc_setup(
        osc_check("button", 5, Some("gone"), &pressed(true)),
        &osc,
        &table,
    );
    send(&mut w, &table, osc_button(5, true));
    send(&mut w, &table, button(STICK, 1, true));
    send(&mut w, &table, button(STICK, 1, false));
    assert!(seen().is_empty());
    assert!(osc.calls().contains(&"condition-missing gone".to_owned()));
}

#[test]
fn an_osc_condition_goes_missing_when_the_input_is_removed_mid_run() {
    let osc = FakeOsc::with_rows(&[("fire", InputType::JoystickButton, 5)]);
    let table = InputStateTable::new();
    let (mut w, _) = osc_setup(
        osc_check("button", 5, Some("fire"), &pressed(true)),
        &osc,
        &table,
    );
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(seen(), ["false true"]);
    send(&mut w, &table, button(STICK, 1, false));
    seen();
    osc.remove("fire");
    send(&mut w, &table, button(STICK, 1, true));
    assert!(seen().is_empty());
}

/// 29: a Current Input condition with no test (a damaged file) leaves its Condition out of
/// the Run; the other binding on the same input still runs (05 S45, S99). Old code: the build
/// failed with "Missing comparator", so no Run.
#[test]
fn a_current_input_condition_with_no_test_is_left_out_and_the_rest_runs() {
    let p = profile(
        &[(STICK, "button", "2", "r"), (STICK, "button", "2", "r2")],
        &[
            rec("t", "true"),
            condition(
                "c",
                "condition",
                "all",
                &[check("current_input", "")],
                &["t"],
                &[],
            ),
            root("r", &["c"]),
            rec("o", "other"),
            root("r2", &["o"]),
        ],
    );
    let table = InputStateTable::new();
    let (mut w, _) = setup(&p, &table);
    send(&mut w, &table, button(STICK, 2, true));
    assert_eq!(seen(), ["other true"]);
}

// ---- 06 S196, 13 S147: why a Condition stops its binding --------------------------------

/// The bound stick of the reason tests, apart from the other tests' Test Stick.
const WATCHED: &str = "7e570002-0002-7e57-7e57-000000000002";
/// The bound stick of the point test, so that the reason tests running beside it see none of
/// its records.
const BRANCHED: &str = "7e570003-0003-7e57-7e57-000000000003";

/// Keeps the reason records of one stick (and asks for one for every event).
struct Records(
    std::sync::Mutex<Vec<gremlin_core::wiring::PathRecord>>,
    &'static str,
);

impl gremlin_core::wiring::RunObserver for Records {
    fn path(&self, record: &gremlin_core::wiring::PathRecord) {
        if guid_key(&record.device) == guid_key(self.1) {
            gremlin_core::sync::lock(&self.0).push(record.clone());
        }
    }

    fn wants_path(&self) -> bool {
        true
    }
}

/// Button 1 of `device` runs the start "r" of `library`, with Map to vJoy too; the Run's build
/// names the Test Stick "Throttle" (the program's names).
fn watched_wiring(device: &str, library: &[String]) -> (Wiring, Recorder, InputStateTable) {
    let p = profile(&[(device, "button", "1", "r")], library);
    let mut f = factory_all();
    crate::map_to_vjoy::register(&mut f);
    f.set_device_namer(Arc::new(|guid: &str, held: &str| {
        if guid_key(guid) == guid_key(STICK) {
            "Throttle".to_owned()
        } else {
            held.to_owned()
        }
    }));
    let table = InputStateTable::new();
    table.set_connected(STICK, true);
    let (mut w, rec) = wiring(&p, &f, LogicalDevice::default());
    w.set_input_state(Box::new(table.clone()));
    (w, rec, table)
}

/// The watched stick's button 1 runs a Condition of `checks` (All) with a true connection only.
fn reasons_wiring(checks: &[String]) -> (Wiring, InputStateTable) {
    reasons_wiring_on(WATCHED, checks)
}

/// [`reasons_wiring`] bound to `device`: a test that records gets a stick of its own, so the
/// tests running beside it see none of its records.
fn reasons_wiring_on(device: &str, checks: &[String]) -> (Wiring, InputStateTable) {
    let (w, _, table) = watched_wiring(
        device,
        &[
            rec("t", "true"),
            condition("c", "condition", "all", checks, &["t"], &[]),
            root("r", &["c"]),
        ],
    );
    (w, table)
}

/// A Map to vJoy of the binding's button to vJoy 1 button `output`.
fn map_button(id: &str, output: u32) -> String {
    action(
        id,
        "map-to-vjoy",
        &[
            prop("int", "vjoy-device-id", "1"),
            prop("int", "vjoy-input-id", &output.to_string()),
            prop("input_type", "vjoy-input-type", "button"),
            prop("bool", "button-inverted", "False"),
            prop("activation-mode", "activation-mode", "both"),
        ]
        .concat(),
    )
}

/// The reason records of `device` while `run` runs.
fn recorded(device: &'static str, run: impl FnOnce()) -> Vec<gremlin_core::wiring::PathRecord> {
    let watch = Arc::new(Records(std::sync::Mutex::default(), device));
    let id = gremlin_core::wiring::observers()
        .add(Arc::clone(&watch) as Arc<dyn gremlin_core::wiring::RunObserver>);
    run();
    gremlin_core::wiring::observers().remove(id);
    let kept = gremlin_core::sync::lock(&watch.0);
    kept.clone()
}

/// The point and connection the Condition box "c" took in `record`, in run order (16 S108).
fn taken(record: &gremlin_core::wiring::PathRecord) -> Vec<(String, String)> {
    record
        .steps
        .iter()
        .filter(|step| step.box_id == "c")
        .flat_map(|step| &step.took)
        .map(|t| (t.point.clone(), t.connection.clone()))
        .collect()
}

/// 06 S196, 13 S147 (to-do 244): a false Condition with a connection on its false point sends the
/// press along it, so its binding ran: the record names each box that ran, the Condition with the
/// point and connection it took, and the outputs, live and in `binding.explain`; a true test names
/// the true point's. As in test/behaviour/profiles/condition_untimed.xml: button 1's Condition on
/// button 2, true to vJoy 1 button 1, false to vJoy 1 button 2. Fails on today's code: the
/// Condition keeps lists of actions (`true-actions`, `false-actions`) and never emits along a
/// point, so nothing runs from a format 17 box and no step is recorded.
#[test]
fn the_record_names_the_point_a_condition_took_with_its_boxes_and_outputs() {
    let (mut w, rec, table) = watched_wiring(
        BRANCHED,
        &[
            map_button("t", 1),
            map_button("f", 2),
            condition(
                "c",
                "condition",
                "all",
                &[stick_check("button", 2, &pressed(true))],
                &["t"],
                &["f"],
            ),
            root("r", &["c"]),
        ],
    );
    let explained = w.explain(BRANCHED, "button 1", Some(1.0)).unwrap();
    assert!(explained.bindings[0].ran, "{explained:?}");
    assert_eq!(explained.bindings[0].why, Reason::Ran);
    assert_eq!(explained.actions, ["Condition", "Map to vJoy"]);
    assert_eq!(explained.outputs, ["vJoy 1 button 2"]);
    assert!(writes(&rec).is_empty(), "explain wrote an output");

    let records = recorded(BRANCHED, || w.process_event(button(BRANCHED, 1, true)));
    assert_eq!(writes(&rec), [VJoyWrite::Button(2, true)]);
    assert_eq!(records.len(), 1, "{records:?}");
    assert!(records[0].bindings[0].ran);
    assert_eq!(records[0].actions, explained.actions);
    assert_eq!(records[0].outputs, explained.outputs);
    let false_point = [("false".to_owned(), "c-c-false-1".to_owned())];
    assert_eq!(taken(&records[0]), false_point, "{records:?}");
    // The release goes along the point the press took: the same record.
    let records = recorded(BRANCHED, || w.process_event(button(BRANCHED, 1, false)));
    assert_eq!(writes(&rec), [VJoyWrite::Button(2, false)]);
    assert_eq!(records[0].actions, explained.actions);
    assert_eq!(taken(&records[0]), false_point);

    table.set(&button(STICK, 2, true));
    let explained = w.explain(BRANCHED, "button 1", Some(1.0)).unwrap();
    assert!(explained.bindings[0].ran);
    assert_eq!(explained.actions, ["Condition", "Map to vJoy"]);
    assert_eq!(explained.outputs, ["vJoy 1 button 1"]);
    let records = recorded(BRANCHED, || w.process_event(button(BRANCHED, 1, true)));
    assert_eq!(writes(&rec), [VJoyWrite::Button(1, true)]);
    assert_eq!(records[0].actions, explained.actions);
    assert_eq!(records[0].outputs, ["vJoy 1 button 1"]);
    assert_eq!(
        taken(&records[0]),
        [("true".to_owned(), "c-c-true-1".to_owned())]
    );
}

fn throttle_button_2() -> Reason {
    Reason::ConditionFalse {
        condition: "Throttle Button 2 isn't held".into(),
    }
}

/// 06 S196 (FT-PATH-REASONS 1; question 1 a), 16 S109: while a record is built, a false
/// Condition gives its binding "not run: condition false" with the false test's own words
/// ("Throttle Button 2 isn't held"), the device named as the Run's build named it. `binding.explain` (13 S147; FT-PATH-REASONS 2) answers
/// the same without running anything, and "ran" once the test is true. Fails on the old code:
/// the Condition noted nothing (the record said "ran"), the factory had no device names and
/// `Action` had no `explain`.
#[test]
fn a_false_condition_names_another_devices_false_test_live_and_in_explain() {
    let (mut w, table) = reasons_wiring(&[stick_check("button", 2, &pressed(true))]);
    let records = recorded(WATCHED, || w.process_event(button(WATCHED, 1, true)));
    assert_eq!(records.len(), 1, "{records:?}");
    let live = &records[0].bindings[0];
    assert!(!live.ran);
    assert_eq!(live.why, throttle_button_2());
    let line = records[0].line_text();
    assert!(
        line.contains("binding 1 (Default) not run: Throttle Button 2 isn't held"),
        "{line}"
    );
    seen();
    let explained = w.explain(WATCHED, "button 1", None).unwrap();
    assert!(!explained.bindings[0].ran);
    assert_eq!(explained.bindings[0].why, throttle_button_2());
    table.set(&button(STICK, 2, true));
    let explained = w.explain(WATCHED, "button 1", None).unwrap();
    assert!(explained.bindings[0].ran);
    assert_eq!(explained.bindings[0].why, Reason::Ran);
    assert!(seen().is_empty(), "explain ran an action");
}

/// A Joystick test on `device`'s `kind` input `id`.
fn device_check(device: &str, kind: &str, id: u32, comp: &str) -> String {
    check(
        "joystick",
        &format!(
            "{comp}<input>{}{}{}</input>",
            prop("uuid", "device-guid", device),
            prop("input_type", "input-type", kind),
            prop("int", "input-id", &id.to_string())
        ),
    )
}

/// 06 S196, 16 S109 (PF2-CC routed 1-2): a false Condition's reason is the test's own words with
/// the binding's own device left out, and the chart's stop and Trace's Path row say the same
/// words for one press: "stopped here: Button 2 isn't held (nothing on false)" and "not run:
/// Button 2 isn't held". A test of another device keeps its device name (see
/// `a_false_condition_names_another_devices_false_test_live_and_in_explain`). Fails on the old
/// code: the words were "condition false (Unnamed device Button 2 isn't held)" and named the
/// binding's own device.
#[test]
fn the_chart_stop_and_the_path_row_say_the_same_plain_words_for_one_press() {
    const OWN: &str = "7e570005-0005-7e57-7e57-000000000005";
    let (mut w, _) = reasons_wiring_on(OWN, &[device_check(OWN, "button", 2, &pressed(true))]);
    let records = recorded(OWN, || w.process_event(button(OWN, 1, true)));
    assert_eq!(records.len(), 1, "{records:?}");
    let record = &records[0];
    let why = &record.bindings[0].why;
    assert_eq!(record.steps[0].stop.as_ref(), Some(why));
    assert_eq!(why.words(), "Button 2 isn't held");
    assert_eq!(
        why.stop_words(),
        format!("{} (nothing on false)", why.words())
    );
    let line = record.line_text();
    assert!(
        line.contains("binding 1 (Default) not run: Button 2 isn't held"),
        "{line}"
    );
    assert!(
        line.contains("(stopped here: Button 2 isn't held (nothing on false))"),
        "{line}"
    );
    let explained = w.explain(OWN, "button 1", None).unwrap();
    assert_eq!(explained.bindings[0].why.words(), "Button 2 isn't held");
}

/// 06 S198, 16 S109, 06 S196 (CHECK-PF4-WORDS should-fix 1): one Condition box, reached by a
/// binding of the Stick and one of the Throttle, tests Throttle Button 3. It is one run object,
/// so its words are picked by the binding that ran, not by the first start that reached it: a
/// press on the Stick says "Throttle Button 3 isn't held", a press on the Throttle "Button 3
/// isn't held", live, for the release too, and in `binding.explain`. Fails on the old code: the
/// box took the words of the first start's device (the Stick's), so the Throttle's press named
/// "Throttle Button 3" too.
#[test]
fn a_condition_shared_by_two_devices_bindings_names_each_ones_own_device_alone() {
    const STICK_ID: &str = "7e570007-0007-7e57-7e57-000000000007";
    const THROTTLE_ID: &str = "7e570008-0008-7e57-7e57-000000000008";
    let p = profile(
        &[
            (STICK_ID, "button", "1", "r"),
            (THROTTLE_ID, "button", "1", "r"),
        ],
        &[
            rec("t", "true"),
            condition(
                "c",
                "condition",
                "all",
                &[device_check(THROTTLE_ID, "button", 3, &pressed(true))],
                &["t"],
                &[],
            ),
            root("r", &["c"]),
        ],
    );
    let mut f = factory_all();
    f.set_device_namer(Arc::new(|guid: &str, held: &str| match guid_key(guid) {
        key if key == guid_key(STICK_ID) => "Stick".to_owned(),
        key if key == guid_key(THROTTLE_ID) => "Throttle".to_owned(),
        _ => held.to_owned(),
    }));
    let table = InputStateTable::new();
    table.set_connected(STICK_ID, true);
    table.set_connected(THROTTLE_ID, true);
    let (mut w, _) = wiring(&p, &f, LogicalDevice::default());
    w.set_input_state(Box::new(table.clone()));
    for (device, words) in [
        (STICK_ID, "Throttle Button 3 isn't held"),
        (THROTTLE_ID, "Button 3 isn't held"),
    ] {
        let not_run = format!("binding 1 (Default) not run: {words}");
        for pressed in [true, false] {
            let records = recorded(device, || w.process_event(button(device, 1, pressed)));
            assert_eq!(records.len(), 1, "{records:?}");
            assert_eq!(records[0].bindings[0].why.words(), words);
            let line = records[0].line_text();
            assert!(line.contains(&not_run), "{line}");
            assert!(
                line.contains(&format!("(stopped here: {words} (nothing on false))")),
                "{line}"
            );
        }
        let explained = w.explain(device, "button 1", None).unwrap();
        assert_eq!(explained.bindings[0].why.words(), words);
    }
    assert!(seen().is_empty(), "a false test ran the true point");
}

/// 06 S196: only the false conditions are named; a test of the binding's own input reads
/// nothing else, so a Condition false on that alone says "condition false" with no bracket.
/// Fails on the old code: no Condition gave a reason (`explain` answered "ran").
#[test]
fn only_the_false_conditions_are_named() {
    let (w, _) = reasons_wiring(&[
        stick_check("button", 2, &pressed(true)),
        check("current_input", &pressed(true)),
    ]);
    let explained = w.explain(WATCHED, "button 1", None).unwrap();
    assert_eq!(explained.bindings[0].why, throttle_button_2());
    let (w, _) = reasons_wiring(&[check("current_input", &pressed(false))]);
    let explained = w.explain(WATCHED, "button 1", None).unwrap();
    assert!(!explained.bindings[0].ran);
    assert!(
        explained
            .line_text()
            .contains("binding 1 (Default) not run: condition false"),
        "{}",
        explained.line_text()
    );
    // No test is named: the reason has no words (the stop's own "(nothing on false)" is
    // the Path row's, 16 S109).
    assert_eq!(
        explained.bindings[0].why,
        Reason::ConditionFalse {
            condition: String::new()
        }
    );
}

/// 16 S107, S109 (PF fault N5): the release of a press that a false Condition stopped goes along
/// the same false point, with nothing on it: it stops at the Condition too, with the same reason,
/// live and in `binding.explain`. Fails on the old code: the release's record said the binding
/// ran, with the Condition a box that ran and sent nothing (lit green on the chart), and explain
/// said "ran".
#[test]
fn the_release_of_a_press_a_false_condition_stopped_stops_there_too() {
    const RELEASED: &str = "7e570004-0004-7e57-7e57-000000000004";
    let (mut w, _) = reasons_wiring_on(RELEASED, &[stick_check("button", 2, &pressed(true))]);
    let records = recorded(RELEASED, || w.process_event(button(RELEASED, 1, true)));
    assert_eq!(records[0].bindings[0].why, throttle_button_2());
    let explained = w.explain(RELEASED, "button 1", Some(0.0)).unwrap();
    assert!(!explained.bindings[0].ran, "{explained:?}");
    assert_eq!(explained.bindings[0].why, throttle_button_2());
    let records = recorded(RELEASED, || w.process_event(button(RELEASED, 1, false)));
    assert_eq!(records.len(), 1, "{records:?}");
    let release = &records[0];
    assert!(!release.bindings[0].ran, "{release:?}");
    assert_eq!(release.bindings[0].why, throttle_button_2());
    let stops: Vec<Option<&Reason>> = release.steps.iter().map(|s| s.stop.as_ref()).collect();
    assert_eq!(stops, [Some(&throttle_button_2())]);
    seen();
}

/// 16 S109 (CHECK-PF-LIGHTS nit 6): the release says the press's reason, even when the tests
/// read otherwise by then: it stops because its press stopped. Fails on the old code (the
/// release ran) and on a reason worked out again at the release ("condition false" with no
/// words, the test reading true by then).
#[test]
fn a_stopped_press_gives_its_release_the_press_s_reason() {
    const KEPT: &str = "7e570005-0005-7e57-7e57-000000000005";
    let (mut w, table) = reasons_wiring_on(KEPT, &[stick_check("button", 2, &pressed(true))]);
    recorded(KEPT, || w.process_event(button(KEPT, 1, true)));
    table.set(&button(STICK, 2, true));
    let explained = w.explain(KEPT, "button 1", Some(0.0)).unwrap();
    assert_eq!(explained.bindings[0].why, throttle_button_2());
    let records = recorded(KEPT, || w.process_event(button(KEPT, 1, false)));
    assert_eq!(
        records[0].bindings[0].why,
        throttle_button_2(),
        "{records:?}"
    );
    seen();
}

/// 16 S43, S109 (CHECK-PF-LIGHTS nit 7): a release after a mode change goes along the press's
/// point only, and where a false test stopped the press, it stops there with the press's
/// reason. Fails on the old code: the release in the other mode went along the false point with
/// no reason (the Condition ran and sent nothing).
#[test]
fn a_stopped_press_s_release_in_another_mode_stops_there_too() {
    const MOVED: &str = "7e570006-0006-7e57-7e57-000000000006";
    let (mut w, _) = reasons_wiring_on(MOVED, &[stick_check("button", 2, &pressed(true))]);
    recorded(MOVED, || w.process_event(button(MOVED, 1, true)));
    w.apply(Request::SwitchMode("Other".into()));
    let records = recorded(MOVED, || w.process_event(button(MOVED, 1, false)));
    let stops: Vec<Option<&Reason>> = records
        .iter()
        .flat_map(|r| r.steps.iter().map(|s| s.stop.as_ref()))
        .collect();
    assert_eq!(stops, [Some(&throttle_button_2())], "{records:?}");
    seen();
}
