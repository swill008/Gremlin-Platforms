// SPDX-License-Identifier: GPL-3.0-only

//! `state` and `profile.load` over a fake main window: the profile's fields come from the
//! window, an unsaved profile refuses a load (13 S20), a load that does not take says why.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::Mutex;

use gremlin_core::control::{CallError, Code};
use gremlin_core::sync::lock;

use super::*;
use crate::program_screens::tests::world;

/// A window with a profile path, a title, an unsaved flag and a load that may not take.
#[derive(Default)]
struct FakeWindow {
    path: Mutex<String>,
    unsaved: Mutex<bool>,
    takes: Mutex<bool>,
    problem: Mutex<String>,
    /// What the open profile's read noted (`load_warnings`).
    warnings: Mutex<Vec<String>>,
    /// Makes the `load_warnings` call itself fail.
    warnings_fail: Mutex<bool>,
    asked: Mutex<Vec<String>>,
    /// The window's Starting, Paused and mode.
    starting: Mutex<bool>,
    paused: Mutex<bool>,
    mode: Mutex<String>,
}

impl Window for FakeWindow {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        lock(&self.asked).push(name.to_owned());
        Ok(match name {
            "profile_path" => json!(lock(&self.path).clone()),
            "window_title" => json!(Path::new(&*lock(&self.path))
                .file_name()
                .map_or("Untitled".to_owned(), |n| n.to_string_lossy().into_owned())),
            "contains_unsaved" => json!(*lock(&self.unsaved)),
            "load_profile" => {
                if *lock(&self.takes) {
                    *lock(&self.path) = args[0].as_str().unwrap().to_owned();
                }
                Value::Null
            }
            "state" => json!({
                "load_problem": lock(&self.problem).clone(),
                "starting": *lock(&self.starting),
            }),
            "load_warnings" => {
                if *lock(&self.warnings_fail) {
                    return Err(CallError::failed("load_warnings failed"));
                }
                json!(lock(&self.warnings).clone())
            }
            "gremlin_paused" => json!(*lock(&self.paused)),
            "current_mode" => json!(lock(&self.mode).clone()),
            other => panic!("unexpected call {other}"),
        })
    }
}

fn args(path: &str) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("path".into(), json!(path));
    map
}

#[test]
fn the_profile_fields_of_state_come_from_the_window() {
    let w = world("ctl-state");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.path) = "C:\\profiles\\one.xml".to_owned();
    *lock(&window.unsaved) = true;
    let parts = Parts {
        engine,
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let state = state(&parts);
    assert_eq!(state["profile"], "C:\\profiles\\one.xml");
    assert_eq!(state["profile_name"], "one.xml");
    assert_eq!(state["unsaved"], true);
    assert_eq!(state["run"], "stopped");
    w.finish();
}

/// R31: `run`, `paused` and `mode` of `state` are the main window's (read from
/// `backend.gremlinStarting`, `gremlinPaused` and `currentMode`). On the old code they came
/// from the engine: `run` never said "starting", and `paused` and `mode` were the engine's.
#[test]
fn the_run_fields_of_state_come_from_the_window_and_run_says_starting() {
    let w = world("ctl-state-run");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.starting) = true;
    *lock(&window.paused) = true;
    *lock(&window.mode) = "Flight".to_owned();
    let parts = Parts {
        engine,
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let state = state(&parts);
    assert_eq!(state["run"], "starting");
    assert_eq!(state["paused"], true);
    assert_eq!(state["mode"], "Flight");
    w.finish();
}

