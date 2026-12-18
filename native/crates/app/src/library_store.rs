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
//! OSC. Those have no Rust owner yet (the Logical Device's rows move with the Logical
//! layout screen in J2 wave 3, OSC's rows with the OSC model), so they are one seam; the
//! module-store rules are all here.

mod import;
mod pictures;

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
use gremlin_core::library::{os_strerror, InternalInput, LibraryEnv, OsStyle, SetUp};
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

// ---- PackStore ---------------------------------------------------------------------

impl PackStore for LibraryStore {
    fn match_known_device(&self, name: &str, guid: &str) -> Option<KnownDevice> {
        self.match_known(name, guid).map(|r| KnownDevice {
            name: r.name,
            guid: r.guid,
            connected: r.connected,
        })
    }

    fn live_devices(&self) -> Vec<LiveDevice> {
        self.outside.live().into_iter().map(|d| d.live).collect()
    }

    fn unplugged_limits(&self, guid: &str) -> Option<Controls> {
        let stored = self.stored_controls(guid)?;
        let set = |ids: &[u32]| ids.iter().map(|n| i64::from(*n)).collect();
        let mut out = Controls::new();
        out.insert("button".into(), set(&stored.buttons));
        out.insert("axis".into(), set(&stored.axes));
        out.insert("hat".into(), set(&stored.hats));
        Some(out)
    }

    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.file_for(name, guid)
    }

    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf> {
        self.ensure(name, guid)
    }

    fn damage_of(&self, path: &Path) -> String {
        module_file_io::damage_reason(path)
    }

    fn replace(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()> {
        self.replace_file(path, data, who, force)
    }

    fn delete_path(&self, path: &Path) -> io::Result<()> {
        self.host.store().delete_path(path, WHO)
    }

    fn put_picture_at(&self, dest: &Path, data: &[u8]) -> io::Result<()> {
        LibraryStore::put_picture_at(self, dest, data)
    }

    /// The kept file's date: year-month-day, then the time (`2026-12-14_12_45_08`).
    fn archive_stamp(&self) -> String {
        let m = self.outside.moment();
        format!(
            "{:04}-{:02}-{:02}_{:02}_{:02}_{:02}",
            m.year,
            m.month.clamp(1, 12),
            m.day,
            m.hour,
            m.minute,
            m.second
        )
    }

    fn folder_name_for(&self, shown: &str) -> String {
        folder_name_for(shown)
    }

    fn device_kind(&self, guid: &str, name: &str) -> String {
        kind_of(&self.ctx(), guid, name).to_owned()
    }

    fn photo_key_matches(&self, data: &[u8], doc: &Doc, base: &Path) -> bool {
        let key = pictures::png_text(data, DEVICE_PHOTO_KEY);
        !key.is_empty() && key == self.background_key(&Value::Object(doc.clone()), base)
    }

    fn write_device_photo(&self, base: &Path, data: &[u8]) -> io::Result<()> {
        let path = base.join(PICTURES).join(DEVICE_PHOTO);
        module_file_io::write_bytes(&path, data, self.host.store().clock()).map_err(io_of)?;
        self.trace("write_device_photo", &path, "written");
        Ok(())
    }

    fn known_devices(&self) -> Vec<KnownDevice> {
        let row = |r: KnownRow| KnownDevice {
            name: r.name,
            guid: r.guid,
            connected: r.connected,
        };
        self.known_devices().into_iter().map(row).collect()
    }

    fn makes_device_photo(&self, doc: &Doc) -> bool {
        self.makes_photo(&Value::Object(doc.clone()), None)
    }

    fn stage_images(&self, files: &Pictures) -> HashMap<String, String> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        self.drop_preview();
        let folder = std::env::temp_dir().join(format!(
            "gremlin-pack-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = fs::create_dir_all(&folder);
        *lock(&self.preview) = Some(folder.clone());
        let mut urls = HashMap::new();
        for (name, data) in files.iter() {
            if name.replace('\\', "/").contains('/') {
                continue;
            }
            let dest = folder.join(device_pack::safe_picture_name(name, name));
            if fs::write(&dest, data).is_err() {
                continue;
            }
            let uri = as_uri(&dest);
            urls.insert(name.clone(), uri.clone());
            let plain = name.rsplit(['/', '\\']).next().unwrap_or(name).to_owned();
            urls.insert(plain, uri);
        }
        urls
    }

    fn id_key(&self, name: &str, guid: &str) -> String {
        self.ctx().id_key(name, guid)
    }

    fn dir_of_id(&self, key: &str) -> Option<PathBuf> {
        let folders = modules::read_folders(&self.folder);
        modules::dir_of_id(&folders, key).map(|f| f.path.clone())
    }

    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.dir_for(name, guid)
    }

    fn shown_name_of(&self, name: &str, guid: &str) -> String {
        self.ctx().shown_name_of(name, guid)
    }

    fn existing_device_folder(&self, name: &str, guid: &str, key: &str) -> Option<PathBuf> {
        if !stored_guid_key(guid).is_empty() {
            return PackStore::dir_of_id(self, key);
        }
        Some(self.dir_for(name, guid))
    }

    fn new_device_folder(
        &self,
        name: &str,
        guid: &str,
        key: &str,
        existing: Option<&Path>,
    ) -> io::Result<(PathBuf, Option<PathBuf>)> {
        if let Some(found) = existing.filter(|p| p.is_dir()) {
            return Ok((found.to_path_buf(), None));
        }
        if stored_guid_key(guid).is_empty() {
            let created = existing.is_none_or(|p| !p.is_dir());
            let base = self.ensure(name, guid)?;
            let made = created.then(|| base.clone());
            return Ok((base, made));
        }
        let folders = modules::read_folders(&self.folder);
        let unique = modules::unique_name(&folders, &folder_name_for(name), key, None);
        let base = self.folder.join(unique);
        fs::create_dir_all(&base)?;
        self.host
            .store()
            .write_id(&base, key, name)
            .map_err(io_of)?;
        // The stick may now be "<name> (N)" (02 S13, 03 S132): the device list owner is told.
        self.host.store().hooks().folder_made(name, guid);
        Ok((base.clone(), Some(base)))
    }

    fn write_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.host.write_file(path, data).map_err(io_of)
    }

    fn dirs_changed(&self) {
        self.host.store().hooks().dirs_changed();
    }

    fn folder_gone(&self, key: &str) {
        self.host.store().hooks().folder_gone(key);
    }
}

