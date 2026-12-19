// SPDX-License-Identifier: GPL-3.0-only

//! LIB-HIST: each Device Library change is one History entry, as Python's `device_library._finish`
//! wrote it, and the window's Undo and Redo put it back and do it again. Replayed against what the
//! Python program recorded for the same layout and steps
//! (`test/golden_files/make_library_history_expected.py`, `library_history_expected.json`), over
//! the app's real owners: the Library's owner with History (its writer thread) whose host is the
//! app's History host bound to the Library, the module store and the open profile. After each step:
//! its answer, Edit's Undo and Redo texts, the Library entries it added and the Library folder.
//! Races: a change while an Undo runs, two changes at once.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::activity_log::ActivityLog;
use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::config::Config;
use gremlin_core::fingerprint::stored_guid_key;
use gremlin_core::history::{FolderFiles, History, HistoryHost};
use gremlin_core::library::{DiskFs, LibResult};
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::ConfigOwner;
use gremlin_ui::backends::device_library::RustLibraryBackend;
use gremlin_ui::device_library_ops::Backend;
use serde_json::{json, Map, Value};

use super::*;
use crate::history_host::{AppHistoryHost, HistoryWorld, SettingsWords, Targets};
use crate::library_host::HistorySteps;
use crate::library_store::tests::{shared_store_and_host, write_layout, EnvOf};
use crate::profile_host::tests::{spawn, world, TestHistory};
use crate::profile_host::AppProfileFiles;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/library_history_expected.json");
const PROFILE: &[u8] = include_bytes!("../library_store/testdata/e2e_in.xml");

struct Words;

impl SettingsWords for Words {
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_owned()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, stored: &str) -> String {
        stored.to_owned()
    }
}

struct Place(PathBuf);

impl HistoryWorld for Place {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn profile_running(&self) -> bool {
        false
    }
    fn key_label(&self, ident: &str) -> String {
        format!("Key {ident}")
    }
    fn profiles_dir(&self) -> PathBuf {
        self.0.clone()
    }
}

#[derive(Default)]
struct Os;

impl LibraryOs for Os {
    fn logical_changed(&self) {}
    fn forget(&self, _name: &str, _guid: &str) {}
    fn vjoy_ids(&self) -> Vec<i64> {
        vec![1, 2, 3]
    }
    fn split_ratio(&self, _name: &str, default: f64) -> f64 {
        default
    }
    fn save_split(&self, _name: &str, _value: f64) {}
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
    t0: f64,
    at: Mutex<u64>,
    history: Arc<History>,
    host: Arc<LibraryHost>,
    backend: Arc<RustLibraryBackend>,
    _owners: Arc<AppLibraryOwners>,
    _history_host: Arc<AppHistoryHost>,
    _world: crate::profile_host::tests::World,
}

impl Rig {
    fn new() -> Rig {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "gremlin-libhist-test-{}-{}",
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
        let (store, store_host) = shared_store_and_host(modules.clone());
        let w = world("libhist", 0);
        let profiles = w.dir.0.clone();
        std::fs::write(profiles.join("e2e.xml"), PROFILE).unwrap();
        let clock = w.clock.clone();
        let shared: Arc<dyn Clock> = Arc::new(clock.clone());
        let history_host = AppHistoryHost::new(
            Arc::new(Place(profiles.clone())),
            Arc::new(Words),
            Arc::clone(&w.hub) as Arc<dyn NoticeHub>,
            Arc::new(ActivityLog::new()),
            Arc::clone(&shared),
        );
        let history = History::shared(
            Box::new(FolderFiles::new(root.join("history"))),
            Arc::clone(&history_host) as Arc<dyn HistoryHost>,
            Arc::clone(&shared),
        );
        let counter = Arc::new(AtomicU64::new(1));
        let host = Arc::new(
            LibraryHost::new(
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
                Some(&history),
            )
            .with_library(move |lib| {
                lib.with_utc().with_keys(move |prefix| {
                    format!("{prefix}-{:08x}", counter.fetch_add(1, Ordering::SeqCst))
                })
            }),
        );
        history_host.bind(Targets {
            config: Arc::new(Config::open(
                root.join("configuration.json"),
                Arc::clone(&shared),
            )) as Arc<dyn ConfigOwner>,
            profile: Arc::clone(&w.host),
            library: Arc::clone(&host),
            store: store_host,
            history: Arc::downgrade(&history),
        });
        let owners = Arc::new(AppLibraryOwners::new(
            Arc::clone(&host),
            store,
            Arc::clone(&history),
            Arc::clone(&shared),
            modules.clone(),
            library.clone(),
            root.join("photos"),
            Arc::new(Os) as Arc<dyn LibraryOs>,
        ));
        let t0 = shared
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        Rig {
            root,
            modules,
            library,
            exports,
            profiles,
            clock,
            t0,
            at: Mutex::new(0),
            history,
            host,
            backend: RustLibraryBackend::new(Arc::clone(&owners) as Arc<dyn LibraryOwners>),
            _owners: owners,
            _history_host: history_host,
            _world: w,
        }
    }

