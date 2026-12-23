// SPDX-License-Identifier: GPL-3.0-only

//! `support.bundle`'s privacy answer (01 S240, setting 34 a), checked with the zip it writes, and
//! where it reads Running now (01 S254). Each test says how it fails on the old code.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_os_win::diagnostics::{DiagError, DiagSource, ProfileFacts, RunningSection};

use super::*;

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
    /// The logs folder, when the zip is to hold logs.
    logs: Option<PathBuf>,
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
        self.logs
            .clone()
            .ok_or_else(|| DiagError::NotSetUp("not asked".into()))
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

/// The control API's parts over `backend` and a test home `dir`.
fn parts_for(backend: Arc<dyn DiagnosticsBackend>, dir: &std::path::Path) -> Parts {
    Parts {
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
        home: dir.to_path_buf(),
        test_mode: true,
    }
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
        logs: None,
    });
    let backend: Arc<dyn DiagnosticsBackend> = Arc::new(RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc),
        Arc::new(SystemClock),
        Arc::new(NoTrace),
    ));
    let dir = temp_dir("running");
    let p = parts_for(backend, &dir);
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

/// The program clock, which also adds a line with an email address to a log each time it is
/// read: a log that grows while the call runs.
struct GrowingLog {
    clock: SystemClock,
    log: PathBuf,
    reads: std::sync::atomic::AtomicUsize,
}

impl Clock for GrowingLog {
    fn now(&self) -> std::time::SystemTime {
        use std::io::Write;
        let n = self.reads.fetch_add(1, Ordering::SeqCst);
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.log)
            .expect("the log");
        writeln!(file, "mail grown{n}@example.net").expect("a line");
        self.clock.now()
    }
    fn monotonic(&self) -> std::time::Duration {
        self.clock.monotonic()
    }
    fn sleep(&self, duration: std::time::Duration) {
        self.clock.sleep(duration);
    }
    fn wait_timeout(
        &self,
        event: &gremlin_core::sync::Event,
        duration: std::time::Duration,
    ) -> bool {
        self.clock.wait_timeout(event, duration)
    }
    fn call_after(
        &self,
        name: &str,
        delay: std::time::Duration,
        f: gremlin_core::clock::TimerFn,
    ) -> gremlin_core::threads::TimerHandle {
        self.clock.call_after(name, delay, f)
    }
}

/// 01 S240 (DIAG-FIX3-LEFT 7), 13 S93: support.bundle's `privacy` and `files` describe the zip it
/// wrote, because the zip writes the very texts that were checked. A log that gains a line
/// while the save runs (here the program clock adds one each time it is read, and the save reads
/// it once for the zip's time stamp) is checked and written together, never one without the
/// other. Fails on the old code: support.bundle checked the files, then the backend read them
/// again to write, so the zip held an email address the answer's counts did not include.
#[test]
fn bundle_counts_describe_the_zip_it_wrote() {
    use gremlin_ui::backends::diagnostics::{ProgramFacts, RustDiagnosticsBackend};
    let dir = temp_dir("checked");
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).expect("logs");
    let log = logs.join("system.log");
    std::fs::write(&log, "started\n").expect("log");
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    api.set_main_runner(Box::new(|_, handler, args, _| handler(&args)));
    let facts = Arc::new(Facts {
        in_hop: Arc::new(AtomicBool::new(false)),
        reads: Mutex::new(Vec::new()),
        logs: Some(logs),
    });
    let clock = Arc::new(GrowingLog {
        clock: SystemClock,
        log,
        reads: std::sync::atomic::AtomicUsize::new(0),
    });
    let backend: Arc<dyn DiagnosticsBackend> = Arc::new(RustDiagnosticsBackend::new(
        facts as Arc<dyn ProgramFacts>,
        Arc::new(Pc),
        clock,
        Arc::new(NoTrace),
    ));
    let p = parts_for(backend, &dir);
    let api = Arc::new(api);
    let mut args = Map::new();
    args.insert("name".into(), json!("checked.zip"));
    let answer = support_bundle(&p, &Arc::downgrade(&api), &args).expect("the zip");
    let path = answer["path"].as_str().expect("path").to_owned();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).expect("zip")).expect("archive");
    let mut held = 0;
    let mut names = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        names.push(entry.name().map(|n| n.into_owned()).unwrap_or_default());
        let mut text = String::new();
        if std::io::Read::read_to_string(&mut entry, &mut text).is_ok() {
            held += text.matches("@example.net").count();
        }
    }
    assert!(held >= 1, "the log grew while the call ran: {names:?}");
    assert_eq!(
        answer["privacy"]["counts"]["email"], held,
        "the counts are of what the zip holds: {answer}"
    );
    let files: Vec<String> = answer["files"]
        .as_array()
        .expect("files")
        .iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    assert_eq!(files, names, "the list is of the entries the zip holds");
    let _ = std::fs::remove_dir_all(&dir);
}
