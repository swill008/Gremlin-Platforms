// SPDX-License-Identifier: GPL-3.0-only

//! `history_modules` against the old program's own entries (`testdata/expected.json`, made by
//! `testdata/make_history_modules.py` from `gremlin/history_modules.py`): a list of module
//! file edits is replayed, and the History entries each one made (area, title, subject, the
//! texts and kept pictures before and after, kind) must be the ones the old program made. The one
//! thing the old program reads from the module store, `store.named_refs`, is answered with what
//! the old program answered for each document.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::{BTreeSet, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::*;
use crate::clock::VirtualClock;
use crate::history::{Entry, FolderFiles, HistoryHost};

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

/// The module store's answers: `store.named_refs` as the old program gave them.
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

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let path =
            std::env::temp_dir().join(format!("gremlin-histmod-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Temp(path.canonicalize().map(|p| resolve(&p)).unwrap())
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// The golden file with `<MODULES>` as the modules folder.
fn golden(modules: &Path) -> Value {
    let root = serde_json::to_string(&modules.to_string_lossy()).unwrap();
    let root = &root[1..root.len() - 1];
    let raw = include_str!("testdata/expected.json").replace("<MODULES>", root);
    serde_json::from_str(&raw).unwrap()
}

fn entry_key(e: &Value) -> (String, String) {
    (text(&e["area"]).to_owned(), text(&e["title"]).to_owned())
}

#[test]
fn entries_are_the_ones_python_makes() {
    let temp = Temp::new("replay");
    let modules = temp.0.join("modules");
    fs::create_dir(&modules).unwrap();
    let doc = golden(&modules);
    if text(&doc["linesep"]) != if cfg!(windows) { "\r\n" } else { "\n" } {
        return;
    }
    let refs = doc["refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["doc"].clone(),
                r["refs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| text(v).to_owned())
                    .collect(),
            )
        })
        .collect();
    let history = History::new(
        Box::new(FolderFiles::new(temp.0.join("history"))),
        Arc::new(Host),
        Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            Duration::ZERO,
        )),
    );
    let mh = ModuleHistory::new(Arc::new(Env {
        modules: modules.clone(),
        refs,
    }));
    let mut seen: HashSet<String> = HashSet::new();
    let mut wrong = Vec::new();
    for (n, item) in doc["actions"].as_array().unwrap().iter().enumerate() {
        let a = &item["action"];
        let what = format!("#{n} {} {}", a["do"], a["path"]);
        let rel = text(&a["path"]).replace('/', "\\");
        let path = modules.join(&rel);
        let mut out = Map::new();
        match text(&a["do"]) {
            "put" | "put_outside" => {
                let target = if a["do"] == "put" {
                    path.clone()
                } else {
                    PathBuf::from(text(&a["path"]))
                };
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(&target, hex::decode(text(&a["hex"])).unwrap()).unwrap();
            }
            "is_module_file" => {
                out.insert("value".into(), mh.is_module_file(&path).into());
            }
            "is_module_file_outside" => {
                let outside = temp.0.join("elsewhere").join("Stick A").join("module.json");
                out.insert("value".into(), mh.is_module_file(&outside).into());
            }
            "is_module_file_cased" => {
                let upper = PathBuf::from(modules.to_string_lossy().to_uppercase()).join(&rel);
                out.insert("value".into(), mh.is_module_file(&upper).into());
            }
            "before_change" => mh.before_change(&history, &path),
            "write" => {
                let old = mh.text_before(&path);
                out.insert("old".into(), old.clone().map_or(Value::Null, Value::String));
                if a["before_change"] == true {
                    mh.before_change(&history, &path);
                }
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(&path, text(&a["text"])).unwrap();
                mh.note_write(&history, &path, text(&a["text"]), old.as_deref());
            }
            "delete" => {
                let moved_to = a["moved_to"]
                    .as_str()
                    .map(|m| modules.join(m.replace('/', "\\")));
                let how = text(&a["how"]);
                mh.deleting(&history, &path, moved_to.as_deref(), || match how {
                    "unlink" if path.exists() => fs::remove_file(&path).unwrap(),
                    "move" => fs::rename(&path, moved_to.as_ref().unwrap()).unwrap(),
                    _ => {}
                });
            }
            "note_delete_old_way" => {
                let before = mh.delete_before(&history, &path);
                mh.note_delete(&history, &path, before, None);
            }
            other => panic!("unknown action {other}"),
        }
        history.flush();
        let mut made: Vec<Value> = history
            .entries(None)
            .into_iter()
            .filter(|e| seen.insert(text(&e["id"]).to_owned()))
            .map(|e| {
                let keep = ["area", "title", "subject", "before", "after", "kind"];
                Value::Object(
                    e.into_iter()
                        .filter(|(k, _)| keep.contains(&k.as_str()))
                        .collect(),
                )
            })
            .collect();
        made.sort_by_key(entry_key);
        let mut want: Vec<Value> = item["entries"].as_array().unwrap().clone();
        want.sort_by_key(entry_key);
        if made != want {
            wrong.push(format!(
                "{what}:\n  Rust   {}\n  Python {}",
                json!(made),
                json!(want)
            ));
        }
        let want_out = item["out"].as_object().unwrap();
        if &out != want_out {
            wrong.push(format!("{what}: out {} != {}", json!(out), json!(want_out)));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn changed_keys_follow_python_equality() {
    let obj = |v: Value| match v {
        Value::Object(m) => m,
        _ => panic!(),
    };
    let old = obj(json!({"a": 1, "b": [1, 2], "c": {"x": true}, "d": 1}));
    let new = obj(json!({"a": 1.0, "b": [1, 2.0], "c": {"x": 1}, "e": 1}));
    let got: Vec<String> = changed_keys(Some(&old), Some(&new)).into_iter().collect();
    assert_eq!(got, ["d", "e"]);
    let got: Vec<String> = changed_keys(None, Some(&new)).into_iter().collect();
    assert_eq!(got, ["a", "b", "c", "e"]);
    assert!(changed_keys(None, None).is_empty());
}

/// An Env that names no pictures for any document.
struct NoRefs(PathBuf);

impl ModuleHistoryEnv for NoRefs {
    fn modules_folder(&self) -> PathBuf {
        self.0.clone()
    }
    fn named_refs(&self, _doc: &Value) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

#[test]
fn a_deleted_module_file_keeps_the_devices_import_backups_for_restore() {
    let temp = Temp::new("imported");
    let modules = temp.0.join("modules");
    let folder = modules.join("Stick A");
    fs::create_dir_all(folder.join("imported").join("pictures")).unwrap();
    fs::write(folder.join("module.json"), "{\"device\": \"Stick A\"}").unwrap();
    fs::write(
        folder.join("imported").join("module 1.json"),
        "old settings",
    )
    .unwrap();
    fs::write(
        folder.join("imported").join("pictures").join("p 1.png"),
        "old picture",
    )
    .unwrap();
    let history = History::new(
        Box::new(FolderFiles::new(temp.0.join("history"))),
        Arc::new(Host),
        Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            Duration::ZERO,
        )),
    );
    let mh = ModuleHistory::new(Arc::new(NoRefs(modules.clone())));
    let path = folder.join("module.json");
    mh.deleting(&history, &path, None, || fs::remove_file(&path).unwrap());
    history.flush();
    let entries = history.entries(None);
    let entry = entries
        .iter()
        .find(|e| text(&e["title"]).starts_with("Deleted the module file"))
        .expect("the delete is an entry");
    let kept: Vec<(String, bool)> = entry["before"]["pictures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (text(&p["ref"]).to_owned(), !text(&p["keptFile"]).is_empty()))
        .collect();
    assert_eq!(
        kept,
        [
            ("imported/module 1.json".to_owned(), true),
            ("imported/pictures/p 1.png".to_owned(), true)
        ]
    );
}
