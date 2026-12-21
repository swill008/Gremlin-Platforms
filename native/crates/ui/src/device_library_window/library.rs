// SPDX-License-Identifier: GPL-3.0-only

//! The list's state ([`Library`]): what the model keeps for the list, the selection and the
//! details, with its read, the rows and the properties QML shows. The selection, the details
//! and the lookups are in the files of this folder.

mod details;
mod lookups;
mod selection;

use std::collections::{HashMap, HashSet};

use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use crate::device_library_window::{
    built_in_icon, count_text, date, fold_key, get, get_or, image_url, inputs_text, is_autosave,
    py_str, s, setup_sub, size_text, stamp, state_label, str_or_empty, truthy, twin_label, Reads,
    FILTERS,
};

/// What the model keeps for the list, the selection and the details, and every rule on it.
#[derive(Debug, Clone)]
pub struct Library {
    pub devices: Vec<Value>,
    pub settings: Map<String, Value>,
    pub open: HashSet<String>,
    pub selected: String,
    pub picked: Vec<String>,
    /// The state filters and "autosaves", in `FILTERS` order.
    pub filters: Vec<(String, bool)>,
    pub search: String,
    pub matches: Option<HashSet<String>>,
    pub size: Option<i64>,
    pub seen: HashSet<String>,
    pub rows: Vec<Value>,
    /// A change is running: `refresh` waits for it.
    pub busy: bool,
    inputs: HashMap<String, String>,
    photos: HashMap<String, String>,
    thumbs: HashMap<String, String>,
    /// Device key -> its active configuration was edited since it was saved.
    edits: HashMap<String, bool>,
}

impl Default for Library {
    fn default() -> Self {
        Self::new()
    }
}

impl Library {
    pub fn new() -> Library {
        let mut settings = Map::new();
        settings.insert("keep".to_owned(), json!(10));
        settings.insert("default_parts".to_owned(), json!([]));
        settings.insert("folder".to_owned(), json!(""));
        Library {
            devices: Vec::new(),
            settings,
            open: HashSet::new(),
            selected: String::new(),
            picked: Vec::new(),
            filters: FILTERS.iter().map(|f| ((*f).to_owned(), true)).collect(),
            search: String::new(),
            matches: None,
            size: None,
            seen: HashSet::new(),
            rows: Vec::new(),
            busy: false,
            inputs: HashMap::new(),
            photos: HashMap::new(),
            thumbs: HashMap::new(),
            edits: HashMap::new(),
        }
    }

