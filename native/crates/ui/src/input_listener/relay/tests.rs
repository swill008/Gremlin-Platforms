// SPDX-License-Identifier: GPL-3.0-only

//! The relay over a fake program: the filters, the Esc hold on the virtual clock, the
//! connections and the highlighting calls. The rules themselves are compared with the old program in
//! `tests.rs`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;

use super::*;

const STICK: &str = "11111111-1111-1111-1111-111111111111";
const VJOY: &str = "22222222-2222-2222-2222-222222222222";

#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<String>>,
    sink: Mutex<Option<Arc<dyn Hear>>>,
    live: Arc<AtomicUsize>,
}

struct Guard(Arc<AtomicUsize>);

impl Drop for Guard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Fake {
    fn note(&self, text: impl Into<String>) {
        lock(&self.calls).push(text.into());
    }

    fn calls(&self) -> Vec<String> {
        lock(&self.calls).clone()
    }

    fn sink(&self) -> Arc<dyn Hear> {
        lock(&self.sink).clone().expect("connected")
    }
}

impl ListenerSource for Fake {
    fn connect(&self, wants: Wants, sink: Arc<dyn Hear>) -> Box<dyn Send> {
        self.note(format!(
            "connect joystick={} mouse={}",
            wants.joystick, wants.mouse
        ));
        *lock(&self.sink) = Some(sink);
        self.live.fetch_add(1, Ordering::SeqCst);
        Box::new(Guard(Arc::clone(&self.live)))
    }

    fn mouse_hook_acquire(&self) {
        self.note("mouse acquire");
    }

    fn mouse_hook_release(&self) {
        self.note("mouse release");
    }

    fn mute_mouse(&self, on: bool) {
        self.note(format!("mute {on}"));
    }

    fn hold_highlight(&self, holder: &str) {
        self.note(format!("hold {holder}"));
    }

    fn release_highlight(&self, holder: &str, delay: Duration) {
        self.note(format!("release {holder} {}", delay.as_secs()));
    }

    fn is_output_device(&self, guid: &str) -> bool {
        guid == VJOY
    }
}

struct Rig {
    fake: Arc<Fake>,
    clock: VirtualClock,
    listener: Arc<InputListener>,
    done: Arc<Mutex<Vec<Vec<Heard>>>>,
}

fn rig(types: &[&str], multiple: bool) -> Rig {
    let fake = Arc::new(Fake::default());
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
    let done: Arc<Mutex<Vec<Vec<Heard>>>> = Arc::default();
    let sink = Arc::clone(&done);
    let listener = InputListener::new(
        Arc::clone(&fake) as Arc<dyn ListenerSource>,
        Arc::new(clock.clone()),
        Arc::new(move |inputs| lock(&sink).push(inputs)),
    );
    let names: Vec<String> = types.iter().map(|t| (*t).to_owned()).collect();
    listener.set_event_types(&names).expect("types");
    listener.set_multiple_inputs(multiple);
    Rig {
        fake,
        clock,
        listener,
        done,
    }
}

fn button(guid: &str, index: u32, pressed: bool) -> Event {
    Event::new(
        InputType::JoystickButton,
        InputId::Index(index),
        guid,
        InputValue::Button(pressed),
    )
}

fn axis(guid: &str, index: u32, value: f64) -> Event {
    Event::new(
        InputType::JoystickAxis,
        InputId::Index(index),
        guid,
        InputValue::Axis(value),
    )
}

fn key(scan_code: u32, pressed: bool) -> Event {
    Event::new(
        InputType::Keyboard,
        InputId::Key {
            scan_code,
            extended: false,
        },
        gremlin_core::event::UUID_KEYBOARD,
        InputValue::Button(pressed),
    )
}

#[test]
fn enabling_holds_and_connects_and_a_press_ends_it() {
    let rig = rig(&["button", "key"], false);
    assert!(rig.listener.set_enabled(true));
    let holder = rig.listener.holder().to_owned();
    assert_eq!(
        rig.fake.calls(),
        vec![
            format!("hold {holder}"),
            "connect joystick=true mouse=false".to_owned()
        ]
    );
    rig.fake.sink().joystick(&button(STICK, 3, true));
    let done = lock(&rig.done).clone();
    assert_eq!(done.len(), 1);
    assert_eq!(done[0][0].identifier, vec![3]);
    assert_eq!(done[0][0].event_type, "button");
    assert_eq!(done[0][0].guid, STICK);
    // Listening ended: disconnected, and a later press is not heard.
    assert_eq!(rig.fake.live.load(Ordering::SeqCst), 0);
    rig.fake.sink().joystick(&button(STICK, 4, true));
    assert_eq!(lock(&rig.done).len(), 1);
}

