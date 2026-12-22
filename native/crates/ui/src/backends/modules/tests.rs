// SPDX-License-Identifier: GPL-3.0-only

//! The Modules page's backend against the old program's own results
//! (saved answers, kept by hand): each case's results, the events in
//! order (trace lines, `Persist ...` lines, History's calls, log lines, refused-save dialog,
//! folder index resets) and the files afterwards (real PNGs, as SHA-1 and size); the small
//! tables (CPython's set order, `OSError` classes, `Path.as_uri`); the cards' claim caches
//! over a virtual clock; the notices; and the races: an image change while a commit runs, an
//! Undo during a save, and a reader while an image is replaced.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use base64::Engine as _;
use gremlin_core::clock::VirtualClock;
use gremlin_core::module_file_io::ModuleFileDamaged;
use gremlin_core::module_pictures::{ModulePicturesOwner, PictureSrc};
use gremlin_core::module_store::ModuleHistoryPort;
use gremlin_core::modules::{self, Claim, DeviceContext, Kind, RESERVED};
use gremlin_core::notices::{Notice, Origin, Topic};
use gremlin_core::store_host::{StoreEnv, StoreHost};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use super::helpers::{encode_files, file_name};
use super::*;
use crate::backends::test_support::{hub, FakeConfig};
use crate::driver_input_window::{DeviceInfo, Key, OscItem};
use crate::module_window::{
    BuildReads, CantSend, Card, Cards, PhysicalDevice, Status, VJoyDevice, VJoyUse, Wire,
};
use crate::modules_backend::ModulesBackend;

type Events = Arc<Mutex<Vec<Value>>>;

fn posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Paths as the golden file shows them.
#[derive(Clone)]
struct Shown {
    root: String,
    ext: String,
}

impl Shown {
    /// A path as `str()`, as `repr()` writes it (backslashes doubled) and as posix.
    fn text(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (posix, tag) in [(&self.root, "<root>"), (&self.ext, "<ext>")] {
            let native = posix.replace('/', "\\");
            for form in [native.replace('\\', "\\\\"), native, posix.clone()] {
                text = text.replace(&form, tag);
            }
        }
        text.replace('\\', "/")
    }
}

fn push(events: &Events, event: Value) {
    events.lock().unwrap().push(event);
}

/// What the store asks of the app: every callback is an event, as the old program's patched ones were.
struct Env {
    events: Events,
    shown: Shown,
}

impl StoreEnv for Env {
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        push(
            &self.events,
            json!([
                "trace",
                action,
                who,
                function,
                self.shown.text(&path.to_string_lossy()),
                result
            ]),
        );
    }
    fn report_refused(&self, title: &str, text: &str) {
        // The message keeps the technical reason to the log (D-GG6-WORDS).
        assert!(
            title.contains("is damaged and can't be read, so the inputs of its device are blocked"),
            "{title}"
        );
        push(&self.events, json!(["refused", self.shown.text(text)]));
    }
    fn refresh_output(&self) -> Result<(), String> {
        // Only `HostHooks::saved` calls it (its notice is a no-op here): the "saved" moment.
        push(&self.events, json!(["saved"]));
        Ok(())
    }
    fn dirs_changed(&self) {
        push(&self.events, json!(["dirs_changed"]));
    }
    fn warn(&self, message: &str) {
        push(
            &self.events,
            json!(["log", "WARNING", self.shown.text(message)]),
        );
    }
    fn error(&self, message: &str) {
        push(
            &self.events,
            json!(["log", "ERROR", self.shown.text(message)]),
        );
    }
    fn reload_internal(&self, path: &Path) {
        push(
            &self.events,
            json!(["reload_internal", self.shown.text(&path.to_string_lossy())]),
        );
    }
    fn notify_module_files(&self) {}
    fn devices(&self) -> DeviceContext {
        DeviceContext::default()
    }
}

/// History as the golden run saw it: every call is an event.
struct History {
    root: PathBuf,
    events: Events,
    shown: Shown,
}

impl ModuleHistoryPort for History {
    fn is_module_file(&self, path: &Path) -> bool {
        let Some(folder) = path.parent() else {
            return false;
        };
        path.file_name().is_some_and(|n| n == modules::MODULE_FILE)
            && folder.parent().map(|p| posix(p).to_lowercase())
                == Some(posix(&self.root).to_lowercase())
            && !RESERVED.contains(
                &folder
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
                    .as_str(),
            )
    }
    fn text_before(&self, path: &Path) -> Option<String> {
        if !self.is_module_file(path) || !path.is_file() {
            return None;
        }
        std::fs::read_to_string(path)
            .ok()
            .map(|t| t.replace("\r\n", "\n"))
    }
    fn before_change(&self, path: &Path) {
        push(
            &self.events,
            json!([
                "history",
                "before_change",
                self.shown.text(&path.to_string_lossy())
            ]),
        );
    }
    fn note_write(&self, path: &Path, text: &str, old: Option<&str>) {
        push(
            &self.events,
            json!([
                "history",
                "note_write",
                self.shown.text(&path.to_string_lossy()),
                text,
                old
            ]),
        );
    }
    fn deleting(
        &self,
        path: &Path,
        moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        push(
            &self.events,
            json!([
                "history",
                "deleting",
                self.shown.text(&path.to_string_lossy()),
                moved_to.map(|m| self.shown.text(&m.to_string_lossy()))
            ]),
        );
        delete()
    }
}

/// The program around the page: records what the old program's patched seams recorded; the devices
/// are none, the open profile has no wires.
struct World {
    events: Events,
    shown: Shown,
    logical: PathBuf,
    /// vJoy id by module name; the state each poll reads.
    vjoy: Mutex<BTreeMap<String, i64>>,
    state: Mutex<Value>,
    running: AtomicBool,
    uid: Mutex<Option<String>>,
    /// The sticks plugged in (none unless a test plugs one in).
    plugged: Mutex<Vec<PhysicalDevice>>,
    /// Every id with a name counts as plugged in for a Save (the old program golden saved plugged-in
    /// sticks; an unplugged one keeps its stored id, D-OFFLINE-EDIT, and has its own test).
    saves_plugged: AtomicBool,
    /// The module documents the cards handed over for the picture (one per `photo_from`).
    photo_docs: Mutex<Vec<Value>>,
}

