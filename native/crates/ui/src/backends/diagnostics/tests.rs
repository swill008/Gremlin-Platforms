// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics backend over fake program facts and real files in a folder named
//! `Zed`. Expected values come from the old diagnostics backend
//! (saved answers, kept by hand): each case's plan, the zip it
//! wrote (names, text, compression), the messages and the log lines.

use std::io::Read;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_os_win::diagnostics::{DiagError, Plan as ZipPlan, ProfileFacts};
use serde_json::{json, Value};

use super::*;
use crate::diagnostics_window::{choice::Choice, tree::Tree};
use crate::test_log::{capture_logs, logged};

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/diagnostics_backend_expected.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("valid JSON")
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// The folder `<temp>/diagbk_<tag>_<pid>/Zed`, empty.
fn fresh(tag: &str) -> PathBuf {
    let base = std::env::temp_dir()
        .join(format!("diagbk_{tag}_{}", std::process::id()))
        .join("Zed");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("logs")).expect("logs");
    std::fs::create_dir_all(base.join("tester")).expect("tester");
    std::fs::create_dir_all(base.join("out")).expect("out");
    base
}

/// The old program's `mark`: the folder written as `<ROOT>` (also its scrubbed form).
fn mark(text: &str, base: &Path) -> String {
    let raw = base.display().to_string();
    let doubled = raw.replace('\\', "\\\\");
    let mut text = text.to_owned();
    for form in [raw, doubled] {
        let scrubbed = diagnostics::scrub(&form, &["Zed".to_owned()]);
        text = text.replace(&scrubbed, "<ROOT>").replace(&form, "<ROOT>");
    }
    text
}

fn unmark(text: &str, base: &Path) -> String {
    text.replace("<ROOT>", &base.display().to_string())
}

fn write_files(base: &Path, g: &Value) {
    let files = &g["files"];
    let put = |rel: &str, name: &str| {
        std::fs::write(base.join(rel), s(&files[name]).as_bytes()).expect("write");
    };
    put("logs/system.log", "system.log");
    put("logs/a.log", "a.log");
    put("tester/tester.log", "tester.log");
    put("configuration.json", "configuration.json");
    std::fs::write(
        base.join("Real.xml"),
        b"\xef\xbb\xbf<profile>\xc3\xa4</profile>",
    )
    .expect("real");
    std::fs::write(base.join("Bad.xml"), b"\xff\xfe\xfa not utf-8").expect("bad");
}

/// The program's facts as the saved answers' fakes give them.
struct Facts {
    base: PathBuf,
    profile: Option<ProfileFacts>,
}

impl DiagSource for Facts {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("logs"))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("configuration.json"))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("tester"))
    }
    fn devices(&self) -> Value {
        json!({"devices": [], "modules": []})
    }
    fn versions(&self) -> Value {
        json!({"program": "x"})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        self.profile.clone()
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok("windows: 2".to_owned())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(vec!["ev1".to_owned(), "ev2".to_owned()])
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok("state line C:\\Users\\Zed\\x".to_owned())
    }
    fn log_exception(&self, text: &str) {
        log::error!("{text}");
    }
    /// No events: the tests never read this PC's real Windows Event Log (the trait's default).
    fn windows_errors(
        &self,
        _scrub: &dyn Fn(&str) -> String,
    ) -> Result<Vec<gremlin_os_win::event_extract::EventEntry>, String> {
        Ok(Vec::new())
    }
}

struct Pc {
    qt_desktop: String,
    userprofile: String,
}

impl DiagHost for Pc {
    fn username(&self) -> String {
        "Zed".to_owned()
    }
    fn userprofile(&self) -> String {
        self.userprofile.clone()
    }
    fn desktop_location(&self) -> String {
        self.qt_desktop.clone()
    }
    fn home(&self) -> String {
        "C:\\Users\\Zed".to_owned()
    }
}

/// 2023-11-14 22:13:20.25 UTC, in a zone five hours ahead (the golden was made with TZ=XYZ-5).
fn clock() -> Arc<dyn Clock> {
    Arc::new(VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_millis(1_700_000_000_250),
        Duration::ZERO,
    ))
}

fn backend(
    base: &Path,
    profile: Option<ProfileFacts>,
    qt: &str,
    up: &str,
) -> RustDiagnosticsBackend {
    RustDiagnosticsBackend::new(
        Arc::new(Facts {
            base: base.to_path_buf(),
            profile,
        }),
        Arc::new(Pc {
            qt_desktop: qt.to_owned(),
            userprofile: up.to_owned(),
        }),
        clock(),
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)))
}

/// A tracer nobody ticks (the cases that don't use the countdown).
struct NoTrace;

impl TraceControl for NoTrace {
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

impl RowSwitch for NoTrace {
    fn row_on(&self, _key: &str) -> bool {
        false
    }
    fn set_row(&self, _key: &str, _on: bool) {}
}

fn plan_of(plan: Plan) -> ZipPlan {
    *plan.downcast::<ZipPlan>().expect("a zip plan")
}

/// support.bundle's plan: the window's thread's part ([`DiagnosticsBackend::collect`]), then the
/// gather off that thread ([`DiagnosticsBackend::gather_bundle`]).
fn bundle_plan(b: &RustDiagnosticsBackend, include_profile: bool) -> Option<Plan> {
    b.collect(include_profile)
        .and_then(|order| b.gather_bundle(order))
}

/// The plan the save worker gathers from a dialog save's order.
fn gathered(order: Plan) -> ZipPlan {
    order
        .downcast::<save::SaveOrder>()
        .expect("a save order")
        .gather()
        .expect("a plan")
}

/// [`DiagnosticsBackend::save_selected`] telling nothing back.
fn save_quietly(b: &RustDiagnosticsBackend, plan: Plan, dest: &Path) -> Saved {
    b.save_selected(
        plan,
        &dest.display().to_string(),
        Box::new(|| {}),
        &|_, _, _| {},
    )
    .expect("a result")
}

fn zip_entries(path: &Path, base: &Path) -> Vec<Value> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).expect("zip")).expect("archive");
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let mut text = String::new();
        entry.read_to_string(&mut text).expect("utf-8");
        let method = match entry.compression() {
            zip::CompressionMethod::Deflated => 8,
            _ => 0,
        };
        out.push(json!({
            "name": mark(&entry.name().map(|n| n.into_owned()).unwrap_or_default(), base),
            "text": mark(&text, base),
            "method": method,
        }));
    }
    out
}

