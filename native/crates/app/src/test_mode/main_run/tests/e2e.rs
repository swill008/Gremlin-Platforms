// SPDX-License-Identifier: GPL-3.0-only

//! RUN-E2E: the main window's Run end to end on the real path, in test mode (fakes only; real
//! mode stays refusing): the window's open profile (`ProfileHost`), `MainRun` (the window's
//! `RunPort`), the engine on its input thread with the behaviour suite's Test Stick and fake
//! vJoy, and a fake `Backend` that records what the Run tells it, in order. What the window
//! does on File > Open (`Backend.load_profile`: `activate_gremlin(False)`, the load, then the
//! profile change that hands the engine the window's copy) and on Run (`activate_gremlin(True)`:
//! the window's copy of its open profile, in the toolbar's mode) is done here as the Backend does
//! it, so each test drives the engine from the window's side only. Specs: 04 S49-S54, 06 S102,
//! S104 and Q3 (R3), 13 S20 (`profile.load` reads once). Every wait is bounded.
//!
//! Not covered (question pending): a mode renamed or dropped while the Run goes (question 8).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::event::{Event, InputType};
use gremlin_core::notices::{hub::Hub, MainThread, NoticeHub};
use gremlin_core::profile_model::InputKey;
use gremlin_core::sync::lock;
use gremlin_ui::backends::main_backend::RunPort;
use gremlin_ui::main_window::backend::InputCommand;
use serde_json::{json, Map, Value};

use super::super::super::tests::behaviour_engine;
use crate::listener_host::HighlightHolds;
use crate::main_run::{BackendCalls, MainRun, MainRunParts, Mark, RunWaits};
use crate::test_mode::Engine;

