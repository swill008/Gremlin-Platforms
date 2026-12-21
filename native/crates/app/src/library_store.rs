// SPDX-License-Identifier: GPL-3.0-only

//! J1 RUST-LIBRARY-PROFILE-OPS: the module-store side of the Device Library, over the
//! module folders and the module store's one writer. [`LibraryStore`] implements the ports
//! the Library's Copy, Restore and Swap, the Device Pack import and the `.gmap` build use:
//! `PackStore`, `PackWorld`, `StickPort`, `SwapStore`, `GmapEnv` (with `WireEnv`) and
//! `LibraryEnv`. Each method is the Rust twin of the Python function its doc comment names
//! (`gremlin/modules/store.py`, `device_class.py`, `device_zip.py`, `device_library.py`,
//! `library_copy.py`, `library_swap.py`).
//!
//! Over: `core::module_folders` and `core::modules` (where a device's folder is),
//! `core::store_host::StoreHost` (every write: History, `device.json`, the burst notice) and
//! [`Outside`], the things the module store reads from the rest of the program: the device
//! list, the open profile's devices, the aliases, the drivers' state, the Logical Device and
//! OSC. The program supplies those through one seam; the
//! module-store rules are all here.

mod env;
mod gmap;
mod import;
mod pack;
mod pictures;
mod stick_swap;

#[cfg(any(feature = "qt", test))]
pub(crate) use env::EnvOf;
pub(crate) use pictures::find_picture;

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::device_pack::{
    self, KnownDevice, LiveDevice, OscIdent, PackStore, PackWorld, Pictures, WHO,
};
use gremlin_core::device_zip::{
    self, GmapEnv, Members, ModuleSource, OscResolved, OscTargetInfo, OutputModule, WireEnv,
};
use gremlin_core::event::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_VIRTUAL};
use gremlin_core::fingerprint;
use gremlin_core::health::DeviceRef;
use gremlin_core::library::{InternalInput, LibraryEnv, SetUp};
use gremlin_core::library_build::as_uri;
use gremlin_core::library_copy::StickPort;
use gremlin_core::library_swap::SwapStore;
use gremlin_core::module_file_io::{self, ModuleFileDamaged};
use gremlin_core::module_folders;
use gremlin_core::module_store::doc_bytes;
use gremlin_core::modules::{
    self, folder_name_for, guid_key, is_output_name, stored_guid_key, DeviceContext, KnownControls,
    MODULE_FILE, RESERVED, UUID_OSC,
};
use gremlin_core::os_errors::{os_strerror, OsStyle};
use gremlin_core::owners::{Doc, ModuleStoreOwner};
use gremlin_core::profile_model::{normalize_uuid, Controls};
use gremlin_core::store_host::StoreHost;
use gremlin_core::sync::lock;
use serde_json::{Map, Value};

use pictures::{DEVICE_PHOTO, DEVICE_PHOTO_KEY, PICTURES, RENDER_VERSION};

/// `dill.UUID_Invalid`.
const UUID_INVALID: &str = "00000000-0000-0000-0000-000000000000";
/// The Library's own name in the activity log and History (`"Device Library"`).
const LIBRARY_WHO: &str = "Device Library";

/// A connected stick or vJoy device with its name (`device_initialization.physical_devices`
/// and `vjoy_devices`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutsideDevice {
    pub name: String,
    pub live: LiveDevice,
}

/// The local time `store.archive_stamp` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// What the module store reads from the rest of the program. One seam for what has no Rust
/// owner yet or lives in another owner (the device list, the open profile, the aliases, the
/// drivers, the Logical Device, OSC).
pub trait Outside: Send + Sync {
    /// What the folder lookup knows of the connected devices, twins and aliases.
    fn devices(&self) -> DeviceContext;
    /// `store.live_devices()`: the connected sticks and vJoy devices, with their counts.
    fn live(&self) -> Vec<OutsideDevice>;
    /// The one owner of which controls a device has (03 S151): the live list, else the device's
    /// folder. None: not plugged in and no module here. `name` may be "".
    fn known_controls(&self, guid: &str, name: &str) -> Option<KnownControls>;
    /// The open profile's device database: (name, device id) (`current_profile`).
    fn profile_devices(&self) -> Vec<(String, String)>;
    /// `device_aliases.display_name(guid, default)` ("" guid: the default).
    fn alias(&self, guid: &str, default: &str) -> String;
    /// A device's shown name by the one naming rule (02 S151); `held` is the name the profile
    /// holding the binding stored for it ("" when none).
    fn device_name(&self, guid: &str, held: &str) -> String;
    /// Sets the Home card's name; "" when done, else why it was refused.
    fn set_alias(&self, guid: &str, name: &str) -> String;
    /// `output.vjoy_allows`.
    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool;
    /// The Logical Device's and OSC's own files, and the drivers' state.
    fn world(&self) -> &dyn PackWorld;
    /// What the wires read outside the profile.
    fn wire(&self) -> &dyn WireEnv;
    /// `util.get_code_version()`.
    fn code_version(&self) -> String;
    /// `datetime.now().isoformat(timespec="seconds")`.
    fn now_iso(&self) -> String;
    /// `datetime.now()`, local time.
    fn moment(&self) -> Moment;
}

