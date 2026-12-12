// SPDX-License-Identifier: GPL-3.0-only

//! J1-D1: `gremlin/device_aliases.py`, the names the user gives devices (the Home card name,
//! 10 S7), kept in the settings and read by every screen; and the "device names changed"
//! notice (`Topic::DeviceNamesChanged`, D-01-OWNER-NOTICES): a rename, a forget, a History
//! put-back of the names, an Options > Input names change and a device scan send it, once
//! per burst, on the main thread. A rename renames the device's folder first and is refused,
//! unsaved, when that fails (03 S131).
//!
//! What only the program knows comes through [`AliasPort`] (the settings, the device list,
//! the module store's folders, the system log); the notice goes through the notice hub and
//! the burst timer ([`crate::burst`]). The order of the port calls and of the notices is
//! Python's (`test/golden_files/device_aliases_expected.json`). No lock is held across a
//! port call or a notice: a port call may send `ConfigChanged`, which comes back here.
//!
//! Difference from Python (accepted, user 2026-12-12): the log lines Python wrote with
//! `exception()` carry no Python traceback.

use std::sync::{Arc, Mutex, Weak};

use serde_json::Value as Json;

use crate::burst::{Burst, Turns};
use crate::device_forget::py_equal;
use crate::error::Result;
use crate::notices::{Delivery, Notice, NoticeHub, Origin, Topic};
use crate::py_repr::value_str;
use crate::pytext;
use crate::sync::lock;

pub const SECTION: &str = "devices";
pub const GROUP: &str = "display";
pub const NAME: &str = "aliases";

/// A log line's level (`logging.getLogger("system")`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// `.exception(...)` (an error; the traceback is not kept).
    Exception,
    Warning,
    Debug,
}

/// What the names read and change outside this owner.
pub trait AliasPort: Send + Sync {
    /// `Configuration().exists("devices", "display", "aliases")`.
    fn exists(&self) -> Result<bool>;
    /// `Configuration().register(...)` of the alias list (a List, default [], not exposed).
    fn register(&self) -> Result<()>;
    /// The stored value (JSON) of the alias list.
    fn value(&self) -> Result<Json>;
    /// `Configuration().set(...)` of the alias list.
    fn set(&self, rows: &Json) -> Result<()>;
    /// `Configuration().value("ui", "general", "display-mode")`; null when it can't be read.
    fn input_names(&self) -> Json;
    /// `device_initialization.shown_name(uid)` (`uid`: the lower-case dashed id).
    fn shown_name(&self, uid: &str) -> Result<String>;
    /// `device_initialization.device_name(uid) or ""`.
    fn device_name(&self, uid: &str) -> Result<String>;
    /// `device_initialization.device_for_uuid(uid).is_virtual`; `None` for a `KeyError`.
    fn is_virtual(&self, uid: &str) -> Result<Option<bool>>;
    /// `device_class.is_fixed_id(uid)`.
    fn is_fixed_id(&self, uid: &str) -> Result<bool>;
    /// The ids of `device_initialization.joystick_devices()`, as `str(uid)`.
    fn joystick_uids(&self) -> Result<Vec<String>>;
    /// `store.rename_device_dir(device_name, uid, shown)`: `Ok(Ok((done, reason)))`;
    /// `Ok(Err(text))` when it raised an `Exception` (`text` = `str(exc)`).
    fn rename_device_dir(
        &self,
        device_name: &str,
        uid: &str,
        shown: &str,
    ) -> Result<std::result::Result<(bool, String), String>>;
    /// `store.sync_dir_name(name, uid)`: `Ok(Err(text))` when it raised an `Exception`.
    fn sync_dir_name(&self, name: &str, uid: &str) -> Result<std::result::Result<(), String>>;
    /// `EventListener().device_change_event.connect(_scanned)`; `Err(text)` when there is
    /// no listener (some tests).
    fn connect_device_change(&self) -> std::result::Result<(), String>;
    /// A line of the system log.
    fn log(&self, level: Level, text: &str);
    /// The failure the owner just handled (Python caught it) is not raised to the caller.
    fn handled(&self) {}
}

