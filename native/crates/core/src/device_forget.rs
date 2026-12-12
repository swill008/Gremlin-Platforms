// SPDX-License-Identifier: GPL-3.0-only

//! J1-D1: `gremlin/device_forget.py` (Remove from Library forgets the device's settings:
//! friendly name, Home card settings, stored calibration; 10 S52, D-10-REMOVE-ALL). The rules
//! live here; what only the program knows (the settings, the names, the History, the card
//! key, the "settings changed" notice) comes through [`ForgetPort`], so the golden test runs
//! the same cases over a fake as the frozen Python did.
//!
//! The order of the port calls is Python's (`test/golden_files/device_forget_expected.json`):
//! the alias rows are read, the aliases forgotten, the changes worked out from the settings,
//! then each setting read and set in turn, then the History entry and the notice. A port
//! call that fails (the Python function raised) stops the steps after it, as the exception
//! did.

use serde_json::{Map, Value as Json};

use crate::error::Result;

/// The Home card settings (`gremlin.ui.module_model` keeps them by card key).
const CARD_SECTION: &str = "display";
const CARD_GROUP: &str = "status";
const HIDDEN: &str = "hidden-slugs";
const ORDER: &str = "card-order";
const SIZES: &str = "card-sizes";
const STACKS: &str = "card-stacks";
const KEPT_STUBS: &str = "kept-stubs";
const CALIBRATION: &str = "calibration";

/// The Device Names settings key (`device_aliases.SECTION / GROUP / NAME`).
pub const ALIAS_KEY: (&str, &str, &str) = ("devices", "display", "aliases");

/// A setting: section, group, name.
pub type Key = (String, String, String);

/// What forgetting a device reads and changes.
pub trait ForgetPort {
    /// `store.card_key(name)`.
    fn card_key(&self, name: &str) -> Result<String>;
    /// `cfg.exists(section, group, name)`.
    fn exists(&self, key: &Key) -> Result<bool>;
    /// `cfg.value(section, group, name)` as JSON.
    fn value(&self, key: &Key) -> Result<Json>;
    /// `cfg.entries(section, group, only_exposed=False)`.
    fn entries(&self, section: &str, group: &str) -> Result<Vec<String>>;
    /// `cfg.set(section, group, name, value)`.
    fn set(&self, key: &Key, value: &Json) -> Result<()>;
    /// `device_aliases._ensure()`, then the stored alias rows.
    fn alias_rows(&self) -> Result<Json>;
    /// `device_aliases.forget(lambda uid: uid == device_id)`.
    fn alias_forget(&self, device_id: &str) -> Result<bool>;
    /// `gremlin.config.settings_history_title(keys)`.
    fn history_title(&self, keys: &[String]) -> Result<String>;
    /// `history.record("settings", title, {"keys": keys}, before, after)`.
    fn history_record(
        &self,
        title: &str,
        keys: &[String],
        before: &Map<String, Json>,
        after: &Map<String, Json>,
    ) -> Result<()>;
    /// `signal.configChanged.emit()`.
    fn config_changed(&self) -> Result<()>;
}

/// `str(uuid.UUID(...)).upper()` of a device id, or "" when it is not one.
pub fn device_id(guid: &str) -> String {
    crate::device_aliases::id_upper(guid).unwrap_or_default()
}

/// `_without`: a comma list without `slug`.
pub fn without(raw: &str, slug: &str) -> String {
    raw.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty() && *p != slug)
        .collect::<Vec<_>>()
        .join(",")
}

/// `_without_size`: card sizes (slug=WxH,...) without `slug`'s.
pub fn without_size(raw: &str, slug: &str) -> String {
    raw.split(',')
        .filter(|p| !p.trim().is_empty() && p.split('=').next().unwrap_or("").trim() != slug)
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(",")
}

/// `_without_stacked`: stacks (a+b|c+d) without `slug`; a stack left with one card ends.
pub fn without_stacked(raw: &str, slug: &str) -> String {
    let mut groups: Vec<String> = Vec::new();
    for part in raw.split('|') {
        let group: Vec<&str> = part
            .split('+')
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != slug)
            .collect();
        if group.len() > 1 {
            groups.push(group.join("+"));
        }
    }
    groups.join("|")
}

