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

/// A file whose time is `ahead_secs` after now (a dump the unclean run wrote after its start).
fn file_ahead(dir: &Path, name: &str, ahead_secs: u64) {
    let file = fs::File::create(dir.join(name)).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(ahead_secs))
        .unwrap();
}

#[test]
fn a_left_marker_gives_not_clean_with_the_newest_dump_and_the_crash_line() {
    let dir = logs("left");
    // The earlier run: started, never exited cleanly.
    Record::new().start(&dir, &SystemClock);
    // Only a dump written since that start is from the crash; the older one is not named.
    file_at(&dir, "crash-20261201-100000.dmp", 3600);
    file_ahead(&dir, "crash-20261212-093005.dmp", 5);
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

/// 01 S233 (answer 30): a dump from an earlier crash is not named for this one. Fails on the
/// old code: the newest dump in the folder was named whatever its time.
#[test]
fn a_dump_from_before_the_unclean_run_started_is_not_named() {
    let dir = logs("olddump");
    Record::new().start(&dir, &SystemClock);
    file_at(&dir, "crash-20261201-100000.dmp", 3600);
    let record = Record::new();
    let mut previous = None;
    let lines = capture(|| previous = Some(record.start(&dir, &SystemClock)));
    let previous = previous.unwrap();
    assert!(!previous.clean);
    assert_eq!(previous.dump, None);
    assert!(
        check_result(&previous)
            .detail
            .contains("newest crash dump none since then;"),
        "{}",
        check_result(&previous).detail
    );
    assert!(
        lines
            .iter()
            .any(|l| l.text.contains("newest crash dump none since then;")),
        "{lines:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// 01 S233 (answer 31): a marker that is there but can't be read is not "clean": a Warning
/// goes to system.log and the doctor line says the state is not known. Fails on the old code:
/// the read error was taken for a clean last run, with no line.
#[test]
fn a_marker_that_cannot_be_read_is_a_warning_and_not_known() {
    let dir = logs("unreadable");
    // A folder in the marker's place: reading it fails with something other than "not found".
    fs::create_dir_all(dir.join(MARKER)).unwrap();
    let record = Record::new();
    let lines = capture(|| {
        assert!(record.start(&dir, &SystemClock).clean);
    });
    assert!(
        lines.iter().any(|l| l.target == "system"
            && l.level == ::log::Level::Warn
            && l.text.contains("state is not known")),
        "{lines:?}"
    );
    let got = record.result();
    assert_eq!(got.result, Outcome::Warning);
    assert!(
        got.detail.starts_with("The last run's state is not known."),
        "{}",
        got.detail
    );
    // Not the clean verdict. (The folder in the marker's place also stops this run's marker, so
    // the detail's second sentence rightly says the marker "that tells the next start whether
    // this run ended cleanly" could not be put in place.)
    assert!(
        !got.detail.contains("The last run ended cleanly."),
        "{}",
        got.detail
    );
    // A missing marker is still a clean first start.
    let fresh = logs("unreadable-fresh");
    let again = Record::new();
    let _ = capture(|| {
        again.start(&fresh, &SystemClock);
    });
    assert_eq!(again.result().result, Outcome::Ok);
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&fresh);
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
    let _global = GLOBAL_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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

/// A-DC-4a: the fix text is plain words; it names no control command. Fails on the old code:
/// it read "crash.list names the dumps and lines; ...".
#[test]
fn the_fix_text_names_no_command() {
    let unclean = PreviousExit {
        clean: false,
        last_start: None,
        dump: None,
        crash_line: None,
    };
    let fix = check_result(&unclean).fix;
    assert!(!fix.contains("crash.list"), "{fix}");
    assert!(fix.contains("Save Diagnostics"), "{fix}");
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

/// A marker the way an earlier run left it: the start time and the process id.
fn marker_of(dir: &Path, pid: u32) -> String {
    let text = format!("2026-12-22T10:00:00\npid {pid}\n");
    fs::write(dir.join(MARKER), &text).unwrap();
    text
}

/// 01 S233: a second copy on one data folder (started with Continue) does not read the first
/// copy's marker as a crash, does not overwrite it and does not remove it at its own exit; so
/// when the first copy later crashes, the next start still sees it. Fails on the old code: it
/// read every marker as a crash, overwrote it, and removed it at its own clean exit.
#[test]
fn a_second_copy_leaves_the_running_copys_marker_alone() {
    let dir = logs("second-copy");
    let text = marker_of(&dir, 4242);
    let first_is_running = |pid: u32| pid == 4242;
    let second = Record::new();
    let lines = capture(|| {
        let previous = second.start_checking(&dir, &SystemClock, &first_is_running);
        assert!(previous.clean, "the first copy is running, not crashed");
    });
    assert!(
        lines.iter().all(|l| l.level != ::log::Level::Warn),
        "no crash warning: {lines:?}"
    );
    assert_eq!(second.state(), MarkerState::Shared(4242));
    assert_eq!(fs::read_to_string(dir.join(MARKER)).unwrap(), text);
    // Its own clean exit removes nothing: the marker is still the first copy's.
    second.clean_exit();
    assert_eq!(fs::read_to_string(dir.join(MARKER)).unwrap(), text);
    // The first copy crashes (never removes it): the next start sees it.
    let third = Record::new().start_checking(&dir, &SystemClock, &|_| false);
    assert!(!third.clean);
    assert_eq!(third.last_start.as_deref(), Some("2026-12-22T10:00:00"));
    // The doctor says the copy keeps no marker of its own.
    let shown = check_result_for(&PreviousExit::clean(), &MarkerState::Shared(4242));
    assert_eq!(shown.result, Outcome::Ok);
    assert!(shown.detail.contains("4242"), "{}", shown.detail);
    let _ = fs::remove_dir_all(&dir);
}

/// A marker with this process's own id, or no id, or one that is not a running Gremlin copy,
/// is a crash. Fails on the old code only in that the id was never read.
#[test]
fn a_marker_without_a_running_owner_is_a_crash() {
    let dir = logs("no-owner");
    fs::write(dir.join(MARKER), "2026-12-22T10:00:00\n").unwrap();
    assert!(
        !Record::new()
            .start_checking(&dir, &SystemClock, &|_| true)
            .clean
    );
    fs::write(dir.join(MARKER), "2026-12-22T10:00:00\npid x\n").unwrap();
    assert!(
        !Record::new()
            .start_checking(&dir, &SystemClock, &|_| true)
            .clean
    );
    // The real question: this very process is not "another copy", and the test program is
    // not a `gremlin_platforms.exe`.
    assert!(!copy_is_running(std::process::id()));
    assert!(!copy_is_running(0));
    marker_of(&dir, std::process::id());
    assert!(!Record::new().start(&dir, &SystemClock).clean);
    let _ = fs::remove_dir_all(&dir);
}

/// 01 S233, S236: a marker that can be read but is read-only is replaced (removed first), so
/// the next start is not told again that the last run crashed. Fails on the old code: the
/// write over it failed, the old marker stayed, and every later start said "not clean".
#[test]
fn a_read_only_marker_is_replaced_not_reported_at_every_start() {
    let dir = logs("read-only");
    marker_of(&dir, 1);
    let path = dir.join(MARKER);
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    let record = Record::new();
    assert!(!record.start_checking(&dir, &SystemClock, &|_| false).clean);
    assert_eq!(record.state(), MarkerState::Written);
    record.clean_exit();
    let next = Record::new().start_checking(&dir, &SystemClock, &|_| false);
    assert!(next.clean, "the stale marker was replaced and then removed");
    let _ = fs::remove_dir_all(&dir);
}

/// 01 S233, S236: a marker that can be neither replaced nor written is told: a Warning line,
/// and the doctor warns (also when the last run was clean). Fails on the old code: the write
/// failure was only a log line, the doctor said "ended cleanly" and a clean answer next time.
#[test]
fn a_marker_that_cannot_be_put_in_place_makes_the_doctor_warn() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = logs("locked");
    marker_of(&dir, 1);
    // Held open without sharing: it can be read here but not removed or written.
    let hold = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(dir.join(MARKER))
        .unwrap();
    let record = Record::new();
    let lines = capture(|| {
        assert!(!record.start_checking(&dir, &SystemClock, &|_| false).clean);
    });
    drop(hold);
    let MarkerState::Failed(why) = record.state() else {
        panic!("the marker should not have been put in place");
    };
    assert!(!why.is_empty());
    assert!(
        lines.iter().any(|l| l.level == ::log::Level::Warn
            && l.text.contains("Could not write the previous-run marker")),
        "{lines:?}"
    );
    // This run owns no marker, so its exit removes nothing.
    record.clean_exit();
    assert!(dir.join(MARKER).exists());
    let shown = check_result_for(&record.previous(), &record.state());
    assert_eq!(shown.result, Outcome::Warning);
    assert!(
        shown.detail.contains("could not be put in place"),
        "{}",
        shown.detail
    );
    // A clean last run with a marker that could not be written is a Warning too.
    let clean = check_result_for(&PreviousExit::clean(), &MarkerState::Failed("x".into()));
    assert_eq!(clean.result, Outcome::Warning);
    assert!(clean.detail.starts_with("The last run ended cleanly."));
    let _ = fs::remove_dir_all(&dir);
}

/// 01 S248: lowering **Crash dumps to keep** prunes at once, not at the next start; another
/// settings change does nothing. Fails on the old code: the dumps were pruned only at start.
#[test]
fn lowering_crash_dumps_to_keep_prunes_at_once() {
    use gremlin_core::config::{PropertyType, Value};
    let dir = logs("setting");
    for (n, age) in [(1, 500), (2, 400), (3, 300), (4, 200), (5, 100)] {
        file_at(&dir, &format!("crash-2026120{n}-100000.dmp"), age);
    }
    let path = dir.join("configuration.json");
    let config = Arc::new(Config::open(path, Arc::new(SystemClock)));
    for (name, default, max) in [("crash-dumps", 5, 100), ("copies", 1, 10)] {
        let range = serde_json::Map::from_iter([
            ("min".to_owned(), json!(1)),
            ("max".to_owned(), json!(max)),
        ]);
        config
            .register(
                "global",
                "logs",
                name,
                PropertyType::Int,
                Value::Int(default),
                "",
                range,
                false,
            )
            .unwrap();
    }
    follow_dumps_kept(&config, &dir);
    let dumps = || files_matching(&dir, is_crash_dump).len();
    // A change of another setting is not this one.
    config
        .set("global", "logs", "copies", Value::Int(3))
        .unwrap();
    assert_eq!(dumps(), 5);
    config
        .set("global", "logs", "crash-dumps", Value::Int(2))
        .unwrap();
    assert_eq!(dumps(), 2);
    let kept: Vec<String> = files_matching(&dir, is_crash_dump)
        .into_iter()
        .map(|f| f.file)
        .collect();
    assert_eq!(
        kept,
        ["crash-20261205-100000.dmp", "crash-20261204-100000.dmp"]
    );
    // Raising it again removes nothing and brings nothing back.
    config
        .set("global", "logs", "crash-dumps", Value::Int(9))
        .unwrap();
    assert_eq!(dumps(), 2);
    let _ = fs::remove_dir_all(&dir);
}

/// 01 S233, S249: a crash dump that can't be removed is told and the others still go; the
/// newest dump the check names and the marker's crash line survive the tidy at start. Fails on
/// the old code: one locked dump ended the prune.
#[test]
fn the_start_names_the_newest_dump_then_tidies_and_a_locked_dump_is_told() {
    use std::os::windows::fs::OpenOptionsExt;
    let _global = GLOBAL_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = logs("start-order");
    marker_of(&dir, 1);
    for n in 1..=8 {
        file_at(&dir, &format!("crash-2026120{n}-100000.dmp"), 1000 - n * 10);
    }
    let hold = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(dir.join("crash-20261201-100000.dmp"))
        .unwrap();
    let mut previous = None;
    let lines = capture(|| previous = Some(at_start(&dir)));
    drop(hold);
    GLOBAL.clean_exit();
    let previous = previous.unwrap();
    assert!(!previous.clean);
    assert_eq!(previous.dump.as_deref(), Some("crash-20261208-100000.dmp"));
    assert!(dir.join("crash-20261208-100000.dmp").exists());
    assert!(
        lines.iter().any(|l| l.level == ::log::Level::Warn
            && l.text
                .contains("Could not remove the crash dump crash-20261201-100000.dmp")),
        "{lines:?}"
    );
    // The default keeps 5: the locked oldest is the only one older that is left.
    let left: Vec<String> = files_matching(&dir, is_crash_dump)
        .into_iter()
        .map(|f| f.file)
        .collect();
    assert_eq!(left.len(), 6, "{left:?}");
    assert!(left.contains(&"crash-20261201-100000.dmp".to_owned()));
    let _ = fs::remove_dir_all(&dir);
}
