// SPDX-License-Identifier: GPL-3.0-only

//! The editor's store and the photo maker's store against the Python program's own backends
//! (`test/golden_files/make_map_store_expected.py`: `rust_install._ProfileHardwareBackend` and
//! `_PhotoBackend` over `gremlin.modules.store`): each case's results, the events in order and
//! the files afterwards; then the races: a photo regenerated while the map saves, two edits
//! of one device, a module file read while it is saved.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::VirtualClock;
use gremlin_core::module_store::ModuleHistoryPort;
use gremlin_core::modules::{DeviceContext, RESERVED};
use gremlin_core::store_host::StoreHost;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use super::*;

const GOLDEN: &str = include_str!("../../../../../../test/golden_files/map_store_expected.json");

type Events = Arc<Mutex<Vec<Value>>>;

/// Paths as the golden file shows them (an OSError's text doubles its backslashes).
#[derive(Clone)]
struct Shown {
    root: String,
    top: String,
}

impl Shown {
    fn text(&self, text: &str) -> String {
        let text = text.replace("\\\\", "\\").replace('\\', "/");
        text.replace(&self.root, "<root>")
            .replace(&self.top, "<top>")
    }
}

fn posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// What the app does around a write, every call an event.
struct Env {
    events: Events,
    shown: Shown,
    /// `HostHooks::saved` calls `refresh_output`, then `notify_module_files`; the golden run
    /// patched Python's `_saved` whole, so that pair is the one event `["saved"]`.
    in_saved: AtomicBool,
}

impl Env {
    fn push(&self, event: Value) {
        self.events.lock().unwrap().push(event);
    }
}

impl StoreEnv for Env {
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.push(json!([
            "trace",
            action,
            who,
            function,
            self.shown.text(&path.to_string_lossy()),
            result
        ]));
    }
    fn report_refused(&self, title: &str, text: &str) {
        // The message names the reason: "... is damaged (<reason>). Its device's ...".
        let reason = title
            .split_once("is damaged (")
            .and_then(|(_, rest)| rest.split_once("). Its device's"))
            .map_or("", |(reason, _)| reason);
        self.push(json!([
            "refused",
            self.shown.text(text),
            self.shown.text(reason)
        ]));
    }
    fn refresh_output(&self) -> Result<(), String> {
        // Only `HostHooks::saved` calls it: the "saved" moment.
        self.push(json!(["saved"]));
        self.in_saved.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn error(&self, message: &str) {
        self.push(json!(["log", "ERROR", self.shown.text(message)]));
    }
    fn notify_module_files(&self) {
        // The notice that ends `saved` is part of the "saved" event.
        if !self.in_saved.swap(false, Ordering::SeqCst) {
            self.push(json!(["notify_module_files"]));
        }
    }
    fn devices(&self) -> DeviceContext {
        DeviceContext::default()
    }
    fn dirs_changed(&self) {
        self.push(json!(["dirs_changed"]));
    }
    fn warn(&self, message: &str) {
        self.push(json!(["log", "WARNING", self.shown.text(message)]));
    }
    fn reload_internal(&self, path: &Path) {
        self.push(json!([
            "reload_internal",
            self.shown.text(&path.to_string_lossy())
        ]));
    }
}

/// History as the golden run saw it: every call is an event.
struct History {
    root: PathBuf,
    events: Events,
    shown: Shown,
}

impl History {
    fn push(&self, event: Value) {
        self.events.lock().unwrap().push(event);
    }
}

impl ModuleHistoryPort for History {
    fn is_module_file(&self, path: &Path) -> bool {
        let Some(folder) = path.parent() else {
            return false;
        };
        path.file_name().is_some_and(|n| n == "module.json")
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
        self.push(json!([
            "history",
            "before_change",
            self.shown.text(&path.to_string_lossy())
        ]));
    }
    fn note_write(&self, path: &Path, text: &str, old: Option<&str>) {
        self.push(json!([
            "history",
            "note_write",
            self.shown.text(&path.to_string_lossy()),
            text,
            old
        ]));
    }
    fn deleting(
        &self,
        path: &Path,
        moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.push(json!([
            "history",
            "deleting",
            self.shown.text(&path.to_string_lossy()),
            moved_to.map(|m| self.shown.text(&m.to_string_lossy()))
        ]));
        delete()
    }
}

