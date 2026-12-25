// SPDX-License-Identifier: GPL-3.0-only

//! ENGINE-RUN: the engine's side of the main window's Run against the old program's Run
//! control (06 S102, S104, Q3 R3; 04 S54), on the fakes: the events come back on the main
//! thread (the test thread runs `MainJobs`) in the old program's order, the Run
//! runs the window's copy of its one open profile (`ProfileHost`), and Stop / start / mode
//! commands queued back to back keep their order. Every wait is bounded.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::Duration;

use serde_json::{json, Map, Value};

use super::super::tests::behaviour_engine;
use super::super::Engine;
use super::{show_start_failed, RunEvents, START_FAILED};
use gremlin_core::notices::Delivery;
use gremlin_core::notices::{Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};

const PROFILE: &str =
    include_str!("../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
const WAIT: Duration = Duration::from_secs(10);

/// What the window heard, and on which thread.
#[derive(Default)]
struct Heard {
    said: Mutex<Vec<String>>,
    threads: Mutex<Vec<ThreadId>>,
    flushes: Mutex<Vec<ThreadId>>,
}

impl Heard {
    fn push(&self, text: String) {
        self.said.lock().unwrap().push(text);
        self.threads
            .lock()
            .unwrap()
            .push(std::thread::current().id());
    }
}

impl RunEvents for Heard {
    fn on_run_started(&self, ok: bool, error: &str) {
        self.push(format!("started {ok} {error}"));
    }
    fn on_run_stopped(&self) {
        self.push("stopped".to_owned());
    }
    fn on_mode_changed(&self, change: &gremlin_core::mode_notice::ModeChange) {
        self.push(format!("mode {}", change.mode));
    }
    fn run_profile(&self, path: &str) {
        self.push(format!("run_profile {path}"));
    }
    fn on_activity_changed(&self) {
        self.push("activity".to_owned());
    }
    fn flush_last_modes(&self) {
        self.flushes
            .lock()
            .unwrap()
            .push(std::thread::current().id());
    }
}

struct World {
    engine: Arc<Engine>,
    dir: PathBuf,
    heard: Arc<Heard>,
}

impl World {
    fn new(tag: &str, profile: &str) -> Self {
        let (engine, dir) = behaviour_engine(&format!("mainrun-{tag}"), profile);
        let heard = Arc::new(Heard::default());
        engine.set_run_events(Arc::clone(&heard) as Arc<dyn RunEvents>);
        Self { engine, dir, heard }
    }

    /// Everything queued has run, then the main thread's jobs: what the window heard since.
    fn heard(&self) -> Vec<String> {
        assert!(self.engine.wait_input(WAIT), "the input thread is stuck");
        self.engine.main_thread().run_pending();
        std::mem::take(&mut *self.heard.said.lock().unwrap())
    }

    fn buttons(&self) -> Value {
        assert!(self.engine.wait_input(WAIT));
        self.engine.vjoy_out.read()["1"]["buttons"].clone()
    }

    fn press(&self, pressed: bool) {
        let args: Map<String, Value> = serde_json::from_value(json!({
            "device": "Test Stick", "kind": "button", "id": 1, "value": pressed
        }))
        .unwrap();
        self.engine.send_input(&args).unwrap();
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.engine.shutdown();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn two_modes() -> String {
    PROFILE.replace(
        "<mode>Default</mode>",
        "<mode>Default</mode>\n        <mode>Other</mode>",
    )
}

/// Run then Stop: the Run control's start emits the start's `mode_changed` (start_run),
/// then `runStarted(True, "")`; `stop` emits `runStopped`. All reach the window on the main
/// thread, posted (nothing is heard before the main thread runs its jobs).
#[test]
fn start_and_stop_tell_the_window_in_pythons_order_on_the_main_thread() {
    let w = World::new("order", PROFILE);
    w.engine
        .run_snapshot(PROFILE.to_owned(), None, "Default".to_owned())
        .unwrap();
    assert!(w.engine.wait_input(WAIT));
    assert!(
        w.heard.said.lock().unwrap().is_empty(),
        "posted, not called"
    );
    assert_eq!(w.heard(), ["mode Default", "started true "]);
    assert!(w.engine.run_active());
    assert_eq!(w.engine.run_mode(), "Default");
    w.engine.run_stop().unwrap();
    assert_eq!(w.heard(), ["stopped"]);
    assert!(!w.engine.run_active());
    let me = std::thread::current().id();
    assert!(w.heard.threads.lock().unwrap().iter().all(|t| *t == me));
    // Stop with nothing running still answers (`RunControl.stop` always emits).
    w.engine.run_stop().unwrap();
    assert_eq!(w.heard(), ["stopped"]);
}

/// The Run starts in the toolbar's mode, not the profile's start-up mode (06 Q3, R3).
#[test]
fn the_run_starts_in_the_mode_it_is_given() {
    let w = World::new("mode", &two_modes());
    w.engine
        .run_snapshot(two_modes(), None, "Other".to_owned())
        .unwrap();
    assert_eq!(w.heard(), ["mode Other", "started true "]);
    assert_eq!(w.engine.run_mode(), "Other");
    // Button 1 is bound in Default only.
    w.press(true);
    assert_eq!(w.buttons(), json!([]));
    w.engine.run_stop().unwrap();
    w.heard();
}

/// A copy that can't be read: `runStarted(False, error)`, nothing runs.
#[test]
fn a_run_that_fails_tells_its_error_and_nothing_runs() {
    let w = World::new("fails", PROFILE);
    w.engine
        .run_snapshot("<profile".to_owned(), None, "Default".to_owned())
        .unwrap();
    let heard = w.heard();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].starts_with("started false "), "{heard:?}");
    assert!(
        heard[0].len() > "started false ".len(),
        "an error text: {heard:?}"
    );
    assert!(!w.engine.run_active());
}

/// The Run runs what the window shows (06 S104): an unsaved rename of the mode in the
/// window's one open profile (`ProfileHost`) is in the Run, and the file on disk, replaced
/// after the load, is not read again (neither by the profile change nor by the Run).
#[test]
fn the_run_runs_the_windows_open_profile_with_its_unsaved_edits_not_the_file() {
    let w = World::new("host", PROFILE);
    let host_world = crate::profile_host::tests::world("mainrun-host", 0);
    let path = host_world.dir.0.join("windows.xml");
    fs::write(&path, PROFILE).unwrap();
    host_world.host.load(&path).unwrap();
    w.engine
        .follow_open_profile(host_world.host.snapshot_text().unwrap(), Some(path.clone()));
    // The file is replaced on disk: button 1 now goes to vJoy button 9.
    let at = PROFILE.find("000000a71019\" type=\"map-to-vjoy\"").unwrap();
    let value = at + PROFILE[at..].find("<value>5</value>").unwrap();
    let mut replaced = PROFILE.to_owned();
    replaced.replace_range(value..value + "<value>5</value>".len(), "<value>9</value>");
    fs::write(&path, replaced).unwrap();
    // An edit in the window, not saved.
    host_world
        .host
        .with_open(|model| model.rename_mode("Default", "Renamed"))
        .unwrap();
    assert!(host_world
        .host
        .with_open(|model| model.has_unsaved_changes()));
    let snapshot = host_world.host.snapshot_text().unwrap();
    w.engine
        .follow_open_profile(snapshot.clone(), Some(path.clone()));
    w.engine
        .run_snapshot(snapshot, Some(path), "Renamed".to_owned())
        .unwrap();
    assert_eq!(w.heard(), ["mode Renamed", "started true "]);
    w.press(true);
    assert_eq!(
        w.buttons(),
        json!([5]),
        "the window's binding, in the renamed mode"
    );
    w.press(false);
    w.engine.run_stop().unwrap();
    w.heard();
}

/// The toolbar's pick (`_switch_mode`): while running, the Run's mode changes and the window
/// hears it; the same mode again changes nothing; a mode the profile lacks is refused.
/// While stopped, the pick is the mode the next Run is told about, and a mode the open
/// profile lacks is refused there too.
#[test]
fn the_toolbar_mode_pick_switches_the_run_and_the_stopped_mode() {
    let w = World::new("switch", &two_modes());
    w.engine.follow_open_profile(two_modes(), None);
    w.heard();
    w.engine.switch_mode("Other".to_owned()).unwrap();
    assert_eq!(w.heard(), ["mode Other"], "stopped");
    assert_eq!(w.engine.run_mode(), "Other");
    w.engine.switch_mode("Missing".to_owned()).unwrap();
    assert_eq!(w.heard(), Vec::<String>::new());
    w.engine
        .run_snapshot(two_modes(), None, "Default".to_owned())
        .unwrap();
    assert_eq!(w.heard(), ["mode Default", "started true "]);
    w.press(true);
    assert_eq!(w.buttons(), json!([5]));
    w.press(false);
    w.engine.switch_mode("Default".to_owned()).unwrap();
    assert_eq!(w.heard(), Vec::<String>::new(), "already in Default");
    w.engine.switch_mode("Other".to_owned()).unwrap();
    assert_eq!(w.heard(), ["mode Other"]);
    assert_eq!(w.engine.run_mode(), "Other");
    w.press(true);
    assert_eq!(w.buttons(), json!([]), "nothing bound in Other");
    w.press(false);
    w.engine.switch_mode("Missing".to_owned()).unwrap();
    assert_eq!(w.heard(), Vec::<String>::new());
    assert_eq!(w.engine.run_mode(), "Other");
    w.engine.run_stop().unwrap();
    assert_eq!(w.heard(), ["stopped"]);
}

/// The last mode is flushed on the input thread at the end of a Stop that ended a Run
/// (`CodeRunner.stop`), once; a Stop with nothing running flushes nothing; quitting stops
/// the Run within its limit and flushes.
#[test]
fn stop_and_quit_flush_the_last_mode_on_the_input_thread() {
    let w = World::new("flush", PROFILE);
    let flushes = || w.heard.flushes.lock().unwrap().clone();
    w.engine.run_stop().unwrap();
    w.heard();
    assert!(flushes().is_empty());
    w.engine
        .run_snapshot(PROFILE.to_owned(), None, "Default".to_owned())
        .unwrap();
    w.heard();
    w.engine.run_stop().unwrap();
    w.heard();
    let me = std::thread::current().id();
    assert_eq!(flushes().len(), 1);
    assert_ne!(flushes()[0], me, "on the input thread");
    w.engine
        .run_snapshot(PROFILE.to_owned(), None, "Default".to_owned())
        .unwrap();
    w.heard();
    w.engine.stop_for_quit(WAIT).unwrap();
    assert_eq!(flushes().len(), 2);
    assert!(!w.engine.run_active());
}

/// Commands queued back to back keep their order (one input thread): a Stop queued while
/// the Run starts ends it after its start is told; a mode picked while the Stop is queued
/// is the stopped mode afterwards; Run pressed twice restarts without a Stop being told.
#[test]
fn stop_during_start_and_a_mode_pick_during_stop_keep_their_order() {
    let w = World::new("races", &two_modes());
    w.engine
        .run_snapshot(two_modes(), None, "Default".to_owned())
        .unwrap();
    w.engine.run_stop().unwrap();
    assert_eq!(w.heard(), ["mode Default", "started true ", "stopped"]);
    assert!(!w.engine.run_active());

    w.engine
        .run_snapshot(two_modes(), None, "Default".to_owned())
        .unwrap();
    w.engine.run_stop().unwrap();
    w.engine.switch_mode("Other".to_owned()).unwrap();
    assert_eq!(
        w.heard(),
        ["mode Default", "started true ", "stopped", "mode Other"]
    );
    assert!(!w.engine.run_active());
    assert_eq!(w.engine.run_mode(), "Other");

    w.engine
        .run_snapshot(two_modes(), None, "Other".to_owned())
        .unwrap();
    w.engine
        .run_snapshot(two_modes(), None, "Default".to_owned())
        .unwrap();
    assert_eq!(
        w.heard(),
        [
            "mode Other",
            "started true ",
            "mode Default",
            "started true "
        ]
    );
    assert!(w.engine.run_active());

    // From another thread while this one starts a Run: whichever lands last decides, and
    // the window hears both.
    let engine = Arc::clone(&w.engine);
    let stopper =
        gremlin_core::threads::start("test-stopper", move || engine.run_stop().unwrap(), None)
            .expect("thread");
    w.engine
        .run_snapshot(two_modes(), None, "Default".to_owned())
        .unwrap();
    assert!(stopper.wait(WAIT), "the stopper is stuck");
    let heard = w.heard();
    let last = heard.last().cloned().unwrap_or_default();
    assert!(heard.contains(&"stopped".to_owned()), "{heard:?}");
    assert_eq!(
        w.engine.run_active(),
        last.starts_with("started true"),
        "{heard:?}"
    );
    w.engine.run_stop().unwrap();
    w.heard();
}

/// `state.health` reads the program's Health count once it is handed over.
#[test]
fn state_reads_the_programs_health_count() {
    let w = World::new("health", PROFILE);
    assert_eq!(w.engine.state()["health"], json!(0));
    w.engine.set_health_count(Arc::new(|| 7));
    assert_eq!(w.engine.state()["health"], json!(7));
}

/// The Run's paused state and the input thread's state for the window (`gremlinPaused`,
/// `input_thread.is_running`).
#[test]
fn the_window_reads_paused_and_the_input_thread() {
    let w = World::new("paused", PROFILE);
    assert!(w.engine.input_is_running());
    assert!(!w.engine.run_paused());
}

const PAUSE_PROFILE: &str =
    include_str!("../../../../../../test/behaviour/profiles/pause_resume.xml");

/// 01 S64 (F-UI17): the Pause and Resume actions change the Run's paused state, and the window
/// is told (`EventHandler.is_active` -> `Backend.activityChanged`) so the footer reads
/// "(Paused)". On the old code nothing told the window: the heard list stays empty after a
/// pause and the footer kept "Running".
#[test]
fn pausing_and_resuming_the_run_tell_the_window() {
    let w = World::new("pause-told", PAUSE_PROFILE);
    w.engine
        .run_snapshot(PAUSE_PROFILE.to_owned(), None, "Default".to_owned())
        .unwrap();
    w.heard();
    let tap = |id: i64, pressed: bool| {
        let args: Map<String, Value> = serde_json::from_value(json!({
            "device": "Test Stick", "kind": "button", "id": id, "value": pressed
        }))
        .unwrap();
        w.engine.send_input(&args).unwrap();
    };
    // Button 1 pauses.
    tap(1, true);
    assert_eq!(w.heard(), ["activity"]);
    assert!(w.engine.run_paused());
    tap(1, false);
    assert_eq!(w.heard(), Vec::<String>::new(), "a release changes nothing");
    // Button 2 resumes.
    tap(2, true);
    assert_eq!(w.heard(), ["activity"]);
    assert!(!w.engine.run_paused());
    w.engine.run_stop().unwrap();
    w.heard();
}

/// The lead (2026-12-24): Run pressed while paused also tells (`on_activity_changed`, which
/// reaches an open Binding Flow Editor's `run_state_changed`): the Run starts unpaused, and the
/// window's footer and the editor's Pause gates follow it as they follow a Resume. Fails on
/// 3175fc1a2: the restart cleared the pause and told nobody.
#[test]
fn run_pressed_while_paused_tells_the_window_it_runs_unpaused() {
    let w = World::new("pause-rerun", PAUSE_PROFILE);
    w.engine
        .run_snapshot(PAUSE_PROFILE.to_owned(), None, "Default".to_owned())
        .unwrap();
    assert!(w.engine.wait_input(WAIT));
    let args: Map<String, Value> = serde_json::from_value(json!({
        "device": "Test Stick", "kind": "button", "id": 1, "value": true
    }))
    .unwrap();
    w.engine.send_input(&args).unwrap();
    assert!(w.engine.run_paused());
    w.heard();
    let sent = w.engine.run_state_calls_on_input();
    w.engine
        .run_snapshot(PAUSE_PROFILE.to_owned(), None, "Default".to_owned())
        .unwrap();
    assert!(w.engine.wait_input(WAIT));
    assert!(!w.engine.run_paused());
    assert_eq!(
        w.engine.run_state_calls_on_input() - sent,
        1,
        "Run pressed while paused: one run-state news from the engine"
    );
    let heard = w.heard();
    assert!(heard.iter().any(|h| h == "activity"), "{heard:?}");
    w.engine.run_stop().unwrap();
    w.heard();
}

/// What the notice hub was sent.
#[derive(Default)]
struct RecordingHub {
    sent: Mutex<Vec<(Notice, Origin)>>,
}

impl NoticeHub for RecordingHub {
    fn subscribe(&self, _topic: Topic, _delivery: Delivery, _handler: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _id: SubscriptionId) {}
    fn send(&self, notice: Notice, origin: Origin) {
        self.sent.lock().unwrap().push((notice, origin));
    }
}

/// The window's `on_run_started` as MAIN-RUN writes it: a failed start shows the error.
struct ShowsFailure {
    hub: Arc<RecordingHub>,
}

impl RunEvents for ShowsFailure {
    fn on_run_started(&self, ok: bool, error: &str) {
        if !ok {
            show_start_failed(&*self.hub, error);
        }
    }
    fn on_run_stopped(&self) {}
    fn on_mode_changed(&self, _change: &gremlin_core::mode_notice::ModeChange) {}
    fn run_profile(&self, _path: &str) {}
    fn on_activity_changed(&self) {}
}

/// 06 S102 / `signal.display_error("The profile couldn't start.", error)`: a Run
/// that fails to start sends one `showError` with the old program's words and the engine's error as
/// the details; a Run that starts sends nothing. Fails on the old code (no message).
#[test]
fn a_run_that_fails_to_start_shows_pythons_error_message() {
    let w = World::new("shows", PROFILE);
    let hub = Arc::new(RecordingHub::default());
    w.engine.set_run_events(Arc::new(ShowsFailure {
        hub: Arc::clone(&hub),
    }));
    w.engine
        .run_snapshot("<profile".to_owned(), None, "Default".to_owned())
        .unwrap();
    w.heard();
    {
        let sent = hub.sent.lock().unwrap();
        assert_eq!(sent.len(), 1, "{sent:?}");
        let (Notice::ShowError { message, details }, origin) = &sent[0] else {
            panic!("not a showError: {sent:?}");
        };
        assert_eq!(message, "The profile couldn't start.");
        assert_eq!(message, START_FAILED);
        assert!(!details.is_empty(), "the error is the details");
        assert_eq!(*origin, Origin::Rust);
    }
    hub.sent.lock().unwrap().clear();
    w.engine
        .run_snapshot(PROFILE.to_owned(), None, "Default".to_owned())
        .unwrap();
    w.heard();
    assert!(
        hub.sent.lock().unwrap().is_empty(),
        "a good start shows nothing"
    );
    w.engine.run_stop().unwrap();
}

/// Load Profile with no window (the headless test mode has no run events): the engine opens
/// the file and runs it itself, as the test mode's own `run.start` does; with events set it
/// does neither (the window is told instead, `e2e` tests).
#[test]
fn without_a_window_load_profile_opens_and_runs_in_the_engine() {
    let b_dir = std::env::temp_dir().join(format!("gremlin-loadhead-{}", std::process::id()));
    fs::create_dir_all(&b_dir).unwrap();
    let b_path = b_dir.join("b.xml");
    fs::write(
        &b_path,
        include_str!("../../../../../../test/behaviour/profiles/amore_load_profile_b.xml"),
    )
    .unwrap();
    let a = include_str!("../../../../../../test/behaviour/profiles/amore_load_profile.xml")
        .replace("__B_PATH__", b_path.to_str().unwrap());
    let (engine, dir) = behaviour_engine("loadhead", &a);
    engine.run_snapshot(a, None, "Default".to_owned()).unwrap();
    assert!(engine.wait_input(WAIT));
    let args: Map<String, Value> = serde_json::from_value(json!({
        "device": "Test Stick", "kind": "button", "id": 2, "value": true
    }))
    .unwrap();
    engine.send_input(&args).unwrap();
    assert!(engine.wait_input(WAIT));
    assert_eq!(
        engine.open_profile_with_path().unwrap().0,
        b_path.to_str().unwrap()
    );
    assert!(engine.run_active());
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&b_dir);
}

