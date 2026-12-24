// SPDX-License-Identifier: GPL-3.0-only

//! The dialog's save and `support.bundle` off the window's thread (01 S212, S213, S240, S254;
//! 13 S93), driven through the Qt-free parts the model uses: [`run_save`], `save::save`,
//! [`DiagnosticsBackend::collect`] and [`DiagnosticsBackend::gather_bundle`].

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use super::checked_save::Noted;
use super::trace_first::Switch;
use super::*;
use crate::diagnostics_window::{run_save, Diagnostics, DiagnosticsEnv};
use crate::test_log::{capture_logs, logged};

/// Sets its flag when it is dropped: moved into a `read` closure, it tells that the closure was
/// called or thrown away (a panic unwinding the save drops it), which is when tracing goes back.
struct Ended(Arc<AtomicBool>);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// A hook a read runs before it answers.
type Hook = Box<dyn Fn() + Send + Sync>;

/// The program's facts of [`Facts`] with a hook on two reads: the device list (a part's read: a
/// hook that panics is a read that raises) and Running now (the gather's last read).
struct Hooked {
    facts: Facts,
    devices: Hook,
    running_now: Hook,
}

impl Hooked {
    fn new(base: &Path, devices: Hook, running_now: Hook) -> Hooked {
        Hooked {
            facts: Facts {
                base: base.to_path_buf(),
                profile: None,
            },
            devices,
            running_now,
        }
    }
}

impl DiagSource for Hooked {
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
        (self.devices)();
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
        (self.running_now)();
        self.facts.running_now()
    }
}

/// A hook that does nothing.
fn quiet() -> Hook {
    Box::new(|| {})
}

/// A trace-first save whose countdown ran out: the plan's order for `files` (with the
/// countdown's start) and the countdown's hold, which keeps tracing on until `read` drops it.
fn counted_down(
    b: &RustDiagnosticsBackend,
    files: &[(&str, &str)],
) -> (
    Plan,
    Selection,
    crate::diagnostics_window::choice::TraceHold,
) {
    let mut choice = Choice::new();
    choice.set_trace_first(true);
    choice.set_minutes("1");
    choice.begin_countdown(&b.trace(), "h.zip");
    assert!((0..60).find_map(|_| choice.tick()).is_some());
    let selection = Selection {
        files: files
            .iter()
            .map(|(part, name)| ((*part).to_owned(), (*name).to_owned()))
            .collect(),
        ..Selection::of(&Tree::waiting(Vec::new()), "", Some(&choice))
    };
    let order = b.collect_parts(&selection).expect("an order");
    let hold = choice.hold_tracing().expect("a hold");
    (order, selection, hold)
}

fn backend_over(
    facts: Arc<dyn ProgramFacts>,
    tracer: Arc<dyn TraceControl>,
    clock: Arc<dyn Clock>,
) -> RustDiagnosticsBackend {
    RustDiagnosticsBackend::new(
        facts,
        Arc::new(Pc {
            qt_desktop: String::new(),
            userprofile: "C:\\Users\\Zed".to_owned(),
        }),
        clock,
        tracer,
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)))
}

fn noted(base: &Path) -> (Arc<Noted>, RustDiagnosticsBackend) {
    let facts = Arc::new(Noted {
        facts: Facts {
            base: base.to_path_buf(),
            profile: None,
        },
        asked: Mutex::new(Vec::new()),
    });
    let b = backend_over(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(NoTrace),
        clock(),
    );
    (facts, b)
}

fn log_selection() -> Selection {
    Selection {
        files: vec![("logs".to_owned(), "logs/system.log".to_owned())],
        ..Selection::default()
    }
}

/// The result the worker told, and the tracing state when it was told.
type Told = Mutex<Vec<(Saved, bool)>>;

/// 01 S212, S240, 13 S93 (SAVE-FIX2 SF2): support.bundle's part on the window's thread reads the
/// window state and nothing else; no module file, History file, device export or doctor check
/// (which makes and deletes a probe file). The gather reads them all, off that thread, with
/// Running now. Fails on the old code: `collect` read every default part on the window's thread.
#[test]
fn support_bundles_window_thread_part_reads_no_file() {
    let base = fresh("bundlewin");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let (facts, b) = noted(&base);
    let order = b.collect(false).expect("an order");
    assert_eq!(
        facts.take(),
        vec!["window_state"],
        "the window's thread read more than the window state"
    );
    let window = std::thread::current().id();
    let plan = std::thread::scope(|scope| {
        scope
            .spawn(|| b.gather_bundle(order))
            .join()
            .expect("the gather")
    });
    assert!(plan.is_some(), "the plan is made");
    let asked_on = facts.take_on();
    assert!(
        asked_on.iter().all(|(_, thread)| *thread != window),
        "the gather ran off the window's thread: {asked_on:?}"
    );
    let asked: Vec<&str> = asked_on.iter().map(|(what, _)| *what).collect();
    for read in [
        "module_files",
        "history_files",
        "device_exports",
        "doctor_text",
        "running_now",
    ] {
        assert!(asked.contains(&read), "{read} in the gather: {asked:?}");
    }
    // A-SAVE-1 (01 S254): Running now is the gather's last read, after every other one.
    assert_eq!(
        asked.last(),
        Some(&"running_now"),
        "Running now is read last: {asked:?}"
    );
    assert!(
        !asked.contains(&"window_state"),
        "the window state was read once, on the window's thread: {asked:?}"
    );
}

