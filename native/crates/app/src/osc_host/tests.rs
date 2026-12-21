// SPDX-License-Identifier: GPL-3.0-only

//! The OSC host driven the way the manager drives it: a fake message through
//! `OscManager::dispatch` (nothing listens in test mode, 13 S32). Expected values follow the
//! The old program code named at each test (`_apply` and its helpers).

use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::input_thread::InputThread;
use gremlin_core::trace;
use gremlin_os_win::osc_manager::OscManager;
use gremlin_os_win::osc_net::Received;
use serde_json::json;

use super::*;
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::modules::UUID_OSC;
use gremlin_core::osc::Value;
use gremlin_core::sync::lock;
use gremlin_os_win::osc_manager::OscHost;
use serde_json::Value as Json;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FILE: &str = r#"{"inputs": [
 {"uid": "fire", "type": "button", "label": "/fire"},
 {"uid": "hold", "type": "button", "label": "/hold", "trigger": false},
 {"uid": "throttle", "mode": "axis", "label": "/throttle", "range_min": 0, "range_max": 1},
 {"uid": "dead", "mode": "axis", "label": "/dead", "range_min": -1, "range_max": 1,
  "invert": true, "deadzone": [-0.2, 0.2]},
 {"uid": "enc", "mode": "encoder", "label": "/enc", "enc_step": 0.4, "enc_format": "signed"},
 {"uid": "pulse", "mode": "encoder", "label": "/pulse", "enc_output": "pulse_cw",
  "enc_format": "signed", "delay_ms": 100},
 {"uid": "chg", "mode": "change", "label": "/chg", "delay_ms": 50},
 {"uid": "data", "type": "button", "label": "/data", "cmd_mode": "data", "data": ["1", "go"]},
 {"uid": "fader", "mode": "axis", "label": "/fader/*"},
 {"uid": "exact", "mode": "axis", "label": "/fader/one"},
 {"uid": "pat", "type": "button", "label": "/key/*", "trigger": false}
], "server": {"autorelease_delay_ms": 250}}"#;

struct Rig {
    host: Arc<AppOscHost>,
    manager: OscManager,
    clock: VirtualClock,
    input: InputThread<Event>,
    events: Arc<Mutex<Vec<Event>>>,
}

impl Rig {
    fn new() -> Self {
        Self::with_file(FILE)
    }

    fn with_file(file: &'static str) -> Self {
        let clock = VirtualClock::starting_now();
        let input = InputThread::new(Arc::new(clock.clone()) as Arc<dyn Clock>);
        input.start().unwrap();
        let host = AppOscHost::new(
            Arc::new(move || serde_json::from_str(file).ok()),
            Arc::new(|| "Default".to_owned()),
            Arc::new(input.clone()),
            trace::global().clone(),
        );
        let events: Arc<Mutex<Vec<Event>>> = Arc::default();
        let sink = Arc::clone(&events);
        host.set_sink(Arc::new(move |event| lock(&sink).push(event)));
        let manager = OscManager::new(host.clone(), trace::global().clone(), true);
        Self {
            host,
            manager,
            clock,
            input,
            events,
        }
    }

    fn run(&self) {
        self.host.run_started();
        self.manager.start();
    }

    fn stop(&self) {
        self.manager.stop();
    }

    fn send(&self, address: &str, args: Vec<Value>) {
        self.manager.dispatch(&Received {
            address: address.to_owned(),
            args,
            peer: "127.0.0.1:9000".parse().unwrap(),
            time: 0.0,
        });
    }

    /// What was sent since the last call, as (device, type, id, value text).
    fn taken(&self) -> Vec<(InputType, u32, InputValue, bool)> {
        std::mem::take(&mut *lock(&self.events))
            .into_iter()
            .map(|e| {
                assert_eq!(e.device_guid, gremlin_core::event::normalize_guid(UUID_OSC));
                let InputId::Index(id) = e.identifier else {
                    panic!("an OSC event has a number")
                };
                (e.event_type, id, e.value, e.synthetic)
            })
            .collect()
    }

    fn step(&self, ms: u64) {
        self.clock.step(Duration::from_millis(ms));
        // The timer runs on its own thread; the input thread has seen its calls once this
        // returns.
        self.input.call_wait(|| (), Duration::from_secs(2)).unwrap();
    }

    fn id_of(&self, uid: &str) -> u32 {
        self.host.rows().by_uid(uid).unwrap().id
    }
}

fn press(id: u32, pressed: bool) -> (InputType, u32, InputValue, bool) {
    (
        InputType::JoystickButton,
        id,
        InputValue::Button(pressed),
        false,
    )
}