// ---- PackWorld: the Logical Device, OSC and the drivers, through [`Outside`] ------------

impl PackWorld for LibraryStore {
    fn logical_by_uid(&self, uid: &str) -> bool {
        self.outside.world().logical_by_uid(uid)
    }
    fn logical_exists(&self, kind: gremlin_core::event::InputType, number: i64) -> bool {
        self.outside.world().logical_exists(kind, number)
    }
    fn logical_create(
        &self,
        kind: gremlin_core::event::InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        self.outside.world().logical_create(kind, number, uid)
    }
    fn logical_remove(&self, uid: &str) {
        self.outside.world().logical_remove(uid);
    }
    fn logical_save(&self) -> Result<(), String> {
        self.outside.world().logical_save()
    }
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        kind: gremlin_core::event::InputType,
        number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        self.outside.world().osc_resolve(uid, kind, number)
    }
    fn osc_create(&self, row: &Doc) -> Option<String> {
        self.outside.world().osc_create(row)
    }
    fn osc_save(&self) -> Result<(), String> {
        self.outside.world().osc_save()
    }
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(gremlin_core::event::InputType, i64)> {
        self.outside.world().logical_ident_of_uid(uid)
    }
    fn logical_delete(&self, kind: gremlin_core::event::InputType, number: i64) {
        self.outside.world().logical_delete(kind, number);
    }
    fn osc_row_of_uid(&self, uid: &str) -> Option<(OscIdent, String)> {
        self.outside.world().osc_row_of_uid(uid)
    }
    fn osc_delete(&self, uid: &str) {
        self.outside.world().osc_delete(uid);
    }
    fn osc_targets(&self) -> Vec<Doc> {
        self.outside.world().osc_targets()
    }
    fn osc_target_add(&self, target: &Doc) -> Result<(), String> {
        self.outside.world().osc_target_add(target)
    }
    fn osc_target_remove(&self, id: &str) {
        self.outside.world().osc_target_remove(id);
    }
    fn vjoy_driver_problem(&self) -> (String, String) {
        self.outside.world().vjoy_driver_problem()
    }
    fn vjoy_exists(&self, number: i64) -> bool {
        self.outside.world().vjoy_exists(number)
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        self.outside.world().xbox_driver_problem()
    }
    fn key_label(&self, ident: &str) -> String {
        self.outside.world().key_label(ident)
    }
}

