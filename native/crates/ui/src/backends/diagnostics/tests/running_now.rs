// SPDX-License-Identifier: GPL-3.0-only

//! When Save Diagnostics reads Running now (01 S254): never on the window's thread, never in
//! `support.bundle`'s collect.

use super::*;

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
    let saved = b
        .save_bundle(plan, &dest.display().to_string())
        .expect("a result");
    assert!(saved.ok, "{}", saved.message);
    assert!(zip_names(&dest).contains(&"running-now.txt".to_owned()));
}