/// A device `known_devices` lists.
#[derive(Debug, Clone, PartialEq, Eq)]
struct KnownRow {
    name: String,
    guid: String,
    connected: bool,
    has_file: bool,
    file_name: String,
    label: String,
}

/// A known-device row as Python's dict.
fn row_doc(row: &KnownRow) -> Map<String, Value> {
    let mut d = Map::new();
    d.insert("name".into(), row.name.clone().into());
    d.insert("guid".into(), row.guid.clone().into());
    d.insert("connected".into(), row.connected.into());
    d.insert("hasFile".into(), row.has_file.into());
    d.insert("fileName".into(), row.file_name.clone().into());
    if !row.label.is_empty() {
        d.insert("label".into(), row.label.clone().into());
    }
    d
}

/// The name a connected device has in module files, lists and cards: "vJoy N" for a vJoy
/// device (the driver calls each one "vJoy Device"), else the device's own.
fn store_name(dev: &OutsideDevice) -> String {
    if dev.live.is_virtual && dev.live.vjoy_id > 0 {
        format!("vJoy {}", dev.live.vjoy_id)
    } else {
        dev.name.clone()
    }
}

/// `" ".join(text.split())`.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `store.guid_text`.
fn guid_text(raw: &str) -> String {
    let text = raw.trim();
    if matches!(text.to_lowercase().as_str(), "" | "none") {
        String::new()
    } else {
        text.to_owned()
    }
}

/// The kind a device has by its id key and names (`device_class.device_kind` with a module:
/// the file's names also count in file-name form).
fn kind_of(ctx: &DeviceContext, guid: &str, name: &str) -> &'static str {
    ctx.device_kind(guid, name)
}

fn is_output_kind(kind: &str) -> bool {
    matches!(kind, "xbox" | "vjoy")
}

fn is_input_kind(kind: &str) -> bool {
    matches!(kind, "keyboard" | "osc" | "logical_device")
}

/// `device_class.can("copy" | "swap" | "calibrate", ...)`: external devices only.
fn can_copy(ctx: &DeviceContext, guid: &str, name: &str) -> bool {
    kind_of(ctx, guid, name).is_empty()
}

fn io_of(error: module_file_io::WriteError) -> io::Error {
    error.error
}

/// A path's module-file test (`history_modules.is_module_file`): `<modules>/<folder>/
/// module.json`, the folder not a reserved one.
pub(crate) fn is_module_file_in(folder: &Path, path: &Path) -> bool {
    if path
        .file_name()
        .is_none_or(|n| n.to_string_lossy() != MODULE_FILE)
    {
        return false;
    }
    let Some(device) = path.parent() else {
        return false;
    };
    let Some(modules) = device.parent() else {
        return false;
    };
    let reserved = device
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    resolve(modules) == resolve(folder) && !RESERVED.contains(&reserved.as_str())
}