#[test]
fn what_the_program_made_or_owns_is_not_heard() {
    let rig = rig(&["button"], false);
    rig.listener.set_enabled(true);
    let sink = rig.fake.sink();
    let mut synthetic = button(STICK, 1, true);
    synthetic.synthetic = true;
    sink.joystick(&synthetic);
    sink.joystick(&button(gremlin_core::event::UUID_LOGICAL_DEVICE, 1, true));
    sink.joystick(&button(gremlin_core::event::UUID_VIRTUAL, 1, true));
    // The program's own vJoy output.
    sink.joystick(&button(VJOY, 1, true));
    // A type that is not listened for.
    sink.joystick(&axis(STICK, 1, 1.0));
    assert!(lock(&rig.done).is_empty());
    sink.joystick(&button(STICK, 2, true));
    assert_eq!(lock(&rig.done).len(), 1);
}

#[test]
fn an_axis_counts_after_a_move_of_a_third_and_not_after_silence() {
    let rig = rig(&["axis"], false);
    rig.listener.set_enabled(true);
    let sink = rig.fake.sink();
    // The first value only starts the record; a small move and a drift do not count.
    sink.joystick(&axis(STICK, 0, 0.0));
    sink.joystick(&axis(STICK, 0, 0.2));
    assert!(lock(&rig.done).is_empty());
    // Five seconds of silence: seen anew.
    rig.clock.step(Duration::from_secs(6));
    sink.joystick(&axis(STICK, 0, 1.0));
    assert!(lock(&rig.done).is_empty());
    // Then a big move counts.
    sink.joystick(&axis(STICK, 0, -0.5));
    let done = lock(&rig.done).clone();
    assert_eq!(done.len(), 1);
    assert_eq!(done[0][0].event_type, "axis");
}

/// The relay asks the shared `Significance`, not a record of its own: an axis the main window's
/// highlight saw first is already "seen" when the listener hears it (the old program's singleton).
#[test]
fn the_listener_uses_the_shared_significance() {
    let shared = Arc::new(significance::Significance::default());
    let fake = Arc::new(Fake::default());
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
    let done: Arc<Mutex<Vec<Vec<Heard>>>> = Arc::default();
    let sink = Arc::clone(&done);
    let listener = InputListener::with_significance(
        Arc::clone(&fake) as Arc<dyn ListenerSource>,
        Arc::new(clock.clone()),
        Arc::clone(&shared),
        Arc::new(move |inputs| lock(&sink).push(inputs)),
    );
    listener
        .set_event_types(&["axis".to_owned()])
        .expect("types");
    listener.set_enabled(true);
    // Someone else (the highlight) saw the axis at 0.0 just now.
    assert!(!shared.should_process(&axis(STICK, 0, 0.0), clock.monotonic()));
    // So the first value the listener hears already counts as a move.
    fake.sink().joystick(&axis(STICK, 0, 0.9));
    assert_eq!(lock(&done).len(), 1);
}

#[test]
fn a_hat_counts_unless_centred() {
    let rig = rig(&["hat"], false);
    rig.listener.set_enabled(true);
    let sink = rig.fake.sink();
    let hat = |direction| {
        Event::new(
            InputType::JoystickHat,
            InputId::Index(1),
            STICK,
            InputValue::Hat(direction),
        )
    };
    sink.joystick(&hat(HatDirection::Center));
    assert!(lock(&rig.done).is_empty());
    sink.joystick(&hat(HatDirection::North));
    assert_eq!(lock(&rig.done).len(), 1);
}

/// PLG-HAT-PRESS: a heard hat keeps its direction's name (for the plugins' `controlPressed`);
/// other inputs carry none. Fails on the old code: `Heard` had no `direction` (and the relay
/// dropped it), so this does not even compile there.
#[test]
fn a_heard_hat_keeps_its_direction() {
    let hat = |direction| {
        heard_of(&Event::new(
            InputType::JoystickHat,
            InputId::Index(1),
            STICK,
            InputValue::Hat(direction),
        ))
    };
    assert_eq!(
        hat(HatDirection::NorthWest).direction.as_deref(),
        Some("north-west")
    );
    assert_eq!(hat(HatDirection::South).direction.as_deref(), Some("south"));
    assert_eq!(hat(HatDirection::Center).direction, None);
    assert_eq!(heard_of(&button(STICK, 2, true)).direction, None);
    // One hat counts once whatever its direction (the rules' equality is unchanged).
    assert_eq!(hat(HatDirection::North), hat(HatDirection::East));
}

