// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library window's Rust backend over the app's real owners (the Library's owner,
//! the module store on a temporary modules folder, History, the open profile owner), replayed
//! against what Python's own backend class answered for the same layout and calls
//! (`test/golden_files/make_library_backend_expected.py`, `library_backend_expected.json`):
//! every method the window calls, the refusals included, each answer as JSON, with the list's
//! text and the files under the Library and the modules folder after each write. Races: two
//! changes at once, and a change while another thread reads the list.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::fingerprint::sha1_hex;
use gremlin_core::history::{FolderFiles, History};
use gremlin_core::library::DiskFs;
use gremlin_ui::backends::device_library::RustLibraryBackend;
use gremlin_ui::device_library_ops::Backend;
use serde_json::{json, Map, Value};

use super::*;
use crate::library_store::tests::{shared_store, write_layout, EnvOf, NoHistoryHost};
use crate::profile_host::tests::{world, TestHistory};
use crate::profile_host::AppProfileFiles;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/library_backend_expected.json");
const PROFILE: &[u8] = include_bytes!("../library_store/testdata/e2e_in.xml");

/// What only the running program does, in memory.
#[derive(Default)]
struct Os {
    splits: Mutex<HashMap<String, f64>>,
    forgotten: Mutex<Vec<(String, String)>>,
}

impl LibraryOs for Os {
    fn forget(&self, name: &str, guid: &str) {
        self.forgotten
            .lock()
            .unwrap()
            .push((name.to_owned(), guid.to_owned()));
    }
    fn vjoy_ids(&self) -> Vec<i64> {
        vec![1, 2, 3]
    }
    fn split_ratio(&self, name: &str, default: f64) -> f64 {
        self.splits
            .lock()
            .unwrap()
            .get(name)
            .copied()
            .unwrap_or(default)
    }
    fn save_split(&self, name: &str, value: f64) {
        self.splits
            .lock()
            .unwrap()
            .insert(name.to_owned(), (value * 10_000.0).round() / 10_000.0);
    }
    fn move_folder(&self, _target: &str) -> Result<(), (String, String)> {
        Err(("ValueError".to_owned(), "not moved in a test".to_owned()))
    }
}

struct Rig {
    root: PathBuf,
    modules: PathBuf,
    library: PathBuf,
    exports: PathBuf,
    profiles: PathBuf,
    clock: VirtualClock,
    at: Mutex<u64>,
    backend: Arc<RustLibraryBackend>,
    owners: Arc<AppLibraryOwners>,
    os: Arc<Os>,
    // Kept alive: the profile owner's temporary folder.
    _world: crate::profile_host::tests::World,
}

impl Rig {
    fn new() -> Rig {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "gremlin-libbe-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let modules = root.join("modules");
        let library = root.join("library");
        let exports = root.join("exports");
        for dir in [&modules, &library, &exports] {
            std::fs::create_dir_all(dir).unwrap();
        }
        write_layout(&modules);
        let store = shared_store(modules.clone());
        let w = world("libbe", 0);
        let profiles = w.dir.0.clone();
        std::fs::write(profiles.join("e2e.xml"), PROFILE).unwrap();
        let clock = w.clock.clone();
        let shared: Arc<dyn Clock> = Arc::new(clock.clone());
        let history = History::shared(
            Box::new(FolderFiles::new(w.dir.0.join("history"))),
            Arc::new(NoHistoryHost),
            Arc::clone(&shared),
        );
        let counter = Arc::new(AtomicU64::new(1));
        let host = LibraryHost::new(
            Box::new(DiskFs::new(&library)),
            Box::new(EnvOf(Arc::clone(&store))),
            Arc::clone(&shared),
            Arc::clone(&w.host),
            Arc::new(AppProfileFiles::new(
                profiles.clone(),
                Vec::new(),
                Arc::clone(&shared),
            )),
            Arc::new(TestHistory(Arc::clone(&w.env))),
            Arc::new(HistorySteps::new(Arc::clone(&history))),
            None,
        )
        .with_library(move |lib| {
            lib.with_utc().with_keys(move |prefix| {
                format!("{prefix}-{:08x}", counter.fetch_add(1, Ordering::SeqCst))
            })
        });
        let os = Arc::new(Os::default());
        let owners = Arc::new(AppLibraryOwners::new(
            Arc::new(host),
            store,
            history,
            shared,
            modules.clone(),
            library.clone(),
            root.join("photos"),
            Arc::clone(&os) as Arc<dyn LibraryOs>,
        ));
        Rig {
            root,
            modules,
            library,
            exports,
            profiles,
            clock,
            at: Mutex::new(0),
            backend: RustLibraryBackend::new(Arc::clone(&owners) as Arc<dyn LibraryOwners>),
            owners,
            os,
            _world: w,
        }
    }

