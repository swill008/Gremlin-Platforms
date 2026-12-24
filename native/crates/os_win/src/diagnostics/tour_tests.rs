// SPDX-License-Identifier: GPL-3.0-only

//! The tour build's Save Diagnostics pieces (01 S251-S254, S213; T1, T14-T17, T19). Every test
//! fails on the old code: the functions and fields did not exist, so the module does not compile
//! there.

use std::cell::RefCell;
use std::path::PathBuf;

use gremlin_core::doctor::Scope;

use super::*;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin_tour_diag_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).expect("logs dir");
    dir
}

fn plan_in(dir: &std::path::Path) -> Plan {
    Plan {
        logs: Some(dir.join("logs")),
        settings: Some(dir.join("configuration.json")),
        made: "2026-12-23T08:59:12".into(),
        names: vec!["Zed".into()],
        ..Plan::default()
    }
}

fn names(part: &PartFiles) -> Vec<&str> {
    part.files.iter().map(|f| f.name.as_str()).collect()
}

#[test]
fn older_copies_are_told_from_current_files() {
    // Fails on old code: `is_older_copy` did not exist.
    for old in [
        "trace.log.1",
        "dill_debug.1.log",
        "system.log.2",
        "configuration-before-2026-12-22.json",
        "trace-2026-12-15.log",
    ] {
        assert!(is_older_copy(old), "{old}");
    }
    for current in [
        "system.log",
        "trace.log",
        "VKB v2.1.gmap",
        "profile 1.2.xml",
        "state.txt",
    ] {
        assert!(!is_older_copy(current), "{current}");
    }
}

#[test]
fn the_tree_lists_each_part_with_its_files_without_reading_them() {
    // Fails on old code: `files_by_part` did not exist.
    let dir = temp("tree");
    std::fs::write(dir.join("logs/system.log"), "a\nb\n").expect("w");
    std::fs::write(dir.join("logs/system.log.1"), "old").expect("w");
    std::fs::write(dir.join("logs/crash.dmp"), "dump").expect("w");
    std::fs::write(dir.join("configuration.json"), "{}").expect("w");
    let mut plan = plan_in(&dir);
    plan.history = vec![("a.jsonl".into(), "x".into())];
    plan.exports = vec![
        ("Stick".into(), Ok(vec![0; 2000])),
        ("Bad".into(), Err("no".into())),
    ];
    let parts = files_by_part(&plan);
    assert_eq!(parts[0].id, REPORT_ID);
    assert!(parts[0].fixed);
    assert_eq!(names(&parts[0]), ["README.txt", "versions.json"]);
    let logs = parts.iter().find(|p| p.id == "logs").expect("logs");
    let listed = names(logs);
    assert!(listed.contains(&"logs/system.log") && listed.contains(&"logs/system.log.1"));
    assert!(!listed.iter().any(|n| n.contains(".dmp")), "dumps stay out");
    let old = logs
        .files
        .iter()
        .find(|f| f.name == "logs/system.log.1")
        .expect("old");
    assert!(old.older && old.kind == "Older log");
    let now = logs
        .files
        .iter()
        .find(|f| f.name == "logs/system.log")
        .expect("now");
    assert!(!now.older && now.kind == "Log" && now.bytes == 4);
    assert_eq!(now.modified.len(), 16, "YYYY-MM-DD HH:MM");
    let exports = parts.iter().find(|p| p.id == "exports").expect("exports");
    assert_eq!(
        names(exports),
        ["exports/Stick.gmap", "exports/Bad.not-exported.txt"]
    );
    assert_eq!(
        exports.files[0].bytes, 2000,
        "the picture-bearing .gmap is kept whole"
    );
    assert_eq!(exports.files[0].kind, "Device export");
    let history = parts.iter().find(|p| p.id == "history").expect("history");
    assert_eq!(history.files[0].kind, "JSON lines");
    assert_eq!(history.files[0].modified, "2026-12-23 08:59");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_part_the_plan_leaves_out_is_not_listed_and_windows_are_one_estimated_row() {
    // Fails on old code: no `files_by_part`, no `window_count`.
    let dir = temp("left");
    let mut plan = plan_in(&dir);
    plan.unticked = vec!["history".into(), "windows-errors".into(), "profile".into()];
    plan.window_count = Some(3);
    let parts = files_by_part(&plan);
    assert!(parts.iter().all(|p| p.id != "history" && p.id != "profile"));
    let shots = parts.iter().find(|p| p.id == "screenshots").expect("shots");
    assert_eq!(names(shots), [SHOTS_ROW]);
    assert_eq!(shots.files[0].bytes, 3 * SHOT_ESTIMATE_BYTES);
    assert!(shots.files[0].estimated, "its size is a guess");
    let _ = std::fs::remove_dir_all(&dir);
}

fn row(name: &str, kind: &'static str, bytes: u64, older: bool) -> FileRow {
    FileRow {
        name: name.into(),
        kind,
        modified: String::new(),
        bytes,
        older,
        estimated: false,
        capped: false,
        at: None,
    }
}

fn tree() -> Vec<PartFiles> {
    vec![
        PartFiles {
            id: REPORT_ID,
            label: "Report",
            fixed: true,
            files: vec![row("README.txt", "Text", 10, false)],
            problem: None,
        },
        PartFiles {
            id: "logs",
            label: "Logs",
            fixed: false,
            files: vec![
                row("logs/system.log", "Log", 1000, false),
                row("logs/system.log.1", "Older log", 1000, true),
                row("logs/system-before-2026-12-22.log", "Older log", 1000, true),
            ],
            problem: None,
        },
        PartFiles {
            id: "screenshots",
            label: "Shots",
            fixed: false,
            files: vec![row("screenshots/a.png", "Picture", 5, false)],
            problem: None,
        },
    ]
}

#[test]
fn suggested_leaves_out_older_copies_unless_the_last_run_crashed() {
    // Fails on old code: `suggested` did not exist.
    let clean: Vec<_> = suggested(&tree(), true)
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    assert_eq!(clean, ["logs/system.log", "screenshots/a.png"]);
    let crashed: Vec<_> = suggested(&tree(), false)
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    assert_eq!(
        crashed,
        ["logs/system.log", "logs/system.log.1", "screenshots/a.png"]
    );
}

#[test]
fn the_zip_estimate_packs_logs_about_seventeen_to_one_and_leaves_gmaps_and_pictures() {
    // Fails on old code: `zip_estimate` did not exist.
    let log = zip_estimate(&[row("l", "Log", 17_000_000, false)]);
    assert!((1_000_000..1_000_200).contains(&log), "{log}");
    let gmap = zip_estimate(&[row("g", "Device export", 1_000_000, false)]);
    assert!((1_000_000..1_000_200).contains(&gmap), "{gmap}");
    assert!(zip_estimate(&[row("p", "Picture", 500, false)]) >= 500);
    assert_eq!(zip_estimate(&[]), 22, "an empty zip is its end record");
}

fn context() -> CheckContext<'static> {
    CheckContext {
        names: &[],
        computer: &[],
        allowed: &[],
    }
}