#[cfg(feature = "qt_base")] // reads `file:` text: Qt's `toLocalFile` (`local_file`)
#[test]
fn urls_become_the_paths_python_made() {
    let g = golden();
    let base = fresh("urls");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let cases = g["to_local_path"].as_array().expect("cases");
    assert_eq!(cases.len(), 10);
    for case in cases {
        assert_eq!(b.to_local_path(&s(&case[0])), s(&case[1]), "{case}");
    }
}

#[test]
fn the_desktop_and_the_default_file_follow_qt_then_the_profile() {
    let g = golden();
    let base = fresh("desk");
    for row in g["desktop"].as_array().expect("rows") {
        let b = backend(&base, None, &s(&row["qt"]), &s(&row["userprofile"]));
        assert_eq!(b.desktop_folder(), s(&row["folder"]), "{row}");
        assert_eq!(b.default_file(), s(&row["file"]), "{row}");
    }
}

#[test]
fn every_scenario_collects_saves_and_fails_as_python_did() {
    capture_logs();
    let g = golden();
    let base = fresh("cases");
    write_files(&base, &g);
    let cases = g["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 6);
    for case in cases {
        let profile = match &case["profile"] {
            Value::Null => None,
            p => Some(ProfileFacts {
                fpath: unmark(&s(&p["fpath"]), &base),
                xml: if p["fails"] == json!(true) {
                    Err(DiagError::Failed("bad".to_owned()))
                } else {
                    Ok(s(&p["text"]))
                },
            }),
        };
        let b = backend(&base, profile, "", "C:\\Users\\Zed");
        let plan = bundle_plan(&b, case["include"] == json!(true));
        assert_eq!(plan.is_some(), case["collected"] == json!(true), "{case}");
        for line in case["log"].as_array().expect("log") {
            let level = if s(&line[0]) == "ERROR" {
                "ERROR"
            } else {
                "WARN"
            };
            assert!(logged(&format!("{level}: {}", s(&line[1]))), "{case}");
        }
        let Some(plan) = plan else {
            for d in case["dest"].as_array().expect("dest") {
                let dest = unmark(&s(&d["dest"]), &base);
                assert_eq!(
                    mark(&b.failure_text(&dest), &base),
                    s(&d["failure_text"]),
                    "{d}"
                );
            }
            continue;
        };
        let expected = &case["plan"];
        let zip_plan = plan_of(plan);
        assert_eq!(
            zip_plan.profile_name,
            s(&expected["profile_name"]),
            "{case}"
        );
        assert_eq!(
            zip_plan.profile_text,
            expected["profile_text"].as_str().map(str::to_owned),
            "{case}"
        );
        assert_eq!(zip_plan.made, s(&expected["made"]), "{case}");
        assert_eq!(zip_plan.names, vec!["Zed".to_owned()], "{case}");
        assert_eq!(
            zip_plan.window_state,
            s(&expected["window_state"]),
            "{case}"
        );
        assert_eq!(
            zip_plan.recent_events,
            s(&expected["recent_events"]),
            "{case}"
        );
        assert_eq!(
            mark(&zip_plan.state, &base),
            s(&expected["state"]),
            "{case}"
        );
        for d in case["dest"].as_array().expect("dest") {
            let dest = unmark(&s(&d["dest"]), &base);
            if d["label"] == json!("dest_is_folder") {
                std::fs::create_dir_all(&dest).expect("folder");
            }
            let (ok, message) = b.save(Box::new(zip_plan.clone()), &dest).expect("a result");
            assert_eq!(ok, d["ok"] == json!(true), "{d}");
            assert_eq!(mark(&message, &base), s(&d["message"]), "{d}");
            for line in d["log"].as_array().expect("log") {
                let want = format!("WARN: {}", s(&line[1]));
                assert!(
                    crate::test_log::lines()
                        .iter()
                        .any(|l| mark(l, &base) == want),
                    "{d}"
                );
            }
            let part = PathBuf::from(format!("{dest}.part"));
            assert_eq!(part.exists(), d["part_left"] == json!(true), "{d}");
            if ok {
                // 01 S240: README.txt now lists sizes and the computer name, so it is
                // compared by name and place only (as os_win's FT-ZIP test does); every
                // other entry is compared whole against the golden file.
                let got = zip_entries(Path::new(&dest), &base);
                let want = d["entries"].as_array().cloned().expect("entries");
                assert_eq!(got.len(), want.len(), "{d}");
                for (g, w) in got.iter().zip(&want) {
                    if w["name"] == json!("README.txt") {
                        assert_eq!(g["name"], w["name"], "{d}");
                        assert_eq!(g["method"], w["method"], "{d}");
                    } else {
                        assert_eq!(g, w, "{d}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_failed_start_and_a_failed_collect_log_python_s_messages() {
    capture_logs();
    let base = fresh("logs");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    b.log_start_failed("no thread");
    assert!(logged("ERROR: Diagnostics: could not start"));
}

#[test]
fn the_failure_texts_match_python() {
    let g = golden();
    let base = fresh("fail");
    write_files(&base, &g);
    std::fs::create_dir_all(base.join("out").join("all-isdir")).expect("folder");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    for case in g["failure_text"].as_array().expect("cases") {
        let dest = unmark(&s(&case["dest"]), &base);
        assert_eq!(
            mark(&b.failure_text(&dest), &base),
            s(&case["text"]),
            "{case}"
        );
    }
}

#[test]
fn a_plan_that_is_not_a_zip_plan_saves_nothing() {
    let base = fresh("alien");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    assert!(b.save(Box::new(5_u8), "x.zip").is_none());
}

#[test]
fn zips_written_on_worker_threads_at_once_are_all_whole() {
    let g = golden();
    let base = fresh("race");
    write_files(&base, &g);
    let b = Arc::new(backend(&base, None, "", r"C:\Users\Zed"));
    let plan = plan_of(bundle_plan(&b, false).expect("a plan"));
    let mut handles = Vec::new();
    for n in 0..6 {
        let (b, plan) = (b.clone(), plan.clone());
        let dest = base.join("out").join(format!("race{n}.zip"));
        handles.push(
            gremlin_core::threads::start(
                &format!("diag race {n}"),
                move || {
                    let (ok, _) = b
                        .save(Box::new(plan), &dest.display().to_string())
                        .expect("a result");
                    assert!(ok);
                },
                None,
            )
            .expect("thread"),
        );
    }
    for handle in handles {
        assert!(handle.wait(Duration::from_secs(20)));
    }
    let first = zip_entries(&base.join("out").join("race0.zip"), &base);
    for n in 1..6 {
        let got = zip_entries(&base.join("out").join(format!("race{n}.zip")), &base);
        assert_eq!(got, first);
    }
    assert!(!first.is_empty());
}

/// 01 S251, S252: the parts come at once (the report first, always included), before any
/// file is read. Fails to build on the old code (`PartInfo` had no `fixed`; no report part).
#[test]
fn the_parts_come_at_once_with_the_report_first() {
    let base = fresh("parts");
    let b = backend(&base, None, "", "");
    let parts = b.parts();
    let ids: Vec<&str> = parts.iter().map(|p| p.id.as_str()).collect();
    let mut want: Vec<&str> = vec!["report"];
    want.extend(diagnostics::PARTS.iter().map(|p| p.id));
    assert_eq!(ids, want);
    assert!(parts[0].fixed);
    assert!(parts[1..].iter().all(|p| !p.fixed && !p.label.is_empty()));
}

/// 01 S251, S253: the plan holds the parts of the selected files only, keeps only those files,
/// and carries the description for README.txt. The screenshots' one row stands for pictures not
/// yet taken: its part is collected, and the row names every picture. The save worker gathers it
/// from the window's thread's order. Fails to build on the old code (the collect took part ids;
/// no `Selection`).
#[test]
fn collect_parts_reads_only_the_selected_files_and_the_description() {
    let base = fresh("ticked");
    let b = backend(&base, None, "", "");
    let selection = Selection {
        files: vec![
            ("devices".to_owned(), "devices.json".to_owned()),
            ("screenshots".to_owned(), diagnostics::SHOTS_ROW.to_owned()),
        ],
        description: "The stick stops after a minute.".to_owned(),
        ..Selection::default()
    };
    let plan = gathered(b.collect_parts(&selection).expect("an order"));
    assert!(plan.has("devices"));
    assert!(plan.has("screenshots"));
    assert!(!plan.has("logs"));
    assert!(!plan.has("profile"));
    assert_eq!(
        plan.only_files,
        Some(vec![
            "devices.json".to_owned(),
            diagnostics::SHOTS_ROW.to_owned()
        ])
    );
    assert!(plan.wants("screenshots/Main.png"), "every picture goes in");
    assert_eq!(plan.description, "The stick stops after a minute.");
}

/// T16 (01 S213): the countdown's rows go through the one tracer by their saved keys.
#[test]
fn the_tracer_control_selects_rows_through_the_tracer() {
    struct Targets;
    impl TraceTargets for Targets {
        fn connected_devices(&self) -> Vec<crate::trace_window::Device> {
            Vec::new()
        }
        fn targets(&self, _device: &str) -> std::collections::HashMap<(String, i32), String> {
            Default::default()
        }
    }
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO)),
        None,
    );
    let control = TracerControl::new(tracer.clone(), Arc::new(Targets));
    assert!(!control.row_on("path"));
    control.set_row("path", true);
    assert!(tracer.row_ticked(core_trace::Row::Path));
    assert!(control.row_on("path"));
    control.set_row("path", false);
    assert!(!tracer.row_ticked(core_trace::Row::Path));
    control.set_row("no-such-row", true);
    assert!(!control.row_on("no-such-row"));
}

/// Fails on the old code: no tracer control existed to join the dialog to the Trace tab's
/// ticks; this proves ticks go through the one tracer and the device ids are its uuid texts,
/// and that an unplugged stick the Trace tab lists is not among the countdown's devices.
#[test]
fn the_tracer_control_ticks_through_the_tracer() {
    struct Targets;
    impl TraceTargets for Targets {
        fn connected_devices(&self) -> Vec<crate::trace_window::Device> {
            vec![
                crate::trace_window::Device {
                    uid: core_trace::uuid_text(7),
                    name: "Stick".to_owned(),
                    axes: Vec::new(),
                    buttons: 0,
                    hats: 0,
                    connected: true,
                    last_seen: None,
                },
                // Listed by the Trace tab while it keeps trace settings, but not plugged in:
                // the countdown must leave it alone (01 S213, S146 (3)).
                crate::trace_window::Device {
                    uid: core_trace::uuid_text(8),
                    name: "Old stick".to_owned(),
                    axes: Vec::new(),
                    buttons: 0,
                    hats: 0,
                    connected: false,
                    last_seen: Some("2026-12-16 17:25".to_owned()),
                },
            ]
        }
        fn targets(&self, _device: &str) -> std::collections::HashMap<(String, i32), String> {
            Default::default()
        }
    }
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO)),
        None,
    );
    let control = TracerControl::new(tracer.clone(), Arc::new(Targets));
    assert!(control.ticked_devices().is_empty());
    let all = control.all_devices();
    assert_eq!(all, vec![core_trace::uuid_text(7)]);
    control.tick_device(&all[0], true);
    assert_eq!(tracer.ticked_devices(), vec![7]);
    assert_eq!(control.ticked_devices(), all);
    control.tick_device(&all[0], false);
    assert!(tracer.ticked_devices().is_empty());
    assert!(!control.enabled());
}

fn zip_names(path: &Path) -> Vec<String> {
    let zip = zip::ZipArchive::new(std::fs::File::open(path).expect("zip")).expect("archive");
    zip.file_names()
        .map(|name| name.expect("a name").into_owned())
        .collect()
}

/// 01 S213: "Trace for N minutes first, then save" saves the zip with the trace it recorded.
/// The dialog opens with no trace.log (its tree has no row for it), the countdown runs, the
/// trace rotates once into trace.log.1 and goes on in trace.log, and the zip written when the
/// countdown ends holds both; an older trace copy from before the countdown stays out, as
/// Suggested left it. The selection is the model's own ([`Selection::of`]), which carries the
/// countdown's start. Fails on the old code: the zip took only the files the tree listed when
/// the dialog opened, so the trace the countdown recorded was left out (and a selection without
/// `trace_since` leaves it out too).
#[test]
fn the_trace_first_save_holds_the_trace_it_recorded() {
    let base = fresh("tracefirst");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let old = base.join("logs").join("trace.log.2");
    std::fs::write(&old, "an older trace\n").expect("old trace");
    std::fs::File::options()
        .write(true)
        .open(&old)
        .and_then(|f| {
            f.set_modified(gremlin_core::clock::program().now() - Duration::from_secs(3600))
        })
        .expect("an hour old");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let mut tree = Tree::waiting(b.parts());
    tree.set_listing(b.list()());
    assert!(
        !tree
            .selected()
            .iter()
            .any(|(_, name)| name.contains("trace")),
        "no trace chosen when the dialog opens: {:?}",
        tree.selected()
    );
    let mut choice = Choice::new();
    choice.set_trace_first(true);
    choice.set_minutes("1");
    let control: Arc<dyn TraceControl> = Arc::new(NoTrace);
    choice.begin_countdown(&control, "trace.zip");
    // The tracer writes, rotates once, and writes on.
    let trace = base.join("logs").join("trace.log");
    std::fs::write(&trace, "the first part\n").expect("trace");
    std::fs::rename(&trace, base.join("logs").join("trace.log.1")).expect("rotate");
    std::fs::write(&trace, "the second part\n").expect("trace");
    let ended = (0..60).find_map(|_| choice.tick());
    assert_eq!(ended.as_deref(), Some("trace.zip"));
    let selection = Selection::of(&tree, "", Some(&choice));
    assert!(selection.trace_since.is_some(), "the countdown's start");
    assert_eq!(selection.trace_since, choice.trace_since());
    let plan = b.collect_parts(&selection).expect("a plan");
    choice.end_countdown();
    let dest = base.join("out").join("trace.zip");
    let saved = save_quietly(&b, plan, &dest);
    assert!(saved.ok, "{}", saved.message);
    let names = zip_names(&dest);
    assert!(names.contains(&"logs/trace.log".to_owned()), "{names:?}");
    assert!(names.contains(&"logs/trace.log.1".to_owned()), "{names:?}");
    assert!(!names.contains(&"logs/trace.log.2".to_owned()), "{names:?}");
    assert!(names.contains(&"logs/system.log".to_owned()), "{names:?}");
}

/// The program's facts of [`Facts`], counting the Running now reads (each of them can wait:
/// HidHide, a stack sample of every thread, OSC).
struct Counted {
    facts: Facts,
    running_reads: std::sync::atomic::AtomicUsize,
}

impl DiagSource for Counted {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        self.facts.logs_dir()
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        self.facts.settings_path()
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        self.facts.tester_dir()
    }
    fn devices(&self) -> Value {
        self.facts.devices()
    }
    fn versions(&self) -> Value {
        self.facts.versions()
    }
    fn profile(&self) -> Option<ProfileFacts> {
        self.facts.profile()
    }
    fn window_state(&self) -> Result<String, DiagError> {
        self.facts.window_state()
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        self.facts.recent_lines()
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        self.facts.snapshot_text()
    }
    fn log_exception(&self, text: &str) {
        self.facts.log_exception(text);
    }
    fn windows_errors(
        &self,
        scrub: &dyn Fn(&str) -> String,
    ) -> Result<Vec<gremlin_os_win::event_extract::EventEntry>, String> {
        self.facts.windows_errors(scrub)
    }
    fn running_now(&self) -> Vec<gremlin_os_win::diagnostics::RunningSection> {
        self.running_reads
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        vec![gremlin_os_win::diagnostics::RunningSection {
            id: "memory",
            full: Ok("Working set 100 MB".to_owned()),
            short: "memory".to_owned(),
        }]
    }
}

