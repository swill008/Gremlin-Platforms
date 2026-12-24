// SPDX-License-Identifier: GPL-3.0-only

//! The watchdog's loop on a `VirtualClock` with a fake reporter and a fake input thread
//! (01 S112, S113).

use std::collections::BTreeMap;

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::PropertyType;
use serde_json::Map;

use super::*;

#[derive(Default)]
struct Fake {
    lines: Mutex<Vec<String>>,
    /// What the window thread's stack samples say so far (empty: none).
    samples: Mutex<String>,
}

impl Fake {
    fn lines(&self) -> Vec<String> {
        lock(&self.lines).clone()
    }
    fn add(&self, kind: &str, text: &str) {
        lock(&self.lines).push(format!("{kind}: {text}"));
    }
}

impl Reporter for Fake {
    fn warn(&self, text: &str) {
        self.add("warn", text);
    }
    fn note(&self, area: &str, text: &str) {
        self.add(&format!("note {area}"), text);
    }
    fn event(&self, text: &str) {
        self.add("event", text);
    }
    fn thread_stacks(&self) -> String {
        "Threads: fake".to_owned()
    }
    fn main_thread_blocks(&self) -> Vec<String> {
        vec![
            "WAIT CHAIN".to_owned(),
            String::new(),
            "NATIVE STACK".to_owned(),
        ]
    }
    fn freeze_samples_block(&self) -> String {
        lock(&self.samples).clone()
    }
    fn recent_block(&self) -> String {
        "RECENT".to_owned()
    }
}

struct FakeInput {
    clock: VirtualClock,
    running: Mutex<bool>,
    beat: Mutex<Duration>,
}

impl FakeInput {
    fn new(clock: &VirtualClock) -> Arc<Self> {
        Arc::new(Self {
            clock: clock.clone(),
            running: Mutex::new(true),
            beat: Mutex::new(clock.monotonic()),
        })
    }
    fn beat(&self) {
        *lock(&self.beat) = self.clock.monotonic();
    }
}

impl Heartbeat for FakeInput {
    fn is_running(&self) -> bool {
        *lock(&self.running)
    }
    fn silent_for(&self) -> Duration {
        self.clock.monotonic().saturating_sub(*lock(&self.beat))
    }
}

struct Rig {
    clock: VirtualClock,
    fake: Arc<Fake>,
    dog: Watchdog,
}

fn rig() -> Rig {
    let clock = VirtualClock::starting_now();
    let fake = Arc::new(Fake::default());
    let dog = Watchdog::new(Arc::new(clock.clone()), fake.clone());
    Rig { clock, fake, dog }
}

/// The watchdog thread is waiting on the clock (a step before that would miss it). Bounded
/// at 10 s of real time: a dump of every thread's stack can outlast the step's own wait.
fn waiting(clock: &VirtualClock) {
    let ready = Event::new();
    for _ in 0..2000 {
        if clock.sleeping() == 1 {
            return;
        }
        ready.wait_timeout(Duration::from_millis(5));
    }
    panic!("the watchdog thread never waited on the clock");
}

impl Rig {
    /// The thread has reached its wait on the clock (a step before that would miss it).
    fn started(&self) {
        waiting(&self.clock);
    }

    /// `seconds` one second at a time, beating the main loop each second when `alive`.
    fn run(&self, seconds: u32, alive: bool) {
        for _ in 0..seconds {
            if alive {
                self.dog.beat();
            }
            self.clock.step(Duration::from_secs(1));
        }
    }
}

