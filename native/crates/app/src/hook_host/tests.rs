// SPDX-License-Identifier: GPL-3.0-only

//! HookHost against `FakeHooks`: never a real hook.

use std::sync::atomic::{AtomicU32, Ordering};

use gremlin_core::event::{InputId, InputType, InputValue, UUID_KEYBOARD};
use gremlin_core::output::MouseButton;

use super::*;

#[derive(Default)]
struct Heard(Mutex<Vec<Event>>);

impl MouseFeed for Heard {
    fn emit_mouse(&self, event: &Event) {
        lock(&self.0).push(event.clone());
    }
}

struct Rig {
    host: Arc<HookHost>,
    fake: FakeHooks,
    heard: Arc<Heard>,
    wakes: Arc<AtomicU32>,
}

fn rig(no_hooks: bool) -> Rig {
    let fake = FakeHooks::default();
    let heard = Arc::new(Heard::default());
    let wakes = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&wakes);
    let host = HookHost::new(
        Box::new(fake.clone()),
        Arc::clone(&heard) as Arc<dyn MouseFeed>,
        no_hooks,
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    Rig {
        host,
        fake,
        heard,
        wakes,
    }
}

fn key(scan_code: u32) -> KeyEvent {
    KeyEvent {
        scan_code,
        is_extended: false,
        is_pressed: true,
        is_injected: false,
        is_own: false,
    }
}

fn click(button: Option<MouseButton>, is_pressed: bool) -> MouseEvent {
    MouseEvent { button, is_pressed }
}

#[test]
fn the_keyboard_hook_starts_once_at_build_and_stops_at_quit() {
    let r = rig(false);
    assert!(!r.host.keys_running());
    assert!(r.host.start());
    assert!(!r.host.start(), "a second start does nothing");
    assert!(r.host.keys_running());
    assert_eq!(r.fake.calls(), ["start_keys"]);
    r.host.stop();
    r.host.stop();
    assert!(!r.host.keys_running());
    assert_eq!(r.fake.calls(), ["start_keys", "stop_keys"]);
    // `restart()`: a start after a stop starts again.
    assert!(r.host.start());
    assert_eq!(r.fake.calls().len(), 3);
}

#[test]
fn mouse_acquires_are_counted_and_the_last_release_stops_it() {
    let r = rig(false);
    r.host.mouse_acquire();
    r.host.mouse_acquire();
    assert_eq!(r.host.mouse_users(), 2);
    assert_eq!(
        r.fake.calls(),
        ["mouse_acquire"],
        "only the first starts it"
    );
    r.host.mouse_release();
    assert_eq!(r.host.mouse_users(), 1);
    assert!(r.host.mouse_running(), "2 acquires + 1 release: still on");
    assert_eq!(r.fake.calls(), ["mouse_acquire"]);
    r.host.mouse_release();
    assert!(!r.host.mouse_running());
    assert_eq!(r.fake.calls(), ["mouse_acquire", "mouse_release"]);
    // A release with no acquire does nothing.
    r.host.mouse_release();
    assert_eq!(r.host.mouse_users(), 0);
    assert_eq!(r.fake.calls().len(), 2);
}

#[test]
fn quit_stops_both_hooks_whatever_the_mouse_count() {
    let r = rig(false);
    r.host.start();
    r.host.mouse_acquire();
    r.host.mouse_acquire();
    r.host.stop();
    assert!(!r.host.keys_running() && !r.host.mouse_running());
    assert_eq!(r.host.mouse_users(), 0);
    assert_eq!(
        r.fake.calls(),
        ["start_keys", "mouse_acquire", "stop_keys", "mouse_release"]
    );
}

#[test]
fn no_hooks_starts_nothing() {
    let r = rig(true);
    assert!(!r.host.start());
    r.host.mouse_acquire();
    assert_eq!(r.host.mouse_users(), 1, "the count still runs, as Python's");
    assert!(!r.host.mouse_running());
    r.host.mouse_release();
    assert!(r.fake.calls().is_empty(), "no port call at all");
}