fn axis(id: u32, value: f64) -> (InputType, u32, InputValue, bool) {
    (InputType::JoystickAxis, id, InputValue::Axis(value), false)
}

fn approx(got: &[(InputType, u32, InputValue, bool)], want: &[(InputType, u32, InputValue, bool)]) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert_eq!((g.0, g.1, g.3), (w.0, w.1, w.3));
        match (&g.2, &w.2) {
            (InputValue::Axis(a), InputValue::Axis(b)) => {
                assert!((a - b).abs() < 1e-9, "{a} vs {b}");
            }
            (a, b) => assert_eq!(a, b),
        }
    }
}

fn float(v: f64) -> Value {
    Value::Double(v)
}

// ---- Rows (matches, answered_by) ---------------------------------------------

#[test]
fn rows_load_with_their_settings_and_numbers() {
    let rig = Rig::new();
    let rows = rig.host.rows();
    assert_eq!(rows.rows().len(), 11);
    let dead = rows.by_uid("dead").unwrap();
    assert_eq!(dead.deadzone, (-0.2, 0.2));
    assert!(dead.invert);
    // Buttons and axes are numbered apart, from 1 (`_lowest_free`).
    assert_eq!(rows.by_uid("fire").unwrap().id, 1);
    assert_eq!(rows.by_uid("hold").unwrap().id, 2);
    assert_eq!(rows.by_uid("throttle").unwrap().id, 1);
    assert_eq!(rows.by_uid("dead").unwrap().id, 2);
    assert!(rows.by_uid("fader").unwrap().is_pattern);
}

#[test]
fn matching_follows_osc_rows_matches() {
    let rig = Rig::new();
    let rows = rig.host.rows();
    let uids = |address: &str, args: &[Value]| -> Vec<String> {
        rows.matches(address, args)
            .iter()
            .map(|r| r.uid.clone())
            .collect()
    };
    assert_eq!(uids("/FIRE", &[]), ["fire"], "any case");
    // The exact input wins; the pattern is not reached (S147).
    assert_eq!(uids("/fader/one", &[]), ["exact"]);
    assert_eq!(uids("/fader/two", &[]), ["fader"]);
    // An incoming pattern reaches exact inputs only (S148).
    assert_eq!(uids("/fader/*", &[]), ["exact"]);
    // A data input needs the values to equal its data ("1" == 1.0).
    assert!(uids("/data", &[]).is_empty());
    assert_eq!(
        uids("/data", &[float(1.0), Value::Str("go".into())]),
        ["data"]
    );
    assert!(uids("/data", &[float(2.0), Value::Str("go".into())]).is_empty());
    let both: Vec<_> = rows
        .answered_by("/fader/one")
        .iter()
        .map(|r| r.uid.clone())
        .collect();
    assert_eq!(both, ["exact", "fader"]);
}

// ---- Buttons (_apply, _pulse, _button) --------------------------------------------------------

#[test]
fn a_message_with_no_value_presses_then_releases_after_the_delay() {
    let rig = Rig::new();
    rig.run();
    rig.send("/fire", vec![]);
    approx(&rig.taken(), &[press(1, true)]);
    rig.step(249);
    assert!(rig.taken().is_empty(), "the 250 ms wait is not over");
    rig.step(1);
    approx(&rig.taken(), &[press(1, false)]);
    // The state conditions read follows the events (`_osc_state`).
    assert!(!rig.host.button_by_number(1));
}

#[test]
fn a_value_holds_the_button_and_zero_releases_it() {
    let rig = Rig::new();
    rig.run();
    rig.send("/hold", vec![float(1.0)]);
    approx(&rig.taken(), &[press(2, true)]);
    assert!(rig.host.button_by_number(2));
    assert_eq!(rig.host.held_count(), 1);
    rig.send("/hold", vec![float(0.0)]);
    approx(&rig.taken(), &[press(2, false)]);
    assert!(!rig.host.button_by_number(2));
    // No value with "trigger" off holds it (`autorelease_no_arg` is not asked).
    rig.send("/hold", vec![]);
    approx(&rig.taken(), &[press(2, true)]);
    rig.step(5_000);
    assert!(rig.taken().is_empty(), "held until released");
}

#[test]
fn a_pattern_input_is_pressed_while_any_of_its_addresses_is() {
    let rig = Rig::new();
    rig.run();
    let pat = rig.id_of("pat");
    rig.send("/key/a", vec![float(1.0)]);
    approx(&rig.taken(), &[press(pat, true)]);
    rig.send("/key/b", vec![float(1.0)]);
    assert!(rig.taken().is_empty(), "another address already holds it");
    rig.send("/key/a", vec![float(0.0)]);
    assert!(rig.taken().is_empty(), "/key/b still holds it");
    rig.send("/key/b", vec![float(0.0)]);
    approx(&rig.taken(), &[press(pat, false)]);
}

