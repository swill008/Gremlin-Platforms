// SPDX-License-Identifier: GPL-3.0-only

//! The program's History: its words and key names, and the store over a temporary folder.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use gremlin_core::clock::SystemClock;
use gremlin_core::notices::hub::Hub;

use super::*;
use crate::runtime::main_jobs::MainJobs;

#[test]
fn a_key_id_that_is_no_number_is_named_key_and_the_id() {
    assert_eq!(key_label("abc"), "Key abc");
    assert_eq!(key_label(""), "Key ");
}

#[test]
fn settings_words_are_the_options_windows() {
    let words = ProgramWords;
    // A name the table does not know is shown spaced and capitalised; a stored choice with no
    // shown words is its own text.
    assert_eq!(
        words.entry_title("some-name", ""),
        layout::entry_title("some-name", "")
    );
    assert_eq!(
        words.shown_choice("global", "none", "nothing", "stored"),
        "stored"
    );
}

#[test]
fn the_history_is_built_over_its_folder_and_starts_empty() {
    let dir = std::env::temp_dir().join(format!("gremlin-j3-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let main = Arc::new(MainJobs::default());
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(main));
    let running = Arc::new(AtomicBool::new(false));
    let history = build(HistoryParts {
        history_dir: dir.join("history"),
        profiles_dir: dir.join("profiles"),
        running: Arc::new(move || running.load(std::sync::atomic::Ordering::SeqCst)),
        notices,
        activity: Arc::new(ActivityLog::new()),
        clock,
    });
    assert_eq!(history.history.summary(), (0, 0));
    assert!(history.history.entries(None).is_empty());
    history.history.close();
    let _ = Duration::ZERO;
    let _ = std::fs::remove_dir_all(&dir);
}
