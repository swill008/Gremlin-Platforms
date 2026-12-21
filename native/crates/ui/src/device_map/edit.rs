// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's load, save and edit rules (`hardware_profile.py`:
//! `load`, `save`, `saveUi`, `_own_refs`, the edit's temporary folder, `imageUrl`,
//! `hasDeviceImage`, `imageAspect`, `pictureSize`, the recent colours and the last picture
//! folder). A second `impl` block of [`HardwareRules`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use gremlin_core::config::{PropertyType, Value as CfgValue};
use gremlin_core::modules::is_output_name;
use gremlin_core::py_repr::value_str;
use gremlin_core::pyjson;
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::hardware::{is_hex_colour, page_size, Change, HardwareRules, StageSrc};
use super::options;
use super::pictures::{find_picture, is_picture, normal_ref, picture_ref, PICTURES};
use super::pynum::truthy;

/// `store.DEVICE_IMAGE_KEY`.
pub const DEVICE_IMAGE_KEY: &str = "deviceImage";
/// `store.STATE_FILE`.
pub const STATE_FILE: &str = "state.json";
/// `_RECENT_COLOURS`: the number kept when the option can't be read.
pub const RECENT_COLOURS: usize = 10;
/// The recent colours' setting.
pub const RECENT_KEY: (&str, &str, &str) = ("global", "internal", "device-map-recent-colours");
/// `_PICTURE_FOLDER`.
pub const PICTURE_FOLDER: (&str, &str, &str) = ("global", "internal", "device-map-picture-folder");
/// `_PICTURE_SIZE_CACHE`.
pub const PICTURE_SIZE_CACHE: usize = 256;

/// `Path.as_uri()` of an absolute path ("" for a relative one, where Python raises).
pub fn as_uri(path: &Path) -> String {
    let text = path.display().to_string().replace('\u{5c}', "/");
    let bytes = text.as_bytes();
    let quote = |s: &str| {
        let mut out = String::new();
        for b in s.bytes() {
            if b.is_ascii_alphanumeric() || b"_.-~/".contains(&b) {
                out.push(char::from(b));
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out
    };
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        format!("file:///{}:{}", &text[..1], quote(&text[2..]))
    } else if text.starts_with("//") {
        format!("file:{}", quote(&text))
    } else if text.starts_with('/') {
        format!("file://{}", quote(&text))
    } else {
        String::new()
    }
}

/// A step into a JSON document: an object's key or an array's index.
#[derive(Clone)]
enum Seg {
    Key(String),
    Idx(usize),
}

/// The value at `path` in `root`.
fn navigate<'a>(root: &'a mut Value, path: &[Seg]) -> Option<&'a mut Value> {
    let mut cur = root;
    for seg in path {
        cur = match seg {
            Seg::Key(k) => cur.get_mut(k.as_str())?,
            Seg::Idx(i) => cur.get_mut(*i)?,
        };
    }
    Some(cur)
}

