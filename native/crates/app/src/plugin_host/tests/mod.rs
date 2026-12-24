// SPDX-License-Identifier: GPL-3.0-only

//! The plugin host over fake plugins (a `PluginLibrary` fake from core's trait) and a plain
//! open profile (`library_profiles::OpenSlot`): no DLL is loaded, no real folder is touched.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::{Clock, RepeatFn, SystemClock, TimerFn, VirtualClock};
use gremlin_core::event::InputType;
use gremlin_core::library_profiles::{OpenProfile, OpenSlot};
use gremlin_core::modules::Kind;
use gremlin_core::plugins::{file_sha256, PluginLibrary, StateFile};
use gremlin_core::profile_model::{InputKey, ProfileModel};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, TimerHandle};
use serde_json::{json, Value};

use super::apply::{
    Applier, ApplyWorld, ClaimPort, BUTTON_END_PROPERTY, HAT_DIRECTION_PROPERTY, PANE_OPEN, RUNNING,
};
use super::worker::{coalesce, NoticeSink, Worker, WorkerEvent, WorkerSetup, MAX_PUSHES};
use super::{events, watch, HostSetup, HostWorld, Loader, PluginHost};
use crate::profile_host::tests::TempDir;
use gremlin_core::plugins::manifest::parse_manifest;
use gremlin_core::plugins::Request;
use gremlin_ui::plugins_port::PortEvent;
use std::collections::VecDeque;

const STICK: &str = "11111111-1111-4111-8111-111111111111";
/// The longest a test waits for an answer (a bound, not the expected time).
const WAIT: Duration = Duration::from_secs(10);

// ---- fakes --------------------------------------------------------------------------------

/// The calls a fake plugin got: (method, args).
type Calls = Arc<Mutex<Vec<(String, Value)>>>;

/// A plugin: answers `start`, `stop`, `echo`; `sleep` waits until the test lets it go;
/// `noticed` answers with notices; `nope` answers `unknown_method`. Every call is logged.
struct FakeLib {
    version: u32,
    release: Arc<Event>,
    shut: Arc<AtomicBool>,
    calls: Calls,
}

impl PluginLibrary for FakeLib {
    fn interface_version(&self) -> u32 {
        self.version
    }

    fn call(&self, request_json: &str) -> Result<String, String> {
        let request: Value = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
        let id = request["id"].as_u64().unwrap_or(0);
        let method = request["method"].as_str().unwrap_or_default().to_owned();
        lock(&self.calls).push((method.clone(), request["args"].clone()));
        match method.as_str() {
            "sleep" => {
                let _ = self.release.wait_timeout(WAIT);
            }
            "noticed" => {
                return Ok(json!({"id": id, "ok": true, "result": {"notices": [
                    {"level": "warning", "text": "Elite saved a file"},
                    {"level": "info", "text": ""},
                    {"text": "No level"},
                ]}})
                .to_string())
            }
            "nope" => {
                return Ok(json!({"id": id, "ok": false,
                    "error": {"code": "unknown_method", "text": "No."}})
                .to_string())
            }
            _ => {}
        }
        Ok(json!({"id": id, "ok": true, "result": request["args"]}).to_string())
    }