/// 01 S254 (DIAG-FIX3, REVIEW-DIAG2 5): Save's part on the window's thread (the collect) never
/// reads Running now; the save worker does, once, and the zip holds it. Fails on the old code:
/// the collect read Running now on the window's thread (HidHide could hold it up to 2 s).
#[test]
fn the_window_threads_part_of_a_save_does_not_read_running_now() {
    let base = fresh("runninglate");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let facts = Arc::new(Counted {
        facts: Facts {
            base: base.clone(),
            profile: None,
        },
        running_reads: std::sync::atomic::AtomicUsize::new(0),
    });
    let b = RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc {
            qt_desktop: String::new(),
            userprofile: "C:\\Users\\Zed".to_owned(),
        }),
        clock(),
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)));
    let reads = || {
        facts
            .running_reads
            .load(std::sync::atomic::Ordering::SeqCst)
    };
    let selection = Selection {
        files: vec![
            ("logs".to_owned(), "logs/system.log".to_owned()),
            ("logs".to_owned(), "running-now.txt".to_owned()),
        ],
        ..Selection::default()
    };
    let plan = b.collect_parts(&selection).expect("a plan");
    assert_eq!(reads(), 0, "the window's thread read Running now");
    let dest = base.join("out").join("late.zip");
    let saved = save_quietly(&b, plan, &dest);
    assert!(saved.ok, "{}", saved.message);
    assert_eq!(reads(), 1, "the save worker reads it once");
    assert!(zip_names(&dest).contains(&"running-now.txt".to_owned()));
}

