// SPDX-License-Identifier: GPL-3.0-only

//! The runtime's tests: the device list replayed against the old program
//! (`test/golden_files/device_init_expected.json`), the start and shutdown order against
//! The old program's `main()` (`runtime_order_expected.json`), the control API's switch, the hot-plug
//! and the races (a scan during a scan, hot-plug at shutdown, a device removed while its
//! notice waits, shutdown while a Run starts). Fakes only; nothing reaches a driver.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::config::{Config, Value as Setting};
use gremlin_core::error::Result as GResult;
use gremlin_core::modules::guid_key;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{Delivery, MainThread, Notice, NoticeHub, Origin, Topic};
use gremlin_core::owners::{ConfigOwner, Doc, FileOwner, ModuleStoreOwner};
use gremlin_core::sync::lock;
use log::Level;
use serde_json::{json, Value};

use super::devices::{
    DeviceDriver, DeviceEnv, DeviceInfo, DeviceList, HotPlug, HotPlugSink, VJoySetup,
};
use super::main_jobs::MainJobs;
use super::{Options, Part, Parts, Runtime, Step};
use crate::server::{ControlSwitch, OpenPipe, PipeOpener, SWITCH_KEY};

/// Real time (the hot-plug timer and the threads run on it).
fn now() -> Duration {
    SystemClock.monotonic()
}

/// A bounded real-time wait.
fn pause(time: Duration) {
    gremlin_core::sync::Event::new().wait_timeout(time);
}

fn golden(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    serde_json::from_str(&text).unwrap()
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-runtime-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ---- Fakes ------------------------------------------------------------------------------

/// The scan's devices as the old program's `FakeSummary`.
fn summary(spec: &Value) -> (DeviceInfo, bool) {
    let n = |key: &str, default: u64| spec.get(key).and_then(Value::as_u64).unwrap_or(default);
    let axes: Vec<u32> = spec
        .get("axes")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|v| v.as_u64().unwrap() as u32).collect())
        .unwrap_or_else(|| vec![1, 2, 3]);
    let guid = spec["guid"].as_str().unwrap().to_uppercase();
    let info = DeviceInfo {
        guid,
        name: spec["name"].as_str().unwrap().to_owned(),
        vendor_id: n("vendor", 0x7E57) as u32,
        product_id: n("product", 1) as u32,
        axis_lookup: DeviceInfo::lookup_of_listed(&axes),
        axes,
        button_count: n("buttons", 8) as u32,
        hat_count: n("hats", 1) as u32,
        vjoy_id: -1,
    };
    let own = spec
        .get("own_pad")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    (info, own)
}

#[derive(Default)]
struct World {
    devices: Vec<(DeviceInfo, bool)>,
    vjoy: BTreeMap<u32, (u32, u32, u32, bool)>,
    record: Record,
    store: Option<BTreeMap<String, String>>,
}

#[derive(Default, Clone)]
struct Record {
    log: Vec<Value>,
    trace: Vec<String>,
    vjoy_resets: u64,
    saved_twins: Vec<BTreeMap<String, String>>,
    forgot_devices: Vec<String>,
    forgot_labels: Vec<String>,
    followed: Vec<Vec<String>>,
    synced: Vec<Vec<String>>,
}

struct Fake {
    world: Mutex<World>,
    files: BTreeMap<String, String>,
    module_files: Vec<(String, String)>,
    profile_names: BTreeMap<String, String>,
    candidates: (Vec<String>, Vec<String>),
    /// Blocks `devices()` while set (the race tests).
    gate: Mutex<Option<Arc<gremlin_core::sync::Event>>>,
    scans: AtomicUsize,
}

impl Fake {
    fn new(case: &Value) -> Arc<Self> {
        let files = case["files"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect();
        let module_files = case["module_files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_str().unwrap().to_owned(),
                    p[1].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        let profile_names = case
            .get("profile_names")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                    .collect()
            })
            .unwrap_or_default();
        let list = |key: &str| -> Vec<String> {
            case.get("forget_candidates")
                .and_then(|c| c.get(key))
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
                .unwrap_or_default()
        };
        let store = case
            .get("stored_twins")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                    .collect()
            });
        Arc::new(Self {
            world: Mutex::new(World {
                store,
                ..World::default()
            }),
            files,
            module_files,
            profile_names,
            candidates: (list("devices"), list("labels")),
            gate: Mutex::new(None),
            scans: AtomicUsize::new(0),
        })
    }

    fn set_scan(&self, step: &Value) {
        let mut world = lock(&self.world);
        world.devices = step["scan"]
            .as_array()
            .unwrap()
            .iter()
            .map(summary)
            .collect();
        world.vjoy = step["vjoy"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                let g = |i: usize| v[i].as_u64().unwrap() as u32;
                (
                    k.parse().unwrap(),
                    (g(0), g(1), g(2), v[3].as_bool().unwrap()),
                )
            })
            .collect();
    }

    fn take_record(&self) -> Record {
        std::mem::take(&mut lock(&self.world).record)
    }
}

impl DeviceDriver for Fake {
    fn devices(&self) -> Vec<DeviceInfo> {
        self.scans.fetch_add(1, Ordering::SeqCst);
        let gate = lock(&self.gate).clone();
        if let Some(gate) = gate {
            gate.wait_timeout(Duration::from_secs(5));
        }
        lock(&self.world)
            .devices
            .iter()
            .map(|(d, _)| d.clone())
            .collect()
    }
}

