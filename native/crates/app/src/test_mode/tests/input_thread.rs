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

/// The button indexes the input module feed hears, and whether each came on the input thread.
fn hear_module_feed(engine: &Engine) -> Arc<Mutex<Vec<(u32, bool)>>> {
    let heard: Arc<Mutex<Vec<(u32, bool)>>> = Arc::default();
    let (sink, input) = (Arc::clone(&heard), engine.input.clone());
    engine.follow_module_events(Arc::new(move |event: &Event| {
        if let InputId::Index(index) = &event.identifier {
            lock(&sink).push((*index, input.is_input_thread()));
        }
    }));
    heard
}

/// 06 S100: the joystick claim check runs on the input thread. The input module feed hears
/// only what the check passed, right after it, so while the input thread is held a claimed
/// press (button 1) and an unclaimed one (button 250, outside the Test Stick's claims) reach
/// the pump but neither is checked; let go, button 1 alone is heard, on the input thread.
/// Fails on the old code: the check and the feed ran on the pump thread, so button 1 was
/// heard while the input thread was still held, off the input thread.
#[test]
fn the_joystick_claim_check_runs_on_the_input_thread() {
    let w = Frozen::new("joy-gate", AVJOY);
    let heard = hear_module_feed(&w.engine);
    let gate = w.hold();
    w.send(INPUT_BUTTON, 1, 1);
    w.send(INPUT_BUTTON, 250, 1);
    assert!(
        lock(&heard).is_empty(),
        "held: the pump has handed both on, the claim check has not run"
    );
    w.let_go(&gate);
    assert_eq!(
        *lock(&heard),
        [(1_u32, true)],
        "checked on the input thread"
    );
    w.send(INPUT_BUTTON, 1, 0);
    assert!(w.engine.input.wait_idle(WAIT));
}

/// 06 S100: `input.simulate` takes its turn behind what the driver queued first. With the
/// driver queue held (the pump can't take from it), the driver's press of button 1 is queued,
/// then button 2 is simulated from another thread; once the queue is let go the module feed
/// hears button 1, then button 2, both on the input thread. Fails on the old code: the
/// simulated press ran its claim check and the feed on the control API's thread at once,
/// ahead of the driver's press still in the queue (heard 2, then 1).
#[test]
#[allow(clippy::disallowed_methods, reason = "a test waits in real time")]
fn input_simulate_goes_through_the_driver_queue_in_arrival_order() {
    let w = Frozen::new("simulate-order", AVJOY);
    let heard = hear_module_feed(&w.engine);
    let fakes = w.engine.fakes.as_ref().expect("test mode");
    let base = w.engine.pump_requested.load(Ordering::SeqCst);
    let held = lock(&w.engine.receiver);
    fakes.source.deliver(stick_guid(), INPUT_BUTTON, 1, 1);
    let engine = Arc::clone(&w.engine);
    let simulated = std::thread::spawn(move || {
        let mut args = Map::new();
        args.insert("device".into(), json!(guid_text(&stick_guid())));
        args.insert("kind".into(), json!("button"));
        args.insert("id".into(), json!(2));
        args.insert("value".into(), json!(true));
        engine.live_simulate(&args)
    });
    // Until the simulated press is queued (or, on the old code, already heard).
    let mut waited = Duration::ZERO;
    while w.engine.pump_requested.load(Ordering::SeqCst) == base
        && lock(&heard).is_empty()
        && waited < WAIT
    {
        std::thread::sleep(Duration::from_millis(5));
        waited += Duration::from_millis(5);
    }
    drop(held);
    let answer = simulated
        .join()
        .expect("the simulate thread")
        .expect("input.simulate answers");
    assert_eq!(answer["handled"], json!(true));
    assert!(w.engine.input.wait_idle(WAIT));
    assert_eq!(
        *lock(&heard),
        [(1_u32, true), (2, true)],
        "the driver's press first, then the simulated one"
    );
    w.deliver(1, false);
    w.deliver(2, false);
}

/// The vJoy profile with its stick button 2 binding (vJoy button 6, inverted: a release
/// presses it) moved to stick button 250, which the Test Stick's module does not claim.
fn avjoy_with_unclaimed_button() -> String {
    let (at, _) = AVJOY
        .match_indices("<input-type>button</input-type>")
        .nth(1)
        .expect("the second button input");
    let (head, tail) = AVJOY.split_at(at);
    let tail = tail.replacen("<input-id>2</input-id>", "<input-id>250</input-id>", 1);
    format!("{head}{tail}")
}

/// 06 S100 (question 18 a, 2026-12-21): an unplugged stick's releases pass its input module's
/// claim check like any stick input. Held when the stick goes: button 1 (claimed, vJoy button
/// 5) and button 250 (not claimed: its press never reached the profile). The unplug lets go of
/// button 1 (vJoy 5 released) and drops button 250's release, so its binding's release action
/// (vJoy 6, inverted) never runs. Fails on the old code: the releases skipped the check, so
/// button 250's release ran its binding and pressed vJoy button 6.
#[test]
fn an_unplugged_sticks_releases_pass_the_claim_check() {
    let profile = avjoy_with_unclaimed_button();
    let w = Frozen::new("unplug-gate", &profile);
    w.deliver(1, true);
    w.deliver(250, true);
    assert_eq!(w.buttons(), json!([5]), "button 250's press was dropped");
    let before = w.changes().len();
    w.engine.let_go(&guid_text(&stick_guid()));
    assert!(w.engine.input.wait_idle(WAIT));
    assert_eq!(
        w.changes()[before..].to_vec(),
        [json!({"kind": "button", "id": 5, "value": false})],
        "only the claimed button's release reached the profile"
    );
    assert_eq!(w.buttons(), json!([]));
}
