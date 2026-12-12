// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests of [`RustResetBackend`] against `test/golden_files/reset_devices_backend.json`
//! (made by today's Python, `make_reset_devices_backend.py`, from
//! `rust_install._ResetDevicesBackend`) with a fake clock, presence, runner, process list and
//! log. Nothing here lists, resets or elevates a real device.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::{Clock, TimerFn};
use gremlin_core::sync::lock;
use gremlin_core::threads::TimerHandle;
use gremlin_os_win::process_paths::{self, LocalTime, Program};
use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/reset_devices_backend.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(s).collect())
        .unwrap_or_default()
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

/// Time that only moves when something sleeps.
struct FakeClock {
    now: Mutex<Duration>,
}

impl FakeClock {
    fn new(start_secs: u64) -> Arc<Self> {
        Arc::new(Self {
            now: Mutex::new(Duration::from_secs(start_secs)),
        })
    }
    fn get(&self) -> Duration {
        *lock(&self.now)
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + self.get()
    }
    fn monotonic(&self) -> Duration {
        self.get()
    }
    fn sleep(&self, duration: Duration) {
        *lock(&self.now) += duration;
    }
    fn wait_timeout(&self, _event: &gremlin_core::sync::Event, duration: Duration) -> bool {
        self.sleep(duration);
        false
    }
    fn call_after(&self, name: &str, _delay: Duration, f: TimerFn) -> TimerHandle {
        // Never used by a reset: a real timer, cancelled at once.
        let handle =
            gremlin_core::clock::SystemClock.call_after(name, Duration::from_secs(3600), f);
        handle.cancel();
        handle
    }
}

struct Rows(Result<Vec<Row>, String>);

impl HidRows for Rows {
    fn rows(&self) -> Result<Vec<Row>, String> {
        self.0.clone()
    }
}

struct Profile(Vec<String>);

impl ProfileDevices for Profile {
    fn names(&self) -> Vec<String> {
        self.0.clone()
    }
}

/// A process list; asks for `wanted` the way `process_paths.running_programs` does.
struct Processes(Vec<String>);

impl ProcessSource for Processes {
    fn processes(&self, wanted: Option<&std::collections::HashSet<String>>) -> Vec<Program> {
        self.0
            .iter()
            .filter(|p| wanted.is_none_or(|w| w.contains(&process_paths::name(p))))
            .map(|p| (p.clone(), None::<LocalTime>))
            .collect()
    }
}

/// A restart that answers from a script and notes the ids it was sent and when.
struct Scripted {
    spec: Vec<Value>,
    sent: Mutex<Vec<Vec<String>>>,
    ran_at: Arc<Mutex<Option<Duration>>>,
    clock: Arc<FakeClock>,
}

impl Runner for Scripted {
    fn run(&self, ids: &[String]) -> Result<Option<Vec<(String, i64)>>, RunError> {
        lock(&self.sent).push(ids.to_vec());
        *lock(&self.ran_at) = Some(self.clock.get());
        match self.spec[0].as_str().expect("kind") {
            "cancel" => Err(RunError::Cancelled),
            "timeout" => Err(RunError::Timeout("pnputil did not finish in time".into())),
            "none" => Ok(None),
            "error" => Err(RunError::Os(s(&self.spec[1]))),
            _ => Ok(Some(
                self.spec[1]
                    .as_object()
                    .expect("codes")
                    .iter()
                    .map(|(k, v)| (k.clone(), int(v)))
                    .collect(),
            )),
        }
    }
}

/// The system log, the trace, the Input Tester link: what a report writes and asks.
#[derive(Default)]
struct Recorder {
    log: Mutex<Vec<(String, String)>>,
    trace: Mutex<Vec<(String, bool)>>,
    written: Mutex<u32>,
    tracing: bool,
    /// `(running, expected file exists, failure)`.
    link: (bool, bool, Option<String>),
}

impl ReportEnv for Recorder {
    fn info(&self, text: &str) {
        lock(&self.log).push(("INFO".into(), text.to_owned()));
    }
    fn warning(&self, text: &str) {
        lock(&self.log).push(("WARNING".into(), text.to_owned()));
    }
    fn tracing(&self) -> bool {
        self.tracing
    }
    fn trace_hidhide(&self, text: &str, warning: bool) {
        lock(&self.trace).push((text.to_owned(), warning));
    }
    fn tester_wants_expected(&self) -> Result<bool, String> {
        if self.link.2.as_deref() == Some("running") {
            return Err("boom running".into());
        }
        Ok(self.link.0 || self.link.1)
    }
    fn write_expected(&self) -> Result<(), String> {
        if self.link.2.as_deref() == Some("write") {
            return Err("boom write".into());
        }
        *lock(&self.written) += 1;
        Ok(())
    }
}

fn row_of(v: &Value) -> Row {
    Row {
        hid_id: s(&v["hid_id"]),
        usb_id: s(&v["usb_id"]),
        bus_id: s(&v["bus_id"]),
        bus_desc: s(&v["bus_desc"]),
        name: s(&v["name"]),
        windows_name: s(&v["windows_name"]),
        vid: int(&v["vid"]),
        pid: int(&v["pid"]),
    }
}

