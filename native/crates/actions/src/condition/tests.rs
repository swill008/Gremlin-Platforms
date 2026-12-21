// SPDX-License-Identifier: GPL-3.0-only

//! Condition's tests: test/behaviour/test_condition.py, the condition part of
//! test_condition_tempo.py, and test/unit/test_condition_branch_memory.py,
//! test_condition_unplugged.py, test_action_condition.py (reading).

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

/// Records "label value" for every value, and "label reset" (`_BranchRecorder`).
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

fn condition(id: &str, tag: &str, op: &str, checks: &[String], t: &[&str], f: &[&str]) -> String {
    action(
        id,
        tag,
        &format!(
            "{}{}{}{}{}",
            prop("string", "logical-operator", op),
            checks.concat(),
            ids("true-actions", t),
            ids("false-actions", f),
            prop("activation-mode", "activation-mode", "both")
        ),
    )
}

fn factory_all() -> ActionFactory {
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
/// input runs a press-only map when true, a release-only one when false.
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
    // Button 2 is up: the false list maps to vJoy 2.
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(writes(&rec), [VJoyWrite::Button(2, true)]);
    send(&mut w, &table, button(STICK, 1, false));
    rec.take();
    // Button 2 is down: the true list maps to vJoy 1.
    send(&mut w, &table, button(STICK, 2, true));
    send(&mut w, &table, button(STICK, 1, true));
    assert_eq!(writes(&rec), [VJoyWrite::Button(1, true)]);
}

#[test]
fn release_during() {
    // The release follows the press into the true list (05 S145).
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
    // The release follows the press into the true list, whose map is press-only: the
    // output stays on.
    let table = InputStateTable::new();
    let (mut w, rec) = setup(&untimed(), &table);
    send(&mut w, &table, button(STICK, 3, true));
    send(&mut w, &table, button(STICK, 3, false));
    assert_eq!(writes(&rec), [VJoyWrite::Button(3, true)]);
}

#[test]
fn condition_in_front_of_a_timed_action_keeps_the_press_list() {
    // test_condition_tempo.py, the condition part: button 2's Condition (button 4
    // pressed); button 4 let go before button 2 still sends the release to the true list.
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
fn axis_evaluates_every_event_and_a_branch_change_resets_the_old_list() {
    let (mut w, table) = memory("axis", "condition-axis");
    truth(&table, true);
    w.process_event(axis(STICK, 1, 0.5));
    w.process_event(axis(STICK, 1, 0.6));
    truth(&table, false);
    w.process_event(axis(STICK, 1, 0.25));
    assert_eq!(seen(), ["true 0.5", "true 0.6", "true reset", "false 0.25"]);
}

// A Condition read from a profile works as its binding's input type (05 S164), as
// test/behaviour/test_condition_axis_hat.py checks on the Python program.
#[test]
fn a_loaded_condition_on_an_axis_switches_lists_mid_move() {
    let (mut w, table) = memory("axis", "condition");
    truth(&table, true);
    w.process_event(axis(STICK, 1, 0.5));
    truth(&table, false);
    // Back to the centre goes to the list the test now picks, not the last one.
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
fn an_error_runs_neither_list() {
    // A vJoy test on a key: "Invalid InputType" (condition.py:676), logged, no list.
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
    // test_condition_unplugged.py: "Button 1 is Released" is true while plugged in,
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
fn the_release_after_a_mode_change_goes_to_the_press_list() {
    // 06 S38: the Condition waits for the end, and the Foreign release goes to the list
    // that ran the press, never to a newly picked one.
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
    assert!(Wiring::build(&p, &factory_all()).is_err());
}

fn range_comparator() -> String {
    comparator(
        "range",
        &(prop("float", "lower-limit", "-1.0") + &prop("float", "upper-limit", "1.0")),
    )
}

/// `RangeComparator` on a hat input raises a TypeError in Python (comparator.py:62), which
/// the Condition does not catch (it catches `GremlinError` only, `_select_functors`): the
/// call ends with the error and no list runs. Not the same as a `GremlinError` (below),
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
    };
    let value = Value::new(InputValue::Button(true), ModeType::Native);
    assert_eq!(
        check.evaluate(&value, &reads),
        Err(Failure::Raised(
            "'<=' not supported between instances of 'float' and 'HatDirection'".to_owned()
        ))
    );
    // `states[0]` of no states is an IndexError (comparator.py:62, 155).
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
            Err(Failure::Raised("list index out of range".to_owned()))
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

/// `select` panics with Python's text for a raised error, and picks no list and keeps the
/// last list for a `GremlinError`; through the wiring the binding ends and nothing runs.
#[test]
fn a_raised_test_ends_the_binding_and_runs_neither_list() {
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
    // Python's exception is logged by the event handler; the loop goes on.
    w.process_event(button(STICK, 1, true));
    w.process_event(button(STICK, 1, false));
    assert!(seen().is_empty());

    let cond = Condition {
        activation: Activation::new(ActivationMode::Both),
        behavior: InputType::JoystickButton,
        operator: Operator::All,
        checks: vec![Check {
            kind: ConditionType::CurrentInput,
            comparator: Comparator::Direction(Vec::new()),
            states: Vec::new(),
        }],
        logical: LogicalDevice::new(Vec::new()),
        osc: None,
        true_actions: Vec::new(),
        false_actions: Vec::new(),
        cache: None,
    };
    let value = Value::new(InputValue::Button(true), ModeType::Native);
    let caught =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cond.select(&value, &table)))
            .expect_err("the condition raises");
    assert_eq!(
        gremlin_core::log::panic_text(caught.as_ref()),
        "list index out of range"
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

/// 114 (06 Q10): a Condition on a vJoy output whose driver fails runs neither list, pauses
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
            assert!(seen().is_empty(), "neither list runs");
            assert_eq!(
                shown,
                [(
                    "Error encountered with vJoy.".to_owned(),
                    "vJoy 1 unavailable: broken".to_owned()
                )]
            );
        } else {
            assert_eq!(seen().len(), 6, "the true list, as before");
            assert!(shown.is_empty());
        }
    }
}

// ---- An OSC input by its uid (09 S159; condition.py JoystickCondition.State) -------------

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
fn an_osc_condition_whose_input_is_gone_runs_neither_list() {
    // The uid is not in OSC's file: never re-targeted by number (D-09-OSC-FILE 2), the
    // host is told (trace), and neither list runs (MissingOscInput is a GremlinError).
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
