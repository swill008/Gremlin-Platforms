// SPDX-License-Identifier: GPL-3.0-only

//! The configurations side of the Device Library's owners (10 S72-S82): looking inside a
//! configuration or a stick's settings now (contents, Device Map, compare), reading a device
//! file before it is imported, importing onto a chosen stick and the "edited since saved"
//! answer. [`AppLibraryOwners`] delegates here; everything is for looking at except the
//! import.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard};

use gremlin_core::fingerprint::sha1_hex;
use gremlin_core::library::{setup_title, Active, DeviceRow, ImportTexts, LibResult, GMAP_EXT};
use gremlin_core::library_build::as_uri;
use gremlin_core::library_contents::{compare, need_state, Contents, MapLabel};
use gremlin_core::library_copy::ProfilePort;
use gremlin_core::library_profiles::background;
use gremlin_core::modules::guid_key;
use gremlin_core::os_errors::{os_strerror, OsStyle};
use gremlin_core::profile_model::ProfileModel;
use gremlin_ui::backends::device_library::LibraryOwners;
use serde_json::{json, Map, Value};

use super::AppLibraryOwners;
use crate::library_host::StoreWorld;

/// What names a stick's settings now in `contents`, `map_doc` and `compare`: "now:<device key>".
const NOW: &str = "now:";

/// How a stick's settings now are called where a configuration's title goes.
const NOW_TITLE: &str = "The stick now";

/// The last `edited` answer of a device, good while its stamp is the same.
struct EditedMemo {
    stamp: String,
    edited: Option<(String, bool, bool)>,
}

/// What one saved profile says of some devices, good while the file's stamp is the same:
/// per device id, its "Used in these profiles" row (None: no bindings, or unreadable).
struct ProfileMemo {
    stamp: String,
    rows: HashMap<String, Option<Value>>,
}

/// How many settings-now / configuration readings are kept.
const KEPT_CONTENTS: usize = 8;

/// How many taken-out pictures are remembered.
pub(super) const KEPT_PICTURES: usize = 200;

/// What the owners remember so that looking again reads nothing again: saved profiles
/// by file (path, time, size), the parsed device files by pack or by the stick's digests
/// (newest last), the pictures taken out and the photos shown.
#[derive(Default)]
pub(super) struct Memo {
    edited: HashMap<String, EditedMemo>,
    profiles: HashMap<String, ProfileMemo>,
    contents: Vec<(String, Arc<Contents>)>,
    pictures: HashMap<String, (PathBuf, String)>,
    /// The keys of `pictures`, oldest first.
    picture_order: Vec<String>,
    pub(super) photos: HashMap<String, (String, String)>,
}

impl Memo {
    /// Forgets the readings of device files and the pictures (the Library moved).
    pub(super) fn clear_files(&mut self) {
        self.contents.clear();
        self.pictures.clear();
        self.picture_order.clear();
        self.photos.clear();
    }

    /// Forgets the readings of device files: what they say in words of live facts (vJoy
    /// module names, control names, the unclaimed-output warning) may have changed.
    #[cfg(any(test, feature = "qt"))]
    pub(super) fn clear_readings(&mut self) {
        self.contents.clear();
    }

    /// Remembers a picture; the oldest go past [`KEPT_PICTURES`].
    pub(super) fn keep_picture(&mut self, key: String, file: PathBuf, url: String) {
        if self.pictures.insert(key.clone(), (file, url)).is_none() {
            self.picture_order.push(key);
        }
        while self.picture_order.len() > KEPT_PICTURES {
            let oldest = self.picture_order.remove(0);
            self.pictures.remove(&oldest);
        }
    }

    #[cfg(test)]
    pub(super) fn counts(&self) -> (usize, usize, usize) {
        (
            self.contents.len(),
            self.pictures.len(),
            self.profiles.len(),
        )
    }
}

/// A file's size and time (the pack's) for a memo.
pub(super) fn stamp_of_file(path: &Path) -> String {
    file_stamp(path)
}