fn device_of(v: &Value) -> Device {
    Device {
        usb_id: s(&v[0]),
        hid_ids: strs(&v[1]),
        name: s(&v[2]),
        windows_name: s(&v[3]),
        vid: u32::try_from(int(&v[4])).expect("vid"),
        pid: u32::try_from(int(&v[5])).expect("pid"),
        hidden: v[6].as_bool().expect("hidden"),
        in_profile: v[7].as_bool().expect("in_profile"),
    }
}

fn never(_: &str) -> bool {
    true
}

struct Rig {
    backend: RustResetBackend,
    recorder: Arc<Recorder>,
}

fn rig(
    rows: Result<Vec<Row>, String>,
    profile: Vec<String>,
    processes: Vec<String>,
    runner: Arc<dyn Runner + Send + Sync>,
    present: Presence,
    clock: Arc<FakeClock>,
    recorder: Recorder,
) -> Rig {
    let recorder = Arc::new(recorder);
    Rig {
        backend: RustResetBackend::new(
            Arc::new(Rows(rows)),
            Arc::new(Profile(profile)),
            Arc::new(Processes(processes)),
            runner,
            present,
            clock,
            recorder.clone(),
        ),
        recorder,
    }
}

fn simple(rows: Vec<Row>, profile: Vec<String>, processes: Vec<String>) -> Rig {
    let clock = FakeClock::new(1000);
    let runner = Scripted {
        spec: vec![Value::from("none")],
        sent: Mutex::default(),
        ran_at: Arc::default(),
        clock: clock.clone(),
    };
    rig(
        Ok(rows),
        profile,
        processes,
        Arc::new(runner),
        Arc::new(never),
        clock,
        Recorder::default(),
    )
}

