// SPDX-License-Identifier: GPL-3.0-only

//! The module store's device folders (`gremlin/modules/store.py`: `ensure_device_dir`,
//! `rename_device_dir`, `sync_dir_name`, `delete`): what writes a device's folder, over the
//! lookup rules of [`crate::modules`] (`find_device_dir`) and the store's one writer
//! ([`ModuleStore`]). What only the app knows (the connected devices, the twin names and
//! aliases) is a [`DeviceContext`] the caller hands in on each call.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::module_file_io::{self, WriteError};
use crate::module_store::ModuleStore;
use crate::modules::{
    find_device_dir, folder_name_for, guid_key, norm_id, read_folders, read_json_quiet,
    stored_guid_key, unique_name, why_name_not_used, DeviceContext, DeviceDir, ID_FILE,
    MODULE_FILE,
};
use crate::os_errors::{os_error_text, plain_file_problem, OsStyle};
use crate::py_repr::value_str;

const NAME_LIMIT: usize = 80;

/// `store._read_json(path).get(key)` as `str(held.get(key) or "")`.
fn held_text(doc: &serde_json::Map<String, Value>, key: &str) -> String {
    match doc.get(key) {
        Some(v) if crate::history_modules::truthy(Some(v)) => value_str(v),
        _ => String::new(),
    }
}

/// `store.dir_id(path)`: the id key a device folder holds: `device.json`'s "id", else (missing
/// or damaged) its `module.json`'s `boundGuidLocal`; "" when neither has one.
pub fn dir_id(path: &Path) -> String {
    let found = held_text(&read_json_quiet(&path.join(ID_FILE)), "id");
    let found = found.trim();
    if !found.is_empty() {
        return found.to_owned();
    }
    stored_guid_key(&held_text(
        &read_json_quiet(&path.join(MODULE_FILE)),
        "boundGuidLocal",
    ))
}

/// `store.device_dir(name, guid)`: the device's folder (it may not exist yet).
pub fn device_dir(folder: &Path, ctx: &DeviceContext, name: &str, guid: &str) -> PathBuf {
    let folders = read_folders(folder);
    match find_device_dir(&folders, ctx, name, guid) {
        DeviceDir::Existing(found) => found.path.clone(),
        DeviceDir::New(made) => folder.join(made),
    }
}

/// `store._key_dir(key)`: an id key as a folder name (":" can't be in one).
pub(crate) fn key_dir(key: &str) -> String {
    let text = key.replace(':', "_");
    let text = text.trim();
    let text = if text.is_empty() { "device" } else { text };
    text.chars().take(NAME_LIMIT).collect()
}

/// `store.edit_temp_dir(name, guid, owner)`: an edit's temporary folder (07 S107):
/// `cache/edit/<id key>` for the Device Mapping Editor, `cache/edit-<owner>/<id key>` for
/// another window. Keyed by id, so a rename can't race it.
pub fn edit_temp_dir(
    folder: &Path,
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
    owner: &str,
) -> PathBuf {
    let key = ctx.id_key(name, &ctx.lookup_guid(name, guid));
    let base = if owner.is_empty() {
        "edit".to_owned()
    } else {
        format!("edit-{owner}")
    };
    folder.join("cache").join(base).join(key_dir(&key))
}

/// `store._edit_dirs(name, guid)`: every window's edit folder of the device.
fn edit_dirs(folder: &Path, ctx: &DeviceContext, name: &str, guid: &str) -> Vec<PathBuf> {
    let key = key_dir(&ctx.id_key(name, &ctx.lookup_guid(name, guid)));
    let cache = folder.join("cache");
    let Ok(entries) = std::fs::read_dir(&cache) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("edit"))
        })
        .map(|p| p.join(&key))
        .filter(|p| p.is_dir())
        .collect();
    found.sort();
    found
}

/// `store.ensure_device_dir(name, guid)`: [`device_dir`], made if missing, with its
/// `device.json` (id and shown name). Every writer calls it before writing into a device's
/// folder.
pub fn ensure_device_dir(
    store: &ModuleStore,
    folder: &Path,
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
) -> Result<PathBuf, WriteError> {
    let filtered = ctx.lookup_guid(name, guid);
    let path = device_dir(folder, ctx, name, guid);
    let key = ctx.id_key(name, &filtered);
    if !path.is_dir() {
        if let Some((other, why)) = why_name_not_used(&read_folders(folder), ctx, name, guid) {
            store.hooks().warn(&format!(
                "{name} gets a new folder although the folder {other} exists: {why}."
            ));
        }
    }
    let existed = path.is_dir();
    let held = read_json_quiet(&path.join(ID_FILE));
    let held_id = held_text(&held, "id").trim().to_owned();
    let mut new_id = held_id.clone();
    if held_id.is_empty() || (held_id.starts_with("name:") && !key.starts_with("name:")) {
        new_id = key;
    }
    let shown = {
        let named = held_text(&held, "name");
        if named.is_empty() {
            ctx.shown_name_of(name, &filtered)
        } else {
            named
        }
    };
    if !path.is_dir() || new_id != held_id || held.is_empty() {
        std::fs::create_dir_all(&path).map_err(|error| WriteError {
            text: os_error_text(
                &error,
                &module_file_io::py_path_text(&path),
                OsStyle::WinError,
            ),
            error,
        })?;
        store.write_id(&path, &new_id, &shown)?;
        if !existed {
            store.hooks().folder_made(name, guid);
        }
    }
    note_controls(store, &path, ctx, name, guid);
    Ok(path)
}

