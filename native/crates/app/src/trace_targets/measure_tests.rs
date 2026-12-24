// SPDX-License-Identifier: GPL-3.0-only

//! A measurement, not a check (after-checkpoint question 47 a, A-TRC-4 (b)): how long the read
//! behind `trace.controls` and `trace.set` takes when `device-history.log` is very large.
//! `LastSeen::of` reads the file on its own thread (`trace last seen`) the first time a device
//! joins the set of unplugged devices. The time that matters is from the first list build to
//! the `ready` callback. No behaviour is changed or asserted beyond the result being right.
//!
//! Run it on the box (it is `#[ignore]`, so a normal `cargo test` skips it):
//!
//! `cargo test -p gremlin_app --release measure_last_seen_on_a_50000_line_history -- --ignored --nocapture --test-threads=1`
//!
//! It prints lines starting `MEASURE`. The file is about 4 MB, far above the real file's cap
//! (about 200 KB, spec 02 S154), so it is the worst case, not the usual one.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gremlin_core::clock::SystemClock;
use gremlin_core::start_records::{self, Record};
use gremlin_core::trace::{uuid_text, DeviceKey, Tracer};

use super::{tree_devices, LastSeen, LibrarySeen};

const LINES: u32 = 50_000;
/// A device that has no line in the history, so the whole file is scanned and the Device
/// Library is asked as well (the slowest path).
const ABSENT: DeviceKey = 0x1111_1111_2222_3333_4444_5555_5555_5555;
/// A device whose only line is the oldest one (the scan from the newest end passes every line).
const OLDEST: DeviceKey = 0x2222_2222_2222_3333_4444_5555_6666_0001;

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-measure-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn history_text() -> String {
    let mut text = String::with_capacity(LINES as usize * 130);
    text.push_str(&format!(
        "{{\"time\":\"2026-01-01T00:00:00Z\",\"change\":\"arrived\",\"name\":\"Oldest\",\"ids\":\"{}\"}}\n",
        uuid_text(OLDEST)
    ));
    for n in 1..LINES {
        text.push_str(&format!(
            "{{\"time\":\"2026-12-16T17:25:48Z\",\"change\":\"arrived\",\"name\":\"Stick {n}\",\
             \"ids\":\"00000000-0000-0000-0000-{n:012}\"}}\n"
        ));
    }
    text
}

#[test]
#[ignore = "a measurement: run by hand with --ignored --nocapture (see the module comment)"]
fn measure_last_seen_on_a_50000_line_history() {
    let logs = temp("last-seen");
    let file = start_records::path(&logs, Record::DeviceHistory);
    std::fs::write(&file, history_text()).unwrap();
    println!(
        "MEASURE file: {} lines, {} bytes",
        LINES,
        std::fs::metadata(&file).unwrap().len()
    );

    // The read alone (file read, UTF-8 and one JSON parse per line).
    let started = Instant::now();
    let (lines, _) = crate::device_history::read(&logs);
    println!(
        "MEASURE device_history::read alone: {:?} ({} lines)",
        started.elapsed(),
        lines.len()
    );
    assert_eq!(lines.len(), LINES as usize);

    // The whole path the Trace tab and the control API take: list build to `ready`.
    let tracer = Tracer::new(Arc::new(SystemClock), Some(logs.clone()));
    tracer.set_device(ABSENT, true);
    tracer.set_device(OLDEST, true);
    let seen = LastSeen::default();
    let done = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&done);
    seen.on_ready(Arc::new(move || flag.store(true, Ordering::SeqCst)));
    let library: LibrarySeen = Arc::new(|uids: &[String]| vec![None; uids.len()]);
    let started = Instant::now();
    let first = tree_devices(&tracer, Vec::new(), &|_| String::new(), &seen, &library);
    println!(
        "MEASURE first list build (what the window's thread waits for): {:?}",
        started.elapsed()
    );
    assert!(first.iter().all(|d| d.last_seen.is_none()));
    while !done.load(Ordering::SeqCst) {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the read did not finish in 60 s"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    println!(
        "MEASURE list build to ready (the read on its thread): {:?}",
        started.elapsed()
    );
    seen.idle();

    // A later build holds the times and reads no file.
    let started = Instant::now();
    let later = tree_devices(&tracer, Vec::new(), &|_| String::new(), &seen, &library);
    println!("MEASURE later list build (cached): {:?}", started.elapsed());
    let oldest = later.iter().find(|d| d.uid == uuid_text(OLDEST)).unwrap();
    assert_eq!(oldest.last_seen.as_deref().map(|t| &t[..4]), Some("2026"));
    let absent = later.iter().find(|d| d.uid == uuid_text(ABSENT)).unwrap();
    assert_eq!(absent.last_seen, None);
    let _ = std::fs::remove_dir_all(&logs);
}
