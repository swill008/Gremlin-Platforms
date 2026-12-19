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
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::history::{FolderFiles, History};
use gremlin_core::library::DiskFs;
use gremlin_ui::backends::device_library::RustLibraryBackend;
use gremlin_ui::device_library_ops::Backend;
use serde_json::{json, Value};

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
    fn logical_changed(&self) {}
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
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn golden() -> Value {
    serde_json::from_str(GOLDEN).unwrap()
}

/// The call the program makes now for one the Python backend answered (10 S72-S82): the
/// same work under its new name and arguments. None: the call has no counterpart (the thread
/// list is the Rust program's own).
pub(super) fn today(method: &str, args: Vec<Value>) -> Option<(String, Vec<Value>)> {
    let first = |at: usize| args.get(at).cloned().unwrap_or(Value::Null);
    let (name, args) = match method {
        "track" | "untrack" => return None,
        // One profile of the old list: a configuration holds the bindings of one.
        "save_setup" => (
            "save_configuration",
            vec![
                first(0),
                first(1),
                first(2)
                    .as_array()
                    .and_then(|paths| paths.first().cloned())
                    .unwrap_or(Value::Null),
                json!(""),
                json!(""),
            ],
        ),
        "import_pack" => (
            "import_configuration",
            vec![
                first(0),
                json!(""),
                json!(""),
                json!(""),
                json!(""),
                json!(""),
            ],
        ),
        "keep" => ("keep", vec![first(0), json!(""), json!("")]),
        "plan_restore" => ("plan_active", args),
        "restore_to_stick" => ("make_active", vec![first(0), first(1), json!("")]),
        other => (other, args),
    };
    Some((name.to_owned(), args))
}

/// Every call the Python backend answered, made again through the program's backend in
/// order: the same calls work and are refused alike. What they answer and leave on disk is
/// not compared since 10 S72-S82 (a configuration's name, dates and active mark, its new
/// words, the pictures taken out): the focused tests below pin those.
#[test]
fn every_call_of_the_python_backend_still_works_or_is_refused_alike() {
    let rig = Rig::new();
    let golden = golden();
    let calls = golden["calls"].as_array().unwrap();
    assert!(calls.len() > 100);
    for (i, call) in calls.iter().enumerate() {
        let method = call["method"].as_str().unwrap();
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
        let Some((method, args)) = today(method, args) else {
            continue;
        };
        let out = rig
            .backend
            .call(&method, args)
            .unwrap_or_else(|f| json!({"raised": format!("{}: {}", f.kind, f.message)}));
        let label = format!("call {i}: {method} {}", call["args"]);
        if let Some(want) = call["out"].get("ok") {
            assert_eq!(out.get("ok"), Some(want), "{label}: {out}");
        }
    }
    let _ = (&rig.owners, &rig.os);
}

const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";
const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";

fn call(rig: &Rig, method: &str, args: Vec<Value>) -> Value {
    rig.backend.call(method, args).unwrap()
}

/// 10 S70: a device file's device has the name of the user's own stick. Fails on the old code:
/// removing it from the Library forgot the Home card of that stick, which goes by the name.
#[test]
fn forgetting_a_device_of_the_same_name_keeps_the_sticks_own_card() {
    let rig = Rig::new();
    let other = "cccccccc-0000-0000-0000-0000000000c1";
    rig.owners.forget("Left stick", other);
    rig.owners.forget("Left stick", LEFT_ID);
    assert_eq!(
        *rig.os.forgotten.lock().unwrap(),
        [
            (String::new(), other.to_owned()),
            ("Left stick".to_owned(), LEFT_ID.to_owned()),
        ]
    );
}

/// A configuration of `guid`'s stick with no bindings, saved the way the window saves it.
fn save(rig: &Rig, name: &str, guid: &str, profile: Value) -> Value {
    call(
        rig,
        "save_configuration",
        vec![json!(name), json!(guid), profile, json!(""), json!("")],
    )
}

/// 10 S81, S48, S69: the window asks for Make Active's plan by name and gets the question's
/// facts, what was edited since (nothing: none is active) and the modes it replaces. Fails on
/// the old code: there is no `plan_active`.
#[test]
fn make_actives_plan_reaches_the_window() {
    let rig = Rig::new();
    let saved = save(&rig, "Left stick", LEFT_ID, Value::Null);
    let plan = call(
        &rig,
        "plan_active",
        vec![saved["keys"][0].clone(), json!({"outputs": {}})],
    );
    assert_eq!(plan["ok"], true, "{plan}");
    for key in [
        "facts",
        "outputs",
        "missingLogical",
        "makesModes",
        "addsOsc",
        "edited",
        "replacedModes",
    ] {
        assert!(plan.get(key).is_some(), "{key}: {plan}");
    }
}

/// 10 S75: a save with no bindings makes the configuration the stick's active one; one with the
/// bindings of a profile that isn't the open one does not. Fails on the old code: nothing was
/// ever active.
#[test]
fn a_save_becomes_the_active_one_when_its_bindings_are_the_open_profiles_or_none() {
    let rig = Rig::new();
    let active_of = |name: &str| {
        let rows = call(&rig, "devices", vec![]);
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .map(|r| r["active"].clone())
            .unwrap()
    };
    let other = rig.real("<profiles>/e2e.xml");
    let saved = save(&rig, "Left stick", LEFT_ID, json!(other));
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(
        active_of("Left stick"),
        json!(""),
        "bindings of another profile"
    );
    let saved = save(&rig, "Left stick", LEFT_ID, Value::Null);
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(active_of("Left stick"), saved["keys"][0], "no bindings");
}