mod run_answers;

#[cfg(feature = "qt")]
mod e2e;

#[cfg(feature = "qt")]
mod encoding_window;
#[cfg(feature = "qt")]
mod gripes1;

/// Button 1 reaches a Tempo whose threshold is gone (its settings can't be read, 16 S5);
/// button 2 a Change Mode Switch with no mode (04 S46).
const BOX_LINES: &str = r#"<?xml version="1.0" ?>
<profile version="17"><inputs>
<input><device-id>7e570001-0001-7e57-7e57-000000000001</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>
<binding id="11111111-0000-4000-8000-000000000001"><behavior>button</behavior><connect id="cccccccc-0000-4000-8000-000000000001" to="aaaaaaaa-0000-4000-8000-000000000001"/></binding></input>
<input><device-id>7e570001-0001-7e57-7e57-000000000001</device-id><input-type>button</input-type><mode>Default</mode><input-id>2</input-id>
<binding id="11111111-0000-4000-8000-000000000002"><behavior>button</behavior><connect id="cccccccc-0000-4000-8000-000000000002" to="aaaaaaaa-0000-4000-8000-000000000002"/></binding></input>
</inputs>
<settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>
<library>
<action id="aaaaaaaa-0000-4000-8000-000000000001" type="tempo"><property type="string"><name>activate-on</name><value>press</value></property><property type="string"><name>action-label</name><value>Tempo</value></property><property type="activation-mode"><name>activation-mode</name><value>both</value></property></action>
<action id="aaaaaaaa-0000-4000-8000-000000000002" type="change-mode"><property type="string"><name>change-type</name><value>Switch</value></property><property type="string"><name>action-label</name><value>Change Mode</value></property><property type="activation-mode"><name>activation-mode</name><value>both</value></property></action>
</library>
<modes><mode>Default</mode></modes>
</profile>
"#;