impl ModulesWorld for World {
    fn physical_devices(&self) -> Vec<PhysicalDevice> {
        self.plugged.lock().unwrap().clone()
    }
    fn vjoy_devices(&self) -> Vec<VJoyDevice> {
        Vec::new()
    }
    fn photo(&self, _name: &str, _guid: &str) -> String {
        String::new()
    }
    fn photo_from(&self, _name: &str, _guid: &str, doc: &gremlin_core::owners::Doc) -> String {
        self.photo_docs
            .lock()
            .unwrap()
            .push(Value::Object(doc.clone()));
        String::new()
    }
    fn joystick_devices(&self) -> Vec<(String, String)> {
        vec![
            (
                "Stick A".into(),
                "{AAAAAAAA-0000-4000-8000-0000000000FF}".into(),
            ),
            (
                "Twin".into(),
                "{CCCCCCCC-0000-4000-8000-0000000000C1}".into(),
            ),
        ]
    }
    fn display_name(&self, key: &str, raw: &str) -> String {
        if key == "named" {
            "My Stick".into()
        } else {
            raw.into()
        }
    }
    fn device_info(&self, _guid: &str, _name: &str) -> Option<DeviceInfo> {
        None
    }
    fn device_connected(&self, _guid: &str, _name: &str) -> bool {
        self.saves_plugged.load(Ordering::SeqCst)
    }
    fn wires(&self) -> Vec<Wire> {
        Vec::new()
    }
    fn cant_send_bindings(&self) -> Vec<CantSend> {
        Vec::new()
    }
    fn vjoy_uses(&self, _vjoys: &[(i64, String)]) -> Vec<VJoyUse> {
        Vec::new()
    }
    fn vjoy_in_use_elsewhere(&self, _id: i64) -> bool {
        false
    }
    fn profile_id(&self) -> u64 {
        7
    }
    fn runtime_active(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    fn resolve_vjoy_id(&self, name: &str, _guid: &str) -> i64 {
        self.vjoy.lock().unwrap().get(name).copied().unwrap_or(0)
    }
    fn vjoy_state(&self, _vjoy_id: i64, _claim: &Claim) -> Value {
        self.state.lock().unwrap().clone()
    }
    fn dest_last_change(&self, prev: &Value, snap: &Value) -> Option<(String, i64)> {
        (prev != snap).then(|| ("button".to_owned(), 3))
    }
    fn last_from_hid(&self, _direction: &str) -> bool {
        false
    }
    fn axis_short(&self, number: i64) -> String {
        format!("A{number}")
    }
    fn osc_address(&self, _kind: &str, _hid: i64) -> String {
        "/fire".into()
    }
    fn osc_uid_of(&self, _kind: Kind, _number: u32) -> Option<String> {
        self.uid.lock().unwrap().clone()
    }
    fn osc_items(&self) -> Vec<OscItem> {
        Vec::new()
    }
    fn keyboard_listed(&self) -> Vec<Key> {
        Vec::new()
    }
    fn key_from_code(&self, _scan: i64, _extended: bool) -> Option<Key> {
        None
    }
    fn typing_in_a_text_box(&self) -> bool {
        false
    }
    fn persist_log(&self, line: &str) {
        push(&self.events, json!(["plog", self.shown.text(line)]));
    }
    fn config_changed(&self) {}
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        push(
            &self.events,
            json!([
                "trace",
                action,
                who,
                function,
                self.shown.text(&path.to_string_lossy()),
                result
            ]),
        );
    }
    fn report_refused(&self, error: &ModuleFileDamaged) {
        push(
            &self.events,
            json!(["refused", self.shown.text(&error.path.to_string_lossy())]),
        );
    }
    fn slot_overflow(&self, _value: &str, _past_64_bits: bool) {}
    fn split_ratio(&self, old: f64) -> f64 {
        old
    }
    fn save_split(&self, _ratio: f64) -> Result<(), String> {
        Ok(())
    }
    fn logical_file(&self) -> PathBuf {
        self.logical.clone()
    }
    fn store_call(&self, _name: &str, _args: &[&str]) -> Value {
        Value::Null
    }
}

/// A temporary modules folder with its sibling `ext/` folder.
struct Rig {
    top: PathBuf,
    root: PathBuf,
    events: Events,
    shown: Shown,
    host: Arc<StoreHost>,
    backend: Arc<RustModulesBackend>,
    world: Arc<World>,
    clock: Arc<VirtualClock>,
    config: Arc<FakeConfig>,
}