/// Python's `uuid.UUID(text)`: the id as a number, or `None` for a `ValueError`.
/// `int(hex, 16)` accepts surrounding white space, a sign, `0x` and single underscores.
pub fn python_uuid(text: &str) -> Option<u128> {
    let hex = text.replace("urn:", "").replace("uuid:", "");
    let hex = hex.trim_matches(|c| c == '{' || c == '}').replace('-', "");
    if hex.chars().count() != 32 {
        return None;
    }
    let s = pytext::strip(&hex);
    let (negative, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    if s.is_empty() || s.starts_with('_') || s.ends_with('_') || s.contains("__") {
        return None;
    }
    let digits: String = s.chars().filter(|c| *c != '_').collect();
    let value = u128::from_str_radix(&digits, 16).ok()?;
    if negative && value != 0 {
        return None;
    }
    Some(value)
}

/// `str(uuid.UUID(...))`: lower case, dashed.
pub fn uuid_text(value: u128) -> String {
    let h = format!("{value:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// `str(uuid.UUID(...)).upper()` of a device id as the settings store it.
pub fn id_upper(text: &str) -> Option<String> {
    python_uuid(pytext::strip(text)).map(|v| uuid_text(v).to_uppercase())
}

/// `_same_key`: device ids match without braces or case; other keys as they are, trimmed.
pub fn same_key(key: &str) -> String {
    let text = pytext::strip(key);
    let bare = text.trim_matches(|c| c == '{' || c == '}');
    python_uuid(bare).map_or_else(|| text.to_owned(), |v| uuid_text(v).to_uppercase())
}

/// `_stored_key(names, key)`: the first stored key that is the same device or name.
pub fn stored_key_of(keys: &[String], key: &str) -> Option<String> {
    let want = same_key(key);
    keys.iter().find(|stored| same_key(stored) == want).cloned()
}

fn text_of(value: &Json) -> String {
    value_str(value)
}

fn truthy(value: &Json) -> bool {
    match value {
        Json::Null | Json::Bool(false) => false,
        Json::Number(n) => n.as_f64() != Some(0.0),
        Json::String(s) => !s.is_empty(),
        Json::Array(a) => !a.is_empty(),
        Json::Object(o) => !o.is_empty(),
        Json::Bool(true) => true,
    }
}

type Names = Vec<(String, String)>;

fn names_get<'a>(names: &'a Names, key: &str) -> Option<&'a String> {
    names.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn names_set(names: &mut Names, key: String, value: String) {
    match names.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => names.push((key, value)),
    }
}

#[derive(Default)]
struct State {
    cache: Option<Names>,
    /// The stored list `cache` was read from.
    cache_raw: Option<Json>,
    /// The stored names as last announced.
    announced_raw: Option<Json>,
    announced_input_names: Json,
    /// The shown names of the plugged-in devices at the last device scan.
    scan_names: Vec<(String, String)>,
}

/// The names the user gives devices.
pub struct DeviceAliases {
    port: Arc<dyn AliasPort>,
    hub: Arc<dyn NoticeHub>,
    burst: Arc<Burst>,
    state: Mutex<State>,
}

impl DeviceAliases {
    /// The owner over `port`, sending its notice through `hub` on `turns`' main thread.
    pub fn new(
        port: Arc<dyn AliasPort>,
        hub: Arc<dyn NoticeHub>,
        turns: Arc<dyn Turns>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me: &Weak<DeviceAliases>| {
            let send_hub = Arc::clone(&hub);
            let send: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                send_hub.send(Notice::Plain(Topic::DeviceNamesChanged), Origin::Rust);
            });
            let listener = me.clone();
            let listen: crate::burst::Listen = Box::new(move |_burst| match listener.upgrade() {
                Some(owner) => owner.listen_names(),
                None => Ok(()),
            });
            Self {
                burst: Burst::new(send, Some(listen), turns),
                port,
                hub,
                state: Mutex::new(State::default()),
            }
        })
    }

    /// `_ensure()`: the alias list is registered.
    pub fn ensure(&self) -> Result<()> {
        if !self.port.exists()? {
            self.port.register()?;
        }
        Ok(())
    }

    fn stored(&self) -> Result<Json> {
        self.ensure()?;
        let value = self.port.value()?;
        Ok(if truthy(&value) {
            value
        } else {
            Json::Array(Vec::new())
        })
    }

    /// `_load()`.
    pub fn load(&self) -> Result<Vec<(String, String)>> {
        let raw = self.stored()?;
        {
            let state = lock(&self.state);
            if let (Some(cache), Some(held)) = (&state.cache, &state.cache_raw) {
                if py_equal(&raw, held) {
                    return Ok(cache.clone());
                }
            }
        }
        let mut names: Names = Vec::new();
        for entry in raw.as_array().map(Vec::as_slice).unwrap_or_default() {
            if let Some(pair) = entry.as_array().filter(|p| p.len() >= 2) {
                let key = pytext::strip(&text_of(&pair[0])).to_owned();
                let value = pytext::strip(&text_of(&pair[1])).to_owned();
                if !key.is_empty() {
                    names_set(&mut names, key, value);
                }
            }
        }
        let mut state = lock(&self.state);
        state.cache = Some(names.clone());
        state.cache_raw = Some(raw);
        Ok(names)
    }

    /// `_save(names)`.
    pub fn save(&self, names: &[(String, String)]) -> Result<()> {
        let rows: Vec<Json> = names
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| Json::Array(vec![Json::String(k.clone()), Json::String(v.clone())]))
            .collect();
        let rows = Json::Array(rows);
        {
            let mut state = lock(&self.state);
            state.cache = Some(names.to_vec());
            state.cache_raw = Some(rows.clone());
            state.announced_raw = Some(rows.clone());
        }
        self.ensure()?;
        self.port.set(&rows)
    }

    fn stored_key(names: &Names, key: &str) -> Option<String> {
        let want = same_key(key);
        names
            .iter()
            .find(|(k, _)| same_key(k) == want)
            .map(|(k, _)| k.clone())
    }

    fn alias_or(&self, key: &str, default: &str) -> Result<String> {
        let names = self.load()?;
        let stored = Self::stored_key(&names, key);
        let alias = stored
            .and_then(|s| names_get(&names, &s).cloned())
            .map(|a| pytext::strip(&a).to_owned())
            .unwrap_or_default();
        Ok(if alias.is_empty() {
            default.to_owned()
        } else {
            alias
        })
    }

    /// `display_name(key, default)`: the alias the user gave, else `default`; the notice is
    /// started, so it hears a History put-back and a device scan.
    pub fn display_name(self: &Arc<Self>, key: &str, default: &str) -> Result<String> {
        self.watch()?;
        self.alias_or(key, default)
    }

    /// `_stored_raw()`.
    pub fn stored_raw(&self) -> Result<Json> {
        self.stored()
    }

    fn input_names(&self) -> Json {
        self.port.input_names()
    }

    /// `_settings_changed()`: the program's settings changed (`ConfigChanged`).
    pub fn settings_changed(self: &Arc<Self>) -> Result<()> {
        let raw = self.stored()?;
        let mode = self.input_names();
        let (announced, same_mode) = {
            let state = lock(&self.state);
            (
                state.announced_raw.clone(),
                py_equal(&mode, &state.announced_input_names),
            )
        };
        let differs = announced.as_ref().is_none_or(|a| !py_equal(a, &raw));
        if differs {
            {
                let mut state = lock(&self.state);
                state.announced_raw = Some(raw.clone());
                state.announced_input_names = mode;
            }
            self.sync_folders(announced.unwrap_or(Json::Array(Vec::new())), &raw)?;
            self.notify()?;
        } else if !same_mode {
            lock(&self.state).announced_input_names = mode;
            self.notify()?;
        }
        Ok(())
    }

    fn scan_names(&self) -> Result<Vec<(String, String)>> {
        let mut names: Vec<(String, String)> = Vec::new();
        for uid in self.port.joystick_uids()? {
            let shown = self.port.shown_name(&uid)?;
            let name = self.alias_or(&uid, &shown)?;
            match names.iter_mut().find(|(k, _)| *k == uid) {
                Some(slot) => slot.1 = name,
                None => names.push((uid, name)),
            }
        }
        Ok(names)
    }

    /// `_scanned()`: after a device scan; announced only when a device plugged in before and
    /// after shows another name (a twin's number).
    pub fn scanned(self: &Arc<Self>) -> Result<()> {
        let now = match self.scan_names() {
            Ok(now) => now,
            Err(_) => {
                self.port.handled();
                self.port
                    .log(Level::Exception, "Device names: scan not read");
                return Ok(());
            }
        };
        let before = std::mem::replace(&mut lock(&self.state).scan_names, now.clone());
        let changed = now
            .iter()
            .any(|(uid, name)| names_get(&before, uid).is_some_and(|old| old != name));
        if changed {
            self.notify()?;
        }
        Ok(())
    }

    fn listen_names(self: &Arc<Self>) -> Result<()> {
        let raw = self.stored()?;
        let mode = self.input_names();
        {
            let mut state = lock(&self.state);
            state.announced_raw = Some(raw);
            state.announced_input_names = mode;
        }
        let weak = Arc::downgrade(self);
        self.hub.subscribe(
            Topic::ConfigChanged,
            Delivery::Auto,
            Arc::new(move |_| {
                if let Some(owner) = weak.upgrade() {
                    if let Err(error) = owner.settings_changed() {
                        log::error!(target: "system", "device names: settings changed raised: {error}");
                    }
                }
            }),
        );
        // A device scan can change a shown name (a twin's short id).
        let outcome = self
            .scan_names()
            .map_err(|e| e.to_string())
            .and_then(|now| {
                lock(&self.state).scan_names = now;
                self.port.connect_device_change()
            });
        if outcome.is_err() {
            self.port.handled();
            self.port
                .log(Level::Debug, "Device names notice: no device listener");
        }
        Ok(())
    }

    /// `watch_names()`: starts the notice (once, on the main thread); every reader of the
    /// shown names calls it. False without an application or off the main thread.
    pub fn watch(self: &Arc<Self>) -> Result<bool> {
        self.burst.watch()
    }

    /// `notify_names()`: a device's shown name may have changed; any thread.
    pub fn notify(self: &Arc<Self>) -> Result<()> {
        self.burst.notify()
    }

    /// `_device_id(key)`: the id of an alias key whose device has a folder named after its
    /// shown name (a stick or other external device); `None` for the built-ins and the vJoy
    /// devices.
    fn device_id(&self, key: &str) -> Result<Option<String>> {
        let Some(value) = python_uuid(pytext::strip(key)) else {
            return Ok(None);
        };
        let uid = uuid_text(value);
        if self.port.is_fixed_id(&uid)? {
            return Ok(None);
        }
        if self.port.is_virtual(&uid)? == Some(true) {
            return Ok(None);
        }
        Ok(Some(uid))
    }

    /// `_rename_folder(key, alias)`: "" when done or there is nothing to rename, else why it
    /// was refused.
    fn rename_folder(&self, key: &str, alias: &str) -> Result<String> {
        let Some(uid) = self.device_id(key)? else {
            return Ok(String::new());
        };
        let own = self.port.shown_name(&uid)?;
        let name = self.port.device_name(&uid)?;
        let device_name = if name.is_empty() { own.clone() } else { name };
        let shown = if alias.is_empty() {
            own
        } else {
            alias.to_owned()
        };
        if shown.is_empty() {
            return Ok(String::new());
        }
        let folder = if device_name.is_empty() {
            &shown
        } else {
            &device_name
        };
        match self.port.rename_device_dir(folder, &uid, &shown)? {
            Err(why) => {
                self.port.handled();
                self.port.log(
                    Level::Exception,
                    &format!("Device folder of {shown} not renamed"),
                );
                Ok(format!(
                    "The device's folder could not be renamed to {shown} ({why})."
                ))
            }
            Ok((true, _)) => Ok(String::new()),
            Ok((false, reason)) => Ok(if reason.is_empty() {
                format!("The device's folder could not be renamed to {shown}.")
            } else {
                reason
            }),
        }
    }

    /// `set_alias(key, value)`: gives a device its shown name (an empty value takes the alias
    /// away). Its folder is renamed first; when that is refused nothing changes and the
    /// reason is returned. "" when done.
    pub fn set_alias(self: &Arc<Self>, key: &str, value: &str) -> Result<String> {
        let mut names = self.load()?;
        let stored = Self::stored_key(&names, key);
        let text = pytext::strip(value).to_owned();
        let current = stored
            .as_ref()
            .and_then(|s| names_get(&names, s).cloned())
            .map(|a| pytext::strip(&a).to_owned())
            .unwrap_or_default();
        if text != current {
            let reason = self.rename_folder(key, &text)?;
            if !reason.is_empty() {
                self.port
                    .log(Level::Warning, &format!("Rename refused: {reason}"));
                return Ok(reason);
            }
        }
        if let Some(stored) = stored {
            names.retain(|(k, _)| *k != stored);
        }
        if !text.is_empty() {
            names_set(&mut names, pytext::strip(key).to_owned(), text);
        }
        self.save(&names)?;
        self.notify()?;
        Ok(String::new())
    }

    /// `_sync_folders(before, after)`: names put back from outside (History Restore): the
    /// folders of the devices whose alias changed follow. Python walked a set of keys (hash
    /// order, different each run); here: the old keys in order, then the new ones.
    fn sync_folders(&self, before: Json, after: &Json) -> Result<()> {
        fn as_dict(rows: &Json) -> Vec<(String, String)> {
            let mut out: Vec<(String, String)> = Vec::new();
            for row in rows.as_array().map(Vec::as_slice).unwrap_or_default() {
                if let Some(pair) = row.as_array().filter(|p| p.len() >= 2) {
                    names_set(
                        &mut out,
                        same_key(&text_of(&pair[0])),
                        pytext::strip(&text_of(&pair[1])).to_owned(),
                    );
                }
            }
            out
        }
        let old = as_dict(&before);
        let new = as_dict(after);
        let mut keys: Vec<String> = old.iter().map(|(k, _)| k.clone()).collect();
        for (k, _) in &new {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
        for key in keys {
            if names_get(&old, &key) == names_get(&new, &key) {
                continue;
            }
            let Some(uid) = self.device_id(&key)? else {
                continue;
            };
            let mut name = self.port.device_name(&uid)?;
            if name.is_empty() {
                name = self.port.shown_name(&uid)?;
            }
            if let Err(_why) = self.port.sync_dir_name(&name, &uid)? {
                self.port.handled();
                self.port.log(
                    Level::Exception,
                    &format!("Device folder of {name} not checked"),
                );
            }
        }
        Ok(())
    }

    /// `forget(gone)`: drops the alias of every device `gone(id)` says is forgotten (no module
    /// file, not plugged in: D-02-GL243-FORGET); keys that aren't device ids stay. True when
    /// one was dropped.
    pub fn forget(self: &Arc<Self>, gone: &dyn Fn(&str) -> Result<bool>) -> Result<bool> {
        let names = self.load()?;
        let mut kept: Names = Vec::new();
        for (key, value) in &names {
            match id_upper(key) {
                None => names_set(&mut kept, key.clone(), value.clone()),
                Some(uid) => {
                    if !gone(&uid)? {
                        names_set(&mut kept, key.clone(), value.clone());
                    }
                }
            }
        }
        if kept.len() == names.len() {
            return Ok(false);
        }
        self.save(&kept)?;
        self.notify()?;
        Ok(true)
    }

    /// The cached state (the Python module's `_CACHE`, `_CACHE_RAW`, `_ANNOUNCED_RAW`,
    /// `_SCAN_NAMES`), for a test that keeps and restores it.
    pub fn snapshot(&self) -> Snapshot {
        let state = lock(&self.state);
        Snapshot {
            cache: state.cache.clone(),
            cache_raw: state.cache_raw.clone(),
            announced_raw: state.announced_raw.clone(),
            scan_names: state.scan_names.clone(),
        }
    }

    /// Puts a [`Snapshot`] back.
    pub fn restore(&self, snapshot: Snapshot) {
        let mut state = lock(&self.state);
        state.cache = snapshot.cache;
        state.cache_raw = snapshot.cache_raw;
        state.announced_raw = snapshot.announced_raw;
        state.scan_names = snapshot.scan_names;
    }

    /// `_CACHE = None`: the names are read again from the settings next time.
    pub fn drop_cache(&self) {
        let mut state = lock(&self.state);
        state.cache = None;
    }
}

/// What [`DeviceAliases::snapshot`] holds.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub cache: Option<Vec<(String, String)>>,
    pub cache_raw: Option<Json>,
    pub announced_raw: Option<Json>,
    pub scan_names: Vec<(String, String)>,
}

#[cfg(test)]
mod tests;