#[test]
fn a_stalled_main_thread_is_logged_once_with_the_stacks_then_the_recovery() {
    let r = rig();
    r.dog.apply_wanted(true);
    r.started();
    r.run(10, true);
    assert_eq!(
        r.fake.lines(),
        Vec::<String>::new(),
        "a live loop writes nothing"
    );
    r.run(12, false);
    assert_eq!(
        r.fake.lines(),
        vec![
            "note Main window: stall began: no main-loop tick for 5 s".to_owned(),
            "event: Not responding for 5 s.".to_owned(),
            "warn: Not responding for 5 s. Where every thread is:\nThreads: fake\nWAIT CHAIN\nNATIVE STACK\nRECENT".to_owned(),
        ],
        "once per freeze, with Python's words"
    );
    r.dog.beat();
    r.run(2, true);
    let lines = r.fake.lines();
    assert_eq!(lines.len(), 6, "{lines:?}");
    assert_eq!(lines[3], "note Main window: stall ended after 13 s");
    assert_eq!(lines[4], "event: Responding again after 13 s");
    assert_eq!(lines[5], "warn: Responding again after 13 s");
    r.dog.apply_wanted(false);
}

#[test]
fn the_dump_at_five_seconds_carries_the_samples_taken_so_far() {
    // A program that never answers again must not lose where it was stuck.
    let r = rig();
    *lock(&r.fake.samples) = "SAMPLES".to_owned();
    r.dog.apply_wanted(true);
    r.started();
    r.run(12, false);
    let lines = r.fake.lines();
    assert_eq!(
        lines[2],
        "warn: Not responding for 5 s. Where every thread is:\nThreads: fake\nWAIT CHAIN\nNATIVE STACK\nSAMPLES\nRECENT"
    );
    r.dog.apply_wanted(false);
}

#[test]
fn the_option_off_writes_nothing_and_runs_no_thread() {
    let r = rig();
    r.dog.apply_wanted(false);
    assert!(!r.dog.running());
    r.run(30, false);
    assert_eq!(r.fake.lines(), Vec::<String>::new());
    assert_eq!(r.clock.sleeping(), 0);
}

#[test]
fn the_option_takes_effect_at_once_both_ways() {
    let r = rig();
    r.dog.apply_wanted(true);
    assert!(r.dog.running());
    r.started();
    r.dog.apply_wanted(false);
    assert!(!r.dog.running());
    r.run(12, false);
    assert_eq!(r.fake.lines(), Vec::<String>::new(), "stopped: no report");
    r.dog.apply_wanted(true);
    assert!(r.dog.running(), "started again");
    r.started();
    r.dog.apply_wanted(true);
    r.dog.apply_wanted(false);
    assert!(!r.dog.running());
}

#[test]
fn a_freeze_that_began_before_the_option_was_turned_on_is_counted_from_then() {
    let r = rig();
    r.clock.step(Duration::from_secs(60));
    r.dog.apply_wanted(true);
    r.started();
    r.run(3, false);
    assert_eq!(
        r.fake.lines(),
        Vec::<String>::new(),
        "5 s are counted from the start"
    );
    r.run(3, false);
    assert_eq!(r.fake.lines().len(), 3);
    r.dog.apply_wanted(false);
}

#[test]
fn a_silent_input_thread_gives_one_dump_and_one_recovery() {
    let r = rig();
    let input = FakeInput::new(&r.clock);
    r.dog.watch_input(input.clone());
    r.dog.apply_wanted(true);
    r.started();
    for _ in 0..8 {
        input.beat();
        r.run(1, true);
    }
    assert_eq!(r.fake.lines(), Vec::<String>::new());
    r.run(7, true);
    assert_eq!(
        r.fake.lines(),
        vec![
            "note Input thread: stall began: no heartbeat for 5 s".to_owned(),
            "event: Input thread not responding for 5 s.".to_owned(),
            "warn: Input thread not responding for 5 s. Where every thread is:\nThreads: fake\nRECENT"
                .to_owned(),
        ]
    );
    input.beat();
    r.run(2, true);
    let lines = r.fake.lines();
    assert_eq!(lines.len(), 6, "{lines:?}");
    assert_eq!(lines[3], "note Input thread: stall ended after 8 s");
    assert_eq!(lines[5], "warn: Input thread responding again after 8 s");
    r.dog.apply_wanted(false);
}