/// 01 S254 (the shared rule, DIAG-FIX4): support.bundle's collect, made inside its hop to the
/// window's thread, never reads Running now; the caller has the backend gather the plan after the
/// hop (`DiagnosticsBackend::gather_bundle`), which reads Running now from its own program
/// facts, and the zip holds it then. Fails on the old code: `collect` read Running now with its
/// plan, on the window's thread.
#[test]
fn support_bundles_collect_does_not_read_running_now() {
    let base = fresh("bundlelate");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let facts = Arc::new(Counted {
        facts: Facts {
            base: base.clone(),
            profile: None,
        },
        running_reads: std::sync::atomic::AtomicUsize::new(0),
    });
    let b = RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc {
            qt_desktop: String::new(),
            userprofile: "C:\\Users\\Zed".to_owned(),
        }),
        clock(),
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)));
    let order = b.collect(false).expect("an order");
    let reads = || {
        facts
            .running_reads
            .load(std::sync::atomic::Ordering::SeqCst)
    };
    assert_eq!(reads(), 0, "the hop read Running now");
    let plan = b.gather_bundle(order).expect("a plan");
    assert_eq!(reads(), 1, "the backend read it from its own facts");
    let dest = base.join("out").join("bundle.zip");
    let (ok, message) = b.save(plan, &dest.display().to_string()).expect("a result");
    assert!(ok, "{message}");
    assert!(zip_names(&dest).contains(&"running-now.txt".to_owned()));
}