    fn shutdown(&self) {
        self.shut.store(true, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct FakeLoader {
    loads: AtomicUsize,
    release: Arc<Event>,
    shut: Arc<AtomicBool>,
    calls: Calls,
    /// Whether an earlier copy had shut down, at each load.
    shut_at_load: Mutex<Vec<bool>>,
}

impl Loader for FakeLoader {
    fn load(&self, _dll: &Path) -> Result<Box<dyn PluginLibrary>, String> {
        lock(&self.shut_at_load).push(self.shut.load(Ordering::SeqCst));
        self.loads.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakeLib {
            version: 1,
            release: Arc::clone(&self.release),
            shut: Arc::clone(&self.shut),
            calls: Arc::clone(&self.calls),
        }))
    }
}

#[derive(Default)]
struct FakeWorld {
    switched: Mutex<Vec<(String, String, bool)>>,
    said: Mutex<Vec<String>>,
    recycled: Mutex<Vec<PathBuf>>,
    went: Mutex<Vec<String>>,
    /// Devices plugged in besides the stick (the device events' tests).
    more_devices: Mutex<Vec<Value>>,
    /// The stick is unplugged.
    stick_gone: AtomicBool,
    /// The notice hub's plugin events: (topic, data).
    events: Mutex<Vec<(String, Value)>>,
    /// The Recycle Bin says the folder is in use.
    bin_refuses: AtomicBool,
    /// Read at each move to the Recycle Bin: whether the plugin had shut down by then.
    shut: Mutex<Option<Arc<AtomicBool>>>,
    shut_at_bin: Mutex<Vec<bool>>,
}

impl HostWorld for FakeWorld {
    fn switched(&self, id: &str, name: &str, on: bool) {
        lock(&self.switched).push((id.to_owned(), name.to_owned(), on));
    }
    fn to_recycle_bin(&self, folder: &Path) -> Result<(), String> {
        let shut = lock(&self.shut).as_ref().map(|s| s.load(Ordering::SeqCst));
        if let Some(shut) = shut {
            lock(&self.shut_at_bin).push(shut);
        }
        if self.bin_refuses.load(Ordering::SeqCst) {
            return Err("The folder is in use.".to_owned());
        }
        lock(&self.recycled).push(folder.to_path_buf());
        std::fs::remove_dir_all(folder).map_err(|e| e.to_string())
    }
    fn say(&self, text: &str) {
        lock(&self.said).push(text.to_owned());
    }
    fn open_folder(&self, _folder: &Path) {}
    fn open_window(&self, _id: &str, _name: &str, _qml: &Path) -> Result<(), String> {
        Ok(())
    }
    fn profile_running(&self) -> bool {
        false
    }
    fn modes(&self) -> Value {
        json!({"current": "Default", "all": ["Default"]})
    }
    fn vjoy_devices(&self) -> Value {
        json!([])
    }
    fn device_name(&self, _guid: &str) -> String {
        String::new()
    }
    fn vjoy_number(&self, _guid: &str) -> Option<u32> {
        None
    }
    fn devices(&self) -> Value {
        let mut list = Vec::new();
        if !self.stick_gone.load(Ordering::SeqCst) {
            list.push(json!({"guid": STICK, "name": "Stick", "vid": 0x231D, "pid": 0x0136, "plugged": true}));
        }
        list.extend(lock(&self.more_devices).iter().cloned());
        Value::Array(list)
    }
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        guid.eq_ignore_ascii_case(STICK).then_some((0x231D, 0x0136))
    }
    fn go_to_binding(&self, json: &str) {
        lock(&self.went).push(json.to_owned());
    }
    fn event(&self, topic: &str, data: Value) {
        lock(&self.events).push((topic.to_owned(), data));
    }
}

/// A plugin folder `<user>\<id>` with its manifest, DLL and window file.
fn put_plugin(user: &Path, id: &str, timeout_ms: u64) -> PathBuf {
    put_plugin_with(user, id, timeout_ms, json!({}))
}

/// [`put_plugin`] with more manifest keys (`watch`, `tickSeconds`, `events`).
fn put_plugin_with(user: &Path, id: &str, timeout_ms: u64, more: Value) -> PathBuf {
    let folder = user.join(id);
    std::fs::create_dir_all(folder.join("ui")).unwrap();
    let mut manifest = json!({
        "interface": 1, "id": id, "name": format!("Plugin {id}"), "version": "1.0.0",
        "maker": "Tests", "dll": format!("{id}.dll"), "qml": "ui/Main.qml",
        "timeoutMs": timeout_ms,
    });
    for (key, value) in more.as_object().into_iter().flatten() {
        manifest[key] = value.clone();
    }
    std::fs::write(folder.join("plugin.json"), manifest.to_string()).unwrap();
    std::fs::write(folder.join(format!("{id}.dll")), b"not a real dll").unwrap();
    std::fs::write(
        folder.join("ui").join("Main.qml"),
        b"import QtQuick\nItem {}\n",
    )
    .unwrap();
    folder
}