#[test]
fn the_hook_callback_wakes_the_input_thread_which_drains_the_keys() {
    let r = rig(false);
    r.host.start();
    assert!(r.fake.press_key(key(30)));
    assert_eq!(r.wakes.load(Ordering::SeqCst), 1, "the callback woke it");
    let own = KeyEvent {
        is_own: true,
        ..key(31)
    };
    assert!(r.fake.press_key(own));
    let mut seen = Vec::new();
    let handed = r.host.drain_keys(|| true, |e| seen.push(e.scan_code));
    assert_eq!((handed, seen), (1, vec![30]), "own key skipped in a Run");
    assert!(r.fake.press_key(own));
    let mut seen = Vec::new();
    r.host.drain_keys(|| false, |e| seen.push(e.scan_code));
    assert_eq!(seen, [31]);
}

#[test]
fn a_mouse_event_wakes_converts_and_reaches_the_bus_with_no_run_gating() {
    let r = rig(false);
    r.host.mouse_acquire();
    assert!(r.fake.click(click(Some(MouseButton::Right), true)));
    assert!(r.fake.click(click(None, true)), "an unknown button");
    assert!(r.fake.click(click(Some(MouseButton::WheelUp), true)));
    assert_eq!(r.wakes.load(Ordering::SeqCst), 3);
    assert_eq!(r.host.drain_mouse(), 2, "the unknown button is dropped");
    let heard = lock(&r.heard.0);
    assert_eq!(heard.len(), 2);
    assert_eq!(heard[0].event_type, InputType::Mouse);
    assert_eq!(heard[0].identifier, InputId::Index(2));
    assert_eq!(
        heard[0].device_guid,
        gremlin_core::event::normalize_guid(UUID_KEYBOARD)
    );
    assert_eq!(heard[0].value, InputValue::Button(true));
    assert_eq!(heard[1].identifier, InputId::Index(10));
}

#[test]
fn after_the_last_release_mouse_events_are_not_queued() {
    let r = rig(false);
    r.host.mouse_acquire();
    r.host.mouse_release();
    assert!(!r.fake.click(click(Some(MouseButton::Left), true)));
    assert_eq!(r.host.drain_mouse(), 0);
}

#[test]
fn real_hooks_refuse_when_real_mode_is_off() {
    assert!(RealHooks::new().is_none(), "a test never makes a real hook");
    // The program's host falls back to no hooks and starts nothing.
    let host = HookHost::for_program(
        false,
        Arc::new(Heard::default()) as Arc<dyn MouseFeed>,
        Arc::new(|| {}),
    );
    assert!(!host.start());
    assert!(!host.keys_running());
}

fn recorder_hooks(
    r: &Rig,
) -> (
    ProgramRecorderHooks,
    Arc<crate::listener_host::HighlightHolds>,
) {
    use gremlin_core::clock::VirtualClock;
    use std::time::SystemTime;
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, std::time::Duration::from_secs(10));
    let holds = Arc::new(crate::listener_host::HighlightHolds::new(Arc::new(clock)));
    let hooks = ProgramRecorderHooks::over(
        Arc::clone(&r.host),
        Arc::clone(&holds) as Arc<dyn Highlight>,
    );
    (hooks, holds)
}

// Record Inputs with the mouse wanted: the recorder acquires the mouse hook and the last
// release stops it (`MouseHook().acquire()` / `release()`).
#[test]
fn the_recorder_acquires_the_mouse_hook_and_releases_it_when_it_stops() {
    let r = rig(false);
    let (hooks, _) = recorder_hooks(&r);
    hooks.mouse_hook(true);
    assert_eq!(r.fake.calls(), ["mouse_acquire"]);
    assert!(r.host.mouse_running());
    assert!(r.fake.click(click(Some(MouseButton::Left), true)));
    assert_eq!(r.host.drain_mouse(), 1, "the click reaches the bus");
    hooks.mouse_hook(false);
    assert_eq!(r.fake.calls(), ["mouse_acquire", "mouse_release"]);
    assert!(!r.host.mouse_running());
}

