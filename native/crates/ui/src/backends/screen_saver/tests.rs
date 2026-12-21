// SPDX-License-Identifier: GPL-3.0-only

//! The Screen Saver Mode window's backend over the real settings owner (`Config` in a
//! temporary folder) and fakes for everything that touches Windows: the core manager, the
//! device disabler, the device scan, the power request list and the keyboard and mouse list.
//! Nothing here turns a display off, changes a power setting, locks the PC or reads a real
//! device. Expected values come from `rust_install._ScreenSaverBackend` over the old program model
//! (saved answers, kept by hand), replayed step by step.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::screen_saver::{InputDevice as CoreInput, WindowsApi};
use serde_json::{json, Value as Json};

use super::*;
use crate::screen_saver_state::status_from_json;
use crate::test_log::{capture_logs, lines};

const GOLDEN: &str = include_str!("../../../../../../test/golden_files/ssm_backend_expected.json");

fn golden() -> Json {
    serde_json::from_str(GOLDEN).expect("valid JSON")
}

fn s(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

type ScanOutcome = Result<Vec<(String, String, f64)>, String>;

#[derive(Default)]
struct World {
    calls: Mutex<Vec<Json>>,
    settings: Mutex<Settings>,
    status: Mutex<Status>,
    remaining: Mutex<i64>,
    detect_ok: Mutex<bool>,
    running: Mutex<bool>,
    text: Mutex<String>,
    names: Mutex<Vec<String>>,
    done: Mutex<Option<DoneFn>>,
    scan: Mutex<Option<ScanOutcome>>,
    list: Mutex<Option<Result<power_requests::RequestsResult, String>>>,
    ignore: Mutex<Option<Result<(bool, String), String>>>,
    input: Mutex<Vec<CoreInput>>,
}

impl World {
    fn call(&self, c: Json) {
        lock(&self.calls).push(c);
    }
}

struct Mgr(Arc<World>);

impl SsmManager for Mgr {
    fn status(&self) -> Status {
        lock(&self.0.status).clone()
    }
    fn test_remaining(&self) -> i64 {
        *lock(&self.0.remaining)
    }
    fn start_test(&self, seconds: f64) {
        self.0.call(json!(["start_test", seconds]));
    }
    fn cancel_test(&self) {
        self.0.call(json!(["cancel_test"]));
    }
    fn settings(&self) -> Settings {
        lock(&self.0.settings).clone()
    }
    fn apply(&self, settings: &Settings) {
        self.0.call(json!(["apply", {
            "enabled": settings.enabled, "screen_saver_on": settings.screen_saver_on,
            "screen_saver_wait_s": settings.screen_saver_wait_s,
            "power_off_on": settings.power_off_on, "power_off_wait_s": settings.power_off_wait_s,
            "hold_fullscreen": settings.hold_fullscreen, "hold_controller": settings.hold_controller,
            "controller_movement_pct": settings.controller_movement_pct,
            "controller_hold_s": settings.controller_hold_s, "devices_wait_s": settings.devices_wait_s,
        }]));
        *lock(&self.0.settings) = settings.clone();
    }
    fn set_wake_devices(&self, ids: &[String]) {
        self.0.call(json!(["set_wake_devices", ids]));
    }
    fn set_controller_ignored(&self, ids: &[String]) {
        self.0.call(json!(["set_controller_ignored", ids]));
    }
    fn hold_now(&self) -> (String, String) {
        ("fullscreen".to_owned(), "game.exe".to_owned())
    }
    fn set_press_listener(&self, listener: Option<Listener2>) {
        self.0
            .call(json!(["set_press_listener", listener.is_some()]));
    }
    fn set_activity_listener(&self, listener: Option<Listener1>) {
        self.0
            .call(json!(["set_activity_listener", listener.is_some()]));
    }
    fn start_detection(&self) -> bool {
        self.0.call(json!(["start_detection"]));
        *lock(&self.0.detect_ok)
    }
    fn stop_detection(&self) {
        self.0.call(json!(["stop_detection"]));
    }
    // The program's calls (`program/tests.rs` covers them).
    fn set_device_hooks(&self, before: Option<BeforePowerOff>, after: Option<AfterInput>) {
        self.0.call(json!([
            "set_device_hooks",
            before.is_some(),
            after.is_some()
        ]));
    }
    fn turn_off_now(&self) {
        self.0.call(json!(["turn_off_now"]));
    }
    fn shutdown(&self) {
        self.0.call(json!(["shutdown"]));
    }
}

struct Helper(Arc<World>);

impl HelperDisabler for Helper {
    fn helper_running(&self) -> bool {
        *lock(&self.0.running)
    }
    fn status_text(&self) -> String {
        lock(&self.0.text).clone()
    }
    fn start_helper(&self, done: DoneFn) {
        self.0.call(json!(["start_helper"]));
        *lock(&self.0.done) = Some(done);
    }
    fn enable_pending(&self) {
        self.0.call(json!(["enable_pending"]));
    }
    fn pending_names(&self) -> Vec<String> {
        lock(&self.0.names).clone()
    }
    // The program's calls (`program/tests.rs` covers them).
    fn disable(&self, devices: &[(String, String)]) -> Arc<dyn PowerOffWait> {
        self.0.call(json!(["disable", devices]));
        Arc::new(
            gremlin_core::screen_saver::device_disable::SwitchRecord::new(
                devices.len(),
                Box::new(|| false),
            ),
        )
    }
    fn on_device_arrival(&self) {
        self.0.call(json!(["on_device_arrival"]));
    }
    fn stop_helper(&self) {
        self.0.call(json!(["stop_helper"]));
    }
    fn recover_at_start(&self) {
        self.0.call(json!(["recover_at_start"]));
    }
}

struct FakeScans(Arc<World>);

impl Scans for FakeScans {
    fn scan(
        &self,
        seconds: f64,
        _stop: &dyn Fn() -> bool,
    ) -> Result<Vec<(String, String, f64)>, String> {
        self.0.call(json!(["scan", seconds]));
        lock(&self.0.scan).take().expect("a scan outcome")
    }
    fn list_requests(&self) -> Result<power_requests::RequestsResult, String> {
        lock(&self.0.list).take().expect("a list outcome")
    }
    fn split(&self, programs: &[ProgramRequest]) -> (Vec<ProgramRequest>, Vec<ProgramRequest>) {
        // The generator's stand-in: the first request is Programs', the second System's.
        (vec![programs[0].clone()], vec![programs[1].clone()])
    }
    fn set_ignored(&self, name: &str, ignored: bool, kind: &str) -> Result<(bool, String), String> {
        self.0.call(json!(["set_ignored", name, ignored, kind]));
        lock(&self.0.ignore).take().expect("an ignore outcome")
    }
    fn present(&self) -> Result<Vec<PresentDevice>, String> {
        Ok(Vec::new())
    }
    fn device_name(&self, device: &PresentDevice) -> String {
        device.description.clone()
    }
}

struct Windows(Arc<World>);

impl WindowsApi for Windows {
    fn screen_saver_path(&self) -> Result<String, String> {
        Ok(String::new())
    }
    fn screen_saver_wait_s(&self) -> Result<i64, String> {
        Ok(0)
    }
    fn display_off_wait_s(&self) -> Result<i64, String> {
        Ok(0)
    }
    fn windows_idle_s(&self) -> f64 {
        0.0
    }
    fn display_required(&self) -> bool {
        false
    }
    fn screen_saver_running(&self) -> bool {
        false
    }
    fn foreground_is_own(&self) -> bool {
        false
    }
    fn fullscreen_busy(&self) -> bool {
        false
    }
    fn locked(&self) -> bool {
        false
    }
    fn start_screen_saver(&self, _path: &str) -> Result<bool, String> {
        Err("a test never starts the screen saver".to_owned())
    }
    fn power_off_displays(&self) -> Result<(), String> {
        Err("a test never turns a display off".to_owned())
    }
    fn foreground_program(&self) -> String {
        String::new()
    }
    fn device_name(&self, _handle: u64) -> String {
        String::new()
    }
    fn device_physical_id(&self, _handle: u64) -> String {
        String::new()
    }
    fn input_devices(&self) -> Vec<CoreInput> {
        lock(&self.0.input).clone()
    }
}

struct Rig {
    world: Arc<World>,
    backend: RustScreenSaverBackend,
    lines: Arc<Mutex<Vec<String>>>,
    tracer: Tracer,
    config: Arc<Config>,
}

fn rig(tag: &str) -> Rig {
    let dir = std::env::temp_dir().join(format!("ssmbk_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(5),
    ));
    let config = Arc::new(Config::open(dir.join("configuration.json"), clock.clone()));
    let world = Arc::new(World::default());
    *lock(&world.detect_ok) = true;
    let tracer = Tracer::new(clock.clone(), None);
    let traced = Arc::new(Mutex::new(Vec::new()));
    let sink = traced.clone();
    let backend = RustScreenSaverBackend::new(SsmParts {
        config: config.clone(),
        registrar: config.clone(),
        manager: Arc::new(Mgr(world.clone())),
        disabler: Arc::new(Helper(world.clone())),
        windows: Arc::new(Windows(world.clone())),
        scans: Arc::new(FakeScans(world.clone())),
        tracer: tracer.clone(),
        trace_line: Arc::new(move |t| lock(&sink).push(t.to_owned())),
        wake: WakeSink {
            press: Arc::new(|_, _| {}),
            activity: Arc::new(|_| {}),
        },
        clock,
    })
    .with_offset(Arc::new(|_| Some(5 * 3600)));
    Rig {
        world,
        backend,
        lines: traced,
        tracer,
        config,
    }
}

fn request(
    name: &str,
    path: &str,
    kinds: &[&str],
    kind: &str,
    detail: &str,
    also: bool,
) -> ProgramRequest {
    ProgramRequest {
        name: name.to_owned(),
        path: path.to_owned(),
        kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
        ignored: false,
        kind: kind.to_owned(),
        detail: detail.to_owned(),
        also_awake: also,
        override_types: Vec::new(),
    }
}

/// What a step recorded as the old program's answer, as the Rust trait gives it.
fn ret_json(op: &str, r: &Rig, args: &[Json]) -> Option<Json> {
    let b = &r.backend;
    // Calls whose "raised" path in the old program cannot happen here: the core manager, the disabler's
    // reads and the keyboard and mouse list have no failure to report.
    let cannot_raise = matches!(
        op,
        "status"
            | "test_remaining"
            | "start_test"
            | "cancel_test"
            | "retry_devices"
            | "helper_message"
            | "wake_tab"
    ) && args.first() == Some(&json!("raises"));
    if cannot_raise {
        return None;
    }
    Some(match op {
        "setup" => {
            b.setup();
            Json::Null
        }
        "value" => b.value(&s(&args[0])),
        "set" => match b.set(&s(&args[0]), &args[1]) {
            Ok(()) => json!(""),
            Err(e) => json!(e),
        },
        "changed" => {
            b.changed();
            Json::Null
        }
        "snapshot_changed" => {
            b.snapshot_changed();
            Json::Null
        }
        "set_ignored_names" => {
            let names: Vec<String> = args[1].as_array().expect("names").iter().map(s).collect();
            b.set_ignored_names(&s(&args[0]), &names);
            Json::Null
        }
        "save_devices" => {
            let rows = if args[0].is_array() {
                args[0].as_array().cloned().expect("rows")
            } else {
                golden()["devices"].as_array().cloned().expect("rows")
            };
            json!(b.save_devices(&rows))
        }
        "save_wake" => {
            if !args[0].is_array() {
                return None; // not JSON: the Rust trait can't be given it
            }
            json!(b.save_wake(&args[0]))
        }
        "trace" => {
            b.trace(&s(&args[0]));
            Json::Null
        }
        "log" => {
            b.log(&s(&args[0]), &s(&args[1]));
            Json::Null
        }
        "log_exception" => {
            b.log_exception(&s(&args[0]), &s(&args[1]));
            Json::Null
        }
        "status" => b.status().map_or(Json::Null, |st| st.to_json()),
        "test_remaining" => json!(b.test_remaining()),
        "pending_device_names" => json!(b.pending_device_names()),
        "trace_lines" => {
            // The old program's stand-in gave fixed lines; the real ring's text is the tracer's.
            assert!(b.trace_lines().is_some());
            return None;
        }
        "second_of_day" => json!(b.second_of_day(args[0].as_f64().expect("t"))),
        "monotonic_is_float" => json!(b.monotonic() >= 0.0),
        "now_local_is_six_ints" => json!(b.now_local().year >= 2023),
        "start_test" => {
            b.start_test();
            Json::Null
        }
        "cancel_test" => {
            b.cancel_test();
            Json::Null
        }
        "retry_devices" => {
            b.retry_devices();
            Json::Null
        }
        "helper_message" => json!(b.helper_message()),
        "helper_reports" => {
            let done = lock(&r.world.done).take().expect("a helper start waiting");
            let ok = args[0] == json!("ok") || args[0] == json!("ok again");
            done(ok, if ok { "" } else { "Windows said no" });
            Json::Null
        }
        "ensure_helper" => {
            b.ensure_helper();
            Json::Null
        }
        "done_refused_then_ensure" => {
            b.ensure_helper();
            Json::Null
        }
        "try_again" => {
            b.try_again();
            Json::Null
        }
        "wake_manager" => json!(b.wake_manager()),
        "wake_tab" => {
            b.wake_tab(args[0] != json!(false));
            Json::Null
        }
        "scan_devices" => {
            let label = s(&args[0]);
            let stop = Arc::new(AtomicBool::new(label == "stopped"));
            *lock(&r.world.scan) = Some(match label.as_str() {
                "found" => Ok(vec![
                    ("Stick".into(), "HID\\A".into(), 125.0),
                    ("Pedals".into(), "HID\\B".into(), 80.5),
                ]),
                "none" => Ok(Vec::new()),
                "raises" => Err("bus gone".to_owned()),
                _ => Ok(vec![("Stick".into(), "HID\\A".into(), 125.0)]),
            });
            match b.scan_devices(stop) {
                DevicesResult::Found(rows) => json!([
                    "found",
                    "",
                    rows.iter()
                        .map(|(n, i, r)| json!([n, i, r]))
                        .collect::<Vec<_>>()
                ]),
                DevicesResult::Message(t) => json!(["message", t, []]),
                DevicesResult::Stopped => json!(["stopped", "", []]),
            }
        }
        "input_devices" => {
            if s(&args[0]) == "raises" {
                return None;
            }
            *lock(&r.world.input) = vec![
                CoreInput {
                    physical_id: "HID\\KBD1".into(),
                    name: "Keyboard".into(),
                    kinds: vec!["keyboard".into()],
                },
                CoreInput {
                    physical_id: String::new(),
                    name: String::new(),
                    kinds: Vec::new(),
                },
            ];
            json!(b.input_devices().map(|rows| rows
                .into_iter()
                .map(|d| json!([d.physical_id, d.name, d.kinds]))
                .collect::<Vec<_>>()))
        }
        "list_requests" => {
            let label = s(&args[1]);
            *lock(&r.world.list) = Some(match label.as_str() {
                "ok" => Ok(power_requests::RequestsResult {
                    ok: true,
                    error: String::new(),
                    programs: vec![
                        request("a.exe", "C:\\a.exe", &["DISPLAY"], "PROCESS", "", true),
                        request("Audio", "", &[], "DRIVER", "x", false),
                    ],
                }),
                "refused" => Ok(power_requests::RequestsResult {
                    ok: false,
                    error: "denied".into(),
                    programs: Vec::new(),
                }),
                "refused_no_text" => Ok(power_requests::RequestsResult::default()),
                _ => Err("no powercfg".to_owned()),
            });
            match b.list_requests(&s(&args[0])) {
                RequestsResult::Rows(rows) => json!([
                    "rows",
                    "",
                    rows.iter()
                        .map(|p| json!([
                            p.name,
                            p.path,
                            p.kinds,
                            p.ignored,
                            p.kind,
                            p.detail,
                            p.also_awake
                        ]))
                        .collect::<Vec<_>>()
                ]),
                RequestsResult::Refused(e) => json!(["refused", e, []]),
                RequestsResult::Message(t) => json!(["message", t, []]),
                RequestsResult::Raised(t) => json!(["raised", t, []]),
            }
        }
        "set_ignored" => {
            *lock(&r.world.ignore) = Some(match s(&args[3]).as_str() {
                "ok" => Ok((true, String::new())),
                "refused" => Ok((false, "no".to_owned())),
                _ => Err("x".to_owned()),
            });
            let (ok, text) = b.set_ignored(&s(&args[0]), args[1] == json!(true), &s(&args[2]));
            json!([ok, text])
        }
        _ => return None,
    })
}

#[test]
fn every_call_of_the_python_backend_gives_the_same_answer_and_leaves_the_same_calls() {
    capture_logs();
    let g = golden();
    let r = rig("steps");
    let steps = g["steps"].as_array().expect("steps");
    assert_eq!(steps.len(), 107);
    let mut skipped = Vec::new();
    for step in steps {
        let op = s(&step["op"]);
        let args = step["args"].as_array().cloned().expect("args");
        let label = args.first().map(Json::to_string).unwrap_or_default();
        // The state the generator had set up before this step.
        match (op.as_str(), label.as_str()) {
            ("status", "\"default\"" | "\"filled\"") => {
                let text = step["ret"].as_str().expect("status json");
                *lock(&r.world.status) =
                    status_from_json(&serde_json::from_str(text).expect("json")).expect("status");
            }
            ("test_remaining", "4") => *lock(&r.world.remaining) = 4,
            ("test_remaining", "-2") => *lock(&r.world.remaining) = -2,
            ("pending_device_names", _) => {
                *lock(&r.world.names) = vec!["Stick".to_owned(), "id2".to_owned()]
            }
            ("helper_message", "\"status text\"") => {
                *lock(&r.world.text) = "the helper was refused".into()
            }
            ("helper_message", "\"running\"") => {
                *lock(&r.world.text) = String::new();
                *lock(&r.world.running) = true;
            }
            ("ensure_helper", "\"starts\"") => *lock(&r.world.running) = false,
            ("ensure_helper", "\"running now\"") => *lock(&r.world.running) = true,
            ("ensure_helper", "\"not wanted\"") => {
                r.backend.set(w::ENABLED, &json!(false)).expect("off");
            }
            ("wake_tab", "\"no detection\"") => *lock(&r.world.detect_ok) = false,
            ("wake_tab", "false") => *lock(&r.world.detect_ok) = true,
            _ => {}
        }
        if op == "helper_message" && label == "\"not running\"" {
            *lock(&r.world.running) = false;
        }
        lock(&r.world.calls).clear();
        lock(&r.lines).clear();
        let Some(got) = ret_json(&op, &r, &args) else {
            skipped.push(format!("{op} {label}"));
            continue;
        };
        if op == "ensure_helper" && label == "\"not wanted\"" {
            r.backend.set(w::ENABLED, &json!(true)).expect("on");
            *lock(&r.world.running) = false;
        }
        let what = format!("{op} {}", step["args"]);
        // The answer. The old program backend gave settings and the status as JSON text.
        let want = match op.as_str() {
            "status" => {
                let mut got = got.clone();
                // The old program left a missing `last_away` out; the Rust status carries a null.
                if got["last_away"].is_null() {
                    got.as_object_mut().expect("object").remove("last_away");
                }
                let want: Json = serde_json::from_str(&s(&step["ret"])).expect("json");
                assert_eq!(got, want, "{what}");
                continue_after_calls(&step["calls"], &r, &what);
                continue;
            }
            "value" => step["ret"].as_str().map_or(Json::Null, |t| {
                serde_json::from_str(t).unwrap_or(Json::Null)
            }),
            "set" => {
                // The refusal's text is the settings owner's; "refused or not" is the contract.
                let refused = !s(&step["ret"]).is_empty();
                assert_eq!(!s(&got).is_empty(), refused, "{what}");
                continue_after_calls(&step["calls"], &r, &what);
                continue;
            }
            _ => step["ret"].clone(),
        };
        assert_eq!(got, want, "{what}");
        continue_after_calls(&step["calls"], &r, &what);
        // The trace lines the model wrote.
        let traced = lock(&r.lines).clone();
        let want_trace: Vec<String> = step["calls"]
            .as_array()
            .expect("calls")
            .iter()
            .filter(|c| c[0] == json!("trace"))
            .map(|c| s(&c[1]))
            .collect();
        let got_trace: Vec<String> = traced
            .into_iter()
            .filter(|t| want_trace.contains(t) || op == "trace")
            .collect();
        assert_eq!(got_trace, want_trace, "{what}: trace lines");
        // The log lines its own code wrote (the settings owner's are its own).
        for line in step["log"].as_array().expect("log") {
            let text = s(&line[1]);
            if ["Loading configuration", "Value has wrong", "No parameter"]
                .iter()
                .any(|p| text.starts_with(p))
            {
                continue;
            }
            let name = s(&line[0]);
            let level = if name == "WARNING" {
                "WARN"
            } else {
                name.as_str()
            };
            let want = format!("{level}: {text}");
            assert!(lines().contains(&want), "{what}: log {want}");
        }
    }
    // What the Rust trait cannot be asked: a bad JSON text, and calls that cannot raise here.
    assert!(skipped.len() < 25, "{skipped:?}");
}

/// The fakes' calls, without the trace and snapshot ones (those go to their own sinks).
fn continue_after_calls(want: &Json, r: &Rig, what: &str) {
    let want: Vec<Json> = want
        .as_array()
        .expect("calls")
        .iter()
        .filter(|c| {
            !matches!(
                c[0].as_str(),
                Some("trace" | "register_snapshot" | "snapshot_changed")
            )
        })
        .cloned()
        .collect();
    assert_eq!(*lock(&r.world.calls), want, "{what}: calls");
}

#[test]
fn the_state_snapshot_lines_match_python() {
    let g = golden();
    let r = rig("snap");
    // The settings the steps above left, set through the backend.
    r.backend.set(w::ENABLED, &json!(true)).expect("enabled");
    r.backend.set(w::OFF_WAIT, &json!(90000)).expect("wait");
    r.backend
        .set(w::HOLD_FULLSCREEN, &json!(false))
        .expect("hold");
    r.backend
        .set(w::CONTROLLER_MOVEMENT, &json!(7))
        .expect("move");
    r.backend
        .set(w::CONTROLLER_HOLD, &json!(61))
        .expect("hold min");
    r.backend
        .set(
            w::DEVICES,
            &json!(g["devices"].as_array().map(|rows| rows
                .iter()
                .filter_map(w::device_row)
                .map(|d| d.to_json())
                .collect::<Vec<_>>())),
        )
        .expect("devices");
    r.backend.set(w::WAKE_PC, &g["wake"]).expect("wake");
    r.backend
        .set_ignored_names("programs", &["a.exe".into(), "b.exe".into()]);
    r.backend.set_ignored_names("system", &["Audio".into()]);
    r.backend.setup();
    let shots = g["snapshots"].as_array().expect("snapshots");
    for (i, shot) in shots.iter().enumerate() {
        if i == 1 {
            r.backend.set(w::SAVER_WAIT, &json!(0)).expect("saver wait");
            r.backend.set(w::OFF_WAIT, &json!(600)).expect("off wait");
            r.backend.set(w::ENABLED, &json!(false)).expect("off");
        }
        let want: Vec<String> = shot["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .map(s)
            .collect();
        assert_eq!(r.backend.snapshot_lines(), want, "{}", shot["label"]);
        // The tracer shows the same section once it is registered.
        let text = r.tracer.snapshot_text();
        for line in &want {
            assert!(text.contains(line.as_str()), "{line}");
        }
    }
    let _ = &r.config;
}

#[test]
fn a_helper_start_that_answers_from_another_thread_is_counted_once() {
    capture_logs();
    let r = rig("race");
    r.backend.set(w::ENABLED, &json!(true)).expect("on");
    r.backend
        .set(
            w::DEVICES,
            &json!([{"key": "Stick|1", "name": "Stick", "instance_ids": ["HID\\VID_044F&PID_0402\\7&1"],
                     "rate": 1.0, "choice": "automatic", "virtual": false, "last_seen": ""}]),
        )
        .expect("devices");
    let backend = Arc::new(r.backend);
    let mut handles = Vec::new();
    for n in 0..6 {
        let b = backend.clone();
        handles.push(
            gremlin_core::threads::start(&format!("ssm race {n}"), move || b.ensure_helper(), None)
                .expect("thread"),
        );
    }
    for h in handles {
        assert!(h.wait(Duration::from_secs(20)));
    }
    // Six at once start the helper once: the others find it starting.
    let starts = lock(&r.world.calls)
        .iter()
        .filter(|c| c[0] == json!("start_helper"))
        .count();
    assert_eq!(starts, 1);
    // The answer arrives on another thread and ends the "starting".
    let done = lock(&r.world.done).take().expect("done");
    let answer = gremlin_core::threads::start("ssm race answer", move || done(true, ""), None)
        .expect("thread");
    assert!(answer.wait(Duration::from_secs(20)));
    assert_eq!(
        backend.helper_message(),
        "Devices can't be disabled: the helper isn't running"
    );
}
