// SPDX-License-Identifier: GPL-3.0-only

//! The History backend against the old program: every call of the old history backend
//! saved answers, kept by hand; first recorded over 69 planted
//! entries (the describe golden's cases and restore lists), replayed in order over a real
//! History owner on a temporary folder, with a host that answers what the old program's other owners
//! answered. Then two races: the writer thread writing while the window reads, and the
//! written notice.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::VirtualClock;
use gremlin_core::history::{Entry, FolderFiles, History, HistoryHost, KeptFiles};
use serde_json::{json, Value};

use super::*;

/// The answers the old program's other owners gave while the golden was made.
struct Host {
    doc: Value,
}

impl Host {
    fn table(&self, name: &str) -> &Vec<Value> {
        self.doc["host"][name].as_array().unwrap()
    }
}

fn text_of(row: Option<&Value>, missing: &str) -> String {
    row.map_or_else(
        || missing.to_string(),
        |r| r["out"].as_str().unwrap().to_string(),
    )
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
        text_of(
            self.table("pluginName").iter().find(|r| r["tag"] == tag),
            &format!("<no Python answer for {tag}>"),
        )
    }
    fn module_text(&self, doc: &Entry, shown: Option<&[String]>) -> String {
        let doc = Value::Object(doc.clone());
        let shown = shown.map_or(Value::Null, |s| json!(s));
        text_of(
            self.table("moduleText")
                .iter()
                .find(|r| r["doc"] == doc && r["shown"] == shown),
            "<no Python answer for module_text>",
        )
    }
    fn entry_title(&self, name: &str, key: &str) -> String {
        text_of(
            self.table("entryTitle")
                .iter()
                .find(|r| r["name"] == name && r["key"] == key),
            &format!("<no Python answer for {name} {key}>"),
        )
    }
    fn shown_choice(&self, section: &str, group: &str, name: &str, value: &Value) -> String {
        let key = json!([section, group, name]);
        text_of(
            self.table("shownChoice")
                .iter()
                .find(|r| r["key"] == key && &r["value"] == value),
            &format!("<no Python answer for {key}>"),
        )
    }
    fn settings_history_title(&self, keys: &[String]) -> String {
        let keys = json!(keys);
        text_of(
            self.table("settingsTitle")
                .iter()
                .find(|r| r["keys"] == keys),
            &format!("<no Python answer for {keys}>"),
        )
    }
    fn library_text(&self, side: Option<&Entry>) -> String {
        let side = side.map_or(Value::Null, |s| Value::Object(s.clone()));
        text_of(
            self.table("libraryText").iter().find(|r| r["side"] == side),
            "<no Python answer for library_text>",
        )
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

/// A host with nothing to say, for the race tests.
struct Quiet;

impl HistoryHost for Quiet {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _d: &Entry, _s: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, _n: &str, _k: &str) -> String {
        String::new()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, _v: &Value) -> String {
        String::new()
    }
    fn settings_history_title(&self, _k: &[String]) -> String {
        String::new()
    }
    fn library_text(&self, _s: Option<&Entry>) -> String {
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
        _s: Option<&Entry>,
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

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

fn temp_folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-history-backend-{tag}-{}-{}",
        std::process::id(),
        FOLDERS.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn golden() -> Value {
    const TEXT: &str =
        include_str!("../../../../../../test/golden_files/history_window_backend_expected.json");
    serde_json::from_str(TEXT).unwrap()
}

fn clock(now: f64) -> Arc<VirtualClock> {
    Arc::new(VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs_f64(now),
        Duration::ZERO,
    ))
}

/// A 32-hex id (a made one) as "<new>".
fn blank_new_ids(rows: Value) -> Value {
    let mut rows = rows;
    for row in rows.as_array_mut().unwrap() {
        let made = row[0]
            .as_str()
            .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        if made {
            row[0] = json!("<new>");
        }
    }
    rows
}

fn parsed(text: &Value) -> Value {
    serde_json::from_str(text.as_str().unwrap()).unwrap()
}

#[test]
fn every_call_of_the_python_backend_gives_the_same_answer() {
    let doc = golden();
    let dir = temp_folder("golden");
    for (area, text) in doc["files"].as_object().unwrap() {
        std::fs::write(dir.join(format!("{area}.jsonl")), text.as_str().unwrap()).unwrap();
    }
    let history = Arc::new(History::new(
        Box::new(FolderFiles::new(dir.clone())),
        Arc::new(Host { doc: doc.clone() }),
        clock(doc["now"].as_f64().unwrap()),
    ));
    let be = RustHistoryBackend::new(history);
    let mut bad: Vec<String> = Vec::new();
    let calls = doc["calls"].as_array().unwrap();
    for call in calls {
        let (method, args, py) = (
            call["method"].as_str().unwrap(),
            &call["args"],
            &call["out"],
        );
        let s = |i: usize| args[i].as_str().unwrap_or_default();
        let rust: Value = match method {
            "read" => {
                be.read(args[0].as_bool().unwrap());
                Value::Null
            }
            "tags" => {
                let mut pairs: Vec<Value> =
                    be.tags().into_iter().map(|(k, v)| json!([k, v])).collect();
                pairs.sort_by_key(ToString::to_string);
                let mut theirs = py.as_array().unwrap().clone();
                theirs.sort_by_key(ToString::to_string);
                if Value::Array(pairs.clone()) != Value::Array(theirs) {
                    bad.push(format!("tags: Python {py} Rust {pairs:?}"));
                }
                continue;
            }
            "visible" => json!(be
                .visible(s(0), s(1))
                .into_iter()
                .map(|i| json!([i.id, i.danger]))
                .collect::<Vec<_>>()),
            "grouping" => {
                let ids: Vec<String> = args[0]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string())
                    .collect();
                json!(be
                    .grouping(&ids)
                    .into_iter()
                    .map(|(a, b)| json!([a, b]))
                    .collect::<Vec<_>>())
            }
            "text" => json!(be.text(s(0), s(1))),
            "normalise_filter" => json!(be.normalise_filter(s(0))),
            "detail" => {
                let (shown, rows, blocks) = be.detail(s(0), args[1].as_str());
                let (p_shown, p_rows, p_blocks) = (&py[0], &py[1], &py[2]);
                for (what, mine, theirs) in [
                    ("shown", shown, p_shown),
                    ("rows", rows, p_rows),
                    ("blocks", blocks, p_blocks),
                ] {
                    let mine: Value = serde_json::from_str(&mine).unwrap();
                    // 16 S124: no action pane is left to close, so the window has no
                    // "closesPanes" role; the old program's answers still carry it.
                    let mut theirs = parsed(theirs);
                    if let Some(shown) = theirs.as_object_mut().filter(|_| what == "shown") {
                        shown.remove("closesPanes");
                    }
                    if mine != theirs {
                        bad.push(format!(
                            "detail {what} {args}\n  Python {theirs}\n  Rust   {mine}"
                        ));
                    }
                }
                continue;
            }
            "restore" | "summary" | "clear_all" => {
                let (mine, ok) = match method {
                    "restore" => {
                        let (t, ok) = be.restore(s(0), s(1), args[2].as_bool().unwrap());
                        (t, Some(ok))
                    }
                    "summary" => (be.summary(), None),
                    _ => (be.clear_all(), None),
                };
                let (p_text, p_ok) = if method == "restore" {
                    (&py[0], py[1].as_bool())
                } else {
                    (py, None)
                };
                let mine_value: Value = serde_json::from_str(&mine).unwrap();
                if mine_value != parsed(p_text) || ok != p_ok {
                    bad.push(format!(
                        "{method} {args}\n  Python {p_text}\n  Rust   {mine}"
                    ));
                }
                continue;
            }
            other => panic!("unknown call {other}"),
        };
        // A new "History cleared" entry's id is made when it is written.
        let (rust, py) = if method == "visible" && args[0] == "" && args[1] == "" {
            (blank_new_ids(rust), blank_new_ids(py.clone()))
        } else {
            (rust, py.clone())
        };
        if method != "read" && rust != py {
            bad.push(format!("{method} {args}\n  Python {py}\n  Rust   {rust}"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        bad.is_empty(),
        "{} of {} calls differ:\n{}",
        bad.len(),
        calls.len(),
        bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn a_reload_forgets_the_ids_read_before_and_a_refresh_keeps_them() {
    let dir = temp_folder("ids");
    let history = Arc::new(History::new(
        Box::new(FolderFiles::new(dir.clone())),
        Arc::new(Quiet),
        clock(1_780_100_000.0),
    ));
    let be = RustHistoryBackend::new(Arc::clone(&history));
    let first = history.write_now(
        "profile",
        "First",
        json!({}),
        json!(null),
        json!(null),
        "save",
    );
    be.read(true);
    assert_eq!(be.text(&first, "title"), "First");
    std::fs::remove_file(dir.join("profile.jsonl")).unwrap();
    let again = FolderFiles::new(dir.clone());
    let _ = again;
    let history2 = Arc::new(History::new(
        Box::new(FolderFiles::new(dir.clone())),
        Arc::new(Quiet),
        clock(1_780_100_000.0),
    ));
    let be2 = RustHistoryBackend::new(Arc::clone(&history2));
    be2.read(true);
    let second = history2.write_now(
        "profile",
        "Second",
        json!({}),
        json!(null),
        json!(null),
        "save",
    );
    be2.read(false);
    assert_eq!(be2.text(&second, "title"), "Second");
    // Nothing of the first one is left on disk: a refresh keeps what was read, a reload does not.
    be2.read(true);
    assert_eq!(be2.text(&first, "title"), "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_writer_thread_writes_while_the_window_reads() {
    let dir = temp_folder("race");
    let history = History::shared(
        Box::new(FolderFiles::new(dir.clone())),
        Arc::new(Quiet),
        Arc::new(gremlin_core::clock::SystemClock),
    );
    let written = Arc::new(AtomicUsize::new(0));
    {
        let written = Arc::clone(&written);
        history.add_written_listener(move || {
            written.fetch_add(1, Ordering::SeqCst);
        });
    }
    let be = Arc::new(RustHistoryBackend::new(Arc::clone(&history)));
    let writer = {
        let history = Arc::clone(&history);
        std::thread::spawn(move || {
            for n in 0..100 {
                history.record(
                    "profile",
                    &format!("Change {n}"),
                    json!({"n": n}),
                    json!(null),
                    json!(null),
                    "save",
                );
            }
            history.flush();
        })
    };
    let mut seen = 0;
    let mut rounds = 0;
    while !writer.is_finished() || rounds < 5 {
        be.read(false);
        let rows = be.visible("{}", "");
        // What the window has read only grows, and no id shows twice.
        assert!(
            rows.len() >= seen,
            "the list shrank: {} < {seen}",
            rows.len()
        );
        let mut ids: Vec<&String> = rows.iter().map(|r| &r.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), rows.len());
        seen = rows.len();
        rounds += 1;
        std::thread::yield_now();
    }
    writer.join().unwrap();
    be.read(true);
    assert_eq!(be.visible("{}", "").len(), 100);
    assert_eq!(be.visible("{}", "change 42").len(), 1);
    assert_eq!(written.load(Ordering::SeqCst), 100);
    assert!(history.stop_writer(Duration::from_secs(5)));
    let _ = std::fs::remove_dir_all(&dir);
}