impl VJoySetup for Fake {
    fn ids(&self) -> Vec<u32> {
        lock(&self.world).vjoy.keys().copied().collect()
    }
    fn layout(&self, vjoy_id: u32) -> (u32, u32, u32) {
        let (a, b, c, _) = lock(&self.world).vjoy[&vjoy_id];
        (a, b, c)
    }
    fn hats_continuous(&self, vjoy_id: u32) -> bool {
        lock(&self.world).vjoy[&vjoy_id].3
    }
    fn reset_vjoy(&self) {
        lock(&self.world).record.vjoy_resets += 1;
    }
}

impl DeviceEnv for Fake {
    fn is_own_pad(&self, device: &DeviceInfo) -> bool {
        lock(&self.world)
            .devices
            .iter()
            .any(|(d, own)| *own && d.guid == device.guid)
    }
    fn saved_twins(&self) -> BTreeMap<String, String> {
        lock(&self.world).store.clone().unwrap_or_default()
    }
    fn save_twins(&self, twins: &BTreeMap<String, String>) {
        let mut world = lock(&self.world);
        world.store = Some(twins.clone());
        world.record.saved_twins.push(twins.clone());
    }
    fn file_bound_guid(&self, name: &str) -> String {
        guid_key(self.files.get(name).map_or("", String::as_str))
    }
    fn has_module_file(&self, name: &str, guid: &str) -> bool {
        let key = guid.to_uppercase();
        if !name.is_empty() {
            return self
                .module_files
                .iter()
                .any(|(n, g)| n == name && (key.is_empty() || *g == key));
        }
        self.module_files.iter().any(|(_, g)| *g == key)
    }
    fn profile_names(&self) -> BTreeMap<String, String> {
        self.profile_names.clone()
    }
    fn forget_aliases(&self, device_gone: &dyn Fn(&str) -> bool) {
        let gone: Vec<String> = self
            .candidates
            .0
            .iter()
            .filter(|d| device_gone(d))
            .cloned()
            .collect();
        lock(&self.world).record.forgot_devices.extend(gone);
    }
    fn forget_hidhide(&self, label_gone: &dyn Fn(&str) -> bool) {
        let gone: Vec<String> = self
            .candidates
            .1
            .iter()
            .filter(|l| label_gone(l))
            .cloned()
            .collect();
        lock(&self.world).record.forgot_labels.extend(gone);
    }
    fn follow_layouts(&self, devices: &[DeviceInfo]) {
        let ids = devices.iter().map(|d| d.guid.clone()).collect();
        lock(&self.world).record.followed.push(ids);
    }
    fn sync_dir_name(&self, name: &str, guid: &str) {
        lock(&self.world)
            .record
            .synced
            .push(vec![name.to_owned(), guid.to_owned()]);
    }
    fn trace_event(&self, text: &str) {
        lock(&self.world).record.trace.push(text.to_owned());
    }
    fn log(&self, level: Level, text: &str) {
        lock(&self.world)
            .record
            .log
            .push(json!([level.as_str(), text]));
    }
}

/// A main thread that is always the caller (the generator ran on the old program's main thread).
struct HereMain;

