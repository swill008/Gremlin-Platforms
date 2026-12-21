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
//! `FolderModuleHistory` (the Rust History writer).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use crate::clock::Clock;
use crate::device_zip;
use crate::error::GremlinError;
use crate::module_file_io::{refused_report, ModuleFileDamaged};
use crate::module_folders;
use crate::module_pictures::{
    HeaderProbe, ModulePicturesOwner, PictureProbe, PictureSrc, PictureWorld,
};
use crate::module_store::{HeldParts, ModuleHistoryPort, ModuleStore, ModuleStoreHooks};
use crate::modules::DeviceContext;
use crate::owners::{Doc, FileOwner, ModuleStoreOwner};
use crate::pyjson;
use crate::sync::lock;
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
    /// A device's folder was made (02 S13): the stick may take a numbered name.
    fn folder_made(&self, _name: &str, _guid: &str) {}
    /// A device's folder an undone import made was removed: its numbered name goes.
    fn folder_gone(&self, _key: &str) {}
    /// `syslog.warning`.
    fn warn(&self, _message: &str) {}
    /// `_reload_internal(path)`: the Logical Device and OSC read their own module file again
    /// after it was replaced as a whole.
    fn reload_internal(&self, _path: &Path) {}
    /// The picture header reader (`QImageReader`'s size and text): the Qt-free one unless the
    /// app gives Qt's.
    fn picture_probe(&self) -> &dyn PictureProbe {
        &HeaderProbe
    }
}

/// Who reads a replaced file again (`_reload_internal`: the Logical Device and OSC).
type ReloadListener = Arc<dyn Fn(&Path) + Send + Sync>;

/// The listeners of `_reload_internal`, in the order they were added (Python: the Logical
/// Device first, then OSC); the env's own step runs before them.
#[derive(Default)]
struct Reloads {
    listeners: Mutex<Vec<ReloadListener>>,
}

impl Reloads {
    fn run(&self, env: &dyn StoreEnv, path: &Path) {
        env.reload_internal(path);
        // Copied out: a listener may add another or write a module file itself.
        let listeners: Vec<ReloadListener> = lock(&self.listeners).clone();
        for listener in listeners {
            listener(path);
        }
    }
}

struct HostHooks {
    env: Arc<dyn StoreEnv>,
    reloads: Arc<Reloads>,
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

    /// `_saved()`: a module file changed: the claims refresh (a failure is logged as an
    /// error, never stops a save), then the burst notice.
    fn saved(&self) {
        if self.env.refresh_output().is_err() {
            self.env
                .error("Output claims could not be re-read after a save");
        }
        self.env.notify_module_files();
    }

    fn dirs_changed(&self) {
        self.env.dirs_changed();
    }

    fn notify_module_files(&self) {
        self.env.notify_module_files();
    }

    fn folder_made(&self, name: &str, guid: &str) {
        self.env.folder_made(name, guid);
    }

    fn folder_gone(&self, key: &str) {
        self.env.folder_gone(key);
    }

    fn warn(&self, message: &str) {
        self.env.warn(message);
    }

    fn error(&self, message: &str) {
        self.env.error(message);
    }

    fn reload_internal(&self, path: &Path) {
        self.reloads.run(self.env.as_ref(), path);
    }
}

/// The one lock of every module-file writer: the edit functions, `update_path` and the
/// deletes run one at a time (a read-modify-write of a module file never interleaves with
/// another: two writers that both read the old file would lose one change). The same thread
/// may enter again (a `change` closure calling another owner function); a waiting thread
/// wakes every slice and looks again, so no wait is without a bound on one look.
#[derive(Default)]
struct EditLock {
    held: Mutex<(Option<ThreadId>, usize)>,
    free: Condvar,
}

/// How long one look at the lock waits.
const EDIT_LOCK_SLICE: Duration = Duration::from_millis(100);

struct EditGuard<'a>(&'a EditLock);

impl EditLock {
    fn enter(&self) -> EditGuard<'_> {
        let me = thread::current().id();
        let mut held = lock(&self.held);
        loop {
            match held.0 {
                None => {
                    *held = (Some(me), 1);
                    break;
                }
                Some(owner) if owner == me => {
                    held.1 += 1;
                    break;
                }
                Some(_) => {
                    held = self
                        .free
                        .wait_timeout(held, EDIT_LOCK_SLICE)
                        .map_or_else(|e| e.into_inner().0, |(guard, _)| guard);
                }
            }
        }
        EditGuard(self)
    }
}