fn failed(key: &str, why: impl Into<String>) -> Value {
    json!({"ok": false, "error": why.into(), "key": key})
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// The picture names in `value` as the file URLs they were taken out to.
pub(super) fn rewrite_refs(value: &mut Value, urls: &HashMap<String, String>) {
    match value {
        Value::String(text) => {
            let file = text.strip_prefix("pictures/");
            if let Some(url) = file.and_then(|file| urls.get(file)) {
                text.clone_from(url);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| rewrite_refs(v, urls)),
        Value::Object(map) => map.values_mut().for_each(|v| rewrite_refs(v, urls)),
        _ => {}
    }
}

/// The modes a stick has bindings in.
fn modes_of(model: &ProfileModel, guid: &str) -> usize {
    let wanted = guid_key(guid);
    let used: HashSet<&str> = (model.document().inputs.iter())
        .filter(|input| !input.bindings.is_empty() && guid_key(&input.device_id) == wanted)
        .map(|input| input.mode.as_str())
        .collect();
    used.len()
}

/// A file's size and time as one word ("-" when it isn't there).
fn file_stamp(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => format!(
            "{}:{}",
            meta.len(),
            meta.modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos())
        ),
        Err(_) => "-".to_owned(),
    }
}

/// The files of a folder and the folders in it, each with its size and time.
fn folder_stamp(dir: &Path, depth: u32) -> String {
    let Ok(read) = std::fs::read_dir(dir) else {
        return String::new();
    };
    let mut entries: Vec<_> = read.flatten().map(|e| e.path()).collect();
    entries.sort();
    let mut out = String::new();
    for path in entries {
        out.push_str(&format!("{}={};", path.display(), file_stamp(&path)));
        if depth > 0 && path.is_dir() {
            out.push_str(&folder_stamp(&path, depth - 1));
        }
    }
    out
}

/// The Library's devices as they were when a call began: reading the list parses the whole
/// file, so a call reads it once and hands this down.
pub(super) struct Rows(Vec<DeviceRow>);

type SetupRow = gremlin_core::library::SetupRow;

impl Rows {
    fn device(&self, key: &str) -> Option<&DeviceRow> {
        self.0.iter().find(|d| d.key == key)
    }

    fn setup(&self, key: &str) -> Option<(&DeviceRow, &SetupRow)> {
        self.0.iter().find_map(|device| {
            let setup = device.setups.iter().find(|s| s.key == key)?;
            Some((device, setup))
        })
    }

    /// The device `key` names ("now:<device key>" or a device key).
    fn stick<'k>(&self, key: &'k str) -> Option<&'k str> {
        key.strip_prefix(NOW)
            .or_else(|| self.device(key).is_some().then_some(key))
    }
}

impl AppLibraryOwners {
    pub(super) fn rows(&self) -> Rows {
        Rows(self.host.library().devices())
    }

    /// The shown title of a configuration; the stick's settings now have their own.
    pub(super) fn setup_title_of(&self, key: &str) -> String {
        Self::title_in(&self.rows(), key)
    }

    fn title_in(rows: &Rows, key: &str) -> String {
        if key.starts_with(NOW) {
            return NOW_TITLE.to_owned();
        }
        rows.setup(key)
            .map(|(_, setup)| setup_title(setup))
            .unwrap_or_default()
    }

    /// The device file `key` names: a configuration's, or the settings now of the device
    /// `now:<key>` or `<key>` (a device).
    fn bytes_of(&self, world: &StoreWorld<'_>, rows: &Rows, key: &str) -> Result<Vec<u8>, String> {
        if let Some(device) = rows.stick(key) {
            return self.host.current_pack(world, device).map(|pack| pack.data);
        }
        match self.host.library().pack_read(key) {
            None => Err("That configuration is no longer in the Device Library.".to_owned()),
            Some(Err(why)) => Err(format!(
                "The configuration's device file couldn't be read ({why})."
            )),
            Some(Ok(bytes)) => Ok(bytes),
        }
    }

    /// A notice says what readings are worded with may have changed: they are read again.
    /// The Qt program's notice follower calls it (`program_screens::follow_library_changes`).
    #[cfg(feature = "qt")]
    pub fn forget_readings(&self) {
        self.memo().clear_readings();
    }