struct Rig {
    dir: TempDir,
    loader: Arc<FakeLoader>,
    world: Arc<FakeWorld>,
    host: Arc<PluginHost>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        // A plugin still "sleeping" ends its call; every thread is asked to stop.
        self.loader.release.set();
        for row in self.host.rows() {
            if row.state == "on" {
                self.host.turn_off(&row.id);
            }
        }
    }
}

fn user(dir: &TempDir) -> PathBuf {
    dir.0.join("user")
}

fn rig_with(tag: &str, before: impl FnOnce(&Path)) -> Rig {
    rig_clocked(tag, Arc::new(SystemClock), before)
}

/// A rig on `clock` (a `VirtualClock` keeps the folder watch's timer still: the test polls).
fn rig_clocked(tag: &str, clock: Arc<dyn Clock>, before: impl FnOnce(&Path)) -> Rig {
    let dir = TempDir::new(tag);
    let user = user(&dir);
    std::fs::create_dir_all(&user).unwrap();
    before(&user);
    let loader = Arc::new(FakeLoader::default());
    let world = Arc::new(FakeWorld::default());
    let host = PluginHost::new(HostSetup {
        shipped: dir.0.join("shipped"),
        user,
        test_mode: true,
        program_version: "2.0.2".to_owned(),
        loader: Arc::clone(&loader) as Arc<dyn Loader>,
        clock,
        world: Arc::clone(&world) as Arc<dyn HostWorld>,
    });
    host.start();
    Rig {
        dir,
        loader,
        world,
        host,
    }
}

/// One call's reply (bounded wait).
fn call(host: &PluginHost, id: &str, request: u64, method: &str) -> Value {
    let (tx, rx) = mpsc::channel::<String>();
    host.call(
        id,
        request,
        method,
        "{}",
        Box::new(move |reply| {
            let _ = tx.send(reply);
        }),
    );
    let text = rx.recv_timeout(WAIT).expect("an answer within the bound");
    serde_json::from_str(&text).unwrap()
}

fn state_of(host: &PluginHost, id: &str) -> String {
    host.rows()
        .into_iter()
        .find(|r| r.id == id)
        .map(|r| r.state)
        .unwrap_or_default()
}

// ---- binding requests ---------------------------------------------------------------------

#[derive(Default)]
struct FakeClaims {
    claimed: Mutex<BTreeSet<(u32, &'static str, u32)>>,
}

impl ClaimPort for FakeClaims {
    fn claimed(&self, vjoy: u32, kind: Kind, id: u32) -> Option<bool> {
        (vjoy == 1 || vjoy == 2).then(|| lock(&self.claimed).contains(&(vjoy, kind.name(), id)))
    }
    fn claim(&self, vjoy: u32, kind: Kind, id: u32) -> bool {
        lock(&self.claimed).insert((vjoy, kind.name(), id));
        true
    }
}

/// New box starts (L5) as these tests see them: each started box is noted, and a new Map to
/// vJoy starts on output 99, which the request's own output must replace.
#[derive(Default)]
struct FakeBoxes {
    started: Mutex<Vec<String>>,
}

impl crate::binding_builder::NewBoxes for FakeBoxes {
    fn env(&self, _kind: &str, _input: InputType) -> gremlin_core::profile_model::CreateEnv {
        gremlin_core::profile_model::CreateEnv::default()
    }

