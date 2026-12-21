// SPDX-License-Identifier: GPL-3.0-only

//! The connected devices a lookup is made for (`registry`, `store`, `device_class`) and their numbered names.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

use super::claims::{guid_key, stored_guid_key};
use super::files::{collapsed, folder_name_for, norm_id, numbered, same_name};
use super::folders::{dir_of_id, FolderEntry};
use super::gate::ConnectedDevice;
use super::names::{is_gremlin_xbox_name, is_output_name, plain_slug};
use super::UUID_OSC;
use crate::event::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use crate::sync::lock;

// ---- Device lookup: the connected devices (`registry`, `store`, `device_class`) -------------

/// The fixed id of the program's Xbox pad (`vigem.ids.XBOX_TAB_GUID`).
pub const UUID_XBOX_TAB: &str = "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60";

/// A vJoy device the driver lists now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedVJoy {
    pub vjoy_id: u32,
    pub guid: String,
    /// The name the driver reports ("vJoy Device").
    pub name: String,
}

/// What the device-folder lookup knows about the connected devices and the user's names
/// for them: `registry.connected_names` / `guid_for_name`, `device_initialization`'s
/// device list, `store._twin_names` (second identical sticks) and `device_aliases`.
/// Empty: no device is connected, none has a twin name or an alias.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceContext {
    pub sticks: Vec<ConnectedDevice>,
    pub vjoys: Vec<ConnectedVJoy>,
    /// Device id -> stored twin name ("<name> (2)"), `device_initialization.stored_twins`.
    pub twins: HashMap<String, String>,
    /// Device id -> the user's alias (`device_aliases`).
    pub aliases: HashMap<String, String>,
    /// A connected stick's (guid key) buttons, axes and hats in number (03 S109, 10).
    pub counts: HashMap<String, (usize, usize, usize)>,
    /// A connected stick's (guid key) axis ids, in the driver's order (03 S151).
    pub axis_ids: HashMap<String, Vec<u32>>,
}

impl DeviceContext {
    /// `registry._connected_names`: each connected device's name (spaces collapsed, lower
    /// case) -> the ids that have it; a vJoy is also listed as "vjoy <n>".
    fn connected_names(&self) -> HashMap<String, BTreeSet<String>> {
        let mut names: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut add = |name: &str, guid: &str| {
            let key = collapsed(name).to_lowercase();
            if !key.is_empty() {
                names.entry(key).or_default().insert(guid_key(guid));
            }
        };
        for stick in &self.sticks {
            add(&stick.name, &stick.guid);
        }
        for vjoy in &self.vjoys {
            add(&vjoy.name, &vjoy.guid);
        }
        for vjoy in &self.vjoys {
            add(&format!("vJoy {}", vjoy.vjoy_id), &vjoy.guid);
        }
        names
    }

    /// `registry._guid_for_name`: the id of the connected device with this name ("" when
    /// none); a vJoy is also found by "vJoy <n>", the name its module file has.
    pub fn guid_for_name(&self, name: &str) -> String {
        let wanted = name.trim().to_lowercase();
        if wanted.is_empty() {
            return String::new();
        }
        let named = self
            .sticks
            .iter()
            .map(|d| (d.name.as_str(), d.guid.as_str()))
            .chain(
                self.vjoys
                    .iter()
                    .map(|v| (v.name.as_str(), v.guid.as_str())),
            );
        for (device, guid) in named {
            if device.trim().to_lowercase() == wanted {
                return stored_guid_key(guid);
            }
        }
        let plain = collapsed(&wanted);
        for vjoy in &self.vjoys {
            if format!("vjoy {}", vjoy.vjoy_id) == plain {
                return stored_guid_key(&vjoy.guid);
            }
        }
        String::new()
    }

    /// `store.guid_filter`: `guid` when it belongs to the device called `name`; "" for a
    /// stale id (a connected device of another name has it, or another id while a device of
    /// this name is connected). An id of a device that isn't connected is kept.
    fn guid_filter(&self, name: &str, guid: &str) -> String {
        let given = stored_guid_key(guid);
        if given.is_empty() {
            return String::new();
        }
        let given_key = guid_key(&given);
        let owners: HashSet<String> = self
            .connected_names()
            .into_iter()
            .filter(|(_, found)| found.contains(&given_key))
            .map(|(n, _)| n)
            .collect();
        if !owners.is_empty() {
            let wanted = collapsed(name).to_lowercase();
            return if owners.contains(&wanted) {
                guid.to_owned()
            } else {
                String::new()
            };
        }
        let owned = self.guid_for_name(name);
        if !owned.is_empty() && guid_key(&owned) != given_key {
            return String::new();
        }
        guid.to_owned()
    }

