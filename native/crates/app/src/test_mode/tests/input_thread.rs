// SPDX-License-Identifier: GPL-3.0-only

//! 06 S100 on the real path: the engine on the fakes, its input thread, and a window thread
//! that never runs (its queue is never run here, as a frozen window). Input reaches the profile
//! on the input thread: the event handler's dispatch, the actions of every binding, Logical
//! Device re-entry, release actions and the Run timers run there, and events are handled in
//! the order they arrive. Each part is shown by holding the input thread in a call: while it
//! is held nothing reaches vJoy; once it is let go everything has, the window never having
//! run. Every wait is bounded.

use super::*;
use gremlin_core::run_scope::AtStop;

const AVJOY: &str = include_str!("../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
const LOGICAL_PROFILE: &str =
    include_str!("../../../../../../test/behaviour/profiles/amore_map_to_logical_device.xml");
const TEMPO: &str = include_str!("../../../../../../test/behaviour/profiles/tempo.xml");
const MACRO: &str = include_str!("../../../../../../test/behaviour/profiles/macro.xml");
const WAIT: Duration = Duration::from_secs(10);
/// The longest a hold keeps the input thread (never reached: each test lets go).
const HOLD_LIMIT: Duration = Duration::from_secs(60);

/// An engine with a Run going and a window that never runs.
struct Frozen {
    engine: Arc<Engine>,
    dir: PathBuf,
    /// Set if the window thread ever ran (its queue is never run here).
    window_ran: Arc<AtomicBool>,
}

impl Frozen {
    fn new(tag: &str, profile: &str) -> Self {
        let (engine, dir) = behaviour_engine(&format!("s100-{tag}"), profile);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let window_ran = Arc::new(AtomicBool::new(false));
        let ran = Arc::clone(&window_ran);
        engine
            .main_thread()
            .post(Box::new(move || ran.store(true, Ordering::SeqCst)));
        Self {
            engine,
            dir,
            window_ran,
        }
    }

    /// Holds the input thread in a call until the returned gate is set (bounded).
    fn hold(&self) -> Arc<Signal> {
        let (gate, stuck) = (Arc::new(Signal::new()), Arc::new(Signal::new()));
        let (g, s) = (Arc::clone(&gate), Arc::clone(&stuck));
        self.engine
            .input
            .call(move || {
                s.set();
                g.wait_timeout(HOLD_LIMIT);
            })
            .unwrap();
        assert!(stuck.wait_timeout(WAIT), "the input thread took the hold");
        gate
    }

    /// Lets the input thread go and waits until it has run everything queued.
    fn let_go(&self, gate: &Signal) {
        gate.set();
        assert!(
            self.engine.input.wait_idle(WAIT),
            "the input thread answers"
        );
    }

    /// A stick input as the driver sends it, handed on by the pump without waiting for the
    /// input thread (`Engine::deliver` waits for it).
    fn send(&self, input_type: u8, index: u8, raw: i32) {
        let fakes = self.engine.fakes.as_ref().expect("test mode");
        fakes.source.deliver(stick_guid(), input_type, index, raw);
        let count = self.engine.pump_requested.fetch_add(1, Ordering::SeqCst) + 1;
        self.engine.wake_pump();
        assert!(self.engine.wait_pump(count, WAIT), "the pump handed it on");
    }

    /// A stick input, waiting until the input thread has handled it.
    fn deliver(&self, index: u8, pressed: bool) {
        assert!(self
            .engine
            .deliver(stick_guid(), INPUT_BUTTON, index, i32::from(pressed)));
    }

    /// vJoy 1's pressed buttons.
    fn buttons(&self) -> Value {
        self.engine.vjoy_out.read()["1"]["buttons"].clone()
    }

    fn pressed(&self, button: u64) -> bool {
        self.buttons()
            .as_array()
            .is_some_and(|all| all.contains(&json!(button)))
    }

    /// Every write vJoy 1 got, in order.
    fn changes(&self) -> Vec<Value> {
        self.engine.vjoy_out.read()["1"]["changes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    /// Steps the test clock (each due timer waits, bounded, for the input thread).
    fn step(&self, ms: u64) {
        self.engine
            .test_fakes()
            .clock
            .step(Duration::from_millis(ms));
    }
}

impl Drop for Frozen {
    fn drop(&mut self) {
        let window_ran = self.window_ran.load(Ordering::SeqCst);
        let _ = self.engine.on_input(Engine::stop_here, RUN_WAIT);
        self.engine.shutdown();
        let _ = fs::remove_dir_all(&self.dir);
        // Checked here so that every test says it; not while unwinding from a failure.
        if !std::thread::panicking() {
            assert!(!window_ran, "the window thread never ran");
        }
    }
}

/// 06 S100: the binding's actions and its release run on the input thread, in the order the
/// events arrived, with the window frozen. Held: an axis move, a press, a move, the release
/// and a move reach vJoy not at all; let go: all five, in that order. Fails if the dispatch
/// or the actions run anywhere but the input thread (vJoy changes while it is held), if they
/// wait for the window (nothing reaches vJoy), or if events are handled out of order.
#[test]
fn a_binding_and_its_release_run_on_the_input_thread_in_arrival_order_with_the_window_frozen() {
    let w = Frozen::new("order", AVJOY);
    let before = w.changes().len();
    let gate = w.hold();
    let axis = gremlin_drivers::fakes::stick_axis_raw;
    w.send(INPUT_AXIS, 1, axis(-0.5));
    w.send(INPUT_BUTTON, 1, 1);
    w.send(INPUT_AXIS, 1, axis(0.0));
    w.send(INPUT_BUTTON, 1, 0);
    w.send(INPUT_AXIS, 1, axis(0.5));
    assert_eq!(
        w.changes().len(),
        before,
        "nothing reaches vJoy while the input thread is held"
    );
    w.let_go(&gate);
    let changes = w.changes()[before..].to_vec();
    let kinds: Vec<&str> = changes
        .iter()
        .map(|c| c["kind"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        kinds,
        ["axis", "button", "axis", "button", "axis"],
        "{changes:?}"
    );
    assert_eq!(
        changes[1],
        json!({"kind": "button", "id": 5, "value": true})
    );
    assert_eq!(
        changes[3],
        json!({"kind": "button", "id": 5, "value": false}),
        "the release action"
    );
    let axes: Vec<f64> = [0, 2, 4]
        .iter()
        .map(|&i| changes[i]["value"].as_f64().unwrap_or(f64::NAN))
        .collect();
    assert!(
        axes[0] < axes[1] && axes[1] < axes[2],
        "the moves in the order they came: {axes:?}"
    );
    assert_eq!(changes[0]["id"], changes[4]["id"], "one axis: {changes:?}");
}

/// 06 S100: Logical Device re-entry runs on the input thread. Stick button 1 drives the
/// Logical Device's button 1, whose own binding presses vJoy button 1. Held: nothing; let go:
/// the re-entered binding has run by the time the input thread is idle, the window frozen; the
/// release goes the same way. Fails if the re-entry is handed to another thread (the window's,
/// which never runs, or one that has not run when the input thread is idle).
#[test]
fn logical_device_re_entry_runs_on_the_input_thread() {
    let w = Frozen::new("logical", LOGICAL_PROFILE);
    assert!(!w.pressed(1));
    let gate = w.hold();
    w.send(INPUT_BUTTON, 1, 1);
    assert!(!w.pressed(1), "held: the press has not reached the profile");
    w.let_go(&gate);
    assert!(w.pressed(1), "through the Logical Device: {}", w.buttons());
    let gate = w.hold();
    w.send(INPUT_BUTTON, 1, 0);
    assert!(
        w.pressed(1),
        "held: the release has not reached the profile"
    );
    w.let_go(&gate);
    assert!(!w.pressed(1), "released through the Logical Device");
}

/// 06 S100: every Run timer runs on the input thread. A timer made on the Run's own scope
/// (the one Tempo, Double Tap, Smart Toggle, a pulse's release and the vJoy keep-alive are
/// made on) runs its function on the input thread. Tempo's long press and a pulse's release
/// (Tempo on release: vJoy 1 pressed, then released 50 ms later) fall due while the input
/// thread is held and change nothing until it is let go; the window stays frozen. Fails if the
/// Run's timers are hosted anywhere but the input thread (the function runs elsewhere, or vJoy
/// changes while the input thread is held).
#[test]
fn run_timers_fire_on_the_input_thread_and_wait_for_it() {
    let w = Frozen::new("timers", TEMPO);
    let scope = lock(&w.engine.wiring)
        .as_ref()
        .expect("a Run is going")
        .run_scope()
        .clone();
    let on_input: Arc<Mutex<Option<bool>>> = Arc::default();
    let (seen, input) = (Arc::clone(&on_input), w.engine.input.clone());
    scope.timer(
        "S100 probe",
        Duration::from_millis(10),
        AtStop::Cancel,
        move |_| {
            *lock(&seen) = Some(input.is_input_thread());
        },
    );
    w.step(20);
    assert!(w.engine.input.wait_idle(WAIT));
    assert_eq!(
        *lock(&on_input),
        Some(true),
        "the Run timer ran on the input thread"
    );

    // Tempo on press (stick button 2): short vJoy 1 now, long vJoy 2 at 0.2 s.
    w.deliver(2, true);
    assert_eq!(w.buttons(), json!([1]));
    let gate = w.hold();
    w.step(300);
    assert_eq!(
        w.buttons(),
        json!([1]),
        "the long press waits for the input thread"
    );
    w.let_go(&gate);
    assert_eq!(w.buttons(), json!([1, 2]), "the long press, once let go");
    w.deliver(2, false);
    assert_eq!(w.buttons(), json!([]));

    // Tempo on release (stick button 1): a short tap pulses vJoy 1.
    w.deliver(1, true);
    w.deliver(1, false);
    assert_eq!(w.buttons(), json!([1]), "the pulse's press");
    let gate = w.hold();
    w.step(100);
    assert_eq!(
        w.buttons(),
        json!([1]),
        "the pulse's release waits for the input thread"
    );
    w.let_go(&gate);
    assert_eq!(w.buttons(), json!([]), "the pulse's release, once let go");
}

/// 06 S100: a macro plays with the window frozen. Stick button 1's macro (macro.xml "simple":
/// hats, then vJoy button 3 pressed, then axes) plays to its end while the window thread never
/// runs. Fails if a macro step waits for the window.
#[test]
fn a_macro_plays_with_the_window_frozen() {
    let w = Frozen::new("macro", MACRO);
    w.deliver(1, true);
    // The macro's thread waits on the test clock between its steps.
    let mut played = false;
    for _ in 0..200 {
        w.step(50);
        if w.pressed(3) {
            played = true;
            break;
        }
        w.engine.pump_done_signal.clear();
        w.engine.wake_pump();
        w.engine
            .pump_done_signal
            .wait_timeout(Duration::from_millis(10));
    }
    assert!(played, "the macro pressed vJoy button 3: {}", w.buttons());
    w.deliver(1, false);
}