/// 01 S252: the check of a plan finds what a file holds, tells its progress from 0 to the
/// whole, and keeps the file's result: the second check gives the same report and keeps no
/// second result. Fails on the old code: `PrivacyCache` did not exist.
#[test]
fn the_privacy_cache_checks_a_file_once_and_reports_progress() {
    let dir = temp("once");
    let log = dir.join("logs").join("a.log");
    std::fs::write(&log, "mail me at someone@example.com\nfine\n").expect("w");
    let plan = logs_plan(&dir, &["logs/a.log"]);
    let cache = PrivacyCache::new();
    let steps = RefCell::new(Vec::new());
    let first = cache
        .check_plan(&plan, &context(), &|d, t, n| {
            steps.borrow_mut().push((d, t, n.to_owned()));
        })
        .expect("checked");
    assert_eq!(first.count(crate::privacy_check::Kind::Email), 1);
    let found = first
        .findings
        .iter()
        .find(|f| f.kind == crate::privacy_check::Kind::Email)
        .expect("the address");
    assert_eq!((found.file.as_str(), found.line), ("logs/a.log", 1));
    let steps = steps.into_inner();
    let len = std::fs::metadata(&log).expect("size").len();
    let total = steps.first().map_or(0, |s| s.1);
    assert!(total >= len, "the log's bytes count: {steps:?}");
    assert_eq!(steps.first(), Some(&(0, total, String::new())), "{steps:?}");
    assert_eq!(
        steps.last(),
        Some(&(total, total, "logs/a.log".to_owned())),
        "{steps:?}"
    );
    assert!(cache.knows(&FileKey::of_file(&log).expect("key")));
    let held = cache.len();
    // The second time the kept result is used: the same report, the cache not grown.
    let second = cache
        .check_plan(&plan, &context(), &|_, _, _| {})
        .expect("checked");
    assert_eq!(second, first);
    assert_eq!(cache.len(), held);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S252: a file's key is its path, size and modified time (a generated text: its name, length
/// and a hash), so a changed file is checked again under its new key. Fails on the old code: no
/// `FileKey`.
#[test]
fn a_changed_file_has_another_key_than_the_old_one() {
    let a = FileKey::of_text("x", "one");
    let b = FileKey::of_text("x", "two");
    assert_ne!(a, b, "same size, other text: another key");
    let dir = temp("key");
    let path = dir.join("logs").join("s.log");
    std::fs::write(&path, "abc").expect("w");
    let cache = PrivacyCache::new();
    let plan = logs_plan(&dir, &["logs/s.log"]);
    let check = || {
        cache
            .check_plan(&plan, &context(), &|_, _, _| {})
            .expect("checked")
    };
    check();
    let k1 = FileKey::of_file(&path).expect("key");
    assert!(cache.knows(&k1));
    std::fs::write(&path, "abcd").expect("w");
    let k2 = FileKey::of_file(&path).expect("key");
    assert_ne!(k2, k1, "the size moved");
    assert!(!cache.knows(&k2), "not checked yet");
    check();
    assert!(cache.knows(&k2) && !cache.knows(&k1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_readme_starts_with_the_description_under_its_heading() {
    // Fails on old code: `readme` with a description did not exist.
    let with = readme(
        "2026-12-23T08:59:12",
        "  It froze when I\r\npressed the trigger.  ",
        Some("Doctor:\n  ok\n"),
        false,
        &[],
        &[],
    );
    assert!(
        with.starts_with(
            "Please describe your issue here\nIt froze when I\npressed the trigger.\n\nDoctor:"
        ),
        "{with}"
    );
    let without = readme("2026-12-23T08:59:12", "   ", None, false, &[], &[]);
    assert!(
        without.starts_with("Gremlin-Platforms diagnostics"),
        "an empty box writes nothing"
    );
}

fn section(id: &'static str, full: Result<&str, &str>) -> RunningSection {
    RunningSection {
        id,
        full: full.map(str::to_owned).map_err(str::to_owned),
        short: format!("{id}: counts only"),
    }
}

#[test]
fn running_now_follows_the_sections_and_the_selected_parts() {
    // Fails on old code: no Running now file.
    let sections = [
        section("memory", Ok("Working set 100 MB")),
        section("osc", Ok("OSC listens on 192.168.1.5:9000")),
        section("plugins", Ok("script C:\\x\\a.py")),
        section("health", Err("the call failed")),
    ];
    let none = Scope {
        profile: false,
        settings: false,
    };
    let text = running_now::build(&sections, none);
    assert!(text.contains("== Memory ==\nWorking set 100 MB"));
    assert!(!text.contains("192.168"), "network details need Settings");
    assert!(text.contains("osc: counts only") && text.contains("\"Settings\" isn't selected"));
    assert!(!text.contains("a.py") && text.contains("\"The open profile\" isn't selected"));
    assert!(text.contains("== Health findings ==\nCouldn't be read: the call failed"));
    assert!(text.contains("== State ==\nNot read."));
    let full = running_now::build(&sections, Scope::FULL);
    assert!(full.contains("192.168.1.5:9000") && full.contains("a.py"));
    // The sections come in the declared order.
    let at = |h: &str| full.find(h).expect(h);
    assert!(at("== State ==") < at("== Memory ==") && at("== Memory ==") < at("== OSC check =="));
}

struct Rows(RefCell<Vec<(String, bool)>>);

impl Rows {
    fn new(on: &[&str]) -> Self {
        Rows(RefCell::new(
            on.iter().map(|k| ((*k).to_owned(), true)).collect(),
        ))
    }
    fn is(&self, key: &str) -> bool {
        self.row_on(key)
    }
}

impl RowSwitch for Rows {
    fn row_on(&self, key: &str) -> bool {
        self.0.borrow().iter().any(|(k, on)| k == key && *on)
    }
    fn set_row(&self, key: &str, on: bool) {
        let mut rows = self.0.borrow_mut();
        rows.retain(|(k, _)| k != key);
        rows.push((key.to_owned(), on));
    }
}

#[test]
fn the_countdown_switches_on_path_user_actions_and_system_then_puts_the_persons_ticks_back() {
    // Fails on old code: the countdown traced the devices only.
    let rows = Rows::new(&["system", "files"]);
    let mut run = CountdownRows::start(&rows);
    assert!(rows.is("path") && rows.is("user-actions") && rows.is("system"));
    run.restore(&rows);
    assert!(!rows.is("path") && !rows.is("user-actions"));
    assert!(
        rows.is("system") && rows.is("files"),
        "the person's own ticks stay"
    );
    run.restore(&rows); // a second call changes nothing
    assert!(rows.is("system"));
}

#[test]
fn single_files_can_be_chosen_and_the_description_goes_into_the_zip() {
    // Fails on old code: `only_files` and `description` did not exist.
    let dir = temp("zip");
    std::fs::write(dir.join("logs/a.log"), "AAA").expect("w");
    std::fs::write(dir.join("logs/b.log"), "BBB").expect("w");
    let mut plan = plan_in(&dir);
    plan.versions = serde_json::json!({"program": "x"});
    plan.description = "It froze".into();
    plan.exports = vec![("Stick".into(), Ok(vec![1, 2, 3]))];
    plan.only_files = Some(vec!["logs/a.log".into(), "exports/Stick.gmap".into()]);
    let texts = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let got: Vec<&str> = texts.iter().map(|(n, _)| n.as_str()).collect();
    assert!(got.contains(&"logs/a.log") && !got.contains(&"logs/b.log"));
    assert!(got.contains(&"versions.json"), "the report is always in");
    assert!(texts[0]
        .1
        .starts_with("Please describe your issue here\nIt froze"));
    assert!(
        !texts[0].1.contains("logs/b.log"),
        "README lists only what is in"
    );
    let binary = binary_entries(&plan);
    assert_eq!(binary.len(), 1);
    assert_eq!(
        binary[0].1,
        vec![1, 2, 3],
        "the .gmap keeps its bytes (and so its pictures)"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

struct Running;

impl DiagSource for Running {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::Failed("none".into()))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::Failed("none".into()))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::Failed("none".into()))
    }
    fn devices(&self) -> serde_json::Value {
        serde_json::json!({})
    }
    fn versions(&self) -> serde_json::Value {
        serde_json::json!({})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        None
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok(String::new())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(Vec::new())
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok("state".into())
    }
    fn log_exception(&self, _: &str) {}
    fn window_count(&self) -> Option<usize> {
        Some(2)
    }
    fn running_now(&self) -> Vec<RunningSection> {
        vec![section("memory", Ok("100 MB"))]
    }
}

/// 01 S254: Running now comes from the program and belongs to the logs part; it is read apart
/// from the collect ([`Plan::read_running_now`], off the window's thread), never by
/// `collect_parts`. Fails on old code: `DiagSource::running_now` did not exist, and before
/// DIAG-FIX3 `collect_parts` read it (on the window's thread at Save).
#[test]
fn the_running_now_file_comes_from_the_program_and_belongs_to_the_logs_part() {
    let clock = gremlin_core::clock::program();
    let now = now_local(clock.as_ref()).expect("clock");
    let mut with = collect_parts(&["logs"], &Running, vec![], &now).expect("plan");
    assert!(with.running_now.is_empty(), "the collect leaves it");
    with.read_running_now(&Running);
    let texts = entries(&with, MAX_LOG_BYTES).expect("entries");
    let file = texts
        .iter()
        .find(|(n, _)| n == "running-now.txt")
        .expect("file");
    assert!(file.1.contains("== Memory ==\n100 MB"));
    assert_eq!(with.window_count, Some(2));
    let listed = files_by_part(&with);
    let logs = listed.iter().find(|p| p.id == "logs").expect("logs");
    assert!(names(logs).contains(&"running-now.txt"));
    let mut without = collect_parts(&["devices"], &Running, vec![], &now).expect("plan");
    without.read_running_now(&Running);
    assert!(
        without.running_now.is_empty(),
        "no logs part, no Running now"
    );
    assert!(!entries(&without, MAX_LOG_BYTES)
        .expect("entries")
        .iter()
        .any(|(n, _)| n == "running-now.txt"));
}

/// A program whose window's thread did not count the windows in time.
struct Busy;

impl DiagSource for Busy {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::Failed("none".into()))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::Failed("none".into()))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::Failed("none".into()))
    }
    fn devices(&self) -> serde_json::Value {
        serde_json::json!({})
    }
    fn versions(&self) -> serde_json::Value {
        serde_json::json!({})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        None
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok("Main: shown".into())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(Vec::new())
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok("state".into())
    }
    fn log_exception(&self, _: &str) {}
    fn window_count(&self) -> Option<usize> {
        None
    }
}