    pub(super) fn memo(&self) -> MutexGuard<'_, Memo> {
        self.memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// What a reading of `key` stays good for: the pack's path, time and size, or the stick's
    /// digests now. None: not kept.
    fn contents_stamp(&self, world: &StoreWorld<'_>, rows: &Rows, key: &str) -> Option<String> {
        if let Some(device) = rows.stick(key) {
            let row = rows.device(device)?;
            let now = self.host.now_stamp(world, row)?;
            return Some(format!("{NOW}{device}|{now}"));
        }
        let pack = self.host.library().pack_path(key)?;
        Some(format!("{pack}|{}", file_stamp(Path::new(&pack))))
    }

    /// The reading of `key` and what it stays good for; the last few are kept.
    fn read_stamped(
        &self,
        world: &StoreWorld<'_>,
        rows: &Rows,
        key: &str,
    ) -> Result<(Arc<Contents>, Option<String>), String> {
        let stamp = self.contents_stamp(world, rows, key);
        if let Some(stamp) = &stamp {
            let mut memo = self.memo();
            if let Some(at) = memo.contents.iter().position(|(s, _)| s == stamp) {
                let found = memo.contents.remove(at);
                let contents = Arc::clone(&found.1);
                memo.contents.push(found);
                return Ok((contents, Some(stamp.clone())));
            }
        }
        let bytes = self.bytes_of(world, rows, key)?;
        let facts = self
            .host
            .profile()
            .facts()
            .ok_or_else(|| "The program can't read configurations yet.".to_owned())?;
        let contents = Arc::new(Contents::read(&bytes, &*facts)?);
        if let Some(stamp) = &stamp {
            let mut memo = self.memo();
            memo.contents.push((stamp.clone(), Arc::clone(&contents)));
            if memo.contents.len() > KEPT_CONTENTS {
                memo.contents.remove(0);
            }
        }
        Ok((contents, stamp))
    }

    fn read_contents(
        &self,
        world: &StoreWorld<'_>,
        rows: &Rows,
        key: &str,
    ) -> Result<Arc<Contents>, String> {
        self.read_stamped(world, rows, key)
            .map(|(contents, _)| contents)
    }

    /// `contents(key)`'s answer.
    pub(super) fn contents_answer(&self, key: &str) -> Value {
        self.with_world(|world| {
            let rows = self.rows();
            let contents = match self.read_contents(world, &rows, key) {
                Ok(contents) => contents,
                Err(why) => return failed(key, why),
            };
            let Some(facts) = self.host.profile().facts() else {
                return failed(key, "The program can't read configurations yet.".to_owned());
            };
            let mut map = object(contents.json(&|need| need_state(need, &*facts, &*self.store)));
            map.insert("ok".into(), json!(true));
            map.insert("error".into(), json!(""));
            map.insert("key".into(), json!(key));
            map.insert("diff".into(), self.diff_of(world, &rows, key, &contents));
            if let Some(device) = rows.device(key) {
                let (profiles, attention) = self.device_extras(device, &map);
                map.insert("profiles".into(), profiles);
                map.insert("attention".into(), attention);
            }
            Value::Object(map)
        })
    }

    /// How `key` differs from the active configuration of its stick (S78): a configuration
    /// from the active one; a stick, or its active configuration, from the stored active one
    /// when it has been edited. Null when there is nothing to show.
    fn diff_of(
        &self,
        world: &StoreWorld<'_>,
        rows: &Rows,
        key: &str,
        contents: &Arc<Contents>,
    ) -> Value {
        let (device, setup) = match rows.setup(key) {
            Some((device, setup)) => (device, Some(setup)),
            None => match rows.device(key) {
                Some(device) => (device, None),
                None => return Value::Null,
            },
        };
        let Some(Active { setup: active, .. }) = device.active.clone() else {
            return Value::Null;
        };
        let other = setup.is_some_and(|s| s.key != active);
        let (left, right) = if other {
            // Another configuration: the stick as it is now is the left side, as in Compare.
            match self.read_contents(world, rows, &format!("{NOW}{}", device.key)) {
                Ok(left) => (left, Arc::clone(contents)),
                Err(_) => return Value::Null,
            }
        } else {
            if !self
                .edited_of(device)
                .is_some_and(|(_, module, bindings)| module || bindings)
            {
                return Value::Null;
            }
            if setup.is_some() {
                // The active configuration against the stick now.
                match self.read_contents(world, rows, &format!("{NOW}{}", device.key)) {
                    Ok(now) => (Arc::clone(contents), now),
                    Err(_) => return Value::Null,
                }
            } else {
                match self.read_contents(world, rows, &active) {
                    Ok(stored) => (stored, Arc::clone(contents)),
                    Err(_) => return Value::Null,
                }
            }
        };
        let diff = object(compare(&left, &right).json());
        json!({
            "key": active,
            "title": Self::title_in(rows, &active),
            "counts": diff.get("counts").cloned().unwrap_or(Value::Null),
        })
    }

