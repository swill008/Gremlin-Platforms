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

// ---- the host -----------------------------------------------------------------------------

/// 15 S7: a call over the manifest's limit answers the window with the timeout reply, the
/// plugin shows Not answering, nothing more is sent to it and it is off at the next start.
/// Fails on the old code: there was no plugin host, so no call had a limit.
#[test]
fn a_call_over_its_limit_answers_timeout_and_the_plugin_stops_answering() {
    let rig = rig_with("timeout", |user| {
        put_plugin(user, "slow", 150);
    });
    assert_eq!(rig.host.turn_on("slow").map(|_| ()), Ok(()));
    let echo = call(&rig.host, "slow", 1, "echo");
    assert_eq!(echo["ok"], true, "{echo}");

    let slept = call(&rig.host, "slow", 2, "sleep");
    assert_eq!(slept["ok"], false);
    assert_eq!(slept["error"]["code"], "timeout");
    assert_eq!(slept["id"], 2);
    assert_eq!(state_of(&rig.host, "slow"), "notAnswering");

    let after = call(&rig.host, "slow", 3, "echo");
    assert_eq!(after["error"]["code"], "not_answering", "{after}");
    // Off at the next start.
    let state = StateFile::load(&StateFile::in_folder(&user(&rig.dir)));
    let sha = file_sha256(&user(&rig.dir).join("slow").join("slow.dll")).unwrap();
    assert!(!state.is_on("slow", &sha));
}

/// 15 S7: a plugin whose in-call marker was left (Gremlin ended inside a call) is off at the
/// next start, never loaded, and the program says so once. Fails on the old code: nothing
/// read the markers.
#[test]
fn a_marker_left_by_a_crash_turns_the_plugin_off_with_a_notice() {
    let rig = rig_with("crash", |user| {
        let folder = put_plugin(user, "crashy", 2000);
        let sha = file_sha256(&folder.join("crashy.dll")).unwrap();
        let mut state = StateFile::load(&StateFile::in_folder(user));
        state.turn_on("crashy", &sha).unwrap();
        std::fs::write(user.join("crashy.in-call"), b"in call\n").unwrap();
    });
    assert_eq!(state_of(&rig.host, "crashy"), "off");
    assert_eq!(rig.loader.loads.load(Ordering::SeqCst), 0);
    assert!(
        rig.host.notice().contains("Plugin crashy"),
        "{}",
        rig.host.notice()
    );
    assert_eq!(lock(&rig.world.said).len(), 1);
    assert!(!user(&rig.dir).join("crashy.in-call").exists());
}

/// 15 S5: a changed DLL is off again and turning it on asks again; on and off go to History
/// titled with the plugin's name. Fails on the old code: no host turned plugins on.
#[test]
fn a_changed_dll_is_off_again_and_on_off_are_recorded() {
    let rig = rig_with("hash", |user| {
        put_plugin(user, "game", 2000);
    });
    assert_eq!(state_of(&rig.host, "game"), "off");
    assert!(rig.host.turn_on("game").is_ok());
    assert_eq!(state_of(&rig.host, "game"), "on");
    assert_eq!(call(&rig.host, "game", 7, "echo")["ok"], true);

    std::fs::write(
        user(&rig.dir).join("game").join("game.dll"),
        b"another build",
    )
    .unwrap();
    rig.host.refresh();
    assert_eq!(state_of(&rig.host, "game"), "off");
    let question = rig.host.turn_on_question("game");
    assert_eq!(question["name"], "Plugin game");
    assert!(question["dllPath"].as_str().unwrap().ends_with("game.dll"));

    assert!(rig.host.turn_on("game").is_ok());
    rig.host.turn_off("game");
    let switched = lock(&rig.world.switched).clone();
    assert_eq!(
        switched,
        vec![
            ("game".to_owned(), "Plugin game".to_owned(), true),
            ("game".to_owned(), "Plugin game".to_owned(), true),
            ("game".to_owned(), "Plugin game".to_owned(), false),
        ]
    );
}

/// 15 S4: Remove sends the user's plugin folder to the Recycle Bin and forgets it.
#[test]
fn remove_sends_the_folder_to_the_recycle_bin() {
    let rig = rig_with("remove", |user| {
        put_plugin(user, "gone", 2000);
    });
    assert!(rig.host.remove("gone").is_ok());
    assert_eq!(lock(&rig.world.recycled).len(), 1);
    assert!(rig.host.rows().iter().all(|r| r.id != "gone"));
}

/// The Plugins window's "Where it is" shows the folder with `\\` only, also when the plugins
/// folder was given with `/` (GREMLIN_RESOURCE_DIR=E:/...). Fails on the old code: the row
/// kept the given `/` next to the `\\` the program adds.
#[test]
fn the_folder_is_shown_with_backslashes_only() {
    let dir = TempDir::new("slashes");
    let user = user(&dir);
    put_plugin(&user, "slashed", 2000);
    let given = PathBuf::from(user.display().to_string().replace('\\', "/"));
    let loader = Arc::new(FakeLoader::default());
    let host = PluginHost::new(HostSetup {
        shipped: dir.0.join("shipped"),
        user: given,
        test_mode: true,
        program_version: "2.0.2".to_owned(),
        loader: Arc::clone(&loader) as Arc<dyn Loader>,
        clock: Arc::new(SystemClock),
        world: Arc::new(FakeWorld::default()) as Arc<dyn HostWorld>,
    });
    host.start();
    let row = host
        .rows()
        .into_iter()
        .find(|r| r.id == "slashed")
        .expect("the plugin is listed");
    assert!(!row.folder.contains('/'), "{}", row.folder);
    assert!(row.folder.ends_with("\\slashed"), "{}", row.folder);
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

/// 15 S9, S10, S16: Map to Keyboard with its modifier first, connected from the binding's
/// start, which holds the Note and the link (its `plugin-command`, 3.1). Fails on the old
/// code: the Note and the link were properties of a root action, and the start had no
/// `plugin_command` and no connection.
#[test]
fn a_keyboard_request_makes_map_to_keyboard_the_note_and_the_link() {
    let desk = desk();
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(5, false, keyboard()));
    assert!(preview.ok, "{}", preview.refused);
    assert_eq!(preview.will_add, ["Map to Keyboard: Left Control + L"]);
    assert_eq!(preview.now, "");

    let added = desk
        .applier
        .add("elite-dangerous", &request(5, false, keyboard()));
    assert!(added.undo && added.preview.ok, "{}", added.preview.refused);
    with_model(&desk, |model| {
        let input = model.input(&key(5)).unwrap();
        assert_eq!(input.bindings.len(), 1);
        let start = &input.bindings[0];
        assert_eq!(start.note, "Landing Gear");
        assert_eq!(
            start.plugin_command.as_deref(),
            Some("elite-dangerous:LandingGearToggle")
        );
        let kids = children(model, &key(5), 0);
        assert_eq!(kids.len(), 1);
        assert_eq!(kids[0].attribute("type"), Some("map-to-keyboard"));
        assert_eq!(start.connections.len(), 1);
        assert_eq!(
            Some(start.connections[0].to.as_str()),
            kids[0].attribute("id")
        );
        let scans: Vec<String> = kids[0]
            .elements()
            .filter(|e| e.tag == "input")
            .filter_map(|i| prop(i, "scan-code"))
            .collect();
        assert_eq!(scans, ["29", "38"]);
    });
    let linked = desk.applier.linked("elite-dangerous");
    assert_eq!(linked[0]["link"]["command"], "LandingGearToggle");
    assert_eq!(linked[0]["actions"][0]["keys"][0]["scanCode"], 29);
    assert_eq!(desk.applier.linked("other-plugin"), json!([]));
}

