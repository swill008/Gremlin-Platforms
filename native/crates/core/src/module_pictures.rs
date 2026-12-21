// SPDX-License-Identifier: GPL-3.0-only

//! The module store's pictures and staged edits (`gremlin/modules/store.py`: `put_picture`,
//! `find_picture`, `picture_size`, `device_dirs`, `background_key`, `device_photo_key`,
//! `write_device_photo`, `stage_picture`, `stage_copied`, `begin_edit`, `commit_edit`,
//! `cancel_edit`, `recover_edit`, `remove_unused_pictures` and what they stand on).
//!
//! One writer per file: every file this module writes goes through the store's atomic write
//! ([`module_file_io::write_bytes`]), a module file through [`ModuleStore::update_path`] /
//! [`ModuleStore::replace`] (History hooked there), and a picture change tells History first
//! ([`ModuleStore::history`]: `before_change`). The picture header facts come through
//! [`PictureProbe`] (no Qt in core). `StoreHost` implements [`ModulePicturesOwner`] over this
//! and serialises the edit functions with one lock (Python ran them on the main thread).

mod device_image;
mod probe;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::device_class::{can_kind, Can};
use crate::device_zip::{self, is_outside_ref, normal_ref, picture_ref};
use crate::fingerprint;
use crate::history_modules::truthy;
use crate::module_file_io::{self, py_path_text, WriteError};
use crate::module_folders;
use crate::module_store::{ModuleStore, ReplaceError};
use crate::modules::{self, is_output_name, DeviceContext, ID_FILE, MODULE_FILE};
use crate::os_errors::{os_error_text, OsStyle};
use crate::owners::{Doc, ModuleStoreOwner};
use crate::py_repr::value_str;
use crate::store_host::{read_doc, StoreEnv};

pub use device_image::{
    background_picture_node, background_picture_node_with_id, device_image_name, fit_in_box,
    DEVICE_IMAGE_KEY, DEVICE_IMAGE_STEM, IMAGE_EXT, PAGE_H, PAGE_W, PHOTO_FRAME,
};
pub use probe::{png_text, size_of, HeaderProbe, PictureProbe};

/// `store.PICTURES`.
pub const PICTURES: &str = "pictures";
/// `store.RECOVERY_FILE`.
pub const RECOVERY_FILE: &str = "recovery.json";
/// `store.STATE_FILE`.
pub const STATE_FILE: &str = "state.json";
/// `store.DEVICE_PHOTO`.
pub const DEVICE_PHOTO: &str = "device-photo.png";
/// `store.DEVICE_PHOTO_KEY`: the PNG text chunk that says which background it shows.
pub const DEVICE_PHOTO_KEY: &str = "GremlinBackgroundKey";
/// `store.RENDER_VERSION`.
pub const RENDER_VERSION: u32 = 1;

/// What a file that is not a picture is refused with (32), wherever a picture is added.
pub const NOT_A_PICTURE: &str = "That file isn't an image.";

/// Where a picture's bytes come from (`Path | bytes`).
#[derive(Debug, Clone)]
pub enum PictureSrc {
    Path(PathBuf),
    Bytes(Vec<u8>),
}