const PROFILE: &str =
    include_str!("../../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";
const WAIT: Duration = Duration::from_secs(10);

/// The Backend: what the Run told it, in order, and any answer the control API's waiters got
/// before the Backend was told (Python tells `activityChanged` first, then `runStartHandled`).
#[derive(Default)]
struct FakeBackend {
    calls: Mutex<Vec<String>>,
    early: Mutex<Vec<String>>,
    armed: Mutex<Option<(Arc<RunWaits>, Mark)>>,
}

impl BackendCalls for FakeBackend {
    fn call(&self, name: &str, args: &Value) {
        if let Some((waits, mark)) = lock(&self.armed).clone() {
            let answered = match name {
                "on_run_started" => waits.wait_started(mark, Duration::ZERO).is_some(),
                "on_run_stopped" => waits.wait_stopped(mark, Duration::ZERO),
                _ => false,
            };
            if answered {
                lock(&self.early).push(format!("{name} came after its answer"));
            }
        }
        lock(&self.calls).push(format!("{name} {args}"));
    }

    fn joystick(&self, _event: &Event) {}
}

struct Rig {
    engine: Arc<Engine>,
    dir: PathBuf,
    host: crate::profile_host::tests::World,
    backend: Arc<FakeBackend>,
    waits: Arc<RunWaits>,
    run: Arc<MainRun>,
}

impl Rig {
    fn new(tag: &str, engine_profile: &str) -> Self {
        let tag = format!("rune2e-{tag}");
        let (engine, dir) = behaviour_engine(&tag, engine_profile);
        let host = crate::profile_host::tests::world(&tag, 0);
        let backend = Arc::new(FakeBackend::default());
        let waits = Arc::new(RunWaits::default());
        let clock = VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
            Duration::ZERO,
        );
        let notices: Arc<dyn NoticeHub> =
            Arc::new(Hub::new(engine.main_thread() as Arc<dyn MainThread>));
        let run = MainRun::new(MainRunParts {
            engine: Some(Arc::clone(&engine)),
            profile: Arc::clone(&host.host),
            holds: Arc::new(HighlightHolds::new(Arc::new(clock.clone()))),
            window: Arc::clone(&backend) as Arc<dyn BackendCalls>,
            waits: Arc::clone(&waits),
            clock: Arc::new(clock),
            notices,
            significance: Arc::default(),
        });
        Self {
            engine,
            dir,
            host,
            backend,
            waits,
            run,
        }
    }

    /// File > Open as the Backend does it: Stop first, then the load, then the profile change
    /// that hands the engine the window's copy (`AppProgram::profile_changed`). The file is
    /// read once, here.
    fn window_load(&self, name: &str, text: &str) -> PathBuf {
        let path = self.host.dir.0.join(name);
        fs::write(&path, text).unwrap();
        self.run.run_direct(&InputCommand::Stop).unwrap();
        self.host.host.load(&path).unwrap();
        self.engine.follow_open_profile(
            self.host.host.snapshot_text().unwrap(),
            self.host.host.profile_path(),
        );
        self.heard();
        path
    }

    /// `Backend.activate_gremlin(on)`: arms the waiters first (as `_run_set` does), then sends
    /// the Run (the window's copy, the toolbar's mode) or the Stop. Returns the mark.
    fn activate(&self, on: bool) -> Mark {
        let mark = self.waits.mark();
        *lock(&self.backend.armed) = Some((Arc::clone(&self.waits), mark));
        let command = if on {
            InputCommand::Start {
                snapshot: self.host.host.snapshot_text().unwrap(),
                mode: self.run.current_mode(),
            }
        } else {
            InputCommand::Stop
        };
        self.run.input_call(&command).unwrap();
        mark
    }

    /// Everything queued has run, then the main thread's jobs: what the window was told since.
    fn heard(&self) -> Vec<String> {
        assert!(self.engine.wait_input(WAIT), "the input thread is stuck");
        self.engine.main_thread().run_pending();
        std::mem::take(&mut *lock(&self.backend.calls))
    }

    fn press(&self, pressed: bool) {
        let args: Map<String, Value> = serde_json::from_value(json!({
            "device": "Test Stick", "kind": "button", "id": 1, "value": pressed
        }))
        .unwrap();
        self.engine.send_input(&args).unwrap();
    }

    /// vJoy 1's pressed buttons, once everything queued has run.
    fn buttons(&self) -> Value {
        assert!(self.engine.wait_input(WAIT));
        self.engine.vjoy_out.read()["1"]["buttons"].clone()
    }

    /// Presses Test Stick button 1 and reads what vJoy 1 got, then lets go.
    fn tap(&self) -> Value {
        self.press(true);
        let got = self.buttons();
        self.press(false);
        got
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.engine.shutdown();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Button 1 of the Test Stick goes to vJoy button `target` instead of 5.
fn with_button_target(target: u32) -> String {
    let at = PROFILE.find("000000a71019\" type=\"map-to-vjoy\"").unwrap();
    let value = at + PROFILE[at..].find("<value>5</value>").unwrap();
    let mut text = PROFILE.to_owned();
    text.replace_range(
        value..value + "<value>5</value>".len(),
        &format!("<value>{target}</value>"),
    );
    text
}

const LOAD_A: &str =
    include_str!("../../../../../../../test/behaviour/profiles/amore_load_profile.xml");
const LOAD_B: &str =
    include_str!("../../../../../../../test/behaviour/profiles/amore_load_profile_b.xml");

fn two_modes() -> String {
    PROFILE.replace(
        "<mode>Default</mode>",
        "<mode>Default</mode>\n        <mode>Other</mode>",
    )
}

/// 06 S104 / 04 S54: the Run runs what the window shows. A binding edited in the window and not
/// saved is in the next Run (the same Run before the edit maps button 1; after it, nothing), and
/// the file on disk still has the binding. Fails on a Run that reads the file.
#[test]
fn the_run_sees_a_binding_edited_in_the_window_and_not_saved() {
    let rig = Rig::new("edit", PROFILE);
    let path = rig.window_load("shown.xml", PROFILE);
    rig.activate(true);
    assert_eq!(
        rig.heard(),
        [
            r#"on_mode_changed ["Default"]"#,
            r#"on_run_started [true,""]"#
        ]
    );
    assert_eq!(rig.tap(), json!([5]), "as loaded: button 1 goes to vJoy 5");
    rig.activate(false);
    assert_eq!(rig.heard(), ["on_run_stopped []"]);

    let key = InputKey::new(STICK, InputType::JoystickButton, 1, "Default");
    rig.host
        .host
        .with_open(|model| model.remove_binding(&key, 0))
        .unwrap();
    assert!(rig.host.host.has_unsaved_changes(), "the edit is not saved");
    assert!(
        fs::read_to_string(&path).unwrap().contains("000000a71019"),
        "the file on disk still has the binding"
    );
    rig.activate(true);
    rig.heard();
    assert_eq!(
        rig.tap(),
        json!([]),
        "the Run has the window's edit, not the file"
    );
    rig.activate(false);
    rig.heard();
}

/// 06 S104 / 13 S20: the file replaced on disk after the load is not read again: the Run runs
/// the profile as it was loaded, and so does a second Run.
#[test]
fn a_file_replaced_after_the_load_does_not_change_the_run() {
    let rig = Rig::new("replaced", PROFILE);
    let path = rig.window_load("loaded.xml", &with_button_target(7));
    fs::write(&path, with_button_target(9)).unwrap();
    for _ in 0..2 {
        rig.activate(true);
        rig.heard();
        assert_eq!(
            rig.tap(),
            json!([7]),
            "the loaded profile, not the replaced file"
        );
        rig.activate(false);
        rig.heard();
    }
    fs::remove_file(&path).unwrap();
    rig.activate(true);
    rig.heard();
    assert_eq!(rig.tap(), json!([7]), "no file needed once it is loaded");
    rig.activate(false);
    rig.heard();
}

/// 13 S20 (`profile.load` reads once): the engine opened its own profile at start (button 1 to
/// vJoy 5); the window then loads a different file, and a third file lies on disk, never
/// loaded. The engine follows the window's copy: the Run maps to the window's profile, and the
/// engine's profile path is the loaded file's, not the other.
#[test]
fn profile_load_reads_once_and_the_engine_does_not_pick_up_another_file() {
    let rig = Rig::new("once", PROFILE);
    let loaded = rig.window_load("one.xml", &with_button_target(7));
    let other = rig.host.dir.0.join("other.xml");
    fs::write(&other, with_button_target(9)).unwrap();
    assert_eq!(rig.engine.state()["profile"], loaded.display().to_string());
    rig.activate(true);
    rig.heard();
    assert_eq!(rig.tap(), json!([7]));
    rig.activate(false);
    rig.heard();
    // Loading the other file is the window's act (its own read); then the engine follows.
    rig.window_load("other.xml", &with_button_target(9));
    assert_eq!(rig.engine.state()["profile"], other.display().to_string());
    rig.activate(true);
    rig.heard();
    assert_eq!(rig.tap(), json!([9]));
    rig.activate(false);
    rig.heard();
}

/// 06 S102: Stop and Start tell the Backend (which emits `activityChanged`) and then answer the
/// control API's waiters (`runStartHandled`, `runStopHandled`), in Python's order, each once per
/// request: the mode change, the start's answer, the stop's answer; a Run pressed twice
/// restarts without a Stop being told; a Stop with nothing running still answers.
#[test]
fn start_and_stop_fire_the_backend_then_the_waiters_in_pythons_order() {
    let rig = Rig::new("order", PROFILE);
    rig.window_load("order.xml", PROFILE);

    let started = rig.activate(true);
    assert_eq!(
        rig.heard(),
        [
            r#"on_mode_changed ["Default"]"#,
            r#"on_run_started [true,""]"#
        ]
    );
    assert_eq!(
        rig.waits.wait_started(started, WAIT),
        Some((true, String::new()))
    );
    assert!(
        lock(&rig.backend.early).is_empty(),
        "{:?}",
        lock(&rig.backend.early)
    );
    assert!(rig.run.is_running());

    let stopped = rig.activate(false);
    assert_eq!(rig.heard(), ["on_run_stopped []"]);
    assert!(rig.waits.wait_stopped(stopped, WAIT));
    assert!(
        lock(&rig.backend.early).is_empty(),
        "{:?}",
        lock(&rig.backend.early)
    );
    assert!(!rig.run.is_running());

    // Stop with nothing running still answers.
    let again = rig.activate(false);
    assert_eq!(rig.heard(), ["on_run_stopped []"]);
    assert!(rig.waits.wait_stopped(again, WAIT));

    // Run twice: each Run is answered; the second ends the first without a Stop being told.
    lock(&rig.backend.early).clear();
    let first = rig.activate(true);
    *lock(&rig.backend.armed) = None; // the second request's mark would outrun the first answer
    let second = rig.waits.mark();
    rig.run
        .input_call(&InputCommand::Start {
            snapshot: rig.host.host.snapshot_text().unwrap(),
            mode: rig.run.current_mode(),
        })
        .unwrap();
    let heard = rig.heard();
    let starts = heard
        .iter()
        .filter(|c| c.starts_with("on_run_started"))
        .count();
    assert_eq!(starts, 2, "{heard:?}");
    assert!(
        !heard.iter().any(|c| c.starts_with("on_run_stopped")),
        "{heard:?}"
    );
    assert!(rig.waits.wait_started(first, WAIT).is_some());
    assert!(rig.waits.wait_started(second, WAIT).is_some());
    assert!(rig.run.is_running());
    rig.activate(false);
    rig.heard();
    assert!(
        lock(&rig.backend.early).is_empty(),
        "{:?}",
        lock(&rig.backend.early)
    );
}

/// 06 Q3 (R3): the Run starts in the toolbar's mode. A pick while stopped is the next Run's
/// mode (the window hears it); the Run then runs in it (button 1 is bound in Default only), and
/// a pick back to Default maps again. The start-up mode is what a reset gives.
#[test]
fn the_toolbar_mode_is_the_mode_the_run_starts_in() {
    let rig = Rig::new("toolbar", &two_modes());
    rig.window_load("modes.xml", &two_modes());
    assert_eq!(rig.run.current_mode(), "Default");
    assert_eq!(rig.run.reset_modes(), "Default");

    rig.run
        .input_call(&InputCommand::SwitchMode("Other".to_owned()))
        .unwrap();
    assert_eq!(rig.heard(), [r#"on_mode_changed ["Other"]"#]);
    assert_eq!(rig.run.current_mode(), "Other");
    rig.activate(true);
    assert_eq!(
        rig.heard(),
        [
            r#"on_mode_changed ["Other"]"#,
            r#"on_run_started [true,""]"#
        ]
    );
    assert_eq!(rig.run.current_mode(), "Other");
    assert_eq!(rig.tap(), json!([]), "nothing is bound in Other");
    rig.activate(false);
    rig.heard();

    rig.run
        .input_call(&InputCommand::SwitchMode("Default".to_owned()))
        .unwrap();
    assert_eq!(rig.heard(), [r#"on_mode_changed ["Default"]"#]);
    rig.activate(true);
    rig.heard();
    assert_eq!(rig.run.current_mode(), "Default");
    assert_eq!(rig.tap(), json!([5]));
    rig.activate(false);
    rig.heard();
}

/// Load Profile (port question 10, a: through the window; 06 S16, S105; 04 row 104): a press of
/// the action while the Run goes does not load anything inside the engine; the main window is
/// told `run_profile(path)`, and the window's own Stop, open and Run (done here as
/// `Backend.run_profile` does it) puts the other profile on the Run. Fails on the old code: the
/// engine opened and ran the file itself and the window was never told.
#[test]
fn a_load_profile_press_goes_to_the_window_which_loads_and_runs_it() {
    let b_path = std::env::temp_dir().join(format!("gremlin-loadwin-b-{}.xml", std::process::id()));
    fs::write(&b_path, LOAD_B).unwrap();
    let b_text = b_path.to_str().unwrap().to_owned();
    let rig = Rig::new("loadwin", PROFILE);
    let a_text = LOAD_A.replace("__B_PATH__", &b_text);
    let a_path = rig.window_load("a.xml", &a_text);
    rig.activate(true);
    rig.heard();

    let args: Map<String, Value> = serde_json::from_value(json!({
        "device": "Test Stick", "kind": "button", "id": 2, "value": true
    }))
    .unwrap();
    rig.engine.send_input(&args).unwrap();
    let told = rig.heard();
    assert!(
        told.contains(&format!("run_profile {}", json!([b_text]))),
        "the window was told: {told:?}"
    );
    assert!(
        rig.engine.run_active(),
        "the engine did not stop or load by itself"
    );
    let open = rig.engine.open_profile_with_path().unwrap().0;
    assert_eq!(open, a_path.to_str().unwrap(), "still the first profile");

    // `Backend.run_profile`: Stop, open, Run (the window's own steps).
    let b_open = rig.window_load("b.xml", LOAD_B);
    rig.activate(true);
    rig.heard();
    assert_eq!(
        rig.engine.open_profile_with_path().unwrap().0,
        b_open.to_str().unwrap()
    );
    assert_eq!(rig.tap(), json!([7]), "the other profile maps button 1");
    rig.activate(false);
    rig.heard();
    let _ = fs::remove_file(&b_path);
}