/// 01 S213, S240: the trace a trace-first save recorded is privacy-checked before the zip is
/// written; the save goes ahead, and the check comes back for the box and the result line. Fails
/// on the old code: the zip's trace was never checked (the box kept the check made before the
/// countdown, and the save brought back only its line).
#[test]
fn a_trace_first_saves_trace_is_checked_before_the_zip_is_written() {
    let base = fresh("tracecheck");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let mut tree = Tree::waiting(b.parts());
    tree.set_listing(b.list()());
    let mut choice = Choice::new();
    choice.set_trace_first(true);
    let control: Arc<dyn TraceControl> = Arc::new(NoTrace);
    choice.begin_countdown(&control, "t.zip");
    std::fs::write(
        base.join("logs").join("trace.log"),
        "button 3 pressed; mail pilot@example.net\n",
    )
    .expect("trace");
    let selection = Selection::of(&tree, "", Some(&choice));
    let plan = b.collect_parts(&selection).expect("a plan");
    choice.end_countdown();
    let dest = base.join("out").join("t.zip");
    let saved = save_quietly(&b, plan, &dest);
    assert!(saved.ok, "{}", saved.message);
    assert!(
        zip_names(&dest).contains(&"logs/trace.log".to_owned()),
        "saved anyway"
    );
    let check = saved.check.clone().expect("the zip was checked");
    assert_eq!(
        check.counts.iter().find(|(k, _)| *k == "Email address"),
        Some(&("Email address", 1)),
        "{check:?}"
    );
    let line = saved.line();
    assert!(line.starts_with(&saved.message), "{line}");
    assert!(
        line.ends_with(&format!("{}.", check.check_title())),
        "{line}"
    );
}

/// 01 S240, S254 (DIAG-FIX4, decided by the lead): a plain save (no countdown) checks the zip it
/// writes too, on its worker, telling its progress, so the box and the result line describe what
/// the zip holds (Running now read for the zip included), not the dialog's earlier check. Fails
/// on the old code: only a trace-first save was checked; a plain save brought back no check.
#[test]
fn every_save_checks_the_zip_it_writes() {
    let base = fresh("plaincheck");
    std::fs::write(
        base.join("logs").join("system.log"),
        "started; mail pilot@example.net\n",
    )
    .expect("log");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let mut tree = Tree::waiting(b.parts());
    tree.set_listing(b.list()());
    let plain = Selection::of(&tree, "", None);
    assert!(plain.trace_since.is_none(), "no countdown");
    let dest = base.join("out").join("plain.zip");
    let told = std::sync::Mutex::new(Vec::new());
    let saved = b
        .save_selected(
            b.collect_parts(&plain).expect("a plan"),
            &dest.display().to_string(),
            Box::new(|| {}),
            &|done, total, file| {
                told.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((done, total, file.to_owned()));
            },
        )
        .expect("a result");
    assert!(saved.ok, "{}", saved.message);
    let check = saved.check.clone().expect("a plain save is checked too");
    assert_eq!(
        check.counts.iter().find(|(k, _)| *k == "Email address"),
        Some(&("Email address", 1)),
        "{check:?}"
    );
    assert!(
        saved.line().ends_with(&format!("{}.", check.check_title())),
        "{}",
        saved.line()
    );
    let told = told.into_inner().unwrap_or_else(|e| e.into_inner());
    assert!(
        told.iter().any(|(_, _, file)| file == "logs/system.log"),
        "the check tells its progress: {told:?}"
    );
}

/// A tracer that only switches on and off; one device is ticked and every row is on, so a
/// countdown adds nothing else.
#[derive(Default)]
struct Switch(std::sync::atomic::AtomicBool);