#[test]
fn a_data_input_pulses_and_a_change_input_pulses_on_a_new_value() {
    let rig = Rig::new();
    rig.run();
    let data = rig.id_of("data");
    rig.send("/data", vec![float(1.0), Value::Str("go".into())]);
    approx(&rig.taken(), &[press(data, true)]);
    rig.step(250);
    approx(&rig.taken(), &[press(data, false)]);
    let chg = rig.id_of("chg");
    rig.send("/chg", vec![float(5.0)]);
    approx(&rig.taken(), &[press(chg, true)]);
    rig.step(50);
    approx(&rig.taken(), &[press(chg, false)]);
    rig.send("/chg", vec![float(5.0)]);
    assert!(rig.taken().is_empty(), "unchanged: no press");
    rig.send("/chg", vec![float(6.0)]);
    approx(&rig.taken(), &[press(chg, true)]);
}

// ---- Axes and encoders ------------------------------------------------------------------------

#[test]
fn an_axis_is_scaled_to_minus_one_to_one_then_shaped() {
    let rig = Rig::new();
    rig.run();
    rig.send("/throttle", vec![float(0.75)]);
    approx(&rig.taken(), &[axis(1, 0.5)]);
    rig.send("/throttle", vec![float(2.0)]);
    approx(&rig.taken(), &[axis(1, 1.0)]);
    assert!((rig.host.axis_by_number(1) - 1.0).abs() < 1e-9);
    // range -1..1 is the value itself; the deadzone (-0.2, 0.2) takes 0.6 to
    // (0.6 - 0.2) / 0.8 = 0.5 and Invert makes it -0.5; 0.1 is inside the deadzone.
    rig.send("/dead", vec![float(0.6)]);
    approx(&rig.taken(), &[axis(2, -0.5)]);
    rig.send("/dead", vec![float(0.1)]);
    let got = rig.taken();
    assert_eq!(got.len(), 1);
    assert!(matches!(got[0].2, InputValue::Axis(v) if v.abs() < 1e-9));
    // A value that is no number sends nothing.
    rig.send("/throttle", vec![Value::Str("up".into())]);
    assert!(rig.taken().is_empty());
}

#[test]
fn an_encoder_moves_its_axis_by_step_per_tick_and_stops_at_the_ends() {
    let rig = Rig::new();
    rig.run();
    let enc = rig.id_of("enc");
    rig.send("/enc", vec![float(1.0)]);
    approx(&rig.taken(), &[axis(enc, 0.4)]);
    rig.send("/enc", vec![float(1.0)]);
    approx(&rig.taken(), &[axis(enc, 0.8)]);
    rig.send("/enc", vec![float(1.0)]);
    approx(&rig.taken(), &[axis(enc, 1.0)]);
    rig.send("/enc", vec![float(-3.0)]);
    approx(&rig.taken(), &[axis(enc, -0.2)]);
    // Zero is no turn.
    rig.send("/enc", vec![float(0.0)]);
    assert!(rig.taken().is_empty());
}

#[test]
fn a_pulse_encoder_plays_each_tick_after_the_one_before() {
    let rig = Rig::new();
    rig.run();
    let id = rig.id_of("pulse");
    // 3 ticks clockwise: press, release 100 ms later, then the next two the same way.
    rig.send("/pulse", vec![float(3.0)]);
    approx(&rig.taken(), &[press(id, true)]);
    rig.step(100);
    approx(&rig.taken(), &[press(id, false), press(id, true)]);
    rig.step(100);
    approx(&rig.taken(), &[press(id, false), press(id, true)]);
    rig.step(100);
    approx(&rig.taken(), &[press(id, false)]);
    rig.step(1_000);
    assert!(rig.taken().is_empty());
    // The other way plays nothing.
    rig.send("/pulse", vec![float(-1.0)]);
    assert!(rig.taken().is_empty());
}

// ---- Stop, no Run, recorders, playback --------------------------------------------------------

