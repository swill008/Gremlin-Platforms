// SPDX-License-Identifier: GPL-3.0-only

//! Map to vJoy tests: absolute and relative axes, buttons, hats and the output claims they log.

use super::*;
use crate::props::testkit::{axis, button, hat, recorded, single, Live};
use gremlin_core::output::Write;
use gremlin_core::wiring::Request;

const AXIS_ABS: &[(&str, &str, &str)] = &[
    ("vjoy-device-id", "int", "1"),
    ("vjoy-input-id", "int", "3"),
    ("vjoy-input-type", "input_type", "axis"),
    ("axis-mode", "axis_mode", "absolute"),
    ("axis-scaling", "float", "1.0"),
];
const AXIS_REL: &[(&str, &str, &str)] = &[
    ("vjoy-device-id", "int", "1"),
    ("vjoy-input-id", "int", "2"),
    ("vjoy-input-type", "input_type", "axis"),
    ("axis-mode", "axis_mode", "relative"),
    ("axis-scaling", "float", "10.0"),
];

fn button_props(input: &str, inverted: &str) -> Vec<(&'static str, &'static str, String)> {
    vec![
        ("vjoy-device-id", "int", "1".to_owned()),
        ("vjoy-input-id", "int", input.to_owned()),
        ("vjoy-input-type", "input_type", "button".to_owned()),
        ("button-inverted", "bool", inverted.to_owned()),
    ]
}

fn button_profile(input: &str, inverted: &str) -> gremlin_core::profile_xml::Profile {
    let owned = button_props(input, inverted);
    let props: Vec<(&str, &str, &str)> =
        owned.iter().map(|(a, b, c)| (*a, *b, c.as_str())).collect();
    single("button", "1", "map-to-vjoy", &props)
}

fn axes(rec: &gremlin_core::output::Recorder) -> Vec<f64> {
    rec.take()
        .into_iter()
        .map(|w| match w {
            Write::VJoy(1, VJoyWrite::Axis(_, v)) => v,
            other => panic!("not an axis write: {other:?}"),
        })
        .collect()
}

/// An absolute axis follows the stick.
#[test]
fn axis_absolute_follows_the_stick() {
    let (mut w, rec) = recorded(&single("axis", "1", "map-to-vjoy", AXIS_ABS), register);
    for v in [1.0, 0.4, -0.7, -1.0, 0.0] {
        w.process_event(axis(1, v));
    }
    assert_eq!(axes(&rec), [1.0, 0.4, -0.7, -1.0, 0.0]);
}

/// Axis absolute leaves other outputs alone.
#[test]
fn axis_absolute_writes_only_its_axis() {
    let (mut w, rec) = recorded(&single("axis", "1", "map-to-vjoy", AXIS_ABS), register);
    w.process_event(axis(1, 0.6));
    assert_eq!(rec.take(), [Write::VJoy(1, VJoyWrite::Axis(3, 0.6))]);
}

/// Axis relative moves the output while the stick is off center:
/// 05 S83, it moves at Speed 10 (0.01 per step at full deflection), not to the value.
#[test]
fn axis_relative_moves_while_off_centre() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.send(axis(2, 1.0));
    live.advance(500);
    let first = *axes(&live.rec).last().unwrap();
    live.advance(500);
    let second = *axes(&live.rec).last().unwrap();
    assert!(0.0 < first && first < 1.0, "{first}");
    assert!(second > first);
    // Speed 10: 0.01 a 10 ms step at full deflection, the first step at once.
    assert!((first - 0.51).abs() < 0.02, "{first}");
    assert!(second > 0.99, "{second}");
}

/// Axis relative goes the other way for a negative stick.
#[test]
fn axis_relative_goes_the_other_way() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.send(axis(2, -1.0));
    live.advance(500);
    let last = *axes(&live.rec).last().unwrap();
    assert!(-1.0 < last && last < 0.0, "{last}");
}

/// At rest the
/// step is 0, and the loop ends after 1 s without input.
#[test]
fn axis_relative_stays_when_the_stick_rests() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.send(axis(2, 1.0));
    live.advance(500);
    live.send(axis(2, 0.0));
    live.advance(100);
    let held = *axes(&live.rec).last().unwrap();
    live.advance(2000);
    let later = axes(&live.rec);
    assert!(held > 0.0);
    assert!(later.iter().all(|v| (v - held).abs() < 0.001), "{later:?}");
    // The loop ended (no timer left) after the rest second.
    assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 0);
}

/// 06 RB20: a deflection after the loop ended starts a new loop.
#[test]
fn axis_relative_starts_again_after_it_ended() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.send(axis(2, 1.0));
    live.send(axis(2, 0.0));
    live.advance(1500);
    assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 0);
    live.rec.take();
    live.send(axis(2, 1.0));
    live.advance(100);
    assert!(!live.rec.take().is_empty());
}

/// Stop ends the loop (it belongs to the Run, 06 Q17) and a new Run starts a new one.
#[test]
fn axis_relative_loop_belongs_to_the_run() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.send(axis(2, 1.0));
    live.advance(100);
    live.stop();
    live.rec.take();
    live.advance(200);
    assert!(live.rec.take().is_empty());
    live.wiring.lock().unwrap().start("Default");
    live.send(axis(2, 1.0));
    live.advance(100);
    assert!(!live.rec.take().is_empty());
}

/// The value stays within -1..1 (`util.clamp`, :144).
#[test]
fn axis_relative_stops_at_the_end_of_the_range() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.send(axis(2, 1.0));
    live.advance(1500);
    assert_eq!(*axes(&live.rec).last().unwrap(), 1.0);
}

/// Button follows the press and release.
#[test]
fn button_follows_press_and_release() {
    let (mut w, rec) = recorded(&button_profile("5", "False"), register);
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    assert_eq!(
        rec.take(),
        [
            Write::VJoy(1, VJoyWrite::Button(5, true)),
            Write::VJoy(1, VJoyWrite::Button(5, false))
        ]
    );
}

/// Inverted button is on after a release and off on a press (06 S38).
#[test]
fn inverted_button_is_on_after_a_release() {
    let (mut w, rec) = recorded(&button_profile("6", "True"), register);
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    w.process_event(button(1, true));
    assert_eq!(
        rec.take(),
        [
            Write::VJoy(1, VJoyWrite::Button(6, false)),
            Write::VJoy(1, VJoyWrite::Button(6, true)),
            Write::VJoy(1, VJoyWrite::Button(6, false))
        ]
    );
}

/// 06 S38: a held output keeps the binding pending, so the release in another mode
/// still lets it go (`waits_for_end`); a released one is not pending.
#[test]
fn a_held_button_is_let_go_by_a_release_in_another_mode() {
    let (mut w, rec) = recorded(&button_profile("5", "False"), register);
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Other".into()));
    w.process_event(button(1, false));
    assert_eq!(
        rec.take(),
        [
            Write::VJoy(1, VJoyWrite::Button(5, true)),
            Write::VJoy(1, VJoyWrite::Button(5, false))
        ]
    );
    // Released before the change: nothing is pending, so no second release.
    let (mut w, rec) = recorded(&button_profile("5", "False"), register);
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    rec.take();
    w.apply(Request::SwitchMode("Other".into()));
    w.process_event(button(1, false));
    assert!(rec.take().is_empty());
}

/// Inverted: the release turns it on and the press in another mode ends it.
#[test]
fn an_inverted_button_is_ended_by_a_press_in_another_mode() {
    let (mut w, rec) = recorded(&button_profile("6", "True"), register);
    w.process_event(button(1, false));
    w.apply(Request::SwitchMode("Other".into()));
    w.process_event(button(1, true));
    assert_eq!(
        rec.take(),
        [
            Write::VJoy(1, VJoyWrite::Button(6, true)),
            Write::VJoy(1, VJoyWrite::Button(6, false))
        ]
    );
}