// The recorder and Search's Listen both want the mouse: it stays on until both let go.
#[test]
fn two_users_keep_the_mouse_hook_on_until_both_release() {
    let r = rig(false);
    let (hooks, _) = recorder_hooks(&r);
    hooks.mouse_hook(true);
    // The second user is the input listener's source, over the same host.
    let source = crate::listener_host::ProgramSource::new(
        crate::program_bus::ProgramBus::new(),
        Arc::new(NoHighlight),
        Arc::new(NoProgram),
    )
    .with_hooks(Arc::clone(&r.host));
    gremlin_ui::input_listener::relay::ListenerSource::mouse_hook_acquire(&source);
    assert_eq!(r.host.mouse_users(), 2);
    assert_eq!(r.fake.calls(), ["mouse_acquire"], "started once");
    hooks.mouse_hook(false);
    assert!(r.host.mouse_running(), "the listener still wants it");
    gremlin_ui::input_listener::relay::ListenerSource::mouse_hook_release(&source);
    assert!(!r.host.mouse_running());
    assert_eq!(r.fake.calls(), ["mouse_acquire", "mouse_release"]);
}

// S65: the recorder's hold pauses input highlighting and its release lets it return.
#[test]
fn the_recorders_highlight_hold_pauses_highlighting_and_releases_it() {
    let r = rig(false);
    let (hooks, holds) = recorder_hooks(&r);
    assert!(!holds.suspended());
    hooks.highlight(true, "record-1");
    assert!(holds.suspended());
    hooks.highlight(false, "record-1");
    assert!(!holds.suspended());
}

// Nothing is kept by a test: the program's own owners are not there, so asking for them
// does nothing and never reaches a real hook.
#[test]
fn a_test_never_has_the_programs_hook_host_so_no_real_hook_is_made() {
    set_program_hooks(rig(false).host);
    assert!(program_hooks().is_none());
    let hooks = ProgramRecorderHooks::program();
    hooks.mouse_hook(true);
    hooks.mouse_hook(false);
    hooks.highlight(true, "x");
    hooks.highlight(false, "x");
}

struct NoHighlight;

impl Highlight for NoHighlight {
    fn hold(&self, _: &str) {}
    fn release(&self, _: &str, _: Duration) {}
}

struct NoProgram;

impl crate::listener_host::Program for NoProgram {
    fn is_output_device(&self, _: &str) -> bool {
        false
    }
}

// RUST-LISTEN-MOUSE end to end: a mouse click the hook queues travels through the host's
// drain, the program bus and `ProgramSource` to a real input listener, as the old program's
// `_mouse_event_cb` feeds `InputListenerModel`: a button press or a wheel step is heard when
// the listener wants "mouse"; a listener that does not want it hears nothing and never takes
// the hook; an unknown button is dropped.
#[allow(clippy::type_complexity, reason = "the parts of one test rig")]
fn listener_over_the_bus(
    types: &[&str],
) -> (
    Arc<gremlin_ui::input_listener::relay::InputListener>,
    Arc<HookHost>,
    FakeHooks,
    Arc<Mutex<Vec<Vec<gremlin_ui::input_listener::Heard>>>>,
) {
    use gremlin_core::clock::VirtualClock;
    let bus = crate::program_bus::ProgramBus::new();
    let fake = FakeHooks::default();
    let host = HookHost::new(
        Box::new(fake.clone()),
        Arc::clone(&bus) as Arc<dyn MouseFeed>,
        false,
        Arc::new(|| {}),
    );
    let source =
        crate::listener_host::ProgramSource::new(bus, Arc::new(NoHighlight), Arc::new(NoProgram))
            .with_hooks(Arc::clone(&host));
    let done: Arc<Mutex<Vec<Vec<gremlin_ui::input_listener::Heard>>>> = Arc::default();
    let sink = Arc::clone(&done);
    let clock = VirtualClock::new(
        std::time::SystemTime::UNIX_EPOCH,
        std::time::Duration::from_secs(10),
    );
    let listener = gremlin_ui::input_listener::relay::InputListener::new(
        Arc::new(source),
        Arc::new(clock),
        Arc::new(move |inputs| lock(&sink).push(inputs)),
    );
    let names: Vec<String> = types.iter().map(|t| (*t).to_owned()).collect();
    listener.set_event_types(&names).expect("types");
    listener.set_multiple_inputs(false);
    (listener, host, fake, done)
}