#[test]
fn stop_releases_every_held_button_once_and_drops_the_state() {
    let rig = Rig::new();
    rig.run();
    rig.send("/hold", vec![float(1.0)]);
    rig.send("/key/a", vec![float(1.0)]);
    rig.send("/key/b", vec![float(1.0)]);
    rig.send("/fire", vec![]);
    rig.send("/throttle", vec![float(1.0)]);
    rig.taken();
    assert_eq!(rig.host.held_count(), 3);
    rig.stop();
    // One release per input, however many addresses; the pulse's wait is cancelled
    // (`_take_held`), and the order is the held keys' (uid, address) order.
    let mut got = rig.taken();
    got.sort_by_key(|g| g.1);
    let pat = rig.id_of("pat");
    approx(&got, &[press(1, false), press(2, false), press(pat, false)]);
    rig.step(10_000);
    assert!(rig.taken().is_empty(), "no auto-release comes after Stop");
    assert!(!rig.host.button_by_number(2));
    assert!(
        (rig.host.axis_by_number(1)).abs() < 1e-9,
        "the values are dropped"
    );
    // After Stop a message reaches nothing.
    rig.send("/hold", vec![float(1.0)]);
    assert!(rig.taken().is_empty());
}

/// S141, S40a (full check F4): the row's live value follows the button, not only the
/// messages. An auto-release (address only, Change) reads Released again, and so does a held
/// button Stop lets go of; last seen stays the message's.
#[test]
fn an_auto_release_and_stop_leave_the_live_value_released() {
    let rig = Rig::new();
    rig.run();
    let pressed = |uid: &str| rig.host.live(uid).and_then(|l| l.pressed);
    rig.send("/fire", vec![]);
    rig.send("/chg", vec![float(2.0)]);
    rig.send("/hold", vec![float(1.0)]);
    let seen = rig.host.live("fire").unwrap().last_seen;
    assert_eq!(
        (pressed("fire"), pressed("chg"), pressed("hold")),
        (Some(true), Some(true), Some(true))
    );
    rig.step(250);
    assert_eq!(pressed("fire"), Some(false), "auto-released after 250 ms");
    assert_eq!(pressed("chg"), Some(false), "auto-released after 50 ms");
    assert_eq!(
        rig.host.live("fire").unwrap().last_seen,
        seen,
        "no message came"
    );
    assert_eq!(pressed("hold"), Some(true), "held until released");
    rig.stop();
    assert_eq!(pressed("hold"), Some(false), "Stop let go of it");
    assert_eq!(
        (pressed("fire"), pressed("chg")),
        (Some(false), Some(false))
    );
}

#[test]
fn a_message_with_no_run_makes_no_event() {
    let rig = Rig::new();
    rig.send("/hold", vec![float(1.0)]);
    assert!(rig.taken().is_empty());
}

#[test]
fn a_recorder_hears_the_events_with_or_without_a_run_and_without_events_when_stopped() {
    let rig = Rig::new();
    let heard: Arc<Mutex<Vec<(String, Recorded)>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let id = rig.host.add_recorder(Arc::new(move |uid, what| {
        lock(&sink).push((uid.to_owned(), what))
    }));
    // `OscHost::recording`: messages are applied with no Run for the recorder alone.
    rig.send("/hold", vec![float(1.0)]);
    rig.send("/throttle", vec![float(0.5)]);
    assert!(
        rig.taken().is_empty(),
        "no Run: no event reaches the profile"
    );
    {
        let heard = lock(&heard);
        assert_eq!(heard[0], ("hold".to_owned(), Recorded::Button(true)));
        assert_eq!(heard[1], ("throttle".to_owned(), Recorded::Axis(0.0)));
    }
    rig.host.remove_recorder(id);
    assert!(!OscHost::recording(&*rig.host));
}

#[test]
fn a_macro_step_plays_synthetic_events_and_refuses_the_wrong_kind() {
    let rig = Rig::new();
    assert!(!rig.host.play("hold", "button", 1.0), "not running");
    rig.run();
    assert!(rig.host.play("hold", "button", 1.0));
    assert_eq!(
        rig.taken(),
        vec![(InputType::JoystickButton, 2, InputValue::Button(true), true)]
    );
    assert!(rig.host.play("throttle", "axis", 3.0), "clamped to 1");
    assert_eq!(
        rig.taken(),
        vec![(InputType::JoystickAxis, 1, InputValue::Axis(1.0), true)]
    );
    assert!(
        !rig.host.play("throttle", "button", 1.0),
        "a button step on an axis"
    );
    assert!(!rig.host.play("nobody", "button", 1.0));
    assert!(rig.taken().is_empty());
    let live = rig.host.live("throttle").unwrap();
    assert_eq!((live.axis, live.synthetic), (Some(1.0), true));
}

