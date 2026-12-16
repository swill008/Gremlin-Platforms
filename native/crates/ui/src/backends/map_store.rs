// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's module store and the device photo maker's store, Rust backends
//! (J2-W9B; 07, 08): [`RustMapStore`] is [`MapStore`] and [`RustPhotoStore`] is [`PhotoStore`]
//! over the module files' owner ([`ModulePicturesOwner`], `core::module_pictures`, which
//! `StoreHost` implements) and the store's environment ([`StoreEnv`]: the trace, the log, the
//! refused-save dialog, the module-files notice). Python: `rust_install._ProfileHardwareBackend`
//! and `rust_install._PhotoBackend` over `gremlin.modules.store`.
//!
//! One writer per file stays: every picture and module-file write goes through the owner (one
//! edit at a time under its lock, History told first); this file writes only `write_bytes`
//! (`module_file.write_bytes`, the atomic writer the editor's exports use).
//!
//! A store error reaches the model as the text Python's `str(OSError)` gives (the owner's
//! `Io` context). The picture work of the maker that needs Qt (`_with_key`: the two renders
//! made one transparent picture) is the [`PhotoWork`] port; [`QtPhotoWork`] (feature
//! `qt_base`) is `ui_shim::pictures_ffi::with_key`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::error::GremlinError;
use gremlin_core::module_file_io::{self, ModuleFileDamaged};
use gremlin_core::module_pictures::{
    self, device_photo_path, module_file_in, ModulePicturesOwner, PictureSrc, RECOVERY_FILE,
};
use gremlin_core::modules::folder_name_for;
use gremlin_core::store_host::StoreEnv;
use serde_json::{Map, Value};

use crate::device_map::hardware::{Change, MapStore, StageSrc, StoreError};
use crate::device_map::photo::{PhotoStore, DEVICE_PHOTO_SIDE};

/// `str(error)` of a store failure: the OS error's text the owner carries as its context.
fn text_of(error: &GremlinError) -> String {
    match error {
        GremlinError::Io { context, .. } => context.clone(),
        other => other.to_string(),
    }
}

fn store_error(error: &GremlinError) -> StoreError {
    StoreError(text_of(error))
}

/// What the Device Mapping Editor's store calls need.
pub struct RustMapStore {
    owner: Arc<dyn ModulePicturesOwner>,
    env: Arc<dyn StoreEnv>,
    clock: Arc<dyn Clock>,
}

impl RustMapStore {
    pub fn new(
        owner: Arc<dyn ModulePicturesOwner>,
        env: Arc<dyn StoreEnv>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { owner, env, clock }
    }
}

