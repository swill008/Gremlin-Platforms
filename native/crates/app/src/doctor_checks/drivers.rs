// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, drivers (01 S236, S237): for each driver (vJoy, ViGEmBus, HidHide) its service
//! state, its device's problem code and whether Windows waits for a restart. Read only, and
//! never through vJoy itself: the facts come from a reader handed in once at start
//! ([`install`]), over the Drivers owner (the same facts `drivers.status` answers: installed
//! version and state against the bundled version) and Windows' own device and service answers.
//!
//! [`facts_from_versions`] makes the first half from the installed versions the Drivers
//! owner reads; the reader adds the service state, the problem code and the restart answer.
//!
//! - Not installed: ok (the driver is optional; the line says so).
//! - A problem code other than 0: a problem, with Windows' reason for the common codes.
//! - A service that is not running: a warning.
//! - Installed but older than the bundled version: a warning.
//! - A restart Windows waits for: a warning on its own line.

use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_core::sync::lock;
use gremlin_helper::drivers::{status_of, DRIVERS};
use gremlin_os_win::driver_state;

use super::access::row;

#[cfg(test)]
mod tests;

const AREA: &str = "drivers";
const SOURCE: &str = "the Drivers owner (drivers.status) and Windows' device and service state";

/// One driver as the doctor reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DriverFact {
    pub key: String,
    pub name: String,
    /// The installed version; empty when not installed.
    pub installed: String,
    /// `missing`, `older`, `same` or `newer` (the Drivers owner's state).
    pub state: String,
    /// The driver's Windows service state (`running`, `stopped`...); `None` when it has none or
    /// could not be read.
    pub service: Option<String>,
    /// The device's problem code (Windows' Device Manager code); 0 or `None` for none.
    pub problem_code: Option<u32>,
}

/// What the drivers checks read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DriverFacts {
    pub drivers: Vec<DriverFact>,
    /// Whether Windows waits for a restart; `None` when it could not be read.
    pub restart_pending: Option<bool>,
}

/// The reader of the facts; an `Err` is why they could not be read.
pub(crate) type DriverReader = Arc<dyn Fn() -> Result<DriverFacts, String> + Send + Sync>;

static READER: OnceLock<Mutex<Option<DriverReader>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<DriverReader>> {
    READER.get_or_init(Mutex::default)
}

/// Gives the checks their reader (once at start).
pub(crate) fn install(reader: DriverReader) {
    *lock(slot()) = Some(reader);
}

/// The facts the Drivers owner's versions give (`(key, installed version)`; empty when not
/// installed), with no service state or problem code yet.
pub(crate) fn facts_from_versions(versions: &[(String, String)]) -> Vec<DriverFact> {
    DRIVERS
        .iter()
        .map(|info| {
            let installed = versions
                .iter()
                .find(|(key, _)| key == info.key)
                .map(|(_, version)| version.clone())
                .unwrap_or_default();
            let status = status_of(info, &installed);
            DriverFact {
                key: info.key.to_owned(),
                name: info.name.to_owned(),
                installed,
                state: status.state.to_owned(),
                service: None,
                problem_code: None,
            }
        })
        .collect()
}

/// Puts Windows' own answers on the facts: each driver's service state and problem code and
/// whether a restart waits. `facts` come from [`facts_from_versions`].
pub(crate) fn with_windows_state(
    mut facts: Vec<DriverFact>,
    seams: &dyn driver_state::StateSeams,
) -> DriverFacts {
    for fact in &mut facts {
        let state = driver_state::read_driver(seams, &fact.key);
        fact.service = state.service;
        fact.problem_code = state.problem_code;
    }
    DriverFacts {
        drivers: facts,
        restart_pending: driver_state::restart_pending(seams),
    }
}