    fn start(&self, model: &mut ProfileModel, box_id: &str) {
        lock(&self.started).push(box_id.to_owned());
        if model.action(box_id).and_then(|a| a.attribute("type")) == Some("map-to-vjoy") {
            crate::binding_builder::fill_box(model, box_id, |s| {
                crate::binding_builder::set_property(s, "vjoy-input-id", "int", "99");
            })
            .unwrap();
        }
    }
}

struct Desk {
    slot: Arc<OpenSlot>,
    claims: Arc<FakeClaims>,
    running: Arc<AtomicBool>,
    boxes: Arc<FakeBoxes>,
    applier: Applier,
}

fn desk() -> Desk {
    crate::test_registry::ensure_registry();
    let running = Arc::new(AtomicBool::new(false));
    let mut model = ProfileModel::new();
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let flag = Arc::clone(&running);
    model.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    let slot = Arc::new(OpenSlot::new(Some(model)));
    let claims = Arc::new(FakeClaims::default());
    let boxes = Arc::new(FakeBoxes::default());
    let applier = Applier::new(ApplyWorld {
        open: Arc::clone(&slot) as Arc<dyn OpenProfile>,
        claims: Arc::clone(&claims) as Arc<dyn ClaimPort>,
        key_name: Arc::new(|scan, _| match scan {
            29 => "Left Control".to_owned(),
            38 => "L".to_owned(),
            other => format!("Key {other}"),
        }),
        current_mode: Arc::new(|| None),
        boxes: Arc::clone(&boxes) as Arc<dyn crate::binding_builder::NewBoxes>,
    });
    Desk {
        slot,
        claims,
        running,
        boxes,
        applier,
    }
}

fn request(id: u32, replace: bool, actions: Value) -> String {
    json!({
        "input": {"device": STICK, "kind": "button", "id": id},
        "replace": replace,
        "note": "Landing Gear",
        "link": {"plugin": "elite-dangerous", "command": "LandingGearToggle"},
        "actions": actions,
    })
    .to_string()
}

fn keyboard() -> Value {
    json!([{"type": "map-to-keyboard", "keys": [
        {"scanCode": 29, "extended": false}, {"scanCode": 38, "extended": false}]}])
}

fn key(id: i64) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, id, "Default")
}

/// What the model holds for an input: (bindings, each binding's child action elements' text).
fn with_model<T>(desk: &Desk, f: impl FnOnce(&ProfileModel) -> T) -> T {
    let guard = lock(&desk.slot.profile);
    f(guard.as_ref().unwrap())
}

fn prop(action: &gremlin_core::profile_xml::Element, name: &str) -> Option<String> {
    gremlin_core::action_write::first_property(action, name)
        .and_then(|p| p.child("value"))
        .and_then(gremlin_core::profile_xml::Element::text)
}

/// The boxes a binding's start reaches, in connection order.
fn children(
    model: &ProfileModel,
    k: &InputKey,
    binding: usize,
) -> Vec<gremlin_core::profile_xml::Element> {
    let start = &model.input(k).unwrap().bindings[binding].id;
    gremlin_core::usages::reached_boxes(model.document(), start)
        .into_iter()
        .cloned()
        .collect()
}

fn heard(id: u32) -> String {
    json!({"device": STICK, "kind": "button", "id": id}).to_string()
}

fn vjoy_button(vjoy: u32, id: u32) -> Value {
    json!({"type": "map-to-vjoy", "vjoy": vjoy, "kind": "button", "id": id})
}

// ---- gripe list 2 items 9, 15, 16: the program's own calls ---------------------------------

/// Waits (bounded) until `check` holds for the fake plugin's calls.
fn wait_calls(calls: &Calls, what: &str, check: impl Fn(&[(String, Value)]) -> bool) {
    let mut waited = Duration::ZERO;
    while !check(&lock(calls)) {
        assert!(
            waited < WAIT,
            "waited too long for {what}: {:?}",
            lock(calls)
        );
        SystemClock.sleep(Duration::from_millis(10));
        waited += Duration::from_millis(10);
    }
}

