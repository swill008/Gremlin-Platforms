// SPDX-License-Identifier: GPL-3.0-only

//! The dialog's file list and privacy check over the zip owner (01 S239, S240). None of these
//! compile on the old code: the backend had no `preview` (the dialog listed no files and ran no
//! check), and `DiagSource` had no `windows_errors`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_os_win::diagnostics::{DiagError, Item, ProfileFacts, SHOT_ESTIMATE_BYTES};
use gremlin_os_win::event_extract::EventEntry;
use serde_json::{json, Value};

use super::*;

/// A program in a folder `<temp>/diagpv_<tag>_<pid>/Zed`, counting the reads that matter.
struct Facts {
    base: PathBuf,
    window_state_reads: AtomicUsize,
    shots_taken: AtomicUsize,
}

impl DiagSource for Facts {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("logs"))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("configuration.json"))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("tester"))
    }
    fn devices(&self) -> Value {
        json!({"devices": []})
    }
    fn versions(&self) -> Value {
        json!({"program": "x"})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        None
    }
    fn window_state(&self) -> Result<String, DiagError> {
        self.window_state_reads.fetch_add(1, Ordering::SeqCst);
        Ok("windows: 2".to_owned())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(Vec::new())
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok("state".to_owned())
    }
    fn log_exception(&self, _text: &str) {}
    fn window_count(&self) -> usize {
        2
    }
    fn window_screenshots(&self) -> Vec<Item> {
        self.shots_taken.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    }
    fn windows_errors(&self, scrub: &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String> {
        Ok(vec![EventEntry {
            time: "2026-12-20T10:00:00Z".to_owned(),
            source: "Display".to_owned(),
            id: 4101,
            level: "warning".to_owned(),
            text: scrub("Display driver stopped responding"),
        }])
    }
}

struct Pc;

impl DiagHost for Pc {
    fn username(&self) -> String {
        "Zed".to_owned()
    }
    fn userprofile(&self) -> String {
        r"C:\Users\Zed".to_owned()
    }
    fn desktop_location(&self) -> String {
        String::new()
    }
    fn home(&self) -> String {
        r"C:\Users\Zed".to_owned()
    }
}

struct NoTrace;

impl TraceControl for NoTrace {
    fn enabled(&self) -> bool {
        false
    }
    fn set_enabled(&self, _on: bool) {}
    fn ticked_devices(&self) -> Vec<String> {
        Vec::new()
    }
    fn all_devices(&self) -> Vec<String> {
        Vec::new()
    }
    fn tick_device(&self, _id: &str, _on: bool) {}
}

fn setup(tag: &str) -> (Arc<Facts>, RustDiagnosticsBackend) {
    let base = std::env::temp_dir()
        .join(format!("diagpv_{tag}_{}", std::process::id()))
        .join("Zed");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("logs")).expect("logs");
    std::fs::write(
        base.join("logs").join("system.log"),
        "started by Zed\nopened C:\\Users\\Zed\\Documents\\x.xml\n",
    )
    .expect("log");
    let facts = Arc::new(Facts {
        base,
        window_state_reads: AtomicUsize::new(0),
        shots_taken: AtomicUsize::new(0),
    });
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::ZERO,
    ));
    let backend = RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc),
        clock,
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(0)));
    (facts, backend)
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// 01 S240: the files of the ticked parts with their sizes, README.txt first, and the check
/// over the same texts the zip gets (the user's folder replaced, so only the bare name is
/// found). The window state is read when the job is made (the window's thread), never in it.
#[test]
fn the_preview_lists_the_files_and_checks_them_as_the_zip_is_written() {
    let (facts, backend) = setup("files");
    let job = backend.preview(&ids(&["logs"]));
    assert_eq!(facts.window_state_reads.load(Ordering::SeqCst), 1);
    let preview = job();
    assert_eq!(facts.window_state_reads.load(Ordering::SeqCst), 1);
    assert_eq!(preview.files[0].0, "README.txt");
    let log = preview
        .files
        .iter()
        .find(|(n, _)| n == "logs/system.log")
        .expect("logs/system.log");
    assert!(log.1 > 0);
    assert!(preview
        .files
        .iter()
        .all(|(n, _)| !n.starts_with("settings/")));
    assert_eq!(preview.lines, 1, "{preview:?}");
    assert_eq!(preview.first[0].place, "logs/system.log:1");
    assert_eq!(
        preview.counts.iter().find(|(k, _)| *k == "User name"),
        Some(&("User name", 1))
    );
    assert_eq!(
        preview.counts.iter().find(|(k, _)| *k == "Full path"),
        Some(&("Full path", 0))
    );
}

/// The pictures are never taken for the list: one estimated row for the open windows.
#[test]
fn the_screenshots_are_one_estimated_row_and_never_taken() {
    let (facts, backend) = setup("shots");
    let preview = backend.preview(&ids(&["screenshots"]))();
    assert_eq!(facts.shots_taken.load(Ordering::SeqCst), 0);
    assert!(preview
        .files
        .contains(&("screenshots/*.png".to_owned(), 2 * SHOT_ESTIMATE_BYTES)));
}

/// 01 S239: ticked, the Windows errors part is a file of the list (and so of the check).
#[test]
fn a_ticked_windows_errors_part_is_listed() {
    let (_facts, backend) = setup("winerr");
    let unticked = backend.preview(&ids(&["devices"]))();
    assert!(unticked
        .files
        .iter()
        .all(|(n, _)| n != "windows-errors.txt"));
    let ticked = backend.preview(&ids(&["devices", "windows-errors"]))();
    assert!(ticked.files.iter().any(|(n, _)| n == "windows-errors.txt"));
}