/// 05 S185, S186 and 15 S16: a hat direction and the end of an axis from a button, and an
/// output its module doesn't claim is selected and said. Fails on the old code: neither the
/// properties nor the tick were written for a plugin.
#[test]
fn vjoy_requests_write_the_direction_the_end_and_tick_the_output() {
    let desk = desk();
    let actions = json!([
        {"type": "map-to-vjoy", "vjoy": 1, "kind": "hat", "id": 1, "direction": "north-east"},
        {"type": "map-to-vjoy", "vjoy": 1, "kind": "axis", "id": 4, "buttonEnd": "upper"},
    ]);
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(6, false, actions.clone()));
    assert!(preview.ok, "{}", preview.refused);
    assert_eq!(preview.will_select, ["vJoy 1 Hat 1", "vJoy 1 Axis 4"]);

    assert!(
        desk.applier
            .add("elite-dangerous", &request(6, false, actions))
            .undo
    );
    assert!(lock(&desk.claims.claimed).contains(&(1, "hat", 1)));
    assert!(lock(&desk.claims.claimed).contains(&(1, "axis", 4)));
    with_model(&desk, |model| {
        let kids = children(model, &key(6), 0);
        assert_eq!(prop(&kids[0], "vjoy-input-type").as_deref(), Some("hat"));
        assert_eq!(
            prop(&kids[0], HAT_DIRECTION_PROPERTY).as_deref(),
            Some("north-east")
        );
        assert_eq!(prop(&kids[0], "button-inverted"), None);
        assert_eq!(prop(&kids[1], "vjoy-input-type").as_deref(), Some("axis"));
        assert_eq!(prop(&kids[1], "axis-mode").as_deref(), Some("absolute"));
        assert_eq!(
            prop(&kids[1], BUTTON_END_PROPERTY).as_deref(),
            Some("upper")
        );
    });
    // Selected now: the next preview has nothing to select.
    let again = desk.applier.preview(
        "elite-dangerous",
        &request(7, false, json!([{"type": "map-to-vjoy", "vjoy": 1, "kind": "hat", "id": 1, "direction": "south"}])),
    );
    assert!(again.will_select.is_empty());
}

/// 15 S18: beside keeps what the control does, replace takes it away with the boxes only its
/// starts reached; the preview says what it does now. Fails on the old code: the bindings were
/// root actions, so no start, box or connection is there to count.
#[test]
fn beside_keeps_and_replace_takes_away() {
    let desk = desk();
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(5, false, keyboard()));
    assert_eq!(preview.now, "Landing Gear (Map to Keyboard)");
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2);
        assert_eq!(m.library().len(), 2);
    });
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, true, keyboard()))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 1);
        assert_eq!(
            m.library().len(),
            1,
            "the replaced starts' boxes went with them"
        );
        assert_eq!(children(m, &key(5), 0).len(), 1);
    });
}

/// 15 S9, 13 S188: Undo takes the plugin's change back, also a replace, and no box it added is
/// left in the profile. Fails on the old code: the bindings were root actions (no start), and
/// the Undo put whole inputs back.
#[test]
fn undo_restores_the_input_as_it_was() {
    let desk = desk();
    assert!(!desk.applier.can_undo("elite-dangerous"));
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    assert!(desk.applier.can_undo("elite-dangerous"));
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| {
        assert!(m.input(&key(5)).is_none_or(|i| i.bindings.is_empty()));
        assert!(m.library().is_empty(), "the added box went too");
    });

    // A replace taken back brings the old binding back.
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let vjoy = json!([{"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 5}]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, true, vjoy))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(
            children(m, &key(5), 0)[0].attribute("type"),
            Some("map-to-vjoy")
        );
    });
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 1);
        assert_eq!(
            children(m, &key(5), 0)[0].attribute("type"),
            Some("map-to-keyboard")
        );
        assert_eq!(m.library().len(), 1);
    });
}

/// 15 PLG-PANE-CHECK, 13 S58 (4): while a box's settings dialog holds edits not applied, the
/// preview, the add, the removal and the plugin's Undo are refused with the one sentence, and
/// nothing changes; a dialog open with no edits refuses nothing. Fails on the old code: the
/// check read the action panes (`pane_dirty`), never the box drafts.
#[test]
fn refused_while_a_settings_dialog_has_edits() {
    let desk = desk();
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let draft = {
        let mut guard = lock(&desk.slot.profile);
        let model = guard.as_mut().unwrap();
        let made = model.library()[0].attribute("id").unwrap().to_owned();
        model.open_box_draft(&made).unwrap()
    };
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(6, false, keyboard()));
    assert!(
        preview.ok,
        "an open dialog with no edits: {}",
        preview.refused
    );
    {
        let mut guard = lock(&desk.slot.profile);
        let model = guard.as_mut().unwrap();
        let mut held = model.draft_settings(draft).unwrap().clone();
        crate::binding_builder::set_property(&mut held, "action-label", "string", "held");
        model.set_draft_settings(draft, held);
    }
    let text = with_model(&desk, ProfileModel::xml_text_keeping_unfinished);
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(6, false, keyboard()));
    assert_eq!(preview.refused, PANE_OPEN);
    let added = desk
        .applier
        .add("elite-dangerous", &request(6, false, keyboard()));
    assert!(!added.undo);
    assert_eq!(added.preview.refused, PANE_OPEN);
    let removed = desk.applier.remove("elite-dangerous", "LandingGearToggle");
    assert_eq!(removed["text"], PANE_OPEN);
    // The plugin's Undo waits too (13 S58 (4)), and its step is kept.
    assert_eq!(desk.applier.undo("elite-dangerous")["text"], PANE_OPEN);
    assert!(desk.applier.can_undo("elite-dangerous"));
    assert_eq!(
        with_model(&desk, ProfileModel::xml_text_keeping_unfinished),
        text
    );
}

/// 15 S9 (PLG-PANE-CHECK), 16 S85: a control box dialog holding edits refuses the plugin's add
/// with the one sentence and changes nothing; once its edits are dropped the add goes through.
/// Fails on the old code: the Applier read an editor's flag through the installed editor env,
/// never the open profile.
#[test]
fn refused_while_a_control_box_dialog_holds_edits() {
    let desk = desk();
    {
        let mut guard = lock(&desk.slot.profile);
        guard.as_mut().unwrap().set_held_edits(41, true);
    }
    let text = with_model(&desk, ProfileModel::xml_text_keeping_unfinished);
    let added = desk
        .applier
        .add("elite-dangerous", &request(5, false, keyboard()));
    assert!(!added.undo);
    assert_eq!(added.preview.refused, PANE_OPEN);
    assert_eq!(
        with_model(&desk, ProfileModel::xml_text_keeping_unfinished),
        text
    );
    {
        let mut guard = lock(&desk.slot.profile);
        guard.as_mut().unwrap().set_held_edits(41, false);
    }
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
}

