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

// -- Windows' own state (01 S237) ----------------------------------------------------------

use gremlin_os_win::driver_state::StateSeams;

struct FakeWindows {
    restart: bool,
}

impl StateSeams for FakeWindows {
    fn service_state(&self, service: &str) -> Option<String> {
        (service == "ViGEmBus").then(|| "stopped".to_owned())
    }
    fn problem_codes(&self, service: &str) -> Vec<u32> {
        if service == "ViGEmBus" {
            vec![0, 28]
        } else {
            Vec::new()
        }
    }
    fn key_exists(&self, _parent: &str, name: &str) -> Option<bool> {
        Some(self.restart && name == "RebootPending")
    }
    fn value(&self, _path: &str, _name: &str) -> Option<String> {
        None
    }
}

#[test]
fn every_driver_has_a_service_name_to_read() {
    for info in DRIVERS.iter() {
        assert!(
            driver_state::service_of(info.key).is_some(),
            "{} has no service name in os_win::driver_state",
            info.key
        );
    }
}

#[test]
fn windows_state_lands_on_the_facts_and_makes_the_lines() {
    let versions = vec![("vigembus".to_owned(), "1.22.0".to_owned())];
    let facts = with_windows_state(
        facts_from_versions(&versions),
        &FakeWindows { restart: true },
    );
    let vigem = facts.drivers.iter().find(|d| d.key == "vigembus").unwrap();
    assert_eq!(vigem.service.as_deref(), Some("stopped"));
    assert_eq!(vigem.problem_code, Some(28));
    assert_eq!(facts.restart_pending, Some(true));
    let lines = evaluate(&facts);
    assert!(lines
        .iter()
        .any(|l| l.result == Outcome::Problem && l.detail.contains("problem code 28")));
    assert!(lines
        .iter()
        .any(|l| l.result == Outcome::Warning && l.detail.contains("waits for a restart")));
}

#[test]
fn the_windows_reader_joins_versions_with_windows_state_and_passes_an_error_on() {
    // Under test the real reads answer nothing, so only the versions' half is filled in.
    let reader = windows_reader(|| Ok(vec![("vjoy".to_owned(), "2.2.2.0".to_owned())]));
    let facts = reader().unwrap();
    assert_eq!(facts.drivers.len(), DRIVERS.len());
    let vjoy = facts.drivers.iter().find(|d| d.key == "vjoy").unwrap();
    assert_eq!(vjoy.installed, "2.2.2.0");
    assert_eq!(vjoy.service, None);
    assert_eq!(facts.restart_pending, None);
    let failing = windows_reader(|| Err("not ready".to_owned()));
    assert_eq!(failing().unwrap_err(), "not ready");
}

// Fails on the old code: a driver line was named "vJoy is healthy" even beside a problem
// (01 S236, T5); every line of one driver now carries the one name "vJoy driver".
#[test]
fn a_driver_line_is_named_by_the_driver_not_by_its_health() {
    let mut f = fact("vJoy", "2.1.8", "older");
    assert_eq!(driver_line(&f).check, "vJoy driver");
    f.problem_code = Some(28);
    assert_eq!(driver_line(&f).check, "vJoy driver");
    assert_eq!(restart_line(Some(true)).check, "Pending Windows restart");
    assert_eq!(restart_line(Some(false)).check, "Pending Windows restart");
}
