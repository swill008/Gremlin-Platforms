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

pub(super) const PROFILE: &str =
    include_str!("../../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
pub(super) const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";
pub(super) const WAIT: Duration = Duration::from_secs(10);

/// The Backend: what the Run told it, in order, and any answer the control API's waiters got
/// before the Backend was told.
#[derive(Default)]
pub(super) struct FakeBackend {
    calls: Mutex<Vec<String>>,
    early: Mutex<Vec<String>>,
    armed: Mutex<Option<(Arc<RunWaits>, Mark)>>,
}

impl BackendCalls for FakeBackend {
    fn call(&self, name: &str, args: &Value) {
        let armed = lock(&self.armed).clone();
        if let Some((waits, mark)) = armed {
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

pub(super) struct Rig {
    pub(super) engine: Arc<Engine>,
    pub(super) dir: PathBuf,
    pub(super) host: crate::profile_host::tests::World,
    pub(super) backend: Arc<FakeBackend>,
    pub(super) waits: Arc<RunWaits>,
    pub(super) run: Arc<MainRun>,
    pub(super) modes: Arc<crate::mode_manager::ModeManager>,
    pub(super) config: Arc<gremlin_core::config::Config>,
}

impl Rig {
    pub(super) fn new(tag: &str, engine_profile: &str) -> Self {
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
        let config = crate::mode_manager::tests::config(&tag);
        let modes = crate::mode_manager::ModeManager::new(Arc::clone(&config));
        let run = MainRun::new(MainRunParts {
            engine: Some(Arc::clone(&engine)),
            profile: Arc::clone(&host.host),
            holds: Arc::new(HighlightHolds::new(Arc::new(clock.clone()))),
            window: Arc::clone(&backend) as Arc<dyn BackendCalls>,
            waits: Arc::clone(&waits),
            clock: Arc::new(clock),
            notices,
            significance: Arc::default(),
            modes: Arc::clone(&modes),
            run_watch: Arc::new(|| {}),
            shown_name: Arc::new(|_, name| name.to_owned()),
        });
        // Mode edits are refused while this engine has a Run going (04 S49).
        let going = Arc::downgrade(&engine);
        *lock(&host.env.run_going) = Some(Arc::new(move || {
            going.upgrade().is_some_and(|e| e.run_active())
        }));
        Self {
            engine,
            dir,
            host,
            backend,
            waits,
            run,
            modes,
            config,
        }
    }

    /// File > Open as the Backend does it: Stop first, then the load, then the profile change
    /// that hands the engine the window's copy (`AppProgram::profile_changed`). The file is
    /// read once, here.
    pub(super) fn window_load(&self, name: &str, text: &str) -> PathBuf {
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
    pub(super) fn activate(&self, on: bool) -> Mark {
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
    pub(super) fn heard(&self) -> Vec<String> {
        assert!(self.engine.wait_input(WAIT), "the input thread is stuck");
        self.engine.main_thread().run_pending();
        std::mem::take(&mut *lock(&self.backend.calls))
    }

    pub(super) fn press(&self, pressed: bool) {
        let args: Map<String, Value> = serde_json::from_value(json!({
            "device": "Test Stick", "kind": "button", "id": 1, "value": pressed
        }))
        .unwrap();
        self.engine.send_input(&args).unwrap();
    }

    /// vJoy 1's pressed buttons, once everything queued has run.
    pub(super) fn buttons(&self) -> Value {
        assert!(self.engine.wait_input(WAIT));
        self.engine.vjoy_out.read()["1"]["buttons"].clone()
    }

    /// Presses Test Stick button 1 and reads what vJoy 1 got, then lets go.
    pub(super) fn tap(&self) -> Value {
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
        .with_open(|model| {
            let start = model.input(&key).expect("the input").bindings[0].id.clone();
            model.remove_start(&start)
        })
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
/// control API's waiters (`runStartHandled`, `runStopHandled`), in the old program's order,
/// each once per request: the mode change, the start's answer, the stop's answer; a Run pressed twice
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

// ---- MODE-LOCK: mode edits are refused while a Run goes (04 S49, D-04-NO-PROFILE-EDITS-RUNNING) ----

/// What the refusal says (the placeholder wording, not yet approved).
const LOCKED: &str = gremlin_core::profile_model::EDIT_REFUSED_TEXT;

fn three_modes() -> String {
    PROFILE.replace(
        "<mode>Default</mode>",
        "<mode>Default</mode>\n        <mode>Other</mode>\n        <mode>Third</mode>",
    )
}

/// The profile port over the rig's window profile and engine, as the program builds it.
fn mode_port(rig: &Rig) -> Arc<crate::profile_port::AppProfileQmlPort> {
    Arc::new(crate::profile_port::AppProfileQmlPort::new(
        Arc::clone(&rig.host.host),
        Arc::clone(&rig.config),
        &rig.engine,
        Arc::clone(&rig.modes),
    ))
}

fn names(rig: &Rig) -> Vec<String> {
    rig.host.host.mode_names()
}

/// While the Run goes: add, rename, change parent, delete, Undo and Redo all answer the
/// refusal and change nothing; after Stop each of them works. Fails on a program that lets
/// the edit through.
#[test]
fn every_mode_edit_is_refused_while_a_run_goes_and_works_after_stop() {
    use gremlin_ui::profile_qml::modes::ModeHierarchy;
    let rig = Rig::new("modelock", PROFILE);
    rig.window_load("modes.xml", &three_modes());
    let port = mode_port(&rig);
    let p: &dyn gremlin_ui::profile_qml::ProfilePort = &*port;
    let tree = ModeHierarchy;
    // A step to undo and one to redo, made while stopped.
    tree.delete_mode(p, "Third").unwrap();
    tree.new_mode(p, "Fourth").unwrap();
    tree.undo(p);
    let steps = || (tree.undo_tip(p), tree.redo_tip(p));
    let waiting = (
        "Undo Delete mode Third".to_owned(),
        "Redo Add mode Fourth".to_owned(),
    );
    assert_eq!(steps(), waiting);
    let before = names(&rig);
    assert_eq!(before, ["Default", "Other"]);

    rig.activate(true);
    rig.heard();
    assert!(rig.engine.run_active());
    // Silent: no answer, no notice, no signal.
    let refused = |what: &str, result: Result<Vec<gremlin_ui::profile_qml::Out>, _>| {
        assert!(result.expect(what).is_empty(), "{what}");
    };
    refused("add", tree.new_mode(p, "Extra"));
    refused("rename", tree.rename_mode(p, "Other", "Second"));
    refused("parent", tree.set_parent(p, "Other", "Default"));
    refused("delete", tree.delete_mode(p, "Other"));
    assert!(tree.undo(p).is_empty(), "Undo");
    assert!(tree.redo(p).is_empty(), "Redo");
    // The owner refuses too, for every other path (scripts, control API, History Restore).
    let direct = rig.host.host.with_open(|m| m.add_mode("Extra"));
    assert_eq!(direct.unwrap_err().to_string(), LOCKED);
    assert_eq!(names(&rig), before, "nothing changed");
    assert_eq!(steps(), waiting, "the steps are still there");

    // A mode switch is not an edit: it works while the Run goes.
    rig.run
        .input_call(&InputCommand::SwitchMode("Other".to_owned()))
        .unwrap();
    assert_eq!(rig.heard(), [r#"on_mode_changed ["Other"]"#]);
    assert_eq!(rig.engine.run_mode(), "Other");

    rig.activate(false);
    rig.heard();
    assert!(!rig.engine.run_active());
    tree.redo(p);
    assert_eq!(names(&rig), ["Default", "Fourth", "Other"], "Redo works");
    tree.undo(p);
    tree.undo(p);
    assert_eq!(names(&rig), ["Default", "Other", "Third"], "Undo works");
    tree.new_mode(p, "Extra").unwrap();
    tree.rename_mode(p, "Other", "Second").unwrap();
    tree.set_parent(p, "Second", "Default").unwrap();
    tree.delete_mode(p, "Extra").unwrap();
    assert_eq!(names(&rig), ["Default", "Second", "Third"]);
}

/// The Run notes its last mode (a switch during the Run counts), saved at Stop; after Stop a
/// rename moves the stored one and a delete drops it, the toolbar follows, and the next Run
/// starts where the last one was (Last Active).
#[test]
fn the_stored_last_mode_follows_a_rename_and_a_delete_after_stop() {
    use gremlin_ui::profile_qml::modes::ModeHierarchy;
    let rig = Rig::new("modelock-last", PROFILE);
    let path = rig.window_load("last.xml", &three_modes());
    let key = path.display().to_string();
    let port = mode_port(&rig);
    let p: &dyn gremlin_ui::profile_qml::ProfilePort = &*port;
    let followed = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&followed);
    rig.modes.set_follow(Arc::new(move |old, new| {
        lock(&sink).push(format!("{old}>{new}"));
    }));

    rig.activate(true);
    rig.heard();
    rig.run
        .input_call(&InputCommand::SwitchMode("Other".to_owned()))
        .unwrap();
    rig.heard();
    assert_eq!(rig.modes.last_mode_of(&key).as_deref(), Some("Other"));
    rig.activate(false);
    rig.heard();
    assert_eq!(rig.modes.saved()[&key], "Other", "saved at Stop");

    ModeHierarchy.rename_mode(p, "Other", "Second").unwrap();
    assert_eq!(rig.modes.last_mode_of(&key).as_deref(), Some("Second"));
    assert_eq!(*lock(&followed), ["Other>Second"]);
    // Undo and Redo of the rename reach them too.
    ModeHierarchy.undo(p);
    assert_eq!(rig.modes.last_mode_of(&key).as_deref(), Some("Other"));
    ModeHierarchy.redo(p);
    assert_eq!(rig.modes.last_mode_of(&key).as_deref(), Some("Second"));
    assert_eq!(
        std::mem::take(&mut *lock(&followed)),
        ["Other>Second", "Second>Other", "Other>Second"]
    );
    ModeHierarchy.delete_mode(p, "Second").unwrap();
    assert_eq!(rig.modes.last_mode_of(&key), None);
    assert_eq!(*lock(&followed), ["Second>Default"]);
}

// ---- EDIT-LOCK: nothing saved in the profile is edited while a Run goes (04 S49, D-04-NO-PROFILE-EDITS-RUNNING) ----

/// While the Run goes: a binding's edits, an action's edits, the action tree, the Startup Mode,
/// the binding row's own slots (delete, Treat as) and History Restore of an input do nothing
/// and say nothing, on the one lock the Run's state sets; a mode switch still works; Options
/// are not the profile and stay editable; after Stop each edit works. Fails on a program
/// whose profile models let the edit through.
#[test]
fn every_profile_edit_is_refused_while_a_run_goes_and_works_after_stop() {
    use gremlin_core::profile_model::library_ops::ItemRef;
    use gremlin_ui::profile_qml::bindings::{BindingAt, InputItem, ItemBinding};
    use gremlin_ui::profile_qml::settings::StartupModes;
    let rig = Rig::new("editlock", PROFILE);
    rig.window_load("edits.xml", &three_modes());
    let port = mode_port(&rig);
    let p: &dyn gremlin_ui::profile_qml::ProfilePort = &*port;
    // `root` is the binding's start (`BindingAt.root`, `delete_row`); `boxed` a box it reaches,
    // the one the edit-lock checks edit (`edit_action` finds library boxes only).
    let (key, root, boxed) = rig.host.host.with_open(|m| {
        let input = m
            .inputs()
            .find(|i| !i.bindings.is_empty())
            .expect("an input with a binding");
        let start = input.bindings[0].id.clone();
        let boxed = gremlin_core::usages::reached_boxes(m.document(), &start)
            .first()
            .and_then(|b| b.attribute("id"))
            .expect("the start reaches a box")
            .to_owned();
        (InputKey::of(input), start, boxed)
    });
    let item = InputItem::new(ItemRef::Input(key.clone()), 0);
    let binding = ItemBinding::new(
        BindingAt {
            item: ItemRef::Input(key.clone()),
            root: root.clone(),
        },
        Some(0),
    );
    let startup = StartupModes::new(p);
    let other = startup
        .names()
        .iter()
        .position(|n| n == "Other")
        .expect("the Other mode");
    let other = i32::try_from(other).unwrap();
    let xml = || rig.host.host.with_open(|m| m.xml_text());

    rig.activate(true);
    rig.heard();
    assert!(rig.engine.run_active());
    assert!(
        rig.host.host.editing_locked(),
        "the one lock follows the Run"
    );
    let before = xml();
    // Each does nothing, answers nothing.
    assert_eq!(item.delete_row(p, &root), None);
    assert!(binding.set_behavior(p, "button").unwrap().is_empty());
    assert!(startup.set_current_index(p, other).unwrap().is_empty());
    assert!(rig
        .host
        .host
        .with_open(|m| m.set_action_name(&key, "Renamed").is_err()
            && m.edit_action(&boxed, |_| ()).is_none()
            && m.remove_start(&root).is_err()));
    // The settings saved in the profile (D-04-NO-PROFILE-EDITS-RUNNING-VJOY).
    let settings = gremlin_ui::profile_qml::settings::ProfileSettings;
    assert!(settings.set_macro_default_delay(p, 0.4).is_empty());
    assert!(settings.set_macro_delay_from_options(p, false).is_empty());
    assert!(rig.host.host.with_open(|m| {
        m.edit_settings(|s| {
            s.set_vjoy_as_input(1, true);
            s.set_initial_vjoy_axis_value(1, 1, 0.5);
        });
        m.settings().vjoy_as_input.is_empty() && m.settings().vjoy_initial_values.is_empty()
    }));
    assert_eq!(xml(), before, "nothing changed");
    // A mode switch is not an edit; Options are not the profile.
    rig.run
        .input_call(&InputCommand::SwitchMode("Other".to_owned()))
        .unwrap();
    assert_eq!(rig.heard(), [r#"on_mode_changed ["Other"]"#]);
    assert_eq!(rig.engine.run_mode(), "Other");
    rig.config
        .set(
            "global",
            "vjoy",
            "keep-alive",
            gremlin_core::config::Value::Bool(true),
        )
        .expect("Options stay editable");

    rig.activate(false);
    rig.heard();
    assert!(!rig.host.host.editing_locked());
    assert!(!startup.set_current_index(p, other).unwrap().is_empty());
    assert!(!settings.set_macro_default_delay(p, 0.4).is_empty());
    assert!(rig
        .host
        .host
        .with_open(|m| m.set_action_name(&key, "Renamed").is_ok()
            && m.edit_action(&boxed, |_| ()).is_some()));
    assert_eq!(item.delete_row(p, &root), Some(0));
}
