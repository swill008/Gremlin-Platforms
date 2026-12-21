// SPDX-License-Identifier: GPL-3.0-only

//! `module_store` against the old program's own results (`testdata/expected.json`, saved answers
//! kept by hand, from `gremlin/modules/store.py`): `update_path` and
//! `write_file` steps are replayed, and what each returned, the hooks it reached the app
//! through (in order), the History entries it made and every file left in the modules folder
//! must be the old program's, byte for byte.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};

use fancy_regex::Regex;
use serde_json::{json, Value};

use super::*;
use crate::clock::VirtualClock;
use crate::history::{Entry, FolderFiles, HistoryHost};
use crate::history_modules::ModuleHistoryEnv;
use crate::module_file_io::{py_path_text, refused_message};

struct Host;

impl HistoryHost for Host {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _doc: &Entry, _shown: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, _name: &str, _key: &str) -> String {
        String::new()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, _v: &Value) -> String {
        String::new()
    }
    fn settings_history_title(&self, _keys: &[String]) -> String {
        String::new()
    }
    fn library_text(&self, _side: Option<&Entry>) -> String {
        String::new()
    }
    fn restore_library(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_input(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_module(
        &self,
        _e: &Entry,
        _s: &Entry,
        _k: &dyn crate::history::KeptFiles,
    ) -> (bool, String) {
        (false, String::new())
    }
    fn settings_values(
        &self,
        _side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        Ok(Vec::new())
    }
    fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Value) {}
    fn file_exists(&self, _p: &Path) -> bool {
        false
    }
    fn inside_profiles_dir(&self, _f: &Path) -> bool {
        false
    }
    fn write_profile_copy(&self, _p: &Path, _t: &str) -> io::Result<()> {
        Ok(())
    }
}

struct Env {
    modules: PathBuf,
    refs: Vec<(Value, Vec<String>)>,
}

impl ModuleHistoryEnv for Env {
    fn modules_folder(&self) -> PathBuf {
        self.modules.clone()
    }
    fn named_refs(&self, doc: &Value) -> BTreeSet<String> {
        self.refs
            .iter()
            .find(|(d, _)| d == doc)
            .map(|(_, refs)| refs.iter().cloned().collect())
            .unwrap_or_else(|| panic!("no Python answer for {doc}"))
    }
}

/// The hooks, noting each call as the golden file words it.
struct Recorder {
    root: String,
    events: Mutex<Vec<Value>>,
    held: Mutex<bool>,
}

impl Recorder {
    fn note(&self, event: Value) {
        self.events.lock().unwrap().push(event);
    }
    fn shown(&self, path: &Path) -> String {
        py_path_text(path).replace(&self.root, "<MODULES>")
    }
}

impl ModuleStoreHooks for Recorder {
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.note(json!([
            "trace",
            action,
            who,
            function,
            self.shown(path),
            result
        ]));
    }
    fn report_refused(&self, error: &ModuleFileDamaged) {
        self.note(json!([
            "report_refused",
            self.shown(&error.path),
            error.reason,
            refused_message(error)
        ]));
    }
    fn held_parts_of(&self, _path: &Path) -> HeldParts {
        if *self.held.lock().unwrap() {
            let parts = ("l".to_owned(), "c".to_owned());
            HeldParts(vec![
                ("layout-1".to_owned(), parts.clone()),
                ("layout-2".to_owned(), parts),
            ])
        } else {
            HeldParts::default()
        }
    }
    fn drop_replaced(&self, held: &HeldParts, text: Option<&str>) {
        let mut keys: Vec<&String> = held.0.iter().map(|(k, _)| k).collect();
        keys.sort();
        self.note(json!(["drop_replaced", keys, text]));
    }
    fn saved(&self) {
        self.note(json!("saved"));
    }
    fn dirs_changed(&self) {
        self.note(json!("dirs_changed"));
    }
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// What is in the modules folder: (path with `/`, a trailing `/` for a folder, bytes hex).
fn listing(root: &Path, folder: &Path, out: &mut Vec<(String, String)>) {
    for item in fs::read_dir(folder).unwrap() {
        let item = item.unwrap().path();
        let rel = item
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if item.is_dir() {
            out.push((format!("{rel}/"), String::new()));
            listing(root, &item, out);
        } else {
            out.push((rel, hex::encode(fs::read(&item).unwrap())));
        }
    }
    out.sort();
}

