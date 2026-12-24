// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's folder checks (01 S236): the data folders are inside the data folder and can
//! be written.
//!
//! The folders are this start's lookups ([`DataFolders`]), so a folder chosen in Options that
//! could not be reached is the default one and is named as a fallback. Whether a folder can
//! be written is tried, not guessed: [`folder_writable`] makes a small file with `create_new`
//! and removes it at once (Windows' read-only flag on a folder does not stop writes). The logs
//! folder is left to the access check (`Logs folder writing`), so its fact has one line (S237).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::data_folder::DataFolders;
use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};

use super::access::{folder_writable, Writable, LEFT_FIX};

pub(super) const AREA: &str = "folders";
pub(super) const INSIDE: &str = "Data folder location";
pub(super) const WRITTEN: &str = "Data folder writing";
const SOURCE: &str = "the folder settings (Options \u{203a} Folders) and the folders on disk";
const INSIDE_FIX: &str = "Options \u{203a} Folders: choose a folder inside the data folder, or \
                          reset the setting so the default folder is used.";
const FALLBACK_FIX: &str = "Connect the drive or folder again, or choose another folder in \
                            Options \u{203a} Folders.";
const WRITE_FIX: &str = "Let your Windows account write to the folder (its Security settings), \
                         or choose another folder in Options \u{203a} Folders.";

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

/// `path` in one form for comparing: absolute, letter case ignored (as on Windows), and with
/// links, junctions and short names resolved as far as the path exists (a folder reached
/// through a junction is the folder behind it). The part that does not exist yet is kept as
/// written, after the resolved part.
fn comparable(path: &Path) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut rest = Vec::new();
    let mut head = full.as_path();
    let resolved = loop {
        if let Ok(real) = std::fs::canonicalize(head) {
            break real;
        }
        match (head.parent(), head.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name);
                head = parent;
            }
            _ => {
                rest.clear();
                break full.clone();
            }
        }
    };
    let mut whole = resolved;
    whole.extend(rest.iter().rev());
    PathBuf::from(whole.to_string_lossy().to_lowercase())
}

/// True when `path` is `home` or below it.
pub(super) fn is_inside(home: &Path, path: &Path) -> bool {
    comparable(path).starts_with(comparable(home))
}

/// A problem for each folder outside the data folder, a warning for each chosen folder that
/// could not be reached, else one ok line.
pub(super) fn inside_lines(folders: &DataFolders) -> Vec<CheckResult> {
    let data = PathBuf::from(folders.data_folder());
    let kinds = folders.kinds();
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

/// The folders whose writing this check tries: the data folder and the folders in it, except
/// the logs folder, which the access check tries (S237: one line for that fact).
fn written_kinds(folders: &DataFolders) -> Vec<(&'static str, PathBuf)> {
    let mut all = vec![("data", PathBuf::from(folders.data_folder()))];
    all.extend(
        folders
            .kinds()
            .into_iter()
            .filter(|(kind, _)| *kind != "logs"),
    );
    all
}

/// A problem for each folder that cannot be written (the logs folder is the access check's),
/// a warning for each where the test file could not be removed again, else one ok line.
pub(super) fn written_lines(folders: &DataFolders) -> Vec<CheckResult> {
    let all = written_kinds(folders);
    let mut lines: Vec<CheckResult> = all
        .iter()
        .filter_map(|(kind, path)| match folder_writable(path) {
            Writable::Yes => None,
            Writable::YesButProbeLeft(why) => Some(CheckResult::new(
                AREA,
                WRITTEN,
                Outcome::Warning,
                format!(
                    "The {kind} folder {} can be written, but a test file is left in it: {why}",
                    path.display()
                ),
                LEFT_FIX,
                SOURCE,
            )),
            Writable::No(why) => Some(CheckResult::new(
                AREA,
                WRITTEN,
                Outcome::Problem,
                format!(
                    "The {kind} folder {} can't be written: {why}",
                    path.display()
                ),
                WRITE_FIX,
                SOURCE,
            )),
        })
        .collect();
    if lines.is_empty() {
        lines.push(CheckResult::new(
            AREA,
            WRITTEN,
            Outcome::Ok,
            "The data folder and the folders in it (the logs folder is told by Logs folder writing) can be written.",
            "",
            SOURCE,
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
