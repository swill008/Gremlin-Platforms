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
use gremlin_core::fingerprint::{sha1_hex, stored_guid_key};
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

    /// The generator's `norm`: the temporary folders by name.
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
            for form in [
                real.replace('\\', "\\\\\\\\"),
                real.clone(),
                real.replace('\\', "\\\\"),
                real.replace('\\', "/"),
            ] {
                text = text.replace(&form, name);
            }
        }
        for name in ["<modules>", "<library>", "<profiles>", "<exports>"] {
            text = text.replace(&format!("{name}\\\\"), &format!("{name}/"));
        }
        serde_json::from_str(&text).unwrap()
    }

    /// `text_sha`: a list's text as the sha1 of its normalised text.
    fn text_sha(&self, text: &Value) -> Value {
        match text {
            Value::String(s) => {
                let normed = self.norm(&Value::String(s.clone()));
                json!(sha1_hex(normed.as_str().unwrap().as_bytes(), 40))
            }
            _ => Value::Null,
        }
    }

    fn library_files(&self) -> Value {
        let mut found: Vec<(String, Value)> = Vec::new();
        let mut stack = vec![self.library.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let rel = p
                    .strip_prefix(&self.library)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let value = if rel == "library.json" {
                    self.text_sha(&json!(std::fs::read_to_string(&p).unwrap()))
                } else if rel.ends_with(".gmap") {
                    json!("pack")
                } else {
                    json!(sha1_hex(&std::fs::read(&p).unwrap(), 40))
                };
                found.push((rel, value));
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Object(found.into_iter().collect())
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

    fn side_of(&self, side: Option<&Value>) -> Value {
        let Some(Value::Object(side)) = side else {
            return side.cloned().unwrap_or(Value::Null);
        };
        let mut out = Map::new();
        for (key, value) in side {
            let shown = match key.as_str() {
                "text" => self.text_sha(value),
                "files" => Value::Array(
                    value
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|item| {
                            let mut item = item.as_object().unwrap().clone();
                            let kept = item["keptFile"].as_str().unwrap_or("").to_owned();
                            let shown = match kept.rfind('.') {
                                _ if kept.is_empty() => String::new(),
                                Some(dot) => format!("<kept>{}", &kept[dot..]),
                                None => "<kept>".to_owned(),
                            };
                            item.insert("keptFile".into(), json!(shown));
                            Value::Object(item)
                        })
                        .collect(),
                ),
                _ => value.clone(),
            };
            out.insert(key.clone(), shown);
        }
        Value::Object(out)
    }

    fn shown_entry(&self, entry: &Map<String, Value>, ids: &[String]) -> Value {
        let of = match entry.get("of") {
            Some(Value::String(id)) if ids.contains(id) => {
                json!(ids.iter().position(|i| i == id).unwrap())
            }
            other => other.cloned().unwrap_or(Value::Null),
        };
        let field = |k: &str| entry.get(k).cloned().unwrap_or(Value::Null);
        self.norm(&json!({
            "title": field("title"),
            "area": field("area"),
            "kind": field("kind"),
            "at": entry["at"].as_f64().unwrap() - self.t0,
            "of": of,
            "restore": field("restore"),
            "subject": field("subject"),
            "before": self.side_of(entry.get("before")),
            "after": self.side_of(entry.get("after")),
        }))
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

/// What the golden's answer is checked on: whether it worked and its words.
fn answer(op: &str, out: &Value) -> Value {
    match op {
        "undo" | "redo" => json!({
            "ok": out["ok"],
            "notes": out.get("notes").cloned().unwrap_or(json!([])),
            "error": out.get("error").cloned().unwrap_or(json!("")),
        }),
        "restore" => json!({"ok": out["ok"], "message": out["message"]}),
        // set_settings answers nothing in Python (None).
        "set_settings" => Value::Null,
        _ => json!({"ok": out["ok"], "error": out.get("error").cloned().unwrap_or(json!(""))}),
    }
}

#[test]
fn every_library_change_is_the_history_entry_python_wrote_and_undo_redo_put_it_back() {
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
        let had = rig.library_entries().len();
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
                let out = rig
                    .backend
                    .call(op, args)
                    .unwrap_or_else(|f| json!({"raised": format!("{}: {}", f.kind, f.message)}));
                let noted = steps.note(since, "", None, None);
                (out, json!(noted))
            }
        };
        assert_eq!(
            rig.norm(&answer(op, &out)),
            answer(op, &call["out"]),
            "{label}: the answer"
        );
        assert_eq!(noted, call["noted"], "{label}: a step or not");
        assert_eq!(steps.undo_text(), call["undoText"], "{label}: Undo's text");
        assert_eq!(steps.redo_text(), call["redoText"], "{label}: Redo's text");
        let found = rig.library_entries();
        let ids: Vec<String> = found
            .iter()
            .map(|e| e["id"].as_str().unwrap().to_owned())
            .collect();
        let added: Vec<Value> = found[had..]
            .iter()
            .rev()
            .map(|e| rig.shown_entry(e, &ids))
            .collect();
        // The record holds the id in the one stored form (full check 2026-12-14, 5a);
        // Python's golden holds what each call was given.
        let mut want_added = call["added"].clone();
        let mut got_added = Value::Array(added);
        one_id_form(&mut want_added);
        one_id_form(&mut got_added);
        assert_eq!(got_added, want_added, "{label}: its History entries");
        assert_eq!(
            rig.library_files(),
            call["library"],
            "{label}: the Library folder"
        );
    }
    let found = rig.library_entries();
    let ids: Vec<String> = found
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let all: Vec<Value> = found.iter().map(|e| rig.shown_entry(e, &ids)).collect();
    assert_eq!(Value::Array(all), golden["entries"], "every Library entry");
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
/// History golden again from this program's run, where "added", "library" or the final
/// "entries" differ (the approved 5a deviations: ids in the one stored form, a folder-only
/// device keeps its device.json id). Run once:
/// `cargo test -p gremlin-app regenerate_the_history_golden -- --ignored`, then
/// re-indent `test/golden_files/library_history_expected.json` with Python's `json.dumps(data, indent=1)` (the file's form).
#[test]
#[ignore = "regenerates test/golden_files/library_history_expected.json"]
fn regenerate_the_history_golden() {
    let rig = Rig::new();
    let mut golden = with_moved_keys(&serde_json::from_str(GOLDEN).unwrap());
    let count = golden["calls"].as_array().unwrap().len();
    let steps = rig.host.steps();
    for i in 0..count {
        let call = golden["calls"][i].clone();
        let op = call["op"].as_str().unwrap().to_owned();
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
        let had = rig.library_entries().len();
        let since = rig.now();
        let args: Vec<Value> = call["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| rig.real_value(a))
            .collect();
        match op.as_str() {
            "undo" => {
                steps.undo();
            }
            "redo" => {
                steps.redo();
            }
            "restore" => {
                let found = rig.library_entries();
                let id = found[args[0].as_u64().unwrap() as usize]["id"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                rig.history.restore(&id, args[1].as_str().unwrap(), false);
            }
            _ => {
                let _ = rig.backend.call(&op, args);
                steps.note(since, "", None, None);
            }
        }
        let found = rig.library_entries();
        let ids: Vec<String> = found
            .iter()
            .map(|e| e["id"].as_str().unwrap().to_owned())
            .collect();
        let added: Vec<Value> = found[had..]
            .iter()
            .rev()
            .map(|e| rig.shown_entry(e, &ids))
            .collect();
        let (mut want, mut got) = (call["added"].clone(), Value::Array(added));
        one_id_form(&mut want);
        one_id_form(&mut got);
        if want != got {
            golden["calls"][i]["added"] = got;
        }
        if rig.library_files() != call["library"] {
            golden["calls"][i]["library"] = rig.library_files();
        }
    }
    let found = rig.library_entries();
    let ids: Vec<String> = found
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let all = Value::Array(found.iter().map(|e| rig.shown_entry(e, &ids)).collect());
    if all != golden["entries"] {
        golden["entries"] = all;
    }
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/library_history_expected.json"
    );
    std::fs::write(path, serde_json::to_string_pretty(&golden).unwrap()).unwrap();
}

/// A save while an Undo puts back another change: both land, each is one entry of its own, and
/// the Undo's entry holds only what it put back.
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
                "save_setup",
                vec![json!("Left stick"), json!(LEFT_ID), json!([])],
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
                        "save_setup",
                        vec![json!("Right stick"), json!(RIGHT_ID), json!([])],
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
        assert!(titles.contains(&"Restored: Saved Left stick to the Device Library"));
        assert!(titles.contains(&"Saved Right stick to the Device Library"));
        let restored = found
            .iter()
            .find(|e| e["title"] == "Restored: Saved Left stick to the Device Library")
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
                    .call("save_setup", vec![json!(name), json!(guid), json!([])])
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

/// Every "guid" text in the stored form (upper case, no braces, no dashes).
fn one_id_form(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                match item {
                    Value::String(text) if key == "guid" => *text = stored_guid_key(text),
                    other => one_id_form(other),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(one_id_form),
        _ => {}
    }
}