#[test]
fn a_mouse_button_reaches_a_listener_that_wants_the_mouse() {
    let (listener, host, fake, done) = listener_over_the_bus(&["mouse"]);
    listener.set_enabled(true);
    assert_eq!(
        fake.calls(),
        ["mouse_acquire"],
        "the listener takes the hook"
    );
    assert!(fake.click(click(None, true)));
    assert!(fake.click(click(Some(MouseButton::Middle), true)));
    assert_eq!(host.drain_mouse(), 1, "the unknown button is dropped");
    let done = lock(&done).clone();
    assert_eq!(done.len(), 1, "one input ends a single-input listen");
    assert_eq!(done[0][0].event_type, "mouse");
    assert_eq!(done[0][0].identifier, vec![3]);
    assert!(
        !host.mouse_running(),
        "listening ended: the hook is given back"
    );
}

#[test]
fn a_mouse_wheel_step_reaches_a_listener_that_wants_the_mouse() {
    let (listener, host, fake, done) = listener_over_the_bus(&["mouse"]);
    listener.set_enabled(true);
    assert!(fake.click(click(Some(MouseButton::WheelUp), false)));
    assert_eq!(host.drain_mouse(), 1);
    let done = lock(&done).clone();
    assert_eq!(done.len(), 1, "a wheel step is a single input");
    assert_eq!(done[0][0].identifier, vec![MouseButton::WheelUp as i64]);
}

// Search's Listen listens to axis, button, hat and key only (the old program's `listen_start`): it never
// takes the mouse hook and a click is not heard.
#[test]
fn a_listener_that_does_not_want_the_mouse_never_hears_it_nor_takes_the_hook() {
    let (listener, host, fake, done) = listener_over_the_bus(&["axis", "button", "hat", "key"]);
    listener.set_enabled(true);
    assert!(fake.calls().is_empty(), "no mouse hook taken");
    assert!(!host.mouse_running());
    assert_eq!(host.drain_mouse(), 0);
    assert!(lock(&done).is_empty());
}

// Gripe 83: the hook hears a click on the prompt's Cancel button before the button does, so
// the press (and the release) must reach no listener while the pointer is on it. Fails on the
// old code, where the press is recorded as the chosen mouse button and ends the listening.
#[test]
fn a_press_and_release_on_cancel_are_not_recorded() {
    let (listener, host, fake, done) = listener_over_the_bus(&["mouse"]);
    listener.set_enabled(true);
    listener.set_pointer_on_cancel(true);
    assert!(fake.click(click(Some(MouseButton::Left), true)));
    assert!(fake.click(click(Some(MouseButton::Left), false)));
    assert_eq!(host.drain_mouse(), 2, "both events were queued by the hook");
    assert!(lock(&done).is_empty(), "the click on Cancel is no input");
    assert!(
        listener.enabled(),
        "still listening until Cancel's onClicked"
    );
    assert_eq!(listener.input_count(), 0);

    // The pointer leaves Cancel: clicks count again.
    listener.set_pointer_on_cancel(false);
    assert!(fake.click(click(Some(MouseButton::Right), true)));
    assert_eq!(host.drain_mouse(), 1);
    let done = lock(&done).clone();
    assert_eq!(done.len(), 1);
    assert_eq!(done[0][0].identifier, vec![2], "the right button");
}

#[test]
fn ending_the_listening_lets_the_mouse_go_again() {
    let (listener, host, fake, done) = listener_over_the_bus(&["mouse"]);
    listener.set_enabled(true);
    listener.set_pointer_on_cancel(true);
    listener.set_enabled(false);
    // A second listener hears the mouse: nothing was left held back.
    drop(listener);
    let (second, host2, fake2, done2) = listener_over_the_bus(&["mouse"]);
    second.set_enabled(true);
    assert!(fake2.click(click(Some(MouseButton::Left), true)));
    assert_eq!(host2.drain_mouse(), 1);
    assert_eq!(lock(&done2).len(), 1);
    let _ = (host, fake, done);
}
