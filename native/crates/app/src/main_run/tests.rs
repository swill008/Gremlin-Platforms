// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-RUN: the main window's Run over the engine (fakes only: the fake drivers, a fake
//! `Backend`, the real `ProfileHost`; real mode stays refusing). The engine runs on its input
//! thread, what it says comes back on the main thread (the test thread pumps `MainJobs`), and
//! every wait is bounded.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::event::HatDirection;

use super::*;

const WAIT: Duration = Duration::from_secs(10);

/// What the main window's `Backend` was told, in order, and what it asked of `should_process`
/// for each hardware event it highlighted.
#[derive(Default)]
pub(crate) struct FakeWindow {
    pub calls: Mutex<Vec<String>>,
    pub highlighted: Mutex<Vec<(String, bool)>>,
    run: OnceLock<std::sync::Weak<MainRun>>,
}

impl BackendCalls for FakeWindow {
    fn call(&self, name: &str, args: &Value) {
        lock(&self.calls).push(format!("{name} {args}"));
    }

    fn joystick(&self, event: &Event) {
        let id = match event.identifier {
            InputId::Index(i) => i,
            InputId::Key { scan_code, .. } => scan_code,
        };
        // The Backend asks the Run's `should_process` about the event it is highlighting.
        let asked = HighlightEvent {
            device_guid: event.device_guid.clone(),
            event_type: event.event_type,
            identifier: gremlin_core::references::IdKey::Num(i64::from(id)),
            synthetic: event.synthetic,
            value: event.value,
        };
        let verdict = self
            .run
            .get()
            .and_then(std::sync::Weak::upgrade)
            .is_some_and(|run| run.should_process(&asked));
        lock(&self.highlighted).push((format!("{} {id}", event.event_type.name()), verdict));
    }
}

pub(crate) struct World {
    pub engine: Arc<Engine>,
    pub dir: PathBuf,
    pub host: crate::profile_host::tests::World,
    pub window: Arc<FakeWindow>,
    pub waits: Arc<RunWaits>,
    pub holds: Arc<HighlightHolds>,
    pub run: Arc<MainRun>,
    pub clock: VirtualClock,
    pub significance: Arc<Significance>,
    pub notices: Arc<dyn NoticeHub>,
    pub shown: Arc<Mutex<Vec<(String, String)>>>,
    /// How often the Run's change watch was called.
    pub run_changes: Arc<std::sync::atomic::AtomicUsize>,
}

