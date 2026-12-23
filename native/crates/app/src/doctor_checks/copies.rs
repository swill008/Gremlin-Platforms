// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's check of other running copies (01 S236): which other copies of the program
//! run, and whether one of them uses this data folder.
//!
//! A copy that uses a data folder holds its lock file (`gremlin.lock`, the second-copy
//! check, 01 S17-S20), so another copy that holds this data folder's lock shares it: this copy
//! was started anyway. Another copy's own data folder cannot be read from here (it is in that
//! process's settings and environment), so it is named only as "another data folder".

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::data_folder::DataFolders;
use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_os_win::instance_win;

pub(super) const AREA: &str = "copies";
pub(super) const CHECK: &str = "Other running copies";
const SOURCE: &str = "the process list and the data folder's lock file";
pub(super) const SHARED_FIX: &str = "Close one of the two copies: two copies on one data folder \
                                     can overwrite each other's settings and profiles.";
pub(super) const OTHER_FIX: &str = "Close it unless two copies are meant to run (a test copy, \
                                    for one): both read the same devices.";

/// The running copies as Windows lists them.
pub(super) trait CopySource: Send + Sync {
    /// The process ids of the other copies (this process and the one that started it are
    /// left out).
    fn others(&self) -> Vec<u32>;
    /// The process that holds this data folder's lock file.
    fn lock_owner(&self) -> Option<u32>;
}

/// The real list: every `gremlin_platforms.exe` process, and the lock file's owner.
struct WindowsCopies {
    lock: PathBuf,
}

impl CopySource for WindowsCopies {
    fn others(&self) -> Vec<u32> {
        let own = instance_win::this_process_tree();
        instance_win::gremlin_process_ids()
            .into_iter()
            .filter(|pid| *pid > 0 && !own.contains(pid))
            .collect()
    }

    fn lock_owner(&self) -> Option<u32> {
        instance_win::lock_owner_pid(&self.lock)
    }
}

pub(super) fn checks(folders: &DataFolders) -> Vec<DoctorCheck> {
    let data = folders.data_folder();
    let lock = PathBuf::from(&data).join(crate::shell::instance::LOCK_FILE);
    checks_with(Arc::new(WindowsCopies { lock }), data)
}

/// [`checks`] with the process list handed in.
pub(super) fn checks_with(source: Arc<dyn CopySource>, data: String) -> Vec<DoctorCheck> {
    vec![DoctorCheck {
        page: "01",
        area: AREA,
        name: CHECK,
        run: Arc::new(move |_: &Scope| lines(&*source, &data)),
    }]
}

pub(super) fn lines(source: &dyn CopySource, data: &str) -> Vec<CheckResult> {
    let others = source.others();
    if others.is_empty() {
        return vec![CheckResult::new(
            AREA,
            CHECK,
            Outcome::Ok,
            "No other copy of the program is running.",
            "",
            SOURCE,
        )];
    }
    let owner = source.lock_owner();
    others
        .into_iter()
        .map(|pid| {
            if owner == Some(pid) {
                CheckResult::new(
                    AREA,
                    CHECK,
                    Outcome::Problem,
                    format!(
                        "Another copy (process {pid}) is running on this data folder ({data}); \
                         this copy was started without the folder's lock."
                    ),
                    SHARED_FIX,
                    SOURCE,
                )
            } else {
                CheckResult::new(
                    AREA,
                    CHECK,
                    Outcome::Warning,
                    format!("Another copy (process {pid}) is running, with another data folder."),
                    OTHER_FIX,
                    SOURCE,
                )
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
