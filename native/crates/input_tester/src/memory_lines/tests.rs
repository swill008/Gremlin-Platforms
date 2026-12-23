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

/// The tester's one window as the walk reads it before its first frame.
fn tester_window() -> WindowsRead {
    WindowsRead {
        windows: vec![gremlin_core::trace_memory::WindowMemory {
            title: "Gremlin-Platforms Input Tester v1.0".to_owned(),
            device: "not drawn".to_owned(),
            items: 40,
            texts: 12,
            ..Default::default()
        }],
        took_ms: 2.0,
    }
}

// 02 S155 wave 2: a window open writes the process line, then one window line per open window
// in the program's own text (01 S216, `trace_memory::window_rows`). Fails on the old code:
// `MemoryLines::opened` and `row_line` did not exist (the tester wrote process lines only); it
// does not compile there.
#[test]
fn a_window_open_writes_the_process_line_then_the_window_lines() {
    let lines = MemoryLines::new(Fake::new(100));
    let written = lines.opened("Gremlin-Platforms Input Tester v1.0", Ok(tester_window()));
    assert_eq!(written.len(), 2, "{written:?}");
    assert!(
        written[0]
            .0
            .starts_with("MEMORY  window opened: Gremlin-Platforms Input Tester v1.0 · private"),
        "{written:?}"
    );
    assert_eq!(
        written[1],
        (
            "MEMORY  Gremlin-Platforms Input Tester v1.0 · not drawn · 40 items · 12 texts · \
             no pictures · walk 2.0 ms"
                .to_owned(),
            false
        )
    );
    // A walk that failed is one warning line after the process line.
    let failed = lines.opened(
        "Logs",
        Err("the window walk runs on the window thread only".to_owned()),
    );
    assert_eq!(
        failed[1],
        (
            "MEMORY  Windows · memory read failed: the window walk runs on the window thread only"
                .to_owned(),
            true
        )
    );
}

// 02 S155 wave 2, 01 S218: with `--qml-census` counting, the window close writes the process
// line, then each type with more alive than at the mark; without the census only the process
// line. Fails on the old code: `MemoryLines::closed` did not exist; it does not compile there.
#[test]
fn a_window_close_writes_the_census_types_still_alive_while_it_counts() {
    use gremlin_core::trace_memory::CensusType;
    let lines = MemoryLines::new(Fake::new(100));
    let census = CensusRead {
        counting: true,
        types: vec![
            CensusType {
                type_name: "QQuickText".to_owned(),
                file: "tester/DeviceRow.qml".to_owned(),
                made: 10,
                ended: 7,
                alive: 3,
            },
            CensusType {
                type_name: "QQuickRectangle".to_owned(),
                file: String::new(),
                made: 4,
                ended: 4,
                alive: 0,
            },
        ],
        ..Default::default()
    };
    let written = lines.closed("Gremlin Input Tester", Some(Ok(census.clone())));
    assert_eq!(written.len(), 2, "{written:?}");
    assert!(written[0]
        .0
        .starts_with("MEMORY  window closed: Gremlin Input Tester · private"));
    assert_eq!(
        written[1].0,
        "MEMORY  QML objects · after closing Gremlin Input Tester: QQuickText \
         (tester/DeviceRow.qml) 3 alive · 10 made · 7 ended"
    );
    assert_eq!(lines.closed("Gremlin Input Tester", None).len(), 1);
    let stopped = CensusRead {
        counting: false,
        ..census
    };
    assert_eq!(
        lines
            .closed("Gremlin Input Tester", Some(Ok(stopped)))
            .len(),
        1
    );
}