impl World {
    pub(crate) fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("gremlin-app-mainrun-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let engine = Engine::with(&dir, Arc::new(MainJobs::default()), None).unwrap();
        let host = crate::profile_host::tests::world(&format!("mainrun-{tag}"), 0);
        let window = Arc::new(FakeWindow::default());
        let waits = Arc::new(RunWaits::default());
        let clock = VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
            Duration::ZERO,
        );
        let holds = Arc::new(HighlightHolds::new(Arc::new(clock.clone())));
        let notices: Arc<dyn NoticeHub> = Arc::new(gremlin_core::notices::hub::Hub::new(
            engine.main_thread() as Arc<dyn gremlin_core::notices::MainThread>,
        ));
        let shown: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let sink = Arc::clone(&shown);
        let _ = notices.subscribe(
            gremlin_core::notices::Topic::ShowError,
            gremlin_core::notices::Delivery::Auto,
            Arc::new(move |notice| {
                if let gremlin_core::notices::Notice::ShowError { message, details } = notice {
                    lock(&sink).push((message.clone(), details.clone()));
                }
            }),
        );
        let significance: Arc<Significance> = Arc::default();
        let run_changes: Arc<std::sync::atomic::AtomicUsize> = Arc::default();
        let counted = Arc::clone(&run_changes);
        let run = MainRun::new(MainRunParts {
            engine: Some(Arc::clone(&engine)),
            profile: Arc::clone(&host.host),
            holds: Arc::clone(&holds),
            window: Arc::clone(&window) as _,
            waits: Arc::clone(&waits),
            clock: Arc::new(clock.clone()),
            significance: Arc::clone(&significance),
            notices: Arc::clone(&notices),
            modes: crate::mode_manager::tests::manager("main-run"),
            run_watch: Arc::new(move || {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }),
            shown_name: Arc::new(|_, name| name.to_owned()),
        });
        window.run.set(Arc::downgrade(&run)).unwrap();
        Self {
            engine,
            dir,
            host,
            window,
            waits,
            holds,
            run,
            clock,
            significance,
            notices,
            shown,
            run_changes,
        }
    }

    /// Everything queued has run on the input thread, then the main thread's jobs; what the
    /// window was told since.
    pub(crate) fn heard(&self) -> Vec<String> {
        assert!(self.engine.wait_input(WAIT), "the input thread is stuck");
        self.engine.main_thread().run_pending();
        std::mem::take(&mut *lock(&self.window.calls))
    }

    /// What `Backend.activate_gremlin(True)` sends: a copy of the window's open profile and the
    /// toolbar's mode.
    pub(crate) fn start(&self, mode: &str) -> Result<(), MainError> {
        let snapshot = self.host.host.snapshot_text().unwrap();
        self.run.input_call(&InputCommand::Start {
            snapshot,
            mode: mode.to_owned(),
        })
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.engine.shutdown();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Run: the Run starts in the toolbar's mode on the window's copy of its open profile (an unsaved
/// mode is in it), the Backend is told (`on_run_started`, which is where `activityChanged` and
/// `runStartHandled` come from) on the main thread and the waiters are answered; Stop likewise.
#[test]
fn start_and_stop_tell_the_backend_and_run_the_windows_unsaved_profile() {
    let w = World::new("start");
    w.host.host.open_new();
    w.host
        .host
        .with_open(|model| model.add_mode("Extra"))
        .unwrap();
    assert!(w.host.host.has_unsaved_changes());
    assert!(!w.run.is_running());
    let mark = w.waits.mark();
    w.start("Extra").unwrap();
    assert_eq!(
        w.heard(),
        [
            r#"on_mode_changed ["Extra"]"#,
            r#"on_run_started [true,""]"#
        ]
    );
    assert_eq!(
        w.waits.wait_started(mark, WAIT),
        Some((true, String::new())),
        "runStartHandled"
    );
    assert!(w.run.is_running());
    assert!(w.run.input_is_running());
    // The mode exists only in the window's unsaved copy: the Run ran that copy.
    assert_eq!(w.run.current_mode(), "Extra");
    let mark = w.waits.mark();
    w.run.input_call(&InputCommand::Stop).unwrap();
    assert_eq!(w.heard(), ["on_run_stopped []"]);
    assert!(w.waits.wait_stopped(mark, WAIT), "runStopHandled");
    assert!(!w.run.is_running());
}

/// A Run that cannot start tells the Backend `on_run_started(false, error)`.
#[test]
fn a_run_that_fails_tells_its_error() {
    let w = World::new("fails");
    let mark = w.waits.mark();
    w.run
        .input_call(&InputCommand::Start {
            snapshot: "<profile".to_owned(),
            mode: "Default".to_owned(),
        })
        .unwrap();
    let heard = w.heard();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(
        heard[0].starts_with("on_run_started [false,\""),
        "{heard:?}"
    );
    let (ok, error) = w.waits.wait_started(mark, WAIT).unwrap();
    assert!(!ok && !error.is_empty());
    // And the box shown: "The profile couldn't start." with the error.
    assert_eq!(
        *lock(&w.shown),
        [("The profile couldn't start.".to_owned(), error)]
    );
    assert!(!w.run.is_running());
}

/// File > Open starts with `activate_gremlin(False)`: the Stop goes to the input thread
/// (`input_call`) or is done before the load goes on (`run_direct`); neither is an error.
#[test]
fn stop_before_a_load_is_not_an_error() {
    let w = World::new("stop");
    assert!(w.run.input_is_running());
    w.run.input_call(&InputCommand::Stop).unwrap();
    assert_eq!(w.heard(), ["on_run_stopped []"]);
    w.run.run_direct(&InputCommand::Stop).unwrap();
    w.engine.main_thread().run_pending();
    assert_eq!(w.heard(), ["on_run_stopped []"]);
    // No engine at all: an error that says so, not a stand-in's silence.
    let none = MainRun::new(MainRunParts {
        engine: None,
        profile: Arc::clone(&w.host.host),
        holds: Arc::clone(&w.holds),
        window: Arc::clone(&w.window) as _,
        waits: Arc::clone(&w.waits),
        clock: Arc::new(w.clock.clone()),
        significance: Arc::default(),
        notices: Arc::clone(&w.notices),
        modes: crate::mode_manager::tests::manager("main-run-none"),
        run_watch: Arc::new(|| {}),
        shown_name: Arc::new(|_, name| name.to_owned()),
    });
    assert!(!none.is_running());
    assert!(none
        .input_call(&InputCommand::Stop)
        .unwrap_err()
        .detail()
        .contains("Starting the profile isn't available"));
}

/// The toolbar's mode pick goes to the engine: stopped it is the next Run's mode, running it
/// switches the Run; the window hears each change.
#[test]
fn the_toolbars_mode_pick_reaches_the_engine() {
    let w = World::new("switch");
    w.host.host.open_new();
    w.host
        .host
        .with_open(|model| model.add_mode("Extra"))
        .unwrap();
    // The profile change (AppProgram::profile_changed): the engine follows the window's copy.
    w.engine.follow_open_profile(
        w.host.host.snapshot_text().unwrap(),
        w.host.host.profile_path(),
    );
    w.heard();
    assert_eq!(w.run.reset_modes(), "Default");
    assert_eq!(w.run.current_mode(), "Default");
    w.run
        .input_call(&InputCommand::SwitchMode("Extra".to_owned()))
        .unwrap();
    assert_eq!(w.heard(), [r#"on_mode_changed ["Extra"]"#]);
    assert_eq!(w.run.current_mode(), "Extra");
    w.start("Extra").unwrap();
    w.heard();
    w.run
        .input_call(&InputCommand::SwitchMode("Default".to_owned()))
        .unwrap();
    assert_eq!(w.run.run_direct(&InputCommand::Stop), Ok(()));
    let heard = w.heard();
    assert_eq!(
        heard.first().map(String::as_str),
        Some(r#"on_mode_changed ["Default"]"#)
    );
}

/// The window's holds and Listen's, Record's and Calibration's are one list: the highlight is
/// suspended while anyone holds it.
#[test]
fn the_window_shares_the_programs_highlight_holds() {
    let w = World::new("holds");
    assert!(!w.run.suspend_highlight());
    w.holds.hold("listen-1");
    assert!(
        w.run.suspend_highlight(),
        "Listen's hold suspends the window's highlight"
    );
    w.run.hold_highlight("run");
    w.run.release_highlight("run");
    assert!(w.run.suspend_highlight(), "Listen still holds");
    w.holds.release("listen-1", Duration::ZERO);
    assert!(!w.run.suspend_highlight());
    w.run.hold_highlight("run");
    assert!(
        w.holds.suspended(),
        "the window's own hold is the program's"
    );
}

fn axis(value: f64) -> Event {
    Event::new(
        InputType::JoystickAxis,
        InputId::Index(1),
        "{11111111-2222-3333-4444-555555555555}",
        InputValue::Axis(value),
    )
}

/// The highlight feed: the engine's hardware events reach the Backend on the main thread, and
/// the Backend's `should_process` is `JoystickInputSignificant`'s: an axis counts after a move
/// of more than 0.33 from where it was last seen (or 5 s of quiet starts it anew), a button
/// always, a hat unless centred.
#[test]
fn the_highlight_feed_reaches_the_backend_with_the_significance_check() {
    let w = World::new("feed");
    let bus = w.engine.program_bus();
    bus.emit_joystick(&axis(0.0));
    assert!(
        lock(&w.window.highlighted).is_empty(),
        "queued, not run on the engine's thread"
    );
    bus.emit_joystick(&axis(0.1));
    bus.emit_joystick(&axis(0.5));
    bus.emit_joystick(&axis(0.6));
    bus.emit_joystick(&Event::new(
        InputType::JoystickButton,
        InputId::Index(2),
        "{11111111-2222-3333-4444-555555555555}",
        InputValue::Button(true),
    ));
    bus.emit_joystick(&Event::new(
        InputType::JoystickHat,
        InputId::Index(1),
        "{11111111-2222-3333-4444-555555555555}",
        InputValue::Hat(HatDirection::Center),
    ));
    bus.emit_joystick(&Event::new(
        InputType::JoystickHat,
        InputId::Index(1),
        "{11111111-2222-3333-4444-555555555555}",
        InputValue::Hat(HatDirection::North),
    ));
    w.engine.main_thread().run_pending();
    let seen: Vec<(String, bool)> = std::mem::take(&mut *lock(&w.window.highlighted));
    let verdicts: Vec<bool> = seen.iter().map(|(_, v)| *v).collect();
    assert_eq!(
        verdicts,
        [false, false, true, false, true, false, true],
        "{seen:?}"
    );
    // Quiet for over 5 s: the axis is seen anew (not significant), then moves count again.
    w.clock.step(Duration::from_secs(6));
    bus.emit_joystick(&axis(-0.9));
    bus.emit_joystick(&axis(0.0));
    w.engine.main_thread().run_pending();
    let verdicts: Vec<bool> = lock(&w.window.highlighted)
        .iter()
        .map(|(_, v)| *v)
        .collect();
    assert_eq!(verdicts, [false, true]);
}

/// `should_process(event)` is asked about the event it is given, with no feed in between, and
/// answers from the shared `Significance`: an axis the input listener saw first is already
/// known to the window (the old program's one `JoystickInputSignificant`).
#[test]
fn should_process_takes_its_event_and_shares_the_significance() {
    let w = World::new("shared");
    let asked = |value: f64| HighlightEvent {
        device_guid: "{11111111-2222-3333-4444-555555555555}".to_owned(),
        event_type: InputType::JoystickAxis,
        identifier: gremlin_core::references::IdKey::Num(1),
        synthetic: false,
        value: InputValue::Axis(value),
    };
    // Another asker (the listener) saw the axis at 0.0.
    assert!(!w
        .significance
        .should_process(&asked(0.0).to_event().unwrap(), w.clock.monotonic()));
    assert!(w.run.should_process(&asked(0.9)), "a move from what it saw");
    assert!(!w.run.should_process(&asked(0.95)), "a drift");
    // A button always counts, a centred hat never.
    let mut button = asked(0.0);
    button.event_type = InputType::JoystickButton;
    button.value = InputValue::Button(false);
    assert!(w.run.should_process(&button));
    let mut hat = asked(0.0);
    hat.event_type = InputType::JoystickHat;
    hat.value = InputValue::Hat(HatDirection::Center);
    assert!(!w.run.should_process(&hat));
}

/// The call into the Backend carries the event's value as its fifth argument.
#[test]
fn the_backend_call_carries_the_event_value() {
    assert_eq!(
        HighlightEvent::value_to_json(InputValue::Axis(0.5)),
        json!(0.5)
    );
    assert_eq!(
        HighlightEvent::value_to_json(InputValue::Hat(HatDirection::North)),
        json!("north")
    );
}

/// The mapping of a Run's facts: paused is the engine's, a Backend not installed yet drops the
/// call instead of failing.
#[test]
fn a_backend_not_installed_yet_drops_the_call() {
    let at = BackendAt::default();
    at.call("on_run_stopped", &json!([]));
    at.joystick(&axis(0.0));
}

/// A Load Profile action handed to the window reaches the Backend's own `run_profile` (Stop,
/// open, Run: the window's Load) with the path as its one argument, on the main thread.
#[test]
fn the_window_events_hand_a_load_profile_to_the_backends_run_profile() {
    let w = World::new("loadprofile");
    let events = WindowEvents {
        modes: crate::mode_manager::tests::manager("main-run-load"),
        profile: Arc::clone(&w.host.host),
        window: Arc::clone(&w.window) as _,
        waits: Arc::clone(&w.waits),
        notices: Arc::clone(&w.notices),
        run_watch: Arc::new(|| {}),
        shown_name: Arc::new(|_, name| name.to_owned()),
    };
    events.run_profile("C:/profiles/other.xml");
    assert_eq!(w.heard(), [r#"run_profile ["C:/profiles/other.xml"]"#]);
}

/// The lead (2026-12-24): the engine's pause change (`on_activity_changed`, Pause, Resume or
/// Run pressed while paused) tells the window's footer and every open Binding Flow Editor
/// (`flow_editor_host::live::run_state_changed`), so its Pause gates follow at once. Fails on
/// ad38974aa: only the window was told.
#[test]
fn a_pause_change_tells_the_window_and_every_open_flow_editor() {
    let w = World::new("activity");
    let events = WindowEvents {
        modes: crate::mode_manager::tests::manager("main-run-activity"),
        profile: Arc::clone(&w.host.host),
        window: Arc::clone(&w.window) as _,
        waits: Arc::clone(&w.waits),
        notices: Arc::clone(&w.notices),
        run_watch: Arc::new(|| {}),
        shown_name: Arc::new(|_, name| name.to_owned()),
    };
    let editor = crate::flow_editor_host::live::RunChanges::open();
    let before = editor.count();
    let calls = crate::flow_editor_host::live::run_state_changed_calls_here();
    events.on_activity_changed();
    assert_eq!(w.heard(), ["activity_changed []"]);
    // Exact, on this thread: a Pause in a test running at the same time can't stand in for it.
    assert_eq!(
        crate::flow_editor_host::live::run_state_changed_calls_here(),
        calls + 1,
        "on_activity_changed didn't call run_state_changed"
    );
    assert!(editor.count() > before, "the open editor wasn't told");
}

/// The live device states are told after every Run start and stop (the old program: `control.runStarted`
/// / `runStopped` -> `viewer_run_changed`), so their `locked` is read again. The old code never
/// told them: a state locked by a Run stayed locked after Stop.
#[test]
fn every_start_and_stop_tells_the_run_watch() {
    use std::sync::atomic::Ordering::SeqCst;
    let w = World::new("watch");
    w.host.host.open_new();
    assert_eq!(w.run_changes.load(SeqCst), 0);
    w.start("Default").unwrap();
    let _ = w.heard();
    assert_eq!(w.run_changes.load(SeqCst), 1);
    w.run.input_call(&InputCommand::Stop).unwrap();
    let _ = w.heard();
    assert_eq!(w.run_changes.load(SeqCst), 2);
}

/// The control API's event feed hears every Run start and stop (13 S62). The old code sent
/// no `runStarted` / `runStopped` notice, so `events.tail` never showed a Run.
#[test]
fn every_start_and_stop_is_a_program_event() {
    use gremlin_core::notices::{Delivery, Notice, Topic};
    let w = World::new("run-events");
    let heard = Arc::new(Mutex::new(Vec::new()));
    for topic in [Topic::RunStarted, Topic::RunStopped] {
        let heard = Arc::clone(&heard);
        let _ = w.notices.subscribe(
            topic,
            Delivery::Direct,
            Arc::new(move |notice: &Notice| {
                heard.lock().unwrap().push(notice.topic().name());
            }),
        );
    }
    w.host.host.open_new();
    w.start("Default").unwrap();
    let _ = w.heard();
    w.run.input_call(&InputCommand::Stop).unwrap();
    let _ = w.heard();
    assert_eq!(*heard.lock().unwrap(), ["runStarted", "runStopped"]);
}

/// The user (2026-12-24): a real Run told an open editor about each Pause and Resume twice
/// (`Engine::after` and `WindowEvents::on_activity_changed` each sent `run_state_changed`). One
/// Pause and one Resume send exactly one `LiveNews::RunState` each, counted on the two threads
/// that can send it (the input thread, the main thread this test runs on). Fails on 0013c4124:
/// two sends per change.
#[test]
fn one_pause_and_one_resume_tell_the_open_editors_once_each() {
    let w = World::new("pause-once");
    w.host.host.open_new();
    w.start("Default").unwrap();
    let _ = w.heard();
    let sends = |w: &World| {
        w.engine.run_state_calls_on_input()
            + crate::flow_editor_host::live::run_state_changed_calls_here()
    };
    let before = sends(&w);
    w.engine.live_set_paused(true).unwrap();
    let _ = w.heard();
    assert_eq!(sends(&w) - before, 1, "one Pause, one run-state news");
    let before = sends(&w);
    w.engine.live_set_paused(false).unwrap();
    let _ = w.heard();
    assert_eq!(sends(&w) - before, 1, "one Resume, one run-state news");
    w.run.input_call(&InputCommand::Stop).unwrap();
    let _ = w.heard();
}
