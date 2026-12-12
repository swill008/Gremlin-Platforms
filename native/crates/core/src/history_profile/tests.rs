// SPDX-License-Identifier: GPL-3.0-only

//! Golden: `testdata/expected.json`, made by the Python `gremlin.history_profile`
//! (`test/golden_files/make_history_profile_expected.py`): for each pair of profile texts,
//! `changes()`, the entries `_record()` writes and `pack_text()` of both sides.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::*;
use crate::clock::VirtualClock;
use crate::history::{Entry, HistoryFiles, HistoryHost, KeptFiles};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn expected() -> Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/history_profile/testdata/expected.json");
    crate::pyjson::parse(&std::fs::read_to_string(path).expect("expected.json")).expect("json")
}

/// A side of a case: a file of the repository (its bytes as text) or inline text.
fn side(value: &Value) -> Option<String> {
    if value.is_null() {
        return None;
    }
    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return Some(text.to_owned());
    }
    let file = value["file"].as_str().expect("file");
    Some(String::from_utf8(std::fs::read(root().join(file)).expect(file)).expect("utf-8"))
}

/// The area files, in memory.
#[derive(Default)]
struct Files {
    areas: Mutex<HashMap<String, String>>,
}

impl HistoryFiles for Files {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        self.areas
            .lock()
            .unwrap()
            .get(area)
            .map(|t| t.as_bytes().to_vec())
    }
    fn ends_cut(&self, area: &str) -> bool {
        self.areas
            .lock()
            .unwrap()
            .get(area)
            .is_some_and(|t| !t.is_empty() && !t.ends_with('\n'))
    }
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        self.areas
            .lock()
            .unwrap()
            .entry(area.to_owned())
            .or_default()
            .push_str(text);
        Ok(())
    }
    fn write_area(&self, area: &str, text: &str) -> io::Result<()> {
        self.areas
            .lock()
            .unwrap()
            .insert(area.to_owned(), text.to_owned());
        Ok(())
    }
    fn remove_area(&self, area: &str) -> io::Result<()> {
        self.areas.lock().unwrap().remove(area);
        Ok(())
    }
    fn area_size(&self, area: &str) -> u64 {
        self.read_area(area).map_or(0, |d| d.len() as u64)
    }
    fn kept_read(&self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    fn kept_write(&self, _name: &str, _data: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn kept_list(&self) -> Vec<(String, u64)> {
        Vec::new()
    }
    fn kept_remove(&self, _name: &str) -> io::Result<()> {
        Ok(())
    }
}

/// Nothing of the host is used by a profile save.
struct Host;

impl HistoryHost for Host {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _doc: &Entry, _shown: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_owned()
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
    fn restore_module(&self, _e: &Entry, _s: &Entry, _k: &dyn KeptFiles) -> (bool, String) {
        (false, String::new())
    }
    fn settings_values(
        &self,
        _side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        Ok(Vec::new())
    }
    fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Value) {}
    fn file_exists(&self, _path: &Path) -> bool {
        false
    }
    fn inside_profiles_dir(&self, _folder: &Path) -> bool {
        true
    }
    fn write_profile_copy(&self, _path: &Path, _text: &str) -> io::Result<()> {
        Ok(())
    }
}

fn change_json(change: &Change) -> Value {
    serde_json::json!({
        "kind": change.kind,
        "title": change.title,
        "subject": Value::Object(change.subject.clone()),
        "before": change.before,
        "after": change.after,
    })
}

#[test]
fn changes_and_entries_match_python() {
    let doc = expected();
    let internal: HashMap<String, String> = doc["internal"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
        .collect();
    let path = doc["path"].as_str().unwrap();
    let file_name = doc["fileName"].as_str().unwrap();
    let cases = doc["cases"].as_array().unwrap();
    assert!(cases.len() > 30);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let before = side(&case["before"]);
        let after = side(&case["after"]).expect("after");
        // changes()
        let found: Vec<Value> = changes(before.as_deref(), &after, &internal)
            .iter()
            .map(change_json)
            .collect();
        assert_eq!(Value::Array(found), case["changes"], "{name}: changes");
        // pack_text()
        let packed = [before.as_deref(), Some(after.as_str())]
            .map(|t| t.map_or(Value::Null, |t| Value::String(history_pack_text(t))));
        assert_eq!(
            Value::Array(packed.to_vec()),
            case["packed"],
            "{name}: packed"
        );
        // _record(): the entries, in order, without their id and time.
        let files = Arc::new(Files::default());
        let history = History::new(
            Box::new(SharedFiles(Arc::clone(&files))),
            Arc::new(Host),
            Arc::new(VirtualClock::starting_now()),
        );
        record_save(
            &history,
            path,
            file_name,
            before.as_deref(),
            &after,
            &internal,
        );
        let text = files
            .read_area("profile")
            .map(|d| String::from_utf8(d).unwrap());
        let written: Vec<Value> = text
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let entry = crate::pyjson::parse(line).expect("line");
                serde_json::json!({
                    "area": entry["area"],
                    "title": entry["title"],
                    "subject": entry["subject"],
                    "before": entry["before"],
                    "after": entry["after"],
                    "kind": entry["kind"],
                })
            })
            .collect();
        assert_eq!(Value::Array(written), case["written"], "{name}: written");
    }
}

/// The in-memory files, shared with the test that reads them back.
struct SharedFiles(Arc<Files>);

impl HistoryFiles for SharedFiles {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        self.0.read_area(area)
    }
    fn ends_cut(&self, area: &str) -> bool {
        self.0.ends_cut(area)
    }
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        self.0.append_area(area, text)
    }
    fn write_area(&self, area: &str, text: &str) -> io::Result<()> {
        self.0.write_area(area, text)
    }
    fn remove_area(&self, area: &str) -> io::Result<()> {
        self.0.remove_area(area)
    }
    fn area_size(&self, area: &str) -> u64 {
        self.0.area_size(area)
    }
    fn kept_read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.kept_read(name)
    }
    fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        self.0.kept_write(name, data)
    }
    fn kept_list(&self) -> Vec<(String, u64)> {
        self.0.kept_list()
    }
    fn kept_remove(&self, name: &str) -> io::Result<()> {
        self.0.kept_remove(name)
    }
}

#[test]
fn an_element_ends_with_its_tail_and_comments_are_dropped() {
    let root = parse(Some(
        "<a>x<!-- c -->y<b k=\"1\">t</b>\n  t<!-- c -->ail&amp;</a>",
    ))
    .unwrap();
    assert_eq!(root.text.as_deref(), Some("xy"));
    assert_eq!(root.children[0].tostring(), "<b k=\"1\">t</b>\n  tail&amp;");
    assert!(parse(Some("<a>")).is_none());
    assert!(parse(Some("")).is_none());
    assert!(parse(Some("\u{feff}\u{feff}<a/>")).is_some());
}

#[test]
fn python_string_rules() {
    assert_eq!(squeezed("  My \u{2003} Stick\u{1c}"), "My Stick");
    assert_eq!(capitalize("sLIDER"), "Slider");
    assert!(is_uuid("aaaaaaaa-aaaa-4aaa-8aaa-AAAAAAAAAAAA"));
    assert!(!is_uuid("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa"));
}