#[test]
fn send_test_goes_through_apply_and_a_release_ends_a_pulse() {
    let rig = Rig::new();
    assert!(
        !rig.host.send_test("hold", "press", 0.0),
        "no Run: live value only"
    );
    assert_eq!(rig.host.live("hold").unwrap().pressed, Some(true));
    rig.run();
    assert!(rig.host.send_test("hold", "press", 0.0));
    approx(&rig.taken(), &[press(2, true)]);
    assert!(rig.host.send_test("hold", "release", 0.0));
    approx(&rig.taken(), &[press(2, false)]);
    assert!(rig.host.send_test("throttle", "value", 0.25));
    approx(&rig.taken(), &[axis(1, -0.5)]);
    assert!(!rig.host.send_test("hold", "bogus", 0.0));
}

#[test]
fn a_matched_message_notes_the_live_value_and_the_last_address() {
    let rig = Rig::new();
    rig.send("/fader/9", vec![float(0.5)]);
    assert_eq!(rig.host.last_address("fader").as_deref(), Some("/fader/9"));
    let live = rig.host.live("fader").unwrap();
    assert_eq!(live.axis, Some(0.0));
    assert!(!live.synthetic);
    rig.send("/key/z", vec![float(1.0)]);
    assert!(rig.host.take_press("pat"));
    assert!(!rig.host.take_press("pat"), "the mark is cleared");
    rig.host.reset_live();
    assert!(rig.host.live("fader").is_none());
    assert!(rig.host.last_address("fader").is_none());
}

#[test]
fn the_json_numbers_load_as_python_reads_them() {
    // `_deadzone`, `enc_step` and the ranges may be numbers or numeric text.
    let doc = json!({"inputs": [
        {"uid": "a", "mode": "axis", "label": "/a", "range_min": "-2", "range_max": 2.0,
         "deadzone": [-0.1, "0.3"]}
    ]});
    let rows = OscRows::load(&doc);
    let row = rows.by_uid("a").unwrap();
    assert_eq!(
        (row.range_min, row.range_max, row.deadzone),
        (-2.0, 2.0, (-0.1, 0.3))
    );
}

#[test]
fn g_matches_python_format_g() {
    for (value, text) in [
        (0.5, "0.5"),
        (1.0, "1"),
        (-0.2, "-0.2"),
        (0.123456789, "0.123457"),
        (1234567.0, "1.23457e+06"),
        (0.00001234, "1.234e-05"),
        (100.0, "100"),
    ] {
        assert_eq!(g(value), text);
    }
}

#[test]
fn the_osc_runtime_resolves_uids_and_plays_a_step_as_its_rows_kind() {
    use gremlin_core::output::OscRuntime;
    let rig = Rig::new();
    rig.run();
    // The rows by uid and by number (osc_persist.osc_rows()).
    assert_eq!(
        rig.host.identifier_of_uid("hold"),
        Some((InputType::JoystickButton, 2))
    );
    assert_eq!(
        rig.host
            .uid_of_number(InputType::JoystickButton, 2)
            .as_deref(),
        Some("hold")
    );
    assert_eq!(rig.host.identifier_of_uid("nobody"), None);
    // A step plays by the row's own kind: a button pressed, an axis clamped to -1..1.
    assert!(rig.host.play_step(Some("hold"), 1.0));
    assert!(rig.host.play_step(Some("throttle"), 3.0));
    assert_eq!(
        rig.taken(),
        vec![
            (InputType::JoystickButton, 2, InputValue::Button(true), true),
            (InputType::JoystickAxis, 1, InputValue::Axis(1.0), true),
        ]
    );
    // None chosen, or an input OSC's file lacks: not played.
    assert!(!rig.host.play_step(None, 1.0));
    assert!(!rig.host.play_step(Some("nobody"), 1.0));
    assert!(rig.taken().is_empty());
}

#[test]
fn a_missing_condition_input_is_logged_ten_times_per_run() {
    // gremlin.trace.log_limited: REPEAT_LIMIT lines, one more with the note, then none;
    // Run start (trace.osc_reset()) counts anew. A private tracer keeps the count apart.
    let clock = VirtualClock::starting_now();
    let host = AppOscHost::new(
        Arc::new(|| None),
        Arc::new(|| "Default".to_owned()),
        Arc::new({
            let input: InputThread<Event> =
                InputThread::new(Arc::new(clock.clone()) as Arc<dyn Clock>);
            input.start().unwrap();
            input
        }),
        trace::Tracer::new(Arc::new(clock.clone()), None),
    );
    let first = host.condition_missing_line("gone").unwrap();
    assert_eq!(
        first,
        "Condition: OSC input gone is missing; the condition runs neither branch."
    );
    for _ in 1..10 {
        assert_eq!(
            host.condition_missing_line("gone").as_deref(),
            Some(first.as_str())
        );
    }
    let last = host.condition_missing_line("gone").unwrap();
    assert!(last.ends_with(trace::LOG_REPEAT_NOTE), "{last}");
    assert_eq!(host.condition_missing_line("gone"), None);
    assert!(host.condition_missing_line("other").is_some(), "per input");
    host.run_started();
    assert_eq!(
        host.condition_missing_line("gone").as_deref(),
        Some(first.as_str())
    );
}