#[test]
fn esc_held_for_a_second_cancels_and_a_short_press_does_not() {
    let rig = rig(&["button"], false);
    rig.listener.set_enabled(true);
    let sink = rig.fake.sink();
    // A short press and release: no cancel (the key type is not listened for, so nothing is
    // recorded either).
    sink.keyboard(&key(1, true));
    rig.clock.step(Duration::from_millis(500));
    sink.keyboard(&key(1, false));
    rig.clock.step(Duration::from_secs(2));
    assert!(lock(&rig.done).is_empty());
    assert_eq!(rig.fake.live.load(Ordering::SeqCst), 1);
    // A hold of a second ends listening with no inputs.
    sink.keyboard(&key(1, true));
    rig.clock.step(Duration::from_millis(999));
    assert!(lock(&rig.done).is_empty());
    rig.clock.step(Duration::from_millis(2));
    assert_eq!(*lock(&rig.done), vec![Vec::<Heard>::new()]);
    assert_eq!(rig.fake.live.load(Ordering::SeqCst), 0);
}

#[test]
fn keys_are_recorded_with_their_scan_code_and_extended_flag() {
    let rig = rig(&["key"], false);
    rig.listener.set_enabled(true);
    rig.fake.sink().keyboard(&Event::new(
        InputType::Keyboard,
        InputId::Key {
            scan_code: 30,
            extended: true,
        },
        gremlin_core::event::UUID_KEYBOARD,
        InputValue::Button(true),
    ));
    let done = lock(&rig.done).clone();
    assert_eq!(done[0][0].identifier, vec![30, 1]);
    assert_eq!(done[0][0].event_type, "key");
}

#[test]
fn several_inputs_end_on_the_first_release() {
    let rig = rig(&["button"], true);
    rig.listener.set_enabled(true);
    let sink = rig.fake.sink();
    sink.joystick(&button(STICK, 1, true));
    sink.joystick(&button(STICK, 2, true));
    assert_eq!(rig.listener.input_count(), 2);
    sink.joystick(&button(STICK, 1, false));
    let done = lock(&rig.done).clone();
    assert_eq!(done[0].len(), 2);
}

#[test]
fn the_mouse_hook_is_taken_and_given_back() {
    let rig = rig(&["mouse"], false);
    rig.listener.set_enabled(true);
    assert!(rig.fake.calls().contains(&"mouse acquire".to_owned()));
    assert!(rig
        .fake
        .calls()
        .contains(&"connect joystick=false mouse=true".to_owned()));
    let sink = rig.fake.sink();
    let mouse = |n: u32, pressed| {
        Event::new(
            InputType::Mouse,
            InputId::Index(n),
            gremlin_core::event::UUID_KEYBOARD,
            InputValue::Button(pressed),
        )
    };
    // The wheel ends listening at once.
    sink.mouse(&mouse(MouseButton::WheelUp as u32, true));
    assert_eq!(lock(&rig.done).len(), 1);
    assert!(rig.fake.calls().contains(&"mouse release".to_owned()));
}

#[test]
fn disabling_cancels_and_releases_highlighting_after_a_delay() {
    let rig = rig(&["button"], false);
    rig.listener.set_enabled(true);
    assert!(rig.listener.set_enabled(false));
    assert!(!rig.listener.set_enabled(false));
    let holder = rig.listener.holder().to_owned();
    assert_eq!(
        rig.fake.calls().last(),
        Some(&format!("release {holder} 2"))
    );
    assert_eq!(rig.fake.live.load(Ordering::SeqCst), 0);
    assert!(lock(&rig.done).is_empty());
}

#[test]
fn wrong_type_names_are_refused_with_pythons_text() {
    let rig = rig(&[], false);
    let err = rig.listener.set_event_types(&["nonsense".to_owned()]);
    assert_eq!(err, Err("Invalid type in lookup".to_owned()));
}

// Gripe 83: the pointer on the prompt's Cancel button holds the program's mouse stream back,
// once per hold, and listening ending (or the listener going) lets it go.
#[test]
fn the_pointer_on_cancel_holds_the_mouse_back_and_ending_lets_it_go() {
    let r = rig(&["mouse"], false);
    r.listener.set_enabled(true);
    r.listener.set_pointer_on_cancel(true);
    r.listener.set_pointer_on_cancel(true);
    r.listener.set_pointer_on_cancel(false);
    r.listener.set_pointer_on_cancel(true);
    r.listener.set_enabled(false);
    let mutes: Vec<String> = r
        .fake
        .calls()
        .into_iter()
        .filter(|c| c.starts_with("mute"))
        .collect();
    assert_eq!(
        mutes,
        ["mute true", "mute false", "mute true", "mute false"],
        "one call per change; ending listening lets go"
    );
}
