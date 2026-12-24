// SPDX-License-Identifier: GPL-3.0-only

//! `support.bundle`'s gather (A-SAVE-2): a plan that can't be made is logged with its reason,
//! as the dialog's save logs it.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_os_win::diagnostics::{DiagError, ProfileFacts};
use serde_json::{json, Value};

use super::*;
use crate::test_log::{capture_logs, logged};

/// The program's facts with an open profile whose text can't be had, saved in a file that
/// isn't UTF-8 (the gather reads the file instead and fails).
struct Facts {
    base: PathBuf,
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
        json!({"devices": [], "modules": []})
    }
    fn versions(&self) -> Value {
        json!({"program": "x"})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        Some(ProfileFacts {
            fpath: self.base.join("Bad.xml").display().to_string(),
            xml: Err(DiagError::NotSetUp("no text".to_owned())),
        })
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok("windows: 1".to_owned())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(Vec::new())
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok(String::new())
    }
    fn log_exception(&self, text: &str) {
        log::error!("{text}");
    }
    /// The tests never read this PC's Windows Event Log.
    fn windows_errors(
        &self,
        _scrub: &dyn Fn(&str) -> String,
    ) -> Result<Vec<gremlin_os_win::event_extract::EventEntry>, String> {
        Ok(Vec::new())
    }
}

struct Pc;

impl DiagHost for Pc {
    fn username(&self) -> String {
        "Zed".to_owned()
    }
    fn userprofile(&self) -> String {
        "C:\\Users\\Zed".to_owned()
    }
    fn desktop_location(&self) -> String {
        String::new()
    }
    fn home(&self) -> String {
        "C:\\Users\\Zed".to_owned()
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

impl RowSwitch for NoTrace {
    fn row_on(&self, _key: &str) -> bool {
        false
    }
    fn set_row(&self, _key: &str, _on: bool) {}
}

/// 13 S93: `support.bundle`'s gather that can't make the plan logs "Diagnostics: collect
/// failed" and then why, as the dialog's save does; the call's answer is unchanged (no plan).
/// The reason here is this test's own (a bad byte at index 4321 of the profile's file), so no
/// other test's line can answer for it. Fails on the old code: the reason was dropped.
#[test]
fn the_bundle_failure_line_gives_the_reason() {
    capture_logs();
    let base = std::env::temp_dir().join(format!("gremlin-bundle-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("logs")).expect("logs");
    let mut bad = vec![b'x'; 4321];
    bad.push(0xFF);
    std::fs::write(base.join("Bad.xml"), bad).expect("the profile's file");
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::ZERO,
    ));
    let b = RustDiagnosticsBackend::new(
        Arc::new(Facts { base: base.clone() }),
        Arc::new(Pc),
        clock,
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(0)));
    let order = b.collect(true).expect("the window's part");
    assert!(b.gather_bundle(order).is_none());
    assert!(logged("ERROR: Diagnostics: collect failed"));
    assert!(
        logged(
            "WARN: Diagnostics: the plan couldn't be made: invalid utf-8 sequence of 1 bytes \
             from index 4321"
        ),
        "{:?}",
        crate::test_log::lines()
    );
    let _ = std::fs::remove_dir_all(&base);
}
