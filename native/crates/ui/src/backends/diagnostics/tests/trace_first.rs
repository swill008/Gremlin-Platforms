// SPDX-License-Identifier: GPL-3.0-only

//! Save Diagnostics' trace-first countdown through the backend (01 S213): the tracer control, the
//! trace a countdown records, and tracing as the countdown set it until Running now is read.

use super::*;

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

/// A tracer that only switches on and off; one device is ticked and every row is on, so a
/// countdown adds nothing else.
#[derive(Default)]
pub(super) struct Switch(std::sync::atomic::AtomicBool);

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
pub(super) struct TracedFacts {
    pub(super) facts: Facts,
    pub(super) tracer: Arc<Switch>,
    pub(super) traced: std::sync::Mutex<Vec<bool>>,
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

/// 01 S213 (SF3 fix 2): the only stick ticked on the Trace tab is unplugged, so nothing would
/// trace; the countdown then traces every plugged-in stick, as it does when none is ticked, and
/// puts back only what it added. Fails on the old code: the unplugged stick counted as ticked, the
/// fallback never ran and the countdown traced no stick.
#[test]
fn a_countdown_whose_only_ticked_stick_is_unplugged_traces_the_plugged_in_ones() {
    use crate::trace_window::Device;
    struct Targets;
    impl TraceTargets for Targets {
        fn connected_devices(&self) -> Vec<Device> {
            let stick = |n: u128, connected: bool| Device {
                uid: core_trace::uuid_text(n),
                name: format!("Stick {n}"),
                axes: Vec::new(),
                buttons: 0,
                hats: 0,
                connected,
                last_seen: None,
            };
            vec![stick(7, true), stick(8, false)]
        }
        fn targets(&self, _device: &str) -> std::collections::HashMap<(String, i32), String> {
            Default::default()
        }
    }
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO)),
        None,
    );
    tracer.set_device(8, true);
    let control: Arc<dyn TraceControl> =
        Arc::new(TracerControl::new(tracer.clone(), Arc::new(Targets)));
    assert!(
        control.ticked_devices().is_empty(),
        "unplugged traces nothing"
    );
    let mut choice = Choice::new();
    choice.begin_countdown(&control, "x.zip");
    assert_eq!(
        tracer.ticked_devices(),
        vec![7, 8],
        "the plugged-in stick traces"
    );
    assert!(tracer.enabled());
    choice.end_countdown();
    assert_eq!(tracer.ticked_devices(), vec![8], "the person's tick stays");
    assert!(!tracer.enabled());
}

/// 01 S213, S146 (2): the countdown clears only the "all" flag it set, so a control the person
/// ticked on the Trace tab stays selected when the countdown ends. Fails on the old code:
/// `tick_device(.., false)` took the stick's whole entry out through `Tracer::set_device`, the
/// ticked control with it.
#[test]
fn the_countdowns_end_keeps_a_control_selected_on_the_tab() {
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
    tracer.set_tick(7, core_trace::Kind::Button, 3, true);
    let control = TracerControl::new(tracer.clone(), Arc::new(Targets));
    control.tick_device(&core_trace::uuid_text(7), true);
    assert!(tracer.device_ticks(7).all, "the countdown ticked the stick");
    control.tick_device(&core_trace::uuid_text(7), false);
    assert!(!tracer.device_ticks(7).all);
    assert!(
        tracer.ticked(7, core_trace::Kind::Button, 3),
        "the person's control stays selected"
    );
    assert_eq!(tracer.ticked_devices(), vec![7]);
}