    /// `store._lookup_guid`: the id a lookup uses: the given one with a stale id filtered
    /// out; with none, a connected device's of that name (never for an output name).
    pub fn lookup_guid(&self, name: &str, guid: &str) -> String {
        if stored_guid_key(guid).is_empty() {
            note_name_only(self, name);
            if is_output_name(name) {
                return String::new();
            }
            return self.guid_for_name(name);
        }
        self.guid_filter(name, guid)
    }

    /// `device_class.device_kind` for a connected device (no module file): "keyboard",
    /// "osc", "logical_device", "xbox", "vjoy"; "" for an external device.
    pub fn device_kind(&self, guid: &str, name: &str) -> &'static str {
        let key = guid_key(guid);
        for (fixed, kind) in [
            (UUID_KEYBOARD, "keyboard"),
            (UUID_OSC, "osc"),
            (UUID_LOGICAL_DEVICE, "logical_device"),
            (UUID_XBOX_TAB, "xbox"),
        ] {
            if key == guid_key(fixed) {
                return kind;
            }
        }
        if !key.is_empty() && self.vjoys.iter().any(|v| guid_key(&v.guid) == key) {
            return "vjoy";
        }
        if key.is_empty() && !name.is_empty() {
            match collapsed(name).to_lowercase().as_str() {
                "keyboard" => return "keyboard",
                "osc" => return "osc",
                "logical device" => return "logical_device",
                _ => {}
            }
        }
        if !name.is_empty() && is_output_name(name) {
            return if is_gremlin_xbox_name(name) {
                "xbox"
            } else {
                "vjoy"
            };
        }
        ""
    }

    /// `store.id_key`: the key a device's folder is found by (device.json "id"): the
    /// device's id; the fixed id of Keyboard, OSC, the Logical Device and the program's
    /// Xbox pad; "name:<slug>" for a device known by its name only (vJoy N).
    pub fn id_key(&self, name: &str, guid: &str) -> String {
        let kind = self.device_kind(guid, name);
        let slug = plain_slug(name);
        let input = matches!(kind, "keyboard" | "osc" | "logical_device");
        if input
            || (kind == "xbox"
                && (guid_key(guid) == guid_key(UUID_XBOX_TAB)
                    || matches!(slug.as_str(), "" | "xbox" | "xbox_360_controller")))
        {
            let fixed = match kind {
                "keyboard" => UUID_KEYBOARD,
                "osc" => UUID_OSC,
                "logical_device" => UUID_LOGICAL_DEVICE,
                _ => UUID_XBOX_TAB,
            };
            return stored_guid_key(fixed);
        }
        if !kind.is_empty() || is_output_name(name) {
            return if slug.is_empty() {
                String::new()
            } else {
                format!("name:{slug}")
            };
        }
        let key = stored_guid_key(guid);
        if !key.is_empty() {
            return key;
        }
        if slug.is_empty() {
            String::new()
        } else {
            format!("name:{slug}")
        }
    }

    /// `store._home_label`: the name Home's card shows: the user's alias, else the twin
    /// name ("<name> (2)", only while its base name still matches, 02 S16), else `name`.
    pub fn home_label(&self, name: &str, guid: &str) -> String {
        let key = guid_key(guid);
        let mut shown = name.to_owned();
        let twin = self
            .twins
            .iter()
            .find(|(k, _)| guid_key(k) == key)
            .map(|(_, v)| v.as_str())
            .unwrap_or("");
        if !twin.is_empty()
            && collapsed(strip_twin_number(twin)).to_lowercase() == collapsed(name).to_lowercase()
        {
            shown = twin.to_owned();
        }
        let alias = self
            .aliases
            .iter()
            .find(|(k, _)| guid_key(k) == key)
            .map(|(_, v)| v.trim())
            .unwrap_or("");
        if alias.is_empty() {
            shown
        } else {
            alias.to_owned()
        }
    }

    /// `store.shown_name_of`: the name the program shows for a device (its folder is named
    /// after it): the user's alias, else the twin name, else its name; Keyboard, OSC,
    /// Logical Device and the Xbox pad their fixed names; a vJoy module its own "vJoy N".
    pub fn shown_name_of(&self, device_name: &str, guid: &str) -> String {
        let name = collapsed(device_name);
        let kind = self.device_kind(guid, &name);
        match kind {
            "keyboard" => return "Keyboard".to_owned(),
            "osc" => return "OSC".to_owned(),
            "logical_device" => return "Logical Device".to_owned(),
            "xbox" if self.id_key(&name, guid) == stored_guid_key(UUID_XBOX_TAB) => {
                return "Xbox 360 Controller".to_owned()
            }
            _ => {}
        }
        let or_device = |text: &str| {
            if text.is_empty() {
                "Device".to_owned()
            } else {
                text.to_owned()
            }
        };
        if !kind.is_empty() || is_output_name(&name) || stored_guid_key(guid).is_empty() {
            return or_device(&name);
        }
        let key = guid_key(guid);
        let mut base = name.clone();
        if let Some(stick) = self.sticks.iter().find(|d| guid_key(&d.guid) == key) {
            base = if stick.name.is_empty() {
                name.clone()
            } else {
                stick.name.clone()
            };
        } else if let Some(vjoy) = self.vjoys.iter().find(|v| guid_key(&v.guid) == key) {
            base = format!("{} {}", vjoy.name, vjoy.vjoy_id);
        }
        let label = self.home_label(&base, guid);
        if label.is_empty() {
            or_device(&name)
        } else {
            label
        }
    }
}