/// Qt's picture work is a port here: the test of `QtPhotoWork` is below, under `qt_base`.
struct NoWork;

impl PhotoWork for NoWork {
    fn with_key(&self, _: &Path, _: &Path, _: &str) -> Option<Vec<u8>> {
        None
    }
}

/// A temporary folder holding the modules folder (`modules/`) and the files outside it.
struct Rig {
    top: PathBuf,
    root: PathBuf,
    events: Events,
    shown: Shown,
    map: RustMapStore,
    photo: RustPhotoStore,
    host: Arc<StoreHost>,
}

impl Rig {
    fn new(name: &str, work: Arc<dyn PhotoWork>) -> Self {
        let made = std::env::temp_dir().join(format!("gp-mapstore-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&made);
        std::fs::create_dir_all(made.join("modules")).unwrap();
        let top = std::fs::canonicalize(&made).unwrap();
        let top = PathBuf::from(top.to_string_lossy().trim_start_matches(r"\\?\"));
        let root = top.join("modules");
        let shown = Shown {
            root: posix(&root),
            top: posix(&top),
        };
        let events: Events = Arc::default();
        let env: Arc<dyn StoreEnv> = Arc::new(Env {
            events: Arc::clone(&events),
            shown: shown.clone(),
            in_saved: AtomicBool::new(false),
        });
        let history = Arc::new(History {
            root: root.clone(),
            events: Arc::clone(&events),
            shown: shown.clone(),
        });
        let clock = Arc::new(VirtualClock::starting_now());
        let host = Arc::new(StoreHost::new(
            root.clone(),
            history,
            clock.clone(),
            env.clone(),
        ));
        let map = RustMapStore::new(host.clone(), env.clone(), clock);
        let photo = RustPhotoStore::new(host.clone(), env, work);
        Rig {
            top,
            root,
            events,
            shown,
            map,
            photo,
            host,
        }
    }

    fn abs(&self, rel: &str) -> PathBuf {
        if rel.starts_with("ext/") || rel.starts_with("work/") {
            self.top.join(rel)
        } else {
            self.root.join(rel)
        }
    }

    fn write(&self, rel: &str, data: &[u8]) {
        let path = self.abs(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }

    fn setup(&self, files: &serde_json::Map<String, Value>) {
        for (rel, data) in files {
            let bytes = match data.get("hex").and_then(Value::as_str) {
                Some(hex) => hex::decode(hex).unwrap(),
                None => data.as_str().unwrap().as_bytes().to_vec(),
            };
            self.write(rel, &bytes);
        }
    }

    fn text(&self, path: &Path) -> Value {
        json!(self.shown.text(&path.to_string_lossy()))
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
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
            let text = if name.ends_with(".png")
                || name.ends_with(".jpg")
                || name.ends_with(".bin")
                || !name.contains('.')
            {
                let sum = Sha1::digest(&data);
                format!("sha1:{}:{}", &hex::encode(sum)[..16], data.len())
            } else {
                match String::from_utf8(data.clone()) {
                    Ok(text) => text,
                    Err(_) => format!("hex:{}", hex::encode(&data)),
                }
            };
            out.push((rel, text));
        }
    }
    let mut found = Vec::new();
    walk(top, top, &mut found);
    found.sort_by_key(|(rel, _)| rel.to_lowercase());
    found.into_iter().map(|(k, v)| (k, json!(v))).collect()
}

/// One decoded argument of an op.
enum Arg {
    Text(String),
    Path(PathBuf),
    Bytes(Vec<u8>),
    Doc(Value),
    Change(Value),
    List(Vec<String>),
}

fn arg(rig: &Rig, value: &Value, case: &Value) -> Arg {
    match value {
        Value::Object(o) if o.contains_key("p") => {
            let rel = o["p"].as_str().unwrap();
            Arg::Path(if rel.is_empty() {
                PathBuf::new()
            } else {
                rig.abs(rel)
            })
        }
        Value::Object(o) if o.contains_key("hex") => {
            Arg::Bytes(hex::decode(o["hex"].as_str().unwrap()).unwrap())
        }
        Value::Object(o) if o.contains_key("doc") => Arg::Doc(o["doc"].clone()),
        Value::Object(o) if o.contains_key("change") || o.contains_key("nochange") => {
            Arg::Change(value.clone())
        }
        Value::String(s) if s.starts_with("@doc:") => {
            let key = format!("{}/module.json", &s[5..]);
            let text = case["setup"][&key].as_str().unwrap();
            Arg::Doc(serde_json::from_str(text).unwrap())
        }
        Value::String(s) => Arg::Text(s.clone()),
        Value::Array(items) => Arg::List(
            items
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect(),
        ),
        other => panic!("argument {other}"),
    }
}

impl Arg {
    fn text(&self) -> &str {
        match self {
            Arg::Text(t) => t,
            _ => panic!("not text"),
        }
    }
    fn path(&self) -> &Path {
        match self {
            Arg::Path(p) => p,
            Arg::Text(t) if t.is_empty() => Path::new(""),
            _ => panic!("not a path"),
        }
    }
    fn bytes(&self) -> &[u8] {
        match self {
            Arg::Bytes(b) => b,
            _ => panic!("not bytes"),
        }
    }
    fn change(&self) -> Change {
        let Arg::Change(spec) = self else {
            panic!("not a change")
        };
        let spec = spec.clone();
        Box::new(move |doc| {
            if spec.get("nochange").is_some() {
                return false;
            }
            for (k, v) in spec["change"].as_object().unwrap() {
                doc.insert(k.clone(), v.clone());
            }
            true
        })
    }
}

fn status(result: Result<(), StoreError>) -> Value {
    match result {
        Ok(()) => json!(""),
        Err(e) => json!(e.0),
    }
}

fn sorted(set: BTreeSet<String>) -> Value {
    json!(set.into_iter().collect::<Vec<_>>())
}

/// A text, `[true, value]` or `[false, text]` as the Python backend returns it.
fn pair(result: Result<Value, StoreError>) -> Value {
    match result {
        Ok(v) => json!([true, v]),
        Err(e) => json!([false, e.0]),
    }
}

fn run_map(rig: &Rig, method: &str, a: &[Arg]) -> Value {
    let store = &rig.map;
    let name_guid = || (a[0].text(), a[1].text());
    match method {
        "folder" => rig.text(&store.folder()),
        "device_dir" => rig.text(&store.device_dir(a[0].text(), a[1].text())),
        "module_file" => rig.text(&store.module_file(a[0].text(), a[1].text())),
        "module_file_in" => rig.text(&store.module_file_in(a[0].path())),
        "templates_dir" => rig.text(&store.templates_dir()),
        "template_dir" => rig.text(&store.template_dir(a[0].text())),
        "recovery_path" => rig.text(&store.recovery_path(a[0].text(), a[1].text())),
        "ensure_device_dir" => status(store.ensure_device_dir(a[0].text(), a[1].text())),
        "module_files" => Value::Array(store.module_files().iter().map(|p| rig.text(p)).collect()),
        "read_path" => Value::Object(store.read_path(a[0].path())),
        "read_text" => store
            .read_text(a[0].path())
            .map_or(Value::Null, |t| json!(t)),
        "write_text" => {
            std::fs::create_dir_all(a[0].path().parent().unwrap()).unwrap();
            std::fs::write(a[0].path(), a[1].bytes()).unwrap();
            Value::Null
        }
        "damage_of" => json!(store.damage_of(a[0].path())),
        "report_refused" => {
            store.report_refused(a[0].path(), a[1].text());
            Value::Null
        }
        "trace" => {
            store.trace(
                a[0].text(),
                a[1].text(),
                a[2].text(),
                a[3].text(),
                a[4].text(),
            );
            Value::Null
        }
        "warn" => {
            store.warn(a[0].text());
            Value::Null
        }
        "named_refs" => {
            let Arg::Doc(doc) = &a[0] else { panic!() };
            sorted(store.named_refs(doc))
        }
        "device_image_name" => json!(store.device_image_name(Path::new(a[0].text()))),
        "staged_dir" => {
            let (n, g) = name_guid();
            rig.text(&store.staged_dir(n, g, a[2].text()))
        }
        "edit_temp_dir" => {
            let (n, g) = name_guid();
            rig.text(&store.edit_temp_dir(n, g, a[2].text()))
        }
        "begin_edit" => {
            let (n, g) = name_guid();
            status(store.begin_edit(n, g, a[2].text()))
        }
        "cancel_edit" => {
            let (n, g) = name_guid();
            store.cancel_edit(n, g, a[2].text());
            Value::Null
        }
        "recover_edit" => {
            let (n, g) = name_guid();
            json!(store.recover_edit(n, g, a[2].text()))
        }
        "stage_picture" => {
            let (n, g) = name_guid();
            let src = match &a[2] {
                Arg::Bytes(b) => StageSrc::Bytes(b),
                Arg::Path(p) => StageSrc::File(p),
                _ => panic!("source"),
            };
            pair(
                store
                    .stage_picture(n, g, src, a[3].text(), a[4].text())
                    .map(|r| json!(r)),
            )
        }
        "stage_copied" => {
            let (n, g) = name_guid();
            let Arg::List(refs) = &a[3] else { panic!() };
            let refs: BTreeSet<String> = refs.iter().cloned().collect();
            pair(
                store
                    .stage_copied(n, g, a[2].path(), &refs, a[4].text())
                    .map(|moved| json!(moved)),
            )
        }
        "put_picture_at" => status(store.put_picture_at(a[0].path(), a[1].path())),
        "write_bytes" => status(store.write_bytes(a[0].path(), a[1].bytes())),
        "update_path" => pair(
            store
                .update_path(a[0].path(), a[1].change(), a[2].text())
                .map(|written| json!(written)),
        ),
        "commit_edit" => {
            let (n, g) = name_guid();
            json!(store.commit_edit(n, g, a[2].change(), a[3].text(), a[4].text()))
        }
        "remove_unused_pictures" => {
            let (n, g) = name_guid();
            store.remove_unused_pictures(n, g);
            Value::Null
        }
        "picture_size" => {
            let (w, h) = store.picture_size(a[0].path(), a[1].text());
            json!([w, h])
        }
        other => panic!("map method {other}"),
    }
}

fn run_photo(rig: &Rig, method: &str, a: &[Arg]) -> Value {
    let store = &rig.photo;
    match method {
        "device_dir" => match store.device_dir(a[0].text(), a[1].text()) {
            Ok(p) => json!([true, rig.text(&p)]),
            Err(e) => json!([false, e]),
        },
        "device_dirs" => Value::Array(store.device_dirs().iter().map(|p| rig.text(p)).collect()),
        "read_doc" => store.read_doc(a[0].path()),
        "background_key" => {
            let Arg::Doc(doc) = &a[0] else { panic!() };
            json!(store.background_key(doc, a[1].path()))
        }
        "device_photo_key" => json!(store.device_photo_key(a[0].path())),
        "device_photo_exists" => json!(store.device_photo_exists(a[0].path())),
        "remove_device_photo" => json!(store
            .remove_device_photo(a[0].path())
            .err()
            .unwrap_or_default()),
        "notify_module_files" => {
            store.notify_module_files();
            Value::Null
        }
        "temp_dir" => rig.text(&store.temp_dir()),
        "write_device_photo" => json!(store
            .write_device_photo(a[0].path(), a[1].bytes())
            .err()
            .unwrap_or_default()),
        "local_file_url" => json!(rig.shown.text(&store.local_file_url(a[0].path()))),
        "log_exception" => {
            store.log_exception(a[0].text());
            Value::Null
        }
        "warn" => {
            PhotoStore::warn(store, a[0].text());
            Value::Null
        }
        "start_delay_ms" => json!(store.start_delay_ms()),
        "job_timeout_ms" => json!(store.job_timeout_ms()),
        "token_shape" => {
            let token = store.new_token();
            json!([
                token.len(),
                token.chars().all(|c| "0123456789abcdef".contains(c))
            ])
        }
        "with_key" => store
            .with_key(a[0].path(), a[1].path(), a[2].text())
            .map_or(
                Value::Null,
                |png| json!({"sha1": &hex::encode(Sha1::digest(&png))[..16], "len": png.len()}),
            ),
        other => panic!("photo method {other}"),
    }
}

fn replay(case: &Value, work: Arc<dyn PhotoWork>) -> (Rig, Vec<Value>) {
    let rig = Rig::new(case["name"].as_str().unwrap(), work);
    rig.setup(case["setup"].as_object().unwrap());
    rig.events.lock().unwrap().clear();
    let mut results = Vec::new();
    for op in case["ops"].as_array().unwrap() {
        let which = op[0].as_str().unwrap();
        let method = op[1].as_str().unwrap();
        let args: Vec<Arg> = op.as_array().unwrap()[2..]
            .iter()
            .map(|v| arg(&rig, v, case))
            .collect();
        results.push(match which {
            "map" => run_map(&rig, method, &args),
            _ => run_photo(&rig, method, &args),
        });
    }
    let results = results
        .into_iter()
        .zip(case["ops"].as_array().unwrap())
        .map(|(value, op)| match op[1].as_str().unwrap() {
            "read_path" | "read_doc" => value,
            _ => clean(&rig.shown, value),
        })
        .collect();
    (rig, results)
}

/// Python's `_norm` cleaned every text it returned.
fn clean(shown: &Shown, value: Value) -> Value {
    match value {
        Value::String(text) => json!(shown.text(&text)),
        Value::Array(items) => Value::Array(items.into_iter().map(|v| clean(shown, v)).collect()),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, clean(shown, v))).collect())
        }
        other => other,
    }
}