// ---- StickPort ---------------------------------------------------------------------

impl StickPort for LibraryStore {
    /// `library_copy._connected`: plugged in, or a copyable stick with a module here (03 S150;
    /// the owner answers Some for exactly those). A stick only seen in a pack is refused.
    fn copy_target_ok(&self, guid: &str) -> bool {
        let key = guid_key(guid);
        !key.is_empty()
            && can_copy(&self.ctx(), guid, "")
            && (self
                .outside
                .live()
                .iter()
                .any(|d| guid_key(&d.live.guid) == key)
                || self.outside.known_controls(guid, "").is_some())
    }

    /// `library_copy._copyable`.
    fn copyable(&self, guid: &str) -> bool {
        guid_key(guid).is_empty() || can_copy(&self.ctx(), guid, "")
    }

    /// `device_library.is_built_in_guid`.
    fn is_built_in_guid(&self, guid: &str) -> bool {
        let want = guid_key(guid);
        !want.is_empty() && is_input_kind(kind_of(&self.ctx(), &want, ""))
    }

    fn device_name(&self, guid: &str, held: &str) -> String {
        self.outside.device_name(guid, held)
    }

    fn match_known_device(&self, name: &str, guid: &str) -> Option<String> {
        self.match_known(name, guid).map(|r| r.name)
    }

    /// `library_copy._special`.
    fn is_special(&self, uid: &str) -> bool {
        let key = guid_key(uid);
        is_input_kind(kind_of(&self.ctx(), uid, ""))
            || key == guid_key(UUID_INVALID)
            || key == guid_key(UUID_VIRTUAL)
    }

    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool {
        self.outside.vjoy_allows(vjoy, kind, number)
    }

    fn script_text(&self, path: &str) -> Option<String> {
        let bytes = fs::read(path).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn module_file_exists(&self, own: &str, guid: &str) -> bool {
        self.file_for(own, guid).is_file()
    }

    fn delete_module_file(&self, own: &str, guid: &str) -> io::Result<()> {
        self.host
            .store()
            .delete_path(&self.file_for(own, guid), LIBRARY_WHO)
    }

    fn write_module_file(&self, own: &str, guid: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.ensure(own, guid)?.join(MODULE_FILE);
        self.replace_file(&path, bytes, LIBRARY_WHO, true)
    }

    fn picture_bytes(&self, own: &str, guid: &str, rel: &str) -> Option<Vec<u8>> {
        let found = pictures::find_picture(&self.dir_for(own, guid), rel)?;
        fs::read(found).ok()
    }

    fn put_picture(&self, own: &str, guid: &str, rel: &str, data: &[u8]) -> io::Result<()> {
        let dest = self.ensure(own, guid)?.join(rel);
        LibraryStore::put_picture_at(self, &dest, data)
    }
}

// ---- SwapStore ---------------------------------------------------------------------

impl SwapStore for LibraryStore {
    fn controls(&self, guid: &str) -> Option<Controls> {
        self.input_ids(guid)
    }

