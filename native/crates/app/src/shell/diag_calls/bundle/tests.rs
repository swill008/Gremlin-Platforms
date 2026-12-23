// SPDX-License-Identifier: GPL-3.0-only

//! `support.bundle`'s privacy answer (01 S240, setting 34 a) and where it reads Running now
//! (01 S254). Each test says how it fails on the old code.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_os_win::diagnostics::{DiagError, ProfileFacts, RunningSection};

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

/// A Save Diagnostics backend whose collect makes a plan of every part (the logs part is in,
/// so Running now belongs in the zip) and reads nothing else.
struct Collects;

impl DiagnosticsBackend for Collects {
    fn to_local_path(&self, url: &str) -> String {
        url.to_owned()
    }
    fn collect(&self, _include_profile: bool) -> Option<Plan> {
        Some(Box::new(gremlin_os_win::diagnostics::Plan::default()))
    }
    fn parts(&self) -> Vec<gremlin_ui::diagnostics_window::tree::PartInfo> {
        Vec::new()
    }
    fn collect_parts(
        &self,
        _selection: &gremlin_ui::diagnostics_window::Selection,
    ) -> Option<Plan> {
        None
    }
    fn trace(&self) -> Arc<dyn gremlin_ui::diagnostics_window::choice::TraceControl> {
        unreachable!("support.bundle never traces")
    }
    fn failure_text(&self, dest: &str) -> String {
        dest.to_owned()
    }
    fn save(&self, _plan: Plan, _dest: &str) -> Option<(bool, String)> {
        None
    }
    fn desktop_folder(&self) -> String {
        String::new()
    }
    fn default_file(&self) -> String {
        "x.zip".to_owned()
    }
    fn log_start_failed(&self, _error: &str) {}
}

/// 01 S254 (DIAG-FIX3-LEFT 1): support.bundle's hop to the window's thread only collects;
/// Running now is read after it, on the call's own thread (its reads can wait: a stack sample
/// of every thread, HidHide, OSC), once, and the plan it lists and writes holds the sections.
/// Fails on the old code: there was no read after the hop (Running now was read inside it, by
/// `DiagnosticsBackend::collect`); a mutation run with the read moved into the hop fails here.
#[test]
fn running_now_is_read_after_the_hop_to_the_windows_thread() {
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    let in_hop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&in_hop);
    api.set_main_runner(Box::new(move |_, handler, args, _| {
        flag.store(true, Ordering::SeqCst);
        let answer = handler(&args);
        flag.store(false, Ordering::SeqCst);
        answer
    }));
    let facts = Facts {
        in_hop,
        reads: Mutex::new(Vec::new()),
    };
    let backend: Arc<dyn DiagnosticsBackend> = Arc::new(Collects);
    let plan = collect(&api, &backend, false, Some(&facts)).unwrap();
    assert_eq!(*lock(&facts.reads), vec![false], "read once, after the hop");
    let zip = plan
        .downcast_ref::<gremlin_os_win::diagnostics::Plan>()
        .unwrap();
    assert_eq!(zip.running_now, vec![memory()]);
    let files = zip_files(&plan);
    assert!(files.contains(&"running-now.txt".to_owned()), "{files:?}");
    // Without the program's facts (before `install_diagnostics`) nothing is read.
    let plan = collect(&api, &backend, false, None).unwrap();
    let zip = plan
        .downcast_ref::<gremlin_os_win::diagnostics::Plan>()
        .unwrap();
    assert!(zip.running_now.is_empty());
}
