// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's program calls over the real settings owner (`Config` in a temporary
//! folder), the real notice hub, and recording fakes for the core manager, the device disabler,
//! the device change signal and the HID device list. Nothing here turns a display off, starts
//! the screen saver, reads a real device or starts the elevated helper.
//!
//! The golden (`test/golden_files/ssm_start_expected.json`, saved answers kept by hand) is the
//! old model over the same fakes, replayed step by step: the same calls in the same order.
//! The races: a device change while `start` runs, `configChanged` while the mode's device hook
//! runs under its lock (a wake), and quit while the helper starts (the real disabler).

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::Config;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::screen_saver::device_disable::SwitchRecord;
use gremlin_core::screen_saver::disabler::{DeviceDisabler, DoneFn};
use gremlin_core::screen_saver::{
    AfterInput, BeforePowerOff, InputDevice as CoreInput, PowerOffWait, Settings, Status,
    WindowsApi,
};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads;
use gremlin_core::trace::Tracer;
use gremlin_os_win::hid_report_scan::PresentDevice;
use gremlin_os_win::power_requests::{self, ProgramRequest};
use serde_json::{json, Value as Json};

use super::super::{
    HelperDisabler, Listener1, Listener2, OptionRegistrar, RustScreenSaverBackend, Scans,
    SsmManager, SsmParts, WakeSink,
};
use super::{ArrivalSource, ProgramPorts};
use crate::backends::test_support::TestMain;
use crate::screen_saver_state::ScreenSaverBackend;
use crate::screen_saver_window as w;
use crate::test_log::{capture_logs, logged};

const GOLDEN: &str = include_str!("../../../../../../../test/golden_files/ssm_start_expected.json");

type Calls = Arc<Mutex<Vec<Json>>>;

#[derive(Default)]
struct World {
    calls: Calls,
    settings: Mutex<Settings>,
    running: AtomicBool,
    done: Mutex<Option<DoneFn>>,
    present: Mutex<Vec<(String, String)>>,
    before: Mutex<Option<BeforePowerOff>>,
    after: Mutex<Option<AfterInput>>,
    /// The core's lock: `apply` takes it, and the hooks run under it (as the core runs them).
    mode_lock: Mutex<()>,
}

impl World {
    fn call(&self, c: Json) {
        lock(&self.calls).push(c);
    }
}

struct Mgr(Arc<World>);