/// A bundle order of another kind makes no plan.
#[test]
fn gather_bundle_refuses_an_order_it_did_not_make() {
    let base = fresh("bundlealien");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    assert!(b.gather_bundle(Box::new(5_u8)).is_none());
}

/// 01 S213, S240 (SAVE-FIX2 SF5): every way a save ends without a zip still tells `read` (a
/// countdown's hold is released) and tells the dialog a failure once: a plan of another type, and
/// a plan that can't be gathered (the program clock can't be read; the reason is logged).
/// Fails on the old code: no test drove these paths, and the failure reason was dropped.
#[test]
fn a_save_that_makes_no_zip_still_releases_the_hold_and_tells_a_failure() {
    capture_logs();
    let base = fresh("nozip");
    let dest = base.join("out").join("none.zip").display().to_string();
    let before_epoch = std::time::UNIX_EPOCH - Duration::from_secs(1);
    let broken_clock: Arc<dyn Clock> = Arc::new(VirtualClock::new(before_epoch, Duration::ZERO));
    let b = backend_over(
        Arc::new(Facts {
            base: base.clone(),
            profile: None,
        }),
        Arc::new(NoTrace),
        broken_clock,
    );
    let plans: Vec<(&str, Plan)> = vec![
        ("another type", Box::new(5_u8)),
        (
            "no clock",
            b.collect_parts(&log_selection()).expect("an order"),
        ),
    ];
    for (what, plan) in plans {
        let ended = Arc::new(AtomicBool::new(false));
        let hold = Ended(Arc::clone(&ended));
        let told: Told = Mutex::new(Vec::new());
        run_save(
            &b,
            plan,
            &dest,
            Box::new(move || drop(hold)),
            &|_, _, _| {},
            |saved| {
                told.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((saved, true))
            },
        );
        assert!(ended.load(Ordering::SeqCst), "{what}: the hold is released");
        let told = told.into_inner().unwrap_or_else(|e| e.into_inner());
        assert_eq!(told.len(), 1, "{what}: told once");
        assert!(!told[0].0.ok, "{what}");
        assert_eq!(told[0].0.message, b.failure_text(&dest), "{what}");
        assert!(!Path::new(&dest).exists(), "{what}: no zip");
    }
    assert!(logged("ERROR: Diagnostics: collect failed"));
    assert!(logged(
        "WARN: Diagnostics: the plan couldn't be made: the time cannot be shown"
    ));
}