#[test]
fn nothing_is_written_for_an_input_thread_that_is_not_running() {
    let r = rig();
    let input = FakeInput::new(&r.clock);
    *lock(&input.running) = false;
    r.dog.watch_input(input);
    r.dog.apply_wanted(true);
    r.started();
    r.run(20, true);
    assert_eq!(r.fake.lines(), Vec::<String>::new());
    r.dog.apply_wanted(false);
}

/// 01 S113: with the option off there is no watchdog thread, so a silent input thread writes
/// nothing. Fails if the input thread is watched whatever the option says.
#[test]
fn a_silent_input_thread_writes_nothing_while_the_option_is_off() {
    let r = rig();
    let input = FakeInput::new(&r.clock);
    r.dog.watch_input(input);
    r.dog.apply_wanted(false);
    r.run(20, true);
    assert_eq!(r.fake.lines(), Vec::<String>::new());
    assert!(!r.dog.running());
    assert_eq!(r.clock.sleeping(), 0, "nothing waits on the clock");
}

/// The program's reporter over the test's tracer and window store; only the system.log
/// warnings are kept here instead of written.
struct Kept {
    program: ProgramReporter,
    warnings: Mutex<Vec<String>>,
}

impl Kept {
    fn warnings(&self) -> Vec<String> {
        lock(&self.warnings).clone()
    }
}

impl Reporter for Kept {
    fn warn(&self, text: &str) {
        lock(&self.warnings).push(text.to_owned());
    }
    fn note(&self, area: &str, text: &str) {
        self.program.note(area, text);
    }
    fn event(&self, text: &str) {
        self.program.event(text);
    }
    fn thread_stacks(&self) -> String {
        self.program.thread_stacks()
    }
    fn main_thread_blocks(&self) -> Vec<String> {
        self.program.main_thread_blocks()
    }
    fn recent_block(&self) -> String {
        self.program.recent_block()
    }
}

/// The real input thread on the test clock, held in a call (as a stuck binding holds it).
///
/// Its heartbeat is stamped on a clock of its own (`beats`, as the program's is real time,
/// `InputThread::with_heartbeat_clock`), stepped with the watchdog's clock but always before
/// the input thread's beats of that second. The loop beats again a moment after each call has
/// answered (`core::input_thread` `run_loop`), so a beat can land after the test has moved on.
/// On the watchdog's own clock such a beat could come just after a step and before the check
/// it wakes, and the stall's length would move by a second. On `beats` every beat between two
/// steps is stamped the same time.
struct HeldInput {
    clock: VirtualClock,
    beats: VirtualClock,
    input: InputThread<u32>,
}

impl HeldInput {
    fn on(clock: &VirtualClock) -> Self {
        let beats = VirtualClock::starting_now();
        let input =
            InputThread::with_heartbeat_clock(Arc::new(clock.clone()), Arc::new(beats.clone()));
        Self {
            clock: clock.clone(),
            beats,
            input,
        }
    }

    /// Everything queued has run and the loop has beaten after it, at the clock's time now
    /// (a call's result is set a moment before the loop's own beat, so twice).
    fn beat_now(&self) {
        for _ in 0..2 {
            assert!(self.input.wait_idle(WAIT), "the input thread answers");
        }
    }

    /// Holds the input thread in a call until the returned gate is set (bounded); it beats no
    /// more until then.
    fn hold(&self) -> Arc<Event> {
        self.beat_now();
        let (gate, stuck) = (Arc::new(Event::new()), Arc::new(Event::new()));
        let (g, s) = (Arc::clone(&gate), Arc::clone(&stuck));
        self.input
            .call(move || {
                s.set();
                g.wait_timeout(HOLD_LIMIT);
            })
            .unwrap();
        assert!(stuck.wait_timeout(WAIT), "the input thread took the hold");
        gate
    }