/// Every case but the Qt one, results and events and files, compared with the golden file.
#[test]
fn the_stores_answer_as_the_programs_own_backends_did() {
    let cases: Vec<Value> = serde_json::from_str(GOLDEN).unwrap();
    assert!(cases.len() >= 9);
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        if name == "the_photo_from_two_renders" {
            continue;
        }
        let (rig, results) = replay(case, Arc::new(NoWork));
        let want = case["results"].as_array().unwrap();
        for (n, (got, want)) in results.iter().zip(want).enumerate() {
            assert_eq!(got, want, "{name}: op {n} {}", case["ops"][n]);
        }
        let events = rig.events.lock().unwrap().clone();
        assert_eq!(
            Value::Array(events),
            case["events"],
            "{name}: the events, in order"
        );
        assert_eq!(
            Value::Object(tree(&rig.top)),
            case["tree"],
            "{name}: the files afterwards"
        );
    }
}

#[test]
fn a_photo_makers_new_tokens_differ_and_the_delays_are_the_programs() {
    let rig = Rig::new("tokens", Arc::new(NoWork));
    let tokens: BTreeSet<String> = (0..50).map(|_| rig.photo.new_token()).collect();
    assert_eq!(tokens.len(), 50);
    assert_eq!(rig.photo.start_delay_ms(), Some(2000));
    assert_eq!(rig.photo.job_timeout_ms(), Some(10_000));
    assert_eq!(RustPhotoStore::side(), 1024);
}