/// 05 S115, S120, addendum L5: the Applier gives each new box its own start (the program's
/// editor backend; here a fake that starts a Map to vJoy on output 99) inside the add's one
/// change, before the request's settings are written, so the request's output wins. Undo takes
/// the started boxes away too. (The addendum names this `the_applier_names_a_new_merge_axis_box`;
/// a plugin's request makes only Map to Keyboard and Map to vJoy boxes, so the start is pinned
/// on those.) Fails on the old code: the Applier never started a new box.
#[test]
fn the_applier_starts_each_new_box_before_the_request_writes_it() {
    let desk = desk();
    let both = json!([vjoy_button(1, 3), {"type": "map-to-keyboard", "keys": [
        {"scanCode": 38, "extended": false}]}]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(9, false, both))
            .undo
    );
    let started = lock(&desk.boxes.started).clone();
    with_model(&desk, |m| {
        let kids = children(m, &key(9), 0);
        let ids: Vec<String> = kids
            .iter()
            .map(|b| b.attribute("id").unwrap().to_owned())
            .collect();
        assert_eq!(
            started, ids,
            "each new box was started, in the request's order"
        );
        assert_eq!(prop(&kids[0], "vjoy-input-id").as_deref(), Some("3"));
    });
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| assert!(m.library().is_empty()));
}

/// 15 S9, 13 S72: the Applier's add and the control API's `bindings.add` build through one
/// builder: a start (Treat as, Note, link) and one box per action connected from its `out`
/// point in the request's order, each box with its settings and no lane. Fails on the old
/// code: the builder made a root action holding the actions in a list.
#[test]
fn the_applier_adds_through_the_builder_the_api_uses() {
    let desk = desk();
    let both = json!([vjoy_button(1, 3), vjoy_button(1, 4)]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(8, false, both))
            .undo
    );
    with_model(&desk, |m| {
        let start = &m.input(&key(8)).unwrap().bindings[0];
        assert_eq!(start.behavior, "button");
        let points: Vec<(&str, &str, u32)> = start
            .connections
            .iter()
            .map(|c| (c.from.as_str(), c.point.as_str(), c.order))
            .collect();
        assert_eq!(
            points,
            [(start.id.as_str(), "out", 1), (start.id.as_str(), "out", 2)]
        );
        let kids = children(m, &key(8), 0);
        let ids: Vec<Option<&str>> = kids.iter().map(|b| b.attribute("id")).collect();
        let targets: Vec<Option<&str>> = start
            .connections
            .iter()
            .map(|c| Some(c.to.as_str()))
            .collect();
        assert_eq!(ids, targets);
        assert_eq!(prop(&kids[0], "vjoy-input-id").as_deref(), Some("3"));
        assert_eq!(prop(&kids[1], "vjoy-input-id").as_deref(), Some("4"));
        assert!(kids
            .iter()
            .all(|b| gremlin_core::flow::lane_of(b).is_none()));
    });
}

/// 04 S49, 15 S9: nothing is changed while the profile runs. Fails on the old code: there was
/// no request to refuse.
#[test]
fn refused_while_the_profile_runs() {
    let desk = desk();
    desk.running.store(true, Ordering::SeqCst);
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(5, false, keyboard()));
    assert!(!preview.ok);
    assert_eq!(preview.refused, RUNNING);
    let added = desk
        .applier
        .add("elite-dangerous", &request(5, false, keyboard()));
    assert!(!added.undo);
    assert_eq!(added.preview.refused, RUNNING);
    with_model(&desk, |m| assert!(m.input(&key(5)).is_none()));
}

/// A plugin only links bindings to itself.
#[test]
fn a_link_to_another_plugin_is_refused() {
    let desk = desk();
    let answer = desk
        .applier
        .add("someone-else", &request(5, false, keyboard()));
    assert!(!answer.preview.ok);
    with_model(&desk, |m| assert!(m.input(&key(5)).is_none()));
}

// ---- control targets, find uses, go to binding, remove, devices ----------------------------

fn heard(id: u32) -> String {
    json!({"device": STICK, "kind": "button", "id": id}).to_string()
}

fn vjoy_button(vjoy: u32, id: u32) -> Value {
    json!({"type": "map-to-vjoy", "vjoy": vjoy, "kind": "button", "id": id})
}

/// 15 G7: a heard control is followed to the vJoy inputs it sends to; a keyboard binding or no
/// binding sends to none; two vJoy devices give both. Fails on the old code: `targets` did not
/// exist.
#[test]
fn targets_follow_a_control_to_its_vjoy_outputs() {
    let desk = desk();
    let one = json!([vjoy_button(2, 5)]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, one))
            .undo
    );
    let answer = desk.applier.targets(&heard(5), "");
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(
        answer["targets"],
        json!([{"vjoy": 2, "kind": "button", "id": 5}])
    );

    assert!(
        desk.applier
            .add("elite-dangerous", &request(6, false, keyboard()))
            .undo
    );
    assert_eq!(desk.applier.targets(&heard(6), "")["targets"], json!([]));
    assert_eq!(desk.applier.targets(&heard(9), "")["targets"], json!([]));

    let both = json!([vjoy_button(1, 3), vjoy_button(2, 4)]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(7, false, both))
            .undo
    );
    let targets = desk.applier.targets(&heard(7), "Default")["targets"].clone();
    assert_eq!(targets.as_array().unwrap().len(), 2, "{targets}");
}

/// 15 G7: an unknown mode is refused; the answer is given while the profile runs (the check
/// needs no Run). Fails on the old code: no `targets`.
#[test]
fn targets_refuse_an_unknown_mode_and_work_while_running() {
    let desk = desk();
    assert!(
        desk.applier
            .add(
                "elite-dangerous",
                &request(5, false, json!([vjoy_button(1, 5)]))
            )
            .undo
    );
    let refused = desk.applier.targets(&heard(5), "Nowhere");
    assert_eq!(refused["ok"], false);
    assert!(refused["refused"].as_str().unwrap().contains("Nowhere"));
    desk.running.store(true, Ordering::SeqCst);
    let answer = desk.applier.targets(&heard(5), "");
    assert_eq!(answer["targets"][0]["vjoy"], 1, "{answer}");
}