/// The reader over Windows (01 S237): the installed versions from `versions` (the Drivers
/// owner's answer), joined with each driver's service state, problem code and the restart
/// answer from Windows' Service Control Manager, PnP manager and registry. Read only.
pub(crate) fn windows_reader(
    versions: impl Fn() -> Result<Vec<(String, String)>, String> + Send + Sync + 'static,
) -> DriverReader {
    Arc::new(move || {
        let versions = versions()?;
        Ok(with_windows_state(
            facts_from_versions(&versions),
            &driver_state::WindowsSeams,
        ))
    })
}

/// Windows' reason for a Device Manager problem code (the common ones).
fn problem_words(code: u32) -> &'static str {
    match code {
        1 => "the device is not configured correctly",
        10 => "the device cannot start",
        14 => "the device needs a restart",
        22 => "the device is disabled",
        28 => "the driver is not installed",
        31 => "the device is not working properly",
        37 => "the driver returned a failure when it started",
        39 => "the driver is damaged or missing",
        43 => "the device reported a problem and Windows stopped it",
        52 => "Windows cannot verify the driver's signature",
        _ => "see Device Manager for the reason",
    }
}

/// The lines for one driver.
fn driver_line(fact: &DriverFact) -> CheckResult {
    let check = format!("{} is healthy", fact.name);
    let line = |result, detail: String, fix: &str| row(AREA, &check, result, detail, fix, SOURCE);
    if fact.installed.is_empty() {
        return line(Outcome::Ok, "Not installed (optional).".to_owned(), "");
    }
    if let Some(code) = fact.problem_code.filter(|c| *c != 0) {
        return line(
            Outcome::Problem,
            format!(
                "Version {}: Windows reports problem code {code}: {}.",
                fact.installed,
                problem_words(code)
            ),
            "Open Device Manager and look at the device, or reinstall the driver in Tools > Drivers.",
        );
    }
    if let Some(service) = fact.service.as_deref().filter(|s| *s != "running") {
        return line(
            Outcome::Warning,
            format!("Version {}: its service is {service}.", fact.installed),
            "Restart Windows, or reinstall the driver in Tools > Drivers.",
        );
    }
    if fact.state == "older" {
        return line(
            Outcome::Warning,
            format!(
                "Version {} is older than the one shipped with the program.",
                fact.installed
            ),
            "Update it in Tools > Drivers.",
        );
    }
    line(Outcome::Ok, format!("Version {}.", fact.installed), "")
}

fn restart_line(pending: Option<bool>) -> CheckResult {
    let check = "Windows waits for a restart";
    match pending {
        Some(true) => row(
            AREA,
            check,
            Outcome::Warning,
            "Windows waits for a restart to finish a driver or update change.",
            "Restart Windows.",
            SOURCE,
        ),
        Some(false) => row(
            AREA,
            check,
            Outcome::Ok,
            "No restart is waiting.",
            "",
            SOURCE,
        ),
        None => row(
            AREA,
            check,
            Outcome::Ok,
            "Whether Windows waits for a restart could not be read.",
            "",
            SOURCE,
        ),
    }
}

/// The lines for `facts`: one per driver, then the restart line.
pub(super) fn evaluate(facts: &DriverFacts) -> Vec<CheckResult> {
    let mut lines: Vec<CheckResult> = facts.drivers.iter().map(driver_line).collect();
    lines.push(restart_line(facts.restart_pending));
    lines
}

fn unread(why: &str) -> Vec<CheckResult> {
    vec![row(
        AREA,
        "drivers can be read",
        Outcome::Warning,
        format!("The drivers could not be read: {why}"),
        "Open Tools > Drivers; if it also fails, restart the program.",
        SOURCE,
    )]
}

/// The checks this module registers.
pub(crate) fn checks() -> Vec<DoctorCheck> {
    vec![DoctorCheck {
        page: "06",
        area: AREA,
        name: "drivers-health",
        run: Arc::new(|_scope: &Scope| {
            let reader = lock(slot()).clone();
            match reader {
                None => unread("the program has not told the doctor how to read them."),
                Some(read) => match read() {
                    Ok(facts) => evaluate(&facts),
                    Err(why) => unread(&why),
                },
            }
        }),
    }]
}