/// Hat follows the direction.
#[test]
fn hat_follows_the_direction() {
    let props = [
        ("vjoy-device-id", "int", "1"),
        ("vjoy-input-id", "int", "1"),
        ("vjoy-input-type", "input_type", "hat"),
    ];
    let (mut w, rec) = recorded(&single("hat", "1", "map-to-vjoy", &props), register);
    for d in [
        HatDirection::North,
        HatDirection::East,
        HatDirection::South,
        HatDirection::West,
        HatDirection::NorthWest,
        HatDirection::SouthEast,
        HatDirection::Center,
    ] {
        w.process_event(hat(1, d));
    }
    let got: Vec<HatDirection> = rec
        .take()
        .into_iter()
        .map(|w| match w {
            Write::VJoy(1, VJoyWrite::Hat(1, d)) => d,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(got.len(), 7);
    assert_eq!(got[0], HatDirection::North);
    assert_eq!(got[6], HatDirection::Center);
}

#[test]
fn a_hat_off_centre_is_centred_by_the_end_in_another_mode() {
    let props = [
        ("vjoy-device-id", "int", "1"),
        ("vjoy-input-id", "int", "1"),
        ("vjoy-input-type", "input_type", "hat"),
    ];
    let (mut w, rec) = recorded(&single("hat", "1", "map-to-vjoy", &props), register);
    w.process_event(hat(1, HatDirection::East));
    w.apply(Request::SwitchMode("Other".into()));
    w.process_event(hat(1, HatDirection::Center));
    assert_eq!(
        rec.take(),
        [
            Write::VJoy(1, VJoyWrite::Hat(1, HatDirection::East)),
            Write::VJoy(1, VJoyWrite::Hat(1, HatDirection::Center))
        ]
    );
}

#[test]
fn a_missing_property_fails_the_build() {
    let props = [("vjoy-device-id", "int", "1")];
    let p = single("button", "1", "map-to-vjoy", &props);
    assert!(crate::testkit::strict(gremlin_core::wiring::Wiring::build(
        &p,
        &crate::props::testkit::factory(register)
    ))
    .is_err());
}

fn register_with_holder(factory: &mut gremlin_core::wiring::ActionFactory) {
    register(factory);
    crate::props::testkit::register_holder(factory);
}

/// release on end is off under a parent that passes DisableAutoRelease (Smart Toggle,
/// :114-117): the held button does not keep the binding pending, so a release in
/// another mode does not reach it.
#[test]
fn disable_auto_release_from_a_parent_keeps_the_binding_from_waiting() {
    use crate::props::testkit::{action, holder, profile, root};
    let owned = button_props("5", "False");
    let props: Vec<(&str, &str, &str)> =
        owned.iter().map(|(a, b, c)| (*a, *b, c.as_str())).collect();
    let p = profile(
        &[("button", "1", "r")],
        &[
            root("r", "h"),
            holder("h", &["a"]),
            action("a", "map-to-vjoy", &props),
        ],
    );
    let (mut w, rec) = recorded(&p, register_with_holder);
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Other".into()));
    w.process_event(button(1, false));
    assert_eq!(rec.take(), [Write::VJoy(1, VJoyWrite::Button(5, true))]);
}

/// relative ok (`output.vjoy_lost`): a device the program lost ends the loop, with
/// no more writes.
#[test]
fn a_relative_loop_ends_when_the_vjoy_device_is_lost() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.send(axis(2, 1.0));
    live.advance(100);
    live.rec.take();
    live.rec.set_vjoy_lost(1, true);
    live.advance(200);
    assert!(live.rec.take().is_empty());
    assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 0);
}

/// RUST-VJOY-READBACK, `relative_axis_thread`: the axis was changed
/// by something else since the last step, so the loop ends.
#[test]
fn a_relative_loop_ends_when_the_axis_was_changed_by_something_else() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.send(axis(2, 1.0));
    live.advance(100);
    live.rec.take();
    live.rec
        .set_vjoy_value(1, InputType::JoystickAxis, 2, InputValue::Axis(-0.9));
    live.advance(200);
    assert!(live.rec.take().is_empty());
    assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 0);
}

/// The loop starts from the output's value now (relative read), not from what this
/// action wrote before: another writer's value is the start.
#[test]
fn a_relative_loop_starts_from_the_value_the_output_has() {
    let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
    live.rec
        .set_vjoy_value(1, InputType::JoystickAxis, 2, InputValue::Axis(0.5));
    live.send(axis(2, 1.0));
    let first = axes(&live.rec)[0];
    assert!((first - 0.51).abs() < 1e-9, "{first}");
}

fn action_on(kind: InputType, held: bool, rec: &gremlin_core::output::Recorder) -> MapToVjoy {
    MapToVjoy {
        target: Target {
            vjoy_id: 1,
            input_id: 5,
            reader: Some(std::sync::Arc::new(rec.clone())),
        },
        kind,
        axis_mode: AxisMode::Absolute,
        scaling: 1.0,
        inverted: false,
        hat_direction: None,
        axis_end: None,
        activation: Activation::new(ActivationMode::Both),
        source: 0,
        state: Arc::new(Mutex::new(State {
            button_held: held,
            ..State::default()
        })),
    }
}

/// RUST-VJOY-READBACK, `waits_for_end` (:66-79): a button is held while the last
/// write turned it on AND the output module still reads it on; one the driver took
/// back is not held, and a button never turned on by this action is not either.
#[test]
fn a_button_waits_while_the_output_reads_it_on() {
    let rec = gremlin_core::output::Recorder::new();
    let action = action_on(InputType::JoystickButton, true, &rec);
    assert!(!action.waits_for_end());
    rec.set_vjoy_value(1, InputType::JoystickButton, 5, InputValue::Button(true));
    assert!(action.waits_for_end());
    rec.set_vjoy_value(1, InputType::JoystickButton, 5, InputValue::Button(false));
    assert!(!action.waits_for_end());
    rec.set_vjoy_value(1, InputType::JoystickButton, 5, InputValue::Button(true));
    let not_ours = action_on(InputType::JoystickButton, false, &rec);
    assert!(!not_ours.waits_for_end());
}

/// The same for a hat: held while it reads off centre.
#[test]
fn a_hat_waits_while_the_output_reads_off_centre() {
    let rec = gremlin_core::output::Recorder::new();
    let action = action_on(InputType::JoystickHat, false, &rec);
    assert!(!action.waits_for_end());
    rec.set_vjoy_value(
        1,
        InputType::JoystickHat,
        5,
        InputValue::Hat(HatDirection::East),
    );
    assert!(action.waits_for_end());
    rec.set_vjoy_value(
        1,
        InputType::JoystickHat,
        5,
        InputValue::Hat(HatDirection::Center),
    );
    assert!(!action.waits_for_end());
}

/// RUST-VJOY-STOP-MEMORY: a Run keeps no copy of the output and `reset` only stops the
/// loop, so a Condition branch change (`reset`) leaves release on end alone: the
/// held button still keeps the binding waiting.
#[test]
fn reset_leaves_a_held_button_waiting() {
    let rec = gremlin_core::output::Recorder::new();
    let mut action = action_on(InputType::JoystickButton, true, &rec);
    rec.set_vjoy_value(1, InputType::JoystickButton, 5, InputValue::Button(true));
    action.reset();
    assert!(action.waits_for_end());
}
/// A vJoy writer that refuses every write and counts the tries (`output.write_vjoy`
/// answering False).
struct Refusing(Arc<Mutex<u32>>);

impl gremlin_core::output::VJoyWriter for Refusing {
    fn write_vjoy(&mut self, _: u32, _: VJoyWrite) -> bool {
        *lock(&self.0) += 1;
        false
    }
}

/// RUST-LOG-ONCE-VJOY. The old program's `except VJoyError` + `log_once("event", ("map-to-vjoy",
/// id, error))` (map_to_vjoy:121-131) never fires from `output.write_vjoy`, which catches
/// every driver error itself and answers False. The once-per-Run lines ("vJoy write
/// failed", "vJoy N has no axis M", "not claimed", "unavailable") belong to the output
/// module (modules/output.rs `log_once`, cleared at Run start, keys as the old program's). So the action
/// logs nothing itself: a refused write is tried again on every input, and a button
/// that was never sent is not held.
#[test]
fn a_refused_write_is_the_output_modules_to_log_not_the_actions() {
    let tries = Arc::new(Mutex::new(0));
    let rec = gremlin_core::output::Recorder::new();
    let outputs = gremlin_core::output::Outputs::new(
        Box::new(Refusing(Arc::clone(&tries))),
        Box::new(rec.clone()),
        Box::new(rec.clone()),
        Box::new(rec.clone()),
    );
    let mut f = crate::props::testkit::factory(register);
    f.set_vjoy_reader(Arc::new(rec.clone()));
    let mut w = gremlin_core::wiring::Wiring::build(&button_profile("5", "false"), &f).unwrap();
    w.set_outputs(outputs);
    w.start("Default");
    for _ in 0..20 {
        w.process_event(button(1, true));
        w.process_event(button(1, false));
    }
    assert_eq!(*lock(&tries), 40);
    assert!(rec.take().is_empty());
    let action = action_on(InputType::JoystickButton, false, &rec);
    assert!(!action.waits_for_end());
}

// ---- D1: one vJoy button held from several inputs ------------------------------------

fn register_containers(f: &mut ActionFactory) {
    register(f);
    crate::smart_toggle::register(f);
    crate::tempo::register(f);
    crate::double_tap::register(f);
    crate::chain::register(f);
    crate::condition::register(f);
}

/// Map to vJoy 1 Button 5.
fn map(id: &str, inverted: &str, activation: &str) -> String {
    map_on(id, 5, inverted, activation)
}

/// Map to vJoy 1 Button `number`.
fn map_on(id: &str, number: u32, inverted: &str, activation: &str) -> String {
    use crate::testkit::prop;
    crate::testkit::action(
        id,
        "map-to-vjoy",
        &format!(
            "{}{}{}{}{}",
            prop("int", "vjoy-device-id", "1"),
            prop("int", "vjoy-input-id", &number.to_string()),
            prop("input_type", "vjoy-input-type", "button"),
            prop("bool", "button-inverted", inverted),
            prop("activation-mode", "activation-mode", activation),
        ),
    )
}