#[test]
fn an_unsaved_profile_refuses_a_load_and_nothing_loads() {
    let w = world("ctl-unsaved");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.unsaved) = true;
    let parts = Parts {
        engine,
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let file = w.dir.join("other.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let error = profile_load(&parts, &args(&file.display().to_string())).unwrap_err();
    assert_eq!(error.code, Code::NotReady);
    assert!(error.text.contains("unsaved changes"));
    assert!(!lock(&window.asked).contains(&"load_profile".to_owned()));
    w.finish();
}

#[test]
fn a_load_that_does_not_take_says_why_and_which_profile_is_open() {
    let w = world("ctl-notake");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.path) = "C:\\profiles\\before.xml".to_owned();
    *lock(&window.problem) = "The file is damaged.".to_owned();
    let parts = Parts {
        engine,
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let file = w.dir.join("bad.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let path = file.display().to_string();
    let error = profile_load(&parts, &args(&path)).unwrap_err();
    assert_eq!(error.code, Code::Failed);
    assert_eq!(
        error.text,
        format!("The profile '{path}' didn't open: The file is damaged; 'C:\\profiles\\before.xml' is still open.")
    );
    // The arguments are checked first: a relative path, a missing file.
    assert_eq!(
        profile_load(&parts, &args("rel.xml")).unwrap_err().code,
        Code::BadArgs
    );
    assert_eq!(
        profile_load(&parts, &args("C:\\nowhere\\x.xml"))
            .unwrap_err()
            .code,
        Code::NotFound
    );
    w.finish();
}

#[test]
fn paths_are_the_same_whatever_their_slashes_and_case() {
    assert!(same_path("C:/P/One.xml", "c:\\p\\one.xml"));
    assert!(!same_path("", ""));
    assert!(!same_path("C:/a.xml", "C:/b.xml"));
}

/// A window over a real `MainRun`: `activate_gremlin` is the Backend's rule, which sends the
/// Run or the Stop to the engine and records that it was asked.
struct RunWindow {
    world: crate::main_run::tests::World,
    asked: Mutex<Vec<String>>,
    /// What the toolbar's mode and the Run's copy of the profile are.
    snapshot: Mutex<Option<String>>,
    /// The Backend's Starting: a queued Run whose answer hasn't come (the answers given
    /// before it was queued).
    queued_run: Mutex<Option<crate::main_run::Mark>>,
}

impl RunWindow {
    /// Starting until the queued Run's answer came.
    fn starting(&self) -> bool {
        let mut queued = lock(&self.queued_run);
        if let Some(mark) = *queued {
            if self
                .world
                .waits
                .wait_started(mark, Duration::ZERO)
                .is_none()
            {
                return true;
            }
            *queued = None;
        }
        false
    }
}

impl Window for RunWindow {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        use gremlin_ui::backends::main_backend::RunPort;
        use gremlin_ui::main_window::backend::InputCommand;
        lock(&self.asked).push(format!("{name} {args}"));
        Ok(match name {
            "state" => json!({"starting": self.starting()}),
            "activate_gremlin" if args[0] == json!(true) => {
                let snapshot = lock(&self.snapshot)
                    .clone()
                    .unwrap_or_else(|| self.world.host.host.snapshot_text().unwrap());
                let mark = self.world.waits.mark();
                let queued = self.world.run.input_call(&InputCommand::Start {
                    snapshot,
                    mode: "Default".to_owned(),
                });
                // Refused: the Backend logs it and no answer will come (not Starting).
                *lock(&self.queued_run) = queued.is_ok().then_some(mark);
                Value::Null
            }
            "activate_gremlin" => {
                // Refused: the Backend logs it and answers so (no answer will come).
                match self.world.run.input_call(&InputCommand::Stop) {
                    Ok(()) => Value::Null,
                    Err(_) => json!({"refused": true}),
                }
            }
            other => panic!("unexpected call {other}"),
        })
    }
}

/// Runs `call` on another thread (the control API's own) while this one is the main thread.
fn on_listener_thread(
    engine: &Arc<Engine>,
    call: impl FnOnce() -> Result<Value, CallError> + Send + 'static,
) -> Result<Value, CallError> {
    let handle = std::thread::spawn(call);
    let clock = SystemClock;
    let deadline = clock.monotonic() + Duration::from_secs(30);
    while !handle.is_finished() {
        assert!(clock.monotonic() < deadline, "the call never answered");
        engine.main_thread().run_pending();
        clock.sleep(Duration::from_millis(5));
    }
    handle.join().unwrap()
}

/// Lets the held input thread go (`fill_input_queue`'s sender) and waits, bounded, until it has
/// run everything queued. `wait_input` queues a call of its own, which a queue still full
/// refuses at once, so it waits for room first.
fn open_and_wait_input(engine: &Engine, open: std::sync::mpsc::Sender<()>) -> bool {
    drop(open);
    let full = u64::try_from(gremlin_core::input_thread::QUEUE_LIMIT).unwrap();
    let clock = SystemClock;
    let deadline = clock.monotonic() + Duration::from_secs(10);
    while engine.input_queue().0 >= full && clock.monotonic() < deadline {
        clock.sleep(Duration::from_millis(5));
    }
    engine.wait_input(Duration::from_secs(10))
}

fn run_parts(tag: &str) -> (Arc<Parts>, Arc<RunWindow>) {
    let world = crate::main_run::tests::World::new(tag);
    let engine = Arc::clone(&world.engine);
    let waits = Arc::clone(&world.waits);
    let window = Arc::new(RunWindow {
        world,
        asked: Mutex::new(Vec::new()),
        snapshot: Mutex::new(None),
        queued_run: Mutex::new(None),
    });
    let parts = Arc::new(Parts {
        engine,
        window: Arc::clone(&window) as Arc<dyn Window>,
        waits,
    });
    (parts, window)
}

#[test]
fn run_start_and_stop_go_through_the_windows_activate_gremlin_and_wait_for_its_answer() {
    let (p, window) = run_parts("ctl-run");
    let engine = Arc::clone(&p.engine);
    let q = Arc::clone(&p);
    let started = on_listener_thread(&engine, move || run_set(&q, true)).unwrap();
    assert_eq!(started, json!({"run": "running"}));
    assert!(engine.run_active());
    // Asking again while it runs asks nothing of the window.
    let q = Arc::clone(&p);
    assert_eq!(
        on_listener_thread(&engine, move || run_set(&q, true)).unwrap(),
        json!({"run": "running"})
    );
    let q = Arc::clone(&p);
    let stopped = on_listener_thread(&engine, move || run_set(&q, false)).unwrap();
    assert_eq!(stopped, json!({"run": "stopped"}));
    assert!(!engine.run_active());
    let asked = lock(&window.asked).clone();
    assert_eq!(
        asked
            .iter()
            .filter(|a| a.starts_with("activate_gremlin"))
            .collect::<Vec<_>>(),
        ["activate_gremlin [true]", "activate_gremlin [false]"]
    );
}

/// A Run the input thread refused ends the call at once, as a failed start, instead of
/// waiting the whole limit for an answer that never comes. Fails on the old code: `run_send`
/// didn't look again after asking, so the call waited past the test's 30 s.
#[test]
fn a_refused_run_ends_the_call_at_once() {
    let (p, _window) = run_parts("ctl-run-refused");
    let engine = Arc::clone(&p.engine);
    let open = engine.fill_input_queue();
    let q = Arc::clone(&p);
    let error = on_listener_thread(&engine, move || run_set(&q, true)).unwrap_err();
    assert_eq!(error.code, Code::Failed);
    assert!(
        error.text.starts_with("The profile couldn't start"),
        "{}",
        error.text
    );
    assert!(open_and_wait_input(&engine, open));
    assert!(!engine.run_active());
}

/// A Stop the input thread refused ends the call at once with its own answer; the Run goes
/// on (06 section 12, question 15 a). Fails on the old code: `run_send` didn't read the
/// refusal, so the call waited past the test's 30 s for a Stop answer that never came.
#[test]
fn a_refused_stop_ends_the_call_at_once() {
    let (p, _window) = run_parts("ctl-stop-refused");
    let engine = Arc::clone(&p.engine);
    let q = Arc::clone(&p);
    assert_eq!(
        on_listener_thread(&engine, move || run_set(&q, true)).unwrap(),
        json!({"run": "running"})
    );
    let open = engine.fill_input_queue();
    let q = Arc::clone(&p);
    let error = on_listener_thread(&engine, move || run_set(&q, false)).unwrap_err();
    assert_eq!(error.code, Code::Failed);
    assert_eq!(error.text, STOP_REFUSED);
    assert!(open_and_wait_input(&engine, open));
    assert!(engine.run_active(), "the Run goes on");
    let q = Arc::clone(&p);
    assert_eq!(
        on_listener_thread(&engine, move || run_set(&q, false)).unwrap(),
        json!({"run": "stopped"})
    );
}

#[test]
fn a_run_that_does_not_start_is_the_calls_failure_with_the_programs_heading() {
    let (p, window) = run_parts("ctl-run-fails");
    *lock(&window.snapshot) = Some("<profile".to_owned());
    let engine = Arc::clone(&p.engine);
    let q = Arc::clone(&p);
    let error = on_listener_thread(&engine, move || run_set(&q, true)).unwrap_err();
    assert_eq!(error.code, Code::Failed);
    assert!(
        error.text.starts_with("The profile couldn't start: "),
        "{}",
        error.text
    );
    assert!(error.text.ends_with('.'));
    assert!(!engine.run_active());
}

#[test]
fn profile_load_reads_the_file_once_and_leaves_the_runs_copy_to_the_window() {
    let w = world("ctl-once");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.takes) = true;
    let parts = Parts {
        engine: Arc::clone(&engine),
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let file = w.dir.join("once.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let path = file.display().to_string();
    assert_eq!(
        profile_load(&parts, &args(&path)).unwrap(),
        json!({"profile": path, "load_warnings": []})
    );
    // The engine did not read the file itself (its own `profile.load` would have set this).
    assert_eq!(engine.state()["profile"], "");
    w.finish();
}

/// The real `profile.load` answers what the read noted in `load_warnings`, as `profile.import`
/// does. Fails on the old code: the answer was `{"profile"}` alone, so a file whose characters
/// were replaced opened with no word to the caller.
#[test]
fn profile_load_says_what_the_read_noted_in_load_warnings() {
    let w = world("ctl-warnings");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.takes) = true;
    let sentence = gremlin_core::error::CHARACTERS_REPLACED_SENTENCE;
    *lock(&window.warnings) = vec![sentence.to_owned()];
    let parts = Parts {
        engine,
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let file = w.dir.join("warn.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let path = file.display().to_string();
    assert_eq!(
        profile_load(&parts, &args(&path)).unwrap(),
        json!({"profile": path, "load_warnings": [sentence]})
    );
    w.finish();
}

/// A failed `load_warnings` call counts as "no warnings": a profile that opened never answers
/// `failed`, and `load_warnings` is an empty list, never missing (13 S72). Fails on the old
/// code: the key was left out when there was nothing to say (the first test above too).
#[test]
fn a_failed_load_warnings_call_does_not_fail_an_opened_profile() {
    let w = world("ctl-warnings-fail");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.takes) = true;
    *lock(&window.warnings_fail) = true;
    let parts = Parts {
        engine,
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let file = w.dir.join("warnfail.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let path = file.display().to_string();
    assert_eq!(
        profile_load(&parts, &args(&path)).unwrap(),
        json!({"profile": path, "load_warnings": []})
    );
    w.finish();
}

/// A window thread that runs each posted job at once (from another thread: never "main").
struct Answers;

impl MainThread for Answers {
    fn is_main(&self) -> bool {
        false
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

/// A window thread that never gets to its jobs (a busy or frozen one).
#[derive(Default)]
struct Frozen(Mutex<Vec<Box<dyn FnOnce() + Send>>>);

impl MainThread for Frozen {
    fn is_main(&self) -> bool {
        false
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        lock(&self.0).push(job);
    }
}

/// 01 S254: Save Diagnostics' Running now reads `state` from any thread. The window's own fields
/// (profile, title, unsaved, run, paused, mode) come through one hop to the window's thread;
/// a window thread that doesn't answer within the limit leaves the engine's own five facts with
/// the reason (REVIEW-DIAG3 3: no nulls over what the engine knew) and `unsaved` null (only the
/// window knows it; REVIEW-DIAG4 4), and the engine's part and how the previous run ended are
/// there either way. Fails on the old code: there was no `state_now`, so the Running now file
/// had the engine's part only (it doesn't compile there); the code before REVIEW-DIAG3 3 wrote
/// null over the engine's facts, and the code before REVIEW-DIAG4 4 gave the engine's `unsaved`
/// (always false) as a fact.
#[test]
fn the_running_now_state_reads_the_windows_fields_through_a_bounded_hop() {
    let w = world("ctl-state-now");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.path) = "C:\\profiles\\one.xml".to_owned();
    *lock(&window.unsaved) = true;
    *lock(&window.mode) = "Flight".to_owned();
    let limit = Duration::from_millis(50);
    let answered = state_now(
        Arc::clone(&engine),
        Some(window.clone() as Arc<dyn Window>),
        &Answers,
        limit,
    );
    assert_eq!(answered["profile"], "C:\\profiles\\one.xml", "{answered}");
    assert_eq!(answered["profile_name"], "one.xml");
    assert_eq!(answered["unsaved"], true);
    assert_eq!(answered["run"], "stopped");
    assert_eq!(answered["mode"], "Flight");
    assert!(answered.get("window_error").is_none(), "{answered}");
    assert!(answered.get("previous_exit").is_some(), "{answered}");
    let frozen = Frozen::default();
    let late = state_now(
        Arc::clone(&engine),
        Some(window as Arc<dyn Window>),
        &frozen,
        limit,
    );
    let own = engine.state();
    for field in ["profile", "profile_name", "run", "paused", "mode"] {
        assert!(!own[field].is_null(), "{field}: {own}");
        assert_eq!(late[field], own[field], "{field}: {late}");
    }
    assert!(
        late["unsaved"].is_null(),
        "not known without the window: {late}"
    );
    assert_ne!(late["profile"], "C:\\profiles\\one.xml", "{late}");
    assert_eq!(
        late["window_error"], "The window's own facts took over 0.05 s and wasn't done.",
        "{late}"
    );
    assert_eq!(late["api_version"], engine.state()["api_version"]);
    assert!(late.get("previous_exit").is_some(), "{late}");
    let none = state_now(Arc::clone(&engine), None, &Answers, limit);
    assert_eq!(none["window_error"], "The main window isn't built yet.");
    assert!(none["unsaved"].is_null(), "{none}");
    w.finish();
}

/// 13 S185, 16 S305: a profile in the old layout answers `failed` with exactly the sentence, opens
/// nothing and asks the window for nothing (so no update window). Fails on the old code: the
/// answer was the longer "didn't open: ..." text, after the window had been asked to load it.
#[test]
fn profile_load_of_an_old_file_answers_failed_with_the_sentence_and_opens_no_window() {
    let w = world("ctl-oldlayout");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    let parts = Parts {
        engine,
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let file = w.dir.join("old.xml");
    std::fs::write(
        &file,
        include_str!("../../../../core/src/converter/testdata/raw_xml_v16.xml"),
    )
    .unwrap();
    let error = profile_load(&parts, &args(&file.display().to_string())).unwrap_err();
    assert_eq!(error.code, Code::Failed);
    assert_eq!(
        error.text,
        "This file uses the old layout. Update it to open it."
    );
    assert!(
        lock(&window.asked).is_empty(),
        "the window was asked for {:?}",
        lock(&window.asked)
    );
    w.finish();
}

/// `profile.load` works out Health for the new profile before it answers, so `health.list` or
/// `state` read straight after it give the new count (13 S72). Fails on the old code: the answer
/// came while the profile notice's rebuild still waited, so the open rows were the old profile's.
#[test]
fn profile_load_settles_health_before_it_answers() {
    use crate::main_health::tests::{pending_notice_over, FakeFacts};
    let w = world("ctl-health");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.takes) = true;
    let parts = Parts {
        engine,
        window: window.clone(),
        waits: crate::main_run::program_waits(),
    };
    let facts = FakeFacts::new(true);
    let (made, open_new_profile) = pending_notice_over(&facts);
    crate::main_health::set_test_program_health(Some(Arc::clone(&made.count)));
    open_new_profile();
    let file = w.dir.join("health.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let path = file.display().to_string();
    let answer = profile_load(&parts, &args(&path));
    crate::main_health::set_test_program_health(None);
    answer.unwrap();
    // Read the index's rows, not `count()` (which settles itself): they are already the new ones.
    assert!(made.index.rows().iter().any(|row| row.source == "open"));
    w.finish();
}
