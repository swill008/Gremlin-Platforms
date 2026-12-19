// SPDX-License-Identifier: GPL-3.0-only

//! The configurations side of the Device Library's owners (10 S72-S82): looking inside a
//! configuration or a stick's settings now (contents, Device Map, compare), reading a device
//! file before it is imported, importing onto a chosen stick and the "edited since saved"
//! answer. [`AppLibraryOwners`] delegates here; everything is for looking at except the
//! import.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use gremlin_core::fingerprint::sha1_hex;
use gremlin_core::library::{
    os_strerror, setup_title, Active, DeviceRow, ImportTexts, LibResult, OsStyle, GMAP_EXT,
};
use gremlin_core::library_build::as_uri;
use gremlin_core::library_contents::{compare, need_state, Contents, MapLabel};
use gremlin_core::library_copy::ProfilePort;
use gremlin_core::library_profiles::background;
use gremlin_core::modules::guid_key;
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
pub(super) struct EditedMemo {
    stamp: String,
    edited: Option<(String, bool, bool)>,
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

impl AppLibraryOwners {
    /// The device that has the configuration `key`, and the configuration.
    fn setup_of(&self, key: &str) -> Option<(DeviceRow, gremlin_core::library::SetupRow)> {
        self.host
            .library()
            .devices()
            .into_iter()
            .find_map(|device| {
                let setup = device.setups.iter().find(|s| s.key == key)?.clone();
                Some((device, setup))
            })
    }

    /// The shown title of a configuration; the stick's settings now have their own.
    pub(super) fn setup_title_of(&self, key: &str) -> String {
        if key.starts_with(NOW) {
            return NOW_TITLE.to_owned();
        }
        self.setup_of(key)
            .map(|(_, setup)| setup_title(&setup))
            .unwrap_or_default()
    }

