// SPDX-License-Identifier: GPL-3.0-only

//! The doctor (01 S236, 13 S139): the program's one checklist.
//!
//! Each part of the program registers its own read-only checks at start
//! ([`Doctor::register`]); the doctor runs them only when asked (`doctor.run`, a Save
//! Diagnostics zip). Each check answers ok, warning or problem, with a detail line, a fix line
//! and where it was read. A check that panics gives one problem line ("check failed") and the
//! other checks still run.
//!
//! Every check names its program-map page (`page: "NN"`): `test/unit/test_doctor_pages.py`
//! fails when a page has no check and no written "Doctor checks: none, because <reason>.".
//!
//! A check is handed the [`Scope`]: a line that holds profile, settings or network details is
//! written in full only when its part is included, else the check gives counts only
//! ("profile: 2 problems, not included").

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, OnceLock};

use serde::Serialize;

use crate::sync::lock;

/// What a check found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    Warning,
    Problem,
}

impl Outcome {
    /// The word the README block and the answer use.
    pub fn word(self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Warning => "warning",
            Outcome::Problem => "problem",
        }
    }
}

/// One line of the doctor's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CheckResult {
    pub area: String,
    pub check: String,
    pub result: Outcome,
    pub detail: String,
    /// What to do; empty for an ok line that needs nothing.
    pub fix: String,
    /// Where it was read.
    pub source: String,
}

impl CheckResult {
    pub fn new(
        area: &str,
        check: &str,
        result: Outcome,
        detail: impl Into<String>,
        fix: impl Into<String>,
        source: &str,
    ) -> Self {
        Self {
            area: area.to_owned(),
            check: check.to_owned(),
            result,
            detail: detail.into(),
            fix: fix.into(),
            source: source.to_owned(),
        }
    }
}

/// Which parts a run may write in full: the open profile, the settings. `doctor.run` gives
/// everything ([`Scope::FULL`]); Save Diagnostics follows its ticked parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    pub profile: bool,
    pub settings: bool,
}

impl Scope {
    /// Every line in full.
    pub const FULL: Scope = Scope {
        profile: true,
        settings: true,
    };
}

/// A check's own work: its lines for this scope.
pub type CheckFn = Arc<dyn Fn(&Scope) -> Vec<CheckResult> + Send + Sync>;

/// A registered check.
#[derive(Clone)]
pub struct DoctorCheck {
    /// The program-map page that owns it ("01").
    pub page: &'static str,
    /// The area `doctor.run {area}` picks it by ("folders").
    pub area: &'static str,
    pub name: &'static str,
    pub run: CheckFn,
}

/// The fix of a check that panicked.
pub const FAILED_FIX: &str =
    "Send a Save Diagnostics zip with the report; system.log has the check's own error.";
/// Where a failed check's line was read.
const FAILED_SOURCE: &str = "the doctor";

/// The registered checks.
#[derive(Default)]
pub struct Doctor {
    checks: Mutex<Vec<DoctorCheck>>,
}

impl Doctor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a check; one with the same page and name replaces the old one.
    pub fn register(&self, check: DoctorCheck) {
        let mut checks = lock(&self.checks);
        match checks
            .iter_mut()
            .find(|c| c.page == check.page && c.name == check.name)
        {
            Some(old) => *old = check,
            None => checks.push(check),
        }
    }

    /// The registered areas, sorted, each once.
    pub fn areas(&self) -> Vec<&'static str> {
        let mut areas: Vec<&'static str> = lock(&self.checks).iter().map(|c| c.area).collect();
        areas.sort_unstable();
        areas.dedup();
        areas
    }

    /// Runs the checks of `area` (every check when `None`), in page order and, within a page,
    /// in the order they were registered. The checks run without the doctor's lock held.
    pub fn run(&self, area: Option<&str>, scope: &Scope) -> Report {
        let mut wanted: Vec<DoctorCheck> = lock(&self.checks)
            .iter()
            .filter(|c| area.is_none_or(|a| c.area == a))
            .cloned()
            .collect();
        wanted.sort_by(|a, b| a.page.cmp(b.page));
        let mut lines = Vec::new();
        for check in &wanted {
            lines.extend(run_one(check, scope));
        }
        Report::new(lines)
    }
}

/// One check's lines; a panic gives one problem line.
fn run_one(check: &DoctorCheck, scope: &Scope) -> Vec<CheckResult> {
    match catch_unwind(AssertUnwindSafe(|| (check.run)(scope))) {
        Ok(lines) => lines,
        Err(payload) => vec![CheckResult::new(
            check.area,
            check.name,
            Outcome::Problem,
            format!("check failed: {}", crate::log::panic_text(&*payload)),
            FAILED_FIX,
            FAILED_SOURCE,
        )],
    }
}

/// The program's one doctor.
pub fn global() -> &'static Doctor {
    static DOCTOR: OnceLock<Doctor> = OnceLock::new();
    DOCTOR.get_or_init(Doctor::new)
}

/// How many lines gave each result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub ok: u32,
    pub warning: u32,
    pub problem: u32,
}

/// What a run found: `doctor.run`'s answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    pub checks: Vec<CheckResult>,
    pub counts: Counts,
}

/// The README block's indent under a line's result word.
const INDENT: &str = "         ";

/// "1 problem", "2 problems".
fn plural(n: u32, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

impl Report {
    /// The report of these lines, counted.
    pub fn new(checks: Vec<CheckResult>) -> Self {
        let mut counts = Counts::default();
        for line in &checks {
            let n = match line.result {
                Outcome::Ok => &mut counts.ok,
                Outcome::Warning => &mut counts.warning,
                Outcome::Problem => &mut counts.problem,
            };
            *n = n.saturating_add(1);
        }
        Self { checks, counts }
    }

    /// The README block (setting 31): the counts, then each line with its fix and where it
    /// was read.
    ///
    /// ```text
    /// Doctor: 1 problem, 0 warnings, 3 ok
    /// problem  folders · Data folders inside the data folder: The profiles folder ...
    ///          fix: Options › Folders: choose a folder inside the data folder, ...
    ///          read from: the folder settings (Options › Folders)
    /// ```
    pub fn text(&self) -> String {
        let c = self.counts;
        let mut out = format!(
            "Doctor: {}, {}, {} ok\n",
            plural(c.problem, "problem"),
            plural(c.warning, "warning"),
            c.ok
        );
        for line in &self.checks {
            out.push_str(&format!(
                "{:<8} {} · {}: {}\n",
                line.result.word(),
                line.area,
                line.check,
                line.detail
            ));
            if !line.fix.is_empty() {
                out.push_str(&format!("{INDENT}fix: {}\n", line.fix));
            }
            if !line.source.is_empty() {
                out.push_str(&format!("{INDENT}read from: {}\n", line.source));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
