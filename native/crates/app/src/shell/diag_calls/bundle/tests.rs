// SPDX-License-Identifier: GPL-3.0-only

//! `support.bundle`'s privacy answer (01 S240, setting 34 a) and where it reads Running now
//! (01 S254). Each test says how it fails on the old code.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_os_win::diagnostics::{DiagError, DiagSource, ProfileFacts, RunningSection};

use super::*;

fn plan_with_profile(text: &str) -> Plan {
    Box::new(gremlin_os_win::diagnostics::Plan {
        profile_name: "My.xml".into(),
        profile_text: Some(text.to_owned()),
        names: vec!["Zed".to_owned()],
        computer: vec!["ZEDS-PC".to_owned()],
        made: "2026-01-02T03:04:05".into(),
        ..gremlin_os_win::diagnostics::Plan::default()
    })
}

/// Fails on the old code: `privacy_of` and the answer's `privacy` key did not exist.
#[test]
fn the_answer_holds_counts_and_places_and_never_the_matched_text() {
    // The user name and an email address stand in the profile, outside a folder path.
    let plan =
        plan_with_profile("<profile>\n<note owner=\"Zed\" mail=\"bob@example.com\"/>\n</profile>");
    let answer = privacy_of(&plan);
    assert_eq!(answer["counts"]["user_name"], 1, "{answer}");
    assert_eq!(answer["counts"]["email"], 1, "{answer}");
    assert_eq!(answer["counts"]["computer_name"], 0, "{answer}");
    let places = answer["places"].as_array().expect("places");
    assert_eq!(places.len(), 2, "{answer}");
    for place in places {
        assert_eq!(place["file"], "profile/My.xml", "{answer}");
        assert_eq!(place["line"], 2, "{answer}");
        // Only kind, file and line: no key that could hold the line.
        assert_eq!(place.as_object().expect("object").len(), 3, "{answer}");
    }
    let shown = answer.to_string();
    assert!(!shown.contains("example.com"), "{shown}");
    assert!(!shown.contains("owner"), "{shown}");
}

#[test]
fn a_plan_that_is_not_ours_has_all_counts_zero() {
    let plan: Plan = Box::new(5_u32);
    let answer = privacy_of(&plan);
    for kind in [
        "user_name",
        "computer_name",
        "email",
        "network_address",
        "serial",
        "full_path",
    ] {
        assert_eq!(answer["counts"][kind], 0, "{kind}");
    }
    assert_eq!(answer["places"], serde_json::json!([]));
}

#[test]
fn the_scrubbed_sentence_names_the_computer_name() {
    assert!(SCRUBBED.contains("<computer name>"), "{SCRUBBED}");
    assert!(SCRUBBED.contains("<user name>"), "{SCRUBBED}");
}

/// The program's facts as `support.bundle` reads Running now from them: one section, and
/// whether each read came while the hop to the window's thread ran.
struct Facts {
    in_hop: Arc<AtomicBool>,
    reads: Mutex<Vec<bool>>,
}

fn memory() -> RunningSection {
    RunningSection {
        id: "memory",
        full: Ok("Working set 100 MB".into()),
        short: "1 line".into(),
    }
}

impl DiagSource for Facts {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::NotSetUp("not asked".into()))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::NotSetUp("not asked".into()))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::NotSetUp("not asked".into()))
    }
    fn devices(&self) -> Value {
        Value::Null
    }
    fn versions(&self) -> Value {
        Value::Null
    }
    fn profile(&self) -> Option<ProfileFacts> {
        None
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok(String::new())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(Vec::new())
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok(String::new())
    }
    fn log_exception(&self, _text: &str) {}
    fn running_now(&self) -> Vec<RunningSection> {
        lock(&self.reads).push(self.in_hop.load(Ordering::SeqCst));
        vec![memory()]
    }
}

/// This PC as the real backend asks it: a user called Zed, no Desktop.
struct Pc;

impl gremlin_ui::backends::diagnostics::DiagHost for Pc {
    fn username(&self) -> String {
        "Zed".to_owned()
    }
    fn userprofile(&self) -> String {
        "C:\\Users\\Zed".to_owned()
    }
    fn desktop_location(&self) -> String {
        String::new()
    }
    fn home(&self) -> String {
        "C:\\Users\\Zed".to_owned()
    }
}

/// A tracer support.bundle never asks.
struct NoTrace;

impl gremlin_os_win::diagnostics::RowSwitch for NoTrace {
    fn row_on(&self, _key: &str) -> bool {
        false
    }
    fn set_row(&self, _key: &str, _on: bool) {}
}

impl gremlin_ui::diagnostics_window::choice::TraceControl for NoTrace {
    fn enabled(&self) -> bool {
        false
    }
    fn set_enabled(&self, _on: bool) {}
    fn ticked_devices(&self) -> Vec<String> {
        Vec::new()
    }
    fn all_devices(&self) -> Vec<String> {
        Vec::new()
    }
    fn tick_device(&self, _id: &str, _on: bool) {}
}

/// `<temp>/gremlin-bundle-<tag>-<pid>`, empty.
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-bundle-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 01 S254 (DIAG-FIX3-LEFT 1, REVIEW-DIAG4 3): support.bundle over the program's own Save
/// Diagnostics backend: its hop to the window's thread only collects, and the backend reads
/// Running now after it, on the call's own thread (its reads can wait: a stack sample of every
/// thread, HidHide, OSC), once, from the backend's own program facts; the answer lists the
/// Running now file in the zip it wrote. Fails on the old code: support.bundle read Running now
/// from an app-side holder that tests never set, so the zip left it out (and a call that reads
/// nothing, or reads it inside the hop, fails here too).
#[test]
fn running_now_is_read_after_the_hop_to_the_windows_thread() {
    use gremlin_ui::backends::diagnostics::{ProgramFacts, RustDiagnosticsBackend};
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    let in_hop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&in_hop);
    api.set_main_runner(Box::new(move |_, handler, args, _| {
        flag.store(true, Ordering::SeqCst);
        let answer = handler(&args);
        flag.store(false, Ordering::SeqCst);
        answer
    }));
    let facts = Arc::new(Facts {
        in_hop,
        reads: Mutex::new(Vec::new()),
    });
    let backend: Arc<dyn DiagnosticsBackend> = Arc::new(RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc),
        Arc::new(SystemClock),
        Arc::new(NoTrace),
    ));
    let dir = temp_dir("running");
    let p = Parts {
        tracer: gremlin_core::trace::Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None),
        targets: None,
        health: None,
        engine: None,
        threads: Box::leak(Box::new(gremlin_core::threads::Registry::new())),
        bundle: Arc::new(move || Some(Arc::clone(&backend))),
        updates: Arc::new(super::super::ports::ProgramUpdates),
        notes_dir: dir.join("release-notes"),
        version: "2.0.7".to_owned(),
        banner: Arc::new(|| None),
        data_dir: dir.join("Gremlin Platforms"),
        home: dir.clone(),
        test_mode: true,
    };
    let api = Arc::new(api);
    let mut args = Map::new();
    args.insert("name".into(), json!("running.zip"));
    let answer = support_bundle(&p, &Arc::downgrade(&api), &args).expect("the zip");
    assert_eq!(*lock(&facts.reads), vec![false], "read once, after the hop");
    let files: Vec<&str> = answer["files"]
        .as_array()
        .expect("files")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(files.contains(&"running-now.txt"), "{answer}");
    assert!(answer["bytes"].as_u64().unwrap_or(0) > 0, "{answer}");
    let _ = std::fs::remove_dir_all(&dir);
}
