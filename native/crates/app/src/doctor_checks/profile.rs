// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, profile (01 S236, S237; page 04): the open profile's Health findings as one part,
//! and the two checks Health does not have, modes no binding can reach and actions with no
//! target (`gremlin_core::doctor_profile`). Read only.
//!
//! - **Health.** Read through the program's Health count (`main_health::program_health`, the
//!   one `HealthResults` the Health window and the toolbar number use). A `notFound` finding is
//!   a problem; any other finding a warning. The Health window is unchanged.
//! - **Modes** and **actions**: the open profile's document, read through a reader handed in
//!   once at start ([`install`]). Each finding is a problem.
//!
//! Every line here holds profile details, so with the open profile unticked
//! (`Scope::profile` false) it gives a count only: `profile: 2 problems, not included`.

use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_core::doctor_profile;
use gremlin_core::health;
use gremlin_core::profile_xml::Profile;
use gremlin_core::sync::lock;

use super::access::row;

#[cfg(test)]
mod tests;

const AREA: &str = "profile";
const HEALTH_SOURCE: &str = "Health (the open profile's findings)";
const PROFILE_SOURCE: &str = "the open profile";
/// Findings written out before "and N more".
const LISTED: usize = 5;

/// The open profile's document; `None` when none is open.
pub(crate) type ProfileReader = Arc<dyn Fn() -> Option<Profile> + Send + Sync>;

static READER: OnceLock<Mutex<Option<ProfileReader>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<ProfileReader>> {
    READER.get_or_init(Mutex::default)
}

/// Gives the checks the open profile's reader (once at start).
pub(crate) fn install(reader: ProfileReader) {
    *lock(slot()) = Some(reader);
}

fn problems(count: usize) -> String {
    format!(
        "{count} {}",
        if count == 1 { "problem" } else { "problems" }
    )
}

/// The counts-only text of a part that is not ticked.
fn counted(count: usize) -> String {
    format!("profile: {}, not included", problems(count))
}

fn listed(texts: &[String]) -> String {
    let mut text = texts
        .iter()
        .take(LISTED)
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    if texts.len() > LISTED {
        text.push_str(&format!("; and {} more", texts.len() - LISTED));
    }
    text
}

/// The open profile's Health findings as `(check, why)`, or why they could not be read.
fn read_health() -> Result<Vec<(String, String)>, String> {
    let count = crate::main_health::program_health()
        .ok_or_else(|| "Health is not ready yet.".to_owned())?;
    Ok(count
        .open_findings()?
        .into_iter()
        .flat_map(|(_, findings)| findings)
        .map(|finding| (finding.check.to_owned(), finding.why))
        .collect())
}

/// The Health line.
pub(super) fn health_lines(
    found: Result<Vec<(String, String)>, String>,
    scope: &Scope,
) -> Vec<CheckResult> {
    const CHECK: &str = "Health findings";
    let findings = match found {
        Ok(findings) => findings,
        Err(why) => {
            return vec![row(
                AREA,
                CHECK,
                Outcome::Warning,
                format!("Health could not be read: {why}"),
                "Try again in a moment.",
                HEALTH_SOURCE,
            )]
        }
    };
    if findings.is_empty() {
        return vec![row(
            AREA,
            CHECK,
            Outcome::Ok,
            "Health has no findings in the open profile.",
            "",
            HEALTH_SOURCE,
        )];
    }
    let result = if findings.iter().any(|(check, _)| check == "notFound") {
        Outcome::Problem
    } else {
        Outcome::Warning
    };
    let first = findings.first().map_or("", |(check, _)| check.as_str());
    let fix = health::fix(first);
    let detail = if scope.profile {
        let mut parts = Vec::new();
        for check in health::CHECKS {
            let n = findings.iter().filter(|(c, _)| c == check).count();
            if n > 0 {
                parts.push(format!("{n} {}", health::label(check)));
            }
        }
        let whys: Vec<String> = findings.iter().map(|(_, why)| why.clone()).collect();
        format!("{}. {}", parts.join(", "), listed(&whys))
    } else {
        counted(findings.len())
    };
    vec![row(AREA, CHECK, result, detail, fix, HEALTH_SOURCE)]
}

/// The modes line.
pub(super) fn mode_lines(profile: Option<&Profile>, scope: &Scope) -> Vec<CheckResult> {
    const CHECK: &str = "modes a binding can reach";
    let Some(profile) = profile else {
        return no_profile(CHECK);
    };
    let found = doctor_profile::unreachable_modes(profile);
    if found.is_empty() {
        return vec![row(
            AREA,
            CHECK,
            Outcome::Ok,
            "Every mode can be reached.",
            "",
            PROFILE_SOURCE,
        )];
    }
    let detail = if scope.profile {
        format!("No binding can switch to: {}.", found.join(", "))
    } else {
        counted(found.len())
    };
    vec![row(
        AREA,
        CHECK,
        Outcome::Problem,
        detail,
        "Add a Change Mode action that goes to the mode, or delete the mode in Manage Modes.",
        PROFILE_SOURCE,
    )]
}

/// The actions line.
pub(super) fn action_lines(profile: Option<&Profile>, scope: &Scope) -> Vec<CheckResult> {
    const CHECK: &str = "actions have a target";
    let Some(profile) = profile else {
        return no_profile(CHECK);
    };
    let found = doctor_profile::actions_without_target(profile);
    if found.is_empty() {
        return vec![row(
            AREA,
            CHECK,
            Outcome::Ok,
            "Every action a binding uses has its target.",
            "",
            PROFILE_SOURCE,
        )];
    }
    let detail = if scope.profile {
        let texts: Vec<String> = found
            .iter()
            .map(|f| {
                let name = if f.label.is_empty() {
                    &f.kind
                } else {
                    &f.label
                };
                format!("{name}: {}", f.why)
            })
            .collect();
        listed(&texts)
    } else {
        counted(found.len())
    };
    vec![row(
        AREA,
        CHECK,
        Outcome::Problem,
        detail,
        "Open the binding and choose a target for the action, or remove the action.",
        PROFILE_SOURCE,
    )]
}

fn no_profile(check: &str) -> Vec<CheckResult> {
    vec![row(
        AREA,
        check,
        Outcome::Ok,
        "No profile is open.",
        "",
        PROFILE_SOURCE,
    )]
}

fn open_profile() -> Option<Profile> {
    let reader = lock(slot()).clone();
    reader.and_then(|read| read())
}

/// The checks this module registers.
pub(crate) fn checks() -> Vec<DoctorCheck> {
    vec![
        DoctorCheck {
            page: "04",
            area: AREA,
            name: "profile-health",
            run: Arc::new(|scope: &Scope| health_lines(read_health(), scope)),
        },
        DoctorCheck {
            page: "04",
            area: AREA,
            name: "profile-modes",
            run: Arc::new(|scope: &Scope| mode_lines(open_profile().as_ref(), scope)),
        },
        DoctorCheck {
            page: "04",
            area: AREA,
            name: "profile-actions",
            run: Arc::new(|scope: &Scope| action_lines(open_profile().as_ref(), scope)),
        },
    ]
}
