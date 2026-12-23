// SPDX-License-Identifier: GPL-3.0-only

//! The Windows errors part of the zip (01 S239): last in the list, unticked by default, read
//! only when it is ticked, and scrubbed like every text of the zip. Each test says why it fails
//! on the old code.

use std::cell::Cell;
use std::path::PathBuf;

use serde_json::Value;

use super::*;

/// A program with one Windows error entry, counting how often the Event Log is read.
struct ErrorsSource {
    reads: Cell<usize>,
}

impl DiagSource for ErrorsSource {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::NotSetUp("no logs".into()))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::NotSetUp("no settings".into()))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Err(DiagError::NotSetUp("no tester".into()))
    }
    fn devices(&self) -> Value {
        serde_json::json!({"devices": []})
    }
    fn versions(&self) -> Value {
        serde_json::json!({"program": "x"})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        None
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok("windows: 1".into())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(vec![])
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok("state".into())
    }
    fn log_exception(&self, _text: &str) {}
    fn windows_errors(&self, scrub: &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String> {
        self.reads.set(self.reads.get() + 1);
        Ok(vec![EventEntry {
            time: "2026-12-20T10:00:00Z".into(),
            source: "Display".into(),
            id: 4101,
            level: "warning".into(),
            text: scrub(r"Display driver nvlddmkm stopped responding; dump C:\Users\Zed\x.dmp"),
        }])
    }
}

fn now() -> LocalTime {
    process_paths::unix_to_local(1_700_000_000, 0, &|_| Some(0)).expect("now")
}

fn source() -> ErrorsSource {
    ErrorsSource {
        reads: Cell::new(0),
    }
}

/// Fails on the old code: there was no Windows errors part (the list ended with the open
/// profile). Compiles on the old code.
#[test]
fn windows_errors_is_the_last_part_and_unticked_by_default() {
    let last = PARTS.last().expect("parts");
    assert_eq!(last.id, "windows-errors");
    assert_eq!(last.label, "Windows errors");
    assert!(!last.ticked);
    assert!(!default_ticked().contains(&"windows-errors"));
}

/// Fails on the old code: `DiagSource` had no `windows_errors` and the plan no
/// `windows_errors` (it does not compile). Unticked, the Event Log is not read and the zip has
/// no windows-errors.txt; the tick list's size is the estimate, read from nothing.
#[test]
fn unticked_the_event_log_is_not_read() {
    let source = source();
    let plan =
        collect_parts(&default_ticked(), &source, user_names("Zed", ""), &now()).expect("collect");
    let sizes = part_sizes(&source);
    assert_eq!(source.reads.get(), 0);
    assert_eq!(plan.windows_errors, None);
    let list = entries(&plan, MAX_LOG_BYTES).expect("entries");
    assert!(list.iter().all(|(n, _)| n != "windows-errors.txt"));
    let size = sizes.iter().find(|(id, _)| *id == "windows-errors");
    assert_eq!(
        size,
        Some(&("windows-errors", WINDOWS_ERRORS_ESTIMATE_BYTES))
    );
}

/// Fails on the old code: a ticked Windows errors part put nothing in the zip (it does not
/// compile). The extract is read once, written as windows-errors.txt with the user name
/// replaced before the entry is cut, and listed in README.txt.
#[test]
fn ticked_the_extract_goes_in_the_zip_scrubbed() {
    let source = source();
    let plan = collect_parts(
        &["windows-errors"],
        &source,
        user_names("Zed", r"C:\Users\Zed"),
        &now(),
    )
    .expect("collect");
    assert_eq!(source.reads.get(), 1);
    let list = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let text = list
        .iter()
        .find(|(n, _)| n == "windows-errors.txt")
        .map(|(_, t)| t.clone())
        .expect("windows-errors.txt");
    assert!(text.starts_with("Windows errors: 1 entries"), "{text}");
    assert!(text.contains("Display 4101"), "{text}");
    assert!(
        text.contains("<user name>") && !text.contains("Zed"),
        "{text}"
    );
    let readme = &list[0].1;
    assert!(readme.contains("windows-errors.txt"), "{readme}");
}