/// The picture and staged-edit half of the module store as the app and the screens see it
/// (J0 contract: a sibling of [`ModuleStoreOwner`]; an `Io` error carries Python's
/// `str(OSError)`).
pub trait ModulePicturesOwner: ModuleStoreOwner {
    /// `store.device_dirs()`: `{normalized id key: device folder}`, in Python's dict order.
    fn device_dirs(&self) -> Vec<(String, PathBuf)>;
    /// `store.find_picture(path, stored, staged)`.
    fn find_picture(&self, dir: &Path, stored: &str, staged: Option<&Path>) -> Option<PathBuf>;
    /// `store.picture_size(folder, ref)`: `(0, 0)` when it can't be found or read.
    fn picture_size(&self, folder: Option<&Path>, reference: &str) -> (i64, i64);
    /// `store.put_picture(name, guid, src, as_name)`: the picture's reference.
    fn put_picture(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        as_name: &str,
    ) -> crate::error::Result<String>;
    /// `store.device_image_ref(doc)`.
    fn device_image_ref(&self, doc: &Value) -> String;
    /// `store.background_key(doc, folder)`.
    fn background_key(&self, doc: &Value, folder: Option<&Path>) -> String;
    /// `store.device_photo_key(folder)`.
    fn device_photo_key(&self, folder: &Path) -> String;
    /// `store.write_device_photo(folder, png)`.
    fn write_device_photo(&self, folder: &Path, png: &[u8]) -> crate::error::Result<()>;
    /// `store.stage_picture(name, guid, src, as_name, owner)`.
    fn stage_picture(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        as_name: &str,
        owner: &str,
    ) -> crate::error::Result<String>;
    /// `store.stage_copied(name, guid, src_dir, refs, owner)`: `{old ref: new ref}`.
    fn stage_copied(
        &self,
        name: &str,
        guid: &str,
        src_dir: &Path,
        refs: &[String],
        owner: &str,
    ) -> crate::error::Result<BTreeMap<String, String>>;
    /// `store.begin_edit(name, guid, owner)`: the temporary folder.
    fn begin_edit(&self, name: &str, guid: &str, owner: &str) -> crate::error::Result<PathBuf>;
    /// `store.commit_edit(name, guid, change, owner, who)`: the error text, or "".
    fn commit_edit(
        &self,
        name: &str,
        guid: &str,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        owner: &str,
        who: &str,
    ) -> crate::error::Result<String>;
    /// `commit_edit` for the Device Mapping Editor's Save: the same, but the pictures nothing
    /// names stay until the edit ends (07 S106), so Undo after a Save can bring one back.
    fn commit_edit_keeping_pictures(
        &self,
        name: &str,
        guid: &str,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        owner: &str,
        who: &str,
    ) -> crate::error::Result<String>;
    /// `store.cancel_edit(name, guid, owner)`.
    fn cancel_edit(&self, name: &str, guid: &str, owner: &str);
    /// `store.recover_edit(name, guid, owner)`: "", "kept", "dropped", "restored" or "error".
    fn recover_edit(&self, name: &str, guid: &str, owner: &str) -> String;
    /// `store.remove_unused_pictures(name, guid, used_refs)`: the files removed.
    fn remove_unused_pictures(
        &self,
        name: &str,
        guid: &str,
        used_refs: Option<&[String]>,
    ) -> Vec<PathBuf>;
    // ---- MOD-PICS-LEFT (J2-W9A): the device photo and Device Image writers ----
    /// `store.folder()`: the modules folder.
    fn folder(&self) -> PathBuf;
    /// `store.edit_temp_dir(name, guid, owner)`.
    fn edit_temp_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf;
    /// `store.put_picture_at(dest, src)`.
    fn put_picture_at(&self, dest: &Path, src: &PictureSrc) -> crate::error::Result<()>;
    /// `store.remove_picture_files(paths)`: stops at the first one that can't go.
    fn remove_picture_files(&self, paths: &[PathBuf]) -> crate::error::Result<()>;
    /// `store.named_refs(doc)`.
    fn named_refs(&self, doc: &Value) -> BTreeSet<String>;
    /// `store.device_dir(name, guid)`: the device's folder (it may not exist yet).
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf;
    /// `store.id_key(name, guid)`: the key the device's folder is found by.
    fn id_key(&self, name: &str, guid: &str) -> String;
    /// `store.module_file(name, guid)`: `<device folder>/module.json` (it may not exist).
    fn module_file(&self, name: &str, guid: &str) -> PathBuf;
    /// `store.photo_files(name, guid)`.
    fn photo_files(&self, name: &str, guid: &str) -> Vec<PathBuf>;
    /// `store.set_device_photo(doc, ref, folder)`.
    fn set_device_photo(&self, doc: &mut Doc, reference: &str, folder: Option<&Path>);
    /// `store.shown_photo_ref(doc, exists)`.
    fn shown_photo_ref(&self, doc: &Value, exists: &dyn Fn(&str) -> bool) -> String;
    /// `store.set_device_image(name, guid, src, who, as_name)`: the new ref, "" when nothing
    /// was written.
    fn set_device_image(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        who: &str,
        as_name: &str,
    ) -> String;
    /// `store.remove_device_image(name, guid, who)`. An `Io` error is the OS error.
    fn remove_device_image(&self, name: &str, guid: &str, who: &str) -> crate::error::Result<bool>;
    /// `store.staged_dir(name, guid, owner)`: the edit's `added/` folder.
    fn staged_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf;
    /// `store.remove_device_photo(folder)`: a file that can't go is logged and left.
    fn remove_device_photo(&self, folder: &Path);
    /// `store.module_files()`: every device's module file, by folder name.
    fn module_files(&self) -> Vec<PathBuf>;
    /// `store.makes_device_photo(doc, folder)`: input modules only (07 S157).
    fn makes_device_photo(&self, doc: Option<&Value>, folder: Option<&Path>) -> bool;
    /// `store.device_photo_current(folder, doc)`: the background picture matches the
    /// background (`doc` None: the folder's own module file).
    fn device_photo_current(&self, folder: &Path, doc: Option<&Value>) -> bool;
}

// ---- pure rules -------------------------------------------------------------------------

/// `Path(text).name` for a "/"-or-"\"-separated text.
fn path_name(text: &str) -> String {
    text.replace('\\', "/")
        .split('/')
        .rfind(|p| !p.is_empty() && *p != ".")
        .unwrap_or("")
        .to_owned()
}

/// `(Path(name).stem, Path(name).suffix)`.
fn stem_suffix(name: &str) -> (String, String) {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => (name[..i].to_owned(), name[i..].to_owned()),
        _ => (name.to_owned(), String::new()),
    }
}

/// How long a picture another thread still has open is retried (03 #42), and the pause between tries.
const PICTURE_DELETE_WAIT: Duration = Duration::from_secs(1);
const PICTURE_DELETE_STEP: Duration = Duration::from_millis(25);

/// `str.casefold()` for the names compared in `remove_unused_pictures`.
fn casefold(text: &str) -> String {
    text.to_lowercase().replace('ß', "ss")
}

/// `store._local_path`: a `file:` URL (or a plain path) as a local path; empty when it names
/// no local file.
pub fn local_path(text: &str) -> PathBuf {
    let text = text.trim();
    let Some(rest) = text
        .get(..5)
        .filter(|h| h.eq_ignore_ascii_case("file:"))
        .map(|_| &text[5..])
    else {
        return PathBuf::from(text);
    };
    let (host, path) = match rest.strip_prefix("//") {
        Some(after) => match after.find('/') {
            Some(i) => (&after[..i], &after[i..]),
            None => (after, ""),
        },
        None => ("", rest),
    };
    let decoded = percent_decode(path);
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return PathBuf::from(format!("//{host}{decoded}"));
    }
    let local = if decoded.len() >= 3 && decoded.starts_with('/') && decoded.as_bytes()[2] == b':' {
        &decoded[1..]
    } else {
        decoded.as_str()
    };
    PathBuf::from(local)
}

/// `urllib.parse.unquote`: "%" and two hex digits are the byte; anything else stays. Works on
/// bytes, so a "%" before a multi-byte letter can't split it (A2-6).
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let digit = |b: u8| char::from(b).to_digit(16);
            if let (Some(hi), Some(lo)) = (digit(bytes[i + 1]), digit(bytes[i + 2])) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `store.picture_path(path, ref)`: where a picture a device folder's module file names is