    /// `seconds` one second at a time, the window thread beating; each step ends with the
    /// watchdog back on its wait (a dump may take longer than the step waits for it). The
    /// heartbeat's clock moves first, so a live input thread's beats of this second, a late one
    /// of the second before among them, carry the time the watchdog checks at.
    fn run(&self, dog: &Watchdog, seconds: u32, input_alive: bool) {
        for _ in 0..seconds {
            self.beats.step(Duration::from_secs(1));
            if input_alive {
                self.beat_now();
            }
            dog.beat();
            self.clock.step(Duration::from_secs(1));
            waiting(&self.clock);
        }
    }

    /// One second as [`run`](Self::run) with a live input thread, plus a beat that lands
    /// after the watchdog's clock has moved and before the check that step wakes (the
    /// watchdog's clock moves in two parts, the beat between them).
    fn run_with_a_late_beat(&self, dog: &Watchdog) {
        self.beats.step(Duration::from_secs(1));
        self.beat_now();
        dog.beat();
        self.clock.step(Duration::from_millis(999));
        self.beat_now();
        self.clock.step(Duration::from_millis(1));
        waiting(&self.clock);
    }
}

const WAIT: Duration = Duration::from_secs(10);
/// The longest a hold keeps the input thread (never reached: each test lets go).
const HOLD_LIMIT: Duration = Duration::from_secs(60);

/// 01 S113, the input thread's part, on the program's input thread and the program's reporter
/// (over the test's tracer and window store): a real input thread held in a call for 7 s gives
/// one "Input thread not responding for 5 s." dump with every thread's stack (the input
/// thread's among them), then the recent events (the stall's own Window event in them) and the
/// last known window state; once it is let go, one "Input thread responding again after 8 s":
/// the watchdog's rule (watchdog.rs `check_input`) is the time from the last beat before the
/// stall to the latest beat it reads, and the first check after the let-go (one second after
/// the seventh held check) reads that second's beats.
/// Both enter the Window events (area "Input thread"); trace.log has them only while Timing is
/// on. A second stall gives a second dump. A stopped input thread writes nothing. Fails if the
/// real input thread's heartbeat goes on while it is stuck (no dump), if a stall is reported
/// more than once, or if the dump lacks the stacks, the recent events or the window state.
#[test]
fn the_real_input_thread_held_in_a_call_gives_one_dump_per_stall_with_the_stacks_and_the_recent_events(
) {
    let clock = VirtualClock::starting_now();
    let tracer = trace::Tracer::new(Arc::new(clock.clone()), None);
    let windows: &'static window_state::WindowState = Box::leak(Box::new(
        window_state::WindowState::new(tracer.clone(), Arc::new(|| "12:34:56".to_owned())),
    ));
    windows.remember(vec![("page", RememberValue::Text("Devices".to_owned()))]);
    let kept = Arc::new(Kept {
        program: ProgramReporter::over(Arc::new(clock.clone()), tracer.clone(), windows),
        warnings: Mutex::default(),
    });
    let dog = Watchdog::new(Arc::new(clock.clone()), kept.clone());
    let held = HeldInput::on(&clock);
    held.input.start().unwrap();
    dog.watch_input(Arc::new(held.input.clone()));
    dog.apply_wanted(true);
    waiting(&clock);
    tracer.set_enabled(true);
    let trace_events = |tracer: &trace::Tracer| -> Vec<String> {
        tracer
            .lines()
            .into_iter()
            .map(|line| line.detail)
            .filter(|detail| detail.starts_with("Input thread"))
            .collect()
    };
    let window_events = |tracer: &trace::Tracer| -> Vec<String> {
        tracer
            .recent_lines()
            .into_iter()
            .filter_map(|line| {
                line.split_once("  Input thread  ")
                    .map(|(_, t)| t.to_owned())
            })
            .collect()
    };

    held.run(&dog, 8, true);
    assert_eq!(kept.warnings(), Vec::<String>::new(), "a live input thread");

    // The first stall, Timing off.
    let gate = held.hold();
    held.run(&dog, 7, false);
    let warnings = kept.warnings();
    assert_eq!(warnings.len(), 1, "once per stall: {warnings:?}");
    let dump = &warnings[0];
    assert!(
        dump.starts_with("Input thread not responding for 5 s. Where every thread is:\nThreads: "),
        "{dump}"
    );
    assert!(
        dump.contains(" (Gremlin-Platforms: input thread):\n"),
        "the stuck input thread's stack is in it: {dump}"
    );
    let recent = dump
        .find("\nRecent events:\n")
        .expect("the recent events follow");
    assert!(
        dump[recent..].contains("  Input thread  stall began: no heartbeat for 5 s\n"),
        "{dump}"
    );
    assert!(
        dump.contains("\nLast known window state:\n  page: Devices"),
        "{dump}"
    );
    gate.set();
    held.run(&dog, 1, true);
    assert_eq!(
        kept.warnings()[1..],
        ["Input thread responding again after 8 s".to_owned()]
    );
    assert_eq!(
        window_events(&tracer),
        [
            "stall began: no heartbeat for 5 s".to_owned(),
            "stall ended after 8 s".to_owned()
        ]
    );
    assert_eq!(trace_events(&tracer), Vec::<String>::new(), "Timing is off");

    // A second stall, Timing on.
    tracer.set_timing(true);
    held.run(&dog, 2, true);
    let gate = held.hold();
    held.run(&dog, 6, false);
    let warnings = kept.warnings();
    assert_eq!(
        warnings.len(),
        3,
        "the second stall's own dump: {warnings:?}"
    );
    assert!(
        warnings[2].starts_with("Input thread not responding for 5 s. Where every thread is:\n"),
        "{}",
        warnings[2]
    );
    gate.set();
    held.run(&dog, 1, true);
    assert_eq!(
        kept.warnings()[3..],
        ["Input thread responding again after 7 s".to_owned()]
    );
    assert_eq!(
        trace_events(&tracer),
        [
            "Input thread not responding for 5 s.".to_owned(),
            "Input thread responding again after 7 s".to_owned()
        ],
        "trace.log while Timing is on"
    );

    // A stopped input thread is not watched.
    assert!(held.input.stop(WAIT).unwrap());
    held.run(&dog, 20, false);
    assert_eq!(
        kept.warnings().len(),
        4,
        "nothing for a stopped input thread"
    );
    dog.apply_wanted(false);
}