const GUID: &str = "{AAAAAAAA-0000-4000-8000-000000000001}";

fn device_rig(name: &str) -> Rig {
    let rig = Rig::new(name, Arc::new(NoWork));
    rig.write(
        "Stick A/device.json",
        br#"{"format": 1, "id": "AAAAAAAA-0000-4000-8000-000000000001", "name": "Stick A"}"#,
    );
    rig.write(
        "Stick A/module.json",
        b"{\n  \"device\": \"Stick A\",\n  \"boundGuidLocal\": \"AAAAAAAA-0000-4000-8000-000000000001\",\n  \"nodes\": []\n}\n",
    );
    rig
}

/// The photo is made again (written, read, removed) while the map saves: neither loses the
/// other's file, and each file is whole at every read.
#[test]
fn a_photo_regenerated_while_the_map_saves_loses_neither() {
    let rig = device_rig("photo-and-save");
    let folder = rig.abs("Stick A");
    let doc_path = rig.abs("Stick A/module.json");
    let done = AtomicBool::new(false);
    // Rounds the photo thread and the reader have finished: under load they may not have
    // started before the 40 saves are done, so the test waits for each one's first round.
    let made = AtomicU32::new(0);
    let read = AtomicU32::new(0);
    std::thread::scope(|scope| {
        let maker = scope.spawn(|| {
            let mut round = 0u32;
            while !done.load(Ordering::SeqCst) {
                let png = {
                    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
                    data.extend_from_slice(&round.to_le_bytes());
                    data
                };
                rig.photo.write_device_photo(&folder, &png).unwrap();
                let kept = std::fs::read(folder.join("pictures/device-photo.png")).ok();
                if let Some(kept) = kept {
                    assert!(kept.starts_with(b"\x89PNG\r\n\x1a\n") && kept.len() == 12);
                }
                if round.is_multiple_of(3) {
                    rig.photo.remove_device_photo(&folder).unwrap();
                }
                round += 1;
                made.store(round, Ordering::SeqCst);
            }
            round
        });
        let reader = scope.spawn(|| {
            let mut seen = 0u32;
            while !done.load(Ordering::SeqCst) {
                let doc = rig.map.read_path(&doc_path);
                assert!(doc.contains_key("device"), "the module file was read whole");
                seen += 1;
                read.store(seen, Ordering::SeqCst);
            }
            seen
        });
        for n in 0..40u32 {
            let written = rig
                .map
                .update_path(
                    &doc_path,
                    Box::new(move |doc| {
                        doc.insert("saves".into(), json!(n));
                        true
                    }),
                    "Device Mapping Editor",
                )
                .unwrap();
            assert!(written);
        }
        // A bounded number of turns (no clock in a test's own spin), then fail loudly.
        let both_ran = (0..20_000_000).any(|_| {
            std::thread::yield_now();
            made.load(Ordering::SeqCst) > 0 && read.load(Ordering::SeqCst) > 0
        });
        done.store(true, Ordering::SeqCst);
        assert!(both_ran, "the photo thread and the reader each ran a round");
        assert!(maker.join().unwrap() > 0);
        assert!(reader.join().unwrap() > 0);
    });
    assert_eq!(rig.map.read_path(&doc_path)["saves"], 39);
    let _ = &rig.host;
}