    /// The clock `seconds` after where the Python run started.
    fn set_time(&self, seconds: u64) {
        let mut at = self.at.lock().unwrap();
        if seconds > *at {
            self.clock.step(Duration::from_secs(seconds - *at));
            *at = seconds;
        }
    }

    /// A placeholder path of the golden as a real one.
    fn real(&self, text: &str) -> String {
        for (name, dir) in [
            ("<modules>/", &self.modules),
            ("<exports>/", &self.exports),
            ("<profiles>/", &self.profiles),
            ("<library>/", &self.library),
        ] {
            if let Some(rest) = text.strip_prefix(name) {
                return format!("{}\\{rest}", dir.display());
            }
        }
        text.to_owned()
    }

    fn real_value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.real(s)),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.real_value(v)).collect()),
            Value::Object(m) => Value::Object(
                m.iter()
                    .map(|(k, v)| (k.clone(), self.real_value(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// The text with the temporary folders as the golden names them (the same replacements
    /// the generator makes on its JSON text).
    fn norm(&self, value: &Value) -> Value {
        let mut text = serde_json::to_string(value).unwrap();
        for (real, name) in [
            (&self.modules, "<modules>"),
            (&self.library, "<library>"),
            (&self.profiles, "<profiles>"),
            (&self.exports, "<exports>"),
            (&self.root, "<root>"),
        ] {
            let real = real.display().to_string();
            let forms = [
                real.replace('\\', "\\\\\\\\"),
                real.replace('\\', "\\\\"),
                real.clone(),
                real.replace('\\', "/"),
            ];
            for form in forms {
                text = text.replace(&form, name);
            }
        }
        for name in ["<modules>", "<library>", "<profiles>", "<exports>"] {
            text = text.replace(&format!("{name}\\\\"), &format!("{name}/"));
        }
        serde_json::from_str(&stamps(&text)).unwrap()
    }

    fn files_below(dir: &Path) -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            let Ok(read) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut files = Vec::new();
        walk(dir, &mut files);
        files.sort();
        files
    }

    /// The Library folder: the list's text, each pack by name, the rest by sha1.
    fn library_files(&self) -> Value {
        let mut map = Map::new();
        for p in Self::files_below(&self.library) {
            let rel = p
                .strip_prefix(&self.library)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let value = if p.file_name().is_some_and(|n| n == "library.json") {
                // The list's text, normalised, as its sha1.
                let text = self.norm(&Value::String(std::fs::read_to_string(&p).unwrap()));
                json!(sha1_hex(text.as_str().unwrap().as_bytes(), 40))
            } else if p.extension().is_some_and(|e| e == "gmap") {
                json!("pack")
            } else {
                json!(sha1_hex(&std::fs::read(&p).unwrap(), 40))
            };
            map.insert(rel, value);
        }
        Value::Object(map)
    }

    /// Every file under the modules folder but `device.json`: path (stamps blanked) -> sha1.
    fn modules_tree(&self) -> Value {
        let mut entries: Vec<(String, String)> = Self::files_below(&self.modules)
            .into_iter()
            .filter(|p| p.file_name().is_some_and(|n| n != "device.json"))
            .map(|p| {
                let rel = p
                    .strip_prefix(&self.modules)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                (stamps(&rel), sha1_hex(&std::fs::read(&p).unwrap(), 40))
            })
            .collect();
        entries.sort();
        Value::Object(entries.into_iter().map(|(k, v)| (k, v.into())).collect())
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// `2026-12-DEC_14_34_46` (the archive stamp) as `<stamp>`.
fn stamps(text: &str) -> String {
    let bytes = text.as_bytes();
    let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    let upper = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_uppercase);
    let at = |i: usize, c: u8| bytes.get(i) == Some(&c);
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let found = digit(i)
            && digit(i + 1)
            && digit(i + 2)
            && digit(i + 3)
            && at(i + 4, b'-')
            && digit(i + 5)
            && digit(i + 6)
            && at(i + 7, b'-')
            && upper(i + 8)
            && upper(i + 9)
            && upper(i + 10)
            && at(i + 11, b'_')
            && digit(i + 12)
            && digit(i + 13)
            && at(i + 14, b'_')
            && digit(i + 15)
            && digit(i + 16)
            && at(i + 17, b'_')
            && digit(i + 18)
            && digit(i + 19);
        // The program's own stamp since the full check 2026-12-14: `2026-03-07_04_05_06`.
        let numbered = digit(i)
            && digit(i + 1)
            && digit(i + 2)
            && digit(i + 3)
            && at(i + 4, b'-')
            && digit(i + 5)
            && digit(i + 6)
            && at(i + 7, b'-')
            && digit(i + 8)
            && digit(i + 9)
            && at(i + 10, b'_')
            && digit(i + 11)
            && digit(i + 12)
            && at(i + 13, b'_')
            && digit(i + 14)
            && digit(i + 15)
            && at(i + 16, b'_')
            && digit(i + 17)
            && digit(i + 18);
        if found || numbered {
            out.push_str("<stamp>");
            i += if found { 20 } else { 19 };
        } else {
            let c = text[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// What differs from run to run or by a few bytes of deflate: sizes, the photo's file and the
/// picture's time stamp.
fn steady(method: &str, value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                match key.as_str() {
                    "bytes" => *item = json!(0),
                    "sizeText" => *item = json!("<size>"),
                    _ => steady(method, item),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| steady(method, v)),
        Value::String(text) => {
            if let Some(at) = text.find("?t=") {
                text.truncate(at);
                text.push_str("?t=<t>");
            }
        }
        _ => {}
    }
    if method == "size_bytes" {
        *value = json!(0);
    }
    // The Python run's clock gave a whole number of seconds; the program's gives a float.
    if method == "started" {
        *value = json!(value.as_f64().unwrap());
    }
    if method == "photo" {
        if let Some(text) = value.as_str().filter(|t| !t.is_empty()) {
            let ext = text.rsplit('.').next().unwrap_or("").to_lowercase();
            *value = json!(format!("<photo>.{ext}"));
        }
    }
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

/// Equal, or the first file that differs and its first differing line.
fn same_files(got: &Value, want: &Value, label: &str) {
    if got == want {
        return;
    }
    let (got, want) = (got.as_object().unwrap(), want.as_object().unwrap());
    for key in got.keys().chain(want.keys()) {
        if got.get(key) != want.get(key) {
            let (a, b) = (
                got.get(key).and_then(Value::as_str).unwrap_or("<none>"),
                want.get(key).and_then(Value::as_str).unwrap_or("<none>"),
            );
            let line = a
                .lines()
                .zip(b.lines())
                .enumerate()
                .find(|(_, (x, y))| x != y);
            panic!(
                "{label}: {key} differs: {line:?}\n rust: {}\n python: {}",
                a.len(),
                b.len()
            );
        }
    }
}

fn golden() -> Value {
    serde_json::from_str(GOLDEN).unwrap()
}

/// The replies Python and Rust can't share: History's entries, the group token, the
/// thread token (Rust lists a thread itself).
fn skipped(method: &str) -> bool {
    matches!(method, "recorded_since" | "begin_group" | "track")
}

#[test]
fn every_call_of_the_python_backend_gives_the_same_answer_and_leaves_the_same_files() {
    let rig = Rig::new();
    let golden = golden();
    let calls = golden["calls"].as_array().unwrap();
    assert!(calls.len() > 100);
    for (i, call) in calls.iter().enumerate() {
        let method = call["method"].as_str().unwrap();
        let args = call["args"].as_array().unwrap();
        rig.set_time(call["at"].as_f64().unwrap() as u64);
        for (name, hex) in call["put"].as_object().unwrap() {
            std::fs::write(rig.real(name), unhex(hex.as_str().unwrap())).unwrap();
        }
        let args: Vec<Value> = args.iter().map(|a| rig.real_value(a)).collect();
        let out = match rig.backend.call(method, args) {
            Ok(value) => value,
            Err(f) => json!({"raised": format!("{}: {}", f.kind, f.message)}),
        };
        let mut got = rig.norm(&out);
        let mut want = call["out"].clone();
        let label = format!("call {i}: {method} {}", call["args"]);
        if !skipped(method) {
            steady(method, &mut got);
            steady(method, &mut want);
            assert_eq!(got, want, "{label}");
        }
        if !call["library"].is_null() {
            let mut files = rig.library_files();
            let mut want_files = call["library"].clone();
            steady("", &mut files);
            steady("", &mut want_files);
            same_files(&files, &want_files, &format!("{label}: the Library folder"));
            assert_eq!(
                rig.modules_tree(),
                call["modules"],
                "{label}: the modules folder"
            );
        }
    }
    let _ = (&rig.owners, &rig.os);
}

/// The device keys the 5a change moves (a folder-only device's key now comes from its
/// device.json id, not its name): old key -> new key. TEMP (TMP-996).
const MOVED_KEYS: [(&str, &str); 5] = [
    // Left stick's folder row joins the connected row (the same id).
    ("dev-ecf5dd1d", "dev-ec08619a"),
    // Gone stick: the id of its folder.
    ("dev-0c7f31e9", "dev-b495d578"),
    // Keyboard, Right stick and Twin stick: the ids of their folders.
    ("dev-4af8d8aa", "dev-74c6be3b"),
    ("dev-f488ea7e", "dev-9e6ad9d7"),
    ("dev-26699bbb", "dev-f99378c3"),
];

fn with_moved_keys(golden: &Value) -> Value {
    let mut text = serde_json::to_string(golden).unwrap();
    for (old, new) in MOVED_KEYS {
        text = text.replace(old, new);
    }
    serde_json::from_str(&text).unwrap()
}

/// TEMP (TMP-996): removed when the 5a regeneration is merged. Writes the
/// backend golden again from this program's answers, only where they differ from it (the
/// approved 5a deviations from Python: a folder-only device keeps its device.json id, so
/// "Left stick" is one connected row; every id in the one stored form). Run once:
/// `cargo test -p gremlin-app regenerate_the_backend_golden -- --ignored`, then
/// re-indent `test/golden_files/library_backend_expected.json` with Python's `json.dumps(data, indent=1)` (the file's form).
#[test]
#[ignore = "regenerates test/golden_files/library_backend_expected.json"]
fn regenerate_the_backend_golden() {
    let rig = Rig::new();
    let mut golden = with_moved_keys(&golden());
    let count = golden["calls"].as_array().unwrap().len();
    for i in 0..count {
        let call = golden["calls"][i].clone();
        let method = call["method"].as_str().unwrap().to_owned();
        rig.set_time(call["at"].as_f64().unwrap() as u64);
        for (name, hex) in call["put"].as_object().unwrap() {
            std::fs::write(rig.real(name), unhex(hex.as_str().unwrap())).unwrap();
        }
        let args: Vec<Value> = call["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| rig.real_value(a))
            .collect();
        let out = match rig.backend.call(&method, args) {
            Ok(value) => value,
            Err(f) => json!({"raised": format!("{}: {}", f.kind, f.message)}),
        };
        let got = rig.norm(&out);
        if !skipped(&method) {
            let (mut a, mut b) = (got.clone(), call["out"].clone());
            steady(&method, &mut a);
            steady(&method, &mut b);
            if a != b {
                golden["calls"][i]["out"] = got;
            }
        }
        if !call["library"].is_null() {
            let (mut a, mut b) = (rig.library_files(), call["library"].clone());
            steady("", &mut a);
            steady("", &mut b);
            if a != b {
                golden["calls"][i]["library"] = rig.library_files();
            }
            if rig.modules_tree() != call["modules"] {
                golden["calls"][i]["modules"] = rig.modules_tree();
            }
        }
    }
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/library_backend_expected.json"
    );
    std::fs::write(path, serde_json::to_string_pretty(&golden).unwrap()).unwrap();
}

const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";
const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";

fn call(rig: &Rig, method: &str, args: Vec<Value>) -> Value {
    rig.backend.call(method, args).unwrap()
}

/// Two saves at once, each stick three times: every saved setup lands, the keys are
/// all different and the list reads whole after.
#[test]
fn two_changes_at_once_both_land() {
    let rig = Arc::new(Rig::new());
    let mut jobs = Vec::new();
    for (name, guid) in [("Left stick", LEFT_ID), ("Right stick", RIGHT_ID)] {
        let rig = Arc::clone(&rig);
        jobs.push(crate::profile_host::tests::spawn(
            "library save",
            move || {
                (0..3)
                    .map(|_| {
                        let out = call(
                            &rig,
                            "save_setup",
                            vec![json!(name), json!(guid), json!([])],
                        );
                        assert_eq!(out["ok"], true, "{out}");
                        out["keys"][0].as_str().unwrap().to_owned()
                    })
                    .collect::<Vec<_>>()
            },
        ));
    }
    let mut keys: Vec<String> = jobs.into_iter().flat_map(|j| j.join()).collect();
    assert_eq!(keys.len(), 6);
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 6, "each saved setup has a key of its own");
    let rows = call(&rig, "devices", vec![]);
    let held: usize = rows
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["state"] == "connected")
        .map(|r| r["setups"].as_array().unwrap().len())
        .sum();
    assert_eq!(held, 6);
}

/// The window reads the list again and again while changes are made: every read is a whole
/// list, and the saved setups it shows only grow.
#[test]
fn the_list_reads_whole_while_changes_are_made() {
    let rig = Arc::new(Rig::new());
    let reader = {
        let rig = Arc::clone(&rig);
        crate::profile_host::tests::spawn("library reads", move || {
            let mut seen = 0usize;
            for _ in 0..150 {
                let rows = call(&rig, "devices", vec![]);
                let rows = rows.as_array().unwrap();
                assert!(
                    rows.iter().any(|r| r["name"] == "Gone stick"),
                    "a whole list"
                );
                let held: usize = rows
                    .iter()
                    .map(|r| r["setups"].as_array().unwrap().len())
                    .sum();
                assert!(
                    held >= seen,
                    "saved setups only come, never go: {held} < {seen}"
                );
                seen = held;
                let found = call(&rig, "search", vec![json!("stick")]);
                assert!(found.is_array());
            }
            seen
        })
    };
    for i in 0..5 {
        rig.set_time(10 * (i + 1));
        let out = call(
            &rig,
            "save_setup",
            vec![json!("Left stick"), json!(LEFT_ID), json!([])],
        );
        assert_eq!(out["ok"], true, "{out}");
        let key = out["keys"][0].as_str().unwrap().to_owned();
        let out = call(&rig, "describe", vec![json!(key), json!("kept")]);
        assert_eq!(out["ok"], true, "{out}");
    }
    let seen = reader.join();
    assert!(seen <= 5);
}
