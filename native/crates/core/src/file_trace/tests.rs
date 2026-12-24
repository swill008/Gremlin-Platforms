// SPDX-License-Identifier: GPL-3.0-only

//! The Files row (01 S242): the FILE line's text, one check while off, and the three writers
//! the shared save now owns (a module file, the settings file, a History append) naming the
//! part that saved. Each fails on the old code: there was no Files row, the settings writer
//! wrote with its own `fs::write` and History appended with its own `OpenOptions`.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;
use std::sync::Arc;

use super::*;
use crate::clock::SystemClock;
use crate::config::Config;
use crate::history::{FolderFiles, HistoryFiles};
use crate::sync::lock;
// The program's tracer is one for the whole test run: these tests take turns with it, with
// every other test of the crate that switches it (the User actions row's turned it off).
use crate::trace::{Line, FILE, GLOBAL_TEST_TURN as GLOBAL_TRACER};

/// The program's tracer on with the Files row selected; cleared and off again at the end.
struct FilesRowOn;

impl FilesRowOn {
    fn new() -> Self {
        trace::global().set_enabled(true);
        trace::global().set_row(Row::Files, true);
        FilesRowOn
    }
}

impl Drop for FilesRowOn {
    fn drop(&mut self) {
        trace::global().set_row(Row::Files, false);
        trace::global().set_enabled(false);
    }
}

/// A folder of its own under the system's temporary folder.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let path =
            std::env::temp_dir().join(format!("gremlin-file-trace-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The FILE lines among `lines`.
fn file_lines(lines: &[Line]) -> Vec<Line> {
    lines.iter().filter(|l| l.point == FILE).cloned().collect()
}

/// The program tracer's FILE lines about `path` (other tests write files at the same time).
fn lines_about(path: &std::path::Path) -> Vec<Line> {
    let start = format!("{} · ", shown(path));
    file_lines(&trace::global().lines())
        .into_iter()
        .filter(|l| l.detail.starts_with(&start))
        .collect()
}

#[test]
fn the_part_is_the_callers_file_stem() {
    assert_eq!(part(Location::caller()), "tests");
}

#[test]
fn a_line_gives_the_file_its_size_the_process_the_mode_and_the_result() {
    let path = PathBuf::from("Data").join("Library").join("index.json");
    assert_eq!(
        detail(&path, 12_345, 4120, false, None),
        "Library\\index.json · 12,345 bytes · pid 4120 · normal · ok"
    );
    let denied = io::Error::from(io::ErrorKind::PermissionDenied);
    assert_eq!(
        detail(&path, 0, 7, true, Some(&denied)),
        "Library\\index.json · 0 bytes · pid 7 · test mode · failed (PermissionError)"
    );
}

#[test]
fn unticked_a_write_gives_no_line_and_ticked_exactly_one() {
    let tracer = Tracer::new(Arc::new(SystemClock), None);
    tracer.set_enabled(true);
    let path = PathBuf::from("Profiles").join("one.xml");
    written_to(&tracer, Location::caller(), &path, 10, None);
    assert!(file_lines(&tracer.lines()).is_empty());

    tracer.set_row(Row::Files, true);
    written_to(&tracer, Location::caller(), &path, 10, None);
    let lines = file_lines(&tracer.lines());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "tests");
    assert!(
        lines[0]
            .detail
            .starts_with("Profiles\\one.xml · 10 bytes · pid "),
        "{}",
        lines[0].detail
    );
    assert!(!lines[0].warning);

    // Selected but tracing off: still nothing.
    tracer.set_enabled(false);
    written_to(&tracer, Location::caller(), &path, 10, None);
    assert_eq!(file_lines(&tracer.lines()).len(), 1);
}

#[test]
fn a_save_with_the_files_row_ticked_writes_one_file_line_naming_the_part() {
    let _turn = lock(&GLOBAL_TRACER);
    let temp = Temp::new("save");
    let _on = FilesRowOn::new();
    let path = temp.0.join("module.json");
    crate::module_file_io::write_bytes(&path, b"{}", &SystemClock).unwrap();
    let lines = lines_about(&path);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "tests");
    assert!(
        lines[0].detail.contains(" · 2 bytes · pid "),
        "{}",
        lines[0].detail
    );
    assert!(lines[0].detail.ends_with(" · ok"), "{}", lines[0].detail);

    // A file where the folder should be: the write fails, and its line is a warning.
    let blocker = temp.0.join("blocker-file-trace");
    std::fs::write(&blocker, b"x").unwrap();
    let blocked = blocker.join("module.json");
    assert!(crate::module_file_io::write_bytes(&blocked, b"{}", &SystemClock).is_err());
    let lines = lines_about(&blocked);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].warning);
    assert!(
        lines[0].detail.contains(" · failed ("),
        "{}",
        lines[0].detail
    );
}

#[test]
fn the_settings_file_is_saved_through_the_shared_save() {
    let _turn = lock(&GLOBAL_TRACER);
    let temp = Temp::new("settings");
    let path = temp.0.join("configuration.json");
    let config = Config::open(path.clone(), Arc::new(SystemClock));
    let _on = FilesRowOn::new();
    config.save_now().unwrap();
    assert!(path.is_file());
    let lines = lines_about(&path);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "writing");
}

#[test]
fn a_history_append_goes_through_the_guarded_append() {
    let _turn = lock(&GLOBAL_TRACER);
    let temp = Temp::new("history");
    let _on = FilesRowOn::new();
    let files = FolderFiles::new(&temp.0);
    files.append_area("settings", "{}\n").unwrap();
    let path = temp.0.join("settings.jsonl");
    assert_eq!(std::fs::read(&path).unwrap(), b"{}\n");
    let lines = lines_about(&path);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "files");
    assert!(
        lines[0].detail.contains(" · 3 bytes · "),
        "{}",
        lines[0].detail
    );
}

/// 01 S242, 16 S291: the converter's part files are written by the shared owner too, so each
/// gives one FILE line naming the part that wrote it. Fails on the old code: the converter wrote
/// its part files with `std::fs::write` (no line), and there was no `write_part`.
#[test]
fn a_converter_part_file_gives_one_file_line_naming_the_part() {
    let _turn = lock(&GLOBAL_TRACER);
    let temp = Temp::new("part");
    let _on = FilesRowOn::new();
    let path = temp.0.join("good.xml.part");
    crate::module_file_io::write_part(&path, b"<profile/>", &SystemClock).unwrap();
    let lines = lines_about(&path);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "tests");
    assert!(
        lines[0].detail.contains(" · 10 bytes · pid "),
        "{}",
        lines[0].detail
    );
    assert!(lines[0].detail.ends_with(" · ok"), "{}", lines[0].detail);
}
