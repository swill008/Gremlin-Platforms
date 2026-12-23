// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};

use super::*;

// Counts the allocations of the thread that switched counting on, to show the filter's code
// makes none. The counters need no allocation themselves (const thread-locals).
thread_local! {
    static COUNTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ALLOCATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Counting;

// SAFETY: forwards every call to the system allocator unchanged.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        if COUNTING.try_with(std::cell::Cell::get).unwrap_or(false) {
            let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
        }
        // SAFETY: the caller's layout, passed on.
        unsafe { std::alloc::System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: the caller's pointer and layout, passed on.
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING_ALLOCATOR: Counting = Counting;

/// Set in the child that writes a crash by hand and counts the allocations of the code.
const ALLOC_ENV: &str = "GREMLIN_CRASH_DUMP_ALLOC_CHILD";

/// Set in the child process a test starts: the logs folder to crash into.
const CHILD_ENV: &str = "GREMLIN_CRASH_DUMP_CHILD";

pub(super) fn temp_folder(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("gremlin_crash_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    path
}

fn stamp() -> Stamp {
    Stamp {
        year: 2026,
        month: 12,
        day: 2,
        hour: 9,
        minute: 5,
        second: 7,
    }
}

#[test]
fn the_names_and_the_line_follow_the_log_format() {
    assert_eq!(stamp().text(), "2026-12-02 09:05:07");
    assert_eq!(dump_file_name(&stamp(), 1), "crash-20261202-090507.dmp");
    assert_eq!(dump_file_name(&stamp(), 3), "crash-20261202-090507-3.dmp");
    assert_eq!(
        crash_line(&stamp(), 0xC000_0005, 0x7ff6_1234, 42, "crash-20261202-090507.dmp"),
        "2026-12-02 09:05:07 Crash in native code: exception 0xC0000005 at 0x7ff61234 on thread 42; minidump crash-20261202-090507.dmp"
    );
    let mut line = String::new();
    write_crash_line(&mut line, &stamp(), 1, 2, 3, DumpResult::Failed(0x70)).unwrap();
    assert!(line.ends_with("no minidump (error 0x00000070)"), "{line}");
}

/// The child: installs the filter and crashes. Does nothing unless a test started it.
#[test]
fn crash_child() {
    let Some(folder) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    install(Path::new(&folder)).unwrap();
    // SAFETY: none; this is the crash the parent test checks for (a write to address 0).
    unsafe { std::ptr::write_volatile(std::ptr::null_mut::<u32>(), 1) };
}

/// Starts this test program as the child, waits for it (bounded) and returns its exit code.
pub(super) fn run_child(folder: &Path) -> Option<i32> {
    run_test_child("crash_dump::tests::crash_child", CHILD_ENV, folder)
}

fn run_test_child(test: &str, variable: &str, folder: &Path) -> Option<i32> {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(variable, folder)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let clock = SystemClock;
    let started = clock.monotonic();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status.code();
        }
        if clock.monotonic() - started > Duration::from_secs(60) {
            let _ = child.kill();
            return None;
        }
        clock.sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_crash_leaves_a_minidump_and_one_line_each_time() {
    let folder = temp_folder("crash");
    let first = run_child(&folder);
    assert_eq!(
        first,
        Some(0xC000_0005_u32 as i32),
        "the child ends with the exception code"
    );
    let log = std::fs::read_to_string(folder.join(CRASH_LOG)).unwrap();
    assert_eq!(log.lines().count(), 1, "{log}");
    let line = log.lines().next().unwrap();
    assert!(line.contains("exception 0xC0000005"), "{line}");
    let dump = line.rsplit("minidump ").next().unwrap();
    assert!(
        dump.starts_with("crash-") && dump.ends_with(".dmp"),
        "{line}"
    );
    let bytes = std::fs::read(folder.join(dump)).unwrap();
    assert_eq!(&bytes[..4], b"MDMP", "a minidump file");
    assert!(bytes.len() > 1000);

    // A second crash is appended; the first stays.
    assert_eq!(run_child(&folder), Some(0xC000_0005_u32 as i32));
    let log = std::fs::read_to_string(folder.join(CRASH_LOG)).unwrap();
    assert_eq!(log.lines().count(), 2, "{log}");
    assert!(log.lines().next().unwrap().ends_with(dump));
    let dumps = std::fs::read_dir(&folder)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".dmp")
        })
        .count();
    assert_eq!(dumps, 2);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The child: writes a crash by hand (no exception) and counts what the code allocates.
#[test]
fn alloc_child() {
    let Some(folder) = std::env::var_os(ALLOC_ENV) else {
        return;
    };
    let folder = PathBuf::from(folder);
    install(&folder).unwrap();
    let state = STATE.get().unwrap();
    COUNTING.with(|c| c.set(true));
    write_crash(state, std::ptr::null());
    write_crash(state, std::ptr::null());
    COUNTING.with(|c| c.set(false));
    std::fs::write(
        folder.join("allocations.txt"),
        ALLOCATIONS.with(std::cell::Cell::get).to_string(),
    )
    .unwrap();
}

#[test]
fn the_filters_own_code_allocates_nothing() {
    let folder = temp_folder("alloc");
    assert_eq!(
        run_test_child("crash_dump::tests::alloc_child", ALLOC_ENV, &folder),
        Some(0)
    );
    let count = std::fs::read_to_string(folder.join("allocations.txt")).unwrap();
    assert_eq!(count, "0", "the filter allocated");
    // And it wrote what it should: two dumps (the second name had a number or a later
    // second) and two lines.
    let log = std::fs::read_to_string(folder.join(CRASH_LOG)).unwrap();
    assert_eq!(log.lines().count(), 2, "{log}");
    for line in log.lines() {
        let dump = line.rsplit("minidump ").next().unwrap();
        let bytes = std::fs::read(folder.join(dump)).unwrap();
        assert_eq!(&bytes[..4], b"MDMP", "{line}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

// Fails on the old code: `is_crash_dump` took any `crash-*.dmp`; the strict rule must still
// take every name the filter writes.
#[test]
fn every_name_the_filter_writes_is_a_crash_dump_to_keep() {
    for n in [1, 2, 3, 19, 20] {
        let name = dump_file_name(&stamp(), n);
        assert!(is_crash_dump(&name), "{name}");
    }
}