/// 15 G7: a mode with no binding for the control takes its parent's (the engine's lookup:
/// `wiring` fills the child's missing inputs from `mode_chain`); its own binding hides the
/// parent's. Fails on the old code: no `targets`.
#[test]
fn targets_fall_back_to_the_parent_mode_as_the_engine_does() {
    let desk = desk();
    {
        let mut guard = lock(&desk.slot.profile);
        let model = guard.as_mut().unwrap();
        model.add_mode("Landing").unwrap();
        model.set_parent("Landing", Some("Default")).unwrap();
    }
    assert!(
        desk.applier
            .add(
                "elite-dangerous",
                &request(5, false, json!([vjoy_button(1, 5)]))
            )
            .undo
    );
    let child = desk.applier.targets(&heard(5), "Landing");
    assert_eq!(child["fromMode"], "Default", "{child}");
    assert_eq!(child["targets"][0]["id"], 5);

    let own = json!({
        "input": {"device": STICK, "kind": "button", "id": 5}, "mode": "Landing",
        "replace": false, "note": "", "actions": [vjoy_button(2, 8)],
        "link": {"plugin": "elite-dangerous", "command": "X"},
    })
    .to_string();
    assert!(desk.applier.add("elite-dangerous", &own).undo);
    let child = desk.applier.targets(&heard(5), "Landing");
    assert_eq!(child["fromMode"], "Landing", "{child}");
    assert_eq!(
        child["targets"],
        json!([{"vjoy": 2, "kind": "button", "id": 8}])
    );
}

