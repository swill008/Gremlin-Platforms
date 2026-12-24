// SPDX-License-Identifier: GPL-3.0-only

//! The diagnostics calls over fakes: a real tracer and thread list, fake devices, beats,
//! Save Diagnostics backend and update state. Every test fails on the old code (the calls, or
//! the owner function they stand on, did not exist).

use std::collections::HashMap;
use std::fs;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::control::{timeout_error, ControlApi};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::stop_on;
use gremlin_core::trace_response::Part;
use gremlin_ui::diagnostics_window::{BundleSaved, Plan};
use gremlin_ui::trace_window::Device;
use gremlin_ui::update::StatusSnapshot;
use serde_json::json;
use std::sync::Mutex;

use super::bundle::reserve_new;
use super::latency::{measure, LatencyPort};
use super::ports::{HealthPort, InputBeat, UpdateFacts, UpdatesPort};
use super::*;

const STICK: &str = "11111111-2222-3333-4444-555555555555";
const OTHER: &str = "99999999-2222-3333-4444-555555555555";

/// One plugged-in stick; the unplugged devices with settings come from the tracer through the
/// program's own tree (`tree_devices`, named by the one rule).
struct FakeTargets {
    tracer: Tracer,
}

impl TraceTargets for FakeTargets {
    fn connected_devices(&self) -> Vec<Device> {
        let plugged = vec![Device {
            uid: STICK.to_owned(),
            name: "Test Stick".to_owned(),
            axes: vec![(1, "X".to_owned())],
            buttons: 2,
            hats: 1,
            connected: true,
            last_seen: None,
        }];
        crate::trace_targets::tree_devices(
            &self.tracer,
            plugged,
            &|_| String::new(),
            &crate::trace_targets::LastSeen::default(),
            &(Arc::new(|_: &[String]| Vec::new()) as crate::trace_targets::LibrarySeen),
        )
    }

    fn targets(&self, _device: &str) -> HashMap<(String, i32), String> {
        HashMap::from([(("button".to_owned(), 1), "\u{2192} vJoy 1 B1".to_owned())])
    }
}

struct FakeHealth {
    running: bool,
    /// The limit (ms) the latest input check was given.
    asked: Arc<std::sync::atomic::AtomicU64>,
}

impl HealthPort for FakeHealth {
    fn input(&self) -> Option<InputBeat> {
        Some(InputBeat {
            running: self.running,
            silent: Duration::from_millis(120),
        })
    }
    fn window_silent(&self) -> Option<Duration> {
        Some(Duration::from_millis(40))
    }
    fn watchdog_running(&self) -> bool {
        true
    }
    fn input_answers(&self, limit: Duration) -> bool {
        self.asked.store(
            u64::try_from(limit.as_millis()).unwrap_or(u64::MAX),
            std::sync::atomic::Ordering::SeqCst,
        );
        true
    }
    fn dropped_events(&self) -> u64 {
        7
    }
}

/// A Save Diagnostics backend that writes a small file where the zip would go.
struct FakeBundle;

impl DiagnosticsBackend for FakeBundle {
    fn to_local_path(&self, url: &str) -> String {
        url.to_owned()
    }
    fn collect(&self, include_profile: bool) -> Option<Plan> {
        Some(Box::new(include_profile))
    }
    fn gather_bundle(&self, order: Plan) -> Option<Plan> {
        let include_profile = *order.downcast::<bool>().ok()?;
        Some(Box::new(gremlin_os_win::diagnostics::Plan {
            versions: json!({"program": "test"}),
            devices: json!([]),
            profile_text: include_profile.then(|| "<profile/>".to_owned()),
            ..Default::default()
        }))
    }
    fn save_selected(
        &self,
        _plan: Plan,
        _dest: &str,
        _read: Box<dyn FnOnce() + Send>,
        _progress: gremlin_ui::diagnostics_window::CheckProgress<'_>,
    ) -> Option<gremlin_ui::diagnostics_window::Saved> {
        None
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
        format!("Diagnostics not saved. {dest}")
    }
    fn save_bundle(&self, plan: Plan, dest: &str) -> Option<BundleSaved> {
        fs::write(dest, b"zip").ok()?;
        let plan = plan.downcast::<gremlin_os_win::diagnostics::Plan>().ok()?;
        let mut files = vec!["versions.json".to_owned()];
        if plan.profile_text.is_some() {
            files.push("profile/profile.xml".to_owned());
        }
        Some(BundleSaved {
            ok: true,
            message: format!("Diagnostics saved to {dest}."),
            files,
            privacy: json!({"counts": {}, "places": []}),
        })
    }
    fn desktop_folder(&self) -> String {
        String::new()
    }
    fn default_file(&self) -> String {
        "C:\\Users\\x\\Desktop\\Gremlin-Platforms diagnostics 2026-12-19 2032.zip".to_owned()
    }
    fn log_start_failed(&self, _error: &str) {}
}

struct FakeUpdates;