/// Stick button 1 runs `first`, button 2 a plain Map to vJoy, both to vJoy 1 Button 5.
/// `library` holds `first` and what it needs; "plain" is there.
fn two_inputs(first: &str, library: &[String]) -> gremlin_core::profile_xml::Profile {
    use crate::props::testkit::{profile, root};
    let mut all = vec![root("r1", first), root("r2", "plain")];
    all.push(map("plain", "False", "both"));
    all.extend_from_slice(library);
    profile(&[("button", "1", "r1"), ("button", "2", "r2")], &all)
}

fn on(rec: &gremlin_core::output::Recorder) -> bool {
    rec.vjoy_value(1, InputType::JoystickButton, 5) == InputValue::Button(true)
}

/// The button stays pressed until the last input lets go, whichever was first, also when
/// both inputs share one library action.
#[test]
fn a_button_held_by_two_inputs_lets_go_with_the_last() {
    for (first, library) in [
        ("own", vec![map("own", "False", "both")]),
        ("plain", Vec::new()),
    ] {
        let (mut w, rec) = recorded(&two_inputs(first, &library), register);
        for (one, two) in [(1, 2), (2, 1)] {
            w.process_event(button(one, true));
            w.process_event(button(two, true));
            w.process_event(button(one, false));
            assert!(on(&rec), "{first}: {two} still holds it");
            w.process_event(button(two, false));
            assert!(!on(&rec), "{first}: nobody holds it");
        }
    }
}

/// A release after a mode change still ends its own hold, and only that (06 S38).
#[test]
fn a_hold_ends_with_its_release_after_a_mode_change() {
    let (mut w, rec) = recorded(&two_inputs("plain", &[]), register);
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    w.apply(Request::SwitchMode("Other".to_owned()));
    w.process_event(button(1, false));
    assert!(on(&rec));
    w.process_event(button(2, false));
    assert!(!on(&rec));
}

/// Two inputs into ONE shared box (16 S309) are two holders (06 S191), also when one of them
/// holds from a Run timer: Tempo's long press (on button 1, after its threshold) and button 2
/// both reach the box "plain", and the button lets go only with the last release, whichever
/// comes last. The timer's press counts for the start of the event that set it. Fails on
/// 463e249a6: the box held as one source, so the first release let go.
#[test]
fn a_shared_box_held_from_a_timer_and_an_input_lets_go_with_the_last() {
    use crate::testkit::{action, connects, prop};
    let tempo = action(
        "c",
        "tempo",
        &format!(
            "{}{}{}{}",
            prop("float", "threshold", "0.1"),
            prop("string", "activate-on", "release"),
            connects("c", "long", &["plain"]),
            prop("activation-mode", "activation-mode", "disallowed"),
        ),
    );
    let live = Live::new(&two_inputs("c", &[tempo]), register_containers);
    live.send(button(1, true));
    live.advance(200);
    assert!(on(&live.rec), "the long press holds it");
    live.send(button(2, true));
    live.send(button(2, false));
    assert!(on(&live.rec), "button 1's long press still holds it");
    live.send(button(1, false));
    assert!(!on(&live.rec), "nobody holds it");

    live.send(button(2, true));
    live.send(button(1, true));
    live.advance(200);
    live.send(button(2, false));
    assert!(
        on(&live.rec),
        "the long press, set after button 2, still holds it"
    );
    live.send(button(1, false));
    assert!(!on(&live.rec), "nobody holds it at the end");
}

/// A macro step's release lets go at once; the holder's own release then changes nothing.
#[test]
fn a_direct_release_lets_go_and_forgets_the_holds() {
    use gremlin_core::output::VJoyWriter;
    let (mut w, rec) = recorded(&two_inputs("plain", &[]), register);
    let mut step = rec.clone();
    w.process_event(button(1, true));
    step.write_vjoy(1, VJoyWrite::Button(5, false));
    assert!(!on(&rec));
    step.write_vjoy(1, VJoyWrite::Button(5, true));
    w.process_event(button(1, false));
    assert!(on(&rec), "the macro's press stays");
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    assert!(!on(&rec));
}

/// An inverted Map to vJoy holds while its output is on.
#[test]
fn an_inverted_action_holds_while_its_output_is_on() {
    let library = [map("inverted", "True", "both")];
    let (mut w, rec) = recorded(&two_inputs("inverted", &library), register);
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    assert!(on(&rec));
    w.process_event(button(2, true));
    w.process_event(button(2, false));
    assert!(on(&rec), "the inverted input is up: it holds");
    w.process_event(button(2, true));
    w.process_event(button(1, true));
    assert!(on(&rec), "button 2 holds");
    w.process_event(button(2, false));
    assert!(!on(&rec));
}

/// A latched Smart Toggle holds the button over another input's press and release.
#[test]
fn a_latched_smart_toggle_holds_the_button() {
    use crate::testkit::{action, connects, prop};
    let activation = prop("activation-mode", "activation-mode", "disallowed");
    let toggle = action(
        "t",
        "smart-toggle",
        &format!(
            "{}{activation}{}",
            prop("float", "delay", "5.0"),
            connects("t", "out", &["own"])
        ),
    );
    let library = [map("own", "False", "both"), toggle];
    let live = Live::new(&two_inputs("t", &library), register_containers);
    let tap = |id: u32| {
        live.send(button(id, true));
        live.send(button(id, false));
    };
    tap(1);
    tap(2);
    assert!(on(&live.rec), "latched");
    tap(1);
    assert!(!on(&live.rec));
}

/// Two controls feed one Smart Toggle (16 S11): the toggle holds the vJoy button, so either
/// control's switch-off lets go (06 S191, D-06-HOLDER). Fails on the old code: the hold was by
/// the start of the control that switched it on, so the release through the other control's
/// start found no hold and the button stayed down.
#[test]
fn two_controls_on_one_smart_toggle_let_go_of_the_vjoy_button() {
    use crate::props::testkit::{profile, root};
    use crate::testkit::{action, connects, prop};
    let activation = prop("activation-mode", "activation-mode", "disallowed");
    let toggle = action(
        "t",
        "smart-toggle",
        &format!(
            "{}{activation}{}",
            prop("float", "delay", "5.0"),
            connects("t", "out", &["own"])
        ),
    );
    let library = [
        root("r1", "t"),
        root("r2", "t"),
        map("own", "False", "both"),
        toggle,
    ];
    let p = profile(&[("button", "1", "r1"), ("button", "2", "r2")], &library);
    for (on_with, off_with) in [(1, 2), (2, 1)] {
        let live = Live::new(&p, register_containers);
        let tap = |id: u32| {
            live.send(button(id, true));
            live.send(button(id, false));
        };
        tap(on_with);
        assert!(on(&live.rec), "{on_with} switched it on");
        tap(off_with);
        assert!(
            !on(&live.rec),
            "{off_with} switched it off: nobody holds it"
        );
    }
}

/// Tempo (held past its threshold), Double Tap and Chain let go of every hold they made:
/// another input's tap afterwards leaves the button up.
#[test]
fn the_timed_containers_leave_no_hold_behind() {
    use crate::testkit::{action, connects, prop};
    let activation = prop("activation-mode", "activation-mode", "disallowed");
    let tempo = format!(
        "{}{}{}{}",
        prop("float", "threshold", "0.1"),
        prop("string", "activate-on", "press"),
        connects("c", "short", &["own"]),
        connects("c", "long", &["own2"]),
    );
    let double = format!(
        "{}{}{}{}",
        prop("float", "threshold", "0.1"),
        prop("string", "activate-on", "combined"),
        connects("c", "single", &["own"]),
        connects("c", "double", &["own2"]),
    );
    let chain = format!(
        "{}{}{}{}",
        prop("int", "steps", "2"),
        prop("float", "timeout", "0.0"),
        connects("c", "1", &["own"]),
        connects("c", "2", &["own2"]),
    );
    for (tag, body) in [("tempo", tempo), ("double-tap", double), ("chain", chain)] {
        let library = [
            map("own", "False", "both"),
            map("own2", "False", "both"),
            action("c", tag, &format!("{body}{activation}")),
        ];
        let live = Live::new(&two_inputs("c", &library), register_containers);
        for hold_ms in [0, 200] {
            for _ in 0..2 {
                live.send(button(1, true));
                live.advance(hold_ms);
                live.send(button(2, true));
                live.send(button(2, false));
                assert!(on(&live.rec), "{tag}: button 1 holds it");
                live.send(button(1, false));
                assert!(!on(&live.rec), "{tag}: nobody holds it");
            }
            live.advance(300);
        }
        live.send(button(2, true));
        live.send(button(2, false));
        assert!(!on(&live.rec), "{tag}: no hold was left behind");
    }
}

