// SPDX-License-Identifier: GPL-3.0-only

//! The tour build's Save Diagnostics pieces (01 S251-S254, S213; T1, T14-T17, T19). Every test
//! fails on the old code: the functions and fields did not exist, so the module does not compile
//! there.

use std::cell::{Cell, RefCell};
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
    plan.window_count = 3;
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
        path: None,
    }
}

fn tree() -> Vec<PartFiles> {
    vec![
        PartFiles {
            id: REPORT_ID,
            label: "Report",
            fixed: true,
            files: vec![row("README.txt", "Text", 10, false)],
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
        },
        PartFiles {
            id: "screenshots",
            label: "Shots",
            fixed: false,
            files: vec![row("screenshots/a.png", "Picture", 5, false)],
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

#[test]
fn the_privacy_cache_checks_a_file_once_and_reports_progress() {
    // Fails on old code: `PrivacyCache` did not exist.
    let cache = PrivacyCache::new();
    let text = "mail me at someone@example.com\nfine\n";
    let key = FileKey::of_text("logs/a.log", text);
    let item = |t: &'static str| CheckItem {
        key: FileKey::of_text("logs/a.log", t),
        name: "logs/a.log",
        text: t,
    };
    let steps = RefCell::new(Vec::new());
    let first = cache.check(
        &[item("mail me at someone@example.com\nfine\n")],
        &context(),
        &|d, t, n| {
            steps.borrow_mut().push((d, t, n.to_owned()));
        },
    );
    assert_eq!(first.count(crate::privacy_check::Kind::Email), 1);
    assert_eq!(first.findings[0].file, "logs/a.log");
    assert_eq!(first.findings[0].line, 1);
    let len = text.len() as u64;
    assert_eq!(
        *steps.borrow(),
        [(0, len, String::new()), (len, len, "logs/a.log".to_owned())]
    );
    assert!(cache.knows(&key));
    // The second time the stored result is used: the same report, the cache not grown.
    let second = cache.check(
        &[item("mail me at someone@example.com\nfine\n")],
        &context(),
        &|_, _, _| {},
    );
    assert_eq!(second, first);
    assert_eq!(cache.len(), 1);
}

#[test]
fn a_changed_file_has_another_key_than_the_old_one() {
    // Fails on old code: no `FileKey`.
    let cache = PrivacyCache::new();
    let a = FileKey::of_text("x", "one");
    let b = FileKey::of_text("x", "two");
    assert_ne!(a, b, "same size, other text: another key");
    let dir = temp("key");
    let path = dir.join("logs/s.log");
    std::fs::write(&path, "abc").expect("w");
    let k1 = FileKey::of_file(&path).expect("key");
    std::fs::write(&path, "abcd").expect("w");
    assert_ne!(FileKey::of_file(&path).expect("key"), k1, "the size moved");
    let calls = Cell::new(0);
    let item = |k: FileKey| CheckItem {
        key: k,
        name: "s",
        text: "plain",
    };
    cache.check(&[item(a.clone())], &context(), &|_, _, _| {
        calls.set(calls.get() + 1)
    });
    assert!(cache.knows(&a) && !cache.knows(&b));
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
    fn window_count(&self) -> usize {
        2
    }
    fn running_now(&self) -> Vec<RunningSection> {
        vec![section("memory", Ok("100 MB"))]
    }
}

#[test]
fn the_running_now_file_comes_from_the_program_and_belongs_to_the_logs_part() {
    // Fails on old code: `DiagSource::running_now` did not exist.
    let clock = gremlin_core::clock::program();
    let now = now_local(clock.as_ref()).expect("clock");
    let with = collect_parts(&["logs"], &Running, vec![], &now).expect("plan");
    let texts = entries(&with, MAX_LOG_BYTES).expect("entries");
    let file = texts
        .iter()
        .find(|(n, _)| n == "running-now.txt")
        .expect("file");
    assert!(file.1.contains("== Memory ==\n100 MB"));
    assert_eq!(with.window_count, 2);
    let listed = files_by_part(&with);
    let logs = listed.iter().find(|p| p.id == "logs").expect("logs");
    assert!(names(logs).contains(&"running-now.txt"));
    let without = collect_parts(&["devices"], &Running, vec![], &now).expect("plan");
    assert!(!entries(&without, MAX_LOG_BYTES)
        .expect("entries")
        .iter()
        .any(|(n, _)| n == "running-now.txt"));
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

/// 01 S252: the check of a plan reads only the files whose result isn't kept: a log already
/// checked (same path, size and modified time) is not read again, a changed or new one is, and
/// the kept findings still count. Fails on the old code: no `check_plan`, and FileRow had no
/// path to key a file by before reading it.
#[test]
fn the_check_of_a_plan_reads_only_what_is_new() {
    let dir = temp("checkplan");
    std::fs::write(dir.join("logs/a.log"), "mail a@example.com\n").expect("w");
    std::fs::write(dir.join("logs/b.log"), "fine\n").expect("w");
    let cache = PrivacyCache::new();
    let checked = |only: &[&str]| {
        let mut plan = plan_in(&dir);
        plan.unticked = PARTS
            .iter()
            .filter(|p| p.id != "logs")
            .map(|p| p.id.to_owned())
            .collect();
        plan.only_files = Some(only.iter().map(|n| (*n).to_owned()).collect());
        // The files whose text was read now (a kept one adds no bytes).
        let read = RefCell::new(Vec::new());
        let before = Cell::new(0_u64);
        let report = cache
            .check_plan(plan, &context(), &|done, _, name| {
                if done > before.get() {
                    read.borrow_mut().push(name.to_owned());
                }
                before.set(done);
            })
            .expect("checked");
        (report, read.into_inner())
    };
    let (first, read) = checked(&["logs/a.log"]);
    assert_eq!(first.count(crate::privacy_check::Kind::Email), 1);
    assert!(read.contains(&"logs/a.log".to_owned()), "{read:?}");
    assert!(!read.contains(&"logs/b.log".to_owned()), "not chosen");
    let (second, read) = checked(&["logs/a.log", "logs/b.log"]);
    assert_eq!(
        second.count(crate::privacy_check::Kind::Email),
        1,
        "the kept result still counts"
    );
    assert_eq!(second.findings[0].file, "logs/a.log");
    assert!(read.contains(&"logs/b.log".to_owned()), "{read:?}");
    assert!(!read.contains(&"logs/a.log".to_owned()), "kept: {read:?}");
    assert!(
        read.contains(&"README.txt".to_owned()),
        "the report is checked too"
    );
    let a_key = FileKey::of_file(&dir.join("logs").join("a.log")).expect("key");
    assert!(cache.knows(&a_key));
    // A changed file is read again.
    std::fs::write(dir.join("logs/a.log"), "mail a@example.com\nmore\n").expect("w");
    let (_, read) = checked(&["logs/a.log"]);
    assert!(read.contains(&"logs/a.log".to_owned()), "{read:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