    /// `device_class.can("swap", uid)`.
    fn can_swap(&self, uid: &str) -> bool {
        can_copy(&self.ctx(), uid, "")
    }

    /// `library_swap._refused_word`.
    fn refused_word(&self, uid: &str) -> String {
        let kind = kind_of(&self.ctx(), uid, "");
        if kind == "xbox" {
            return "the Xbox controller".to_owned();
        }
        let name = match kind {
            "keyboard" => "Keyboard",
            "osc" => "OSC",
            "logical_device" => "Logical Device",
            "vjoy" => "vJoy",
            _ => "",
        };
        let upper =
            name.chars().any(char::is_alphabetic) && name.chars().all(|c| !c.is_lowercase());
        if kind == "vjoy" || upper {
            name.to_owned()
        } else {
            format!("the {name}")
        }
    }

    fn module_path(&self, name: &str, guid: &str) -> String {
        module_file_io::py_path_text(&self.file_for(name, guid))
    }

    fn read_module(&self, name: &str, guid: &str) -> Option<Vec<u8>> {
        let path = self.file_for(name, guid);
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }

    fn damage_of(&self, name: &str, guid: &str) -> String {
        module_file_io::damage_reason(&self.file_for(name, guid))
    }

    fn write_module(&self, name: &str, guid: &str, doc: &Map<String, Value>) -> io::Result<()> {
        self.write_json(&self.file_for(name, guid), doc, LIBRARY_WHO)
    }

    fn restore_module(&self, name: &str, guid: &str, data: Option<&[u8]>) -> io::Result<()> {
        let path = self.file_for(name, guid);
        match data {
            None => {
                if path.is_file() {
                    self.host.store().delete_path(&path, LIBRARY_WHO)?;
                }
                Ok(())
            }
            Some(bytes) => self.replace_file(&path, bytes, LIBRARY_WHO, true),
        }
    }

    fn pictures(&self, name: &str, guid: &str) -> Vec<String> {
        let dir = self.dir_for(name, guid).join(PICTURES);
        let Ok(entries) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .map(|e| format!("{PICTURES}/{}", e.file_name().to_string_lossy()))
            .collect();
        out.sort();
        out
    }

    fn picture_exists(&self, name: &str, guid: &str, rel: &str) -> bool {
        pictures::picture_path(&self.dir_for(name, guid), rel).is_file()
    }

    /// `store.copy_pictures(from_dir, refs, to_dir)`.
    fn copy_pictures(
        &self,
        from: (&str, &str),
        refs: &[String],
        to: (&str, &str),
    ) -> io::Result<std::collections::BTreeMap<String, String>> {
        let src = self.dir_for(from.0, from.1);
        let dest = self.dir_for(to.0, to.1).join(PICTURES);
        let (moved, writes) = pictures::plan_copy(&src, refs, &dest);
        for (name, data) in writes {
            LibraryStore::put_picture_at(self, &dest.join(name), &data)?;
        }
        Ok(moved)
    }

    fn remove_picture(&self, name: &str, guid: &str, rel: &str) -> io::Result<()> {
        let dir = self.dir_for(name, guid);
        self.remove_picture_file(&dir.join(rel))
    }