    fn filter(&self, name: &str) -> Option<bool> {
        self.filters
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, on)| *on)
    }

    fn key_of(item: &Value) -> String {
        s(item, "key", "")
    }

    fn setups_of(dev: &Value) -> Vec<Value> {
        get(dev, "setups")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    }

    /// Reads the Library again (`refresh`): `devices` and `settings` are what the owner gave
    /// (`None`: it failed; a failed list is empty, failed settings are kept). Returns the guids
    /// to tell the Library as seen (the plugged-in sticks when that set changed, with the
    /// ones just unplugged), or `None` when the set did not change. While a change runs
    /// (`busy`) nothing happens and `None` comes back.
    pub fn refresh(
        &mut self,
        devices: Option<Vec<Value>>,
        settings: Option<Map<String, Value>>,
        reads: &mut dyn Reads,
    ) -> Option<Vec<String>> {
        if self.busy {
            return None;
        }
        self.devices = devices.unwrap_or_default();
        if let Some(settings) = settings {
            self.settings = settings;
        }
        if !self.search.is_empty() {
            self.matches = Some(self.search_keys(&self.search.clone(), reads));
        }
        let mut keys: HashSet<String> = HashSet::new();
        for dev in &self.devices {
            keys.insert(Self::key_of(dev));
            for setup in Self::setups_of(dev) {
                keys.insert(Self::key_of(&setup));
                if is_autosave(&setup) {
                    keys.insert(fold_key(&Self::key_of(dev)));
                }
            }
        }
        self.open.retain(|k| keys.contains(k));
        if !self.selected.is_empty() && !keys.contains(&self.selected) {
            self.selected.clear();
        }
        self.picked.retain(|k| keys.contains(k));
        if !self.selected.is_empty() && !self.picked.contains(&self.selected) {
            self.picked = vec![self.selected.clone()];
        }
        self.inputs.clear();
        self.photos.clear();
        self.thumbs.clear();
        self.edits.clear();
        let noted = self.note_seen();
        if let Some(changed) = &noted {
            reads.note_seen(changed);
        }
        self.rebuild(reads);
        noted
    }

    /// `_note_seen`: the sticks plugged in now; the guids to tell the Library when the set
    /// changed (sorted, with the ones just unplugged).
    pub fn note_seen(&mut self) -> Option<Vec<String>> {
        let now: HashSet<String> = self
            .devices
            .iter()
            .filter(|d| get(d, "state").and_then(Value::as_str) == Some("connected"))
            .filter(|d| truthy(get(d, "guid")))
            .map(|d| s(d, "guid", ""))
            .collect();
        if now == self.seen {
            return None;
        }
        let mut changed: Vec<String> = now.union(&self.seen).cloned().collect();
        changed.sort();
        self.seen = now;
        Some(changed)
    }

    fn search_keys(&self, text: &str, reads: &mut dyn Reads) -> HashSet<String> {
        reads
            .search(text)
            .map(|v| v.into_iter().collect())
            .unwrap_or_default()
    }

    fn inputs_of(&mut self, key: &str, reads: &mut dyn Reads) -> String {
        if !self.inputs.contains_key(key) {
            let text = inputs_text(reads.inputs(key).as_ref());
            self.inputs.insert(key.to_owned(), text);
        }
        self.inputs[key].clone()
    }

    fn photo_of(&mut self, key: &str, reads: &mut dyn Reads) -> String {
        if !self.photos.contains_key(key) {
            let path = reads.photo(key).unwrap_or_default();
            self.photos.insert(key.to_owned(), path);
        }
        self.photos[key].clone()
    }

    /// A device row's small picture (S6): its module's shown picture as a URL, "" for none.
    fn thumb_of(&mut self, folder: &str, reads: &mut dyn Reads) -> String {
        if folder.is_empty() {
            return String::new();
        }
        if !self.thumbs.contains_key(folder) {
            let url = reads
                .device_photo(folder)
                .map(|p| image_url(&p))
                .unwrap_or_default();
            self.thumbs.insert(folder.to_owned(), url);
        }
        self.thumbs[folder].clone()
    }

    /// The device's active configuration was edited since it was saved (10 S82): asked of
    /// the owner once per read of the Library.
    fn edited_of(&mut self, dev: &Value, reads: &mut dyn Reads) -> bool {
        let active = str_or_empty(dev, "active");
        if active.is_empty() {
            return false;
        }
        let key = Self::key_of(dev);
        if !self.edits.contains_key(&key) {
            let got = reads.edited(&key).unwrap_or(Value::Null);
            let edited = str_or_empty(&got, "setup") == active
                && (truthy(get(&got, "module")) || truthy(get(&got, "bindings")));
            self.edits.insert(key.clone(), edited);
        }
        self.edits[&key]
    }

    /// Rebuilds the rows (`_rebuild`): state filters (never on built-in inputs), the search
    /// matches (a matching configuration opens its device, a matching autosaved one also the
    /// device's fold), open devices listing their configurations and, under them, the folding
    /// line of the autosaved ones (10 S74).
    pub fn rebuild(&mut self, reads: &mut dyn Reads) {
        let mut rows: Vec<Value> = Vec::new();
        let names: Vec<String> = self
            .devices
            .iter()
            .map(|d| pytext::casefold(&s(d, "name", "")))
            .collect();
        let devices = self.devices.clone();
        for dev in &devices {
            let state = get_or(dev, "state", json!("not_connected"));
            let built_in = truthy(get(dev, "builtIn"));
            let state_on = state
                .as_str()
                .is_none_or(|n| self.filter(n).unwrap_or(true));
            if !built_in && !state_on {
                continue;
            }
            let mut setups = Self::setups_of(dev);
            let key = Self::key_of(dev);
            let mut opened = self.open.contains(&key);
            let mut fold_hit = false;
            if let Some(matches) = &self.matches {
                let hits: Vec<Value> = setups
                    .iter()
                    .filter(|st| matches.contains(&Self::key_of(st)))
                    .cloned()
                    .collect();
                if !matches.contains(&key) {
                    if hits.is_empty() {
                        continue;
                    }
                    setups = hits.clone();
                }
                opened = opened || !hits.is_empty();
                fold_hit = hits.iter().any(is_autosave);
            }
            let count = Self::setups_of(dev)
                .iter()
                .filter(|st| !is_autosave(st))
                .count() as i64;
            let module = if truthy(get(dev, "module")) {
                s(dev, "module", "")
            } else {
                String::new()
            };
            let section = if built_in { "builtin" } else { "" };
            rows.push(json!({
                "kind": "device",
                "key": key,
                "device": key,
                "name": get_or(dev, "name", json!("")),
                "label": twin_label(dev, &names),
                "description": get_or(dev, "description", json!("")),
                "state": state,
                "stateLabel": state_label(&state),
                "count": count,
                "countText": count_text(count),
                "open": opened,
                "hasChildren": !Self::setups_of(dev).is_empty(),
                "builtIn": built_in,
                "icon": built_in_icon(dev),
                "photo": self.thumb_of(&module, reads),
                "section": section,
            }));
            if !opened {
                continue;
            }
            let active = str_or_empty(dev, "active");
            let edited = self.edited_of(dev, reads);
            let (autosaved, own): (Vec<Value>, Vec<Value>) =
                setups.into_iter().partition(is_autosave);
            let row_of = |setup: &Value| {
                let setup_key = Self::key_of(setup);
                let is_active = !active.is_empty() && setup_key == active;
                let name = str_or_empty(setup, "name");
                json!({
                    "kind": "setup",
                    "key": setup_key,
                    "device": key,
                    "name": name,
                    "title": str_or_empty(setup, "title"),
                    "unnamed": name.is_empty(),
                    "description": get_or(setup, "description", json!("")),
                    "sub": setup_sub(setup, is_active && edited),
                    "date": date(stamp(setup)),
                    "active": is_active,
                    "edited": is_active && edited,
                    "autosave": is_autosave(setup),
                    "state": state,
                    "builtIn": built_in,
                    "section": section,
                })
            };
            rows.extend(own.iter().map(row_of));
            if autosaved.is_empty() {
                continue;
            }
            let fold = fold_key(&key);
            let fold_open = fold_hit || self.open.contains(&fold);
            rows.push(json!({
                "kind": "fold",
                "key": fold,
                "device": key,
                "label": format!("Autosaved Configurations ({})", autosaved.len()),
                "date": date(stamp(&autosaved[0])),
                "open": fold_open,
                "state": state,
                "builtIn": built_in,
                "section": section,
            }));
            if fold_open {
                rows.extend(autosaved.iter().map(row_of));
            }
        }
        self.rows = rows;
    }

    /// `_device(key)`.
    pub fn device(&self, key: &str) -> Option<&Value> {
        self.devices.iter().find(|d| Self::key_of(d) == key)
    }

    /// `_setup(key)`: the device and the saved setup.
    pub fn setup(&self, key: &str) -> Option<(&Value, Value)> {
        for dev in &self.devices {
            for setup in Self::setups_of(dev) {
                if Self::key_of(&setup) == key {
                    return Some((dev, setup));
                }
            }
        }
        None
    }

    /// `_kind(key)`.
    pub fn kind(&self, key: &str) -> &'static str {
        if self.device(key).is_some() {
            "device"
        } else {
            "setup"
        }
    }

    /// `filters`: name to on, in `FILTERS` order.
    pub fn filters_map(&self) -> Value {
        Value::Object(
            self.filters
                .iter()
                .map(|(n, on)| (n.clone(), json!(on)))
                .collect(),
        )
    }

    /// `statusText`: "5 devices · 6 configurations     Autosaved: the newest 10 per stick     Library: 48 MB".
    pub fn status_text(&self) -> String {
        let devices = self.devices.len();
        let setups: i64 = self
            .devices
            .iter()
            .flat_map(Self::setups_of)
            .filter(|st| !is_autosave(st))
            .count() as i64;
        let mut parts = vec![
            format!(
                "{devices} device{} \u{b7} {}",
                if devices == 1 { "" } else { "s" },
                count_text(setups).to_lowercase()
            ),
            format!(
                "Autosaved: the newest {} per stick",
                self.settings
                    .get("keep")
                    .map_or_else(|| "10".to_owned(), py_str)
            ),
        ];
        if let Some(size) = self.size {
            parts.push(format!("Library: {}", size_text(size)));
        }
        parts.join("     ")
    }

    /// `folderText`.
    pub fn folder_text(&self) -> String {
        self.settings.get("folder").map_or_else(String::new, py_str)
    }

    /// `_take_size`: a measured size (negative: unknown).
    pub fn take_size(&mut self, value: i64) {
        self.size = (value >= 0).then_some(value);
    }
}
