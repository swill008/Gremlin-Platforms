// SPDX-License-Identifier: GPL-3.0-only

//! History's own text against today's the old program
//! (`test/golden_files/history_describe.json`, kept by hand):
//! `describe`, `when` / `time` / `day`, `original_title`, `restore_title`,
//! `is_restore` and `tags`. Text the old program gets from other subsystems is answered
//! by the fake host with what the old program answered, so only history.rs's own text
//! is compared. Every mismatch is listed with both texts. The input snapshots were put in
//! version 17 by hand (their crafted inputs have no device, so the converter refuses them), and
//! the three answers that showed the old tree were given again by this program: each box on its
//! own line with the connections that leave it (08 S30), the same boxes and settings (U1 a).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::VirtualClock;
use gremlin_core::history::{Entry, FolderFiles, History, HistoryHost};
use serde_json::{json, Value};

struct Host {
    doc: Value,
}

impl Host {
    fn table(&self, name: &str) -> &Vec<Value> {
        self.doc["host"][name].as_array().unwrap()
    }
}

impl HistoryHost for Host {
    fn local_offset(&self, at: f64) -> i64 {
        self.doc["offsets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| (p[0].as_f64().unwrap() - at).abs() < 1e-6)
            .map_or(0, |p| p[1].as_i64().unwrap())
    }
    fn plugin_name(&self, tag: &str) -> String {
        self.table("pluginName")
            .iter()
            .find(|r| r["tag"] == tag)
            .map_or_else(
                || format!("<no Python answer for {tag}>"),
                |r| r["out"].as_str().unwrap().to_string(),
            )
    }
    fn module_text(&self, doc: &Entry, shown: Option<&[String]>) -> String {
        let doc = Value::Object(doc.clone());
        let shown = shown.map_or(Value::Null, |s| json!(s));
        self.table("moduleText")
            .iter()
            .find(|r| r["doc"] == doc && r["shown"] == shown)
            .map_or_else(
                || "<no Python answer for module_text>".into(),
                |r| r["out"].as_str().unwrap().to_string(),
            )
    }
    fn entry_title(&self, name: &str, key: &str) -> String {
        self.table("entryTitle")
            .iter()
            .find(|r| r["name"] == name && r["key"] == key)
            .map_or_else(
                || format!("<no Python answer for {name} {key}>"),
                |r| r["out"].as_str().unwrap().to_string(),
            )
    }
    fn shown_choice(&self, section: &str, group: &str, name: &str, value: &Value) -> String {
        let key = json!([section, group, name]);
        self.table("shownChoice")
            .iter()
            .find(|r| r["key"] == key && &r["value"] == value)
            .map_or_else(
                || format!("<no Python answer for {key}>"),
                |r| r["out"].as_str().unwrap().to_string(),
            )
    }
    fn settings_history_title(&self, keys: &[String]) -> String {
        let keys = json!(keys);
        self.table("settingsTitle")
            .iter()
            .find(|r| r["keys"] == keys)
            .map_or_else(
                || format!("<no Python answer for {keys}>"),
                |r| r["out"].as_str().unwrap().to_string(),
            )
    }
    fn library_text(&self, side: Option<&Entry>) -> String {
        let side = side.map_or(Value::Null, |s| Value::Object(s.clone()));
        self.table("libraryText")
            .iter()
            .find(|r| r["side"] == side)
            .map_or_else(
                || "<no Python answer for library_text>".into(),
                |r| r["out"].as_str().unwrap().to_string(),
            )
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
        _k: &dyn gremlin_core::history::KeptFiles,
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

fn golden() -> Value {
    const TEXT: &str = include_str!("../../../../test/golden_files/history_describe.json");
    serde_json::from_str(TEXT).unwrap()
}

fn history(doc: &Value) -> History {
    let dir = std::env::temp_dir().join(format!("gremlin-history-golden-{}", std::process::id()));
    let now = doc["now"].as_f64().unwrap();
    let clock = VirtualClock::new(UNIX_EPOCH + Duration::from_secs_f64(now), Duration::ZERO);
    History::new(
        Box::new(FolderFiles::new(dir)),
        Arc::new(Host { doc: doc.clone() }),
        Arc::new(clock),
    )
}

fn check(bad: &mut Vec<String>, case: &str, what: &str, rust: &Value, python: &Value) {
    if rust != python {
        bad.push(format!(
            "[{case}] {what}\n    Python: {python}\n    Rust:   {rust}"
        ));
    }
}

#[test]
fn describe_and_helpers_match_the_saved_answers() {
    let doc = golden();
    let h = history(&doc);
    let mut bad = Vec::new();
    for case in doc["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let entry = case["entry"].as_object().unwrap();
        let d = h.describe(entry);
        let py = &case["describe"];
        let rust = |s: &str| json!(s);
        check(&mut bad, name, "title", &rust(&d.title), &py["title"]);
        check(&mut bad, name, "when", &rust(&d.when), &py["when"]);
        check(&mut bad, name, "area", &rust(&d.area), &py["area"]);
        check(&mut bad, name, "danger", &json!(d.danger), &py["danger"]);
        // Settings lines keep their stored order (the golden file keeps it).
        let side_text = |text: &str| json!(text);
        let py_side = |k: &str| side_text(py[k].as_str().unwrap());
        check(
            &mut bad,
            name,
            "before",
            &side_text(&d.before),
            &py_side("before"),
        );
        check(
            &mut bad,
            name,
            "after",
            &side_text(&d.after),
            &py_side("after"),
        );
        check(
            &mut bad,
            name,
            "canRestoreBefore",
            &json!(d.can_restore_before),
            &py["canRestoreBefore"],
        );
        check(
            &mut bad,
            name,
            "canRestoreAfter",
            &json!(d.can_restore_after),
            &py["canRestoreAfter"],
        );
        check(&mut bad, name, "note", &rust(&d.note), &py["note"]);
        check(
            &mut bad,
            name,
            "closesPanes",
            &json!(d.closes_panes),
            &py["closesPanes"],
        );
        check(&mut bad, name, "effect", &rust(&d.effect), &py["effect"]);
        check(
            &mut bad,
            name,
            "effectAfter",
            &rust(&d.effect_after),
            &py["effectAfter"],
        );
        check(
            &mut bad,
            name,
            "originalTitle",
            &rust(&History::original_title(entry)),
            &case["originalTitle"],
        );
        check(
            &mut bad,
            name,
            "restoreTitleBefore",
            &rust(&h.restore_title(entry, "before")),
            &case["restoreTitleBefore"],
        );
        check(
            &mut bad,
            name,
            "restoreTitleAfter",
            &rust(&h.restore_title(entry, "after")),
            &case["restoreTitleAfter"],
        );
        check(
            &mut bad,
            name,
            "isRestore",
            &json!(History::is_restore(entry)),
            &case["isRestore"],
        );
        // `at` as the old program helpers read it: a number, a string of one, a
        // missing `at` is 0, anything else is unreadable (text is "").
        let at = match entry.get("at") {
            Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
            Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
            None => Some(0.0),
            Some(Value::Number(n)) => n.as_f64(),
            Some(_) => None,
        };
        check(&mut bad, name, "when()", &rust(&h.when(at)), &case["when"]);
        check(&mut bad, name, "time()", &rust(&h.time(at)), &case["time"]);
        check(&mut bad, name, "day()", &rust(&h.day(at)), &case["day"]);
    }
    for (word, shown) in doc["restoreWords"].as_object().unwrap() {
        check(
            &mut bad,
            "restore_word",
            word,
            &json!(History::restore_word(word)),
            shown,
        );
    }
    assert!(
        bad.is_empty(),
        "{} mismatch(es):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn tags_match_python() {
    let doc = golden();
    let h = history(&doc);
    let mut bad = Vec::new();
    for (name, list) in doc["tagLists"].as_object().unwrap() {
        let entries: Vec<Entry> = list["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_object().unwrap().clone())
            .collect();
        let got = h.tags(&entries);
        let got: serde_json::Map<String, Value> =
            got.into_iter().map(|(k, v)| (k, json!(v))).collect();
        check(&mut bad, name, "tags", &Value::Object(got), &list["tags"]);
    }
    assert!(
        bad.is_empty(),
        "{} mismatch(es):\n{}",
        bad.len(),
        bad.join("\n")
    );
}
