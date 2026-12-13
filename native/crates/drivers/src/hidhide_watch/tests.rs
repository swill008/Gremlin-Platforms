// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/hidhide_watch_expected.json` (made by today's
//! Python, `make_hidhide_watch_expected.py`): each scenario's steps are replayed over fakes
//! (the driver, the trace, the saved setup, the processes, the Input Tester link, the plugged
//! sticks) and a virtual clock, and every step's lines, timers, reads and calls are compared
//! with what Python's `gremlin.hidhide_watch` did. Then a run over [`FakeHidHide`], and the
//! device change that arrives during a check. No driver, process list or device is touched.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::SystemTime;

use gremlin_core::clock::{Limits, TimerFn, VirtualClock};
use gremlin_core::threads;
use gremlin_core::trace::parse_uuid;
use serde_json::json;

use super::*;
use crate::hidhide::ERROR_FILE_NOT_FOUND;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/hidhide_watch_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|s| s.as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn opt_strs(v: &Value) -> Option<Vec<String>> {
    v.is_array().then(|| strs(v))
}

fn state_of(v: &Value) -> Option<HidHideState> {
    v.is_object().then(|| HidHideState {
        cloak: v["cloak"].as_bool(),
        inverse: v["inverse"].as_bool(),
        apps: opt_strs(&v["apps"]),
        devices: opt_strs(&v["devices"]),
    })
}

// ------------------------------------------------------------------ the world

/// The scripted world every fake reads (the generator's `ENV`) and the events they record
/// (its `EV`).
struct World {
    env: Mutex<Value>,
    events: Mutex<Vec<Value>>,
    hooks: Mutex<Vec<Arc<dyn Fn() + Send + Sync>>>,
}

impl World {
    fn new(env: &Value) -> Arc<Self> {
        Arc::new(Self {
            env: Mutex::new(env.clone()),
            events: Mutex::default(),
            hooks: Mutex::default(),
        })
    }
    fn get(&self, key: &str) -> Value {
        lock(&self.env)[key].clone()
    }
    fn set(&self, env: &Value) {
        let mut mine = lock(&self.env);
        for (key, value) in env.as_object().expect("env object") {
            mine[key.as_str()] = value.clone();
        }
    }
    fn record(&self, event: Value) {
        lock(&self.events).push(event);
    }
    fn take_events(&self) -> Vec<Value> {
        std::mem::take(&mut lock(&self.events))
    }
    fn raises(&self, name: &str) -> Result<(), String> {
        if self
            .get("raises")
            .as_array()
            .is_some_and(|a| a.iter().any(|n| n.as_str() == Some(name)))
        {
            Err(format!("scripted {name}"))
        } else {
            Ok(())
        }
    }
}

struct ScriptDriver(Arc<World>);

impl WatchDriver for ScriptDriver {
    fn read_state(&self) -> Option<HidHideState> {
        self.0.record(json!(["read_state"]));
        state_of(&self.0.get("state"))
    }
    fn last_open_error(&self) -> i32 {
        self.0.get("open_error").as_i64().unwrap_or(0) as i32
    }
    fn in_use_once(&self) -> bool {
        self.0.record(json!(["in_use_once"]));
        self.0.get("in_use").as_bool().unwrap_or(false)
    }
    fn open_result(&self) -> String {
        self.0
            .get("open_result")
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn take_program_marks(&self) -> HashMap<&'static str, Mark> {
        let marks = std::mem::replace(&mut lock(&self.0.env)["marks"], json!({}));
        let mut out = HashMap::new();
        for key in ["cloak", "inverse", "apps", "devices"] {
            match &marks[key] {
                Value::Bool(b) => {
                    out.insert(key, Mark::Flag(*b));
                }
                Value::Array(_) => {
                    out.insert(key, Mark::List(strs(&marks[key])));
                }
                _ => {}
            }
        }
        out
    }
    fn hid_rows(&self) -> Vec<HidDevice> {
        self.0.record(json!(["list_hid_devices", true]));
        rows_of(&self.0.get("rows"))
    }
}

