// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's check that Log When Not Responding is off (01 S236): while it is on, a
//! watchdog thread checks the window thread every second and writes freeze reports, which is
//! for finding a freeze, not for everyday use. Read through the watchdog's own reader of the
//! option ([`crate::watchdog::wanted`]).

use std::sync::Arc;

use gremlin_core::config::Config;
use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};

pub(super) const AREA: &str = "log-when-not-responding";
pub(super) const CHECK: &str = "Log When Not Responding is off";
const SOURCE: &str = "the setting Options \u{203a} General \u{203a} Diagnostics \u{203a} Log When \
                      Not Responding";
pub(super) const ON_FIX: &str = "Options \u{203a} General \u{203a} Diagnostics: untick Log When \
                                 Not Responding once the freeze it was for is found.";

pub(super) fn checks(config: &Arc<Config>) -> Vec<DoctorCheck> {
    let config = Arc::clone(config);
    vec![DoctorCheck {
        page: "01",
        area: AREA,
        name: CHECK,
        run: Arc::new(move |_: &Scope| vec![line(crate::watchdog::wanted(&config))]),
    }]
}

pub(super) fn line(on: bool) -> CheckResult {
    if on {
        CheckResult::new(
            AREA,
            CHECK,
            Outcome::Warning,
            "Log When Not Responding is on: a watchdog thread checks the window thread every \
             second and writes a report to system.log at each freeze.",
            ON_FIX,
            SOURCE,
        )
    } else {
        CheckResult::new(
            AREA,
            CHECK,
            Outcome::Ok,
            "Log When Not Responding is off.",
            "",
            SOURCE,
        )
    }
}

#[cfg(test)]
mod tests;
