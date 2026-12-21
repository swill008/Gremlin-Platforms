// SPDX-License-Identifier: GPL-3.0-only

//! The lookups: a device by id or name, the newest setup, the owners' target, the Home card key,
//! and the sticks a configuration can go to.

use gremlin_core::modules::plain_slug;
use gremlin_core::pytext;
use serde_json::{json, Value};

use super::Library;
use crate::device_library_window::{get, get_or, is_autosave, s, str_or_empty, truthy, twin_label};

impl Library {
    /// `findDevice`: the key of the device with that id (or name), "" when none.
    pub fn find_device(&self, name: &str, guid: &str) -> String {
        let clean = |v: &str| pytext::lower(v.trim_matches(|c| c == '{' || c == '}'));
        if !guid.is_empty() {
            for dev in &self.devices {
                let theirs = if truthy(get(dev, "guid")) {
                    s(dev, "guid", "")
                } else {
                    String::new()
                };
                if clean(&theirs) == clean(guid) {
                    return Self::key_of(dev);
                }
            }
        }
        for dev in &self.devices {
            if !name.is_empty() && get(dev, "name").and_then(Value::as_str) == Some(name) {
                return Self::key_of(dev);
            }
        }
        String::new()
    }

    /// `newestSetup`: the device's newest saved setup, "" when it has none.
    pub fn newest_setup(&self, device_key: &str) -> String {
        self.device(device_key)
            .and_then(|d| Self::setups_of(d).first().map(Self::key_of))
            .unwrap_or_default()
    }

    /// `_target`: (name, guid) for the owners: the device's own name where the Library gives it
    /// (the shown name can be a Home alias, S7), and always its id.
    pub fn target(&self, key: &str) -> (String, String) {
        let Some(dev) = self.device(key) else {
            return (String::new(), String::new());
        };
        let name = if truthy(get(dev, "ownName")) {
            s(dev, "ownName", "")
        } else {
            s(dev, "name", "")
        };
        (name, str_or_empty(dev, "guid"))
    }

    /// `_shown`: a row's name for a step's title: a device's, or a configuration's title.
    pub fn shown(&self, key: &str) -> String {
        if let Some(dev) = self.device(key) {
            return str_or_empty(dev, "name");
        }
        match self.setup(key) {
            Some((_, setup)) if truthy(get(&setup, "title")) => s(&setup, "title", ""),
            _ => "a configuration".to_owned(),
        }
    }

    /// `configurationsOf`: a device's configurations for the Compare choice, in list order
    /// (its own ones, then the autosaved ones).
    pub fn configurations_of(&self, device_key: &str) -> Value {
        let setups = self
            .device(device_key)
            .map(Self::setups_of)
            .unwrap_or_default();
        let active = self
            .device(device_key)
            .map(|d| str_or_empty(d, "active"))
            .unwrap_or_default();
        let (autosaved, own): (Vec<Value>, Vec<Value>) = setups.into_iter().partition(is_autosave);
        Value::Array(
            own.iter()
                .chain(autosaved.iter())
                .map(|st| {
                    let key = Self::key_of(st);
                    json!({
                        "key": key,
                        "title": str_or_empty(st, "title"),
                        "active": !active.is_empty() && key == active,
                        "autosave": is_autosave(st),
                    })
                })
                .collect(),
        )
    }

    /// `ownSticks`: the user's sticks an imported configuration can be added to: the ones
    /// plugged in and the unplugged ones set up here (the Copy list's), as `{key, label}`.
    pub fn own_sticks(&self) -> Value {
        let sticks = self.copy_targets();
        Value::Array(
            sticks
                .as_array()
                .map(|list| {
                    list.iter()
                        .map(|d| {
                            json!({
                                "key": get_or(d, "key", json!("")),
                                "guid": get_or(d, "guid", json!("")),
                                "label": get_or(d, "label", json!("")),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        )
    }

    /// `deviceTarget`: a device's own name, id and Home card key (`{}` for no such device).
    pub fn device_target(&self, key: &str) -> Value {
        let Some(dev) = self.device(key) else {
            return json!({});
        };
        let (name, guid) = self.target(key);
        let slug = plain_slug(&name);
        json!({
            "key": key,
            "name": name,
            "guid": guid,
            "shown": s(dev, "name", ""),
            "slug": if slug.is_empty() { "device".to_owned() } else { slug },
            "module": str_or_empty(dev, "module"),
            "state": s(dev, "state", ""),
        })
    }

    /// `copyTargets`: the To list of Copy to Another Stick (10 S22): the sticks plugged in now
    /// first, then the copyable ones that aren't, each with " (Not connected)" after its name
    /// (the `label` only; `name` stays plain). A stick with no module file here, never plugged
    /// in, is left out.
    pub fn copy_targets(&self) -> Value {
        let away = |d: &&Value| {
            get(d, "state").and_then(Value::as_str) == Some("not_connected")
                && truthy(get(d, "module"))
                && truthy(get(d, "guid"))
                && !truthy(get(d, "builtIn"))
        };
        let connected = self.connected_sticks();
        let others: Vec<&Value> = self.devices.iter().filter(away).collect();
        let plugged: Vec<&Value> = connected
            .as_array()
            .map_or_else(Vec::new, |a| a.iter().collect());
        let names: Vec<String> = plugged
            .iter()
            .copied()
            .chain(others.iter().copied())
            .map(|d| pytext::casefold(&s(d, "name", "")))
            .collect();
        let mut out: Vec<Value> = plugged.into_iter().cloned().collect();
        out.extend(others.iter().map(|dev| {
            let mut label = format!("{} (Not connected)", twin_label(dev, &names));
            if truthy(get(dev, "description")) {
                label.push_str(&format!("  ({})", s(dev, "description", "")));
            }
            json!({
                "key": get_or(dev, "key", json!("")),
                "name": get_or(dev, "name", json!("")),
                "guid": get_or(dev, "guid", json!("")),
                "label": label,
            })
        }));
        Value::Array(out)
    }

    /// `connectedSticks`: the devices plugged in now, for the To lists (S22, S26).
    pub fn connected_sticks(&self) -> Value {
        let connected: Vec<&Value> = self
            .devices
            .iter()
            .filter(|d| get(d, "state").and_then(Value::as_str) == Some("connected"))
            .collect();
        let names: Vec<String> = connected
            .iter()
            .map(|d| pytext::casefold(&s(d, "name", "")))
            .collect();
        Value::Array(
            connected
                .iter()
                .map(|dev| {
                    let mut label = twin_label(dev, &names);
                    if truthy(get(dev, "description")) {
                        label.push_str(&format!("  ({})", s(dev, "description", "")));
                    }
                    json!({
                        "key": get_or(dev, "key", json!("")),
                        "name": get_or(dev, "name", json!("")),
                        "guid": get_or(dev, "guid", json!("")),
                        "label": label,
                    })
                })
                .collect(),
        )
    }
}