/// 01 S254 (after-checkpoint question 19 a): a window count the window's thread did not give in
/// time is unknown, never 0: window-state.txt starts by saying so, and the screenshots get no
/// estimated row. Fails on the old code: the count was a plain number, so a busy window thread
/// read as no window open and the zip said nothing about it.
#[test]
fn an_unknown_window_count_is_said_so_not_written_as_none() {
    let clock = gremlin_core::clock::program();
    let now = now_local(clock.as_ref()).expect("clock");
    let plan = collect_parts(&["logs", "screenshots"], &Busy, vec![], &now).expect("plan");
    assert_eq!(plan.window_count, None);
    let texts = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let state = texts
        .iter()
        .find(|(n, _)| n == "window-state.txt")
        .expect("window-state.txt");
    assert_eq!(
        state.1,
        "Open windows: unknown (the window thread did not answer in 3 s)\nMain: shown"
    );
    let listed = files_by_part(&plan);
    assert!(
        listed
            .iter()
            .filter(|p| p.id == "screenshots")
            .all(|p| p.files.is_empty()),
        "no estimate without a count"
    );
}

/// 01 S251, T19: choosing the screenshots' one row takes every window's picture (they are taken
/// only when the zip is written, so the tree can't name them). Fails on the old code: a chosen
/// list named only what it held, so the pictures were left out.
#[test]
fn the_screenshots_row_takes_every_picture() {
    let mut plan = Plan {
        screenshots: vec![
            ("Main".into(), Ok(vec![0x89, b'P'])),
            ("Live Log".into(), Ok(vec![0x89, b'N'])),
        ],
        ..Plan::default()
    };
    plan.only_files = Some(vec![SHOTS_ROW.into()]);
    let names: Vec<String> = binary_entries(&plan).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["screenshots/Main.png", "screenshots/Live Log.png"]);
    plan.only_files = Some(vec!["logs/system.log".into()]);
    assert!(binary_entries(&plan).is_empty(), "not chosen: no pictures");
}

/// Only the logs part, with `only` chosen.
fn logs_plan(dir: &std::path::Path, only: &[&str]) -> Plan {
    let mut plan = plan_in(dir);
    plan.unticked = PARTS
        .iter()
        .filter(|p| p.id != "logs")
        .map(|p| p.id.to_owned())
        .collect();
    plan.only_files = Some(only.iter().map(|n| (*n).to_owned()).collect());
    plan
}