/// (it may not exist).
pub fn picture_path(dir: &Path, reference: &str) -> PathBuf {
    let text = normal_ref(reference);
    if text.is_empty() {
        return dir.join(PICTURES);
    }
    if text.to_lowercase().starts_with("file:") {
        return local_path(&text);
    }
    if is_outside_ref(&text) {
        return PathBuf::from(text);
    }
    dir.join(text)
}

/// `store.find_picture(path, stored, staged)`: the file a stored reference names: in the
/// edit's staged pictures first, then the device folder's pictures, or a `file:` URL /
/// absolute path. None when it is not there: another device's picture of the same name is
/// never used instead (07 S11).
pub fn find_picture(dir: &Path, stored: &str, staged: Option<&Path>) -> Option<PathBuf> {
    let text = normal_ref(stored);
    if text.is_empty() {
        return None;
    }
    if is_outside_ref(&text) {
        let local = picture_path(dir, &text);
        let shown = local.to_string_lossy();
        if shown.is_empty() || shown == "." {
            return None;
        }
        return local.is_file().then_some(local);
    }
    if let Some(staged) = staged {
        let candidate = staged.join(path_name(&text));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let found = picture_path(dir, &text);
    found.is_file().then_some(found)
}

/// `store.dir_of_picture`: the device folder whose `pictures/` holds `path`.
pub fn dir_of_picture(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or(Path::new(""));
    if parent
        .file_name()
        .is_some_and(|n| n.to_string_lossy() == PICTURES)
    {
        return parent.parent().unwrap_or(Path::new("")).to_path_buf();
    }
    parent.to_path_buf()
}

/// `store._reserved`: the device's background picture's name.
pub fn reserved(name: &str) -> bool {
    name.to_lowercase() == DEVICE_PHOTO
}

/// `store._free_picture_name`: a file name for `data` in the first of `places`: `name` when it
/// is free in all of them (or holds the same bytes: `(name, true)`, nothing to write), else
/// `<stem>_<n><ext>`. `reuse_first` false: a file already in the first place is never
/// reused, even with the same bytes. The device's background picture's name is always taken.
pub fn free_picture_name(
    name: &str,
    data: &[u8],
    places: &[PathBuf],
    reuse_first: bool,
) -> (String, bool) {
    let (stem, ext) = stem_suffix(name);
    let mut number = 0;
    let mut candidate = name.to_owned();
    loop {
        let mut same = false;
        let mut taken = reserved(&candidate);
        if !taken {
            for place in places {
                let path = place.join(&candidate);
                if path.is_file() && (reuse_first || place != &places[0]) {
                    if fs::read(&path).is_ok_and(|held| held == data) {
                        same = true;
                        continue;
                    }
                    taken = true;
                } else if path.exists() {
                    taken = true;
                }
            }
        }
        if !taken {
            return (candidate, same);
        }
        number += 1;
        candidate = format!("{stem}_{number}{ext}");
    }
}

/// `store._names_of`: the file names in `pictures/` that `refs` name (outside refs left out).
fn names_of(refs: &[String]) -> BTreeSet<String> {
    refs.iter()
        .map(|r| normal_ref(r))
        .filter(|t| !t.is_empty() && !is_outside_ref(t))
        .map(|t| casefold(&path_name(&t)))
        .collect()
}

/// `store._same_bytes`.
fn same_bytes(left: &Path, right: &Path) -> bool {
    let (Ok(l), Ok(r)) = (fs::metadata(left), fs::metadata(right)) else {
        return false;
    };
    if l.len() != r.len() {
        return false;
    }
    matches!((fs::read(left), fs::read(right)), (Ok(a), Ok(b)) if a == b)
}

/// `store.read_text(path)`: a module file's text as it is on disk; None when it is missing or
/// not UTF-8 (damaged). J2-W9B.
pub fn read_text(path: &Path) -> Option<String> {
    String::from_utf8(fs::read(path).ok()?).ok()
}

/// `store.module_file_in(path)`: `<device folder>/module.json`.
pub fn module_file_in(dir: &Path) -> PathBuf {
    dir.join(MODULE_FILE)
}

/// `store.device_photo_path(folder)`.
pub fn device_photo_path(folder: &Path) -> PathBuf {
    folder.join(PICTURES).join(DEVICE_PHOTO)
}

/// `store.write_device_photo(folder, png)`: the one writer of a device folder's
/// `pictures/device-photo.png` (07 G8): the background picture maker (through
/// [`PictureWorld::write_device_photo`]) and a Device Pack import both write it here. Atomic;
/// no History step (it is made from the module file, which History keeps).
pub fn write_device_photo_file(
    store: &ModuleStore,
    folder: &Path,
    png: &[u8],
) -> Result<(), WriteError> {
    let path = device_photo_path(folder);
    module_file_io::write_bytes(&path, png, store.clock())?;
    store.hooks().trace(
        "SAVE",
        "Module files",
        "write_device_photo",
        &path,
        "written",
    );
    Ok(())
}

/// `store._key_view`: the value without the screen-only keys, at every depth.
fn key_view(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| {
                    !matches!(k.as_str(), "srcUrl" | "lookUrl" | "selected") && !k.starts_with('_')
                })
                .map(|(k, v)| (k.clone(), key_view(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(key_view).collect()),
        other => other.clone(),
    }
}

/// `store.visible_background(doc)`: the background nodes a composite draws, in order.
fn visible_background(doc: &Value) -> Vec<Value> {
    doc.get("nodes")
        .and_then(Value::as_array)
        .map(|nodes| {
            nodes
                .iter()
                .filter(|n| {
                    n.get("plane").and_then(Value::as_str) == Some("background")
                        && !truthy(n.get("hidden"))
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// `str(value or "")`.
fn text_or_empty(value: Option<&Value>) -> String {
    match value {
        Some(v) if truthy(Some(v)) => value_str(v),
        _ => String::new(),
    }
}

/// `store.doc_direction(doc) == "dest"`.
fn is_destination(doc: &Value) -> bool {
    let pack = doc.get("pack").filter(|p| p.is_object());
    let device = text_or_empty(doc.get("device"));
    let named = if device.is_empty() {
        text_or_empty(pack.and_then(|p| p.get("exportedName")))
    } else {
        device
    };
    if is_output_name(&named) {
        return true;
    }
    text_or_empty(doc.get("direction")).trim().to_lowercase() == "dest"
}

fn io_err(path: &Path, error: io::Error, style: OsStyle) -> WriteError {
    WriteError {
        text: os_error_text(&error, &py_path_text(path), style),
        error,
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, WriteError> {
    fs::read(path).map_err(|e| io_err(path, e, OsStyle::Errno))
}

fn remove_tree(path: &Path) -> Result<(), WriteError> {
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|e| io_err(path, e, OsStyle::WinError))?;
    }
    Ok(())
}

/// `Path.resolve()` that works for a path that doesn't exist yet.
fn resolve(path: &Path) -> PathBuf {
    let mut tail = Vec::new();
    let mut current = path.to_path_buf();
    loop {
        if let Ok(found) = fs::canonicalize(&current) {
            let mut out = found;
            for part in tail.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (current.file_name().map(ToOwned::to_owned), current.parent()) {
            (Some(name), Some(parent)) => {
                tail.push(name);
                current = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

fn lower_parts(path: &Path) -> Vec<String> {
    path.components()
        .map(|c: Component| c.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

fn src_bytes(src: &PictureSrc) -> Result<Vec<u8>, WriteError> {
    match src {
        PictureSrc::Bytes(data) => Ok(data.clone()),
        PictureSrc::Path(path) => read_file(path),
    }
}

/// The bytes of a picture a user chose: a file is judged by its content (its header must be
/// one of the picture types the store keeps), not by its name (32). Bytes the program made
/// itself (an Undo putting a picture back) are taken as they are.
fn picture_bytes(src: &PictureSrc) -> Result<Vec<u8>, WriteError> {
    let data = src_bytes(src)?;
    if matches!(src, PictureSrc::Path(_)) && size_of(&data[..data.len().min(1 << 20)]).is_none() {
        return Err(not_a_picture());
    }
    Ok(data)
}

fn not_a_picture() -> WriteError {
    WriteError {
        error: io::Error::new(io::ErrorKind::InvalidData, NOT_A_PICTURE),
        text: NOT_A_PICTURE.to_owned(),
    }
}

/// "" when the file is a picture, else why not (the words the window shows). Reads only
/// the header.
pub fn picture_refusal(path: &Path) -> String {
    match probe::HeaderProbe.size(path) {
        Some(_) => String::new(),
        None => NOT_A_PICTURE.to_owned(),
    }
}

/// `sorted(folder.iterdir())`: by name, case ignored (Windows paths).
fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .map(|e| e.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    found.sort_by_key(|p| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    found
}

// ---- the world the functions run in -----------------------------------------------------

/// The store's pictures and edits, over the one writer ([`ModuleStore`]) and what the app
/// knows ([`StoreEnv`]: the connected devices, the picture header reader, the log).
pub struct PictureWorld<'a> {
    store: &'a ModuleStore,
    folder: &'a Path,
    env: &'a dyn StoreEnv,
    ctx: DeviceContext,
}

impl<'a> PictureWorld<'a> {
    /// `folder` is the modules folder (`store.folder()`).
    pub fn new(store: &'a ModuleStore, folder: &'a Path, env: &'a dyn StoreEnv) -> Self {
        Self {
            store,
            folder,
            env,
            ctx: env.devices(),
        }
    }

    /// `store.device_dir(name, guid)`.
    pub fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        module_folders::device_dir(self.folder, &self.ctx, name, guid)
    }

    /// The device's id key, which the edit mark is kept by: a rename during the edit leaves it
    /// as it was (the folder path changes).
    fn edit_key(&self, name: &str, guid: &str) -> String {
        self.ctx.id_key(name, &self.ctx.lookup_guid(name, guid))
    }

    /// `store.pictures_dir(name, guid)`.
    pub fn pictures_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.device_dir(name, guid).join(PICTURES)
    }

    /// `store.edit_temp_dir(name, guid, owner)`.
    pub fn edit_temp_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf {
        module_folders::edit_temp_dir(self.folder, &self.ctx, name, guid, owner)
    }

    /// `store.staged_dir(name, guid, owner)`: the edit's `added/` folder.
    pub fn staged_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf {
        self.edit_temp_dir(name, guid, owner).join("added")
    }

    fn ensure_device_dir(&self, name: &str, guid: &str) -> Result<PathBuf, WriteError> {
        module_folders::ensure_device_dir(self.store, self.folder, &self.ctx, name, guid)
    }

    fn read_path(&self, path: &Path) -> Doc {
        read_doc(path, self.env)
    }

    /// `store.module_files()`: `<folder>/module.json` of every device folder that has one,
    /// by folder name (reserved folders left out).
    pub fn module_files(&self) -> Vec<PathBuf> {
        modules::read_folders(self.folder)
            .into_iter()
            .map(|f| f.path.join(MODULE_FILE))
            .filter(|p| p.is_file())
            .collect()
    }

    /// `store.device_dirs()`.
    pub fn device_dirs(&self) -> Vec<(String, PathBuf)> {
        modules::device_dirs(&modules::read_folders(self.folder))
    }

    /// `store.is_inside(path)`: `path` is in the modules folder (or below it).
    pub fn is_inside(&self, path: &Path) -> bool {
        let base = lower_parts(&resolve(self.folder));
        let found = lower_parts(&resolve(path));
        found.len() >= base.len() && found[..base.len()] == base[..]
    }

    /// The device is not an output or the Logical Device (`store._kind`).
    fn is_input(&self, name: &str, guid: &str) -> bool {
        can_kind(Can::DevicePhoto, self.ctx.device_kind(guid, name))
    }

    /// `store.makes_device_photo(doc, folder)`: input modules only (07 S157).
    pub fn makes_device_photo(&self, doc: Option<&Value>, folder: Option<&Path>) -> bool {
        if let Some(doc) = doc.filter(|d| d.is_object()) {
            if is_destination(doc) {
                return false;
            }
            let device = text_or_empty(doc.get("device"));
            let name = if device.is_empty() {
                text_or_empty(doc.get("boundName"))
            } else {
                device
            };
            if !self.is_input(&name, &text_or_empty(doc.get("boundGuidLocal"))) {
                return false;
            }
        }
        if let Some(folder) = folder {
            let held = modules::read_json_quiet(&folder.join(ID_FILE));
            let key = text_or_empty(held.get("id")).trim().to_owned();
            let named_only = key.to_lowercase().starts_with("name:");
            let guid = if named_only { "" } else { key.as_str() };
            let name = text_or_empty(held.get("name"));
            if named_only && is_output_name(&key.chars().skip(5).collect::<String>()) {
                return false;
            }
            if (!key.is_empty() || !name.is_empty()) && !self.is_input(&name, guid) {
                return false;
            }
        }
        true
    }

    /// `store.named_refs(doc)`: the pictures a module document names, as stored.
    pub fn named_refs(&self, doc: &Value) -> BTreeSet<String> {
        device_zip::named_refs_with(doc, &|d| self.makes_device_photo(Some(d), None))
    }

    // ---- pictures ----

    /// `store._before_picture_change(path)`: History keeps the pictures a device folder's
    /// module file names before one of them is replaced or removed.
    fn before_picture_change(&self, path: &Path) {
        let in_pictures = path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n.to_string_lossy() == PICTURES);
        if !in_pictures || !self.is_inside(path) {
            return;
        }
        self.store
            .history()
            .before_change(&module_file_in(&dir_of_picture(path)));
    }

    /// `store.put_picture_at(dest, src)`: writes one picture (atomic), keeping the pictures
    /// its module file names for History first.
    pub fn put_picture_at(&self, dest: &Path, src: &PictureSrc) -> Result<(), WriteError> {
        let data = src_bytes(src)?;
        self.before_picture_change(dest);
        module_file_io::write_bytes(dest, &data, self.store.clock())
    }

    /// `store.put_picture(name, guid, src, as_name)`: writes a picture into the device's
    /// `pictures/` as `as_name`; its reference for the module file.
    pub fn put_picture(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        as_name: &str,
    ) -> Result<String, WriteError> {
        let src = &PictureSrc::Bytes(picture_bytes(src)?);
        let base = self.ensure_device_dir(name, guid)?;
        let mut file = path_name(as_name);
        if reserved(&file) {
            // The device's background picture's name is never a user picture's (07 S157).
            let (stem, ext) = stem_suffix(&file);
            let mut number = 1;
            while base
                .join(PICTURES)
                .join(format!("{stem}_{number}{ext}"))
                .exists()
            {
                number += 1;
            }
            file = format!("{stem}_{number}{ext}");
        }
        self.put_picture_at(&base.join(PICTURES).join(&file), src)?;
        Ok(picture_ref(&file))
    }

    /// `store.remove_picture_files(paths)`: deletes picture files (History keeps the
    /// pictures their module file names first). Stops at the first one that can't go.
    pub fn remove_picture_files(&self, paths: &[PathBuf]) -> Result<(), WriteError> {
        for path in paths {
            self.before_picture_change(path);
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(io_err(path, e, OsStyle::WinError)),
            }
        }
        Ok(())
    }

    /// Deletes one picture, trying again for up to a second while Windows refuses it: the card's
    /// picture is read on another thread just after a change shows it (03 #42; the same wait as
    /// the Undo path's `remove_pictures_soon`). Waits on the store's clock.
    fn remove_picture_file_soon(&self, path: &Path) -> Result<(), WriteError> {
        let clock = self.store.clock();
        let deadline = clock.monotonic() + PICTURE_DELETE_WAIT;
        loop {
            match self.remove_picture_files(&[path.to_path_buf()]) {
                Ok(()) => return Ok(()),
                Err(error) if clock.monotonic() > deadline => return Err(error),
                Err(_) => clock.sleep(PICTURE_DELETE_STEP),
            }
        }
    }

    /// `store.picture_size(folder, ref)`: a picture's size in pixels from its header;
    /// `(0, 0)` when it can't be found or read.
    pub fn picture_size(&self, folder: Option<&Path>, reference: &str) -> (i64, i64) {
        let Some(folder) = folder.filter(|_| !reference.trim().is_empty()) else {
            return (0, 0);
        };
        let Some(found) = find_picture(folder, reference, None) else {
            return (0, 0);
        };
        match self.env.picture_probe().size(&found) {
            Some((w, h)) if w > 0 && h > 0 => (i64::from(w), i64::from(h)),
            _ => (0, 0),
        }
    }

    /// `store.background_key(doc, folder)`: which background the device's background picture
    /// shows: "" with no visible background (or for a device that gets none), else a hash of
    /// the render version, the visible background nodes and the byte size of each picture
    /// they name (-1 when missing).
    pub fn background_key(&self, doc: &Value, folder: Option<&Path>) -> String {
        let nodes = visible_background(doc);
        if nodes.is_empty() || !self.makes_device_photo(Some(doc), folder) {
            return String::new();
        }
        let nodes = Value::Array(nodes);
        let layer = device_zip::named_refs_with(&serde_json::json!({ "nodes": nodes }), &|_| false);
        let sizes: BTreeMap<String, i64> = layer
            .into_iter()
            .map(|reference| {
                let size = folder
                    .and_then(|f| find_picture(f, &reference, None))
                    .and_then(|p| fs::metadata(p).ok())
                    .map_or(-1, |m| m.len() as i64);
                (reference, size)
            })
            .collect();
        fingerprint::background_key(RENDER_VERSION, &key_view(&nodes), &sizes)
    }

    /// `store.device_photo_key(folder)`: the key in the folder's background picture (its
    /// header only); "" when it is missing or unreadable.
    pub fn device_photo_key(&self, folder: &Path) -> String {
        let path = device_photo_path(folder);
        if !path.is_file() {
            return String::new();
        }
        self.env.picture_probe().text(&path, DEVICE_PHOTO_KEY)
    }

    /// `store.device_photo_current(folder, doc)`.
    pub fn device_photo_current(&self, folder: &Path, doc: Option<&Value>) -> bool {
        let own;
        let doc = match doc {
            Some(d) => d,
            None => {
                own = Value::Object(self.read_path(&module_file_in(folder)));
                &own
            }
        };
        let key = self.background_key(doc, Some(folder));
        !key.is_empty() && self.device_photo_key(folder) == key
    }

    /// `store.write_device_photo(folder, png)`: [`write_device_photo_file`].
    pub fn write_device_photo(&self, folder: &Path, png: &[u8]) -> Result<(), WriteError> {
        write_device_photo_file(self.store, folder, png)
    }

    /// `store.remove_device_photo(folder)`: a file that can't go is logged and left.
    pub fn remove_device_photo(&self, folder: &Path) {
        let path = device_photo_path(folder);
        if !path.is_file() {
            return;
        }
        if let Err(error) = fs::remove_file(&path) {
            let text = os_error_text(&error, &py_path_text(&path), OsStyle::WinError);
            self.store.hooks().warn(&format!(
                "Background image {} could not be removed: {text}",
                py_path_text(&path)
            ));
            return;
        }
        self.store.hooks().trace(
            "SAVE",
            "Module files",
            "remove_device_photo",
            &path,
            "removed",
        );
    }

    /// `store.remove_unused_pictures(name, guid, used_refs)`: removes the files in the
    /// device's `pictures/` that nothing names (07 S106): `used_refs`, or (None) the pictures
    /// `module.json` and `recovery.json` name. Nothing is removed while either is damaged.
    pub fn remove_unused_pictures(
        &self,
        name: &str,
        guid: &str,
        used_refs: Option<&[String]>,
    ) -> Vec<PathBuf> {
        let base = self.device_dir(name, guid);
        // A mapping editor edit of the device is open: Undo after its Save may need a picture
        // the map no longer names, so they go when the edit ends (07 S106).
        if self.store.map_edit_open(&self.edit_key(name, guid)) {
            return Vec::new();
        }
        let pictures = base.join(PICTURES);
        if !pictures.is_dir() {
            return Vec::new();
        }
        let used: Vec<String> = match used_refs {
            Some(refs) => refs.to_vec(),
            None => {
                let main = module_file_in(&base);
                let recovery = base.join(RECOVERY_FILE);
                if !module_file_io::damage_reason(&main).is_empty()
                    || !module_file_io::damage_reason(&recovery).is_empty()
                {
                    return Vec::new();
                }
                let mut refs = self.named_refs(&Value::Object(self.read_path(&main)));
                refs.extend(self.named_refs(&Value::Object(self.read_path(&recovery))));
                refs.into_iter().collect()
            }
        };
        let keep = names_of(&used);
        let unused: Vec<PathBuf> = sorted_entries(&pictures)
            .into_iter()
            .filter(|p| p.is_file())
            .filter(|p| {
                !keep.contains(&casefold(
                    &p.file_name().unwrap_or_default().to_string_lossy(),
                ))
            })
            .collect();
        let mut removed = Vec::new();
        for path in unused {
            if self.remove_picture_file_soon(&path).is_err() {
                self.store.hooks().warn(&format!(
                    "Unused image {} could not be removed",
                    py_path_text(&path)
                ));
                continue;
            }
            self.store.hooks().trace(
                "SAVE",
                "Module files",
                "remove_unused_pictures",
                &path,
                "removed",
            );
            removed.push(path);
        }
        removed
    }

    /// `store._copy_into(src_dir, refs, dest, also)`: copies the pictures `refs` name (in
    /// device folder `src_dir`) into the folder `dest`; `{old ref: new ref}`. A missing
    /// picture is left out.
    fn copy_into(
        &self,
        src_dir: &Path,
        refs: &[String],
        dest: &Path,
        also: &[PathBuf],
    ) -> Result<BTreeMap<String, String>, WriteError> {
        let mut moved = BTreeMap::new();
        let sorted: BTreeSet<&String> = refs.iter().filter(|r| !r.trim().is_empty()).collect();
        for reference in sorted {
            if normal_ref(reference) == picture_ref(DEVICE_PHOTO) {
                // Made from the destination's own background (07 S157).
                continue;
            }
            let Some(src) = find_picture(src_dir, reference, None) else {
                continue;
            };
            let Ok(data) = fs::read(&src) else {
                continue;
            };
            let file = src
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = crate::device_pack::safe_picture_name(&file, &file);
            let mut places = vec![dest.to_path_buf()];
            places.extend(also.iter().cloned());
            let (name, same) = free_picture_name(&name, &data, &places, true);
            if !same {
                self.put_picture_at(&dest.join(&name), &PictureSrc::Bytes(data))?;
            }
            moved.insert(reference.clone(), picture_ref(&name));
        }
        Ok(moved)
    }

    /// `store.copy_pictures(src_dir, refs, dest_dir)`: copies the pictures `refs` name from
    /// device folder `src_dir` into device folder `dest_dir`'s `pictures/`.
    pub fn copy_pictures(
        &self,
        src_dir: &Path,
        refs: &[String],
        dest_dir: &Path,
    ) -> Result<BTreeMap<String, String>, WriteError> {
        self.copy_into(src_dir, refs, &dest_dir.join(PICTURES), &[])
    }

    // ---- an edit's temporary folder (07 S26 S36 S40 S62 S107 S109) ----

    fn state(path: &Path) -> String {
        text_or_empty(modules::read_json_quiet(&path.join(STATE_FILE)).get("phase"))
    }

    fn set_state(&self, path: &Path, phase: &str) -> Result<(), WriteError> {
        let text = format!("{{\"phase\": \"{phase}\"}}\n");
        module_file_io::write_bytes(&path.join(STATE_FILE), text.as_bytes(), self.store.clock())
    }

    fn copy_file(src: &Path, dest: &Path) -> Result<(), WriteError> {
        fs::copy(src, dest)
            .map(|_| ())
            .map_err(|e| io_err(src, e, OsStyle::Errno))
    }

    /// `store.begin_edit(name, guid, owner)`: a fresh temporary folder with a copy of
    /// `module.json` and the pictures it names as they are now (`start/`).
    pub fn begin_edit(&self, name: &str, guid: &str, owner: &str) -> Result<PathBuf, WriteError> {
        let temp = self.edit_temp_dir(name, guid, owner);
        remove_tree(&temp)?;
        let start = temp.join("start");
        for dir in [temp.join("added"), start.clone()] {
            fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e, OsStyle::WinError))?;
        }
        let base = self.device_dir(name, guid);
        let main = module_file_in(&base);
        if main.is_file() {
            Self::copy_file(&main, &start.join(MODULE_FILE))?;
            for reference in self.named_refs(&Value::Object(self.read_path(&main))) {
                let Some(src) = find_picture(&base, &reference, None) else {
                    continue;
                };
                let in_pictures = src
                    .parent()
                    .is_some_and(|p| lower_parts(p) == lower_parts(&base.join(PICTURES)));
                if in_pictures {
                    let dir = start.join(PICTURES);
                    fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e, OsStyle::WinError))?;
                    Self::copy_file(&src, &dir.join(src.file_name().unwrap_or_default()))?;
                }
            }
        }
        self.set_state(&temp, "editing")?;
        if owner.is_empty() {
            self.store.set_map_edit(&self.edit_key(name, guid), true);
        }
        Ok(temp)
    }

    fn staging(&self, name: &str, guid: &str, owner: &str) -> Result<PathBuf, WriteError> {
        let temp = self.edit_temp_dir(name, guid, owner);
        if !temp.join(STATE_FILE).is_file() {
            self.begin_edit(name, guid, owner)?;
        }
        let added = temp.join("added");
        fs::create_dir_all(&added).map_err(|e| io_err(&added, e, OsStyle::WinError))?;
        Ok(added)
    }

    /// `store.stage_picture(name, guid, src, as_name, owner)`: keeps a picture added during an
    /// edit in its `added/` folder (the device's `pictures/` are not touched until Save). Its
    /// reference: a name another picture of the device already has gets `_<n>` (one added
    /// earlier in the edit too, even with the same bytes).
    pub fn stage_picture(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        as_name: &str,
        owner: &str,
    ) -> Result<String, WriteError> {
        let data = picture_bytes(src)?;
        let added = self.staging(name, guid, owner)?;
        let safe = crate::device_pack::safe_picture_name(as_name, "image.jpg");
        let pictures = self.pictures_dir(name, guid);
        let (safe, same) = free_picture_name(&safe, &data, &[added.clone(), pictures], false);
        if !same {
            module_file_io::write_bytes(&added.join(&safe), &data, self.store.clock())?;
        }
        Ok(picture_ref(&safe))
    }

    /// `store.stage_copied(name, guid, src_dir, refs, owner)`: `copy_pictures` into an edit.
    pub fn stage_copied(
        &self,
        name: &str,
        guid: &str,
        src_dir: &Path,
        refs: &[String],
        owner: &str,
    ) -> Result<BTreeMap<String, String>, WriteError> {
        let added = self.staging(name, guid, owner)?;
        self.copy_into(src_dir, refs, &added, &[self.pictures_dir(name, guid)])
    }

    fn back_to_editing(&self, temp: &Path) {
        if self.set_state(temp, "editing").is_err() {
            self.store.hooks().warn(&format!(
                "Edit folder {} could not be marked",
                py_path_text(temp)
            ));
        }
    }

    /// `store.commit_edit(name, guid, change, owner, who)`: Save: the added pictures go into
    /// the device's `pictures/`, `change(doc)` is written into `module.json`, the pictures
    /// nothing names are removed (S106) and the temporary folder goes. The error text, or "".
    /// A failed write keeps the edit (phase "editing") so Save can be tried again. `Err` is
    /// what Python let through as an `OSError` (the edit folder could not be made).
    pub fn commit_edit(
        &self,
        name: &str,
        guid: &str,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        owner: &str,
        who: &str,
    ) -> Result<String, WriteError> {
        self.commit_edit_with(name, guid, change, owner, who, true)
    }

    /// `commit_edit` that leaves the pictures nothing names: the Device Mapping Editor's Save
    /// does not end its edit, and they go when it does (07 S106).
    pub fn commit_edit_keeping_pictures(
        &self,
        name: &str,
        guid: &str,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        owner: &str,
        who: &str,
    ) -> Result<String, WriteError> {
        self.commit_edit_with(name, guid, change, owner, who, false)
    }

    fn commit_edit_with(
        &self,
        name: &str,
        guid: &str,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        owner: &str,
        who: &str,
        remove_unused: bool,
    ) -> Result<String, WriteError> {
        let temp = self.edit_temp_dir(name, guid, owner);
        if !temp.join(STATE_FILE).is_file() {
            self.begin_edit(name, guid, owner)?;
        }
        let base = match self.ensure_device_dir(name, guid) {
            Ok(base) => base,
            Err(e) => return Ok(format!("The images couldn't be saved. {}", e.text)),
        };
        let path = module_file_in(&base);
        if !module_file_io::damage_reason(&path).is_empty() {
            // A damaged file refuses the Save before any picture moves (07 S12): the store
            // reports the refusal and writes nothing; the edit stays.
            let _ = self.store.update_path(&path, |doc| change(doc), who, true);
            self.back_to_editing(&temp);
            return Ok("The module file is damaged, so the change wasn't saved.".to_owned());
        }
        let moved = (|| -> Result<(), WriteError> {
            self.set_state(&temp, "committing")?;
            let added = temp.join("added");
            if added.is_dir() {
                for picture in sorted_entries(&added) {
                    let dest = base
                        .join(PICTURES)
                        .join(picture.file_name().unwrap_or_default());
                    if dest.is_file() && !same_bytes(&dest, &picture) {
                        self.store.hooks().warn(&format!(
                            "Image {} not replaced by the edit's copy",
                            py_path_text(&dest)
                        ));
                        continue;
                    }
                    if !dest.is_file() {
                        self.put_picture_at(&dest, &PictureSrc::Path(picture))?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = moved {
            self.back_to_editing(&temp);
            return Ok(format!("The images couldn't be saved. {}", e.text));
        }
        if let Err(e) = self.store.update_path(&path, |doc| change(doc), who, true) {
            self.back_to_editing(&temp);
            self.remove_unused_pictures(name, guid, None);
            return Ok(format!("The module file couldn't be saved. {}", e.text));
        }
        // The Save is done: drop state.json first, so a folder that can't be removed (a
        // picture still open) is a finished edit, never a Save to undo or an edit to add to
        // (07 G32).
        match fs::remove_file(temp.join(STATE_FILE)) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => self.store.hooks().warn(&format!(
                "Edit folder {} could not be marked finished",
                py_path_text(&temp)
            )),
        }
        if remove_unused {
            // This Save ends the edit: the mark goes, then the clean-up.
            if owner.is_empty() {
                self.store.set_map_edit(&self.edit_key(name, guid), false);
            }
            self.remove_unused_pictures(name, guid, None);
        }
        if remove_tree(&temp).is_err() {
            self.store.hooks().warn(&format!(
                "Edit folder {} could not be removed",
                py_path_text(&temp)
            ));
        }
        Ok(String::new())
    }

    /// `store.cancel_edit(name, guid, owner)`: the temporary folder goes; the device's folder
    /// was never touched.
    pub fn cancel_edit(&self, name: &str, guid: &str, owner: &str) {
        if owner.is_empty() {
            self.store.set_map_edit(&self.edit_key(name, guid), false);
        }
        let temp = self.edit_temp_dir(name, guid, owner);
        if remove_tree(&temp).is_err() {
            self.store.hooks().warn(&format!(
                "Edit folder {} could not be removed",
                py_path_text(&temp)
            ));
        }
    }

    /// `store.recover_edit(name, guid, owner)`: after a crash: an edit with a recovery copy
    /// waiting is kept ("kept"); an edit without one is dropped ("dropped"); a Save that
    /// stopped part way puts `start/` back ("restored"). "" when there was no edit; "error"
    /// when it could not be put back.
    pub fn recover_edit(&self, name: &str, guid: &str, owner: &str) -> String {
        let temp = self.edit_temp_dir(name, guid, owner);
        if !temp.is_dir() {
            return String::new();
        }
        let phase = Self::state(&temp);
        let base = self.device_dir(name, guid);
        if phase == "editing" && base.join(RECOVERY_FILE).is_file() {
            return "kept".to_owned();
        }
        if phase == "committing" {
            if self.put_back(&temp, &base).is_err() {
                self.store
                    .hooks()
                    .error(&format!("Edit of {name} could not be put back"));
                return "error".to_owned();
            }
            // The recovered edit is over: its mark goes, then the clean-up.
            if owner.is_empty() {
                self.store.set_map_edit(&self.edit_key(name, guid), false);
            }
            self.remove_unused_pictures(name, guid, None);
            self.cancel_edit(name, guid, owner);
            return "restored".to_owned();
        }
        self.cancel_edit(name, guid, owner);
        "dropped".to_owned()
    }

    fn put_back(&self, temp: &Path, base: &Path) -> Result<(), WriteError> {
        let start = temp.join("start");
        let pictures = start.join(PICTURES);
        if pictures.is_dir() {
            for path in sorted_entries(&pictures) {
                let dest = base
                    .join(PICTURES)
                    .join(path.file_name().unwrap_or_default());
                if !dest.is_file() || !same_bytes(&dest, &path) {
                    self.put_picture_at(&dest, &PictureSrc::Path(path))?;
                }
            }
        }
        let main = module_file_in(base);
        let saved = start.join(MODULE_FILE);
        let who = "Device Mapping Editor";
        if saved.is_file() {
            let data = read_file(&saved)?;
            match self.store.replace(&main, &data, who, true) {
                Ok(()) => {}
                Err(ReplaceError::Io(e)) => return Err(e),
                Err(ReplaceError::Damaged(d)) => {
                    return Err(WriteError {
                        text: d.value(),
                        error: io::Error::other(d.value()),
                    })
                }
            }
        } else if main.is_file() {
            self.store
                .delete_path(&main, who)
                .map_err(|e| io_err(&main, e, OsStyle::WinError))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