    fn device_references(
        &self,
        profile: &gremlin_core::profile_model::ProfileModel,
    ) -> Vec<DeviceRef> {
        gremlin_core::health::device_references(profile)
    }
}

// ---- GmapEnv -----------------------------------------------------------------------

impl WireEnv for LibraryStore {
    fn vjoy_module_name(&self, vjoy: i64) -> String {
        self.outside.wire().vjoy_module_name(vjoy)
    }
    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool {
        self.outside.vjoy_allows(vjoy, kind, number)
    }
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String> {
        self.outside.wire().logical_uid_of(kind, number)
    }
    fn osc_resolve(&self, uid: Option<&str>, kind: &str, number: i64) -> OscResolved {
        self.outside.wire().osc_resolve(uid, kind, number)
    }
    fn osc_rows(&self) -> Vec<Value> {
        self.outside.wire().osc_rows()
    }
    fn logical_identifier_of_uid(&self, uid: &str) -> Option<(String, i64)> {
        self.outside.wire().logical_identifier_of_uid(uid)
    }
    fn osc_target_name(&self, id: &str) -> Option<String> {
        self.outside.wire().osc_target_name(id)
    }
    fn osc_target(&self, id: &str) -> Option<OscTargetInfo> {
        self.outside.wire().osc_target(id)
    }
    fn vjoy_guid(&self, vjoy: i64) -> String {
        self.outside
            .live()
            .iter()
            .find(|dev| dev.live.is_virtual && dev.live.vjoy_id == vjoy)
            .map(|dev| guid_text(&dev.live.guid))
            .unwrap_or_default()
    }
    fn key_layout(&self) -> Option<&dyn gremlin_core::keys::KeyLayout> {
        self.outside.wire().key_layout()
    }
}

impl GmapEnv for LibraryStore {
    fn shown_name_of(&self, name: &str, guid: &str) -> String {
        self.ctx().shown_name_of(name, guid)
    }

    fn id_key(&self, name: &str, guid: &str) -> String {
        self.ctx().id_key(name, guid)
    }

    /// `store.direction_for`.
    fn direction_for(&self, name: &str, guid: &str) -> String {
        if is_output_name(name) {
            return "dest".to_owned();
        }
        let doc = self.read(&self.file_for(name, guid));
        let raw = match doc.get("direction") {
            Some(v) if device_zip::truthy(Some(v)) => device_text(v),
            _ => String::new(),
        };
        if raw.trim().to_lowercase() == "dest" {
            "dest".to_owned()
        } else {
            "source".to_owned()
        }
    }

    fn code_version(&self) -> String {
        self.outside.code_version()
    }

    fn now_iso(&self) -> String {
        self.outside.now_iso()
    }

    fn folder_name(&self, name: &str, guid: &str) -> String {
        dir_of_name(&self.dir_for(name, guid))
    }

    fn module_source(&self, name: &str, guid: &str) -> Option<ModuleSource> {
        let path = self.file_for(name, guid);
        if !path.is_file() {
            return None;
        }
        Some(ModuleSource {
            bytes: fs::read(&path).unwrap_or_default(),
            doc: Value::Object(self.read(&path)),
            damaged: module_file_io::damage_reason(&path),
        })
    }

    fn picture(&self, name: &str, guid: &str, rel: &str) -> Option<Vec<u8>> {
        let path = pictures::picture_path(&self.dir_for(name, guid), rel);
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }

    /// An image outside the device's folder: a full path, a `file:` address, or one the
    /// program ships.
    fn source_picture(&self, _name: &str, _guid: &str, stored: &str) -> Option<Vec<u8>> {
        let text = stored.trim();
        let path = if text.to_lowercase().starts_with("file:") {
            gremlin_core::module_pictures::local_path(text)
        } else if Path::new(text).is_absolute() {
            PathBuf::from(text)
        } else {
            self.install_root.get()?.join(text.replace('\\', "/"))
        };
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }

    /// A sound an action plays: a kept one from its device's folder, any other from its path.
    fn sound(&self, stored: &str) -> Option<Vec<u8>> {
        let dir_of = |id: &str| {
            let folders = modules::read_folders(&self.folder);
            modules::dir_of_id(&folders, id).map(|f| f.path.clone())
        };
        let path = gremlin_core::device_sounds::sound_file(stored, &dir_of)?;
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }

