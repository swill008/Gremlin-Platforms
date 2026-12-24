// SPDX-License-Identifier: GPL-3.0-only

//! The shell's checks registered together (01 S236, S237). Fails on the old code: there was no
//! doctor and no checks.

use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::clock::VirtualClock;
use gremlin_core::doctor::{Outcome, Scope};

use super::*;

/// 01 S236, S237: the first checks and the four more groups register under their areas (nothing runs at registering).
#[test]
fn the_first_checks_register_under_their_areas() {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-doctor-register-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    ));
    let program = Program {
        config: Arc::clone(&config),
        folders: Arc::new(DataFolders::new(dir.join("profile"), Some(config))),
        root: dir.join("program"),
        exe: dir.join("program").join("gremlin_platforms.exe"),
        version: "2.0.7".to_owned(),
        started: SystemTime::UNIX_EPOCH,
    };
    let doctor = Doctor::new();
    register_all(&doctor, &program);
    assert_eq!(
        doctor.areas(),
        [
            "access",
            "copies",
            "drivers",
            "folders",
            "log-when-not-responding",
            "logs",
            "plugins",
            "profile",
            "settings",
            "versions"
        ]
    );
    // A-DC-8: the registered checks also answer. The folders check reads this start's folders, so
    // it has an ok line. The access check reads facts the shell installs once at start (a
    // process-wide slot other tests fill), so here only that it gives lines of its own area.
    let folders = doctor.run(Some("folders"), &Scope::FULL);
    assert!(
        folders.checks.iter().any(|c| c.result == Outcome::Ok),
        "{:?}",
        folders.checks
    );
    let access = doctor.run(Some("access"), &Scope::FULL);
    assert!(!access.checks.is_empty());
    assert!(access.checks.iter().all(|c| c.area == "access"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S233, S236 (T5): the last-run line is shown as "Last run", not its id "previous-run", and
/// the one name serves the ok line and the warning alike. Fails on the old code: the shown name
/// was the id.
#[test]
fn the_previous_run_line_is_shown_as_last_run() {
    use crate::previous_run::{check_result, PreviousExit};
    let clean = check_result(&PreviousExit {
        clean: true,
        last_start: None,
        dump: None,
        crash_line: None,
    });
    assert_eq!(clean.check, "Last run");
    // A-DC-8: the id stays in the answer; only the shown name is a word.
    assert_eq!(clean.area, "previous-run");
    let unclean = check_result(&PreviousExit {
        clean: false,
        last_start: None,
        dump: None,
        crash_line: None,
    });
    assert_eq!(unclean.check, "Last run");
    assert_eq!(unclean.area, "previous-run");
}
