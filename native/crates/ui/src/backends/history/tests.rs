// SPDX-License-Identifier: GPL-3.0-only

//! The History backend against the old program: every call of the old history backend
//! saved answers, kept by hand; first recorded over 69 planted
//! entries (the describe golden's cases and restore lists), replayed in order over a real
//! History owner on a temporary folder, with a host that answers what the old program's other owners
//! answered. Then the races: the writer thread writing while the window reads, a read while
//! the writer is held mid-write, with the written notices that bring the rest, a flush
//! taking turns with a busy writer, and Undo this run's answer while the writer is held.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::history::{
    Entry, FolderFiles, History, HistoryFiles, HistoryHost, KeptFiles, StillWriting,
};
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

/// The written notices (what the window reads again on, `history_model::written`), counted.
#[derive(Default)]
struct Notices {
    count: Mutex<usize>,
    came: Condvar,
}

impl Notices {
    fn listen(history: &History) -> Arc<Self> {
        let notices = Arc::new(Self::default());
        let told = Arc::clone(&notices);
        history.add_written_listener(move || {
            *told.count.lock().unwrap() += 1;
            told.came.notify_all();
        });
        notices
    }

    /// How many came once `want` did, or by `limit`.
    fn wait_for(&self, want: usize, limit: Duration) -> usize {
        let count = self.count.lock().unwrap();
        let (count, _) = self
            .came
            .wait_timeout_while(count, limit, |c| *c < want)
            .unwrap();
        *count
    }
}

#[derive(Default)]
struct GateState {
    open: bool,
    held: usize,
}

/// Shut until the test opens it; it knows when someone waits at it.
#[derive(Default)]
struct Gate {
    state: Mutex<GateState>,
    changed: Condvar,
}

impl Gate {
    fn open(&self) {
        self.state.lock().unwrap().open = true;
        self.changed.notify_all();
    }

    /// Waits until it is open, at most `limit`.
    fn pass(&self, limit: Duration) {
        let mut state = self.state.lock().unwrap();
        state.held += 1;
        self.changed.notify_all();
        let (mut state, _) = self
            .changed
            .wait_timeout_while(state, limit, |s| !s.open)
            .unwrap();
        state.held -= 1;
    }

    /// True once someone waits at it (by `limit`).
    fn holding(&self, limit: Duration) -> bool {
        let state = self.state.lock().unwrap();
        let (state, _) = self
            .changed
            .wait_timeout_while(state, limit, |s| s.held == 0)
            .unwrap();
        state.held > 0
    }
}

/// The real folder, but every append takes `pace` (a busy writer, still making progress), and
/// every one after the first `free` waits at the gate first: the writer is held mid-write (it
/// holds the handle and the write lock) until the test lets it go.
struct HeldFiles {
    inner: FolderFiles,
    free: usize,
    pace: Duration,
    appends: AtomicUsize,
    gate: Arc<Gate>,
}

impl HeldFiles {
    fn new(dir: &Path, free: usize, pace: Duration, gate: &Arc<Gate>) -> Box<Self> {
        Box::new(Self {
            inner: FolderFiles::new(dir.to_path_buf()),
            free,
            pace,
            appends: AtomicUsize::new(0),
            gate: Arc::clone(gate),
        })
    }
}