impl SsmManager for Mgr {
    fn status(&self) -> Status {
        Status::default()
    }
    fn test_remaining(&self) -> i64 {
        0
    }
    fn start_test(&self, _seconds: f64) {}
    fn cancel_test(&self) {}
    fn settings(&self) -> Settings {
        lock(&self.0.settings).clone()
    }
    fn apply(&self, s: &Settings) {
        let _core = lock(&self.0.mode_lock);
        self.0.call(json!(["apply", {
            "enabled": s.enabled, "screen_saver_on": s.screen_saver_on,
            "screen_saver_wait_s": s.screen_saver_wait_s,
            "power_off_on": s.power_off_on, "power_off_wait_s": s.power_off_wait_s,
            "hold_fullscreen": s.hold_fullscreen, "hold_controller": s.hold_controller,
            "controller_movement_pct": s.controller_movement_pct,
            "controller_hold_s": s.controller_hold_s, "devices_wait_s": s.devices_wait_s,
        }]));
        *lock(&self.0.settings) = s.clone();
    }
    fn set_wake_devices(&self, ids: &[String]) {
        self.0.call(json!(["set_wake_devices", ids]));
    }
    fn set_controller_ignored(&self, ids: &[String]) {
        self.0.call(json!(["set_controller_ignored", ids]));
    }
    fn hold_now(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn set_press_listener(&self, _listener: Option<Listener2>) {}
    fn set_activity_listener(&self, _listener: Option<Listener1>) {}
    fn start_detection(&self) -> bool {
        false
    }
    fn stop_detection(&self) {}
    fn set_device_hooks(&self, before: Option<BeforePowerOff>, after: Option<AfterInput>) {
        let _core = lock(&self.0.mode_lock);
        self.0.call(json!([
            "set_device_hooks",
            before.is_some(),
            after.is_some()
        ]));
        *lock(&self.0.before) = before;
        *lock(&self.0.after) = after;
    }
    fn turn_off_now(&self) {
        self.0.call(json!(["turn_off_now"]));
    }
    fn shutdown(&self) {
        self.0.call(json!(["shutdown"]));
    }
}

/// A wake as the core runs it: the hooks under the mode's lock.
fn wake(world: &World) {
    let _core = lock(&world.mode_lock);
    if let Some(after) = lock(&world.after).as_ref() {
        after();
    }
    if let Some(before) = lock(&world.before).as_ref() {
        let _ = before();
    }
}

struct Helper(Arc<World>);

impl HelperDisabler for Helper {
    fn helper_running(&self) -> bool {
        self.0.running.load(Ordering::SeqCst)
    }
    fn status_text(&self) -> String {
        String::new()
    }
    fn start_helper(&self, done: DoneFn) {
        self.0.call(json!(["start_helper"]));
        *lock(&self.0.done) = Some(done);
    }
    fn enable_pending(&self) {
        self.0.call(json!(["enable_pending"]));
    }
    fn pending_names(&self) -> Vec<String> {
        Vec::new()
    }
    fn disable(&self, devices: &[(String, String)]) -> Arc<dyn PowerOffWait> {
        self.0.call(json!(["disable", devices]));
        Arc::new(SwitchRecord::new(devices.len(), Box::new(|| false)))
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
        _seconds: f64,
        _stop: &dyn Fn() -> bool,
    ) -> Result<Vec<(String, String, f64)>, String> {
        Err("not in these tests".to_owned())
    }
    fn list_requests(&self) -> Result<power_requests::RequestsResult, String> {
        Err("not in these tests".to_owned())
    }
    fn split(&self, programs: &[ProgramRequest]) -> (Vec<ProgramRequest>, Vec<ProgramRequest>) {
        (programs.to_vec(), Vec::new())
    }
    fn set_ignored(&self, _n: &str, _i: bool, _k: &str) -> Result<(bool, String), String> {
        Err("not in these tests".to_owned())
    }
    fn present(&self) -> Result<Vec<PresentDevice>, String> {
        Ok(lock(&self.0.present)
            .iter()
            .map(|(id, name)| PresentDevice {
                instance_id: id.clone(),
                path: format!("\\\\?\\{id}"),
                description: name.clone(),
            })
            .collect())
    }
    fn device_name(&self, device: &PresentDevice) -> String {
        device.description.clone()
    }
}

/// No Windows here: every read is "nothing", every action refused.
struct NoWindows;

impl WindowsApi for NoWindows {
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
        Vec::new()
    }
}

/// `signal.configChanged`'s connections as the old program's fake signal recorded them.
struct RecordingHub {
    hub: Arc<Hub>,
    calls: Calls,
}

impl NoticeHub for RecordingHub {
    fn subscribe(
        &self,
        topic: Topic,
        delivery: gremlin_core::notices::Delivery,
        handler: Handler,
    ) -> SubscriptionId {
        if topic == Topic::ConfigChanged {
            lock(&self.calls).push(json!(["connect", "configChanged"]));
        }
        self.hub.subscribe(topic, delivery, handler)
    }
    fn unsubscribe(&self, id: SubscriptionId) {
        lock(&self.calls).push(json!(["disconnect", "configChanged"]));
        self.hub.unsubscribe(id);
    }
    fn send(&self, notice: Notice, origin: Origin) {
        self.hub.send(notice, origin);
    }
}

/// `device_change_event`, recording as the old program's fake signal did.
struct Arrival {
    calls: Calls,
    next: AtomicU64,
    slots: Mutex<Vec<(u64, Slot)>>,
}

type Slot = Arc<dyn Fn() + Send + Sync>;

