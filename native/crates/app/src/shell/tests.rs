// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/shell_expected.json` (made by the earlier
//! program), over fakes: nothing here shows a box, closes
//! a process, takes the real lock or touches the real user folder.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ::log::Level;
use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use super::dialogs::{self, SecondChoice};
use super::instance::{check_second_copy, InstanceCheck};
use super::startup::{self, RestartCommand};
use super::{
    qt_log, quit, Program, ShellOs, StartupError, FAILED_START_THREADS_LIMIT, THREADS_LIMIT,
};

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/shell_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

fn pids(value: &Value) -> Vec<u32> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| u32::try_from(v.as_u64().unwrap()).unwrap())
        .collect()
}

fn temp_folder(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("gremlin_shell_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

// ---- display scaling and off-screen -----------------------------------------------------

#[test]
fn the_scaling_pre_read_matches_python() {
    let g = golden();
    for case in g["scaling"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let root = temp_folder(&format!("scaling_{}", name.replace(' ', "_")));
        let folder = root.join("Gremlin Platforms");
        std::fs::create_dir_all(&folder).unwrap();
        if let Some(text) = case["text"].as_str() {
            std::fs::write(folder.join("configuration.json"), text).unwrap();
        }
        assert_eq!(
            startup::windows_scaling_disabled(Some(root.as_os_str())),
            case["disabled"].as_bool().unwrap(),
            "{name}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    // No profile folder at all: scaling stays on (01 S2).
    assert!(!startup::windows_scaling_disabled(None));
    assert!(!startup::windows_scaling_disabled(Some(
        std::ffi::OsStr::new("")
    )));
}

#[test]
fn off_screen_is_decided_the_way_python_decides_it() {
    let g = golden();
    for case in g["off_screen"].as_array().unwrap() {
        let argv = strings(&case["argv"]);
        let env = case["env"].as_str().unwrap();
        assert_eq!(
            startup::running_offscreen(&argv, Some(env), None),
            case["off_screen"].as_bool().unwrap(),
            "{argv:?} {env:?}"
        );
    }
    // Once Qt runs, the platform it started on decides (01 S22).
    assert!(startup::running_offscreen(
        &[],
        Some("windows"),
        Some("offscreen")
    ));
    assert!(!startup::running_offscreen(
        &[],
        Some("offscreen"),
        Some("windows")
    ));
}

#[test]
fn a_restart_gives_the_launch_scaling_back_and_keeps_the_arguments() {
    let argv: Vec<String> = ["gremlin_platforms.exe", "--profile", "a b.xml"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let exe = Path::new("C:/Program Files/Gremlin/gremlin_platforms.exe");
    let command = startup::restart_command(&argv, exe, Some("2"));
    assert_eq!(command.program, exe);
    assert_eq!(command.args, ["--profile", "a b.xml"]);
    assert_eq!(command.working_dir, Path::new("C:/Program Files/Gremlin"));
    assert_eq!(command.highdpi_scaling.as_deref(), Some("2"));
    assert_eq!(
        startup::restart_command(&argv, exe, None).highdpi_scaling,
        None
    );
    assert_eq!(
        startup::restart_message(&command),
        "Restarting: C:/Program Files/Gremlin/gremlin_platforms.exe ['--profile', 'a b.xml']"
    );
}

// ---- the boxes ----------------------------------------------------------------------------

/// A `ShellOs` that records instead of showing or ending anything.
#[derive(Default)]
struct FakeOs {
    boxes: RefCell<Vec<(String, String, u32)>>,
    logs: RefCell<Vec<(Level, String)>>,
    answer: RefCell<i32>,
    ended: RefCell<Vec<u32>>,
}

impl ShellOs for FakeOs {
    fn message_box(&self, text: &str, title: &str, flags: u32) -> i32 {
        self.boxes
            .borrow_mut()
            .push((text.to_owned(), title.to_owned(), flags));
        *self.answer.borrow()
    }

    fn end_at_once(&self, code: u32) {
        self.ended.borrow_mut().push(code);
    }

    fn exit_process(&self, _code: i32) {}

    fn log(&self, level: Level, text: &str) {
        self.logs.borrow_mut().push((level, text.to_owned()));
    }
}

#[test]
fn the_second_copy_question_reads_as_python_did() {
    let g = golden();
    for case in g["dialogs"]["second_copy"].as_array().unwrap() {
        let windows = strings(&case["windows"]);
        let ids = pids(&case["pids"]);
        let lock_held = case["lock_held"].as_bool().unwrap();
        let not_closed = case["not_closed"].as_bool().unwrap();
        assert_eq!(
            dialogs::second_instance_text(lock_held, &windows, &ids, not_closed),
            case["text"].as_str().unwrap()
        );
        for (code, name) in case["answers"].as_object().unwrap() {
            let os = FakeOs::default();
            *os.answer.borrow_mut() = code.parse().unwrap();
            let choice =
                dialogs::confirm_second_instance(&os, false, lock_held, &windows, &ids, not_closed);
            assert_eq!(choice.name(), name.as_str().unwrap(), "answer {code}");
            let boxes = os.boxes.borrow();
            assert_eq!(boxes[0].1, case["title"].as_str().unwrap());
            assert_eq!(u64::from(boxes[0].2), case["flags"].as_u64().unwrap());
        }
    }
}

#[test]
fn could_not_start_reads_as_python_did() {
    let g = golden();
    for case in g["dialogs"]["could_not_start"].as_array().unwrap() {
        let os = FakeOs::default();
        dialogs::tell_could_not_start(
            &os,
            false,
            case["summary"].as_str().unwrap(),
            case["details"].as_str().unwrap(),
            "C:\\Users\\x\\Gremlin Platforms\\logs",
        );
        let boxes = os.boxes.borrow();
        assert_eq!(
            boxes[0].0,
            case["text"].as_str().unwrap(),
            "{}",
            case["summary"]
        );
        assert_eq!(boxes[0].1, case["title"].as_str().unwrap());
        assert_eq!(u64::from(boxes[0].2), case["flags"].as_u64().unwrap());
    }
    for case in g["dialogs"]["failure_log"].as_array().unwrap() {
        assert_eq!(
            dialogs::start_failure_message(
                case["summary"].as_str().unwrap(),
                case["details"].as_str().unwrap()
            ),
            case["message"].as_str().unwrap()
        );
    }
}

#[test]
fn off_screen_no_box_is_shown_and_the_answer_is_cancel() {
    let os = FakeOs::default();
    *os.answer.borrow_mut() = 6;
    let answer = dialogs::message_box(&os, true, "text", "Title", 0x33);
    assert_eq!(answer, 2);
    assert!(os.boxes.borrow().is_empty());
    assert_eq!(
        os.logs.borrow()[0],
        (
            Level::Warn,
            "Message box not shown (off-screen): Title: text".to_owned()
        )
    );
    assert_eq!(
        dialogs::confirm_second_instance(&os, true, true, &[], &[3], false),
        SecondChoice::Quit
    );
}

// ---- the second-copy flow --------------------------------------------------------------

/// A scripted check: the same scripts the earlier run was given.
struct Scripted {
    locks: VecDeque<Option<String>>,
    titles: Vec<String>,
    pid_lists: VecDeque<Vec<u32>>,
    answers: VecDeque<String>,
    calls: Vec<Value>,
    logs: Vec<String>,
}

impl InstanceCheck for Scripted {
    type Lock = String;

    fn acquire_lock(&mut self) -> Option<String> {
        let value = self.locks.pop_front().unwrap();
        self.calls.push(json!(["acquire", value]));
        value
    }

    fn window_titles(&mut self) -> Vec<String> {
        self.calls.push(json!(["windows", self.titles]));
        self.titles.clone()
    }

    fn other_pids(&mut self) -> Vec<u32> {
        let value = if self.pid_lists.len() > 1 {
            self.pid_lists.pop_front().unwrap()
        } else {
            self.pid_lists[0].clone()
        };
        self.calls.push(json!(["pids", value]));
        value
    }

    fn confirm(
        &mut self,
        lock_held: bool,
        windows: &[String],
        pids: &[u32],
        not_closed: bool,
    ) -> SecondChoice {
        let answer = self.answers.pop_front().unwrap();
        self.calls.push(json!([
            "confirm", lock_held, windows, pids, not_closed, answer
        ]));
        match answer.as_str() {
            "quit" => SecondChoice::Quit,
            "continue" => SecondChoice::Continue,
            _ => SecondChoice::CloseOthers,
        }
    }

    fn terminate(&mut self, pids: &[u32]) {
        self.calls.push(json!(["terminate", pids]));
    }

    fn log(&mut self, _level: Level, text: &str) {
        self.logs.push(text.to_owned());
    }
}

#[test]
fn the_second_copy_flow_makes_the_same_calls_as_python() {
    let g = golden();
    for case in g["second_copy"].as_array().unwrap() {
        let script = &case["script"];
        let mut host = Scripted {
            locks: script["locks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().map(str::to_owned))
                .collect(),
            titles: strings(&script["titles"]),
            pid_lists: script["pids"]
                .as_array()
                .unwrap()
                .iter()
                .map(pids)
                .collect(),
            answers: strings(&script["answers"]).into(),
            calls: Vec::new(),
            logs: Vec::new(),
        };
        let (lock, start) = check_second_copy(&mut host, false);
        let name = case["name"].as_str().unwrap();
        assert_eq!(Value::Array(host.calls.clone()), case["calls"], "{name}");
        assert_eq!(
            lock.map_or(Value::Null, Value::String),
            case["lock"],
            "{name}"
        );
        assert_eq!(start, case["start"].as_bool().unwrap(), "{name}");
    }
}

#[test]
fn test_mode_runs_no_check_at_all() {
    let g = golden();
    let mut host = Scripted {
        locks: VecDeque::new(),
        titles: Vec::new(),
        pid_lists: VecDeque::from([vec![]]),
        answers: VecDeque::new(),
        calls: Vec::new(),
        logs: Vec::new(),
    };
    let (lock, start) = check_second_copy(&mut host, true);
    assert!(lock.is_none() && start);
    assert!(host.calls.is_empty(), "no lock, no scan, no question");
    assert_eq!(
        host.logs,
        [g["second_copy_test_mode"]["message"].as_str().unwrap()]
    );
}

// ---- the program: start and quit over a recorder ----------------------------------------

/// What the earlier run was told to do (the golden case's keys).
#[derive(Default, Clone)]
struct Case {
    cancel: bool,
    early_failure: bool,
    app_error: Option<&'static str>,
    restart: bool,
    installing: bool,
    launch_scaling: Option<String>,
}

#[derive(Default)]
struct Trace {
    steps: Vec<String>,
    messages: Vec<String>,
}

struct FakeLock(Arc<Mutex<Trace>>);

impl Drop for FakeLock {
    fn drop(&mut self) {
        lock(&self.0).steps.push("instance lock unlock".to_owned());
    }
}

struct FakeProgram {
    case: Case,
    trace: Arc<Mutex<Trace>>,
    cleanup_done: bool,
    clock: VirtualClock,
    /// Set by a test of the guard: what `release_qt` does while the clock runs.
    stall_release_for: Option<Duration>,
    off_screen: bool,
}

impl FakeProgram {
    fn new(case: Case) -> Self {
        Self {
            case,
            trace: Arc::new(Mutex::new(Trace::default())),
            cleanup_done: false,
            clock: VirtualClock::starting_now(),
            stall_release_for: None,
            off_screen: false,
        }
    }

    fn step(&self, name: &str) {
        lock(&self.trace).steps.push(name.to_owned());
    }

    fn steps(&self) -> Vec<String> {
        lock(&self.trace).steps.clone()
    }
}

impl ShellOs for FakeProgram {
    fn message_box(&self, text: &str, _title: &str, _flags: u32) -> i32 {
        if text.starts_with("Gremlin-Platforms could not start") {
            self.step("could-not-start box");
        }
        2
    }

    fn end_at_once(&self, code: u32) {
        self.step(&format!("end at once {code}"));
    }

    fn exit_process(&self, code: i32) {
        self.step(&format!("process exit {code}"));
    }

    fn log(&self, _level: Level, text: &str) {
        let mut trace = lock(&self.trace);
        if !text.starts_with("Could not start ") && text.contains('\n') {
            trace.steps.push("log start failure".to_owned());
        }
        trace.messages.push(text.to_owned());
    }
}

impl Program for FakeProgram {
    type Lock = FakeLock;
    type App = ();

    fn off_screen(&self) -> bool {
        self.off_screen
    }

    fn logs_folder(&self) -> String {
        "C:\\logs".to_owned()
    }

    fn early_failure(&mut self) -> Option<StartupError> {
        self.case
            .early_failure
            .then(|| StartupError::new("ImportError: x", "tb"))
    }

    fn no_hooks_off_screen(&mut self) {
        self.step("no hooks off-screen");
    }

    fn check_second_copy(&mut self) -> (Option<FakeLock>, bool) {
        self.step("second-copy check");
        if self.case.cancel {
            return (None, false);
        }
        (Some(FakeLock(Arc::clone(&self.trace))), true)
    }

    fn install_qt_log(&mut self) -> Result<(), String> {
        self.step("qt.log install");
        Ok(())
    }

    fn build_app(&mut self) -> Result<(), StartupError> {
        self.step("app built");
        match self.case.app_error {
            Some("startup") => Err(StartupError::new(
                "The main window couldn't load.",
                "qml error",
            )),
            Some(_) => Err(StartupError::new("KeyError: 'boom'", "trace")),
            None => Ok(()),
        }
    }

    fn start_osc_discovery(&mut self) -> Result<(), String> {
        self.step("osc discovery start");
        Ok(())
    }

    fn open_osc_always(&mut self) -> Result<(), String> {
        self.step("osc open always");
        Ok(())
    }

    fn start_screen_saver_mode(&mut self) -> Result<(), String> {
        self.step("screen saver mode start");
        Ok(())
    }

    fn start_control_api(&mut self) -> Result<(), String> {
        // The window calls attach first, then the program starts the pipe: two steps, one failure
        // message between them.
        self.step("control api attach");
        self.step("control api start");
        Ok(())
    }

    fn exec(&mut self, _app: &mut ()) {
        self.step("event loop");
    }

    fn close_photo_maker(&mut self, _app: &mut ()) {
        self.step("close photo maker");
    }

    fn release_tray(&mut self, _app: &mut ()) {
        self.step("release tray");
    }

    fn shutdown_cleanup(&mut self) {
        if !std::mem::replace(&mut self.cleanup_done, true) {
            self.step("shutdown cleanup (S3-S13)");
        }
    }

    fn threads_shutdown(&mut self, limit: Duration) {
        let text = if limit == THREADS_LIMIT {
            "threads shutdown None".to_owned()
        } else {
            assert_eq!(limit, FAILED_START_THREADS_LIMIT);
            "threads shutdown 1.0".to_owned()
        };
        self.step(&text);
    }

    fn flush_deferred_writes(&mut self) {
        self.step("flush deferred writes");
    }

    fn history_close(&mut self) {
        self.step("history close");
    }

    fn start_pending_install(&mut self, _app: &mut ()) -> bool {
        self.step("start pending installer");
        self.case.installing
    }

    fn restart_requested(&mut self, _app: &mut ()) -> bool {
        self.case.restart
    }

    fn restart_command(&mut self) -> RestartCommand {
        self.step("restart command");
        startup::restart_command(
            &["prog.exe".to_owned(), "--x".to_owned()],
            Path::new("prog.exe"),
            self.case.launch_scaling.as_deref(),
        )
    }

    fn restart(&mut self, restart: &RestartCommand) {
        let value = restart
            .highdpi_scaling
            .as_ref()
            .map_or("None".to_owned(), |v| format!("'{v}'"));
        self.step(&format!("restart start: highdpi={value}"));
    }

    fn release_timeout_action(&self, limit: Duration) -> Box<dyn FnOnce() + Send> {
        let trace = Arc::clone(&self.trace);
        Box::new(move || {
            let mut trace = lock(&trace);
            trace.messages.push(quit::release_timed_out_message(limit));
            trace.steps.push("guard: logging shutdown".to_owned());
            trace.steps.push("guard: end at once 0".to_owned());
        })
    }

    fn release_qt(&mut self, _app: &mut ()) {
        self.step("release qt");
        if let Some(stall) = self.stall_release_for {
            // The clock moves past the guard while the tear-down is stuck.
            self.clock.step(stall);
        }
    }

    fn shutdown_logging(&mut self) {
        self.step("logging shutdown");
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::new(self.clock.clone())
    }
}

/// The earlier run's step names, made into what the Rust program takes: the quit slots S1
/// and S2 come with `aboutToQuit` (the earlier fake loop never emitted it).
fn expected_steps(case: &Value, about_to_quit: &Value) -> Vec<String> {
    let mut steps = Vec::new();
    for step in strings(&case["steps"]) {
        if step == "shutdown cleanup (S3-S13)" {
            for slot in strings(&about_to_quit["when_the_main_window_loaded"]) {
                match slot.as_str() {
                    "rust_install.close_device_photo_maker" => {
                        steps.push("close photo maker".to_owned());
                    }
                    "rust_install.release_system_tray" => steps.push("release tray".to_owned()),
                    "shutdown_cleanup" => steps.push(step.clone()),
                    other => panic!("an unknown quit slot {other}"),
                }
            }
        } else {
            steps.push(step);
        }
    }
    steps
}

fn case_of(entry: &Value) -> Case {
    let c = &entry["case"];
    Case {
        cancel: c["cancel"].as_bool().unwrap_or(false),
        early_failure: !c["startup_failure"].is_null(),
        app_error: match c["app_error"].as_str() {
            Some("startup") => Some("startup"),
            Some(_) => Some("other"),
            None => None,
        },
        restart: c["restart"].as_bool().unwrap_or(false),
        installing: c["installing"].as_bool().unwrap_or(false),
        launch_scaling: c["launch_scaling"].as_str().map(str::to_owned),
    }
}

#[test]
fn main_takes_the_steps_of_python_in_the_same_order() {
    let g = golden();
    for entry in g["main_order"].as_array().unwrap() {
        let name = entry["name"].as_str().unwrap();
        let mut program = FakeProgram::new(case_of(entry));
        let code = startup::run(&mut program);
        assert_eq!(
            program.steps(),
            expected_steps(entry, &g["about_to_quit"]),
            "{name}"
        );
        let wanted = match entry["result"].as_str() {
            Some(text) => text.trim_start_matches("exit ").parse::<i32>().unwrap(),
            None => i32::try_from(entry["result"].as_i64().unwrap()).unwrap(),
        };
        assert_eq!(code, wanted, "{name}");
        let said: Vec<String> = lock(&program.trace)
            .messages
            .iter()
            .filter(|m| m.starts_with("Terminating") || m.starts_with("Restarting"))
            .cloned()
            .collect();
        assert_eq!(said, strings(&entry["messages"]), "{name}");
    }
}

#[test]
fn the_quit_slots_are_connected_in_python_order() {
    let g = golden();
    let normal = strings(&g["about_to_quit"]["when_the_main_window_loaded"]);
    assert_eq!(
        normal,
        [
            "rust_install.close_device_photo_maker",
            "rust_install.release_system_tray",
            "shutdown_cleanup"
        ]
    );
    // The quit helper takes S1, S2, S3-S13 in that order, and a second shutdown_cleanup
    // (S15) does nothing.
    let mut program = FakeProgram::new(Case::default());
    quit::about_to_quit(&mut program, &mut ());
    program.shutdown_cleanup();
    assert_eq!(
        program.steps(),
        [
            "close photo maker",
            "release tray",
            "shutdown cleanup (S3-S13)"
        ]
    );
}

#[test]
fn a_stuck_qt_tear_down_ends_the_process_after_three_seconds() {
    let mut program = FakeProgram::new(Case::default());
    program.stall_release_for = Some(quit::RELEASE_LIMIT);
    quit::release_qt(&mut program, &mut (), quit::RELEASE_LIMIT);
    let trace = lock(&program.trace);
    assert_eq!(
        trace.steps,
        [
            "release qt",
            "guard: logging shutdown",
            "guard: end at once 0"
        ]
    );
    assert_eq!(
        trace.messages,
        ["Releasing Qt took over 3 s; ending anyway"]
    );
}

#[test]
fn a_quick_qt_tear_down_cancels_the_guard() {
    let mut program = FakeProgram::new(Case::default());
    quit::release_qt(&mut program, &mut (), quit::RELEASE_LIMIT);
    // Past the limit now: the cancelled guard stays quiet.
    program.clock.step(Duration::from_secs(10));
    assert_eq!(program.steps(), ["release qt"]);
}

struct Release(Vec<&'static str>);

impl quit::QtRelease for Release {
    fn hide_and_destroy_windows(&mut self) {
        self.0.push("windows");
    }
    fn delete_engine_later(&mut self) {
        self.0.push("engine");
    }
    fn send_deferred_deletes(&mut self) {
        self.0.push("deferred deletes");
    }
    fn shutdown_application(&mut self) {
        self.0.push("application");
    }
}

#[test]
fn qt_is_released_windows_first_application_last() {
    let mut qt = Release(Vec::new());
    quit::release_steps(&mut qt);
    assert_eq!(
        qt.0,
        ["windows", "engine", "deferred deletes", "application"]
    );
}

#[test]
fn a_quit_requested_during_start_up_runs_the_quit_steps_in_order() {
    // The quit steps never depend on how far the start got: a cancelled start ends with
    // no quit step, and a failed build takes the failure path (no event loop).
    for (cancel, app_error, wanted) in [
        (true, None, vec!["no hooks off-screen", "second-copy check"]),
        (
            false,
            Some("startup"),
            vec![
                "no hooks off-screen",
                "second-copy check",
                "qt.log install",
                "app built",
                "log start failure",
                "could-not-start box",
                "flush deferred writes",
                "threads shutdown 1.0",
                "logging shutdown",
                "end at once 1",
            ],
        ),
    ] {
        let mut program = FakeProgram::new(Case {
            cancel,
            app_error,
            ..Case::default()
        });
        startup::run(&mut program);
        assert_eq!(program.steps(), wanted);
    }
}

// ---- qt.log -------------------------------------------------------------------------------

fn stamp_text(clock: &dyn Clock) -> String {
    gremlin_core::log::format_line(clock.now(), Level::Info, "")[..19].to_owned()
}

fn run_qt_log(tag: &str, chunks: &[Vec<u8>]) -> (String, String) {
    let folder = temp_folder(tag);
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let limits = gremlin_core::log_file::limits::fixed(gremlin_core::log_file::Limits::DEFAULT);
    let mut log = qt_log::QtLog::open(&folder, limits, Arc::clone(&clock));
    for chunk in chunks {
        log.write_chunk(chunk);
    }
    log.finish();
    let text = std::fs::read_to_string(folder.join(qt_log::NAME)).unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    (text, stamp_text(clock.as_ref()))
}

/// The golden file's time replaced by this run's.
fn with_stamp(golden_text: &str, stamp: &str) -> String {
    golden_text.replace("2026-12-12 09:30:05", stamp)
}

#[test]
fn qt_log_files_match_python() {
    let g = golden();
    let q = &g["qt_log"];
    assert_eq!(q["marker"].as_str().unwrap(), qt_log::MARKER);
    assert_eq!(q["name"].as_str().unwrap(), qt_log::NAME);
    for (i, case) in q["messages"].as_array().unwrap().iter().enumerate() {
        let chunks: Vec<Vec<u8>> = strings(&case["messages"])
            .iter()
            .map(|m| format!("{m}\n").into_bytes())
            .collect();
        let (text, stamp) = run_qt_log(&format!("qtlog_{i}"), &chunks);
        assert_eq!(
            text,
            with_stamp(case["file"].as_str().unwrap(), &stamp),
            "{}",
            case["name"]
        );
    }
    let (text, stamp) = run_qt_log("qtlog_cr", &[b"one\r\n".to_vec(), b"two\r\n".to_vec()]);
    assert_eq!(
        text,
        with_stamp(q["carriage_returns"].as_str().unwrap(), &stamp)
    );
    let (text, stamp) = run_qt_log(
        "qtlog_partial",
        &[b"done\n".to_vec(), b"no newline at the end".to_vec()],
    );
    assert_eq!(
        text,
        with_stamp(q["unfinished_last_line"].as_str().unwrap(), &stamp)
    );
}

/// 01 S101, S249: qt.log rotates while it is written, at the size and number of older copies
/// asked at each write, and no line is cut or lost (the session cap and its "full" line are
/// gone). Fails on the old code: qt.log moved aside only at start and then grew to the 5 MB
/// session cap (`QtLog::open` took the cap and a fixed start limit).
#[test]
fn qt_log_rotates_while_written_at_the_log_settings() {
    use gremlin_core::log_file::{copies, numbered, Limits};
    use std::sync::atomic::{AtomicU64, Ordering};
    let folder = temp_folder("qtlog_rotates");
    let path = folder.join(qt_log::NAME);
    std::fs::write(&path, b"old run\n").unwrap();
    let size = Arc::new(AtomicU64::new(100));
    let asked = Arc::clone(&size);
    let limits = Arc::new(move || Limits {
        max_bytes: asked.load(Ordering::SeqCst),
        copies: 2,
    });
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let mut log = qt_log::QtLog::open(&folder, limits, Arc::clone(&clock));
    // At start a leftover qt.log is left as it is: not moved aside, not cut (01 S101; it
    // rotates at its first write over the size). Fails on code that rotates at start.
    assert_eq!(std::fs::read(&path).unwrap(), b"old run\n");
    assert!(copies(&path).is_empty());
    // Each line is the 20-character stamp, 23 characters and the newline: 44 bytes, so two
    // lines fit in 100 bytes.
    for n in 0..9 {
        log.write_chunk(format!("qml: message number {n:>3}\n").as_bytes());
    }
    log.finish();
    assert_eq!(copies(&path), [numbered(&path, 1), numbered(&path, 2)]);
    for file in [path.clone(), numbered(&path, 1), numbered(&path, 2)] {
        let len = std::fs::metadata(&file).unwrap().len();
        assert!(len <= 100, "{} is {len} bytes", file.display());
    }
    // The newest lines are all there, in order, and none is cut.
    let text = std::fs::read_to_string(&path).unwrap();
    let older = std::fs::read_to_string(numbered(&path, 1)).unwrap();
    assert!(text.ends_with("qml: message number   8\n"), "{text}");
    assert!(older.ends_with("qml: message number   7\n"), "{older}");
    assert!(text.lines().chain(older.lines()).all(|l| l.len() == 43));
    assert!(!text.contains("full for this session"));
    // A larger size applies at the next write.
    size.store(10_000, Ordering::SeqCst);
    let before = std::fs::read(numbered(&path, 1)).unwrap();
    log.write_chunk(b"qml: one more line here\n");
    assert_eq!(std::fs::read(numbered(&path, 1)).unwrap(), before);
    let _ = std::fs::remove_dir_all(&folder);
}

/// 01 S101, S249: qt.log that couldn't be opened again after a rotation is opened at the next
/// write. Fails on the old code: one refused open left qt.log dark for the rest of the run.
#[test]
fn qt_log_that_couldnt_be_opened_after_a_rotation_is_opened_at_the_next_write() {
    use gremlin_core::log_file::{limits, Limits};
    let folder = temp_folder("qtlog_reopen");
    let path = folder.join(qt_log::NAME);
    let limits = limits::fixed(Limits {
        max_bytes: 60,
        copies: 1,
    });
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let mut log = qt_log::QtLog::open(&folder, limits, clock);
    log.write_chunk(b"qml: the first message\n");
    // The folder goes: the rotation at the next write has nothing to move, and the file
    // can't be opened again.
    assert!(
        std::fs::remove_dir_all(&folder).is_ok(),
        "the folder could go"
    );
    log.write_chunk(b"qml: written while the folder is gone\n");
    std::fs::create_dir_all(&folder).unwrap();
    log.write_chunk(b"qml: back\n");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(text.ends_with("qml: back\n"), "{text:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_message_with_several_lines_is_stamped_per_line() {
    let (text, stamp) = run_qt_log("qtlog_multi", &[b"first\nsecond\n".to_vec()]);
    assert_eq!(text, format!("{stamp} first\n{stamp} second\n"));
}

// ---- races: the lock while one copy quits and another starts ------------------------------

/// The check over the real lock file in a temporary folder and a virtual clock, with no
/// other copy's windows (nothing of this PC is scanned) and a scripted answer.
struct RealLockHost {
    path: PathBuf,
    clock: VirtualClock,
    answer: SecondChoice,
    asked: Arc<Mutex<Vec<bool>>>,
}

impl InstanceCheck for RealLockHost {
    type Lock = gremlin_os_win::instance_win::InstanceLock;

    fn acquire_lock(&mut self) -> Option<Self::Lock> {
        gremlin_os_win::instance_win::InstanceLock::try_lock(
            &self.path,
            gremlin_os_win::instance_win::LOCK_WAIT,
            &self.clock,
        )
    }

    fn window_titles(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn other_pids(&mut self) -> Vec<u32> {
        vec![4242]
    }

    fn confirm(&mut self, lock_held: bool, _w: &[String], _p: &[u32], _n: bool) -> SecondChoice {
        lock(&self.asked).push(lock_held);
        self.answer
    }

    fn terminate(&mut self, _pids: &[u32]) {}

    fn log(&mut self, _level: Level, _text: &str) {}
}

/// Runs the check of a second copy while a first copy holds the lock: waits (bounded) until
/// the second is sleeping between its tries, then lets `first` act, then lets time pass.
fn second_copy_starts_while_first(
    tag: &str,
    first: impl FnOnce(
        gremlin_os_win::instance_win::InstanceLock,
    ) -> Option<gremlin_os_win::instance_win::InstanceLock>,
    answer: SecondChoice,
) -> (bool, bool, Vec<bool>) {
    let folder = temp_folder(tag);
    let path = folder.join("gremlin.lock");
    let held = gremlin_os_win::instance_win::InstanceLock::try_lock(
        &path,
        Duration::ZERO,
        &VirtualClock::starting_now(),
    )
    .expect("the first copy's lock");
    let clock = VirtualClock::starting_now();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mut host = RealLockHost {
        path: path.clone(),
        clock: clock.clone(),
        answer,
        asked: Arc::clone(&asked),
    };
    let second = std::thread::Builder::new()
        .name("second-copy".to_owned())
        .spawn(move || {
            let (lock, start) = check_second_copy(&mut host, false);
            (lock.is_some(), start)
        })
        .unwrap();
    let real = gremlin_core::clock::SystemClock;
    let began = real.monotonic();
    while clock.sleeping() == 0 {
        assert!(
            real.monotonic() - began < Duration::from_secs(20),
            "the second copy never waited"
        );
        real.sleep(Duration::from_millis(2));
    }
    // The first copy is quitting: it acts while the second sleeps between its tries.
    let keep = first(held);
    while !second.is_finished() {
        assert!(
            real.monotonic() - began < Duration::from_secs(20),
            "the check never ended"
        );
        if clock.sleeping() > 0 {
            clock.step(Duration::from_millis(100));
        } else {
            real.sleep(Duration::from_millis(2));
        }
    }
    let (got_lock, start) = second.join().unwrap();
    let asked = lock(&asked).clone();
    drop(keep);
    let _ = std::fs::remove_dir_all(&folder);
    (got_lock, start, asked)
}

#[test]
fn a_copy_starting_while_the_first_quits_takes_the_lock_without_asking() {
    // The first copy's quit releases its lock (S20) during the second's wait.
    let (got_lock, start, asked) = second_copy_starts_while_first(
        "race_quits",
        |lock| {
            lock.unlock();
            None
        },
        SecondChoice::Quit,
    );
    assert!(got_lock && start, "the second copy starts with the lock");
    assert!(asked.is_empty(), "and asks nothing");
}

#[test]
fn a_copy_starting_while_the_first_still_runs_asks_and_can_be_cancelled() {
    let (got_lock, start, asked) =
        second_copy_starts_while_first("race_runs", Some, SecondChoice::Quit);
    assert!(!got_lock && !start, "cancelled: no lock, no start");
    assert_eq!(asked, [true], "asked once, with the lock held");
}

#[test]
fn a_quit_requested_while_the_program_is_starting_runs_every_start_step_then_the_quit_in_order() {
    // Qt's quit queued during the build makes the loop return at once: nothing is skipped
    // before it and nothing happens twice after it.
    let mut program = FakeProgram::new(Case::default());
    startup::run(&mut program);
    let steps = program.steps();
    let build = steps.iter().position(|s| s == "app built").unwrap();
    let event_loop = steps.iter().position(|s| s == "event loop").unwrap();
    let quit_begins = steps.iter().position(|s| s == "close photo maker").unwrap();
    assert!(build < event_loop && event_loop < quit_begins);
    assert_eq!(
        steps[quit_begins..],
        [
            "close photo maker",
            "release tray",
            "shutdown cleanup (S3-S13)",
            "threads shutdown None",
            "flush deferred writes",
            "history close",
            "flush deferred writes",
            "instance lock unlock",
            "start pending installer",
            "release qt",
            "process exit 0"
        ]
    );
    // The second shutdown_cleanup call (S15) came after "Terminating Gremlin" and did nothing.
    assert_eq!(
        steps
            .iter()
            .filter(|s| s.starts_with("shutdown cleanup"))
            .count(),
        1
    );
}
