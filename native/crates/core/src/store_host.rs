// SPDX-License-Identifier: GPL-3.0-only

//! J1 group E: the module files' owner in the app (`ModuleStoreOwner`): `core::module_store::
//! ModuleStore` (the one write path: atomic write, History, `device.json` follows the module
//! file) over what only the app knows ([`StoreEnv`]). One writer per file: everything that
//! writes a module file goes through [`StoreHost::update_path`] or the store's `write`.
//!
//! Sends [`Topic::ModuleFilesChanged`], the only owner that may, once per burst on the main
//! thread: [`StoreEnv::notify_module_files`] is where the app's burst timer sits (Python's
//! `BurstNotice`), so a save and a delete in one burst say it once.
//!
//! History is a trait ([`ModuleHistoryPort`]) that `core::history` implements through
//! `FolderModuleHistory` (the Rust History writer, J1-F2); the Python module store is a
//! facade over this owner (`ui/src/facade/module_store.rs`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::clock::Clock;
use crate::error::GremlinError;
use crate::module_file_io::{refused_report, ModuleFileDamaged};
use crate::module_folders;
use crate::module_store::{HeldParts, ModuleHistoryPort, ModuleStore, ModuleStoreHooks};
use crate::modules::DeviceContext;
use crate::owners::{Doc, FileOwner, ModuleStoreOwner};
use crate::pyjson;
use serde_json::Value as Json;

/// What the app does around a write.
pub trait StoreEnv: Send + Sync {
    /// `registry.trace(action, window, function, path, result)`.
    fn trace(&self, _action: &str, _who: &str, _function: &str, _path: &Path, _result: &str) {}
    /// `module_file.report_refused`: the refused-save message in the error dialog.
    fn report_refused(&self, _title: &str, _text: &str) {}
    /// `_held_parts_of(path)`.
    fn held_parts_of(&self, _path: &Path) -> HeldParts {
        HeldParts::default()
    }
    /// `_drop_replaced(held, parts_of_text(text))`.
    fn drop_replaced(&self, _held: &HeldParts, _text: Option<&str>) {}
    /// `output.refresh()`: Run's output claims take effect at once. An `Err` is logged and
    /// never stops a save.
    fn refresh_output(&self) -> Result<(), String> {
        Ok(())
    }
    /// `_saved()`: a module file changed: the claims refresh (a failure is logged as an
    /// error, never stops a save), then the burst notice. The hybrid's Python environment
    /// replaces it with Python's own `_saved`, the seam its tests patch.
    fn saved(&self) {
        if self.refresh_output().is_err() {
            self.error("Output claims could not be re-read after a save");
        }
        self.notify_module_files();
    }
    /// `syslog.exception` (an error line; no Python traceback, user 2026-12-12).
    fn error(&self, _message: &str) {}
    /// `notify_module_files()`: sends `ModuleFilesChanged` once for a burst, on the main
    /// thread.
    fn notify_module_files(&self);
    /// What the folder lookup knows of the connected devices, their twin names and aliases
    /// (`registry.connected_names`, `device_initialization`, `device_aliases`), read on each
    /// lookup.
    fn devices(&self) -> DeviceContext;
    /// `_dirs_changed()`.
    fn dirs_changed(&self) {}
    /// `syslog.warning`.
    fn warn(&self, _message: &str) {}
}

struct HostHooks {
    env: Arc<dyn StoreEnv>,
}

impl ModuleStoreHooks for HostHooks {
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.env.trace(action, who, function, path, result);
    }

    fn report_refused(&self, error: &ModuleFileDamaged) {
        let (title, text) = refused_report(error);
        self.env.report_refused(&title, &text);
    }

    fn held_parts_of(&self, path: &Path) -> HeldParts {
        self.env.held_parts_of(path)
    }

    fn drop_replaced(&self, held: &HeldParts, text: Option<&str>) {
        self.env.drop_replaced(held, text);
    }

    /// `_saved()`.
    fn saved(&self) {
        self.env.saved();
    }

    fn dirs_changed(&self) {
        self.env.dirs_changed();
    }

    fn notify_module_files(&self) {
        self.env.notify_module_files();
    }

    fn warn(&self, message: &str) {
        self.env.warn(message);
    }
}

/// The module files' owner.
pub struct StoreHost {
    store: ModuleStore,
    env: Arc<dyn StoreEnv>,
    folder: PathBuf,
}