impl TraceControl for Switch {
    fn enabled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn set_enabled(&self, on: bool) {
        self.0.store(on, std::sync::atomic::Ordering::SeqCst);
    }
    fn ticked_devices(&self) -> Vec<String> {
        vec!["dev1".to_owned()]
    }
    fn all_devices(&self) -> Vec<String> {
        Vec::new()
    }
    fn tick_device(&self, _id: &str, _on: bool) {}
}

impl RowSwitch for Switch {
    fn row_on(&self, _key: &str) -> bool {
        true
    }
    fn set_row(&self, _key: &str, _on: bool) {}
}

/// The program's facts of [`Facts`], noting whether tracing was on when Running now was read.
struct TracedFacts {
    facts: Facts,
    tracer: Arc<Switch>,
    traced: std::sync::Mutex<Vec<bool>>,
}

impl DiagSource for TracedFacts {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        self.facts.logs_dir()
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        self.facts.settings_path()
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        self.facts.tester_dir()
    }
    fn devices(&self) -> Value {
        self.facts.devices()
    }
    fn versions(&self) -> Value {
        self.facts.versions()
    }
    fn profile(&self) -> Option<ProfileFacts> {
        self.facts.profile()
    }
    fn window_state(&self) -> Result<String, DiagError> {
        self.facts.window_state()
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        self.facts.recent_lines()
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        self.facts.snapshot_text()
    }
    fn log_exception(&self, text: &str) {
        self.facts.log_exception(text);
    }
    fn windows_errors(
        &self,
        scrub: &dyn Fn(&str) -> String,
    ) -> Result<Vec<gremlin_os_win::event_extract::EventEntry>, String> {
        self.facts.windows_errors(scrub)
    }
    fn running_now(&self) -> Vec<gremlin_os_win::diagnostics::RunningSection> {
        self.traced
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(self.tracer.enabled());
        Vec::new()
    }
}

/// 01 S213, S254 (REVIEW-DIAG3 7): a trace-first save reads Running now while tracing is still as
/// the countdown set it, and only then is tracing put back; the countdown stops counting at once.
/// Fails on the old code: the countdown's end put tracing back on the window's thread before the
/// save worker read Running now, so the file showed tracing off.
#[test]
fn a_trace_first_save_reads_running_now_before_tracing_goes_back() {
    let base = fresh("tracedread");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let tracer = Arc::new(Switch::default());
    let facts = Arc::new(TracedFacts {
        facts: Facts {
            base: base.clone(),
            profile: None,
        },
        tracer: Arc::clone(&tracer),
        traced: std::sync::Mutex::new(Vec::new()),
    });
    let b = RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc {
            qt_desktop: String::new(),
            userprofile: "C:\\Users\\Zed".to_owned(),
        }),
        clock(),
        Arc::clone(&tracer) as Arc<dyn TraceControl>,
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)));
    let mut choice = Choice::new();
    choice.set_trace_first(true);
    choice.set_minutes("1");
    choice.begin_countdown(&b.trace(), "h.zip");
    assert!(tracer.enabled(), "the countdown traces");
    assert_eq!(
        (0..60).find_map(|_| choice.tick()).as_deref(),
        Some("h.zip")
    );
    let selection = Selection {
        files: vec![
            ("logs".to_owned(), "logs/system.log".to_owned()),
            ("logs".to_owned(), "running-now.txt".to_owned()),
        ],
        ..Selection::of(&Tree::waiting(Vec::new()), "", Some(&choice))
    };
    let plan = b.collect_parts(&selection).expect("a plan");
    let hold = choice.hold_tracing();
    assert!(
        hold.is_some() && !choice.counting(),
        "the countdown stopped"
    );
    assert!(tracer.enabled(), "held until Running now is read");
    let dest = base.join("out").join("h.zip");
    let saved = b
        .save_selected(
            plan,
            &dest.display().to_string(),
            Box::new(move || drop(hold)),
            &|_, _, _| {},
        )
        .expect("a result");
    assert!(saved.ok, "{}", saved.message);
    assert_eq!(
        *facts.traced.lock().unwrap_or_else(|e| e.into_inner()),
        [true],
        "Running now was read while the countdown traced"
    );
    assert!(!tracer.enabled(), "then tracing went back as it was");
}

/// 01 S213, S251 (REVIEW-DIAG2 10): after a run that didn't end cleanly Suggested takes the older
/// trace copy; a rotation during the countdown renames it (.1 becomes .2), and the zip still holds
/// it beside the trace the countdown recorded. Fails on the old code: chosen copies were matched
/// by name, so `trace.log.1` named the countdown's trace and the chosen copy dropped out.
#[test]
fn a_chosen_copy_renamed_during_the_countdown_stays_in_the_zip() {
    let base = fresh("renamed");
    let logs = base.join("logs");
    std::fs::write(logs.join("system.log"), "started\n").expect("log");
    let copy = logs.join("trace.log.1");
    std::fs::write(&copy, "the previous run's trace\n").expect("copy");
    std::fs::File::options()
        .write(true)
        .open(&copy)
        .and_then(|f| {
            f.set_modified(gremlin_core::clock::program().now() - Duration::from_secs(3600))
        })
        .expect("an hour old");
    let b = backend(&base, None, "", "C:\\Users\\Zed").with_last_run(Arc::new(|| false));
    let mut tree = Tree::waiting(b.parts());
    tree.set_listing(b.list()());
    assert!(
        tree.selected()
            .contains(&("logs".to_owned(), "logs/trace.log.1".to_owned())),
        "Suggested takes the older copy: {:?}",
        tree.selected()
    );
    let mut choice = Choice::new();
    choice.set_trace_first(true);
    let control: Arc<dyn TraceControl> = Arc::new(NoTrace);
    choice.begin_countdown(&control, "r.zip");
    let trace = logs.join("trace.log");
    std::fs::write(&trace, "the countdown, first part\n").expect("trace");
    std::fs::rename(&copy, logs.join("trace.log.2")).expect("rotate the copy");
    std::fs::rename(&trace, &copy).expect("rotate the trace");
    std::fs::write(&trace, "the countdown, second part\n").expect("trace");
    let selection = Selection::of(&tree, "", Some(&choice));
    let plan = b.collect_parts(&selection).expect("a plan");
    choice.end_countdown();
    let dest = base.join("out").join("r.zip");
    let saved = save_quietly(&b, plan, &dest);
    assert!(saved.ok, "{}", saved.message);
    let names = zip_names(&dest);
    for name in ["logs/trace.log", "logs/trace.log.1", "logs/trace.log.2"] {
        assert!(names.contains(&name.to_owned()), "{name}: {names:?}");
    }
}