    /// `device_library._with_folder`'s listing: every file of the module file's folder.
    fn folder_files(&self, name: &str, guid: &str) -> Result<Members, String> {
        let base = self
            .file_for(name, guid)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut stack = vec![base.clone()];
        while let Some(dir) = stack.pop() {
            let entries = fs::read_dir(&dir).map_err(|e| unreadable(&base, &e))?;
            for entry in entries {
                let entry = entry.map_err(|e| unreadable(&base, &e))?;
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.is_file() {
                    let data = fs::read(&path).map_err(|e| unreadable(&base, &e))?;
                    let rel = path
                        .strip_prefix(&base)
                        .map(|p| p.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_default();
                    files.push((rel, data));
                }
            }
        }
        Ok(files)
    }

    fn is_output_name(&self, name: &str) -> bool {
        is_output_name(name)
    }

    fn makes_device_photo(&self, doc: &Value) -> bool {
        self.makes_photo(doc, None)
    }

    /// `device_zip._output_doc`'s store reads.
    fn output_module(&self, name: &str) -> Option<OutputModule> {
        let known = self.match_known(name, "");
        let guid = known.map(|k| k.guid).unwrap_or_default();
        let path = self.file_for(name, &guid);
        let doc = if path.is_file() {
            self.read(&path)
        } else {
            Doc::new()
        };
        if doc.is_empty() {
            return None;
        }
        Some(OutputModule {
            guid,
            slug: dir_name(&path),
            doc: Value::Object(doc),
        })
    }

    fn output_picture(&self, name: &str, rel: &str) -> Option<Vec<u8>> {
        let guid = self
            .match_known(name, "")
            .map(|k| k.guid)
            .unwrap_or_default();
        let base = self.dir_for(name, &guid);
        let path = pictures::picture_path(&base, rel);
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }
}

fn dir_of_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// "<folder> could not be read (<strerror>)." (`device_library._with_folder`).
fn unreadable(base: &Path, error: &io::Error) -> String {
    format!(
        "{} couldn't be read ({}).",
        dir_of_name(base),
        os_strerror(error, OsStyle::Errno)
    )
}

// ---- LibraryEnv --------------------------------------------------------------------

impl LibraryEnv for LibraryStore {
    /// `device_library._connected`.
    fn connected(&self) -> Vec<(String, String)> {
        let ctx = self.ctx();
        self.outside
            .live()
            .into_iter()
            .filter(|d| !d.live.is_virtual)
            .filter_map(|d| {
                let name = collapsed(&d.name);
                let guid = guid_text(&d.live.guid);
                let present = !guid.is_empty()
                    && (!kind_of(&ctx, &guid, &name).is_empty() || !guid_key(&guid).is_empty());
                present.then_some((name, guid))
            })
            .collect()
    }

    /// `device_library._modules`: each input module file here, built-in inputs too.
    fn set_up(&self) -> Vec<SetUp> {
        let ctx = self.ctx();
        modules::read_modules(&self.folder)
            .into_iter()
            .filter(|m| !m.is_output())
            .filter(|m| {
                let doc = self.read(&m.dir.join(MODULE_FILE));
                match doc.get("kind") {
                    None | Some(Value::Null) => true,
                    Some(v) => v.as_str() == Some("control.hardware"),
                }
            })
            .map(|m| {
                let built_in = module_is_built_in(&ctx, &m.bound_guid, &[&m.name, &m.slug]);
                // A folder only the Device Mapping Editor saved has no bound id in
                // module.json; the id is in its device.json (`folder_id`).
                let guid = if m.bound_guid.is_empty() {
                    m.folder_id
                } else {
                    m.bound_guid
                };
                SetUp {
                    name: m.name,
                    guid,
                    slug: m.slug,
                    built_in,
                }
            })
            .collect()
    }

    fn is_built_in_guid(&self, guid: &str) -> bool {
        StickPort::is_built_in_guid(self, guid)
    }

    /// `device_class.INTERNAL_INPUTS`, those `can("library_builtin")`.
    fn internal_inputs(&self) -> Vec<InternalInput> {
        [
            (UUID_KEYBOARD, "Keyboard", "keyboard"),
            (UUID_OSC, "OSC", "osc"),
            (UUID_LOGICAL_DEVICE, "Logical Device", "logical_device"),
        ]
        .into_iter()
        .map(|(guid, name, kind)| InternalInput {
            guid: guid.to_owned(),
            name: name.to_owned(),
            kind: kind.to_owned(),
        })
        .collect()
    }

