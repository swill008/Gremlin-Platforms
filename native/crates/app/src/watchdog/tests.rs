// SPDX-License-Identifier: GPL-3.0-only

//! The watchdog's loop on a `VirtualClock` with a fake reporter and a fake input thread
//! (01 S112, S113; Python `test_watchdog.py`, `test_watchdog_input_thread.py`).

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
    fn last_beat(&self) -> Option<Duration> {
        Some(*lock(&self.beat))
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

impl Rig {
    /// The thread has reached its wait on the clock (a step before that would miss it).
    fn started(&self) {
        let ready = Event::new();
        for _ in 0..400 {
            if self.clock.sleeping() == 1 {
                return;
            }
            ready.wait_timeout(Duration::from_millis(5));
        }
        panic!("the watchdog thread never waited on the clock");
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
        "Recent events:\n12:00:00.000  Main window  shown\nLast known window state:\n  page: Devices\n  tray_says_trayed: False\n  visible: None"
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