#[test]
fn update_and_write_file_are_pythons_byte_for_byte() {
    let path = std::env::temp_dir().join(format!("gremlin-modstore-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(path.join("modules")).unwrap();
    let temp = Temp(
        path.canonicalize()
            .map(|p| crate::history_modules::resolve(&p))
            .unwrap(),
    );
    let modules = temp.0.join("modules");
    let root = py_path_text(&modules);
    let raw = include_str!("testdata/expected.json");
    let doc: Value = serde_json::from_str(raw).unwrap();
    if text(&doc["linesep"]) != if cfg!(windows) { "\r\n" } else { "\n" } {
        return;
    }
    let refs = doc["refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let names = r["refs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| text(v).to_owned());
            (r["doc"].clone(), names.collect())
        })
        .collect();
    let clock = Arc::new(VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::ZERO,
    ));
    let history = Arc::new(History::new(
        Box::new(FolderFiles::new(temp.0.join("history"))),
        Arc::new(Host),
        clock,
    ));
    let recorder = Arc::new(Recorder {
        root: root.clone(),
        events: Mutex::new(Vec::new()),
        held: Mutex::new(false),
    });
    let module_history = ModuleHistory::new(Arc::new(Env {
        modules: modules.clone(),
        refs,
    }));
    let store = ModuleStore::new(
        history.clone(),
        module_history,
        Arc::new(NoWait),
        recorder.clone(),
    );
    let suffix = Regex::new(r"\.[0-9a-f]{8}\.tmp").unwrap();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut wrong = Vec::new();
    for (n, item) in doc["steps"].as_array().unwrap().iter().enumerate() {
        let s = &item["step"];
        let what = format!("#{n} {} {}", s["do"], s["path"]);
        let target = modules.join(s["path"].as_str().unwrap_or("").replace('/', "\\"));
        recorder.events.lock().unwrap().clear();
        let mut out = serde_json::Map::new();
        match text(&s["do"]) {
            "held" => *recorder.held.lock().unwrap() = s["value"] == true,
            "put" => {
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(&target, text(&s["text"])).unwrap();
            }
            "remove_file" => fs::remove_file(&target).unwrap(),
            "mkdir" => fs::create_dir_all(&target).unwrap(),
            "update" => {
                let mut ran = false;
                let result = store.update_path(
                    &target,
                    |doc| {
                        ran = true;
                        if let Some(set) = s["set"].as_object() {
                            for (k, v) in set {
                                doc.insert(k.clone(), v.clone());
                            }
                        }
                        for key in s["remove"].as_array().into_iter().flatten() {
                            doc.shift_remove(text(key));
                        }
                        s["return_false"] != true
                    },
                    text(&s["who"]),
                    s["report"] != false,
                );
                match result {
                    Ok(done) => out.insert("result".into(), done.into()),
                    Err(e) => {
                        let shown = e.text.replace(&root.replace('\\', "\\\\"), "<MODULES>");
                        let shown = suffix.replace_all(&shown, ".deadbeef.tmp").into_owned();
                        out.insert("error".into(), shown.into())
                    }
                };
                out.insert("ran".into(), ran.into());
            }
            "write_file" => {
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                store
                    .write_file(&target, &hex::decode(text(&s["hex"])).unwrap())
                    .unwrap();
            }
            other => panic!("unknown step {other}"),
        }
        history.flush();
        let mut made: Vec<Value> = history
            .entries(None)
            .into_iter()
            .filter(|e| seen.insert(text(&e["id"]).to_owned()))
            .map(|e| {
                let keep = ["area", "title", "subject", "before", "after", "kind"];
                let kept = Value::Object(
                    e.into_iter()
                        .filter(|(k, _)| keep.contains(&k.as_str()))
                        .collect(),
                );
                let escaped = serde_json::to_string(&root).unwrap();
                serde_json::from_str(
                    &kept
                        .to_string()
                        .replace(&escaped[1..escaped.len() - 1], "<MODULES>"),
                )
                .unwrap()
            })
            .collect();
        made.sort_by_key(|e| text(&e["title"]).to_owned());
        let mut want: Vec<Value> = item["entries"].as_array().unwrap().clone();
        want.sort_by_key(|e| text(&e["title"]).to_owned());
        let events = Value::Array(recorder.events.lock().unwrap().clone());
        let mut files = Vec::new();
        listing(&modules, &modules, &mut files);
        let mut want_files: Vec<(String, String)> = item["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| (text(&f[0]).to_owned(), text(&f[1]).to_owned()))
            .collect();
        want_files.sort();
        let checks = [
            ("out", Value::Object(out), item["out"].clone()),
            ("events", events, item["events"].clone()),
            ("entries", Value::Array(made), Value::Array(want)),
            ("files", json!(files), json!(want_files)),
        ];
        for (name, got, want) in checks {
            if got != want {
                wrong.push(format!("{what}: {name}\n  Rust   {got}\n  Python {want}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A clock whose waits return at once (the swap's retries).
struct NoWait;

impl Clock for NoWait {
    fn now(&self) -> std::time::SystemTime {
        UNIX_EPOCH
    }
    fn monotonic(&self) -> Duration {
        Duration::ZERO
    }
    fn sleep(&self, _: Duration) {}
    fn wait_timeout(&self, _: &crate::sync::Event, _: Duration) -> bool {
        false
    }
    fn call_after(
        &self,
        name: &str,
        _: Duration,
        _: crate::clock::TimerFn,
    ) -> crate::threads::TimerHandle {
        let handle = crate::threads::TimerHandle::new(name);
        handle.cancel();
        handle
    }
}

#[test]
fn id_keys_compare_as_python_does() {
    assert_eq!(norm_key(""), "");
    assert_eq!(norm_key("  "), "");
    assert_eq!(norm_key("Name:Stick A"), "name:stick_a");
    assert_eq!(
        norm_key("{12345678-AAAA-bbbb-CCCC-1234567890AB}"),
        norm_key("12345678aaaabbbbcccc1234567890ab")
    );
    assert_eq!(text_of(b"\xef\xbb\xbfa\r\nb").as_deref(), Some("a\nb"));
    assert_eq!(text_of(b"\xff"), None);
}