    /// The row of "Used in these profiles" for one saved profile, read again only when its
    /// file (path, time, size) changed.
    pub(super) fn saved_row(&self, path: &str, guid: &str) -> Option<Value> {
        let stamp = file_stamp(Path::new(path));
        let id = guid_key(guid);
        if let Some(memo) = self.memo().profiles.get(path) {
            if memo.stamp == stamp {
                if let Some(row) = memo.rows.get(&id) {
                    return row.clone();
                }
            }
        }
        // A file that can't be read is asked again next time, not remembered.
        let mut failed = stamp == "-";
        let row = self
            .host
            .saved_profile_row(path, guid)
            .filter(|row| {
                failed |= !row.problem.is_empty();
                row.problem.is_empty()
            })
            .map(|row| {
                let mut modes = 0usize;
                let read = self.host.profiles().read(&row.path, &mut |model| {
                    modes = modes_of(model, guid);
                });
                if let Err(why) = read {
                    failed = true;
                    log::warn!(target: "system", "Device Library: {} not read ({why})", row.name);
                }
                json!({"name": row.name, "open": false, "modes": modes, "actions": row.actions})
            });
        if failed {
            return row;
        }
        let mut memo = self.memo();
        let entry = memo
            .profiles
            .entry(path.to_owned())
            .or_insert_with(|| ProfileMemo {
                stamp: stamp.clone(),
                rows: HashMap::new(),
            });
        if entry.stamp != stamp {
            entry.stamp = stamp;
            entry.rows.clear();
        }
        entry.rows.insert(id, row.clone());
        row
    }

    /// A device's "Used in these profiles" and "Needs attention" (S78): the open profile
    /// from memory, the saved ones from their files only when a file changed.
    fn device_extras(&self, device: &DeviceRow, contents: &Map<String, Value>) -> (Value, Value) {
        let profiles = self.host.profiles();
        let mut rows: Vec<Value> = Vec::new();
        if let Some(row) = profiles.open_profile_row(std::slice::from_ref(&device.guid), false) {
            let mut modes = 0usize;
            let read = profiles.read(&row.path, &mut |model| {
                modes = modes_of(model, &device.guid);
            });
            if let Err(why) = read {
                log::warn!(target: "system", "Device Library: {} not read ({why})", row.name);
            }
            rows.push(
                json!({"name": row.name, "open": true, "modes": modes, "actions": row.actions}),
            );
        }
        let saved = self.host.saved_profile_paths();
        rows.extend(
            saved
                .iter()
                .filter_map(|path| self.saved_row(path, &device.guid)),
        );
        let attention: Vec<Value> = contents
            .get("needs")
            .and_then(Value::as_array)
            .map(|needs| {
                needs
                    .iter()
                    .filter(|need| need.get("state").and_then(Value::as_str) != Some("ready"))
                    .map(|need| json!({"text": need.get("text").cloned().unwrap_or(Value::Null)}))
                    .collect()
            })
            .unwrap_or_default();
        (Value::Array(rows), Value::Array(attention))
    }