impl StoreHost {
    /// `folder` is the modules folder (`store.folder()`), named for `owned_paths`.
    pub fn new(
        folder: PathBuf,
        history: Arc<dyn ModuleHistoryPort>,
        clock: Arc<dyn Clock>,
        env: Arc<dyn StoreEnv>,
    ) -> Self {
        let hooks = Arc::new(HostHooks {
            env: Arc::clone(&env),
        });
        Self {
            store: ModuleStore::with_history(history, clock, hooks),
            env,
            folder,
        }
    }
}

impl StoreHost {
    /// `store.rename_device_dir(name, guid, new_shown)`: `(false, reason)` when refused.
    pub fn rename_device_dir(&self, name: &str, guid: &str, new_shown: &str) -> (bool, String) {
        module_folders::rename_device_dir(
            &self.store,
            &self.folder,
            &self.env.devices(),
            name,
            guid,
            new_shown,
        )
    }

    /// `store.sync_dir_name(name, guid)`: the device's folder takes its shown name.
    pub fn sync_dir_name(&self, name: &str, guid: &str) {
        module_folders::sync_dir_name(&self.store, &self.folder, &self.env.devices(), name, guid);
    }

    /// `store.write_file(path, data)`: any file, atomically; History keeps a module file.
    pub fn write_file(
        &self,
        path: &Path,
        data: &[u8],
    ) -> Result<(), crate::module_file_io::WriteError> {
        self.store.write_file(path, data)
    }

    /// The writer the folder functions and the facade use.
    pub fn store(&self) -> &ModuleStore {
        &self.store
    }
}

impl FileOwner for StoreHost {
    fn owner_name(&self) -> &'static str {
        "module_store"
    }

    fn owned_paths(&self) -> Vec<PathBuf> {
        vec![self.folder.clone()]
    }

    /// Every write is made when it is asked for: nothing is pending.
    fn flush(&self) {}
}

/// `registry.read_doc(path) or {}`: the module file's object; a damaged file (bad JSON, not
/// UTF-8) is named in the log and gives `{}`; so does one that can't be read or isn't an
/// object.
pub fn read_doc(path: &Path, env: &dyn StoreEnv) -> Doc {
    let Ok(bytes) = std::fs::read(path) else {
        return Doc::new();
    };
    let parsed = String::from_utf8(bytes.clone())
        .map_err(|_| pyjson::utf8_error_text(&bytes).unwrap_or_default())
        .and_then(|text| pyjson::parse(&text));
    match parsed {
        Ok(Json::Object(doc)) => doc,
        Ok(_) => Doc::new(),
        Err(error) => {
            env.warn(&format!("Skipped damaged file {}: {error}", path.display()));
            Doc::new()
        }
    }
}

impl ModuleStoreOwner for StoreHost {
    fn read_path(&self, path: &Path) -> Doc {
        read_doc(path, self.env.as_ref())
    }

    /// The error of a failed write carries Python's `str(OSError)` as its context.
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        who: &str,
        report: bool,
    ) -> crate::error::Result<bool> {
        self.store
            .update_path(path, |doc| change(doc), who, report)
            .map_err(|e| GremlinError::Io {
                context: e.text,
                source: e.error,
            })
    }

    fn delete_path(&self, path: &Path, who: &str) -> crate::error::Result<()> {
        self.store
            .delete_path(path, who)
            .map_err(|error| GremlinError::Io {
                context: crate::library::os_error_text(
                    &error,
                    &crate::module_file_io::py_path_text(path),
                    crate::library::OsStyle::WinError,
                ),
                source: error,
            })
    }

    fn delete(&self, name: &str, guid: &str, pictures: bool, who: &str) -> String {
        module_folders::delete(
            &self.store,
            &self.folder,
            &self.env.devices(),
            name,
            guid,
            pictures,
            who,
        )
    }

    fn sync_dir_name(&self, name: &str, guid: &str) {
        StoreHost::sync_dir_name(self, name, guid);
    }

    fn ensure_device_dir(&self, name: &str, guid: &str) -> crate::error::Result<PathBuf> {
        module_folders::ensure_device_dir(
            &self.store,
            &self.folder,
            &self.env.devices(),
            name,
            guid,
        )
        .map_err(|e| GremlinError::Io {
            context: e.text,
            source: e.error,
        })
    }
}

#[cfg(test)]
mod tests;