/// What never sees its release (an action, or the Condition around it, that acts on the
/// press only) sets the button and holds nothing: another input's release lets go.
#[test]
fn a_press_only_action_sets_the_button_without_a_hold() {
    use crate::testkit::{action, connects, prop};
    let condition = action(
        "c",
        "condition",
        &format!(
            "{}{}{}",
            prop("string", "logical-operator", "all"),
            prop("activation-mode", "activation-mode", "press"),
            connects("c", "true", &["own"]),
        ),
    );
    for (first, library) in [
        ("own", vec![map("own", "False", "press")]),
        ("c", vec![map("own", "False", "both"), condition]),
    ] {
        let (mut w, rec) = recorded(&two_inputs(first, &library), register_containers);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert!(on(&rec), "{first}: set");
        w.process_event(button(2, true));
        w.process_event(button(2, false));
        assert!(!on(&rec), "{first}: no hold left behind");
    }
}

/// A release while paused reaches no binding, and Stop gives none: neither leaves a hold
/// that would keep the button down for the next input.
#[test]
fn no_hold_outlives_a_pause_or_the_run() {
    let (mut w, rec) = recorded(&two_inputs("plain", &[]), register);
    w.process_event(button(1, true));
    w.apply(Request::Pause);
    w.process_event(button(1, false));
    w.apply(Request::Resume);
    w.process_event(button(2, true));
    w.process_event(button(2, false));
    assert!(!on(&rec), "after a pause");
    w.process_event(button(1, true));
    w.stop();
    w.start("Default");
    w.process_event(button(2, true));
    w.process_event(button(2, false));
    assert!(!on(&rec), "in the next Run");
}

/// A pulse that Stop's own timers start is let go at Stop too: Axis Delta's pulse waits in a
/// release-activated Tempo, Stop fires the pulse's release, the Tempo's short pulse presses
/// vJoy 1 Button 5 and sets its release timer, and Stop fires that one in its next round. The
/// button ends up and no timer is left for later or for the next Run. Fails on 463e249a6: the
/// release Stop fired never reached the Tempo (`emit_from` returned at once at Stop), so
/// nothing was written; and without the rounds (f990eeb2a) the release timer set during Stop
/// stayed pending and the button stayed down.
#[test]
fn a_pulse_started_at_stop_is_let_go_at_stop() {
    use crate::props::testkit::{profile, root};
    use crate::testkit::{action, connects, prop};
    fn register_all(f: &mut ActionFactory) {
        register_containers(f);
        crate::axis_delta::register(f);
    }
    let both = prop("activation-mode", "activation-mode", "both");
    let delta = action(
        "d",
        "axis-delta",
        &format!(
            "{}{}{both}",
            prop("float", "threshold", "0.3"),
            connects("d", "positive", &["t"]),
        ),
    );
    let tempo = action(
        "t",
        "tempo",
        &format!(
            "{}{}{}{}",
            prop("float", "threshold", "5.0"),
            prop("string", "activate-on", "release"),
            connects("t", "short", &["own"]),
            prop("activation-mode", "activation-mode", "disallowed"),
        ),
    );
    let library = [root("r", "d"), delta, tempo, map("own", "False", "both")];
    let live = Live::new(&profile(&[("axis", "1", "r")], &library), register_all);
    live.send(axis(1, 0.0));
    live.send(axis(1, 0.6));
    assert!(
        live.rec.take().is_empty(),
        "the Tempo waits for the release"
    );
    live.stop();
    assert_eq!(
        live.rec.take(),
        [
            Write::VJoy(1, VJoyWrite::Button(5, true)),
            Write::VJoy(1, VJoyWrite::Button(5, false)),
        ],
        "the short pulse ran at Stop and was let go"
    );
    assert!(!on(&live.rec));
    assert_eq!(lock(&live.wiring).run_scope().pending(), 0);
    live.advance(200);
    assert!(live.rec.take().is_empty(), "no timer ran after Stop");
}

/// The tempo and double tap bodies of the tests below, each with its own slots.
fn with_timers(tag: &str) -> Vec<String> {
    use crate::testkit::{action, connects, prop};
    let body = if tag == "tempo" {
        format!(
            "{}{}{}{}",
            prop("float", "threshold", "0.1"),
            prop("string", "activate-on", "press"),
            connects("c", "short", &["own"]),
            connects("c", "long", &["own2"]),
        )
    } else {
        format!(
            "{}{}{}{}",
            prop("float", "threshold", "0.1"),
            prop("string", "activate-on", "combined"),
            connects("c", "single", &["own"]),
            connects("c", "double", &["own2"]),
        )
    };
    let activation = prop("activation-mode", "activation-mode", "disallowed");
    vec![
        map("own", "False", "both"),
        map("own2", "False", "both"),
        action("c", tag, &format!("{body}{activation}")),
    ]
}

/// A timer that presses during a Pause (Tempo's long action) leaves no hold after the
/// Resume: a pause forgets who holds a button, on the way in and on the way out.
#[test]
fn a_press_by_a_timer_during_a_pause_leaves_no_hold() {
    let live = Live::new(&two_inputs("c", &with_timers("tempo")), register_containers);
    live.send(button(1, true));
    lock(&live.wiring).apply(Request::Pause);
    live.advance(200);
    live.send(button(1, false));
    lock(&live.wiring).apply(Request::Resume);
    live.send(button(2, true));
    live.send(button(2, false));
    assert!(!on(&live.rec));
}

/// A press that finds the sequence still under way (its release was dropped in a Pause)
/// resets it and holds what the reset sends until that control's next release (06 S191,
/// question 19 a): once the button is released, nothing is left down. No probe taps: vJoy
/// is read directly.
#[test]
fn a_reset_after_a_dropped_release_lets_go_on_its_next_release() {
    for tag in ["tempo", "double-tap"] {
        let live = Live::new(&two_inputs("c", &with_timers(tag)), register_containers);
        live.send(button(1, true));
        lock(&live.wiring).apply(Request::Pause);
        live.send(button(1, false));
        lock(&live.wiring).apply(Request::Resume);
        live.send(button(1, true));
        live.advance(300);
        live.send(button(1, false));
        live.advance(600);
        assert!(!on(&live.rec), "{tag}");
    }
}

/// A Tempo inside a press-only Condition: its timer's press is one-end too.
#[test]
fn a_timer_under_a_press_only_condition_holds_nothing() {
    use crate::testkit::{action, connects, prop};
    let mut library = with_timers("tempo");
    library.push(action(
        "k",
        "condition",
        &format!(
            "{}{}{}",
            prop("string", "logical-operator", "all"),
            prop("activation-mode", "activation-mode", "press"),
            connects("k", "true", &["c"]),
        ),
    ));
    let live = Live::new(&two_inputs("k", &library), register_containers);
    live.send(button(1, true));
    live.advance(300);
    assert!(on(&live.rec), "the long press set it");
    live.send(button(1, false));
    live.send(button(2, true));
    live.send(button(2, false));
    assert!(!on(&live.rec));
}

/// A hat's value reaching a button map writes the button directly: a centred hat is no
/// press, and nothing is held.
#[test]
fn a_hat_value_in_a_button_map_holds_nothing() {
    use crate::props::testkit::{profile, root};
    let all = [
        root("r1", "plain"),
        root("r2", "plain"),
        map("plain", "False", "both"),
    ];
    let p = profile(&[("hat", "1", "r1"), ("button", "2", "r2")], &all);
    let (mut w, rec) = recorded(&p, register);
    w.process_event(hat(1, HatDirection::North));
    assert!(on(&rec));
    w.process_event(hat(1, HatDirection::Center));
    assert!(!on(&rec), "centred");
    w.process_event(hat(1, HatDirection::North));
    w.process_event(button(2, true));
    w.process_event(button(2, false));
    assert!(!on(&rec), "no hold left");
}

// ---- One box fed by two controls lets go of what it held (16 S10, 06 S191) -----------

/// vJoy 1 Button `number` reads pressed.
fn button_on(rec: &gremlin_core::output::Recorder, number: u32) -> bool {
    rec.vjoy_value(1, InputType::JoystickButton, number) == InputValue::Button(true)
}

/// Stick buttons 1 and 2 both feed the one box "c" of `tag` (16 S10: one box, one memory); its
/// points `first` and `second` lead to Map to vJoy 1 Button 5 and Button 6. Buttons 3 and 4 run
/// a plain Map to vJoy on Button 5 and on Button 6: another input, whose tap lets its button go
/// unless a hold was left behind (06 S191).
fn one_box_fed_by_two(
    tag: &str,
    settings: &str,
    first: &str,
    second: &str,
) -> gremlin_core::profile_xml::Profile {
    one_box_fed_by(&[1, 2], tag, settings, first, second)
}