impl Rig {
    fn new(name: &str) -> Self {
        let made = std::env::temp_dir().join(format!("gp-modules-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&made);
        std::fs::create_dir_all(made.join("modules")).unwrap();
        std::fs::create_dir_all(made.join("ext")).unwrap();
        let top = std::fs::canonicalize(&made).unwrap();
        let top = PathBuf::from(top.to_string_lossy().trim_start_matches(r"\\?\"));
        let root = top.join("modules");
        let shown = Shown {
            root: posix(&root),
            ext: posix(&top.join("ext")),
        };
        let events: Events = Arc::default();
        let clock = Arc::new(VirtualClock::starting_now());
        let host = Arc::new(StoreHost::new(
            root.clone(),
            Arc::new(History {
                root: root.clone(),
                events: Arc::clone(&events),
                shown: shown.clone(),
            }),
            clock.clone(),
            Arc::new(Env {
                events: Arc::clone(&events),
                shown: shown.clone(),
            }),
        ));
        let world = Arc::new(World {
            events: Arc::clone(&events),
            shown: shown.clone(),
            logical: root.join("Logical Device").join("module.json"),
            vjoy: Mutex::default(),
            state: Mutex::new(json!({})),
            running: AtomicBool::new(false),
            uid: Mutex::new(None),
            plugged: Mutex::default(),
            saves_plugged: AtomicBool::new(false),
            photo_docs: Mutex::default(),
        });
        let config = FakeConfig::with(
            &status_options()
                .iter()
                .map(|o| ((SECTION, GROUP, o.name), o.data_type, o.initial.clone()))
                .collect::<Vec<_>>(),
        );
        let backend = Arc::new(RustModulesBackend::new(
            host.clone(),
            config.clone(),
            world.clone(),
            clock.clone(),
        ));
        Rig {
            top,
            root,
            events,
            shown,
            host,
            backend,
            world,
            clock,
            config,
        }
    }

    fn write(&self, rel: &str, data: &[u8]) {
        let path = if rel.starts_with("ext/") {
            self.top.join(rel)
        } else {
            self.root.join(rel)
        };
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }

    fn doc(&self, rel: &str) -> Value {
        serde_json::from_slice(&std::fs::read(self.root.join(rel)).unwrap()).unwrap()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

fn fill(value: &Value, names: &[(&str, &str)]) -> Value {
    match value {
        Value::String(s) => {
            let mut text = s.clone();
            for (key, with) in names {
                text = text.replace(&format!("{{{key}}}"), with);
            }
            Value::String(text)
        }
        Value::Array(items) => Value::Array(items.iter().map(|v| fill(v, names)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), fill(v, names)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn bytes_of(blob: &Value) -> Vec<u8> {
    hex::decode(blob["hex"].as_str().unwrap()).unwrap()
}

fn tree(top: &Path) -> serde_json::Map<String, Value> {
    fn walk(dir: &Path, top: &Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let rel = posix(path.strip_prefix(top).unwrap());
            if path.is_dir() {
                out.push((rel, "<dir>".to_owned()));
                walk(&path, top, out);
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
            let data = std::fs::read(&path).unwrap();
            let text = if name.ends_with(".png") || name.ends_with(".jpg") || !name.contains('.') {
                let sum = Sha1::digest(&data);
                format!("sha1:{}:{}", &hex::encode(sum)[..16], data.len())
            } else {
                String::from_utf8(data).unwrap()
            };
            out.push((rel, text));
        }
    }
    let mut found = Vec::new();
    walk(top, top, &mut found);
    found.sort_by_key(|(rel, _)| rel.to_lowercase());
    found.into_iter().map(|(k, v)| (k, json!(v))).collect()
}

fn s(op: &Value, i: usize) -> &str {
    op[i].as_str().unwrap()
}

/// A state with its files as the page carries them (base64 text).
fn state_of(state: &Value) -> Value {
    let mut state = state.clone();
    let files: BTreeMap<String, Vec<u8>> = state["files"]
        .as_object()
        .map(|f| f.iter().map(|(k, v)| (k.clone(), bytes_of(v))).collect())
        .unwrap_or_default();
    state["files"] = encode_files(&files);
    state
}

fn card_of(row: &Value) -> Card {
    let text = |k: &str| row[k].as_str().unwrap().to_owned();
    Card {
        slug: text("slug"),
        name: text("name"),
        raw_name: text("raw_name"),
        guid: text("guid"),
        direction: text("direction"),
        ..Card::default()
    }
}

/// One op of a case, as the generator's do runs it.
fn run_op(rig: &Rig, op: &Value, kept: &mut BTreeMap<String, Value>) -> Value {
    let be = &rig.backend;
    let shown = |text: &str| json!(rig.shown.text(text));
    match s(op, 0) {
        "card_key" => json!(be.card_key(s(op, 1))),
        "module_exists" => json!(be.module_exists(s(op, 1), s(op, 2))),
        "module_damage" => shown(&be.module_damage(s(op, 1), s(op, 2))),
        "claimed_counts" => {
            let (b, a, h) = be.claimed_counts(s(op, 1), s(op, 2));
            json!([b, a, h])
        }
        "old_card_key" => json!(be.old_card_key(s(op, 1))),
        "has_image" => json!(be.has_image(&card_of(&op[1]))),
        "image_state" => be.image_state(s(op, 1), s(op, 2)),
        "logical_picture" => be.logical_picture(),
        "keep" => {
            let value = be.logical_picture();
            kept.insert(s(op, 2).to_owned(), value.clone());
            value
        }
        "put_image_state" => match be.put_image_state(&state_of(&op[1])) {
            Ok(()) => json!(""),
            Err(error) => shown(&error),
        },
        "put_logical_picture" => {
            let state = op[1]
                .get("$keep")
                .map_or_else(|| op[1].clone(), |k| kept[k.as_str().unwrap()].clone());
            match be.put_logical_picture(&state) {
                Ok(()) => json!(""),
                Err(error) => shown(&error),
            }
        }
        "local_file" => json!(be.local_file(s(op, 1))),
        "set_device_image" => json!(be.set_device_image(s(op, 1), s(op, 2), s(op, 3))),
        "remove_device_image" => json!(be.remove_device_image(s(op, 1), s(op, 2))),
        "logical_damaged" => json!(be.logical_damaged()),
        "logical_has_photo" => json!(be.logical_has_photo()),
        "set_logical_image" => json!(be.set_logical_image(s(op, 1))),
        "remove_logical_image" => json!(be.remove_logical_image()),
        "view_doc" => Value::Object(be.view_doc(s(op, 1), s(op, 2))),
        "save_view" => be
            .save_view(s(op, 1), s(op, 2), s(op, 3))
            .map_or(Value::Null, |p| shown(&p)),
        "claim_path" => match be.claim_path(s(op, 1), s(op, 2)) {
            Ok(path) => json!([rig.shown.text(&path), ""]),
            Err(error) => json!([null, rig.shown.text(&error)]),
        },
        "write_claim" => be
            .write_claim(&op[1])
            .map_or(Value::Null, |(doc, size)| json!([doc, size])),
        "open_module" => Value::Object(be.open_module(s(op, 1), s(op, 2))),
        "read_doc" => be.read_doc(s(op, 1), s(op, 2)).unwrap_or(Value::Null),
        "module_stamp" => {
            let (path, stamp) = be.module_stamp(s(op, 1), s(op, 2));
            json!([rig.shown.text(&path), stamp.map(|(_, size)| size)])
        }
        "begin_edit" => {
            rig.host.begin_edit(s(op, 1), s(op, 2), "setup").unwrap();
            json!(true)
        }
        "stage" => json!(rig
            .host
            .stage_picture(
                s(op, 1),
                s(op, 2),
                &PictureSrc::Path(PathBuf::from(s(op, 3))),
                s(op, 4),
                "setup"
            )
            .unwrap()),
        "store_call" => {
            let args: Vec<&str> = (2..op.as_array().unwrap().len())
                .map(|i| s(op, i))
                .collect();
            match be.store_call(s(op, 1), &args) {
                Value::String(text) => shown(&text),
                other => other,
            }
        }
        other => panic!("op {other}"),
    }
}

fn expected() -> Value {
    serde_json::from_str(include_str!("testdata/expected.json")).unwrap()
}

/// A value's text with each new background layer's random id (`d_bg` and 12 hex digits)
/// blanked: the old program and Rust each make their own.
fn same(value: &Value) -> String {
    let text = value.to_string();
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("d_bg") {
        out.push_str(&rest[..at + 4]);
        let tail = &rest[at + 4..];
        let hexes = tail.chars().take_while(char::is_ascii_hexdigit).count();
        if hexes >= 12 {
            out.push_str("<id>");
            rest = &tail[12..];
        } else {
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

#[test]
fn every_case_ends_as_the_python_page_backend_ended_it() {
    let golden = expected();
    let cases = golden["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    for case in cases {
        let name = case["name"].as_str().unwrap().to_owned();
        let rig = Rig::new(&name[..name.len().min(24)]);
        let names = [
            ("EXT", rig.shown.ext.as_str()),
            ("ROOT", rig.shown.root.as_str()),
        ];
        for (rel, data) in fill(&case["setup"], &names).as_object().unwrap() {
            match data {
                Value::String(text) => rig.write(rel, text.as_bytes()),
                blob => rig.write(rel, &bytes_of(blob)),
            }
        }
        // The two cases that save a claim ran for plugged-in sticks (D-OFFLINE-EDIT).
        rig.world.saves_plugged.store(
            matches!(
                name.as_str(),
                "claim_saves" | "claim_save_through_an_open_edit"
            ),
            Ordering::SeqCst,
        );
        let ops = fill(&case["ops"], &names);
        let mut kept = BTreeMap::new();
        let mut results = Vec::new();
        for op in ops.as_array().unwrap() {
            results.push(run_op(&rig, op, &mut kept));
        }
        assert_eq!(
            same(&Value::Array(results)),
            same(&case["results"]),
            "{name}: results"
        );
        assert_eq!(
            same(&Value::Array(rig.events.lock().unwrap().clone())),
            same(&case["events"]),
            "{name}: events"
        );
        assert_eq!(
            same(&Value::Object(tree(&rig.top))),
            same(&case["tree"]),
            "{name}: files"
        );
    }
}

#[test]
fn the_set_order_is_the_one_cpython_iterates_in() {
    for case in expected()["set_order"].as_array().unwrap() {
        let keys: Vec<i64> = case["keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_i64().unwrap_or_else(|| k.as_u64().unwrap() as i64))
            .collect();
        let want: Vec<i64> = case["out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_i64().unwrap_or_else(|| k.as_u64().unwrap() as i64))
            .collect();
        assert_eq!(py_int_set_order(&keys), want, "keys {keys:?}");
    }
}

#[test]
fn windows_errors_are_the_words_for_the_kinds_python_raises() {
    for case in expected()["os_error_repr"].as_array().unwrap() {
        let code = case["winerror"].as_i64().unwrap() as i32;
        let text = os_error_words(&io::Error::from_raw_os_error(code));
        let what = match case["cls"].as_str().unwrap() {
            "FileNotFoundError" => "file not found",
            "PermissionError" => "no permission",
            "FileExistsError" => "already exists",
            "NotADirectoryError" => "not a folder",
            "OSError" => "system error",
            other => panic!("no words for {other}"),
        };
        let want = format!("{what}: ");
        assert!(text.starts_with(&want), "{code}: {text}");
    }
    assert_eq!(
        os_error_words(&io::Error::from_raw_os_error(5)),
        "no permission: Access is denied"
    );
}

#[test]
fn a_path_is_a_file_uri_as_python_writes_it() {
    for case in expected()["as_uri"].as_array().unwrap() {
        assert_eq!(
            as_uri(Path::new(case["path"].as_str().unwrap())),
            case["uri"].as_str().unwrap()
        );
    }
}

// ---- the page's options, devices and claim caches --------------------------------------------

#[test]
fn the_card_layout_options_read_their_defaults_and_write_through() {
    let rig = Rig::new("options");
    let st: &dyn Status = rig.backend.as_ref();
    assert_eq!(st.value("show-stubs"), json!(true));
    assert_eq!(st.value("split-ratio"), json!(0.5));
    assert_eq!(st.value("split-mode"), json!("none"));
    st.write("card-order", json!("b,a"));
    st.write("compact-view", json!(true));
    assert_eq!(st.value("card-order"), json!("b,a"));
    assert_eq!(st.value("compact-view"), json!(true));
    assert_eq!(rig.config.set_count(), 2);
    // An option nobody registered reads its default and refuses a write (it is logged).
    let bare = RustModulesBackend::new(
        rig.host.clone(),
        FakeConfig::with(&[]),
        rig.world.clone(),
        rig.clock.clone(),
    );
    assert_eq!(Status::value(&bare, "show-stubs"), json!(true));
    Status::write(&bare, "show-stubs", json!(false));
    assert_eq!(Status::value(&bare, "show-stubs"), json!(true));
    assert_eq!(status_options().len(), 10);
    // Show disconnected is on until the user turns it off (03 S96).
    assert_eq!(st.value("show-disconnected"), json!(true));
}

#[test]
fn a_shown_name_is_the_users_when_the_device_has_one() {
    let rig = Rig::new("shown");
    assert_eq!(rig.backend.shown("named", "Raw"), "My Stick");
    assert_eq!(rig.backend.shown("other", "Raw"), "Raw");
    assert_eq!(rig.backend.shown("", "Raw"), "Raw");
}

#[test]
fn a_replugged_stick_keeps_the_id_it_now_has() {
    let rig = Rig::new("same");
    let be = rig.backend.as_ref();
    // The same id in another spelling: kept as given.
    assert_eq!(
        be.same_device(
            "aaaaaaaa-0000-4000-8000-000000000001",
            "{AAAAAAAA-0000-4000-8000-000000000001}",
            "Stick A"
        ),
        Some("{AAAAAAAA-0000-4000-8000-000000000001}".to_owned())
    );
    // Another id, the same name among the plugged-in sticks: the new id.
    assert_eq!(
        be.same_device(
            "AAAAAAAA-0000-4000-8000-0000000000FF",
            "{AAAAAAAA-0000-4000-8000-000000000001}",
            "Stick A"
        ),
        Some("{AAAAAAAA-0000-4000-8000-0000000000FF}".to_owned())
    );
    assert_eq!(
        be.same_device(
            "AAAAAAAA-0000-4000-8000-0000000000FF",
            "{AAAAAAAA-0000-4000-8000-000000000001}",
            ""
        ),
        None
    );
    assert_eq!(
        be.same_device(
            "AAAAAAAA-0000-4000-8000-0000000000FF",
            "{AAAAAAAA-0000-4000-8000-000000000001}",
            "Other"
        ),
        None
    );
    assert_eq!(
        be.same_device(
            "EEEEEEEE-0000-4000-8000-0000000000EE",
            "{AAAAAAAA-0000-4000-8000-000000000001}",
            "Stick A"
        ),
        None
    );
}

#[test]
fn an_input_cards_claim_is_read_again_only_when_its_file_changed() {
    let rig = Rig::new("source");
    let guid = "{AAAAAAAA-0000-4000-8000-000000000001}";
    let doc = |friendly: &str| {
        json!({"kind": "control.hardware", "device": "Stick A", "boundGuidLocal": guid,
               "claim": {"buttons": [1], "friendly": {"button:1": friendly}}})
        .to_string()
    };
    rig.write("Stick A/module.json", doc("Fire").as_bytes());
    rig.write(
        "Stick A/device.json",
        br#"{"format": 1, "id": "AAAAAAAA-0000-4000-8000-000000000001", "name": "Stick A"}"#,
    );
    let ask = |model| {
        rig.backend
            .source_friendly(model, "stick_a", "Stick A", guid, "button", 1)
    };
    rig.events.lock().unwrap().clear();
    assert_eq!(ask(1), "Fire");
    let reads = |rig: &Rig| {
        rig.events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| e[0] == "plog")
            .count()
    };
    assert_eq!(reads(&rig), 1);
    // Within half a second: from the cache, even though the file changed.
    rig.write("Stick A/module.json", doc("Shoot").as_bytes());
    assert_eq!(ask(1), "Fire");
    assert_eq!(reads(&rig), 1);
    // Later: the stamp changed, so it is read again.
    rig.clock.step(Duration::from_millis(600));
    assert_eq!(ask(1), "Shoot");
    assert_eq!(reads(&rig), 2);
    // Later again with no change of the file: the cached claim, no read.
    rig.clock.step(Duration::from_millis(600));
    assert_eq!(ask(1), "Shoot");
    assert_eq!(reads(&rig), 2);
    // Another model has its own cache; clearing drops this one's.
    assert_eq!(ask(2), "Shoot");
    assert_eq!(reads(&rig), 3);
    rig.backend.clear_claims(1);
    rig.clock.step(Duration::from_millis(100));
    assert_eq!(ask(1), "Shoot");
    assert_eq!(reads(&rig), 4);
    // An OSC claim keeps names by uid.
    rig.write(
        "Stick A/module.json",
        json!({"claim": {"buttons": [1], "friendly": {"osc:u1": " Go "}}})
            .to_string()
            .as_bytes(),
    );
    *rig.world.uid.lock().unwrap() = Some("u1".into());
    assert_eq!(ask(3), "Go");
    // A missing file reads as no claim.
    assert_eq!(
        rig.backend
            .source_friendly(3, "gone", "Nobody", "", "button", 1),
        ""
    );
}

#[test]
fn output_cards_report_the_last_change_only_while_a_profile_runs() {
    let rig = Rig::new("dest");
    rig.write(
        "vJoy 1/module.json",
        json!({"kind": "control.hardware", "device": "vJoy 1", "direction": "dest",
               "claim": {"buttons": [3], "friendly": {"button:3": "Trigger"}}})
        .to_string()
        .as_bytes(),
    );
    rig.world.vjoy.lock().unwrap().insert("vJoy 1".into(), 1);
    rig.world.vjoy.lock().unwrap().insert("vJoy 2".into(), 0);
    let rows = vec![
        ("vjoy_1".to_owned(), "vJoy 1".to_owned(), String::new()),
        ("vjoy_2".to_owned(), "vJoy 2".to_owned(), String::new()),
    ];
    // Not running: nothing, and the snapshot is forgotten.
    assert!(rig.backend.dest_poll(1, &rows).is_empty());
    rig.world.running.store(true, Ordering::SeqCst);
    *rig.world.state.lock().unwrap() = json!({"b": 1});
    let first = rig.backend.dest_poll(1, &rows);
    assert_eq!(
        first,
        vec![(
            "vjoy_1".to_owned(),
            "button".to_owned(),
            3,
            "Trigger".to_owned()
        )]
    );
    // Nothing changed since.
    assert!(rig.backend.dest_poll(1, &rows).is_empty());
    *rig.world.state.lock().unwrap() = json!({"b": 0});
    assert_eq!(rig.backend.dest_poll(1, &rows).len(), 1);
    // A reload (clear) reads the module again; another model has its own snapshots.
    rig.backend.clear_claims(1);
    assert_eq!(rig.backend.dest_poll(2, &rows).len(), 1);
}

#[test]
fn the_pages_notices_reach_the_models_on_the_main_thread() {
    struct Sink(Mutex<Vec<(i32, String)>>);
    impl ModulesSink for Sink {
        fn notice(&self, class: i32, kind: &str) {
            self.0.lock().unwrap().push((class, kind.to_owned()));
        }
    }
    let (hub, main) = hub();
    let sink = Arc::new(Sink(Mutex::default()));
    let made = RustModulesBackend::follow(hub.as_ref(), sink.clone());
    assert_eq!(made.len(), 7);
    let send = |topic: Topic| {
        hub.send(Notice::Plain(topic), Origin::Rust);
        main.run_pending();
    };
    send(Topic::ProfileChanged);
    send(Topic::ModuleFilesChanged);
    send(Topic::CantSendChanged);
    send(Topic::ConfigChanged);
    send(Topic::BindingsChanged);
    send(Topic::DeviceNamesChanged);
    send(Topic::LogicalDeviceReloaded);
    assert_eq!(
        sink.0.lock().unwrap().clone(),
        [
            (0, "profile"),
            (0, "files"),
            (2, "files"),
            (0, "cantsend"),
            (0, "config"),
            (0, "bindings"),
            (0, "names"),
            (0, "logical"),
        ]
        .iter()
        .map(|(c, k)| (*c, (*k).to_owned()))
        .collect::<Vec<_>>()
    );
    // From another thread: still delivered, on the main thread's turn.
    let from = Arc::clone(&hub);
    thread::spawn(move || from.send(Notice::Plain(Topic::ProfileChanged), Origin::Rust))
        .join()
        .unwrap();
    main.run_pending();
    assert_eq!(sink.0.lock().unwrap().len(), 9);
    for id in made {
        hub.unsubscribe(id);
    }
}

#[test]
fn installing_replaces_the_models_backend() {
    let rig = Rig::new("install");
    install(rig.backend.clone());
    let got = crate::modules_backend::backend().expect("installed");
    assert_eq!(got.profile_id(), 7);
    assert_eq!(got.axis_short(2), "A2");
    assert_eq!(
        got.osc_address("{A7C3E91B-4D2F-4E18-9B06-2F8C1D5A6E70}", "button", 1),
        "/fire"
    );
    assert_eq!(
        got.osc_address("{AAAAAAAA-0000-4000-8000-000000000001}", "button", 1),
        ""
    );
}

#[test]
fn the_status_options_register_in_pythons_order() {
    let names: Vec<&str> = status_options().iter().map(|o| o.name).collect();
    assert_eq!(
        names,
        [
            "hidden-slugs",
            "show-stubs",
            "card-order",
            "compact-view",
            "show-disconnected",
            "split-mode",
            "split-ratio",
            "card-stacks",
            "card-sizes",
            "kept-stubs"
        ]
    );
}

// ---- the store's photo and image writers (MOD-PICS-LEFT) ---------------------------------------

#[test]
fn the_device_photo_layer_is_made_fitted_and_replaced_as_python_does() {
    let golden = expected();
    let rig = Rig::new("photo");
    rig.write("Stick A/pictures/a.png", &bytes_of(&golden["photo_blob"]));
    let folder = rig.root.join("Stick A");
    for case in golden["set_device_photo"].as_array().unwrap() {
        let mut doc = case["doc"].as_object().unwrap().clone();
        rig.host
            .set_device_photo(&mut doc, case["ref"].as_str().unwrap(), Some(&folder));
        assert_eq!(
            same(&Value::Object(doc)),
            same(&case["out"]),
            "{}",
            case["doc"]
        );
    }
}

#[test]
fn the_shown_photo_is_the_image_then_the_background_then_the_bottom_picture() {
    let rig = Rig::new("shown-photo");
    for case in expected()["shown_photo_ref"].as_array().unwrap() {
        let exists: Vec<String> = case["exists"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_owned())
            .collect();
        let shown = rig
            .host
            .shown_photo_ref(&case["doc"], &|r| exists.iter().any(|e| e == r));
        assert_eq!(json!(shown), case["out"], "{}", case["doc"]);
    }
}

#[test]
fn a_picture_is_fitted_in_its_box_and_a_device_image_is_named_as_python_does() {
    let golden = expected();
    for case in golden["fit_in_box"].as_array().unwrap() {
        let b: Vec<f64> = case["box"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let (w, h) = (case["w"].as_f64().unwrap(), case["h"].as_f64().unwrap());
        let got = gremlin_core::module_pictures::fit_in_box((b[0], b[1], b[2], b[3]), w, h);
        let want: Vec<f64> = case["out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        assert_eq!(vec![got.0, got.1, got.2, got.3], want, "{case}");
    }
    for case in golden["device_image_name"].as_array().unwrap() {
        assert_eq!(
            gremlin_core::module_pictures::device_image_name(case["src"].as_str().unwrap()),
            case["out"].as_str().unwrap(),
            "{case}"
        );
    }
}

// ---- races ------------------------------------------------------------------------------------

const A: &str = "Stick A";
const A_GUID: &str = "{AAAAAAAA-0000-4000-8000-000000000001}";

fn race_rig(name: &str) -> Rig {
    let rig = Rig::new(name);
    rig.write(
        "Stick A/device.json",
        br#"{"format": 1, "id": "AAAAAAAA-0000-4000-8000-000000000001", "name": "Stick A"}"#,
    );
    rig.write(
        "Stick A/module.json",
        json!({"kind": "control.hardware", "device": "Stick A",
               "boundGuidLocal": "AAAAAAAA-0000-4000-8000-000000000001", "nodes": []})
        .to_string()
        .as_bytes(),
    );
    rig.write("ext/one.png", &png(3, 2, 1));
    rig.write("ext/two.png", &png(3, 2, 2));
    rig
}

fn png(width: u32, height: u32, seed: u8) -> Vec<u8> {
    fn chunk(kind: &[u8], body: &[u8]) -> Vec<u8> {
        let mut crc_in = kind.to_vec();
        crc_in.extend_from_slice(body);
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
        out
    }
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for byte in data {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    // Stored (uncompressed) deflate blocks keep this free of a compressor.
    let mut raw = Vec::new();
    for y in 0..height {
        raw.push(0);
        for x in 0..width * 3 {
            raw.push(seed.wrapping_mul(7).wrapping_add((x * 3 + y * 5) as u8));
        }
    }
    let mut z = vec![0x78, 0x01, 0x01];
    z.extend_from_slice(&(raw.len() as u16).to_le_bytes());
    z.extend_from_slice(&(!(raw.len() as u16)).to_le_bytes());
    z.extend_from_slice(&raw);
    let (mut a, mut b) = (1u32, 0u32);
    for byte in &raw {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(chunk(b"IHDR", &ihdr));
    out.extend(chunk(b"IDAT", &z));
    out.extend(chunk(b"IEND", &[]));
    out
}

fn claim_args(rig: &Rig, buttons: &[i64]) -> Value {
    json!({
        "name": A, "guid": A_GUID, "path": posix(&rig.root.join("Stick A").join("module.json")),
        "photo": "", "remove_image": false, "direction": "source", "keyboard": false,
        "input": {"buttons": buttons, "axes": [], "hats": [], "keys": [],
                  "edited": [], "claimed_keys": []}
    })
}

/// What the module file and the pictures folder hold at the end of a race: the file reads
/// as one whole document, and the Device Image it names (if any) is there and is the only
/// picture.
fn assert_consistent(rig: &Rig) -> Value {
    let doc = rig.doc("Stick A/module.json");
    let pictures = rig.root.join("Stick A").join("pictures");
    let files: Vec<String> = std::fs::read_dir(&pictures)
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| file_name(&e.path())))
                .collect()
        })
        .unwrap_or_default();
    match doc.get("deviceImage").and_then(Value::as_str) {
        Some(reference) => {
            let name = reference.rsplit('/').next().unwrap().to_owned();
            assert!(
                files.contains(&name),
                "image {reference} missing from {files:?}"
            );
            assert_eq!(files.len(), 1, "stray pictures {files:?}");
        }
        None => assert!(files.is_empty(), "pictures without a reference: {files:?}"),
    }
    doc
}

#[test]
fn an_image_change_while_a_commit_runs_loses_neither() {
    for round in 0..8 {
        let rig = race_rig(&format!("commit{round}"));
        rig.events.lock().unwrap().clear();
        let one = posix(&rig.top.join("ext/one.png"));
        let two = posix(&rig.top.join("ext/two.png"));
        // Module Setup's edit is open; its Save commits while Home changes the card's image.
        rig.host.begin_edit(A, A_GUID, SETUP_EDIT).unwrap();
        let saved = Arc::new(AtomicUsize::new(0));
        let image = {
            let be = rig.backend.clone();
            let (one, two) = (one.clone(), two.clone());
            thread::spawn(move || {
                for n in 0..30 {
                    be.set_device_image(A, A_GUID, if n % 2 == 0 { &one } else { &two });
                    if n % 3 == 2 {
                        be.remove_device_image(A, A_GUID);
                    }
                }
            })
        };
        let save = {
            let be = rig.backend.clone();
            let args = claim_args(&rig, &[1, 2]);
            let saved = Arc::clone(&saved);
            thread::spawn(move || {
                let done = be.write_claim(&args);
                saved.fetch_add(usize::from(done.is_some()), Ordering::SeqCst);
                // Later saves (no edit left) while the image still changes.
                for _ in 0..10 {
                    let done = be.write_claim(&args);
                    saved.fetch_add(usize::from(done.is_some()), Ordering::SeqCst);
                }
            })
        };
        image.join().unwrap();
        save.join().unwrap();
        assert_eq!(saved.load(Ordering::SeqCst), 11, "every save was written");
        let doc = assert_consistent(&rig);
        assert_eq!(doc["claim"]["buttons"], json!([1, 2]), "the claim survived");
    }
}

#[test]
fn an_undo_during_a_save_loses_neither_the_claim_nor_the_image() {
    for round in 0..8 {
        let rig = race_rig(&format!("undo{round}"));
        let one = posix(&rig.top.join("ext/one.png"));
        assert!(rig.backend.set_device_image(A, A_GUID, &one));
        let with = rig.backend.image_state(A, A_GUID);
        assert!(rig.backend.remove_device_image(A, A_GUID));
        let without = rig.backend.image_state(A, A_GUID);
        let undo = {
            let be = rig.backend.clone();
            thread::spawn(move || {
                for n in 0..40 {
                    let state = if n % 2 == 0 { &with } else { &without };
                    be.put_image_state(state).unwrap();
                }
            })
        };
        let save = {
            let be = rig.backend.clone();
            let args = claim_args(&rig, &[1, 2, 3]);
            thread::spawn(move || {
                for _ in 0..40 {
                    be.write_claim(&args).unwrap();
                }
            })
        };
        undo.join().unwrap();
        save.join().unwrap();
        // 40 states ran: the last is `without`.
        let doc = assert_consistent(&rig);
        assert!(doc.get("deviceImage").is_none(), "the last Undo step won");
        assert_eq!(
            doc["claim"]["buttons"],
            json!([1, 2, 3]),
            "the save survived the Undo"
        );
    }
}

#[test]
fn a_reader_of_the_card_image_sees_a_whole_state_while_it_is_replaced() {
    let rig = race_rig("reader");
    let (one, two) = (
        posix(&rig.top.join("ext/one.png")),
        posix(&rig.top.join("ext/two.png")),
    );
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let be = rig.backend.clone();
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            let mut seen = 0;
            while !stop.load(Ordering::SeqCst) {
                let state = be.image_state(A, A_GUID);
                // A reference is never half-written; its file, when read, is a whole PNG.
                let reference = state["ref"].as_str().unwrap();
                assert!(reference.is_empty() || reference.starts_with("pictures/device-image"));
                for data in state["files"].as_object().unwrap().values() {
                    let bytes = base64::engine::general_purpose::STANDARD
                        .decode(data.as_str().unwrap())
                        .unwrap();
                    assert!(bytes.starts_with(b"\x89PNG"), "a whole picture");
                }
                be.has_image(&Card {
                    slug: "stick_a".into(),
                    name: A.into(),
                    raw_name: A.into(),
                    guid: A_GUID.into(),
                    ..Card::default()
                });
                seen += 1;
            }
            seen
        })
    };
    for n in 0..40 {
        rig.backend
            .set_device_image(A, A_GUID, if n % 2 == 0 { &one } else { &two });
    }
    stop.store(true, Ordering::SeqCst);
    assert!(reader.join().unwrap() > 0);
    assert_consistent(&rig);
}

// ---- the devices seen before (03 S96) -------------------------------------------------------

/// A device folder: its id file and a module file naming the device.
fn seen_before(rig: &Rig, folder: &str, id: &str, device: &str, extra: Value) {
    rig.write(
        &format!("{folder}/device.json"),
        json!({"format": 1, "id": id, "name": device})
            .to_string()
            .as_bytes(),
    );
    let mut doc =
        json!({"kind": "control.hardware", "device": device, "boundGuidLocal": id, "nodes": []});
    if let (Some(doc), Some(extra)) = (doc.as_object_mut(), extra.as_object()) {
        doc.extend(extra.clone());
    }
    rig.write(&format!("{folder}/module.json"), doc.to_string().as_bytes());
}

/// Fails on the old code: `disconnected_devices` did not exist (an unplugged device's card
/// went, S96). Lists each input device with a module file that no stick or vJoy is plugged in
/// as; never the Keyboard, OSC, the Logical Device, an output, a folder with no module file
/// or one known by name only.
#[test]
fn devices_seen_before_are_the_input_modules_no_stick_is_plugged_in_as() {
    let rig = Rig::new("gone");
    let a = "{AAAAAAAA-0000-4000-8000-000000000001}";
    let b = "{BBBBBBBB-0000-4000-8000-000000000002}";
    seen_before(&rig, "Stick A", a, "Stick A", json!({}));
    seen_before(&rig, "Beta Pedals", b, "Beta Pedals", json!({}));
    seen_before(
        &rig,
        "Keyboard",
        "6F1D2B61-D5A0-11CF-BFC7-444553540000",
        "Keyboard",
        json!({}),
    );
    seen_before(
        &rig,
        "vJoy 1",
        "{CCCCCCCC-0000-4000-8000-000000000003}",
        "vJoy 1",
        json!({"direction": "dest"}),
    );
    seen_before(&rig, "Named", "name:Named", "Named", json!({}));
    rig.write(
        "No File/device.json",
        br#"{"format": 1, "id": "DDDDDDDD-0000-4000-8000-000000000004", "name": "No File"}"#,
    );

    let names = |rig: &Rig| -> Vec<String> {
        let mut found: Vec<String> = rig
            .backend
            .disconnected_devices()
            .into_iter()
            .map(|d| d.name)
            .collect();
        found.sort();
        found
    };
    assert_eq!(names(&rig), ["Beta Pedals", "Stick A"]);
    let beta = rig
        .backend
        .disconnected_devices()
        .into_iter()
        .find(|d| d.name == "Beta Pedals")
        .unwrap();
    assert_eq!(beta.guid, b);

    // Plugging Stick A in (by its id, in either spelling) takes it off the list.
    rig.world.plugged.lock().unwrap().push(PhysicalDevice {
        name: "Stick A".into(),
        guid: "aaaaaaaa-0000-4000-8000-000000000001".into(),
        ..PhysicalDevice::default()
    });
    assert_eq!(names(&rig), ["Beta Pedals"]);
}

/// Fails on the old code: a module file that still held the plain name "Pilot" for the stick
/// whose folder is "Pilot (2)" gave both sticks the name "Pilot", so one card key and one
/// card on Home (02 S13, 03 S96). The unplugged stick takes the number of its own folder; a
/// folder numbered for another reason keeps its name.
#[test]
fn two_unplugged_sticks_of_one_name_have_two_cards() {
    let rig = Rig::new("twin-cards");
    let first = "{AAAAAAAA-0000-4000-8000-000000000001}";
    let second = "{BBBBBBBB-0000-4000-8000-000000000002}";
    seen_before(&rig, "Pilot", first, "Pilot", json!({}));
    seen_before(&rig, "Pilot (2)", second, "Pilot", json!({}));
    // A driver that is itself called "Gadget (2)": its folder is no twin's.
    seen_before(
        &rig,
        "Gadget (2)",
        "{CCCCCCCC-0000-4000-8000-000000000003}",
        "Gadget (2)",
        json!({}),
    );
    let found = rig.backend.disconnected_devices();
    let mut names: Vec<String> = found.iter().map(|d| d.name.clone()).collect();
    names.sort();
    assert_eq!(names, ["Gadget (2)", "Pilot", "Pilot (2)"]);
    let keys: Vec<String> = found
        .iter()
        .map(|d| rig.backend.card_key(&d.name))
        .collect();
    let mut once = keys.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), 3, "{keys:?}");
    let twin = found.iter().find(|d| d.name == "Pilot (2)").unwrap();
    assert_eq!(twin.guid, second);
}

// D-OFFLINE-EDIT (03 S46, S109, S150). Fails on the old code: a Save for a stick that isn't
// plugged in wrote the id it was opened with over the file's own `boundGuidLocal` and
// `boundName`.
#[test]
fn saving_an_unplugged_stick_goes_through_the_store_and_keeps_the_rest_of_the_file() {
    let rig = race_rig("unplugged-save");
    rig.write(
        "Stick A/module.json",
        json!({"kind": "control.hardware", "device": "Stick A", "direction": "source",
               "boundName": "Stick A (old name)",
               "boundGuidLocal": "AAAAAAAA-0000-4000-8000-000000000001",
               "claim": {"buttons": [1, 2], "axes": [3], "hats": [], "keys": [],
                         "friendly": {"button:2": "Fire", "axis:3": "Throttle"}},
               "calibration": {"3": {"low": -1.0}}, "nodes": [{"id": 1}], "space": "pixel"})
        .to_string()
        .as_bytes(),
    );
    let mut args = claim_args(&rig, &[2, 4]);
    args["input"]["axes"] = json!([3]);
    args["input"]["edited"] = json!([["button:4", "Hat button"]]);
    args["input"]["claimed_keys"] = json!(["button:2", "axis:3", "button:4"]);
    let (written, _) = rig.backend.write_claim(&args).expect("the save is written");
    assert_eq!(written["claim"]["buttons"], json!([2, 4]));
    assert_eq!(written["claim"]["axes"], json!([3]));
    assert_eq!(
        written["claim"]["friendly"],
        json!({"button:2": "Fire", "axis:3": "Throttle", "button:4": "Hat button"})
    );
    assert_eq!(written["boundName"], "Stick A (old name)");
    assert_eq!(
        written["boundGuidLocal"],
        "AAAAAAAA-0000-4000-8000-000000000001"
    );
    assert_eq!(written["calibration"], json!({"3": {"low": -1.0}}));
    assert_eq!(written["nodes"], json!([{"id": 1}]));
    assert_eq!(written["space"], "pixel");
    assert_eq!(written["direction"], "source");
    // The same file, under the device's own folder: no other folder got a module file.
    let with_file: Vec<String> = std::fs::read_dir(&rig.root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("module.json").is_file())
        .map(|p| file_name(&p))
        .collect();
    assert_eq!(with_file, vec!["Stick A".to_owned()]);
}

/// Fails on the old code: `module_reads` did not exist; the photo, damage, claimed counts and
/// device image of one card were four questions, each reading the module file again (and the
/// disconnected list read it once more). One build now reads the file once and every question
/// is answered from that read; a new build reads the file again and sees what changed.
#[test]
fn one_build_reads_a_module_file_once_and_the_next_build_sees_a_change() {
    let rig = Rig::new("build-reads");
    let a = "{AAAAAAAA-0000-4000-8000-000000000001}";
    seen_before(
        &rig,
        "Stick A",
        a,
        "Stick A",
        json!({"claim": {"buttons": [1], "axes": [], "hats": []}}),
    );
    let reads = BuildReads::default();
    let first = rig.backend.module_reads(&reads, "Stick A", a);
    assert!(first.saved);
    assert_eq!(first.damaged, "");
    assert_eq!(first.counts, (1, 0, 0));
    assert_eq!(first.image, Some(false));
    // The disconnected list and a second card question share that one read.
    rig.backend.disconnected_devices_in(&reads);
    rig.backend.module_reads(&reads, "Stick A", a);
    assert_eq!(reads.loads(), 1, "one read of the file for the whole build");

    // The file changes: the same build still has its read, the next build sees the change.
    seen_before(
        &rig,
        "Stick A",
        a,
        "Stick A",
        json!({"claim": {"buttons": [1, 2], "axes": [3], "hats": []}}),
    );
    assert_eq!(
        rig.backend.module_reads(&reads, "Stick A", a).counts,
        (1, 0, 0)
    );
    let next = rig
        .backend
        .module_reads(&BuildReads::default(), "Stick A", a);
    assert_eq!(next.counts, (2, 1, 0));

    // A damaged file reads as damaged, once.
    rig.write("Stick A/module.json", b"{ not json");
    let reads = BuildReads::default();
    let bad = rig.backend.module_reads(&reads, "Stick A", a);
    assert!(bad.damaged.contains("not valid JSON"), "{}", bad.damaged);
    assert_eq!(bad.counts, (0, 0, 0));
}

/// Fails on the old code: a card's picture came from `ModulesWorld::photo(name, guid)`, which read
/// the module file again inside `photo_url` (a second read per card per build). The build now hands
/// the picture the document it already read: `photo_from` gets that document (the claim the build
/// counted), and the next build hands the changed one.
#[test]
fn a_card_build_hands_its_one_read_to_the_picture() {
    let rig = Rig::new("photo-from-read");
    let a = "{AAAAAAAA-0000-4000-8000-000000000001}";
    seen_before(
        &rig,
        "Stick A",
        a,
        "Stick A",
        json!({"claim": {"buttons": [1], "axes": [], "hats": []}}),
    );
    let reads = BuildReads::default();
    rig.backend.module_reads(&reads, "Stick A", a);
    {
        let docs = rig.world.photo_docs.lock().unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0]["claim"]["buttons"], json!([1]));
    }
    seen_before(
        &rig,
        "Stick A",
        a,
        "Stick A",
        json!({"claim": {"buttons": [1, 2], "axes": [], "hats": []}}),
    );
    rig.backend
        .module_reads(&BuildReads::default(), "Stick A", a);
    let docs = rig.world.photo_docs.lock().unwrap();
    assert_eq!(docs[1]["claim"]["buttons"], json!([1, 2]));
}
