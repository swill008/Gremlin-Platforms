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
    assert!(matches!(folder_writable(&file), Writable::No(_)));
}

// A-DC-2. Fails on the old code: `PROBE_PREFIX`, `Writable` and `classify` do not exist there
// (the check wrote `.doctor-write-test-*` with its own copy in the folders check).
#[test]
fn the_probe_leaves_nothing_behind() {
    let dir = temp_dir("probe");
    assert_eq!(folder_writable(&dir), Writable::Yes);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

// A-DC-2: a file that was made but could not be removed means the folder CAN be written. Fails
// on the old code: both results were an error "can't be written".
#[test]
fn a_probe_that_cannot_be_removed_is_a_warning_not_a_write_failure() {
    let still = classify(Ok(()), Err("in use".to_owned()));
    assert_eq!(still, Writable::YesButProbeLeft("in use".to_owned()));
    assert_eq!(
        classify(Err("denied".to_owned()), Ok(())),
        Writable::No("denied".to_owned())
    );
    assert_eq!(classify(Ok(()), Ok(())), Writable::Yes);
    let dir = temp_dir("left");
    let line = row_for("logs", &dir, still);
    assert_eq!(line.result, Outcome::Warning);
    assert!(
        line.detail.contains("left in the folder"),
        "{}",
        line.detail
    );
    assert!(line.fix.contains(PROBE_PREFIX), "{}", line.fix);
    let _ = std::fs::remove_dir_all(&dir);
}

// A-DC-2: a probe an earlier run left (an older file, another process id) is swept at the
// next check; this process's own file and a young one (another copy's, in use) stay. Fails on
// the old code: nothing swept a left-over file.
#[test]
fn a_probe_left_by_an_earlier_run_is_swept_and_a_young_or_own_one_is_not() {
    let dir = temp_dir("sweep");
    let old = dir.join(format!("{PROBE_PREFIX}1-0.tmp"));
    let young = dir.join(format!("{PROBE_PREFIX}2-0.tmp"));
    let own = dir.join(format!("{PROBE_PREFIX}{}-9999.tmp", std::process::id()));
    for file in [&old, &young, &own] {
        std::fs::write(file, b"").unwrap();
    }
    use gremlin_core::clock::{Clock, SystemClock};
    let hour_ago = SystemClock.now() - std::time::Duration::from_secs(3600);
    for file in [&old, &own] {
        std::fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(hour_ago)
            .unwrap();
    }
    assert_eq!(folder_writable(&dir), Writable::Yes);
    assert!(!old.exists());
    assert!(young.exists());
    assert!(own.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

// A-DC-3: the two registered checks are named by what they look at (the name is what a check
// that panicked shows). Fails on the old code: "folders-writable" and "administrator".
#[test]
fn the_registered_check_names_are_words_not_ids() {
    for check in checks() {
        assert!(check.name.contains(' '), "{}", check.name);
    }
}

#[test]
fn the_administrator_line_says_which_and_is_never_a_problem() {
    for answer in [Some(true), Some(false)] {
        let line = elevated_row(answer);
        assert_eq!(line.result, Outcome::Ok);
        assert_eq!(line.area, "access");
    }
    assert!(elevated_row(Some(true)).detail.contains("as administrator"));
    assert!(elevated_row(Some(false)).detail.contains("normal user"));
}

/// 01 S237 (answer 32): an answer that could not be read was not checked, so it is not Ok.
/// Fails on the old code: the line was Ok for an unknown answer.
#[test]
fn an_unknown_administrator_answer_is_a_warning() {
    let line = elevated_row(None);
    assert_eq!(line.result, Outcome::Warning);
    assert!(line.detail.contains("could not be read"));
    assert!(!line.fix.is_empty());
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
    let folders = all
        .iter()
        .find(|c| c.name == "Logs folder writing")
        .unwrap();
    let lines = (folders.run)(&BOTH);
    assert!(lines.iter().all(|r| r.result == Outcome::Ok));
    let admin = all
        .iter()
        .find(|c| c.name == "Administrator rights")
        .unwrap();
    assert!(((admin.run)(&BOTH))[0].detail.contains("as administrator"));
}

// Fails on the old code: the administrator line was named "program runs as administrator" and
// stayed ok with the detail "The program runs as a normal user." (01 S237, T5: a false line).
#[test]
fn the_administrator_line_is_named_by_its_subject_for_both_answers() {
    for elevated in [Some(true), Some(false), None] {
        let line = elevated_row(elevated);
        assert_eq!(line.check, "Administrator rights");
    }
    let logs = temp_dir("named");
    assert_eq!(folder_row("logs", &logs).check, "Logs folder writing");
    let _ = std::fs::remove_dir_all(&logs);
}