    /// `map_doc(key, mode, show)`'s answer: the map's nodes with the pictures taken out to
    /// the photo folder, what each control does, and the picture shown for the device.
    pub(super) fn map_answer(&self, key: &str, mode: &str, show: &str) -> Value {
        self.with_world(|world| {
            let rows = self.rows();
            let (contents, stamp) = match self.read_stamped(world, &rows, key) {
                Ok(read) => read,
                Err(why) => return failed(key, why),
            };
            let doc = contents.map(mode, show);
            let mut urls = HashMap::new();
            for (name, bytes) in &doc.pictures {
                match self.picture_url(stamp.as_deref(), name, bytes) {
                    Ok(url) => {
                        urls.insert(name.clone(), url);
                    }
                    Err(why) => {
                        log::warn!(target: "system", "Device Library: picture {name} not shown ({why})");
                    }
                }
            }
            let mut nodes = doc.nodes;
            rewrite_refs(&mut nodes, &urls);
            json!({
                "ok": true,
                "error": "",
                "nodes": nodes,
                "labels": doc.labels.iter().map(MapLabel::json).collect::<Vec<_>>(),
                "photo": self.photo_url_of(&rows, key),
            })
        })
    }

    /// `cache_picture` unless this reading's picture was taken out already (the file is
    /// still there): no hash, no write.
    fn picture_url(&self, stamp: Option<&str>, name: &str, bytes: &[u8]) -> Result<String, String> {
        let key = stamp.map(|stamp| format!("{stamp}|{name}"));
        if let Some(key) = &key {
            if let Some((file, url)) = self.memo().pictures.get(key) {
                if file.is_file() {
                    return Ok(url.clone());
                }
            }
        }
        let (file, url) = self.cache_picture(name, bytes)?;
        if let Some(key) = key {
            self.memo().keep_picture(key, file, url.clone());
        }
        Ok(url)
    }

    /// A picture of a device file as a file in the photo folder, named by what it holds;
    /// the file and its URL.
    fn cache_picture(&self, name: &str, bytes: &[u8]) -> Result<(PathBuf, String), String> {
        let tag = sha1_hex(bytes, 40);
        let ext = Path::new(name)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        let dest = self.photo_cache.join(format!("{}{ext}", &tag[..16]));
        if !dest.is_file() {
            std::fs::create_dir_all(&self.photo_cache).map_err(|e| e.to_string())?;
            std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
        }
        let url = as_uri(&dest);
        Ok((dest, url))
    }

    /// The photo shown for a configuration or a stick, as a file URL ("" for none).
    fn photo_url_of(&self, rows: &Rows, key: &str) -> String {
        if let Some(device) = rows.stick(key) {
            let module = rows
                .device(device)
                .map(|row| row.module.clone())
                .unwrap_or_default();
            return LibraryOwners::device_photo(self, &module);
        }
        match self.take_photo(key) {
            Ok(path) if !path.is_empty() => as_uri(Path::new(&path)),
            _ => String::new(),
        }
    }

    /// `compare(left, right)`'s answer.
    pub(super) fn compare_answer(&self, left: &str, right: &str) -> Value {
        self.with_world(|world| {
            let rows = self.rows();
            let sides = (
                self.read_contents(world, &rows, left),
                self.read_contents(world, &rows, right),
            );
            let (l, r) = match sides {
                (Ok(l), Ok(r)) => (l, r),
                (Err(why), _) => return failed(left, why),
                (_, Err(why)) => return failed(right, why),
            };
            let mut map = object(compare(&l, &r).json());
            map.insert("ok".into(), json!(true));
            map.insert("error".into(), json!(""));
            map.insert(
                "left".into(),
                json!({"key": left, "title": Self::title_in(&rows, left)}),
            );
            map.insert(
                "right".into(),
                json!({"key": right, "title": Self::title_in(&rows, right)}),
            );
            Value::Object(map)
        })
    }

    /// The device file at `path` as bytes, with its name and stem; `Err`: why not.
    fn read_gmap(&self, path: &Path) -> Result<(String, String, Vec<u8>), String> {
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_gmap = path
            .extension()
            .is_some_and(|e| format!(".{}", e.to_string_lossy().to_lowercase()) == GMAP_EXT);
        if !is_gmap {
            return Err("This isn't a device file.".to_owned());
        }
        // `_bg("read device file", path.read_bytes)`: on a program thread inside the Device
        // Library's changes (10 section 6).
        let owned = path.to_path_buf();
        let read = background("read device file", move || {
            std::fs::read(&owned).map_err(|e| os_strerror(&e, OsStyle::Errno))
        })
        .unwrap_or_else(Err);
        let data = read.map_err(|why| {
            log::warn!(target: "system", "{file_name} could not be read ({why}).");
            "This file can't be read. Check that it's the right file and try again.".to_owned()
        })?;
        let stem = path
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok((file_name, stem, data))
    }