// ---- RUST-OSCMGR-THREADS: the old program's main / input thread split (`_from_thread`) ----

const WAIT: Duration = Duration::from_secs(5);

/// A Run started on the input thread, as the engine starts it: each message's inputs part
/// then runs there (`_route`: `_input_here and _running`).
fn routed_rig() -> Rig {
    let rig = Rig::new();
    rig.host.set_input_thread(rig.input.clone());
    let (host, manager) = (rig.host.clone(), rig.manager.clone());
    rig.input
        .call_wait(
            move || {
                host.run_started();
                manager.start();
            },
            WAIT,
        )
        .unwrap();
    rig
}

/// Holds the input thread until the returned gate is set (what is queued meanwhile waits).
fn hold_input(input: &InputThread<Event>) -> Arc<gremlin_core::sync::Event> {
    let gate = Arc::new(gremlin_core::sync::Event::new());
    let held = Arc::clone(&gate);
    input
        .call(move || {
            held.wait_timeout(WAIT);
        })
        .unwrap();
    gate
}

/// The old program applies a routed message on the input thread (`_on_input`), in order with the
/// Run's Stop there: a message that arrives after Stop was queued reaches no input (the
/// button is refused as not running), so Stop releases nothing it did not see pressed.
/// Applying it on the receiving thread pressed it before Stop and released it in Stop.
#[test]
fn a_message_queued_after_stop_reaches_no_input() {
    let rig = routed_rig();
    let gate = hold_input(&rig.input);
    let manager = rig.manager.clone();
    rig.input.call(move || manager.stop()).unwrap();
    rig.send("/hold", vec![Value::Double(1.0)]);
    gate.set();
    assert!(rig.input.wait_idle(WAIT));
    assert_eq!(rig.taken(), vec![], "no press, no release");
}

/// The window's part runs at once on the receiving thread (`_on_main`: live value, quick
/// tap, last address), even while the input thread is busy; the event is made on the input
/// thread, after what was queued there before the message.
#[test]
fn routed_inputs_run_on_the_input_thread_and_live_values_at_once() {
    let rig = routed_rig();
    let threads: Arc<Mutex<Vec<std::thread::ThreadId>>> = Arc::default();
    let (events, seen) = (Arc::clone(&rig.events), Arc::clone(&threads));
    rig.host.set_sink(Arc::new(move |event| {
        lock(&seen).push(std::thread::current().id());
        lock(&events).push(event);
    }));
    let input_id = rig
        .input
        .call_wait(|| std::thread::current().id(), WAIT)
        .unwrap();
    let gate = hold_input(&rig.input);
    rig.send("/hold", vec![Value::Double(1.0)]);
    assert_eq!(
        rig.host.live("hold").and_then(|l| l.pressed),
        Some(true),
        "the live value is noted at once"
    );
    assert_eq!(rig.host.last_address("hold").as_deref(), Some("/hold"));
    assert!(
        rig.host.take_press("hold"),
        "the quick tap is marked at once"
    );
    assert!(
        lock(&rig.events).is_empty(),
        "the press waits for the input thread"
    );
    gate.set();
    assert!(rig.input.wait_idle(WAIT));
    let id = rig.id_of("hold");
    assert_eq!(
        rig.taken(),
        vec![(
            InputType::JoystickButton,
            id,
            InputValue::Button(true),
            false
        )]
    );
    assert_eq!(*lock(&threads), vec![input_id], "made on the input thread");
}