/// 15 G8: Find uses lists the bindings linked to a command with their binding index; Go to
/// Binding reaches the world as the notice's JSON. Fails on the old code: neither existed.
#[test]
fn find_uses_lists_the_commands_bindings_with_their_index() {
    let desk = desk();
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let uses = desk.applier.uses("elite-dangerous", "LandingGearToggle");
    let rows = uses["bindings"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{uses}");
    assert_eq!(rows[1]["bindingIndex"], 1);
    assert_eq!(rows[0]["mode"], "Default");
    assert_eq!(rows[0]["device"], STICK);
    assert_eq!(rows[0]["inputType"], 3);
    assert_eq!(rows[0]["inputId"], 5);
    let none = desk.applier.uses("elite-dangerous", "Other");
    assert_eq!(none["bindings"], json!([]));
    assert_eq!(
        desk.applier.uses("someone-else", "LandingGearToggle")["bindings"],
        json!([])
    );
}

/// 15 G8: Remove Binding takes away only the plugin's linked bindings for that command (the
/// user's own stay) with the boxes only they reach, Undo puts them back, and it is refused
/// while the profile runs. Fails on the old code: the link was a root action's property and
/// removal went through `remove_binding` and `release`.
#[test]
fn remove_takes_only_the_linked_bindings_and_undo_puts_them_back() {
    let desk = desk();
    // The user's own binding on the same input.
    {
        let mut guard = lock(&desk.slot.profile);
        guard
            .as_mut()
            .unwrap()
            .add_start(&key(5), InputType::JoystickButton)
            .unwrap();
    }
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2)
    });

    desk.running.store(true, Ordering::SeqCst);
    let refused = desk.applier.remove("elite-dangerous", "LandingGearToggle");
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["text"], RUNNING);
    desk.running.store(false, Ordering::SeqCst);

    assert_eq!(
        desk.applier.remove("someone-else", "LandingGearToggle")["ok"],
        false
    );
    let done = desk.applier.remove("elite-dangerous", "LandingGearToggle");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["removed"], 1);
    with_model(&desk, |m| {
        let input = m.input(&key(5)).unwrap();
        assert_eq!(input.bindings.len(), 1);
        assert_eq!(input.bindings[0].plugin_command, None);
        assert!(
            m.library().is_empty(),
            "the box only the linked start reached went"
        );
    });
    assert_eq!(
        desk.applier.uses("elite-dangerous", "LandingGearToggle")["bindings"],
        json!([])
    );

    assert!(desk.applier.can_undo("elite-dangerous"));
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2);
        assert_eq!(m.library().len(), 1);
    });
    assert_eq!(
        desk.applier.uses("elite-dangerous", "LandingGearToggle")["bindings"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let nothing = desk.applier.remove("elite-dangerous", "NoSuchCommand");
    assert_eq!(nothing["ok"], false);
}

/// 15 G8, S23': the fake world's `go_to_binding` and `devices` are what the port forwards;
/// the device list carries VID and PID. Fails on the old code: the world had neither call.
#[test]
fn the_world_lists_devices_with_vid_pid_and_takes_go_to_binding() {
    let world = FakeWorld::default();
    let devices = HostWorld::devices(&world);
    assert_eq!(devices[0]["vid"], 0x231D);
    assert_eq!(devices[0]["plugged"], true);
    assert_eq!(world.device_ids(STICK), Some((0x231D, 0x0136)));
    world.go_to_binding("{}");
    assert_eq!(lock(&world.went).len(), 1);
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

/// Item 9: `tick {}` comes every interval while nothing else waits; no `tickSeconds`, no
/// tick. Fails on the old code: the worker only ran the window's calls (no `tick` setup).
#[test]
fn a_tick_comes_every_interval_and_never_without_one() {
    let ticking = lone("tick", 2000, Some(Duration::from_millis(40)));
    wait_calls(&ticking.loader.calls, "three ticks", |c| {
        c.iter().filter(|(m, _)| m == "tick").count() >= 3
    });
    assert_eq!(methods(&ticking.loader.calls, "tick")[0], json!({}));

    let quiet = lone("no-tick", 2000, None);
    SystemClock.sleep(Duration::from_millis(150));
    assert!(quiet.worker.push("marker", json!({})));
    wait_calls(&quiet.loader.calls, "the marker", |c| {
        c.iter().any(|(m, _)| m == "marker")
    });
    assert!(methods(&quiet.loader.calls, "tick").is_empty());
}

/// Items 9, 15, 16: a push reaches the plugin, is not counted as busy, and a reply's
/// notices go to the store with the plugin's id (empty texts dropped, a missing level is
/// info); a method the plugin doesn't take is no failure. Fails on the old code: there was
/// no `push` and replies' notices went nowhere.
#[test]
fn a_push_is_not_busy_and_replies_hand_their_notices_on() {
    let lone = lone("push", 2000, None);
    assert!(lone.worker.push("noticed", json!({})));
    assert!(!lone.worker.busy());
    wait_until("the notices", || lock(&lone.notices).len() >= 2);
    assert_eq!(
        *lock(&lone.notices),
        vec![
            (
                "lone".to_owned(),
                "warning".to_owned(),
                "Elite saved a file".to_owned()
            ),
            ("lone".to_owned(), "info".to_owned(), "No level".to_owned()),
        ]
    );
    assert!(lone.worker.push("nope", json!({})));
    assert!(lone.worker.push("marker", json!({})));
    wait_calls(&lone.loader.calls, "the marker", |c| {
        c.iter().any(|(m, _)| m == "marker")
    });
    assert!(lone.worker.answering());
}

/// 15 S55: with the Plugin activity row selected, a pushed program call and a window's call each
/// write a PLUGIN line naming the plugin by its shown name ("Lone Plugin", not the id "lone");
/// cleared, none. Fails on the old code: the line's control column was the id "lone" (and `Row` did not exist, so it does not compile there).
#[test]
fn a_ticked_plugin_row_writes_a_line_for_a_call_and_a_push_only() {
    use gremlin_core::trace::{self, Row};
    let seen = |method: &str| {
        trace::global()
            .lines()
            .iter()
            .filter(|l| {
                l.point == "PLUGIN" && l.control == "Lone Plugin" && l.detail.contains(method)
            })
            .count()
    };
    let tracer = trace::global();
    let lone = lone("plugin-row", 2000, None);

    tracer.set_row(Row::PluginActivity, false);
    assert!(lone.worker.push("row_off_push", json!({})));
    lone_call(&lone, 91, "row_off_call");
    wait_calls(&lone.loader.calls, "the cleared push", |c| {
        c.iter().any(|(m, _)| m == "row_off_push")
    });
    assert_eq!(seen("row_off"), 0);

    let was_enabled = tracer.enabled();
    tracer.set_enabled(true);
    tracer.set_row(Row::PluginActivity, true);
    assert!(lone.worker.push("row_on_push", json!({})));
    lone_call(&lone, 92, "row_on_call");
    wait_until("the push's line", || seen("row_on_push") == 1);
    wait_until("the call's line", || seen("call row_on_call") == 1);
    tracer.set_row(Row::PluginActivity, false);
    tracer.set_enabled(was_enabled);
}

/// Sends one window call to a worker by itself and waits for its answer.
fn lone_call(lone: &Lone, id: u64, method: &str) {
    let (tx, rx) = mpsc::channel::<String>();
    lone.worker.call(
        Request::new(id, method, json!({})),
        Box::new(move |reply| {
            let _ = tx.send(reply);
        }),
    );
    rx.recv_timeout(WAIT).expect("an answer within the bound");
}

/// Items 9, 15, 16: a push has the manifest's time limit: over it, the plugin is not
/// answering and takes no more pushes. Fails on the old code: no `push`.
#[test]
fn a_push_over_its_limit_stops_the_plugin() {
    let lone = lone("push-limit", 150, None);
    assert!(lone.worker.push("sleep", json!({})));
    wait_until("not answering", || !lone.worker.answering());
    assert!(lock(&lone.events)
        .iter()
        .any(|e| matches!(e, WorkerEvent::NotAnswering { step } if step == "sleep")));
    assert!(!lone.worker.push("tick", json!({})));
}

/// Items 9, 15, 16: waiting pushes coalesce: one tick; `files_changed` paths merge (capped,
/// `truncated`); an event replaces a waiting one of its kind; past the cap the oldest go.
/// Fails on the old code: there was no queue of pushes.
#[test]
fn waiting_pushes_coalesce() {
    let mut q: VecDeque<Request> = VecDeque::new();
    let r = |m: &str, a: Value| Request::new(0, m, a);
    coalesce(&mut q, r("tick", json!({})));
    coalesce(&mut q, r("tick", json!({})));
    coalesce(&mut q, r("files_changed", json!({"paths": ["a", "b"]})));
    coalesce(
        &mut q,
        r("event", json!({"kind": "running", "running": true})),
    );
    coalesce(&mut q, r("event", json!({"kind": "profile"})));
    coalesce(&mut q, r("files_changed", json!({"paths": ["b", "c"]})));
    coalesce(
        &mut q,
        r("event", json!({"kind": "running", "running": false})),
    );
    let shown: Vec<(String, Value)> = q
        .iter()
        .map(|r| (r.method.clone(), r.args.clone()))
        .collect();
    assert_eq!(
        shown,
        vec![
            ("tick".to_owned(), json!({})),
            (
                "files_changed".to_owned(),
                json!({"paths": ["a", "b", "c"]})
            ),
            ("event".to_owned(), json!({"kind": "profile"})),
            (
                "event".to_owned(),
                json!({"kind": "running", "running": false})
            ),
        ]
    );

    let many: Vec<String> = (0..250).map(|n| format!("f{n}")).collect();
    coalesce(&mut q, r("files_changed", json!({ "paths": many })));
    let merged = &q[1].args;
    assert_eq!(merged["paths"].as_array().unwrap().len(), 200);
    assert_eq!(merged["truncated"], true);

    for n in 0..40 {
        coalesce(&mut q, r(&format!("other_{n}"), json!({})));
    }
    assert_eq!(q.len(), MAX_PUSHES);
    assert_eq!(q.back().unwrap().method, "other_39");
}

/// Item 15: a watched folder: the first look is silent; a file changed outside Gremlin is
/// told as `files_changed {paths}` once two looks agree; Gremlin's own write for the plugin
/// is not told; a folder made later is watched; a plugin without `watch` hears nothing;
/// turning off stops it and the timer. Fails on the old code: there was no folder watch
/// (`watch.rs` is new) and the manifest's `watch` was ignored.
#[test]
fn a_watched_folder_tells_the_plugin_of_outside_changes_only() {
    let base = TempDir::new("watch-folder");
    let folder = base.0.join("Bindings");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("Custom.4.1.binds");
    std::fs::write(&file, b"one").unwrap();
    let later = base.0.join("Later");
    let watch_list = json!([folder.display().to_string(), later.display().to_string()]);
    let rig = rig_clocked("watch", Arc::new(VirtualClock::starting_now()), |user| {
        put_plugin_with(user, "watcher", 2000, json!({ "watch": watch_list }));
        put_plugin(user, "plain", 2000);
    });
    assert!(rig.host.turn_on("watcher").is_ok());
    assert!(rig.host.turn_on("plain").is_ok());
    assert!(lock(&rig.host.watch_timer).is_some());
    rig.host.poll_watches(); // the baseline
    rig.host.poll_watches();

    std::fs::write(&file, b"one two").unwrap();
    rig.host.poll_watches();
    flush(&rig, "watcher", "after one look");
    assert!(methods(&rig.loader.calls, "files_changed").is_empty());
    rig.host.poll_watches();
    flush(&rig, "watcher", "after two looks");
    let told = methods(&rig.loader.calls, "files_changed");
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["paths"], json!([file.display().to_string()]));

    // Gremlin writes the file for the plugin: not news.
    let bytes = std::fs::read(&file).unwrap();
    let plan = json!({"files": [{
        "path": file.display().to_string(),
        "bytes_b64": base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            b"written by gremlin, longer",
        ),
        "expectHash": super::files::sha256_hex(&bytes),
    }], "label": "Test write"});
    let answer: Value = serde_json::from_str(&super::files::apply_files(
        &rig.host,
        "watcher",
        &plan.to_string(),
    ))
    .unwrap();
    assert_eq!(answer["ok"], true, "{answer}");
    rig.host.poll_watches();
    rig.host.poll_watches();
    flush(&rig, "watcher", "after our write");
    assert_eq!(methods(&rig.loader.calls, "files_changed").len(), 1);

    // A folder that arrives later is watched.
    std::fs::create_dir_all(&later).unwrap();
    std::fs::write(later.join("new.binds"), b"x").unwrap();
    rig.host.poll_watches();
    rig.host.poll_watches();
    flush(&rig, "watcher", "after the new folder");
    flush(&rig, "plain", "plain");
    // One log for both plugins: two in all means the plugin without `watch` heard nothing.
    let told = methods(&rig.loader.calls, "files_changed");
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(
        told[1]["paths"],
        json!([later.join("new.binds").display().to_string()])
    );

    rig.host.turn_off("watcher");
    rig.host.turn_off("plain");
    rig.host.poll_watches();
    assert!(lock(&rig.host.watches).is_empty());
    assert!(lock(&rig.host.watch_timer).is_none());
}