/// `Path.resolve()`: symbolic links and `..` resolved, a missing tail kept as it is.
fn resolve(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut head = absolute.as_path();
    loop {
        if let Ok(real) = head.canonicalize() {
            let mut out = real;
            for part in tail.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (head.parent(), head.file_name()) {
            (Some(parent), Some(name)) => {
                tail.push(name.to_os_string());
                head = parent;
            }
            _ => return absolute,
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `store.device_image_ref(doc)`: the device's uploaded image as the
/// module file names it ("pictures/<file>"), "" when none.
pub fn device_image_ref(doc: &Map<String, Value>) -> String {
    match doc.get(DEVICE_IMAGE_KEY) {
        Some(Value::String(s)) => normal_ref(s),
        _ => String::new(),
    }
}

/// What `pictureSize` answers for a picture: the cache key and the answer.
#[derive(Default)]
pub struct PictureSizes {
    cache: HashMap<(String, i64), (i64, i64)>,
}

impl PictureSizes {
    /// `pictureSize(url)`: {w, h}; `to_local` is `to_local_path`, `qrc_size` Qt's reader of a
    /// program resource (`qrc:`), `file_size` `store.picture_size`.
    pub fn size_of(
        &mut self,
        url: &str,
        to_local: &dyn Fn(&str) -> PathBuf,
        qrc_size: &dyn Fn(&str) -> (i64, i64),
        file_size: &dyn Fn(&Path) -> (i64, i64),
    ) -> Value {
        let text = pytext::strip(url);
        if text.is_empty() {
            return json!({"w": 0, "h": 0});
        }
        let (source, stamp) = if let Some(rest) = text.strip_prefix("qrc") {
            (rest.to_owned(), 0_i64)
        } else {
            let local = to_local(text);
            let stamp = std::fs::metadata(&local)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX));
            match stamp {
                Some(s) => (local.to_string_lossy().into_owned(), s),
                None => return json!({"w": 0, "h": 0}),
            }
        };
        let key = (source.clone(), stamp);
        let size = match self.cache.get(&key) {
            Some(size) => *size,
            None => {
                let size = if text.starts_with("qrc:") {
                    qrc_size(&source)
                } else {
                    file_size(Path::new(&source))
                };
                if self.cache.len() >= PICTURE_SIZE_CACHE {
                    self.cache.clear();
                }
                self.cache.insert(key, size);
                size
            }
        };
        json!({"w": size.0, "h": size.1})
    }
}

impl HardwareRules<'_> {
    // --- the edit's temporary folder -------------------------------------------------------

    fn editing(&mut self, device_name: &str, owner: Option<&str>) -> bool {
        let name = self.name(device_name);
        let owner = owner.map_or_else(|| self.owner(), str::to_owned);
        let temp = self.store.edit_temp_dir(&name, &self.device_guid(), &owner);
        temp.join(STATE_FILE).is_file()
    }

    /// `beginEditFor`: an edit starts (or goes on: one already open is kept).
    pub fn begin_edit_for(&mut self, device_name: &str, owner: &str) {
        self.assign(|f| f.owner = owner.to_owned());
        let name = self.name(device_name);
        if self.editing(&name, None) {
            return;
        }
        if let Err(e) = self
            .store
            .begin_edit(&name, &self.device_guid(), &self.owner())
        {
            self.store
                .warn(&format!("Edit of {name}: no temporary folder ({})", e.0));
        }
    }

    /// `editActiveFor`.
    pub fn edit_active_for(&mut self, device_name: &str, owner: &str) -> bool {
        self.editing(device_name, Some(owner))
    }

    /// `cancelEditFor`: Cancel, Discard or closing: the edit's temporary folder goes and with
    /// it every picture the edit added. True when there was one.
    pub fn cancel_edit_for(&mut self, device_name: &str, owner: &str) -> bool {
        let name = self.name(device_name);
        let had = self.editing(&name, Some(owner));
        self.store.cancel_edit(&name, &self.device_guid(), owner);
        // The mapping editor's edit ends here (07 S106): the pictures its map no longer
        // names go now, not at Save, so Undo after a Save could bring one back.
        if owner.is_empty() {
            self.store
                .remove_unused_pictures(&name, &self.device_guid());
        }
        if had {
            let who = if owner.is_empty() {
                "Device Mapping Editor"
            } else {
                "Configure Module"
            };
            self.store.trace("SAVE", who, "cancelEdit", &name, "ok");
        }
        had
    }

    /// `recoverEditFor`: after a crash: the store's word, "" when there was none.
    pub fn recover_edit_for(&mut self, device_name: &str, owner: &str) -> String {
        let name = self.name(device_name);
        let result = self.store.recover_edit(&name, &self.device_guid(), owner);
        // The mapping editor's Save leaves unused pictures until its edit ends; after a
        // crash the next look at the device removes what that edit left (07 S106). A recovery
        // copy waiting ("kept") still names its own.
        if owner.is_empty() {
            self.store
                .remove_unused_pictures(&name, &self.device_guid());
        }
        result
    }

    /// `commitEditFor`: Module Setup's Save or Delete File: whatever of its edit is left is
    /// finished with no change of its own. The error, or "".
    pub fn commit_edit_for(&mut self, device_name: &str, owner: &str) -> String {
        let name = self.name(device_name);
        if !self.editing(&name, Some(owner)) {
            return String::new();
        }
        if !self.file_path(&name).is_file() {
            self.store.cancel_edit(&name, &self.device_guid(), owner);
            return String::new();
        }
        let who = if owner.is_empty() {
            "Device Mapping Editor"
        } else {
            "Configure Module"
        };
        self.store
            .commit_edit(&name, &self.device_guid(), Box::new(|_| false), owner, who)
    }

    fn file_path(&mut self, device_name: &str) -> PathBuf {
        let name = self.name(device_name);
        self.store.module_file(&name, &self.device_guid())
    }

    // --- load and save ---------------------------------------------------------------------

    /// `load`: the device's module file text ("" when missing or damaged).
    pub fn load(&mut self, device_name: &str) -> (String, String) {
        let name = self.name(device_name);
        let path = self.file_path(&name);
        self.assign(|f| f.path = path.display().to_string());
        self.signal("pathChanged");
        let shown = path.display().to_string();
        let text = if path.is_file() {
            let text = self.store.read_text(&path);
            let state = if text.is_some() { "ok" } else { "damaged" };
            self.store
                .trace("READ", "Device Mapping Editor", "load", &shown, state);
            text.unwrap_or_default()
        } else {
            self.store
                .trace("READ", "Device Mapping Editor", "load", &shown, "missing");
            String::new()
        };
        self.assign(|f| f.text = text.clone());
        self.signal("documentChanged");
        (text.clone(), text)
    }

    fn after_save(&mut self, path: &Path) {
        self.assign(|f| f.path = path.display().to_string());
        let text = self.store.read_text(path).unwrap_or_default();
        self.assign(|f| f.text = text);
        self.signal("pathChanged");
        self.signal("documentChanged");
    }

    /// `_write_map`: `store.update_path` for the editor's slots: a failed write is false,
    /// logged once; the old file stays whole.
    fn write_map(&mut self, path: &Path, change: Change) -> bool {
        match self
            .store
            .update_path(path, change, "Device Mapping Editor")
        {
            Ok(written) => written,
            Err(e) => {
                self.store.warn(&format!(
                    "Device Mapping Editor not written to {}: {}",
                    path.display(),
                    e.0
                ));
                false
            }
        }
    }

    /// `_own_refs`: points the document's pictures at the device's folder: every reference
    /// becomes "pictures/<file>". A picture from outside it is kept in the edit so Save copies
    /// it in; a missing one keeps its file name.
    pub fn own_refs(&mut self, device_name: &str, payload: &mut Value) {
        let name = self.name(device_name);
        let base = self.store.device_dir(&name, &self.device_guid());
        // The walk is a stack, last pushed first, as Python's: pictures are staged in that
        // order (a second pasted.png gets its number by it).
        let mut stack: Vec<Vec<Seg>> = Vec::new();
        if payload.get("nodes").is_some() {
            stack.push(vec![Seg::Key("nodes".to_owned())]);
        }
        while let Some(path) = stack.pop() {
            let Some(cur) = navigate(payload, &path) else {
                continue;
            };
            let picture_src = match &*cur {
                Value::Object(map) if is_picture(map) => Some(map.get("src").cloned()),
                _ => None,
            };
            if let Some(src) = picture_src {
                let fixed = self.fix_ref(&name, &base, src.as_ref());
                let Some(cur) = navigate(payload, &path) else {
                    continue;
                };
                if let Value::Object(map) = cur {
                    map.insert("src".into(), Value::String(fixed));
                    map.shift_remove("srcUrl");
                    map.shift_remove("lookUrl");
                }
            }
            let Some(cur) = navigate(payload, &path) else {
                continue;
            };
            match &*cur {
                Value::Object(map) => {
                    for key in map.keys() {
                        let mut p = path.clone();
                        p.push(Seg::Key(key.clone()));
                        stack.push(p);
                    }
                }
                Value::Array(items) => {
                    for i in 0..items.len() {
                        let mut p = path.clone();
                        p.push(Seg::Idx(i));
                        stack.push(p);
                    }
                }
                _ => {}
            }
        }
    }

    /// `_own_refs`' `fix(ref)`.
    fn fix_ref(&mut self, name: &str, base: &Path, reference: Option<&Value>) -> String {
        let text = match reference {
            Some(v) if truthy(Some(v)) => pytext::strip(&value_str(v)).to_owned(),
            _ => String::new(),
        };
        if text.is_empty() {
            return String::new();
        }
        let staged = self.staged_dir_if_any(name);
        let Some(found) = self.resolve_existing(&text, Some(base), staged.as_deref()) else {
            let plain = text.replace('\u{5c}', "/");
            let plain = plain
                .split('?')
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
                .to_owned();
            let tail = plain.rsplit('/').next().unwrap_or("").to_owned();
            return if tail.is_empty() {
                String::new()
            } else {
                picture_ref(&tail)
            };
        };
        // `own(found)`: its folder is the device's pictures folder or the edit's waiting one.
        let mut places = vec![base.join(PICTURES)];
        if let Some(staged) = self.staged_dir_if_any(name) {
            places.push(staged);
        }
        let parent = found.parent().map(resolve);
        let own = parent.is_some_and(|p| places.iter().any(|place| resolve(place) == p));
        if own {
            return picture_ref(&file_name(&found));
        }
        let staged_ref = self.stage(name, StageSrc::File(&found), &file_name(&found));
        if staged_ref.is_empty() {
            picture_ref(&file_name(&found))
        } else {
            staged_ref
        }
    }

    fn staged_dir_if_any(&self, name: &str) -> Option<PathBuf> {
        let added = self
            .store
            .staged_dir(name, &self.device_guid(), &self.owner());
        added.is_dir().then_some(added)
    }

    /// `save`: writes the editor's map into the device's module file: its own keys; everything
    /// else in the file (claims, names, calibration, Appearance) stays.
    pub fn save(&mut self, device_name: &str, json_text: &str) -> bool {
        let name = self.name(device_name);
        let path = self.file_path(&name);
        let Ok(mut payload) = pyjson::parse(json_text) else {
            return false;
        };
        let Some(map) = payload.as_object_mut() else {
            return false;
        };
        map.insert("kind".into(), json!("control.hardware"));
        map.insert("device".into(), json!(name));
        map.insert("space".into(), json!("world"));
        for (k, v) in page_size() {
            map.insert(k, v);
        }
        // The device image is not the editor's: the file's own key always stays.
        map.shift_remove(DEVICE_IMAGE_KEY);
        // A damaged module file refuses the save before any picture moves into the device.
        let reason = self.store.damage_of(&path);
        if !reason.is_empty() {
            self.store.trace(
                "SAVE",
                "Device Mapping Editor",
                "save",
                &path.display().to_string(),
                "damaged",
            );
            self.store.report_refused(&path, &reason);
            return false;
        }
        self.own_refs(&name, &mut payload);
        let mut packed = match payload {
            Value::Object(m) => m,
            _ => return false,
        };
        let output = is_output_name(&name);
        let change: Change = Box::new(move |doc: &mut Map<String, Value>| -> bool {
            for (key, value) in doc.iter() {
                if !packed.contains_key(key) {
                    packed.insert(key.clone(), value.clone());
                }
            }
            if output {
                packed.insert("direction".into(), json!("dest"));
            }
            doc.clear();
            for (k, v) in &packed {
                doc.insert(k.clone(), v.clone());
            }
            true
        });
        if self.editing(&name, None) {
            let error = self.store.commit_map_edit(
                &name,
                &self.device_guid(),
                change,
                &self.owner(),
                "Device Mapping Editor",
            );
            if !error.is_empty() {
                self.store.warn(&format!(
                    "Device Mapping Editor not written to {}: {error}",
                    path.display()
                ));
                return false;
            }
        } else {
            if let Err(e) = self.store.ensure_device_dir(&name, &self.device_guid()) {
                self.store.warn(&format!(
                    "Device Mapping Editor not written to {}: {}",
                    path.display(),
                    e.0
                ));
                return false;
            }
            if !self.write_map(&path, change) {
                return false;
            }
        }
        let path = self.file_path(&name);
        self.after_save(&path);
        true
    }

    /// `saveUi`: writes only the ui block; with no module file nothing is written.
    pub fn save_ui(&mut self, device_name: &str, json_text: &str) -> bool {
        let name = self.name(device_name);
        let path = self.file_path(&name);
        let Ok(incoming) = pyjson::parse(json_text) else {
            return false;
        };
        if !incoming.is_object() || !path.is_file() {
            return false;
        }
        let change: Change = Box::new(move |doc: &mut Map<String, Value>| -> bool {
            let ui = match incoming.get("ui") {
                Some(v) => v.clone(),
                None => match doc.get("ui") {
                    Some(v) if truthy(Some(v)) => v.clone(),
                    _ => json!({}),
                },
            };
            doc.insert("ui".into(), ui);
            true
        });
        if !self.write_map(&path, change) {
            return false;
        }
        self.after_save(&path);
        true
    }

    // --- reading ---------------------------------------------------------------------------

    /// `imageUrl`: the file URL of a stored picture, a `file:` / `qrc:` address as it is, else "".
    pub fn image_url(&mut self, stored: &str) -> String {
        if let Some(found) = self.resolve_existing(stored, None, None) {
            if found.is_file() {
                return as_uri(&found);
            }
        }
        let s = pytext::strip(stored).replace('\u{5c}', "/");
        if s.is_empty() {
            return String::new();
        }
        if s.starts_with("file:") || s.starts_with("qrc:") {
            return s;
        }
        String::new()
    }

    /// `hasDeviceImage`: the saved module file names a device image whose file is in the
    /// device's folder.
    pub fn has_device_image(&mut self, device_name: &str) -> bool {
        let name = self.name(device_name);
        let base = self.store.device_dir(&name, &self.device_guid());
        let doc = self.store.read_path(&self.store.module_file_in(&base));
        let reference = device_image_ref(&doc);
        !reference.is_empty() && find_picture(&base, &reference, None).is_some()
    }

    /// `imageAspect`: width / height of a stored picture (1 when unknown).
    pub fn image_aspect(&mut self, stored: &str) -> f64 {
        let Some(found) = self.resolve_existing(stored, None, None) else {
            return 1.0;
        };
        let absolute = std::path::absolute(&found).unwrap_or(found);
        let folder = absolute.parent().map(Path::to_path_buf).unwrap_or_default();
        let (w, h) = self
            .store
            .picture_size(&folder, &absolute.display().to_string());
        if w <= 0 || h <= 0 {
            return 1.0;
        }
        w as f64 / h as f64
    }
}

// --- the recent colours and the picture folder (the settings) --------------------------------

/// `_recent_count`: how many recent colours to keep (Device Map Options > Colours).
pub fn recent_count(cfg: &dyn super::options::Settings) -> usize {
    match options::value(cfg, "recent-colours") {
        Ok(v) => match super::pynum::float_of(&v).filter(|f| f.is_finite()) {
            Some(f) => usize::try_from((f.trunc() as i64).max(1)).unwrap_or(1),
            None => RECENT_COLOURS,
        },
        Err(_) => RECENT_COLOURS,
    }
}

/// `recentColours`: colours last applied in the editor, newest first.
pub fn recent_colours(cfg: &dyn super::options::Settings) -> Vec<String> {
    let stored = cfg.value(RECENT_KEY.0, RECENT_KEY.1, RECENT_KEY.2).ok();
    let list = match stored {
        Some(CfgValue::Json(Value::Array(a))) => a,
        _ => Vec::new(),
    };
    list.iter()
        .filter(|c| is_hex_colour(c))
        .map(value_str)
        .take(recent_count(cfg))
        .collect()
}

/// `noteColour`: puts a colour first in the recent colours (once, at most the option's
/// number). True when `recentColoursChanged` is to be emitted.
pub fn note_colour(cfg: &dyn super::options::Settings, hex_colour: &str) -> bool {
    let colour = pytext::strip(hex_colour).to_uppercase();
    if !is_hex_colour(&Value::String(colour.clone())) {
        return false;
    }
    let mut recent: Vec<String> = recent_colours(cfg)
        .into_iter()
        .filter(|c| c.to_uppercase() != colour)
        .collect();
    recent.insert(0, colour);
    recent.truncate(recent_count(cfg));
    let _ = cfg.set(
        RECENT_KEY.0,
        RECENT_KEY.1,
        RECENT_KEY.2,
        CfgValue::Json(json!(recent)),
    );
    true
}

/// The setting the program registers at start for the recent colours. Not exposed: it is the
/// program's memory, not a setting (gripe 52), as the settings table has it.
#[cfg(test)]
pub fn register_recent_colours(cfg: &dyn super::options::Settings) {
    let _ = cfg.register(
        RECENT_KEY.0,
        RECENT_KEY.1,
        RECENT_KEY.2,
        PropertyType::List,
        CfgValue::Json(json!([])),
        "Colors last applied in the Device Mapping Editor, newest first.",
        Map::new(),
        false,
    );
}

/// `register_options` (hardware_profile): the last picture folder's setting; not exposed (gripe 52).
pub fn register_picture_folder(cfg: &dyn super::options::Settings) {
    let _ = cfg.register(
        PICTURE_FOLDER.0,
        PICTURE_FOLDER.1,
        PICTURE_FOLDER.2,
        PropertyType::String,
        CfgValue::Text(String::new()),
        "Folder Choose Device Image and Import Image last took an image from.",
        Map::new(),
        false,
    );
}

/// `_picture_folder`: the last folder a picture was chosen from (when it is still there), else
/// Pictures, else the home folder.
pub fn picture_folder(
    cfg: &dyn super::options::Settings,
    pictures: Option<&Path>,
    home: &Path,
) -> PathBuf {
    register_picture_folder(cfg);
    let last = match cfg.value(PICTURE_FOLDER.0, PICTURE_FOLDER.1, PICTURE_FOLDER.2) {
        Ok(CfgValue::Text(t)) => t,
        _ => String::new(),
    };
    if !last.is_empty() && Path::new(&last).is_dir() {
        return PathBuf::from(last);
    }
    match pictures {
        Some(p) if !p.as_os_str().is_empty() && p.is_dir() => p.to_path_buf(),
        _ => home.to_path_buf(),
    }
}

/// `notePictureFolder`: a picture was chosen: its folder is where the next one opens.
pub fn note_picture_folder(cfg: &dyn super::options::Settings, chosen: &Path) {
    let Some(folder) = chosen.parent() else {
        return;
    };
    if !folder.is_dir() {
        return;
    }
    register_picture_folder(cfg);
    let _ = cfg.set(
        PICTURE_FOLDER.0,
        PICTURE_FOLDER.1,
        PICTURE_FOLDER.2,
        CfgValue::Text(folder.display().to_string()),
    );
}
