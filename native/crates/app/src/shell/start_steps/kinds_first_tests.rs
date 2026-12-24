// SPDX-License-Identifier: GPL-3.0-only

//! The Add Action Menu's list over a start in a process of its own (05 S6, S7): the start's
//! settings tidy (`tidy_settings`, `update_action_priorities`) reads the action kinds, so they
//! must be installed before it: the start's first step (`install_action_kinds`, called by
//! `main`) does so. In one test process another test may
//! install the kinds first, which hid the fault (nothing installed them before the tidy, so the
//! stored list was replaced with `[]` at every start); here the parent test runs the child test
//! alone in a new process of this same test program.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, Value};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::trace::Tracer;

use super::{install_action_kinds, open_config, register_settings, tidy_settings};

/// The folder the child works in; unset, the child does nothing (a plain `--ignored` run).
const CHILD_ENV: &str = "GREMLIN_KINDS_FIRST_CHILD";
/// The longest the child may take.
const CHILD_LIMIT: Duration = Duration::from_secs(120);

const KEY: (&str, &str, &str) = ("action", "general", "action-priorities");

fn stored(config: &Config) -> Vec<serde_json::Value> {
    match config.value(KEY.0, KEY.1, KEY.2).unwrap() {
        Value::Json(serde_json::Value::Array(rows)) => rows,
        other => panic!("not a list: {other:?}"),
    }
}

/// The settings steps of `AppProgram::early_failure`, in its order, over the file `path`: the
/// program's own `open_config`, `register_settings` and `tidy_settings`.
fn start_settings(path: &Path, home: &Path) -> Arc<Config> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = open_config(path.to_path_buf(), Arc::clone(&clock));
    let folders = DataFolders::new(home.to_path_buf(), Some(Arc::clone(&config)));
    register_settings(&config, &folders).expect("registered");
    let tracer = Tracer::new(clock, Some(home.join("logs")));
    tidy_settings(&config, &tracer, "1.0.0").expect("tidied");
    config
}

/// The child: a first start and a later start, in this process only.
#[test]
#[ignore = "run by its parent test in a process of its own"]
fn a_start_in_a_process_of_its_own() {
    let Some(dir) = std::env::var_os(CHILD_ENV).map(PathBuf::from) else {
        return;
    };
    // The start's first step, the one owner `main` calls first (`main_calls_the_kinds_step_first`
    // pins it there). This test installs nothing itself.
    install_action_kinds();
    let kinds = gremlin_actions::registry::declarations().len();
    // A new install: the empty default is filled with every kind, the first three first.
    let first = start_settings(&dir.join("first.json"), &dir.join("first"));
    let rows = stored(&first);
    let names: Vec<&str> = rows.iter().filter_map(|r| r[0].as_str()).collect();
    assert_eq!(rows.len(), kinds, "a new install's list: {rows:?}");
    assert_eq!(
        names[..4],
        ["Map to vJoy", "Macro", "Response Curve", "Axis Delta"]
    );
    assert!(rows.iter().all(|r| r[1] == serde_json::json!(true)));
    // A later start: the list the person left is kept (order and hidden), a gone kind is
    // dropped and the kinds it lacks are added, shown, at the end.
    let path = dir.join("later.json");
    {
        let before = start_settings(&path, &dir.join("later"));
        before
            .set(
                KEY.0,
                KEY.1,
                KEY.2,
                Value::Json(serde_json::json!([
                    ["Tempo", false],
                    ["Gone Action", true],
                    ["Macro", true]
                ])),
            )
            .unwrap();
        before.save_now().unwrap();
    }
    let rows = stored(&start_settings(&path, &dir.join("later")));
    assert_eq!(rows.len(), kinds, "a later start's list: {rows:?}");
    assert_eq!(rows[0], serde_json::json!(["Tempo", false]));
    assert_eq!(rows[1], serde_json::json!(["Macro", true]));
    assert!(!rows.iter().any(|r| r[0] == "Gone Action"));
    assert_eq!(rows[2], serde_json::json!(["Map to vJoy", true]));
}

/// The parent: runs the child alone in a new process and fails when it fails.
#[test]
fn the_start_keeps_the_add_action_list_in_a_process_of_its_own() {
    let dir = std::env::temp_dir().join(format!("kinds-first-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = module_path!()
        .split_once("::")
        .map_or(module_path!(), |(_, rest)| rest);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            &format!("{path}::a_start_in_a_process_of_its_own"),
            "--exact",
            "--ignored",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, &dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let clock = SystemClock;
    let began = clock.monotonic();
    while child.try_wait().unwrap().is_none() {
        if clock.monotonic().saturating_sub(began) > CHILD_LIMIT {
            let _ = child.kill();
            panic!("the child test did not end within {CHILD_LIMIT:?}");
        }
        clock.sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().unwrap();
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "the child test failed:\n{text}");
    assert!(
        text.contains("1 passed"),
        "the child test did not run:\n{text}"
    );
}

/// The program's `main` calls the start's first step, `install_action_kinds`, before anything
/// else but the DLL rule: before the command line, the test home and the start (whose settings
/// tidy reads the kinds); nothing else in `main` installs them.
#[test]
fn main_calls_the_kinds_step_first() {
    let source = include_str!("../../main.rs");
    let main = &source[source.find("fn main() -> ExitCode {").expect("main")..];
    let at = |text: &str| main.find(text).unwrap_or_else(|| panic!("{text}"));
    let step = at("shell::start_steps::install_action_kinds();");
    assert!(at("restrict_to_application_and_system()") < step);
    assert!(step < at("std::env::args()"));
    assert!(step < at("prepare_test_home("));
    assert!(step < at("run(&args"));
    assert_eq!(source.matches("registry::install()").count(), 0);
}