fn resolve(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The start of the pack preview's temporary folder names (`stage_images`:
/// `gremlin-pack-<process id>-<n>` in the temp folder).
const PACK_TEMP: &str = "gremlin-pack-";
/// At most this many old pack folders are removed at one start.
const PACK_TEMP_LIMIT: usize = 64;

/// Removes the pack preview folders in `temp` that a program which has ended left behind (it
/// was killed or crashed before its Drop removed them): only folders named
/// `gremlin-pack-<pid>-<n>` whose process id is not this program's and that `alive` says is
/// gone; never a link; at most [`PACK_TEMP_LIMIT`]. The number removed (08 "Pack preview
/// pictures").
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program's start-up calls it (feature qt)")
)]
pub(crate) fn remove_stale_pack_folders(temp: &Path, alive: &dyn Fn(u32) -> bool) -> usize {
    let Ok(entries) = fs::read_dir(temp) else {
        return 0;
    };
    let me = std::process::id();
    let mut removed = 0;
    for entry in entries.flatten() {
        if removed >= PACK_TEMP_LIMIT {
            break;
        }
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(pack_folder_pid) else {
            continue;
        };
        if pid == me || alive(pid) {
            continue;
        }
        // The entry's own type: a link to a folder is not a folder here.
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if fs::remove_dir_all(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// The process id in a pack folder's name `gremlin-pack-<pid>-<n>` (both whole numbers);
/// None for any other name.
fn pack_folder_pid(name: &str) -> Option<u32> {
    let (pid, n) = name.strip_prefix(PACK_TEMP)?.split_once('-')?;
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(pid) || !digits(n) {
        return None;
    }
    pid.parse().ok()
}

/// The module store's port set over the module folders.
pub struct LibraryStore {
    folder: PathBuf,
    host: Arc<StoreHost>,
    outside: Arc<dyn Outside>,
    /// `device_pack._preview_dir`: the folder the last import window's pictures went to.
    preview: Mutex<Option<PathBuf>>,
    /// The program's folder, for the images it ships (set once at the start).
    install_root: std::sync::OnceLock<PathBuf>,
}

impl Drop for LibraryStore {
    fn drop(&mut self) {
        self.drop_preview();
    }
}

impl LibraryStore {
    /// `folder` is the modules folder (`store.folder()`).
    #[cfg(any(feature = "qt", test))]
    pub fn new(folder: PathBuf, host: Arc<StoreHost>, outside: Arc<dyn Outside>) -> Self {
        Self {
            folder,
            host,
            outside,
            preview: Mutex::new(None),
            install_root: std::sync::OnceLock::new(),
        }
    }

    #[cfg(feature = "qt")]
    pub fn set_install_root(&self, root: PathBuf) {
        let _ = self.install_root.set(root);
    }

    /// `device_pack.drop_preview`.
    pub fn drop_preview(&self) {
        let dir = lock(&self.preview).take();
        if let Some(dir) = dir {
            let _ = fs::remove_dir_all(dir);
        }
    }

    fn ctx(&self) -> DeviceContext {
        self.outside.devices()
    }

    /// `store.device_dir(name, guid)`.
    fn dir_for(&self, name: &str, guid: &str) -> PathBuf {
        module_folders::device_dir(&self.folder, &self.ctx(), name, guid)
    }

    /// The device's whole control list when it isn't plugged in and the owner knows all of it
    /// (03 S151); None when only the ticked controls are known, or nothing is.
    pub(crate) fn stored_controls(&self, guid: &str) -> Option<KnownControls> {
        if guid_key(guid).is_empty() {
            return None;
        }
        self.outside
            .known_controls(guid, "")
            .filter(|known| known.complete)
    }

    /// `store.module_file(name, guid)`.
    fn file_for(&self, name: &str, guid: &str) -> PathBuf {
        self.dir_for(name, guid).join(MODULE_FILE)
    }

    /// `store.ensure_device_dir(name, guid)`.
    fn ensure(&self, name: &str, guid: &str) -> io::Result<PathBuf> {
        module_folders::ensure_device_dir(self.host.store(), &self.folder, &self.ctx(), name, guid)
            .map_err(io_of)
    }

    /// `store.read_path(path)`: `{}` when missing or damaged.
    pub(crate) fn read(&self, path: &Path) -> Doc {
        self.host.read_path(path)
    }

    fn trace(&self, function: &str, path: &Path, result: &str) {
        self.host
            .store()
            .hooks()
            .trace("SAVE", "Module files", function, path, result);
    }

    /// `store.is_inside(path)`.
    fn is_inside(&self, path: &Path) -> bool {
        resolve(path).starts_with(resolve(&self.folder))
    }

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
        let module = pictures::dir_of_picture(path).join(MODULE_FILE);
        self.host.store().history().before_change(&module);
    }

    /// `store.put_picture_at(dest, data)`: atomic, History first.
    fn put_picture_at(&self, dest: &Path, data: &[u8]) -> io::Result<()> {
        self.before_picture_change(dest);
        module_file_io::write_bytes(dest, data, self.host.store().clock()).map_err(io_of)
    }

    /// `store.remove_picture_files`.
    fn remove_picture_file(&self, path: &Path) -> io::Result<()> {
        self.before_picture_change(path);
        match fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    /// `store.replace(path, data, who, force=force)`.
    fn replace_file(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()> {
        if !force && is_module_file_in(&self.folder, path) {
            let reason = module_file_io::damage_reason(path);
            if !reason.is_empty() {
                let damaged = ModuleFileDamaged::new(path, &reason);
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    damaged.to_string(),
                ));
            }
        }
        let who = if who.is_empty() { "Module files" } else { who };
        match self.host.write_file(path, data) {
            Ok(()) => {
                self.host
                    .store()
                    .hooks()
                    .trace("SAVE", who, "replace", path, "ok");
                // Every module file replaced as a whole (Restore, Import, Undo, History
                // Restore): OSC and the Logical Device read theirs again, so their pages follow.
                self.host.store().hooks().reload_internal(path);
                Ok(())
            }
            Err(error) => {
                self.host
                    .store()
                    .hooks()
                    .trace("SAVE", who, "replace", path, "error");
                Err(error.error)
            }
        }
    }

    /// `store.write_json(path, doc, who)`.
    fn write_json(&self, path: &Path, doc: &Map<String, Value>, who: &str) -> io::Result<()> {
        let (data, text) = doc_bytes(doc);
        self.host
            .store()
            .write(path, &data, Some(&text))
            .map_err(io_of)?;
        let who = if who.is_empty() { "Module files" } else { who };
        self.host
            .store()
            .hooks()
            .trace("SAVE", who, "write", path, "ok");
        Ok(())
    }

    /// `store.module_files()`: every device's module file, by folder name.
    fn module_files(&self) -> Vec<PathBuf> {
        modules::read_folders(&self.folder)
            .into_iter()
            .map(|f| f.path.join(MODULE_FILE))
            .filter(|p| p.is_file())
            .collect()
    }

    /// `store.known_devices()`: one row per device (08 S106a), sorted by the name Home shows.
    fn known_devices(&self) -> Vec<KnownRow> {
        let ctx = self.ctx();
        let mut rows: Vec<(String, KnownRow)> = Vec::new();
        let mut touch = |name: &str, guid: &str, connected: bool, path: Option<PathBuf>| {
            let label = collapsed(name);
            let key = label.to_lowercase();
            if key.is_empty() {
                return;
            }
            let row_id = if is_output_name(&label) {
                String::new()
            } else {
                stored_guid_key(guid)
            };
            // A folder a device above already uses is that device's, whatever id it holds (a
            // stick that came back with a new id takes its old folder, 03 S109).
            if let Some(folder) = path.as_deref().map(dir_name) {
                if rows
                    .iter()
                    .any(|(_, r)| r.has_file && r.file_name == folder)
                {
                    return;
                }
            }
            let path = path.unwrap_or_else(|| {
                module_folders::device_dir(&self.folder, &ctx, &label, guid).join(MODULE_FILE)
            });
            let found = if !row_id.is_empty() {
                rows.iter().position(|(k, _)| *k == format!("id:{row_id}"))
            } else {
                let same: Vec<usize> = rows
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, r))| r.name.to_lowercase() == key)
                    .map(|(i, _)| i)
                    .collect();
                if same.len() > 1 {
                    return;
                }
                same.first().copied()
            };
            match found {
                None => {
                    let k = if row_id.is_empty() {
                        format!("name:{key}")
                    } else {
                        format!("id:{row_id}")
                    };
                    rows.push((
                        k,
                        KnownRow {
                            name: label,
                            guid: guid.to_owned(),
                            connected,
                            has_file: path.is_file(),
                            file_name: dir_name(&path),
                            label: String::new(),
                        },
                    ));
                }
                Some(i) => {
                    let row = &mut rows[i].1;
                    if !guid.is_empty() && row.guid.is_empty() {
                        row.guid = guid.to_owned();
                    }
                    if connected {
                        row.connected = true;
                    }
                    if path.is_file() {
                        row.has_file = true;
                    }
                }
            }
        };
        let live = self.outside.live();
        for dev in &live {
            touch(&store_name(dev), &guid_text(&dev.live.guid), true, None);
        }
        for (name, guid) in self.outside.profile_devices() {
            // A profile remembers a vJoy by the driver's name: without its number that names
            // no module, and the plugged-in one is listed above.
            if is_output_name(&name)
                && modules::plain_slug(&name).starts_with("vjoy")
                && modules::vjoy_id_from_name(&name) == 0
            {
                continue;
            }
            touch(&name, &guid_text(&guid), false, None);
        }
        for folder in modules::read_folders(&self.folder) {
            let path = folder.path.join(MODULE_FILE);
            if !path.is_file() {
                continue;
            }
            let doc = self.read(&path);
            if doc.is_empty() || doc.get("kind").and_then(Value::as_str) != Some("control.hardware")
            {
                continue;
            }
            let device = match doc.get("device") {
                Some(v) if device_zip::truthy(Some(v)) => device_text(v),
                _ => String::new(),
            };
            let named = device.trim().to_owned();
            let name = if named.is_empty() {
                dir_name(&path)
            } else {
                named
            };
            // The stick's id its folder holds: a twin is its own row (08 S106a). An output
            // module, or a folder known by its name ("name:..."), has none.
            let id = if is_output_name(&name) || folder.id.starts_with("name:") {
                String::new()
            } else {
                normalize_uuid(&folder.id)
            };
            touch(&name, &id, false, Some(path));
        }
        let mut out: Vec<KnownRow> = rows
            .into_iter()
            .map(|(_, mut row)| {
                row.label = if row.guid.is_empty() {
                    row.name.clone()
                } else {
                    ctx.home_label(&row.name, &row.guid)
                };
                row
            })
            .collect();
        // Sticks of one name that aren't plugged in have no number of their own yet: each is
        // named by its folder ("Stick (2)"), so the rows can be told apart (08 S106a).
        let labels: Vec<String> = out.iter().map(|row| row.label.clone()).collect();
        for row in &mut out {
            if row.has_file && labels.iter().filter(|l| **l == row.label).count() > 1 {
                row.label.clone_from(&row.file_name);
            }
        }
        out.sort_by(|a, b| {
            (a.label.to_lowercase(), &a.guid).cmp(&(b.label.to_lowercase(), &b.guid))
        });
        out
    }

    /// `store.known_devices()` as the rows Python's dicts are: `name`, `guid`, `connected`,
    /// `hasFile`, `fileName`, `label`.
    pub fn known_rows(&self) -> Vec<Map<String, Value>> {
        self.known_devices().iter().map(row_doc).collect()
    }

    /// `store.match_known_device(name, guid)` as its dict (`label` only for a row of
    /// `known_devices()`).
    pub fn match_row(&self, name: &str, guid: &str) -> Option<Map<String, Value>> {
        self.match_known(name, guid).map(|r| row_doc(&r))
    }

    /// `store.live_devices()`: the connected sticks and vJoy devices, with their counts (the
    /// control API's `devices` call lists them).
    #[cfg(feature = "qt")]
    pub fn live_devices_listed(&self) -> Vec<OutsideDevice> {
        self.outside.live()
    }

    /// `store.live_devices()` as (its name here, `guid_text(device.device_guid)`).
    pub fn live_names(&self) -> Vec<(String, String)> {
        self.outside
            .live()
            .into_iter()
            .map(|d| (store_name(&d), guid_text(&d.live.guid)))
            .collect()
    }

    /// `store.match_known_device(name, guid)`.
    fn match_known(&self, name: &str, guid: &str) -> Option<KnownRow> {
        let want = collapsed(name).to_lowercase();
        let key = stored_guid_key(guid);
        if !key.is_empty() {
            let ctx = self.ctx();
            for dev in self.outside.live() {
                let text = guid_text(&dev.live.guid);
                if stored_guid_key(&text) != key {
                    continue;
                }
                let shown = store_name(&dev);
                let own = collapsed(if shown.is_empty() { name } else { &shown });
                let path =
                    module_folders::device_dir(&self.folder, &ctx, &own, &text).join(MODULE_FILE);
                return Some(KnownRow {
                    name: own,
                    guid: text,
                    connected: true,
                    has_file: path.is_file(),
                    file_name: dir_name(&path),
                    label: String::new(),
                });
            }
            if let Some(row) = self
                .known_devices()
                .into_iter()
                .find(|r| stored_guid_key(&r.guid) == key)
            {
                return Some(row);
            }
            let folders = modules::read_folders(&self.folder);
            if let Some(found) = modules::dir_of_id(&folders, guid) {
                let module = found.path.join(MODULE_FILE);
                if module.is_file() {
                    let doc = self.read(&module);
                    let device = doc.get("device").map(device_text).unwrap_or_default();
                    let own = collapsed(
                        [device.as_str(), name, found.name.as_str()]
                            .into_iter()
                            .find(|t| !t.is_empty())
                            .unwrap_or(""),
                    );
                    return Some(KnownRow {
                        name: own,
                        guid: guid.to_owned(),
                        connected: false,
                        has_file: true,
                        file_name: found.name.clone(),
                        label: String::new(),
                    });
                }
            }
            return None;
        }
        if want.is_empty() {
            return None;
        }
        // Of devices of one name the connected one, else the first.
        let mut named: Vec<KnownRow> = self
            .known_devices()
            .into_iter()
            .filter(|r| collapsed(&r.name).to_lowercase() == want)
            .collect();
        let at = named.iter().position(|r| r.connected).unwrap_or(0);
        (at < named.len()).then(|| named.swap_remove(at))
    }

    /// `store.connected_input_ids(guid)`: the buttons, axes and hats the connected device
    /// reports (None: not connected).
    pub(crate) fn input_ids(&self, guid: &str) -> Option<Controls> {
        if guid.trim().is_empty() {
            return None;
        }
        let key = guid_key(guid);
        let dev = self
            .outside
            .live()
            .into_iter()
            .find(|d| guid_key(&d.live.guid) == key && !key.is_empty())?;
        let live = &dev.live;
        let buttons: std::collections::HashSet<i64> = (1..=live.button_count.max(0)).collect();
        let hats: std::collections::HashSet<i64> = (1..=live.hat_count.max(0)).collect();
        let mut axes: std::collections::HashSet<i64> = live
            .axis_indices
            .iter()
            .copied()
            .filter(|n| *n > 0)
            .collect();
        if axes.is_empty() {
            axes = (1..=live.axis_count.max(0)).collect();
        }
        let mut out = Controls::new();
        out.insert("button".into(), buttons);
        out.insert("axis".into(), axes);
        out.insert("hat".into(), hats);
        Some(out)
    }

    /// `store.makes_device_photo(doc, folder)`: input modules only (07 S157).
    fn makes_photo(&self, doc: &Value, folder: Option<&Path>) -> bool {
        let ctx = self.ctx();
        let input = |name: &str, guid: &str| {
            let kind = kind_of(&ctx, guid, name);
            kind != "logical_device" && !is_output_kind(kind)
        };
        if let Value::Object(map) = doc {
            let text = |key: &str| match map.get(key) {
                Some(v) if device_zip::truthy(Some(v)) => device_text(v),
                _ => String::new(),
            };
            let pack = map.get("pack").filter(|p| p.is_object());
            let named = {
                let device = text("device");
                if device.is_empty() {
                    pack.and_then(|p| p.get("exportedName"))
                        .map(device_text)
                        .unwrap_or_default()
                } else {
                    device
                }
            };
            let dest = is_output_name(&named) || text("direction").trim().to_lowercase() == "dest";
            if dest {
                return false;
            }
            let device = text("device");
            let name = if device.is_empty() {
                text("boundName")
            } else {
                device
            };
            if !input(&name, &text("boundGuidLocal")) {
                return false;
            }
        }
        if let Some(folder) = folder {
            let held = modules::read_json_quiet(&folder.join(modules::ID_FILE));
            let text = |key: &str| match held.get(key) {
                Some(v) if device_zip::truthy(Some(v)) => device_text(v),
                _ => String::new(),
            };
            let key = text("id").trim().to_owned();
            let named_key = key.to_lowercase().starts_with("name:");
            let guid = if named_key {
                String::new()
            } else {
                key.clone()
            };
            let name = text("name");
            if named_key && is_output_name(&key[5..]) {
                return false;
            }
            if (!key.is_empty() || !name.is_empty()) && !input(&name, &guid) {
                return false;
            }
        }
        true
    }

    /// `store.background_key(doc, folder)`.
    fn background_key(&self, doc: &Value, folder: &Path) -> String {
        let nodes: Vec<Value> = doc
            .get("nodes")
            .and_then(Value::as_array)
            .map(|nodes| {
                nodes
                    .iter()
                    .filter(|n| {
                        n.get("plane").and_then(Value::as_str) == Some("background")
                            && !device_zip::truthy(n.get("hidden"))
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if nodes.is_empty() || !self.makes_photo(doc, Some(folder)) {
            return String::new();
        }
        let refs = device_zip::layer_refs_of(&Value::Array(nodes.clone()));
        let sizes = pictures::sizes_of(Some(folder), &refs);
        fingerprint::background_key(
            RENDER_VERSION,
            &pictures::key_view(&Value::Array(nodes)),
            &sizes,
        )
    }
}

/// A folder path's last name.
fn dir_name(file: &Path) -> String {
    file.parent()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Python `str(value)` of a document's text value.
fn device_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => gremlin_core::py_repr::value_str(other),
    }
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod xi_fix_x4_tests;