/// The stick's real numbers of buttons, axes and hats go into its folder when it is plugged
/// in (03 S109): written only when they differ from the stored ones. A failure is logged and
/// tried again at the next one.
fn note_controls(store: &ModuleStore, folder: &Path, ctx: &DeviceContext, name: &str, guid: &str) {
    let Some(&counts) = ctx.counts.get(&guid_key(guid)) else {
        return;
    };
    // Only a folder whose own id is this stick's: a lookup that maps a stale id to a twin's
    // folder must not take the twin's numbers.
    let own = ctx.id_key(name, &ctx.lookup_guid(name, guid));
    if own.is_empty() || norm_id(&dir_id(folder)) != norm_id(&own) {
        return;
    }
    let axis_ids = ctx.axis_ids.get(&guid_key(guid)).map(Vec::as_slice);
    // An imported setup whose own stick is here waits for no other one (03 S153).
    let noted = store
        .note_controls(folder, counts, axis_ids)
        .and_then(|()| store.clear_import_mark(folder));
    if noted.is_err() {
        store.hooks().warn(&format!(
            "device.json of {} could not be written",
            module_file_io::py_path_text(folder)
        ));
    }
}

/// `store.rename_device_dir(name, guid, new_shown)`: renames the device's folder after its
/// new shown name (an alias set or cleared). Refused, with nothing changed, while a file in
/// it is open in another program: `(false, reason)`; `(true, "")` when done or the device
/// has no folder yet.
pub fn rename_device_dir(
    store: &ModuleStore,
    folder: &Path,
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
    new_shown: &str,
) -> (bool, String) {
    let base = device_dir(folder, ctx, name, guid);
    if !base.is_dir() {
        return (true, String::new());
    }
    let collapsed = new_shown.split_whitespace().collect::<Vec<_>>().join(" ");
    let shown = if collapsed.is_empty() {
        ctx.shown_name_of(name, guid)
    } else {
        collapsed
    };
    let key = {
        let held = dir_id(&base);
        if held.is_empty() {
            ctx.id_key(name, &ctx.lookup_guid(name, guid))
        } else {
            held
        }
    };
    let folders = read_folders(folder);
    let want = unique_name(&folders, &folder_name_for(&shown), &key, Some(&base));
    let target = base.with_file_name(&want);
    let base_name = base
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if want != base_name {
        if let Err(error) = std::fs::rename(&base, &target) {
            let reason = reason_of(&error);
            return (
                false,
                format!(
                    "The folder {base_name} could not be renamed to {want}: a file in it is \
                     open in another program ({reason})."
                ),
            );
        }
        store
            .hooks()
            .trace("SAVE", "Device names", "rename", &target, "ok");
    }
    let held = read_json_quiet(&target.join(ID_FILE));
    let held_name_ok = held.get("name").and_then(Value::as_str) == Some(shown.as_str());
    let held_id = held_text(&held, "id");
    if !held_name_ok || held_id.is_empty() {
        let id = if held_id.is_empty() { key } else { held_id };
        if store.write_id(&target, &id, &shown).is_err() {
            store.hooks().warn(&format!(
                "device.json of {} could not be written",
                module_file_io::py_path_text(&target)
            ));
        }
    }
    store.hooks().dirs_changed();
    store.hooks().notify_module_files();
    (true, String::new())
}

/// `exc.strerror or str(exc)`: the OS's own text for the error.
fn reason_of(error: &std::io::Error) -> String {
    crate::os_errors::winerror_strerror(error)
}

/// `store.sync_dir_name(name, guid)`: after a device scan or a names change: the device's
/// folder takes its shown name when it differs. A failure is logged and tried again at the
/// next one (no message).
pub fn sync_dir_name(
    store: &ModuleStore,
    folder: &Path,
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
) {
    let base = device_dir(folder, ctx, name, guid);
    if !base.is_dir() {
        return;
    }
    note_controls(store, &base, ctx, name, guid);
    let shown = ctx.shown_name_of(name, &ctx.lookup_guid(name, guid));
    let key = {
        let held = dir_id(&base);
        if held.is_empty() {
            ctx.id_key(name, &ctx.lookup_guid(name, guid))
        } else {
            held
        }
    };
    let folders = read_folders(folder);
    let want = unique_name(&folders, &folder_name_for(&shown), &key, Some(&base));
    if base
        .file_name()
        .is_some_and(|n| n.to_string_lossy() == want)
    {
        return;
    }
    let (ok, reason) = rename_device_dir(store, folder, ctx, name, guid, &shown);
    if !ok {
        store.hooks().warn(&reason);
    }
}