impl Drop for EditGuard<'_> {
    fn drop(&mut self) {
        let mut held = lock(&self.0.held);
        held.1 -= 1;
        if held.1 == 0 {
            held.0 = None;
            self.0.free.notify_one();
        }
    }
}

/// The module files' owner.
pub struct StoreHost {
    store: ModuleStore,
    env: Arc<dyn StoreEnv>,
    reloads: Arc<Reloads>,
    folder: PathBuf,
    /// One edit at a time: begin, stage, commit, cancel, recover and the unused-picture
    /// clean-up run one after the other (Python ran them on the main thread). Readers of a
    /// module file never wait for it: a write swaps the file whole.
    edits: EditLock,
}

impl StoreHost {
    /// `folder` is the modules folder (`store.folder()`), named for `owned_paths`.
    pub fn new(
        folder: PathBuf,
        history: Arc<dyn ModuleHistoryPort>,
        clock: Arc<dyn Clock>,
        env: Arc<dyn StoreEnv>,
    ) -> Self {
        let reloads = Arc::new(Reloads::default());
        let hooks = Arc::new(HostHooks {
            env: Arc::clone(&env),
            reloads: Arc::clone(&reloads),
        });
        Self {
            store: ModuleStore::with_history(history, clock, hooks),
            env,
            reloads,
            folder,
            edits: EditLock::default(),
        }
    }