/// What a screen shows for a device that has no name at all (gripe 49).
pub const UNNAMED_DEVICE: &str = "Unnamed device";

/// `name`, or [`UNNAMED_DEVICE`] when it is blank: the one place a nameless device gets its
/// words, so no card or title is empty.
pub fn or_unnamed(name: &str) -> String {
    if name.trim().is_empty() {
        UNNAMED_DEVICE.to_owned()
    } else {
        name.to_owned()
    }
}

/// `store._TWIN_NUMBER.sub("", twin)`: " (n)" at the end removed.
pub(crate) fn strip_twin_number(twin: &str) -> &str {
    if let Some(head) = twin.strip_suffix(')') {
        if let Some(open) = head.rfind(" (") {
            let digits = &head[open + 2..];
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                return &head[..open];
            }
        }
    }
    twin
}

/// The number of a twin name: `2` of "Pilot (2)"; none when the text has no " (n)" at the end.
pub(super) fn twin_number(text: &str) -> Option<u32> {
    let head = text.strip_suffix(')')?;
    let open = head.rfind(" (")?;
    let digits = &head[open + 2..];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The name a stick takes from its own folder (02 S13, S15, 03 S5, S132): its folder, found
/// by its id, is "<its name> (N)" because ANOTHER device's folder has the plain name, so the
/// stick is "<its name> (N)", as the twin of two sticks plugged in together is. None when
/// its folder is not numbered that way: a driver name that itself ends in "(2)", an alias,
/// a folder of the plain name, or no other device with the plain name. `name` is the
/// driver's name.
pub fn numbered_folder_name(folders: &[FolderEntry], guid: &str, name: &str) -> Option<String> {
    let own = dir_of_id(folders, guid)?;
    let numbered = numbered_name_of_folder(&own.name, name)?;
    let plain = folder_name_for(name).to_lowercase();
    let own_id = norm_id(&own.id);
    let taken = folders
        .iter()
        .any(|f| f.name.to_lowercase() == plain && norm_id(&f.id) != own_id);
    taken.then_some(numbered)
}

/// [`numbered_folder_name`] from the folder's name alone (no other folder is looked at):
/// "<name> (N)" when `folder` is `<name>`'s folder name with " (N)", N 2 or more.
pub fn numbered_name_of_folder(folder: &str, name: &str) -> Option<String> {
    let number = twin_number(folder).filter(|n| *n >= 2)?;
    if strip_twin_number(folder).to_lowercase() != folder_name_for(name).to_lowercase() {
        return None;
    }
    Some(format!("{name} ({number})"))
}

pub(super) static TOLD_NAME_ONLY: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// `store._note_name_only`: a connected stick looked up by its name alone (twins share a
/// name, so each must be looked up by its id): said once per name.
pub(super) fn note_name_only(ctx: &DeviceContext, name: &str) {
    let slug = plain_slug(name);
    if slug.is_empty()
        || ["vjoy", "keyboard", "osc", "logical_device", "xbox"]
            .iter()
            .any(|p| slug.starts_with(p))
        || is_output_name(name)
    {
        return;
    }
    if !ctx.connected_names().keys().any(|n| same_name(n, name)) {
        return;
    }
    let mut told = lock(&TOLD_NAME_ONLY);
    if told.contains(&slug) {
        return;
    }
    told.push(slug);
    log::warn!(target: "system", "Folder of {name} looked up without its device id");
}