/// Python's `str(x or "")` of a stored setting.
fn text_of(value: &Json) -> String {
    match value {
        Json::Null | Json::Bool(false) => String::new(),
        Json::String(s) => s.clone(),
        Json::Number(n) if n.as_f64() == Some(0.0) => String::new(),
        Json::Array(a) if a.is_empty() => String::new(),
        Json::Object(o) if o.is_empty() => String::new(),
        other => crate::py_repr::value_str(other),
    }
}

/// Python `==` of two JSON values (a bool is a number: `True == 1`, `1 == 1.0`).
pub fn py_equal(a: &Json, b: &Json) -> bool {
    fn number(v: &Json) -> Option<f64> {
        match v {
            Json::Bool(b) => Some(f64::from(u8::from(*b))),
            Json::Number(n) => n.as_f64(),
            _ => None,
        }
    }
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        return x == y;
    }
    match (a, b) {
        (Json::Array(x), Json::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| py_equal(p, q))
        }
        (Json::Object(x), Json::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| py_equal(v, w)))
        }
        _ => a == b,
    }
}

fn key3(section: &str, group: &str, name: &str) -> Key {
    (section.to_owned(), group.to_owned(), name.to_owned())
}

/// `_changes`: every setting forgetting the device changes, with its new value, in order.
fn changes(port: &dyn ForgetPort, slug: &str, device_id: &str) -> Result<Vec<(Key, Json)>> {
    let mut out: Vec<(Key, Json)> = Vec::new();
    if !slug.is_empty() {
        type Edit = fn(&str, &str) -> String;
        let edits: [(&str, Edit); 5] = [
            (HIDDEN, without),
            (ORDER, without),
            (KEPT_STUBS, without),
            (SIZES, without_size),
            (STACKS, without_stacked),
        ];
        for (name, edit) in edits {
            let key = key3(CARD_SECTION, CARD_GROUP, name);
            if !port.exists(&key)? {
                continue;
            }
            let raw = text_of(&port.value(&key)?);
            let new = edit(&raw, slug);
            if new != raw {
                out.push((key, Json::String(new)));
            }
        }
    }
    if !device_id.is_empty() {
        let default = serde_json::json!([-32768, 0, 0, 32767, true]);
        for axis in port.entries(CALIBRATION, device_id)? {
            let key = key3(CALIBRATION, device_id, &axis);
            let stored = port.value(&key)?;
            let as_list = match &stored {
                Json::Array(_) => stored.clone(),
                Json::Null => Json::Array(Vec::new()),
                other if text_of(other).is_empty() => Json::Array(Vec::new()),
                other => other.clone(),
            };
            if !py_equal(&as_list, &default) {
                out.push((key, default.clone()));
            }
        }
    }
    Ok(out)
}

fn joined(key: &Key) -> String {
    format!("{}/{}/{}", key.0, key.1, key.2)
}

/// `forget_device`: forgets `name`/`guid`'s friendly name, Home card settings and stored
/// calibration; other devices' stay. Recorded as one settings entry in Tools > History.
pub fn forget_device(port: &dyn ForgetPort, name: &str, guid: &str) -> Result<()> {
    let slug = if crate::pytext::strip(name).is_empty() {
        String::new()
    } else {
        port.card_key(name)?
    };
    let device_id = device_id(guid);
    let alias_key = key3(ALIAS_KEY.0, ALIAS_KEY.1, ALIAS_KEY.2);
    let alias_name = joined(&alias_key);
    let mut before: Vec<(String, Json)> = Vec::new();
    let mut after: Vec<(String, Json)> = Vec::new();
    let old_aliases = port.alias_rows()?;
    if !device_id.is_empty() && port.alias_forget(&device_id)? {
        before.push((alias_name.clone(), old_aliases));
        after.push((alias_name, port.alias_rows()?));
    }
    for (key, value) in changes(port, &slug, &device_id)? {
        let old = port.value(&key)?;
        before.push((joined(&key), old));
        after.push((joined(&key), value.clone()));
        port.set(&key, &value)?;
    }
    if before.is_empty() {
        return Ok(());
    }
    let mut keys: Vec<String> = before.iter().map(|(k, _)| k.clone()).collect();
    keys.sort();
    let title = port.history_title(&keys)?;
    let as_map = |rows: Vec<(String, Json)>| -> Map<String, Json> { rows.into_iter().collect() };
    port.history_record(&title, &keys, &as_map(before), &as_map(after))?;
    port.config_changed()
}

#[cfg(test)]
mod tests;
