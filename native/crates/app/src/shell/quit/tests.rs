// SPDX-License-Identifier: GPL-3.0-only

//! The quit's step S20 (01 S233): the lock is released and the previous-run marker goes with
//! it. Fails to compile on the old code (`release_instance` did not exist; the marker did not
//! exist).

use std::cell::Cell;
use std::fs;
use std::rc::Rc;

use super::*;

/// A lock that says when it was dropped and whether the marker was still there then.
struct Lock {
    marker: std::path::PathBuf,
    seen: Rc<Cell<Option<bool>>>,
}

impl Drop for Lock {
    fn drop(&mut self) {
        self.seen.set(Some(self.marker.exists()));
    }
}

// This test and `last_run_clean_follows_what_this_start_found` use the process-wide record: both
// hold `GLOBAL_TEST_LOCK`; the other tests in `previous_run` use their own `Record`.
#[test]
fn the_instance_release_drops_the_lock_then_removes_the_marker() {
    let _global = crate::previous_run::GLOBAL_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("quitmark-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let started = crate::previous_run::at_start(&dir);
    assert!(started.clean);
    let marker = dir.join(crate::previous_run::MARKER);
    assert!(marker.exists());

    let seen = Rc::new(Cell::new(None));
    release_instance(Some(Lock {
        marker: marker.clone(),
        seen: Rc::clone(&seen),
    }));
    assert_eq!(seen.get(), Some(true), "the lock went first");
    assert!(!marker.exists(), "a clean exit removes the marker");
    // The next start (a restarted copy) finds a clean last run.
    assert!(crate::previous_run::at_start(&dir).clean);
    crate::previous_run::clean_exit();
    let _ = fs::remove_dir_all(&dir);
}