/// Two windows edit one device (the Device Mapping Editor and the Library's copy): each stages
/// its pictures in its own folder and saves; the saves go one after the other, the later one
/// reads the file fresh. Whatever the last save names is in the device's folder with the bytes
/// its window staged, and nothing else is.
#[test]
fn two_edits_of_one_device_keep_the_last_saves_pictures_and_drop_the_rest() {
    let rig = device_rig("two-edits");
    std::thread::scope(|scope| {
        for (owner, tag) in [("", 'e'), ("Library", 'l')] {
            let rig = &rig;
            scope.spawn(move || {
                rig.map.begin_edit("Stick A", GUID, owner).unwrap();
                let mut nodes = Vec::new();
                for n in 0..12u8 {
                    let found = rig
                        .map
                        .stage_picture(
                            "Stick A",
                            GUID,
                            StageSrc::Bytes(&[n, tag as u8]),
                            &format!("{tag}{n}.png"),
                            owner,
                        )
                        .unwrap();
                    nodes.push(json!({"kind": "draw", "shape": "image", "src": found}));
                }
                let error = rig.map.commit_edit(
                    "Stick A",
                    GUID,
                    Box::new(move |doc| {
                        doc.insert("nodes".into(), Value::Array(nodes.clone()));
                        true
                    }),
                    owner,
                    "Tester",
                );
                assert_eq!(error, "", "the save of {tag}");
            });
        }
    });
    let doc = rig.map.read_path(&rig.abs("Stick A/module.json"));
    let nodes = doc["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 12);
    let tag = nodes[0]["src"].as_str().unwrap().as_bytes()[9];
    let mut named = BTreeSet::new();
    for (n, node) in nodes.iter().enumerate() {
        let reference = node["src"].as_str().unwrap();
        assert_eq!(reference, format!("pictures/{}{n}.png", tag as char));
        let bytes = std::fs::read(rig.abs(&format!("Stick A/{reference}"))).unwrap();
        assert_eq!(
            bytes,
            [n as u8, tag],
            "{reference} holds its own window's bytes"
        );
        named.insert(reference.to_owned());
    }
    let left: BTreeSet<String> = std::fs::read_dir(rig.abs("Stick A/pictures"))
        .unwrap()
        .map(|e| format!("pictures/{}", e.unwrap().file_name().to_string_lossy()))
        .collect();
    assert_eq!(left, named, "the earlier save's pictures went as unused");
    let editing = |dir: &str| rig.abs(dir).exists() && rig.abs(dir).read_dir().unwrap().count() > 0;
    assert!(!editing("cache/edit") && !editing("cache/edit-Library"));
}

/// A save that fails halfway (the temporary folder cannot be marked) never leaves a module
/// file half written: every read of it during 30 saves is the old or the new document.
#[test]
fn saves_during_reads_give_the_old_or_the_new_document_whole() {
    let rig = device_rig("save-read");
    let path = rig.abs("Stick A/module.json");
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let mut seen = 0u32;
            while !done.load(Ordering::SeqCst) {
                let text = rig.map.read_text(&path).expect("UTF-8");
                let parsed: Value = serde_json::from_str(&text).expect("whole JSON");
                assert!(parsed.get("device").is_some());
                seen += 1;
            }
            seen
        });
        for n in 0..30u32 {
            let error = rig.map.commit_edit(
                "Stick A",
                GUID,
                Box::new(move |doc| {
                    doc.insert("n".into(), json!(n));
                    true
                }),
                "",
                "Tester",
            );
            assert_eq!(error, "");
        }
        done.store(true, Ordering::SeqCst);
        assert!(reader.join().unwrap() > 0);
    });
    assert_eq!(rig.map.read_path(&path)["n"], 29);
}

/// The picture work of the maker over Qt: the PNG bytes `device_photo._with_key` made, on the
/// off-screen platform (asserted before any picture is loaded).
#[cfg(feature = "qt_base")]
#[test]
fn the_photo_from_two_renders_is_the_png_python_made() {
    let platform = gremlin_ui_shim::pictures_ffi::test_seams::app_start();
    assert_eq!(
        platform, "offscreen",
        "the tests need Qt's off-screen platform"
    );
    let cases: Vec<Value> = serde_json::from_str(GOLDEN).unwrap();
    let case = cases
        .iter()
        .find(|c| c["name"] == "the_photo_from_two_renders")
        .unwrap();
    let (_rig, results) = replay(case, Arc::new(QtPhotoWork));
    assert_eq!(Value::Array(results), case["results"]);
}
