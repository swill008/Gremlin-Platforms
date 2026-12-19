// SPDX-License-Identifier: GPL-3.0-only

//! The plugin host over fake plugins (a `PluginLibrary` fake from core's trait) and a plain
//! open profile (`library_profiles::OpenSlot`): no DLL is loaded, no real folder is touched.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::SystemClock;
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
use super::{HostSetup, HostWorld, Loader, PluginHost};
use crate::profile_host::tests::TempDir;

const STICK: &str = "11111111-1111-4111-8111-111111111111";
/// The longest a test waits for an answer (a bound, not the expected time).
const WAIT: Duration = Duration::from_secs(10);

// ---- fakes --------------------------------------------------------------------------------

/// A plugin: answers `start`, `stop`, `echo`; `sleep` waits until the test lets it go.
struct FakeLib {
    version: u32,
    release: Arc<Event>,
    shut: Arc<AtomicBool>,
}

impl PluginLibrary for FakeLib {
    fn interface_version(&self) -> u32 {
        self.version
    }

    fn call(&self, request_json: &str) -> Result<String, String> {
        let request: Value = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
        let id = request["id"].as_u64().unwrap_or(0);
        if request["method"] == "sleep" {
            let _ = self.release.wait_timeout(WAIT);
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
}

impl Loader for FakeLoader {
    fn load(&self, _dll: &Path) -> Result<Box<dyn PluginLibrary>, String> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakeLib {
            version: 1,
            release: Arc::clone(&self.release),
            shut: Arc::clone(&self.shut),
        }))
    }
}

#[derive(Default)]
struct FakeWorld {
    switched: Mutex<Vec<(String, String, bool)>>,
    said: Mutex<Vec<String>>,
    recycled: Mutex<Vec<PathBuf>>,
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
}

/// A plugin folder `<user>\<id>` with its manifest, DLL and window file.
fn put_plugin(user: &Path, id: &str, timeout_ms: u64) -> PathBuf {
    let folder = user.join(id);
    std::fs::create_dir_all(folder.join("ui")).unwrap();
    let manifest = json!({
        "interface": 1, "id": id, "name": format!("Plugin {id}"), "version": "1.0.0",
        "maker": "Tests", "dll": format!("{id}.dll"), "qml": "ui/Main.qml",
        "timeoutMs": timeout_ms,
    });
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
        clock: Arc::new(SystemClock),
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

// ---- binding requests ---------------------------------------------------------------------

#[derive(Default)]
struct FakeClaims {
    claimed: Mutex<BTreeSet<(u32, &'static str, u32)>>,
}

impl ClaimPort for FakeClaims {
    fn claimed(&self, vjoy: u32, kind: Kind, id: u32) -> Option<bool> {
        (vjoy == 1).then(|| lock(&self.claimed).contains(&(vjoy, kind.name(), id)))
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
    model.add_mode("Default").unwrap();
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
