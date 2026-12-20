// SPDX-License-Identifier: GPL-3.0-only

//! The plugin host over fake plugins (a `PluginLibrary` fake from core's trait) and a plain
//! open profile (`library_profiles::OpenSlot`): no DLL is loaded, no real folder is touched.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::event::InputType;
use gremlin_core::library_profiles::{OpenProfile, OpenSlot};
use gremlin_core::modules::Kind;
use gremlin_core::plugins::{file_sha256, PluginLibrary, StateFile};
use gremlin_core::profile_model::{InputKey, ProfileModel};
use gremlin_core::sync::{lock, Event};
use serde_json::{json, Value};

use super::apply::{
    Applier, ApplyWorld, ClaimPort, BUTTON_END_PROPERTY, HAT_DIRECTION_PROPERTY, LINK_PROPERTY,
    RUNNING,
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
}

impl Loader for FakeLoader {
    fn load(&self, _dll: &Path) -> Result<Box<dyn PluginLibrary>, String> {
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
}

impl HostWorld for FakeWorld {
    fn switched(&self, id: &str, name: &str, on: bool) {
        lock(&self.switched).push((id.to_owned(), name.to_owned(), on));
    }
    fn to_recycle_bin(&self, folder: &Path) -> Result<(), String> {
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

struct Desk {
    slot: Arc<OpenSlot>,
    claims: Arc<FakeClaims>,
    running: Arc<AtomicBool>,
    applier: Applier,
}

fn desk() -> Desk {
    let running = Arc::new(AtomicBool::new(false));
    let mut model = ProfileModel::new();
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let flag = Arc::clone(&running);
    model.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    let slot = Arc::new(OpenSlot::new(Some(model)));
    let claims = Arc::new(FakeClaims::default());
    let applier = Applier::new(ApplyWorld {
        open: Arc::clone(&slot) as Arc<dyn OpenProfile>,
        claims: Arc::clone(&claims) as Arc<dyn ClaimPort>,
        key_name: Arc::new(|scan, _| match scan {
            29 => "Left Control".to_owned(),
            38 => "L".to_owned(),
            other => format!("Key {other}"),
        }),
        current_mode: Arc::new(|| None),
        pane_dirty: Arc::new(|| false),
    });
    Desk {
        slot,
        claims,
        running,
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

fn children(
    model: &ProfileModel,
    k: &InputKey,
    binding: usize,
) -> Vec<gremlin_core::profile_xml::Element> {
    let root = &model.input(k).unwrap().bindings[binding].root_action;
    model
        .container(root, "actions")
        .unwrap()
        .iter()
        .map(|id| model.action(id).unwrap().clone())
        .collect()
}

/// 15 S9, S10, S16: Map to Keyboard with its modifier first, the Note and the link on the root.
/// Fails on the old code: no owner applied a plugin's request.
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
        let root = model.action(&input.bindings[0].root_action).unwrap();
        assert_eq!(prop(root, "action-label").as_deref(), Some("Landing Gear"));
        assert_eq!(
            prop(root, LINK_PROPERTY).as_deref(),
            Some("elite-dangerous:LandingGearToggle")
        );
        let kids = children(model, &key(5), 0);
        assert_eq!(kids.len(), 1);
        assert_eq!(kids[0].attribute("type"), Some("map-to-keyboard"));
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
/// output its module doesn't claim is ticked and said. Fails on the old code: neither the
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
    assert_eq!(preview.will_tick, ["vJoy 1 Hat 1", "vJoy 1 Axis 4"]);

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
    // Ticked now: the next preview has nothing to tick.
    let again = desk.applier.preview(
        "elite-dangerous",
        &request(7, false, json!([{"type": "map-to-vjoy", "vjoy": 1, "kind": "hat", "id": 1, "direction": "south"}])),
    );
    assert!(again.will_tick.is_empty());
}

/// 15 S18: beside keeps what the control does, replace takes it away; the preview says what
/// it does now. Fails on the old code: no such choice existed.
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
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2)
    });
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, true, keyboard()))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 1)
    });
}

/// 15 S9: Undo takes the plugin's change back, also a replace. Fails on the old code: there
/// was no Undo for a change made outside the pages.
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
    with_model(&desk, |m| assert!(m.input(&key(5)).is_none()));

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
/// user's own stay), Undo puts them back, and it is refused while the profile runs. Fails on
/// the old code: no `remove`.
#[test]
fn remove_takes_only_the_linked_bindings_and_undo_puts_them_back() {
    let desk = desk();
    // The user's own binding on the same input.
    {
        let mut guard = lock(&desk.slot.profile);
        guard.as_mut().unwrap().add_binding(&key(5));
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
        let root = m.action(&input.bindings[0].root_action).unwrap();
        assert_eq!(prop(root, LINK_PROPERTY), None);
    });
    assert_eq!(
        desk.applier.uses("elite-dangerous", "LandingGearToggle")["bindings"],
        json!([])
    );

    assert!(desk.applier.can_undo("elite-dangerous"));
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2)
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