impl Arrival {
    fn emit(&self) {
        lock(&self.calls).push(json!(["emit", "device_change_event"]));
        self.emit_quiet();
    }
    fn emit_quiet(&self) {
        let slots: Vec<_> = lock(&self.slots).iter().map(|(_, s)| s.clone()).collect();
        for slot in slots {
            slot();
        }
    }
}

impl ArrivalSource for Arrival {
    fn connect(&self, slot: Arc<dyn Fn() + Send + Sync>) -> u64 {
        lock(&self.calls).push(json!(["connect", "device_change_event"]));
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        lock(&self.slots).push((id, slot));
        id
    }
    fn disconnect(&self, id: u64) {
        lock(&self.calls).push(json!(["disconnect", "device_change_event"]));
        lock(&self.slots).retain(|(i, _)| *i != id);
    }
}

struct Rig {
    world: Arc<World>,
    backend: RustScreenSaverBackend,
    hub: Arc<Hub>,
    ports: ProgramPorts,
    arrival: Arc<Arrival>,
    tracer: Tracer,
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn rig_with(disabler: Arc<dyn HelperDisabler>, world: Arc<World>) -> Rig {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("ssm_prog_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let clock: Arc<dyn gremlin_core::clock::Clock> = Arc::new(VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(5),
    ));
    let config = Arc::new(Config::open(dir.join("configuration.json"), clock.clone()));
    let tracer = Tracer::new(clock.clone(), None);
    let calls = world.calls.clone();
    let hub = Arc::new(Hub::new(TestMain::new()));
    // The old program's fake signal recorded each emit before calling the slots.
    let emits = calls.clone();
    hub.subscribe(
        Topic::ConfigChanged,
        gremlin_core::notices::Delivery::Direct,
        Arc::new(move |_| lock(&emits).push(json!(["emit", "configChanged"]))),
    );
    let arrival = Arc::new(Arrival {
        calls: calls.clone(),
        next: AtomicU64::new(1),
        slots: Mutex::default(),
    });
    let trace_calls = calls.clone();
    let backend = RustScreenSaverBackend::new(SsmParts {
        config: config.clone(),
        registrar: config.clone() as Arc<dyn OptionRegistrar>,
        manager: Arc::new(Mgr(world.clone())),
        disabler,
        windows: Arc::new(NoWindows),
        scans: Arc::new(FakeScans(world.clone())),
        tracer: tracer.clone(),
        trace_line: Arc::new(move |t| lock(&trace_calls).push(json!(["trace", t]))),
        wake: WakeSink {
            press: Arc::new(|_, _| {}),
            activity: Arc::new(|_| {}),
        },
        clock,
    });
    let ports = ProgramPorts {
        hub: Arc::new(RecordingHub {
            hub: hub.clone(),
            calls,
        }),
        arrival: arrival.clone(),
    };
    Rig {
        world,
        backend,
        hub,
        ports,
        arrival,
        tracer,
    }
}

fn rig() -> Rig {
    let world = Arc::new(World::default());
    rig_with(Arc::new(Helper(world.clone())), world)
}

impl Rig {
    fn set(&self, name: &str, value: Json) {
        self.backend.set(name, &value).expect("saved");
    }
    fn send_config_changed(&self) {
        self.hub
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    }
}

