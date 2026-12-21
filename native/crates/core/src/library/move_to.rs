// SPDX-License-Identifier: GPL-3.0-only

//! Move… (10 S36; `device_library._move_to`, `_sync`, `_undo_copy`, `_remove_own`): the Library
//! goes into a new folder. The packs are copied without holding the Library's lock, on a program
//! thread through `library_profiles::background` (the window keeps repainting), so a change on
//! another thread never waits for the whole copy; then, under the lock, only what changed
//! meanwhile is copied (on this thread) and the folder switched. Refused into a folder inside the Library's
//! folder, and into one that holds another Library.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::move_error::MoveError;
use super::{own_dirs, Library, LibraryRoot, LIST_NAME};
use crate::error::{GremlinError, Result as CoreResult};
use crate::library_profiles::background;
use crate::os_errors::{os_error_text, OsStyle};
use crate::sync::lock;
use crate::threads;

/// `util.path_key`: two spellings of one folder give one key.
fn key_of(path: &Path) -> String {
    crate::activity_log::shown_path(path)
}

/// `util.is_inside(path, folder)`: `path` is `folder` or something in it.
fn is_inside(path: &Path, folder: &Path) -> bool {
    let key = key_of(path);
    let base = key_of(folder);
    if key == base {
        return true;
    }
    let prefix = if base.ends_with('\\') {
        base
    } else {
        format!("{base}\\")
    };
    key.starts_with(&prefix)
}

/// Every file and folder below `base`.
fn below(base: &Path) -> HashSet<PathBuf> {
    fn walk(dir: &Path, out: &mut HashSet<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            out.insert(path.clone());
            if path.is_dir() {
                walk(&path, out);
            }
        }
    }
    let mut out = HashSet::new();
    walk(base, &mut out);
    out
}

/// `shutil.copy2`: the file with its modified time.
fn copy_with_time(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to)?;
    let modified = fs::metadata(from)?.modified()?;
    fs::File::options()
        .write(true)
        .open(to)?
        .set_modified(modified)
}

