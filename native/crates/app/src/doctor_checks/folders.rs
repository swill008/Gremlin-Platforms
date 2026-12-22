// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's folder checks (01 S236): the data folders are inside the data folder and can
//! be written.
//!
//! The folders are this start's lookups ([`DataFolders`]), so a folder chosen in Options that
//! could not be reached is the default one and is named as a fallback. Whether a folder can
//! be written is tried, not guessed: a small file is made with `create_new` and removed at
//! once (Windows' read-only flag on a folder does not stop writes).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use gremlin_core::data_folder::DataFolders;
use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};

pub(super) const AREA: &str = "folders";
pub(super) const INSIDE: &str = "Data folders inside the data folder";
pub(super) const WRITTEN: &str = "Data folders can be written";
const SOURCE: &str = "the folder settings (Options \u{203a} Folders) and the folders on disk";
const INSIDE_FIX: &str = "Options \u{203a} Folders: choose a folder inside the data folder, or \
                          reset the setting so the default folder is used.";
const FALLBACK_FIX: &str = "Connect the drive or folder again, or choose another folder in \
                            Options \u{203a} Folders.";
const WRITE_FIX: &str = "Let your Windows account write to the folder (its Security settings), \
                         or choose another folder in Options \u{203a} Folders.";

/// The start of the write check's file name; the process id and a count follow.
pub(super) const PROBE_PREFIX: &str = ".gremlin-doctor-write-check-";

pub(super) fn checks(folders: &Arc<DataFolders>) -> Vec<DoctorCheck> {
    let inside = Arc::clone(folders);
    let written = Arc::clone(folders);
    vec![
        DoctorCheck {
            page: "01",
            area: AREA,
            name: INSIDE,
            run: Arc::new(move |_: &Scope| inside_lines(&inside)),
        },
        DoctorCheck {
            page: "01",
            area: AREA,
            name: WRITTEN,
            run: Arc::new(move |_: &Scope| written_lines(&written)),
        },
    ]
}

/// Each kind of folder, as Options names it, and where this start keeps it.
fn kinds(folders: &DataFolders) -> Vec<(&'static str, PathBuf)> {
    vec![
        ("profiles", folders.profiles_dir()),
        ("modules", folders.modules_dir()),
        ("scripts", folders.scripts_dir()),
        ("export", folders.export_dir()),
        ("logs", folders.logs_dir()),
        ("history", folders.history_dir()),
        ("plugins", folders.plugins_dir()),
        ("device library", folders.library_dir()),
    ]
}

/// `path` in one form for comparing: absolute, letter case ignored (as on Windows).
fn comparable(path: &Path) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    PathBuf::from(full.to_string_lossy().to_lowercase())
}

/// True when `path` is `home` or below it.
pub(super) fn is_inside(home: &Path, path: &Path) -> bool {
    comparable(path).starts_with(comparable(home))
}

/// A problem for each folder outside the data folder, a warning for each chosen folder that
/// could not be reached, else one ok line.
pub(super) fn inside_lines(folders: &DataFolders) -> Vec<CheckResult> {
    let data = PathBuf::from(folders.data_folder());
    let kinds = kinds(folders);
    let mut lines: Vec<CheckResult> = kinds
        .iter()
        .filter(|(_, path)| !is_inside(&data, path))
        .map(|(kind, path)| {
            CheckResult::new(
                AREA,
                INSIDE,
                Outcome::Problem,
                format!(
                    "The {kind} folder {} is outside the data folder {}.",
                    path.display(),
                    data.display()
                ),
                INSIDE_FIX,
                SOURCE,
            )
        })
        .collect();
    // After the lookups above, which note the chosen folders they could not use.
    for (chosen, used) in folders.fallbacks() {
        lines.push(CheckResult::new(
            AREA,
            INSIDE,
            Outcome::Warning,
            format!("The folder {chosen} could not be made or reached; {used} is used instead."),
            FALLBACK_FIX,
            SOURCE,
        ));
    }
    if lines.is_empty() {
        lines.push(CheckResult::new(
            AREA,
            INSIDE,
            Outcome::Ok,
            format!("Every data folder is inside {}.", data.display()),
            "",
            SOURCE,
        ));
    }
    lines
}

/// A problem for each folder that cannot be written, else one ok line.
pub(super) fn written_lines(folders: &DataFolders) -> Vec<CheckResult> {
    let data = PathBuf::from(folders.data_folder());
    let mut all = vec![("data", data)];
    all.extend(kinds(folders));
    let mut lines: Vec<CheckResult> = all
        .iter()
        .filter_map(|(kind, path)| {
            can_write(path).err().map(|why| {
                CheckResult::new(
                    AREA,
                    WRITTEN,
                    Outcome::Problem,
                    format!(
                        "The {kind} folder {} can't be written: {why}",
                        path.display()
                    ),
                    WRITE_FIX,
                    SOURCE,
                )
            })
        })
        .collect();
    if lines.is_empty() {
        lines.push(CheckResult::new(
            AREA,
            WRITTEN,
            Outcome::Ok,
            "The data folder and the folders in it can be written.",
            "",
            SOURCE,
        ));
    }
    lines
}

/// Makes a new small file in `dir` and removes it again; the error when either fails.
pub(super) fn can_write(dir: &Path) -> Result<(), String> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!("{PROBE_PREFIX}{}-{n}.tmp", std::process::id()));
    let made = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .map_err(|e| e.to_string())?;
    drop(made);
    std::fs::remove_file(&probe).map_err(|e| format!("the check's file could not be removed: {e}"))
}

#[cfg(test)]
mod tests;