    /// The device file `key` names: a configuration's, or the settings now of the device
    /// `now:<key>` or `<key>` (a device).
    fn bytes_of(&self, world: &StoreWorld<'_>, key: &str) -> Result<Vec<u8>, String> {
        let device = key
            .strip_prefix(NOW)
            .or_else(|| self.host.library().device(key).is_some().then_some(key));
        if let Some(device) = device {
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

    fn read_contents(&self, world: &StoreWorld<'_>, key: &str) -> Result<Contents, String> {
        let bytes = self.bytes_of(world, key)?;
        let facts = self
            .host
            .profile()
            .facts()
            .ok_or_else(|| "The program can't read configurations yet.".to_owned())?;
        Contents::read(&bytes, &*facts)
    }

    /// `contents(key)`'s answer.
    pub(super) fn contents_answer(&self, key: &str) -> Value {
        self.with_world(|world| {
            let contents = match self.read_contents(world, key) {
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
            map.insert("diff".into(), self.diff_of(world, key, contents));
            if let Some(device) = self.host.library().device(key) {
                let (profiles, attention) = self.device_extras(&device, &map);
                map.insert("profiles".into(), profiles);
                map.insert("attention".into(), attention);
            }
            Value::Object(map)
        })
    }

    /// How `key` differs from the active configuration of its stick (S78): a configuration
    /// from the active one; a stick, or its active configuration, from the stored active one
    /// when it has been edited. Null when there is nothing to show.
    fn diff_of(&self, world: &StoreWorld<'_>, key: &str, contents: Contents) -> Value {
        let (device, setup) = match self.setup_of(key) {
            Some((device, setup)) => (device, Some(setup)),
            None => match self.host.library().device(key) {
                Some(device) => (device, None),
                None => return Value::Null,
            },
        };
        let Some(Active { setup: active, .. }) = device.active.clone() else {
            return Value::Null;
        };
        let other = setup.as_ref().is_some_and(|s| s.key != active);
        let (left, right) = if other {
            // Another configuration: the stick as it is now is the left side, as in Compare.
            match self.read_contents(world, &format!("{NOW}{}", device.key)) {
                Ok(left) => (left, contents),
                Err(_) => return Value::Null,
            }
        } else {
            if !self
                .edited_of(&device)
                .is_some_and(|(_, module, bindings)| module || bindings)
            {
                return Value::Null;
            }
            if setup.is_some() {
                // The active configuration against the stick now.
                match self.read_contents(world, &format!("{NOW}{}", device.key)) {
                    Ok(now) => (contents, now),
                    Err(_) => return Value::Null,
                }
            } else {
                match self.read_contents(world, &active) {
                    Ok(stored) => (stored, contents),
                    Err(_) => return Value::Null,
                }
            }
        };
        let diff = object(compare(&left, &right).json());
        json!({
            "key": active,
            "title": self.setup_title_of(&active),
            "counts": diff.get("counts").cloned().unwrap_or(Value::Null),
        })
    }

    /// A device's "Used in these profiles" and "Needs attention" (S78).
    fn device_extras(&self, device: &DeviceRow, contents: &Map<String, Value>) -> (Value, Value) {
        let profiles = self.host.profiles();
        let guids = [device.guid.clone()];
        let open = profiles.open_profile_row(&guids, false);
        let open_path = open.as_ref().map(|r| r.path.clone()).unwrap_or_default();
        let mut rows: Vec<_> = open.into_iter().collect();
        rows.extend(profiles.saved_profiles_using(&guids, &open_path));
        let rows: Vec<Value> = rows
            .into_iter()
            .filter(|row| row.problem.is_empty())
            .map(|row| {
                let mut modes = 0usize;
                let read = profiles.read(&row.path, &mut |model| {
                    modes = modes_of(model, &device.guid);
                });
                if let Err(why) = read {
                    log::warn!(target: "system", "Device Library: {} not read ({why})", row.name);
                }
                json!({
                    "name": row.name,
                    "open": row.open,
                    "modes": modes,
                    "actions": row.actions,
                })
            })
            .collect();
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
            let contents = match self.read_contents(world, key) {
                Ok(contents) => contents,
                Err(why) => return failed(key, why),
            };
            let doc = contents.map(mode, show);
            let mut urls = HashMap::new();
            for (name, bytes) in &doc.pictures {
                match self.cache_picture(name, bytes) {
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
                "photo": self.photo_url_of(key),
            })
        })
    }

    /// A picture of a device file as a file in the photo folder, named by what it holds;
    /// its file URL.
    fn cache_picture(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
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
        Ok(as_uri(&dest))
    }

    /// The photo shown for a configuration or a stick, as a file URL ("" for none).
    fn photo_url_of(&self, key: &str) -> String {
        let device = key
            .strip_prefix(NOW)
            .or_else(|| self.host.library().device(key).is_some().then_some(key));
        if let Some(device) = device {
            let module = self
                .host
                .library()
                .device(device)
                .map(|row| row.module)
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
            let sides = (
                self.read_contents(world, left),
                self.read_contents(world, right),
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
                json!({"key": left, "title": self.setup_title_of(left)}),
            );
            map.insert(
                "right".into(),
                json!({"key": right, "title": self.setup_title_of(right)}),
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

    /// What a stick's saved profile and module folder look like now, so that a read of
    /// `edited` can be kept; None while the active configuration's bindings are the open
    /// profile's (they change in memory without a file).
    fn edited_stamp(&self, device: &DeviceRow, active: &Active) -> Option<String> {
        let open = active.profile.is_empty()
            || active.profile == "."
            || self.host.profiles().is_open_path(&active.profile);
        if open {
            return None;
        }
        Some(format!(
            "{}|{}|{}|{}|{}|{}|{}",
            active.setup,
            active.profile,
            active.module,
            active.bindings,
            file_stamp(Path::new(&active.profile)),
            device.module,
            folder_stamp(&self.modules.join(&device.module), 2),
        ))
    }

    /// `(active setup, module edited, bindings edited)` of a device; cached for a saved
    /// profile by its path, time and size and the module folder's files.
    fn edited_of(&self, device: &DeviceRow) -> Option<(String, bool, bool)> {
        let active = device.active.as_ref()?;
        let stamp = self.edited_stamp(device, active);
        if let Some(stamp) = &stamp {
            let cache = self
                .edited_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(memo) = cache.get(&device.key) {
                if memo.stamp == *stamp {
                    return memo.edited.clone();
                }
            }
        }
        let found = self
            .with_world(|world| self.host.edited(world, device))
            .map(|e| (e.setup, e.module, e.bindings));
        let mut cache = self
            .edited_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match stamp {
            Some(stamp) => {
                cache.insert(
                    device.key.clone(),
                    EditedMemo {
                        stamp,
                        edited: found.clone(),
                    },
                );
            }
            None => {
                cache.remove(&device.key);
            }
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