/// A press applied on the input thread reaches the profile before anything queued after the
/// message (the old program's emit there is direct, `release_held`'s "reach the profile before this
/// returns"): a Stop queued behind it releases a press the profile has seen. Wired as the
/// engine wires it (sink `deliver`, `set_sink_now` with `deliver_now`); with `deliver` only
/// the press is queued behind Stop, whose handler swap drops it.
#[test]
fn a_press_reaches_the_profile_before_a_stop_queued_after_it() {
    let rig = routed_rig();
    let profile: Arc<Mutex<Vec<InputValue>>> = Arc::default();
    let heard = Arc::clone(&profile);
    rig.input.set_handler(Some(Box::new(move |event: Event| {
        lock(&heard).push(event.value)
    })));
    let (queued, now) = (rig.input.clone(), rig.input.clone());
    rig.host.set_sink(Arc::new(move |event| {
        let _ = queued.deliver(event);
    }));
    rig.host.set_sink_now(Arc::new(move |event| {
        let _ = now.deliver_now(event);
    }));
    let gate = hold_input(&rig.input);
    rig.send("/hold", vec![Value::Double(1.0)]);
    // The engine's stop_here: handler off, held buttons released through the wiring.
    let (input, host, manager, stopped) = (
        rig.input.clone(),
        rig.host.clone(),
        rig.manager.clone(),
        Arc::clone(&profile),
    );
    rig.input
        .call(move || {
            input.set_handler(None);
            host.collect_begin();
            host.release_held_events();
            let sink: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(|_| {});
            for event in host.collect_end(sink) {
                lock(&stopped).push(event.value);
            }
            manager.stop();
        })
        .unwrap();
    gate.set();
    assert!(rig.input.wait_idle(WAIT));
    assert_eq!(
        *lock(&profile),
        vec![InputValue::Button(true), InputValue::Button(false)]
    );
}

#[test]
fn every_packet_reaches_incoming_once_and_a_dropped_guard_unsubscribes() {
    let rig = Rig::new();
    let heard: Arc<Mutex<Vec<(String, usize, SocketAddr)>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let guard = rig
        .host
        .subscribe_incoming(Arc::new(move |address, args, peer| {
            lock(&sink).push((address.to_owned(), args.len(), peer));
        }));
    // No Run, no row for it: still heard, once (`OscRuntime().incoming`).
    rig.send("/nothing/here", vec![float(1.0), float(2.0)]);
    rig.send("/fire", vec![]);
    {
        let heard = lock(&heard);
        assert_eq!(heard.len(), 2);
        assert_eq!(heard[0].0, "/nothing/here");
        assert_eq!(heard[0].1, 2);
        assert_eq!(heard[0].2, "127.0.0.1:9000".parse().unwrap());
        assert_eq!(heard[1].0, "/fire");
    }
    drop(guard);
    rig.send("/fire", vec![]);
    assert_eq!(lock(&heard).len(), 2, "the guard unsubscribed");
}

/// LOCK-FIX2: the mode hook locks other state (the engine's), so `play` and `send_test` read
/// it before taking the OSC lock. A mode hook that reads the host (as a lock cycle would)
/// hangs on the old code, which called it under the host lock; the waits here are bounded.
#[test]
fn the_mode_is_read_outside_the_osc_lock() {
    use std::sync::OnceLock;
    let clock = VirtualClock::starting_now();
    let input: InputThread<Event> = InputThread::new(Arc::new(clock.clone()) as Arc<dyn Clock>);
    input.start().unwrap();
    let cell: Arc<OnceLock<Arc<AppOscHost>>> = Arc::new(OnceLock::new());
    let c = cell.clone();
    let host = AppOscHost::new(
        Arc::new(move || serde_json::from_str(FILE).ok()),
        Arc::new(move || {
            // Needs the host's inner lock, as the engine state's lock would in a cycle.
            if let Some(h) = c.get() {
                let _ = h.live("fire");
            }
            "Default".to_owned()
        }),
        Arc::new(input.clone()),
        trace::global().clone(),
    );
    cell.set(host.clone()).ok();
    host.set_sink(Arc::new(|_| {}));
    host.run_started();
    let h = host.clone();
    let done = gremlin_core::threads::start(
        "osc-mode-test",
        move || {
            assert!(h.play("fire", "button", 1.0));
            assert!(h.send_test("fire", "press", 1.0));
        },
        None,
    )
    .unwrap();
    assert!(
        done.wait(Duration::from_secs(5)),
        "the mode was read under the OSC lock"
    );
}

