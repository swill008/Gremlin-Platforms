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

/// 01 S236: every check is named by what it looks at. A tripwire, not a bug fix: it fails only
/// when a name is mistyped, dropped or renamed without this list (test_naming_rule.py holds the
/// old names that must not return). The results' names depend on the machine, so this reads
/// the sources that give them.
#[test]
fn every_check_has_its_new_name() {
    let sources = [
        include_str!("folders.rs"),
        include_str!("versions.rs"),
        include_str!("copies.rs"),
        include_str!("logs.rs"),
        include_str!("settings_switch.rs"),
        include_str!("profile.rs"),
        include_str!("settings.rs"),
        include_str!("drivers.rs"),
        include_str!("plugins.rs"),
        include_str!("access.rs"),
        include_str!("../osc_diagnose.rs"),
        include_str!("../previous_run.rs"),
    ]
    .join("\n");
    for name in [
        "Data folder location",
        "Data folder writing",
        "Program file versions",
        "Other running copies",
        "Errors in the logs since this start",
        "Log When Not Responding",
        "Health findings",
        "Reachable modes",
        "Action targets",
        "Settings file saving",
        "Setting limits",
        "Changed settings",
        "Driver list",
        "Plugin loading",
        "Script loading",
        "Logs folder writing",
        "Administrator rights",
        "OSC",
        "Last run",
    ] {
        assert!(
            sources.contains(&format!("\"{name}\"")),
            "no check is named {name:?}"
        );
    }
}