    fn device_kind(&self, guid: &str, own_name: &str) -> String {
        kind_of(&self.ctx(), guid, own_name).to_owned()
    }

    fn alias(&self, guid: &str, default: &str) -> String {
        if guid.is_empty() {
            return default.to_owned();
        }
        self.outside.alias(guid, default)
    }

    fn set_alias(&self, guid: &str, name: &str) -> String {
        self.outside.set_alias(guid, name)
    }

    /// `device_library._remove_folder`'s removal: the folder whole, through the store.
    fn remove_device_folder(&self, name: &str, guid: &str) -> String {
        if name.is_empty() && guid.is_empty() {
            return String::new();
        }
        let dir = self.dir_for(name, guid);
        if !dir.is_dir() {
            return String::new();
        }
        // Found by its name, it can be the folder of another stick (10 S70).
        let held = modules::norm_id(&module_folders::dir_id(&dir));
        let own = if guid_key(guid).is_empty() {
            held.is_empty() || held.starts_with("name:")
        } else {
            held == modules::norm_id(&self.ctx().id_key(name, guid))
        };
        if !own {
            return String::new();
        }
        let failed = module_folders::delete(
            self.host.store(),
            &self.folder,
            &self.ctx(),
            name,
            guid,
            true,
            LIBRARY_WHO,
        );
        if failed.is_empty() {
            return String::new();
        }
        let shown = self.ctx().shown_name_of(name, guid);
        let shown = if shown.is_empty() {
            name.to_owned()
        } else {
            shown
        };
        format!(
            "{shown}'s folder couldn't be removed ({}), so nothing was removed from the Library.",
            failed.trim_end_matches('.')
        )
    }
}

/// `LibraryEnv` for the Library's folder, over the shared store (the Library host's `env`).
#[cfg(any(feature = "qt", test))]
pub(crate) struct EnvOf(pub(crate) Arc<LibraryStore>);

#[cfg(any(feature = "qt", test))]
impl LibraryEnv for EnvOf {
    fn connected(&self) -> Vec<(String, String)> {
        self.0.connected()
    }
    fn set_up(&self) -> Vec<SetUp> {
        self.0.set_up()
    }
    fn is_built_in_guid(&self, guid: &str) -> bool {
        LibraryEnv::is_built_in_guid(&*self.0, guid)
    }
    fn internal_inputs(&self) -> Vec<InternalInput> {
        self.0.internal_inputs()
    }
    fn device_kind(&self, guid: &str, own_name: &str) -> String {
        LibraryEnv::device_kind(&*self.0, guid, own_name)
    }
    fn alias(&self, guid: &str, default: &str) -> String {
        LibraryEnv::alias(&*self.0, guid, default)
    }
    fn set_alias(&self, guid: &str, name: &str) -> String {
        LibraryEnv::set_alias(&*self.0, guid, name)
    }
    fn remove_device_folder(&self, name: &str, guid: &str) -> String {
        self.0.remove_device_folder(name, guid)
    }
}

/// `registry.is_built_in_input(module)`: `device_class.can("library_builtin", module=m)`.
/// The bound id decides; with none, the module's name or its file-name form.
fn module_is_built_in(ctx: &DeviceContext, bound_guid: &str, names: &[&str]) -> bool {
    let key = guid_key(bound_guid);
    if !key.is_empty() {
        return is_input_kind(kind_of(ctx, &key, ""));
    }
    for name in names.iter().filter(|n| !n.is_empty()) {
        let plain = collapsed(name).to_lowercase();
        if matches!(plain.as_str(), "keyboard" | "osc" | "logical device") {
            return true;
        }
    }
    names.iter().any(|n| {
        matches!(
            modules::plain_slug(n).as_str(),
            "keyboard" | "osc" | "logical_device"
        )
    })
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod xi_fix_x4_tests;