/// 01 S113: how long an input-thread stall is said to have lasted does not hang on when the
/// loop's last beat lands. Two stalls of the real input thread, both held 7 s; the second ends
/// with a beat forced in after the watchdog's clock moved and before its check (the beat the
/// loop gives a moment after a call answers can land there). Both say "responding again after
/// 8 s". Fails when the beats are stamped on the watchdog's own clock: the late beat makes the
/// second "after 8 s" and the first "after 7 s".
#[test]
fn a_late_input_beat_does_not_change_how_long_the_stall_is_said_to_last() {
    let clock = VirtualClock::starting_now();
    let tracer = trace::Tracer::new(Arc::new(clock.clone()), None);
    let windows: &'static window_state::WindowState = Box::leak(Box::new(
        window_state::WindowState::new(tracer.clone(), Arc::new(|| "12:34:56".to_owned())),
    ));
    let kept = Arc::new(Kept {
        program: ProgramReporter::over(Arc::new(clock.clone()), tracer.clone(), windows),
        warnings: Mutex::default(),
    });
    let dog = Watchdog::new(Arc::new(clock.clone()), kept.clone());
    let held = HeldInput::on(&clock);
    held.input.start().unwrap();
    dog.watch_input(Arc::new(held.input.clone()));
    dog.apply_wanted(true);
    waiting(&clock);
    let ended = |kept: &Kept| -> Vec<String> {
        kept.warnings()
            .into_iter()
            .filter(|w| w.starts_with("Input thread responding again"))
            .collect()
    };

    held.run(&dog, 2, true);
    let gate = held.hold();
    held.run(&dog, 7, false);
    gate.set();
    held.run(&dog, 1, true);

    held.run(&dog, 2, true);
    let gate = held.hold();
    held.run(&dog, 7, false);
    gate.set();
    held.run_with_a_late_beat(&dog);

    assert_eq!(
        ended(&kept),
        [
            "Input thread responding again after 8 s".to_owned(),
            "Input thread responding again after 8 s".to_owned()
        ]
    );
    assert!(held.input.stop(WAIT).unwrap());
    dog.apply_wanted(false);
}