/// [`one_box_fed_by_two`] with the stick buttons `feeds` (never 3 or 4) feeding the box, each
/// through its own start `r<n>`.
fn one_box_fed_by(
    feeds: &[u32],
    tag: &str,
    settings: &str,
    first: &str,
    second: &str,
) -> gremlin_core::profile_xml::Profile {
    use crate::props::testkit::{profile, root};
    use crate::testkit::{action, connects, prop};
    let body = format!(
        "{settings}{}{}{}",
        prop("activation-mode", "activation-mode", "disallowed"),
        connects("c", first, &["own"]),
        connects("c", second, &["own2"]),
    );
    let starts: Vec<(String, String)> = feeds
        .iter()
        .map(|n| (n.to_string(), format!("r{n}")))
        .collect();
    let mut library: Vec<String> = starts.iter().map(|(_, start)| root(start, "c")).collect();
    library.extend([
        root("r3", "p5"),
        root("r4", "p6"),
        action("c", tag, &body),
        map_on("own", 5, "False", "both"),
        map_on("own2", 6, "False", "both"),
        map_on("p5", 5, "False", "both"),
        map_on("p6", 6, "False", "both"),
    ]);
    let mut inputs: Vec<(&str, &str, &str)> = starts
        .iter()
        .map(|(n, start)| ("button", n.as_str(), start.as_str()))
        .collect();
    inputs.extend([("button", "3", "r3"), ("button", "4", "r4")]);
    profile(&inputs, &library)
}

/// 05 S89, 16 S10, 06 S191: one Chain fed by two controls ends each step with the release of the
/// press that went to it. Control 1 presses step 1 and control 2 presses while it is held (the
/// chain has not moved on: step 1 again); the first to let go leaves step 1 held by the other,
/// and the other's release, the end of its own press, lets Button 5 go. Nothing is held at the
/// end, in either order. Fails on 648d35666: the Chain keeps one pressed step for the whole box
/// (`pressed_index`, chain.rs:25), which the first release clears (chain.rs:66-69), so the second
/// release goes to step 2 (chain.rs:62) and step 1's Button 5 stays held by the control whose
/// release went elsewhere.
#[test]
fn a_shared_chain_ends_each_step_with_the_release_of_its_own_press() {
    let settings = {
        use crate::testkit::prop;
        format!(
            "{}{}",
            prop("int", "steps", "2"),
            prop("float", "timeout", "0.0")
        )
    };
    for (first_up, last_up) in [(1, 2), (2, 1)] {
        let p = one_box_fed_by_two("chain", &settings, "1", "2");
        let (mut w, rec) = recorded(&p, register_containers);
        w.process_event(button(1, true));
        w.process_event(button(2, true));
        assert!(button_on(&rec, 5), "step 1 is pressed");
        w.process_event(button(first_up, false));
        assert!(button_on(&rec, 5), "control {last_up} still holds step 1");
        w.process_event(button(last_up, false));
        assert!(
            !button_on(&rec, 5),
            "{first_up} then {last_up} let go: step 1 is up"
        );
        assert!(!button_on(&rec, 6), "step 2 was never pressed");
        w.process_event(button(3, true));
        w.process_event(button(3, false));
        assert!(
            !button_on(&rec, 5),
            "{first_up} then {last_up} let go: no hold is left behind"
        );
    }
}

/// Control 1 taps first when `tap_first`, then presses and holds `hold_ms`, holding `held`
/// through the shared box. Control 2 presses: the box has no transition for it there and
/// resets, which sends control 2's press along both points, held by control 2 (06 S191). Both
/// let go (control 1 first) and the timers have their time. Returns the buttons still down,
/// read straight from vJoy: no other input's tap first, whose release would let go of a button
/// nobody holds and hide one that was only set (check-stage1 item 57).
fn held_after_a_reset(live: &Live, tap_first: bool, hold_ms: u64, held: &[u32]) -> Vec<u32> {
    if tap_first {
        live.send(button(1, true));
        live.send(button(1, false));
    }
    live.send(button(1, true));
    live.advance(hold_ms);
    for number in held {
        assert!(
            button_on(&live.rec, *number),
            "Button {number} is held before the reset"
        );
    }
    live.send(button(2, true));
    live.send(button(1, false));
    live.send(button(2, false));
    live.advance(300);
    [5, 6]
        .into_iter()
        .filter(|number| button_on(&live.rec, *number))
        .collect()
}

/// A Tempo's or Double Tap's settings: a threshold of 0.1 s and `activate-on`.
fn timed_settings(activate_on: &str) -> String {
    use crate::testkit::prop;
    format!(
        "{}{}",
        prop("float", "threshold", "0.1"),
        prop("string", "activate-on", activate_on)
    )
}

/// 16 S10, 06 S191: control 2's press while control 1 holds the one Tempo they share has no
/// transition, so the box resets and sends control 2's press along both points. What control
/// 1's press held through the box before the reset is let go all the same, and so is what the
/// reset pressed for control 2: once both controls are up, nothing is down. Each reset path
/// that finds a button held: on press while short (Button 5) and while long (Buttons 5 and 6),
/// on release while long (Button 6, pressed by the timer). Fails on 648d35666: the reset goes
/// back to the start (`reset_fsm`, tempo.rs:332-345) without ending what the sequence held, and
/// both releases then find the box waiting, which sends nothing (tempo.rs:243), so control 1's
/// hold is never let go. Fails on dc7f059c8 too, now that `held_after_a_reset` has no probe
/// taps (item 57): the reset only set the buttons for control 2, so on press while short
/// Button 6 and on release while long Button 5 (the ones control 1 did not hold) stay down.
#[test]
fn a_reset_of_a_shared_tempo_leaves_no_hold_behind() {
    let cases: [(&str, u64, &[u32]); 3] = [
        ("press", 0, &[5]),
        ("press", 200, &[5, 6]),
        ("release", 200, &[6]),
    ];
    let mut stuck = Vec::new();
    for (activate_on, hold_ms, held) in cases {
        let p = one_box_fed_by_two("tempo", &timed_settings(activate_on), "short", "long");
        let live = Live::new(&p, register_containers);
        for number in held_after_a_reset(&live, false, hold_ms, held) {
            stuck.push(format!(
                "on {activate_on}, held {hold_ms} ms: Button {number}"
            ));
        }
    }
    assert!(stuck.is_empty(), "held after the reset: {stuck:?}");
}

/// The same for one exclusive Double Tap two controls share: held past the threshold (Button 5,
/// pressed by the timer) and in the second tap (Button 6). Fails on 648d35666: the reset goes
/// back to neutral (`reset_fsm`, double_tap.rs:195-208) without ending what the sequence held,
/// and both releases then find it neutral, which sends nothing (double_tap.rs:83), so control
/// 1's hold is never let go. Fails on dc7f059c8 too, now that `held_after_a_reset` has no probe
/// taps (item 57): the reset only set both buttons for control 2, and the one control 1 did not
/// hold (Button 6, then Button 5) stays down.
#[test]
fn a_reset_of_a_shared_exclusive_double_tap_leaves_no_hold_behind() {
    let cases: [(bool, u64, &[u32]); 2] = [(false, 200, &[5]), (true, 0, &[6])];
    let mut stuck = Vec::new();
    for (tap_first, hold_ms, held) in cases {
        let p = one_box_fed_by_two(
            "double-tap",
            &timed_settings("exclusive"),
            "single",
            "double",
        );
        let live = Live::new(&p, register_containers);
        for number in held_after_a_reset(&live, tap_first, hold_ms, held) {
            stuck.push(format!(
                "tap first {tap_first}, held {hold_ms} ms: Button {number}"
            ));
        }
    }
    assert!(stuck.is_empty(), "held after the reset: {stuck:?}");
}

/// The combined Double Tap's reset paths that find a button held: in the first tap (Button 5),
/// held past the threshold (Button 5) and in the second tap (Buttons 5 and 6). A guard for the
/// fix of the exclusive one: this passes on 648d35666, because a combined Double Tap has no
/// transition for a release in neutral (double_tap.rs:83 is exclusive only), so control 1's
/// release resets it again and that reset sends the release along both points, which ends
/// control 1's holds.
#[test]
fn a_reset_of_a_shared_combined_double_tap_leaves_no_hold_behind() {
    let cases: [(bool, u64, &[u32]); 3] =
        [(false, 0, &[5]), (false, 200, &[5]), (true, 0, &[5, 6])];
    let mut stuck = Vec::new();
    for (tap_first, hold_ms, held) in cases {
        let p = one_box_fed_by_two(
            "double-tap",
            &timed_settings("combined"),
            "single",
            "double",
        );
        let live = Live::new(&p, register_containers);
        for number in held_after_a_reset(&live, tap_first, hold_ms, held) {
            stuck.push(format!(
                "tap first {tap_first}, held {hold_ms} ms: Button {number}"
            ));
        }
    }
    assert!(stuck.is_empty(), "held after the reset: {stuck:?}");
}

