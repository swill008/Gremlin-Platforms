// SPDX-License-Identifier: GPL-3.0-only

//! The log check (01 S236, setting 19) over system log lines in the log's own format. Every
//! case fails on the old code: the doctor had no checks (the module did not exist).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gremlin_core::doctor::Doctor;

use super::*;

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| (*l).to_owned()).collect()
}

const SINCE: &str = "2026-12-22 15:00:00";

/// 01 S236: an error since this start is a warning with its time; errors from before the
/// start and lines of other levels are not.
#[test]
fn an_error_since_this_start_is_a_warning_and_older_ones_are_not() {
    let log = owned(&[
        "2026-12-22 14:59:59      ERROR The last run's error",
        "2026-12-22 15:00:01    WARNING A warning is not an error",
        "2026-12-22 15:00:02      ERROR Could not open the device file",
        "  a second line of that message",
        "2026-12-22 15:03:04   CRITICAL The output driver stopped",
        "2026-12-22 15:04:05      ERROR Could not open the device file",
    ]);
    let found = lines(&log, SINCE, &[]);
    let got: Vec<(Outcome, &str)> = found
        .iter()
        .map(|l| (l.result, l.detail.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                Outcome::Warning,
                "\"Could not open the device file\" (2 times, last at 15:04:05)."
            ),
            (
                Outcome::Warning,
                "\"The output driver stopped\" (at 15:03:04)."
            ),
        ]
    );
    assert!(found.iter().all(|l| l.fix == ERROR_FIX && l.area == "logs"));

    let quiet = lines(&owned(&["2026-12-22 14:00:00      ERROR Old"]), SINCE, &[]);
    assert_eq!(quiet.len(), 1);
    assert_eq!(quiet[0].result, Outcome::Ok);
    assert_eq!(quiet[0].detail, "No errors in system.log since this start.");
}

/// Setting 19: an error on the allowed list is counted, names its to-do and is not a warning.
#[test]
fn an_allowed_error_is_counted_with_its_to_do_and_is_not_a_warning() {
    let log = owned(&[
        "2026-12-22 15:00:02      ERROR Known start error: the tray icon",
        "2026-12-22 15:00:03      ERROR Known start error: the tray icon",
    ]);
    let allowed = [("Known start error", "212")];
    let found = lines(&log, SINCE, &allowed);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].result, Outcome::Ok);
    assert_eq!(
        found[0].detail,
        "No errors in system.log since this start other than 2 on the allowed list (to-do 212)."
    );
    // Every allowed line names its to-do.
    assert!(ALLOWED
        .iter()
        .all(|(text, todo)| !text.is_empty() && !todo.is_empty()));
}

/// More than [`SHOWN`] different errors: the rest are counted in one line.
#[test]
fn past_the_shown_errors_the_rest_are_counted() {
    let log: Vec<String> = (0..SHOWN + 3)
        .map(|n| format!("2026-12-22 15:10:00      ERROR Error number {n}"))
        .collect();
    let found = lines(&log, SINCE, &[]);
    assert_eq!(found.len(), SHOWN + 1);
    assert_eq!(
        found[SHOWN].detail,
        "3 more different errors since this start."
    );
}

/// The check reads `system.log.1` first, then `system.log`, from the logs folder, from the
/// start's time on.
#[test]
fn the_check_reads_the_rotated_log_first_from_the_start_on() {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-doctor-logs-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The start's time as the log writes it, one minute before the lines below.
    let started = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let at =
        |secs: u64| gremlin_core::log::stamp(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
    std::fs::write(
        dir.join("system.log.1"),
        format!(
            "{}      ERROR Before the start\r\n{}      ERROR In the old file\r\n",
            at(1_799_999_000),
            at(1_800_000_060)
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("system.log"),
        format!("{}      ERROR In the new file\r\n", at(1_800_000_120)),
    )
    .unwrap();
    let doctor = Doctor::new();
    for c in checks(dir.clone(), started) {
        doctor.register(c);
    }
    let found = doctor.run(Some(AREA), &Scope::FULL).checks;
    let _ = std::fs::remove_dir_all(&dir);
    let details: Vec<&str> = found.iter().map(|l| l.detail.as_str()).collect();
    assert_eq!(details.len(), 2, "{details:?}");
    assert!(details[0].starts_with("\"In the old file\""));
    assert!(details[1].starts_with("\"In the new file\""));
}

/// 01 S249: with more than one older copy kept, the check reads every copy, oldest first, so
/// an error from before two rotations during this run still counts. Fails on the old code,
/// which read only `system.log.1` (the error in `system.log.2` was missed).
#[test]
fn the_check_reads_every_older_copy_oldest_first() {
    let dir = std::env::temp_dir().join(format!("gremlin-doctor-copies-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let started = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let at =
        |secs: u64| gremlin_core::log::stamp(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
    for (name, secs, text) in [
        ("system.log.2", 1_800_000_010, "In the oldest copy"),
        ("system.log.1", 1_800_000_020, "In the newer copy"),
        ("system.log", 1_800_000_030, "In the log"),
    ] {
        std::fs::write(
            dir.join(name),
            format!("{}      ERROR {text}\r\n", at(secs)),
        )
        .unwrap();
    }
    let doctor = Doctor::new();
    for c in checks(dir.clone(), started) {
        doctor.register(c);
    }
    let found = doctor.run(Some(AREA), &Scope::FULL).checks;
    let _ = std::fs::remove_dir_all(&dir);
    let details: Vec<&str> = found.iter().map(|l| l.detail.as_str()).collect();
    assert_eq!(details.len(), 3, "{details:?}");
    assert!(
        details[0].starts_with("\"In the oldest copy\""),
        "{details:?}"
    );
    assert!(details[1].starts_with("\"In the newer copy\""));
    assert!(details[2].starts_with("\"In the log\""));
}
