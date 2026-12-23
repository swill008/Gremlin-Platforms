// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, access (01 S237): whether the log folder can be written (the folders check tests
//! the data folders), and whether the program runs as administrator. The folder check makes one empty file in the folder and
//! removes it again, the way the program's own safe write makes a temporary file first. The
//! folders and the administrator answer are handed in once at start ([`install`]); the folders
//! are fixed for the session (`DataFolders::freeze_start_folders`).
//!
//! [`row`] and [`folder_writable`] are also what the settings checks use.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_core::sync::lock;

#[cfg(test)]
mod tests;

/// What the access checks read.
#[derive(Clone, Debug, Default)]
pub(crate) struct AccessFacts {
    /// The logs folder.
    pub logs: PathBuf,
    /// Whether the program runs as administrator; `None` when it could not be read.
    pub elevated: Option<bool>,
}

static FACTS: OnceLock<Mutex<Option<AccessFacts>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<AccessFacts>> {
    FACTS.get_or_init(Mutex::default)
}

/// Tells the checks where the folders are (once at start, from the frozen start folders).
pub(crate) fn install(facts: AccessFacts) {
    *lock(slot()) = Some(facts);
}

/// One doctor line.
pub(super) fn row(
    area: &str,
    check: &str,
    result: Outcome,
    detail: impl Into<String>,
    fix: impl Into<String>,
    source: &str,
) -> CheckResult {
    CheckResult {
        area: area.to_owned(),
        check: check.to_owned(),
        result,
        detail: detail.into(),
        fix: fix.into(),
        source: source.to_owned(),
    }
}

static PROBES: AtomicU32 = AtomicU32::new(0);

/// `Ok` when an empty file can be made in `dir` (and is removed again); else why not.
pub(super) fn folder_writable(dir: &Path) -> Result<(), String> {
    if !dir.is_dir() {
        return Err("the folder does not exist".to_owned());
    }
    let probe = dir.join(format!(
        ".doctor-write-test-{}-{}",
        std::process::id(),
        PROBES.fetch_add(1, Ordering::Relaxed)
    ));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .map_err(|e| e.to_string())?;
    std::fs::remove_file(&probe).map_err(|e| format!("a test file could not be removed: {e}"))
}

/// What the administrator line looks at (named by its subject, never by a state: the line
/// is ok for a normal user and for an administrator alike).
pub(super) const ADMIN_CHECK: &str = "Administrator rights";

/// "logs" as a name starts: "Logs".
fn capitalised(label: &str) -> String {
    let mut chars = label.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn folder_row(label: &str, dir: &Path) -> CheckResult {
    let check = format!("{} folder writing", capitalised(label));
    match folder_writable(dir) {
        Ok(()) => row(
            "access",
            &check,
            Outcome::Ok,
            dir.display().to_string(),
            "",
            "a test file made and removed in the folder",
        ),
        Err(why) => row(
            "access",
            &check,
            Outcome::Problem,
            format!("{}: {why}", dir.display()),
            format!(
                "Give your Windows account write access to the {label} folder, or choose another in Options."
            ),
            "a test file made and removed in the folder",
        ),
    }
}

/// The lines for `facts`.
pub(super) fn evaluate(facts: &AccessFacts) -> Vec<CheckResult> {
    // The data folder is tested by the folders check (01 S236), not again here.
    vec![folder_row("logs", &facts.logs)]
}

/// The administrator line.
pub(super) fn elevated_row(elevated: Option<bool>) -> CheckResult {
    let (detail, fix) = match elevated {
        Some(true) => (
            "The program runs as administrator. Files it makes may belong to the administrator account.",
            "",
        ),
        Some(false) => ("The program runs as a normal user.", ""),
        None => ("Whether the program runs as administrator could not be read.", ""),
    };
    row(
        "access",
        ADMIN_CHECK,
        Outcome::Ok,
        detail,
        fix,
        "the program's own process",
    )
}

fn not_installed(check: &str) -> Vec<CheckResult> {
    vec![row(
        "access",
        check,
        Outcome::Warning,
        "The program has not told the doctor where its folders are.",
        "Restart the program; if it stays, report it.",
        "the doctor's start-up wiring",
    )]
}

/// The checks this module registers.
pub(crate) fn checks() -> Vec<DoctorCheck> {
    vec![
        DoctorCheck {
            page: "01",
            area: "access",
            name: "folders-writable",
            run: Arc::new(|_scope: &Scope| {
                let held = lock(slot()).clone();
                match held {
                    Some(facts) => evaluate(&facts),
                    None => not_installed("Logs folder writing"),
                }
            }),
        },
        DoctorCheck {
            page: "01",
            area: "access",
            name: "administrator",
            run: Arc::new(|_scope: &Scope| {
                let held = lock(slot()).clone();
                match held {
                    Some(facts) => vec![elevated_row(facts.elevated)],
                    None => not_installed(ADMIN_CHECK),
                }
            }),
        },
    ]
}