/// 06 S191, 16 S10 (PF9-HOLDS-2, taken as recommended a) under the user's Stage 1 rule,
/// 2026-12-24): while a Tempo's or Double Tap's sequence is under way, only the release of its
/// own press ends it. Three controls feed one box: control 1 holds through it (the exclusive
/// Double Tap after a first tap), control 2's press resets it, and control 5 starts a new
/// sequence that holds Button 5 (the Double Tap's once past its threshold). Control 2 lets go
/// (what its press held through the reset is let go; it goes no further), then control 1 (what
/// the reset left it is let go): control 5 still holds Button 5 until its own release ends it,
/// and nothing is down at the end, read straight from vJoy (item 57: no probe taps). Fails
/// on 0be465d15 and 648d35666: control 2's release went to the box's state machine and ended
/// control 5's sequence, so control 5's release found the box waiting, which sends nothing
/// (tempo.rs:243, double_tap.rs:83), and Button 5 stayed held. Fails on dc7f059c8 too, for the
/// Tempo: control 2's reset only set Button 6, which nothing let go.
#[test]
fn a_release_ends_only_the_sequence_of_its_own_press() {
    let cases = [
        ("tempo", "press", "short", "long", false, 0),
        ("double-tap", "exclusive", "single", "double", true, 200),
    ];
    let mut wrong = Vec::new();
    for (tag, activate_on, first, second, tap_first, hold_ms) in cases {
        let settings = timed_settings(activate_on);
        let p = one_box_fed_by(&[1, 2, 5], tag, &settings, first, second);
        let live = Live::new(&p, register_containers);
        if tap_first {
            live.send(button(1, true));
            live.send(button(1, false));
        }
        live.send(button(1, true));
        live.send(button(2, true));
        live.send(button(5, true));
        live.advance(hold_ms);
        live.send(button(2, false));
        live.send(button(1, false));
        if !button_on(&live.rec, 5) {
            wrong.push(format!(
                "{tag}: another control's release let go of control 5's hold"
            ));
        }
        live.send(button(5, false));
        if button_on(&live.rec, 5) {
            wrong.push(format!("{tag}: control 5's own release left Button 5 held"));
        }
        live.advance(300);
        for number in [5, 6] {
            if button_on(&live.rec, number) {
                wrong.push(format!("{tag}: Button {number} is down at the end"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// 16 S10, S14, 06 S191 (check-stage1 item 57, the trial 8b check's orders): two controls
/// overlap on one Tempo (on release, as a new one is) and on one exclusive Double Tap (as a new
/// one is). Control 2's press finds control 1's sequence under way, so the box resets and sends
/// control 2's press along both points: control 2 holds Buttons 5 and 6 until its release,
/// whichever control lets go first, and once both are up and the timers have had their time
/// nothing is down, read straight from vJoy (no other input's tap, whose release lets go of a
/// button nobody holds and hid this). Fails on dc7f059c8 (the trial 8b engine): the reset sent
/// control 2's press under OneEnd (`reset_fsm` in tempo.rs and double_tap.rs), so Map to vJoy
/// only set Buttons 5 and 6 (map_to_vjoy.rs `write_button`, `only_sets`), and no release reached
/// them: both found the box waiting, which sends nothing (tempo.rs `(_, Wait, Release)`,
/// double_tap.rs `(Exclusive, Neutral, Release)`). Left down there: Buttons 5 and 6 after the
/// short overlaps, Button 5 (Tempo) or 6 (Double Tap) after the long ones, as the check saw on
/// vJoy 1 Buttons 11 to 14; and in the third order control 1's release let go of a button
/// control 2 still pressed.
#[test]
fn overlapping_presses_on_a_shared_tempo_or_double_tap_leave_nothing_down() {
    let kinds = [
        ("tempo", "release", "short", "long"),
        ("double-tap", "exclusive", "single", "double"),
    ];
    // The order; how long control 1 is held before control 2 presses, and control 2 before
    // the first release; which control lets go first.
    let orders: [(&str, u64, u64, u32); 4] = [
        ("1 down, 2 down, 1 up, 2 up", 0, 0, 1),
        ("1 down, 2 down, 2 up, 1 up", 0, 0, 2),
        ("1 held past the threshold, 2 down, 1 up, 2 up", 200, 0, 1),
        ("1 and 2 held past the threshold, 2 up, 1 up", 200, 200, 2),
    ];
    let mut wrong = Vec::new();
    for (tag, activate_on, first, second) in kinds {
        for (order, hold_1, hold_2, first_up) in orders {
            let p = one_box_fed_by_two(tag, &timed_settings(activate_on), first, second);
            let live = Live::new(&p, register_containers);
            live.send(button(1, true));
            live.advance(hold_1);
            live.send(button(2, true));
            live.advance(hold_2);
            live.send(button(first_up, false));
            if first_up == 1 && !(button_on(&live.rec, 5) && button_on(&live.rec, 6)) {
                wrong.push(format!(
                    "{tag}, {order}: control 1's release let go of what control 2 holds"
                ));
            }
            live.send(button(3 - first_up, false));
            live.advance(300);
            for number in [5, 6] {
                if button_on(&live.rec, number) {
                    wrong.push(format!(
                        "{tag}, {order}: Button {number} is down at the end"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// 16 S12, 06 S191 (PF9-HOLDS-57B, question 19 a, 2026-12-24): one press that reaches one box
/// by two connections (here its start's two connections to it) runs it twice, and so does its
/// release. A Tempo on press takes the first arrival (Button 5 held) and resets on the second,
/// which sends the press along both points, held by the same control until its release. Once
/// the control is up and the timers have had their time, nothing is down, read straight from
/// vJoy (no other input's tap, whose release let go of buttons nobody held and hid this). The
/// combined Double Tap is the same; the Chain is a guard (05 S56, S89: its steps are its own).
/// Fails on 88ea6c388 for the Tempo and the Double Tap: the second arrival's press has the
/// same source as the first, which `LeftHeld::reset` took for a lost release and only set
/// (Button 6 for the Tempo's long point, Button 6 for the Double Tap's double point), and no
/// release reached it: the first release let go of the kept Button 5 only, the second found
/// the box waiting, which sends nothing (tempo.rs `(_, Wait, Release)`).
#[test]
fn one_press_that_reaches_a_box_twice_leaves_no_hold_behind() {
    use crate::props::testkit::profile;
    use crate::testkit::{action, connects, prop, root};
    let chain = format!(
        "{}{}",
        prop("int", "steps", "2"),
        prop("float", "timeout", "0.0")
    );
    let kinds = [
        ("tempo", timed_settings("press"), "short", "long"),
        ("double-tap", timed_settings("combined"), "single", "double"),
        ("chain", chain, "1", "2"),
    ];
    let mut stuck = Vec::new();
    for (tag, settings, first, second) in kinds {
        let body = format!(
            "{settings}{}{}{}",
            prop("activation-mode", "activation-mode", "disallowed"),
            connects("c", first, &["own"]),
            connects("c", second, &["own2"]),
        );
        let library = [
            root("r1", &["c", "c"]),
            action("c", tag, &body),
            map_on("own", 5, "False", "both"),
            map_on("own2", 6, "False", "both"),
        ];
        let live = Live::new(
            &profile(&[("button", "1", "r1")], &library),
            register_containers,
        );
        live.send(button(1, true));
        live.send(button(1, false));
        live.advance(300);
        for number in [5, 6] {
            if button_on(&live.rec, number) {
                stuck.push(format!("{tag}: Button {number}"));
            }
        }
    }
    assert!(stuck.is_empty(), "held after the press: {stuck:?}");
}

/// 06 S191 (PF9-HOLDS-57B, question 19 a, 2026-12-24): a press that finds its own sequence
/// still under way (its release was lost) resets the box, and what the reset sends is held by
/// that control until its release, as another control's press is. Press, press again with no
/// release between, release: once the timers have had their time nothing is down, read
/// straight from vJoy. Fails on 88ea6c388 in all four kinds: the second press has the source
/// of the sequence it resets, so `LeftHeld::reset` only set Buttons 5 and 6 (`only_sets`), and
/// the release let go of nothing it kept (a Tempo on press kept Button 5 only) or found the
/// box waiting (Tempo on release, Double Tap: tempo.rs `(_, Wait, Release)`, double_tap.rs
/// `(Exclusive, Neutral, Release)`), which sends nothing: Button 6, or 5 and 6, stayed down.
#[test]
fn a_lost_release_leaves_nothing_down() {
    let kinds = [
        ("tempo", "press", "short", "long"),
        ("tempo", "release", "short", "long"),
        ("double-tap", "exclusive", "single", "double"),
        ("double-tap", "combined", "single", "double"),
    ];
    let mut stuck = Vec::new();
    for (tag, activate_on, first, second) in kinds {
        let p = one_box_fed_by_two(tag, &timed_settings(activate_on), first, second);
        let live = Live::new(&p, register_containers);
        live.send(button(1, true));
        live.send(button(1, true));
        live.send(button(1, false));
        live.advance(300);
        for number in [5, 6] {
            if button_on(&live.rec, number) {
                stuck.push(format!("{tag} on {activate_on}: Button {number}"));
            }
        }
    }
    assert!(stuck.is_empty(), "held after the lost release: {stuck:?}");
}

// ---- Unplug of a stick whose axis works as a button ----------------------------------

/// Axis 1 as a button (0.5 to 1.0) and buttons 2 and 3 all Map to vJoy 1 Button 5.
fn axis_button_inputs() -> gremlin_core::profile_xml::Profile {
    use crate::props::testkit::{root, STICK};
    let vb = "<virtual-button><lower-limit>0.5</lower-limit><upper-limit>1.0</upper-limit>\
              <axis-button-direction>anywhere</axis-button-direction></virtual-button>";
    let library = vec![
        root("r1", "plain"),
        root("r2", "plain"),
        root("r3", "plain"),
        map("plain", "False", "both"),
    ];
    let mut used = Vec::new();
    let mut xml = String::from("<profile version=\"17\"><inputs>");
    for (kind, id, rt, vb, behavior) in [
        ("axis", "1", "r1", vb, "button"),
        ("button", "2", "r2", "", "button"),
        ("button", "3", "r3", "", "button"),
    ] {
        let head = format!("<behavior>{behavior}</behavior>{vb}");
        xml.push_str(&format!(
            "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
             <mode>Default</mode><input-id>{id}</input-id>{}</input>",
            crate::testkit::binding_xml(&library, rt, &head, &mut used)
        ));
    }
    xml.push_str("</inputs><library>");
    for a in library.iter().filter(|a| !crate::testkit::is_start(a)) {
        xml.push_str(a);
    }
    xml.push_str("</library><modes><mode>Default</mode></modes></profile>");
    gremlin_core::profile_xml::read(&xml).unwrap()
}

/// An axis used as a button is inside its range when its stick is unplugged: it sends no
/// release (02 S28), so its hold would keep the vJoy button down for good. The unplug
/// forgets the holds; the button stays down, and another input's release lets it go.
#[test]
fn an_unplug_inside_an_axis_button_range_forgets_the_holds() {
    use crate::props::testkit::STICK;
    let (mut w, rec) = recorded(&axis_button_inputs(), register);
    w.process_event(axis(1, 0.0));
    w.process_event(axis(1, 0.8));
    w.process_event(button(2, true));
    assert!(on(&rec));
    w.centre_readers(STICK);
    assert!(on(&rec), "the button stays as it is");
    w.process_event(button(2, false));
    assert!(
        !on(&rec),
        "the axis button's hold is gone: the release lets go"
    );
}

/// No such button is pressed: no hold is touched.
#[test]
fn an_unplug_with_no_axis_button_pressed_touches_no_hold() {
    use crate::props::testkit::STICK;
    let (mut w, rec) = recorded(&axis_button_inputs(), register);
    w.process_event(axis(1, 0.0));
    w.process_event(axis(1, 0.1));
    w.process_event(button(3, true));
    w.process_event(button(2, true));
    w.centre_readers(STICK);
    w.process_event(button(2, false));
    assert!(on(&rec), "button 3 still holds it");
    w.process_event(button(3, false));
    assert!(!on(&rec));
}

/// Another stick's unplug leaves the holds alone.
#[test]
fn another_sticks_unplug_touches_no_hold() {
    let (mut w, rec) = recorded(&axis_button_inputs(), register);
    w.process_event(axis(1, 0.0));
    w.process_event(axis(1, 0.8));
    w.process_event(button(2, true));
    w.centre_readers("7e570001-0001-7e57-7e57-0000000000ff");
    w.process_event(button(2, false));
    assert!(on(&rec), "the axis button still holds it");
}

// ---- 05 S185, S186, 06 S195: a hat direction or half an axis from a button ----------

/// Map to vJoy 1 Hat 1, pointing `direction` from a button.
fn hat_from_button(id: &str, direction: &str) -> String {
    use crate::testkit::prop;
    crate::testkit::action(
        id,
        "map-to-vjoy",
        &format!(
            "{}{}{}{}{}",
            prop("int", "vjoy-device-id", "1"),
            prop("int", "vjoy-input-id", "1"),
            prop("input_type", "vjoy-input-type", "hat"),
            prop("string", "vjoy-hat-direction", direction),
            prop("activation-mode", "activation-mode", "both"),
        ),
    )
}

/// Map to vJoy 1 Axis 3 in `mode`, moved to `end` by a button ("" = no end).
fn axis_from_button(id: &str, mode: &str, end: &str) -> String {
    use crate::testkit::prop;
    let end = if end.is_empty() {
        String::new()
    } else {
        prop("string", "axis-button-end", end)
    };
    crate::testkit::action(
        id,
        "map-to-vjoy",
        &format!(
            "{}{}{}{}{}{end}{}",
            prop("int", "vjoy-device-id", "1"),
            prop("int", "vjoy-input-id", "3"),
            prop("input_type", "vjoy-input-type", "axis"),
            prop("axis_mode", "axis-mode", mode),
            prop("float", "axis-scaling", "1.0"),
            prop("activation-mode", "activation-mode", "both"),
        ),
    )
}

/// Stick button N runs the N-th action of `actions` (each under its own root).
fn buttons_on(actions: &[String]) -> gremlin_core::profile_xml::Profile {
    use crate::props::testkit::{profile, root};
    let mut library = Vec::new();
    let mut roots = Vec::new();
    for (n, action) in actions.iter().enumerate() {
        // `<action id="ID" ...`: the id is the first quoted text.
        let child = action.split('"').nth(1).unwrap_or_default();
        let rt = format!("r{}", n + 1);
        library.push(root(&rt, child));
        library.push(action.clone());
        roots.push(((n + 1).to_string(), rt));
    }
    let inputs: Vec<(&str, &str, &str)> = roots
        .iter()
        .map(|(input, rt)| ("button", input.as_str(), rt.as_str()))
        .collect();
    profile(&inputs, &library)
}

fn hat_now(rec: &gremlin_core::output::Recorder) -> HatDirection {
    match rec.vjoy_value(1, InputType::JoystickHat, 1) {
        InputValue::Hat(d) => d,
        other => panic!("{other:?}"),
    }
}

fn axis_now(rec: &gremlin_core::output::Recorder) -> f64 {
    match rec.vjoy_value(1, InputType::JoystickAxis, 3) {
        InputValue::Axis(v) => v,
        other => panic!("{other:?}"),
    }
}

/// S185: a button points the hat while held and centres it on release.
#[test]
fn a_button_points_the_hat_while_held() {
    let p = buttons_on(&[hat_from_button("n", "north-west")]);
    let (mut w, rec) = recorded(&p, register);
    w.process_event(button(1, true));
    assert_eq!(hat_now(&rec), HatDirection::NorthWest);
    w.process_event(button(1, false));
    assert_eq!(hat_now(&rec), HatDirection::Center);
    assert_eq!(
        rec.take(),
        [
            Write::VJoy(1, VJoyWrite::Hat(1, HatDirection::NorthWest)),
            Write::VJoy(1, VJoyWrite::Hat(1, HatDirection::Center))
        ]
    );
}

/// S185: two buttons on neighbouring directions held together give the diagonal;
/// releasing one returns to the other, in either order.
#[test]
fn two_neighbouring_directions_give_the_diagonal() {
    let p = buttons_on(&[
        hat_from_button("n", "north"),
        hat_from_button("e", "east"),
        hat_from_button("s", "south"),
        hat_from_button("w", "west"),
    ]);
    let (mut w, rec) = recorded(&p, register);
    for (a, b, both, left) in [
        (1, 2, HatDirection::NorthEast, HatDirection::East),
        (2, 3, HatDirection::SouthEast, HatDirection::South),
        (4, 3, HatDirection::SouthWest, HatDirection::South),
        (1, 4, HatDirection::NorthWest, HatDirection::West),
    ] {
        w.process_event(button(a, true));
        w.process_event(button(b, true));
        assert_eq!(hat_now(&rec), both, "{a}+{b}");
        w.process_event(button(a, false));
        assert_eq!(hat_now(&rec), left, "{a} let go");
        w.process_event(button(b, false));
        assert_eq!(hat_now(&rec), HatDirection::Center);
    }
}

/// S185: other directions together: the last pressed wins, and releasing it returns
/// to the one still held.
#[test]
fn otherwise_the_last_pressed_wins() {
    let p = buttons_on(&[
        hat_from_button("n", "north"),
        hat_from_button("s", "south"),
        hat_from_button("ne", "north-east"),
    ]);
    let (mut w, rec) = recorded(&p, register);
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    assert_eq!(hat_now(&rec), HatDirection::South, "opposites: the last");
    w.process_event(button(3, true));
    assert_eq!(
        hat_now(&rec),
        HatDirection::NorthEast,
        "a diagonal: the last"
    );
    w.process_event(button(3, false));
    assert_eq!(
        hat_now(&rec),
        HatDirection::South,
        "back to the newest held"
    );
    w.process_event(button(2, false));
    assert_eq!(hat_now(&rec), HatDirection::North);
    w.process_event(button(1, false));
    assert_eq!(hat_now(&rec), HatDirection::Center);
}

/// Without a direction a button on a hat output does nothing (as before S185), and a
/// hat input on a hat output with a direction still follows the hat.
#[test]
fn a_hat_input_still_follows_the_hat() {
    let props = [
        ("vjoy-device-id", "int", "1"),
        ("vjoy-input-id", "int", "1"),
        ("vjoy-input-type", "input_type", "hat"),
    ];
    let (mut w, rec) = recorded(&single("button", "1", "map-to-vjoy", &props), register);
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    assert!(rec.take().is_empty());
    let with = [
        ("vjoy-device-id", "int", "1"),
        ("vjoy-input-id", "int", "1"),
        ("vjoy-input-type", "input_type", "hat"),
        ("vjoy-hat-direction", "string", "north"),
    ];
    let (mut w, rec) = recorded(&single("hat", "1", "map-to-vjoy", &with), register);
    w.process_event(hat(1, HatDirection::South));
    assert_eq!(hat_now(&rec), HatDirection::South);
    w.process_event(hat(1, HatDirection::Center));
    assert_eq!(hat_now(&rec), HatDirection::Center);
}

/// The centre or an unknown name is not a direction: the profile does not load.
#[test]
fn a_wrong_direction_fails_the_build() {
    for bad in ["center", "up"] {
        let p = buttons_on(&[hat_from_button("n", bad)]);
        let f = crate::props::testkit::factory(register);
        assert!(
            crate::testkit::strict(gremlin_core::wiring::Wiring::build(&p, &f)).is_err(),
            "{bad}"
        );
    }
    let p = buttons_on(&[axis_from_button("a", "absolute", "middle")]);
    let f = crate::props::testkit::factory(register);
    assert!(crate::testkit::strict(gremlin_core::wiring::Wiring::build(&p, &f)).is_err());
}

/// S186: a button holds the axis at its end while held, back in the middle on release.
#[test]
fn a_button_holds_half_an_axis() {
    for (end, value) in [("upper", 1.0), ("lower", -1.0)] {
        let p = buttons_on(&[axis_from_button("a", "absolute", end)]);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        assert_eq!(axis_now(&rec), value, "{end}");
        w.process_event(button(1, false));
        assert_eq!(axis_now(&rec), 0.0, "{end}");
        assert_eq!(axes(&rec), [value, 0.0]);
    }
}

/// S186: the two ends on two buttons: the last pressed wins, its release returns to
/// the other one still held.
#[test]
fn two_ends_of_an_axis_the_last_pressed_wins() {
    let p = buttons_on(&[
        axis_from_button("u", "absolute", "upper"),
        axis_from_button("l", "absolute", "lower"),
    ]);
    let (mut w, rec) = recorded(&p, register);
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    assert_eq!(axis_now(&rec), -1.0);
    w.process_event(button(2, false));
    assert_eq!(axis_now(&rec), 1.0);
    w.process_event(button(1, false));
    assert_eq!(axis_now(&rec), 0.0);
}

/// S186: a real axis and a button on the same vJoy axis: the last change wins; the
/// button's release after the stick moved leaves the stick's value.
#[test]
fn a_real_axis_and_a_button_the_last_change_wins() {
    use crate::props::testkit::{profile, root};
    let library = [
        root("r1", "b"),
        root("r2", "s"),
        axis_from_button("b", "absolute", "upper"),
        axis_from_button("s", "absolute", ""),
    ];
    let p = profile(&[("button", "1", "r1"), ("axis", "2", "r2")], &library);
    let (mut w, rec) = recorded(&p, register);
    w.process_event(button(1, true));
    assert_eq!(axis_now(&rec), 1.0);
    w.process_event(axis(2, 0.3));
    assert_eq!(axis_now(&rec), 0.3, "the stick moved last");
    w.process_event(button(1, false));
    assert_eq!(axis_now(&rec), 0.3, "the release changes nothing");
    w.process_event(button(1, true));
    assert_eq!(axis_now(&rec), 1.0, "the button pressed last");
    w.process_event(button(1, false));
    assert_eq!(axis_now(&rec), 0.0);
}

/// S186: Relative mode is unchanged: a button still moves the axis step by step.
#[test]
fn relative_mode_still_ramps_from_a_button() {
    let p = buttons_on(&[axis_from_button("a", "relative", "upper")]);
    let live = Live::new(&p, register);
    live.send(button(1, true));
    let first = axes(&live.rec);
    assert!(
        !first.is_empty() && first.iter().all(|v| *v < 0.5),
        "{first:?}"
    );
}

/// 06 S195: a direction or half axis held by a button is let go by the release after
/// a mode change.
#[test]
fn a_held_direction_or_half_axis_is_let_go_after_a_mode_change() {
    let p = buttons_on(&[
        hat_from_button("n", "north"),
        axis_from_button("a", "absolute", "lower"),
    ]);
    let (mut w, rec) = recorded(&p, register);
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    assert_eq!(hat_now(&rec), HatDirection::North);
    assert_eq!(axis_now(&rec), -1.0);
    w.apply(Request::SwitchMode("Other".into()));
    w.process_event(button(1, false));
    w.process_event(button(2, false));
    assert_eq!(hat_now(&rec), HatDirection::Center);
    assert_eq!(axis_now(&rec), 0.0);
}

/// 06 S195: Stop lets go of the holds (the device is released at rest): a hold from
/// the last Run never comes back, nor makes a diagonal, in the next one.
#[test]
fn stop_lets_go_of_a_held_direction() {
    let p = buttons_on(&[hat_from_button("n", "north"), hat_from_button("e", "east")]);
    let (mut w, rec) = recorded(&p, register);
    w.process_event(button(1, true));
    w.stop();
    w.start("Default");
    w.process_event(button(2, true));
    assert_eq!(
        hat_now(&rec),
        HatDirection::East,
        "no diagonal with a held-over north"
    );
    w.process_event(button(2, false));
    assert_eq!(hat_now(&rec), HatDirection::Center, "nothing to return to");
}

// ---- 06 S191, D-06-HOLDER: what a Smart Toggle holds, with more than one control ----

/// Stick buttons 1 and 2 (and 3 when `toggles` is 2) each run a Smart Toggle into the one
/// shared `own` action; with one toggle, buttons 1 and 2 feed that same toggle (16 S11).
fn toggles_into(own: &str, toggles: u32) -> gremlin_core::profile_xml::Profile {
    use crate::props::testkit::{profile, root};
    use crate::testkit::{action, connects, prop};
    let id = own.split('"').nth(1).unwrap_or_default().to_owned();
    let toggle = |name: &str| {
        action(
            name,
            "smart-toggle",
            &format!(
                "{}{}{}",
                prop("float", "delay", "5.0"),
                prop("activation-mode", "activation-mode", "disallowed"),
                connects(name, "out", &[id.as_str()])
            ),
        )
    };
    let mut library = vec![own.to_owned(), toggle("t1")];
    library.push(root("r1", "t1"));
    if toggles == 2 {
        library.push(toggle("t2"));
        library.push(root("r2", "t2"));
    } else {
        library.push(root("r2", "t1"));
    }
    profile(&[("button", "1", "r1"), ("button", "2", "r2")], &library)
}

fn tap_button(live: &Live, id: u32) {
    live.send(button(id, true));
    live.send(button(id, false));
}

/// 05 S185: a hat direction from a button, held by a Smart Toggle that two controls feed:
/// either control's switch-off centres the hat. Fails on the old code: the hold was by the
/// start of the control that switched it on, so the other control's release found none and
/// the hat stayed off centre.
#[test]
fn two_controls_on_one_smart_toggle_let_go_of_a_hat_direction() {
    let p = toggles_into(&hat_from_button("own", "north"), 1);
    for (on_with, off_with) in [(1, 2), (2, 1)] {
        let live = Live::new(&p, register_containers);
        tap_button(&live, on_with);
        assert_eq!(hat_now(&live.rec), HatDirection::North, "{on_with} on");
        tap_button(&live, off_with);
        assert_eq!(hat_now(&live.rec), HatDirection::Center, "{off_with} off");
    }
}

/// 05 S186: the same for an axis end from a button.
#[test]
fn two_controls_on_one_smart_toggle_let_go_of_an_axis_end() {
    let p = toggles_into(&axis_from_button("own", "absolute", "upper"), 1);
    for (on_with, off_with) in [(1, 2), (2, 1)] {
        let live = Live::new(&p, register_containers);
        tap_button(&live, on_with);
        assert_eq!(axis_now(&live.rec), 1.0, "{on_with} on");
        tap_button(&live, off_with);
        assert_eq!(axis_now(&live.rec), 0.0, "{off_with} off");
    }
}

/// Two Smart Toggles into one Map to vJoy are two holders: the button lets go only when
/// the last of them switches off, whichever switched on first. (Also green on the old code:
/// it guards the new holder rule against merging two toggles into one source.)
#[test]
fn two_smart_toggles_into_one_map_hold_it_until_the_last_lets_go() {
    let p = toggles_into(&map("own", "False", "both"), 2);
    for (first, second) in [(1, 2), (2, 1)] {
        let live = Live::new(&p, register_containers);
        tap_button(&live, first);
        tap_button(&live, second);
        assert!(on(&live.rec), "both on");
        tap_button(&live, first);
        assert!(on(&live.rec), "{second}'s toggle still holds it");
        tap_button(&live, second);
        assert!(!on(&live.rec), "nobody holds it");
    }
}
