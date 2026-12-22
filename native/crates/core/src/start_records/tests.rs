// SPDX-License-Identifier: GPL-3.0-only

//! The capped start records (01 S238, 02 S154). Every test fails on the old code:
//! `start_records` did not exist, so none of them compiles on it.

use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::clock::SystemClock;

/// A fresh logs folder, removed when dropped.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("gremlin-start-records-{}-{n}", std::process::id()));
        Self(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn environment(driver: &str) -> Value {
    json!({"graphics": [{"name": "NVIDIA", "driver_version": driver}], "administrator": false})
}

#[test]
fn only_the_last_twenty_starts_are_kept_oldest_first() {
    let dir = Dir::new();
    for n in 0..25 {
        append_start(&dir.0, &format!("t{n:02}"), &environment("1"), &SystemClock).unwrap();
    }
    let starts = read_starts(&dir.0);
    assert_eq!(starts.len(), KEEP_STARTS);
    assert_eq!(starts[0].time, "t05");
    assert_eq!(starts[19].time, "t24");
}

#[test]
fn starts_read_back_with_their_environment() {
    let dir = Dir::new();
    append_start(&dir.0, "a", &environment("32.0.1"), &SystemClock).unwrap();
    append_start(&dir.0, "b", &environment("32.0.2"), &SystemClock).unwrap();
    let starts = read_starts(&dir.0);
    assert_eq!(starts.len(), 2);
    assert_eq!(
        starts[0].environment["graphics"][0]["driver_version"],
        json!("32.0.1")
    );
    assert_eq!(
        starts[1].environment["graphics"][0]["driver_version"],
        json!("32.0.2")
    );
}

#[test]
fn past_the_shared_cap_the_file_written_drops_its_oldest_lines() {
    let dir = Dir::new();
    let long = "x".repeat(1000);
    // 250 lines of about 1 KB are more than the cap: the oldest went while writing.
    for n in 0..250 {
        let line = format!("{n:03} {long}");
        append(&dir.0, Record::DeviceHistory, &line, &SystemClock).unwrap();
    }
    let history_path = path(&dir.0, Record::DeviceHistory);
    assert!(std::fs::metadata(&history_path).unwrap().len() <= SHARED_CAP_BYTES);
    // The environment file now shares the cap: the next device line pushes more history out.
    let environment_line = environment("1").to_string();
    append(
        &dir.0,
        Record::Environments,
        &environment_line,
        &SystemClock,
    )
    .unwrap();
    append(
        &dir.0,
        Record::DeviceHistory,
        &format!("new {long}"),
        &SystemClock,
    )
    .unwrap();
    let history = std::fs::read_to_string(&history_path).unwrap();
    let env_bytes = std::fs::metadata(path(&dir.0, Record::Environments))
        .unwrap()
        .len();
    assert!(history.len() as u64 + env_bytes <= SHARED_CAP_BYTES);
    assert!(!history.starts_with("000 "), "the oldest line went");
    assert!(history.lines().last().unwrap().starts_with("new "));
}

#[test]
fn the_newest_line_stays_even_when_it_alone_is_over_the_cap() {
    let lines = vec!["old".to_owned(), "y".repeat(SHARED_CAP_BYTES as usize + 10)];
    let kept = trimmed(lines, None, 0);
    assert_eq!(kept.len(), 1);
    assert!(kept[0].starts_with('y'));
}

#[test]
fn a_line_with_a_break_in_it_stays_one_line() {
    let dir = Dir::new();
    append(&dir.0, Record::DeviceHistory, "a\nb", &SystemClock).unwrap();
    let text = std::fs::read_to_string(path(&dir.0, Record::DeviceHistory)).unwrap();
    assert_eq!(text, "a b\n");
}

#[test]
fn a_full_device_history_never_shrinks_the_environments() {
    let dir = Dir::new();
    let long = "x".repeat(1000);
    // The history fills the whole cap first.
    for n in 0..250 {
        append(
            &dir.0,
            Record::DeviceHistory,
            &format!("{n:03} {long}"),
            &SystemClock,
        )
        .unwrap();
    }
    for n in 0..3 {
        append_start(&dir.0, &format!("t{n}"), &environment("1"), &SystemClock).unwrap();
    }
    // On the old code each start dropped its own older lines and only one record stayed.
    assert_eq!(read_starts(&dir.0).len(), 3);
}
