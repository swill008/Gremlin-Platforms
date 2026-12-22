// SPDX-License-Identifier: GPL-3.0-only

//! The tester's memory lines (02 S155) over a fake process reader. Every test fails to compile
//! on the old code: the tester had no `memory_lines` (it wrote no memory lines at all).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use gremlin_core::trace_memory::{Breakdown, ScreenCard};

use super::*;
use crate::log::{log_path, TesterLog};
use crate::timefmt::{from_parts, NowFn};

const MIB: u64 = 1_048_576;

/// Answers the numbers it holds and counts the reads.
struct Fake {
    reads: AtomicU32,
    numbers: Mutex<Result<ProcessMemory, String>>,
}

impl Fake {
    fn new(private_mib: u64) -> Arc<Self> {
        Arc::new(Self {
            reads: AtomicU32::new(0),
            numbers: Mutex::new(Ok(numbers(private_mib))),
        })
    }
}

fn numbers(private_mib: u64) -> ProcessMemory {
    ProcessMemory {
        private_bytes: private_mib * MIB,
        private_ram_bytes: 50 * MIB,
        working_set_bytes: 80 * MIB,
        threads: 12,
        handles: 300,
        ..ProcessMemory::default()
    }
}

impl MemorySource for Fake {
    fn process(&self) -> Result<ProcessMemory, String> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        lock(&self.numbers).clone()
    }
    fn breakdown(&self, _top_files: usize) -> Result<Breakdown, String> {
        Err("not asked".to_owned())
    }
    fn screen_cards(&self) -> Vec<ScreenCard> {
        Vec::new()
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tester-memory-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test folder");
    dir
}

fn fixed() -> NowFn {
    Arc::new(|| from_parts(2026, 12, 22, 9, 5, 7, 123_456))
}

// 02 S155: with `--memory-lines` and `--gremlin-dir`, a window open writes a MEMORY line to
// tester.log in the program's own text; the next line shows the change since it.
#[test]
fn a_window_open_writes_a_memory_line_to_tester_log() {
    let dir = folder("open");
    let fake = Fake::new(100);
    let source: Arc<dyn MemorySource> = fake.clone();
    let start = Start::at_start(true, dir.to_str(), || source);
    assert_eq!(start.note(), None);
    let lines = start.lines().expect("the lines are on");
    let mut log = TesterLog::new(Some(log_path(&dir)), fixed());
    let (text, warning) = lines.line(WindowEvent::Opened, "Gremlin Input Tester");
    assert!(!warning);
    log.add(&text, warning);
    let file = std::fs::read_to_string(log_path(&dir)).expect("tester.log");
    assert!(
        file.starts_with(
            "09:05:07.123  MEMORY  window opened: Gremlin Input Tester · private 100.0 MiB · \
             RAM 50.0 MiB · graphics none · threads 12 · handles 300 · drivers none"
        ),
        "{file}"
    );
    *lock(&fake.numbers) = Ok(numbers(103));
    let (closed, _) = lines.line(WindowEvent::Closed, "Gremlin Input Tester");
    assert!(
        closed.starts_with(
            "MEMORY  window closed: Gremlin Input Tester · private 103.0 MiB (+3.0) · \
             RAM 50.0 MiB (+0.0)"
        ),
        "{closed}"
    );
    assert_eq!(fake.reads.load(Ordering::SeqCst), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

// Without the flag nothing changes (setting 15): no reader is made, nothing is read.
#[test]
fn without_the_flag_nothing_is_made_or_read() {
    let dir = folder("off");
    let made = AtomicU32::new(0);
    let start = Start::at_start(false, dir.to_str(), || {
        made.fetch_add(1, Ordering::SeqCst);
        Fake::new(1) as Arc<dyn MemorySource>
    });
    assert!(matches!(start, Start::Off));
    assert!(start.lines().is_none() && start.note().is_none());
    assert_eq!(made.load(Ordering::SeqCst), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

// 02 S155: without `--gremlin-dir` tester.log is not a file: the flag writes nothing and the
// tester says so on start.
#[test]
fn without_a_data_folder_the_flag_writes_nothing_and_says_so() {
    let made = AtomicU32::new(0);
    let start = Start::at_start(true, None, || {
        made.fetch_add(1, Ordering::SeqCst);
        Fake::new(1) as Arc<dyn MemorySource>
    });
    assert!(start.lines().is_none());
    assert_eq!(start.note(), Some(NO_FILE_NOTE));
    assert!(NO_FILE_NOTE.contains("--memory-lines writes nothing without --gremlin-dir"));
    assert_eq!(made.load(Ordering::SeqCst), 0);
}

// A failed read is a warning line naming the window.
#[test]
fn a_failed_read_is_a_warning_line() {
    let fake = Fake::new(1);
    *lock(&fake.numbers) = Err("access denied".to_owned());
    let lines = MemoryLines::new(fake);
    assert_eq!(
        lines.line(WindowEvent::Opened, "Logs"),
        (
            "MEMORY  window opened: Logs · memory read failed: access denied".to_owned(),
            true
        )
    );
}