/// 10 S82: "edited since saved" is never shown right after a save, and a stick with no active
/// configuration has none. Fails on the old code: there is no `edited`.
#[test]
fn nothing_is_edited_right_after_a_save() {
    let rig = Rig::new();
    let rows = call(&rig, "devices", vec![]);
    let device = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Left stick")
        .map(|r| r["key"].clone())
        .unwrap();
    assert_eq!(call(&rig, "edited", vec![device.clone()]), json!({}));
    let saved = save(&rig, "Left stick", LEFT_ID, Value::Null);
    let edited = call(&rig, "edited", vec![device]);
    assert_eq!(edited["setup"], saved["keys"][0], "{edited}");
    assert_eq!(edited["module"], false, "{edited}");
    assert_eq!(edited["bindings"], false, "{edited}");
}

/// 10 S76: a device file is looked at before it is imported, and imported onto the stick the
/// user chose with the texts typed. Fails on the old code: an import had no stick and no texts.
#[test]
fn a_device_file_is_looked_at_then_imported_onto_the_chosen_stick() {
    let rig = Rig::new();
    let saved = save(&rig, "Left stick", LEFT_ID, Value::Null);
    let file = rig.exports.join("left.gmap");
    let out = call(
        &rig,
        "export_setup",
        vec![saved["keys"][0].clone(), json!(file.display().to_string())],
    );
    assert_eq!(out["ok"], true, "{out}");
    let look = call(
        &rig,
        "look_at_file",
        vec![json!(file.display().to_string())],
    );
    assert_eq!(look["ok"], true, "{look}");
    for key in [
        "name",
        "madeBy",
        "description",
        "made",
        "guid",
        "holds",
        "modes",
        "actions",
        "suggested",
    ] {
        assert!(look.get(key).is_some(), "{key}: {look}");
    }
    let done = call(
        &rig,
        "import_configuration",
        vec![
            json!(file.display().to_string()),
            json!("Left stick"),
            json!(LEFT_ID),
            json!("Spare"),
            json!("Alex"),
            json!("From a friend"),
        ],
    );
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["setup"]["name"], "Spare", "{done}");
    assert_eq!(done["setup"]["madeBy"], "Alex", "{done}");
    assert_eq!(done["setup"]["description"], "From a friend", "{done}");
    let rows = call(&rig, "devices", vec![]);
    let left = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Left stick")
        .unwrap();
    assert_eq!(left["setups"].as_array().unwrap().len(), 2, "{left}");
}

/// 10 S76: a file that isn't a device file is refused where it is looked at and where it is
/// imported, in the words the window shows.
#[test]
fn a_file_that_is_not_a_device_file_is_refused_when_looked_at_and_when_imported() {
    let rig = Rig::new();
    let text = rig.exports.join("notes.txt");
    std::fs::write(&text, b"hello").unwrap();
    let path = json!(text.display().to_string());
    let look = call(&rig, "look_at_file", vec![path.clone()]);
    assert_eq!(look["ok"], false, "{look}");
    assert_eq!(look["error"], "This isn't a device file.", "{look}");
    let done = call(
        &rig,
        "import_configuration",
        vec![path, json!(""), json!(""), json!(""), json!(""), json!("")],
    );
    assert_eq!(done["ok"], false, "{done}");
    assert_eq!(done["error"], "This isn't a device file.", "{done}");
}

/// 10 S78: what the program can't read yet (no facts of the live program in this rig) is
/// refused in words, for every read of a configuration's settings.
#[test]
fn looking_inside_a_configuration_says_why_when_it_cannot() {
    let rig = Rig::new();
    let saved = save(&rig, "Left stick", LEFT_ID, Value::Null);
    let key = saved["keys"][0].clone();
    for (method, args) in [
        ("contents", vec![key.clone()]),
        ("map_doc", vec![key.clone(), json!(""), json!("does")]),
        ("compare", vec![key.clone(), key.clone()]),
    ] {
        let out = call(&rig, method, args);
        assert_eq!(out["ok"], false, "{method}: {out}");
        assert!(
            !out["error"].as_str().unwrap().is_empty(),
            "{method}: {out}"
        );
    }
    let gone = call(&rig, "contents", vec![json!("no-such-configuration")]);
    assert_eq!(gone["ok"], false, "{gone}");
}

/// 10 S79: a layer of the map names its picture "pictures/<file>" and the pictures are known by
/// their file name. Fails on the old code, which looked for the whole name: the background
/// photo wasn't drawn.
#[test]
fn the_maps_pictures_become_file_addresses() {
    let urls = HashMap::from([("photo.jpg".to_owned(), "file:///C:/p/1.jpg".to_owned())]);
    let mut nodes = json!([
        {"shape": "image", "src": "pictures/photo.jpg"},
        {"shape": "image", "src": "pictures/gone.png"},
        {"kind": "btn", "friendly": "photo.jpg"},
    ]);
    configs::rewrite_refs(&mut nodes, &urls);
    assert_eq!(
        nodes,
        json!([
            {"shape": "image", "src": "file:///C:/p/1.jpg"},
            {"shape": "image", "src": "pictures/gone.png"},
            {"kind": "btn", "friendly": "photo.jpg"},
        ])
    );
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
                        let out = save(&rig, name, guid, Value::Null);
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
        let out = save(&rig, "Left stick", LEFT_ID, Value::Null);
        assert_eq!(out["ok"], true, "{out}");
        let key = out["keys"][0].as_str().unwrap().to_owned();
        let out = call(&rig, "describe", vec![json!(key), json!("kept")]);
        assert_eq!(out["ok"], true, "{out}");
    }
    let seen = reader.join();
    assert!(seen <= 5);
}
