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
//! `FolderModuleHistory`; the Python facade of the module store waits for it (J1-F2).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::error::GremlinError;
use gremlin_core::module_file_io::{refused_report, ModuleFileDamaged};
use gremlin_core::module_store::{HeldParts, ModuleHistoryPort, ModuleStore, ModuleStoreHooks};
use gremlin_core::owners::{Doc, FileOwner, ModuleStoreOwner};
use gremlin_core::pyjson;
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
    /// `notify_module_files()`: sends `ModuleFilesChanged` once for a burst, on the main
    /// thread.
    fn notify_module_files(&self);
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

    /// `_saved()`: the claims refresh (a failure is logged, never stops a save), then the
    /// burst notice.
    fn saved(&self) {
        if self.env.refresh_output().is_err() {
            self.env
                .warn("Output claims could not be re-read after a save");
        }
        self.env.notify_module_files();
    }

    fn dirs_changed(&self) {
        self.env.dirs_changed();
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
    ) -> gremlin_core::error::Result<bool> {
        self.store
            .update_path(path, |doc| change(doc), who, report)
            .map_err(|e| GremlinError::Io {
                context: e.text,
                source: e.error,
            })
    }
}

#[cfg(test)]
mod tests;