/// One owner for the count (the lead, 2026-12-24): on a profile holding a box whose settings
/// can't be read and a Change Mode with no mode, test mode's `state.health`, the toolbar's
/// number and `health.list` agree, 2 each. Fails on the old code: test mode's count left both
/// out.
#[test]
fn test_modes_count_the_toolbar_and_health_list_agree_on_the_box_lines() {
    use crate::main_health::tests::{index_over, FakeFacts, FixedBoxes};
    use gremlin_core::health::boxes::{NO_MODE, UNREADABLE};
    let w = World::new("box-lines", BOX_LINES);
    let test_mode = w.engine.state()["health"].clone();
    // The toolbar's number and health.list over the same profile, with the program's rules.
    let profile = gremlin_core::profile_xml::read(BOX_LINES).unwrap();
    let rules = gremlin_actions::validity::rules();
    let facts = FakeFacts::new(false);
    let open = gremlin_core::search_index::profile_rows(
        &profile,
        facts.as_ref(),
        "open",
        "Boxes",
        "boxes.xml",
        "",
    );
    let made = index_over(&facts, open, Vec::new());
    made.results
        .set_loops(Arc::new(FixedBoxes(crate::main_health::box_lines(
            &profile,
            Some(&rules),
        ))));
    let toolbar = made.count.count();
    let listed = made
        .count
        .open_findings()
        .unwrap()
        .iter()
        .flat_map(|(_, found)| found)
        .filter(|f| [UNREADABLE, NO_MODE].contains(&f.check))
        .count();
    assert_eq!(test_mode, json!(2));
    assert_eq!(toolbar, 2);
    assert_eq!(listed, 2);
}