#[test]
fn list_devices_matches_python() {
    let g = golden();
    let rows: Vec<Row> = g["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(row_of)
        .collect();
    let cases = g["list"].as_array().expect("cases");
    assert_eq!(cases.len(), 6);
    for case in cases {
        let rig = simple(rows.clone(), strs(&case["profile"]), Vec::new());
        let names: HashMap<String, String> = case["names"]
            .as_object()
            .expect("names")
            .iter()
            .map(|(k, v)| (k.clone(), s(v)))
            .collect();
        let got = rig
            .backend
            .list_devices(&strs(&case["hidden"]), &names)
            .expect("devices");
        let want: Vec<Device> = case["devices"]
            .as_array()
            .expect("devices")
            .iter()
            .map(device_of)
            .collect();
        assert_eq!(got, want, "{case}");
    }
}

#[test]
fn an_unreadable_walk_lists_nothing() {
    let rig = rig(
        Err("walk failed".into()),
        Vec::new(),
        Vec::new(),
        Arc::new(Scripted {
            spec: vec![Value::from("none")],
            sent: Mutex::default(),
            ran_at: Arc::default(),
            clock: FakeClock::new(0),
        }),
        Arc::new(never),
        FakeClock::new(0),
        Recorder::default(),
    );
    assert_eq!(rig.backend.list_devices(&[], &HashMap::new()), None);
}

#[test]
fn reset_and_its_log_match_python() {
    let g = golden();
    let scenarios = g["reset"].as_array().expect("scenarios");
    assert_eq!(scenarios.len(), 16);
    for sc in scenarios {
        let name = s(&sc["name"]);
        let clock = FakeClock::new(1000);
        let ran_at: Arc<Mutex<Option<Duration>>> = Arc::default();
        let absent_before = strs(&sc["absent_before"]);
        let spans = sc["present"].as_object().expect("present").clone();
        let present: Presence = {
            let (clock, ran_at) = (clock.clone(), ran_at.clone());
            Arc::new(move |instance: &str| {
                let key = instance.to_uppercase();
                let Some(ran) = *lock(&ran_at) else {
                    return !absent_before.contains(&key);
                };
                let Some(spans) = spans.get(&key) else {
                    return true;
                };
                let now = (clock.get() - ran).as_secs_f64();
                spans.as_array().expect("spans").iter().any(|span| {
                    let from = span[0].as_f64().expect("from");
                    let to = span[1].as_f64();
                    from <= now && to.is_none_or(|to| now < to)
                })
            })
        };
        let runner = Arc::new(Scripted {
            spec: sc["runner"].as_array().expect("runner").clone(),
            sent: Mutex::default(),
            ran_at,
            clock: clock.clone(),
        });
        struct Shared(Arc<Scripted>);
        impl Runner for Shared {
            fn run(&self, ids: &[String]) -> Result<Option<Vec<(String, i64)>>, RunError> {
                self.0.run(ids)
            }
        }
        let tracing = &sc["tracing"];
        let link = &sc["link"];
        let rig = rig(
            Ok(Vec::new()),
            Vec::new(),
            Vec::new(),
            Arc::new(Shared(runner.clone())),
            present,
            clock,
            Recorder {
                tracing: tracing[0].as_bool().unwrap() && tracing[1].as_bool().unwrap(),
                link: (
                    link[0].as_bool().unwrap(),
                    link[1].as_bool().unwrap(),
                    link[2].as_str().map(str::to_owned),
                ),
                ..Recorder::default()
            },
        );
        let devices: Vec<Device> = sc["devices"]
            .as_array()
            .expect("devices")
            .iter()
            .map(device_of)
            .collect();
        let got = rig.backend.reset(&devices);
        let want_sent: Vec<Vec<String>> = sc["sent"]
            .as_array()
            .expect("sent")
            .iter()
            .map(strs)
            .collect();
        assert_eq!(*lock(&runner.sent), want_sent, "{name}: ids sent");
        match sc["error"].as_str() {
            Some(error) => assert_eq!(got, Err(error.to_owned()), "{name}"),
            None => {
                let got = got.expect(&name);
                let want = sc["entries"].as_array().expect("entries");
                assert_eq!(got.len(), want.len(), "{name}");
                for (e, w) in got.iter().zip(want) {
                    assert_eq!(e.usb_id, s(&w[0]), "{name}");
                    assert_eq!(e.text, s(&w[1]), "{name}");
                    assert_eq!(e.outcome, s(&w[2]), "{name}");
                    match (e.back_after, w[3].as_f64()) {
                        (None, None) => {}
                        (Some(a), Some(b)) => assert!((a - b).abs() < 1e-6, "{name}: {a} {b}"),
                        other => panic!("{name}: back_after {other:?}"),
                    }
                }
            }
        }
        let log: Vec<(String, String)> = sc["log"]
            .as_array()
            .expect("log")
            .iter()
            .map(|l| (s(&l[0]), s(&l[1])))
            .collect();
        assert_eq!(*lock(&rig.recorder.log), log, "{name}: system.log");
        let trace: Vec<(String, bool)> = sc["trace_lines"]
            .as_array()
            .expect("trace")
            .iter()
            .map(|l| (s(&l[0]), l[1].as_bool().unwrap()))
            .collect();
        assert_eq!(*lock(&rig.recorder.trace), trace, "{name}: trace");
        assert_eq!(
            i64::from(*lock(&rig.recorder.written)),
            int(&sc["written"]),
            "{name}: expected.json"
        );
    }
}

#[test]
fn running_games_match_python() {
    let g = golden();
    let procs: Vec<String> = g["processes"]
        .as_array()
        .expect("processes")
        .iter()
        .map(|p| s(&p[0]))
        .collect();
    for case in g["games"].as_array().expect("games") {
        let rig = simple(Vec::new(), Vec::new(), procs.clone());
        assert_eq!(
            rig.backend.running_games(&strs(&case["games"])),
            Some(strs(&case["result"])),
            "{case}"
        );
    }
}

#[test]
fn a_device_back_is_one_log_line() {
    let g = golden();
    for case in g["back"].as_array().expect("back") {
        let rig = simple(Vec::new(), Vec::new(), Vec::new());
        rig.backend.report_back(&device_of(&case["device"]));
        let want: Vec<(String, String)> = case["log"]
            .as_array()
            .expect("log")
            .iter()
            .map(|l| (s(&l[0]), s(&l[1])))
            .collect();
        assert_eq!(*lock(&rig.recorder.log), want, "{case}");
    }
}

#[test]
fn the_real_restart_refuses_under_test() {
    // The seam the app installs: under any cargo test the elevated runner never starts a
    // process (`device_reset::ElevatedRunner`), so no test can restart a device.
    let result = device_reset::ElevatedRunner.run(&["USB\\VID_1&PID_1\\A".to_owned()]);
    assert!(matches!(result, Err(RunError::Blocked(_))), "{result:?}");
}

/// The window lists devices on its worker while a reset runs on another, and Python's device
/// watch can ask again: one backend answers every thread the same, every time.
#[test]
fn threads_asking_together_get_the_same_answers() {
    let g = golden();
    let rows: Vec<Row> = g["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(row_of)
        .collect();
    let rig = Arc::new(simple(rows, vec!["VKB Gladiator".to_owned()], Vec::new()));
    let alone = rig
        .backend
        .list_devices(&[], &HashMap::new())
        .expect("devices");
    let answers: Arc<Mutex<Vec<Option<Vec<Device>>>>> = Arc::default();
    let workers: Vec<_> = (0..8)
        .map(|n| {
            let (rig, answers) = (Arc::clone(&rig), Arc::clone(&answers));
            gremlin_core::threads::start(
                &format!("reset-race-{n}"),
                move || {
                    for _ in 0..50 {
                        let got = rig.backend.list_devices(&[], &HashMap::new());
                        lock(&answers).push(got);
                    }
                },
                None,
            )
            .expect("start")
        })
        .collect();
    for worker in &workers {
        assert!(worker.wait(Duration::from_secs(30)), "a worker did not end");
    }
    let answers = lock(&answers);
    assert_eq!(answers.len(), 400);
    assert!(answers.iter().all(|l| l.as_ref() == Some(&alone)));
}