impl HistoryFiles for HeldFiles {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        self.inner.read_area(area)
    }
    fn area_stat(&self, area: &str) -> Option<(u128, u64)> {
        self.inner.area_stat(area)
    }
    fn read_area_from(&self, area: &str, offset: usize) -> Option<Vec<u8>> {
        self.inner.read_area_from(area, offset)
    }
    fn ends_cut(&self, area: &str) -> bool {
        self.inner.ends_cut(area)
    }
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        SystemClock.sleep(self.pace);
        if self.appends.fetch_add(1, Ordering::SeqCst) >= self.free {
            self.gate.pass(Duration::from_secs(30));
        }
        self.inner.append_area(area, text)
    }
    fn write_area(&self, area: &str, data: &[u8]) -> io::Result<()> {
        self.inner.write_area(area, data)
    }
    fn remove_area(&self, area: &str) -> io::Result<()> {
        self.inner.remove_area(area)
    }
    fn area_size(&self, area: &str) -> u64 {
        self.inner.area_size(area)
    }
    fn kept_read(&self, name: &str) -> Option<Vec<u8>> {
        self.inner.kept_read(name)
    }
    fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        self.inner.kept_write(name, data)
    }
    fn kept_list(&self) -> Vec<(String, u64)> {
        self.inner.kept_list()
    }
    fn kept_remove(&self, name: &str) -> io::Result<()> {
        self.inner.kept_remove(name)
    }
    fn area_file(&self, area: &str) -> String {
        self.inner.area_file(area)
    }
    fn make_files_folder(&self) {
        self.inner.make_files_folder();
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
                    if mine != parsed(theirs) {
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
    let notices = Notices::listen(&history);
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
    // A flush beside the writer gives up after 2 s and a read waits for the writer 2 s at
    // most (bounded, S24): under load entries can still be queued here (83 of 100 were
    // listed once). The window reads again on each written notice, so wait for the last.
    assert_eq!(notices.wait_for(100, Duration::from_secs(30)), 100);
    be.read(true);
    assert_eq!(be.visible("{}", "").len(), 100);
    assert_eq!(be.visible("{}", "change 42").len(), 1);
    assert!(history.stop_writer(Duration::from_secs(5)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_read_while_the_writer_is_held_lists_what_is_written_and_the_notices_bring_the_rest() {
    let dir = temp_folder("held");
    let gate = Arc::new(Gate::default());
    let history = History::shared(
        HeldFiles::new(&dir, 5, Duration::ZERO, &gate),
        Arc::new(Quiet),
        Arc::new(SystemClock),
    );
    let notices = Notices::listen(&history);
    let be = RustHistoryBackend::new(Arc::clone(&history));
    for n in 0..10 {
        history.record(
            "profile",
            &format!("Change {n}"),
            json!({"n": n}),
            json!(null),
            json!(null),
            "save",
        );
    }
    // Five written; the writer is held on the sixth, holding the handle.
    assert!(gate.holding(Duration::from_secs(30)));
    assert_eq!(notices.wait_for(5, Duration::ZERO), 5);
    // The flake: flush returns (it waits for the held writer 2 s at most), the read waits
    // 2 s at most too, then lists the five whole writes; nothing hangs, nothing half-written.
    history.flush();
    be.read(true);
    assert_eq!(be.visible("{}", "").len(), 5);
    // Let go: the writer writes the rest, each with its notice; read on the last, all ten.
    gate.open();
    assert_eq!(notices.wait_for(10, Duration::from_secs(30)), 10);
    be.read(false);
    assert_eq!(be.visible("{}", "").len(), 10);
    assert!(history.stop_writer(Duration::from_secs(5)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 08 S24: a flush beside a busy writer takes turns with it. The writer is never stuck (each
/// write takes 20 ms) but has about 2.4 s of writes queued, longer than one wait of a flush; the
/// flush still returns only once everything queued is written. The real path of core's
/// `the_handle_goes_to_the_oldest_waiter_first`, which pins the turn order: on 649c41ed1 this
/// one passed in its one run (whether the flush ever got the handle back was the scheduler's
/// race; it gave up in 13 of HIST-FLAKE's 50 loaded runs).
#[test]
fn a_flush_beside_a_busy_writer_takes_turns_and_writes_everything_queued() {
    let dir = temp_folder("busy");
    let gate = Arc::new(Gate::default());
    let history = History::shared(
        HeldFiles::new(&dir, usize::MAX, Duration::from_millis(20), &gate),
        Arc::new(Quiet),
        Arc::new(SystemClock),
    );
    let notices = Notices::listen(&history);
    for n in 0..120 {
        history.record(
            "profile",
            &format!("Change {n}"),
            json!({"n": n}),
            json!(null),
            json!(null),
            "save",
        );
    }
    // The writer is busy: it has written one and goes on.
    assert!(notices.wait_for(1, Duration::from_secs(30)) >= 1);
    assert!(
        history.flush(),
        "all 120 marked items written within the bound"
    );
    assert_eq!(
        notices.wait_for(120, Duration::ZERO),
        120,
        "the flush returned with writes still queued"
    );
    assert!(history.stop_writer(Duration::from_secs(5)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 08 S24, S97: a run's entry already written is answered at once, though the writer is held
/// on a later, unrelated write: `run_entry` reads first and flushes only on a miss. Fails on
/// d951fe36e: it flushed first, so the held writer made it answer `StillWriting`.
#[test]
fn a_run_entry_already_written_is_found_while_the_writer_is_held_on_another_write() {
    let dir = temp_folder("held-other");
    let gate = Arc::new(Gate::default());
    let history = History::shared(
        HeldFiles::new(&dir, 1, Duration::ZERO, &gate),
        Arc::new(Quiet),
        Arc::new(SystemClock),
    );
    let notices = Notices::listen(&history);
    let mut extra = Entry::new();
    extra.insert("run".into(), json!("run-1"));
    let token = history.begin_group("Auto Mapping Tool: made 1 action", "profile", Some(extra));
    history.record(
        "profile",
        "Button 1",
        json!({}),
        json!(null),
        json!(null),
        "save",
    );
    history.end_group(&token);
    // The run's entry is written (the writer's one free write); the next write is held.
    assert_eq!(notices.wait_for(1, Duration::from_secs(30)), 1);
    history.record(
        "profile",
        "Unrelated",
        json!({}),
        json!(null),
        json!(null),
        "save",
    );
    assert!(gate.holding(Duration::from_secs(30)));
    let found = history.run_entry("run-1").expect("answered, not busy");
    assert!(found.is_some(), "the run's entry is there");
    // An entry that is not there still says so: the flush gives up, the answer is not "none".
    assert_eq!(history.run_entry("run-2"), Err(StillWriting));
    gate.open();
    assert!(history.stop_writer(Duration::from_secs(5)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 08 S24, S97: while the writer is held on one write past the bound, Undo this run's question
/// gets "History is still writing", not "can't be undone anymore": the run's entry is queued
/// behind the held write. Let go, the entry is there. Fails on 649c41ed1: `can_undo_run`
/// answered false, and Undo this run "This run can't be undone anymore." (the flush and the
/// read each gave up after 2 s, with the entry not written yet).
#[test]
fn a_writer_held_past_the_bound_makes_undo_this_run_say_history_is_still_writing() {
    let dir = temp_folder("held-run");
    let gate = Arc::new(Gate::default());
    let history = History::shared(
        HeldFiles::new(&dir, 0, Duration::ZERO, &gate),
        Arc::new(Quiet),
        Arc::new(SystemClock),
    );
    let notices = Notices::listen(&history);
    history.record(
        "profile",
        "Before the run",
        json!({}),
        json!(null),
        json!(null),
        "save",
    );
    // The writer holds the handle at the gate, on its first write.
    assert!(gate.holding(Duration::from_secs(30)));
    let mut extra = Entry::new();
    extra.insert("run".into(), json!("run-1"));
    let token = history.begin_group("Auto Mapping Tool: made 1 action", "profile", Some(extra));
    history.record(
        "profile",
        "Button 1",
        json!({}),
        json!(null),
        json!(null),
        "save",
    );
    history.end_group(&token);
    assert_eq!(history.can_undo_run("run-1"), Err(StillWriting));
    assert_eq!(
        history.undo_run("run-1").map(|r| r.message),
        Err(StillWriting)
    );
    // Let go: the writer writes the rest, the run's entry with it.
    gate.open();
    assert_eq!(notices.wait_for(2, Duration::from_secs(30)), 2);
    assert!(history.run_entry("run-1").expect("written").is_some());
    assert!(history.stop_writer(Duration::from_secs(5)));
    let _ = std::fs::remove_dir_all(&dir);
}

const H2: &[u8] =
    include_bytes!("../../../../core/src/history/testdata/q3b_h2_latin1_byte_in_a_title.jsonl");

/// H2 (the lead: "the F8 warning on read"; W3's `History::read_warning`): a History file read with
/// a byte that isn't UTF-8 replaced gives the window the shared sentence after a reload, and a
/// refresh after the file is put right clears it. Does not build on ea1c74c7f (the window had
/// no way to ask; the sentence went to the log only).
#[test]
fn a_file_read_with_a_replaced_character_is_said_in_the_window_while_it_reads_so() {
    let dir = temp_folder("read-warning");
    std::fs::write(dir.join("profile.jsonl"), H2).unwrap();
    let history = Arc::new(History::new(
        Box::new(FolderFiles::new(dir.clone())),
        Arc::new(Quiet),
        clock(1_780_100_000.0),
    ));
    let be = RustHistoryBackend::new(Arc::clone(&history));
    let mut window = crate::history_window::HistoryWindow::new();
    assert_eq!(window.read_warning(), "");
    let pending = window.reload(&be);
    window.commit(pending);
    assert_eq!(
        window.read_warning(),
        gremlin_core::error::CHARACTERS_REPLACED_SENTENCE
    );
    assert_eq!(window.row_count(), 1, "the entry is still listed");
    let clean = String::from_utf8_lossy(H2).replace('\u{FFFD}', "\u{e9}");
    std::fs::write(dir.join("profile.jsonl"), clean).unwrap();
    window.refresh(&be);
    assert_eq!(window.read_warning(), "");
    let _ = std::fs::remove_dir_all(&dir);
}