    /// The reads (a size, a key, the folder list) never wait for an edit.
    fn reading<R>(&self, run: impl FnOnce(&PictureWorld<'_>) -> R) -> R {
        run(&PictureWorld::new(
            &self.store,
            &self.folder,
            self.env.as_ref(),
        ))
    }

    fn pictures<R>(&self, run: impl FnOnce(&PictureWorld<'_>) -> R) -> R {
        let _one_at_a_time = self.edits.enter();
        run(&PictureWorld::new(
            &self.store,
            &self.folder,
            self.env.as_ref(),
        ))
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

    /// `store.move_aside_path(path)`: Start Fresh's move of a damaged module file to
    /// `<name>.bad-<stamp>`, kept by History; one writer at a time.
    pub fn move_aside_path(&self, path: &Path, stamp: &str) -> std::io::Result<PathBuf> {
        let _one_at_a_time = self.edits.enter();
        self.store.move_aside_path(path, stamp)
    }

    /// `store.write_file(path, data)`: any file, atomically; History keeps a module file.
    pub fn write_file(
        &self,
        path: &Path,
        data: &[u8],
    ) -> Result<(), crate::module_file_io::WriteError> {
        self.store.write_file(path, data)
    }

    /// `store.write_text(path, text, who)`: text as it is (History Restore), atomically;
    /// History keeps a module file. The activity log gets the "write" line and the
    /// Logical Device and OSC read their own file again when it was theirs.
    pub fn write_text(
        &self,
        path: &Path,
        text: &str,
        who: &str,
    ) -> Result<(), crate::module_file_io::WriteError> {
        use crate::module_file_io::{encode, Encoding, Newline};
        let data = encode(text, Encoding::Utf8, Newline::System);
        self.store
            .write(path, &data, Some(&text.replace("\r\n", "\n")))?;
        let who = if who.is_empty() { "Module files" } else { who };
        self.env.trace("SAVE", who, "write", path, "ok");
        self.reloads.run(self.env.as_ref(), path);
        Ok(())
    }

    /// Adds one reader of a replaced file (`_reload_internal`'s `_reload_logical_device` and
    /// `_reload_osc`): it gets the path of every module file that was replaced as a whole
    /// (Restore, Import, Undo, History Restore) and decides whether it is its own.
    pub fn on_file_replaced(&self, listener: Arc<dyn Fn(&Path) + Send + Sync>) {
        lock(&self.reloads.listeners).push(listener);
    }

    /// Runs `run` over the picture rules of the store, one edit at a time (a picture is
    /// written while no staged edit runs).
    pub fn with_pictures<R>(&self, run: impl FnOnce(&PictureWorld<'_>) -> R) -> R {
        self.pictures(run)
    }

    /// The writer the folder functions use.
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

/// The file's bytes. On Windows a save that swaps the file in makes a reader that opens it in
/// that instant see "not found" or "access denied" (the old file is pending delete) for a few
/// microseconds, and the page would read `{}` and show an empty module (found 2026-12-12 by
/// a save-while-reading stress). Each read waits out a save's swap in this program
/// (`module_file_io::read_beside_swaps`, the cause CI still hit with the retry alone); the
/// two errors are also tried again a bounded number of turns for another program's swap.
/// A file that is really absent or unreadable gives the same answer as before, at once.
fn read_whole(path: &Path) -> std::io::Result<Vec<u8>> {
    read_whole_with(path, |p| {
        crate::module_file_io::read_beside_swaps(|| std::fs::read(p))
    })
}

/// `read_whole` over any reader of the path (a fake in the tests).
fn read_whole_with(
    path: &Path,
    mut read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
) -> std::io::Result<Vec<u8>> {
    let mut last = None;
    for _ in 0..SWAP_READ_TURNS {
        match read(path) {
            Ok(bytes) => return Ok(bytes),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
                ) =>
            {
                last = Some(error);
                std::thread::yield_now();
            }
            Err(error) => return Err(error),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound)))
}

/// Turns a reader waits out a swap (see `read_whole`).
const SWAP_READ_TURNS: u32 = 200;

/// `registry.read_doc(path) or {}`: the module file's object; a damaged file (bad JSON, not
/// UTF-8) is named in the log and gives `{}`; so does one that can't be read or isn't an
/// object.
pub fn read_doc(path: &Path, env: &dyn StoreEnv) -> Doc {
    let Ok(bytes) = read_whole(path) else {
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
        let _one_at_a_time = self.edits.enter();
        self.store
            .update_path(path, |doc| change(doc), who, report)
            .map_err(|e| GremlinError::Io {
                context: e.text,
                source: e.error,
            })
    }

    fn delete_path(&self, path: &Path, who: &str) -> crate::error::Result<()> {
        let _one_at_a_time = self.edits.enter();
        self.store
            .delete_path(path, who)
            .map_err(|error| GremlinError::Io {
                context: crate::os_errors::os_error_text(
                    &error,
                    &crate::module_file_io::py_path_text(path),
                    crate::os_errors::OsStyle::WinError,
                ),
                source: error,
            })
    }

    fn delete(&self, name: &str, guid: &str, pictures: bool, who: &str) -> String {
        let _one_at_a_time = self.edits.enter();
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

fn io_error(e: crate::module_file_io::WriteError) -> GremlinError {
    GremlinError::Io {
        context: e.text,
        source: e.error,
    }
}

impl ModulePicturesOwner for StoreHost {
    fn device_dirs(&self) -> Vec<(String, PathBuf)> {
        self.reading(|w| w.device_dirs())
    }

    fn find_picture(&self, dir: &Path, stored: &str, staged: Option<&Path>) -> Option<PathBuf> {
        crate::module_pictures::find_picture(dir, stored, staged)
    }

    fn picture_size(&self, folder: Option<&Path>, reference: &str) -> (i64, i64) {
        self.reading(|w| w.picture_size(folder, reference))
    }

    fn put_picture(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        as_name: &str,
    ) -> crate::error::Result<String> {
        self.pictures(|w| w.put_picture(name, guid, src, as_name))
            .map_err(io_error)
    }

    fn device_image_ref(&self, doc: &Json) -> String {
        device_zip::device_image_ref(doc)
    }

    fn background_key(&self, doc: &Json, folder: Option<&Path>) -> String {
        self.reading(|w| w.background_key(doc, folder))
    }

    fn device_photo_key(&self, folder: &Path) -> String {
        self.reading(|w| w.device_photo_key(folder))
    }

    fn write_device_photo(&self, folder: &Path, png: &[u8]) -> crate::error::Result<()> {
        self.pictures(|w| w.write_device_photo(folder, png))
            .map_err(io_error)
    }

    fn stage_picture(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        as_name: &str,
        owner: &str,
    ) -> crate::error::Result<String> {
        self.pictures(|w| w.stage_picture(name, guid, src, as_name, owner))
            .map_err(io_error)
    }

    fn stage_copied(
        &self,
        name: &str,
        guid: &str,
        src_dir: &Path,
        refs: &[String],
        owner: &str,
    ) -> crate::error::Result<BTreeMap<String, String>> {
        self.pictures(|w| w.stage_copied(name, guid, src_dir, refs, owner))
            .map_err(io_error)
    }

    fn begin_edit(&self, name: &str, guid: &str, owner: &str) -> crate::error::Result<PathBuf> {
        self.pictures(|w| w.begin_edit(name, guid, owner))
            .map_err(io_error)
    }

    fn commit_edit(
        &self,
        name: &str,
        guid: &str,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        owner: &str,
        who: &str,
    ) -> crate::error::Result<String> {
        self.pictures(|w| w.commit_edit(name, guid, change, owner, who))
            .map_err(io_error)
    }

    fn commit_edit_keeping_pictures(
        &self,
        name: &str,
        guid: &str,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        owner: &str,
        who: &str,
    ) -> crate::error::Result<String> {
        self.pictures(|w| w.commit_edit_keeping_pictures(name, guid, change, owner, who))
            .map_err(io_error)
    }

    fn cancel_edit(&self, name: &str, guid: &str, owner: &str) {
        self.pictures(|w| w.cancel_edit(name, guid, owner));
    }

    fn recover_edit(&self, name: &str, guid: &str, owner: &str) -> String {
        self.pictures(|w| w.recover_edit(name, guid, owner))
    }

    fn remove_unused_pictures(
        &self,
        name: &str,
        guid: &str,
        used_refs: Option<&[String]>,
    ) -> Vec<PathBuf> {
        self.pictures(|w| w.remove_unused_pictures(name, guid, used_refs))
    }

    fn folder(&self) -> PathBuf {
        self.folder.clone()
    }

    fn edit_temp_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf {
        self.reading(|w| w.edit_temp_dir(name, guid, owner))
    }

    fn staged_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf {
        self.reading(|w| w.staged_dir(name, guid, owner))
    }

    fn put_picture_at(&self, dest: &Path, src: &PictureSrc) -> crate::error::Result<()> {
        self.pictures(|w| w.put_picture_at(dest, src))
            .map_err(io_error)
    }

    fn remove_picture_files(&self, paths: &[PathBuf]) -> crate::error::Result<()> {
        self.pictures(|w| w.remove_picture_files(paths))
            .map_err(io_error)
    }

    fn named_refs(&self, doc: &Json) -> std::collections::BTreeSet<String> {
        self.reading(|w| w.named_refs(doc))
    }

    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.reading(|w| w.device_dir(name, guid))
    }

    fn id_key(&self, name: &str, guid: &str) -> String {
        self.env.devices().id_key(name, guid)
    }

    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.reading(|w| w.module_file(name, guid))
    }

    fn photo_files(&self, name: &str, guid: &str) -> Vec<PathBuf> {
        self.reading(|w| w.photo_files(name, guid))
    }

    fn set_device_photo(&self, doc: &mut Doc, reference: &str, folder: Option<&Path>) {
        self.reading(|w| w.set_device_photo(doc, reference, folder));
    }

    fn shown_photo_ref(&self, doc: &Json, exists: &dyn Fn(&str) -> bool) -> String {
        self.reading(|w| w.shown_photo_ref(doc, exists))
    }

    fn set_device_image(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        who: &str,
        as_name: &str,
    ) -> String {
        self.pictures(|w| w.set_device_image(name, guid, src, who, as_name))
    }

    fn remove_device_image(&self, name: &str, guid: &str, who: &str) -> crate::error::Result<bool> {
        self.pictures(|w| w.remove_device_image(name, guid, who))
            .map_err(io_error)
    }

    fn remove_device_photo(&self, folder: &Path) {
        self.pictures(|w| w.remove_device_photo(folder));
    }

    fn module_files(&self) -> Vec<PathBuf> {
        self.reading(|w| w.module_files())
    }

    fn makes_device_photo(&self, doc: Option<&Json>, folder: Option<&Path>) -> bool {
        self.reading(|w| w.makes_device_photo(doc, folder))
    }

    fn device_photo_current(&self, folder: &Path, doc: Option<&Json>) -> bool {
        self.reading(|w| w.device_photo_current(folder, doc))
    }
}

#[cfg(test)]
mod tests;
