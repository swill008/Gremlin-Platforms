// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, access (01 S237). The tests are new with the module: they do not compile on today's
//! code (`doctor_checks` does not exist there).

use super::*;
use gremlin_core::doctor::Scope;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-doctor-access-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const BOTH: Scope = Scope {
    profile: true,
    settings: true,
};

#[test]
fn writable_folders_are_ok_and_the_test_file_is_removed() {
    let logs = temp_dir("logs");
    let found = evaluate(&AccessFacts {
        logs: logs.clone(),
        elevated: None,
    });
    // Fails on the old code: the access check tested the data folder too (two lines).
    assert_eq!(found.len(), 1);
    assert!(found.iter().all(|r| r.result == Outcome::Ok));
    assert_eq!(std::fs::read_dir(&logs).unwrap().count(), 0);
}

#[test]
fn a_folder_that_is_missing_is_a_problem() {
    let data = temp_dir("here");
    let logs = data.join("not-made");
    let found = evaluate(&AccessFacts {
        logs,
        elevated: Some(false),
    });
    assert_eq!(found[0].result, Outcome::Problem);
    assert!(found[0].detail.contains("does not exist"));
    assert!(!found[0].fix.is_empty());
}

#[test]
fn a_folder_that_is_a_file_is_a_problem() {
    let dir = temp_dir("file");
    let file = dir.join("a-file");
    std::fs::write(&file, b"x").unwrap();
    assert!(folder_writable(&file).is_err());
}

#[test]
fn the_administrator_line_says_which_and_is_never_a_problem() {
    for answer in [Some(true), Some(false), None] {
        let line = elevated_row(answer);
        assert_eq!(line.result, Outcome::Ok);
        assert_eq!(line.area, "access");
    }
    assert!(elevated_row(Some(true)).detail.contains("as administrator"));
    assert!(elevated_row(Some(false)).detail.contains("normal user"));
}

#[test]
fn the_registered_checks_read_what_was_installed() {
    let dir = temp_dir("installed");
    install(AccessFacts {
        logs: dir,
        elevated: Some(true),
    });
    let all = checks();
    assert!(all.iter().all(|c| c.page == "01" && c.area == "access"));
    let folders = all.iter().find(|c| c.name == "folders-writable").unwrap();
    let lines = (folders.run)(&BOTH);
    assert!(lines.iter().all(|r| r.result == Outcome::Ok));
    let admin = all.iter().find(|c| c.name == "administrator").unwrap();
    assert!(((admin.run)(&BOTH))[0].detail.contains("as administrator"));
}

// Fails on the old code: the administrator line was named "program runs as administrator" and
// stayed ok with the detail "The program runs as a normal user." (01 S237, T5: a false line).
#[test]
fn the_administrator_line_is_named_by_its_subject_for_both_answers() {
    for elevated in [Some(true), Some(false), None] {
        let line = elevated_row(elevated);
        assert_eq!(line.check, "Administrator rights");
        assert_eq!(line.result, Outcome::Ok);
    }
    let logs = temp_dir("named");
    assert_eq!(folder_row("logs", &logs).check, "Logs folder writing");
    let _ = std::fs::remove_dir_all(&logs);
}