/// 01 S213, S212 (SAVE-FIX2 SF1, SF5; D-SAVE4d): a panic while the worker gathers (a part's read
/// raises) puts tracing back (the hold goes with the unwind) and still tells the dialog a failure,
/// once, so the dialog is not left busy and the next Save starts. The result goes to the model the
/// way the model's own hand-off gives it ([`Diagnostics::finish_saved`], what the queued result
/// runs on the model's thread), not set by hand. The thread owner catches and logs the panic
/// itself; here the panic reaches the test. Fails on the old code: the result was queued after
/// the call that panicked, so the dialog stayed busy for good; and a hand-off that left `busy`
/// set passed the old test, which cleared it itself.
#[test]
fn a_panic_in_the_save_worker_ends_the_save_with_a_failure_and_a_free_dialog() {
    struct Env;
    impl DiagnosticsEnv for Env {
        fn to_local_path(&self, url: &str) -> String {
            url.to_owned()
        }
        fn collect(&self, _selection: &Selection) -> bool {
            true
        }
        fn failure_text(&self, dest: &str) -> String {
            format!("Diagnostics not saved. {dest}")
        }
        fn start_save(&self, _dest: &str) -> bool {
            true
        }
        fn log_error(&self, _text: &str) {}
    }
    let base = fresh("panicsave");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let tracer = Arc::new(Switch::default());
    let b = backend_over(
        Arc::new(Hooked::new(
            &base,
            Box::new(|| panic!("a part's read raised")),
            quiet(),
        )),
        Arc::clone(&tracer) as Arc<dyn TraceControl>,
        clock(),
    );
    // A trace-first save: the countdown ran out and its hold keeps tracing on.
    let (order, selection, hold) = counted_down(&b, &[("logs", "logs/system.log")]);
    assert!(tracer.enabled(), "held on until Running now is read");
    let dest = base.join("out").join("p.zip").display().to_string();
    let mut model = Diagnostics::new(Arc::new(Env));
    assert!(model.save_async(&dest, &selection));
    assert!(model.busy());
    let told: Told = Mutex::new(Vec::new());
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        run_save(
            &b,
            order,
            &dest,
            Box::new(move || drop(hold)),
            &|_, _, _| {},
            // The model's hand-off: what its queued result runs on its thread.
            |saved| {
                let tracing = tracer.enabled();
                model.finish_saved(&saved);
                told.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((saved, tracing));
            },
        );
    }));
    assert!(outcome.is_err(), "the panic goes on to the thread owner");
    let told = told.into_inner().unwrap_or_else(|e| e.into_inner());
    assert_eq!(told.len(), 1, "the dialog is told once");
    let (saved, tracing_when_told) = &told[0];
    assert!(!saved.ok);
    assert_eq!(saved.message, b.failure_text(&dest));
    assert!(
        !tracing_when_told,
        "tracing was back before the dialog was told"
    );
    assert!(!model.busy(), "the dialog is not busy");
    assert_eq!(model.message(), b.failure_text(&dest), "the result line");
    assert_eq!(model.saved_path(), None, "no zip to show");
    assert!(model.save_async(&dest, &selection), "the next Save starts");
}

/// 01 S213, S254 (SAVE-FIX2 SF5; D-SAVE4d): through the model's own hand-off ([`run_save`] with
/// the countdown's hold as `read`), the steps come in this order and no other: Running now is
/// read while the countdown's tracing is still on, the hold goes right after (before the zip's
/// texts are checked and before the zip is written), then the check, and the dialog is told last,
/// with tracing already back. Fails on the old code's test: it pinned only that Running now saw
/// tracing on and the dialog saw it off, so a save that put tracing back after writing the zip
/// passed it; this one fails on that save (the hold would go after the check, with the zip there).
#[test]
fn the_hold_is_released_after_running_now_and_before_the_dialog_is_told() {
    let base = fresh("holdhand");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let tracer = Arc::new(Switch::default());
    let steps: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let step = |steps: &Arc<Mutex<Vec<&'static str>>>, what: &'static str| {
        steps.lock().unwrap_or_else(|e| e.into_inner()).push(what);
    };
    let running = {
        let (steps, tracer) = (Arc::clone(&steps), Arc::clone(&tracer));
        Box::new(move || {
            let what = if tracer.enabled() {
                "running now, tracing on"
            } else {
                "running now, tracing off"
            };
            step(&steps, what);
        })
    };
    let b = backend_over(
        Arc::new(Hooked::new(&base, quiet(), running)),
        Arc::clone(&tracer) as Arc<dyn TraceControl>,
        clock(),
    );
    let (order, _, hold) = counted_down(
        &b,
        &[("logs", "logs/system.log"), ("logs", "running-now.txt")],
    );
    let dest = base.join("out").join("h.zip").display().to_string();
    let read = {
        let (steps, dest) = (Arc::clone(&steps), dest.clone());
        Box::new(move || {
            let zip_there =
                Path::new(&dest).exists() || Path::new(&format!("{dest}.part")).exists();
            step(
                &steps,
                if zip_there {
                    "hold released, zip there"
                } else {
                    "hold released"
                },
            );
            drop(hold);
        })
    };
    let told: Told = Mutex::new(Vec::new());
    run_save(
        &b,
        order,
        &dest,
        read,
        &|_, _, _| {
            let mut steps = steps.lock().unwrap_or_else(|e| e.into_inner());
            if steps.last() != Some(&"checking") {
                steps.push("checking");
            }
        },
        |saved| {
            let tracing = tracer.enabled();
            step(&steps, "told");
            told.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((saved, tracing));
        },
    );
    let told = told.into_inner().unwrap_or_else(|e| e.into_inner());
    assert_eq!(told.len(), 1);
    assert!(told[0].0.ok, "{}", told[0].0.message);
    assert!(!told[0].1, "tracing was back when the dialog was told");
    assert_eq!(
        *steps.lock().unwrap_or_else(|e| e.into_inner()),
        [
            "running now, tracing on",
            "hold released",
            "checking",
            "told"
        ],
        "Running now with the countdown's tracing, then the hold, then the check and the zip"
    );
    assert!(Path::new(&dest).exists(), "the zip was written");
}