/// Item 15: test mode watches only under the test folder, never a real folder nor one the
/// manifest also writes (the `files.rs` rule). Fails on the old code: there was no rule.
#[test]
fn test_mode_watches_only_under_the_test_folder() {
    let base = TempDir::new("watch-rule");
    let inside = base.0.join("in");
    let written = base.0.join("written");
    std::fs::create_dir_all(&written).unwrap();
    let manifest = parse_manifest(
        &json!({
            "interface": 1, "id": "w", "name": "W", "version": "1", "dll": "w.dll",
            "qml": "ui/Main.qml",
            "watch": [
                inside.display().to_string(),
                written.display().to_string(),
                "%LOCALAPPDATA%\\Frontier Developments\\Elite Dangerous\\Options\\Bindings",
            ],
            "writes": [written.display().to_string()],
        })
        .to_string(),
    )
    .unwrap();
    let folders = watch::folders_for(true, &manifest).unwrap();
    assert_eq!(folders, vec![inside]);
}

/// Item 16: a plugin listing `running` hears it once at start and at each change; listing
/// `profile` it hears another profile open; listing `devices` it hears what came and went
/// (the world's list against the one before; nothing when equal); a plugin listing none
/// hears nothing. Fails on the old code: no program event reached a plugin.
#[test]
fn listed_program_events_reach_the_plugin() {
    let rig = rig_with("events", |user| {
        put_plugin_with(
            user,
            "hearer",
            2000,
            json!({"events": ["running", "profile", "devices"]}),
        );
        put_plugin(user, "deaf", 2000);
    });
    assert!(rig.host.turn_on("hearer").is_ok());
    assert!(rig.host.turn_on("deaf").is_ok());
    flush(&rig, "hearer", "started");
    flush(&rig, "deaf", "started");
    assert_eq!(
        methods(&rig.loader.calls, "event"),
        vec![json!({"kind": "running", "running": false})]
    );

    events::on_port_event(&rig.host, PortEvent::RunningChanged);
    events::on_port_event(&rig.host, PortEvent::ProfileChanged);
    flush(&rig, "hearer", "profile");
    let throttle = "22222222-2222-4222-8222-222222222222";
    lock(&rig.world.more_devices)
        .push(json!({"guid": throttle, "name": "Throttle", "vid": 1, "pid": 2, "plugged": true}));
    rig.world.stick_gone.store(true, Ordering::SeqCst);
    rig.host.devices_changed();
    flush(&rig, "hearer", "devices");
    rig.host.devices_changed(); // nothing changed: nothing told
    flush(&rig, "hearer", "devices again");
    flush(&rig, "deaf", "deaf");

    // At least: another test's port event may reach this host too (the port is global).
    let heard = methods(&rig.loader.calls, "event");
    assert!(
        heard.iter().filter(|e| e["kind"] == "running").count() >= 2,
        "{heard:?}"
    );
    assert!(heard.contains(&json!({"kind": "profile"})), "{heard:?}");
    let devices: Vec<&Value> = heard.iter().filter(|e| e["kind"] == "devices").collect();
    assert_eq!(devices.len(), 1, "{heard:?}");
    assert_eq!(
        devices[0]["plugged"],
        json!([{"guid": throttle, "name": "Throttle", "vid": 1, "pid": 2}])
    );
    assert_eq!(devices[0]["unplugged"][0]["guid"], STICK);
    assert_eq!(rig.host.workers_hearing("devices").len(), 1);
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

/// H1: Enable after Disable waits for the old copy to stop before the new one loads, so two
/// copies never run at once. Fails on the old code: the new copy loaded at once, while the
/// old one was still inside `sleep` (not shut down yet at the second load).
#[test]
fn re_enabling_waits_for_the_old_copy_to_stop() {
    let rig = rig_with("reenable", |user| {
        put_plugin(user, "again", 2000);
    });
    assert!(rig.host.turn_on("again").is_ok());
    call_unread(&rig.host, "again", 1, "sleep");
    wait_calls(&rig.loader.calls, "the sleep", |c| {
        c.iter().any(|(m, _)| m == "sleep")
    });
    rig.host.turn_off("again");
    set_later(&rig.loader.release, Duration::from_millis(200));
    assert_eq!(rig.host.turn_on("again").map(|_| ()), Ok(()));
    // The new copy loads on its own thread, after turn_on has answered.
    wait_until("the second load", || {
        lock(&rig.loader.shut_at_load).len() == 2
    });
    assert_eq!(*lock(&rig.loader.shut_at_load), vec![false, true]);
}

/// H1: while the old copy is stuck inside the plugin, Enable is refused (nothing loads, the
/// state stays); once it has ended, Enable works. Not answering is told to the hub. Fails on
/// the old code: Enable started a second copy beside the stuck one.
#[test]
fn enable_is_refused_while_the_old_copy_is_stuck() {
    let rig = rig_with("stuck", |user| {
        put_plugin(user, "stuck", 150);
    });
    assert!(rig.host.turn_on("stuck").is_ok());
    let slept = call(&rig.host, "stuck", 1, "sleep");
    assert_eq!(slept["error"]["code"], "timeout");
    assert!(topics(&rig.world).contains(&"pluginNotAnswering".to_owned()));
    let refused = rig.host.turn_on("stuck").unwrap_err();
    assert_eq!(
        refused,
        "Plugin stuck is still busy from before. Restart Gremlin to enable it again."
    );
    assert_eq!(rig.loader.loads.load(Ordering::SeqCst), 1);
    assert_eq!(state_of(&rig.host, "stuck"), "notAnswering");
    rig.loader.release.set();
    wait_until("the old copy ended", || {
        rig.host.stopping_worker("stuck").is_none()
    });
    assert!(rig.host.turn_on("stuck").is_ok());
    // The new copy loads on its own thread, after turn_on has answered.
    wait_until("the second load", || {
        rig.loader.loads.load(Ordering::SeqCst) == 2
    });
}

/// M5: a plugin's window can't send the program's own methods. Fails on the old code: `start`
/// went through (only its characters were checked) and the plugin started a second time.
#[test]
fn a_window_cannot_send_the_programs_own_methods() {
    let rig = rig_with("own-methods", |user| {
        put_plugin(user, "own", 2000);
    });
    assert!(rig.host.turn_on("own").is_ok());
    for (request, method) in (10_u64..).zip(["start", "stop", "tick", "files_changed", "event"]) {
        let reply = call(&rig.host, "own", request, method);
        assert_eq!(reply["error"]["code"], "refused", "{method}: {reply}");
    }
    flush(&rig, "own", "after");
    assert_eq!(methods(&rig.loader.calls, "start").len(), 1);
    assert!(methods(&rig.loader.calls, "stop").is_empty());
}

/// M9: Remove waits for the plugin's thread to end before it moves the folder. Fails on the
/// old code: the folder was moved right after the stop was queued, while the plugin was still
/// inside `sleep` (not shut down).
#[test]
fn remove_waits_for_the_plugin_to_stop() {
    let rig = rig_with("remove-wait", |user| {
        put_plugin(user, "busy", 2000);
    });
    assert!(rig.host.turn_on("busy").is_ok());
    call_unread(&rig.host, "busy", 1, "sleep");
    wait_calls(&rig.loader.calls, "the sleep", |c| {
        c.iter().any(|(m, _)| m == "sleep")
    });
    *lock(&rig.world.shut) = Some(Arc::clone(&rig.loader.shut));
    set_later(&rig.loader.release, Duration::from_millis(200));
    assert!(rig.host.remove("busy").is_ok());
    assert_eq!(*lock(&rig.world.shut_at_bin), vec![true]);
}

/// M9: a folder Windows still holds is removed at the next start: the plugin leaves the list
/// now and its folder goes to the Recycle Bin when the host starts again. Fails on the old
/// code: Remove failed with the Recycle Bin's error and the plugin stayed.
#[test]
fn a_held_folder_goes_at_the_next_start() {
    let rig = rig_with("remove-held", |user| {
        put_plugin(user, "held", 2000);
    });
    rig.world.bin_refuses.store(true, Ordering::SeqCst);
    let text = rig
        .host
        .remove("held")
        .expect("Remove is put off, not refused");
    assert!(text.contains("when Gremlin next starts"), "{text}");
    assert!(rig.host.rows().iter().all(|r| r.id != "held"));
    assert!(user(&rig.dir).join("held.remove").is_file());

    rig.world.bin_refuses.store(false, Ordering::SeqCst);
    let next = PluginHost::new(HostSetup {
        shipped: rig.dir.0.join("shipped"),
        user: user(&rig.dir),
        test_mode: true,
        program_version: "2.0.2".to_owned(),
        loader: Arc::clone(&rig.loader) as Arc<dyn Loader>,
        clock: Arc::new(SystemClock),
        world: Arc::clone(&rig.world) as Arc<dyn HostWorld>,
    });
    next.start();
    assert_eq!(
        *lock(&rig.world.recycled),
        vec![user(&rig.dir).join("held")]
    );
    assert!(!user(&rig.dir).join("held.remove").exists());
    assert!(next.rows().iter().all(|r| r.id != "held"));
}

/// S62: turning on and off and a plugin's new notices are told to the notice hub with the
/// plugin's id and name (and the text). Fails on the old code: the host told the hub nothing
/// (`HostWorld` had no `event`).
#[test]
fn plugin_events_reach_the_notice_hub() {
    let rig = rig_with("hub-events", |user| {
        put_plugin(user, "told", 2000);
    });
    assert!(rig.host.turn_on("told").is_ok());
    assert_eq!(call(&rig.host, "told", 1, "noticed")["ok"], true);
    wait_until("the notices", || {
        topics(&rig.world)
            .iter()
            .filter(|t| *t == "pluginNotice")
            .count()
            == 2
    });
    rig.host.turn_off("told");
    assert_eq!(
        topics(&rig.world),
        vec![
            "pluginEnabled",
            "pluginNotice",
            "pluginNotice",
            "pluginDisabled"
        ]
    );
    let events = lock(&rig.world.events).clone();
    assert_eq!(events[0].1, json!({"id": "told", "name": "Plugin told"}));
    assert_eq!(
        events[1].1,
        json!({"id": "told", "name": "Plugin told", "text": "Elite saved a file"})
    );
}

/// M8: a plugin's file Apply runs off the caller's (window) thread and answers when done.
/// Fails on the old code: there was no `apply_files_later`; Apply ran on the window thread.
#[test]
fn file_apply_answers_from_another_thread() {
    let rig = rig_with("files-later", |user| {
        put_plugin(user, "writer", 2000);
    });
    let (tx, rx) = mpsc::channel();
    super::files::apply_files_later(
        &rig.host,
        "writer",
        "not json",
        Box::new(move |reply| {
            let _ = tx.send((std::thread::current().id(), reply));
        }),
    );
    let (thread, reply) = rx.recv_timeout(WAIT).expect("an answer");
    assert_ne!(thread, std::thread::current().id());
    assert!(reply.contains("\"ok\":false"), "{reply}");
}

/// M6: at a normal quit the calls still queued are dropped (answered, never sent), the quit
/// note is written and the plugin gets `stop` after the call it is in. Fails on the old code:
/// there was no `quit` (the thread list's stop ran every queued call first and wrote no note,
/// so a call cut short by the quit counted as a crash at the next start).
#[test]
fn a_quit_drops_queued_calls_and_notes_a_clean_quit() {
    let lone = lone("quit", 2000, None);
    lone.worker
        .call(Request::new(1, "sleep", json!({})), Box::new(|_| {}));
    wait_calls(&lone.loader.calls, "the sleep", |c| {
        c.iter().any(|(m, _)| m == "sleep")
    });
    let (tx, rx) = mpsc::channel::<String>();
    lone.worker.call(
        Request::new(2, "echo", json!({})),
        Box::new(move |reply| {
            let _ = tx.send(reply);
        }),
    );
    lone.worker.quit();
    let reply: Value = serde_json::from_str(&rx.recv_timeout(WAIT).unwrap()).unwrap();
    assert_eq!(reply["error"]["code"], "not_answering", "{reply}");
    assert!(lone._dir.0.join("lone.quit").is_file());
    lone.loader.release.set();
    wait_until("the thread ended", || lone.worker.ended());
    assert!(methods(&lone.loader.calls, "echo").is_empty());
    assert_eq!(methods(&lone.loader.calls, "stop").len(), 1);
}

/// `plugins.call` gave up: a queued call is taken out unsent; one that started runs on.
/// Fails on the old code: there was no `cancel`, so the call ran after the caller had gone.
#[test]
fn a_queued_call_can_be_cancelled_before_it_starts() {
    let lone = lone("cancel", 2000, None);
    lone.worker
        .call(Request::new(1, "sleep", json!({})), Box::new(|_| {}));
    wait_calls(&lone.loader.calls, "the sleep", |c| {
        c.iter().any(|(m, _)| m == "sleep")
    });
    let (tx, rx) = mpsc::channel::<String>();
    lone.worker.call(
        Request::new(2, "echo", json!({})),
        Box::new(move |reply| {
            let _ = tx.send(reply);
        }),
    );
    assert!(lone.worker.cancel(2));
    assert!(!lone.worker.cancel(1), "a started call runs on");
    let reply: Value = serde_json::from_str(&rx.recv_timeout(WAIT).unwrap()).unwrap();
    assert_eq!(reply["error"]["code"], "cancelled");
    lone.loader.release.set();
    assert!(lone.worker.push("marker", json!({})));
    wait_calls(&lone.loader.calls, "the marker", |c| {
        c.iter().any(|(m, _)| m == "marker")
    });
    assert!(methods(&lone.loader.calls, "echo").is_empty());
}

/// A plugin library that counts its drops (an unload).
struct Counted {
    drops: Arc<AtomicUsize>,
}

impl PluginLibrary for Counted {
    fn interface_version(&self) -> u32 {
        1
    }
    fn call(&self, request_json: &str) -> Result<String, String> {
        let request: Value = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
        Ok(json!({"id": request["id"], "ok": true, "result": {}}).to_string())
    }
    fn shutdown(&self) {}
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}

/// Loads only once released (a slow DLL start-up).
struct SlowLoader {
    release: Arc<Event>,
    drops: Arc<AtomicUsize>,
}

impl Loader for SlowLoader {
    fn load(&self, _dll: &Path) -> Result<Box<dyn PluginLibrary>, String> {
        let _ = self.release.wait_timeout(WAIT);
        Ok(Box::new(Counted {
            drops: Arc::clone(&self.drops),
        }))
    }
}

/// A worker's setup over `loader` and `clock`, its events into `events`.
fn setup_with(
    dir: &TempDir,
    timeout_ms: u64,
    loader: Arc<dyn Loader>,
    clock: Arc<dyn Clock>,
    events: &Arc<Mutex<Vec<WorkerEvent>>>,
) -> WorkerSetup {
    let told = Arc::clone(events);
    WorkerSetup {
        id: "lone".to_owned(),
        name: "Lone Plugin".to_owned(),
        dll: dir.0.join("lone.dll"),
        timeout: Duration::from_millis(timeout_ms),
        markers: dir.0.clone(),
        data_folder: dir.0.join("data"),
        test_mode: true,
        program_version: "2.0.2".to_owned(),
        loader,
        clock,
        events: Arc::new(move |_id: &str, event: WorkerEvent| lock(&told).push(event)),
        tick: None,
        notices: Arc::new(|_: &str, _: &str, _: &str| {}),
    }
}

/// A load that comes back after its time limit stays loaded (never unloaded while its own
/// start-up work may run). Fails on the old code: the late library was dropped (unloaded).
#[test]
fn a_late_load_stays_loaded() {
    let dir = TempDir::new("late-load");
    let release = Arc::new(Event::new());
    let drops = Arc::new(AtomicUsize::new(0));
    let events: Arc<Mutex<Vec<WorkerEvent>>> = Arc::default();
    let loader = Arc::new(SlowLoader {
        release: Arc::clone(&release),
        drops: Arc::clone(&drops),
    });
    let worker = Worker::start(setup_with(
        &dir,
        100,
        loader as Arc<dyn Loader>,
        Arc::new(SystemClock),
        &events,
    ))
    .unwrap();
    wait_until("not answering", || {
        lock(&events)
            .iter()
            .any(|e| matches!(e, WorkerEvent::NotAnswering { step } if step == "load"))
    });
    release.set();
    wait_until("the thread ended", || worker.ended());
    assert_eq!(drops.load(Ordering::SeqCst), 0);
}

/// The real clock, counting the timers made on it.
#[derive(Default)]
struct CountingClock {
    after: AtomicUsize,
    every: AtomicUsize,
}

impl Clock for CountingClock {
    fn now(&self) -> SystemTime {
        SystemClock.now()
    }
    fn monotonic(&self) -> Duration {
        SystemClock.monotonic()
    }
    fn sleep(&self, duration: Duration) {
        SystemClock.sleep(duration);
    }
    fn wait_timeout(&self, event: &Event, duration: Duration) -> bool {
        SystemClock.wait_timeout(event, duration)
    }
    fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle {
        self.after.fetch_add(1, Ordering::SeqCst);
        SystemClock.call_after(name, delay, f)
    }
    fn call_every(&self, name: &str, period: Duration, f: RepeatFn) -> TimerHandle {
        self.every.fetch_add(1, Ordering::SeqCst);
        SystemClock.call_every(name, period, f)
    }
}

/// The time limit is kept by one repeating timer per worker, never a timer (a thread on the
/// real clock) per call. Fails on the old code: every step made its own `call_after` timer.
#[test]
fn the_time_limit_uses_no_timer_per_call() {
    let dir = TempDir::new("limit-timer");
    let clock = Arc::new(CountingClock::default());
    let loader = Arc::new(FakeLoader::default());
    let events: Arc<Mutex<Vec<WorkerEvent>>> = Arc::default();
    let worker = Worker::start(setup_with(
        &dir,
        2000,
        Arc::clone(&loader) as Arc<dyn Loader>,
        Arc::clone(&clock) as Arc<dyn Clock>,
        &events,
    ))
    .unwrap();
    for n in 0..20 {
        assert!(worker.push(&format!("step_{n}"), json!({})));
    }
    wait_calls(&loader.calls, "the last step", |c| {
        c.iter().any(|(m, _)| m == "step_19")
    });
    assert_eq!(clock.after.load(Ordering::SeqCst), 0);
    assert_eq!(clock.every.load(Ordering::SeqCst), 1);
    worker.stop();
    wait_until("the thread ended", || worker.ended());
}

/// Gripe list 2 item 16: two waiting `devices` events merge (what came and went in both), and
/// a device that came and went again is in neither; nothing left, no event. Fails on the old
/// code: the newer event replaced the waiting one, so the first plug-in was lost.
#[test]
fn waiting_device_events_merge() {
    let mut q: VecDeque<Request> = VecDeque::new();
    let dev = |g: &str| json!({"guid": g, "name": g});
    let devices = |plugged: Vec<Value>, unplugged: Vec<Value>| {
        Request::new(
            0,
            "event",
            json!({"kind": "devices", "plugged": plugged, "unplugged": unplugged}),
        )
    };
    coalesce(&mut q, devices(vec![dev("A")], vec![]));
    coalesce(&mut q, devices(vec![dev("B")], vec![dev("C")]));
    assert_eq!(q.len(), 1);
    assert_eq!(
        q[0].args,
        json!({"kind": "devices", "plugged": [dev("A"), dev("B")], "unplugged": [dev("C")]})
    );
    coalesce(&mut q, devices(vec![dev("C")], vec![dev("A")]));
    assert_eq!(
        q[0].args,
        json!({"kind": "devices", "plugged": [dev("B")], "unplugged": []})
    );
    coalesce(&mut q, devices(vec![], vec![dev("B")]));
    assert!(q.is_empty(), "{q:?}");
}

/// 15 S16, PLG-MODE: with no mode in the request, the program's applier puts the binding in
/// the mode the main window shows, not the profile's first mode. Fails on the old code: the
/// program built its applier with `current_mode: || None` (there was no
/// `ApplyWorld::program` taking the shown mode), so the binding landed in "Default".
#[test]
fn the_programs_applier_adds_into_the_mode_the_window_shows() {
    crate::test_registry::ensure_registry();
    let mut model = ProfileModel::new();
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    model.add_mode("Landing").unwrap();
    let slot = Arc::new(OpenSlot::new(Some(model)));
    let applier = Applier::new(ApplyWorld::program(
        Arc::clone(&slot) as Arc<dyn OpenProfile>,
        Arc::new(FakeClaims::default()),
        Arc::new(|| Some("Landing".to_owned())),
    ));
    let added = applier.add("elite-dangerous", &request(5, false, keyboard()));
    assert!(added.undo, "{}", added.preview.refused);
    let guard = lock(&slot.profile);
    let model = guard.as_ref().unwrap();
    let landing = InputKey::new(STICK, InputType::JoystickButton, 5, "Landing");
    assert_eq!(model.input(&landing).map(|i| i.bindings.len()), Some(1));
    assert!(model.input(&key(5)).is_none_or(|i| i.bindings.is_empty()));
}