fn rows_of(v: &Value) -> Vec<HidDevice> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|r| HidDevice {
                    instance_id: r["instanceId"].as_str().unwrap_or_default().to_owned(),
                    instance_ids: strs(&r["instanceIds"]),
                    gaming_ids: None,
                    name: String::new(),
                    can_hide: true,
                    photo: String::new(),
                    gaming: true,
                    open_denied: false,
                })
                .collect()
        })
        .unwrap_or_default()
}

struct ScriptTrace(Arc<World>);

impl Trace for ScriptTrace {
    fn enabled(&self) -> bool {
        self.0.get("trace_on").as_bool().unwrap_or(false)
    }
    fn hidhide_ticked(&self) -> bool {
        self.0.get("hh_ticked").as_bool().unwrap_or(false)
    }
    fn ticked_devices(&self) -> Vec<DeviceKey> {
        strs(&self.0.get("ticked"))
            .iter()
            .filter_map(|u| parse_uuid(u))
            .collect()
    }
    fn warn(&self, text: &str) {
        self.0.record(json!(["warn", "HIDHIDE", "HidHide", text]));
    }
    fn hidhide(&self, text: &str, warning: bool) {
        self.0.record(json!(["hidhide", text, warning]));
    }
    fn on_change(&self, callback: Box<dyn Fn() + Send + Sync>) {
        lock(&self.0.hooks).push(Arc::from(callback));
    }
}

struct ScriptSaved(Arc<World>);

impl Saved for ScriptSaved {
    fn games(&self) -> Result<Vec<String>, String> {
        self.0.raises("games")?;
        Ok(strs(&self.0.get("games")))
    }
    fn hidhide_managed(&self) -> Result<bool, String> {
        self.0.raises("managed")?;
        Ok(self.0.get("managed").as_bool().unwrap_or(false))
    }
    fn saved_cloak(&self) -> Result<Option<bool>, String> {
        self.0.raises("saved_cloak")?;
        Ok(self.0.get("saved_cloak").as_bool())
    }
    fn saved_block_list(&self) -> Result<Option<bool>, String> {
        Ok(self.0.get("saved_block").as_bool())
    }
    fn saved_hidden(&self) -> Result<Option<Vec<String>>, String> {
        Ok(opt_strs(&self.0.get("saved_hidden")))
    }
}

struct ScriptAround(Arc<World>);

