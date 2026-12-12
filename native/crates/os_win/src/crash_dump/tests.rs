// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};

use super::*;

/// Set in the child process a test starts: the logs folder to crash into.
const CHILD_ENV: &str = "GREMLIN_CRASH_DUMP_CHILD";

fn temp_folder(tag: &str) -> PathBuf {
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
        crash_line(&stamp(), 0xC000_0005, 0x7ff6_1234, 42, Ok("crash-20261202-090507.dmp")),
        "2026-12-02 09:05:07 Crash in native code: exception 0xC0000005 at 0x7ff61234 on thread 42; \
         minidump crash-20261202-090507.dmp"
    );
    assert!(crash_line(&stamp(), 1, 2, 3, Err("disk full")).ends_with("no minidump (disk full)"));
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
fn run_child(folder: &Path) -> Option<i32> {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "crash_dump::tests::crash_child",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, folder)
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