/// The program's facts of [`Facts`] with a module, a device export, a History file, a window
/// picture and the Windows errors, noting every read the backend asks for. A file is read only
/// through a path or a list these give, so a part of a save that asks none of them reads no file.
struct Noted {
    facts: Facts,
    asked: std::sync::Mutex<Vec<(&'static str, std::thread::ThreadId)>>,
}

impl Noted {
    fn note(&self, what: &'static str) {
        self.asked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((what, std::thread::current().id()));
    }

    /// What was asked since the last take, in order, with the thread that asked.
    fn take_on(&self) -> Vec<(&'static str, std::thread::ThreadId)> {
        std::mem::take(&mut *self.asked.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn take(&self) -> Vec<&'static str> {
        self.take_on().into_iter().map(|(what, _)| what).collect()
    }
}

impl DiagSource for Noted {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        self.note("logs_dir");
        self.facts.logs_dir()
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        self.note("settings_path");
        self.facts.settings_path()
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        self.note("tester_dir");
        self.facts.tester_dir()
    }
    fn devices(&self) -> Value {
        self.note("devices");
        self.facts.devices()
    }
    fn versions(&self) -> Value {
        self.note("versions");
        self.facts.versions()
    }
    fn profile(&self) -> Option<ProfileFacts> {
        self.note("profile");
        self.facts.profile()
    }
    fn window_state(&self) -> Result<String, DiagError> {
        self.note("window_state");
        self.facts.window_state()
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        self.note("recent_lines");
        self.facts.recent_lines()
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        self.note("snapshot_text");
        self.facts.snapshot_text()
    }
    fn log_exception(&self, text: &str) {
        self.facts.log_exception(text);
    }
    fn doctor_text(&self, _scope: gremlin_core::doctor::Scope) -> Option<String> {
        self.note("doctor_text");
        None
    }
    fn folders(&self) -> Vec<diagnostics::Folder> {
        self.note("folders");
        Vec::new()
    }
    fn module_files(&self) -> Vec<(String, String)> {
        self.note("module_files");
        vec![("Stick".to_owned(), "{\"name\": \"Stick\"}".to_owned())]
    }
    fn device_exports(&self) -> Vec<diagnostics::Item> {
        self.note("device_exports");
        vec![("Stick".to_owned(), Ok(b"GMAP".to_vec()))]
    }
    fn history_files(&self) -> Vec<(String, String)> {
        self.note("history_files");
        vec![("a.jsonl".to_owned(), "{}\n".to_owned())]
    }
    fn vjoy_report(&self) -> String {
        self.note("vjoy_report");
        String::new()
    }
    fn window_count(&self) -> usize {
        self.note("window_count");
        1
    }
    fn window_screenshots(&self) -> Vec<diagnostics::Item> {
        self.note("window_screenshots");
        vec![("Main".to_owned(), Ok(b"PNG".to_vec()))]
    }
    fn running_now(&self) -> Vec<gremlin_os_win::diagnostics::RunningSection> {
        self.note("running_now");
        Vec::new()
    }
    fn windows_errors(
        &self,
        _scrub: &dyn Fn(&str) -> String,
    ) -> Result<Vec<gremlin_os_win::event_extract::EventEntry>, String> {
        self.note("windows_errors");
        Ok(Vec::new())
    }
}

/// 01 S212 (the user's answer 4 a, 2026-12-23): Save's part on the window's thread reads only the
/// window state (the one fact only that thread may read); no file, no device export, no History
/// or module file, no Windows Event Log and no window picture. The save worker gathers every
/// selected part and the zip holds them. Fails on the old code: the dialog's collect ran on the
/// window's thread and asked for all of them there.
#[test]
fn the_window_threads_part_of_a_save_reads_no_file_and_no_event_log() {
    let base = fresh("windowpart");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let facts = Arc::new(Noted {
        facts: Facts {
            base: base.clone(),
            profile: None,
        },
        asked: std::sync::Mutex::new(Vec::new()),
    });
    let b = RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc {
            qt_desktop: String::new(),
            userprofile: "C:\\Users\\Zed".to_owned(),
        }),
        clock(),
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)));
    let pair = |part: &str, name: &str| (part.to_owned(), name.to_owned());
    let selection = Selection {
        files: vec![
            pair("logs", "logs/system.log"),
            pair("modules", "modules/Stick/module.json"),
            pair("exports", "exports/Stick.gmap"),
            pair("history", "history/a.jsonl"),
            pair("screenshots", diagnostics::SHOTS_ROW),
            pair("windows-errors", "windows-errors.txt"),
        ],
        listed_at: vec![(
            "logs/system.log".to_owned(),
            gremlin_core::clock::program().now(),
        )],
        description: "It stops.".to_owned(),
        trace_since: None,
    };
    let order = b.collect_parts(&selection).expect("an order");
    assert_eq!(
        facts.take(),
        vec!["window_state"],
        "the window's thread read more than the window state"
    );
    let dest = base.join("out").join("worker.zip");
    // The save worker: another thread than the window's (this test's).
    let window = std::thread::current().id();
    let saved = std::thread::scope(|scope| {
        scope
            .spawn(|| save_quietly(&b, order, &dest))
            .join()
            .expect("the worker")
    });
    assert!(saved.ok, "{}", saved.message);
    let asked_on = facts.take_on();
    assert!(
        asked_on.iter().all(|(_, thread)| *thread != window),
        "every read of the save ran on the worker: {asked_on:?}"
    );
    let asked: Vec<&str> = asked_on.iter().map(|(what, _)| *what).collect();
    // Running now is the last read of the gather (tracing is put back after it, 01 S213).
    let running = asked
        .iter()
        .position(|what| *what == "running_now")
        .expect("Running now was read");
    for part in [
        "module_files",
        "device_exports",
        "history_files",
        "windows_errors",
        "window_screenshots",
    ] {
        let at = asked.iter().rposition(|what| *what == part);
        assert!(
            at.is_some_and(|at| at < running),
            "{part} before Running now: {asked:?}"
        );
    }
    for read in [
        "logs_dir",
        "module_files",
        "device_exports",
        "history_files",
        "windows_errors",
        "window_screenshots",
        "running_now",
    ] {
        assert!(
            asked.contains(&read),
            "{read} on the save worker: {asked:?}"
        );
    }
    assert!(
        !asked.contains(&"window_state"),
        "the window state is the window's thread's: {asked:?}"
    );
    let names = zip_names(&dest);
    for name in [
        "logs/system.log",
        "modules/Stick/module.json",
        "exports/Stick.gmap",
        "history/a.jsonl",
        "screenshots/Main.png",
        "windows-errors.txt",
    ] {
        assert!(names.contains(&name.to_owned()), "{name}: {names:?}");
    }
}