impl UpdatesPort for FakeUpdates {
    fn facts(&self) -> Option<UpdateFacts> {
        Some(UpdateFacts {
            version: "2.0.6".to_owned(),
            install_kind: "installed".to_owned(),
            offline: true,
            check_on_start: true,
            skipped_version: "2.0.7".to_owned(),
            last_run_version: "2.0.5".to_owned(),
            pending: (String::new(), String::new()),
            feed: String::new(),
            updates_dir: "E:\\updates".to_owned(),
            window: Some(StatusSnapshot {
                phase: "available".to_owned(),
                latest_version: "2.0.9".to_owned(),
                can_install: true,
                received: 5,
                total: 300,
                failed_version: String::new(),
                error: String::new(),
            }),
            found: vec![("2.0.9".to_owned(), Some("2026-12-01".to_owned()))],
        })
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-diag-calls-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn registry() -> &'static Registry {
    Box::leak(Box::new(Registry::new()))
}

fn parts(tag: &str) -> Parts {
    let dir = temp_dir(tag);
    let notes = dir.join("release-notes");
    fs::create_dir_all(&notes).unwrap();
    fs::write(
        notes.join("2.0.6.md"),
        "## What's new in 2.0.6\n\nReleased 2026-12-19\n\n- Something new.\n",
    )
    .unwrap();
    fs::write(
        notes.join("2.0.5.md"),
        "## What's new in 2.0.5\n\n- Older.\n",
    )
    .unwrap();
    let tracer = Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
    Parts {
        tracer: tracer.clone(),
        targets: Some(Arc::new(FakeTargets { tracer })),
        health: Some(Arc::new(FakeHealth {
            running: true,
            asked: Arc::default(),
        })),
        engine: None,
        threads: registry(),
        bundle: Arc::new(|| Some(Arc::new(FakeBundle) as Arc<dyn DiagnosticsBackend>)),
        updates: Arc::new(FakeUpdates),
        notes_dir: notes,
        version: "2.0.6".to_owned(),
        banner: Arc::new(|| Some(vec!["2.0.6".to_owned()])),
        data_dir: dir.join("Gremlin Platforms"),
        home: dir,
        test_mode: true,
    }
}

fn api_of(parts: Parts) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register(&api, parts);
    api
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

/// Every call is registered and listed by help; without the registration each is
/// `unknown_call` (the old code).
#[test]
fn the_diagnostics_calls_are_registered() {
    let names = [
        "trace.read",
        "trace.set",
        "trace.controls",
        "perf.response",
        "perf.latency",
        "threads.list",
        "program.ping",
        "support.bundle",
        "updates.status",
        "whatsnew.list",
        "whatsnew.get",
    ];
    let blank = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    for name in names {
        assert_eq!(
            blank.dispatch(name, None)["code"],
            json!("unknown_call"),
            "{name}"
        );
    }
    let api = api_of(parts("registered"));
    let help = api.dispatch("help", None).to_string();
    for name in names {
        assert!(help.contains(name), "{name} is listed by help");
        assert!(api.has_call(name), "{name}");
    }
    for name in [
        "trace.read",
        "perf.response",
        "threads.list",
        "updates.status",
        "whatsnew.list",
    ] {
        assert!(
            api.is_read(name),
            "{name} only reads (wait.until may poll it)"
        );
    }
    assert!(!api.is_read("trace.set"));
}

/// trace.read follows the ring by running number and filters like the tab; a bad point is
/// `bad_args`. The old code had no number to follow and no call.
#[test]
fn trace_read_follows_the_ring_by_number() {
    let p = parts("trace-read");
    p.tracer.set_enabled(true);
    let tracer = p.tracer.clone();
    let api2 = api_of(p);
    let first = api2.dispatch("trace.read", None);
    assert_eq!(result(&first)["tracing"], json!(true));
    // The first line of a day also writes a date line: get that out of the way.
    tracer.event("warm up");
    let base = tracer.added();
    tracer.event("one");
    tracer.event("two apples");
    tracer.warn(trace::TIMING, "", "slow thing");
    let all = api2.dispatch("trace.read", Some(&json!({"after": base})));
    let lines = result(&all)["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 3, "{all}");
    assert_eq!(lines[0]["detail"], json!("one"));
    assert_eq!(lines[0]["n"].as_u64().unwrap(), base + 1);
    let next = result(&all)["next"].as_u64().unwrap();
    assert_eq!(next, tracer.added());
    // Read on: nothing new.
    let again = api2.dispatch("trace.read", Some(&json!({"after": next})));
    assert_eq!(result(&again)["lines"], json!([]));
    // Filters.
    let find = api2.dispatch(
        "trace.read",
        Some(&json!({"after": base, "find": "APPLES"})),
    );
    assert_eq!(result(&find)["lines"].as_array().unwrap().len(), 1);
    let warn = api2.dispatch(
        "trace.read",
        Some(&json!({"after": base, "warnings": true})),
    );
    assert_eq!(result(&warn)["lines"][0]["point"], json!("TIMING"));
    let points = api2.dispatch(
        "trace.read",
        Some(&json!({"after": base, "points": ["EVENT"]})),
    );
    assert_eq!(result(&points)["lines"].as_array().unwrap().len(), 2);
    let limited = api2.dispatch("trace.read", Some(&json!({"after": base, "limit": 1})));
    assert_eq!(result(&limited)["next"].as_u64().unwrap(), base + 1);
    let bad = api2.dispatch("trace.read", Some(&json!({"points": ["NOPE"]})));
    assert_eq!(code(&bad), "bad_args");
    // A Clear View keeps the cursor.
    tracer.clear_view();
    tracer.event("three");
    let after_clear = api2.dispatch("trace.read", Some(&json!({"after": next})));
    assert_eq!(result(&after_clear)["lines"][0]["detail"], json!("three"));
}

/// 13 S131: trace.read filters on the MEMORY point (01 S215 lines). Fails on the old code:
/// MEMORY was not one of the points (`bad_args`).
#[test]
fn trace_read_filters_on_the_memory_point() {
    let p = parts("trace-read-memory");
    p.tracer.set_enabled(true);
    let tracer = p.tracer.clone();
    let api = api_of(p);
    tracer.event("warm up");
    let base = tracer.added();
    tracer.event("not memory");
    tracer.warn(trace::MEMORY, "Program", "memory read failed: test");
    let answer = api.dispatch(
        "trace.read",
        Some(&json!({"after": base, "points": ["MEMORY"]})),
    );
    let lines = result(&answer)["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 1, "{answer}");
    assert_eq!(lines[0]["point"], json!("MEMORY"));
    assert_eq!(lines[0]["control"], json!("Program"));
}

/// trace.set takes the Memory and Qt categories rows by the names its help gives (01 S214,
/// S219). Fails on the old code: the names were unknown rows (`bad_args`).
#[test]
fn trace_set_ticks_the_memory_and_qt_categories_parts() {
    let p = parts("trace-set-memory");
    let tracer = p.tracer.clone();
    let api = api_of(p);
    let set = api.dispatch(
        "trace.set",
        Some(&json!({"rows": {"memory/process": true, "qt-categories/speed": true}})),
    );
    let rows = &result(&set)["rows"];
    assert_eq!(rows["memory/process"], json!(true), "{rows}");
    assert_eq!(rows["memory/windows"], json!(false), "{rows}");
    assert_eq!(rows["qt-categories/speed"], json!(true), "{rows}");
    assert_eq!(
        tracer.memory_ticked(),
        vec![gremlin_core::trace_memory::MemoryPart::Process]
    );
    assert_eq!(
        tracer.qt_categories_ticked(),
        vec![gremlin_core::trace_memory::QtCategory::Speed]
    );
}

/// trace.set selects controls and rows, shows them in trace.controls, refuses a bad part
/// without applying any part, and uses the program's own range texts.
#[test]
fn trace_set_ticks_and_reads_back_all_or_nothing() {
    let p = parts("trace-set");
    let tracer = p.tracer.clone();
    let api = api_of(p);
    let before = api.dispatch("trace.controls", None);
    let device = &result(&before)["devices"][0];
    assert_eq!(device["name"], json!("Test Stick"));
    assert_eq!(device["buttons"].as_array().unwrap().len(), 2);
    assert_eq!(device["buttons"][0]["goes_to"], json!("\u{2192} vJoy 1 B1"));
    assert_eq!(device["buttons"][0]["selected"], json!(false));
    let set = api.dispatch(
        "trace.set",
        Some(&json!({
            "controls": [{"device": STICK, "kind": "button", "id": 1, "on": true}],
            "rows": {"window": true},
            "axis_rate": 5,
        })),
    );
    let device = &result(&set)["devices"][0];
    assert_eq!(device["buttons"][0]["selected"], json!(true));
    assert_eq!(device["buttons"][1]["selected"], json!(false));
    assert_eq!(result(&set)["rows"]["window"], json!(true));
    assert_eq!(result(&set)["axis_rate"], json!(5.0));
    assert!(tracer.window_ticked());
    assert!(!tracer.enabled(), "trace.set never switches tracing on");
    // One bad part: nothing at all is applied.
    let bad = api.dispatch(
        "trace.set",
        Some(&json!({"devices": {STICK: true}, "rows": {"timing": true}, "axis_rate": 5000})),
    );
    assert_eq!(code(&bad), "bad_args");
    assert_eq!(bad["error"], json!(gremlin_core::trace::AXIS_RATE_TEXT));
    // The trace file's size is the option logs/trace-max-mb now: trace.set has no max_mb, and
    // trace.controls does not answer it (13 S87, S88).
    let gone = api.dispatch("trace.set", Some(&json!({"max_mb": 5})));
    assert_eq!(code(&gone), "bad_args");
    assert!(result(&api.dispatch("trace.controls", None))
        .get("max_mb")
        .is_none());
    assert!(!tracer.timing_ticked());
    assert!(!tracer.device_ticks(trace::parse_uuid(STICK).unwrap()).all);
    let rate = api.dispatch("trace.set", Some(&json!({"axis_rate": 99})));
    assert_eq!(rate["error"], json!(gremlin_core::trace::AXIS_RATE_TEXT));
    let row = api.dispatch("trace.set", Some(&json!({"rows": {"nope": true}})));
    assert_eq!(code(&row), "bad_args");
    assert!(row["error"].as_str().unwrap().contains("window"));
    let missing = api.dispatch("trace.set", Some(&json!({"devices": {OTHER: true}})));
    assert_eq!(code(&missing), "not_found");
    let text = api.dispatch("trace.set", Some(&json!({"devices": {"not-a-guid": true}})));
    assert_eq!(code(&text), "bad_args");
    let kind = api.dispatch(
        "trace.set",
        Some(&json!({"controls": [{"device": STICK, "kind": "knob", "id": 1, "on": true}]})),
    );
    assert_eq!(code(&kind), "bad_args");
    // Selecting a whole device shows on every control.
    let all = api.dispatch("trace.set", Some(&json!({"devices": {STICK: true}})));
    assert_eq!(result(&all)["devices"][0]["all"], json!(true));
}

/// 02 S151, 13 S88 (T24): an unplugged device that still has trace settings is listed with a
/// name (never null) and `connected: false`, also when only its Out-of-step check is set. The
/// old answer gave `name: null`, and left out a device with only the Out-of-step check.
#[test]
fn trace_controls_names_an_unplugged_device_by_the_one_rule() {
    let p = parts("trace-unplugged");
    let tracer = p.tracer.clone();
    let api = api_of(p);
    let gone = trace::parse_uuid(OTHER).unwrap();
    tracer.set_device(gone, true);
    let answer = api.dispatch("trace.controls", None);
    let listed = result(&answer)["devices"].as_array().unwrap().clone();
    let absent = listed
        .iter()
        .find(|d| d["connected"] == json!(false))
        .expect("the unplugged device is listed");
    let name = absent["name"].as_str().expect("the name is never null");
    assert!(!name.trim().is_empty(), "{absent}");
    assert_eq!(absent["all"], json!(true));
    // Only the Out-of-step check set: still listed; every setting cleared: gone.
    tracer.set_device(gone, false);
    tracer.set_oos(gone, true);
    let only_oos = api.dispatch("trace.controls", Some(&json!({"device": OTHER})));
    assert_eq!(result(&only_oos)["devices"][0]["oos"], json!(true));
    tracer.set_oos(gone, false);
    let cleared = api.dispatch("trace.controls", Some(&json!({"device": OTHER})));
    assert_eq!(code(&cleared), "not_found");
}

/// perf.response says when nothing is measured, and shows the RESPONSE lines once a part is
/// selected and tracing is on.
#[test]
fn perf_response_says_whether_it_measures() {
    let p = parts("perf-response");
    let tracer = p.tracer.clone();
    let api = api_of(p);
    let idle = api.dispatch("perf.response", None);
    assert_eq!(result(&idle)["measuring"], json!(false));
    assert!(result(&idle)["note"].is_string());
    assert_eq!(result(&idle)["slow_ms"], json!(100));
    assert_eq!(result(&idle)["freeze_ms"], json!(500));
    api.dispatch(
        "trace.set",
        Some(&json!({"rows": {"response-times": true}})),
    );
    tracer.set_enabled(true);
    tracer.event("not a response line");
    tracer.response_line(Some(Part::Devices), "Device scan took 130 ms", false);
    let on = api.dispatch("perf.response", None);
    assert_eq!(result(&on)["measuring"], json!(true));
    let steps = result(&on)["steps"].as_array().unwrap();
    assert!(!steps.is_empty(), "{on}");
    assert!(steps.iter().all(|s| s["point"] == json!("RESPONSE")));
    assert!(steps
        .iter()
        .any(|s| s["detail"].as_str().unwrap().contains("130 ms")));
}

/// threads.list shows live threads as data with the two beats; an ended thread is gone.
#[test]
fn threads_list_shows_threads_and_beats() {
    let mut p = parts("threads");
    let reg = registry();
    p.threads = reg;
    let release = Arc::new(Event::new());
    let handle = reg
        .start(
            "test worker",
            {
                let release = Arc::clone(&release);
                move || {
                    release.wait_timeout(Duration::from_secs(5));
                }
            },
            Some(stop_on(&release)),
        )
        .unwrap();
    let api = api_of(p);
    let answer = api.dispatch("threads.list", None);
    let list = result(&answer);
    assert_eq!(list["threads"][0]["name"], json!("test worker"));
    assert_eq!(list["threads"][0]["kind"], json!("thread"));
    assert_eq!(list["count"], json!(1));
    assert_eq!(list["input"]["running"], json!(true));
    assert_eq!(list["input"]["silent_ms"], json!(120));
    assert_eq!(list["window"]["silent_ms"], json!(40));
    assert_eq!(list["watchdog"]["running"], json!(true));
    release.set();
    assert!(handle.wait(Duration::from_secs(5)));
    let after = api.dispatch("threads.list", None);
    assert_eq!(result(&after)["count"], json!(0));
}

/// program.ping answers even when the main thread does not (the old code had no way to tell a
/// busy program from a dead API).
#[test]
fn program_ping_answers_for_a_frozen_main_thread() {
    let api = api_of(parts("ping"));
    let ok = api.dispatch("program.ping", None);
    assert_eq!(result(&ok)["main"]["answered"], json!(true), "{ok}");
    assert_eq!(result(&ok)["input"]["answered"], json!(true));
    assert_eq!(result(&ok)["window_silent_ms"], json!(40));
    api.set_main_runner(Box::new(|name, _handler, _args, limit| {
        Err(timeout_error(name, limit, false))
    }));
    let frozen = api.dispatch("program.ping", Some(&json!({"timeout_s": 0.1})));
    assert_eq!(result(&frozen)["ok"], json!(true), "{frozen}");
    assert_eq!(result(&frozen)["main"]["answered"], json!(false));
    assert!(result(&frozen)["main"]["waited_ms"].is_u64());
}

/// program.ping: the main thread's wait and the input check share one limit (the old code gave
/// the input check the whole limit again, so the call could take twice what was asked).
#[test]
fn program_ping_shares_its_limit() {
    let asked = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let mut p = parts("ping-limit");
    p.health = Some(Arc::new(FakeHealth {
        running: true,
        asked: Arc::clone(&asked),
    }));
    let api = api_of(p);
    api.set_main_runner(Box::new(|name, _handler, _args, limit| {
        gremlin_core::clock::program().sleep(Duration::from_millis(150));
        Err(timeout_error(name, limit, false))
    }));
    let answer = api.dispatch("program.ping", Some(&json!({"timeout_s": 0.3})));
    assert_eq!(
        result(&answer)["main"]["answered"],
        json!(false),
        "{answer}"
    );
    let left = asked.load(std::sync::atomic::Ordering::SeqCst);
    assert!(
        left < 250,
        "the input check got {left} ms of a 300 ms limit"
    );
}

/// perf.latency needs a Run (and the engine); without one it is `not_ready`, never a guess.
#[test]
fn perf_latency_needs_a_run() {
    let api = api_of(parts("latency"));
    let none = api.dispatch(
        "perf.latency",
        Some(&json!({"device": "Test Stick", "id": 1})),
    );
    assert_eq!(code(&none), "not_ready", "{none}");
    let bad = api.dispatch(
        "perf.latency",
        Some(&json!({"device": "Test Stick", "id": 0})),
    );
    assert_eq!(code(&bad), "bad_args");
}

/// A press/release port with no outputs, noting every simulated value.
struct FakePort {
    calls: Mutex<Vec<bool>>,
    fail_press: bool,
}

impl LatencyPort for FakePort {
    fn simulate(&self, args: &Map<String, Value>) -> Result<(), CallError> {
        let pressed = args["value"] == json!(true);
        lock(&self.calls).push(pressed);
        if pressed && self.fail_press {
            return Err(CallError::failed("the press failed half way"));
        }
        Ok(())
    }
    fn outputs(&self, _after: Option<u64>, _limit: usize) -> Value {
        json!({"entries": [], "next": 0})
    }
    fn settle(&self, _limit: Duration) {}
}

const SHORT: (Duration, Duration) = (Duration::from_millis(50), Duration::from_millis(50));

/// M13: a press that fails is still let go (the old code returned at the failed press with the
/// release never sent; the measure function did not exist).
#[test]
fn perf_latency_always_releases_what_it_pressed() {
    let port = FakePort {
        calls: Mutex::new(Vec::new()),
        fail_press: true,
    };
    let base = Map::new();
    let out = measure(&port, &base, 3, Duration::from_secs(30), SHORT);
    assert!(out.is_err());
    assert_eq!(*lock(&port.calls), vec![true, false], "the release went");
}

/// M13: the rounds stop while the call's own time limit still has room (the old code ran all
/// rounds, up to about 50 s against a 30 s limit).
#[test]
fn perf_latency_stops_at_its_time_limit() {
    let port = FakePort {
        calls: Mutex::new(Vec::new()),
        fail_press: false,
    };
    let base = Map::new();
    let out = measure(&port, &base, 20, Duration::from_millis(160), SHORT).unwrap();
    assert!(out.stopped_early);
    assert!(out.rounds >= 1 && out.rounds < 20, "{}", out.rounds);
    let calls = lock(&port.calls);
    assert_eq!(calls.len() as u64, out.rounds * 2);
    assert_eq!(
        calls.last(),
        Some(&false),
        "the last thing sent is a release"
    );
}

/// S91: the input check shows the queue's dropped events (threads.list); the field was missing.
#[test]
fn threads_list_shows_the_dropped_events() {
    let api = api_of(parts("dropped"));
    let answer = api.dispatch("threads.list", None);
    assert_eq!(result(&answer)["input"]["dropped_events"], json!(7));
}

/// support.bundle writes into the data folder's diagnostics folder, never over a file, never
/// with a profile unless confirmed, and refuses a name that is a path.
#[test]
fn support_bundle_writes_one_zip_safely() {
    let p = parts("bundle");
    let folder = p.data_dir.join("diagnostics");
    let api = api_of(p);
    let made = api.dispatch("support.bundle", None);
    let made = result(&made);
    let path = PathBuf::from(made["path"].as_str().unwrap());
    assert!(path.starts_with(&folder), "{path:?}");
    assert!(path.exists());
    assert!(path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("Gremlin-Platforms diagnostics"));
    assert_eq!(made["profile_included"], json!(false));
    assert!(made["files"]
        .as_array()
        .unwrap()
        .contains(&json!("versions.json")));
    assert!(!made["files"].to_string().contains("profile/"));
    // Never over an existing file.
    let again = api.dispatch("support.bundle", None);
    assert_eq!(code(&again), "refused");
    let named = api.dispatch("support.bundle", Some(&json!({"name": "mine.zip"})));
    assert_eq!(result(&named)["profile_included"], json!(false));
    // The profile needs confirm.
    let ask = api.dispatch(
        "support.bundle",
        Some(&json!({"name": "p.zip", "include_profile": true})),
    );
    assert_eq!(code(&ask), "refused");
    assert!(!folder.join("p.zip").exists());
    let with = api.dispatch(
        "support.bundle",
        Some(&json!({"name": "p.zip", "include_profile": true, "confirm": true})),
    );
    assert_eq!(result(&with)["profile_included"], json!(true));
    assert!(result(&with)["files"]
        .to_string()
        .contains("profile/profile.xml"));
    // A name is a name, not a path.
    for name in [
        "..\\x.zip",
        "a/b.zip",
        "C:\\x.zip",
        "notzip.txt",
        "CON.zip",
        "nul.zip",
        "com1.zip",
        "a\u{1}b.zip",
        "a\nb.zip",
        "x .zip",
        "x..zip",
        ".zip",
    ] {
        let bad = api.dispatch("support.bundle", Some(&json!({"name": name})));
        assert_eq!(code(&bad), "bad_args", "{name}");
    }
}

/// A Save Diagnostics backend with no facts: the window's part fails, or (`collects`) only the
/// gather off that thread does (the program clock can't be read, a part can't be read).
struct NoFacts {
    collects: bool,
}

impl DiagnosticsBackend for NoFacts {
    fn to_local_path(&self, url: &str) -> String {
        url.to_owned()
    }
    fn collect(&self, _include_profile: bool) -> Option<Plan> {
        self.collects.then(|| Box::new(()) as Plan)
    }
    fn gather_bundle(&self, _order: Plan) -> Option<Plan> {
        None
    }
    fn save_selected(
        &self,
        _plan: Plan,
        _dest: &str,
        _read: Box<dyn FnOnce() + Send>,
        _progress: gremlin_ui::diagnostics_window::CheckProgress<'_>,
    ) -> Option<gremlin_ui::diagnostics_window::Saved> {
        None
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
    fn save_bundle(&self, _plan: Plan, _dest: &str) -> Option<BundleSaved> {
        unreachable!("nothing is saved without a plan")
    }
    fn desktop_folder(&self) -> String {
        String::new()
    }
    fn default_file(&self) -> String {
        "x.zip".to_owned()
    }
    fn log_start_failed(&self, _error: &str) {}
}

/// support.bundle over a backend that fails at `collects`' step: the call's answer, and
/// whether the diagnostics folder was made.
fn bundle_without_facts(tag: &str, collects: bool) -> (Value, bool) {
    let mut p = parts(tag);
    p.bundle =
        Arc::new(move || Some(Arc::new(NoFacts { collects }) as Arc<dyn DiagnosticsBackend>));
    let folder = p.data_dir.join("diagnostics");
    let api = api_of(p);
    let answer = api.dispatch("support.bundle", None);
    (answer, folder.exists())
}

/// The folder is made only once the facts are collected: a failed collect leaves no empty
/// folder (the old code made it first).
#[test]
fn support_bundle_makes_its_folder_only_after_collecting() {
    let (failed, made) = bundle_without_facts("bundle-nofacts", false);
    assert_eq!(code(&failed), "failed", "{failed}");
    assert_eq!(
        failed["error"],
        json!("Diagnostics: collecting the facts failed.")
    );
    assert!(!made, "no folder was made");
}

/// 13 S93 (A-SAVE-2): the window's part is taken but the gather off that thread can't make the
/// plan (the real failure: the program clock, a part that can't be read): the call fails in the
/// same words and stops before it makes the folder or reserves the zip. Guards the order in
/// `support_bundle`: it passes on the old code, which already stopped there; no earlier test
/// had a collect that succeeds and a gather that fails, so moving the folder's making before
/// the gather went unseen.
#[test]
fn a_bundle_whose_gather_fails_makes_no_folder() {
    let (failed, made) = bundle_without_facts("bundle-nogather", true);
    assert_eq!(code(&failed), "failed", "{failed}");
    assert_eq!(
        failed["error"],
        json!("Diagnostics: collecting the facts failed.")
    );
    assert!(!made, "no folder was made");
}

/// Question 22 a: a file Windows won't let Save Diagnostics make shows plain words, no
/// "os error", no raw error form, no full path.
#[test]
fn reserve_new_failure_is_plain_words() {
    let dir = temp_dir("reserve-plain");
    let file = dir.join("missing-folder").join("a.zip");
    let err = reserve_new(&file).unwrap_err();
    assert_eq!(err.code, Code::Failed);
    // The file is new, so the text names the missing folder, not the zip.
    assert_eq!(
        err.text,
        "Could not make the file: the folder isn't there (missing-folder)."
    );
    for bad in ["Errno", "WinError", "os error", "(os"] {
        assert!(!err.text.contains(bad), "{}", err.text);
    }
    assert!(
        !err.text.contains(dir.to_string_lossy().as_ref()),
        "{}",
        err.text
    );
}

/// `reserve_new` never takes a name that exists (the check and the write are one step).
#[test]
fn reserve_new_refuses_an_existing_file() {
    let dir = temp_dir("reserve");
    let file = dir.join("a.zip");
    reserve_new(&file).unwrap();
    let again = reserve_new(&file).unwrap_err();
    assert_eq!(again.code, Code::Refused);
}

/// In test mode the zip goes only below the test home.
#[test]
fn support_bundle_stays_inside_the_test_home() {
    let mut p = parts("bundle-home");
    p.home = p.data_dir.join("elsewhere");
    let api = api_of(p);
    let refused = api.dispatch("support.bundle", None);
    assert_eq!(code(&refused), "refused");
}

/// updates.status reads the state without asking anyone.
#[test]
fn updates_status_reads_without_checking() {
    let api = api_of(parts("updates"));
    let answer = api.dispatch("updates.status", None);
    let status = result(&answer);
    assert_eq!(status["version"], json!("2.0.6"));
    assert_eq!(status["offline"], json!(true));
    assert_eq!(status["phase"], json!("available"));
    assert_eq!(status["latest_version"], json!("2.0.9"));
    assert_eq!(status["newer"], json!(true));
    assert_eq!(status["skipped_version"], json!("2.0.7"));
    // S96: the download shows its total when the offered setup's size is known.
    assert_eq!(status["download"]["received"], json!(5));
    assert_eq!(status["download"]["total"], json!(300));
    assert_eq!(status["feed"], json!("default"));
    assert_eq!(status["found"][0]["version"], json!("2.0.9"));
    assert!(status["not_provided"]
        .to_string()
        .contains("updates.install"));
    for name in ["updates.check", "updates.install", "updates.download"] {
        assert!(!api.has_call(name), "{name} is not provided");
    }
}

/// whatsnew.list / get over a notes folder; a missing folder is an empty list.
#[test]
fn whatsnew_lists_and_gets_the_shipped_notes() {
    let p = parts("whatsnew");
    let empty = {
        let mut other = parts("whatsnew-none");
        other.notes_dir = other.home.join("no-such-folder");
        api_of(other)
    };
    let none = empty.dispatch("whatsnew.list", None);
    assert_eq!(result(&none)["versions"], json!([]));
    let api = api_of(p);
    let list = api.dispatch("whatsnew.list", None);
    let list = result(&list);
    assert_eq!(list["current"], json!("2.0.6"));
    // S97: the banner's state is part of the answer.
    assert_eq!(
        list["banner"],
        json!({"shown": true, "versions": ["2.0.6"]})
    );
    assert_eq!(list["versions"][0]["version"], json!("2.0.6"));
    assert_eq!(list["versions"][0]["date"], json!("2026-12-19"));
    assert_eq!(list["versions"][0]["installed"], json!(true));
    assert_eq!(list["versions"][1]["version"], json!("2.0.5"));
    let page = api.dispatch("whatsnew.list", Some(&json!({"limit": 1, "offset": 1})));
    assert_eq!(result(&page)["versions"][0]["version"], json!("2.0.5"));
    let got = api.dispatch(
        "whatsnew.get",
        Some(&json!({"version": "2.0.6", "html": true})),
    );
    let got = result(&got);
    assert!(got["text"].as_str().unwrap().contains("Something new"));
    assert!(got["html"].as_str().unwrap().contains("Something new"));
    let missing = api.dispatch("whatsnew.get", Some(&json!({"version": "1.0.0"})));
    assert_eq!(code(&missing), "not_found");
    let bad = api.dispatch("whatsnew.get", Some(&json!({"version": "..\\x"})));
    assert_eq!(code(&bad), "bad_args");
}

// --- 01 S225: the seven rows, their points and the two Response Times parts ---

/// One call's entry in the `help` answer.
fn call_help<'a>(help: &'a Value, name: &str) -> &'a Value {
    result(help)
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == json!(name))
        .unwrap()
}

/// trace.read filters on each of the seven new points (01 S225, S149). Fails on the old code:
/// none of them was a point (`bad_args`).
#[test]
fn trace_read_filters_on_the_seven_new_points() {
    let p = parts("trace-read-rows");
    p.tracer.set_enabled(true);
    let tracer = p.tracer.clone();
    let api = api_of(p);
    tracer.event("warm up");
    let base = tracer.added();
    let points = ["API", "FRAMES", "PATH", "USER", "SYSTEM", "PLUGIN", "FILE"];
    for point in points {
        tracer.warn(point, "Source", &format!("a {point} line"));
    }
    for point in points {
        let answer = api.dispatch(
            "trace.read",
            Some(&json!({"after": base, "points": [point]})),
        );
        let lines = result(&answer)["lines"].as_array().unwrap();
        assert_eq!(lines.len(), 1, "{point}: {answer}");
        assert_eq!(lines[0]["point"], json!(point));
    }
}

/// Every row's point is one trace.read takes, and its help lists all twenty (a new row whose
/// point is missing here fails). Does not compile on the old code (no `Row`, 13 points).
#[test]
fn every_row_point_is_a_trace_read_point_and_in_its_help() {
    assert_eq!(POINTS.len(), 20);
    for row in trace::Row::ALL {
        assert!(POINTS.contains(&row.point()), "{}", row.point());
    }
    let api = api_of(parts("points-help"));
    let help = api.dispatch("help", None);
    let text = call_help(&help, "trace.read")["args"]["points"]["help"]
        .as_str()
        .unwrap()
        .to_owned();
    for point in POINTS {
        assert!(text.contains(point), "{point}: {text}");
    }
}

/// trace.set takes the seven rows and the two Response Times parts by name, trace.controls
/// shows them cleared at first, and perf.response lists a selected new part (01 S225, S229,
/// S230). Fails on the old code: the names were unknown rows (`bad_args`, and no such rows in
/// trace.controls).
#[test]
fn trace_set_ticks_the_seven_rows_and_the_two_response_ticks() {
    let p = parts("trace-set-rows");
    let tracer = p.tracer.clone();
    let api = api_of(p);
    let before = api.dispatch("trace.controls", None);
    let rows = &result(&before)["rows"];
    for name in [
        "api",
        "redraws",
        "path",
        "user-actions",
        "system",
        "plugin-activity",
        "files",
        "response-times/calls-per-window-open",
        "response-times/startup",
    ] {
        assert_eq!(rows[name], json!(false), "{name} starts cleared: {rows}");
    }
    let set = api.dispatch(
        "trace.set",
        Some(&json!({"rows": {
            "api": true,
            "files": true,
            "response-times/calls-per-window-open": true
        }})),
    );
    let rows = &result(&set)["rows"];
    assert_eq!(rows["api"], json!(true), "{rows}");
    assert_eq!(rows["files"], json!(true), "{rows}");
    assert_eq!(rows["path"], json!(false), "{rows}");
    assert_eq!(
        rows["response-times/calls-per-window-open"],
        json!(true),
        "{rows}"
    );
    assert_eq!(rows["response-times/startup"], json!(false), "{rows}");
    assert!(!tracer.enabled(), "trace.set never switches tracing on");
    tracer.set_enabled(true);
    let response = api.dispatch("perf.response", None);
    assert_eq!(result(&response)["parts"], json!(["calls-per-window-open"]));
    assert_eq!(result(&response)["measuring"], json!(true));
    let off = api.dispatch("trace.set", Some(&json!({"rows": {"api": false}})));
    assert_eq!(result(&off)["rows"]["api"], json!(false));
}

/// The help texts of contract 2.9: perf.response names its nine parts; threads.list and
/// support.bundle say what they give now. Fails on the old code: the old texts.
#[test]
fn the_help_names_the_new_parts_and_what_the_calls_give() {
    let api = api_of(parts("help-texts"));
    let help = api.dispatch("help", None);
    let summary = |name: &str| {
        call_help(&help, name)["summary"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let response = summary("perf.response");
    for key in [
        "device-maps",
        "windows-pages",
        "profiles-files",
        "devices",
        "device-answers",
        "lists-cards",
        "live-log",
        "calls-per-window-open",
        "startup",
    ] {
        assert!(response.contains(key), "{key}: {response}");
    }
    let threads = summary("threads.list");
    assert!(
        threads.contains("each timer's runs and overruns"),
        "{threads}"
    );
    assert!(threads.contains("program.stacks"), "{threads}");
    let bundle = summary("support.bundle");
    assert!(
        bundle.contains("The Windows user name and the computer name are replaced by <user name> and <computer name>"),
        "{bundle}"
    );
    assert!(bundle.contains("never the matched text"), "{bundle}");
}

/// The summary a call's help gives (the list the `help` call answers).
fn summary_of(api: &ControlApi, name: &str) -> String {
    let calls = api.calls_list();
    calls
        .as_array()
        .and_then(|list| list.iter().find(|c| c["name"] == json!(name)))
        .and_then(|c| c["summary"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// 13 S88 (CA-2): the trace.controls help says an unplugged device is listed when it still
/// has selected controls, the rule the answer follows. The old help said "trace settings".
#[test]
fn trace_controls_help_names_the_unplugged_rule() {
    let api = api_of(parts("help-unplugged"));
    let summary = summary_of(&api, "trace.controls");
    assert!(
        summary.contains("Each unplugged device that still has selected controls"),
        "{summary}"
    );
}

/// 13 S93 (CA-5): support.bundle's help says privacy is null when the check could not run.
#[test]
fn support_bundle_help_mentions_null_privacy() {
    let api = api_of(parts("help-privacy"));
    let summary = summary_of(&api, "support.bundle");
    assert!(
        summary.contains("privacy is null when the check could not run"),
        "{summary}"
    );
}