#[test]
fn the_seconds_are_rounded_like_python_half_to_even() {
    assert_eq!(secs(Duration::from_millis(5500)), "6");
    assert_eq!(secs(Duration::from_millis(6500)), "6");
    assert_eq!(secs(Duration::from_millis(4400)), "4");
}

#[test]
fn the_recent_block_has_the_events_and_the_last_known_state() {
    let mut known = BTreeMap::new();
    known.insert("page".to_owned(), RememberValue::Text("Devices".to_owned()));
    known.insert(
        "tray_says_trayed".to_owned(),
        RememberValue::Bool(Some(false)),
    );
    known.insert("visible".to_owned(), RememberValue::Bool(None));
    let state = known_text(&known);
    assert_eq!(
        recent_text(&["12:00:00.000  Main window  shown".to_owned()], &state),
        "Recent events:\n12:00:00.000  Main window  shown\nLast known window state:\n  page: Devices\n  tray_says_trayed: False\n  visible: unknown"
    );
    assert_eq!(
        recent_text(&[], ""),
        "Recent events:\n(none)\nLast known window state:\n"
    );
}

#[test]
fn the_option_is_off_by_default_and_read_from_the_settings() {
    let dir = std::env::temp_dir().join(format!("gremlin-watchdog-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    );
    assert!(!wanted(&config), "not registered: off");
    let (s, g, n) = OPTION;
    config
        .register(
            s,
            g,
            n,
            PropertyType::Bool,
            Setting::Bool(false),
            "",
            Map::new(),
            true,
        )
        .unwrap();
    assert!(!wanted(&config));
    config.set(s, g, n, Setting::Bool(true)).unwrap();
    assert!(wanted(&config));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The window thread, run inline: every posted job runs at once and is counted.
struct InlineMain {
    posted: Mutex<u32>,
    beats: Event,
}

impl MainThread for InlineMain {
    fn is_main(&self) -> bool {
        true
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        *lock(&self.posted) += 1;
        job();
        self.beats.set();
    }
}

/// WATCHDOG-WIRE: the program's wiring beats from the timer through the window thread, applies
/// the option on a settings change, and stops everything at quit.
#[test]
fn wired_the_timer_beats_the_window_a_setting_starts_the_thread_and_stop_ends_both() {
    let dir = std::env::temp_dir().join(format!("gremlin-watchdog-wire-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clock = Arc::new(VirtualClock::starting_now());
    let config = Arc::new(Config::open(dir.join("configuration.json"), clock.clone()));
    let (s, g, n) = OPTION;
    config
        .register(
            s,
            g,
            n,
            PropertyType::Bool,
            Setting::Bool(false),
            "",
            Map::new(),
            true,
        )
        .unwrap();
    let main = Arc::new(InlineMain {
        posted: Mutex::new(0),
        beats: Event::new(),
    });
    let input = FakeInput::new(&clock);
    let wired = wire(clock.clone(), &config, main.clone(), input, "test").unwrap();
    assert!(
        main.beats.wait_timeout(Duration::from_secs(5)),
        "a beat came"
    );
    assert!(!wired.watchdog.running(), "the option is off");
    main.beats.clear();
    config.set(s, g, n, Setting::Bool(true)).unwrap();
    assert!(main.beats.wait_timeout(Duration::from_secs(5)));
    assert!(wired.watchdog.running(), "the setting started the thread");
    wired.stop();
    assert!(!wired.watchdog.running(), "quit stopped it");
    let posted = *lock(&main.posted);
    config.set(s, g, n, Setting::Bool(false)).unwrap();
    assert_eq!(*lock(&main.posted), posted, "nothing posts after the stop");
    let _ = std::fs::remove_dir_all(&dir);
}
