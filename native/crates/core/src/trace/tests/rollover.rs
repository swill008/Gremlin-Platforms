// SPDX-License-Identifier: GPL-3.0-only

//! trace.log's rollover (01 S149, S249): its older copies follow Options › Logs, a refused
//! rollover waits the one shared time, and a new or emptied file starts with its date line.

use super::*;
use crate::log_file::{copies, limits, numbered, RETRY};

/// A tracer whose trace.log rolls over at 1 MB, with `copies` older copies kept.
fn rolling(name: &str, copies: i64) -> (Tracer, VirtualClock, PathBuf) {
    let (t, clock, dir) = make(name);
    let config = config_in(&dir, &clock);
    register_log_setting(&config, limits::TRACE_MAX_MB);
    register_log_setting(&config, limits::COPIES);
    t.attach_config(Arc::clone(&config));
    config
        .set("global", "logs", "trace-max-mb", Setting::Int(1))
        .unwrap();
    config
        .set("global", "logs", "copies", Setting::Int(copies))
        .unwrap();
    (t, clock, dir)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The round and line numbers of the file's first "round R line N" line.
fn first_filler(path: &Path) -> Option<(u32, u32)> {
    read(path).lines().find_map(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let at = words.iter().position(|w| *w == "round")?;
        Some((
            words.get(at + 1)?.parse().ok()?,
            words.get(at + 3)?.parse().ok()?,
        ))
    })
}

/// 01 S149, S249 (after-checkpoint question 9 a): trace.log keeps as many older copies as
/// **Older copies to keep of each log** says, trace.log.1 (newest) to .N, through the one
/// shared rotation; the oldest is lost. Fails on the old code: trace.log kept one older copy
/// whatever the number, so trace.log.2 and .3 never appeared.
#[test]
fn trace_log_keeps_as_many_older_copies_as_the_logs_option_says() {
    let (t, _clock, dir) = rolling("copies", 3);
    t.set_enabled(true);
    let filler = "x".repeat(20_000);
    // About 1.2 MB a round: some 52 lines fill 1 MB, so the 300 lines roll over 5 times.
    for round in 0..5 {
        for i in 0..60 {
            t.event(&format!("round {round} line {i} {filler}"));
        }
        t.file_sync();
    }
    let path = dir.join(FILE_NAME);
    assert_eq!(
        copies(&path),
        [numbered(&path, 1), numbered(&path, 2), numbered(&path, 3)]
    );
    assert!(t.rotations() > 3, "more rollovers than copies kept");
    // Newest first: each copy's lines come before the newer one's.
    let order: Vec<(u32, u32)> = [numbered(&path, 3), numbered(&path, 2), numbered(&path, 1)]
        .iter()
        .chain(std::iter::once(&path))
        .filter_map(|p| first_filler(p))
        .collect();
    assert_eq!(order.len(), 4, "{order:?}");
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    // The first file went with the oldest copy.
    assert!(order[0] > (0, 0), "{order:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// 01 S149, S249 (after-checkpoint question 10 a): after a refused rollover trace.log waits the
/// one shared time, `log_file::RETRY` (5 s), like every other log, then tries again; no line is
/// lost. Fails on the old code: the trace waited its own 60 s, so the try 5 s later never came.
#[test]
fn a_refused_rollover_is_tried_again_after_the_shared_five_seconds() {
    let (t, clock, dir) = rolling("refused", 1);
    t.set_enabled(true);
    t.event("first");
    t.file_sync();
    let path = dir.join(FILE_NAME);
    // A folder where the newest copy goes: trace.log can't become trace.log.1, so the
    // rollover is refused and trace.log stays where it is.
    let blocker = numbered(&path, 1);
    std::fs::create_dir_all(blocker.join("in the way")).unwrap();
    let filler = "x".repeat(20_000);
    for i in 0..60 {
        t.event(&format!("filler line number {i} {filler}"));
    }
    t.file_sync();
    assert_eq!(t.rotations(), 1, "one try, then it waits");
    assert!(t.file_size() > 1024 * 1024, "the file kept growing");
    assert_eq!(
        read(&path).matches("filler line number").count(),
        60,
        "a refused rollover loses no line"
    );
    std::fs::remove_dir_all(&blocker).unwrap();
    // Within the wait no line tries again.
    clock.step(RETRY - Duration::from_secs(1));
    t.event("inside the wait");
    t.file_sync();
    assert_eq!(t.rotations(), 1, "tried again before the wait was over");
    assert!(!blocker.exists());
    // The shared wait is over: the next line rolls trace.log over.
    clock.step(Duration::from_secs(1));
    t.event("after the wait");
    t.file_sync();
    assert_eq!(t.rotations(), 2);
    assert!(read(&blocker).contains("inside the wait"));
    assert!(read(&path).contains("after the wait"));
    let _ = std::fs::remove_dir_all(dir);
}

/// After-checkpoint question 11 a: a new or emptied trace.log (after a rollover, after Clear
/// Log) starts with its date line, so every file says which day it covers, and a date line is
/// never doubled. Fails on the old code: the date line came only when the day changed, so the
/// file after a rollover or a Clear Log started with a time line.
#[test]
fn a_rolled_over_or_cleared_trace_file_starts_with_its_date() {
    let (t, _clock, dir) = rolling("dated", 1);
    t.set_enabled(true);
    // T0 is 2023-11-14 22:13:20 UTC; the tracer stamps in UTC.
    let today = date_line("2023-11-14");
    let path = dir.join(FILE_NAME);
    let lines = |p: &Path| -> Vec<String> { read(p).lines().map(str::to_owned).collect() };
    let filler = "x".repeat(20_000);
    for i in 0..60 {
        t.event(&format!("filler line number {i} {filler}"));
    }
    t.file_sync();
    assert_eq!(t.rotations(), 1);
    for file in [numbered(&path, 1), path.clone()] {
        let file_lines = lines(file.as_path());
        assert_eq!(file_lines.first(), Some(&today), "{}", file.display());
        assert_eq!(
            file_lines.iter().filter(|l| is_date_line(l)).count(),
            1,
            "{}",
            file.display()
        );
    }
    // Clear Log empties trace.log; its next line comes after the date.
    assert_eq!(t.clear_file(), Ok(()));
    t.event("after the clear");
    t.file_sync();
    let cleared = lines(path.as_path());
    assert_eq!(cleared.len(), 3, "{cleared:?}");
    assert_eq!(cleared[0], today);
    assert!(
        cleared[1].ends_with("EVENT  Trace file cleared"),
        "{cleared:?}"
    );
    assert!(
        cleared[2].ends_with("EVENT  after the clear"),
        "{cleared:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
