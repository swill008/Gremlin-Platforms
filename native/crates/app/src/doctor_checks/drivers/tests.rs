// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, drivers (01 S236, S237). New with the module; the tests do not compile on today's
//! code (`doctor_checks` does not exist there).

use super::*;

const BOTH: Scope = Scope {
    profile: true,
    settings: true,
};

fn fact(name: &str, installed: &str, state: &str) -> DriverFact {
    DriverFact {
        key: name.to_lowercase(),
        name: name.to_owned(),
        installed: installed.to_owned(),
        state: state.to_owned(),
        service: None,
        problem_code: None,
    }
}

#[test]
fn a_driver_that_is_not_installed_is_ok() {
    let line = driver_line(&fact("HidHide", "", "missing"));
    assert_eq!(line.result, Outcome::Ok);
    assert!(line.detail.contains("Not installed"));
}

#[test]
fn a_problem_code_is_a_problem_with_windows_reason() {
    let mut f = fact("ViGEmBus", "1.22.0", "same");
    f.problem_code = Some(28);
    let line = driver_line(&f);
    assert_eq!(line.result, Outcome::Problem);
    assert!(line.detail.contains("problem code 28"), "{}", line.detail);
    assert!(line.detail.contains("not installed"), "{}", line.detail);
    f.problem_code = Some(0);
    assert_eq!(driver_line(&f).result, Outcome::Ok);
}

#[test]
fn a_service_that_is_not_running_is_a_warning() {
    let mut f = fact("ViGEmBus", "1.22.0", "same");
    f.service = Some("stopped".to_owned());
    let line = driver_line(&f);
    assert_eq!(line.result, Outcome::Warning);
    assert!(line.detail.contains("stopped"));
    f.service = Some("running".to_owned());
    assert_eq!(driver_line(&f).result, Outcome::Ok);
}

#[test]
fn an_older_driver_is_a_warning() {
    assert_eq!(
        driver_line(&fact("vJoy", "2.1.8", "older")).result,
        Outcome::Warning
    );
    assert_eq!(
        driver_line(&fact("vJoy", "2.2.0", "newer")).result,
        Outcome::Ok
    );
}

#[test]
fn a_restart_windows_waits_for_is_a_warning() {
    assert_eq!(restart_line(Some(true)).result, Outcome::Warning);
    assert_eq!(restart_line(Some(false)).result, Outcome::Ok);
    assert_eq!(restart_line(None).result, Outcome::Ok);
}

#[test]
fn the_versions_the_drivers_owner_reads_become_one_fact_per_driver() {
    let facts = facts_from_versions(&[("vigembus".to_owned(), "9.9.9".to_owned())]);
    assert_eq!(facts.len(), DRIVERS.len());
    let vigem = facts.iter().find(|f| f.key == "vigembus").unwrap();
    assert_eq!(vigem.installed, "9.9.9");
    assert_eq!(vigem.state, "newer");
    let other = facts.iter().find(|f| f.key != "vigembus").unwrap();
    assert!(other.installed.is_empty());
    assert_eq!(other.state, "missing");
}

#[test]
fn the_registered_check_reads_through_the_installed_reader() {
    let all = checks();
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].page, all[0].area), ("06", "drivers"));

    install(Arc::new(|| {
        Ok::<DriverFacts, String>(DriverFacts {
            drivers: vec![fact("vJoy", "2.1.8", "older")],
            restart_pending: Some(false),
        })
    }));
    let lines = (all[0].run)(&BOTH);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].result, Outcome::Warning);

    install(Arc::new(|| {
        Err::<DriverFacts, String>("no answer".to_owned())
    }));
    let lines = (all[0].run)(&BOTH);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].detail.contains("no answer"));
}