/// 01 S240 (DIAG-FIX3-LEFT 5): a save writes the very texts it checked. Here the log gains a
/// line with an email address right after the save's check has read it (the check's progress
/// is told then): the zip holds the log as checked, so the new line is not in it unchecked, and
/// the box's check describes the zip. Fails on the old code: the save checked the files, then
/// the zip read them again, so the line went into the zip and the check never saw it.
#[test]
fn a_save_writes_the_very_texts_it_checked() {
    let base = fresh("readonce");
    let log = base.join("logs").join("system.log");
    std::fs::write(&log, "started\n").expect("log");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let selection = Selection {
        files: vec![("logs".to_owned(), "logs/system.log".to_owned())],
        ..Selection::default()
    };
    let dest = base.join("out").join("once.zip");
    let grown = std::sync::atomic::AtomicBool::new(false);
    let saved = b
        .save_selected(
            b.collect_parts(&selection).expect("an order"),
            &dest.display().to_string(),
            Box::new(|| {}),
            &|done, total, file| {
                let after_the_log = file == "logs/system.log" && done == total && total > 0;
                if after_the_log && !grown.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let mut f = std::fs::OpenOptions::new()
                        .append(true)
                        .open(&log)
                        .expect("the log");
                    std::io::Write::write_all(&mut f, b"mail pilot@example.net\n").expect("grow");
                }
            },
        )
        .expect("a result");
    assert!(saved.ok, "{}", saved.message);
    assert!(
        grown.load(std::sync::atomic::Ordering::SeqCst),
        "the log grew during the save"
    );
    let entries = zip_entries(&dest, &base);
    let text = entries
        .iter()
        .find(|e| e["name"] == "logs/system.log")
        .map(|e| s(&e["text"]))
        .expect("the log is in the zip");
    assert_eq!(text, "started\n", "the zip holds the log as checked");
    let check = saved.check.expect("checked");
    assert_eq!(check.lines, 0, "{check:?}");
}

/// 01 S240, 13 S93 (DIAG-FIX3-LEFT 7): `support.bundle`'s save lists every entry the zip was
/// written with (the .gmap exports and window pictures too) and counts what is in the texts it
/// wrote, never the matched text. Fails on the old code: `save_bundle` did not exist, and the
/// call counted and listed the files before the write read them again.
#[test]
fn a_bundle_save_lists_and_counts_what_it_wrote() {
    let base = fresh("bundlesave");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let mut plan = plan_of(bundle_plan(&b, false).expect("a plan"));
    plan.exports = vec![("Stick".to_owned(), Ok(vec![1, 2, 3]))];
    plan.screenshots = vec![("Main".to_owned(), Ok(vec![4]))];
    std::fs::write(
        base.join("logs").join("system.log"),
        "started; mail pilot@example.net\n",
    )
    .expect("log");
    let dest = base.join("out").join("bundle.zip");
    std::fs::create_dir_all(dest.parent().expect("folder")).expect("folder");
    let saved = b
        .save_bundle(Box::new(plan), &dest.display().to_string())
        .expect("a result");
    assert!(saved.ok, "{}", saved.message);
    assert_eq!(
        saved.files,
        zip_names(&dest),
        "the list is the zip's entries"
    );
    assert!(
        saved.files.contains(&"exports/Stick.gmap".to_owned()),
        "{:?}",
        saved.files
    );
    assert!(
        saved.files.contains(&"screenshots/Main.png".to_owned()),
        "{:?}",
        saved.files
    );
    assert_eq!(saved.privacy["counts"]["email"], 1, "{}", saved.privacy);
    let shown = saved.privacy.to_string();
    assert!(
        !shown.contains("example.net"),
        "never the matched text: {shown}"
    );
}

/// A plan another program made answers nothing, so the call reports the failure text.
#[test]
fn a_bundle_save_of_another_plan_saves_nothing() {
    let base = fresh("bundlealien");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    assert!(b.save_bundle(Box::new(5_u8), "x.zip").is_none());
}

mod save_tests;