/// 01 S252: the check of a plan reads only the files whose result isn't kept: a log already
/// checked (same path, size and modified time) is not read again, even when its text changed
/// behind an unchanged size and time (the proof it wasn't read); a changed or new one is, and
/// the kept findings still count. Fails on the old code: there was no `check_plan` (the module
/// doesn't build), and a check that read a kept file again would find the second address.
#[test]
fn the_check_of_a_plan_reads_only_what_is_new() {
    let dir = temp("checkplan");
    let a = dir.join("logs").join("a.log");
    std::fs::write(&a, "mail a@example.com\n").expect("w");
    std::fs::write(dir.join("logs/b.log"), "fine\n").expect("w");
    let cache = PrivacyCache::new();
    let checked = |only: &[&str]| {
        let plan = logs_plan(&dir, only);
        // The files named while their text was read and checked now (a kept one is not).
        let read = RefCell::new(Vec::new());
        let report = cache
            .check_plan(&plan, &context(), &|_, _, name| {
                if !name.is_empty() {
                    read.borrow_mut().push(name.to_owned());
                }
            })
            .expect("checked");
        (report, read.into_inner())
    };
    let (first, read) = checked(&["logs/a.log"]);
    assert_eq!(first.count(crate::privacy_check::Kind::Email), 1);
    assert!(read.contains(&"logs/a.log".to_owned()), "{read:?}");
    assert!(!read.contains(&"logs/b.log".to_owned()), "not chosen");
    // The same length, another address, the old modified time: the key is the same.
    let stamp = std::fs::metadata(&a)
        .and_then(|m| m.modified())
        .expect("time");
    std::fs::write(&a, "mail z@example.org\n").expect("w");
    std::fs::File::options()
        .write(true)
        .open(&a)
        .and_then(|f| f.set_modified(stamp))
        .expect("time back");
    let (second, read) = checked(&["logs/a.log", "logs/b.log"]);
    let emails: Vec<&str> = second
        .findings
        .iter()
        .filter(|f| f.kind == crate::privacy_check::Kind::Email)
        .map(|f| f.text.as_str())
        .collect();
    assert_eq!(emails.len(), 1, "the kept result still counts: {emails:?}");
    assert!(emails[0].contains("a@example.com"), "{emails:?}");
    assert!(
        !emails.iter().any(|e| e.contains("z@example.org")),
        "a kept file is not read again"
    );
    assert!(read.contains(&"logs/b.log".to_owned()), "{read:?}");
    assert!(!read.contains(&"logs/a.log".to_owned()), "kept: {read:?}");
    assert!(cache.knows(&FileKey::of_file(&a).expect("key")));
    // A changed file is read again.
    std::fs::write(&a, "mail z@example.org\nmore\n").expect("w");
    let (third, read) = checked(&["logs/a.log"]);
    assert!(read.contains(&"logs/a.log".to_owned()), "{read:?}");
    assert!(third
        .findings
        .iter()
        .any(|f| f.text.contains("z@example.org")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S240 (DIAG-FIX3-LEFT 5): a save's check reads each text once and checks the very text the
/// zip writes. A log the dialog's check kept, whose text then changed behind the same size and
/// modified time (its key is the same), is checked again from the text read now, so the new
/// address is found; the texts handed to the write are the ones checked, README.txt first with
/// their sizes, and the zip written from them holds them. Fails on the old code: there was no
/// `check_and_read` (a save checked through `check_plan`, which reuses a kept file's result by
/// its key, and the zip read the file again); a mutation that reuses a kept result by its key
/// alone misses the new address.
#[test]
fn a_saves_check_reads_each_text_once_and_checks_that_text() {
    let dir = temp("readonce");
    let a = dir.join("logs").join("a.log");
    std::fs::write(&a, "mail a@example.com\n").expect("w");
    let cache = PrivacyCache::new();
    let plan = logs_plan(&dir, &["logs/a.log"]);
    let first = cache
        .check_plan(&plan, &context(), &|_, _, _| {})
        .expect("checked");
    assert_eq!(first.count(crate::privacy_check::Kind::Email), 1);
    let stamp = std::fs::metadata(&a)
        .and_then(|m| m.modified())
        .expect("time");
    std::fs::write(&a, "mail z@example.org\n").expect("w");
    std::fs::File::options()
        .write(true)
        .open(&a)
        .and_then(|f| f.set_modified(stamp))
        .expect("time back");
    assert!(
        cache.knows(&FileKey::of_file(&a).expect("key")),
        "the same key"
    );
    let told = RefCell::new(Vec::new());
    let (report, texts) = cache
        .check_and_read(&plan, &context(), &|_, _, name| {
            told.borrow_mut().push(name.to_owned());
        })
        .expect("checked");
    let emails: Vec<&str> = report
        .findings
        .iter()
        .filter(|f| f.kind == crate::privacy_check::Kind::Email)
        .map(|f| f.text.as_str())
        .collect();
    assert_eq!(emails.len(), 1, "{emails:?}");
    assert!(
        emails[0].contains("z@example.org"),
        "the text read now is checked: {emails:?}"
    );
    assert!(told.borrow().contains(&"logs/a.log".to_owned()), "{told:?}");
    let entries = texts.entries();
    assert_eq!(entries[0].0, "README.txt");
    let log = entries
        .iter()
        .find(|(n, _)| n == "logs/a.log")
        .expect("the log");
    assert_eq!(log.1, "mail z@example.org\n");
    assert!(entries[0].1.contains("logs/a.log"), "{}", entries[0].1);
    // The zip writes those very texts: the file changes once more after the read, and the write
    // of the texts read (never of the file again) holds the checked line, not the new one.
    std::fs::write(&a, "mail late@example.net\n").expect("w");
    let dest = dir.join("once.zip");
    let stamp = crate::process_paths::LocalTime {
        year: 2026,
        month: 12,
        day: 23,
        hour: 9,
        minute: 0,
        second: 0,
        microsecond: 0,
    };
    super::zip_write::write_entries(&plan, texts.entries(), &dest, &stamp).expect("written");
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&dest).expect("zip")).expect("archive");
    let mut text = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("logs/a.log").expect("entry"), &mut text)
        .expect("text");
    assert_eq!(text, "mail z@example.org\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S252: a path keeps only its newest result (a growing log doesn't pile up results for the
/// program's run), and every result goes when the check is asked against other names or
/// folders. Fails on the old code: each size of a log stayed kept beside the older ones.
#[test]
fn the_cache_keeps_one_result_per_path() {
    let dir = temp("onekey");
    let log = dir.join("logs").join("system.log");
    let cache = PrivacyCache::new();
    let check = |plan: &Plan| {
        cache
            .check_plan(plan, &context(), &|_, _, _| {})
            .expect("checked")
    };
    std::fs::write(&log, "one\n").expect("w");
    let plan = logs_plan(&dir, &["logs/system.log"]);
    check(&plan);
    let old = FileKey::of_file(&log).expect("key");
    assert!(cache.knows(&old));
    std::fs::write(&log, "one\ntwo\n").expect("w");
    check(&plan);
    let new = FileKey::of_file(&log).expect("key");
    assert!(cache.knows(&new) && !cache.knows(&old), "the old key went");
    let held = cache.len();
    std::fs::write(&log, "one\ntwo\nthree\n").expect("w");
    check(&plan);
    assert_eq!(
        cache.len(),
        held,
        "one result for the path, not one per size"
    );
    // The same size and time, other text: kept while the check is asked the same way ...
    let stamp = std::fs::metadata(&log)
        .and_then(|m| m.modified())
        .expect("time");
    std::fs::write(&log, "x@example.com\n").expect("w");
    std::fs::File::options()
        .write(true)
        .open(&log)
        .and_then(|f| f.set_modified(stamp))
        .expect("time back");
    let email = |report: crate::privacy_check::PrivacyReport| {
        report.count(crate::privacy_check::Kind::Email)
    };
    assert_eq!(email(check(&plan)), 0, "kept");
    // ... and read again once it is asked against other folders.
    let mut moved = plan.clone();
    moved.folders = user_folders(r"C:\Users\Other");
    assert_eq!(email(check(&moved)), 1, "other folders: the results went");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S240: the check reads the texts the zip writes, even for a file whose result is kept:
/// Running now's settings lines are in full while the settings file is chosen, on the second
/// check (settings kept) as on the first. Fails on the old code: the second check left the kept
/// settings file out of the plan, so Running now's settings lines were checked short and the
/// network address there went unreported.
#[test]
fn the_check_reads_the_texts_the_zip_writes_when_a_file_is_kept() {
    let dir = temp("sametexts");
    std::fs::write(dir.join("configuration.json"), "{}").expect("w");
    let mut plan = plan_in(&dir);
    plan.unticked = PARTS
        .iter()
        .filter(|p| p.id != "logs" && p.id != "settings")
        .map(|p| p.id.to_owned())
        .collect();
    plan.running_now = vec![section("osc", Ok("OSC listens on 192.168.1.5:9000"))];
    plan.only_files = Some(vec![
        "settings/configuration.json".into(),
        running_now::FILE_NAME.into(),
    ]);
    let cache = PrivacyCache::new();
    let network = |report: &crate::privacy_check::PrivacyReport| {
        report
            .findings
            .iter()
            .filter(|f| f.file == running_now::FILE_NAME)
            .count()
    };
    let first = cache
        .check_plan(&plan, &context(), &|_, _, _| {})
        .expect("first");
    assert!(network(&first) > 0, "{first:?}");
    let second = cache
        .check_plan(&plan, &context(), &|_, _, _| {})
        .expect("second");
    assert_eq!(network(&second), network(&first), "{second:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S240, S132: a chosen file that can't be read when the zip is written keeps its note: the
/// settings file's "not read" note and a device export's "not exported" note go in, and README
/// lists them. Fails on the old code: the note's name wasn't on the chosen list, so the file
/// vanished from the zip with no word.
#[test]
fn a_chosen_file_that_cannot_be_read_leaves_its_note() {
    let dir = temp("notes");
    // A folder where the settings file should be: listed, but it can't be read as a file.
    std::fs::create_dir_all(dir.join("configuration.json")).expect("folder");
    let mut plan = plan_in(&dir);
    plan.exports = vec![("Stick".into(), Err("Export failed".into()))];
    plan.only_files = Some(vec![
        "settings/configuration.json".into(),
        "exports/Stick.gmap".into(),
    ]);
    let texts = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let got: Vec<&str> = texts.iter().map(|(n, _)| n.as_str()).collect();
    assert!(got.contains(&"settings/not-read.txt"), "{got:?}");
    assert!(got.contains(&"exports/Stick.not-exported.txt"), "{got:?}");
    assert!(
        texts[0].1.contains("settings/not-read.txt"),
        "README lists it"
    );
    // And the other way round: listed as failed, exported at save time.
    plan.exports = vec![("Stick".into(), Ok(vec![7]))];
    plan.only_files = Some(vec!["exports/Stick.not-exported.txt".into()]);
    assert_eq!(binary_entries(&plan).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S212, S213, S251: a copy chosen by name that a rotation renames before the save stays in
/// the zip under its new name only: it is found by the modified time the dialog listed (a rename
/// keeps it), and its old name, which now holds a file nobody chose, goes. Fails on the old code:
/// chosen files were matched by name only, so `trace.log.1` named the countdown's trace and the
/// copy the person chose (now `trace.log.2`) was left out; and before DIAG-FIX4 the old name
/// stayed chosen, so a plain save zipped the unchosen file.
#[test]
fn a_chosen_copy_that_a_rotation_renames_stays_chosen() {
    let dir = temp("renamed");
    let logs = dir.join("logs");
    let copy = logs.join("trace.log.1");
    std::fs::write(&copy, "the previous run\n").expect("w");
    let hour_ago = gremlin_core::clock::program().now() - std::time::Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(&copy)
        .and_then(|f| f.set_modified(hour_ago))
        .expect("an hour old");
    let time = |path: &std::path::Path| {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .expect("time")
    };
    let listed = vec![("logs/trace.log.1".to_owned(), time(&copy))];
    // A rotation: the chosen copy becomes .2, and the trace written since becomes .1.
    std::fs::rename(&copy, logs.join("trace.log.2")).expect("rotate");
    std::fs::write(&copy, "the countdown's trace\n").expect("w");
    let mut plan = logs_plan(&dir, &["logs/trace.log.1"]);
    plan.follow_renamed(&listed);
    let chosen = plan.only_files.clone().expect("chosen");
    assert!(
        chosen.contains(&"logs/trace.log.2".to_owned()),
        "{chosen:?}"
    );
    assert!(
        !chosen.contains(&"logs/trace.log.1".to_owned()),
        "the old name holds a file nobody chose: {chosen:?}"
    );
    let texts = entries(&plan, MAX_LOG_BYTES).expect("entries");
    assert!(
        texts
            .iter()
            .any(|(n, t)| n == "logs/trace.log.2" && t.contains("the previous run")),
        "the chosen copy is in the zip"
    );
    assert!(
        !texts
            .iter()
            .any(|(_, t)| t.contains("the countdown's trace")),
        "the unchosen file stays out"
    );
    // A copy still under its listed name adds nothing.
    let kept = logs.join("trace.log.2");
    let mut same = logs_plan(&dir, &["logs/trace.log.2"]);
    same.follow_renamed(&[("logs/trace.log.2".to_owned(), time(&kept))]);
    assert_eq!(same.only_files, Some(vec!["logs/trace.log.2".to_owned()]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An hour-old file at `path` with `text`, stamped `at` (or an hour ago); its stamp.
fn stamped(
    path: &std::path::Path,
    text: &str,
    at: Option<std::time::SystemTime>,
) -> std::time::SystemTime {
    std::fs::write(path, text).expect("w");
    let at = at.unwrap_or_else(|| {
        gremlin_core::clock::program().now() - std::time::Duration::from_secs(3600)
    });
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.set_modified(at))
        .expect("stamp");
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .expect("time")
}

/// 01 S212, S251 (REVIEW-DIAG3 2, 6): two chosen copies that one rotation renames (.1 to .2, .2
/// to .3) are both kept under their new names, the name one gave up and the other took stays,
/// and the new .1 nobody chose goes; a file of another log that happens to have a chosen copy's
/// time is never taken for it. Fails on the old code: the old .1 stayed chosen, and a renamed
/// copy was matched by its time alone, so `other.log` (same time, another log) went in.
#[test]
fn a_renamed_copy_is_found_only_among_copies_of_its_own_log() {
    let dir = temp("renamedbase");
    let logs = dir.join("logs");
    let hour = std::time::Duration::from_secs(3600);
    let first = stamped(&logs.join("trace.log.1"), "chosen one\n", None);
    let second = stamped(
        &logs.join("trace.log.2"),
        "chosen two\n",
        Some(first - hour),
    );
    let listed = vec![
        ("logs/trace.log.1".to_owned(), first),
        ("logs/trace.log.2".to_owned(), second),
    ];
    // The rotation: .2 becomes .3, .1 becomes .2, and a new .1 is written.
    std::fs::rename(logs.join("trace.log.2"), logs.join("trace.log.3")).expect("rotate 2");
    std::fs::rename(logs.join("trace.log.1"), logs.join("trace.log.2")).expect("rotate 1");
    std::fs::write(logs.join("trace.log.1"), "nobody chose this\n").expect("w");
    let mut plan = logs_plan(&dir, &["logs/trace.log.1", "logs/trace.log.2"]);
    plan.follow_renamed(&listed);
    let mut chosen = plan.only_files.clone().expect("chosen");
    chosen.sort();
    assert_eq!(chosen, ["logs/trace.log.2", "logs/trace.log.3"]);
    // Another log with a chosen copy's time: never taken for it.
    let gone = stamped(
        &logs.join("system.log.1"),
        "chosen, then deleted\n",
        Some(first - hour * 2),
    );
    stamped(&logs.join("other.log"), "another log\n", Some(gone));
    std::fs::remove_file(logs.join("system.log.1")).expect("rotated out");
    let mut plan = logs_plan(&dir, &["logs/system.log.1"]);
    plan.follow_renamed(&[("logs/system.log.1".to_owned(), gone)]);
    assert_eq!(
        plan.only_files,
        Some(vec!["logs/system.log.1".to_owned()]),
        "a file of another log is not the chosen copy"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S213 (T16): every row the countdown switches on is a real Trace row; a key the tracer
/// doesn't know switches nothing on and says nothing. A guard: it fails when a core row key is
/// renamed and this list isn't.
#[test]
fn every_countdown_row_is_a_trace_row() {
    for key in COUNTDOWN_ROWS {
        assert!(
            gremlin_core::trace::Row::from_key(key).is_some(),
            "{key} is no Trace row"
        );
    }
}

/// 01 S254 (SF3): without The open profile, state.txt and a trace log in the Logs part say only
/// that a profile is open; with it, both keep the name. Fails on the old code: both kept
/// "Hornet.xml".
#[test]
fn without_the_open_profile_the_zip_names_no_profile_in_state_or_the_trace_log() {
    let dir = temp("profile_line");
    std::fs::write(
        dir.join("logs").join("trace.log"),
        "13:01:02.345  State  Profile: Hornet.xml, running\n13:01:03.000  State  Log When Not Responding: on\n",
    )
    .expect("trace.log");
    let texts = |unticked: &[&str]| {
        let plan = Plan {
            unticked: unticked.iter().map(|s| (*s).to_owned()).collect(),
            state: "Program: version 1\nProfile: Hornet.xml, not running\n".into(),
            ..plan_in(&dir)
        };
        entries(&plan, MAX_LOG_BYTES).expect("entries")
    };
    let text_of = |list: &[(String, String)], name: &str| {
        list.iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| panic!("no {name}"))
    };
    let without = texts(&["profile"]);
    assert_eq!(
        text_of(&without, "state.txt"),
        "Program: version 1\nA profile is open; it is not running.\n"
    );
    let trace = text_of(&without, "logs/trace.log");
    assert!(!trace.contains("Hornet"), "{trace}");
    assert!(
        trace.contains("A profile is open; it is running."),
        "{trace}"
    );
    assert!(trace.contains("Log When Not Responding: on"), "{trace}");
    let with = texts(&[]);
    assert!(text_of(&with, "state.txt").contains("Profile: Hornet.xml, not running"));
    assert!(text_of(&with, "logs/trace.log").contains("Hornet.xml"));
}

/// 01 S254 (SF3 fix 3): Running now is read only when its file is among the chosen ones. Fails on
/// the old code: a save of one log still sampled every thread, HidHide and OSC.
#[test]
fn running_now_is_read_only_when_its_file_is_chosen() {
    let clock = gremlin_core::clock::program();
    let now = now_local(clock.as_ref()).expect("clock");
    let read = |only: Option<Vec<&str>>| {
        let mut plan = collect_parts(&["logs"], &Running, vec![], &now).expect("plan");
        plan.only_files = only.map(|l| l.into_iter().map(str::to_owned).collect());
        plan.read_running_now(&Running);
        !plan.running_now.is_empty()
    };
    assert!(!read(Some(vec!["logs/system.log"])), "another log only");
    assert!(read(Some(vec!["logs/system.log", "running-now.txt"])));
    assert!(read(None), "the dialog's list reads it for its row");
}

/// 01 S251 (SF3 fix 3): only the logs have older copies. A profile, a device export or a picture
/// named `-before-`, `.old` or `.bak` is the person's file: not older, and Suggested takes it.
/// A log with the same name part is still an older copy. Fails on the old code: every part's
/// names were tested, so these were never Suggested.
#[test]
fn only_logs_have_older_copies_so_a_profile_named_before_is_suggested() {
    let dir = temp("older_only_logs");
    std::fs::write(dir.join("logs").join("a-before-x.log"), "x").expect("log");
    std::fs::write(dir.join("logs").join("system.log.1"), "x").expect("log");
    let plan = Plan {
        profile_name: "Hornet-before-update.xml".into(),
        profile_text: Some("<profile/>".into()),
        exports: vec![
            ("Stick.old".into(), Ok(b"GMAP".to_vec())),
            ("Stick-before-1".into(), Ok(b"GMAP".to_vec())),
        ],
        ..plan_in(&dir)
    };
    let found = files_by_part(&plan);
    let part = |id: &str| found.iter().find(|p| p.id == id).expect("part");
    for id in ["profile", "exports"] {
        assert!(part(id).files.iter().all(|f| !f.older), "{id}");
    }
    let logs = part("logs");
    let older = |name: &str| {
        logs.files
            .iter()
            .find(|f| f.name == name)
            .expect(name)
            .older
    };
    assert!(older("logs/a-before-x.log") && older("logs/system.log.1"));
    for last_run_clean in [true, false] {
        let chosen = suggested(&found, last_run_clean);
        for want in [
            ("profile", "profile/Hornet-before-update.xml"),
            ("exports", "exports/Stick.old.gmap"),
            ("exports", "exports/Stick-before-1.gmap"),
        ] {
            assert!(
                chosen.iter().any(|(p, n)| (*p, n.as_str()) == want),
                "{want:?} when clean is {last_run_clean}: {chosen:?}"
            );
        }
    }
}

/// 01 S251 (SF3 fix 3, finding nit 1): the zip's end record is counted once, not once per file.
/// Fails on the old code: `zip_estimate` of each row carried its own end record, so a tree
/// summing its rows ran 22 bytes over for every file but one.
#[test]
fn the_end_record_is_counted_once_in_a_zips_estimate() {
    let rows = [
        row("a.log", "Log", 1700, false),
        row("b.log", "Log", 1700, false),
        row("c.log", "Log", 1700, false),
    ];
    let entries: u64 = rows.iter().map(entry_estimate).sum();
    assert_eq!(zip_estimate(&rows), entries + ZIP_END_BYTES);
    assert_eq!(entry_estimate(&rows[0]), 100 + 76 + 10);
}

/// An empty logs folder still lists the texts the program makes, and no log (finding: no test).
#[test]
fn an_empty_logs_folder_lists_the_made_texts_and_no_log() {
    let dir = temp("empty_logs");
    let plan = Plan {
        state: "s".into(),
        ..plan_in(&dir)
    };
    let found = files_by_part(&plan);
    let logs = found.iter().find(|p| p.id == "logs").expect("logs");
    assert_eq!(
        names(logs),
        ["window-state.txt", "recent-window-events.txt", "state.txt"]
    );
}

/// A log that vanishes between the list and the save does not fail the save, and leaves a note
/// (finding: no test; after-checkpoint question 22 added the note, see
/// `a_chosen_log_removed_before_the_save_leaves_a_note`).
#[test]
fn a_log_that_vanished_since_the_list_does_not_fail_the_save() {
    let dir = temp("vanished");
    std::fs::write(dir.join("logs").join("gone.log"), "x").expect("log");
    std::fs::write(dir.join("logs").join("stays.log"), "y").expect("log");
    let mut plan = plan_in(&dir);
    plan.only_files = Some(vec!["logs/gone.log".into(), "logs/stays.log".into()]);
    assert!(names(&files_by_part(&plan)[1]).contains(&"logs/gone.log"));
    std::fs::remove_file(dir.join("logs").join("gone.log")).expect("remove");
    let texts = entries(&plan, MAX_LOG_BYTES).expect("the save still works");
    assert!(texts.iter().any(|(n, _)| n == "logs/stays.log"));
    assert!(!texts.iter().any(|(n, _)| n == "logs/gone.log"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A-DIAG-4 / question 22 (01 S240: a file that can't be read leaves its note): a chosen log
/// that is gone when the zip is made keeps a `logs/<name>.not-read.txt` entry saying so, and
/// README lists it; a log nobody chose and a made text (no `logs/` folder) get none. Fails on
/// the old code: the zip held no entry for the missing log, and nothing told the person.
#[test]
fn a_chosen_log_removed_before_the_save_leaves_a_note() {
    let dir = temp("removed_note");
    std::fs::write(dir.join("logs").join("a.log"), "a").expect("log");
    std::fs::write(dir.join("logs").join("b.log"), "b").expect("log");
    let mut plan = plan_in(&dir);
    plan.only_files = Some(vec![
        "logs/a.log".into(),
        "logs/b.log".into(),
        "state.txt".into(),
    ]);
    std::fs::remove_file(dir.join("logs").join("a.log")).expect("remove");
    let texts = entries(&plan, MAX_LOG_BYTES).expect("the save still works");
    let note = texts
        .iter()
        .find(|(n, _)| n == "logs/a.log.not-read.txt")
        .expect("the note entry");
    assert!(
        note.1.contains("a.log was gone when the zip was made"),
        "{}",
        note.1
    );
    assert!(
        texts[0].1.contains("logs/a.log.not-read.txt"),
        "README lists it"
    );
    assert!(texts.iter().any(|(n, _)| n == "logs/b.log"));
    let got: Vec<&str> = texts.iter().map(|(n, _)| n.as_str()).collect();
    assert!(!got.contains(&"logs/b.log.not-read.txt"), "{got:?}");
    assert!(!got.contains(&"state.txt.not-read.txt"), "{got:?}");
    // A plan that takes every file has no list of chosen names, so no notes.
    plan.only_files = None;
    let all = entries(&plan, MAX_LOG_BYTES).expect("entries");
    assert!(!all.iter().any(|(n, _)| n.ends_with(".not-read.txt")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Question 20: a file longer than the cap has `capped` set (the dialog says "last 8 MB"), a
/// small one does not. Fails on the old code: the field did not exist.
#[test]
fn a_row_says_when_the_file_is_cut_at_the_cap() {
    let dir = temp("capped_flag");
    let big = std::fs::File::create(dir.join("logs").join("big.log")).expect("log");
    big.set_len(MAX_LOG_BYTES + 1).expect("sparse");
    drop(big);
    let exact = std::fs::File::create(dir.join("logs").join("exact.log")).expect("log");
    exact.set_len(MAX_LOG_BYTES).expect("sparse");
    drop(exact);
    std::fs::write(dir.join("logs").join("small.log"), "x").expect("log");
    let found = files_by_part(&plan_in(&dir));
    let logs = found.iter().find(|p| p.id == "logs").expect("logs");
    let capped = |name: &str| {
        logs.files
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("{name}"))
            .capped
    };
    assert!(capped("logs/big.log"));
    assert!(!capped("logs/exact.log"), "exactly the cap is whole");
    assert!(!capped("logs/small.log"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Question 26: the save worker's panic has its own words, and they are not the write-failure
/// sentence. Fails on the old code: `SAVE_PANIC_TEXT` did not exist, and a panic showed
/// `failure_text`.
#[test]
fn the_save_panic_text_does_not_blame_the_folder() {
    assert_eq!(SAVE_PANIC_TEXT, "The zip couldn't be made (see the log).");
    let write_failure = failure_text(std::path::Path::new("C:/out/x.zip"), None);
    assert!(write_failure.contains("couldn't be written"));
    assert!(!SAVE_PANIC_TEXT.contains("written"));
    assert!(!SAVE_PANIC_TEXT.starts_with(FAILURE_LEAD));
}

/// The deterministic stand-in for a program log used by the estimate test: lines of the shape
/// the program writes, with varying numbers (`system.log` is the user's, never copied; this
/// generator was matched to it by ratio only: 16.4 times smaller, against 18.3 measured).
fn sample_log() -> String {
    let mut seed = 0x1234_5678_u32;
    let mut t = 8 * 3600 + 59 * 60 + 12_u32;
    let mut out = String::new();
    for _ in 0..8000 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let r = seed >> 16;
        t += r & 3;
        out.push_str(&format!(
            "2026-12-23 {:02}:{:02}:{:02}.000 INFO input: axis {} on device {} moved to {}, mode Default\n",
            t / 3600 % 24,
            t / 60 % 60,
            t % 60,
            (r >> 4) % 8,
            (r >> 8) % 3,
            (r >> 3) & 15
        ));
    }
    out
}

/// The real zip's size for one text entry of `name`.
fn real_zip_size(dir: &std::path::Path, name: &str, text: &str) -> u64 {
    let dest = dir.join("one.zip");
    let stamp = crate::process_paths::LocalTime {
        year: 2026,
        month: 12,
        day: 23,
        hour: 9,
        minute: 0,
        second: 0,
        microsecond: 0,
    };
    super::zip_write::write_entries(
        &Plan::default(),
        &[(name.to_owned(), text.to_owned())],
        &dest,
        &stamp,
    )
    .expect("written");
    std::fs::metadata(&dest).expect("zip").len()
}

/// Question 25 (DIAGZIP-ESTIMATE): the estimate for a log and for a profile is within a quarter
/// of what the zip writer makes. Real samples: the repo's `test/unit/xml/profile_simple.xml`
/// (3,538 bytes), and a program log (the stand-in above). Fails on the old code: the ratios were
/// unnamed numbers, and `suggest::LOG_RATIO` and `PROFILE_RATIO` did not exist.
#[test]
fn the_estimates_are_near_what_the_zip_writer_makes() {
    let dir = temp("estimates");
    let profile = include_str!("../../../../../test/unit/xml/profile_simple.xml");
    let log = sample_log();
    let cases = [
        ("logs/system.log", "Log", log.as_str(), suggest::LOG_RATIO),
        (
            "profile/profile_simple.xml",
            "Profile",
            profile,
            suggest::PROFILE_RATIO,
        ),
    ];
    for (name, kind, text, ratio) in cases {
        let estimate = zip_estimate(&[row(name, kind, text.len() as u64, false)]);
        let real = real_zip_size(&dir, name, text);
        assert!(
            estimate.abs_diff(real) * 4 <= real,
            "{kind}: estimate {estimate} against real {real}"
        );
        // The estimate is made from the named ratio.
        assert!(estimate >= (text.len() as u64).div_ceil(ratio), "{kind}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A-DIAG-1 (01 S251: a row never holds more than 8 MB). Fails on the old code: `read_tail` did
/// not exist, and the read it was cut from ran `read_to_end` after the seek, so a log that grew
/// after its size was read came back whole.
#[test]
fn a_log_that_grew_after_the_size_read_is_still_cut_at_the_cap() {
    let grown: Vec<u8> = (0..3000u32).map(|i| (i % 251) as u8).collect();
    // The size read said 1000; by the read the file was 3000. The last `max` bytes of the 1000.
    let mut file = std::io::Cursor::new(grown.clone());
    let data = read_tail(&mut file, 1000, 500).expect("read");
    assert_eq!(data.len(), 500);
    assert_eq!(data, grown[500..1000]);
    // A file under the cap whose size was read short is cut at the cap too.
    let mut file = std::io::Cursor::new(grown.clone());
    let data = read_tail(&mut file, 100, 500).expect("read");
    assert_eq!(data.len(), 500);
    // A file that did not grow is read whole.
    let mut file = std::io::Cursor::new(grown[..300].to_vec());
    assert_eq!(read_tail(&mut file, 300, 500).expect("read"), grown[..300]);
}

/// A-DIAG-5. Fails on the old code: `PartFiles` had no `problem`, and `logs_rows` turned a
/// folder that couldn't be read into an empty list with `unwrap_or_default`.
#[test]
fn an_unreadable_logs_folder_is_told_by_the_listing() {
    let dir = Path::new("C:/data/logs");
    // A real refusal carries its Windows code (ERROR_ACCESS_DENIED = 5), as a folder read gives it.
    let denied = std::io::Error::from_raw_os_error(5);
    let why = file_rows::sorted_paths(dir, Err(denied)).expect_err("a problem, not an empty list");
    // The Windows-style error writes the path as Python's repr does: each \ doubled.
    assert!(why.contains(r"C:\\data\\logs"), "{why}");
    let sorted = file_rows::sorted_paths(
        dir,
        Ok(vec![PathBuf::from("b.log"), PathBuf::from("A.log")]),
    )
    .expect("sorted");
    assert_eq!(sorted, [PathBuf::from("A.log"), PathBuf::from("b.log")]);
    // A folder that reads has no problem.
    let tmp = temp("readable_logs");
    let found = files_by_part(&plan_in(&tmp));
    assert!(found.iter().all(|p| p.problem.is_none()));
    let _ = std::fs::remove_dir_all(&tmp);
}

/// A-DIAG-7 (c): a log over the 8 MB cap lists the cap's size, the part the zip takes. Fails on
/// the old code only if the cap is dropped from the row; it pins what no test did.
#[test]
fn a_log_over_the_cap_lists_the_capped_size() {
    let dir = temp("over_cap");
    let big = std::fs::File::create(dir.join("logs").join("big.log")).expect("log");
    big.set_len(MAX_LOG_BYTES + 1024 * 1024).expect("sparse");
    drop(big);
    let found = files_by_part(&plan_in(&dir));
    let logs = found.iter().find(|p| p.id == "logs").expect("logs");
    let row = logs
        .files
        .iter()
        .find(|f| f.name == "logs/big.log")
        .expect("row");
    assert_eq!(row.bytes, MAX_LOG_BYTES);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A-DIAG-7 (a): the tree's estimate against a real zip. A wrong ratio in `packed` (the old
/// tests used hand-set sizes and a hand-written answer) fails here: the real zip must be no
/// bigger than the estimate, and the estimate no more than half as big again.
#[test]
fn the_estimate_covers_the_real_zip_for_logs_and_gmaps() {
    let dir = temp("estimate");
    let line = "2026-12-23 08:59:12 INFO input: button 3 pressed on device 0, mode Default\n";
    let log = line.repeat(2 * 1024 * 1024 / line.len());
    std::fs::write(dir.join("logs").join("system.log"), &log).expect("log");
    // A device export is a zip already: bytes that do not shrink.
    let mut seed = 0x1234_5678_u32;
    let gmap: Vec<u8> = (0..1024 * 1024)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        })
        .collect();
    let mut plan = plan_in(&dir);
    plan.exports = vec![("Stick".into(), Ok(gmap))];
    let rows: Vec<FileRow> = files_by_part(&plan)
        .into_iter()
        .flat_map(|p| p.files)
        .collect();
    let estimate = zip_estimate(&rows);
    let texts = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let dest = dir.join("real.zip");
    let stamp = crate::process_paths::LocalTime {
        year: 2026,
        month: 12,
        day: 23,
        hour: 9,
        minute: 0,
        second: 0,
        microsecond: 0,
    };
    super::zip_write::write_entries(&plan, &texts, &dest, &stamp).expect("written");
    let real = std::fs::metadata(&dest).expect("zip").len();
    assert!(real <= estimate, "real {real} over the estimate {estimate}");
    assert!(
        estimate * 2 <= real * 3,
        "the estimate {estimate} is over 1.5 times the real {real}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
