// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, access (01 S237): whether the log folder can be written (the folders check tests
//! the data folders), and whether the program runs as administrator. The folder check makes one empty file in the folder and
//! removes it again, the way the program's own safe write makes a temporary file first. The
//! one writer of that file is [`folder_writable`]; the folders check calls it too. The
//! folders and the administrator answer are handed in once at start ([`install`]); the folders
//! are fixed for the session (`DataFolders::freeze_start_folders`).
//!
//! [`row`] is also what the other checks use.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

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

/// The start of the write check's file name; the process id, a count and `.tmp` follow.
pub(super) const PROBE_PREFIX: &str = ".gremlin-doctor-write-check-";

/// The fix for a test file the check could not remove.
pub(super) const LEFT_FIX: &str = "Delete the file whose name starts with \
    .gremlin-doctor-write-check- from the folder; the folder itself can be written.";

/// A probe older than this was left by a run that ended in between (a crash); a younger one
/// may be another copy's, in use now.
const STALE_PROBE: Duration = Duration::from_secs(60);

/// What trying to write in a folder found.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Writable {
    /// A file was made and removed.
    Yes,
    /// A file was made, so the folder can be written, but removing it failed (why); the file
    /// is left in the folder.
    YesButProbeLeft(String),
    /// A file could not be made (why).
    No(String),
}

/// What making the test file and removing it found, from the two results.
pub(super) fn classify(made: Result<(), String>, removed: Result<(), String>) -> Writable {
    match (made, removed) {
        (Err(why), _) => Writable::No(why),
        (Ok(()), Err(why)) => Writable::YesButProbeLeft(why),
        (Ok(()), Ok(())) => Writable::Yes,
    }
}

/// Removes the test files an earlier run left in `dir` (not this process's, and not a young
/// one); a failure to remove one is ignored, the next check tries again.
fn sweep_old_probes(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mine = std::process::id().to_string();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix(PROBE_PREFIX) else {
            continue;
        };
        if rest.split('-').next() == Some(mine.as_str()) {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age >= STALE_PROBE);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Tries to make an empty file in `dir` and remove it again (after sweeping the ones an
/// earlier run left): the one writer of the doctor's test file.
pub(super) fn folder_writable(dir: &Path) -> Writable {
    if !dir.is_dir() {
        return Writable::No("the folder does not exist".to_owned());
    }
    sweep_old_probes(dir);
    let probe = dir.join(format!(
        "{PROBE_PREFIX}{}-{}.tmp",
        std::process::id(),
        PROBES.fetch_add(1, Ordering::Relaxed)
    ));
    let made = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .map(drop)
        .map_err(|e| e.to_string());
    if made.is_err() {
        return classify(made, Ok(()));
    }
    let removed = std::fs::remove_file(&probe)
        .map_err(|e| format!("the test file could not be removed: {e}"));
    classify(made, removed)
}

/// What the administrator line looks at (named by its subject, never by a state: the line
/// is ok for a normal user and for an administrator alike; it is a Warning only when the
/// answer could not be read).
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
    row_for(label, dir, folder_writable(dir))
}

/// The line for what trying to write in the `label` folder found.
fn row_for(label: &str, dir: &Path, found: Writable) -> CheckResult {
    let check = format!("{} folder writing", capitalised(label));
    match found {
        Writable::Yes => row(
            "access",
            &check,
            Outcome::Ok,
            dir.display().to_string(),
            "",
            "a test file made and removed in the folder",
        ),
        Writable::YesButProbeLeft(why) => row(
            "access",
            &check,
            Outcome::Warning,
            format!("{}: a test file is left in the folder ({why}).", dir.display()),
            LEFT_FIX,
            "a test file made and removed in the folder",
        ),
        Writable::No(why) => row(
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
    let (outcome, detail, fix) = match elevated {
        Some(true) => (
            Outcome::Ok,
            "The program runs as administrator. Files it makes may belong to the administrator account.",
            "",
        ),
        Some(false) => (Outcome::Ok, "The program runs as a normal user.", ""),
        None => (
            Outcome::Warning,
            "Whether the program runs as administrator could not be read.",
            "Restart the program; if it stays, report it.",
        ),
    };
    row(
        "access",
        ADMIN_CHECK,
        outcome,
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
            name: "Logs folder writing",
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
            name: ADMIN_CHECK,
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