impl MainThread for HereMain {
    fn is_main(&self) -> bool {
        true
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

/// A hub that records what was sent.
#[derive(Default)]
struct SentNotices(Mutex<Vec<Notice>>);

impl NoticeHub for SentNotices {
    fn subscribe(
        &self,
        _topic: Topic,
        _delivery: Delivery,
        _handler: gremlin_core::notices::Handler,
    ) -> gremlin_core::notices::SubscriptionId {
        gremlin_core::notices::SubscriptionId(0)
    }
    fn unsubscribe(&self, _id: gremlin_core::notices::SubscriptionId) {}
    fn send(&self, notice: Notice, _origin: Origin) {
        lock(&self.0).push(notice);
    }
}

fn list_over(
    fake: &Arc<Fake>,
    notices: Arc<dyn NoticeHub>,
    main: Arc<dyn MainThread>,
) -> Arc<DeviceList> {
    DeviceList::new(
        Arc::clone(fake) as Arc<dyn DeviceDriver>,
        Arc::clone(fake) as Arc<dyn VJoySetup>,
        Arc::clone(fake) as Arc<dyn DeviceEnv>,
        notices,
        main,
    )
}

fn describe(d: &DeviceInfo) -> Value {
    json!([d.guid, d.name, d.vjoy_id, d.is_virtual()])
}

// ---- The device list against the old program -------------------------------------------------

#[test]
fn the_device_scan_matches_python_step_by_step() {
    let expected = golden("device_init_expected.json");
    for (name, case) in expected.as_object().unwrap() {
        let fake = Fake::new(&case["case"]);
        let sent = Arc::new(SentNotices::default());
        let list = list_over(&fake, sent.clone(), Arc::new(HereMain));
        for (index, want) in case["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {index}");
            let step = &case["case"]["steps"][index];
            if step.get("announce").is_some() {
                list.announce_vjoy_problems();
            } else {
                fake.set_scan(step);
                list.initialize().unwrap();
            }
            let record = fake.take_record();
            let errors: Vec<Value> = std::mem::take(&mut *lock(&sent.0))
                .into_iter()
                .map(|n| match n {
                    Notice::ShowError { message, details } => json!([message, details]),
                    other => panic!("{other:?}"),
                })
                .collect();
            let got = json!({
                "step": want["step"],
                "joystick_devices": list.joystick_devices().iter().map(describe).collect::<Vec<_>>(),
                "vjoy_devices": list.vjoy_devices().iter().map(describe).collect::<Vec<_>>(),
                "physical_devices": list.physical_devices().iter().map(describe).collect::<Vec<_>>(),
                "information": list.information_devices().iter().map(|(d, note)| {
                    let mut row = describe(d);
                    row.as_array_mut().unwrap().push(json!(note));
                    row
                }).collect::<Vec<_>>(),
                "layout_changed": list.layout_changed().into_iter().collect::<Vec<_>>(),
                "problems": list.vjoy_problems().iter().map(|(i, t)| json!([i, t])).collect::<Vec<_>>(),
                "stored_twins": list.stored_twins(),
                "log": record.log,
                "trace": record.trace,
                "errors": errors,
                "vjoy_resets": record.vjoy_resets,
                "saved_twins": record.saved_twins,
                "forgot_devices": record.forgot_devices,
                "forgot_labels": record.forgot_labels,
                "followed": record.followed,
                "synced": record.synced,
            });
            for (key, value) in want.as_object().unwrap() {
                assert_eq!(&got[key], value, "{at}: {key}");
            }
        }
    }
}

#[test]
fn a_scan_still_running_is_waited_for_and_then_reported() {
    let case = &golden("device_init_expected.json")["start_one_stick_and_vjoy"]["case"];
    let fake = Fake::new(case);
    fake.set_scan(&case["steps"][0]);
    let gate = Arc::new(gremlin_core::sync::Event::new());
    *lock(&fake.gate) = Some(Arc::clone(&gate));
    let list = list_over(&fake, Arc::new(SentNotices::default()), Arc::new(HereMain))
        .with_scan_wait(Duration::from_millis(100));
    let first = {
        let list = Arc::clone(&list);
        std::thread::spawn(move || list.initialize())
    };
    // The first scan is inside the driver.
    let began = now();
    while fake.scans.load(Ordering::SeqCst) == 0
        && now().saturating_sub(began) < Duration::from_secs(5)
    {
        std::thread::yield_now();
    }
    let second = list.initialize();
    let error = second.unwrap_err().to_string();
    assert_eq!(error, "The device scan is still busy after 0 s.");
    // D-14-ERRORS-LOG-WHEN-MADE: the error's own constructor writes the one ERROR line; the
    // environment's log (the old hand-written copy) gets none. Fails on the old code, which
    // wrote the line through `env.log` as well.
    let log = fake.take_record().log;
    assert!(
        !log.iter().any(|l| l.to_string().contains("still busy")),
        "{log:?}"
    );
    gate.set();
    first.join().unwrap().unwrap();
    // Released: a later scan runs.
    *lock(&fake.gate) = None;
    list.initialize().unwrap();
    assert_eq!(fake.scans.load(Ordering::SeqCst), 2);
}

#[test]
fn a_hot_plug_scan_during_the_start_up_scan_waits_for_it() {
    let case = &golden("device_init_expected.json")["start_one_stick_and_vjoy"]["case"];
    let fake = Fake::new(case);
    fake.set_scan(&case["steps"][0]);
    let gate = Arc::new(gremlin_core::sync::Event::new());
    *lock(&fake.gate) = Some(Arc::clone(&gate));
    let list = list_over(&fake, Arc::new(SentNotices::default()), Arc::new(HereMain));
    let start_up = {
        let list = Arc::clone(&list);
        std::thread::spawn(move || list.initialize())
    };
    let began = now();
    while fake.scans.load(Ordering::SeqCst) == 0
        && now().saturating_sub(began) < Duration::from_secs(5)
    {
        std::thread::yield_now();
    }
    let sink = Arc::new(CountingSink::default());
    let hot_plug = HotPlug::with_delay(Arc::clone(&list), sink.clone(), Duration::ZERO);
    // The update's "before" read happens when its thread runs, not when it is spawned: under
    // load the thread can start after the gate opens and then read the finished list. So the
    // test waits until the thread has started (its first act is that read), then gives it a
    // long moment to reach the scan's wait.
    let update_started = Arc::new(AtomicBool::new(false));
    let update = {
        let hot_plug = Arc::clone(&hot_plug);
        let update_started = Arc::clone(&update_started);
        std::thread::spawn(move || {
            update_started.store(true, Ordering::SeqCst);
            hot_plug.run_update();
        })
    };
    let began = now();
    while !update_started.load(Ordering::SeqCst)
        && now().saturating_sub(began) < Duration::from_secs(5)
    {
        std::thread::yield_now();
    }
    assert!(
        update_started.load(Ordering::SeqCst),
        "the update thread started"
    );
    pause(Duration::from_millis(300));
    assert_eq!(
        fake.scans.load(Ordering::SeqCst),
        1,
        "the update waits for the scan"
    );
    gate.set();
    start_up.join().unwrap().unwrap();
    update.join().unwrap();
    assert_eq!(fake.scans.load(Ordering::SeqCst), 2);
    // Its "before" was read while the first scan ran (empty): both devices are new.
    assert_eq!(sink.changes.load(Ordering::SeqCst), 1);
}

#[derive(Default)]
struct CountingSink {
    let_go: Mutex<Vec<String>>,
    back: Mutex<Vec<String>>,
    reads: AtomicUsize,
    changes: AtomicUsize,
}

impl HotPlugSink for CountingSink {
    fn let_go(&self, guid: &str) {
        lock(&self.let_go).push(guid.to_owned());
    }
    fn reconnected(&self, guid: &str) {
        lock(&self.back).push(guid.to_owned());
    }
    fn devices_read(&self) {
        self.reads.fetch_add(1, Ordering::SeqCst);
    }
    fn changed_by(&self, _what: &str) {}
    fn device_change(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn an_update_lets_go_of_gone_and_relaid_sticks_and_tells_only_a_change() {
    let case = &golden("device_init_expected.json")["own_pad_and_layout_change"]["case"];
    let fake = Fake::new(case);
    let list = list_over(&fake, Arc::new(SentNotices::default()), Arc::new(HereMain));
    let sink = Arc::new(CountingSink::default());
    let hot_plug = HotPlug::with_delay(Arc::clone(&list), sink.clone(), Duration::ZERO);
    fake.set_scan(&case["steps"][0]);
    hot_plug.run_update();
    let pad = "00000009-0000-0000-0000-000000000009".to_owned();
    assert_eq!(*lock(&sink.back), vec![pad.clone()]);
    assert_eq!(sink.changes.load(Ordering::SeqCst), 1);
    // The same id with another layout: an unplug and a plug-in (02 S143).
    fake.set_scan(&case["steps"][1]);
    fake.take_record();
    hot_plug.run_update();
    assert_eq!(*lock(&sink.let_go), vec![pad.clone()]);
    assert_eq!(*lock(&sink.back), vec![pad.clone(), pad.clone()]);
    assert_eq!(sink.changes.load(Ordering::SeqCst), 2);
    assert_eq!(
        fake.take_record().trace.last().unwrap(),
        "Devices re-read: 1 connected, 0 new, 0 gone, 1 changed layout"
    );
    // Only the own pad left: no change to the list, nothing told.
    fake.set_scan(&case["steps"][2]);
    hot_plug.run_update();
    assert_eq!(sink.changes.load(Ordering::SeqCst), 2);
    assert_eq!(sink.reads.load(Ordering::SeqCst), 3);
}

#[test]
fn hot_plug_events_in_a_burst_make_one_update_and_none_after_terminate() {
    let case = &golden("device_init_expected.json")["start_one_stick_and_vjoy"]["case"];
    let fake = Fake::new(case);
    fake.set_scan(&case["steps"][0]);
    let list = list_over(&fake, Arc::new(SentNotices::default()), Arc::new(HereMain));
    let sink = Arc::new(CountingSink::default());
    let hot_plug = HotPlug::with_delay(Arc::clone(&list), sink.clone(), Duration::from_millis(300));
    let stick = summary(&case["steps"][0]["scan"][0]).0;
    for _ in 0..3 {
        hot_plug.device_event(&stick, true);
    }
    let began = now();
    while sink.reads.load(Ordering::SeqCst) == 0
        && now().saturating_sub(began) < Duration::from_secs(5)
    {
        pause(Duration::from_millis(10));
    }
    pause(Duration::from_millis(400));
    assert_eq!(
        sink.reads.load(Ordering::SeqCst),
        1,
        "one update for the burst"
    );
    assert_eq!(
        fake.take_record().trace[..3],
        ["Stick plugged in", "Stick plugged in", "Stick plugged in"]
    );
    // Shutdown (S3): a pending update is dropped and later events are ignored.
    hot_plug.device_event(&stick, false);
    hot_plug.terminate();
    hot_plug.device_event(&stick, true);
    pause(Duration::from_millis(450));
    assert_eq!(sink.reads.load(Ordering::SeqCst), 1);
    hot_plug.run_update();
    assert_eq!(
        sink.reads.load(Ordering::SeqCst),
        1,
        "terminated: no update"
    );
}

/// A sink whose `device_change` holds the update until `gate` opens (at most 5 s).
#[derive(Default)]
struct HeldSink {
    entered: gremlin_core::sync::Event,
    gate: gremlin_core::sync::Event,
}

impl HotPlugSink for HeldSink {
    fn let_go(&self, _guid: &str) {}
    fn reconnected(&self, _guid: &str) {}
    fn devices_read(&self) {}
    fn changed_by(&self, _what: &str) {}
    fn device_change(&self) {
        self.entered.set();
        self.gate.wait_timeout(Duration::from_secs(5));
    }
}

/// `wait_listed` (what `test.plug` waits for, 13 S47) holds while an update with no driver
/// event outstanding (a `devices.rescan`) is half done: the list has the stick, but the
/// update's listeners are still being told. It ends once that update has finished; a wait
/// that runs out is logged; `terminate` ends a wait at once. Fails on the old code, which saw
/// every event followed and the stick listed and answered mid-update, and whose `terminate`
/// left a wait to run out its whole limit.
#[test]
fn a_list_wait_holds_while_an_update_is_half_done_and_ends_at_terminate() {
    let case = &golden("device_init_expected.json")["start_one_stick_and_vjoy"]["case"];
    let fake = Fake::new(case);
    fake.set_scan(&case["steps"][0]);
    let list = list_over(&fake, Arc::new(SentNotices::default()), Arc::new(HereMain));
    let sink = Arc::new(HeldSink::default());
    let hot_plug = HotPlug::with_delay(Arc::clone(&list), sink.clone(), Duration::ZERO);
    let stick = summary(&case["steps"][0]["scan"][0]).0;
    let update = {
        let hot_plug = Arc::clone(&hot_plug);
        std::thread::spawn(move || hot_plug.run_update())
    };
    assert!(
        sink.entered.wait_timeout(Duration::from_secs(5)),
        "the update tells its listeners"
    );
    fake.take_record();
    assert!(
        !hot_plug.wait_listed(&stick.guid, true, Duration::from_millis(100)),
        "the stick is listed, but the update is still telling its listeners"
    );
    let log = fake.take_record().log;
    assert!(
        log.iter().any(|l| l
            .to_string()
            .contains("Device list wait ran out after 100 ms")),
        "{log:?}"
    );
    sink.gate.set();
    assert!(hot_plug.wait_listed(&stick.guid, true, Duration::from_secs(5)));
    update.join().unwrap();
    // A wait that can't be met (the stick stays) ends at terminate, not after its 5 s.
    let waiter = {
        let hot_plug = Arc::clone(&hot_plug);
        let guid = stick.guid.clone();
        std::thread::spawn(move || {
            let began = now();
            let met = hot_plug.wait_listed(&guid, false, Duration::from_secs(5));
            (met, now().saturating_sub(began))
        })
    };
    pause(Duration::from_millis(100));
    hot_plug.terminate();
    let (met, took) = waiter.join().unwrap();
    assert!(!met, "the stick is still listed");
    assert!(took < Duration::from_secs(3), "{took:?}");
}

#[test]
fn a_failed_update_is_logged_and_shown_with_pythons_quoted_text() {
    let case = &golden("device_init_expected.json")["start_one_stick_and_vjoy"]["case"];
    let fake = Fake::new(case);
    fake.set_scan(&case["steps"][0]);
    let gate = Arc::new(gremlin_core::sync::Event::new());
    *lock(&fake.gate) = Some(Arc::clone(&gate));
    let sent = Arc::new(SentNotices::default());
    let list = list_over(&fake, sent.clone(), Arc::new(HereMain)).with_scan_wait(Duration::ZERO);
    let busy = {
        let list = Arc::clone(&list);
        std::thread::spawn(move || list.initialize())
    };
    let began = now();
    while fake.scans.load(Ordering::SeqCst) == 0
        && now().saturating_sub(began) < Duration::from_secs(5)
    {
        std::thread::yield_now();
    }
    let sink = Arc::new(CountingSink::default());
    HotPlug::with_delay(Arc::clone(&list), sink.clone(), Duration::ZERO).run_update();
    gate.set();
    busy.join().unwrap().unwrap();
    let text = "'The device scan is still busy after 0 s.'";
    assert_eq!(
        *lock(&sent.0),
        vec![Notice::ShowError {
            message: "The program couldn't update the device list.".into(),
            details: text.into(),
        }]
    );
    let log = fake.take_record().log;
    assert!(log.contains(&json!(["ERROR", format!("Device update failed: {text}")])));
    assert_eq!(sink.reads.load(Ordering::SeqCst), 0);
}

#[test]
fn a_device_removed_while_its_notice_waits_still_gets_each_notice_in_order() {
    let case = &golden("device_init_expected.json")["vjoy_problems"]["case"];
    let fake = Fake::new(case);
    let main = Arc::new(MainJobs::default());
    let hub = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let shown = Arc::new(Mutex::new(Vec::new()));
    let s = Arc::clone(&shown);
    hub.subscribe(
        Topic::ShowError,
        Delivery::Auto,
        Arc::new(move |n| lock(&s).push(n.clone())),
    );
    let list = list_over(&fake, hub.clone(), Arc::clone(&main) as Arc<dyn MainThread>);
    list.announce_vjoy_problems();
    // Two scans on a hot-plug thread: the problems change in between, so two notices wait
    // for the main thread; the second scan removes the devices the first one named.
    let (l, f) = (Arc::clone(&list), Arc::clone(&fake));
    let steps = case["steps"].clone();
    std::thread::spawn(move || {
        f.set_scan(&steps[0]);
        l.initialize().unwrap();
        f.set_scan(&steps[4]);
        l.initialize().unwrap();
    })
    .join()
    .unwrap();
    assert!(
        lock(&shown).is_empty(),
        "queued, not run on the scanning thread"
    );
    main.run_pending();
    let got = lock(&shown).clone();
    assert_eq!(got.len(), 2);
    let messages: Vec<String> = got
        .iter()
        .map(|n| match n {
            Notice::ShowError { message, .. } => message.clone(),
            _ => String::new(),
        })
        .collect();
    assert_eq!(
        messages,
        vec![
            "Gremlin-Platforms is running without vJoy 1, vJoy 2, vJoy 3, vJoy 4, vJoy 5, vJoy 6."
                .to_owned(),
            "Gremlin-Platforms is running without vJoy 1.".to_owned(),
        ]
    );
    assert_eq!(list.vjoy_devices(), vec![]);
}

// ---- The start and shutdown order against the old program --------------------------------------

struct Recording {
    step: Step,
    seen: Arc<Mutex<Vec<String>>>,
    fail: bool,
}

impl Part for Recording {
    fn start(&self) -> Result<(), String> {
        lock(&self.seen).push(format!("start {:?}", self.step));
        Ok(())
    }
    fn stop(&self, limit: Duration) -> Result<(), String> {
        lock(&self.seen).push(format!("stop {:?}", self.step));
        if self.step == Step::RunStop {
            assert_eq!(limit, super::QUIT_STOP_LIMIT);
        }
        if self.fail {
            if self.step == Step::ScreenSaverMode {
                panic!("a panicking step");
            }
            return Err(format!("{:?} failed", self.step));
        }
        Ok(())
    }
}

fn python_step(name: &str) -> Option<String> {
    let step = match name {
        "OSC discovery start" => "start OscDiscovery",
        "OSC always-listen open" => "start OscAlwaysListen",
        "Screen Saver Mode start" => "start ScreenSaverMode",
        // `attach_ui` then `start`: one start in the runtime.
        "control API attach" => return None,
        "control API start" => "start ControlApi",
        "event listener terminate" => "stop EventListener",
        "Run stop (5 s)" => "stop RunStop",
        "process monitor stop" => "stop ProcessMonitor",
        "OSC always-listen close" => "stop OscAlwaysListen",
        "OSC discovery" => "stop OscDiscovery",
        "text to speech close" => "stop TextToSpeech",
        "Screen Saver Mode" => "stop ScreenSaverMode",
        "control API stop" => "stop ControlApi",
        "device helper stop" => "stop DeviceHelper",
        "vJoy and Xbox released" => "stop Drivers",
        "notice hub close" => "stop NoticeHub",
        // The shell's steps (group A) and main's.
        _ => return None,
    };
    Some(step.to_owned())
}

#[test]
fn start_and_shutdown_follow_pythons_order_and_a_failing_step_does_not_stop_the_rest() {
    let expected = golden("runtime_order_expected.json");
    for (case, failing) in [("normal", false), ("failing", true)] {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let fails: BTreeSet<Step> = if failing {
            [
                Step::EventListener,
                Step::OscDiscovery,
                Step::ScreenSaverMode,
                Step::Drivers,
            ]
            .into()
        } else {
            BTreeSet::new()
        };
        let mut parts = Parts::default();
        for step in Step::SHUTDOWN {
            parts.insert(
                step,
                Arc::new(Recording {
                    step,
                    seen: Arc::clone(&seen),
                    fail: fails.contains(&step),
                }),
            );
        }
        let runtime = Runtime::from_parts(parts);
        let errors = runtime.steps();
        runtime.after_window();
        runtime.shutdown(Duration::from_secs(1));
        let want: Vec<String> = expected[case]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| python_step(s.as_str().unwrap()))
            .collect();
        assert_eq!(*lock(&seen), want, "{case}");
        let want_errors: Vec<String> = expected[case]["log"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap().to_owned())
            .filter(|l| l.starts_with("ERROR: Shutdown"))
            .collect();
        let got_errors: Vec<String> = lock(&errors)
            .iter()
            .filter(|l| l.starts_with("ERROR"))
            .cloned()
            .collect();
        assert_eq!(got_errors, want_errors, "{case}");
    }
}

#[test]
fn only_the_parts_that_were_built_are_stopped() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut parts = Parts::default();
    for step in [Step::ControlApi, Step::EventListener] {
        parts.insert(
            step,
            Arc::new(Recording {
                step,
                seen: Arc::clone(&seen),
                fail: false,
            }),
        );
    }
    let runtime = Runtime::from_parts(parts);
    runtime.after_window();
    runtime.shutdown(Duration::from_secs(1));
    assert_eq!(
        *lock(&seen),
        vec!["start ControlApi", "stop EventListener", "stop ControlApi"]
    );
}

// ---- The control API's switch (`control_api.start` / `apply` / `stop`) -------------------

struct FakePipe(Arc<AtomicUsize>);

impl OpenPipe for FakePipe {
    fn close(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn config_in(dir: &Path) -> Arc<Config> {
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    ));
    let (s, g, n) = SWITCH_KEY;
    config
        .register(
            s,
            g,
            n,
            gremlin_core::config::PropertyType::Bool,
            Setting::Bool(false),
            "",
            serde_json::Map::new(),
            false,
        )
        .unwrap();
    config
}

#[test]
fn the_pipe_follows_the_switch_and_closes_at_quit() {
    let dir = temp_dir("switch");
    let config = config_in(&dir);
    let main = Arc::new(MainJobs::default());
    let hub = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let (opened, closed) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (o, c) = (Arc::clone(&opened), Arc::clone(&closed));
    let open: PipeOpener = Box::new(move || {
        o.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakePipe(Arc::clone(&c))) as Box<dyn OpenPipe>)
    });
    // A file left by a program that ended badly goes while the switch is off.
    let endpoint = crate::server::endpoint_path(&dir);
    std::fs::create_dir_all(endpoint.parent().unwrap()).unwrap();
    std::fs::write(&endpoint, "{}").unwrap();
    let switch = ControlSwitch::with_opener(
        open,
        config.clone() as Arc<dyn ConfigOwner>,
        hub.clone(),
        &dir,
        false,
    );
    switch.start();
    assert!(!switch.running());
    assert!(!endpoint.exists());
    let (s, g, n) = SWITCH_KEY;
    config.set(s, g, n, Setting::Bool(true)).unwrap();
    hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    assert!(switch.running());
    // Again: already open.
    hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    assert_eq!(opened.load(Ordering::SeqCst), 1);
    config.set(s, g, n, Setting::Bool(false)).unwrap();
    hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    assert!(!switch.running());
    assert_eq!(closed.load(Ordering::SeqCst), 1);
    config.set(s, g, n, Setting::Bool(true)).unwrap();
    hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    switch.stop();
    assert!(!switch.running());
    assert_eq!(closed.load(Ordering::SeqCst), 2);
    // Stopped: no longer follows the switch.
    hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    assert_eq!(opened.load(Ordering::SeqCst), 2);
    assert_eq!(hub.subscriber_count(Topic::ConfigChanged), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_mode_counts_as_on_and_a_failed_open_is_tried_at_the_next_change() {
    let dir = temp_dir("switch-test");
    let config = config_in(&dir);
    let hub = Arc::new(SentNotices::default());
    let tries = Arc::new(AtomicUsize::new(0));
    let t = Arc::clone(&tries);
    let open: PipeOpener = Box::new(move || {
        if t.fetch_add(1, Ordering::SeqCst) == 0 {
            Err("no pipe".to_owned())
        } else {
            Ok(Box::new(FakePipe(Arc::default())) as Box<dyn OpenPipe>)
        }
    });
    let switch = ControlSwitch::with_opener(open, config as Arc<dyn ConfigOwner>, hub, &dir, true);
    assert!(switch.allowed());
    switch.start();
    assert!(!switch.running());
    switch.apply();
    assert!(switch.running());
    switch.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- The program's own Xbox pads over the settings ------------------------------------

#[test]
fn own_pads_are_read_from_and_saved_to_the_settings() {
    let dir = temp_dir("own-pads");
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    ));
    let (s, g, n) = super::device_env::OWN_PADS_SETTING;
    config
        .register(
            s,
            g,
            n,
            gremlin_core::config::PropertyType::List,
            Setting::Json(json!([])),
            "",
            serde_json::Map::new(),
            false,
        )
        .unwrap();
    config
        .set(
            s,
            g,
            n,
            Setting::Json(json!(["0000000a-0000-0000-0000-00000000000a"])),
        )
        .unwrap();
    let case = &golden("device_init_expected.json")["own_pad_and_layout_change"]["case"];
    let fake = Fake::new(case);
    fake.set_scan(&case["steps"][0]);
    let clock = Arc::new(VirtualClock::starting_now());
    let pads = super::device_env::own_pads(
        config.clone() as Arc<dyn ConfigOwner>,
        clock.clone() as Arc<dyn Clock>,
        fake.clone() as Arc<dyn DeviceDriver>,
    );
    // Known from the settings (any case).
    assert!(pads.note_device(0x045E, 0x028E, "{0000000A-0000-0000-0000-00000000000A}"));
    // A pad plugged in now: the one that appears is remembered and saved.
    pads.before_plug();
    assert!(pads.note_device(0x045E, 0x028E, "11111111-0000-0000-0000-000000000000"));
    assert_eq!(
        config.value(s, g, n).unwrap(),
        Setting::Json(json!([
            "0000000A-0000-0000-0000-00000000000A",
            "11111111-0000-0000-0000-000000000000"
        ]))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- Test mode builds through the runtime (D-RUST-J-TESTMODE) --------------------------

struct NoFiles;

impl FileOwner for NoFiles {
    fn owner_name(&self) -> &'static str {
        "test"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for NoFiles {
    fn read_path(&self, _path: &Path) -> Doc {
        Doc::new()
    }
    fn update_path(
        &self,
        _path: &Path,
        _change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> GResult<bool> {
        Ok(false)
    }

    fn delete_path(&self, _path: &Path, _who: &str) -> GResult<()> {
        Ok(())
    }

    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }

    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> GResult<std::path::PathBuf> {
        Ok(std::path::PathBuf::new())
    }

    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

/// Test mode's runtime as the program builds it (`Runtime::build_test_mode`).
fn test_runtime(dir: &Path) -> Runtime {
    let main = Arc::new(MainJobs::default());
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    Runtime::build_test_mode(
        super::TestInputs {
            clock,
            config,
            notices,
            main,
        },
        &Options {
            user_folder: dir.to_path_buf(),
            folders: None,
            version: "test".to_owned(),
        },
    )
    .unwrap()
}

#[test]
fn test_mode_builds_lists_the_fake_devices_and_matches_its_vjoy() {
    let dir = temp_dir("build");
    let runtime = test_runtime(&dir);
    assert_eq!(runtime.device_error(), None);
    let devices = runtime.devices().unwrap();
    let names: Vec<(String, i32)> = devices
        .joystick_devices()
        .into_iter()
        .map(|d| (d.name, d.vjoy_id))
        .collect();
    assert_eq!(
        names,
        vec![("Test Stick".to_owned(), -1), ("vJoy Device".to_owned(), 1)]
    );
    assert!(devices.vjoy_problems().is_empty());
    runtime.after_window();
    // Test mode: the control API is on (13 S32), its endpoint written.
    assert!(crate::server::endpoint_path(&dir).is_file());
    runtime.shutdown(Duration::from_secs(2));
    assert!(!crate::server::endpoint_path(&dir).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// HOOK-E: the keyboard hook starts once where `Step::EventListener` is built (not at the
/// engine's build) and stops with that step at quit; over a `FakeHooks`, never a real hook.
#[test]
fn the_event_listener_step_starts_the_keyboard_hook_once_and_quit_stops_it() {
    let dir = temp_dir("hook-step");
    let main = Arc::new(MainJobs::default());
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let fake = crate::hook_host::FakeHooks::default();
    let engine =
        crate::test_mode::Engine::with_hook_port(&dir, Box::new(fake.clone()), false).unwrap();
    assert!(fake.calls().is_empty(), "the engine's build starts no hook");
    let runtime = Runtime::build_over(
        engine,
        clock,
        config as Arc<dyn ConfigOwner>,
        Arc::new(Hub::new(main as Arc<dyn MainThread>)),
        Arc::new(NoFiles),
        &Options {
            user_folder: dir.clone(),
            folders: None,
            version: "test".to_owned(),
        },
    )
    .unwrap();
    assert_eq!(fake.calls(), ["start_keys"], "started once at the step");
    runtime.shutdown(Duration::from_secs(2));
    assert_eq!(fake.calls(), ["start_keys", "stop_keys"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn normal_modes_path_over_the_fakes_has_no_test_calls_and_control_follows_options() {
    let dir = temp_dir("normal-path");
    let main = Arc::new(MainJobs::default());
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let runtime = Runtime::build_with(
        super::TestInputs {
            clock,
            config,
            notices,
            main,
        },
        super::drivers::Drivers::fakes_as_normal(&crate::test_mode::VJOY_IDS),
        &Options {
            user_folder: dir.clone(),
            folders: None,
            version: "test".to_owned(),
        },
    )
    .unwrap();
    // The same device scan as test mode, through the drivers it was given.
    assert_eq!(runtime.device_error(), None);
    let names: Vec<String> = runtime
        .devices()
        .unwrap()
        .joystick_devices()
        .into_iter()
        .map(|d| d.name)
        .collect();
    assert_eq!(
        names,
        vec!["Test Stick".to_owned(), "vJoy Device".to_owned()]
    );
    let api = runtime.control_api().unwrap();
    let calls = api.calls_list().to_string();
    assert!(calls.contains("\"run.start\""), "{calls}");
    assert!(
        !calls.contains("\"test."),
        "normal mode has no test calls: {calls}"
    );
    // 13 S55: loopback OSC is a test call too, refused outside test mode.
    let loop_on = api.dispatch("test.osc_loopback", Some(&serde_json::json!({"on": true})));
    assert_eq!(
        loop_on["code"],
        serde_json::json!("unknown_call"),
        "{loop_on}"
    );
    runtime.after_window();
    // Options' "Allow control from other programs" is off by default: no pipe.
    assert!(!crate::server::endpoint_path(&dir).exists());
    runtime.shutdown(Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shutdown_while_a_run_is_starting_ends_within_its_limits() {
    let dir = temp_dir("run-race");
    let runtime = test_runtime(&dir);
    let profile = dir.join("p.xml");
    std::fs::write(
        &profile,
        r#"<profile version="14"><modes><mode name="Default"/></modes><inputs/><library/><settings/></profile>"#,
    )
    .unwrap();
    let engine = Arc::clone(runtime.engine().unwrap());
    let api = crate::test_mode::control_api(&engine, "test");
    let call = |name: &str, args: Value| api.handle_request(&json!({"call": name, "args": args}));
    let _ = call("profile.load", json!({"path": profile.to_string_lossy()}));
    let starter = {
        let api = Arc::clone(&api);
        std::thread::spawn(move || {
            for _ in 0..20 {
                let _ = api.handle_request(&json!({"call": "run.start", "args": {}}));
            }
        })
    };
    let began = now();
    runtime.shutdown(Duration::from_secs(2));
    starter.join().unwrap();
    assert!(
        now().saturating_sub(began) < Duration::from_secs(15),
        "{:?}",
        now().saturating_sub(began)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `device_initialization.device_name` / `shown_name` / `_joystick_devices.get` (DEV-DB: what
/// the device aliases ask the list).
#[test]
fn a_devices_names_come_from_the_list_with_the_vjoy_number() {
    let case = &golden("device_init_expected.json")["start_one_stick_and_vjoy"]["case"];
    let fake = Fake::new(case);
    fake.set_scan(&case["steps"][0]);
    let list = list_over(&fake, Arc::new(SentNotices::default()), Arc::new(HereMain));
    list.initialize().unwrap();
    let stick = "00000001-0000-0000-0000-000000000001";
    let vjoy = "00000002-0000-0000-0000-000000000002";
    assert_eq!(list.device_name(stick), "Stick");
    assert_eq!(list.shown_name(stick), "Stick");
    assert_eq!(list.device_name(vjoy), "vJoy Device");
    assert_eq!(list.shown_name(vjoy), "vJoy Device 1");
    assert!(list.device_by_guid(vjoy).is_some_and(|d| d.is_virtual()));
    // Not in the list: the driver's name (none from this fake), else the open profile's.
    let gone = "00000003-0000-0000-0000-000000000003";
    assert!(list.device_by_guid(gone).is_none());
    assert_eq!(list.device_name(gone), "");
    assert_eq!(list.shown_name(gone), "");
}

/// LOCK-FIX2: the pipe opens outside the switch's state lock. An opener that asks the switch
/// (`running`) or stops it hangs on the old code, which opened under that lock; the waits are
/// bounded. A stop during the open leaves the pipe closed.
#[test]
fn the_pipe_opens_outside_the_switch_lock() {
    use std::sync::OnceLock;
    let dir = temp_dir("switch-open-outside");
    let config = config_in(&dir);
    let hub = Arc::new(SentNotices::default());
    let closed = Arc::new(AtomicUsize::new(0));
    let cell: Arc<OnceLock<Arc<ControlSwitch>>> = Arc::new(OnceLock::new());
    let (c, k) = (Arc::clone(&cell), Arc::clone(&closed));
    let open: PipeOpener = Box::new(move || {
        if let Some(switch) = c.get() {
            assert!(!switch.running());
            switch.stop();
        }
        Ok(Box::new(FakePipe(Arc::clone(&k))) as Box<dyn OpenPipe>)
    });
    let switch = ControlSwitch::with_opener(open, config as Arc<dyn ConfigOwner>, hub, &dir, true);
    cell.set(Arc::clone(&switch)).ok();
    let s = Arc::clone(&switch);
    let done = gremlin_core::threads::start("switch-open-test", move || s.start(), None).unwrap();
    assert!(
        done.wait(Duration::from_secs(5)),
        "the pipe opened under the switch lock"
    );
    assert!(!switch.running(), "stopped while it opened");
    assert_eq!(closed.load(Ordering::SeqCst), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