fn methods(calls: &Calls, method: &str) -> Vec<Value> {
    lock(calls)
        .iter()
        .filter(|(m, _)| m == method)
        .map(|(_, a)| a.clone())
        .collect()
}

/// Everything pushed to the plugin before this has reached it (pushes run in order).
fn flush(rig: &Rig, id: &str, tag: &str) {
    let worker = rig.host.worker(id).expect("the plugin is on");
    assert!(worker.push("marker", json!({"tag": tag})));
    wait_calls(&rig.loader.calls, "the marker", |c| {
        c.iter().any(|(m, a)| m == "marker" && a["tag"] == tag)
    });
}

/// A worker by itself (no host), its events and notices recorded.
struct Lone {
    worker: Arc<Worker>,
    loader: Arc<FakeLoader>,
    events: Arc<Mutex<Vec<WorkerEvent>>>,
    notices: Arc<Mutex<Vec<(String, String, String)>>>,
    _dir: TempDir,
}

impl Drop for Lone {
    fn drop(&mut self) {
        self.loader.release.set();
        self.worker.stop();
    }
}

fn lone(tag: &str, timeout_ms: u64, tick: Option<Duration>) -> Lone {
    let dir = TempDir::new(tag);
    let loader = Arc::new(FakeLoader::default());
    let events: Arc<Mutex<Vec<WorkerEvent>>> = Arc::default();
    let notices: Arc<Mutex<Vec<(String, String, String)>>> = Arc::default();
    let told = Arc::clone(&events);
    let noted = Arc::clone(&notices);
    let sink: NoticeSink = Arc::new(move |id: &str, level: &str, text: &str| {
        lock(&noted).push((id.to_owned(), level.to_owned(), text.to_owned()));
    });
    let worker = Worker::start(WorkerSetup {
        id: "lone".to_owned(),
        name: "Lone Plugin".to_owned(),
        dll: dir.0.join("lone.dll"),
        timeout: Duration::from_millis(timeout_ms),
        markers: dir.0.clone(),
        data_folder: dir.0.join("data"),
        test_mode: true,
        program_version: "2.0.2".to_owned(),
        loader: Arc::clone(&loader) as Arc<dyn Loader>,
        clock: Arc::new(SystemClock),
        events: Arc::new(move |_id: &str, event: WorkerEvent| lock(&told).push(event)),
        tick,
        notices: sink,
    })
    .unwrap();
    wait_calls(&loader.calls, "start", |c| {
        c.iter().any(|(m, _)| m == "start")
    });
    Lone {
        worker,
        loader,
        events,
        notices,
        _dir: dir,
    }
}

fn wait_until(what: &str, check: impl Fn() -> bool) {
    let mut waited = Duration::ZERO;
    while !check() {
        assert!(waited < WAIT, "waited too long for {what}");
        SystemClock.sleep(Duration::from_millis(10));
        waited += Duration::from_millis(10);
    }
}

// ---- the audit fixes (2026-12-20) -------------------------------------------------------------

/// Sets `event` after `after` of real time, on a program thread.
fn set_later(event: &Arc<Event>, after: Duration) {
    let event = Arc::clone(event);
    threads::start(
        "test release",
        move || {
            SystemClock.sleep(after);
            event.set();
        },
        None,
    )
    .unwrap();
}

/// Queues a call whose answer nobody reads.
fn call_unread(host: &PluginHost, id: &str, request: u64, method: &str) {
    host.call(id, request, method, "{}", Box::new(|_| {}));
}

fn topics(world: &FakeWorld) -> Vec<String> {
    lock(&world.events).iter().map(|(t, _)| t.clone()).collect()
}

mod audit_fixes;
mod binding_requests;
mod control_targets;
mod host;
mod program_calls;
mod worker_loads;