/// `os.unlink` / `os.rmdir`: the Windows call (`DeleteFileW`, `RemoveDirectoryW`) refuses a
/// read-only entry with "Access is denied" (5); the standard library's own delete would take it
/// away.
fn unlink_like_windows(path: &Path, dir: bool) -> std::io::Result<()> {
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.permissions().readonly() {
            return Err(std::io::Error::from_raw_os_error(5));
        }
    }
    if dir {
        std::fs::remove_dir(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Why `py_rmtree` stopped: the plain words the window shows (question 22 a), and Python's
/// full text with the path, which goes to the log.
#[derive(Debug)]
pub(crate) struct RmtreeFailure {
    pub(crate) plain: String,
    pub(crate) full: String,
}

/// `shutil.rmtree(path)` of Python 3.13 on Windows (`_rmtree_unsafe`), and its first error as
/// `str(exc)`: the folder is walked bottom up (`os.walk(topdown=False)`, a symlink counts as a
/// file); in each folder the sub-folders go first (`os.rmdir`), then its files (`os.unlink`),
/// last the folder itself. A name already gone is skipped. The first other failure ends it, so
/// the text names the inner file or folder that failed and what came before it is gone, as
/// Python leaves it. (The standard library's `remove_dir_all` would also take a read-only
/// file away, which `os.unlink` refuses.)
pub(crate) fn py_rmtree(path: &Path) -> Result<(), RmtreeFailure> {
    let text = |p: &Path, e: &std::io::Error| RmtreeFailure {
        plain: plain_file_problem("A file in the device's folder couldn't be deleted", e, p),
        full: os_error_text(e, &module_file_io::py_path_text(p), OsStyle::WinError),
    };
    let meta = std::fs::symlink_metadata(path).map_err(|e| text(path, &e))?;
    if meta.file_type().is_symlink() {
        let said = "Cannot call rmtree on a symbolic link".to_owned();
        return Err(RmtreeFailure {
            plain: said.clone(),
            full: said,
        });
    }
    fn walk(
        dir: &Path,
        text: &dyn Fn(&Path, &std::io::Error) -> RmtreeFailure,
    ) -> Result<(), RmtreeFailure> {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            // `os.walk`'s onerror ignores a folder that is gone; the final rmdir then skips it.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(text(dir, &e)),
        };
        let (mut dirs, mut files) = (Vec::new(), Vec::new());
        for entry in entries.flatten() {
            let path = dir.join(entry.file_name());
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => dirs.push(path),
                _ => files.push(path),
            }
        }
        for sub in &dirs {
            walk(sub, text)?;
        }
        for sub in &dirs {
            match unlink_like_windows(sub, true) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(text(sub, &e)),
                _ => {}
            }
        }
        for file in &files {
            match unlink_like_windows(file, false) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(text(file, &e)),
                _ => {}
            }
        }
        Ok(())
    }
    walk(path, &text)?;
    match unlink_like_windows(path, true) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(text(path, &e)),
        _ => Ok(()),
    }
}

/// `store.delete(name, guid, pictures=, who=)`: deletes the device's module file (Delete File
/// keeps the rest of its folder, 03 Q14). `pictures`: the whole folder goes (Delete Device,
/// Remove from Library), `module.json` first so History keeps it, and its edit folders. The
/// reason it failed, or "".
pub fn delete(
    store: &ModuleStore,
    folder: &Path,
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
    pictures: bool,
    who: &str,
) -> String {
    let base = device_dir(folder, ctx, name, guid);
    let path = base.join(MODULE_FILE);
    if path.is_file() {
        if let Err(error) = store.delete_path(&path, who) {
            log::info!(
                target: "system",
                "The module file couldn't be deleted. {}",
                os_error_text(
                    &error,
                    &module_file_io::py_path_text(&path),
                    OsStyle::WinError
                )
            );
            return plain_file_problem("The module file couldn't be deleted", &error, &path);
        }
    }
    if !pictures {
        return String::new();
    }
    let result = (|| -> Result<(), RmtreeFailure> {
        for temp in edit_dirs(folder, ctx, name, guid) {
            py_rmtree(&temp)?;
        }
        if base.is_dir() {
            py_rmtree(&base)?;
            store.hooks().trace("SAVE", who, "delete", &base, "removed");
        }
        Ok(())
    })();
    store.hooks().dirs_changed();
    store.hooks().notify_module_files();
    match result {
        Ok(()) => String::new(),
        Err(failure) => {
            log::info!(target: "system", "The device's folder couldn't be deleted: {}", failure.full);
            failure.plain
        }
    }
}

#[cfg(test)]
mod tests;