fn s(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

#[test]
fn every_program_call_of_the_python_model_leaves_the_same_calls_in_the_same_order() {
    capture_logs();
    let g: Json = serde_json::from_str(GOLDEN).expect("valid JSON");
    let devices = g["devices"].clone();
    let wake_rows = g["wake"].clone();
    let r = rig();
    let steps = g["steps"].as_array().expect("steps");
    assert_eq!(steps.len(), 30);
    for step in steps {
        let op = s(&step["op"]);
        let label = step["args"].get(0).cloned().unwrap_or(Json::Null);
        // The state the generator set up before this step.
        match (op.as_str(), label.as_str().unwrap_or_default()) {
            ("config_changed", "on, power off on, no devices") => {
                r.set(w::ENABLED, json!(true));
                r.set(w::OFF_ON, json!(true));
                r.set(w::WAKE_PC, wake_rows.clone());
            }
            ("config_changed", "automatic device: helper starts") => {
                r.set(w::DEVICES, devices.clone());
            }
            ("config_changed", "helper running") => r.world.running.store(true, Ordering::SeqCst),
            ("before_power_off", "stick connected") => {
                *lock(&r.world.present) = vec![
                    ("HID\\VID_044F&PID_0402\\7&1".into(), "Stick".into()),
                    ("HID\\VID_044F&PID_0403\\7&2".into(), "Pedals".into()),
                    ("ROOT\\HIDCLASS\\0000".into(), "vJoy Device".into()),
                ];
            }
            ("config_changed", "power off off") => r.set(w::OFF_ON, json!(false)),
            ("config_changed", "helper wanted again") => {
                r.world.running.store(false, Ordering::SeqCst);
                r.set(w::OFF_ON, json!(true));
            }
            _ => {}
        }
        lock(&r.world.calls).clear();
        let b = &r.backend;
        let ret = match op.as_str() {
            "recover_at_start" => {
                b.recover_at_start();
                Json::Null
            }
            "start" => {
                b.start(&r.ports);
                Json::Null
            }
            "before_power_off" => match b.before_power_off() {
                Some(record) => json!(["record", record.asked()]),
                None => Json::Null,
            },
            "after_input" => {
                b.after_input();
                Json::Null
            }
            "arrival" => {
                r.arrival.emit();
                Json::Null
            }
            "config_changed" => {
                r.send_config_changed();
                Json::Null
            }
            "helper_done" => {
                let done = lock(&r.world.done).take().expect("a helper start waiting");
                if label == json!("ok") {
                    done(true, "");
                } else {
                    done(false, "Windows didn't get administrator permission. Try again and choose Yes when Windows asks.");
                }
                Json::Null
            }
            "ssm_enabled" => json!(b.ssm_enabled()),
            "set_ssm_enabled" => {
                b.set_ssm_enabled(label == json!(true));
                Json::Null
            }
            "turn_displays_off_now" => {
                b.turn_displays_off_now();
                Json::Null
            }
            "shutdown" => {
                b.shutdown();
                Json::Null
            }
            "stop_helper" => {
                b.stop_helper();
                Json::Null
            }
            other => panic!("unknown step {other}"),
        };
        let what = format!("{op} {label}");
        assert_eq!(ret, step["ret"], "{what}: answer");
        // The trace's own calls are checked below: the snapshot is the tracer's, not a fake.
        let want: Vec<Json> = step["calls"]
            .as_array()
            .expect("calls")
            .iter()
            .filter(|c| c[0] != json!("register_snapshot") && c[0] != json!("snapshot_changed"))
            .cloned()
            .collect();
        assert_eq!(*lock(&r.world.calls), want, "{what}: calls");
        for line in step["log"].as_array().expect("log") {
            // The old program's level name WARNING is the log crate's WARN.
            let line = s(line).replacen("WARNING:", "WARN:", 1);
            if line.contains("Screen Saver Mode") {
                assert!(logged(&line), "{what}: logged {line}");
            }
        }
    }
    // start registered the state snapshot's section (`register_snapshot`).
    assert!(r.tracer.snapshot_text().contains("Screen Saver Mode"));
}

/// Race: device changes arrive (the hot-plug thread) while `start` runs on the main thread.
/// Nothing deadlocks; every change after `start` has connected reaches the disabler once;
/// none reaches it after `shutdown`.
#[test]
fn a_device_change_during_start_is_retried_once_connected_and_never_after_quit() {
    for _ in 0..20 {
        let r = Arc::new(rig());
        let stop = Arc::new(AtomicBool::new(false));
        let emitter = {
            let (arrival, stop) = (r.arrival.clone(), stop.clone());
            threads::start(
                "test arrivals",
                move || {
                    while !stop.load(Ordering::SeqCst) {
                        arrival.emit_quiet();
                    }
                },
                None,
            )
            .expect("thread")
        };
        r.backend.start(&r.ports);
        let count = || {
            lock(&r.world.calls)
                .iter()
                .filter(|c| c[0] == json!("on_device_arrival"))
                .count()
        };
        // Once connected, changes reach the disabler.
        let tick = Event::new();
        for _ in 0..500 {
            if count() > 0 {
                break;
            }
            tick.wait_timeout(Duration::from_millis(2));
        }
        assert!(count() > 0, "a change after start was retried");
        r.backend.shutdown();
        stop.store(true, Ordering::SeqCst);
        assert!(emitter.wait(Duration::from_secs(10)), "the emitter ended");
        let after = count();
        r.arrival.emit_quiet();
        assert_eq!(count(), after, "nothing after quit");
    }
}

/// Race: `configChanged` (History's Restore, the tray) comes from another thread while the
/// mode wakes and runs its device hooks under its own lock. The hooks never take a lock the
/// settings path holds while it calls the mode, so neither side waits on the other.
#[test]
fn config_changed_during_a_wake_does_not_deadlock() {
    let r = Arc::new(rig());
    r.set(w::ENABLED, json!(true));
    r.set(w::OFF_ON, json!(true));
    r.set(
        w::DEVICES,
        json!([{"key": "Stick|1", "name": "Stick",
                "instance_ids": ["HID\\VID_044F&PID_0402\\7&1"], "rate": 125.0,
                "choice": "automatic", "virtual": false, "last_seen": ""}]),
    );
    *lock(&r.world.present) = vec![("HID\\VID_044F&PID_0402\\7&1".into(), "Stick".into())];
    r.world.running.store(true, Ordering::SeqCst);
    r.backend.start(&r.ports);
    let stop = Arc::new(AtomicBool::new(false));
    let waker = {
        let (world, stop) = (r.world.clone(), stop.clone());
        threads::start(
            "test wakes",
            move || {
                while !stop.load(Ordering::SeqCst) {
                    wake(&world);
                }
            },
            None,
        )
        .expect("thread")
    };
    let changer = {
        let (r, stop) = (r.clone(), stop.clone());
        threads::start(
            "test config changes",
            move || {
                let mut on = false;
                while !stop.load(Ordering::SeqCst) {
                    on = !on;
                    r.set(w::OFF_ON, json!(on));
                    r.send_config_changed();
                }
            },
            None,
        )
        .expect("thread")
    };
    Event::new().wait_timeout(Duration::from_millis(500));
    stop.store(true, Ordering::SeqCst);
    assert!(waker.wait(Duration::from_secs(10)), "the wakes ended");
    assert!(changer.wait(Duration::from_secs(10)), "the changes ended");
    let calls = lock(&r.world.calls).clone();
    assert!(calls.iter().any(|c| c[0] == json!("disable")));
    assert!(calls.iter().any(|c| c[0] == json!("apply")));
    r.backend.shutdown();
}

/// Race: quit (S9, then S11) while the helper is starting, over the real disabler with a
/// helper that never connects: quit is not held up by the connect wait, the late answer is
/// taken quietly, and nothing starts the helper again.
#[test]
fn quit_while_the_helper_starts_ends_in_time_and_starts_nothing_again() {
    use gremlin_core::screen_saver::disabler::{
        ArrivalFn, DeviceWatch, DisablerSeams, HelperListener, HelperProcess, LaunchError,
    };
    use std::path::Path;

    struct Process;
    impl HelperProcess for Process {
        fn pid(&self) -> Option<u32> {
            Some(1)
        }
        fn running(&self) -> bool {
            true
        }
        fn close(&self) {}
    }
    /// accept() waits for its stop flag (bounded): the helper never connects.
    struct Waiting(Arc<AtomicBool>);
    impl HelperListener for Waiting {
        fn accept(
            &self,
            stop: &AtomicBool,
            _timeout: Duration,
            _expect_pid: Option<u32>,
        ) -> Result<
            Option<Arc<dyn gremlin_core::screen_saver::disabler::HelperConnection>>,
            gremlin_core::wire::PipeError,
        > {
            self.0.store(true, Ordering::SeqCst);
            let tick = Event::new();
            for _ in 0..1000 {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                tick.wait_timeout(Duration::from_millis(10));
            }
            Ok(None)
        }
        fn close(&self) {}
    }
    struct Seams {
        launches: AtomicUsize,
        waiting: Arc<AtomicBool>,
    }
    impl DisablerSeams for Seams {
        fn helper_command(&self, _p: &str, _j: &Path, _k: &Path) -> (String, String) {
            ("helper.exe".into(), String::new())
        }
        fn launch(&self, _f: &str, _p: &str) -> Result<Arc<dyn HelperProcess>, LaunchError> {
            self.launches.fetch_add(1, Ordering::SeqCst);
            Ok(Arc::new(Process))
        }
        fn listen(&self, _a: &str, _k: &[u8]) -> Result<Arc<dyn HelperListener>, String> {
            Ok(Arc::new(Waiting(self.waiting.clone())))
        }
        fn write_key(&self, _p: &Path, _k: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn status(&self, _id: &str) -> Result<String, String> {
            Ok("enabled".into())
        }
        fn watch(&self, _a: ArrivalFn) -> Result<Arc<dyn DeviceWatch>, String> {
            Err("no watch".into())
        }
        fn random_bytes(&self, n: usize) -> Vec<u8> {
            vec![7; n]
        }
    }

    capture_logs();
    let dir = std::env::temp_dir().join(format!("ssm_prog_quit_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let seams = Arc::new(Seams {
        launches: AtomicUsize::new(0),
        waiting: Arc::new(AtomicBool::new(false)),
    });
    // Real time and the real 60 s connect timeout: quit must not wait for it.
    let disabler = DeviceDisabler::new(
        dir.join("devices.json"),
        dir.join("helper.key"),
        seams.clone(),
        Arc::new(gremlin_core::clock::SystemClock),
        gremlin_core::screen_saver::disabler::CONNECT_TIMEOUT_S,
        Arc::new(|_| {}),
    );
    let world = Arc::new(World::default());
    let r = rig_with(Arc::new(disabler.clone()), world);
    r.set(w::ENABLED, json!(true));
    r.set(w::OFF_ON, json!(true));
    r.set(
        w::DEVICES,
        json!([{"key": "Stick|1", "name": "Stick",
                "instance_ids": ["HID\\VID_044F&PID_0402\\7&1"], "rate": 125.0,
                "choice": "automatic", "virtual": false, "last_seen": ""}]),
    );
    r.backend.start(&r.ports);
    let tick = Event::new();
    for _ in 0..500 {
        if seams.waiting.load(Ordering::SeqCst) {
            break;
        }
        tick.wait_timeout(Duration::from_millis(10));
    }
    assert!(
        seams.waiting.load(Ordering::SeqCst),
        "the helper was launched"
    );
    let real = gremlin_core::clock::SystemClock;
    let started = gremlin_core::clock::Clock::monotonic(&real);
    r.backend.shutdown();
    r.backend.stop_helper();
    // The start thread sees the stop within one wait slice and answers.
    for _ in 0..500 {
        if logged("WARN: Screen Saver Mode: the device helper isn't running: The helper was stopped before it connected.") {
            break;
        }
        tick.wait_timeout(Duration::from_millis(10));
    }
    let took = gremlin_core::clock::Clock::monotonic(&real) - started;
    assert!(took < Duration::from_secs(5), "quit took {took:?}");
    assert!(logged(
        "WARN: Screen Saver Mode: the device helper isn't running: The helper was stopped before it connected."
    ));
    assert!(!disabler.helper_running());
    // After quit nothing follows any more: a settings change starts no helper.
    r.send_config_changed();
    assert_eq!(seams.launches.load(Ordering::SeqCst), 1);
}