impl MapStore for RustMapStore {
    fn folder(&self) -> PathBuf {
        self.owner.folder()
    }
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.owner.device_dir(name, guid)
    }
    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        module_file_in(&self.owner.device_dir(name, guid))
    }
    fn module_file_in(&self, dir: &Path) -> PathBuf {
        module_file_in(dir)
    }
    fn templates_dir(&self) -> PathBuf {
        self.owner.folder().join("templates")
    }
    fn template_dir(&self, name: &str) -> PathBuf {
        self.templates_dir().join(folder_name_for(name))
    }
    fn recovery_path(&self, name: &str, guid: &str) -> PathBuf {
        self.owner.device_dir(name, guid).join(RECOVERY_FILE)
    }
    fn ensure_device_dir(&self, name: &str, guid: &str) -> Result<(), StoreError> {
        self.owner
            .ensure_device_dir(name, guid)
            .map(|_| ())
            .map_err(|e| store_error(&e))
    }
    fn module_files(&self) -> Vec<PathBuf> {
        self.owner.module_files()
    }
    fn read_path(&self, path: &Path) -> Map<String, Value> {
        self.owner.read_path(path)
    }
    fn staged_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf {
        self.owner.staged_dir(name, guid, owner)
    }
    fn stage_picture(
        &self,
        name: &str,
        guid: &str,
        src: StageSrc<'_>,
        as_name: &str,
        owner: &str,
    ) -> Result<String, StoreError> {
        self.owner
            .stage_picture(name, guid, &picture_src(src), as_name, owner)
            .map_err(|e| store_error(&e))
    }
    fn stage_copied(
        &self,
        name: &str,
        guid: &str,
        src_dir: &Path,
        refs: &BTreeSet<String>,
        owner: &str,
    ) -> Result<BTreeMap<String, String>, StoreError> {
        let refs: Vec<String> = refs.iter().cloned().collect();
        self.owner
            .stage_copied(name, guid, src_dir, &refs, owner)
            .map_err(|e| store_error(&e))
    }
    fn put_picture_at(&self, dest: &Path, src: &Path) -> Result<(), StoreError> {
        self.owner
            .put_picture_at(dest, &PictureSrc::Path(src.to_path_buf()))
            .map_err(|e| store_error(&e))
    }
    fn write_bytes(&self, path: &Path, data: &[u8]) -> Result<(), StoreError> {
        module_file_io::write_bytes(path, data, self.clock.as_ref()).map_err(|e| StoreError(e.text))
    }
    fn damage_of(&self, path: &Path) -> String {
        module_file_io::damage_reason(path)
    }
    fn named_refs(&self, doc: &Value) -> BTreeSet<String> {
        self.owner.named_refs(doc)
    }
    fn device_image_name(&self, src: &Path) -> String {
        module_pictures::device_image_name(&src.to_string_lossy())
    }
    fn trace(&self, action: &str, who: &str, function: &str, target: &str, result: &str) {
        self.env
            .trace(action, who, function, Path::new(target), result);
    }
    fn warn(&self, text: &str) {
        self.env.warn(text);
    }
    fn report_refused(&self, path: &Path, reason: &str) {
        let error = ModuleFileDamaged::new(path, reason);
        let (title, text) = module_file_io::refused_report(&error);
        self.env.report_refused(&title, &text);
    }
    fn read_text(&self, path: &Path) -> Option<String> {
        module_pictures::read_text(path)
    }
    fn update_path(&self, path: &Path, mut change: Change, who: &str) -> Result<bool, StoreError> {
        self.owner
            .update_path(path, &mut |doc| change(doc), who, true)
            .map_err(|e| store_error(&e))
    }
    fn commit_edit(
        &self,
        name: &str,
        guid: &str,
        mut change: Change,
        owner: &str,
        who: &str,
    ) -> String {
        match self
            .owner
            .commit_edit(name, guid, &mut |doc| change(doc), owner, who)
        {
            Ok(text) => text,
            Err(error) => text_of(&error),
        }
    }
    fn commit_map_edit(
        &self,
        name: &str,
        guid: &str,
        mut change: Change,
        owner: &str,
        who: &str,
    ) -> String {
        match self.owner.commit_edit_keeping_pictures(
            name,
            guid,
            &mut |doc| change(doc),
            owner,
            who,
        ) {
            Ok(text) => text,
            Err(error) => text_of(&error),
        }
    }
    fn edit_temp_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf {
        self.owner.edit_temp_dir(name, guid, owner)
    }
    fn begin_edit(&self, name: &str, guid: &str, owner: &str) -> Result<(), StoreError> {
        self.owner
            .begin_edit(name, guid, owner)
            .map(|_| ())
            .map_err(|e| store_error(&e))
    }
    fn cancel_edit(&self, name: &str, guid: &str, owner: &str) {
        self.owner.cancel_edit(name, guid, owner);
    }
    fn recover_edit(&self, name: &str, guid: &str, owner: &str) -> String {
        self.owner.recover_edit(name, guid, owner)
    }
    fn remove_unused_pictures(&self, name: &str, guid: &str) {
        self.owner.remove_unused_pictures(name, guid, None);
    }
    fn picture_size(&self, folder: &Path, reference: &str) -> (i64, i64) {
        let folder = Some(folder).filter(|f| !f.as_os_str().is_empty());
        self.owner.picture_size(folder, reference)
    }
}

fn picture_src(src: StageSrc<'_>) -> PictureSrc {
    match src {
        StageSrc::File(path) => PictureSrc::Path(path.to_path_buf()),
        StageSrc::Bytes(data) => PictureSrc::Bytes(data.to_vec()),
    }
}

/// The picture work of the maker that needs Qt (`device_photo._with_key`).
pub trait PhotoWork: Send + Sync {
    /// The transparent PNG made from the same drawing on black and on white, with the
    /// background key in its text chunk; None when either is unreadable or they differ in
    /// size.
    fn with_key(&self, on_black: &Path, on_white: &Path, key: &str) -> Option<Vec<u8>>;
}

/// [`PhotoWork`] over Qt's picture code (`ui_shim::pictures_ffi`, J1-H). The caller makes
/// sure the application exists (the off-screen platform in tests).
#[cfg(feature = "qt_base")]
pub struct QtPhotoWork;