impl Around for ScriptAround {
    fn game_path_problems(&self, games: &[String]) -> Result<Vec<String>, String> {
        self.0.raises("game_problems")?;
        self.0.record(json!(["game_path_problems", games]));
        Ok(strs(&self.0.get("game_problems")))
    }
    fn change_known(&self) -> bool {
        !self.0.get("change").is_null()
    }
    fn stale_programs(&self, listed: &[String]) -> Result<Vec<Stale>, String> {
        self.0.raises("stale")?;
        self.0.record(json!(["started_before", listed]));
        Ok(self
            .0
            .get("stale")
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|s| Stale {
                        path: s["path"].as_str().unwrap_or_default().to_owned(),
                        start: s["start"].as_str().unwrap_or_default().to_owned(),
                        text: s["text"].as_str().unwrap_or_default().to_owned(),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
    fn tester_changed(&self, what: &str) -> Result<(), String> {
        self.0.raises("tester_changed")?;
        self.0.record(json!(["tester_changed", what]));
        Ok(())
    }
    fn result_text(&self, result: &Value) -> (String, bool) {
        self.0.record(json!(["result_text", result]));
        let text = self.0.get("tester_text");
        (
            text[0].as_str().unwrap_or_default().to_owned(),
            text[1].as_bool().unwrap_or(false),
        )
    }
    fn physical_sticks(&self) -> Result<Vec<Stick>, String> {
        self.0.raises("physical_sticks")?;
        Ok(self
            .0
            .get("sticks")
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|s| Stick {
                        uuid: parse_uuid(s["uuid"].as_str().unwrap_or_default()).expect("a uuid"),
                        name: s["name"].as_str().unwrap_or_default().to_owned(),
                        vid_pid: match (s["vid"].as_i64(), s["pid"].as_i64()) {
                            (Some(v), Some(p)) => Some((v, p)),
                            _ => None,
                        },
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
    fn hid_path(&self, uuid: DeviceKey) -> Result<String, String> {
        let text = uuid_text(uuid);
        if strs(&self.0.get("hid_path_raises")).contains(&text) {
            return Err("scripted hid_instance".into());
        }
        Ok(self.0.get("hid_paths")[text.as_str()]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }
    fn connect_device_change(&self, on: bool) -> Result<(), String> {
        self.0.raises("connect")?;
        self.0.record(json!(["connect", on]));
        Ok(())
    }
    fn debug(&self, text: &str) {
        self.0.record(json!(["debug", text]));
    }
}

/// A virtual clock that writes `timer` when one is asked for and `fire` when it runs (the
/// generator's scheduler writes the same).
struct RecClock {
    inner: VirtualClock,
    world: Arc<World>,
}

impl Clock for RecClock {
    fn now(&self) -> SystemTime {
        self.inner.now()
    }
    fn monotonic(&self) -> Duration {
        self.inner.monotonic()
    }
    fn sleep(&self, duration: Duration) {
        self.inner.sleep(duration);
    }
    fn wait_timeout(&self, event: &gremlin_core::sync::Event, duration: Duration) -> bool {
        self.inner.wait_timeout(event, duration)
    }
    fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle {
        self.world
            .record(json!(["timer", name, delay.as_secs_f64()]));
        let world = Arc::clone(&self.world);
        let label = name.to_owned();
        self.inner.call_after(
            name,
            delay,
            Box::new(move || {
                world.record(json!(["fire", label]));
                f();
            }),
        )
    }
}

fn clock(world: &Arc<World>) -> Arc<RecClock> {
    Arc::new(RecClock {
        inner: VirtualClock::with_limits(
            SystemTime::UNIX_EPOCH,
            Duration::ZERO,
            Limits {
                sleep: Duration::from_secs(5),
                settle: Duration::from_secs(10),
            },
        ),
        world: Arc::clone(world),
    })
}

fn make(world: &Arc<World>, driver: Arc<dyn WatchDriver>) -> (HidHideWatch, Arc<RecClock>) {
    let clock = clock(world);
    let watch = HidHideWatch::new(
        driver,
        Arc::new(ScriptTrace(Arc::clone(world))),
        Arc::new(ScriptSaved(Arc::clone(world))),
        Arc::new(ScriptAround(Arc::clone(world))),
        clock.clone(),
    );
    (watch, clock)
}

// ------------------------------------------------------------------ the golden replay

fn run_step(watch: &HidHideWatch, world: &Arc<World>, clock: &RecClock, step: &Value) {
    match step["op"].as_str().expect("an op") {
        "set" => world.set(&step["env"]),
        "start" => watch.start(),
        "stop" => watch.stop(),
        "install" => watch.install(),
        "trace_change" => {
            let hooks: Vec<_> = lock(&world.hooks).clone();
            for hook in hooks {
                hook();
            }
        }
        "advance" => {
            clock.inner.step(Duration::from_secs_f64(
                step["seconds"].as_f64().expect("seconds"),
            ));
        }
        "device_changed" => watch.device_changed(),
        "check" => watch.check(),
        "tester_result" => watch.tester_result(Some(&step["result"]).filter(|r| !r.is_null())),
        other => panic!("unknown op {other}"),
    }
}

#[test]
fn every_scenario_matches_python() {
    let golden = golden();
    let scenarios = golden["scenarios"].as_array().expect("scenarios");
    assert!(scenarios.len() >= 10);
    for scenario in scenarios {
        let name = scenario["name"].as_str().unwrap_or_default();
        let world = World::new(&scenario["env"]);
        let (watch, clock) = make(&world, Arc::new(ScriptDriver(Arc::clone(&world))));
        for (n, step) in scenario["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .enumerate()
        {
            run_step(&watch, &world, &clock, step);
            let label = format!("{name}, step {n} ({})", step["op"]);
            assert_eq!(
                Value::Array(world.take_events()),
                step["events"],
                "events of {label}"
            );
            assert_eq!(
                watch.running(),
                step["running"].as_bool().expect("running"),
                "running after {label}"
            );
            assert_eq!(
                watch.last_state(),
                state_of(&step["last_state"]),
                "last_state after {label}"
            );
        }
        watch.stop();
    }
}

// ------------------------------------------------------------------ over FakeHidHide

fn plain_env() -> Value {
    json!({
        "trace_on": true, "hh_ticked": true, "ticked": [], "open_error": 0, "open_result": "",
        "in_use": false, "marks": {}, "rows": [], "sticks": [], "hid_paths": {},
        "hid_path_raises": [], "managed": false, "saved_cloak": null, "saved_block": null,
        "saved_hidden": null, "games": [], "game_problems": [], "change": null, "stale": [],
        "tester_text": ["", false], "raises": [], "state": null,
    })
}

fn lines(world: &World) -> Vec<String> {
    world
        .take_events()
        .iter()
        .filter(|e| matches!(e[0].as_str(), Some("warn" | "hidhide" | "tester_changed")))
        .map(|e| {
            if e[0] == "warn" {
                format!("warn: {}", e[3].as_str().unwrap_or_default())
            } else if e[0] == "hidhide" {
                format!("line: {}", e[1].as_str().unwrap_or_default())
            } else {
                format!("tester: {}", e[1].as_str().unwrap_or_default())
            }
        })
        .collect()
}

#[test]
fn a_run_over_the_fake_driver_names_the_programs_own_changes() {
    let world = World::new(&plain_env());
    let fake = Arc::new(FakeHidHide::new());
    let (watch, _clock) = make(&world, fake.clone());
    watch.check();
    assert_eq!(
        lines(&world),
        ["line: HidHide now: cloak off, Allow list, 0 apps, 0 hidden devices"]
    );
    // The program's own writes carry its mark.
    assert!(fake.set_active(true));
    assert!(fake.set_blacklist(&["HID\\VID_1&PID_2\\A".to_owned()]));
    watch.check();
    assert_eq!(
        lines(&world),
        [
            "line: Cloak turned on by Gremlin-Platforms",
            "line: HID\\VID_1&PID_2\\A added to the hidden list by Gremlin-Platforms",
            "tester: settings",
        ]
    );
}

#[test]
fn a_missing_fake_driver_is_said_once_and_a_return_is_read_again() {
    let world = World::new(&plain_env());
    let fake = Arc::new(FakeHidHide::new());
    fake.set_present(false);
    let (watch, _clock) = make(&world, fake.clone());
    watch.check();
    watch.check();
    assert_eq!(lines(&world), ["line: HidHide not installed"]);
    assert_eq!(HidHide::last_open_error(&*fake), ERROR_FILE_NOT_FOUND);
    fake.set_present(true);
    watch.check();
    assert_eq!(
        lines(&world),
        ["line: HidHide now: cloak off, Allow list, 0 apps, 0 hidden devices"]
    );
    // A fake that goes away again is said again.
    fake.set_present(false);
    watch.check();
    assert_eq!(lines(&world), ["line: HidHide not installed"]);
}

// ------------------------------------------------------------------ the sticks

fn stick(uuid: &str, name: &str, vid: i64, pid: i64) -> Stick {
    Stick {
        uuid: parse_uuid(uuid).expect("a uuid"),
        name: name.to_owned(),
        vid_pid: Some((vid, pid)),
    }
}

#[test]
fn stick_rows_are_found_by_path_or_by_a_lone_vid_pid() {
    let a = "11111111-1111-1111-1111-111111111111";
    let b = "22222222-2222-2222-2222-222222222222";
    let world = World::new(&plain_env());
    world.set(&json!({
        "sticks": [
            {"uuid": a, "name": "A", "vid": 1133, "pid": 49686},
            {"uuid": b, "name": "B", "vid": 1103, "pid": 45322},
        ],
        "hid_paths": {a: "hid\\vid_046d&pid_c216\\7&aa"},
    }));
    let (watch, _clock) = make(&world, Arc::new(ScriptDriver(Arc::clone(&world))));
    let rows = vec![
        vec!["HID\\VID_046D&PID_C216\\7&AA".to_owned()],
        vec!["HID\\VID_046D&PID_C216\\7&AB".to_owned()],
        vec!["HID\\VID_044F&PID_B10A\\8&BB".to_owned()],
        vec![],
    ];
    // By path, whatever the case.
    assert_eq!(
        watch.stick_row_indices(&stick(a, "A", 1133, 49686), &rows),
        [0]
    );
    // No path, and no twin: by VID/PID.
    assert_eq!(
        watch.stick_row_indices(&stick(b, "B", 1103, 45322), &rows),
        [2]
    );
    // A stick whose ids can't be read has no rows.
    let unreadable = Stick {
        vid_pid: None,
        ..stick(b, "B", 0, 0)
    };
    assert!(watch.stick_row_indices(&unreadable, &rows).is_empty());
    // A twin: no VID/PID guess.
    world.set(&json!({"sticks": [
        {"uuid": a, "name": "A", "vid": 1103, "pid": 45322},
        {"uuid": b, "name": "B", "vid": 1103, "pid": 45322},
    ]}));
    assert!(watch
        .stick_row_indices(&stick(b, "B", 1103, 45322), &rows)
        .is_empty());
}

// ------------------------------------------------------------------ the race

/// Holds `hid_rows` until the test lets go.
struct GatedDriver {
    inner: ScriptDriver,
    armed: AtomicBool,
    entered: Mutex<Sender<()>>,
    release: Mutex<Receiver<()>>,
}

impl WatchDriver for GatedDriver {
    fn read_state(&self) -> Option<HidHideState> {
        self.inner.read_state()
    }
    fn last_open_error(&self) -> i32 {
        self.inner.last_open_error()
    }
    fn in_use_once(&self) -> bool {
        self.inner.in_use_once()
    }
    fn open_result(&self) -> String {
        self.inner.open_result()
    }
    fn take_program_marks(&self) -> HashMap<&'static str, Mark> {
        self.inner.take_program_marks()
    }
    fn hid_rows(&self) -> Vec<HidDevice> {
        let rows = self.inner.hid_rows();
        if self.armed.swap(false, Ordering::SeqCst) {
            lock(&self.entered).send(()).expect("the test is listening");
            // Bounded: the test releases it, or this gives up.
            let _ = lock(&self.release).recv_timeout(Duration::from_secs(10));
        }
        rows
    }
}

#[test]
fn a_device_change_during_a_check_is_not_lost() {
    let a = "11111111-1111-1111-1111-111111111111";
    let world = World::new(&plain_env());
    world.set(&json!({
        "ticked": [a],
        "sticks": [{"uuid": a, "name": "Stick A", "vid": 1133, "pid": 49686}],
        "hid_paths": {a: "HID\\VID_046D&PID_C216\\7&AA"},
        "rows": [{"instanceIds": ["HID\\VID_046D&PID_C216\\7&AA"]}],
        "state": {"cloak": false, "inverse": false, "apps": [], "devices": []},
    }));
    let (entered_tx, entered_rx) = channel();
    let (release_tx, release_rx) = channel();
    let driver = Arc::new(GatedDriver {
        inner: ScriptDriver(Arc::clone(&world)),
        armed: AtomicBool::new(true),
        entered: Mutex::new(entered_tx),
        release: Mutex::new(release_rx),
    });
    let (watch, clock) = make(&world, driver);
    watch.start();
    // A check on its own thread stops while it reads HidHide's device rows.
    let runner = watch.clone();
    let thread = threads::start("hh-watch-race", move || runner.check(), None).expect("thread");
    entered_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the check reached the device rows");
    // A device comes: the rows read just now are already old.
    watch.device_changed();
    release_tx.send(()).expect("release");
    assert!(thread.wait(Duration::from_secs(10)), "the check finished");
    let reads = |events: &[Value]| events.iter().filter(|e| e[0] == "list_hid_devices").count();
    let first = world.take_events();
    assert_eq!(reads(&first), 1);
    assert!(
        first.iter().all(|e| e[0] != "debug"),
        "the check did not fail: {first:?}"
    );
    // The next checks (the first tick, the device change timer) read the rows anew.
    clock.inner.step(DEVICE_CHANGE_DELAY);
    let second = world.take_events();
    assert_eq!(reads(&second), 1, "the rows were read again: {second:?}");
    assert!(second.iter().all(|e| e[0] != "debug"));
    watch.stop();
}
