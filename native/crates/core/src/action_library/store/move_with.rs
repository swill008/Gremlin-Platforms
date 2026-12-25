// SPDX-License-Identifier: GPL-3.0-only

//! Move... (10 S36, S84; contract A 3.7): the Action Library folder follows the Device Library's
//! folder. `move_folder` (LIBHOST) calls [`ActionLibrary::follow_move`] before it keeps the
//! Device Library's folder setting, then [`ActionLibrary::undo_move`] when that fails or
//! [`ActionLibrary::finish_move`] when the whole move is kept.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::library::MoveError;
use crate::os_errors::plain_reason;

use super::{flow_files, folder_names, ActionLibrary, FolderMove};

impl ActionLibrary {
    /// Move... step 1 (contract A 3.7): under the store's lock, copies every `*.gflow` of the old
    /// folder (readable or not: S176 keeps them) into `new_folder`, a file name already there
    /// getting " (2)"; switches the store's folder; answers what was copied. The same folder:
    /// nothing copied, nothing switched. A copy failure removes what it copied and answers the
    /// Device Library's words.
    pub fn follow_move(&self, new_folder: &Path) -> Result<FolderMove, MoveError> {
        let mut state = self.lock();
        let old = state.folder.clone();
        let mut moved = FolderMove {
            old: old.clone(),
            new: new_folder.to_path_buf(),
            copied: Vec::new(),
            sources: Vec::new(),
        };
        if old == new_folder {
            return Ok(moved);
        }
        let failed = |e: &std::io::Error| {
            MoveError::Disk(format!(
                "The Device Library couldn't be moved to {}: {}.",
                new_folder.display(),
                plain_reason(e)
            ))
        };
        let mut files: Vec<String> = flow_files(&old);
        files.sort();
        if !files.is_empty() {
            fs::create_dir_all(new_folder).map_err(|e| failed(&e))?;
        }
        let mut there = folder_names(new_folder);
        for file in files {
            let target = free_file_name_keeping(&file, &there);
            let from = old.join(&file);
            let to = new_folder.join(&target);
            if let Err(e) = fs::copy(&from, &to) {
                for copy in &moved.copied {
                    let _ = fs::remove_file(copy);
                }
                return Err(failed(&e));
            }
            there.insert(target.to_lowercase());
            moved.copied.push(to);
            moved.sources.push(from);
        }
        state.folder = new_folder.to_path_buf();
        let changed = self.rescan(state);
        if changed {
            // LOCK-OK: rescan takes the guard by value and drops it before it returns (store.rs rescan), so no lock is held here
            (self.changed)();
        }
        Ok(moved)
    }

    /// Move... step 2 failed (the setting couldn't be kept): the store's folder is the old one
    /// again and the copies go.
    pub fn undo_move(&self, moved: FolderMove) {
        let mut state = self.lock();
        for copy in &moved.copied {
            let _ = fs::remove_file(copy);
        }
        state.folder = moved.old;
        if self.rescan(state) {
            // LOCK-OK: rescan takes the guard by value and drops it before it returns (store.rs rescan), so no lock is held here
            (self.changed)();
        }
    }

    /// Move... step 3 (the move is kept): the old copies are removed, and the old folder too when
    /// it is left empty. Other files in it stay.
    pub fn finish_move(&self, moved: FolderMove) {
        let _state = self.lock();
        for source in &moved.sources {
            let _ = fs::remove_file(source);
        }
        if moved.old != moved.new {
            let _ = fs::remove_dir(&moved.old);
        }
    }
}

/// `file` itself when `there` (lower-cased names) doesn't hold it, else "<stem> (2).gflow",
/// "(3)", ... (contract A 3.7 detail i: nothing is replaced).
fn free_file_name_keeping(file: &str, there: &HashSet<String>) -> String {
    if !there.contains(&file.to_lowercase()) {
        return file.to_owned();
    }
    let path = Path::new(file);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    (2..)
        .map(|n| format!("{stem} ({n}).{ext}"))
        .find(|candidate| !there.contains(&candidate.to_lowercase()))
        .unwrap_or_else(|| file.to_owned())
}