/// `_sync(source, target)`: copies what `target` lacks or holds differently (size or time).
fn sync(source: &Path, target: &Path) -> io::Result<()> {
    if !source.is_dir() {
        return Ok(());
    }
    let mut items: Vec<PathBuf> = below(source).into_iter().collect();
    items.sort();
    for item in items {
        let Ok(rel) = item.strip_prefix(source) else {
            continue;
        };
        let dest = target.join(rel);
        if item.is_dir() {
            fs::create_dir_all(&dest)?;
            continue;
        }
        if let (Ok(mine), Ok(theirs)) = (fs::metadata(&item), fs::metadata(&dest)) {
            if mine.len() == theirs.len() && mine.modified().ok() == theirs.modified().ok() {
                continue;
            }
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        copy_with_time(&item, &dest)?;
    }
    Ok(())
}

/// `_undo_copy`: removes what a failed Move… copied into `target` (only that).
fn undo_copy(target: &Path, before: &HashSet<PathBuf>, made: bool) {
    if !target.is_dir() {
        return;
    }
    let mut added: Vec<PathBuf> = below(target)
        .into_iter()
        .filter(|path| !before.contains(path))
        .collect();
    added.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for path in added {
        let _ = if path.is_dir() {
            fs::remove_dir(&path)
        } else {
            fs::remove_file(&path)
        };
    }
    if made {
        let _ = fs::remove_dir(target);
    }
}

/// `_own_files(source)`: library.json and the files in the Library's own device folders.
fn own_files(base: &Path) -> Vec<PathBuf> {
    if !base.is_dir() {
        return Vec::new();
    }
    let doc = fs::read(base.join(LIST_NAME))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    let mine = own_dirs(&doc);
    let mut out = Vec::new();
    if base.join(LIST_NAME).is_file() {
        out.push(base.join(LIST_NAME));
    }
    let Ok(children) = fs::read_dir(base) else {
        return out;
    };
    for child in children.filter_map(Result::ok) {
        let path = child.path();
        let name = child.file_name().to_string_lossy().to_lowercase();
        if path.is_dir() && mine.contains(&name) {
            let mut files: Vec<PathBuf> =
                below(&path).into_iter().filter(|p| p.is_file()).collect();
            files.sort();
            out.extend(files);
        }
    }
    out
}

/// `_remove_own(source)`: after Move…, the Library's own files leave the old folder, and the
/// folder too when nothing else is in it (S36). Anything else stays.
fn remove_own(source: &Path) {
    let files = own_files(source);
    for path in &files {
        let _ = fs::remove_file(path);
    }
    let mut dirs: Vec<PathBuf> = files
        .iter()
        .filter_map(|p| p.parent().map(Path::to_path_buf))
        .filter(|p| p != source)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    dirs.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for dir in dirs {
        let _ = fs::remove_dir(dir);
    }
    let _ = fs::remove_dir(source);
}

/// Python's step name (`_bg("remove old Device Library", ...)`).
const REMOVE_STEP: &str = "remove old Device Library";

/// Starts `remove_own(source)` as a named program thread (`threads::start`); the caller never
/// waits for it.
fn start_removal(source: PathBuf) -> CoreResult<()> {
    threads::start(REMOVE_STEP, move || remove_own(&source), None).map(|_| ())
}

/// The log line when the removal step could not be started.
fn removal_failure_text(error: &GremlinError) -> String {
    format!("Device Library: {REMOVE_STEP} failed ({error})")
}

/// After the switch: the old folder's own files go on a background step (Python `_bg`), so the
/// call returns without waiting for them. A failure is logged, never raised (the move is done).
fn after_switch(source: &Path, target: &Path, start: &dyn Fn(PathBuf) -> CoreResult<()>) {
    if source.is_dir() && source != target {
        if let Err(error) = start(source.to_path_buf()) {
            log::error!("{}", removal_failure_text(&error));
        }
    }
}

impl Library {
    /// `_move_to(target)`: Move… (S36). `root` is the folder the Library's files are read
    /// from; `remember` keeps the new folder in the program's settings (`device-library-folder`)
    /// and answers the reason when it can't. The folder is switched only when both went.
    pub fn move_to(
        &self,
        root: &LibraryRoot,
        target: &Path,
        remember: &dyn Fn(&Path) -> Result<(), String>,
    ) -> Result<(), MoveError> {
        let source = root.get();
        if is_inside(target, &source) {
            return Err(MoveError::FolderRefused(format!(
                "{} is inside the Device Library's folder: choose another folder.",
                target.display()
            )));
        }
        if target.join(LIST_NAME).exists() {
            return Err(MoveError::FolderRefused(format!(
                "{} already holds a Device Library.",
                target.display()
            )));
        }
        let made = !target.exists();
        let mut before = HashSet::new();
        let os = |e: io::Error| -> MoveError {
            // Plain words on screen, Windows' full text in the log (question 22 a).
            log::info!(
                target: "system",
                "The Device Library couldn't be moved to {}: {}",
                target.display(),
                os_error_text(&e, &target.display().to_string(), OsStyle::WinError)
            );
            MoveError::Disk(format!(
                "The Device Library couldn't be moved to {}: {}.",
                target.display(),
                crate::os_errors::plain_reason(&e)
            ))
        };
        let copied = (|| -> Result<(), MoveError> {
            fs::create_dir_all(target).map_err(os)?;
            before = below(target);
            // `_bg("copy Device Library", _sync, source, target)`: the whole copy on a program
            // thread while the window keeps going (10 section 6), without the Library's lock.
            let (from, to) = (source.clone(), target.to_path_buf());
            background("copy Device Library", move || sync(&from, &to))
                .map_err(MoveError::Disk)?
                .map_err(os)?;
            // Under the lock only what changed meanwhile, here: the event loop never turns
            // while the lock is held (LIB-BG-PACKS; a repaint that reads the list takes it).
            let _guard = lock(&self.lock);
            sync(&source, target).map_err(os)?;
            remember(target).map_err(MoveError::Disk)?;
            root.set(target);
            Ok(())
        })();
        if let Err(raised) = copied {
            // What this copied goes again, so a later Move… isn't refused.
            undo_copy(target, &before, made);
            return Err(raised);
        }
        after_switch(&source, target, &start_removal);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
