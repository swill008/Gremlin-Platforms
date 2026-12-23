// SPDX-License-Identifier: GPL-3.0-only

//! The previous-run record (01 S233) over temp folders. None of these existed before:
//! `previous_run` is a new file, so every case fails to compile on the old code.

#![allow(
    clippy::disallowed_methods,
    reason = "tests set file times in real time"
)]

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::SystemClock;

use super::*;
use crate::log_capture::capture;

/// A fresh empty logs folder for one test.
fn logs(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prevrun-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn file_at(dir: &Path, name: &str, age_secs: u64) {
    let file = fs::File::create(dir.join(name)).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(age_secs))
        .unwrap();
}

#[test]
fn a_first_start_with_no_marker_is_clean_and_writes_one() {
    let dir = logs("first");
    let record = Record::new();
    let previous = record.start(&dir, &SystemClock);
    assert!(previous.clean);
    assert_eq!(previous.last_start, None);
    let marker = fs::read_to_string(dir.join(MARKER)).unwrap();
    assert!(marker.lines().next().unwrap().contains('T'), "{marker}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_left_marker_gives_not_clean_with_the_newest_dump_and_the_crash_line() {
    let dir = logs("left");
    // The earlier run: started, never exited cleanly.
    Record::new().start(&dir, &SystemClock);
    file_at(&dir, "crash-20261201-100000.dmp", 3600);
    file_at(&dir, "crash-20261212-093005.dmp", 5);
    file_at(&dir, "notes.dmp", 1);
    let line = format!(
        "{} Crash in native code: exception 0xC0000005 at 0x1 on thread 7; minidump crash-20261212-093005.dmp",
        stamp(SystemTime::now() + Duration::from_secs(60))
    );
    fs::write(
        dir.join("crash.log"),
        format!("2000-01-01 00:00:00 Crash in native code: an old one\n{line}\n"),
    )
    .unwrap();

    let record = Record::new();
    let mut previous = None;
    let lines = capture(|| previous = Some(record.start(&dir, &SystemClock)));
    let previous = previous.unwrap();
    assert!(!previous.clean);
    assert_eq!(previous.dump.as_deref(), Some("crash-20261212-093005.dmp"));
    assert_eq!(previous.crash_line.as_deref(), Some(line.as_str()));
    assert!(previous.last_start.is_some());
    // The same answer is kept for `state`.
    assert_eq!(record.previous(), previous);
    assert_eq!(record.previous().json()["clean"], false);
    // One Warning line in the system log with the start, the dump and the line.
    let warned: Vec<_> = lines
        .iter()
        .filter(|l| l.target == "system" && l.level == ::log::Level::Warn)
        .collect();
    assert_eq!(warned.len(), 1, "{lines:?}");
    assert!(warned[0].text.contains("did not end cleanly"));
    assert!(warned[0].text.contains("crash-20261212-093005.dmp"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_crash_line_from_before_the_last_start_is_not_named() {
    let dir = logs("oldline");
    Record::new().start(&dir, &SystemClock);
    fs::write(
        dir.join("crash.log"),
        "2000-01-01 00:00:00 Crash in native code: an old one\n",
    )
    .unwrap();
    let previous = Record::new().start(&dir, &SystemClock);
    assert!(!previous.clean);
    assert_eq!(previous.crash_line, None);
    assert_eq!(previous.dump, None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_clean_exit_removes_the_marker_and_the_next_start_is_clean() {
    let dir = logs("clean");
    let record = Record::new();
    record.start(&dir, &SystemClock);
    assert!(dir.join(MARKER).exists());
    record.clean_exit();
    assert!(!dir.join(MARKER).exists());
    // Twice is fine.
    record.clean_exit();
    // A requested restart is the same: the marker went before the new copy starts.
    let next = Record::new().start(&dir, &SystemClock);
    assert!(next.clean);
    let _ = fs::remove_dir_all(&dir);
}

/// 01 S251: Suggested asks the program's own record whether the last run ended cleanly.
/// Fails on the old code: there was no `last_run_clean`, so Save Diagnostics always took the
/// last run as clean.
#[test]
fn last_run_clean_follows_what_this_start_found() {
    let left = logs("left-for-suggested");
    fs::write(left.join(MARKER), "2026-12-22T10:00:00\npid 1\n").unwrap();
    GLOBAL.start(&left, &SystemClock);
    let after_a_crash = last_run_clean();
    // Put the program's record back as a clean start finds it.
    let fresh = logs("fresh-for-suggested");
    GLOBAL.start(&fresh, &SystemClock);
    GLOBAL.clean_exit();
    assert!(!after_a_crash);
    assert!(last_run_clean());
    let _ = fs::remove_dir_all(&left);
    let _ = fs::remove_dir_all(&fresh);
}

#[test]
fn a_logs_folder_that_cannot_be_made_does_not_stop_the_start() {
    let dir = logs("blocked");
    let blocked = dir.join("not-a-folder");
    fs::write(&blocked, "x").unwrap();
    let record = Record::new();
    let lines = capture(|| {
        assert!(record.start(&blocked, &SystemClock).clean);
    });
    assert!(lines.iter().any(|l| l.text.contains("marker")), "{lines:?}");
    // Nothing to remove, and no panic.
    record.clean_exit();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn state_carries_the_four_fields() {
    let previous = PreviousExit {
        clean: false,
        last_start: Some("2026-12-22T10:00:00".into()),
        dump: Some("crash-1.dmp".into()),
        crash_line: None,
    };
    assert_eq!(
        previous.json(),
        json!({"clean": false, "last_start": "2026-12-22T10:00:00",
               "dump": "crash-1.dmp", "crash_line": null})
    );
    assert_eq!(PreviousExit::clean().json()["last_start"], Value::Null);
}

#[test]
fn the_doctor_check_warns_after_an_unclean_run_and_is_ok_otherwise() {
    assert_eq!(check_result(&PreviousExit::clean()).result, Outcome::Ok);
    let unclean = PreviousExit {
        clean: false,
        last_start: Some("2026-12-22T10:00:00".into()),
        dump: Some("crash-1.dmp".into()),
        crash_line: None,
    };
    let got = check_result(&unclean);
    assert_eq!(got.result, Outcome::Warning);
    assert!(got.detail.contains("crash-1.dmp"));
    assert_eq!(checks()[0].page, "01");
}

#[test]
fn the_lists_are_newest_first() {
    let dir = logs("lists");
    fs::write(
        dir.join("crash.log"),
        "2026-12-01 10:00:00 first\n  at frame\n2026-12-02 10:00:00 second\n",
    )
    .unwrap();
    fs::write(
        dir.join("system.log"),
        "2026-12-01 10:00:00      ERROR Panic on a at x:1:1: one\nbacktrace\n\
         2026-12-02 10:00:00       INFO fine\n\
         2026-12-03 10:00:00      ERROR Panic on b at x:2:2: two\n",
    )
    .unwrap();
    assert_eq!(
        crash_log_lines(&dir),
        vec![
            "2026-12-02 10:00:00 second".to_owned(),
            "2026-12-01 10:00:00 first".to_owned()
        ]
    );
    let panics = panic_lines(&dir);
    assert_eq!(panics.len(), 2);
    assert!(panics[0].contains("Panic on b"));
    let _ = fs::remove_dir_all(&dir);
}

/// 01 S249, 13 S140: crash.log's and system.log's older copies are read too, newest first.
/// Fails on the old code, which read crash.log and system.log only.
#[test]
fn the_lists_take_the_older_copies_too() {
    let dir = logs("copies");
    fs::write(dir.join("crash.log"), "2026-12-03 10:00:00 newest\n").unwrap();
    fs::write(dir.join("crash.log.1"), "2026-12-02 10:00:00 older\n").unwrap();
    fs::write(dir.join("crash.log.2"), "2026-12-01 10:00:00 oldest\n").unwrap();
    fs::write(
        dir.join("system.log.1"),
        "2026-12-01 10:00:00      ERROR Panic on a at x:1:1: in the copy\n",
    )
    .unwrap();
    assert_eq!(
        crash_log_lines(&dir),
        [
            "2026-12-03 10:00:00 newest",
            "2026-12-02 10:00:00 older",
            "2026-12-01 10:00:00 oldest"
        ]
    );
    let panics = panic_lines(&dir);
    assert_eq!(panics.len(), 1);
    assert!(panics[0].contains("in the copy"));
    let _ = fs::remove_dir_all(&dir);
}

/// 01 S233, S249: after the check has read them, crash.log rotates once it is over the size
/// (keeping the number of older copies) and the crash dumps keep the newest N; a crash.log
/// under the size is left as it is. Fails on the old code: crash.log was only ever appended
/// to and the dumps were never removed (no `tidy`).
#[test]
fn tidy_rotates_crash_log_over_the_size_and_keeps_the_newest_dumps() {
    let dir = logs("tidy");
    for (n, age) in [(1, 400), (2, 300), (3, 200), (4, 100)] {
        file_at(&dir, &format!("crash-2026120{n}-100000.dmp"), age);
    }
    let small = Limits {
        max_bytes: 100,
        copies: 2,
    };
    fs::write(dir.join("crash.log"), "2026-12-01 10:00:00 short\n").unwrap();
    tidy(&dir, small, 2);
    assert!(
        dir.join("crash.log").exists(),
        "under the size: not rotated"
    );
    assert!(!dir.join("crash.log.1").exists());
    let mut dumps: Vec<String> = files_matching(&dir, is_crash_dump)
        .into_iter()
        .map(|f| f.file)
        .collect();
    dumps.sort();
    assert_eq!(
        dumps,
        ["crash-20261203-100000.dmp", "crash-20261204-100000.dmp"]
    );
    // Over the size: the next start rotates it, and the lines are still read from the copy.
    fs::write(
        dir.join("crash.log"),
        format!("2026-12-01 10:00:00 {}\n", "x".repeat(200)),
    )
    .unwrap();
    tidy(&dir, small, 2);
    assert!(!dir.join("crash.log").exists());
    assert!(dir.join("crash.log.1").exists());
    assert_eq!(crash_log_lines(&dir).len(), 1);
    let _ = fs::remove_dir_all(&dir);
}
