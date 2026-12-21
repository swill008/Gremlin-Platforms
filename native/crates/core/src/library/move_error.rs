// SPDX-License-Identifier: GPL-3.0-only

//! Why Move… couldn't take the Device Library into the new folder, in the program's own words.
//! It is written to the log as `<what>: <detail>`; the detail alone is the text the Library
//! window shows.
//!
//! Replaced the Python-style `(class name, text)` pair (`ValueError`, `OSError`) on 2026-12-21
//! (user, question 13 a).

use std::fmt;

/// What went wrong in a Move….
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveError {
    /// The folder is refused: inside the Library's own folder, or it already holds a Library.
    FolderRefused(String),
    /// The copy or the folder setting failed on the disk.
    Disk(String),
}

impl MoveError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            MoveError::FolderRefused(t) | MoveError::Disk(t) => t,
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            MoveError::FolderRefused(_) => "folder refused",
            MoveError::Disk(_) => "disk",
        }
    }
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}
