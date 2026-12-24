// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics backend the program installs (01 S251, S233): Suggested takes the
//! older log copies after a run that did not end cleanly.

use std::path::PathBuf;

use gremlin_core::clock::SystemClock;
use gremlin_os_win::diagnostics::{DiagError, DiagSource, ProfileFacts, RowSwitch};
use gremlin_ui::diagnostics_window::DiagnosticsBackend;
use serde_json::{json, Value};

use super::*;

/// A program whose logs folder holds `system.log` and one older copy.
struct Facts(PathBuf);

impl DiagSource for Facts {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.0.join("logs"))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Ok(self.0.join("configuration.json"))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.0.join("tester"))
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
        Ok(String::new())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(Vec::new())
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok(String::new())
    }
    fn log_exception(&self, _text: &str) {}
}

struct NoTrace;

impl RowSwitch for NoTrace {
    fn row_on(&self, _key: &str) -> bool {
        false
    }
    fn set_row(&self, _key: &str, _on: bool) {}
}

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

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("install-diag-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    dir
}

/// The older copy is in Suggested's selection.
fn suggests_the_older_copy(base: &std::path::Path) -> bool {
    let backend = diagnostics_backend(
        Arc::new(Facts(base.to_path_buf())),
        Arc::new(SystemClock),
        Arc::new(NoTrace),
    );
    let listed = backend.list()();
    assert!(listed.failed.is_none(), "{:?}", listed.failed);
    listed
        .suggested
        .contains(&("logs".to_owned(), "logs/system.log.1".to_owned()))
}

/// 01 S251, S233: the backend the program installs asks the program's previous-run record.
/// Fails if `with_last_run(previous_run::last_run_clean)` is dropped from
/// `diagnostics_backend`: the backend's default answer is "clean", so after a crash Suggested
/// would leave the older copy out.
#[test]
fn the_diagnostics_backend_asks_the_previous_run() {
    let _global = crate::previous_run::GLOBAL_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = folder("run");
    let logs = base.join("logs");
    std::fs::write(logs.join("system.log"), "now\n").unwrap();
    std::fs::write(logs.join("system.log.1"), "before\n").unwrap();
    // The last run left its marker behind: this start finds a crash.
    std::fs::write(
        logs.join(crate::previous_run::MARKER),
        "2026-12-22T10:00:00\npid 1\n",
    )
    .unwrap();
    crate::previous_run::at_start(&logs);
    let after_a_crash = suggests_the_older_copy(&base);
    // A clean exit, then a start that finds none.
    crate::previous_run::clean_exit();
    let fresh = folder("fresh");
    crate::previous_run::at_start(&fresh.join("logs"));
    crate::previous_run::clean_exit();
    std::fs::write(fresh.join("logs").join("system.log"), "now\n").unwrap();
    std::fs::write(fresh.join("logs").join("system.log.1"), "before\n").unwrap();
    let after_a_clean_run = suggests_the_older_copy(&fresh);
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&fresh);
    assert!(
        after_a_crash,
        "Suggested left the older copy out after a crash"
    );
    assert!(
        !after_a_clean_run,
        "Suggested took the older copy after a clean run"
    );
}