    fn set_time(&self, seconds: u64) {
        let mut at = self.at.lock().unwrap();
        if seconds > *at {
            self.clock.step(Duration::from_secs(seconds - *at));
            *at = seconds;
        }
    }

    fn now(&self) -> f64 {
        self.t0 + *self.at.lock().unwrap() as f64
    }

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

    /// History's Device Library entries, oldest first.
    fn library_entries(&self) -> Vec<Map<String, Value>> {
        let mut found: Vec<Map<String, Value>> = self
            .history
            .entries(None)
            .into_iter()
            .filter(|e| e.get("kind").and_then(Value::as_str) == Some("library"))
            .collect();
        found.reverse();
        found
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.history.close();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn lib_out(out: &LibResult) -> Value {
    json!({"ok": out.ok, "notes": out.notes, "error": out.error})
}

/// Every Library change of the Python run, made again, is a step Undo and Redo put back, and
/// Undo, Redo and History's Restore of its entries work as they did. What the entries and the
/// files say is not compared since 10 S72-S82 (the entries' words, a configuration's fields):
/// the focused tests of the Library's owner pin those.
#[test]
fn every_library_change_of_the_python_run_is_a_step_undo_and_redo_put_back() {
    let rig = Rig::new();
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let calls = golden["calls"].as_array().unwrap();
    assert!(calls.len() > 40);
    let steps = rig.host.steps();
    for (i, call) in calls.iter().enumerate() {
        let op = call["op"].as_str().unwrap();
        let label = format!("step {i}: {op} {}", call["args"]);
        rig.set_time(call["at"].as_u64().unwrap());
        for (name, hex) in call
            .get("put")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let bytes: Vec<u8> = (0..hex.as_str().unwrap().len() / 2)
                .map(|k| u8::from_str_radix(&hex.as_str().unwrap()[2 * k..2 * k + 2], 16).unwrap())
                .collect();
            std::fs::write(rig.real(name), bytes).unwrap();
        }
        let since = rig.now();
        let args: Vec<Value> = call["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| rig.real_value(a))
            .collect();
        let (out, noted) = match op {
            "undo" => (lib_out(&steps.undo()), Value::Null),
            "redo" => (lib_out(&steps.redo()), Value::Null),
            "restore" => {
                let found = rig.library_entries();
                let id = found[args[0].as_u64().unwrap() as usize]["id"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                let r = rig.history.restore(&id, args[1].as_str().unwrap(), false);
                (json!({"ok": r.ok, "message": r.message}), Value::Null)
            }
            _ => {
                let Some((method, args)) = super::tests::today(op, args) else {
                    continue;
                };
                let out = rig
                    .backend
                    .call(&method, args)
                    .unwrap_or_else(|f| json!({"raised": format!("{}: {}", f.kind, f.message)}));
                let noted = steps.note(since, "", None, None);
                (out, json!(noted))
            }
        };
        // `set_settings` answers nothing in Python (None); a name may be blank now (10 S73).
        if op != "set_settings" && op != "rename" {
            assert_eq!(out["ok"], call["out"]["ok"], "{label}: {out}");
        }
        if op != "rename" {
            assert_eq!(noted, call["noted"], "{label}: a step or not");
        }
    }
}

#[test]
fn a_change_while_undo_runs_is_an_entry_of_its_own() {
    const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";
    const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";
    for round in 0..4 {
        let rig = Arc::new(Rig::new());
        rig.set_time(10);
        let since = rig.now();
        let out = rig
            .backend
            .call(
                "save_configuration",
                vec![
                    json!("Left stick"),
                    json!(LEFT_ID),
                    Value::Null,
                    json!(""),
                    json!(""),
                ],
            )
            .unwrap();
        assert_eq!(out["ok"], true, "{out}");
        assert!(rig.host.steps().note(since, "", None, None));
        rig.set_time(20);
        let go = Arc::new(AtomicBool::new(false));
        let saver = {
            let rig = Arc::clone(&rig);
            let go = Arc::clone(&go);
            spawn("library save during undo", move || {
                while !go.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                }
                rig.backend
                    .call(
                        "save_configuration",
                        vec![
                            json!("Right stick"),
                            json!(RIGHT_ID),
                            Value::Null,
                            json!(""),
                            json!(""),
                        ],
                    )
                    .unwrap()
            })
        };
        go.store(true, Ordering::SeqCst);
        let undone = rig.host.steps().undo();
        let saved = saver.join();
        assert!(undone.ok, "round {round}: {undone:?}");
        assert_eq!(saved["ok"], true, "round {round}: {saved}");
        let found = rig.library_entries();
        let titles: Vec<&str> = found.iter().map(|e| e["title"].as_str().unwrap()).collect();
        assert_eq!(titles.len(), 3, "round {round}: {titles:?}");
        let restored_title = |e: &&str| e.starts_with("Restored: ") && e.contains("Left stick");
        assert!(titles.iter().any(restored_title), "{titles:?}");
        assert!(
            titles
                .iter()
                .any(|t| !t.starts_with("Restored: ") && t.contains("Right stick")),
            "{titles:?}"
        );
        let restored = found
            .iter()
            .find(|e| e["title"].as_str().is_some_and(|t| restored_title(&t)))
            .unwrap();
        let files: Vec<&str> = restored["subject"]["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap())
            .collect();
        assert_eq!(files.len(), 1, "round {round}: {files:?}");
        assert!(files[0].starts_with("Left stick/"), "{files:?}");
        // The Left stick's pack is gone, the Right stick's stays, the list holds the Right one.
        let rows = rig.backend.call("devices", vec![]).unwrap();
        let setups = |guid: &str| {
            rows.as_array()
                .unwrap()
                .iter()
                .find(|r| stored_guid_key(r["guid"].as_str().unwrap()) == stored_guid_key(guid))
                .map_or(0, |r| r["setups"].as_array().unwrap().len())
        };
        assert_eq!(setups(LEFT_ID), 0, "round {round}");
        assert_eq!(setups(RIGHT_ID), 1, "round {round}");
    }
}

/// Two changes at once from two threads, ten times each: twenty entries, each naming only its
/// own stick's pack.
#[test]
fn two_changes_at_once_are_two_entries() {
    const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";
    const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";
    let rig = Arc::new(Rig::new());
    rig.set_time(10);
    let mut jobs = Vec::new();
    for (name, guid) in [("Left stick", LEFT_ID), ("Right stick", RIGHT_ID)] {
        let rig = Arc::clone(&rig);
        jobs.push(spawn("library change", move || {
            for _ in 0..10 {
                let out = rig
                    .backend
                    .call(
                        "save_configuration",
                        vec![json!(name), json!(guid), Value::Null, json!(""), json!("")],
                    )
                    .unwrap();
                assert_eq!(out["ok"], true, "{out}");
            }
        }));
    }
    for job in jobs {
        job.join();
    }
    let found = rig.library_entries();
    assert_eq!(found.len(), 20);
    for entry in &found {
        let title = entry["title"].as_str().unwrap();
        let stick = if title.contains("Left") {
            "Left stick/"
        } else {
            "Right stick/"
        };
        let files = entry["subject"]["files"].as_array().unwrap();
        assert_eq!(files.len(), 1, "{title}: {files:?}");
        assert!(
            files[0].as_str().unwrap().starts_with(stick),
            "{title}: {files:?}"
        );
    }
}

/// Spec 10 S67a (D-UNDO-RENAME), the live path: the window's Undo step
/// (`device_library_ops::Steps`) -> the backend's `put_back` -> History's Restore of the
/// rename's entry -> the Library. A folder-only device (Gone stick: unplugged, its folder
/// and device.json only) renamed, then Undo: the old code took back only the record and the
/// user's name stayed "Epsilon Stick", so the row still read it. Redo renames again.
#[test]
fn undo_of_a_rename_in_the_window_puts_the_old_name_back_and_redo_renames_again() {
    use gremlin_core::library::LibraryEnv;
    use gremlin_ui::device_library_ops::Steps;

    let rig = Rig::new();
    let be: &dyn Backend = rig.backend.as_ref();
    let library = rig.host.library();
    let row = library
        .devices()
        .into_iter()
        .find(|r| r.name == "Gone stick")
        .expect("the folder's device is listed");
    let (key, guid) = (row.key.clone(), row.guid.clone());
    assert!(!guid.is_empty());
    let alias = || LibraryEnv::alias(&*rig._owners.store, &guid, "");
    // The row by its id (a rename may give the row a record of its own).
    let shown = || {
        library
            .devices()
            .into_iter()
            .find(|r| stored_guid_key(&r.guid) == stored_guid_key(&guid))
            .map(|r| r.name)
            .unwrap_or_default()
    };
    assert_eq!(alias(), "");
    let steps = Steps::new();

    rig.set_time(10);
    let since = rig.now();
    let out = be
        .call("rename", vec![json!(key), json!("Epsilon Stick")])
        .unwrap();
    assert_eq!(out["ok"], true, "{out}");
    assert!(steps.note(be, since, "", None, None).unwrap());
    assert_eq!(alias(), "Epsilon Stick");
    assert_eq!(shown(), "Epsilon Stick");

    rig.set_time(20);
    let out = steps.undo(be).unwrap();
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        out["notes"],
        json!(["Restored the Device Library change; later changes stay."])
    );
    assert_eq!(alias(), "", "the user's name is removed: there was none");
    assert_eq!(shown(), "Gone stick");
    assert!(library.devices().iter().all(|r| r.name != "Epsilon Stick"));

    rig.set_time(30);
    let out = steps.redo(be).unwrap();
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(alias(), "Epsilon Stick");
    assert_eq!(shown(), "Epsilon Stick");
}