#[cfg(feature = "qt_base")]
impl PhotoWork for QtPhotoWork {
    fn with_key(&self, on_black: &Path, on_white: &Path, key: &str) -> Option<Vec<u8>> {
        gremlin_ui_shim::pictures_ffi::with_key(on_black, on_white, key)
    }
}

/// `device_photo.START_DELAY` in milliseconds.
const START_DELAY_MS: u64 = 2000;
/// `device_photo.JOB_TIMEOUT` in milliseconds.
const JOB_TIMEOUT_MS: u64 = 10_000;

/// What the photo maker's store calls need.
pub struct RustPhotoStore {
    owner: Arc<dyn ModulePicturesOwner>,
    env: Arc<dyn StoreEnv>,
    work: Arc<dyn PhotoWork>,
}

impl RustPhotoStore {
    pub fn new(
        owner: Arc<dyn ModulePicturesOwner>,
        env: Arc<dyn StoreEnv>,
        work: Arc<dyn PhotoWork>,
    ) -> Self {
        Self { owner, env, work }
    }

    /// `device_photo.START_DELAY * 1000`.
    pub fn start_delay_ms(&self) -> Option<u64> {
        Some(START_DELAY_MS)
    }

    /// `device_photo.JOB_TIMEOUT * 1000`.
    pub fn job_timeout_ms(&self) -> Option<u64> {
        Some(JOB_TIMEOUT_MS)
    }

    /// `device_photo._with_key`.
    pub fn with_key(&self, on_black: &Path, on_white: &Path, key: &str) -> Option<Vec<u8>> {
        self.work.with_key(on_black, on_white, key)
    }

    /// `store.DEVICE_PHOTO_SIDE`.
    pub const fn side() -> i64 {
        DEVICE_PHOTO_SIDE
    }
}

impl PhotoStore for RustPhotoStore {
    fn device_dir(&self, name: &str, guid: &str) -> Result<PathBuf, String> {
        Ok(self.owner.device_dir(name, guid))
    }
    fn device_dirs(&self) -> Vec<PathBuf> {
        self.owner
            .device_dirs()
            .into_iter()
            .map(|(_, dir)| dir)
            .collect()
    }
    fn read_doc(&self, folder: &Path) -> Value {
        Value::Object(self.owner.read_path(&module_file_in(folder)))
    }
    fn background_key(&self, doc: &Value, folder: &Path) -> String {
        self.owner.background_key(doc, Some(folder))
    }
    fn device_photo_key(&self, folder: &Path) -> String {
        self.owner.device_photo_key(folder)
    }
    fn device_photo_exists(&self, folder: &Path) -> bool {
        device_photo_path(folder).exists()
    }
    fn remove_device_photo(&self, folder: &Path) -> Result<(), String> {
        self.owner.remove_device_photo(folder);
        Ok(())
    }
    fn notify_module_files(&self) {
        self.env.notify_module_files();
    }
    fn temp_dir(&self) -> PathBuf {
        self.owner.folder().join("cache").join("device-photo")
    }
    fn write_device_photo(&self, folder: &Path, png: &[u8]) -> Result<(), String> {
        self.owner
            .write_device_photo(folder, png)
            .map_err(|e| match text_of(&e) {
                text if text.is_empty() => "error".to_owned(),
                text => text,
            })
    }
    fn new_token(&self) -> String {
        gremlin_core::profile_model::random_uuid().replace('-', "")
    }
    fn local_file_url(&self, path: &Path) -> String {
        crate::device_library_window::qurl_from_local_file(&path.to_string_lossy())
    }
    fn log_exception(&self, text: &str) {
        self.env.error(text);
    }
    fn warn(&self, text: &str) {
        self.env.warn(text);
    }
}

#[cfg(feature = "qt_base")]
impl crate::device_photo_model::PhotoHost for RustPhotoStore {
    fn start_delay_ms(&self) -> Option<u64> {
        RustPhotoStore::start_delay_ms(self)
    }
    fn job_timeout_ms(&self) -> Option<u64> {
        RustPhotoStore::job_timeout_ms(self)
    }
    fn with_key(&self, on_black: &Path, on_white: &Path, key: &str) -> Option<Vec<u8>> {
        RustPhotoStore::with_key(self, on_black, on_white, key)
    }
}

/// What the app calls: the makers work through this store (`set_photo_backend`'s replacement).
/// The Device Mapping Editor's model takes [`RustMapStore`] from the app's
/// `HardwareHost::store()`.
#[cfg(feature = "qt_base")]
pub fn install_photo(store: Arc<RustPhotoStore>) {
    crate::device_photo_model::set_host(store);
}

#[cfg(test)]
mod tests;