    /// `look_at_file(path)`'s answer (S76).
    pub(super) fn look_at(&self, path: &Path) -> Value {
        let (file, stem, data) = match self.read_gmap(path) {
            Ok(found) => found,
            Err(why) => return json!({"ok": false, "error": why}),
        };
        match self.host.library().look_at_pack(&file, &stem, &data) {
            Err(why) => json!({"ok": false, "error": why}),
            Ok(look) => json!({
                "ok": true,
                "error": "",
                "file": file,
                "name": look.name,
                "madeBy": look.made_by,
                "description": look.description,
                "made": look.made,
                "device": look.device,
                "guid": look.guid,
                "holds": look.holds,
                "modes": look.modes,
                "actions": look.actions,
                "suggested": look.suggested,
            }),
        }
    }

    /// `import_configuration`: the device file stored onto the stick `(name, guid)` ("" and
    /// "": a separate device) with the texts `(name, made by, description)` (S76).
    pub(super) fn import_onto(
        &self,
        path: &Path,
        stick: &(String, String),
        texts: &(String, String, String),
    ) -> LibResult {
        let (file, stem, data) = match self.read_gmap(path) {
            Ok(found) => found,
            Err(error) => {
                return LibResult {
                    error,
                    ..LibResult::default()
                }
            }
        };
        let onto = (!stick.0.is_empty() || !stick.1.is_empty()).then(|| stick.clone());
        let texts = ImportTexts {
            name: texts.0.clone(),
            made_by: texts.1.clone(),
            description: texts.2.clone(),
            onto,
        };
        self.host.library().import_pack(&file, &stem, &data, &texts)
    }

    /// What the stick's settings and the profile its active configuration names look like
    /// now, so that a read of `edited` can be kept: a saved profile by its file (path, time,
    /// size), the open one by its identity and edit count, and the module folder's files.
    fn edited_stamp(&self, device: &DeviceRow, active: &Active) -> String {
        let open = active.profile.is_empty()
            || active.profile == "."
            || self.host.profiles().is_open_path(&active.profile);
        let bindings = if open {
            let (id, edits) = self
                .host
                .profile()
                .with_open(|model| (model.id(), model.edit_count()));
            format!("open:{id}:{edits}")
        } else {
            file_stamp(Path::new(&active.profile))
        };
        format!(
            "{}|{}|{}|{}|{bindings}|{}|{}",
            active.setup,
            active.profile,
            active.module,
            active.bindings,
            device.module,
            folder_stamp(&self.modules.join(&device.module), 2),
        )
    }

    /// `(active setup, module edited, bindings edited)` of a device; kept while the stamp
    /// is the same.
    fn edited_of(&self, device: &DeviceRow) -> Option<(String, bool, bool)> {
        let active = device.active.as_ref()?;
        let stamp = self.edited_stamp(device, active);
        if let Some(memo) = self.memo().edited.get(&device.key) {
            if memo.stamp == stamp {
                return memo.edited.clone();
            }
        }
        let found = self
            .with_world(|world| self.host.edited(world, device))
            .map(|e| (e.setup, e.module, e.bindings));
        // No answer for a stick that has an active configuration is a read that failed:
        // it is asked again next time.
        if found.is_some() {
            self.memo().edited.insert(
                device.key.clone(),
                EditedMemo {
                    stamp,
                    edited: found.clone(),
                },
            );
        }
        found
    }

    /// `edited(device_key)`'s answer: `{setup, module, bindings}` or `{}`.
    pub(super) fn edited_answer(&self, device_key: &str) -> Value {
        let Some(device) = self.host.library().device(device_key) else {
            return json!({});
        };
        match self.edited_of(&device) {
            Some((setup, module, bindings)) => {
                json!({"setup": setup, "module": module, "bindings": bindings})
            }
            None => json!({}),
        }
    }
}