/// 45: an incoming pattern that no input matches says so in Trace; the old line blamed
/// "exact addresses", which is not how inputs match (OSC 1.0 matching, 09 S148).
#[test]
fn an_unmatched_incoming_pattern_says_no_input_matches() {
    let clock = VirtualClock::starting_now();
    let input: InputThread<Event> = InputThread::new(Arc::new(clock.clone()) as Arc<dyn Clock>);
    input.start().unwrap();
    let tracer = trace::Tracer::new(Arc::new(clock.clone()), None);
    tracer.set_enabled(true);
    tracer.set_osc_all(true);
    let host = AppOscHost::new(
        Arc::new(|| serde_json::from_str(FILE).ok()),
        Arc::new(|| "Default".to_owned()),
        Arc::new(input.clone()),
        tracer.clone(),
    );
    host.set_sink(Arc::new(|_| {}));
    let manager = OscManager::new(host.clone(), tracer.clone(), true);
    host.run_started();
    manager.start();
    manager.dispatch(&Received {
        address: "/nothing/*".to_owned(),
        args: vec![float(1.0)],
        peer: "127.0.0.1:9000".parse().unwrap(),
        time: 0.0,
    });
    let lines = tracer
        .lines()
        .into_iter()
        .map(|l| l.detail)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(lines.contains("wildcard address /nothing/*"), "{lines}");
    assert!(lines.contains("no input matches"), "{lines}");
    assert!(!lines.contains("exact addresses"), "{lines}");
}

/// 46: a Change input's live row shows the button, not the message. A repeated, unchanged
/// value presses nothing, so the row stays Released and takes no press mark. The old code
/// read the row's state from the value, so the repeat turned it to Pressed and left it so.
#[test]
fn a_change_input_repeating_its_value_stays_released() {
    let rig = Rig::new();
    rig.run();
    let pressed = || rig.host.live("chg").and_then(|l| l.pressed);
    rig.send("/chg", vec![float(1.0)]);
    assert_eq!(pressed(), Some(true), "a new value presses");
    assert!(rig.host.take_press("chg"));
    rig.step(50);
    rig.taken();
    assert_eq!(pressed(), Some(false), "its wait ran out");
    rig.send("/chg", vec![float(1.0)]);
    assert!(rig.taken().is_empty(), "no press");
    assert_eq!(pressed(), Some(false), "an unchanged value presses nothing");
    assert!(!rig.host.take_press("chg"), "and marks no press");
    rig.send("/chg", vec![float(2.0)]);
    assert_eq!(pressed(), Some(true), "a changed value presses again");
}

/// 9: the inputs a Run and the live rows use are what the page holds, saved or not: with a
/// page source set, a reload reads it and not the file. The old host read only the file, so
/// an input added on the page did not exist for the receiver until it was saved.
#[test]
fn the_host_reads_the_inputs_from_the_page_when_it_has_one() {
    let rig = Rig::new();
    assert!(rig.host.rows().by_uid("new").is_none());
    let page: Arc<Mutex<Json>> = Arc::new(Mutex::new(json!({"inputs": []})));
    let held = Arc::clone(&page);
    rig.host
        .set_rows_source(Arc::new(move || Some(lock(&held).clone())));
    assert!(
        rig.host.rows().by_uid("fire").is_none(),
        "the page's list, not the file's"
    );
    *lock(&page) = json!({"inputs": [{"uid": "new", "type": "button", "label": "/new"}]});
    rig.host.reload();
    assert!(rig.host.rows().by_uid("new").is_some());
    rig.run();
    rig.send("/new", vec![float(1.0)]);
    assert_eq!(rig.taken().len(), 1, "the unsaved input works in a Run");
    assert!(rig.host.live("new").is_some());
}

/// The page gone (its source answers nothing) reads the rows from the file, not as none.
/// Fails on old code: the rows read as empty then.
#[test]
fn rows_fall_back_to_the_file_when_the_page_is_gone() {
    let rig = Rig::new();
    assert!(rig.host.rows().by_uid("fire").is_some(), "the file's list");
    rig.host.set_rows_source(Arc::new(|| None));
    assert!(rig.host.rows().by_uid("fire").is_some());
}

/// OSC-LAST-SEEN-UPTIME-TEST-MODE: the page's last seen is the program clock's now minus the
/// age on the clock that stamped it. Test mode's host clock is the stepped test clock and the
/// program's is another (real time), so the age must not mix them. Fails on the old code: the
/// age was the program clock's monotonic minus the host's stamp (here 1000 s, not 0).
#[test]
fn the_page_s_last_seen_ages_on_the_hosts_own_clock() {
    use crate::layout_pages::AppOscRuntime;
    use gremlin_ui::backends::osc_layout::OscRuntime;
    use std::time::UNIX_EPOCH;
    let rig = Rig::new();
    rig.run();
    rig.send("/fire", vec![]);
    let program = VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let runtime = AppOscRuntime {
        host: Arc::clone(&rig.host),
        clock: Arc::new(program),
    };
    let live = runtime.live("fire").expect("fire has been seen");
    assert!(
        (live.last_seen - 1_700_000_000.0).abs() < 0.001,
        "seen just now, not {} s ago",
        1_700_000_000.0 - live.last_seen
    );
    rig.stop();
}
